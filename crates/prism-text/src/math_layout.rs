//! 公式排版引擎（V2-j 第二步）：[`MathExpr`] → 字形布局。
//!
//! # 输出模型
//! [`MathLayout`] = 字形序列（[`MathGlyph`]：字符 / gid / 坐标 / 字号 / 步进）
//! + 规则线（[`MathRule`]：分式线、根号横线）+ 盒尺寸（`width` / `ascent` /
//! `descent`）。坐标原点在**公式基线左缘**，`x` 向右、`y` 向**上**（数学坐标；
//! 与 `layout.rs` 的设备坐标 y 向下的互操作见 [`MathLayout::place_on_baseline`]
//! 与 [`crate::layout::place_formula_on_baseline`]）。
//!
//! # 排版规则（工程近似，全部为确定性的 em 比值）
//! - **上下标**：脚本字号 = `script_scale`（0.7em）；上标基线上抬 `sup_rise`，
//!   下标基线下沉 `sub_drop`；脚本紧随基座右缘（薄间隙）；
//! - **分式**：分数线居中于数学轴 `axis_height`，粗细 `rule_thickness`；
//!   分子基线上移（线上 + `frac_gap` + 分子下降部），分母基线下移对称；
//!   分子 / 分母各自在分数线宽度内**居中**；
//! - **根号**：√ 字形按被开方体高度**纵向伸展**（`rad_size` 使墨迹覆盖横线），
//!   横线从 √ 右缘起**覆盖整个被开方体**并带右端余量；根指数缩到
//!   `sqrt_index_scale` 贴左上角；
//! - **大型算子**：算子放大到 `big_op_scale`，上下限在算子**正上/正下居中**
//!   （限位堆叠，不做横向推进——与 `symbols.rs` 的 `FormulaPart::Limits`
//!   语义一致）；
//! - **矩阵**：列宽 = 列内最大单元宽，列内每个单元**在该列居中**（同列
//!   x 中心一致）；行基线按行高累加 + `matrix_row_gap`；
//! - **原子间距**：二元算子两侧 `med_space`、关系符两侧 `thick_space`、
//!   标点后 `thin_space`（LaTeX 原子间距的工程近似）。
//!
//! # 字体与兜底
//! 字形 gid 解析：字体 cmap 优先，缺字回退 [`crate::math_symbols`] 合成符号表
//! （与 `layout.rs` 同一策略，绝不静默豆腐块）。非有限字号 / 非正字号 →
//! 空布局（不 panic）。
//!
//! # 确定性契约
//! 布局是 (字体字节, AST, 参数) 的纯函数：无隐藏状态、无随机源，浮点只用
//! ±×÷；同输入必得同 [`MathLayout`]（单测为几何断言）。

use crate::layout::{baseline_metrics, BaselineMetrics};
use crate::math_ast::{BigOpKind, MathExpr};
use crate::math_fonts::{italic_codepoint_for, GlyphSource, MathFonts};
use crate::math_symbols::{outline_for_gid, MATH_UNITS_PER_EM};
use crate::ttf::Font;
use crate::{FontSet, GlyphOrigin};

/// 排版深度上限（防御恶意深嵌套，超限退化为空盒而非栈溢出）。
pub const MAX_LAYOUT_DEPTH: usize = 32;

// ---------------------------------------------------------------------------
// 排版参数
// ---------------------------------------------------------------------------

/// V3.2 排版能力开关（手写位标志，零依赖；`Default` = 全关走 V3.1.2 原路径）。
///
/// 双保险兼容策略（架构 §5.1）：
/// - 改已有路径的三项（B2 / B4 / B5）由对应 bit 控制，关闭时逐字走旧代码；
/// - 靠新语法触发的两项（B1 / B3）由新 AST 节点隔离，旧输入永远进不了新分支；
///   bit 保留用于负向自证（关闭时新节点退化为旧式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutFeatures {
    bits: u8,
}

impl LayoutFeatures {
    /// B1 多行等号对齐。
    pub const ALIGN_COLUMNS: u8 = 0b0000_0001;
    /// B2 定界符自适应高度。
    pub const AUTO_DELIMITERS: u8 = 0b0000_0010;
    /// B3 正体算子名。
    pub const UPRIGHT_OPERATORS: u8 = 0b0000_0100;
    /// B4 伸缩根号。
    pub const STRETCHY_RADICALS: u8 = 0b0000_1000;
    /// B5 数学间距。
    pub const MATH_SPACING: u8 = 0b0001_0000;
    /// V3.3 大型算子限位按**墨心**居中（bit5）。
    ///
    /// 开启后 `layout_big_op` 的限位水平轴取算子墨迹中心（`InkBox::center_x`）
    /// 而非 advance 中心，并在 `MathGlyph.ink` 上填墨迹盒；关闭时逐字节回 V3.2。
    pub const INK_METRICS: u8 = 0b0010_0000;
    /// V3.3 限位间隙「墨迹对墨迹」（bit6）。
    ///
    /// 开启后限位与算子的垂直间隙按**墨迹边缘**计算（并改用基座字号口径）；
    /// 关闭时逐字节回 V3.2 的 `ink_ascent × op_size + gap × op_size`。
    pub const BIGOP_METRICS: u8 = 0b0100_0000;
    /// V3.3 正体算子真实 advance + 算子后薄间距（bit7）。
    ///
    /// 开启后正体算子的步进宽改走与**渲染同源**的 `advance_px`（hmtx / 符号表），
    /// 并在 `Class::Op` 之后插入 `thin_space`；关闭时逐字节回 V3.2 的
    /// `upright_advance_units`（multiscript 轮廓跨度）。
    pub const OPERATOR_SPACING: u8 = 0b1000_0000;

    /// 空集（V3.1.2 原路径）。
    pub const fn empty() -> Self {
        Self { bits: 0 }
    }

    /// 全部五项开启（V3.2 全能力档）。
    pub const fn all() -> Self {
        Self { bits: Self::ALIGN_COLUMNS | Self::AUTO_DELIMITERS | Self::UPRIGHT_OPERATORS | Self::STRETCHY_RADICALS | Self::MATH_SPACING }
    }

    /// 全部**八**项开启（V3.3 全能力档：V3.2 五 bit + 三个新媒体度量 bit）。
    ///
    /// 刻意与 [`Self::all`] 分开：`all()` 的位模式是 V3.2 逐字节基线的一部分
    /// （`MathParams::v32()` 与 `v32_layout_golden.rs` 的 12 条断言都钉在它上面），
    /// 一个字节都不能动。
    pub const fn all_v33() -> Self {
        Self { bits: 0b1111_1111 }
    }

    /// 由裸位构造（测试 / 负向自证：只关某一 bit）。
    pub const fn from_bits(bits: u8) -> Self {
        Self { bits }
    }

    /// 裸位值。
    pub const fn bits(self) -> u8 {
        self.bits
    }

    /// 是否含指定能力。
    pub const fn has(self, flag: u8) -> bool {
        (self.bits & flag) != 0
    }

    /// 是否为空集（= V3.1.2 原路径）。
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }
}

/// 公式排版参数（全部为相对基座字号的 em 比值；缩放时整体等比）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MathParams {
    /// 基座字号（px，em 框高）。
    pub font_size: f32,
    /// 上下标缩放比。
    pub script_scale: f32,
    /// 上标基线上抬（em）。
    pub sup_rise: f32,
    /// 下标基线下沉（em）。
    pub sub_drop: f32,
    /// 数学轴高度（em；分数线中心所在高度）。
    pub axis_height: f32,
    /// 规则线（分数线 / 根号横线）粗细（em）。
    pub rule_thickness: f32,
    /// 分式左右内边距（em）。
    pub frac_pad: f32,
    /// 分子 / 分母与分数线的间隙（em）。
    pub frac_gap: f32,
    /// 根号横线与被开方体之间的间隙（em）。
    pub sqrt_pad: f32,
    /// 根指数缩放比。
    pub sqrt_index_scale: f32,
    /// 大型算子放大比。
    pub big_op_scale: f32,
    /// 限位与算子墨迹的间隙（em，相对算子字号）。
    pub limit_gap: f32,
    /// 矩阵列间距（em）。
    pub matrix_col_gap: f32,
    /// 矩阵行间距（em）。
    pub matrix_row_gap: f32,
    /// 薄间距（em；标点后 / 脚本贴基座）。
    pub thin_space: f32,
    /// 中等间距（em；二元算子两侧）。
    pub med_space: f32,
    /// 厚间距（em；关系符两侧）。
    pub thick_space: f32,
    /// 字形墨迹上伸比（em，相对该字形字号）。
    pub ink_ascent: f32,
    /// 字形墨迹下伸比（em）。
    pub ink_descent: f32,
    /// 上下标 italic correction（em；默认 0 = 关，>0 生效，B5）。
    pub italic_correction: f32,
    /// V3.2 排版能力开关（默认全关 = V3.1.2 原路径）。
    pub features: LayoutFeatures,
}

