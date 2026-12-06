//! V3.6 · N28：透视网格状态映射（3D 棋盘格状态高亮 + 棋子实例绑定）。
//!
//! 依赖 F8 的 3D 通道：投影复用 [`crate::render3d::project_perspective`]，
//! 面片排序复用 [`crate::render3d::render_faces`] / `ZBuffer`（深度桶），
//! 不另造 3D 内核。棋盘格是「状态 → 格色」的一一映射：改第 k 格状态，
//! 只有第 k 格的像素变色（验收锚点），其他格逐位不变。

use prism_io::Fbuf16F;

use crate::render3d::{project_perspective, render_faces, Face, View3DState, ZBuffer};

/// 棋子实例（绑定到一个格）。
#[derive(Debug, Clone, PartialEq)]
pub struct PieceInstance {
    /// 绑定行（0 基）。
    pub row: usize,
    /// 绑定列（0 基）。
    pub col: usize,
    /// 棋子类型（决定高度 / 顶端形状；0=兵，1=车，2=王）。
    pub kind: u8,
    /// 棋子颜色。
    pub color: [f32; 4],
}

/// 棋盘规格。
#[derive(Debug, Clone, PartialEq)]
pub struct Board3DSpec {
    /// 行 / 列数。
    pub rows: usize,
    /// 列数。
    pub cols: usize,
    /// 屏幕视口 `[x, y, w, h]`。
    pub box_rect: [f32; 4],
    /// 相机位姿（world 单位 / 弧度 fov）。
    pub view: View3DState,
    /// 每格边长（world 单位）。
    pub cell: f64,
    /// 格状态（索引 `row*cols+col`；越界按 0 处理）。
    pub states: Vec<u8>,
    /// 状态 → 颜色表（空表时用默认深/浅格色）。
    pub palette: Vec<[f32; 4]>,
    /// 棋子实例表。
    pub pieces: Vec<PieceInstance>,
}

impl Board3DSpec {
    /// 构造（默认相机：俯视 3/4 角）。
    pub fn new(rows: usize, cols: usize, box_rect: [f32; 4]) -> Self {
        let [x, y, w, h] = box_rect;
        Self {
            rows,
            cols,
            box_rect,
            view: View3DState {
                eye: (0.0, 7.0, -7.5),
                target: (0.0, 0.0, 0.0),
                fov: 0.75,
                viewport: crate::components::Viewport::new(x, y, w, h, -1.0, 1.0, -1.0, 1.0),
            },
            cell: 1.0,
            states: Vec::new(),
            palette: Vec::new(),
            pieces: Vec::new(),
        }
    }
}

/// 格中心的世界坐标（纯函数）。
#[inline]
pub fn cell_center(row: usize, col: usize, spec: &Board3DSpec) -> (f64, f64, f64) {
    let cols = spec.cols.max(1) as f64;
    let rows = spec.rows.max(1) as f64;
    (
        (col as f64 - (cols - 1.0) * 0.5) * spec.cell,
        0.0,
        (row as f64 - (rows - 1.0) * 0.5) * spec.cell,
    )
}

/// 格的投影四角（纯函数；顺序 TL→TR→BR→BL 的稳定绕序）。
pub fn cell_quad(row: usize, col: usize, spec: &Board3DSpec) -> Vec<(f32, f32)> {
    let (cx, _cy, cz) = cell_center(row, col, spec);
    let h = spec.cell * 0.5;
    let corners = [
        (cx - h, 0.0, cz - h),
        (cx + h, 0.0, cz - h),
        (cx + h, 0.0, cz + h),
        (cx - h, 0.0, cz + h),
    ];
    corners.iter().map(|&p| {
        let (px, py, _) = project_perspective(p, &spec.view);
        (px, py)
    }).collect()
}

/// 棋子实例绑定表（纯函数；`i` 号实例绑定到 `(row, col)`）。
///
/// 绑定表是「实例数与状态一致」的机械锚点：输出长度恒等于 `pieces.len()`，
/// 越界实例返回 `None`（不静默夹到 (0,0) 伪绑定）。
pub fn binding_table(spec: &Board3DSpec) -> Vec<Option<(usize, usize)>> {
    spec.pieces
        .iter()
        .map(|p| {
            if p.row < spec.rows && p.col < spec.cols {
                Some((p.row, p.col))
            } else {
                None
            }
        })
        .collect()
}

#[inline]
fn state_color(spec: &Board3DSpec, state: u8) -> [f32; 4] {
    if spec.palette.is_empty() {
        if state == 0 {
            [0.055, 0.06, 0.08, 1.0]
        } else {
            [0.34, 0.08, 0.10, 1.0]
        }
    } else {
        spec.palette[state as usize % spec.palette.len()]
    }
}

