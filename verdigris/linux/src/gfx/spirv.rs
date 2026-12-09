//! Pure-Rust SPIR-V 1.0 binary emitter & shader compilers for Vulkan 1.1:
//! - Direct3D 10/11/12 DXBC SM4/SM5 (VS, PS, CS) -> SPIR-V 1.0
//! - Direct3D 9 Fixed-Function Pipeline (VS + PS) -> SPIR-V 1.0
//! - Direct3D 9 Shader Model 2.0/3.0 (VS + PS) -> SPIR-V 1.0
//!
//! All compilers target one unified Descriptor Set 0 layout:
//! - Bindings `0..8`: Vertex / Compute Constant Buffers (`cb0..cb7`, `Block`)
//! - Bindings `8..16`: Pixel Constant Buffers (`cb0..cb7`, `Block`)
//! - Bindings `16..32`: Sampled 2D Textures (`t0..t15`)
//! - Bindings `32..48`: Samplers (`s0..s15`)
//! - Bindings `48..56`: Storage Buffers / UAVs (`u0..u7`, `BufferBlock`)

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::gfx::dxbc::{self, Opcode, Operand, RegFile, RegMod, ShaderStage};

const SPIRV_MAGIC: u32 = 0x0723_0203;
const SPIRV_VERSION_1_0: u32 = 0x0001_0000;

// SPIR-V Opcodes
const OP_CAPABILITY: u16 = 17;
const OP_EXT_INST_IMPORT: u16 = 11;
const OP_EXT_INST: u16 = 12;
const OP_MEMORY_MODEL: u16 = 14;
const OP_ENTRY_POINT: u16 = 15;
const OP_EXECUTION_MODE: u16 = 16;
const OP_TYPE_VOID: u16 = 19;
const OP_TYPE_BOOL: u16 = 20;
const OP_TYPE_INT: u16 = 21;
const OP_TYPE_FLOAT: u16 = 22;
const OP_TYPE_VECTOR: u16 = 23;
const OP_TYPE_IMAGE: u16 = 25;
const OP_TYPE_SAMPLER: u16 = 26;
const OP_TYPE_SAMPLED_IMAGE: u16 = 27;
const OP_TYPE_ARRAY: u16 = 28;
const OP_TYPE_RUNTIME_ARRAY: u16 = 29;
const OP_TYPE_STRUCT: u16 = 30;
const OP_TYPE_POINTER: u16 = 32;
const OP_TYPE_FUNCTION: u16 = 33;
const OP_CONSTANT_TRUE: u16 = 41;
const OP_CONSTANT_FALSE: u16 = 42;
const OP_CONSTANT: u16 = 43;
const OP_CONSTANT_COMPOSITE: u16 = 44;
const OP_FUNCTION: u16 = 54;
const OP_FUNCTION_END: u16 = 56;
const OP_VARIABLE: u16 = 59;
const OP_LOAD: u16 = 61;
const OP_STORE: u16 = 62;
const OP_ACCESS_CHAIN: u16 = 65;
const OP_DECORATE: u16 = 71;
const OP_MEMBER_DECORATE: u16 = 72;
const OP_VECTOR_SHUFFLE: u16 = 79;
const OP_COMPOSITE_CONSTRUCT: u16 = 80;
const OP_COMPOSITE_EXTRACT: u16 = 81;
const OP_SAMPLED_IMAGE: u16 = 86;
const OP_IMAGE_SAMPLE_IMPLICIT_LOD: u16 = 87;
const OP_IMAGE_SAMPLE_EXPLICIT_LOD: u16 = 88;
const OP_IMAGE_FETCH: u16 = 95;
const OP_CONVERT_F_TO_U: u16 = 109;
const OP_CONVERT_F_TO_S: u16 = 110;
const OP_CONVERT_S_TO_F: u16 = 111;
const OP_CONVERT_U_TO_F: u16 = 112;
const OP_BITCAST: u16 = 124;
const OP_S_NEGATE: u16 = 126;
const OP_F_NEGATE: u16 = 127;
const OP_I_ADD: u16 = 128;
const OP_F_ADD: u16 = 129;
const OP_F_SUB: u16 = 131;
const OP_I_MUL: u16 = 132;
const OP_F_MUL: u16 = 133;
const OP_F_DIV: u16 = 136;
const OP_DOT: u16 = 148;
const OP_ANY: u16 = 154;
const OP_SELECT: u16 = 169;
const OP_I_EQUAL: u16 = 170;
const OP_I_NOT_EQUAL: u16 = 171;
const OP_S_LESS_THAN: u16 = 177;
const OP_S_GREATER_EQUAL: u16 = 179;
const OP_F_ORD_EQUAL: u16 = 180;
const OP_F_UNORD_NOT_EQUAL: u16 = 183;
const OP_F_ORD_LESS_THAN: u16 = 184;
const OP_F_ORD_GREATER_EQUAL: u16 = 190;
const OP_SHIFT_RIGHT_LOGICAL: u16 = 194;
const OP_SHIFT_RIGHT_ARITHMETIC: u16 = 195;
const OP_SHIFT_LEFT_LOGICAL: u16 = 196;
const OP_BITWISE_OR: u16 = 197;
const OP_BITWISE_XOR: u16 = 198;
const OP_BITWISE_AND: u16 = 199;
const OP_NOT: u16 = 200;
const OP_LOOP_MERGE: u16 = 246;
const OP_SELECTION_MERGE: u16 = 247;
const OP_LABEL: u16 = 248;
const OP_BRANCH: u16 = 249;
const OP_BRANCH_CONDITIONAL: u16 = 250;
const OP_KILL: u16 = 252;
const OP_RETURN: u16 = 253;

// GLSL.std.450 instructions
const GLSL_ROUND_EVEN: u32 = 2;
const GLSL_TRUNC: u32 = 3;
const GLSL_FABS: u32 = 4;
const GLSL_FLOOR: u32 = 8;
const GLSL_CEIL: u32 = 9;
const GLSL_FRACT: u32 = 10;
const GLSL_SIN: u32 = 13;
const GLSL_COS: u32 = 14;
const GLSL_POW: u32 = 26;
const GLSL_EXP2: u32 = 29;
const GLSL_LOG2: u32 = 30;
const GLSL_SQRT: u32 = 31;
const GLSL_INVERSE_SQRT: u32 = 32;
const GLSL_FMIN: u32 = 37;
const GLSL_SMIN: u32 = 39;
const GLSL_FMAX: u32 = 40;
const GLSL_SMAX: u32 = 42;
const GLSL_FCLAMP: u32 = 43;
const GLSL_MIX: u32 = 46;
const GLSL_FMA: u32 = 50;
const GLSL_NORMALIZE: u32 = 69;

// Execution Models / Modes / Storage Classes / Decorations / BuiltIns
const EXEC_MODEL_VERTEX: u32 = 0;
const EXEC_MODEL_FRAGMENT: u32 = 4;
const EXEC_MODEL_GL_COMPUTE: u32 = 5;
const EXEC_MODE_ORIGIN_UPPER_LEFT: u32 = 7;
const EXEC_MODE_LOCAL_SIZE: u32 = 17;

const SC_UNIFORM_CONSTANT: u32 = 0;
const SC_INPUT: u32 = 1;
const SC_UNIFORM: u32 = 2;
const SC_OUTPUT: u32 = 3;
const SC_FUNCTION: u32 = 7;

const DEC_BLOCK: u32 = 2;
const DEC_BUFFER_BLOCK: u32 = 3;
const DEC_ARRAY_STRIDE: u32 = 6;
const DEC_BUILTIN: u32 = 11;
const DEC_LOCATION: u32 = 30;
const DEC_BINDING: u32 = 33;
const DEC_DESCRIPTOR_SET: u32 = 34;
const DEC_OFFSET: u32 = 35;

