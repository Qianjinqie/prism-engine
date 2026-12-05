//! 数学字体系统（V3.3 · 用户拍板方案）：**运行时字体资产**，换字体不重编译。
//!
//! # 三层优先级（高 → 低）
//! 1. 用户导入字体（[`discover_user_fonts`] 扫两级目录）；
//! 2. 内置 OFL 兜底（[`FONT_MATH_FALLBACK`，PrismMathFallback，来自 Noto Sans Math]）；
//! 3. 手绘残余（[`crate::math_symbols`] 程序化符号表——最后兜底，历史资产保留）。
//!
//! 优先级 1/2 由 [`FontSet`] 的回退链承载（槽位顺序 = 优先级），优先级 3 是
//! `FontSet` 末端既有的 `Synthetic` 解析。故本模块不重复造链，只负责：
//! - 目录发现（每次渲染扫描，替换文件即生效）；
//! - 内嵌兜底字体装载；
//! - 斜体码位映射（严格 LaTeX 规则，查表，不剪切变换）；
//! - 大算子 display 变体（LM Math MATH 表提取的专用字形，按尺寸选择）。
//!
//! # 两级目录
//! - 项目级 `<workspace>/.prism/fonts/*.ttf`（优先）；
//! - 用户级 `$HOME/.prism/fonts/*.ttf`（兜底）。
//!
//! 扫描按文件名字节序排序（确定性；不用 HashMap）。两级都扫到时**项目级在前**。
//! 目录不存在 / 无 ttf 均属正常（降级内置），不报错。
//!
//! # 合规
//! 内置兜底是 SIL OFL 1.1 的 Noto Sans Math 子集；LM Math（LPPL）**绝不进仓库**，
//! 由用户脚本 `tools/setup_math_font.sh` 自取。详见 `THIRD-PARTY-NOTICES.md`。

use std::path::PathBuf;

use crate::math_symbols::{advance_for_gid, fallback_gid, MATH_GID_BASE, MATH_UNITS_PER_EM};
use crate::metrics::InkBox;
use crate::raster::{render_glyph, GlyphBitmap};
use crate::ttf::Font;
use crate::{FontSet, GlyphOrigin, ResolvedGlyph, FONT_MATH_FALLBACK};

/// 项目级字体目录相对 workspace 根的路径。
pub const PROJECT_FONT_DIR: &str = ".prism/fonts";
/// 用户级字体目录相对 `$HOME` 的路径。
pub const USER_FONT_DIR: &str = ".prism/fonts";
/// 内置兜底字体标签（溯源诊断用）。
pub const FALLBACK_LABEL: &str = "<embedded:PrismMathFallback>";

/// 目录发现结果：两级目录下的全部 `.ttf`（项目级在前，各自按字节序）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FontDirs {
    /// 项目级目录解析到的绝对路径。
    pub project: PathBuf,
    /// 用户级目录解析到的绝对路径。
    pub user: PathBuf,
    /// 发现的字体文件（项目级在前）。
    pub files: Vec<PathBuf>,
}

/// 定位 workspace 根：优先 `CARGO_MANIFEST_DIR` 上溯两级（`crates/prism-text` → 根），
/// 失败时用当前工作目录。纯路径运算，不访问文件系统。
fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // manifest = <root>/crates/prism-text → 上溯两次即 <root>
    manifest
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}

/// 收集单个目录下所有 `.ttf`（**不递归**；只读文件名，按 OsStr 字节序排序）。
fn scan_dir(dir: &PathBuf, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return, // 目录不存在 / 不可读：降级，不报错
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("ttf"))
        })
        .collect();
    found.sort(); // PathBuf 的 Ord = OsStr 字节序（确定性，无哈希）
    out.extend(found);
}

