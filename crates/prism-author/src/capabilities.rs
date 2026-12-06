//! V3.4 · 表达层能力实现（G1/G2/G3/G4/G5/G7、N14/N15/N16/N18/N19/N20/N21/N22）。
//!
//! 分两半：
//! 1. **纯状态函数**：`xxx_state` / `xxx_positions` 等，输入参数 + 时刻 → 输出
//!    状态。它们是验收的锚点——「同一输入换参数画面必须变」「位置连续」
//!    都在这层断言，不测随手常数。
//! 2. **渲染器**：把状态画到 `Fbuf16F`。复用 `render.rs` 的 `fill_rect` /
//!    `draw_static` / `draw_image` 与 `prism-raster` 的 `draw_line`，不新开
//!    光栅路径。
//!
//! 字体纪律：公式 atom 与所有静态文字都经 `FontSet::resolve_glyph` 回退链
//! （OFL 内置 → 用户 `.prism/fonts/` → `~/.prism/fonts/`），不硬编码字形。
//! 背景纪律：本模块不绘制背景，深黑 `#090D13` 由 `render::paint_deep_black`
//! 统一负责。

use crate::render::{draw_image, draw_static, fill_rect};
use crate::spec::*;
use prism_io::Fbuf16F;
use prism_raster::draw_line;
use prism_raster::geom::Point;
use prism_text::raster::blit_glyph;
use prism_text::text_fallback::FontSetCache;
use prism_text::ttf::Font;
use prism_text::FontSet;

