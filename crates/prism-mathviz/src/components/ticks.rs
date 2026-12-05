//! nice-number 刻度算法（V3.3 · T02 · 架构 §4.2）。
//!
//! # 为什么不用 `log10`
//! `f64::log10` 在 std 里落到平台数学库（不同 C 运行时实现不同），**跨平台/跨版本
//! 可能有 1 ulp 差异**，而本工程的
//! 确定性契约（G2）要求同输入在任何目标上逐位一致。这里改用**整数幂循环**（log 禁用）
//! （`while mag * 10.0 <= raw { mag *= 10.0 }`），只用比较与乘除，结果逐位可复现。
//!
//! # 刻度选择
//! 步长取 `1 / 2 / 2.5 / 5 × 10^k`（人类习惯的「好看」步长）；首刻度取
//! `ceil(lo / step) * step`，个数取 `floor((hi − first)/step) + 1`。
//! 全部为 ±×÷ 与整数幂，无超越函数。

/// 选一个「好看」的步长：`1 / 2 / 2.5 / 5 × 10^k`。
///
/// `span ≤ 0` / 非有限 → `1.0`（确定兜底，不 panic）；`target = 0` 按 1 处理。
pub fn nice_step(span: f64, target: usize) -> f64 {
    if !span.is_finite() || span <= 0.0 {
        return 1.0;
    }
    let t: f64 = target.max(1) as f64;
    let raw: f64 = span / t;
    // 10^k ≤ raw < 10^(k+1)（整数幂循环；raw > 0 已保证）。
    let mut mag: f64 = 1.0;
    while mag * 10.0 <= raw {
        mag *= 10.0;
    }
    while mag > raw {
        mag *= 0.1;
    }
    let norm: f64 = raw / mag; // ∈ [1, 10)
    let mult: f64 = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 2.5 {
        2.5
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    mult * mag
}

/// 区间 → `(首刻度值, 步长, 刻度个数)`（纯函数；只用 ±×÷ 与整数幂循环）。
///
/// 边界语义：
/// - `lo == hi` 或非有限 → `(lo, 1.0, 1)`（一个刻度，不 panic）；
/// - `lo > hi` → 自动交换（调用方传反了也能给出正确刻度）；
/// - 刻度值恒在 `[lo, hi]` 内（含端点）。
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> (f64, f64, usize) {
    if !lo.is_finite() || !hi.is_finite() {
        return (0.0, 1.0, 1);
    }
    let (a, b) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    let span: f64 = b - a;
    if span <= 0.0 {
        return (a, 1.0, 1);
    }
    let t: usize = target.max(1);
    // 候选步长：{1, 2, 2.5, 5} × 10^k，k 覆盖 raw 附近三个量级（整数幂循环）。
    let raw: f64 = span / t as f64;
    let mut mag: f64 = 1.0;
    while mag * 10.0 <= raw {
        mag *= 10.0;
    }
    while mag > raw {
        mag *= 0.1;
    }
    let mults: [f64; 4] = [1.0, 2.0, 2.5, 5.0];
    let mags: [f64; 3] = [mag * 0.1, mag, mag * 10.0];
    // 选「刻度个数最接近 target」的步长。并列时的全序比较（跨平台逐位一致）：
    // ① `|count − target|` 小者优先；
    // ② 落在 `[target, 2·target]` 者优先（宁可略密不可稀疏，也不要过密）；
    // ③ 再并列取**更多**刻度（信息量优先）。
    let mut best: Option<(usize, usize, usize, f64, f64, usize)> = None;
    for &m in &mags {
        for &k in &mults {
            let step: f64 = k * m;
            if !(step > 0.0) || !step.is_finite() {
                continue;
            }
            let first: f64 = (a / step).ceil() * step;
            let raw_count: f64 = (b - first) / step;
            let count: usize = if raw_count < 0.0 { 0 } else { raw_count.floor() as usize + 1 };
            let count: usize = count.min(64);
            let cost: usize = if count > t { count - t } else { t - count };
            let rank: usize = if count >= t && count <= t * 2 {
                0
            } else if count < t {
                1
            } else {
                2
            };
            let key = (cost, rank, usize::MAX - count, step, first, count);
            let better = match best {
                None => true,
                Some(prev) => {
                    (key.0, key.1, key.2) < (prev.0, prev.1, prev.2)
                        || ((key.0, key.1, key.2) == (prev.0, prev.1, prev.2) && key.3 > prev.3)
                }
            };
            if better {
                best = Some(key);
            }
        }
    }
    match best {
        Some((_, _, _, step, first, count)) => (first, step, count),
        None => (a, nice_step(span, t), 1),
    }
}

/// 刻度值 → 字符串（小数位由步长量级决定；`−0` 归一为 `0`）。
///
/// 例：`step = 0.5` → `"1.5"`；`step = 2.0` → `"4"`；`step = 0.02` → `"0.04"`。
/// 大于 1e6 或小于 1e-4 的量级用定点短写（不做科学计数：轴标签要短）。
pub fn tick_label(v: f64, step: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    // 小数位 = max(0, −floor(log10(step)))，用整数幂循环求。
    let mut decimals: u32 = 0;
    let mut s: f64 = if step.is_finite() && step > 0.0 { step } else { 1.0 };
    while s < 0.999_999 {
        s *= 10.0;
        decimals += 1;
        if decimals >= 6 {
            break;
        }
    }
    // `−0.0` 归一：加 0.0 不影响其它值，只把 −0 变 +0。
    let val: f64 = v + 0.0;
    let text: String = format!("{:.*}", decimals as usize, val);
    // 尾随零与孤立小数点清理（"1.50" → "1.5"、"2.0" → "2"，与 decimals 口径一致）。
    if decimals > 0 {
        let trimmed: &str = text.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "-" {
            return "0".to_string();
        }
        if trimmed == "-0" {
            return "0".to_string();
        }
        trimmed.to_string()
    } else if text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

/// 由像素宽度决定目标刻度数（90 px 一个刻度的呼吸位；钳到 [2, 10]）。
pub fn target_from_px(w_px: f32) -> usize {
    if !w_px.is_finite() || w_px <= 0.0 {
        return 2;
    }
    let t: f32 = w_px / 90.0;
    let t: f32 = if t < 2.0 {
        2.0
    } else if t > 10.0 {
        10.0
    } else {
        t
    };
    t as usize
}

/// 由像素跨度与「每刻度呼吸位」推目标刻度数（钳到 [3, 12]）。
///
/// `Axes` 的刻度数字比复平面标签更密（数字短、可 62 px 一格），故呼吸位
/// 由调用方给：过密会重叠，过疏则轴上出现"孤零零两个数字"。下限取 3 是因为
/// 「只有首末两个数字」的坐标轴读不出量级（V3.3 抽帧里 y 轴只剩 0 与 10）。
pub fn target_from_px_with(w_px: f32, px_per_tick: f32) -> usize {
    if !w_px.is_finite() || w_px <= 0.0 || !px_per_tick.is_finite() || px_per_tick <= 0.0 {
        return 3;
    }
    let t: f32 = w_px / px_per_tick;
    let t: f32 = if t < 3.0 {
        3.0
    } else if t > 12.0 {
        12.0
    } else {
        t
    };
    t as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_is_one_of_the_nice_multipliers() {
        for span in [0.07f64, 0.9, 3.0, 17.0, 240.0, 1.0e-3, 5.5e4] {
            for target in [2usize, 4, 6, 10] {
                let step = nice_step(span, target);
                assert!(step > 0.0 && step.is_finite(), "step={step}");
                // 归一化尾数必须落在 {1, 2, 2.5, 5}。
                let mut m = step;
                while m >= 10.0 {
                    m *= 0.1;
                }
                while m < 1.0 {
                    m *= 10.0;
                }
                assert!(
                    (m - 1.0).abs() < 1e-9
                        || (m - 2.0).abs() < 1e-9
                        || (m - 2.5).abs() < 1e-9
                        || (m - 5.0).abs() < 1e-9,
                    "span={span} target={target} → 尾数 {m} 不在 {{1,2,2.5,5}}"
                );
            }
        }
    }

    #[test]
    fn ticks_cover_interval_and_are_uniform() {
        let (first, step, n) = nice_ticks(0.0, 10.0, 6);
        assert!(n >= 2, "刻度数 {n}");
        for i in 0..n {
            let v = first + step * i as f64;
            assert!(v >= -1e-9 && v <= 10.0 + 1e-9, "刻度 {v} 越界");
        }
        // 均匀性：相邻差恒为 step（逐位相同，不累计误差）。
        for i in 1..n {
            let d = (first + step * i as f64) - (first + step * (i - 1) as f64);
            assert!((d - step).abs() < 1e-12);
        }
    }

    #[test]
    fn reversed_and_degenerate_intervals_are_safe() {
        let (f1, s1, n1) = nice_ticks(10.0, 0.0, 5);
        let (f2, s2, n2) = nice_ticks(0.0, 10.0, 5);
        assert_eq!((f1, s1, n1), (f2, s2, n2), "反序区间须给出同一组刻度");
        let (f3, _, n3) = nice_ticks(3.0, 3.0, 5);
        assert_eq!(n3, 1);
        assert!((f3 - 3.0).abs() < 1e-12);
        let (_, _, n4) = nice_ticks(f64::NAN, 1.0, 5);
        assert_eq!(n4, 1, "非有限区间退化但不 panic");
    }

    #[test]
    fn labels_have_sane_decimals() {
        assert_eq!(tick_label(2.0, 2.0), "2");
        assert_eq!(tick_label(1.5, 0.5), "1.5");
        assert_eq!(tick_label(0.04, 0.02), "0.04");
        assert_eq!(tick_label(-0.0, 1.0), "0", "−0 归一");
        assert_eq!(tick_label(-2.0, 1.0), "-2");
        assert_eq!(tick_label(14.1347, 0.001), "14.135");
    }

    #[test]
    fn target_from_px_is_clamped() {
        assert_eq!(target_from_px(0.0), 2);
        assert_eq!(target_from_px(90.0), 2);
        assert_eq!(target_from_px(430.0), 4);
        assert_eq!(target_from_px(100_000.0), 10);
    }

    #[test]
    fn nice_ticks_is_deterministic() {
        for _ in 0..3 {
            assert_eq!(nice_ticks(-2.0, 17.0, 6), nice_ticks(-2.0, 17.0, 6));
        }
    }
}
