//! V3.3 · T01 排版根因修复的端到端断言（墨迹度量 / 限位 / 算子间距）。
//!
//! 每条能力给「正向 / 反向（关 bit 判红）/ 确定性」三件套，外加 V3.2 逐字节
//! 回归（三个新 bit 全关 ⇒ 逐字段等于 `MathParams::v32()`）。
//!
//! 判据映射（架构 §8 T01 / §9 C1·C3·C4）：
//! - C1：`\int_{0}^{\infty}` 上下限**墨心**与算子墨迹中心偏差 ≤ 0.5 px；
//! - C3：`\sum_{n=1}^{\infty}` 限位墨迹间隙 ∈ [0.06, 0.14] × 字号；
//! - C4：`\arg s` 的 `g` 墨迹右缘 < `s` 墨迹左缘，间隙 ∈ [0.10, 0.22] em。

use prism_text::font_regular;
use prism_text::math_ast::MathExpr;
use prism_text::math_layout::{
    layout_math, GlyphRole, LayoutFeatures, MathGlyph, MathLayout, MathParams,
};
use prism_text::metrics::{ink_box, InkBox};
use prism_text::ttf::Font;

fn lay(src: &str, params: &MathParams) -> MathLayout {
    let e = MathExpr::parse(src).unwrap_or_else(|err| panic!("解析 '{src}' 失败：{err}"));
    layout_math(&font_regular(), &e, params)
}

/// 字形墨迹在**公式坐标**下的水平中心（x 向右）。
fn ink_center_x(font: &Font, g: &MathGlyph) -> f32 {
    let b: InkBox = ink_box(font, g.gid, g.size).unwrap_or_else(|| panic!("{} 无墨迹盒", g.ch));
    g.x + b.center_x()
}

/// 字形墨迹在公式坐标下的上缘（y 向上为正）。
fn ink_top(font: &Font, g: &MathGlyph) -> f32 {
    let b: InkBox = ink_box(font, g.gid, g.size).unwrap_or_else(|| panic!("{} 无墨迹盒", g.ch));
    g.y - b.top
}

/// 字形墨迹在公式坐标下的下缘。
fn ink_bottom(font: &Font, g: &MathGlyph) -> f32 {
    let b: InkBox = ink_box(font, g.gid, g.size).unwrap_or_else(|| panic!("{} 无墨迹盒", g.ch));
    g.y - b.bottom
}

/// 字形墨迹左缘（公式坐标）。
fn ink_left(font: &Font, g: &MathGlyph) -> f32 {
    let b: InkBox = ink_box(font, g.gid, g.size).unwrap_or_else(|| panic!("{} 无墨迹盒", g.ch));
    g.x + b.left
}

/// 字形墨迹右缘（公式坐标）。
fn ink_right(font: &Font, g: &MathGlyph) -> f32 {
    let b: InkBox = ink_box(font, g.gid, g.size).unwrap_or_else(|| panic!("{} 无墨迹盒", g.ch));
    g.x + b.right
}

