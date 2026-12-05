//! `prism-mathviz` — 数学表达层（V3.2）：数学组件 + 纯函数求值 + 参数联动。
//!
//! # 边界（架构 §1.3）
//! - 本 crate 依赖 `prism-text`（AST / 排版）、`prism-vector` / `prism-raster`
//!   / `prism-io` / `prism-math` / `prism-core`，**绝不**反向依赖 `prism-author`；
//! - `prism-author` 是唯一持有帧循环的层，联动只在其 `render.rs` 一处接线；
//! - LaTeX 子集解析入口在 `prism-text::math_parse`（复用 `MathExpr`）。
//!
//! # 确定性（G2）
//! 求值全程纯函数：初等函数只用 `prism-math::det_*`（禁系统超越函数库），容器只用
//! `Vec` / `BTreeMap`，浮点固定顺序折叠，`EvalContext` 构造后不可变。

pub mod color;
pub mod complex;
pub mod components;
pub mod domain_coloring;
pub mod eval;
pub mod param;
pub mod render3d;
pub mod zeta;

pub use components::{Axes, ComplexPlane, MathComponent, Surface3D, Table, Viewport};
pub use complex::Complex64;
pub use eval::{eval_all, EvalContext, ParamExpr, ParamExprDyn, ParamSource, ParamValue};
pub use param::{ParamConsumer, ParamId, ParamSpec, ParamTrack};
pub use zeta::{zeta, zeta_euler, zeta_eta, ZETA_ETA_TERMS, ZETA_EULER_TERMS, ZETA_TOL_ABS};

/// 版本号（V3.2；G7 口径统一）。
pub const V32_VERSION: &str = "V3.2";
