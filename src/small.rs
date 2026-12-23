use image::RgbaImage;

fn reach(from: usize, to: usize, i: usize) -> (usize, Vec<f32>) {
    let ratio = from as f32 / to as f32;
    let wide = ratio.max(1.0);
    let mid = (i as f32 + 0.5) * ratio;
    let first = ((mid - wide).floor() as i64).clamp(0, from as i64 - 1);
    let last = ((mid + wide).ceil() as i64).clamp(first + 1, from as i64);
    let mid = mid - 0.5;
    let mut out: Vec<f32> = (first..last).map(|k| (1.0 - ((k as f32 - mid) / wide).abs()).max(0.0)).collect();
    let sum = out.iter().fold(0.0, |s, w| s + w);
    out.iter_mut().for_each(|w| *w /= sum);
    (first as usize, out)
}

pub fn shrink(full: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (fw, fh) = (full.width() as usize, full.height() as usize);
    let across: Vec<(usize, Vec<f32>)> = (0..w as usize).map(|x| reach(fw, w as usize, x)).collect();
    let raw = full.as_raw();
    let mut line = vec![0f32; fw * 4];
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h as usize {
        let (top, down) = reach(fh, h as usize, y);
        line.fill(0.0);
        for (k, part) in down.iter().enumerate() {
            let from = (top + k) * fw * 4;
            line.iter_mut().zip(&raw[from..from + fw * 4]).for_each(|(s, v)| *s += *v as f32 * part);
        }
        for (left, parts) in &across {
            let mut sum = [0f32; 4];
            for (p, part) in line[left * 4..].chunks_exact(4).zip(parts) {
                (0..4).for_each(|i| sum[i] += p[i] * part);
            }
            out.extend(sum.map(|v| v.clamp(0.0, 255.0).round() as u8));
        }
    }
    RgbaImage::from_raw(w, h, out).unwrap_or_else(|| RgbaImage::new(w, h))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_small_picture_is_the_same_as_before() {
        let full = image::RgbaImage::from_fn(377, 611, |x, y| image::Rgba([(x * 7 + y * 3) as u8, (x * y) as u8, (y * 11) as u8, 255]));
        for (w, h) in [(105, 170), (333, 540), (24, 40)] {
            assert_eq!(super::shrink(&full, w, h), image::imageops::resize(&full, w, h, image::imageops::FilterType::Triangle));
        }
    }
}
