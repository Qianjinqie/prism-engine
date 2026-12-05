//! 参数声明与联动轨道负载（V3.2 · P0-d）：`Track::Param` 的数据负载。
//!
//! author 层只持有本模块的 [`ParamTrack`]（纯数据 + 表达式），帧循环在
//! `eval_all` 后把 `&EvalContext` 分发给四消费者——求值负载定义在 mathviz，
//! author 只做「每帧传 context」的薄接线（架构 §2.1 无倒置）。

use crate::eval::{ParamExprDyn, ParamSource, ParamValue};

/// 参数标识（u32；同一 ParamTrack 内唯一）。
pub type ParamId = u32;

/// 约定参数 id：复参数 `s`（P0-d 联动核心；四消费者同源读取）。
pub const PARAM_S: ParamId = 1;
/// 约定参数 id：`|ζ(s)|` 标量（HUD 读数）。
pub const PARAM_ZETA_ABS: ParamId = 2;
/// 约定参数 id：ζ(s) 复数。
pub const PARAM_ZETA: ParamId = 3;
/// 约定参数 id：公式标注串。
pub const PARAM_FORMULA: ParamId = 4;
/// 约定参数 id：复参数 s 的复平面坐标（P0-d 动点；实部随 s 变）。
pub const PARAM_S_COMPLEX: ParamId = 5;
/// 约定参数 id：矩阵 / 积分复杂公式串（P0-e 视觉断言）。
pub const PARAM_FORMULA_MATRIX: ParamId = 6;

/// 参数声明：id + 人类可读名 + 值来源 + 依赖（拓扑序提示）。
#[derive(Debug, Clone)]
pub struct ParamSpec {
    /// 参数 id。
    pub id: ParamId,
    /// 人类可读名（如 "s"）。
    pub name: String,
    /// 值来源。
    pub source: ParamSource,
    /// 依赖的其它参数 id（确定性求值序提示）。
    pub deps: Vec<ParamId>,
}

impl ParamSpec {
    /// 构造参数声明。
    pub fn new(id: ParamId, name: impl Into<String>, source: ParamSource) -> Self {
        Self { id, name: name.into(), source, deps: Vec::new() }
    }

    /// 追加依赖（链式）。
    pub fn with_deps(mut self, deps: Vec<ParamId>) -> Self {
        self.deps = deps;
        self
    }
}

/// 公式标注来源（现解析现排版；字符串或绑定到参数 id）。
#[derive(Debug, Clone)]
pub enum FormulaSource {
    /// 固定公式串。
    Literal(String),
    /// 从上下文的 `ParamValue::Formula` 取。
    FromParam(ParamId),
}

/// 曲面变形种类（P0 最小集：幅度 / 频率 / 相位；只从 context 读 s）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeformKind {
    /// 幅度变形（乘子）。
    Amplitude,
    /// 频率变形（相位缩放）。
    Frequency,
    /// 相位偏移。
    Phase,
}

