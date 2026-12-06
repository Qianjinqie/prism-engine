//! V3.6 · 能力级机械判据（五视频盘点 §7）。
//!
//! 只测「关系」：换参数画面变、位置连续、前后一致。不测审美、不堆阈值断言。
//! 每帧用 160×120 / 12fps 的小画幅，渲染代价可忽略。

use prism_author::spec::*;
use prism_author::{render_rgba_frames_each, Background};
use prism_mathviz::components::board3d::Board3DSpec;
use prism_mathviz::components::gauge::GaugeSpec;
use prism_mathviz::components::scale_ruler::UnitKind;
use prism_mathviz::components::Viewport;
use prism_mathviz::render3d::View3DState;
use prism_mathviz::{ParamId, ParamSource, ParamSpec, ParamTrack, ParamValue};
use std::sync::Arc;

const W: u32 = 160;
const H: u32 = 120;

/// 渲染单轨的末帧（时长 0.5s / 12fps = 6 帧）。
fn frame(track: Track) -> Vec<u8> {
    let spec = ClipSpec {
        width: W, height: H, fps: 12, duration: 0.5,
        background: Background::DeepBlack, jpeg_quality: 80, tracks: vec![track],
    };
    let mut last = Vec::new();
    render_rgba_frames_each(&spec, |f| last = f.to_vec());
    last
}

fn px(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * W as usize + x) * 4;
    [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
}

fn view(box_rect: [f32; 4]) -> View3DState {
    let [x, y, w, h] = box_rect;
    View3DState {
        eye: (0.0, 3.0, -6.0), target: (0.0, 0.0, 0.0), fov: 0.85,
        viewport: Viewport::new(x, y, w, h, -1.0, 1.0, -1.0, 1.0),
    }
}

#[test]
fn n23_trail_length_changes_frame_pixels() {
    let mk = |trail_sec: f32| Track::Trail(TrailTrack {
        origin: [80.0, 60.0], rays: 48, spread_deg: 360.0, trail_sec,
        speed: 120.0, seed: 9, color: [1.0, 0.8, 0.3, 0.9], at: 0.0.into(), in_sec: 0.0,
    });
    assert_ne!(frame(mk(0.08)), frame(mk(0.5)));
}

#[test]
fn n24_palette_and_line_numbers_change_frame_pixels() {
    let code = "let x = 1;\nlet y = 2;".to_string();
    let mk = |palette: SyntaxPalette, line_numbers: bool| Track::Code(CodeTrack {
        code: code.clone(), box_rect: [5.0, 5.0, 150.0, 100.0],
        font_size: 12.0, line_height: 18.0, palette, line_numbers,
        visible_lines: 0, extra_keywords: Vec::new(), at: 0.0.into(), in_sec: 0.0,
    });
    let palette = SyntaxPalette::default();
    let base = frame(mk(palette, true));
    let mut green = palette;
    green.keyword = [0.0, 1.0, 0.0, 1.0];
    assert_ne!(base, frame(mk(green, true)), "换关键字配色，关键字 token 像素必须变");
    assert_ne!(base, frame(mk(palette, false)), "关行号，左侧像素必须变");

    // 行号栏内必须出现「字形像素 ≠ 栏底色像素」——同色会让数字不可见。
    let mut colors: Vec<[u8; 4]> = Vec::new();
    for y in 14..24 {
        for x in 6..22 {
            let c = px(&base, x, y);
            if !colors.contains(&c) {
                colors.push(c);
            }
        }
    }
    assert!(colors.len() >= 2, "行号栏须有与底色不同的字形像素");

    // 行号文本色独立于栏底色：改它只动字形，关系是「换色画面变」。
    let mut text_tint = palette;
    text_tint.gutter_text = [1.0, 0.2, 0.2, 1.0];
    assert_ne!(base, frame(mk(text_tint, true)), "换行号文本色，行号像素必须变");
}

