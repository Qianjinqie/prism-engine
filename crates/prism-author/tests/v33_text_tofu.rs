//! V3.3 阻断性 bug 回归：静态文本路径的 ζ 不得再画成带叉方框。
//!
//! 背景：v33_film.mp4 抽帧 t=10s 的大标题「黎曼 ζ 函数」与右上数值
//! 「|ζ(s)| = 0.540」里 ζ 是 tofu，而同帧公式路径的 ζ/∑ 正常。根因是
//! `Track::Static` / `NumberHud` / `Caption` 只查 PrismSansSC（无 U+03B6）。
//! 本文件给四重门禁：
//! 1. 静态 ζ 的像素须与字体回退链解析出的 ζ 轮廓一致；
//! 2. 同一断言在「纯 PrismSansSC 旧路径」下必须变红（catch_unwind 反证）；
//! 3. 全部文本源（Static/Kinetic/Typewriter/Caption/Counter/NumberHud）用字命中回退链；
//! 4. θ/∑/∏/∞/√/± 等非 ASCII 字符逐一确认不是 .notdef 方框。

use std::panic::{catch_unwind, AssertUnwindSafe};

use prism_author::easing::EasingKind;
use prism_author::{
    build_text_font_set, render_rgba_frames_each, Background, Caption, ClipSpec, CounterText,
    FontKind, KineticText, StaticText, Track, TypewriterText,
};
use prism_io::Fbuf16F;
use prism_mathviz::eval::{ParamSource, ParamValue};
use prism_mathviz::param::{
    ParamConsumer, ParamSpec, ParamTrack, PARAM_S, PARAM_ZETA_ABS,
};
use prism_text::layout::{layout_text, Align, TextParams};
use prism_text::presets::CaptionStyle;
use prism_text::raster::{draw_glyphs, render_glyph};
use prism_text::text_fallback::layout_text_with_fontset;
use prism_text::{font_regular, FontSet, GlyphOrigin, FONT_REGULAR};

const SIZE: f32 = 48.0;
const W: u32 = 256;
const H: u32 = 128;
const CENTER_X: f32 = 128.0;
const BASELINE_Y: f32 = 88.0;

/// 与 author 出片**完全同构**的文本回退链：正体字体槽 0 + 用户字体 + 内置兜底。
/// 必须复用出片路径的 `build_text_font_set`，否则装 LM Math 时出片的 ζ 来自
/// LM（Chain(1)），而测试若只装内置兜底会拿到另一套字形，像素口径分叉。
fn text_set() -> FontSet {
    build_text_font_set("PrismSansSC-Regular", FONT_REGULAR)
}

/// 纯旧路径字体链：**故意不含** ζ，用于反证。
fn legacy_set() -> FontSet {
    let mut set = FontSet::new();
    set.push_bytes("PrismSansSC-Regular", FONT_REGULAR.to_vec()).unwrap();
    set
}

fn params() -> TextParams {
    TextParams {
        font_size: SIZE,
        align: Align::Center,
        max_width: f32::INFINITY,
        ..TextParams::default()
    }
}

fn bright_mask(frame: &[u8], w: u32, h: u32) -> Vec<bool> {
    (0..h as usize)
        .flat_map(|y| (0..w as usize).map(move |x| (y, x)))
        .map(|(y, x)| {
            let i = (y * w as usize + x) * 4;
            frame[i] > 200 && frame[i + 1] > 200 && frame[i + 2] > 200
        })
        .collect()
}

/// 用 author 的真实 Track::Static 渲染单字，返回整帧亮像素掩码。
fn render_author_static(text: &str) -> Vec<bool> {
    let spec = ClipSpec {
        width: W,
        height: H,
        fps: 1,
        duration: 1.0,
        background: Background::Gradient {
            top: [0.0, 0.0, 0.0],
            bottom: [0.0, 0.0, 0.0],
        },
        jpeg_quality: 90,
        tracks: vec![Track::Static(StaticText {
            content: text.to_string(),
            font: FontKind::Regular,
            size: SIZE,
            color: [1.0, 1.0, 1.0, 1.0],
            at: 0.0,
            in_sec: 0.0,
            letter_spacing: 0.0,
            y: BASELINE_Y,
            out_sec: 0.0,
            out_at: None,
            center_x: Some(CENTER_X),
        })],
    };
    let mut out = Vec::new();
    render_rgba_frames_each(&spec, |f| out = f.to_vec());
    bright_mask(&out, W, H)
}

