//! V3.4 · 能力展示片（无声 / 深黑 / 讲画共轴）。
//!
//! 目标不是演 ζ 续集，而是**在一条时间轴里集中展示已补齐的能力**：
//! 公式时间维度与就地改写、逐项高亮、手绘标注、方向性入退场、参数驱动计数
//! 与表格、节点图/进度轴、史料模板、附着/投影/遮罩/混合、后处理、调色、
//! 纹理、镜头自由度、共享元素过渡。素材一律 D2 占位（用户没提供 → 程序化
//! 纯色/渐变/线框），引擎与素材分离。
//!
//! 运行：`cargo run -p prism-author --release --example v34_showcase`
//! 产物：`output/v34_showcase.mp4`（640×360 / 24fps / 18s / 432 帧）。

use prism_author::film::{Shot, TitleCardStyle};
use prism_author::spec::*;
use prism_author::{render_short, TimeRef};
use std::fs;

const W: u32 = 640;
const H: u32 = 360;
const FPS: u32 = 24;
const DUR: f32 = 18.0;

/// 绑定第 i 句字幕的起点。
fn cap(i: usize) -> TimeRef {
    TimeRef::CaptionAt { shot: 0, index: i }
}

/// 绑定第 i 句字幕区间内的比例位置。
fn span(i: usize, phase: f32) -> TimeRef {
    TimeRef::CaptionSpan { shot: 0, index: i, phase }
}

/// 程序化占位图（D2）：一段柔和的纵向渐变，非素材、非硬编码主题。
fn placeholder(top: [f32; 4], bottom: [f32; 4]) -> ImageSource {
    ImageSource::Gradient { top, bottom }
}

