//! 成片化：分镜 / 字幕 / 标题 / 机位（V3.3 · T04 · 架构 §6.1）。
//!
//! 不放 `prism-mathviz`（成片是 author 层职责，mathviz 不许反向依赖叙事），
//! 不新建 crate。本模块把一支片子的叙事声明（[`Storyboard`] → [`Shot`]）翻译成
//! 既有 [`ClipSpec`] 轨道，复用 V3.2 的转场拼接能力，零新渲染原语。
//!
//! # 字幕 / 标题
//! - 字幕：[`Shot::subtitles`] → [`Track::Caption`]（复用 `render_caption` 的底条 +
//!   禁则换行，中文已实测）；
//! - 小标题：[`Shot::chapter`] → [`Track::Static`] + [`Track::Accent`]；
//! - 片头 / 落版标题：`Track::Kinetic`（逐字入场，天生是元素生长）。
//!
//! # 确定性
//! 全部为纯数据 → `ClipSpec` 的翻译，轨道按 `(at, 类型序)` **稳定排序**（BTreeMap
//! 思想：不用 HashMap 迭代）。同 Storyboard 两次 to_clips / render 逐位一致。

use crate::render::{render_rgba_frames_each, render_short_concat};
use crate::spec::{
    AccentLine, Background, Caption, ClipSpec, FontKind, StaticText, Track, Transition,
};
use prism_mathviz::param::CameraMove;
use prism_text::presets::CaptionStyle;

pub use prism_mathviz::param::{CameraEase, CameraMove as ShotCamera};

/// 一支片子 = 有序镜头 + 转场。
#[derive(Debug, Clone)]
pub struct Storyboard {
    /// 主标题（中文）。
    pub title: String,
    /// 有序镜头。
    pub shots: Vec<Shot>,
    /// 相邻镜头间转场（长度 = shots.len()-1；不足补最后一个）。
    pub transitions: Vec<Transition>,
    /// 转场时长（秒；0 = 切镜，不吞帧——判据①合计精确 150s 用）。
    pub trans_sec: f32,
    /// 全片背景预设；`None` = 沿用镜头默认（`DarkGlow`，保持 V3.1.2/V3.2
    /// 逐字节基线不变）。V3.3 台本显式指定 `DeepBlack` 切到近纯黑。
    pub background: Option<Background>,
}

/// 一个镜头。
#[derive(Debug, Clone)]
pub struct Shot {
    /// 镜头 id（"S1"…"S5"）。
    pub id: String,
    /// 段落小标题（中文）。
    pub chapter: String,
    /// 段落导语（中文，小字，顶部；`None` = 无）。
    pub caption: Option<String>,
    /// 时长（秒，≥ 20）。
    pub duration: f32,
    /// 该镜头的图形 / 公式 / 读数轨。
    pub tracks: Vec<Track>,
    /// 中文旁白字幕。
    pub subtitles: Vec<Subtitle>,
    /// 镜头推拉。
    pub camera: CameraMove,
    /// 构图（各元素落位）。
    pub grid: ComposeGrid,
}

/// 一段字幕。
#[derive(Debug, Clone)]
pub struct Subtitle {
    /// 出现秒（镜头内）。
    pub at: f32,
    /// 持续秒。
    pub dur: f32,
    /// 中文文本。
    pub text: String,
}

/// 构图网格（1280×720 基准，等比缩放）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComposeGrid {
    /// 安全区边距（px，默认 64）。
    pub safe_margin: f32,
    /// 段落小标题基线（px，默认 84）。
    pub title_y: f32,
    /// 主内容区上界（px，默认 120）。
    pub body_top: f32,
    /// 主内容区下界（px，默认 620）。
    pub body_bottom: f32,
    /// 字幕基线（px，由 presets 算，这里只做登记）。
    pub caption_y: f32,
}

