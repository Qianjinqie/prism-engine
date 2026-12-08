//! `register_track!` 声明表：把「新增一类 Track 要改 5 处」收敛为一处。
//!
//! 一张表同时声明：排序序号（`film.rs::track_type_rank`）、起始时间
//!（`film.rs::track_at`）、字体分流（`render.rs` 的 `custom_sets`）、
//! 预建旁路标记（`particle_sims` / `gen_paths_cache`）、`TimeRef` 解析开关、
//! 以及主 match 的路由行为（`DrawKind`）。
//!
//! 生成的 `track_meta` 是**穷尽 match、无通配臂**：Rust 的穷尽性检查就是
//! 「39 个老变体 + 新变体一个都没漏声明」的编译期证明。新增变体若漏写
//! 声明行 → 直接编译失败，不再静默失败。
//!
//! E* 之后的新能力不进这张表：构造一个 [`crate::field::Field`] 包成
//! [`Track::Field`] 即可，`DrawKind::Field` 是唯一的新出口。

use crate::compose::GroupTrack;
use crate::field::FieldTrack;
use crate::spec::{
    AccentLine, AnnotTrack, AttachTrack, Board3DTrack, CameraFxTrack, Caption,
    CodeTrack, CompositeTrack, CountTrack, CounterText, DirectionalCard, DynPathTrack,
    FormulaTrack, GaugeTrack, GenArtTrack, GradeTrack, HistoryCardTrack, ImageTrack,
    KineticText, MatchCutTrack, MorphSpec, NodeGraphTrack, ParticleFieldTrack, PathTrack,
    PostFxTrack, ProgressAxisTrack, ProjectionTrack, ScaleTrack, Scene3DTrack, SequenceTrack,
    ShapeTrack, StaticText, StickyNoteTrack, TableTrack, TextureBgTrack, Track, TrailTrack, TypewriterText,
    DualViewportTrack, FontKind,
};
use prism_mathviz::param::ParamTrack;

/// 主循环路由（`render.rs` 只按这四类分发）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawKind {
    /// 冻结的 V3.4/V3.6 逐轨绘制 match（位级基线，由既有测试钉住）。
    Legacy,
    /// 帧末效果链（`post.rs::apply_frame_fx`），逐轨循环内跳过。
    FrameFx,
    /// E* 通用出口：场层求值（`field::paint_field`）。
    Field,
    /// 组/作用域：嵌套合成（`compose`）。
    Group,
}

/// 预建旁路标记。保留原三条旁路，不用场替代（有状态 / 缓存 / 字体缓存）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prebuild {
    /// 无需预建。
    None,
    /// 有状态粒子 sim（每帧 `step()`）。
    ParticleSim,
    /// 一次性生成路径缓存。
    GenPaths,
    /// 自定义字体回退链缓存。
    CustomFont,
}

/// 一条声明的全部行为元数据。
#[derive(Debug, Clone, Copy)]
pub struct TrackMeta {
    /// 同 `at` 时的稳定排序序号。
    pub rank: u8,
    /// 起始秒（旧轨绝对秒 / 新轨 TimeRef 已解析的 Absolute）。
    pub at: f32,
    /// 字体分流（仅 5 个文字轨有值）。
    pub font: Option<FontKind>,
    /// 预建旁路。
    pub prebuild: Prebuild,
    /// 主循环路由。
    pub draw: DrawKind,
}

/// `TimeRef` 解析的内部 trait：每个轨型都由声明表生成实现。
/// 有 `resolve_times` 的转发到固有方法，其余用默认空实现（旧轨绝对秒）。
pub(crate) trait ResolveTimes {
    fn resolve_times(&mut self, _table: &[Vec<(f32, f32)>]) {}
}

macro_rules! impl_resolve {
    ($ty:ty, yes) => {
        impl ResolveTimes for $ty {
            fn resolve_times(&mut self, table: &[Vec<(f32, f32)>]) {
                <$ty as crate::spec::TimeBound>::resolve_times(self, table)
            }
        }
    };
    ($ty:ty, no) => {
        impl ResolveTimes for $ty {}
    };
}

/// 声明表宏：一处生成 rank / at / font / prebuild / draw / resolve。
///
/// 穷尽 `match t` 无 `_` 臂——漏一个变体 = 编译错误（不是静默失败点）。
macro_rules! register_track {
    ($(
        $variant:ident ( $ty:ty, $bind:ident ) => {
            rank: $rank:expr,
            at: $at:expr,
            font: $font:expr,
            resolve: $resolve:tt,
            prebuild: $prebuild:expr,
            draw: $draw:expr
        }
    ),* $(,)?) => {
        $( impl_resolve!($ty, $resolve); )*

        /// 穷尽元数据查询（无通配臂）。
        pub fn track_meta(t: &Track) -> TrackMeta {
            match t {
                $(
                    Track::$variant($bind) => TrackMeta {
                        rank: $rank,
                        at: $at,
                        font: $font,
                        prebuild: $prebuild,
                        draw: $draw,
                    },
                )*
            }
        }

        /// 穷尽 `TimeRef` 解析转发（无通配臂）。
        pub fn resolve_times(t: &mut Track, table: &[Vec<(f32, f32)>]) {
            match t {
                $( Track::$variant($bind) => ResolveTimes::resolve_times($bind, table), )*
            }
        }
    };
}

