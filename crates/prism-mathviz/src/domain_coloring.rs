//! domain coloring（V3.3 · T03 · 架构 §5.2）。
//!
//! # 它解决的是什么
//! V3.2 的成片里复变函数只有「点 + 网格」：**函数本身长什么样**完全看不见。
//! domain coloring 把 `ζ(s)` 的三维信息压进色相 + 明度两维：
//! - **色相** = `arg(w)`（辐角，零点附近绕一圈会把色相环走满）；
//! - **明度** = `ln|w|` 经软饱和（模长每翻一倍亮一档），再叠等值线调制。
//! 于是「零点」在图上是一个色相环的漩涡，「极点」是一圈圈陡峭的亮环。
//!
//! # 性能架构（§5.2.2，这是本节最重要的一条）
//! 表**按镜头算一次**（`96×72` 个 `zeta()`），推拉镜头**不重算**：镜头缩放
//! 作用在「像素 → 数学点」的仿射映射上，再在**已算好的表上**做双线性采样。
//! 于是一个 150 s、3 个着色镜头的片子里表构建合计 < 1 s。
//!
//! # 确定性（G2）
//! - `zeta()` 已钉死项数与求和序（Q2：保持全精度，不许降阶）；
//! - 表遍历固定 `for row { for col { } }`，行主序；
//! - 采样固定 4 邻域、固定权重顺序；
//! - 容器只有 `Vec`（禁 `HashMap`）；
//! - 超越函数只走 `prism_math::det_*`（`det_ln` / `det_atan2` / `det_exp`）。

use prism_io::Fbuf16F;
use prism_math::colorspace_registry::det_atan2;
use prism_math::det_pow::det_ln;

use crate::color::{clamp01, hsl_to_rgb, soft_tanh};
use crate::complex::Complex64;
use crate::zeta::zeta;

/// 着色函数（表内容由它决定）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColoringFunc {
    /// 黎曼 ζ（全精度；零点位置必须是真的）。
    Zeta,
    /// 恒等映射 `w = z`（对照用：一个色相绕原点转一圈，零点是纯色相漩涡）。
    Identity,
}

/// 着色表（`cols × rows` 的 RGBA 采样网格）。
#[derive(Debug, Clone, PartialEq)]
pub struct ColoringTable {
    /// 列数（实轴方向）。
    pub cols: usize,
    /// 行数（虚轴方向）。
    pub rows: usize,
    /// 数学域 `(re0, re1, im0, im1)`。
    pub domain: (f64, f64, f64, f64),
    /// 着色函数。
    pub func: ColoringFunc,
    /// 逐点颜色（行主序，`rows × cols`）。
    pub rgba: Vec<[f32; 4]>,
}

/// `|w|` 的对数钳制区间（`ln(1e-6) .. ln(1e6)`，防 `Inf` 进 HSL）。
const LOG_MIN: f64 = -13.8;
/// 上界（`ln(1e6) ≈ 13.8`）。
const LOG_MAX: f64 = 13.8;

/// 单点着色（纯函数）：`w` → RGBA。
///
/// `iso = true` 时叠「模长每翻倍一条亮环」的等值线（`frac(log2|w|)` 调制明度）。
pub fn color_of(w: Complex64, iso: bool) -> [f32; 4] {
    let re: f64 = if w.re.is_finite() { w.re } else { 0.0 };
    let im: f64 = if w.im.is_finite() { w.im } else { 0.0 };
    // 色相：arg(w)/2π + 0.5 ∈ [0,1)。
    let arg: f64 = det_atan2(im, re);
    let h: f32 = (arg / 6.283_185_307_179_586 + 0.5) as f32;
    // 模长（对数域，钳制）。
    let mag: f64 = det_sqrt(re * re + im * im);
    let lm: f64 = if mag > 0.0 { det_ln(mag) } else { LOG_MIN };
    let lm: f64 = lm.max(LOG_MIN).min(LOG_MAX);
    // 明度：0.5 + 0.22·tanh(lm/3)，再叠 iso 环。
    let mut l: f32 = 0.5 + 0.22 * soft_tanh((lm / 3.0) as f32);
    if iso {
        // frac(log2|w|) = frac(lm/ln2)；每翻倍一圈 ⇒ 一圈亮一档。
        let t: f64 = lm / 0.693_147_180_559_945_3;
        let frac: f32 = (t - t.floor()) as f32;
        l += 0.10 * (frac - 0.5);
    }
    let l: f32 = l.max(0.05).min(0.95);
    let rgb: [f32; 3] = hsl_to_rgb(h, 0.72, l);
    [rgb[0], rgb[1], rgb[2], 1.0]
}