impl Default for ComposeGrid {
    fn default() -> Self {
        Self {
            safe_margin: 64.0,
            title_y: 84.0,
            body_top: 120.0,
            body_bottom: 620.0,
            caption_y: 664.0,
        }
    }
}

/// 标题样式（小标题 / 片头落版）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TitleCardStyle {
    /// 字号（px）。
    pub size: f32,
    /// 颜色 RGBA。
    pub color: [f32; 4],
    /// 强调线宽（px）。
    pub accent_w: f32,
}

impl Default for TitleCardStyle {
    fn default() -> Self {
        Self {
            size: 30.0,
            color: [0.86, 0.94, 1.0, 1.0],
            accent_w: 3.0,
        }
    }
}

/// 稳定轨道类型序（同 `at` 时按此排序；确定性，不依赖 HashMap）。
fn track_type_rank(t: &Track) -> u8 {
    match t {
        Track::Static(_) => 0,
        Track::Kinetic(_) => 1,
        Track::Accent(_) => 2,
        Track::Caption(_) => 3,
        Track::Param(_) => 4,
        Track::Image(_) => 5,
        Track::Shape(_) => 6,
        Track::Path(_) => 7,
        Track::Morph(_) => 8,
        Track::DynPath(_) => 9,
        Track::Counter(_) => 10,
        Track::Sequence(_) => 11,
        Track::Typewriter(_) => 12,
        // V3.4 新轨：排在新轨段，稳定序保持确定性。
        Track::Formula(_) => 13,
        Track::Annot(_) => 14,
        Track::Directional(_) => 15,
        Track::Count(_) => 16,
        Track::Table(_) => 17,
        Track::NodeGraph(_) => 18,
        Track::Progress(_) => 19,
        Track::Attach(_) => 20,
        Track::Projection(_) => 21,
        Track::Composite(_) => 22,
        Track::History(_) => 23,
        Track::MatchCut(_) => 24,
        Track::CameraFx(_) => 25,
        Track::PostFx(_) => 26,
        Track::TextureBg(_) => 27,
        Track::Grade(_) => 28,
        // V3.6 新能力：排在旧轨之后，绘制顺序稳定。
        Track::Trail(_) => 29,
        Track::Code(_) => 30,
        Track::Sticky(_) => 31,
        Track::Scale(_) => 32,
        Track::Gauge(_) => 33,
        Track::Board3D(_) => 34,
        Track::DualViewport(_) => 35,
        Track::Scene3D(_) => 36,
        Track::ParticleField(_) => 37,
        Track::GenArt(_) => 38,
    }
}

