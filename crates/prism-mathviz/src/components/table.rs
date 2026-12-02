//! `Table` 组件（V3.2 · P0-c）：booktabs 三线表 + 绿/青高亮单元格 + 数字对列。
//!
//! 数字按小数点严格对列（复用 P0-b 间距规则精神：确定性的列宽表）。

use prism_io::Fbuf16F;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::{COLOR_FILL, COLOR_HIGHLIGHT, COLOR_TEXT};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;
use super::MathComponent;

/// 数字对齐方式。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumAlign {
    /// 小数点所在列锚（设备 x，px）。
    pub decimal_point_x: f32,
}

/// 表格单元。
#[derive(Debug, Clone, PartialEq)]
pub enum TableCell {
    /// 文本单元。
    Text(String),
    /// 数字单元（`decimals` 定点格式化；`align` 决定小数点锚）。
    Number {
        /// 数值。
        value: f64,
        /// 小数位。
        decimals: u32,
        /// 对齐锚。
        align: NumAlign,
    },
    /// 空单元。
    Empty,
}

/// booktabs 三线表组件。
#[derive(Debug, Clone)]
pub struct Table {
    /// 左上角设备坐标。
    pub origin: (f32, f32),
    /// 各列宽（px）。
    pub col_w: Vec<f32>,
    /// 行高（px）。
    pub row_h: f32,
    /// 单元（行主序）。
    pub rows: Vec<Vec<TableCell>>,
    /// 三条横线粗细 `[top, mid, bottom]`（px）。
    pub booktabs_rule: [f32; 3],
    /// 高亮单元坐标（行, 列）；命中则填绿（否则透明）。
    pub highlights: Vec<(usize, usize)>,
}

impl Table {
    /// 构造表格。
    pub fn new(origin: (f32, f32), col_w: Vec<f32>, row_h: f32, rows: Vec<Vec<TableCell>>) -> Self {
        Self { origin, col_w, row_h, rows, booktabs_rule: [2.0, 1.0, 2.0], highlights: Vec::new() }
    }

    /// 追加高亮单元。
    pub fn with_highlight(mut self, row: usize, col: usize) -> Self {
        self.highlights.push((row, col));
        self
    }

    /// 表格总宽（px）。
    pub fn width_px(&self) -> f32 {
        self.col_w.iter().sum()
    }

    /// 表格总高（px）。
    pub fn height_px(&self) -> f32 {
        self.row_h * self.rows.len() as f32
    }

    /// 单元左上角设备坐标。
    pub fn cell_origin(&self, row: usize, col: usize) -> (f32, f32) {
        let x: f32 = self.col_w.iter().take(col).sum();
        (self.origin.0 + x, self.origin.1 + self.row_h * row as f32)
    }

    /// 该单元是否高亮。
    pub fn is_highlight(&self, row: usize, col: usize) -> bool {
        self.highlights.contains(&(row, col))
    }

    /// 渲染表格（三线 + 高亮 + 数字锚点短横）。
    pub fn render_table(&self, fbuf: &mut Fbuf16F) {
        let w: f32 = self.width_px();
        let h: f32 = self.height_px();
        let x0: f32 = self.origin.0;
        let y0: f32 = self.origin.1;
        let line = [COLOR_TEXT[0], COLOR_TEXT[1], COLOR_TEXT[2], 0.9];
        // 高亮单元填充（逐像素矩形）。
        for &(r, c) in &self.highlights {
            if r >= self.rows.len() || c >= self.col_w.len() {
                continue;
            }
            let (cx, cy) = self.cell_origin(r, c);
            let cw: f32 = self.col_w[c];
            for py in (cy as u32)..((cy + self.row_h) as u32) {
                for px in (cx as u32)..((cx + cw) as u32) {
                    if px < fbuf.width && py < fbuf.height {
                        let dst = fbuf.get(px, py);
                        fbuf.set(px, py, crate::render3d::blend(COLOR_HIGHLIGHT, dst));
                    }
                }
            }
        }
        // booktabs 三线：顶线、表头下线、底线（青色强调）。
        let rules = [
            (y0, self.booktabs_rule[0]),
            (y0 + self.row_h, self.booktabs_rule[1]),
            (y0 + h, self.booktabs_rule[2]),
        ];
        for (ry, thick) in rules {
            draw_line(fbuf, Point::new(x0, ry), Point::new(x0 + w, ry), thick, COLOR_FILL);
        }
        // 数字单元的小数点锚点（短横标记，证明按列对齐）。
        for (r, row) in self.rows.iter().enumerate() {
            for cell in row.iter() {
                if let TableCell::Number { align, .. } = cell {
                    let dy: f32 = y0 + self.row_h * (r as f32 + 0.75);
                    draw_line(
                        fbuf,
                        Point::new(align.decimal_point_x - 2.0, dy),
                        Point::new(align.decimal_point_x + 2.0, dy),
                        1.0,
                        line,
                    );
                }
            }
        }
    }
}

impl MathComponent for Table {
    fn render(&self, fbuf: &mut Fbuf16F, _ctx: &EvalContext, _z: &mut ZBuffer) {
        self.render_table(fbuf);
    }
}

/// 统一小数点列锚：把每行数字单元映射到同一锚点（booktabs 对列核心）。
pub fn align_decimal_points(rows: Vec<Vec<TableCell>>, anchor_x: f32) -> Vec<Vec<TableCell>> {
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| match cell {
                    TableCell::Number { value, decimals, .. } => TableCell::Number {
                        value,
                        decimals,
                        align: NumAlign { decimal_point_x: anchor_x },
                    },
                    other => other,
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_alignment_sets_anchor() {
        let rows = vec![vec![
            TableCell::Number { value: 1.644934, decimals: 4, align: NumAlign { decimal_point_x: 0.0 } },
        ]];
        let aligned = align_decimal_points(rows, 100.0);
        match &aligned[0][0] {
            TableCell::Number { align, .. } => assert_eq!(align.decimal_point_x, 100.0),
            _ => panic!("应为数字单元"),
        }
    }

    #[test]
    fn table_dimensions() {
        let t = Table::new((10.0, 20.0), vec![100.0, 120.0], 30.0, vec![vec![], vec![]]);
        assert_eq!(t.width_px(), 220.0);
        assert_eq!(t.height_px(), 60.0);
        assert_eq!(t.cell_origin(1, 1), (110.0, 50.0));
    }
}
