//! V3.1.2 判据：矩形面光（`Light::Rect`）的**采样权重**与**强度口径**。
//!
//! 用户实测症状（原文）：「白色漫反射球配一盏 2.4 m 见方、intensity 12 的面光，
//! 全帧均值只有 0.67/255，只有球顶一条亮边」。本文件把症状拆成两条可判定命题：
//!
//! # A. 采样权重（pdf / cos / 面积换算）无偏
//! [`rect_nee_matches_half_edge_quadrature`] 用 `sample_nee` 的**输出**
//! （`radiance` / `pdf_w` / `wi` / `dist`）构造 NEE 辐照度估计器
//! `E = mean(L·cosθ_s / pdf_w)`——与 `integrator::trace_one` 的
//! `f·cosθ_s / pdf_w` 同构（`f = albedo/π` 是常数，提出不影响比值）——再与
//! 「按文档语义（`edge_u/edge_v` 是**半边**向量）对 ±eu × ±ev 区域做面积求积」
//! 的解析值对比。估计器只读 `sample_nee` 的返回值，故 pdf 与采样域任何一处
//! 不自洽都会把比值拉离 1。
//!
//! # B. 强度口径（radiance ↔ 功率）
//! 面光的总辐射功率与出射辐亮度的关系是 `P = 2·π·L·A`（双面；`A = 4|eu×ev|`）。
//! [`rect_area_and_power_follow_half_edge_convention`] 钉住 `A` 与 `P` 的取值，
//! [`rect_intensity_is_linear_in_radiance`] 钉住 `translate_lights` 的线性，
//! [`rect_irradiance_is_linear_in_area`] / [`rect_irradiance_falls_off_inverse_square`]
//! 钉住 `E ∝ A` 与 `E ∝ 1/d²`。
//!
//! # C. 端到端像素
//! C1 走**产品链路**（DSL → `compile_v2` → `render_movie` → `RtBackend` 一致档）
//! 的 8-bit 出口，断言用户读的那两个量：同 `intensity` 的 rect 与方向光同量级、
//! 球面受光面积不是「一条边」。
//!
//! C2 走同一条路径追踪、只跳过 8-bit / filmic 出口（`x ↦ x/(1+x)` 会把
//! `×12` 的输入压成远小于 12 的读数，用它判线性是用错尺子），在线性辐亮度上
//! 断言强度线性、面积线性、距离平方反比。
//!
//! 全部断言在 V3.1.2 修复**前**为红（反证数据见 `CHANGELOG` 的
//! R-2026-11-16 条目，可用 `cargo run -p prism-render --example
//! rect_light_probe --release` 复现），修复后绿。

use prism_core::EvalCtx;
use prism_dsl::compile_v2;
use prism_gpu::LightKindReq;
use prism_math::Vec3;
use prism_render::movie::render_movie;
use prism_render::rt_backend::{translate_lights, RtBackend};
use prism_rt::camera::Camera;
use prism_rt::integrator::{Light, MaterialKind, RenderParams, Scene, Sphere};
use prism_rt::light::sample_nee;

const PI: f64 = std::f64::consts::PI;

// ---------------------------------------------------------------------------
// 灯具构造：与 `translate_lights` 同口径（radiance = intensity × π）
// ---------------------------------------------------------------------------

/// 方向光的辐亮度（`intensity` = 法向入射辐照度当量，见 `RT_INTENSITY_TO_RADIANCE`）。
fn dir_radiance(intensity: f32) -> Vec3 {
    Vec3::splat(intensity * std::f32::consts::PI)
}

/// 矩形面光：`half` 是**半边边长**（边长 = 2·half），出射辐亮度同方向光口径。
fn rect_light(center: Vec3, half: f32, intensity: f32) -> Light {
    Light::Rect {
        center,
        edge_u: Vec3::new(half, 0.0, 0.0),
        edge_v: Vec3::new(0.0, 0.0, half),
        radiance: dir_radiance(intensity),
    }
}

