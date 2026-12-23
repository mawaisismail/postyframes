use crate::{film, see};
use image::{RgbaImage, imageops};
use std::{collections::VecDeque, path::Path, process::Command};

const HELP: &str = "where needs a picture or a video: postyframes where photo.jpg -o grid.png, or postyframes where clip.mp4 --at 2.5. Then --cell C4, --cell C4-E6 or --cell C4:b3-e6 for exact numbers";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Share {
    fn tell(&self) -> String {
        format!("{:.1}% {:.1}% {:.1}% {:.1}%", self.x * 100.0, self.y * 100.0, self.w * 100.0, self.h * 100.0)
    }

    fn area(&self) -> f64 {
        self.w * self.h
    }

    fn meets(&self, o: &Share) -> f64 {
        ((self.x + self.w).min(o.x + o.w) - self.x.max(o.x)).max(0.0) * ((self.y + self.h).min(o.y + o.h) - self.y.max(o.y)).max(0.0)
    }
}

pub struct Map {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

fn open(file: &str, at: f64) -> Result<RgbaImage, String> {
    let low = file.to_ascii_lowercase();
    if [".mp4", ".mov", ".webm", ".mkv", ".m4v", ".gif"].iter().any(|e| low.ends_with(e)) {
        let out = Command::new("ffmpeg").args(["-v", "error", "-ss", &at.to_string(), "-i"]).arg(file).args(["-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"]).output().map_err(|_| "ffmpeg was not found")?;
        return image::load_from_memory(&out.stdout).map(|i| i.to_rgba8()).map_err(|_| format!("{file} has no picture at {at} s"));
    }
    let data = std::fs::read(Path::new(file)).map_err(|e| format!("can't read {file}: {e}"))?;
    if low.ends_with(".svg") {
        return Err("an SVG has names inside: put it into the film as <svg> and mark its parts by id, like on=\"#lid\"".into());
    }
    let (map, _) = film::pixels(&data).ok_or(format!("{file} is not a PNG, JPEG or WebP picture"))?;
    let raw: Vec<u8> = map.data().iter().flat_map(|p| [p.r, p.g, p.b, 255]).collect();
    RgbaImage::from_raw(map.width() as u32, map.height() as u32, raw).ok_or("the picture could not be opened".into())
}

pub fn map(full: &RgbaImage) -> Map {
    let k = (1080.0 / full.width().max(full.height()) as f64).min(1.0);
    let (w, h) = (((full.width() as f64 * k).round() as u32).max(8), ((full.height() as f64 * k).round() as u32).max(8));
    let small = if k < 1.0 { imageops::resize(full, w, h, imageops::FilterType::Triangle) } else { full.clone() };
    let line = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let px = small.pixels().map(|p| {
        let [r, g, b] = [line(p[0]), line(p[1]), line(p[2])];
        let f = |v: f32| if v > 0.008856 { v.cbrt() } else { 7.787 * v + 16.0 / 116.0 };
        let (x, y, z) = (f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505), f(0.2126 * r + 0.7152 * g + 0.0722 * b), f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089));
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }).collect();
    Map { w: small.width() as usize, h: small.height() as usize, px }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

struct Blob {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    n: usize,
}

fn blobs(w: usize, h: usize, on: &[bool]) -> Vec<(Blob, Vec<usize>)> {
    let mut seen = vec![false; on.len()];
    let mut out = vec![];
    for s in 0..on.len() {
        if !on[s] || seen[s] {
            continue;
        }
        let mut b = Blob { x0: s % w, y0: s / w, x1: s % w, y1: s / w, n: 0 };
        let mut q = VecDeque::from([s]);
        let mut all = vec![];
        seen[s] = true;
        while let Some(i) = q.pop_front() {
            let (x, y) = (i % w, i / w);
            (b.x0, b.x1, b.y0, b.y1, b.n) = (b.x0.min(x), b.x1.max(x), b.y0.min(y), b.y1.max(y), b.n + 1);
            all.push(i);
            for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    let j = ny as usize * w + nx as usize;
                    if on[j] && !seen[j] {
                        seen[j] = true;
                        q.push_back(j);
                    }
                }
            }
        }
        out.push((b, all));
    }
    out
}