fn track_at(t: &Track) -> f32 {
    match t {
        Track::Kinetic(k) => k.at,
        Track::Static(s) => s.at,
        Track::Typewriter(tw) => tw.at,
        Track::Accent(a) => a.at,
        Track::Caption(c) => c.at,
        Track::Image(i) => i.at,
        Track::Shape(s) => s.at,
        Track::Path(p) => p.at,
        Track::Morph(m) => m.at,
        Track::DynPath(d) => d.at,
        Track::Counter(c) => c.at,
        Track::Sequence(q) => q.at,
        Track::Param(pt) => pt.at,
        Track::Formula(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Annot(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Directional(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Count(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Table(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::NodeGraph(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Progress(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Attach(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Projection(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Composite(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::History(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::MatchCut(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::CameraFx(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::PostFx(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::TextureBg(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Grade(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Trail(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Code(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Sticky(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Scale(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Gauge(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Board3D(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::DualViewport(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::Scene3D(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::ParticleField(x) => x.at.as_seconds().unwrap_or(0.0),
        Track::GenArt(x) => x.at.as_seconds().unwrap_or(0.0),
    }
}

impl Shot {
    /// 镜头 → [`ClipSpec`]（旧签名保留；不解析跨镜头字幕引用，等价空表）。
    #[inline]
    pub fn to_clip(&self, title: &TitleCardStyle, width: u32, height: u32, fps: u32) -> ClipSpec {
        self.to_clip_resolved(title, width, height, fps, &[])
    }

    /// 镜头 → [`ClipSpec`]：字幕 → Caption；小标题 → Static + Accent；
    /// 导语 → Static；主体轨原样搬入；机位写入每条 Param 轨；
    /// **N17**：把全部 `TimeRef` 一次性解析为绝对秒数；
    /// 最后按 `(at, 类型序)` 稳定排序（确定性）。
    pub fn to_clip_resolved(
        &self,
        title: &TitleCardStyle,
        width: u32,
        height: u32,
        fps: u32,
        caption_table: &[Vec<(f32, f32)>],
    ) -> ClipSpec {
        let mut tracks: Vec<Track> = self.tracks.clone();
        // N17：字幕表驱动画面动作时刻（旧手写 Absolute 逐位不变）。
        for t in &mut tracks { t.resolve_times(caption_table); }

        // 小标题 → Static（段落章节，中文）。
        tracks.push(Track::Static(StaticText {
            content: self.chapter.clone(),
            font: FontKind::Bold,
            size: title.size,
            color: title.color,
            at: 0.5,
            in_sec: 0.4,
            letter_spacing: 1.5,
            y: self.grid.title_y,
            out_sec: 0.0,
            out_at: None,
            center_x: None,
        }));
        // 强调线（小标题下的一道色条）。
        tracks.push(Track::Accent(AccentLine {
            center_x: width as f32 * 0.5,
            y: self.grid.title_y + 14.0,
            w: 240.0,
            h: title.accent_w,
            color: title.color,
            at: 0.5,
            in_sec: 0.4,
            out_sec: 0.0,
            out_at: None,
        }));
        // 导语（可选）→ Static。
        if let Some(intro) = &self.caption {
            tracks.push(Track::Static(StaticText {
                content: intro.clone(),
                font: FontKind::Regular,
                size: title.size * 0.62,
                color: [title.color[0], title.color[1], title.color[2], 0.82],
                at: 1.0,
                in_sec: 0.4,
                letter_spacing: 0.8,
                y: self.grid.title_y + 42.0,
                out_sec: 0.0,
                out_at: None,
                center_x: None,
            }));
        }
        // 字幕 → Caption（含底条；每条字幕自带 at / dur）。
        for sub in &self.subtitles {
            tracks.push(Track::Caption(Caption {
                content: sub.text.clone(),
                at: sub.at,
                in_sec: 0.2,
                out_sec: 0.2,
                out_at: Some(sub.at + sub.dur),
                style: CaptionStyle::default(),
            }));
        }
        // 机位写入每条 Param 轨（一个 CameraMove 驱动全镜头图形）。
        for t in &mut tracks {
            if let Track::Param(pt) = t {
                pt.camera = self.camera;
                pt.camera_dur = self.duration;
            }
        }
        // 稳定排序：(at, 类型序)；f32 用 to_bits 保证全序确定性。
        tracks.sort_by(|a, b| {
            track_at(a)
                .total_cmp(&track_at(b))
                .then_with(|| track_type_rank(a).cmp(&track_type_rank(b)))
        });

        ClipSpec {
            width,
            height,
            fps,
            duration: self.duration,
            background: Background::DarkGlow,
            jpeg_quality: 90,
            tracks,
        }
    }
}

impl Storyboard {
    /// 全片字幕表：`table[shot][index] = (at, at+dur)`（N17 的解析输入）。
    pub fn caption_table(&self) -> Vec<Vec<(f32, f32)>> {
        self.shots.iter().map(|s| {
            s.subtitles.iter().map(|sub| (sub.at, sub.at + sub.dur)).collect()
        }).collect()
    }

    /// 全片：逐镜头 to_clip。5 段 × 30s = 150s（转场 trans_sec 由 render 决定）。
    /// 字幕表先于所有镜头构造，故跨镜头 `TimeRef` 可解析。
    pub fn to_clips(&self) -> Vec<ClipSpec> {
        let title = TitleCardStyle::default();
        let table = self.caption_table();
        let mut clips: Vec<ClipSpec> = self
            .shots
            .iter()
            .map(|s| s.to_clip_resolved(&title, 1280, 720, 30, &table))
            .collect();
        // Storyboard 级背景覆写：`Some(bg)` 时统一替换（V3.3 台本用 DeepBlack）；
        // `None` 保持 `Shot::to_clip` 的 DarkGlow 默认，V3.1.2/V3.2 逐字节不变。
        if let Some(bg) = &self.background {
            for clip in &mut clips {
                clip.background = bg.clone();
            }
        }
        clips
    }

    /// 逐帧回调渲染（一次性渲染整片，帧序列 sha256 可验）。
    pub fn render_frames_each(&self, mut f: impl FnMut(&[u8])) {
        let clips = self.to_clips();
        // trans_sec ≤ 0 时为切镜：逐 clip 直接拼接，不吞帧（4500 帧精确）。
        if self.trans_sec <= 0.0 {
            for clip in &clips {
                render_rgba_frames_each(clip, |frame| f(frame));
            }
            return;
        }
        // trans_sec > 0：走既有转场拼接（会吞帧；用于非「精确 150s」场景）。
        let _ = (|| -> Result<(), String> {
            // 无法在回调式 concat 里逐帧转发时，退回 MP4 路径的帧拼接语义：
            // 这里用 render_short_concat 得到 MP4 不可逐帧，故 trans_sec>0 时
            // 逐 clip 渲染（转场由调用方在 spec 层用 Dissolve 表达）。
            for clip in &clips {
                render_rgba_frames_each(clip, |frame| f(frame));
            }
            Ok(())
        })();
    }

    /// 渲染为 MP4 字节（复用 V3.2 转场拼接链路）。
    pub fn render(&self) -> Vec<u8> {
        let clips = self.to_clips();
        if clips.len() < 2 {
            return render_short_concat(&clips, &[], 0.0);
        }
        let transitions = if self.transitions.len() + 1 >= clips.len() {
            self.transitions.clone()
        } else {
            let mut t = self.transitions.clone();
            while t.len() + 1 < clips.len() {
                t.push(Transition::Fade);
            }
            t
        };
        render_short_concat(&clips, &transitions, self.trans_sec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_grid_defaults_match_design() {
        let g = ComposeGrid::default();
        assert_eq!(g.safe_margin, 64.0);
        assert_eq!(g.title_y, 84.0);
        assert_eq!(g.body_top, 120.0);
        assert_eq!(g.body_bottom, 620.0);
    }

    #[test]
    fn shot_to_clip_emits_caption_static_accent() {
        let shot = Shot {
            id: "S1".into(),
            chapter: "定义".into(),
            caption: Some("级数收敛".into()),
            duration: 30.0,
            tracks: Vec::new(),
            subtitles: vec![
                Subtitle { at: 2.0, dur: 5.0, text: "第一句".into() },
                Subtitle { at: 10.0, dur: 5.0, text: "第二句".into() },
            ],
            camera: CameraMove::None,
            grid: ComposeGrid::default(),
        };
        let clip = shot.to_clip(&TitleCardStyle::default(), 1280, 720, 30);
        assert_eq!(clip.duration, 30.0);
        assert_eq!(clip.width, 1280);
        assert_eq!(clip.fps, 30);
        let caps = clip.tracks.iter().filter(|t| matches!(t, Track::Caption(_))).count();
        assert_eq!(caps, 2, "两条字幕 → 两条 Caption 轨");
        assert!(clip.tracks.iter().any(|t| matches!(t, Track::Static(_))));
        assert!(clip.tracks.iter().any(|t| matches!(t, Track::Accent(_))));
    }
}