// ---------------------------------------------------------------------------
// A. 采样权重：NEE 估计器 vs 文档语义下的解析求积
// ---------------------------------------------------------------------------

/// NEE 辐照度估计器：`E = mean(L·cosθ_s / pdf_w)`，逐样本 0 贡献（被拒样本不重归一）。
///
/// `samples` 取完全平方数（`n×n` 网格扫掠，确定性、无 RNG）。
fn nee_irradiance(light: &Light, p: Vec3, n: Vec3, samples: u32) -> f64 {
    let side: u32 = (samples as f64).sqrt() as u32;
    assert!(side * side == samples, "样本数必须是 n×n 网格：{samples}");
    let mut acc: f64 = 0.0;
    for k in 0..samples {
        let u1: f32 = ((k % side) as f32 + 0.5) / side as f32;
        let u2: f32 = ((k / side) as f32 + 0.5) / side as f32;
        if let Some(s) = sample_nee(light, p, u1, u2) {
            let cos_s: f64 = n.dot(&s.wi).max(0.0) as f64;
            let l: f64 = (s.radiance.x as f64 + s.radiance.y as f64 + s.radiance.z as f64) / 3.0;
            acc += l * cos_s / s.pdf_w as f64;
        }
    }
    acc / samples as f64
}

/// 按**文档语义**（`edge_u/edge_v` 为半边向量 ⇒ 发光区 = c ± eu ± ev）求积：
/// `E = ∫_A L·cosθ_s·cosθ_l/d² dA`。
fn rect_quadrature(
    center: Vec3,
    eu: Vec3,
    ev: Vec3,
    radiance: f64,
    p: Vec3,
    n: Vec3,
    m: i32,
) -> f64 {
    let normal: Vec3 = eu.cross(&ev).normalize();
    let area: f64 = 4.0 * eu.cross(&ev).length() as f64;
    let da: f64 = area / (m * m) as f64;
    let mut acc: f64 = 0.0;
    for i in 0..m {
        for j in 0..m {
            let a: f32 = ((i as f32 + 0.5) / m as f32) * 2.0 - 1.0;
            let b: f32 = ((j as f32 + 0.5) / m as f32) * 2.0 - 1.0;
            let q: Vec3 = center + eu * a + ev * b;
            let to: Vec3 = q - p;
            let d2: f32 = to.dot(&to);
            if d2 <= 1e-12 {
                continue;
            }
            let d: f32 = d2.sqrt();
            let w: Vec3 = to * (1.0 / d);
            let cos_s: f32 = n.dot(&w);
            if cos_s <= 0.0 {
                continue;
            }
            let cos_l: f32 = w.dot(&normal).abs();
            acc += radiance * cos_s as f64 * cos_l as f64 / d2 as f64 * da;
        }
    }
    acc
}

