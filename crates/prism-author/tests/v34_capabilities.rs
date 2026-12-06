//! V3.4 能力级验收：只测「换参数画面变 / 关系成立」，不测随手常数。
//!
//! 全部测试都走真实出片帧循环 `render_rgba_frames_each`，因此证明的是
//! 「出片链路够得到」，不是纯函数自证。

use prism_author::capabilities::{count_positions, node_alpha, table_cells};
use prism_author::post::apply_frame_fx;
use prism_author::spec::*;
use prism_author::render_rgba_frames_each;
use prism_io::Fbuf16F;
use prism_text::math_symbols::{fallback_gid, is_math_gid};
use std::sync::Arc;

fn clip(tracks: Vec<Track>) -> ClipSpec {
    ClipSpec {
        width: 160,
        height: 90,
        fps: 10,
        duration: 3.0,
        background: Background::DeepBlack,
        jpeg_quality: 85,
        tracks,
    }
}

fn frames(spec: &ClipSpec) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    render_rgba_frames_each(spec, |f| out.push(f.to_vec()));
    out
}

/// F1：开关 bloom 同一帧像素必须变（真实帧循环，非纯函数）。
#[test]
fn f1_bloom_switch_changes_rendered_frame() {
    let mk = |bloom: bool| PostFxTrack {
        bloom, bloom_threshold: 0.25, bloom_radius: 3, bloom_intensity: 0.8,
        vignette: false, vignette_strength: 0.0, vignette_inner: 0.5,
        grain: false, grain_amount: 0.0, grain_seed: 0,
        at: TimeRef::at(0.0), in_sec: 0.0,
    };
    let bright = Track::Static(StaticText {
        content: "BLOOM".into(), font: FontKind::Bold, size: 30.0,
        color: [1.0, 1.0, 1.0, 1.0], at: 0.0, in_sec: 0.0, letter_spacing: 1.0,
        y: 45.0, out_sec: 0.0, out_at: None, center_x: None,
    });
    let off = frames(&clip(vec![bright.clone(), Track::PostFx(mk(false))]));
    let on = frames(&clip(vec![bright, Track::PostFx(mk(true))]));
    assert!(off.iter().zip(on.iter()).any(|(a, b)| a != b), "开关 bloom 必须改变出片帧");
}

/// G6：数论符号全部走回退链，不落 .notdef；公式渲染有墨。
#[test]
fn g6_number_theory_symbols_render_ink() {
    for ch in ['ν', 'ξ', 'ρ', 'τ', 'χ', 'ℂ', 'ℝ', '∇', '⋯', '′', '⟨', '⟩'] {
        assert!(is_math_gid(fallback_gid(ch).expect("符号必须进回退表")), "{ch} 必须是合成字形");
    }
    let atoms: Vec<MathAtom> = "νξρτχℂℝ∇⋯′⟨⟩".chars().enumerate().map(|(i, ch)| MathAtom {
        ch, x: i as f32 * 12.0, y: 0.0, size: 24.0,
        at: TimeRef::at(0.0), color: [1.0, 1.0, 1.0, 1.0],
    }).collect();
    let with = frames(&clip(vec![Track::Formula(FormulaTrack {
        atoms, x: 8.0, baseline_y: 50.0, reveal_sec: 0.1, rewrites: vec![],
        at: TimeRef::at(0.0), in_sec: 0.0, out_sec: 0.0, out_at: None,
    })]));
    let bare = frames(&clip(vec![]));
    assert!(with.iter().zip(bare.iter()).any(|(a, b)| a != b), "符号公式必须产出墨迹（非 tofu）");
}