/// 旧静态路径（纯 PrismSansSC）单字渲染：ζ 会落到 gid 0 的带叉方框。
fn render_legacy_static(text: &str) -> Vec<bool> {
    let font = font_regular();
    let layout = layout_text(&font, text, &params());
    let mut fb = Fbuf16F::new(W, H);
    let scale = SIZE / font.units_per_em() as f32;
    let asc = font.ascender() as f32 * scale;
    let dx = CENTER_X - layout.width * 0.5;
    let dy = BASELINE_Y - asc;
    let mut cache = prism_text::cache::GlyphCache::new();
    draw_glyphs(&mut fb, &font, &layout.glyphs, SIZE, [1.0, 1.0, 1.0, 1.0], dx, dy, &mut cache);
    let frame = fb.to_framebuffer().pixels;
    bright_mask(&frame, W, H)
}

/// 回退链解析出的 ζ 字形「应有的墨迹」在目标帧里的掩码。
fn expected_zeta_mask() -> Vec<bool> {
    let set = text_set();
    let mut out = vec![false; (W as usize) * (H as usize)];
    let layout = layout_text_with_fontset(&set, &font_regular(), "ζ", &params()).unwrap();
    let font = font_regular();
    let scale = SIZE / font.units_per_em() as f32;
    let asc = font.ascender() as f32 * scale;
    let dx = CENTER_X - layout.layout.width * 0.5;
    let dy = BASELINE_Y - asc;
    let g = &layout.layout.glyphs[0];
    let rg = &layout.resolved_by_char[g.index];
    assert!(
        matches!(rg.origin, GlyphOrigin::Chain(_)),
        "ζ 必须来自字体回退链（用户字体或内置兜底），而非手绘残余"
    );
    let bmp = set.render(rg, SIZE).unwrap();
    let pen_x = (g.x + dx).floor() as i64 + bmp.left as i64;
    let baseline = (g.y + dy).floor() as i64 + bmp.top as i64;
    for by in 0..bmp.height as usize {
        for bx in 0..bmp.width as usize {
            // 与 bright_mask 同口径：纯黑背景 + 白字 blend 后 RGB≈alpha，
            // bright_mask 取 >200，这里也必须取 >200，两端才可逐位比较。
            if bmp.alpha[by * bmp.width as usize + bx] <= 200 {
                continue;
            }
            let x = pen_x + bx as i64;
            let y = baseline + by as i64;
            if x >= 0 && x < W as i64 && y >= 0 && y < H as i64 {
                out[y as usize * W as usize + x as usize] = true;
            }
        }
    }
    out
}

/// 被测断言：实际亮像素必须覆盖期望 ζ 墨迹的绝大多数，且不得等于 tofu。
fn assert_not_tofu(actual: &[bool], expected: &[bool]) {
    let expected_n: usize = expected.iter().filter(|&&v| v).count();
    assert!(expected_n > 50, "ζ 期望墨迹不得为空");
    let covered: usize = expected
        .iter()
        .zip(actual.iter())
        .filter(|(e, a)| **e && **a)
        .count();
    let ratio = covered as f64 / expected_n as f64;
    assert!(ratio > 0.80, "ζ 墨迹覆盖率 {ratio:.3} 过低：仍可能是 tofu");
    let tofu = render_legacy_static("ζ");
    assert_ne!(*actual, tofu, "ζ 像素不得等于纯 PrismSansSC 的 tofu 图案");
}

#[test]
fn static_zeta_matches_fallback_glyph_not_tofu() {
    let actual = render_author_static("ζ");
    let expected = expected_zeta_mask();
    assert_not_tofu(&actual, &expected);
}

#[test]
fn pure_regular_path_makes_zeta_assertion_go_red() {
    // 反证：把静态路径的字体源切回纯 PrismSansSC（无 ζ），同一条断言必须 panic。
    // 切回修复后的回退链则上一条测试为绿。这里只验证「断言有鉴别力」，
    // 不代表旧路径可接受。
    let expected = expected_zeta_mask();
    let legacy = render_legacy_static("ζ");
    let failed = catch_unwind(AssertUnwindSafe(|| assert_not_tofu(&legacy, &expected))).is_err();
    assert!(failed, "纯 PrismSansSC 下 ζ tofu 断言必须变红");
    assert!(legacy_set().resolve_glyph('ζ').is_err(), "反证字体链确实不含 ζ");
}

#[test]
fn changing_zeta_to_theta_changes_rendered_static_pixels() {
    let a = render_author_static("ζ");
    let b = render_author_static("θ");
    assert_ne!(a, b, "把标题用字从 ζ 改成 θ 必须改变画面（端到端有鉴别力）");
}

