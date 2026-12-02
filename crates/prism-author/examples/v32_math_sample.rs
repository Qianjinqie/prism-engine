//! V3.2 验收样片入口：150s / 1280×720 / 30fps / 4500 帧。
//!
//! 样片内容走完整 author 联动链路：每帧只求值一次 `EvalContext`，复平面动点、
//! 数字 HUD、公式标注、Surface3D 变形四个消费者只读同一个上下文快照。
//! 长片走逐帧 RGBA8 回调，逐帧编码 JPEG 后再封装 MP4，不驻留 16GB RGBA 帧序列。
//! 不使用 `output/` / `dist/` / `gallery.png`，产物默认写到工作区根目录。
//!
//! 用法：
//! - `cargo run --release --example v32_math_sample`：生成完整验收样片；
//! - `cargo run --release --example v32_math_sample -- --hash-probe`：
//!   生成两支小型 V3.2 出片，用于 sha256 一致性核对。

use prism_author::{
    render_rgba_frames_each, render_short, AccentLine, Background, ClipSpec, FontKind, StaticText,
    Track,
};
use prism_mathviz::complex::Complex64;
use prism_mathviz::eval::{ParamExprDyn, ParamSource};
use prism_mathviz::param::{
    DeformKind, FormulaSource, ParamConsumer, ParamSpec, ParamTrack, PARAM_FORMULA,
    PARAM_FORMULA_MATRIX, PARAM_S, PARAM_S_COMPLEX, PARAM_ZETA, PARAM_ZETA_ABS,
};
use prism_mathviz::{eval::ParamValue, zeta};
use prism_mux::jpeg::{encode_jpeg_color_with_tables, JpegTables};
use prism_mux::mp4::{write_mp4_from_jpegs, TrackSpec};

/// 构造 V3.2 参数轨：一个参数源 + 三个派生表达式 + 四类消费者。
///
/// 求值顺序由 `exprs` 切片顺序固定：`s` → `ζ(s)` / 公式串；消费者只读结果，
/// 不各自重新求值，也不依赖时钟、随机或外部状态。
fn v32_track() -> ParamTrack {
    ParamTrack::new()
        .with_param(ParamSpec::new(
            PARAM_S,
            "s",
            ParamSource::Const(ParamValue::Scalar(0.0)),
        ))
        .with_expr(ParamExprDyn::new(PARAM_S, |ctx| {
            // 150s 内 s 从 0.5 线性走到 6.5（纯函数，无隐藏状态）。
            let u: f64 = (ctx.time % 150.0) / 150.0;
            ParamValue::Scalar(0.5 + 6.0 * u)
        }))
        .with_expr(ParamExprDyn::new(PARAM_ZETA, |ctx| {
            let s: f64 = ctx.scalar(PARAM_S).unwrap_or(0.5);
            ParamValue::Complex(zeta(Complex64::new(s, 1.0)))
        }))
        .with_expr(ParamExprDyn::new(PARAM_S_COMPLEX, |ctx| {
            let s: f64 = ctx.scalar(PARAM_S).unwrap_or(0.5);
            ParamValue::Complex(Complex64::new(s, 1.0))
        }))
        .with_expr(ParamExprDyn::new(PARAM_ZETA_ABS, |ctx| {
            let z = ctx.complex(PARAM_ZETA).unwrap_or(Complex64::ZERO);
            ParamValue::Scalar(prism_math::det_scalar::det_sqrt(z.re * z.re + z.im * z.im))
        }))
        .with_expr(ParamExprDyn::new(PARAM_FORMULA, |ctx| {
            let n: i32 = ctx.scalar(PARAM_S).unwrap_or(1.0).round().clamp(1.0, 6.0) as i32;
            ParamValue::Formula(format!(
                r"Z(s)=\sum_{{n=1}}^{{\infty}}\frac{{1}}{{n^{{{n}}}}}+\left(\int_{{0}}^{{\infty}}x^{{{n}}}dx\right)+\arg s"
            ))
        }))
        .with_expr(ParamExprDyn::new(PARAM_FORMULA_MATRIX, |ctx| {
            let n: i32 = ctx.scalar(PARAM_S).unwrap_or(1.0).round().clamp(1.0, 6.0) as i32;
            ParamValue::Formula(format!(
                r"\begin{{matrix}}\sqrt{{{n}}}&\left(\int_{{0}}^{{\infty}}x^{{{n}}}dx\right)\\\arg s&{n}^{{2}}\end{{matrix}}"
            ))
        }))
        .with_consumer(ParamConsumer::ComplexPlaneDot {
            id: PARAM_S_COMPLEX,
            viewport: (40.0, 90.0, 430.0, 320.0, -2.0, 2.0, -2.0, 16.0),
        })
        .with_consumer(ParamConsumer::Axes {
            id: PARAM_S,
            rect: (40.0, 430.0, 430.0, 120.0),
        })
        .with_consumer(ParamConsumer::FormulaBadge {
            source: FormulaSource::FromParam(PARAM_FORMULA),
            x: 40.0,
            y: 680.0,
            size: 24.0,
            color: [0.86, 0.94, 1.0, 1.0],
        })
        .with_consumer(ParamConsumer::FormulaBadge {
            source: FormulaSource::FromParam(PARAM_FORMULA_MATRIX),
            x: 690.0,
            y: 680.0,
            size: 22.0,
            color: [0.78, 0.90, 1.0, 1.0],
        })
        .with_consumer(ParamConsumer::NumberHud {
            id: PARAM_S,
            prefix: "s = ".into(),
            decimals: 3,
            x: 980.0,
            y: 125.0,
            size: 28.0,
            color: [1.0, 0.92, 0.55, 1.0],
        })
        .with_consumer(ParamConsumer::Table {
            id: PARAM_S,
            origin: (700.0, 420.0),
            col_w: vec![120.0, 110.0, 220.0],
            row_h: 44.0,
        })
        .with_consumer(ParamConsumer::Surface3DDeform {
            id: PARAM_S,
            which: DeformKind::Amplitude,
            rect: (700.0, 110.0, 540.0, 290.0),
        })
}

