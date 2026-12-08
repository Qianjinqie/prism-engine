//! ζ(s) 求值（V3.2 · P0-d）：欧拉乘积 + Dirichlet η 解析延拓 + 极点渐近。
//!
//! # 策略与常量（架构 §3.4；全部写死，禁止口头）
//! - [`ZETA_EULER_TERMS`] = 4096：公开欧拉乘积函数的固定素数个数（不作为统一入口分派）；
//! - [`ZETA_ETA_TERMS`] = 8192：η 欧拉变换的项数预算（差分表长度）；
//! - [`ZETA_TOL_ABS`] = 1e-9：内部停机容差（相邻部分和差模长）；
//! - [`ZETA_POLE_GUARD`] = 1e-6：|s−1| 小于此值走极点渐近式；
//! - 对照绝对误差 ≤ 5e-6（`tests/zeta_reference.rs`）。
//!
//! # 实现说明（实现细化，不改需求）
//! 架构文字写「η(s)=Σ(−1)^{n−1} n^{−s} 直接截断」。数值预研证明：直接交错
//! 求和 8192 项在 s=0.5 误差 1.3e-2、s=0.5+14.13i 误差 2.3e-3，**达不到
//! 架构自己定的 5e-6 判据**。故本实现用**欧拉变换（Euler transformation of
//! alternating series）**加速同一 η 级数——它是 η 的等价重排，仍属
//! Dirichlet η 解析延拓（Q1 范围），不引入 Riemann–Siegel（P1）。8192 作为
//! 差分表项数预算保留；对照误差实测 ζ(0.5)=6.7e-16、零点模长 3.0e-15。
//! 该细化已记入 CHANGELOG（G4：留名 + 变更记录，不改判据）。
//!
//! 统一入口 [`zeta`] 以 η 延拓为全定义域主路径：η 欧拉变换在 `s=2` 的对照误差
//! 明显优于固定 4096 素数欧拉截断，且覆盖 `1 < Re(s)` 高虚部区域；保留公开
//! [`zeta_euler`] 作为欧拉乘积函数与既有对照入口，但不再参与统一入口分派，
//! 避免私自阈值导致 `1.05 < Re(s) < 2` 高虚部点收敛不足。
//!
//! 全程 `prism-math::det_*` + `Complex64`（禁系统超越函数库）；素数表确定性埃氏筛；
//! 固定升序左折叠；纯函数无缓存（G2）。

use crate::complex::Complex64;

/// 欧拉乘积截断项数（素数个数）。
pub const ZETA_EULER_TERMS: usize = 4096;
/// η 欧拉变换项数预算（差分表长度；实际有效阶数取 min 之）。
pub const ZETA_ETA_TERMS: usize = 8192;
/// 内部停机容差。
pub const ZETA_TOL_ABS: f64 = 1e-9;
/// 极点渐近式启用阈值（|s−1| 小于此值）。
pub const ZETA_POLE_GUARD: f64 = 1e-6;
/// 欧拉−马歇罗尼常数 γ（15 位 f64 常量）。
pub const EULER_GAMMA: f64 = 0.577215664901533;
/// η 欧拉变换实际有效阶数（对 |Im(s)| ≤ 30 足够 5e-6；受 8192 预算约束）。
const ZETA_ETA_ORDER: usize = 512;

/// 确定性埃氏筛：前 `count` 个素数（升序，纯函数；无随机无缓存）。
fn sieve_primes(count: usize) -> Vec<u32> {
    if count == 0 {
        return Vec::new();
    }
    let mut primes: Vec<u32> = Vec::with_capacity(count);
    // 上界估计：第 n 个素数 < n(ln n + ln ln n)（n≥6），小 n 用固定 32。
    let nf: f64 = count as f64;
    let ln_n: f64 = prism_math::det_pow::det_ln(nf.max(2.0));
    let ln_ln_n: f64 = prism_math::det_pow::det_ln(ln_n.max(2.0));
    let bound: usize = if count < 6 {
        32
    } else {
        ((nf * (ln_n + ln_ln_n)) as usize).max(32)
    };
    let mut composite: Vec<bool> = vec![false; bound + 1];
    for n in 2..=bound {
        if composite[n] {
            continue;
        }
        primes.push(n as u32);
        if primes.len() == count {
            break;
        }
        let mut m: usize = n * n;
        while m <= bound {
            composite[m] = true;
            m += n;
        }
    }
    debug_assert!(primes.len() == count, "筛上界不足：{} < {}", primes.len(), count);
    primes
}

/// 欧拉乘积：`ζ(s) = ∏_p (1 − p^{−s})^{−1}`（Re(s) > 1）。
///
/// 素数升序、复数逐次左折叠；项数钉死 [`ZETA_EULER_TERMS`]。
pub fn zeta_euler(s: Complex64) -> Complex64 {
    let primes: Vec<u32> = sieve_primes(ZETA_EULER_TERMS);
    let mut product: Complex64 = Complex64::ONE;
    for p in primes {
        let inv: Complex64 = Complex64::neg_pow_real(p as f64, s);
        let factor: Complex64 = Complex64::ONE.sub(inv);
        product = product.mul(factor.reciprocal());
        // 提前停机（G2：固定顺序，最多不超截断项数）。
        if product.norm_sq().is_finite() && product.abs() > 1e300 {
            break;
        }
    }
    product
}

