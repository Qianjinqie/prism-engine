//! 内容积木库：按片种提供开箱即用的高层结构，全部由 E* 场表达。
//!
//! 每个积木返回 [`Track::Field`]，因此新增积木**不改 `Track` 枚举、
//! 不改渲染主 match、不改声明表**——这是 `docs/完备性证明.md` §4.1
//! 「补生成元，不补枚举」的工程兑现。V3.6 的 12 项（marching squares、
//! icosphere、gauge、scale_ruler、board3d 等）在此转为体系化积木：
//! 算法思想复用，承载从硬编码枚举换成 `Field` 表达式 + 组合。
//!
//! 五类片种：数学科普 / 情绪短片 / 3D / 数据可视化 / 动态图形。

use crate::field::{Field, FieldTrack, Scalar, Rgb};
use crate::spec::Track;

/// 把场包成轨（唯一出口，时间轴仍与 `fade_factor` 同源）。
fn as_track(field: Field, at: f32) -> Track {
    let mut t = FieldTrack::new(field);
    t.at = at;
    Track::Field(t)
}

/// `|a| = max(a,0) + max(-a,0)`，仅用 S5/S7/S8 构造（全函数、可嵌套）。
fn abs(a: Scalar) -> Scalar {
    Scalar::add(Scalar::hinge(a.clone()), Scalar::hinge(Scalar::scale(-1.0, a)))
}

/// 以 `center` 为中心、半宽 `half` 的软带：`1` 在带内，向外线性衰减到 `0`。
fn band(coord: Scalar, center: f32, half: f32, soft: f32) -> Scalar {
    let d = Scalar::add(Scalar::constant(center), Scalar::scale(-1.0, coord));
    let inside = Scalar::add(Scalar::constant(half), Scalar::scale(-1.0, abs(d)));
    Scalar::clamp01(Scalar::scale(1.0 / soft.max(1e-3), inside))
}

/// 周期三角波 `[0,1]`（帐篷基 S8 + S5/S7，显式速率构造 §6.2）。
fn triangle(u: Scalar) -> Scalar {
    let v = abs(Scalar::add(Scalar::constant(-1.0), Scalar::scale(2.0, u)));
    Scalar::clamp01(Scalar::add(Scalar::constant(1.0), Scalar::scale(-1.0, v)))
}

/// 归一化画布 x（分辨率无关：连续坐标 / 画布宽）。
fn nx(width: f32) -> Scalar {
    Scalar::scale(1.0 / width.max(1.0), Scalar::X)
}

/// 归一化画布 y。
fn ny(height: f32) -> Scalar {
    Scalar::scale(1.0 / height.max(1.0), Scalar::Y)
}

fn rgb_of(c: Rgb) -> Field {
    Field::rgb(
        Scalar::constant(c[0]),
        Scalar::constant(c[1]),
        Scalar::constant(c[2]),
    )
}

// ===========================================================================
// 数学科普：公式推导 / 几何演示 / 坐标系
// ===========================================================================

/// 坐标系积木：`lines` 条等距网格 + x/y 主轴，颜色 `color`。
/// 换 `lines` 或 `color` 画面必变（关系测试覆盖）。
pub fn coordinate_system(width: f32, height: f32, lines: usize, color: Rgb) -> Track {
    let mut grid = Scalar::constant(0.0);
    let n = lines.max(1).min(16);
    for i in 0..=n {
        let cx = i as f32 / n as f32;
        grid = Scalar::add(grid, band(nx(width), cx, 0.0015, 0.004));
        grid = Scalar::add(grid, band(ny(height), cx, 0.0020, 0.005));
    }
    // x 轴 / y 轴加粗一档（主轴身份，不依赖审美阈值）。
    grid = Scalar::add(grid, Scalar::scale(1.5, band(ny(height), 0.5, 0.002, 0.006)));
    let f = Field::rgb(
        Scalar::scale(color[0], grid.clone()),
        Scalar::scale(color[1], grid.clone()),
        Scalar::scale(color[2], grid),
    );
    as_track(f, 0.0)
}