#[test]
fn n25_tape_angle_changes_sticker_pixels() {
    let mk = |deg: f32| Track::Sticky(StickyNoteTrack {
        content: "手写".into(), font: FontKind::Regular,
        box_rect: [20.0, 20.0, 100.0, 60.0],
        paper_color: [0.9, 0.8, 0.5, 1.0], tape_color: [0.7, 0.7, 0.6, 0.8],
        shadow: [4.0, 5.0], shadow_alpha: 0.5, tape_angle_deg: deg, font_size: 18.0,
        at: 0.0.into(), in_sec: 0.0,
    });
    assert_ne!(frame(mk(-8.0)), frame(mk(14.0)));
}

#[test]
fn n26_unit_change_changes_frame_pixels() {
    let mk = |to: UnitKind| Track::Scale(ScaleTrack {
        quantity: 1.0, from: UnitKind::Meter, to,
        box_rect: [5.0, 10.0, 150.0, 90.0],
        color: [0.7, 0.8, 0.9, 1.0], number_color: [1.0, 0.8, 0.2, 1.0],
        font_px: 10.0, reveal_sec: 0.3, at: 0.0.into(),
    });
    assert_ne!(frame(mk(UnitKind::Meter)), frame(mk(UnitKind::LightYear)));
}

#[test]
fn n27_needle_and_threshold_change_frame_pixels() {
    let mk = |deg: f32, threshold: f32| Track::Gauge(GaugeTrack {
        gauge: GaugeSpec::new(
            [20.0, 10.0, 100.0, 100.0], deg, threshold,
            [0.7, 0.8, 0.9, 1.0], [1.0, 0.2, 0.2, 1.0], [1.0, 0.8, 0.3, 1.0],
        ),
        at: 0.0.into(), in_sec: 0.0,
    });
    assert_ne!(frame(mk(10.0, 0.6)), frame(mk(80.0, 0.6)), "改指针角度像素变");
    assert_ne!(frame(mk(10.0, 0.2)), frame(mk(10.0, 0.9)), "改弧段阈值像素变");
}

#[test]
fn n28_one_cell_state_changes_only_that_cell() {
    let mk = |state: u8| {
        let mut board = Board3DSpec::new(2, 2, [30.0, 20.0, 100.0, 80.0]);
        board.states = vec![0, 0, 0, state];
        board.palette = vec![[0.05, 0.06, 0.08, 1.0], [0.9, 0.1, 0.1, 1.0]];
        Track::Board3D(Board3DTrack { board, at: 0.0.into(), in_sec: 0.0 })
    };
    let a = frame(mk(0));
    let b = frame(mk(1));
    let quad = board3d_quad();
    let changed = px(&a, quad.0, quad.1) != px(&b, quad.0, quad.1);
    let others_same = px(&a, quad.2, quad.3) == px(&b, quad.2, quad.3);
    assert!(changed, "第 3 格状态变化必须改变该格像素");
    assert!(others_same, "其他格像素必须逐位不变");
}

/// 第 3 格（row 1, col 1）与第 0 格（row 0, col 0）的代表性采样点。
fn board3d_quad() -> (usize, usize, usize, usize) {
    let spec = Board3DSpec::new(2, 2, [30.0, 20.0, 100.0, 80.0]);
    let c3 = prism_mathviz::components::board3d::cell_quad(1, 1, &spec);
    let c0 = prism_mathviz::components::board3d::cell_quad(0, 0, &spec);
    let mid = |q: &[(f32, f32)]| -> (usize, usize) {
        let x = q.iter().map(|p| p.0).sum::<f32>() / q.len() as f32;
        let y = q.iter().map(|p| p.1).sum::<f32>() / q.len() as f32;
        (x.round() as usize, y.round() as usize)
    };
    let (a, b) = mid(&c3);
    let (c, d) = mid(&c0);
    (a, b, c, d)
}

