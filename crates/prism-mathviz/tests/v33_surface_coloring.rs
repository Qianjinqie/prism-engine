//! V3.3 · T03 收尾测试：着色曲面 + domain coloring（架构 §8 / §9 C5/C8）。
//!
//! 7 条判据：
//! 1. 曲面视口非背景像素占比 ≥ 40%；
//! 2. 同 `s` 两次渲染逐字节一致；
//! 3. 关 Wireframe 填充占比 < 5%（正反双向自证）；
//! 4. `build_table` 同键两次逐位相等；
//! 5. 已知点 `ζ(2)=π²/6≈1.6449`、`ζ(0.5+14.134725i)≈0`；
//! 6. 色相分布熵（12 分箱）> 2.0 bit；
//! 7. 每帧上色耗时写进 CHANGELOG（不设墙钟断言——见文件末注释）。

use prism_io::Fbuf16F;
use prism_mathviz::components::surface3d::{
    default_view, demo_surface, GridSpec, ShadeMode, Surface3D, SurfaceFn,
};
use prism_mathviz::components::{COLOR_GOLD, COLOR_PURPLE};
use prism_mathviz::domain_coloring::{ColoringFunc, ColoringTable};
use prism_mathviz::eval::{eval_all, EvalContext, ParamValue};
use prism_mathviz::param::PARAM_S;
use prism_mathviz::render3d::ZBuffer;
use prism_mathviz::{complex::Complex64, Viewport};

/// 构造一个只有标量参数 s 的 EvalContext（曲面/表消费同源）。
fn ctx_with_s(s: f64) -> EvalContext {
    eval_all(&[(PARAM_S, ParamValue::Scalar(s))], &[], 0.0, 0)
}

/// 非背景像素占比：亮度与所在行中位数之差 > 12（§9 统一口径）。
fn nonbackground_ratio(fbuf: &Fbuf16F, w: usize, h: usize) -> f64 {
    let lum = |x: usize, y: usize| -> f32 {
        let p = fbuf.get(x as u32, y as u32);
        0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
    };
    let mut hit = 0usize;
    let mut total = 0usize;
    for y in 0..h {
        let mut row: Vec<f32> = (0..w).map(|x| lum(x, y)).collect();
        row.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median = row[w / 2];
        for x in 0..w {
            if (lum(x, y) - median).abs() > 12.0 / 255.0 {
                hit += 1;
            }
            total += 1;
        }
    }
    hit as f64 / total.max(1) as f64
}

/// 填充面占比：像素及 4 邻域都非背景才算「填充」（细线 1px 宽，邻域不会全命中）。
/// 用于区分「线框的细网格线」与「Lambert 填充面」——判据 3 的正反自证口径。
fn filled_ratio(fbuf: &Fbuf16F, w: usize, h: usize) -> f64 {
    let lum = |x: usize, y: usize| -> f32 {
        let p = fbuf.get(x as u32, y as u32);
        0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
    };
    let nb = |x: usize, y: usize| -> bool {
        if x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
            return false;
        }
        // 逐行中位数（按本行口径）；3×3 全 9 像素命中才算填充面。
        // 1px 网格线即便交叉，3×3 也会露出背景 ⇒ 线框占比被正确压低。
        let row_median = |yy: usize| -> f32 {
            let mut row: Vec<f32> = (0..w).map(|xx| lum(xx, yy)).collect();
            row.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            row[w / 2]
        };
        for yy in y - 1..=y + 1 {
            let med = row_median(yy);
            for xx in x - 1..=x + 1 {
                if (lum(xx, yy) - med).abs() <= 12.0 / 255.0 {
                    return false;
                }
            }
        }
        true
    };
    let mut hit = 0usize;
    let mut total = 0usize;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if nb(x, y) {
                hit += 1;
            }
            total += 1;
        }
    }
    hit as f64 / total.max(1) as f64
}