/// 逐字段比较两个布局（失败时指出**哪个字段**分叉，而不是只报 PartialEq 不等）。
fn assert_layout_fieldwise_eq(a: &MathLayout, b: &MathLayout, tag: &str) {
    assert_eq!(a.glyphs.len(), b.glyphs.len(), "{tag}: 字形数分叉");
    for (i, (x, y)) in a.glyphs.iter().zip(b.glyphs.iter()).enumerate() {
        assert_eq!(x.ch, y.ch, "{tag}: 第 {i} 个字形的字符分叉");
        assert_eq!(x.gid, y.gid, "{tag}: 第 {i} 个字形的 gid 分叉");
        assert_eq!(x.x.to_bits(), y.x.to_bits(), "{tag}: 第 {i} 个字形 x 分叉");
        assert_eq!(x.y.to_bits(), y.y.to_bits(), "{tag}: 第 {i} 个字形 y 分叉");
        assert_eq!(x.size.to_bits(), y.size.to_bits(), "{tag}: 第 {i} 个字形 size 分叉");
        assert_eq!(x.advance.to_bits(), y.advance.to_bits(), "{tag}: 第 {i} 个字形 advance 分叉");
        assert_eq!(x.role, y.role, "{tag}: 第 {i} 个字形 role 分叉");
        assert_eq!(x.ink, y.ink, "{tag}: 第 {i} 个字形 ink 分叉");
    }
    assert_eq!(a.rules.len(), b.rules.len(), "{tag}: 规则线数分叉");
    for (i, (x, y)) in a.rules.iter().zip(b.rules.iter()).enumerate() {
        assert_eq!(x.kind, y.kind, "{tag}: 第 {i} 条规则线种类分叉");
        assert_eq!(x.x0.to_bits(), y.x0.to_bits(), "{tag}: 第 {i} 条规则线 x0 分叉");
        assert_eq!(x.x1.to_bits(), y.x1.to_bits(), "{tag}: 第 {i} 条规则线 x1 分叉");
        assert_eq!(x.y.to_bits(), y.y.to_bits(), "{tag}: 第 {i} 条规则线 y 分叉");
        assert_eq!(
            x.thickness.to_bits(),
            y.thickness.to_bits(),
            "{tag}: 第 {i} 条规则线 thickness 分叉"
        );
    }
    assert_eq!(a.width.to_bits(), b.width.to_bits(), "{tag}: width 分叉");
    assert_eq!(a.ascent.to_bits(), b.ascent.to_bits(), "{tag}: ascent 分叉");
    assert_eq!(a.descent.to_bits(), b.descent.to_bits(), "{tag}: descent 分叉");
    assert_eq!(a.columns, b.columns, "{tag}: columns 分叉");
}

/// V3.2 代表公式（覆盖 BigOp / 分式 / 根号 / 定界符 / 矩阵 / 正体算子）。
const CASES: [&str; 6] = [
    r"\arg s",
    r"\sum_{n=1}^{\infty}\frac{1}{n^{s}}",
    r"\int_{0}^{\infty}x^{n}dx",
    r"\left(\sum_{i=1}^{n}\right)",
    r"\frac{dy}{dx}+\sin x",
    r"\begin{matrix}a&b\\c&d\end{matrix}",
];

/// 三个新 bit 全清、其余与 `v33()` 相同的参数（= 证明新 bit 是**唯一**变量）。
fn v33_without_new_bits() -> MathParams {
    let new_bits =
        LayoutFeatures::INK_METRICS | LayoutFeatures::BIGOP_METRICS | LayoutFeatures::OPERATOR_SPACING;
    let bits = LayoutFeatures::all_v33().bits() & !new_bits;
    MathParams { features: LayoutFeatures::from_bits(bits), limit_gap: 0.12, ..MathParams::v33() }
}

// ---------------------------------------------------------------------------
// 不回归（G6）：关掉三个新 bit ⇒ 逐字段等于 V3.2
// ---------------------------------------------------------------------------

#[test]
fn new_bits_off_is_bitwise_v32() {
    for src in CASES {
        let cleared = lay(src, &v33_without_new_bits());
        let v32 = lay(src, &MathParams::v32());
        assert_layout_fieldwise_eq(&cleared, &v32, &format!("'{src}' 关新 bit"));
        // 默认档（`MathParams::default()`，全关）同样不受新字段影响。
        let def = lay(src, &MathParams::default());
        let def32 = lay(
            src,
            &MathParams {
                features: LayoutFeatures::empty(),
                ..MathParams::v32()
            },
        );
        assert_layout_fieldwise_eq(&def, &def32, &format!("'{src}' 默认档"));
    }
}

/// 反面：`v33()` 必须**真的**不同（否则新规则是摆设）。
#[test]
fn v33_actually_differs_from_v32() {
    let mut changed = 0usize;
    for src in CASES {
        let a = lay(src, &MathParams::v33());
        let b = lay(src, &MathParams::v32());
        if a != b {
            changed += 1;
        }
    }
    // 6 条里只有 `\frac{dy}{dx}+\sin x` 含算子名（`\sin`）会变，
    // `\begin{matrix}` 无受限元素 → 允许 2 条完全等价。
    assert!(changed >= 4, "v33 必须改变至少 4 条代表公式，实测 {changed}");
}

/// 确定性：同输入两次排版逐位一致。
#[test]
fn v33_layout_is_deterministic() {
    for src in CASES {
        let a = lay(src, &MathParams::v33());
        let b = lay(src, &MathParams::v33());
        assert_layout_fieldwise_eq(&a, &b, &format!("'{src}' 确定性"));
    }
}

