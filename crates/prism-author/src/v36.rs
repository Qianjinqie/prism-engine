//! V3.6 · 五视频能力补齐的实现层（N23–N30 + F8–F11）。
//!
//! 与 V3.4 的 `capabilities.rs` 同构：先给**纯状态函数**（验收锚点），再给
//! 渲染器。所有函数只读参数 + 写 `Fbuf16F`，无跨帧隐藏状态（粒子场除外，
//! 其状态由 `ParticleSim` 显式持有，同种子 seek 等价）。
//!
//! 纪律：
//! - 字体全部走 `FontSet::resolve_glyph` / `GlyphOrigin::Chain(i)` 回退链；
//! - 背景由 `render::paint_bg`（DeepBlack）统一负责，本模块不提亮网格；
//! - 素材用户提供优先（D2），缺省用程序化占位，不硬编码外部素材；
//! - 本轮无声（D3=A），本模块没有任何音频调用。

use prism_code::{layout as code_layout, LexOptions, TokenKind};
use prism_geometry::{gltf, obj};
use prism_gpu::scene_req::MeshReq;
use prism_io::{Fbuf16F, RasterTarget};
use prism_math::Vec3;
use prism_mathviz::components::board3d::{self, Board3DSpec};
use prism_mathviz::components::gauge::{self, GaugeSpec};
use prism_mathviz::components::scale_ruler::{self, ScaleRulerSpec};
use prism_mathviz::components::text::GlyphMemo;
use prism_mathviz::render3d::{project_perspective, depth_bucket, Face, View3DState};
use prism_particles::emitter::Emitter;
use prism_particles::force::ForceSet;
use prism_particles::sim::ParticleSim;
use prism_physics::coupling::{Attractor, Gravity};
use prism_raster::draw_line;
use prism_raster::geom::Point;
use prism_raster::fill_path;
use prism_raster::path::PathBuilder;
use prism_raster::scanline::FillRule;
use prism_text::layout::{Align, TextParams};
use prism_text::text_fallback::{draw_resolved_glyphs, layout_text_with_fontset, FontSetCache};
use prism_text::ttf::Font;
use prism_text::{FontSet, FONT_MATH_FALLBACK, FONT_REGULAR};

use crate::render::fill_rect;
use crate::spec::{
    Board3DTrack, CodeTrack, CustomFontSpec, DualViewportTrack, EmitterParams, FontKind,
    GaugeTrack, GenAlgorithm, GenArtTrack, ParticleFieldTrack, ParticleForce, Scene3DTrack,
    SceneSource, ScaleTrack, StickyNoteTrack, SyntaxPalette, TrailTrack,
};

