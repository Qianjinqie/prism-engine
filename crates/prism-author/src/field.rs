//! E* 场层：有限固定、像素盲、全函数、可任意嵌套的表达地板。
//!
//! 对应 `docs/完备性证明.md` §4.2 的 P*：
//! - S1 `const_c`、S2 `T`、S3 `X`、S4 `Y`、S5 `add`、S6 `mul`、
//!   S7 `scale_λ`、S8 `hinge`、S9 `clamp01`、色彩装配 `rgb`；
//! - 可选 S10 `func_φ`（`Field::Func`）。
//!
//! 语义在连续时空域 `K=[0,T]×Ω` 上定义（分辨率无关，定义 1.4）；
//! `Scalar` 的 `add/mul/scale` 是 **`f32` 有限域上的全函数、不截断**，
//! 只有 `rgb` 装配（S9）做值域投影。这正是定理 3.2 要求的「环闭合」。
//! 非有限输入统一归零是**全函数化**（totalization），不是值域截断：
//! 任意两个有限实数的 `+`/`×` 结果原样保留，可继续参与下一层嵌套。
//!
//! 求值上下文 [`FieldCtx`] 建在 author 层——**不动** `prism-core::EvalCtx`
//! 与 `Payload{Scalar,Vec3,Empty}`（保持 `Copy`，26 个实现零波及）。
//! 时间 `t` 与起始时刻/排序序号来自 `registry` 声明表，与 `resolve_times`
//! 和 `film.rs` 共用同一时间轴（能力 C）。

use std::fmt;
use std::sync::Arc;

use prism_io::Fbuf16F;

use crate::capabilities::blend_pixel;
use crate::spec::{BlendMode, TimeRef};

/// 色彩值 `[r,g,b]`，语义值域 `[0,1]^3`（`rgb` 装配后保证）。
pub type Rgb = [f32; 3];

/// 把非有限 f32 归零：保证每个原语是 `ℝ → ℝ` 的全函数。
#[inline]
pub fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// `clamp01(s) = min(max(s,0),1)`（1-Lipschitz，定理 5.2 的值域投影）。
#[inline]
pub fn clamp01(s: f32) -> f32 {
    finite(s).clamp(0.0, 1.0)
}

/// 标量场项 `Term_s`。S1–S9 + 派生组合子（C2 warp / C5 iterate）。
///
/// 每个节点都是**语法**节点，`eval` 按结构归纳求值——因此可任意深度嵌套，
/// 每一层都是同一个有限原语集 `P*`（A2 有限原语）。
#[derive(Debug, Clone)]
pub enum Scalar {
    /// S1 `const_c`：常数场（含 0、1）。
    Const(f32),
    /// S2 `T`：时间坐标场。
    T,
    /// S3 `X`：空间坐标场。
    X,
    /// S4 `Y`：空间坐标场。
    Y,
    /// S5 `add(a,b)`：环加法，全函数、不截断。
    Add(Box<Scalar>, Box<Scalar>),
    /// S6 `mul(a,b)`：环乘法，全函数、不截断。
    Mul(Box<Scalar>, Box<Scalar>),
    /// S7 `scale_λ(a)`：标量乘，全函数、不截断。
    Scale(f32, Box<Scalar>),
    /// S8 `hinge(a) = max(a,0)`：显式速率基（定理 6.2 的帐篷函数）。
    Hinge(Box<Scalar>),
    /// S9 `clamp01(a)`：值域投影（唯一截断，仅在此显式发生）。
    Clamp01(Box<Scalar>),
    /// C2 `warp_affine`：`child(M·(t,x,y)+b)`，视口/图层变换。
    Warp {
        /// 被变换的子项。
        child: Box<Scalar>,
        /// 3×3 线性部分（行主序）。
        m: [[f32; 3]; 3],
        /// 平移 `(dt,dx,dy)`。
        b: [f32; 3],
    },
    /// C5 `iterate(f;K,x₀)`：`f^K(x₀)`；`f` 的状态变量绑定为 `X`。
    /// 反馈/自相似截断了 `K` 项，误差按 `2^{-K}` 衰减（§3.5 反问 3）。
    Iterate {
        /// 初值项。
        init: Box<Scalar>,
        /// 步进项（其 `X` 读取上一层状态）。
        step: Box<Scalar>,
        /// 迭代次数。
        times: u16,
    },
}

impl Scalar {
    /// S1 构造子。
    #[inline]
    pub fn constant(c: f32) -> Self {
        Self::Const(finite(c))
    }

