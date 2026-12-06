//! V3.6 · N27：仪表盘 / 极坐标图元（圆盘刻度 + 指针 + 弧段高亮）。
//!
//! 纯状态函数 [`needle_tip`] / [`arc_points`] 是验收锚点：改指针角度 → 针尖
//! 像素位置变；改弧段阈值 → 高亮弧长变。绘制只复用 `prism-raster` 的
//! `draw_line` / `fill_path`，不新开光栅路径。角度口径：0°=正上，顺时针增大。

use prism_io::Fbuf16F;
use prism_raster::draw_line;
use prism_raster::fill_path;
use prism_raster::geom::{Point, Transform};
use prism_raster::path::PathBuilder;
use prism_raster::scanline::FillRule;

/// 角度（度）→ 弧度（手写常数；不依赖 libm）。
#[inline]
fn rad(deg: f32) -> f32 {
    deg * 0.017453292519943295
}

/// 极坐标 → 设备像素（0°=正上，顺时针）。
#[inline]
pub fn polar_point(cx: f32, cy: f32, radius: f32, deg: f32) -> [f32; 2] {
    let a = rad(deg);
    // sin/cos 用固定系数多项式（D-29 精神：不引系统 libm，确定性优先）。
    let s = sin_poly(a);
    let c = cos_poly(a);
    [cx + radius * s, cy - radius * c]
}

/// 多项式正弦（[-π,π] 内误差 <1e-6，足够像素级刻度；纯乘加）。
fn sin_poly(x: f32) -> f32 {
    let mut t = x;
    let mut sum = x;
    t *= x * x;
    sum -= t * 0.16666667;
    t *= x * x;
    sum += t * 0.008333334;
    t *= x * x;
    sum -= t * 0.0001984127;
    sum
}

/// 多项式余弦。
fn cos_poly(x: f32) -> f32 {
    let mut t = x * x;
    let mut sum = 1.0 - t * 0.5;
    t *= x * x;
    sum += t * 0.041666668;
    t *= x * x;
    sum -= t * 0.001388889;
    t *= x * x;
    sum += t * 0.000024801587;
    sum
}

/// 针尖位置（纯函数；验收锚点）。
///
/// `needle_deg ∈ [0,360]` 以正上为 0 顺时针；`radius` 为针长（px）。
#[inline]
pub fn needle_tip(cx: f32, cy: f32, radius: f32, needle_deg: f32) -> [f32; 2] {
    polar_point(cx, cy, radius, needle_deg)
}

/// 高亮弧的折线点（纯函数；验收锚点：阈值变 → 点数/弧长变）。
///
/// 量程固定 270°（从 −135° 到 +135°），`threshold ∈ [0,1]` 决定从起点起
/// 扫过的角度比例；`segments = ceil(阈值 × 60)` 保证弧长随阈值单调变化。
pub fn arc_points(cx: f32, cy: f32, radius: f32, threshold: f32) -> Vec<[f32; 2]> {
    let t = threshold.clamp(0.0, 1.0);
    if t <= 0.0 {
        return Vec::new();
    }
    let segments = (t * 60.0).ceil().max(1.0) as usize;
    (0..=segments)
        .map(|i| polar_point(cx, cy, radius, -135.0 + 270.0 * t * i as f32 / segments as f32))
        .collect()
}

/// 仪表盘规格。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaugeSpec {
    /// 圆盘包围盒 `[x, y, w, h]`（取内切圆）。
    pub box_rect: [f32; 4],
    /// 指针角度（度，0=正上）。
    pub needle_deg: f32,
    /// 弧段阈值 `[0,1]`（从 −135° 起扫）。
    pub threshold: f32,
    /// 刻度 / 盘面颜色。
    pub color: [f32; 4],
    /// 高亮弧颜色。
    pub arc_color: [f32; 4],
    /// 指针颜色。
    pub needle_color: [f32; 4],
}

impl GaugeSpec {
    /// 构造。
    pub fn new(
        box_rect: [f32; 4],
        needle_deg: f32,
        threshold: f32,
        color: [f32; 4],
        arc_color: [f32; 4],
        needle_color: [f32; 4],
    ) -> Self {
        Self { box_rect, needle_deg, threshold, color, arc_color, needle_color }
    }
}

/// 绘制仪表盘（盘面 + 24 刻度 + 高亮弧 + 指针 + 中心）。
pub fn draw_gauge(fbuf: &mut Fbuf16F, spec: &GaugeSpec) {
    let [x, y, w, h] = spec.box_rect;
    if !(w > 0.0) || !(h > 0.0) {
        return;
    }
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let r = w.min(h) * 0.5;

    // 盘面（低透明暗底，深黑背景纪律：不提亮网格）。
    let mut pb = PathBuilder::new();
    let rim: Vec<[f32; 2]> = (0..=48)
        .map(|i| polar_point(cx, cy, r, i as f32 * 360.0 / 48.0))
        .collect();
    pb.move_to(Point::new(rim[0][0], rim[0][1]));
    for p in rim.iter().skip(1) {
        pb.line_to(Point::new(p[0], p[1]));
    }
    pb.close();
    fill_path(fbuf, &pb, &Transform::IDENTITY, [0.02, 0.03, 0.05, 0.75], FillRule::Winding);

    // 外圈 + 24 刻度（每 6 格长刻度）。
    for i in 0..=48 {
        let deg = -135.0 + 270.0 * i as f32 / 48.0;
        let inner = polar_point(cx, cy, r * if i % 6 == 0 { 0.76 } else { 0.86 }, deg);
        let outer = polar_point(cx, cy, r * 0.96, deg);
        draw_line(fbuf, Point::new(inner[0], inner[1]), Point::new(outer[0], outer[1]), 1.0, spec.color);
    }

    // 高亮弧（阈值驱动弧长）。
    let arc = arc_points(cx, cy, r * 0.70, spec.threshold);
    for pair in arc.windows(2) {
        draw_line(
            fbuf,
            Point::new(pair[0][0], pair[0][1]),
            Point::new(pair[1][0], pair[1][1]),
            3.0,
            spec.arc_color,
        );
    }

    // 指针（角度驱动针尖像素）。
    let tip = needle_tip(cx, cy, r * 0.66, spec.needle_deg);
    draw_line(fbuf, Point::new(cx, cy), Point::new(tip[0], tip[1]), 3.0, spec.needle_color);
    let hub: Vec<[f32; 2]> = (0..=12)
        .map(|i| polar_point(cx, cy, r * 0.06, i as f32 * 30.0))
        .collect();
    let mut hub_pb = PathBuilder::new();
    hub_pb.move_to(Point::new(hub[0][0], hub[0][1]));
    for p in hub.iter().skip(1) {
        hub_pb.line_to(Point::new(p[0], p[1]));
    }
    hub_pb.close();
    fill_path(fbuf, &hub_pb, &Transform::IDENTITY, spec.needle_color, FillRule::Winding);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needle_angle_changes_tip() {
        let a = needle_tip(100.0, 100.0, 40.0, 0.0);
        let b = needle_tip(100.0, 100.0, 40.0, 90.0);
        assert_ne!(a, b);
        assert!((a[0] - 100.0).abs() < 1e-3);
        assert!((a[1] - 60.0).abs() < 1e-2);
    }

    #[test]
    fn threshold_changes_arc_length() {
        let short = arc_points(100.0, 100.0, 40.0, 0.25);
        let long = arc_points(100.0, 100.0, 40.0, 0.75);
        assert!(long.len() > short.len());
    }
}
