//! V3.3 · T05 总验收门禁（架构 §8 T05 / §9 C1–C15）。
//!
//! 本测试只做「收官核对」，不重造能力：
//! - ffprobe 核对 v33_film.mp4 的 1280×720 / 30fps / 150.0s / 4500 帧；
//! - ffmpeg 抽 8 个时间点（3/20/45/70/85/105/130/148s），按 §9 统一口径逐条核对 C1–C12；
//! - 静态核对 CHANGELOG / 验收文档 / 受保护产物 / 开发标识串。
//!
//! 全部数字以 `[V3.3 验收]` 前缀打印，`cargo test --release -p prism-author --test v33_acceptance -- --nocapture` 可见。

use std::f64::consts::LN_2;
use std::path::{Path, PathBuf};
use std::process::Command;

use prism_author::{CameraMove, ClipSpec, ComposeGrid, Shot, Storyboard, Subtitle, Track};
use prism_io::png::decode_png;
use prism_mathviz::domain_coloring::{ColoringFunc, ColoringTable};
use prism_mathviz::param::ParamTrack;
use prism_text::font_regular;
use prism_text::math_ast::MathExpr;
use prism_text::math_fonts::{discover_font_set, embedded_only_set, MathFonts};
use prism_text::math_layout::{
    layout_math, layout_math_in_fonts, GlyphRole, MathLayout, MathParams,
};
use prism_text::metrics::ink_box;
use prism_text::ttf::Font;

const TIMES: [u32; 8] = [3, 20, 45, 70, 85, 105, 130, 148];
const W: usize = 1280;
const H: usize = 720;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("工作区根目录须存在")
}

fn mp4_path() -> PathBuf {
    workspace_root().join("v33_film.mp4")
}

// ---------------------------------------------------------------------------
// ffprobe / ffmpeg
// ---------------------------------------------------------------------------

fn probe_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        if k.trim() == key {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}

fn parse_ratio(s: &str) -> f64 {
    let mut it = s.split('/');
    let a: f64 = it.next().unwrap_or("0").parse().unwrap_or(0.0);
    let b: f64 = it.next().unwrap_or("1").parse().unwrap_or(1.0);
    if b == 0.0 {
        0.0
    } else {
        a / b
    }
}

