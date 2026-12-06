//! V3.6 · 能力展示片（无声 / 深黑 / 讲画共轴）。
//!
//! 目标不是演某一部片子，而是**在一支片子里集中展示补齐的 12 项能力**：
//! N23 拖尾、N24 代码高亮、N25 贴纸手写、N26 尺度、N27 仪表盘、N28 棋盘、
//! N29 双视口、N30 锥面布局、F8 3D、F9 相机预设、F10 粒子、F11 生成艺术。
//!
//! D2：素材用户未提供 → 全部程序化占位（占位立方体 / 占位手写字节 / 占位
//! 代码文本），引擎与素材分离；D3=A：全程无声，没有音频轨。
//! 讲画共轴：每镜一句字幕，画面动作的 `TimeRef::CaptionAt{shot:i,index:0}`
//! 由该句时间戳解析，移动字幕时间戳画面同步移动。
//!
//! 运行：`cargo run -p prism-author --release --example v36_showcase`
//! 产物：`output/v36_showcase.mp4`（MJPEG 母版）+ `output/v36_showcase_preview.mp4`
//! （libopenh264 预览版，环境无 libx264）。

use std::fs;
use std::process::Command;

use prism_author::film::{Shot, Subtitle, TitleCardStyle};
use prism_author::spec::*;
use prism_author::{
    render_short_concat, CameraMove3D, CameraPose, Background, EasingKind as _AuthorEasing, TimeRef,
};
use prism_mathviz::components::board3d::{Board3DSpec, PieceInstance};
use prism_mathviz::components::gauge::GaugeSpec;
use prism_mathviz::components::scale_ruler::UnitKind;
use prism_mathviz::components::Viewport;
use prism_mathviz::render3d::View3DState;
use prism_mathviz::{ParamId, ParamSource, ParamSpec, ParamTrack, ParamValue};
use prism_anim::EasingKind;

const W: u32 = 640;
const H: u32 = 360;
const FPS: u32 = 24;
const SHOT_DUR: f32 = 2.0;

/// 自定义手写字体占位（D2）：用户字体文件路径未给出，使用内嵌 OFL 字节作占位。
/// 用户提供真实字体时只需把 `path` 指向 `.prism/fonts/xxx.ttf`，glyph 立即变化。
static HAND_FONT: CustomFontSpec = CustomFontSpec {
    label: "handwritten-placeholder",
    bytes: prism_text::FONT_REGULAR,
    path: None,
};

/// 讲画共轴：绑定第 `shot` 镜第 0 句字幕的起点。
fn cap(shot: usize) -> TimeRef {
    TimeRef::CaptionAt { shot, index: 0 }
}

fn view3d(box_rect: [f32; 4]) -> View3DState {
    let [x, y, w, h] = box_rect;
    View3DState {
        eye: (0.0, 3.2, -6.0),
        target: (0.0, 0.0, 0.0),
        fov: 0.85,
        viewport: Viewport::new(x, y, w, h, -1.0, 1.0, -1.0, 1.0),
    }
}

/// 一镜 = 一项能力 + 一句字幕（讲画共轴锚点）。
fn shot(id: &str, chapter: &str, text: &str, tracks: Vec<Track>) -> Shot {
    Shot {
        id: id.into(),
        chapter: chapter.into(),
        caption: None,
        duration: SHOT_DUR,
        tracks,
        subtitles: vec![Subtitle { at: 0.2, dur: 1.6, text: text.into() }],
        camera: Default::default(),
        grid: Default::default(),
    }
}