/// `|w|` 的模长（用 `det_sqrt`，与 [`color_of`] 同一入口）。
fn det_sqrt(x: f64) -> f64 {
    prism_math::det_scalar::det_sqrt(x)
}

impl ColoringTable {
    /// 构建表（行主序；同一键两次构建逐位相等）。
    ///
    /// `cols` / `rows` 为 0 时按 1 处理（不 panic）；域非有限时退化为单位方框。
    pub fn build(
        domain: (f64, f64, f64, f64),
        cols: usize,
        rows: usize,
        func: ColoringFunc,
    ) -> Self {
        let (mut re0, mut re1, mut im0, mut im1) = domain;
        if !(re0.is_finite() && re1.is_finite() && im0.is_finite() && im1.is_finite()) {
            (re0, re1, im0, im1) = (-1.0, 1.0, -1.0, 1.0);
        }
        if re1 <= re0 {
            re1 = re0 + 1.0;
        }
        if im1 <= im0 {
            im1 = im0 + 1.0;
        }
        let cols: usize = cols.max(1);
        let rows: usize = rows.max(1);
        let mut rgba: Vec<[f32; 4]> = Vec::with_capacity(cols * rows);
        for r in 0..rows {
            // 行 0 = im 下界（数学 y 向上；上采样时再翻）。
            let im: f64 = im0 + (im1 - im0) * (r as f64) / ((rows - 1).max(1) as f64);
            for c in 0..cols {
                let re: f64 = re0 + (re1 - re0) * (c as f64) / ((cols - 1).max(1) as f64);
                let z: Complex64 = Complex64::new(re, im);
                let w: Complex64 = match func {
                    ColoringFunc::Zeta => zeta(z),
                    ColoringFunc::Identity => z,
                };
                rgba.push(color_of(w, true));
            }
        }
        Self { cols, rows, domain: (re0, re1, im0, im1), func, rgba }
    }

    /// 双线性采样（数学点 → 颜色；域外按边界钳制，不返回 NaN）。
    pub fn sample(&self, re: f64, im: f64) -> [f32; 4] {
        let (re0, re1, im0, im1) = self.domain;
        let fx: f64 = ((re - re0) / (re1 - re0)).max(0.0).min(1.0);
        let fy: f64 = ((im - im0) / (im1 - im0)).max(0.0).min(1.0);
        let gx: f64 = fx * (self.cols - 1).max(1) as f64;
        let gy: f64 = fy * (self.rows - 1).max(1) as f64;
        let x0: usize = (gx.floor() as usize).min(self.cols.saturating_sub(1));
        let y0: usize = (gy.floor() as usize).min(self.rows.saturating_sub(1));
        let x1: usize = (x0 + 1).min(self.cols - 1);
        let y1: usize = (y0 + 1).min(self.rows - 1);
        let tx: f32 = (gx - x0 as f64) as f32;
        let ty: f32 = (gy - y0 as f64) as f32;
        let at = |x: usize, y: usize| self.rgba[y * self.cols + x];
        let a = at(x0, y0);
        let b = at(x1, y0);
        let c = at(x0, y1);
        let d = at(x1, y1);
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let top: f32 = a[k] + (b[k] - a[k]) * tx;
            let bot: f32 = c[k] + (d[k] - c[k]) * tx;
            out[k] = top + (bot - top) * ty;
        }
        out
    }

    /// 表内容的色相熵（12 分箱，bit；§9 C5 的判据函数）。
    ///
    /// 口径：只统计表内颜色（不渲染），色相取 HSL 的 h 分 12 箱，
    /// `H = −Σ p·log2 p`。全同色 → 0；12 箱均匀 → log2(12) = 3.585。
    pub fn hue_entropy_bits(&self) -> f64 {
        let mut bins = [0usize; 12];
        for px in &self.rgba {
            let h = rgb_to_hue(px[0], px[1], px[2]);
            let mut idx = (h * 12.0) as usize;
            if idx >= 12 {
                idx = 11;
            }
            bins[idx] += 1;
        }
        let total: usize = bins.iter().sum();
        if total == 0 {
            return 0.0;
        }
        let tf: f64 = total as f64;
        let mut h: f64 = 0.0;
        for b in bins {
            if b > 0 {
                let p: f64 = b as f64 / tf;
                h -= p * log2(p);
            }
        }
        h
    }
}

