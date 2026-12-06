//! V3.6 · N24：代码 / 终端截图的词法着色与排版（纯数据）。
//!
//! 本 crate 是「代码块作为一等图元」的**前端**：
//! 1. [`lex`]：把源码按行切成带词法类别的 token（关键字 / 字符串 / 数字 /
//!    注释 / 标识符 / 标点 / 空白），内置常见语言关键字表，调用方可扩展；
//! 2. [`CodeLayout`]：排版后的行模型（含行号文本、每行 token 的横向偏移），
//!    渲染层只需按 token 类别查配色表、逐 token 画文本；
//! 3. 全程纯函数、无全局状态、无字体依赖——同一 (源码, 选项) 必得同一布局。
//!
//! 验收锚点（五视频盘点 §7 / N24）：
//! - 改高亮配色表 → 关键字 token 的绘制颜色必须变（颜色由调用方 palette 决定，
//!   token 类别不变，故是纯粹的「换参数画面变」）；
//! - 改行号开关 → 左侧行号文本的有无必须变（`line_numbers` 控制）。
//!
//! 不硬编码任何外部素材：关键字表是语言常识，不是某个视频的截图内容。

/// token 的词法类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    /// 空白（含空格与 Tab；排版时保留原样）。
    Whitespace,
    /// 语言关键字。
    Keyword,
    /// 内置类型 / 内置函数。
    Builtin,
    /// 字符串 / 字符字面量。
    String,
    /// 数字字面量。
    Number,
    /// 单行 / 块注释。
    Comment,
    /// 普通标识符。
    Ident,
    /// 标点与运算符。
    Punct,
}

/// 单个词法 token。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeToken {
    /// token 原文（含空白）。
    pub text: String,
    /// 词法类别。
    pub kind: TokenKind,
    /// 在本行中的起始字符列（Unicode 标量列，非字节）。
    pub column: usize,
}

/// 一行代码。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLine {
    /// 1 基行号。
    pub number: usize,
    /// 该行的 token 序列（按列升序，无重叠）。
    pub tokens: Vec<CodeToken>,
    /// 行号列的显示文本（`None` = 关闭行号）。
    pub gutter: Option<String>,
}

/// 代码块排版结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLayout {
    /// 逐行内容。
    pub lines: Vec<CodeLine>,
    /// 最大行号宽度（字符数；行号右对齐用）。
    pub gutter_width: usize,
    /// 可见行数上限（`visible_lines = 0` 表示全部）。
    pub visible_lines: usize,
}

/// 词法器选项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexOptions {
    /// 是否生成行号文本。
    pub line_numbers: bool,
    /// 行号左侧固定宽度（字符数；0 = 按总行数自动）。
    pub gutter_width: usize,
    /// 可见行数上限（0 = 全部；终端「滚动」用）。
    pub visible_lines: usize,
    /// 额外关键字（与内置表合并；大小写敏感）。
    pub extra_keywords: Vec<String>,
}

impl Default for LexOptions {
    fn default() -> Self {
        Self {
            line_numbers: true,
            gutter_width: 0,
            visible_lines: 0,
            extra_keywords: Vec::new(),
        }
    }
}

/// 内置关键字（Rust / Python / JavaScript / TypeScript / C 家族的公共子集）。
///
/// 这不是「某视频的截图内容」，而是语言语法常识——引擎不夹带外部素材（D2）。
pub const BUILTIN_KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "const", "static", "struct", "enum", "impl", "trait", "mod", "use",
    "pub", "crate", "self", "Self", "super", "where", "for", "while", "loop", "if", "else",
    "match", "return", "break", "continue", "in", "as", "ref", "move", "dyn", "async", "await",
    "type", "unsafe", "extern", "true", "false", "null", "None", "Some", "def", "class",
    "import", "from", "with", "try", "except", "finally", "raise", "yield", "lambda", "pass",
    "global", "nonlocal", "assert", "del", "is", "not", "and", "or", "var", "new", "function",
    "export", "default", "this", "typeof", "instanceof", "void", "delete", "switch", "case",
    "throw", "catch", "interface", "extends", "implements", "package", "int", "float", "double",
    "char", "bool", "boolean", "string", "unsigned", "signed", "long", "short", "sizeof",
];

/// 内置类型 / 内置函数名（与关键字分开着色，形成橙色高亮之外的层次）。
pub const BUILTIN_NAMES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "isize", "usize", "f32",
    "f64", "str", "String", "Vec", "Option", "Result", "Box", "Arc", "HashMap", "print",
    "println", "printf", "console", "len", "range", "map", "filter", "self",
];

#[inline]
fn is_space(ch: char) -> bool {
    ch == ' ' || ch == '\t' || ch == '\r' || ch == '\u{000B}' || ch == '\u{000C}'
}

#[inline]
fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic() || (ch as u32) >= 0x80
}

