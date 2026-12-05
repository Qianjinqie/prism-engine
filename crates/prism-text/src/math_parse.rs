//! LaTeX 子集记号解析器（V3.2 · P0-a）：字面串 → [`MathExpr`]。
//!
//! # 来源与兼容契约（C-1）
//! 本文件从 `math_ast.rs` **迁移**原 `NotationParser`（V2-j），解析语义逐字节
//! 保留：`MathExpr::parse` 改为转发到 [`parse`]，旧调用点与旧测试零改动。
//! 新语法只产生**新 AST 节点**（[`MathExpr::Delimited`] / [`MathExpr::Align`]），
//! 旧语法串的解析结果与 V3.1.2 逐字节同（由 `math_ast.rs` 旧测试网锁定）。
//!
//! # P0-a 闭合语法清单
//! | 输入 | 节点 |
//! |---|---|
//! | `\frac{}{}` / `\sqrt[]{}` / `\sum_{}^{}` | `Frac` / `Sqrt` / `BigOp` |
//! | `^` `_` `^_` | `Sup` / `Sub` / `SubSup` |
//! | `\matrix{a & b \\ c & d}`（旧） | `Matrix` |
//! | `\begin{matrix}…\end{matrix}`（新） | `Matrix` |
//! | `\left( … \right)`（新） | `Delimited` |
//! | `\begin{align} a &= b \\ … \end{align}`（新） | `Align` |
//! | `\arg \sin \lim \log`（新正体标记） | `Ident` + 正体角色（排版侧识别） |
//!
//! # 确定性
//! 同串两次解析同 AST；错误返回带行列号（1 起）+ 字符偏移（0 起）的结构化
//! [`ParseError`]，绝不 panic；深度上限 [`MAX_PARSE_DEPTH`]。

use crate::math_ast::{
    is_function_name, symbol_char_strict, BigOpKind, MathError, MathExpr, AlignRow,
    MAX_PARSE_DEPTH,
};

// ---------------------------------------------------------------------------
// 结构化错误
// ---------------------------------------------------------------------------

/// 解析错误类别（机械可判定；配合 [`ParseError`] 的人话消息）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// 花括号 / 定界符不平衡。
    UnbalancedBrace {
        /// 期望闭合的开字符。
        open: char,
    },
    /// 未知反斜杠命令。
    UnknownCommand(String),
    /// 必选参数缺失。
    MissingArg(&'static str),
    /// 嵌套深度超限。
    DepthExceeded(usize),
    /// 矩阵非矩形。
    NonRectMatrix {
        /// 出错行（1 起）。
        row: usize,
        /// 实得单元数。
        got: usize,
        /// 期望单元数。
        want: usize,
    },
    /// 串尾多余字符。
    TrailingChars,
    /// `\begin` / `\end` 不匹配或缺配对。
    BadEnvironment(String),
}

/// 结构化解析错误：行列号（1 起，人类可读）+ 字符偏移（0 起，机器用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 行号（1 起）。
    pub line: usize,
    /// 列号（1 起，按 char 计，非字节）。
    pub column: usize,
    /// 字符偏移（0 起，兼容旧 `MathError.pos`）。
    pub offset: usize,
    /// 错误类别（结构化判定用）。
    pub kind: ParseErrorKind,
    /// 人话消息（逐字兼容旧 `MathError.message`）。
    pub message: String,
}

impl ParseError {
    /// 由解析器当前位置构造错误（行列号由字符流重算，不参与解析决策）。
    fn at(p: &NotationParser, kind: ParseErrorKind, message: impl Into<String>) -> Self {
        let (line, column) = line_col_at(&p.chars, p.pos);
        ParseError { line, column, offset: p.pos, kind, message: message.into() }
    }

    /// 在指定偏移构造错误（矩阵块整体定位用）。
    fn at_offset(
        p: &NotationParser,
        offset: usize,
        kind: ParseErrorKind,
        message: impl Into<String>,
    ) -> Self {
        let (line, column) = line_col_at(&p.chars, offset);
        ParseError { line, column, offset, kind, message: message.into() }
    }

    /// 转成旧错误（仅取偏移 + 消息；调用方零改动）。
    pub fn to_legacy(&self) -> MathError {
        MathError::new(self.offset, self.message.clone())
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "公式第 {} 行第 {} 列：{}", self.line, self.column, self.message)
    }
}

impl std::error::Error for ParseError {}