/// 帧缓冲逐像素逐位相等（f32 用 to_bits）。
fn fb_bitwise_eq(a: &Fbuf16F, b: &Fbuf16F, w: usize, h: usize) -> bool {
    for y in 0..h {
        for x in 0..w {
            let pa = a.get(x as u32, y as u32);
            let pb = b.get(x as u32, y as u32);
            for k in 0..4 {
                if pa[k].to_bits() != pb[k].to_bits() {
                    return false;
                }
            }
        }
    }
    true
}

fn surface(shade: ShadeMode) -> Surface3D {
    let vp = Viewport::new(0.0, 0.0, 480.0, 320.0, -1.0, 1.0, -1.0, 1.0);
    Surface3D::new(
        default_view(vp),
        GridSpec { nu: 34, nv: 26, color: COLOR_GOLD },
        SurfaceFn { samples_u: 34, samples_v: 26, f: demo_surface },
    )
    .with_shade(shade)
}

// ---------------------------------------------------------------------------
// 判据 1：曲面视口非背景像素占比 ≥ 40%
// ---------------------------------------------------------------------------
#[test]
fn filled_surface_coverage_at_least_40pct() {
    let mut fb = Fbuf16F::new(480, 320);
    let mut z = ZBuffer::new();
    surface(ShadeMode::Filled).render_surface(&mut fb, &ctx_with_s(1.0), &mut z);
    let cov = nonbackground_ratio(&fb, 480, 320);
    assert!(cov >= 0.40, "曲面非背景占比 {cov:.3} < 0.40（须面填充，不是网格）");
}

// ---------------------------------------------------------------------------
// 判据 2：同 s 两次渲染逐字节一致
// ---------------------------------------------------------------------------
#[test]
fn same_s_renders_bitwise_identical() {
    let mut a = Fbuf16F::new(480, 320);
    let mut b = Fbuf16F::new(480, 320);
    let mut za = ZBuffer::new();
    let mut zb = ZBuffer::new();
    surface(ShadeMode::FilledWire).render_surface(&mut a, &ctx_with_s(1.0), &mut za);
    surface(ShadeMode::FilledWire).render_surface(&mut b, &ctx_with_s(1.0), &mut zb);
    assert!(fb_bitwise_eq(&a, &b, 480, 320), "同 s 两次渲染须逐字节一致");
}

// ---------------------------------------------------------------------------
// 判据 3：Wireframe 填充占比 < 5%（正反双向）
// ---------------------------------------------------------------------------
#[test]
fn wireframe_fill_ratio_below_5pct() {
    let mut fb = Fbuf16F::new(480, 320);
    let mut z = ZBuffer::new();
    surface(ShadeMode::Wireframe).render_surface(&mut fb, &ctx_with_s(1.0), &mut z);
    let wire = filled_ratio(&fb, 480, 320);
    assert!(wire < 0.05, "线框的填充面占比 {wire:.3} 须 < 0.05（只剩细线）");

    // 反向：同参数 Filled 必须显著更高（证明测到的是填充差异，不是空帧）。
    let mut filled = Fbuf16F::new(480, 320);
    surface(ShadeMode::Filled).render_surface(&mut filled, &ctx_with_s(1.0), &mut z);
    let fill = filled_ratio(&filled, 480, 320);
    assert!(fill > wire + 0.20, "填充占比 {fill:.3} 须显著高于线框 {wire:.3}");
}

// ---------------------------------------------------------------------------
// 判据 4：build_table 同键两次逐位相等
// ---------------------------------------------------------------------------
#[test]
fn build_table_same_key_bitwise_equal() {
    let domain = (0.0, 1.2, 0.0, 40.0);
    let a = ColoringTable::build(domain, 96, 72, ColoringFunc::Zeta);
    let b = ColoringTable::build(domain, 96, 72, ColoringFunc::Zeta);
    assert_eq!(a.cols, b.cols);
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.domain, b.domain);
    assert_eq!(a.rgba.len(), b.rgba.len());
    for (pa, pb) in a.rgba.iter().zip(b.rgba.iter()) {
        for k in 0..4 {
            assert_eq!(pa[k].to_bits(), pb[k].to_bits(), "同键表须逐位相等");
        }
    }
}