/// 扫描两级目录，返回发现结果（**每次调用都重新扫描**，替换文件即生效）。
///
/// 不校验字节是否可解析——[`build_font_set`] 装载时才校验，坏字体跳过并继续
/// 下级（不因一个坏文件拖垮整条链）。
pub fn discover_user_fonts() -> FontDirs {
    let project = workspace_root().join(PROJECT_FONT_DIR);
    let user = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(USER_FONT_DIR);
    let mut files = Vec::new();
    scan_dir(&project, &mut files);
    scan_dir(&user, &mut files);
    FontDirs { project, user, files }
}

/// 构建三层字体集：用户字体（两级顺序）→ 内置 OFL 兜底 → 手绘残余（FontSet 末端）。
///
/// 坏字节字体**跳过**（装载期 T008 不致命），保证「一个坏文件不拖垮渲染」。
/// 内置兜底装载失败属于编程错误（资产随 crate 编译期校验），返回错误。
pub fn build_font_set(dirs: &FontDirs) -> Result<FontSet, crate::ttf::FontError> {
    let mut set = FontSet::new();
    for path in &dirs.files {
        // 跳过坏字体：继续下一级，不让单个损坏文件破坏整条链。
        let _ = set.push_file(path.to_string_lossy().as_ref());
    }
    set.push_bytes(FALLBACK_LABEL, FONT_MATH_FALLBACK.to_vec())?;
    Ok(set)
}

/// 便捷入口：扫描 + 构建（渲染热路径每次渲染调一次，非每帧）。
pub fn discover_font_set() -> Result<FontSet, crate::ttf::FontError> {
    build_font_set(&discover_user_fonts())
}

/// 仅内置兜底的字体集（无用户字体；反证断言「删内置即红」用不到本函数，
/// 但要验证「用户目录为空时降级内置」时使用）。
pub fn embedded_only_set() -> Result<FontSet, crate::ttf::FontError> {
    let mut set = FontSet::new();
    set.push_bytes(FALLBACK_LABEL, FONT_MATH_FALLBACK.to_vec())?;
    Ok(set)
}

// ---------------------------------------------------------------------------
// 统一解析上下文：单字体（兼容旧 API） / 多字体回退链（新路径）
// ---------------------------------------------------------------------------

/// 排版/渲染的字体来源：兼容旧 `&Font` 签名与新的多字体回退链。
///
/// - [`Single`](MathFonts::Single)：旧 `layout_math(&Font, ...)` 内部包成的单元素
///   FontSet 语义（槽位 0），行为与 V3.2 逐字节一致；
/// - [`Set`](MathFonts::Set)：三层优先级的真实回退链，走 `FontSet::resolve_glyph`。
#[derive(Debug, Clone, Copy)]
pub enum MathFonts<'a> {
    /// 单字体（旧 API 兼容）。
    Single(&'a Font<'a>),
    /// 多字体回退链。
    Set(&'a FontSet),
}

/// 解析后的字形来源信息（排版层据此取轮廓 / 步进 / 墨迹）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphSource {
    /// 字形 id。
    pub gid: u16,
    /// 来源（槽位索引 / 手绘合成）。
    pub origin: GlyphOrigin,
}

impl<'a> MathFonts<'a> {
    /// 解析字符 → 字形 + 来源（**统一回退链入口**）。
    ///
    /// `Set` 分支直接走 [`FontSet::resolve_glyph`]（T009 全缺失报错）；`Single`
    /// 分支等价单元素链：cmap 命中 → `Chain(0)`，否则符号表 → `Synthetic`。
    /// 缺字不 panic：`Set` 的 T009 由调用方捕获并降级（引擎永不静默 tofu 的
    /// 边界在 `FontSet` 层；排版层对整条公式做原子降级）。
    pub fn resolve(&self, ch: char) -> Result<GlyphSource, crate::ttf::FontError> {
        match self {
            MathFonts::Single(font) => {
                if let Some(gid) = font.glyph_index(ch).filter(|g| *g != 0) {
                    Ok(GlyphSource { gid, origin: GlyphOrigin::Chain(0) })
                } else if let Some(gid) = fallback_gid(ch) {
                    Ok(GlyphSource { gid, origin: GlyphOrigin::Synthetic })
                } else {
                    Err(crate::math_symbols::missing_codepoint_error(&[ch], &["<single:legacy>"]))
                }
            }
            MathFonts::Set(set) => {
                let rg: ResolvedGlyph = set.resolve_glyph(ch)?;
                Ok(GlyphSource { gid: rg.gid, origin: rg.origin })
            }
        }
    }