impl Map {
    fn share(&self, b: &Blob) -> Share {
        Share { x: b.x0 as f64 / self.w as f64, y: b.y0 as f64 / self.h as f64, w: (b.x1 + 1 - b.x0) as f64 / self.w as f64, h: (b.y1 + 1 - b.y0) as f64 / self.h as f64 }
    }

    fn slope(&self) -> Vec<(f32, f32)> {
        let (w, h) = (self.w, self.h);
        let at = |x: usize, y: usize| self.px[y * w + x];
        let mut out = vec![(0.0, 0.0); w * h];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                out[y * w + x] = (far(at(x - 1, y), at(x + 1, y)), far(at(x, y - 1), at(x, y + 1)));
            }
        }
        out
    }

    pub fn texts(&self) -> Vec<(Share, f64)> {
        let (w, h) = (self.w, self.h);
        let slope = self.slope();
        let mut found: Vec<(Share, f64)> = vec![];
        for reach in [4usize, 9, 18, 34] {
            let on: Vec<bool> = slope.iter().map(|s| s.0 > 22.0 || s.1 > 30.0).collect();
            let mut wide = vec![false; w * h];
            for y in 0..h {
                let mut last: Option<usize> = None;
                for x in 0..w {
                    if on[y * w + x] {
                        if let Some(l) = last.filter(|l| x - l <= reach) {
                            (l..x).for_each(|i| wide[y * w + i] = true);
                        }
                        wide[y * w + x] = true;
                        last = Some(x);
                    }
                }
            }
            for (b, all) in blobs(w, h, &wide) {
                let (bw, bh) = (b.x1 + 1 - b.x0, b.y1 + 1 - b.y0);
                if bh < 6 || bw < bh * 3 / 2 || bh > h / 3 || bh < reach / 2 || bh > reach * 6 || b.n * 100 < bw * bh * 45 {
                    continue;
                }
                let mut turns = 0usize;
                let mut rows = 0usize;
                for y in b.y0 + bh / 4..=b.y0 + bh * 3 / 4 {
                    rows += 1;
                    let mut up = false;
                    for x in b.x0..=b.x1 {
                        let v = slope[y * w + x].0 > 22.0;
                        turns += usize::from(v && !up);
                        up = v;
                    }
                }
                let beat = turns as f64 / rows.max(1) as f64 / (bw as f64 / bh as f64);
                let mut tones: Vec<f32> = all.iter().map(|i| self.px[*i][0]).collect();
                tones.sort_by(f32::total_cmp);
                let (lo, hi) = (tones[tones.len() / 12], tones[tones.len() - 1 - tones.len() / 12]);
                let mid = tones.iter().filter(|v| **v > lo + (hi - lo) * 0.3 && **v < lo + (hi - lo) * 0.7).count() as f64 / tones.len() as f64;
                if hi - lo < 18.0 || !(1.1..=6.5).contains(&beat) {
                    continue;
                }
                let sure = (1.0 - mid * 1.7).clamp(0.0, 1.0) * ((hi - lo) as f64 / 45.0).min(1.0) * (1.0 - ((beat - 2.8).abs() / 4.5).min(0.6)) * (bw as f64 / bh as f64 / 2.5).min(1.0);
                if sure > 0.22 {
                    found.push((self.share(&b), sure));
                }
            }
        }
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out: Vec<(Share, f64)> = vec![];
        for f in found {
            if !out.iter().any(|o| o.0.meets(&f.0) > o.0.area().min(f.0.area()) * 0.4) {
                out.push(f);
            }
        }
        out.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        out
    }

    pub fn plains(&self) -> Vec<(Share, f64, String, f64)> {
        let (w, h) = (self.w, self.h);
        let mut seen = vec![false; w * h];
        let slope = self.slope();
        let mut out = vec![];
        for s in 0..w * h {
            if seen[s] || slope[s].0.max(slope[s].1) > 4.0 {
                continue;
            }
            let base = self.px[s];
            let mut b = Blob { x0: s % w, y0: s / w, x1: s % w, y1: s / w, n: 0 };
            let mut q = VecDeque::from([s]);
            let mut sum = [0.0f64; 3];
            seen[s] = true;
            while let Some(i) = q.pop_front() {
                let (x, y) = (i % w, i / w);
                (b.x0, b.x1, b.y0, b.y1, b.n) = (b.x0.min(x), b.x1.max(x), b.y0.min(y), b.y1.max(y), b.n + 1);
                (0..3).for_each(|c| sum[c] += self.px[i][c] as f64);
                for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        let j = ny as usize * w + nx as usize;
                        if !seen[j] && far(self.px[j], base) < 9.0 && far(self.px[j], self.px[i]) < 4.5 {
                            seen[j] = true;
                            q.push_back(j);
                        }
                    }
                }
            }
            let part = b.n as f64 / (w * h) as f64;
            if part > 0.004 && part / self.share(&b).area().max(1e-9) > 0.55 {
                let mean = sum.map(|v| (v / b.n as f64) as f32);
                let r = self.share(&b);
                out.push((r, part, hex(mean), part / r.area().max(1e-9)));
            }
        }
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.truncate(12);
        out
    }

    pub fn lines(&self) -> Vec<(bool, f64, f64, f64)> {
        let (w, h) = (self.w, self.h);
        let slope = self.slope();
        let mut out: Vec<(bool, f64, f64, f64)> = vec![];
        for level in [true, false] {
            let (n, m) = if level { (h, w) } else { (w, h) };
            let v = |a: usize, b: usize| if level { slope[a * w + b].1 } else { slope[b * w + a].0 };
            for a in 1..n - 1 {
                let mut start = None;
                let mut miss = 0;
                for b in 0..m {
                    let hit = v(a, b) > 9.0 && v(a, b) >= v(a - 1, b) && v(a, b) >= v(a + 1, b);
                    let close = hit || v(a - 1, b).max(v(a, b)).max(v(a + 1, b)) > 9.0;
                    miss = if hit { 0 } else if close { miss } else { miss + 1 };
                    if hit && start.is_none() {
                        start = Some(b);
                    }
                    if (miss > 2 || b == m - 1) && start.is_some() {
                        let (from, to) = (start.unwrap_or(0), b.saturating_sub(miss));
                        if to > from && (to - from) as f64 > m as f64 * 0.14 {
                            let hits = (from..=to).filter(|b| v(a, *b) > 9.0 && v(a, *b) >= v(a - 1, *b) && v(a, *b) >= v(a + 1, *b)).count();
                            if hits * 10 > (to - from) * 7 {
                                out.push((level, (a as f64 + 0.5) / n as f64, from as f64 / m as f64, (to + 1) as f64 / m as f64));
                            }
                        }
                        start = None;
                        miss = 0;
                    }
                }
            }
        }
        out.sort_by(|a, b| (b.3 - b.2).total_cmp(&(a.3 - a.2)));
        let mut kept: Vec<(bool, f64, f64, f64)> = vec![];
        for l in out {
            if !kept.iter().any(|k| k.0 == l.0 && (k.1 - l.1).abs() < 0.012 && l.2 < k.3 && l.3 > k.2) {
                kept.push(l);
            }
        }
        kept.truncate(10);
        kept
    }

    pub fn within(&self, s: Share) -> Option<(Share, f64)> {
        let (x0, y0) = ((s.x * self.w as f64) as usize, (s.y * self.h as f64) as usize);
        let (x1, y1) = ((((s.x + s.w) * self.w as f64).ceil() as usize).min(self.w), (((s.y + s.h) * self.h as f64).ceil() as usize).min(self.h));
        if x1 < x0 + 6 || y1 < y0 + 6 {
            return None;
        }
        let at = |x: usize, y: usize| self.px[y * self.w + x];
        let rim: Vec<[f32; 3]> = (x0..x1).flat_map(|x| [at(x, y0), at(x, y1 - 1)]).chain((y0..y1).flat_map(|y| [at(x0, y), at(x1 - 1, y)])).collect();
        let mid = |c: usize| { let mut v: Vec<f32> = rim.iter().map(|p| p[c]).collect(); v.sort_by(f32::total_cmp); v[v.len() / 2] };
        let ground = [mid(0), mid(1), mid(2)];
        let calm = rim.iter().filter(|p| far(**p, ground) < 12.0).count() as f64 / rim.len() as f64;
        let (w, h) = (x1 - x0, y1 - y0);
        let on: Vec<bool> = (0..w * h).map(|i| far(at(x0 + i % w, y0 + i / w), ground) > 14.0).collect();
        let all = blobs(w, h, &on);
        let most = all.iter().map(|b| b.0.n).max().filter(|n| *n * 200 > w * h)?;
        let b = all.iter().filter(|b| b.0.n * 12 > most).fold(Blob { x0: w, y0: h, x1: 0, y1: 0, n: 0 }, |a, b| Blob { x0: a.x0.min(b.0.x0), y0: a.y0.min(b.0.y0), x1: a.x1.max(b.0.x1), y1: a.y1.max(b.0.y1), n: a.n + b.0.n });
        Some((Share { x: (x0 + b.x0) as f64 / self.w as f64, y: (y0 + b.y0) as f64 / self.h as f64, w: (b.x1 + 1 - b.x0) as f64 / self.w as f64, h: (b.y1 + 1 - b.y0) as f64 / self.h as f64 }, calm))
    }
}