/// 四消费者描述（render 帧循环按此分发同一个 `&EvalContext`）。
#[derive(Debug, Clone)]
pub enum ParamConsumer {
    /// 复平面动点：从 context 读复数参数，投影到视口。
    ComplexPlaneDot {
        /// 参数 id（值为 Complex）。
        id: ParamId,
        /// 视口（设备像素矩形 + 数学坐标域）。
        viewport: (f32, f32, f32, f32, f64, f64, f64, f64),
    },
    /// 数字 HUD：从 context 读标量，定点格式化。
    NumberHud {
        /// 参数 id（值为 Scalar）。
        id: ParamId,
        /// 前缀（如 "|ζ(s)| = "）。
        prefix: String,
        /// 小数位。
        decimals: u32,
        /// 屏幕 x/y。
        x: f32,
        /// 屏幕 y。
        y: f32,
        /// 字号。
        size: f32,
        /// 颜色 RGBA。
        color: [f32; 4],
    },
    /// 公式标注：现解析现排版（走 `layout_math_with_features`）。
    FormulaBadge {
        /// 公式来源。
        source: FormulaSource,
        /// 屏幕 x/y（基线）。
        x: f32,
        /// 基线 y。
        y: f32,
        /// 字号。
        size: f32,
        /// 颜色 RGBA。
        color: [f32; 4],
    },
    /// Surface3D 变形：从 context 读标量驱动曲面。
    Surface3DDeform {
        /// 参数 id（值为 Scalar 或 Complex）。
        id: ParamId,
        /// 变形种类。
        which: DeformKind,
        /// 视口矩形。
        rect: (f32, f32, f32, f32),
    },
    /// 坐标轴：从 context 读标量，绘制随参数移动的标尺探针。
    Axes {
        /// 参数 id（值为 Scalar）。
        id: ParamId,
        /// 视口矩形。
        rect: (f32, f32, f32, f32),
    },
    /// 三线数表：从 context 读标量，数字与小数值随参数变化。
    Table {
        /// 参数 id（值为 Scalar）。
        id: ParamId,
        /// 表格左上角。
        origin: (f32, f32),
        /// 列宽（px）。
        col_w: Vec<f32>,
        /// 行高（px）。
        row_h: f32,
    },
    /// 公式符号脉冲高亮（V3.3 · T04 · §6.3）：定位公式里某字符第 `nth` 次出现，
    /// 按 1 Hz 脉冲增亮（仅在目标字形墨迹盒内，外扩 2px）。
    ///
    /// 同源：`nth` 由作者静态指定（参数→符号是作者知识，不引入运行时推断），
    /// `hz`/`amp` 由 `EvalContext.time` 驱动（每帧只读同一快照）。
    FormulaSpot {
        /// 公式来源（现解析现排版）。
        source: FormulaSource,
        /// 屏幕 x / 基线 y。
        x: f32,
        /// 基线 y。
        y: f32,
        /// 字号。
        size: f32,
        /// 基础颜色 RGBA。
        color: [f32; 4],
        /// 目标字符（如 '∞' / '∑'）。
        ch: char,
        /// 第几次出现（0 起）。
        nth: usize,
        /// 脉冲幅度（0 = 常亮）。
        amp: f32,
        /// 脉冲频率（Hz）。
        hz: f32,
    },
    /// domain coloring：把复变函数压成色相 + 明度铺满矩形（V3.3 · T03 · §5.2）。
    ///
    /// 表按 `(domain, cols, rows, func)` **每个镜头算一次**（调用方缓存），
    /// 推拉只在表上做仿射采样 —— 这里给的是**时间窗内的缩放曲线**。
    DomainColoring {
        /// 视口矩形 `(x, y, w, h)`。
        rect: (f32, f32, f32, f32),
        /// 数学域 `(re0, re1, im0, im1)`。
        domain: (f64, f64, f64, f64),
        /// 表列数。
        cols: usize,
        /// 表行数。
        rows: usize,
        /// 着色函数。
        func: crate::domain_coloring::ColoringFunc,
        /// 推拉起点（缩放系数）。
        zoom_from: f64,
        /// 推拉终点。
        zoom_to: f64,
        /// 时间窗 `(t0, t1)`：窗内从 `zoom_from` 线性到 `zoom_to`；窗外取端点。
        window: (f32, f32),
        /// 是否画边框（细线，帮助观众看出"这是一张图"）。
        frame: bool,
        /// 亮度系数（1 = 全亮；背景层建议 0.30–0.45）。只压 RGB 不改色相。
        dim: f32,
    },
}

/// 镜头内缓动（V3.3 · T04 · §6.2）：进度 ∈ [0,1] 的纯函数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraEase {
    /// 线性。
    #[default]
    Linear,
    /// 二次缓入。
    QuadIn,
    /// 二次缓出。
    QuadOut,
    /// 三次缓入缓出。
    CubicInOut,
}

impl CameraEase {
    /// 求值（先把 u 钳到 [0,1]，再按种类分派；无状态、确定性）。
    pub fn apply(self, u: f32) -> f32 {
        let u = u.max(0.0).min(1.0);
        match self {
            Self::Linear => u,
            Self::QuadIn => u * u,
            Self::QuadOut => {
                let x = 1.0 - u;
                1.0 - x * x
            }
            Self::CubicInOut => {
                if u < 0.5 {
                    4.0 * u * u * u
                } else {
                    let x = -2.0 * u + 2.0;
                    1.0 - x * x * x / 2.0
                }
            }
        }
    }
}

