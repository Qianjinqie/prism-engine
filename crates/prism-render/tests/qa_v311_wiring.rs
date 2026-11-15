//! V3.1.1 缺陷修复验收（持续追加）：DSL 声明 → 编译产物 → 出片像素的端到端断言。
//!
//! 本文件只走**公开产品链路**：`compile_v2` → `prism_render::render_movie`
//! → `Deliverable.frames` 像素。不接受「只断言编译通过 / 节点数变多」这类
//! 弱断言——每一条都要求「改了 DSL，出片像素必须跟着变」。
//!
//! # 已收口项
//! - 多场景时间线文字层错位（用户定性主攻方向）。
//!
//! # 待追加项（后续轮次）
//! - 多球（各自球心 / 半径 / 材质）、多灯（灯型 / 方向 / 颜色 / 强度 + NEE）、
//!   新几何（box / plane / paraboloid / mesh）、六项附加能力、亮度量化。

use prism_dsl::compile_v2;
use prism_gpu::{CpuRefBackend, Framebuffer};
use prism_render::render_movie;

/// 帧缓冲里取哪一半的像素。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// 全幅。
    All,
    /// 左半（场景 1 的文字位置）。
    Left,
    /// 右半（场景 2 的文字位置）。
    Right,
}

/// 统计一帧中的「白色文字像素」数。
///
/// `CpuRefBackend` 的纯背景是深蓝黑（约 10/13/20），文字缺省纯白 255，
/// 故 `>200` 只捕获文字，不误计背景（与 `movie.rs` 既有文字测试同判据）。
/// alpha 恒 255，不参与判据。
fn lit(fb: &Framebuffer, width: u32, side: Side) -> usize {
    let w: usize = width.max(1) as usize;
    fb.pixels
        .chunks_exact(4)
        .enumerate()
        .filter(|(i, px)| {
            let x: usize = i % w;
            let in_side: bool = match side {
                Side::All => true,
                Side::Left => x < w / 2,
                Side::Right => x >= w / 2,
            };
            in_side && (px[0] > 200 || px[1] > 200 || px[2] > 200)
        })
        .count()
}

/// 两场景各 1 秒、无过渡、8 fps ⇒ 起点 [0, 1)，共 16 帧。
///
/// 两个场景写**同一条淡入曲线**，只把文字水平位置错开（左半 / 右半），
/// 于是「哪半边亮」直接标识当前是哪一个场景的文字，可判串场；
/// 「逐帧亮像素数是否相等」直接判相位是否对齐。
///
/// `second_first` 是场景 2 的首个 opacity 关键帧值，用于「改 DSL 参数 →
/// 像素跟着变」的敏感性对拍。
fn multi_scene_text_src(second_first: &str) -> String {
    let mut s: String = String::new();
    s.push_str("// prism-dsl 1\n");
    s.push_str("movie \"m\" { duration 2s fps 8 resolution 96x54 }\n");
    s.push_str("scene \"s1\" {\n");
    s.push_str("  duration 1s\n");
    s.push_str(
        "  layer text \"t1\" { content \"X\" x 0 y 0 size 24 color #ffffff \
         opacity { key 0s 0 linear key 0.5s 1 linear } }\n",
    );
    s.push_str("}\n");
    s.push_str("scene \"s2\" {\n");
    s.push_str("  duration 1s\n");
    s.push_str("  layer text \"t2\" { content \"X\" x 48 y 0 size 24 color #ffffff opacity { key 0s ");
    s.push_str(second_first);
    s.push_str(" linear key 0.5s 1 linear } }\n");
    s.push_str("}\n");
    s
}