const BUILTIN_POSITION: u32 = 0;
const BUILTIN_FRAG_COORD: u32 = 15;
const BUILTIN_GLOBAL_INVOCATION_ID: u32 = 28;
const BUILTIN_VERTEX_INDEX: u32 = 42;
const BUILTIN_INSTANCE_INDEX: u32 = 43;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum TypeKey {
    Void,
    Bool,
    Int(u32, u32),
    Float(u32),
    Vec(u32, u32),
    Image2D(u32),
    Sampler,
    SampledImage(u32),
    Array(u32, u32),
    RuntimeArray(u32),
    Struct(Vec<u32>, u32), // members, tag (0=plain,1=ubo,2=ssbo,3=pervertex)
    Ptr(u32, u32),
    Fn(u32, Vec<u32>),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum ConstKey {
    Bool(bool),
    Scalar32(u32, u32), // (type_id, bits)
    Composite(u32, Vec<u32>),
}

fn push_inst(dst: &mut Vec<u32>, opcode: u16, words: &[u32]) {
    let len = (words.len() + 1) as u32;
    dst.push((len << 16) | u32::from(opcode));
    dst.extend_from_slice(words);
}

fn encode_str_words(s: &str) -> Vec<u32> {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

struct SpirvBuilder {
    next_id: u32,
    glsl_ext_id: u32,
    exec_model: u32,
    exec_modes: Vec<Vec<u32>>,
    annotations: Vec<u32>,
    types_and_consts: Vec<u32>,
    globals: Vec<u32>,
    func_vars: Vec<u32>,
    body: Vec<u32>,
    interface_vars: Vec<u32>,
    type_cache: HashMap<TypeKey, u32>,
    const_cache: HashMap<ConstKey, u32>,
    main_fn_id: u32,
    entry_label: u32,
}

impl SpirvBuilder {
    fn new(exec_model: u32) -> Self {
        let mut b = Self {
            next_id: 1,
            glsl_ext_id: 0,
            exec_model,
            exec_modes: Vec::new(),
            annotations: Vec::new(),
            types_and_consts: Vec::new(),
            globals: Vec::new(),
            func_vars: Vec::new(),
            body: Vec::new(),
            interface_vars: Vec::new(),
            type_cache: HashMap::new(),
            const_cache: HashMap::new(),
            main_fn_id: 0,
            entry_label: 0,
        };
        b.glsl_ext_id = b.alloc_id();
        b.main_fn_id = b.alloc_id();
        b.entry_label = b.alloc_id();
        if exec_model == EXEC_MODEL_FRAGMENT {
            b.exec_modes.push(vec![b.main_fn_id, EXEC_MODE_ORIGIN_UPPER_LEFT]);
        }
        b
    }

    fn set_local_size(&mut self, x: u32, y: u32, z: u32) {
        self.exec_modes
            .push(vec![self.main_fn_id, EXEC_MODE_LOCAL_SIZE, x.max(1), y.max(1), z.max(1)]);
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn ty_void(&mut self) -> u32 {
        if let Some(&id) = self.type_cache.get(&TypeKey::Void) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_VOID, &[id]);
        self.type_cache.insert(TypeKey::Void, id);
        id
    }

    fn ty_bool(&mut self) -> u32 {
        if let Some(&id) = self.type_cache.get(&TypeKey::Bool) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_BOOL, &[id]);
        self.type_cache.insert(TypeKey::Bool, id);
        id
    }

    fn ty_i32(&mut self) -> u32 {
        self.ty_int(32, 1)
    }

    fn ty_u32(&mut self) -> u32 {
        self.ty_int(32, 0)
    }

    fn ty_int(&mut self, width: u32, signed: u32) -> u32 {
        let key = TypeKey::Int(width, signed);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_INT, &[id, width, signed]);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_f32(&mut self) -> u32 {
        let key = TypeKey::Float(32);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_FLOAT, &[id, 32]);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_vec(&mut self, comp: u32, count: u32) -> u32 {
        let key = TypeKey::Vec(comp, count);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_VECTOR, &[id, comp, count]);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_vec4(&mut self) -> u32 {
        let f = self.ty_f32();
        self.ty_vec(f, 4)
    }

    fn ty_vec2(&mut self) -> u32 {
        let f = self.ty_f32();
        self.ty_vec(f, 2)
    }

    fn ty_ivec4(&mut self) -> u32 {
        let i = self.ty_i32();
        self.ty_vec(i, 4)
    }

    fn ty_ivec2(&mut self) -> u32 {
        let i = self.ty_i32();
        self.ty_vec(i, 2)
    }

    fn ty_uvec3(&mut self) -> u32 {
        let u = self.ty_u32();
        self.ty_vec(u, 3)
    }

    fn ty_uvec4(&mut self) -> u32 {
        let u = self.ty_u32();
        self.ty_vec(u, 4)
    }

    fn ty_bvec4(&mut self) -> u32 {
        let b = self.ty_bool();
        self.ty_vec(b, 4)
    }

    fn ty_ptr(&mut self, sc: u32, pointee: u32) -> u32 {
        let key = TypeKey::Ptr(sc, pointee);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_POINTER, &[id, sc, pointee]);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_fn(&mut self, ret: u32, args: &[u32]) -> u32 {
        let key = TypeKey::Fn(ret, args.to_vec());
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        let mut w = vec![id, ret];
        w.extend_from_slice(args);
        push_inst(&mut self.types_and_consts, OP_TYPE_FUNCTION, &w);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_image2d(&mut self) -> u32 {
        let f = self.ty_f32();
        let key = TypeKey::Image2D(f);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_IMAGE, &[id, f, 1, 0, 0, 0, 1, 0]);
        self.type_cache.insert(key, id);
        id
    }

    fn ty_sampler(&mut self) -> u32 {
        if let Some(&id) = self.type_cache.get(&TypeKey::Sampler) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_SAMPLER, &[id]);
        self.type_cache.insert(TypeKey::Sampler, id);
        id
    }

    fn ty_sampled_image(&mut self, img_ty: u32) -> u32 {
        let key = TypeKey::SampledImage(img_ty);
        if let Some(&id) = self.type_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_SAMPLED_IMAGE, &[id, img_ty]);
        self.type_cache.insert(key, id);
        id
    }

    fn const_u32(&mut self, v: u32) -> u32 {
        let u = self.ty_u32();
        let key = ConstKey::Scalar32(u, v);
        if let Some(&id) = self.const_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_CONSTANT, &[u, id, v]);
        self.const_cache.insert(key, id);
        id
    }

    fn const_i32(&mut self, v: i32) -> u32 {
        let i = self.ty_i32();
        let bits = v as u32;
        let key = ConstKey::Scalar32(i, bits);
        if let Some(&id) = self.const_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_CONSTANT, &[i, id, bits]);
        self.const_cache.insert(key, id);
        id
    }

    fn const_f32(&mut self, v: f32) -> u32 {
        let f = self.ty_f32();
        let bits = v.to_bits();
        let key = ConstKey::Scalar32(f, bits);
        if let Some(&id) = self.const_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_CONSTANT, &[f, id, bits]);
        self.const_cache.insert(key, id);
        id
    }

    fn const_bool(&mut self, v: bool) -> u32 {
        let b = self.ty_bool();
        let key = ConstKey::Bool(v);
        if let Some(&id) = self.const_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        push_inst(
            &mut self.types_and_consts,
            if v { OP_CONSTANT_TRUE } else { OP_CONSTANT_FALSE },
            &[b, id],
        );
        self.const_cache.insert(key, id);
        id
    }

    fn const_vec4(&mut self, vals: [f32; 4]) -> u32 {
        let v4 = self.ty_vec4();
        let c = [
            self.const_f32(vals[0]),
            self.const_f32(vals[1]),
            self.const_f32(vals[2]),
            self.const_f32(vals[3]),
        ];
        self.const_composite(v4, &c)
    }

    fn const_uvec4(&mut self, vals: [u32; 4]) -> u32 {
        let uv4 = self.ty_uvec4();
        let c = [
            self.const_u32(vals[0]),
            self.const_u32(vals[1]),
            self.const_u32(vals[2]),
            self.const_u32(vals[3]),
        ];
        self.const_composite(uv4, &c)
    }

    fn const_composite(&mut self, ty: u32, parts: &[u32]) -> u32 {
        let key = ConstKey::Composite(ty, parts.to_vec());
        if let Some(&id) = self.const_cache.get(&key) {
            return id;
        }
        let id = self.alloc_id();
        let mut w = vec![ty, id];
        w.extend_from_slice(parts);
        push_inst(&mut self.types_and_consts, OP_CONSTANT_COMPOSITE, &w);
        self.const_cache.insert(key, id);
        id
    }

    fn decorate(&mut self, target: u32, dec: u32, args: &[u32]) {
        let mut w = vec![target, dec];
        w.extend_from_slice(args);
        push_inst(&mut self.annotations, OP_DECORATE, &w);
    }

    fn member_decorate(&mut self, target: u32, member: u32, dec: u32, args: &[u32]) {
        let mut w = vec![target, member, dec];
        w.extend_from_slice(args);
        push_inst(&mut self.annotations, OP_MEMBER_DECORATE, &w);
    }

    fn ty_ubo_block(&mut self, vec4_count: u32) -> u32 {
        let len_c = self.const_u32(vec4_count);
        let v4 = self.ty_vec4();
        let arr_key = TypeKey::Array(v4, len_c);
        let arr_ty = if let Some(&id) = self.type_cache.get(&arr_key) {
            id
        } else {
            let id = self.alloc_id();
            push_inst(&mut self.types_and_consts, OP_TYPE_ARRAY, &[id, v4, len_c]);
            self.decorate(id, DEC_ARRAY_STRIDE, &[16]);
            self.type_cache.insert(arr_key, id);
            id
        };
        let st_key = TypeKey::Struct(vec![arr_ty], 1);
        if let Some(&id) = self.type_cache.get(&st_key) {
            return id;
        }
        let st_id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_STRUCT, &[st_id, arr_ty]);
        self.decorate(st_id, DEC_BLOCK, &[]);
        self.member_decorate(st_id, 0, DEC_OFFSET, &[0]);
        self.type_cache.insert(st_key, st_id);
        st_id
    }

    fn ty_ssbo_block(&mut self) -> u32 {
        let u = self.ty_u32();
        let rt_key = TypeKey::RuntimeArray(u);
        let rt_ty = if let Some(&id) = self.type_cache.get(&rt_key) {
            id
        } else {
            let id = self.alloc_id();
            push_inst(&mut self.types_and_consts, OP_TYPE_RUNTIME_ARRAY, &[id, u]);
            self.decorate(id, DEC_ARRAY_STRIDE, &[4]);
            self.type_cache.insert(rt_key, id);
            id
        };
        let st_key = TypeKey::Struct(vec![rt_ty], 2);
        if let Some(&id) = self.type_cache.get(&st_key) {
            return id;
        }
        let st_id = self.alloc_id();
        push_inst(&mut self.types_and_consts, OP_TYPE_STRUCT, &[st_id, rt_ty]);
        self.decorate(st_id, DEC_BUFFER_BLOCK, &[]);
        self.member_decorate(st_id, 0, DEC_OFFSET, &[0]);
        self.type_cache.insert(st_key, st_id);
        st_id
    }

    fn declare_gl_per_vertex_out(&mut self) -> u32 {
        let v4 = self.ty_vec4();
        let st_key = TypeKey::Struct(vec![v4], 3);
        let st_id = if let Some(&id) = self.type_cache.get(&st_key) {
            id
        } else {
            let id = self.alloc_id();
            push_inst(&mut self.types_and_consts, OP_TYPE_STRUCT, &[id, v4]);
            self.member_decorate(id, 0, DEC_BUILTIN, &[BUILTIN_POSITION]);
            self.decorate(id, DEC_BLOCK, &[]);
            self.type_cache.insert(st_key, id);
            id
        };
        let ptr_ty = self.ty_ptr(SC_OUTPUT, st_id);
        let var_id = self.alloc_id();
        push_inst(&mut self.globals, OP_VARIABLE, &[ptr_ty, var_id, SC_OUTPUT]);
        self.interface_vars.push(var_id);
        var_id
    }

    fn declare_global_var(&mut self, sc: u32, pointee_ty: u32) -> u32 {
        let ptr_ty = self.ty_ptr(sc, pointee_ty);
        let var_id = self.alloc_id();
        push_inst(&mut self.globals, OP_VARIABLE, &[ptr_ty, var_id, sc]);
        if sc == SC_INPUT || sc == SC_OUTPUT {
            self.interface_vars.push(var_id);
        }
        var_id
    }

    fn declare_func_var(&mut self, pointee_ty: u32, init: Option<u32>) -> u32 {
        let ptr_ty = self.ty_ptr(SC_FUNCTION, pointee_ty);
        let var_id = self.alloc_id();
        if let Some(init_id) = init {
            push_inst(&mut self.func_vars, OP_VARIABLE, &[ptr_ty, var_id, SC_FUNCTION, init_id]);
        } else {
            push_inst(&mut self.func_vars, OP_VARIABLE, &[ptr_ty, var_id, SC_FUNCTION]);
        }
        var_id
    }

    fn load(&mut self, ty: u32, ptr: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, OP_LOAD, &[ty, id, ptr]);
        id
    }

    fn store(&mut self, ptr: u32, val: u32) {
        push_inst(&mut self.body, OP_STORE, &[ptr, val]);
    }

    fn access_chain(&mut self, ptr_ty: u32, base: u32, indices: &[u32]) -> u32 {
        let id = self.alloc_id();
        let mut w = vec![ptr_ty, id, base];
        w.extend_from_slice(indices);
        push_inst(&mut self.body, OP_ACCESS_CHAIN, &w);
        id
    }

    fn bitcast(&mut self, dst_ty: u32, src: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, OP_BITCAST, &[dst_ty, id, src]);
        id
    }

    fn unop(&mut self, op: u16, res_ty: u32, a: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, op, &[res_ty, id, a]);
        id
    }

    fn binop(&mut self, op: u16, res_ty: u32, a: u32, b: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, op, &[res_ty, id, a, b]);
        id
    }

    fn triop(&mut self, op: u16, res_ty: u32, a: u32, b: u32, c: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, op, &[res_ty, id, a, b, c]);
        id
    }

    fn glsl1(&mut self, glsl_op: u32, res_ty: u32, a: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, OP_EXT_INST, &[res_ty, id, self.glsl_ext_id, glsl_op, a]);
        id
    }

    fn glsl2(&mut self, glsl_op: u32, res_ty: u32, a: u32, b: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, OP_EXT_INST, &[res_ty, id, self.glsl_ext_id, glsl_op, a, b]);
        id
    }

    fn glsl3(&mut self, glsl_op: u32, res_ty: u32, a: u32, b: u32, c: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(
            &mut self.body,
            OP_EXT_INST,
            &[res_ty, id, self.glsl_ext_id, glsl_op, a, b, c],
        );
        id
    }

    fn shuffle(&mut self, vec_ty: u32, a: u32, b: u32, idx: [u32; 4]) -> u32 {
        let id = self.alloc_id();
        push_inst(
            &mut self.body,
            OP_VECTOR_SHUFFLE,
            &[vec_ty, id, a, b, idx[0], idx[1], idx[2], idx[3]],
        );
        id
    }

    fn extract(&mut self, comp_ty: u32, vec: u32, idx: u32) -> u32 {
        let id = self.alloc_id();
        push_inst(&mut self.body, OP_COMPOSITE_EXTRACT, &[comp_ty, id, vec, idx]);
        id
    }

    fn construct(&mut self, vec_ty: u32, comps: &[u32]) -> u32 {
        let id = self.alloc_id();
        let mut w = vec![vec_ty, id];
        w.extend_from_slice(comps);
        push_inst(&mut self.body, OP_COMPOSITE_CONSTRUCT, &w);
        id
    }

    fn vec2_xy(&mut self, v4_val: u32) -> u32 {
        let f32_ty = self.ty_f32();
        let v2 = self.ty_vec2();
        let x = self.extract(f32_ty, v4_val, 0);
        let y = self.extract(f32_ty, v4_val, 1);
        self.construct(v2, &[x, y])
    }

    fn vec3_xyz(&mut self, v4_val: u32) -> u32 {
        let f32_ty = self.ty_f32();
        let v3 = self.ty_vec(f32_ty, 3);
        let x = self.extract(f32_ty, v4_val, 0);
        let y = self.extract(f32_ty, v4_val, 1);
        let z = self.extract(f32_ty, v4_val, 2);
        self.construct(v3, &[x, y, z])
    }

    fn vec4_xyz_w(&mut self, v3_val: u32, w: u32) -> u32 {
        let f32_ty = self.ty_f32();
        let v4 = self.ty_vec4();
        let x = self.extract(f32_ty, v3_val, 0);
        let y = self.extract(f32_ty, v3_val, 1);
        let z = self.extract(f32_ty, v3_val, 2);
        self.construct(v4, &[x, y, z, w])
    }

    fn select_v4_by_bool(&mut self, cond: u32, t_val: u32, f_val: u32) -> u32 {
        let bv4 = self.ty_bvec4();
        let v4 = self.ty_vec4();
        let mask = self.construct(bv4, &[cond, cond, cond, cond]);
        self.triop(OP_SELECT, v4, mask, t_val, f_val)
    }

    fn label(&mut self, lbl: u32) {
        push_inst(&mut self.body, OP_LABEL, &[lbl]);
    }

    fn finish(mut self) -> Vec<u32> {
        let void_ty = self.ty_void();
        let fn_ty = self.ty_fn(void_ty, &[]);

        let mut words = Vec::with_capacity(
            64 + self.annotations.len() + self.types_and_consts.len() + self.globals.len() + self.func_vars.len() + self.body.len(),
        );
        // Header
        words.push(SPIRV_MAGIC);
        words.push(SPIRV_VERSION_1_0);
        words.push(0);
        words.push(self.next_id);
        words.push(0);

        // Capability + ExtInstImport + MemoryModel
        push_inst(&mut words, OP_CAPABILITY, &[1]); // Shader
        let mut ext_args = vec![self.glsl_ext_id];
        ext_args.extend(encode_str_words("GLSL.std.450"));
        push_inst(&mut words, OP_EXT_INST_IMPORT, &ext_args);
        push_inst(&mut words, OP_MEMORY_MODEL, &[0, 1]); // Logical, GLSL450

        // EntryPoint
        let mut ep = vec![self.exec_model, self.main_fn_id];
        ep.extend(encode_str_words("main"));
        ep.extend_from_slice(&self.interface_vars);
        push_inst(&mut words, OP_ENTRY_POINT, &ep);

        // ExecutionMode
        for mode in &self.exec_modes {
            push_inst(&mut words, OP_EXECUTION_MODE, mode);
        }

        // Annotations, Types & Constants, Globals
        words.extend_from_slice(&self.annotations);
        words.extend_from_slice(&self.types_and_consts);
        words.extend_from_slice(&self.globals);

        // Function definition: OpFunction -> OpLabel entry -> OpVariable(Function)* -> body -> OpFunctionEnd
        push_inst(&mut words, OP_FUNCTION, &[void_ty, self.main_fn_id, 0, fn_ty]);
        push_inst(&mut words, OP_LABEL, &[self.entry_label]);
        words.extend_from_slice(&self.func_vars);
        words.extend_from_slice(&self.body);
        push_inst(&mut words, OP_FUNCTION_END, &[]);
        words
    }
}

// ---------------------------------------------------------------- DXBC -> SPIR-V Compiler

enum DxbcCfFrame {
    If {
        else_lbl: u32,
        merge_lbl: u32,
        seen_else: bool,
    },
    Loop {
        header_lbl: u32,
        continue_lbl: u32,
        merge_lbl: u32,
    },
}

struct DxbcCompiler<'a> {
    prog: &'a dxbc::Program,
    b: SpirvBuilder,
    cb_base: u32,
    temps: Vec<u32>,
    out_locals: BTreeMap<u32, u32>,
    in_vars: BTreeMap<u32, (u32, InputKind)>,
    out_vars: BTreeMap<u32, (u32, bool)>,
    gl_per_vertex: Option<u32>,
    cb_vars: BTreeMap<u32, u32>,
    tex_vars: BTreeMap<u32, u32>,
    samp_vars: BTreeMap<u32, u32>,
    uav_vars: BTreeMap<u32, u32>,
    vid_var: Option<u32>,
    iid_var: Option<u32>,
    tid_var: Option<u32>,
    frag_coord_var: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputKind {
    UserVec4,
    VertexId,
    InstanceId,
    FragCoord,
}

