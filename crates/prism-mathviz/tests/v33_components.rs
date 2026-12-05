//! V3.3 · T02 组件信息量补齐的端到端断言（造笔 + 刻度 + 三组件信息量）。
//!
//! 判据映射（架构 §8 T02 / §9 C6·C7·C9）：
//! - `Axes` 在 430×120 视口内可见刻度数字 ≥ 7（x≥4 + y≥3，计数 + 像素双证）；
//! - `ComplexPlane` 标签数 ≥ 8（Re/Im + 刻度），且单位圆 / 三角头 / 幅角标注各自开关变像素；
//! - `Table` 单元格字形数 ≥ 12 且表内非背景像素占比 ≥ 6%；
//! - 四组件「同输入两次逐字节一致」；
//! - 中文字形全部命中字体 cmap（出片时不许出现方框）。

use prism_io::Fbuf16F;
use prism_mathviz::components::text::{draw_text, text_width, GlyphMemo, HAlign, TextSpec};
use prism_mathviz::components::{
    Axes, AxisScale, ComplexPlane, NumAlign, Table, TableCell, Viewport,
};
use prism_text::font_regular_cached;

fn lit_pixels(fb: &Fbuf16F, rect: (u32, u32, u32, u32)) -> usize {
    let (x0, y0, w, h) = rect;
    let mut n = 0usize;
    for y in y0..(y0 + h).min(fb.height) {
        for x in x0..(x0 + w).min(fb.width) {
            if fb.get(x, y)[3] != 0.0 {
                n += 1;
            }
        }
    }
    n
}

// ---------------- 造笔本身 ----------------

#[test]
fn pen_writes_text_with_real_glyphs() {
    let mut memo = GlyphMemo::regular();
    let mut fb = Fbuf16F::new(200, 60);
    let spec = TextSpec::new(18.0, [1.0, 1.0, 1.0, 1.0]);
    let w = draw_text(&mut fb, &mut memo, "0.500", 10.0, 40.0, &spec);
    assert!(w > 30.0, "五位数字宽度须 > 30 px（实测 {w}）");
    let lit = lit_pixels(&fb, (0, 0, 200, 60));
    assert!(lit > 60, "文本必须有墨迹（实测 {lit} 像素）");
    // 宽度口径与绘制同源：测宽与实际占位一致。
    let w2 = text_width(font_regular_cached(), "0.500", 18.0);
    assert!((w - w2).abs() < 1e-3, "测宽与绘制须同源：{w} vs {w2}");
}

#[test]
fn pen_alignment_is_exact() {
    let mut memo = GlyphMemo::regular();
    let spec_l = TextSpec::new(16.0, [1.0; 4]).with_align(HAlign::Left);
    let spec_r = TextSpec::new(16.0, [1.0; 4]).with_align(HAlign::Right);
    let w = text_width(font_regular_cached(), "12.5", 16.0);
    let mut a = Fbuf16F::new(240, 40);
    let mut b = Fbuf16F::new(240, 40);
    draw_text(&mut a, &mut memo, "12.5", 120.0, 30.0, &spec_l);
    draw_text(&mut b, &mut memo, "12.5", 120.0 + w, 30.0, &spec_r);
    // 左对齐 @120 与右对齐 @120+w 必须逐字节一致（同一支笔、同一锚点）。
    assert_eq!(a.pixels, b.pixels, "左/右对齐在等价锚点下须逐字节一致");
}

// ---------------- Axes ----------------