impl Default for MathParams {
    fn default() -> Self {
        MathParams {
            font_size: 32.0,
            script_scale: 0.70,
            sup_rise: 0.42,
            sub_drop: 0.20,
            axis_height: 0.25,
            rule_thickness: 0.05,
            frac_pad: 0.10,
            frac_gap: 0.10,
            sqrt_pad: 0.10,
            sqrt_index_scale: 0.50,
            big_op_scale: 1.45,
            limit_gap: 0.12,
            matrix_col_gap: 0.60,
            matrix_row_gap: 0.35,
            thin_space: 0.166,
            med_space: 0.222,
            thick_space: 0.277,
            ink_ascent: 0.70,
            ink_descent: 0.20,
            italic_correction: 0.0,
            features: LayoutFeatures::empty(),
        }
    }
}

impl MathParams {
    /// V3.2 全能力档：五项全开（作者显式 opt-in）。
    pub fn v32() -> Self {
        Self { features: LayoutFeatures::all(), ..Self::default() }
    }

    /// V3.3 全能力档：八项全开 + 限位间隙按基座口径收紧到 0.10 em。
    ///
    /// 相对 [`Self::v32`] 只差三处（全部由 bit 门控，可逐 bit 负向自证）：
    /// - `INK_METRICS`：限位按算子**墨心**居中；
    /// - `BIGOP_METRICS`：限位间隙墨迹对墨迹（口径 = 基座字号）；
    /// - `OPERATOR_SPACING`：正体算子真实 advance + 算子后薄间距。
    ///
    /// `limit_gap` 取 0.10：V3.2 是 0.12 × **算子**字号（24 px 基座下 5.86 px 实测
    /// 墨迹间隙 = 0.244 em），V3.3 改为 0.10 × **基座**字号（= 2.4 px = 0.10 em）。
    pub fn v33() -> Self {
        Self { features: LayoutFeatures::all_v33(), limit_gap: 0.10, ..Self::default() }
    }
}

// ---------------------------------------------------------------------------
// 输出模型
// ---------------------------------------------------------------------------

/// 字形在公式中的结构角色（诊断 / 测试分类用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlyphRole {
    /// 基座字形（普通变量 / 数字 / 符号）。
    Base,
    /// 上下标。
    Script,
    /// 分式分子。
    Numerator,
    /// 分式分母。
    Denominator,
    /// 被开方体。
    Radicand,
    /// 根指数。
    Index,
    /// 大型算子本体。
    BigOp,
    /// 大型算子上限。
    UpperLimit,
    /// 大型算子下限。
    LowerLimit,
    /// 矩阵单元。
    Matrix,
    /// 根号符号本体。
    Radical,
    /// 自适应定界符（B2）。
    Delimiter,
    /// 正体算子名（B3）。
    UprightOperator,
}

/// 规则线种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// 分数线。
    FracBar,
    /// 根号横线。
    SqrtOverline,
}

/// 已定位字形（公式坐标：原点 = 基线左缘，x 右、y 上）。
#[derive(Debug, Clone, PartialEq)]
pub struct MathGlyph {
    /// 字符。
    pub ch: char,
    /// 字形 id（cmap 缺字 → `math_symbols` 合成 gid；双缺失 → 0 = .notdef）。
    pub gid: u16,
    /// 笔位 x（公式原点起，px）。
    pub x: f32,
    /// 基线上抬量（px，y 向上；正 = 基线之上）。
    pub y: f32,
    /// 该字形字号（px；上下标 / 根指数等按缩放比缩小）。
    pub size: f32,
    /// 步进宽（px）。
    pub advance: f32,
    /// 结构角色。
    pub role: GlyphRole,
    /// 墨迹盒（相对笔位 / 基线；V3.3 · F2）。
    ///
    /// 只有 `INK_METRICS` / `BIGOP_METRICS` 开启时的大型算子本体才填（供下游
    /// 自证「限位真的按墨心居中」）；其余路径恒 `None` ⇒ V3.2 逐字节基线不变
    /// （`MathLayout` 的 `PartialEq` 因此逐字段不变）。
    pub ink: Option<crate::metrics::InkBox>,
    /// 字形来源（V3.3 · 字体系统）：gid 来自回退链哪个槽位 / 手绘合成。
    ///
    /// 渲染时据此从对应字体取轮廓，`advance_px` 据此取对应字体 hmtx/upem。
    /// 单字体旧路径恒 `Chain(0)`（真实字形）或 `Synthetic`（手绘）——与历史
    /// `resolve_gid`（cmap 优先 → 符号表）逐位对应，故 V3.2 基线不变。
    pub source: GlyphSource,
}

/// 规则线（分式线 / 根号横线）：水平线段 + 粗细。
#[derive(Debug, Clone, PartialEq)]
pub struct MathRule {
    /// 种类。
    pub kind: RuleKind,
    /// 左端 x（px）。
    pub x0: f32,
    /// 右端 x（px）。
    pub x1: f32,
    /// 中心线高度（px，y 向上）。
    pub y: f32,
    /// 粗细（px）。
    pub thickness: f32,
}

impl MathRule {
    /// 线宽（右端 − 左端，恒 ≥ 0）。
    pub fn span(&self) -> f32 {
        (self.x1 - self.x0).max(0.0)
    }

    /// 线的上缘（y 向上）。
    pub fn top(&self) -> f32 {
        self.y + self.thickness * 0.5
    }

    /// 线的下缘（y 向上）。
    pub fn bottom(&self) -> f32 {
        self.y - self.thickness * 0.5
    }
}

/// 排版结果（公式坐标，原点 = 基线左缘）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MathLayout {
    /// 字形（按视觉阅读序）。
    pub glyphs: Vec<MathGlyph>,
    /// 规则线（分数线 / 根号横线）。
    pub rules: Vec<MathRule>,
    /// 内容宽（px）。
    pub width: f32,
    /// 基线以上高度（px）。
    pub ascent: f32,
    /// 基线以下深度（px）。
    pub descent: f32,
    /// 列锚点 x 表（px；B1 align 用，默认空）。
    pub columns: Vec<f32>,
}

impl MathLayout {
    /// 取首个指定字符字形（测试 / 诊断）。
    pub fn glyph(&self, ch: char) -> Option<&MathGlyph> {
        self.glyphs.iter().find(|g| g.ch == ch)
    }

    /// 取首个指定角色的字形。
    pub fn glyph_with_role(&self, role: GlyphRole) -> Option<&MathGlyph> {
        self.glyphs.iter().find(|g| g.role == role)
    }

    /// 指定角色的全部字形。
    pub fn glyphs_with_role(&self, role: GlyphRole) -> impl Iterator<Item = &MathGlyph> {
        self.glyphs.iter().filter(move |g| g.role == role)
    }

    /// 指定字符的全部**字形下标**（按阅读序；V3.3 · F6 公式符号定位）。
    ///
    /// 供 `ParamConsumer::FormulaSpot` 把「第 n 次出现的某字符」映射到字形，
    /// 从而在**该字形的墨迹盒**内做脉冲增亮（不引入运行时推断，纯纯函数）。
    pub fn glyph_indices_of(&self, ch: char) -> Vec<usize> {
        self.glyphs
            .iter()
            .enumerate()
            .filter(|(_, g)| g.ch == ch)
            .map(|(i, _)| i)
            .collect()
    }

    /// 内容盒高（ascent + descent，px）。
    pub fn height(&self) -> f32 {
        self.ascent + self.descent
    }

    /// 是否为空格（无字形且无线）。
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty() && self.rules.is_empty()
    }

    /// 字形序列（诊断 / 断言用：渲染出字的直接证据）。
    pub fn text(&self) -> String {
        self.glyphs.iter().map(|g| g.ch).collect()
    }

    /// 与文本基线互操作：把公式字形换算为**设备坐标**（y 向下的 [`DeviceGlyph`]）。
    ///
    /// 语义：`baseline_y` 是公式基线的设备 y（与 `layout.rs` 的
    /// `GlyphPos::y` 同一口径），`dx` 是公式左缘在设备 x 上的位置。
    /// 输出字形 y = `baseline_y − glyph.y`（数学 y 向上 → 设备 y 向下翻转），
    /// 因此公式基座字形（`y == 0`）**与同行文本基线逐位重合**。
    pub fn place_on_baseline(&self, dx: f32, baseline_y: f32) -> Vec<DeviceGlyph> {
        self.glyphs
            .iter()
            .map(|g| DeviceGlyph {
                ch: g.ch,
                gid: g.gid,
                x: dx + g.x,
                y: baseline_y - g.y,
                advance: g.advance,
            })
            .collect()
    }

    /// 基线互操作所需的行高（px）：取内容盒与字体行度量的较大者。
    ///
    /// 复用 [`crate::layout::baseline_metrics`]（唯一基线度量入口），保证公式
    /// 与普通文本同行混排时行盒高度口径一致。
    pub fn line_extent(&self, font: &Font, font_size: f32) -> (f32, f32) {
        let m: BaselineMetrics = baseline_metrics(font, font_size);
        (self.ascent.max(m.ascent), self.descent.max(m.descent))
    }
}

