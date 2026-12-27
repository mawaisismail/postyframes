use crate::world::V3;

const N: usize = 8;
type Many = [f32; N];

#[inline(always)]
fn each(f: impl Fn(usize) -> f32) -> Many {
    std::array::from_fn(f)
}

#[inline(always)]
fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77) ^ (z as u32).wrapping_mul(0xC2B2AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^ (h >> 13)
}

#[inline(always)]
fn ease(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline(always)]
fn noise(x: &Many, y: &Many, z: f32) -> Many {
    let k = z.floor();
    let (z, w, k) = (z - k, ease(z - k), k as i32);
    let (mut i, mut j) = ([0i32; N], [0i32; N]);
    let (mut fx, mut fy) = ([0.0f32; N], [0.0f32; N]);
    for n in 0..N {
        let (a, b) = (x[n].floor(), y[n].floor());
        (i[n], j[n]) = (a as i32, b as i32);
        (fx[n], fy[n]) = (x[n] - a, y[n] - b);
    }
    let mut sum = [0.0f32; N];
    for corner in 0..8i32 {
        let (dx, dy, dz) = (corner & 1, corner >> 1 & 1, corner >> 2);
        let (px, py, pz) = (dx as f32, dy as f32, dz as f32);
        let deep = if dz == 0 { 1.0 - w } else { w };
        for n in 0..N {
            let h = hash(i[n] + dx, j[n] + dy, k + dz);
            let lean = |s: u32| (h >> s & 1023) as i32 as f32 * (2.0 / 1023.0) - 1.0;
            let (u, v) = (ease(fx[n]), ease(fy[n]));
            let across = 1.0 - px + u * (2.0 * px - 1.0);
            let along = 1.0 - py + v * (2.0 * py - 1.0);
            sum[n] += (lean(0) * (fx[n] - px) + lean(10) * (fy[n] - py) + lean(20) * (z - pz)) * across * along * deep;
        }
    }
    each(|n| sum[n] * 1.55)
}

#[inline(always)]
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

const COARSE: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct Plume {
    pub half: f32,
    pub deep: f32,
    pub calm: f32,
    pub soft: f32,
    pub tall: f32,
    pub speed: f32,
    pub thick: f32,
    pub seed: f32,
    pub wind: f32,
    pub from: f32,
    pub to: f32,
}

impl Plume {
    pub fn whole(self) -> Plume {
        Plume { from: -STEADY, to: STEADY, ..self }
    }