#[test]
fn n29_shared_param_moves_both_viewports_in_same_frame() {
    let shared: ParamId = 700;
    let mk = |value: f64| {
        let param = ParamTrack::new().with_param(ParamSpec::new(
            shared, "scale", ParamSource::Const(ParamValue::Scalar(value)),
        ));
        let code = CodeTrack {
            code: "fn main() {}".into(), box_rect: [5.0, 10.0, 150.0, 42.0],
            font_size: 9.0, line_height: 14.0, palette: SyntaxPalette::default(),
            line_numbers: true, visible_lines: 0, extra_keywords: Vec::new(),
            at: 0.0.into(), in_sec: 0.0,
        };
        // 右视口放在下半屏，测试按 y 分区判定「两侧同帧同步变化」。
        let scene = Scene3DTrack {
            source: SceneSource::Placeholder, view: view([80.0, 60.0, 75.0, 50.0]),
            box_rect: [80.0, 60.0, 75.0, 50.0],
            base_color: [0.6, 0.7, 0.8, 1.0], at: 0.0.into(), in_sec: 0.0,
        };
        vec![
            Track::Param(param),
            Track::DualViewport(DualViewportTrack {
                left: code, right: scene, shared_param: shared,
                param_label: "scale".into(), view_scale: 1.0,
                at: 0.0.into(), in_sec: 0.0,
            }),
        ]
    };
    let render = |tracks: Vec<Track>| {
        let spec = ClipSpec {
            width: W, height: H, fps: 12, duration: 0.5,
            background: Background::DeepBlack, jpeg_quality: 80, tracks,
        };
        let mut last = Vec::new();
        render_rgba_frames_each(&spec, |f| last = f.to_vec());
        last
    };
    let a = render(mk(0.5));
    let b = render(mk(4.0));
    // 左视口（上半屏 y<52）的数值文本与右视口（下半屏 y≥60）的 3D 物体同帧变化。
    let changed_in = |lo: usize, hi: usize| -> bool {
        a.chunks_exact(4)
            .zip(b.chunks_exact(4))
            .enumerate()
            .filter(|(i, _)| {
                let y = i / W as usize;
                y >= lo && y < hi
            })
            .any(|(_, (p, q))| p != q)
    };
    let left_changed = changed_in(10, 52);
    let right_changed = changed_in(60, 110);
    assert!(left_changed, "代码视口数值文本必须随共享参数变");
    assert!(right_changed, "3D 视口物体位置必须随共享参数变");
}

#[test]
fn f8_model_change_changes_frame_pixels() {
    let obj_a = "v -1 -1 0\nv 1 -1 0\nv 0 1 0\nf 1 2 3\n".to_string();
    let obj_b = "v -2 -2 0\nv 2 -2 0\nv 0 2 0\nf 1 2 3\n".to_string();
    let mk = |text: String| Track::Scene3D(Scene3DTrack {
        source: SceneSource::ObjText(Arc::new(text)), view: view([10.0, 10.0, 140.0, 100.0]),
        box_rect: [10.0, 10.0, 140.0, 100.0],
        base_color: [0.8, 0.8, 0.9, 1.0], at: 0.0.into(), in_sec: 0.0,
    });
    assert_ne!(frame(mk(obj_a)), frame(mk(obj_b)));
}

#[test]
fn f10_rate_changes_alive_count_and_seed_is_deterministic() {
    let mk = |rate: f32| {
        let track = ParticleFieldTrack {
            emitter: EmitterParams { seed: 5, rate, speed: 1.2, lifetime: 2.0, ..Default::default() },
            force: ParticleForce::None, box_rect: [0.0, 0.0, 160.0, 120.0],
            trail_sec: 0.1, color: [1.0; 4], capacity: 256, at: 0.0.into(),
        };
        prism_author::v36::make_sim(&track, 1.0 / 12.0)
    };
    let mut low = mk(20.0);
    let mut high = mk(160.0);
    let mut low2 = mk(20.0);
    for _ in 0..6 {
        low.step();
        high.step();
        low2.step();
    }
    assert!(high.pool().len() > low.pool().len(), "改发射率存活粒子数必须变");
    assert_eq!(low.snapshot_bytes(), low2.snapshot_bytes(), "同种子两遍逐位一致");
}

#[test]
fn n30_cone_layout_differs_from_row_and_is_deterministic() {
    let b = [10.0, 10.0, 140.0, 100.0];
    let row = prism_author::capabilities::count_positions(12, CountLayout::Row, b);
    let cone = prism_author::capabilities::count_positions(
        12, CountLayout::Cone { radius: 40.0, height: 60.0 }, b,
    );
    assert_ne!(row, cone);
    assert_eq!(
        cone,
        prism_author::capabilities::count_positions(
            12, CountLayout::Cone { radius: 40.0, height: 60.0 }, b,
        )
    );
}

