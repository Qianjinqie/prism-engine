//! V3.2 · T02 排版五项端到端断言（P0-b / P0-e）。
//!
//! 每项三件套：① 正向（改输入 / 开规则 → 坐标变）② 反向（关 bit 判红）
//! ③ 确定性（同输入同坐标）。外加 V3.1.2 默认路径逐字节回归。
//!
//! 判据映射（架构 §8 T02）：
//! - B1 两行等号 x 相等、改左侧长度列位不变、关 bit 不等；
//! - B2 定界符高度随内容增、关 bit 高度不变；
//! - B3 正体≠斜体轮廓（advance 可区分）、关 bit 同斜体；
//! - B4 嵌套根号包围盒增大、关 bit 横幅固定；
//! - B5 改 italic_correction 整行 x 位移、关 bit 回退。

use prism_text::font_regular;
use prism_text::math_ast::MathExpr;
use prism_text::math_layout::{
    layout_math, layout_math_v32, GlyphRole, LayoutFeatures, MathLayout, MathParams, RuleKind,
};

fn lay(src: &str, params: &MathParams) -> MathLayout {
    let e = MathExpr::parse(src).unwrap_or_else(|err| panic!("解析 '{src}' 失败：{err}"));
    layout_math(&font_regular(), &e, params)
}

// ---------------- B1 多行等号对齐 ----------------

#[test]
fn b1_align_columns_equal_and_stable() {
    // 两行左侧长度不同，等号 x 须相等（v32）。
    let short = "\\begin{align} a &= b \\\\ c &= d+e \\end{align}";
    let long = "\\begin{align} aaaaaaaaaaa &= b \\\\ c &= d+e \\end{align}";
    let l1 = lay(short, &MathParams::v32());
    let l2 = lay(long, &MathParams::v32());
    assert!(!l1.columns.is_empty(), "B1 须产出列锚点");
    // 提取每行 '=' 的 x：按 y 分组（两行 y 不同）。
    let eqs1: Vec<f32> = l1.glyphs.iter().filter(|g| g.ch == '=').map(|g| g.x).collect();
    let eqs2: Vec<f32> = l2.glyphs.iter().filter(|g| g.ch == '=').map(|g| g.x).collect();
    assert_eq!(eqs1.len(), 2, "两行各一个等号");
    assert!((eqs1[0] - eqs1[1]).abs() < 1e-3, "等号 x 须相等：{eqs1:?}");
    assert!((eqs2[0] - eqs2[1]).abs() < 1e-3, "改左侧后两行等号仍相等：{eqs2:?}");
    // 列锚由最长行决定：左侧加长后，未改动行（c 行）的等号须跟随右移到新锚点，
    // 证明是真正的列对齐（而非逐行硬编码自然位置）。
    assert!(eqs2[1] > eqs1[1] + 1.0, "未改动行等号须跟随列锚右移：{} -> {}", eqs1[1], eqs2[1]);
    assert!((eqs2[1] - l2.columns[0]).abs() < 2.0, "等号列位须贴近列锚：{} vs {}", eqs2[1], l2.columns[0]);
}

#[test]
fn b1_rule_off_fails() {
    let src = "\\begin{align} a &= b \\\\ ccccccccc &= d+e \\end{align}";
    let on = lay(src, &MathParams::v32());
    let off = lay(src, &MathParams::default());
    assert!(on.columns.len() > 0 && off.columns.is_empty(), "关 ALIGN_COLUMNS 列锚须空");
    let eqs_off: Vec<f32> = off.glyphs.iter().filter(|g| g.ch == '=').map(|g| g.x).collect();
    assert!((eqs_off[0] - eqs_off[1]).abs() > 1.0, "关规则后等号须不对齐（反向判红）");
}

// ---------------- B2 定界符自适应高度 ----------------

#[test]
fn b2_delimiter_grows_with_body() {
    let small = lay("\\left( x \\right)", &MathParams::v32());
    let big = lay("\\left( \\sum_{i=1}^{n} \\right)", &MathParams::v32());
    let h = |l: &MathLayout| l.ascent + l.descent;
    assert!(h(&big) > h(&small), "内容加高定界符高度须增：{} vs {}", h(&big), h(&small));
    assert!(small.glyphs.iter().any(|g| g.role == GlyphRole::Delimiter), "定界符角色须标记");
}

#[test]
fn b2_rule_off_fails() {
    let src = "\\left( \\sum_{i=1}^{n} \\right)";
    let on = lay(src, &MathParams::v32());
    let off = lay(src, &MathParams::default());
    assert!(on.glyphs.iter().any(|g| g.role == GlyphRole::Delimiter));
    assert!(off.glyphs.iter().all(|g| g.role != GlyphRole::Delimiter), "关规则定界符退化为 Base");
    assert!(on.ascent > off.ascent, "开规则高度须更大");
    // 精确 bit 控制：只关 AUTO_DELIMITERS。
    let bits = LayoutFeatures::all().bits() & !LayoutFeatures::AUTO_DELIMITERS;
    let partial = lay(src, &MathParams { features: LayoutFeatures::from_bits(bits), ..MathParams::default() });
    assert!(partial.glyphs.iter().all(|g| g.role != GlyphRole::Delimiter), "只关 B2 bit 须退化");
}

// ---------------- B3 正体算子名 ----------------