    /// 无错误解析（排版热路径用）：缺字降级为合成兜底或 gid 0，不 panic。
    pub fn resolve_or_fallback(&self, ch: char) -> GlyphSource {
        self.resolve(ch).unwrap_or_else(|_| GlyphSource {
            gid: fallback_gid(ch).unwrap_or(0),
            origin: GlyphOrigin::Synthetic,
        })
    }

    /// 来源字体（仅 `Chain(i)`）的 em 框单位数。
    pub fn units_per_em(&self, src: &GlyphSource) -> u16 {
        match (self, src.origin) {
            (MathFonts::Single(font), GlyphOrigin::Chain(0)) => font.units_per_em(),
            (MathFonts::Set(set), GlyphOrigin::Chain(i)) => {
                set.font(i).map(|f| f.units_per_em()).unwrap_or(MATH_UNITS_PER_EM)
            }
            _ => MATH_UNITS_PER_EM, // 合成字形按符号表基准 1000
        }
    }

    /// 来源字形的步进宽（字体单位）：真实字形走 hmtx，合成走符号表。
    pub fn advance_units(&self, src: &GlyphSource) -> u16 {
        if src.gid >= MATH_GID_BASE {
            return advance_for_gid(src.gid).unwrap_or(0);
        }
        match (self, src.origin) {
            (MathFonts::Single(font), GlyphOrigin::Chain(0)) => font.advance(src.gid),
            (MathFonts::Set(set), GlyphOrigin::Chain(i)) => {
                set.font(i).map(|f| f.advance(src.gid)).unwrap_or(0)
            }
            _ => advance_for_gid(src.gid).unwrap_or(0),
        }
    }

    /// 来源字形 + 字号 → 步进宽（px，按**各自字体** upem 换算）。
    pub fn advance_px(&self, src: &GlyphSource, size: f32) -> f32 {
        let upem = self.units_per_em(src) as f32;
        if upem == 0.0 { return 0.0; }
        self.advance_units(src) as f32 * (size / upem)
    }

    /// 来源字形 + 字号 → 墨迹盒（按**各自字体**轮廓 / upem）。
    pub fn ink_box(&self, src: &GlyphSource, size: f32) -> Option<InkBox> {
        if !(size > 0.0) || !size.is_finite() {
            return None;
        }
        let outline = match (self, src.origin) {
            (MathFonts::Single(font), GlyphOrigin::Chain(0)) => font.outline(src.gid).ok(),
            (MathFonts::Set(set), GlyphOrigin::Chain(i)) => {
                set.font(i).ok().and_then(|f| f.outline(src.gid).ok())
            }
            _ => crate::math_symbols::outline_for_gid(src.gid),
        };
        let outline = outline.filter(|o| !o.contours.is_empty())?;
        crate::metrics::ink_box_of_outline(&outline, self.units_per_em(src), size)
    }

