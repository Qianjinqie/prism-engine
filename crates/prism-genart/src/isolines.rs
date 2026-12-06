//! V3.6 · coverage → 等值轮廓（治本：纯 coverage 型生成器不再产出空路径集）。
//!
//! 六算法中 Voronoi / Fractal / NoiseModulation / CellularAutomata 只写
//! `Coverage`，不写 `contours`。消费者若只读 `contours` 就会拿到空集合
//! （F11 展示片空镜的根因）。本模块把任意覆盖率缓冲统一转成路径集合：
//! marching squares 在阈值处提取等值线，每条单元格内线段作为一条两点路径
//! 输出（相邻段端点重合，连起来即完整等值线）。
//!
//! 确定性纪律：扫描顺序固定（行主序），case 表静态，插值只 ±×÷，
//! 鞍点按中心值显式择一（不依赖迭代顺序）；同 (coverage, threshold)
//! 两跑逐位一致。零第三方依赖。

use prism_raster::{Coverage, Point};

/// 从覆盖率缓冲提取等值轮廓（每条线段 = 一条两点路径）。
///
/// `threshold` 钳到 `[0,1]`；覆盖率恒 ≤ threshold 或恒 ≥ threshold 时
/// 输出为空（这是数据的真实性质，不是缺陷）。
pub fn isolines(coverage: &Coverage, threshold: f32) -> Vec<Vec<Point>> {
    let t = if threshold.is_finite() { threshold.clamp(0.0, 1.0) } else { 0.5 };
    let (w, h) = (coverage.width as usize, coverage.height as usize);
    if w < 2 || h < 2 || coverage.data.len() < w * h {
        return Vec::new();
    }
    let mut out: Vec<Vec<Point>> = Vec::new();
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let a = coverage.data[y * w + x];         // 左上
            let b = coverage.data[y * w + x + 1];     // 右上
            let c = coverage.data[(y + 1) * w + x + 1]; // 右下
            let d = coverage.data[(y + 1) * w + x];   // 左下
            let mut mask = 0_u8;
            if a >= t { mask |= 1; }
            if b >= t { mask |= 2; }
            if c >= t { mask |= 4; }
            if d >= t { mask |= 8; }
            if mask == 0 || mask == 15 {
                continue;
            }
            // 边插值：0=上(a→b)，1=右(b→c)，2=下(d→c)，3=左(a→d)。
            let edge = |e: u8| -> Point {
                let (v0, v1, x0, y0, x1, y1) = match e {
                    0 => (a, b, x as f32, y as f32, x as f32 + 1.0, y as f32),
                    1 => (b, c, x as f32 + 1.0, y as f32, x as f32 + 1.0, y as f32 + 1.0),
                    2 => (d, c, x as f32, y as f32 + 1.0, x as f32 + 1.0, y as f32 + 1.0),
                    _ => (a, d, x as f32, y as f32, x as f32, y as f32 + 1.0),
                };
                let den = v1 - v0;
                let u = if den.abs() < 1e-9 { 0.5 } else { ((t - v0) / den).clamp(0.0, 1.0) };
                Point::new(x0 + (x1 - x0) * u, y0 + (y1 - y0) * u)
            };
            // case 表：每格最多两条线段。鞍点（5/10）以中心均值显式择一。
            let pairs: &[(u8, u8)] = match mask {
                1 => &[(3, 0)],
                2 => &[(0, 1)],
                3 => &[(3, 1)],
                4 => &[(1, 2)],
                5 => {
                    let center = (a + b + c + d) * 0.25;
                    if center >= t { &[(3, 2), (0, 1)] } else { &[(3, 0), (1, 2)] }
                }
                6 => &[(0, 2)],
                7 => &[(3, 2)],
                8 => &[(2, 3)],
                9 => &[(0, 2)],
                10 => {
                    let center = (a + b + c + d) * 0.25;
                    if center >= t { &[(0, 1), (2, 3)] } else { &[(0, 3), (1, 2)] }
                }
                11 => &[(1, 2)],
                12 => &[(1, 3)],
                13 => &[(0, 1)],
                14 => &[(3, 0)],
                _ => &[],
            };
            for &(p, q) in pairs {
                out.push(vec![edge(p), edge(q)]);
            }
        }
    }
    out
}

/// 降采样等值轮廓（出片尺度治理）。
///
/// 逐像素 marching squares 在 640×360 画幅上会产生数万条线段，导致出片
/// 吞吐不可接受。本函数先在 `max_dim` 上限内最近邻降采样，再提等值线，
/// 最后把坐标线性映射回原覆盖率空间——形态保持、段数受控、纯函数。
pub fn isolines_sampled(coverage: &Coverage, threshold: f32, max_dim: u32) -> Vec<Vec<Point>> {
    let max_dim = max_dim.max(2);
    let stride = ((coverage.width.max(coverage.height) + max_dim - 1) / max_dim).max(1);
    let sw = (coverage.width + stride - 1) / stride;
    let sh = (coverage.height + stride - 1) / stride;
    if sw < 2 || sh < 2 {
        return Vec::new();
    }
    let mut small = Coverage::new(sw, sh);
    for y in 0..sh {
        for x in 0..sw {
            let sx = (x * stride).min(coverage.width.saturating_sub(1));
            let sy = (y * stride).min(coverage.height.saturating_sub(1));
            small.data[y as usize * sw as usize + x as usize] = coverage.get(sx, sy);
        }
    }
    isolines(&small, threshold)
        .into_iter()
        .map(|line| {
            line.into_iter()
                .map(|p| Point::new(p.x * stride as f32, p.y * stride as f32))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonconstant_coverage_yields_isolines() {
        let mut cov = Coverage::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                cov.data[y * 8 + x] = x as f32 / 7.0;
            }
        }
        let a = isolines(&cov, 0.5);
        assert!(!a.is_empty());
        assert_eq!(a, isolines(&cov, 0.5));
    }

    #[test]
    fn constant_coverage_yields_no_isolines() {
        let cov = Coverage::new(4, 4);
        assert!(isolines(&cov, 0.5).is_empty());
    }
}
