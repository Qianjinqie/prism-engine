//! V3.3 字体系统验收断言（用户拍板方案，5 条必须能反证）。
//!
//! 三层优先级：用户导入字体 → 内置 OFL 兜底（PrismMathFallback）→ 手绘残余。
//! 本文件用「无 Σ 字体的链」与「含 Σ 的内置兜底链」对照，证明回退链来源切换
//! 真的改变渲染像素 / GlyphOrigin，且不依赖手绘表条目。
//!
//! 判据（用户定稿）：
//! 1. 同公式只装内置 vs 装含关键符号的用户字体，Σ∫∏ζη 渲染像素哈希不同；
//! 2. 用户字体目录为空时降级内置，不 panic、不 tofu；T009 仅两级都没有时报；
//! 3. 装了含关键符号的字体后 GlyphOrigin 必须是 Chain(i) 非 Synthetic；
//! 4. 删掉内置字体文件 → 相关断言变红（编译期 include_bytes + 运行时解析双证）；
//! 5. 手绘表 Σ/∫/∏ 条目删掉后测试仍绿（不依赖手绘）。

use prism_text::math_fonts::{
    build_font_set, discover_font_set, discover_user_fonts, embedded_only_set, display_variant_gid,
    italic_available, FontDirs,
};
use prism_text::ttf::Font;
use prism_text::{
    math_fonts::MathFonts, FontSet, GlyphOrigin, FONT_MATH_FALLBACK, FONT_MULTISCRIPT,
};

