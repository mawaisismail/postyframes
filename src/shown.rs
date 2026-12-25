use image::{imageops, RgbImage, RgbaImage};
use serde_json::{json, Value};
use std::path::Path;

const LONG: u32 = 640;

struct Kind {
    drawn: f64,
    edges: f64,
    calm: f64,
}

fn far(a: [u8; 3], b: [u8; 3]) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0)
}

fn kind(p: &RgbImage) -> Kind {
    let (w, h) = p.dimensions();
    let (mut hard, mut clean, mut all, mut calm, mut seen) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for (dx, dy) in [(1u32, 0u32), (0, 1)] {
        for y in dy * 5..h.saturating_sub(dy * 5) {
            for x in dx * 5..w.saturating_sub(dx * 5) {
                let at = |k: u32| p.get_pixel(x + dx * k - dx * 5, y + dy * k - dy * 5).0;
                all += 1;
                if far(at(3), at(7)) > 70 {
                    hard += 1;
                    clean += usize::from(far(at(3), at(1)) < 6 && far(at(7), at(9)) < 6);
                }
                if dx == 1 {
                    seen += 1;
                    calm += usize::from(far(at(4), at(6)) < 3);
                }
            }
        }
    }
    Kind { drawn: clean as f64 / hard.max(1) as f64, edges: clean as f64 / all.max(1) as f64, calm: calm as f64 / seen.max(1) as f64 }
}

fn judge(full: &RgbaImage) -> (bool, bool, Option<[u8; 3]>) {
    let k = (LONG as f64 / full.width().max(full.height()) as f64).min(1.0);
    let small = imageops::resize(full, ((full.width() as f64 * k) as u32).max(1), ((full.height() as f64 * k) as u32).max(1), imageops::FilterType::Triangle);
    let through = small.pixels().filter(|p| p[3] < 16).count() as f64 / (small.width() * small.height()) as f64;
    let clear = through >= 0.08;
    let solid = |i: &RgbaImage| RgbaImage::from_fn(i.width(), i.height(), |x, y| { let p = i.get_pixel(x, y); let on = |v: u8| ((v as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8; image::Rgba([on(p[0]), on(p[1]), on(p[2]), 255]) });
    let seen = image::DynamicImage::ImageRgba8(solid(&small)).to_rgb8();
    let k = kind(&seen);
    let lettered = || crate::place::map(&solid(full)).texts().iter().any(|(s, sure)| *sure > 0.4 && s.w >= 0.15);
    let whole = k.drawn >= 0.13 && k.edges >= 0.004 || k.calm >= 0.86 || lettered();
    let tone = clear.then(|| {
        let (sum, n) = small.pixels().filter(|p| p[3] > 200).fold(([0u64; 3], 0u64), |(s, n), p| ([s[0] + p[0] as u64, s[1] + p[1] as u64, s[2] + p[2] as u64], n + 1));
        sum.map(|v| (v / n.max(1)) as u8)
    });
    (clear, whole, tone)
}

pub fn of(file: &Path) -> Value {
    let Ok(i) = image::open(file) else { return json!({}) };
    let (clear, whole, tone) = judge(&i.to_rgba8());
    let mut out = json!({});
    if clear {
        out["clear"] = json!(true);
    }
    if whole {
        out["whole"] = json!(true);
    }
    if let Some([r, g, b]) = tone {
        out["tone"] = json!(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn photo(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| { let v = ((x * 7919 + y * 104729) % 23) as f64 + 90.0 + 70.0 * ((x as f64 / 31.0).sin() + (y as f64 / 43.0).cos()); Rgba([v as u8, (v * 0.9) as u8, (v * 0.7) as u8, 255]) })
    }

    #[test]
    fn a_photo_may_be_cropped_and_a_drawing_stays_whole() {
        assert_eq!(judge(&photo(640, 400)), (false, false, None));
        let mut drawing = photo(640, 400);
        for (x, y, p) in drawing.enumerate_pixels_mut() {
            *p = if (x / 40 + y / 40) % 2 == 0 { Rgba([20, 30, 90, 255]) } else { Rgba([250, 200, 40, 255]) };
        }
        assert!(judge(&drawing).1);
    }

    #[test]
    fn a_cut_out_is_clear_and_tells_its_colour() {
        let i = RgbaImage::from_fn(300, 200, |x, _| if x < 150 { Rgba([200, 40, 40, 255]) } else { Rgba([0, 0, 0, 0]) });
        let (clear, _, tone) = judge(&i);
        assert!(clear);
        let t = tone.unwrap();
        assert!(t[0] > 190 && t[1] < 50, "{t:?}");
    }
}
