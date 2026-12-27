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

fn dim(p: &RgbImage) -> bool {
    let mut light: Vec<u8> = p.pixels().map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8).collect();
    light.sort_unstable();
    light.get(light.len() * 85 / 100).is_some_and(|v| *v < 90)
}

struct Look {
    clear: bool,
    whole: bool,
    drawn: bool,
    dim: bool,
    lettered: bool,
    tone: Option<[u8; 3]>,
}

fn judge(full: &RgbaImage) -> Look {
    let k = (LONG as f64 / full.width().max(full.height()) as f64).min(1.0);
    let small = imageops::resize(full, ((full.width() as f64 * k) as u32).max(1), ((full.height() as f64 * k) as u32).max(1), imageops::FilterType::Triangle);
    let through = small.pixels().filter(|p| p[3] < 16).count() as f64 / (small.width() * small.height()) as f64;
    let clear = through >= 0.08;
    let solid = |i: &RgbaImage| RgbaImage::from_fn(i.width(), i.height(), |x, y| { let p = i.get_pixel(x, y); let on = |v: u8| ((v as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8; image::Rgba([on(p[0]), on(p[1]), on(p[2]), 255]) });
    let seen = image::DynamicImage::ImageRgba8(solid(&small)).to_rgb8();
    let k = kind(&seen);
    let made = k.drawn >= 0.13 && k.edges >= 0.004 || k.calm >= 0.86;
    let lettered = !made && crate::place::map(&solid(full)).texts().iter().any(|(s, sure)| *sure > 0.4 && s.w >= 0.15);
    let whole = made || lettered;
    let drawn = k.drawn >= 0.23 && k.edges >= 0.004;
    let tone = clear.then(|| {
        let (sum, n) = small.pixels().filter(|p| p[3] > 200).fold(([0u64; 3], 0u64), |(s, n), p| ([s[0] + p[0] as u64, s[1] + p[1] as u64, s[2] + p[2] as u64], n + 1));
        sum.map(|v| (v / n.max(1)) as u8)
    });
    Look { clear, whole, drawn, dim: !clear && dim(&seen), lettered, tone }
}

pub fn of(file: &Path) -> Value {
    let Ok(i) = image::open(file) else { return json!({}) };
    let look = judge(&i.to_rgba8());
    let mut out = json!({});
    for (name, is) in [("clear", look.clear), ("whole", look.whole), ("drawn", look.drawn), ("dim", look.dim), ("lettered", look.lettered)] {
        if is {
            out[name] = json!(true);
        }
    }
    if let Some([r, g, b]) = look.tone {
        out["tone"] = json!(format!("#{r:02x}{g:02x}{b:02x}"));
    }
    out
}

fn most(of: &[[u8; 3]]) -> [u8; 3] {
    let mut bins: std::collections::HashMap<[u8; 3], usize> = Default::default();
    let bin = |c: &[u8; 3]| c.map(|v| ((v as u16 + 8) / 16) as u8);
    of.iter().for_each(|c| *bins.entry(bin(c)).or_default() += 1);
    let Some((top, _)) = bins.into_iter().max_by_key(|(b, n)| (*n, *b)) else { return [0; 3] };
    let held: Vec<[u8; 3]> = of.iter().filter(|c| bin(c) == top).copied().collect();
    [0, 1, 2].map(|i| { let mut v: Vec<u8> = held.iter().map(|c| c[i]).collect(); v.sort_unstable(); v[v.len() / 2] })
}

fn flat_sign(full: &RgbaImage) -> bool {
    let (w, h) = full.dimensions();
    let k = (320.0 / w.max(h) as f64).min(1.0);
    let small = imageops::resize(full, ((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1), imageops::FilterType::Triangle);
    let p = RgbImage::from_fn(small.width(), small.height(), |x, y| { let p = small.get_pixel(x, y).0; let on = |v: u8| ((v as u32 * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8; image::Rgb([on(p[0]), on(p[1]), on(p[2])]) });
    let (w, h) = p.dimensions();
    if w < 8 || h < 8 || (w as f64) < h as f64 * 0.8 {
        return false;
    }
    let all: Vec<[u8; 3]> = p.pixels().map(|p| p.0).collect();
    let ground = most(&all);
    let part = |n: usize| n as f64 / all.len() as f64;
    let steps = p.rows().map(|r| r.map(|p| p.0).collect::<Vec<_>>().windows(2).filter(|c| far(c[0], c[1]) > 40).count()).sum::<usize>();
    let ink = all.iter().filter(|c| far(**c, ground) > 24).count();
    if part(all.iter().filter(|c| far(**c, ground) <= 6).count()) < 0.45 || part(steps) < 0.016 || part(ink) < 0.03 {
        return false;
    }
    let mut core: Vec<[u8; 3]> = (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| (x, y))).filter_map(|(x, y)| {
        let c = p.get_pixel(x, y).0;
        let round: u32 = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().map(|n| far(c, p.get_pixel(n.0, n.1).0) as u32).sum();
        (far(c, ground) > 24 && round < 200).then_some(c)
    }).collect();
    let mut even = 0;
    for _ in 0..3 {
        if core.len() < 20 {
            break;
        }
        let c = most(&core);
        let before = core.len();
        core.retain(|x| far(*x, c) > 9);
        even += before - core.len();
    }
    even as f64 >= 0.75 * ink as f64
}

pub fn sign(file: &Path) -> bool {
    image::open(file).is_ok_and(|i| flat_sign(&i.to_rgba8()))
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
        let plain = judge(&photo(640, 400));
        assert!(!plain.clear && !plain.whole && !plain.drawn && !plain.dim && !plain.lettered && plain.tone.is_none());
        let mut drawing = photo(640, 400);
        for (x, y, p) in drawing.enumerate_pixels_mut() {
            *p = if (x / 40 + y / 40) % 2 == 0 { Rgba([20, 30, 90, 255]) } else { Rgba([250, 200, 40, 255]) };
        }
        let look = judge(&drawing);
        assert!(look.whole && look.drawn && !look.lettered);
    }

    #[test]
    fn a_dark_photo_is_dim_also_with_one_small_light() {
        let mut night = photo(640, 400);
        for (x, y, p) in night.enumerate_pixels_mut() {
            *p = if x < 60 && y < 60 { Rgba([250, 240, 220, 255]) } else { Rgba([p[0] / 4, p[1] / 4, p[2] / 4, 255]) };
        }
        assert!(judge(&night).dim);
    }

    #[test]
    fn a_logo_is_a_flat_sign_and_a_thing_on_white_is_not() {
        let logo = RgbaImage::from_fn(732, 348, |x, y| if (40..200).contains(&y) && (240..500).contains(&x) && (x as i32 - 370).abs() < 60 + y as i32 / 2 { Rgba([214, 8, 20, 255]) } else if (230..320).contains(&y) && (20..710).contains(&x) && x % 60 < 34 { Rgba([12, 12, 12, 255]) } else { Rgba([255, 255, 255, 255]) });
        assert!(flat_sign(&logo));
        let thing = RgbaImage::from_fn(732, 348, |x, y| {
            let (dx, dy) = ((x as f64 - 366.0) / 150.0, (y as f64 - 174.0) / 130.0);
            let deep = 1.0 - dx * dx - dy * dy;
            if deep > 0.0 { let v = 60.0 + 150.0 * deep.sqrt() + if x % 24 < 3 { 45.0 } else { 0.0 }; Rgba([v as u8, (v * 0.7) as u8, (v * 0.4) as u8, 255]) } else { Rgba([255, 255, 255, 255]) }
        });
        assert!(!flat_sign(&thing));
        assert!(!flat_sign(&photo(732, 348)));
    }

    #[test]
    fn a_cut_out_is_clear_and_tells_its_colour() {
        let i = RgbaImage::from_fn(300, 200, |x, _| if x < 150 { Rgba([200, 40, 40, 255]) } else { Rgba([0, 0, 0, 0]) });
        let look = judge(&i);
        assert!(look.clear);
        let t = look.tone.unwrap();
        assert!(t[0] > 190 && t[1] < 50, "{t:?}");
    }
}