    /// S5 构造子。
    #[inline]
    pub fn add(a: Self, b: Self) -> Self {
        Self::Add(Box::new(a), Box::new(b))
    }

    /// S6 构造子。
    #[inline]
    pub fn mul(a: Self, b: Self) -> Self {
        Self::Mul(Box::new(a), Box::new(b))
    }

    /// S7 构造子。
    #[inline]
    pub fn scale(k: f32, a: Self) -> Self {
        Self::Scale(finite(k), Box::new(a))
    }

    /// S8 构造子。
    #[inline]
    pub fn hinge(a: Self) -> Self {
        Self::Hinge(Box::new(a))
    }

    /// S9 构造子。
    #[inline]
    pub fn clamp01(a: Self) -> Self {
        Self::Clamp01(Box::new(a))
    }

    /// C2 构造子：仿射重参数化（时间 `τ(t)` 由此升为场后复合）。
    #[inline]
    pub fn warp(child: Self, m: [[f32; 3]; 3], b: [f32; 3]) -> Self {
        Self::Warp { child: Box::new(child), m, b }
    }

    /// C5 构造子：`step` 中的 `X` 即上一轮迭代值。
    #[inline]
    pub fn iterate(init: Self, step: Self, times: u16) -> Self {
        Self::Iterate { init: Box::new(init), step: Box::new(step), times }
    }

    /// 在 `(t,x,y)` 求值。全部节点全函数，不 panic、不越界。
    pub fn eval(&self, t: f32, x: f32, y: f32) -> f32 {
        match self {
            Self::Const(c) => finite(*c),
            Self::T => finite(t),
            Self::X => finite(x),
            Self::Y => finite(y),
            Self::Add(a, b) => finite(a.eval(t, x, y) + b.eval(t, x, y)),
            Self::Mul(a, b) => finite(a.eval(t, x, y) * b.eval(t, x, y)),
            Self::Scale(k, a) => finite(*k * a.eval(t, x, y)),
            Self::Hinge(a) => finite(a.eval(t, x, y).max(0.0)),
            Self::Clamp01(a) => clamp01(a.eval(t, x, y)),
            Self::Warp { child, m, b } => {
                let v = [t, x, y];
                let mut w = [0.0f32; 3];
                for i in 0..3 {
                    w[i] = finite(m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] + b[i]);
                }
                child.eval(w[0], w[1], w[2])
            }
            Self::Iterate { init, step, times } => {
                let mut v = finite(init.eval(t, x, y));
                for _ in 0..*times {
                    v = finite(step.eval(t, v, y));
                }
                v
            }
        }
    }
}

/// 色彩场项 `Term(P*,C*)`。
///
/// `Rgb` 是唯一的基础出口；`Func` 是可选 S10；`Over`/`Warp`/`Modulate`
/// 是派生组合子（分别复用 `BlendMode::Normal`、`C2`、S6 语义）。
#[derive(Clone)]
pub enum Field {
    /// 色彩装配：`rgb(r,g,b)`，逐通道 `clamp01`。
    Rgb(Scalar, Scalar, Scalar),
    /// S10 `func_φ`：按程序逐点求任意可计算函数（定理 5.4）。
    Func(Arc<dyn Fn(&FieldCtx<'_>, f32, f32, f32) -> Rgb + Send + Sync>),
    /// alpha 合成：由 `blend_pixel(..., BlendMode::Normal)` 派生。
    Over {
        /// 底图层。
        bottom: Box<Field>,
        /// 顶图层。
        top: Box<Field>,
        /// alpha 场（自动 `clamp01`）。
        alpha: Scalar,
    },
    /// C2 视口/图层变换（对三通道同时重参数化）。
    Warp {
        /// 被变换的场。
        field: Box<Field>,
        /// 3×3 线性部分（行主序）。
        m: [[f32; 3]; 3],
        /// 平移 `(dt,dx,dy)`。
        b: [f32; 3],
    },
    /// 逐通道乘以标量场（S6 提升到场层）。
    Modulate {
        /// 被调制的场。
        field: Box<Field>,
        /// 调制系数。
        k: Scalar,
    },
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rgb(r, g, b) => f.debug_tuple("Rgb").field(r).field(g).field(b).finish(),
            Self::Func(_) => f.write_str("Func(<phi>)"),
            Self::Over { bottom, top, alpha } => f
                .debug_struct("Over")
                .field("bottom", bottom)
                .field("top", top)
                .field("alpha", alpha)
                .finish(),
            Self::Warp { field, m, b } => f
                .debug_struct("Warp")
                .field("field", field)
                .field("m", m)
                .field("b", b)
                .finish(),
            Self::Modulate { field, k } => f
                .debug_struct("Modulate")
                .field("field", field)
                .field("k", k)
                .finish(),
        }
    }
}