/// `log2(x)`（`x > 0`）：`ln(x) / ln2`，只用 `det_ln`。
fn log2(x: f64) -> f64 {
    det_ln(x) / 0.693_147_180_559_945_3
}

/// RGB → 色相 ∈ [0,1)（HSL 口径；灰阶返回 0）。
fn rgb_to_hue(r: f32, g: f32, b: f32) -> f32 {
    let (r, g, b) = (clamp01(r), clamp01(g), clamp01(b));
    let mx: f32 = r.max(g).max(b);
    let mn: f32 = r.min(g).min(b);
    let d: f32 = mx - mn;
    if d <= 1e-9 {
        return 0.0;
    }
    let h: f32 = if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h / 6.0
}

/// 把表铺到视口矩形（`zoom` 围绕域中心缩放；**不重算表**）。
///
/// 像素 → 数学点：先在矩形内取归一化坐标 `(tx, ty) ∈ [0,1]`，翻转 y（设备
/// y 向下），再按 `zoom` 绕中心收缩，最后映射到表域。整个函数只读表。
pub fn render_table(
    fbuf: &mut Fbuf16F,
    table: &ColoringTable,
    rect: (f32, f32, f32, f32),
    zoom: f64,
    dim: f32,
) {
    let (rx, ry, rw, rh) = rect;
    if !(rw > 0.0 && rh > 0.0) || !rw.is_finite() || !rh.is_finite() {
        return;
    }
    let z: f64 = if zoom.is_finite() && zoom > 1e-6 { zoom } else { 1.0 };
    let (re0, re1, im0, im1) = table.domain;
    let cx: f64 = (re0 + re1) * 0.5;
    let cy: f64 = (im0 + im1) * 0.5;
    let half_w: f64 = (re1 - re0) * 0.5 / z;
    let half_h: f64 = (im1 - im0) * 0.5 / z;
    let x_end: u32 = ((rx + rw) as i64).max(0).min(fbuf.width as i64) as u32;
    let y_end: u32 = ((ry + rh) as i64).max(0).min(fbuf.height as i64) as u32;
    let x_start: u32 = rx.max(0.0) as u32;
    let y_start: u32 = ry.max(0.0) as u32;
    for py in y_start..y_end {
        // 设备 y 向下 → 数学 y 向上。
        let ty: f64 = (py as f64 + 0.5 - ry as f64) / rh as f64;
        let im: f64 = cy + (0.5 - ty) * 2.0 * half_h;
        for px in x_start..x_end {
            let tx: f64 = (px as f64 + 0.5 - rx as f64) / rw as f64;
            let re: f64 = cx + (tx - 0.5) * 2.0 * half_w;
            let c: [f32; 4] = table.sample(re, im);
            // `dim` 只按比例压 RGB（不动色相 ⇒ C5 的色相熵不受影响）。
            let k: f32 = clamp01(dim);
            fbuf.set(px, py, [c[0] * k, c[1] * k, c[2] * k, c[3]]);
        }
    }
}