fn hex(lab: [f32; 3]) -> String {
    let y = (lab[0] + 16.0) / 116.0;
    let f = |v: f32| if v * v * v > 0.008856 { v * v * v } else { (v - 16.0 / 116.0) / 7.787 };
    let (x, y, z) = (f(y + lab[1] / 500.0) * 0.9505, f(y), f(y - lab[2] / 200.0) * 1.089);
    let c = [3.2406 * x - 1.5372 * y - 0.4986 * z, -0.9689 * x + 1.8758 * y + 0.0415 * z, 0.0557 * x - 0.204 * y + 1.057 * z];
    format!("#{}", c.map(|v| format!("{:02x}", ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.max(0.0).powf(1.0 / 2.4) - 0.055 }) * 255.0).round().clamp(0.0, 255.0) as u8)).concat())
}

fn grid(w: u32, h: u32) -> (usize, usize) {
    if w >= h { (12, ((12.0 * h as f64 / w as f64).round() as usize).clamp(3, 12)) } else { (((12.0 * w as f64 / h as f64).round() as usize).clamp(3, 12), 12) }
}

fn cell(name: &str, (nx, ny): (usize, usize), base: u8) -> Result<(usize, usize), String> {
    let mut c = name.trim().chars();
    let x = c.next().map(|c| (c.to_ascii_lowercase() as u8).wrapping_sub(base)).filter(|x| (*x as usize) < nx);
    let y = c.as_str().parse::<usize>().ok().filter(|y| (1..=ny).contains(y));
    match (x, y) {
        (Some(x), Some(y)) => Ok((x as usize, y - 1)),
        _ => Err(format!("\"{name}\" is not a cell. They run from {}1 to {}{ny}", 'A', (b'A' + nx as u8 - 1) as char)),
    }
}