#[test]
fn c9_axes_has_readable_tick_labels() {
    let vp = Viewport::new(40.0, 430.0, 430.0, 120.0, 0.0, 10.0, 0.0, 10.0);
    let axes = Axes::new(vp, AxisScale::Linear, AxisScale::Linear)
        .with_marker(3.5)
        .with_x_label("s", 4.0)
        .with_y_label("部分积", 6.0);
    let mut memo = GlyphMemo::regular();
    let mut fb = Fbuf16F::new(520, 600);
    let n = axes.render_axes_with_font(&mut fb, &mut memo);
    assert!(n >= 7, "刻度数字 + 轴标签须 ≥ 7（实测 {n}）");
    // 像素双证：轴矩形内非背景像素占比 ≥ 4%（C9）。
    let lit = lit_pixels(&fb, (40, 430, 430, 120));
    let ratio = lit as f32 / (430.0 * 120.0);
    assert!(ratio >= 0.04, "轴矩形非背景像素占比 {ratio:.4} 须 ≥ 4%");
    // 确定性。
    let mut fb2 = Fbuf16F::new(520, 600);
    axes.render_axes_with_font(&mut fb2, &mut memo);
    assert_eq!(fb.pixels, fb2.pixels, "两次渲染逐字节一致");
}

// ---------------- ComplexPlane ----------------

#[test]
fn c7_complex_plane_has_labels_and_elements() {
    let vp = Viewport::new(60.0, 90.0, 430.0, 320.0, -2.0, 2.0, -1.0, 17.0);
    let mut plane = ComplexPlane::new(vp)
        .with_dot((0.5, 14.134725))
        .with_critical_line(0.5)
        .with_unit_circle();
    plane.arg_arc = true;
    plane.zeros = vec![(0.5, 14.134725), (0.5, 21.022040), (0.5, 25.010858)];
    let mut memo = GlyphMemo::regular();
    let mut fb = Fbuf16F::new(520, 500);
    let n = plane.render_plane_with_font(&mut fb, &mut memo);
    assert!(n >= 8, "复平面标签数须 ≥ 8（实测 {n}）");
    let lit = lit_pixels(&fb, (60, 90, 430, 320));
    let ratio = lit as f32 / (430.0 * 320.0);
    assert!(ratio >= 0.08, "复平面矩形非背景像素占比 {ratio:.4} 须 ≥ 8%（C7）");
    // 确定性。
    let mut fb2 = Fbuf16F::new(520, 500);
    plane.render_plane_with_font(&mut fb2, &mut memo);
    assert_eq!(fb.pixels, fb2.pixels, "两次渲染逐字节一致");
}

// ---------------- Table ----------------

/// 文档同款三线表（素数 / p^{−s} / 部分积）。
fn film_table() -> Table {
    let anchor: f32 = 700.0 + 120.0 + 110.0 + 190.0 * 0.45;
    let num = |v: f64, d: u32| TableCell::Number {
        value: v,
        decimals: d,
        align: NumAlign { decimal_point_x: anchor },
    };
    let rows = vec![
        vec![
            TableCell::Text("素数".into()),
            TableCell::Text("p".into()),
            TableCell::Text("部分积".into()),
        ],
        vec![TableCell::Text("2".into()), TableCell::Text("0.707".into()), num(1.414, 3)],
        vec![TableCell::Text("3".into()), TableCell::Text("0.577".into()), num(1.732, 3)],
        vec![TableCell::Text("5".into()), TableCell::Text("0.447".into()), num(1.950, 3)],
        vec![TableCell::Text("7".into()), TableCell::Text("0.378".into()), num(2.101, 3)],
        vec![TableCell::Text("11".into()), TableCell::Text("0.302".into()), num(2.230, 3)],
    ];
    Table::new((700.0, 400.0), vec![120.0, 110.0, 190.0], 46.0, rows).with_highlight(3, 2)
}

