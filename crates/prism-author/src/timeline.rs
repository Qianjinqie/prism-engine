//! N17 · 讲画共轴：台本时间轴直接驱动画面动作时刻。
//!
//! 旧台本把画面动作时刻写成手写秒数（`f32`），字幕时间戳改动后画面不会
//! 跟着动。本模块把「动作时刻」升级为 [`TimeRef`]：
//!
//! - [`TimeRef::Absolute`]：兼容旧手写秒数，逐位保持旧行为；
//! - [`TimeRef::CaptionAt`]：绑定到某句字幕的起点；
//! - [`TimeRef::CaptionSpan`]：绑定到字幕区间内的比例位置（`phase ∈ [0,1]`）。
//!
//! [`crate::film::Shot::to_clip`] 在翻译阶段一次性把全部 `TimeRef` 解析为
//! `Absolute(秒)`，渲染层完全不改——因此共轴是**管线设计**，不是渲染分支。
//! 移动一句字幕时间戳，所有绑定到它的画面动作时刻同步移动。
//!
//! # 纪律
//! 解析是纯函数；越界索引 / 非有限值 / 非法 `phase` 都安全降级：
//! 越界回落 `0.0`，非有限回落最近的有效锚点，不 panic。

/// 画面动作的时间引用。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeRef {
    /// 绝对秒数（旧手写秒数；向后兼容）。
    Absolute(f32),
    /// 绑定到第 `shot` 个镜头第 `index` 句字幕的起点。
    CaptionAt {
        /// 镜头序号（Storyboard 内从 0 起）。
        shot: usize,
        /// 字幕序号（Shot::subtitles 内从 0 起）。
        index: usize,
    },
    /// 绑定到字幕区间内的比例位置。
    CaptionSpan {
        /// 镜头序号。
        shot: usize,
        /// 字幕序号。
        index: usize,
        /// 区间比例（`0` = 起点，`1` = 终点；钳到 `[0,1]`）。
        phase: f32,
    },
}

impl TimeRef {
    /// 构造绝对秒数引用。
    #[inline]
    pub fn at(sec: f32) -> Self {
        Self::Absolute(sec)
    }

    /// 解析为绝对秒数。
    ///
    /// `table[shot][index] = (at, out)`，其中 `out = at + dur` 为该句字幕终点。
    /// 越界索引回落 `0.0`；非有限值按 `0.0` 处理（数据违约不 panic）。
    pub fn resolve(&self, table: &[Vec<(f32, f32)>]) -> f32 {
        match *self {
            Self::Absolute(sec) => if sec.is_finite() { sec } else { 0.0 },
            Self::CaptionAt { shot, index } => table
                .get(shot)
                .and_then(|row| row.get(index))
                .map(|&(at, _)| if at.is_finite() { at } else { 0.0 })
                .unwrap_or(0.0),
            Self::CaptionSpan { shot, index, phase } => {
                let (at, out) = table
                    .get(shot)
                    .and_then(|row| row.get(index))
                    .copied()
                    .unwrap_or((0.0, 0.0));
                let at = if at.is_finite() { at } else { 0.0 };
                let out = if out.is_finite() { out } else { at };
                let p = if phase.is_finite() { phase.clamp(0.0, 1.0) } else { 0.0 };
                at + (out - at) * p
            }
        }
    }

    /// 是否已经解析为绝对秒数（`to_clip` 的后置条件）。
    #[inline]
    pub fn is_absolute(&self) -> bool {
        matches!(self, Self::Absolute(_))
    }

    /// 取绝对秒数；非绝对引用返回 `None`。
    #[inline]
    pub fn as_seconds(&self) -> Option<f32> {
        match self {
            Self::Absolute(sec) => Some(*sec),
            _ => None,
        }
    }
}

impl From<f32> for TimeRef {
    #[inline]
    fn from(sec: f32) -> Self {
        Self::Absolute(sec)
    }
}

impl Default for TimeRef {
    #[inline]
    fn default() -> Self {
        Self::Absolute(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_at_follows_subtitle_timestamp() {
        let table = vec![vec![(2.0, 5.0), (7.0, 10.0)]];
        let r = TimeRef::CaptionAt { shot: 0, index: 1 };
        assert_eq!(r.resolve(&table), 7.0);
        // 移动这句字幕时间戳 → 动作时刻同步移动。
        let moved = vec![vec![(2.0, 5.0), (9.0, 12.0)]];
        assert_eq!(r.resolve(&moved), 9.0);
    }

    #[test]
    fn caption_span_interpolates_within_subtitle() {
        let table = vec![vec![(2.0, 6.0)]];
        assert_eq!(
            TimeRef::CaptionSpan { shot: 0, index: 0, phase: 0.5 }.resolve(&table),
            4.0
        );
        assert_eq!(
            TimeRef::CaptionSpan { shot: 0, index: 0, phase: 2.0 }.resolve(&table),
            6.0
        );
    }

    #[test]
    fn absolute_and_out_of_range_are_safe() {
        let table = vec![vec![(1.0, 2.0)]];
        assert_eq!(TimeRef::Absolute(3.5).resolve(&table), 3.5);
        assert_eq!(TimeRef::CaptionAt { shot: 9, index: 0 }.resolve(&table), 0.0);
        assert_eq!(TimeRef::Absolute(f32::NAN).resolve(&table), 0.0);
    }
}
