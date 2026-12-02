//! 参数求值上下文与纯函数表达式（V3.2 · P0-d 内核）。
//!
//! # 同源机制（架构 §3.3）
//! - [`EvalContext`] 每帧不可变快照：render 帧循环构造**一次**，四消费者只读 `&`；
//! - [`eval_all`] 是**唯一**写 `ctx.values` 的入口（类型层面杜绝消费者各自求值）；
//! - [`ParamExpr`] / [`ParamExprDyn`] 是纯函数 `Fn(&EvalContext) -> ParamValue`，
//!   禁随机、禁外部状态、禁时间副作用（G2）；
//! - 容器只用 `Vec` / `BTreeMap`（迭代顺序确定），禁 HashMap。
//!
//! # 求值顺序
//! `ParamSpec.deps` 给拓扑序；`eval_all` 按 `exprs` 切片顺序求值（调用方按依赖
//! 排序），每个表达式可读已填充的 `ctx.values`（只读先前结果）。

use std::collections::BTreeMap;
use std::sync::Arc;

use prism_anim::track::Track as AnimTrack;

use crate::complex::Complex64;
use crate::param::ParamId;

/// 求值值域：标量 / 复数 / 公式串 / 几何采样。
#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    /// 标量（如 |ζ(s)|）。
    Scalar(f64),
    /// 复数（如 s、ζ(s)）。
    Complex(Complex64),
    /// LaTeX 子集公式串（消费者现解析现排版）。
    Formula(String),
    /// 预求值折线（函数曲线 / 曲面线框行）。
    Curve(Vec<(f64, f64)>),
}

impl ParamValue {
    /// 取标量（非 Scalar → None）。
    pub fn as_scalar(&self) -> Option<f64> {
        if let ParamValue::Scalar(v) = self { Some(*v) } else { None }
    }

    /// 取复数（非 Complex → None）。
    pub fn as_complex(&self) -> Option<Complex64> {
        if let ParamValue::Complex(z) = self { Some(*z) } else { None }
    }
}

/// 每帧不可变求值快照（render 每帧构造一次，四消费者共享 `&EvalContext`）。
#[derive(Debug, Clone)]
pub struct EvalContext {
    /// 场景绝对时间（秒）。
    pub time: f64,
    /// 帧序号（确定性可追）。
    pub frame: u64,
    /// 已求值参数（BTreeMap 迭代顺序确定）。
    pub values: BTreeMap<ParamId, ParamValue>,
}

impl EvalContext {
    /// 构造空上下文（仅 eval_all 内部使用；外部只读）。
    pub(crate) fn new(time: f64, frame: u64) -> Self {
        Self { time, frame, values: BTreeMap::new() }
    }

    /// 查参数值（只读）。
    pub fn get(&self, id: ParamId) -> Option<&ParamValue> {
        self.values.get(&id)
    }

    /// 取标量参数（快捷）。
    pub fn scalar(&self, id: ParamId) -> Option<f64> {
        self.get(id).and_then(ParamValue::as_scalar)
    }

    /// 取复数参数（快捷）。
    pub fn complex(&self, id: ParamId) -> Option<Complex64> {
        self.get(id).and_then(ParamValue::as_complex)
    }
}

/// 纯函数求值表达式（G2：`F` 内无随机、无外部状态、无时间副作用）。
pub struct ParamExpr<F: Fn(&EvalContext) -> ParamValue> {
    id: ParamId,
    f: F,
}

impl<F: Fn(&EvalContext) -> ParamValue> ParamExpr<F> {
    /// 构造表达式。
    pub fn new(id: ParamId, f: F) -> Self {
        Self { id, f }
    }

    /// 参数 id。
    pub fn id(&self) -> ParamId {
        self.id
    }

    /// 求值（只读 `ctx`）。
    pub fn eval(&self, ctx: &EvalContext) -> ParamValue {
        (self.f)(ctx)
    }
}

/// 类型擦除的求值表达式（放进 Vec 用；函数体仍是纯函数）。
pub struct ParamExprDyn {
    id: ParamId,
    f: Arc<dyn Fn(&EvalContext) -> ParamValue + Send + Sync>,
}