// ---------------------------------------------------------------------------
// 唯一的声明处：39 个老变体的 rank/at/font/prebuild/draw/resolve 逐位照抄
// 改动前的 film.rs / render.rs / spec.rs；外加 2 个 E*/D 通用出口。
// ---------------------------------------------------------------------------
register_track! {
    Static(StaticText, __t) => { rank: 0,  at: __t.at, font: Some(__t.font), resolve: no,  prebuild: Prebuild::CustomFont, draw: DrawKind::Legacy },
    Kinetic(KineticText, __t) => { rank: 1, at: __t.at, font: Some(__t.font), resolve: no, prebuild: Prebuild::CustomFont, draw: DrawKind::Legacy },
    Accent(AccentLine, __t) => { rank: 2, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Caption(Caption, __t) => { rank: 3, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Param(ParamTrack, __t) => { rank: 4, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Image(ImageTrack, __t) => { rank: 5, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Shape(ShapeTrack, __t) => { rank: 6, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Path(PathTrack, __t) => { rank: 7, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Morph(MorphSpec, __t) => { rank: 8, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    DynPath(DynPathTrack, __t) => { rank: 9, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Counter(CounterText, __t) => { rank: 10, at: __t.at, font: Some(__t.font), resolve: no, prebuild: Prebuild::CustomFont, draw: DrawKind::Legacy },
    Sequence(SequenceTrack, __t) => { rank: 11, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Typewriter(TypewriterText, __t) => { rank: 12, at: __t.at, font: Some(__t.font), resolve: no, prebuild: Prebuild::CustomFont, draw: DrawKind::Legacy },
    Formula(FormulaTrack, __t) => { rank: 13, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Annot(AnnotTrack, __t) => { rank: 14, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Directional(DirectionalCard, __t) => { rank: 15, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Count(CountTrack, __t) => { rank: 16, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Table(TableTrack, __t) => { rank: 17, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    NodeGraph(NodeGraphTrack, __t) => { rank: 18, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Progress(ProgressAxisTrack, __t) => { rank: 19, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Attach(AttachTrack, __t) => { rank: 20, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Projection(ProjectionTrack, __t) => { rank: 21, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Composite(CompositeTrack, __t) => { rank: 22, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    History(HistoryCardTrack, __t) => { rank: 23, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    MatchCut(MatchCutTrack, __t) => { rank: 24, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    CameraFx(CameraFxTrack, __t) => { rank: 25, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::FrameFx },
    PostFx(PostFxTrack, __t) => { rank: 26, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::FrameFx },
    TextureBg(TextureBgTrack, __t) => { rank: 27, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::FrameFx },
    Grade(GradeTrack, __t) => { rank: 28, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::FrameFx },
    Trail(TrailTrack, __t) => { rank: 29, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Code(CodeTrack, __t) => { rank: 30, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Sticky(StickyNoteTrack, __t) => { rank: 31, at: __t.at.as_seconds().unwrap_or(0.0), font: Some(__t.font), resolve: yes, prebuild: Prebuild::CustomFont, draw: DrawKind::Legacy },
    Scale(ScaleTrack, __t) => { rank: 32, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Gauge(GaugeTrack, __t) => { rank: 33, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Board3D(Board3DTrack, __t) => { rank: 34, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    DualViewport(DualViewportTrack, __t) => { rank: 35, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    Scene3D(Scene3DTrack, __t) => { rank: 36, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::None, draw: DrawKind::Legacy },
    ParticleField(ParticleFieldTrack, __t) => { rank: 37, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::ParticleSim, draw: DrawKind::Legacy },
    GenArt(GenArtTrack, __t) => { rank: 38, at: __t.at.as_seconds().unwrap_or(0.0), font: None, resolve: yes, prebuild: Prebuild::GenPaths, draw: DrawKind::Legacy },
    Field(FieldTrack, __t) => { rank: 39, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Field },
    Group(GroupTrack, __t) => { rank: 40, at: __t.at, font: None, resolve: no, prebuild: Prebuild::None, draw: DrawKind::Group },
}

/// 字体分流（声明表单一事实源）。
#[inline]
pub fn track_font_kind(t: &Track) -> Option<FontKind> {
    track_meta(t).font
}

/// 预建旁路标记（声明表单一事实源）。
#[inline]
pub fn track_prebuild(t: &Track) -> Prebuild {
    track_meta(t).prebuild
}

/// 排序序号（供 `film.rs` 委托）。
#[inline]
pub fn track_type_rank(t: &Track) -> u8 {
    track_meta(t).rank
}

/// 起始秒（供 `film.rs` 委托）。
#[inline]
pub fn track_at(t: &Track) -> f32 {
    track_meta(t).at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 声明表穷尽性：编译通过即证明 41 个变体全部声明（无 `_` 兜底）。
    #[test]
    fn declaration_table_is_exhaustive() {
        // 仅验证生成的查询函数不会 panic（穷尽 match 保证）。
        let t = Track::Field(FieldTrack::new(crate::field::Field::constant(0.0, 0.0, 0.0)));
        let m = track_meta(&t);
        assert_eq!(m.rank, 39);
        assert_eq!(m.draw, DrawKind::Field);
        assert_eq!(m.prebuild, Prebuild::None);
        let g = Track::Group(GroupTrack::full(8, 8));
        assert_eq!(track_meta(&g).rank, 40);
        assert_eq!(track_meta(&g).draw, DrawKind::Group);
    }

    /// 帧级轨由声明表标记为 FrameFx，逐轨循环内必须跳过。
    #[test]
    fn frame_fx_tracks_are_marked() {
        let t = Track::PostFx(crate::spec::PostFxTrack {
            bloom: false, bloom_threshold: 0.0, bloom_radius: 0, bloom_intensity: 0.0,
            vignette: false, vignette_strength: 0.0, vignette_inner: 0.5,
            grain: false, grain_amount: 0.0, grain_seed: 0,
            at: crate::spec::TimeRef::at(0.0), in_sec: 0.0,
        });
        assert_eq!(track_meta(&t).draw, DrawKind::FrameFx);
    }
}