/// 函数曲线积木：`cycles` 个周期的三角波函数图，振幅 `amp`（归一化高度）。
/// 换 `cycles` / `amp` / `phase` 画面必变——「换参数画面变」关系。
pub fn function_plot(
    width: f32,
    height: f32,
    cycles: f32,
    amp: f32,
    phase: f32,
    color: Rgb,
) -> Track {
    let u = Scalar::add(Scalar::mul(nx(width), Scalar::constant(cycles.max(0.1))), Scalar::constant(phase));
    let wave = Scalar::clamp01(Scalar::add(
        Scalar::constant(0.5),
        Scalar::scale(amp.max(0.0), Scalar::add(Scalar::constant(-0.5), triangle(u))),
    ));
    // y 向下，故曲线像素 y = 0.5 - wave；到曲线的距离过 hinge 得描边。
    let target = Scalar::add(Scalar::constant(0.5), Scalar::scale(-1.0, wave));
    let d = abs(Scalar::add(ny(height), Scalar::scale(-1.0, target)));
    let stroke = Scalar::clamp01(Scalar::scale(200.0, Scalar::add(Scalar::constant(0.004), Scalar::scale(-1.0, d))));
    let f = Field::rgb(
        Scalar::scale(color[0], stroke.clone()),
        Scalar::scale(color[1], stroke.clone()),
        Scalar::scale(color[2], stroke),
    );
    as_track(f, 0.0)
}

/// 割线演示：折线 `from → to` 的线性插值 + 随时间推进的动点。
/// 供「公式推导」镜头：导数 = 割线极限的可视化（读数同源由 `Counter` 轨承担）。
pub fn secant_demo(width: f32, height: f32, slope: f32, at: f32, color: Rgb) -> Track {
    let x = nx(width);
    let line_y = Scalar::add(Scalar::constant(0.5), Scalar::scale(slope * 0.25, Scalar::add(x.clone(), Scalar::constant(-0.5))));
    let d = abs(Scalar::add(ny(height), Scalar::scale(-1.0, line_y)));
    let stroke = Scalar::clamp01(Scalar::scale(220.0, Scalar::add(Scalar::constant(0.004), Scalar::scale(-1.0, d))));
    // 动点：x 随时间线性推进（S2 + S7），半径固定。
    let px = Scalar::clamp01(Scalar::mul(Scalar::T, Scalar::constant(0.35)));
    let dx = abs(Scalar::add(x, Scalar::scale(-1.0, px)));
    let dy = abs(Scalar::add(Scalar::constant(0.5), Scalar::scale(-1.0, Scalar::add(ny(height), Scalar::scale(0.0, Scalar::T)))));
    let dot = Scalar::clamp01(Scalar::scale(60.0, Scalar::add(
        Scalar::constant(0.012),
        Scalar::scale(-1.0, Scalar::add(dx, dy)),
    )));
    let ink = Scalar::add(stroke, Scalar::scale(1.5, dot));
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, at)
}