impl Field {
    /// 常量色场。
    #[inline]
    pub fn constant(r: f32, g: f32, b: f32) -> Self {
        Self::Rgb(Scalar::constant(r), Scalar::constant(g), Scalar::constant(b))
    }

    /// `rgb` 装配（S9 逐通道投影）。
    #[inline]
    pub fn rgb(r: Scalar, g: Scalar, b: Scalar) -> Self {
        Self::Rgb(r, g, b)
    }

    /// 便捷 S10 构造：闭包只看到 `(t,x,y)`，上下文由引擎注入。
    pub fn func_phi(phi: impl Fn(f32, f32, f32) -> Rgb + Send + Sync + 'static) -> Self {
        Self::Func(Arc::new(move |_ctx, t, x, y| phi(t, x, y)))
    }

    /// 便捷 `over`：把 `top` 按空间变化的 alpha 叠到 `bottom`。
    #[inline]
    pub fn over(bottom: Self, top: Self, alpha: Scalar) -> Self {
        Self::Over { bottom: Box::new(bottom), top: Box::new(top), alpha }
    }

    /// 便捷 C2。
    #[inline]
    pub fn warp(field: Self, m: [[f32; 3]; 3], b: [f32; 3]) -> Self {
        Self::Warp { field: Box::new(field), m, b }
    }

    /// 便捷调制。
    #[inline]
    pub fn modulate(field: Self, k: Scalar) -> Self {
        Self::Modulate { field: Box::new(field), k }
    }

    /// 在连续坐标 `(t,x,y)` 求值；结果保证落在 `[0,1]^3`。
    pub fn eval(&self, t: f32, x: f32, y: f32, ctx: &FieldCtx<'_>) -> Rgb {
        match self {
            Self::Rgb(r, g, b) => [
                clamp01(r.eval(t, x, y)),
                clamp01(g.eval(t, x, y)),
                clamp01(b.eval(t, x, y)),
            ],
            Self::Func(phi) => {
                let raw = phi(ctx, t, x, y);
                [clamp01(raw[0]), clamp01(raw[1]), clamp01(raw[2])]
            }
            Self::Over { bottom, top, alpha } => {
                let bg = bottom.eval(t, x, y, ctx);
                let fg = top.eval(t, x, y, ctx);
                let a = clamp01(alpha.eval(t, x, y));
                let mixed = blend_pixel(
                    [bg[0], bg[1], bg[2], 1.0],
                    [fg[0], fg[1], fg[2], a],
                    BlendMode::Normal,
                );
                [clamp01(mixed[0]), clamp01(mixed[1]), clamp01(mixed[2])]
            }
            Self::Warp { field, m, b } => {
                let v = [t, x, y];
                let mut w = [0.0f32; 3];
                for i in 0..3 {
                    w[i] = finite(m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] + b[i]);
                }
                field.eval(w[0], w[1], w[2], ctx)
            }
            Self::Modulate { field, k } => {
                let c = field.eval(t, x, y, ctx);
                let s = finite(k.eval(t, x, y));
                [clamp01(c[0] * s), clamp01(c[1] * s), clamp01(c[2] * s)]
            }
        }
    }
}

/// 场求值上下文（能力 C）：连续时间、像素坐标、画布、视口、分辨率、
/// 帧号/种子、时间绑定、参数快照。
///
/// 与 `prism_core::EvalCtx` 分离：后者保持 `Clone` 且不含帧缓冲，
/// 26 个 `MathStructure` 实现零波及。此处的 `t` 是**连续秒**，由帧循环
/// `fi / fps` 注入；`start_at`/`rank` 来自 `registry::track_meta`，
/// 与 `resolve_times` / `film.rs` 共用同一时间轴，不搞第二套。
#[derive(Debug, Clone, Copy)]
pub struct FieldCtx<'a> {
    /// 连续时间（秒）。
    pub time: f32,
    /// 当前帧号（格 Zᵏ）。
    pub frame: u64,
    /// 帧率。
    pub fps: u32,
    /// 全局种子。
    pub seed: u64,
    /// 画布尺寸（连续域 Ω 的宽高）。
    pub canvas: [f32; 2],
    /// 实际采样分辨率（采样只是读值，不进入语义）。
    pub resolution: [u32; 2],
    /// 当前视口 `[x,y,w,h]`（画布坐标，嵌套时为绝对坐标）。
    pub viewport: [f32; 4],
    /// 本轨起始秒（声明表 `at`，已解析的相对时间）。
    pub start_at: f32,
    /// 场景时长。
    pub duration: f32,
    /// 本轨排序序号（声明表 `rank`）。
    pub rank: u8,
    /// 参数快照 `(ParamId, value)`，来自本帧唯一一次 `eval_all`。
    pub params: &'a [(u32, f64)],
}