    pub fn row(&self, h: f32, start: f32, step: f32, t: f32, out: &mut [f32]) {
        let (r, top, foot, v) = (self.half, self.tall, self.deep, self.speed);
        if h < -foot || h > top {
            return;
        }
        let q = h - v * t + self.seed;
        let z = t * 0.20 + self.seed;
        let up = (h / top).clamp(0.0, 1.0);
        let high = h.max(0.0);
        let free = smooth(0.25, 2.6, h - self.calm);
        let open = (high - self.calm).max(0.0);
        let line = if self.calm > 0.0 { 1.0 - smooth(self.calm * 0.7, self.calm + 2.0, h) } else { 0.0 };
        let mist = smooth(1.3, 2.1, r);
        let a = free * (0.35 + 0.22 * open).min(1.3);
        let born = t - high / v;
        let begun = |x: f32| smooth(self.from, self.from + 0.55, x) * (1.0 - smooth(self.to - 0.75, self.to, x));
        if begun(born + 0.3).max(begun(born - 0.3)).max(begun(born)) <= 0.0 {
            return;
        }
        let whole = begun(born) >= 1.0 && begun(born + 0.3) >= 1.0 && begun(born - 0.3) >= 1.0;
        let bend = noise(&[3.7; N], &[q * 0.42; N], z * 0.6)[0];
        let sway = bend * a * 1.1 + bend * 0.6 * line * high.min(1.0) + self.wind * high * high.sqrt() * 0.42;
        let neck = (1.2 / r).min(1.0);
        let w = r * (1.0 - 0.30 * neck * neck * smooth(0.0, 1.6, h)) + (0.34 + 0.08 * mist) * open;
        let pulse = 0.98 + 0.28 * noise(&[91.0; N], &[q * 0.5; N], z)[0];
        let left = 1.0 - up;
        let last = left * (1.1 - 0.1 * left) * (0.62 + 0.5 * smooth(0.0, 0.3, up));
        let fine = 1.0 - smooth(0.25, 0.8, up);
        let cut = 0.20 + 0.16 * up;
        let power = pulse * last * self.thick;
        let (mid, wide) = (sway - start, w + a);
        let first = ((mid - wide) / step).max(0.0) as usize / N * N;
        let end = (((mid + wide) / step + 1.0).max(0.0) as usize).min(out.len());
        if first >= end {
            return;
        }
        let cells = step * COARSE as f32;
        let from = start + first as f32 * step - sway;
        let many = (end - first).div_ceil(COARSE) + 2;
        let (mut ax, mut ay) = ([0.0f32; 512], [0.0f32; 512]);
        let mut k = 0;
        while k < many.min(504) {
            let u: Many = each(|n| (from + (k + n) as f32 * cells) * 0.62);
            let gx = noise(&u.map(|u| u + 11.0), &[q * 0.62; N], z);
            let gy = noise(&u.map(|u| u + 31.0), &[q * 0.62 + 5.0; N], z);
            ax[k..k + N].copy_from_slice(&gx);
            ay[k..k + N].copy_from_slice(&gy);
            k += N;
        }
        for x in (first..end).step_by(N) {
            let at = (x - first) as f32 / COARSE as f32;
            let mut u2 = [0.0f32; N];
            let mut q2 = [0.0f32; N];
            for n in 0..N {
                let g = at + n as f32 / COARSE as f32;
                let i = (x - first + n) / COARSE;
                let p = g - i as f32;
                u2[n] = from + g * cells - a * 0.85 * (ax[i] + (ax[i + 1] - ax[i]) * p);
                q2[n] = q + a * 0.75 * (ay[i] + (ay[i + 1] - ay[i]) * p);
            }
            let reach = a * 0.36;
            if (0..N).all(|n| u2[n].abs() - reach > w) {
                continue;
            }
            let (mut u3, mut q3) = (u2, q2);
            if a > 0.0 {
                let fast = q2.map(|q| q * 1.5);
                let gx = noise(&u2.map(|u| u * 1.5 + 57.0), &fast, z * 1.7);
                let gy = noise(&u2.map(|u| u * 1.5 + 83.0), &fast, z * 1.7);
                u3 = each(|n| u2[n] - a * (0.34 - 0.14 * up) * gx[n]);
                q3 = each(|n| q2[n] + a * (0.30 - 0.12 * up) * gy[n]);
            }
            let edge = each(|n| 1.0 - smooth(0.25, 1.0, (u3[n] / w).abs()));
            if edge.iter().all(|e| *e <= 0.0) {
                continue;
            }
            let veil = noise(&u3.map(|u| u * 1.35), &q3.map(|q| q * 0.66), z);
            let fold = noise(&u3.map(|u| u * 1.35 + 7.0), &q3.map(|q| q * 0.60 + 3.0), z * 1.2);
            let grain = noise(&u3.map(|u| u * 2.7 + 19.0), &q3.map(|q| q * 0.85 + 9.0), z * 1.4);
            for n in 0..N.min(end - x) {
                let fold = 1.0 - (fold[n] * 2.4).abs().min(1.0);
                let thread = 1.0 - (grain[n] * 2.6).abs().min(1.0);
                let body = 0.44 + 0.12 * mist + 0.62 * veil[n] + (0.24 + 0.20 * fine) * (1.0 - 0.6 * mist) * fold * fold + 0.16 * thread * thread * free * fine;
                let torn = smooth(cut - 0.3 * self.soft, cut + 1.0 + 0.5 * self.soft, body * (0.35 + 0.65 * edge[n]) + 0.12 * edge[n]) * (0.92 + 0.55 * grain[n]);
                let torn = torn + (0.62 * edge[n] - torn) * line;
                let u = (start + (x + n) as f32 * step) / r;
                let lip = -foot * (1.0 - u.abs().min(1.0).powi(2)).sqrt();
                let rise = smooth(lip, lip + 0.42 + 0.38 * mist, h);
                let alive = if whole { 1.0 } else { begun(born + 0.3 * veil[n]) };
                out[x + n] = (torn * edge[n].sqrt() * rise * power * alive).clamp(0.0, 0.9);
            }
        }
    }
}

pub const STEADY: f32 = 1e6;

pub struct Air {
    pub size: f32,
    pub strength: f32,
    pub wind: f32,
    pub smoke: bool,
    pub show: (f32, f32),
    pub seed: f32,
}

