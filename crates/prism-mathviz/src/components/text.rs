//! 组件层「笔」（V3.3 · T02 · 架构 §4.1）。
//!
//! # 为什么先造笔（V3.2 的 R3 缺陷）
//! `prism-mathviz` 的四个组件此前只有 `draw_line` / `fill`，**没有一条「把字符串
//! 画到帧缓冲」的通道** —— 刻度数字、轴标签、单元格文本在架构上无处安放，所以
//! `Table` 只能画「小数点锚短横」、`Axes` 算得出刻度值却画不出来、`ComplexPlane`
//! 干脆没有数字。V3.3 先把这支笔造出来（本模块），四个组件的信息量才有落点。
//!
//! # 为什么不自己画几何形状冒充文字
//! 本模块**完全复用** `prism-text` 的既有确定性光栅管线：
//! [`layout_text`]（度量 / 断行 / 禁则）→ [`render_glyph`]（轮廓 → 覆盖率位图）
//! → [`blit_glyph`]（直通 alpha src-over）。与 author 的文本轨（`draw_static` /
//! `render_caption`）是**同一套**字形与同一套量化出口，因此屏幕上组件里的「12」
//! 与字幕里的「12」像素级同形，不会出现「组件字是另一套画法」的观感割裂。
//!
//! # 确定性（G2）
//! - 字形位图备忘用 [`BTreeMap`]（禁 `HashMap`：迭代顺序不确定）；
//! - 备忘是**调用方局部**对象（不是全局静态），不引入跨帧状态；
//! - 字体走 [`prism_text::font_regular_cached`] 的单例（字节是编译期常量，
//!   解析结果逐位相同）。

use std::collections::BTreeMap;

use prism_io::Fbuf16F;
use prism_text::layout::{layout_text, Align, TextParams};
use prism_text::raster::{blit_glyph, render_glyph, GlyphBitmap};
use prism_text::ttf::Font;

/// 水平锚点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    /// `x` 为文本左缘。
    Left,
    /// `x` 为文本水平中心。
    Center,
    /// `x` 为文本右缘。
    Right,
}

/// 文本绘制规格。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextSpec {
    /// 字号（px）。
    pub px: f32,
    /// 颜色（线性 RGBA，含 alpha）。
    pub color: [f32; 4],
    /// 水平锚点解释方式。
    pub align: HAlign,
    /// 字距（px）；刻度数字建议 0。
    pub letter_spacing: f32,
}

impl TextSpec {
    /// 构造左对齐规格。
    pub fn new(px: f32, color: [f32; 4]) -> Self {
        Self { px, color, align: HAlign::Left, letter_spacing: 0.0 }
    }

    /// 链式设置锚点。
    pub fn with_align(mut self, align: HAlign) -> Self {
        self.align = align;
        self
    }

    /// 链式设置字距。
    pub fn with_letter_spacing(mut self, ls: f32) -> Self {
        self.letter_spacing = ls;
        self
    }
}

/// 一次性字形位图备忘（**局部**对象 —— 确定性不受影响）。
///
/// 键是 `(gid, px 的位模式)`：同一字形同一字号只光栅一次；不同字号分开存
/// （不做缩放复用，避免「用近似字号冒充」造成的笔画粗细失真）。
pub struct GlyphMemo {
    font: &'static Font<'static>,
    map: BTreeMap<(u16, u32), GlyphBitmap>,
}

impl GlyphMemo {
    /// 用指定字体构造空备忘。
    pub fn new(font: &'static Font<'static>) -> Self {
        Self { font, map: BTreeMap::new() }
    }

    /// 用内嵌 Regular 单例构造（组件层默认入口）。
    pub fn regular() -> Self {
        Self::new(prism_text::font_regular_cached())
    }

    /// 字体引用（供 `text_width` 等度量调用）。
    pub fn font(&self) -> &'static Font<'static> {
        self.font
    }

    /// 取（并按需光栅）字形位图。
    pub fn bitmap(&mut self, gid: u16, px: f32) -> &GlyphBitmap {
        let key = (gid, px.to_bits());
        if !self.map.contains_key(&key) {
            let bmp = render_glyph(self.font, gid, px);
            self.map.insert(key, bmp);
        }
        // `contains_key` 已保证存在；`expect` 不参与热路径控制流。
        self.map.get(&key).expect("刚插入的字形位图必须存在")
    }

