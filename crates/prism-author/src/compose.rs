//! D 合成/视口骨架：组（作用域）+ 视口变换 + 嵌套合成。
//!
//! 现状所有 Track 平铺在同一个 `Vec<Track>` 里顺序作用同一个 `Fbuf16F`，
//! 没有组/作用域；`CompositeTrack` 又被 `box_rect` 限制。本模块补上
//! 结构性原语：`Viewport` 定义作用域，`GroupTrack` 持有子轨列表，
//! `render.rs` 在组内开子缓冲递归渲染，再用 `blend_layer` 合回父缓冲。
//! `box_rect` 语义作为 `Viewport::from_box_rect` 的特例保留（G4 行为不变）。
//!
//! 视口变换对 E* 场是完整仿射（场在画布连续坐标上求值，`FieldCtx.viewport`
//! 携带绝对原点）；对冻结的 V3.4/V3.6 图元是矩形裁剪作用域——这是
//! 「骨架」而非全量重写，保留既有位级基线。

use prism_io::Fbuf16F;

use crate::capabilities::blend_pixel;
use crate::spec::{BlendMode, Track};

/// 矩形视口 `[x, y, w, h]`，单位为父缓冲坐标（像素）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// 左上角 x。
    pub x: f32,
    /// 左上角 y。
    pub y: f32,
    /// 宽（>0 生效）。
    pub w: f32,
    /// 高（>0 生效）。
    pub h: f32,
    /// 是否裁剪（false 时视口只做变换、不限制绘制范围）。
    pub clip: bool,
}

impl Viewport {
    /// 全画布视口。
    #[inline]
    pub fn full(width: u32, height: u32) -> Self {
        Self { x: 0.0, y: 0.0, w: width as f32, h: height as f32, clip: false }
    }

    /// `box_rect` 特例（G4 的 `[x,y,w,h]`）。
    #[inline]
    pub fn from_box_rect(r: [f32; 4]) -> Self {
        Self { x: r[0], y: r[1], w: r[2], h: r[3], clip: true }
    }

    /// 数组形式 `[x,y,w,h]`（传给 `FieldCtx`）。
    #[inline]
    pub fn as_array(self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }

    /// 对父尺寸裁剪，返回整数像素矩形 `(x0,y0,w,h)`。
    pub fn clipped(&self, parent_w: u32, parent_h: u32) -> (u32, u32, u32, u32) {
        let x0 = if self.clip { self.x.max(0.0).floor() } else { 0.0 };
        let y0 = if self.clip { self.y.max(0.0).floor() } else { 0.0 };
        let x1 = if self.clip {
            (self.x + self.w).min(parent_w as f32).ceil()
        } else {
            parent_w as f32
        };
        let y1 = if self.clip {
            (self.y + self.h).min(parent_h as f32).ceil()
        } else {
            parent_h as f32
        };
        let w = (x1 - x0).max(0.0) as u32;
        let h = (y1 - y0).max(0.0) as u32;
        (x0 as u32, y0 as u32, w, h)
    }

    /// 嵌套视口合成：`local` 相对 `parent`，返回画布/父作用域绝对视口。
    pub fn nested(parent: [f32; 4], local: Self) -> Self {
        let x = parent[0] + local.x;
        let y = parent[1] + local.y;
        let w = local.w.min((parent[2] - local.x).max(0.0));
        let h = local.h.min((parent[3] - local.y).max(0.0));
        Self { x, y, w, h, clip: local.clip }
    }

    /// 判断画布坐标是否落在视口内。
    #[inline]
    pub fn contains(&self, gx: f32, gy: f32) -> bool {
        gx >= self.x && gy >= self.y && gx <= self.x + self.w && gy <= self.y + self.h
    }

    /// 把全局坐标映射到视口归一化坐标 `[0,1]^2`（域外不裁剪，供场使用）。
    #[inline]
    pub fn local_norm(&self, gx: f32, gy: f32) -> [f32; 2] {
        let w = if self.w > 0.0 { self.w } else { 1.0 };
        let h = if self.h > 0.0 { self.h } else { 1.0 };
        [(gx - self.x) / w, (gy - self.y) / h]
    }
}

/// 组/作用域轨：持有子轨列表与视口，支持任意深度嵌套。
#[derive(Debug, Clone)]
pub struct GroupTrack {
    /// 稳定标识（调试 / 缓存键；不参与渲染语义）。
    pub id: String,
    /// 起始秒（与所有轨同一时间轴）。
    pub at: f32,
    /// 淡入秒。
    pub in_sec: f32,
    /// 淡出秒。
    pub out_sec: f32,
    /// 淡出绝对锚点。
    pub out_at: Option<f32>,
    /// 视口（子缓冲范围 + 坐标系原点）。
    pub viewport: Viewport,
    /// 组整体不透明度。
    pub opacity: f32,
    /// 组合回父缓冲的混合模式。
    pub blend: BlendMode,
    /// 子轨（可含嵌套 GroupTrack / FieldTrack / 任意老变体）。
    pub children: Vec<Track>,
}