/// 设备坐标字形（y 向下，与 `layout.rs::GlyphPos` 同口径的精简形式）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceGlyph {
    /// 字符。
    pub ch: char,
    /// 字形 id。
    pub gid: u16,
    /// 笔位 x（px）。
    pub x: f32,
    /// 基线 y（px，设备坐标 y 向下）。
    pub y: f32,
    /// 步进宽（px）。
    pub advance: f32,
}

// ---------------------------------------------------------------------------
// 排版入口
// ---------------------------------------------------------------------------

/// 排版公式（字体 + AST + 参数 → 字形布局）。
///
/// 非法参数（非有限 / 非正字号）→ 空布局（不 panic）。
/// `params.features` 全关时逐字走 V3.1.2 原路径；`layout_math_with_features`
/// 是等价入口（显式命名，供 V3.2 作者 opt-in）。
pub fn layout_math(font: &Font, expr: &MathExpr, params: &MathParams) -> MathLayout {
    layout_math_with_features(font, expr, params)
}

/// V3.2 全能力档入口：等价于 `layout_math` + `MathParams::v32()`。
pub fn layout_math_v32(font: &Font, expr: &MathExpr) -> MathLayout {
    layout_math(font, expr, &MathParams::v32())
}

/// 排版公式（特性开关版；`layout_math` 的实现主体）。
///
/// B1 列锚点从顶层 `Align` 节点提取（不侵入递归签名，旧 AST 恒空 columns）。
///
/// V3.3：内部把 `&Font` 包成单元素 [`MathFonts::Single`]（= 单元素 FontSet），
/// 解析统一走 [`FontSet::resolve_glyph`] 等价链；V3.2 逐字节基线不变。
pub fn layout_math_with_features(font: &Font, expr: &MathExpr, params: &MathParams) -> MathLayout {
    let fonts = MathFonts::Single(font);
    layout_math_in_fonts(&fonts, expr, params)
}

/// 排版公式（**多字体回退链版**，V3.3 · 字体系统）。
///
/// 三层优先级（用户导入 → 内置 OFL 兜底 → 手绘残余）由传入的 `FontSet` 承载。
/// 每个 `MathGlyph.source` 记住来源槽位，渲染时据此从对应字体取轮廓 / hmtx。
pub fn layout_math_with_fontset(set: &FontSet, expr: &MathExpr, params: &MathParams) -> MathLayout {
    let fonts = MathFonts::Set(set);
    layout_math_in_fonts(&fonts, expr, params)
}

