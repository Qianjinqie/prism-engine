//! 诊断探针：矩形面光（`Light::Rect`）的**口径与采样权重**定量对照。
//!
//! 这不是判据（判据在 `tests/qa_v312_rect_area_light.rs`），只是把数字打出来：
//! 修复前后各跑一次，就能逐项看到「面积口径少 4×」如何变成用户看到的暗帧。
//!
//! ```text
//! cargo run -p prism-render --example rect_light_probe --release
//! ```
//!
//! 输出三段：
//! 1. **判据指标**——pdf 口径、NEE 估计器 vs 解析求积、rect vs 方向光、受光覆盖率；
//! 2. **对照矩阵**——灯型 / 强度 / 面积 / 距离 / 单双面，逐组只改一个变量；
//! 3. **DSL 可表达性**——`size` 字段是否被接受、`w2d_showcase` 第 10 帧用哪类灯。

use prism_core::EvalCtx;
use prism_dsl::compile_v2;
use prism_math::Vec3;
use prism_render::movie::render_movie;
use prism_render::rt_backend::{translate_lights, RtBackend};
use prism_rt::camera::Camera;
use prism_rt::integrator::{Light, MaterialKind, RenderParams, Scene, Sphere};
use prism_rt::light::{rect_area, sample_nee};

const PI: f32 = std::f32::consts::PI;

// ---------------------------------------------------------------------------
// 灯与统计
// ---------------------------------------------------------------------------

fn rect_light(center: Vec3, half: f32, intensity: f32) -> Light {
    Light::Rect {
        center,
        edge_u: Vec3::new(half, 0.0, 0.0),
        edge_v: Vec3::new(0.0, 0.0, half),
        radiance: Vec3::splat(intensity * PI),
    }
}

fn dir_light(intensity: f32) -> Light {
    Light::Directional {
        direction: Vec3::new(0.0, 1.0, 0.0),
        radiance: Vec3::splat(intensity * PI),
        cos_theta_max: 1.0,
    }
}

/// 线性辐亮度口径的球面均值（完整路径追踪，跳过 8-bit / tone map 出口）。
fn linear_sphere(light: Light) -> (f64, usize) {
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
    let params = RenderParams::new(8, 1);
    let res: u32 = 48;
    let (mut sum, mut n) = (0.0f64, 0usize);
    for y in 0..res {
        for x in 0..res {
            let px =
                prism_rt::integrator::render_pixel(&scene, &cam, &ctx, (x, y), (res, res), &params);
            let v = (px[0] as f64 + px[1] as f64 + px[2] as f64) / 3.0;
            if v > 0.0 {
                sum += v;
                n += 1;
            }
        }
    }
    (sum / n.max(1) as f64, n)
}

/// 8-bit 产品链路（DSL → `render_movie` → `RtBackend`）的整帧统计。
struct Frame {
    mean: f64,
    max: u8,
    lit: usize,
}

fn dsl_src(light: &str) -> String {
    format!(
        "// prism-dsl 1\nmovie \"probe\" {{ duration 0.5s fps 2 resolution 96x96 }}\n\
         theme {{ teal-orange contrast 1.08 filmic }}\n\
         scene \"s\" {{\n  stage3d {{\n\
             camera main {{ orbit {{ center 0,0,0 radius 5 }} fov 40 }}\n\
             sdf ball {{ kind sphere radius 1 }}\n\
             material hero {{ albedo #cccccc roughness 0.8 metalness 0 }}\n\
             {light}\n  }}\n}}\n"
    )
}

/// 同一份 DSL 走 `--fast` 档（`CpuRefBackend`，Lambert 单弹射 + 伪造 0.08 平光）。
fn render_frame_fast(light: &str) -> Frame {
    let c = compile_v2(&dsl_src(light)).expect("探针 DSL 必须编译");
    let mut dev = prism_gpu::CpuRefBackend;
    let d = render_movie(&c, &mut dev).expect("必须可渲染");
    stats(&d.frames[0])
}