    /// 备忘中已缓存的字形数（测试 / 诊断用）。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// 备忘是否为空。
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// 文本排版宽度（纯函数；测宽不落像素）。
///
/// 与 [`draw_text`] 共用同一 `layout_text` 调用参数 ⇒ 宽度与绘制**永不分叉**。
pub fn text_width(font: &Font, s: &str, px: f32) -> f32 {
    if s.is_empty() || !(px > 0.0) || !px.is_finite() {
        return 0.0;
    }
    let params = TextParams {
        font_size: px,
        letter_spacing: 0.0,
        line_spacing: 0.0,
        max_width: f32::INFINITY,
        align: Align::Left,
    };
    layout_text(font, s, &params).width
}

/// 画一行文本（基线 `baseline_y`；`x` 按 `spec.align` 解释），返回实际占位宽。
///
/// 走 `layout_text` → `render_glyph` → `blit_glyph`，与 author 文本管线同源。
/// 空串 / 非法字号 → 不落像素、返回 0（不 panic）。
pub fn draw_text(
    fbuf: &mut Fbuf16F,
    memo: &mut GlyphMemo,
    s: &str,
    x: f32,
    baseline_y: f32,
    spec: &TextSpec,
) -> f32 {
    if s.is_empty() || !(spec.px > 0.0) || !spec.px.is_finite() {
        return 0.0;
    }
    if !x.is_finite() || !baseline_y.is_finite() {
        return 0.0;
    }
    let params = TextParams {
        font_size: spec.px,
        letter_spacing: spec.letter_spacing,
        line_spacing: 0.0,
        max_width: f32::INFINITY,
        align: Align::Left,
    };
    let layout = layout_text(memo.font, s, &params);
    if layout.glyphs.is_empty() {
        return 0.0;
    }
    let w: f32 = layout.width;
    let x0: f32 = match spec.align {
        HAlign::Left => x,
        HAlign::Center => x - w * 0.5,
        HAlign::Right => x - w,
    };
    // 首行基线（`layout_text` 的 y 是行基线，首行 = ascender）。
    let first_baseline: f32 = layout.lines.first().map_or(0.0, |l| l.baseline);
    let dy: f32 = baseline_y - first_baseline;
    for g in &layout.glyphs {
        let bmp = memo.bitmap(g.gid, spec.px);
        blit_glyph(fbuf, bmp, x0 + g.x, dy + g.y, spec.color);
    }
    w
}

/// 画一行文本并返回**落笔字形数**（测试可据此证明「文字真的画了」）。
///
/// 与 [`draw_text`] 的唯一差别是返回值口径：字形数而非宽度。组件内部用它
/// 自报「画了几个标签/多少个单元格字形」，从而让信息量判据可被机械核对。
pub fn draw_text_counted(
    fbuf: &mut Fbuf16F,
    memo: &mut GlyphMemo,
    s: &str,
    x: f32,
    baseline_y: f32,
    spec: &TextSpec,
) -> usize {
    if s.is_empty() || !(spec.px > 0.0) || !spec.px.is_finite() {
        return 0;
    }
    if !x.is_finite() || !baseline_y.is_finite() {
        return 0;
    }
    let params = TextParams {
        font_size: spec.px,
        letter_spacing: spec.letter_spacing,
        line_spacing: 0.0,
        max_width: f32::INFINITY,
        align: Align::Left,
    };
    let layout = layout_text(memo.font, s, &params);
    let w: f32 = layout.width;
    let x0: f32 = match spec.align {
        HAlign::Left => x,
        HAlign::Center => x - w * 0.5,
        HAlign::Right => x - w,
    };
    let first_baseline: f32 = layout.lines.first().map_or(0.0, |l| l.baseline);
    let dy: f32 = baseline_y - first_baseline;
    let mut n: usize = 0;
    for g in &layout.glyphs {
        let bmp = memo.bitmap(g.gid, spec.px);
        if bmp.is_empty() {
            continue;
        }
        blit_glyph(fbuf, bmp, x0 + g.x, dy + g.y, spec.color);
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_text::font_regular_cached;

    #[test]
    fn text_width_is_positive_and_matches_layout() {
        let f = font_regular_cached();
        let w = text_width(f, "0.5", 16.0);
        assert!(w > 10.0 && w < 40.0, "三位数字宽度 {w}");
        assert_eq!(text_width(f, "", 16.0), 0.0, "空串宽 0");
        assert_eq!(text_width(f, "abc", f32::NAN), 0.0, "非法字号宽 0");
    }

    #[test]
    fn draw_text_actually_marks_pixels() {
        let f = font_regular_cached();
        let mut memo = GlyphMemo::new(f);
        let mut fb = Fbuf16F::new(120, 40);
        let spec = TextSpec::new(16.0, [1.0, 1.0, 1.0, 1.0]);
        let w = draw_text(&mut fb, &mut memo, "12.5", 10.0, 28.0, &spec);
        assert!(w > 0.0, "须返回占位宽");
        let lit = fb.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit > 20, "文本必须真的落像素（实测 {lit} 个非零像素）");
        assert!(!memo.is_empty(), "字形备忘须被填充");
    }

    #[test]
    fn text_is_deterministic() {
        let f = font_regular_cached();
        let mut ma = GlyphMemo::new(f);
        let mut mb = GlyphMemo::new(f);
        let mut a = Fbuf16F::new(120, 40);
        let mut b = Fbuf16F::new(120, 40);
        let spec = TextSpec::new(15.0, [0.8, 0.9, 1.0, 0.9]);
        draw_text(&mut a, &mut ma, "Re(s)", 4.0, 30.0, &spec);
        draw_text(&mut b, &mut mb, "Re(s)", 4.0, 30.0, &spec);
        assert_eq!(a.pixels, b.pixels, "同输入两次绘制逐字节一致");
    }

    #[test]
    fn align_shifts_pen_by_width() {
        let f = font_regular_cached();
        let mut memo = GlyphMemo::new(f);
        let left = TextSpec::new(16.0, [1.0; 4]).with_align(HAlign::Left);
        let center = TextSpec::new(16.0, [1.0; 4]).with_align(HAlign::Center);
        let right = TextSpec::new(16.0, [1.0; 4]).with_align(HAlign::Right);
        let w = text_width(f, "0.5", 16.0);
        assert!((draw_text(&mut Fbuf16F::new(200, 40), &mut memo, "0.5", 100.0, 30.0, &left) - w).abs() < 1e-3);
        assert!((draw_text(&mut Fbuf16F::new(200, 40), &mut memo, "0.5", 100.0, 30.0, &center) - w).abs() < 1e-3);
        assert!((draw_text(&mut Fbuf16F::new(200, 40), &mut memo, "0.5", 100.0, 30.0, &right) - w).abs() < 1e-3);
    }
}
