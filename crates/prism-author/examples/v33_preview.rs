//! V3.3 单帧预览工具（开发期自证：出图亲眼看，不只跑测试）。
//!
//! 用法：
//! - `cargo run --release --example v33_preview -- --shot 1`  → 分镜 1 单帧；
//! - `--shot 2` / `3` / `4` / `5`；
//! - 输出 `/tmp/v33_font_preview/shot{N}.png`（1280×720 单帧，PNG 无损）。
//!   无损是刻意的：预览图的用途是"人眼看内容有没有真画出来"，
//!   有损编码的块效应会掩盖细小文字缺失，反而骗过审查。
//!
//! 每帧走**完整 author 链路**（背景 + 参数轨 + 四消费者 + 公式标注 + 字幕），
//! 因此看到的就是成片的样子，而不是测试构造的孤立方块。

use prism_author::{
    render_rgba_frames_each, AccentLine, Background, Caption, ClipSpec, FontKind, StaticText, Track,
};
use prism_mathviz::complex::Complex64;
use prism_mathviz::eval::{ParamExprDyn, ParamSource};
use prism_mathviz::param::{
    DeformKind, FormulaSource, ParamConsumer, ParamSpec, ParamTrack, PARAM_FORMULA, PARAM_S,
    PARAM_S_COMPLEX, PARAM_ZETA, PARAM_ZETA_ABS,
};
use prism_mathviz::{eval::ParamValue, zeta};
use prism_text::presets::CaptionStyle;