/// 主断言：多场景文字层不错位、不串场、相位对齐、同输入同输出。
///
/// # 修复前为什么会失败
///
/// `movie.rs` 文字合成原先拿**全局**影片时间 `t` 与**全局**帧号 `frame`
/// 采样 DSL 通道；而 `prism-dsl/src/codegen.rs:638-659` 的 `build_track`
/// 把 `key 0s` 建成「本场景局部 t=0」。场景 2 起点 1s，其首帧全局
/// `t=1.0s` 采样淡入通道时早已越过 0.5s 末关键帧 ⇒ opacity 恒为 1，
/// 文字一上来就全亮，淡入相位被整体平移 1 秒，并串到场景 1 的时间段。
#[test]
fn v311_multi_scene_text_phase_aligned_and_no_crosstalk() {
    let compile = compile_v2(&multi_scene_text_src("0"))
        .expect("多场景 + 文字层 DSL 应编译成功");

    // 时间线本身先钉死：两个场景、起点 [0, 1)、16 帧。
    assert_eq!(compile.scenes.len(), 2, "应是两个场景");
    assert!((compile.scenes[0].start - 0.0).abs() < 1e-6, "场景 1 起点 0s");
    assert!((compile.scenes[1].start - 1.0).abs() < 1e-6, "场景 2 起点 1s");
    assert_eq!(compile.fps, 8, "movie.fps 应生效");
    assert!((compile.duration - 2.0).abs() < 1e-6, "总时长 2s");

    // 前提证据：证明下面的断言不是「碰巧通过」的空断言。
    // 场景 2 的 opacity 通道在时间轴 0 处是 0（全透明）、在 1.0s 处是 1
    // （全不透明）。修复前文字合成用全局 t=1.0s 采样 ⇒ 场景 2 首帧必然
    // 全亮；因此「首帧亮像素 == 0」这条断言确实能钉死错位。
    let ch = compile
        .channels
        .iter()
        .find(|c| c.name == "s2/t2.opacity")
        .expect("场景 2 的 opacity 字段级通道应登记");
    assert!((ch.channel.sample(0.0) - 0.0).abs() < 1e-6, "局部起点应全透明");
    assert!((ch.channel.sample(1.0) - 1.0).abs() < 1e-6, "全局 t=1.0s 采样会全亮");

    let mut device = CpuRefBackend;
    let d = render_movie(&compile, &mut device).expect("多场景影片应可渲染");
    assert_eq!(d.frame_count(), 16, "2s × 8fps = 16 帧");

    // ① 不错位：两个场景的首帧都应是各自淡入曲线的起点（全透明）。
    assert_eq!(lit(&d.frames[0], d.width, Side::All), 0, "场景 1 首帧淡入起点应无文字");
    assert_eq!(
        lit(&d.frames[8], d.width, Side::All),
        0,
        "场景 2 首帧必须重新从淡入起点开始（修复前会用全局 t=1.0s 采样而全亮）"
    );

    // ② 相位对齐：两场景声明了同样的淡入曲线 ⇒ 逐帧文字像素数必须一致。
    let mut seq1: Vec<usize> = Vec::with_capacity(8);
    let mut seq2: Vec<usize> = Vec::with_capacity(8);
    for k in 0..8usize {
        seq1.push(lit(&d.frames[k], d.width, Side::All));
        seq2.push(lit(&d.frames[8 + k], d.width, Side::All));
    }
    assert_eq!(seq1, seq2, "两个场景的淡入逐帧相位必须一致，不得错位");
    assert!(seq1[0] == 0, "首帧全透明");
    assert!(seq1[4] > 0, "场景 1 中段（局部 0.5s）应出现文字");
    assert!(seq2[4] > 0, "场景 2 中段（局部 0.5s）应出现文字");
    assert!(seq1[4] >= seq1[1], "淡入应单调不减");

    // ③ 不串场：场景 1 区间右半恒无文字，场景 2 区间左半恒无文字。
    for k in 0..8usize {
        assert_eq!(
            lit(&d.frames[k], d.width, Side::Right),
            0,
            "场景 1 第 {k} 帧不得出现场景 2 的文字（右半）"
        );
        assert_eq!(
            lit(&d.frames[8 + k], d.width, Side::Left),
            0,
            "场景 2 第 {k} 帧不得出现场景 1 的文字（左半）"
        );
    }

    // ④ 确定性：同一输入必须逐字节同一输出。
    let mut device2 = CpuRefBackend;
    let d2 = render_movie(&compile, &mut device2).expect("重渲染应成功");
    for (a, b) in d.frames.iter().zip(d2.frames.iter()) {
        assert_eq!(a.pixels, b.pixels, "同输入同输出（逐字节）");
    }
}

/// 参数敏感性：只改场景 2 的 opacity 首关键帧，场景 2 首帧像素必须变，
/// 且场景 1 全部 8 帧必须逐字节不变（参数不串场）。
#[test]
fn v311_multi_scene_text_dsl_param_changes_pixels() {
    let a = compile_v2(&multi_scene_text_src("0")).expect("对照 DSL 应编译");
    let b = compile_v2(&multi_scene_text_src("1")).expect("变体 DSL 应编译");
    let mut device = CpuRefBackend;
    let da = render_movie(&a, &mut device).expect("对照影片应可渲染");
    let db = render_movie(&b, &mut device).expect("变体影片应可渲染");

    for k in 0..8usize {
        assert_eq!(
            da.frames[k].pixels, db.frames[k].pixels,
            "场景 1 第 {k} 帧不应受场景 2 的 DSL 参数影响（不串场）"
        );
    }
    assert_eq!(lit(&da.frames[8], da.width, Side::All), 0, "对照：场景 2 首帧全透明");
    assert!(
        lit(&db.frames[8], db.width, Side::All) > 0,
        "把场景 2 的 opacity 首关键帧从 0 改成 1，出片像素必须跟着变"
    );
}

// ===========================================================================
// ① 多球（V3.1.1）：各球独立球心 / 半径 / 材质，DSL 声明必须真实出片
// ===========================================================================

/// 统计「某个主色通道显著占优」的像素数（用于识别红球 / 蓝球）。
///
/// `CpuRefBackend` 是 `albedo × (ambient + color·intensity·(n·l))`：
/// 红球 albedo=(1,0.13,0) ⇒ R 高 G/B 低；蓝球 albedo=(0,0.13,1) ⇒ B 高
/// R/G 低；纯背景深蓝黑三通道都 < 30，不会误计。
fn count_dominant(fb: &Framebuffer, ch: usize) -> usize {
    fb.pixels
        .chunks_exact(4)
        .filter(|px| {
            let v: i32 = px[ch] as i32;
            let a: i32 = px[(ch + 1) % 3] as i32;
            let b: i32 = px[(ch + 2) % 3] as i32;
            v > 100 && v > a + 40 && v > b + 40
        })
        .count()
}