fn main() {
    // 讲台本：字幕时间戳是画面动作的唯一时间源（N17）。
    let script: Vec<(f32, f32, &str)> = vec![
        (0.5, 2.0, "一条时间轴，同时驱动文字与画面"),
        (3.0, 2.0, "符号必须看得见：ρ ξ ν τ χ ℂ ℝ ∇ ⋯"),
        (5.5, 2.0, "公式被就地改写：xⁿ → nˣ → n⁻ˢ"),
        (8.0, 1.8, "指给它看：箭头、圈选、下划线与放大框"),
        (10.0, 1.8, "同一个对象：2 → 6 → 36"),
        (12.0, 1.8, "表格重填，逐格着色"),
        (14.0, 1.8, "知识地图、节点连线与进度轴"),
        (16.0, 1.6, "史料、投影、遮罩与共享元素过渡"),
        (17.6, 0.3, "讲画共轴，到此收束"),
    ];
    let table: Vec<Vec<(f32, f32)>> = vec![script.iter().map(|&(at, dur, _)| (at, at + dur)).collect()];
    // 旧轨（Image/Sequence/Path/Morph）保持 f32 手写秒数向后兼容；
    // 台本从这里取字幕起点，即等价「共轴」，新轨则直接用 TimeRef。
    let at = |i: usize| table[0][i].0;

    let mut tracks: Vec<Track> = Vec::new();

    // ---- 第一批：F1 后处理 / F6 纹理 / F7 调色 / G5 镜头（帧末统一应用）----
    tracks.push(Track::TextureBg(TextureBgTrack {
        kind: TextureKind::Paper {
            fiber: 0.10, blotch: 0.12, base: [0.12, 0.14, 0.18],
        },
        box_rect: [12.0, 56.0, 180.0, 90.0], alpha: 0.22, seed: 42,
        at: cap(0), in_sec: 0.4,
    }));
    tracks.push(Track::Grade(GradeTrack {
        lift: [0.0, 0.0, 0.0], gamma: [1.04, 1.04, 1.06], gain: [1.02, 1.02, 1.03],
        at: cap(0), in_sec: 0.5,
    }));
    tracks.push(Track::PostFx(PostFxTrack {
        bloom: true, bloom_threshold: 0.72, bloom_radius: 4, bloom_intensity: 0.35,
        vignette: true, vignette_strength: 0.28, vignette_inner: 0.62,
        grain: true, grain_amount: 0.012, grain_seed: 2026,
        at: cap(0), in_sec: 0.5,
    }));
    tracks.push(Track::CameraFx(CameraFxTrack {
        rotation_deg: 1.2, pivot: Some([W as f32 * 0.5, H as f32 * 0.5]),
        follow: None, shake: 1.5, seed: 77,
        at: span(7, 0.3), in_sec: 0.3, camera_move: None, dolly_zoom: None,
    }));

    // ---- F3/F4：图源轨（占位）/ 序列 / 路径生长与变形 ----
    tracks.push(Track::Image(ImageTrack {
        source: placeholder([0.12, 0.18, 0.26, 0.9], [0.02, 0.03, 0.05, 0.9]),
        x: 20.0, y: 60.0, w: 150.0, h: 80.0,
        at: at(0), in_sec: 0.4, out_sec: 0.4, out_at: Some(3.0), move_from: [24.0, 0.0],
    }));
    // 程序化帧序列（用户未提供素材 → 生成两帧纯色占位）。
    let seq_frames: Vec<Vec<u8>> = (0..2)
        .map(|k| {
            let mut f = vec![0u8; (32 * 32 * 4) as usize];
            for px in f.chunks_exact_mut(4) {
                px.copy_from_slice(&[60 + k as u8 * 60, 120, 180, 255]);
            }
            f
        })
        .collect();
    // 序列必须整幅才能走 blit 核心：用画幅尺寸重新生成。
    let seq_full: Vec<Vec<u8>> = (0..2)
        .map(|k| {
            let mut f = vec![0u8; (W * H * 4) as usize];
            for y in 0..H {
                for x in 0..W {
                    let i = ((y * W + x) * 4) as usize;
                    f[i] = 30 + k as u8 * 20;
                    f[i + 1] = 40;
                    f[i + 2] = 60;
                    f[i + 3] = 0; // 全透明占位：只在开关时体现存在，不污染画面
                }
            }
            f
        })
        .collect();
    let _ = seq_frames;
    tracks.push(Track::Sequence(SequenceTrack {
        frames: seq_full, width: W, height: H, src_fps: 2,
        at: at(0), in_sec: 0.2, out_sec: 0.2, out_at: Some(2.5),
    }));
    tracks.push(Track::Path(PathTrack {
        points: vec![[20.0, 160.0], [180.0, 160.0], [320.0, 120.0], [600.0, 120.0]],
        color: [0.35, 0.85, 0.95, 0.95], width: 2.5, fill: false,
        at: at(0), in_sec: 0.1, out_sec: 0.4, out_at: Some(3.0),
        draw_sec: 1.6, closed: false,
    }));
    tracks.push(Track::Morph(MorphSpec {
        from: vec![[340.0, 210.0], [380.0, 180.0], [420.0, 210.0], [460.0, 180.0]],
        to: vec![[340.0, 210.0], [380.0, 240.0], [420.0, 210.0], [460.0, 240.0]],
        color: [0.9, 0.75, 0.35, 0.9], width: 2.0, fill: false,
        at: at(0) + 0.8, in_sec: 0.1, out_sec: 0.3, out_at: Some(2.5),
        draw_sec: 0.0, closed: false, ease: prism_author::EasingKind::CubicInOut, dur: 1.4,
    }));

    // ---- G1/N13：符号表扩容 + 公式逐项显影 + 就地改写 ----
    let glyphs = "ρξντχℂℝ∇⋯′⟨⟩";
    let sym_atoms: Vec<MathAtom> = glyphs.chars().enumerate().map(|(i, ch)| MathAtom {
        ch,
        x: i as f32 * 32.0,
        y: if i % 2 == 0 { 0.0 } else { 6.0 },
        size: 30.0,
        at: span(1, 0.1 + 0.07 * i as f32),
        color: if i % 3 == 0 { [0.95, 0.78, 0.35, 1.0] } else { [0.9, 0.95, 1.0, 1.0] },
    }).collect();
    tracks.push(Track::Formula(FormulaTrack {
        atoms: sym_atoms, x: 40.0, baseline_y: 150.0, reveal_sec: 0.12,
        rewrites: vec![], at: cap(1), in_sec: 0.2, out_sec: 0.4, out_at: Some(5.0),
    }));
    // xⁿ → nˣ → n⁻ˢ：未变 atom 位置完全不动，变动 atom 带 tween。
    let rewrite_atoms = vec![
        MathAtom { ch: 'x', x: 0.0, y: 0.0, size: 44.0, at: cap(2), color: [1.0, 1.0, 1.0, 1.0] },
        MathAtom { ch: 'n', x: 40.0, y: 20.0, size: 26.0, at: cap(2), color: [0.5, 0.85, 1.0, 1.0] },
        MathAtom { ch: '−', x: 30.0, y: 20.0, size: 26.0, at: TimeRef::at(100.0), color: [1.0, 0.35, 0.35, 1.0] },
    ];
    let t2 = 5.5_f32;
    tracks.push(Track::Formula(FormulaTrack {
        atoms: rewrite_atoms, x: 240.0, baseline_y: 220.0, reveal_sec: 0.12,
        rewrites: vec![
            AtomRewrite {
                index: 0, at: TimeRef::at(t2 + 0.6), dur: 0.5, ch: 'n',
                to_x: Some(40.0), to_y: Some(20.0), color: [0.5, 0.85, 1.0, 1.0],
            },
            AtomRewrite {
                index: 1, at: TimeRef::at(t2 + 0.6), dur: 0.5, ch: 'x',
                to_x: Some(0.0), to_y: Some(0.0), color: [1.0, 1.0, 1.0, 1.0],
            },
            AtomRewrite {
                index: 2, at: TimeRef::at(t2 + 1.2), dur: 0.3, ch: 's',
                to_x: Some(54.0), to_y: Some(20.0), color: [1.0, 0.35, 0.35, 1.0],
            },
        ],
        at: cap(2), in_sec: 0.2, out_sec: 0.3, out_at: Some(7.8),
    }));

    // ---- G3 手绘标注（带绘制进度，绑字幕区间）----
    let annots = vec![
        AnnotKind::Arrow { from: [70.0, 250.0], to: [300.0, 250.0], head: 12.0 },
        AnnotKind::Circle { cx: 360.0, cy: 180.0, rx: 90.0, ry: 48.0, wobble: 1.6 },
        AnnotKind::Underline { x0: 80.0, x1: 420.0, y: 285.0, wobble: 1.2 },
        AnnotKind::Magnifier { x: 430.0, y: 90.0, w: 110.0, h: 80.0, zoom: 1.8 },
        AnnotKind::Note { text: "看这里".into(), x: 260.0, y: 320.0, size: 20.0 },
    ];
    for (i, kind) in annots.into_iter().enumerate() {
        tracks.push(Track::Annot(AnnotTrack {
            kind, color: [1.0, 0.92, 0.75, 0.95], width: 2.2,
            at: span(3, 0.06 * i as f32), draw_sec: 0.5, in_sec: 0.1,
        }));
    }
    // G2 附着：跨视图连线（同一参数在两条路径上的位置相连）。
    tracks.push(Track::Attach(AttachTrack {
        targets: vec![
            AttachTarget::PathParam {
                path: vec![[40.0, 100.0], [200.0, 100.0]], param: 0.6,
            },
            AttachTarget::PathParam {
                path: vec![[40.0, 300.0], [200.0, 260.0], [360.0, 300.0]], param: 0.6,
            },
        ],
        radius: 4.0, color: [0.4, 0.9, 1.0, 1.0], link: true,
        label: Some("s".into()), font_size: 16.0,
        at: span(3, 0.3), in_sec: 0.3,
    }));

    // ---- N20 方向性入退场（取代淡入淡出；方向由参数驱动）----
    let dirs = [Direction::Left, Direction::Up, Direction::Right, Direction::Down];
    for (i, dir) in dirs.iter().enumerate() {
        tracks.push(Track::Directional(DirectionalCard {
            content: format!("第 {} 拍", i + 1),
            box_rect: [30.0 + i as f32 * 150.0, 70.0, 130.0, 40.0],
            color: [0.08, 0.11, 0.15, 0.95], text_color: [0.9, 0.95, 1.0, 1.0],
            size: 18.0, at: span(0, 0.1 * i as f32), in_sec: 0.35,
            exit_at: TimeRef::at(2.6 + i as f32 * 0.1), exit_dur: 0.4,
            dir_in: *dir, dir_out: *dir, distance: 60.0, dim_exit: true,
        }));
    }

    // ---- N14 计数驱动布局：2 → 6 → 36 ----
    let t4 = 10.0_f32;
    for (k, (n, cols)) in [(2usize, 2usize), (6, 3), (36, 6)].iter().enumerate() {
        let start = t4 + k as f32 * 0.5;
        tracks.push(Track::Count(CountTrack {
            count: *n, layout: CountLayout::Grid { cols: *cols },
            box_rect: [60.0, 70.0, 300.0, 120.0], size: if *n == 36 { 22.0 } else { 34.0 },
            color: [0.35, 0.75, 0.95, 0.95], at: TimeRef::at(start), reveal_sec: 0.4,
        }));
    }

    // ---- N15/N18 表格重填 + 逐格着色 ----
    let values: Vec<String> = (1..=12).map(|i| i.to_string()).collect();
    let states: Vec<u8> = (0..12).map(|i| if i % 3 == 0 { 1 } else { 0 }).collect();
    tracks.push(Track::Table(TableTrack {
        rows: 3, cols: 4, box_rect: [380.0, 80.0, 220.0, 120.0],
        values, states,
        palette: vec![[0.10, 0.12, 0.16, 1.0], [0.85, 0.62, 0.22, 0.9]],
        text_color: [0.95, 0.97, 1.0, 1.0], grid_color: [0.35, 0.42, 0.52, 1.0],
        font_size: 14.0, at: cap(5), reveal_sec: 0.5,
    }));

    // ---- N21 节点图 + N22 进度轴 ----
    let nodes = vec![[90.0, 110.0], [230.0, 90.0], [370.0, 130.0], [510.0, 100.0]];
    tracks.push(Track::NodeGraph(NodeGraphTrack {
        nodes, edges: vec![(0, 1), (1, 2), (2, 3)],
        labels: vec!["生成函数".into(), "解析延拓".into(), "傅里叶".into(), "留数".into()],
        radius: 8.0, node_color: [0.3, 0.8, 0.9, 1.0], edge_color: [0.6, 0.75, 0.9, 0.9],
        text_color: [0.95, 0.97, 1.0, 1.0], font_size: 13.0,
        at: cap(6), node_sec: 0.8, edge_sec: 0.7,
    }));
    tracks.push(Track::Progress(ProgressAxisTrack {
        x: 60.0, y: 40.0, w: 520.0, h: 8.0, progress: 0.78,
        chapters: vec![0.15, 0.35, 0.55, 0.75],
        fill_color: [0.3, 0.85, 0.9, 1.0], back_color: [0.12, 0.14, 0.18, 1.0],
        tick_color: [0.95, 0.8, 0.4, 1.0], at: cap(0), fill_sec: 15.0,
    }));

    // ---- G7 史料模板层（五个模板全部用占位素材，无外部二进制）----
    let hist_bgs = (
        [0.06, 0.08, 0.11, 0.96],
        [0.9, 0.78, 0.4, 1.0],
        [0.95, 0.97, 1.0, 1.0],
    );
    let templates = vec![
        HistoryTemplate::PersonCard {
            name: "黎曼".into(), years: "1826—1866".into(),
            quote: "唯一一篇数论论文".into(),
            portrait: placeholder([0.28, 0.28, 0.30, 1.0], [0.10, 0.10, 0.12, 1.0]),
        },
        HistoryTemplate::DocumentCard {
            title: "1859 · 论文首页".into(), note: "文献截图占位".into(),
            scan: placeholder([0.72, 0.68, 0.58, 1.0], [0.42, 0.40, 0.36, 1.0]),
        },
        HistoryTemplate::YearCard {
            year: "1859".into(), note: "时间锚点".into(),
        },
        HistoryTemplate::KnowledgeMap {
            nodes: vec!["生成".into(), "延拓".into(), "频谱".into(), "留数".into()],
            edges: vec![(0, 1), (1, 2), (2, 3)],
        },
        HistoryTemplate::Timeline {
            events: vec![("1859".into(), "论文".into()), ("1972".into(), "计算".into()), ("2026".into(), "纪念".into())],
        },
    ];
    for (i, template) in templates.into_iter().enumerate() {
        tracks.push(Track::History(HistoryCardTrack {
            template,
            box_rect: [40.0 + (i % 3) as f32 * 195.0, 130.0 + (i / 3) as f32 * 120.0, 180.0, 110.0],
            bg: hist_bgs.0, accent: hist_bgs.1, text_color: hist_bgs.2,
            at: span(7, 0.08 * i as f32), in_sec: 0.3,
        }));
    }

    // ---- N16 透视 + 投影：矢量层落在实拍式黑板上（占位图）----
    tracks.push(Track::Projection(ProjectionTrack {
        source: placeholder([0.10, 0.16, 0.14, 1.0], [0.05, 0.08, 0.07, 1.0]),
        quad: [[60.0, 180.0], [260.0, 196.0], [250.0, 310.0], [50.0, 296.0]],
        shadow: [8.0, 8.0], shadow_alpha: 0.45,
        at: span(7, 0.25), in_sec: 0.4,
    }));

    // ---- G4 遮罩 + 混合模式 ----
    tracks.push(Track::Composite(CompositeTrack {
        source: ImageSource::Solid([0.9, 0.35, 0.25, 0.7]),
        box_rect: [380.0, 180.0, 180.0, 110.0], blend: BlendMode::Screen,
        mask: Some(MaskShape::Ellipse([380.0, 180.0, 180.0, 110.0])),
        at: span(7, 0.45), in_sec: 0.3,
    }));

    // ---- N19 共享元素过渡（match cut 降级版）----
    tracks.push(Track::MatchCut(MatchCutTrack {
        source: ImageSource::Solid([0.35, 0.8, 0.9, 1.0]),
        from_box: [120.0, 250.0, 40.0, 40.0],
        to_box: [420.0, 120.0, 90.0, 90.0],
        at: cap(8), dur: 0.35,
    }));

    // 台本 → ClipSpec：全部 TimeRef 在此一次性解析为绝对秒数。
    let shot = Shot {
        id: "V34".into(),
        chapter: "讲画共轴 · 能力展示".into(),
        caption: Some("公式 / 标注 / 史料 / 合成，同讲同画".into()),
        duration: DUR,
        tracks,
        subtitles: script.iter().map(|&(at, dur, text)| SubtitleData {
            at, dur, text: text.to_string(),
        }.into()).collect(),
        camera: Default::default(),
        grid: Default::default(),
    };
    let mut clip = shot.to_clip_resolved(&TitleCardStyle::default(), W, H, FPS, &table);
    clip.background = Background::DeepBlack; // 深黑 #090D13，不提亮、不塑料蓝

    let mp4 = render_short(&clip);
    let path = "output/v34_showcase.mp4";
    fs::write(path, &mp4).expect("写入能力展示片失败");
    println!(
        "已生成 {path}：{}×{} / {}fps / {} 帧 / {:.1}s / {} 字节 / {} 轨",
        W, H, FPS, clip.frame_count(), DUR, mp4.len(), clip.tracks.len()
    );
}

/// 把脚本元组转成 `film::Subtitle` 的小辅助（避免闭包里类型推断歧义）。
struct SubtitleData {
    at: f32,
    dur: f32,
    text: String,
}

impl From<SubtitleData> for prism_author::film::Subtitle {
    fn from(s: SubtitleData) -> Self {
        Self { at: s.at, dur: s.dur, text: s.text }
    }
}