impl<'a> FieldCtx<'a> {
    /// 取绑定参数值（线性查表，快照小）。
    #[inline]
    pub fn param(&self, id: u32) -> Option<f64> {
        self.params.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
    }

    /// 把画布坐标映射到 `[0,1]^2` 归一化坐标（分辨率无关）。
    #[inline]
    pub fn normalized(&self, x: f32, y: f32) -> [f32; 2] {
        let w = if self.canvas[0] > 0.0 { self.canvas[0] } else { 1.0 };
        let h = if self.canvas[1] > 0.0 { self.canvas[1] } else { 1.0 };
        [finite(x / w), finite(y / h)]
    }

    /// 本轨已播放秒数（与 `fade_factor` 同一 `start_at`）。
    #[inline]
    pub fn local_time(&self) -> f32 {
        finite(self.time - self.start_at)
    }
}

/// 渲染一帧所需的场环境（不可变部分，避免 paint 函数参数爆炸）。
#[derive(Debug, Clone, Copy)]
pub struct FieldEnv<'a> {
    /// 画布宽。
    pub width: u32,
    /// 画布高。
    pub height: u32,
    /// 帧率。
    pub fps: u32,
    /// 场景时长。
    pub duration: f32,
    /// 帧号。
    pub frame: u64,
    /// 种子。
    pub seed: u64,
    /// 当前视口（画布坐标）。
    pub viewport: [f32; 4],
    /// 参数快照。
    pub params: &'a [(u32, f64)],
}

/// E* 通用出口：把场按声明表的时间绑定与混合语义画进 `Fbuf16F`。
///
/// 沿用既有的 `fade_factor`、`blend_pixel`、`BlendMode` 与 `Fbuf16F`，
/// 不另起炉灶；像素坐标只是对连续场的采样（定义 1.3），不进入语义。
pub fn paint_field(
    fbuf: &mut Fbuf16F,
    track: &FieldTrack,
    t: f32,
    rank: u8,
    env: &FieldEnv<'_>,
) {
    let fade = crate::render::fade_factor(
        t, track.at, track.in_sec, track.out_sec, track.out_at, env.duration,
    );
    if fade <= 0.0 {
        return;
    }
    let rect = track.box_rect.unwrap_or([0.0, 0.0, env.width as f32, env.height as f32]);
    let x0 = rect[0].max(0.0).floor() as u32;
    let y0 = rect[1].max(0.0).floor() as u32;
    let x1 = (rect[0] + rect[2]).min(fbuf.width as f32).ceil() as u32;
    let y1 = (rect[1] + rect[3]).min(fbuf.height as f32).ceil() as u32;
    let alpha = clamp01(track.opacity) * fade;
    if alpha <= 0.0 {
        return;
    }
    // 视口原点：子合成时 sub-fbuf 的局部像素要还原到画布连续坐标。
    let ox = env.viewport[0];
    let oy = env.viewport[1];
    let ctx = FieldCtx {
        time: t,
        frame: env.frame,
        fps: env.fps,
        seed: env.seed,
        canvas: [env.width as f32, env.height as f32],
        resolution: [fbuf.width, fbuf.height],
        viewport: env.viewport,
        start_at: track.at,
        duration: env.duration,
        rank,
        params: env.params,
    };
    for py in y0..y1 {
        for px in x0..x1 {
            let rgb = track.field.eval(t, ox + px as f32, oy + py as f32, &ctx);
            let src = [rgb[0], rgb[1], rgb[2], alpha];
            let dst = fbuf.get(px, py);
            fbuf.set(px, py, blend_pixel(dst, src, track.blend));
        }
    }
}