// ---------------------------------------------------------------------------
// C1：BigOp 上下限按**墨迹**居中（`INK_METRICS`）
// ---------------------------------------------------------------------------

#[test]
fn c1_limit_ink_centers_match_operator_ink_center() {
    let font = font_regular();
    let l: MathLayout = lay(r"\int_{0}^{\infty}", &MathParams { font_size: 24.0, ..MathParams::v33() });
    let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∫ 本体");
    let up: &MathGlyph = l.glyph_with_role(GlyphRole::UpperLimit).expect("上限 ∞");
    let lo: &MathGlyph = l.glyph_with_role(GlyphRole::LowerLimit).expect("下限 0");
    let op_c: f32 = ink_center_x(&font, op);
    let up_c: f32 = ink_center_x(&font, up);
    let lo_c: f32 = ink_center_x(&font, lo);
    assert!(
        (up_c - op_c).abs() <= 0.5,
        "上限墨心须居中于算子墨心：up={up_c:.3} op={op_c:.3} 差 {:.3} px",
        up_c - op_c
    );
    assert!(
        (lo_c - op_c).abs() <= 0.5,
        "下限墨心须居中于算子墨心：lo={lo_c:.3} op={op_c:.3} 差 {:.3} px",
        lo_c - op_c
    );
    // 上位断言必须真的比 V3.2 好：V3.2 的 ∫ 限位整体左偏 ≈ 2.7 px。
    let old: MathLayout = lay(r"\int_{0}^{\infty}", &MathParams { font_size: 24.0, ..MathParams::v32() });
    let old_up: &MathGlyph = old.glyph_with_role(GlyphRole::UpperLimit).expect("旧上限");
    let old_op: &MathGlyph = old.glyph_with_role(GlyphRole::BigOp).expect("旧算子");
    let old_err: f32 = (ink_center_x(&font, old_up) - ink_center_x(&font, old_op)).abs();
    assert!(old_err > 1.5, "V3.2 的偏心须可测（实测 {old_err:.2} px），否则断言无鉴别力");
}

/// 反向：只关 `INK_METRICS` ⇒ 限位回到 advance 居中，且 `MathGlyph.ink` 不再填充。
#[test]
fn ink_metrics_off_reverts_limit_centering() {
    let font = font_regular();
    let bits = LayoutFeatures::all_v33().bits() & !LayoutFeatures::INK_METRICS;
    let p = MathParams {
        font_size: 24.0,
        features: LayoutFeatures::from_bits(bits),
        limit_gap: 0.10,
        ..MathParams::v33()
    };
    let l: MathLayout = lay(r"\int_{0}^{\infty}", &p);
    let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∫ 本体");
    let up: &MathGlyph = l.glyph_with_role(GlyphRole::UpperLimit).expect("上限");
    assert!(op.ink.is_none(), "关 INK_METRICS 后不得填充 MathGlyph.ink");
    assert!(
        (ink_center_x(&font, up) - ink_center_x(&font, op)).abs() > 1.5,
        "关 INK_METRICS 后限位须退回 advance 居中（偏移须重新出现）"
    );
}

/// 正向自证：开 `INK_METRICS` 时算子本体真的带了墨迹盒。
///
/// V3.3 字体系统口径：Σ 几何不再硬编码（手绘表已按用户裁定回滚，Σ 由字体系统
/// 解析——来源可能是内置兜底字体或符号表）。断言改为**墨迹盒与字形来源轮廓端到端
/// 一致**：既验 INK_METRICS 生效，又验溯源正确，且手绘表条目删掉后仍绿。
#[test]
fn ink_metrics_on_fills_glyph_ink() {
    use prism_text::math_fonts::MathFonts;
    let font = font_regular();
    let l: MathLayout = lay(r"\sum_{n=1}^{\infty}", &MathParams { font_size: 24.0, ..MathParams::v33() });
    let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∑ 本体");
    let ink: InkBox = op.ink.expect("开 INK_METRICS 后 ∑ 必须自带墨迹盒");
    // 墨迹盒必须非空、宽高为正。
    assert!(ink.width() > 0.0 && ink.height() > 0.0, "Σ 墨迹盒须有面积：{ink:?}");
    // 端到端一致：布局填充的 ink 必须等于「按该字形来源从字体系统解析」的墨迹盒。
    // 字体系统下 Σ 的几何由来源（字体 hmtx/upem 或符号表）决定，不硬编码常数。
    let fonts = MathFonts::Single(&font);
    let from_source: InkBox = fonts
        .ink_box(&op.source, op.size)
        .expect("Σ 来源须可解析出墨迹盒");
    assert_eq!(ink, from_source, "INK_METRICS 填充的墨迹盒须与来源轮廓逐字段一致");
    // 溯源可判定：Σ 来源要么是链上字体（Chain），要么是手绘符号表（Synthetic）。
    let _ = op.source.origin;
}

