//! V3.6 · F8：出片帧缓冲的深度通道。
//!
//! `Fbuf16F` 只有颜色（RGBA16F）；3D 场景接出片需要逐像素深度测试才能
//! 正确遮挡。本模块把「颜色 + 深度」装配成 [`RasterTarget`]，**不改**
//! `Fbuf16F` 的既有契约（零回归风险），只在 3D pass 内部使用：
//!
//! - 颜色缓冲仍是 `Fbuf16F`（f16 存储 / f32 计算 / 交付边界量化不变）；
//! - 深度缓冲是 `Vec<f32>`（视空间深度，越小越近，初值 +∞）；
//! - `depth_test_and_set(x, y, z)` 是唯一写深度的入口，整数坐标越界安全。
//!
//! 确定性：深度比较是纯 IEEE 比较，无并行归约、无全局状态，同输入逐位一致。

use crate::fbuf::Fbuf16F;

/// 带深度通道的光栅目标。
#[derive(Debug, Clone, PartialEq)]
pub struct RasterTarget {
    /// 颜色缓冲（RGBA16F，与既有 2D 出片链同型）。
    pub color: Fbuf16F,
    /// 逐像素视空间深度（越小越近；`f32::INFINITY` = 空）。
    pub depth: Vec<f32>,
}

impl RasterTarget {
    /// 构造空目标（颜色全零，深度全 +∞）。
    pub fn new(width: u32, height: u32) -> Self {
        let pixels = (width as usize).saturating_mul(height as usize).saturating_mul(4);
        Self {
            color: Fbuf16F::new(width, height),
            depth: vec![f32::INFINITY; pixels / 4],
        }
    }

    /// 从已有颜色缓冲接管（保留颜色，深度清空）。
    pub fn from_color(color: Fbuf16F) -> Self {
        let n = (color.width as usize).saturating_mul(color.height as usize);
        Self { color, depth: vec![f32::INFINITY; n] }
    }

    /// 读像素深度（越界返回 +∞）。
    #[inline]
    pub fn depth_at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 {
            return f32::INFINITY;
        }
        let (w, h) = (self.color.width as i32, self.color.height as i32);
        if x >= w || y >= h {
            return f32::INFINITY;
        }
        self.depth[y as usize * w as usize + x as usize]
    }

    /// 深度测试 + 写入：仅当 `z` 严格小于当前深度时写回并返回 `true`。
    ///
    /// 非有限 `z` 一律拒绝（不污染深度缓冲）；越界坐标安全返回 `false`。
    #[inline]
    pub fn depth_test_and_set(&mut self, x: i32, y: i32, z: f32) -> bool {
        if !z.is_finite() || x < 0 || y < 0 {
            return false;
        }
        let (w, h) = (self.color.width as i32, self.color.height as i32);
        if x >= w || y >= h {
            return false;
        }
        let idx = y as usize * w as usize + x as usize;
        if z < self.depth[idx] {
            self.depth[idx] = z;
            true
        } else {
            false
        }
    }

    /// 清空深度（颜色不动；同一目标重绘多 pass 用）。
    pub fn clear_depth(&mut self) {
        for d in self.depth.iter_mut() {
            *d = f32::INFINITY;
        }
    }

    /// 取出颜色缓冲。
    pub fn into_color(self) -> Fbuf16F {
        self.color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_test_keeps_nearer_fragment() {
        let mut t = RasterTarget::new(4, 4);
        assert!(t.depth_test_and_set(1, 1, 5.0));
        assert!(!t.depth_test_and_set(1, 1, 7.0));
        assert!(t.depth_test_and_set(1, 1, 3.0));
        assert_eq!(t.depth_at(1, 1), 3.0);
        assert_eq!(t.depth_at(2, 2), f32::INFINITY);
    }

    #[test]
    fn out_of_range_is_safe() {
        let mut t = RasterTarget::new(2, 2);
        assert!(!t.depth_test_and_set(-1, 0, 1.0));
        assert!(!t.depth_test_and_set(9, 9, 1.0));
        assert!(!t.depth_test_and_set(0, 0, f32::NAN));
    }
}
