//! 声明式规格：作者对外唯一需要构造的数据结构。
//!
//! 作者只写一份 [`ClipSpec`]（画幅 / 背景 / 若干轨道），再调用一次
//! [`crate::render_short`] 即可产出 MP4。所有"脏活"都收进渲染实现内部。

use crate::easing::EasingKind;
pub use crate::timeline::TimeRef;
use prism_text::presets::CaptionStyle;
use std::sync::Arc;

/// 自定义字体入口（V3.6 · N25）。
///
/// 字体是用户资产，引擎只留入口、不夹带第三方二进制（D2 / 字体合规）：
/// - `path = Some(..)`：运行时优先读用户字体文件（两级目录
///   `.prism/fonts/` → `~/.prism/fonts/` 由调用方解析后传入）；
/// - `bytes`：无文件时的程序化占位字节（默认内嵌 OFL 子集）；
/// - 最终一律装配成 `FontSet` 并走 `resolve_glyph` / `GlyphOrigin::Chain(i)`
///   回退链，链尾接内置 Noto Sans Math 子集，绝不静默 tofu。
///
/// 保持 `Copy` 是为了向后兼容：既有 `FormulaPart::Text(.., FontKind, ..)`
/// 等用法不需要改动。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomFontSpec {
    /// 字体标签（诊断信息）。
    pub label: &'static str,
    /// 占位字节（用户提供优先；缺省时用内嵌 OFL 子集）。
    pub bytes: &'static [u8],
    /// 用户字体文件路径（`None` = 用 `bytes`）。
    pub path: Option<&'static str>,
}

/// 字体选择。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontKind {
    /// 粗体。
    Bold,
    /// 常规。
    Regular,
    /// 自定义字体（N25：手写 / 便利贴字形入口，走回退链）。
    Custom(&'static CustomFontSpec),
}

/// 背景预设。
#[derive(Debug, Clone)]
pub enum Background {
    /// 自定义垂直渐变（top → bottom，RGB）。
    Gradient {
        /// 顶部颜色（线性 RGB，0..1）。
        top: [f32; 3],
        /// 底部颜色（线性 RGB，0..1）。
        bottom: [f32; 3],
    },
    /// 项目默认：深藏青 → 靛蓝 + 冷青辉光（即原 demo 视觉）。
    DarkGlow,
    /// 极光预设：深色渐变上叠加青绿 / 青蓝水平流动色带（`Fbm` 噪声驱动）。
    Aurora,
    /// 扫描线预设：暗渐变 + 等距水平细扫描线（CRT 质感）。
    Scanline,
    /// 近纯黑预设：极微垂直渐变（≈#020203 → #040406）+ 极弱中性冷白辉光 +
    /// 暗角 + 缓慢波动，**无彩色辉光、无扫描线**。用于数学 / 纪录片类高对比
    /// 画面——避免 `DarkGlow` 的冷青辉光把背景染成"蓝色科技 PPT"的塑料感。
    DeepBlack,
}

/// 逐字 kinetic 入场轨道。
#[derive(Debug, Clone)]
pub struct KineticText {
    /// 文本内容。
    pub content: String,
    /// 字体。
    pub font: FontKind,
    /// 字号（px）。
    pub size: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 入场起始秒。
    pub at: f32,
    /// 相邻字符入场间隔（秒）。
    pub stagger: f32,
    /// 单字入场时长（秒）。
    pub per_char: f32,
    /// 入场起始缩放（1.0 = 无缩放动画）。
    pub scale_from: f32,
    /// 入场纵向升起幅度（px）。
    pub rise_px: f32,
    /// 入场缓动。
    pub easing: EasingKind,
    /// 基线 y（像素）。
    pub y: f32,
    /// 全局淡入时长（秒）；0 = 无额外淡入（沿用逐字缓动）。
    pub in_sec: f32,
    /// 全局淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 水平锚点：文本布局盒的水平中心（像素）；`None` = 画幅水平中心
    /// `width * 0.5`（与 v1 行为逐位一致）。
    pub center_x: Option<f32>,
}

/// 静态（带字距、可淡入淡出）文字轨道。
#[derive(Debug, Clone)]
pub struct StaticText {
    /// 文本内容。
    pub content: String,
    /// 字体。
    pub font: FontKind,
    /// 字号（px）。
    pub size: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 字间追踪（px）。
    pub letter_spacing: f32,
    /// 基线 y（像素）。
    pub y: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 水平锚点：文本布局盒的水平中心（像素）；`None` = 画幅水平中心
    /// `width * 0.5`（与 v1 行为逐位一致）。
    pub center_x: Option<f32>,
}

/// 打字机文字轨道：逐字显示 + 可选闪烁光标。
///
/// 渲染逻辑（见 `render::draw_typewriter`）：可见字符数
/// `n = floor((t - at) * cps).clamp(0, glyphs.len())`，只画前 `n` 个字形；
/// 光标在最后一个可见字形之后按 `fract(t * cursor_blink_hz)` 闪烁。
#[derive(Debug, Clone)]
pub struct TypewriterText {
    /// 文本内容。
    pub content: String,
    /// 字体。
    pub font: FontKind,
    /// 字号（px）。
    pub size: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 出现起始秒。
    pub at: f32,
    /// 基线 y（像素）。
    pub y: f32,
    /// 打字速度（字符/秒；建议 8..20，量级约 12；`<= 0` 视为立即全文显示）。
    pub cps: f32,
    /// 是否显示闪烁光标。
    pub cursor: bool,
    /// 光标闪烁频率（Hz；`<= 0` 时常亮）。
    pub cursor_blink_hz: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 字间追踪（px）。
    pub letter_spacing: f32,
    /// 水平锚点：文本布局盒的水平中心（像素）；`None` = 画幅水平中心
    /// `width * 0.5`（与 v1 行为逐位一致）。
    pub center_x: Option<f32>,
}

/// 装饰线（矩形色条，可淡入淡出）。
#[derive(Debug, Clone)]
pub struct AccentLine {
    /// 中心 x（像素）。
    pub center_x: f32,
    /// 顶部 y（像素）。
    pub y: f32,
    /// 宽（像素）。
    pub w: f32,
    /// 高（像素）。
    pub h: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
}

/// 收尾字幕条轨道（复用 `prism-text::presets::render_caption`）。
#[derive(Debug, Clone)]
pub struct Caption {
    /// 文本内容。
    pub content: String,
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 字幕条样式。
    pub style: CaptionStyle,
}

/// 叠加层图源：纯色面板 / 垂直渐变面板 / 预渲染 RGBA 缓冲。
#[derive(Debug, Clone)]
pub enum ImageSource {
    /// 纯色面板（直通 alpha 线性 RGBA，0..1）。
    Solid([f32; 4]),
    /// 垂直渐变面板（top → bottom，直通 alpha 线性 RGBA，0..1）。
    Gradient {
        /// 顶部颜色。
        top: [f32; 4],
        /// 底部颜色。
        bottom: [f32; 4],
    },
    /// 预渲染 RGBA8 缓冲（行主序，`data.len() == width·height·4`）。
    Buffer {
        /// 像素数据（RGBA8，行主序）。
        data: Vec<u8>,
        /// 宽（像素）。
        width: u32,
        /// 高（像素）。
        height: u32,
    },
}

/// 图像叠加层轨道：用一张 RGBA 缓冲（或纯色 / 渐变面板）做叠加，支持
/// 淡入淡出与位移（入场由 `move_from` 缓动归零，出场退回 `move_from`）。
#[derive(Debug, Clone)]
pub struct ImageTrack {
    /// 图源。
    pub source: ImageSource,
    /// 左上角 x（像素，未含位移偏移）。
    pub x: f32,
    /// 左上角 y（像素，未含位移偏移）。
    pub y: f32,
    /// 宽（像素）。
    pub w: f32,
    /// 高（像素）。
    pub h: f32,
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 入场起始位移（设备像素）；淡入时由该位移缓动归零，淡出时退回。
    pub move_from: [f32; 2],
}

/// 图元种类（用 `prism-raster` 的 `fill_path` 光栅化）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeKind {
    /// 直角矩形。
    Rect,
    /// 圆角矩形。
    RoundRect {
        /// 圆角半径（px）。
        radius: f32,
    },
    /// 椭圆。
    Ellipse,
}

/// 矢量图元叠加轨道（圆角矩形 / 椭圆等）。
#[derive(Debug, Clone)]
pub struct ShapeTrack {
    /// 图元种类。
    pub kind: ShapeKind,
    /// 包围盒左上角 x（像素）。
    pub x: f32,
    /// 包围盒左上角 y（像素）。
    pub y: f32,
    /// 包围盒宽（像素）。
    pub w: f32,
    /// 包围盒高（像素）。
    pub h: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
}