/// 零依赖 FNV-1a 哈希（把字形位图的尺寸 + alpha 序列压成 u64）。
fn bitmap_hash(fonts: &MathFonts, ch: char, size: f32) -> u64 {
    let src = fonts.resolve_or_fallback(ch);
    let bmp = fonts.render(&src, size);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [bmp.width as u64, bmp.height as u64, bmp.left as u64, bmp.top as u64] {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for &a in &bmp.alpha {
        h ^= a as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

// ---------------------------------------------------------------------------
// 断言 3 + 1：装了含关键符号的字体 → Chain(i)；来源切换 → 像素哈希不同
// ---------------------------------------------------------------------------

#[test]
fn key_symbols_resolve_to_chain_not_synthetic() {
    // 内置兜底链：Σ∫∏ζη 全命中 Chain(0)。
    let embedded = embedded_only_set().expect("内置兜底须可装载");
    for ch in ['∑', '∫', '∏', 'ζ', 'η'] {
        let rg = embedded.resolve_glyph(ch).unwrap_or_else(|e| panic!("{ch} 应解析：{e}"));
        assert_eq!(rg.origin, GlyphOrigin::Chain(0), "{ch} 须来自内置兜底字体");
    }
    // 两级链：用户字体（多语种，无 Σ）+ 内置兜底 → Σ 回退到 Chain(1)。
    let mut two = FontSet::new();
    two.push_bytes("user-multiscript", FONT_MULTISCRIPT.to_vec()).unwrap();
    two.push_bytes("<embedded:PrismMathFallback>", FONT_MATH_FALLBACK.to_vec()).unwrap();
    let rg = two.resolve_glyph('∑').expect("两级链须解析 Σ");
    assert_eq!(rg.origin, GlyphOrigin::Chain(1), "Σ 须回退到第 1 槽位（内置兜底）");
}

#[test]
fn source_switch_changes_rendered_pixels() {
    // A：只有无 Σ 的字体 → Σ 走手绘残余（Synthetic）。
    let mut synthetic = FontSet::new();
    synthetic.push_bytes("no-sigma-font", FONT_MULTISCRIPT.to_vec()).unwrap();
    let fonts_a = MathFonts::Set(&synthetic);
    assert_eq!(
        fonts_a.resolve_or_fallback('∑').origin,
        GlyphOrigin::Synthetic,
        "无 Σ 字体时须走手绘残余"
    );

    // B：内置兜底含 Σ → Chain(0)（Noto 轮廓）。
    let embedded = embedded_only_set().unwrap();
    let fonts_b = MathFonts::Set(&embedded);

    // 同一批关键符号，两套来源的渲染像素哈希必须不同。
    let mut differ = 0;
    for ch in ['∑', '∫', '∏', 'ζ', 'η'] {
        let ha = bitmap_hash(&fonts_a, ch, 48.0);
        let hb = bitmap_hash(&fonts_b, ch, 48.0);
        if ha != hb {
            differ += 1;
        }
    }
    assert_eq!(differ, 5, "5 个关键符号的来源切换都须改变像素（实测 {differ}/5）");
}

/// 增强：若用户已运行 setup_math_font.sh 装了 LM Math，验证真正的内置 vs LM 差异。
#[test]
fn installed_lm_math_changes_pixels_vs_embedded() {
    let dirs = discover_user_fonts();
    let lm: Vec<_> = dirs
        .files
        .iter()
        .filter(|p| p.file_name().and_then(|s| s.to_str()) == Some("PrismMath.ttf"))
        .collect();
    if lm.is_empty() {
        // 未装 LM 属正常（内置兜底覆盖全部判据），本增强断言不强制。
        return;
    }
    let mut with_lm = FontSet::new();
    with_lm.push_file(lm[0].to_string_lossy().as_ref()).expect("LM 字体须可装载");
    with_lm.push_bytes("<embedded>", FONT_MATH_FALLBACK.to_vec()).unwrap();
    let embedded = embedded_only_set().unwrap();
    let fonts_lm = MathFonts::Set(&with_lm);
    let fonts_emb = MathFonts::Set(&embedded);
    // 装 LM 后 Σ 来自 Chain(0)（用户字体），且轮廓与内置 Noto 不同。
    assert_eq!(fonts_lm.resolve_or_fallback('∑').origin, GlyphOrigin::Chain(0));
    let mut differ = 0;
    for ch in ['∑', '∫', '∏', 'ζ', 'η'] {
        if bitmap_hash(&fonts_lm, ch, 48.0) != bitmap_hash(&fonts_emb, ch, 48.0) {
            differ += 1;
        }
    }
    assert!(differ >= 3, "装 LM 后至少 3 个关键符号像素须变（实测 {differ}/5）");
    // 装 LM 后大算子 display 变体可达（gid 3074/3063/3075）。
    let sigma_src = fonts_lm.resolve_or_fallback('∑');
    assert!(
        display_variant_gid(&with_lm, '∑', sigma_src.gid).is_some(),
        "LM 的 Σ 须能取到 MATH display 变体"
    );
}

// ---------------------------------------------------------------------------
// 断言 2：空用户目录降级内置，不 tofu；T009 仅两级都没有时报
// ---------------------------------------------------------------------------

#[test]
fn empty_user_dirs_degrade_to_embedded_without_tofu() {
    // 模拟两级目录都为空。
    let empty = FontDirs::default();
    let set = build_font_set(&empty).expect("空目录须降级内置，不报错");
    assert_eq!(set.len(), 1, "只有内置兜底一环");
    let fonts = MathFonts::Set(&set);
    for ch in ['∑', '∫', '∏', 'ζ', 'η', 'x', 'α'] {
        let src = fonts.resolve_or_fallback(ch);
        assert_ne!(src.gid, 0, "空目录时 {ch} 须有字形（不 tofu）");
        let bmp = fonts.render(&src, 32.0);
        assert!(!bmp.is_empty(), "空目录时 {ch} 须能渲染出墨迹");
    }
    // T009 仅在「两级目录 + 符号表」全缺失时由 FontSet 报出（诚实边界）。
    let err = set.resolve_glyph('☃').expect_err("☃ 三级都缺须报 T009");
    assert_eq!(err.code, "T009");
    assert!(err.problem.contains("U+2603"));
}

// ---------------------------------------------------------------------------
// 断言 4：删掉内置字体文件 → 断言变红（编译期 + 运行时双证）
// ---------------------------------------------------------------------------

#[test]
fn embedded_font_is_real_and_covers_key_symbols() {
    // 编译期：include_bytes! 在文件被删时直接编译失败（负向自证）。
    assert!(FONT_MATH_FALLBACK.len() > 20_000, "内置字体须是真实字体二进制");
    let font = Font::parse(FONT_MATH_FALLBACK).expect("内置字体须可解析");
    for ch in ['∑', '∫', '∏', 'ζ', 'η'] {
        assert!(font.glyph_index(ch).is_some_and(|g| g != 0), "内置字体须覆盖 {ch}");
    }
    // 运行时：内置兜底链里 Σ/∫/∏/ζ/η 全部 Chain(0)（字体可达）。
    // 删掉内置字体文件（include_bytes! 编译失败 + 本断言红灯）即证明该文件是
    // 「字体路径可达」的必要条件。不再依赖手绘表是否有 Σ 条目（断言 5）。
    let embedded = embedded_only_set().expect("内置兜底须可装载");
    for ch in ['∑', '∫', '∏', 'ζ', 'η'] {
        let rg = embedded.resolve_glyph(ch).expect("内置链须解析 {ch}");
        assert_eq!(rg.origin, GlyphOrigin::Chain(0), "{ch} 来自内置字体");
    }
}

// ---------------------------------------------------------------------------
// 断言 5：不依赖手绘表条目（Σ/∫/∏ 从字体系统解析）
// ---------------------------------------------------------------------------

#[test]
fn key_symbols_independent_of_hand_drawn_table() {
    let embedded = embedded_only_set().unwrap();
    let fonts = MathFonts::Set(&embedded);
    for ch in ['∑', '∫', '∏'] {
        let src = fonts.resolve_or_fallback(ch);
        // 来源是字体链（Chain），不是手绘合成（Synthetic）——即使删掉手绘表条目，
        // 这些符号仍由内置字体提供。
        assert_eq!(src.origin, GlyphOrigin::Chain(0), "{ch} 须不依赖手绘表");
        assert!(src.gid < 0xF000, "{ch} 须是字体真实 gid 而非合成 gid");
    }
}

// ---------------------------------------------------------------------------
// 斜体规则（严格 LaTeX）
// ---------------------------------------------------------------------------

#[test]
fn italic_rules_follow_latex_and_degrade_safely() {
    use prism_text::math_fonts::italic_codepoint;
    // 变量斜（s/x/n、小写希腊）。
    assert!(italic_codepoint('s').is_some());
    assert!(italic_codepoint('x').is_some());
    assert!(italic_codepoint('n').is_some());
    assert!(italic_codepoint('ζ').is_some());
    // 数字 / 大写希腊正体。
    assert_eq!(italic_codepoint('2'), None);
    assert_eq!(italic_codepoint('Γ'), None);
    assert_eq!(italic_codepoint('Δ'), None);
    // 内置兜底：拉丁斜体可用，希腊斜体降级（不出错误字形）。
    let embedded = embedded_only_set().unwrap();
    assert!(italic_available(&embedded, 'x'));
    assert!(!italic_available(&embedded, 'ζ'));
}

/// 端到端：字体链排版路径真的把「变量斜 / 数字正 / 函数名正 / 小写希腊斜」落到 gid。
///
/// `MathGlyph.ch` 保留原始字符（便于 FormulaSpot 定位），但 gid 必须来自斜体码位；
/// 字体链不覆盖希腊斜体时安全降级为原码位（内置兜底即此情形）。
#[test]
fn layout_fontset_applies_latex_italic_rules_end_to_end() {
    use prism_text::math_ast::MathExpr;
    use prism_text::math_fonts::italic_codepoint_for;
    use prism_text::math_layout::{layout_math_in_fonts, GlyphRole, MathParams};

    let set = discover_font_set().unwrap_or_else(|_| embedded_only_set().unwrap());
    let fonts = MathFonts::Set(&set);
    let expr = MathExpr::parse(r"x^2+\arg s+\zeta").expect("斜体规则测试公式须可解析");
    let layout = layout_math_in_fonts(&fonts, &expr, &MathParams {
        font_size: 24.0,
        ..MathParams::v33()
    });

    let gid_of = |ch: char, role: Option<GlyphRole>| -> u16 {
        layout
            .glyphs
            .iter()
            .find(|g| g.ch == ch && role.is_none_or(|r| g.role == r))
            .unwrap_or_else(|| panic!("公式中缺字形 '{ch}'"))
            .gid
    };
    let italic_gid = |ch: char| -> u16 {
        italic_codepoint_for(&fonts, ch)
            .map(|ic| fonts.resolve_or_fallback(ic).gid)
            .unwrap_or_else(|| fonts.resolve_or_fallback(ch).gid)
    };

    // 变量 x、后继变量 s → 斜体码位 gid；函数名 arg 的 g → 原码位 gid。
    assert_eq!(gid_of('x', Some(GlyphRole::Base)), italic_gid('x'), "变量 x 须斜体");
    assert_eq!(gid_of('s', Some(GlyphRole::Base)), italic_gid('s'), "变量 s 须斜体");
    assert_eq!(
        gid_of('g', Some(GlyphRole::UprightOperator)),
        fonts.resolve_or_fallback('g').gid,
        "函数名 arg 的 g 须正体"
    );
    // 数字永远正体。
    assert_eq!(gid_of('2', None), fonts.resolve_or_fallback('2').gid, "数字须正体");
    // 小写希腊：有斜体码位走斜体，无则安全降级原码位（不出现错误字形）。
    assert_eq!(gid_of('ζ', Some(GlyphRole::Base)), italic_gid('ζ'), "小写希腊 ζ 须按覆盖情况斜/降");
    // 旧单字体路径必须保持 V3.2 原码位（逐字节基线不受影响）。
    let single = MathFonts::Single(&prism_text::font_regular());
    assert_eq!(
        single.resolve_or_fallback('x').gid,
        prism_text::font_regular().glyph_index('x').unwrap_or(0),
        "旧 API 不得悄悄改斜体"
    );
}