// ---------------------------------------------------------------------------
// 判据 5：已知点 ζ(2)=π²/6、ζ(0.5+14.134725i)≈0
// ---------------------------------------------------------------------------
#[test]
fn zeta_known_points() {
    let at2 = prism_mathviz::zeta::zeta(Complex64::new(2.0, 0.0));
    assert!(
        (at2.re - 1.6449).abs() < 1e-3 && at2.im.abs() < 1e-3,
        "ζ(2) 应 ≈ π²/6 = 1.6449，实得 {at2:?}"
    );
    let zero = prism_mathviz::zeta::zeta(Complex64::new(0.5, 14.134725));
    let mag = (zero.re * zero.re + zero.im * zero.im).sqrt();
    assert!(mag < 1e-2, "ζ(0.5+14.134725i) 应 ≈ 0，|w|={mag:.6}");
}

// ---------------------------------------------------------------------------
// 判据 6：色相分布熵（12 分箱）> 2.0 bit
// ---------------------------------------------------------------------------
#[test]
fn hue_entropy_above_2_bits() {
    let table = ColoringTable::build((0.0, 2.0, 0.0, 30.0), 96, 72, ColoringFunc::Zeta);
    let h = table.hue_entropy_bits();
    assert!(h > 2.0, "domain coloring 色相熵 {h:.3} bit 须 > 2.0");
}

// ---------------------------------------------------------------------------
// 判据 7：每帧上色耗时（记录口径，不设墙钟断言）
// ---------------------------------------------------------------------------
#[test]
fn coloring_per_frame_cost_is_measured_for_changelog() {
    // 把「96×72 表构建 + 480×320 双线性采样上色」的耗时量出来，供 CHANGELOG 记录。
    // 不设墙钟阈值（CI 机器快慢不一，断言会不确定）——只保证操作可执行、耗时可观测。
    let t0 = std::time::Instant::now();
    let table = ColoringTable::build((0.0, 1.2, 0.0, 40.0), 96, 72, ColoringFunc::Zeta);
    let t_build = t0.elapsed();
    let mut fb = Fbuf16F::new(480, 320);
    let t1 = std::time::Instant::now();
    for y in 0..320u32 {
        for x in 0..480u32 {
            let re = x as f64 / 480.0 * 1.2;
            let im = y as f64 / 320.0 * 40.0;
            let c = table.sample(re, im);
            fb.set(x, y, c);
        }
    }
    let t_color = t1.elapsed();
    // 黑洞优化防护：确认真的采样了像素。
    let px = fb.get(240, 160);
    assert!(px[3] > 0.0, "上色结果须有非零 alpha");
    eprintln!(
        "[V3.3 T03 性能] 96×72 表构建 {:?}，480×320 逐像素上色 {:?}（CHANGELOG 记录值）",
        t_build, t_color
    );
}

/// 换函数（Zeta → Identity）必须改变颜色（证明 domain coloring 真的用了函数结果）。
#[test]
fn coloring_func_changes_output() {
    let z = ColoringTable::build((-1.0, 1.0, -1.0, 1.0), 32, 32, ColoringFunc::Zeta);
    let id = ColoringTable::build((-1.0, 1.0, -1.0, 1.0), 32, 32, ColoringFunc::Identity);
    let mut differ = 0;
    for (a, b) in z.rgba.iter().zip(id.rgba.iter()) {
        if a[0].to_bits() != b[0].to_bits() || a[1].to_bits() != b[1].to_bits() {
            differ += 1;
        }
    }
    assert!(differ > 100, "Zeta 与 Identity 着色须大面积不同（实测 {differ}）");
    let _ = COLOR_PURPLE; // 保留_colors 常量引用的可读性
}
