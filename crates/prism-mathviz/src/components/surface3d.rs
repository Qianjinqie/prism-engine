//! `Surface3D` 组件（V3.2 · P0-c）：数学空间示意图（透视网格 + 函数线框 +
//! 半透明积分微元 + 深度排序），**非物理光追**（Q2 拍板）。
//!
//! # 2.5D 降级（Q2 附加约束）
//! [`RenderDim::Orthographic25D`] 只改投影矩阵（正交替透视）+ 手绘透视网格，
//! **联动语义不降**：微元仍从 `&EvalContext` 读 s、仍带动公式与数字。
//! 降级已记入 CHANGELOG（G4：留名 + 变更记录，不改判据）。

use prism_io::Fbuf16F;

use super::{Viewport, MathComponent};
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
}

impl Surface3D {
    /// 构造曲面组件。
    pub fn new(view: View3D, grid: GridSpec, surface: SurfaceFn) -> Self {
        Self { view, grid, surface, micro_elements: Vec::new(), mode: RenderDim::Perspective3D }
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

    /// 投影函数（按 mode 分派）。
    fn project(&self, p: (f64, f64, f64)) -> (f32, f32, f64) {
        match self.mode {
            RenderDim::Perspective3D => project_perspective(p, &self.view),
            RenderDim::Orthographic25D => project_ortho(p, &self.view),
        }
    }

    /// 采样曲面格点（u,v 均在 [0,1]），返回 (u, v, z, 投影)。
    fn sample_grid(&self, ctx: &EvalContext) -> Vec<Vec<(f64, f64, f64, (f32, f32, f64))>> {
        let nu: usize = self.grid.nu.max(2);
        let nv: usize = self.grid.nv.max(2);
        let mut grid: Vec<Vec<(f64, f64, f64, (f32, f32, f64))>> = Vec::with_capacity(nu);
        for i in 0..nu {
            let u: f64 = i as f64 / (nu - 1) as f64;
            let mut row: Vec<(f64, f64, f64, (f32, f32, f64))> = Vec::with_capacity(nv);
            for j in 0..nv {
                let v: f64 = j as f64 / (nv - 1) as f64;
                let z: f64 = (self.surface.f)(u, v, ctx);
                let p: (f64, f64, f64) = (u * 2.0 - 1.0, v * 2.0 - 1.0, z);
                let proj = self.project(p);
                row.push((u, v, z, proj));
            }
            grid.push(row);
        }
        grid
    }

    /// 渲染曲面（线框 + 微元 + 深度排序）。
    pub fn render_surface(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, zbuf: &mut ZBuffer) {
        let grid = self.sample_grid(ctx);
        let nu = grid.len();
        let nv = grid.first().map_or(0, |r| r.len());
        let mut faces: Vec<Face> = Vec::new();

        // 1) 函数线框网格（sub_id=1，金色，深度按格点 z）。
        let mut face_id: u32 = 0;
        for row in &grid {
            for w in row.windows(2) {
                faces.push(Face {
                    points: vec![(w[0].3.0, w[0].3.1), (w[1].3.0, w[1].3.1)],
                    depth_bucket: depth_bucket((w[0].3.2 + w[1].3.2) * 0.5),
                    face_id,
                    sub_id: 1,
                    color: self.grid.color,
                });
                face_id += 1;
            }
        }
        for j in 0..nv {
            for i in 0..nu.saturating_sub(1) {
                let a = grid[i][j];
                let b = grid[i + 1][j];
                faces.push(Face {
                    points: vec![(a.3.0, a.3.1), (b.3.0, b.3.1)],
                    depth_bucket: depth_bucket((a.3.2 + b.3.2) * 0.5),
                    face_id,
                    sub_id: 1,
                    color: self.grid.color,
                });
                face_id += 1;
            }
        }

        // 2) 半透明积分微元（sub_id=0，沿 x 移动从 ctx 读 s）。
        let s_val: f64 = ctx.scalar(crate::param::PARAM_S).unwrap_or(0.0);
        for m in &self.micro_elements {
            let u: f64 = (m.u + s_val * 0.05).rem_euclid(1.0);
            let v: f64 = m.v;
            let zz: f64 = (self.surface.f)(u, v, ctx);
            let corners = [
                self.project((u * 2.0 - 1.0, v * 2.0 - 1.0, zz)),
                self.project(((u + m.width) * 2.0 - 1.0, v * 2.0 - 1.0, zz)),
                self.project(((u + m.width) * 2.0 - 1.0, (v + 0.08) * 2.0 - 1.0, zz)),
                self.project((u * 2.0 - 1.0, (v + 0.08) * 2.0 - 1.0, zz)),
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

        // 3) 全序深度排序 + 半透明合成（painter 算法，远→近）。
        render_faces(fbuf, &faces, zbuf);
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
pub fn default_view(viewport: Viewport) -> View3D {
    View3D {
        eye: (0.0, -3.5, 3.0),
        target: (0.0, 0.0, 0.0),
        fov: 1.2,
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
}
