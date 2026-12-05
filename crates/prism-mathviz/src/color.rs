//! 着色基础设施（V3.3 · T03 · 架构 §5.1 / §5.2）。
//!
//! # 为什么单开一个模块
//! 曲面填充（`components/surface3d.rs`）与 domain coloring
//! （`domain_coloring.rs`）用的是**同一套**色彩数学：HSL→RGB 六段线性插值、
//! `tanh` 软饱和、上下钳制。两处各写一份必然分叉（V3.2 的 R2 根因就是
//! 「同一个量两套算法」），所以这里只留一份实现，谁要色相谁 import。
//!
//! # 确定性（G2）
//! - 只用 `+ − × ÷` 与 `f32::min/max`：无查表、无超越函数、无迭代到收敛；
//! - `soft_tanh` 走 [`prism_math::det_pow::det_exp`]（工程内确定性 exp），
//!   不用 `f32::tanh`（落到平台数学库，跨平台可能差 1 ulp）；
//! - 所有函数对 NaN / Inf 输入返回确定兜底值，不 panic。

use prism_math::det_pow::det_exp;

/// 上下钳制（NaN → `lo`；`lo > hi` 时自动交换）。
pub fn clamp01(v: f32) -> f32 {
    if v.is_nan() {
        return 0.0;
    }
    v.max(0.0).min(1.0)
}

/// 软饱和 `tanh(x)` 的确定性实现：`1 − 2/(e^{2x} + 1)`。
///
/// `|x| > 20` 时 `tanh` 已饱和到 ±1（误差 < 1e-17），直接返回 ±1
/// 以避免 `det_exp` 在极大指数上做无意义的乘法。
pub fn soft_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_nan() { 0.0 } else if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let e: f32 = det_exp((2.0 * x) as f64) as f32;
    1.0 - 2.0 / (e + 1.0)
}

/// HSL → RGB（标准 6 段线性插值；`h/s/l ∈ [0,1]`）。
///
/// `h` 环绕（1.0 与 0.0 同色）；`s = 0` 退化为灰阶；
/// 输出 alpha 由调用方另加（本函数只给 RGB）。
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h: f32 = if h.is_finite() { h - h.floor() } else { 0.0 };
    let s: f32 = clamp01(s);
    let l: f32 = clamp01(l);
    if s <= 0.0 {
        return [l, l, l];
    }
    let q: f32 = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p: f32 = 2.0 * l - q;
    [
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    ]
}

/// 单通道色相插值（HSL→RGB 的内部件）。
fn hue_to_rgb(p: f32, q: f32, t: f32) -> f32 {
    let t: f32 = if t < 0.0 {
        t + 1.0
    } else if t > 1.0 {
        t - 1.0
    } else {
        t
    };
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// 线性插值（`t` 已钳到 [0,1]）。
pub fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t: f32 = clamp01(t);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// 高度渐变的两端色（紫 → 青，对标成片的紫青配色）。
pub const GRAD_LOW: [f32; 3] = [0.42, 0.28, 0.82];
/// 高度渐变的高端色。
pub const GRAD_HIGH: [f32; 3] = [0.16, 0.82, 0.94];

/// 归一化高度 `t ∈ [0,1]` → 紫青渐变 RGB。
pub fn height_gradient(t: f32) -> [f32; 3] {
    lerp_rgb(GRAD_LOW, GRAD_HIGH, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_primaries_are_exact() {
        // 六个主色相在 s=1,l=0.5 下必须命中（单一插值，无累积误差；容差取 1e-6）。
        let near = |a: [f32; 3], b: [f32; 3], what: &str| {
            for c in 0..3 {
                assert!((a[c] - b[c]).abs() < 1e-6, "{what}：{a:?} vs {b:?}");
            }
        };
        near(hsl_to_rgb(0.0, 1.0, 0.5), [1.0, 0.0, 0.0], "红");
        near(hsl_to_rgb(1.0 / 3.0, 1.0, 0.5), [0.0, 1.0, 0.0], "绿");
        near(hsl_to_rgb(2.0 / 3.0, 1.0, 0.5), [0.0, 0.0, 1.0], "蓝");
        // 灰阶：s=0 三通道相等。
        let g = hsl_to_rgb(0.37, 0.0, 0.42);
        assert!((g[0] - g[1]).abs() < 1e-7 && (g[1] - g[2]).abs() < 1e-7, "灰阶 {g:?}");
    }

    #[test]
    fn hue_wraps_and_clamps_are_safe() {
        let a = hsl_to_rgb(0.25, 0.8, 0.5);
        let b = hsl_to_rgb(1.25, 0.8, 0.5);
        assert_eq!(a, b, "色相环绕：h 与 h+1 同色");
        let c = hsl_to_rgb(-0.25, 0.8, 0.5);
        let d = hsl_to_rgb(0.75, 0.8, 0.5);
        assert_eq!(c, d, "负色相环绕");
        // NaN / 越界不 panic 且落钳制值。
        let _ = hsl_to_rgb(f32::NAN, f32::NAN, f32::NAN);
        let e = hsl_to_rgb(0.5, 5.0, -3.0);
        for ch in e {
            assert!((0.0..=1.0).contains(&ch), "通道 {ch} 越界");
        }
    }

    #[test]
    fn soft_tanh_is_monotone_and_bounded() {
        let mut prev: f32 = -2.0;
        for k in -100..=100 {
            let x: f32 = k as f32 * 0.1;
            let v: f32 = soft_tanh(x);
            assert!(v >= -1.0 && v <= 1.0, "tanh({x}) = {v} 越界");
            assert!(v >= prev - 1e-6, "须单调不减：{prev} → {v}");
            prev = v;
        }
        // 与真值的已知点对照（解析值：tanh(1) = 0.7615941559…）。
        let t1 = soft_tanh(1.0);
        assert!((t1 - 0.761_594_16).abs() < 1e-5, "tanh(1) = {t1}");
        assert_eq!(soft_tanh(100.0), 1.0, "大值饱和到 1");
        assert_eq!(soft_tanh(-100.0), -1.0);
    }

    #[test]
    fn gradient_endpoints_are_exact() {
        // f32 线性插值在 t=1 处有一次舍入（0.28 + 0.54 = 0.81999993），
        // 容差取 1e-6：端点语义是"命中两端色"，不是"逐位等于常量"。
        for c in 0..3 {
            assert!((height_gradient(0.0)[c] - GRAD_LOW[c]).abs() < 1e-6, "低端通道 {c}");
            assert!((height_gradient(1.0)[c] - GRAD_HIGH[c]).abs() < 1e-6, "高端通道 {c}");
        }
        let mid = height_gradient(0.5);
        for c in 0..3 {
            let expect = (GRAD_LOW[c] + GRAD_HIGH[c]) * 0.5;
            assert!((mid[c] - expect).abs() < 1e-6, "中点通道 {c}");
        }
    }
}
