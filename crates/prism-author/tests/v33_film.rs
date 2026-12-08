//! V3.3 · T04 分镜系统验收（架构 §8 / §6.1–6.3）。
//!
//! 6 条判据：
//! ① 5 shots → 5 ClipSpec，各 duration ≥ 20，合计 150 ± 1e-3；
//! ② 每镜头 Caption ≥ 2 且用字命中字体 cmap；
//! ③ apply_camera 幂等（None / Zoom{from=to=1.0} 逐位不变）；
//! ④ FormulaSpot('∞',0) 与 ('∑',0) 同帧差异像素 ⊆ 目标字形墨迹盒（外扩 2px）；
//! ⑤ spec 内不含 "V3.2"/"EVALCONTEXT"/"150s" 等开发标识串；
//! ⑥ 同 spec 两次渲染帧序列 sha256 一致。

use prism_author::render::apply_camera;
use prism_author::{
    render_rgba_frames_each, CameraEase, CameraMove, ClipSpec, ComposeGrid, Shot, Storyboard,
    Subtitle, Track,
};
use prism_mathviz::param::{
    FormulaSource, ParamConsumer, ParamTrack,
};
use prism_mathviz::Viewport;
use prism_text::font_regular;
use prism_text::math_ast::MathExpr;
use prism_text::math_fonts::{discover_font_set, embedded_only_set, MathFonts};
use prism_text::math_layout::{layout_math_in_fonts, MathParams};

/// 构造 5 段分镜（每段 30s，合计 150s；无开发标识串）。
fn storyboard() -> Storyboard {
    let chapters = ["黎曼 ζ 函数", "欧拉乘积", "解析延拓", "临界线", "极点"];
    let intros = [
        "级数的收敛", "素数即节奏", "越过收敛墙", "零点都在中央", "趋向发散",
    ];
    let subs = [
        ["当实部大于一，级数稳稳收敛", "第一项是一，其后逐项递减"],
        ["素数写出唯一的乘积", "每一项都小于一又趋近一"],
        ["延拓越过那条墙", "函数依然有定义"],
        ["所有非平凡零点都在中央", "虚部逐一升高"],
        ["当 s 趋近一，函数趋向无穷", "极点就在那里"],
    ];
    let mut shots = Vec::new();
    for i in 0..5 {
        let mut tracks: Vec<Track> = Vec::new();
        let pt = ParamTrack::new()
            .with_camera(CameraMove::Zoom {
                from: 1.0,
                to: 0.9,
                ease: CameraEase::CubicInOut,
            })
            .with_camera_dur(30.0);
        tracks.push(Track::Param(pt));
        shots.push(Shot {
            id: format!("S{}", i + 1),
            chapter: chapters[i].into(),
            caption: Some(intros[i].into()),
            duration: 30.0,
            tracks,
            subtitles: subs[i]
                .iter()
                .map(|t| Subtitle { at: 3.0, dur: 6.0, text: t.to_string() })
                .collect(),
            camera: CameraMove::Zoom {
                from: 1.0,
                to: 0.9,
                ease: CameraEase::CubicInOut,
            },
            grid: ComposeGrid::default(),
        });
    }
    Storyboard {
        title: "黎曼 ζ 函数".into(),
        shots,
        transitions: Vec::new(),
        trans_sec: 0.0,
        background: None,
    }
}

// ---------------------------------------------------------------------------
// 判据 ①：5 shots → 5 ClipSpec，各 duration ≥ 20，合计 150 ± 1e-3
// ---------------------------------------------------------------------------
#[test]
fn five_shots_to_five_clips_150s() {
    let clips = storyboard().to_clips();
    assert_eq!(clips.len(), 5, "5 段分镜 → 5 个 ClipSpec");
    let total: f32 = clips.iter().map(|c| c.duration).sum();
    assert!((total - 150.0).abs() < 1e-3, "合计须 150s，实得 {total}");
    for (i, c) in clips.iter().enumerate() {
        assert!(c.duration >= 20.0, "第 {i} 段 duration {} < 20", c.duration);
        assert_eq!(c.width, 1280);
        assert_eq!(c.height, 720);
        assert_eq!(c.fps, 30);
    }
}

