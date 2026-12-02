//! `ComplexPlane` 组件（V3.2 · P0-c）：Re/Im 轴 + 动点 + 向量 + 幅角弧 + 临界线 + 零点。
//!
//! 动点 `dot` / 向量 `vector` 由 P0-d 每帧从 `&EvalContext` 注入（同源）。

use prism_io::Fbuf16F;
use prism_math::det_scalar::det_sqrt;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::{Viewport, COLOR_CYAN, COLOR_FILL, COLOR_GRID, COLOR_TEXT, MathComponent};
use crate::complex::{det_cos_f64, det_sin_f64};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;

/// 复平面组件。
#[derive(Debug, Clone)]
pub struct ComplexPlane {
    /// 视口（Re/Im 数学坐标域）。
    pub viewport: Viewport,
    /// 动点 s（(Re, Im)；None = 不画）。
    pub dot: Option<(f64, f64)>,
    /// 从原点到 dot 的向量（None = 不画）。
    pub vector: Option<(f64, f64)>,
    /// 是否画原点到 dot 的幅角弧。
    pub arg_arc: bool,
    /// 临界线 Re(s)=c（Some(c) 画竖直虚线）。
    pub critical_line_re: Option<f64>,
    /// 零点排布（静态表，确定性）。
    pub zeros: Vec<(f64, f64)>,
}

impl ComplexPlane {
    /// 构造空复平面（仅坐标轴）。
    pub fn new(viewport: Viewport) -> Self {
        Self {
            viewport,
            dot: None,
            vector: None,
            arg_arc: false,
            critical_line_re: None,
            zeros: Vec::new(),
        }
    }

    /// 链式设置动点（P0-d 每帧注入）。
    pub fn with_dot(mut self, dot: (f64, f64)) -> Self {
        self.dot = Some(dot);
        self
    }

    /// 链式设置临界线。
    pub fn with_critical_line(mut self, re: f64) -> Self {
        self.critical_line_re = Some(re);
        self
    }

    /// 原点的设备像素。
    fn origin_px(&self) -> (f32, f32) {
        self.viewport.to_px((0.0, 0.0))
    }