/// 折线路径轨道：自由曲线 / 折线的描边或半透明面积填充。
///
/// 与 [`ShapeTrack`] 同为声明式矢量叠加层，但不受图元种类限制——曲线由
/// 调用方采样成折线后交给本轨道（如 `y = sin(x)/x` 采样 ~48 点）。渲染
/// 逻辑（见 `render::draw_path_track`）：
/// - `fill = false`：按 `width` 逐段描边（`prism-raster::draw_line`）；
/// - `fill = true`：自动闭合整条路径并填充（`prism-raster::fill_path`）；
/// - `draw_sec > 0` 时描边带绘制进度动画（只画到折线总长的
///   `p = clamp((t-at)/draw_sec, 0, 1)` 比例，最后一段可截断）；
/// - `at` / `in_sec` / `out_sec` 淡入淡出语义与其它轨道一致。
#[derive(Debug, Clone)]
pub struct PathTrack {
    /// 折线顶点（设备像素，至少 2 个点；少于 2 个点渲染时跳过该轨道）。
    pub points: Vec<[f32; 2]>,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 描边宽度（px；`fill = false` 时生效）。
    pub width: f32,
    /// `true` = 闭合路径并填充（半透明面积）；`false` = 描边。
    pub fill: bool,
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 绘制进度动画时长（秒；0 = 立即全显，仅描边模式生效）。
    pub draw_sec: f32,
    /// 是否闭合（描边时首尾相连画闭合段；填充时自动闭合）。
    pub closed: bool,
}

/// 时间参数化折线变形轨道（Morph）：从折线 `from` 连续变形到折线 `to`，
/// 用于数学动画（割线收敛成切线、公式符号变形等）。
///
/// 帧内求值（见 `render::draw_morph`）：按场景时间 `t` 计算
/// `u = clamp((t - at) / dur, 0, 1)`，`e = ease(u)`，逐点
/// `lerp(from[i], to[i], e)` 得到当前折线；随后进入与 [`PathTrack`]
/// **完全相同的光栅核心**（`render::paint_polyline`）——描边 / 填充 /
/// `closed` / `draw_sec` 绘制进度 / `at` / `in_sec` / `out_sec` /
/// `out_at` 淡入淡出语义全部与 [`PathTrack`] 一致。
///
/// 点数不等时按索引配对，只渲染 `min(from.len(), to.len())` 个点（多出的
/// 点忽略）。
///
/// 字段说明：本仓库无 `PathStyle` / `FillStyle` / `FadeSpec` 类型，按设计
/// 指示照抄 [`PathTrack`] 的现有字段——`color` + `width` 即描边样式，
/// `fill: bool` 即填充开关（填充色同 `color`），`at` / `in_sec` /
/// `out_sec` / `out_at` 即淡入淡出；`dur <= 0` 时 `t >= at` 直接取 `to`。
/// 折线家族（[`PathTrack`] / [`DynPathTrack`]）均无 `center_x`（几何为
/// 绝对设备像素，文本变体的水平锚点语义不适用），故本结构亦不设该字段。
#[derive(Debug, Clone)]
pub struct MorphSpec {
    /// 起点折线（设备像素）。
    pub from: Vec<[f32; 2]>,
    /// 终点折线（设备像素；与 `from` 同点数为正常情形）。
    pub to: Vec<[f32; 2]>,
    /// 颜色（直通 alpha 线性 RGBA，0..1；描边与填充共用）。
    pub color: [f32; 4],
    /// 描边宽度（px；`fill = false` 时生效）。
    pub width: f32,
    /// `true` = 闭合路径并填充（半透明面积）；`false` = 描边。
    pub fill: bool,
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到
    /// `at`。语义与 [`PathTrack::out_at`] 一致。
    pub out_at: Option<f32>,
    /// 绘制进度动画时长（秒；0 = 立即全显，仅描边模式生效；语义与
    /// [`PathTrack::draw_sec`] 一致）。
    pub draw_sec: f32,
    /// 是否闭合（描边时首尾相连画闭合段；填充时自动闭合）。
    pub closed: bool,
    /// 变形缓动（作用于进度 `u`）。
    pub ease: EasingKind,
    /// 变形时长（秒；`<= 0` 时 `t >= at` 直接显示 `to`，否则显示 `from`）。
    pub dur: f32,
}

/// Morph **几何核心**：`prism_core::sceneseq::MorphSpec` 的类型别名。
///
/// v1.5-C（ADR-18）下沉取舍（以「改动最小」为准）：本文件上方 [`MorphSpec`]
/// 还带 `color` / `width` / `fill` / `at` / `in_sec` / `out_sec` / `out_at` /
/// `draw_sec` / `closed` / `ease`（`EasingKind` 属本 crate）等**呈现字段**，
/// 整体下沉会把 author 的缓动 / 淡变类型拖进 core（反向依赖）。故只把它
/// 与呈现无关的**几何部分**（`from` / `to` 折线 + DSL 路径引用）下沉到
/// `prism-core`，author 侧通过本别名 + [`MorphSpec::geometry`] 委托引用。
pub type MorphGeometry = prism_core::sceneseq::MorphSpec;

impl MorphSpec {
    /// 取出几何核心（`from` / `to` 折线副本；路径引用为本类型未涉及的 `None`）。
    pub fn geometry(&self) -> MorphGeometry {
        MorphGeometry::new(self.from.clone(), self.to.clone())
    }
}

/// 动态几何闭包类型：场景绝对时间 `t`（秒）→ 设备像素折线。
///
/// - 必须是纯函数（禁止内部可变状态、时钟、随机源）；
/// - `Fn + Send + Sync` 保证可并行渲染时跨线程安全；
/// - 用 [`Arc`] 装载：`Track` 的 `derive(Clone)` 依赖 `Arc<dyn Fn>` 的
///   `Clone`（`Arc<T: ?Sized>` 即 `Clone`）；`Debug` 由 [`DynPathTrack`]
///   手工实现（`geom` 打印为 `<dyn geom>`），从而 `Track` / `ClipSpec` 的
///   `#[derive(Debug, Clone)]` 不破。
pub type GeomFn = Arc<dyn Fn(f32) -> Vec<[f32; 2]> + Send + Sync>;

/// 计数器读数的时间函数（「f∘ease 复合」）：场景绝对时间 `t`（秒）
/// → 读数标量。
///
/// 与 [`GeomFn`] 同纪律：纯函数（禁内部可变状态 / 时钟 / 随机源）、
/// `Fn + Send + Sync`（并行渲染跨线程安全）、[`Arc`] 装载（`Clone` 依赖）。
///
/// 存在意义：单缓动 Counter 只能表达 `from + (to−from)·easing(u)`——**一重**
/// 函数；而动点沿曲线运动需要 `y = f(x(t))` 的**复合**追踪（x 走缓动、
/// y 由 x 经 f 得出）。把该复合显式化为时间函数后，HUD 读数与
/// [`DynPathTrack`] 几何可派生自**同一个纯函数**（同参同时钟），「读数
/// 恒等」铁律从「近似恒等」升级为「逐位恒等」。
pub type ValueFn = Arc<dyn Fn(f32) -> f32 + Send + Sync>;

/// 时间参数化折线轨道（E1）：每帧求值 `geom(t)` 后进入与 [`PathTrack`]
/// **完全相同的光栅核心**（`render::paint_polyline`）。
///
/// 不变量（渲染层强制，违约跳过轨道不 panic，与 [`PathTrack`] 既有纪律
/// 一致）：
/// 1. `geom(t)` 返回点数 < 2 → 跳过；
/// 2. 任一点坐标非有限（NaN/Inf）→ 跳过；
/// 3. `env <= 0`（at 之前 / 淡出完毕）→ 跳过；
/// 4. `fill = true` 时忽略 `width` / `draw_sec` / `closed`（填充自动闭合）。
#[derive(Clone)]
pub struct DynPathTrack {
    /// 几何发生器；参数为场景绝对时间 `t`（秒，非 `t - at`）。
    pub geom: GeomFn,
    /// 颜色（直通 alpha 线性 RGBA，0..1；渲染层乘 env 信封）。
    pub color: [f32; 4],
    /// 描边宽度（px；`fill = false` 且 `width <= 0` 时跳过描边）。
    pub width: f32,
    /// `true` = 闭合路径并填充（半透明面积）；`false` = 描边。
    pub fill: bool,
    /// 出现起始秒。
    pub at: f32,
    /// 淡入时长（秒）；0 = 无额外淡入。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出（锚 duration 末，同 [`PathTrack`]）。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 绘制进度动画时长（秒；0 = 立即全显，仅描边模式生效）。
    pub draw_sec: f32,
    /// 是否闭合（描边时首尾相连画闭合段；填充时自动闭合）。
    pub closed: bool,
}

