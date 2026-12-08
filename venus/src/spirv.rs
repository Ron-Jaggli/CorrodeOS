//! Minimal SPIR-V descriptor binding reflection for shader pipeline layouts.
//!
//! Scans raw SPIR-V data words (never executing or JITing anything) to extract
//! set-0 `(binding, VkDescriptorType, count)` entries so graphics and compute
//! shaders built either standalone (`binding = 0`) or via future DX/shader translators
//! receive matching `VkDescriptorSetLayout`s.

use alloc::vec::Vec;
use crate::vk::descriptor_type;

const SPIRV_MAGIC: u32 = 0x0723_0203;
const OP_DECORATE: u16 = 71;
const OP_TYPE_IMAGE: u16 = 25;
const OP_TYPE_SAMPLER: u16 = 26;
const OP_TYPE_SAMPLED_IMAGE: u16 = 27;
const OP_TYPE_RUNTIME_ARRAY: u16 = 29;
const OP_TYPE_STRUCT: u16 = 30;
const OP_TYPE_POINTER: u16 = 32;
const OP_VARIABLE: u16 = 59;

const DEC_BUFFER_BLOCK: u32 = 3;
const DEC_BINDING: u32 = 33;
const DEC_DESCRIPTOR_SET: u32 = 34;

const SC_UNIFORM: u32 = 2;
const SC_UNIFORM_CONSTANT: u32 = 0;
const SC_STORAGE_BUFFER: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReflectedBinding {
    pub set: u32,
    pub binding: u32,
    pub descriptor_type: i32,
    pub stage_flags: u32,
}

#[derive(Clone, Copy)]
enum TypeKind {
    Struct { is_buffer_block: bool },
    Sampler,
    SampledImage,
    Image { sampled_flag: u32 },
    Pointer { pointee: u32 },
    Other,
}

struct IdInfo {
    id: u32,
    kind: TypeKind,
}

struct VarInfo {
    id: u32,
    type_id: u32,
    storage_class: u32,
}

/// Extract descriptor bindings from raw SPIR-V 32-bit words (little-endian host/guest).
pub fn reflect_bindings(words: &[u32], stage_flag: u32) -> Vec<ReflectedBinding> {
    if words.len() < 5 || words[0] != SPIRV_MAGIC {
        return Vec::new();
    }

    let mut sets: Vec<(u32, u32)> = Vec::new();
    let mut bindings: Vec<(u32, u32)> = Vec::new();
    let mut buffer_blocks: Vec<u32> = Vec::new();
    let mut types: Vec<IdInfo> = Vec::new();
    let mut vars: Vec<VarInfo> = Vec::new();

    let mut pc = 5usize;
    while pc < words.len() {
        let header = words[pc];
        let wc = (header >> 16) as usize;
        let op = (header & 0xffff) as u16;
        if wc == 0 || pc + wc > words.len() {
            break;
        }
        let ops = &words[pc + 1..pc + wc];
        match op {
            OP_DECORATE if ops.len() >= 2 => {
                let target = ops[0];
                let dec = ops[1];
                if dec == DEC_DESCRIPTOR_SET && ops.len() >= 3 {
                    sets.push((target, ops[2]));
                } else if dec == DEC_BINDING && ops.len() >= 3 {
                    bindings.push((target, ops[2]));
                } else if dec == DEC_BUFFER_BLOCK {
                    buffer_blocks.push(target);
                }
            }
            OP_TYPE_STRUCT if !ops.is_empty() => {
                types.push(IdInfo {
                    id: ops[0],
                    kind: TypeKind::Struct {
                        is_buffer_block: false,
                    },
                });
            }
            OP_TYPE_RUNTIME_ARRAY if ops.len() >= 2 => {
                // Keep lookup unambiguous; ignore inner array type for now.
            }
            OP_TYPE_SAMPLER if !ops.is_empty() => {
                types.push(IdInfo {
                    id: ops[0],
                    kind: TypeKind::Sampler,
                });
            }
            OP_TYPE_SAMPLED_IMAGE if ops.len() >= 2 => {
                types.push(IdInfo {
                    id: ops[0],
                    kind: TypeKind::SampledImage,
                });
            }
            OP_TYPE_IMAGE if ops.len() >= 7 => {
                types.push(IdInfo {
                    id: ops[0],
                    kind: TypeKind::Image {
                        sampled_flag: ops[6],
                    },
                });
            }
            OP_TYPE_POINTER if ops.len() >= 3 => {
                types.push(IdInfo {
                    id: ops[0],
                    kind: TypeKind::Pointer { pointee: ops[2] },
                });
            }
            OP_VARIABLE if ops.len() >= 3 => {
                vars.push(VarInfo {
                    type_id: ops[0],
                    id: ops[1],
                    storage_class: ops[2],
                });
            }
            _ => {}
        }
        pc += wc;
    }

    for t in &mut types {
        if let TypeKind::Struct { is_buffer_block } = &mut t.kind {
            *is_buffer_block = buffer_blocks.contains(&t.id);
        }
    }

    let lookup_type = |id: u32| -> TypeKind {
        types
            .iter()
            .find(|t| t.id == id)
            .map_or(TypeKind::Other, |t| t.kind)
    };

    let mut out = Vec::new();
    for v in &vars {
        let Some(&(_, binding)) = bindings.iter().find(|&&(id, _)| id == v.id) else {
            continue;
        };
        let set = sets.iter().find(|&&(id, _)| id == v.id).map_or(0, |x| x.1);
        let pointee = match lookup_type(v.type_id) {
            TypeKind::Pointer { pointee } => pointee,
            _ => continue,
        };
        let pkind = lookup_type(pointee);
        let dtype = match (v.storage_class, pkind) {
            (SC_STORAGE_BUFFER, _) => descriptor_type::STORAGE_BUFFER,
            (
                SC_UNIFORM,
                TypeKind::Struct {
                    is_buffer_block: true,
                    ..
                },
            ) => descriptor_type::STORAGE_BUFFER,
            (SC_UNIFORM, _) => descriptor_type::UNIFORM_BUFFER,
            (SC_UNIFORM_CONSTANT, TypeKind::Sampler) => descriptor_type::SAMPLER,
            (SC_UNIFORM_CONSTANT, TypeKind::SampledImage) => descriptor_type::COMBINED_IMAGE_SAMPLER,
            (SC_UNIFORM_CONSTANT, TypeKind::Image { sampled_flag: 2 }) => {
                descriptor_type::STORAGE_IMAGE
            }
            (SC_UNIFORM_CONSTANT, TypeKind::Image { .. }) => descriptor_type::SAMPLED_IMAGE,
            _ => continue,
        };

        out.push(ReflectedBinding {
            set,
            binding,
            descriptor_type: dtype,
            stage_flags: stage_flag,
        });
    }

    out.sort_by_key(|b| (b.set, b.binding));
    out
}

/// Convert raw little-endian SPIR-V bytes into 32-bit words and reflect bindings.
pub fn reflect_bindings_bytes(bytes: &[u8], stage_flag: u32) -> Vec<ReflectedBinding> {
    if !bytes.len().is_multiple_of(4) {
        return Vec::new();
    }
    let words: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    reflect_bindings(&words, stage_flag)
}
