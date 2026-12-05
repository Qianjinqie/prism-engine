//! 静态文本字体回退链（V3.3 · 修 ζ tofu）。
//!
//! 数学公式路径已走 `MathFonts` / `FontSet`，但 `Track::Static`、`Caption`、数值
//! HUD 等普通文本此前只查 `PrismSansSC`，ζ U+03B6 落入 `.notdef` 被画成带叉方框。
//! 本模块让普通文本也走统一回退链：
//!
//! 1. 调用方把正体字体（PrismSansSC Regular/Bold）放在链首 ⇒ 已覆盖字符逐位不变；
//! 2. 用户导入字体与内置 `PrismMathFallback` 补 ζ/θ/∑ 等数学/希腊字符；
//! 3. 程序化符号表仍是最后兜底。
//!
//! 关键约束：`GlyphPos` 只有 `gid`，无法表达「同一个 gid 来自哪个字体」。故本模块
//! 单独保存 `ResolvedGlyph` 序列，按 `GlyphPos.index` 取来源；缓存键也含槽位，
//! 防止不同字体重叠 gid 串缓存。

use std::collections::BTreeMap;

use prism_io::Fbuf16F;

use crate::cache::GlyphKey;
use crate::layout::{layout_text_resolved, GlyphPos, Layout, TextParams};
use crate::raster::{blit_glyph, GlyphBitmap};
use crate::ttf::Font;
use crate::{FontError, FontSet, GlyphOrigin, ResolvedGlyph};

/// 带来源的文本排版结果。
///
/// `resolved_by_char` 按原文本 `chars()` 索引；绘制时用 `GlyphPos.index` 回查，
/// 因此断行丢弃的行首空格不会造成错位。
#[derive(Debug, Clone)]
pub struct ResolvedTextLayout {
    /// 经典排版结果（坐标 / 行盒 / 基线）。
    pub layout: Layout,
    /// 每字符的解析结果（含来源槽位）。
    pub resolved_by_char: Vec<ResolvedGlyph>,
}

/// 按字体回退链排版普通文本。
///
/// `base` 只提供行高与基线度量（与旧单字体路径一致）；gid 与 advance 均来自
/// `fontset`，并按各自字体 upem 换算，避免不同 upem 的字体混排时尺寸漂移。
pub fn layout_text_with_fontset(
    fontset: &FontSet,
    base: &Font,
    text: &str,
    params: &TextParams,
) -> Result<ResolvedTextLayout, FontError> {
    let resolved: Vec<ResolvedGlyph> = fontset.resolve_text(text)?;
    let mut cursor: usize = 0usize;
    let layout: Layout = layout_text_resolved(base, text, params, |_ch| {
        let idx: usize = cursor;
        cursor = cursor.saturating_add(1);
        let rg: &ResolvedGlyph = &resolved[idx];
        let upem: f32 = fontset.units_per_em(rg).unwrap_or(1000) as f32;
        let adv: f32 = fontset.advance(rg).unwrap_or(0) as f32 * (params.font_size / upem);
        (rg.gid, adv)
    });
    Ok(ResolvedTextLayout { layout, resolved_by_char: resolved })
}

/// 字体回退链专用位图缓存。
///
/// 键 = `(槽位, gid, size_bits, flags)`：槽位 0 表示程序化符号表，
/// `Chain(i)` 映射为 `i+1`，避免不同字体的同号 gid 互相污染。
#[derive(Debug, Clone, Default)]
pub struct FontSetCache {
    map: BTreeMap<(u16, u16, u32, u32), GlyphBitmap>,
}

impl FontSetCache {
    /// 空缓存。
    pub fn new() -> Self {
        Self::default()
    }