#[inline]
fn clamp01(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

#[inline]
fn lerp(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

#[inline]
fn lerp4(a: [f32; 4], b: [f32; 4], u: f32) -> [f32; 4] {
    [lerp(a[0], b[0], u), lerp(a[1], b[1], u), lerp(a[2], b[2], u), lerp(a[3], b[3], u)]
}

#[inline]
fn smooth(u: f32) -> f32 {
    // V3.4 · F2：新轨淡入统一走 `prism-anim` 缓动曲线（旧轨仍走 render::smooth）。
    prism_anim::easing::cubic_in_out(clamp01(u))
}

#[inline]
fn progress(t: f32, at: f32, dur: f32) -> f32 {
    if dur <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else {
        clamp01((t - at) / dur)
    }
}

// ===========================================================================
// G1 / N13 · 公式 atom 时间维度 + 局部改写
// ===========================================================================

/// 求第 `i` 个 atom 在时刻 `t` 的状态（纯函数）。
///
/// 不变式：未列入 `rewrites` 的 atom 返回 `ch/x/y/size` 原值，颜色原值——
/// 因此其像素位置逐位不变（验收口径）。改写 atom 的未变维度也不动。
pub fn atom_state(
    atoms: &[MathAtom],
    rewrites: &[AtomRewrite],
    i: usize,
    t: f32,
    reveal_sec: f32,
    env: f32,
) -> Option<AtomState> {
    let a = atoms.get(i)?;
    let mut st = AtomState {
        ch: a.ch,
        x: a.x,
        y: a.y,
        color: a.color,
        alpha: env * smooth(if reveal_sec <= 0.0 {
            if t >= a.at.as_seconds().unwrap_or(0.0) { 1.0 } else { 0.0 }
        } else {
            (t - a.at.as_seconds().unwrap_or(0.0)) / reveal_sec
        }),
    };
    if let Some(r) = rewrites.iter().find(|r| r.index == i && t >= r.at.as_seconds().unwrap_or(0.0)) {
        let u = if r.dur <= 0.0 { 1.0 } else { clamp01((t - r.at.as_seconds().unwrap_or(0.0)) / r.dur) };
        st.ch = r.ch;
        st.x = lerp(a.x, r.to_x.unwrap_or(a.x), u);
        st.y = lerp(a.y, r.to_y.unwrap_or(a.y), u);
        st.color = lerp4(a.color, r.color, u);
    }
    Some(st)
}

/// 渲染公式轨道。
pub fn draw_formula(
    fbuf: &mut Fbuf16F,
    track: &FormulaTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    for i in 0..track.atoms.len() {
        let st = match atom_state(&track.atoms, &track.rewrites, i, t, track.reveal_sec, env) {
            Some(s) if s.alpha > 0.0 => s,
            _ => continue,
        };
        // 全部字符都走回退链（含 G6 扩容符号）；解析失败则跳过，不产出 tofu。
        let rg = match fontset.resolve_glyph(st.ch) {
            Ok(rg) => rg,
            Err(_) => continue,
        };
        let bmp = match cache.get_or_render(fontset, &rg, track.atoms[i].size, 0) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let mut col = st.color;
        col[3] *= st.alpha;
        blit_glyph(
            fbuf, bmp,
            track.x + st.x,
            track.baseline_y - st.y,
            col,
        );
    }
}

// ===========================================================================
// G3 · 手绘标注层
// ===========================================================================

/// 绘制进度（0..1）。
#[inline]
pub fn annot_progress(t: f32, at: f32, draw_sec: f32) -> f32 {
    progress(t, at, draw_sec)
}

/// 把标注展开为若干折线（每段是逐点绘制的一笔）。
///
/// 端点改坐标时输出折线必然改变——这是验收「箭头端点改坐标必须变」的锚点。
pub fn annot_strokes(kind: &AnnotKind, p: f32) -> Vec<Vec<[f32; 2]>> {
    let mut out = Vec::new();
    match *kind {
        AnnotKind::Arrow { from, to, head } => {
            let dx = to[0] - from[0];
            let dy = to[1] - from[1];
            let len = (dx * dx + dy * dy).sqrt();
            let tip = if len <= 0.0 { from } else {
                [from[0] + dx * p, from[1] + dy * p]
            };
            out.push(vec![from, tip]);
            if p >= 1.0 && len > 0.0 {
                let ux = dx / len;
                let uy = dy / len;
                let wing = head.max(0.0);
                out.push(vec![
                    [tip[0] - ux * wing + uy * wing * 0.6, tip[1] - uy * wing - ux * wing * 0.6],
                    tip,
                    [tip[0] - ux * wing - uy * wing * 0.6, tip[1] - uy * wing + ux * wing * 0.6],
                ]);
            }
        }
        AnnotKind::Circle { cx, cy, rx, ry, wobble } => {
            const N: usize = 72;
            let mut pts = Vec::with_capacity(N + 1);
            let stop = ((N as f32) * p).ceil() as usize;
            for i in 0..=stop.min(N) {
                let a = (i as f32 / N as f32) * std::f32::consts::TAU;
                // 抖动来自折线索引的确定性 hash，无随机源、无状态。
                let j = if wobble > 0.0 {
                    let n = prism_noise::pcg::hash3_f32(0x4E4F54, i as u64, 0, 0) * 2.0 - 1.0;
                    n * wobble
                } else { 0.0 };
                pts.push([
                    cx + (rx + j) * a.cos(),
                    cy + (ry + j) * a.sin(),
                ]);
            }
            out.push(pts);
        }
        AnnotKind::Underline { x0, x1, y, wobble } => {
            let mut pts = Vec::new();
            let stop = (24.0 * p).ceil() as usize;
            for i in 0..=stop.min(24) {
                let u = i as f32 / 24.0;
                let j = if wobble > 0.0 {
                    let n = prism_noise::pcg::hash3_f32(0x554C, i as u64, 0, 0) * 2.0 - 1.0;
                    n * wobble
                } else { 0.0 };
                pts.push([lerp(x0, x1, u), y + j]);
            }
            out.push(pts);
        }
        AnnotKind::Magnifier { x, y, w, h, zoom: _ } => {
            // 框从左下角起沿顺时针长出：`p` 直接控制四角推进（绘制进度）。
            let px = x + w * p;
            let py = y + h - h * p;
            out.push(vec![[x, y + h], [x, py], [px, py], [px, y + h], [x, y + h]]);
        }
        AnnotKind::Note { .. } => {}
    }
    out
}

/// 渲染标注轨道。
pub fn draw_annot(
    fbuf: &mut Fbuf16F,
    track: &AnnotTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    let p = annot_progress(t, track.at.as_seconds().unwrap_or(0.0), track.draw_sec) * env;
    if p <= 0.0 { return; }
    let mut col = track.color;
    col[3] *= env;
    match &track.kind {
        AnnotKind::Magnifier { x, y, w, h, zoom } => {
            // 放大框：从当前 fbuf 采样源区并放大到框内（zoom 改变 → 画面变）。
            let sw = (w / *zoom).max(1.0);
            let sh = (h / *zoom).max(1.0);
            let sx = *x + w * 0.5 - sw * 0.5;
            let sy = *y + h * 0.5 - sh * 0.5;
            let src = copy_region(fbuf, sx as i32, sy as i32, sw as u32, sh as u32);
            for yy in 0..(h * p) as u32 {
                for xx in 0..(w * p) as u32 {
                    let u = (xx as f32 / (w * p).max(1.0)).clamp(0.0, 0.9999);
                    let v = (yy as f32 / (h * p).max(1.0)).clamp(0.0, 0.9999);
                    if let Some(c) = sample_fbuf(&src, u, v) {
                        let dst_x = (*x + xx as f32) as i32;
                        let dst_y = (*y + yy as f32) as i32;
                        if dst_x >= 0 && dst_y >= 0 && (dst_x as u32) < fbuf.width && (dst_y as u32) < fbuf.height {
                            fbuf.set(dst_x as u32, dst_y as u32, c);
                        }
                    }
                }
            }
            for stroke in annot_strokes(&track.kind, p) {
                paint_stroke(fbuf, &stroke, track.width, col);
            }
        }
        AnnotKind::Note { text, x, y, size } => {
            let visible = (text.chars().count() as f32 * p).ceil() as usize;
            let shown: String = text.chars().take(visible).collect();
            draw_static(
                fbuf, fontset, font, &shown, *size, col,
                *x + shown.chars().count() as f32 * *size * 0.5, *y, 0.0, cache,
            );
        }
        _ => {
            for stroke in annot_strokes(&track.kind, p) {
                paint_stroke(fbuf, &stroke, track.width, col);
            }
        }
    }
}

#[inline]
fn paint_stroke(fbuf: &mut Fbuf16F, pts: &[[f32; 2]], width: f32, color: [f32; 4]) {
    if pts.len() < 2 || width <= 0.0 { return; }
    for w in pts.windows(2) {
        draw_line(
            fbuf,
            Point::new(w[0][0], w[0][1]),
            Point::new(w[1][0], w[1][1]),
            width,
            color,
        );
    }
}

// ===========================================================================
// N20 · 方向性入场 / 退场
// ===========================================================================

/// 方向卡片在时刻 `t` 的状态（纯函数；方向改变 → x/y 轨迹改变）。
pub fn motion_state(card: &DirectionalCard, t: f32) -> MotionState {
    let at = card.at.as_seconds().unwrap_or(0.0);
    let exit = card.exit_at.as_seconds().unwrap_or(f32::INFINITY);
    let [x, y, w, h] = card.box_rect;
    let ein = prism_anim::easing::cubic_out(progress(t, at, card.in_sec));
    let vin = card.dir_in.vector();
    let mut px = x + vin[0] * card.distance * (1.0 - ein);
    let mut py = y + vin[1] * card.distance * (1.0 - ein);
    let mut dim = 1.0;
    if t >= exit {
        let q = prism_anim::easing::cubic_in(progress(t, exit, card.exit_dur));
        let vout = card.dir_out.vector();
        px = x + vout[0] * card.distance * q;
        py = y + vout[1] * card.distance * q;
        if card.dim_exit { dim = 1.0 - q; }
    }
    let _ = (w, h);
    MotionState { x: px, y: py, dim }
}

/// 渲染方向卡片：圆角近似矩形 + 居中文字 + 压暗退出。
pub fn draw_directional(
    fbuf: &mut Fbuf16F,
    card: &DirectionalCard,
    t: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    let st = motion_state(card, t);
    if st.dim <= 0.0 { return; }
    let [_, _, w, h] = card.box_rect;
    let mut bg = card.color;
    bg[3] *= st.dim;
    fill_rect(fbuf, st.x, st.y, w, h, bg);
    let mut tc = card.text_color;
    tc[3] *= st.dim;
    draw_static(
        fbuf, fontset, font, &card.content, card.size, tc,
        st.x + w * 0.5, st.y + h * 0.5 + card.size * 0.35, 0.0, cache,
    );
}

// ===========================================================================
// N14 · 元素计数驱动布局
// ===========================================================================

/// 参数 → 个数 → 元素中心坐标（纯函数；同参两次逐位一致）。
pub fn count_positions(count: usize, layout: CountLayout, b: [f32; 4]) -> Vec<[f32; 2]> {
    let [x, y, w, h] = b;
    let n = count.max(0);
    if n == 0 { return Vec::new(); }
    match layout {
        CountLayout::Row => (0..n).map(|i| {
            let u = if n == 1 { 0.5 } else { i as f32 / (n - 1) as f32 };
            [x + u * w, y + h * 0.5]
        }).collect(),
        CountLayout::Grid { cols } => {
            let cols = cols.max(1);
            let rows = (n + cols - 1) / cols;
            (0..n).map(|i| {
                let r = i / cols;
                let c = i % cols;
                let cx = if cols == 1 { 0.5 } else { c as f32 / (cols - 1) as f32 };
                let ry = if rows == 1 { 0.5 } else { r as f32 / (rows - 1) as f32 };
                [x + cx * w, y + ry * h]
            }).collect()
        }
        CountLayout::Circle { radius } => (0..n).map(|i| {
            let a = (i as f32 / n as f32) * std::f32::consts::TAU;
            [x + w * 0.5 + radius * a.cos(), y + h * 0.5 + radius * a.sin()]
        }).collect(),
        // ---- V3.6 · N30：锥面 / 螺旋 / 沿路径 ----
        CountLayout::Cone { radius, height } => (0..n).map(|i| {
            // 自底向上：高度线性推进，底面半径线性收束到锥顶；方位角按黄金角
            // 展开（确定性常数，不 accum 浮点状态），形成圆锥点阵 / 光锥。
            let u = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
            let a = i as f32 * 2.3999632_f32;
            let rr = radius * (1.0 - u);
            [x + w * 0.5 + rr * a.cos(), y + h - height * u + rr * a.sin() * 0.35]
        }).collect(),
        CountLayout::Spiral { turns } => (0..n).map(|i| {
            let u = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
            let a = u * turns.max(0.0) * std::f32::consts::TAU;
            let rr = u * w.min(h) * 0.5 * 0.9;
            [x + w * 0.5 + rr * a.cos(), y + h * 0.5 + rr * a.sin()]
        }).collect(),
        CountLayout::Path { points } => {
            if points.is_empty() {
                Vec::new()
            } else {
                (0..n).map(|i| {
                    let u = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
                    let seg = u * (points.len() - 1) as f32;
                    let k = seg.floor() as usize;
                    let f = seg - k as f32;
                    let a = points[k.min(points.len() - 1)];
                    let b = points[(k + 1).min(points.len() - 1)];
                    [x + a[0] + (b[0] - a[0]) * f, y + a[1] + (b[1] - a[1]) * f]
                }).collect()
            }
        }
    }
}

/// 绘制计数布局。
pub fn draw_count(fbuf: &mut Fbuf16F, track: &CountTrack, t: f32, env: f32) {
    if env <= 0.0 || track.count == 0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let pts = count_positions(track.count, track.layout.clone(), track.box_rect);
    let s = track.size;
    for (i, p) in pts.iter().enumerate() {
        let reveal_at = at + track.reveal_sec * i as f32 / track.count as f32;
        let a = env * smooth(if track.reveal_sec <= 0.0 {
            if t >= reveal_at { 1.0 } else { 0.0 }
        } else { (t - reveal_at) / (track.reveal_sec / track.count as f32).max(1e-6) });
        if a <= 0.0 { continue; }
        let mut col = track.color;
        col[3] *= a;
        fill_rect(fbuf, p[0] - s * 0.5, p[1] - s * 0.5, s, s, col);
    }
}

// ===========================================================================
// N15 / N18 · 表格重填 + 逐格着色
// ===========================================================================

/// 单元格矩形（行主序）。格线位置只由 `rows/cols/box_rect` 决定。
pub fn table_cells(rows: usize, cols: usize, b: [f32; 4]) -> Vec<[f32; 4]> {
    if rows == 0 || cols == 0 { return Vec::new(); }
    let [x, y, w, h] = b;
    let cw = w / cols as f32;
    let ch = h / rows as f32;
    (0..rows).flat_map(|r| {
        (0..cols).map(move |c| [x + c as f32 * cw, y + r as f32 * ch, cw, ch])
    }).collect()
}

/// 渲染表格：格线 + 逐格状态色 + 逐格值。
pub fn draw_table(
    fbuf: &mut Fbuf16F,
    track: &TableTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let cells = table_cells(track.rows, track.cols, track.box_rect);
    let total = cells.len().max(1);
    for (i, cell) in cells.iter().enumerate() {
        let reveal_at = at + track.reveal_sec * i as f32 / total as f32;
        let a = env * smooth(if track.reveal_sec <= 0.0 {
            if t >= reveal_at { 1.0 } else { 0.0 }
        } else { (t - reveal_at) / (track.reveal_sec / total as f32).max(1e-6) });
        if a <= 0.0 { continue; }
        if let Some(&state) = track.states.get(i) {
            if let Some(&color) = track.palette.get(state as usize) {
                let mut c = color;
                c[3] *= a;
                fill_rect(fbuf, cell[0], cell[1], cell[2], cell[3], c);
            }
        }
        if let Some(text) = track.values.get(i) {
            if !text.is_empty() {
                let mut tc = track.text_color;
                tc[3] *= a;
                draw_static(
                    fbuf, fontset, font, text, track.font_size, tc,
                    cell[0] + cell[2] * 0.5,
                    cell[1] + cell[3] * 0.5 + track.font_size * 0.35,
                    0.0, cache,
                );
            }
        }
    }
    // 格线最后画：换值/换状态色时格线像素位置与颜色都不变（不被填充覆盖）。
    let mut gc = track.grid_color;
    gc[3] *= env;
    let [x, y, w, h] = track.box_rect;
    for c in 0..=track.cols {
        let gx = x + c as f32 * w / track.cols as f32;
        draw_line(fbuf, Point::new(gx, y), Point::new(gx, y + h), 1.0, gc);
    }
    for r in 0..=track.rows {
        let gy = y + r as f32 * h / track.rows as f32;
        draw_line(fbuf, Point::new(x, gy), Point::new(x + w, gy), 1.0, gc);
    }
}

// ===========================================================================
// N21 · 节点图
// ===========================================================================

/// 第 `i` 个节点的可见度（逐个出现）。
#[inline]
pub fn node_alpha(n: usize, i: usize, t: f32, at: f32, node_sec: f32) -> f32 {
    if n == 0 { return 0.0; }
    let at_i = at + node_sec * i as f32 / n as f32;
    smooth(if node_sec <= 0.0 {
        if t >= at_i { 1.0 } else { 0.0 }
    } else { (t - at_i) / (node_sec / n as f32).max(1e-6) })
}

/// 第 `k` 条边的绘制进度（逐条画出）。
#[inline]
pub fn edge_progress(n_edges: usize, k: usize, t: f32, at: f32, node_sec: f32, edge_sec: f32) -> f32 {
    if n_edges == 0 { return 0.0; }
    let at_k = at + node_sec + edge_sec * k as f32 / n_edges as f32;
    progress(t, at_k, (edge_sec / n_edges as f32).max(1e-6))
}

/// 渲染节点图。
pub fn draw_node_graph(
    fbuf: &mut Fbuf16F,
    track: &NodeGraphTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let mut ec = track.edge_color;
    ec[3] *= env;
    for (k, &(a, b)) in track.edges.iter().enumerate() {
        let p = edge_progress(track.edges.len(), k, t, at, track.node_sec, track.edge_sec);
        if p <= 0.0 { continue; }
        let (Some(pa), Some(pb)) = (track.nodes.get(a), track.nodes.get(b)) else { continue };
        let tip = [lerp(pa[0], pb[0], p), lerp(pa[1], pb[1], p)];
        paint_stroke(fbuf, &[*pa, tip], track.width().max(1.0), ec);
    }
    for (i, p) in track.nodes.iter().enumerate() {
        let a = node_alpha(track.nodes.len(), i, t, at, track.node_sec) * env;
        if a <= 0.0 { continue; }
        let mut nc = track.node_color;
        nc[3] *= a;
        fill_rect(fbuf, p[0] - track.radius, p[1] - track.radius, track.radius * 2.0, track.radius * 2.0, nc);
        if let Some(label) = track.labels.get(i) {
            let mut tc = track.text_color;
            tc[3] *= a;
            draw_static(
                fbuf, fontset, font, label, track.font_size, tc,
                p[0], p[1] + track.radius + track.font_size, 0.0, cache,
            );
        }
    }
}

/// 边宽（节点图无独立线宽字段，取节点半径的 1/8，避免硬编码常数散落）。
trait EdgeWidth {
    fn width(&self) -> f32;
}
impl EdgeWidth for NodeGraphTrack {
    #[inline]
    fn width(&self) -> f32 { (self.radius * 0.125).max(1.0) }
}

// ===========================================================================
// N22 · 进度轴 / 导航条
// ===========================================================================

/// 当前填充比例（纯函数）。
#[inline]
pub fn axis_fill(t: f32, at: f32, fill_sec: f32, target: f32) -> f32 {
    clamp01(target) * prism_anim::easing::cubic_out(progress(t, at, fill_sec))
}

/// 渲染进度轴。
pub fn draw_progress(
    fbuf: &mut Fbuf16F,
    track: &ProgressAxisTrack,
    t: f32,
    env: f32,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let mut back = track.back_color;
    back[3] *= env;
    fill_rect(fbuf, track.x, track.y, track.w, track.h, back);
    let fill = axis_fill(t, at, track.fill_sec, track.progress);
    if fill > 0.0 {
        let mut fc = track.fill_color;
        fc[3] *= env;
        fill_rect(fbuf, track.x, track.y, track.w * fill, track.h, fc);
    }
    let mut tc = track.tick_color;
    tc[3] *= env;
    for &c in &track.chapters {
        let u = clamp01(c);
        let cx = track.x + track.w * u;
        fill_rect(fbuf, cx - 1.0, track.y - 3.0, 2.0, track.h + 6.0, tc);
    }
}

// ===========================================================================
// G2 · 元素附着 / 跨视图连线
// ===========================================================================

/// 渲染附着点 / 标签 / 跨视图连线。
pub fn draw_attach(
    fbuf: &mut Fbuf16F,
    track: &AttachTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let reveal = env * smooth(if track.in_sec <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else { (t - at) / track.in_sec });
    if reveal <= 0.0 { return; }
    let pts: Vec<[f32; 2]> = track.targets.iter().map(|a| a.point()).collect();
    let mut col = track.color;
    col[3] *= reveal;
    if track.link && pts.len() >= 2 {
        paint_stroke(fbuf, &pts, track.radius.max(1.0), col);
    }
    for p in &pts {
        fill_rect(
            fbuf,
            p[0] - track.radius, p[1] - track.radius,
            track.radius * 2.0, track.radius * 2.0,
            col,
        );
    }
    if let (Some(label), Some(p)) = (&track.label, pts.first()) {
        draw_static(
            fbuf, fontset, font, label, track.font_size, col,
            p[0] + label.chars().count() as f32 * track.font_size * 0.5,
            p[1] - track.radius - track.font_size, 0.0, cache,
        );
    }
}

// ===========================================================================
// N16 · 透视 + 投影
// ===========================================================================

/// 四边形双线性逆映射：屏幕点 → 源纹理坐标 `(u,v)`。
///
/// 双线性是透视的确定性近似：四点全为矩形时严格等于仿射，改变任一角点
/// 都使映射改变（验收口径）。
pub fn quad_inverse(quad: &[[f32; 2]; 4], px: f32, py: f32) -> [f32; 2] {
    // 解 p = TL + u(TR−TL) + v(BL−TL) + uv(TL−TR+BR−BL) 的 Newton 迭代。
    let (mut u, mut v) = (0.5f32, 0.5f32);
    for _ in 0..8 {
        let a = quad[1][0] - quad[0][0];
        let b = quad[3][0] - quad[0][0];
        let c = quad[2][0] - quad[1][0] - quad[3][0] + quad[0][0];
        let d = quad[1][1] - quad[0][1];
        let e = quad[3][1] - quad[0][1];
        let f = quad[2][1] - quad[1][1] - quad[3][1] + quad[0][1];
        let fx = quad[0][0] + a * u + b * v + c * u * v - px;
        let fy = quad[0][1] + d * u + e * v + f * u * v - py;
        let j11 = a + c * v;
        let j12 = b + c * u;
        let j21 = d + f * v;
        let j22 = e + f * u;
        let det = j11 * j22 - j12 * j21;
        if det.abs() < 1e-6 { break; }
        let du = (-fx * j22 + fy * j12) / det;
        let dv = (-j11 * fy + j21 * fx) / det;
        // 不在这里钳位：四边形外的点必须解出 [0,1] 之外的 uv 才能被裁剪掉。
        u += du;
        v += dv;
    }
    [u, v]
}

/// 复制 Fbuf 区域（供放大框 / 投影采样）。
fn copy_region(fbuf: &Fbuf16F, x: i32, y: i32, w: u32, h: u32) -> Fbuf16F {
    let w = w.max(1);
    let h = h.max(1);
    let mut out = Fbuf16F::new(w, h);
    for yy in 0..h {
        for xx in 0..w {
            let sx = (x + xx as i32).clamp(0, fbuf.width.saturating_sub(1) as i32) as u32;
            let sy = (y + yy as i32).clamp(0, fbuf.height.saturating_sub(1) as i32) as u32;
            out.set(xx, yy, fbuf.get(sx, sy));
        }
    }
    out
}

#[inline]
fn sample_fbuf(f: &Fbuf16F, u: f32, v: f32) -> Option<[f32; 4]> {
    if f.width == 0 || f.height == 0 { return None; }
    let x = (u * (f.width - 1) as f32).round().clamp(0.0, (f.width - 1) as f32) as u32;
    let y = (v * (f.height - 1) as f32).round().clamp(0.0, (f.height - 1) as f32) as u32;
    Some(f.get(x, y))
}

/// 把 `ImageSource` 渲染成独立纹理缓冲（用户提供 Buffer 优先）。
fn source_texture(source: &ImageSource, fallback_w: u32, fallback_h: u32) -> Fbuf16F {
    let (w, h) = match source {
        ImageSource::Buffer { width, height, .. } => (*width, *height),
        _ => (fallback_w.max(1), fallback_h.max(1)),
    };
    let mut tex = Fbuf16F::new(w, h);
    draw_image(&mut tex, source, 0.0, 0.0, w as f32, h as f32, 1.0);
    tex
}

/// 渲染透视投影轨道（先投影阴影，再投影本体）。
pub fn draw_projection(
    fbuf: &mut Fbuf16F,
    track: &ProjectionTrack,
    t: f32,
    env: f32,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let a = env * smooth(if track.in_sec <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else { (t - at) / track.in_sec });
    if a <= 0.0 { return; }
    let min_x = track.quad.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_x = track.quad.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let min_y = track.quad.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor() as i32;
    let max_y = track.quad.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max).ceil() as i32;
    let tw = (max_x - min_x).max(1) as u32;
    let th = (max_y - min_y).max(1) as u32;
    let tex = source_texture(&track.source, tw, th);
    // 阴影：同一四边形偏移 + 暗化（阴影 alpha 改 → 画面变）。
    let shadow_quad = [
        [track.quad[0][0] + track.shadow[0], track.quad[0][1] + track.shadow[1]],
        [track.quad[1][0] + track.shadow[0], track.quad[1][1] + track.shadow[1]],
        [track.quad[2][0] + track.shadow[0], track.quad[2][1] + track.shadow[1]],
        [track.quad[3][0] + track.shadow[0], track.quad[3][1] + track.shadow[1]],
    ];
    let mut shadow_mask = Fbuf16F::new(tw, th);
    for yy in 0..th {
        for xx in 0..tw {
            let p = [min_x as f32 + xx as f32, min_y as f32 + yy as f32];
            let uv = quad_inverse(&shadow_quad, p[0], p[1]);
            if uv[0] >= -0.001 && uv[0] <= 1.001 && uv[1] >= -0.001 && uv[1] <= 1.001 {
                shadow_mask.set(xx, yy, [0.0, 0.0, 0.0, track.shadow_alpha * a]);
            }
        }
    }
    blend_buf(fbuf, &shadow_mask, min_x, min_y, BlendMode::Normal);
    let mut body = Fbuf16F::new(tw, th);
    for yy in 0..th {
        for xx in 0..tw {
            let p = [min_x as f32 + xx as f32, min_y as f32 + yy as f32];
            let uv = quad_inverse(&track.quad, p[0], p[1]);
            if uv[0] >= -0.001 && uv[0] <= 1.001 && uv[1] >= -0.001 && uv[1] <= 1.001 {
                if let Some(mut c) = sample_fbuf(&tex, uv[0].clamp(0.0, 1.0), 1.0 - uv[1].clamp(0.0, 1.0)) {
                    c[3] *= a;
                    body.set(xx, yy, c);
                }
            }
        }
    }
    blend_buf(fbuf, &body, min_x, min_y, BlendMode::Normal);
}

// ===========================================================================
// G4 · 遮罩 + 混合模式
// ===========================================================================

/// 遮罩权重（0..1；椭圆用归一化距离，矩形用全有全无）。
pub fn mask_weight(mask: &MaskShape, x: f32, y: f32) -> f32 {
    match *mask {
        MaskShape::Rect([rx, ry, rw, rh]) => {
            if x >= rx && x <= rx + rw && y >= ry && y <= ry + rh { 1.0 } else { 0.0 }
        }
        MaskShape::Ellipse([ex, ey, ew, eh]) => {
            if ew <= 0.0 || eh <= 0.0 { return 0.0; }
            let u = (x - ex - ew * 0.5) / (ew * 0.5);
            let v = (y - ey - eh * 0.5) / (eh * 0.5);
            if u * u + v * v <= 1.0 { 1.0 } else { 0.0 }
        }
    }
}

/// 统一的 RGBA 混合核（G4 与帧末纹理链共用，避免两处重复实现）。
#[inline]
pub(crate) fn blend_pixel(dst: [f32; 4], src: [f32; 4], mode: BlendMode) -> [f32; 4] {
    let a = src[3].clamp(0.0, 1.0);
    let mut c = [0.0f32; 4];
    for k in 0..3 {
        let blended = match mode {
            BlendMode::Normal => src[k],
            BlendMode::Add => (dst[k] + src[k]).min(4.0),
            BlendMode::Screen => dst[k] + src[k] - dst[k] * src[k],
            BlendMode::Multiply => dst[k] * src[k],
        };
        c[k] = dst[k] * (1.0 - a) + blended * a;
    }
    c[3] = dst[3];
    c
}

/// 把一个小缓冲按整数偏移混合到主缓冲。
fn blend_buf(fbuf: &mut Fbuf16F, src: &Fbuf16F, ox: i32, oy: i32, mode: BlendMode) {
    for yy in 0..src.height {
        for xx in 0..src.width {
            let dx = ox + xx as i32;
            let dy = oy + yy as i32;
            if dx < 0 || dy < 0 || dx >= fbuf.width as i32 || dy >= fbuf.height as i32 { continue; }
            let d = fbuf.get(dx as u32, dy as u32);
            let s = src.get(xx, yy);
            fbuf.set(dx as u32, dy as u32, blend_pixel(d, s, mode));
        }
    }
}

/// 渲染带遮罩/混合模式的合成轨道。
pub fn draw_composite(fbuf: &mut Fbuf16F, track: &CompositeTrack, t: f32, env: f32) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let a = env * smooth(if track.in_sec <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else { (t - at) / track.in_sec });
    if a <= 0.0 { return; }
    let [x, y, w, h] = track.box_rect;
    let tw = w.max(1.0) as u32;
    let th = h.max(1.0) as u32;
    let tex = source_texture(&track.source, tw, th);
    let mut layer = Fbuf16F::new(tw, th);
    for yy in 0..th {
        for xx in 0..tw {
            let mut c = tex.get(xx, yy);
            if let Some(mask) = &track.mask {
                let m = mask_weight(mask, x + xx as f32, y + yy as f32);
                c[3] *= m;
            }
            c[3] *= a;
            layer.set(xx, yy, c);
        }
    }
    blend_buf(fbuf, &layer, x.floor() as i32, y.floor() as i32, track.blend);
}

