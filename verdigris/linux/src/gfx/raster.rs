//! Pure-Rust software 3D rasterizer shared by Direct3D 11 and Direct3D 9:
//! clip-space projection, perspective-correct barycentric attribute interpolation,
//! depth buffering, culling, wireframe/solid fill, alpha blending, and texture sampling.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    #[allow(dead_code)]
    pub fn from_array(a: [f32; 4]) -> Self {
        Self::new(a[0], a[1], a[2], a[3])
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }

    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z, self.w + o.w)
    }

    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z, self.w - o.w)
    }

    pub fn mul(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y, self.z * o.z, self.w * o.w)
    }

    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s, self.w * s)
    }

    #[allow(dead_code)]
    pub fn dot4(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }

    pub fn dot3(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn lerp(self, o: Self, t: f32) -> Self {
        self.add(o.sub(self).scale(t))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub fn identity() -> Self {
        Self([
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[allow(dead_code)]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut m = [0.0f32; 16];
        for (i, slot) in m.iter_mut().enumerate() {
            if let Some(chunk) = bytes.get(i * 4..i * 4 + 4) {
                *slot = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            }
        }
        Self(m)
    }

    pub fn mul_mat(&self, rhs: &Self) -> Self {
        let mut out = [0.0f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                out[r * 4 + c] = (0..4).map(|k| self.0[r * 4 + k] * rhs.0[k * 4 + c]).sum();
            }
        }
        Self(out)
    }

    /// DirectX row-vector `v * M` transformation (`[x y z w] * M`).
    pub fn mul_row_vec4(&self, v: Vec4) -> Vec4 {
        Vec4::new(
            v.x * self.0[0] + v.y * self.0[4] + v.z * self.0[8] + v.w * self.0[12],
            v.x * self.0[1] + v.y * self.0[5] + v.z * self.0[9] + v.w * self.0[13],
            v.x * self.0[2] + v.y * self.0[6] + v.z * self.0[10] + v.w * self.0[14],
            v.x * self.0[3] + v.y * self.0[7] + v.z * self.0[11] + v.w * self.0[15],
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    Nearest,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressMode {
    Wrap,
    Clamp,
    Mirror,
}

#[derive(Clone, Debug)]
pub struct SamplerDesc {
    pub filter: FilterMode,
    pub address_u: AddressMode,
    pub address_v: AddressMode,
}

impl Default for SamplerDesc {
    fn default() -> Self {
        Self {
            filter: FilterMode::Linear,
            address_u: AddressMode::Wrap,
            address_v: AddressMode::Wrap,
        }
    }
}

#[derive(Clone)]
pub struct Surface2D {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Surface2D {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Self {
            width: w,
            height: h,
            rgba: vec![0; (w as usize) * (h as usize) * 4],
        }
    }

    pub fn clear_color(&mut self, color: [f32; 4]) {
        let r = (color[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (color[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (color[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        for px in self.rgba.as_chunks_mut::<4>().0.iter_mut() {
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = a;
        }
    }

    #[inline]
    pub fn read_texel(&self, x: i32, y: i32) -> Vec4 {
        let cx = x.clamp(0, self.width as i32 - 1) as usize;
        let cy = y.clamp(0, self.height as i32 - 1) as usize;
        let idx = (cy * self.width as usize + cx) * 4;
        Vec4::new(
            f32::from(self.rgba[idx]) / 255.0,
            f32::from(self.rgba[idx + 1]) / 255.0,
            f32::from(self.rgba[idx + 2]) / 255.0,
            f32::from(self.rgba[idx + 3]) / 255.0,
        )
    }

    pub fn sample(&self, u: f32, v: f32, sampler: &SamplerDesc) -> Vec4 {
        let wrap = |c: f32, mode: AddressMode| -> f32 {
            match mode {
                AddressMode::Wrap => c.rem_euclid(1.0),
                AddressMode::Clamp => c.clamp(0.0, 1.0),
                AddressMode::Mirror => {
                    let t = c.rem_euclid(2.0);
                    if t > 1.0 { 2.0 - t } else { t }
                }
            }
        };
        let uu = wrap(u, sampler.address_u);
        let vv = wrap(v, sampler.address_v);
        match sampler.filter {
            FilterMode::Nearest => {
                let ix = ((uu * self.width as f32).floor() as i32).clamp(0, self.width as i32 - 1);
                let iy = ((vv * self.height as f32).floor() as i32).clamp(0, self.height as i32 - 1);
                self.read_texel(ix, iy)
            }
            FilterMode::Linear => {
                let fx = uu * self.width as f32 - 0.5;
                let fy = vv * self.height as f32 - 0.5;
                let x0 = fx.floor() as i32;
                let y0 = fy.floor() as i32;
                let tx = fx - x0 as f32;
                let ty = fy - y0 as f32;
                let c00 = self.read_texel(x0, y0);
                let c10 = self.read_texel(x0 + 1, y0);
                let c01 = self.read_texel(x0, y0 + 1);
                let c11 = self.read_texel(x0 + 1, y0 + 1);
                c00.lerp(c10, tx).lerp(c01.lerp(c11, tx), ty)
            }
        }
    }
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct DepthSurface {
    pub width: u32,
    pub height: u32,
    pub values: Vec<f32>,
}

impl DepthSurface {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Self {
            width: w,
            height: h,
            values: vec![1.0; (w as usize) * (h as usize)],
        }
    }

    pub fn clear(&mut self, depth: f32) {
        self.values.fill(depth);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    PointList,
    LineList,
    LineStrip,
    TriangleList,
    TriangleStrip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullMode {
    None,
    Front,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillMode {
    Solid,
    Wireframe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpFunc {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

impl CmpFunc {
    #[inline]
    pub fn test(self, new_z: f32, cur_z: f32) -> bool {
        match self {
            CmpFunc::Never => false,
            CmpFunc::Less => new_z < cur_z,
            CmpFunc::Equal => (new_z - cur_z).abs() < 1e-6,
            CmpFunc::LessEqual => new_z <= cur_z,
            CmpFunc::Greater => new_z > cur_z,
            CmpFunc::NotEqual => (new_z - cur_z).abs() >= 1e-6,
            CmpFunc::GreaterEqual => new_z >= cur_z,
            CmpFunc::Always => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    InvSrcColor,
    SrcAlpha,
    InvSrcAlpha,
    DestAlpha,
    InvDestAlpha,
    DestColor,
    InvDestColor,
}

impl BlendFactor {
    fn rgb(self, src: Vec4, dst: Vec4) -> Vec4 {
        match self {
            BlendFactor::Zero => Vec4::ZERO,
            BlendFactor::One => Vec4::new(1.0, 1.0, 1.0, 1.0),
            BlendFactor::SrcColor => src,
            BlendFactor::InvSrcColor => Vec4::new(1.0 - src.x, 1.0 - src.y, 1.0 - src.z, 1.0 - src.w),
            BlendFactor::SrcAlpha => Vec4::new(src.w, src.w, src.w, src.w),
            BlendFactor::InvSrcAlpha => {
                let s = 1.0 - src.w;
                Vec4::new(s, s, s, s)
            }
            BlendFactor::DestAlpha => Vec4::new(dst.w, dst.w, dst.w, dst.w),
            BlendFactor::InvDestAlpha => {
                let d = 1.0 - dst.w;
                Vec4::new(d, d, d, d)
            }
            BlendFactor::DestColor => dst,
            BlendFactor::InvDestColor => Vec4::new(1.0 - dst.x, 1.0 - dst.y, 1.0 - dst.z, 1.0 - dst.w),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 640.0,
            height: 480.0,
            min_depth: 0.0,
            max_depth: 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PipelineState {
    pub viewport: Viewport,
    pub scissor: Option<[i32; 4]>,
    pub cull: CullMode,
    pub front_ccw: bool,
    pub fill: FillMode,
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_func: CmpFunc,
    pub blend_enable: bool,
    pub src_blend: BlendFactor,
    pub dst_blend: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
}

impl Default for PipelineState {
    fn default() -> Self {
        Self {
            viewport: Viewport::default(),
            scissor: None,
            cull: CullMode::Back,
            front_ccw: false,
            fill: FillMode::Solid,
            depth_test: false,
            depth_write: true,
            depth_func: CmpFunc::Less,
            blend_enable: false,
            src_blend: BlendFactor::SrcAlpha,
            dst_blend: BlendFactor::InvSrcAlpha,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
        }
    }
}

pub const MAX_VARYINGS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct VsOutput {
    pub pos: Vec4,
    pub varyings: [Vec4; MAX_VARYINGS],
}

#[derive(Clone, Copy, Debug)]
struct ScreenVertex {
    sx: f32,
    sy: f32,
    sz: f32,
    inv_w: f32,
    varyings: [Vec4; MAX_VARYINGS],
}

fn project(v: &VsOutput, vp: &Viewport) -> Option<ScreenVertex> {
    if v.pos.w <= 1e-6 {
        return None;
    }
    let inv_w = 1.0 / v.pos.w;
    let ndc_x = v.pos.x * inv_w;
    let ndc_y = v.pos.y * inv_w;
    let ndc_z = v.pos.z * inv_w;
    let sx = vp.x + (ndc_x * 0.5 + 0.5) * vp.width;
    let sy = vp.y + (-ndc_y * 0.5 + 0.5) * vp.height;
    let sz = vp.min_depth + ndc_z * (vp.max_depth - vp.min_depth);
    Some(ScreenVertex {
        sx,
        sy,
        sz,
        inv_w,
        varyings: v.varyings,
    })
}

#[allow(clippy::too_many_arguments)]
fn write_pixel(
    target: &mut Surface2D,
    mut depth: Option<&mut DepthSurface>,
    pipe: &PipelineState,
    x: i32,
    y: i32,
    z: f32,
    varyings: &[Vec4; MAX_VARYINGS],
    ps: &dyn Fn(&[Vec4; MAX_VARYINGS]) -> Option<Vec4>,
) {
    if x < 0 || y < 0 || x >= target.width as i32 || y >= target.height as i32 {
        return;
    }
    if let Some(sc) = pipe.scissor {
        if x < sc[0] || y < sc[1] || x >= sc[2] || y >= sc[3] {
            return;
        }
    }
    let idx_px = (y as usize) * (target.width as usize) + (x as usize);
    if pipe.depth_test {
        if let Some(ref mut ds) = depth {
            if idx_px < ds.values.len() && !pipe.depth_func.test(z, ds.values[idx_px]) {
                return;
            }
        }
    }
    let Some(mut color) = ps(varyings) else {
        return; // discard
    };
    if pipe.depth_test && pipe.depth_write {
        if let Some(ref mut ds) = depth {
            if idx_px < ds.values.len() {
                ds.values[idx_px] = z;
            }
        }
    }
    let byte_idx = idx_px * 4;
    if pipe.blend_enable {
        let dst = Vec4::new(
            f32::from(target.rgba[byte_idx]) / 255.0,
            f32::from(target.rgba[byte_idx + 1]) / 255.0,
            f32::from(target.rgba[byte_idx + 2]) / 255.0,
            f32::from(target.rgba[byte_idx + 3]) / 255.0,
        );
        let sf = pipe.src_blend.rgb(color, dst);
        let df = pipe.dst_blend.rgb(color, dst);
        color = color.mul(sf).add(dst.mul(df));
    }
    target.rgba[byte_idx] = (color.x.clamp(0.0, 1.0) * 255.0).round() as u8;
    target.rgba[byte_idx + 1] = (color.y.clamp(0.0, 1.0) * 255.0).round() as u8;
    target.rgba[byte_idx + 2] = (color.z.clamp(0.0, 1.0) * 255.0).round() as u8;
    target.rgba[byte_idx + 3] = (color.w.clamp(0.0, 1.0) * 255.0).round() as u8;
}

fn raster_line(
    target: &mut Surface2D,
    mut depth: Option<&mut DepthSurface>,
    pipe: &PipelineState,
    a: &ScreenVertex,
    b: &ScreenVertex,
    ps: &dyn Fn(&[Vec4; MAX_VARYINGS]) -> Option<Vec4>,
) {
    let dx = b.sx - a.sx;
    let dy = b.sy - a.sy;
    let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 8192.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (a.sx + dx * t).round() as i32;
        let y = (a.sy + dy * t).round() as i32;
        let z = a.sz + (b.sz - a.sz) * t;
        let mut vars = [Vec4::ZERO; MAX_VARYINGS];
        for (v, (va, vb)) in vars
            .iter_mut()
            .zip(a.varyings.iter().zip(b.varyings.iter()))
        {
            *v = va.lerp(*vb, t);
        }
        write_pixel(target, depth.as_deref_mut(), pipe, x, y, z, &vars, ps);
    }
}

/// Clip a triangle against `w > eps` and `z >= 0` (`z + w * 0 >= 0`) using Sutherland-Hodgman.
fn clip_near(tri: [VsOutput; 3]) -> Vec<[VsOutput; 3]> {
    let mut poly = vec![tri[0], tri[1], tri[2]];
    // Plane 1: pos.w >= 1e-4
    let mut stage = Vec::new();
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let da = a.pos.w - 1e-4;
        let db = b.pos.w - 1e-4;
        let ina = da >= 0.0;
        let inb = db >= 0.0;
        if ina && inb {
            stage.push(b);
        } else if ina && !inb {
            let t = da / (da - db);
            stage.push(lerp_vs(&a, &b, t));
        } else if !ina && inb {
            let t = da / (da - db);
            stage.push(lerp_vs(&a, &b, t));
            stage.push(b);
        }
    }
    poly = stage;
    if poly.len() < 3 {
        return Vec::new();
    }
    // Plane 2: pos.z >= 0 (D3D clip space z in [0, w])
    let mut stage2 = Vec::new();
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let da = a.pos.z;
        let db = b.pos.z;
        let ina = da >= 0.0;
        let inb = db >= 0.0;
        if ina && inb {
            stage2.push(b);
        } else if ina && !inb {
            let t = da / (da - db);
            stage2.push(lerp_vs(&a, &b, t));
        } else if !ina && inb {
            let t = da / (da - db);
            stage2.push(lerp_vs(&a, &b, t));
            stage2.push(b);
        }
    }
    if stage2.len() < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(stage2.len() - 2);
    for i in 1..stage2.len() - 1 {
        out.push([stage2[0], stage2[i], stage2[i + 1]]);
    }
    out
}

fn lerp_vs(a: &VsOutput, b: &VsOutput, t: f32) -> VsOutput {
    let mut varyings = [Vec4::ZERO; MAX_VARYINGS];
    for (v, (va, vb)) in varyings.iter_mut().zip(a.varyings.iter().zip(b.varyings.iter())) {
        *v = va.lerp(*vb, t);
    }
    VsOutput {
        pos: a.pos.lerp(b.pos, t),
        varyings,
    }
}

fn raster_triangle(
    target: &mut Surface2D,
    mut depth: Option<&mut DepthSurface>,
    pipe: &PipelineState,
    tri: [VsOutput; 3],
    ps: &dyn Fn(&[Vec4; MAX_VARYINGS]) -> Option<Vec4>,
) {
    for clipped in clip_near(tri) {
        let (Some(v0), Some(v1), Some(v2)) = (
            project(&clipped[0], &pipe.viewport),
            project(&clipped[1], &pipe.viewport),
            project(&clipped[2], &pipe.viewport),
        ) else {
            continue;
        };

        // Signed screen-space area (in Y-down coordinates: positive = clockwise on screen!).
        let area = (v1.sx - v0.sx) * (v2.sy - v0.sy) - (v1.sy - v0.sy) * (v2.sx - v0.sx);
        if area.abs() < 1e-5 {
            continue;
        }
        let is_front = if pipe.front_ccw { area < 0.0 } else { area > 0.0 };
        match pipe.cull {
            CullMode::Back if !is_front => continue,
            CullMode::Front if is_front => continue,
            _ => {}
        }

        if pipe.fill == FillMode::Wireframe {
            raster_line(target, depth.as_deref_mut(), pipe, &v0, &v1, ps);
            raster_line(target, depth.as_deref_mut(), pipe, &v1, &v2, ps);
            raster_line(target, depth.as_deref_mut(), pipe, &v2, &v0, ps);
            continue;
        }

        let vp_left = pipe.viewport.x.floor() as i32;
        let vp_top = pipe.viewport.y.floor() as i32;
        let vp_right = (pipe.viewport.x + pipe.viewport.width).ceil() as i32;
        let vp_bottom = (pipe.viewport.y + pipe.viewport.height).ceil() as i32;

        let min_x = v0.sx.min(v1.sx).min(v2.sx).floor() as i32;
        let max_x = v0.sx.max(v1.sx).max(v2.sx).ceil() as i32;
        let min_y = v0.sy.min(v1.sy).min(v2.sy).floor() as i32;
        let max_y = v0.sy.max(v1.sy).max(v2.sy).ceil() as i32;

        let x0 = min_x.max(vp_left).max(0);
        let x1 = max_x.min(vp_right - 1).min(target.width as i32 - 1);
        let y0 = min_y.max(vp_top).max(0);
        let y1 = max_y.min(vp_bottom - 1).min(target.height as i32 - 1);
        if x0 > x1 || y0 > y1 {
            continue;
        }

        let inv_area = 1.0 / area;
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((v2.sx - v1.sx) * (py - v1.sy) - (v2.sy - v1.sy) * (px - v1.sx)) * inv_area;
                let w1 = ((v0.sx - v2.sx) * (py - v2.sy) - (v0.sy - v2.sy) * (px - v2.sx)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-5 || w1 < -1e-5 || w2 < -1e-5 {
                    continue;
                }
                let pw0 = w0 * v0.inv_w;
                let pw1 = w1 * v1.inv_w;
                let pw2 = w2 * v2.inv_w;
                let pw_sum = pw0 + pw1 + pw2;
                if pw_sum <= 0.0 {
                    continue;
                }
                let z = (w0 * v0.sz + w1 * v1.sz + w2 * v2.sz).clamp(0.0, 1.0);
                let inv_sum = 1.0 / pw_sum;
                let mut vars = [Vec4::ZERO; MAX_VARYINGS];
                for (v, ((v0i, v1i), v2i)) in vars.iter_mut().zip(
                    v0.varyings
                        .iter()
                        .zip(v1.varyings.iter())
                        .zip(v2.varyings.iter()),
                ) {
                    *v = v0i
                        .scale(pw0)
                        .add(v1i.scale(pw1))
                        .add(v2i.scale(pw2))
                        .scale(inv_sum);
                }
                write_pixel(target, depth.as_deref_mut(), pipe, x, y, z, &vars, ps);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_primitives(
    target: &mut Surface2D,
    mut depth: Option<&mut DepthSurface>,
    pipe: &PipelineState,
    topology: Topology,
    indices: Option<&[u32]>,
    count: usize,
    vs: &dyn Fn(usize) -> VsOutput,
    ps: &dyn Fn(&[Vec4; MAX_VARYINGS]) -> Option<Vec4>,
) {
    let vertex_at = |i: usize| -> usize {
        match indices {
            Some(idx) => idx[i] as usize,
            None => i,
        }
    };

    match topology {
        Topology::PointList => {
            for i in 0..count {
                let vo = vs(vertex_at(i));
                if let Some(sv) = project(&vo, &pipe.viewport) {
                    write_pixel(
                        target,
                        depth.as_deref_mut(),
                        pipe,
                        sv.sx.round() as i32,
                        sv.sy.round() as i32,
                        sv.sz,
                        &sv.varyings,
                        ps,
                    );
                }
            }
        }
        Topology::LineList => {
            for i in (0..count / 2).map(|k| k * 2) {
                let a = vs(vertex_at(i));
                let b = vs(vertex_at(i + 1));
                if let (Some(sa), Some(sb)) = (project(&a, &pipe.viewport), project(&b, &pipe.viewport)) {
                    raster_line(target, depth.as_deref_mut(), pipe, &sa, &sb, ps);
                }
            }
        }
        Topology::LineStrip => {
            if count >= 2 {
                let mut prev = project(&vs(vertex_at(0)), &pipe.viewport);
                for i in 1..count {
                    let cur = project(&vs(vertex_at(i)), &pipe.viewport);
                    if let (Some(sa), Some(sb)) = (prev, cur) {
                        raster_line(target, depth.as_deref_mut(), pipe, &sa, &sb, ps);
                    }
                    prev = cur;
                }
            }
        }
        Topology::TriangleList => {
            for i in (0..count / 3).map(|k| k * 3) {
                let tri = [vs(vertex_at(i)), vs(vertex_at(i + 1)), vs(vertex_at(i + 2))];
                raster_triangle(target, depth.as_deref_mut(), pipe, tri, ps);
            }
        }
        Topology::TriangleStrip => {
            if count >= 3 {
                for i in 0..count - 2 {
                    let tri = if i % 2 == 0 {
                        [vs(vertex_at(i)), vs(vertex_at(i + 1)), vs(vertex_at(i + 2))]
                    } else {
                        [vs(vertex_at(i + 1)), vs(vertex_at(i)), vs(vertex_at(i + 2))]
                    };
                    raster_triangle(target, depth.as_deref_mut(), pipe, tri, ps);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_colored_triangle_and_depth_buffer() {
        let mut surf = Surface2D::new(64, 64);
        surf.clear_color([0.0, 0.0, 1.0, 1.0]);
        let mut depth = DepthSurface::new(64, 64);
        let pipe = PipelineState {
            viewport: Viewport {
                x: 0.0,
                y: 0.0,
                width: 64.0,
                height: 64.0,
                min_depth: 0.0,
                max_depth: 1.0,
            },
            cull: CullMode::None,
            depth_test: true,
            ..Default::default()
        };
        let verts = [
            (Vec4::new(0.0, 0.8, 0.5, 1.0), Vec4::new(1.0, 0.0, 0.0, 1.0)),
            (Vec4::new(0.8, -0.8, 0.5, 1.0), Vec4::new(0.0, 1.0, 0.0, 1.0)),
            (Vec4::new(-0.8, -0.8, 0.5, 1.0), Vec4::new(0.0, 0.0, 1.0, 1.0)),
        ];
        draw_primitives(
            &mut surf,
            Some(&mut depth),
            &pipe,
            Topology::TriangleList,
            None,
            3,
            &|i| {
                let mut varyings = [Vec4::ZERO; MAX_VARYINGS];
                varyings[0] = verts[i].1;
                VsOutput {
                    pos: verts[i].0,
                    varyings,
                }
            },
            &|vars| Some(vars[0]),
        );
        // Corner remains blue background.
        assert_eq!(&surf.rgba[0..4], &[0, 0, 255, 255]);
        // Center (32, 32) was rasterized with blended vertex colors!
        let center = (32 * 64 + 32) * 4;
        assert!(surf.rgba[center] > 30);
        assert!(surf.rgba[center + 1] > 30);
        assert!(depth.values[32 * 64 + 32] < 0.6);
    }
}
