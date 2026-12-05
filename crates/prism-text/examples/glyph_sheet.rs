//! 字形放大检查板（开发期自证：把关键符号按 200px 画出来亲眼看形状对不对）。
//!
//! 用法：`cargo run --release -p prism-text --example glyph_sheet -- ζ η ∞ ∑ ∫ ∏`
//! 输出 `/tmp/v33_preview/glyphs.png`。

use prism_text::raster::render_glyph;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let chars: Vec<char> = if args.is_empty() {
        "ζη∞∑∫∏απ".chars().collect()
    } else {
        args.concat().chars().collect()
    };
    let px = 200.0_f32;
    let cell_w = 260usize;
    let cell_h = 300usize;
    let w = cell_w * chars.len();
    let h = cell_h;
    let mut rgba = vec![0u8; w * h * 4];
    // 深色背景（与成片背景接近），便于看白色字形。
    for i in 0..(w * h) {
        rgba[i * 4] = 10;
        rgba[i * 4 + 1] = 18;
        rgba[i * 4 + 2] = 34;
        rgba[i * 4 + 3] = 255;
    }
    let font = prism_text::font_regular();
    for (idx, ch) in chars.iter().enumerate() {
        let gid = match font.glyph_index(*ch) {
            Some(g) => g,
            None => match prism_text::math_symbols::fallback_gid(*ch) {
                Some(g) => g,
                None => {
                    eprintln!("跳过 {ch}：既无字体字形也无合成字形");
                    continue;
                }
            },
        };
        let bmp = render_glyph(&font, gid, px);
        if bmp.is_empty() {
            eprintln!("跳过 {ch}：位图为空");
            continue;
        }
        // 细胞中心 + 基线放在 cell_h*0.78 处
        let wi = w as i32;
        let hi = h as i32;
        let ox = (idx * cell_w) as i32 + (cell_w / 2) as i32 + bmp.left;
        let oy = (cell_h as f32 * 0.78) as i32 + bmp.top;
        for yy in 0..bmp.height as i32 {
            for xx in 0..bmp.width as i32 {
                let a = bmp.alpha[(yy * bmp.width as i32 + xx) as usize] as f32 / 255.0;
                let px_x = ox + xx;
                let px_y = oy + yy;
                if px_x < 0 || px_y < 0 || px_x >= wi || px_y >= hi {
                    continue;
                }
                let o = ((px_y as usize) * w + px_x as usize) * 4;
                for c in 0..3 {
                    let bg = rgba[o + c] as f32;
                    let fg = [232.0, 240.0, 255.0][c];
                    rgba[o + c] = (bg + (fg - bg) * a).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        // 基线（红色细线）与细胞分隔线（暗灰），帮助判断上下伸
        let base_y = (cell_h as f32 * 0.78) as usize;
        for xx in (idx * cell_w + 10)..(idx * cell_w + cell_w - 10) {
            let o = (base_y * w + xx) * 4;
            rgba[o] = 120;
            rgba[o + 1] = 40;
            rgba[o + 2] = 40;
        }
        for yy in 20..(cell_h - 20) {
            let o = (yy * w + idx * cell_w) * 4;
            rgba[o] = 40;
            rgba[o + 1] = 44;
            rgba[o + 2] = 52;
        }
        println!(
            "{ch}: gid={gid} w={} h={} left={} top={}",
            bmp.width, bmp.height, bmp.left, bmp.top
        );
    }
    std::fs::create_dir_all("/tmp/v33_preview").ok();
    let png = prism_io::encode_png_view(&rgba, w as u32, h as u32);
    std::fs::write("/tmp/v33_preview/glyphs.png", &png).expect("写 glyphs.png 失败");
    println!("已写出 /tmp/v33_preview/glyphs.png（{w}×{h}）");
}