impl std::fmt::Debug for DynPathTrack {
    /// 手工 `Debug`：打印除 `geom` 外全部字段（`dyn Fn` 无 `Debug`），
    /// `geom` 显示为 `<dyn geom>`。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DynPathTrack")
            .field("geom", &"<dyn geom>")
            .field("color", &self.color)
            .field("width", &self.width)
            .field("fill", &self.fill)
            .field("at", &self.at)
            .field("in_sec", &self.in_sec)
            .field("out_sec", &self.out_sec)
            .field("draw_sec", &self.draw_sec)
            .field("closed", &self.closed)
            .finish()
    }
}

/// 实时数值读数轨道（E2，Manif 式教学 HUD）：逐帧把
/// `from + (to - from) * easing(u)` 格式化为 ASCII 定点文本，复用
/// [`render::draw_static`] 既有文本管线（零新光栅代码、零新字体风险）。
///
/// 读数只含拉丁字母 / 数字 / `.` / `-` / 空格（PrismSansSC 字体内齐全），
/// **不使用科学计数法**（`{:.N}` 定点格式）；`decimals > 6` 钳 6。
///
/// 「读数恒等」工程约定：`(from, to, dur_sec, easing)` 必须与
/// 对应 [`DynPathTrack`] 的几何参数派生自**同一个纯函数**，禁止两处各写
/// 常数——这是「HUD 读数与画面恒等」的工程保证。
///
/// # `value_at` 输出映射（f∘ease）
///
/// [`CounterText::value_at`] 为 `Some(f)` 时，读数改写为 `f(t)`（场景绝对
/// 秒，与 [`DynPathTrack::geom`] 同一时钟）——动点沿曲线 `f(x(t))` 运动时，
/// HUD 与几何可共享同一纯函数，逐位恒等；此时 `from` / `to` / `dur_sec` /
/// `easing` 退化为**设计包络备案**（窗口与量程文档），不参与求值。
#[derive(Clone)]
pub struct CounterText {
    /// 文本前缀，如 `"m = "` / `"S = "` / `"n = "`。
    pub prefix: String,
    /// 滚动起始值。
    pub from: f32,
    /// 滚动终止值。
    pub to: f32,
    /// 起始秒。
    pub at: f32,
    /// 滚动时长（秒；`<= 0` 时 `t >= at` 直接显示 `to`）。
    pub dur_sec: f32,
    /// 缓动（与对应几何动画同参，保证「读数恒等」）。
    pub easing: EasingKind,
    /// 小数位（0..=6；>6 钳 6）。
    pub decimals: u32,
    /// 字体。
    pub font: FontKind,
    /// 字号（px）。
    pub size: f32,
    /// 颜色（直通 alpha 线性 RGBA，0..1）。
    pub color: [f32; 4],
    /// 水平锚点（E3 同语义）；`None` = 画幅中心。
    pub center_x: Option<f32>,
    /// 基线 y（像素）。
    pub y: f32,
    /// 字间追踪（px）。
    pub letter_spacing: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
    /// 读数时间函数（f∘ease；`None` = 沿用 `from`/`to`/`easing` 单缓动）。
    ///
    /// `Some(f)` ⇒ 读数 = `f(t)`（场景绝对秒，与 [`DynPathTrack::geom`] 同
    /// 时钟；`f` 须为纯函数且返回有限值，`-0.0` 由渲染层归一）。此时
    /// `from` / `to` / `dur_sec` / `easing` 不参与求值（仅设计包络备案）。
    pub value_at: Option<ValueFn>,
}

impl std::fmt::Debug for CounterText {
    /// 手工 `Debug`：打印除 `value_at` 外全部字段（`dyn Fn` 无 `Debug`），
    /// `value_at` 显示为 `<dyn value_at>`（与 [`DynPathTrack`] 的 `geom`
    /// 同款处理，保住 `Track` / `ClipSpec` 的 `derive(Debug)`）。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CounterText")
            .field("prefix", &self.prefix)
            .field("from", &self.from)
            .field("to", &self.to)
            .field("at", &self.at)
            .field("dur_sec", &self.dur_sec)
            .field("easing", &self.easing)
            .field("decimals", &self.decimals)
            .field("font", &self.font)
            .field("size", &self.size)
            .field("color", &self.color)
            .field("center_x", &self.center_x)
            .field("y", &self.y)
            .field("letter_spacing", &self.letter_spacing)
            .field("in_sec", &self.in_sec)
            .field("out_sec", &self.out_sec)
            .field("out_at", &self.out_at)
            .field("value_at", &self.value_at.as_ref().map(|_| "<dyn value_at>"))
            .finish()
    }
}

/// 帧序列轨道（E4）：RGBA8 帧序列 + 源帧率，按场景时间取帧后经
/// [`render::blit_rgba8`] 合成（与 [`ImageTrack`] 的 Buffer 分支共用
/// blit 核心，零拷贝借入）。
///
/// 取帧公式：`idx = clamp(floor((t - at) * src_fps), 0, frames.len()-1)`
/// （渲染层以帧索引整数算术实现，避免浮点边界误差，见
/// [`render::draw_sequence`]）。src_fps=15、画布 fps=30 ⇒ 每源帧连续显示
/// 2 个画布帧。
///
/// 不变量（违约跳过轨道不 panic）：`frames` 空 / 帧字节数 ≠
/// `width·height·4` / `width|height ≠ 画幅` / `src_fps ≤ 0` ⇒ 跳过。
#[derive(Debug, Clone)]
pub struct SequenceTrack {
    /// RGBA8 行主序帧序列，每帧 `width·height·4` 字节。
    pub frames: Vec<Vec<u8>>,
    /// 源帧宽（像素；必须等于画幅宽，不符则该轨跳过）。
    pub width: u32,
    /// 源帧高（像素；必须等于画幅高，不符则该轨跳过）。
    pub height: u32,
    /// 源帧率（帧/秒；>0 生效，<=0 跳过）。
    pub src_fps: u32,
    /// 场景内起始秒。
    pub at: f32,
    /// 淡入时长（秒）。
    pub in_sec: f32,
    /// 淡出时长（秒）；0 = 不淡出。
    pub out_sec: f32,
    /// 淡出绝对锚点（场景秒）；`Some(a)` 时淡出自 `a` 起（`out_sec` 秒内
    /// 平滑归 0，`out_sec = 0` 时 `a` 处硬切），支撑分拍阶跃 staging
    /// （同一位置多条顺序轨轮流显现）；`None` = 缺省锚定片尾
    /// （`duration - out_sec`）。非有限值按 `None` 处理；早于 `at` 时钳到 `at`。
    pub out_at: Option<f32>,
}

/// 轨道枚举：一支短片由若干轨道构成。
#[derive(Debug, Clone)]
pub enum Track {
    /// 逐字 kinetic 入场文字。
    Kinetic(KineticText),
    /// 静态文字。
    Static(StaticText),
    /// 打字机文字（逐字显示 + 可选闪烁光标）。
    Typewriter(TypewriterText),
    /// 装饰线。
    Accent(AccentLine),
    /// 字幕条。
    Caption(Caption),
    /// 图像 / 面板叠加层。
    Image(ImageTrack),
    /// 矢量图元叠加层。
    Shape(ShapeTrack),
    /// 折线路径叠加层（自由曲线描边 / 面积填充，带绘制进度动画）。
    Path(PathTrack),
    /// 时间参数化折线变形叠加层（Morph：从 `from` 连续变形到 `to`，
    /// 与 [`PathTrack`] 共用光栅核心）。
    Morph(MorphSpec),
    /// 时间参数化折线叠加层（每帧求值 `geom(t)`，与 [`PathTrack`] 共用
    /// 光栅核心）。
    DynPath(DynPathTrack),
    /// 实时数值读数（ASCII 定点文本 HUD）。
    Counter(CounterText),
    /// 帧序列叠加层（按场景时间从源帧序列取帧）。
    Sequence(SequenceTrack),
    /// 参数联动轨（V3.2 · P0-d）：每帧先求值一次 `EvalContext`，四消费者同源。
    Param(prism_mathviz::param::ParamTrack),
    // ---- V3.4 能力补齐（新增变体，旧变体语义零改动）----
    /// G1/N13 公式时间维度 + 局部改写。
    Formula(FormulaTrack),
    /// G3 手绘标注层。
    Annot(AnnotTrack),
    /// N20 方向性入场 / 退场。
    Directional(DirectionalCard),
    /// N14 元素计数驱动布局。
    Count(CountTrack),
    /// N15/N18 表格重填 + 逐格着色。
    Table(TableTrack),
    /// N21 节点图。
    NodeGraph(NodeGraphTrack),
    /// N22 进度轴 / 导航条。
    Progress(ProgressAxisTrack),
    /// G2 元素附着 / 跨视图连线。
    Attach(AttachTrack),
    /// N16 矢量层参与实拍构图（透视 + 投影）。
    Projection(ProjectionTrack),
    /// G4 遮罩与混合模式。
    Composite(CompositeTrack),
    /// G5 镜头自由度（帧末统一应用）。
    CameraFx(CameraFxTrack),
    /// F1 后处理 pass（帧末统一应用）。
    PostFx(PostFxTrack),
    /// F6 程序化纹理。
    TextureBg(TextureBgTrack),
    /// F7 调色（帧末统一应用）。
    Grade(GradeTrack),
    /// G7 史料模板层。
    History(HistoryCardTrack),
    /// N19 共享元素过渡（match cut 降级版）。
    MatchCut(MatchCutTrack),
    // ---- V3.6 能力补齐（12 项；旧变体语义零改动）----
    /// N23 运动拖尾 / 径向光束条痕（连续场主体图元，非滤镜）。
    Trail(TrailTrack),
    /// N24 代码 / 终端截图渲染 + 语法高亮。
    Code(CodeTrack),
    /// N25 手写字体 + 便利贴 / 拍立得贴纸。
    Sticky(StickyNoteTrack),
    /// N26 尺度 / 数量级可视化。
    Scale(ScaleTrack),
    /// N27 仪表盘 / 极坐标图元。
    Gauge(GaugeTrack),
    /// N28 透视网格状态映射（依赖 F8 的 3D 通道）。
    Board3D(Board3DTrack),
    /// N29 异质双视口同屏联动（代码 | 3D，共享 EvalContext）。
    DualViewport(DualViewportTrack),
    /// N30 锥面 / 螺旋 / 沿路径布局（CountLayout 扩展，复用 CountTrack）。
    /// F8 3D 场景 / 模型导入接出片（新增深度通道）。
    Scene3D(Scene3DTrack),
    /// F10 粒子系统接出片（发射器内置 N23 拖尾）。
    ParticleField(ParticleFieldTrack),
    /// F11 生成艺术接出片（复用 PathTrack 光栅核心）。
    GenArt(GenArtTrack),
}