/// 扫描字符流得到 `offset` 处的 (行, 列)（均 1 起）。
fn line_col_at(chars: &[char], offset: usize) -> (usize, usize) {
    let mut line: usize = 1;
    let mut column: usize = 1;
    for &ch in chars.iter().take(offset) {
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

// ---------------------------------------------------------------------------
// 公开入口
// ---------------------------------------------------------------------------

/// LaTeX 子集字符串 → AST（新主入口；`MathExpr::parse` 转发到此）。
pub fn parse(src: &str) -> Result<MathExpr, ParseError> {
    let mut p: NotationParser = NotationParser::new(src);
    let expr: MathExpr = p.parse_seq()?;
    p.skip_spaces();
    if let Some(c) = p.peek() {
        return Err(ParseError::at(
            &p,
            ParseErrorKind::TrailingChars,
            format!("多余的字符 '{c}'（无法归入任何公式结构）"),
        ));
    }
    Ok(expr)
}

// ---------------------------------------------------------------------------
// 递归下降解析器
// ---------------------------------------------------------------------------

/// 递归下降记号解析器（字符流 + 位置 + 深度 + 环境终止词栈）。
struct NotationParser {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    column: usize,
    depth: usize,
    /// 当前环境的终止命令（`\left` → `right`，`\begin` → `end`）；
    /// 仅环境内部把 `\right` / `\end` 当序列终止符——顶层仍按旧语义报错。
    stop_words: Vec<&'static str>,
}

impl NotationParser {
    fn new(src: &str) -> Self {
        NotationParser {
            chars: src.chars().collect(),
            pos: 0,
            line: 1,
            column: 1,
            depth: 0,
            stop_words: Vec::new(),
        }
    }

    /// 前进一个字符并维护行列号（解析决策只看 `pos`，行列号纯伴随）。
    fn bump(&mut self) -> Option<char> {
        let c: Option<char> = self.chars.get(self.pos).copied();
        if let Some(ch) = c {
            self.pos += 1;
            if ch == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }
        c
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.chars.get(self.pos + k).copied()
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.bump();
        }
    }

    /// 当前位置是否是指定命令（反斜杠 + 名字 + 名字后非字母）。
    fn at_command(&self, name: &str) -> bool {
        if self.peek() != Some('\\') {
            return false;
        }
        let mut k: usize = 1;
        for want in name.chars() {
            if self.peek_at(k) != Some(want) {
                return false;
            }
            k += 1;
        }
        !matches!(self.peek_at(k), Some(c) if c.is_ascii_alphabetic())
    }

    /// 消费一条命令（调用前已确认 `at_command`），返回名字起点偏移。
    fn consume_command(&mut self) -> usize {
        let start: usize = self.pos;
        self.bump(); // '\'
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.bump();
        }
        start
    }

    /// 序列终止判定：串尾 / `}` / `]` / `&` / 行分隔 `\\` / 当前环境的终止命令。
    fn at_seq_end(&self) -> bool {
        match self.peek() {
            None | Some('}') | Some(']') | Some('&') => true,
            Some('\\') => {
                self.peek_at(1) == Some('\\')
                    || self.stop_words.last().is_some_and(|w| self.at_command(w))
            }
            _ => false,
        }
    }

    /// 解析序列（并置原子直到终止符；单原子不加 `Row` 包装）。
    fn parse_seq(&mut self) -> Result<MathExpr, ParseError> {
        let mut items: Vec<MathExpr> = Vec::new();
        loop {
            self.skip_spaces();
            if self.at_seq_end() {
                break;
            }
            items.push(self.parse_atom()?);
        }
        Ok(if items.len() == 1 {
            items.pop().unwrap_or(MathExpr::Row(Vec::new()))
        } else {
            MathExpr::Row(items)
        })
    }

    /// 原子 = 基座 + 可选上下标；大型算子的上下标折叠为**限位**。
    fn parse_atom(&mut self) -> Result<MathExpr, ParseError> {
        if self.depth >= MAX_PARSE_DEPTH {
            return Err(ParseError::at(
                self,
                ParseErrorKind::DepthExceeded(MAX_PARSE_DEPTH),
                format!("公式嵌套超过 {MAX_PARSE_DEPTH} 层（防御性上限）"),
            ));
        }
        self.depth += 1;
        let base: MathExpr = self.parse_base()?;
        let mut sub: Option<MathExpr> = None;
        let mut sup: Option<MathExpr> = None;
        loop {
            self.skip_spaces();
            match self.peek() {
                Some('_') if sub.is_none() => {
                    self.bump();
                    sub = Some(self.parse_script_arg()?);
                }
                Some('^') if sup.is_none() => {
                    self.bump();
                    sup = Some(self.parse_script_arg()?);
                }
                _ => break,
            }
        }
        self.depth -= 1;
        Ok(match (base, sub, sup) {
            (MathExpr::BigOp { op, .. }, s, p) => MathExpr::BigOp {
                op,
                sub: s.map(Box::new),
                sup: p.map(Box::new),
            },
            (b, None, None) => b,
            (b, Some(s), None) => MathExpr::Sub(Box::new(b), Box::new(s)),
            (b, None, Some(p)) => MathExpr::Sup(Box::new(b), Box::new(p)),
            (b, Some(s), Some(p)) => MathExpr::SubSup(Box::new(b), Box::new(s), Box::new(p)),
        })
    }

    /// 基座原子（不含上下标）。
    fn parse_base(&mut self) -> Result<MathExpr, ParseError> {
        self.skip_spaces();
        match self.peek() {
            None => Err(ParseError::at(self, ParseErrorKind::MissingArg("表达式"), "缺少表达式")),
            Some('{') => {
                self.bump();
                let e: MathExpr = self.parse_seq()?;
                self.expect_char('}')?;
                Ok(e)
            }
            Some('\\') => self.parse_command(),
            Some(c)
                if c.is_ascii_digit()
                    || (c == '.' && matches!(self.peek_at(1), Some(d) if d.is_ascii_digit())) =>
            {
                let mut s: String = String::new();
                while let Some(d) = self.peek() {
                    if d.is_ascii_digit() || (d == '.' && !s.contains('.')) {
                        s.push(d);
                        self.bump();
                    } else {
                        break;
                    }
                }
                Ok(MathExpr::Num(s))
            }
            Some(c) if c.is_ascii_alphabetic() => {
                let mut s: String = String::new();
                while let Some(d) = self.peek() {
                    if d.is_ascii_alphabetic() {
                        s.push(d);
                        self.bump();
                    } else {
                        break;
                    }
                }
                Ok(MathExpr::Ident(s))
            }
            Some(c) => {
                self.bump();
                Ok(MathExpr::from_char(c))
            }
        }
    }

    /// 上下标参数：`{...}` 分组或单个基座原子。
    fn parse_script_arg(&mut self) -> Result<MathExpr, ParseError> {
        self.skip_spaces();
        match self.peek() {
            None => Err(ParseError::at(
                self,
                ParseErrorKind::MissingArg("上下标参数"),
                "上下标缺少参数",
            )),
            Some('{') => {
                self.bump();
                let e: MathExpr = self.parse_seq()?;
                self.expect_char('}')?;
                Ok(e)
            }
            _ => self.parse_base(),
        }
    }

    /// 必选参数（`\frac` / `\sqrt` 的被开方体）：`{...}` 分组或单原子。
    fn parse_arg(&mut self, what: &'static str) -> Result<MathExpr, ParseError> {
        self.skip_spaces();
        if self.peek().is_none() {
            return Err(ParseError::at(
                self,
                ParseErrorKind::MissingArg(what),
                format!("{what} 缺失"),
            ));
        }
        self.parse_script_arg()
    }

    fn expect_char(&mut self, want: char) -> Result<(), ParseError> {
        self.skip_spaces();
        match self.peek() {
            Some(c) if c == want => {
                self.bump();
                Ok(())
            }
            Some(c) => Err(ParseError::at(
                self,
                ParseErrorKind::UnbalancedBrace { open: want },
                format!("期望 '{want}'，却遇到 '{c}'"),
            )),
            None => Err(ParseError::at(
                self,
                ParseErrorKind::UnbalancedBrace { open: want },
                format!("缺少 '{want}'（到记法末尾仍未闭合）"),
            )),
        }
    }

    /// 反斜杠命令：结构命令 / 环境 / 定界符 / 符号 / 函数名。
    fn parse_command(&mut self) -> Result<MathExpr, ParseError> {
        let start: usize = self.pos;
        self.bump(); // 跳过 '\'
        if self.peek() == Some('\\') {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::BadEnvironment("行分隔符".to_string()),
                "行分隔符 '\\\\' 只能出现在 \\matrix 块内".to_string(),
            ));
        }
        let mut name: String = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                name.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if name.is_empty() {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::UnknownCommand(String::new()),
                "孤立的反斜杠（'\\' 后缺命令名）".to_string(),
            ));
        }
        match name.as_str() {
            "frac" => {
                let num: MathExpr = self.parse_arg("\\frac 的分子")?;
                let den: MathExpr = self.parse_arg("\\frac 的分母")?;
                Ok(MathExpr::frac(num, den))
            }
            "sqrt" => {
                self.skip_spaces();
                let index: Option<Box<MathExpr>> = if self.peek() == Some('[') {
                    self.bump();
                    let e: MathExpr = self.parse_seq()?;
                    self.expect_char(']')?;
                    Some(Box::new(e))
                } else {
                    None
                };
                let body: MathExpr = self.parse_arg("\\sqrt 的被开方体")?;
                Ok(MathExpr::Sqrt { index, body: Box::new(body) })
            }
            "matrix" => self.parse_matrix(start),
            "left" => self.parse_delimited(start),
            "begin" => self.parse_environment(start),
            "right" | "end" => Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::BadEnvironment(name.clone()),
                format!("'{name}' 没有配对的 \\left / \\begin 环境"),
            )),
            _ => {
                if let Some(op) = BigOpKind::from_name(&name) {
                    Ok(MathExpr::BigOp { op, sub: None, sup: None })
                } else if let Some(e) = MathExpr::symbol(&name) {
                    Ok(e)
                } else if is_function_name(&name) {
                    Ok(MathExpr::Ident(name))
                } else if let Some(c) = symbol_char_strict(&name) {
                    Ok(MathExpr::Sym(c))
                } else {
                    Err(ParseError::at_offset(
                        self,
                        start,
                        ParseErrorKind::UnknownCommand(name.clone()),
                        format!(
                            "未知命令 '\\{name}'（支持结构命令 frac / sqrt / matrix / left / right / begin / sum / prod / int、希腊字母名与符号名表）"
                        ),
                    ))
                }
            }
        }
    }

    /// `\matrix{ a & b \\ c & d }`：单元 `&` 分隔、行 `\\` 分隔（旧语法保留）。
    fn parse_matrix(&mut self, start: usize) -> Result<MathExpr, ParseError> {
        self.skip_spaces();
        if self.peek() != Some('{') {
            return Err(ParseError::at(
                self,
                ParseErrorKind::BadEnvironment("matrix".to_string()),
                "\\matrix 后须跟 '{'（如 \\matrix{a & b \\\\ c & d}）".to_string(),
            ));
        }
        self.bump();
        let rows: Vec<Vec<MathExpr>> = self.parse_cells(None, start)?;
        self.finish_matrix(rows, start)
    }

    /// 单元矩阵：读 `&` / `\\` 分隔的单元，直到 `}`（brace）或 `\end{env}`（env）。
    fn parse_cells(
        &mut self,
        env: Option<&str>,
        start: usize,
    ) -> Result<Vec<Vec<MathExpr>>, ParseError> {
        let mut rows: Vec<Vec<MathExpr>> = vec![Vec::new()];
        loop {
            let cell: MathExpr = self.parse_seq()?;
            if let Some(last) = rows.last_mut() {
                last.push(cell);
            }
            self.skip_spaces();
            match self.peek() {
                Some('&') => {
                    self.bump();
                }
                Some('}') if env.is_none() => {
                    self.bump();
                    break;
                }
                Some('\\') if self.peek_at(1) == Some('\\') => {
                    self.bump();
                    self.bump();
                    rows.push(Vec::new());
                }
                Some('\\') if env.is_some() && self.at_command("end") => break,
                None => {
                    return Err(ParseError::at_offset(
                        self,
                        start,
                        ParseErrorKind::UnbalancedBrace { open: '}' },
                        match env {
                            Some(_) => "\\begin 块缺少对应的 \\end（到记法末尾仍未闭合）".to_string(),
                            None => "\\matrix 缺少右花括号 '}'（到记法末尾仍未闭合）".to_string(),
                        },
                    ));
                }
                Some(c) => {
                    return Err(ParseError::at(
                        self,
                        ParseErrorKind::BadEnvironment(env.unwrap_or("matrix").to_string()),
                        format!("{c}：单元用 & 分隔，行用 \\\\ 分隔"),
                    ));
                }
            }
        }
        Ok(rows)
    }

    /// 矩形校验 + 构造 `Matrix`（错误定位指向命令起点）。
    fn finish_matrix(
        &self,
        rows: Vec<Vec<MathExpr>>,
        start: usize,
    ) -> Result<MathExpr, ParseError> {
        let cols: usize = rows[0].len();
        if cols == 0 {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::NonRectMatrix { row: 1, got: 0, want: 1 },
                "\\matrix 每行至少需要一个单元".to_string(),
            ));
        }
        if let Some(bad) = rows.iter().position(|r| r.len() != cols) {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::NonRectMatrix { row: bad + 1, got: rows[bad].len(), want: cols },
                format!(
                    "\\matrix 不是矩形：第 {} 行有 {} 个单元，首行有 {} 个",
                    bad + 1,
                    rows[bad].len(),
                    cols
                ),
            ));
        }
        MathExpr::matrix_rows(rows)
            .map_err(|e| ParseError::at_offset(self, start, ParseErrorKind::NonRectMatrix { row: 1, got: cols, want: cols }, e.message))
    }

    /// `\left( … \right)`：定界符 + 内部表达式 + 配对定界符。
    fn parse_delimited(&mut self, start: usize) -> Result<MathExpr, ParseError> {
        let left: char = self.parse_delim_char()?;
        self.stop_words.push("right");
        let inner: MathExpr = self.parse_seq()?;
        if !self.at_command("right") {
            self.stop_words.pop();
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::UnbalancedBrace { open: left },
                "\\left 缺少配对的 \\right（到记法末尾仍未闭合）".to_string(),
            ));
        }
        self.consume_command();
        let right: char = self.parse_delim_char()?;
        self.stop_words.pop();
        Ok(MathExpr::Delimited { left, inner: Box::new(inner), right })
    }

    /// 读取一个定界符字符（`.` = 空定界符；`\{` / `\}` = 花括号字面）。
    fn parse_delim_char(&mut self) -> Result<char, ParseError> {
        self.skip_spaces();
        match self.peek() {
            None => Err(ParseError::at(
                self,
                ParseErrorKind::MissingArg("定界符"),
                "定界符缺失",
            )),
            Some('.') => {
                self.bump();
                Ok('.')
            }
            Some('\\') if self.peek_at(1) == Some('{') => {
                self.bump();
                self.bump();
                Ok('{')
            }
            Some('\\') if self.peek_at(1) == Some('}') => {
                self.bump();
                self.bump();
                Ok('}')
            }
            Some(c) => {
                self.bump();
                Ok(c)
            }
        }
    }

    /// `\begin{matrix}` / `\begin{align}` … `\end{...}`。
    fn parse_environment(&mut self, start: usize) -> Result<MathExpr, ParseError> {
        self.skip_spaces();
        if self.peek() != Some('{') {
            return Err(ParseError::at(
                self,
                ParseErrorKind::BadEnvironment("begin".to_string()),
                "\\begin 后须跟 '{环境名}'（如 \\begin{matrix}）".to_string(),
            ));
        }
        self.bump();
        let mut env: String = String::new();
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            env.push(self.bump().expect("peek 已确认存在"));
        }
        self.expect_char('}')?;
        match env.as_str() {
            "matrix" => {
                self.stop_words.push("end");
                let rows: Vec<Vec<MathExpr>> = self.parse_cells(Some("matrix"), start)?;
                self.consume_end(&env, start)?;
                self.stop_words.pop();
                self.finish_matrix(rows, start)
            }
            "align" => self.parse_align(start),
            other => Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::BadEnvironment(other.to_string()),
                format!("不支持的环境 '{other}'（支持 matrix / align）"),
            )),
        }
    }

    /// 消费 `\end{env}` 并核对环境名。
    fn consume_end(&mut self, env: &str, start: usize) -> Result<(), ParseError> {
        if !self.at_command("end") {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::BadEnvironment(env.to_string()),
                format!("\\begin{{{env}}} 缺少 \\end{{{env}}}"),
            ));
        }
        self.consume_command();
        self.skip_spaces();
        if self.peek() != Some('{') {
            return Err(ParseError::at(
                self,
                ParseErrorKind::BadEnvironment(env.to_string()),
                "\\end 后须跟 '{环境名}'".to_string(),
            ));
        }
        self.bump();
        let mut got: String = String::new();
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            got.push(self.bump().expect("peek 已确认存在"));
        }
        self.expect_char('}')?;
        if got != env {
            return Err(ParseError::at_offset(
                self,
                start,
                ParseErrorKind::BadEnvironment(format!("{env}≠{got}")),
                format!("\\begin{{{env}}} 与 \\end{{{got}}} 不匹配"),
            ));
        }
        Ok(())
    }

    /// `\begin{align} a &= b \\ c &= d+e \end{align}`：多余行序列 + 等号锚点列。
    fn parse_align(&mut self, start: usize) -> Result<MathExpr, ParseError> {
        self.stop_words.push("end");
        let mut rows: Vec<AlignRow> = Vec::new();
        loop {
            self.skip_spaces();
            if self.at_command("end") {
                break;
            }
            if self.peek().is_none() {
                self.stop_words.pop();
                return Err(ParseError::at_offset(
                    self,
                    start,
                    ParseErrorKind::BadEnvironment("align".to_string()),
                    "\\begin{align} 缺少 \\end{align}",
                ));
            }
            let mut cells: Vec<MathExpr> = Vec::new();
            loop {
                let cell: MathExpr = self.parse_seq()?;
                cells.push(cell);
                self.skip_spaces();
                match self.peek() {
                    Some('&') => {
                        self.bump();
                    }
                    Some('\\') if self.peek_at(1) == Some('\\') => {
                        self.bump();
                        self.bump();
                        break;
                    }
                    _ if self.at_command("end") => break,
                    None => break,
                    Some(c) => {
                        self.stop_words.pop();
                        return Err(ParseError::at(
                            self,
                            ParseErrorKind::BadEnvironment("align".to_string()),
                            format!("align 内意外字符 '{c}'（单元用 & 分隔，行用 \\\\ 分隔）"),
                        ));
                    }
                }
            }
            let anchor_col: usize = find_anchor(&cells);
            rows.push(AlignRow { cells, anchor_col });
        }
        self.consume_end("align", start)?;
        self.stop_words.pop();
        Ok(MathExpr::Align { rows })
    }
}

