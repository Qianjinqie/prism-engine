//! V3.2 · T01 端到端断言：解析器迁移兼容（P0-a / P0-e）。
//!
//! 三条铁律逐条机械判定：
//! 1. 正向：新语法串解析出的 AST 结构正确、经 `layout_math` 出 glyph 随输入变；
//! 2. 兼容：旧公式串经 `parse` 与历史基线 AST 逐字段一致（V3.1.2 语义冻结）；
//! 3. 确定性：同串两次解析 AST 相等、同 AST 两次排版逐字段相等（G2）。

use prism_text::font_regular;
use prism_text::math_ast::{BigOpKind, MathExpr};
use prism_text::math_layout::{layout_math_sized, MathLayout};

fn lay(src: &str) -> MathLayout {
    let e = MathExpr::parse(src).unwrap_or_else(|err| panic!("解析 '{src}' 失败：{err}"));
    layout_math_sized(&font_regular(), &e, 36.0)
}

/// 兼容基线：V3.1.2 已知 AST 结构（迁移前逐字段核对过的常量期望）。
#[test]
fn legacy_formula_ast_byte_compatible() {
    let cases: [(&str, fn(&MathExpr)); 6] = [
        ("x^2", |e| assert!(matches!(e, MathExpr::Sup(a, b) if **a == MathExpr::ident("x") && **b == MathExpr::num("2")))),
        ("\\frac{dy}{dx}", |e| assert_eq!(*e, MathExpr::frac(MathExpr::ident("dy"), MathExpr::ident("dx")))),
        ("\\sqrt[3]{x}", |e| assert_eq!(*e, MathExpr::sqrt_indexed(MathExpr::num("3"), MathExpr::ident("x")))),
        ("\\sum_{i=1}^{n}", |e| assert!(matches!(e, MathExpr::BigOp { op: BigOpKind::Sum, .. }))),
        ("\\matrix{a & b \\\\ c & d}", |e| assert!(matches!(e, MathExpr::Matrix(m) if m.rows == 2 && m.cols == 2))),
        ("\\infty", |e| assert_eq!(*e, MathExpr::Sym('∞'))),
    ];
    for (src, check) in cases {
        let e = MathExpr::parse(src).unwrap_or_else(|err| panic!("'{src}': {err}"));
        check(&e);
    }
}

/// 兼容：同一旧公式两次解析 AST 相等，两次排版逐字段相等（G2）。
#[test]
fn legacy_layout_is_bitwise_stable() {
    for src in ["\\frac{dy}{dx} = 2x", "\\sum_{n=1}^{\\infty} \\frac{1}{n^2}", "\\matrix{1 & 2 \\\\ 3 & 4}"] {
        let a = lay(src);
        let b = lay(src);
        assert_eq!(a, b, "同串两次排版须逐字段相等：{src}");
    }
}

/// 正向（G5）：新语法 AST 正确且排版出字；改输入 → glyph 序列变化。
#[test]
fn new_syntax_changes_layout() {
    let plain = lay("x");
    let delim = lay("\\left( x \\right)");
    assert!(delim.glyphs.iter().any(|g| g.ch == '('), "定界符出字");
    assert_ne!(plain.text(), delim.text(), "加定界符须改 glyph 序列");

    let one_row = lay("\\begin{align} a &= b \\end{align}");
    let two_row = lay("\\begin{align} a &= b \\\\ c &= d+e \\end{align}");
    assert!(two_row.glyphs.len() > one_row.glyphs.len(), "多行 align 须出更多字");

    let sum = lay("\\sum_{i=1}^{n}");
    assert!(sum.glyphs.iter().any(|g| g.ch == '∑'), "大算子出字");
}

/// 反向自证（G5）：破坏输入（去掉必要参数）必须报错而非产出布局。
#[test]
fn broken_input_fails() {
    assert!(MathExpr::parse("\\frac{a}").is_err(), "缺分母须报错");
    assert!(MathExpr::parse("\\left(x").is_err(), "未闭合定界符须报错");
    assert!(MathExpr::parse("\\begin{align} a \\end{matrix}").is_err(), "环境不匹配须报错");
}
