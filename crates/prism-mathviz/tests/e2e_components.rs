//! V3.2 · T04 四类数学组件端到端断言（P0-c / P0-e）。
//!
//! 每项三件套：① 正向（改输入→像素变）② 反向（错参数不画/退化）③ 确定性。
//! 另含 Surface3D 深度排序全序（并列深度两次逐字节一致）与 2.5D 降级不降联动。

use prism_io::Fbuf16F;
use prism_mathviz::components::{
    axes::{Axes, AxisScale},
    complex_plane::ComplexPlane,
    surface3d::{self, GridSpec, MicroElement, RenderDim, Surface3D, SurfaceFn},
    table::{NumAlign, Table, TableCell},
    Viewport, COLOR_FILL, COLOR_GOLD,
};
use prism_mathviz::eval::{eval_all, EvalContext, ParamValue};
use prism_mathviz::param::PARAM_S;
use prism_mathviz::render3d::ZBuffer;

fn ctx(s: f64) -> EvalContext {
    eval_all(&[(PARAM_S, ParamValue::Scalar(s))], &[], 0.0, 0)
}

fn diff(a: &Fbuf16F, b: &Fbuf16F) -> usize {
    a.pixels.iter().zip(b.pixels.iter()).filter(|(x, y)| x != y).count()
}

// ---------------- Axes 线性↔对数 ----------------

#[test]
fn axes_input_changes_pixels() {
    let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, 1.0, 1000.0, 1.0, 100.0);
    let lin = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
    let log = Axes::new(vp, AxisScale::Log(10.0), AxisScale::Log(10.0));
    let mut a = Fbuf16F::new(240, 180);
    let mut b = Fbuf16F::new(240, 180);
    lin.render_axes(&mut a);
    log.render_axes(&mut b);
    assert!(diff(&a, &b) > 10, "线性↔对数切换须改像素");
}

#[test]
fn axes_rule_off_and_determinism() {
    let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, 0.0, 10.0, 0.0, 10.0);
    let grid = Axes::new(vp, AxisScale::Linear, AxisScale::Linear);
    let mut nogrid = grid.clone();
    nogrid.grid_alpha = 0.0;
    let mut a = Fbuf16F::new(240, 180);
    let mut b = Fbuf16F::new(240, 180);
    grid.render_axes(&mut a);
    nogrid.render_axes(&mut b);
    assert!(diff(&a, &b) > 0, "关网格须改像素（反向自证）");
    let mut c = Fbuf16F::new(240, 180);
    grid.render_axes(&mut c);
    assert_eq!(a.pixels, c.pixels, "同输入两次渲染逐字节一致");
}

// ---------------- Table 高亮切换 ----------------

fn sample_table() -> Table {
    let rows = vec![
        vec![TableCell::Text("ζ(2)".into()), TableCell::Number { value: 1.644934, decimals: 4, align: NumAlign { decimal_point_x: 150.0 } }],
        vec![TableCell::Text("ζ(3)".into()), TableCell::Number { value: 1.202057, decimals: 4, align: NumAlign { decimal_point_x: 150.0 } }],
    ];
    Table::new((20.0, 20.0), vec![120.0, 160.0], 40.0, rows)
}

#[test]
fn table_highlight_changes_pixels() {
    let plain = sample_table();
    let highlighted = sample_table().with_highlight(0, 1);
    let mut a = Fbuf16F::new(320, 160);
    let mut b = Fbuf16F::new(320, 160);
    plain.render_table(&mut a);
    highlighted.render_table(&mut b);
    assert!(diff(&a, &b) > 100, "高亮单元格切换须改像素");
    assert!(highlighted.is_highlight(0, 1) && !highlighted.is_highlight(1, 1));
}

#[test]
fn table_rule_off_and_determinism() {
    let mut t = sample_table();
    t.booktabs_rule = [0.0, 0.0, 0.0];
    let normal = sample_table();
    let mut a = Fbuf16F::new(320, 160);
    let mut b = Fbuf16F::new(320, 160);
    normal.render_table(&mut a);
    t.render_table(&mut b);
    assert!(diff(&a, &b) > 0, "关 booktabs 线须改像素（反向）");
    let mut c = Fbuf16F::new(320, 160);
    normal.render_table(&mut c);
    assert_eq!(a.pixels, c.pixels);
}

