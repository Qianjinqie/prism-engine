//! E* 完备化关系测试：只测「换参数画面必须变」与结构不变量，不测审美。
//!
//! 这些测试证明：10 原语可用、可嵌套；场出口、声明表路由、组/视口骨架
//! 真正接到出片帧循环；39 个老变体的排序/时间语义由声明表逐位承载。

use prism_author::blocks::{
    bar_chart, beat_pulse, board_grid, coordinate_system, function_plot, gauge_dial,
    geometry_circle, gradient, icosphere_wire, lattice_dots, lambert_sphere, marching_contour,
    orbit_light, rhythm_bars, scale_ruler,
};
use prism_author::compose::{GroupTrack, Viewport};
use prism_author::field::{Field, FieldCtx, FieldTrack, Scalar, Rgb};
use prism_author::render::render_rgba_frames_each;
use prism_author::spec::{Background, BlendMode, ClipSpec, TimeRef, Track, FormulaTrack};
use prism_author::{film, registry};

const W: u32 = 48;
const H: u32 = 32;

fn spec_of(track: Track) -> ClipSpec {
    ClipSpec {
        width: W,
        height: H,
        fps: 8,
        duration: 1.0,
        background: Background::Gradient {
            top: [0.02, 0.02, 0.03],
            bottom: [0.01, 0.01, 0.02],
        },
        jpeg_quality: 80,
        tracks: vec![track],
    }
}

fn frames(track: Track) -> Vec<Vec<u8>> {
    let spec = spec_of(track);
    let mut out = Vec::new();
    render_rgba_frames_each(&spec, |f| out.push(f.to_vec()));
    out
}

fn ctx() -> FieldCtx<'static> {
    FieldCtx {
        time: 0.5,
        frame: 4,
        fps: 8,
        seed: 1,
        canvas: [W as f32, H as f32],
        resolution: [W, H],
        viewport: [0.0, 0.0, W as f32, H as f32],
        start_at: 0.0,
        duration: 1.0,
        rank: 39,
        params: &[],
    }
}

fn field_track(field: Field) -> Track {
    Track::Field(FieldTrack::new(field))
}

// ---- 原语 / 组合子 ----

#[test]
fn ten_primitives_evaluate_to_expected_values() {
    let c = ctx();
    assert_eq!(Scalar::constant(0.25).eval(0.0, 0.0, 0.0), 0.25);
    assert_eq!(Scalar::T.eval(0.5, 2.0, 3.0), 0.5);
    assert_eq!(Scalar::X.eval(0.5, 2.0, 3.0), 2.0);
    assert_eq!(Scalar::Y.eval(0.5, 2.0, 3.0), 3.0);
    assert_eq!(Scalar::add(Scalar::constant(1.0), Scalar::constant(2.0)).eval(0.0, 0.0, 0.0), 3.0);
    assert_eq!(Scalar::mul(Scalar::constant(2.0), Scalar::constant(3.0)).eval(0.0, 0.0, 0.0), 6.0);
    assert_eq!(Scalar::scale(3.0, Scalar::constant(2.0)).eval(0.0, 0.0, 0.0), 6.0);
    assert_eq!(Scalar::hinge(Scalar::constant(-2.0)).eval(0.0, 0.0, 0.0), 0.0);
    assert_eq!(Scalar::clamp01(Scalar::constant(2.0)).eval(0.0, 0.0, 0.0), 1.0);
    let rgb: Rgb = Field::rgb(Scalar::T, Scalar::X, Scalar::Y).eval(0.5, 2.0, 3.0, &c);
    assert_eq!(rgb, [0.5, 1.0, 1.0]);
}

#[test]
fn ring_primitives_are_not_truncated_and_nest() {
    // add/mul/scale 不截断：8 > 1 仍保留，可再入下一层。
    let deep = Scalar::add(
        Scalar::mul(Scalar::constant(4.0), Scalar::constant(2.0)),
        Scalar::scale(3.0, Scalar::constant(-1.0)),
    );
    assert_eq!(deep.eval(0.0, 0.0, 0.0), 5.0);
    let nested = Scalar::hinge(Scalar::mul(deep, Scalar::T));
    assert_eq!(nested.eval(2.0, 0.0, 0.0), 10.0);
    assert_eq!(nested.eval(-1.0, 0.0, 0.0), 0.0);
}