/// 构造完整 150s 验收片规格（30fps × 150s = 4500 帧）。
fn sample_spec() -> ClipSpec {
    ClipSpec {
        width: 1280,
        height: 720,
        fps: 30,
        duration: 150.0,
        background: Background::DarkGlow,
        jpeg_quality: 86,
        tracks: vec![
            Track::Static(StaticText {
                content: "V3.2 MATH EXPRESSION LAYER / 150s".into(),
                font: FontKind::Regular,
                size: 30.0,
                color: [0.55, 0.82, 0.95, 0.9],
                at: 0.0,
                in_sec: 0.0,
                letter_spacing: 3.0,
                y: 64.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
            }),
            Track::Static(StaticText {
                content: "ZETA FLOW - ONE EVALCONTEXT - FOUR CONSUMERS".into(),
                font: FontKind::Regular,
                size: 22.0,
                color: [0.70, 0.76, 0.88, 0.8],
                at: 0.0,
                in_sec: 0.0,
                letter_spacing: 2.0,
                y: 100.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
            }),
            Track::Accent(AccentLine {
                center_x: 640.0,
                y: 124.0,
                w: 760.0,
                h: 2.0,
                color: [0.30, 0.75, 0.95, 0.75],
                at: 0.0,
                in_sec: 0.0,
                out_sec: 0.0,
                out_at: None,
            }),
            Track::Param(v32_track()),
        ],
    }
}

/// 小型一致性探针：同一 V3.2 参数轨连续出片两次，供外部 sha256sum 核对。
fn hash_probe() {
    let spec = ClipSpec {
        width: 160,
        height: 100,
        fps: 2,
        duration: 0.5,
        background: Background::DarkGlow,
        jpeg_quality: 82,
        tracks: vec![Track::Param(v32_track())],
    };
    let a = render_short(&spec);
    let b = render_short(&spec);
    std::fs::write("/workspace/media-engine/v32_hash_probe_a.mp4", &a)
        .expect("写入 hash 探针 A 失败");
    std::fs::write("/workspace/media-engine/v32_hash_probe_b.mp4", &b)
        .expect("写入 hash 探针 B 失败");
    eprintln!(
        "V3.2 hash 探针完成：A={} 字节，B={} 字节，逐字节一致={}",
        a.len(),
        b.len(),
        a == b
    );
}

fn main() {
    if std::env::args().any(|a| a == "--preview") {
        let mut spec = sample_spec();
        spec.duration = 0.1;
        let mp4 = render_short(&spec);
        std::fs::write("/workspace/media-engine/v32_fixed_preview.mp4", &mp4)
            .expect("写入 V3.2 预览片失败");
        eprintln!("V3.2 预览片完成：{} 字节", mp4.len());
        return;
    }
    if std::env::args().any(|a| a == "--hash-probe") {
        hash_probe();
        return;
    }

    const EXPECTED_FRAMES: usize = 4500;
    let spec = sample_spec();
    assert_eq!(spec.frame_count(), EXPECTED_FRAMES, "验收样片必须正好 4500 帧");

    // 逐帧渲染 → 逐帧 JPEG，避免 1280×720×4500×4 ≈ 16.6GB RGBA 驻留。
    let tables = JpegTables::new(spec.jpeg_quality);
    let mut jpegs: Vec<Vec<u8>> = Vec::with_capacity(EXPECTED_FRAMES);
    render_rgba_frames_each(&spec, |rgba| {
        let jpeg = encode_jpeg_color_with_tables(rgba, spec.width, spec.height, &tables)
            .expect("JPEG 逐帧编码失败");
        jpegs.push(jpeg);
        if jpegs.len() % 900 == 0 {
            eprintln!("V3.2 样片已编码 {} / {} 帧", jpegs.len(), EXPECTED_FRAMES);
        }
    });
    assert_eq!(jpegs.len(), EXPECTED_FRAMES, "逐帧回调必须产出 4500 帧");

    let mp4 = write_mp4_from_jpegs(
        &jpegs,
        TrackSpec {
            width: spec.width,
            height: spec.height,
            fps: spec.fps,
        },
        None,
        0,
        0,
    )
    .expect("MP4 封装失败");
    let out = std::env::args()
        .nth(1)
        .filter(|p| !p.starts_with('-'))
        .unwrap_or_else(|| "/workspace/media-engine/v32_math_sample.mp4".into());
    std::fs::write(&out, &mp4).expect("写入 V3.2 验收样片失败");
    eprintln!(
        "V3.2 验收样片完成：{}（{} 字节），1280×720 @30fps，{} 帧 / {:.1}s",
        out,
        mp4.len(),
        EXPECTED_FRAMES,
        EXPECTED_FRAMES as f64 / 30.0
    );
}
