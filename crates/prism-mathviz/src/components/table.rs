//! `Table` 组件（V3.2 · P0-c；V3.3 · T02 真正绘制单元格文本）。
//!
//! # V3.3 补的是什么（V3.2 缺陷：表格里只有几个小点）
//! V3.2 的 `render_table` 只画 booktabs 三线 + 高亮填充 + 「小数点锚短横」——
//! `TableCell::Text` **从未被绘制**，`TableCell::Number` 只留 4 px 短横。观众看到
//! 的「表格」是一堆点和一条线。V3.3 用组件层「笔」（[`super::text`]）把每个单元
//! 真的写出来：表头左对齐冷白、数字按小数点右对齐、高亮填充垫在文字**之下**。
//!
//! # 对齐规则（确定性）
//! - 表头（`r < header_rows`）：`HAlign::Left`，冷白满 alpha；
//! - 数字：按 `align.decimal_point_x` **小数点锚**定位（整数部分宽度决定笔位）；
//! - 其余文本：`HAlign::Left`，`pad_x` 内边距。

use prism_io::Fbuf16F;
use prism_raster::draw_line;
use prism_raster::geom::Point;

use super::text::{draw_text_counted, text_width, GlyphMemo, TextSpec};
use super::{MathComponent, COLOR_FILL, COLOR_HIGHLIGHT, COLOR_TEXT};
use crate::eval::EvalContext;
use crate::render3d::ZBuffer;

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

/// 定点格式化（`−0` 归一；非有限值写 `"—"`，不 panic、不写 `NaN`）。
pub fn format_number(v: f64, decimals: u32) -> String {
    if !v.is_finite() {
        return "—".to_string();
    }
    let d: u32 = decimals.min(9);
    // `+ 0.0` 把 −0 归一为 +0（只影响符号位）。
    let text: String = format!("{:.*}", d as usize, v + 0.0);
    if let Some(rest) = text.strip_prefix("-0") {
        // `-0.000` 归零；`-0.5` 是真负数，保留。
        let only_zero: bool = rest.chars().all(|c| c == '0' || c == '.');
        if only_zero {
            return format!("0{rest}");
        }
    }
    text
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
    /// 字号（px；V3.3，默认 18）。
    pub font_px: f32,
    /// 表头行数（V3.3，默认 1）：左对齐 + 冷白 + 中线加粗。
    pub header_rows: usize,
    /// 单元格水平内边距（px；V3.3，默认 10）。
    pub pad_x: f32,
    /// 文本色（V3.3，默认 COLOR_TEXT）。
    pub text_color: [f32; 4],
}

