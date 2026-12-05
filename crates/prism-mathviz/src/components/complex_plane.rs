//! `ComplexPlane` 组件（V3.2 · P0-c；V3.3 · T02 补单位圆 / 三角箭头 / 刻度数字 /
//! Re·Im 轴标签 / 幅角角度标注）。
//!
//! 动点 `dot` / 向量 `vector` 由 P0-d 每帧从 `&EvalContext` 注入（同源）。
//!
//! # V3.3 补的是什么（V3.2 缺陷：0 个标签）
//! V3.2 有箭头线段、幅角弧、临界线，但**没有刻度数字、没有轴标签、没有箭头三角
//! 头、没有角度标注** —— 观众看到的是一张「没有坐标的图」。V3.3 全部补齐，且
//! 每项都可独立开关（正向 / 反向自证）。

use prism_io::Fbuf16F;
use prism_math::det_scalar::det_sqrt;
use prism_raster::draw_line;
use prism_raster::geom::{Point, Transform};
use prism_raster::path::PathBuilder;
use prism_raster::composite::fill_path;
use prism_raster::scanline::FillRule;

use super::text::{draw_text_counted, text_width, GlyphMemo, HAlign, TextSpec};
use super::ticks::{nice_ticks, target_from_px, tick_label};
use super::{MathComponent, Viewport, COLOR_CYAN, COLOR_FILL, COLOR_GRID, COLOR_TEXT};
use crate::complex::{det_cos_f64, det_sin_f64};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;