/// 轴标签（`Re`/`Im`）与边框（domain coloring 也需要可读的参照物）。
pub fn stroke_frame(
    fbuf: &mut Fbuf16F,
    rect: (f32, f32, f32, f32),
    color: [f32; 4],
) {
    use prism_raster::draw_line;
    use prism_raster::geom::Point;
    let (x, y, w, h) = rect;
    if !(w > 0.0 && h > 0.0) {
        return;
    }
    let pts = [
        (x, y),
        (x + w, y),
        (x + w, y + h),
        (x, y + h),
    ];
    for k in 0..4 {
        let a = pts[k];
        let b = pts[(k + 1) % 4];
        draw_line(fbuf, Point::new(a.0, a.1), Point::new(b.0, b.1), 1.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_table() -> ColoringTable {
        ColoringTable::build((0.2, 1.4, 0.0, 14.0), 32, 24, ColoringFunc::Zeta)
    }

    /// 断言：同键两次构建逐位相等（§5.2.3）。
    #[test]
    fn coloring_table_same_key_same_bytes() {
        let a = small_table();
        let b = small_table();
        assert_eq!(a, b, "同键两次构建必须逐位相等");
        // 两个字段顺序也不能悄悄换（列数改变必须改内容）。
        let c = ColoringTable::build((0.2, 1.4, 0.0, 14.0), 24, 32, ColoringFunc::Zeta);
        assert_ne!(a, c, "换表规格必须换内容");
    }

    /// 已知点对照：零点**两侧**的色相必须跳半圈。
    ///
    /// 依据：`ζ(1/2 + it)` 在 `t = 14.134725` 处取零，穿过零点时实部变号、
    /// 辐角跳 π ⇒ 色相跳 0.5（半圈）。这是"零点在图上看得见"的数学依据，
    /// 也是 C5 色相熵的来源。
    ///
    /// 注意量的是 [`color_of`]（逐点着色）而不是表采样：表是双线性插值，
    /// 在相切处会把两侧颜色混成中间色（采样口径的检验放在
    /// `table_sampling_is_continuous` 里）。
    #[test]
    fn zero_point_has_steep_phase_change() {
        let a = color_of(zeta(Complex64::new(0.5, 14.10)), false);
        let b = color_of(zeta(Complex64::new(0.5, 14.16)), false);
        let ha = rgb_to_hue(a[0], a[1], a[2]);
        let hb = rgb_to_hue(b[0], b[1], b[2]);
        let d = (ha - hb).abs();
        let d = d.min(1.0 - d);
        assert!(d > 0.30, "零点两侧色相须跳半圈（实测 Δh = {d:.3}）");
        // 零点处模长必须真的接近 0（否则"跳变"只是着色器的伪影）。
        let z = zeta(Complex64::new(0.5, 14.134_725));
        let mag = det_sqrt(z.re * z.re + z.im * z.im);
        assert!(mag < 1e-4, "ζ(1/2+14.134725i) 模长 {mag:.2e} 应 ≈ 0");
    }

    /// 表采样必须是连续映射：相邻表点之间不得出现跳变（双线性保证）。
    #[test]
    fn table_sampling_is_continuous() {
        let t = ColoringTable::build((0.2, 1.2, 0.0, 12.0), 48, 36, ColoringFunc::Zeta);
        let mut prev = t.sample(0.5, 0.0);
        let mut step = 0.0f64;
        for k in 1..=240 {
            let im = 12.0 * k as f64 / 240.0;
            let c = t.sample(0.5, im);
            let d: f64 = (0..3).map(|k| ((c[k] - prev[k]) as f64).abs() as f64).fold(0.0f64, f64::max);
            step = step.max(d);
            prev = c;
        }
        // 表行距 1/3，通道最大变化率不超过 1；单步必须远小于 0.5。
        assert!(step < 0.35, "采样在相邻步长上跳变 {step:.3}（双线性应连续）");
    }

    /// C5：表内色相熵 > 2.0 bit（12 分箱）。
    #[test]
    fn c5_hue_entropy_exceeds_two_bits() {
        let t = ColoringTable::build((0.1, 1.6, 0.0, 20.0), 96, 72, ColoringFunc::Zeta);
        let h = t.hue_entropy_bits();
        assert!(h > 2.0, "ζ 表色相熵 {h:.3} bit ≤ 2.0（着色无信息量）");
        // 反向自证：单色表熵必须为 0（无信息量口径）。
        let mono = ColoringTable {
            cols: 4,
            rows: 4,
            domain: (0.0, 1.0, 0.0, 1.0),
            func: ColoringFunc::Identity,
            rgba: vec![[0.3, 0.4, 0.5, 1.0]; 16],
        };
        assert!(mono.hue_entropy_bits() < 1e-9, "单色表熵必须为 0");
    }

    /// 恒等映射的色相：绕原点一圈 → 色相环绕一圈（h 随角度线性）。
    #[test]
    fn identity_wraps_hue_around_origin() {
        let t = ColoringTable::build((-2.0, 2.0, -2.0, 2.0), 64, 64, ColoringFunc::Identity);
        let right = t.sample(1.5, 0.0);
        let up = t.sample(0.0, 1.5);
        let left = t.sample(-1.5, 0.0);
        let (hr, hu, hl) = (
            rgb_to_hue(right[0], right[1], right[2]),
            rgb_to_hue(up[0], up[1], up[2]),
            rgb_to_hue(left[0], left[1], left[2]),
        );
        // arg = 0 → h = 0.5；arg = π/2 → h = 0.75；arg = π → h = 1.0 ≡ 0.0。
        assert!((hr - 0.5).abs() < 0.03, "右侧色相 {hr:.3} 应 ≈ 0.5");
        assert!((hu - 0.75).abs() < 0.03, "上侧色相 {hu:.3} 应 ≈ 0.75");
        assert!(hl < 0.03 || hl > 0.97, "左侧色相 {hl:.3} 应 ≈ 0（绕回）");
    }

    /// 渲染：整块矩形被铺满（alpha=1 覆盖 100%），且 zoom 不重算表。
    #[test]
    fn render_fills_rect_and_zoom_keeps_table() {
        let t = small_table();
        let before = t.clone();
        let mut fb = Fbuf16F::new(120, 90);
        render_table(&mut fb, &t, (10.0, 10.0, 100.0, 70.0), 1.0, 1.0);
        assert_eq!(before, t, "渲染不得改表（推拉只在表上采样）");
        let mut covered = 0usize;
        for y in 10..80u32 {
            for x in 10..110u32 {
                if fb.get(x, y)[3] > 0.5 {
                    covered += 1;
                }
            }
        }
        assert_eq!(covered, 100 * 70, "矩形必须被完全铺满（实测 {covered}）");
        // zoom 改像素但不改表；两次渲染确定。
        let mut fb2 = Fbuf16F::new(120, 90);
        render_table(&mut fb2, &t, (10.0, 10.0, 100.0, 70.0), 1.4, 1.0);
        assert_ne!(fb.pixels, fb2.pixels, "zoom 须改像素");
        let mut fb3 = Fbuf16F::new(120, 90);
        render_table(&mut fb3, &t, (10.0, 10.0, 100.0, 70.0), 1.4, 1.0);
        assert_eq!(fb2.pixels, fb3.pixels, "同 zoom 两次渲染逐字节一致");
    }

    /// 非法输入不 panic：空表规格、反向域、NaN 域。
    #[test]
    fn degenerate_inputs_are_safe() {
        let t = ColoringTable::build((f64::NAN, 1.0, 0.0, 1.0), 0, 0, ColoringFunc::Identity);
        assert!(t.cols >= 1 && t.rows >= 1, "空规格须退化为 1×1");
        let _ = t.sample(f64::NAN, f64::INFINITY);
        let mut fb = Fbuf16F::new(8, 8);
        render_table(&mut fb, &t, (0.0, 0.0, 0.0, 0.0), f64::NAN, 1.0);
        // 反向域：re1 < re0 自动交换为有效区间。
        let t2 = ColoringTable::build((2.0, 1.0, 5.0, 0.0), 4, 4, ColoringFunc::Identity);
        assert!(t2.domain.1 > t2.domain.0 && t2.domain.3 > t2.domain.2);
    }
}