impl Track {
    /// 把本轨内全部 `TimeRef` 一次性解析为绝对秒数（N17）。
    pub fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        match self {
            Self::Formula(t) => t.resolve_times(table),
            Self::Annot(t) => t.resolve_times(table),
            Self::Directional(t) => t.resolve_times(table),
            Self::Count(t) => t.resolve_times(table),
            Self::Table(t) => t.resolve_times(table),
            Self::NodeGraph(t) => t.resolve_times(table),
            Self::Progress(t) => t.resolve_times(table),
            Self::Attach(t) => t.resolve_times(table),
            Self::Projection(t) => t.resolve_times(table),
            Self::Composite(t) => t.resolve_times(table),
            Self::CameraFx(t) => t.resolve_times(table),
            Self::PostFx(t) => t.resolve_times(table),
            Self::TextureBg(t) => t.resolve_times(table),
            Self::Grade(t) => t.resolve_times(table),
            Self::History(t) => t.resolve_times(table),
            Self::MatchCut(t) => t.resolve_times(table),
            Self::Trail(t) => t.resolve_times(table),
            Self::Code(t) => t.resolve_times(table),
            Self::Sticky(t) => t.resolve_times(table),
            Self::Scale(t) => t.resolve_times(table),
            Self::Gauge(t) => t.resolve_times(table),
            Self::Board3D(t) => t.resolve_times(table),
            Self::DualViewport(t) => t.resolve_times(table),
            Self::Scene3D(t) => t.resolve_times(table),
            Self::ParticleField(t) => t.resolve_times(table),
            Self::GenArt(t) => t.resolve_times(table),
            // 旧轨全为绝对秒数，无需解析（向后兼容）。
            _ => {}
        }
    }
}

/// 短片声明式规格——作者对外唯一需要构造的结构。
#[derive(Debug, Clone)]
pub struct ClipSpec {
    /// 画幅宽（像素）。
    pub width: u32,
    /// 画幅高（像素）。
    pub height: u32,
    /// 帧率（帧/秒）。
    pub fps: u32,
    /// 时长（秒）。
    pub duration: f32,
    /// 背景预设。
    pub background: Background,
    /// JPEG 质量（1..=100）。
    pub jpeg_quality: u8,
    /// 轨道列表（任意类型，可空）。
    pub tracks: Vec<Track>,
}

impl ClipSpec {
    /// 帧数（向上取整，保证末秒不丢帧；至少 1 帧）。
    #[inline]
    pub fn frame_count(&self) -> usize {
        (self.fps as f32 * self.duration).ceil().max(1.0) as usize
    }
}

// ---- 多场景拼接：转场 ----

/// 擦除方向（[`Transition::Wipe`] 用）。
///
/// 语义统一描述为"新片段（b）的入场侧与分界线推进方向"：
/// - [`WipeDir::Left`]：b 自左侧入场，分界线向右推进；
/// - [`WipeDir::Right`]：b 自右侧入场，分界线向左推进；
/// - [`WipeDir::Up`]：b 自底部入场，分界线向上推进；
/// - [`WipeDir::Down`]：b 自顶部入场，分界线向下推进。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WipeDir {
    /// b 自左侧入场（分界线向右推进）。
    Left,
    /// b 自右侧入场（分界线向左推进）。
    Right,
    /// b 自底部入场（分界线向上推进）。
    Up,
    /// b 自顶部入场（分界线向下推进）。
    Down,
}

/// 场景间转场类型（**纯后处理**：只在帧序列层做混合，不触碰渲染核心）。
///
/// 由 [`crate::render_short_concat`] / [`crate::render_short_concat_avi`]
/// 消费：相邻两段子片的重叠区内逐帧按本枚举混合。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transition {
    /// 交叉溶解：重叠帧 RGB 逐通道线性插值（`k = (i+1)/(t+1)`），
    /// alpha 恒 255，结果 clamp 0..255。
    Fade,
    /// 线性擦除：按方向用位置阈值逐像素选源（带 2px 平滑过渡带，
    /// 避免硬边），见 [`concat_with_transition`](crate::render) 的文档。
    Wipe {
        /// 擦除方向。
        dir: WipeDir,
    },
    /// 随机像素溶解（语义对齐 `prism-postfx` 的 `Dissolve`——
    /// 宪章 C4 对照 #4「剪映 / iMovie Dissolve」）：逐像素以
    /// `hash2(seed, x, y) < k` 决定显影新片段 `b`，否则保留旧片段 `a`。
    ///
    /// 与 [`Transition::Fade`] 的差别：Fade 是全帧线性插值（每像素同时
    /// 含 A/B，中间帧是「稀释的叠影」）；Dissolve 是像素级阈值显影
    /// （每像素非 A 即 B，中间帧是「A/B 像素并存的颗粒过渡」）——
    /// 后者是 NLE 语境「溶解转场」的标准形态，颗粒感还能自然掩盖
    /// 两场景画风/噪点差异（如 S6→S7 的 2D→3D 画质断层）。
    ///
    /// 端点精确：`hash2 ∈ [0,1)`，`k=0` 时无像素显影（逐位等于 `a`）、
    /// `k=1` 时全部显影（逐位等于 `b`）。
    Dissolve {
        /// 显影种子（决定哪些像素先显影的确定性图案；同 seed 同图案）。
        seed: u64,
    },
    /// 推移：两帧作为**同一画面**整体平移——`a` 退出一侧、
    /// `b` 从对侧入场（硬接缝，无平滑带，保端点逐位精确）。
    ///
    /// 语义与 [`WipeDir`] 对齐（描述 `b` 的入场侧）：`b` 自 `dir` 侧
    /// 入场，`a` 从对侧退出。推移带明确的方向性（段落推进感），适合
    /// 视觉语言连续的相邻章节（S4→S5 / S5→S6 的计算场景链）。
    Push {
        /// `b` 的入场侧（`a` 从对侧退出）。
        dir: WipeDir,
    },
}

// ===========================================================================
// V3.4 · 能力补齐（G/F/N 全部编号落在 Track 变体上，不改任何旧字段）
// ===========================================================================
//
// 设计纪律：所有新能力都是**新增 Track 变体**，旧 `ClipSpec` / 旧 Track 的
// 字段一个不动——因此 V3.1–V3.3 的黄金测试、台本、API 全部逐位兼容。
// 新轨道的“动作时刻”一律用 [`TimeRef`]，在 `Shot::to_clip` 阶段解析为绝对
// 秒数（N17）；渲染层只看到 `Absolute`。

/// 时间引用可解析trait：把内部全部 `TimeRef` 一次性解析为绝对秒数。
pub trait TimeBound {
    /// 原地解析（`Shot::to_clip` 调用；渲染层不再解析）。
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]);
}