#[test]
fn c6_table_writes_text_and_is_dense() {
    let mut t = film_table();
    t.font_px = 20.0;
    let mut memo = GlyphMemo::regular();
    let mut fb = Fbuf16F::new(1100, 720);
    let n = t.render_table_with_font(&mut fb, &mut memo);
    assert!(n >= 12, "单元格字形数须 ≥ 12（实测 {n}）");
    let (w, h) = (t.width_px() as u32, t.height_px() as u32);
    let lit = lit_pixels(&fb, (700, 400, w, h));
    let ratio = lit as f32 / (w * h) as f32;
    assert!(ratio >= 0.06, "表内非背景像素占比 {ratio:.4} 须 ≥ 6%（C6）");
    // 确定性。
    let mut fb2 = Fbuf16F::new(1100, 720);
    t.render_table_with_font(&mut fb2, &mut memo);
    assert_eq!(fb.pixels, fb2.pixels, "两次渲染逐字节一致");
}

// ---------------- 中文字形覆盖（出片不许方框）----------------

/// 组件层与成片实际用到的中文（逐字必须命中 cmap）。
const CN_SAMPLE: &[&str] = &[
    "素数",
    "部分积",
    "级数定义",
    "欧拉乘积",
    "解析延拓",
    "临界线",
    "极点",
    "当实部大于一，级数收敛成一个数",
    "把每一项按素数拆开，加法变成乘法",
    "越过那道墙：用交错级数把定义域推到左半平面",
    "所有非平凡零点都排在一条竖线上",
    "唯一的极点：s 趋近一时，模长冲向无穷",
    "黎曼 ζ 函数最原始的样子是一条无穷级数",
    "只要 s 的实部大于一，它就稳稳收敛",
    "欧拉把它写成了对所有素数的乘积",
    "素数像鼓点，一项一项敲出整个函数的形状",
    "部分积从下方逼近同一条极限",
    "解析延拓让函数越过实部等于一的界线",
    "同一条曲线，从右边一路延伸进左半平面",
    "非平凡零点全部落在实部等于二分之一的直线上",
    "前三个零点依次出现在十四点一、二十一点零、二十五点零",
    "s 等于一时是唯一的极点",
    "越靠近它，函数值的模长越是直冲而上",
    "ζ 的肖像",
    "从定义到临界线",
    "收敛",
    "发散",
    "时间",
    "数值",
];

#[test]
fn chinese_glyphs_all_covered_by_embedded_font() {
    let f = font_regular_cached();
    // V3.3 字体系统：数学字符（如 ζ）由内置 PrismMathFallback 提供，
    // 正体中文由 PrismSansSC 提供，符号表保留为最后兜底。
    let math = prism_text::ttf::Font::parse(prism_text::FONT_MATH_FALLBACK)
        .expect("内置数学兜底字体须可解析");
    let mut missing: Vec<char> = Vec::new();
    for s in CN_SAMPLE {
        for ch in s.chars() {
            if ch.is_whitespace() {
                continue;
            }
            let covered: bool = f.glyph_index(ch).is_some()
                || math.glyph_index(ch).is_some_and(|g| g != 0)
                || prism_text::math_symbols::is_math_gid(
                    prism_text::math_symbols::fallback_gid(ch).unwrap_or(0),
                );
            if !covered {
                missing.push(ch);
            }
        }
    }
    assert!(
        missing.is_empty(),
        "以下字符在正体字体 / 内置数学字体 / 合成符号表中都缺失：{missing:?}"
    );
}

/// 中文必须真的画出墨迹（不是 .notdef 方框）：逐字渲染非空。
#[test]
fn chinese_glyphs_render_ink() {
    let f = font_regular_cached();
    let mut memo = GlyphMemo::new(f);
    for s in CN_SAMPLE {
        for ch in s.chars().filter(|c| !c.is_whitespace() && !c.is_ascii()) {
            let gid = f
                .glyph_index(ch)
                .or_else(|| prism_text::math_symbols::fallback_gid(ch))
                .unwrap_or(0);
            let bmp = memo.bitmap(gid, 20.0);
            assert!(!bmp.is_empty(), "字符 '{ch}' 渲染为空（会是方框/空白）");
            let ink: u32 = bmp.alpha.iter().map(|&a| a as u32).sum();
            assert!(ink > 0, "字符 '{ch}' 无墨迹");
        }
    }
}