#[test]
fn func_phi_primitive_is_reachable() {
    let f = Field::func_phi(|t, x, _y| [t * 0.1, x * 0.01, 0.5]);
    let c = ctx();
    let px = f.eval(1.0, 10.0, 0.0, &c);
    for (a, b) in px.iter().zip([0.1_f32, 0.1, 0.5].iter()) {
        assert!((a - b).abs() < 1e-6, "func_phi 求值应等于程序定义: {px:?}");
    }
}

#[test]
fn func_phi_changes_pixels() {
    let slow = Field::func_phi(|t, _x, _y| [t, 0.0, 0.0]);
    let fast = Field::func_phi(|t, _x, _y| [t * 4.0, 0.0, 0.0]);
    assert_ne!(frames(field_track(slow)), frames(field_track(fast)), "换通用求值程序画面必须变");
}

// ---- 关系测试：换参数画面变 ----

#[test]
fn const_field_color_changes_pixels() {
    let a = frames(field_track(Field::constant(0.1, 0.1, 0.1)));
    let b = frames(field_track(Field::constant(0.9, 0.1, 0.1)));
    assert_ne!(a, b, "改常量场颜色画面必须变");
}

#[test]
fn coordinate_fields_change_across_space_and_time() {
    let f = Field::rgb(Scalar::T, Scalar::X, Scalar::Y);
    let fs = frames(field_track(f));
    assert_ne!(fs[0], fs[6], "时间场 T 必须让不同帧不同");
    let a = fs[0].chunks_exact(4).next().unwrap();
    let b = fs[0].chunks_exact(4).nth((W - 1) as usize).unwrap();
    assert_ne!(a, b, "空间场 X 必须让同一行左右像素不同");
}

#[test]
fn scale_parameter_changes_pixels() {
    let weak = Field::rgb(Scalar::scale(0.2, Scalar::X), Scalar::T, Scalar::constant(0.0));
    let strong = Field::rgb(Scalar::scale(0.8, Scalar::X), Scalar::T, Scalar::constant(0.0));
    assert_ne!(frames(field_track(weak)), frames(field_track(strong)), "换 scale 系数画面必须变");
}

#[test]
fn nesting_depth_changes_pixels() {
    let flat = Field::rgb(Scalar::X, Scalar::Y, Scalar::constant(0.0));
    let nested = Field::rgb(
        Scalar::add(Scalar::mul(Scalar::X, Scalar::X), Scalar::constant(0.01)),
        Scalar::Y,
        Scalar::constant(0.0),
    );
    assert_ne!(frames(field_track(flat)), frames(field_track(nested)), "嵌套与平坦表达式画面必须不同");
}

#[test]
fn field_start_time_changes_visibility() {
    let mk = |at: f32| {
        let mut t = FieldTrack::new(Field::constant(1.0, 0.0, 0.0));
        t.at = at;
        t.in_sec = 0.25;
        Track::Field(t)
    };
    assert_ne!(frames(mk(0.0)), frames(mk(0.6)), "换起始时刻画面必须变");
}

#[test]
fn field_blend_mode_changes_pixels() {
    let mk = |blend: BlendMode| {
        let mut t = FieldTrack::new(Field::constant(0.6, 0.0, 0.0));
        t.blend = blend;
        Track::Field(t)
    };
    assert_ne!(frames(mk(BlendMode::Normal)), frames(mk(BlendMode::Add)), "换混合模式画面必须变");
}

#[test]
fn affine_warp_changes_pixels() {
    let plain = Field::rgb(Scalar::X, Scalar::Y, Scalar::constant(0.0));
    let warped = Field::warp(
        plain.clone(),
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [0.0, 12.0, 0.0],
    );
    assert_ne!(frames(field_track(plain)), frames(field_track(warped)), "换 warp 平移画面必须变");
}