impl GroupTrack {
    /// 空组（调用方自行设置视口与子轨）。
    pub fn new() -> Self {
        Self {
            id: String::new(),
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
            viewport: Viewport { x: 0.0, y: 0.0, w: 0.0, h: 0.0, clip: true },
            opacity: 1.0,
            blend: BlendMode::Normal,
            children: Vec::new(),
        }
    }

    /// 全画布空组。
    pub fn full(width: u32, height: u32) -> Self {
        Self {
            id: String::new(),
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
            viewport: Viewport::full(width, height),
            opacity: 1.0,
            blend: BlendMode::Normal,
            children: Vec::new(),
        }
    }

    /// 以 `box_rect` 建组（G4 语义作为特例保留）。
    pub fn from_box_rect(rect: [f32; 4], children: Vec<Track>) -> Self {
        Self {
            id: String::new(),
            at: 0.0,
            in_sec: 0.0,
            out_sec: 0.0,
            out_at: None,
            viewport: Viewport::from_box_rect(rect),
            opacity: 1.0,
            blend: BlendMode::Normal,
            children,
        }
    }
}

/// 建一个「颜色透明、alpha 已置 1」的子缓冲。
///
/// `blend_pixel` 沿用 G4 语义：`c[3] = dst[3]`（保留目标 alpha）。
/// 因此组内子缓冲必须先置 alpha=1，否则子轨混合后 alpha 仍为 0，
/// 合回父缓冲时会被当成全透明——这是组合骨架必需的初始化。
pub fn opaque_buffer(width: u32, height: u32) -> Fbuf16F {
    let mut buf = Fbuf16F::new(width, height);
    for y in 0..height {
        for x in 0..width {
            buf.set(x, y, [0.0, 0.0, 0.0, 1.0]);
        }
    }
    buf
}

/// 把一个子缓冲按整数偏移与不透明度合回父缓冲。
///
/// 复用 `blend_pixel`（与 G4 / 帧末纹理链同一混合核），不另起炉灶。
pub fn blend_layer(
    dst: &mut Fbuf16F,
    src: &Fbuf16F,
    ox: i32,
    oy: i32,
    opacity: f32,
    mode: BlendMode,
) {
    let a = opacity.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    for yy in 0..src.height {
        for xx in 0..src.width {
            let dx = ox + xx as i32;
            let dy = oy + yy as i32;
            if dx < 0 || dy < 0 || dx >= dst.width as i32 || dy >= dst.height as i32 {
                continue;
            }
            let mut s = src.get(xx, yy);
            s[3] = (s[3] * a).clamp(0.0, 1.0);
            let d = dst.get(dx as u32, dy as u32);
            dst.set(dx as u32, dy as u32, blend_pixel(d, s, mode));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_rect_is_a_viewport_special_case() {
        let v = Viewport::from_box_rect([10.0, 20.0, 30.0, 40.0]);
        assert!(v.clip);
        assert_eq!(v.as_array(), [10.0, 20.0, 30.0, 40.0]);
        assert!(v.contains(25.0, 25.0));
        assert!(!v.contains(5.0, 25.0));
        let (x, y, w, h) = v.clipped(100, 100);
        assert_eq!((x, y, w, h), (10, 20, 30, 40));
    }

    #[test]
    fn nested_viewport_clips_to_parent() {
        let parent = Viewport::full(100.0 as u32, 100.0 as u32).as_array();
        let local = Viewport::from_box_rect([80.0, 80.0, 40.0, 40.0]);
        let child = Viewport::nested(parent, local);
        assert_eq!(child.as_array(), [80.0, 80.0, 20.0, 20.0]);
    }

    #[test]
    fn blend_layer_opacity_changes_pixels() {
        let mut a = Fbuf16F::new(4, 4);
        let mut b = Fbuf16F::new(4, 4);
        let mut src = Fbuf16F::new(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                a.set(x, y, [0.0, 0.0, 0.0, 1.0]);
                b.set(x, y, [0.0, 0.0, 0.0, 1.0]);
                src.set(x, y, [1.0, 0.5, 0.2, 1.0]);
            }
        }
        blend_layer(&mut a, &src, 0, 0, 1.0, BlendMode::Normal);
        blend_layer(&mut b, &src, 0, 0, 0.25, BlendMode::Normal);
        assert_ne!(a.get(1, 1), b.get(1, 1), "换不透明度画面必须变");
    }
}