#[inline]
fn clamp01(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

#[inline]
fn progress(t: f32, at: f32, dur: f32) -> f32 {
    let local = t - at;
    if dur <= 0.0 { if local >= 0.0 { 1.0 } else { 0.0 } } else { clamp01(local / dur) }
}

/// 左对齐文本（走 `FontSet` 回退链；与 author 的 `draw_static` 同源但左锚）。
pub fn draw_text_left(
    fbuf: &mut Fbuf16F,
    fontset: &FontSet,
    font: &Font,
    text: &str,
    size: f32,
    color: [f32; 4],
    x: f32,
    baseline_y: f32,
    cache: &mut FontSetCache,
) {
    if text.is_empty() || !(size > 0.0) {
        return;
    }
    let params = TextParams {
        font_size: size,
        letter_spacing: 0.0,
        line_spacing: 0.0,
        max_width: f32::INFINITY,
        align: Align::Left,
    };
    let out = layout_text_with_fontset(fontset, font, text, &params)
        .expect("文本须被字体回退链覆盖（不静默 tofu）");
    if out.layout.glyphs.is_empty() {
        return;
    }
    let scale = size / font.units_per_em() as f32;
    let asc = font.ascender() as f32 * scale;
    draw_resolved_glyphs(
        fbuf, fontset, cache, &out.layout.glyphs, &out.resolved_by_char, size, color,
        x, baseline_y - asc,
    )
    .expect("来源字体须可渲染");
}

// ===========================================================================
// N23 · 运动拖尾 / 径向光束条痕（与 F10 发射器共用核心）
// ===========================================================================

/// 拖尾线段（纯函数；N23 与 F10 共用的唯一拖尾核心）。
///
/// `head` 为当前位置，`velocity` 为屏幕速度（px/s），`trail_sec` 为拖尾时长：
/// `tail = head − velocity × trail_sec`。改 `trail_sec` 同一时刻长度必变。
#[inline]
pub fn trail_segment(head: [f32; 2], velocity: [f32; 2], trail_sec: f32) -> [[f32; 2]; 2] {
    let k = trail_sec.max(0.0);
    [[head[0] - velocity[0] * k, head[1] - velocity[1] * k], head]
}

/// 径向发射器逐条线段（纯函数；同 seed 同 t 逐位一致）。
pub fn trail_segments(track: &TrailTrack, t: f32) -> Vec<[[f32; 2]; 2]> {
    let n = track.rays.max(1);
    let speed = track.speed.max(0.0);
    let spread = track.spread_deg;
    (0..n)
        .map(|i| {
            let h = prism_noise::pcg::hash2_f32(track.seed, i as u64, 0);
            let h2 = prism_noise::pcg::hash2_f32(track.seed, i as u64, 1);
            let phase = t * (0.6 + 0.8 * h2);
            let u = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
            let deg = if spread >= 359.9 {
                u * 360.0 + phase * 8.0
            } else {
                spread * (u - 0.5) + phase * 4.0
            };
            let a = deg * std::f32::consts::PI / 180.0;
            // 长度随发射器参数连续演化（不是后处理运动模糊）。
            let len = speed * track.trail_sec * (0.55 + 0.45 * h);
            let dir = [a.cos(), a.sin()];
            let head = [track.origin[0] + dir[0] * len, track.origin[1] + dir[1] * len];
            trail_segment(head, [dir[0] * speed, dir[1] * speed], track.trail_sec)
        })
        .collect()
}

/// 绘制条痕（连续场主体图元）。
pub fn draw_trail(fbuf: &mut Fbuf16F, track: &TrailTrack, t: f32, env: f32) {
    if env <= 0.0 {
        return;
    }
    let mut c = track.color;
    c[3] *= clamp01(env);
    for seg in trail_segments(track, t) {
        draw_line(fbuf, Point::new(seg[0][0], seg[0][1]), Point::new(seg[1][0], seg[1][1]), 2.0, c);
    }
}

// ===========================================================================
// N24 · 代码 / 终端截图 + 语法高亮
// ===========================================================================

#[inline]
fn token_color(p: &SyntaxPalette, kind: TokenKind) -> [f32; 4] {
    match kind {
        TokenKind::Whitespace => [0.0; 4],
        TokenKind::Keyword => p.keyword,
        TokenKind::Builtin => p.builtin,
        TokenKind::String => p.string_lit,
        TokenKind::Number => p.number,
        TokenKind::Comment => p.comment,
        TokenKind::Ident => p.ident,
        TokenKind::Punct => p.punct,
    }
}

/// 绘制代码块（N24）。
///
/// `injected` 为共享参数联动注入的首行（N29 用；无联动传 `None`）。
/// 返回实际落笔的 token 数（诊断用，不写阈值断言）。
pub fn draw_code(
    fbuf: &mut Fbuf16F,
    track: &CodeTrack,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
    env: f32,
    injected: Option<&str>,
) -> usize {
    if env <= 0.0 {
        return 0;
    }
    let [x, y, w, h] = track.box_rect;
    if !(w > 0.0) || !(h > 0.0) {
        return 0;
    }
    let mut bg = track.palette.bg;
    bg[3] *= clamp01(env);
    fill_rect(fbuf, x, y, w, h, bg);

    let code = match injected {
        Some(line) => format!("{line}\n{}", track.code),
        None => track.code.clone(),
    };
    let mut opts = LexOptions {
        line_numbers: track.line_numbers,
        visible_lines: track.visible_lines,
        ..LexOptions::default()
    };
    opts.extra_keywords = track.extra_keywords.clone();
    let lo = code_layout(&code, &opts);
    let fs = track.font_size;
    let lh = if track.line_height > 0.0 { track.line_height } else { fs * 1.45 };
    let char_w = fs * 0.60; // 终端等宽近似（左锚 + 列偏移，逐 token 稳定）
    let gutter_w = if track.line_numbers {
        (lo.gutter_width as f32 * char_w) + char_w * 0.8
    } else {
        0.0
    };
    // 左侧行号栏（开关直接影响这一列像素）。
    let mut gutter_col = track.palette.gutter;
    gutter_col[3] *= clamp01(env);
    fill_rect(fbuf, x, y, gutter_w, h, gutter_col);

    let mut drawn = 0_usize;
    for (li, line) in lo.lines.iter().enumerate() {
        let baseline = y + fs * 1.05 + li as f32 * lh;
        if baseline > y + h {
            break;
        }
        if let Some(ref g) = line.gutter {
            // 行号文本用独立色（gutter_text）：与栏底色 gutter 正交，
            // 同色会让数字不可见（V3.6 QA P1 根因）。
            let mut gc = track.palette.gutter_text;
            gc[3] *= clamp01(env);
            draw_text_left(fbuf, fontset, font, g, fs * 0.92, gc, x + char_w * 0.2, baseline, cache);
        }
        for tok in &line.tokens {
            if tok.kind == TokenKind::Whitespace {
                continue;
            }
            let mut c = token_color(&track.palette, tok.kind);
            c[3] *= clamp01(env);
            let tx = x + gutter_w + tok.column as f32 * char_w;
            draw_text_left(fbuf, fontset, font, &tok.text, fs, c, tx, baseline, cache);
            drawn += 1;
        }
    }
    drawn
}

// ===========================================================================
// N25 · 自定义字体 + 便利贴 / 拍立得贴纸
// ===========================================================================

/// 由 `FontKind` 构造回退链（用户字体优先 → 内嵌 OFL → 数学兜底）。
///
/// 静态文本也走这条链：所有 `resolve_glyph` 结果携带 `GlyphOrigin::Chain(i)`，
/// 换字体文件 glyph 位图必变，且永不静默 tofu。
pub fn font_set_for(kind: FontKind) -> FontSet {
    match kind {
        FontKind::Bold => crate::render::build_text_font_set("PrismSansSC-Bold", prism_text::FONT_BOLD),
        FontKind::Regular => crate::render::build_text_font_set("PrismSansSC-Regular", FONT_REGULAR),
        FontKind::Custom(spec) => custom_font_set(spec),
    }
}

/// 自定义字体链（N25 验收锚点：换字节 / 换文件 → glyph 位图变）。
pub fn custom_font_set(spec: &CustomFontSpec) -> FontSet {
    let mut set = FontSet::new();
    match spec.path.and_then(|p| std::fs::read(p).ok()) {
        Some(bytes) => {
            let _ = set.push_bytes(spec.label, bytes);
        }
        None => {
            let _ = set.push_bytes(spec.label, spec.bytes.to_vec());
        }
    }
    // 用户字体缺失的码位由内嵌 OFL + 数学兜底补齐；末端程序化符号表兜底。
    let _ = set.push_bytes("PrismSansSC-Regular", FONT_REGULAR.to_vec());
    let _ = set.push_bytes("PrismMathFallback", FONT_MATH_FALLBACK.to_vec());
    set
}

/// 贴纸旋转后的四角（纯函数；验收锚点：胶带角度变 → 旋转角变）。
pub fn note_quad(track: &StickyNoteTrack) -> [[f32; 2]; 4] {
    let [x, y, w, h] = track.box_rect;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let a = track.tape_angle_deg * std::f32::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let local = [[-w * 0.5, -h * 0.5], [w * 0.5, -h * 0.5], [w * 0.5, h * 0.5], [-w * 0.5, h * 0.5]];
    let mut out = [[0.0_f32; 2]; 4];
    for (i, p) in local.iter().enumerate() {
        out[i] = [cx + p[0] * c - p[1] * s, cy + p[0] * s + p[1] * c];
    }
    out
}

#[inline]
fn quad_path(quad: &[[f32; 2]; 4]) -> PathBuilder {
    let mut pb = PathBuilder::new();
    pb.move_to(Point::new(quad[0][0], quad[0][1]));
    for p in quad.iter().skip(1) {
        pb.line_to(Point::new(p[0], p[1]));
    }
    pb.close();
    pb
}

/// 绘制便利贴（投影 → 纸片 → 胶带 → 手写文字）。
///
/// 文字保持水平可读（纸片/胶带轻微旋转是贴纸实体的视觉语义）；字号与字形
/// 完全由 `FontKind` 的回退链决定。
pub fn draw_sticky(
    fbuf: &mut Fbuf16F,
    track: &StickyNoteTrack,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 {
        return;
    }
    let quad = note_quad(track);
    let mut shadow = quad;
    for p in shadow.iter_mut() {
        p[0] += track.shadow[0];
        p[1] += track.shadow[1];
    }
    let sc = [0.0_f32, 0.0, 0.0, track.shadow_alpha * clamp01(env)];
    fill_path(fbuf, &quad_path(&shadow), &prism_raster::geom::Transform::IDENTITY, sc, FillRule::Winding);

    let mut paper = track.paper_color;
    paper[3] *= clamp01(env);
    fill_path(fbuf, &quad_path(&quad), &prism_raster::geom::Transform::IDENTITY, paper, FillRule::Winding);

    // 胶带：贴纸顶边上的一条窄带，随 `tape_angle_deg` 同步旋转。
    let a = track.tape_angle_deg * std::f32::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let cx = (quad[0][0] + quad[1][0]) * 0.5;
    let cy = (quad[0][1] + quad[1][1]) * 0.5;
    let tw = (quad[1][0] - quad[0][0]).abs() * 0.22;
    let th = 10.0_f32;
    let tape_local = [[-tw, -th], [tw, -th], [tw, th], [-tw, th]];
    let mut tape = [[0.0_f32; 2]; 4];
    for (i, p) in tape_local.iter().enumerate() {
        tape[i] = [cx + p[0] * c - p[1] * s, cy + p[0] * s + p[1] * c];
    }
    let mut tc = track.tape_color;
    tc[3] *= clamp01(env);
    fill_path(fbuf, &quad_path(&tape), &prism_raster::geom::Transform::IDENTITY, tc, FillRule::Winding);

    let [x, y, w, _h] = track.box_rect;
    let mut text_col = [0.72, 0.10, 0.12, clamp01(env)];
    // 便利贴手写批注传统上为红色；纸片色不改文字色（参数正交）。
    text_col[3] = clamp01(env);
    draw_text_left(fbuf, fontset, font, &track.content, track.font_size, text_col, x + w * 0.08, y + track.font_size * 1.8, cache);
}

// ===========================================================================
// N26 / N27 / N28 · 数学组件轨道
// ===========================================================================

/// 尺度可视化（巨数逐位生长 + 对数刻度尺 + 换算链）。
pub fn draw_scale(
    fbuf: &mut Fbuf16F,
    track: &ScaleTrack,
    t: f32,
    env: f32,
    memo: &mut GlyphMemo,
) {
    if env <= 0.0 {
        return;
    }
    let state = scale_ruler::scale_state(track.quantity, track.from, track.to);
    let reveal = progress(t, track.at.as_seconds().unwrap_or(0.0), track.reveal_sec);
    let mut spec = ScaleRulerSpec::new(track.box_rect, track.color, track.number_color, track.font_px);
    for c in [&mut spec.color, &mut spec.number_color] {
        c[3] *= clamp01(env);
    }
    scale_ruler::draw_scale_ruler(fbuf, memo, &spec, &state, reveal);
}

/// 仪表盘（圆盘刻度 + 指针 + 弧段高亮）。
pub fn draw_gauge(fbuf: &mut Fbuf16F, track: &GaugeTrack, env: f32) {
    if env <= 0.0 {
        return;
    }
    let mut spec: GaugeSpec = track.gauge;
    for c in [&mut spec.color, &mut spec.arc_color, &mut spec.needle_color] {
        c[3] *= clamp01(env);
    }
    gauge::draw_gauge(fbuf, &spec);
}

/// 3D 棋盘（状态高亮 + 棋子实例绑定）。
pub fn draw_board(fbuf: &mut Fbuf16F, track: &Board3DTrack, env: f32) {
    if env <= 0.0 {
        return;
    }
    let mut spec: Board3DSpec = track.board.clone();
    for c in spec.palette.iter_mut() {
        c[3] *= clamp01(env);
    }
    board3d::draw_board3d(fbuf, &spec);
}

// ===========================================================================
// N29 · 异质双视口同屏联动
// ===========================================================================

/// 双视口绘制：共享参数值同时注入左侧代码与右侧 3D 机位（同一帧）。
pub fn draw_dual_viewport(
    fbuf: &mut Fbuf16F,
    track: &DualViewportTrack,
    param_value: f64,
    env: f32,
    fontset: &FontSet,
    font: &Font,
    cache: &mut FontSetCache,
) {
    if env <= 0.0 {
        return;
    }
    let v = if param_value.is_finite() { param_value as f32 } else { 0.0 };
    let injected = format!("let {} = {:.2};", track.param_label, v);
    draw_code(fbuf, &track.left, fontset, font, cache, env, Some(&injected));

    // 参数 → 机位：物体位置沿视线推进，与左侧数值文本同帧同源。
    let mut view = track.right.view;
    view.eye.2 -= (v * track.view_scale) as f64;
    view.target.2 -= (v * track.view_scale) as f64;
    draw_scene3d(fbuf, &track.right, Some(&view), env);
}

// ===========================================================================
// F8 · 3D 场景 / 模型导入接出片（新增深度通道 RasterTarget）
// ===========================================================================

/// 程序化占位网格（D2：素材未提供时的诚实占位，立方体 8 顶点 12 三角）。
fn placeholder_mesh() -> MeshReq {
    let v = [
        Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(1.0, 1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0), Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0), Vec3::new(-1.0, 1.0, 1.0),
    ];
    let idx = [
        0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6, 0, 4, 5, 0, 5, 1,
        1, 5, 6, 1, 6, 2, 2, 6, 7, 2, 7, 3, 3, 7, 4, 3, 4, 0,
    ];
    MeshReq { positions: v.to_vec(), indices: idx.to_vec(), ..MeshReq::default() }
}

