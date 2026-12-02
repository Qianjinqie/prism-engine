//! 最小复数 `Complex64`（V3.2 · P0-d）：f64 + 确定性初等函数，纯函数。
//!
//! # 确定性铁律（G2）
//! - `ln` / `sqrt` / `exp` 复用 `prism-math::det_pow` / `det_scalar` 的
//!   **f64 面**（固定系数多项式，禁系统超越函数库）；
//! - `sin` / `cos`：`prism-math::det_trig` 仅暴露 f32 面（精度 ~1e-7），
//!   为满足 ζ 对照 5e-6，本文件用**范围归约 + Taylor 级数**自实现 f64 面
//!   （纯 ±×÷，无系统超越函数库、无平台 intrinsic）；
//! - `arg` 复用 `prism-math::colorspace_registry::det_atan2`（f64，象限归约）。
//!
//! 所有方法 `#[derive(Clone, Copy, PartialEq)]`，无外部状态、无隐藏缓存。

/// 2π 与 1/(2π)（f64 常量；范围归约用，禁系统超越函数库）。
const TWO_PI: f64 = 6.283185307179586476925286766559;
const INV_TWO_PI: f64 = 0.15915494309189533576888376337251;

/// `sin(x)` 的 f64 确定性实现（范围归约到 [-π, π] + Taylor 13 项）。
///
/// 归约：`r = x - round(x/2π)·2π`（整数倍平移，误差 ≤ 2⁻⁵² 量级）；
/// Taylor：`sin(r) = Σ (-1)^n r^{2n+1}/(2n+1)!`，`|r| ≤ π` 时 13 项截断
/// < 1e-16。纯 ±×÷，禁系统超越函数库。
pub fn det_sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let k: f64 = (x * INV_TWO_PI).round();
    let r: f64 = x - k * TWO_PI;
    let r2: f64 = r * r;
    let mut term: f64 = r;
    let mut sum: f64 = r;
    for n in 1..=13 {
        term *= -r2 / ((2 * n * (2 * n + 1)) as f64);
        sum += term;
        if term.abs() < 1e-18 {
            break;
        }
    }
    sum
}

/// `cos(x)` 的 f64 确定性实现（同 [`det_sin_f64`] 策略，Taylor 13 项）。
pub fn det_cos_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let k: f64 = (x * INV_TWO_PI).round();
    let r: f64 = x - k * TWO_PI;
    let r2: f64 = r * r;
    let mut term: f64 = 1.0;
    let mut sum: f64 = 1.0;
    for n in 1..=13 {
        term *= -r2 / (((2 * n - 1) * (2 * n)) as f64);
        sum += term;
        if term.abs() < 1e-18 {
            break;
        }
    }
    sum
}

/// `exp(z)` 的复数面：`e^re · (cos(im) + i·sin(im))`，全 det_*。
pub fn det_cexp(z: Complex64) -> Complex64 {
    let mag: f64 = prism_math::det_pow::det_exp(z.re);
    Complex64::new(mag * det_cos_f64(z.im), mag * det_sin_f64(z.im))
}

/// 最小复数（re + im·i）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex64 {
    /// 实部。
    pub re: f64,
    /// 虚部。
    pub im: f64,
}