/// 采样权重判据：估计器必须收敛到「半边语义」的解析值（容差 2%）。
///
/// 只改一个变量（面板尺寸 / 距离 / 强度），逐组核对。若 `pdf_w` 里的面积与
/// 采样域不自洽（例如按 ±½·edge 采样却声明 ±1·edge），比值会稳定偏离 1
/// ——这正是 V3.1.2 修复前的形态（实测比值 ≈ 0.33，即面积少 4×）。
#[test]
fn rect_nee_matches_half_edge_quadrature() {
    // (标签, 半边边长, 面板高度 y, 强度, 采样点数)
    let cases: [(&str, f32, f32, f32, u32); 5] = [
        ("2.4m 见方 @ y=2.4", 1.2, 2.4, 12.0, 4096),
        ("2.4m 见方 @ y=5", 1.2, 5.0, 12.0, 4096),
        ("2.4m 见方 @ y=20", 1.2, 20.0, 12.0, 4096),
        ("0.24m 见方 @ y=3", 0.12, 3.0, 12.0, 4096),
        ("24m 见方 @ y=30", 12.0, 30.0, 12.0, 4096),
    ];
    for (name, half, y, intensity, spp) in cases {
        let light: Light = rect_light(Vec3::new(0.0, y, 0.0), half, intensity);
        // 着色点取球顶（法线 +Y，正对面板），位置固定不随面板变。
        let p: Vec3 = Vec3::new(0.0, 1.0, 0.0);
        let n: Vec3 = Vec3::new(0.0, 1.0, 0.0);
        let mc: f64 = nee_irradiance(&light, p, n, spp);
        let quad: f64 = rect_quadrature(
            Vec3::new(0.0, y, 0.0),
            Vec3::new(half, 0.0, 0.0),
            Vec3::new(0.0, 0.0, half),
            (intensity as f64) * PI,
            p,
            n,
            256,
        );
        assert!(quad > 0.0, "{name}：解析值必须为正");
        let ratio: f64 = mc / quad;
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "{name}：NEE 估计器与「半边语义」解析求积不一致，ratio={ratio:.4}\
             （mc={mc:.5} quad={quad:.5}）；pdf_w 里的面积与采样域必须覆盖 ±eu × ±ev"
        );
    }
}

// ---------------------------------------------------------------------------
// B. 口径：面积 / 功率 / 线性 / 平方反比
// ---------------------------------------------------------------------------

/// 面积与功率口径：`A = 4|eu×ev|`（半边），双面功率 `P = 2·π·L·A`。
#[test]
fn rect_area_and_power_follow_half_edge_convention() {
    let light: Light = rect_light(Vec3::new(0.0, 3.0, 0.0), 1.2, 12.0); // 2.4 m 见方
    let area: f32 = light.rect_area().expect("矩形必须给出面积");
    assert!(
        (area - 5.76).abs() < 1e-5,
        "2.4 m 见方的面板面积应为 5.76 m²（半边 1.2 ⇒ A = 4|eu×ev|），实际 {area}"
    );
    // 功率：P = 2·π·L·A（双面出射）。逐分量核对。
    let power: Vec3 = light.rect_power().expect("矩形必须给出功率");
    let l: Vec3 = match light {
        Light::Rect { radiance, .. } => radiance,
        _ => unreachable!(),
    };
    for (i, got) in [power.x, power.y, power.z].iter().enumerate() {
        let want: f32 = 2.0 * std::f32::consts::PI * [l.x, l.y, l.z][i] * area;
        assert!(
            (got - want).abs() / want.max(1e-6) < 1e-5,
            "功率分量 {i} 应满足 P = 2πLA：{got} vs {want}"
        );
    }
    // 退化面板：面积 0 ⇒ 无功率（不得 NaN / 负值）。
    let degenerate: Light = Light::Rect {
        center: Vec3::new(0.0, 3.0, 0.0),
        edge_u: Vec3::new(1.0, 0.0, 0.0),
        edge_v: Vec3::new(2.0, 0.0, 0.0),
        radiance: Vec3::splat(1.0),
    };
    assert_eq!(degenerate.rect_area(), Some(0.0));

    // 口径一致性（本条是 V3.1.2 的直接反证）：`sample_nee` 隐含的面积 pdf
    // 必须等于 API 的 `1/A`，即 `pdf_w·cos_l/d² == 1/(4|eu×ev|)`。
    let p: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    let s = sample_nee(&light, p, 0.37, 0.81).expect("面板外点必有样本");
    let cos_l: f32 = s.wi.dot(&Vec3::new(0.0, 1.0, 0.0)).abs();
    let pdf_a_implied: f32 = s.pdf_w * cos_l / (s.dist * s.dist);
    let pdf_a_declared: f32 = 1.0 / area;
    assert!(
        (pdf_a_implied - pdf_a_declared).abs() / pdf_a_declared < 1e-4,
        "采样域与面积口径分裂：pdf_w·cos/d² = {pdf_a_implied} 而 1/A = {pdf_a_declared}\
         （A = {area}）；采样域必须覆盖 ±edge_u × ±edge_v"
    );
}