/// 场景源 → GPU 几何请求（F8 接线：几何 crate 的 glTF/OBJ 导入真实进入出片链）。
pub fn mesh_requests(source: &SceneSource) -> Vec<MeshReq> {
    let meshes: Vec<(Vec<Vec3>, Vec<u32>)> = match source {
        SceneSource::Placeholder => return vec![placeholder_mesh()],
        SceneSource::IcoSphere { subdivisions, radius } => {
            // 程序化多面网格（D2 占位）：真实面/棱/前后遮挡，运镜可辨。
            let (mut verts, indices) = prism_geometry::procedural::icosphere(*subdivisions);
            let r = if radius.is_finite() && *radius > 0.0 { *radius } else { 1.0 };
            for v in verts.iter_mut() {
                *v = *v * r;
            }
            return vec![MeshReq { positions: verts, indices, ..MeshReq::default() }];
        }
        SceneSource::ObjText(text) => obj::parse_obj(text)
            .map(|(ms, _)| ms.into_iter().map(|m| (m.positions, m.indices)).collect())
            .unwrap_or_default(),
        SceneSource::GlbBytes(bytes) => match gltf::read_glb(bytes) {
            Ok((json, bin)) => gltf::parse_gltf(&json, &bin)
                .map(|(ms, _)| ms.into_iter().map(|m| (m.positions, m.indices)).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        SceneSource::GltfJson(json, bin) => gltf::parse_gltf(json, bin)
            .map(|(ms, _)| ms.into_iter().map(|m| (m.positions, m.indices)).collect())
            .unwrap_or_default(),
    };
    meshes
        .into_iter()
        .map(|(positions, indices)| MeshReq { positions, indices, ..MeshReq::default() })
        .collect()
}

/// 几何请求 → 可光栅面片（透视投影 + 深度桶排序）。
pub fn scene_faces(meshes: &[MeshReq], view: &View3DState, base: [f32; 4]) -> Vec<Face> {
    let mut faces = Vec::new();
    let mut id = 0_u32;
    for mesh in meshes {
        for tri in mesh.indices.chunks_exact(3) {
            let p = [mesh.positions[tri[0] as usize], mesh.positions[tri[1] as usize], mesh.positions[tri[2] as usize]];
            let mut pts = Vec::with_capacity(3);
            let mut zsum = 0.0_f64;
            for q in &p {
                let (px, py, zc) = project_perspective((q.x as f64, q.y as f64, q.z as f64), view);
                pts.push((px, py));
                zsum += zc;
            }
            // 背面剔除：屏幕空间有向面积 > 0 才画（稳定全序，不依赖浮点符号偶然）。
            let area = (pts[1].0 - pts[0].0) * (pts[2].1 - pts[0].1)
                - (pts[2].0 - pts[0].0) * (pts[1].1 - pts[0].1);
            if area <= 0.0 {
                continue;
            }
            let zc = zsum / 3.0;
            // 面法线明暗（而非只按深度）：不同朝向的面亮度不同，3D 形体可读。
            let e1 = p[1] - p[0];
            let e2 = p[2] - p[0];
            let n = e1.cross(&e2);
            let nlen = n.length();
            let light = Vec3::new(-0.45, 0.80, -0.40);
            let llen = light.length();
            let shade = if nlen > 1e-6 && llen > 1e-6 {
                let lambert = (n / nlen).dot(&(light / llen)).max(0.0);
                (0.30 + 0.70 * lambert).clamp(0.30, 1.0)
            } else {
                0.55
            };
            faces.push(Face {
                points: pts,
                depth_bucket: depth_bucket(zc),
                face_id: id,
                sub_id: 0,
                color: [base[0] * shade, base[1] * shade, base[2] * shade, base[3]],
            });
            id += 1;
        }
    }
    faces
}

/// 逐三角形扫描线光栅 + 深度测试（真实使用 `RasterTarget` 的深度通道）。
fn raster_face(target: &mut RasterTarget, face: &Face) {
    if face.points.len() < 3 {
        return;
    }
    let [a, b, c] = [face.points[0], face.points[1], face.points[2]];
    let min_x = a.0.min(b.0).min(c.0).floor() as i32;
    let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
    let min_y = a.1.min(b.1).min(c.1).floor() as i32;
    let max_y = a.1.max(b.1).max(c.1).ceil() as i32;
    let denom = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
    if denom.abs() < 1e-9 {
        return;
    }
    // 深度用相机空间 z 的线性插值（small triangle 近似，确定性足够）。
    let z = face.depth_bucket as f32 / 1e4;
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
            let w0 = ((b.1 - c.1) * (x - c.0) + (c.0 - b.0) * (y - c.1)) / denom;
            let w1 = ((c.1 - a.1) * (x - c.0) + (a.0 - c.0) * (y - c.1)) / denom;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            if target.depth_test_and_set(px, py, z) {
                let src = face.color;
                let a = src[3].clamp(0.0, 1.0);
                let dst = target.color.get(px as u32, py as u32);
                let out = [
                    src[0] * a + dst[0] * (1.0 - a),
                    src[1] * a + dst[1] * (1.0 - a),
                    src[2] * a + dst[2] * (1.0 - a),
                    1.0,
                ];
                target.color.set(px as u32, py as u32, out);
            }
        }
    }
}

