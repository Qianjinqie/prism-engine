//! 公式 AST（V2-j「公式排版引擎化」第一步）：数学结构的**纯数据**模型。
//!
//! 支撑五类结构（覆盖要求）：
//! 1. **上下标**：[`MathExpr::Sup`] / [`MathExpr::Sub`] / [`MathExpr::SubSup`]；
//! 2. **分式**：[`MathExpr::Frac`]（分子 / 分母）；
//! 3. **根号**：[`MathExpr::Sqrt`]（`index` = 可选根指数，`body` = 被开方体）；
//! 4. **大型算子**：[`MathExpr::BigOp`]（∑ / ∏ / ∫ + 上下限，限位堆叠语义）；
//! 5. **矩阵**：[`MathExpr::Matrix`]（rows × cols，行主序 `cells`）。
//!
//! # 两种构造入口（从符号名/字面解析到 AST 的构造器）
//! - **符号名**：[`MathExpr::symbol`]（`"alpha"` → `α`、`"infty"` → `∞`）与
//!   [`MathExpr::from_char`]；符号字形解析复用 [`crate::math_symbols`] 的
//!   程序化符号表（[`crate::math_symbols::fallback_gid`] 可判定是否可渲染）；
//! - **字面解析**：[`MathExpr::parse`] 解析 LaTeX 风格记法
//!   （`\frac{dy}{dx}` / `x^2` / `\sqrt[3]{x}` / `\sum_{i=1}^{n}` /
//!   `\matrix{a & b \\ c & d}`），供 DSL 的 `formula` 块与测试直接复用。
//!
//! # 确定性契约
//! 解析是 (字面量) 的纯函数：同输入必得同 AST；失败返回带字符位置的
//! [`MathError`]，绝不 panic；嵌套深度上限 [`MAX_PARSE_DEPTH`] 防栈溢出。

use std::fmt;

use crate::math_symbols::fallback_gid;

/// 记号嵌套深度上限（恶意深嵌套退化为错误而非栈溢出）。
pub const MAX_PARSE_DEPTH: usize = 32;

// ---------------------------------------------------------------------------
// 大型算子
// ---------------------------------------------------------------------------

/// 大型算子种类（上下限**纵向堆叠**的算子符号）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigOpKind {
    /// 求和 ∑。
    Sum,
    /// 连乘 ∏。
    Prod,
    /// 积分 ∫。
    Integral,
}

