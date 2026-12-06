//! V3.4 · 帧末效果链：F1 后处理 / F6 纹理 / F7 调色 / G5 镜头自由度。
//!
//! 这些能力都是「整帧」或「图层合成」级，放在逐轨循环之外：
//! 1. 纹理（F6）：按轨道矩形生成程序化纹理并混合；
//! 2. 调色（F7）：`prism-aesthetic` 的 LiftGammaGain 逐通道；
//! 3. 后处理（F1）：`prism-postfx` 的 Bloom / Vignette / Grain；
//! 4. 镜头（G5）：最后对整帧做旋转 / 跟随 / 震动（震动接 `prism-anim::Wiggle`）。
//!
//! 顺序固定：纹理 → 调色 → 后处理 → 镜头。改任一开关/参数，同一帧像素必变。

use crate::capabilities::blend_pixel;
use crate::render::fade_factor;
use crate::v36;
use crate::spec::{
    BlendMode, CameraFxTrack, GradeTrack, PostFxTrack, TextureBgTrack, TextureKind, Track,
};
use prism_aesthetic::secondary::LiftGammaGain;
use prism_io::Fbuf16F;
use prism_postfx::effects::{bloom::Bloom, grain::Grain, vignette::Vignette};
use prism_render::tile::TileEffect;
use prism_texture::{NoiseTexture, NoiseTextureKind, Paper};

/// F6：程序化纹理叠加。
fn apply_texture(fbuf: &mut Fbuf16F, track: &TextureBgTrack, t: f32, duration: f32) {
    let env = fade_factor(
        t,
        track.at.as_seconds().unwrap_or(0.0),
        track.in_sec,
        0.0,
        None,
        duration,
    );
    if env <= 0.0 { return; }
    let [x, y, w, h] = track.box_rect;
    let tw = w.max(1.0) as u32;
    let th = h.max(1.0) as u32;
    let empty = Fbuf16F::new(tw, th);
    let tex = match &track.kind {
        TextureKind::Paper { fiber, blotch, base } => Paper {
            fiber: *fiber,
            blotch: *blotch,
            seed: track.seed,
            base: *base,
            multiply: false,
            ..Paper::default()
        }.eval_window(&empty),
        TextureKind::Noise { amount } => NoiseTexture {
            kind: NoiseTextureKind::FbmSimplex,
            scale: 0.04,
            octaves: 3,
            seed: track.seed,
            color_a: [0.0, 0.0, 0.0],
            color_b: [*amount, *amount, *amount],
        }.eval_window(&empty),
    };
    let a = track.alpha * env;
    for yy in 0..th {
        for xx in 0..tw {
            let dx = x.floor() as i32 + xx as i32;
            let dy = y.floor() as i32 + yy as i32;
            if dx < 0 || dy < 0 || dx >= fbuf.width as i32 || dy >= fbuf.height as i32 { continue; }
            let mut s = tex.get(xx, yy);
            s[3] *= a;
            let d = fbuf.get(dx as u32, dy as u32);
            fbuf.set(dx as u32, dy as u32, blend_pixel(d, s, BlendMode::Normal));
        }
    }
}

/// F7：逐通道 lift-gamma-gain。
fn apply_grade(fbuf: &mut Fbuf16F, track: &GradeTrack, t: f32, duration: f32) {
    let env = fade_factor(
        t,
        track.at.as_seconds().unwrap_or(0.0),
        track.in_sec,
        0.0,
        None,
        duration,
    );
    if env <= 0.0 { return; }
    let lgg = [
        LiftGammaGain { lift: track.lift[0] * env, gamma: 1.0 + (track.gamma[0] - 1.0) * env, gain: 1.0 + (track.gain[0] - 1.0) * env, gamma_steps: 8 },
        LiftGammaGain { lift: track.lift[1] * env, gamma: 1.0 + (track.gamma[1] - 1.0) * env, gain: 1.0 + (track.gain[1] - 1.0) * env, gamma_steps: 8 },
        LiftGammaGain { lift: track.lift[2] * env, gamma: 1.0 + (track.gamma[2] - 1.0) * env, gain: 1.0 + (track.gain[2] - 1.0) * env, gamma_steps: 8 },
    ];
    for y in 0..fbuf.height {
        for x in 0..fbuf.width {
            let c = fbuf.get(x, y);
            fbuf.set(x, y, [
                lgg[0].apply_scalar(c[0]),
                lgg[1].apply_scalar(c[1]),
                lgg[2].apply_scalar(c[2]),
                c[3],
            ]);
        }
    }
}

/// F1：bloom + 暗角 + 颗粒。
fn apply_postfx(fbuf: &mut Fbuf16F, track: &PostFxTrack, t: f32, duration: f32, fi: u64) {
    let env = fade_factor(
        t,
        track.at.as_seconds().unwrap_or(0.0),
        track.in_sec,
        0.0,
        None,
        duration,
    );
    if env <= 0.0 { return; }
    let mut cur = std::mem::replace(fbuf, Fbuf16F::new(fbuf.width, fbuf.height));
    if track.bloom {
        let fx = Bloom {
            threshold: track.bloom_threshold,
            radius: track.bloom_radius,
            intensity: track.bloom_intensity * env,
        };
        cur = fx.eval_window(&cur);
    }
    if track.vignette {
        let fx = Vignette {
            strength: track.vignette_strength * env,
            inner: track.vignette_inner,
        };
        cur = fx.eval_window(&cur);
    }
    if track.grain {
        let fx = Grain {
            amount: track.grain_amount * env,
            seed: track.grain_seed,
            frame: fi,
        };
        cur = fx.eval_window(&cur);
    }
    *fbuf = cur;
}