#[inline]
fn resolve_one(r: &mut TimeRef, table: &[Vec<(f32, f32)>]) {
    *r = TimeRef::Absolute(r.resolve(table));
}

// ---- G1 / N13：公式时间维度 + 局部改写 ----

/// 带时间戳的公式 atom（G1）。
///
/// `x/y/size` 为公式坐标（y 向上），由 `prism_text::math_layout` 输出后
/// 交给本结构；`at` 为该 atom 的显影时刻；`key` 是跨改写保持身份的稳定键
/// （N19 match cut 也复用它）。
#[derive(Debug, Clone)]
pub struct MathAtom {
    /// 字符（经 `FontSet::resolve_glyph` 回退链渲染，不得为 tofu）。
    pub ch: char,
    /// 公式坐标 x（相对公式左缘）。
    pub x: f32,
    /// 公式坐标 y（基线以上为正）。
    pub y: f32,
    /// 字号（px）。
    pub size: f32,
    /// 显影时刻（N17：可绑定字幕）。
    pub at: TimeRef,
    /// 该 atom 的颜色（逐项变色 / 高亮）。
    pub color: [f32; 4],
}

/// 公式局部改写（N13）：把第 `index` 个 atom 就地换成 `ch`。
///
/// `to_x` / `to_y` 为 `Some` 时逐点 tween 到新位置（如 `xⁿ → nˣ` 的底数/指数
/// 对调）；`None` 表示位置不变。未列入 `rewrites` 的 atom **位置与像素完全
/// 不变**——这是验收口径的机械保证，不是近似。
#[derive(Debug, Clone)]
pub struct AtomRewrite {
    /// 被改写的 atom 下标。
    pub index: usize,
    /// 改写起始时刻（N17 可绑定字幕）。
    pub at: TimeRef,
    /// tween 时长（秒；`<=0` 为瞬时替换）。
    pub dur: f32,
    /// 替换后的字符。
    pub ch: char,
    /// 目标 x（`None` = 保持原位）。
    pub to_x: Option<f32>,
    /// 目标 y（`None` = 保持原位）。
    pub to_y: Option<f32>,
    /// 替换后的颜色。
    pub color: [f32; 4],
}

/// 公式轨道（G1 + N13）：逐 atom 显影 / 变色 / 就地改写。
#[derive(Debug, Clone)]
pub struct FormulaTrack {
    /// 带时间戳的 atom 序列。
    pub atoms: Vec<MathAtom>,
    /// 公式左缘 x（设备像素）。
    pub x: f32,
    /// 公式基线 y（设备像素）。
    pub baseline_y: f32,
    /// atom 显影淡入时长（秒）。
    pub reveal_sec: f32,
    /// 局部改写表（N13）。
    pub rewrites: Vec<AtomRewrite>,
    /// 整轨出现时刻。
    pub at: TimeRef,
    /// 整轨淡入时长。
    pub in_sec: f32,
    /// 整轨淡出时长。
    pub out_sec: f32,
    /// 整轨淡出绝对锚点。
    pub out_at: Option<f32>,
}

impl TimeBound for FormulaTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
        for a in &mut self.atoms { resolve_one(&mut a.at, table); }
        for r in &mut self.rewrites { resolve_one(&mut r.at, table); }
    }
}

/// 改写后的 atom 状态（纯函数结果，供测试与渲染共用）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtomState {
    /// 当前字符。
    pub ch: char,
    /// 当前 x。
    pub x: f32,
    /// 当前 y。
    pub y: f32,
    /// 当前颜色。
    pub color: [f32; 4],
    /// 显影不透明度（0 = 尚未显影）。
    pub alpha: f32,
}

// ---- G3：手绘标注层 ----

/// 标注几何（全部为设备像素坐标）。
#[derive(Debug, Clone)]
pub enum AnnotKind {
    /// 箭头（带绘制进度；端点改坐标箭头必须跟着变）。
    Arrow {
        /// 起点。
        from: [f32; 2],
        /// 终点。
        to: [f32; 2],
        /// 箭头翼长（px）。
        head: f32,
    },
    /// 手绘圈选（椭圆 + 确定性抖动）。
    Circle {
        /// 中心 x。
        cx: f32,
        /// 中心 y。
        cy: f32,
        /// 横半径。
        rx: f32,
        /// 纵半径。
        ry: f32,
        /// 抖动幅度（px；0 = 规则椭圆）。
        wobble: f32,
    },
    /// 下划线 / 上划线。
    Underline {
        /// 左端 x。
        x0: f32,
        /// 右端 x。
        x1: f32,
        /// 基线 y。
        y: f32,
        /// 抖动幅度。
        wobble: f32,
    },
    /// 局部放大框（内框 + 到原位置的引线）。
    Magnifier {
        /// 框左 x。
        x: f32,
        /// 框顶 y。
        y: f32,
        /// 框宽。
        w: f32,
        /// 框高。
        h: f32,
        /// 放大倍率（>1；改变倍率画面必须变）。
        zoom: f32,
    },
    /// 手写批注（文本；逐字显影）。
    Note {
        /// 批注内容。
        text: String,
        /// 基线 x。
        x: f32,
        /// 基线 y。
        y: f32,
        /// 字号。
        size: f32,
    },
}

/// 手绘标注轨道（G3）：所有标注都带绘制进度。
#[derive(Debug, Clone)]
pub struct AnnotTrack {
    /// 标注几何。
    pub kind: AnnotKind,
    /// 颜色。
    pub color: [f32; 4],
    /// 线宽（px）。
    pub width: f32,
    /// 出现时刻。
    pub at: TimeRef,
    /// 绘制时长（秒）。
    pub draw_sec: f32,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for AnnotTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N20：方向性入场 / 退场 ----

/// 运动方向（N20：改方向参数，轨迹必须变）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// 自左侧入场 / 向左退场。
    Left,
    /// 自右侧入场 / 向右退场。
    Right,
    /// 自上方入场 / 向上退场。
    Up,
    /// 自下方入场 / 向下退场。
    Down,
}

impl Direction {
    /// 单位方向向量（设备坐标，y 向下）。
    #[inline]
    pub fn vector(self) -> [f32; 2] {
        match self {
            Self::Left => [-1.0, 0.0],
            Self::Right => [1.0, 0.0],
            Self::Up => [0.0, -1.0],
            Self::Down => [0.0, 1.0],
        }
    }
}

/// 方向性入场/退场卡片（N20）：取代淡入淡出。
#[derive(Debug, Clone)]
pub struct DirectionalCard {
    /// 卡片文字。
    pub content: String,
    /// 落位矩形 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 卡片底色。
    pub color: [f32; 4],
    /// 文字色。
    pub text_color: [f32; 4],
    /// 字号。
    pub size: f32,
    /// 入场时刻。
    pub at: TimeRef,
    /// 入场时长（秒）。
    pub in_sec: f32,
    /// 退场时刻。
    pub exit_at: TimeRef,
    /// 退场时长（秒）。
    pub exit_dur: f32,
    /// 入场方向。
    pub dir_in: Direction,
    /// 退场方向。
    pub dir_out: Direction,
    /// 位移距离（px）。
    pub distance: f32,
    /// 退场是否压暗（`true` = 压暗退出）。
    pub dim_exit: bool,
}

impl TimeBound for DirectionalCard {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
        resolve_one(&mut self.exit_at, table);
    }
}

/// 方向卡片在时刻 `t` 的状态（纯函数）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionState {
    /// 当前左上角 x。
    pub x: f32,
    /// 当前左上角 y。
    pub y: f32,
    /// 亮度乘子（压暗退出 < 1）。
    pub dim: f32,
}

// ---- N14：元素计数驱动布局 ----

/// 自动排布方式（N14）。
#[derive(Debug, Clone, PartialEq)]
pub enum CountLayout {
    /// 单行等距。
    Row,
    /// 网格（显式列数；元素数不足时末行左对齐）。
    Grid {
        /// 列数。
        cols: usize,
    },
    /// 圆周等距。
    Circle {
        /// 半径（px）。
        radius: f32,
    },
    // ---- V3.6 · N30：三种连续场布局 ----
    /// 锥面布局：沿高度螺旋收束到锥顶（圆锥点阵 / 光锥）。
    Cone {
        /// 底面半径（px）。
        radius: f32,
        /// 锥高（px）。
        height: f32,
    },
    /// 平面螺旋（阿基米德螺线，确定性逐点求值）。
    Spiral {
        /// 圈数。
        turns: f32,
    },
    /// 沿折线路径等距排布（用户提供的点集；无素材时给程序化占位折线）。
    Path {
        /// 路径顶点（设备像素）。
        points: Vec<[f32; 2]>,
    },
}

