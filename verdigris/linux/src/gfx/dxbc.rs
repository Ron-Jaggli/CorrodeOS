//! DirectX Bytecode (DXBC) container parser/encoder, SM4/SM5 bytecode decoder,
//! software shader VM, disassembler, and built-in HLSL-subset compiler.

use std::collections::HashMap;

use crate::gfx::raster::{SamplerDesc, Surface2D, Vec4};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderStage {
    Pixel = 0,
    Vertex = 1,
    Geometry = 2,
    Hull = 3,
    Domain = 4,
    Compute = 5,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureParam {
    pub semantic_name: String,
    pub semantic_index: u32,
    pub system_value: u32,
    pub component_type: u32,
    pub register: u32,
    pub mask: u8,
    pub rw_mask: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegFile {
    Temp,
    Input,
    Output,
    ConstBuf,
    Resource,
    Sampler,
    Uav,
    ThreadId,
    Imm,
    Null,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegMod {
    None,
    Neg,
    Abs,
    AbsNeg,
}

#[derive(Clone, Copy, Debug)]
pub enum OperandIndex {
    Rel { reg: u32, comp: u8, bias: u32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Operand {
    pub file: RegFile,
    pub index: [u32; 2],
    pub rel: Option<OperandIndex>,
    pub swizzle: [u8; 4],
    pub write_mask: u8,
    pub imm: [u32; 4],
    pub modifier: RegMod,
}

impl Default for Operand {
    fn default() -> Self {
        Self {
            file: RegFile::Temp,
            index: [0, 0],
            rel: None,
            swizzle: [0, 1, 2, 3],
            write_mask: 0xF,
            imm: [0; 4],
            modifier: RegMod::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opcode {
    Add,
    And,
    Break,
    BreakC,
    Continue,
    ContinueC,
    Discard,
    Div,
    Dp2,
    Dp3,
    Dp4,
    Else,
    EndIf,
    EndLoop,
    Eq,
    Exp,
    Frc,
    Ftoi,
    Ftou,
    Ge,
    IAdd,
    If,
    IEq,
    IGe,
    ILt,
    IMad,
    IMax,
    IMin,
    IMul,
    INe,
    INeg,
    IShl,
    IShr,
    Itof,
    Ld,
    Log,
    Loop,
    Lt,
    Mad,
    Min,
    Max,
    Mov,
    MovC,
    Mul,
    Ne,
    Nop,
    Not,
    Or,
    Ret,
    RetC,
    RoundNe,
    RoundNi,
    RoundPi,
    RoundZ,
    Rsq,
    Sample,
    SampleL,
    Sqrt,
    SinCos,
    UMul,
    UShr,
    Utof,
    Xor,
    DclTemps(u32),
    DclThreadGroup(u32, u32, u32),
    LdRaw,
    StoreRaw,
    LdStructured,
    StoreStructured,
    Other(u32),
}

#[derive(Clone, Debug)]
pub struct Instruction {
    pub opcode: Opcode,
    pub saturate: bool,
    pub nz_test: bool,
    pub operands: Vec<Operand>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub stage: ShaderStage,
    pub major: u8,
    pub minor: u8,
    pub temp_count: u32,
    pub thread_group_size: [u32; 3],
    pub inputs: Vec<SignatureParam>,
    pub outputs: Vec<SignatureParam>,
    pub instructions: Vec<Instruction>,
}

// SM4 opcode numbers (Microsoft D3D10/D3D11 tokenized program format)
const OP_ADD: u32 = 0;
const OP_AND: u32 = 1;
const OP_BREAK: u32 = 2;
const OP_BREAKC: u32 = 3;
const OP_CONTINUE: u32 = 7;
const OP_CONTINUEC: u32 = 8;
const OP_DISCARD: u32 = 13;
const OP_DIV: u32 = 14;
const OP_DP2: u32 = 15;
const OP_DP3: u32 = 16;
const OP_DP4: u32 = 17;
const OP_ELSE: u32 = 18;
const OP_ENDIF: u32 = 21;
const OP_ENDLOOP: u32 = 22;
const OP_EQ: u32 = 24;
const OP_EXP: u32 = 25;
const OP_FRC: u32 = 26;
const OP_FTOI: u32 = 27;
const OP_FTOU: u32 = 28;
const OP_GE: u32 = 29;
const OP_IADD: u32 = 30;
const OP_IF: u32 = 31;
const OP_IEQ: u32 = 32;
const OP_IGE: u32 = 33;
const OP_ILT: u32 = 34;
const OP_IMAD: u32 = 35;
const OP_IMAX: u32 = 36;
const OP_IMIN: u32 = 37;
const OP_IMUL: u32 = 38;
const OP_INE: u32 = 39;
const OP_INEG: u32 = 40;
const OP_ISHL: u32 = 41;
const OP_ISHR: u32 = 42;
const OP_ITOF: u32 = 43;
const OP_LD: u32 = 45;
const OP_LOG: u32 = 47;
const OP_LOOP: u32 = 48;
const OP_LT: u32 = 49;
const OP_MAD: u32 = 50;
const OP_MIN: u32 = 51;
const OP_MAX: u32 = 52;
const OP_CUSTOMDATA: u32 = 53;
const OP_MOV: u32 = 54;
const OP_MOVC: u32 = 55;
const OP_MUL: u32 = 56;
const OP_NE: u32 = 57;
const OP_NOP: u32 = 58;
const OP_NOT: u32 = 59;
const OP_OR: u32 = 60;
const OP_RET: u32 = 62;
const OP_RETC: u32 = 63;
const OP_ROUND_NE: u32 = 64;
const OP_ROUND_NI: u32 = 65;
const OP_ROUND_PI: u32 = 66;
const OP_ROUND_Z: u32 = 67;
const OP_RSQ: u32 = 68;
const OP_SAMPLE: u32 = 69;
const OP_SAMPLE_L: u32 = 72;
const OP_SQRT: u32 = 75;
const OP_SINCOS: u32 = 77;
const OP_UMUL: u32 = 81;
const OP_USHR: u32 = 85;
const OP_UTOF: u32 = 86;
const OP_XOR: u32 = 87;
const OP_DCL_RESOURCE: u32 = 88;
const OP_DCL_CONSTANT_BUFFER: u32 = 89;
const OP_DCL_SAMPLER: u32 = 90;
const OP_DCL_INPUT: u32 = 95;
const OP_DCL_TEMPS: u32 = 104;
const OP_DCL_GLOBAL_FLAGS: u32 = 106;
const OP_DCL_THREAD_GROUP: u32 = 155;
const OP_LD_RAW: u32 = 165;
const OP_STORE_RAW: u32 = 166;
const OP_LD_STRUCTURED: u32 = 167;
const OP_STORE_STRUCTURED: u32 = 168;

fn read_u32(bytes: &[u8], off: usize) -> Option<u32> {
    let b = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_cstr(bytes: &[u8], off: usize) -> String {
    if off >= bytes.len() {
        return String::new();
    }
    let slice = &bytes[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn parse_signature(chunk: &[u8]) -> Vec<SignatureParam> {
    let Some(count) = read_u32(chunk, 0) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity((count as usize).min(256));
    let mut off = 8usize;
    for _ in 0..count.min(256) {
        let Some(name_off) = read_u32(chunk, off) else {
            break;
        };
        let Some(sem_idx) = read_u32(chunk, off + 4) else {
            break;
        };
        let Some(sys_val) = read_u32(chunk, off + 8) else {
            break;
        };
        let Some(comp_type) = read_u32(chunk, off + 12) else {
            break;
        };
        let Some(reg) = read_u32(chunk, off + 16) else {
            break;
        };
        let mask = chunk.get(off + 20).copied().unwrap_or(0xF);
        let rw_mask = chunk.get(off + 21).copied().unwrap_or(mask);
        out.push(SignatureParam {
            semantic_name: read_cstr(chunk, name_off as usize),
            semantic_index: sem_idx,
            system_value: sys_val,
            component_type: comp_type,
            register: reg,
            mask,
            rw_mask,
        });
        off += 24;
    }
    out
}

fn decode_operand(tokens: &[u32], cursor: &mut usize) -> Option<Operand> {
    let tok = *tokens.get(*cursor)?;
    *cursor += 1;

    let num_comp = tok & 0x3;
    let sel_mode = (tok >> 2) & 0x3;
    let file_code = (tok >> 12) & 0xFF;
    let dims = (tok >> 20) & 0x3;
    let extended = (tok >> 31) != 0;

    let mut op = Operand {
        file: match file_code {
            0 => RegFile::Temp,
            1 => RegFile::Input,
            2 => RegFile::Output,
            4 => RegFile::Imm,
            6 => RegFile::Sampler,
            7 => RegFile::Resource,
            8 => RegFile::ConstBuf,
            13 => RegFile::Null,
            20 => RegFile::ThreadId,
            30 => RegFile::Uav,
            _ => RegFile::Temp,
        },
        ..Operand::default()
    };

    if num_comp == 2 {
        match sel_mode {
            0 => {
                op.write_mask = ((tok >> 4) & 0xF) as u8;
            }
            1 => {
                let sw = (tok >> 4) & 0xFF;
                op.swizzle = [
                    (sw & 0x3) as u8,
                    ((sw >> 2) & 0x3) as u8,
                    ((sw >> 4) & 0x3) as u8,
                    ((sw >> 6) & 0x3) as u8,
                ];
            }
            2 => {
                let c = ((tok >> 4) & 0x3) as u8;
                op.swizzle = [c, c, c, c];
                op.write_mask = 1 << c;
            }
            _ => {}
        }
    }

    let mut ext_next = extended;
    while ext_next {
        let etok = *tokens.get(*cursor)?;
        *cursor += 1;
        let etype = etok & 0x3F;
        if etype == 1 {
            op.modifier = match (etok >> 6) & 0xFF {
                1 => RegMod::Neg,
                2 => RegMod::Abs,
                3 => RegMod::AbsNeg,
                _ => RegMod::None,
            };
        }
        ext_next = (etok >> 31) != 0;
    }

    if file_code == 4 {
        let count = if num_comp == 2 { 4 } else { 1 };
        for i in 0..count {
            let v = *tokens.get(*cursor)?;
            *cursor += 1;
            op.imm[i] = v;
        }
        if count == 1 {
            op.imm = [op.imm[0]; 4];
        }
        return Some(op);
    }

    for dim in 0..(dims as usize).min(2) {
        let rep = (tok >> (22 + dim * 3)) & 0x7;
        match rep {
            0 => {
                op.index[dim] = *tokens.get(*cursor)?;
                *cursor += 1;
            }
            2 => {
                // Relative register index follows.
                let sub = decode_operand(tokens, cursor)?;
                op.rel = Some(OperandIndex::Rel {
                    reg: sub.index[0],
                    comp: sub.swizzle[0],
                    bias: 0,
                });
            }
            3 => {
                let bias = *tokens.get(*cursor)?;
                *cursor += 1;
                op.index[dim] = bias;
                let sub = decode_operand(tokens, cursor)?;
                op.rel = Some(OperandIndex::Rel {
                    reg: sub.index[0],
                    comp: sub.swizzle[0],
                    bias,
                });
            }
            _ => {
                op.index[dim] = *tokens.get(*cursor).unwrap_or(&0);
                *cursor += 1;
            }
        }
    }
    Some(op)
}

fn decode_opcode(op: u32, tokens: &[u32]) -> Opcode {
    match op {
        OP_ADD => Opcode::Add,
        OP_AND => Opcode::And,
        OP_BREAK => Opcode::Break,
        OP_BREAKC => Opcode::BreakC,
        OP_CONTINUE => Opcode::Continue,
        OP_CONTINUEC => Opcode::ContinueC,
        OP_DISCARD => Opcode::Discard,
        OP_DIV => Opcode::Div,
        OP_DP2 => Opcode::Dp2,
        OP_DP3 => Opcode::Dp3,
        OP_DP4 => Opcode::Dp4,
        OP_ELSE => Opcode::Else,
        OP_ENDIF => Opcode::EndIf,
        OP_ENDLOOP => Opcode::EndLoop,
        OP_EQ => Opcode::Eq,
        OP_EXP => Opcode::Exp,
        OP_FRC => Opcode::Frc,
        OP_FTOI => Opcode::Ftoi,
        OP_FTOU => Opcode::Ftou,
        OP_GE => Opcode::Ge,
        OP_IADD => Opcode::IAdd,
        OP_IF => Opcode::If,
        OP_IEQ => Opcode::IEq,
        OP_IGE => Opcode::IGe,
        OP_ILT => Opcode::ILt,
        OP_IMAD => Opcode::IMad,
        OP_IMAX => Opcode::IMax,
        OP_IMIN => Opcode::IMin,
        OP_IMUL => Opcode::IMul,
        OP_INE => Opcode::INe,
        OP_INEG => Opcode::INeg,
        OP_ISHL => Opcode::IShl,
        OP_ISHR => Opcode::IShr,
        OP_ITOF => Opcode::Itof,
        OP_LD => Opcode::Ld,
        OP_LOG => Opcode::Log,
        OP_LOOP => Opcode::Loop,
        OP_LT => Opcode::Lt,
        OP_MAD => Opcode::Mad,
        OP_MIN => Opcode::Min,
        OP_MAX => Opcode::Max,
        OP_MOV => Opcode::Mov,
        OP_MOVC => Opcode::MovC,
        OP_MUL => Opcode::Mul,
        OP_NE => Opcode::Ne,
        OP_NOP => Opcode::Nop,
        OP_NOT => Opcode::Not,
        OP_OR => Opcode::Or,
        OP_RET => Opcode::Ret,
        OP_RETC => Opcode::RetC,
        OP_ROUND_NE => Opcode::RoundNe,
        OP_ROUND_NI => Opcode::RoundNi,
        OP_ROUND_PI => Opcode::RoundPi,
        OP_ROUND_Z => Opcode::RoundZ,
        OP_RSQ => Opcode::Rsq,
        OP_SAMPLE => Opcode::Sample,
        OP_SAMPLE_L => Opcode::SampleL,
        OP_SQRT => Opcode::Sqrt,
        OP_SINCOS => Opcode::SinCos,
        OP_UMUL => Opcode::UMul,
        OP_USHR => Opcode::UShr,
        OP_UTOF => Opcode::Utof,
        OP_XOR => Opcode::Xor,
        OP_DCL_TEMPS => Opcode::DclTemps(*tokens.get(1).unwrap_or(&0)),
        OP_DCL_THREAD_GROUP => Opcode::DclThreadGroup(
            *tokens.get(1).unwrap_or(&1),
            *tokens.get(2).unwrap_or(&1),
            *tokens.get(3).unwrap_or(&1),
        ),
        OP_LD_RAW => Opcode::LdRaw,
        OP_STORE_RAW => Opcode::StoreRaw,
        OP_LD_STRUCTURED => Opcode::LdStructured,
        OP_STORE_STRUCTURED => Opcode::StoreStructured,
        other => Opcode::Other(other),
    }
}

pub fn parse(bytes: &[u8]) -> Result<Program, &'static str> {
    if bytes.len() < 32 || &bytes[0..4] != b"DXBC" {
        return Err("invalid DXBC magic");
    }
    let chunk_count = read_u32(bytes, 28).ok_or("truncated DXBC header")? as usize;
    if chunk_count > 64 {
        return Err("too many DXBC chunks");
    }

    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut shader_chunk: Option<&[u8]> = None;

    for i in 0..chunk_count {
        let Some(off) = read_u32(bytes, 32 + i * 4) else {
            return Err("truncated chunk table");
        };
        let off = off as usize;
        let tag = bytes.get(off..off + 4).ok_or("truncated chunk tag")?;
        let size = read_u32(bytes, off + 4).ok_or("truncated chunk size")? as usize;
        let payload = bytes
            .get(off + 8..off + 8 + size)
            .ok_or("truncated chunk body")?;
        match tag {
            b"ISGN" => inputs = parse_signature(payload),
            b"OSGN" | b"OSG5" => outputs = parse_signature(payload),
            b"SHDR" | b"SHEX" => shader_chunk = Some(payload),
            _ => {}
        }
    }

    let code = shader_chunk.ok_or("missing SHDR/SHEX chunk")?;
    if code.len() < 8 {
        return Err("truncated shader header");
    }
    let words: Vec<u32> = code
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    let ver = words[0];
    let stage = match (ver >> 16) & 0xFFFF {
        0 => ShaderStage::Pixel,
        1 => ShaderStage::Vertex,
        2 => ShaderStage::Geometry,
        3 => ShaderStage::Hull,
        4 => ShaderStage::Domain,
        5 => ShaderStage::Compute,
        _ => return Err("unknown shader stage"),
    };
    let major = ((ver >> 4) & 0xF) as u8;
    let minor = (ver & 0xF) as u8;
    let dword_len = (words[1] as usize).min(words.len());

    let mut instructions = Vec::new();
    let mut temp_count = 0u32;
    let mut thread_group_size = [1u32; 3];
    let mut i = 2usize;
    while i < dword_len {
        let tok = words[i];
        let op_num = tok & 0x7FF;
        let inst_len = if op_num == OP_CUSTOMDATA {
            let extra = words.get(i + 1).copied().unwrap_or(2) as usize;
            extra.max(2)
        } else {
            ((tok >> 24) & 0x7F).max(1) as usize
        };
        let end = (i + inst_len).min(dword_len);
        let slice = &words[i..end];
        let opcode = decode_opcode(op_num, slice);
        if let Opcode::DclTemps(n) = opcode {
            temp_count = temp_count.max(n);
        } else if let Opcode::DclThreadGroup(x, y, z) = opcode {
            thread_group_size = [x.max(1), y.max(1), z.max(1)];
        }

        let is_dcl = matches!(
            op_num,
            OP_DCL_RESOURCE
                | OP_DCL_CONSTANT_BUFFER
                | OP_DCL_SAMPLER
                | OP_DCL_INPUT..=OP_DCL_GLOBAL_FLAGS
                | OP_DCL_THREAD_GROUP
        );
        let saturate = !is_dcl && (tok & (1 << 13)) != 0;
        let nz_test = (tok & (1 << 18)) != 0;

        let mut operands = Vec::new();
        if !is_dcl && op_num != OP_CUSTOMDATA {
            let mut cur = 1usize;
            let mut ext = (tok >> 31) != 0;
            while ext && cur < slice.len() {
                ext = (slice[cur] >> 31) != 0;
                cur += 1;
            }
            while cur < slice.len() {
                if let Some(op) = decode_operand(slice, &mut cur) {
                    operands.push(op);
                } else {
                    break;
                }
            }
        }

        instructions.push(Instruction {
            opcode,
            saturate,
            nz_test,
            operands,
        });
        i = end;
    }

    Ok(Program {
        stage,
        major,
        minor,
        temp_count,
        thread_group_size,
        inputs,
        outputs,
        instructions,
    })
}

pub fn disassemble(program: &Program) -> String {
    let mut out = String::new();
    let prefix = match program.stage {
        ShaderStage::Pixel => "ps",
        ShaderStage::Vertex => "vs",
        ShaderStage::Geometry => "gs",
        ShaderStage::Hull => "hs",
        ShaderStage::Domain => "ds",
        ShaderStage::Compute => "cs",
    };
    out.push_str(&format!("{}_{}_{}\n", prefix, program.major, program.minor));
    for inp in &program.inputs {
        out.push_str(&format!(
            "dcl_input v{} // {}{}\n",
            inp.register, inp.semantic_name, inp.semantic_index
        ));
    }
    for outp in &program.outputs {
        out.push_str(&format!(
            "dcl_output o{} // {}{}\n",
            outp.register, outp.semantic_name, outp.semantic_index
        ));
    }
    for inst in &program.instructions {
        out.push_str(&format!("{:?}", inst.opcode).to_lowercase());
        if inst.saturate {
            out.push_str("_sat");
        }
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------- Bytecode VM

pub struct ExecutionEnv<'a> {
    pub cbuffers: &'a [&'a [u8]],
    pub textures: &'a [Option<&'a Surface2D>],
    pub samplers: &'a [SamplerDesc],
}

pub struct VmState {
    pub inputs: [[u32; 4]; 32],
    pub outputs: [[u32; 4]; 32],
    pub temps: Vec<[u32; 4]>,
    pub discarded: bool,
}

impl VmState {
    pub fn new(temp_count: u32) -> Self {
        Self {
            inputs: [[0; 4]; 32],
            outputs: [[0; 4]; 32],
            temps: vec![[0; 4]; (temp_count as usize).max(16)],
            discarded: false,
        }
    }

    pub fn set_input(&mut self, reg: usize, v: Vec4) {
        if reg < self.inputs.len() {
            self.inputs[reg] = [v.x.to_bits(), v.y.to_bits(), v.z.to_bits(), v.w.to_bits()];
        }
    }

    pub fn output_vec4(&self, reg: usize) -> Vec4 {
        let r = self.outputs.get(reg).copied().unwrap_or([0; 4]);
        Vec4::new(
            f32::from_bits(r[0]),
            f32::from_bits(r[1]),
            f32::from_bits(r[2]),
            f32::from_bits(r[3]),
        )
    }

    fn resolve_index(&self, op: &Operand, dim: usize) -> usize {
        let base = op.index[dim] as i64;
        if dim == 0 {
            if let Some(OperandIndex::Rel { reg, comp, bias }) = op.rel {
                let rv = self.temps.get(reg as usize).copied().unwrap_or([0; 4]);
                let idx_val = rv[(comp & 3) as usize] as i32 as i64;
                return (bias as i64 + idx_val).max(0) as usize;
            }
        }
        base.max(0) as usize
    }

    fn read_u32(&self, op: &Operand, env: &ExecutionEnv<'_>) -> [u32; 4] {
        let raw = match op.file {
            RegFile::Temp => self
                .temps
                .get(self.resolve_index(op, 0))
                .copied()
                .unwrap_or([0; 4]),
            RegFile::Input => self.inputs.get(op.index[0] as usize).copied().unwrap_or([0; 4]),
            RegFile::Output => self
                .outputs
                .get(op.index[0] as usize)
                .copied()
                .unwrap_or([0; 4]),
            RegFile::Imm => op.imm,
            RegFile::ConstBuf => {
                let slot = op.index[0] as usize;
                let vec_idx = if op.rel.is_some() {
                    if let Some(OperandIndex::Rel { reg, comp, bias }) = op.rel {
                        let rv = self.temps.get(reg as usize).copied().unwrap_or([0; 4]);
                        (bias as usize).saturating_add(rv[(comp & 3) as usize] as usize)
                    } else {
                        op.index[1] as usize
                    }
                } else {
                    op.index[1] as usize
                };
                if let Some(cb) = env.cbuffers.get(slot) {
                    let byte_off = vec_idx * 16;
                    let mut out = [0u32; 4];
                    for (k, word) in out.iter_mut().enumerate() {
                        if let Some(chunk) = cb.get(byte_off + k * 4..byte_off + k * 4 + 4) {
                            *word = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                        }
                    }
                    out
                } else {
                    [0; 4]
                }
            }
            RegFile::Resource | RegFile::Sampler | RegFile::Uav | RegFile::ThreadId | RegFile::Null => [0; 4],
        };
        let mut swz = [
            raw[(op.swizzle[0] & 3) as usize],
            raw[(op.swizzle[1] & 3) as usize],
            raw[(op.swizzle[2] & 3) as usize],
            raw[(op.swizzle[3] & 3) as usize],
        ];
        if op.modifier != RegMod::None {
            for lane in &mut swz {
                let mut f = f32::from_bits(*lane);
                f = match op.modifier {
                    RegMod::None => f,
                    RegMod::Neg => -f,
                    RegMod::Abs => f.abs(),
                    RegMod::AbsNeg => -f.abs(),
                };
                *lane = f.to_bits();
            }
        }
        swz
    }

    fn read_f32(&self, op: &Operand, env: &ExecutionEnv<'_>) -> [f32; 4] {
        let u = self.read_u32(op, env);
        [
            f32::from_bits(u[0]),
            f32::from_bits(u[1]),
            f32::from_bits(u[2]),
            f32::from_bits(u[3]),
        ]
    }

    fn write_u32(&mut self, op: &Operand, val: [u32; 4]) {
        let slot = match op.file {
            RegFile::Temp => {
                let idx = op.index[0] as usize;
                if idx >= self.temps.len() {
                    if idx >= 4096 {
                        return;
                    }
                    self.temps.resize(idx + 1, [0; 4]);
                }
                &mut self.temps[idx]
            }
            RegFile::Output => {
                let idx = op.index[0] as usize;
                if idx >= self.outputs.len() {
                    return;
                }
                &mut self.outputs[idx]
            }
            _ => return,
        };
        for lane in 0..4 {
            if (op.write_mask & (1 << lane)) != 0 {
                slot[lane] = val[lane];
            }
        }
    }

    fn write_f32(&mut self, op: &Operand, mut val: [f32; 4], saturate: bool) {
        if saturate {
            for v in &mut val {
                *v = v.clamp(0.0, 1.0);
            }
        }
        self.write_u32(
            op,
            [
                val[0].to_bits(),
                val[1].to_bits(),
                val[2].to_bits(),
                val[3].to_bits(),
            ],
        );
    }

    pub fn execute(&mut self, prog: &Program, env: &ExecutionEnv<'_>) {
        self.discarded = false;
        let insts = &prog.instructions;
        let mut pc = 0usize;
        let mut loop_stack: Vec<usize> = Vec::new();
        let mut steps = 0usize;

        while pc < insts.len() && steps < 65_536 {
            steps += 1;
            let inst = &insts[pc];
            let ops = &inst.operands;
            let sat = inst.saturate;

            match inst.opcode {
                Opcode::Nop | Opcode::DclTemps(_) | Opcode::Other(_) => {}
                Opcode::Ret => break,
                Opcode::RetC => {
                    if let Some(cond) = ops.first() {
                        let c = self.read_u32(cond, env)[0];
                        if (inst.nz_test && c != 0) || (!inst.nz_test && c == 0) {
                            break;
                        }
                    }
                }
                Opcode::Discard => {
                    let do_disc = ops
                        .first()
                        .map(|c| {
                            let v = self.read_u32(c, env)[0];
                            if inst.nz_test { v != 0 } else { v == 0 }
                        })
                        .unwrap_or(true);
                    if do_disc {
                        self.discarded = true;
                        break;
                    }
                }
                Opcode::Mov if ops.len() >= 2 => {
                    let s = self.read_u32(&ops[1], env);
                    if sat {
                        self.write_f32(
                            &ops[0],
                            [
                                f32::from_bits(s[0]),
                                f32::from_bits(s[1]),
                                f32::from_bits(s[2]),
                                f32::from_bits(s[3]),
                            ],
                            true,
                        );
                    } else {
                        self.write_u32(&ops[0], s);
                    }
                }
                Opcode::MovC if ops.len() >= 4 => {
                    let c = self.read_u32(&ops[1], env);
                    let a = self.read_u32(&ops[2], env);
                    let b = self.read_u32(&ops[3], env);
                    let mut out = [0u32; 4];
                    for k in 0..4 {
                        out[k] = if c[k] != 0 { a[k] } else { b[k] };
                    }
                    self.write_u32(&ops[0], out);
                }
                Opcode::Add if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_f32(&ops[0], [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]], sat);
                }
                Opcode::Mul if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_f32(&ops[0], [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]], sat);
                }
                Opcode::Div if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_f32(&ops[0], [a[0] / b[0], a[1] / b[1], a[2] / b[2], a[3] / b[3]], sat);
                }
                Opcode::Mad if ops.len() >= 4 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    let c = self.read_f32(&ops[3], env);
                    self.write_f32(
                        &ops[0],
                        [
                            a[0] * b[0] + c[0],
                            a[1] * b[1] + c[1],
                            a[2] * b[2] + c[2],
                            a[3] * b[3] + c[3],
                        ],
                        sat,
                    );
                }
                Opcode::Dp2 if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    let d = a[0] * b[0] + a[1] * b[1];
                    self.write_f32(&ops[0], [d; 4], sat);
                }
                Opcode::Dp3 if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                    self.write_f32(&ops[0], [d; 4], sat);
                }
                Opcode::Dp4 if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
                    self.write_f32(&ops[0], [d; 4], sat);
                }
                Opcode::Min if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_f32(&ops[0], [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), a[3].min(b[3])], sat);
                }
                Opcode::Max if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_f32(&ops[0], [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2]), a[3].max(b[3])], sat);
                }
                Opcode::Sqrt if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].sqrt(), a[1].sqrt(), a[2].sqrt(), a[3].sqrt()], sat);
                }
                Opcode::Rsq if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(
                        &ops[0],
                        [
                            1.0 / a[0].sqrt(),
                            1.0 / a[1].sqrt(),
                            1.0 / a[2].sqrt(),
                            1.0 / a[3].sqrt(),
                        ],
                        sat,
                    );
                }
                Opcode::Frc if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(
                        &ops[0],
                        [a[0].fract().abs(), a[1].fract().abs(), a[2].fract().abs(), a[3].fract().abs()],
                        sat,
                    );
                }
                Opcode::Exp if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].exp2(), a[1].exp2(), a[2].exp2(), a[3].exp2()], sat);
                }
                Opcode::Log if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].log2(), a[1].log2(), a[2].log2(), a[3].log2()], sat);
                }
                Opcode::RoundNe if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].round(), a[1].round(), a[2].round(), a[3].round()], sat);
                }
                Opcode::RoundNi if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].floor(), a[1].floor(), a[2].floor(), a[3].floor()], sat);
                }
                Opcode::RoundPi if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].ceil(), a[1].ceil(), a[2].ceil(), a[3].ceil()], sat);
                }
                Opcode::RoundZ if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_f32(&ops[0], [a[0].trunc(), a[1].trunc(), a[2].trunc(), a[3].trunc()], sat);
                }
                Opcode::SinCos if ops.len() >= 3 => {
                    let src = self.read_f32(ops.last().unwrap(), env);
                    if ops[0].file != RegFile::Null {
                        self.write_f32(&ops[0], [src[0].sin(), src[1].sin(), src[2].sin(), src[3].sin()], sat);
                    }
                    if ops[1].file != RegFile::Null {
                        self.write_f32(&ops[1], [src[0].cos(), src[1].cos(), src[2].cos(), src[3].cos()], sat);
                    }
                }
                Opcode::Eq if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] == b[0] { u32::MAX } else { 0 },
                            if a[1] == b[1] { u32::MAX } else { 0 },
                            if a[2] == b[2] { u32::MAX } else { 0 },
                            if a[3] == b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::Ne if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] != b[0] { u32::MAX } else { 0 },
                            if a[1] != b[1] { u32::MAX } else { 0 },
                            if a[2] != b[2] { u32::MAX } else { 0 },
                            if a[3] != b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::Lt if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] < b[0] { u32::MAX } else { 0 },
                            if a[1] < b[1] { u32::MAX } else { 0 },
                            if a[2] < b[2] { u32::MAX } else { 0 },
                            if a[3] < b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::Ge if ops.len() >= 3 => {
                    let a = self.read_f32(&ops[1], env);
                    let b = self.read_f32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] >= b[0] { u32::MAX } else { 0 },
                            if a[1] >= b[1] { u32::MAX } else { 0 },
                            if a[2] >= b[2] { u32::MAX } else { 0 },
                            if a[3] >= b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::Ftoi if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_u32(
                        &ops[0],
                        [
                            (a[0] as i32) as u32,
                            (a[1] as i32) as u32,
                            (a[2] as i32) as u32,
                            (a[3] as i32) as u32,
                        ],
                    );
                }
                Opcode::Ftou if ops.len() >= 2 => {
                    let a = self.read_f32(&ops[1], env);
                    self.write_u32(&ops[0], [a[0] as u32, a[1] as u32, a[2] as u32, a[3] as u32]);
                }
                Opcode::Itof if ops.len() >= 2 => {
                    let a = self.read_u32(&ops[1], env);
                    self.write_f32(
                        &ops[0],
                        [
                            (a[0] as i32) as f32,
                            (a[1] as i32) as f32,
                            (a[2] as i32) as f32,
                            (a[3] as i32) as f32,
                        ],
                        sat,
                    );
                }
                Opcode::Utof if ops.len() >= 2 => {
                    let a = self.read_u32(&ops[1], env);
                    self.write_f32(
                        &ops[0],
                        [a[0] as f32, a[1] as f32, a[2] as f32, a[3] as f32],
                        sat,
                    );
                }
                Opcode::IAdd if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            a[0].wrapping_add(b[0]),
                            a[1].wrapping_add(b[1]),
                            a[2].wrapping_add(b[2]),
                            a[3].wrapping_add(b[3]),
                        ],
                    );
                }
                Opcode::INeg if ops.len() >= 2 => {
                    let a = self.read_u32(&ops[1], env);
                    self.write_u32(
                        &ops[0],
                        [
                            (-(a[0] as i32)) as u32,
                            (-(a[1] as i32)) as u32,
                            (-(a[2] as i32)) as u32,
                            (-(a[3] as i32)) as u32,
                        ],
                    );
                }
                Opcode::IMad if ops.len() >= 4 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    let c = self.read_u32(&ops[3], env);
                    self.write_u32(
                        &ops[0],
                        [
                            ((a[0] as i32).wrapping_mul(b[0] as i32).wrapping_add(c[0] as i32)) as u32,
                            ((a[1] as i32).wrapping_mul(b[1] as i32).wrapping_add(c[1] as i32)) as u32,
                            ((a[2] as i32).wrapping_mul(b[2] as i32).wrapping_add(c[2] as i32)) as u32,
                            ((a[3] as i32).wrapping_mul(b[3] as i32).wrapping_add(c[3] as i32)) as u32,
                        ],
                    );
                }
                Opcode::IMin if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            ((a[0] as i32).min(b[0] as i32)) as u32,
                            ((a[1] as i32).min(b[1] as i32)) as u32,
                            ((a[2] as i32).min(b[2] as i32)) as u32,
                            ((a[3] as i32).min(b[3] as i32)) as u32,
                        ],
                    );
                }
                Opcode::IMax if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            ((a[0] as i32).max(b[0] as i32)) as u32,
                            ((a[1] as i32).max(b[1] as i32)) as u32,
                            ((a[2] as i32).max(b[2] as i32)) as u32,
                            ((a[3] as i32).max(b[3] as i32)) as u32,
                        ],
                    );
                }
                Opcode::IMul if ops.len() >= 4 => {
                    let a = self.read_u32(&ops[2], env);
                    let b = self.read_u32(&ops[3], env);
                    if ops[1].file != RegFile::Null {
                        self.write_u32(
                            &ops[1],
                            [
                                ((a[0] as i32).wrapping_mul(b[0] as i32)) as u32,
                                ((a[1] as i32).wrapping_mul(b[1] as i32)) as u32,
                                ((a[2] as i32).wrapping_mul(b[2] as i32)) as u32,
                                ((a[3] as i32).wrapping_mul(b[3] as i32)) as u32,
                            ],
                        );
                    }
                }
                Opcode::UMul if ops.len() >= 4 => {
                    let a = self.read_u32(&ops[2], env);
                    let b = self.read_u32(&ops[3], env);
                    if ops[1].file != RegFile::Null {
                        self.write_u32(
                            &ops[1],
                            [
                                a[0].wrapping_mul(b[0]),
                                a[1].wrapping_mul(b[1]),
                                a[2].wrapping_mul(b[2]),
                                a[3].wrapping_mul(b[3]),
                            ],
                        );
                    }
                }
                Opcode::And if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(&ops[0], [a[0] & b[0], a[1] & b[1], a[2] & b[2], a[3] & b[3]]);
                }
                Opcode::Or if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(&ops[0], [a[0] | b[0], a[1] | b[1], a[2] | b[2], a[3] | b[3]]);
                }
                Opcode::Xor if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(&ops[0], [a[0] ^ b[0], a[1] ^ b[1], a[2] ^ b[2], a[3] ^ b[3]]);
                }
                Opcode::Not if ops.len() >= 2 => {
                    let a = self.read_u32(&ops[1], env);
                    self.write_u32(&ops[0], [!a[0], !a[1], !a[2], !a[3]]);
                }
                Opcode::IShl if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            a[0].wrapping_shl(b[0]),
                            a[1].wrapping_shl(b[1]),
                            a[2].wrapping_shl(b[2]),
                            a[3].wrapping_shl(b[3]),
                        ],
                    );
                }
                Opcode::IShr if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            ((a[0] as i32).wrapping_shr(b[0])) as u32,
                            ((a[1] as i32).wrapping_shr(b[1])) as u32,
                            ((a[2] as i32).wrapping_shr(b[2])) as u32,
                            ((a[3] as i32).wrapping_shr(b[3])) as u32,
                        ],
                    );
                }
                Opcode::UShr if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            a[0].wrapping_shr(b[0]),
                            a[1].wrapping_shr(b[1]),
                            a[2].wrapping_shr(b[2]),
                            a[3].wrapping_shr(b[3]),
                        ],
                    );
                }
                Opcode::IEq if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] == b[0] { u32::MAX } else { 0 },
                            if a[1] == b[1] { u32::MAX } else { 0 },
                            if a[2] == b[2] { u32::MAX } else { 0 },
                            if a[3] == b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::INe if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if a[0] != b[0] { u32::MAX } else { 0 },
                            if a[1] != b[1] { u32::MAX } else { 0 },
                            if a[2] != b[2] { u32::MAX } else { 0 },
                            if a[3] != b[3] { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::ILt if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if (a[0] as i32) < (b[0] as i32) { u32::MAX } else { 0 },
                            if (a[1] as i32) < (b[1] as i32) { u32::MAX } else { 0 },
                            if (a[2] as i32) < (b[2] as i32) { u32::MAX } else { 0 },
                            if (a[3] as i32) < (b[3] as i32) { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::IGe if ops.len() >= 3 => {
                    let a = self.read_u32(&ops[1], env);
                    let b = self.read_u32(&ops[2], env);
                    self.write_u32(
                        &ops[0],
                        [
                            if (a[0] as i32) >= (b[0] as i32) { u32::MAX } else { 0 },
                            if (a[1] as i32) >= (b[1] as i32) { u32::MAX } else { 0 },
                            if (a[2] as i32) >= (b[2] as i32) { u32::MAX } else { 0 },
                            if (a[3] as i32) >= (b[3] as i32) { u32::MAX } else { 0 },
                        ],
                    );
                }
                Opcode::Sample | Opcode::SampleL if ops.len() >= 4 => {
                    let uv = self.read_f32(&ops[1], env);
                    let tex_idx = ops[2].index[0] as usize;
                    let samp_idx = ops[3].index[0] as usize;
                    let color = env
                        .textures
                        .get(tex_idx)
                        .and_then(|o| *o)
                        .map(|tex| {
                            let s = env.samplers.get(samp_idx).cloned().unwrap_or_default();
                            tex.sample(uv[0], uv[1], &s)
                        })
                        .unwrap_or(Vec4::new(0.0, 0.0, 0.0, 1.0));
                    self.write_f32(&ops[0], color.to_array(), sat);
                }
                Opcode::Ld if ops.len() >= 3 => {
                    let coord = self.read_u32(&ops[1], env);
                    let tex_idx = ops[2].index[0] as usize;
                    let color = env
                        .textures
                        .get(tex_idx)
                        .and_then(|o| *o)
                        .map(|tex| tex.read_texel(coord[0] as i32, coord[1] as i32))
                        .unwrap_or(Vec4::new(0.0, 0.0, 0.0, 1.0));
                    self.write_f32(&ops[0], color.to_array(), sat);
                }
                Opcode::If => {
                    let c = ops.first().map(|o| self.read_u32(o, env)[0]).unwrap_or(0);
                    let cond = if inst.nz_test { c != 0 } else { c == 0 };
                    if !cond {
                        let mut depth = 0i32;
                        let mut found = insts.len();
                        for (j, jinst) in insts.iter().enumerate().skip(pc + 1) {
                            match jinst.opcode {
                                Opcode::If => depth += 1,
                                Opcode::Else if depth == 0 => {
                                    found = j;
                                    break;
                                }
                                Opcode::EndIf => {
                                    if depth == 0 {
                                        found = j;
                                        break;
                                    }
                                    depth -= 1;
                                }
                                _ => {}
                            }
                        }
                        pc = found;
                    }
                }
                Opcode::Else => {
                    let mut depth = 0i32;
                    let mut found = insts.len();
                    for (j, jinst) in insts.iter().enumerate().skip(pc + 1) {
                        match jinst.opcode {
                            Opcode::If => depth += 1,
                            Opcode::EndIf => {
                                if depth == 0 {
                                    found = j;
                                    break;
                                }
                                depth -= 1;
                            }
                            _ => {}
                        }
                    }
                    pc = found;
                }
                Opcode::EndIf => {}
                Opcode::Loop => loop_stack.push(pc),
                Opcode::EndLoop => {
                    if let Some(&start) = loop_stack.last() {
                        pc = start;
                    }
                }
                Opcode::Break => {
                    if let Some(_start) = loop_stack.pop() {
                        let mut depth = 0i32;
                        for (j, jinst) in insts.iter().enumerate().skip(pc + 1) {
                            match jinst.opcode {
                                Opcode::Loop => depth += 1,
                                Opcode::EndLoop => {
                                    if depth == 0 {
                                        pc = j;
                                        break;
                                    }
                                    depth -= 1;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                Opcode::BreakC => {
                    let c = ops.first().map(|o| self.read_u32(o, env)[0]).unwrap_or(0);
                    let cond = if inst.nz_test { c != 0 } else { c == 0 };
                    if cond {
                        if let Some(_start) = loop_stack.pop() {
                            let mut depth = 0i32;
                            for (j, jinst) in insts.iter().enumerate().skip(pc + 1) {
                                match jinst.opcode {
                                    Opcode::Loop => depth += 1,
                                    Opcode::EndLoop => {
                                        if depth == 0 {
                                            pc = j;
                                            break;
                                        }
                                        depth -= 1;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                Opcode::Continue => {
                    if let Some(&start) = loop_stack.last() {
                        pc = start;
                    }
                }
                Opcode::ContinueC => {
                    let c = ops.first().map(|o| self.read_u32(o, env)[0]).unwrap_or(0);
                    let cond = if inst.nz_test { c != 0 } else { c == 0 };
                    if cond {
                        if let Some(&start) = loop_stack.last() {
                            pc = start;
                        }
                    }
                }
                _ => {}
            }
            pc += 1;
        }
    }
}

// ---------------------------------------------------------------- HLSL Compiler -> DXBC

#[derive(Clone)]
struct EncOp {
    words: Vec<u32>,
}

fn enc_temp(reg: u32, mask_or_swz: u8, is_write: bool) -> EncOp {
    let sel = if is_write {
        (mask_or_swz as u32 & 0xF) << 4
    } else {
        (1 << 2) | (u32::from(mask_or_swz) << 4)
    };
    let tok = (2 | sel) | (1 << 20);
    EncOp {
        words: vec![tok, reg],
    }
}

fn enc_input(reg: u32, swz: u8) -> EncOp {
    let tok = 2 | (1 << 2) | (u32::from(swz) << 4) | (1 << 12) | (1 << 20);
    EncOp {
        words: vec![tok, reg],
    }
}

fn enc_output(reg: u32, write_mask: u8) -> EncOp {
    let tok = 2 | ((write_mask as u32 & 0xF) << 4) | (2 << 12) | (1 << 20);
    EncOp {
        words: vec![tok, reg],
    }
}

fn enc_imm(vals: [f32; 4]) -> EncOp {
    let tok = 2 | (1 << 2) | (0xE4 << 4) | (4 << 12);
    EncOp {
        words: vec![
            tok,
            vals[0].to_bits(),
            vals[1].to_bits(),
            vals[2].to_bits(),
            vals[3].to_bits(),
        ],
    }
}

fn enc_cb(slot: u32, vec_idx: u32, swz: u8) -> EncOp {
    let tok = 2 | (1 << 2) | (u32::from(swz) << 4) | (8 << 12) | (2 << 20);
    EncOp {
        words: vec![tok, slot, vec_idx],
    }
}

fn enc_resource(slot: u32) -> EncOp {
    let tok = 2 | (1 << 2) | (0xE4 << 4) | (7 << 12) | (1 << 20);
    EncOp {
        words: vec![tok, slot],
    }
}

fn enc_sampler(slot: u32) -> EncOp {
    let tok = (6 << 12) | (1 << 20);
    EncOp {
        words: vec![tok, slot],
    }
}

fn enc_null() -> EncOp {
    EncOp {
        words: vec![13 << 12],
    }
}

fn enc_with_neg(mut op: EncOp) -> EncOp {
    op.words[0] |= 1 << 31;
    let ext = 1 | (1 << 6); // type 1, neg
    op.words.insert(1, ext);
    op
}

fn push_inst(stream: &mut Vec<u32>, opcode: u32, sat: bool, ops: &[EncOp]) {
    let total_words: usize = 1 + ops.iter().map(|o| o.words.len()).sum::<usize>();
    let mut tok = (opcode & 0x7FF) | (((total_words as u32) & 0x7F) << 24);
    if sat {
        tok |= 1 << 13;
    }
    stream.push(tok);
    for op in ops {
        stream.extend_from_slice(&op.words);
    }
}

fn push_inst_flags(stream: &mut Vec<u32>, opcode: u32, nz: bool, ops: &[EncOp]) {
    let total_words: usize = 1 + ops.iter().map(|o| o.words.len()).sum::<usize>();
    let mut tok = (opcode & 0x7FF) | (((total_words as u32) & 0x7F) << 24);
    if nz {
        tok |= 1 << 18;
    }
    stream.push(tok);
    for op in ops {
        stream.extend_from_slice(&op.words);
    }
}

fn swz_id() -> u8 {
    0xE4 // x=0, y=1, z=2, w=3 -> 0 | (1<<2) | (2<<4) | (3<<6) = 0xE4
}

fn parse_swizzle_str(s: &str) -> Option<(u8, u8)> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    let mut lanes = [0u8; 4];
    let mut mask = 0u8;
    for (i, &ch) in bytes.iter().enumerate() {
        let lane = match ch {
            b'x' | b'r' => 0,
            b'y' | b'g' => 1,
            b'z' | b'b' => 2,
            b'w' | b'a' => 3,
            _ => return None,
        };
        lanes[i] = lane;
        mask |= 1 << lane;
    }
    for j in bytes.len()..4 {
        lanes[j] = lanes[bytes.len() - 1];
    }
    let swz = lanes[0] | (lanes[1] << 2) | (lanes[2] << 4) | (lanes[3] << 6);
    Some((swz, mask))
}

#[derive(Clone, Debug)]
struct SemField {
    ty: String,
    name: String,
    semantic: String,
    sem_idx: u32,
}

#[derive(Clone, Debug)]
struct CbVar {
    ty: String,
    slot: u32,
    vec_offset: u32,
    vec_count: u32,
}

#[derive(Clone)]
struct VarBinding {
    reg: u32,
    #[allow(dead_code)]
    vec_count: u32,
    #[allow(dead_code)]
    fields: Option<Vec<SemField>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(String),
    Sym(char),
    EqEq,
    Ne,
    Le,
    Ge,
    AndAnd,
    OrOr,
}

fn strip_comments_and_macros(src: &str) -> String {
    let mut out = String::new();
    let mut defines: HashMap<String, String> = HashMap::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut clean = String::new();
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '/' && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if i + 1 < chars.len() && chars[i] == '/' && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else {
            clean.push(chars[i]);
            i += 1;
        }
    }
    for line in clean.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#define ") {
            let mut parts = rest.trim().splitn(2, char::is_whitespace);
            if let Some(name) = parts.next() {
                let val = parts.next().unwrap_or("").trim();
                defines.insert(name.to_string(), val.to_string());
            }
        } else if trimmed.starts_with('#') {
            continue;
        } else {
            let mut expanded = line.to_string();
            for (k, v) in &defines {
                if expanded.contains(k) {
                    expanded = expanded.replace(k, v);
                }
            }
            out.push_str(&expanded);
            out.push('\n');
        }
    }
    out
}

fn tokenize(src: &str) -> Vec<Tok> {
    let s = strip_comments_and_macros(src);
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(String::from_utf8_lossy(&bytes[start..i]).into_owned()));
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()) {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.')
            {
                i += 1;
            }
            let raw = String::from_utf8_lossy(&bytes[start..i]);
            let num = raw.trim_end_matches(['f', 'F', 'h', 'H', 'u', 'U']);
            out.push(Tok::Num(num.to_string()));
            continue;
        }
        if i + 1 < bytes.len() {
            let two = &bytes[i..i + 2];
            let matched = match two {
                b"==" => Some(Tok::EqEq),
                b"!=" => Some(Tok::Ne),
                b"<=" => Some(Tok::Le),
                b">=" => Some(Tok::Ge),
                b"&&" => Some(Tok::AndAnd),
                b"||" => Some(Tok::OrOr),
                _ => None,
            };
            if let Some(t) = matched {
                out.push(t);
                i += 2;
                continue;
            }
        }
        out.push(Tok::Sym(b as char));
        i += 1;
    }
    out
}

fn split_semantic(sem: &str) -> (String, u32) {
    let pos = sem
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|i| i + 1)
        .unwrap_or(0);
    let name = &sem[..pos];
    let idx = sem[pos..].parse::<u32>().unwrap_or(0);
    (name.to_ascii_uppercase(), idx)
}

fn sysval_for_semantic(sem: &str, stage: ShaderStage) -> u32 {
    match sem.to_ascii_uppercase().as_str() {
        "SV_POSITION" => 1,
        "SV_VERTEXID" => 6,
        "SV_INSTANCEID" => 8,
        "SV_TARGET" if stage == ShaderStage::Pixel => 0,
        _ => 0,
    }
}

struct HlslCompiler {
    stage: ShaderStage,
    structs: HashMap<String, Vec<SemField>>,
    cb_vars: HashMap<String, CbVar>,
    textures: HashMap<String, u32>,
    samplers: HashMap<String, u32>,
    inputs: Vec<SignatureParam>,
    outputs: Vec<SignatureParam>,
    locals: HashMap<String, VarBinding>,
    field_types: HashMap<String, usize>,
    field_inputs: HashMap<String, u32>,
    field_outputs: HashMap<String, u32>,
    next_temp: u32,
    code: Vec<u32>,
}

impl HlslCompiler {
    fn new(stage: ShaderStage) -> Self {
        Self {
            stage,
            structs: HashMap::new(),
            cb_vars: HashMap::new(),
            textures: HashMap::new(),
            samplers: HashMap::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            locals: HashMap::new(),
            field_types: HashMap::new(),
            field_inputs: HashMap::new(),
            field_outputs: HashMap::new(),
            next_temp: 0,
            code: Vec::new(),
        }
    }

    fn alloc_temp(&mut self) -> u32 {
        let r = self.next_temp;
        self.next_temp += 1;
        r
    }

    fn alloc_temp_block(&mut self, count: u32) -> u32 {
        let r = self.next_temp;
        self.next_temp += count.max(1);
        r
    }

    fn parse_top_level(&mut self, toks: &[Tok], entry: &str) -> Result<(usize, usize), &'static str> {
        let mut i = 0usize;
        let mut global_cb_vec = 0u32;
        let mut next_cb_slot = 0u32;
        let mut next_tex_slot = 0u32;
        let mut next_samp_slot = 0u32;

        while i < toks.len() {
            match &toks[i] {
                Tok::Ident(kw) if kw == "struct" => {
                    i += 1;
                    let sname = match toks.get(i) {
                        Some(Tok::Ident(n)) => n.clone(),
                        _ => return Err("expected struct name"),
                    };
                    i += 1;
                    if toks.get(i) != Some(&Tok::Sym('{')) {
                        return Err("expected '{'");
                    }
                    i += 1;
                    let mut fields = Vec::new();
                    while i < toks.len() && toks[i] != Tok::Sym('}') {
                        let ty = match &toks[i] {
                            Tok::Ident(t) => t.clone(),
                            _ => {
                                i += 1;
                                continue;
                            }
                        };
                        i += 1;
                        let fname = match toks.get(i) {
                            Some(Tok::Ident(n)) => n.clone(),
                            _ => return Err("expected field name"),
                        };
                        i += 1;
                        let mut sem = fname.clone();
                        let mut sem_idx = 0;
                        if toks.get(i) == Some(&Tok::Sym(':')) {
                            i += 1;
                            if let Some(Tok::Ident(s)) = toks.get(i) {
                                let (sn, si) = split_semantic(s);
                                sem = sn;
                                sem_idx = si;
                                i += 1;
                            }
                        }
                        if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                        fields.push(SemField {
                            ty,
                            name: fname,
                            semantic: sem,
                            sem_idx,
                        });
                    }
                    if toks.get(i) == Some(&Tok::Sym('}')) {
                        i += 1;
                    }
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                    self.structs.insert(sname, fields);
                }
                Tok::Ident(kw) if kw == "cbuffer" => {
                    i += 2; // cbuffer Name
                    let mut slot = next_cb_slot;
                    if toks.get(i) == Some(&Tok::Sym(':')) {
                        i += 1; // :
                        if toks.get(i) == Some(&Tok::Ident("register".into())) {
                            i += 1;
                            if toks.get(i) == Some(&Tok::Sym('(')) {
                                i += 1;
                                if let Some(Tok::Ident(reg)) = toks.get(i) {
                                    if let Some(n) = reg.strip_prefix('b').and_then(|s| s.parse::<u32>().ok()) {
                                        slot = n;
                                    }
                                    i += 1;
                                }
                                if toks.get(i) == Some(&Tok::Sym(')')) {
                                    i += 1;
                                }
                            }
                        }
                    }
                    next_cb_slot = next_cb_slot.max(slot + 1);
                    if toks.get(i) == Some(&Tok::Sym('{')) {
                        i += 1;
                    }
                    let mut vec_off = 0u32;
                    while i < toks.len() && toks[i] != Tok::Sym('}') {
                        let ty = match &toks[i] {
                            Tok::Ident(t) => t.clone(),
                            _ => {
                                i += 1;
                                continue;
                            }
                        };
                        i += 1;
                        let vname = match toks.get(i) {
                            Some(Tok::Ident(n)) => n.clone(),
                            _ => break,
                        };
                        i += 1;
                        while i < toks.len() && toks[i] != Tok::Sym(';') {
                            i += 1;
                        }
                        if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                        let vec_count = if ty.contains("4x4") || ty == "matrix" { 4 } else { 1 };
                        self.cb_vars.insert(
                            vname,
                            CbVar {
                                ty,
                                slot,
                                vec_offset: vec_off,
                                vec_count,
                            },
                        );
                        vec_off += vec_count;
                    }
                    if toks.get(i) == Some(&Tok::Sym('}')) {
                        i += 1;
                    }
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                }
                Tok::Ident(ty) if ty.starts_with("Texture2D") || ty == "SamplerState" => {
                    let is_tex = ty.starts_with("Texture2D");
                    i += 1;
                    if ty.starts_with("Texture2D") && toks.get(i) == Some(&Tok::Sym('<')) {
                        while i < toks.len() && toks[i] != Tok::Sym('>') {
                            i += 1;
                        }
                        i += 1;
                    }
                    let name = match toks.get(i) {
                        Some(Tok::Ident(n)) => n.clone(),
                        _ => return Err("expected resource name"),
                    };
                    i += 1;
                    let mut reg = if is_tex { next_tex_slot } else { next_samp_slot };
                    if toks.get(i) == Some(&Tok::Sym(':')) {
                        i += 1;
                        if toks.get(i) == Some(&Tok::Ident("register".into())) {
                            i += 2; // register (
                            if let Some(Tok::Ident(r)) = toks.get(i) {
                                let num = r.trim_start_matches(|c: char| !c.is_ascii_digit());
                                if let Ok(v) = num.parse::<u32>() {
                                    reg = v;
                                }
                                i += 1;
                            }
                            if toks.get(i) == Some(&Tok::Sym(')')) {
                                i += 1;
                            }
                        }
                    }
                    while i < toks.len() && toks[i] != Tok::Sym(';') {
                        i += 1;
                    }
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                    if is_tex {
                        self.textures.insert(name, reg);
                        next_tex_slot = next_tex_slot.max(reg + 1);
                    } else {
                        self.samplers.insert(name, reg);
                        next_samp_slot = next_samp_slot.max(reg + 1);
                    }
                }
                Tok::Ident(_) => {
                    // Either global variable or function definition
                    let fn_start = i;
                    let ret_ty = match &toks[i] {
                        Tok::Ident(t) => t.clone(),
                        _ => unreachable!(),
                    };
                    i += 1;
                    let name = match toks.get(i) {
                        Some(Tok::Ident(n)) => n.clone(),
                        _ => {
                            i += 1;
                            continue;
                        }
                    };
                    i += 1;
                    if toks.get(i) == Some(&Tok::Sym('(')) {
                        // Function definition
                        let params_start = i;
                        while i < toks.len() && toks[i] != Tok::Sym(')') {
                            i += 1;
                        }
                        if toks.get(i) == Some(&Tok::Sym(')')) {
                            i += 1;
                        }
                        // Skip optional return semantic `: SV_TARGET`
                        let mut ret_sem: Option<String> = None;
                        if toks.get(i) == Some(&Tok::Sym(':')) {
                            i += 1;
                            if let Some(Tok::Ident(s)) = toks.get(i) {
                                ret_sem = Some(s.clone());
                                i += 1;
                            }
                        }
                        if toks.get(i) == Some(&Tok::Sym('{')) {
                            let body_start = i;
                            let mut depth = 1i32;
                            i += 1;
                            while i < toks.len() && depth > 0 {
                                if toks[i] == Tok::Sym('{') {
                                    depth += 1;
                                } else if toks[i] == Tok::Sym('}') {
                                    depth -= 1;
                                }
                                i += 1;
                            }
                            if name == entry {
                                self.setup_io(&toks[fn_start..=params_start.max(fn_start)], toks, params_start, &ret_ty, ret_sem.as_deref())?;
                                return Ok((body_start + 1, i - 1));
                            }
                        } else if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                    } else {
                        // Top-level variable into cb0
                        while i < toks.len() && toks[i] != Tok::Sym(';') {
                            i += 1;
                        }
                        if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                        let vec_count = if ret_ty.contains("4x4") { 4 } else { 1 };
                        self.cb_vars.insert(
                            name,
                            CbVar {
                                ty: ret_ty,
                                slot: 0,
                                vec_offset: global_cb_vec,
                                vec_count,
                            },
                        );
                        global_cb_vec += vec_count;
                    }
                }
                _ => i += 1,
            }
        }
        Err("HLSL entry point not found")
    }

    fn setup_io(
        &mut self,
        _sig: &[Tok],
        all_toks: &[Tok],
        params_open: usize,
        ret_ty: &str,
        ret_sem: Option<&str>,
    ) -> Result<(), &'static str> {
        // Parse parameters inside (...)
        let mut i = params_open + 1;
        let mut in_reg = 0u32;
        while i < all_toks.len() && all_toks[i] != Tok::Sym(')') {
            if all_toks[i] == Tok::Sym(',') {
                i += 1;
                continue;
            }
            let pty = match &all_toks[i] {
                Tok::Ident(t) => t.clone(),
                _ => {
                    i += 1;
                    continue;
                }
            };
            i += 1;
            let pname = match all_toks.get(i) {
                Some(Tok::Ident(n)) => n.clone(),
                _ => break,
            };
            i += 1;
            let mut psem = None;
            if all_toks.get(i) == Some(&Tok::Sym(':')) {
                i += 1;
                if let Some(Tok::Ident(s)) = all_toks.get(i) {
                    psem = Some(s.clone());
                    i += 1;
                }
            }
            if let Some(fields) = self.structs.get(&pty).cloned() {
                for f in &fields {
                    let reg = in_reg;
                    in_reg += 1;
                    let key = format!("{}.{}", pname, f.name);
                    self.field_types.insert(key.clone(), type_width(&f.ty));
                    self.field_inputs.insert(key, reg);
                    self.inputs.push(SignatureParam {
                        semantic_name: f.semantic.clone(),
                        semantic_index: f.sem_idx,
                        system_value: sysval_for_semantic(&f.semantic, self.stage),
                        component_type: 3,
                        register: reg,
                        mask: 0xF,
                        rw_mask: 0xF,
                    });
                }
                self.locals.insert(
                    pname,
                    VarBinding {
                        reg: 0,
                        vec_count: 0,
                        fields: Some(fields),
                    },
                );
            } else {
                let reg = in_reg;
                in_reg += 1;
                let (sn, si) = psem
                    .as_deref()
                    .map(split_semantic)
                    .unwrap_or_else(|| (pname.to_ascii_uppercase(), 0));
                self.field_types.insert(pname.clone(), type_width(&pty));
                self.field_inputs.insert(pname.clone(), reg);
                self.inputs.push(SignatureParam {
                    semantic_name: sn.clone(),
                    semantic_index: si,
                    system_value: sysval_for_semantic(&sn, self.stage),
                    component_type: 3,
                    register: reg,
                    mask: 0xF,
                    rw_mask: 0xF,
                });
            }
        }

        if let Some(fields) = self.structs.get(ret_ty).cloned() {
            for (idx, f) in fields.iter().enumerate() {
                let reg = idx as u32;
                self.outputs.push(SignatureParam {
                    semantic_name: f.semantic.clone(),
                    semantic_index: f.sem_idx,
                    system_value: sysval_for_semantic(&f.semantic, self.stage),
                    component_type: 3,
                    register: reg,
                    mask: 0xF,
                    rw_mask: 0xF,
                });
            }
        } else if ret_ty != "void" {
            let (sn, si) = ret_sem
                .map(split_semantic)
                .unwrap_or_else(|| (if self.stage == ShaderStage::Pixel { "SV_TARGET".into() } else { "SV_POSITION".into() }, 0));
            self.outputs.push(SignatureParam {
                semantic_name: sn.clone(),
                semantic_index: si,
                system_value: sysval_for_semantic(&sn, self.stage),
                component_type: 3,
                register: 0,
                mask: 0xF,
                rw_mask: 0xF,
            });
        }
        Ok(())
    }

    fn compile_block(&mut self, toks: &[Tok]) -> Result<(), &'static str> {
        let mut i = 0usize;
        while i < toks.len() {
            match &toks[i] {
                Tok::Ident(kw) if kw == "return" => {
                    i += 1;
                    let expr_start = i;
                    while i < toks.len() && toks[i] != Tok::Sym(';') {
                        i += 1;
                    }
                    let expr = &toks[expr_start..i];
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                    if let [Tok::Ident(vname)] = expr {
                        if let Some(binding) = self.locals.get(vname).cloned() {
                            if let Some(fields) = binding.fields {
                                for (k, _) in fields.iter().enumerate() {
                                    push_inst(
                                        &mut self.code,
                                        OP_MOV,
                                        false,
                                        &[enc_output(k as u32, 0xF), enc_temp(binding.reg + k as u32, swz_id(), false)],
                                    );
                                }
                                push_inst(&mut self.code, OP_RET, false, &[]);
                                continue;
                            }
                        }
                    }
                    let val = self.compile_expr(expr)?;
                    push_inst(&mut self.code, OP_MOV, false, &[enc_output(0, 0xF), val]);
                    push_inst(&mut self.code, OP_RET, false, &[]);
                }
                Tok::Ident(kw) if kw == "discard" => {
                    i += 1;
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                    push_inst_flags(&mut self.code, OP_DISCARD, true, &[enc_imm([1.0, 0.0, 0.0, 0.0])]);
                }
                Tok::Ident(kw) if kw == "if" => {
                    i += 1;
                    if toks.get(i) != Some(&Tok::Sym('(')) {
                        return Err("expected '(' after if");
                    }
                    i += 1;
                    let cond_start = i;
                    let mut pdepth = 1i32;
                    while i < toks.len() && pdepth > 0 {
                        if toks[i] == Tok::Sym('(') {
                            pdepth += 1;
                        } else if toks[i] == Tok::Sym(')') {
                            pdepth -= 1;
                        }
                        if pdepth > 0 {
                            i += 1;
                        }
                    }
                    let cond_expr = &toks[cond_start..i];
                    i += 1;
                    let cond_op = self.compile_expr(cond_expr)?;
                    push_inst_flags(&mut self.code, OP_IF, true, &[cond_op]);

                    if toks.get(i) == Some(&Tok::Sym('{')) {
                        let bstart = i + 1;
                        let mut bdepth = 1i32;
                        i += 1;
                        while i < toks.len() && bdepth > 0 {
                            if toks[i] == Tok::Sym('{') {
                                bdepth += 1;
                            } else if toks[i] == Tok::Sym('}') {
                                bdepth -= 1;
                            }
                            i += 1;
                        }
                        self.compile_block(&toks[bstart..i - 1])?;
                    }
                    if toks.get(i) == Some(&Tok::Ident("else".into())) {
                        i += 1;
                        push_inst(&mut self.code, OP_ELSE, false, &[]);
                        if toks.get(i) == Some(&Tok::Sym('{')) {
                            let bstart = i + 1;
                            let mut bdepth = 1i32;
                            i += 1;
                            while i < toks.len() && bdepth > 0 {
                                if toks[i] == Tok::Sym('{') {
                                    bdepth += 1;
                                } else if toks[i] == Tok::Sym('}') {
                                    bdepth -= 1;
                                }
                                i += 1;
                            }
                            self.compile_block(&toks[bstart..i - 1])?;
                        }
                    }
                    push_inst(&mut self.code, OP_ENDIF, false, &[]);
                }
                Tok::Ident(first) if is_type_name(first) || self.structs.contains_key(first) => {
                    let ty = first.clone();
                    i += 1;
                    let vname = match toks.get(i) {
                        Some(Tok::Ident(n)) => n.clone(),
                        _ => return Err("expected variable name"),
                    };
                    i += 1;
                    if let Some(fields) = self.structs.get(&ty).cloned() {
                        let base = self.alloc_temp_block(fields.len() as u32);
                        for (k, f) in fields.iter().enumerate() {
                            let key = format!("{}.{}", vname, f.name);
                            self.field_types.insert(key.clone(), type_width(&f.ty));
                            self.field_outputs.insert(key, base + k as u32);
                        }
                        self.locals.insert(
                            vname,
                            VarBinding {
                                reg: base,
                                vec_count: fields.len() as u32,
                                fields: Some(fields),
                            },
                        );
                        while i < toks.len() && toks[i] != Tok::Sym(';') {
                            i += 1;
                        }
                        if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                    } else {
                        let vec_count = if ty.contains("4x4") { 4 } else { 1 };
                        let base = self.alloc_temp_block(vec_count);
                        self.field_types.insert(vname.clone(), type_width(&ty));
                        self.locals.insert(
                            vname,
                            VarBinding {
                                reg: base,
                                vec_count,
                                fields: None,
                            },
                        );
                        if toks.get(i) == Some(&Tok::Sym('=')) {
                            i += 1;
                            let estart = i;
                            while i < toks.len() && toks[i] != Tok::Sym(';') {
                                i += 1;
                            }
                            let rhs = self.compile_expr(&toks[estart..i])?;
                            push_inst(&mut self.code, OP_MOV, false, &[enc_temp(base, 0xF, true), rhs]);
                        }
                        if toks.get(i) == Some(&Tok::Sym(';')) {
                            i += 1;
                        }
                    }
                }
                _ => {
                    // Assignment `lhs = rhs;`
                    let start = i;
                    while i < toks.len() && toks[i] != Tok::Sym(';') {
                        i += 1;
                    }
                    let stmt = &toks[start..i];
                    if toks.get(i) == Some(&Tok::Sym(';')) {
                        i += 1;
                    }
                    if let Some(eq_pos) = stmt.iter().position(|t| *t == Tok::Sym('=')) {
                        let rhs = self.compile_expr(&stmt[eq_pos + 1..])?;
                        let lhs = &stmt[..eq_pos];
                        self.emit_assign(lhs, rhs)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn emit_assign(&mut self, lhs: &[Tok], rhs: EncOp) -> Result<(), &'static str> {
        if let [Tok::Ident(v)] = lhs {
            if let Some(b) = self.locals.get(v) {
                push_inst(&mut self.code, OP_MOV, false, &[enc_temp(b.reg, 0xF, true), rhs]);
                return Ok(());
            }
        }
        if let [Tok::Ident(v), Tok::Sym('.'), Tok::Ident(f)] = lhs {
            if let Some(&reg) = self.field_outputs.get(&format!("{}.{}", v, f)) {
                push_inst(&mut self.code, OP_MOV, false, &[enc_temp(reg, 0xF, true), rhs]);
                return Ok(());
            }
            if let Some(b) = self.locals.get(v) {
                if let Some((_, mask)) = parse_swizzle_str(f) {
                    push_inst(&mut self.code, OP_MOV, false, &[enc_temp(b.reg, mask, true), rhs]);
                    return Ok(());
                }
            }
        }
        if let [Tok::Ident(v), Tok::Sym('.'), Tok::Ident(f), Tok::Sym('.'), Tok::Ident(swz)] = lhs {
            if let Some(&reg) = self.field_outputs.get(&format!("{}.{}", v, f)) {
                if let Some((_, mask)) = parse_swizzle_str(swz) {
                    push_inst(&mut self.code, OP_MOV, false, &[enc_temp(reg, mask, true), rhs]);
                    return Ok(());
                }
            }
        }
        Err("unsupported assignment target in HLSL")
    }

    fn compile_expr(&mut self, toks: &[Tok]) -> Result<EncOp, &'static str> {
        self.compile_cmp(toks).map(|(op, _)| op)
    }

    fn compile_cmp(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        let (lhs, mut pos) = self.compile_add(toks)?;
        if pos < toks.len() {
            let op_code = match &toks[pos] {
                Tok::Sym('<') => Some(OP_LT),
                Tok::Ge => Some(OP_GE),
                Tok::EqEq => Some(OP_EQ),
                Tok::Ne => Some(OP_NE),
                Tok::Sym('>') => {
                    pos += 1;
                    let (rhs, next) = self.compile_add(&toks[pos..])?;
                    let dst = self.alloc_temp();
                    push_inst(&mut self.code, OP_LT, false, &[enc_temp(dst, 0xF, true), rhs, lhs]);
                    return Ok((enc_temp(dst, swz_id(), false), pos + next));
                }
                Tok::Le => {
                    pos += 1;
                    let (rhs, next) = self.compile_add(&toks[pos..])?;
                    let dst = self.alloc_temp();
                    push_inst(&mut self.code, OP_GE, false, &[enc_temp(dst, 0xF, true), rhs, lhs]);
                    return Ok((enc_temp(dst, swz_id(), false), pos + next));
                }
                _ => None,
            };
            if let Some(code) = op_code {
                pos += 1;
                let (rhs, next) = self.compile_add(&toks[pos..])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, code, false, &[enc_temp(dst, 0xF, true), lhs, rhs]);
                return Ok((enc_temp(dst, swz_id(), false), pos + next));
            }
        }
        Ok((lhs, pos))
    }

    fn compile_add(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        let (mut lhs, mut pos) = self.compile_mul(toks)?;
        while pos < toks.len() {
            match &toks[pos] {
                Tok::Sym('+') => {
                    pos += 1;
                    let (rhs, next) = self.compile_mul(&toks[pos..])?;
                    pos += next;
                    let dst = self.alloc_temp();
                    push_inst(&mut self.code, OP_ADD, false, &[enc_temp(dst, 0xF, true), lhs, rhs]);
                    lhs = enc_temp(dst, swz_id(), false);
                }
                Tok::Sym('-') => {
                    pos += 1;
                    let (rhs, next) = self.compile_mul(&toks[pos..])?;
                    pos += next;
                    let dst = self.alloc_temp();
                    push_inst(
                        &mut self.code,
                        OP_ADD,
                        false,
                        &[enc_temp(dst, 0xF, true), lhs, enc_with_neg(rhs)],
                    );
                    lhs = enc_temp(dst, swz_id(), false);
                }
                _ => break,
            }
        }
        Ok((lhs, pos))
    }

    fn compile_mul(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        let (mut lhs, mut pos) = self.compile_unary(toks)?;
        while pos < toks.len() {
            match &toks[pos] {
                Tok::Sym('*') => {
                    pos += 1;
                    let (rhs, next) = self.compile_unary(&toks[pos..])?;
                    pos += next;
                    let dst = self.alloc_temp();
                    push_inst(&mut self.code, OP_MUL, false, &[enc_temp(dst, 0xF, true), lhs, rhs]);
                    lhs = enc_temp(dst, swz_id(), false);
                }
                Tok::Sym('/') => {
                    pos += 1;
                    let (rhs, next) = self.compile_unary(&toks[pos..])?;
                    pos += next;
                    let dst = self.alloc_temp();
                    push_inst(&mut self.code, OP_DIV, false, &[enc_temp(dst, 0xF, true), lhs, rhs]);
                    lhs = enc_temp(dst, swz_id(), false);
                }
                _ => break,
            }
        }
        Ok((lhs, pos))
    }

    fn compile_unary(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        if let Some(Tok::Sym('-')) = toks.first() {
            let (inner, next) = self.compile_unary(&toks[1..])?;
            return Ok((enc_with_neg(inner), next + 1));
        }
        self.compile_postfix(toks)
    }

    fn compile_postfix(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        let (mut base, mut pos) = self.compile_primary(toks)?;
        while pos < toks.len() {
            if toks[pos] == Tok::Sym('.') {
                if let Some(Tok::Ident(member)) = toks.get(pos + 1) {
                    if let Some((swz, _)) = parse_swizzle_str(member) {
                        let dst = self.alloc_temp();
                        let src = enc_op_with_swizzle(base, swz);
                        push_inst(&mut self.code, OP_MOV, false, &[enc_temp(dst, 0xF, true), src]);
                        base = enc_temp(dst, swz_id(), false);
                        pos += 2;
                        continue;
                    }
                }
            }
            break;
        }
        Ok((base, pos))
    }

    fn split_args<'a>(&self, toks: &'a [Tok]) -> Vec<&'a [Tok]> {
        let mut args = Vec::new();
        let mut start = 0usize;
        let mut depth = 0i32;
        for (idx, t) in toks.iter().enumerate() {
            match t {
                Tok::Sym('(') => depth += 1,
                Tok::Sym(')') => depth -= 1,
                Tok::Sym(',') if depth == 0 => {
                    args.push(&toks[start..idx]);
                    start = idx + 1;
                }
                _ => {}
            }
        }
        if start < toks.len() {
            args.push(&toks[start..]);
        }
        args
    }

    fn compile_primary(&mut self, toks: &[Tok]) -> Result<(EncOp, usize), &'static str> {
        let Some(first) = toks.first() else {
            return Err("unexpected end of HLSL expression");
        };
        match first {
            Tok::Sym('(') => {
                // Check for cast like `(float4)expr` or grouped `(expr)`
                if let [Tok::Sym('('), Tok::Ident(cast_ty), Tok::Sym(')'), ..] = toks {
                    if is_type_name(cast_ty) {
                        let (inner, next) = self.compile_unary(&toks[3..])?;
                        return Ok((inner, 3 + next));
                    }
                }
                let mut depth = 1i32;
                let mut i = 1usize;
                while i < toks.len() && depth > 0 {
                    if toks[i] == Tok::Sym('(') {
                        depth += 1;
                    } else if toks[i] == Tok::Sym(')') {
                        depth -= 1;
                    }
                    if depth > 0 {
                        i += 1;
                    }
                }
                let inner = self.compile_expr(&toks[1..i])?;
                Ok((inner, i + 1))
            }
            Tok::Num(n) => {
                let v: f32 = n.parse().unwrap_or(0.0);
                Ok((enc_imm([v, v, v, v]), 1))
            }
            Tok::Ident(name) => {
                // Method call `tex.Sample(samp, uv)`
                if let [Tok::Ident(obj), Tok::Sym('.'), Tok::Ident(meth), Tok::Sym('('), ..] = toks {
                    if meth == "Sample" || meth == "SampleLevel" {
                        if let Some(&tex_slot) = self.textures.get(obj) {
                            let mut depth = 1i32;
                            let mut i = 4usize;
                            while i < toks.len() && depth > 0 {
                                if toks[i] == Tok::Sym('(') {
                                    depth += 1;
                                } else if toks[i] == Tok::Sym(')') {
                                    depth -= 1;
                                }
                                if depth > 0 {
                                    i += 1;
                                }
                            }
                            let args = self.split_args(&toks[4..i]);
                            if args.len() >= 2 {
                                let samp_slot = match args[0] {
                                    [Tok::Ident(sn)] => self.samplers.get(sn).copied().unwrap_or(0),
                                    _ => 0,
                                };
                                let uv = self.compile_expr(args[1])?;
                                let dst = self.alloc_temp();
                                push_inst(
                                    &mut self.code,
                                    OP_SAMPLE,
                                    false,
                                    &[
                                        enc_temp(dst, 0xF, true),
                                        uv,
                                        enc_resource(tex_slot),
                                        enc_sampler(samp_slot),
                                    ],
                                );
                                return Ok((enc_temp(dst, swz_id(), false), i + 1));
                            }
                        }
                    }
                }

                // `tex.Load(int3(x,y,0))`
                if let [Tok::Ident(obj), Tok::Sym('.'), Tok::Ident(meth), Tok::Sym('('), ..] = toks {
                    if meth == "Load" {
                        if let Some(&tex_slot) = self.textures.get(obj) {
                            let mut depth = 1i32;
                            let mut i = 4usize;
                            while i < toks.len() && depth > 0 {
                                if toks[i] == Tok::Sym('(') {
                                    depth += 1;
                                } else if toks[i] == Tok::Sym(')') {
                                    depth -= 1;
                                }
                                if depth > 0 {
                                    i += 1;
                                }
                            }
                            let coord = self.compile_expr(&toks[4..i])?;
                            let dst = self.alloc_temp();
                            push_inst(
                                &mut self.code,
                                OP_LD,
                                false,
                                &[enc_temp(dst, 0xF, true), coord, enc_resource(tex_slot)],
                            );
                            return Ok((enc_temp(dst, swz_id(), false), i + 1));
                        }
                    }
                }

                // Function or constructor call `fn(args...)`
                if toks.get(1) == Some(&Tok::Sym('(')) {
                    let mut depth = 1i32;
                    let mut i = 2usize;
                    while i < toks.len() && depth > 0 {
                        if toks[i] == Tok::Sym('(') {
                            depth += 1;
                        } else if toks[i] == Tok::Sym(')') {
                            depth -= 1;
                        }
                        if depth > 0 {
                            i += 1;
                        }
                    }
                    let args = self.split_args(&toks[2..i]);
                    let res = self.compile_call(name, &args)?;
                    return Ok((res, i + 1));
                }

                // Struct field access `input.pos`
                if let [Tok::Ident(obj), Tok::Sym('.'), Tok::Ident(field), ..] = toks {
                    let key = format!("{}.{}", obj, field);
                    if let Some(&reg) = self.field_inputs.get(&key) {
                        return Ok((enc_input(reg, swz_id()), 3));
                    }
                    if let Some(&reg) = self.field_outputs.get(&key) {
                        return Ok((enc_temp(reg, swz_id(), false), 3));
                    }
                }

                // Local variable
                if let Some(b) = self.locals.get(name) {
                    return Ok((enc_temp(b.reg, swz_id(), false), 1));
                }

                // Input scalar/vec parameter
                if let Some(&reg) = self.field_inputs.get(name) {
                    return Ok((enc_input(reg, swz_id()), 1));
                }

                // CBuffer variable
                if let Some(cb) = self.cb_vars.get(name).cloned() {
                    return Ok((enc_cb(cb.slot, cb.vec_offset, swz_id()), 1));
                }

                Err("unknown identifier in HLSL")
            }
            _ => Err("unexpected token in HLSL expression"),
        }
    }

    fn compile_call(&mut self, name: &str, args: &[&[Tok]]) -> Result<EncOp, &'static str> {
        match name {
            "float4" | "float3" | "float2" | "float" => {
                let dst = self.alloc_temp();
                let mut lane = 0usize;
                for arg in args {
                    if lane >= 4 {
                        break;
                    }
                    let op = self.compile_expr(arg)?;
                    let width = self.expr_width(arg);
                    let w = width.min(4 - lane);
                    for k in 0..w {
                        let src_swz = (k as u8) | ((k as u8) << 2) | ((k as u8) << 4) | ((k as u8) << 6);
                        let src = enc_op_with_swizzle(op.clone(), src_swz);
                        push_inst(
                            &mut self.code,
                            OP_MOV,
                            false,
                            &[enc_temp(dst, 1 << (lane + k), true), src],
                        );
                    }
                    lane += w;
                }
                if lane == 1 && args.len() == 1 {
                    let op = enc_temp(dst, 0x00, false);
                    push_inst(&mut self.code, OP_MOV, false, &[enc_temp(dst, 0xF, true), op]);
                } else {
                    while lane < 4 {
                        let fill = if lane == 3 { 1.0 } else { 0.0 };
                        push_inst(
                            &mut self.code,
                            OP_MOV,
                            false,
                            &[enc_temp(dst, 1 << lane, true), enc_imm([fill; 4])],
                        );
                        lane += 1;
                    }
                }
                Ok(enc_temp(dst, swz_id(), false))
            }
            "int3" | "int2" => self.compile_call("float4", args),
            "mul" if args.len() == 2 => {
                // Support `mul(vec, mat)` or `mul(mat, vec)`.
                if let [Tok::Ident(mname)] = args[1] {
                    if let Some(cb) = self.cb_vars.get(mname).cloned() {
                        if cb.vec_count == 4 {
                            let v = self.compile_expr(args[0])?;
                            return Ok(self.emit_vec_mat_mul(v, &cb));
                        }
                    }
                }
                if let [Tok::Ident(mname)] = args[0] {
                    if let Some(cb) = self.cb_vars.get(mname).cloned() {
                        if cb.vec_count == 4 {
                            let v = self.compile_expr(args[1])?;
                            return Ok(self.emit_mat_vec_mul(&cb, v));
                        }
                    }
                }
                let a = self.compile_expr(args[0])?;
                let b = self.compile_expr(args[1])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MUL, false, &[enc_temp(dst, 0xF, true), a, b]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "dot" if args.len() == 2 => {
                let a = self.compile_expr(args[0])?;
                let b = self.compile_expr(args[1])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_DP3, false, &[enc_temp(dst, 0xF, true), a, b]);
                Ok(enc_temp(dst, 0x00, false))
            }
            "saturate" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MOV, true, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "clamp" if args.len() == 3 => {
                let x = self.compile_expr(args[0])?;
                let lo = self.compile_expr(args[1])?;
                let hi = self.compile_expr(args[2])?;
                let t = self.alloc_temp();
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MAX, false, &[enc_temp(t, 0xF, true), x, lo]);
                push_inst(
                    &mut self.code,
                    OP_MIN,
                    false,
                    &[enc_temp(dst, 0xF, true), enc_temp(t, swz_id(), false), hi],
                );
                Ok(enc_temp(dst, swz_id(), false))
            }
            "lerp" if args.len() == 3 => {
                let a = self.compile_expr(args[0])?;
                let b = self.compile_expr(args[1])?;
                let s = self.compile_expr(args[2])?;
                let diff = self.alloc_temp();
                let dst = self.alloc_temp();
                push_inst(
                    &mut self.code,
                    OP_ADD,
                    false,
                    &[enc_temp(diff, 0xF, true), b, enc_with_neg(a.clone())],
                );
                push_inst(
                    &mut self.code,
                    OP_MAD,
                    false,
                    &[enc_temp(dst, 0xF, true), enc_temp(diff, swz_id(), false), s, a],
                );
                Ok(enc_temp(dst, swz_id(), false))
            }
            "min" if args.len() == 2 => {
                let a = self.compile_expr(args[0])?;
                let b = self.compile_expr(args[1])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MIN, false, &[enc_temp(dst, 0xF, true), a, b]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "max" if args.len() == 2 => {
                let a = self.compile_expr(args[0])?;
                let b = self.compile_expr(args[1])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MAX, false, &[enc_temp(dst, 0xF, true), a, b]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "abs" if args.len() == 1 => {
                let mut a = self.compile_expr(args[0])?;
                a.words[0] |= 1 << 31;
                a.words.insert(1, 1 | (2 << 6));
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_MOV, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "sqrt" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_SQRT, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "rsqrt" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_RSQ, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "normalize" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let d = self.alloc_temp();
                let r = self.alloc_temp();
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_DP3, false, &[enc_temp(d, 0x1, true), a.clone(), a.clone()]);
                push_inst(&mut self.code, OP_RSQ, false, &[enc_temp(r, 0x1, true), enc_temp(d, 0x00, false)]);
                push_inst(&mut self.code, OP_MUL, false, &[enc_temp(dst, 0xF, true), a, enc_temp(r, 0x00, false)]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "length" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let d = self.alloc_temp();
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_DP3, false, &[enc_temp(d, 0x1, true), a.clone(), a]);
                push_inst(&mut self.code, OP_SQRT, false, &[enc_temp(dst, 0xF, true), enc_temp(d, 0x00, false)]);
                Ok(enc_temp(dst, 0x00, false))
            }
            "sin" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_SINCOS, false, &[enc_temp(dst, 0xF, true), enc_null(), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "cos" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_SINCOS, false, &[enc_null(), enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "frac" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_FRC, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "floor" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_ROUND_NI, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            "ceil" if args.len() == 1 => {
                let a = self.compile_expr(args[0])?;
                let dst = self.alloc_temp();
                push_inst(&mut self.code, OP_ROUND_PI, false, &[enc_temp(dst, 0xF, true), a]);
                Ok(enc_temp(dst, swz_id(), false))
            }
            _ => Err("unsupported HLSL intrinsic"),
        }
    }

    fn emit_mat_vec_mul(&mut self, mat: &CbVar, v: EncOp) -> EncOp {
        let dst = self.alloc_temp();
        for row in 0..4u32 {
            push_inst(
                &mut self.code,
                OP_DP4,
                false,
                &[
                    enc_temp(dst, 1 << row, true),
                    enc_cb(mat.slot, mat.vec_offset + row, swz_id()),
                    v.clone(),
                ],
            );
        }
        enc_temp(dst, swz_id(), false)
    }

    fn emit_vec_mat_mul(&mut self, v: EncOp, mat: &CbVar) -> EncOp {
        // out = v.x*row0 + v.y*row1 + v.z*row2 + v.w*row3
        let dst = self.alloc_temp();
        push_inst(
            &mut self.code,
            OP_MUL,
            false,
            &[
                enc_temp(dst, 0xF, true),
                enc_op_with_swizzle(v.clone(), 0x00),
                enc_cb(mat.slot, mat.vec_offset, swz_id()),
            ],
        );
        for row in 1..4u32 {
            let swz = (row as u8) | ((row as u8) << 2) | ((row as u8) << 4) | ((row as u8) << 6);
            push_inst(
                &mut self.code,
                OP_MAD,
                false,
                &[
                    enc_temp(dst, 0xF, true),
                    enc_op_with_swizzle(v.clone(), swz),
                    enc_cb(mat.slot, mat.vec_offset + row, swz_id()),
                    enc_temp(dst, swz_id(), false),
                ],
            );
        }
        enc_temp(dst, swz_id(), false)
    }
}