#[test]
fn over_combinator_changes_pixels() {
    let base = Field::constant(0.2, 0.2, 0.2);
    let a = Field::over(base.clone(), Field::constant(1.0, 0.0, 0.0), Scalar::constant(0.2));
    let b = Field::over(base, Field::constant(1.0, 0.0, 0.0), Scalar::constant(0.8));
    assert_ne!(frames(field_track(a)), frames(field_track(b)), "换 alpha 画面必须变");
}

// ---- 合成 / 视口骨架 ----

#[test]
fn group_viewport_position_changes_pixels() {
    let mk = |x: f32| {
        let field = field_track(Field::constant(1.0, 0.0, 0.0));
        let mut g = GroupTrack::new();
        g.viewport = Viewport::from_box_rect([x, 0.0, 16.0, H as f32]);
        g.children = vec![field];
        Track::Group(g)
    };
    assert_ne!(frames(mk(0.0)), frames(mk(24.0)), "换组视口位置画面必须变");
}

#[test]
fn nested_group_composition_is_visible() {
    let inner = {
        let mut g = GroupTrack::new();
        g.viewport = Viewport::from_box_rect([0.0, 0.0, 12.0, 12.0]);
        g.children = vec![field_track(Field::constant(0.0, 1.0, 0.0))];
        Track::Group(g)
    };
    let mut outer = GroupTrack::new();
    outer.viewport = Viewport::from_box_rect([8.0, 4.0, 24.0, 24.0]);
    outer.children = vec![field_track(Field::constant(1.0, 0.0, 0.0)), inner];
    let composed = frames(Track::Group(outer));
    let empty = frames(Track::Group(GroupTrack::new()));
    assert_ne!(composed, empty, "嵌套组必须在画面上留下像素");
}

#[test]
fn group_opacity_changes_pixels() {
    let mk = |opacity: f32| {
        let mut g = GroupTrack::new();
        g.opacity = opacity;
        g.viewport = Viewport::from_box_rect([0.0, 0.0, 24.0, 16.0]);
        g.children = vec![field_track(Field::constant(1.0, 1.0, 0.0))];
        Track::Group(g)
    };
    assert_ne!(frames(mk(0.2)), frames(mk(1.0)), "换组不透明度画面必须变");
}

// ---- 内容积木：每类至少一项参数敏感性 ----

#[test]
fn math_blocks_change_with_parameters() {
    assert_ne!(
        frames(coordinate_system(W as f32, H as f32, 3, [1.0; 3])),
        frames(coordinate_system(W as f32, H as f32, 6, [1.0; 3])),
        "坐标系网格数必须影响画面"
    );
    assert_ne!(
        frames(function_plot(W as f32, H as f32, 1.0, 0.2, 0.0, [1.0; 3])),
        frames(function_plot(W as f32, H as f32, 3.0, 0.2, 0.0, [1.0; 3])),
        "函数周期必须影响画面"
    );
    assert_ne!(
        frames(geometry_circle(W as f32, H as f32, 0.5, 0.5, 0.15, [1.0; 3])),
        frames(geometry_circle(W as f32, H as f32, 0.5, 0.5, 0.35, [1.0; 3])),
        "几何半径必须影响画面"
    );
}

#[test]
fn emotion_blocks_change_with_parameters() {
    assert_ne!(
        frames(gradient(0.0, [1.0, 0.0, 0.0], [0.0; 3], W as f32, H as f32)),
        frames(gradient(0.0, [0.0, 1.0, 0.0], [0.0; 3], W as f32, H as f32)),
        "渐变顶色必须影响画面"
    );
    assert_ne!(
        frames(beat_pulse(60.0, W as f32, H as f32, [1.0; 3])),
        frames(beat_pulse(180.0, W as f32, H as f32, [1.0; 3])),
        "bpm 必须影响画面"
    );
    assert_ne!(
        frames(vignette_blk(0.1)), frames(vignette_blk(0.9)),
        "暗角强度必须影响画面"
    );
}

fn vignette_blk(strength: f32) -> Track {
    prism_author::blocks::vignette(W as f32, H as f32, strength)
}

