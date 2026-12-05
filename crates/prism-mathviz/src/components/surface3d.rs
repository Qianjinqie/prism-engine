//! `Surface3D` 组件（V3.2 · P0-c；V3.3 · T03 补面填充 + 明暗 + 坐标轴刻度）。
//!
//! 数学空间示意图（透视网格 + 函数曲面 + 半透明积分微元 + 深度排序），
//! **非物理光追**（Q2 拍板）。
//!
//! # V3.3 修的是什么（V3.2 的 R4 缺陷：曲面只有线框）
//! V3.2 的 `render_surface` 只往面片表里推**线段**（`sub_id = 1`），一个四边形
//! 面积都没填 —— 成片里"曲面"是一张金色网格，视口内非背景像素占比实测
//! **2.15%**，抽帧的判断就是"什么都没有"。V3.3 改成**三趟渲染**：
//!
//! | 趟 | `sub_id` | 内容 | 排序 |
//! |---|---|---|---|
//! | 1 | 0 | 四边形填充（颜色 = 色图 × Lambert 明暗，alpha = 1） | 远→近 |
//! | 2 | 1 | 网格线（V3.2 原样，alpha 降到 0.35） | 远→近 |
//! | 3 | 0 | 半透明积分微元（V3.2 原样） | 远→近 |
//!
//! 面填充**不透明**，所以 painter 算法逐片远→近覆盖即得到正确遮挡；排序键
//! （[`ZBuffer::sort_key`]）一个字都没动 —— 这是刻意的：排序是全序断言
//! （`depth_key_is_total_order`）的锚点，换成深度交织会把它推倒。
//!
//! # 2.5D 降级（Q2 附加约束）
//! [`RenderDim::Orthographic25D`] 只改投影矩阵（正交替透视）+ 手绘透视网格，
//! **联动语义不降**：微元仍从 `&EvalContext` 读 s、仍带动公式与数字。
//!
//! # 确定性（G2）
//! 法向 / 光照只用 `+ − × ÷` 与 `sqrt`（[`prism_math::det_scalar::det_sqrt`]），
//! 颜色走 [`crate::color`] 的唯一实现；遍历顺序固定 `for i { for j }`。

use prism_io::Fbuf16F;
use prism_math::det_scalar::det_sqrt;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::text::{draw_text_counted, GlyphMemo, HAlign, TextSpec};
use super::{MathComponent, Viewport};
use crate::color::{clamp01, height_gradient, hsl_to_rgb};
use crate::eval::EvalContext;
use crate::render3d::{
    depth_bucket, project_ortho, project_perspective, render_faces, Face, View3DState, ZBuffer,
};

/// 渲染维度（P0 透视 3D / 降级 2.5D 正交）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderDim {
    /// 透视 3D 示意图（P0 主路线）。
    Perspective3D,
    /// 2.5D 正交降级（只降渲染维度，不降联动语义）。
    Orthographic25D,
}

/// 着色模式（V3.3 · §5.1）。默认 [`ShadeMode::FilledWire`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadeMode {
    /// 只画线框（V3.2 行为；留作反向自证与低开销场景）。
    Wireframe,
    /// 只填面（不画网格线）。
    Filled,
    /// 面填充 + 网格线叠加（默认）。
    FilledWire,
}

/// 色图（V3.3 · §5.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMap {
    /// 按高度取紫→青渐变。
    Height,
    /// 按高度的小数部分取色相环（相位带，对标 domain coloring 的观感）。
    Phase,
    /// 单色（网格色）× 明暗。
    Mono,
}

/// 光照参数（V3.3 · §5.1）：`ambient + diffuse · max(0, n·l)`。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSpec {
    /// 光线方向（模型空间，右上前方；内部归一化）。
    pub dir: (f64, f64, f64),
    /// 环境光（0..1；保证背光面不全黑）。
    pub ambient: f32,
    /// 漫反射系数（0..1）。
    pub diffuse: f32,
}

impl LightSpec {
    /// 默认光：右上前方，环境 0.34、漫反射 0.72。
    pub fn default_light() -> Self {
        Self { dir: (0.45, -0.55, 0.70), ambient: 0.34, diffuse: 0.72 }
    }