pub fn pick(spec: &str, size: (u32, u32)) -> Result<(Share, bool), String> {
    let n = grid(size.0, size.1);
    let (big, fine) = spec.split_once(':').map_or((spec, None), |(a, b)| (a, Some(b)));
    let span = |s: &str, n: (usize, usize)| -> Result<Share, String> {
        let (a, b) = s.split_once('-').unwrap_or((s, s));
        let (a, b) = (cell(a, n, b'a')?, cell(b, n, b'a')?);
        let (x0, y0, x1, y1) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0) + 1, a.1.max(b.1) + 1);
        Ok(Share { x: x0 as f64 / n.0 as f64, y: y0 as f64 / n.1 as f64, w: (x1 - x0) as f64 / n.0 as f64, h: (y1 - y0) as f64 / n.1 as f64 })
    };
    let a = span(big, n)?;
    let Some(f) = fine else { return Ok((a, false)) };
    let b = span(f, (10, 10))?;
    Ok((Share { x: a.x + b.x * a.w, y: a.y + b.y * a.h, w: b.w * a.w, h: b.h * a.h }, true))
}

fn ruled(full: &RgbaImage, view: Share, n: (usize, usize), whole: bool) -> Result<RgbaImage, String> {
    let (w, h) = (full.width() as f64, full.height() as f64);
    let (x, y) = ((view.x * w) as u32, (view.y * h) as u32);
    let crop = imageops::crop_imm(full, x, y, ((view.w * w).round() as u32).clamp(1, full.width() - x), ((view.h * h).round() as u32).clamp(1, full.height() - y)).to_image();
    let k = 1200.0 / crop.width().max(crop.height()) as f64;
    let (pw, ph) = ((crop.width() as f64 * k).round() as u32, (crop.height() as f64 * k).round() as u32);
    let crop = imageops::resize(&crop, pw, ph, if k > 1.0 { imageops::FilterType::CatmullRom } else { imageops::FilterType::Triangle });
    let edge = 40;
    let mut page = RgbaImage::from_pixel((pw + edge * 2).next_multiple_of(2), (ph + edge).next_multiple_of(2), image::Rgba([24, 26, 30, 255]));
    imageops::replace(&mut page, &crop, edge as i64 + 14, edge as i64);
    let (ox, oy) = (edge as f64 + 14.0, edge as f64);
    let (cx, cy) = (pw as f64 / n.0 as f64, ph as f64 / n.1 as f64);
    let mut art = format!("<svg viewBox=\"0 0 {} {}\" style=\"left: 0px; top: 0px; width: {}px; height: {}px\">", page.width(), page.height(), page.width(), page.height());
    let mut tags = String::new();
    let text = |x: f64, y: f64, s: f64, ink: &str, t: &str| format!("<p style=\"left: {x:.0}px; top: {y:.0}px; font-size: {s:.0}px; line-height: 1.2; font-weight: 700; white-space: nowrap; {ink}\">{t}</p>");
    for (color, wide) in [("#000000", 3.0), ("#ffffff", 1.2)] {
        for i in 0..=n.0 {
            let x = ox + cx * i as f64;
            art += &format!("<path d=\"M{x:.1} {oy} V{:.1}\" fill=\"none\" stroke=\"{color}\" stroke-opacity=\"0.6\" stroke-width=\"{wide}\"/>", oy + ph as f64);
        }
        for j in 0..=n.1 {
            let y = oy + cy * j as f64;
            art += &format!("<path d=\"M{ox} {y:.1} H{:.1}\" fill=\"none\" stroke=\"{color}\" stroke-opacity=\"0.6\" stroke-width=\"{wide}\"/>", ox + pw as f64);
        }
    }
    let from = if whole { b'A' } else { b'a' };
    for i in 0..n.0 {
        tags += &text(ox + cx * i as f64 + 2.0, 2.0, 15.0, "color: #ffffff", &format!("{} {:.1}", (from + i as u8) as char, (view.x + view.w * i as f64 / n.0 as f64) * 100.0));
    }
    for j in 0..n.1 {
        tags += &text(2.0, oy + cy * j as f64 + 2.0, 15.0, "color: #ffffff", &format!("{} {:.1}", j + 1, (view.y + view.h * j as f64 / n.1 as f64) * 100.0));
        for i in 0..n.0 {
            tags += &text(ox + cx * i as f64 + 3.0, oy + cy * j as f64 + 3.0, 14.0, "color: #ffffff; background: #000000b0; padding: 0px 3px", &format!("{}{}", (from + i as u8) as char, j + 1));
        }
    }
    see::overlay(&mut page, &(art + "</svg>" + &tags))?;
    Ok(page)
}