#[test]
fn block3d_blocks_change_with_parameters() {
    assert_ne!(
        frames(lambert_sphere(W as f32, H as f32, 0.2, [0.7, 0.0, 0.0], [1.0; 3])),
        frames(lambert_sphere(W as f32, H as f32, 0.2, [0.0, 0.0, 0.7], [1.0; 3])),
        "光照方向必须影响画面"
    );
    assert_ne!(
        frames(orbit_light(W as f32, H as f32, 0.5, [1.0; 3])),
        frames(orbit_light(W as f32, H as f32, 2.0, [1.0; 3])),
        "环绕速度必须影响画面"
    );
    assert_ne!(
        frames(board_grid(W as f32, H as f32, 0.2, [1.0; 3])),
        frames(board_grid(W as f32, H as f32, 0.9, [1.0; 3])),
        "透视深度必须影响画面"
    );
}

#[test]
fn dataviz_blocks_change_with_parameters() {
    assert_ne!(
        frames(bar_chart(W as f32, H as f32, &[0.2, 0.8], 0.1, [1.0; 3])),
        frames(bar_chart(W as f32, H as f32, &[0.8, 0.2], 0.1, [1.0; 3])),
        "柱高数组必须影响画面"
    );
    assert_ne!(
        frames(scale_ruler(W as f32, H as f32, 3, [1.0; 3])),
        frames(scale_ruler(W as f32, H as f32, 7, [1.0; 3])),
        "刻度数必须影响画面"
    );
    assert_ne!(
        frames(gauge_dial(W as f32, H as f32, 0.1, 0.2, [1.0; 3])),
        frames(gauge_dial(W as f32, H as f32, 0.9, 0.2, [1.0; 3])),
        "仪表值必须影响画面"
    );
}

#[test]
fn motion_blocks_change_with_parameters() {
    assert_ne!(
        frames(marching_contour(W as f32, H as f32, 2.0, 0.2, [1.0; 3])),
        frames(marching_contour(W as f32, H as f32, 2.0, 0.8, [1.0; 3])),
        "等值面阈值必须影响画面"
    );
    assert_ne!(
        frames(lattice_dots(W as f32, H as f32, 3, [1.0; 3])),
        frames(lattice_dots(W as f32, H as f32, 7, [1.0; 3])),
        "点阵间距必须影响画面"
    );
    assert_ne!(
        frames(rhythm_bars(W as f32, H as f32, 60.0, 4, [1.0; 3])),
        frames(rhythm_bars(W as f32, H as f32, 180.0, 4, [1.0; 3])),
        "节奏条 BPM 必须影响画面"
    );
    assert_ne!(
        frames(icosphere_wire(W as f32, H as f32, 0.15, 1.0, [1.0; 3])),
        frames(icosphere_wire(W as f32, H as f32, 0.35, 1.0, [1.0; 3])),
        "线框球半径必须影响画面"
    );
}

// ---- 声明表：39 老变体的排序 / 时间语义逐位保持 ----

#[test]
fn declaration_table_sort_order_is_stable() {
    // 同 at 的轨按声明表 rank 排序（老 rank 0/1/2 逐位保持）。
    let mk_static = || Track::Static(prism_author::StaticText {
        content: "A".into(), font: prism_author::FontKind::Regular, size: 10.0,
        color: [1.0; 4], at: 0.0, in_sec: 0.0, letter_spacing: 0.0, y: 4.0,
        out_sec: 0.0, out_at: None, center_x: None,
    });
    let mk_kinetic = || Track::Kinetic(prism_author::KineticText {
        content: "B".into(), font: prism_author::FontKind::Regular, size: 10.0,
        color: [1.0; 4], at: 0.0, stagger: 0.0, per_char: 0.1, scale_from: 1.0,
        rise_px: 0.0, easing: prism_author::EasingKind::Linear, y: 4.0,
        in_sec: 0.0, out_sec: 0.0, out_at: None, center_x: None,
    });
    let mk_accent = || Track::Accent(prism_author::AccentLine {
        center_x: 10.0, y: 4.0, w: 4.0, h: 1.0, color: [1.0; 4],
        at: 0.0, in_sec: 0.0, out_sec: 0.0, out_at: None,
    });
    let shot = film::Shot {
        id: "S".into(), chapter: "章".into(), caption: None, duration: 1.0,
        tracks: vec![mk_accent(), mk_kinetic(), mk_static()],
        subtitles: vec![], camera: prism_author::CameraMove::None,
        grid: film::ComposeGrid::default(),
    };
    let clip = shot.to_clip(&film::TitleCardStyle::default(), 64, 32, 8);
    // 小标题 Static 与 Accent 也会加入，取前三个主体轨的 rank 顺序。
    let ranks: Vec<u8> = clip.tracks.iter().take(3).map(registry::track_type_rank).collect();
    assert_eq!(ranks, vec![0, 1, 2], "同 at 必须按声明表 rank 0/1/2 稳定排序");
}