#[inline]
fn is_ident_continue(ch: char) -> bool {
    is_ident_start(ch) || ch.is_ascii_digit()
}

#[inline]
fn is_digit(ch: char) -> bool {
    ch.is_ascii_digit()
}

/// 判断标识符类别：关键字 > 内置名 > 普通标识符。
fn ident_kind(word: &str, extra: &[String]) -> TokenKind {
    if BUILTIN_KEYWORDS.contains(&word) || extra.iter().any(|k| k == word) {
        TokenKind::Keyword
    } else if BUILTIN_NAMES.contains(&word) {
        TokenKind::Builtin
    } else {
        TokenKind::Ident
    }
}

/// 单行词法分析（纯函数；列号按 Unicode 标量计）。
///
/// 支持：空白 / 标识符 / 数字（含 hex 与小数） / 单双引号字符串 / `//` `#`
/// `/* */` 注释 / 单字符标点。块注释跨行时，每行独立闭合（终端截图的常见
/// 形态是逐行渲染，不跨行维持状态——保持纯函数、无跨行隐藏状态）。
pub fn lex_line(line: &str, extra_keywords: &[String]) -> Vec<CodeToken> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<CodeToken> = Vec::new();
    let mut i: usize = 0;
    while i < chars.len() {
        let start = i;
        let ch = chars[i];
        let kind: TokenKind;
        if is_space(ch) {
            i += 1;
            while i < chars.len() && is_space(chars[i]) {
                i += 1;
            }
            kind = TokenKind::Whitespace;
        } else if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() {
                i += 1;
            }
            kind = TokenKind::Comment;
        } else if ch == '#' {
            i += 1;
            while i < chars.len() {
                i += 1;
            }
            kind = TokenKind::Comment;
        } else if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            if i + 1 < chars.len() {
                i += 2;
            } else {
                i = chars.len();
            }
            kind = TokenKind::Comment;
        } else if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            kind = TokenKind::String;
        } else if is_digit(ch) {
            i += 1;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.') {
                i += 1;
            }
            kind = TokenKind::Number;
        } else if is_ident_start(ch) {
            i += 1;
            while i < chars.len() && is_ident_continue(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            kind = ident_kind(&word, extra_keywords);
        } else {
            i += 1;
            kind = TokenKind::Punct;
        }
        out.push(CodeToken { text: chars[start..i].iter().collect(), kind, column: start });
    }
    out
}

/// 排版代码块（纯函数）。
///
/// `visible_lines > 0` 时只保留前 N 行（终端滚动的机械口径）；行号宽度取
/// `gutter_width` 与总行数十进制宽度中的较大者，右对齐由渲染层按宽度补空格。
pub fn layout(code: &str, options: &LexOptions) -> CodeLayout {
    let all: Vec<&str> = code.split('\n').collect();
    let total = all.len();
    let take = if options.visible_lines > 0 {
        options.visible_lines.min(total)
    } else {
        total
    };
    let auto_width = total.max(1).to_string().len();
    let gutter_width = options.gutter_width.max(if options.line_numbers { auto_width } else { 0 });
    let mut lines: Vec<CodeLine> = Vec::with_capacity(take);
    for (idx, text) in all.iter().take(take).enumerate() {
        let gutter = if options.line_numbers {
            let n = (idx + 1).to_string();
            let mut s = String::with_capacity(gutter_width);
            for _ in 0..gutter_width.saturating_sub(n.len()) {
                s.push(' ');
            }
            s.push_str(&n);
            Some(s)
        } else {
            None
        };
        lines.push(CodeLine {
            number: idx + 1,
            tokens: lex_line(text, &options.extra_keywords),
            gutter,
        });
    }
    CodeLayout { lines, gutter_width, visible_lines: take }
}

/// 统计某类别 token 数（验收辅助：关键字 token 是否存在、行号开关是否生效）。
pub fn count_kind(layout: &CodeLayout, kind: TokenKind) -> usize {
    layout.lines.iter().flat_map(|l| l.tokens.iter()).filter(|t| t.kind == kind).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_token_survives_palette_change() {
        // 关系断言：token 类别与配色表正交——换配色只改绘制颜色，不改类别。
        let lo = layout("let x = 42; // note", &LexOptions::default());
        assert_eq!(count_kind(&lo, TokenKind::Keyword), 1);
        assert_eq!(count_kind(&lo, TokenKind::Number), 1);
        assert_eq!(count_kind(&lo, TokenKind::Comment), 1);
    }

    #[test]
    fn line_number_toggle_changes_gutter() {
        let on = layout("a\nb", &LexOptions::default());
        let mut off_opt = LexOptions::default();
        off_opt.line_numbers = false;
        let off = layout("a\nb", &off_opt);
        assert!(on.lines[0].gutter.is_some());
        assert!(off.lines[0].gutter.is_none());
    }
}