fn param_track(formula: &str, s0: f64) -> ParamTrack {
    let f: String = formula.to_string();
    ParamTrack::new()
        .with_param(ParamSpec::new(
            PARAM_S,
            "s",
            ParamSource::Const(ParamValue::Scalar(s0)),
        ))
        .with_expr(ParamExprDyn::new(PARAM_S, move |_ctx| ParamValue::Scalar(s0)))
        .with_expr(ParamExprDyn::new(PARAM_ZETA, |ctx| {
            let s: f64 = ctx.scalar(PARAM_S).unwrap_or(0.5);
            ParamValue::Complex(zeta(Complex64::new(0.5, s)))
        }))
        .with_expr(ParamExprDyn::new(PARAM_S_COMPLEX, |ctx| {
            let s: f64 = ctx.scalar(PARAM_S).unwrap_or(0.5);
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

fn caption(text: &str, at: f32) -> Track {
    Track::Caption(Caption {
        content: text.to_string(),
        at,
        in_sec: 0.0,
        out_sec: 0.0,
        out_at: None,
        style: CaptionStyle::default(),
    })
}

fn spec_for(shot: usize, bg: Background) -> ClipSpec {
    let mut tracks: Vec<Track> = Vec::new();
    match shot {
        1 => {
            let mut pt = param_track(r"\zeta(s)=\sum_{n=1}^{\infty}\frac{1}{n^{s}}", 2.0);
            pt.consumers.push(ParamConsumer::Axes {
                id: PARAM_S,
                rect: (60.0, 430.0, 500.0, 130.0),
            });
            pt.consumers.push(ParamConsumer::NumberHud {
                id: PARAM_ZETA_ABS,
                prefix: "|ζ(s)| = ".into(),
                decimals: 3,
                x: 900.0,
                y: 150.0,
                size: 30.0,
                color: [1.0, 0.92, 0.55, 1.0],
            });
            tracks.push(Track::Param(pt));
            tracks.push(caption("只要 s 的实部大于一，它就稳稳收敛", 0.0));
        }
        2 => {
            let mut pt = param_track(r"\zeta(s)=\prod_{p}\left(1-p^{-s}\right)^{-1}", 1.6);
            pt.consumers.push(ParamConsumer::Table {
                id: PARAM_S,
                origin: (700.0, 300.0),
                col_w: vec![120.0, 110.0, 190.0],
                row_h: 44.0,
            });
            pt.consumers.push(ParamConsumer::Axes {
                id: PARAM_S,
                rect: (60.0, 440.0, 500.0, 130.0),
            });
            tracks.push(Track::Param(pt));
            tracks.push(caption("素数像鼓点，一项一项敲出整个函数的形状", 0.0));
        }
        3 => {
            let mut pt = param_track(r"\zeta(s)=\frac{\eta(s)}{1-2^{1-s}}", 0.5);
            // domain coloring：解析延拓镜头的主视觉（§5.2 / 台本 S3）。
            pt.consumers.push(ParamConsumer::DomainColoring {
                rect: (70.0, 130.0, 760.0, 420.0),
                domain: (0.0, 1.2, 0.0, 40.0),
                cols: 96,
                rows: 72,
                func: prism_mathviz::domain_coloring::ColoringFunc::Zeta,
                zoom_from: 1.0,
                zoom_to: 1.0,
                window: (0.0, 1.0),
                frame: true,
                dim: 0.9,
            });
            tracks.push(Track::Param(pt));
            tracks.push(caption("解析延拓让函数越过实部等于一的界线", 0.0));
        }
        4 => {
            let mut pt = param_track(r"\zeta\left(\frac{1}{2}+it\right)=0", 14.134725);
            pt.consumers.push(ParamConsumer::ComplexPlaneDot {
                id: PARAM_S_COMPLEX,
                viewport: (60.0, 100.0, 520.0, 380.0, -2.0, 2.0, -1.0, 30.0),
            });
            tracks.push(Track::Param(pt));
            tracks.push(caption("非平凡零点全部落在实部等于二分之一的直线上", 0.0));
        }
        _ => {
            let mut pt = param_track(r"\left|\zeta(s)\right|\approx\frac{1}{s-1}", 1.02);
            pt.consumers.push(ParamConsumer::Axes {
                id: PARAM_S,
                rect: (80.0, 180.0, 620.0, 360.0),
            });
            pt.consumers.push(ParamConsumer::Surface3DDeform {
                id: PARAM_S,
                which: DeformKind::Amplitude,
                rect: (700.0, 140.0, 500.0, 320.0),
            });
            tracks.push(Track::Param(pt));
            tracks.push(caption("越靠近它，函数值的模长越是直冲而上", 0.0));
        }
    }
    tracks.insert(
        0,
        Track::Static(StaticText {
            content: "ζ 的肖像".into(),
            font: FontKind::Bold,
            size: 40.0,
            color: [0.86, 0.94, 1.0, 1.0],
            at: 0.0,
            in_sec: 0.0,
            letter_spacing: 4.0,
            y: 84.0,
            out_sec: 0.0,
            out_at: None,
            center_x: None,
        }),
    );
    tracks.insert(
        1,
        Track::Accent(AccentLine {
            center_x: 640.0,
            y: 104.0,
            w: 520.0,
            h: 2.0,
            color: [0.30, 0.75, 0.95, 0.75],
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
        }),
    );
    ClipSpec {
        width: 1280,
        height: 720,
        fps: 30,
        duration: 1.0 / 30.0,
        background: bg,
        jpeg_quality: 92,
        tracks,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg_val = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let shot: usize = arg_val("--shot")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    // 背景选择：darkglow（默认，旧观感）/ deepblack（近纯黑，V3.3 视觉裁定）。
    let bg = match arg_val("--bg").as_deref() {
        Some("deepblack") => Background::DeepBlack,
        _ => Background::DarkGlow,
    };
    let out_dir = arg_val("--out").unwrap_or_else(|| "/tmp/v33_font_preview".to_string());
    std::fs::create_dir_all(&out_dir).expect("建预览目录");
    let spec = spec_for(shot, bg);
    let mut done = false;
    render_rgba_frames_each(&spec, |rgba| {
        if done {
            return;
        }
        done = true;
        let png = prism_io::encode_png_view(rgba, spec.width, spec.height);
        // 命名：deepblack 用 t10/t70/t130 语义（shot 1/3/5），否则沿用 shot{N}。
        let name = match (bg_kind(&spec.background), shot) {
            (BgKind::DeepBlack, 1) => "t10".to_string(),
            (BgKind::DeepBlack, 3) => "t70".to_string(),
            (BgKind::DeepBlack, 5) => "t130".to_string(),
            _ => format!("shot{shot}"),
        };
        let path = format!("{out_dir}/{name}.png");
        std::fs::write(&path, &png).expect("写预览图失败");
        eprintln!("预览图已写出：{path}（{} 字节）", png.len());
    });
    assert!(done, "必须产出至少一帧");
}

#[derive(PartialEq)]
enum BgKind {
    DarkGlow,
    DeepBlack,
}

fn bg_kind(bg: &Background) -> BgKind {
    match bg {
        Background::DeepBlack => BgKind::DeepBlack,
        _ => BgKind::DarkGlow,
    }
}