#[test]
fn declaration_table_time_matches_resolve_times() {
    let mut tr = Track::Formula(FormulaTrack {
        atoms: vec![],
        x: 0.0,
        baseline_y: 0.0,
        reveal_sec: 0.0,
        rewrites: vec![],
        at: TimeRef::CaptionAt { shot: 0, index: 0 },
        in_sec: 0.0,
        out_sec: 0.0,
        out_at: None,
    });
    tr.resolve_times(&[vec![(2.0, 3.0)]]);
    let at = registry::track_at(&tr);
    assert!((at - 2.0).abs() < 1e-6, "声明表起始秒必须取自解析后的同一时间轴: {at}");
    let f = FieldTrack::new(Field::constant(0.0, 0.0, 0.0));
    assert_eq!(registry::track_meta(&Track::Field(f)).rank, 39);
}

/// 场层必须能从本帧共享参数快照读到任意 u32 id（能力 C 讲画共轴）。
/// id=700 > 旧硬编码上限 256：换参数值画面必须变。
#[test]
fn field_reads_param_id_above_255_via_shared_snapshot() {
    use std::sync::Arc;
    use prism_mathviz::eval::{ParamSource, ParamValue};
    use prism_mathviz::param::{ParamTrack, ParamSpec};

    const ID: u32 = 700;
    let render = |value: f64| {
        let param = ParamTrack::new().with_param(ParamSpec::new(
            ID, "k", ParamSource::Const(ParamValue::Scalar(value)),
        ));
        let field = Field::Func(Arc::new(move |ctx, _t, _x, _y| {
            let k = ctx.param(ID).unwrap_or(0.0) as f32;
            [k, 0.0, 0.0]
        }));
        let spec = ClipSpec {
            width: W,
            height: H,
            fps: 8,
            duration: 0.25,
            background: Background::Gradient { top: [0.0; 3], bottom: [0.0; 3] },
            jpeg_quality: 80,
            tracks: vec![Track::Param(param), Track::Field(FieldTrack::new(field))],
        };
        let mut out = Vec::new();
        render_rgba_frames_each(&spec, |f| out.extend_from_slice(f));
        out
    };
    assert_ne!(
        render(0.1), render(0.9),
        "场须从共享快照读到 id>255 的标量参数，换值画面必须变"
    );
}

/// 组内有状态粒子 sim 必须逐帧演化，不能每帧从初始态重建导致动画冻结。
#[test]
fn group_particle_animation_evolves_across_frames() {
    use prism_author::spec::{EmitterParams, ParticleFieldTrack, ParticleForce};
    let pf = ParticleFieldTrack {
        emitter: EmitterParams {
            seed: 5, rate: 80.0, speed: 2.0, lifetime: 5.0, ..Default::default()
        },
        force: ParticleForce::None,
        box_rect: [0.0, 0.0, W as f32, H as f32],
        trail_sec: 0.0,
        color: [1.0, 0.0, 0.0, 1.0],
        capacity: 512,
        at: 0.0.into(),
    };
    let mut g = GroupTrack::full(W, H);
    g.children = vec![Track::ParticleField(pf)];
    let spec = ClipSpec {
        width: W,
        height: H,
        fps: 12,
        duration: 1.0,
        background: Background::Gradient { top: [0.0; 3], bottom: [0.0; 3] },
        jpeg_quality: 80,
        tracks: vec![Track::Group(g)],
    };
    let mut frames_seen: Vec<Vec<u8>> = Vec::new();
    render_rgba_frames_each(&spec, |f| frames_seen.push(f.to_vec()));
    assert!(frames_seen.len() > 2, "须渲染多帧");
    // 任一相邻两帧不得完全相同：粒子动画若冻结在首帧，此断言必失败。
    assert!(
        frames_seen.windows(2).all(|w| w[0] != w[1]),
        "组内粒子 sim 必须逐帧演化，相邻帧不得相同（动画冻结回退）"
    );
}