fn enc_op_with_swizzle(mut op: EncOp, swz: u8) -> EncOp {
    op.words[0] = (op.words[0] & !(0xFF << 4)) | (u32::from(swz) << 4);
    op
}

fn is_type_name(s: &str) -> bool {
    matches!(
        s,
        "float"
            | "float2"
            | "float3"
            | "float4"
            | "float4x4"
            | "matrix"
            | "half"
            | "half2"
            | "half3"
            | "half4"
            | "int"
            | "int2"
            | "int3"
            | "int4"
            | "uint"
            | "bool"
    )
}

fn type_width(s: &str) -> usize {
    if s.ends_with('4') || s == "matrix" {
        4
    } else if s.ends_with('3') {
        3
    } else if s.ends_with('2') {
        2
    } else {
        1
    }
}

impl HlslCompiler {
    fn expr_width(&self, toks: &[Tok]) -> usize {
        if let [Tok::Ident(n), ..] = toks {
            match n.as_str() {
                "float4" | "mul" => return 4,
                "float3" | "int3" => return 3,
                "float2" | "int2" => return 2,
                "float" | "dot" | "length" => return 1,
                _ => {}
            }
        }
        if let [Tok::Ident(obj), Tok::Sym('.'), Tok::Ident(field)] = toks {
            if let Some(&w) = self.field_types.get(&format!("{}.{}", obj, field)) {
                return w;
            }
            if let Some((_, _)) = parse_swizzle_str(field) {
                return field.len();
            }
        }
        if let [Tok::Ident(name)] = toks {
            if let Some(&w) = self.field_types.get(name) {
                return w;
            }
            if let Some(cb) = self.cb_vars.get(name) {
                return type_width(&cb.ty);
            }
        }
        if let Some(Tok::Ident(swz)) = toks.last() {
            if toks.len() >= 3
                && toks[toks.len() - 2] == Tok::Sym('.')
                && swz.len() <= 4
                && swz
                    .bytes()
                    .all(|b| matches!(b, b'x' | b'y' | b'z' | b'w' | b'r' | b'g' | b'b' | b'a'))
            {
                return swz.len();
            }
        }
        1
    }
}

