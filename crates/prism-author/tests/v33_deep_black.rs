//! V3.3 `Background::DeepBlack` 预设回归。
//!
//! 用户裁定：`DarkGlow` 的冷青辉光让背景呈"蓝色科技 PPT"塑料感，需近纯黑。
//! 本文件给四重门禁：
//! 1. 确定性：同 spec 两次渲染逐字节一致；
//! 2. 与 `DarkGlow` 必须不同：同 t 像素哈希不等；
//! 3. **不是蓝色**：背景角落区平均色 `B - R ≤ 0.008` 且 `R+G+B < 0.09`；
//! 4. 反证：把 `DarkGlow` 跑同一条"不是蓝色"断言**必须变红**（B-R 明显超标）。
//!
//! 全部用**纯背景空轨** ClipSpec（无元素）隔离背景本身，避免文字/图形污染采样区。

use prism_author::{render_rgba_frames_each, Background, ClipSpec, Track};

const W: u32 = 1280;
const H: u32 = 720;
/// 背景采样区（左上角无元素角落）。
const RX0: u32 = 20;
const RY0: u32 = 20;
const RX1: u32 = 120;
const RY1: u32 = 80;

/// 纯背景单帧渲染（无任何轨道）。
fn render_bg_frame(bg: Background) -> Vec<u8> {
    let spec = ClipSpec {
        width: W,
        height: H,
        fps: 30,
        duration: 1.0 / 30.0, // 恰好 1 帧
        background: bg,
        jpeg_quality: 90,
        tracks: Vec::<Track>::new(),
    };
    let mut out = Vec::new();
    render_rgba_frames_each(&spec, |f| out = f.to_vec());
    assert_eq!(out.len(), (W * H * 4) as usize, "须产出整帧 RGBA8");
    out
}

/// 采样区 RGB 均值（0..1 域）。
fn region_mean_rgb(frame: &[u8]) -> [f64; 3] {
    let mut sum = [0.0f64; 3];
    let mut n = 0u64;
    for y in RY0..RY1 {
        for x in RX0..RX1 {
            let i = ((y * W + x) * 4) as usize;
            sum[0] += frame[i] as f64 / 255.0;
            sum[1] += frame[i + 1] as f64 / 255.0;
            sum[2] += frame[i + 2] as f64 / 255.0;
            n += 1;
        }
    }
    [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64]
}

/// 帧内容的顺序哈希（用于"两次一致 / 两背景不同"判定；纯 FNV-1a，无外部 crate）。
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[test]
fn deep_black_is_deterministic() {
    let a = render_bg_frame(Background::DeepBlack);
    let b = render_bg_frame(Background::DeepBlack);
    assert_eq!(a, b, "同 spec 两次渲染须逐字节一致");
    assert_eq!(hash_bytes(&a), hash_bytes(&b));
}

#[test]
fn deep_black_differs_from_dark_glow() {
    let deep = render_bg_frame(Background::DeepBlack);
    let glow = render_bg_frame(Background::DarkGlow);
    assert_ne!(
        hash_bytes(&deep),
        hash_bytes(&glow),
        "DeepBlack 与 DarkGlow 同 t 像素必须不同"
    );
}

#[test]
fn deep_black_is_not_blue_and_near_black() {
    let frame = render_bg_frame(Background::DeepBlack);
    let [r, g, b] = region_mean_rgb(&frame);
    let blue_minus_red = b - r;
    let sum = r + g + b;
    eprintln!(
        "[V3.3 DeepBlack] 角落均色 R={r:.5} G={g:.5} B={b:.5}（B-R={blue_minus_red:.5}, R+G+B={sum:.5}）"
    );
    assert!(
        blue_minus_red <= 0.008,
        "背景仍偏蓝：B-R={blue_minus_red:.5} 超过 0.008"
    );
    assert!(sum < 0.09, "背景不够黑：R+G+B={sum:.5} 未低于 0.09");
}

#[test]
fn dark_glow_fails_the_not_blue_assertion() {
    // 反证：同一条"不是蓝色"口径套到 DarkGlow 上必须变红。
    // 用 `catch_unwind` 跑与上一条完全相同的断言，断言其为 Err。
    let frame = render_bg_frame(Background::DarkGlow);
    let [r, g, b] = region_mean_rgb(&frame);
    let blue_minus_red = b - r;
    let sum = r + g + b;
    eprintln!(
        "[V3.3 反证 DarkGlow] 角落均色 R={r:.5} G={g:.5} B={b:.5}（B-R={blue_minus_red:.5}, R+G+B={sum:.5}）"
    );
    let verdict = std::panic::catch_unwind(|| {
        assert!(blue_minus_red <= 0.008, "背景仍偏蓝：B-R={blue_minus_red:.5}");
        assert!(sum < 0.09, "背景不够黑：R+G+B={sum:.5}");
    });
    assert!(
        verdict.is_err(),
        "DarkGlow 跑'不是蓝色'断言必须变红，但实际通过（说明断言无鉴别力）"
    );
    // 额外钉死：DarkGlow 的 B-R 必须明显大于阈值。
    assert!(
        blue_minus_red > 0.02,
        "DarkGlow 的 B-R={blue_minus_red:.5} 应明显 >0.02"
    );
}