    /// 渲染复平面（静态轴 + 可选动态元素）。
    pub fn render_plane(&self, fbuf: &mut Fbuf16F) {
        let v = self.viewport;
        let axis = [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.7];
        let grid = [COLOR_GRID[0], COLOR_GRID[1], COLOR_GRID[2], 0.16];
        let (ox, oy) = self.origin_px();
        // 网格（等距 8×8）。
        for i in 0..=8 {
            let x = v.x_min + (v.x_max - v.x_min) * i as f64 / 8.0;
            let (px, py0) = v.to_px((x, v.y_min));
            let (_, py1) = v.to_px((x, v.y_max));
            draw_line(fbuf, Point::new(px, py0), Point::new(px, py1), 1.0, grid);
        }
        for i in 0..=8 {
            let y = v.y_min + (v.y_max - v.y_min) * i as f64 / 8.0;
            let (px0, py) = v.to_px((v.x_min, y));
            let (px1, _) = v.to_px((v.x_max, y));
            draw_line(fbuf, Point::new(px0, py), Point::new(px1, py), 1.0, grid);
        }
        // Re / Im 轴。
        let (lx0, ly0) = v.to_px((v.x_min, 0.0));
        let (lx1, _) = v.to_px((v.x_max, 0.0));
        let (_, ly1) = v.to_px((0.0, v.y_max));
        draw_line(fbuf, Point::new(lx0, ly0), Point::new(lx1, ly0), 2.0, axis);
        draw_line(fbuf, Point::new(ox, oy), Point::new(ox, ly1), 2.0, axis);
        // 临界线（青色虚线：分段画）。
        if let Some(re) = self.critical_line_re {
            let (cx, py_min) = v.to_px((re, v.y_min));
            let (_, py_max) = v.to_px((re, v.y_max));
            let (ylo, yhi) = (py_min.min(py_max), py_min.max(py_max));
            let mut y: f32 = ylo;
            while y < yhi {
                let y2: f32 = (y + 8.0).min(yhi);
                draw_line(fbuf, Point::new(cx, y), Point::new(cx, y2), 1.5, COLOR_CYAN);
                y += 12.0;
            }
        }
        // 零点（青色小十字）。
        for &(zr, zi) in &self.zeros {
            if !v.clip((zr, zi)) {
                continue;
            }
            let (zx, zy) = v.to_px((zr, zi));
            draw_line(fbuf, Point::new(zx - 3.0, zy), Point::new(zx + 3.0, zy), 1.0, COLOR_CYAN);
            draw_line(fbuf, Point::new(zx, zy - 3.0), Point::new(zx, zy + 3.0), 1.0, COLOR_CYAN);
        }
        // 向量（原点 → dot）。
        if let Some((dx, dy)) = self.vector.or(self.dot) {
            if v.clip((dx, dy)) {
                let (px, py) = v.to_px((dx, dy));
                draw_line(fbuf, Point::new(ox, oy), Point::new(px, py), 2.0, COLOR_CYAN);
            }
        }
        // 幅角弧（原点到 dot 的角度，半径 28px，24 段折线）。
        if self.arg_arc {
            if let Some((dx, dy)) = self.dot {
                let ang: f64 = prism_math::colorspace_registry::det_atan2(dy, dx);
                let radius: f32 = 28.0;
                let mut prev: Option<(f32, f32)> = None;
                for k in 0..=24 {
                    let a: f64 = ang * k as f64 / 24.0;
                    let qx: f32 = ox + det_cos_f64(a) as f32 * radius;
                    let qy: f32 = oy - det_sin_f64(a) as f32 * radius;
                    if let Some(p) = prev {
                        draw_line(fbuf, Point::new(p.0, p.1), Point::new(qx, qy), 1.0, COLOR_FILL);
                    }
                    prev = Some((qx, qy));
                }
            }
        }
        // 动点（金色十字 + 中心点；对标视频的白色发光点语义）。
        if let Some((dx, dy)) = self.dot {
            if v.clip((dx, dy)) {
                let (px, py) = v.to_px((dx, dy));
                for py2 in (py as u32).saturating_sub(3)..((py + 4.0) as u32).min(fbuf.height) {
                    for px2 in (px as u32).saturating_sub(3)..((px + 4.0) as u32).min(fbuf.width) {
                        let ddx: f64 = px2 as f64 - px as f64;
                        let ddy: f64 = py2 as f64 - py as f64;
                        let dist: f64 = det_sqrt(ddx * ddx + ddy * ddy);
                        if dist <= 3.0 {
                            let dst = fbuf.get(px2, py2);
                            fbuf.set(px2, py2, crate::render3d::blend(super::COLOR_GOLD, dst));
                        }
                    }
                }
            }
        }
    }

    /// 渲染（从 context 读同名 dot；若 context 有 Complex 值则覆盖静态 dot）。
    pub fn render_with_context(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, dot_id: u32) {
        let mut view = self.clone();
        if let Some(z) = ctx.complex(dot_id) {
            view.dot = Some((z.re, z.im));
            view.vector = Some((z.re, z.im));
        }
        view.render_plane(fbuf);
    }
}

impl MathComponent for ComplexPlane {
    fn render(&self, fbuf: &mut Fbuf16F, _ctx: &EvalContext, _z: &mut ZBuffer) {
        self.render_plane(fbuf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_injection_changes_pixels() {
        let vp = Viewport::new(0.0, 0.0, 200.0, 200.0, -2.0, 2.0, -2.0, 2.0);
        let a = ComplexPlane::new(vp);
        let b = ComplexPlane::new(vp).with_dot((0.5, 0.5));
        let mut fa = Fbuf16F::new(200, 200);
        let mut fb = Fbuf16F::new(200, 200);
        a.render_plane(&mut fa);
        b.render_plane(&mut fb);
        assert_ne!(fa.pixels, fb.pixels, "动点注入须改像素");
    }

    #[test]
    fn critical_line_changes_pixels() {
        let vp = Viewport::new(0.0, 0.0, 200.0, 200.0, -2.0, 2.0, -2.0, 2.0);
        let a = ComplexPlane::new(vp);
        let b = ComplexPlane::new(vp).with_critical_line(0.37);
        let mut fa = Fbuf16F::new(200, 200);
        let mut fb = Fbuf16F::new(200, 200);
        a.render_plane(&mut fa);
        b.render_plane(&mut fb);
        assert_ne!(fa.pixels, fb.pixels, "临界线须改像素");
    }
}