/// 场轨规格：E* 的通用出口（`Track::Field`）。
///
/// 新能力 = 构造一个 `Field` 表达式 + 把它包进 `FieldTrack`，
/// **不改 `Track` 枚举、不改渲染主 match**（验收线）。
#[derive(Debug, Clone)]
pub struct FieldTrack {
    /// E* 场表达式（可任意嵌套）。
    pub field: Field,
    /// 起始秒（与旧轨同为绝对秒）。
    pub at: f32,
    /// 淡入秒。
    pub in_sec: f32,
    /// 淡出秒。
    pub out_sec: f32,
    /// 淡出绝对锚点。
    pub out_at: Option<f32>,
    /// 绘制矩形；`None` = 全画布。
    pub box_rect: Option<[f32; 4]>,
    /// 不透明度。
    pub opacity: f32,
    /// 混合模式（沿用 G4）。
    pub blend: BlendMode,
}

impl FieldTrack {
    /// 默认规格：全画布、`Normal`、不透明、无淡变。
    pub fn new(field: Field) -> Self {
        Self {
            field,
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
            box_rect: None,
            opacity: 1.0,
            blend: BlendMode::Normal,
        }
    }

    /// 按字幕时刻绑定起始秒（讲画共轴，时间只有一条）。
    pub fn with_at(mut self, at: TimeRef, table: &[Vec<(f32, f32)>]) -> Self {
        self.at = at.resolve(table);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 原语各自存在且全函数：非有限输入归零、不 panic。
    #[test]
    fn primitives_are_total_and_finite() {
        let ctx = FieldCtx {
            time: 2.0, frame: 0, fps: 24, seed: 1, canvas: [100.0, 80.0],
            resolution: [100, 80], viewport: [0.0, 0.0, 100.0, 80.0],
            start_at: 0.0, duration: 4.0, rank: 0, params: &[],
        };
        let c = Scalar::constant(f32::INFINITY);
        assert_eq!(c.eval(0.0, 0.0, 0.0), 0.0);
        assert_eq!(Scalar::T.eval(2.0, 3.0, 4.0), 2.0);
        assert_eq!(Scalar::X.eval(2.0, 3.0, 4.0), 3.0);
        assert_eq!(Scalar::Y.eval(2.0, 3.0, 4.0), 4.0);
        let a = Scalar::constant(2.5);
        let b = Scalar::constant(-1.0);
        assert_eq!(Scalar::add(a.clone(), b.clone()).eval(0.0, 0.0, 0.0), 1.5);
        assert_eq!(Scalar::mul(a.clone(), b.clone()).eval(0.0, 0.0, 0.0), -2.5);
        assert_eq!(Scalar::scale(2.0, a.clone()).eval(0.0, 0.0, 0.0), 5.0);
        assert_eq!(Scalar::hinge(b.clone()).eval(0.0, 0.0, 0.0), 0.0);
        assert_eq!(Scalar::clamp01(Scalar::constant(1.7)).eval(0.0, 0.0, 0.0), 1.0);
        let field = Field::rgb(Scalar::T, Scalar::X, Scalar::constant(0.5));
        let rgb = field.eval(0.75, 20.0, 0.0, &ctx);
        // X/T 是画布连续坐标场，rgb 装配只做 clamp01（归一化由 ctx.normalized
        // 或积木的 nx/ny 显式完成，不藏在原语里）。
        for (actual, expected) in rgb.iter().zip([0.75_f32, 1.0, 0.5].iter()) {
            assert!((actual - expected).abs() < 1e-6, "rgb 装配应逐通道投影: {rgb:?}");
        }
    }

    /// 环闭合：add/mul 不截断，可深度嵌套；rgb 装配才投影。
    #[test]
    fn ring_is_closed_and_deeply_nestable() {
        let mut e = Scalar::constant(1.1);
        for _ in 0..24 {
            e = Scalar::add(Scalar::mul(Scalar::X, e), Scalar::constant(0.25));
        }
        let v = e.eval(0.0, 0.01, 0.0);
        assert!(v.is_finite(), "24 层嵌套后仍是有限全函数");
        assert!((v - 0.25 / 0.99).abs() < 1e-3, "嵌套应收敛到 1/(1-x) 型几何级数: {v}");
    }

    /// 分离点：T/X/Y 三个生成元足以区分任意不同点（SW 前提 3）。
    #[test]
    fn coordinates_separate_points() {
        let p = (1.0, 2.0, 3.0);
        let q = (1.0, 2.0, 3.5);
        assert_ne!(Scalar::Y.eval(p.0, p.1, p.2), Scalar::Y.eval(q.0, q.1, q.2));
    }
}