/// 镜头推拉（V3.3 · T04 · §6.2）：纯函数 of 镜头内时间，作用于数学域 → Viewport。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraMove {
    /// 不动（`apply_camera` 时 Viewport 逐位不变）。
    None,
    /// 缩放：系数从 `from` 到 `to`（1.0 = 原始域；<1 推近）。
    Zoom { from: f32, to: f32, ease: CameraEase },
    /// 平移：数学域中心从 `from` 到 `to`（跨度不变）。
    Pan { from: (f64, f64), to: (f64, f64), ease: CameraEase },
}

impl Default for CameraMove {
    fn default() -> Self {
        Self::None
    }
}

/// 参数联动轨负载（author::spec::Track::Param 持有）：声明 + 表达式 + 消费者。
#[derive(Debug, Clone)]
pub struct ParamTrack {
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒；None = 片尾）。
    pub out_at: Option<f32>,
    /// 参数声明（源 + 依赖；eval_all 前按此采样预填）。
    pub params: Vec<ParamSpec>,
    /// 求值表达式（按拓扑序排列；每个纯函数）。
    pub exprs: Vec<ParamExprDyn>,
    /// 四消费者描述（共享同一个 &EvalContext）。
    pub consumers: Vec<ParamConsumer>,
    /// 镜头推拉（V3.3 · T04；默认 None = 不动，向后兼容）。
    pub camera: CameraMove,
    /// 镜头时长（秒；camera 归一化分母；默认 30.0）。
    pub camera_dur: f32,
}

impl ParamTrack {
    /// 构造空负载（at=0，无淡变）。
    pub fn new() -> Self {
        Self {
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
            params: Vec::new(),
            exprs: Vec::new(),
            consumers: Vec::new(),
            camera: CameraMove::None,
            camera_dur: 30.0,
        }
    }

    /// 追加参数声明（链式）。
    pub fn with_param(mut self, spec: ParamSpec) -> Self {
        self.params.push(spec);
        self
    }

    /// 追加求值表达式（链式）。
    pub fn with_expr(mut self, expr: ParamExprDyn) -> Self {
        self.exprs.push(expr);
        self
    }

    /// 追加消费者（链式）。
    pub fn with_consumer(mut self, c: ParamConsumer) -> Self {
        self.consumers.push(c);
        self
    }

    /// 设置镜头推拉（链式；V3.3 · T04）。
    pub fn with_camera(mut self, cam: CameraMove) -> Self {
        self.camera = cam;
        self
    }

    /// 设置镜头时长（链式；camera 归一化分母）。
    pub fn with_camera_dur(mut self, dur: f32) -> Self {
        self.camera_dur = dur.max(1e-6);
        self
    }

    /// 采样本帧参数源 → `Vec<(ParamId, ParamValue)>`（供 eval_all 预填）。
    pub fn sample_sources(&self, t: f64) -> Vec<(ParamId, ParamValue)> {
        self.params
            .iter()
            .map(|spec| (spec.id, spec.source.sample_scalar(t)))
            .collect()
    }
}

impl Default for ParamTrack {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_track_builder_and_sample() {
        let track = ParamTrack::new()
            .with_param(ParamSpec::new(1, "s", ParamSource::Const(ParamValue::Scalar(2.0))))
            .with_expr(ParamExprDyn::new(2, |ctx| {
                ParamValue::Scalar(ctx.scalar(1).unwrap_or(0.0) * 3.0)
            }))
            .with_consumer(ParamConsumer::NumberHud {
                id: 2,
                prefix: "v=".into(),
                decimals: 2,
                x: 10.0,
                y: 20.0,
                size: 20.0,
                color: [1.0; 4],
            });
        assert_eq!(track.params.len(), 1);
        assert_eq!(track.exprs.len(), 1);
        assert_eq!(track.consumers.len(), 1);
        let sources = track.sample_sources(0.0);
        assert_eq!(sources, vec![(1, ParamValue::Scalar(2.0))]);
    }
}
