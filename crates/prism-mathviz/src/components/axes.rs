//! `Axes` 组件（V3.2 · P0-c；V3.3 · T02 补刻度数字 / 次刻度 / 轴标签 / 单位）。
//!
//! 最轻的 2D 矢量组件；线走 `prism-raster::draw_line`，字走
//! [`super::text::draw_text`]（组件层「笔」），两者都是确定性光栅。
//!
//! # V3.3 补的是什么（V3.2 缺陷：可读性 = 0）
//! V3.2 的 `render_axes` 只画线：`tick_x` / `tick_y` **算得出**刻度值，却
//! **没有绘制通道**（组件层没有笔），所以画面里一个数字都没有 —— 主理人看到的
//! 「坐标系不可读」即此。V3.3 补：主刻度数字（nice-number 步长）、次刻度、
//! x/y 轴标签（含单位）、可选减薄（像素间距不足时隔一个标）。
//!
//! # 绘制顺序（确定性）
//! 网格 → 轴 → 主/次刻度线 → 刻度数字 → 轴标签 → 参数探针。
//! 同一顺序 ⇒ 同输入逐字节一致（无状态、无随机、无时间）。

use prism_io::Fbuf16F;
use prism_math::det_pow::det_ln;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::text::{draw_text_counted, text_width, GlyphMemo, HAlign, TextSpec};
use super::ticks::{nice_ticks, target_from_px_with, tick_label};
use super::{MathComponent, Viewport, COLOR_GOLD, COLOR_GRID, COLOR_TEXT};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;

/// 轴刻度类型。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AxisScale {
    /// 线性轴。
    Linear,
    /// 对数轴（base > 0 且 ≠ 1；取对数后线性映射）。
    Log(f64),
}

impl AxisScale {
    /// 把数学坐标变换到线性化坐标（对数轴 → ln(x)/ln(base)）。
    fn linearize(self, v: f64) -> f64 {
        match self {
            AxisScale::Linear => v,
            AxisScale::Log(base) => {
                if v > 0.0 && base > 0.0 && base != 1.0 {
                    det_ln(v) / det_ln(base)
                } else {
                    f64::NAN
                }
            }
        }
    }

    /// 逆变换（线性化 → 原坐标）。
    fn delinearize(self, u: f64) -> f64 {
        match self {
            AxisScale::Linear => u,
            AxisScale::Log(base) => prism_math::det_pow::det_exp(u * det_ln(base)),
        }
    }

    /// 是否为对数轴。
    fn is_log(self) -> bool {
        matches!(self, AxisScale::Log(_))
    }
}

/// 轴标签（文本 + 相对轴端点的偏移，px）。
#[derive(Debug, Clone, PartialEq)]
pub struct AxisLabel {
    /// 标签文本（含单位，如 `"t / s"`、`"|ζ(s)|"`）。
    pub text: String,
    /// 相对轴端点的偏移（px，正值沿轴向外）。
    pub offset_px: f32,
}

impl AxisLabel {
    /// 构造标签。
    pub fn new(text: impl Into<String>, offset_px: f32) -> Self {
        Self { text: text.into(), offset_px }
    }
}

/// 坐标轴组件。
#[derive(Debug, Clone)]
pub struct Axes {
    /// 视口。
    pub viewport: Viewport,
    /// x 轴刻度类型。
    pub x_scale: AxisScale,
    /// y 轴刻度类型。
    pub y_scale: AxisScale,
    /// x 轴刻度数。
    pub ticks_x: usize,
    /// y 轴刻度数。
    pub ticks_y: usize,
    /// 网格 alpha（0..1；<=0 不画网格）。
    pub grid_alpha: f32,
    /// 参数探针位置（数学 x；None = 不画）。
    pub marker_x: Option<f64>,
    /// 是否画刻度数字（V3.3，默认 true）。
    pub tick_labels: bool,
    /// 是否画次刻度（V3.3，默认 true）。
    pub minor_ticks: bool,
    /// 每个主刻度之间的次刻度数（V3.3，默认 4）。
    pub minor_per_major: usize,
    /// x 轴标签（含单位；V3.3，默认 None）。
    pub x_label: Option<AxisLabel>,
    /// y 轴标签（含单位；V3.3，默认 None）。
    pub y_label: Option<AxisLabel>,
    /// 刻度数字字号（px；V3.3，默认 16）。
    pub label_px: f32,
    /// 刻度数字颜色（V3.3，默认 COLOR_TEXT alpha 0.75）。
    pub label_color: [f32; 4],
}