impl ParamExprDyn {
    /// 由闭包构造（Arc 装载，Clone 安全）。
    pub fn new<F>(id: ParamId, f: F) -> Self
    where
        F: Fn(&EvalContext) -> ParamValue + Send + Sync + 'static,
    {
        Self { id, f: Arc::new(f) }
    }

    /// 参数 id。
    pub fn id(&self) -> ParamId {
        self.id
    }

    /// 求值（纯函数）。
    pub fn eval(&self, ctx: &EvalContext) -> ParamValue {
        (self.f)(ctx)
    }
}

impl Clone for ParamExprDyn {
    fn clone(&self) -> Self {
        Self { id: self.id, f: Arc::clone(&self.f) }
    }
}

impl std::fmt::Debug for ParamExprDyn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParamExprDyn").field("id", &self.id).field("f", &"<dyn fn>").finish()
    }
}

/// 参数源：显式常量或时间轴关键帧（纯函数采样）。
#[derive(Debug, Clone)]
pub enum ParamSource {
    /// 常量源（冻结参数；四消费者读到逐帧相同值 → 画面逐帧一致）。
    Const(ParamValue),
    /// 时间轴关键帧（复用 `prism-anim::track::Track` 的确定性采样）。
    Timeline(AnimTrack),
}

impl ParamSource {
    /// 在时刻 `t` 采样为 `ParamValue::Scalar`（Timeline 走关键帧；Const 恒返回）。
    pub fn sample_scalar(&self, t: f64) -> ParamValue {
        match self {
            ParamSource::Const(v) => v.clone(),
            ParamSource::Timeline(track) => {
                ParamValue::Scalar(track.sample(t as f32) as f64)
            }
        }
    }
}

/// 一次求值的总入口：每帧调用一次，按 `exprs` 顺序填充 `ctx.values`。
///
/// 唯一允许写 `ctx.values` 的地方；表达式只读先前填充的值（拓扑序由调用方
/// 在 `exprs` 排列中保证）。`source_values` 是本帧参数源的预采样结果
/// （`Vec<(ParamId, ParamValue)>`，由 caller 按 `ParamSpec` 顺序构造）。
pub fn eval_all(
    source_values: &[(ParamId, ParamValue)],
    exprs: &[ParamExprDyn],
    time: f64,
    frame: u64,
) -> EvalContext {
    let mut ctx: EvalContext = EvalContext::new(time, frame);
    // 先填参数源（BTreeMap 插入顺序无关，迭代恒按 key 升序）。
    for (id, value) in source_values {
        ctx.values.insert(*id, value.clone());
    }
    // 再按切片顺序求值表达式（固定顺序，纯函数；只读先前结果）。
    for expr in exprs {
        let value: ParamValue = expr.eval(&ctx);
        ctx.values.insert(expr.id(), value);
    }
    ctx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_context_frozen_is_frame_identical() {
        // 冻结参数（Const）→ 同 (source, t, frame) 产出相同 context。
        let sources = vec![(1u32, ParamValue::Scalar(2.0))];
        let exprs: Vec<ParamExprDyn> = vec![ParamExprDyn::new(2, |ctx| {
            let s = ctx.scalar(1).unwrap_or(0.0);
            ParamValue::Scalar(s * s)
        })];
        let a = eval_all(&sources, &exprs, 1.0, 30);
        let b = eval_all(&sources, &exprs, 1.0, 30);
        assert_eq!(a.values, b.values);
        assert_eq!(a.scalar(2), Some(4.0));
    }

    #[test]
    fn eval_all_only_writer_is_deterministic() {
        let exprs: Vec<ParamExprDyn> = vec![
            ParamExprDyn::new(1, |_| ParamValue::Scalar(3.0)),
            ParamExprDyn::new(2, |ctx| ParamValue::Scalar(ctx.scalar(1).unwrap() + 1.0)),
        ];
        let ctx = eval_all(&[], &exprs, 0.0, 0);
        assert_eq!(ctx.scalar(1), Some(3.0));
        assert_eq!(ctx.scalar(2), Some(4.0));
        // BTreeMap 迭代顺序确定（key 升序）。
        let keys: Vec<ParamId> = ctx.values.keys().copied().collect();
        assert_eq!(keys, vec![1, 2]);
    }
}