impl Complex64 {
    /// 零。
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };
    /// 单位 1。
    pub const ONE: Self = Self { re: 1.0, im: 0.0 };
    /// 虚数单位 i。
    pub const I: Self = Self { re: 0.0, im: 1.0 };

    /// 构造复数。
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// 由实数构造。
    pub const fn from_real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }

    /// 加法。
    pub fn add(self, rhs: Self) -> Self {
        Self { re: self.re + rhs.re, im: self.im + rhs.im }
    }

    /// 减法。
    pub fn sub(self, rhs: Self) -> Self {
        Self { re: self.re - rhs.re, im: self.im - rhs.im }
    }

    /// 乘法。
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    /// 除法（`|rhs|²` 用 det_sqrt 的平方口径；零分母返回 NaN 分量，不 panic）。
    pub fn div(self, rhs: Self) -> Self {
        let d2: f64 = rhs.re * rhs.re + rhs.im * rhs.im;
        if d2 == 0.0 {
            return Self { re: f64::NAN, im: f64::NAN };
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / d2,
            im: (self.im * rhs.re - self.re * rhs.im) / d2,
        }
    }

    /// 标量乘。
    pub fn scale(self, k: f64) -> Self {
        Self { re: self.re * k, im: self.im * k }
    }

    /// 模长 `|z| = det_sqrt(re² + im²)`。
    pub fn abs(self) -> f64 {
        prism_math::det_scalar::det_sqrt(self.re * self.re + self.im * self.im)
    }

    /// 模长平方。
    pub fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// 辐角 `arg(z) = det_atan2(im, re)`（象限归约，(−π, π]）。
    pub fn arg(self) -> f64 {
        prism_math::colorspace_registry::det_atan2(self.im, self.re)
    }

    /// 共轭。
    pub fn conj(self) -> Self {
        Self { re: self.re, im: -self.im }
    }

    /// 复对数 `ln|z| + i·arg(z)`（det_ln + det_atan2）。
    pub fn ln(self) -> Self {
        let modul: f64 = prism_math::det_pow::det_ln(self.abs());
        Self { re: modul, im: self.arg() }
    }

    /// `z^p = exp(p·ln z)`（p 为实数；全 det_*）。
    pub fn pow_real(self, p: f64) -> Self {
        det_cexp(self.ln().scale(p))
    }

    /// `n^{-s} = exp(-s·ln n)`（n 为正实数；P0-d ζ 求值核心）。
    pub fn neg_pow_real(n: f64, s: Self) -> Self {
        let ln_n: f64 = prism_math::det_pow::det_ln(n);
        det_cexp(Self { re: -s.re * ln_n, im: -s.im * ln_n })
    }

    /// `2^{1-s}`（η 延拓分母；全 det_*）。
    pub fn two_pow_one_minus(s: Self) -> Self {
        let ln2: f64 = prism_math::det_pow::det_ln(2.0);
        let e: Self = Self::ONE.sub(s);
        det_cexp(Self { re: e.re * ln2, im: e.im * ln2 })
    }
}

impl std::fmt::Display for Complex64 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}{:+}i)", self.re, self.im)
    }
}

/// sin/cos 的确定性精度自测（与浮点常量点对照，容差 1e-12）。
#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn det_trig_matches_known_points() {
        // sin/cos 在 0 / π/6 / π/2 / π / 2π+π/6 的闭式值。
        let pts: [(f64, f64, f64); 5] = [
            (0.0, 0.0, 1.0),
            (PI / 6.0, 0.5, 3.0_f64.sqrt() / 2.0),
            (PI / 2.0, 1.0, 0.0),
            (PI, 0.0, -1.0),
            (TWO_PI + PI / 6.0, 0.5, 3.0_f64.sqrt() / 2.0),
        ];
        for (x, want_s, want_c) in pts {
            assert!((det_sin_f64(x) - want_s).abs() < 1e-12, "sin({x})");
            assert!((det_cos_f64(x) - want_c).abs() < 1e-12, "cos({x})");
        }
    }

    #[test]
    fn complex_arithmetic_closed_form() {
        let a = Complex64::new(3.0, 4.0);
        assert!((a.abs() - 5.0).abs() < 1e-12);
        let q = a.div(Complex64::new(1.0, 1.0));
        assert!((q.re - 3.5).abs() < 1e-12 && (q.im - 0.5).abs() < 1e-12);
        let prod = Complex64::new(0.0, 1.0).mul(Complex64::new(0.0, 1.0));
        assert_eq!(prod, Complex64::from_real(-1.0));
    }

    #[test]
    fn neg_pow_real_is_deterministic() {
        let s = Complex64::new(2.0, 0.0);
        let a = Complex64::neg_pow_real(3.0, s);
        let b = Complex64::neg_pow_real(3.0, s);
        assert_eq!(a, b);
        assert!((a.re - 1.0 / 9.0).abs() < 1e-12, "3^-2 = 1/9");
    }
}