impl BigOpKind {
    /// 命令名（与 `\sum` / `\prod` / `\int` 一致，注释与诊断复用）。
    pub fn notation(self) -> &'static str {
        match self {
            BigOpKind::Sum => "sum",
            BigOpKind::Prod => "prod",
            BigOpKind::Integral => "int",
        }
    }

    /// 字形字符（均在 [`crate::math_symbols`] 符号表内，必有合成字形兜底）。
    pub fn symbol(self) -> char {
        match self {
            BigOpKind::Sum => '∑',
            BigOpKind::Prod => '∏',
            BigOpKind::Integral => '∫',
        }
    }

    /// 命令名 → 算子（`"sum"` / `"prod"` / `"int"`；其余 → `None`）。
    pub fn from_name(name: &str) -> Option<BigOpKind> {
        match name {
            "sum" => Some(BigOpKind::Sum),
            "prod" => Some(BigOpKind::Prod),
            "int" => Some(BigOpKind::Integral),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 符号名表
// ---------------------------------------------------------------------------

/// 符号名 → 字符表（全部落在 [`crate::math_symbols`] 合成字形表内）。
///
/// 表内字符都能经 [`fallback_gid`] 得到合成 gid（单测逐项校验），因此
/// 「符号名 → AST → 字形」链路在字体缺字时也永不出豆腐块（D-17）。
pub static SYMBOL_NAMES: &[(&str, char)] = &[
    // 希腊小写
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("theta", 'θ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("pi", 'π'),
    ("sigma", 'σ'),
    ("phi", 'φ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    // 希腊大写
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
    // 算子 / 关系 / 集合 / 逻辑
    ("partial", '∂'),
    ("sqrt", '√'),
    ("sum", '∑'),
    ("prod", '∏'),
    ("int", '∫'),
    ("pm", '±'),
    ("mp", '∓'),
    ("times", '×'),
    ("div", '÷'),
    ("cdot", '⋅'),
    ("approx", '≈'),
    ("cong", '≅'),
    ("sim", '∼'),
    ("neq", '≠'),
    ("equiv", '≡'),
    ("leq", '≤'),
    ("geq", '≥'),
    ("le", '≤'),
    ("ge", '≥'),
    ("ll", '≪'),
    ("arrow", '→'),
    ("to", '→'),
    ("rightarrow", '→'),
    ("leftarrow", '←'),
    ("uparrow", '↑'),
    ("downarrow", '↓'),
    ("leftrightarrow", '↔'),
    ("Rightarrow", '⇒'),
    ("implies", '⇒'),
    ("Leftrightarrow", '⇔'),
    ("in", '∈'),
    ("cup", '∪'),
    ("cap", '∩'),
    ("emptyset", '∅'),
    ("forall", '∀'),
    ("exists", '∃'),
    ("neg", '¬'),
    ("land", '∧'),
    ("lor", '∨'),
    ("infty", '∞'),
    ("propto", '∝'),
    ("minus", '−'),
    ("degree", '°'),
    // ---- 希腊字母（V3.3 · T01 追加）----
    //
    // 只收录**符号表必有合成字形**的字母（[`crate::math_symbols`] 的 SYMBOLS），
    // 否则 `\nu` / `\xi` 这类会落到 .notdef 豆腐块 —— 宁可报「未知命令」，也不
    // 静默画出方框（D-17 诚实边界）。ζ / η 是 V3.3 成片主体公式所需。
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("pi", 'π'),
    ("sigma", 'σ'),
    ("phi", 'φ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
    ("partial", '∂'),
    // ---- V3.4 · G6：数论 / 复分析符号 ----
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("rho", 'ρ'),
    ("tau", 'τ'),
    ("chi", 'χ'),
    ("mathbbC", 'ℂ'),
    ("mathbbR", 'ℝ'),
    ("Re", 'ℜ'),
    ("Im", 'ℑ'),
    ("nabla", '∇'),
    ("cdots", '⋯'),
    ("prime", '′'),
    ("langle", '⟨'),
    ("rangle", '⟩'),
];

/// 函数名（排版为直立字母序列，不逐字符当变量处理）。
pub(crate) const FUNCTION_NAMES: &[&str] = &[
    "arg", "arcsin", "arccos", "arctan", "arccot", "lim", "sin", "cos", "tan", "cot", "sec", "csc", "ln",
    "log", "exp", "max", "min", "det", "sup", "inf", "Re", "Im",
];

/// 函数名判定（记法中 `\sin x` → `sin x`）。
pub(crate) fn is_function_name(name: &str) -> bool {
    FUNCTION_NAMES.contains(&name)
}

/// 符号名 → 字符（表外 → `None`）。
pub fn symbol_char_by_name(name: &str) -> Option<char> {
    SYMBOL_NAMES
        .iter()
        .find(|&&(n, _)| n == name)
        .map(|&(_, c)| c)
}

// ---------------------------------------------------------------------------
// 矩阵
// ---------------------------------------------------------------------------

/// 矩阵结构（行主序 `cells`：`cells[r * cols + c]`）。
#[derive(Debug, Clone, PartialEq)]
pub struct MatrixExpr {
    /// 行数（≥ 1）。
    pub rows: usize,
    /// 列数（≥ 1）。
    pub cols: usize,
    /// 单元（长度恒为 `rows * cols`；空单元为 [`MathExpr::Row`] 空向量）。
    pub cells: Vec<MathExpr>,
}

/// 多行对齐环境的一行（V3.2 · P0-a 新结构）：`&` 分列，`anchor_col` 为等号锚点列。
#[derive(Debug, Clone, PartialEq)]
pub struct AlignRow {
    /// 该行的单元（按 `&` 分隔）。
    pub cells: Vec<MathExpr>,
    /// 等号所在列号（0 起；无等号 → 0 表示不参与对齐）。
    pub anchor_col: usize,
}

impl MatrixExpr {
    /// 取单元（越界 → `None`）。
    pub fn cell(&self, row: usize, col: usize) -> Option<&MathExpr> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        self.cells.get(row * self.cols + col)
    }

    /// 每行单元迭代（排版引擎行序遍历用）。
    pub fn row_cells(&self, row: usize) -> impl Iterator<Item = &MathExpr> {
        let cols: usize = self.cols;
        let begin: usize = row * cols;
        self.cells.iter().skip(begin).take(cols)
    }
}

// ---------------------------------------------------------------------------
// 表达式
// ---------------------------------------------------------------------------

/// 公式表达式（AST 节点）。
#[derive(Debug, Clone, PartialEq)]
pub enum MathExpr {
    /// 序列（并置；空向量 = 空槽，用于矩阵空单元）。
    Row(Vec<MathExpr>),
    /// 标识符串（`x` / `dy` / `sin` 等字母序列）。
    Ident(String),
    /// 数字串（`2` / `3.14`）。
    Num(String),
    /// 数学符号（字符取自 [`crate::math_symbols`] 符号表；渲染必有字形）。
    Sym(char),
    /// 其他字面字符（`+` / `=` / `(` 等，按字体 cmap 渲染）。
    Text(char),
    /// 上标：`base^sup`。
    Sup(Box<MathExpr>, Box<MathExpr>),
    /// 下标：`base_sub`。
    Sub(Box<MathExpr>, Box<MathExpr>),
    /// 上下标同附：`base_sub^sup`。
    SubSup(Box<MathExpr>, Box<MathExpr>, Box<MathExpr>),
    /// 分式：`Frac(分子, 分母)`。
    Frac(Box<MathExpr>, Box<MathExpr>),
    /// 根号（`index = Some` 时带根指数）。
    Sqrt {
        /// 根指数（`\sqrt[3]{x}` 的 3）。
        index: Option<Box<MathExpr>>,
        /// 被开方体。
        body: Box<MathExpr>,
    },
    /// 大型算子 + 上下限（限位纵向堆叠）。
    BigOp {
        /// 算子种类。
        op: BigOpKind,
        /// 下限（`\sum_{i=1}` 的 `i=1`）。
        sub: Option<Box<MathExpr>>,
        /// 上限（`\sum^{n}` 的 `n`）。
        sup: Option<Box<MathExpr>>,
    },
    /// 矩阵。
    Matrix(MatrixExpr),
    /// 自适应定界符（V3.2 · P0-a 新节点）：`\left( … \right)`。
    Delimited {
        /// 左定界符字符（`.` 表示空定界符）。
        left: char,
        /// 定界内容。
        inner: Box<MathExpr>,
        /// 右定界符字符。
        right: char,
    },
    /// 多行对齐环境（V3.2 · P0-a 新节点）：`\begin{align}…\end{align}`。
    Align {
        /// 行序列（每行含等号锚点列）。
        rows: Vec<AlignRow>,
    },
}

impl MathExpr {
    // -- 叶子构造 ---------------------------------------------------------

    /// 标识符节点。
    pub fn ident(name: impl Into<String>) -> MathExpr {
        MathExpr::Ident(name.into())
    }

    /// 数字节点。
    pub fn num(literal: impl Into<String>) -> MathExpr {
        MathExpr::Num(literal.into())
    }

    /// 符号名 → 节点（表外 → `None`）。
    pub fn symbol(name: &str) -> Option<MathExpr> {
        symbol_char_by_name(name).map(MathExpr::Sym)
    }

    /// 单字符 → 节点：符号表内字符落 [`MathExpr::Sym`]，其余落 [`MathExpr::Text`]。
    ///
    /// 判定复用 [`crate::math_symbols::fallback_gid`]（符号表是渲染兜底表，
    /// 表内字符必有合成字形）。
    pub fn from_char(ch: char) -> MathExpr {
        if fallback_gid(ch).is_some() {
            MathExpr::Sym(ch)
        } else {
            MathExpr::Text(ch)
        }
    }

    // -- 结构构造（builder） ----------------------------------------------

    /// 加上标。
    pub fn sup(self, sup: MathExpr) -> MathExpr {
        MathExpr::Sup(Box::new(self), Box::new(sup))
    }

    /// 加下标。
    pub fn sub(self, sub: MathExpr) -> MathExpr {
        MathExpr::Sub(Box::new(self), Box::new(sub))
    }

    /// 同时加上下标。
    pub fn sub_sup(self, sub: MathExpr, sup: MathExpr) -> MathExpr {
        MathExpr::SubSup(Box::new(self), Box::new(sub), Box::new(sup))
    }

    /// 分式。
    pub fn frac(num: MathExpr, den: MathExpr) -> MathExpr {
        MathExpr::Frac(Box::new(num), Box::new(den))
    }

    /// 无指数根号。
    pub fn sqrt(body: MathExpr) -> MathExpr {
        MathExpr::Sqrt { index: None, body: Box::new(body) }
    }

    /// 带指数根号（`\sqrt[index]{body}`）。
    pub fn sqrt_indexed(index: MathExpr, body: MathExpr) -> MathExpr {
        MathExpr::Sqrt { index: Some(Box::new(index)), body: Box::new(body) }
    }

    /// 大型算子（限位可缺省）。
    pub fn big_op(op: BigOpKind, sub: Option<MathExpr>, sup: Option<MathExpr>) -> MathExpr {
        MathExpr::BigOp { op, sub: sub.map(Box::new), sup: sup.map(Box::new) }
    }

    /// 逐行构造矩阵（矩形校验：各行长度必须一致且非空）。
    pub fn matrix_rows(rows: Vec<Vec<MathExpr>>) -> Result<MathExpr, MathError> {
        if rows.is_empty() {
            return Err(MathError::new(0, "矩阵至少需要一行".to_string()));
        }
        let cols: usize = rows[0].len();
        if cols == 0 {
            return Err(MathError::new(0, "矩阵每行至少需要一个单元".to_string()));
        }
        if let Some(bad) = rows.iter().position(|r| r.len() != cols) {
            return Err(MathError::new(
                0,
                format!("矩阵第 {} 行有 {} 个单元，与首行 {} 个不一致（须为矩形）", bad + 1, rows[bad].len(), cols),
            ));
        }
        let mut cells: Vec<MathExpr> = Vec::with_capacity(rows.len() * cols);
        for row in rows {
            cells.extend(row);
        }
        Ok(MathExpr::Matrix(MatrixExpr { rows: cells.len() / cols, cols, cells }))
    }

    /// 按 rows × cols 与行主序单元构造矩阵（单元数必须等于 rows × cols）。
    pub fn matrix_cells(rows: usize, cols: usize, cells: Vec<MathExpr>) -> Result<MathExpr, MathError> {
        if rows == 0 || cols == 0 {
            return Err(MathError::new(0, "矩阵行列数必须 ≥ 1".to_string()));
        }
        if cells.len() != rows * cols {
            return Err(MathError::new(
                0,
                format!("矩阵 {}×{} 需要 {} 个单元，实得 {}", rows, cols, rows * cols, cells.len()),
            ));
        }
        Ok(MathExpr::Matrix(MatrixExpr { rows, cols, cells }))
    }

    // -- 字面解析 ---------------------------------------------------------

    /// LaTeX 风格记法 → AST。
    ///
    /// 支持：`\frac{a}{b}`、`\sqrt{x}`、`\sqrt[3]{x}`、`base_sub^sup`、
    /// `\sum` / `\prod` / `\int` + 上下限、`\matrix{a & b \\ c & d}`、
    /// 符号名命令（`\alpha` / `\infty`）、函数名命令（`\sin`）、
    /// 分组 `{...}`、字母 / 数字 / 运算符字面。空白字符被忽略。
    ///
    /// # Errors
    /// 未知命令、缺参数、非矩形矩阵、嵌套超限等 → [`MathError`]（带字符位置）。
    pub fn parse(src: &str) -> Result<MathExpr, MathError> {
        crate::math_parse::parse(src).map_err(|e| e.to_legacy())
    }
}

// ---------------------------------------------------------------------------
// 错误
// ---------------------------------------------------------------------------

/// 公式记法解析错误（字符级位置 + 说人话的消息）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MathError {
    /// 出错字符位置（`chars()` 序；0 起）。
    pub pos: usize,
    /// 消息。
    pub message: String,
}

impl MathError {
    /// 构造错误。
    pub fn new(pos: usize, message: impl Into<String>) -> MathError {
        MathError { pos, message: message.into() }
    }
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "公式第 {} 字符：{}", self.pos, self.message)
    }
}

impl std::error::Error for MathError {}

/// 表外单字符命令兜底（当前无表外项，恒 `None`——保留扩展位）。
pub(crate) fn symbol_char_strict(_name: &str) -> Option<char> {
    None
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    /// 结构 1：上标。
    #[test]
    fn parse_superscript() {
        let e: MathExpr = MathExpr::parse("x^2").expect("x^2 可解析");
        assert_eq!(
            e,
            MathExpr::Sup(Box::new(MathExpr::ident("x")), Box::new(MathExpr::num("2")))
        );
    }

    /// 结构 1：下标。
    #[test]
    fn parse_subscript() {
        let e: MathExpr = MathExpr::parse("x_1").expect("x_1 可解析");
        assert_eq!(
            e,
            MathExpr::Sub(Box::new(MathExpr::ident("x")), Box::new(MathExpr::num("1")))
        );
    }

    /// 结构 1：上下标同附 + 分组下标（`x_{n+1}`）。
    #[test]
    fn parse_subsup_with_group() {
        let e: MathExpr = MathExpr::parse("a_{n+1}^2").expect("a_{n+1}^2 可解析");
        match e {
            MathExpr::SubSup(base, sub, sup) => {
                assert_eq!(*base, MathExpr::ident("a"));
                assert_eq!(
                    *sub,
                    MathExpr::Row(vec![
                        MathExpr::ident("n"),
                        MathExpr::Text('+'),
                        MathExpr::num("1"),
                    ])
                );
                assert_eq!(*sup, MathExpr::num("2"));
            }
            other => panic!("期望 SubSup，实得 {other:?}"),
        }
    }

    /// 结构 2：分式（符号名 dy / dx 走符号表外的字母 → Ident）。
    #[test]
    fn parse_fraction() {
        let e: MathExpr = MathExpr::parse("\\frac{dy}{dx}").expect("\\frac 可解析");
        assert_eq!(
            e,
            MathExpr::frac(MathExpr::ident("dy"), MathExpr::ident("dx"))
        );
    }

    /// 结构 3：根号（无指数 / 带指数）。
    #[test]
    fn parse_sqrt_and_indexed_sqrt() {
        let plain: MathExpr = MathExpr::parse("\\sqrt{x+1}").expect("\\sqrt 可解析");
        assert_eq!(
            plain,
            MathExpr::sqrt(MathExpr::Row(vec![
                MathExpr::ident("x"),
                MathExpr::Text('+'),
                MathExpr::num("1"),
            ]))
        );
        let indexed: MathExpr = MathExpr::parse("\\sqrt[3]{x}").expect("\\sqrt[3] 可解析");
        assert_eq!(indexed, MathExpr::sqrt_indexed(MathExpr::num("3"), MathExpr::ident("x")));
    }

    /// 结构 4：大型算子 + 限位（∑ 的 `_{i=1}^{n}`）。
    #[test]
    fn parse_big_op_with_limits() {
        let e: MathExpr = MathExpr::parse("\\sum_{i=1}^{n}").expect("\\sum 可解析");
        match e {
            MathExpr::BigOp { op, sub, sup } => {
                assert_eq!(op, BigOpKind::Sum);
                assert!(sub.is_some(), "下限必须绑定到算子（限位，不是普通下标）");
                assert!(sup.is_some(), "上限必须绑定到算子");
                assert_eq!(*sup.expect("上限"), MathExpr::ident("n"));
            }
            other => panic!("期望 BigOp，实得 {other:?}"),
        }
        // ∫ 带上下限
        let i: MathExpr = MathExpr::parse("\\int_{0}^{1}").expect("\\int 可解析");
        assert!(matches!(i, MathExpr::BigOp { op: BigOpKind::Integral, .. }));
    }

    /// 结构 5：矩阵（2×2）。
    #[test]
    fn parse_matrix() {
        let e: MathExpr = MathExpr::parse("\\matrix{a & b \\\\ c & d}").expect("\\matrix 可解析");
        match e {
            MathExpr::Matrix(m) => {
                assert_eq!((m.rows, m.cols), (2, 2));
                assert_eq!(m.cell(0, 0), Some(&MathExpr::ident("a")));
                assert_eq!(m.cell(0, 1), Some(&MathExpr::ident("b")));
                assert_eq!(m.cell(1, 0), Some(&MathExpr::ident("c")));
                assert_eq!(m.cell(1, 1), Some(&MathExpr::ident("d")));
            }
            other => panic!("期望 Matrix，实得 {other:?}"),
        }
    }

    /// 复合：符号名 + 分式 + 上下标（symbols.rs 主公式的等价重写）。
    #[test]
    fn parse_symbols_equivalent_notation() {
        let e: MathExpr = MathExpr::parse("f'(x) = \\frac{dy}{dx} = 2x").expect("复合公式可解析");
        // 顶层是并置序列（5 个以上原子）。
        match e {
            MathExpr::Row(items) => assert!(items.len() >= 5, "并置原子数 {}", items.len()),
            other => panic!("期望 Row，实得 {other:?}"),
        }
        // 符号名 → 符号节点。
        let s: MathExpr = MathExpr::parse("\\infty").expect("\\infty 可解析");
        assert_eq!(s, MathExpr::Sym('∞'));
        assert_eq!(
            MathExpr::symbol("alpha").expect("alpha 在符号名表"),
            MathExpr::Sym('α')
        );
    }

    /// 符号名表的每个字符都必须能被**字体系统**渲染（永不出豆腐块）。
    ///
    /// V3.3 三层优先级：手绘符号表（最后兜底）或内置 OFL 兜底字体 cmap 任一命中
    /// 即可。ζ/η 等本轮改由内置 PrismMathFallback 提供（手绘表已按用户裁定回滚），
    /// 故断言口径从「仅查符号表」升级为「符号表 ∪ 内置字体 cmap」——判据不弱化。
    #[test]
    fn symbol_names_all_renderable() {
        let fallback_font = crate::ttf::Font::parse(crate::FONT_MATH_FALLBACK)
            .expect("内置兜底字体须可解析");
        for &(name, ch) in SYMBOL_NAMES {
            let synthesized = fallback_gid(ch).is_some();
            let in_font = fallback_font.glyph_index(ch).is_some_and(|g| g != 0);
            assert!(
                synthesized || in_font,
                "符号名 '{name}' 的字符 '{ch}' 既不在手绘符号表，也不在内置兜底字体 cmap"
            );
        }
    }

    /// 错误路径：缺参数 / 未知命令 / 非矩形矩阵 / 嵌套超限。
    #[test]
    fn parse_errors_are_diagnostic() {
        assert!(MathExpr::parse("\\frac{a}").is_err(), "缺分母须报错");
        let e: MathError = MathExpr::parse("\\foo").expect_err("未知命令须报错");
        assert!(e.message.contains("未知命令"), "消息 {}", e.message);
        let bad: MathError = MathExpr::parse("\\matrix{a & b \\\\ c}").expect_err("非矩形须报错");
        assert!(bad.message.contains("矩形"), "消息 {}", bad.message);
        assert!(MathExpr::parse("x^").is_err(), "上标缺参数须报错");
        assert!(MathExpr::parse("a \\\\ b").is_err(), "矩阵外的行分隔须报错");
        assert!(MathExpr::parse("x]").is_err(), "裸露的 ']' 须报错");
        // 深嵌套不 panic（返回错误）。
        let deep: String = format!("{}{}", "\\frac{1}{".repeat(40), "}".repeat(4));
        assert!(MathExpr::parse(&deep).is_err(), "嵌套超限须报错而非 panic");
    }

    /// 矩阵构造器校验（行主序单元数）。
    #[test]
    fn matrix_builders_validate() {
        let m: MathExpr = MathExpr::matrix_cells(
            2,
            2,
            vec![
                MathExpr::num("1"),
                MathExpr::num("2"),
                MathExpr::num("3"),
                MathExpr::num("4"),
            ],
        )
        .expect("2×2 单元数正确");
        match m {
            MathExpr::Matrix(mx) => {
                assert_eq!((mx.rows, mx.cols), (2, 2));
                assert_eq!(mx.row_cells(1).count(), 2);
                assert_eq!(mx.cell(2, 0), None, "越界 → None");
            }
            other => panic!("期望 Matrix，实得 {other:?}"),
        }
        assert!(MathExpr::matrix_cells(2, 2, vec![MathExpr::num("1")]).is_err());
        assert!(MathExpr::matrix_rows(vec![vec![], vec![]]).is_err());
    }

    /// G6：新增符号名解析出的字符必须全部在程序化回退表内，且 `\rho`
    /// 经解析 → AST → 字形链路不出 tofu。
    #[test]
    fn v34_g6_symbol_names_resolve_to_backed_codepoints() {
        for name in [
            "nu", "xi", "rho", "tau", "chi",
            "mathbbC", "mathbbR", "Re", "Im", "nabla", "cdots", "prime", "langle", "rangle",
        ] {
            let ch = symbol_char_by_name(name).unwrap_or_else(|| panic!("{name} 未登记"));
            assert!(
                crate::math_symbols::fallback_gid(ch).is_some(),
                "{name} → {ch} 必须有合成字形（禁止 tofu）"
            );
        }
        let expr = MathExpr::parse("\\rho").expect("\\rho 必须可解析");
        assert_eq!(expr, MathExpr::Sym('ρ'));
    }
}
