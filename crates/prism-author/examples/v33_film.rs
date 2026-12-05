//! V3.3 验收样片出片（架构 §7.2 台本；5 段 × 30s = 150s / 1280×720 / 30fps / 4500 帧）。
//!
//! 用法：`cargo run --release --example v33_film` → 工作区根 `v33_film.mp4`。
//!
//! 出片链路（避免 4500 帧 RGBA 全驻留 ~16GB）：
//! `Storyboard.render_frames_each` 逐帧回调 → `encode_jpeg_color` 逐帧编码
//! → `write_mp4_jpeg_color` 一次性封装（JPEG 帧 ~几百 MB，可控）。
//! 与 V3.2 `write_mp4_from_jpegs` 同口径；纯视觉、无音频（架构 Q5）。
//!
//! 确定性：同 Storyboard 两跑帧序列 sha256 一致（tests/v33_film.rs 判据⑥自证）。

use prism_author::{
    Background, CameraEase, CameraMove, ComposeGrid, Shot, Storyboard, Subtitle, Track,
};
use prism_mathviz::domain_coloring::ColoringFunc;
use prism_mathviz::eval::{ParamExprDyn, ParamSource};
use prism_mathviz::param::{
    DeformKind, FormulaSource, ParamConsumer, ParamSpec, ParamTrack, PARAM_FORMULA, PARAM_S,
    PARAM_S_COMPLEX, PARAM_ZETA, PARAM_ZETA_ABS,
};
use prism_mathviz::{complex::Complex64, eval::ParamValue, zeta};
use prism_mux::jpeg::JpegTables;
use prism_mux::mp4::write_mp4_from_jpegs;
use prism_mux::{JpegConfig, TrackSpec};

/// 每镜头共用：s → ζ(s)、|ζ(s)|、公式串（同源 eval）。
fn param_track(formula: &str, s0: f64) -> ParamTrack {
    let f: String = formula.to_string();
    ParamTrack::new()
        .with_param(ParamSpec::new(PARAM_S, "s", ParamSource::Const(ParamValue::Scalar(s0))))
        .with_expr(ParamExprDyn::new(PARAM_S, move |_ctx| ParamValue::Scalar(s0)))
        .with_expr(ParamExprDyn::new(PARAM_ZETA, |ctx| {
            let s = ctx.scalar(PARAM_S).unwrap_or(0.5);
            ParamValue::Complex(zeta(Complex64::new(0.5, s)))
        }))
        .with_expr(ParamExprDyn::new(PARAM_S_COMPLEX, |ctx| {
            let s = ctx.scalar(PARAM_S).unwrap_or(0.5);
            ParamValue::Complex(Complex64::new(0.5, s))
        }))
        .with_expr(ParamExprDyn::new(PARAM_ZETA_ABS, |ctx| {
            let z = ctx.complex(PARAM_ZETA).unwrap_or(Complex64::ZERO);
            ParamValue::Scalar(prism_math::det_scalar::det_sqrt(z.re * z.re + z.im * z.im))
        }))
        .with_expr(ParamExprDyn::new(PARAM_FORMULA, move |_ctx| {
            ParamValue::Formula(f.clone())
        }))
        .with_consumer(ParamConsumer::FormulaBadge {
            source: FormulaSource::FromParam(PARAM_FORMULA),
            x: 60.0,
            y: 660.0,
            size: 30.0,
            color: [0.86, 0.94, 1.0, 1.0],
        })
}

/// §7.2 台本分镜时长：0–28 / 28–58 / 58–90 / 90–120 / 120–150，合计 150s。
const SHOT_DURATIONS: [f32; 5] = [28.0, 30.0, 32.0, 30.0, 30.0];

fn captions(lines: &[&str]) -> Vec<Subtitle> {
    lines
        .iter()
        .enumerate()
        .map(|(i, text)| Subtitle {
            at: 3.0 + i as f32 * 9.0,
            dur: 8.0,
            text: text.to_string(),
        })
        .collect()
}