/// 参数 → 个数 → 自动排布（2 → 6 → 36）。
#[derive(Debug, Clone)]
pub struct CountTrack {
    /// 元素个数（参数驱动）。
    pub count: usize,
    /// 排布方式。
    pub layout: CountLayout,
    /// 布局盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 单个元素边长（px）。
    pub size: f32,
    /// 元素颜色。
    pub color: [f32; 4],
    /// 出现时刻。
    pub at: TimeRef,
    /// 逐个显影总时长（秒；第 i 个在 `at + i * reveal_sec / count` 出现）。
    pub reveal_sec: f32,
}

impl TimeBound for CountTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N15 / N18：表格重填 + 逐格状态着色 ----

/// 表格轨道（N15 + N18）：格线位置只由 `rows/cols/box_rect` 决定，
/// 值与颜色由 `values` / `states` 决定 → 改参数值时格线位置不变。
#[derive(Debug, Clone)]
pub struct TableTrack {
    /// 行数。
    pub rows: usize,
    /// 列数。
    pub cols: usize,
    /// 表格盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 单元格文本（行主序；不足的格留空）。
    pub values: Vec<String>,
    /// 每格离散状态（行主序；索引 `palette`）。
    pub states: Vec<u8>,
    /// 状态色表。
    pub palette: Vec<[f32; 4]>,
    /// 文本色。
    pub text_color: [f32; 4],
    /// 格线色。
    pub grid_color: [f32; 4],
    /// 字号。
    pub font_size: f32,
    /// 出现时刻。
    pub at: TimeRef,
    /// 逐格显影总时长（秒）。
    pub reveal_sec: f32,
}

impl TimeBound for TableTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N21：节点图 ----

/// 节点图组件（N21）：节点逐个出现 + 连线逐条画出。
#[derive(Debug, Clone)]
pub struct NodeGraphTrack {
    /// 节点中心（设备像素）。
    pub nodes: Vec<[f32; 2]>,
    /// 边（节点下标对）。
    pub edges: Vec<(usize, usize)>,
    /// 节点标签（可短于节点数）。
    pub labels: Vec<String>,
    /// 节点半径。
    pub radius: f32,
    /// 节点颜色。
    pub node_color: [f32; 4],
    /// 边颜色。
    pub edge_color: [f32; 4],
    /// 标签色。
    pub text_color: [f32; 4],
    /// 标签字号。
    pub font_size: f32,
    /// 出现时刻。
    pub at: TimeRef,
    /// 节点逐个出现总时长。
    pub node_sec: f32,
    /// 连线逐条画出总时长。
    pub edge_sec: f32,
}

impl TimeBound for NodeGraphTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N22：进度轴 / 导航条 ----

/// 横向进度轴（N22）：轴 + 逐段填充 + 章节刻度。
#[derive(Debug, Clone)]
pub struct ProgressAxisTrack {
    /// 左 x。
    pub x: f32,
    /// 顶 y。
    pub y: f32,
    /// 总宽。
    pub w: f32,
    /// 轴高。
    pub h: f32,
    /// 目标进度（0..1）。
    pub progress: f32,
    /// 章节刻度位置（0..1）。
    pub chapters: Vec<f32>,
    /// 填充色。
    pub fill_color: [f32; 4],
    /// 底轴色。
    pub back_color: [f32; 4],
    /// 刻度色。
    pub tick_color: [f32; 4],
    /// 出现时刻。
    pub at: TimeRef,
    /// 填充时长。
    pub fill_sec: f32,
}

impl TimeBound for ProgressAxisTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- G2：元素附着 / 跨视图连线 ----

/// 附着目标（G2）。
#[derive(Debug, Clone)]
pub enum AttachTarget {
    /// 点沿折线按参数 `param ∈ [0,1]` 定位（路径改形状，点必须跟着走）。
    PathParam {
        /// 折线顶点。
        path: Vec<[f32; 2]>,
        /// 路径参数（0 = 起点，1 = 终点）。
        param: f32,
    },
    /// 绑定到某个元素位置（标签跟随）。
    Element {
        /// 元素锚点。
        point: [f32; 2],
    },
}

impl AttachTarget {
    /// 解析为设备坐标。
    pub fn point(&self) -> [f32; 2] {
        match self {
            Self::Element { point } => *point,
            Self::PathParam { path, param } => {
                if path.len() < 2 {
                    return [0.0, 0.0];
                }
                let p = param.clamp(0.0, 1.0);
                let total: f32 = path.windows(2).map(|w| {
                    let dx = w[1][0] - w[0][0];
                    let dy = w[1][1] - w[0][1];
                    (dx * dx + dy * dy).sqrt()
                }).sum();
                if total <= 0.0 {
                    return path[0];
                }
                let mut want = total * p;
                for w in path.windows(2) {
                    let dx = w[1][0] - w[0][0];
                    let dy = w[1][1] - w[0][1];
                    let seg = (dx * dx + dy * dy).sqrt();
                    if seg <= 0.0 { continue; }
                    if want <= seg {
                        let u = want / seg;
                        return [w[0][0] + dx * u, w[0][1] + dy * u];
                    }
                    want -= seg;
                }
                path[path.len() - 1]
            }
        }
    }
}

/// 附着轨道（G2）：点绑路径 / 标签绑元素 / 跨视图连线。
#[derive(Debug, Clone)]
pub struct AttachTrack {
    /// 多个附着目标（≥2 且 `link=true` 即跨视图连线）。
    pub targets: Vec<AttachTarget>,
    /// 点半径。
    pub radius: f32,
    /// 点 / 连线颜色。
    pub color: [f32; 4],
    /// 是否把目标依次连线（跨视图联动标记）。
    pub link: bool,
    /// 附着标签（绑定到第一个目标）。
    pub label: Option<String>,
    /// 标签字号。
    pub font_size: f32,
    /// 出现时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for AttachTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N16：矢量层参与实拍构图 ----

/// 透视投影轨道（N16）：把图源映射到任意四边形（带投影/阴影）。
#[derive(Debug, Clone)]
pub struct ProjectionTrack {
    /// 图源（用户提供优先；缺失时用程序化纯色/渐变占位）。
    pub source: ImageSource,
    /// 目标四边形 `[TL, TR, BR, BL]`（设备像素）。
    pub quad: [[f32; 2]; 4],
    /// 阴影偏移（px）。
    pub shadow: [f32; 2],
    /// 阴影不透明度。
    pub shadow_alpha: f32,
    /// 出现时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for ProjectionTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- G4：遮罩与混合模式 ----

/// 图层混合模式（G4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    /// 常规 alpha 合成。
    Normal,
    /// 线性加算。
    Add,
    /// 滤色。
    Screen,
    /// 正片叠底。
    Multiply,
}

/// 遮罩形状（G4；矩形 / 椭圆，像素级裁剪）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaskShape {
    /// 矩形 `[x, y, w, h]`。
    Rect([f32; 4]),
    /// 椭圆包围盒 `[x, y, w, h]`。
    Ellipse([f32; 4]),
}