// ===========================================================================
// G7 · 史料模板层
// ===========================================================================

/// 渲染史料卡片模板（Image + StaticText + 线，全部复用既有原语）。
pub fn draw_history(
    fbuf: &mut Fbuf16F,
    track: &HistoryCardTrack,
    t: f32,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 { return; }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let a = env * smooth(if track.in_sec <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else { (t - at) / track.in_sec });
    if a <= 0.0 { return; }
    let [x, y, w, h] = track.box_rect;
    let mut bg = track.bg;
    bg[3] *= a;
    fill_rect(fbuf, x, y, w, h, bg);
    let mut tc = track.text_color;
    tc[3] *= a;
    let mut ac = track.accent;
    ac[3] *= a;
    let cx = x + w * 0.5;
    match &track.template {
        HistoryTemplate::PersonCard { name, years, quote, portrait } => {
            let iw = w * 0.42;
            let ih = h * 0.62;
            draw_image(fbuf, portrait, x + w * 0.06, y + h * 0.10, iw, ih, a);
            draw_line(fbuf, Point::new(x + w * 0.55, y + h * 0.20), Point::new(x + w * 0.94, y + h * 0.20), 3.0, ac);
            draw_static(fbuf, fontset, font, name, (h * 0.11).max(12.0), tc, x + w * 0.75, y + h * 0.42, 0.0, cache);
            draw_static(fbuf, fontset, font, years, (h * 0.07).max(10.0), ac, x + w * 0.75, y + h * 0.56, 0.0, cache);
            draw_static(fbuf, fontset, font, quote, (h * 0.055).max(9.0), tc, cx, y + h * 0.88, 0.0, cache);
        }
        HistoryTemplate::DocumentCard { title, note, scan } => {
            let iw = w * 0.72;
            let ih = h * 0.62;
            draw_image(fbuf, scan, x + w * 0.14, y + h * 0.08, iw, ih, a);
            draw_line(fbuf, Point::new(x + w * 0.14, y + h * 0.76), Point::new(x + w * 0.86, y + h * 0.76), 3.0, ac);
            draw_static(fbuf, fontset, font, title, (h * 0.09).max(12.0), tc, cx, y + h * 0.87, 0.0, cache);
            draw_static(fbuf, fontset, font, note, (h * 0.055).max(9.0), tc, cx, y + h * 0.96, 0.0, cache);
        }
        HistoryTemplate::YearCard { year, note } => {
            draw_static(fbuf, fontset, font, year, h * 0.46, tc, cx, y + h * 0.60, 0.0, cache);
            draw_line(fbuf, Point::new(x + w * 0.2, y + h * 0.70), Point::new(x + w * 0.8, y + h * 0.70), 3.0, ac);
            draw_static(fbuf, fontset, font, note, (h * 0.08).max(10.0), ac, cx, y + h * 0.86, 0.0, cache);
        }
        HistoryTemplate::KnowledgeMap { nodes, edges } => {
            let pts = count_positions(nodes.len(), CountLayout::Grid {
                cols: nodes.len().max(1).min(3),
            }, [x + w * 0.08, y + h * 0.10, w * 0.84, h * 0.62]);
            for &(a, b) in edges {
                if let (Some(pa), Some(pb)) = (pts.get(a), pts.get(b)) {
                    paint_stroke(fbuf, &[*pa, *pb], 2.0, ac);
                }
            }
            for (i, p) in pts.iter().enumerate() {
                fill_rect(fbuf, p[0] - 5.0, p[1] - 5.0, 10.0, 10.0, ac);
                if let Some(label) = nodes.get(i) {
                    draw_static(fbuf, fontset, font, label, (h * 0.055).max(9.0), tc, p[0], p[1] + 20.0, 0.0, cache);
                }
            }
        }
        HistoryTemplate::Timeline { events } => {
            let ly = y + h * 0.5;
            draw_line(fbuf, Point::new(x + w * 0.06, ly), Point::new(x + w * 0.94, ly), 3.0, ac);
            let n = events.len().max(1);
            for (i, (year, label)) in events.iter().enumerate() {
                let px = x + w * (0.08 + 0.84 * i as f32 / n as f32);
                fill_rect(fbuf, px - 4.0, ly - 4.0, 8.0, 8.0, ac);
                let yy = if i % 2 == 0 { ly - h * 0.22 } else { ly + h * 0.28 };
                draw_static(fbuf, fontset, font, year, (h * 0.08).max(10.0), ac, px, yy, 0.0, cache);
                draw_static(fbuf, fontset, font, label, (h * 0.055).max(9.0), tc, px, yy + h * 0.09, 0.0, cache);
            }
        }
    }
}