    /// 归一化光向量（纯函数）。
    fn unit_dir(self) -> (f64, f64, f64) {
        let (x, y, z) = self.dir;
        let len: f64 = det_sqrt(x * x + y * y + z * z);
        if !(len > 1e-9) || !len.is_finite() {
            return (0.0, 0.0, 1.0);
        }
        (x / len, y / len, z / len)
    }
}

/// 3D 视图参数（公开别名；实现复用 render3d::View3DState）。
pub type View3D = View3DState;

/// 网格规格。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSpec {
    /// u 方向网格数。
    pub nu: usize,
    /// v 方向网格数。
    pub nv: usize,
    /// 网格颜色 RGBA。
    pub color: [f32; 4],
}

/// 函数曲面（纯函数；`s` 从 `&EvalContext` 读，不改签名）。
#[derive(Debug, Clone, Copy)]
pub struct SurfaceFn {
    /// u 采样数。
    pub samples_u: usize,
    /// v 采样数。
    pub samples_v: usize,
    /// 曲面函数：`f(u, v, ctx) -> z`（纯函数，从 ctx 读 s）。
    pub f: fn(f64, f64, &EvalContext) -> f64,
}

/// 半透明积分微元（沿 x 移动，从 context 读 s 驱动）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicroElement {
    /// u 位置（数学域）。
    pub u: f64,
    /// v 位置（数学域）。
    pub v: f64,
    /// 颜色 RGBA（含 alpha 0.12–0.38）。
    pub color: [f32; 4],
    /// 微元宽度（u 方向）。
    pub width: f64,
}

/// 曲面格点（u, v, z, 投影）。
#[derive(Debug, Clone, Copy)]
struct GridPoint {
    u: f64,
    v: f64,
    z: f64,
    proj: (f32, f32, f64),
}

impl GridPoint {
    /// 模型空间坐标（u,v ∈ [0,1] → x,y ∈ [-1,1]，z 原样）。
    fn model(self) -> (f64, f64, f64) {
        (self.u * 2.0 - 1.0, self.v * 2.0 - 1.0, self.z)
    }
}

/// Surface3D 示意图组件。
#[derive(Debug, Clone)]
pub struct Surface3D {
    /// 3D 视图（相机 + 视口）。
    pub view: View3D,
    /// 网格规格。
    pub grid: GridSpec,
    /// 曲面函数。
    pub surface: SurfaceFn,
    /// 微元列表。
    pub micro_elements: Vec<MicroElement>,
    /// 渲染维度（P0 3D / 降级 2.5D）。
    pub mode: RenderDim,
    /// 着色模式（V3.3；默认面 + 线）。
    pub shade: ShadeMode,
    /// 色图（V3.3；默认相位带）。
    pub color_map: ColorMap,
    /// 光照（V3.3）。
    pub light: LightSpec,
    /// 网格线叠加 alpha（V3.3；面填充后线要降透明度才不糊）。
    pub wire_alpha: f32,
    /// 是否画坐标轴与刻度数字（V3.3；默认 true）。
    pub axis_labels: bool,
    /// 刻度数字字号（px）。
    pub label_px: f32,
}

impl Surface3D {
    /// 构造曲面组件。
    pub fn new(view: View3D, grid: GridSpec, surface: SurfaceFn) -> Self {
        Self {
            view,
            grid,
            surface,
            micro_elements: Vec::new(),
            mode: RenderDim::Perspective3D,
            shade: ShadeMode::FilledWire,
            color_map: ColorMap::Phase,
            light: LightSpec::default_light(),
            wire_alpha: 0.35,
            axis_labels: true,
            label_px: 13.0,
        }
    }

    /// 链式追加微元。
    pub fn with_micro(mut self, m: MicroElement) -> Self {
        self.micro_elements.push(m);
        self
    }

    /// 链式设置降级维度（只降渲染维度）。
    pub fn with_mode(mut self, mode: RenderDim) -> Self {
        self.mode = mode;
        self
    }

    /// 链式设置着色模式。
    pub fn with_shade(mut self, shade: ShadeMode) -> Self {
        self.shade = shade;
        self
    }

    /// 链式设置色图。
    pub fn with_color_map(mut self, map: ColorMap) -> Self {
        self.color_map = map;
        self
    }