/// 面片棱线（深度感知）：只在**该面真正可见**的像素上落笔，
/// 被更近面遮挡的边不画——所以深度通道的遮挡效果在画面上可验证。
fn raster_edges(target: &mut RasterTarget, face: &Face, color: [f32; 4]) {
    if face.points.len() < 3 {
        return;
    }
    let z = face.depth_bucket as f32 / 1e4;
    let n = face.points.len();
    for i in 0..n {
        let a = face.points[i];
        let b = face.points[(i + 1) % n];
        let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as usize).max(1);
        for s in 0..=steps {
            let u = s as f32 / steps as f32;
            let px = (a.0 + (b.0 - a.0) * u).round() as i32;
            let py = (a.1 + (b.1 - a.1) * u).round() as i32;
            let d = target.depth_at(px, py);
            // 深度近似相等 = 本面可见；更近的遮挡面在此处有更小的 d。
            if d.is_finite() && (d - z).abs() <= 0.02 {
                target.color.set(px as u32, py as u32, color);
            }
        }
    }
}

/// 绘制 3D 场景（F8）：解析 → MeshReq → 面片 → 深度光栅 → 与 2D 帧合成。
pub fn draw_scene3d(
    fbuf: &mut Fbuf16F,
    track: &Scene3DTrack,
    view_override: Option<&View3DState>,
    env: f32,
) {
    if env <= 0.0 {
        return;
    }
    let meshes = mesh_requests(&track.source);
    if meshes.is_empty() {
        return;
    }
    let view = view_override.unwrap_or(&track.view);
    let faces = scene_faces(&meshes, view, track.base_color);
    let mut target = RasterTarget::new(fbuf.width, fbuf.height);
    // 远→近 painter 序 + 深度测试双保险（同深度按 face_id 稳定 tie-break）。
    let mut order: Vec<usize> = (0..faces.len()).collect();
    order.sort_by_key(|&i| (-faces[i].depth_bucket, faces[i].face_id));
    for &i in &order {
        raster_face(&mut target, &faces[i]);
    }
    // 棱线后画（远→近同序，深度感知，被遮挡的边不落笔）。
    let edge = [
        track.base_color[0] * 0.22,
        track.base_color[1] * 0.22,
        track.base_color[2] * 0.26,
        0.85,
    ];
    for &i in &order {
        raster_edges(&mut target, &faces[i], edge);
    }
    // 合成回 2D 帧（src-over，alpha 由调用方 env 控制）。
    let [x, y, w, h] = track.box_rect;
    for py in (y as i32).max(0)..((y + h) as i32).min(fbuf.height as i32) {
        for px in (x as i32).max(0)..((x + w) as i32).min(fbuf.width as i32) {
            let src = target.color.get(px as u32, py as u32);
            if src[3] <= 0.0 {
                continue;
            }
            let dst = fbuf.get(px as u32, py as u32);
            let a = src[3] * clamp01(env);
            fbuf.set(px as u32, py as u32, [
                src[0] * a + dst[0] * (1.0 - a),
                src[1] * a + dst[1] * (1.0 - a),
                src[2] * a + dst[2] * (1.0 - a),
                dst[3],
            ]);
        }
    }
}