impl Air {
    pub fn read(c: scraper::ElementRef, order: usize) -> Result<Air, String> {
        let g = |k: &str| c.value().attr(k);
        let part = |k: &str, d: f32, lo: f32, hi: f32, what: &str| {
            g(k).map_or(Ok(d), |v| v.trim().parse::<f32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or_else(|| format!("<steam> {k}=\"{v}\" is {what}")))
        };
        let time = |k: &str, d: f32| g(k).map_or(Ok(d), |v| v.trim().trim_end_matches('s').parse::<f32>().map_err(|_| format!("<steam> {k}=\"{v}\" is a time, like {k}=\"1.5s\"")));
        let smoke = match g("kind").map(str::trim) {
            None | Some("" | "steam") => false,
            Some("smoke") => true,
            Some(v) => return Err(format!("<steam> kind=\"{v}\" is not known. Leave kind out for steam, or write kind=\"smoke\"")),
        };
        Ok(Air {
            size: part("size", 1.0, 0.1, 5.0, "how high it rises, from 0.1 to 5, and 1 is usual")?,
            strength: part("strength", 1.0, 0.0, 1.0, "how thick it is, from 0 to 1")?,
            wind: part("wind", 0.0, -1.0, 1.0, "how far it leans, from -1 (to the left of the picture) to 1 (to the right)")?,
            smoke,
            show: (time("from", -STEADY)?, time("to", STEADY)?),
            seed: 3.1 + part("seed", own(c, order), 0.0, 1e4, "a plain number: another number gives another shape")? * 14.3 % 200.0,
        })
    }

    pub fn name(&self) -> &'static str {
        if self.smoke { "smoke" } else { "steam" }
    }

    pub fn plume(&self, half: f32, deep: f32, small: f32, body: f32, narrow: f32) -> (Plume, f32) {
        let whole = |half: f32, deep: f32, eddy: f32| Plume { half: half / eddy, deep: deep / eddy, calm: 0.0, soft: 0.0, tall: 0.0, speed: 0.0, thick: 0.0, seed: self.seed, wind: self.wind, from: self.show.0, to: self.show.1 };
        if self.smoke && narrow < 1.0 {
            let half = half * narrow;
            let eddy = 1.5 * half;
            return (Plume { calm: 13.0 * self.size, tall: 29.0 * self.size, speed: 8.0, thick: 1.3 * self.strength, ..whole(half, 0.0, eddy) }, eddy);
        }
        let high = if self.smoke { 14.0 } else { 5.5 };
        let eddy = (small * if self.smoke { 1.24 } else { 0.78 }).max(0.8 * body / high).clamp(half * 0.36, half * 2.4);
        let wide = smooth(1.3, 2.1, half / eddy);
        let thin = smooth(1.3, 2.4, eddy / half);
        let (tall, speed, thick) = if self.smoke { (14.0, 2.3, 1.4) } else { (5.5 - 1.4 * wide, 2.4 - 0.85 * wide, 0.92 - 0.2 * wide + 0.6 * thin) };
        (Plume { soft: if self.smoke { 1.0 } else { 0.0 }, tall: tall * self.size, speed, thick: thick * self.strength, ..whole(half, deep, eddy) }, eddy)
    }

    pub fn shade(&self, behind: &Behind, most: f32) -> f32 {
        let tone = self.tone(behind.light(), behind.lit);
        let all = behind.seen.iter().sum::<f32>();
        if all <= 0.0 {
            return behind.differs(&tone, behind.light(), most);
        }
        behind.seen.iter().enumerate().map(|(i, k)| k / all * behind.differs(&tone, i as f32 / 32.0, most)).sum()
    }

    pub fn tone(&self, light: f32, lit: V3) -> Tone {
        let most = lit.iter().copied().fold(1e-3, f32::max);
        let power = 0.3 + 0.7 * (1.1 * most).min(1.0);
        let lit = lit.map(|c| (0.45 + 0.55 * c / most) * power);
        let of = |v: f32| lit.map(|c| c * v);
        if self.smoke {
            let grey = of(130.0 - 36.0 * smooth(0.2, 0.5, light));
            return Tone { edge: grey.map(|c| c + 0.4 * (170.0 * power - c).max(0.0)), core: grey, thick: 1.0 };
        }
        Tone { edge: of(252.0 * (1.0 - 0.2 * smooth(0.88, 0.97, light))), core: of(252.0), thick: 0.62 + 0.33 * smooth(0.35, 0.7, light) }
    }
}

pub struct Behind {
    seen: [f32; 33],
    pub lit: V3,
}