#[test]
fn frame_fx_routes_and_prebuild_flags_are_stable() {
    // 帧级轨由声明表标记，逐轨循环内跳过（行为与改动前一致）。
    let tr = Track::PostFx(prism_author::PostFxTrack {
        bloom: false, bloom_threshold: 0.0, bloom_radius: 0, bloom_intensity: 0.0,
        vignette: false, vignette_strength: 0.0, vignette_inner: 0.5,
        grain: false, grain_amount: 0.0, grain_seed: 0, at: TimeRef::at(0.0), in_sec: 0.0,
    });
    assert_eq!(registry::track_meta(&tr).draw, registry::DrawKind::FrameFx);
    assert_eq!(registry::track_prebuild(&tr), registry::Prebuild::None);
}


/// 性能关系测试：组内粒子渲染耗时随帧数近线性增长（治本持久池 O(n)）。
/// 旧实现每帧从 0 `advance_to(fi)` 重放 ⇒ 累计 step ≈ N²/2，60→120 帧耗时约 4×。
/// 持久池每帧 step 一次 ⇒ 累计 step = N，60→120 帧耗时约 2×。
/// 阈值取 4.5×（远超线性 2×、低于平方 4× 的噪声上界）以稳定区分两者。
#[test]
fn group_particle_render_scales_linearly_with_frame_count() {
    use std::time::Instant;
    use prism_author::spec::{EmitterParams, ParticleFieldTrack, ParticleForce};
    let pf = ParticleFieldTrack {
        emitter: EmitterParams {
            seed: 7, rate: 200.0, speed: 1.0, lifetime: 10.0, ..Default::default()
        },
        force: ParticleForce::None,
        box_rect: [0.0, 0.0, W as f32, H as f32],
        trail_sec: 0.0,
        color: [1.0; 4],
        capacity: 1024,
        at: 0.0.into(),
    };
    let render = |frames: u32| {
        let mut g = GroupTrack::full(W, H);
        g.children = vec![Track::ParticleField(pf.clone())];
        let spec = ClipSpec {
            width: W, height: H, fps: 60, duration: frames as f32 / 60.0,
            background: Background::Gradient { top: [0.0; 3], bottom: [0.0; 3] },
            jpeg_quality: 80,
            tracks: vec![Track::Group(g)],
        };
        let t0 = Instant::now();
        let mut n = 0;
        render_rgba_frames_each(&spec, |_| n += 1);
        (t0.elapsed().as_secs_f64(), n)
    };
    let (t30, n30) = render(30);
    let (t120, n120) = render(120);
    assert_eq!((n30, n120), (30, 120), "帧数须精确");
    let pf30 = t30 / 30.0;
    let pf120 = t120 / 120.0;
    eprintln!(
        "计时表: 30帧={:.4}s(每帧{:.5}s), 120帧={:.4}s(每帧{:.5}s), 每帧比={:.2}× (线性≈1×, 平方≈4×)",
        t30, pf30, t120, pf120, pf120 / pf30.max(1e-9)
    );
    // 用「每帧耗时」比而非总时长比：线性≈1×，平方重放≈4×，抗启动抖动。
    assert!(
        pf120 < pf30 * 2.5,
        "每帧耗时应近恒定（实测 {:.2}×，平方重放会 ≈4×）",
        pf120 / pf30.max(1e-9)
    );
}