// ---------------- ComplexPlane 动点位移 ----------------

fn sample_plane() -> ComplexPlane {
    let vp = Viewport::new(0.0, 0.0, 200.0, 200.0, -2.0, 2.0, -2.0, 2.0);
    ComplexPlane::new(vp)
}

#[test]
fn complex_plane_dot_moves_pixels() {
    let a_plane = sample_plane().with_dot((0.3, 0.4));
    let b_plane = sample_plane().with_dot((1.4, -0.8));
    let mut a = Fbuf16F::new(200, 200);
    let mut b = Fbuf16F::new(200, 200);
    a_plane.render_plane(&mut a);
    b_plane.render_plane(&mut b);
    assert!(diff(&a, &b) > 0, "动点位移须改像素");
}

#[test]
fn complex_plane_context_injection_and_determinism() {
    // P0-d 联动：从 &EvalContext 注入 dot（同源）。
    let plane = sample_plane();
    let mut a = Fbuf16F::new(200, 200);
    let mut b = Fbuf16F::new(200, 200);
    let c1 = eval_all(
        &[(PARAM_S, ParamValue::Scalar(1.0)),
          (10, ParamValue::Complex(prism_mathviz::Complex64::new(0.5, 0.5)))],
        &[], 0.0, 0,
    );
    plane.render_with_context(&mut a, &c1, 10);
    plane.render_with_context(&mut b, &c1, 10);
    assert_eq!(a.pixels, b.pixels, "同 context 两次渲染逐字节一致");
    // 无该参数 id 时退化为静态（不 panic）。
    let mut empty = Fbuf16F::new(200, 200);
    plane.render_with_context(&mut empty, &ctx(1.0), 999);
}

// ---------------- Surface3D 参数变形 + 深度排序 ----------------

fn sample_surface() -> Surface3D {
    let vp = Viewport::new(0.0, 0.0, 240.0, 180.0, -1.0, 1.0, -1.0, 1.0);
    let view = surface3d::default_view(vp);
    Surface3D::new(
        view,
        GridSpec { nu: 10, nv: 8, color: COLOR_GOLD },
        SurfaceFn { samples_u: 10, samples_v: 8, f: surface3d::demo_surface },
    )
    .with_micro(MicroElement { u: 0.2, v: 0.5, color: COLOR_FILL, width: 0.1 })
}

#[test]
fn surface3d_parameter_deform_changes_pixels() {
    let s = sample_surface();
    let mut a = Fbuf16F::new(240, 180);
    let mut b = Fbuf16F::new(240, 180);
    let mut z = ZBuffer::new();
    s.render_surface(&mut a, &ctx(1.0), &mut z);
    s.render_surface(&mut b, &ctx(8.0), &mut z);
    assert!(diff(&a, &b) > 0, "改参数 s 曲面变形须改像素");
}

#[test]
fn surface3d_depth_order_is_total_and_deterministic() {
    let s = sample_surface();
    let c = ctx(2.0);
    let mut a = Fbuf16F::new(240, 180);
    let mut b = Fbuf16F::new(240, 180);
    let mut za = ZBuffer::new();
    let mut zb = ZBuffer::new();
    s.render_surface(&mut a, &c, &mut za);
    s.render_surface(&mut b, &c, &mut zb);
    assert_eq!(za.order(), zb.order(), "全序整数键两次排序一致");
    // 并列深度 tie-break：构造同 depth 不同 face_id。
    assert!(ZBuffer::sort_key(100, 1, 0) < ZBuffer::sort_key(100, 2, 0));
    assert!(ZBuffer::sort_key(100, 1, 0) < ZBuffer::sort_key(100, 1, 1));
    assert_eq!(a.pixels, b.pixels, "同输入两次渲染逐字节一致");
}

#[test]
fn surface3d_downgrade_keeps_coupling() {
    let s = sample_surface().with_mode(RenderDim::Orthographic25D);
    let mut a = Fbuf16F::new(240, 180);
    let mut b = Fbuf16F::new(240, 180);
    let mut z = ZBuffer::new();
    s.render_surface(&mut a, &ctx(1.0), &mut z);
    s.render_surface(&mut b, &ctx(9.0), &mut z);
    assert!(diff(&a, &b) > 0, "2.5D 降级后联动语义不降（微元随 s 动）");
}
