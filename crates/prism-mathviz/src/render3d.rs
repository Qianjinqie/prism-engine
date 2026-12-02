//! 3D 示意图渲染内核（V3.2 · P0-c）：投影 / 面片 / 深度排序（非光追）。
//!
//! # 深度排序（架构 §5.3 钉死）
//! 排序键 = `(depth_bucket: i32, face_id: u32, sub_id: u8)`，**全序整数**，
//! 先远后近（painter 算法）；`depth_bucket = (z_view · 1e4).round() as i32`
//! （相机空间 z，越大越远），并列按 `face_id`（行主序生成序号）→ `sub_id`
//! tie-break。半透明用 `blend_pixel_over` 固定远→近顺序，逐位确定。
//!
//! # 非光追
//! 只做透视/正交投影 + 线框线段 + 半透明多边形填充，走 `prism-raster`
//! 的 `draw_line` / `fill_path`；**不 import `prism-rt`**（Q2）。

use prism_math::det_scalar::det_sqrt;
use prism_raster::composite::{blend_pixel_over, draw_line, fill_path};
use prism_raster::geom::{Point, Transform};
use prism_raster::path::PathBuilder;
use prism_raster::scanline::FillRule;
use prism_io::Fbuf16F;

use crate::components::Viewport;

/// 视空间深度量化倍率（架构钉死 1e4）。
const DEPTH_SCALE: f64 = 1e4;

/// 深度缓冲（2D 组件用空实现；Surface3D 存排序键表）。
#[derive(Debug, Clone, Default)]
pub struct ZBuffer {
    /// 深度桶（每面片一个）。
    pub depth: Vec<i32>,
    /// 面片 id（生成序）。
    pub face_id: Vec<u32>,
    /// 子面片 id。
    pub sub_id: Vec<u8>,
}

impl ZBuffer {
    /// 构造空缓冲。
    pub fn new() -> Self {
        Self::default()
    }

    /// 全序排序键：`(-depth_bucket, face_id, sub_id)`。
    /// 首分量取负使「键升序」等价于「z 大（远）先画」（painter 算法）；
    /// 并列按 face_id → sub_id tie-break，仍是全序整数元组。
    pub fn sort_key(depth: i32, face_id: u32, sub_id: u8) -> (i32, u32, u8) {
        (-depth, face_id, sub_id)
    }

    /// 按排序键升序（远→近）返回面片索引序列。
    pub fn order(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.depth.len()).collect();
        idx.sort_by_key(|&i| Self::sort_key(self.depth[i], self.face_id[i], self.sub_id[i]));
        idx
    }
}

/// 3D 视图参数（相机空间 + 视口）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View3DState {
    /// 相机位置 (x,y,z)。
    pub eye: (f64, f64, f64),
    /// 观察目标 (x,y,z)。
    pub target: (f64, f64, f64),
    /// 视场角（弧度）。
    pub fov: f64,
    /// 视口。
    pub viewport: Viewport,
}

/// 投影后的面片（设备像素多边形 + 深度键）。
#[derive(Debug, Clone)]
pub struct Face {
    /// 设备像素顶点（行主序）。
    pub points: Vec<(f32, f32)>,
    /// 深度桶（整数，越大越远）。
    pub depth_bucket: i32,
    /// 面片生成序号（tie-break）。
    pub face_id: u32,
    /// 子面片序号（0=微元，1=网格线）。
    pub sub_id: u8,
    /// 填充颜色 RGBA（直通 alpha）。
    pub color: [f32; 4],
}

impl Face {
    /// 全序排序键（首分量取负使升序=远→近）。
    pub fn sort_key(&self) -> (i32, u32, u8) {
        (-self.depth_bucket, self.face_id, self.sub_id)
    }
}

/// 透视投影：3D 世界点 → (设备像素 x, y, 相机空间 z)。
///
/// 相机看向 −z（eye → target 为视线方向），先做视图变换（看向 target 的
/// 简化正交基），再透视除法 `x' = x·f/z`、`y' = y·f/z`（f = 1/tan(fov/2)），
/// 最后映射到视口。深度用相机空间 z（越大越远）。
pub fn project_perspective(
    p: (f64, f64, f64),
    view: &View3DState,
) -> (f32, f32, f64) {
    let eye = view.eye;
    let target = view.target;
    // 视线方向（前向量）。
    let fx: f64 = target.0 - eye.0;
    let fy: f64 = target.1 - eye.1;
    let fz: f64 = target.2 - eye.2;
    let flen: f64 = det_sqrt(fx * fx + fy * fy + fz * fz);
    let (fx, fy, fz) = if flen > 0.0 { (fx / flen, fy / flen, fz / flen) } else { (0.0, 0.0, -1.0) };
    // 右向量 = forward × up(0,1,0) 归一。
    let rx: f64 = fy * 0.0 - fz * 1.0;
    let ry: f64 = fz * 0.0 - fx * 0.0;
    let rz: f64 = fx * 1.0 - fy * 0.0;
    let rlen: f64 = det_sqrt(rx * rx + ry * ry + rz * rz);
    let (rx, ry, rz) = if rlen > 0.0 { (rx / rlen, ry / rlen, rz / rlen) } else { (1.0, 0.0, 0.0) };
    // 上向量 = right × forward。
    let ux: f64 = ry * fz - rz * fy;
    let uy: f64 = rz * fx - rx * fz;
    let uz: f64 = rx * fy - ry * fx;
    // 相机空间：dx = p − eye；xc = dot(d,right)，yc = dot(d,up)，zc = −dot(d,forward)。
    let dx: f64 = p.0 - eye.0;
    let dy: f64 = p.1 - eye.1;
    let dz: f64 = p.2 - eye.2;
    let xc: f64 = dx * rx + dy * ry + dz * rz;
    let yc: f64 = dx * ux + dy * uy + dz * uz;
    let zc: f64 = dx * fx + dy * fy + dz * fz;
    // 透视除法（z 保护：太近钳到 0.1）。
    let zsafe: f64 = zc.max(0.1);
    // focal = 1/tan(fov/2) = cos(fov/2)/sin(fov/2)（全 det_*，禁系统超越函数库）。
    let half: f64 = view.fov * 0.5;
    let focal: f64 = crate::complex::det_cos_f64(half) / crate::complex::det_sin_f64(half);
    let ndc_x: f64 = xc * focal / zsafe;
    let ndc_y: f64 = yc * focal / zsafe;
    let v = view.viewport;
    let px: f32 = (v.x0 as f64 + (ndc_x * 0.5 + 0.5) * v.w as f64) as f32;
    let py: f32 = (v.y0 as f64 + (0.5 - ndc_y * 0.5) * v.h as f64) as f32;
    (px, py, zc)
}