impl<'a> DxbcCompiler<'a> {
    fn new(prog: &'a dxbc::Program, ps_varying_map: Option<&[(u32, u32)]>) -> Result<Self, String> {
        let exec_model = match prog.stage {
            ShaderStage::Vertex => EXEC_MODEL_VERTEX,
            ShaderStage::Pixel => EXEC_MODEL_FRAGMENT,
            ShaderStage::Compute => EXEC_MODEL_GL_COMPUTE,
            _ => return Err("unsupported DXBC shader stage for Vulkan SPIR-V".into()),
        };
        let cb_base = if prog.stage == ShaderStage::Pixel { 8 } else { 0 };
        let mut c = Self {
            prog,
            b: SpirvBuilder::new(exec_model),
            cb_base,
            temps: Vec::new(),
            out_locals: BTreeMap::new(),
            in_vars: BTreeMap::new(),
            out_vars: BTreeMap::new(),
            gl_per_vertex: None,
            cb_vars: BTreeMap::new(),
            tex_vars: BTreeMap::new(),
            samp_vars: BTreeMap::new(),
            uav_vars: BTreeMap::new(),
            vid_var: None,
            iid_var: None,
            tid_var: None,
            frag_coord_var: None,
        };
        if prog.stage == ShaderStage::Compute {
            let [gx, gy, gz] = prog.thread_group_size;
            c.b.set_local_size(gx, gy, gz);
        }
        c.setup_io_and_resources(ps_varying_map);
        Ok(c)
    }

    fn setup_io_and_resources(&mut self, ps_varying_map: Option<&[(u32, u32)]>) {
        // Pre-declare common constants & types first
        let zero_v4 = self.b.const_vec4([0.0, 0.0, 0.0, 0.0]);
        let v4 = self.b.ty_vec4();
        let mut max_temp = (self.prog.temp_count as usize).max(16);

        let mut used_cbs = BTreeSet::new();
        let mut used_tex = BTreeSet::new();
        let mut used_samp = BTreeSet::new();
        let mut used_uav = BTreeSet::new();
        let mut used_in = BTreeSet::new();
        let mut used_out = BTreeSet::new();
        let mut uses_tid = false;

        for inst in &self.prog.instructions {
            for op in &inst.operands {
                match op.file {
                    RegFile::Temp => max_temp = max_temp.max(op.index[0] as usize + 1),
                    RegFile::Input => {
                        used_in.insert(op.index[0]);
                    }
                    RegFile::Output => {
                        used_out.insert(op.index[0]);
                    }
                    RegFile::ConstBuf => {
                        used_cbs.insert(op.index[0]);
                    }
                    RegFile::Resource => {
                        used_tex.insert(op.index[0]);
                    }
                    RegFile::Sampler => {
                        used_samp.insert(op.index[0]);
                    }
                    RegFile::Uav => {
                        used_uav.insert(op.index[0]);
                    }
                    RegFile::ThreadId => {
                        uses_tid = true;
                    }
                    _ => {}
                }
                if let Some(dxbc::OperandIndex::Rel { reg, .. }) = op.rel {
                    max_temp = max_temp.max(reg as usize + 1);
                }
            }
        }
        max_temp = max_temp.min(1024);
        for _ in 0..max_temp {
            self.temps.push(self.b.declare_func_var(v4, Some(zero_v4)));
        }

        // Inputs
        if self.prog.stage != ShaderStage::Compute {
            for inp in &self.prog.inputs {
                used_in.insert(inp.register);
            }
            let mut next_ps_fallback_loc = 0u32;
            for reg in used_in {
                let sig = self.prog.inputs.iter().find(|p| p.register == reg);
                let sem = sig.map(|s| s.semantic_name.to_ascii_uppercase()).unwrap_or_default();
                let sys = sig.map(|s| s.system_value).unwrap_or(0);
                if self.prog.stage == ShaderStage::Vertex && (sem == "SV_VERTEXID" || sys == 6) {
                    let u32_ty = self.b.ty_u32();
                    let vid = *self.vid_var.get_or_insert_with(|| {
                        let v = self.b.declare_global_var(SC_INPUT, u32_ty);
                        self.b.decorate(v, DEC_BUILTIN, &[BUILTIN_VERTEX_INDEX]);
                        v
                    });
                    self.in_vars.insert(reg, (vid, InputKind::VertexId));
                } else if self.prog.stage == ShaderStage::Vertex && (sem == "SV_INSTANCEID" || sys == 8) {
                    let u32_ty = self.b.ty_u32();
                    let iid = *self.iid_var.get_or_insert_with(|| {
                        let v = self.b.declare_global_var(SC_INPUT, u32_ty);
                        self.b.decorate(v, DEC_BUILTIN, &[BUILTIN_INSTANCE_INDEX]);
                        v
                    });
                    self.in_vars.insert(reg, (iid, InputKind::InstanceId));
                } else if self.prog.stage == ShaderStage::Pixel && (sem == "SV_POSITION" || sys == 1) {
                    let fc = *self.frag_coord_var.get_or_insert_with(|| {
                        let v = self.b.declare_global_var(SC_INPUT, v4);
                        self.b.decorate(v, DEC_BUILTIN, &[BUILTIN_FRAG_COORD]);
                        v
                    });
                    self.in_vars.insert(reg, (fc, InputKind::FragCoord));
                } else {
                    let loc = if self.prog.stage == ShaderStage::Pixel {
                        if let Some(map) = ps_varying_map {
                            map.iter()
                                .find(|&&(ps_r, _)| ps_r == reg)
                                .map(|&(_, slot)| slot)
                                .unwrap_or(reg)
                        } else {
                            let l = next_ps_fallback_loc;
                            next_ps_fallback_loc += 1;
                            l
                        }
                    } else {
                        reg
                    };
                    let var = self.b.declare_global_var(SC_INPUT, v4);
                    self.b.decorate(var, DEC_LOCATION, &[loc]);
                    self.in_vars.insert(reg, (var, InputKind::UserVec4));
                }
            }
        }
        if uses_tid || self.prog.stage == ShaderStage::Compute {
            let uv3 = self.b.ty_uvec3();
            let v = self.b.declare_global_var(SC_INPUT, uv3);
            self.b.decorate(v, DEC_BUILTIN, &[BUILTIN_GLOBAL_INVOCATION_ID]);
            self.tid_var = Some(v);
        }

        // Outputs
        if self.prog.stage != ShaderStage::Compute {
            for outp in &self.prog.outputs {
                used_out.insert(outp.register);
            }
            if used_out.is_empty() {
                used_out.insert(0);
            }
            let pos_reg = if self.prog.stage == ShaderStage::Vertex {
                Some(
                    self.prog
                        .outputs
                        .iter()
                        .find(|p| {
                            p.semantic_name.eq_ignore_ascii_case("SV_POSITION")
                                || p.semantic_name.eq_ignore_ascii_case("POSITION")
                                || p.system_value == 1
                        })
                        .map(|p| p.register)
                        .unwrap_or(0),
                )
            } else {
                None
            };
            let mut next_vs_loc = 0u32;
            for reg in used_out {
                let local = self.b.declare_func_var(v4, Some(zero_v4));
                self.out_locals.insert(reg, local);
                if Some(reg) == pos_reg {
                    let pv = *self.gl_per_vertex.get_or_insert_with(|| self.b.declare_gl_per_vertex_out());
                    self.out_vars.insert(reg, (pv, true));
                } else {
                    let loc = if self.prog.stage == ShaderStage::Vertex {
                        let l = next_vs_loc;
                        next_vs_loc += 1;
                        l
                    } else {
                        reg
                    };
                    let var = self.b.declare_global_var(SC_OUTPUT, v4);
                    self.b.decorate(var, DEC_LOCATION, &[loc]);
                    self.out_vars.insert(reg, (var, false));
                }
            }
        }

        // Uniform Buffers (CBs), Images, Samplers, UAVs
        for slot in used_cbs {
            if slot < 8 {
                let blk = self.b.ty_ubo_block(4096);
                let var = self.b.declare_global_var(SC_UNIFORM, blk);
                self.b.decorate(var, DEC_DESCRIPTOR_SET, &[0]);
                self.b.decorate(var, DEC_BINDING, &[self.cb_base + slot]);
                self.cb_vars.insert(slot, var);
            }
        }
        for slot in used_tex {
            if slot < 16 {
                let img = self.b.ty_image2d();
                let var = self.b.declare_global_var(SC_UNIFORM_CONSTANT, img);
                self.b.decorate(var, DEC_DESCRIPTOR_SET, &[0]);
                self.b.decorate(var, DEC_BINDING, &[16 + slot]);
                self.tex_vars.insert(slot, var);
            }
        }
        for slot in used_samp {
            if slot < 16 {
                let samp = self.b.ty_sampler();
                let var = self.b.declare_global_var(SC_UNIFORM_CONSTANT, samp);
                self.b.decorate(var, DEC_DESCRIPTOR_SET, &[0]);
                self.b.decorate(var, DEC_BINDING, &[32 + slot]);
                self.samp_vars.insert(slot, var);
            }
        }
        for slot in used_uav {
            if slot < 8 {
                let blk = self.b.ty_ssbo_block();
                let var = self.b.declare_global_var(SC_UNIFORM, blk);
                self.b.decorate(var, DEC_DESCRIPTOR_SET, &[0]);
                self.b.decorate(var, DEC_BINDING, &[48 + slot]);
                self.uav_vars.insert(slot, var);
            }
        }
    }

    fn read_raw_fvec4(&mut self, op: &Operand) -> u32 {
        let v4 = self.b.ty_vec4();
        let zero_f4 = self.b.const_vec4([0.0, 0.0, 0.0, 0.0]);
        let raw = match op.file {
            RegFile::Temp => {
                let ptr = self.temps.get(op.index[0] as usize).copied().unwrap_or(self.temps[0]);
                self.b.load(v4, ptr)
            }
            RegFile::Output => {
                if let Some(&ptr) = self.out_locals.get(&op.index[0]) {
                    self.b.load(v4, ptr)
                } else {
                    zero_f4
                }
            }
            RegFile::Input => match self.in_vars.get(&op.index[0]).copied() {
                Some((var, InputKind::UserVec4 | InputKind::FragCoord)) => self.b.load(v4, var),
                Some((var, InputKind::VertexId | InputKind::InstanceId)) => {
                    let u32_ty = self.b.ty_u32();
                    let uv4 = self.b.ty_uvec4();
                    let scalar = self.b.load(u32_ty, var);
                    let u0 = self.b.const_u32(0);
                    let vec_u = self.b.construct(uv4, &[scalar, u0, u0, u0]);
                    self.b.bitcast(v4, vec_u)
                }
                None => zero_f4,
            },
            RegFile::ThreadId => {
                if let Some(tv) = self.tid_var {
                    let u32_ty = self.b.ty_u32();
                    let uv3 = self.b.ty_uvec3();
                    let uv4 = self.b.ty_uvec4();
                    let xyz = self.b.load(uv3, tv);
                    let x = self.b.extract(u32_ty, xyz, 0);
                    let y = self.b.extract(u32_ty, xyz, 1);
                    let z = self.b.extract(u32_ty, xyz, 2);
                    let u0 = self.b.const_u32(0);
                    let vec_u = self.b.construct(uv4, &[x, y, z, u0]);
                    self.b.bitcast(v4, vec_u)
                } else {
                    zero_f4
                }
            }
            RegFile::Imm => {
                let c0 = self.b.const_f32(f32::from_bits(op.imm[0]));
                let c1 = self.b.const_f32(f32::from_bits(op.imm[1]));
                let c2 = self.b.const_f32(f32::from_bits(op.imm[2]));
                let c3 = self.b.const_f32(f32::from_bits(op.imm[3]));
                self.b.const_composite(v4, &[c0, c1, c2, c3])
            }
            RegFile::ConstBuf => {
                if let Some(&cb_var) = self.cb_vars.get(&op.index[0]) {
                    let i32_ty = self.b.ty_i32();
                    let zero_i = self.b.const_i32(0);
                    let idx_i = if let Some(dxbc::OperandIndex::Rel { reg, comp, bias }) = op.rel {
                        let ptr = self.temps.get(reg as usize).copied().unwrap_or(self.temps[0]);
                        let rv = self.b.load(v4, ptr);
                        let iv4 = self.b.ty_ivec4();
                        let irv = self.b.bitcast(iv4, rv);
                        let lane = self.b.extract(i32_ty, irv, u32::from(comp & 3));
                        let bias_c = self.b.const_i32(bias as i32);
                        self.b.binop(OP_I_ADD, i32_ty, lane, bias_c)
                    } else {
                        self.b.const_i32((op.index[1].min(4095)) as i32)
                    };
                    let ptr_ty = self.b.ty_ptr(SC_UNIFORM, v4);
                    let chain = self.b.access_chain(ptr_ty, cb_var, &[zero_i, idx_i]);
                    self.b.load(v4, chain)
                } else {
                    zero_f4
                }
            }
            RegFile::Resource | RegFile::Sampler | RegFile::Uav | RegFile::Null => zero_f4,
        };

        let mut val = if op.swizzle != [0, 1, 2, 3] {
            self.b.shuffle(
                v4,
                raw,
                raw,
                [
                    u32::from(op.swizzle[0] & 3),
                    u32::from(op.swizzle[1] & 3),
                    u32::from(op.swizzle[2] & 3),
                    u32::from(op.swizzle[3] & 3),
                ],
            )
        } else {
            raw
        };
        val = match op.modifier {
            RegMod::None => val,
            RegMod::Neg => self.b.unop(OP_F_NEGATE, v4, val),
            RegMod::Abs => self.b.glsl1(GLSL_FABS, v4, val),
            RegMod::AbsNeg => {
                let a = self.b.glsl1(GLSL_FABS, v4, val);
                self.b.unop(OP_F_NEGATE, v4, a)
            }
        };
        val
    }