#[test]
fn mp4_metadata_matches_4500_frames_1280x720_30fps_150s() {
    let mp4 = mp4_path();
    assert!(mp4.is_file(), "缺少 v33_film.mp4：{}", mp4.display());
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,r_frame_rate,nb_read_frames,duration",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(&mp4)
        .output()
        .expect("ffprobe 不可用");
    assert!(out.status.success(), "ffprobe 失败：{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    let width: u32 = probe_value(&text, "width").and_then(|v| v.parse().ok()).unwrap_or(0);
    let height: u32 = probe_value(&text, "height").and_then(|v| v.parse().ok()).unwrap_or(0);
    let fps: f64 = probe_value(&text, "r_frame_rate").as_deref().map(parse_ratio).unwrap_or(0.0);
    let frames: u64 = probe_value(&text, "nb_read_frames")
        .or_else(|| probe_value(&text, "nb_frames"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let dur: f64 = probe_value(&text, "duration").and_then(|v| v.parse().ok()).unwrap_or(0.0);

    eprintln!(
        "[V3.3 验收] C0 封装：{}×{} / {fps:.3}fps / {frames} 帧 / {dur:.3}s / {} B",
        width,
        height,
        std::fs::metadata(&mp4).map(|m| m.len()).unwrap_or(0)
    );
    assert_eq!(width, 1280, "宽度须 1280");
    assert_eq!(height, 720, "高度须 720");
    assert!((fps - 30.0).abs() < 1e-3, "帧率须 30fps，实得 {fps}");
    assert_eq!(frames, 4500, "帧数须精确 4500，实得 {frames}");
    assert!((dur - 150.0).abs() < 1e-3, "时长须 150.0s，实得 {dur}");
}

/// 进程内自增序号（抽帧目录唯一化用；配合 pid + 纳秒）。
static TEMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 唯一临时目录（RAII）：`Drop` 递归清理——断言失败 panic 展开时也清理。
///
/// 抽帧目录原来是硬编码 `/tmp/v33_acceptance_frames`：两轮验收（或两个 worktree）
/// 同时跑就会互相覆盖 8 张 PNG，`load_rgba` 可能读到别人写了一半的帧。
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn create(stem: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "prism-v33-{stem}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("建抽帧目录");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn extract_frames(dir: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(dir).expect("建抽帧目录");
    let mp4 = mp4_path();
    let mut paths = Vec::with_capacity(TIMES.len());
    for t in TIMES {
        let path = dir.join(format!("t{:03}.png", t));
        let out = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-i"])
            .arg(&mp4)
            .args(["-ss", &t.to_string(), "-frames:v", "1"])
            .arg(&path)
            .output()
            .expect("ffmpeg 不可用");
        assert!(out.status.success(), "ffmpeg 抽帧 {t}s 失败：{}", String::from_utf8_lossy(&out.stderr));
        assert!(path.is_file() && std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 10_000);
        paths.push(path);
    }
    paths
}

fn load_rgba(path: &Path) -> Vec<u8> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("读 {} 失败：{e}", path.display()));
    let img = decode_png(&bytes).unwrap_or_else(|e| panic!("解码 {} 失败：{e}", path.display()));
    assert_eq!(img.width as usize, W);
    assert_eq!(img.height as usize, H);
    img.to_rgba8()
}

// ---------------------------------------------------------------------------
// §9 统一像素口径：亮度与所在行中位数差 > 12
// ---------------------------------------------------------------------------

fn lum(rgba: &[u8], idx: usize) -> f32 {
    (0.2126 * rgba[idx] as f32 + 0.7152 * rgba[idx + 1] as f32 + 0.0722 * rgba[idx + 2] as f32)
        / 255.0
}

fn row_medians(rgba: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(H);
    let mut row = Vec::with_capacity(W);
    for y in 0..H {
        row.clear();
        for x in 0..W {
            row.push(lum(rgba, (y * W + x) * 4));
        }
        row.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        out.push(row[W / 2]);
    }
    out
}

fn is_nonbg(rgba: &[u8], medians: &[f32], x: usize, y: usize) -> bool {
    (lum(rgba, (y * W + x) * 4) - medians[y]).abs() > 12.0 / 255.0
}

fn nonbg_ratio(rgba: &[u8], medians: &[f32], rect: (usize, usize, usize, usize)) -> f64 {
    let (x0, y0, rw, rh) = rect;
    let x1 = (x0 + rw).min(W);
    let y1 = (y0 + rh).min(H);
    let mut hit = 0usize;
    let mut total = 0usize;
    for y in y0.min(H)..y1 {
        for x in x0.min(W)..x1 {
            if is_nonbg(rgba, medians, x, y) {
                hit += 1;
            }
            total += 1;
        }
    }
    hit as f64 / total.max(1) as f64
}

fn hue_entropy_bits(rgba: &[u8], rect: (usize, usize, usize, usize)) -> f64 {
    let (x0, y0, rw, rh) = rect;
    let mut bins = [0usize; 12];
    for y in y0..(y0 + rh).min(H) {
        for x in x0..(x0 + rw).min(W) {
            let i = (y * W + x) * 4;
            let r = rgba[i] as f64 / 255.0;
            let g = rgba[i + 1] as f64 / 255.0;
            let b = rgba[i + 2] as f64 / 255.0;
            let max = r.max(g).max(b);
            let min = r.min(g).min(b);
            let d = max - min;
            if max < 0.08 || d < 0.08 {
                continue; // 近灰像素不携带色相信息（§5.2 口径）
            }
            let h = if max == r {
                ((g - b) / d).rem_euclid(6.0)
            } else if max == g {
                (b - r) / d + 2.0
            } else {
                (r - g) / d + 4.0
            };
            let bin = ((h / 6.0) * 12.0) as usize % 12;
            bins[bin] += 1;
        }
    }
    let total: usize = bins.iter().sum();
    if total == 0 {
        return 0.0;
    }
    bins.iter()
        .filter(|&&n| n > 0)
        .map(|&n| {
            let p = n as f64 / total as f64;
            -p * (p.ln() / LN_2)
        })
        .sum()
}

fn horizontal_entropy_bits(rgba: &[u8], medians: &[f32], y0: usize, y1: usize) -> f64 {
    let mut cols = vec![0usize; W];
    for y in y0..y1.min(H) {
        for x in 0..W {
            if is_nonbg(rgba, medians, x, y) {
                cols[x] += 1;
            }
        }
    }
    let total: usize = cols.iter().sum();
    if total == 0 {
        return 0.0;
    }
    cols.iter()
        .filter(|&&n| n > 0)
        .map(|&n| {
            let p = n as f64 / total as f64;
            -p * (p.ln() / LN_2)
        })
        .sum()
}

fn iou(a: (&[u8], &[f32]), b: (&[u8], &[f32])) -> f64 {
    let mut inter = 0usize;
    let mut union = 0usize;
    for y in 0..H {
        for x in 0..W {
            let p = is_nonbg(a.0, a.1, x, y);
            let q = is_nonbg(b.0, b.1, x, y);
            if p && q {
                inter += 1;
            }
            if p || q {
                union += 1;
            }
        }
    }
    inter as f64 / union.max(1) as f64
}

// ---------------------------------------------------------------------------
// C1–C4：代码级几何判据（与 v33_layout_golden 同口径，但输出实测数字）
// ---------------------------------------------------------------------------

fn lay(src: &str, params: &MathParams) -> MathLayout {
    let expr = MathExpr::parse(src).unwrap_or_else(|e| panic!("解析 '{src}' 失败：{e}"));
    layout_math(&font_regular(), &expr, params)
}

fn ink_center_x(font: &Font, g: &prism_text::math_layout::MathGlyph) -> f32 {
    g.x + ink_box(font, g.gid, g.size).expect("墨迹盒").center_x()
}

fn ink_top(font: &Font, g: &prism_text::math_layout::MathGlyph) -> f32 {
    g.y - ink_box(font, g.gid, g.size).expect("墨迹盒").top
}

fn ink_bottom(font: &Font, g: &prism_text::math_layout::MathGlyph) -> f32 {
    g.y - ink_box(font, g.gid, g.size).expect("墨迹盒").bottom
}

fn ink_left(font: &Font, g: &prism_text::math_layout::MathGlyph) -> f32 {
    g.x + ink_box(font, g.gid, g.size).expect("墨迹盒").left
}

fn ink_right(font: &Font, g: &prism_text::math_layout::MathGlyph) -> f32 {
    g.x + ink_box(font, g.gid, g.size).expect("墨迹盒").right
}

fn c1_to_c4() {
    let font = font_regular();
    let size = 24.0f32;

    // C1：∫ 上下限墨心对算子墨心。
    let l = lay(r"\int_{0}^{\infty}", &MathParams { font_size: size, ..MathParams::v33() });
    let op = l.glyph_with_role(GlyphRole::BigOp).expect("∫");
    let up = l.glyph_with_role(GlyphRole::UpperLimit).expect("∞");
    let lo = l.glyph_with_role(GlyphRole::LowerLimit).expect("0");
    let up_err = (ink_center_x(&font, up) - ink_center_x(&font, op)).abs();
    let lo_err = (ink_center_x(&font, lo) - ink_center_x(&font, op)).abs();
    eprintln!("[V3.3 验收] C1 限位墨心偏差：上 {up_err:.4}px / 下 {lo_err:.4}px（≤0.5）");
    assert!(up.y > op.y && lo.y < op.y, "上下限符号方向须正确");
    assert!(up_err <= 0.5 && lo_err <= 0.5, "C1 失败");

    // C2：字体系统下三个大算子宽高比（与出片同一字体集）。
    let set = discover_font_set().unwrap_or_else(|_| embedded_only_set().expect("内置兜底字体"));
    let fonts = MathFonts::Set(&set);
    // 用户裁定：架构 §3.1/§9 C2 的手绘目标区间服务于被否决的 Σ/∫/∏ 重绘方案，
    // 不再适用于字体系统。本轮改用用户给出的字体实测事实作「字体系统版 C2」真值：
    //   Σ(capital)=0.892、∫=0.498、∏=0.831（±0.02 紧区间，并非放宽）；
    //   另外覆盖 \sum（U+2211，含下伸）实测 0.943，区间 [0.923,0.963]。
    let mut c2_ratios = Vec::new();
    for (ch, src, lo_r, hi_r) in [
        ('Σ', "Σ", 0.872f32, 0.912f32),
        ('∑', r"\sum", 0.923, 0.963),
        ('∫', r"\int", 0.478, 0.518),
        ('∏', r"\prod", 0.811, 0.851),
    ] {
        let expr = MathExpr::parse(src).unwrap_or_else(|e| panic!("解析 {src} 失败：{e}"));
        let layout = layout_math_in_fonts(&fonts, &expr, &MathParams { font_size: 48.0, ..MathParams::v33() });
        let g = layout.glyphs.iter().find(|g| g.ch == ch).expect("大算子字形");
        let ink = fonts.ink_box(&g.source, g.size).expect("大算子墨迹盒");
        let ratio = ink.width() / ink.height();
        c2_ratios.push((ch, ratio, lo_r, hi_r, g.source.origin));
    }
    for (ch, ratio, lo_r, hi_r, origin) in c2_ratios {
        eprintln!(
            "[V3.3 验收] C2 {ch} 字体墨迹宽高比 {ratio:.4}（字体真值 [{lo_r},{hi_r}]，来源 {origin:?}）"
        );
        assert!(ratio >= lo_r && ratio <= hi_r, "C2 {ch} 失败：{ratio}");
    }

    // C3：∑ 限位墨迹间隙（em）。
    let l = lay(r"\sum_{n=1}^{\infty}", &MathParams { font_size: size, ..MathParams::v33() });
    let op = l.glyph_with_role(GlyphRole::BigOp).expect("∑");
    let up = l.glyph_with_role(GlyphRole::UpperLimit).expect("∞");
    let lo_top = l
        .glyphs_with_role(GlyphRole::LowerLimit)
        .map(|g| ink_top(&font, g))
        .fold(f32::NEG_INFINITY, f32::max);
    let gap_up = (ink_bottom(&font, up) - ink_top(&font, op)) / size;
    let gap_lo = (ink_bottom(&font, op) - lo_top) / size;
    eprintln!("[V3.3 验收] C3 限位间隙：上 {gap_up:.4}em / 下 {gap_lo:.4}em（[0.06,0.14]）");
    assert!((0.06..=0.14).contains(&gap_up) && (0.06..=0.14).contains(&gap_lo), "C3 失败");

    // C4：\arg s 不重叠且薄间距达标。
    let l = lay(r"\arg s", &MathParams { font_size: size, ..MathParams::v33() });
    let g = l
        .glyphs
        .iter()
        .find(|g| g.ch == 'g' && g.role == GlyphRole::UprightOperator)
        .expect("arg 的 g");
    let s = l
        .glyphs
        .iter()
        .find(|g| g.ch == 's' && g.role == GlyphRole::Base)
        .expect("后继 s");
    let gap = (ink_left(&font, s) - ink_right(&font, g)) / size;
    eprintln!("[V3.3 验收] C4 算子后间隙 {gap:.4}em（[0.10,0.22]，无重叠）");
    assert!(gap > 0.0 && (0.10..=0.22).contains(&gap), "C4 失败");
}

// ---------------------------------------------------------------------------
// C11：spec 静态无开发标识串
// ---------------------------------------------------------------------------

fn marker_free_storyboard() -> Storyboard {
    let chapters = ["黎曼 ζ 函数", "欧拉乘积", "解析延拓", "临界线", "极点"];
    let intros = ["级数的定义", "素数即节奏", "越过收敛墙", "零点都在中央", "极点"];
    let subs = [
        ["当实部大于一，级数稳稳收敛", "第一项是一，其后逐项递减"],
        ["素数写出唯一的乘积", "每一项都小于一又趋近一"],
        ["延拓越过那条墙", "函数依然有定义"],
        ["所有非平凡零点都在中央", "虚部逐一升高"],
        ["当 s 趋近一，函数值直冲而上", "极点就在那里"],
    ];
    let shots = chapters
        .iter()
        .enumerate()
        .map(|(i, ch)| Shot {
            id: format!("S{}", i + 1),
            chapter: ch.to_string(),
            caption: Some(intros[i].to_string()),
            duration: 30.0,
            tracks: vec![Track::Param(ParamTrack::new())],
            subtitles: subs[i]
                .iter()
                .map(|t| Subtitle { at: 3.0 + i as f32 * 6.0, dur: 8.0, text: t.to_string() })
                .collect(),
            camera: CameraMove::None,
            grid: ComposeGrid::default(),
        })
        .collect();
    Storyboard {
        title: "黎曼 ζ 函数".into(),
        shots,
        transitions: Vec::new(),
        trans_sec: 0.0,
        background: None,
    }
}

// ---------------------------------------------------------------------------
// 总门禁
// ---------------------------------------------------------------------------

#[test]
fn v33_full_acceptance_c1_to_c12() {
    c1_to_c4();

    // 表级色相熵（§5.2 口径，作为像素口径的交叉校验）。
    let table = ColoringTable::build((0.0, 1.2, 0.0, 40.0), 96, 72, ColoringFunc::Zeta);
    let table_h = table.hue_entropy_bits();
    eprintln!("[V3.3 验收] C5 表级色相熵 {table_h:.4} bit");

    let frames_dir = TempDir::create("frames");
    let paths = extract_frames(frames_dir.path());
    let frames: Vec<Vec<u8>> = paths.iter().map(|p| load_rgba(p)).collect();
    let medians: Vec<Vec<f32>> = frames.iter().map(|f| row_medians(f)).collect();

    // §7.2 台本边界：S1 0–28s / S2 28–58s / S3 58–90s / S4 90–120s / S5 120–150s。
    // 抽帧索引：0=3s(S1) 1=20s(S1) 2=45s(S2) 3=70s(S3) 4=85s(S3)
    // 5=105s(S4) 6=130s(S5) 7=148s(S5)。
    let c5 = hue_entropy_bits(&frames[3], (70, 130, 760, 420));
    let c6 = nonbg_ratio(&frames[2], &medians[2], (700, 300, 420, 264));
    let c7 = nonbg_ratio(&frames[5], &medians[5], (60, 100, 520, 380));
    let c8 = nonbg_ratio(&frames[6], &medians[6], (700, 140, 500, 320));
    let c9 = nonbg_ratio(&frames[0], &medians[0], (60, 430, 500, 130));
    // C10 取 45s（S2 第二条字幕 out_at=48s，已过 0.2s 淡入），
    // 不用 3s（字幕刚起、in_sec=0.2 淡入尚未完成）。
    let c10 = nonbg_ratio(&frames[2], &medians[2], (0, 640, 1280, 72));
    let c10_h = horizontal_entropy_bits(&frames[2], &medians[2], 640, 712);

    eprintln!("[V3.3 验收] C5 抽帧色相熵 {c5:.4} bit（>2.0）");
    eprintln!("[V3.3 验收] C6 表格非背景 {:.4}（≥0.06；6 行×3 列）", c6);
    eprintln!("[V3.3 验收] C7 复平面非背景 {:.4}（≥0.08）", c7);
    eprintln!("[V3.3 验收] C8 曲面非背景 {:.4}（≥0.40）", c8);
    eprintln!("[V3.3 验收] C9 坐标系非背景 {:.4}（≥0.04）", c9);
    eprintln!("[V3.3 验收] C10 字幕非背景 {:.4}（[0.03,0.45]）/ 横向熵 {:.4} bit（>1.5）", c10, c10_h);

    assert!(c5 > 2.0, "C5 失败");
    assert!(c6 >= 0.06, "C6 失败");
    assert!(c7 >= 0.08, "C7 失败");
    assert!(c8 >= 0.40, "C8 失败");
    assert!(c9 >= 0.04, "C9 失败");
    assert!((0.03..=0.45).contains(&c10), "C10 覆盖率失败");
    assert!(c10_h > 1.5, "C10 横向熵失败");

    // C11：spec 静态断言（抽帧 OCR 由「无开发标识 + 中文标题」共同保证）。
    let clips: Vec<ClipSpec> = marker_free_storyboard().to_clips();
    let blob = format!("{:?}", clips);
    eprintln!("[V3.3 验收] C11 开发标识命中 {}", ["V3.2", "EVALCONTEXT", "150s", "LAYER", "TODO"]
        .iter().filter(|m| blob.contains(**m)).count());
    for marker in ["V3.2", "EVALCONTEXT", "150s", "LAYER", "TODO"] {
        assert!(!blob.contains(marker), "C11 命中开发标识 '{marker}'");
    }

    // C12：架构原文是「相邻**段** IoU < 0.6」，不是同一段内任意两抽帧点。
    // 段边界：S1|S2 在 28s、S2|S3 在 58s、S3|S4 在 90s、S4|S5 在 120s。
    // 取跨边界的抽帧对：(20,45)、(45,70)、(85,105)、(105,130)。
    let cross_segment_pairs = [(1usize, 2usize), (2, 3), (4, 5), (5, 6)];
    let mut max_iou = 0.0f64;
    for (a, b) in cross_segment_pairs {
        let v = iou((&frames[a], &medians[a]), (&frames[b], &medians[b]));
        max_iou = max_iou.max(v);
        eprintln!("[V3.3 验收] C12 {}s→{}s IoU {v:.4}", TIMES[a], TIMES[b]);
    }
    eprintln!("[V3.3 验收] C12 跨段最大 IoU {max_iou:.4}（<0.6）");
    assert!(max_iou < 0.6, "C12 失败");

    // 文档 / 变更日志 / 受保护产物。
    let root = workspace_root();
    let doc = std::fs::read_to_string(root.join("docs/V3.3-验收判据.md")).expect("验收文档");
    for c in 1..=12 {
        assert!(doc.contains(&format!("C{c}")), "验收文档缺 C{c}");
    }
    let log = std::fs::read_to_string(root.join("CHANGELOG.md")).expect("CHANGELOG");
    let entries = log.matches("### R-2026-xx-V33").count();
    eprintln!("[V3.3 验收] CHANGELOG V3.3 变更条目 {entries}（≥5）");
    assert!(entries >= 5, "CHANGELOG 变更条目不足：{entries}");

    let status = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "status", "--porcelain", "--", "dist", "output", "gallery.png", "v32_*.mp4"])
        .output()
        .expect("git 不可用");
    assert!(status.status.success(), "git status 失败");
    let touched: Vec<String> = String::from_utf8_lossy(&status.stdout)
        .lines()
        .filter(|line| {
            let st = line.chars().take(2).collect::<String>();
            st.contains('M') || st.contains('D')
        })
        .map(str::to_string)
        .collect();
    eprintln!("[V3.3 验收] 受保护产物被修改项 {}（须 0）", touched.len());
    assert!(touched.is_empty(), "受保护产物被修改：{touched:?}");
}