// ===========================================================================
// F9 · 相机预设接出片
// ===========================================================================

/// 相机眼位（纯函数；验收锚点：Dolly→Truck 同一时刻 eye 向量逐位不同）。
///
/// 返回 `[f32;3]`；无预设时返回 `[0,0,0]`（旧轨行为不变）。
pub fn camera_eye_at(track: &crate::spec::CameraFxTrack, t: f32) -> [f32; 3] {
    let pose = if let Some(m) = track.camera_move {
        Some(m.pose(t))
    } else {
        track.dolly_zoom.map(|d| d.pose(t))
    };
    pose.map_or([0.0; 3], |p| [p.eye.x, p.eye.y, p.eye.z])
}

// ===========================================================================
// F10 · 粒子系统接出片（含 N23 拖尾）
// ===========================================================================

/// 发射器参数 → `prism-particles::Emitter`（纯装配）。
fn to_emitter(p: &EmitterParams) -> Emitter {
    Emitter {
        seed: p.seed,
        origin: Vec3::new(p.origin[0], p.origin[1], p.origin[2]),
        radius: p.radius.max(0.0),
        rate: p.rate.max(0.0),
        speed: p.speed.max(0.0),
        speed_jitter: p.speed_jitter,
        lifetime: p.lifetime.max(0.0),
        lifetime_jitter: 0.2,
        size: p.size.max(0.0),
        size_jitter: 0.2,
        gravity: Vec3::new(p.gravity[0], p.gravity[1], p.gravity[2]),
    }
}