impl Behind {
    pub fn new() -> Behind {
        Behind { seen: [0.0; 33], lit: [1.0; 3] }
    }

    pub fn add(&mut self, px: &[u8], k: f32) {
        let light = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32) / 255.0;
        self.seen[(light * 32.0).round() as usize] += k;
    }

    pub fn light(&self) -> f32 {
        let all = self.seen.iter().sum::<f32>();
        if all > 0.0 { self.seen.iter().enumerate().map(|(i, k)| k * i as f32 / 32.0).sum::<f32>() / all } else { 0.1 }
    }

    fn differs(&self, tone: &Tone, light: f32, most: f32) -> f32 {
        (1..=20).map(|i| most * i as f32 / 20.0).map(|c| { let t = tone.at(c); (0.2126 * t[0] + 0.7152 * t[1] + 0.0722 * t[2] - light * 255.0).abs() * (c * tone.thick).min(1.0) }).fold(0.0, f32::max)
    }
}

pub struct Tone {
    edge: V3,
    core: V3,
    pub thick: f32,
}

impl Tone {
    pub fn at(&self, c: f32) -> V3 {
        let k = smooth(0.15, 0.6, c);
        [0, 1, 2].map(|i| self.edge[i] + (self.core[i] - self.edge[i]) * k)
    }
}

pub fn target<'a>(c: scraper::ElementRef<'a>) -> Option<scraper::ElementRef<'a>> {
    let on = c.value().attr("on")?.trim().trim_start_matches('#');
    let top = c.ancestors().filter_map(scraper::ElementRef::wrap).last()?;
    top.descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().id() == Some(on))
}

fn own(c: scraper::ElementRef, order: usize) -> f32 {
    let g = |e: &scraper::ElementRef, k: &str| e.value().attr(k).unwrap_or("").trim().to_string();
    let thing = target(c).map_or(String::new(), |e| format!("{} {} {}", e.value().name(), g(&e, "pos"), e.descendants().count()));
    (crate::film::hash(format!("{} {} {order} {thing}", g(&c, "on"), g(&c, "at")).as_bytes()) % 1000) as f32
}

pub struct Seat {
    pub eye: V3,
    pub fwd: V3,
    pub up: V3,
    pub right: V3,
    pub f: f32,
    pub aspect: f32,
    pub mid: V3,
    pub eddy: f32,
}

pub struct Cover {
    pub w: usize,
    pub h: usize,
    pub step: usize,
    pub a: Vec<f32>,
    pub rows: Vec<[f32; 2]>,
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Seat {
    pub fn cover(&self, p: &Plume, t: f32, w: usize, h: usize) -> Option<Cover> {
        let step = ((w.min(h) as f32 / 360.0).round() as usize).max(1);
        let (cw, ch) = (w.div_ceil(step), h.div_ceil(step));
        let flat = self.fwd[0].hypot(self.fwd[2]);
        if flat < 0.05 {
            return None;
        }
        let n = [self.fwd[0] / flat, 0.0, self.fwd[2] / flat];
        let to = [0, 1, 2].map(|i| self.mid[i] - self.eye[i]);
        let (gone, side) = (dot(to, n), dot(to, self.right));
        let mut out = Cover { w: cw, h: ch, step, a: vec![0.0; cw * ch], rows: vec![[0.0; 2]; ch] };
        let mut any = false;
        for y in 0..ch {
            let ny = (1.0 - (y as f32 + 0.5) * step as f32 / h as f32 * 2.0) / self.f;
            let (ahead, rise) = (dot(self.fwd, n) + self.up[0] * n[0] * ny + self.up[2] * n[2] * ny, self.fwd[1] + self.up[1] * ny);
            let far = gone / ahead;
            if ahead <= 1e-3 || far <= 0.02 {
                continue;
            }
            let high = (far * rise - to[1]) / self.eddy;
            if high > p.tall || high < -p.deep {
                continue;
            }
            let k = far * self.aspect / self.f / self.eddy;
            let wide = 2.0 * step as f32 / w as f32 * k;
            p.row(high, 0.5 * wide - k - side / self.eddy, wide, t, &mut out.a[y * cw..(y + 1) * cw]);
            let ground = if high < 0.0 && rise < -1e-4 { to[1] / rise } else { far };
            out.rows[y] = [ground, 0.12 * self.eddy];
            any = true;
        }
        (any && out.a.iter().any(|a| *a > 0.002)).then_some(out)
    }
}

impl Cover {
    pub fn soften(&mut self, r: usize) {
        for turn in 0..2 {
            let (n, m, along, over) = if turn == 0 { (self.h, self.w, 1, self.w) } else { (self.w, self.h, self.w, 1) };
            let mut line = vec![0.0f32; m];
            for i in 0..n {
                let at = |k: usize| i * over + k * along;
                line.iter_mut().enumerate().for_each(|(k, v)| *v = self.a[at(k)]);
                let mut sum: f32 = line.iter().take(r + 1).sum();
                for k in 0..m {
                    self.a[at(k)] = sum / (2 * r + 1) as f32;
                    sum += line.get(k + r + 1).unwrap_or(&0.0) - if k >= r { line[k - r] } else { 0.0 };
                }
            }
        }
    }