impl Table {
    /// 构造表格。
    pub fn new(origin: (f32, f32), col_w: Vec<f32>, row_h: f32, rows: Vec<Vec<TableCell>>) -> Self {
        Self {
            origin,
            col_w,
            row_h,
            rows,
            booktabs_rule: [2.0, 1.0, 2.0],
            highlights: Vec::new(),
            font_px: 18.0,
            header_rows: 1,
            pad_x: 10.0,
            text_color: COLOR_TEXT,
        }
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

    /// 渲染表格（旧入口；内部用内嵌 Regular 单例 + 局部备忘）。
    pub fn render_table(&self, fbuf: &mut Fbuf16F) {
        let mut memo = GlyphMemo::regular();
        let _ = self.render_table_with_font(fbuf, &mut memo);
    }

    /// 渲染表格（带字体备忘；返回**实际画出的字形数**）。
    pub fn render_table_with_font(&self, fbuf: &mut Fbuf16F, memo: &mut GlyphMemo) -> usize {
        let w: f32 = self.width_px();
        let h: f32 = self.height_px();
        let x0: f32 = self.origin.0;
        let y0: f32 = self.origin.1;
        // 1) 高亮单元填充（先填后写，文字永远压在高亮之上）。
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
        // 2) booktabs 三线：顶线、表头下线、底线（青色强调）。
        let rules = [
            (y0, self.booktabs_rule[0]),
            (y0 + self.row_h * self.header_rows.max(1) as f32, self.booktabs_rule[1]),
            (y0 + h, self.booktabs_rule[2]),
        ];
        for (ry, thick) in rules {
            draw_line(fbuf, Point::new(x0, ry), Point::new(x0 + w, ry), thick, COLOR_FILL);
        }
        // 3) 单元格文本（V3.3 主体）。
        let mut glyphs: usize = 0;
        if self.font_px > 0.0 {
            for (r, row) in self.rows.iter().enumerate() {
                let header: bool = r < self.header_rows;
                for (c, cell) in row.iter().enumerate() {
                    if c >= self.col_w.len() {
                        continue;
                    }
                    let (cx, cy) = self.cell_origin(r, c);
                    let cw: f32 = self.col_w[c];
                    let baseline: f32 = cy + self.row_h * 0.5 + self.font_px * 0.36;
                    let color: [f32; 4] = if header {
                        self.text_color
                    } else {
                        [self.text_color[0], self.text_color[1], self.text_color[2], 0.86]
                    };
                    let spec = TextSpec::new(self.font_px, color);
                    match cell {
                        TableCell::Empty => {}
                        TableCell::Text(s) => {
                            if s.is_empty() {
                                continue;
                            }
                            let tx: f32 = cx + self.pad_x;
                            glyphs += draw_text_counted(fbuf, memo, s, tx, baseline, &spec);
                        }
                        TableCell::Number { value, decimals, align } => {
                            let text: String = format_number(*value, *decimals);
                            // 小数点锚：整数部分宽度决定笔位（小数点落到锚上）。
                            let dot_at: usize = text.find('.').unwrap_or(text.len());
                            let prefix: &str = &text[..dot_at];
                            let pw: f32 = text_width(memo.font(), prefix, self.font_px);
                            let mut tx: f32 = align.decimal_point_x - pw;
                            // 不许越出本单元左缘（窄列 / 越界锚点的诚实兜底）。
                            let min_x: f32 = cx + self.pad_x;
                            if !tx.is_finite() || tx < min_x {
                                tx = min_x;
                            }
                            // 也不许把文字推出单元右缘。
                            let full_w: f32 = text_width(memo.font(), &text, self.font_px);
                            if tx + full_w > cx + cw {
                                tx = (cx + cw - full_w - 2.0).max(min_x);
                            }
                            glyphs += draw_text_counted(fbuf, memo, &text, tx, baseline, &spec);
                        }
                    }
                }
            }
        }
        glyphs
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

    fn sample() -> Table {
        let rows = vec![
            vec![
                TableCell::Text("n".into()),
                TableCell::Text("p".into()),
                TableCell::Text("积".into()),
            ],
            vec![
                TableCell::Number { value: 1.0, decimals: 0, align: NumAlign { decimal_point_x: 210.0 } },
                TableCell::Number { value: 2.0, decimals: 0, align: NumAlign { decimal_point_x: 210.0 } },
                TableCell::Number { value: 0.5, decimals: 3, align: NumAlign { decimal_point_x: 210.0 } },
            ],
            vec![
                TableCell::Number { value: 3.0, decimals: 0, align: NumAlign { decimal_point_x: 210.0 } },
                TableCell::Number { value: 5.0, decimals: 0, align: NumAlign { decimal_point_x: 210.0 } },
                TableCell::Number { value: 0.833, decimals: 3, align: NumAlign { decimal_point_x: 210.0 } },
            ],
        ];
        Table::new((20.0, 20.0), vec![60.0, 60.0, 160.0], 40.0, rows)
    }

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

    /// V3.3：3 列 × 2 行（含表头）必须真的画出 ≥ 12 个字形。
    #[test]
    fn table_writes_cell_text() {
        let t = sample();
        let mut memo = GlyphMemo::regular();
        let mut fb = Fbuf16F::new(280, 160);
        let n = t.render_table_with_font(&mut fb, &mut memo);
        assert!(n >= 12, "单元格字形数须 ≥ 12（实测 {n}）");
        let lit = fb.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit > 200, "表格须有可见文字像素（实测 {lit}）");
    }

    /// 反向：`font_px = 0` ⇒ 字形数归零、亮像素显著减少（证明文字真的来自笔）。
    #[test]
    fn table_text_can_be_disabled() {
        let mut t = sample();
        t.font_px = 0.0;
        let mut memo = GlyphMemo::regular();
        let mut a = Fbuf16F::new(280, 160);
        let mut b = Fbuf16F::new(280, 160);
        let n0 = t.render_table_with_font(&mut a, &mut memo);
        let n1 = sample().render_table_with_font(&mut b, &mut memo);
        assert_eq!(n0, 0);
        assert!(n1 > 0, "正常字号必须画出字形（实测 {n1}）");
        let lit0 = a.pixels.chunks(4).filter(|p| p[3] != 0).count();
        let lit1 = b.pixels.chunks(4).filter(|p| p[3] != 0).count();
        assert!(lit1 > lit0 + 100, "文字须明显增加亮像素：{lit1} vs {lit0}（仅三线）");
    }

    /// 数字按小数点锚对齐：两行数字的可见墨迹必须落在同一列区间内。
    #[test]
    fn numbers_align_on_decimal_point() {
        let rows = vec![
            vec![TableCell::Number { value: 1.5, decimals: 1, align: NumAlign { decimal_point_x: 200.0 } }],
            vec![TableCell::Number { value: 12.25, decimals: 2, align: NumAlign { decimal_point_x: 200.0 } }],
        ];
        let t = Table::new((20.0, 20.0), vec![260.0], 40.0, rows);
        let mut memo = GlyphMemo::regular();
        let mut fb = Fbuf16F::new(300, 120);
        t.render_table_with_font(&mut fb, &mut memo);
        // 逐行取最右亮像素列（数字右缘），两行须接近（同锚 ⇒ 右缘相差 ≤ 字宽级）。
        let right_of_row = |row: usize| -> usize {
            let y = (20.0 + 40.0 * row as f32 + 20.0) as u32;
            let mut best = 0usize;
            for x in 0..300u32 {
                let v = fb.pixels[((y as usize) * 300 + x as usize) * 4 + 3];
                if v > 0 {
                    best = x as usize;
                }
            }
            best
        };
        let (a, b) = (right_of_row(0), right_of_row(1));
        assert!(a > 100 && b > 100, "两行都必须画出数字（{a} / {b}）");
        // 小数点锚相同 ⇒ 右缘只差最后一位小数的宽度（≤ 14 px）。
        assert!(a.abs_diff(b) <= 14, "两行数字右缘须对齐：{a} vs {b}");
    }

    #[test]
    fn table_render_is_deterministic() {
        let t = sample();
        let mut memo = GlyphMemo::regular();
        let mut a = Fbuf16F::new(280, 160);
        let mut b = Fbuf16F::new(280, 160);
        t.render_table_with_font(&mut a, &mut memo);
        t.render_table_with_font(&mut b, &mut memo);
        assert_eq!(a.pixels, b.pixels, "同输入两次渲染逐字节一致");
    }

    #[test]
    fn format_number_normalizes_negative_zero_and_nonfinite() {
        assert_eq!(format_number(-0.0, 3), "0.000");
        assert_eq!(format_number(-0.0001, 3), "0.000");
        assert_eq!(format_number(-1.5, 1), "-1.5");
        assert_eq!(format_number(f64::NAN, 2), "—");
        assert_eq!(format_number(f64::INFINITY, 2), "—");
    }
}