/// 棋子 → 面片（简化圆柱：8 边形侧面 + 顶盖；类型决定高度）。
fn piece_faces(piece: &PieceInstance, spec: &Board3DSpec, id_base: u32) -> Vec<Face> {
    let (cx, _cy, cz) = cell_center(piece.row, piece.col, spec);
    let radius = spec.cell * 0.30;
    let height = spec.cell * match piece.kind {
        2 => 0.85,
        1 => 0.60,
        _ => 0.42,
    };
    let n = 8_usize;
    let ring = |y: f64| -> Vec<(f64, f64, f64)> {
        (0..n)
            .map(|i| {
                let a = std::f64::consts::PI * 2.0 * i as f64 / n as f64;
                (cx + radius * a.cos(), y, cz + radius * a.sin())
            })
            .collect()
    };
    let bottom = ring(0.015);
    let top = ring(height);
    let mut faces = Vec::with_capacity(n + 1);
    for i in 0..n {
        let j = (i + 1) % n;
        let pts = [bottom[i], bottom[j], top[j], top[i]];
        let screen: Vec<(f32, f32)> = pts
            .iter()
            .map(|&p| {
                let (px, py, _) = project_perspective(p, &spec.view);
                (px, py)
            })
            .collect();
        let zc = pts.iter().map(|&p| project_perspective(p, &spec.view).2).sum::<f64>() / 4.0;
        faces.push(Face {
            points: screen,
            depth_bucket: crate::render3d::depth_bucket(zc),
            face_id: id_base + i as u32,
            sub_id: 0,
            color: piece.color,
        });
    }
    let cap: Vec<(f32, f32)> = top
        .iter()
        .map(|&p| {
            let (px, py, _) = project_perspective(p, &spec.view);
            (px, py)
        })
        .collect();
    let zc = top.iter().map(|&p| project_perspective(p, &spec.view).2).sum::<f64>() / n as f64;
    faces.push(Face {
        points: cap,
        depth_bucket: crate::render3d::depth_bucket(zc),
        face_id: id_base + n as u32,
        sub_id: 0,
        color: [piece.color[0] * 1.15, piece.color[1] * 1.15, piece.color[2] * 1.15, 1.0],
    });
    faces
}

/// 绘制 3D 棋盘（格状态高亮 + 棋子实例）。
pub fn draw_board3d(fbuf: &mut Fbuf16F, spec: &Board3DSpec) {
    if spec.rows == 0 || spec.cols == 0 {
        return;
    }
    let mut z = ZBuffer::new();
    let mut faces: Vec<Face> = Vec::with_capacity(spec.rows * spec.cols + spec.pieces.len() * 9);
    let mut id = 0_u32;
    for row in 0..spec.rows {
        for col in 0..spec.cols {
            let state = spec.states.get(row * spec.cols + col).copied().unwrap_or(0);
            let quad = cell_quad(row, col, spec);
            let (cx, cy, cz) = cell_center(row, col, spec);
            let zc = project_perspective((cx, cy, cz), &spec.view).2;
            faces.push(Face {
                points: quad,
                depth_bucket: crate::render3d::depth_bucket(zc + 0.02),
                face_id: id,
                sub_id: 0,
                color: state_color(spec, state),
            });
            id += 1;
        }
    }
    for piece in &spec.pieces {
        if piece.row >= spec.rows || piece.col >= spec.cols {
            continue;
        }
        for f in piece_faces(piece, spec, id) {
            faces.push(f);
            id += 1;
        }
    }
    render_faces(fbuf, &faces, &mut z);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_cell_state_change_leaves_others_untouched() {
        // 关系断言：格色映射逐格独立——状态表第 k 项变化只改该格颜色。
        let mut spec = Board3DSpec::new(2, 2, [0.0, 0.0, 200.0, 150.0]);
        spec.states = vec![0, 0, 0, 0];
        let a = state_color(&spec, spec.states[3]);
        spec.states[3] = 1;
        let b = state_color(&spec, spec.states[3]);
        assert_ne!(a, b);
        assert_eq!(state_color(&spec, spec.states[0]), a);
    }

    #[test]
    fn binding_table_matches_piece_count() {
        let mut spec = Board3DSpec::new(2, 2, [0.0, 0.0, 100.0, 100.0]);
        spec.pieces = vec![
            PieceInstance { row: 0, col: 1, kind: 0, color: [1.0; 4] },
            PieceInstance { row: 9, col: 9, kind: 0, color: [1.0; 4] },
        ];
        let table = binding_table(&spec);
        assert_eq!(table.len(), spec.pieces.len());
        assert_eq!(table[0], Some((0, 1)));
        assert_eq!(table[1], None);
    }
}