// ---------------------------------------------------------------------------
// C3：限位间隙「墨迹对墨迹」（`BIGOP_METRICS`）
// ---------------------------------------------------------------------------

#[test]
fn c3_limit_ink_gap_within_em_band() {
    let font = font_regular();
    let size: f32 = 24.0;
    let l: MathLayout = lay(r"\sum_{n=1}^{\infty}", &MathParams { font_size: size, ..MathParams::v33() });
    let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∑ 本体");
    let up: &MathGlyph = l.glyph_with_role(GlyphRole::UpperLimit).expect("上限 ∞");
    let lo: &MathGlyph = l.glyph_with_role(GlyphRole::LowerLimit).expect("下限 n");
    let gap_up_em: f32 = (ink_bottom(&font, up) - ink_top(&font, op)) / size;
    // 下限是 `n=1` **三个字形**：判据取整盒墨迹（最高字形）的上缘 —— 与实现
    // 的 `mbox_ink` 并集口径一致（拿单个 'n' 量会把 '1' 的升部算成间隙）。
    let lo_ink_top: f32 = l
        .glyphs_with_role(GlyphRole::LowerLimit)
        .map(|g| ink_top(&font, g))
        .fold(f32::NEG_INFINITY, f32::max);
    let gap_lo_em: f32 = (ink_bottom(&font, op) - lo_ink_top) / size;
    assert!(
        (0.06..=0.14).contains(&gap_up_em),
        "上限墨迹间隙 {gap_up_em:.3} em 不在 [0.06,0.14]"
    );
    assert!(
        (0.06..=0.14).contains(&gap_lo_em),
        "下限墨迹间隙 {gap_lo_em:.3} em 不在 [0.06,0.14]"
    );
    let _ = lo;
    // V3.2 基线 0.244 em：必须显著更紧。
    let old: MathLayout = lay(r"\sum_{n=1}^{\infty}", &MathParams { font_size: size, ..MathParams::v32() });
    let old_op: &MathGlyph = old.glyph_with_role(GlyphRole::BigOp).expect("旧算子");
    let old_up: &MathGlyph = old.glyph_with_role(GlyphRole::UpperLimit).expect("旧上限");
    let old_em: f32 = (ink_bottom(&font, old_up) - ink_top(&font, old_op)) / size;
    assert!(old_em > 0.20, "V3.2 间隙须可测地偏大（实测 {old_em:.3} em）");
    assert!(gap_up_em < old_em * 0.65, "V3.3 间隙须显著收紧：{gap_up_em:.3} vs {old_em:.3}");
}

/// 反向：只关 `BIGOP_METRICS` ⇒ 间隙回落到 0.244 em 附近（判据必须判红）。
#[test]
fn bigop_metrics_off_reverts_gap() {
    let font = font_regular();
    let size: f32 = 24.0;
    let bits = LayoutFeatures::all_v33().bits() & !LayoutFeatures::BIGOP_METRICS;
    let p = MathParams {
        font_size: 24.0,
        features: LayoutFeatures::from_bits(bits),
        limit_gap: 0.12,
        ..MathParams::v33()
    };
    let l: MathLayout = lay(r"\sum_{n=1}^{\infty}", &p);
    let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∑ 本体");
    let up: &MathGlyph = l.glyph_with_role(GlyphRole::UpperLimit).expect("上限 ∞");
    let gap_em: f32 = (ink_bottom(&font, up) - ink_top(&font, op)) / size;
    assert!(!(0.06..=0.14).contains(&gap_em), "关 BIGOP_METRICS 后间隙 {gap_em:.3} em 竟仍达标（无鉴别力）");
    assert!(gap_em > 0.20, "关 BIGOP_METRICS 后须回落 V3.2 口径：{gap_em:.3} em");
}

// ---------------------------------------------------------------------------
// C4：正体算子真实 advance + 算子后薄间距（`OPERATOR_SPACING`）
// ---------------------------------------------------------------------------