fn storyboard() -> Storyboard {
    // S1 · 定义：主公式 + 坐标轴 + HUD（青）。
    let mut s1 = param_track(r"\zeta(s)=\sum_{n=1}^{\infty}\frac{1}{n^{s}}", 2.0);
    s1.consumers.push(ParamConsumer::Axes {
        id: PARAM_S,
        rect: (60.0, 430.0, 500.0, 130.0),
    });
    s1.consumers.push(ParamConsumer::NumberHud {
        id: PARAM_ZETA_ABS,
        prefix: "|ζ(s)| = ".into(),
        decimals: 3,
        x: 900.0,
        y: 150.0,
        size: 30.0,
        color: [0.21, 0.85, 0.95, 1.0],
    });

    // S2 · 欧拉乘积：∏ + 数表 + 收敛曲线（金）。
    let mut s2 = param_track(r"\zeta(s)=\prod_{p}\left(1-p^{-s}\right)^{-1}", 1.6);
    s2.consumers.push(ParamConsumer::Table {
        id: PARAM_S,
        origin: (700.0, 300.0),
        col_w: vec![120.0, 110.0, 190.0],
        row_h: 44.0,
    });
    s2.consumers.push(ParamConsumer::Axes {
        id: PARAM_S,
        rect: (60.0, 440.0, 500.0, 130.0),
    });

    // S3 · 解析延拓：domain coloring 主镜头（紫）。
    let mut s3 = param_track(r"\zeta(s)=\frac{\eta(s)}{1-2^{1-s}}", 0.5);
    s3.consumers.push(ParamConsumer::DomainColoring {
        rect: (70.0, 130.0, 760.0, 420.0),
        domain: (0.0, 1.2, 0.0, 40.0),
        cols: 96,
        rows: 72,
        func: ColoringFunc::Zeta,
        zoom_from: 1.15,
        zoom_to: 1.0,
        window: (0.0, 30.0),
        frame: true,
        dim: 0.9,
    });

    // S4 · 临界线：复平面全要素 + 零点 + 公式（青）。
    let mut s4 = param_track(r"\zeta\left(\frac{1}{2}+it\right)=0", 14.134725);
    s4.consumers.push(ParamConsumer::ComplexPlaneDot {
        id: PARAM_S_COMPLEX,
        viewport: (60.0, 100.0, 520.0, 380.0, -2.0, 2.0, -1.0, 30.0),
    });

    // S5 · 极点：双曲曲线 + 曲面 + HUD（金）。
    let mut s5 = param_track(r"\left|\zeta(s)\right|\approx\frac{1}{s-1}", 1.02);
    s5.consumers.push(ParamConsumer::Axes {
        id: PARAM_S,
        rect: (80.0, 180.0, 620.0, 360.0),
    });
    s5.consumers.push(ParamConsumer::Surface3DDeform {
        id: PARAM_S,
        which: DeformKind::Amplitude,
        rect: (700.0, 140.0, 500.0, 320.0),
    });

    let specs = [
        ("S1", "黎曼 ζ 函数", "级数的定义", s1),
        ("S2", "欧拉乘积", "素数即节奏", s2),
        ("S3", "解析延拓", "越过收敛墙", s3),
        ("S4", "临界线", "零点都在中央", s4),
        ("S5", "极点", "趋向发散", s5),
    ];
    let subs = [
        vec!["当实部大于一，级数稳稳收敛", "第一项是一，其后逐项递减"],
        vec!["素数写出唯一的乘积", "每一项都小于一又趋近一"],
        vec!["延拓越过那条墙", "函数依然有定义"],
        vec!["所有非平凡零点都在中央", "虚部逐一升高"],
        vec!["当 s 趋近一，函数值直冲而上", "极点就在那里"],
    ];

    let mut shots = Vec::new();
    for (i, (id, chapter, intro, pt)) in specs.into_iter().enumerate() {
        let cam = if i == 2 {
            CameraMove::Zoom { from: 1.15, to: 1.0, ease: CameraEase::CubicInOut }
        } else if i == 3 {
            CameraMove::Pan {
                from: (0.0, 0.0),
                to: (0.0, 30.0),
                ease: CameraEase::Linear,
            }
        } else {
            CameraMove::Zoom { from: 1.0, to: 0.88, ease: CameraEase::CubicInOut }
        };
        shots.push(Shot {
            id: id.into(),
            chapter: chapter.into(),
            caption: Some(intro.into()),
            duration: SHOT_DURATIONS[i],
            tracks: vec![Track::Param(pt)],
            subtitles: captions(&subs[i]),
            camera: cam,
            grid: ComposeGrid::default(),
        });
    }
    Storyboard {
        title: "黎曼 ζ 函数".into(),
        shots,
        transitions: Vec::new(),
        trans_sec: 0.0, // 切镜，不吞帧 ⇒ 4500 帧精确（判据①）
        // V3.3 视觉裁定：近纯黑背景，去掉 DarkGlow 的冷青辉光（"蓝色塑料感"）。
        background: Some(Background::DeepBlack),
    }
}

fn main() {
    let sb = storyboard();
    let clips = sb.to_clips();
    let total_frames: usize = clips.iter().map(|c| c.frame_count()).sum();
    eprintln!(
        "[V3.3 出片] {} 段 / {} 帧 / {}×{} @{}fps / {:.1}s",
        clips.len(),
        total_frames,
        clips[0].width,
        clips[0].height,
        clips[0].fps,
        clips.iter().map(|c| c.duration).sum::<f32>()
    );

    // 逐帧渲染 → JPEG 编码（避免 RGBA 全驻留）。
    let mut jpegs: Vec<Vec<u8>> = Vec::with_capacity(total_frames);
    let cfg = JpegConfig { quality: 90, grayscale: false };
    let tables = JpegTables::new(cfg.quality);
    let mut n = 0usize;
    sb.render_frames_each(|rgba| {
        let jpeg = prism_mux::jpeg::encode_jpeg_color_with_tables(rgba, 1280, 720, &tables)
            .expect("逐帧 JPEG 编码");
        jpegs.push(jpeg);
        n += 1;
        if n % 300 == 0 {
            eprintln!("[V3.3 出片] 已完成 {n}/{total_frames} 帧");
        }
    });
    assert_eq!(jpegs.len(), total_frames, "帧数须精确（零丢帧）");

    // jpegs 已是编码后的 MJPEG 样本：必须走 write_mp4_from_jpegs 封装，
    // write_mp4_jpeg_color 的接口吃的是 RGBA 帧（会再编码一次）。
    let mp4 = write_mp4_from_jpegs(
        &jpegs,
        TrackSpec { width: 1280, height: 720, fps: 30 },
        None,
        0,
        0,
    )
    .expect("MP4 封装失败");
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../v33_film.mp4");
    std::fs::write(&out, &mp4).expect("写 v33_film.mp4 失败");
    eprintln!("[V3.3 出片] 完成：{}（{} 字节）", out.display(), mp4.len());
}