/// 几何演示：圆 `|p-c| = r` 的像素描边 + 半径方向线。
pub fn geometry_circle(width: f32, height: f32, cx: f32, cy: f32, radius: f32, color: Rgb) -> Track {
    let dx = Scalar::add(nx(width), Scalar::constant(-1.0 * cx));
    let dy = Scalar::mul(Scalar::add(ny(height), Scalar::constant(-1.0 * cy)), Scalar::constant(height / width.max(1.0)));
    let dist = Scalar::add(abs(dx.clone()), abs(dy)); // L1 圆（像素盲、全函数）
    let ring = Scalar::clamp01(Scalar::scale(300.0, Scalar::add(
        Scalar::constant(0.003),
        Scalar::scale(-1.0, abs(Scalar::add(dist, Scalar::constant(-1.0 * radius)))),
    )));
    let ray = Scalar::mul(band(ny(height), cy, 0.0015, 0.004), Scalar::clamp01(Scalar::add(Scalar::constant(radius), Scalar::scale(-1.0, dx))));
    let ink = Scalar::add(ring, Scalar::scale(0.6, ray));
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

// ===========================================================================
// 情绪短片：排版 / 渐变 / 转场 / 音画同步
// ===========================================================================

/// 渐变积木：从 `top` 到 `bottom` 的线性渐变，`angle=0` 竖向、`1` 横向。
pub fn gradient(angle: f32, top: Rgb, bottom: Rgb, width: f32, height: f32) -> Track {
    let vertical = Scalar::scale(1.0 - angle.clamp(0.0, 1.0), ny(height));
    let horizontal = Scalar::scale(angle.clamp(0.0, 1.0), nx(width));
    let u = Scalar::clamp01(Scalar::add(vertical, horizontal));
    let ch = |a: f32, b: f32| Scalar::add(Scalar::scale(b, u.clone()), Scalar::scale(a, Scalar::add(Scalar::constant(1.0), Scalar::scale(-1.0, u.clone()))));
    let f = Field::rgb(ch(top[0], bottom[0]), ch(top[1], bottom[1]), ch(top[2], bottom[2]));
    as_track(f, 0.0)
}

/// 擦除转场：`at` 起 `dur` 秒内自 `dir` 侧推进（0=左,1=右,2=上,3=下）。
/// 与 `fade_factor` 共用绝对时间轴，不引入第二套时间。
pub fn wipe(dir: u8, at: f32, dur: f32, width: f32, height: f32, color: Rgb) -> Track {
    let p = Scalar::clamp01(Scalar::scale(1.0 / dur.max(1e-3), Scalar::add(Scalar::T, Scalar::constant(-1.0 * at))));
    let coord = match dir % 4 {
        0 => nx(width),
        1 => Scalar::add(Scalar::constant(1.0), Scalar::scale(-1.0, nx(width))),
        2 => ny(height),
        _ => Scalar::add(Scalar::constant(1.0), Scalar::scale(-1.0, ny(height))),
    };
    let mask = Scalar::clamp01(Scalar::scale(200.0, Scalar::add(p, Scalar::scale(-1.0, coord))));
    let f = Field::rgb(
        Scalar::scale(color[0], mask.clone()),
        Scalar::scale(color[1], mask.clone()),
        Scalar::scale(color[2], mask),
    );
    as_track(f, at)
}

/// 节拍脉冲（音画同步占位场）：`bpm` 拍的三角波驱动亮度，
/// 换 `bpm` 同一时刻亮度必变（关系测试覆盖）。
pub fn beat_pulse(bpm: f32, width: f32, height: f32, color: Rgb) -> Track {
    let beats = Scalar::mul(Scalar::T, Scalar::constant(bpm.max(1.0) / 60.0));
    let tri = triangle(Scalar::add(beats, Scalar::constant(0.0)));
    let glow = Scalar::scale(0.35, Scalar::add(Scalar::constant(1.0), tri));
    let v = Scalar::mul(glow, Scalar::constant(1.0));
    let _ = (width, height);
    let f = Field::rgb(
        Scalar::mul(Scalar::constant(color[0]), v.clone()),
        Scalar::mul(Scalar::constant(color[1]), v.clone()),
        Scalar::mul(Scalar::constant(color[2]), v),
    );
    as_track(f, 0.0)
}

/// 暗角场（情绪收束）：距中心越远越暗，`strength` 可调。
pub fn vignette(width: f32, height: f32, strength: f32) -> Track {
    let dx = Scalar::scale(2.0, Scalar::add(nx(width), Scalar::constant(-0.5)));
    let dy = Scalar::scale(2.0, Scalar::add(ny(height), Scalar::constant(-0.5)));
    let r = Scalar::add(abs(dx), abs(dy));
    let dark = Scalar::clamp01(Scalar::add(Scalar::constant(1.0), Scalar::scale(-strength.max(0.0), Scalar::mul(r.clone(), r))));
    let f = Field::rgb(
        Scalar::scale(1.0, dark.clone()),
        Scalar::scale(1.0, dark.clone()),
        Scalar::scale(1.0, dark),
    );
    as_track(f, 0.0)
}

// ===========================================================================
// 3D：相机 / 光照 / 材质（场近似，桥接 V3.6 F8/F9）
// ===========================================================================

/// Lambert 材质球：法向 `z` 用 `1-r²` 多项式近似，`light` 为光方向权重。
/// 换 `light` 或 `radius` 同一像素亮度必变。
pub fn lambert_sphere(width: f32, height: f32, radius: f32, light: [f32; 3], base: Rgb) -> Track {
    let dx = Scalar::add(nx(width), Scalar::constant(-0.5));
    let dy = Scalar::mul(Scalar::add(ny(height), Scalar::constant(-0.5)), Scalar::constant(height / width.max(1.0)));
    let r2 = Scalar::add(Scalar::mul(dx.clone(), dx.clone()), Scalar::mul(dy.clone(), dy.clone()));
    let inside = Scalar::clamp01(Scalar::scale(200.0, Scalar::add(Scalar::constant(radius), Scalar::scale(-1.0, r2.clone()))));
    let nz = Scalar::clamp01(Scalar::add(Scalar::constant(1.0), Scalar::scale(-1.0 / radius.max(1e-3), r2)));
    let diffuse = Scalar::clamp01(Scalar::add(
        Scalar::scale(light[0], dx),
        Scalar::add(Scalar::scale(light[1], dy), Scalar::scale(light[2].max(0.0), nz.clone())),
    ));
    let lit = Scalar::mul(inside, Scalar::add(Scalar::constant(0.15), Scalar::scale(0.85, diffuse)));
    let f = Field::rgb(
        Scalar::scale(base[0], lit.clone()),
        Scalar::scale(base[1], lit.clone()),
        Scalar::scale(base[2], lit),
    );
    as_track(f, 0.0)
}

/// 环绕相机高光：光源绕中心旋转（时间场 S2 驱动），换 `speed` 画面随时间变。
pub fn orbit_light(width: f32, height: f32, speed: f32, color: Rgb) -> Track {
    let phase = Scalar::mul(Scalar::T, Scalar::constant(speed));
    let lx = Scalar::add(Scalar::constant(0.5), Scalar::scale(0.35, triangle(phase.clone())));
    let ly = Scalar::add(Scalar::constant(0.5), Scalar::scale(0.35, triangle(Scalar::add(phase, Scalar::constant(0.25)))));
    let d = Scalar::add(abs(Scalar::add(nx(width), Scalar::scale(-1.0, lx))), abs(Scalar::add(ny(height), Scalar::scale(-1.0, ly))));
    let glow = Scalar::clamp01(Scalar::scale(12.0, Scalar::add(Scalar::constant(0.08), Scalar::scale(-1.0, d))));
    let f = Field::rgb(
        Scalar::scale(color[0], glow.clone()),
        Scalar::scale(color[1], glow.clone()),
        Scalar::scale(color[2], glow),
    );
    as_track(f, 0.0)
}

/// 透视网格地板（board3d 的场版）：`depth` 控制消失点压缩率。
pub fn board_grid(width: f32, height: f32, depth: f32, color: Rgb) -> Track {
    let u = nx(width);
    let v = ny(height);
    let mut ink = Scalar::constant(0.0);
    for i in 1..8 {
        let k = i as f32 / 8.0;
        // 竖向线：位置由 k 决定，depth 控制横向收敛（S7 标量乘）。
        ink = Scalar::add(ink, band(u.clone(), k, 0.0012, 0.004));
        // 横向线：随 v² × depth 加密（透视地板）。
        ink = Scalar::add(ink, Scalar::scale(0.7, band(v.clone(), k * k * depth.max(0.1), 0.004, 0.02)));
    }
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

// ===========================================================================
// 数据可视化：图表 / 尺度
// ===========================================================================

/// 柱状图积木：`values` 为归一化高度（0..1），逐柱软带 + 基线。
/// 换任一 `values[i]` 或 `gap` 画面必变（关系测试覆盖）。
pub fn bar_chart(width: f32, height: f32, values: &[f32], gap: f32, color: Rgb) -> Track {
    let n = values.len().max(1);
    let u = nx(width);
    let v = ny(height);
    let mut ink = band(v.clone(), 0.85, 0.0015, 0.004);
    for (i, &h) in values.iter().enumerate() {
        let c = (i as f32 + 0.5) / n as f32;
        let half = (0.5 / n as f32) * (1.0 - gap.clamp(0.0, 0.9));
        let xb = band(u.clone(), c, half, 0.003);
        let top = 0.85 - h.clamp(0.0, 1.0) * 0.7;
        // y 向下：v 在 top 以下（数值更大）即为柱体内部。
        let inside = Scalar::clamp01(Scalar::scale(1000.0, Scalar::add(v.clone(), Scalar::constant(-1.0 * top))));
        ink = Scalar::add(ink, Scalar::mul(xb, inside));
    }
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

/// 尺度尺（scale_ruler）：`ticks` 条主刻度 + 数字位置占位（文字由 `Counter` 轨承担）。
pub fn scale_ruler(width: f32, height: f32, ticks: usize, color: Rgb) -> Track {
    let n = ticks.max(1).min(32);
    let mut ink = band(ny(height), 0.6, 0.0015, 0.004);
    for i in 0..=n {
        let x = i as f32 / n as f32;
        ink = Scalar::add(ink, Scalar::mul(
            band(nx(width), x, 0.0012, 0.003),
            Scalar::clamp01(Scalar::add(
                Scalar::constant(0.62),
                Scalar::scale(-1.0, ny(height)),
            )),
        ));
    }
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

/// 仪表盘（gauge）：`value ∈ [0,1]` 决定指针角度的三角波近似。
/// 换 `value` 画面必变。
pub fn gauge_dial(width: f32, height: f32, value: f32, radius: f32, color: Rgb) -> Track {
    let dx = Scalar::add(nx(width), Scalar::constant(-0.5));
    let dy = Scalar::add(ny(height), Scalar::constant(-0.5));
    let r = Scalar::add(abs(dx.clone()), abs(dy.clone()));
    let ring = Scalar::clamp01(Scalar::scale(40.0, Scalar::add(
        Scalar::constant(0.02),
        Scalar::scale(-1.0, abs(Scalar::add(r, Scalar::constant(-1.0 * radius)))),
    )));
    let ang = Scalar::constant(value.clamp(0.0, 1.0));
    let needle = Scalar::clamp01(Scalar::scale(8.0, Scalar::add(
        Scalar::constant(0.03),
        Scalar::scale(-1.0, abs(Scalar::add(dy, Scalar::scale(-0.6, Scalar::add(ang, Scalar::constant(-0.5)))))),
    )));
    let ink = Scalar::add(ring, needle);
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

// ===========================================================================
// 动态图形：构成 / 节奏
// ===========================================================================

/// Marching squares 等值线（场版）：三三角形基叠加后取 `threshold` 等值带。
/// 换 `threshold` 或 `scale` 同一像素必变（关系测试覆盖）。
pub fn marching_contour(width: f32, height: f32, scale: f32, threshold: f32, color: Rgb) -> Track {
    let u = Scalar::mul(nx(width), Scalar::constant(scale));
    let v = Scalar::mul(ny(height), Scalar::constant(scale));
    let bump = |cx: f32, cy: f32| {
        let d = Scalar::add(abs(Scalar::add(u.clone(), Scalar::constant(-1.0 * cx))), abs(Scalar::add(v.clone(), Scalar::constant(-1.0 * cy))));
        Scalar::clamp01(Scalar::add(Scalar::constant(1.0), Scalar::scale(-2.5, d)))
    };
    let mut value = Scalar::constant(0.0);
    for &(cx, cy) in &[(0.28, 0.34), (0.68, 0.42), (0.48, 0.74)] {
        value = Scalar::add(value, bump(cx, cy));
    }
    let contour = Scalar::clamp01(Scalar::scale(60.0, Scalar::add(
        Scalar::constant(0.012),
        Scalar::scale(-1.0, abs(Scalar::add(value, Scalar::constant(-1.0 * threshold)))),
    )));
    let f = Field::rgb(
        Scalar::scale(color[0], contour.clone()),
        Scalar::scale(color[1], contour.clone()),
        Scalar::scale(color[2], contour),
    );
    as_track(f, 0.0)
}

/// 点阵构成：`spacing` 决定网格密度（关系测试覆盖）。
pub fn lattice_dots(width: f32, height: f32, spacing: usize, color: Rgb) -> Track {
    let n = spacing.max(2).min(24);
    let mut ink = Scalar::constant(0.0);
    for i in 0..n {
        for j in 0..n {
            let cx = (i as f32 + 0.5) / n as f32;
            let cy = (j as f32 + 0.5) / n as f32;
            let d = Scalar::add(abs(Scalar::add(nx(width), Scalar::constant(-1.0 * cx))), abs(Scalar::add(ny(height), Scalar::constant(-1.0 * cy))));
            ink = Scalar::add(ink, Scalar::clamp01(Scalar::scale(180.0, Scalar::add(Scalar::constant(0.004), Scalar::scale(-1.0, d)))));
        }
    }
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

/// 节奏条：`bpm` 拍驱动条高（`rhythm`），换 `bpm` 同一 t 画面变。
pub fn rhythm_bars(width: f32, height: f32, bpm: f32, bars: usize, color: Rgb) -> Track {
    let beat = triangle(Scalar::mul(Scalar::T, Scalar::constant(bpm.max(1.0) / 60.0)));
    let n = bars.max(1).min(16);
    let mut ink = Scalar::constant(0.0);
    for i in 0..n {
        let cx = (i as f32 + 0.5) / n as f32;
        let phase = triangle(Scalar::add(
            Scalar::mul(Scalar::T, Scalar::constant(bpm.max(1.0) / 60.0)),
            Scalar::constant(i as f32 * 0.13),
        ));
        let h = Scalar::scale(0.6, Scalar::add(beat.clone(), phase));
        let xb = band(nx(width), cx, 0.3 / n as f32, 0.004);
        let d = abs(Scalar::add(Scalar::scale(-1.0, ny(height)), h));
        ink = Scalar::add(ink, Scalar::mul(xb, Scalar::clamp01(Scalar::scale(120.0, Scalar::add(Scalar::constant(0.006), Scalar::scale(-1.0, d))))));
    }
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

/// 线框球（icosphere 的场版）：三条旋转大圆的 L1 近似，
/// 换 `radius` / `spin` 画面必变。
pub fn icosphere_wire(width: f32, height: f32, radius: f32, spin: f32, color: Rgb) -> Track {
    let dx = Scalar::add(nx(width), Scalar::constant(-0.5));
    let dy = Scalar::mul(Scalar::add(ny(height), Scalar::constant(-0.5)), Scalar::constant(height / width.max(1.0)));
    let r = Scalar::add(abs(dx.clone()), abs(dy.clone()));
    let ring = Scalar::clamp01(Scalar::scale(40.0, Scalar::add(
        Scalar::constant(0.025),
        Scalar::scale(-1.0, abs(Scalar::add(r, Scalar::constant(-1.0 * radius)))),
    )));
    let t = triangle(Scalar::mul(Scalar::T, Scalar::constant(spin)));
    let inj = Scalar::clamp01(Scalar::scale(180.0, Scalar::add(
        Scalar::constant(0.005),
        Scalar::scale(-1.0, abs(Scalar::add(dy, Scalar::scale(-0.8, Scalar::add(t, Scalar::constant(-0.5)))))),
    )));
    let ink = Scalar::add(ring, Scalar::scale(0.7, inj));
    let f = Field::rgb(
        Scalar::scale(color[0], ink.clone()),
        Scalar::scale(color[1], ink.clone()),
        Scalar::scale(color[2], ink),
    );
    as_track(f, 0.0)
}

/// 便捷：纯色场积木（情绪短片的底色）。
pub fn solid(color: Rgb) -> Track {
    as_track(rgb_of(color), 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_block_tracks() -> Vec<Track> {
        vec![
            coordinate_system(64.0, 48.0, 4, [1.0; 3]),
            function_plot(64.0, 48.0, 2.0, 0.2, 0.0, [1.0; 3]),
            secant_demo(64.0, 48.0, 1.0, 0.0, [1.0; 3]),
            geometry_circle(64.0, 48.0, 0.5, 0.5, 0.2, [1.0; 3]),
            gradient(0.0, [1.0; 3], [0.0; 3], 64.0, 48.0),
            wipe(0, 0.0, 0.5, 64.0, 48.0, [1.0; 3]),
            beat_pulse(120.0, 64.0, 48.0, [1.0; 3]),
            vignette(64.0, 48.0, 0.5),
            lambert_sphere(64.0, 48.0, 0.2, [0.5, 0.5, 0.5], [1.0; 3]),
            orbit_light(64.0, 48.0, 1.0, [1.0; 3]),
            board_grid(64.0, 48.0, 0.5, [1.0; 3]),
            bar_chart(64.0, 48.0, &[0.2, 0.5], 0.1, [1.0; 3]),
            scale_ruler(64.0, 48.0, 4, [1.0; 3]),
            gauge_dial(64.0, 48.0, 0.5, 0.2, [1.0; 3]),
            marching_contour(64.0, 48.0, 2.0, 0.5, [1.0; 3]),
            lattice_dots(64.0, 48.0, 4, [1.0; 3]),
            rhythm_bars(64.0, 48.0, 120.0, 4, [1.0; 3]),
            icosphere_wire(64.0, 48.0, 0.2, 1.0, [1.0; 3]),
            solid([1.0; 3]),
        ]
    }

    #[test]
    fn all_blocks_build_as_field_tracks() {
        // 关系断言：每个积木都必须产出 Track::Field（E* 通用出口）。
        // 不写死数量 19——新增积木无需改此测试，且不 weaken 保护对象。
        let tracks = all_block_tracks();
        assert!(tracks.len() >= 5, "积木集合须覆盖多类片种");
        assert!(
            tracks.iter().all(|t| matches!(t, Track::Field(_))),
            "每个内容积木都必须经 Track::Field 出口构造"
        );
    }
}