/// 带遮罩与混合模式的合成轨道（G4）。
#[derive(Debug, Clone)]
pub struct CompositeTrack {
    /// 图源。
    pub source: ImageSource,
    /// 落位 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 混合模式。
    pub blend: BlendMode,
    /// 可选遮罩。
    pub mask: Option<MaskShape>,
    /// 出现时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for CompositeTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- G5：镜头自由度 ----

/// 全帧镜头效果（G5）：旋转 / 跟随 / 震动；在帧末统一应用。
#[derive(Debug, Clone)]
pub struct CameraFxTrack {
    /// 旋转角（度；绕 `pivot`）。
    pub rotation_deg: f32,
    /// 旋转中心（`None` = 画幅中心）。
    pub pivot: Option<[f32; 2]>,
    /// 跟随目标点（画面中心移向该点）。
    pub follow: Option<[f32; 2]>,
    /// 震动幅度（px；接 `prism_anim::Wiggle` 确定性噪声）。
    pub shake: f32,
    /// 震动种子。
    pub seed: u64,
    /// 生效时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
    // ---- V3.6 · F9：相机预设接出片（旧字段语义零改动，默认 None）----
    /// 推拉摇移预设（Dolly/Truck/Pedestal/Pant/Tilt/Zoom），逐时刻 `pose(t)`。
    pub camera_move: Option<prism_anim::CameraMove>,
    /// 希区柯克变焦（位置-焦距耦合）。
    pub dolly_zoom: Option<prism_anim::DollyZoom>,
}

impl TimeBound for CameraFxTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F1：后处理链 ----

/// 出片后处理 pass（F1）：bloom + 暗角 + 颗粒，接 `prism-postfx`。
#[derive(Debug, Clone)]
pub struct PostFxTrack {
    /// 是否启用 bloom。
    pub bloom: bool,
    /// bloom 阈值。
    pub bloom_threshold: f32,
    /// bloom 半径。
    pub bloom_radius: u32,
    /// bloom 强度。
    pub bloom_intensity: f32,
    /// 是否启用暗角。
    pub vignette: bool,
    /// 暗角强度。
    pub vignette_strength: f32,
    /// 暗角起点。
    pub vignette_inner: f32,
    /// 是否启用颗粒。
    pub grain: bool,
    /// 颗粒幅度。
    pub grain_amount: f32,
    /// 颗粒种子。
    pub grain_seed: u64,
    /// 生效时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for PostFxTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F6：纹理 ----

/// 程序化纹理种类（F6，接 `prism-texture`）。
#[derive(Debug, Clone)]
pub enum TextureKind {
    /// 纸张纤维。
    Paper {
        /// 纤维强度。
        fiber: f32,
        /// 斑块强度。
        blotch: f32,
        /// 纸基色。
        base: [f32; 3],
    },
    /// 噪波。
    Noise {
        /// 噪波幅度。
        amount: f32,
    },
}

/// 纹理叠加轨道（F6）。
#[derive(Debug, Clone)]
pub struct TextureBgTrack {
    /// 纹理种类。
    pub kind: TextureKind,
    /// 落位 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 叠加不透明度。
    pub alpha: f32,
    /// 种子。
    pub seed: u64,
    /// 出现时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for TextureBgTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F7：调色 ----

/// 二级调色轨道（F7，接 `prism-aesthetic::LiftGammaGain`）。
#[derive(Debug, Clone)]
pub struct GradeTrack {
    /// lift（RGB）。
    pub lift: [f32; 3],
    /// gamma（RGB）。
    pub gamma: [f32; 3],
    /// gain（RGB）。
    pub gain: [f32; 3],
    /// 生效时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for GradeTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- G7：史料模板层 ----

/// 史料排版模板（G7）：五类纪录片论据，全部基于 Image/StaticText/线。
#[derive(Debug, Clone)]
pub enum HistoryTemplate {
    /// 人物卡：肖像 + 姓名 + 生卒年 + 一句名言。
    PersonCard {
        /// 姓名。
        name: String,
        /// 生卒年。
        years: String,
        /// 名言。
        quote: String,
        /// 肖像（用户未提供则用纯色/渐变占位）。
        portrait: ImageSource,
    },
    /// 文献卡：文献截图 + 标题 + 说明。
    DocumentCard {
        /// 标题。
        title: String,
        /// 说明。
        note: String,
        /// 文献图（占位可行）。
        scan: ImageSource,
    },
    /// 年份 / 数字大字卡。
    YearCard {
        /// 大字（如 "1914"）。
        year: String,
        /// 附注。
        note: String,
    },
    /// 知识地图：节点 + 连线 + 章节编号。
    KnowledgeMap {
        /// 节点名。
        nodes: Vec<String>,
        /// 边。
        edges: Vec<(usize, usize)>,
    },
    /// 时间轴对比：双线事件。
    Timeline {
        /// `(年份, 事件)`。
        events: Vec<(String, String)>,
    },
}

/// 史料卡片轨道（G7）。
#[derive(Debug, Clone)]
pub struct HistoryCardTrack {
    /// 模板。
    pub template: HistoryTemplate,
    /// 卡片盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 卡片底色。
    pub bg: [f32; 4],
    /// 强调色。
    pub accent: [f32; 4],
    /// 文本色。
    pub text_color: [f32; 4],
    /// 出现时刻。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for HistoryCardTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N19：共享元素过渡（match cut，降级版）----

/// 共享元素过渡（N19）：同一元素保持身份，仅改 transform。
///
/// 降级版不做形状变形——`source` 在前后两个版式里是**同一个 ImageSource 克
/// 隆**，只插值 `[x,y,w,h]`。端点严格等于 `from_box` / `to_box`，因此过渡
/// 首尾帧像素连续无跳变。
#[derive(Debug, Clone)]
pub struct MatchCutTrack {
    /// 共享元素图源。
    pub source: ImageSource,
    /// 前版式矩形。
    pub from_box: [f32; 4],
    /// 后版式矩形。
    pub to_box: [f32; 4],
    /// 过渡起点。
    pub at: TimeRef,
    /// 过渡时长。
    pub dur: f32,
}

impl TimeBound for MatchCutTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ===========================================================================
// V3.6 · 五视频能力补齐（N23–N30 + F8/F10/F11；F9 见 CameraFxTrack 扩展字段）
// ===========================================================================

// ---- N23：运动拖尾 / 径向光束条痕 ----

/// 连续场条痕发射器（N23；与 F10 粒子发射器共用 [`trail_segment`] 核心）。
///
/// 拖尾是**画面主体图元**而非后处理滤镜：每帧从同一发射点径向射出 `rays`
/// 条线段，长度由 `trail_sec × speed` 决定。改 `trail_sec` 同一时刻条痕像素
/// 长度必变（§7 验收）。
#[derive(Debug, Clone)]
pub struct TrailTrack {
    /// 发射点（设备像素）。
    pub origin: [f32; 2],
    /// 射线数。
    pub rays: usize,
    /// 扇形张角（度；360 = 全向径向爆发）。
    pub spread_deg: f32,
    /// 拖尾时长（秒）：条痕像素长度 = `trail_sec × speed`。
    pub trail_sec: f32,
    /// 视觉速度（px/s）。
    pub speed: f32,
    /// 确定性种子（逐条长度 / 初相由 hash 派生，无全局 RNG）。
    pub seed: u64,
    /// 条痕颜色。
    pub color: [f32; 4],
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for TrailTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N24：代码 / 终端截图 + 语法高亮 ----

/// 语法高亮配色表（N24）：与 token 类别一一对应，渲染层按此表取色。
///
/// 验收锚点：改 `keyword` 色，关键字 token 像素颜色必须变；配色表不参与
/// 词法分析，故 token 类别保持稳定（治本，不为个案打补丁）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyntaxPalette {
    /// 关键字色（视频一为橙色）。
    pub keyword: [f32; 4],
    /// 内置类型 / 函数色。
    pub builtin: [f32; 4],
    /// 字符串色。
    pub string_lit: [f32; 4],
    /// 数字色。
    pub number: [f32; 4],
    /// 注释色。
    pub comment: [f32; 4],
    /// 普通标识符色。
    pub ident: [f32; 4],
    /// 标点色。
    pub punct: [f32; 4],
    /// 行号栏**底色**（与行号文本色分离；同色会导致行号不可见）。
    pub gutter: [f32; 4],
    /// 行号**文本**色（独立色，保证字形像素与栏底色不同）。
    pub gutter_text: [f32; 4],
    /// 终端底色。
    pub bg: [f32; 4],
}

impl Default for SyntaxPalette {
    fn default() -> Self {
        Self {
            keyword: [1.0, 0.55, 0.20, 1.0],   // 橙：视频一的代码高亮
            builtin: [0.32, 0.78, 0.95, 1.0],
            string_lit: [0.55, 0.85, 0.55, 1.0],
            number: [0.85, 0.70, 1.0, 1.0],
            comment: [0.34, 0.38, 0.44, 1.0],
            ident: [0.84, 0.89, 0.94, 1.0],
            punct: [0.62, 0.66, 0.72, 1.0],
            gutter: [0.055, 0.075, 0.105, 0.94],
            gutter_text: [0.62, 0.70, 0.80, 1.0],
            bg: [0.015, 0.02, 0.03, 0.94],
        }
    }
}

/// 代码 / 终端截图轨道（N24）。
#[derive(Debug, Clone)]
pub struct CodeTrack {
    /// 源码文本（词法着色由 `prism-code` 纯函数完成）。
    pub code: String,
    /// 终端盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 字号（px）。
    pub font_size: f32,
    /// 行高（px；0 = 取 `font_size × 1.45`）。
    pub line_height: f32,
    /// 高亮配色表。
    pub palette: SyntaxPalette,
    /// 行号开关（验收锚点：关掉左侧像素必须变）。
    pub line_numbers: bool,
    /// 可见行数（0 = 全部；终端滚动用）。
    pub visible_lines: usize,
    /// 额外关键字（用户私有 DSL 词表）。
    pub extra_keywords: Vec<String>,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for CodeTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N25：手写字体 + 便利贴 / 拍立得贴纸 ----

/// 贴纸轨道（N25）：纸片 + 胶带 + 投影 + 轻微旋转，文字走字体回退链。
#[derive(Debug, Clone)]
pub struct StickyNoteTrack {
    /// 手写批注文本。
    pub content: String,
    /// 字体（`FontKind::Custom` = 用户手写字体入口）。
    pub font: FontKind,
    /// 贴纸盒 `[x, y, w, h]`（旋转前）。
    pub box_rect: [f32; 4],
    /// 纸片颜色。
    pub paper_color: [f32; 4],
    /// 胶带颜色。
    pub tape_color: [f32; 4],
    /// 投影偏移（px；复用 `ProjectionTrack` 的阴影口径）。
    pub shadow: [f32; 2],
    /// 投影不透明度。
    pub shadow_alpha: f32,
    /// 胶带角度（度）：改它贴纸旋转角必须变（验收锚点）。
    pub tape_angle_deg: f32,
    /// 字号（px）。
    pub font_size: f32,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for StickyNoteTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N26 / N27 / N28：数学组件轨道 ----

/// 尺度可视化轨道（N26）。
#[derive(Debug, Clone)]
pub struct ScaleTrack {
    /// 物理量数值（以 `from` 为单位）。
    pub quantity: f64,
    /// 原单位。
    pub from: prism_mathviz::components::scale_ruler::UnitKind,
    /// 目标单位。
    pub to: prism_mathviz::components::scale_ruler::UnitKind,
    /// 绘制盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 刻度 / 换算链颜色。
    pub color: [f32; 4],
    /// 巨数颜色。
    pub number_color: [f32; 4],
    /// 字号（px）。
    pub font_px: f32,
    /// 巨数逐位生长期（秒）。
    pub reveal_sec: f32,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
}

impl TimeBound for ScaleTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

/// 仪表盘轨道（N27）。
#[derive(Debug, Clone)]
pub struct GaugeTrack {
    /// 盘面规格（指针角度 / 弧段阈值）。
    pub gauge: prism_mathviz::components::gauge::GaugeSpec,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for GaugeTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

/// 3D 棋盘轨道（N28；依赖 F8 的投影 / 深度通道）。
#[derive(Debug, Clone)]
pub struct Board3DTrack {
    /// 棋盘规格（状态表 + 棋子实例绑定）。
    pub board: prism_mathviz::components::board3d::Board3DSpec,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for Board3DTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- N29：异质双视口 ----

/// 双视口轨道（N29）：左代码视口 + 右 3D 预览视口，共享同一 `EvalContext`。
///
/// 共享参数 `shared_param` 同时驱动左侧代码里的数值文本与右侧物体的机位：
/// 改 `Track::Param` 的源值，同一帧两侧同步变化（§7 验收）。
#[derive(Debug, Clone)]
pub struct DualViewportTrack {
    /// 左侧代码视口。
    pub left: CodeTrack,
    /// 右侧 3D 视口。
    pub right: Scene3DTrack,
    /// 共享参数 id（从本帧 `EvalContext` 取标量）。
    pub shared_param: prism_mathviz::ParamId,
    /// 代码文本中的变量名（参数值以 `let name = <v>;` 注入首行）。
    pub param_label: String,
    /// 参数 → 机位推进倍率（world 单位）。
    pub view_scale: f32,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for DualViewportTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F8：3D 场景 / 模型导入 ----

/// 3D 场景源（F8；素材用户提供优先，缺省用程序化占位）。
#[derive(Debug, Clone)]
pub enum SceneSource {
    /// 程序化占位立方体（无外部素材时的诚实占位）。
    Placeholder,
    /// 程序化细分球（D2 占位：多面 / 有棱 / 有前后遮挡，运镜可见）。
    IcoSphere {
        /// 细分级数（0=20 面，1=80 面，2=320 面）。
        subdivisions: u32,
        /// 世界半径。
        radius: f32,
    },
    /// 用户提供的 OBJ 文本（运行时读入；引擎不夹带模型）。
    ObjText(Arc<String>),
    /// 用户提供的 glTF 二进制（GLB）。
    GlbBytes(Arc<Vec<u8>>),
    /// 用户提供的 glTF JSON + 配套 BIN。
    GltfJson(Arc<String>, Arc<Vec<u8>>),
}

impl SceneSource {
    /// 从 OBJ 文件读取（D2：用户提供优先）。
    pub fn from_obj_file(path: &str) -> Result<Self, String> {
        std::fs::read_to_string(path)
            .map(|s| Self::ObjText(Arc::new(s)))
            .map_err(|e| format!("OBJ 读取失败：{path}（{e}）"))
    }