/// 只渲一帧（F11 生成型轨道每帧重算 coverage，避免测试无谓放大计算量）。
fn render_one_frame(tracks: Vec<Track>) -> Vec<u8> {
    let spec = ClipSpec {
        width: W, height: H, fps: 12, duration: 1.0 / 12.0,
        background: Background::DeepBlack, jpeg_quality: 80, tracks,
    };
    let mut last = Vec::new();
    render_rgba_frames_each(&spec, |f| last = f.to_vec());
    last
}

static HAND_A: CustomFontSpec = CustomFontSpec {
    label: "hand-a", bytes: prism_text::FONT_BOLD, path: None,
};
static HAND_B: CustomFontSpec = CustomFontSpec {
    label: "hand-b", bytes: prism_text::FONT_REGULAR, path: None,
};

#[test]
fn n25_changing_handwriting_font_changes_glyph_pixels() {
    // 关系断言：同一文字换自定义字体文件（字节），glyph 位图必须变。
    let mk = |font: FontKind| Track::Sticky(StickyNoteTrack {
        content: "AAAA".into(), font,
        box_rect: [10.0, 10.0, 120.0, 60.0],
        paper_color: [0.9, 0.9, 0.9, 1.0], tape_color: [0.7, 0.7, 0.7, 0.8],
        shadow: [0.0, 0.0], shadow_alpha: 0.0, tape_angle_deg: 0.0, font_size: 22.0,
        at: 0.0.into(), in_sec: 0.0,
    });
    let a = frame(mk(FontKind::Custom(&HAND_A)));
    let b = frame(mk(FontKind::Custom(&HAND_B)));
    assert_ne!(a, b, "换手写字体字节，同一文字的 glyph 像素必须变");
}

#[test]
fn n28_binding_table_matches_piece_count() {
    let mut spec = Board3DSpec::new(2, 2, [30.0, 20.0, 100.0, 80.0]);
    spec.pieces = vec![
        prism_mathviz::components::board3d::PieceInstance {
            row: 1, col: 1, kind: 0, color: [1.0; 4],
        },
        prism_mathviz::components::board3d::PieceInstance {
            row: 9, col: 9, kind: 0, color: [1.0; 4],
        },
    ];
    let table = prism_mathviz::components::board3d::binding_table(&spec);
    assert_eq!(table.len(), spec.pieces.len(), "棋子实例数与绑定表长度必须一致");
    assert_eq!(table[0], Some((1, 1)));
    assert_eq!(table[1], None, "越界实例不得伪绑定到 (0,0)");
}

#[test]
fn f11_every_algorithm_paints_pixels_and_change_is_visible() {
    // 治本判据（不设审美阈值）：每种算法的帧都必须与纯背景帧不同；
    // 换算法画面必须变。空 contours + 丢弃 coverage 会让画面全空。
    // 每种算法的「路径非空 + 确定性」由 v36.rs 内联测试全量覆盖；
    // 这里只做画面级关系：两个代表算法的帧非空、且换算法画面变。
    let empty = render_one_frame(Vec::new());
    let painted = |algorithm: GenAlgorithm| {
        render_one_frame(vec![Track::GenArt(GenArtTrack {
            algorithm, seed: 7,
            // at 取负值让首帧淡入已完成（不是冻结帧：渲染仍逐帧推进）。
            box_rect: [10.0, 10.0, 32.0, 24.0],
            color: [1.0, 1.0, 1.0, 1.0], draw_sec: 0.0, at: (-1.0).into(),
        })])
    };
    let flow = painted(GenAlgorithm::FlowField);
    let voronoi = painted(GenAlgorithm::Voronoi);
    assert_ne!(flow, empty, "FlowField 帧不得为空");
    assert_ne!(voronoi, empty, "Voronoi 帧不得为空（coverage 不得丢弃）");
    assert_ne!(flow, voronoi, "FlowField→Voronoi 画面必须变");
}