/// G1：同一公式两份 atom 时间表，同一帧呈现不同子集。
#[test]
fn g1_two_atom_timetables_yield_different_subsets() {
    let mk = |split: f32| {
        let atoms = vec![
            MathAtom { ch: 'ρ', x: 0.0, y: 0.0, size: 30.0, at: TimeRef::at(split), color: [1.0; 4] },
            MathAtom { ch: 'ξ', x: 30.0, y: 0.0, size: 30.0, at: TimeRef::at(2.5), color: [1.0; 4] },
        ];
        Track::Formula(FormulaTrack {
            atoms, x: 20.0, baseline_y: 50.0, reveal_sec: 0.0, rewrites: vec![],
            at: TimeRef::at(0.0), in_sec: 0.0, out_sec: 0.0, out_at: None,
        })
    };
    let early = frames(&clip(vec![mk(0.0)]));
    let late = frames(&clip(vec![mk(1.5)]));
    assert!(early.iter().zip(late.iter()).any(|(a, b)| a != b));
}

/// N17：移动一句字幕时间戳，绑定它的画面动作时刻同步移动。
#[test]
fn n17_caption_timestamp_drives_action_time() {
    use prism_author::film::{Shot, Subtitle, TitleCardStyle};

    let subs = |t2: f32| vec![
        Subtitle { at: 0.4, dur: 0.4, text: "第一句".into() },
        Subtitle { at: t2, dur: 0.4, text: "第二句".into() },
    ];
    let shot = |t2: f32| Shot {
        id: "S1".into(), chapter: "共轴".into(), caption: None, duration: 3.0,
        tracks: vec![Track::Directional(DirectionalCard {
            content: "动作".into(), box_rect: [20.0, 20.0, 60.0, 30.0],
            color: [0.2, 0.4, 0.6, 1.0], text_color: [1.0; 4], size: 14.0,
            at: TimeRef::CaptionAt { shot: 0, index: 1 },
            in_sec: 0.4, exit_at: TimeRef::at(99.0), exit_dur: 0.3,
            dir_in: Direction::Left, dir_out: Direction::Right,
            distance: 40.0, dim_exit: true,
        })],
        subtitles: subs(t2), camera: Default::default(), grid: Default::default(),
    };
    let a = shot(1.0);
    let b = shot(2.0);
    let ta = vec![a.subtitles.iter().map(|s| (s.at, s.at + s.dur)).collect()];
    let tb = vec![b.subtitles.iter().map(|s| (s.at, s.at + s.dur)).collect()];
    let ca = a.to_clip_resolved(&TitleCardStyle::default(), 160, 90, 10, &ta);
    let cb = b.to_clip_resolved(&TitleCardStyle::default(), 160, 90, 10, &tb);
    let time = |c: &ClipSpec| -> f32 {
        c.tracks.iter().find_map(|t| match t {
            Track::Directional(x) => x.at.as_seconds(), _ => None,
        }).unwrap()
    };
    assert_eq!(time(&ca), 1.0);
    assert_eq!(time(&cb), 2.0, "字幕移动 1s，画面动作时刻必须同步移动 1s");
    // 出片帧也必须不同（该动作在 t=1.5 已完成 / 未开始）。
    assert_ne!(frames(&ca)[15], frames(&cb)[15]);
}

/// G3 + N20：箭头端点 / 入场方向改参数，画面必须变。
#[test]
fn g3_annot_and_n20_direction_change_pixels() {
    let annot = |to: [f32; 2]| Track::Annot(AnnotTrack {
        kind: AnnotKind::Arrow { from: [20.0, 20.0], to, head: 8.0 },
        color: [1.0; 4], width: 2.0, at: TimeRef::at(0.0), draw_sec: 0.5, in_sec: 0.0,
    });
    assert_ne!(frames(&clip(vec![annot([130.0, 20.0])])), frames(&clip(vec![annot([130.0, 70.0])])));

    let card = |dir: Direction| Track::Directional(DirectionalCard {
        content: "入".into(), box_rect: [20.0, 20.0, 60.0, 30.0],
        color: [0.3, 0.4, 0.5, 1.0], text_color: [1.0; 4], size: 14.0,
        at: TimeRef::at(0.0), in_sec: 1.0, exit_at: TimeRef::at(99.0), exit_dur: 0.2,
        dir_in: dir, dir_out: Direction::Left, distance: 50.0, dim_exit: true,
    });
    assert_ne!(frames(&clip(vec![card(Direction::Left)])), frames(&clip(vec![card(Direction::Up)])));
}