/// 力场参数 → `ForceSet`（复用 B7 力场族，不造新力场）。
pub fn to_force_set(f: &ParticleForce) -> ForceSet {
    let mut set = ForceSet::new();
    match *f {
        ParticleForce::None => {}
        ParticleForce::Constant { accel } => {
            set.add(Gravity { g: Vec3::new(accel[0], accel[1], accel[2]) });
        }
        ParticleForce::Attractor { center, strength } => {
            set.add(Attractor {
                center: Vec3::new(center[0], center[1], center[2]),
                strength,
                eps: 0.25,
            });
        }
    }
    set
}

/// 构造粒子模拟（帧循环外建一次，逐帧 `step()`；同种子两遍逐位一致）。
pub fn make_sim(track: &ParticleFieldTrack, dt: f32) -> ParticleSim {
    ParticleSim::new(
        to_emitter(&track.emitter),
        to_force_set(&track.force),
        dt.max(1e-6),
        track.capacity.max(1),
    )
}

/// world → 屏幕（粒子视口固定 [-2,2] 视野，确定性线性映射）。
#[inline]
fn world_to_screen(pos: &Vec3, box_rect: [f32; 4]) -> [f32; 2] {
    let [x, y, w, h] = box_rect;
    [x + (pos.x + 2.0) * 0.25 * w, y + (2.0 - pos.y) * 0.25 * h]
}