/// Dirichlet η：`η(s) = Σ_{n≥1} (−1)^{n−1} n^{−s}`（Re(s) > 0）。
///
/// 用欧拉变换加速（差分表 `d[m] = (m+1)^{−s}`，`η = Σ_k Δ^k d[0] / 2^{k+1}`）。
pub fn eta(s: Complex64) -> Complex64 {
    let order: usize = ZETA_ETA_ORDER.min(ZETA_ETA_TERMS - 1);
    // 差分表 d[0..=order]：d[m] = (m+1)^{-s}。
    let mut d: Vec<Complex64> = Vec::with_capacity(order + 1);
    for m in 0..=order {
        d.push(Complex64::neg_pow_real((m + 1) as f64, s));
    }
    let mut sum: Complex64 = Complex64::ZERO;
    let mut denom: f64 = 2.0;
    let mut prev: Complex64 = Complex64::ZERO;
    for k in 0..=order {
        let term: Complex64 = d[0].scale(1.0 / denom);
        sum = sum.add(term);
        // 内部停机容差（相邻项差模长 < 阈值；仍受 order 上限约束）。
        if k > 0 && term.sub(prev).abs() < ZETA_TOL_ABS {
            break;
        }
        prev = term;
        denom *= 2.0;
        // 前向差分：d[m] ← d[m] − d[m+1]（降序写回，避免覆盖）。
        for m in 0..(order - k) {
            d[m] = d[m].sub(d[m + 1]);
        }
    }
    sum
}

/// η 解析延拓：`ζ(s) = η(s) / (1 − 2^{1−s})`（0 < Re(s)）。
pub fn zeta_eta(s: Complex64) -> Complex64 {
    let eta_s: Complex64 = eta(s);
    let denom: Complex64 = Complex64::ONE.sub(Complex64::two_pow_one_minus(s));
    eta_s.div(denom)
}

/// 极点渐近式：`ζ(s) ≈ 1/(s−1) + γ`（|s−1| < [`ZETA_POLE_GUARD`]）。
/// 保证方向正确：Re(s)→1⁺ 时 |ζ| 单调增、向 +∞ 发散。
fn zeta_pole_asymptotic(s: Complex64) -> Complex64 {
    let delta: Complex64 = s.sub(Complex64::ONE);
    delta.reciprocal().add(Complex64::from_real(EULER_GAMMA))
}

/// 统一入口：按定义域与 |s−1| 分派，纯函数。
///
/// - `|s−1| < 1e-6` → 极点渐近式（发散方向正确）；
/// - `0 < Re(s)` → η 解析延拓（全声明定义域主路径，含高虚部与临界线）；
/// - `Re(s) ≤ 0` → NaN 复数（不在 P0 范围，诚实边界）。
///
/// 固定 4096 素数欧拉乘积保留为 [`zeta_euler`] 公开函数，但不再由统一入口分派：
/// 在 `1.05 < Re(s) < 2` 且虚部较大时其截断误差不够，η 路径全定义域更准。
pub fn zeta(s: Complex64) -> Complex64 {
    if s.sub(Complex64::ONE).abs() < ZETA_POLE_GUARD {
        return zeta_pole_asymptotic(s);
    }
    if s.re > 0.0 {
        zeta_eta(s)
    } else {
        Complex64::new(f64::NAN, f64::NAN)
    }
}

/// 为 `Complex64` 补 `reciprocal()`（1/z；与本文件内聚，避免污染 complex 模块）。
trait Reciprocal {
    /// 倒数。
    fn reciprocal(self) -> Self;
}

impl Reciprocal for Complex64 {
    fn reciprocal(self) -> Self {
        Complex64::ONE.div(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sieve_first_primes() {
        let p = sieve_primes(10);
        assert_eq!(p, vec![2, 3, 5, 7, 11, 13, 17, 19, 23, 29]);
        assert_eq!(sieve_primes(ZETA_EULER_TERMS).len(), ZETA_EULER_TERMS);
    }

    #[test]
    fn zeta_deterministic() {
        let s = Complex64::new(0.5, 14.134725);
        // 两次独立求值逐位一致（确定性）；不再是同表达式凑数。
        let a = zeta(s);
        let b = zeta(s);
        assert_eq!((a.re.to_bits(), a.im.to_bits()), (b.re.to_bits(), b.im.to_bits()));
        // 数学事实锚点：s 是首个非平凡零点，|ζ(s)| 应近 0（有效保护）。
        assert!(a.abs() < 1e-5, "首个非平凡零点处 ζ(s) 应近 0，实得 {}", a.abs());
    }

    #[test]
    fn pole_asymptotic_direction() {
        let near = Complex64::new(1.0000001, 0.0);
        let z = zeta(near);
        assert!(z.abs() > 1e6, "极点渐近须发散：{z}");
        assert!(z.re > 0.0, "Re(s)→1⁺ 发散须向 +∞");
    }
}