    fn read_uvec4(&mut self, op: &Operand) -> u32 {
        let uv4 = self.b.ty_uvec4();
        let fv = self.read_raw_fvec4(op);
        self.b.bitcast(uv4, fv)
    }

    fn read_ivec4(&mut self, op: &Operand) -> u32 {
        let iv4 = self.b.ty_ivec4();
        let fv = self.read_raw_fvec4(op);
        self.b.bitcast(iv4, fv)
    }

    fn read_cond_scalar(&mut self, op: &Operand, nz_test: bool) -> u32 {
        let uv4 = self.b.ty_uvec4();
        let u32_ty = self.b.ty_u32();
        let bool_ty = self.b.ty_bool();
        let u0 = self.b.const_u32(0);
        let fv = self.read_raw_fvec4(op);
        let uv = self.b.bitcast(uv4, fv);
        let s = self.b.extract(u32_ty, uv, 0);
        self.b
            .binop(if nz_test { OP_I_NOT_EQUAL } else { OP_I_EQUAL }, bool_ty, s, u0)
    }

    fn write_fvec4(&mut self, op: &Operand, mut val: u32, saturate: bool) {
        if op.file == RegFile::Null {
            return;
        }
        let v4 = self.b.ty_vec4();
        if saturate {
            let z4 = self.b.const_vec4([0.0, 0.0, 0.0, 0.0]);
            let o4 = self.b.const_vec4([1.0, 1.0, 1.0, 1.0]);
            val = self.b.glsl3(GLSL_FCLAMP, v4, val, z4, o4);
        }
        let ptr = match op.file {
            RegFile::Temp => self.temps.get(op.index[0] as usize).copied(),
            RegFile::Output => self.out_locals.get(&op.index[0]).copied(),
            _ => None,
        };
        let Some(ptr) = ptr else { return };
        let mask = op.write_mask & 0xF;
        if mask == 0xF {
            self.b.store(ptr, val);
        } else if mask != 0 {
            let old = self.b.load(v4, ptr);
            let idx = [
                if (mask & 1) != 0 { 4 } else { 0 },
                if (mask & 2) != 0 { 5 } else { 1 },
                if (mask & 4) != 0 { 6 } else { 2 },
                if (mask & 8) != 0 { 7 } else { 3 },
            ];
            let merged = self.b.shuffle(v4, old, val, idx);
            self.b.store(ptr, merged);
        }
    }

    fn write_uvec4(&mut self, op: &Operand, val: u32) {
        let v4 = self.b.ty_vec4();
        let fv = self.b.bitcast(v4, val);
        self.write_fvec4(op, fv, false);
    }

    fn cmp_to_mask(&mut self, op_code: u16, a: u32, b: u32, is_int: bool) -> u32 {
        let bv4 = self.b.ty_bvec4();
        let uv4 = self.b.ty_uvec4();
        let cmp = self.b.binop(op_code, bv4, a, b);
        let all1 = self.b.const_uvec4([u32::MAX; 4]);
        let all0 = self.b.const_uvec4([0; 4]);
        let _ = is_int;
        self.b.triop(OP_SELECT, uv4, cmp, all1, all0)
    }

    fn emit_store_outputs(&mut self) {
        if self.prog.stage == ShaderStage::Compute {
            return;
        }
        let v4 = self.b.ty_vec4();
        let i32_zero = self.b.const_i32(0);
        let out_ptr_v4 = self.b.ty_ptr(SC_OUTPUT, v4);
        let items: Vec<(u32, u32, u32, bool)> = self
            .out_locals
            .iter()
            .filter_map(|(&reg, &loc)| {
                self.out_vars
                    .get(&reg)
                    .map(|&(gvar, is_pv)| (reg, loc, gvar, is_pv))
            })
            .collect();
        for (_, loc, gvar, is_pv) in items {
            let val = self.b.load(v4, loc);
            if is_pv {
                let dst = self.b.access_chain(out_ptr_v4, gvar, &[i32_zero]);
                self.b.store(dst, val);
            } else {
                self.b.store(gvar, val);
            }
        }
    }