pub fn run(args: &[String]) -> Result<bool, String> {
    let get = |k: &str| args.iter().position(|a| a == k).map(|i| args.get(i + 1).cloned().ok_or(format!("{k} needs a value"))).transpose();
    let (at, cell, out) = (get("--at")?, get("--cell")?, get("-o")?.or(get("--out")?));
    let mut skip = false;
    let mut file = None;
    for a in args {
        if skip {
            skip = false;
        } else if ["--at", "--cell", "-o", "--out"].contains(&a.as_str()) {
            skip = true;
        } else if a == "--json" {
        } else if a.starts_with("--") {
            return Err(format!("where does not know {a}. {HELP}"));
        } else {
            file = Some(a.clone());
        }
    }
    let json = args.iter().any(|a| a == "--json");
    let file = file.ok_or(HELP)?;
    let at = at.map_or(Ok(0.0), |t| t.trim_end_matches('s').parse::<f64>()).map_err(|_| "--at needs a time in seconds")?;
    let full = open(&file, at)?;
    let size = (full.width(), full.height());
    let small = map(&full);
    let id = "photo";
    let mut say = String::new();
    crate::film::ours(Path::new(&file));
    let save = |p: RgbaImage, name: &str| crate::film::free(name).and_then(|_| image::DynamicImage::ImageRgba8(p).to_rgb8().save(name).map_err(|e| format!("can't write {name}: {e}")));
    if let Some(c) = cell {
        let (s, fine) = pick(&c, size)?;
        say += &format!("{c}  is  {}  of {file} ({}×{} px): exact\n  use: <mark on=\"#{id} {}\" look=\"ring\"/>\n", s.tell(), size.0, size.1, s.tell());
        let inner = small.within(s);
        if let Some((r, calm)) = inner {
            let how = if calm > 0.9 { "likely: its surroundings are one colour" } else if calm > 0.65 { "possible: its surroundings are uneven" } else { "a guess only: its surroundings are mixed, trust the cells" };
            say += &format!("  what stands out inside it: {}  ({how})\n", r.tell());
        }
        if json {
            println!("{}", serde_json::json!({"cell": c, "share": [s.x, s.y, s.w, s.h], "inside": inner.map(|i| [i.0.x, i.0.y, i.0.w, i.0.h]), "calm": inner.map(|i| i.1)}));
        } else {
            print!("{say}");
        }
        if let Some(o) = out {
            save(ruled(&full, s, (10, 10), false)?, &o)?;
            if !json {
                println!("{o}  this place enlarged with 10×10 finer cells{}", if fine { String::new() } else { format!(": name them with --cell {c}:b3-e6") });
            }
        }
        return Ok(true);
    }
    let (texts, plains, lines) = (small.texts(), small.plains(), small.lines());
    if json {
        println!("{}", serde_json::json!({"width": size.0, "height": size.1,
            "text_like": texts.iter().map(|t| serde_json::json!({"share": [t.0.x, t.0.y, t.0.w, t.0.h], "certainty": word(t.1)})).collect::<Vec<_>>(),
            "one_colour": plains.iter().map(|p| serde_json::json!({"share": [p.0.x, p.0.y, p.0.w, p.0.h], "colour": p.2, "fills": p.3})).collect::<Vec<_>>(),
            "edges": lines.iter().map(|l| serde_json::json!({"level": l.0, "at": l.1, "from": l.2, "to": l.3})).collect::<Vec<_>>()}));
    } else {
        say += &format!("{file}  {}×{} px. Numbers are left, top, width, height in % of the picture, ready for <mark on=\"#{id} 60% 30% 12% 8%\"/>.\n", size.0, size.1);
        say += "Text-like areas (found by their strokes, the words are not read):\n";
        texts.iter().take(14).for_each(|t| say += &format!("  {}  {}\n", t.0.tell(), word(t.1)));
        if texts.is_empty() {
            say += "  none found; faint, slanted or very small writing is missed\n";
        }
        say += "Areas of one colour (measured, exact to about 0.3%):\n";
        plains.iter().for_each(|p| say += &format!("  {}  {}{}\n", p.0.tell(), p.2, if p.3 > 0.9 { ", a full rectangle".into() } else { format!(", covers {:.0}% of that box", p.3 * 100.0) }));
        if plains.is_empty() {
            say += "  none: every part is textured\n";
        }
        say += "Long straight edges (measured, exact to about 0.3%):\n";
        lines.iter().for_each(|l| say += &format!("  {} {:.1}%, from {} {:.1}% to {:.1}%\n", if l.0 { "level at top" } else { "upright at left" }, l.1 * 100.0, if l.0 { "left" } else { "top" }, l.2 * 100.0, l.3 * 100.0));
        if lines.is_empty() {
            say += "  none\n";
        }
        say += "Not measured: what things are, and faces. For those open the grid picture (-o grid.png), read the cell, and ask --cell C4 or --cell C4-E6 for its exact numbers.\n";
        print!("{say}");
    }
    if let Some(o) = out {
        let n = grid(size.0, size.1);
        save(ruled(&full, Share { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, n, true)?, &o)?;
        if !json {
            println!("{o}  the picture with cells A1 to {}{}; the numbers at the edges are %", (b'A' + n.0 as u8 - 1) as char, n.1);
        }
    }
    Ok(true)
}

fn word(sure: f64) -> &'static str {
    if sure > 0.6 { "very likely text" } else if sure > 0.4 { "likely text" } else { "possibly text" }
}