/// 统一排版主体（单字体 / 多字体链共用）。
pub fn layout_math_in_fonts(fonts: &MathFonts, expr: &MathExpr, params: &MathParams) -> MathLayout {
    if !params.font_size.is_finite() || params.font_size <= 0.0 {
        return MathLayout::default();
    }
    let b: MBox = layout_expr(fonts, expr, params.font_size, params, 0);
    let columns: Vec<f32> = if params.features.has(LayoutFeatures::ALIGN_COLUMNS) {
        if let MathExpr::Align { rows } = expr {
            align_columns(fonts, rows, params)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    MathLayout {
        glyphs: b.glyphs,
        rules: b.rules,
        width: b.width,
        ascent: b.ascent,
        descent: b.descent,
        columns,
    }
}

/// 排版公式（缺省参数，字号 `font_size`；V3.1.2 原路径）。
pub fn layout_math_sized(font: &Font, expr: &MathExpr, font_size: f32) -> MathLayout {
    layout_math(font, expr, &MathParams { font_size, ..MathParams::default() })
}

// ---------------------------------------------------------------------------
// 内部盒模型
// ---------------------------------------------------------------------------

/// 中间盒（相对自身基线左缘；组合时平移）。
#[derive(Debug, Clone, Default)]
struct MBox {
    glyphs: Vec<MathGlyph>,
    rules: Vec<MathRule>,
    width: f32,
    ascent: f32,
    descent: f32,
}

impl MBox {
    /// 整体平移（+x 右、+y 上）。
    fn shift(&mut self, dx: f32, dy: f32) {
        for g in &mut self.glyphs {
            g.x += dx;
            g.y += dy;
        }
        for r in &mut self.rules {
            r.x0 += dx;
            r.x1 += dx;
            r.y += dy;
        }
    }

    /// 把 `other` 追加到右缘（间隔 `gap`），并归并盒尺寸。
    fn append(&mut self, other: &MBox, gap: f32) {
        if other.glyphs.is_empty() && other.rules.is_empty() {
            // 空盒不占位（空矩阵单元 / 空分组）。
            return;
        }
        let mut moved: MBox = other.clone();
        moved.shift(self.width + gap, 0.0);
        self.glyphs.extend(moved.glyphs);
        self.rules.extend(moved.rules);
        self.width = (self.width + gap + other.width).max(0.0);
        self.ascent = self.ascent.max(other.ascent);
        self.descent = self.descent.max(other.descent);
    }

    /// 重设字形角色（结构归属：分子 / 分母 / 上限 …）。
    fn set_role(&mut self, role: GlyphRole) {
        for g in &mut self.glyphs {
            g.role = role;
        }
    }
}


/// 正体算子名集合（`\arg \sin \lim \log` 等；B3）。
const UPRIGHT_OPERATORS: &[&str] = &[
    "arg", "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan",
    "lim", "log", "ln", "exp", "max", "min", "det", "sup", "inf",
];

/// 是否正体算子名（B3）。
fn is_upright_operator(name: &str) -> bool {
    UPRIGHT_OPERATORS.contains(&name)
}

/// 正体算子的 roman 轮廓宽度（em 单位 1000；来自 `multiscript_font::glyph_contours`）。
/// 用首环 x 跨度，保证正体与斜体（字体 cmap）在字形层面可区分（B3 断言）。
fn upright_advance_units(ch: char) -> u16 {
    let gid = match ch {
        'a'..='z' => crate::multiscript_font::G_LATIN_LOWER_A + (ch as u8 - b'a') as u16,
        'A'..='Z' => crate::multiscript_font::G_LATIN_A + (ch as u8 - b'A') as u16,
        _ => 0,
    };
    let contours = crate::multiscript_font::glyph_contours(gid);
    let mut lo = i16::MAX;
    let mut hi = i16::MIN;
    for ring in &contours {
        for pt in ring {
            lo = lo.min(pt.x);
            hi = hi.max(pt.x);
        }
    }
    if hi > lo {
        (hi - lo) as u16
    } else {
        600 // 兜底：无轮廓时给一个确定宽度
    }
}

// ---------------------------------------------------------------------------
// 字形度量
// ---------------------------------------------------------------------------

/// 字符 → 字形来源（**统一走 FontSet 回退链**：cmap 优先 → 内置兜底 → 手绘残余）。
///
/// `MathFonts::Single(font)` 是旧 `layout_math(&Font, ...)` 内部包的单元素链，
/// 语义与历史 `resolve_gid` 逐位对应（cmap 命中 gid ≠ 0 ⇒ Chain(0)；否则
/// `fallback_gid` ⇒ Synthetic），故 V3.2 golden 逐字节不变。
fn resolve_gid(fonts: &MathFonts, ch: char) -> GlyphSource {
    fonts.resolve_or_fallback(ch)
}

/// 字形解析用的实际码位（V3.3 LaTeX 斜体规则）。
///
/// 变量 / 小写希腊走数学斜体码位；数字、函数名（调用方传 `upright=true`）、
/// 大写希腊与符号不受影响。仅 `MathFonts::Set` 路径生效，旧 `&Font` 路径
/// 保持 V3.2 逐字节稳定。`MathGlyph.ch` 仍保留原始字符，便于定位与高亮。
fn glyph_codepoint(fonts: &MathFonts, ch: char, upright: bool) -> char {
    if upright {
        return ch;
    }
    italic_codepoint_for(fonts, ch).unwrap_or(ch)
}

/// 字形步进宽（px）：按**各自来源字体**的 hmtx/upem 换算（合成走符号表）。
fn advance_px(fonts: &MathFonts, src: &GlyphSource, size: f32) -> f32 {
    fonts.advance_px(src, size)
}

/// 字形墨迹盒：按**各自来源字体**的轮廓 / upem 取（合成走符号表）。
fn glyph_ink(fonts: &MathFonts, src: &GlyphSource, size: f32) -> Option<crate::metrics::InkBox> {
    fonts.ink_box(src, size)
}

/// 单字盒（一个字形 + 墨迹上下伸）。
fn leaf(fonts: &MathFonts, ch: char, size: f32, role: GlyphRole, params: &MathParams) -> MBox {
    let glyph_ch: char = glyph_codepoint(fonts, ch, false);
    let src: GlyphSource = resolve_gid(fonts, glyph_ch);
    let adv: f32 = advance_px(fonts, &src, size);
    MBox {
        glyphs: vec![MathGlyph {
            ch, gid: src.gid, x: 0.0, y: 0.0, size, advance: adv, role, ink: None, source: src,
        }],
        rules: Vec::new(),
        width: adv,
        ascent: params.ink_ascent * size,
        descent: params.ink_descent * size,
    }
}

/// 字符串逐字符横排为盒（标识符 / 数字串）。
///
/// B3：当 `UPRIGHT_OPERATORS` 开启且 `role == Base` 且 `text` 是正体算子名时，
/// 逐字角色改为 `UprightOperator`，字形宽度取 roman 轮廓（与斜体可区分）。
fn text_box(
    fonts: &MathFonts,
    text: &str,
    size: f32,
    role: GlyphRole,
    params: &MathParams,
) -> MBox {
    let upright = params.features.has(LayoutFeatures::UPRIGHT_OPERATORS)
        && role == GlyphRole::Base
        && is_upright_operator(text);
    // V3.3 · F5(a)：`OPERATOR_SPACING` 开启时正体算子走**与渲染同源**的
    // advance（`advance_px`：字体 hmtx / 合成符号表）。V3.2 用的是
    // `upright_advance_units`（multiscript 轮廓跨度），与真正渲染的字形不是
    // 同一份数据：`a/r/g` 被压到真实宽的 ~72%，`\arg s` 里 `g` 的墨迹溢出
    // 自己的 advance 4.6 px，压在 `s` 上（屏幕读作 `args`）。
    let same_source_advance = params.features.has(LayoutFeatures::OPERATOR_SPACING);
    let mut out: MBox = MBox::default();
    for ch in text.chars() {
        if upright {
            let src: GlyphSource = resolve_gid(fonts, ch);
            let adv: f32 = if same_source_advance {
                advance_px(fonts, &src, size)
            } else {
                let units: u16 = upright_advance_units(ch);
                units as f32 * (size / MATH_UNITS_PER_EM as f32)
            };
            let glyph = MathGlyph {
                ch, gid: src.gid, x: 0.0, y: 0.0, size, advance: adv,
                role: GlyphRole::UprightOperator,
                ink: None,
                source: src,
            };
            let b = MBox {
                glyphs: vec![glyph], rules: Vec::new(), width: adv,
                ascent: params.ink_ascent * size, descent: params.ink_descent * size,
            };
            out.append(&b, 0.0);
        } else {
            // 变量斜体：`leaf` 内部按 `glyph_codepoint(..., upright=false)` 解析；
            // 正体算子分支（上）保持原码位，函数名 Never 斜。
            let b: MBox = leaf(fonts, ch, size, role, params);
            out.append(&b, 0.0);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 原子间距
// ---------------------------------------------------------------------------

/// 间距原子类别（LaTeX 原子类型的工程近似）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// 普通原子（变量 / 数字 / 大结构）。
    Ord,
    /// 二元算子（+ − × ÷ ±）。
    Bin,
    /// 关系符（= < > ≤ ≥ ≈ ≠ → ⇒）。
    Rel,
    /// 开括号。
    Open,
    /// 闭括号。
    Close,
    /// 标点（, ; :）。
    Punct,
    /// 正体算子名（`\arg \sin \lim` …；V3.3 · F5(b)）。
    ///
    /// 与 `Ord` 的区别只在**后继间距**：LaTeX 里算子名是 Op 原子，其后接普通
    /// 原子时插 `thin_space`（`\arg s` / `\sin x` / `\lim f`）。
    Op,
}

/// 表达式**首**原子的类别。
fn first_class(e: &MathExpr) -> Class {
    match e {
        MathExpr::Row(items) => items.first().map_or(Class::Ord, first_class),
        other => atom_class(other),
    }
}

/// 表达式**末**原子的类别。
fn last_class(e: &MathExpr) -> Class {
    match e {
        MathExpr::Row(items) => items.last().map_or(Class::Ord, last_class),
        other => atom_class(other),
    }
}

/// 单节点原子类别。
fn atom_class(e: &MathExpr) -> Class {
    // 正体算子名优先判定：`Ident("arg")` 及其上下标形式（`\lim_{x→0}` 的基座）。
    if is_operator_atom(e) {
        return Class::Op;
    }
    let ch: Option<char> = match e {
        MathExpr::Sym(c) | MathExpr::Text(c) => Some(*c),
        _ => None,
    };
    match ch {
        Some('+') | Some('−') | Some('-') | Some('±') | Some('∓') | Some('×') | Some('÷')
        | Some('⋅') | Some('*') => Class::Bin,
        Some('=') | Some('<') | Some('>') | Some('≤') | Some('≥') | Some('≈') | Some('≅')
        | Some('≡') | Some('≠') | Some('∼') | Some('→') | Some('←') | Some('⇒') | Some('⇔')
        | Some('∈') | Some('≪') => Class::Rel,
        Some('(') | Some('[') | Some('{') => Class::Open,
        Some(')') | Some(']') | Some('}') | Some('|') => Class::Close,
        Some(',') | Some(';') | Some(':') => Class::Punct,
        _ => Class::Ord,
    }
}

/// 是否「正体算子名原子」：`Ident("arg")` 或以其为基座的上下标（V3.3 · F5b）。
fn is_operator_atom(e: &MathExpr) -> bool {
    match e {
        MathExpr::Ident(s) => is_upright_operator(s),
        MathExpr::Sub(base, _) | MathExpr::Sup(base, _) | MathExpr::SubSup(base, _, _) => {
            is_operator_atom(base)
        }
        _ => false,
    }
}

/// 相邻原子间距（px）：二元算子 / 关系符两侧呼吸，标点后薄间距，括号内侧贴合。
///
/// V3.3 · F5(b)：`OPERATOR_SPACING` 开启时 `(Op, Ord)` 插 `thin_space`
/// （`\arg s` / `\sin x` / `\lim f`）；关闭时 `Op` 降级为 `Ord`，逐字节回 V3.2。
fn space_between(prev: Class, next: Class, size: f32, params: &MathParams) -> f32 {
    use Class::{Bin, Close, Open, Op, Punct, Rel};
    let on: bool = params.features.has(LayoutFeatures::OPERATOR_SPACING);
    let (prev, next) = if on {
        (prev, next)
    } else {
        // 关闭时 Op 视同 Ord（V3.2 没有 Op 类别，位模式必须等价）。
        let demote = |c: Class| if c == Op { Class::Ord } else { c };
        (demote(prev), demote(next))
    };
    let k: f32 = match (prev, next) {
        (Open, _) | (_, Close) => 0.0,
        (Bin, Bin) => 0.0,
        (Bin, _) | (_, Bin) => params.med_space,
        (Rel, _) | (_, Rel) => params.thick_space,
        (Punct, _) => params.thin_space,
        // 算子名之后的普通原子：薄间距（`\arg s`，V3.3）。
        // 大算子之后的**任何**后续原子同理（`\sum \frac`、`\prod (1-…)`）：
        // V3.2 没有 Op 类别，限位盒与后继原子直接贴死，抽帧里是「∏(1-p^-s)」
        // 与「n=1n」两处粘连。TeX 口径 Op–Ord / Op–Open / Op–Inner 均为 thin。
        (Op, _) => params.thin_space,
        _ => 0.0,
    };
    k * size
}

// ---------------------------------------------------------------------------
// 递归排版
// ---------------------------------------------------------------------------

/// 递归排版一个表达式（返回相对自身基线左缘的盒）。
fn layout_expr(fonts: &MathFonts, expr: &MathExpr, size: f32, params: &MathParams, depth: usize) -> MBox {
    if depth > MAX_LAYOUT_DEPTH {
        return MBox::default();
    }
    let base_role: GlyphRole = GlyphRole::Base;
    match expr {
        MathExpr::Row(items) => {
            let mut out: MBox = MBox::default();
            let mut prev: Option<Class> = None;
            for item in items {
                let b: MBox = layout_expr(fonts, item, size, params, depth + 1);
                if b.glyphs.is_empty() && b.rules.is_empty() {
                    continue; // 空槽（空单元）不参与间距
                }
                let gap: f32 = match prev {
                    Some(p) => space_between(p, first_class(item), size, params),
                    None => 0.0,
                };
                out.append(&b, gap);
                prev = Some(last_class(item));
            }
            out
        }
        MathExpr::Ident(s) => text_box(fonts, s, size, base_role, params),
        MathExpr::Num(s) => text_box(fonts, s, size, base_role, params),
        MathExpr::Sym(c) | MathExpr::Text(c) => leaf(fonts, *c, size, base_role, params),
        MathExpr::Sup(base, sup) => layout_scripts(fonts, base, None, Some(sup), size, params, depth),
        MathExpr::Sub(base, sub) => layout_scripts(fonts, base, Some(sub), None, size, params, depth),
        MathExpr::SubSup(base, sub, sup) => {
            layout_scripts(fonts, base, Some(sub), Some(sup), size, params, depth)
        }
        MathExpr::Frac(num, den) => layout_frac(fonts, num, den, size, params, depth),
        MathExpr::Sqrt { index, body } => {
            layout_sqrt(fonts, index.as_deref(), body, size, params, depth)
        }
        MathExpr::BigOp { op, sub, sup } => layout_big_op(
            fonts,
            *op,
            sub.as_deref(),
            sup.as_deref(),
            size,
            params,
            depth,
        ),
        MathExpr::Matrix(m) => layout_matrix(fonts, m, size, params, depth),
        // V3.2 · P0-a 新节点：基础分支（T02 由 LayoutFeatures 强化自适应高度 / 列对齐）。
        MathExpr::Delimited { left, inner, right } => {
            layout_delimited(fonts, *left, inner, *right, size, params, depth)
        }
        MathExpr::Align { rows } => layout_align(fonts, rows, size, params, depth),
    }
}

/// 自适应定界符排版：左符 + 内容 + 右符。
///
/// B2：`AUTO_DELIMITERS` 开启时，定界符高度按内容包围盒自适应（size 放大到
/// 覆盖内容 ascent+descent），角色标 `Delimiter`，宽度经 `outline_for_gid`
/// 的纵向段存在性确认（合成定界符轮廓可拉伸）。关闭时逐字走基础路径。
fn layout_delimited(
    fonts: &MathFonts,
    left: char,
    inner: &MathExpr,
    right: char,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let body: MBox = layout_expr(fonts, inner, size, params, depth + 1);
    let auto = params.features.has(LayoutFeatures::AUTO_DELIMITERS);
    let mut out: MBox = MBox::default();
    // 定界符目标高度 = max(内容包围盒, 最小 1em)，换算成字号。
    let content_h: f32 = (body.ascent + body.descent).max(size);
    let delim_size: f32 = if auto {
        (content_h / (params.ink_ascent + params.ink_descent)).max(size)
    } else {
        size
    };
    let delim_role = if auto { GlyphRole::Delimiter } else { GlyphRole::Base };
    // 轮廓存在性确认（合成定界符表在则纵向可拉伸；不参与几何，仅保证链路可达）。
    let _outline_ok = |ch: char| -> bool {
        let src = resolve_gid(fonts, ch);
        outline_for_gid(src.gid).is_some()
    };
    if left != '.' {
        let l: MBox = leaf(fonts, left, delim_size, delim_role, params);
        out.append(&l, 0.0);
    }
    out.append(&body, params.thin_space * size);
    if right != '.' {
        let r: MBox = leaf(fonts, right, delim_size, delim_role, params);
        out.append(&r, params.thin_space * size);
    }
    if auto {
        // 高度必须覆盖内容（B2 判据）：放大盒子上下伸。
        out.ascent = out.ascent.max(body.ascent);
        out.descent = out.descent.max(body.descent);
    }
    out
}

/// 计算 align 各行的列锚点 x（B1，直接测量法）：先排版每行，取锚点列
/// 单元内等号字形的实际 x，所有行取最大值作锚点。改任一行左侧长度，
/// 锚点由最长行决定，故等号列位保持不变。
fn align_columns(
    fonts: &MathFonts,
    rows: &[crate::math_ast::AlignRow],
    params: &MathParams,
) -> Vec<f32> {
    align_columns_at(fonts, rows, params.font_size, params)
}

/// `align_columns` 的指定字号版本。
fn align_columns_at(
    fonts: &MathFonts,
    rows: &[crate::math_ast::AlignRow],
    size: f32,
    params: &MathParams,
) -> Vec<f32> {
    if rows.is_empty() {
        return Vec::new();
    }
    let max_anchor: usize = rows.iter().map(|r| r.anchor_col).max().unwrap_or(0);
    if max_anchor == 0 {
        return Vec::new();
    }
    // 列锚 = 各行锚点单元内等号字形的实际 x 最大值（与 layout_align 同口径）。
    let mut columns: Vec<f32> = Vec::new();
    for col in 1..=max_anchor {
        let mut anchor_x: f32 = 0.0;
        for row in rows {
            if row.anchor_col != col || col >= row.cells.len() {
                continue;
            }
            // 整行排版（与 layout_align 第一步逐字一致），测等号 x。
            let mut rb: MBox = MBox::default();
            for cell in &row.cells {
                let b: MBox = layout_expr(fonts, cell, size, params, 1);
                rb.append(&b, params.med_space * size);
            }
            let x: f32 = rb.glyphs.iter().filter(|g| g.ch == '=').map(|g| g.x).fold(0.0f32, f32::max);
            anchor_x = anchor_x.max(x);
        }
        columns.push(anchor_x);
    }
    columns
}

/// 多行对齐排版：默认逐行堆叠；`ALIGN_COLUMNS` 开启时按 `anchor_col` 对齐等号列（B1）。
fn layout_align(
    fonts: &MathFonts,
    rows: &[crate::math_ast::AlignRow],
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let do_align: bool = params.features.has(LayoutFeatures::ALIGN_COLUMNS);
    // 第一步：逐行排版，测量每行等号字形的实际 x。
    let mut row_boxes: Vec<MBox> = Vec::with_capacity(rows.len());
    let mut row_eq_x: Vec<f32> = Vec::with_capacity(rows.len());
    let mut anchor_x: f32 = 0.0;
    for row in rows {
        let mut rb: MBox = MBox::default();
        for cell in &row.cells {
            let cb: MBox = layout_expr(fonts, cell, size, params, depth + 1);
            rb.append(&cb, params.med_space * size);
        }
        let eqx: f32 = rb.glyphs.iter().filter(|g| g.ch == '=').map(|g| g.x).fold(0.0f32, f32::max);
        if row.anchor_col > 0 {
            anchor_x = anchor_x.max(eqx);
        }
        row_boxes.push(rb);
        row_eq_x.push(eqx);
    }
    // 第二步：按锚点平移各行（等号列位对齐）。
    let mut out: MBox = MBox::default();
    let mut y_offset: f32 = 0.0;
    for (i, mut rb) in row_boxes.into_iter().enumerate() {
        if do_align && rows[i].anchor_col > 0 {
            let dx: f32 = anchor_x - row_eq_x[i];
            if dx > 0.0 {
                rb.shift(dx, 0.0);
                rb.width += dx;
            }
        }
        if i == 0 {
            y_offset = rb.ascent;
            out.ascent = y_offset;
        } else {
            y_offset -= out.descent + params.matrix_row_gap * size + rb.ascent;
        }
        rb.shift(0.0, y_offset);
        out.glyphs.extend(rb.glyphs);
        out.rules.extend(rb.rules);
        out.width = out.width.max(rb.width);
        out.descent = out.descent.max(-y_offset + rb.descent);
    }
    out
}

/// 上下标排版：基座 + 右上 / 右下脚本盒。
fn layout_scripts(
    fonts: &MathFonts,
    base: &MathExpr,
    sub: Option<&MathExpr>,
    sup: Option<&MathExpr>,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let mut b: MBox = layout_expr(fonts, base, size, params, depth + 1);
    let script_size: f32 = size * params.script_scale;
    let kern: f32 = params.thin_space * size; // 基座与脚本之间的薄间隙
    // B5：MATH_SPACING 开启时叠加 italic correction（默认 0 → 逐字节同旧路径）。
    let italic: f32 = if params.features.has(LayoutFeatures::MATH_SPACING) {
        params.italic_correction * size
    } else {
        0.0
    };
    let script_x: f32 = b.width + kern + italic;
    let base_ascent: f32 = b.ascent;
    let base_descent: f32 = b.descent;

    let mut sup_box: Option<MBox> = sup.map(|e| {
        let mut sb: MBox = layout_expr(fonts, e, script_size, params, depth + 1);
        sb.set_role(GlyphRole::Script);
        sb
    });
    let mut sub_box: Option<MBox> = sub.map(|e| {
        let mut sb: MBox = layout_expr(fonts, e, script_size, params, depth + 1);
        sb.set_role(GlyphRole::Script);
        sb
    });

    let mut asc: f32 = base_ascent;
    let mut desc: f32 = base_descent;
    let mut right: f32 = b.width;
    if let Some(sb) = sup_box.as_mut() {
        let dy: f32 = params.sup_rise * size;
        sb.shift(script_x, dy);
        asc = asc.max(dy + sb.ascent);
        right = right.max(script_x + sb.width);
        b.glyphs.extend(sb.glyphs.iter().cloned());
        b.rules.extend(sb.rules.iter().cloned());
    }
    if let Some(sb) = sub_box.as_mut() {
        let dy: f32 = -params.sub_drop * size;
        sb.shift(script_x, dy);
        desc = desc.max(-dy + sb.descent);
        right = right.max(script_x + sb.width);
        b.glyphs.extend(sb.glyphs.iter().cloned());
        b.rules.extend(sb.rules.iter().cloned());
    }
    b.width = right;
    b.ascent = asc;
    b.descent = desc;
    b
}

/// 分式排版：线上分子、线下分母，各自居中于分数线。
fn layout_frac(
    fonts: &MathFonts,
    num: &MathExpr,
    den: &MathExpr,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let inner_size: f32 = size * 0.95; // 分子 / 分母相对基座略缩（观感接近 LaTeX）
    let mut num_box: MBox = layout_expr(fonts, num, inner_size, params, depth + 1);
    let mut den_box: MBox = layout_expr(fonts, den, inner_size, params, depth + 1);
    num_box.set_role(GlyphRole::Numerator);
    den_box.set_role(GlyphRole::Denominator);

    let thickness: f32 = params.rule_thickness * size;
    let axis: f32 = params.axis_height * size;
    let gap: f32 = params.frac_gap * size;
    let pad: f32 = params.frac_pad * size;

    let width: f32 = num_box.width.max(den_box.width) + pad * 2.0;
    // 分子基线上移：分数线上缘 + 间隙 + 分子下降部。
    let bar_top: f32 = axis + thickness * 0.5;
    let bar_bottom: f32 = axis - thickness * 0.5;
    let num_dy: f32 = bar_top + gap + num_box.descent;
    let den_dy: f32 = bar_bottom - gap - den_box.ascent;

    let num_dx: f32 = (width - num_box.width) * 0.5;
    let den_dx: f32 = (width - den_box.width) * 0.5;
    num_box.shift(num_dx, num_dy);
    den_box.shift(den_dx, den_dy);
    let num_ascent: f32 = num_box.ascent;
    let den_descent: f32 = den_box.descent;

    let mut out: MBox = num_box;
    out.glyphs.extend(den_box.glyphs);
    out.rules.extend(den_box.rules);
    out.rules.push(MathRule {
        kind: RuleKind::FracBar,
        x0: 0.0,
        x1: width,
        y: axis,
        thickness,
    });
    out.width = width;
    // 盒尺寸：上缘 = 分子基线 + 分子上伸；下缘 = 分母基线 − 分母下伸。
    out.ascent = num_dy + num_ascent;
    out.descent = -den_dy + den_descent;
    out
}

/// 根号排版：伸展的 √ + 覆盖被开方体的横线（+ 可选根指数）。
fn layout_sqrt(
    fonts: &MathFonts,
    index: Option<&MathExpr>,
    body: &MathExpr,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let mut body_box: MBox = layout_expr(fonts, body, size, params, depth + 1);
    body_box.set_role(GlyphRole::Radicand);

    // B4：STRETCHY_RADICALS 开启时加大 padding（横幅/右钩随高度显著伸缩），
    // 关闭时逐字走原公式（V3.1.2 逐字节不变）。
    let stretch_pad: f32 = if params.features.has(LayoutFeatures::STRETCHY_RADICALS) {
        params.sqrt_pad * 2.0 + params.rule_thickness
    } else {
        params.sqrt_pad
    };
    let pad: f32 = stretch_pad * size;
    let thickness: f32 = params.rule_thickness * size;
    // 横线高度 = 被开方体上缘 + 间隙。
    let overline_y: f32 = body_box.ascent + pad;
    // √ 纵向伸展：使其墨迹上伸覆盖横线（rad_size · ink_ascent ≥ overline_y）。
    let rad_size: f32 = (overline_y / params.ink_ascent).max(size);
    let rad_box: MBox = leaf(fonts, '√', rad_size, GlyphRole::Radical, params);
    let rad_w: f32 = rad_box.width;

    let right_pad: f32 = pad * 0.5;
    let width: f32 = rad_w + body_box.width + right_pad;

    let mut out: MBox = rad_box;
    out.glyphs.extend(body_box.glyphs.iter().cloned());
    out.rules.extend(body_box.rules.iter().cloned());
    // 被开方体右移 √ 的步进宽（基线对齐）。
    for g in out.glyphs.iter_mut().filter(|g| g.role == GlyphRole::Radicand) {
        g.x += rad_w;
    }
    for r in out.rules.iter_mut().filter(|r| r.kind != RuleKind::SqrtOverline) {
        r.x0 += rad_w;
        r.x1 += rad_w;
    }
    // 横线：从 √ 右缘略内收（与根号笔画接合）到被开方体右缘之外。
    let overline_x0: f32 = if params.features.has(LayoutFeatures::STRETCHY_RADICALS) {
        rad_w * 0.35
    } else {
        rad_w * 0.55
    };
    out.rules.push(MathRule {
        kind: RuleKind::SqrtOverline,
        x0: overline_x0,
        x1: width,
        y: overline_y,
        thickness,
    });

    let mut asc: f32 = overline_y + thickness * 0.5;
    asc = asc.max(rad_size * params.ink_ascent);

    // 根指数：缩到 sqrt_index_scale，贴横线左上方。
    if let Some(idx) = index {
        let idx_size: f32 = size * params.sqrt_index_scale;
        let mut idx_box: MBox = layout_expr(fonts, idx, idx_size, params, depth + 1);
        idx_box.set_role(GlyphRole::Index);
        let idx_dy: f32 = overline_y + thickness * 0.5 + params.thin_space * size * 0.25;
        idx_box.shift(0.0, idx_dy);
        asc = asc.max(idx_dy + idx_box.ascent);
        out.glyphs.extend(idx_box.glyphs);
        out.rules.extend(idx_box.rules);
    }

    out.width = width;
    out.ascent = asc;
    out.descent = body_box.descent;
    out
}

/// 盒内全部字形的墨迹并集（**数学坐标**：`(x0, y0, x1, y1)`，y 向上）。
///
/// 返回 `None` = 盒内没有任何可解析墨迹的字形（调用方退回盒尺寸启发值）。
fn mbox_ink(fonts: &MathFonts, b: &MBox) -> Option<(f32, f32, f32, f32)> {
    let mut x0: f32 = f32::INFINITY;
    let mut y0: f32 = f32::INFINITY;
    let mut x1: f32 = f32::NEG_INFINITY;
    let mut y1: f32 = f32::NEG_INFINITY;
    let mut any: bool = false;
    for g in &b.glyphs {
        if let Some(ink) = glyph_ink(fonts, &g.source, g.size) {
            any = true;
            x0 = x0.min(g.x + ink.left);
            x1 = x1.max(g.x + ink.right);
            // 设备方向（y 向下）→ 数学方向（y 向上）：上缘 = g.y − ink.top。
            y0 = y0.min(g.y - ink.bottom);
            y1 = y1.max(g.y - ink.top);
        }
    }
    if any {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

/// 大型算子排版：放大算子 + 上下限正上 / 正下居中堆叠。
///
/// # V3.3 的两处修复（各自 bit 门控，关闭时逐字节等于 V3.2）
/// - `INK_METRICS`：限位的水平轴从 **advance 中心**换成**墨迹中心**
///   （`InkBox::center_x`）。原因：合成字形的 advance 与墨迹各自独立给定，
///   `∫` 的墨心比 advance 中心右移 ≈ 2.7 px（24 px 基座），限位整体左偏；
/// - `BIGOP_METRICS`：限位与算子的垂直间隙从「盒启发值」换成**墨迹对墨迹**，
///   且口径由 `× op_size` 改为 `× size`（基座）。原因：V3.2 的
///   `ink_ascent(0.70) × op_size + limit_gap(0.12) × op_size` 在 `\sum` 上
///   给出 5.86 px 墨迹间隙 = 0.244 em（LaTeX display 档约 0.15 em）。
fn layout_big_op(
    fonts: &MathFonts,
    op: BigOpKind,
    sub: Option<&MathExpr>,
    sup: Option<&MathExpr>,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let op_size: f32 = size * params.big_op_scale;
    let mut op_box: MBox = leaf(fonts, op.symbol(), op_size, GlyphRole::BigOp, params);
    let limit_size: f32 = size * params.script_scale;
    let ink_center: bool = params.features.has(LayoutFeatures::INK_METRICS);
    let ink_gap: bool = params.features.has(LayoutFeatures::BIGOP_METRICS);
    let need_ink: bool = ink_center || ink_gap;
    // 间隙口径：V3.2 = limit_gap × 算子字号；V3.3 = limit_gap × 基座字号。
    let gap: f32 = if ink_gap {
        params.limit_gap * size
    } else {
        params.limit_gap * op_size
    };

    let op_source: GlyphSource = op_box.glyphs.first().map(|g| g.source)
        .unwrap_or(GlyphSource { gid: 0, origin: GlyphOrigin::Synthetic });
    let op_ink: Option<crate::metrics::InkBox> =
        if need_ink { glyph_ink(fonts, &op_source, op_size) } else { None };
    if ink_center {
        if let (Some(ink), Some(g)) = (op_ink, op_box.glyphs.first_mut()) {
            g.ink = Some(ink);
        }
    }

    let mut sup_box: Option<MBox> =
        sup.map(|e| layout_expr(fonts, e, limit_size, params, depth + 1));
    let mut sub_box: Option<MBox> =
        sub.map(|e| layout_expr(fonts, e, limit_size, params, depth + 1));
    if let Some(b) = sup_box.as_mut() {
        b.set_role(GlyphRole::UpperLimit);
    }
    if let Some(b) = sub_box.as_mut() {
        b.set_role(GlyphRole::LowerLimit);
    }
    // 限位墨迹（并集；数学坐标，相对各自基线）。两个 bit 任一开启就需要。
    let sup_ink: Option<(f32, f32, f32, f32)> =
        if need_ink { sup_box.as_ref().and_then(|b| mbox_ink(fonts, b)) } else { None };
    let sub_ink: Option<(f32, f32, f32, f32)> =
        if need_ink { sub_box.as_ref().and_then(|b| mbox_ink(fonts, b)) } else { None };
    // 限位盒的水平中心（相对限位盒左缘）：V3.2 = advance 盒中心；
    // V3.3 = 限位**墨迹**中心（这样「上下限墨心 == 算子墨心」是精确恒等式，
    // 而不是被限位字形自身的 ink/advance 偏心污染到 0.2–0.4 px 的近似）。
    let limit_center = |b: &MBox, ink: Option<(f32, f32, f32, f32)>| -> f32 {
        if ink_center {
            ink.map_or(b.width * 0.5, |(x0, _, x1, _)| (x0 + x1) * 0.5)
        } else {
            b.width * 0.5
        }
    };

    // 内容宽 = 算子 / 上限 / 下限三者最宽（算子自身在槽内居中）。
    let mut inner: f32 = op_box.width;
    if let Some(b) = &sup_box {
        inner = inner.max(b.width);
    }
    if let Some(b) = &sub_box {
        inner = inner.max(b.width);
    }

    let op_dx: f32 = (inner - op_box.width) * 0.5;
    op_box.shift(op_dx, 0.0);
    let op_ascent: f32 = op_box.ascent;
    let op_descent: f32 = op_box.descent;
    // 限位水平轴（相对算子笔位）：V3.2 = advance 中心；V3.3 = 墨迹中心。
    let axis_x: f32 = if ink_center {
        op_ink.map_or(op_box.width * 0.5, |i| i.center_x())
    } else {
        op_box.width * 0.5
    };

    let mut out: MBox = MBox::default();
    let mut asc: f32 = op_ascent;
    let mut desc: f32 = op_descent;
    if let Some(b) = sup_box.as_mut() {
        let dy: f32 = if ink_gap {
            // 墨迹对墨迹：上限墨迹下缘 距 算子墨迹上缘 gap。
            let op_asc_ink: f32 = op_ink.map_or(op_ascent, |i| i.ink_ascent());
            let sup_y0: f32 = sup_ink.map_or(-b.descent, |(_, y0, _, _)| y0);
            op_asc_ink + gap - sup_y0
        } else {
            op_ascent + gap
        };
        let dx: f32 = if ink_center {
            op_dx + axis_x - limit_center(b, sup_ink)
        } else {
            (inner - b.width) * 0.5
        };
        b.shift(dx, dy);
        asc = asc.max(dy + b.ascent);
        if let Some((_, _, _, y1)) = sup_ink {
            asc = asc.max(dy + y1);
        }
        out.glyphs.extend(b.glyphs.iter().cloned());
        out.rules.extend(b.rules.iter().cloned());
    }
    out.glyphs.extend(op_box.glyphs);
    out.rules.extend(op_box.rules);
    if let Some(b) = sub_box.as_mut() {
        let dy: f32 = if ink_gap {
            // 墨迹对墨迹：下限墨迹上缘 距 算子墨迹下缘 gap。
            let op_desc_ink: f32 = op_ink.map_or(op_descent, |i| i.ink_descent());
            let sub_y1: f32 = sub_ink.map_or(b.ascent, |(_, _, _, y1)| y1);
            -(op_desc_ink + gap) - sub_y1
        } else {
            -(op_descent + gap + b.ascent)
        };
        let dx: f32 = if ink_center {
            op_dx + axis_x - limit_center(b, sub_ink)
        } else {
            (inner - b.width) * 0.5
        };
        b.shift(dx, dy);
        desc = desc.max(-dy + b.descent);
        if let Some((_, y0, _, _)) = sub_ink {
            desc = desc.max(-(dy + y0));
        }
        out.glyphs.extend(b.glyphs.iter().cloned());
        out.rules.extend(b.rules.iter().cloned());
    }
    out.width = inner;
    out.ascent = asc;
    out.descent = desc;
    out
}

/// 矩阵排版：列宽取列内最大、同列单元居中、行基线累加。
fn layout_matrix(
    fonts: &MathFonts,
    m: &crate::math_ast::MatrixExpr,
    size: f32,
    params: &MathParams,
    depth: usize,
) -> MBox {
    let cell_size: f32 = size * 0.95;
    let empty: MathExpr = MathExpr::Row(Vec::new());
    let mut cells: Vec<Vec<MBox>> = Vec::with_capacity(m.rows);
    for r in 0..m.rows {
        let mut row: Vec<MBox> = Vec::with_capacity(m.cols);
        for c in 0..m.cols {
            let e: &MathExpr = m.cell(r, c).unwrap_or(&empty);
            let mut b: MBox = layout_expr(fonts, e, cell_size, params, depth + 1);
            b.set_role(GlyphRole::Matrix);
            row.push(b);
        }
        cells.push(row);
    }

    let col_gap: f32 = params.matrix_col_gap * size;
    let row_gap: f32 = params.matrix_row_gap * size;

    // 列宽 / 行上下伸。
    let mut col_w: Vec<f32> = vec![0.0; m.cols];
    let mut row_asc: Vec<f32> = vec![0.0; m.rows];
    let mut row_desc: Vec<f32> = vec![0.0; m.rows];
    for r in 0..m.rows {
        for c in 0..m.cols {
            let b: &MBox = &cells[r][c];
            col_w[c] = col_w[c].max(b.width);
            row_asc[r] = row_asc[r].max(b.ascent);
            row_desc[r] = row_desc[r].max(b.descent);
        }
    }
    // 列起点 x。
    let mut col_x: Vec<f32> = vec![0.0; m.cols];
    let mut acc: f32 = 0.0;
    for c in 0..m.cols {
        col_x[c] = acc;
        acc += col_w[c] + col_gap;
    }
    let width: f32 = (acc - col_gap).max(0.0);
    // 行基线 y（第 0 行最高）。
    let mut row_y: Vec<f32> = vec![0.0; m.rows];
    row_y[0] = row_asc[0];
    for r in 1..m.rows {
        row_y[r] = row_y[r - 1] - row_desc[r - 1] - row_gap - row_asc[r];
    }

    let mut out: MBox = MBox::default();
    for r in 0..m.rows {
        for c in 0..m.cols {
            let mut b: MBox = cells[r][c].clone();
            let dx: f32 = col_x[c] + (col_w[c] - b.width) * 0.5; // 列内居中
            b.shift(dx, row_y[r]);
            out.glyphs.extend(b.glyphs);
            out.rules.extend(b.rules);
        }
    }
    out.width = width;
    out.ascent = row_asc[0];
    out.descent = if m.rows == 0 { 0.0 } else { -row_y[m.rows - 1] + row_desc[m.rows - 1] };
    out
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_regular;
    use crate::math_ast::MathExpr;

    /// 记号 → 布局（缺省字号 32）。
    fn lay(src: &str) -> MathLayout {
        let e: MathExpr = MathExpr::parse(src).unwrap_or_else(|err| panic!("记法 '{src}' 解析失败：{err}"));
        let f = font_regular();
        layout_math_sized(&f, &e, 32.0)
    }

    /// 结构 1：上标在基线之上且缩到脚本字号；下标在基线之下。
    #[test]
    fn sup_sub_geometry() {
        let l: MathLayout = lay("x^2_1");
        let base: &MathGlyph = l.glyph('x').expect("基座 x");
        let sup: &MathGlyph = l.glyph('2').expect("上标 2");
        let sub: &MathGlyph = l.glyph('1').expect("下标 1");
        assert!(sup.y > base.y + 1.0, "上标须抬到基线之上：sup.y={}", sup.y);
        assert!(sub.y < base.y - 1.0, "下标须压到基线之下：sub.y={}", sub.y);
        assert!(sup.size < base.size * 0.8, "上标必须缩小：{} vs {}", sup.size, base.size);
        assert!(sup.x >= base.x + base.advance - 0.01, "上标须在基座右缘之后");
        assert!(sub.x >= base.x + base.advance - 0.01, "下标须在基座右缘之后");
        // 盒尺寸须覆盖上下标墨迹。
        assert!(l.ascent >= sup.y + sup.size * 0.6, "ascent 须覆盖上标");
        assert!(l.descent > 0.0, "下标撑出下降部");
    }

    /// 结构 2：分子在分数线上方、分母在线下方；分数线居中且覆盖分式宽。
    #[test]
    fn frac_geometry() {
        let l: MathLayout = lay("\\frac{1}{2}");
        let bar: &MathRule = l
            .rules
            .iter()
            .find(|r| r.kind == RuleKind::FracBar)
            .expect("分式必须有分数线");
        let num: &MathGlyph = l.glyph('1').expect("分子 1");
        let den: &MathGlyph = l.glyph('2').expect("分母 2");
        assert_eq!(num.role, GlyphRole::Numerator);
        assert_eq!(den.role, GlyphRole::Denominator);
        // 分子基线 > 分数线上缘 > 分数线下缘 > 分母基线。
        assert!(num.y > bar.top(), "分子须在横线上方：num.y={} bar.top={}", num.y, bar.top());
        assert!(den.y + den.size * 0.7 < bar.bottom(), "分母须在横线下方");
        assert!((bar.x0 - 0.0).abs() < 1e-4, "分数线自左缘起");
        assert!(bar.span() > 0.0 && (bar.x1 - l.width).abs() < 1e-4, "分数线覆盖整个分式宽");
        // 分子 / 分母在分数线宽度内居中：中心差 ≤ 半个字宽。
        let num_c: f32 = num.x + num.advance * 0.5;
        let den_c: f32 = den.x + den.advance * 0.5;
        assert!((num_c - l.width * 0.5).abs() < num.advance, "分子须居中：{num_c} / {}", l.width * 0.5);
        assert!((den_c - l.width * 0.5).abs() < den.advance, "分母须居中");
        // 盒尺寸：ascent 覆盖分子，descent 覆盖分母。
        assert!(l.ascent > num.y, "ascent 覆盖分子");
        assert!(l.descent > den.size * 0.7, "descent 覆盖分母");
    }

    /// 结构 3：根号横线覆盖被开方体且在被开方体上方；√ 在左缘。
    #[test]
    fn sqrt_geometry() {
        let l: MathLayout = lay("\\sqrt{x+1}");
        let rule: &MathRule = l
            .rules
            .iter()
            .find(|r| r.kind == RuleKind::SqrtOverline)
            .expect("根号必须有横线");
        let rad: &MathGlyph = l.glyph('√').expect("根号字形");
        assert_eq!(rad.role, GlyphRole::Radical);
        assert!(rad.x <= 1e-4, "√ 在最左缘");
        let body: Vec<&MathGlyph> = l.glyphs_with_role(GlyphRole::Radicand).collect();
        assert!(!body.is_empty(), "必须有被开方体字形");
        for g in &body {
            assert!(g.x >= rule.x0 - 1e-4, "被开方体须在横线覆盖范围内（左端）");
            assert!(g.x + g.advance <= rule.x1 + 0.5, "被开方体须在横线覆盖范围内（右端）");
            assert!(rule.top() > g.y, "横线须在被开方体之上：rule.top={} g.y={}", rule.top(), g.y);
            assert!((g.y - 0.0).abs() < 1e-4, "被开方体应在基线上");
        }
        assert!(l.ascent >= rule.top() - 1e-4, "ascent 覆盖横线：{} vs {}", l.ascent, rule.top());
    }

    /// 结构 3b：带根指数 —— 指数缩到左下、位于横线之上。
    #[test]
    fn sqrt_index_geometry() {
        let l: MathLayout = lay("\\sqrt[3]{x}");
        let idx: &MathGlyph = l.glyph_with_role(GlyphRole::Index).expect("根指数字形");
        let rule: &MathRule = l
            .rules
            .iter()
            .find(|r| r.kind == RuleKind::SqrtOverline)
            .expect("横线");
        assert!(idx.y >= rule.top() - 1e-4, "根指数须在横线之上");
        assert!(idx.size < 32.0 * 0.6, "根指数须缩小：{}", idx.size);
        assert!(idx.x < 8.0, "根指数贴左缘");
    }

    /// 结构 4：大型算子上下限在算子正上 / 正下居中。
    #[test]
    fn big_op_limits_geometry() {
        let l: MathLayout = lay("\\sum_{i=1}^{n}");
        let op: &MathGlyph = l.glyph_with_role(GlyphRole::BigOp).expect("∑ 字形");
        let up: &MathGlyph = l.glyph_with_role(GlyphRole::UpperLimit).expect("上限 n");
        let lo: &MathGlyph = l.glyph_with_role(GlyphRole::LowerLimit).expect("下限 i");
        assert!(op.size > 32.0, "算子放大：{}", op.size);
        // 上限在算子上方、下限在算子下方（算子墨迹之外）。
        assert!(up.y > op.y, "上限须在算子上方");
        assert!(lo.y < op.y, "下限须在算子下方");
        assert!(up.y - up.size * 0.2 > op.y + op.size * 0.6, "上限须在算子墨迹上方");
        assert!(lo.y + lo.size * 0.7 < op.y - op.size * 0.2, "下限须在算子墨迹下方");
        // 居中：上限 / 下限**盒**的水平中心 ≈ 算子的水平中心。
        let op_c: f32 = op.x + op.advance * 0.5;
        let box_c = |role: GlyphRole| -> f32 {
            let mut lo: f32 = f32::INFINITY;
            let mut hi: f32 = f32::NEG_INFINITY;
            for g in l.glyphs_with_role(role) {
                lo = lo.min(g.x);
                hi = hi.max(g.x + g.advance);
            }
            (lo + hi) * 0.5
        };
        let up_c: f32 = box_c(GlyphRole::UpperLimit);
        let lo_c: f32 = box_c(GlyphRole::LowerLimit);
        assert!((up_c - op_c).abs() < 1e-3, "上限盒须水平居中于算子：{up_c} vs {op_c}");
        assert!((lo_c - op_c).abs() < 1e-3, "下限盒须水平居中于算子：{lo_c} vs {op_c}");
        assert!(l.ascent > up.y && l.descent > 0.0);
    }

    /// 结构 5：矩阵 —— 同列单元 x 中心对齐，行自上而下排列。
    #[test]
    fn matrix_geometry() {
        let l: MathLayout = lay("\\matrix{a & b \\\\ c & d}");
        let g: Vec<&MathGlyph> = l.glyphs_with_role(GlyphRole::Matrix).collect();
        assert_eq!(g.len(), 4, "2×2 矩阵应有 4 个字形");
        let find = |ch: char| -> &MathGlyph { l.glyph(ch).unwrap_or_else(|| panic!("缺少 {ch}")) };
        let (a, b, c, d) = (find('a'), find('b'), find('c'), find('d'));
        // 列对齐：同列（a/c、b/d）的 x 中心一致。
        assert!(
            ((a.x + a.advance * 0.5) - (c.x + c.advance * 0.5)).abs() < 1e-3,
            "第 0 列单元须同 x 中心：a={} c={}",
            a.x,
            c.x
        );
        assert!(
            ((b.x + b.advance * 0.5) - (d.x + d.advance * 0.5)).abs() < 1e-3,
            "第 1 列单元须同 x 中心"
        );
        // 行对齐：同一行 y 相同；第 0 行在第 1 行之上。
        assert!((a.y - b.y).abs() < 1e-3, "同行 y 必须一致");
        assert!((c.y - d.y).abs() < 1e-3, "同行 y 必须一致");
        assert!(a.y > c.y, "第 0 行须在第 1 行上方：{} vs {}", a.y, c.y);
        // 第 1 列在第 0 列右侧。
        assert!(b.x > a.x, "第 1 列须在第 0 列右侧");
        // 4×4 矩阵列严格递增（列对齐的更强证据）。
        let wide: MathLayout = lay("\\matrix{1 & 2 & 3 \\\\ 4 & 5 & 6 \\\\ 7 & 8 & 9}");
        let mut cols: Vec<f32> = wide
            .glyphs_with_role(GlyphRole::Matrix)
            .take(3)
            .map(|g| g.x + g.advance * 0.5)
            .collect();
        let n = cols.len();
        assert_eq!(n, 3);
        let sorted: bool = cols.windows(2).all(|w| w[1] > w[0]);
        assert!(sorted, "列中心须单调右移：{cols:?}");
        cols.clear();
    }

    /// 五类结构全覆盖 → 字形非空（渲染出字的直接证据）。
    #[test]
    fn all_structures_produce_glyphs() {
        let cases: [&str; 5] =
            ["x^2_1", "\\frac{dy}{dx}", "\\sqrt[3]{x}", "\\int_{0}^{1} f", "\\matrix{a & b \\\\ c & d}"];
        for src in cases {
            let l: MathLayout = lay(src);
            assert!(!l.glyphs.is_empty(), "'{src}' 必须排版出字形");
            assert!(l.width > 0.0, "'{src}' 宽度须为正");
            assert!(l.ascent > 0.0 && l.descent >= 0.0, "'{src}' 盒尺寸须非负");
        }
    }

    /// 非法参数 → 空布局（不 panic）。
    #[test]
    fn invalid_params_degrade() {
        let f = font_regular();
        let e: MathExpr = MathExpr::parse("x").expect("x");
        for size in [0.0f32, -4.0, f32::NAN, f32::INFINITY] {
            let l: MathLayout = layout_math(&f, &e, &MathParams { font_size: size, ..MathParams::default() });
            assert!(l.is_empty(), "非法字号 {size} 须退化为空布局");
        }
    }

    /// 深嵌套不 panic（防御性上限）。
    #[test]
    fn deep_nesting_does_not_panic() {
        let mut e: MathExpr = MathExpr::num("1");
        for _ in 0..40 {
            e = MathExpr::frac(e, MathExpr::num("2"));
        }
        let f = font_regular();
        let l: MathLayout = layout_math_sized(&f, &e, 20.0);
        // 只要不 panic 且输出有限即通过。
        assert!(l.width.is_finite() && l.ascent.is_finite() && l.descent.is_finite());
    }
}