/// G5：旋转 / 跟随 / 震动（逆变换采样，避免空洞）。
fn apply_camera(fbuf: &mut Fbuf16F, track: &CameraFxTrack, t: f32, duration: f32) {
    let env = fade_factor(
        t,
        track.at.as_seconds().unwrap_or(0.0),
        track.in_sec,
        0.0,
        None,
        duration,
    );
    if env <= 0.0 { return; }
    let w = fbuf.width as f32;
    let h = fbuf.height as f32;
    let pivot = track.pivot.unwrap_or([w * 0.5, h * 0.5]);
    let angle = track.rotation_deg.to_radians() * env;
    let cos = angle.cos();
    let sin = angle.sin();
    let shake_x = track.shake * env * prism_anim::Wiggle::new(1.0, 3.1, 3, track.seed).sample(t);
    let shake_y = track.shake * env * prism_anim::Wiggle::new(1.0, 2.7, 3, track.seed ^ 0xA5A5).sample(t);
    let follow = track.follow.unwrap_or([w * 0.5, h * 0.5]);
    let shift_x = (w * 0.5 - follow[0]) * env;
    let shift_y = (h * 0.5 - follow[1]) * env;
    // V3.6 · F9：相机预设的 pose(t) 眼位进入画面——x/y 转平移，z 转视距缩放。
    // Dolly（沿视线）与 Truck（沿右轴）在同 t 的眼位向量不同 ⇒ 画面必变。
    let eye = v36::camera_eye_at(track, t);
    let pose_shift_x = eye[0] * h * 0.02 * env;
    let pose_shift_y = eye[1] * h * 0.02 * env;
    let zoom = if eye[2].abs() > 1e-6 {
        (5.0 / (5.0 - eye[2])).clamp(0.5, 2.0)
    } else {
        1.0
    };
    let src = std::mem::replace(fbuf, Fbuf16F::new(fbuf.width, fbuf.height));
    for y in 0..src.height {
        for x in 0..src.width {
            let px = x as f32 + shake_x + shift_x + pose_shift_x;
            let py = y as f32 + shake_y + shift_y + pose_shift_y;
            let sx0 = pivot[0] + (px - pivot[0]) / zoom;
            let sy0 = pivot[1] + (py - pivot[1]) / zoom;
            let dx = sx0 - pivot[0];
            let dy = sy0 - pivot[1];
            let sx = pivot[0] + dx * cos + dy * sin;
            let sy = pivot[1] - dx * sin + dy * cos;
            if sx < 0.0 || sy < 0.0 || sx >= w || sy >= h {
                continue;
            }
            let sxi = (sx.round() as u32).min(src.width - 1);
            let syi = (sy.round() as u32).min(src.height - 1);
            fbuf.set(x, y, src.get(sxi, syi));
        }
    }
}

/// 帧末统一入口：按固定顺序应用全部帧级轨道。
pub fn apply_frame_fx(fbuf: &mut Fbuf16F, tracks: &[Track], t: f32, duration: f32, fi: u64) {
    for tr in tracks {
        if let Track::TextureBg(x) = tr { apply_texture(fbuf, x, t, duration); }
    }
    for tr in tracks {
        if let Track::Grade(x) = tr { apply_grade(fbuf, x, t, duration); }
    }
    for tr in tracks {
        if let Track::PostFx(x) = tr { apply_postfx(fbuf, x, t, duration, fi); }
    }
    for tr in tracks {
        if let Track::CameraFx(x) = tr { apply_camera(fbuf, x, t, duration); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::TimeRef;

    fn base_fbuf() -> Fbuf16F {
        let mut f = Fbuf16F::new(8, 8);
        for y in 0..8 {
            for x in 0..8 {
                f.set(x, y, [0.4, 0.4, 0.4, 1.0]);
            }
        }
        f
    }

    #[test]
    fn bloom_switch_changes_pixels() {
        let mk = |enabled: bool| PostFxTrack {
            bloom: enabled, bloom_threshold: 0.2, bloom_radius: 2, bloom_intensity: 0.5,
            vignette: false, vignette_strength: 0.0, vignette_inner: 0.5,
            grain: false, grain_amount: 0.0, grain_seed: 0,
            at: TimeRef::at(0.0), in_sec: 0.0,
        };
        let mut off = base_fbuf();
        let mut on = base_fbuf();
        apply_postfx(&mut off, &mk(false), 1.0, 2.0, 0);
        apply_postfx(&mut on, &mk(true), 1.0, 2.0, 0);
        assert_ne!(off.get(4, 4), on.get(4, 4), "开关 bloom 同一帧像素必须变");
    }

    #[test]
    fn camera_rotation_changes_pixels() {
        let mk = |deg: f32| CameraFxTrack {
            rotation_deg: deg, pivot: None, follow: None, shake: 0.0, seed: 0,
            at: TimeRef::at(0.0), in_sec: 0.0, camera_move: None, dolly_zoom: None,
        };
        let mut a = base_fbuf();
        let mut b = base_fbuf();
        apply_camera(&mut a, &mk(0.0), 1.0, 2.0);
        apply_camera(&mut b, &mk(30.0), 1.0, 2.0);
        assert_ne!(a.get(0, 0), b.get(0, 0), "改旋转角画面必须变");
    }
}