impl Axes {
    /// 构造坐标轴。
    pub fn new(viewport: Viewport, x_scale: AxisScale, y_scale: AxisScale) -> Self {
        Self {
            viewport,
            x_scale,
            y_scale,
            ticks_x: 8,
            ticks_y: 6,
            grid_alpha: 0.10,
            marker_x: None,
            tick_labels: true,
            minor_ticks: true,
            minor_per_major: 4,
            x_label: None,
            y_label: None,
            label_px: 16.0,
            label_color: [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.75],
        }
    }

    /// 链式设置参数探针（P0-d：读同一个 `EvalContext` 后注入）。
    pub fn with_marker(mut self, x: f64) -> Self {
        self.marker_x = Some(x);
        self
    }

    /// 链式设置 x 轴标签（含单位）。
    pub fn with_x_label(mut self, text: impl Into<String>, offset_px: f32) -> Self {
        self.x_label = Some(AxisLabel::new(text, offset_px));
        self
    }

    /// 链式设置 y 轴标签（含单位）。
    pub fn with_y_label(mut self, text: impl Into<String>, offset_px: f32) -> Self {
        self.y_label = Some(AxisLabel::new(text, offset_px));
        self
    }

    /// x 线性化上下界。
    fn x_domain(&self) -> (f64, f64) {
        (self.x_scale.linearize(self.viewport.x_min), self.x_scale.linearize(self.viewport.x_max))
    }

    /// y 线性化上下界。
    fn y_domain(&self) -> (f64, f64) {
        (self.y_scale.linearize(self.viewport.y_min), self.y_scale.linearize(self.viewport.y_max))
    }

    /// 线性化坐标 → 设备像素（数学 y 向上 → 设备 y 向下）。
    fn lin_to_px(&self, u: f64, v: f64) -> (f32, f32) {
        let (x0, x1) = self.x_domain();
        let (y0, y1) = self.y_domain();
        let fx: f64 = (u - x0) / (x1 - x0);
        let fy: f64 = (v - y0) / (y1 - y0);
        (
            self.viewport.x0 + fx as f32 * self.viewport.w,
            self.viewport.y0 + (1.0 - fy as f32) * self.viewport.h,
        )
    }

    /// x 轴第 i 个刻度值（线性化坐标；纯函数）。
    pub fn tick_x(&self, i: usize) -> f64 {
        let (x0, x1) = self.x_domain();
        let n = self.ticks_x.max(1);
        let u = x0 + (x1 - x0) * i as f64 / n as f64;
        self.x_scale.delinearize(u)
    }

    /// y 轴第 i 个刻度值。
    pub fn tick_y(&self, i: usize) -> f64 {
        let (y0, y1) = self.y_domain();
        let n = self.ticks_y.max(1);
        let v = y0 + (y1 - y0) * i as f64 / n as f64;
        self.y_scale.delinearize(v)
    }

    /// 标注减薄步长：像素间距不足以放下 `label_px * 1.8` 时隔 n 个标。
    fn stride_for(spacing_px: f32, label_px: f32) -> usize {
        if !spacing_px.is_finite() || spacing_px <= 0.0 || !label_px.is_finite() {
            return 1;
        }
        let need: f32 = label_px * 1.8;
        let k: f32 = need / spacing_px;
        let mut n: usize = 1;
        while (n as f32) < k {
            n += 1;
        }
        n
    }

    /// 主刻度位置（线性化坐标）+ 值空间步长。
    ///
    /// 线性轴走 nice-number（`1 / 2 / 2.5 / 5 × 10^k`）：V3.3 一版按 `ticks_x`
    /// 等分，0–10 的轴在 11 等分下给出 0/1.25/2.5/…，再被 0 位小数格式化成
    /// `0 1 2 4 5 6 8 9 10`（缺 3、7，步长不均匀）——抽帧一眼就看出是坏刻度。
    /// 对数轴仍取整数 decade（标签必须落在它标注的那根线上）。
    fn x_tick_line(&self) -> (Vec<f64>, f64) {
        let (x0, x1) = self.x_domain();
        if self.x_scale.is_log() {
            let mut out: Vec<f64> = Vec::new();
            let mut u: f64 = x0.ceil();
            while u <= x1 + 1e-9 {
                out.push(u);
                u += 1.0;
            }
            let step: f64 = if out.len() >= 2 {
                self.x_scale.delinearize(out[1]) - self.x_scale.delinearize(out[0])
            } else {
                1.0
            };
            (out, step)
        } else {
            let (first, step, count) =
                nice_ticks(x0, x1, target_from_px_with(self.viewport.w, 62.0));
            let mut out: Vec<f64> = Vec::with_capacity(count);
            for i in 0..count {
                out.push(first + step * i as f64);
            }
            (out, step)
        }
    }