/// 弧度 → 度（只做乘法，不调超越函数）。
const DEG_PER_RAD: f64 = 57.29577951308232;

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
    /// 单位圆（默认 false）。
    pub unit_circle: bool,
    /// 刻度数字（默认 true）。
    pub tick_labels: bool,
    /// 轴标签 Re/Im（默认 true）。
    pub axis_labels: bool,
    /// 幅角弧角度标注（默认 true；`arg_arc` 为 true 时才画）。
    pub arg_label: bool,
    /// 向量三角箭头（默认 true）。
    pub vector_head: bool,
    /// 刻度数字字号（默认 15px）。
    pub label_px: f32,
    /// 网格等分数（默认 8，与 V3.2 一致）。
    pub grid_divisions: usize,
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
            unit_circle: false,
            tick_labels: true,
            axis_labels: true,
            arg_label: true,
            vector_head: true,
            label_px: 15.0,
            grid_divisions: 8,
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

    /// 链式开关单位圆。
    pub fn with_unit_circle(mut self) -> Self {
        self.unit_circle = true;
        self
    }

    /// 原点的设备像素。
    fn origin_px(&self) -> (f32, f32) {
        self.viewport.to_px((0.0, 0.0))
    }

    /// 复平面内 1 数学单位的像素长度（x 方向）。
    fn unit_px_x(&self) -> f32 {
        let v = self.viewport;
        if v.x_max > v.x_min {
            v.w / (v.x_max - v.x_min) as f32
        } else {
            1.0
        }
    }

    /// 单位圆折线（数学坐标 r=1，48 段）。
    fn draw_unit_circle(&self, fbuf: &mut Fbuf16F) {
        let v = self.viewport;
        let (_ox, _oy) = self.origin_px();
        let r_px: f32 = self.unit_px_x();
        if !(r_px > 0.0) {
            return;
        }
        let col = [COLOR_FILL[0], COLOR_FILL[1], COLOR_FILL[2], 0.55];
        let mut prev: Option<(f32, f32)> = None;
        for k in 0..=48 {
            let a: f64 = 6.283185307179586 * (k as f64) / 48.0;
            let p = v.to_px((det_cos_f64(a), det_sin_f64(a)));
            if let Some(q) = prev {
                draw_line(fbuf, Point::new(q.0, q.1), Point::new(p.0, p.1), 1.0, col);
            }
            prev = Some(p);
        }
    }

    /// 向量终点三角箭头（7 px，方向沿向量；实心填充）。
    fn draw_vector_head(&self, fbuf: &mut Fbuf16F, from: (f32, f32), to: (f32, f32)) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let len: f32 = det_sqrt((dx * dx + dy * dy) as f64) as f32;
        if !(len > 1.0) {
            return;
        }
        let (ux, uy) = (dx / len, dy / len);
        let (px, py) = (-uy, ux);
        let head: f32 = 9.0;
        let half: f32 = 4.0;
        let base = (to.0 - ux * head, to.1 - uy * head);
        let mut pb = PathBuilder::new();
        pb.move_to(Point::new(to.0, to.1));
        pb.line_to(Point::new(base.0 + px * half, base.1 + py * half));
        pb.line_to(Point::new(base.0 - px * half, base.1 - py * half));
        pb.close();
        fill_path(fbuf, &pb, &Transform::IDENTITY, COLOR_CYAN, FillRule::Winding);
    }

    /// 渲染复平面（旧入口；内部用内嵌 Regular 单例 + 局部备忘）。
    pub fn render_plane(&self, fbuf: &mut Fbuf16F) {
        let mut memo = GlyphMemo::regular();
        let _ = self.render_plane_with_font(fbuf, &mut memo);
    }

    /// 渲染复平面（带字体备忘；返回**实际画出的标签数**）。
    ///
    /// 标签数 = x 刻度 + y 刻度 + Re/Im 轴标签（0–2）+ 幅角角度标注（0–1）。
    pub fn render_plane_with_font(&self, fbuf: &mut Fbuf16F, memo: &mut GlyphMemo) -> usize {
        let v = self.viewport;
        let axis = [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.7];
        // V3.3 C7 可读性：网格是信息量的主体，不能淡到抽帧阈值以下。
        // COLOR_GRID 自身 alpha=0.10，这里取 0.80 ⇒ 合成 alpha≈0.080；
        // 平移机位把零点移出视口后，网格仍是稳定的信息量底座。
        let grid = [COLOR_GRID[0], COLOR_GRID[1], COLOR_GRID[2], 0.80];
        let (ox, oy) = self.origin_px();
        let div: usize = self.grid_divisions.max(1);
        // 网格（等距 `grid_divisions` 等分）。
        for i in 0..=div {
            let x = v.x_min + (v.x_max - v.x_min) * i as f64 / div as f64;
            let (px, py0) = v.to_px((x, v.y_min));
            let (_, py1) = v.to_px((x, v.y_max));
            draw_line(fbuf, Point::new(px, py0), Point::new(px, py1), 1.0, grid);
        }
        for i in 0..=div {
            let y = v.y_min + (v.y_max - v.y_min) * i as f64 / div as f64;
            let (px0, py) = v.to_px((v.x_min, y));
            let (px1, _) = v.to_px((v.x_max, y));
            draw_line(fbuf, Point::new(px0, py), Point::new(px1, py), 1.0, grid);
        }
        // 单位圆（V3.3）。
        if self.unit_circle {
            self.draw_unit_circle(fbuf);
        }
        // Re / Im 轴。
        let (lx0, ly0) = v.to_px((v.x_min, 0.0));
        let (lx1, _) = v.to_px((v.x_max, 0.0));
        let (_, ly1) = v.to_px((0.0, v.y_max));
        draw_line(fbuf, Point::new(lx0, ly0), Point::new(lx1, ly0), 2.0, axis);
        draw_line(fbuf, Point::new(ox, oy), Point::new(ox, ly1), 2.0, axis);

        // ---- 刻度数字（V3.3）----
        let mut labels: usize = 0;
        let (vx0, vy0) = (v.x0, v.y0);
        let (vx1, vy1) = (vx0 + v.w, vy0 + v.h);
        if self.tick_labels && self.label_px > 0.0 {
            let spec = TextSpec::new(self.label_px, [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.72]);
            // x 轴刻度（Re 轴下方；轴不在视口内则贴下缘）。
            let target_x = target_from_px(v.w);
            let (f_x, s_x, n_x) = nice_ticks(v.x_min, v.x_max, target_x);
            let axis_y: f32 = if ly0 >= vy0 && ly0 <= vy1 { ly0 } else { vy1 - 2.0 };
            for i in 0..n_x {
                let val = f_x + s_x * i as f64;
                if val.abs() < s_x * 0.25 {
                    continue; // 原点由轴标签交代，避免与 y 轴 0 重叠
                }
                let (px, _) = v.to_px((val, 0.0));
                if px < vx0 - 2.0 || px > vx1 + 2.0 {
                    continue;
                }
                let text = tick_label(val, s_x);
                let n = draw_text_counted(
                    fbuf,
                    memo,
                    &text,
                    px,
                    (axis_y + 6.0 + self.label_px).min(vy1 - 2.0),
                    &spec.with_align(HAlign::Center),
                );
                if n > 0 {
                    labels += 1;
                }
            }
            // y 轴刻度（Im 轴左侧；轴不在视口内则贴左缘）。
            let target_y = target_from_px(v.h);
            let (f_y, s_y, n_y) = nice_ticks(v.y_min, v.y_max, target_y);
            let axis_x: f32 = if ox >= vx0 && ox <= vx1 { ox } else { vx0 + 2.0 };
            for i in 0..n_y {
                let val = f_y + s_y * i as f64;
                if val.abs() < s_y * 0.25 {
                    continue;
                }
                let (_, py) = v.to_px((0.0, val));
                if py < vy0 + 2.0 || py > vy1 - 2.0 {
                    continue;
                }
                let text = tick_label(val, s_y);
                let tw: f32 = text_width(memo.font(), &text, self.label_px);
                let (tx, al) = if axis_x - 5.0 - tw >= vx0 {
                    (axis_x - 5.0, HAlign::Right)
                } else {
                    (axis_x + 5.0, HAlign::Left)
                };
                let n = draw_text_counted(
                    fbuf,
                    memo,
                    &text,
                    tx,
                    py + self.label_px * 0.35,
                    &spec.with_align(al),
                );
                if n > 0 {
                    labels += 1;
                }
            }
        }
        // ---- Re / Im 轴标签（V3.3）----
        if self.axis_labels && self.label_px > 0.0 {
            let spec = TextSpec::new(self.label_px * 1.1, COLOR_TEXT);
            let y_axis_px: f32 = if ly0 >= vy0 && ly0 <= vy1 { ly0 } else { vy1 - 2.0 };
            let n1 = draw_text_counted(
                fbuf,
                memo,
                "Re(s)",
                vx1 - 4.0,
                (y_axis_px - 7.0).max(vy0 + self.label_px),
                &spec.with_align(HAlign::Right),
            );
            if n1 > 0 {
                labels += 1;
            }
            let (ax_px, _) = v.to_px((0.0, v.y_max));
            let ax_px: f32 = if ax_px >= vx0 && ax_px <= vx1 { ax_px } else { vx0 + 2.0 };
            let n2 = draw_text_counted(
                fbuf,
                memo,
                "Im(s)",
                ax_px + 5.0,
                vy0 + self.label_px,
                &spec.with_align(HAlign::Left),
            );
            if n2 > 0 {
                labels += 1;
            }
        }

        // 临界线（青色虚线：先铺一条低透明度带强调 Re=1/2，再分段画虚线）。
        if let Some(re) = self.critical_line_re {
            let (cx, py_min) = v.to_px((re, v.y_min));
            let (_, py_max) = v.to_px((re, v.y_max));
            let (ylo, yhi) = (py_min.min(py_max), py_min.max(py_max));
            let band = [COLOR_CYAN[0], COLOR_CYAN[1], COLOR_CYAN[2], 0.16];
            draw_line(fbuf, Point::new(cx, ylo), Point::new(cx, yhi), 12.0, band);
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
        // 向量（原点 → dot）+ 三角箭头。
        if let Some((dx, dy)) = self.vector.or(self.dot) {
            if v.clip((dx, dy)) {
                let (px, py) = v.to_px((dx, dy));
                draw_line(fbuf, Point::new(ox, oy), Point::new(px, py), 2.0, COLOR_CYAN);
                if self.vector_head {
                    self.draw_vector_head(fbuf, (ox, oy), (px, py));
                }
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
                // 角度标注（V3.3）：弧中点外侧。
                if self.arg_label && self.label_px > 0.0 {
                    let mid: f64 = ang * 0.5;
                    let rx: f32 = ox + det_cos_f64(mid) as f32 * (radius + 34.0);
                    let ry: f32 = oy - det_sin_f64(mid) as f32 * (radius + 34.0);
                    let deg: f64 = ang * DEG_PER_RAD;
                    let text = format!("arg s = {:.1}°", deg);
                    let spec = TextSpec::new(self.label_px, COLOR_TEXT).with_align(HAlign::Left);
                    let n = draw_text_counted(fbuf, memo, &text, rx, ry, &spec);
                    if n > 0 {
                        labels += 1;
                    }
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
        labels
    }

    /// 渲染（从 context 读同名 dot；若 context 有 Complex 值则覆盖静态 dot）。
    pub fn render_with_context(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, dot_id: u32) {
        let mut memo = GlyphMemo::regular();
        let _ = self.render_with_context_with_font(fbuf, ctx, dot_id, &mut memo);
    }

    /// 渲染（带字体备忘版；返回标签数）。
    pub fn render_with_context_with_font(
        &self,
        fbuf: &mut Fbuf16F,
        ctx: &EvalContext,
        dot_id: u32,
        memo: &mut GlyphMemo,
    ) -> usize {
        let mut view = self.clone();
        if let Some(z) = ctx.complex(dot_id) {
            view.dot = Some((z.re, z.im));
            view.vector = Some((z.re, z.im));
        }
        view.render_plane_with_font(fbuf, memo)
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

    /// V3.3：标签数必须 ≥ 8（Re/Im 2 + 刻度 ≥ 6）。
    #[test]
    fn labels_reach_eight() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 320.0, -2.0, 2.0, -1.0, 17.0);
        let plane = ComplexPlane::new(vp).with_dot((0.5, 14.1));
        let mut memo = GlyphMemo::regular();
        let mut fb = Fbuf16F::new(430, 320);
        let n = plane.render_plane_with_font(&mut fb, &mut memo);
        assert!(n >= 8, "复平面标签数须 ≥ 8（实测 {n}）");
        let lit = fb.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit > 400, "标签须落像素（实测 {lit}）");
    }

    /// 关标签 ⇒ 标签数掉到 0。
    #[test]
    fn labels_can_be_disabled() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 320.0, -2.0, 2.0, -1.0, 17.0);
        let mut plane = ComplexPlane::new(vp).with_dot((0.5, 14.1));
        plane.tick_labels = false;
        plane.axis_labels = false;
        plane.arg_label = false;
        plane.arg_arc = true;
        let mut memo = GlyphMemo::regular();
        let mut fb = Fbuf16F::new(430, 320);
        assert_eq!(plane.render_plane_with_font(&mut fb, &mut memo), 0, "关标签后不得报出标签");
    }

    /// 单位圆 / 三角箭头 / 幅角标注 各自开关都能改变像素。
    #[test]
    fn optional_elements_change_pixels_independently() {
        let vp = Viewport::new(0.0, 0.0, 300.0, 300.0, -2.0, 2.0, -2.0, 2.0);
        let base = ComplexPlane::new(vp).with_dot((1.2, 0.8)).with_critical_line(0.5);
        let with_circle = base.clone().with_unit_circle();
        let mut no_head = base.clone();
        no_head.vector_head = false;
        let mut no_arc_label = base.clone();
        no_arc_label.arg_arc = true;
        no_arc_label.arg_label = false;
        let mut with_arc_label = base.clone();
        with_arc_label.arg_arc = true;
        let mut memo = GlyphMemo::regular();
        let mut f0 = Fbuf16F::new(300, 300);
        let mut f1 = Fbuf16F::new(300, 300);
        let mut f2 = Fbuf16F::new(300, 300);
        let mut f3 = Fbuf16F::new(300, 300);
        let mut f4 = Fbuf16F::new(300, 300);
        base.render_plane_with_font(&mut f0, &mut memo);
        with_circle.render_plane_with_font(&mut f1, &mut memo);
        no_head.render_plane_with_font(&mut f2, &mut memo);
        no_arc_label.render_plane_with_font(&mut f3, &mut memo);
        with_arc_label.render_plane_with_font(&mut f4, &mut memo);
        assert_ne!(f0.pixels, f1.pixels, "单位圆须改像素");
        assert_ne!(f0.pixels, f2.pixels, "三角箭头须改像素");
        assert_ne!(f3.pixels, f4.pixels, "幅角角度标注须改像素");
    }

    /// 网格等分数可参数化（默认 8 与 V3.2 一致）。
    #[test]
    fn grid_divisions_are_parameterized() {
        let vp = Viewport::new(0.0, 0.0, 200.0, 200.0, -2.0, 2.0, -2.0, 2.0);
        let a = ComplexPlane::new(vp);
        let mut b = ComplexPlane::new(vp);
        b.grid_divisions = 4;
        assert_eq!(a.grid_divisions, 8, "默认 8 与 V3.2 一致");
        let mut memo = GlyphMemo::regular();
        let mut fa = Fbuf16F::new(200, 200);
        let mut fb = Fbuf16F::new(200, 200);
        a.render_plane_with_font(&mut fa, &mut memo);
        b.render_plane_with_font(&mut fb, &mut memo);
        assert_ne!(fa.pixels, fb.pixels, "网格等分须改像素");
    }
}