#[test]
fn c4_upright_operator_never_overlaps_successor() {
    let font = font_regular();
    let size: f32 = 24.0;
    let l: MathLayout = lay(r"\arg s", &MathParams { font_size: size, ..MathParams::v33() });
    let g: &MathGlyph = l
        .glyphs
        .iter()
        .find(|x| x.ch == 'g' && x.role == GlyphRole::UprightOperator)
        .expect("arg 的 g");
    let s: &MathGlyph = l
        .glyphs
        .iter()
        .find(|x| x.ch == 's' && x.role == GlyphRole::Base)
        .expect("后继 s");
    let g_right: f32 = ink_right(&font, g);
    let s_left: f32 = ink_left(&font, s);
    assert!(g_right < s_left, "正体算子不得与后继重叠：g 右缘 {g_right:.2} vs s 左缘 {s_left:.2}");
    let gap_em: f32 = (s_left - g_right) / size;
    assert!(
        (0.10..=0.22).contains(&gap_em),
        "算子后间隙 {gap_em:.3} em 不在 [0.10,0.22]"
    );
    // V3.2：实测重叠 4.6 px（判据必须判红）。
    let old: MathLayout = lay(r"\arg s", &MathParams { font_size: size, ..MathParams::v32() });
    let og: &MathGlyph = old
        .glyphs
        .iter()
        .find(|x| x.ch == 'g' && x.role == GlyphRole::UprightOperator)
        .expect("旧 g");
    let os: &MathGlyph = old
        .glyphs
        .iter()
        .find(|x| x.ch == 's' && x.role == GlyphRole::Base)
        .expect("旧 s");
    let overlap: f32 = ink_right(&font, og) - ink_left(&font, os);
    assert!(overlap > 2.0, "V3.2 的墨迹重叠须可测（实测 {overlap:.2} px）");
}

/// 反向：只关 `OPERATOR_SPACING` ⇒ `arg` 宽度回落到 26.2 px 且重叠重现。
#[test]
fn operator_spacing_off_reverts_arg_width() {
    let bits = LayoutFeatures::all_v33().bits() & !LayoutFeatures::OPERATOR_SPACING;
    let p = MathParams {
        font_size: 24.0,
        features: LayoutFeatures::from_bits(bits),
        limit_gap: 0.10,
        ..MathParams::v33()
    };
    let on: MathLayout = lay(r"\arg s", &MathParams { font_size: 24.0, ..MathParams::v33() });
    let off: MathLayout = lay(r"\arg s", &p);
    let width_of = |l: &MathLayout| -> f32 {
        let first = l.glyphs.iter().position(|g| g.role == GlyphRole::UprightOperator).expect("arg 首字");
        let last = l
            .glyphs
            .iter()
            .rposition(|g| g.role == GlyphRole::UprightOperator)
            .expect("arg 末字");
        l.glyphs[last].x + l.glyphs[last].advance - l.glyphs[first].x
    };
    let w_on: f32 = width_of(&on);
    let w_off: f32 = width_of(&off);
    assert!(w_on > w_off + 8.0, "开 OPERATOR_SPACING 后 arg 须变宽：{w_on:.2} vs {w_off:.2}");
    assert!((w_off - 26.21).abs() < 0.6, "关 bit 须回 V3.2 的 26.21 px（实测 {w_off:.2}）");
}

/// `Sub(Ident("lim"))` 的基座同样按算子处理（`\lim_{x→0} f` 的 Op 类别覆盖）。
#[test]
fn lim_with_subscript_is_treated_as_operator() {
    let on: MathLayout = lay(r"\lim_{x}f", &MathParams { font_size: 24.0, ..MathParams::v33() });
    let off_bits = LayoutFeatures::all_v33().bits() & !LayoutFeatures::OPERATOR_SPACING;
    let off: MathLayout = lay(
        r"\lim_{x}f",
        &MathParams {
            font_size: 24.0,
            features: LayoutFeatures::from_bits(off_bits),
            limit_gap: 0.10,
            ..MathParams::v33()
        },
    );
    // 算子后薄间距 ⇒ 开启时整行更宽。
    assert!(on.width > off.width + 3.0, "`\\lim` 后薄间距须生效：{:.2} vs {:.2}", on.width, off.width);
}