/// `translate_lights` 的强度线性：intensity 1 / 12 / 100 的辐亮度与辐照度逐倍线性。
#[test]
fn rect_intensity_is_linear_in_radiance() {
    let mk = |i: f32| {
        translate_lights(&[prism_gpu::LightReq {
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: Vec3::splat(1.0),
            intensity: i,
            kind: LightKindReq::Rect {
                center: Vec3::new(0.0, 3.0, 0.0),
                edge_u: Vec3::new(1.2, 0.0, 0.0),
                edge_v: Vec3::new(0.0, 0.0, 1.2),
            },
        }])
        .pop()
        .expect("合法矩形灯必须被翻译")
    };
    let p: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    let n: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    let e1: f64 = nee_irradiance(&mk(1.0), p, n, 4096);
    let e12: f64 = nee_irradiance(&mk(12.0), p, n, 4096);
    let e100: f64 = nee_irradiance(&mk(100.0), p, n, 4096);
    assert!(e1 > 0.0, "intensity 1 必须有光（实际 {e1}）");
    assert!(
        (e12 / e1 - 12.0).abs() < 0.05,
        "intensity 1→12 应 12 倍线性，实际 {:.3}×",
        e12 / e1
    );
    assert!(
        (e100 / e1 - 100.0).abs() < 0.5,
        "intensity 1→100 应 100 倍线性，实际 {:.3}×",
        e100 / e1
    );
}

/// 面积线性：辐亮度固定、半边 ×2 / ×4 ⇒ 辐照度 ×4 / ×16（远场，面板≪距离）。
#[test]
fn rect_irradiance_is_linear_in_area() {
    let p: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    let n: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    let e = |half: f32| -> f64 {
        nee_irradiance(&rect_light(Vec3::new(0.0, 10.0, 0.0), half, 12.0), p, n, 4096)
    };
    let (e1, e2, e4) = (e(0.05), e(0.10), e(0.20));
    assert!(
        (e2 / e1 - 4.0).abs() < 0.08,
        "面积 ×4 应辐照度 ×4（远场），实际 {:.3}×",
        e2 / e1
    );
    assert!(
        (e4 / e1 - 16.0).abs() < 0.5,
        "面积 ×16 应辐照度 ×16（远场），实际 {:.3}×",
        e4 / e1
    );
}

/// 距离平方反比：灯距球心 5 / 10 / 20 m（面板 ≪ 距离）⇒ 1 : 1/4 : 1/16。
#[test]
fn rect_irradiance_falls_off_inverse_square() {
    let p: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    let n: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    let e = |h: f32| -> f64 {
        nee_irradiance(&rect_light(Vec3::new(0.0, h, 0.0), 0.25, 12.0), p, n, 4096)
    };
    let (e5, e10, e20) = (e(5.0), e(10.0), e(20.0));
    assert!(e5 > 0.0);
    assert!(
        (e10 / e5 - 0.25).abs() < 0.02,
        "距离 ×2 应衰减 1/4，实际 {:.4}",
        e10 / e5
    );
    assert!(
        (e20 / e5 - 0.0625).abs() < 0.008,
        "距离 ×4 应衰减 1/16，实际 {:.5}",
        e20 / e5
    );
}

// ---------------------------------------------------------------------------
// C. 端到端像素（DSL → render_movie → RtBackend）
// ---------------------------------------------------------------------------