// ===========================================================================
// N19 · 共享元素过渡（match cut 降级版）
// ===========================================================================

/// 渲染共享元素过渡：同一图源、仅 transform 插值。
pub fn draw_match_cut(fbuf: &mut Fbuf16F, track: &MatchCutTrack, t: f32) {
    let at = track.at.as_seconds().unwrap_or(0.0);
    let u = if track.dur <= 0.0 {
        if t >= at { 1.0 } else { 0.0 }
    } else { clamp01((t - at) / track.dur) };
    let b = match_cut_box(track.from_box, track.to_box, u);
    draw_image(fbuf, &track.source, b[0], b[1], b[2], b[3], 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_formula_atoms_keep_exact_position() {
        let atoms = vec![
            MathAtom { ch: 'x', x: 0.0, y: 0.0, size: 24.0, at: TimeRef::at(0.0), color: [1.0; 4] },
            MathAtom { ch: 'n', x: 12.0, y: 8.0, size: 16.0, at: TimeRef::at(0.0), color: [1.0; 4] },
        ];
        let rewrite = AtomRewrite {
            index: 1, at: TimeRef::at(2.0), dur: 1.0, ch: 's',
            to_x: Some(12.0), to_y: Some(-8.0), color: [1.0, 0.2, 0.2, 1.0],
        };
        let a = atom_state(&atoms, &[rewrite.clone()], 0, 3.0, 0.0, 1.0).unwrap();
        assert_eq!((a.ch, a.x, a.y, a.color), ('x', 0.0, 0.0, [1.0; 4]));
        let b = atom_state(&atoms, &[rewrite.clone()], 1, 3.0, 0.0, 1.0).unwrap();
        assert_eq!(b.ch, 's');
        assert_eq!(b.y, -8.0);
        // 连续性：tween 中点严格等于两端中点。
        let m = atom_state(&atoms, &[rewrite], 1, 2.5, 0.0, 1.0).unwrap();
        assert_eq!(m.y, 0.0);
    }

    #[test]
    fn arrow_endpoint_change_changes_strokes() {
        let a = AnnotKind::Arrow { from: [10.0, 10.0], to: [90.0, 10.0], head: 8.0 };
        let b = AnnotKind::Arrow { from: [10.0, 10.0], to: [90.0, 70.0], head: 8.0 };
        assert_ne!(annot_strokes(&a, 1.0), annot_strokes(&b, 1.0));
        // 绘制进度：起点相同，终点随进度移动。
        let p0 = annot_strokes(&a, 0.0)[0].clone();
        let p1 = annot_strokes(&a, 1.0)[0].clone();
        assert_ne!(p0, p1);
    }

    #[test]
    fn motion_direction_changes_trajectory() {
        let base = DirectionalCard {
            content: "X".into(), box_rect: [100.0, 100.0, 40.0, 20.0],
            color: [1.0; 4], text_color: [1.0; 4], size: 12.0,
            at: TimeRef::at(0.0), in_sec: 1.0, exit_at: TimeRef::at(10.0), exit_dur: 1.0,
            dir_in: Direction::Left, dir_out: Direction::Right,
            distance: 50.0, dim_exit: true,
        };
        let l = motion_state(&base, 0.2);
        let u = motion_state(&DirectionalCard { dir_in: Direction::Up, ..base.clone() }, 0.2);
        assert_ne!((l.x, l.y), (u.x, u.y));
        // 落位：入场结束严格回到 box_rect；压暗退出严格为 0。
        let settled = motion_state(&base, 1.0);
        assert_eq!((settled.x, settled.y), (100.0, 100.0));
        assert_eq!(motion_state(&base, 11.0).dim, 0.0);
    }

    #[test]
    fn count_layout_follows_parameter() {
        let b = [0.0, 0.0, 120.0, 80.0];
        let two = count_positions(2, CountLayout::Row, b);
        let six = count_positions(6, CountLayout::Grid { cols: 3 }, b);
        let thirty_six = count_positions(36, CountLayout::Grid { cols: 6 }, b);
        assert_eq!(two.len(), 2);
        assert_eq!(six.len(), 6);
        assert_eq!(thirty_six.len(), 36);
        assert_ne!(two[1], six[1]);
        assert_eq!(count_positions(6, CountLayout::Grid { cols: 3 }, b), six);
    }

    #[test]
    fn table_grid_is_independent_of_values() {
        let b = [0.0, 0.0, 120.0, 60.0];
        let cells = table_cells(3, 4, b);
        assert_eq!(cells.len(), 12);
        // 格线位置只依赖 rows/cols/box：柱宽 = w/cols，行高 = h/rows。
        assert_eq!(cells[0][2], 30.0);
        assert_eq!(cells[0][3], 20.0);
        assert_eq!(cells[11][0], 90.0);
    }

    #[test]
    fn attach_point_follows_path_shape() {
        let p1 = AttachTarget::PathParam {
            path: vec![[0.0, 0.0], [100.0, 0.0]], param: 0.5,
        };
        let p2 = AttachTarget::PathParam {
            path: vec![[0.0, 0.0], [100.0, 100.0]], param: 0.5,
        };
        assert_eq!(p1.point(), [50.0, 0.0]);
        assert_ne!(p1.point(), p2.point());
    }

    #[test]
    fn projection_and_mask_are_parameter_sensitive() {
        let flat = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let skew = [[0.0, 0.0], [100.0, 20.0], [80.0, 100.0], [0.0, 80.0]];
        assert_ne!(quad_inverse(&flat, 50.0, 50.0), quad_inverse(&skew, 50.0, 50.0));
        assert_eq!(mask_weight(&MaskShape::Rect([0.0, 0.0, 10.0, 10.0]), 5.0, 5.0), 1.0);
        assert_eq!(mask_weight(&MaskShape::Rect([0.0, 0.0, 10.0, 10.0]), 50.0, 5.0), 0.0);
    }

    #[test]
    fn match_cut_endpoints_are_exact_and_midpoint_is_mean() {
        let a = [10.0, 20.0, 30.0, 40.0];
        let b = [50.0, 60.0, 70.0, 80.0];
        assert_eq!(match_cut_box(a, b, 0.0), a);
        assert_eq!(match_cut_box(a, b, 1.0), b);
        assert_eq!(match_cut_box(a, b, 0.5), [30.0, 40.0, 50.0, 60.0]);
        // 单调且端点精确 ⇒ 过渡无跳变（不比较随手常数）。
        let mid = match_cut_box(a, b, 0.5);
        let before = match_cut_box(a, b, 0.49);
        let after = match_cut_box(a, b, 0.51);
        assert!(before[0] < mid[0] && mid[0] < after[0]);
        assert!(before[1] < mid[1] && mid[1] < after[1]);
    }
}