/// 单场景多球影片：第一球固定（左侧红球），第二球由参数给出，空串 = 只有一球。
fn multi_sphere_src(second_sdf: &str) -> String {
    let mut s: String = String::new();
    s.push_str("// prism-dsl 1\n");
    s.push_str("movie \"m\" { duration 1s fps 4 resolution 96x54 }\n");
    s.push_str("scene \"s\" {\n");
    s.push_str("  stage3d {\n");
    s.push_str("    sdf a { kind sphere center -1.2,0,0 radius 0.9 albedo #ff2200 }\n");
    if !second_sdf.is_empty() {
        s.push_str("    ");
        s.push_str(second_sdf);
        s.push('\n');
    }
    s.push_str("  }\n");
    s.push_str("}\n");
    s
}

/// 主断言：多球全部出片；删球 / 改球心 / 改半径 / 改每球材质，像素都跟着变。
///
/// 修复前第二个 `sdf kind sphere` 在 `movie.rs` 装配阶段直接抛 R5013
/// 「已支持子集只允许单球体」，本用例连编译产物都渲染不出来。
#[test]
fn v311_multi_sphere_dsl_changes_pixels() {
    let second: &str = "sdf b { kind sphere center 1.2,0,0 radius 0.9 albedo #0022ff }";
    let two = compile_v2(&multi_sphere_src(second)).expect("多球 DSL 应编译成功");
    let one = compile_v2(&multi_sphere_src("")).expect("单球 DSL 应编译成功");
    assert!(two.scenes[0].node_ids.len() > one.scenes[0].node_ids.len(),
        "第二个 sdf 节点必须真正进入场景消费面，不得 deferred 丢弃");

    let mut dev = CpuRefBackend;
    let d_two = render_movie(&two, &mut dev).expect("多球影片应可渲染");
    let d_one = render_movie(&one, &mut dev).expect("单球影片应可渲染");

    let red_two: usize = count_dominant(&d_two.frames[0], 0);
    let blue_two: usize = count_dominant(&d_two.frames[0], 2);
    assert!(red_two > 0, "第一球（红）应出现在画面");
    assert!(blue_two > 0, "第二球（蓝）必须真实出片，不得被忽略");
    assert_eq!(count_dominant(&d_one.frames[0], 2), 0, "单球对照不应有蓝球像素");
    assert_ne!(d_two.frames[0].pixels, d_one.frames[0].pixels,
        "删掉第二球，出片像素必须跟着变（不是只多一个节点）");

    // 改球心 ⇒ 像素变（证明 center 真的被渲染消费，而非登记后丢掉）。
    let moved = compile_v2(&multi_sphere_src(
        "sdf b { kind sphere center 2.0,0.8,0 radius 0.9 albedo #0022ff }",
    )).expect("改球心应编译");
    let d_moved = render_movie(&moved, &mut dev).expect("改球心影片应可渲染");
    assert_ne!(d_moved.frames[0].pixels, d_two.frames[0].pixels, "改球心，像素必须跟着变");

    // 改半径 ⇒ 蓝球像素数变（每球半径独立生效）。
    let resized = compile_v2(&multi_sphere_src(
        "sdf b { kind sphere center 1.2,0,0 radius 0.4 albedo #0022ff }",
    )).expect("改半径应编译");
    let d_resized = render_movie(&resized, &mut dev).expect("改半径影片应可渲染");
    assert!(count_dominant(&d_resized.frames[0], 2) < blue_two, "半径变小，蓝球像素应减少");
    assert_ne!(d_resized.frames[0].pixels, d_two.frames[0].pixels, "改半径，像素必须跟着变");

    // 改每球材质 ⇒ 蓝球消失、像素变（材质是逐球的，不是全局一份）。
    let recolored = compile_v2(&multi_sphere_src(
        "sdf b { kind sphere center 1.2,0,0 radius 0.9 albedo #00ff00 }",
    )).expect("改每球材质应编译");
    let d_recolored = render_movie(&recolored, &mut dev).expect("改材质影片应可渲染");
    assert_eq!(count_dominant(&d_recolored.frames[0], 2), 0, "改色后不应再有蓝球");
    assert_ne!(d_recolored.frames[0].pixels, d_two.frames[0].pixels, "改每球材质，像素必须跟着变");

    // 确定性：同一输入逐字节同一输出。
    let d_again = render_movie(&two, &mut CpuRefBackend).expect("重渲染应成功");
    assert_eq!(d_two.frames[0].pixels, d_again.frames[0].pixels, "同输入同输出");
}

/// 铁律反向断言：DSL 声明了但引擎不支持的字段 / kind 必须报错，
/// 禁止静默忽略、禁止登记后丢掉（用户翻车根因就是「写了 light 却当没写」）。
#[test]
fn v311_unsupported_sdf_field_or_kind_is_rejected() {
    let bad_field = multi_sphere_src("sdf b { kind sphere radius 1 half_height 2 }");
    let e = compile_v2(&bad_field).expect_err("sphere 上的 half_height 是非法字段，必须报错");
    assert!(e.message.contains("P1002"), "应带 P1002 与建议，实际：{e}");

    let bad_kind = multi_sphere_src("sdf b { kind dodecahedron }");
    let e2 = compile_v2(&bad_kind).expect_err("未实现的 kind 必须报错，不得静默忽略");
    assert!(e2.message.contains("P1002"), "应带 P1002 与建议，实际：{e2}");
}


// ===========================================================================
// ② 多灯（V3.1.1）：方向 / 颜色 / 强度 / 灯型真实参与着色
// ===========================================================================