    /// 缓存条目数（诊断 / 反证用）。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    fn slot_key(origin: GlyphOrigin) -> u16 {
        match origin {
            GlyphOrigin::Synthetic => 0,
            GlyphOrigin::Chain(i) => (i.min(u16::MAX as usize - 1) as u16).saturating_add(1),
        }
    }

    /// 取字形位图：命中返回缓存引用，未命中按来源字体渲染后入缓存。
    pub fn get_or_render(
        &mut self,
        fontset: &FontSet,
        rg: &ResolvedGlyph,
        size: f32,
        flags: u32,
    ) -> Result<&GlyphBitmap, FontError> {
        let key: (u16, u16, u32, u32) =
            (Self::slot_key(rg.origin), rg.gid, size.to_bits(), flags);
        if self.map.contains_key(&key) {
            return Ok(&self.map[&key]);
        }
        let bitmap: GlyphBitmap = fontset.render(rg, size)?;
        let bitmap: GlyphBitmap = if flags & 1 != 0 { bitmap.rotate_cw() } else { bitmap };
        self.map.insert(key, bitmap);
        Ok(&self.map[&key])
    }

    /// 只读判断是否已缓存（测试 / 诊断用）。
    pub fn contains(&self, rg: &ResolvedGlyph, size: f32, flags: u32) -> bool {
        self.map.contains_key(&(
            Self::slot_key(rg.origin),
            rg.gid,
            size.to_bits(),
            flags,
        ))
    }
}

/// 合成一段已解析字形（可传子集：逐字动画 / 打字机只画前 n 个字）。
pub fn draw_resolved_glyphs(
    fbuf: &mut Fbuf16F,
    fontset: &FontSet,
    cache: &mut FontSetCache,
    glyphs: &[GlyphPos],
    resolved_by_char: &[ResolvedGlyph],
    size: f32,
    color: [f32; 4],
    dx: f32,
    dy: f32,
) -> Result<(), FontError> {
    for g in glyphs {
        let rg: &ResolvedGlyph = resolved_by_char
            .get(g.index)
            .ok_or_else(|| FontError {
                code: "TEXT0001",
                problem: format!(
                    "字形索引 {} 越界（字符数 {}）",
                    g.index,
                    resolved_by_char.len()
                ),
                fix: "确保 draw_resolved_glyphs 的 glyphs 来自同一 ResolvedTextLayout".to_string(),
            })?;
        let bmp: &GlyphBitmap = cache.get_or_render(fontset, rg, size, 0)?;
        blit_glyph(fbuf, bmp, g.x + dx, g.y + dy, color);
    }
    Ok(())
}

/// 兼容诊断：旧 `GlyphCache::get_or_render` 的键只含 gid，本模块使用独立键。
/// 这里显式引用一次 `GlyphKey`，避免两处键结构无名无实地漂移。
#[allow(dead_code)]
fn _assert_key_layout(key: GlyphKey) -> u32 {
    key.size_bits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{font_regular, FontSet, FONT_MATH_FALLBACK};

    fn text_set() -> FontSet {
        let mut set = FontSet::new();
        set.push_bytes("PrismSansSC-Regular", crate::FONT_REGULAR.to_vec()).unwrap();
        set.push_bytes("<embedded:PrismMathFallback>", FONT_MATH_FALLBACK.to_vec()).unwrap();
        set
    }

    #[test]
    fn layout_resolves_zeta_into_math_fallback() {
        let set = text_set();
        let p = TextParams { font_size: 24.0, ..TextParams::default() };
        let out = layout_text_with_fontset(&set, &font_regular(), "黎曼 ζ 函数", &p).unwrap();
        let zeta = out.layout.glyphs.iter().find(|g| g.ch == 'ζ').expect("ζ 须排版");
        let rg = &out.resolved_by_char[zeta.index];
        assert_eq!(rg.origin, GlyphOrigin::Chain(1), "ζ 须落到内置数学兜底槽位");
        assert_ne!(rg.gid, 0, "ζ 不得是 .notdef");
    }

    #[test]
    fn pure_regular_chain_has_no_zeta() {
        let mut set = FontSet::new();
        set.push_bytes("PrismSansSC-Regular", crate::FONT_REGULAR.to_vec()).unwrap();
        assert!(set.resolve_glyph('ζ').is_err(), "正体字体单独不含 ζ（反证前提）");
    }
}