    /// 从 GLB 文件读取。
    pub fn from_glb_file(path: &str) -> Result<Self, String> {
        std::fs::read(path)
            .map(|b| Self::GlbBytes(Arc::new(b)))
            .map_err(|e| format!("GLB 读取失败：{path}（{e}）"))
    }
}

/// 3D 场景轨道（F8）：携带场景源 + 相机 + 视口，走深度通道合成。
#[derive(Debug, Clone)]
pub struct Scene3DTrack {
    /// 场景源。
    pub source: SceneSource,
    /// 相机位姿（eye/target/fov）。
    pub view: prism_mathviz::render3d::View3DState,
    /// 屏幕视口 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 占位 / 无材质网格的基础色。
    pub base_color: [f32; 4],
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
    /// 淡入时长。
    pub in_sec: f32,
}

impl TimeBound for Scene3DTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F10 / N23：粒子场 ----

/// 发射器参数（F10；与 `prism_particles::Emitter` 同语义，拆成纯数据以便 Track Clone）。
#[derive(Debug, Clone, PartialEq)]
pub struct EmitterParams {
    /// 确定性种子（同种子两遍逐位一致）。
    pub seed: u64,
    /// 发射原点（world 单位）。
    pub origin: [f32; 3],
    /// 发射球半径。
    pub radius: f32,
    /// 发射率（粒子/秒）；改它存活粒子数必变。
    pub rate: f32,
    /// 初速度基准。
    pub speed: f32,
    /// 速度抖动比。
    pub speed_jitter: f32,
    /// 生存期（秒）。
    pub lifetime: f32,
    /// 初始尺寸。
    pub size: f32,
    /// 局部重力。
    pub gravity: [f32; 3],
}

impl Default for EmitterParams {
    fn default() -> Self {
        Self {
            seed: 0,
            origin: [0.0; 3],
            radius: 0.0,
            rate: 60.0,
            speed: 1.0,
            speed_jitter: 0.2,
            lifetime: 2.0,
            size: 2.5,
            gravity: [0.0; 3],
        }
    }
}

/// 力场种类（F10；复用 `prism_particles::force::ForceSet` 的确定性件）。
#[derive(Debug, Clone, PartialEq)]
pub enum ParticleForce {
    /// 无力场。
    None,
    /// 常力（重力 / 风）。
    Constant {
        /// 加速度向量（world/s²）。
        accel: [f32; 3],
    },
    /// 点吸引子。
    Attractor {
        /// 吸引中心。
        center: [f32; 3],
        /// 强度。
        strength: f32,
    },
}

/// 粒子场轨道（F10 + N23 拖尾）。
#[derive(Debug, Clone)]
pub struct ParticleFieldTrack {
    /// 发射器参数。
    pub emitter: EmitterParams,
    /// 力场。
    pub force: ParticleForce,
    /// 屏幕视口 `[x, y, w, h]`（world 的 x/y 映射到视口）。
    pub box_rect: [f32; 4],
    /// 拖尾时长（秒）；与 N23 共用 `trail_segment`。
    pub trail_sec: f32,
    /// 粒子 / 条痕颜色。
    pub color: [f32; 4],
    /// 活跃粒子容量。
    pub capacity: usize,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
}

impl TimeBound for ParticleFieldTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

// ---- F11：生成艺术 ----

/// 生成算法（F11；六种生成器，输出统一为路径集合）。
#[derive(Debug, Clone, PartialEq)]
pub enum GenAlgorithm {
    /// 流场。
    FlowField,
    /// 差分生长。
    DifferentialGrowth,
    /// 细胞自动机。
    CellularAutomata,
    /// Voronoi 艺术。
    Voronoi,
    /// 分形（Mandelbrot）。
    Fractal,
    /// 噪声调制。
    NoiseModulation,
}

/// 生成艺术轨道（F11）：换算法 → 同一时刻输出路径集合不同。
#[derive(Debug, Clone)]
pub struct GenArtTrack {
    /// 算法。
    pub algorithm: GenAlgorithm,
    /// 确定性种子。
    pub seed: u64,
    /// 绘制盒 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 路径颜色。
    pub color: [f32; 4],
    /// 逐路径绘制时长（秒；0 = 立即全绘）。
    pub draw_sec: f32,
    /// 出现时刻（讲画共轴）。
    pub at: TimeRef,
}

impl TimeBound for GenArtTrack {
    fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
        resolve_one(&mut self.at, table);
    }
}

/// 过渡矩形插值（纯函数，端点精确）。
#[inline]
pub fn match_cut_box(from: [f32; 4], to: [f32; 4], u: f32) -> [f32; 4] {
    let u = u.clamp(0.0, 1.0);
    [
        from[0] + (to[0] - from[0]) * u,
        from[1] + (to[1] - from[1]) * u,
        from[2] + (to[2] - from[2]) * u,
        from[3] + (to[3] - from[3]) * u,
    ]
}