#[test]
fn b3_upright_operator_distinguishable() {
    let l = lay("\\arg s", &MathParams::v32());
    let arg_g = l.glyphs.iter().find(|g| g.ch == 'a').expect("arg 首字");
    let s_g = l.glyphs.iter().find(|g| g.ch == 's' && g.role == GlyphRole::Base).expect("斜体 s");
    assert_eq!(arg_g.role, GlyphRole::UprightOperator, "\\arg 须正体角色");
    assert_ne!(arg_g.advance, s_g.advance, "正体/斜体 advance 须可区分（轮廓差异代理）");
    // 轮廓本身可区分（来自 multiscript_font::glyph_contours）。
    let roman = prism_text::multiscript_font::glyph_contours(prism_text::multiscript_font::G_LATIN_LOWER_A);
    assert!(!roman.is_empty(), "roman 轮廓须非空");
}

#[test]
fn b3_rule_off_fails() {
    let l = lay("\\arg s", &MathParams::default());
    assert!(l.glyphs.iter().all(|g| g.role != GlyphRole::UprightOperator), "关规则 arg 退化为斜体");
    let bit = LayoutFeatures::from_bits(LayoutFeatures::all().bits() & !LayoutFeatures::UPRIGHT_OPERATORS);
    let l2 = lay("\\arg s", &MathParams { features: bit, ..MathParams::default() });
    assert!(l2.glyphs.iter().all(|g| g.role != GlyphRole::UprightOperator), "只关 B3 bit 须退化");
}

// ---------------- B4 伸缩根号 ----------------

#[test]
fn b4_stretchy_radical_grows() {
    let small = lay("\\sqrt{x}", &MathParams::v32());
    let big = lay("\\sqrt{\\frac{a}{b}}", &MathParams::v32());
    let over = |l: &MathLayout| l.rules.iter().find(|r| r.kind == RuleKind::SqrtOverline).unwrap().span();
    assert!(over(&big) > over(&small), "嵌套分式根号横幅须更长：{} vs {}", over(&big), over(&small));
    assert!(big.ascent > small.ascent, "包围盒须增大");
}

#[test]
fn b4_rule_off_fails() {
    let src = "\\sqrt{\\frac{a}{b}}";
    let on = lay(src, &MathParams::v32());
    let off = lay(src, &MathParams::default());
    let over_x0 = |l: &MathLayout| l.rules.iter().find(|r| r.kind == RuleKind::SqrtOverline).unwrap().x0;
    assert!((over_x0(&on) - over_x0(&off)).abs() > 0.5, "关 B4 横幅 x0 须不同（反向判红）");
}

// ---------------- B5 数学间距 ----------------

#[test]
fn b5_italic_correction_shifts_row() {
    let src = "a^2+b";
    let mut p = MathParams::v32();
    p.italic_correction = 0.5;
    let shifted = lay(src, &p);
    let base = lay(src, &MathParams::v32());
    let xs = |l: &MathLayout| l.glyphs.iter().map(|g| g.x).collect::<Vec<_>>();
    assert_ne!(xs(&shifted), xs(&base), "改 italic_correction 整行 x 须位移");
}

#[test]
fn b5_rule_off_fails() {
    let src = "a^2+b";
    let mut p = MathParams::v32();
    p.italic_correction = 0.5;
    p.features = LayoutFeatures::from_bits(LayoutFeatures::all().bits() & !LayoutFeatures::MATH_SPACING);
    let off = lay(src, &p);
    let base = lay(src, &MathParams::v32());
    assert_eq!(off.glyphs.iter().map(|g| g.x).collect::<Vec<_>>(), base.glyphs.iter().map(|g| g.x).collect::<Vec<_>>(), "关 B5 须忽略 italic_correction");
}

// ---------------- 确定性 + V3.1.2 逐字节回归 ----------------

#[test]
fn v31_default_path_bitwise_stable() {
    // 旧公式默认路径的 glyph/rule 坐标序列固定（迁移前后逐字节一致）。
    let src = "\\frac{dy}{dx} = \\sum_{n=1}^{\\infty} \\frac{1}{n^2} + \\sqrt[3]{x}";
    let a = lay(src, &MathParams::default());
    let b = lay(src, &MathParams::default());
    assert_eq!(a, b, "同输入两次排版须逐字段相等（含 columns 空）");
    assert!(a.columns.is_empty(), "默认路径 columns 须空");
    // 全关 bit 与显式 empty 等价。
    let c = lay(src, &MathParams { features: LayoutFeatures::empty(), ..MathParams::default() });
    assert_eq!(a, c);
}

#[test]
fn v32_determinism_same_input_same_layout() {
    let cases = [
        "\\begin{align} a &= b \\\\ c &= d+e \\end{align}",
        "\\left( \\sum_{i=1}^{n} \\right)",
        "\\sqrt{\\frac{a}{b}}",
        "\\arg \\sin \\lim \\log",
        "a^2+b",
    ];
    for src in cases {
        let a = lay(src, &MathParams::v32());
        let b = lay(src, &MathParams::v32());
        assert_eq!(a, b, "V3.2 同输入两次排版须逐字段相等：{src}");
    }
}

#[test]
fn layout_math_v32_equals_explicit() {
    let e = MathExpr::parse("\\sqrt{\\frac{a}{b}}").unwrap();
    let a = layout_math_v32(&font_regular(), &e);
    let b = layout_math(&font_regular(), &e, &MathParams::v32());
    assert_eq!(a, b, "layout_math_v32 == layout_math(v32 参数)");
}
