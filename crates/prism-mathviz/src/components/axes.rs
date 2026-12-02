//! `Axes` 组件（V3.2 · P0-c）：线性/对数轴 + 刻度 + 网格 + 视口裁剪。
//!
//! 最轻的 2D 矢量组件；全部走 `prism-raster::draw_line`（确定性光栅）。

use prism_io::Fbuf16F;
use prism_math::det_pow::det_ln;
use prism_raster::geom::Point;
use prism_raster::draw_line;

use super::{Viewport, COLOR_GOLD, COLOR_GRID, COLOR_TEXT};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;
use super::MathComponent;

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
}

impl Axes {
    /// 构造坐标轴。
    pub fn new(viewport: Viewport, x_scale: AxisScale, y_scale: AxisScale) -> Self {
        Self { viewport, x_scale, y_scale, ticks_x: 8, ticks_y: 6, grid_alpha: 0.10, marker_x: None }
    }

    /// 链式设置参数探针（P0-d：读同一个 `EvalContext` 后注入）。
    pub fn with_marker(mut self, x: f64) -> Self {
        self.marker_x = Some(x);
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

    /// 渲染（不读 context——坐标轴是静态的；签名统一）。
    pub fn render_axes(&self, fbuf: &mut Fbuf16F) {
        let grid = [COLOR_GRID[0], COLOR_GRID[1], COLOR_GRID[2], self.grid_alpha];
        let (x0, x1) = self.x_domain();
        let (y0, y1) = self.y_domain();
        // 网格线：对数轴按线性化坐标的 decade 边界（整数）画，位置非等分，
        // 与线性轴的等分网格可机械区分（G5 正向断言）。
        if self.grid_alpha > 0.0 {
            for i in 0..=self.ticks_x {
                let u = match self.x_scale {
                    AxisScale::Linear => x0 + (x1 - x0) * i as f64 / self.ticks_x.max(1) as f64,
                    AxisScale::Log(_) => x0.floor() + i as f64,
                };
                if u < x0 || u > x1 { continue; }
                let (px, py0) = self.lin_to_px(u, y0);
                let (_, py1) = self.lin_to_px(u, y1);
                draw_line(fbuf, Point::new(px, py0), Point::new(px, py1), 1.0, grid);
            }
            for i in 0..=self.ticks_y {
                let v = match self.y_scale {
                    AxisScale::Linear => y0 + (y1 - y0) * i as f64 / self.ticks_y.max(1) as f64,
                    AxisScale::Log(_) => y0.floor() + i as f64,
                };
                if v < y0 || v > y1 { continue; }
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
        // 刻度短线。
        for i in 0..=self.ticks_x {
            let u = x0 + (x1 - x0) * i as f64 / self.ticks_x.max(1) as f64;
            let (px, py) = self.lin_to_px(u, zero_y);
            draw_line(fbuf, Point::new(px, py - 4.0), Point::new(px, py + 4.0), 1.0, axis);
        }
        for i in 0..=self.ticks_y {
            let v = y0 + (y1 - y0) * i as f64 / self.ticks_y.max(1) as f64;
            let (px, py) = self.lin_to_px(zero_x, v);
            draw_line(fbuf, Point::new(px - 4.0, py), Point::new(px + 4.0, py), 1.0, axis);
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
}