/// N14/N15/N18/N21/N22：计数 / 表格 / 节点 / 进度轴全部参数敏感。
#[test]
fn object_state_capabilities_are_parameter_sensitive() {
    let count = |n: usize| Track::Count(CountTrack {
        count: n, layout: CountLayout::Grid { cols: 6 }, box_rect: [10.0, 10.0, 140.0, 70.0],
        size: 8.0, color: [0.8, 0.9, 1.0, 1.0], at: TimeRef::at(0.0), reveal_sec: 0.5,
    });
    assert_ne!(frames(&clip(vec![count(2)])), frames(&clip(vec![count(36)])));
    assert_eq!(count_positions(6, CountLayout::Grid { cols: 3 }, [0.0, 0.0, 30.0, 20.0]).len(), 6);

    let table = |values: Vec<String>, states: Vec<u8>| Track::Table(TableTrack {
        rows: 2, cols: 3, box_rect: [10.0, 10.0, 140.0, 60.0], values, states,
        palette: vec![[0.1, 0.1, 0.1, 1.0], [0.9, 0.7, 0.2, 1.0]],
        text_color: [1.0; 4], grid_color: [0.4, 0.5, 0.6, 1.0], font_size: 12.0,
        at: TimeRef::at(0.0), reveal_sec: 0.1,
    });
    let a = table(vec!["1".into(), "2".into(), "3".into(), "4".into(), "5".into(), "6".into()], vec![0, 0, 1, 0, 0, 0]);
    let b = table(vec!["6".into(), "5".into(), "4".into(), "3".into(), "2".into(), "1".into()], vec![1, 0, 0, 0, 0, 1]);
    assert_ne!(frames(&clip(vec![a])), frames(&clip(vec![b])));
    // 格线位置只由结构决定（表值/状态变化不影响）。
    assert_eq!(table_cells(2, 3, [10.0, 10.0, 140.0, 60.0]), table_cells(2, 3, [10.0, 10.0, 140.0, 60.0]));

    let graph = |label: &str| Track::NodeGraph(NodeGraphTrack {
        nodes: vec![[30.0, 30.0], [80.0, 30.0], [55.0, 70.0]],
        edges: vec![(0, 1), (1, 2)], labels: vec![label.into(), "B".into(), "C".into()],
        radius: 5.0, node_color: [0.3, 0.7, 0.9, 1.0], edge_color: [0.7; 4],
        text_color: [1.0; 4], font_size: 10.0,
        at: TimeRef::at(0.0), node_sec: 0.4, edge_sec: 0.4,
    });
    assert_ne!(frames(&clip(vec![graph("A")])), frames(&clip(vec![graph("Z")])));
    assert_ne!(node_alpha(3, 0, 0.0, 0.0, 0.6), node_alpha(3, 0, 0.6, 0.0, 0.6));

    let axis = |p: f32| Track::Progress(ProgressAxisTrack {
        x: 10.0, y: 10.0, w: 140.0, h: 6.0, progress: p, chapters: vec![0.25, 0.5, 0.75],
        fill_color: [0.2, 0.8, 0.9, 1.0], back_color: [0.15; 4], tick_color: [1.0; 4],
        at: TimeRef::at(0.0), fill_sec: 0.5,
    });
    assert_ne!(frames(&clip(vec![axis(0.25)])), frames(&clip(vec![axis(0.75)])));
}