    /// 来源字形 + 字号 → 覆盖率位图（按**各自字体**取轮廓）。
    ///
    /// `Single`/`Synthetic` 分支直接复用 [`render_glyph`]（逐字节同 V3.2）；
    /// `Set` 的真实字体分支用来源字体的 upem 走同一套光栅核心。
    pub fn render(&self, src: &GlyphSource, size: f32) -> GlyphBitmap {
        match (self, src.origin) {
            (MathFonts::Single(font), _) => render_glyph(font, src.gid, size),
            (MathFonts::Set(set), GlyphOrigin::Chain(i)) => match set.font(i) {
                Ok(font) => render_glyph(&font, src.gid, size),
                Err(_) => GlyphBitmap::empty(),
            },
            (MathFonts::Set(_), GlyphOrigin::Synthetic) => {
                // 合成字形以内置 Regular 的 upem=1000 为基准（与历史管线一致）。
                render_glyph(&crate::font_regular(), src.gid, size)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 斜体码位映射（严格 LaTeX 规则；查表，不给渲染器加剪切变换）
// ---------------------------------------------------------------------------

/// 把「本应斜体」的字符映射到数学斜体码位（若字体有则命中，无则回退原字形）。
///
/// 规则（严格 LaTeX）：
/// - 变量 `s/x/n`（拉丁小写/大写）→ 斜体段 U+1D44E.. / U+1D400..；
/// - 数字 `0-9` → **正体**（返回 `None`）；
/// - 函数名 `sin/log/arg/max` → **正体**（调用方按 `GlyphRole::UprightOperator`
///   区分，本函数对这类角色恒返回 `None`）；
/// - 小写希腊 `α/ζ` → 斜体段 U+1D6FC..；
/// - 大写希腊 `Γ/Δ` → **正体**（返回 `None`）。
///
/// 返回 `None` = 保持原码位（正体 / 不映射）。
pub fn italic_codepoint(ch: char) -> Option<char> {
    let cp = ch as u32;
    // 拉丁小写 a-z → MATHEMATICAL ITALIC SMALL a-z (U+1D44E..U+1D467)
    if ('a'..='z').contains(&ch) {
        return char::from_u32(0x1D44E + (cp - 'a' as u32));
    }
    // 拉丁大写 A-Z → MATHEMATICAL ITALIC CAPITAL A-Z (U+1D434..U+1D44D)
    if ('A'..='Z').contains(&ch) {
        return char::from_u32(0x1D434 + (cp - 'A' as u32));
    }
    // 小写希腊 α..ω（ excl. ς/ϖ 变体）→ MATHEMATICAL ITALIC SMALL GREEK (U+1D6FC..)
    // 标准希腊小写连续段 U+03B1..U+03C9 含 25 个（其间无缺），映射到 U+1D6FC..。
    if ('α'..='ω').contains(&ch) {
        return char::from_u32(0x1D6FC + (cp - 'α' as u32));
    }
    None
}

/// 内置兜底字体是否覆盖斜体码位（决定斜体是否真的生效）。
/// 内置子集含拉丁斜体（U+1D434/1D44E 段），**不含希腊斜体**（无 MATH 表）。
/// 故内置兜底下小写希腊斜体会回退正体 —— 这是可接受的降级（不退化成错误字形）。
pub fn italic_available(set: &FontSet, ch: char) -> bool {
    italic_codepoint(ch)
        .map(|ic| set.covering_slot(ic).is_some())
        .unwrap_or(false)
}

/// 排版层用的「斜体码位 + 覆盖检查」合一入口。
///
/// 只对多字体回退链（`MathFonts::Set`，即 V3.3 出片路径）生效；旧
/// `layout_math(&Font, …)` 单字体路径保持 V3.2 逐字节不变。字体链不覆盖
/// 斜体码位时返回 `None`，由调用方保持原码位（安全降级，不出 tofu）。
pub fn italic_codepoint_for(fonts: &MathFonts, ch: char) -> Option<char> {
    if !matches!(fonts, MathFonts::Set(_)) {
        return None;
    }
    let ic: char = italic_codepoint(ch)?;
    match fonts {
        MathFonts::Set(set) if set.covering_slot(ic).is_some() => Some(ic),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 大算子 display 变体（LM Math MATH 表提取；按尺寸选专用字形，非等比缩放）
// ---------------------------------------------------------------------------

/// 大算子 display 变体 gid（从 Latin Modern Math 的 MATH 表 vertical variants 提取）。
///
/// - `Σ` (summation)  : base 3060 → display 3074（adv 1401）
/// - `∫` (integral)   : base 3049 → display 3063（adv 2223）
/// - `∏` (product)    : base 3061 → display 3075（adv 1401）
///
/// 这些 gid 只在 **用户装了 PrismMath（LM Math 转换体）** 时有效；内置兜底
/// 没有 MATH 表也没有这些专用字形，排版层自动降级为等比缩放（现有路径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayVariant {
    /// 基础字形码位。
    pub ch: char,
    /// 基础 gid（LM Math）。
    pub base_gid: u16,
    /// display 变体 gid（LM Math）。
    pub display_gid: u16,
}

/// LM Math 三算子的 display 变体表（顺序固定：Σ、∫、∏）。
pub const LM_DISPLAY_VARIANTS: &[DisplayVariant] = &[
    DisplayVariant { ch: '∑', base_gid: 3060, display_gid: 3074 },
    DisplayVariant { ch: 'Σ', base_gid: 3060, display_gid: 3074 },
    DisplayVariant { ch: '∫', base_gid: 3049, display_gid: 3063 },
    DisplayVariant { ch: '∏', base_gid: 3061, display_gid: 3075 },
];

/// 查询字符的 display 变体 gid（仅当字形来自用户字体且 gid 与 LM base 一致时）。
///
/// `set` 的解析结果 `resolved.gid` 与 `base_gid` 相等 ⇒ 命中，返回专用 gid；
/// 否则（内置兜底 / 其他字体 / 手绘合成）→ `None`，排版层走等比缩放。
pub fn display_variant_gid(set: &FontSet, ch: char, resolved_gid: u16) -> Option<u16> {
    // 先确认来自链上字体而非合成（合成字形无 LM 变体）。
    let rg = set.resolve_glyph(ch).ok()?;
    if !matches!(rg.origin, crate::GlyphOrigin::Chain(_)) {
        return None;
    }
    for v in LM_DISPLAY_VARIANTS {
        if v.ch == ch && resolved_gid == v.base_gid {
            // 变体 gid 必须在该字体字形表内（防越界）。
            if let crate::GlyphOrigin::Chain(i) = rg.origin {
                if set.font(i).is_ok_and(|f| (v.display_gid as u32) < f.num_glyphs()) {
                    return Some(v.display_gid);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italic_codepoint_follows_latex_rules() {
        // 变量斜。
        assert_eq!(italic_codepoint('x'), char::from_u32(0x1D44E + ('x' as u32 - 'a' as u32)));
        assert_eq!(italic_codepoint('S'), char::from_u32(0x1D434 + ('S' as u32 - 'A' as u32)));
        assert_eq!(italic_codepoint('ζ'), char::from_u32(0x1D6FC + ('ζ' as u32 - 'α' as u32)));
        // 数字 / 大写希腊正体。
        assert_eq!(italic_codepoint('2'), None);
        assert_eq!(italic_codepoint('Γ'), None);
        assert_eq!(italic_codepoint('Δ'), None);
        // 正体函数名（逐字符映射层不处理整词；调用方按角色分流）。
        assert!(italic_codepoint('s').is_some(), "'s' 作变量时斜体（函数名由角色层拦截）");
    }

    #[test]
    fn embedded_set_covers_greek_but_not_greek_italic() {
        let set = embedded_only_set().expect("内置兜底字体须可装载");
        for ch in ['∑', '∫', '∏', 'ζ', 'η', 'x', 'n'] {
            assert!(set.covering_slot(ch).is_some(), "内置须覆盖 {ch}");
        }
        // 拉丁斜体命中，希腊斜体不命中（降级正体，不出错误字形）。
        assert!(italic_available(&set, 'x'), "内置须含拉丁斜体段");
        assert!(!italic_available(&set, 'ζ'), "内置无希腊斜体段（降级正体）");
    }

    #[test]
    fn display_variants_table_is_complete() {
        assert_eq!(LM_DISPLAY_VARIANTS.len(), 4);
        for v in LM_DISPLAY_VARIANTS {
            assert!(v.display_gid > v.base_gid, "{} 变体须是更大字形", v.ch);
        }
    }
}