    fn compile(mut self) -> Result<Vec<u32>, String> {
        let v4 = self.b.ty_vec4();
        let f32_ty = self.b.ty_f32();
        let i32_ty = self.b.ty_i32();
        let u32_ty = self.b.ty_u32();
        let iv4 = self.b.ty_ivec4();
        let uv4 = self.b.ty_uvec4();
        let bv4 = self.b.ty_bvec4();
        let bool_ty = self.b.ty_bool();
        let iv2 = self.b.ty_ivec2();

        let mut cf_stack: Vec<DxbcCfFrame> = Vec::new();
        let mut dead = false;

        for inst in &self.prog.instructions {
            let ops = &inst.operands;
            let sat = inst.saturate;
            match inst.opcode {
                Opcode::Else => {
                    if let Some(DxbcCfFrame::If {
                        else_lbl,
                        merge_lbl,
                        seen_else,
                    }) = cf_stack.last_mut()
                    {
                        if !*seen_else {
                            *seen_else = true;
                            if !dead {
                                push_inst(&mut self.b.body, OP_BRANCH, &[*merge_lbl]);
                            }
                            self.b.label(*else_lbl);
                            dead = false;
                        }
                    }
                    continue;
                }
                Opcode::EndIf => {
                    if let Some(DxbcCfFrame::If {
                        else_lbl,
                        merge_lbl,
                        seen_else,
                    }) = cf_stack.pop()
                    {
                        if !dead {
                            push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                        }
                        if !seen_else {
                            self.b.label(else_lbl);
                            push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                        }
                        self.b.label(merge_lbl);
                        dead = false;
                    }
                    continue;
                }
                Opcode::EndLoop => {
                    if let Some(DxbcCfFrame::Loop {
                        header_lbl,
                        continue_lbl,
                        merge_lbl,
                    }) = cf_stack.pop()
                    {
                        if !dead {
                            push_inst(&mut self.b.body, OP_BRANCH, &[continue_lbl]);
                        }
                        self.b.label(continue_lbl);
                        push_inst(&mut self.b.body, OP_BRANCH, &[header_lbl]);
                        self.b.label(merge_lbl);
                        dead = false;
                    }
                    continue;
                }
                _ => {}
            }

            if dead {
                // Keep structured CF nesting matched while skipping dead code.
                match inst.opcode {
                    Opcode::If => cf_stack.push(DxbcCfFrame::If {
                        else_lbl: self.b.alloc_id(),
                        merge_lbl: self.b.alloc_id(),
                        seen_else: false,
                    }),
                    Opcode::Loop => cf_stack.push(DxbcCfFrame::Loop {
                        header_lbl: self.b.alloc_id(),
                        continue_lbl: self.b.alloc_id(),
                        merge_lbl: self.b.alloc_id(),
                    }),
                    _ => {}
                }
                continue;
            }

            match inst.opcode {
                Opcode::Nop | Opcode::DclTemps(_) | Opcode::DclThreadGroup(_, _, _) | Opcode::Other(_) => {}
                Opcode::If => {
                    let cond = ops
                        .first()
                        .map(|c| self.read_cond_scalar(c, inst.nz_test))
                        .unwrap_or_else(|| self.b.const_bool(true));
                    let then_lbl = self.b.alloc_id();
                    let else_lbl = self.b.alloc_id();
                    let merge_lbl = self.b.alloc_id();
                    push_inst(&mut self.b.body, OP_SELECTION_MERGE, &[merge_lbl, 0]);
                    push_inst(&mut self.b.body, OP_BRANCH_CONDITIONAL, &[cond, then_lbl, else_lbl]);
                    self.b.label(then_lbl);
                    cf_stack.push(DxbcCfFrame::If {
                        else_lbl,
                        merge_lbl,
                        seen_else: false,
                    });
                }
                Opcode::Loop => {
                    let header_lbl = self.b.alloc_id();
                    let body_lbl = self.b.alloc_id();
                    let continue_lbl = self.b.alloc_id();
                    let merge_lbl = self.b.alloc_id();
                    push_inst(&mut self.b.body, OP_BRANCH, &[header_lbl]);
                    self.b.label(header_lbl);
                    push_inst(&mut self.b.body, OP_LOOP_MERGE, &[merge_lbl, continue_lbl, 0]);
                    push_inst(&mut self.b.body, OP_BRANCH, &[body_lbl]);
                    self.b.label(body_lbl);
                    cf_stack.push(DxbcCfFrame::Loop {
                        header_lbl,
                        continue_lbl,
                        merge_lbl,
                    });
                }
                Opcode::Break => {
                    if let Some(merge_lbl) = cf_stack.iter().rev().find_map(|f| match f {
                        DxbcCfFrame::Loop { merge_lbl, .. } => Some(*merge_lbl),
                        _ => None,
                    }) {
                        push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                        dead = true;
                    }
                }
                Opcode::BreakC => {
                    if let (Some(cond_op), Some(merge_lbl)) = (
                        ops.first(),
                        cf_stack.iter().rev().find_map(|f| match f {
                            DxbcCfFrame::Loop { merge_lbl, .. } => Some(*merge_lbl),
                            _ => None,
                        }),
                    ) {
                        let cond = self.read_cond_scalar(cond_op, inst.nz_test);
                        let sel_merge = self.b.alloc_id();
                        let brk_lbl = self.b.alloc_id();
                        push_inst(&mut self.b.body, OP_SELECTION_MERGE, &[sel_merge, 0]);
                        push_inst(&mut self.b.body, OP_BRANCH_CONDITIONAL, &[cond, brk_lbl, sel_merge]);
                        self.b.label(brk_lbl);
                        push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                        self.b.label(sel_merge);
                    }
                }
                Opcode::Continue => {
                    if let Some(cont_lbl) = cf_stack.iter().rev().find_map(|f| match f {
                        DxbcCfFrame::Loop { continue_lbl, .. } => Some(*continue_lbl),
                        _ => None,
                    }) {
                        push_inst(&mut self.b.body, OP_BRANCH, &[cont_lbl]);
                        dead = true;
                    }
                }
                Opcode::ContinueC => {
                    if let (Some(cond_op), Some(cont_lbl)) = (
                        ops.first(),
                        cf_stack.iter().rev().find_map(|f| match f {
                            DxbcCfFrame::Loop { continue_lbl, .. } => Some(*continue_lbl),
                            _ => None,
                        }),
                    ) {
                        let cond = self.read_cond_scalar(cond_op, inst.nz_test);
                        let sel_merge = self.b.alloc_id();
                        let jmp_lbl = self.b.alloc_id();
                        push_inst(&mut self.b.body, OP_SELECTION_MERGE, &[sel_merge, 0]);
                        push_inst(&mut self.b.body, OP_BRANCH_CONDITIONAL, &[cond, jmp_lbl, sel_merge]);
                        self.b.label(jmp_lbl);
                        push_inst(&mut self.b.body, OP_BRANCH, &[cont_lbl]);
                        self.b.label(sel_merge);
                    }
                }
                Opcode::Ret => {
                    self.emit_store_outputs();
                    push_inst(&mut self.b.body, OP_RETURN, &[]);
                    dead = true;
                }
                Opcode::RetC => {
                    if let Some(cond_op) = ops.first() {
                        let cond = self.read_cond_scalar(cond_op, inst.nz_test);
                        let ret_lbl = self.b.alloc_id();
                        let merge_lbl = self.b.alloc_id();
                        push_inst(&mut self.b.body, OP_SELECTION_MERGE, &[merge_lbl, 0]);
                        push_inst(&mut self.b.body, OP_BRANCH_CONDITIONAL, &[cond, ret_lbl, merge_lbl]);
                        self.b.label(ret_lbl);
                        self.emit_store_outputs();
                        push_inst(&mut self.b.body, OP_RETURN, &[]);
                        self.b.label(merge_lbl);
                    }
                }
                Opcode::Discard => {
                    if let Some(cond_op) = ops.first() {
                        let cond = self.read_cond_scalar(cond_op, inst.nz_test);
                        let kill_lbl = self.b.alloc_id();
                        let merge_lbl = self.b.alloc_id();
                        push_inst(&mut self.b.body, OP_SELECTION_MERGE, &[merge_lbl, 0]);
                        push_inst(&mut self.b.body, OP_BRANCH_CONDITIONAL, &[cond, kill_lbl, merge_lbl]);
                        self.b.label(kill_lbl);
                        push_inst(&mut self.b.body, OP_KILL, &[]);
                        self.b.label(merge_lbl);
                    } else {
                        push_inst(&mut self.b.body, OP_KILL, &[]);
                        dead = true;
                    }
                }
                Opcode::Mov if ops.len() >= 2 => {
                    let s = self.read_raw_fvec4(&ops[1]);
                    self.write_fvec4(&ops[0], s, sat);
                }
                Opcode::MovC if ops.len() >= 4 => {
                    let cu = self.read_uvec4(&ops[1]);
                    let au = self.read_uvec4(&ops[2]);
                    let bu = self.read_uvec4(&ops[3]);
                    let u0 = self.b.const_uvec4([0; 4]);
                    let mask = self.b.binop(OP_I_NOT_EQUAL, bv4, cu, u0);
                    let res = self.b.triop(OP_SELECT, uv4, mask, au, bu);
                    self.write_uvec4(&ops[0], res);
                }
                Opcode::Add if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let r = self.b.binop(OP_F_ADD, v4, a, b);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Mul if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let r = self.b.binop(OP_F_MUL, v4, a, b);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Div if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let r = self.b.binop(OP_F_DIV, v4, a, b);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Mad if ops.len() >= 4 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let c = self.read_raw_fvec4(&ops[3]);
                    let r = self.b.glsl3(GLSL_FMA, v4, a, b, c);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Dp2 if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let a2 = self.b.vec2_xy(a);
                    let b2 = self.b.vec2_xy(b);
                    let d = self.b.binop(OP_DOT, f32_ty, a2, b2);
                    let r = self.b.construct(v4, &[d, d, d, d]);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Dp3 if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let a3 = self.b.vec3_xyz(a);
                    let b3 = self.b.vec3_xyz(b);
                    let d = self.b.binop(OP_DOT, f32_ty, a3, b3);
                    let r = self.b.construct(v4, &[d, d, d, d]);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Dp4 if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let d = self.b.binop(OP_DOT, f32_ty, a, b);
                    let r = self.b.construct(v4, &[d, d, d, d]);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Min if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let r = self.b.glsl2(GLSL_FMIN, v4, a, b);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Max if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let r = self.b.glsl2(GLSL_FMAX, v4, a, b);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Sqrt if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_SQRT, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Rsq if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_INVERSE_SQRT, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Frc if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_FRACT, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Exp if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_EXP2, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Log if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_LOG2, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::RoundNe if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_ROUND_EVEN, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::RoundNi if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_FLOOR, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::RoundPi if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_CEIL, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::RoundZ if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.glsl1(GLSL_TRUNC, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::SinCos if ops.len() >= 3 => {
                    let s = self.read_raw_fvec4(ops.last().unwrap());
                    if ops[0].file != RegFile::Null {
                        let sn = self.b.glsl1(GLSL_SIN, v4, s);
                        self.write_fvec4(&ops[0], sn, sat);
                    }
                    if ops[1].file != RegFile::Null {
                        let cs = self.b.glsl1(GLSL_COS, v4, s);
                        self.write_fvec4(&ops[1], cs, sat);
                    }
                }
                Opcode::Eq if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_F_ORD_EQUAL, a, b, false);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::Ne if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_F_UNORD_NOT_EQUAL, a, b, false);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::Lt if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_F_ORD_LESS_THAN, a, b, false);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::Ge if ops.len() >= 3 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let b = self.read_raw_fvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_F_ORD_GREATER_EQUAL, a, b, false);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::Ftoi if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.unop(OP_CONVERT_F_TO_S, iv4, a);
                    let u = self.b.bitcast(uv4, r);
                    self.write_uvec4(&ops[0], u);
                }
                Opcode::Ftou if ops.len() >= 2 => {
                    let a = self.read_raw_fvec4(&ops[1]);
                    let r = self.b.unop(OP_CONVERT_F_TO_U, uv4, a);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::Itof if ops.len() >= 2 => {
                    let a = self.read_ivec4(&ops[1]);
                    let r = self.b.unop(OP_CONVERT_S_TO_F, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::Utof if ops.len() >= 2 => {
                    let a = self.read_uvec4(&ops[1]);
                    let r = self.b.unop(OP_CONVERT_U_TO_F, v4, a);
                    self.write_fvec4(&ops[0], r, sat);
                }
                Opcode::IAdd if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_I_ADD, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::INeg if ops.len() >= 2 => {
                    let a = self.read_ivec4(&ops[1]);
                    let r = self.b.unop(OP_S_NEGATE, iv4, a);
                    let u = self.b.bitcast(uv4, r);
                    self.write_uvec4(&ops[0], u);
                }
                Opcode::IMad if ops.len() >= 4 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let c = self.read_uvec4(&ops[3]);
                    let p = self.b.binop(OP_I_MUL, uv4, a, b);
                    let r = self.b.binop(OP_I_ADD, uv4, p, c);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::IMin if ops.len() >= 3 => {
                    let a = self.read_ivec4(&ops[1]);
                    let b = self.read_ivec4(&ops[2]);
                    let r = self.b.glsl2(GLSL_SMIN, iv4, a, b);
                    let u = self.b.bitcast(uv4, r);
                    self.write_uvec4(&ops[0], u);
                }
                Opcode::IMax if ops.len() >= 3 => {
                    let a = self.read_ivec4(&ops[1]);
                    let b = self.read_ivec4(&ops[2]);
                    let r = self.b.glsl2(GLSL_SMAX, iv4, a, b);
                    let u = self.b.bitcast(uv4, r);
                    self.write_uvec4(&ops[0], u);
                }
                Opcode::IMul if ops.len() >= 4 => {
                    let a = self.read_uvec4(&ops[2]);
                    let b = self.read_uvec4(&ops[3]);
                    if ops[1].file != RegFile::Null {
                        let r = self.b.binop(OP_I_MUL, uv4, a, b);
                        self.write_uvec4(&ops[1], r);
                    }
                }
                Opcode::UMul if ops.len() >= 4 => {
                    let a = self.read_uvec4(&ops[2]);
                    let b = self.read_uvec4(&ops[3]);
                    if ops[1].file != RegFile::Null {
                        let r = self.b.binop(OP_I_MUL, uv4, a, b);
                        self.write_uvec4(&ops[1], r);
                    }
                }
                Opcode::And if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_BITWISE_AND, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::Or if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_BITWISE_OR, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::Xor if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_BITWISE_XOR, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::Not if ops.len() >= 2 => {
                    let a = self.read_uvec4(&ops[1]);
                    let r = self.b.unop(OP_NOT, uv4, a);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::IShl if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_SHIFT_LEFT_LOGICAL, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::IShr if ops.len() >= 3 => {
                    let a = self.read_ivec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_SHIFT_RIGHT_ARITHMETIC, iv4, a, b);
                    let u = self.b.bitcast(uv4, r);
                    self.write_uvec4(&ops[0], u);
                }
                Opcode::UShr if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let r = self.b.binop(OP_SHIFT_RIGHT_LOGICAL, uv4, a, b);
                    self.write_uvec4(&ops[0], r);
                }
                Opcode::IEq if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_I_EQUAL, a, b, true);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::INe if ops.len() >= 3 => {
                    let a = self.read_uvec4(&ops[1]);
                    let b = self.read_uvec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_I_NOT_EQUAL, a, b, true);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::ILt if ops.len() >= 3 => {
                    let a = self.read_ivec4(&ops[1]);
                    let b = self.read_ivec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_S_LESS_THAN, a, b, true);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::IGe if ops.len() >= 3 => {
                    let a = self.read_ivec4(&ops[1]);
                    let b = self.read_ivec4(&ops[2]);
                    let m = self.cmp_to_mask(OP_S_GREATER_EQUAL, a, b, true);
                    self.write_uvec4(&ops[0], m);
                }
                Opcode::Sample | Opcode::SampleL if ops.len() >= 4 => {
                    let coord = self.read_raw_fvec4(&ops[1]);
                    let tex_idx = ops[2].index[0];
                    let samp_idx = ops[3].index[0];
                    if let (Some(&tv), Some(&sv)) = (self.tex_vars.get(&tex_idx), self.samp_vars.get(&samp_idx)) {
                        let img_ty = self.b.ty_image2d();
                        let samp_ty = self.b.ty_sampler();
                        let si_ty = self.b.ty_sampled_image(img_ty);
                        let img_val = self.b.load(img_ty, tv);
                        let samp_val = self.b.load(samp_ty, sv);
                        let si = self.b.binop(OP_SAMPLED_IMAGE, si_ty, img_val, samp_val);
                        let uv = self.b.vec2_xy(coord);
                        let use_explicit =
                            matches!(inst.opcode, Opcode::SampleL) || self.prog.stage != ShaderStage::Pixel;
                        let col = if use_explicit {
                            let lod = if matches!(inst.opcode, Opcode::SampleL) && ops.len() >= 5 {
                                let lv = self.read_raw_fvec4(&ops[4]);
                                self.b.extract(f32_ty, lv, 0)
                            } else {
                                self.b.const_f32(0.0)
                            };
                            let id = self.b.alloc_id();
                            push_inst(
                                &mut self.b.body,
                                OP_IMAGE_SAMPLE_EXPLICIT_LOD,
                                &[v4, id, si, uv, 0x2, lod],
                            );
                            id
                        } else {
                            self.b.binop(OP_IMAGE_SAMPLE_IMPLICIT_LOD, v4, si, uv)
                        };
                        self.write_fvec4(&ops[0], col, sat);
                    } else {
                        let fallback = self.b.const_vec4([0.0, 0.0, 0.0, 1.0]);
                        self.write_fvec4(&ops[0], fallback, sat);
                    }
                }
                Opcode::Ld if ops.len() >= 3 => {
                    let coord = self.read_ivec4(&ops[1]);
                    let tex_idx = ops[2].index[0];
                    if let Some(&tv) = self.tex_vars.get(&tex_idx) {
                        let img_ty = self.b.ty_image2d();
                        let img_val = self.b.load(img_ty, tv);
                        let cx = self.b.extract(i32_ty, coord, 0);
                        let cy = self.b.extract(i32_ty, coord, 1);
                        let xy = self.b.construct(iv2, &[cx, cy]);
                        let lod = self.b.extract(i32_ty, coord, 3);
                        let id = self.b.alloc_id();
                        push_inst(&mut self.b.body, OP_IMAGE_FETCH, &[v4, id, img_val, xy, 0x2, lod]);
                        self.write_fvec4(&ops[0], id, sat);
                    } else {
                        let fallback = self.b.const_vec4([0.0, 0.0, 0.0, 1.0]);
                        self.write_fvec4(&ops[0], fallback, sat);
                    }
                }
                Opcode::LdRaw | Opcode::LdStructured if ops.len() >= 3 => {
                    let uav_op = ops.last().unwrap();
                    let uav_slot = uav_op.index[0];
                    if let Some(&uav_var) = self.uav_vars.get(&uav_slot) {
                        let byte_off_v = self.read_uvec4(&ops[1]);
                        let byte_off = self.b.extract(u32_ty, byte_off_v, 0);
                        let shift2 = self.b.const_u32(2);
                        let base_word = self.b.binop(OP_SHIFT_RIGHT_LOGICAL, u32_ty, byte_off, shift2);
                        let zero_i = self.b.const_i32(0);
                        let ptr_u32 = self.b.ty_ptr(SC_UNIFORM, u32_ty);
                        let mut lanes = [0u32; 4];
                        for (k, lane) in lanes.iter_mut().enumerate() {
                            let off_c = self.b.const_u32(k as u32);
                            let idx = self.b.binop(OP_I_ADD, u32_ty, base_word, off_c);
                            let p = self.b.access_chain(ptr_u32, uav_var, &[zero_i, idx]);
                            *lane = self.b.load(u32_ty, p);
                        }
                        let res = self.b.construct(uv4, &lanes);
                        self.write_uvec4(&ops[0], res);
                    }
                }
                Opcode::StoreRaw | Opcode::StoreStructured if ops.len() >= 3 => {
                    let uav_slot = ops[0].index[0];
                    if let Some(&uav_var) = self.uav_vars.get(&uav_slot) {
                        let byte_off_v = self.read_uvec4(&ops[1]);
                        let src_v = self.read_uvec4(ops.last().unwrap());
                        let byte_off = self.b.extract(u32_ty, byte_off_v, 0);
                        let shift2 = self.b.const_u32(2);
                        let base_word = self.b.binop(OP_SHIFT_RIGHT_LOGICAL, u32_ty, byte_off, shift2);
                        let zero_i = self.b.const_i32(0);
                        let ptr_u32 = self.b.ty_ptr(SC_UNIFORM, u32_ty);
                        let mask = ops[0].write_mask & 0xF;
                        for k in 0..4 {
                            if (mask & (1 << k)) != 0 {
                                let off_c = self.b.const_u32(k as u32);
                                let idx = self.b.binop(OP_I_ADD, u32_ty, base_word, off_c);
                                let p = self.b.access_chain(ptr_u32, uav_var, &[zero_i, idx]);
                                let val = self.b.extract(u32_ty, src_v, k as u32);
                                self.b.store(p, val);
                            }
                        }
                    }
                }
                Opcode::Else | Opcode::EndIf | Opcode::EndLoop => unreachable!(),
                _ => {}
            }
        }

        while let Some(frame) = cf_stack.pop() {
            match frame {
                DxbcCfFrame::If {
                    else_lbl,
                    merge_lbl,
                    seen_else,
                } => {
                    if !dead {
                        push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                    }
                    if !seen_else {
                        self.b.label(else_lbl);
                        push_inst(&mut self.b.body, OP_BRANCH, &[merge_lbl]);
                    }
                    self.b.label(merge_lbl);
                    dead = false;
                }
                DxbcCfFrame::Loop {
                    header_lbl,
                    continue_lbl,
                    merge_lbl,
                } => {
                    if !dead {
                        push_inst(&mut self.b.body, OP_BRANCH, &[continue_lbl]);
                    }
                    self.b.label(continue_lbl);
                    push_inst(&mut self.b.body, OP_BRANCH, &[header_lbl]);
                    self.b.label(merge_lbl);
                    dead = false;
                }
            }
        }

        if !dead {
            self.emit_store_outputs();
            push_inst(&mut self.b.body, OP_RETURN, &[]);
        }
        let _ = bool_ty;
        Ok(self.b.finish())
    }
}

/// Compile a parsed Direct3D DXBC SM4/SM5 shader (`Vertex`, `Pixel`, or `Compute`) into SPIR-V 1.0.
pub fn compile_dxbc_to_spirv(
    prog: &dxbc::Program,
    ps_varying_map: Option<&[(u32, u32)]>,
) -> Result<Vec<u32>, String> {
    DxbcCompiler::new(prog, ps_varying_map)?.compile()
}

/// Build a trivial passthrough pixel shader (`SV_TARGET0 = input COLOR / loc 0`).
pub fn build_passthrough_ps_spirv() -> Vec<u32> {
    let mut b = SpirvBuilder::new(EXEC_MODEL_FRAGMENT);
    let v4 = b.ty_vec4();
    let in_col = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_col, DEC_LOCATION, &[0]);
    let out_col = b.declare_global_var(SC_OUTPUT, v4);
    b.decorate(out_col, DEC_LOCATION, &[0]);
    let val = b.load(v4, in_col);
    b.store(out_col, val);
    push_inst(&mut b.body, OP_RETURN, &[]);
    b.finish()
}

// ---------------------------------------------------------------- Direct3D 9 Fixed-Function SPIR-V