/// 与产品链路同样的 DSL 骨架：白色漫反射球（albedo ≈ 0.8）+ 一盏灯。
fn dsl_src(light: &str) -> String {
    format!(
        "// prism-dsl 1\nmovie \"rect\" {{ duration 0.5s fps 2 resolution 64x64 }}\n\
         theme {{ teal-orange contrast 1.08 filmic }}\n\
         scene \"s\" {{\n  stage3d {{\n\
             camera main {{ orbit {{ center 0,0,0 radius 5 }} fov 40 }}\n\
             sdf ball {{ kind sphere radius 1 }}\n\
             material hero {{ albedo #cccccc roughness 0.8 metalness 0 }}\n\
             {light}\n  }}\n}}\n"
    )
}

/// 一帧的亮度统计（8-bit 口径，与用户读数同一量）。
struct Frame {
    /// 整帧 RGB 均值（0–255）。
    mean: f64,
    /// 单像素最大通道值。
    max: u8,
    /// 亮度 > 12.75/255 的像素数。
    lit: usize,
}

fn render_pixels(light: &str) -> Frame {
    let c = compile_v2(&dsl_src(light)).expect("探针 DSL 必须编译成功");
    let mut dev = RtBackend::new(16, 6);
    let d = render_movie(&c, &mut dev).expect("影片必须可渲染");
    let fb = &d.frames[0];
    let (mut sum, mut max, mut lit) = (0.0f64, 0u8, 0usize);
    let px: usize = fb.pixels.len() / 4;
    for p in fb.pixels.chunks_exact(4) {
        sum += (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
        max = max.max(p[0].max(p[1]).max(p[2]));
        if (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0 > 12.75 {
            lit += 1;
        }
    }
    Frame { mean: sum / px as f64, max, lit }
}

const DIR_12: &str = "light key { direction(0,1,0) color #ffffff intensity 12 }";

/// 2.4 m 见方（半边 1.2）的矩形面光，悬于球顶上方 1.4 m。
const RECT_24_12_CLOSE: &str =
    "light key { kind rect position(0,2.4,0) edge_u(1.2,0,0) edge_v(0,0,1.2) color #ffffff intensity 12 }";

/// 同参但灯更高（y=5）——远场、面板只占小立体角的形态。
const RECT_24_12_FAR: &str =
    "light key { kind rect position(0,5,0) edge_u(1.2,0,0) edge_v(0,0,1.2) color #ffffff intensity 12 }";

/// 同 intensity 的 rect 与方向光必须**同量级**（1/2.5 – 2.5 倍以内）。
///
/// 物理依据：`E_dir = I·π·cosθ_s`，`E_rect ≈ I·π·A·cosθ_s·cosθ_l/d²`。
/// 「2.4 m 见方、intensity 12、距球顶 1.4 m」处 `A/d² = 5.76/1.96 ≈ 2.9`，
/// 即面光比方向光**更亮**；修复前实测比值 0.27（面积少 4× 再叠近场衰减）。
#[test]
fn rect_and_directional_same_intensity_are_same_magnitude() {
    let d: Frame = render_pixels(DIR_12);
    let r: Frame = render_pixels(RECT_24_12_CLOSE);
    assert!(d.mean > 1.0, "方向光对照必须有效（实际 {}）", d.mean);
    let ratio: f64 = r.mean / d.mean;
    // 复现读数（`--nocapture`）：V3.1.2 修复前 6.156 / 22.621 = 0.272。
    println!(
        "[v312] rect@y2.4={:.3}/255  dir={:.3}/255  ratio={ratio:.3}",
        r.mean, d.mean
    );
    assert!(
        (0.4..=2.5).contains(&ratio),
        "同 intensity 的 rect 与方向光必须同量级：rect={:.3}/255 dir={:.3}/255 ratio={ratio:.3}",
        r.mean,
        d.mean
    );
}

// ---------------------------------------------------------------------------
// C2. 线性辐亮度口径的端到端（跳过 8-bit / tone-map 出口）
// ---------------------------------------------------------------------------

/// 一盏矩形灯：走 `translate_lights`（翻译边界），再进路径追踪。
fn rect_via_boundary(intensity: f32, half: f32, y: f32) -> Light {
    let mut v: Vec<Light> = translate_lights(&[prism_gpu::LightReq {
        direction: Vec3::new(0.0, -1.0, 0.0),
        color: Vec3::splat(1.0),
        intensity,
        kind: LightKindReq::Rect {
            center: Vec3::new(0.0, y, 0.0),
            edge_u: Vec3::new(half, 0.0, 0.0),
            edge_v: Vec3::new(0.0, 0.0, half),
        },
    }]);
    assert_eq!(v.len(), 1, "合法矩形灯必须被翻译为一盏");
    v.pop().expect("已判长度为 1")
}

/// 线性辐亮度口径的球面均值：`(球面平均辐亮度, 球面像素数)`。
///
/// 线性律必须在**线性空间**判：`RtBackend` 的 8-bit 出口经 filmic 压缩
/// （`x ↦ x/(1+x)`）与 clamp，会把 `×12` 的输入压成远小于 12 的读数——
/// 用 8-bit 判线性等于用错尺子。此处仍走完整路径追踪
/// （`integrator::render_pixel`），只跳过 8-bit 出口。
fn linear_sphere_mean(light: Light, bounces: u32) -> (f64, usize) {
    let mut scene: Scene = Scene::default();
    scene.spheres.push((
        Sphere { center: Vec3::splat(0.0), radius: 1.0 },
        MaterialKind::Lambert { albedo: Vec3::splat(0.8) },
    ));
    scene.lights.push(light);
    let cam = Camera::new(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::splat(0.0),
        Vec3::new(0.0, 1.0, 0.0),
        35.0,
        0.0,
        5.0,
        0.0,
        0.0,
    );
    let ctx = EvalCtx::new(0, 0, 0);
    let params = RenderParams::new(8, bounces);
    let res: u32 = 48;
    let (mut sum, mut n) = (0.0f64, 0usize);
    for y in 0..res {
        for x in 0..res {
            let px = prism_rt::integrator::render_pixel(&scene, &cam, &ctx, (x, y), (res, res), &params);
            let v: f64 = (px[0] as f64 + px[1] as f64 + px[2] as f64) / 3.0;
            if v > 0.0 {
                sum += v;
                n += 1;
            }
        }
    }
    (sum / n.max(1) as f64, n)
}

/// 端到端强度线性（线性辐亮度）：intensity ×12 / ×100 ⇒ 球面亮度逐倍线性。
///
/// 判据可以钉得很紧：样本流只依赖 `(种子, 像素, 样本号)`，与 `intensity`
/// 无关 ⇒ 三个变体走**完全相同**的样本路径，估计器对 `intensity` 是精确
/// 线性映射（容差取 1e-2 只是给 f32 累加留余量）。
#[test]
fn rect_intensity_is_linear_end_to_end() {
    let m = |i: f32| -> f64 { linear_sphere_mean(rect_via_boundary(i, 1.2, 5.0), 1).0 };
    let (a, b, c) = (m(1.0), m(12.0), m(100.0));
    assert!(a > 0.0, "intensity 1 必须有光（实际 {a}）");
    assert!(
        (b / a - 12.0).abs() < 0.12,
        "intensity 1→12 应 12 倍线性，实际 {:.4}×（{a:.6} → {b:.6}）",
        b / a
    );
    assert!(
        (c / a - 100.0).abs() < 1.0,
        "intensity 1→100 应 100 倍线性，实际 {:.4}×（{a:.6} → {c:.6}）",
        c / a
    );
}

/// 端到端面积线性（线性辐亮度）：半边 0.3 / 0.6 / 1.2 ⇒ 面积 ×4 ⇒ 亮度 ×4。
///
/// 面板置于 y=10（面板 ≪ 距离，远场），故 `E ∝ A` 可以紧判（容差 5%）。
#[test]
fn rect_area_is_linear_end_to_end() {
    let m = |half: f32| -> f64 { linear_sphere_mean(rect_via_boundary(12.0, half, 10.0), 1).0 };
    let (s, mid, l) = (m(0.15), m(0.3), m(0.6));
    assert!(s > 0.0, "0.15 半边（0.3 m 见方）必须有光（实际 {s}）");
    assert!(
        (mid / s - 4.0).abs() < 0.12,
        "面积 ×4（0.3 m → 0.6 m 见方）应亮度 ×4，实际 {:.4}×",
        mid / s
    );
    assert!(
        (l / mid - 4.0).abs() < 0.12,
        "面积再 ×4（0.6 m → 1.2 m 见方）应亮度 ×4，实际 {:.4}×",
        l / mid
    );
}

/// 端到端距离平方反比（线性辐亮度）：灯高 5 / 10 / 20 m，面板 0.5 半边。
#[test]
fn rect_distance_falls_off_inverse_square_end_to_end() {
    let m = |y: f32| -> f64 { linear_sphere_mean(rect_via_boundary(60.0, 0.5, y), 1).0 };
    let (a, b, c) = (m(5.0), m(10.0), m(20.0));
    assert!(a > 0.0);
    assert!(
        (b / a - 0.25).abs() < 0.02,
        "距离 ×2 应衰减 1/4，实际 {:.4}",
        b / a
    );
    assert!(
        (c / b - 0.25).abs() < 0.02,
        "距离再 ×2 应再衰减 1/4，实际 {:.4}",
        c / b
    );
}

/// 双面发光：面板上方与下方的对称着色点收到**相同**辐照度。
///
/// 单面发光时下方恒为 0；比值 = 1 证明 `sample_nee` 的 `|cosθ_l|` 双面约定
/// 与 [`Light::rect_power`] 的 `P = 2πLA` 是同一件事（两面各发一份功率）。
#[test]
fn rect_emits_from_both_faces() {
    let light: Light = rect_light(Vec3::new(0.0, 3.0, 0.0), 0.5, 12.0); // 1 m 见方
    let above: f64 = nee_irradiance(
        &light,
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        4096,
    );
    let below: f64 = nee_irradiance(
        &light,
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(0.0, -1.0, 0.0),
        4096,
    );
    assert!(above > 0.0 && below > 0.0, "双面都必须发光：above={above} below={below}");
    assert!(
        (above / below - 1.0).abs() < 1e-4,
        "对称点辐照度必须相等（双面同值）：{above} vs {below}"
    );
}

/// 受光面积判据：面光的受光像素数必须接近方向光（**不是「一条边」**）。
///
/// 方向光（δ，全半球受光）的受光像素数是「球面全覆盖」的实测上界；
/// 面光只被面板可见的那部分球面受光，故比值 < 1，但「球顶一条边」只有 0.2–0.3。
#[test]
fn rect_lights_the_sphere_not_just_a_rim() {
    let d: Frame = render_pixels(DIR_12);
    let r: Frame = render_pixels(RECT_24_12_FAR);
    let cover: f64 = r.lit as f64 / d.lit as f64;
    // 复现读数（`--nocapture`）：V3.1.2 修复前 252/525 = 0.480、峰值 95/255。
    println!(
        "[v312] rect@y5 受光 {}/{} = {cover:.3}  峰值 {}/255",
        r.lit, d.lit, r.max
    );
    assert!(
        d.lit > 200,
        "方向光对照的受光像素过少（{}），判据失效",
        d.lit
    );
    assert!(
        cover > 0.6,
        "面光受光面积只有方向光的 {cover:.3}（{} / {} 像素）——「一条亮边」形态未消除",
        r.lit,
        d.lit
    );
    // 同时球面最亮像素必须进入中高亮度区（不是一层灰边）。
    assert!(
        r.max > 120,
        "面光的球面峰值只有 {}/255，说明能量仍被压到暗端",
        r.max
    );
}
