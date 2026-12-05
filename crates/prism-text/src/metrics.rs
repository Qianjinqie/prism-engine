//! 字形墨迹度量（V3.3 · F2）：`InkBox` 与 gid → 墨迹盒。
//!
//! # 为什么需要（V3.2 的 R2 缺陷）
//! V3.2 的盒模型只有 **advance**（前进宽），没有 **ink**（真正被点亮的墨迹）。
//! 合成字形（[`crate::math_symbols`]）的 advance 由符号表给定、墨迹由轮廓给定，
//! 两者**互不相干**：`∫` 的 advance 480 units 而墨迹占 194–497 units，墨心天然
//! 偏右 ⇒ 所有以 `width * 0.5` 为轴的居中（大型算子上下限、分式分子分母、矩阵
//! 列内居中）对这类字形系统性偏心。
//!
//! 本模块提供**唯一**的墨迹度量入口：纯 bbox 计算（不栅格化，单字形 < 1 µs）。
//!
//! # 与光栅器的同源契约（`ink_box_matches_raster_bitmap`）
//! gid → 轮廓的解析链（字体优先 → 合成符号表）在本模块 [`glyph_outline`] 内**只写
//! 一次**，[`crate::raster::render_glyph`] 直接复用它并由 [`ink_box_of_outline`]
//! 给出设备窗口 ⇒ 度量与像素**结构上不可能分叉**（V3.2 的 R2 根因是两份数据）。
//!
//! # 坐标口径（设备方向）
//! - `left` / `right`：相对**笔位**的 x 偏移（x 向右为正，通常 `left` 可为负）；
//! - `top` / `bottom`：相对**基线**的 y 偏移（y **向下**为正 ⇒ 基线之上的字形
//!   `top < 0`）。
//!
//! 该口径与 [`crate::raster::GlyphBitmap`] 的 `left` / `top` 逐位一致。

use crate::math_symbols::outline_for_gid;
use crate::ttf::{Font, Outline};

/// 墨迹包围盒（相对笔位 / 基线；设备方向：x 右、y 向下为正）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkBox {
    /// 左缘（相对笔位，通常 ≤ 0）。
    pub left: f32,
    /// 上缘（相对基线，负 = 基线之上）。
    pub top: f32,
    /// 右缘。
    pub right: f32,
    /// 下缘（正 = 基线之下）。
    pub bottom: f32,
}

impl InkBox {
    /// 墨迹宽（px）。
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// 墨迹高（px）。
    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// 墨迹水平中心相对笔位的偏移（大型算子限位的居中基准）。
    pub fn center_x(&self) -> f32 {
        (self.left + self.right) * 0.5
    }

    /// 上伸量（y 向上为正，供限位间隙计算）。
    pub fn ink_ascent(&self) -> f32 {
        -self.top
    }

    /// 下伸量（y 向下为正）。
    pub fn ink_descent(&self) -> f32 {
        self.bottom
    }

    /// 空盒（宽高皆 0；调用方兜底用）。
    pub fn empty() -> Self {
        Self { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }
    }
}

/// gid → 轮廓（**唯一**解析链：字体轮廓优先，空/越界 gid 回退合成符号表）。
///
/// [`crate::raster::render_glyph`] 与 [`ink_box`] 共用本函数，因此两者的
/// 「这个 gid 到底画什么」永远一致（V3.3 R2 修复的结构保证）。
pub(crate) fn glyph_outline(font: &Font, gid: u16) -> Option<Outline> {
    match font.outline(gid) {
        Ok(o) if !o.contours.is_empty() => Some(o),
        // 字体无此字形（cmap 缺失的希腊/数学符号）→ 程序化符号表。
        _ => outline_for_gid(gid),
    }
}

/// 轮廓 → 墨迹盒（已乘缩放；空轮廓 → `None`）。
///
/// `upem` 为轮廓所在的 em 框单位数（真实字形取 `font.units_per_em()`，合成
/// 字形取 [`crate::math_symbols::MATH_UNITS_PER_EM`]）；`px_size` 为字号。
///
/// 非有限 / 非正字号 → `None`（与 `render_glyph` 的拒绝口径一致）。
pub(crate) fn ink_box_of_outline(outline: &Outline, upem: u16, px_size: f32) -> Option<InkBox> {
    if !(px_size > 0.0) || !px_size.is_finite() || upem == 0 {
        return None;
    }
    if outline.contours.is_empty() {
        return None;
    }
    let scale: f32 = px_size / upem as f32;
    let mut x_min: f32 = f32::INFINITY;
    let mut x_max: f32 = f32::NEG_INFINITY;
    let mut y_min: f32 = f32::INFINITY;
    let mut y_max: f32 = f32::NEG_INFINITY;
    for ring in &outline.contours {
        for p in ring {
            // 与 V3.2 的 `render_glyph` bbox 循环逐字相同（不做 NaN 过滤：
            // NaN 会传播到 min/max，随后被下方有限性检查整体拒绝，语义
            // 与「窗口宽 0 ⇒ 空位图」一致）。
            x_min = x_min.min(p.x);
            x_max = x_max.max(p.x);
            y_min = y_min.min(p.y);
            y_max = y_max.max(p.y);
        }
    }
    if !(x_min.is_finite() && x_max.is_finite() && y_min.is_finite() && y_max.is_finite()) {
        return None;
    }
    // 字体单位 y 向上 → 设备 y 向下：top = −y_max·scale、bottom = −y_min·scale。
    Some(InkBox {
        left: x_min * scale,
        top: -(y_max * scale),
        right: x_max * scale,
        bottom: -(y_min * scale),
    })
}