/// Build the GPU Vertex Shader for Direct3D 9 fixed-function transform & lighting.
///
/// Inputs: `loc 0 = pos (vec4)`, `loc 1 = normal (vec4)`, `loc 2 = color (vec4)`, `loc 3 = uv (vec4)`.
/// Binding 0 (`vec4 data[16]`):
/// - `data[0..4]`: MVP columns (so `pos.x*c0 + pos.y*c1 + pos.z*c2 + pos.w*c3 == pos * M`)
/// - `data[4..8]`: World columns
/// - `data[8]`: `[vp_w, vp_h, is_rhw, lighting_en]`
/// - `data[9]`: `ambient` (`vec4`)
/// - `data[10]`: `neg_norm_light0_dir` (`vec4`)
/// - `data[11]`: `light0_diffuse` (`vec4`)
fn read_ubo_v4(b: &mut SpirvBuilder, ubo: u32, ptr_u_v4: u32, i0: u32, idx: i32) -> u32 {
    let v4 = b.ty_vec4();
    let ci = b.const_i32(idx);
    let p = b.access_chain(ptr_u_v4, ubo, &[i0, ci]);
    b.load(v4, p)
}

pub fn build_d3d9_ff_vs_spirv() -> Vec<u32> {
    let mut b = SpirvBuilder::new(EXEC_MODEL_VERTEX);
    let f32_ty = b.ty_f32();
    let bool_ty = b.ty_bool();
    let i32_ty = b.ty_i32();
    let v4 = b.ty_vec4();
    let v3 = b.ty_vec(f32_ty, 3);

    let in_pos = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_pos, DEC_LOCATION, &[0]);
    let in_nrm = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_nrm, DEC_LOCATION, &[1]);
    let in_col = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_col, DEC_LOCATION, &[2]);
    let in_uv = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_uv, DEC_LOCATION, &[3]);

    let gl_pv = b.declare_gl_per_vertex_out();
    let out_col = b.declare_global_var(SC_OUTPUT, v4);
    b.decorate(out_col, DEC_LOCATION, &[0]);
    let out_uv = b.declare_global_var(SC_OUTPUT, v4);
    b.decorate(out_uv, DEC_LOCATION, &[1]);

    let ubo_ty = b.ty_ubo_block(16);
    let ubo = b.declare_global_var(SC_UNIFORM, ubo_ty);
    b.decorate(ubo, DEC_DESCRIPTOR_SET, &[0]);
    b.decorate(ubo, DEC_BINDING, &[0]);

    let pos = b.load(v4, in_pos);
    let nrm = b.load(v4, in_nrm);
    let col = b.load(v4, in_col);
    let uv = b.load(v4, in_uv);

    let ptr_u_v4 = b.ty_ptr(SC_UNIFORM, v4);
    let i0 = b.const_i32(0);

    // MVP transform
    let m0 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 0);
    let m1 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 1);
    let m2 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 2);
    let m3 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 3);
    let px = b.extract(f32_ty, pos, 0);
    let py = b.extract(f32_ty, pos, 1);
    let pz = b.extract(f32_ty, pos, 2);
    let pw = b.extract(f32_ty, pos, 3);
    let px4 = b.construct(v4, &[px, px, px, px]);
    let py4 = b.construct(v4, &[py, py, py, py]);
    let pz4 = b.construct(v4, &[pz, pz, pz, pz]);
    let pw4 = b.construct(v4, &[pw, pw, pw, pw]);
    let t0 = b.binop(OP_F_MUL, v4, px4, m0);
    let t1 = b.glsl3(GLSL_FMA, v4, py4, m1, t0);
    let t2 = b.glsl3(GLSL_FMA, v4, pz4, m2, t1);
    let clip_mvp = b.glsl3(GLSL_FMA, v4, pw4, m3, t2);

    // RHW transform: ndc_x = (pos.x / vp_w)*2 - 1, ndc_y = 1 - (pos.y / vp_h)*2
    let params = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 8);
    let vp_w = b.extract(f32_ty, params, 0);
    let vp_h = b.extract(f32_ty, params, 1);
    let is_rhw_f = b.extract(f32_ty, params, 2);
    let lighting_f = b.extract(f32_ty, params, 3);

    let f2 = b.const_f32(2.0);
    let f1 = b.const_f32(1.0);
    let f0 = b.const_f32(0.0);
    let fhalf = b.const_f32(0.5);

    let nx_div = b.binop(OP_F_DIV, f32_ty, px, vp_w);
    let nx_mul = b.binop(OP_F_MUL, f32_ty, nx_div, f2);
    let ndc_x = b.binop(OP_F_SUB, f32_ty, nx_mul, f1);

    let ny_div = b.binop(OP_F_DIV, f32_ty, py, vp_h);
    let ny_mul = b.binop(OP_F_MUL, f32_ty, ny_div, f2);
    let ndc_y = b.binop(OP_F_SUB, f32_ty, f1, ny_mul);
    let clip_rhw = b.construct(v4, &[ndc_x, ndc_y, pz, f1]);

    let is_rhw = b.binop(OP_F_ORD_GREATER_EQUAL, bool_ty, is_rhw_f, fhalf);
    let final_pos = b.select_v4_by_bool(is_rhw, clip_rhw, clip_mvp);

    // Lighting (3x3 world rotation only; Vulkan supplies w=1.0 for RGB32F vertex inputs)
    let w0 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 4);
    let w1 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 5);
    let w2 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 6);
    let nx = b.extract(f32_ty, nrm, 0);
    let ny = b.extract(f32_ty, nrm, 1);
    let nz = b.extract(f32_ty, nrm, 2);
    let nx4 = b.construct(v4, &[nx, nx, nx, nx]);
    let ny4 = b.construct(v4, &[ny, ny, ny, ny]);
    let nz4 = b.construct(v4, &[nz, nz, nz, nz]);
    let wn0 = b.binop(OP_F_MUL, v4, nx4, w0);
    let wn1 = b.glsl3(GLSL_FMA, v4, ny4, w1, wn0);
    let wn2 = b.glsl3(GLSL_FMA, v4, nz4, w2, wn1);
    let wn3 = b.vec3_xyz(wn2);
    let wn_unit = b.glsl1(GLSL_NORMALIZE, v3, wn3);
    let ldir4 = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 10);
    let ldir3 = b.vec3_xyz(ldir4);
    let ndotl_raw = b.binop(OP_DOT, f32_ty, wn_unit, ldir3);
    let ndotl = b.glsl2(GLSL_FMAX, f32_ty, ndotl_raw, f0);
    let ndotl4 = b.construct(v4, &[ndotl, ndotl, ndotl, f0]);

    let ambient = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 9);
    let ldiff = read_ubo_v4(&mut b, ubo, ptr_u_v4, i0, 11);
    let lit_sum = b.glsl3(GLSL_FMA, v4, ldiff, ndotl4, ambient);
    let zero4 = b.const_vec4([0.0, 0.0, 0.0, 0.0]);
    let one4 = b.const_vec4([1.0, 1.0, 1.0, 1.0]);
    let lit_clamped = b.glsl3(GLSL_FCLAMP, v4, lit_sum, zero4, one4);
    let ca = b.extract(f32_ty, col, 3);
    let lit_col = b.vec4_xyz_w(lit_clamped, ca);

    let do_lit = b.binop(OP_F_ORD_GREATER_EQUAL, bool_ty, lighting_f, fhalf);
    let final_col = b.select_v4_by_bool(do_lit, lit_col, col);

    let out_ptr_v4 = b.ty_ptr(SC_OUTPUT, v4);
    let pv_pos = b.access_chain(out_ptr_v4, gl_pv, &[i0]);
    b.store(pv_pos, final_pos);
    b.store(out_col, final_col);
    b.store(out_uv, uv);
    push_inst(&mut b.body, OP_RETURN, &[]);
    let _ = i32_ty;
    b.finish()
}

/// Build the GPU Pixel Shader for Direct3D 9 fixed-function texturing + alpha test.
///
/// Inputs: `loc 0 = color (vec4)`, `loc 1 = uv (vec4)`.
/// Binding 8 (`vec4 data[4]`): `data[0] = [has_tex0, alpha_test_en, alpha_ref, 0.0]`.
/// Binding 16: `t0`, Binding 32: `s0`.
pub fn build_d3d9_ff_ps_spirv() -> Vec<u32> {
    let mut b = SpirvBuilder::new(EXEC_MODEL_FRAGMENT);
    let f32_ty = b.ty_f32();
    let bool_ty = b.ty_bool();
    let v4 = b.ty_vec4();
    let img_ty = b.ty_image2d();
    let samp_ty = b.ty_sampler();
    let si_ty = b.ty_sampled_image(img_ty);

    let in_col = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_col, DEC_LOCATION, &[0]);
    let in_uv = b.declare_global_var(SC_INPUT, v4);
    b.decorate(in_uv, DEC_LOCATION, &[1]);
    let out_col = b.declare_global_var(SC_OUTPUT, v4);
    b.decorate(out_col, DEC_LOCATION, &[0]);

    let ubo_ty = b.ty_ubo_block(4);
    let ubo = b.declare_global_var(SC_UNIFORM, ubo_ty);
    b.decorate(ubo, DEC_DESCRIPTOR_SET, &[0]);
    b.decorate(ubo, DEC_BINDING, &[8]);

    let t0 = b.declare_global_var(SC_UNIFORM_CONSTANT, img_ty);
    b.decorate(t0, DEC_DESCRIPTOR_SET, &[0]);
    b.decorate(t0, DEC_BINDING, &[16]);
    let s0 = b.declare_global_var(SC_UNIFORM_CONSTANT, samp_ty);
    b.decorate(s0, DEC_DESCRIPTOR_SET, &[0]);
    b.decorate(s0, DEC_BINDING, &[32]);

    let col = b.load(v4, in_col);
    let uv4 = b.load(v4, in_uv);
    let uv = b.vec2_xy(uv4);

    let i0 = b.const_i32(0);
    let ptr_u_v4 = b.ty_ptr(SC_UNIFORM, v4);
    let p_flags = b.access_chain(ptr_u_v4, ubo, &[i0, i0]);
    let flags = b.load(v4, p_flags);
    let has_tex_f = b.extract(f32_ty, flags, 0);
    let alpha_en_f = b.extract(f32_ty, flags, 1);
    let alpha_ref = b.extract(f32_ty, flags, 2);

    let img_v = b.load(img_ty, t0);
    let samp_v = b.load(samp_ty, s0);
    let si = b.binop(OP_SAMPLED_IMAGE, si_ty, img_v, samp_v);
    let sampled = b.binop(OP_IMAGE_SAMPLE_IMPLICIT_LOD, v4, si, uv);
    let modulated = b.binop(OP_F_MUL, v4, col, sampled);

    let fhalf = b.const_f32(0.5);
    let has_tex = b.binop(OP_F_ORD_GREATER_EQUAL, bool_ty, has_tex_f, fhalf);
    let final_col = b.select_v4_by_bool(has_tex, modulated, col);

    let alpha_en = b.binop(OP_F_ORD_GREATER_EQUAL, bool_ty, alpha_en_f, fhalf);
    let alpha_val = b.extract(f32_ty, final_col, 3);
    let alpha_fail = b.binop(OP_F_ORD_LESS_THAN, bool_ty, alpha_val, alpha_ref);
    let do_kill = b.binop(167 /* OpLogicalAnd */, bool_ty, alpha_en, alpha_fail);
    let kill_lbl = b.alloc_id();
    let keep_lbl = b.alloc_id();
    push_inst(&mut b.body, OP_SELECTION_MERGE, &[keep_lbl, 0]);
    push_inst(&mut b.body, OP_BRANCH_CONDITIONAL, &[do_kill, kill_lbl, keep_lbl]);
    b.label(kill_lbl);
    push_inst(&mut b.body, OP_KILL, &[]);
    b.label(keep_lbl);

    b.store(out_col, final_col);
    push_inst(&mut b.body, OP_RETURN, &[]);
    b.finish()
}

// ---------------------------------------------------------------- Direct3D 9 SM2/SM3 -> SPIR-V

#[derive(Clone, Copy)]
struct SmParam {
    reg_type: u32,
    reg_num: u32,
    write_mask: u8,
    swizzle: [u8; 4],
    modifier: u32,
    has_rel: bool,
}

fn parse_sm_param(w: u32) -> SmParam {
    let reg_type = ((w >> 28) & 0x7) | ((w >> 8) & 0x18);
    let reg_num = w & 0x7FF;
    let sw = (w >> 16) & 0xFF;
    SmParam {
        reg_type,
        reg_num,
        write_mask: ((w >> 16) & 0xF) as u8,
        swizzle: [
            (sw & 0x3) as u8,
            ((sw >> 2) & 0x3) as u8,
            ((sw >> 4) & 0x3) as u8,
            ((sw >> 6) & 0x3) as u8,
        ],
        modifier: (w >> 24) & 0xF,
        has_rel: ((w >> 13) & 1) != 0,
    }
}