/// 绘制粒子场 + 发射器内置拖尾（N23 + F10）。返回存活粒子数。
pub fn draw_particles(
    fbuf: &mut Fbuf16F,
    track: &ParticleFieldTrack,
    sim: &ParticleSim,
    env: f32,
) -> usize {
    if env <= 0.0 {
        return 0;
    }
    let views = sim.views();
    if views.is_empty() {
        return 0;
    }
    let scale = track.box_rect[2] * 0.25;
    let mut c = track.color;
    c[3] *= clamp01(env);
    let mut trail_c = c;
    trail_c[3] *= 0.55;
    for v in &views {
        let head = world_to_screen(&v.position, track.box_rect);
        let vel = [v.velocity.x * scale, -v.velocity.y * scale];
        let seg = trail_segment(head, vel, track.trail_sec);
        draw_line(
            fbuf,
            Point::new(seg[0][0], seg[0][1]),
            Point::new(seg[1][0], seg[1][1]),
            v.size.max(0.6),
            trail_c,
        );
        let r = v.size.max(0.8) * 0.5;
        fill_rect(fbuf, head[0] - r, head[1] - r, r * 2.0, r * 2.0, c);
    }
    views.len()
}

// ===========================================================================
// F11 · 生成艺术接出片
// ===========================================================================

/// 生成算法 → 路径集合（纯函数；换算法路径集合必不同）。
///
/// 输出统一为 `Vec<Vec<[f32;2]>>`（设备像素），复用 `Track::Path` 的光栅核心。
pub fn gen_paths(track: &GenArtTrack) -> Vec<Vec<[f32; 2]>> {
    let w = track.box_rect[2].max(1.0) as u32;
    let h = track.box_rect[3].max(1.0) as u32;
    let out = match track.algorithm {
        GenAlgorithm::FlowField => prism_genart::generators::FlowField {
            seed: track.seed, ..Default::default()
        }.generate(w, h),
        GenAlgorithm::DifferentialGrowth => prism_genart::generators::DifferentialGrowth {
            seed: track.seed, ..Default::default()
        }.generate(w, h),
        GenAlgorithm::CellularAutomata => prism_genart::generators::CellularAutomata {
            seed: track.seed, ..Default::default()
        }.generate(w, h),
        GenAlgorithm::Voronoi => prism_genart::generators::VoronoiArt {
            seed: track.seed, ..Default::default()
        }.generate(w, h),
        // 分形生成器不接种子（解析迭代）；其余五算法由 seed 派生随机基元。
        GenAlgorithm::Fractal => prism_genart::generators::FractalMandelbrot {
            ..Default::default()
        }.generate(w, h),
        GenAlgorithm::NoiseModulation => prism_genart::generators::NoiseModulation {
            seed: track.seed, ..Default::default()
        }.generate(w, h),
    };
    let [ox, oy, _w, _h] = track.box_rect;
    // 治本：统一走 GeneratorOutput::paths()——纯 coverage 型算法也有等值线，
    // 六算法无一产出空路径集（F11 空镜根因）。
    out.paths()
        .into_iter()
        .map(|line| line.into_iter().map(|p| [p.x + ox, p.y + oy]).collect())
        .filter(|line: &Vec<[f32; 2]>| line.len() >= 2)
        .collect()
}

/// 绘制生成艺术（现场生成路径；单帧 / 测试入口）。
pub fn draw_genart(fbuf: &mut Fbuf16F, track: &GenArtTrack, t: f32, env: f32) -> usize {
    if env <= 0.0 {
        return 0;
    }
    let paths = gen_paths(track);
    draw_genart_cached(fbuf, track, t, env, &paths)
}