/// 帧缓冲 FNV-1a 校验和（用来对拍「改 DSL ⇒ 像素变」，比逐像素 assert 更轻）。
fn checksum(fb: &Framebuffer) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in &fb.pixels {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// 亮度均值与 8 段直方图（Rec.709 亮度；⑤ 的量化口径）。
fn brightness_stats(fb: &Framebuffer) -> (f64, [usize; 8]) {
    let mut sum: f64 = 0.0;
    let mut hist: [usize; 8] = [0; 8];
    let mut n: usize = 0;
    for px in fb.pixels.chunks_exact(4) {
        let l: f64 = px[0] as f64 * 0.2126 + px[1] as f64 * 0.7152 + px[2] as f64 * 0.0722;
        sum += l;
        let bin: usize = ((l / 32.0).floor() as usize).min(7);
        hist[bin] += 1;
        n += 1;
    }
    (sum / n.max(1) as f64, hist)
}

/// 单场景多灯影片：固定一个白球，灯声明由参数给出。
fn multi_light_src(lights: &str) -> String {
    format!(
        "// prism-dsl 1\nmovie \"m\" {{ duration 1s fps 2 resolution 96x54 }}\n\
         scene \"s\" {{\n  stage3d {{\n    sdf a {{ kind sphere center 0,0,0 radius 1.4 albedo #ffffff }}\n\
         {lights}  }}\n}}\n",
        lights = lights
    )
}

/// 主断言：多盏灯各自生效、任一参数改动都改出片、灯型不同出片不同、确定性。
///
/// # 修复前为什么会失败
///
/// `movie.rs` 的 CPU 路径硬编码一盏 `#fff4e6 / 3.0` 方向光，且
/// `build_stage3d` 把 light 节点放进 `deferred`（不进 node_ids）。DSL 写几盏
/// 灯、改成什么方向颜色强度，出片逐字节相同。
#[test]
fn v311_multi_light_dsl_changes_pixels() {
    const KEY: &str = "    light key  { direction(1,-1,-0.5)  color #ff0000 intensity 3 }\n";
    const FILL: &str = "    light fill { direction(-1,-1,-0.5) color #0000ff intensity 2 }\n";
    let both: String = format!("{KEY}{FILL}");
    let c = compile_v2(&multi_light_src(&both)).expect("多灯 DSL 应编译成功");
    assert_eq!(c.scenes[0].node_ids.len(), 3, "1 个 sdf + 2 盏灯必须全部进渲染消费面");

    // 前提证据：两盏灯的节点都带 light_kind，且颜色逐盏不同。
    let kinds: usize = c.scenes[0]
        .node_ids
        .iter()
        .filter(|id| c.graph.node(**id).and_then(|n| n.params.get("light_kind")).is_some())
        .count();
    assert_eq!(kinds, 2, "两盏灯都必须登记为可消费的灯节点，不得 deferred 丢弃");

    let mut dev = CpuRefBackend;
    let base = render_movie(&c, &mut dev).expect("多灯影片应可渲染");
    let sig0: u64 = checksum(&base.frames[0]);
    assert!(brightness_stats(&base.frames[0]).0 > 0.0, "多灯场景不应全黑");

    let variants: Vec<(&str, String)> = vec![
        ("改第一盏方向", format!("{}{}", "    light key  { direction(-1,-1,-0.5) color #ff0000 intensity 3 }\n", FILL)),
        ("改第一盏颜色", format!("{}{}", "    light key  { direction(1,-1,-0.5)  color #00ff00 intensity 3 }\n", FILL)),
        ("改第一盏强度", format!("{}{}", "    light key  { direction(1,-1,-0.5)  color #ff0000 intensity 8 }\n", FILL)),
        ("删第二盏", KEY.to_string()),
        ("只改第二盏颜色", format!("{}{}", KEY, "    light fill { direction(-1,-1,-0.5) color #00ff00 intensity 2 }\n")),
        ("只改第二盏强度", format!("{}{}", KEY, "    light fill { direction(-1,-1,-0.5) color #0000ff intensity 9 }\n")),
        ("只改第二盏方向", format!("{}{}", KEY, "    light fill { direction(0,-1,1)       color #0000ff intensity 2 }\n")),
    ];
    for (name, lights) in variants {
        let cc = compile_v2(&multi_light_src(&lights))
            .unwrap_or_else(|e| panic!("{name}：DSL 应编译成功，实际 {e}"));
        let d = render_movie(&cc, &mut dev)
            .unwrap_or_else(|e| panic!("{name}：影片应可渲染，实际 {e}"));
        assert_ne!(checksum(&d.frames[0]), sig0, "{name}：出片像素必须跟着变");
    }

    // 确定性：同一输入逐字节同一输出。
    let again = render_movie(&c, &mut CpuRefBackend).expect("重渲染应成功");
    assert_eq!(base.frames[0].pixels, again.frames[0].pixels, "同输入同输出");
}

/// 四类可用灯型（directional / ambient / sphere / rect）出片互不相同。
#[test]
fn v311_light_kinds_produce_different_frames() {
    let bodies: [(&str, &str); 4] = [
        ("directional", "light l { direction(1,-1,-0.5) color #ffffff intensity 3 }"),
        ("ambient", "light l { kind ambient color #ffffff intensity 1 }"),
        ("sphere", "light l { kind sphere position(0,2,3) radius 2 color #ffffff intensity 3 }"),
        ("rect", "light l { kind rect position(0,2,3) edge_u(2,0,0) edge_v(0,0,2) color #ffffff intensity 3 }"),
    ];
    let mut sigs: Vec<(&str, u64, f64)> = Vec::new();
    for (name, body) in bodies {
        let c = compile_v2(&multi_light_src(&format!("    {body}\n")))
            .unwrap_or_else(|e| panic!("{name} 应编译：{e}"));
        let d = render_movie(&c, &mut CpuRefBackend)
            .unwrap_or_else(|e| panic!("{name} 应可渲染：{e}"));
        sigs.push((name, checksum(&d.frames[0]), brightness_stats(&d.frames[0]).0));
    }
    for i in 0..sigs.len() {
        assert!(sigs[i].2 > 0.0, "{} 灯型不应产出全黑画面", sigs[i].0);
        for j in (i + 1)..sigs.len() {
            assert_ne!(sigs[i].1, sigs[j].1,
                "{} 与 {} 的出片不应相同（灯型必须真实参与着色）", sigs[i].0, sigs[j].0);
        }
    }
}

/// 铁律：DSL 声明了但渲染侧不支持的灯型 / 字段必须在编译期报错。
#[test]
fn v311_unsupported_light_kind_or_field_is_rejected() {
    let cases: [(&str, &str); 4] = [
        ("environment（W2 占位）", "    light l { kind environment }\n"),
        ("未知 kind", "    light l { kind laser }\n"),
        ("ambient 上的 direction", "    light l { kind ambient direction(1,0,0) }\n"),
        ("sphere 缺必填字段", "    light l { kind sphere }\n"),
    ];
    for (name, body) in cases {
        let e = compile_v2(&multi_light_src(body))
            .expect_err(&format!("{name} 必须报错，不得静默忽略"));
        assert!(e.message.contains("[P"), "{name} 应带错误码，实际：{e}");
        assert!(e.message.contains("建议："), "{name} 应给修复建议，实际：{e}");
    }
}

// ===========================================================================
// ③ 新几何（V3.1.1）：box / plane / paraboloid / mesh 能声明、能出片
// ===========================================================================

/// 单场景新几何影片（走 rt 波前路径，声明序即装配序）。
fn new_geo_src(sdfs: &str) -> String {
    format!(
        "// prism-dsl 1\nmovie \"m\" {{ duration 1s fps 2 resolution 64x36 }}\n\
         scene \"s\" {{\n  stage3d {{\n{sdfs}\
             light key {{ direction(1,-1,-0.5) color #ffffff intensity 3 }}\n  }}\n}}\n",
        sdfs = sdfs
    )
}

const BOX: &str = "    sdf b { kind box center 0,0,0 half_extents 1.2,1.2,1.2 albedo #ff3300 }\n";
const PLANE: &str = "    sdf p { kind plane point(0,0,2.5) normal(0,0,-1) half_extent 3 albedo #00ff33 }\n";
const PARAB: &str = "    sdf q { kind paraboloid k 0.5 r_max 2 albedo #0033ff }\n";
const MESH: &str = "    sdf m { kind mesh verts { v { x -1 y 0 z 0 } v { x 1 y 0 z 0 } v { x 0 y 1.5 z 0 } } tris { t { a 0 b 1 c 2 } } }\n";

/// 四类新几何逐类出片，改尺寸 / 位置 / 材质都改像素；组合场景可渲染。
#[test]
fn v311_new_geometry_dsl_changes_pixels() {
    let render = |sdfs: &str| -> (u64, f64, [usize; 8]) {
        let c = compile_v2(&new_geo_src(sdfs))
            .unwrap_or_else(|e| panic!("新几何 DSL 应编译成功，实际：{e}"));
        let d = render_movie(&c, &mut CpuRefBackend)
            .unwrap_or_else(|e| panic!("新几何影片应可渲染，实际：{e}"));
        let (mean, hist) = brightness_stats(&d.frames[0]);
        (checksum(&d.frames[0]), mean, hist)
    };

    for (name, sdf) in [
        ("box", BOX), ("plane", PLANE), ("paraboloid", PARAB), ("mesh", MESH),
    ] {
        let (sig, mean, _) = render(sdf);
        assert!(mean > 0.0, "{name} 不应产出全黑画面");
        assert_ne!(sig, checksum(&render_movie(
            &compile_v2(&new_geo_src("")).expect("空几何对照应编译"),
            &mut CpuRefBackend,
        ).expect("空几何对照应可渲染").frames[0]),
            "{name} 声明后出片必须与「无几何」不同");
    }

    // 改 box 尺寸 / 材质 / 位置 ⇒ 像素变。
    let (box_sig, _, _) = render(BOX);
    let variants: [(&str, &str); 3] = [
        ("改 half_extents", "    sdf b { kind box center 0,0,0 half_extents 0.6,0.6,0.6 albedo #ff3300 }\n"),
        ("改 albedo", "    sdf b { kind box center 0,0,0 half_extents 1.2,1.2,1.2 albedo #00ffff }\n"),
        ("改 center", "    sdf b { kind box center 1,0.5,0 half_extents 1.2,1.2,1.2 albedo #ff3300 }\n"),
    ];
    for (name, sdf) in variants {
        let (sig, _, _) = render(sdf);
        assert_ne!(sig, box_sig, "{name}：出片像素必须跟着变");
    }
    // 改 plane 的 half_extent、paraboloid 的 k、mesh 的顶点 ⇒ 像素变。
    assert_ne!(render(PLANE).0, render(
        "    sdf p { kind plane point(0,0,2.5) normal(0,0,-1) half_extent 1 albedo #00ff33 }\n").0,
        "改 plane.half_extent 像素必须变");
    assert_ne!(render(PARAB).0, render(
        "    sdf q { kind paraboloid k 1.5 r_max 2 albedo #0033ff }\n").0,
        "改 paraboloid.k 像素必须变");
    assert_ne!(render(MESH).0, render(
        "    sdf m { kind mesh verts { v { x -1 y 0 z 0 } v { x 1 y 0 z 0 } v { x 0 y 0.4 z 0 } } tris { t { a 0 b 1 c 2 } } }\n").0,
        "改 mesh 顶点像素必须变");

    // 组合场景：多球 + 多灯 + 四类新几何同时出片（交付要求的综合用例）。
    // 不只要「能出片」：同一场景里改任一球 / 灯 / 几何声明，像素都必须变，
    // 证明三项能力在组合场景里各自真实生效、互不串位、没有被路由吞掉。
    let combo: String = format!(
        "{BOX}{PLANE}{PARAB}{MESH}\
             sdf s1 {{ kind sphere center -2,0,0 radius 0.7 albedo #ff0000 }}\n\
             sdf s2 {{ kind sphere center  2,0,0 radius 0.7 albedo #0000ff }}\n\
             light fill {{ direction(-1,-1,0.5) color #88aaff intensity 2 }}\n"
    );
    let render_combo = |body: &str| -> (u64, f64, [usize; 8]) {
        let c = compile_v2(&new_geo_src(body))
            .unwrap_or_else(|e| panic!("综合 DSL 应编译成功，实际：{e}"));
        let d = render_movie(&c, &mut CpuRefBackend)
            .unwrap_or_else(|e| panic!("综合影片应可渲染，实际：{e}"));
        let (mean, hist) = brightness_stats(&d.frames[0]);
        (checksum(&d.frames[0]), mean, hist)
    };
    let (combo_sig, combo_mean, _) = render_combo(&combo);
    assert!(combo_mean > 1.0, "综合场景应有合理亮度，实测均值 {combo_mean:.3}");
    let variants: [(&str, String); 6] = [
        ("改第一球球心", combo.replace("center -2,0,0", "center -1,0,0")),
        ("改第一球半径", combo.replace("radius 0.7 albedo #ff0000", "radius 0.35 albedo #ff0000")),
        ("改第一球材质", combo.replace("albedo #ff0000", "albedo #00ff00")),
        ("改补光颜色", combo.replace("color #88aaff", "color #ffaa88")),
        ("改补光强度", combo.replace("intensity 2", "intensity 5")),
        ("改 box 尺寸", combo.replace("half_extents 1.2,1.2,1.2", "half_extents 0.5,0.5,0.5")),
    ];
    for (name, body) in &variants {
        let (sig, _, _) = render_combo(body);
        assert_ne!(sig, combo_sig, "综合场景 {name}：出片像素必须跟着变");
    }
    let c = compile_v2(&new_geo_src(&combo)).expect("综合 DSL 应编译成功");
    let d = render_movie(&c, &mut CpuRefBackend).expect("综合影片应可渲染");
    let d2 = render_movie(&c, &mut CpuRefBackend).expect("重渲染应成功");
    assert_eq!(d.frames[0].pixels, d2.frames[0].pixels, "同输入同输出");
}

/// 铁律：新几何上声明了未被该 kind 支持的字段 / 未知 kind 必须报错。
#[test]
fn v311_unsupported_sdf_new_kind_field_is_rejected() {
    let bad_field = new_geo_src("    sdf b { kind box half_extents 1,1,1 radius 2 }\n");
    let e = compile_v2(&bad_field).expect_err("box 上的 radius 是非法字段");
    assert!(e.message.contains("P1002"), "实际：{e}");
    let bad_kind = new_geo_src("    sdf b { kind octahedron }\n");
    let e = compile_v2(&bad_kind).expect_err("未实现的 kind 必须报错");
    assert!(e.message.contains("P1002"), "实际：{e}");
    let bad_mesh = new_geo_src("    sdf m { kind mesh verts { v { x 0 y 0 z 0 } } tris { t { a 0 b 1 c 2 } } }\n");
    let e = compile_v2(&bad_mesh).expect_err("mesh 顶点不足 / 索引越界必须报错");
    assert!(e.message.contains("[P"), "实际：{e}");
}

// ===========================================================================
// ⑤ 亮度：统一 π 口径后的量化（均值 + 8 段直方图），供最终报告取数
// ===========================================================================

/// V3.1.1 ⑤ 亮度量化：改前 / 改后在同一份 DSL 下可复现对照。
///
/// ⑤ 的另一半根因是曝光口径：V3.1 的 `render_curve_frame` 硬编码
/// `radiance = color × 3.0` / `cos_theta_max = 0.9`，与 `translate_scene`
/// 的 `color × intensity × π` / `1.0` 差约 π 倍。V3.1.1 两条路径共用
/// `translate_lights`，口径统一后才有下面可比的改前 / 改后数字。
///
/// 「改前」= 显式声明 V3.1 那盏唯一的缺省主光（`#fff4e6` / 3.0），不带
/// 环境光；「改后」= 不写 `light`，走 `default_lights()`（主光 + 低强度
/// 冷色环境光）。两组除灯集合外逐字相同，因此均值 / 直方图之差只来自
/// 本次修复，不依赖历史日志，也不靠调阈值凑数。
#[test]
fn v311_brightness_quantification() {
    const OLD_KEY: &str =
        "    light key { direction(1,-1,-0.5) color #fff4e6 intensity 3 }\n";

    // ① CPU 参考档：改前（显式旧缺省主光，无环境光）。
    let c_old = compile_v2(&multi_light_src(OLD_KEY)).expect("旧缺省等价场景应编译");
    let d_old = render_movie(&c_old, &mut CpuRefBackend).expect("旧缺省等价影片应可渲染");
    let (cpu_old_mean, cpu_old_hist) = brightness_stats(&d_old.frames[0]);
    println!("[亮度] 改前 CPU 参考档均值 = {cpu_old_mean:.3} / 255，直方图 = {cpu_old_hist:?}");

    // ② CPU 参考档：改后（V3.1.1 缺省灯 = 主光 + 环境光）。
    let c_new = compile_v2(&multi_light_src("")).expect("缺省灯场景应编译");
    let d_new = render_movie(&c_new, &mut CpuRefBackend).expect("缺省灯影片应可渲染");
    let (cpu_new_mean, cpu_new_hist) = brightness_stats(&d_new.frames[0]);
    println!("[亮度] 改后 CPU 参考档均值 = {cpu_new_mean:.3} / 255，直方图 = {cpu_new_hist:?}");

    // ③ rt 波前档：改前（BOX + 显式旧缺省主光，走 translate_lights 的 π 口径）。
    let rt_old_src = format!(
        "// prism-dsl 1\nmovie \"m\" {{ duration 1s fps 2 resolution 64x36 }}\n\
         scene \"s\" {{\n  stage3d {{\n{BODY}{OLD_KEY}  }}\n}}\n",
        BODY = BOX,
        OLD_KEY = OLD_KEY,
    );
    let c3 = compile_v2(&rt_old_src).expect("改前 rt 场景应编译");
    let d3 = render_movie(&c3, &mut CpuRefBackend).expect("改前 rt 影片应可渲染");
    let (rt_old_mean, rt_old_hist) = brightness_stats(&d3.frames[0]);
    println!("[亮度] 改前 rt 波前档均值 = {rt_old_mean:.3} / 255，直方图 = {rt_old_hist:?}");

    // ④ rt 波前档：改后（同几何、不写 light ⇒ 缺省灯含环境光）。
    let rt_new_src = format!(
        "// prism-dsl 1\nmovie \"m\" {{ duration 1s fps 2 resolution 64x36 }}\n\
         scene \"s\" {{\n  stage3d {{\n{BODY}  }}\n}}\n",
        BODY = BOX,
    );
    let c4 = compile_v2(&rt_new_src).expect("改后 rt 场景应编译");
    let d4 = render_movie(&c4, &mut CpuRefBackend).expect("改后 rt 影片应可渲染");
    let (rt_new_mean, rt_new_hist) = brightness_stats(&d4.frames[0]);
    println!("[亮度] 改后 rt 波前档均值 = {rt_new_mean:.3} / 255，直方图 = {rt_new_hist:?}");

    // ⑤ 显式声明灯时不自动补光：用户声明即事实，背景逃逸射线仍为黑。
    let c5 = compile_v2(&new_geo_src(BOX)).expect("显式灯 rt 场景应编译");
    let d5 = render_movie(&c5, &mut CpuRefBackend).expect("显式灯 rt 影片应可渲染");
    let (rt_explicit_mean, rt_explicit_hist) = brightness_stats(&d5.frames[0]);
    println!("[亮度] 显式单灯 rt 波前档（π 口径）均值 = {rt_explicit_mean:.3} / 255，直方图 = {rt_explicit_hist:?}");

    // 强断言：两条路径都必须被环境光真实提亮，不是换统计口径或调阈值。
    assert!(
        cpu_new_mean > cpu_old_mean * 1.03,
        "CPU 缺省路径必须真实提亮（>3%）：改前 {cpu_old_mean:.3} / 改后 {cpu_new_mean:.3}"
    );
    assert!(
        rt_new_mean > rt_old_mean * 2.0,
        "rt 缺省路径必须显著提亮（>2×）：改前 {rt_old_mean:.3} / 改后 {rt_new_mean:.3}"
    );
    assert_eq!(
        rt_new_hist[0], 0,
        "缺省环境光必须让逃逸射线脱离最暗 bin，实测直方图 {rt_new_hist:?}"
    );
    assert!(rt_explicit_mean > 0.0, "显式灯路径不应全黑，实测 {rt_explicit_mean:.3}");
    let dark_before: usize = rt_old_hist[0] + rt_old_hist[1];
    let dark_after: usize = rt_new_hist[0] + rt_new_hist[1];
    assert!(
        dark_after < dark_before,
        "环境光必须把最暗两档的像素抬走：改前 {dark_before} / 改后 {dark_after}"
    );
    let total_cpu: usize = cpu_new_hist.iter().sum();
    assert!(cpu_new_hist[0] < total_cpu, "CPU 档不应全帧落在最暗 bin");
    // 同输入同输出：提亮不能引入随机漂移。
    let c_again = compile_v2(&multi_light_src("")).expect("缺省灯场景应编译");
    let d_again = render_movie(&c_again, &mut CpuRefBackend).expect("缺省灯影片应可渲染");
    assert_eq!(
        checksum(&d_new.frames[0]),
        checksum(&d_again.frames[0]),
        "同一份 DSL 两次渲染必须逐字节一致"
    );
}



// ===========================================================================
// ④ 附加能力（V3.1.1）：材质 / 介质 / 纹理 / 实例 / 毛发 / 位移逐项接通
// ===========================================================================

/// 六项附加能力齐备的基线 DSL（语法同 `examples/t0_media_mesh.prism`）。
fn full_attach_src() -> String {
    concat!(
        "// prism-dsl 1\n",
        "movie \"m\" { duration 1s fps 2 resolution 64x36 }\n",
        "scene \"s\" {\n",
        "  stage3d {\n",
        "    camera c { orbit { center 0,0,0 radius 4.5 } fov 55 }\n",
        "    sdf a { kind sphere center 0,0,0 radius 0.55 }\n",
        "    material hero { albedo #4f7fd0 roughness 0.4 metalness 0.1 }\n",
        "    light key { direction(0.4,-1,-0.6) color #ffffff intensity 3.2 }\n",
        "  }\n",
        "  texture hatch { kind checker size 8 period 2 }\n",
        "  mesh ground { kind plane size 4 displacement { texture 1 amplitude 0.12 scale 1 levels 3 } }\n",
        "  instance board { geom \"ground\" offset (1.6,0.9,-0.4) }\n",
        "  media fog { min (-2.5,-2.5,-1) max (2.5,0.6,2.5) sigma_t 0.35 albedo 0.85 g 0.2 priority 1 }\n",
        "  hair tuft { count 8 from (-0.8,-0.8,0.6) dir (0,1,0) length 1.8 radius 0.3 spread 1.0 segments 4 }\n",
        "}\n",
    ).to_string()
}

/// 逐项核实六项能力从 DSL 通到出片像素：改任一 DSL 参数，像素必须跟着变。
///
/// # 修复前为什么会失败
///
/// `render_movie` 走 `CpuRefBackend` 时只消费 `req.spheres / curves / lights
/// / aesthetic`，`req.geo.*`（介质 / 网格 / 实例 / 纹理 / 毛发 / 位移）整段
/// 不进求交 ⇒ 无论 DSL 怎么改，出片逐字节相同。V3.1.1 把「声明了附加能力」
/// 纳入能力路由，并让 rt 波前路径复用 `translate_scene` 唯一翻译链。
#[test]
fn v311_attach_capabilities_dsl_changes_pixels() {
    let base_src: String = full_attach_src();
    let base = compile_v2(&base_src).expect("六项能力 DSL 应编译成功");
    let a = &base.scenes[0].attach;
    // ① DSL → attach：六项都真的进了场景描述（不是纸面登记）。
    assert_eq!(a.textures.len(), 1, "纹理块应登记");
    assert_eq!(a.meshes.len(), 1, "网格块应登记");
    assert_eq!(a.instance_geoms.len(), 1, "实例原型应登记");
    assert_eq!(a.instances.len(), 1, "实例应登记");
    assert_eq!(a.media.len(), 1, "介质块应登记");
    assert_eq!(a.strands.len(), 8, "毛发 8 股应登记");
    assert!(a.meshes[0].displacement.is_some(), "位移槽应挂在网格上");
    assert!(base.scenes[0].node_ids.iter().any(|id| base.graph.node(*id)
        .and_then(|n| n.params.get("albedo_r")).is_some()), "材质节点应进消费面");

    let sig = |src: &str| -> u64 {
        let c = compile_v2(src).unwrap_or_else(|e| panic!("变体 DSL 应编译：{e}"));
        let d = render_movie(&c, &mut CpuRefBackend)
            .unwrap_or_else(|e| panic!("变体影片应可渲染：{e}"));
        checksum(&d.frames[0])
    };
    let sig0: u64 = sig(&base_src);

    // ② attach → 出片：每项各改一个 DSL 参数，像素必须跟着变。
    let variants: Vec<(&str, String)> = vec![
        ("材质 albedo/roughness", base_src.replace(
            "albedo #4f7fd0 roughness 0.4", "albedo #d04f7f roughness 0.9")),
        ("介质 sigma_t", base_src.replace("sigma_t 0.35", "sigma_t 1.4")),
        ("介质 g", base_src.replace("g 0.2", "g 0.8")),
        ("纹理 kind/size", base_src.replace(
            "kind checker size 8 period 2", "kind gradient size 4 period 2")),
        ("位移 amplitude", base_src.replace(
            "amplitude 0.12", "amplitude 0.48")),
        ("位移 levels", base_src.replace(
            "scale 1 levels 3", "scale 1 levels 2")),
        ("实例 offset", base_src.replace(
            "offset (1.6,0.9,-0.4)", "offset (-2.0,0.1,0.6)")),
        ("毛发 count", base_src.replace("count 8", "count 3")),
        ("毛发 radius", base_src.replace("radius 0.3", "radius 0.45")),
        ("毛发 dir", base_src.replace("dir (0,1,0)", "dir (1,0,0)")),
    ];
    for (name, src) in &variants {
        assert_ne!(*src, base_src, "{name} 的替换必须真的改变了 DSL 文本");
        assert_ne!(sig(src), sig0, "{name}：改了 DSL 参数，出片像素必须跟着变");
    }

    // ③ 确定性：同一输入逐字节同一输出。
    let c = compile_v2(&base_src).expect("基线应可重编译");
    let d1 = render_movie(&c, &mut CpuRefBackend).expect("基线应可渲染");
    let d2 = render_movie(&c, &mut CpuRefBackend).expect("基线应可重渲染");
    assert_eq!(d1.frames[0].pixels, d2.frames[0].pixels, "同输入同输出");
}