/// Compile Direct3D 9 SM2.0/SM3.0 vertex or pixel shader tokens to SPIR-V 1.0.
pub fn compile_d3d9_sm23_to_spirv(tokens: &[u32]) -> Result<Vec<u32>, String> {
    let ver = *tokens.first().ok_or("empty D3D9 shader")?;
    let kind = ver >> 16;
    let is_ps = match kind {
        0xFFFF => true,
        0xFFFE => false,
        _ => return Err("invalid D3D9 shader version token".into()),
    };
    let major = (ver >> 8) & 0xFF;

    // D3D9 register types
    const RT_TEMP: u32 = 0;
    const RT_INPUT: u32 = 1;
    const RT_CONST: u32 = 2;
    const RT_TEXTURE: u32 = 3;
    const RT_RASTOUT: u32 = 4;
    const RT_ATTROUT: u32 = 5;
    const RT_TEXCRDOUT: u32 = 6; // also D3DSPR_OUTPUT in SM3
    const RT_COLOROUT: u32 = 8;
    const RT_SAMPLER: u32 = 10;

    // Parse inline instructions
    #[derive(Clone)]
    struct SmInst {
        opcode: u16,
        saturate: bool,
        params: Vec<SmParam>,
    }

    let mut insts = Vec::new();
    let mut defs: HashMap<u32, [f32; 4]> = HashMap::new();
    let mut max_temp = 16usize;
    let mut in_locs: BTreeMap<u32, u32> = BTreeMap::new();
    let mut tex_in_locs: BTreeMap<u32, u32> = BTreeMap::new();
    let mut out_map: BTreeMap<(u32, u32), u32> = BTreeMap::new(); // (reg_type, reg_num) -> loc (u32::MAX = gl_Position)
    let mut used_samplers = BTreeSet::new();

    let mut idx = 1usize;
    while idx < tokens.len() {
        let tok = tokens[idx];
        idx += 1;
        let op = (tok & 0xFFFF) as u16;
        if op == 0xFFFF {
            break;
        }
        if op == 0xFFFE {
            // Comment
            let cw = ((tok >> 16) & 0x7FFF) as usize;
            idx = (idx + cw).min(tokens.len());
            continue;
        }
        let sat = if op != 0x1F && op != 0x51 {
            ((tokens.get(idx).copied().unwrap_or(0) >> 20) & 1) != 0
        } else {
            false
        };
        if op == 0x51 {
            // D3DSIO_DEF: dest + 4 floats
            if idx + 5 <= tokens.len() {
                let dst = parse_sm_param(tokens[idx]);
                let vals = [
                    f32::from_bits(tokens[idx + 1]),
                    f32::from_bits(tokens[idx + 2]),
                    f32::from_bits(tokens[idx + 3]),
                    f32::from_bits(tokens[idx + 4]),
                ];
                defs.insert(dst.reg_num, vals);
                insts.push(SmInst {
                    opcode: op,
                    saturate: false,
                    params: vec![dst],
                });
                idx += 5;
            }
            continue;
        }
        if op == 0x1F {
            // D3DSIO_DCL: dcl_info + dst
            if idx + 2 <= tokens.len() {
                let info = tokens[idx];
                let dst = parse_sm_param(tokens[idx + 1]);
                let usage = info & 0xF;
                let usage_idx = (info >> 16) & 0xF;
                if dst.reg_type == RT_INPUT {
                    let loc = if is_ps && major < 3 {
                        // In PS 2.0, v0..v1=color at loc 0.., t0..=texcoord at loc 2..
                        dst.reg_num
                    } else if is_ps && usage == 5 {
                        // TEXCOORD -> match VS output location convention (color=0, texcoord=1+idx)
                        1 + usage_idx
                    } else {
                        dst.reg_num
                    };
                    in_locs.insert(dst.reg_num, loc);
                } else if is_ps && dst.reg_type == RT_TEXTURE {
                    tex_in_locs.insert(dst.reg_num, 2 + dst.reg_num);
                } else if !is_ps && dst.reg_type == RT_TEXCRDOUT && major >= 3 {
                    if usage == 0 && usage_idx == 0 {
                        out_map.insert((RT_TEXCRDOUT, dst.reg_num), u32::MAX);
                    } else {
                        let loc = if usage == 5 { 1 + usage_idx } else { 0 };
                        out_map.insert((RT_TEXCRDOUT, dst.reg_num), loc);
                    }
                } else if dst.reg_type == RT_SAMPLER {
                    used_samplers.insert(dst.reg_num);
                }
                insts.push(SmInst {
                    opcode: op,
                    saturate: false,
                    params: vec![dst],
                });
                idx += 2;
            }
            continue;
        }

        let mut pcount = ((tok >> 24) & 0xF) as usize;
        if pcount == 0 {
            pcount = match op {
                0 => 0,
                0x41 => 1, // texkill
                1 | 5 | 6 | 7 | 0xD | 0xE | 0xF | 0x11 | 0x13 | 0x18 | 0x1A => 2,
                2 | 3 | 8 | 9 | 10 | 11 | 12 | 0x14 | 0x15 | 0x16 | 0x17 | 0x19 | 0x1B | 0x1D | 0x20..=0x23 | 0x42 => 3,
                4 | 0x12 | 0x58 => 4,
                _ => 0,
            };
        }
        let mut params = Vec::with_capacity(pcount);
        for _ in 0..pcount {
            if idx >= tokens.len() {
                break;
            }
            let p = parse_sm_param(tokens[idx]);
            idx += 1;
            if p.has_rel && idx < tokens.len() {
                idx += 1;
            }
            if p.reg_type == RT_TEMP {
                max_temp = max_temp.max(p.reg_num as usize + 1);
            } else if p.reg_type == RT_INPUT {
                in_locs.entry(p.reg_num).or_insert(p.reg_num);
            } else if is_ps && p.reg_type == RT_TEXTURE {
                tex_in_locs.entry(p.reg_num).or_insert(2 + p.reg_num);
            } else if p.reg_type == RT_SAMPLER {
                used_samplers.insert(p.reg_num);
            }
            if !is_ps {
                if p.reg_type == RT_RASTOUT && p.reg_num == 0 {
                    out_map.entry((RT_RASTOUT, 0)).or_insert(u32::MAX);
                } else if p.reg_type == RT_ATTROUT {
                    out_map.entry((RT_ATTROUT, p.reg_num)).or_insert(p.reg_num);
                } else if p.reg_type == RT_TEXCRDOUT {
                    out_map.entry((RT_TEXCRDOUT, p.reg_num)).or_insert(if major < 3 {
                        2 + p.reg_num
                    } else {
                        p.reg_num
                    });
                }
            } else if p.reg_type == RT_COLOROUT {
                out_map.entry((RT_COLOROUT, p.reg_num)).or_insert(p.reg_num);
            }
            params.push(p);
        }
        insts.push(SmInst {
            opcode: op,
            saturate: sat,
            params,
        });
    }

    if !is_ps {
        if !out_map.values().any(|&v| v == u32::MAX) {
            out_map.entry((RT_RASTOUT, 0)).or_insert(u32::MAX);
        }
    } else {
        out_map.entry((RT_COLOROUT, 0)).or_insert(0);
    }

    let mut b = SpirvBuilder::new(if is_ps {
        EXEC_MODEL_FRAGMENT
    } else {
        EXEC_MODEL_VERTEX
    });
    let f32_ty = b.ty_f32();
    let v4 = b.ty_vec4();
    let v3 = b.ty_vec(f32_ty, 3);
    let bv4 = b.ty_bvec4();
    let bool_ty = b.ty_bool();
    let img_ty = b.ty_image2d();
    let samp_ty = b.ty_sampler();
    let si_ty = b.ty_sampled_image(img_ty);
    let zero_v4 = b.const_vec4([0.0, 0.0, 0.0, 0.0]);

    let mut temps = Vec::with_capacity(max_temp.min(256));
    for _ in 0..max_temp.min(256) {
        temps.push(b.declare_func_var(v4, Some(zero_v4)));
    }
    let mut in_vars = BTreeMap::new();
    for (reg, loc) in in_locs {
        let v = b.declare_global_var(SC_INPUT, v4);
        b.decorate(v, DEC_LOCATION, &[loc]);
        in_vars.insert(reg, v);
    }
    let mut tex_in_vars = BTreeMap::new();
    for (reg, loc) in tex_in_locs {
        let v = b.declare_global_var(SC_INPUT, v4);
        b.decorate(v, DEC_LOCATION, &[loc]);
        tex_in_vars.insert(reg, v);
    }
    let mut out_vars = BTreeMap::new();
    let mut out_locals = BTreeMap::new();
    let mut gl_pv = None;
    for (key, loc) in out_map {
        let lv = b.declare_func_var(v4, Some(zero_v4));
        out_locals.insert(key, lv);
        if loc == u32::MAX {
            let pv = *gl_pv.get_or_insert_with(|| b.declare_gl_per_vertex_out());
            out_vars.insert(key, (pv, true));
        } else {
            let gv = b.declare_global_var(SC_OUTPUT, v4);
            b.decorate(gv, DEC_LOCATION, &[loc]);
            out_vars.insert(key, (gv, false));
        }
    }

    let ubo_ty = b.ty_ubo_block(256);
    let ubo = b.declare_global_var(SC_UNIFORM, ubo_ty);
    b.decorate(ubo, DEC_DESCRIPTOR_SET, &[0]);
    b.decorate(ubo, DEC_BINDING, &[if is_ps { 8 } else { 0 }]);

    let mut tex_vars = BTreeMap::new();
    let mut samp_vars = BTreeMap::new();
    for s in used_samplers {
        if s < 16 {
            let tv = b.declare_global_var(SC_UNIFORM_CONSTANT, img_ty);
            b.decorate(tv, DEC_DESCRIPTOR_SET, &[0]);
            b.decorate(tv, DEC_BINDING, &[16 + s]);
            let sv = b.declare_global_var(SC_UNIFORM_CONSTANT, samp_ty);
            b.decorate(sv, DEC_DESCRIPTOR_SET, &[0]);
            b.decorate(sv, DEC_BINDING, &[32 + s]);
            tex_vars.insert(s, tv);
            samp_vars.insert(s, sv);
        }
    }

    let read_sm = |b: &mut SpirvBuilder, p: &SmParam| -> u32 {
        let raw = match p.reg_type {
            RT_TEMP => {
                let ptr = temps.get(p.reg_num as usize).copied().unwrap_or(temps[0]);
                b.load(v4, ptr)
            }
            RT_INPUT => in_vars
                .get(&p.reg_num)
                .map(|&v| b.load(v4, v))
                .unwrap_or(zero_v4),
            RT_TEXTURE => tex_in_vars
                .get(&p.reg_num)
                .map(|&v| b.load(v4, v))
                .unwrap_or(zero_v4),
            RT_CONST => {
                if let Some(&vals) = defs.get(&p.reg_num) {
                    b.const_vec4(vals)
                } else {
                    let ptr_u_v4 = b.ty_ptr(SC_UNIFORM, v4);
                    let i0 = b.const_i32(0);
                    let idx_i = b.const_i32((p.reg_num.min(255)) as i32);
                    let chain = b.access_chain(ptr_u_v4, ubo, &[i0, idx_i]);
                    b.load(v4, chain)
                }
            }
            rt if (rt == RT_TEXCRDOUT || rt == RT_RASTOUT || rt == RT_ATTROUT || rt == RT_COLOROUT) => {
                out_locals
                    .get(&(rt, p.reg_num))
                    .map(|&ptr| b.load(v4, ptr))
                    .unwrap_or(zero_v4)
            }
            _ => zero_v4,
        };
        let sw = if p.swizzle != [0, 1, 2, 3] {
            b.shuffle(
                v4,
                raw,
                raw,
                [
                    u32::from(p.swizzle[0]),
                    u32::from(p.swizzle[1]),
                    u32::from(p.swizzle[2]),
                    u32::from(p.swizzle[3]),
                ],
            )
        } else {
            raw
        };
        match p.modifier {
            1 => b.unop(OP_F_NEGATE, v4, sw),
            11 => b.glsl1(GLSL_FABS, v4, sw),
            12 => {
                let a = b.glsl1(GLSL_FABS, v4, sw);
                b.unop(OP_F_NEGATE, v4, a)
            }
            _ => sw,
        }
    };

    let write_sm = |b: &mut SpirvBuilder, p: &SmParam, mut val: u32, sat: bool| {
        if sat {
            let z4 = b.const_vec4([0.0, 0.0, 0.0, 0.0]);
            let o4 = b.const_vec4([1.0, 1.0, 1.0, 1.0]);
            val = b.glsl3(GLSL_FCLAMP, v4, val, z4, o4);
        }
        let ptr = match p.reg_type {
            RT_TEMP => temps.get(p.reg_num as usize).copied(),
            rt => out_locals.get(&(rt, p.reg_num)).copied(),
        };
        let Some(ptr) = ptr else { return };
        let mask = p.write_mask & 0xF;
        if mask == 0xF || mask == 0 {
            b.store(ptr, val);
        } else {
            let old = b.load(v4, ptr);
            let sw = [
                if (mask & 1) != 0 { 4 } else { 0 },
                if (mask & 2) != 0 { 5 } else { 1 },
                if (mask & 4) != 0 { 6 } else { 2 },
                if (mask & 8) != 0 { 7 } else { 3 },
            ];
            let merged = b.shuffle(v4, old, val, sw);
            b.store(ptr, merged);
        }
    };

    for inst in &insts {
        let p = &inst.params;
        let sat = inst.saturate;
        match inst.opcode {
            0x00 | 0x1F | 0x51 => {} // nop, dcl, def
            0x01 if p.len() >= 2 => {
                let a = read_sm(&mut b, &p[1]);
                write_sm(&mut b, &p[0], a, sat);
            }
            0x02 if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let r = b.binop(OP_F_ADD, v4, a, c);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x03 if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let r = b.binop(OP_F_SUB, v4, a, c);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x04 if p.len() >= 4 => {
                let x = read_sm(&mut b, &p[1]);
                let y = read_sm(&mut b, &p[2]);
                let z = read_sm(&mut b, &p[3]);
                let r = b.glsl3(GLSL_FMA, v4, x, y, z);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x05 if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let r = b.binop(OP_F_MUL, v4, a, c);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x06 | 0x07 if p.len() >= 2 => {
                let s = read_sm(&mut b, &p[1]);
                let o4 = b.const_vec4([1.0, 1.0, 1.0, 1.0]);
                let r = if inst.opcode == 0x06 {
                    b.binop(OP_F_DIV, v4, o4, s)
                } else {
                    b.glsl1(GLSL_INVERSE_SQRT, v4, s)
                };
                write_sm(&mut b, &p[0], r, sat);
            }
            0x08 | 0x09 if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let d = if inst.opcode == 0x08 {
                    let a3 = b.vec3_xyz(a);
                    let c3 = b.vec3_xyz(c);
                    b.binop(OP_DOT, f32_ty, a3, c3)
                } else {
                    b.binop(OP_DOT, f32_ty, a, c)
                };
                let r = b.construct(v4, &[d, d, d, d]);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x0A | 0x0B if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let r = b.glsl2(if inst.opcode == 0x0A { GLSL_FMIN } else { GLSL_FMAX }, v4, a, c);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x0C | 0x0D if p.len() >= 3 => {
                let a = read_sm(&mut b, &p[1]);
                let c = read_sm(&mut b, &p[2]);
                let cmp = b.binop(
                    if inst.opcode == 0x0C {
                        OP_F_ORD_LESS_THAN
                    } else {
                        OP_F_ORD_GREATER_EQUAL
                    },
                    bv4,
                    a,
                    c,
                );
                let o4 = b.const_vec4([1.0, 1.0, 1.0, 1.0]);
                let r = b.triop(OP_SELECT, v4, cmp, o4, zero_v4);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x0E if p.len() >= 2 => {
                let a = read_sm(&mut b, &p[1]);
                let r = b.glsl1(GLSL_EXP2, v4, a);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x0F if p.len() >= 2 => {
                let a = read_sm(&mut b, &p[1]);
                let r = b.glsl1(GLSL_LOG2, v4, a);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x12 if p.len() >= 4 => {
                // lrp dst, t, a, b -> mix(b, a, t)
                let t = read_sm(&mut b, &p[1]);
                let a = read_sm(&mut b, &p[2]);
                let c = read_sm(&mut b, &p[3]);
                let r = b.glsl3(GLSL_MIX, v4, c, a, t);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x13 if p.len() >= 2 => {
                let a = read_sm(&mut b, &p[1]);
                let r = b.glsl1(GLSL_FRACT, v4, a);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x14 | 0x17 if p.len() >= 3 => {
                // m4x4 / m4x3: dot(src0, c[n+i])
                let src = read_sm(&mut b, &p[1]);
                let rows = if inst.opcode == 0x14 { 4 } else { 3 };
                let mut comps = [b.const_f32(1.0); 4];
                for (row, comp) in comps.iter_mut().enumerate().take(rows) {
                    let mut mp = p[2];
                    mp.reg_num += row as u32;
                    let m = read_sm(&mut b, &mp);
                    *comp = b.binop(OP_DOT, f32_ty, src, m);
                }
                let r = b.construct(v4, &comps);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x15 if p.len() >= 3 => {
                let src = read_sm(&mut b, &p[1]);
                let s3 = b.vec3_xyz(src);
                let mut comps = [b.const_f32(1.0); 4];
                for (row, comp) in comps.iter_mut().enumerate().take(3) {
                    let mut mp = p[2];
                    mp.reg_num += row as u32;
                    let m = read_sm(&mut b, &mp);
                    let m3 = b.vec3_xyz(m);
                    *comp = b.binop(OP_DOT, f32_ty, s3, m3);
                }
                let r = b.construct(v4, &comps);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x1D if p.len() >= 2 => {
                // nrm
                let a = read_sm(&mut b, &p[1]);
                let a3 = b.vec3_xyz(a);
                let n3 = b.glsl1(GLSL_NORMALIZE, v3, a3);
                let aw = b.extract(f32_ty, a, 3);
                let r = b.vec4_xyz_w(n3, aw);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x20 if p.len() >= 3 => {
                let x = read_sm(&mut b, &p[1]);
                let y = read_sm(&mut b, &p[2]);
                let r = b.glsl2(GLSL_POW, v4, x, y);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x23 if p.len() >= 2 => {
                let a = read_sm(&mut b, &p[1]);
                let r = b.glsl1(GLSL_FABS, v4, a);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x58 if p.len() >= 4 => {
                // cmp dst, src0, src1, src2 -> (src0 >= 0 ? src1 : src2)
                let c = read_sm(&mut b, &p[1]);
                let a = read_sm(&mut b, &p[2]);
                let e = read_sm(&mut b, &p[3]);
                let cond = b.binop(OP_F_ORD_GREATER_EQUAL, bv4, c, zero_v4);
                let r = b.triop(OP_SELECT, v4, cond, a, e);
                write_sm(&mut b, &p[0], r, sat);
            }
            0x41 if !p.is_empty() && is_ps => {
                // texkill: if any(src < 0) discard
                let s = read_sm(&mut b, &p[0]);
                let lt = b.binop(OP_F_ORD_LESS_THAN, bv4, s, zero_v4);
                let any_lt = b.unop(OP_ANY, bool_ty, lt);
                let klbl = b.alloc_id();
                let mlbl = b.alloc_id();
                push_inst(&mut b.body, OP_SELECTION_MERGE, &[mlbl, 0]);
                push_inst(&mut b.body, OP_BRANCH_CONDITIONAL, &[any_lt, klbl, mlbl]);
                b.label(klbl);
                push_inst(&mut b.body, OP_KILL, &[]);
                b.label(mlbl);
            }
            0x42 if p.len() >= 3 => {
                // texld dst, coord, sampler
                let coord = read_sm(&mut b, &p[1]);
                let slot = p[2].reg_num;
                if let (Some(&tv), Some(&sv)) = (tex_vars.get(&slot), samp_vars.get(&slot)) {
                    let img_v = b.load(img_ty, tv);
                    let samp_v = b.load(samp_ty, sv);
                    let si = b.binop(OP_SAMPLED_IMAGE, si_ty, img_v, samp_v);
                    let uv = b.vec2_xy(coord);
                    let col = if is_ps {
                        b.binop(OP_IMAGE_SAMPLE_IMPLICIT_LOD, v4, si, uv)
                    } else {
                        let lod = b.const_f32(0.0);
                        let id = b.alloc_id();
                        push_inst(&mut b.body, OP_IMAGE_SAMPLE_EXPLICIT_LOD, &[v4, id, si, uv, 0x2, lod]);
                        id
                    };
                    write_sm(&mut b, &p[0], col, sat);
                }
            }
            _ => {}
        }
    }

    let i0 = b.const_i32(0);
    let out_ptr_v4 = b.ty_ptr(SC_OUTPUT, v4);
    for (key, (gvar, is_pv)) in out_vars {
        if let Some(&lvar) = out_locals.get(&key) {
            let val = b.load(v4, lvar);
            if is_pv {
                let dst = b.access_chain(out_ptr_v4, gvar, &[i0]);
                b.store(dst, val);
            } else {
                b.store(gvar, val);
            }
        }
    }
    push_inst(&mut b.body, OP_RETURN, &[]);
    Ok(b.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate_with_spirv_val(name: &str, spv: &[u32]) {
        assert_eq!(spv.first().copied(), Some(SPIRV_MAGIC), "{name}: bad magic");
        let Ok(check) = std::process::Command::new("which").arg("spirv-val").output() else {
            return;
        };
        if !check.status.success() {
            return;
        }
        let path = std::env::temp_dir().join(format!("verdigris-val-{}-{name}.spv", std::process::id()));
        let bytes: Vec<u8> = spv.iter().flat_map(|w| w.to_le_bytes()).collect();
        std::fs::write(&path, bytes).unwrap();
        let out = std::process::Command::new("spirv-val")
            .args(["--target-env", "vulkan1.1", path.to_str().unwrap()])
            .output()
            .unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(
            out.status.success(),
            "spirv-val failed for {name}:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn dxbc_vs_ps_tex_cf_compiles_to_valid_spirv() {
        let vs_src = r#"
            cbuffer Frame : register(b0) { float4x4 mvp; };
            struct VSIn { float3 pos : POSITION; float4 col : COLOR; float2 uv : TEXCOORD0; };
            struct VSOut { float4 pos : SV_POSITION; float4 col : COLOR; float2 uv : TEXCOORD0; };
            VSOut VSMain(VSIn input) {
                VSOut o;
                o.pos = mul(float4(input.pos, 1.0), mvp);
                o.col = input.col;
                o.uv = input.uv;
                return o;
            }
        "#;
        let ps_src = r#"
            Texture2D tex0 : register(t0);
            SamplerState samp0 : register(s0);
            cbuffer Tint : register(b0) { float4 tint; };
            struct PSIn { float4 pos : SV_POSITION; float4 col : COLOR; float2 uv : TEXCOORD0; };
            float4 PSMain(PSIn input) : SV_TARGET {
                float4 c = tex0.Sample(samp0, input.uv);
                return c * input.col * tint;
            }
        "#;
        let vs_prog = dxbc::parse(&dxbc::compile_hlsl(vs_src, "VSMain", "vs_4_0").unwrap()).unwrap();
        let ps_prog = dxbc::parse(&dxbc::compile_hlsl(ps_src, "PSMain", "ps_4_0").unwrap()).unwrap();
        let vs_spv = compile_dxbc_to_spirv(&vs_prog, None).unwrap();
        let ps_spv = compile_dxbc_to_spirv(&ps_prog, Some(&[(1, 0), (2, 1)])).unwrap();
        validate_with_spirv_val("dxbc_vs", &vs_spv);
        validate_with_spirv_val("dxbc_ps", &ps_spv);
        validate_with_spirv_val("passthrough_ps", &build_passthrough_ps_spirv());
    }

    #[test]
    fn dxbc_if_loop_discard_and_cs_uav_compile_to_valid_spirv() {
        // Hand-constructed DXBC Program exercising If/Else/EndIf, Loop/BreakC/EndLoop, Discard
        let prog = dxbc::Program {
            stage: ShaderStage::Pixel,
            major: 5,
            minor: 0,
            temp_count: 4,
            thread_group_size: [1, 1, 1],
            inputs: vec![dxbc::SignatureParam {
                semantic_name: "COLOR".into(),
                semantic_index: 0,
                system_value: 0,
                component_type: 3,
                register: 0,
                mask: 0xF,
                rw_mask: 0xF,
            }],
            outputs: vec![dxbc::SignatureParam {
                semantic_name: "SV_TARGET".into(),
                semantic_index: 0,
                system_value: 0,
                component_type: 3,
                register: 0,
                mask: 0xF,
                rw_mask: 0xF,
            }],
            instructions: vec![
                dxbc::Instruction {
                    opcode: Opcode::Mov,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        Operand { file: RegFile::Temp, index: [0, 0], ..Default::default() },
                        Operand { file: RegFile::Input, index: [0, 0], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: Opcode::Lt,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        Operand { file: RegFile::Temp, index: [1, 0], write_mask: 1, ..Default::default() },
                        Operand { file: RegFile::Temp, index: [0, 0], swizzle: [3, 3, 3, 3], ..Default::default() },
                        Operand { file: RegFile::Imm, imm: [0.1f32.to_bits(); 4], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: Opcode::Discard,
                    saturate: false,
                    nz_test: true,
                    operands: vec![Operand { file: RegFile::Temp, index: [1, 0], swizzle: [0, 0, 0, 0], ..Default::default() }],
                },
                dxbc::Instruction {
                    opcode: Opcode::Loop,
                    saturate: false,
                    nz_test: false,
                    operands: vec![],
                },
                dxbc::Instruction {
                    opcode: Opcode::BreakC,
                    saturate: false,
                    nz_test: true,
                    operands: vec![Operand { file: RegFile::Temp, index: [1, 0], swizzle: [0, 0, 0, 0], ..Default::default() }],
                },
                dxbc::Instruction {
                    opcode: Opcode::EndLoop,
                    saturate: false,
                    nz_test: false,
                    operands: vec![],
                },
                dxbc::Instruction {
                    opcode: Opcode::Mov,
                    saturate: true,
                    nz_test: false,
                    operands: vec![
                        Operand { file: RegFile::Output, index: [0, 0], ..Default::default() },
                        Operand { file: RegFile::Temp, index: [0, 0], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: Opcode::Ret,
                    saturate: false,
                    nz_test: false,
                    operands: vec![],
                },
            ],
        };
        let spv = compile_dxbc_to_spirv(&prog, None).unwrap();
        validate_with_spirv_val("dxbc_cf", &spv);

        let cs = dxbc::Program {
            stage: ShaderStage::Compute,
            major: 5,
            minor: 0,
            temp_count: 2,
            thread_group_size: [64, 1, 1],
            inputs: Vec::new(),
            outputs: Vec::new(),
            instructions: vec![
                dxbc::Instruction {
                    opcode: Opcode::IShl,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        Operand { file: RegFile::Temp, index: [0, 0], write_mask: 1, ..Default::default() },
                        Operand { file: RegFile::ThreadId, swizzle: [0, 0, 0, 0], ..Default::default() },
                        Operand { file: RegFile::Imm, imm: [2; 4], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: Opcode::StoreRaw,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        Operand { file: RegFile::Uav, index: [0, 0], write_mask: 1, ..Default::default() },
                        Operand { file: RegFile::Temp, index: [0, 0], swizzle: [0, 0, 0, 0], ..Default::default() },
                        Operand { file: RegFile::ThreadId, ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: Opcode::Ret,
                    saturate: false,
                    nz_test: false,
                    operands: vec![],
                },
            ],
        };
        let cs_spv = compile_dxbc_to_spirv(&cs, None).unwrap();
        validate_with_spirv_val("dxbc_cs", &cs_spv);
    }

    #[test]
    fn d3d9_ff_and_sm3_shaders_compile_to_valid_spirv() {
        validate_with_spirv_val("d3d9_ff_vs", &build_d3d9_ff_vs_spirv());
        validate_with_spirv_val("d3d9_ff_ps", &build_d3d9_ff_ps_spirv());

        // SM 3.0 VS: vs_3_0, dcl_position v0, dcl_position o0, m4x4 o0, v0, c0, end
        let sm3_vs = [
            0xFFFE_0300,
            0x0200_001F, 0x8000_0000, 0x900F_0000, // dcl_position v0
            0x0200_001F, 0x8000_0000, 0xE00F_0000, // dcl_position o0
            0x0300_0014, 0xE00F_0000, 0x90E4_0000, 0xA0E4_0000, // m4x4 o0, v0, c0
            0x0000_FFFF,
        ];
        // SM 3.0 PS: ps_3_0, dcl_texcoord v0, texld r0, v0, s0, mov oC0, r0, end
        let sm3_ps = [
            0xFFFF_0300,
            0x0200_001F, 0x8000_0005, 0x900F_0000, // dcl_texcoord v0
            0x0200_001F, 0x8200_0000, 0xA000_0800, // dcl_2d s0
            0x0300_0042, 0x800F_0000, 0x90E4_0000, 0xA0E4_0800, // texld r0, v0, s0
            0x0200_0001, 0x800F_0800, 0x80E4_0000, // mov oC0, r0
            0x0000_FFFF,
        ];
        validate_with_spirv_val("d3d9_sm3_vs", &compile_d3d9_sm23_to_spirv(&sm3_vs).unwrap());
        validate_with_spirv_val("d3d9_sm3_ps", &compile_d3d9_sm23_to_spirv(&sm3_ps).unwrap());
    }
}