#[test]
fn all_static_text_sources_are_covered_by_fallback_chain() {
    let set = text_set();
    let mut texts: Vec<String> = Vec::new();

    let mut pt = ParamTrack::new()
        .with_param(ParamSpec::new(PARAM_S, "s", ParamSource::Const(ParamValue::Scalar(2.0))))
        .with_consumer(ParamConsumer::NumberHud {
            id: PARAM_ZETA_ABS,
            prefix: "|ζ(s)| = ".into(),
            decimals: 3,
            x: 900.0,
            y: 150.0,
            size: 30.0,
            color: [0.2, 0.8, 0.9, 1.0],
        });
    pt.at = 0.0;
    pt.in_sec = 0.0;
    pt.out_sec = 0.0;
    pt.out_at = None;

    let clip = ClipSpec {
        width: 1280,
        height: 720,
        fps: 30,
        duration: 1.0,
        background: Background::DarkGlow,
        jpeg_quality: 90,
        tracks: vec![
            Track::Static(StaticText {
                content: "黎曼 ζ 函数与临界线".into(),
                font: FontKind::Bold,
                size: 40.0,
                color: [1.0; 4],
                at: 0.0,
                in_sec: 0.0,
                letter_spacing: 1.0,
                y: 84.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
            }),
            Track::Kinetic(KineticText {
                content: "ζ 函数的解析延拓".into(),
                font: FontKind::Regular,
                size: 40.0,
                color: [1.0; 4],
                stagger: 0.02,
                per_char: 0.1,
                easing: EasingKind::Linear,
                scale_from: 1.0,
                rise_px: 0.0,
                y: 140.0,
                at: 0.0,
                in_sec: 0.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
            }),
            Track::Typewriter(TypewriterText {
                content: "ζ(s) 的非平凡零点".into(),
                font: FontKind::Regular,
                size: 30.0,
                color: [1.0; 4],
                letter_spacing: 0.0,
                cps: 0.0,
                cursor: false,
                cursor_blink_hz: 0.0,
                at: 0.0,
                in_sec: 0.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
                y: 200.0,
            }),
            Track::Caption(Caption {
                content: "函数 ζ(s) 在临界线附近的零点分布".into(),
                at: 0.0,
                in_sec: 0.0,
                out_sec: 0.0,
                out_at: None,
                style: CaptionStyle::default(),
            }),
            Track::Counter(CounterText {
                prefix: "ζ = ".into(),
                from: 0.0,
                to: 1.0,
                at: 0.0,
                dur_sec: 0.0,
                easing: EasingKind::Linear,
                decimals: 3,
                font: FontKind::Regular,
                size: 28.0,
                color: [1.0; 4],
                center_x: Some(900.0),
                y: 150.0,
                letter_spacing: 0.0,
                in_sec: 0.0,
                out_sec: 0.0,
                out_at: None,
                value_at: None,
            }),
            Track::Param(pt),
        ],
    };

    for track in &clip.tracks {
        match track {
            Track::Static(s) => texts.push(s.content.clone()),
            Track::Kinetic(k) => texts.push(k.content.clone()),
            Track::Typewriter(t) => texts.push(t.content.clone()),
            Track::Caption(c) => texts.push(c.content.clone()),
            Track::Counter(c) => texts.push(format!("{}0.540", c.prefix)),
            Track::Param(pt) => {
                for c in &pt.consumers {
                    if let ParamConsumer::NumberHud { prefix, .. } = c {
                        texts.push(format!("{prefix}0.540"));
                    }
                }
            }
            _ => {}
        }
    }

    let mut checked = 0usize;
    for text in texts {
        for ch in text.chars().filter(|c| !c.is_whitespace()) {
            set.resolve_glyph(ch).unwrap_or_else(|e| {
                panic!("文本源字符 '{ch}'（U+{:04X}）未被任何字体覆盖：{e}", ch as u32)
            });
            checked += 1;
        }
    }
    assert!(checked >= 50, "覆盖断言须实际检查足够字符，实得 {checked}");
}

#[test]
fn other_non_ascii_static_symbols_are_not_notdef() {
    let set = text_set();
    let tofu = render_glyph(&font_regular(), 0, SIZE);
    for ch in ['ζ', 'θ', '∑', '∏', '∞', '√', '±'] {
        let rg = set.resolve_glyph(ch).unwrap_or_else(|e| panic!("{ch} 未覆盖：{e}"));
        assert_ne!(rg.gid, 0, "{ch} 不得解析为 .notdef");
        let bmp = set.render(&rg, SIZE).unwrap();
        assert!(bmp.alpha.iter().any(|&a| a > 0), "{ch} 渲染为空");
        assert_ne!(bmp.alpha, tofu.alpha, "{ch} 不得等于 .notdef 带叉方框");
        eprintln!("[V3.3 tofu 自检] {ch}: gid={}, origin={:?}", rg.gid, rg.origin);
    }
}
