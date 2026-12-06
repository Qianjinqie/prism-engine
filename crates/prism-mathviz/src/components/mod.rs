//! 四类数学组件（V3.2 · P0-c）：公共视口 + 统一 trait + 视觉规范颜色。
//!
//! 组件只读 `&EvalContext`（同源），写帧缓冲；`Surface3D` 走示意图管线
//! （透视网格 + 深度排序 + 半透明），**不 import `prism-rt`**（Q2 拍板）。

use prism_io::Fbuf16F;

use crate::eval::EvalContext;
use crate::render3d::ZBuffer;

pub mod axes;
pub mod board3d;
pub mod complex_plane;
pub mod gauge;
pub mod scale_ruler;
pub mod surface3d;
pub mod table;
pub mod text;
pub mod ticks;

// V3.6 · N26/N27/N28：新图元组件（沿用既有 Fbuf16F + Viewport + 深度排序接口）。
pub use board3d::{binding_table, cell_quad, draw_board3d, Board3DSpec, PieceInstance};
pub use gauge::{arc_points, draw_gauge, needle_tip, GaugeSpec};
pub use scale_ruler::{draw_scale_ruler, scale_state, ScaleRulerSpec, ScaleState, UnitKind};

pub use axes::{Axes, AxisScale};
pub use complex_plane::ComplexPlane;
pub use surface3d::{GridSpec, MicroElement, RenderDim, Surface3D, SurfaceFn, View3D};
pub use table::{NumAlign, Table, TableCell};
pub use text::{draw_text, text_width, GlyphMemo, HAlign, TextSpec};
pub use ticks::{nice_step, nice_ticks, tick_label};

// ---- 视觉规范颜色（PRD §6；集中定义，不散落）----

/// 背景深蓝黑 `#050B14`（线性 RGBA）。
pub const COLOR_BG_DEEP: [f32; 4] = [0.0196, 0.0431, 0.0784, 1.0];
/// 背景深青黑 `#04101A`。
pub const COLOR_BG_TEAL: [f32; 4] = [0.0157, 0.0627, 0.1020, 1.0];
/// 强调青 `#35D9F2`。
pub const COLOR_CYAN: [f32; 4] = [0.2078, 0.8510, 0.9490, 1.0];
/// 强调金 `#FFD24A`。
pub const COLOR_GOLD: [f32; 4] = [1.0, 0.8235, 0.2902, 1.0];
/// 强调紫 `#B58CFF`。
pub const COLOR_PURPLE: [f32; 4] = [0.7098, 0.5490, 1.0, 1.0];
/// 文案冷白 `#D6ECF7`。
pub const COLOR_TEXT: [f32; 4] = [0.8392, 0.9255, 0.9686, 1.0];
/// 坐标网格白 alpha 0.10。
pub const COLOR_GRID: [f32; 4] = [1.0, 1.0, 1.0, 0.10];
/// 半透明填充主色 alpha 0.25（规范 0.12–0.38 中值）。
pub const COLOR_FILL: [f32; 4] = [0.2078, 0.8510, 0.9490, 0.25];
/// 高亮绿 `#4CE0A0` alpha 0.25。
pub const COLOR_HIGHLIGHT: [f32; 4] = [0.2980, 0.8784, 0.6275, 0.25];

/// 公共视口：数学坐标 ↔ 设备像素（纯函数变换）。
///
/// 设备坐标 y 向下；数学 y 向上（`to_px` 翻转）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// 设备左上 x（px）。
    pub x0: f32,
    /// 设备左上 y（px）。
    pub y0: f32,
    /// 设备宽（px）。
    pub w: f32,
    /// 设备高（px）。
    pub h: f32,
    /// 数学 x 下界。
    pub x_min: f64,
    /// 数学 x 上界。
    pub x_max: f64,
    /// 数学 y 下界。
    pub y_min: f64,
    /// 数学 y 上界。
    pub y_max: f64,
}

impl Viewport {
    /// 构造视口。
    pub fn new(
        x0: f32,
        y0: f32,
        w: f32,
        h: f32,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
    ) -> Self {
        Self { x0, y0, w, h, x_min, x_max, y_min, y_max }
    }

    /// 数学点 → 设备像素（y 翻转）。
    pub fn to_px(&self, p: (f64, f64)) -> (f32, f32) {
        let sx: f64 = self.w as f64 / (self.x_max - self.x_min);
        let sy: f64 = self.h as f64 / (self.y_max - self.y_min);
        let px: f64 = self.x0 as f64 + (p.0 - self.x_min) * sx;
        let py: f64 = self.y0 as f64 + (self.y_max - p.1) * sy;
        (px as f32, py as f32)
    }

    /// 数学点是否落在视口内（含边界）。
    pub fn clip(&self, p: (f64, f64)) -> bool {
        p.0 >= self.x_min && p.0 <= self.x_max && p.1 >= self.y_min && p.1 <= self.y_max
    }
}

/// 所有组件统一渲染签名：写帧缓冲，只读 `EvalContext`（同源）。
pub trait MathComponent {
    /// 渲染到帧缓冲（Surface3D 另需 ZBuffer）。
    fn render(&self, fbuf: &mut Fbuf16F, ctx: &EvalContext, z: &mut ZBuffer);
}

/// 空 ZBuffer（2D 组件用；Surface3D 自有实现）。
pub fn null_zbuffer() -> ZBuffer {
    ZBuffer::new()
}