    /// y 轴主刻度位置 + 值空间步长（同 [`Self::x_tick_line`]）。
    fn y_tick_line(&self) -> (Vec<f64>, f64) {
        let (y0, y1) = self.y_domain();
        if self.y_scale.is_log() {
            let mut out: Vec<f64> = Vec::new();
            let mut v: f64 = y0.ceil();
            while v <= y1 + 1e-9 {
                out.push(v);
                v += 1.0;
            }
            let step: f64 = if out.len() >= 2 {
                self.y_scale.delinearize(out[1]) - self.y_scale.delinearize(out[0])
            } else {
                1.0
            };
            (out, step)
        } else {
            let (first, step, count) =
                nice_ticks(y0, y1, target_from_px_with(self.viewport.h, 62.0));
            let mut out: Vec<f64> = Vec::with_capacity(count);
            for i in 0..count {
                out.push(first + step * i as f64);
            }
            (out, step)
        }
    }

    /// 渲染（旧入口；内部用内嵌 Regular 单例 + 局部备忘）。
    pub fn render_axes(&self, fbuf: &mut Fbuf16F) {
        let mut memo = GlyphMemo::regular();
        let _ = self.render_axes_with_font(fbuf, &mut memo);
    }

    /// 渲染（带字体备忘；返回**实际画出的标签数**，供信息量判据核对）。
    pub fn render_axes_with_font(&self, fbuf: &mut Fbuf16F, memo: &mut GlyphMemo) -> usize {
        let grid = [COLOR_GRID[0], COLOR_GRID[1], COLOR_GRID[2], self.grid_alpha];
        let (x0, x1) = self.x_domain();
        let (y0, y1) = self.y_domain();
        let (xs, xstep) = self.x_tick_line();
        let (ys, ystep) = self.y_tick_line();
        // 网格线：与主刻度同源（标签/刻度/网格三处必须落在同一条竖线上）。
        if self.grid_alpha > 0.0 {
            for &u in &xs {
                if u < x0 || u > x1 {
                    continue;
                }
                let (px, py0) = self.lin_to_px(u, y0);
                let (_, py1) = self.lin_to_px(u, y1);
                draw_line(fbuf, Point::new(px, py0), Point::new(px, py1), 1.0, grid);
            }
            for &v in &ys {
                if v < y0 || v > y1 {
                    continue;
                }
                let (px0, py) = self.lin_to_px(x0, v);
                let (px1, _) = self.lin_to_px(x1, v);
                draw_line(fbuf, Point::new(px0, py), Point::new(px1, py), 1.0, grid);
            }
        }
        // 坐标轴（y=0 / x=0；若 0 不在域内则取轴线贴边）。
        let zero_y: f64 = if y0 <= 0.0 && y1 >= 0.0 { 0.0 } else { y0 };
        let zero_x: f64 = if x0 <= 0.0 && x1 >= 0.0 { 0.0 } else { x0 };
        let (ax0, ay0) = self.lin_to_px(x0, zero_y);
        let (ax1, _) = self.lin_to_px(x1, zero_y);
        let (_, ay1) = self.lin_to_px(zero_x, y1);
        let axis = [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.7];
        draw_line(fbuf, Point::new(ax0, ay0), Point::new(ax1, ay0), 2.0, axis);
        draw_line(fbuf, Point::new(ax0, ay0), Point::new(ax0, ay1), 2.0, axis);
        // 次刻度（V3.3）：相邻主刻度之间等分，短线 2px。
        if self.minor_ticks && self.minor_per_major > 0 {
            let sub: usize = self.minor_per_major;
            for w in xs.windows(2) {
                let (a, b) = (w[0], w[1]);
                for k in 1..=sub {
                    let f: f64 = k as f64 / ((sub + 1) as f64);
                    let u: f64 = a + (b - a) * f;
                    if u <= x0 || u >= x1 {
                        continue;
                    }
                    let (px, py) = self.lin_to_px(u, zero_y);
                    draw_line(fbuf, Point::new(px, py - 2.0), Point::new(px, py + 2.0), 1.0, axis);
                }
            }
            for w in ys.windows(2) {
                let (a, b) = (w[0], w[1]);
                for k in 1..=sub {
                    let f: f64 = k as f64 / ((sub + 1) as f64);
                    let v: f64 = a + (b - a) * f;
                    if v <= y0 || v >= y1 {
                        continue;
                    }
                    let (px, py) = self.lin_to_px(zero_x, v);
                    draw_line(fbuf, Point::new(px - 2.0, py), Point::new(px + 2.0, py), 1.0, axis);
                }
            }
        }
        // 主刻度短线。
        for &u in &xs {
            let (px, py) = self.lin_to_px(u, zero_y);
            draw_line(fbuf, Point::new(px, py - 4.0), Point::new(px, py + 4.0), 1.0, axis);
        }
        for &v in &ys {
            let (px, py) = self.lin_to_px(zero_x, v);
            draw_line(fbuf, Point::new(px - 4.0, py), Point::new(px + 4.0, py), 1.0, axis);
        }

        // ---- 刻度数字（V3.3）----
        let mut drawn: usize = 0;
        if self.tick_labels && self.label_px > 0.0 {
            let spec = TextSpec::new(self.label_px, self.label_color);
            let (vx0, vy0) = (self.viewport.x0, self.viewport.y0);
            let (vx1, vy1) = (vx0 + self.viewport.w, vy0 + self.viewport.h);
            // x 轴：每个标签的水平呼吸位 = w / (n_labels - 1)。
            let spacing_x: f32 = if xs.len() > 1 {
                self.viewport.w / (xs.len() - 1) as f32
            } else {
                self.viewport.w
            };
            let stride_x: usize = Self::stride_for(spacing_x, self.label_px);
            let step_x: f64 = xstep;
            for (idx, &u) in xs.iter().enumerate() {
                if idx % stride_x != 0 {
                    continue;
                }
                let val: f64 = self.x_scale.delinearize(u);
                if !val.is_finite() {
                    continue;
                }
                let (px, py) = self.lin_to_px(u, zero_y);
                // 默认标在轴下方；下方出界则改标上方（绝不画到画幅外）。
                let mut by: f32 = py + 6.0 + self.label_px;
                if by > vy1 - 1.0 {
                    by = py - 7.0;
                }
                if by < vy0 + self.label_px || px < vx0 - 1.0 || px > vx1 + 1.0 {
                    continue;
                }
                let step: f64 = if self.x_scale.is_log() { val * 0.1 } else { step_x };
                let text: String = tick_label(val, step);
                // 端部钳制：最左/最右刻度的居中锚点会溢出视口（成片里表现为
                // 「10」压在轴末端外侧），改为贴端右/左对齐。
                let tw: f32 = text_width(memo.font(), &text, self.label_px);
                let (ax, al) = if px + tw * 0.5 > vx1 {
                    (vx1, HAlign::Right)
                } else if px - tw * 0.5 < vx0 {
                    (vx0, HAlign::Left)
                } else {
                    (px, HAlign::Center)
                };
                let n = draw_text_counted(fbuf, memo, &text, ax, by, &spec.with_align(al));
                if n > 0 {
                    drawn += 1;
                }
            }
            // y 轴：标签标在轴左侧（右对齐），y 间距不足时减薄。
            let spacing_y: f32 = if ys.len() > 1 {
                self.viewport.h / (ys.len() - 1) as f32
            } else {
                self.viewport.h
            };
            let stride_y: usize = Self::stride_for(spacing_y, self.label_px);
            let step_y: f64 = ystep;
            for (idx, &v) in ys.iter().enumerate() {
                if idx % stride_y != 0 {
                    continue;
                }
                let val: f64 = self.y_scale.delinearize(v);
                if !val.is_finite() {
                    continue;
                }
                let (px, py) = self.lin_to_px(zero_x, v);
                let by: f32 = py + self.label_px * 0.35;
                if by < vy0 + 2.0 || by > vy1 - 2.0 {
                    continue;
                }
                let step: f64 = if self.y_scale.is_log() { val * 0.1 } else { step_y };
                let text: String = tick_label(val, step);
                let tw: f32 = text_width(memo.font(), &text, self.label_px);
                // 轴贴左缘时把标签放到轴右侧（否则会画到视口外）。
                let (tx, al) = if px - 6.0 - tw >= vx0 {
                    (px - 6.0, HAlign::Right)
                } else {
                    (px + 6.0, HAlign::Left)
                };
                let n = draw_text_counted(fbuf, memo, &text, tx, by, &spec.with_align(al));
                if n > 0 {
                    drawn += 1;
                }
            }
        }

        // ---- 轴标签（V3.3）：一律画在**绘图框外**，绝不与刻度数字抢位 ----
        //
        // V3.3 一版把 y 轴标签放在框内顶部（`y0 + 1.15*label_px`），成片抽帧
        // 里与最上方的刻度数字「10」叠在一起（两张预览图都看得到）。轴标签属于
        // 结构信息，必须独占一条通道：y 标签贴框顶上缘外侧，x 标签贴框底外侧。
        if self.label_px > 0.0 {
            let spec = TextSpec::new(self.label_px * 1.05, self.label_color);
            if let Some(l) = &self.x_label {
                let tx: f32 = self.viewport.x0 + self.viewport.w - l.offset_px;
                let ty: f32 = self.viewport.y0 + self.viewport.h + self.label_px * 2.1;
                let n = draw_text_counted(
                    fbuf,
                    memo,
                    &l.text,
                    tx,
                    ty,
                    &spec.with_align(HAlign::Right),
                );
                if n > 0 {
                    drawn += 1;
                }
            }
            if let Some(l) = &self.y_label {
                let tx: f32 = self.viewport.x0 + l.offset_px;
                let ty: f32 = self.viewport.y0 - self.label_px * 0.45;
                let n = draw_text_counted(
                    fbuf,
                    memo,
                    &l.text,
                    tx,
                    ty,
                    &spec.with_align(HAlign::Left),
                );
                if n > 0 {
                    drawn += 1;
                }
            }
        }

        // 参数探针：金色竖线随 s 平移；线性化后落在可视域内才画。
        if let Some(mx) = self.marker_x {
            let u = self.x_scale.linearize(mx);
            if u >= x0 && u <= x1 {
                let (px, py0) = self.lin_to_px(u, y0);
                let (_, py1) = self.lin_to_px(u, y1);
                draw_line(fbuf, Point::new(px, py0), Point::new(px, py1), 2.0, COLOR_GOLD);
            }
        }
        drawn
    }
}