    pub fn lay(&self, out: &mut [u8], near: &[f32], w: usize, h: usize, tone: &Tone, power: f32) {
        let full = |y: usize| self.a[y * self.w..(y + 1) * self.w].iter().any(|c| *c > 0.0);
        let rows: Vec<bool> = (0..self.h).map(full).collect();
        let mut line = vec![0.0f32; self.w + 1];
        let step = self.step as f32;
        let power = power * tone.thick;
        let least = 0.002 / power.max(1e-6);
        let tones: [V3; 65] = std::array::from_fn(|i| tone.at(i as f32 / 64.0));
        let across: Vec<(u32, f32)> = (0..w).map(|x| { let a = ((x as f32 + 0.5) / step - 0.5).clamp(0.0, (self.w - 1) as f32); (a as u32, a.fract()) }).collect();
        for y in 0..h {
            let b = ((y as f32 + 0.5) / step - 0.5).clamp(0.0, (self.h - 1) as f32);
            let (j, v) = (b as usize, b.fract());
            let k = (j + 1).min(self.h - 1);
            if !rows[j] && !rows[k] {
                continue;
            }
            let (up, down) = (&self.a[j * self.w..(j + 1) * self.w], &self.a[k * self.w..(k + 1) * self.w]);
            for ((l, a), b) in line.iter_mut().zip(up).zip(down) {
                *l = a + (b - a) * v;
            }
            line[self.w] = line[self.w - 1];
            let Some(first) = line.iter().position(|c| *c >= least) else { continue };
            let last = line.iter().rposition(|c| *c >= least).unwrap_or(first);
            let [far, soft] = self.rows[if v < 0.5 { j } else { k }];
            let far = if far > 0.0 { far } else { self.rows[if v < 0.5 { k } else { j }][0] };
            let clear = far - 0.3 * soft;
            let from = first.saturating_sub(1) * self.step;
            let to = ((last + 2) * self.step).min(w);
            let deep = near.get(y * w + from..y * w + to).unwrap_or(&[]);
            for ((n, p), (i, a)) in out[(y * w + from) * 4..(y * w + to) * 4].chunks_exact_mut(4).enumerate().zip(&across[from..to]) {
                let pair = &line[*i as usize..*i as usize + 2];
                let full = pair[0] + (pair[1] - pair[0]) * a;
                if full < least {
                    continue;
                }
                let mut c = full * power;
                if let Some(z) = deep.get(n).filter(|z| **z * clear > 1.0) {
                    c *= smooth(-1.5 * soft, -0.3 * soft, 1.0 / z - far);
                    if c < 0.002 {
                        continue;
                    }
                }
                let c = c.min(1.0);
                let tone = &tones[(full.min(1.0) * 64.0) as usize];
                let grain = (hash((from + n) as i32, y as i32, 5) & 255) as f32 / 256.0;
                if p[3] == 255 {
                    for (p, t) in p.iter_mut().zip(tone) {
                        *p = (*p as f32 + (t - *p as f32) * c + grain) as u8;
                    }
                    continue;
                }
                let under = p[3] as f32 / 255.0 * (1.0 - c);
                let all = c + under;
                for i in 0..3 {
                    p[i] = ((p[i] as f32 * under + tone[i] * c) / all + grain).min(255.0) as u8;
                }
                p[3] = p[3].max((all * 255.0 + grain).min(255.0) as u8);
            }
        }
    }
}

pub struct Mouth {
    pub mid: V3,
    pub sides: [V3; 2],
    pub tall: f32,
    pub from: &'static str,
}

const CELLS: usize = 96;

pub fn mouth(tris: &[[V3; 3]], at: Option<V3>) -> Option<Mouth> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    tris.iter().flatten().for_each(|p| (0..3).for_each(|i| (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i]))));
    if tris.is_empty() {
        return None;
    }
    let cell = (hi[0] - lo[0]).max(hi[2] - lo[2]).max(1e-4) / (CELLS - 2) as f32;
    let place = |v: f32, i: usize| (v - lo[i]) / cell + 1.0;
    let mut top = vec![f32::MIN; CELLS * CELLS];
    for p in tris {
        let q = p.map(|p| [place(p[0], 0), place(p[2], 2)]);
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let n = ((q[j][0] - q[i][0]).hypot(q[j][1] - q[i][1]) * 2.0).ceil().max(1.0);
            for k in 0..=n as usize {
                let k = k as f32 / n;
                let at = |c: usize| (q[i][c] + (q[j][c] - q[i][c]) * k).clamp(0.0, (CELLS - 1) as f32) as usize;
                let c = at(1) * CELLS + at(0);
                top[c] = top[c].max(p[i][1] + (p[j][1] - p[i][1]) * k);
            }
        }
        let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
        if area.abs() < 1e-7 {
            continue;
        }
        let ends = |i: usize| (q.iter().map(|p| p[i]).fold(f32::MAX, f32::min).floor().max(0.0) as usize, (q.iter().map(|p| p[i]).fold(0.0, f32::max) as usize).min(CELLS - 1));
        let ((x0, x1), (z0, z1)) = (ends(0), ends(1));
        for z in z0..=z1 {
            for x in x0..=x1 {
                let c = [x as f32 + 0.5, z as f32 + 0.5];
                let part = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / area;
                let k = [part(q[1], q[2]), part(q[2], q[0]), part(q[0], q[1])];
                if k.iter().all(|k| *k >= -1e-4) {
                    let y = k[0] * p[0][1] + k[1] * p[1][1] + k[2] * p[2][1];
                    top[z * CELLS + x] = top[z * CELLS + x].max(y);
                }
            }
        }
    }
    let tall = hi[1] - lo[1];
    let flood = |from: Vec<usize>, may: &dyn Fn(usize) -> bool| {
        let (mut seen, mut next) = (vec![false; CELLS * CELLS], from);
        while let Some(k) = next.pop() {
            if seen[k] || !may(k) {
                continue;
            }
            seen[k] = true;
            let (x, z) = (k % CELLS, k / CELLS);
            next.extend([(x > 0).then(|| k - 1), (x + 1 < CELLS).then(|| k + 1), (z > 0).then(|| k - CELLS), (z + 1 < CELLS).then(|| k + CELLS)].into_iter().flatten());
        }
        seen
    };
    let peak = top.iter().copied().fold(f32::MIN, f32::max);
    let covered = top.iter().filter(|h| **h > f32::MIN).count();
    let mut from = "its top";
    let picked: Vec<usize> = match at {
        Some(p) => {
            let (x, z) = (place(p[0], 0), place(p[2], 2));
            let inside = |v: f32| (0.0..CELLS as f32).contains(&v);
            let k = if inside(x) && inside(z) { z as usize * CELLS + x as usize } else { 0 };
            let near = |c: usize| (top[c] - top[k]).abs() < 0.03 * tall;
            if top[k] > f32::MIN && top[k] - p[1] < 0.15 * tall { flood(vec![k], &near).iter().enumerate().filter(|c| *c.1).map(|c| c.0).collect() } else { vec![] }
        }
        None => {
            let edge = peak - 0.04 * tall.min(cell * CELLS as f32);
            let around = flood(vec![0], &|k| top[k] < edge);
            let own: Vec<usize> = (0..CELLS * CELLS).filter(|k| top[*k] < edge && !around[*k] && top[*k] > f32::MIN).collect();
            if own.len() * 14 > covered {
                from = "its opening";
                let least = peak - 0.3 * (own.len() as f32).sqrt() * cell;
                own.iter().for_each(|k| top[*k] = top[*k].max(least));
                own
            } else { (0..CELLS * CELLS).filter(|k| top[*k] > peak - 0.35 * tall).collect() }
        }
    };
    let n = picked.len().max(1) as f32;
    let spot = |k: usize| [lo[0] + ((k % CELLS) as f32 - 0.5) * cell, lo[2] + ((k / CELLS) as f32 - 0.5) * cell];
    let sum = picked.iter().fold([0.0f32; 3], |s, k| { let p = spot(*k); [s[0] + p[0], s[1] + top[*k], s[2] + p[1]] });
    let mid = at.unwrap_or(if picked.is_empty() { [(lo[0] + hi[0]) / 2.0, hi[1], (lo[2] + hi[2]) / 2.0] } else { sum.map(|v| v / n) });
    if picked.is_empty() {
        let r = 0.1 * (hi[0] - lo[0]).min(hi[2] - lo[2]).max(cell);
        return Some(Mouth { mid, sides: [[r, 0.0, 0.0], [0.0, 0.0, r]], tall, from });
    }
    let heart = [sum[0] / n, sum[2] / n];
    let (xx, xz, zz) = picked.iter().fold((0.0f32, 0.0f32, 0.0f32), |s, k| { let p = spot(*k); let d = [p[0] - heart[0], p[1] - heart[1]]; (s.0 + d[0] * d[0], s.1 + d[0] * d[1], s.2 + d[1] * d[1]) });
    let (xx, xz, zz) = (xx / n, xz / n, zz / n);
    let turn = 0.5 * (2.0 * xz).atan2(xx - zz);
    let (s, c) = turn.sin_cos();
    let long = |a: f32, b: f32| 1.85 * (xx * a * a + 2.0 * xz * a * b + zz * b * b).max(cell * cell / 12.0).sqrt();
    let least = if at.is_some() { 0.07 * (hi[0] - lo[0]).max(hi[2] - lo[2]) } else { 0.0 };
    let (a, b) = (long(c, s).max(least), long(-s, c).max(least));
    Some(Mouth { mid, sides: [[a * c, 0.0, a * s], [-b * s, 0.0, b * c]], tall, from })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(profile: &[[f32; 2]], at: V3, squash: f32) -> Vec<[V3; 3]> {
        const N: usize = 48;
        let p = |r: f32, y: f32, k: usize| { let a = k as f32 / N as f32 * std::f32::consts::TAU; [at[0] + r * a.cos(), at[1] + y, at[2] + r * a.sin() * squash] };
        profile.windows(2).flat_map(|w| (0..N).flat_map(move |k| {
            let q = [p(w[0][0], w[0][1], k), p(w[0][0], w[0][1], k + 1), p(w[1][0], w[1][1], k), p(w[1][0], w[1][1], k + 1)];
            [[q[0], q[1], q[2]], [q[2], q[1], q[3]]]
        })).collect()
    }

    fn wide(m: &Mouth) -> [f32; 2] {
        let mut w = m.sides.map(|d| dot(d, d).sqrt());
        w.sort_by(f32::total_cmp);
        w
    }

    #[test]
    fn a_cup_gives_its_opening_a_loaf_its_top_and_a_point_what_lies_around_it() {
        let saucer = ring(&[[0.0, 0.0], [0.8, 0.05]], [2.0, 0.0, 1.0], 1.0);
        let cup = ring(&[[0.0, 0.1], [0.4, 0.1], [0.5, 0.8], [0.46, 0.8], [0.45, 0.68], [0.0, 0.68]], [2.0, 0.0, 1.0], 1.0);
        let m = mouth(&[saucer, cup].concat(), None).unwrap();
        assert!((m.mid[0] - 2.0).abs() < 0.03 && (m.mid[2] - 1.0).abs() < 0.03 && (0.64..0.72).contains(&m.mid[1]) && m.from == "its opening", "{:?}", m.mid);
        assert!(wide(&m).iter().all(|w| (0.36..0.48).contains(w)), "{:?}", wide(&m));
        for i in 0..40 {
            let r = 1.0 + i as f32 * 0.013;
            let thin = ring(&[[0.0, 0.0], [0.8 * r, 0.05]], [0.0; 3], 1.0).into_iter().chain(ring(&[[0.3, 0.1], [0.4, 0.7], [0.38, 0.7], [0.36, 0.6], [0.0, 0.6]], [0.01 * i as f32, 0.0, 0.0], 1.0)).collect::<Vec<_>>();
            assert_eq!(mouth(&thin, None).unwrap().from, "its opening", "{i}");
        }
        let loaf = ring(&[[1.0, 0.0], [0.95, 0.3], [0.6, 0.5], [0.0, 0.6]], [0.0; 3], 0.5);
        let m = mouth(&loaf, None).unwrap();
        assert!((0.4..0.6).contains(&m.mid[1]) && wide(&m)[1] > 0.6 && wide(&m)[1] / wide(&m)[0] > 1.7 && m.from == "its top", "{:?} {:?}", m.mid, wide(&m));
        let house = [ring(&[[1.5, 0.0], [1.5, 1.0], [0.0, 1.0]], [0.0; 3], 1.0), ring(&[[0.2, 1.0], [0.2, 1.6], [0.0, 1.6]], [0.8, 0.0, 0.0], 1.0)].concat();
        let m = mouth(&house, Some([0.8, 1.6, 0.0])).unwrap();
        assert!(m.mid == [0.8, 1.6, 0.0] && wide(&m).iter().all(|w| (0.12..0.24).contains(w)), "{:?}", wide(&m));
        let kettle = [ring(&[[0.5, 0.0], [0.4, 0.8], [0.0, 0.8]], [0.0; 3], 1.0), ring(&[[0.05, 0.6], [0.0, 0.8]], [1.0, 0.0, 0.0], 1.0)].concat();
        let m = mouth(&kettle, Some([1.0, 0.8, 0.0])).unwrap();
        assert!(wide(&m).iter().all(|w| (0.09..0.14).contains(w)), "{:?}", wide(&m));
        let machine = [ring(&[[0.9, 1.4], [0.9, 1.7], [0.0, 1.7]], [0.0; 3], 1.0), ring(&[[0.03, 0.4], [0.03, 1.4]], [0.6, 0.0, 0.0], 1.0)].concat();
        let m = mouth(&machine, Some([0.6, 0.4, 0.0])).unwrap();
        assert!(wide(&m).iter().all(|w| *w < 0.2), "the lid above a point is not where it starts: {:?}", wide(&m));
        assert!(mouth(&[], None).is_none());
    }

    #[test]
    fn steam_is_as_high_as_its_thing_and_white_on_all_but_white() {
        let air = Air { size: 1.0, strength: 1.0, wind: 0.0, smoke: false, show: (-STEADY, STEADY), seed: 3.1 };
        let high = |half: f32, body: f32| { let (p, e) = air.plume(half, 0.0, half, body, 1.0); p.tall * e };
        assert!((high(0.12, 1.15) - 0.92).abs() < 0.02 && (high(0.36, 0.8) - high(0.36, 0.0)).abs() < 1e-3);
        let day = [1.0; 3];
        let on = |all: &[(u8, f32)]| { let mut b = Behind::new(); all.iter().for_each(|(v, k)| b.add(&[*v; 3], *k)); air.shade(&b, 0.6) };
        assert!([0.05, 0.3, 0.6, 0.8].iter().all(|g| air.tone(*g, day).at(0.3)[1] > 250.0) && [12, 76, 153, 204].iter().all(|g| on(&[(*g, 1.0)]) > 20.0));
        assert!(on(&[(255, 1.0)]) < 14.0 && air.tone(1.0, day).at(0.1)[1] > 195.0);
        assert!(on(&[(245, 0.9), (120, 0.1)]) < on(&[(232, 1.0)]) + 6.0, "a little wood among white tiles does not make it seen");
        let (night, lamp) = (air.tone(0.05, [0.1, 0.12, 0.2]).at(1.0), air.tone(0.05, [1.0, 0.7, 0.4]).at(1.0));
        assert!(night[1] < 120.0 && night[2] > night[0] && lamp[0] > lamp[2] + 40.0, "{night:?} {lamp:?}");
    }

    #[test]
    fn smoke_from_a_wick_is_a_thread_that_opens_only_at_the_top() {
        let air = Air { size: 1.0, strength: 1.0, wind: 0.0, smoke: true, show: (-STEADY, STEADY), seed: 3.1 };
        let wide = |narrow: f32, part: f32| {
            let (p, _) = air.plume(0.06, 0.0, 0.06, 0.9, narrow);
            (0..12).map(|t| {
                let mut row = vec![0.0; 800];
                p.row(p.tall * part, -20.0, 0.05, 20.0 + t as f32 * 0.7, &mut row);
                let seen = |i: &usize| row[*i] > 0.05;
                (0..800).rev().find(seen).zip((0..800).find(seen)).map_or(0.0, |(b, a)| (b - a + 1) as f32 * 0.05 / p.tall)
            }).sum::<f32>() / 12.0
        };
        let (low, mid, top) = (wide(0.4, 0.1), wide(0.4, 0.3), wide(0.4, 0.75));
        assert!(low > 0.0 && mid < low * 1.3 && top > low * 2.0, "{low} {mid} {top}");
        assert!(wide(1.0, 0.3) > 2.0 * mid);
    }
}