/// 绘制预生成路径（出片帧循环用）：生成场是 (算法, seed, 画幅) 的纯函数，
/// draw-on 只控制绘制进度，故可跨帧复用同一路径集合——确定性不变、吞吐大增。
pub fn draw_genart_cached(
    fbuf: &mut Fbuf16F,
    track: &GenArtTrack,
    t: f32,
    env: f32,
    paths: &[Vec<[f32; 2]>],
) -> usize {
    if env <= 0.0 {
        return 0;
    }
    let at = track.at.as_seconds().unwrap_or(0.0);
    let p = progress(t, at, track.draw_sec);
    let mut c = track.color;
    c[3] *= clamp01(env);
    for (pi, path) in paths.iter().enumerate() {
        if path.len() < 2 {
            continue;
        }
        // 逐路径顺序显影：前 floor(p·n) 条全绘，第 floor(p·n) 条按段进度。
        let ratio = p * paths.len() as f32;
        let full = ratio.floor() as usize;
        if pi > full {
            continue;
        }
        let frac = if pi < full { 1.0 } else { ratio - full as f32 };
        let segs = ((path.len() - 1) as f32 * clamp01(frac)).floor() as usize;
        for pair in path.windows(2).take(segs) {
            draw_line(fbuf, Point::new(pair[0][0], pair[0][1]), Point::new(pair[1][0], pair[1][1]), 1.5, c);
        }
    }
    paths.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::CameraFxTrack;
    use prism_anim::{CameraMove, CameraPose, EasingKind};
    use prism_mathviz::components::scale_ruler::{scale_state, UnitKind};

    fn trail() -> TrailTrack {
        TrailTrack {
            origin: [100.0, 100.0], rays: 8, spread_deg: 360.0, trail_sec: 0.5,
            speed: 100.0, seed: 7, color: [1.0; 4], at: 0.0.into(), in_sec: 0.0,
        }
    }

    #[test]
    fn n23_trail_length_follows_parameter() {
        let a = trail();
        let mut b = trail();
        b.trail_sec = 1.5;
        let sa = trail_segments(&a, 1.0)[0];
        let sb = trail_segments(&b, 1.0)[0];
        let la = ((sa[0][0] - sa[1][0]).powi(2) + (sa[0][1] - sa[1][1]).powi(2)).sqrt();
        let lb = ((sb[0][0] - sb[1][0]).powi(2) + (sb[0][1] - sb[1][1]).powi(2)).sqrt();
        assert!(lb > la);
        assert_eq!(trail_segments(&a, 1.0), trail_segments(&a, 1.0));
    }

    #[test]
    fn n24_code_palette_is_orthogonal_to_tokens() {
        use prism_code::{count_kind, layout, LexOptions};
        let lo = layout("let x = 1;", &LexOptions::default());
        assert_eq!(count_kind(&lo, TokenKind::Keyword), 1);
        // 配色表只影响 token_color 输出：换关键字色必变，类别不变。
        let mut p = SyntaxPalette::default();
        let c0 = token_color(&p, TokenKind::Keyword);
        p.keyword = [0.0, 1.0, 0.0, 1.0];
        assert_ne!(c0, token_color(&p, TokenKind::Keyword));
        assert_eq!(count_kind(&lo, TokenKind::Keyword), 1);
    }

    #[test]
    fn n25_custom_font_changes_glyph_origin() {
        let spec = CustomFontSpec { label: "hand", bytes: FONT_REGULAR, path: None };
        let set = custom_font_set(&spec);
        let g = set.resolve_glyph('A').unwrap();
        assert_eq!(g.origin, prism_text::GlyphOrigin::Chain(0));
    }

    #[test]
    fn n26_scale_unit_changes_state() {
        let m = scale_state(1.0, UnitKind::Meter, UnitKind::Meter);
        let ly = scale_state(1.0, UnitKind::Meter, UnitKind::LightYear);
        assert_ne!(m.digits, ly.digits);
        assert_ne!(m.tick_count, ly.tick_count);
    }

    #[test]
    fn n27_gauge_angle_and_threshold_move_pixels() {
        assert_ne!(gauge::needle_tip(50.0, 50.0, 20.0, 0.0), gauge::needle_tip(50.0, 50.0, 20.0, 60.0));
        assert!(gauge::arc_points(50.0, 50.0, 20.0, 0.8).len() > gauge::arc_points(50.0, 50.0, 20.0, 0.2).len());
    }

    #[test]
    fn f9_dolly_and_truck_have_different_eye() {
        let from = CameraPose::new(Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, 0.0), 50.0);
        let base = CameraFxTrack {
            rotation_deg: 0.0, pivot: None, follow: None, shake: 0.0, seed: 0,
            at: 0.0.into(), in_sec: 0.0, camera_move: None, dolly_zoom: None,
        };
        let mut dolly = base.clone();
        dolly.camera_move = Some(CameraMove::Dolly {
            from, dir: Vec3::new(0.0, 0.0, -1.0), distance: 2.0, duration: 4.0,
            easing: EasingKind::Linear,
        });
        let mut truck = base;
        truck.camera_move = Some(CameraMove::Truck {
            from, right: Vec3::new(1.0, 0.0, 0.0), distance: 2.0, duration: 4.0,
            easing: EasingKind::Linear,
        });
        assert_ne!(camera_eye_at(&dolly, 2.0), camera_eye_at(&truck, 2.0));
    }

    #[test]
    fn f11_every_generator_yields_nonempty_paths_and_change_is_visible() {
        // 关系断言（不设审美阈值）：六算法每个都必须产出路径；换算法路径不同；
        // 同算法两跑逐点一致。空路径集会让 FlowField ≠ Voronoi 也通过，
        // 故「非空」必须显式断言（QA 空镜根因）。
        let algorithms = [
            GenAlgorithm::FlowField, GenAlgorithm::DifferentialGrowth,
            GenAlgorithm::CellularAutomata, GenAlgorithm::Voronoi,
            GenAlgorithm::Fractal, GenAlgorithm::NoiseModulation,
        ];
        let mut all: Vec<Vec<Vec<[f32; 2]>>> = Vec::with_capacity(algorithms.len());
        for algorithm in algorithms {
            let track = GenArtTrack {
                algorithm: algorithm.clone(), seed: 3,
                box_rect: [0.0, 0.0, 32.0, 24.0],
                color: [1.0; 4], draw_sec: 0.0, at: 0.0.into(),
            };
            let paths = gen_paths(&track);
            assert!(!paths.is_empty(), "{algorithm:?} 输出路径集不得为空");
            assert_eq!(paths, gen_paths(&track), "{algorithm:?} 同参两跑须逐点一致");
            all.push(paths);
        }
        assert_ne!(all[0], all[3], "FlowField→Voronoi 路径集合必须不同");
    }
}