    /// 链式设置光照。
    pub fn with_light(mut self, light: LightSpec) -> Self {
        self.light = light;
        self
    }

    /// 投影函数（按 mode 分派）。
    fn project(&self, p: (f64, f64, f64)) -> (f32, f32, f64) {
        match self.mode {
            RenderDim::Perspective3D => project_perspective(p, &self.view),
            RenderDim::Orthographic25D => project_ortho(p, &self.view),
        }
    }

    /// 采样曲面格点（u,v 均在 [0,1]），返回 `nu × nv` 的格点表。
    ///
    /// 采样后做一次**取景拟合**：按投影后的实际包围盒把模型坐标等比缩放，
    /// 使曲面落在视口内留 2% 边距。不拟合的话，波峰处（z 抬高 → 离相机更近
    /// → NDC 变大）会把曲面顶出视口矩形，实测最多越界 80 px——那会盖到隔壁
    /// 组件上，也让 C8「视口内占比」失真。
    fn sample_grid(&self, ctx: &EvalContext) -> Vec<Vec<GridPoint>> {
        let nu: usize = self.grid.nu.max(2);
        let nv: usize = self.grid.nv.max(2);
        let mut grid: Vec<Vec<GridPoint>> = Vec::with_capacity(nu);
        for i in 0..nu {
            let u: f64 = i as f64 / (nu - 1) as f64;
            let mut row: Vec<GridPoint> = Vec::with_capacity(nv);
            for j in 0..nv {
                let v: f64 = j as f64 / (nv - 1) as f64;
                let z: f64 = sanitize((self.surface.f)(u, v, ctx));
                row.push(GridPoint { u, v, z, proj: (0.0, 0.0, 0.0) });
            }
            grid.push(row);
        }
        // 模型包围盒中心（缩放基准）。
        let (mut lo, mut hi) = ((f64::INFINITY, f64::INFINITY, f64::INFINITY),
                                (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
        for row in &grid {
            for g in row {
                let m = g.model();
                lo = (lo.0.min(m.0), lo.1.min(m.1), lo.2.min(m.2));
                hi = (hi.0.max(m.0), hi.1.max(m.1), hi.2.max(m.2));
            }
        }
        let c = if lo.0.is_finite() && hi.0.is_finite() {
            ((lo.0 + hi.0) * 0.5, (lo.1 + hi.1) * 0.5, (lo.2 + hi.2) * 0.5)
        } else {
            (0.0, 0.0, 0.0)
        };
        // 两轮拟合：透视除法让缩放与像素不是严格线性，一轮后通常已在框内。
        let mut k: f64 = 1.0;
        let mut proj: Vec<Vec<(f32, f32, f64)>> = vec![vec![(0.0, 0.0, 0.0); nv]; nu];
        for _ in 0..2 {
            for i in 0..nu {
                for j in 0..nv {
                    let g = grid[i][j];
                    let m = g.model();
                    let p = (c.0 + (m.0 - c.0) * k, c.1 + (m.1 - c.1) * k, c.2 + (m.2 - c.2) * k);
                    proj[i][j] = self.project(p);
                }
            }
            let (px0, py0, px1, py1) = Self::proj_bbox(&proj);
            let v = self.view.viewport;
            let (w, h) = (v.w as f64, v.h as f64);
            let bw: f64 = (px1 - px0) as f64;
            let bh: f64 = (py1 - py0) as f64;
            if !(bw > 1.0 && bh > 1.0) {
                break;
            }
            let ratio: f64 = (w * 0.98 / bw).min(h * 0.98 / bh);
            if ratio >= 0.999 {
                break;
            }
            k *= ratio.max(0.05);
        }
        for i in 0..nu {
            for j in 0..nv {
                grid[i][j].proj = proj[i][j];
            }
        }
        grid
    }

    /// 投影点集的像素包围盒 `(x0, y0, x1, y1)`。
    fn proj_bbox(proj: &[Vec<(f32, f32, f64)>]) -> (f32, f32, f32, f32) {
        let (mut x0, mut y0) = (f32::INFINITY, f32::INFINITY);
        let (mut x1, mut y1) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for row in proj {
            for p in row {
                if !p.0.is_finite() || !p.1.is_finite() {
                    continue;
                }
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
        }
        (x0, y0, x1, y1)
    }

    /// 四边形法向（两条对角叉积；退化 → 正上方）。
    fn quad_normal(a: GridPoint, b: GridPoint, c: GridPoint, d: GridPoint) -> (f64, f64, f64) {
        let (ax, ay, az) = c.model();
        let (bx, by, bz) = a.model();
        let (cx, cy, cz) = d.model();
        let (dx, dy, dz) = b.model();
        let u = (ax - bx, ay - by, az - bz);
        let v = (cx - dx, cy - dy, cz - dz);
        let n = (
            u.1 * v.2 - u.2 * v.1,
            u.2 * v.0 - u.0 * v.2,
            u.0 * v.1 - u.1 * v.0,
        );
        let len: f64 = det_sqrt(n.0 * n.0 + n.1 * n.1 + n.2 * n.2);
        if !(len > 1e-12) || !len.is_finite() {
            return (0.0, 0.0, 1.0);
        }
        (n.0 / len, n.1 / len, n.2 / len)
    }

    /// 单片的填充色：色图 → 明暗系数 → RGBA（alpha = 1）。
    fn face_color(&self, z: f64, zmin: f64, zmax: f64, lambert: f64) -> [f32; 4] {
        let span: f64 = zmax - zmin;
        let t: f32 = if span > 1e-12 { ((z - zmin) / span) as f32 } else { 0.5 };
        let t: f32 = clamp01(t);
        let base: [f32; 3] = match self.color_map {
            ColorMap::Height => height_gradient(t),
            ColorMap::Phase => {
                // 相位带：高度的小数部分 → **紫→青弧段**的色相环（0.52–0.86）。
                // 不取整圈 0..1：整圈会得到一道彩虹（红黄绿全上），与成片的
                // 紫青配色完全不搭（抽帧实测像"彩虹地形"）。弧段内仍逐格变色，
                // 但整体气质统一；明度随高度抬升（高处更亮）。
                let frac: f32 = (z - z.floor()) as f32;
                hsl_to_rgb(0.52 + 0.34 * frac, 0.62, 0.40 + 0.22 * t)
            }
            ColorMap::Mono => [self.grid.color[0], self.grid.color[1], self.grid.color[2]],
        };
        let shade: f32 = (self.light.ambient as f64 + self.light.diffuse as f64 * lambert) as f32;
        let shade: f32 = clamp01(shade);
        [
            clamp01(base[0] * shade),
            clamp01(base[1] * shade),
            clamp01(base[2] * shade),
            1.0,
        ]
    }

    /// 渲染曲面（三趟：填充 → 网格 → 微元；再叠坐标轴刻度）。
    pub fn render_surface(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, zbuf: &mut ZBuffer) {
        let grid = self.sample_grid(ctx);
        let nu: usize = grid.len();
        let nv: usize = grid.first().map_or(0, |r| r.len());
        let mut faces: Vec<Face> = Vec::new();
        let mut face_id: u32 = 0;

        // 高度范围（色图归一用；同时用于 z 轴刻度末端）。
        let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
        for row in &grid {
            for g in row {
                zmin = zmin.min(g.z);
                zmax = zmax.max(g.z);
            }
        }
        if !zmin.is_finite() || !zmax.is_finite() {
            zmin = 0.0;
            zmax = 1.0;
        }

        // ---- 趟 1：四边形填充（不透明，sub_id = 0）----
        if self.shade != ShadeMode::Wireframe {
            let l = self.light.unit_dir();
            for i in 0..nu.saturating_sub(1) {
                for j in 0..nv.saturating_sub(1) {
                    let a = grid[i][j];
                    let b = grid[i + 1][j];
                    let d = grid[i][j + 1];
                    let c = grid[i + 1][j + 1];
                    let n = Self::quad_normal(a, b, c, d);
                    let lambert: f64 = (n.0 * l.0 + n.1 * l.1 + n.2 * l.2).max(0.0);
                    let z_mid: f64 = (a.z + b.z + c.z + d.z) * 0.25;
                    let color: [f32; 4] = self.face_color(z_mid, zmin, zmax, lambert);
                    let depth: f64 = (a.proj.2 + b.proj.2 + c.proj.2 + d.proj.2) * 0.25;
                    faces.push(Face {
                        points: vec![
                            (a.proj.0, a.proj.1),
                            (b.proj.0, b.proj.1),
                            (c.proj.0, c.proj.1),
                            (d.proj.0, d.proj.1),
                        ],
                        depth_bucket: depth_bucket(depth),
                        face_id,
                        sub_id: 0,
                        color,
                    });
                    face_id += 1;
                }
            }
        }

        // ---- 趟 2：网格线（sub_id = 1；填充模式下降 alpha，避免糊成一片）----
        if self.shade != ShadeMode::Filled {
            let a_wire: f32 = if self.shade == ShadeMode::FilledWire {
                clamp01(self.wire_alpha)
            } else {
                clamp01(self.grid.color[3])
            };
            let wire: [f32; 4] =
                [self.grid.color[0], self.grid.color[1], self.grid.color[2], a_wire];
            for row in &grid {
                for w in row.windows(2) {
                    faces.push(Face {
                        points: vec![(w[0].proj.0, w[0].proj.1), (w[1].proj.0, w[1].proj.1)],
                        depth_bucket: depth_bucket((w[0].proj.2 + w[1].proj.2) * 0.5),
                        face_id,
                        sub_id: 1,
                        color: wire,
                    });
                    face_id += 1;
                }
            }
            for j in 0..nv {
                for i in 0..nu.saturating_sub(1) {
                    let a = grid[i][j];
                    let b = grid[i + 1][j];
                    faces.push(Face {
                        points: vec![(a.proj.0, a.proj.1), (b.proj.0, b.proj.1)],
                        depth_bucket: depth_bucket((a.proj.2 + b.proj.2) * 0.5),
                        face_id,
                        sub_id: 1,
                        color: wire,
                    });
                    face_id += 1;
                }
            }
        }

        // ---- 趟 3：半透明微元（sub_id = 0）----
        let s_val: f64 = ctx.scalar(crate::param::PARAM_S).unwrap_or(0.0);
        for m in &self.micro_elements {
            let u: f64 = (m.u + s_val * 0.05).rem_euclid(1.0);
            let v: f64 = m.v;
            let zz: f64 = sanitize((self.surface.f)(u, v, ctx));
            let corners = [
                self.project(GridPoint { u, v, z: zz, proj: (0.0, 0.0, 0.0) }.model()),
                self.project(
                    GridPoint { u: (u + m.width).min(1.0), v, z: zz, proj: (0.0, 0.0, 0.0) }.model(),
                ),
                self.project(
                    GridPoint {
                        u: (u + m.width).min(1.0),
                        v: (v + 0.08).min(1.0),
                        z: zz,
                        proj: (0.0, 0.0, 0.0),
                    }
                    .model(),
                ),
                self.project(
                    GridPoint { u, v: (v + 0.08).min(1.0), z: zz, proj: (0.0, 0.0, 0.0) }.model(),
                ),
            ];
            faces.push(Face {
                points: corners.iter().map(|p| (p.0, p.1)).collect(),
                depth_bucket: depth_bucket(corners.iter().map(|p| p.2).sum::<f64>() / 4.0),
                face_id,
                sub_id: 0,
                color: m.color,
            });
            face_id += 1;
        }

        // ---- 全序深度排序 + 远→近合成 ----
        render_faces(fbuf, &faces, zbuf);

        // ---- 坐标轴与 u 轴刻度数字（V3.3；画在最后，永不被面盖住）----
        if self.axis_labels {
            self.draw_axes_and_ticks(fbuf, zmin, zmax);
        }
    }

    /// 三条轴投影线 + u 轴刻度数字（`-1 / 0 / 1`，与格点同源投影）。
    fn draw_axes_and_ticks(&self, fbuf: &mut Fbuf16F, zmin: f64, zmax: f64) {
        let axis: [f32; 4] = [0.55, 0.72, 0.95, 0.55];
        let mut memo = GlyphMemo::regular();
        let spec = TextSpec::new(self.label_px, [0.78, 0.86, 0.98, 0.85]).with_align(HAlign::Center);
        let z0: f64 = if zmin > 0.0 { zmin } else { 0.0 };
        let at = |u: f64, v: f64, z: f64| {
            self.project(GridPoint { u, v, z, proj: (0.0, 0.0, 0.0) }.model())
        };
        let o = at(0.0, 0.0, z0);
        let pu = at(1.0, 0.0, z0);
        let pv = at(0.0, 1.0, z0);
        let pz = at(0.0, 0.0, zmax);
        draw_line(fbuf, Point::new(o.0, o.1), Point::new(pu.0, pu.1), 1.0, axis);
        draw_line(fbuf, Point::new(o.0, o.1), Point::new(pv.0, pv.1), 1.0, axis);
        draw_line(fbuf, Point::new(o.0, o.1), Point::new(pz.0, pz.1), 1.0, axis);
        // u 轴刻度：数学域 -1 / 0 / 1（u = 0 / 0.5 / 1）。
        for (k, label) in [(0.0_f64, "-1"), (0.5, "0"), (1.0, "1")] {
            let p = at(k, 0.0, z0);
            let _ = draw_text_counted(
                fbuf,
                &mut memo,
                label,
                p.0,
                p.1 + self.label_px + 2.0,
                &spec,
            );
        }
    }
}

/// 非法高度（NaN / ±Inf）→ 0.0（确定性兜底，避免污染投影与色图）。
fn sanitize(z: f64) -> f64 {
    if z.is_finite() {
        z
    } else {
        0.0
    }
}

impl MathComponent for Surface3D {
    fn render(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, z: &mut ZBuffer) {
        self.render_surface(fbuf, ctx, z);
    }
}

/// 默认曲面函数示例（正弦波纹 × 幅度随 s 变；纯函数，从 ctx 读 s）。
pub fn demo_surface(u: f64, v: f64, ctx: &EvalContext) -> f64 {
    let s: f64 = ctx.scalar(crate::param::PARAM_S).unwrap_or(1.0);
    let wave: f64 = crate::complex::det_sin_f64(u * 6.283185307179586)
        * crate::complex::det_cos_f64(v * 3.141592653589793);
    wave * (0.3 + 0.1 * s)
}

/// 默认视图（P0 透视）。
///
/// V3.3 调整（G4 留名）：`fov` 1.2 → 0.56、`eye` 拉近到 (0,−3.2,2.6)。
/// 原参数下曲面只占据视口中央 **7%** 的面积（投影半幅仅 0.34 NDC），
/// 无论怎么填面都到不了 C8 的 40%——那是**取景**问题不是填充问题。
/// 现在曲面铺满视口 ~85% 宽，一眼能看出是"一张曲面"。
pub fn default_view(viewport: Viewport) -> View3D {
    View3D {
        eye: (0.0, -3.2, 2.6),
        target: (0.0, 0.0, 0.0),
        fov: 0.56,
        viewport,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{COLOR_FILL, COLOR_GOLD};

    fn ctx_with_s(s: f64) -> EvalContext {
        let mut c = EvalContext::new(0.0, 0);
        c.values.insert(crate::param::PARAM_S, crate::eval::ParamValue::Scalar(s));
        c
    }

    fn surface() -> Surface3D {
        let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, -1.0, 1.0, -1.0, 1.0);
        Surface3D::new(
            default_view(vp),
            GridSpec { nu: 8, nv: 6, color: COLOR_GOLD },
            SurfaceFn { samples_u: 8, samples_v: 6, f: demo_surface },
        )
    }

    /// 视口矩形内「有墨」像素占比（alpha > 0.5 视为有墨）。
    fn coverage(fb: &Fbuf16F, w: u32, h: u32) -> f32 {
        let mut lit: usize = 0;
        for y in 0..h.min(fb.height) {
            for x in 0..w.min(fb.width) {
                if fb.get(x, y)[3] > 0.5 {
                    lit += 1;
                }
            }
        }
        lit as f32 / (w.max(1) * h.max(1)) as f32
    }

    #[test]
    fn surface_render_is_deterministic() {
        let s = surface();
        let ctx = ctx_with_s(1.0);
        let mut a = Fbuf16F::new(240, 180);
        let mut b = Fbuf16F::new(240, 180);
        let mut za = ZBuffer::new();
        let mut zb = ZBuffer::new();
        s.render_surface(&mut a, &ctx, &mut za);
        s.render_surface(&mut b, &ctx, &mut zb);
        assert_eq!(a.pixels, b.pixels, "同输入两次渲染逐字节一致");
        assert_eq!(za.order(), zb.order(), "深度排序全序一致");
    }

    #[test]
    fn micro_element_moves_with_param() {
        let m = MicroElement { u: 0.2, v: 0.5, color: COLOR_FILL, width: 0.08 };
        let s = surface().with_micro(m);
        let mut a = Fbuf16F::new(240, 180);
        let mut b = Fbuf16F::new(240, 180);
        let mut z = ZBuffer::new();
        s.render_surface(&mut a, &ctx_with_s(1.0), &mut z);
        s.render_surface(&mut b, &ctx_with_s(5.0), &mut z);
        assert_ne!(a.pixels, b.pixels, "改参数 s 微元位移须改像素（联动语义）");
    }

    #[test]
    fn downgrade_keeps_coupling_semantics() {
        // 2.5D 降级只改投影，微元仍从 ctx 读 s 并带动像素变化。
        let m = MicroElement { u: 0.2, v: 0.5, color: COLOR_FILL, width: 0.08 };
        let s = surface().with_micro(m).with_mode(RenderDim::Orthographic25D);
        let mut a = Fbuf16F::new(240, 180);
        let mut b = Fbuf16F::new(240, 180);
        let mut z = ZBuffer::new();
        s.render_surface(&mut a, &ctx_with_s(1.0), &mut z);
        s.render_surface(&mut b, &ctx_with_s(5.0), &mut z);
        assert_ne!(a.pixels, b.pixels, "降级后联动语义不降");
    }

    /// C8：填充模式下曲面视口内的墨迹占比 ≥ 40%（V3.2 线框实测 2.15%）。
    #[test]
    fn filled_mode_covers_at_least_40_percent() {
        let vp = Viewport::new(0.0, 0.0, 480.0, 320.0, -1.0, 1.0, -1.0, 1.0);
        let s = Surface3D::new(
            default_view(vp),
            GridSpec { nu: 26, nv: 20, color: COLOR_GOLD },
            SurfaceFn { samples_u: 26, samples_v: 20, f: demo_surface },
        )
        .with_shade(ShadeMode::Filled);
        let mut fb = Fbuf16F::new(480, 320);
        let mut z = ZBuffer::new();
        s.render_surface(&mut fb, &ctx_with_s(1.0), &mut z);
        let cov = coverage(&fb, 480, 320);
        assert!(cov >= 0.40, "曲面填充占比 {cov:.3} < 0.40（须面填充，不是网格）");
    }

    /// 反向自证：线框模式必须显著低于填充模式（证明 fill 趟真的在起作用）。
    #[test]
    fn wireframe_mode_is_much_sparser_than_filled() {
        let vp = Viewport::new(0.0, 0.0, 480.0, 320.0, -1.0, 1.0, -1.0, 1.0);
        let mk = |shade| {
            Surface3D::new(
                default_view(vp),
                GridSpec { nu: 26, nv: 20, color: COLOR_GOLD },
                SurfaceFn { samples_u: 26, samples_v: 20, f: demo_surface },
            )
            .with_shade(shade)
        };
        let mut a = Fbuf16F::new(480, 320);
        let mut b = Fbuf16F::new(480, 320);
        let mut z = ZBuffer::new();
        mk(ShadeMode::Filled).render_surface(&mut a, &ctx_with_s(1.0), &mut z);
        mk(ShadeMode::Wireframe).render_surface(&mut b, &ctx_with_s(1.0), &mut z);
        let cov_fill = coverage(&a, 480, 320);
        let cov_wire = coverage(&b, 480, 320);
        assert!(
            cov_wire < 0.20,
            "线框占比 {cov_wire:.3} 必须远低于填充（否则说明测试没量到填充）"
        );
        assert!(cov_fill > cov_wire + 0.20, "填充须显著多于线框：{cov_fill:.3} vs {cov_wire:.3}");
    }

    /// 光照真的参与着色：换光向必须改像素，且环境光抬高后画面更亮。
    #[test]
    fn lighting_changes_pixels_and_brightness() {
        let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, -1.0, 1.0, -1.0, 1.0);
        let base = Surface3D::new(
            default_view(vp),
            GridSpec { nu: 14, nv: 10, color: COLOR_GOLD },
            SurfaceFn { samples_u: 14, samples_v: 10, f: demo_surface },
        )
        .with_shade(ShadeMode::Filled);
        let flipped = base.clone().with_light(LightSpec {
            dir: (-0.45, 0.55, -0.70),
            ambient: 0.34,
            diffuse: 0.72,
        });
        let mut a = Fbuf16F::new(240, 180);
        let mut b = Fbuf16F::new(240, 180);
        let mut z = ZBuffer::new();
        base.render_surface(&mut a, &ctx_with_s(1.0), &mut z);
        flipped.render_surface(&mut b, &ctx_with_s(1.0), &mut z);
        assert_ne!(a.pixels, b.pixels, "换光向须改像素（明暗真的参与了着色）");
        let dark = base.clone().with_light(LightSpec {
            dir: (0.45, -0.55, 0.70),
            ambient: 0.10,
            diffuse: 0.30,
        });
        let bright = base.clone().with_light(LightSpec {
            dir: (0.45, -0.55, 0.70),
            ambient: 0.80,
            diffuse: 0.90,
        });
        let mean = |fb: &Fbuf16F| {
            let mut sum = 0.0f64;
            let mut n = 0usize;
            for y in 0..fb.height {
                for x in 0..fb.width {
                    let p = fb.get(x, y);
                    if p[3] > 0.5 {
                        sum += (p[0] + p[1] + p[2]) as f64 / 3.0;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                0.0
            } else {
                sum / n as f64
            }
        };
        let mut c = Fbuf16F::new(240, 180);
        let mut d = Fbuf16F::new(240, 180);
        dark.render_surface(&mut c, &ctx_with_s(1.0), &mut z);
        bright.render_surface(&mut d, &ctx_with_s(1.0), &mut z);
        assert!(mean(&d) > mean(&c), "环境光更高须更亮：{} vs {}", mean(&d), mean(&c));
    }

    /// 色图三档必须给出互不相同的画面（Height / Phase / Mono 不是同一个东西）。
    #[test]
    fn color_maps_differ() {
        let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, -1.0, 1.0, -1.0, 1.0);
        let mk = |m| {
            Surface3D::new(
                default_view(vp),
                GridSpec { nu: 14, nv: 10, color: COLOR_GOLD },
                SurfaceFn { samples_u: 14, samples_v: 10, f: demo_surface },
            )
            .with_shade(ShadeMode::Filled)
            .with_color_map(m)
        };
        let mut v: Vec<Vec<u16>> = Vec::new();
        for m in [ColorMap::Height, ColorMap::Phase, ColorMap::Mono] {
            let mut fb = Fbuf16F::new(240, 180);
            let mut z = ZBuffer::new();
            mk(m).render_surface(&mut fb, &ctx_with_s(1.0), &mut z);
            v.push(fb.pixels);
        }
        assert_ne!(v[0], v[1], "Height 与 Phase 必须不同");
        assert_ne!(v[1], v[2], "Phase 与 Mono 必须不同");
    }

    /// 坐标轴刻度数字真的落墨（关掉后像素显著减少）。
    #[test]
    fn axis_ticks_are_drawn() {
        let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, -1.0, 1.0, -1.0, 1.0);
        let s = surface().with_shade(ShadeMode::Filled);
        let mut off = s.clone();
        off.axis_labels = false;
        let mut a = Fbuf16F::new(240, 180);
        let mut b = Fbuf16F::new(240, 180);
        let mut z = ZBuffer::new();
        s.render_surface(&mut a, &ctx_with_s(1.0), &mut z);
        off.render_surface(&mut b, &ctx_with_s(1.0), &mut z);
        let diff = a.pixels.iter().zip(b.pixels.iter()).filter(|(x, y)| x != y).count();
        assert!(diff > 100, "轴/刻度须贡献像素（实测 {diff} 通道差）");
    }
}