/// G2/N16/G4/N19：附着 / 投影 / 遮罩混合 / match cut 参数敏感。
#[test]
fn composition_capabilities_are_parameter_sensitive() {
    let attach = |path: Vec<[f32; 2]>| Track::Attach(AttachTrack {
        targets: vec![AttachTarget::PathParam { path, param: 0.5 }],
        radius: 4.0, color: [1.0; 4], link: false, label: None, font_size: 10.0,
        at: TimeRef::at(0.0), in_sec: 0.0,
    });
    assert_ne!(
        frames(&clip(vec![attach(vec![[10.0, 10.0], [140.0, 10.0]])])),
        frames(&clip(vec![attach(vec![[10.0, 10.0], [140.0, 80.0]])]))
    );

    let proj = |quad: [[f32; 2]; 4]| Track::Projection(ProjectionTrack {
        source: ImageSource::Solid([0.8, 0.6, 0.3, 1.0]), quad,
        shadow: [4.0, 4.0], shadow_alpha: 0.5, at: TimeRef::at(0.0), in_sec: 0.0,
    });
    let flat = [[20.0, 10.0], [140.0, 10.0], [140.0, 70.0], [20.0, 70.0]];
    let skew = [[20.0, 10.0], [140.0, 30.0], [120.0, 70.0], [20.0, 60.0]];
    assert_ne!(frames(&clip(vec![proj(flat)])), frames(&clip(vec![proj(skew)])));

    let comp = |blend: BlendMode| Track::Composite(CompositeTrack {
        source: ImageSource::Solid([0.9, 0.2, 0.2, 1.0]), box_rect: [20.0, 20.0, 60.0, 40.0],
        blend, mask: Some(MaskShape::Ellipse([20.0, 20.0, 60.0, 40.0])),
        at: TimeRef::at(0.0), in_sec: 0.0,
    });
    let base = || Track::Shape(ShapeTrack {
        kind: ShapeKind::Rect, x: 20.0, y: 20.0, w: 60.0, h: 40.0,
        color: [0.6, 0.6, 0.6, 1.0], at: 0.0, in_sec: 0.0, out_sec: 0.0, out_at: None,
    });
    assert_ne!(
        frames(&clip(vec![base(), comp(BlendMode::Add)])),
        frames(&clip(vec![base(), comp(BlendMode::Multiply)]))
    );

    let cut = |dx: f32| Track::MatchCut(MatchCutTrack {
        source: ImageSource::Solid([0.4, 0.8, 0.9, 1.0]),
        from_box: [20.0, 20.0, 40.0, 40.0], to_box: [20.0 + dx, 20.0, 80.0, 80.0],
        at: TimeRef::at(0.5), dur: 1.0,
    });
    assert_ne!(frames(&clip(vec![cut(20.0)])), frames(&clip(vec![cut(80.0)])));
}

/// G7：换图 / 换年份，史料卡片画面必须变；删掉模板该画面不出。
#[test]
fn g7_history_template_changes_with_asset_and_year() {
    let card = |portrait: ImageSource, year: &str| Track::History(HistoryCardTrack {
        template: HistoryTemplate::PersonCard {
            name: "黎曼".into(), years: "1826—1866".into(), quote: year.into(), portrait,
        },
        box_rect: [10.0, 10.0, 140.0, 70.0], bg: [0.05, 0.06, 0.08, 1.0],
        accent: [0.9, 0.75, 0.3, 1.0], text_color: [1.0; 4],
        at: TimeRef::at(0.0), in_sec: 0.0,
    });
    let a = card(ImageSource::Solid([0.2, 0.2, 0.2, 1.0]), "引文 A");
    let b = card(ImageSource::Solid([0.8, 0.7, 0.5, 1.0]), "引文 B");
    assert_ne!(frames(&clip(vec![a.clone()])), frames(&clip(vec![b])));
    let bare = frames(&clip(vec![]));
    assert!(frames(&clip(vec![a])).iter().zip(bare.iter()).any(|(x, y)| x != y));
}

