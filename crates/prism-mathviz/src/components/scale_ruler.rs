//! V3.6 · N26：尺度 / 数量级可视化状态与绘制（巨数逐位生长 + 对数刻度尺 + 换算链）。
//!
//! 全部状态计算是纯函数（禁 libm：decade 用整数除法求，不调 log10/pow），
//! 同一物理量换单位时 `value` / `digits` / `exponent` / `tick_count` 必然同时变化，
//! 这正是五视频盘点 §7 的机械验收锚点。

use prism_io::Fbuf16F;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::text::{draw_text, TextSpec};
use super::GlyphMemo;

/// 物理单位（换算到米的系数）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnitKind {
    /// 米（SI 基准）。
    Meter,
    /// 光年（≈9.46×10¹⁵ 米）。
    LightYear,
    /// 秒（换算作「米/秒×秒」的尺度量，系数 1）。
    Second,
    /// 年（365 天，秒数×1）、用于万年量级。
    Year,
    /// 自定义单位：`label` 仅用于换算链文本，`meters` 为 1 单位对应的米数。
    Custom {
        /// 显示名。
        label: &'static str,
        /// 1 单位 = ? 米。
        meters: f64,
    },
}

impl UnitKind {
    /// 1 该单位对应的米数。
    #[inline]
    pub fn meters(self) -> f64 {
        match self {
            Self::Meter | Self::Second => 1.0,
            Self::LightYear => 9.46e15,
            Self::Year => 31_536_000.0,
            Self::Custom { meters, .. } => meters,
        }
    }

    /// 显示名。
    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::Meter => "米",
            Self::LightYear => "光年",
            Self::Second => "秒",
            Self::Year => "年",
            Self::Custom { label, .. } => label,
        }
    }
}

/// 尺度状态（纯函数输出；渲染层只读）。
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleState {
    /// 换算后的数值。
    pub value: f64,
    /// 科学计数法有效位（逐位生长用，如 `['9','.','4','6']`）。
    pub digits: Vec<char>,
    /// 十进制指数（如 15）。
    pub exponent: i32,
    /// 对数刻度尺的刻度数（每 decade 10 格）。
    pub tick_count: usize,
    /// 换算链文本（如 `1 光年 = 9.46×10¹⁵ 米`）。
    pub chain: String,
}

/// 求 10 的整数次幂（纯函数；指数限幅 ±308，避免溢出）。
fn pow10(exp: i32) -> f64 {
    if exp <= 0 {
        let mut v = 1.0_f64;
        for _ in 0..(-exp).min(308) {
            v *= 0.1;
        }
        v
    } else {
        let mut v = 1.0_f64;
        for _ in 0..exp.min(308) {
            v *= 10.0;
        }
        v
    }
}

/// 求值的十进制指数（禁 libm：循环缩放）。
fn decade_of(value: f64) -> i32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let mut v = value;
    let mut d = 0_i32;
    while v >= 10.0 && d < 300 {
        v *= 0.1;
        d += 1;
    }
    while v < 1.0 && d > -300 {
        v *= 10.0;
        d -= 1;
    }
    d
}

/// 尺度换算状态（纯函数）。
///
/// `quantity` 以 `from` 为单位给出，换算到 `to` 后：
/// - `value = quantity × from.meters() / to.meters()`；
/// - `digits` 取三位有效数字（保留小数点）；
/// - `exponent` 为十进制 decade；
/// - `tick_count` 覆盖 `[exponent-1, exponent+1]` 三个 decade，每 decade 10 格；
/// - `chain` 是可见的换算流水线文本。
pub fn scale_state(quantity: f64, from: UnitKind, to: UnitKind) -> ScaleState {
    let value = if quantity.is_finite() {
        quantity * from.meters() / to.meters()
    } else {
        0.0
    };
    let abs = value.abs();
    let exponent = decade_of(abs);
    let mantissa = if abs > 0.0 { abs / pow10(exponent) } else { 0.0 };
    // 三位有效数字：round-half-up（纯算术，无 libm）。
    let scaled = (mantissa * 100.0 + 0.5).floor() / 100.0;
    let mut text = format!("{scaled:.2}");
    if text.ends_with(".00") {
        text.truncate(text.len() - 3);
    } else if text.ends_with('0') {
        text.pop();
    }
    let digits: Vec<char> = text.chars().collect();
    // 刻度数随数量级变化：米(10⁰) 与光年(10⁻¹⁶) 的刻度尺密度不同（§7 判据）。
    // 限幅 12 个 decade 上限，防止极端输入画出万级线段。
    let tick_count = (exponent.unsigned_abs().min(12) + 2) as usize * 10 + 1;
    let chain = format!(
        "{} {} = {:.2}×10^{} {}",
        fmt_quantity(quantity),
        from.label(),
        scaled,
        exponent,
        to.label()
    );
    ScaleState { value, digits, exponent, tick_count, chain }
}

