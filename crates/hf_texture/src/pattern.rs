use hf_core::ClothPattern;
use tiny_skia::Pixmap;

pub(crate) fn fill(
    atlas: &mut Pixmap,
    primary: [f32; 3],
    secondary: [f32; 3],
    pattern: ClothPattern,
) {
    let width = atlas.width() as usize;
    let primary = primary.map(byte);
    let secondary = secondary.map(byte);
    for (y, row) in atlas.data_mut().chunks_exact_mut(width * 4).enumerate() {
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let weave = if (x + y) % 4 < 2 { 1 } else { -1 };
            let (mix, tone) = match pattern {
                ClothPattern::Solid => (0, 0),
                ClothPattern::Pinstripe => (if x % 37 <= 1 { 164 } else { 0 }, 0),
                ClothPattern::CamoMilitary => {
                    // Three layers of broad, irregular, interlocking cloth patches.
                    let n = 2 * noise(x, y, 89) + noise(x + 93, y + 37, 35);
                    match n {
                        0..=266 => (228, -1),
                        267..=371 => (76, 7),
                        372..=530 => (0, 0),
                        _ => (202, -24),
                    }
                }
                ClothPattern::BatikKorpri => {
                    let (u, v) = ((x % 72) as i32 - 36, (y % 72) as i32 - 36);
                    let (a, b) = (u.abs(), v.abs());
                    let distance = a + b;
                    let diamond = (distance - 29).abs() < 2 || (distance - 34).abs() == 1;
                    let petals = (a * a + (b - 9) * (b - 9) - 36).abs() < 13
                        || ((a - 9) * (a - 9) + b * b - 36).abs() < 13;
                    let dots = a <= 2 && b <= 2 || a >= 33 && b >= 33;
                    (
                        if petals || dots {
                            213
                        } else if diamond {
                            150
                        } else {
                            0
                        },
                        0,
                    )
                }
            };
            for c in 0..3 {
                let color =
                    (i32::from(primary[c]) * (255 - mix) + i32::from(secondary[c]) * mix) / 255;
                pixel[c] = (color + tone + weave).clamp(0, 255) as u8;
            }
            pixel[3] = 255;
        }
    }
}

/// Front seams and pockets occupy the same chart as the procedural bodice.
pub(crate) fn tailoring(atlas: &mut Pixmap, style: &str, color: [f32; 3]) {
    if !matches!(
        style,
        "shirt_short" | "shirt_long" | "tactical_shirt" | "jacket_formal" | "batik_korpri"
    ) {
        return;
    }
    let size = atlas.width() as usize;
    let accent = color.map(byte);
    for (y, row) in atlas.data_mut().chunks_exact_mut(size * 4).enumerate() {
        let v = y as f32 / size as f32;
        if !(0.14..0.49).contains(&v) {
            continue;
        }
        for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let u = x as f32 / size as f32;
            let x = (u - 0.49).abs();
            let placket = x < 0.008 && v > 0.19;
            let collar_length = if style == "jacket_formal" {
                0.155
            } else {
                0.070
            };
            let collar = (0.145..0.145 + collar_length).contains(&v)
                && (x - (0.145 + collar_length - v) * 0.83).abs() < 0.010;
            let pocket = if style == "tactical_shirt" {
                (0.29..0.308).contains(&v)
            } else {
                (0.299..0.308).contains(&v)
            };
            let flap = style != "batik_korpri"
                && style != "jacket_formal"
                && pocket
                && ((u - 0.38).abs() < 0.041 || (u - 0.60).abs() < 0.041);
            let buttons = x < 0.003 && placket && y % 46 < 4;
            let opacity = if buttons {
                0.92
            } else if collar || flap {
                0.63
            } else if placket {
                0.32
            } else {
                0.0
            };
            if opacity > 0.0 {
                for k in 0..3 {
                    pixel[k] = (f32::from(pixel[k]) * (1.0 - opacity)
                        + f32::from(accent[k]) * opacity)
                        .round() as u8;
                }
            }
        }
    }
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn noise(x: usize, y: usize, period: usize) -> i32 {
    let (i, j) = (x / period, y / period);
    let smooth = |part: usize| {
        let t = (part * 256 / period) as i32;
        t * t * (768 - 2 * t) / 65_536
    };
    let (u, v) = (smooth(x % period), smooth(y % period));
    let lerp = |a, b, t| (a * (256 - t) + b * t) / 256;
    lerp(
        lerp(hash(i, j), hash(i + 1, j), u),
        lerp(hash(i, j + 1), hash(i + 1, j + 1), u),
        v,
    )
}

fn hash(x: usize, y: usize) -> i32 {
    let value = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    ((value ^ (value >> 15)).wrapping_mul(0xc2b2_ae3d) >> 24) as i32
}