fn main() {
    let mut shots: Vec<Shot> = Vec::new();

    // ---- N23 · 连续场径向光束条痕（拖尾是主体图元，不是后处理滤镜）----
    shots.push(shot("S01", "N23 运动拖尾", "连续场运动：条痕是画面主体", vec![
        Track::Trail(TrailTrack {
            origin: [320.0, 185.0], rays: 96, spread_deg: 360.0, trail_sec: 0.42,
            speed: 190.0, seed: 2026, color: [1.0, 0.72, 0.28, 0.85],
            at: cap(0), in_sec: 0.3,
        }),
    ]));

    // ---- N24 · 代码截图 + 语法高亮 + 行号（词法着色一等图元）----
    shots.push(shot("S02", "N24 代码高亮", "关键字着色，行号是一等图元", vec![
        Track::Code(CodeTrack {
            code: "fn main() {\n    let x = 42; // 数量级\n    println!(\"{}\", x);\n}".into(),
            box_rect: [90.0, 95.0, 460.0, 190.0],
            font_size: 17.0, line_height: 27.0,
            palette: SyntaxPalette::default(),
            line_numbers: true, visible_lines: 0, extra_keywords: vec!["数量级".into()],
            at: cap(1), in_sec: 0.3,
        }),
    ]));

    // ---- N25 · 手写字体 + 便利贴贴纸（胶带角度驱动旋转）----
    shots.push(shot("S03", "N25 贴纸手写", "手写批注：胶带、投影、轻微旋转", vec![
        Track::Sticky(StickyNoteTrack {
            content: "这里要换个思路".into(),
            font: FontKind::Custom(&HAND_FONT),
            box_rect: [180.0, 120.0, 280.0, 140.0],
            paper_color: [0.94, 0.86, 0.52, 1.0],
            tape_color: [0.72, 0.74, 0.66, 0.72],
            shadow: [7.0, 9.0], shadow_alpha: 0.5,
            tape_angle_deg: -7.0, font_size: 30.0,
            at: cap(2), in_sec: 0.3,
        }),
    ]));

    // ---- N26 · 尺度 / 数量级（米 → 光年，刻度数与数字串同变）----
    shots.push(shot("S04", "N26 尺度换算", "一光年 = 9.46×10¹⁵ 米，逐位生长", vec![
        Track::Scale(ScaleTrack {
            quantity: 1.0, from: UnitKind::LightYear, to: UnitKind::Meter,
            box_rect: [40.0, 120.0, 560.0, 150.0],
            color: [0.72, 0.85, 0.92, 1.0], number_color: [1.0, 0.82, 0.29, 1.0],
            font_px: 16.0, reveal_sec: 1.1, at: cap(3),
        }),
    ]));

    // ---- N27 · 仪表盘（指针角度 + 弧段阈值）----
    shots.push(shot("S05", "N27 仪表盘", "圆盘刻度 + 指针 + 阈值弧段", vec![
        Track::Gauge(GaugeTrack {
            gauge: GaugeSpec::new(
                [210.0, 95.0, 220.0, 200.0], 42.0, 0.62,
                [0.72, 0.85, 0.92, 0.9], [1.0, 0.25, 0.25, 1.0], [1.0, 0.82, 0.29, 1.0],
            ),
            at: cap(4), in_sec: 0.3,
        }),
    ]));

    // ---- N28 · 3D 棋盘状态高亮 + 棋子实例绑定 ----
    {
        let mut board = Board3DSpec::new(4, 4, [160.0, 100.0, 320.0, 190.0]);
        board.states = vec![0, 0, 1, 0, 0, 2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0];
        board.palette = vec![
            [0.06, 0.07, 0.10, 1.0], [0.55, 0.10, 0.12, 1.0], [0.92, 0.72, 0.20, 1.0],
        ];
        board.pieces = vec![
            PieceInstance { row: 1, col: 1, kind: 2, color: [0.92, 0.88, 0.80, 1.0] },
            PieceInstance { row: 2, col: 2, kind: 0, color: [0.30, 0.32, 0.38, 1.0] },
        ];
        shots.push(shot("S06", "N28 棋盘状态", "改一格状态，只有那一格变色", vec![
            Track::Board3D(Board3DTrack { board, at: cap(5), in_sec: 0.3 }),
        ]));
    }

    // ---- N29 · 异质双视口：共享参数同时驱动代码文本与 3D 机位 ----
    {
        let shared: ParamId = 900;
        let param = ParamTrack::new()
            .with_param(ParamSpec::new(shared, "scale", ParamSource::Const(ParamValue::Scalar(2.5))));
        let code = CodeTrack {
            code: "fn main() {\n    let mut x = 1;\n    x += 2;\n}".into(),
            box_rect: [30.0, 115.0, 280.0, 170.0],
            font_size: 15.0, line_height: 25.0,
            palette: SyntaxPalette::default(), line_numbers: true,
            visible_lines: 0, extra_keywords: Vec::new(), at: cap(6), in_sec: 0.3,
        };
        let scene = Scene3DTrack {
            source: SceneSource::IcoSphere { subdivisions: 2, radius: 1.4 },
            view: view3d([330.0, 115.0, 280.0, 170.0]),
            box_rect: [330.0, 115.0, 280.0, 170.0],
            base_color: [0.55, 0.68, 0.82, 1.0], at: cap(6), in_sec: 0.3,
        };
        shots.push(shot("S07", "N29 双视口联动", "改一个参数，代码与 3D 同帧同步", vec![
            Track::Param(param),
            Track::DualViewport(DualViewportTrack {
                left: code, right: scene, shared_param: shared,
                param_label: "scale".into(), view_scale: 1.0, at: cap(6), in_sec: 0.3,
            }),
        ]));
    }

    // ---- N30 · 锥面 / 螺旋 / 沿路径布局（沿用 CountTrack）----
    shots.push(shot("S08", "N30 锥面布局", "同一批元素：Row → Cone 坐标集合变", vec![
        Track::Count(CountTrack {
            count: 64, layout: CountLayout::Cone { radius: 110.0, height: 150.0 },
            box_rect: [160.0, 95.0, 320.0, 190.0], size: 5.0,
            color: [0.30, 0.75, 0.95, 0.9], at: cap(7), reveal_sec: 0.8,
        }),
    ]));

    // ---- F8 · 3D 场景接出片（程序化占位立方体；深度通道）----
    shots.push(shot("S09", "F8 3D 出片", "程序化网格：多面明暗与深度遮挡可见", vec![
        Track::Scene3D(Scene3DTrack {
            source: SceneSource::IcoSphere { subdivisions: 2, radius: 1.35 },
            view: view3d([180.0, 90.0, 280.0, 200.0]),
            box_rect: [180.0, 90.0, 280.0, 200.0],
            base_color: [0.72, 0.74, 0.80, 1.0], at: cap(8), in_sec: 0.3,
        }),
    ]));

    // ---- F9 · 相机预设（Dolly：沿视线推进；与 Truck 眼位不同）----
    {
        let from = CameraPose::new(
            prism_math::Vec3::new(0.0, 0.0, 6.0),
            prism_math::Vec3::new(0.0, 0.0, 0.0), 50.0,
        );
        shots.push(shot("S10", "F9 相机预设", "Dolly / Truck / Zoom 由 pose(t) 驱动", vec![
            Track::Scene3D(Scene3DTrack {
                source: SceneSource::IcoSphere { subdivisions: 2, radius: 1.35 },
                view: view3d([180.0, 90.0, 280.0, 200.0]),
                box_rect: [180.0, 90.0, 280.0, 200.0],
                base_color: [0.70, 0.62, 0.80, 1.0], at: cap(9), in_sec: 0.3,
            }),
            Track::CameraFx(CameraFxTrack {
                rotation_deg: 0.0, pivot: None, follow: None, shake: 0.0, seed: 0,
                at: cap(9), in_sec: 0.2,
                camera_move: Some(CameraMove3D::Dolly {
                    from, dir: prism_math::Vec3::new(0.0, 0.0, -1.0),
                    distance: 3.0, duration: 2.0, easing: EasingKind::Linear,
                }),
                dolly_zoom: None,
            }),
        ]));
    }

    // ---- F10 + N23 · 粒子场（发射器内置拖尾，改发射率存活数变）----
    shots.push(shot("S11", "F10 粒子场", "改发射率，存活粒子数同帧变化", vec![
        Track::ParticleField(ParticleFieldTrack {
            emitter: EmitterParams {
                seed: 42, origin: [0.0, 0.0, 0.0], radius: 0.3, rate: 160.0,
                speed: 1.6, speed_jitter: 0.35, lifetime: 1.8, size: 3.2,
                gravity: [0.0, -0.12, 0.0],
            },
            force: ParticleForce::None,
            box_rect: [60.0, 85.0, 520.0, 200.0], trail_sec: 0.20,
            color: [1.0, 0.80, 0.35, 0.92], capacity: 512, at: cap(10),
        }),
    ]));

    // ---- F11 · 生成艺术（换生成器，路径集合不同）----
    shots.push(shot("S12", "F11 生成艺术", "FlowField → Voronoi：路径集合不同", vec![
        Track::GenArt(GenArtTrack {
            algorithm: GenAlgorithm::Voronoi, seed: 7,
            box_rect: [110.0, 95.0, 420.0, 190.0],
            color: [0.36, 0.82, 0.94, 0.85], draw_sec: 0.9, at: cap(11),
        }),
    ]));

    // ---- 收尾镜：无能力轨，只留深黑与字幕 ----
    shots.push(shot("S13", "能力，不是某一部片子", "讲画共轴 · 深黑 · 无声 · 素材占位", vec![]));

    // 台本 → ClipSpec：全部 TimeRef 在全片字幕表上一次性解析为绝对秒数。
    let table = {
        let story = prism_author::Storyboard {
            title: "V3.6 能力展示".into(), shots: shots.clone(),
            transitions: Vec::new(), trans_sec: 0.0, background: Some(Background::DeepBlack),
        };
        story.caption_table()
    };
    let title = TitleCardStyle::default();
    let clips: Vec<prism_author::ClipSpec> = shots
        .iter()
        .map(|s| {
            let mut clip = s.to_clip_resolved(&title, W, H, FPS, &table);
            clip.background = Background::DeepBlack; // #090D13，不提亮、不塑料蓝
            clip
        })
        .collect();
    // 本轮无声：clip 本身不携带音频，此处不接任何音频轨（D3=A）。
    let total_frames: usize = clips.iter().map(|c| c.frame_count()).sum();
    let mp4 = render_short_concat(&clips, &[], 0.0);
    let master = "output/v36_showcase.mp4";
    fs::create_dir_all("output").expect("output 目录可创建");
    fs::write(master, &mp4).expect("写入 MJPEG 母版失败");

    // 预览版：环境无 libx264，用 libopenh264 压到几 MB 方便用户加载。
    let preview = "output/v36_showcase_preview.mp4";
    let status = Command::new("ffmpeg")
        .args([
            "-y", "-hide_banner", "-loglevel", "error",
            "-i", master,
            "-c:v", "libopenh264", "-b:v", "800k", "-pix_fmt", "yuv420p",
            "-movflags", "+faststart", preview,
        ])
        .status();
    let preview_size = fs::metadata(preview).map(|m| m.len()).unwrap_or(0);
    match status {
        Ok(s) if s.success() => println!("H.264 预览版生成成功：{preview}（{preview_size} 字节）"),
        other => println!("H.264 预览版生成失败（{other:?}）；MJPEG 母版仍可用"),
    }
    println!(
        "已生成 {master}：{}×{} / {}fps / {} 帧 / {:.1}s / MJPEG {} 字节 / {} 镜 / {} 轨",
        W, H, FPS, total_frames, total_frames as f32 / FPS as f32,
        mp4.len(), shots.len(), clips.iter().map(|c| c.tracks.len()).sum::<usize>()
    );

    // 防止未使用别名的警告（EasingKind 别名仅用于文档可见性）。
    let _ = std::any::type_name::<_AuthorEasing>();
}