fn encode_sig_chunk(params: &[SignatureParam]) -> Vec<u8> {
    let mut chunk = Vec::new();
    let count = params.len() as u32;
    chunk.extend_from_slice(&count.to_le_bytes());
    chunk.extend_from_slice(&8u32.to_le_bytes());
    let mut strings = Vec::new();
    let str_base = 8 + params.len() * 24;
    for p in params {
        let name_off = (str_base + strings.len()) as u32;
        strings.extend_from_slice(p.semantic_name.as_bytes());
        strings.push(0);
        chunk.extend_from_slice(&name_off.to_le_bytes());
        chunk.extend_from_slice(&p.semantic_index.to_le_bytes());
        chunk.extend_from_slice(&p.system_value.to_le_bytes());
        chunk.extend_from_slice(&p.component_type.to_le_bytes());
        chunk.extend_from_slice(&p.register.to_le_bytes());
        chunk.push(p.mask);
        chunk.push(p.rw_mask);
        chunk.extend_from_slice(&0u16.to_le_bytes());
    }
    chunk.extend_from_slice(&strings);
    while chunk.len() % 4 != 0 {
        chunk.push(0);
    }
    chunk
}

pub fn compile_hlsl(source: &str, entry: &str, target: &str) -> Result<Vec<u8>, &'static str> {
    let stage = if target.starts_with("ps_") {
        ShaderStage::Pixel
    } else if target.starts_with("vs_") {
        ShaderStage::Vertex
    } else if target.starts_with("gs_") {
        ShaderStage::Geometry
    } else if target.starts_with("cs_") {
        return Err("compute HLSL compiler not implemented");
    } else {
        return Err("unsupported shader target");
    };

    let toks = tokenize(source);
    let mut comp = HlslCompiler::new(stage);
    let (body_start, body_end) = comp.parse_top_level(&toks, entry)?;
    comp.compile_block(&toks[body_start..body_end])?;

    let ver = ((stage as u32) << 16) | (4 << 4);
    let mut shdr_words = vec![ver, 0, OP_DCL_TEMPS | (2 << 24), comp.next_temp.max(1)];
    shdr_words.extend_from_slice(&comp.code);
    shdr_words.push(OP_RET | (1 << 24));
    shdr_words[1] = shdr_words.len() as u32;

    let mut shdr_bytes = Vec::with_capacity(shdr_words.len() * 4);
    for w in shdr_words {
        shdr_bytes.extend_from_slice(&w.to_le_bytes());
    }

    let isgn = encode_sig_chunk(&comp.inputs);
    let osgn = encode_sig_chunk(&comp.outputs);
    let chunks: [(&[u8; 4], &[u8]); 3] = [(b"ISGN", &isgn), (b"OSGN", &osgn), (b"SHDR", &shdr_bytes)];

    let header_len = 32 + chunks.len() * 4;
    let total_len = header_len + chunks.iter().map(|(_, c)| 8 + c.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(b"DXBC");
    out.extend_from_slice(&[0u8; 16]); // checksum placeholder
    out.extend_from_slice(&1u32.to_le_bytes()); // version
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
    let mut cur_off = header_len as u32;
    for (_, c) in chunks {
        out.extend_from_slice(&cur_off.to_le_bytes());
        cur_off += 8 + c.len() as u32;
    }
    for (tag, c) in chunks {
        out.extend_from_slice(tag);
        out.extend_from_slice(&(c.len() as u32).to_le_bytes());
        out.extend_from_slice(c);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_and_executes_vs_and_ps() {
        let vs_src = r#"
            cbuffer Frame : register(b0) { float4x4 mvp; };
            struct VSIn { float3 pos : POSITION; float4 col : COLOR; };
            struct VSOut { float4 pos : SV_POSITION; float4 col : COLOR; };
            VSOut VSMain(VSIn input) {
                VSOut o;
                o.pos = mul(float4(input.pos, 1.0), mvp);
                o.col = input.col;
                return o;
            }
        "#;
        let ps_src = r#"
            struct PSIn { float4 pos : SV_POSITION; float4 col : COLOR; };
            float4 PSMain(PSIn input) : SV_TARGET {
                return input.col * float4(0.5, 1.0, 1.0, 1.0);
            }
        "#;
        let vs_bytes = compile_hlsl(vs_src, "VSMain", "vs_4_0").unwrap();
        let ps_bytes = compile_hlsl(ps_src, "PSMain", "ps_4_0").unwrap();
        let vs = parse(&vs_bytes).unwrap();
        let ps = parse(&ps_bytes).unwrap();

        assert_eq!(vs.stage, ShaderStage::Vertex);
        assert_eq!(ps.stage, ShaderStage::Pixel);

        // 2x scale on x,y
        let mut cb = Vec::new();
        for f in [
            2.0f32, 0.0, 0.0, 0.0, //
            0.0, 2.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ] {
            cb.extend_from_slice(&f.to_le_bytes());
        }
        let env = ExecutionEnv {
            cbuffers: &[&cb],
            textures: &[],
            samplers: &[],
        };
        let mut vm = VmState::new(vs.temp_count);
        vm.set_input(0, Vec4::new(0.25, -0.5, 0.3, 1.0));
        vm.set_input(1, Vec4::new(1.0, 0.4, 0.2, 1.0));
        vm.execute(&vs, &env);
        let pos = vm.output_vec4(0);
        let col = vm.output_vec4(1);
        assert!((pos.x - 0.5).abs() < 1e-5);
        assert!((pos.y + 1.0).abs() < 1e-5);
        assert!((col.y - 0.4).abs() < 1e-5);

        let mut pvm = VmState::new(ps.temp_count);
        pvm.set_input(1, col);
        pvm.execute(&ps, &env);
        let out = pvm.output_vec4(0);
        assert!((out.x - 0.5).abs() < 1e-5);
        assert!((out.y - 0.4).abs() < 1e-5);
    }
}
