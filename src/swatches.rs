use crate::{
    config::{Config, dimensions, rgb},
    paint::Painting,
    script::Program,
};
use anyhow::Result;
use font8x8::{BASIC_FONTS, UnicodeFonts};
use image::{Rgb, RgbImage, imageops};

fn label(out: &mut RgbImage, x: u32, y: u32, text: &str) {
    for (i, c) in text.chars().enumerate() {
        let Some(glyph) = BASIC_FONTS.get(c) else {
            continue;
        };
        for (row, bits) in glyph.into_iter().enumerate() {
            for bit in 0..8 {
                if bits & (1 << bit) != 0 {
                    out.put_pixel(x + bit + i as u32 * 8, y + row as u32, Rgb([235, 222, 197]));
                }
            }
        }
    }
}

pub fn sheet(mut c: Config) -> Result<RgbImage> {
    let n = c.palette.len() as u32;
    let margin = 24;
    let col = 40;
    let left = margin + 112;
    let top = 82;
    let samples = top + col * n + 64;
    let row_height = |width: f32| ((width * 1.5) as u32).max(64);
    let brush_width = c.brushes.values().map(|b| b.width as u32).max().unwrap();
    let strip_width = (brush_width * 2).clamp(250, 720);
    let width = (left + n * col + margin + 176).max(left + 3 * strip_width + margin);
    let cell_width = (width - left - margin - 176) / n;
    let height = samples + c.brushes.values().map(|b| row_height(b.width)).sum::<u32>() + margin;
    dimensions(width, height)?;
    let mut out = RgbImage::from_pixel(width, height, Rgb([29, 27, 36]));
    label(
        &mut out,
        margin,
        24,
        "NIGHTHAWK    /    01    PIGMENTS    +    EQUAL PART MIXTURES",
    );
    let colors = c
        .palette
        .values()
        .map(|s| rgb(s))
        .collect::<Result<Vec<_>>>()?;
    for (i, name) in c.palette.keys().enumerate() {
        let y = top + i as u32 * col;
        label(
            &mut out,
            margin,
            y + 14,
            &format!("{:02} {:.10}", i + 1, name),
        );
        label(
            &mut out,
            left + i as u32 * cell_width + cell_width / 2 - 8,
            top - 20,
            &format!("{:02}", i + 1),
        );
        let pure = width - margin - 152;
        for dy in 1..col - 1 {
            for dx in 0..72 {
                out.put_pixel(pure + dx, y + dy, Rgb(colors[i]));
            }
        }
        label(&mut out, pure + 86, y + 14, &c.palette[name]);
        for (j, color) in colors.iter().enumerate() {
            let shade = mixbox::lerp(&colors[i], color, 0.5);
            let x = left + j as u32 * cell_width;
            let gap = if i == j { 4 } else { 1 };
            for dy in gap..col - gap {
                for dx in gap..cell_width - gap {
                    out.put_pixel(x + dx, y + dy, Rgb(shade));
                }
            }
        }
    }
    label(&mut out, margin, samples - 35, "02   BRUSHES");
    let w = (width - left - margin) / 3;
    for (i, title) in ["PRESSURE   0.1 - 1.0", "LOAD   0.24", "WET CROSSING"]
        .iter()
        .enumerate()
    {
        label(&mut out, left + i as u32 * w, samples - 35, title);
    }

    c.canvas.width = w - 6;
    c.canvas.wrap = false;
    let brightness = |color: [u8; 3]| color.into_iter().map(u32::from).sum::<u32>();
    let ground = brightness(rgb(&c.canvas.ground)?);
    let mut pigments: Vec<_> = c.palette.keys().zip(colors).collect();
    pigments.sort_by_key(|(_, color)| brightness(*color).abs_diff(ground));
    let under = pigments[0].0;
    let top_color = pigments[pigments.len() - 1].0;
    let mut start = samples;
    for (name, b) in &c.brushes {
        let row = row_height(b.width);
        let y = (row - 6) / 2;
        c.canvas.height = row - 6;
        label(&mut out, margin, start + y, &format!("{name:.13}"));
        let start_x = (b.width * 0.30).max(10.) as u32;
        let end = w - start_x - 6;
        let crossing = format!("stroke {} 0 -> {} {row}", w / 3, w / 2);
        let strips = [
            format!("load {top_color} 1\nstroke {start_x} {y} 0.1 -> {end} {y} 1"),
            format!("load {top_color} 0.24\nstroke {start_x} {y} -> {end} {y}"),
            format!(
                "load {under} 1\n{crossing}\nload {top_color} 0.65\nstroke {start_x} {y} -> {end} {y}"
            ),
        ];
        for (j, script) in strips.iter().enumerate() {
            let p = Program::parse(&c, &format!("brush {name}\n{script}"))?;
            let strip = Painting::<0>::render(&c, &p, 1., None).albedo();
            imageops::replace(&mut out, &strip, (left + j as u32 * w).into(), start.into());
        }
        start += row;
    }
    Ok(out)
}