fn stats(fb: &prism_gpu::Framebuffer) -> Frame {
    let (mut sum, mut max, mut lit) = (0.0f64, 0u8, 0usize);
    let px = fb.pixels.len() / 4;
    for p in fb.pixels.chunks_exact(4) {
        sum += (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
        max = max.max(p[0].max(p[1]).max(p[2]));
        if (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0 > 12.75 {
            lit += 1;
        }
    }
    Frame { mean: sum / px as f64, max, lit }
}

fn render_frame(light: &str) -> Frame {
    let c = compile_v2(&dsl_src(light)).expect("探针 DSL 必须编译");
    let mut dev = RtBackend::new(16, 6);
    let d = render_movie(&c, &mut dev).expect("必须可渲染");
    stats(&d.frames[0])
}

// ---------------------------------------------------------------------------
// ① 判据指标
// ---------------------------------------------------------------------------

fn nee_irradiance(light: &Light, p: Vec3, n: Vec3) -> f64 {
    let side: u32 = 64;
    let mut acc = 0.0f64;
    for k in 0..side * side {
        let u1 = ((k % side) as f32 + 0.5) / side as f32;
        let u2 = ((k / side) as f32 + 0.5) / side as f32;
        if let Some(s) = sample_nee(light, p, u1, u2) {
            let cos_s = n.dot(&s.wi).max(0.0) as f64;
            let l = (s.radiance.x as f64 + s.radiance.y as f64 + s.radiance.z as f64) / 3.0;
            acc += l * cos_s / s.pdf_w as f64;
        }
    }
    acc / (side * side) as f64
}

/// 按「半边」语义对 ±eu × ±ev 求积：`E = ∫ L·cosθ_s·cosθ_l/d² dA`。
fn quadrature(center: Vec3, eu: Vec3, ev: Vec3, radiance: f64, p: Vec3, n: Vec3) -> f64 {
    let normal = eu.cross(&ev).normalize();
    let area = 4.0 * eu.cross(&ev).length() as f64;
    let m: i32 = 256;
    let da = area / (m * m) as f64;
    let mut acc = 0.0;
    for i in 0..m {
        for j in 0..m {
            let a = ((i as f32 + 0.5) / m as f32) * 2.0 - 1.0;
            let b = ((j as f32 + 0.5) / m as f32) * 2.0 - 1.0;
            let q = center + eu * a + ev * b;
            let to = q - p;
            let d2 = to.dot(&to);
            if d2 <= 1e-12 {
                continue;
            }
            let d = d2.sqrt();
            let w = to * (1.0 / d);
            let cos_s = n.dot(&w);
            if cos_s <= 0.0 {
                continue;
            }
            acc += radiance * cos_s as f64 * w.dot(&normal).abs() as f64 / d2 as f64 * da;
        }
    }
    acc
}

fn criteria() {
    println!("================ ① 判据指标 ================");
    // (a) pdf 口径分裂
    let l = rect_light(Vec3::new(0.0, 3.0, 0.0), 1.2, 12.0);
    let area = rect_area(Vec3::new(1.2, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.2));
    let s = sample_nee(&l, Vec3::new(0.0, 1.0, 0.0), 0.37, 0.81).expect("有样本");
    let cos_l = s.wi.dot(&Vec3::new(0.0, 1.0, 0.0)).abs();
    let implied = s.pdf_w * cos_l / (s.dist * s.dist);
    println!(
        "(a) 面积口径   A=4|eu×ev|={area:.4}  1/A={:.5}  pdf_w·cos/d²={implied:.5}  比={:.3}",
        1.0 / area,
        implied * area
    );

    // (b) NEE 估计器 vs 解析求积（近场 2.4 m 面板，球顶着色点）
    for (name, half, y) in [("y=2.4 近场", 1.2f32, 2.4f32), ("y=5 中场", 1.2, 5.0), ("y=20 远场", 1.2, 20.0)] {
        let light = rect_light(Vec3::new(0.0, y, 0.0), half, 12.0);
        let p = Vec3::new(0.0, 1.0, 0.0);
        let n = Vec3::new(0.0, 1.0, 0.0);
        let mc = nee_irradiance(&light, p, n);
        let quad = quadrature(
            Vec3::new(0.0, y, 0.0),
            Vec3::new(half, 0.0, 0.0),
            Vec3::new(0.0, 0.0, half),
            12.0 * PI as f64,
            p,
            n,
        );
        println!("(b) NEE vs 求积 {name:<10} mc={mc:8.4}  quad={quad:8.4}  ratio={:.4}", mc / quad);
    }

    // (c) rect vs 同 intensity 方向光（8-bit 产品链路）
    let d = render_frame("light key { direction(0,1,0) color #ffffff intensity 12 }");
    let r = render_frame(
        "light key { kind rect position(0,2.4,0) edge_u(1.2,0,0) edge_v(0,0,1.2) color #ffffff intensity 12 }",
    );
    let r_far = render_frame(
        "light key { kind rect position(0,5,0) edge_u(1.2,0,0) edge_v(0,0,1.2) color #ffffff intensity 12 }",
    );
    println!(
        "(c) rect vs 方向光（i=12, 8-bit 整帧均值）dir={:.3}  rect@y2.4={:.3} (ratio {:.3})  rect@y5={:.3} (ratio {:.3})",
        d.mean,
        r.mean,
        r.mean / d.mean,
        r_far.mean,
        r_far.mean / d.mean
    );
    println!(
        "(d) 受光覆盖率（lit px / 方向光 lit px）rect@y5={}/{} = {:.3}；峰值 {}/255",
        r_far.lit,
        d.lit,
        r_far.lit as f64 / d.lit as f64,
        r_far.max
    );

    // (e) `--fast` 档：不消费 `prism_rt::Light`，故本修复改不动它；
    //     它的面光模型是 `area/(d²+area)` 衰减（`prism_gpu::resolve_cpu_light`），
    //     面积口径本来就是 4|eu×ev|。列出来只为解释"三档观感一致"里
    //     `--fast` 那一档的形态来自几何（小面板 ⇒ 球顶一片亮），不是 4× 缺陷。
    let fd = render_frame_fast("light key { direction(0,1,0) color #ffffff intensity 12 }");
    let fr = render_frame_fast(
        "light key { kind rect position(0,2.4,0) edge_u(1.2,0,0) edge_v(0,0,1.2) color #ffffff intensity 12 }",
    );
    println!(
        "(e) --fast 档（不受本修复影响）dir={:.3}  rect@y2.4={:.3} (ratio {:.3})  lit {}/{}",
        fd.mean,
        fr.mean,
        fr.mean / fd.mean,
        fr.lit,
        fd.lit
    );
}

// ---------------------------------------------------------------------------
// ② 对照矩阵
// ---------------------------------------------------------------------------

fn matrix() {
    println!("================ ② 对照矩阵（球 r=1 albedo 0.8，线性辐亮度）================");
    let row = |name: &str, light: Light| {
        let (lin, n) = linear_sphere(light);
        println!("{name:<32} sphere_lin={lin:10.5}  px={n}");
    };
    println!("-- 1. 灯型（intensity 12）--");
    row("directional i=12", dir_light(12.0));
    row("rect 2.4m i=12 @y=2.4", rect_light(Vec3::new(0.0, 2.4, 0.0), 1.2, 12.0));
    row("rect 2.4m i=12 @y=5", rect_light(Vec3::new(0.0, 5.0, 0.0), 1.2, 12.0));

    println!("-- 2. 强度线性（rect 2.4m @y=5）--");
    for i in [1.0f32, 12.0, 100.0] {
        row(&format!("rect i={i}"), rect_light(Vec3::new(0.0, 5.0, 0.0), 1.2, i));
    }

    println!("-- 3a. 面积（用户矩阵口径：边长 0.24 / 2.4 / 24 m，@y=5，i=12）--");
    for side in [0.24f32, 2.4, 24.0] {
        row(
            &format!("rect 边长 {side} m"),
            rect_light(Vec3::new(0.0, 5.0, 0.0), side * 0.5, 12.0),
        );
    }
    println!("   ↑ 24 m 面板在 5 m 处已把球包住（近场），平板近似失效，故次线性是几何真值而不是缺陷");
    println!("-- 3b. 面积（远场 regime：边长 0.1 / 0.2 / 0.4 m，@y=10）--");
    for side in [0.1f32, 0.2, 0.4] {
        row(
            &format!("rect 边长 {side} m"),
            rect_light(Vec3::new(0.0, 10.0, 0.0), side * 0.5, 12.0),
        );
    }

    println!("-- 4a. 距离（2.4 m 面板 i=12，y=5/10/20）--");
    for y in [5.0f32, 10.0, 20.0] {
        row(&format!("rect 2.4m y={y}"), rect_light(Vec3::new(0.0, y, 0.0), 1.2, 12.0));
    }
    println!("-- 4b. 距离（远场 regime：0.5 m 面板 i=60，y=10/20/40）--");
    for y in [10.0f32, 20.0, 40.0] {
        row(&format!("rect 0.5m y={y}"), rect_light(Vec3::new(0.0, y, 0.0), 0.25, 60.0));
    }

    println!("-- 5. 单/双面（rect 1m 面板 @y=3，上下对称点）--");
    let l = rect_light(Vec3::new(0.0, 3.0, 0.0), 0.5, 12.0);
    let above = nee_irradiance(&l, Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    let below = nee_irradiance(&l, Vec3::new(0.0, 4.0, 0.0), Vec3::new(0.0, -1.0, 0.0));
    println!(
        "   E(面板上方 p=(0,2,0)) = {above:.5}   E(面板下方 p=(0,4,0)) = {below:.5}   比 = {:.5}",
        above / below
    );
    println!("   （单面发光会让下方为 0；比 = 1 ⇒ 双面同值发光）");
}

// ---------------------------------------------------------------------------
// ③ DSL 可表达性 + w2d 第 10 帧
// ---------------------------------------------------------------------------

fn dsl_checks() {
    println!("================ ③ DSL 可表达性 / w2d 第 10 帧 ================");
    match compile_v2(&dsl_src(
        "light key { kind rect position(0,2.4,0) size 2.4 color #ffffff intensity 12 }",
    )) {
        Ok(_) => println!("size 字段：被接受（与预期不符）"),
        Err(e) => println!("size 字段：被拒 → {}", e.message.lines().next().unwrap_or("")),
    }
    let text = std::fs::read_to_string("examples/w2d_showcase.prism").expect("读 w2d_showcase");
    println!("w2d_showcase 含 rect 灯：{}", text.contains("kind rect"));
    let c = compile_v2(&text).expect("w2d 应编译");
    let mut dev = RtBackend::new(16, 6);
    let d = render_movie(&c, &mut dev).expect("w2d 应可渲染");
    for (i, f) in d.frames.iter().enumerate() {
        if i == 9 {
            let px = f.pixels.len() / 4;
            let mut sum = 0.0f64;
            let mut max = 0u8;
            let mut lit = 0usize;
            for p in f.pixels.chunks_exact(4) {
                sum += (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0;
                max = max.max(p[0].max(p[1]).max(p[2]));
                if (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0 > 12.75 {
                    lit += 1;
                }
            }
            println!(
                "frame 9（第 10 帧）: mean={:.3}/255 max={max}/255 lit={lit}/{px}",
                sum / px as f64
            );
        }
    }
}

fn main() {
    criteria();
    matrix();
    dsl_checks();
    let _ = translate_lights(&[]);
}
