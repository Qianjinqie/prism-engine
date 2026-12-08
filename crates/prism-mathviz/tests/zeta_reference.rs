//! V3.2 · T03 ζ 求值对照测试（架构 §3.4 验收判据）。
//!
//! - 五个固定点 + 三个高虚部点绝对误差 ≤ 5e-6；
//! - s→1 序列 |ζ| 严格递增且末值 > 50；
//! - 同 s 两次求值逐位相同；
//! - 零 libm（源码 grep 断言：求值路径无 f64::ln/exp/sin/cos/powf）。

use prism_mathviz::complex::{det_cos_f64, det_sin_f64, Complex64};
use prism_mathviz::zeta::{zeta, zeta_euler, zeta_eta, ZETA_ETA_TERMS, ZETA_EULER_TERMS, ZETA_TOL_ABS};

/// 对照容差（架构钉死）。
const TOL: f64 = 5e-6;

#[test]
fn constants_are_pinned() {
    assert_eq!(ZETA_EULER_TERMS, 4096);
    assert_eq!(ZETA_ETA_TERMS, 8192);
    assert_eq!(ZETA_TOL_ABS, 1e-9);
}

#[test]
fn zeta_at_two_matches_pi_squared_over_six() {
    let z = zeta_euler(Complex64::from_real(2.0));
    let want = std::f64::consts::PI * std::f64::consts::PI / 6.0;
    assert!((z.re - want).abs() <= TOL, "ζ(2)={z}, want {want}");
    assert!(z.im.abs() <= TOL, "ζ(2) 虚部须近零");
}

#[test]
fn zeta_at_three_matches_reference() {
    let z = zeta_euler(Complex64::from_real(3.0));
    let want = 1.202056903159594;
    assert!((z.re - want).abs() <= TOL, "ζ(3)={}, want {}", z.re, want);
}

#[test]
fn zeta_at_four_matches_pi_fourth_over_ninety() {
    let z = zeta_euler(Complex64::from_real(4.0));
    let want = std::f64::consts::PI.powi(4) / 90.0;
    assert!((z.re - want).abs() <= TOL, "ζ(4)={}, want {}", z.re, want);
}

#[test]
fn zeta_at_first_nontrivial_zero_is_near_zero() {
    // 第一个非平凡零点 t≈14.134725141734693（对标视频 / 架构 §3.4 对照点）。
    let s = Complex64::new(0.5, 14.134725141734693);
    let z = zeta_eta(s);
    assert!(z.abs() <= TOL, "ζ(0.5+14.134725i) 模长 {} > {TOL}", z.abs());
}

#[test]
fn zeta_at_half_matches_reference() {
    let z = zeta_eta(Complex64::from_real(0.5));
    let want = -1.4603545088095868;
    assert!((z.re - want).abs() <= TOL, "ζ(0.5)={}, want {}", z.re, want);
    assert!(z.im.abs() <= TOL, "ζ(0.5) 虚部须近零");
}

/// 高虚部独立参考点（mpmath 1.3.0，mp.dps=50 计算后截断到 30 位）。
/// 这些点覆盖 η 全定义域主路径，其中 `1.2+3.4i` 正是欧拉乘积阈值缺陷的回归点。
#[test]
fn zeta_high_imaginary_points_match_mpmath_50_digit_reference() {
    let cases = [
        (1.2, 3.4, 0.679129146743049736886216463189, -0.0453426904760034567909676945094),
        (0.8, 10.0, 1.44627709259644720976750433505, -0.113501002163097577740593199928),
        (1.5, 20.0, 0.847302932275553396690112098721, -0.435543472809474379878169087557),
    ];
    for (re, im, want_re, want_im) in cases {
        let got = zeta(Complex64::new(re, im));
        assert!(
            (got.re - want_re).abs() <= TOL,
            "ζ({re}+{im}i).re={} want={want_re}, err={}",
            got.re,
            (got.re - want_re).abs()
        );
        assert!(
            (got.im - want_im).abs() <= TOL,
            "ζ({re}+{im}i).im={} want={want_im}, err={}",
            got.im,
            (got.im - want_im).abs()
        );
    }
}

#[test]
fn zeta_near_one_diverges_monotonically() {
    // s 沿实轴从 2.0 步进到 1.001（固定序列），|ζ| 严格递增且末值 > 50。
    let mut seq: Vec<f64> = (0..10).map(|i| 2.0 - 0.1 * i as f64).collect();
    seq.extend([1.05, 1.02, 1.01, 1.005, 1.001]);
    let mut vals: Vec<f64> = Vec::with_capacity(seq.len());
    for s in seq {
        let z = zeta(Complex64::from_real(s));
        assert!(z.abs().is_finite(), "s={s} 求值须有限");
        vals.push(z.abs());
    }
    for i in 0..vals.len() - 1 {
        assert!(vals[i + 1] > vals[i], "|ζ| 须严格递增：{} -> {}", vals[i], vals[i + 1]);
    }
    assert!(vals[vals.len() - 1] > 50.0, "末值须 > 50：{}", vals[vals.len() - 1]);
}

#[test]
fn zeta_same_input_bitwise_identical() {
    for s in [
        Complex64::from_real(2.0),
        Complex64::new(0.5, 14.134725),
        Complex64::from_real(0.5),
        Complex64::new(1.2, 3.4),
    ] {
        assert_eq!(zeta(s), zeta(s), "同 s 两次求值须逐位相同：{s}");
    }
}

#[test]
fn det_sin_cos_are_libm_free_and_precise() {
    // 精度：与 π/4 闭式值对照（容差 1e-12）。
    let q = std::f64::consts::FRAC_PI_4;
    assert!((det_sin_f64(q) - 2.0_f64.sqrt() / 2.0).abs() < 1e-12);
    assert!((det_cos_f64(q) - 2.0_f64.sqrt() / 2.0).abs() < 1e-12);
}

/// 源码级零 libm 断言（G2 / T03 验收判据 4）：
/// 求值路径不得出现 `f64::ln` / `f64::exp` / `f64::sin` / `f64::cos` / `libm`。
#[test]
fn no_libm_in_mathviz_sources() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let forbidden = ["f64::ln", "f64::exp", "f64::sin", "f64::cos", "f64::powf", "libm"];
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("读取 src 目录") {
            let p = e.expect("目录项").path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(dir), &mut files);
    assert!(!files.is_empty(), "须扫到 mathviz 源码");
    for f in files {
        let src = std::fs::read_to_string(&f).expect("读源码");
        // 只扫代码，不扫注释/文档：注释里写「禁 libm」「不依赖 libm」正是遵守
        // 纪律的说明，裸字符串匹配会把它们误判成违规。逐行剥掉 // 之后的部分，
        // 块注释 /* */ 用状态机跳过，再检查禁用模式。
        let mut code = String::with_capacity(src.len());
        let mut in_block = false;
        for line in src.lines() {
            let mut s = String::with_capacity(line.len());
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if in_block {
                    if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        in_block = false;
                        i += 2;
                    } else {
                        i += 1;
                    }
                    continue;
                }
                if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    in_block = true;
                    i += 2;
                } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    break;
                } else {
                    s.push(bytes[i] as char);
                    i += 1;
                }
            }
            code.push_str(&s);
            code.push('\n');
        }
        for pat in forbidden {
            assert!(!code.contains(pat), "{} 的代码含禁用 libm 模式 '{pat}'（G2）", f.display());
        }
    }
}