/// gid + 字号 → 墨迹盒（gid 解析顺序与 [`crate::raster::render_glyph`] 完全一致）。
pub fn ink_box(font: &Font, gid: u16, px_size: f32) -> Option<InkBox> {
    if !(px_size > 0.0) || !px_size.is_finite() {
        return None;
    }
    let outline: Outline = glyph_outline(font, gid)?;
    // 合成字形以 1000 upem 定义（符号表口径），真实字形走字体 upem。
    let upem: u16 = if gid >= crate::math_symbols::MATH_GID_BASE {
        crate::math_symbols::MATH_UNITS_PER_EM
    } else {
        font.units_per_em()
    };
    ink_box_of_outline(&outline, upem, px_size)
}

/// 字符 + 字号 → 墨迹盒（gid 解析与排版同源：cmap 优先 → 合成表）。
pub fn ink_box_of_char(font: &Font, ch: char, px_size: f32) -> Option<InkBox> {
    let gid: u16 = font
        .glyph_index(ch)
        .or_else(|| crate::math_symbols::fallback_gid(ch))
        .unwrap_or(0);
    ink_box(font, gid, px_size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_regular;
    use crate::raster::render_glyph;

    /// 度量与位图窗口必须逐像素一致（V3.3 R2 的结构性交叉断言）。
    #[test]
    fn ink_box_matches_raster_bitmap() {
        let f = font_regular();
        for ch in ['∑', '∫', '∏', '∞', 'x', '1', '=', '中', 'g'] {
            let gid: u16 = f
                .glyph_index(ch)
                .or_else(|| crate::math_symbols::fallback_gid(ch))
                .unwrap_or(0);
            let b: InkBox = ink_box(&f, gid, 48.0).unwrap_or_else(|| panic!("{ch} 必须有墨迹盒"));
            let bmp = render_glyph(&f, gid, 48.0);
            assert!(!bmp.is_empty(), "{ch} 位图非空");
            assert!(
                (b.left.floor() as i32 - bmp.left).abs() <= 1,
                "{ch} 左缘分叉：ink={} raster={}",
                b.left,
                bmp.left
            );
            assert!(
                (b.right.ceil() as i32 - (bmp.left + bmp.width as i32)).abs() <= 1,
                "{ch} 右缘分叉：ink={} raster={}",
                b.right,
                bmp.left + bmp.width as i32
            );
            assert!(
                (b.top.floor() as i32 - bmp.top).abs() <= 1,
                "{ch} 上缘分叉：ink={} raster={}",
                b.top,
                bmp.top
            );
            assert!(
                (b.bottom.ceil() as i32 - (bmp.top + bmp.height as i32)).abs() <= 1,
                "{ch} 下缘分叉：ink={} raster={}",
                b.bottom,
                bmp.top + bmp.height as i32
            );
        }
    }

    /// 空 / 非法输入 → `None`（不 panic，与 render_glyph 拒绝口径一致）。
    #[test]
    fn ink_box_rejects_invalid() {
        let f = font_regular();
        assert!(ink_box(&f, 0, 0.0).is_none(), "零字号无墨迹");
        assert!(ink_box(&f, 0, -3.0).is_none(), "负字号无墨迹");
        assert!(ink_box(&f, 0, f32::NAN).is_none(), "NaN 字号无墨迹");
        assert!(ink_box_of_char(&f, 'x', f32::INFINITY).is_none(), "Inf 字号无墨迹");
    }

    /// 墨心与 advance 中心可区分（证明 ink ≠ advance，这正是 R2 的成因）。
    #[test]
    fn ink_center_differs_from_advance_center_for_integral() {
        let f = font_regular();
        let ink: InkBox = ink_box_of_char(&f, '∫', 24.0).expect("∫ 墨迹盒");
        let gid: u16 = crate::math_symbols::fallback_gid('∫').expect("合成 gid");
        let adv: f32 = crate::math_symbols::advance_for_gid(gid).unwrap_or(0) as f32 / 1000.0 * 24.0;
        assert!(
            (ink.center_x() - adv * 0.5).abs() > 1.0,
            "∫ 的墨心须显著偏离 advance 中心（ink={} adv_center={}）",
            ink.center_x(),
            adv * 0.5
        );
    }
}