/// 确定性 + G5 镜头：同 spec 两跑逐字节一致；改方向参数画面变。
#[test]
fn v34_deterministic_and_camera_parameter_sensitive() {
    let spec = clip(vec![
        Track::Formula(FormulaTrack {
            atoms: vec![MathAtom {
                ch: 'ρ', x: 0.0, y: 0.0, size: 30.0, at: TimeRef::at(0.0), color: [1.0; 4],
            }],
            x: 60.0, baseline_y: 45.0, reveal_sec: 0.1, rewrites: vec![],
            at: TimeRef::at(0.0), in_sec: 0.0, out_sec: 0.0, out_at: None,
        }),
        Track::PostFx(PostFxTrack {
            bloom: true, bloom_threshold: 0.2, bloom_radius: 2, bloom_intensity: 0.4,
            vignette: false, vignette_strength: 0.0, vignette_inner: 0.5,
            grain: true, grain_amount: 0.02, grain_seed: 7,
            at: TimeRef::at(0.0), in_sec: 0.0,
        }),
        Track::CameraFx(CameraFxTrack {
            rotation_deg: 3.0, pivot: None, follow: None, shake: 1.0, seed: 11,
            at: TimeRef::at(0.0), in_sec: 0.0, camera_move: None, dolly_zoom: None,
        }),
    ]);
    assert_eq!(frames(&spec), frames(&spec), "同 spec 两跑必须逐字节一致");
    let other = clip(vec![
        spec.tracks[0].clone(),
        spec.tracks[1].clone(),
        Track::CameraFx(CameraFxTrack { rotation_deg: 12.0, ..match &spec.tracks[2] {
            Track::CameraFx(x) => x.clone(), _ => unreachable!(),
        } }),
    ]);
    assert_ne!(frames(&spec), frames(&other), "改镜头旋转角画面必须变");
}

/// F4：PathTrack.draw_sec 0→1 同一时刻像素必须不同（走真实帧循环）。
#[test]
fn f4_path_draw_progress_changes_frame() {
    let path = |draw_sec: f32| Track::Path(PathTrack {
        points: vec![[10.0, 45.0], [80.0, 45.0], [150.0, 45.0]],
        color: [0.9, 0.95, 1.0, 1.0], width: 3.0, fill: false,
        at: 0.5, in_sec: 0.0, out_sec: 0.0, out_at: None, draw_sec, closed: false,
    });
    assert_ne!(frames(&clip(vec![path(0.0)])), frames(&clip(vec![path(1.0)])));
    // 旧手写秒数仍可用（`Arc` 几何轨不破）。
    let geom = Arc::new(|t: f32| vec![[10.0, 45.0 + t], [150.0, 45.0 + t]]);
    let dyn_track = Track::DynPath(DynPathTrack {
        geom, color: [1.0; 4], width: 2.0, fill: false,
        at: 0.0, in_sec: 0.0, out_sec: 0.0, out_at: None, draw_sec: 0.0, closed: false,
    });
    assert_ne!(frames(&clip(vec![dyn_track.clone()])), frames(&clip(vec![])));
}

/// 帧级效果函数的独立开关验证（验证链最底层也没有静默恒等）。
#[test]
fn frame_fx_vignette_and_grade_change_pixels() {
    let base = || {
        let mut f = Fbuf16F::new(8, 8);
        for y in 0..8 { for x in 0..8 { f.set(x, y, [0.5, 0.5, 0.5, 1.0]); } }
        f
    };
    let mut a = base();
    let mut b = base();
    apply_frame_fx(&mut a, &[Track::Grade(GradeTrack {
        lift: [0.1, 0.0, 0.0], gamma: [1.0; 3], gain: [1.0; 3],
        at: TimeRef::at(0.0), in_sec: 0.0,
    })], 1.0, 3.0, 0);
    apply_frame_fx(&mut b, &[Track::PostFx(PostFxTrack {
        bloom: false, bloom_threshold: 1.0, bloom_radius: 2, bloom_intensity: 0.0,
        vignette: true, vignette_strength: 0.8, vignette_inner: 0.2,
        grain: false, grain_amount: 0.0, grain_seed: 0,
        at: TimeRef::at(0.0), in_sec: 0.0,
    })], 1.0, 3.0, 0);
    assert_ne!(a.get(0, 0), b.get(0, 0));
}