/// 正交投影（2.5D 降级：`RenderDim::Orthographic25D` 用）。
/// 视空间深度仍取 z（用于排序键），只改投影矩阵（正交替透视）。
pub fn project_ortho(p: (f64, f64, f64), view: &View3DState) -> (f32, f32, f64) {
    let v = view.viewport;
    let xc: f64 = p.0 - view.eye.0;
    let yc: f64 = p.1 - view.eye.1;
    let zc: f64 = p.2 - view.eye.2;
    // 手绘透视：x 随深度轻微收缩（伪 2.5D），深度只影响视觉不丢联动语义。
    let shrink: f64 = 1.0 / (1.0 + (zc * 0.08).max(-0.5));
    let ndc_x: f64 = xc * shrink * 0.25;
    let ndc_y: f64 = yc * 0.25;
    let px: f32 = (v.x0 as f64 + (ndc_x * 0.5 + 0.5) * v.w as f64) as f32;
    let py: f32 = (v.y0 as f64 + (0.5 - ndc_y * 0.5) * v.h as f64) as f32;
    (px, py, zc)
}

/// 深度桶量化（整数，架构钉死 1e4；越大越远）。
pub fn depth_bucket(z_view: f64) -> i32 {
    (z_view * DEPTH_SCALE).round() as i32
}

/// 渲染面片序列：全序排序（远→近）后逐个填充 + 描边。
///
/// 半透明用 `blend_pixel_over` 固定远→近叠加；网格线（`sub_id=1`）只描边。
pub fn render_faces(fbuf: &mut Fbuf16F, faces: &[Face], z: &mut ZBuffer) {
    z.depth.clear();
    z.face_id.clear();
    z.sub_id.clear();
    for f in faces {
        z.depth.push(f.depth_bucket);
        z.face_id.push(f.face_id);
        z.sub_id.push(f.sub_id);
    }
    let order: Vec<usize> = z.order();
    for i in order {
        let face = &faces[i];
        if face.points.len() < 2 {
            continue;
        }
        if face.sub_id == 1 {
            // 网格线：逐段描边。
            for w in face.points.windows(2) {
                draw_line(
                    fbuf,
                    Point::new(w[0].0, w[0].1),
                    Point::new(w[1].0, w[1].1),
                    1.0,
                    face.color,
                );
            }
        } else {
            // 半透明面片：扫描线填充（fill_path 内部走 blend_pixel_over）。
            let mut pb = PathBuilder::new();
            pb.move_to(Point::new(face.points[0].0, face.points[0].1));
            for p in face.points.iter().skip(1) {
                pb.line_to(Point::new(p.0, p.1));
            }
            pb.close();
            fill_path(fbuf, &pb, &Transform::IDENTITY, face.color, FillRule::Winding);
        }
    }
}

/// 单像素半透明混合（供组件拼装；远→近固定顺序）。
pub fn blend(src: [f32; 4], dst: [f32; 4]) -> [f32; 4] {
    blend_pixel_over(src, dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_key_is_total_order() {
        let a = ZBuffer::sort_key(100, 1, 0);
        let b = ZBuffer::sort_key(100, 2, 0);
        let c = ZBuffer::sort_key(100, 1, 1);
        assert!(b > a, "face_id tie-break");
        assert!(c > a, "sub_id tie-break");
        assert!(ZBuffer::sort_key(99, 999, 9) > a, "深度大（远）者键更小：先画");
    }

    #[test]
    fn depth_bucket_quantization() {
        assert_eq!(depth_bucket(1.0), 10000);
        assert_eq!(depth_bucket(-2.5), -25000);
        assert_eq!(depth_bucket(0.00004), 0);
    }

    #[test]
    fn zbuffer_order_is_far_to_near() {
        let mut z = ZBuffer::new();
        z.depth = vec![10, 20, 20, 10];
        z.face_id = vec![0, 0, 0, 0];
        z.sub_id = vec![0, 0, 0, 0];
        assert_eq!(z.order(), vec![1, 2, 0, 3], "深度 20（远）在前，同深度 face_id 升序");
    }

    #[test]
    fn projection_is_deterministic() {
        let view = View3DState {
            eye: (0.0, 0.0, 5.0),
            target: (0.0, 0.0, 0.0),
            fov: 1.0,
            viewport: Viewport::new(0.0, 0.0, 640.0, 480.0, -1.0, 1.0, -1.0, 1.0),
        };
        let a = project_perspective((1.0, 1.0, 0.0), &view);
        let b = project_perspective((1.0, 1.0, 0.0), &view);
        assert_eq!(a, b);
        assert!(a.2 > 0.0, "相机空间 z 为正（视空间深度）");
    }
}