impl MathComponent for Axes {
    fn render(&self, fbuf: &mut Fbuf16F, _ctx: &EvalContext, _z: &mut ZBuffer) {
        self.render_axes(fbuf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_ticks_uniform() {
        let vp = Viewport::new(0.0, 0.0, 640.0, 480.0, 0.0, 10.0, 0.0, 10.0);
        let a = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        assert!((a.tick_x(0) - 0.0).abs() < 1e-9);
        assert!((a.tick_x(8) - 10.0).abs() < 1e-9);
        assert!((a.tick_x(4) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn log_ticks_differ_from_linear() {
        let vp = Viewport::new(0.0, 0.0, 640.0, 480.0, 1.0, 1000.0, 1.0, 100.0);
        let lin = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        let log = Axes::new(vp, AxisScale::Log(10.0), AxisScale::Log(10.0));
        assert!((lin.tick_x(4) - log.tick_x(4)).abs() > 100.0, "线性↔对数刻度值须显著不同");
    }

    /// V3.3：430×120 视口内必须真的画出 ≥ 7 个刻度数字（x≥4 + y≥3）。
    #[test]
    fn tick_labels_are_drawn_and_counted() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 120.0, 0.0, 10.0, 0.0, 10.0);
        let a = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        let mut memo = GlyphMemo::regular();
        let mut fb = Fbuf16F::new(430, 120);
        let n = a.render_axes_with_font(&mut fb, &mut memo);
        assert!(n >= 7, "刻度数字须 ≥ 7（实测 {n}）");
        let lit = fb.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit > 400, "刻度数字须落像素（实测 {lit} 个非零像素）");
    }

    /// 反向：关 `tick_labels` ⇒ 标签数归零且像素显著减少。
    #[test]
    fn tick_labels_can_be_disabled() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 120.0, 0.0, 10.0, 0.0, 10.0);
        let mut off = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        off.tick_labels = false;
        off.minor_ticks = false;
        let mut memo = GlyphMemo::regular();
        let mut a = Fbuf16F::new(430, 120);
        let mut b = Fbuf16F::new(430, 120);
        let n_on = Axes::new(vp, AxisScale::Linear, AxisScale::Linear)
            .render_axes_with_font(&mut a, &mut memo);
        let n_off = off.render_axes_with_font(&mut b, &mut memo);
        assert_eq!(n_off, 0, "关标签后不得报出标签");
        let lit_on = a.pixels.chunks(4).filter(|p| p[3] != 0).count();
        let lit_off = b.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit_on > lit_off, "标签须贡献像素：{lit_on} vs {lit_off}");
        assert!(n_on > 0);
    }

    /// 轴标签（含单位）会额外增加标签计数，且**只占用绘图框外的边距走廊**。
    ///
    /// V3.3 一版把 y 轴标签放在框内顶部，抽帧里与最上方刻度数字「10」叠字；
    /// 改成框外后，"标签不侵占绘图框"本身成为可断言的性质：两帧的差异像素
    /// 必须全部落在 viewport 矩形之外（框内只有刻度数字，逐像素不变）。
    #[test]
    fn axis_labels_add_count_and_pixels_outside_the_plot_box() {
        let vp = Viewport::new(40.0, 24.0, 350.0, 80.0, 0.0, 10.0, 0.0, 10.0);
        let plain = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        let labeled = Axes::new(vp, AxisScale::Linear, AxisScale::Linear)
            .with_x_label("t / s", 6.0)
            .with_y_label("|ζ(s)|", 6.0);
        let mut memo = GlyphMemo::regular();
        let mut a = Fbuf16F::new(430, 160);
        let mut b = Fbuf16F::new(430, 160);
        let n1 = plain.render_axes_with_font(&mut a, &mut memo);
        let n2 = labeled.render_axes_with_font(&mut b, &mut memo);
        assert_eq!(n2, n1 + 2, "两个轴标签各计一个：{n1} → {n2}");
        assert_ne!(a.pixels, b.pixels, "轴标签须改像素");
        // 差异像素必须全部在绘图框外（框内逐像素相同）。
        let (vx0, vy0) = (vp.x0, vp.y0);
        let (vx1, vy1) = (vx0 + vp.w, vy0 + vp.h);
        let mut inside_changed: usize = 0;
        let mut outside_changed: usize = 0;
        for y in 0..160usize {
            for x in 0..430usize {
                let o = (y * 430 + x) * 4;
                if a.pixels[o..o + 4] != b.pixels[o..o + 4] {
                    let inside = (x as f32) >= vx0
                        && (x as f32) <= vx1
                        && (y as f32) >= vy0
                        && (y as f32) <= vy1;
                    if inside {
                        inside_changed += 1;
                    } else {
                        outside_changed += 1;
                    }
                }
            }
        }
        assert_eq!(inside_changed, 0, "轴标签不得改动绘图框内像素（实测 {inside_changed}）");
        assert!(outside_changed > 200, "轴标签须真的落墨在边距（实测 {outside_changed} 像素）");
    }

    /// 次刻度开关可独立改变像素（不影响标签数）。
    #[test]
    fn minor_ticks_toggle_changes_pixels() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 120.0, 0.0, 10.0, 0.0, 10.0);
        let on = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
        let mut off = on.clone();
        off.minor_ticks = false;
        let mut memo = GlyphMemo::regular();
        let mut a = Fbuf16F::new(430, 120);
        let mut b = Fbuf16F::new(430, 120);
        on.render_axes_with_font(&mut a, &mut memo);
        off.render_axes_with_font(&mut b, &mut memo);
        let diff = a.pixels.iter().zip(b.pixels.iter()).filter(|(x, y)| x != y).count();
        assert!(diff > 20, "关次刻度须显著改像素（实测 {diff} 通道差）");
    }

    /// 对数轴的刻度数字必须落在 decade 上（1 / 10 / 100 这类整数）。
    #[test]
    fn log_axis_labels_are_decades() {
        let vp = Viewport::new(0.0, 0.0, 430.0, 160.0, 1.0, 1000.0, 1.0, 100.0);
        let log = Axes::new(vp, AxisScale::Log(10.0), AxisScale::Log(10.0));
        let (xs, _step) = log.x_tick_line();
        assert!(xs.len() >= 3, "至少 3 个 decade");
        for u in &xs {
            let v = log.x_scale.delinearize(*u);
            assert!(
                (v - 1.0).abs() < 1e-6
                    || (v - 10.0).abs() < 1e-4
                    || (v - 100.0).abs() < 1e-3
                    || (v - 1000.0).abs() < 1e-2,
                "decade 位置 {v}"
            );
        }
    }
}