/// 找首个含顶层等号 `=` 的单元列号（无等号 → 0，表示不参与对齐）。
fn find_anchor(cells: &[MathExpr]) -> usize {
    for (i, cell) in cells.iter().enumerate() {
        if cell_has_equal(cell) {
            return i;
        }
    }
    0
}

/// 单元是否含顶层等号（递归展开 `Row`，不深入分式 / 根号内部）。
fn cell_has_equal(e: &MathExpr) -> bool {
    match e {
        MathExpr::Text('=') | MathExpr::Sym('=') => true,
        MathExpr::Row(items) => items.iter().any(cell_has_equal),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_regular;
    use crate::math_layout::{layout_math_sized, MathLayout};

    fn ast(src: &str) -> MathExpr {
        parse(src).unwrap_or_else(|e| panic!("'{src}' 解析失败：{e}"))
    }

    /// 语法映射表：上下标 / 分式 / 根号 / 大算子（旧语法，兼容基线）。
    #[test]
    fn mapping_legacy_structures() {
        assert!(matches!(ast("x^2"), MathExpr::Sup(..)));
        assert!(matches!(ast("x_1"), MathExpr::Sub(..)));
        assert!(matches!(ast("a_1^2"), MathExpr::SubSup(..)));
        assert!(matches!(ast("\\frac{a}{b}"), MathExpr::Frac(..)));
        assert!(matches!(ast("\\sqrt[3]{x}"), MathExpr::Sqrt { .. }));
        assert!(matches!(ast("\\sum_{i=1}^{n}"), MathExpr::BigOp { .. }));
        assert!(matches!(ast("\\int_{0}^{1}"), MathExpr::BigOp { .. }));
    }

    /// 语法映射表：`\matrix` 旧语法 + `\begin{matrix}` 新语法都落 Matrix。
    #[test]
    fn mapping_matrix_both_syntaxes() {
        let old = ast("\\matrix{a & b \\\\ c & d}");
        let new = ast("\\begin{matrix} a & b \\\\ c & d \\end{matrix}");
        assert_eq!(old, new, "新旧 matrix 语法须得同 AST");
        assert!(matches!(new, MathExpr::Matrix(..)));
    }

    /// 语法映射表：`\left( … \right)` → Delimited（新节点）。
    #[test]
    fn mapping_delimited() {
        let e = ast("\\left( \\frac{a}{b} \\right)");
        match e {
            MathExpr::Delimited { left, inner, right } => {
                assert_eq!((left, right), ('(', ')'));
                assert!(matches!(*inner, MathExpr::Frac(..)));
            }
            other => panic!("期望 Delimited，实得 {other:?}"),
        }
        // 绝对值定界符 + 空右定界符。
        assert!(matches!(ast("\\left| x \\right|"), MathExpr::Delimited { left: '|', right: '|', .. }));
        assert!(matches!(ast("\\left. x \\right)"), MathExpr::Delimited { left: '.', right: ')', .. }));
    }

    /// 语法映射表：`\begin{align}` → Align + 等号锚点列。
    #[test]
    fn mapping_align_with_anchor() {
        let e = ast("\\begin{align} a &= b \\\\ c &= d+e \\end{align}");
        match e {
            MathExpr::Align { rows } => {
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].anchor_col, 1, "a &= b 的等号在第 1 列");
                assert_eq!(rows[1].anchor_col, 1, "c &= d+e 的等号在第 1 列");
            }
            other => panic!("期望 Align，实得 {other:?}"),
        }
    }

    /// 语法映射表：正体算子名（`\arg \sin \lim \log`）→ Ident（role 由排版侧识别）。
    #[test]
    fn mapping_upright_operators() {
        for name in ["arg", "sin", "lim", "log"] {
            let e = ast(&format!("\\{name}"));
            assert_eq!(e, MathExpr::Ident(name.to_string()), "\\{name} 须为 Ident");
        }
    }

    /// 端到端正向：新语法经 `layout_math` 出图，glyph 序列随输入变化（G5）。
    #[test]
    fn e2e_input_changes_layout() {
        let f = font_regular();
        let a: MathLayout = layout_math_sized(&f, &ast("\\left( x \\right)"), 32.0);
        let b: MathLayout = layout_math_sized(&f, &ast("\\left[ x \\right]"), 32.0);
        assert!(a.glyphs.iter().any(|g| g.ch == '('));
        assert!(b.glyphs.iter().any(|g| g.ch == '['));
        assert_ne!(a.text(), b.text(), "定界符改变须改 glyph 序列");
        let c: MathLayout = layout_math_sized(&f, &ast("\\begin{matrix} a & b \\\\ c & d \\end{matrix}"), 32.0);
        assert_eq!(c.glyphs.len(), 4, "矩阵须排版出 4 字");
    }

    /// 结构化错误：括号不平衡 / 未知命令 / 非矩形 / begin 不匹配，行列号 ≥1。
    #[test]
    fn structured_errors_with_line_column() {
        for (src, keyword) in [
            ("\\frac{a}", "缺失"),
            ("\\foo", "未知命令"),
            ("\\matrix{a & b \\\\ c}", "矩形"),
            ("x^", "缺少参数"),
            ("a \\\\ b", "多余的字符"),
            ("a \\ b", "反斜杠"),
            ("x]", "多余的字符"),
            ("\\left( x", "\\right"),
            ("\\begin{matrix} a \\end{align}", "不匹配"),
            ("\\begin{align} a \\end{matrix}", "不匹配"),
        ] {
            let err = parse(src).expect_err(&format!("'{src}' 应报错"));
            assert!(err.line >= 1 && err.column >= 1, "行列号须 ≥1：{err:?}");
            assert!(err.to_legacy().message.contains(keyword), "'{src}' 消息缺关键词：{err}");
        }
        // 多行行列号：第二行的错误行号 = 2。
        let err = parse("x^2\n\\foo").expect_err("未知命令须报错");
        assert_eq!(err.line, 2, "错误在第二行：{err:?}");
    }

    /// 确定性：同串两次解析同 AST（G2）。
    #[test]
    fn same_input_same_ast() {
        for src in [
            "\\frac{a}{b}",
            "\\left( \\sum_{i=1}^{n} \\right)",
            "\\begin{align} a &= b \\\\ c &= d+e \\end{align}",
            "\\begin{matrix} 1 & 2 \\\\ 3 & 4 \\end{matrix}",
        ] {
            assert_eq!(ast(src), ast(src), "同串两次须同 AST：{src}");
        }
    }

    /// 嵌套超限不 panic（错误而非崩溃）。
    #[test]
    fn deep_nesting_is_error() {
        let deep: String = format!("{}{}", "\\frac{1}{".repeat(40), "}".repeat(4));
        assert!(parse(&deep).is_err());
    }
}