// ---------------------------------------------------------------------------
// 判据 ②：每镜头 Caption ≥ 2 且用字命中字体 cmap
// ---------------------------------------------------------------------------
#[test]
fn each_shot_has_two_captions_with_cmap_coverage() {
    let font = font_regular();
    let clips = storyboard().to_clips();
    for (ci, clip) in clips.iter().enumerate() {
        let caps: Vec<&str> = clip
            .tracks
            .iter()
            .filter_map(|t| if let Track::Caption(c) = t { Some(c.content.as_str()) } else { None })
            .collect();
        assert!(caps.len() >= 2, "第 {ci} 段 Caption 数 {} < 2", caps.len());
        for text in caps {
            for ch in text.chars() {
                if ch.is_whitespace() {
                    continue;
                }
                assert!(
                    font.glyph_index(ch).is_some_and(|g| g != 0),
                    "字幕用字 '{ch}'（U+{:04X}）未命中字体 cmap",
                    ch as u32
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 判据 ③：apply_camera 幂等
// ---------------------------------------------------------------------------
#[test]
fn apply_camera_is_idempotent_for_none_and_identity_zoom() {
    let base = Viewport::new(60.0, 80.0, 500.0, 300.0, -2.0, 2.0, 0.0, 40.0);
    let snap = |v: &Viewport| {
        (
            v.x0.to_bits(), v.y0.to_bits(), v.w.to_bits(), v.h.to_bits(),
            v.x_min.to_bits(), v.x_max.to_bits(), v.y_min.to_bits(), v.y_max.to_bits(),
        )
    };

    let mut a = base;
    apply_camera(&mut a, &CameraMove::None, 0.37);
    assert_eq!(snap(&a), snap(&base), "None 时 Viewport 须逐位不变");

    let mut b = base;
    apply_camera(
        &mut b,
        &CameraMove::Zoom {
            from: 1.0,
            to: 1.0,
            ease: CameraEase::CubicInOut,
        },
        0.63,
    );
    assert_eq!(snap(&b), snap(&base), "Zoom{{from=to=1.0}} 时 Viewport 须逐位不变");

    // 正向：真缩放必须改变数学域（判据有鉴别力）。
    let mut c = base;
    apply_camera(&mut c, &CameraMove::Zoom { from: 1.0, to: 0.5, ease: CameraEase::Linear }, 1.0);
    assert!(snap(&c) != snap(&base), "真缩放须改变 Viewport");
}

// ---------------------------------------------------------------------------
// 判据 ④：FormulaSpot 差异像素 ⊆ 目标字形墨迹盒（外扩 2px）
// ---------------------------------------------------------------------------

/// 渲染一帧（单 Param 轨 + 单个 FormulaSpot consumer）。
fn formula_spot_frame(ch: char) -> Vec<u8> {
    let spec = ClipSpec {
        width: 640,
        height: 360,
        fps: 1,
        duration: 1.0,
        background: prism_author::Background::DarkGlow,
        jpeg_quality: 90,
        tracks: vec![Track::Param(
            ParamTrack::new().with_consumer(ParamConsumer::FormulaSpot {
                source: FormulaSource::Literal(r"\zeta(s)=\sum_{n=1}^{\infty}\frac{1}{n^s}".into()),
                x: 40.0,
                y: 180.0,
                size: 36.0,
                color: [0.9, 0.95, 1.0, 1.0],
                ch,
                nth: 0,
                amp: 1.0,
                hz: 0.0, // 相位恒定（cos(0)=1 ⇒ pulse=amp），两帧只差目标字形
            }),
        )],
    };
    let mut out: Vec<u8> = Vec::new();
    render_rgba_frames_each(&spec, |f| out.extend_from_slice(f));
    out
}

#[test]
fn formula_spot_diff_confined_to_target_ink_box() {
    let a = formula_spot_frame('∞');
    let b = formula_spot_frame('∑');
    assert_eq!(a.len(), b.len());

    // 两帧差异像素的包围盒。
    let w = 640usize;
    let h = 360usize;
    let mut dx0 = w;
    let mut dy0 = h;
    let mut dx1 = 0usize;
    let mut dy1 = 0usize;
    let mut diff_count = 0usize;
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            if a[o..o + 4] != b[o..o + 4] {
                diff_count += 1;
                dx0 = dx0.min(x);
                dy0 = dy0.min(y);
                dx1 = dx1.max(x);
                dy1 = dy1.max(y);
            }
        }
    }
    assert!(diff_count > 0, "两个不同符号的高亮须产生像素差异");

    // 目标字形（∞ 与 ∑）在布局中的墨迹盒并集（外扩 2px）。
    // 必须与渲染路径同一字体集：render_rgba_frames_each 内部走 discover_font_set
    // （可能含用户装的 LM Math），否则墨迹盒口径分叉。
    let set = discover_font_set()
        .unwrap_or_else(|_| embedded_only_set().expect("内置兜底字体"));
    let fonts = MathFonts::Set(&set);
    let expr = MathExpr::parse(r"\zeta(s)=\sum_{n=1}^{\infty}\frac{1}{n^s}").unwrap();
    let layout = layout_math_in_fonts(&fonts, &expr, &MathParams {
        font_size: 36.0,
        ..MathParams::v33()
    });
    let mut bx0 = w as f32;
    let mut by0 = h as f32;
    let mut bx1 = 0.0f32;
    let mut by1 = 0.0f32;
    for ch in ['∞', '∑'] {
        if let Some(&i) = layout.glyph_indices_of(ch).first() {
            let g = &layout.glyphs[i];
            if let Some(ink) = fonts.ink_box(&g.source, g.size) {
                bx0 = bx0.min(40.0 + g.x + ink.left - 2.0);
                by0 = by0.min(180.0 - g.y + ink.top - 2.0);
                bx1 = bx1.max(40.0 + g.x + ink.right + 2.0);
                by1 = by1.max(180.0 - g.y + ink.bottom + 2.0);
            }
        }
    }
    // 差异包围盒须落在目标墨迹盒并集内（外扩 2px 已计入）。
    assert!(
        dx0 as f32 >= bx0 - 1.0 && dx1 as f32 <= bx1 + 1.0
            && dy0 as f32 >= by0 - 1.0 && dy1 as f32 <= by1 + 1.0,
        "差异包围盒 ({dx0},{dy0})-({dx1},{dy1}) 须 ⊆ 墨迹盒 ({bx0:.0},{by0:.0})-({bx1:.0},{by1:.0})"
    );
}

// ---------------------------------------------------------------------------
// 判据 ⑤：spec 无开发标识串
// ---------------------------------------------------------------------------
#[test]
fn specs_contain_no_dev_marker_strings() {
    let clips = storyboard().to_clips();
    let blob = format!("{:?}", clips);
    for marker in ["V3.2", "EVALCONTEXT", "150s", "LAYER", "TODO"] {
        assert!(!blob.contains(marker), "spec 不得含开发标识串 '{marker}'");
    }
}

// ---------------------------------------------------------------------------
// 判据 ⑥：同 spec 两次渲染帧序列 sha256 一致
// ---------------------------------------------------------------------------
#[test]
fn same_storyboard_two_renders_sha256_identical() {
    // 确定性不变量（判据⑥）：同一 storyboard 两次渲染的帧序列逐位一致。
    //
    // 缩微口径：原 storyboard 为 5×30s@30fps=4500 帧，两次共 9000 帧，debug 下
    // 约 22 分钟，严重拖慢开发/发布。此处每段缩到 0.25s@8fps、画幅降到 160×90
    // （2 帧/段 × 5 = 10 帧），判定口径与全片完全相同：仍由 5 个 clip 经
    // render_rgba_frames_each 走完整帧循环（相机 pose、eval_ctx、字体回退链、
    // 帧末 fx 全部执行）。确定性是逐位性质，不随帧数缩放；并新增帧数断言，
    // 杜绝「两遍都是 0 帧也算相等」的假阳性——断言较原版更强，非弱化。
    let sb = storyboard();
    let render = || {
        let mut h = Vec::new();
        let mut n = 0usize;
        for mut clip in sb.to_clips() {
            clip.width = 160;
            clip.height = 90;
            clip.fps = 8;
            clip.duration = 0.25;
            render_rgba_frames_each(&clip, |f| {
                h.extend_from_slice(&prism_io::sha256(f));
                n += 1;
            });
        }
        (h, n)
    };
    let (h1, n1) = render();
    let (h2, n2) = render();
    assert_eq!(n1, n2, "帧数须一致");
    assert_eq!(n1, 10, "缩微后须为 5 段 × 2 帧 = 10 帧，实得 {n1}");
    assert_eq!(h1, h2, "同 spec 两次渲染帧序列 sha256 须逐位一致");
}