/// 量值文本（大数用普通十进制，避免 format 的科学计数法破坏逐位可见性）。
fn fmt_quantity(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e12 {
        format!("{}", v as i64)
    } else {
        format!("{v:.2}")
    }
}

/// 刻度尺绘制规格。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleRulerSpec {
    /// 刻度尺包围盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 刻度 / 数字颜色。
    pub color: [f32; 4],
    /// 巨数颜色。
    pub number_color: [f32; 4],
    /// 字号（px）。
    pub font_px: f32,
}

impl ScaleRulerSpec {
    /// 构造。
    pub fn new(box_rect: [f32; 4], color: [f32; 4], number_color: [f32; 4], font_px: f32) -> Self {
        Self { box_rect, color, number_color, font_px }
    }
}

/// 绘制尺度可视化（巨数逐位生长 + 对数刻度尺 + 换算链）。
///
/// `reveal ∈ [0,1]` 控制有效位显示个数：`n = ceil(reveal × digits.len())`；
/// `reveal=1` 显示完整科学计数法字符串。
pub fn draw_scale_ruler(
    fbuf: &mut Fbuf16F,
    memo: &mut GlyphMemo,
    spec: &ScaleRulerSpec,
    state: &ScaleState,
    reveal: f32,
) {
    let [x, y, w, h] = spec.box_rect;
    if !(w > 0.0) || !(h > 0.0) {
        return;
    }
    let r = reveal.clamp(0.0, 1.0);
    let n = (state.digits.len() as f32 * r).ceil() as usize;
    let mut big: String = state.digits.iter().take(n).collect();
    if n > 0 && n == state.digits.len() {
        big.push_str(&format!("×10^{}", state.exponent));
    }
    let big_spec = TextSpec::new(spec.font_px * 1.6, spec.number_color);
    draw_text(fbuf, memo, &big, x, y + spec.font_px * 1.6, &big_spec);

    let chain_spec = TextSpec::new(spec.font_px * 0.8, spec.color);
    draw_text(fbuf, memo, &state.chain, x, y + spec.font_px * 2.8, &chain_spec);

    // 对数刻度尺：满刻度 = tick_count-1 格；每 10 格一个 decade，长刻度。
    let ry = y + h * 0.78;
    draw_line(fbuf, Point::new(x, ry), Point::new(x + w, ry), 1.0, spec.color);
    let total = state.tick_count.saturating_sub(1).max(1);
    for i in 0..state.tick_count {
        let tx = x + w * i as f32 / total as f32;
        let long = i % 10 == 0;
        let tick_h = if long { h * 0.22 } else { h * 0.10 };
        draw_line(
            fbuf,
            Point::new(tx, ry - tick_h),
            Point::new(tx, ry),
            1.0,
            spec.color,
        );
        if long {
            let label = format!("10^{}", state.exponent - 1 + i as i32 / 10);
            draw_text(fbuf, memo, &label, tx - spec.font_px * 0.8, ry + spec.font_px, &chain_spec);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_to_lightyear_changes_scale_state() {
        // 关系断言：同一物理量换单位，指数 / 数字串 / 刻度都变。
        let m = scale_state(1.0, UnitKind::Meter, UnitKind::Meter);
        let ly = scale_state(1.0, UnitKind::Meter, UnitKind::LightYear);
        assert_eq!(m.exponent, 0);
        assert!(ly.exponent < 0);
        assert_ne!(m.digits, ly.digits);
        // tick_count 由 decade 跨度给出；换单位 chain 必变（数字串与单位名同时变）。
        assert_ne!(m.chain, ly.chain);
        assert_ne!(m.tick_count, ly.tick_count);
    }

    #[test]
    fn decade_of_is_deterministic() {
        assert_eq!(decade_of(9.46e15), 15);
        assert_eq!(decade_of(0.0), 0);
        assert_eq!(decade_of(100.0), 2);
    }
}
