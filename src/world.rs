use crate::outline;
use crate::formula::{self, Expr, Names, Now};
use crate::travel::Ride;
pub use way::Cure;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[path = "chip.rs"]
pub mod chip;

pub(crate) type V3 = [f32; 3];

#[path = "fall.rs"]
mod fall;
#[path = "grain.rs"]
mod grain;
#[path = "glass.rs"]
mod glass;
#[path = "wide.rs"]
mod wide;
mod track;
mod way;
mod land;
mod loft;
pub use land::Field;

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-9 { mul(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}

pub enum Ink {
    Full(Vec<V3>),
    Small(std::sync::Arc<Vec<[u8; 3]>>, Box<[[f32; 256]; 3]>),
}

impl Ink {
    pub fn small(px: std::sync::Arc<Vec<[u8; 3]>>, tint: V3) -> Ink {
        Ink::Small(px, Box::new(tint.map(|k| std::array::from_fn(|v| lin(v as f32 / 255.0) * k))))
    }

    pub fn at(&self, i: usize) -> V3 {
        match self {
            Ink::Full(px) => px[i],
            Ink::Small(px, tone) => {
                let [r, g, b] = px[i];
                [tone[0][r as usize], tone[1][g as usize], tone[2][b as usize]]
            }
        }
    }

    fn weight(&self) -> usize {
        match self {
            Ink::Full(px) => px.len() * 12,
            Ink::Small(px, _) => px.len() * 3 + 3072,
        }
    }
}

fn smaller(w: u32, h: u32, first: impl Fn(usize) -> V3) -> Vec<V3> {
    let (mut x, mut y) = (w as usize, h as usize);
    let mut out: Vec<V3> = vec![];
    let mut from = None;
    while x > 1 || y > 1 {
        let (nx, ny) = ((x / 2).max(1), (y / 2).max(1));
        let start = out.len();
        for j in 0..ny {
            for i in 0..nx {
                let at = |dx: usize, dy: usize| {
                    let k = (j * 2 + dy).min(y - 1) * x + (i * 2 + dx).min(x - 1);
                    from.map_or_else(|| first(k), |f: usize| out[f + k])
                };
                let sum = add(add(at(0, 0), at(1, 0)), add(at(0, 1), at(1, 1)));
                out.push(mul(sum, 0.25));
            }
        }
        from = Some(start);
        (x, y) = (nx, ny);
    }
    out
}

pub fn levels(w: u32, h: u32, mut px: Vec<[u8; 3]>) -> Vec<[u8; 3]> {
    if px.len() == w as usize * h as usize && w.min(h) > 64 {
        let tone: [f32; 256] = std::array::from_fn(|v| lin(v as f32 / 255.0));
        let more = smaller(w, h, |i| px[i].map(|v| tone[v as usize]));
        px.extend(more.into_iter().map(|c| c.map(srgb)));
    }
    px
}

pub struct Tex {
    pub w: u32,
    pub h: u32,
    pub px: Ink,
    pub a: Option<Vec<u8>>,
}

static PICTURES: std::sync::Mutex<Vec<(u64, std::sync::Weak<Tex>)>> = std::sync::Mutex::new(Vec::new());

impl Tex {
    fn shared(bytes: &[u8]) -> Option<std::sync::Arc<Tex>> {
        let key = crate::film::hash(bytes);
        let known = || PICTURES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = known().iter().find(|x| x.0 == key).and_then(|x| x.1.upgrade()) {
            return Some(x);
        }
        let img = crate::film::upright(bytes)?.to_rgba8();
        let (w, h) = img.dimensions();
        let px = Ink::small(std::sync::Arc::new(levels(w, h, img.pixels().map(|p| [p[0], p[1], p[2]]).collect())), [1.0; 3]);
        let a = img.pixels().any(|p| p[3] < 255).then(|| img.pixels().map(|p| p[3]).collect());
        let made = std::sync::Arc::new(Tex { w, h, px, a });
        let mut all = known();
        all.retain(|x| x.0 != key && x.1.strong_count() > 0);
        all.push((key, std::sync::Arc::downgrade(&made)));
        Some(made)
    }

    fn level(&self, uv: [f32; 2], level: usize) -> V3 {
        let (mut from, mut x, mut y) = (0usize, self.w as usize, self.h as usize);
        for _ in 0..level {
            if x == 1 && y == 1 {
                break;
            }
            from += x * y;
            (x, y) = ((x / 2).max(1), (y / 2).max(1));
        }
        let gx = (uv[0].rem_euclid(1.0) * x as f32 - 0.5).clamp(0.0, (x - 1) as f32);
        let gy = (uv[1].rem_euclid(1.0) * y as f32 - 0.5).clamp(0.0, (y - 1) as f32);
        let (i, j, u, v) = (gx as usize, gy as usize, gx.fract(), gy.fract());
        let at = |i: usize, j: usize| self.px.at(from + j.min(y - 1) * x + i.min(x - 1));
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        [0, 1, 2].map(|k| (a[k] * (1.0 - u) + b[k] * u) * (1.0 - v) + (c[k] * (1.0 - u) + d[k] * u) * v)
    }
    fn wide(&self, l: &Lit) -> f32 {
        let (a, b) = ([0, 1].map(|c| l.uv[1][c] - l.uv[0][c]), [0, 1].map(|c| l.uv[2][c] - l.uv[0][c]));
        let area = cross(sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
        0.75 * ((a[0] * b[1] - a[1] * b[0]).abs() * (self.w * self.h) as f32 / dot(area, area).sqrt().max(1e-12)).sqrt()
    }
    fn seen(&self, uv: [f32; 2], wide: f32) -> V3 {
        if self.w.min(self.h) <= 64 {
            return self.at(uv);
        }
        let level = wide.max(1.0).log2().min(12.0);
        let (low, part) = (level as usize, level.fract());
        let a = self.level(uv, low);
        if part < 0.02 {
            return a;
        }
        let b = self.level(uv, low + 1);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part)
    }
    fn sharp(&self, uv: [f32; 2], l: &Lit, n: V3, view: V3, px: f32) -> V3 {
        let (e1, e2) = (sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
        let g = cross(e1, e2);
        let area = dot(g, g).max(1e-20);
        let facing = dot(n, view).abs().max(0.12);
        let lean = sub(view, mul(n, dot(n, view)));
        let way = mul(lean, px * (1.0 / facing - 1.0) / dot(lean, lean).sqrt().max(1e-6));
        let (s, t) = (dot(cross(way, e2), g) / area, dot(cross(e1, way), g) / area);
        let step = [0, 1].map(|c| (l.uv[1][c] - l.uv[0][c]) * s + (l.uv[2][c] - l.uv[0][c]) * t);
        let many = (1.0 / facing - 0.05).ceil().clamp(1.0, 8.0);
        let wide = self.wide(l) * px;
        let mut sum = [0.0; 3];
        for i in 0..many as usize {
            let k = (i as f32 + 0.5) / many - 0.5;
            sum = add(sum, self.seen([0, 1].map(|c| (uv[c] + step[c] * k).clamp(0.0, 0.99999)), wide));
        }
        mul(sum, 1.0 / many)
    }
    fn spot(&self, uv: [f32; 2]) -> usize {
        let u = uv[0].rem_euclid(1.0);
        let v = uv[1].rem_euclid(1.0);
        ((v * self.h as f32) as usize).min(self.h as usize - 1) * self.w as usize + ((u * self.w as f32) as usize).min(self.w as usize - 1)
    }
    fn at(&self, uv: [f32; 2]) -> V3 {
        self.px.at(self.spot(uv))
    }
    fn alpha(&self, uv: [f32; 2]) -> f32 {
        self.a.as_ref().map_or(1.0, |a| a[self.spot(uv)] as f32 / 255.0)
    }
}

#[derive(Clone)]
pub struct Mat {
    pub color: V3,
    pub texture: Option<std::sync::Arc<Tex>>,
    pub metal: f32,
    pub rough: f32,
    pub alpha: f32,
    pub cut: Option<f32>,
    pub blend: bool,
    pub glow: bool,
    pub screen: Option<f32>,
}

impl Mat {
    fn lift(&self) -> f32 {
        if self.screen.is_some() { 1.0 } else { 1.15 }
    }

    fn halo(&self) -> f32 {
        if self.screen.is_some() { 0.2 } else if self.texture.is_some() { 0.3 } else { 1.0 }
    }
}

pub struct Live {
    kept: screen::Kept,
    sheet: Option<screen::Sheet>,
    film: crate::film::Film,
    pub runs: Vec<(f64, f64)>,
}

impl Live {
    fn new(film: crate::film::Film, long: f64) -> Self {
        let step = 1.0 / 30.0;
        let n = (long / step).ceil() as usize;
        let seen: Vec<u64> = (0..=n).into_par_iter().map(|i| crate::draw::fingerprint(&crate::draw::shot(&film, (i as f64 * step).min(film.dur - 0.001)).ops)).collect();
        let mut runs: Vec<(f64, f64)> = vec![];
        for i in (0..n).filter(|i| seen[*i] != seen[i + 1]) {
            let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
            match runs.last_mut() {
                Some(r) if a - r.1 < 0.11 => r.1 = b,
                _ => runs.push((a, b)),
            }
        }
        Live { film, runs, sheet: None, kept: Default::default() }
    }
}

const BANDS: u32 = 16;

fn over(v: f32) -> f32 {
    if v < 0.0 { 1.0 / v.min(-1e-6) } else { 1.0 / v.max(1e-6) }
}

fn misty(a: &[u8]) -> bool {
    let seen = a.iter().filter(|v| **v > 12).count();
    let half = a.iter().filter(|v| (32..224).contains(*v)).count();
    half * 5 > seen
}

fn painted(f: &crate::film::Film, t: f64) -> Tex {
    drawn(f, &crate::draw::shot(f, t.clamp(0.0, (f.dur - 0.001).max(0.0))))
}

fn drawn(f: &crate::film::Film, shot: &crate::draw::Shot) -> Tex {
    let mut cv = crate::draw::Canvas::new(f);
    let raw = cv.draw(&shot.ops, true);
    let un = |i: usize| {
        let a = raw[i * 4 + 3] as f32 / 255.0;
        [0, 1, 2].map(|c| if a > 0.0 { lin((raw[i * 4 + c] as f32 / 255.0 / a).min(1.0)) } else { 0.0 })
    };
    let n = f.w as usize * f.h as usize;
    let a: Option<Vec<u8>> = (0..n).any(|i| raw[i * 4 + 3] < 255).then(|| (0..n).map(|i| raw[i * 4 + 3]).collect());
    let px = match &a {
        Some(_) => {
            let mut px: Vec<V3> = (0..n).map(un).collect();
            if f.w.min(f.h) > 64 {
                px.extend(smaller(f.w as u32, f.h as u32, |i| px[i]));
            }
            Ink::Full(px)
        }
        None => Ink::small(std::sync::Arc::new(levels(f.w as u32, f.h as u32, (0..n).map(|i| [raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2]]).collect())), [1.0; 3]),
    };
    Tex { w: f.w as u32, h: f.h as u32, px, a }
}

pub struct Emit {
    rate: f32,
    life: f32,
    vel: V3,
    spread: f32,
    size: f32,
    grow: f32,
    gravity: f32,
    alpha: f32,
    seed: u32,
    live: Option<Flow>,
}

struct Flow {
    born: Vec<f32>,
    vel: Vec<Num>,
    spread: Num,
    size: Num,
}

impl Flow {
    fn read(rate: &Num, vel: Vec<Num>, spread: Num, size: Num, long: f64) -> (Flow, [f32; 6]) {
        const STEP: f64 = 1.0 / 240.0;
        let steps = (long.clamp(0.0, 3600.0) / STEP).ceil() as usize + 1;
        let (mut born, mut sum, mut top) = (vec![0.0f32], 0.0f64, [0.0f32; 6]);
        for i in 0..steps {
            let t = (i as f64 + 0.5) * STEP;
            let own = rate.at(t).clamp(0.0, 400.0) as f64 * STEP;
            let from = sum;
            sum += own;
            for k in from.floor() as usize + 1..=sum.floor() as usize {
                born.push((i as f64 * STEP + (k as f64 - from) / own * STEP) as f32);
            }
            if i % 8 == 0 {
                let now = [vel[0].at(t), vel[1].at(t), vel[2].at(t), spread.at(t), size.at(t), (own / STEP) as f32];
                top.iter_mut().zip(now).filter(|(a, b)| b.abs() > a.abs()).for_each(|(a, b)| *a = b);
            }
        }
        if rate.at(0.0) <= 0.0 {
            born.remove(0);
        }
        (Flow { born, vel, spread, size }, top)
    }
}

fn rnd(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E3779B1) ^ k.wrapping_mul(0x85EBCA77);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A2D39);
    x ^= x >> 15;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn cell(x: i32, y: i32, z: i32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9E3779B1) ^ (y as u32).wrapping_mul(0x85EBCA77) ^ (z as u32).wrapping_mul(0xC2B2AE3D);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B3C6D);
    v ^= v >> 13;
    (v & 0xFFFFFF) as f32 * (2.0 / 16777215.0) - 1.0
}

fn cells(b: [i32; 3]) -> [f32; 8] {
    let x = [0, 1].map(|d| (b[0].wrapping_add(d) as u32).wrapping_mul(0x9E3779B1));
    let y = [0, 1].map(|d| (b[1].wrapping_add(d) as u32).wrapping_mul(0x85EBCA77));
    let z = [0, 1].map(|d| (b[2].wrapping_add(d) as u32).wrapping_mul(0xC2B2AE3D));
    let mut v: [u32; 8] = std::array::from_fn(|i| x[i & 1] ^ y[i >> 1 & 1] ^ z[i >> 2]);
    v.iter_mut().for_each(|v| *v = (*v ^ (*v >> 15)).wrapping_mul(0x2C1B3C6D));
    v.iter_mut().for_each(|v| *v ^= *v >> 13);
    v.map(|v| (v & 0xFFFFFF) as i32 as f32 * (2.0 / 16777215.0) - 1.0)
}

#[derive(Clone, Copy)]
struct Cube {
    at: [i32; 3],
    ends: [f32; 8],
}

type Cubes = [Option<Cube>; 5];

fn noise_in(p: V3, held: &mut Option<Cube>) -> f32 {
    let b = p.map(f32::floor);
    let f = [0, 1, 2].map(|i| p[i] - b[i]).map(|v| v * v * (3.0 - 2.0 * v));
    let b = b.map(|v| v as i32);
    let v = match held {
        Some(c) if c.at == b => c.ends,
        _ => held.insert(Cube { at: b, ends: cells(b) }).ends,
    };
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let row = |i: usize| mix(v[i], v[i + 1], f[0]);
    mix(mix(row(0), row(2), f[1]), mix(row(4), row(6), f[1]), f[2])
}

pub fn noise(p: V3) -> f32 {
    noise_in(p, &mut None)
}

fn wave(x: f32) -> f32 {
    let k = (x * std::f32::consts::FRAC_1_PI).round();
    let r = (x as f64 - k as f64 * std::f64::consts::PI) as f32;
    let q = r * r;
    let v = r + r * q * (-1.666_665_7e-1 + q * (8.333_02e-3 + q * (-1.980_741e-4 + q * 2.601_903e-6)));
    if k as i32 & 1 == 0 { v } else { -v }
}

fn two_to(x: f32) -> f32 {
    let x = x.clamp(-120.0, 120.0);
    let whole = (x + 120.5) as i32 - 120;
    let f = x - whole as f32;
    let v = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_13 + f * (0.001_333_36 + f * 0.000_154_0)))));
    v * f32::from_bits(((whole + 127) as u32) << 23)
}

fn grown(x: f32) -> f32 {
    if x < -80.0 { 0.0 } else { two_to(x * std::f32::consts::LOG2_E) }
}

fn power(x: f32, k: f32) -> f32 {
    if x <= 1e-30 {
        return if k == 0.0 { 1.0 } else { 0.0 };
    }
    let bits = x.to_bits();
    let whole = (bits.wrapping_sub(0x3F35_04F3) as i32) >> 23;
    let m = f32::from_bits(bits.wrapping_sub((whole << 23) as u32));
    let s = (m - 1.0) / (m + 1.0);
    let q = s * s;
    let high = whole as f32 + s * (2.885_390_8 + q * (0.961_796_7 + q * (0.577_078 + q * 0.412_198_6)));
    let y = high * k;
    if y < -119.0 { 0.0 } else { two_to(y) }
}

fn cloud(p: V3, octaves: usize, blur: f32) -> f32 {
    cloud_in(p, octaves, blur, &mut [None; 5])
}

fn cloud_in(p: V3, octaves: usize, blur: f32, held: &mut [Option<Cube>]) -> f32 {
    let (mut sum, mut k, mut f) = (0.0, 0.5, 1.0f32);
    for held in held.iter_mut().take(octaves) {
        let seen = (1.0 - blur * f * 1.2).clamp(0.0, 1.0);
        if seen <= 0.0 {
            break;
        }
        sum += k * seen * noise_in(p.map(|v| v * f + 7.3 * f), held);
        k *= 0.5;
        f *= 2.03;
    }
    sum
}

#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Wood,
    Planks,
    Stone,
    Marble,
    Brushed,
    Crust,
    Brick,
    Grass,
    Fabric,
    Rock,
}

const SKINS: [(&str, Skin); 10] = [("wood", Skin::Wood), ("planks", Skin::Planks), ("stone", Skin::Stone), ("marble", Skin::Marble), ("brushed", Skin::Brushed), ("crust", Skin::Crust), ("brick", Skin::Brick), ("grass", Skin::Grass), ("fabric", Skin::Fabric), ("rock", Skin::Rock)];

fn pore(q: V3, b: f32, held: &mut Option<Cube>) -> f32 {
    let k = (1.0 - b * 180.0).clamp(0.0, 1.0);
    if k > 0.0 { smooth(0.1, 0.55, noise_in([q[0] * 5.0, q[1] * 150.0, q[2] * 150.0], held)) * k * k } else { 0.0 }
}

fn close(q: V3, b: f32) -> f32 {
    let k = (1.0 - b * 456.0).clamp(0.0, 1.0);
    let fibre = if k > 0.0 { noise([q[0] * 12.0, q[1] * 380.0, q[2] * 380.0]) * k * k } else { 0.0 };
    fibre * 0.05 - pore(q, b, &mut None) * 0.19
}

fn plank(q: V3, b: f32) -> (f32, f32, f32) {
    let row = (q[0] * 3.2).floor();
    let shift = cell(row as i32, 7, 5) * 0.5 + 0.5;
    let z = q[2] * 0.42 + shift;
    let col = z.floor();
    let tone = cell(row as i32, col as i32, 11);
    let side = (q[0] * 3.2 - row).min(1.0 - q[0] * 3.2 + row) / 3.2;
    let end = (z - col).min(1.0 - z + col) / 0.42;
    let gap = 0.005 + b * 0.5;
    let seen = (0.012 / gap).min(1.0);
    (1.0 - (1.0 - smooth(gap * 0.4, gap * 1.6, side.min(end))) * seen, tone, cell(row as i32, col as i32, 23) * 4.0)
}

#[derive(Clone)]
struct Surface {
    skin: Skin,
    grain: f32,
    long: usize,
    snow: Option<f32>,
    top: f32,
}

impl Surface {
    fn along(&self) -> Option<usize> {
        match self.skin {
            Skin::Wood => Some(self.long),
            Skin::Planks => Some(2),
            _ => None,
        }
    }

    fn joints(&self) -> Option<(f64, f64)> {
        (self.skin == Skin::Brick).then(|| (self.grain as f64 / 3.0, self.grain as f64 / 7.0))
    }

    fn tint(&self, p: V3, n: V3, blur: f32) -> V3 {
        let q = p.map(|v| v / self.grain);
        let b = blur / self.grain;
        let fine = |f: f32| (1.0 - b * f * 1.2).clamp(0.0, 1.0);
        let (l, a, c) = (q[self.long], q[(self.long + 1) % 3], q[(self.long + 2) % 3]);
        let hair = |p: V3, f: f32| if fine(f) > 0.0 { noise(p) * fine(f) } else { 0.0 };
        let grey = |v: f32| [v, v, v];
        match self.skin {
            Skin::Wood => {
                let warp = cloud([l * 0.7, a * 2.2, c * 2.2], 3, b * 2.2);
                let ring = wave((a * 1.7 + c * 2.3 + warp * 1.6) * 9.0) * fine(4.0);
                let hair = hair([l * 3.0, a * 55.0, c * 55.0], 55.0);
                let v = 0.9 + ring * 0.11 + warp * 0.22 + hair * 0.09 + close([l, a, c], b);
                [v, v * (0.985 + ring * 0.02), v * (0.96 + ring * 0.03)]
            }
            Skin::Planks => {
                let (edge, tone, id) = plank(q, b);
                let along = q[2] * 0.9 + id * 17.0;
                let warp = cloud([q[0] * 5.0 + id * 9.0, id * 3.0, along], 3, b * 5.0);
                let ring = wave((q[0] * 6.0 + warp * 1.3) * 7.0) * fine(7.0);
                let hair = hair([q[0] * 70.0, id, along * 3.0], 70.0);
                let v = (0.95 + tone * 0.13 + ring * 0.045 + warp * 0.1 + hair * 0.06 + close([along, q[0], id], b)) * (0.62 + 0.38 * edge);
                [v, v * (0.985 + ring * 0.01), v * (0.96 + tone * 0.03)]
            }
            Skin::Stone => {
                let big = cloud(q.map(|v| v * 2.5), 5, b * 2.5);
                let turn = [q[0] * 0.8 + q[2] * 0.6, q[1] * 0.8 - q[0] * 0.36 + q[2] * 0.48, q[2] * 0.64 - q[1] * 0.6 - q[0] * 0.48];
                let speck = cloud(turn.map(|v| v * 24.0), 3, b * 24.0);
                grey(0.95 + big * 0.3 + speck * 0.16)
            }
            Skin::Marble => {
                let w = cloud(q.map(|v| v * 1.6), 5, b * 1.6);
                let vein = 1.0 - wave((q[0] * 1.3 + q[1] * 2.1 + q[2] * 0.9 + w * 3.4) * 2.4).abs();
                let v = vein.powi(7);
                [1.0 - v * 0.42 + w * 0.06, 1.0 - v * 0.4 + w * 0.06, 1.0 - v * 0.36 + w * 0.06]
            }
            Skin::Brushed => {
                let h = hair([l * 1.4, a * 90.0, c * 90.0], 90.0) + 0.6 * hair([l * 0.8, a * 28.0, c * 28.0], 28.0);
                grey(0.97 + h * 0.09)
            }
            Skin::Crust => {
                let big = cloud(q.map(|v| v * 3.0), 4, b * 3.0);
                let pore = cloud(q.map(|v| v * 19.0), 3, b * 19.0);
                let bake = (n[1] * 0.5 + 0.5).clamp(0.0, 1.0);
                let v = 1.12 - bake * 0.3 + big * 0.5 + pore * 0.16;
                [v, v * (0.99 - bake * 0.08), v * (0.98 - bake * 0.16)]
            }
            Skin::Brick => {
                let m = [0, 1, 2].map(|i| n[i].abs());
                let (u, v) = if m[1] > m[0] && m[1] > m[2] { (q[0], q[2]) } else if m[0] > m[2] { (q[2], q[1]) } else { (q[0], q[1]) };
                let row = (v * 7.0).floor();
                let x = u * 3.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
                let (fx, fy) = (x - x.floor(), v * 7.0 - row);
                let soft = (b * 7.0).max(0.03);
                let edge = (fx.min(1.0 - fx) * 2.33).min(fy.min(1.0 - fy));
                let k = smooth(0.07 - soft * 0.5, 0.07 + soft, edge);
                let tone = 1.0 + cell(x.floor() as i32, row as i32, 3) * 0.2 + cloud(q.map(|v| v * 12.0), 3, b * 12.0) * 0.25;
                [0.78 + (tone - 0.78) * k, 0.84 + (tone - 0.84) * k, 0.9 + (tone - 0.9) * k]
            }
            Skin::Grass => {
                let big = cloud(q.map(|v| v * 0.8), 4, b * 0.8);
                let blade = hair([q[0] * 38.0, q[1] * 8.0, q[2] * 38.0], 38.0) + hair([q[0] * 14.0, q[1] * 4.0, q[2] * 14.0], 14.0) * 0.6;
                let v = 0.95 + big * 0.4 + blade * 0.17;
                [v * (1.0 + big * 0.25), v, v * 0.92]
            }
            Skin::Fabric => {
                let (x, y) = if n[1].abs() > 0.7 { (q[0], q[2]) } else { (q[0] + q[2], q[1]) };
                let k = fine(75.0);
                let w = wave(x * 180.0) * wave(y * 180.0) * k;
                grey(0.96 + w * 0.09 + cloud(q.map(|v| v * 3.0), 3, b * 3.0) * 0.1)
            }
            Skin::Rock => {
                let big = cloud(q.map(|v| v * 2.2), 5, b * 2.2);
                let layer = (wave(q[1] * 9.0 + big * 4.0)) * fine(3.0);
                let v = 0.92 + big * 0.5 + layer * 0.06;
                [v, v * 0.985, v * 0.97]
            }
        }
    }

    fn high(&self, p: V3, n: V3, blur: f32, held: &mut Cubes) -> f32 {
        let q = p.map(|v| v / self.grain);
        let b = blur / self.grain;
        let fine = |f: f32| (1.0 - b * f * 1.2).clamp(0.0, 1.0);
        let (l, a, c) = (q[self.long], q[(self.long + 1) % 3], q[(self.long + 2) % 3]);
        match self.skin {
            Skin::Wood if fine(55.0) > 0.0 => noise_in([l * 3.0, a * 55.0, c * 55.0], &mut held[0]) * fine(55.0) * 0.0014 - pore([l, a, c], b, &mut held[1]) * 0.0005,
            Skin::Planks => {
                let (edge, _, id) = plank(q, b);
                edge * 0.008 - pore([q[2] * 0.9 + id * 17.0, q[0], id], b, &mut held[1]) * 0.0005
            }
            Skin::Wood | Skin::Marble => 0.0,
            Skin::Stone => cloud_in(q.map(|v| v * 24.0), 2, b * 24.0, held) * 0.004,
            Skin::Brushed if fine(90.0) > 0.0 => noise_in([l * 1.4, a * 90.0, c * 90.0], &mut held[0]) * fine(90.0) * 0.0012,
            Skin::Brushed => 0.0,
            Skin::Crust => cloud_in(q.map(|v| v * 3.0), 3, b * 3.0, held) * 0.03 + cloud_in(q.map(|v| v * 19.0), 2, b * 19.0, &mut held[3..]) * 0.014,
            Skin::Brick => {
                let m = [0, 1, 2].map(|i| n[i].abs());
                let (u, v) = if m[1] > m[0] && m[1] > m[2] { (q[0], q[2]) } else if m[0] > m[2] { (q[2], q[1]) } else { (q[0], q[1]) };
                let row = (v * 7.0).floor();
                let x = u * 3.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
                let (fx, fy) = (x - x.floor(), v * 7.0 - row);
                let soft = (b * 7.0).max(0.03);
                smooth(0.07 - soft * 0.5, 0.07 + soft, (fx.min(1.0 - fx) * 2.33).min(fy.min(1.0 - fy))) * 0.015
            }
            Skin::Grass => noise_in([q[0] * 38.0, q[1] * 8.0, q[2] * 38.0], &mut held[0]) * fine(38.0) * 0.012,
            Skin::Fabric => {
                let (x, y) = if n[1].abs() > 0.7 { (q[0], q[2]) } else { (q[0] + q[2], q[1]) };
                wave(x * 180.0) * wave(y * 180.0) * fine(75.0) * 0.002
            }
            Skin::Rock => cloud_in(q.map(|v| v * 2.2), 4, b * 2.2, held) * 0.07,
        }
    }
}

impl Mat {
    pub fn plain(color: V3) -> Mat {
        Mat { color, texture: None, metal: 0.0, rough: 0.6, alpha: 1.0, cut: None, blend: false, glow: false, screen: None }
    }
}

#[derive(Clone)]
pub struct Mesh {
    pub pos: Vec<V3>,
    pub nor: Vec<V3>,
    pub uv: Vec<[f32; 2]>,
    pub tri: Vec<[u32; 3]>,
    pub mats: Vec<Mat>,
    pub tri_mat: Vec<u16>,
}

#[derive(Clone)]
enum Num {
    Still(f32),
    Live(Expr),
    Path(std::sync::Arc<crate::physics::Path>, usize),
    Way(std::sync::Arc<Ride>, usize, f64),
    Gone(std::sync::Arc<Ride>, Expr),
}

impl Num {
    fn at(&self, t: f64) -> f32 {
        match self {
            Num::Still(v) => *v,
            Num::Live(e) => e.at(&Now { t, u: 0.0, slots: &[] }) as f32,
            Num::Path(p, k) => fall::along(p, *k, t),
            Num::Way(r, k @ (5 | 6), by) => (r.along(*k, t) * by) as f32,
            Num::Way(r, k, more) => (r.along(*k, t) + more) as f32,
            Num::Gone(r, e) => e.at(&Now { t, u: 0.0, slots: &[r.along(4, t)] }) as f32,
        }
    }
}

thread_local! {
    static LETS: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
    static RIDE: std::cell::RefCell<Option<std::sync::Arc<Ride>>> = const { std::cell::RefCell::new(None) };
}

fn live(f: &str) -> Result<Num, String> {
    let f = LETS.with_borrow(|l| spell(f, l));
    if !f.to_ascii_lowercase().contains("travelled") {
        return formula::read(&f, &Names::new(), false).map(Num::Live);
    }
    let ride = RIDE.with_borrow(|r| r.clone()).ok_or("travelled is how far a thing with a path has gone. It works in that thing and in what is inside it")?;
    formula::read(&f, &Names::from([("travelled".to_string(), formula::Name::Slot(0))]), false).map(|e| Num::Gone(ride, e))
}

fn stands(e: scraper::ElementRef) -> Result<Vec<[V3; 3]>, String> {
    std::iter::once(e).chain(e.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).map(|x| {
        let v = x.value();
        if v.attr("path").is_some() && !line_shape(v.attr("shape")) {
            return Err("moves on a path itself, so it has no fixed place".to_string());
        }
        let get = |k: &str, d: &str, f: f32| nums(v.attr(k).unwrap_or(d), 3, f).map(|n| [0, 1, 2].map(|i| n[i].at(0.0)));
        Ok([get("pos", "0 0 0", 0.0)?, get("turn", "0 0 0", 0.0)?, get("scale", "1", 1.0)?])
    }).collect()
}

fn line_shape(shape: Option<&str>) -> bool {
    matches!(shape, Some("pipe" | "rope" | "chain"))
}

fn whereabouts(c: scraper::ElementRef, word: &str) -> Result<Vec<[f64; 3]>, String> {
    if word == "here" {
        let own = nums(c.value().attr("pos").unwrap_or("0 0 0"), 3, 0.0)?;
        return Ok(vec![[0, 1, 2].map(|i| own[i].at(0.0) as f64)]);
    }
    let Some(world) = c.ancestors().filter_map(scraper::ElementRef::wrap).find(|a| a.value().name() == "world") else { return Ok(vec![]) };
    let id = &word[1..];
    let named = || world.descendants().filter_map(scraper::ElementRef::wrap).filter(|e| e.value().id().is_some() && matches!(e.value().name(), "group" | "mesh" | "model" | "text" | "flame" | "particles" | "light"));
    let Some(e) = named().find(|e| e.value().id() == Some(id)) else {
        let known: Vec<String> = named().filter_map(|e| e.value().id()).filter(|i| c.value().id() != Some(i)).map(|i| format!("#{i}")).collect();
        let near = crate::known::closest(word, &known.iter().map(String::as_str).collect::<Vec<_>>()).map(str::to_string);
        return Err(match near {
            Some(n) => format!("is not a thing in this world. The nearest name is {n}"),
            None if known.is_empty() => "is not a thing in this world: nothing here has an id".to_string(),
            None => format!("is not a thing in this world. Known: {}", known.into_iter().take(8).collect::<Vec<_>>().join(", ")),
        });
    };
    let v = e.value();
    let points: Vec<V3> = if v.name() == "mesh" && line_shape(v.attr("shape")) {
        let spec = v.attr("path").unwrap_or("");
        if v.attr("shape") == Some("pipe") { through(spec, v.attr("sharp").is_some())?.0 } else { knots(spec)? }
    } else {
        vec![[0.0; 3]]
    };
    let up = stands(e)?;
    let mut down = c.parent().and_then(scraper::ElementRef::wrap).filter(|p| p.value().name() == "group").map_or(Ok(vec![]), stands).map_err(|m| format!("can't be used here: the group around this thing {m}"))?;
    down.reverse();
    Ok(points.into_iter().map(|p| {
        let there = up.iter().fold(p, |p, [pos, turn, size]| add(turned([0, 1, 2].map(|i| p[i] * size[i]), *turn), *pos));
        down.iter().fold(there, |p, [pos, turn, size]| {
            let q = sub(p, *pos);
            [0, 1, 2].map(|i| {
                let mut one = [0.0; 3];
                one[i] = 1.0;
                dot(q, turned(one, *turn)) / if size[i].abs() < 1e-6 { 1.0 } else { size[i] }
            })
        }).map(f64::from)
    }).collect())
}

fn riding(c: scraper::ElementRef, long: f64) -> Result<Option<std::sync::Arc<Ride>>, String> {
    let v = c.value();
    if v.attr("path").is_none() || matches!(v.name(), "light" | "shot") || v.name() == "mesh" && line_shape(v.attr("shape")) {
        return Ok(None);
    }
    let name = v.id().map_or(format!("<{}>", v.name()), |i| format!("#{i}"));
    let g = |k: &str| v.attr(k);
    if g("pos").is_some() && !g("path").is_some_and(|p| p.split([',', ' ']).any(|w| w == "here")) {
        return Err(format!("{name} has pos and path: only one can place it. Leave pos out, or start the path with it: path=\"here, …\""));
    }
    let ask = crate::travel::read(&g, &|w| whereabouts(c, w)).map_err(|m| format!("{name} {m}"))?;
    let world = c.ancestors().filter_map(scraper::ElementRef::wrap).find(|a| a.value().name() == "world");
    let pull = world.and_then(|w| w.value().attr("gravity")).and_then(|v| crate::physics::pull(Some(v.into())).ok()).unwrap_or(9.81);
    let unsure = g("data-front") == Some("?") && g("turn").is_some_and(|t| t.trim().is_empty());
    ask.map(|a| crate::travel::ride(a, name.clone(), long).map(|mut r| {
        r.unsure = unsure;
        r.pull = pull;
        r.ground = g("ground").is_some();
        r.lean = g("lean").map_or(0.0, |l| if l.trim().is_empty() { 1.0 } else { l.trim().parse::<f64>().unwrap_or(0.0).clamp(-3.0, 3.0) });
        std::sync::Arc::new(r)
    }).map_err(|m| format!("{name} {m}"))).transpose()
}

fn flight(c: scraper::ElementRef, aims: &[scraper::ElementRef], long: f64, (at, over): (f64, Option<f64>)) -> Result<Option<std::sync::Arc<Ride>>, String> {
    let v = c.value();
    let Some(path) = v.attr("path") else { return Ok(None) };
    if v.attr("move").is_some() {
        return Err("<shot> has move and path: only one can lead the camera. Leave move out, and the camera flies along the path and looks at on".into());
    }
    let starts = aims.iter().filter_map(|a| a.value().attr("at")).filter_map(|t| t.trim().trim_end_matches('s').parse::<f64>().ok());
    let next = starts.filter(|t| *t > at + 1e-6).fold(long, f64::min);
    let (at, time) = (at.to_string(), over.filter(|o| *o > 0.0).unwrap_or(next - at).max(0.1).to_string());
    let g = |k: &str| match k {
        "path" => Some(path),
        "at" => Some(at.as_str()),
        "time" => Some(time.as_str()),
        _ => None,
    };
    let find = |w: &str| if w == "here" { Err("has no meaning for a camera. Write its place, like 0 1.6 6".to_string()) } else { whereabouts(c, w) };
    let ask = crate::travel::read(&g, &find).map_err(|m| format!("<shot> {m}"))?;
    ask.map(|a| crate::travel::ride(a, "the camera".into(), long).map(std::sync::Arc::new).map_err(|m| format!("<shot> {m}"))).transpose()
}

fn borne(ride: &std::sync::Arc<Ride>) -> Vec<Num> {
    (0..3).map(|k| Num::Way(ride.clone(), k, 0.0)).collect()
}

fn faced(ride: &std::sync::Arc<Ride>, e: scraper::ElementRef) -> Option<Vec<Num>> {
    let v = e.value();
    let front = v.attr("data-front").filter(|f| *f != "?").unwrap_or("+x");
    let more = match front {
        "+z" => 90.0,
        "-x" => 180.0,
        "-z" => -90.0,
        _ => 0.0,
    };
    let back = if front.starts_with('-') { 1.0 } else { -1.0 };
    let roll = |axis: char| match front.ends_with(axis) {
        true if ride.lean != 0.0 || ride.ground => Num::Way(ride.clone(), 5, back),
        false if ride.ground => Num::Way(ride.clone(), 6, if axis == 'z' { -back } else { back }),
        _ => Num::Still(0.0),
    };
    v.attr("turn").filter(|v| v.trim().is_empty()).map(|_| vec![roll('x'), Num::Way(ride.clone(), 3, more), roll('z')])
}

fn spell(f: &str, lets: &[(String, String)]) -> String {
    let mut f = f.to_string();
    for _ in 0..8 {
        let next = swap(&f, lets);
        if next == f || next.len() > 4000 {
            return next;
        }
        f = next;
    }
    f
}

fn swap(f: &str, lets: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in f.chars().chain([' ']) {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        match lets.iter().find(|l| l.0 == word.to_ascii_lowercase()) {
            Some(l) => out += &format!("({})", l.1),
            None => out += &word,
        }
        word.clear();
        out.push(c);
    }
    out.trim_end().to_string()
}

fn nums(v: &str, want: usize, fill: f32) -> Result<Vec<Num>, String> {
    let mut parts = vec![];
    let (mut depth, mut cur) = (0, String::new());
    for c in v.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            c if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    parts.push(std::mem::take(&mut cur));
                }
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    let mut out = parts
        .iter()
        .map(|p| match p.trim().strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
            Some(f) => live(f),
            None => p.trim().parse::<f32>().map(Num::Still).map_err(|_| format!("\"{p}\" is not a number or a {{formula}}")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if out.len() == 1 && want == 3 {
        out = vec![out[0].clone(), out[0].clone(), out[0].clone()];
    }
    while out.len() < want {
        out.push(Num::Still(fill));
    }
    if out.len() != want {
        return Err(format!("\"{v}\" needs {want} numbers"));
    }
    Ok(out)
}

fn colour(v: &str) -> Result<V3, String> {
    let light = |c: crate::style::Color| [0, 1, 2].map(|i| lin(c.components[i]));
    if let Some((a, b, k)) = crate::style::between(v) {
        let (a, b) = (light(a), light(b));
        return Ok([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k));
    }
    crate::style::color(v).map(light)
}

pub fn lin(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn roll(c: f32) -> f32 {
    if c <= 0.75 { c } else { 0.75 + 0.25 * (1.0 - (-(c - 0.75) / 0.25).exp()) }
}

fn unroll(c: f32) -> f32 {
    if c <= 0.75 { c } else { 0.75 - 0.25 * (1.0 - ((c - 0.75) / 0.25).min(0.999)).ln() }
}

fn rich(c: V3) -> V3 {
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let c = c.map(|v| (light + (v - light) * 1.14).max(0.0));
    let top = c[0].max(c[1]).max(c[2]);
    let low = c[0].min(c[1]).min(c[2]);
    if top <= 0.55 {
        return c;
    }
    let held = 0.55 + 0.33 * (1.0 - grown(-(top - 0.55) / 0.33));
    let k = 1.0 + (held / top - 1.0) * ((top - low) / top);
    c.map(|v| v * k)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

#[derive(Clone)]
struct Shot {
    at: f64,
    clear: bool,
    auto: Option<keep::Auto>,
    end: f64,
    time: f64,
    angle: Num,
    height: Num,
    free: [f32; 4],
    fill: f32,
    push: f32,
    still: bool,
    path: Option<Course>,
    fly: Option<std::sync::Arc<Ride>>,
    over: Option<f64>,
    by: f32,
    drift: Option<f32>,
    keys: Vec<Vec<usize>>,
    lead: Option<String>,
    sets: Vec<Vec<Vec<V3>>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Course {
    Approach,
    Orbit,
    Rise,
    Lower,
    FlyOver,
    Follow,
    Reveal,
    Handover,
}

const PATHS: [(&str, Course, f32, &str); 8] = [
    ("approach", Course::Approach, 14.0, "12"),
    ("orbit", Course::Orbit, 70.0, "12"),
    ("rise", Course::Rise, 28.0, "32"),
    ("lower", Course::Lower, 40.0, "7"),
    ("fly-over", Course::FlyOver, 40.0, "14"),
    ("follow", Course::Follow, 16.0, "12"),
    ("reveal", Course::Reveal, 24.0, "12"),
    ("handover", Course::Handover, 18.0, "10"),
];

struct Prop {
    name: String,
    named: bool,
    who: Vec<usize>,
    own: Option<f32>,
}

struct Lamp {
    pos: Vec<Num>,
    color: V3,
    tint: Option<usize>,
    power: Num,
    reach: Num,
    inside: Vec<usize>,
    show: Option<(f64, f64)>,
    flame: Option<u32>,
    grow: Num,
    cone: Option<(Vec<Num>, Num, Num)>,
}

struct Bulb {
    p: V3,
    c: V3,
    reach: f32,
    aim: Option<(V3, f32, f32, f32)>,
    shade: Option<ConeShadow>,
}

impl Bulb {
    fn inside(&self, p: V3) -> f32 {
        let Some((dir, out, full, _)) = self.aim else { return 1.0 };
        let d = sub(p, self.p);
        smooth(out, full, dot(d, dir) / dot(d, d).sqrt().max(1e-5))
    }

    fn beam(&self, eye: V3, d: V3, end: f32) -> f32 {
        let Some((a, out, _, strength)) = self.aim else { return 0.0 };
        if strength <= 0.0 {
            return 0.0;
        }
        let len = dot(d, d).sqrt();
        let (d, end) = (mul(d, 1.0 / len), end * len);
        let v = sub(eye, self.p);
        let mid = -dot(v, d);
        let off = dot(v, v) - mid * mid;
        let r2 = self.reach * self.reach;
        if off >= r2 {
            return 0.0;
        }
        let half = (r2 - off).sqrt();
        let (from, to) = ((mid - half).max(0.0), (mid + half).min(end));
        if to <= from {
            return 0.0;
        }
        let c2 = out * out;
        let (da, va) = (dot(d, a), dot(v, a));
        let (qa, qb, qc) = (da * da - c2, 2.0 * (da * va - dot(d, v) * c2), va * va - dot(v, v) * c2);
        let mut cuts = [from, to, to, to];
        let root = qb * qb - 4.0 * qa * qc;
        if root > 0.0 && qa.abs() > 1e-7 {
            let r = root.sqrt();
            let (x, y) = ((-qb - r) / (2.0 * qa), (-qb + r) / (2.0 * qa));
            cuts[1] = x.min(y).clamp(from, to);
            cuts[2] = x.max(y).clamp(from, to);
        }
        let mut sum = 0.0;
        for k in 0..3 {
            let (x, y) = (cuts[k], cuts[k + 1]);
            if y - x < 1e-5 || self.inside(add(self.p, add(v, mul(d, (x + y) * 0.5)))) <= 0.0 && dot(add(v, mul(d, (x + y) * 0.5)), a) <= 0.0 {
                continue;
            }
            for i in 0..8 {
                let q = add(eye, mul(d, x + (y - x) * (i as f32 + 0.5) / 8.0));
                let far = dot(sub(q, self.p), sub(q, self.p)).sqrt() / self.reach;
                sum += self.inside(q) * (1.0 - far * far).max(0.0).powi(2) / (0.25 + 5.0 * far) * (y - x) / 8.0;
            }
        }
        sum / self.reach * strength * 1.6
    }
}

struct Blocks {
    n: usize,
    ends: Vec<[f32; 2]>,
}

impl Blocks {
    fn new(depth: &[f32], size: usize) -> Self {
        let n = size.div_ceil(16);
        let mut ends = vec![[f32::MAX, f32::MIN]; n * n];
        for (y, line) in depth.chunks_exact(size).enumerate() {
            for (e, part) in ends[y / 16 * n..].iter_mut().zip(line.chunks(16)) {
                let (lo, hi) = part.iter().fold((e[0], e[1]), |(a, b), v| (if *v < a { *v } else { a }, if *v > b { *v } else { b }));
                *e = [lo, hi];
            }
        }
        Blocks { n, ends }
    }

    fn sure(&self, x: f32, y: f32, reach: f32, from: f32, to: f32, size: usize) -> Option<f32> {
        if !(x >= reach && y >= reach && x + reach < size as f32 && y + reach < size as f32) {
            return None;
        }
        let (x0, x1, y0, y1) = ((x - reach) as usize / 16, (x + reach) as usize / 16, (y - reach) as usize / 16, (y + reach) as usize / 16);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for v in y0..=y1 {
            for e in &self.ends[v * self.n + x0..=v * self.n + x1] {
                lo = lo.min(e[0]);
                hi = hi.max(e[1]);
            }
        }
        if to <= lo { Some(1.0) } else if from > hi { Some(0.0) } else { None }
    }
}

struct ConeShadow {
    blocks: Blocks,
    size: usize,
    depth: Vec<f32>,
    at: V3,
    right: V3,
    up: V3,
    dir: V3,
    k: f32,
}

impl ConeShadow {
    fn new<'a>(tris: impl Iterator<Item = Face<'a>>, at: V3, dir: V3, half: f32, reach: f32) -> Self {
        let size = 720usize;
        let right = norm(cross(dir, if dir[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let mut s = ConeShadow { blocks: Blocks { n: 0, ends: vec![] }, size, depth: vec![0.0; size * size], at, right, up: cross(right, dir), dir, k: size as f32 / 2.0 / (half * 1.03).tan() };
        for t in tris {
            let q = t.p.map(|p| s.project(p));
            if q.iter().any(|v| v[2] < 0.04) || q.iter().all(|v| v[2] > reach) {
                continue;
            }
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if area.abs() < 1e-9 {
                continue;
            }
            let sides = |c: usize| {
                let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[c]), b.max(v[c])));
                (lo.floor().max(0.0) as usize, hi.ceil().clamp(-1.0, size as f32 - 1.0) as isize)
            };
            let ((x0, x1), (y0, y1)) = (sides(0), sides(1));
            if x1 < x0 as isize || y1 < y0 as isize {
                continue;
            }
            let inv = 1.0 / area;
            let close = q.map(|v| 1.0 / v[2]);
            let step = slope(&q, inv, close);
            for y in y0..=y1 as usize {
                let Some((xa, xb)) = row(&q, inv, y as f32 + 0.5, x0, x1 as usize) else { continue };
                let from = dot(weights(&q, inv, xa as f32 + 0.5, y as f32 + 0.5), close);
                for (i, d) in s.depth[y * size + xa..=y * size + xb].iter_mut().enumerate() {
                    *d = d.max(from + step * i as f32);
                }
            }
        }
        s.depth.iter_mut().for_each(|d| *d = if *d > 0.0 { 1.0 / *d } else { f32::MAX });
        s.blocks = Blocks::new(&s.depth, size);
        s
    }

    fn project(&self, p: V3) -> V3 {
        let d = sub(p, self.at);
        let z = dot(d, self.dir);
        let k = self.k / z.max(1e-4);
        let h = self.size as f32 / 2.0;
        [dot(d, self.right) * k + h, dot(d, self.up) * k + h, z]
    }

    fn light(&self, p: V3, n: V3) -> f32 {
        let far = dot(sub(p, self.at), self.dir).max(0.0);
        let px = far / self.k;
        let q = self.project(add(p, mul(n, px * 3.0 + 0.004)));
        let bias = px * 3.0 + 0.004;
        if let Some(v) = self.blocks.sure(q[0], q[1], 5.0, q[2] - bias, q[2] - bias, self.size) {
            return v;
        }
        let mut lit = 0.0;
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                let (x, y) = ((q[0] + dx as f32 * 1.7).floor() as i32, (q[1] + dy as f32 * 1.7).floor() as i32);
                let open = x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 || q[2] - bias <= self.depth[y as usize * self.size + x as usize];
                lit += open as u8 as f32;
            }
        }
        lit / 25.0
    }
}

fn blurred(from: &[[f32; 3]], w: usize, h: usize, sigma: f32) -> Vec<[f32; 3]> {
    let r = ((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0;
    let (whole, part) = (r.floor() as isize, r.fract());
    let size = 1.0 + 2.0 * r;
    let smear = |mut a: Vec<[f32; 3]>, wide: usize, tall: usize| {
        let mut b = vec![[0.0f32; 3]; a.len()];
        let none = vec![[0.0f32; 3]; wide];
        let mut sum = vec![[0.0f32; 3]; wide];
        for _ in 0..3 {
            let line = |i: isize| if i < 0 || i >= tall as isize { &none[..] } else { &a[i as usize * wide..(i as usize + 1) * wide] };
            sum.fill([0.0; 3]);
            (-whole..=whole).filter(|i| *i >= 0 && *i < tall as isize).for_each(|i| sum.iter_mut().zip(line(i)).for_each(|(s, v)| *s = add(*s, *v)));
            for (i, to) in b.chunks_exact_mut(wide).enumerate() {
                let i = i as isize;
                let (before, after, gone) = (line(i - whole - 1), line(i + whole + 1), line(i - whole));
                for ((((o, s), p), q), g) in to.iter_mut().zip(&mut sum).zip(before).zip(after).zip(gone) {
                    for c in 0..3 {
                        o[c] = ((s[c] + (p[c] + q[c]) * part) / size).max(0.0);
                        s[c] = s[c] + q[c] - g[c];
                    }
                }
            }
            std::mem::swap(&mut a, &mut b);
        }
        a
    };
    let turned = |a: &[[f32; 3]], w: usize, h: usize| -> Vec<[f32; 3]> { (0..w).flat_map(|x| (0..h).map(move |y| a[y * w + x])).collect() };
    let across = smear(turned(from, w, h), h, w);
    smear(turned(&across, h, w), w, h)
}

const FAINT: f32 = 0.0008;
const STEP: usize = 16;

fn bloom(out: &mut [u8], kept: &[u8], halo: Vec<V3>, [w, h, hw, hh]: [usize; 4], gain: f32) {
    let sum: f32 = halo.iter().map(|c| c[0].max(c[1]).max(c[2]).min(1.5)).sum();
    if sum <= 0.0 {
        return;
    }
    let share = sum / (hw * hh) as f32;
    let gain = gain / (1.0 + (share / 0.014).powi(2));
    let tall = hh as f32;
    let layers = [(0.012, 0.5), (0.045, 0.7), (0.13, 0.8)].map(|(s, k)| (blurred(&halo, hw, hh, (s * tall).max(0.7)), k * gain));
    let light: Vec<V3> = (0..hw * hh).map(|i| [0, 1, 2].map(|c| layers.iter().map(|(l, k)| l[i][c] * k).sum())).collect();
    let back: [f32; 256] = std::array::from_fn(|v| lin(v as f32 / 255.0));
    let table = shades();
    let ends: Vec<Option<(usize, usize)>> = light.chunks_exact(hw).map(|row| {
        let loud = |c: &V3| c[0].max(c[1]).max(c[2]) >= FAINT;
        row.iter().position(loud).map(|a| (a, row.iter().rposition(loud).unwrap_or(a)))
    }).collect();
    let place = |k: usize, most: usize| {
        let u = ((k as f32 + 0.5) / 8.0 - 0.5).clamp(0.0, most as f32 - 1.0);
        (u as usize, (u as usize + 1).min(most - 1), u.fract())
    };
    let columns: Vec<_> = (0..w).map(|x| place(x, hw)).collect();
    let across = |y: usize, to: &mut [Vec<f32>; 3]| {
        let row = &light[y * hw..(y + 1) * hw];
        for (c, to) in to.iter_mut().enumerate() {
            to.iter_mut().zip(&columns).for_each(|(o, (a, b, f))| *o = row[*a][c] * (1.0 - f) + row[*b][c] * f);
        }
    };
    let mut rows = [0; 2].map(|_| (usize::MAX, [0; 3].map(|_| vec![0.0f32; w])));
    for y in 0..h {
        let (y0, y1, fy) = place(y, hh);
        let Some((from, to)) = [ends[y0], ends[y1]].into_iter().flatten().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
        if rows[1].0 == y0 {
            rows.swap(0, 1);
        }
        for (row, y) in rows.iter_mut().zip([y0, y1]) {
            if row.0 != y {
                across(y, &mut row.1);
                row.0 = y;
            }
        }
        let gy = 1.0 - fy;
        let (from, to) = ((from * 8).saturating_sub(8), (to * 8 + 16).min(w));
        let line = &mut out[y * w * 4..(y + 1) * w * 4];
        for x in (from..to).step_by(STEP) {
            let n = STEP.min(to - x);
            let px = &mut line.as_chunks_mut::<4>().0[x..x + n];
            let kept = &kept[y * w + x..y * w + x + n];
            let mut free = [0.0f32; STEP];
            free.iter_mut().zip(kept).for_each(|(f, k)| *f = 1.0 - *k as f32 / 255.0);
            let mut g = [[0.0f32; STEP]; 3];
            for (c, g) in g.iter_mut().enumerate() {
                let (a, b) = (&rows[0].1[c][x..x + n], &rows[1].1[c][x..x + n]);
                for (((g, a), b), free) in g.iter_mut().zip(a).zip(b).zip(&free) {
                    *g = (a * gy + b * fy) * free;
                }
            }
            let top: [f32; STEP] = std::array::from_fn(|i| g[0][i].max(g[1][i]).max(g[2][i]));
            if top.iter().all(|t| *t < FAINT) {
                continue;
            }
            let (mut a, mut na) = ([1.0f32; STEP], [1.0f32; STEP]);
            a.iter_mut().zip(px.iter()).for_each(|(a, p)| *a = p[3] as f32 / 255.0);
            na.iter_mut().zip(&a).zip(&top).for_each(|((n, a), t)| *n = a + (1.0 - a) * t.min(1.0));
            let mut to = [[0u32; STEP]; 3];
            for (c, (to, g)) in to.iter_mut().zip(&g).enumerate() {
                let mut now = [0.0f32; STEP];
                now.iter_mut().zip(px.iter()).for_each(|(n, p)| *n = back[p[c] as usize]);
                for (((now, a), na), g) in now.iter_mut().zip(&a).zip(&na).zip(g) {
                    let had = *now * a;
                    *now = (had + g * (1.0 - had)) / na;
                }
                if now.iter().any(|v| *v > 0.75) {
                    now.iter_mut().for_each(|v| *v = unroll(*v));
                }
                to.iter_mut().zip(&now).for_each(|(t, v)| *t = ((v * 0.25).clamp(0.0, 1.0).sqrt() * 16384.0 + 0.5) as u32);
            }
            for (i, p) in px.iter_mut().enumerate().filter(|(i, _)| top[*i] >= FAINT) {
                (0..3).for_each(|c| p[c] = table[to[c][i] as usize].max(p[c]));
                p[3] = (na[i] * 255.0 + 0.5) as u8;
            }
        }
    }
}

struct Rig {
    key: V3,
    side: V3,
    home: f32,
    lamp: V3,
}

impl Rig {
    fn new(air: &Air) -> Rig {
        let light = 0.2126 * air.sky[0] + 0.7152 * air.sky[1] + 0.0722 * air.sky[2];
        Rig {
            key: norm([air.sun[0], air.sun[1].max(0.2) + 0.25, air.sun[2]]),
            side: norm([-air.sun[0] - 0.4 * air.sun[2], 0.3, -air.sun[2] + 0.4 * air.sun[0]]),
            home: air.sun[0].atan2(air.sun[2]),
            lamp: [0, 1, 2].map(|c| air.sky[c].max(0.55 * (air.sky[c] * 0.6 + light * 0.4) / light.max(0.02))),
        }
    }
}

struct Patch {
    who: u32,
    z: [f32; 4],
    soft: [Soft; 4],
    even: bool,
}

#[derive(Clone, Copy)]
struct Nearby {
    row: usize,
    who: u32,
    p: V3,
    n: V3,
    soft: Soft,
}

#[derive(Clone, Copy)]
struct Soft {
    lit: f32,
    open: f32,
    tone: V3,
    lamps: [f32; 4],
}

impl Soft {
    fn far(&self, o: &Soft) -> f32 {
        let lamps = (0..4).map(|i| (self.lamps[i] - o.lamps[i]).abs()).fold(0.0, f32::max);
        (self.lit - o.lit).abs().max((self.open - o.open).abs()).max(lamps)
    }

    #[inline]
    fn mix(&self, o: &Soft, k: f32) -> Soft {
        let m = |a: f32, b: f32| a + (b - a) * k;
        let ([a, b, c], [d, e, f]) = (self.tone, o.tone);
        let ([p, q, r, s], [t, u, v, w]) = (self.lamps, o.lamps);
        Soft { lit: m(self.lit, o.lit), open: m(self.open, o.open), tone: [m(a, d), m(b, e), m(c, f)], lamps: [m(p, t), m(q, u), m(r, v), m(s, w)] }
    }
}

struct Floor {
    y: f32,
    color: V3,
    half: [f32; 2],
    mid: [f32; 2],
}

static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
type Kept<T> = std::sync::Mutex<Vec<(u64, u64, std::sync::Arc<T>)>>;
static NOOKS: Kept<Nook> = std::sync::Mutex::new(Vec::new());
static MAPS: Kept<ShadowMap> = std::sync::Mutex::new(Vec::new());

struct Number(u64);

impl Drop for Number {
    fn drop(&mut self) {
        let maps = MAPS.lock().map(|mut l| l.extract_if(.., |x| x.1 == self.0).collect::<Vec<_>>());
        let nooks = NOOKS.lock().map(|mut l| l.extract_if(.., |x| x.1 == self.0).collect::<Vec<_>>());
        drop((maps, nooks));
    }
}

fn kept<T>(all: &Kept<T>, id: u64, key: impl std::hash::Hash, make: impl FnOnce() -> T) -> std::sync::Arc<T> {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    let key = BuildHasherDefault::<DefaultHasher>::default().hash_one((id, key));
    if let Some(x) = all.lock().ok().and_then(|l| l.iter().find(|x| x.0 == key).map(|x| x.2.clone())) {
        return x;
    }
    let made = std::sync::Arc::new(make());
    if let Ok(mut l) = all.lock() {
        l.retain(|x| x.0 != key);
        l.push((key, id, made.clone()));
        if l.len() > 2 {
            l.remove(0);
        }
    }
    made
}

pub fn keeps() -> (usize, usize, usize) {
    let m = MAPS.lock().map_or(0, |l| l.iter().map(|x| x.2.heft()).sum::<usize>());
    let (n, k) = NOOKS.lock().map_or((0, 0), |l| (l.iter().map(|x| x.2.heft()).sum::<usize>(), l.len()));
    (m >> 20, n >> 20, k)
}

impl ShadowMap {
    fn heft(&self) -> usize {
        self.depth.len() * 4 + self.spans.len() * 8 + self.fine.len() * 16 + self.rough.len() * 16 + self.least.len() * 4
    }
}

impl Nook {
    fn heft(&self) -> usize {
        self.near.len() * 4 + self.mid.len() * 16 + self.far.len() * 16
    }
}

pub fn ledger(film: &crate::film::Film) {
    use crate::room::sum;
    let mut told = std::collections::HashSet::new();
    let k = |b: usize| format!("{:.1}", b as f64 / 1048576.0);
    let all: Vec<&Lend> = crate::render::worlds(film).collect();
    let tags: Vec<u64> = all.iter().map(|l| l.tag).collect();
    eprintln!("LEDGER {} worlds, {} different by tag", tags.len(), tags.iter().collect::<std::collections::HashSet<_>>().len());
    let spots: usize = film.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| if let crate::film::Kind::Clip(c) = &n.kind { c.spots.as_ref() } else { None }).map(|s| s.at.iter().map(|a| a.len() * 16 + 24).sum::<usize>() + s.eye.len() * 28).sum();
    eprintln!("LEDGER places of the things in every frame: {} MB", k(spots));
    let mut meshes: std::collections::HashMap<u64, usize> = Default::default();
    let (mut mesh_all, mut rests) = (0, 0);
    for l in all {
        let held = l.get();
        let a = sum();
        let r = Rest::of(held.as_ref().as_ref().unwrap());
        let b = sum();
        let sets: usize = r.shots.iter().flat_map(|s| &s.0).flatten().map(|p| p.len() * 12 + 24).sum();
        eprintln!("LEDGER rest of {:x}: {} MB, camera points {}, words {}, html {}", l.tag, k(b.saturating_sub(a)), k(sets), k(r.said.iter().map(|s| s.boxes.len() * 16 + 40).sum()), k(l.script.html.len()));
        rests += b.saturating_sub(a);
        drop(r);
        drop(held);
        if !told.insert(l.tag) {
            continue;
        }
        let a = sum();
        let w = l.again().unwrap();
        let b = sum();
        let mesh = |m: &Mesh| m.pos.len() * 32 + m.tri.len() * 14;
        let bodies: usize = w.things.iter().map(|t| mesh(&t.mesh) + t.outer.as_ref().map_or(0, &mesh)).sum();
        for t in &w.things {
            let key = crate::film::hash(&t.mesh.pos.iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
            meshes.insert(key, mesh(&t.mesh));
        }
        mesh_all += bodies;
        let mut seen = std::collections::HashSet::new();
        let tex: usize = w.things.iter().flat_map(|t| &t.mesh.mats).filter_map(|m| m.texture.as_ref()).filter(|x| seen.insert(std::sync::Arc::as_ptr(x))).map(|x| x.px.weight() + x.a.as_ref().map_or(0, |a| a.len())).sum();
        let sets: usize = w.shots.iter().flat_map(|s| &s.sets).flatten().map(|p| p.len() * 12 + 24).sum();
        let (maps, nooks, _) = keeps();
        let c = sum();
        let begun = std::time::Instant::now();
        let px = w.frame(0.3, film.w as usize, film.h as usize);
        let once = begun.elapsed().as_secs_f64();
        drop(px);
        let d = sum();
        let (maps2, nooks2, _) = keeps();
        eprintln!("LEDGER world {:x}: store says {}, really {} before its first frame (meshes {}, textures {}, camera points {}), {} more after it (kept maps {maps}->{maps2}, light grids {nooks}->{nooks2}), rest {}, things {}, triangles {}, frame {once:.2} s", l.tag, k(l.size), k(b.saturating_sub(a)), k(bodies), k(tex), k(sets), k(d.saturating_sub(c)), k(0), w.things.len(), w.things.iter().map(|t| t.mesh.tri.len()).sum::<usize>());
    }
    eprintln!("LEDGER what stays for every world (rest) {} MB; meshes in different worlds {} MB, of them different {} MB", k(rests), k(mesh_all), k(meshes.values().sum()));
}

#[derive(Clone)]
struct Nook {
    cell: f32,
    low: V3,
    n: [usize; 3],
    near: Vec<f32>,
    mid: Vec<[f32; 4]>,
    far: Vec<[f32; 4]>,
    floor: Option<f32>,
}

fn hump(u: f32) -> f32 {
    let u = u.abs();
    if u < 1.0 { (4.0 - 6.0 * u * u + 3.0 * u * u * u) / 6.0 } else if u < 2.0 { (2.0 - u).powi(3) / 6.0 } else { 0.0 }
}

fn halve(from: &[[f32; 4]], n: [usize; 3]) -> Vec<[f32; 4]> {
    let m = n.map(|v| v / 2);
    let mut out = vec![[0.0f32; 4]; m[0] * m[1] * m[2]];
    let k = [0.125f32, 0.375, 0.375, 0.125];
    for (z, y, x) in (0..n[2]).flat_map(|z| (0..n[1]).flat_map(move |y| (0..n[0]).map(move |x| (z, y, x)))) {
        let v = from[(z * n[1] + y) * n[0] + x];
        if v[3] <= 0.0 {
            continue;
        }
        let ends = |a: usize, top: usize| {
            let here = a / 2;
            let other = if a % 2 == 0 { here.wrapping_sub(1) } else { here + 1 };
            [(here, k[1]), (other, k[0])].map(|(i, w)| if i < top { (i, w) } else { (0, 0.0) })
        };
        let (ex, ey, ez) = (ends(x, m[0]), ends(y, m[1]), ends(z, m[2]));
        for (iz, wz) in ez {
            for (iy, wy) in ey {
                for (ix, wx) in ex {
                    let w = wx * wy * wz * 2.0;
                    let o = &mut out[(iz * m[1] + iy) * m[0] + ix];
                    (0..4).for_each(|c| o[c] += v[c] * w);
                }
            }
        }
    }
    out
}

#[inline(always)]
fn grow(lo: &mut V3, hi: &mut V3, points: &[V3; 3]) {
    for p in points {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
}

impl Nook {
    fn new<'a>(id: u64, still: impl Iterator<Item = (Face<'a>, f32)> + Clone, loose: impl Iterator<Item = (Face<'a>, f32)> + Clone, color: impl Fn(&Face) -> V3, cell: f32, focus: V3, floor: Option<f32>) -> Option<std::sync::Arc<Nook>> {
        let block = cell * 4.0;
        let most = [30i32, 18, 30];
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        still.clone().chain(loose.clone()).for_each(|(t, _)| grow(&mut lo, &mut hi, &t.p));
        let at = [0, 1, 2].map(|i| (focus[i] / block).round() as i32);
        let from = [0, 1, 2].map(|i| ((lo[i] / block).floor().clamp(-1e6, 1e6) as i32 - 2).max(at[i] - most[i] / 2));
        let to = [0, 1, 2].map(|i| ((hi[i] / block).ceil().clamp(-1e6, 1e6) as i32 + 2).min(at[i] + most[i] / 2));
        if still.clone().chain(loose.clone()).next().is_none() || (0..3).any(|i| to[i] <= from[i]) {
            return None;
        }
        let n = [0, 1, 2].map(|i| (to[i] - from[i]) as usize * 4);
        let low = from.map(|v| v as f32 * block);
        let m = n.map(|v| v / 2);
        let all = loose.clone().next().is_none();
        let held = kept(&NOOKS, id, (all, from, to, floor.map(f32::to_bits)), || {
            let mut own = Nook { cell, low, n, near: vec![0.0f32; n[0] * n[1] * n[2]], mid: vec![[0.0f32; 4]; m[0] * m[1] * m[2]], far: vec![], floor };
            own.fill(still, &color);
            if all {
                own.far = halve(&own.mid, m);
            }
            own
        });
        if all {
            return Some(held);
        }
        let mut own = (*held).clone();
        own.fill(loose, &color);
        own.far = halve(&own.mid, m);
        Some(std::sync::Arc::new(own))
    }

    fn fill<'a>(&mut self, tris: impl Iterator<Item = (Face<'a>, f32)>, color: &impl Fn(&Face) -> V3) {
        let Nook { cell, low, n, near, mid, .. } = self;
        let (cell, low, n) = (*cell, *low, *n);
        let m = n.map(|v| v / 2);
        let inv = 1.0 / cell;
        let top = n.map(|v| v as f32 - 1.0);
        let half = m.map(|v| v as f32 - 1.0);
        let mut put = |p: V3, k: f32, c: V3| {
            let q = [(p[0] - low[0]) * inv - 0.5, (p[1] - low[1]) * inv - 0.5, (p[2] - low[2]) * inv - 0.5];
            if (0..3).any(|i| !(q[i] >= 1.0 && q[i] < top[i] - 1.0)) {
                return;
            }
            let b = [q[0] as usize, q[1] as usize, q[2] as usize];
            let f = [q[0] - b[0] as f32, q[1] - b[1] as f32, q[2] - b[2] as f32];
            for (dz, wz) in [(0, 1.0 - f[2]), (1, f[2])] {
                for (dy, wy) in [(0, 1.0 - f[1]), (1, f[1])] {
                    let i = ((b[2] + dz) * n[1] + b[1] + dy) * n[0] + b[0];
                    let w = k * wz * wy;
                    let two = &mut near[i..i + 2];
                    two[0] += w * (1.0 - f[0]);
                    two[1] += w * f[0];
                }
            }
            let mid_at = |i: usize| ((p[i] - low[i]) * inv * 0.5 - 0.5).clamp(0.0, half[i] - 0.001);
            let q = [mid_at(0), mid_at(1), mid_at(2)];
            let b = [q[0] as usize, q[1] as usize, q[2] as usize];
            let f = [q[0] - b[0] as f32, q[1] - b[1] as f32, q[2] - b[2] as f32];
            let v = [c[0], c[1], c[2], 1.0];
            for (dz, wz) in [(0, 1.0 - f[2]), (1, f[2])] {
                for (dy, wy) in [(0, 1.0 - f[1]), (1, f[1])] {
                    let i = ((b[2] + dz) * m[1] + b[1] + dy) * m[0] + b[0];
                    let w = k * 0.25 * wz * wy;
                    let two = &mut mid[i..i + 2];
                    let vw = v.map(|v| v * w);
                    two[0] = std::array::from_fn(|c| two[0][c] + vw[c] * (1.0 - f[0]));
                    two[1] = std::array::from_fn(|c| two[1][c] + vw[c] * f[0]);
                }
            }
        };
        tris.for_each(|(t, fade)| {
            let (a, b) = (sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
            let x = cross(a, b);
            let area = dot(x, x).sqrt() * 0.5 * inv * inv * fade;
            if area <= 0.0 {
                return;
            }
            let c = sub(b, a);
            let long = dot(a, a).max(dot(b, b)).max(dot(c, c)).sqrt() * inv;
            let parts = (long / 1.1).ceil().clamp(1.0, 500.0) as usize;
            let tone = color(&t);
            let (part, step) = (area / (parts * parts) as f32, 1.0 / parts as f32);
            for i in 0..parts {
                let start = add(t.p[0], mul(a, (i as f32 + 1.0 / 3.0) * step));
                let (mut j0, mut j1) = (0.0f32, (parts - i) as f32);
                if parts > 8 {
                    for k in 0..3 {
                        let (s, d) = (start[k] - low[k], b[k] * step);
                        let end = n[k] as f32 * cell;
                        if d.abs() > 1e-9 {
                            let (u, v) = (-s / d, (end - s) / d);
                            j0 = j0.max(u.min(v) - 1.0);
                            j1 = j1.min(u.max(v) + 1.0);
                        } else if s < 0.0 || s > end {
                            j1 = -1.0;
                        }
                    }
                }
                if j1 <= j0 {
                    continue;
                }
                for j in j0 as usize..(j1.ceil() as usize).min(parts - i) {
                    let p = add(start, mul(b, (j as f32 + 1.0 / 3.0) * step));
                    put(p, part, tone);
                    if i + j + 1 < parts {
                        put(add(p, mul(add(a, b), step / 3.0)), part, tone);
                    }
                }
            }
        });
    }

    fn close(&self, p: V3) -> f32 {
        let q = [0, 1, 2].map(|i| (p[i] - self.low[i]) / self.cell - 0.5);
        if (0..3).any(|i| !(q[i] >= 0.0 && q[i] < self.n[i] as f32 - 1.0)) {
            return 0.0;
        }
        let b = q.map(|v| v as usize);
        let f = [0, 1, 2].map(|i| q[i] - b[i] as f32);
        let line = |dy: usize, dz: usize| {
            let i = ((b[2] + dz) * self.n[1] + b[1] + dy) * self.n[0] + b[0];
            self.near[i] + (self.near[i + 1] - self.near[i]) * f[0]
        };
        let (a, c) = (line(0, 0) + (line(1, 0) - line(0, 0)) * f[1], line(0, 1) + (line(1, 1) - line(0, 1)) * f[1]);
        a + (c - a) * f[2]
    }

    fn wide(&self, p: V3, far: bool) -> [f32; 4] {
        if let Some(level) = wide::level() {
            return self.seen(level, p, far);
        }
        let (grid, k) = if far { (&self.far, 4) } else { (&self.mid, 2) };
        let n = self.n.map(|v| v / k);
        let q = [0, 1, 2].map(|i| (p[i] - self.low[i]) / (self.cell * k as f32) - 0.5);
        if (0..3).any(|i| !(q[i] >= 0.0 && q[i] < n[i] as f32 - 1.0)) {
            return [0.0; 4];
        }
        let b = q.map(|v| v as usize);
        let f = [0, 1, 2].map(|i| q[i] - b[i] as f32);
        let mut out = [0.0f32; 4];
        for (dz, wz) in [(0, 1.0 - f[2]), (1, f[2])] {
            for (dy, wy) in [(0, 1.0 - f[1]), (1, f[1])] {
                let i = ((b[2] + dz) * n[1] + b[1] + dy) * n[0] + b[0];
                let w = wz * wy;
                (0..4).for_each(|c| out[c] += (grid[i][c] * (1.0 - f[0]) + grid[i + 1][c] * f[0]) * w);
            }
        }
        out
    }

    fn around(&self, p: V3, n: V3) -> (f32, V3) {
        let up = n[1].max(0.0);
        let at = |k: f32| add(p, mul(n, self.cell * 1.7 * k));
        let (a, b, c) = (at(1.0), at(2.0), at(4.0));
        let mut d = [self.close(a), 0.0, 0.0];
        let (m, f) = (self.wide(b, false), if up > 0.05 { self.wide(c, true) } else { [0.0; 4] });
        (d[1], d[2]) = (m[3], f[3]);
        if let Some(y) = self.floor.filter(|y| p[1] >= *y - 1e-4) {
            d[0] += hump((a[1] - y) / self.cell);
            d[1] += hump((b[1] - y) / self.cell / 2.0);
            d[2] += hump((c[1] - y) / self.cell / 4.0);
        }
        let shut = d[0] * 0.75 + d[1] * (0.2 + 0.5 * up) + d[2] * 0.55 * smooth(0.05, 1.0, up);
        let sum = m[3] + f[3];
        let tone = if sum > 1e-5 { [0, 1, 2].map(|i| (m[i] + f[i]) / sum) } else { [0.0; 3] };
        (grown(-shut), tone)
    }

    fn between(&self, p: V3, lamp: V3) -> f32 {
        let d = sub(lamp, p);
        let long = dot(d, d).sqrt();
        let end = long - self.cell * 9.0;
        if end <= self.cell * 2.0 {
            return 1.0;
        }
        let steps = 6;
        let step = end / steps as f32;
        let far = smooth(3.5, 6.5, step / self.cell);
        let dir = mul(d, 1.0 / long);
        let sum = |far: bool| (0..steps).map(|i| self.wide(add(p, mul(dir, (i as f32 + 0.5) * step)), far)[3]).sum::<f32>() * step / self.cell / if far { 4.0 } else { 2.0 };
        let shut = if far < 1.0 { sum(false) * (1.0 - far) } else { 0.0 } + if far > 0.0 { sum(true) * far } else { 0.0 };
        grown(-shut * 2.2 * smooth(2.0, 6.0, end / self.cell))
    }

    fn mirror(&self, p: V3, r: V3) -> [f32; 4] {
        let (mut out, mut left) = ([0.0f32; 3], 1.0f32);
        for (k, far) in [(4.0, false), (7.5, false), (13.0, true), (21.0, true)] {
            let v = self.wide(add(p, mul(r, self.cell * k)), far);
            if v[3] > 1e-4 {
                let a = left * (1.0 - grown(-v[3] * 1.6));
                (0..3).for_each(|c| out[c] += v[c] / v[3] * a);
                left -= a;
            }
        }
        [out[0], out[1], out[2], 1.0 - left]
    }
}

struct Sea {
    amp: f32,
    long: f32,
    speed: f32,
    deep: f32,
    shore: bool,
}

impl Sea {
    fn beat(&self, t: f32) -> f32 {
        t * (9.8 * std::f32::consts::TAU / self.long).sqrt() * 0.5 * self.speed
    }

    fn rise(&self, x: f32, z: f32, t: f32) -> f32 {
        if self.amp <= 0.0 {
            return 0.0;
        }
        let k = std::f32::consts::TAU / self.long;
        let w = self.beat(t);
        let peak = |s: f32| 2.0 * grown(wave(s) - 1.0) - 0.73;
        let bend = noise([x * 0.9 / self.long, z * 0.25 / self.long, t * 0.12]) * 1.5;
        let set = 0.8 + 0.35 * noise([x * 0.45 / self.long, (z * k - w) * 0.16, 4.0]);
        let h = 0.72 * set * peak(k * z - w + bend) + 0.2 * peak(1.9 * k * (0.9 * z + 0.44 * x) - 1.38 * w) + 0.11 * peak(3.1 * k * (0.85 * z - 0.53 * x) - 1.76 * w);
        let calm = if self.shore { smooth(0.0, self.long * 1.1, self.deep - z) } else { 1.0 };
        let far = smooth(self.deep * 1.6, self.deep, -z);
        self.amp * (h * far + 0.5) * calm
    }

    fn wash(&self, x: f32, z: f32, t: f32) -> f32 {
        if !self.shore {
            return 0.0;
        }
        let near = (1.0 - (self.deep - z) / (self.long * 1.2)).clamp(0.0, 1.0);
        self.long * 0.22 * near * near * ((self.beat(t) * 0.5 + x * 0.4 / self.long).sin() + 0.8 * noise([x * 1.1 / self.long, 7.0, t * 0.25]))
    }

    fn look(&self, x: f32, z: f32, t: f32, base: V3, blur: f32) -> (V3, f32) {
        let h = if self.amp > 0.0 { self.rise(x, z, t) / self.amp - 0.5 } else { 0.0 };
        let shore = if self.shore { (self.deep - z) / self.long } else { 9.0 };
        let lift = smooth(-0.4, 1.1, h) * 0.55 + smooth(1.5, 0.0, shore) * 0.75;
        let light = [0, 1, 2].map(|c| base[c] * 1.25 + [0.05, 0.13, 0.12][c]);
        let body = [0, 1, 2].map(|c| base[c] * 0.62 + (light[c] - base[c] * 0.62) * lift.min(1.0));
        let q = [x * 5.0 / self.long, z * 5.0 / self.long, t * 0.35];
        let lace = cloud(q, 4, blur * 5.0 / self.long);
        let thin = 1.0 - (cloud([q[0] * 1.7, q[1] * 1.7, q[2] + 9.0], 3, blur * 8.0 / self.long) * 3.2).abs();
        let crest = if self.amp > 0.0 { smooth(0.72, 1.02, h + lace * 0.55) + smooth(0.25, 0.8, h) * smooth(0.72, 0.98, thin) * 0.55 } else { 0.0 };
        let edge = smooth(0.17, 0.05, shore + lace * 0.16) + smooth(0.75, 0.1, shore) * smooth(0.6, 0.95, thin) * 0.75;
        let foam = (crest + edge).clamp(0.0, 1.0);
        ([0, 1, 2].map(|c| body[c] + ([0.93, 0.96, 0.96][c] - body[c]) * foam), foam)
    }

    fn ripple(&self, x: f32, z: f32, t: f32, blur: f32) -> [f32; 2] {
        let mut held: Cubes = [None; 5];
        let mut f = |x: f32, z: f32| {
            let a = (1.0 - blur * 3.0).clamp(0.0, 1.0);
            let b = (1.0 - blur * 9.0).clamp(0.0, 1.0);
            noise_in([x * 2.1, z * 3.0 - t * 1.1, t * 0.7], &mut held[0]) * 0.05 * a + if b > 0.0 { noise_in([x * 6.3 + 4.0, z * 8.0 - t * 2.0, t * 1.1], &mut held[1]) * 0.014 * b } else { 0.0 }
        };
        let e = blur.max(0.01);
        let h = f(x, z);
        [(f(x + e, z) - h) / e, (f(x, z + e) - h) / e]
    }
}

#[derive(Clone)]
struct Group {
    loud: Option<(String, String, String, bool)>,
    id: Option<String>,
    pos: Vec<Num>,
    turn: Vec<Num>,
    scale: Vec<Num>,
    fade: Num,
    show: Option<(f64, f64)>,
    float: bool,
    scenery: bool,
    far: bool,
    thing: Option<String>,
    ask: Option<crate::physics::Ask>,
    joints: Vec<(String, Num)>,
}

#[derive(Clone, Copy)]
enum Woven {
    Rope(f32),
    Chain(f32),
    Sheet(usize),
}

struct Weave {
    kind: Woven,
    line: Vec<V3>,
    long: f64,
    spec: String,
    mass: f64,
    falls: Option<f64>,
    scale: f64,
    spun: Option<std::sync::Arc<crate::rules::Spun>>,
}

impl Weave {
    fn at(&self, t: f64) -> Vec<V3> {
        self.spun.as_ref().filter(|s| !s.frames.is_empty()).map_or_else(|| self.line.clone(), |s| s.at(t))
    }

    fn mesh(&self, line: &[V3]) -> Mesh {
        match self.kind {
            Woven::Rope(r) => tube(line, r, 10, false),
            Woven::Chain(r) => chain(line, r),
            Woven::Sheet(cols) => woven(line, cols),
        }
    }
}

fn chain(line: &[V3], r: f32) -> Mesh {
    let (around, thick) = (14usize, 6usize);
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let mut side = [0.0; 3];
    for (k, p) in line.windows(2).enumerate() {
        let way = norm(sub(p[1], p[0]));
        if k == 0 {
            side = cross(way, if way[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
        }
        side = norm(sub(side, mul(way, dot(side, way))));
        let other = cross(way, side);
        let wide = if k % 2 == 0 { side } else { other };
        let deep = cross(way, wide);
        let mid = mul(add(p[0], p[1]), 0.5);
        let half = dot(sub(p[1], p[0]), sub(p[1], p[0])).sqrt() / 2.0;
        let from = m.pos.len() as u32;
        for i in 0..=around {
            let (s, c) = (i as f32 / around as f32 * std::f32::consts::TAU).sin_cos();
            let out = add(mul(way, c), mul(wide, s));
            let at = add(mid, add(mul(way, c * (half + r * 0.4)), mul(wide, s * r * 2.1)));
            for j in 0..=thick {
                let (sj, cj) = (j as f32 / thick as f32 * std::f32::consts::TAU).sin_cos();
                let n = add(mul(out, cj), mul(deep, sj));
                m.pos.push(add(at, mul(n, r * 0.62)));
                m.nor.push(n);
                m.uv.push([i as f32 / around as f32, j as f32 / thick as f32]);
            }
        }
        let w = thick as u32 + 1;
        for i in 0..around as u32 {
            for j in 0..thick as u32 {
                let (a, b) = (from + i * w + j, from + (i + 1) * w + j);
                m.tri.push([a, b, b + 1]);
                m.tri.push([a, b + 1, a + 1]);
            }
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

fn woven(line: &[V3], cols: usize) -> Mesh {
    let rows = line.len() / cols;
    let at = |r: usize, c: usize| line[r.min(rows - 1) * cols + c.min(cols - 1)];
    let mut m = Mesh { pos: line.to_vec(), nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    for r in 0..rows {
        for c in 0..cols {
            let (x, y) = (sub(at(r, c + 1), at(r, c.saturating_sub(1))), sub(at(r.saturating_sub(1), c), at(r + 1, c)));
            m.nor.push(norm(cross(x, y)));
            m.uv.push([c as f32 / (cols - 1) as f32, r as f32 / (rows - 1) as f32]);
            if r > 0 && c > 0 {
                let i = (r * cols + c) as u32;
                let (a, b) = (i - cols as u32 - 1, i - 1);
                m.tri.push([a, b, i]);
                m.tri.push([a, i, i - cols as u32]);
            }
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

struct Thing {
    live: Option<Live>,
    shows: Option<screen::Shows>,
    grain: Option<grain::Grain>,
    mesh: Mesh,
    outer: Option<Mesh>,
    size: Option<Vec<Num>>,
    remake: Option<(String, usize, f32)>,
    bend: Option<([f32; 3], Num)>,
    tint: Option<(V3, V3, Num, usize)>,
    surface: Option<Surface>,
    wave: Option<(Num, f32, f32)>,
    sea: Option<Sea>,
    flame: Option<u32>,
    fade: Num,
    inside: Vec<usize>,
    rig: Option<crate::model::Rig>,
    speed: Num,
    pos: Vec<Num>,
    turn: Vec<Num>,
    scale: Vec<Num>,
    shine: Option<f32>,
    pourable: bool,
    liquid: bool,
    flat: bool,
    ground: bool,
    closed: bool,
    block: u8,
    endless: bool,
    emit: Option<Emit>,
    show: Option<(f64, f64)>,
    sway: Option<(Num, f32)>,
    leafy: bool,
    thin: bool,
    slab: bool,
    shadow: bool,
    oneside: bool,
    soft: bool,
    mirror: bool,
    coarse: bool,
    kind: &'static str,
    tone: String,
    bulky: String,
    line: Option<String>,
    head: String,
    ask: Option<crate::physics::Ask>,
    weave: Option<Weave>,
    letters: Option<usize>,
    lamps: (usize, usize),
    glass: Option<f32>,
    pool: u8,
    wet: f32,
    air: f32,
    night: bool,
}

fn veil(facing: f32, deep: f32) -> f32 {
    let out = 1.0 + deep;
    let off = (1.0 - facing * facing).max(0.0) * out * out;
    if off >= 1.0 {
        let k = (off.sqrt() - 1.0) / deep;
        return grown(-3.5 * k) * smooth(1.0, 0.6, k);
    }
    let long = (out * out - off).sqrt() - (1.0 - off).sqrt();
    power(long / (out * out - 1.0).sqrt(), 1.6)
}

struct Pond {
    w: usize,
    h: usize,
    px: Vec<u8>,
    lit: Vec<[f32; 4]>,
    on: Vec<bool>,
}

struct Under<'a> {
    y: f32,
    tris: &'a Lits<'a>,
    fades: &'a [f32],
    skins: &'a [Option<Mat>],
    shadow: &'a Option<std::sync::Arc<ShadowMap>>,
    nook: &'a Option<std::sync::Arc<Nook>>,
    far: Option<&'a std::sync::Mutex<Vec<f32>>>,
    lamps: &'a [Bulb],
}

impl Pond {
    fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let gx = (u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.001);
        let gy = (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.001);
        let (i, j, u, v) = (gx as usize, gy as usize, gx.fract(), gy.fract());
        let at = |i: usize, j: usize| {
            self.lit[j.min(self.h - 1) * self.w + i.min(self.w - 1)]
        };
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        [0, 1, 2, 3].map(|k| (a[k] * (1.0 - u) + b[k] * u) * (1.0 - v) + (c[k] * (1.0 - u) + d[k] * u) * v)
    }
}

fn seam(l: &Lit, k: [f32; 3], bevel: bool) -> f32 {
    if bevel {
        return if (0..3).any(|i| dot(l.n[i], l.n[(i + 1) % 3]) < 0.995) { 0.7 } else { 0.0 };
    }
    let near = [0, 1].map(|c| { let q = l.uv[0][c] * k[0] + l.uv[1][c] * k[1] + l.uv[2][c] * k[2]; q.min(1.0 - q) });
    if near[0].min(near[1]) >= 0.06 {
        return 0.0;
    }
    let mut size = [0.0f32; 2];
    for i in 0..3 {
        let j = (i + 1) % 3;
        let d = [0, 1].map(|c| (l.uv[j][c] - l.uv[i][c]).abs());
        let v = sub(l.p[j], l.p[i]);
        let far = dot(v, v).sqrt();
        if d[0] > 0.5 && d[1] < 0.5 {
            size[0] = far;
        }
        if d[1] > 0.5 && d[0] < 0.5 {
            size[1] = far;
        }
    }
    1.0 - smooth(0.0, 0.06, (near[0] * size[0]).min(near[1] * size[1]) / size[0].min(size[1]).max(1e-6))
}

impl Thing {
    fn worn(&self, live: &Live, t: f64) -> Mat {
        let mut m = self.mesh.mats[0].clone();
        let tex = live.seen(t);
        if m.screen.is_none() && tex.a.is_some() && m.cut.is_none() && !m.blend {
            m.cut = Some(0.5);
        }
        m.texture = Some(tex);
        m
    }
}

pub struct World {
    reel: Option<grain::Reel>,
    things: Vec<Thing>,
    groups: Vec<Group>,
    lamps: Vec<Lamp>,
    shots: Vec<Shot>,
    props: Vec<Prop>,
    floor: Option<f32>,
    camera: Vec<Num>,
    look: Vec<Num>,
    fov: Num,
    air: Sky,
    moods: Vec<(f64, f64, Sky)>,
    shadows: bool,
    aa: usize,
    orbit: Option<f64>,
    drift: Option<(f32, f64)>,
    cell: f32,
    id: Number,
    still: Vec<bool>,
    fixed: std::sync::OnceLock<Fixed>,
    skins: chip::Skins,
    clear: Option<keep::Auto>,
    keep: Option<keep::Keep>,
    said: Vec<keep::Said>,
    shy: Vec<bool>,
    pieces: Vec<Option<String>>,
    gone: Vec<usize>,
    bulk: Vec<(V3, V3)>,
    wide: f32,
    blur: f32,
    pub told: crate::physics::Told,
    joins: Vec<carry::Join>,
    carry: carry::Kept,
    window: Option<window::Window>,
    morphs: Vec<morph::Morph>,
    coats: Vec<morph::Coat>,
    heirs: Vec<(usize, usize)>,
    rides: Vec<std::sync::Arc<Ride>>,
    written: usize,
    steam: Vec<plume::Steam>,
}

pub mod keep;
pub mod carry;
pub mod rest;
pub mod lamps;
pub mod brink;
pub mod broad;
mod lens;
mod plume;
mod liquid;
pub(crate) mod window;
pub(crate) mod screen;
pub mod morph;

#[derive(Clone, Copy)]
struct Air {
    sun: V3,
    sky: V3,
    ground: V3,
    back: Option<V3>,
    zenith: Option<V3>,
    horizon: V3,
    stars: f32,
    sunlight: V3,
    haze: Option<f32>,
    spot: Option<f32>,
    dim: f32,
    soft: f32,
    bare: f32,
}

const AIR: [&str; 8] = ["sun", "sunlight", "sky", "ground", "background", "haze", "spot", "stars"];

struct Sky {
    air: Air,
    sun: Option<Vec<Num>>,
    more: [Option<Num>; 3],
}

impl Sky {
    fn read(got: &[(String, String)]) -> Result<Sky, String> {
        let a = |k: &str| got.iter().rev().find(|m| m.0 == k).map(|m| m.1.as_str()).filter(|v| v.contains('{'));
        let live = |k: &str, want: usize| a(k).map(|v| nums(v, want, 0.0).map_err(|m| format!("{k}: {m}"))).transpose();
        let one = |k: &str| live(k, 1).map(|v| v.map(|mut v| v.remove(0)));
        let (sun, more) = (live("sun", 3)?, [one("haze")?, one("spot")?, one("stars")?]);
        let fixed: Vec<(String, String)> = got.iter().map(|(k, v)| (k.clone(), if v.contains('{') && ["haze", "spot", "stars"].contains(&k.as_str()) { "1".to_string() } else { v.clone() })).collect();
        Ok(Sky { air: Air::read(&fixed)?, sun, more })
    }

    fn at(&self, t: f64) -> Air {
        let mut air = self.air;
        if let Some(v) = &self.sun {
            air.sun = norm([0, 1, 2].map(|i| v[i].at(t)));
        }
        let [haze, spot, stars] = &self.more;
        air.haze = haze.as_ref().map(|v| v.at(t).max(0.5)).or(air.haze);
        air.spot = spot.as_ref().map(|v| v.at(t).max(0.1)).or(air.spot);
        air.stars = stars.as_ref().map_or(air.stars, |v| v.at(t).clamp(0.0, 6.0));
        air
    }
}

impl Air {
    fn read(got: &[(String, String)]) -> Result<Air, String> {
        let a = |k: &str| got.iter().rev().find(|m| m.0 == k).map(|m| m.1.as_str());
        let sun = nums(a("sun").unwrap_or("-1 2 1.5"), 3, 0.0)?.iter().map(|n| n.at(0.0)).collect::<Vec<_>>();
        let spot = a("spot").map(|v| v.parse::<f32>().map_err(|_| format!("spot=\"{v}\" is the size of the pool of light around the look point, in units, like spot=\"3\""))).transpose()?.map(|v| v.max(0.1));
        let (zenith, horizon) = match a("background").map(str::trim) {
            Some(v) if v.starts_with("sky") => {
                let tones = tones(v[3..].trim());
                let top = tones.first().map_or(Ok("#5b8fd6"), |c| colour(c).map(|_| c.as_str())).and_then(colour)?;
                let low = tones.get(1).map(|c| colour(c)).transpose()?;
                (Some(top), low.unwrap_or(top.map(|c| c + (1.0 - c) * 0.62)))
            }
            _ => (None, [1.0; 3]),
        };
        Ok(Air {
            sun: norm([sun[0], sun[1], sun[2]]),
            sky: colour(a("sky").unwrap_or("#ffffff"))?,
            sunlight: colour(a("sunlight").unwrap_or("#ffffff"))?,
            ground: colour(a("ground").unwrap_or("#8a8178"))?,
            back: match a("background").map(str::trim) {
                None | Some("none") | Some("transparent") => None,
                Some(v) if v.starts_with("sky") => Some(colour(a("sky").unwrap_or("#ffffff"))?),
                Some(v) => Some(colour(v)?),
            },
            zenith,
            horizon,
            stars: got.iter().rev().find(|m| m.0 == "stars" || m.0 == "night" && zenith.is_some()).map(|m| m.1.as_str()).map(|v| if v.trim().is_empty() { Ok(1.0) } else { v.parse::<f32>().map_err(|_| format!("stars=\"{v}\" is how many stars the sky has: 1 is a clear night, 3 is full of them, 0 is none")) }).transpose()?.unwrap_or(0.0).clamp(0.0, 6.0),
            haze: a("haze").map(|v| v.parse::<f32>().map_err(|_| format!("haze=\"{v}\" is how far away things fade into the sky, in units, like haze=\"30\""))).transpose()?.map(|v| v.max(0.5)),
            spot,
            dim: if spot.is_some() { 1.0 } else { 0.0 },
            soft: if zenith.is_some() || a("bare").is_some() { 0.05 } else { 0.1 },
            bare: if a("bare").is_some() { 1.0 } else { 0.0 },
        })
    }

    fn mix(&self, to: &Air, k: f32) -> Air {
        let v = |a: V3, b: V3| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
        let either = |a: Option<V3>, b: Option<V3>| a.zip(b).map(|(a, b)| v(a, b)).or(a).or(b);
        let far = self.haze.map_or(0.0, |h| 1.0 / h) * (1.0 - k) + to.haze.map_or(0.0, |h| 1.0 / h) * k;
        Air {
            sun: norm(v(self.sun, to.sun)),
            sky: v(self.sky, to.sky),
            ground: v(self.ground, to.ground),
            back: either(self.back, to.back),
            zenith: either(self.zenith, to.zenith),
            horizon: v(self.horizon, to.horizon),
            stars: self.stars + (to.stars - self.stars) * k,
            sunlight: v(self.sunlight, to.sunlight),
            haze: (far > 0.0).then(|| 1.0 / far),
            spot: self.spot.zip(to.spot).map(|(a, b)| a + (b - a) * k).or(self.spot).or(to.spot),
            dim: self.dim + (to.dim - self.dim) * k,
            soft: self.soft + (to.soft - self.soft) * k,
            bare: self.bare + (to.bare - self.bare) * k,
        }
    }

    fn toward(&self, d: V3) -> Option<V3> {
        let Some(z) = self.zenith else { return self.back };
        let up = norm(d)[1];
        let horizon = self.horizon;
        Some(if up >= 0.0 {
            let k = smooth(0.0, 0.55, up);
            let near = dot(norm(d), self.sun).max(0.0);
            let halo = near.powi(24) * 0.35 + near.powi(220) * 0.5 + smooth(0.9988, 0.9992, near) * 1.6;
            [0, 1, 2].map(|c| horizon[c] + (z[c] - horizon[c]) * k + self.sunlight[c] * halo)
        } else {
            let k = smooth(0.0, -0.12, up);
            [0, 1, 2].map(|c| horizon[c] + (self.ground[c] * 0.7 - horizon[c]) * k)
        })
    }
}

fn tones(v: &str) -> Vec<String> {
    let (mut out, mut deep) = (vec![String::new()], 0);
    for c in v.chars() {
        deep += (c == '(') as i32 - (c == ')') as i32;
        if c.is_whitespace() && deep == 0 {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out.retain(|x| !x.is_empty());
    out
}

fn star(d: V3, many: f32, t: f64) -> f32 {
    let d = norm(d);
    let axis = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap_or(2);
    let far = d[axis].abs().max(1e-6);
    let (u, v) = (d[(axis + 1) % 3] / far, d[(axis + 2) % 3] / far);
    let size = 0.05f32;
    let (i, j) = ((u / size).floor(), (v / size).floor());
    let side = axis as u32 * 2 + (d[axis] < 0.0) as u32;
    let mut h = (i as i32 as u32).wrapping_mul(0x9E37_79B1) ^ (j as i32 as u32).wrapping_mul(0x85EB_CA77) ^ side.wrapping_mul(0xC2B2_AE3D);
    let mut next = || {
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        h as f32 / u32::MAX as f32
    };
    if next() > 0.28 * many {
        return 0.0;
    }
    let (x, y) = ((i + 0.15 + 0.7 * next()) * size, (j + 0.15 + 0.7 * next()) * size);
    let big = next().powi(4);
    let phase = next() * std::f32::consts::TAU;
    let away = ((u - x).powi(2) + (v - y).powi(2)).sqrt() / far.recip().max(1.0);
    let wide = 0.0009 + 0.0016 * big;
    let blink = 0.86 + 0.14 * ((t as f32) * (1.2 + 2.0 * big) + phase).sin();
    smooth(wide * 1.6, wide * 0.4, away) * (0.3 + 0.7 * big) * blink * smooth(0.0, 0.18, d[1])
}

struct Lens {
    fwd: V3,
    right: V3,
    up: V3,
    f: f32,
    dot: f32,
}

fn far_stars(d: V3, at: [f32; 2], many: f32, lens: &Lens) -> V3 {
    let d = norm(d);
    let axis = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap_or(2);
    let far = d[axis].abs().max(1e-6);
    let (u, v) = (d[(axis + 1) % 3] / far, d[(axis + 2) % 3] / far);
    let side = axis as u32 * 2 + (d[axis] < 0.0) as u32;
    let mut sum = [0.0; 3];
    for (size, chance, layer) in [(0.024f32, 0.085f32, 0u32), (0.09, 0.05, 1)] {
        let (i, j) = ((u / size).floor(), (v / size).floor());
        let mut h = (i as i32 as u32).wrapping_mul(0x9E37_79B1) ^ (j as i32 as u32).wrapping_mul(0x85EB_CA77) ^ (side + layer * 6 + 7).wrapping_mul(0xC2B2_AE3D);
        let mut next = || {
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297A_2D39);
            h ^= h >> 15;
            h as f32 / u32::MAX as f32
        };
        let (luck, x, y, big, warm) = (next(), (i + 0.12 + 0.76 * next()) * size, (j + 0.12 + 0.76 * next()) * size, next(), next());
        let mut s = [0.0; 3];
        s[axis] = if d[axis] < 0.0 { -1.0 } else { 1.0 };
        s[(axis + 1) % 3] = x;
        s[(axis + 2) % 3] = y;
        let crowd = 1.0 + 1.1 * noise(mul(norm(s), 2.6));
        let deep = dot(s, lens.fwd);
        if luck > chance * many * crowd || deep <= 0.0 {
            continue;
        }
        let k = lens.f / deep;
        let away = ((dot(s, lens.right) * k - at[0]).powi(2) + (dot(s, lens.up) * k - at[1]).powi(2)).sqrt();
        let (wide, light) = if layer == 0 { (0.0013 + 0.0006 * big, 0.05 + 0.3 * big * big * big) } else { (0.0019 + 0.0021 * big * big, 0.35 + 0.65 * big) };
        let wide = wide.max(lens.dot);
        let shown = smooth(wide * 1.5, wide * 0.3, away) * light;
        let tint = [0.72 + 0.28 * (warm * 2.0).min(1.0), 0.84 + 0.12 * (1.0 - (warm * 2.0 - 1.0).abs()), 1.0 - 0.34 * (warm * 2.0 - 1.0).max(0.0)];
        (0..3).for_each(|c| sum[c] += tint[c] * shown);
    }
    sum
}

fn mood(name: Option<&str>) -> Result<&'static [(&'static str, &'static str)], String> {
    Ok(match name.map(str::trim) {
        None => &[],
        Some("day") => &[("sun", "-1 2.2 1.3"), ("sunlight", "#fff6e8"), ("sky", "#dfe8f4"), ("ground", "#8d8272"), ("background", "sky #4a82cf"), ("haze", "70")],
        Some("golden") => &[("sun", "-2 0.75 1.2"), ("sunlight", "#ffc98a"), ("sky", "#c9cde0"), ("ground", "#6e4a33"), ("background", "sky #5f7fc4 #ffc08a"), ("haze", "55")],
        Some("studio") => &[("sun", "-1 2 1.6"), ("sunlight", "#fffaf2"), ("sky", "#f2ede6"), ("ground", "#2c2622"), ("background", "#0f0f12"), ("spot", "3")],
        Some("soft") => &[("sun", "-0.6 2.5 1.4"), ("sunlight", "#fffdf8"), ("sky", "#ffffff"), ("ground", "#d9d2c8"), ("background", "#f4f1ec")],
        Some("night") => &[("sun", "1 1.4 1"), ("sunlight", "#9fb6ff"), ("sky", "#3a4a78"), ("ground", "#141824"), ("background", "sky #0d1630 #2b3a66"), ("haze", "45"), ("night", "1")],
        Some("space") => &[("sun", "-2 0.5 0.7"), ("sunlight", "#fff6ea"), ("sky", "#0b0f1c"), ("ground", "#05070d"), ("background", "#02030a"), ("stars", "3"), ("bare", "1")],
        Some(v) => return Err(format!("light=\"{v}\" is not a light. Use day, golden, studio, soft, night or space (each sets sun, sky, ground, background and haze; any of those you also give wins)")),
    })
}

fn given(e: scraper::ElementRef, over: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
    let name = e.value().attr("light");
    let mut all: Vec<(String, String)> = if name.is_some() { mood(name)?.iter().map(|m| (m.0.to_string(), m.1.to_string())).collect() } else { over.to_vec() };
    all.extend(AIR.iter().filter_map(|k| e.value().attr(k).map(|v| (k.to_string(), v.to_string()))));
    Ok(all)
}

fn shown(e: scraper::ElementRef) -> Option<(f64, f64)> {
    let at = |k: &str| e.value().attr(k).map(|v| v.trim_end_matches('s').parse::<f64>().ok());
    match (at("from"), at("to")) {
        (None, None) => None,
        (f, t) => Some((f.flatten().unwrap_or(0.0), t.flatten().unwrap_or(f64::MAX))),
    }
}

fn gather<'a>(e: scraper::ElementRef<'a>, inside: &[usize], long: f64, rides: &mut Vec<(usize, std::sync::Arc<Ride>)>, groups: &mut Vec<Group>, out: &mut Vec<(scraper::ElementRef<'a>, Vec<usize>)>) -> Result<(), String> {
    for c in e.children().filter_map(scraper::ElementRef::wrap) {
        if c.value().name() == "let" {
            continue;
        }
        if c.value().name() != "group" {
            out.push((c, inside.to_vec()));
            continue;
        }
        let outer = RIDE.with_borrow(|r| r.clone());
        let ride = riding(c, long)?;
        if let Some(r) = &ride {
            rides.push((groups.len(), r.clone()));
            RIDE.set(Some(r.clone()));
        }
        let get = |k: &str, d: &str, want: usize, f: f32| nums(c.value().attr(k).unwrap_or(d), want, f).map_err(|m| format!("<group> {k}: {m}"));
        let loud = c.value().attr("sound").filter(|_| crate::physics::WORDS.iter().all(|k| c.value().attr(k).is_none_or(|v| *k == "solid" && v.trim() == "off"))).map(|v| (crate::sound::both(v, c.value().attr("volume")).0, crate::cues::hint(&|k| c.value().attr(k).map(str::to_string)), c.value().attr("id").map_or("<group>".into(), |i| format!("#{i}")), crate::sound::over(c.value().attr(crate::sound::OVER)).unwrap_or(false)));
        let joints = c.value().attrs().filter_map(|(k, v)| Some((k.strip_prefix("data-joint-")?.to_string(), nums(v, 1, 0.0).ok()?.remove(0)))).collect();
        groups.push(Group { loud, id: c.value().attr("id").map(str::to_string), pos: ride.as_ref().map_or_else(|| get("pos", "0 0 0", 3, 0.0), |r| Ok(borne(r)))?, turn: ride.as_ref().and_then(|r| faced(r, c)).map_or_else(|| get("turn", "0 0 0", 3, 0.0), Ok)?, scale: get("scale", "1", 3, 1.0)?, fade: get("opacity", "1", 1, 1.0)?.remove(0), show: shown(c), float: c.value().attr("float").is_some(), scenery: c.value().attr("scenery").is_some(), far: c.value().attr("shadow") == Some("off"), thing: c.value().attr("data-ready").map(str::to_string), ask: fall::ask(c)?, joints });
        let mut chain = vec![groups.len() - 1];
        chain.extend_from_slice(inside);
        gather(c, &chain, long, rides, groups, out)?;
        RIDE.set(outer);
    }
    Ok(())
}

fn lathe(profile: &str, n: usize, k: f32) -> Result<Mesh, String> {
    let bad = || "profile is the outline from bottom to top, radius then height, like profile=\"0 0, 0.4 0, 0.45 0.6, 0.15 0.9, 0.15 1.2\"".to_string();
    let p: Vec<[f32; 2]> = profile
        .split(',')
        .map(|x| {
            let v: Vec<f32> = x.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if v.len() == 2 { Ok([v[0].max(0.0) * k, v[1] * k]) } else { Err(bad()) }
        })
        .collect::<Result<_, _>>()?;
    if p.len() < 2 {
        return Err(bad());
    }
    let dir = |a: [f32; 2], b: [f32; 2]| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        [d[0] / l, d[1] / l]
    };
    let sharp = |i: usize| i == 0 || i + 1 == p.len() || {
        let (a, b) = (dir(p[i - 1], p[i]), dir(p[i], p[i + 1]));
        a[0] * b[0] + a[1] * b[1] < 0.6
    };
    let at = |i: usize, u: f32| -> [f32; 2] {
        let (a, b) = (p[i], p[i + 1]);
        let ta = if sharp(i) { [b[0] - a[0], b[1] - a[1]] } else { [(b[0] - p[i - 1][0]) * 0.5, (b[1] - p[i - 1][1]) * 0.5] };
        let tb = if sharp(i + 1) { [b[0] - a[0], b[1] - a[1]] } else { [(p[i + 2][0] - a[0]) * 0.5, (p[i + 2][1] - a[1]) * 0.5] };
        let (u2, u3) = (u * u, u * u * u);
        [0, 1].map(|c| (2.0 * u3 - 3.0 * u2 + 1.0) * a[c] + (u3 - 2.0 * u2 + u) * ta[c] + (3.0 * u2 - 2.0 * u3) * b[c] + (u3 - u2) * tb[c]).map(|v: f32| v)
    };
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let steps = 10usize;
    let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |(l, h), q| (l.min(q[1]), h.max(q[1])));
    for i in 0..p.len() - 1 {
        let b = m.pos.len() as u32;
        for s in 0..=steps {
            let u = s as f32 / steps as f32;
            let q = at(i, u);
            let g = dir(at(i, (u - 0.02).max(0.0)), at(i, (u + 0.02).min(1.0)));
            for j in 0..=n {
                let a = j as f32 / n as f32 * std::f32::consts::TAU;
                let (x, z) = (-a.sin(), -a.cos());
                m.pos.push([x * q[0].max(0.0), q[1], z * q[0].max(0.0)]);
                m.nor.push(norm([x * g[1], -g[0], z * g[1]]));
                m.uv.push([j as f32 / n as f32, 1.0 - (q[1] - lo) / (hi - lo).max(1e-6)]);
            }
        }
        let w = n as u32 + 1;
        for s in 0..steps as u32 {
            for j in 0..n as u32 {
                let (a, c) = (b + s * w + j, b + (s + 1) * w + j);
                m.tri.push([a, a + 1, c + 1]);
                m.tri.push([a, c + 1, c]);
            }
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    Ok(m)
}

fn body(cuts: &str, round: f32, n: usize, k: f32) -> Result<Mesh, String> {
    const MOST: usize = 64;
    const LIKE: &str = "like cuts=\"0 0.2 0.2, 0.3 0.9 0.6, 1.8 1 0.8 0.1, 2.6 0.7 0.3\"";
    if !(0.0..=1.0).contains(&round) {
        return Err(format!("round=\"{round}\" is how round the cuts of a body are, from 0 (a box with four corners) to 1 (an ellipse)"));
    }
    let list: Vec<&str> = cuts.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    if list.len() < 2 {
        return Err(format!("cuts has {}, and a body is what lies between two cuts or more: where along the length, wide, high, and if you like how far its middle is lifted, {LIKE}", if list.is_empty() { "none" } else { "only one" }));
    }
    if list.len() > MOST {
        return Err(format!("cuts has {}, and a body takes up to {MOST}. The engine joins them smoothly, so give only the places where the form changes: most bodies need 4 to 12. For two forms use two bodies", list.len()));
    }
    let mut p: Vec<[f32; 4]> = vec![];
    for cut in list {
        let v: Vec<f32> = cut
            .split_whitespace()
            .map(|v| v.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("cuts: \"{v}\" in \"{cut}\" is not a number, and cuts takes no formula. Write where, wide, high and lift, {LIKE}")))
            .collect::<Result<_, _>>()?;
        let ([x, wide, high] | [x, wide, high, _]) = v[..] else {
            return Err(format!("cuts: \"{cut}\" has {} numbers, and a cut has three or four: where, wide, high and lift, {LIKE}", v.len()));
        };
        if wide < 0.0 || high < 0.0 {
            return Err(format!("cuts: \"{cut}\" is {} {}, and a cut cannot be smaller than 0", if wide < 0.0 { wide } else { high }, if wide < 0.0 { "wide" } else { "high" }));
        }
        if let Some(q) = p.last().filter(|q| x <= q[0]) {
            return Err(format!("cuts: \"{cut}\" is at {x}, and the cut before it at {}. Each cut lies further along than the one before", q[0]));
        }
        p.push([x, wide * 0.5, high * 0.5, v.get(3).copied().unwrap_or(0.0)]);
    }
    if !p.iter().any(|c| c[1] > 0.0) || !p.iter().any(|c| c[2] > 0.0) {
        return Err(format!("cuts: no cut is {}, so there is nothing to see", if p.iter().any(|c| c[1] > 0.0) { "high" } else { "wide" }));
    }
    let last = p.len() - 1;
    let slope = |i: usize, c: usize| (p[i + 1][c] - p[i][c]) / (p[i + 1][0] - p[i][0]);
    let lean: Vec<[f32; 4]> = (0..=last)
        .map(|i| {
            [0, 1, 2, 3].map(|c| {
                if i == 0 || i == last {
                    let (own, next) = if i == 0 { (0, 1) } else { (last - 1, last.saturating_sub(2)) };
                    let a = slope(own, c);
                    if last == 1 {
                        return a;
                    }
                    let b = slope(next, c);
                    let (h, g) = (p[own + 1][0] - p[own][0], p[next + 1][0] - p[next][0]);
                    let t = ((2.0 * h + g) * a - h * b) / (h + g);
                    return if t * a <= 0.0 { 0.0 } else if a * b <= 0.0 && t.abs() > 3.0 * a.abs() { 3.0 * a } else { t };
                }
                let (a, b) = (slope(i - 1, c), slope(i, c));
                if a * b <= 0.0 {
                    return 0.0;
                }
                let (h, g) = (p[i][0] - p[i - 1][0], p[i + 1][0] - p[i][0]);
                let (u, v) = (2.0 * g + h, g + 2.0 * h);
                (u + v) / (u / a + v / b)
            })
        })
        .collect();
    let quarter = n.div_ceil(4).max(2);
    let flat = 1.0 - round;
    let sine = |j: usize| if j == quarter { 1.0 } else { (j as f32 / quarter as f32 * std::f32::consts::FRAC_PI_2).sin() };
    let mut ring: Vec<([f32; 2], [f32; 2])> = vec![([-1.0, 0.0], [-1.0, 0.0])];
    for q in 0..4 {
        if q == 2 {
            ring.push(([1.0, 0.0], [1.0, 0.0]));
        }
        for j in 0..=quarter {
            let (s, c) = (sine(j), sine(quarter - j));
            let (z, y) = [(-c, s), (s, c), (c, -s), (-s, -c)][q];
            let (cz, cy) = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)][q];
            ring.push(([cz * flat + z * round, cy * flat + y * round], [z, y]));
        }
    }
    ring.push(ring[0]);
    let (wide, high) = p.iter().fold((0.0f32, 0.0f32), |(w, h), c| (w.max(c[1]), h.max(c[2])));
    let mut round_it = vec![0.0f32];
    for w in ring.windows(2) {
        round_it.push(round_it[round_it.len() - 1] + ((w[1].0[0] - w[0].0[0]) * wide).hypot((w[1].0[1] - w[0].0[1]) * high));
    }
    let whole = round_it[ring.len() - 1];
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let steps = (n / 4).clamp(4, 32);
    let long = p[last][0] - p[0][0];
    let place = |c: &[f32; 4], r: [f32; 2]| [c[0] * k, (c[3] + c[2] * r[1]) * k, c[1] * r[0] * k];
    for i in 0..last {
        let h = p[i + 1][0] - p[i][0];
        for s in usize::from(i > 0)..=steps {
            let u = s as f32 / steps as f32;
            let (u2, u3) = (u * u, u * u * u);
            let (mut at, mut by) = ([p[i][0] + h * u, 0.0, 0.0, 0.0], [0.0; 4]);
            for c in 1..4 {
                let (a, b, ta, tb) = (p[i][c], p[i + 1][c], lean[i][c] * h, lean[i + 1][c] * h);
                at[c] = if s == 0 { a } else if s == steps { b } else { a + (3.0 * u2 - 2.0 * u3) * (b - a) + (u3 - 2.0 * u2 + u) * ta + (u3 - u2) * tb };
                by[c] = ((6.0 * u - 6.0 * u2) * (b - a) + (3.0 * u2 - 4.0 * u + 1.0) * ta + (3.0 * u2 - 2.0 * u) * tb) / h;
            }
            at[1] = at[1].max(0.0);
            at[2] = at[2].max(0.0);
            let point = at[1] <= 0.0 && at[2] <= 0.0;
            let (half, tall) = if point { (by[1].abs(), by[2].abs()) } else { (at[1], at[2]) };
            for (r, out) in &ring {
                let mut z = out[0] * tall;
                let mut y = out[1] * half;
                let l = z.hypot(y);
                if l > 1e-9 { (z, y) = (z / l, y / l) } else { (z, y) = (out[0], out[1]) }
                m.pos.push(place(&at, *r));
                m.nor.push(norm([-(y * (by[3] + by[2] * r[1]) + z * by[1] * r[0]), y, z]));
            }
            m.uv.extend(round_it.iter().map(|v| [(at[0] - p[0][0]) / long, v / whole]));
        }
    }
    let w = ring.len();
    let add_face = |m: &mut Mesh, t: [usize; 3]| {
        let [a, b, c] = t.map(|i| m.pos[i]);
        if a != b && b != c && a != c {
            m.tri.push(t.map(|i| i as u32));
        }
    };
    let rows = m.pos.len() / w;
    for i in 0..rows - 1 {
        for j in 0..w - 1 {
            let (a, b) = (i * w + j, (i + 1) * w + j);
            add_face(&mut m, [a, a + 1, b + 1]);
            add_face(&mut m, [a, b + 1, b]);
        }
    }
    for (c, row, x) in [(&p[0], 0, -1.0), (&p[last], rows - 1, 1.0)] {
        if c[1] <= 0.0 || c[2] <= 0.0 {
            continue;
        }
        let b = m.pos.len();
        let most = c[1].max(c[2]);
        m.pos.push(place(c, [0.0, 0.0]));
        m.uv.push([0.5, 0.5]);
        for (j, r) in ring.iter().enumerate() {
            m.pos.push(m.pos[row * w + j]);
            m.uv.push([0.5 - x * r.0[0] * c[1] / most * 0.5, 0.5 - r.0[1] * c[2] / most * 0.5]);
        }
        m.nor.resize(m.pos.len(), [x, 0.0, 0.0]);
        for j in 1..w {
            add_face(&mut m, if x > 0.0 { [b, b + j, b + j + 1] } else { [b, b + j + 1, b + j] });
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    Ok(m)
}

fn knots(path: &str) -> Result<Vec<V3>, String> {
    path
        .split(',')
        .map(|x| x.split_whitespace().filter_map(|v| v.parse().ok()).collect::<Vec<f32>>())
        .map(|v| <[f32; 3]>::try_from(v).map_err(|_| "path is the points a pipe runs through, x y z each, like path=\"0 0 0, 0 1 0, 0.5 1.4 0\"".to_string()))
        .collect()
}

fn through(path: &str, sharp: bool) -> Result<(Vec<V3>, bool), String> {
    let stops = knots(path)?;
    if stops.len() < 2 {
        return Err("path needs two points or more, like path=\"0 0 0, 0 1 0\"".into());
    }
    let last = stops.len() - 1;
    let closed = last > 2 && dot(sub(stops[0], stops[last]), sub(stops[0], stops[last])) < 1e-8;
    let get = |i: isize| -> V3 {
        let k = last as isize;
        if closed { stops[i.rem_euclid(k) as usize] } else { stops[i.clamp(0, k) as usize] }
    };
    let mut line: Vec<V3> = vec![];
    let steps = if sharp || last == 1 { 1 } else { 10 };
    for i in 0..last as isize {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for s in 0..steps {
            let u = s as f32 / steps as f32;
            line.push([0, 1, 2].map(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * u + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * u * u + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * u * u * u)));
        }
    }
    line.push(stops[last]);
    Ok((line, closed))
}

fn pipe(path: &str, r: f32, n: usize, sharp: bool) -> Result<Mesh, String> {
    let (line, closed) = through(path, sharp)?;
    Ok(tube(&line, r, n, closed))
}

fn tube(line: &[V3], r: f32, n: usize, closed: bool) -> Mesh {
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let count = line.len();
    let way = |i: usize| -> V3 {
        let (a, b) = if closed && (i == 0 || i + 1 == count) { (line[count - 2], line[1]) } else { (line[i.saturating_sub(1)], line[(i + 1).min(count - 1)]) };
        norm(sub(b, a))
    };
    let first = way(0);
    let mut side = norm(cross(first, if first[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let add_ring = |m: &mut Mesh, at: V3, x: V3, y: V3, r: f32, tip: V3, flat: f32| {
        for j in 0..=n {
            let (s, c) = (j as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            let out = add(mul(x, c), mul(y, s));
            m.pos.push(add(at, mul(out, r)));
            m.nor.push(norm(add(mul(out, 1.0 - flat), mul(tip, flat))));
            m.uv.push([j as f32 / n as f32, 0.0]);
        }
    };
    for i in 0..count {
        let t = way(i);
        side = norm(sub(side, mul(t, dot(side, t))));
        let up = cross(t, side);
        if i == 0 && !closed {
            for (k, f) in [(0.0f32, 1.0f32), (0.7, 0.72), (0.94, 0.35)] {
                add_ring(&mut m, sub(line[0], mul(t, r * 0.5 * f)), side, up, r * k, mul(t, -1.0), f);
            }
        }
        add_ring(&mut m, line[i], side, up, r, t, 0.0);
        if i + 1 == count && !closed {
            for (k, f) in [(0.94f32, 0.35f32), (0.7, 0.72), (0.0, 1.0)] {
                add_ring(&mut m, add(line[i], mul(t, r * 0.5 * f)), side, up, r * k, t, f);
            }
        }
    }
    let w = n as u32 + 1;
    for i in 0..m.pos.len() as u32 / w - 1 {
        for j in 0..n as u32 {
            let (a, b) = (i * w + j, (i + 1) * w + j);
            m.tri.push([a, a + 1, b + 1]);
            m.tri.push([a, b + 1, b]);
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

fn shone(base: V3) -> V3 {
    let top = base[0].max(base[1]).max(base[2]).max(1e-4);
    let warm = (base[1] - base[0].max(base[2])).max(0.0) * 0.3;
    [base[0] + warm, base[1], base[2]].map(|c| c * (0.42 + 0.4 * c / top))
}

fn leaf(size: [f32; 3], bend: f32) -> Mesh {
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.3, 0.6, 0.3])], tri_mat: vec![] };
    let (rows, cols) = (18usize, 8usize);
    let at = |u: f32, v: f32| -> V3 {
        let wide = (std::f32::consts::PI * v.clamp(0.0, 1.0).powf(0.8)).sin().max(0.0).powf(0.75) * size[0] * 0.5;
        let a = bend * std::f32::consts::PI * v;
        let along = if bend.abs() < 1e-3 { [v, 0.0] } else { [a.sin() / (bend * std::f32::consts::PI), (1.0 - a.cos()) / (bend * std::f32::consts::PI)] };
        let fold = u.abs() * wide * 0.35;
        [u * wide, fold * a.cos() - along[1] * size[2], along[0] * size[2] + fold * a.sin()]
    };
    for i in 0..=rows {
        for j in 0..=cols {
            let (v, u) = (i as f32 / rows as f32, j as f32 / cols as f32 * 2.0 - 1.0);
            m.pos.push(at(u, v));
            let v = v.clamp(0.03, 0.97);
            let (du, dv) = (sub(at(u + 0.02, v), at(u - 0.02, v)), sub(at(u, v + 0.02), at(u, v - 0.02)));
            m.nor.push(norm(cross(dv, du)));
            m.uv.push([(u + 1.0) / 2.0, v]);
        }
    }
    let w = cols as u32 + 1;
    for i in 0..rows as u32 {
        for j in 0..cols as u32 {
            let (a, b) = (i * w + j, (i + 1) * w + j);
            m.tri.push([a, a + 1, b + 1]);
            m.tri.push([a, b + 1, b]);
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

fn cut(d: &str, size: [f32; 3], round: f32) -> Result<Mesh, String> {
    use vello_cpu::kurbo::{Affine, BezPath, Shape};
    let path = BezPath::from_svg(d).map_err(|_| "d is an outline like in an SVG path, like d=\"M0 0 H60 L80 30 V60 H0 Z\"".to_string())?;
    let b = path.bounding_box();
    if b.width() < 1e-6 || b.height() < 1e-6 {
        return Err("d is an outline like in an SVG path, like d=\"M0 0 H60 L80 30 V60 H0 Z\"".into());
    }
    if round > 0.0 {
        let shape = Affine::scale_non_uniform(200.0 / b.width(), 200.0 / b.height() * (size[1] / size[0]) as f64) * path;
        let mut m = extrude(&shape, size[0] / 2.0, size[2], &shape, round)?;
        m.mats.truncate(1);
        m.tri_mat.fill(0);
        return Ok(m);
    }
    let shape = Affine::scale_non_uniform(200.0 / b.width(), 200.0 / b.height()) * path;
    let mut m = extrude(&shape, 1.0, size[2], &shape, 0.0)?;
    for (p, n) in m.pos.iter_mut().zip(&mut m.nor) {
        *p = [p[0] * size[0] / 2.0, p[1] * size[1] / 2.0, p[2]];
        *n = norm([n[0] * size[1], n[1] * size[0], n[2] * size[0].max(size[1])]);
    }
    m.mats.truncate(1);
    m.tri_mat.fill(0);
    Ok(m)
}

fn pressed(d: &str, size: [f32; 3], deep: f32) -> Result<Mesh, String> {
    use vello_cpu::kurbo::{Affine, BezPath, Shape};
    let help = || "d is the plate's outline first and then each shape pressed into it, like d=\"M0 0 H100 V70 H0 Z M50 20 L70 50 H30 Z\"".to_string();
    let path = BezPath::from_svg(d).map_err(|_| help())?;
    let mut parts: Vec<BezPath> = vec![];
    for el in path.iter() {
        if matches!(el, vello_cpu::kurbo::PathEl::MoveTo(_)) {
            parts.push(BezPath::new());
        }
        parts.last_mut().ok_or_else(help)?.push(el);
    }
    let b = parts.first().map(|p| p.bounding_box()).filter(|b| parts.len() > 1 && b.width() > 1e-6 && b.height() > 1e-6).ok_or_else(help)?;
    let fit = Affine::scale_non_uniform(200.0 / b.width(), 200.0 / b.height()) * Affine::translate(-b.center().to_vec2());
    let mut plate = fit * parts[0].clone();
    let way = plate.area().signum();
    let holes: Vec<BezPath> = parts[1..].iter().map(|p| fit * p.clone()).collect();
    for p in &holes {
        plate.extend(if p.area().signum() == way { p.reverse_subpaths() } else { p.clone() });
    }
    let deep = deep.clamp(0.0, size[1] * 0.95);
    let mut out = extrude(&plate, 1.0, size[1], &plate, 0.0)?;
    out.tri_mat.fill(0);
    for p in &holes {
        let at = p.bounding_box().center();
        let mut m = extrude(p, 1.0, size[1] - deep, p, 0.0)?;
        let low = -p.bounding_box().max_y() / 100.0 + 1.0;
        let from = out.pos.len() as u32;
        out.pos.extend(m.pos.iter().map(|v| [v[0] + at.x as f32 / 100.0, v[1] + low as f32, v[2] - deep / 2.0]));
        out.nor.append(&mut m.nor);
        out.uv.append(&mut m.uv);
        out.tri.extend(m.tri.iter().map(|t| t.map(|i| i + from)));
        out.tri_mat.extend(m.tri.iter().map(|_| 1));
    }
    for (p, n) in out.pos.iter_mut().zip(&mut out.nor) {
        *p = [p[0] * size[0] / 2.0, p[2] + size[1] / 2.0, -(p[1] - 1.0) * size[2] / 2.0];
        *n = norm([n[0] * size[2], n[2] * size[0].max(size[2]), -n[1] * size[0]]);
    }
    Ok(out)
}

fn mountain(size: [f32; 3], n: usize, seed: f32) -> Mesh {
    let high = |x: f32, z: f32| -> f32 {
        let q = [x * 1.7 + seed * 13.7, seed * 5.1, z * 1.7 - seed * 7.9];
        let bend = [noise([q[0] * 1.3, 4.0, q[2] * 1.3]) * 0.16, noise([q[0] * 1.3, 9.0, q[2] * 1.3]) * 0.16];
        let r = ((x + bend[0] * (x.abs() + z.abs()).min(1.0)).powi(2) + (z + bend[1] * (x.abs() + z.abs()).min(1.0)).powi(2)).sqrt();
        let body = (1.0 - r).max(0.0);
        let (mut ridge, mut k, mut f) = (0.0, 0.5, 1.6f32);
        for o in 0..5 {
            ridge += k * (1.0 - noise([q[0] * f, o as f32 * 3.1, q[2] * f]).abs() * 2.0);
            k *= 0.5;
            f *= 2.05;
        }
        let far = smooth(0.0, 0.25, r) * smooth(0.0, 0.25, body);
        let rim = (1.0 - x.abs()).min(1.0 - z.abs());
        (body.powf(1.15) + ridge * 0.2 * far) * smooth(0.0, 0.3, rim) - 0.03
    };
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.45, 0.43, 0.42])], tri_mat: vec![] };
    let step = 2.0 / n as f32;
    for i in 0..=n {
        for j in 0..=n {
            let (x, z) = (j as f32 * step - 1.0, i as f32 * step - 1.0);
            let e = step * 0.75;
            let dx = (high(x + e, z) - high(x - e, z)) / (2.0 * e) * size[1] / (size[0] / 2.0);
            let dz = (high(x, z + e) - high(x, z - e)) / (2.0 * e) * size[1] / (size[2] / 2.0);
            m.pos.push([x * size[0] / 2.0, high(x, z) * size[1], z * size[2] / 2.0]);
            m.nor.push(norm([-dx, 1.0, -dz]));
            m.uv.push([(x + 1.0) / 2.0, (z + 1.0) / 2.0]);
        }
    }
    let w = n as u32 + 1;
    for i in 0..n as u32 {
        for j in 0..n as u32 {
            let a = i * w + j;
            for t in [[a, a + w, a + w + 1], [a, a + w + 1, a + 1]] {
                if t.iter().any(|k| m.pos[*k as usize][1] > -0.02 * size[1]) {
                    m.tri.push(t);
                }
            }
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

fn shape(kind: &str, size: [f32; 3], n: usize, tube: f32, round: f32, arc: f32) -> Result<Mesh, String> {
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let [w, h, d] = [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0];
    let quad = |m: &mut Mesh, p: [V3; 4], nn: V3| {
        let b = m.pos.len() as u32;
        for (i, q) in p.iter().enumerate() {
            m.pos.push(*q);
            m.nor.push(nn);
            m.uv.push([(i == 1 || i == 2) as u8 as f32, (i < 2) as u8 as f32]);
        }
        m.tri.push([b, b + 1, b + 2]);
        m.tri.push([b, b + 2, b + 3]);
    };
    let ring = |m: &mut Mesh, rows: usize, f: &dyn Fn(f32, f32) -> (V3, V3)| {
        let b = m.pos.len() as u32;
        for i in 0..=rows {
            for j in 0..=n {
                let (u, v) = (j as f32 / n as f32, i as f32 / rows as f32);
                let (p, q) = f(u, v);
                m.pos.push(p);
                m.nor.push(norm(q));
                m.uv.push([u, v]);
            }
        }
        let k = n as u32 + 1;
        for i in 0..rows as u32 {
            for j in 0..n as u32 {
                let a = b + i * k + j;
                m.tri.push([a, a + k, a + 1]);
                m.tri.push([a + 1, a + k, a + k + 1]);
            }
        }
    };
    let tau = std::f32::consts::TAU;
    let mut caps = None;
    match kind {
        "box" if round > 0.0 => {
            let r = round.min(w).min(h).min(d);
            let half = [w, h, d];
            let steps = 6usize;
            let line = |hf: f32| -> Vec<f32> {
                let mut v = vec![];
                for k in 0..=steps {
                    v.push(-hf + r * k as f32 / steps as f32);
                }
                if hf > r + 1e-4 {
                    v.push(0.0);
                }
                for k in 0..=steps {
                    v.push(hf - r + r * k as f32 / steps as f32);
                }
                v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                v
            };
            for axis in 0..3 {
                for side in [-1.0f32, 1.0] {
                    let (ua, va) = ((axis + 1) % 3, (axis + 2) % 3);
                    let (us, vs) = (line(half[ua]), line(half[va]));
                    let b = m.pos.len() as u32;
                    for v in &vs {
                        for u in &us {
                            let mut x = [0.0f32; 3];
                            x[axis] = side * half[axis];
                            x[ua] = *u;
                            x[va] = *v;
                            let q = [0, 1, 2].map(|i| x[i].clamp(-(half[i] - r), half[i] - r));
                            let nn = norm(sub(x, q));
                            m.pos.push(add(q, mul(nn, r)));
                            m.nor.push(nn);
                            let [fx, fy, fz] = [0, 1, 2].map(|i| (x[i] / half[i] + 1.0) / 2.0);
                            m.uv.push(match (axis, side > 0.0) {
                                (0, true) => [1.0 - fz, 1.0 - fy],
                                (0, false) => [fz, 1.0 - fy],
                                (1, true) => [fx, fz],
                                (1, false) => [fx, 1.0 - fz],
                                (_, true) => [fx, 1.0 - fy],
                                (_, false) => [1.0 - fx, 1.0 - fy],
                            });
                        }
                    }
                    let k = us.len() as u32;
                    for iv in 0..vs.len() as u32 - 1 {
                        for iu in 0..k - 1 {
                            let a = b + iv * k + iu;
                            m.tri.push([a, a + 1, a + k + 1]);
                            m.tri.push([a, a + k + 1, a + k]);
                        }
                    }
                }
            }
        }
        "box" => {
            quad(&mut m, [[-w, -h, d], [w, -h, d], [w, h, d], [-w, h, d]], [0.0, 0.0, 1.0]);
            quad(&mut m, [[w, -h, -d], [-w, -h, -d], [-w, h, -d], [w, h, -d]], [0.0, 0.0, -1.0]);
            quad(&mut m, [[w, -h, d], [w, -h, -d], [w, h, -d], [w, h, d]], [1.0, 0.0, 0.0]);
            quad(&mut m, [[-w, -h, -d], [-w, -h, d], [-w, h, d], [-w, h, -d]], [-1.0, 0.0, 0.0]);
            quad(&mut m, [[-w, h, d], [w, h, d], [w, h, -d], [-w, h, -d]], [0.0, 1.0, 0.0]);
            quad(&mut m, [[-w, -h, -d], [w, -h, -d], [w, -h, d], [-w, -h, d]], [0.0, -1.0, 0.0]);
        }
        "plane" => quad(&mut m, [[-w, 0.0, d], [w, 0.0, d], [w, 0.0, -d], [-w, 0.0, -d]], [0.0, 1.0, 0.0]),
        "wedge" | "pyramid" => {
            let face = |m: &mut Mesh, p: &[V3]| {
                let n = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
                let b = m.pos.len() as u32;
                for (i, q) in p.iter().enumerate() {
                    m.pos.push(*q);
                    m.nor.push(n);
                    m.uv.push([(i == 1 || i == 2) as u8 as f32, (i < 2) as u8 as f32]);
                }
                for k in 1..p.len() as u32 - 1 {
                    m.tri.push([b, b + k, b + k + 1]);
                }
            };
            face(&mut m, &[[-w, -h, -d], [w, -h, -d], [w, -h, d], [-w, -h, d]]);
            if kind == "wedge" {
                face(&mut m, &[[-w, -h, d], [w, -h, d], [w, h, 0.0], [-w, h, 0.0]]);
                face(&mut m, &[[w, -h, -d], [-w, -h, -d], [-w, h, 0.0], [w, h, 0.0]]);
                face(&mut m, &[[w, -h, d], [w, -h, -d], [w, h, 0.0]]);
                face(&mut m, &[[-w, -h, -d], [-w, -h, d], [-w, h, 0.0]]);
            } else {
                let top = [0.0, h, 0.0];
                face(&mut m, &[[-w, -h, d], [w, -h, d], top]);
                face(&mut m, &[[w, -h, d], [w, -h, -d], top]);
                face(&mut m, &[[w, -h, -d], [-w, -h, -d], top]);
                face(&mut m, &[[-w, -h, -d], [-w, -h, d], top]);
            }
        }
        "capsule" => {
            let r = w.min(h);
            let straight = 2.0 * (h - r);
            let whole = straight + std::f32::consts::PI * r;
            ring(&mut m, n, &|u, v| {
                let a = u * tau;
                let s = v * whole;
                let q = std::f32::consts::FRAC_PI_2 * r;
                let (rr, y, up) = if s < q {
                    let b = s / r;
                    (b.sin(), h - r + r * b.cos(), b.cos())
                } else if s < q + straight {
                    (1.0, h - r - (s - q), 0.0)
                } else {
                    let b = std::f32::consts::FRAC_PI_2 + (s - q - straight) / r;
                    (b.sin(), -(h - r) + r * b.cos(), b.cos())
                };
                ([-a.sin() * rr * w, y, -a.cos() * rr * d], [-a.sin() * rr, up, -a.cos() * rr])
            });
        }
        "sea" => {
            let (cols, rows) = (110u32, 130u32);
            for i in 0..=rows {
                for j in 0..=cols {
                    let (u, v) = (j as f32 / cols as f32, i as f32 / rows as f32);
                    let wide = w.min(d) >= 5.0;
                    let far = |k: f32| if wide { 1.0 + ((k - 0.94) / 0.06).max(0.0) * 7.0 } else { 1.0 };
                    let side = u * 2.0 - 1.0;
                    m.pos.push([side * w * far(side.abs()), 0.0, (1.0 - v * 2.0) * d * far(v)]);
                    m.nor.push([0.0, 1.0, 0.0]);
                    m.uv.push([u, v]);
                }
            }
            for i in 0..rows {
                for j in 0..cols {
                    let a = i * (cols + 1) + j;
                    let b = a + cols + 1;
                    m.tri.push([a, a + 1, b + 1]);
                    m.tri.push([a, b + 1, b]);
                }
            }
        }
        "flag" => {
            let cols = 40u32;
            for i in 0..=1u32 {
                for j in 0..=cols {
                    let u = j as f32 / cols as f32;
                    m.pos.push([u * size[0], h - i as f32 * size[1], 0.0]);
                    m.nor.push([0.0, 0.0, 1.0]);
                    m.uv.push([u, i as f32]);
                }
            }
            for j in 0..cols {
                let (a, b) = (j, j + cols + 1);
                m.tri.push([a, b, b + 1]);
                m.tri.push([a, b + 1, a + 1]);
            }
        }
        "sphere" => ring(&mut m, n / 2, &|u, v| {
            let (a, b) = (u * tau, v * std::f32::consts::PI);
            let q = [-a.sin() * b.sin(), b.cos(), -a.cos() * b.sin()];
            ([q[0] * w, q[1] * h, q[2] * d], [q[0] / w, q[1] / h, q[2] / d])
        }),
        "torus" => ring(&mut m, n, &|u, v| {
            let (a, b) = (if arc < 360.0 { (u - 0.5) * arc.to_radians() } else { u * tau }, v * tau);
            let small = w * tube;
            let big = w - small;
            let c = [-a.sin(), 0.0, -a.cos()];
            let q = [c[0] * b.cos(), b.sin(), c[2] * b.cos()];
            ([c[0] * big + q[0] * small, q[1] * small, c[2] * big + q[2] * small], q)
        }),
        "disc" => {
            for up in [1.0f32, -1.0] {
                let b = m.pos.len() as u32;
                for j in 0..=n {
                    let a = j as f32 / n as f32 * tau;
                    for i in 0..=BANDS {
                        let u = i as f32 / BANDS as f32;
                        let k = tube + (1.0 - tube) * u;
                        m.pos.push([-a.sin() * w * k, 0.0, -a.cos() * d * k]);
                        m.nor.push([0.0, up, 0.0]);
                        m.uv.push([u, j as f32 / n as f32]);
                    }
                }
                for (j, i) in (0..n as u32).flat_map(|j| (0..BANDS).map(move |i| (j, i))) {
                    let a = b + j * (BANDS + 1) + i;
                    let two = [[a, a + 1, a + BANDS + 2], [a, a + BANDS + 2, a + BANDS + 1]];
                    m.tri.extend(if up > 0.0 { two } else { two.map(|[a, b, c]| [a, c, b]) });
                }
            }
        }
        "cylinder" | "cone" => {
            let top = if kind == "cone" { 0.0 } else { 1.0 };
            let slope = (1.0 - top) * w / (2.0 * h);
            ring(&mut m, 1, &|u, v| {
                let a = u * tau;
                let r = top + (1.0 - top) * v;
                let (x, z) = (-a.sin(), -a.cos());
                ([x * w * r, h - 2.0 * h * v, z * d * r], [x, slope, z])
            });
            let side = m.tri.len();
            for (y, r, up) in [(h, top, 1.0f32), (-h, 1.0, -1.0)] {
                if r <= 0.0 {
                    continue;
                }
                let b = m.pos.len() as u32;
                m.pos.push([0.0, y, 0.0]);
                m.nor.push([0.0, up, 0.0]);
                m.uv.push([0.5, 0.5]);
                for j in 0..=n {
                    let a = j as f32 / n as f32 * tau;
                    m.pos.push([-a.cos() * w * r, y, a.sin() * d * r]);
                    m.nor.push([0.0, up, 0.0]);
                    m.uv.push([0.5 - a.cos() * 0.5, 0.5 + a.sin() * 0.5]);
                }
                for j in 0..n as u32 {
                    if up > 0.0 { m.tri.push([b, b + 1 + j, b + 2 + j]) } else { m.tri.push([b, b + 2 + j, b + 1 + j]) }
                }
            }
            caps = Some(side);
        }
        _ => return Err(format!("shape=\"{kind}\" is not known. Use box, sphere, cylinder, capsule, cone, torus, disc (flat, inner=\"0.6\" makes it a ring), wedge, pyramid, plane, lathe (with profile=), body (with cuts=), mountain, flag, sea, pipe (with path=), leaf, cut (with d=), grass, flowers, ferns, stones, leaves, fir, hills, woods, panes, curtain or sweep")),
    }
    if kind == "torus" && arc < 360.0 {
        let small = w * tube;
        for side in [-1.0f32, 1.0] {
            let a = side * arc.to_radians() / 2.0;
            let c = [-a.sin(), 0.0, -a.cos()];
            let out = [-a.cos() * side, 0.0, a.sin() * side];
            let mid = mul(c, w - small);
            let b = m.pos.len() as u32;
            m.pos.push(mid);
            m.nor.push(out);
            m.uv.push([0.5, 0.5]);
            for j in 0..=n {
                let k = j as f32 / n as f32 * tau;
                m.pos.push(add(mid, [c[0] * k.cos() * small, k.sin() * small, c[2] * k.cos() * small]));
                m.nor.push(out);
                m.uv.push([0.5, 0.5]);
            }
            for j in 0..n as u32 {
                m.tri.push([b, b + 1 + j, b + 2 + j]);
            }
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    if let Some(k) = caps {
        m.mats.push(Mat::plain([0.8, 0.8, 0.8]));
        m.tri_mat[k..].iter_mut().for_each(|x| *x = 1);
    }
    Ok(m)
}

fn cleared(v: &str) -> Option<keep::Auto> {
    let v = v.trim();
    if v == "words" { Some(keep::Auto::Any) } else { ["left", "top", "right", "bottom"].iter().position(|s| *s == v).map(keep::Auto::Side) }
}

fn line_of(e: scraper::ElementRef) -> Option<String> {
    let up: Vec<scraper::ElementRef> = std::iter::once(e).chain(e.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).collect();
    let moves = |a: &scraper::ElementRef| a.value().attrs().any(|(k, v)| v.contains('{') || ["falls", "lands", "push", "hang", "tips", "float"].contains(&k));
    let own = up.iter().find(|a| a.value().attr("data-called").is_some()).or(up[1..].iter().rev().find(|a| a.value().attr("data-line").is_some() && moves(a))).unwrap_or(&up[0]);
    let v = own.value();
    let kind = v.attr("data-called").map(|n| format!("thing name=\"{n}\"")).unwrap_or_else(|| ["shape", "src"].iter().find_map(|k| v.attr(k).map(|x| format!("{} {k}=\"{x}\"", v.name()))).unwrap_or(v.name().to_string()));
    v.attr("data-line").map(|n| format!("<{kind}> line {n}"))
}

fn named(e: scraper::ElementRef) -> &'static str {
    let tag = e.value().name();
    let kind = if tag == "mesh" { e.value().attr("shape").unwrap_or("box") } else { tag };
    ["sphere", "cylinder", "capsule", "cone", "torus", "disc", "wedge", "pyramid", "plane", "lathe", "body", "pipe", "leaf", "cut", "mountain", "flag", "rope", "chain", "cloth", "sea", "text", "model", "flame", "particles"].into_iter().chain(crate::scenery::SHAPES).find(|k| *k == kind).unwrap_or("box")
}

pub type Lettered = (vello_cpu::kurbo::BezPath, Vec<(String, vello_cpu::kurbo::BezPath)>);

pub fn read(e: scraper::ElementRef, dir: &Path, long: f64, (w, h, fps): (usize, usize, f64), texts: &[Lettered]) -> Result<World, String> {
    let wide = w as f32 / h as f32;
    let mut made = built(e, dir, long, wide, texts)?;
    made.reel = Some(grain::Reel { tall: h as f32, fps, long });
    let same = TRIED.with_borrow(|t| t.is_some()).then(|| {
        let mut text = format!("{long}|{wide}|");
        for (k, part) in crate::tags::unlined(&e.html()).split("<shot").enumerate() {
            text += if k == 0 { part } else { part.split_once('>').map_or("", |p| p.1) };
        }
        crate::film::hash(text.as_bytes())
    });
    made.settle_rides();
    made.plan(same);
    let kinds = crate::kinds::all(e)?;
    crate::memo::beside(dir, || fall::settle(&mut made, e.value().attr("gravity"), long, &kinds))?;
    for (from, to) in made.heirs.clone() {
        made.things[to].inside = made.things[from].inside.clone();
    }
    made.cell = made.grid(long);
    made.ready();
    Ok(made)
}

#[derive(Default)]
struct Tried {
    edges: std::collections::HashMap<u64, Vec<u32>>,
    seen: std::collections::HashMap<u64, std::sync::Arc<Vec<Vec<Vec<V3>>>>>,
}

thread_local! {
    static TRIED: std::cell::RefCell<Option<Tried>> = const { std::cell::RefCell::new(None) };
    static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn trying(on: bool) {
    TRIED.set(on.then(Tried::default));
}

fn edge(all: &[V3]) -> Vec<u32> {
    let mut keep: Vec<u32> = around(110).iter().filter_map(|d| {
        let top = all.chunks(256).map(|c| c.iter().fold(f32::MIN, |m, p| m.max(dot(*p, *d)))).fold(f32::MIN, f32::max);
        if top == 0.0 || !top.is_finite() {
            return (0..all.len() as u32).max_by(|a, b| dot(all[*a as usize], *d).total_cmp(&dot(all[*b as usize], *d)));
        }
        all.iter().rposition(|p| dot(*p, *d) == top).map(|k| k as u32)
    }).collect();
    keep.sort_unstable();
    keep.dedup();
    keep
}

fn known_edge(all: &[V3]) -> Vec<u32> {
    if TRIED.with_borrow(|t| t.is_none()) {
        return edge(all);
    }
    let bytes: Vec<u8> = all.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    let key = crate::film::hash(&bytes);
    TRIED.with_borrow(|t| t.as_ref().and_then(|t| t.edges.get(&key).cloned())).unwrap_or_else(|| {
        let made = edge(all);
        TRIED.with_borrow_mut(|t| if let Some(t) = t { t.edges.insert(key, made.clone()); });
        made
    })
}

struct Rest {
    shots: Vec<(Vec<Vec<Vec<V3>>>, [f32; 4])>,
    groups: Vec<Group>,
    things: Vec<Vec<usize>>,
    worn: Vec<(usize, f64, std::sync::Arc<crate::rules::Spun>)>,
    lamps: Vec<Vec<usize>>,
    keep: Option<keep::Keep>,
    said: Vec<keep::Said>,
    gone: Vec<usize>,
    cell: f32,
    carry: carry::Kept,
}

impl Rest {
    fn of(w: &World) -> Rest {
        Rest {
            shots: w.shots.iter().map(|s| (s.sets.clone(), s.free)).collect(),
            groups: w.groups[w.written..].to_vec(),
            things: w.things.iter().map(|t| t.inside.clone()).collect(),
            worn: w.things.iter().enumerate().filter_map(|(i, t)| t.weave.as_ref().and_then(|x| Some((i, x.scale, x.spun.clone()?)))).collect(),
            lamps: w.lamps.iter().map(|l| l.inside.clone()).collect(),
            keep: w.keep.clone(),
            said: w.said.clone(),
            gone: w.gone.clone(),
            cell: w.cell,
            carry: w.carry.clone(),
        }
    }

    fn put(&self, mut w: World) -> Option<World> {
        if (w.shots.len(), w.things.len(), w.lamps.len()) != (self.shots.len(), self.things.len(), self.lamps.len()) {
            return None;
        }
        self.worn.iter().for_each(|(i, scale, spun)| fall::wear(&mut w, *i, *scale, spun.clone()));
        w.shots.iter_mut().zip(&self.shots).for_each(|(s, x)| (s.sets, s.free) = x.clone());
        w.things.iter_mut().zip(&self.things).for_each(|(t, x)| t.inside.clone_from(x));
        w.lamps.iter_mut().zip(&self.lamps).for_each(|(l, x)| l.inside.clone_from(x));
        w.groups.extend(self.groups.iter().cloned());
        (w.keep, w.said, w.gone, w.cell) = (self.keep.clone(), self.said.clone(), self.gone.clone(), self.cell);
        w.carry = self.carry.clone();
        w.ready();
        Some(w)
    }
}

struct Script {
    html: String,
    dir: std::path::PathBuf,
    long: f64,
    wide: f32,
    reel: Option<grain::Reel>,
    texts: Vec<Lettered>,
    heard: Option<(f64, crate::formula::Heard)>,
}

impl Script {
    fn key(&self, tag: u64, said: &[keep::Said]) -> u64 {
        let words: Vec<_> = said.iter().map(|s| (s.t, s.who, s.size, &s.boxes)).collect();
        crate::film::hash(format!("{tag:x} {} {} {words:?} {:?} {:?}", self.long, self.wide, self.texts, self.heard).as_bytes())
    }

    fn made(&self) -> Option<World> {
        crate::formula::HEARD.set(self.heard.clone());
        let page = scraper::Html::parse_fragment(&self.html);
        let found = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world");
        let made = found.and_then(|e| built(e, &self.dir, self.long, self.wide, &self.texts).ok());
        crate::formula::HEARD.set(None);
        made.map(|w| World { reel: self.reel, ..w })
    }
}

pub struct Lend {
    pub own: std::sync::atomic::AtomicBool,
    pub everyday: bool,
    tag: u64,
    pub size: usize,
    pub glass: bool,
    pub live: bool,
    pub aa: usize,
    script: std::sync::Arc<Script>,
    rest: Rest,
    held: Option<std::sync::Arc<Option<World>>>,
}

thread_local!(pub static OWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

pub fn lend(world: World, tag: u64, html: &str, dir: &Path, long: f64, texts: Vec<Lettered>) -> std::sync::Arc<Lend> {
    let heard = crate::formula::HEARD.with_borrow(|h| h.clone()).filter(|_| ["loud", "bass", "mid", "high"].iter().any(|w| html.contains(w)));
    let script = Script { html: html.to_string(), dir: dir.to_path_buf(), long, wide: world.wide, reel: world.reel, texts, heard };
    Lend::new(world, tag, std::sync::Arc::new(script))
}

impl Lend {
    fn new(world: World, tag: u64, script: std::sync::Arc<Script>) -> std::sync::Arc<Lend> {
        let (size, rest) = (world.weight(), Rest::of(&world));
        let (glass, live, aa) = (world.things.iter().any(|th| th.glass.is_some()), world.things.iter().any(|th| th.live.is_some()), world.aa);
        let everyday = chip::everyday(&world);
        let world = std::sync::Arc::new(Some(world));
        let stays = cfg!(target_arch = "wasm32") || crate::film::GIVEN.with_borrow(|g| g.is_some());
        let held = stays.then(|| world.clone());
        if !stays {
            crate::room::put(tag, world, size);
        }
        std::sync::Arc::new(Lend { own: Default::default(), everyday, tag, size, glass, live, aa, script, rest, held })
    }

    fn again(&self) -> Option<World> {
        let made = self.script.made().and_then(|w| self.rest.put(w));
        if made.is_none() {
            crate::clip::told("a model or texture of a 3D scene changed or went away while the film was drawn. Render again");
        }
        made
    }

    pub fn get(&self) -> std::sync::Arc<Option<World>> {
        self.held.clone().unwrap_or_else(|| crate::room::keep(self.tag, || (std::sync::Arc::new(self.again()), self.size)))
    }

    pub fn key(&self) -> u64 {
        self.tag
    }

    pub fn settled(&self, tag: u64, said: Vec<keep::Said>) -> Option<std::sync::Arc<Lend>> {
        let own = if self.held.is_none() { crate::room::take::<Option<World>>(self.tag) } else { None };
        let mut world = own.and_then(std::sync::Arc::into_inner).flatten().or_else(|| self.again())?;
        let key = self.script.key(self.tag, &said);
        world.settle(said, self.script.long, key);
        world.ready();
        Some(Lend::new(world, tag, self.script.clone()))
    }
}

fn built(e: scraper::ElementRef, dir: &Path, long: f64, wide: f32, texts: &[Lettered]) -> Result<World, String> {
    let mut lets: Vec<(String, String)> = vec![];
    for l in e.descendants().filter_map(scraper::ElementRef::wrap).filter(|c| c.value().name() == "let" && !c.ancestors().filter_map(scraper::ElementRef::wrap).any(|x| x.value().name() == "skin")) {
        lets.extend(l.value().attrs().map(|(n, v)| (n.to_ascii_lowercase(), v.trim().trim_start_matches('{').trim_end_matches('}').to_string())));
    }
    LETS.with_borrow_mut(|l| *l = lets);
    let a = |k: &str| e.value().attr(k);
    let triple = |k: &str, d: &str| nums(a(k).unwrap_or(d), 3, 0.0).map_err(|m| format!("{k}: {m}"));
    let mut things = vec![];
    let mut owns: Vec<(usize, f32)> = vec![];
    let (mut groups, mut parts, mut rides) = (vec![], vec![], vec![]);
    RIDE.set(None);
    gather(e, &[], long, &mut rides, &mut groups, &mut parts)?;
    let mut lamps = vec![];
    let mut aims = vec![];
    let mut turns = vec![];
    let mut skins = vec![];
    let mut steams = vec![];
    let mut props: Vec<Prop> = vec![];
    let mut joins: Vec<carry::Join> = vec![];
    let mut floor: Option<f32> = None;
    let mut shy = vec![];
    let mut pieces = vec![];
    let mut said = 0usize;
    let parts: Vec<(scraper::ElementRef, Vec<usize>, usize, Option<usize>)> = parts.into_iter().flat_map(|(c, inside)| {
        let n = said;
        said += (c.value().name() == "text") as usize;
        let count = if c.value().name() == "text" { texts.get(n).map_or(0, |t| t.1.len()) } else { 0 };
        (0..count.max(1)).map(move |k| (c, inside.clone(), n, (count > 0).then_some(k)))
    }).collect();
    let mut trips: Vec<std::sync::Arc<Ride>> = rides.iter().map(|r| r.1.clone()).collect();
    for (c, inside, text, letter) in parts {
        let mut ride = None;
        if !rides.is_empty() || c.value().attr("path").is_some() {
            RIDE.set(inside.iter().find_map(|g| rides.iter().find(|r| r.0 == *g)).map(|r| r.1.clone()));
            ride = riding(c, long)?;
            if let Some(r) = &ride {
                RIDE.set(Some(r.clone()));
                if letter.unwrap_or(0) == 0 {
                    trips.push(r.clone());
                }
            }
        }
        if c.value().name() == "shot" {
            aims.push(c);
            continue;
        }
        if c.value().name() == "moves" {
            continue;
        }
        if matches!(c.value().name(), "morph" | "coat") {
            skins.push(c);
            continue;
        }
        if c.value().name() == "steam" {
            steams.push((plume::Steam::read(c, &inside, steams.len())?, c.value().attr("on").map(str::to_string)));
            continue;
        }
        if c.value().name() == "mood" {
            turns.push(c);
            continue;
        }
        if c.value().name() == "light" {
            let get = |k: &str, d: &str, want: usize| nums(c.value().attr(k).unwrap_or(d), want, 0.0).map_err(|m| format!("<light> {k}: {m}"));
            lamps.push(Lamp { pos: get("pos", "0 1 0", 3)?, color: colour(c.value().attr("color").unwrap_or("#ffd9a0")).map_err(|m| format!("<light> color: {m}"))?, tint: None, power: get("power", "1", 1)?.remove(0), reach: get("reach", if c.value().attr("to").or(c.value().attr("cone")).is_some() { "8" } else { "4" }, 1)?.remove(0), inside, show: shown(c), flame: None, grow: Num::Still(1.0), cone: if ["to", "cone", "beam"].iter().any(|k| c.value().attr(k).is_some()) { Some((get("to", "0 0 0", 3)?, get("cone", "50", 1)?.remove(0), get("beam", "0.3", 1)?.remove(0))) } else { None } });
            continue;
        }
        let lit = lamps.len();
        let tag = c.value().name();
        let g = |k: &str| c.value().attr(k);
        let place = format!("<{tag}>");
        let mut rig = None;
        let mut speed = Num::Still(1.0);
        let mut grows = None;
        let mut remake = None;
        let mut grain = None;
        let mut curl = None;
        let mut weave = None;
        let mut mesh = match tag {
            "mesh" => {
                let given = g("size").unwrap_or("1");
                let size: Vec<f32> = if given.contains('{') {
                    let mut v = nums(given, 3, 0.0).or_else(|_| nums(given, 2, 0.0)).map_err(|m| format!("{place} size: {m}"))?;
                    if matches!(v[2], Num::Still(0.0)) {
                        v[2] = v[0].clone();
                    }
                    grows = Some(v);
                    vec![1.0]
                } else {
                    given.split_whitespace().filter_map(|v| v.parse().ok()).collect()
                };
                let size = match size[..] {
                    [s] => [s, s, s],
                    [a, b] => [a, b, a],
                    [a, b, c] => [a, b, c],
                    _ => return Err(format!("{place} size takes one to three numbers, like size=\"2 1 1\" (wide, high, deep)")),
                };
                let kind = g("shape").unwrap_or("box");
                let detail = g("detail").and_then(|v| v.parse().ok()).unwrap_or(if kind == "disc" || g("air").is_some() { 128 } else { 48usize }).clamp(8, 256);
                let tube = g("tube").map(|v| v.parse::<f32>().map_err(|_| format!("{place} tube=\"{v}\" is the tube's radius as a share of the ring's radius (half its size), from 0.01 to 0.5, like tube=\"0.08\""))).transpose()?.unwrap_or(0.3).clamp(0.01, 0.5);
                let tube = if kind == "disc" { g("inner").map(|v| v.parse::<f32>().ok().filter(|v| (0.0..=0.99).contains(v)).ok_or_else(|| format!("{place} inner=\"{v}\" is how large the hole is, as a share of the disc, from 0 (no hole) to 0.99, like inner=\"0.6\""))).transpose()?.unwrap_or(0.0) } else { tube };
                let round = g("round").map(|v| v.parse::<f32>().map_err(|_| if kind == "body" { format!("{place} round=\"{v}\" is how round the cuts of a body are, from 0 (a box with four corners) to 1 (an ellipse)") } else { format!("{place} round=\"{v}\" is how round a box's edges are in units, like round=\"0.08\"") })).transpose()?;
                let (round, bulge) = (round.unwrap_or(0.0).max(0.0), round.unwrap_or(1.0));
                let arc = g("arc").map(|v| v.parse::<f32>().map_err(|_| format!("{place} arc=\"{v}\" is how much of a torus is there, in degrees, like arc=\"180\" for half a ring"))).transpose()?.unwrap_or(360.0).clamp(1.0, 360.0);
                if grows.is_some() && (kind == "capsule" || (kind == "box" && round > 0.0)) {
                    remake = Some((kind.to_string(), detail, round));
                }
                if g("detail").is_none() && g("flat").is_none() {
                    grain = grain::Grain::of(kind, size, detail, tube, arc);
                }
                match kind {
                    "lathe" => lathe(g("profile").unwrap_or(""), detail, size[0]).map_err(|x| format!("{place} {x}"))?,
                    "body" => body(g("cuts").unwrap_or(""), bulge, detail, size[0]).map_err(|x| format!("{place} {x}"))?,
                    "pipe" => pipe(g("path").unwrap_or(""), g("tube").and_then(|v| v.parse().ok()).unwrap_or(0.05), g("detail").map_or(14, |_| detail), g("sharp").is_some()).map_err(|x| format!("{place} {x}"))?,
                    "rope" | "chain" | "cloth" => {
                        let w = fall::weave(kind, size, &g).map_err(|x| format!("{place} {x}"))?;
                        let made = w.mesh(&w.line);
                        weave = Some(w);
                        made
                    }
                    "leaf" => {
                        let bend = nums(g("bend").unwrap_or("0.35"), 1, 0.0).map_err(|m| format!("{place} bend: {m}"))?.remove(0);
                        let made = leaf(size, bend.at(0.0));
                        curl = matches!(bend, Num::Live(_)).then_some((size, bend));
                        made
                    }
                    "pressed" => pressed(g("d").unwrap_or(""), size, g("deep").map_or(Ok(0.04), |v| v.parse::<f32>().map_err(|_| format!("{place} deep=\"{v}\" is how far the shapes are pressed in, in units, like deep=\"0.04\"")))?).map_err(|x| format!("{place} {x}"))?,
                    "cut" => cut(g("d").unwrap_or(""), size, round).map_err(|x| format!("{place} {x}"))?,
                    k if crate::scenery::SHAPES.contains(&k) => crate::scenery::shape(k, size, &g, &colour).map_err(|x| format!("{place} {x}"))?,
                    "mountain" => mountain(size, g("detail").map_or(110, |_| detail), g("seed").and_then(|v| v.parse().ok()).unwrap_or(1.0)),
                    _ => shape(kind, size, detail, tube, round, arc).map_err(|x| format!("{place} {x}"))?,
                }
            }
            "flame" => {
                let s = g("size").map(|v| v.parse::<f32>().map_err(|_| format!("{place} size=\"{v}\" is how tall the flame is, like size=\"0.4\""))).transpose()?.unwrap_or(0.4);
                lathe("0 0, 0.13 0.1, 0.19 0.28, 0.15 0.52, 0.07 0.8, 0 1", 24, s)?
            }
            "particles" => shape("sphere", [1.0, 1.0, 1.0], 10, 0.3, 0.0, 360.0)?,
            "model" => {
                let src = g("src").ok_or(format!("{place} needs src=\"file.glb\""))?;
                if src.contains("://") {
                    return Err(format!("{place} src must be a local .glb or .gltf file"));
                }
                speed = nums(g("speed").unwrap_or("1"), 1, 1.0).map_err(|m| format!("{place} speed: {m}"))?.remove(0);
                let own = match g("fit").map(str::trim) {
                    None => false,
                    Some("none") => true,
                    Some(v) => return Err(format!("{place} fit=\"{v}\": a model takes fit=\"none\", which keeps the size and the origin of its file. Without fit it is 1 unit large and stands on y 0; scale=\"2\" makes it larger")),
                };
                let (m, r, big) = crate::model::load(dir, src, g("play"), own).map_err(|m| format!("{place} {m}"))?;
                if own {
                    owns.push((things.len(), big));
                }
                rig = r;
                m
            }
            "text" => {
                if let Some(v) = g("split").filter(|v| !["letters", "words"].contains(&v.trim())) {
                    return Err(format!("{place} split=\"{v}\": use split=\"letters\" or split=\"words\", so that each one falls by itself"));
                }
                let size = g("size").map(|v| v.parse::<f32>().map_err(|_| format!("{place} size=\"{v}\" is the letter size in units, like size=\"1\""))).transpose()?.unwrap_or(1.0);
                let words = texts.get(text).ok_or(format!("{place} has no words"))?;
                let size = match g("fit") {
                    None => size,
                    Some(v) => {
                        use vello_cpu::kurbo::Shape;
                        let room = v.trim().parse::<f64>().ok().filter(|v| *v > 0.0).ok_or(format!("{place} fit=\"{v}\" is the widest the words may be, in units, like fit=\"6\""))?;
                        size.min((room * 100.0 / words.0.bounding_box().width().max(1e-6)) as f32)
                    }
                };
                let depth = g("depth").map(|v| v.parse::<f32>().map_err(|_| format!("{place} depth=\"{v}\" is how thick the letters are, like depth=\"0.2\""))).transpose()?.unwrap_or(0.2 * size);
                let round = g("round").map(|v| v.parse::<f32>().map_err(|_| format!("{place} round=\"{v}\" is how round the edges of the letters are in units, like round=\"0.02\""))).transpose()?.unwrap_or(0.0);
                let (whole, each) = words;
                let path = letter.map_or(whole, |k| &each[k].1);
                let mut m = extrude(path, size, depth, whole, round).map_err(|x| format!("{place} {x}"))?;
                if let Some(c) = g("edge") {
                    m.mats[1].color = colour(c).map_err(|x| format!("{place} edge: {x}"))?;
                }
                m
            }
            "sound" | "audio" | "voice" | "captions" | "camera" => return Err(format!("<{tag}> can't be inside <world>: put it after </world>, in the same scene")),
            other => return Err(format!("<{other}> can't be inside <world>. Use <mesh shape=\"box\"/>, <model src=\"chair.glb\"/>, <text>Halo</text>, <particles/>, <flame/>, <steam on=\"#cup\"/>, <light pos=\"0 1 0\"/>, <shot/> or a <group> of them")),
        };
        let mut tint = None;
        let grown = tag == "mesh" && g("shape").is_some_and(|k| crate::scenery::SHAPES.contains(&k));
        if let Some(cv) = g("color").filter(|_| !grown) {
            let keep = if tag == "text" && g("edge").is_some() { 1 } else { usize::MAX };
            let c = if let Some(i) = cv.find('{') {
                let pair: Vec<&str> = cv[..i].split_whitespace().collect();
                let [a, b] = pair[..] else {
                    return Err(format!("{place} color=\"{cv}\": a colour that changes takes two colours and how far it is from the first to the second, 0 to 1, like color=\"#ffffff #3b6cff {{ramp(t, 1, 1.5)}}\""));
                };
                let (a, b) = (colour(a).map_err(|m| format!("{place} color: {m}"))?, colour(b).map_err(|m| format!("{place} color: {m}"))?);
                tint = Some((a, b, nums(&cv[i..], 1, 0.0).map_err(|m| format!("{place} color: {m}"))?.remove(0), keep));
                a
            } else {
                colour(cv).map_err(|m| format!("{place} color: {m}"))?
            };
            mesh.mats.iter_mut().enumerate().filter(|(i, _)| *i != keep).for_each(|(_, m)| (m.color, m.texture) = (c, None));
        }
        if g("shape") == Some("pressed") {
            let c = g("ink").or(g("color").filter(|v| !v.contains('{'))).map(colour).transpose().map_err(|m| format!("{place} ink: {m}"))?;
            mesh.mats[1].color = c.unwrap_or(mesh.mats[1].color);
        }
        let disc = g("shape") == Some("disc");
        let (mut live, mut shows) = (None, None);
        if g("data-screen").is_some() {
            let made = screen::put(&mut mesh, c, dir, long)?;
            (live, shows) = (made.0, Some(made.1));
        } else if let Some(k) = c.children().filter_map(scraper::ElementRef::wrap).find(|k| k.value().name() == "skin") {
            let num = |n: &str, d: u32| k.value().attr(n).and_then(|v| v.trim_end_matches("px").parse::<u32>().ok()).unwrap_or(d).clamp(16, 4096);
            let (sw, sh) = (num("width", 1024), num("height", 512));
            let ground = if disc { r##" style="background:#0000""## } else { "" };
            let made = |long: f64| -> Result<crate::film::Film, String> {
                let src = format!(r#"<film width="{sw}" height="{sh}" fps="30"{ground}><scene duration="{long}s">{}</scene></film>"#, k.inner_html());
                let (f, probs) = crate::film::inner(&src, &dir.join("skin.html")).map_err(|m| format!("{place} <skin>: {m}"))?;
                match probs.iter().find(|p| p.error) {
                    Some(p) => Err(format!("{place} <skin>: {}", p.text)),
                    None => Ok(f),
                }
            };
            let f = made(1.0)?;
            let tex = painted(&f, 0.0);
            if ["{", "animation", "motion", "at=", "split", "count-", "<video", "<world", "<story", "path=", "morph", "until", "<cursor", "<parts", "<script"].iter().any(|w| k.inner_html().contains(w)) {
                live = made(long.max(1.0)).ok().map(|f| Live::new(f, long)).filter(|l| !l.runs.is_empty());
            }
            if let Some(m) = mesh.mats.first_mut() {
                m.texture = Some(std::sync::Arc::new(tex));
                if m.texture.as_ref().is_some_and(|t| t.a.is_some()) && disc {
                    m.blend = true;
                } else if m.texture.as_ref().is_some_and(|t| t.a.is_some()) && m.cut.is_none() && !m.blend {
                    m.cut = Some(0.5);
                }
            }
        }
        if let Some(file) = g("texture") {
            if file.to_ascii_lowercase().ends_with(".svg") {
                return Err(format!("{place} texture \"{file}\" is an SVG. Put it on with a skin: <skin width=\"1024\" height=\"512\"><img src=\"{file}\" style=\"width: 1024px; height: 512px; object-fit: contain\"></skin>"));
            }
            let bytes = crate::film::fetch(dir, file).map_err(|m| format!("{place} texture: {m}"))?;
            let tex = Tex::shared(&bytes).ok_or_else(|| format!("{place} texture {}", crate::film::unread(&bytes, file)))?;
            let cut = tex.a.is_some();
            if let Some(m) = mesh.mats.first_mut() {
                m.texture = Some(tex);
                if cut && (disc || misty(m.texture.as_ref().and_then(|t| t.a.as_deref()).unwrap_or(&[]))) {
                    m.blend = true;
                } else if cut && m.cut.is_none() && !m.blend {
                    m.cut = Some(0.5);
                }
            }
        }
        let mut fade = Num::Still(1.0);
        if let Some(v) = g("opacity").filter(|v| v.contains('{')) {
            fade = nums(v, 1, 1.0).map_err(|m| format!("{place} opacity: {m}"))?.remove(0);
        } else if let Some(v) = g("opacity") {
            let k = v.parse::<f32>().map_err(|_| format!("{place} opacity=\"{v}\" is a number from 0 to 1"))?.clamp(0.0, 1.0);
            mesh.mats.iter_mut().for_each(|m| (m.alpha, m.blend) = (k, k < 1.0));
        }
        if let Some(v) = g("metal") {
            let k = v.parse::<f32>().map_err(|_| format!("{place} metal=\"{v}\" is a number from 0 to 1"))?.clamp(0.0, 1.0);
            mesh.mats.iter_mut().for_each(|m| m.metal = k);
        }
        let num3 = |k: &str, d: &str, f: f32| nums(g(k).unwrap_or(d), 3, f).map_err(|m| format!("{place} {k}: {m}"));
        let one = |k: &str, d: f32| -> Result<f32, String> { g(k).map(|v| v.trim_end_matches('s').parse::<f32>().map_err(|_| format!("{place} {k}=\"{v}\" is a number"))).transpose().map(|x| x.unwrap_or(d)) };
        if tag == "flame" {
            if g("color").is_none() {
                mesh.mats[0].color = colour("#ff8a1f")?;
            }
            mesh.mats[0].glow = true;
        }
        if g("glow").is_some() {
            mesh.mats.iter_mut().for_each(|m| m.glow = true);
        }
        let emit = if tag == "particles" {
            let speed = num3("speed", "0 1 0", 0.0)?;
            let vel = [0, 1, 2].map(|c| speed[c].at(0.0));
            let live = if ["rate", "speed", "spread", "size"].iter().any(|k| g(k).is_some_and(|v| v.contains('{'))) {
                let num = |k: &str, d: &str| nums(g(k).unwrap_or(d), 1, 0.0).map(|mut v| v.remove(0)).map_err(|m| format!("{place} {k}: {m}"));
                Some(Flow::read(&num("rate", "30")?, speed, num("spread", "0.3")?, num("size", "0.06")?, long))
            } else {
                None
            };
            let base = mesh.mats[0].clone();
            let alpha = base.alpha;
            let steps = if base.glow { 8 } else { 64 };
            mesh.mats = (1..=steps).map(|k| Mat { alpha: k as f32 / steps as f32, blend: k < steps || alpha < 1.0, ..base.clone() }).collect();
            mesh.tri_mat = vec![0; mesh.tri.len()];
            let (life, grow, gravity, seed) = (one("life", 1.5)?.clamp(0.05, 30.0), one("grow", 1.0)?.max(0.0), one("gravity", 0.0)?, one("seed", 1.0)? as u32);
            Some(match live {
                Some((flow, [x, y, z, spread, size, rate])) => Emit { rate: rate.max(0.1), life, vel: [x, y, z], spread: spread.max(0.0), size: size.max(0.001), grow, gravity, alpha, seed, live: Some(flow) },
                None => Emit { rate: one("rate", 30.0)?.clamp(0.1, 400.0), life, vel, spread: one("spread", 0.3)?.max(0.0), size: one("size", 0.06)?.max(0.001), grow, gravity, alpha, seed, live: None },
            })
        } else {
            None
        };
        let skin = match g("surface") {
            Some("water") if matches!(g("shape"), Some("plane" | "sea" | "cut" | "cylinder")) => None,
            Some("water") => return Err(format!("{place} surface=\"water\" is for a plane, a flat cylinder or a cut (a pool, a puddle). For moving waves use <mesh shape=\"sea\" size=\"24 0.5 16\"/>")),
            Some(v) => Some(SKINS.iter().find(|k| k.0 == v).map(|k| k.1).ok_or(format!("{place} surface=\"{v}\" is not a surface. Use {}", SKINS.map(|k| k.0).join(", ")))?),
            None if g("shape") == Some("mountain") => Some(Skin::Rock),
            None => None,
        };
        let skin = if skin == Some(Skin::Wood) && g("shape") == Some("plane") { Some(Skin::Planks) } else { skin };
        let surface = skin.map(|skin| -> Result<Surface, String> {
            let (lo, hi) = mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
            let real: V3 = [0, 1, 2].map(|i| grows.as_ref().map_or(1.0, |s| (0..=40).map(|k| s[i].at(long as f64 * k as f64 / 40.0)).fold(0.0, f32::max)));
            let span = [0, 1, 2].map(|i| (hi[i] - lo[i]) * real[i]);
            let long = (0..3).max_by(|a, b| span[*a].total_cmp(&span[*b])).unwrap_or(0);
            let wide = span.iter().cloned().fold(0.0, f32::max);
            let grain = one("grain", if skin == Skin::Rock { (wide / 2.5).max(1.0) } else { 1.0 })?.max(0.01);
            Ok(Surface { skin, grain, long, snow: g("snow").map(|_| one("snow", 0.6)).transpose()?, top: hi[1] })
        });
        let surface = surface.transpose()?;
        let wave = if g("shape") == Some("flag") { Some((nums(g("wave").unwrap_or("0.12"), 1, 0.0).map_err(|m| format!("{place} wave: {m}"))?.remove(0), mesh.pos.iter().map(|p| p[0]).fold(0.0, f32::max).max(1e-4), one("wind", 1.0)?)) } else { None };
        let sea = if tag == "mesh" && (g("shape") == Some("sea") || g("surface") == Some("water")) {
            let waves = g("shape") == Some("sea");
            let deep = mesh.pos.iter().map(|p| p[2]).fold(0.0, f32::max).max(0.01);
            let tall = if waves { g("size").and_then(|v| v.split_whitespace().nth(1)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5) } else { 0.0 };
            Some(Sea { amp: tall * 0.58, long: one("length", (tall * 6.0).max(1.2))?.max(0.05), speed: one("wind", 1.0)?, deep, shore: g("shore").is_some() })
        } else {
            None
        };
        let endless = g("shape") == Some("plane") && !inside.iter().any(|k: &usize| groups[*k].scenery) && mesh.pos.iter().map(|p| p[0].abs().min(p[2].abs())).fold(f32::MAX, f32::min) >= 6.0;
        let flame = (tag == "flame").then(|| things.len() as u32 + 1);
        if flame.is_some() && g("light") != Some("off") {
            let s: f32 = g("size").and_then(|v| v.parse().ok()).unwrap_or(0.4);
            let mut pos = num3("pos", "0 0 0", 0.0)?;
            pos[1] = match &pos[1] {
                Num::Still(v) => Num::Still(v + s * 0.55),
                live => live.clone(),
            };
            lamps.push(Lamp { pos, color: colour("#ff9d45")?, tint: None, power: nums(g("power").unwrap_or("1.6"), 1, 0.0).map_err(|m| format!("{place} power: {m}"))?.remove(0), reach: Num::Still(s * 14.0), inside: inside.clone(), show: shown(c), flame, grow: num3("scale", "1", 1.0)?.remove(1), cone: None });
        }
        if tag == "mesh" && g("glow").is_some() && g("light") != Some("off") && g("air").is_none() && g("night").is_none() && lamps.len() < 8 {
            let size: Vec<f32> = g("size").unwrap_or("1").split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let (thin, wide) = (size.iter().copied().fold(f32::MAX, f32::min), size.iter().copied().fold(0.0f32, f32::max));
            if (0.08..=1.2).contains(&thin) && wide <= 1.6 {
                let power = match nums(g("opacity").unwrap_or("1"), 1, 1.0)?.remove(0) {
                    Num::Still(v) => Num::Still(v * 0.8),
                    live => live,
                };
                lamps.push(Lamp { pos: num3("pos", "0 0 0", 0.0)?, color: tint.as_ref().map_or_else(|| colour(g("color").unwrap_or("#ffffff")), |t| Ok(t.0)).map_err(|m| format!("{place} color: {m}"))?, tint: tint.as_ref().map(|_| things.len()), power, reach: Num::Still(1.2 + wide * 6.0), inside: inside.clone(), show: shown(c), flame: None, grow: Num::Still(1.0), cone: None });
            }
        }
        let glass = match g("glass").map(str::trim) {
            None => None,
            Some("") => Some(1.5),
            Some("water") => Some(1.33),
            Some(v) => Some(v.parse::<f32>().ok().filter(|k| (1.0..=2.5).contains(k)).ok_or(format!("{place} glass=\"{v}\" is what it is made of: glass alone, glass=\"water\", or how much it bends light, from 1 (not at all) to 2.4 (diamond)"))?),
        };
        if glass.is_some() {
            mesh.mats.iter_mut().for_each(|m| (m.alpha, m.blend) = (0.3, true));
        }
        let shine = match g("shine") {
            None if glass.is_some() => Some(0.95),
            Some(v) => Some(v.parse::<f32>().map_err(|_| format!("{place} shine=\"{v}\" is a number from 0 to 1"))?.clamp(0.0, 1.0)),
            None if sea.is_some() => Some(0.55),
            None if tag == "mesh" => Some(match skin {
                Some(Skin::Crust) => 0.12,
                Some(Skin::Stone | Skin::Rock | Skin::Brick | Skin::Fabric | Skin::Grass) => 0.05,
                Some(Skin::Marble) => 0.7,
                None if g("shape").is_some_and(crate::scenery::leafy) => 0.04,
                _ => 0.35,
            }),
            None if tag == "particles" => Some(0.0),
            None => None,
        };
        let floor_like = tag == "mesh" && g("shape") == Some("plane");
        let rained = e.value().attr("wet").filter(|_| floor_like && g("turn").is_none() && sea.is_none() && skin != Some(Skin::Grass));
        let rained = rained.map(|v| if v.trim().is_empty() { Ok(0.7) } else { v.parse::<f32>().map_err(|_| format!("wet=\"{v}\" is how wet the ground is after rain, from 0 to 1: it darkens, mirrors what stands on it and holds puddles")) }).transpose()?.unwrap_or(0.0);
        let wet = one("wet", rained)?.clamp(0.0, 1.0);
        let level = {
            let (lo, hi) = mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
            (hi[1] - lo[1]) <= 0.12 * (hi[0] - lo[0]).min(hi[2] - lo[2])
        };
        let pool = match () {
            _ if tag != "mesh" => 0,
            _ if sea.is_some() => 1,
            _ if level && g("shape") != Some("sweep") && shine.unwrap_or(0.0) >= 0.9 && mesh.mats[0].metal >= 0.9 => 2,
            _ if floor_like && (wet > 0.0 || shine.unwrap_or(0.0) > 0.55) => 3,
            _ => 0,
        };
        let filled = match g("shape") {
            Some("cylinder" | "disc" | "cut") => true,
            Some("lathe") => liquid::lid(g("profile").unwrap_or("")),
            _ => false,
        };
        let pourable = filled && pool == 0 && shine.unwrap_or(0.0) > 0.55 && mesh.mats.iter().all(|m| m.metal <= 0.0) && g("glass").is_none();
        let me = things.len();
        let scenery = inside.iter().any(|k: &usize| groups[*k].scenery);
        let mirrored = inside.iter().any(|k: &usize| groups[*k].scale.iter().enumerate().any(|(i, v)| (scenery || i == 1) && matches!(v, Num::Still(v) if *v < 0.0)));
        let far = inside.iter().any(|k: &usize| groups[*k].far);
        let soft = g("soft").is_some() && !["falls", "lands", "push", "hang", "tips", "moves"].iter().any(|k| g(k).is_some());
        let air = one("air", 0.0)?;
        if g("air").is_some() && !(0.005..=4.0).contains(&air) {
            return Err(format!("{place} air=\"{}\" is how thick the glow round a ball is, as a share of the ball: 0.05 is a planet's air, 1 the glow of a sun", g("air").unwrap_or("")));
        }
        let night = g("night").is_some();
        if soft || air > 0.0 || night {
            mesh.mats.iter_mut().for_each(|m| m.blend = true);
        }
        let sway = g("sway").map(|v| nums(v, 1, 0.0).map_err(|m| format!("{place} sway: {m}"))).transpose()?.map(|mut v| (v.remove(0), mesh.pos.iter().map(|p| p[1].abs()).fold(0.0, f32::max).max(1e-4)));
        for x in std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).filter(|x| !scenery && x.value().attr("join").is_some()) {
            let name = x.value().attr("join").unwrap_or("").trim().to_string();
            let label = x.value().attr("id").map_or(format!("<{}>", x.value().name()), |i| format!("#{i}"));
            match joins.iter_mut().find(|j| j.name == name && j.label == label) {
                Some(j) => j.who.push(me),
                None => joins.push(carry::Join { name, label, who: vec![me] }),
            }
        }
        for name in std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).filter_map(|x| x.value().attr("id")).filter(|_| !scenery) {
            let name = format!("#{name}");
            match props.iter_mut().find(|p| p.name == name) {
                Some(p) => p.who.push(me),
                None => props.push(Prop { name, named: true, who: vec![me], own: None }),
            }
        }
        if tag == "mesh" && g("shape") == Some("plane") {
            floor = Some(num3("pos", "0 0 0", 0.0)?[1].at(0.0)).filter(|_| inside.is_empty()).or(floor);
        }
        if scenery && floor.is_none() {
            floor = inside.iter().find(|k| groups[**k].scenery).map(|k| groups[*k].pos[1].at(0.0));
        }
        let outer = (rig.is_none() && weave.is_none() && wave.is_none() && sea.is_none() && sway.is_none() && flame.is_none() && emit.is_none() && mesh.pos.len() > 60).then(|| {
            let keep = known_edge(&mesh.pos);
            let pick = |k: &u32| mesh.pos[*k as usize];
            Mesh { pos: keep.iter().map(pick).collect(), nor: vec![[0.0, 1.0, 0.0]; keep.len()], uv: vec![], tri: (0..keep.len() as u32).map(|i| [i, i, i]).collect(), mats: mesh.mats.iter().take(1).cloned().collect(), tri_mat: vec![] }
        });
        let grain = grain.filter(|x| outer.is_some() && live.is_none() && x.same(&mesh));
        let closed = tag == "mesh" && g("arc").is_none() && matches!(g("shape"), Some("box" | "sphere" | "cylinder" | "capsule" | "cone" | "torus" | "wedge" | "pyramid" | "body"));
        let block = if tag == "mesh" && g("shape") == Some("box") { 1 + g("round").and_then(|v| v.parse::<f32>().ok()).is_some_and(|v| v > 0.0) as u8 } else { 0 };
        things.push(Thing { live, shows, grain, mesh, closed, block, outer, surface, remake, bend: curl, tint, wave, sea, flame, size: grows, fade, inside, rig, speed, pos: ride.as_ref().map_or_else(|| num3("pos", "0 0 0", 0.0), |r| Ok(borne(r)))?, turn: ride.as_ref().and_then(|r| faced(r, c)).map_or_else(|| num3("turn", "0 0 0", 0.0), Ok)?, scale: num3("scale", "1", 1.0)?, shine, pourable, liquid: false, flat: g("flat").is_some(), ground: c.value().name() == "mesh" && matches!(g("shape"), Some("plane" | "sea" | "sweep")), endless, emit, show: shown(c), leafy: mirrored || g("shape").is_some_and(crate::scenery::leafy), slab: g("thin").is_some() && (closed || matches!(g("shape"), Some("cut" | "pressed"))), thin: g("thin").is_some() || g("shape").is_some_and(|s| s == "leaf" || crate::scenery::leafy(s)), shadow: !far && g("shadow") != Some("off") && air <= 0.0 && !night, oneside: g("oneside").is_some() || air > 0.0 || disc, soft, mirror: g("mirror").is_some(), coarse: scenery, sway, kind: named(c), tone: g("color").and_then(|v| v.split_whitespace().next()).map_or(String::new(), |v| format!(" {v}")), bulky: g("size").unwrap_or("").to_string(), line: line_of(c), head: c.value().attrs().filter(|a| !["data-line", "data-called"].contains(&a.0)).fold(tag.to_string(), |s, (k, v)| format!("{s} {k}=\"{v}\"")), ask: if weave.is_some() { None } else { fall::letter(fall::ask(c)?, c, letter.map(|k| (k, texts[text].1[k].0.as_str())))? }, weave, letters: letter.map(|_| 100_000 + text), lamps: (lit, lamps.len()), glass, pool, wet, air, night });
        shy.push(std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).any(|x| x.value().attr("avoid").is_some()));
        pieces.push(std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).find_map(|x| x.value().attr("data-piece")).map(str::to_string));
    }
    RIDE.set(None);
    if things.is_empty() {
        return Err("<world> is empty. Put shapes in it: <mesh shape=\"box\" color=\"#e4572e\" turn=\"0 {t*40} 0\"/>".into());
    }
    let whole: Vec<usize> = (0..things.len()).filter(|k| !things[*k].ground && !things[*k].inside.iter().any(|g| groups[*g].scenery)).collect();
    for k in &whole {
        let th: &Thing = &things[*k];
        if props.iter().filter(|p| !p.named).count() < 400 && th.emit.is_none() && th.flame.is_none() && !th.mesh.mats.iter().any(|m| m.glow || m.alpha < 0.5) {
            let near = props.iter().filter(|p| p.named && p.who.contains(k)).min_by_key(|p| p.who.len()).map(|p| p.name.clone());
            props.push(Prop { name: near.or(th.line.clone()).unwrap_or(format!("object {}", k + 1)), named: false, who: vec![*k], own: None });
        }
    }
    props.iter_mut().for_each(|p| p.own = owns.iter().find(|o| p.who.contains(&o.0)).map(|o| o.1));
    let mut shots: Vec<Shot> = vec![];
    for c in aims.iter().copied() {
        let g = |k: &str| c.value().attr(k);
        let secs = |k: &str, d: f64| g(k).map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("<shot> {k}=\"{v}\" is a time, like {k}=\"2.5s\""))).transpose().map(|v| v.unwrap_or(d));
        let part = |k: &str, d: f32| g(k).map(|v| v.parse::<f32>().map_err(|_| format!("<shot> {k}=\"{v}\" is a number, like {k}=\"{d}\""))).transpose().map(|v| v.unwrap_or(d));
        let path = g("move").map(|v| PATHS.iter().find(|p| p.0 == v.trim()).ok_or_else(|| format!("<shot> move=\"{v}\" is not a camera move. Use {}, like <shot on=\"robot\" move=\"follow\"/>", PATHS.map(|p| p.0).join(", ")))).transpose()?;
        let (mut who, mut each): (Vec<usize>, Vec<Vec<usize>>) = (vec![], vec![]);
        for n in g("on").unwrap_or("").split_whitespace() {
            let n = format!("#{}", n.trim_start_matches('#'));
            let p = props.iter().find(|p| p.named && p.name == n).ok_or_else(|| {
                let known: Vec<&str> = props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect();
                format!("<shot> on=\"{n}\" is not in this world. {}", if known.is_empty() { "Give the object an id, like <group id=\"lamp\">".to_string() } else { format!("It has {}", known.join(", ")) })
            })?;
            who.extend(&p.who);
            each.push(p.who.clone());
        }
        if who.is_empty() {
            who = whole.clone();
        }
        let keys = match path.map(|p| p.1) {
            Some(Course::Handover) if each.len() < 2 => return Err("<shot move=\"handover\"> goes from one object to the next, so on needs two or more ids in order: on=\"telescope planet\"".into()),
            Some(Course::Handover) => (0..each.len() * 2 - 1).map(|i| if i % 2 == 0 { each[i / 2].clone() } else { [each[i / 2].clone(), each[i / 2 + 1].clone()].concat() }).collect(),
            Some(Course::Reveal) if each.len() > 1 => vec![each[0].clone(), who.clone()],
            _ => vec![who.clone()],
        };
        let level = match g("height") {
            Some("low") => "5",
            Some("eye") => "12",
            Some("high") => "35",
            Some("top") => "80",
            Some(v) => v,
            None => path.map_or("12", |p| p.3),
        };
        let mut free = [0.06f32, 0.06, 0.94, 0.94];
        let auto = g("clear").and_then(cleared);
        let words: Vec<&str> = g("clear").filter(|_| auto.is_none()).unwrap_or("").split_whitespace().collect();
        for w in words.chunks(2) {
            let size = w.get(1).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).filter(|v| (0.0..=80.0).contains(v));
            let (Some(size), Some(side)) = (size, ["left", "top", "right", "bottom"].iter().position(|s| *s == w[0])) else {
                return Err("<shot> clear is the part of the picture to leave free for words, like clear=\"top 30%\" or clear=\"left 45%\". clear=\"top\" measures the words itself, clear=\"words\" also finds their side".into());
            };
            free[side] = if side < 2 { size / 100.0 + 0.02 } else { 0.98 - size / 100.0 };
        }
        if free[2] - free[0] < 0.1 || free[3] - free[1] < 0.1 {
            return Err("<shot> clear leaves no room for the objects".into());
        }
        let fly = flight(c, &aims, long, (secs("at", 0.0)?, g("over").map(|_| secs("over", 0.0)).transpose()?))?;
        trips.extend(fly.clone());
        shots.push(Shot { clear: g("clear").is_some(), auto, at: secs("at", 0.0)?, end: long, time: secs("time", 1.2)?.max(0.0), angle: nums(g("angle").unwrap_or("20"), 1, 0.0).map_err(|m| format!("<shot> angle: {m}"))?.remove(0), height: nums(level, 1, 0.0).map_err(|m| format!("<shot> height: {m}. Or use low, eye, high or top"))?.remove(0), free, fill: part("fill", 0.95)?, push: part("push", 1.0)?, still: g("still").is_some(), fly, path: path.map(|p| p.1), over: g("over").map(|_| secs("over", 0.0)).transpose()?, by: part("by", path.map_or(0.0, |p| p.2))?, keys, lead: g("on").and_then(|v| v.split_whitespace().next()).map(|v| format!("#{}", v.trim_start_matches('#'))), sets: vec![], drift: g("drift").map(|_| part("drift", 0.0)).transpose()? });
    }
    shots.sort_by(|a, b| a.at.total_cmp(&b.at));
    let slow = e.value().attr("drift").map(|v| v.trim().parse::<f32>().ok().filter(|v| v.abs() <= 40.0).ok_or_else(|| format!("drift=\"{v}\" is how many degrees a second the camera goes on turning, like drift=\"3\", and 0 stands still"))).transpose()?;
    let ends = shots.len().saturating_sub(1);
    for (k, s) in shots.iter_mut().enumerate().filter(|(_, s)| s.drift.is_none() && !s.still) {
        let plain = s.path.is_some() || matches!((&s.angle, &s.height), (Num::Still(_), Num::Still(_)));
        s.drift = slow.or(s.path.as_ref().map(|_| 3.0)).filter(|_| plain).map(|d| if k == ends && k > 0 { d / 2.0 } else { d });
    }
    let mut set = given(e, &[])?;
    let air = Sky::read(&set)?;
    let mut moods = vec![];
    for m in turns {
        let secs = |k: &str| m.value().attr(k).map(|v| v.trim().trim_end_matches('s').parse::<f64>().map_err(|_| format!("<mood> {k}=\"{v}\" is a time, like {k}=\"3s\""))).transpose();
        let at = secs("at")?.ok_or("<mood> needs at=\"3s\", when the light starts to change: <mood at=\"3s\" over=\"4s\" light=\"golden\"/>")?;
        if m.value().attr("light").is_none() && AIR.iter().all(|k| m.value().attr(k).is_none()) {
            return Err("<mood> needs what the light becomes: light=\"day\", golden, studio, soft, night or space, or any of sun, sunlight, sky, ground, background, haze, stars and spot".into());
        }
        moods.push((at, secs("over")?.unwrap_or(2.0).max(0.0), m));
    }
    moods.sort_by(|a, b| a.0.total_cmp(&b.0));
    let moods = moods
        .into_iter()
        .map(|(at, over, m)| {
            set = given(m, &set)?;
            Ok((at, over, Sky::read(&set)?))
        })
        .collect::<Result<Vec<_>, String>>()
        .map_err(|m| if m.starts_with("<mood>") { m } else { format!("<mood> {m}") })?;
    let mut made = World {
        things,
        groups,
        lamps,
        shots,
        props,
        floor,
        camera: triple("camera", "0 1.6 5")?,
        look: triple("look", "0 0.3 0")?,
        fov: nums(a("fov").unwrap_or("35"), 1, 35.0)?.remove(0),
        air,
        moods,
        shadows: a("shadows") != Some("off"),
        aa: a("aa").map(|v| v.parse::<usize>().ok().filter(|n| (1..=4).contains(n)).ok_or(format!("aa=\"{v}\" is how many samples each pixel takes across and down, 1 to 4, like aa=\"3\" (2 if not given)"))).transpose()?.unwrap_or(2),
        drift: None,
        orbit: a("orbit").map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("orbit=\"{v}\" is the time of one turn, like orbit=\"12s\""))).transpose()?,
        cell: 0.05,
        id: Number(0),
        still: vec![],
        fixed: Default::default(),
        skins: chip::Skins::default(),
        clear: a("clear").map(|v| cleared(v).ok_or(format!("<world> clear=\"{v}\" is not known. With your own camera write clear=\"words\": the camera then keeps back as far as the words need. A part of the picture, like clear=\"top 30%\", belongs on a <shot>"))).transpose()?,
        keep: None,
        said: vec![],
        shy,
        pieces,
        gone: vec![],
        bulk: vec![],
        wide,
        blur: match a("focus").map(str::trim) {
            None | Some("off") => 0.0,
            Some("" | "soft") => 1.0,
            Some(v) => v.parse::<f32>().ok().filter(|k| (0.0..=4.0).contains(k)).ok_or(format!("focus=\"{v}\" is how soft everything behind the object of the shot is: focus=\"soft\", or a number from 0 to 4 (1 is soft)"))?,
        },
        told: Default::default(),
        reel: None,
        joins,
        window: None,
        carry: Default::default(),
        morphs: vec![],
        coats: vec![],
        heirs: vec![],
        rides: trips,
        written: 0,
        steam: vec![],
    };
    made.bulk = made.things.iter().map(|th| th.mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))))).collect();
    made.drift = slow.filter(|d| *d != 0.0 && made.camera.iter().chain(&made.look).all(|n| matches!(n, Num::Still(_)))).map(|d| (d, long));
    made.written = made.groups.len();
    if let Some(w) = window::asked(&|k| a(k).map(str::to_string))? {
        made.windowed(&w, long)?;
    }
    made.dressed(&skins)?;
    made.steams(steams)?;
    Ok(made)
}

#[inline(always)]
fn between(from: f32, to: f32) -> bool {
    to - from < 1.0 && (from - 0.52).floor() == (to - 0.48).floor()
}

fn span(q: [[f32; 2]; 3], inv: f32, y: f32, x0: usize, x1: usize) -> (usize, usize) {
    let (mut lo, mut hi) = (x0 as f32, x1 as f32);
    let small = q.iter().all(|p| p[0].abs() < 8192.0 && p[1].abs() < 8192.0);
    for (a, b) in [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])] {
        let slope = -(b[1] - a[1]) * inv;
        let start = ((b[0] - a[0]) * (y - a[1]) + (b[1] - a[1]) * (a[0] - 0.5)) * inv;
        let sharp = small && (b[0] - a[0]).abs() < (b[1] - a[1]).abs() * 8.0;
        if slope > 0.0 {
            lo = lo.max(if sharp { (-start / slope - 0.05).ceil() } else { -start / slope - 1.0 });
        } else if slope < 0.0 {
            hi = hi.min(-start / slope + if sharp { 0.05 } else { 1.0 });
        } else if start < -1e-3 {
            return (1, 0);
        }
    }
    if hi < 0.0 || lo > hi { (1, 0) } else { (lo.max(0.0) as usize, hi as usize) }
}

fn weights(q: &[[f32; 3]; 3], inv: f32, x: f32, y: f32) -> [f32; 3] {
    let e = |a: [f32; 3], b: [f32; 3]| ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) * inv;
    [e(q[1], q[2]), e(q[2], q[0]), e(q[0], q[1])]
}

fn row(q: &[[f32; 3]; 3], inv: f32, y: f32, x0: usize, x1: usize) -> Option<(usize, usize)> {
    let (mut a, mut b) = span([0, 1, 2].map(|i| [q[i][0], q[i][1]]), inv, y, x0, x1);
    let inside = |x: usize| weights(q, inv, x as f32 + 0.5, y).iter().all(|w| *w >= 0.0);
    while a <= b && !inside(a) {
        a += 1;
    }
    while b > a && !inside(b) {
        b -= 1;
    }
    (a <= b).then_some((a, b))
}

struct Rows {
    sides: [(f32, f32, f32, f32); 3],
    plain: bool,
}

impl Rows {
    fn new(q: &[[f32; 3]; 3], inv: f32) -> Rows {
        let small = q.iter().all(|p| p[0].abs() < 4096.0 && p[1].abs() < 4096.0);
        let sides = [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])].map(|(a, b)| {
            let (w, h) = (b[0] - a[0], b[1] - a[1]);
            let k = w / h;
            (-h * inv, a[0] - 0.5 - a[1] * k, k, if w.abs() < h.abs() * 8.0 { 0.05 } else { 1.0 })
        });
        Rows { sides, plain: small && sides.iter().all(|s| s.0 != 0.0 && s.2.abs() < 1000.0) }
    }

    fn at(&self, q: &[[f32; 3]; 3], inv: f32, y: f32, x0: usize, x1: usize) -> Option<(usize, usize)> {
        if !self.plain {
            return row(q, inv, y, x0, x1);
        }
        let (mut lo, mut hi) = (x0 as f32, x1 as f32);
        for (side, c, k, room) in self.sides {
            let x = c + y * k;
            if side > 0.0 {
                lo = lo.max(x - room);
            } else {
                hi = hi.min(x + room);
            }
        }
        if hi < 0.0 || lo > hi {
            return None;
        }
        let (mut a, mut b) = (lo.max(0.0).ceil() as usize, hi as usize);
        let inside = |x: usize| weights(q, inv, x as f32 + 0.5, y).iter().all(|w| *w >= 0.0);
        while a <= b && !inside(a) {
            a += 1;
        }
        while b > a && !inside(b) {
            b -= 1;
        }
        (a <= b).then_some((a, b))
    }
}

fn slope(q: &[[f32; 3]; 3], inv: f32, v: [f32; 3]) -> f32 {
    -((q[2][1] - q[1][1]) * v[0] + (q[0][1] - q[2][1]) * v[1] + (q[1][1] - q[0][1]) * v[2]) * inv
}

fn arranged(subs: Vec<Sub>) -> Vec<Sub> {
    if !subs.iter().any(|s| s.clear) {
        return subs;
    }
    let (mut out, mut last): (Vec<Sub>, Vec<(i32, u64)>) = (Vec::with_capacity(subs.len()), vec![]);
    for (i, s) in subs.iter().enumerate() {
        if s.clear {
            let bits = s.far.to_bits();
            let order = bits ^ if bits >> 31 == 1 { u32::MAX } else { 1 << 31 };
            last.push((-s.stage, (!order as u64) << 32 | i as u64));
        } else {
            out.push(*s);
        }
    }
    last.sort_unstable();
    out.extend(last.iter().map(|k| subs[k.1 as u32 as usize]));
    out
}

fn around(n: usize) -> Vec<V3> {
    (0..n).map(|i| {
        let y = 1.0 - (i as f32 + 0.5) / n as f32 * 2.0;
        let (a, r) = (i as f32 * 2.399_963, (1.0 - y * y).sqrt());
        [r * a.cos(), y, r * a.sin()]
    }).collect()
}

fn shades() -> &'static [u8] {
    static TABLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| (0..=16384).map(|i| srgb(roll((i as f32 / 16384.0).powi(2) * 4.0))).collect())
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Fixed,
    Extra,
    Loose,
    Moved,
}

#[derive(Clone, Copy)]
struct Sub {
    scr: [[f32; 3]; 3],
    area: f32,
    full: u32,
    from: Place,
    who: u32,
    mat: u16,
    low: f32,
    high: f32,
    clear: bool,
    stage: i32,
    far: f32,
}

fn staged(subs: &mut [Sub], eye: f32, corners: impl Fn(&Sub) -> [V3; 3]) {
    let mut levels: Vec<(u32, f32)> = vec![];
    for part in subs.iter().filter(|s| s.clear).collect::<Vec<_>>().chunk_by(|a, b| a.who == b.who) {
        let mut size = [[f32::MAX; 3], [f32::MIN; 3]];
        part.iter().flat_map(|q| corners(q)).for_each(|p| (0..3).for_each(|c| (size[0][c], size[1][c]) = (size[0][c].min(p[c]), size[1][c].max(p[c]))));
        let [x, y, z] = [0, 1, 2].map(|c| size[1][c] - size[0][c]);
        if y < 0.03 * x.min(z) && !levels.iter().any(|l| l.0 == part[0].who) {
            levels.push((part[0].who, (size[0][1] + size[1][1]) / 2.0));
        }
    }
    if levels.is_empty() {
        return;
    }
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    let stage = |y: f32| levels.iter().filter(|l| l.1 < y).count() as i32 * 2;
    let own = stage(eye);
    for q in subs.iter_mut().filter(|q| q.clear) {
        let at = levels.iter().position(|l| l.0 == q.who).map_or_else(|| stage(corners(q).iter().map(|p| p[1]).sum::<f32>() / 3.0), |k| k as i32 * 2 + 1);
        q.stage = (at - own).abs();
    }
}

struct Fixed {
    lits: Vec<Lit>,
    parts: Vec<Option<std::ops::Range<usize>>>,
    corners: Vec<V3>,
    fan: Vec<[u32; 3]>,
    spans: Vec<std::ops::Range<usize>>,
}

fn joined(lits: &[Lit], corners: &mut Vec<V3>, fan: &mut Vec<[u32; 3]>) {
    let from = corners.len();
    let mut seen = vec![u32::MAX; (lits.len() * 6).next_power_of_two()];
    let last = seen.len() - 1;
    fan.extend(lits.iter().map(|l| l.p.map(|p| {
        let bits = p.map(f32::to_bits);
        let mixed = bits.iter().fold(0u64, |h, b| (h ^ *b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(27));
        let mut at = mixed as usize & last;
        while seen[at] != u32::MAX && corners[from + seen[at] as usize].map(f32::to_bits) != bits {
            at = (at + 1) & last;
        }
        if seen[at] == u32::MAX {
            seen[at] = (corners.len() - from) as u32;
            corners.push(p);
        }
        seen[at]
    })));
}

struct Moved {
    who: usize,
    p: Vec<V3>,
    n: Vec<V3>,
    flat: bool,
    rough: bool,
    drawn: V3,
    own: Option<Mesh>,
}

enum Run {
    Fixed(std::ops::Range<usize>),
    Loose(std::ops::Range<usize>),
    Moved(usize),
}

struct Lits<'a> {
    world: &'a World,
    fixed: &'a [Lit],
    shared: Option<&'a Fixed>,
    loose: Vec<Lit>,
    moved: Vec<Moved>,
    runs: Vec<Run>,
}

impl Lits<'_> {
    fn count(&self, run: &Run) -> usize {
        match run {
            Run::Fixed(r) | Run::Loose(r) => r.len(),
            Run::Moved(k) => self.mesh(&self.moved[*k]).tri.len(),
        }
    }

    fn iter(&self) -> impl Iterator<Item = Lit> + Clone {
        self.of(|_| true).map(|f| f.whole())
    }

    #[inline(always)]
    fn at(&self, s: &Sub, extra: &[Lit], moved: &[usize]) -> Lit {
        let k = s.full as usize;
        match s.from {
            Place::Fixed => self.fixed[k],
            Place::Extra => extra[k],
            Place::Loose => self.loose[k],
            Place::Moved => {
                let v = &self.moved[moved[s.who as usize]];
                let m = self.mesh(v);
                Face { p: m.tri[k].map(|k| v.p[k as usize]), who: v.who, mat: m.tri_mat.get(k).copied().unwrap_or(0), from: From::Moved(v, m, k) }.whole()
            }
        }
    }

    fn corners(&self, s: &Sub, extra: &[Lit], moved: &[usize]) -> [V3; 3] {
        let k = s.full as usize;
        match s.from {
            Place::Fixed => self.fixed[k].p,
            Place::Extra => extra[k].p,
            Place::Loose => self.loose[k].p,
            Place::Moved => {
                let v = &self.moved[moved[s.who as usize]];
                self.mesh(v).tri[k].map(|k| v.p[k as usize])
            }
        }
    }

    fn normals(&self, s: &Sub, extra: &[Lit], moved: &[usize]) -> [V3; 3] {
        let k = s.full as usize;
        match s.from {
            Place::Fixed => self.fixed[k].n,
            Place::Extra => extra[k].n,
            Place::Loose => self.loose[k].n,
            Place::Moved => {
                let v = &self.moved[moved[s.who as usize]];
                if v.flat { [v.n[k]; 3] } else { self.mesh(v).tri[k].map(|k| v.n[k as usize]) }
            }
        }
    }

    fn places(&self) -> Vec<usize> {
        let mut all = vec![0; self.world.things.len()];
        self.moved.iter().enumerate().for_each(|(i, m)| all[m.who] = i);
        all
    }

    fn who(&self, run: &Run) -> usize {
        match run {
            Run::Fixed(r) => self.fixed[r.start].who,
            Run::Loose(r) => self.loose.get(r.start).map_or(0, |l| l.who),
            Run::Moved(k) => self.moved[*k].who,
        }
    }

    fn of(&self, want: impl Fn(usize) -> bool + Clone) -> impl Iterator<Item = Face<'_>> + Clone {
        self.runs.iter().filter(move |run| want(self.who(run))).flat_map(move |run| {
            let (all, moved) = match run {
                Run::Fixed(r) => (&self.fixed[r.clone()], None),
                Run::Loose(r) => (&self.loose[r.clone()], None),
                Run::Moved(k) => (&self.fixed[..0], Some((&self.moved[*k], self.mesh(&self.moved[*k])))),
            };
            let made = moved.into_iter().flat_map(move |(v, m)| {
                m.tri.iter().enumerate().map(move |(at, t)| {
                    let k = t.map(|k| k as usize);
                    Face { p: [v.p[k[0]], v.p[k[1]], v.p[k[2]]], who: v.who, mat: m.tri_mat.get(at).copied().unwrap_or(0), from: From::Moved(v, m, at) }
                })
            });
            all.iter().map(|l| Face { p: l.p, who: l.who, mat: l.mat, from: From::Lit(l) }).chain(made)
        })
    }

    fn mesh<'b>(&'b self, m: &'b Moved) -> &'b Mesh {
        let th = &self.world.things[m.who];
        m.own.as_ref().or(th.outer.as_ref().filter(|_| m.rough)).unwrap_or(&th.mesh)
    }
}

#[derive(Clone, Copy)]
enum From<'a> {
    Lit(&'a Lit),
    Moved(&'a Moved, &'a Mesh, usize),
}

#[derive(Clone, Copy)]
struct Face<'a> {
    p: [V3; 3],
    who: usize,
    mat: u16,
    from: From<'a>,
}

impl Face<'_> {
    #[inline(always)]
    fn n(&self) -> [V3; 3] {
        match self.from {
            From::Lit(l) => l.n,
            From::Moved(v, _, at) if v.flat => [v.n[at]; 3],
            From::Moved(v, m, at) => m.tri[at].map(|k| v.n[k as usize]),
        }
    }

    #[inline(always)]
    fn uv(&self) -> [[f32; 2]; 3] {
        match self.from {
            From::Lit(l) => l.uv,
            From::Moved(_, m, at) => m.tri[at].map(|k| m.uv.get(k as usize).copied().unwrap_or([0.0, 0.0])),
        }
    }

    #[inline(always)]
    fn whole(&self) -> Lit {
        match self.from {
            From::Lit(l) => *l,
            From::Moved(v, m, at) => {
                let d = v.drawn;
                let rest = m.tri[at].map(|k| {
                    let p = &m.pos[k as usize];
                    [p[0] * d[0], p[1] * d[1], p[2] * d[2]]
                });
                Lit { p: self.p, rest, n: self.n(), uv: self.uv(), who: self.who, mat: self.mat }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Lit {
    p: [V3; 3],
    rest: [V3; 3],
    n: [V3; 3],
    uv: [[f32; 2]; 3],
    who: usize,
    mat: u16,
}

#[derive(Clone, Copy)]
struct Spin([(f32, f32); 3]);

impl Spin {
    fn new(r: V3) -> Spin {
        Spin(r.map(|v| {
            let (s, c) = crate::exact::sin_cos(v.to_radians() as f64);
            (s as f32, c as f32)
        }))
    }

    fn turn(&self, p: V3) -> V3 {
        let [(sx, cx), (sy, cy), (sz, cz)] = self.0;
        let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
        let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
        [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy]
    }
}

fn turned(p: V3, r: V3) -> V3 {
    Spin::new(r).turn(p)
}

const SHOT_RATE: f64 = 10.0;

impl Shot {
    fn solve(&self, points: &[V3], angle: f32, height: f32, fill: f32, f: f32, aspect: f32) -> [f32; 8] {
        let [l, tp, r, b] = self.free;
        let (cx, cy, hw, hh) = ((l + r) / 2.0, (tp + b) / 2.0, (r - l) / 2.0 * fill, (b - tp) / 2.0 * fill);
        let (x0, x1) = (((cx - hw) * 2.0 - 1.0) * aspect / f, ((cx + hw) * 2.0 - 1.0) * aspect / f);
        let (y0, y1) = ((1.0 - (cy + hh) * 2.0) / f, (1.0 - (cy - hh) * 2.0) / f);
        let (right, up, fwd) = axes(angle, height);
        let span = |d: V3, lo: f32, hi: f32| {
            let (a, b) = points.iter().fold((f32::MIN, f32::MAX), |(a, b), p| (a.max(dot(*p, d) - hi * dot(*p, fwd)), b.min(dot(*p, d) - lo * dot(*p, fwd))));
            (a, b, (b - a) / (hi - lo).max(1e-4))
        };
        let (hx, hy) = (span(right, x0, x1), span(up, y0, y1));
        let front = points.iter().map(|p| dot(*p, fwd)).fold(f32::MAX, f32::min);
        let ez = hx.2.min(hy.2).min(front - 0.1);
        let ex = ((hx.0 + x1 * ez) + (hx.1 + x0 * ez)) / 2.0;
        let ey = ((hy.0 + y1 * ez) + (hy.1 + y0 * ez)) / 2.0;
        let (lo, hi) = points.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let c = mul(add(lo, hi), 0.5);
        [c[0], c[1], c[2], angle, height, dot(c, fwd) - ez, ex - dot(c, right), ey - dot(c, up)]
    }
}

impl World {
    fn ready(&mut self) {
        self.grained();
        self.liquids();
        self.fixed = Default::default();
        self.id = Number(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        self.still = self.things.iter().zip(&self.shy).enumerate().map(|(k, (th, shy))| !shy && th.live.is_none() && self.stays(th) && !self.bound(k)).collect();
    }

    fn stays(&self, th: &Thing) -> bool {
        let one = |n: &Num| matches!(n, Num::Still(_));
        self.firm(th) && one(&th.fade) && th.tint.is_none() && th.show.is_none() && th.inside.iter().map(|g| &self.groups[*g]).all(|g| one(&g.fade) && g.show.is_none())
    }

    fn firm(&self, th: &Thing) -> bool {
        let still = |v: &[Num]| v.iter().all(|n| matches!(n, Num::Still(_)));
        let one = |n: &Num| matches!(n, Num::Still(_));
        still(&th.pos)
            && still(&th.turn)
            && still(&th.scale)
            && th.size.as_ref().is_none_or(|v| still(v))
            && th.bend.as_ref().is_none_or(|b| one(&b.1))
            && th.sea.as_ref().is_none_or(|s| s.amp <= 0.0)
            && th.sway.as_ref().is_none_or(|s| matches!(s.0, Num::Still(v) if v <= 0.0))
            && (th.weave.is_none() && th.wave.is_none() && th.flame.is_none() && th.rig.is_none() && th.emit.is_none())
            && th.inside.iter().map(|g| &self.groups[*g]).all(|g| still(&g.pos) && still(&g.turn) && still(&g.scale) && !g.float)
    }

    fn fades(&self, t: f64) -> Vec<f32> {
        self.fades_by(t, &keep::Twist::default())
    }

    fn fades_by(&self, t: f64, tw: &keep::Twist) -> Vec<f32> {
        let off = |s: &Option<(f64, f64)>| s.is_some_and(|(a, b)| t < a || t >= b);
        let own: Vec<f32> = self.groups.iter().map(|g| if off(&g.show) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }).collect();
        let mut out: Vec<f32> = self.things.iter().map(|th| if off(&th.show) { 0.0 } else { th.inside.iter().fold(th.fade.at(t).clamp(0.0, 1.0), |k, g| k * own[*g]) }).collect();
        self.shyness(t, tw).into_iter().for_each(|(k, v)| out[k] *= v);
        self.gone.iter().chain(&tw.gone).for_each(|k| out[*k] = 0.0);
        self.veils(t, &mut out);
        out
    }

    fn group(&self, g: usize, t: f64) -> [V3; 3] {
        let g = &self.groups[g];
        let [mut pos, mut turn, sc]: [V3; 3] = [&g.pos, &g.turn, &g.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)));
        if let Some((th, sea)) = g.float.then(|| self.things.iter().find_map(|h| h.sea.as_ref().map(|s| (h, s)))).flatten() {
            let at: V3 = [0, 1, 2].map(|i| th.pos[i].at(t));
            let e = (sea.long * 0.1).max(0.1);
            let rise = |dx: f32, dz: f32| sea.rise(pos[0] - at[0] + dx, pos[2] - at[2] + dz, t as f32);
            let (l, r, b, f) = (rise(-e, 0.0), rise(e, 0.0), rise(0.0, -e), rise(0.0, e));
            let (gx, gz) = ((r - l) / (2.0 * e), (f - b) / (2.0 * e));
            let (s, c) = turn[1].to_radians().sin_cos();
            turn[2] += (gx * c - gz * s).atan().to_degrees();
            turn[0] -= (gx * s + gz * c).atan().to_degrees();
            pos[1] += at[1] + (l + r + b + f) / 4.0;
        }
        [pos, turn, sc]
    }

    fn placed(&self, t: f64, fades: &[f32]) -> Lits<'_> {
        if self.busy() {
            return self.worn(t, false, None, false);
        }
        let fixed = self.fixed.get_or_init(|| {
            let firm: Vec<bool> = self.things.iter().map(|th| self.firm(th)).collect();
            let lits = self.moved(t, self.alone(t, false, &|who| firm[who], None));
            let (mut corners, mut fan, mut spans) = (vec![], Vec::with_capacity(lits.len()), vec![0..0; firm.len()]);
            let mut parts: Vec<Option<std::ops::Range<usize>>> = firm.iter().map(|f| f.then_some(0..0)).collect();
            let mut from = 0;
            for run in lits.chunk_by(|a, b| a.who == b.who) {
                parts[run[0].who] = Some(from..from + run.len());
                from += run.len();
                let start = corners.len();
                joined(run, &mut corners, &mut fan);
                spans[run[0].who] = start..corners.len();
            }
            Fixed { lits, parts, corners, fan, spans }
        });
        self.laid(t, false, Some(fixed), &|who| fades[who] > 0.0)
    }

    fn laid<'a>(&'a self, t: f64, rough: bool, fixed: Option<&'a Fixed>, want: &dyn Fn(usize) -> bool) -> Lits<'a> {
        let part = |who: usize| fixed.and_then(|f| f.parts[who].as_ref());
        let mut moved = vec![];
        let loose = self.moved(t, self.alone(t, rough, &|who| want(who) && part(who).is_none(), Some(&mut moved)));
        let (mut runs, mut at, mut next) = (vec![], 0, 0);
        for who in 0..self.things.len() {
            match part(who) {
                Some(r) if want(who) && !r.is_empty() => runs.push(Run::Fixed(r.clone())),
                Some(_) => {}
                None if moved.get(next).is_some_and(|m| m.who == who) => {
                    runs.push(Run::Moved(next));
                    next += 1;
                }
                None => {
                    let from = at;
                    at += loose[from..].iter().take_while(|l| l.who == who).count();
                    runs.push(Run::Loose(from..at));
                }
            }
        }
        Lits { world: self, fixed: fixed.map_or(&[], |f| &f.lits), shared: fixed, loose, moved, runs }
    }

    #[cfg(test)]
    fn set(&self, t: f64, rough: bool) -> Lits<'_> {
        self.set_of(t, rough, None)
    }

    fn set_of(&self, t: f64, rough: bool, pick: Option<&[bool]>) -> Lits<'_> {
        self.any_of(t, rough, pick, false)
    }

    fn any_of(&self, t: f64, rough: bool, pick: Option<&[bool]>, faded: bool) -> Lits<'_> {
        let fades = self.fades(t);
        if self.busy() {
            return self.worn(t, rough, pick, faded);
        }
        self.laid(t, rough, None, &|who| (faded || fades[who] > 0.0) && pick.is_none_or(|p| p[who]))
    }

    fn busy(&self) -> bool {
        !self.morphs.is_empty() || !self.coats.is_empty() || self.carry.read().is_ok_and(|c| !c.is_empty())
    }

    fn bound(&self, who: usize) -> bool {
        self.joins.iter().any(|j| j.who.contains(&who)) || self.heirs.iter().any(|h| h.0 == who || h.1 == who)
    }

    fn worn(&self, t: f64, rough: bool, pick: Option<&[bool]>, faded: bool) -> Lits<'_> {
        let own = self.worn_by(t, pick);
        let mut loose = self.moved(t, self.bare(t, rough, own.as_deref().or(pick), faded));
        self.morphed(t, rough, pick, &mut loose);
        self.carried(t, &mut loose);
        self.coated(t, &mut loose);
        let mut at = 0;
        let runs = loose.chunk_by(|a, b| a.who == b.who).map(|r| { at += r.len(); Run::Loose(at - r.len()..at) }).collect();
        Lits { world: self, fixed: &[], shared: None, loose, moved: vec![], runs }
    }

    fn bare(&self, t: f64, rough: bool, pick: Option<&[bool]>, faded: bool) -> Vec<Lit> {
        let fades = self.fades(t);
        self.alone(t, rough, &|who| (faded || fades[who] > 0.0) && pick.is_none_or(|p| p[who]), None)
    }

    fn moved(&self, t: f64, mut out: Vec<Lit>) -> Vec<Lit> {
        if out.is_empty() {
            return out;
        }
        let at = self.poses(t);
        out.iter_mut().for_each(|lit| self.carry(lit.who, &at, &mut lit.p, &mut lit.n));
        out
    }

    fn poses(&self, t: f64) -> Vec<([V3; 3], Spin)> {
        (0..self.groups.len()).map(|g| self.group(g, t)).map(|p| (p, Spin::new(p[1]))).collect()
    }

    fn carry(&self, who: usize, at: &[([V3; 3], Spin)], p: &mut [V3], n: &mut [V3]) {
        let inside = &self.things[who].inside;
        let placed = inside.iter().any(|k| self.groups[*k].scenery);
        for g in inside {
            let ([pos, _, sc], spin) = at[*g];
            p.iter_mut().for_each(|v| *v = add(spin.turn([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]]), pos));
            let inv = sc.map(|v| over(if placed { v.abs() } else { v }));
            n.iter_mut().for_each(|v| *v = norm(spin.turn([v[0] * inv[0], v[1] * inv[1], v[2] * inv[2]])));
        }
    }

    fn weight(&self) -> usize {
        let mut seen = std::collections::HashSet::new();
        self.things.iter().map(|th| {
            let mut mesh = |m: &Mesh| m.pos.len() * 32 + m.tri.len() * 14 + m.mats.iter().filter_map(|m| m.texture.as_ref()).filter(|x| seen.insert(std::sync::Arc::as_ptr(x))).map(|x| x.px.weight() + x.a.as_ref().map_or(0, |a| a.len())).sum::<usize>();
            mesh(&th.mesh) * (1 + th.rig.is_some() as usize) + if self.firm(th) { th.mesh.tri.len() * (std::mem::size_of::<Lit>() + 24) } else { 0 } + th.outer.as_ref().map_or(0, mesh) + 1000
        }).sum()
    }

    fn alone(&self, t: f64, rough: bool, want: &dyn Fn(usize) -> bool, mut apart: Option<&mut Vec<Moved>>) -> Vec<Lit> {
        let at = if apart.is_some() { self.poses(t) } else { vec![] };
        let mut out = Vec::with_capacity(if apart.is_some() { 0 } else { self.things.iter().enumerate().filter(|x| x.1.emit.is_none() && want(x.0)).map(|x| x.1.outer.as_ref().filter(|_| rough).unwrap_or(&x.1.mesh).tri.len()).sum() });
        for (who, th) in self.things.iter().enumerate() {
            if !want(who) {
                continue;
            }
            let pos: V3 = [0, 1, 2].map(|i| th.pos[i].at(t));
            let turn: V3 = [0, 1, 2].map(|i| th.turn[i].at(t));
            let size: V3 = [0, 1, 2].map(|i| th.size.as_ref().map_or(1.0, |s| s[i].at(t)));
            let fresh = th.remake.as_ref().filter(|_| !rough).and_then(|(kind, n, round)| if kind == "pill" { Some(grain::pill(size.map(|v| v.max(1e-4)), *n)) } else { shape(kind, size.map(|v| v.max(1e-4)), *n, 0.3, *round, 360.0).ok() });
            let curled = th.bend.as_ref().map(|(size, bend)| leaf(*size, bend.at(t)));
            let sc: V3 = [0, 1, 2].map(|i| th.scale[i].at(t) * if fresh.is_some() { 1.0 } else { size[i] });
            let drawn: V3 = if th.surface.is_none() || fresh.is_some() || curled.is_some() { [1.0; 3] } else { size };
            let m = fresh.as_ref().or(curled.as_ref()).or(th.outer.as_ref().filter(|_| rough)).unwrap_or(&th.mesh);
            if let Some(em) = &th.emit {
                let aside = self.aside(who, t);
                let when = t;
                let t = t as f32;
                let steps = m.mats.len() as f32;
                let mist = em.grow > 1.2 && em.gravity == 0.0 && em.alpha < 0.75 && steps > 8.0 && th.shine.unwrap_or(0.0) <= 0.3;
                let body = em.size * (1.0 + em.grow) * 0.5;
                let more = if mist { (dot(em.vel, em.vel).sqrt() / em.rate / (body * 0.3)).ceil().clamp(1.0, 5.0) } else { 1.0 };
                let rate = em.rate * more;
                let thin = if mist { 1.0 - (1.0 - em.alpha).powf(2.0 / more) } else { em.alpha };
                let list = em.live.as_ref().map(|l| &l.born);
                let (first, last) = list.map_or((((t - em.life) * rate).floor().max(0.0) as u32, (t * rate).floor().max(0.0) as u32 + 1), |b| [t - em.life, t].map(|t| b.partition_point(|x| *x <= t) as u32 * more as u32).into());
                for i in first..last {
                    let born = match list {
                        Some(b) => {
                            let (k, part) = ((i / more as u32) as usize, (i % more as u32) as f32 / more);
                            b[k] + (b.get(k + 1).map_or(1.0 / em.rate, |n| n - b[k])).min(4.0 / em.rate) * part
                        }
                        None => i as f32 / rate,
                    };
                    let (vel, spread, wide) = em.live.as_ref().map_or((em.vel, em.spread, em.size), |l| {
                        let t = born as f64;
                        ([0, 1, 2].map(|c| l.vel[c].at(t)), l.spread.at(t).max(0.0), l.size.at(t).max(0.0))
                    });
                    let age = t - born;
                    if age < 0.0 || age >= em.life {
                        continue;
                    }
                    let k = age / em.life;
                    let s = em.seed;
                    let jit = [rnd(i, s * 3 + 1), rnd(i, s * 3 + 2), rnd(i, s * 3 + 3)];
                    let loose = if mist { 0.45 } else { 1.0 };
                    let v = [0, 1, 2].map(|c| vel[c] + jit[c] * spread * loose);
                    let start = [0, 1, 2].map(|c| pos[c] + jit[(c + 1) % 3] * spread * 0.15);
                    let at = [start[0] + v[0] * age, start[1] + v[1] * age - 0.5 * em.gravity * age * age, start[2] + v[2] * age];
                    let at = if mist {
                        let far = (body * 1.1 + spread * em.life * 0.25) * k;
                        let curl = |c: f32| noise([born * 1.5, k * 1.7, s as f32 * 3.1 + c]) * far;
                        add(at, [curl(0.0), curl(20.0) * 0.4, curl(40.0)])
                    } else {
                        at
                    };
                    let r = if mist { 1.5 } else { 1.0 } * wide * (1.0 + (em.grow - 1.0) * k) * (1.0 + 0.3 * rnd(i, s + 7)) * sc[0];
                    let a = thin * (k / 0.12).min(1.0) * (1.0 - k).powf(if mist { 1.3 } else { 0.8 });
                    let a = aside.as_ref().map_or(a, |v| a * self.spare(who, when, at, r, v));
                    let level = ((a * steps).round() as i32).clamp(0, steps as i32);
                    if level == 0 || r <= 0.0 {
                        continue;
                    }
                    for tri in &m.tri {
                        let idx = tri.map(|q| q as usize);
                        let pp = idx.map(|q| add(mul(m.pos[q], r), at));
                        let nn = idx.map(|q| m.nor[q]);
                        let rest = if mist { pp.map(|p| mul(sub(p, mul(em.vel, t * 0.85)), 0.8 / body)) } else { pp };
                        out.push(Lit { p: pp, rest, n: nn, uv: [[mist as u32 as f32, 0.0]; 3], who, mat: (level - 1) as u16 });
                    }
                }
                continue;
            }
            let clock = |x: f64| match &th.speed {
                Num::Still(v) => x * *v as f64,
                live => {
                    let n = (x * 120.0).ceil().max(1.0) as usize;
                    let dt = x / n as f64;
                    (0..n).map(|i| live.at((i as f64 + 0.5) * dt) as f64 * dt).sum()
                }
            };
            let posed = th.rig.as_ref().map(|r| r.pose(t, &clock));
            let bent: Option<(Vec<V3>, Vec<V3>)> = if let Some(w) = th.weave.as_ref().filter(|w| w.spun.is_some()) {
                let made = w.mesh(&w.at(t));
                Some((made.pos, made.nor))
            } else if let Some((amp, wide, wind)) = &th.wave {
                let (amp, wide, wind) = (amp.at(t), *wide, *wind);
                let tt = t as f32 * 6.0 * wind;
                let z = |x: f32, y: f32| amp * (x / wide).powf(0.8) * ((x / wide * 7.5 - tt + y * 0.6 / wide).sin() + 0.35 * (x / wide * 13.0 - tt * 1.6).sin());
                Some(m.pos.iter().map(|p| {
                    let e = wide * 0.01;
                    let (gx, gy) = ((z(p[0] + e, p[1]) - z((p[0] - e).max(0.0), p[1])) / (2.0 * e), (z(p[0], p[1] + e) - z(p[0], p[1] - e)) / (2.0 * e));
                    ([p[0], p[1], z(p[0], p[1])], norm([-gx, -gy, 1.0]))
                }).unzip())
            } else if let Some(sea) = th.sea.as_ref().filter(|s| s.amp > 0.0) {
                let tt = t as f32;
                let e = sea.long * 0.02;
                Some(m.pos.iter().map(|p| {
                    let h = |dx: f32, dz: f32| sea.rise(p[0] + dx, p[2] + dz, tt);
                    let (gx, gz) = ((h(e, 0.0) - h(-e, 0.0)) / (2.0 * e), (h(0.0, e) - h(0.0, -e)) / (2.0 * e));
                    ([p[0], h(0.0, 0.0), p[2] + sea.wash(p[0], p[2], tt)], norm([-gx, 1.0, -gz]))
                }).unzip())
            } else if let Some((much, top)) = &th.sway {
                let (tt, much) = (t as f32, much.at(t));
                (much > 0.0).then(|| (m.pos.iter().map(|p| {
                    let k = (p[1].abs() / top).powi(2) * much;
                    let gust = (tt * 1.5 + p[0] * 0.7 + p[2] * 0.4).sin() * 0.6 + (tt * 3.7 + p[0] * 2.9 - p[2] * 2.3).sin() * 0.25;
                    [p[0] + k * (0.25 + gust), p[1], p[2] + k * 0.4 * (tt * 2.1 + p[2] * 1.7 + p[0]).sin()]
                }).collect(), m.nor.clone()))
            } else if let Some(seed) = th.flame {
                let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max).max(1e-4);
                let (tt, s) = (t as f32, seed as f32 * 5.3);
                let tall = 1.0 + 0.14 * noise([tt * 8.0, s, 0.0]);
                Some((m.pos.iter().map(|p| {
                    let k = p[1] / top;
                    let sway = |a: f32| top * 0.17 * k * k * noise([k * 1.6 - tt * 3.4, s, a]);
                    [p[0] * (1.0 + 0.12 * noise([k * 3.0 - tt * 6.0, s, 5.0])) + sway(1.0), p[1] * tall, p[2] + sway(2.0)]
                }).collect(), m.nor.clone()))
            } else {
                None
            };
            let (bp, bn) = bent.as_ref().or(posed.as_ref()).map_or((&m.pos, &m.nor), |x| (&x.0, &x.1));
            let spin = Spin::new(turn);
            let mut p: Vec<V3> = bp.iter().map(|v| add(spin.turn([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]]), pos)).collect();
            let inv = sc.map(over);
            let plain = PLAIN.get() && apart.is_some();
            let mut n: Vec<V3> = bn.iter().take(if plain { 0 } else { bn.len() }).map(|v| norm(spin.turn([v[0] * inv[0], v[1] * inv[1], v[2] * inv[2]]))).collect();
            if let Some(list) = &mut apart
                && m.tri.iter().flatten().all(|k| (*k as usize) < p.len() && (th.flat || plain || (*k as usize) < n.len()))
            {
                if th.flat && !plain {
                    n = m.tri.iter().map(|i| norm(cross(sub(p[i[1] as usize], p[i[0] as usize]), sub(p[i[2] as usize], p[i[0] as usize])))).collect();
                }
                self.carry(who, &at, &mut p, &mut n);
                list.push(Moved { who, p, n, flat: th.flat, rough, drawn, own: fresh.or(curled) });
                continue;
            }
            for (ti, tri) in m.tri.iter().enumerate() {
                let i = tri.map(|k| k as usize);
                if i.iter().any(|k| *k >= p.len()) {
                    continue;
                }
                let pp = i.map(|k| p[k]);
                let nn = if th.flat { [norm(cross(sub(pp[1], pp[0]), sub(pp[2], pp[0]))); 3] } else { i.map(|k| n[k]) };
                out.push(Lit { p: pp, rest: i.map(|k| [0, 1, 2].map(|c| m.pos[k][c] * drawn[c])), n: nn, uv: i.map(|k| m.uv.get(k).copied().unwrap_or([0.0, 0.0])), who, mat: m.tri_mat.get(ti).copied().unwrap_or(0) });
            }
        }
        out
    }

    fn air(&self, t: f64) -> (Air, Option<(Air, Air, f32)>) {
        let mut now = self.air.at(t);
        for (at, over, next) in &self.moods {
            if t >= at + over {
                now = next.at(t);
            } else if t > *at {
                let k = ((t - at) / over) as f32;
                let k = k * k * (3.0 - 2.0 * k);
                let next = next.at(t);
                return (now.mix(&next, k), Some((now, next, k)));
            }
        }
        (now, None)
    }

    pub fn frame(&self, t: f64, w: usize, h: usize) -> Vec<u8> {
        self.steamed(t, w, h, false)
    }

    pub fn sketch(&self, t: f64, w: usize, h: usize) -> Vec<u8> {
        self.steamed(t, w, h, true)
    }

    fn pond(&self, t: f64, w: usize, h: usize, rough: bool, eye: V3, shadow: &Option<std::sync::Arc<ShadowMap>>, nook: &Option<std::sync::Arc<Nook>>, tris: &Lits, fades: &[f32], skins: &[Option<Mat>], lamps: &[Bulb]) -> Option<Pond> {
        let many = self.things.len();
        if self.things.iter().any(|th| th.mirror) || self.things.iter().all(|th| th.pool == 0) {
            return None;
        }
        let mut own = vec![(f32::MIN, 0.0f32); many];
        for l in tris.of(|who| self.things[who].pool > 0 && fades[who] > 0.02) {
            if l.n()[0][1] > 0.9 || self.things[l.who].sea.is_some() {
                let geo = cross(sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
                let o = &mut own[l.who];
                *o = (o.0.max(l.p[0][1]).max(l.p[1][1]).max(l.p[2][1]), o.1 + geo[1].abs());
            }
        }
        for (th, o) in self.things.iter().zip(&mut own) {
            if let Some(s) = th.sea.as_ref().filter(|s| s.amp > 0.0 && o.1 > 0.0) {
                o.0 = th.pos[1].at(t) + s.amp * 0.5;
            }
        }
        let best = (0..many).filter(|k| own[*k].1 > 0.0 && eye[1] > own[*k].0 + 0.01).min_by(|a, b| self.things[*a].pool.cmp(&self.things[*b].pool).then(own[*b].1.total_cmp(&own[*a].1)))?;
        let y = own[best].0;
        let on: Vec<bool> = own.iter().map(|o| o.1 > 0.0 && (o.0 - y).abs() < 0.08).collect();
        let floor = self.things[best].pool == 3;
        let part = if floor { 4 } else { 2 };
        let (pw, ph) = ((w / part).max(8), (h / part).max(8));
        let far = std::sync::Mutex::new(vec![]);
        let mut px = self.paint(t, pw, ph, rough, Some(Under { y, tris, fades, skins, shadow, nook, lamps, far: floor.then_some(&far) }), None);
        if floor {
            let shine = self.things[best].shine.unwrap_or(0.0).max(self.things[best].wet * 0.8);
            let sigma = 0.6 + (1.0 - shine) * ph as f32 * 0.035;
            let rgb: Vec<[f32; 3]> = px.chunks_exact(4).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
            let part: Vec<[f32; 3]> = px.chunks_exact(4).map(|p| [p[3] as f32, 255.0, 0.0]).collect();
            let fine = sigma.min(0.9);
            let (clear, whole) = (blurred(&rgb, pw, ph, fine), blurred(&part, pw, ph, fine));
            let (soft, part) = (blurred(&rgb, pw, ph, sigma), blurred(&part, pw, ph, sigma));
            let v = self.view(t, pw, ph);
            let (low, down) = (y - v.eye[1], [v.fwd[0], -v.fwd[1], v.fwd[2]]);
            let tall = cross(v.right, down)[1];
            let far = far.into_inner().unwrap();
            for (i, p) in px.chunks_exact_mut(4).enumerate() {
                let near = far.get(i).copied().unwrap_or(0.0);
                let over = [(2.0 * ((i % pw) as f32 + 0.5) / pw as f32 - 1.0) * v.aspect / v.f, (1.0 - 2.0 * ((i / pw) as f32 + 0.5) / ph as f32) / v.f];
                let high = if near > 1e-6 { low + (down[1] + v.right[1] * over[0] + tall * over[1]) / near } else { 9.0 };
                let k = smooth(0.0, 0.8, high);
                let mix = |a: f32, b: f32| a + (b - a) * k;
                let (a, full) = (mix(whole[i][0], part[i][0]), mix(whole[i][1], part[i][1]));
                (0..3).for_each(|c| p[c] = (mix(clear[i][c], soft[i][c]) * 255.0 / a.max(1.0) + 0.5).min(255.0) as u8);
                p[3] = (a * 255.0 / full.max(1.0) + 0.5).min(255.0) as u8;
            }
        }
        let table: Vec<f32> = (0..256).map(|v| unroll(lin(v as f32 / 255.0))).collect();
        let lit = px.chunks_exact(4).map(|p| [table[p[0] as usize], table[p[1] as usize], table[p[2] as usize], p[3] as f32 / 255.0]).collect();
        Some(Pond { w: pw, h: ph, px, lit, on })
    }

    fn paint(&self, t: f64, w: usize, h: usize, rough: bool, under: Option<Under>, near_out: Option<&std::sync::Mutex<Vec<f32>>>) -> Vec<u8> {
        #[cfg(test)]
        chip::BY.set(if rough { "the processor, as a sketch" } else { "the processor" });
        let ss = if rough || under.is_some() { 1 } else { self.aa };
        let (bw, bh) = (w * ss, h * ss);
        let _turn = (!rough && chip::on()).then(chip::Turn::take);
        let (tris_own, fades_own);
        let (tris, fades): (&Lits, &[f32]) = match &under {
            Some(u) => (u.tris, u.fades),
            None => {
                fades_own = self.fades(t);
                tris_own = self.placed(t, &fades_own);
                (&tris_own, &fades_own)
            }
        };
        let tints: Vec<Option<(V3, usize)>> = self.things.iter().map(|th| {
            th.tint.as_ref().map(|(a, b, k, keep)| {
                let k = k.at(t).clamp(0.0, 1.0);
                ([0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k), *keep)
            })
        }).collect();
        let mut view = self.view(t, bw, bh);
        if let Some(Under { y, .. }) = &under {
            view.eye[1] = 2.0 * y - view.eye[1];
            view.fwd[1] = -view.fwd[1];
            view.up = cross(view.right, view.fwd);
        }
        let View { eye, focus: look, fwd, right, up, f, aspect } = view;
        let skins_own: Vec<Option<Mat>>;
        let skins: &[Option<Mat>] = if let Some(u) = &under { u.skins } else {
            skins_own = self.things.iter().zip(fades).map(|(th, fade)| th.live.as_ref().filter(|_| *fade > 0.0).map(|l| th.worn(l, t))).collect();
            &skins_own
        };
        let mat_of = |who: usize, m: u16| {
            let ms = &self.things[who].mesh.mats;
            let i = (m as usize).min(ms.len() - 1);
            skins[who].as_ref().filter(|_| i == 0).unwrap_or(&ms[i])
        };
        let (air, sides) = self.air(t);
        let flat = air.back.map(|c| c.map(unroll));
        let back_dir = |d: V3| -> Option<V3> {
            let Some((from, to, k)) = sides.filter(|_| air.zenith.is_some()) else { return if air.zenith.is_none() { flat } else { air.toward(d) } };
            let [a, b] = [&from, &to].map(|s| s.toward(d).map(|c| if s.zenith.is_none() { c.map(unroll) } else { c }));
            a.zip(b).map(|(a, b)| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k)).or(a).or(b)
        };
        let lens_of_stars = Lens { fwd, right, up, f, dot: 1.6 / bh as f32 };
        let back_at = |gx: f32, gy: f32| -> Option<V3> {
            if air.zenith.is_none() && air.stars <= 0.0 {
                return flat;
            }
            let nx = gx / bw as f32 * 2.0 - 1.0;
            let ny = 1.0 - gy / bh as f32 * 2.0;
            let d = add(fwd, add(mul(right, nx * aspect / f), mul(up, ny / f)));
            let sky = back_dir(d);
            if air.stars <= 0.0 {
                return sky;
            }
            if air.zenith.is_none() {
                let shown = far_stars(d, [nx * aspect, ny], air.stars, &lens_of_stars);
                return sky.map(|c| [0, 1, 2].map(|i| c[i] + (1.0 - c[i]).max(0.0) * shown[i].min(1.0)));
            }
            let shown = star(d, air.stars.max(1.0), t) * air.stars.min(1.0);
            sky.map(|c| c.map(|x| x + (1.0 - x).max(0.0) * shown))
        };
        let back_px = |gx: usize, gy: usize| back_at(gx as f32 + 0.5, gy as f32 + 0.5);
        let casts = |who: usize| self.things[who].shadow && self.things[who].emit.is_none() && fades[who] >= 0.5 && !self.things[who].ground;
        let dense = |t: &Face| {
            let m = mat_of(t.who, t.mat);
            let clear = m.texture.as_ref().filter(|x| x.a.is_some() && (m.blend || self.things[t.who].closed));
            !m.glow && !(m.blend && m.alpha < 0.5) && clear.is_none_or(|x| {
                let uv = t.uv();
                x.alpha([0, 1].map(|c| (uv[0][c] + uv[1][c] + uv[2][c]) / 3.0)) >= 0.5
            })
        };
        let casters = tris.of(casts).filter(dense);
        let faced = |t: &Face| {
            let th = &self.things[t.who];
            !(th.closed || th.slab) || {
                let geo = cross(sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
                let n = t.n();
                dot(geo, add(n[0], add(n[1], n[2]))).signum() * dot(geo, air.sun) * if th.slab { -1.0 } else { 1.0 } >= 0.0
            }
        };
        let half = |still: bool| tris.of(move |who| casts(who) && self.still[who] == still).filter(dense).filter(faced);
        let floor = self.below(t, fades, skins);
        let mut firsts = Vec::with_capacity(self.things.len());
        let mut lent: Vec<(f32, Option<V3>)> = vec![];
        for (who, th) in self.things.iter().enumerate() {
            firsts.push(lent.len());
            lent.extend((0..th.mesh.mats.len()).map(|i| {
                let m = mat_of(who, i as u16);
                (if m.glow { -1.0 } else { fades[who] * if m.blend { m.alpha * 0.5 } else { 1.0 } }, m.texture.is_none().then_some(m.color))
            }));
        }
        let (firsts, lent) = (&firsts, &lent);
        let around = |still: bool| {
            tris.of(move |who| !rough && self.things[who].shadow && self.things[who].emit.is_none() && !self.things[who].ground && fades[who] > 0.02 && self.still[who] == still).filter_map(|t| {
                let (k, _) = lent[firsts[t.who] + (t.mat as usize).min(self.things[t.who].mesh.mats.len() - 1)];
                (k >= 0.0).then_some((t, k))
            })
        };
        let shadow_own;
        let shadow = match &under {
            Some(u) => u.shadow,
            None => {
                shadow_own = if self.shadows && casters.clone().next().is_some() { Some(ShadowMap::new(self.id.0, half(true), half(false), air.sun, air.soft)) } else { None };
                &shadow_own
            }
        };
        let nook_own;
        let nook = if let Some(u) = &under { u.nook } else {
            nook_own = Nook::new(
            self.id.0,
            around(true),
            around(false),
            |t| {
                if let (_, Some(c)) = lent[firsts[t.who] + (t.mat as usize).min(self.things[t.who].mesh.mats.len() - 1)] {
                    return c;
                }
                let m = mat_of(t.who, t.mat);
                m.texture.as_ref().map_or(m.color, |x| {
                    let uv = t.uv();
                    x.at([0, 1].map(|c| (uv[0][c] + uv[1][c] + uv[2][c]) / 3.0))
                })
            },
            self.cell,
            look,
            floor.as_ref().map(|f| f.y).or(self.floor),
        );
            &nook_own
        };
        let lamps_own: Vec<Bulb> = if under.is_some() { vec![] } else { self
            .lamps
            .iter()
            .enumerate()
            .filter(|(k, _)| !lamps::OFF.with_borrow(|o| o.contains(k)))
            .map(|(_, l)| l)
            .filter(|l| l.show.is_none_or(|(a, b)| t >= a && t < b))
            .filter_map(|l| {
                let mut p: V3 = [0, 1, 2].map(|i| l.pos[i].at(t));
                let mut to = l.cone.as_ref().map(|c| -> V3 { [0, 1, 2].map(|i| c.0[i].at(t)) });
                let mut power = l.power.at(t).max(0.0) * l.grow.at(t).clamp(0.0, 1.5);
                if let Some(s) = l.flame {
                    power *= 1.0 + 0.16 * noise([t as f32 * 9.0, s as f32 * 3.7, 0.0]);
                }
                for g in &l.inside {
                    let [pos, turn, sc] = self.group(*g, t);
                    let g = &self.groups[*g];
                    let place = |p: V3| add(turned([p[0] * sc[0], p[1] * sc[1], p[2] * sc[2]], turn), pos);
                    p = place(p);
                    to = to.map(place);
                    power *= if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) };
                }
                if power <= 0.0 {
                    return None;
                }
                let reach = l.reach.at(t).max(0.01);
                let aim = l.cone.as_ref().zip(to).map(|((_, cone, beam), to)| {
                    let half = (cone.at(t) / 2.0).clamp(1.0, 80.0).to_radians();
                    (norm(sub(to, p)), half.cos(), (half * 0.72).cos(), beam.at(t).max(0.0))
                });
                let shade = aim.filter(|_| self.shadows).map(|a| ConeShadow::new(casters.clone(), p, a.0, a.1.acos(), reach));
                let color = l.tint.and_then(|k| tints[k]).map_or(l.color, |x| x.0);
                Some(Bulb { p, c: mul(color, power), reach, aim, shade })
            })
            .collect() };
        let pond = if under.is_none() { self.pond(t, w, h, rough, eye, shadow, nook, tris, fades, skins, &lamps_own) } else { None };
        let soil = floor.as_ref().map(|f| {
            let up = air.sun[1].max(0.0);
            [0, 1, 2].map(|c| f.color[c] * (air.sky[c] * 0.42 + air.sunlight[c] * up * 0.95))
        });
        let bright = {
            let b = air.back.unwrap_or(air.sky);
            0.2126 * b[0] + 0.7152 * b[1] + 0.0722 * b[2]
        };
        let bands = 27.0 * self.cell;
        let rig = Rig::new(&air);
        let fill = norm([-fwd[0] - air.sun[0] * 0.5, 0.25, -fwd[2] - air.sun[2] * 0.5]);
        let lens = if rough || under.is_some() { None } else { self.focused(t, eye, look, fwd, h) };
        let near = 0.05f32;
        let mut subs: Vec<Sub> = Vec::with_capacity(tris.runs.iter().map(|r| tris.count(r)).sum::<usize>() / 2);
        let lean = !rough && chip::on() && self.things.iter().all(|th| chip::draws(th.glass.is_some(), th.live.is_some()));
        let mut extra: Vec<Lit> = Vec::with_capacity(if lean { 64 } else { tris.runs.iter().filter(|r| !matches!(r, Run::Fixed(_))).map(|r| tris.count(r)).sum::<usize>() / 2 });
        let screen = |c: V3| [(c[0] * f / aspect / c[2] + 1.0) * 0.5 * bw as f32, (1.0 - c[1] * f / c[2]) * 0.5 * bh as f32, c[2]];
        let (edge, side) = (1.0 / f, aspect / f);
        let mut keep = |scr: [V3; 3], full: usize, from: Place, tri: &Face, clear: bool| {
            let area = (scr[1][0] - scr[0][0]) * (scr[2][1] - scr[0][1]) - (scr[2][0] - scr[0][0]) * (scr[1][1] - scr[0][1]);
            if area.abs() >= 1e-9 {
                let scr = if clear { scr.map(|s| [s[0], s[1], s[2] / 1.00003]) } else { scr };
                let low = scr.iter().map(|s| s[1]).fold(f32::MAX, f32::min);
                let high = scr.iter().map(|s| s[1]).fold(f32::MIN, f32::max);
                let left = scr.iter().map(|s| s[0]).fold(f32::MAX, f32::min);
                let wide = scr.iter().map(|s| s[0]).fold(f32::MIN, f32::max);
                if between(left, wide) || between(low, high) {
                    return;
                }
                subs.push(Sub { scr, area, full: full as u32, from, who: tri.who as u32, mat: tri.mat, low, high, clear, stage: 0, far: scr[0][2] + scr[1][2] + scr[2][2] });
            }
        };
        let seen = |p: V3| {
            let d = sub(p, eye);
            [dot(d, right), dot(d, up), dot(d, fwd)]
        };
        let codes = |c: V3| (c[2] < near) as u8 | ((c[0] > c[2] * side) as u8) << 1 | ((-c[0] > c[2] * side) as u8) << 2 | ((c[1] > c[2] * edge) as u8) << 3 | ((-c[1] > c[2] * edge) as u8) << 4;
        let mut spots: Vec<(V3, V3, u8)> = vec![];
        let unseen = |common: u8, some: u8| common & 1 != 0 || some & 1 == 0 && common != 0;
        let mut one = |place: Place, at: usize, tri: Face, spots: [(V3, V3, u8); 3]| {
            if let Some(u) = &under {
                let y = u.y;
                let th = &self.things[tri.who];
                if th.ground || th.pool > 0 || th.emit.is_some() || tri.p.iter().all(|p| p[1] < y + 1e-3) {
                    return;
                }
            }
            let (common, some) = (spots[0].2 & spots[1].2 & spots[2].2, spots[0].2 | spots[1].2 | spots[2].2);
            if unseen(common, some) {
                return;
            }
            let away = |n: [V3; 3]| dot(add(n[0], add(n[1], n[2])), sub(eye, tri.p[0])) < 0.0;
            if self.things[tri.who].emit.is_some() && tri.uv()[0][0] > 0.5 && away(tri.n()) {
                return;
            }
            if self.things[tri.who].oneside && dot(tri.n()[0], sub(eye, tri.p[0])) < 0.0 {
                return;
            }
            let clear = mat_of(tri.who, tri.mat).blend || fades[tri.who] < 1.0;
            if some & 1 == 0 {
                if self.things[tri.who].closed && !clear {
                    let geo = cross(sub(tri.p[1], tri.p[0]), sub(tri.p[2], tri.p[0]));
                    let n = tri.n();
                    let out = dot(geo, add(n[0], add(n[1], n[2]))).signum();
                    if out * dot(geo, sub(eye, tri.p[0])) < 0.0 {
                        return;
                    }
                }
                if place == Place::Fixed || lean {
                    keep(spots.map(|s| s.1), at, place, &tri, clear);
                } else {
                    keep(spots.map(|s| s.1), extra.len(), Place::Extra, &tri, clear);
                    extra.push(tri.whole());
                }
                return;
            }
            let poly = clip_near(&spots.map(|s| s.0), &tri.whole(), near);
            for k in 1..poly.len().saturating_sub(1) {
                let c = [&poly[0], &poly[k], &poly[k + 1]];
                keep(c.map(|c| screen(c.0)), extra.len(), Place::Extra, &tri, clear);
                extra.push(Lit { p: c.map(|c| c.1), n: c.map(|c| c.2), uv: c.map(|c| c.3), rest: c.map(|c| c.4), who: tri.who, mat: tri.mat });
            }
        };
        let spot = |p: V3| {
            let c = seen(p);
            (c, screen(c), codes(c))
        };
        for run in &tris.runs {
            match run {
                Run::Fixed(r) => {
                    let Some(f) = tris.shared else { continue };
                    spots.clear();
                    spots.extend(f.corners[f.spans[f.lits[r.start].who].clone()].iter().map(|p| spot(*p)));
                    let (common, some) = spots.iter().fold((u8::MAX, 0), |(a, o), s| (a & s.2, o | s.2));
                    if unseen(common, some) {
                        continue;
                    }
                    for i in r.clone() {
                        let at = f.fan[i].map(|k| spots[k as usize]);
                        if !unseen(at[0].2 & at[1].2 & at[2].2, at[0].2 | at[1].2 | at[2].2) {
                            let l = &f.lits[i];
                            one(Place::Fixed, i, Face { p: l.p, who: l.who, mat: l.mat, from: From::Lit(l) }, at);
                        }
                    }
                }
                Run::Loose(r) => r.clone().for_each(|i| {
                    let l = &tris.loose[i];
                    one(Place::Loose, i, Face { p: l.p, who: l.who, mat: l.mat, from: From::Lit(l) }, l.p.map(spot));
                }),
                Run::Moved(k) => {
                    let v = &tris.moved[*k];
                    let m = tris.mesh(v);
                    spots.clear();
                    spots.extend(v.p.iter().map(|p| spot(*p)));
                    for (at, t) in m.tri.iter().enumerate() {
                        let k = t.map(|k| k as usize);
                        one(Place::Moved, at, Face { p: k.map(|k| v.p[k]), who: v.who, mat: m.tri_mat.get(at).copied().unwrap_or(0), from: From::Moved(v, m, at) }, k.map(|k| spots[k]));
                    }
                }
            }
        }
        let whole = |q: &Sub| -> &Lit { if q.from == Place::Extra { &extra[q.full as usize] } else { &tris.fixed[q.full as usize] } };
        if subs.iter().any(|s| s.clear) {
            let moved = tris.places();
            staged(&mut subs, eye[1], |q| tris.corners(q, &extra, &moved));
        }
        let subs = arranged(subs);
        let lamps: &[Bulb] = under.as_ref().map_or(&lamps_own, |u| u.lamps);
        let veiled = |lamp: &Bulb, wp: V3, n: V3| -> f32 {
            let to = sub(lamp.p, wp);
            match nook {
                Some(g) if self.shadows && lamp.aim.is_none() && dot(to, to) < lamp.reach * lamp.reach * 0.96 => 0.12 + 0.88 * g.between(add(wp, mul(n, g.cell * 3.0)), lamp.p),
                _ => 1.0,
            }
        };
        let spot_of = |sb: &Sub, k: [f32; 3]| -> (V3, V3) {
            let fl = whole(sb);
            let mix3 = |a: [V3; 3]| [0, 1, 2].map(|c| a[0][c] * k[0] + a[1][c] * k[1] + a[2][c] * k[2]);
            let (wp, n) = (mix3(fl.p), norm(mix3(fl.n)));
            let geo = cross(sub(fl.p[1], fl.p[0]), sub(fl.p[2], fl.p[0]));
            let n = if dot(geo, n) * dot(geo, sub(eye, wp)) < 0.0 && !self.things[sb.who as usize].leafy { mul(n, -1.0) } else { n };
            (wp, n)
        };
        let sunny = |who: u32, n: V3| if self.things[who as usize].thin && dot(n, air.sun) < 0.0 { mul(n, -1.0) } else { n };
        let pane = self.window.map(|w| w.cast(air.sun, 2.0 / (f * h as f32)));
        let faint = (1.0 - air.bare) * 0.4 * smooth(0.3, 0.08, 0.2126 * air.sky[0] + 0.7152 * air.sky[1] + 0.0722 * air.sky[2]);
        let lit_at = |p: V3, n: V3, known: bool| shadow.as_ref().map_or(1.0, |s| { let v = s.light(p, n, known); v + (1.0 - v) * faint });
        let shaded = |p: V3, n: V3| lit_at(p, n, false);
        let cover = |wp: V3, n: V3, lit: f32| -> Soft {
            let (open, tone) = nook.as_ref().map_or((1.0, [0.0; 3]), |k| k.around(wp, n));
            Soft { lit, open, tone, lamps: std::array::from_fn(|i| lamps.get(i).map_or(1.0, |l| veiled(l, wp, n))) }
        };
        let soft = |sb: &Sub, k: [f32; 3]| -> Soft {
            let (wp, n) = spot_of(sb, k);
            cover(wp, n, shaded(wp, sunny(sb.who, n)))
        };
        let shade = |sb: &Sub, k: [f32; 3], given: Option<Soft>| -> ([f32; 3], [f32; 3], f32) {
            let fl = whole(sb);
            let th = &self.things[sb.who as usize];
            let mat = mat_of(sb.who as usize, sb.mat);
            let uv = [0, 1].map(|c| fl.uv[0][c] * k[0] + fl.uv[1][c] * k[1] + fl.uv[2][c] * k[2]);
            let mix3 = |a: [V3; 3]| [0, 1, 2].map(|c| a[0][c] * k[0] + a[1][c] * k[1] + a[2][c] * k[2]);
            let wp = mix3(fl.p);
            let n = norm(mix3(fl.n));
            let view = norm(sub(eye, wp));
            let geo = cross(sub(fl.p[1], fl.p[0]), sub(fl.p[2], fl.p[0]));
            let geo = if dot(geo, n) < 0.0 { mul(geo, -1.0) } else { geo };
            let n = if dot(geo, view) < 0.0 && !th.leafy { mul(n, -1.0) } else { n };
            let color = match &tints[sb.who as usize] {
                Some((c, keep)) if sb.mat as usize != *keep => *c,
                _ => mat.color,
            };
            let mut base = if let Some(x) = mat.texture.as_ref().filter(|_| mat.screen.is_some()) {
                x.sharp(uv, fl, n, view, 2.0 * dot(sub(wp, eye), fwd).max(near) / (f * h as f32)).map(|v| unroll(v * 0.995))
            } else { mat.texture.as_ref().map_or(color, |x| x.seen(uv, x.wide(fl) * 2.0 * dot(sub(wp, eye), fwd).max(near) / (f * h as f32) / dot(n, view).abs().max(0.12).sqrt())) };
            let smooth_n = n;
            let mut n = n;
            let mut across = None;
            if let Some(sf) = &th.surface {
                let q = mix3(fl.rest);
                let away = dot(sub(wp, eye), fwd).max(near);
                let (r1, r2) = (sub(fl.rest[1], fl.rest[0]), sub(fl.rest[2], fl.rest[0]));
                let w1 = sub(fl.p[1], fl.p[0]);
                let (rl, wl) = (dot(r1, r1).sqrt().max(1e-9), dot(w1, w1).sqrt().max(1e-9));
                let blur = 2.0 * away / (f * h as f32) * (rl / wl) / dot(n, view).max(0.25);
                let rn = norm(cross(r1, r2));
                let tint = sf.tint(q, rn, blur);
                let mut held: Cubes = [None; 5];
                let high = sf.high(q, rn, blur, &mut held);
                base = [0, 1, 2].map(|c| (base[c] * power(tint[c].max(0.0), 1.7)).clamp(0.0, 1.0));
                let (o1, t1) = (mul(r1, 1.0 / rl), mul(w1, 1.0 / wl));
                let o2 = cross(rn, o1);
                let face = norm(cross(w1, sub(fl.p[2], fl.p[0])));
                let t2 = cross(face, t1);
                let step = blur.max(0.002 * sf.grain);
                let mut slope = |o: V3| ((sf.high(add(q, mul(o, step)), rn, blur, &mut held) - high) * sf.grain / step).clamp(-1.0, 1.0);
                let (s1, s2) = (slope(o1), slope(o2));
                if let Some(level) = sf.snow {
                    let up = dot(n, [0.0, 1.0, 0.0]);
                    let top = (sf.top * th.size.as_ref().map_or(1.0, |s| s[1].at(t))).max(1e-6);
                    let y = q[1] / top + cloud(q.map(|v| v * 5.0 / top), 4, 0.0) * 0.22;
                    let k = smooth(level - 0.03, level + 0.05, y) * smooth(0.25, 0.5, up);
                    base = [0, 1, 2].map(|c| base[c] + ([0.9, 0.93, 0.97][c] - base[c]) * k);
                }
                n = norm(sub(n, add(mul(t1, s1), mul(t2, s2))));
                across = sf.along().map(|i| cross(n, add(mul(t1, o1[i]), mul(t2, o2[i]))));
            }
            let mist = th.emit.is_some() && uv[0] > 0.5;
            let pooled = pond.as_ref().filter(|p| p.on[sb.who as usize] && smooth_n[1] > 0.7);
            let (mut wet, mut still) = (0.0f32, 0.0f32);
            if pooled.is_some() && th.wet > 0.0 {
                wet = th.wet;
                still = smooth(-0.04, 0.2, cloud([wp[0] * 0.42, 3.0, wp[2] * 0.42], 3, 0.0) + (wet - 0.6) * 0.5) * smooth(0.0, 0.3, wet);
                base = base.map(|v| v * (1.0 - wet * (0.38 + 0.22 * still)));
                n = norm(add(mul(n, 1.0 - still), mul(smooth_n, still)));
            }
            let mut foam = None;
            if let Some(sea) = &th.sea {
                let q = if sea.amp > 0.0 { mix3(fl.rest) } else { wp };
                let away = dot(sub(wp, eye), fwd).max(near);
                let blur = 2.0 * away / (f * h as f32) / dot(n, view).max(0.12);
                let (c, k) = sea.look(q[0], q[2], t as f32, base, blur);
                let [gx, gz] = sea.ripple(q[0], q[2], t as f32, blur);
                base = c;
                n = norm(sub(n, mul([gx, 0.0, gz], 1.0 - 0.5 * k)));
                foam = Some(k);
            }
            let shine = th.shine.unwrap_or((1.0 - mat.rough) * 0.9).max(wet * 0.54);
            let metal = mat.metal;
            let seen = pooled.map(|p| {
                let d = sub(wp, eye);
                let c = dot(d, fwd).max(near);
                let k = if foam.is_none() { 0.0 } else if th.sea.as_ref().is_some_and(|s| s.amp > 0.0) { 0.09 } else { 0.3 };
                let ahead = norm([fwd[0], 0.0, fwd[2]]);
                let u = (dot(d, right) * f / aspect / c + 1.0) * 0.5 + dot(n, right) * k;
                let v = (1.0 - dot(d, up) * f / c) * 0.5 + dot(n, ahead) * k;
                p.at(u, 1.0 - v)
            });
            let Soft { lit, open, tone: near_tone, lamps: veils } = given.unwrap_or_else(|| {
                if !mist {
                    soft(sb, k)
                } else if lamps.is_empty() {
                    Soft { lit: 1.0, open: 1.0, tone: [0.0; 3], lamps: Default::default() }
                } else {
                    Soft { lit: 1.0, open: 1.0, tone: [0.0; 3], ..soft(sb, k) }
                }
            });
            let beam = pane.as_ref().filter(|_| !mist).map_or(lit, |p| lit * p.light(wp, dot(sub(wp, eye), fwd).max(near), dot(smooth_n, view).abs()));
            let diff = if mist { 0.42 + 0.2 * dot(n, air.sun).max(0.0) } else { dot(n, air.sun).max(0.0) } * beam;
            let hemi = if mist { 0.8 } else { n[1] * 0.5 + 0.5 };
            let under = match (&floor, soil) {
                (Some(f), Some(c)) if !th.ground && wp[1] > f.y - 0.01 => {
                    let k = 0.6 * grown(-(wp[1] - f.y) / (bands * 0.5)) * smooth(1.2, 1.0, ((wp[0] - f.mid[0]) / f.half[0].max(1e-3)).abs().max(((wp[2] - f.mid[1]) / f.half[1].max(1e-3)).abs()));
                    [0, 1, 2].map(|i| air.ground[i] + (c[i] * 1.25 - air.ground[i]) * k)
                }
                _ => air.ground,
            };
            let turned_to = if th.leafy { dot(n, fill).abs() } else { dot(n, fill).max(0.0) };
            let lifted = 0.72 * turned_to * (1.0 - 0.75 * diff) * open * (1.0 - 0.5 * air.dim);
            let amb = [0, 1, 2].map(|c| (under[c] + (air.sky[c] - under[c]) * hemi) * (open + (1.0 - open) * near_tone[c] * 0.45) + air.sky[c] * lifted);
            let diff = diff * (0.55 + 0.45 * open);
            let half = norm(add(air.sun, view));
            let (half, thin) = across.map_or((half, 1.0), |c| (norm(sub(half, mul(c, dot(half, c) * 0.8))), 1.0 - 0.3 * dot(c, c)));
            let spec = if beam * shine > 0.0 { power(dot(n, half).max(0.0), 8.0 + 120.0 * shine) * shine * 0.6 * beam * thin } else { 0.0 };
            let sl = air.sunlight;
            let facing = dot(n, view).max(0.0);
            let rim = (1.0 - facing).powi(3) * 0.12;
            let own = if th.liquid {
                let top = base[0].max(base[1]).max(base[2]).max(1e-4);
                let k = smooth(0.9, 0.99, smooth_n[1]);
                base.map(|c| 1.0 + ((0.1 + 0.9 * c / top) * 0.7 - 1.0) * k)
            } else {
                [1.0; 3]
            };
            let pool = air.spot.map_or(1.0, |r| {
                let dx = wp[0] - look[0];
                let dz = wp[2] - look[2];
                let d = (dx * dx + dz * dz).sqrt();
                let k = ((d - r) / (0.8 * r)).clamp(0.0, 1.0);
                1.0 - k * k * (3.0 - 2.0 * k) * air.dim
            });
            let diff = diff * pool;
            let through = if th.thin { shone(base).map(|v| v * (-dot(n, air.sun)).max(0.0) * beam * (0.55 + 0.45 * open) * pool) } else { [0.0; 3] };
            let amb = amb.map(|a| a * (0.1 + 0.9 * pool) * (1.0 - 0.65 * air.dim * (1.0 - lit) * smooth(0.0, 0.4, dot(n, air.sun).abs())));
            let col = if metal > 0.0 || shine > 0.55 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let mut env = self.studio(&air, bright, &rig, bounce, shine);
                if bounce[1] < 0.15 {
                    if let (Some(f), Some(c)) = (&floor, soil) {
                        let k = smooth(0.06 + 0.2 * (1.0 - shine), -0.05 - 0.2 * (1.0 - shine), bounce[1]);
                        let far = ((wp[1] - f.y).max(0.0) / (-bounce[1]).max(0.02) / bands).min(6.0);
                        let k = k * grown(-far * 0.35) * pool;
                        env = [0, 1, 2].map(|i| env[i] + (c[i] - env[i]) * k);
                    }
                }
                if let Some(g) = nook.as_ref().filter(|_| metal > 0.0 || shine > 0.75) {
                    let v = g.mirror(add(wp, mul(smooth_n, g.cell * 1.5)), bounce);
                    let sun = 0.42 + 0.4 * air.sun[1].max(0.0);
                    env = [0, 1, 2].map(|i| env[i] * (1.0 - v[3]) + v[i] * sun * (air.sky[i] * 0.5 + sl[i] * 0.5));
                }
                if let Some(p) = seen {
                    env = [0, 1, 2].map(|c| env[c] + (p[c] - env[c]) * p[3]);
                }
                let env = env.map(|v| v * (0.35 + 0.65 * open));
                let coat = if metal > 0.0 { 0.0 } else { (0.04 + 0.96 * (1.0 - facing).powi(5)) * (shine - 0.55) * 2.0 };
                let edge = (1.0 - facing).powi(5) * 0.7;
                [0, 1, 2].map(|c| {
                    let plain = base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]);
                    let tone = base[c] + (1.0 - base[c]) * edge;
                    let shiny = tone * (env[c] * 1.1 * (0.35 + 0.65 * pool) + diff * 0.1);
                    plain + (shiny - plain) * metal + (env[c] * coat + rim * amb[c]) * own[c]
                })
            } else {
                [0, 1, 2].map(|c| base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]) + rim * amb[c])
            };
            let col = if th.thin { [0, 1, 2].map(|c| col[c] + through[c] * sl[c]) } else { col };
            let mut gloss = [0, 1, 2].map(|c| spec * sl[c] * (1.0 + (base[c] - 1.0) * metal));
            let mut col = col;
            if let Some(k) = foam {
                let mut bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                bounce[1] = bounce[1].abs().max(0.02);
                let env = if air.zenith.is_some() { back_dir(bounce).unwrap_or(air.sky) } else { [0, 1, 2].map(|c| air.sky[c] * 0.6 + air.back.map_or(air.sky[c], |b| b[c]) * 0.4) };
                let env = seen.map_or(env, |p| [0, 1, 2].map(|c| env[c] + (p[c] - env[c]) * p[3]));
                let least = if seen.is_none() { 0.03 } else if th.sea.as_ref().is_some_and(|s| s.amp > 0.0) { 0.2 } else { 0.34 };
                let fr = (least + (0.78 - least) * (1.0 - facing).powi(if least > 0.3 { 3 } else { 4 })) * (1.0 - k);
                col = [0, 1, 2].map(|c| col[c] + (env[c].min(1.2) - col[c]) * fr);
                gloss = gloss.map(|g| g * (1.0 - k));
            }
            if let Some(p) = seen.filter(|_| foam.is_none() && metal <= 0.0) {
                let low = (1.0 - facing).powi(3);
                let k = ((shine - 0.55).max(0.0) * 1.6 * (0.3 + 0.7 * low)).max(wet * (0.1 + 0.4 * low)).max(still * (0.36 + 0.45 * low)) * p[3];
                let grey = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]) * wet * 0.5;
                col = [0, 1, 2].map(|c| col[c] + (p[c] * (1.0 - wet * 0.5) + grey - col[c]) * k);
            }
            for (at, lamp) in lamps.iter().enumerate() {
                let (p, c, reach) = (&lamp.p, &lamp.c, &lamp.reach);
                let cone = lamp.inside(wp);
                if cone <= 0.0 {
                    continue;
                }
                let to = sub(*p, wp);
                let d = dot(to, to).sqrt();
                let q = d / reach;
                if q >= 1.0 {
                    continue;
                }
                let dir = mul(to, 1.0 / d.max(1e-4));
                let mut fall = (1.0 - q * q).powi(2) * if lamp.aim.is_some() { 1.0 / (1.0 + 6.0 * q * q) } else { 1.35 / (0.8 + 5.0 * q * q) } * cone;
                if let Some(s) = &lamp.shade {
                    fall *= s.light(wp, smooth_n);
                } else {
                    fall *= veils.get(at).copied().unwrap_or_else(|| veiled(lamp, wp, smooth_n));
                }
                let face = ((dot(n, dir) + 0.15) / 1.15).max(0.0);
                let gl = power(dot(n, norm(add(dir, view))).max(0.0), 8.0 + 120.0 * shine) * shine * 0.8;
                let soft = if metal > 0.0 { dot(n, norm(add(dir, view))).max(0.0).powi(9) * 1.5 } else { 0.0 };
                for k in 0..3 {
                    col[k] += base[k] * c[k] * fall * (face * (0.7 + 0.3 * open) + 0.16 * open) * (1.0 - 0.6 * metal) * if lamp.aim.is_some() { 0.7 } else { 1.0 };
                    gloss[k] += c[k] * fall * gl * (1.0 + (base[k] - 1.0) * metal) + metal * base[k] * c[k] * fall * soft;
                }
            }
            if mat.blend && shine > 0.6 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let env = self.studio(&air, bright, &rig, bounce, 0.97);
                let fr = 0.05 + 0.95 * (1.0 - facing).powi(4);
                gloss = [0, 1, 2].map(|c| gloss[c] + ((env[c] - 0.95).max(0.0) * 1.6 + env[c] * 0.09) * (0.35 + 0.65 * fr));
            }
            let (col, gloss) = if mat.glow {
                let mut c = base.map(|v| v * mat.lift());
                if th.flame.is_some() {
                    let y = 1.0 - uv[1];
                    let core = facing.powi(2) * smooth(0.95, 0.15, y);
                    let blue = smooth(0.2, 0.0, y);
                    c = [0, 1, 2].map(|i| (c[i] + ([1.5, 1.1, 0.55][i] - c[i]) * core) * (1.0 - blue * 0.6) + [0.02, 0.06, 0.25][i] * blue);
                }
                let glare = mat.screen.filter(|g| *g > 0.0).map_or([0.0; 3], |g| {
                    let env = self.studio(&air, bright, &rig, sub(mul(n, 2.0 * dot(n, view)), view), 0.97);
                    env.map(|e| e * g * (0.3 + 0.7 * (0.05 + 0.95 * (1.0 - facing).powi(4))))
                });
                (c, glare)
            } else {
                (col, gloss)
            };
            let col = if th.emit.is_none() && !mat.glow { rich(col) } else { col };
            let (col, gloss) = if th.ground && th.endless && (air.haze.is_none() || air.zenith.is_none()) && air.back.is_some() {
                let (dx, dz) = (wp[0] - look[0], wp[2] - look[2]);
                let span = dot(sub(eye, look), sub(eye, look)).sqrt().max(0.5);
                let k = smooth(0.7, 2.6, (dx * dx + dz * dz).sqrt() / span);
                let to = back_dir(sub(wp, eye)).unwrap_or(col);
                ([0, 1, 2].map(|c| col[c] + (to[c] - col[c]) * k), gloss.map(|g| g * (1.0 - k)))
            } else {
                (col, gloss)
            };
            let (col, gloss) = match air.haze {
                Some(hz) => {
                    let dist = (dot(sub(wp, eye), sub(wp, eye))).sqrt();
                    let k = 1.0 - grown(-(dist / hz).powi(2));
                    let fog = back_dir(sub(wp, eye)).unwrap_or(air.sky);
                    ([0, 1, 2].map(|c| col[c] + (fog[c] - col[c]) * k), gloss.map(|g| g * (1.0 - k)))
                }
                None => (col, gloss),
            };
            (col, gloss, facing)
        };
        let plain = |sb: &Sub| -> bool {
            let th = &self.things[sb.who as usize];
            pond.as_ref().is_none_or(|p| !p.on[sb.who as usize]) && th.surface.is_none() && th.sea.is_none() && th.flame.is_none() && mat_of(sb.who as usize, sb.mat).texture.is_none()
        };
        let alpha_at = |sb: &Sub, k: [f32; 3]| -> Option<f32> {
            let fl = whole(sb);
            let mat = mat_of(sb.who as usize, sb.mat);
            let a = match &mat.texture {
                Some(x) if x.a.is_some() => mat.alpha * x.alpha([0, 1].map(|c| fl.uv[0][c] * k[0] + fl.uv[1][c] * k[1] + fl.uv[2][c] * k[2])),
                _ => mat.alpha,
            };
            match mat.cut {
                Some(c) if a < c => None,
                Some(_) => Some(1.0),
                None => Some(a),
            }
        };
        let is_lens = |sb: &Sub| self.things[sb.who as usize].glass.is_none() && self.things[sb.who as usize].shine.unwrap_or(0.0) > 0.6 && self.things[sb.who as usize].emit.is_none() && mat_of(sb.who as usize, sb.mat).alpha < 0.8 && mat_of(sb.who as usize, sb.mat).blend;
        let mut spans = vec![[f32::MAX, f32::MIN, f32::MAX, f32::MIN]; self.things.len()];
        for q in subs.iter().filter(|q| mat_of(q.who as usize, q.mat).glow) {
            let e = &mut spans[q.who as usize];
            *e = q.scr.iter().fold(*e, |e, v| [e[0].min(v[0]), e[1].max(v[0]), e[2].min(v[1]), e[3].max(v[1])]);
        }
        let loud: Vec<f32> = spans.iter().zip(&self.things).map(|(e, th)| if th.air > 0.0 || th.night { 0.0 } else if th.emit.is_some() { 1.0 } else { smooth(0.014, 0.03, (e[1] - e[0]).max(e[3] - e[2]) / bh as f32) }).collect();
        let glowing = subs.iter().any(|q| mat_of(q.who as usize, q.mat).glow && loud[q.who as usize] > 0.0);
        let beams = lamps.iter().any(|l| l.aim.is_some_and(|a| a.3 > 0.0));
        let glassy = |who: usize| self.things[who].glass.is_some();
        let panes_of = || glass::Panes::new(tris.iter().filter(|t| glassy(t.who) && fades[t.who] > 0.0).map(|t| glass::Side { p: t.p, n: t.n, who: t.who as u32 }).collect());
        let pieces_of = || {
            let mut ends = vec![([f32::MAX; 3], [f32::MIN; 3]); self.things.len()];
            for t in tris.iter() {
                for p in t.p {
                    let e = &mut ends[t.who];
                    (0..3).for_each(|c| (e.0[c], e.1[c]) = (e.0[c].min(p[c]), e.1[c].max(p[c])));
                }
            }
            let busy = (0..ends.len()).any(|i| !glassy(i) && !self.things[i].ground && self.things[i].emit.is_none() && (0..ends.len()).any(|j| glassy(j) && (0..3).all(|c| ends[i].0[c] < ends[j].1[c] && ends[i].1[c] > ends[j].0[c])));
            (ends.iter().map(|e| ((e.1[0] - e.0[0]) + (e.1[1] - e.0[1]) + (e.1[2] - e.0[2])).max(1e-4) / 5.0).collect::<Vec<f32>>(), busy)
        };
        let bent = || {
            let (sides, boxes, tiny) = panes_of().flat();
            let (thick, busy) = pieces_of();
            let small = thick.iter().enumerate().filter(|(i, _)| glassy(*i)).map(|x| *x.1).fold(f32::MAX, f32::min);
            let kinds = self.things.iter().enumerate().flat_map(|(i, th)| {
                let c = tints[i].as_ref().map_or(th.mesh.mats[0].color, |x| x.0);
                [[c[0], c[1], c[2], th.glass.unwrap_or(1.5)], [thick[i], 0.0, 0.0, 0.0]]
            }).collect();
            chip::Bent { sides, boxes, kinds, tiny, small, busy }
        };
        let far = near_out.or(under.as_ref().and_then(|u| u.far));
        let outlined = |deep: &[f32], l: &lens::Focus| -> Vec<f32> {
            let mut clear: Vec<[f32; 2]> = vec![];
            let moved = tris.places();
            for sb in subs.iter().filter(|q| q.clear) {
                let th = &self.things[sb.who as usize];
                let mat = mat_of(sb.who as usize, sb.mat);
                let fade = fades[sb.who as usize];
                if mat.glow || th.emit.is_some() || th.flame.is_some() || th.soft || th.air > 0.0 || fade <= 0.0 {
                    continue;
                }
                let scr = sb.scr.map(|v| [v[0] / ss as f32, v[1] / ss as f32, v[2]]);
                let inv = (ss * ss) as f32 / sb.area;
                let (left, right) = scr.iter().fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s[0]), a.1.max(s[0])));
                let (top, low) = scr.iter().fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s[1]), a.1.max(s[1])));
                if right < 0.0 || low < 0.0 || left >= w as f32 || top >= h as f32 {
                    continue;
                }
                clear.resize(w * h, [0.0; 2]);
                let (corners, normals) = (tris.corners(sb, &extra, &moved), tris.normals(sb, &extra, &moved));
                let rows = Rows::new(&scr, inv);
                for y in top.floor().max(0.0) as usize..=(low.ceil() as usize).min(h - 1) {
                    let Some((xa, xb)) = rows.at(&scr, inv, y as f32 + 0.5, left.floor().max(0.0) as usize, (right.ceil() as usize).min(w - 1)) else { continue };
                    for x in xa..=xb {
                        let i = y * w + x;
                        let part = weights(&scr, inv, x as f32 + 0.5, y as f32 + 0.5);
                        let iz = [0, 1, 2].map(|c| part[c] / scr[c][2]);
                        let close = iz[0] + iz[1] + iz[2];
                        if close <= deep[i] || l.far * deep[i] >= 1.0 {
                            continue;
                        }
                        let k = iz.map(|v| v / close);
                        let mix = |v: &[V3; 3]| [0, 1, 2].map(|c| v[0][c] * k[0] + v[1][c] * k[1] + v[2][c] * k[2]);
                        let facing = dot(norm(mix(&normals)), norm(sub(eye, mix(&corners)))).abs();
                        let a = (mat.alpha + (1.0 - mat.alpha) * power(1.0 - facing, 1.6) * 0.85) * fade;
                        clear[i] = [clear[i][0].max(close), clear[i][1].max(a)];
                    }
                }
            }
            if clear.is_empty() { deep.to_vec() } else { lens::rims(deep, &clear, w, l) }
        };
        let job = chip::Job { pane, deep: lens.is_some() || far.is_some(), ss, pond: pond.as_ref(), fill, t, w, h, view: &view, lits: tris, extra: &extra, subs: &subs, fades, tints: &tints, loud: &loud, air: &air, sides: sides.as_ref(), rig: &rig, bright, faint, bands, floor: floor.as_ref(), soil, shadow: shadow.as_ref(), nook: nook.as_ref(), lamps: &lamps, glowing, beams, lenses: subs.iter().any(|s| s.clear && is_lens(s)), worn: skins, glass: (lean && subs.iter().any(|s| s.clear && glassy(s.who as usize))).then(bent) };
        if lean {
            match chip::draw(self, &job) {
                Some(mut d) => {
                    if glowing {
                        bloom(&mut d.out, &d.kept, d.halo, [w, h, w.div_ceil(8), h.div_ceil(8)], 1.0 - 0.6 * bright.min(1.0));
                    }
                    if let Some(l) = &lens {
                        lens::soften(&mut d.out, &outlined(&d.deep, l), w, h, l);
                    }
                    if let Some(f) = far {
                        *f.lock().unwrap() = d.deep;
                    }
                    return d.out;
                }
                None => {
                    chip::off();
                    return self.paint(t, w, h, rough, under, near_out);
                }
            }
        }
        let band = 32usize;
        let tall = (band * ss) as f32;
        let mut bins: Vec<[Vec<u32>; 2]> = (0..h.div_ceil(band)).map(|_| [vec![], vec![]]).collect();
        for (i, q) in subs.iter().enumerate() {
            let wide = q.scr.iter().map(|s| s[0]);
            if q.high < 0.0 || q.low > bh as f32 || wide.clone().all(|x| x < 0.0) || wide.clone().all(|x| x > bw as f32) {
                continue;
            }
            let (a, b) = ((q.low / tall).floor().max(0.0) as usize, ((q.high / tall).floor() as usize).min(bins.len() - 1));
            (a..=b).for_each(|k| bins[k][q.clear as usize].push(i as u32));
        }
        let desk = wide::Desk { world: self, job: &job, tall: h, near, flat, back: &back_dir, level: wide::level() };
        let mut wants: Vec<wide::Want> = Vec::with_capacity(16);
        let mut got: Vec<V3> = Vec::with_capacity(16);
        let mut tones: Vec<V3> = Vec::with_capacity(16);
        let mut waiting: Vec<wide::Queue> = vec![];
        let table = shades();
        let blank = flat.map_or([0; 4], |b| {
            let [r, g, b] = b.map(|v| table[((v * 0.25).clamp(0.0, 1.0).sqrt() * 16384.0 + 0.5) as usize]);
            [r, g, b, 255]
        });
        let glows = subs.iter().filter(|_| glowing).map(|q| mat_of(q.who as usize, q.mat).glow).collect();
        let shares = std::array::from_fn(|n| ((0..n).fold(0.0f32, |a, _| a + 0.25 * 0.36) * 255.0) as u8);
        let finish = wide::Finish { table, blank: (air.zenith.is_none() && air.stars <= 0.0).then_some(blank), glows, shares };
        let mut rest: Vec<usize> = Vec::with_capacity(w);
        let mut out = vec![0u8; w * h * 4];
        let mut deep = vec![0.0f32; if lens.is_some() || far.is_some() { w * h } else { 0 }];
        let mut z = vec![0.0f32; bw * band * ss];
        let mut px: Vec<[f32; 4]> = vec![[0.0; 4]; bw * band * ss];
        let mut vis: Vec<u32> = vec![u32::MAX; bw * band * ss];
        let (mut solids, mut seen): (Vec<[f32; 4]>, Vec<[f32; 4]>) = (vec![], vec![]);
        let share = |id: u32, x: f32, y: f32| -> [f32; 3] {
            let sb = &subs[id as usize];
            let w = weights(&sb.scr, 1.0 / sb.area, x, y);
            let iz = [0, 1, 2].map(|c| w[c] / sb.scr[c][2]);
            let sum = iz[0] + iz[1] + iz[2];
            iz.map(|v| v / sum)
        };
        let mut nearby: Vec<Option<Nearby>> = vec![None; w.div_ceil(2)];
        let (hw, hh) = (w.div_ceil(8), h.div_ceil(8));
        let mut halo = vec![[0.0f32; 3]; if glowing { hw * hh } else { 0 }];
        let mut kept = vec![0u8; if glowing { w * h } else { 0 }];
        let mut shut = vec![0.0f32; kept.len()];
        let mut reach: Vec<Option<(usize, usize)>> = vec![None; bins.len()];
        for (k, b) in bins.iter().enumerate() {
            let side = b[1].iter().map(|i| &subs[*i as usize]).filter(|q| glassy(q.who as usize)).flat_map(|q| q.scr.iter().map(|s| s[0])).fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x), a.1.max(x)));
            if side.0 < side.1 && side.1 > 0.0 && side.0 < bw as f32 {
                let more = if b[1].iter().any(|i| is_lens(&subs[*i as usize])) { bw as f32 * 0.04 } else { 0.0 };
                reach[k] = Some((((side.0 - more).max(0.0) as usize) / ss, (((side.1 + more).max(0.0) as usize) / ss + 1).min(w)));
            }
        }
        let panes = reach.iter().any(Option::is_some).then(panes_of);
        let mut behind = vec![[0.0f32; 4]; if panes.is_some() { w * h } else { 0 }];
        type Kept = (Vec<[f32; 4]>, Vec<f32>, Vec<u32>);
        let mut stash: Vec<Option<Kept>> = reach.iter().map(|_| None).collect();
        let jobs: Vec<(usize, bool)> = (0..h).step_by(band).map(|b| (b, false)).chain((0..h).step_by(band).filter(|b| reach[b / band].is_some()).map(|b| (b, true))).collect();
        let pieces = panes.as_ref().map(|_| pieces_of());
        for (b0, again) in jobs {
            let (x_from, x_to) = if again { reach[b0 / band].unwrap_or((0, w)) } else { (0, w) };
            let b1 = (b0 + band).min(h);
            let (sy0, sy1) = (b0 * ss, b1 * ss);
            z.fill(0.0);
            px.fill([0.0; 4]);
            vis.fill(u32::MAX);
            solids.clear();
            let mut held_px = vec![((u32::MAX, u32::MAX), ([0.0f32; 3], [0.0f32; 3], 0.0f32)); w];
            if let Some((a, b, c)) = stash[b0 / band].take_if(|_| again) {
                let wide = (x_to - x_from) * ss;
                for y in 0..sy1 - sy0 {
                    let to = y * bw + x_from * ss..y * bw + x_to * ss;
                    px[to.clone()].copy_from_slice(&a[y * wide..(y + 1) * wide]);
                    z[to.clone()].copy_from_slice(&b[y * wide..(y + 1) * wide]);
                    vis[to].copy_from_slice(&c[y * wide..(y + 1) * wide]);
                }
                if bins[b0 / band][1].iter().any(|i| is_lens(&subs[*i as usize])) {
                    solids.extend_from_slice(&px);
                    seen.clear();
                    seen.resize(px.len(), [0.0, 0.0, 0.0, -1.0]);
                }
                if let (Some(panes), Some((thick, busy))) = (&panes, &pieces) {
                    let mut near_z = vec![0.0f32; z.len()];
                    let mut near_v = vec![u32::MAX; z.len()];
                    for si in bins[b0 / band][1].iter().map(|i| *i as usize).filter(|i| glassy(subs[*i].who as usize)) {
                        let sb = &subs[si];
                        let x0 = sb.scr.iter().map(|s| s[0]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
                        let x1 = (sb.scr.iter().map(|s| s[0]).fold(f32::MIN, f32::max).ceil() as isize).min(bw as isize - 1);
                        let (y0, y1) = ((sb.low.floor().max(0.0) as usize).max(sy0), (sb.high.ceil() as isize).min(sy1 as isize - 1));
                        if x1 < 0 || y1 < y0 as isize {
                            continue;
                        }
                        let inv = 1.0 / sb.area;
                        let close = sb.scr.map(|v| 1.0 / v[2]);
                        let step = slope(&sb.scr, inv, close);
                        for y in y0..=y1 as usize {
                            let Some((xa, xb)) = row(&sb.scr, inv, y as f32 + 0.5, x0, x1 as usize) else { continue };
                            let from = dot(weights(&sb.scr, inv, xa as f32 + 0.5, y as f32 + 0.5), close);
                            for x in xa..=xb {
                                let (i, d) = ((y - sy0) * bw + x, from + step * (x - xa) as f32);
                                if d > near_z[i] && d > z[i] {
                                    (near_z[i], near_v[i]) = (d, si as u32);
                                }
                            }
                        }
                    }
                    let look_px = |x: f32, y: f32| -> V3 { norm(add(fwd, add(mul(right, (x / w as f32 * 2.0 - 1.0) * aspect / f), mul(up, (1.0 - y / h as f32 * 2.0) / f)))) };
                    let project = |p: V3| -> Option<(f32, f32, f32)> {
                        let d = sub(p, eye);
                        let c = dot(d, fwd);
                        (c > near).then(|| ((dot(d, right) * f / aspect / c + 1.0) * 0.5 * w as f32, (1.0 - dot(d, up) * f / c) * 0.5 * h as f32, c)).filter(|(x, y, _)| *x >= 0.0 && *y >= 0.0 && *x < w as f32 && *y < h as f32)
                    };
                    let gap = |p: V3| project(p).map(|(x, y, c)| { let b = behind[y as usize * w + x as usize][3]; if b > 0.0 { c - 1.0 / b } else { -1e9 } });
                    let ahead = |o: V3, d: V3, from: f32, to: f32, steps: usize| -> Option<f32> {
                        let grow = (to / from).powf(1.0 / steps as f32);
                        let (mut t0, mut t, mut front) = (0.0f32, from, gap(o)? < from * 0.5);
                        for _ in 0..=steps {
                            let g = gap(add(o, mul(d, t)))?;
                            if g > 0.0 && front {
                                let (mut a, mut b) = (t0, t);
                                for _ in 0..7 {
                                    let m = (a + b) / 2.0;
                                    if gap(add(o, mul(d, m)))? > 0.0 { b = m } else { a = m }
                                }
                                if gap(add(o, mul(d, b)))? < 0.03 * b + from {
                                    return Some(b);
                                }
                            }
                            front = g <= 0.0;
                            (t0, t) = (t, t * grow);
                        }
                        None
                    };
                    let color_at = |x: f32, y: f32| -> V3 {
                        let (x, y) = ((x - 0.5).clamp(0.0, w as f32 - 1.001), (y - 0.5).clamp(0.0, h as f32 - 1.001));
                        let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
                        let at = |i: usize, j: usize| behind[j.min(h - 1) * w + i.min(w - 1)];
                        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
                        [0, 1, 2].map(|k| (a[k] * (1.0 - u) + b[k] * u) * (1.0 - v) + (c[k] * (1.0 - u) + d[k] * u) * v)
                    };
                    let small = thick.iter().enumerate().filter(|(i, _)| glassy(*i)).map(|x| *x.1).fold(f32::MAX, f32::min);
                    let find = |way: &glass::Way| -> Option<(f32, f32)> {
                        if let Some((x, y, _)) = ahead(way.o, way.d, small * 0.06, small * 300.0, 20).and_then(|t| project(add(way.o, mul(way.d, t)))) {
                            return Some((x, y));
                        }
                        let fl = floor.as_ref()?;
                        let t = (fl.y - way.o[1]) / way.d[1];
                        if way.d[1] > -0.01 || t <= 0.0 {
                            return None;
                        }
                        project(add(way.o, mul(way.d, t))).filter(|(x, y, c)| { let b = behind[*y as usize * w + *x as usize][3]; b > 0.0 && (1.0 / b - c).abs() < c * 0.03 }).map(|(x, y, _)| (x, y))
                    };
                    let beyond = |way: &glass::Way| -> V3 {
                        if let (Some(fl), Some(c)) = (&floor, soil) {
                            let t = (fl.y - way.o[1]) / way.d[1];
                            if way.d[1] < -0.01 && t > 0.0 && (way.o[0] + way.d[0] * t - fl.mid[0]).abs() < fl.half[0] && (way.o[2] + way.d[2] * t - fl.mid[1]).abs() < fl.half[1] {
                                return c;
                            }
                        }
                        let studio = self.studio(&air, bright, &rig, way.d, 0.6);
                        back_dir(way.d).map_or(studio, |b| [0, 1, 2].map(|c| b[c] * 0.85 + studio[c] * 0.15))
                    };
                    let kinds = |who: u32| {
                        let th = &self.things[who as usize];
                        glass::Kind { bend: th.glass.unwrap_or(1.5), tint: tints[who as usize].as_ref().map_or(th.mesh.mats[0].color, |x| x.0), thick: thick[who as usize] }
                    };
                    let stop = |o: V3, d: V3, t: f32| if *busy { ahead(o, d, (t * 0.02).max(small * 0.02), t * 0.996 - small * 0.002, 10) } else { None };
                    let gleam = |at: V3, n: V3| -> (V3, f32) {
                        let view = norm(sub(eye, at));
                        let facing = dot(n, view).clamp(0.0, 1.0);
                        let env = self.studio(&air, bright, &rig, sub(mul(n, 2.0 * dot(n, view)), view), 0.97);
                        let spark = dot(n, norm(add(air.sun, view))).max(0.0).powf(260.0) * 1.6;
                        let fr = 0.04 + 0.96 * (1.0 - facing).powi(5);
                        ([0, 1, 2].map(|c| env[c] * fr * 0.85 + (env[c] - 1.3).max(0.0) * 0.16 + spark * air.sunlight[c]), 1.0 - fr)
                    };
                    let trace = |x: f32, y: f32| panes.through(eye, look_px(x, y), &kinds, &stop).map(|(way, at, n, _)| {
                        let (shine, pass) = gleam(at, n);
                        glass::Seen { way, spot: find(&way), shine, pass }
                    });
                    let wide = (x_to - x_from) / 3 + 2;
                    let mut grid: Vec<Option<Option<glass::Seen>>> = vec![None; wide * ((b1 - b0) / 3 + 2)];
                    for y in b0..b1 {
                        for x in x_from..x_to {
                            let first = (y - b0) * ss * bw + x * ss;
                            let (mut mx, mut my, mut n, mut id) = (0.0f32, 0.0f32, 0.0f32, u32::MAX);
                            for k in 0..ss * ss {
                                let v = near_v[first + k / ss * bw + k % ss];
                                if v != u32::MAX {
                                    (mx, my, n) = (mx + (k % ss) as f32 + 0.5, my + (k / ss) as f32 + 0.5, n + 1.0);
                                    id = if id == u32::MAX { v } else { id };
                                }
                            }
                            if n == 0.0 {
                                continue;
                            }
                            let (gx, gy) = (x as f32 + mx / n / ss as f32, y as f32 + my / n / ss as f32);
                            let (cx, cy) = ((x - x_from) / 3, (y - b0) / 3);
                            let corners: [Option<glass::Seen>; 4] = std::array::from_fn(|k| {
                                let (i, j) = (cx + k % 2, cy + k / 2);
                                *grid[j * wide + i].get_or_insert_with(|| trace((x_from + i * 3) as f32 + 0.5, (b0 + j * 3) as f32 + 0.5))
                            });
                            let near_way = if let [Some(a), Some(b), Some(c), Some(d)] = corners { Some([a, b, c, d]).filter(|s| glass::Way::close(&s.map(|s| s.way))) } else { None };
                            let (u, v) = ((gx - 0.5 - (x_from + cx * 3) as f32) / 3.0, (gy - 0.5 - (b0 + cy * 3) as f32) / 3.0);
                            let sb = &subs[id as usize];
                            let a = fades[sb.who as usize].clamp(0.0, 1.0);
                            let col = if let Some((sx, sy, left, shine)) = near_way.as_ref().and_then(|c| glass::Seen::between(c, u, v)) {
                                let seen = color_at(sx, sy);
                                [0, 1, 2].map(|c| seen[c] * left[c] + shine[c])
                            } else {
                                let got = match near_way {
                                    Some(c) => {
                                        let way = glass::Way::between(&c.map(|s| s.way), u, v);
                                        let (wp, wn) = spot_of(sb, share(id, gx * ss as f32, gy * ss as f32));
                                        let (shine, pass) = gleam(wp, wn);
                                        Some(glass::Seen { way, spot: find(&way), shine, pass })
                                    }
                                    None => trace(gx, gy),
                                };
                                let got = got.unwrap_or(glass::Seen { way: glass::Way { o: eye, d: look_px(gx, gy), left: [1.0; 3], kind: 0 }, spot: Some((gx, gy)), shine: [0.0; 3], pass: 1.0 });
                                let seen = got.spot.map_or_else(|| beyond(&got.way), |(x, y)| color_at(x, y));
                                [0, 1, 2].map(|c| seen[c] * got.way.left[c] * got.pass + got.shine[c])
                            };
                            for i in (0..ss * ss).map(|k| first + k / ss * bw + k % ss).filter(|i| near_v[*i] != u32::MAX) {
                                let d = px[i];
                                let d = if d[3] == 0.0 { back_px(i % bw, sy0 + i / bw).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { d };
                                let whole = a + d[3] * (1.0 - a);
                                px[i] = [0, 1, 2, 3].map(|c| if c == 3 { whole } else { (col[c] * a + d[c] * d[3] * (1.0 - a)) / whole.max(1e-6) });
                            }
                        }
                    }
                }
            }
            for clear in [false, true] {
                if again && !clear {
                    continue;
                }
                for si in bins[b0 / band][clear as usize].iter().map(|i| *i as usize) {
                    let sb = &subs[si];
                    if clear && glassy(sb.who as usize) {
                        continue;
                    }
                    let fl = whole(sb);
                    let scr = sb.scr;
                    let area = sb.area;
                    let x0 = scr.iter().map(|s| s[0]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
                    let x1 = (scr.iter().map(|s| s[0]).fold(f32::MIN, f32::max).ceil() as isize).min(bw as isize - 1);
                    let y0 = (sb.low.floor().max(0.0) as usize).max(sy0);
                    let y1 = (sb.high.ceil() as isize).min(sy1 as isize - 1);
                    if x1 < 0 || y1 < y0 as isize {
                        continue;
                    }
                    let inv = 1.0 / area;
                    let pull = if self.things[sb.who as usize].ground { 1.0 / 1.0003 } else { 1.0 };
                    let close = scr.map(|v| pull / v[2]);
                    let step = slope(&scr, inv, close);
                    let rows = Rows::new(&scr, inv);
                    let mat = mat_of(sb.who as usize, sb.mat);
                    let holes = mat.cut.is_some();
                    for y in y0..=y1 as usize {
                        let Some((xa, xb)) = rows.at(&scr, inv, y as f32 + 0.5, x0, x1 as usize) else { continue };
                        let from = dot(weights(&scr, inv, xa as f32 + 0.5, y as f32 + 0.5), close);
                        let start = (y - sy0) * bw;
                        if !clear && !holes {
                            if let Some(level) = desk.level.filter(|_| xb - xa >= 8) {
                                wide::bury(level, &mut z[start + xa..=start + xb], &mut vis[start + xa..=start + xb], from, step, si as u32);
                                continue;
                            }
                            for ((i, z), v) in z[start + xa..=start + xb].iter_mut().enumerate().zip(&mut vis[start + xa..=start + xb]) {
                                let d = from + step * i as f32;
                                let nearer = d > *z;
                                *z = if nearer { d } else { *z };
                                *v = if nearer { si as u32 } else { *v };
                            }
                            continue;
                        }
                        for x in xa..=xb {
                            let depth = from + step * (x - xa) as f32;
                            let i = start + x;
                            if depth <= z[i] {
                                continue;
                            }
                            let k = share(si as u32, x as f32 + 0.5, y as f32 + 0.5);
                            let Some(mut alpha) = alpha_at(sb, k) else { continue };
                            if !clear {
                                z[i] = depth;
                                vis[i] = si as u32;
                                continue;
                            }
                            let round = &self.things[sb.who as usize];
                            if round.night || round.air > 0.0 {
                                let mix = |v: [V3; 3]| [0, 1, 2].map(|c| v[0][c] * k[0] + v[1][c] * k[1] + v[2][c] * k[2]);
                                let n = norm(mix(fl.n));
                                let day = dot(n, air.sun);
                                if round.night {
                                    alpha *= smooth(0.1, -0.15, day);
                                }
                                if round.air > 0.0 {
                                    let own = tints[sb.who as usize].map_or(mat.color, |x| x.0);
                                    let col = if mat.glow { own.map(|v| v * mat.lift()) } else { [0, 1, 2].map(|c| own[c] * air.sunlight[c]) };
                                    let a = alpha * fades[sb.who as usize] * veil(dot(n, norm(sub(eye, mix(fl.p)))).max(0.0), round.air) * if mat.glow { 1.0 } else { smooth(-0.35, 0.45, day) };
                                    let d = px[i];
                                    let d = if d[3] == 0.0 { back_px(x, y).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { d };
                                    let whole = a + d[3] * (1.0 - a);
                                    px[i] = [0, 1, 2, 3].map(|c| if c == 3 { whole } else { (col[c] * a + d[c] * d[3] * (1.0 - a)) / whole.max(1e-6) });
                                    continue;
                                }
                            }
                            let (cell, held) = (((y / ss) as u32, si as u32), &mut held_px[x / ss]);
                            if held.0 != cell {
                                let k = if self.things[sb.who as usize].coarse {
                                    k
                                } else {
                                    let (mut mx, mut my, mut n) = (0.0f32, 0.0f32, 0.0f32);
                                    for s in 0..ss * ss {
                                        let (u, v) = ((x / ss * ss + s % ss) as f32 + 0.5, (y / ss * ss + s / ss) as f32 + 0.5);
                                        if weights(&scr, inv, u, v).iter().all(|w| *w >= 0.0) {
                                            (mx, my, n) = (mx + u, my + v, n + 1.0);
                                        }
                                    }
                                    if n > 0.0 { share(si as u32, mx / n, my / n) } else { k }
                                };
                                *held = (cell, shade(sb, k, None));
                            }
                            let (col, gloss, facing) = held.1;
                            let fade = fades[sb.who as usize];
                            let solid = !mat_of(sb.who as usize, sb.mat).blend;
                            if solid && fade < 1.0 && self.things[sb.who as usize].emit.is_none() {
                                let mix = |v: [V3; 3]| [0, 1, 2].map(|c| v[0][c] * k[0] + v[1][c] * k[1] + v[2][c] * k[2]);
                                if dot(mix(fl.n), sub(eye, mix(fl.p))) < 0.0 {
                                    continue;
                                }
                            }
                            let gloss = gloss.map(|g| g * fade);
                            let puff = (self.things[sb.who as usize].emit.is_some() || self.things[sb.who as usize].soft) && gloss.iter().all(|g| *g < 0.05);
                            let mat = mat_of(sb.who as usize, sb.mat);
                            if mat.glow {
                                let th = &self.things[sb.who as usize];
                                let cover = if th.emit.is_some() || th.flame.is_some() { 0.0 } else { 1.0 - (1.0 - smooth(0.95, 0.99, alpha * fade)).powi(2) };
                                let a = alpha * fade * power(facing, 0.8);
                                let a = a + (alpha * fade - a) * cover;
                                let d = px[i];
                                let d = if d[3] == 0.0 { back_px(x, y).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { d };
                                let under = d[3] * (1.0 - cover);
                                let na = (under + a).min(1.0);
                                px[i] = [0, 1, 2, 3].map(|c| if c == 3 { na } else { (d[c] * under + col[c] * a) / na.max(1e-6) });
                                if glowing && !again {
                                    shut[y / ss * w + x / ss] += cover / (ss * ss) as f32;
                                    let cell = &mut halo[y / ss / 8 * hw + x / ss / 8];
                                    (0..3).for_each(|c| cell[c] += col[c] * a * loud[sb.who as usize] / (ss * ss) as f32 / 64.0);
                                }
                                continue;
                            }
                            let edge = power(1.0 - facing, 1.6);
                            let plain = col;
                            let (a, col) = if puff { (alpha * if fl.uv[0][0] > 0.5 && self.things[sb.who as usize].emit.is_some() {
                                let q = [0, 1, 2].map(|c| fl.rest[0][c] * k[0] + fl.rest[1][c] * k[1] + fl.rest[2][c] * k[2]);
                                power(facing, 2.6) * (0.75 + 0.9 * noise(q) + 0.35 * noise(mul(q, 2.3))).clamp(0.0, 1.4)
                            } else {
                                power(facing, 1.8)
                            }, col) } else if solid || self.things[sb.who as usize].mirror || mat.texture.as_ref().is_some_and(|x| x.a.is_some()) { (alpha, col) } else { (alpha + (1.0 - alpha) * edge * 0.85, col.map(|v| v * (1.0 - 0.7 * edge))) };
                            let clear_glass = alpha < 0.45 && !puff && is_lens(sb) && self.things[sb.who as usize].shine.unwrap_or(0.0) >= 0.9 && mat.color.iter().all(|c| *c > 0.6);
                            let a = a * fade * if clear_glass { 0.3 } else { 1.0 };
                            let lens = !puff && alpha < 0.8 && is_lens(sb);
                            let block = self.things[sb.who as usize].block;
                            let (a, col) = if lens && block > 0 {
                                let line = seam(fl, k, block == 2);
                                let body = if alpha < 0.45 { alpha * 0.35 } else { alpha };
                                let w = body + (1.0 - body) * edge * 0.7;
                                let w = w + (1.0 - w) * line * 0.6;
                                let full = w + (1.0 - w) * 0.1;
                                (full * fade, plain.map(|v| (v * (1.0 + 0.6 * line) + 0.12 * line) * w / full))
                            } else {
                                (a, col)
                            };
                            let mut d = px[i];
                            if d[3] == 0.0 {
                                if let Some(b) = back_px(x, y) {
                                    d = [b[0], b[1], b[2], 1.0];
                                }
                            }
                            if !solids.is_empty() && d[3] >= 0.999 {
                                let row = start..start + bw;
                                let at = |gx: usize| {
                                    let v = solids[row.start + gx];
                                    if v[3] == 0.0 { back_px(gx, y).unwrap_or([v[0], v[1], v[2]]) } else { [v[0], v[1], v[2]] }
                                };
                                if seen[i][3] < 0.0 {
                                    let b = at(x);
                                    seen[i] = [b[0], b[1], b[2], 1.0];
                                }
                                if lens {
                                    let n = norm([0, 1, 2].map(|c| fl.n[0][c] * k[0] + fl.n[1][c] * k[1] + fl.n[2][c] * k[2]));
                                    let gx = (x as f32 - dot(n, right) * bw as f32 * 0.035).clamp(0.0, bw as f32 - 1.001);
                                    let (g0, part) = (gx as usize, gx.fract());
                                    let (l, r) = (at(g0), at(g0 + 1));
                                    let bent = [0, 1, 2].map(|c| l[c] + (r[c] - l[c]) * part);
                                    let left = seen[i][3];
                                    (0..3).for_each(|c| d[c] = (d[c] + (bent[c] - seen[i][c]) * left).max(0.0));
                                    seen[i] = [bent[0], bent[1], bent[2], left];
                                }
                                seen[i][3] *= 1.0 - a;
                            }
                            let oa = a + d[3] * (1.0 - a);
                            let na = oa + (1.0 - oa) * gloss[0].max(gloss[1]).max(gloss[2]).clamp(0.0, 1.0);
                            px[i] = [0, 1, 2, 3].map(|c| if c == 3 { na } else { (col[c] * a + d[c] * d[3] * (1.0 - a) + gloss[c]) / na.max(1e-6) });
                        }
                    }
                }
                if clear {
                    continue;
                }
                let lenses = bins[b0 / band][1].iter().any(|i| is_lens(&subs[*i as usize]));
                let mut ready = vec![false; w * (b1 - b0)];
                let spot = |x: usize, y: usize| ((y - b0) * ss) * bw + x * ss;
                let wide8 = w.div_ceil(8);
                let patches: Vec<Option<Patch>> = (0..wide8 * (b1 - b0).div_ceil(8)).map(|i| {
                    let (bx, by) = (i % wide8 * 8, b0 + i / wide8 * 8);
                    if bx + 8 > w || by + 8 > b1 {
                        return None;
                    }
                    let at = [(0, 0), (7, 0), (0, 7), (7, 7), (4, 4)].map(|(x, y)| spot(bx + x, by + y));
                    let id = at.map(|a| vis[a]);
                    if id.contains(&u32::MAX) {
                        return None;
                    }
                    let who = subs[id[0] as usize].who;
                    if mat_of(who as usize, subs[id[0] as usize].mat).glow || id.iter().any(|v| subs[*v as usize].who != who) {
                        return None;
                    }
                    let near = at.map(|a| z[a]);
                    let half = 4.0 / 7.0;
                    let lay = |v: [f32; 5]| (v[0] * (1.0 - half) + v[1] * half) * (1.0 - half) + (v[2] * (1.0 - half) + v[3] * half) * half;
                    if (lay(near) - near[4]).abs() > near[4] * 0.002 {
                        return None;
                    }
                    let mid = ss as f32 / 2.0;
                    let on: [(V3, V3); 5] = std::array::from_fn(|k| {
                        let (x, y) = [(0, 0), (7, 0), (0, 7), (7, 7), (4, 4)][k];
                        spot_of(&subs[id[k] as usize], share(id[k], ((bx + x) * ss) as f32 + mid, ((by + y) * ss) as f32 + mid))
                    });
                    if on.iter().any(|o| dot(o.1, on[4].1) < 0.98) {
                        return None;
                    }
                    let got = on.map(|(p, n)| cover(p, n, 1.0));
                    let mut soft = [got[0], got[1], got[2], got[3]];
                    let drawn = soft[0].mix(&soft[1], half).mix(&soft[2].mix(&soft[3], half), half);
                    if drawn.far(&got[4]) > 0.015 {
                        return None;
                    }
                    let round = on.iter().map(|o| dot(sub(o.0, on[4].0), sub(o.0, on[4].0))).fold(0.0, f32::max).sqrt();
                    let lit = shadow.as_ref().map_or(Some(1.0), |s| s.calm(on[4].0, sunny(who, on[4].1), round)).map(|v| v + (1.0 - v) * faint);
                    let mut even = lit.is_some();
                    if let Some(v) = lit {
                        soft.iter_mut().for_each(|s| s.lit = v);
                    } else {
                        let mid = lit_at(on[4].0, sunny(who, on[4].1), true);
                        let close = shadow.as_ref().is_some_and(|s| s.reach * 8.0 > round * s.size as f32);
                        let between = mid > faint + 0.02 && mid < 0.98;
                        if close || between {
                            (0..4).for_each(|i| soft[i].lit = lit_at(on[i].0, sunny(who, on[i].1), true));
                            even = if between {
                                (soft[0].mix(&soft[1], half).mix(&soft[2].mix(&soft[3], half), half).lit - mid).abs() < 0.018
                            } else {
                                soft.iter().all(|s| (s.lit - mid).abs() < 0.002)
                            };
                        }
                    }
                    Some(Patch { who, z: [near[0], near[1], near[2], near[3]], soft, even })
                }).collect();
                let known = |x: usize, y: usize, at: usize, sb: &Sub| -> Option<(Soft, bool)> {
                    let p = patches[(y - b0) / 8 * wide8 + x / 8].as_ref().filter(|p| p.who == sb.who)?;
                    let (u, v) = ((x % 8) as f32 / 7.0, (y % 8) as f32 / 7.0);
                    let near = (p.z[0] * (1.0 - u) + p.z[1] * u) * (1.0 - v) + (p.z[2] * (1.0 - u) + p.z[3] * u) * v;
                    if (z[at] - near).abs() > near * 0.002 {
                        return None;
                    }
                    let s = p.soft[0].mix(&p.soft[1], u).mix(&p.soft[2].mix(&p.soft[3], u), v);
                    Some((s, p.even))
                };
                let sensed = |x: usize, y: usize, at: usize, sb: &Sub, k: [f32; 3]| -> Soft {
                    match known(x, y, at, sb) {
                        Some((s, true)) => s,
                        Some((s, false)) => {
                            let (wp, n) = spot_of(sb, k);
                            Soft { lit: lit_at(wp, sunny(sb.who, n), true), ..s }
                        }
                        None => soft(sb, k),
                    }
                };
                let colour = |q: &wide::Want| -> V3 {
                    let (col, gloss, _) = shade(&subs[q.id as usize], q.k, Some(q.soft));
                    add(col, gloss)
                };
                let mut five = |q: [wide::Want; 5]| -> [V3; 5] {
                    if desk.takes(&subs[q[0].id as usize]) {
                        desk.shade(&q, &mut got);
                        std::array::from_fn(|i| got[i])
                    } else {
                        std::array::from_fn(|i| colour(&q[i]))
                    }
                };
                for (i, _) in patches.iter().enumerate().filter(|(_, p)| p.as_ref().is_some_and(|p| p.even)) {
                    let (bx, by) = (i % wide8 * 8, b0 + i / wide8 * 8);
                    let first = spot(bx, by);
                    let id = vis[first];
                    let sb = &subs[id as usize];
                    if !plain(sb) || (0..8 * ss).any(|j| vis[first + j * bw..first + j * bw + 8 * ss].iter().fold(0, |a, v| a | (v ^ id)) != 0) {
                        continue;
                    }
                    let half = ss as f32 / 2.0;
                    let ask = |x: usize, y: usize| -> wide::Want {
                        let k = share(id, ((bx + x) * ss) as f32 + half, ((by + y) * ss) as f32 + half);
                        wide::Want { id, k, soft: sensed(bx + x, by + y, spot(bx + x, by + y), sb, k) }
                    };
                    let [c @ .., mid] = five([ask(0, 0), ask(7, 0), ask(0, 7), ask(7, 7), ask(4, 4)]);
                    let far = |k: usize| c.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[k]), h.max(v[k])));
                    if (0..3).any(|k| { let (lo, hi) = far(k); hi - lo > 0.003 + 0.06 * lo.abs() }) {
                        continue;
                    }
                    let blend = |x: usize, y: usize, k: usize| {
                        let (u, v) = (x as f32 / 7.0, y as f32 / 7.0);
                        (c[0][k] * (1.0 - u) + c[1][k] * u) * (1.0 - v) + (c[2][k] * (1.0 - u) + c[3][k] * u) * v
                    };
                    if (0..3).any(|k| (mid[k] - blend(4, 4, k)).abs() > 0.0004 + 0.004 * mid[k].abs()) {
                        continue;
                    }
                    for y in 0..8 {
                        for x in 0..8 {
                            let v = [blend(x, y, 0), blend(x, y, 1), blend(x, y, 2), 1.0];
                            let i = spot(bx + x, by + y);
                            (0..ss).for_each(|s| px[i + s * bw..i + s * bw + ss].fill(v));
                        }
                        ready[(by + y - b0) * w + bx..(by + y - b0) * w + bx + 8].fill(true);
                    }
                }
                for ty in (b0..(b1 + 1).saturating_sub(4)).step_by(4) {
                    for tx in (0..(w + 1).saturating_sub(4)).step_by(4) {
                        let first = spot(tx, ty);
                        let id = vis[first];
                        if id == u32::MAX || ready[(ty - b0) * w + tx] {
                            continue;
                        }
                        let own = &subs[id as usize];
                        let one = (0..4 * ss).all(|j| vis[first + j * bw..first + j * bw + 4 * ss].iter().fold(0, |a, v| a | (v ^ id)) == 0);
                        let even_skin = plain(own);
                        if !one {
                            let th = &self.things[own.who as usize];
                            if th.sea.is_some() || th.flame.is_some() || mat_of(own.who as usize, own.mat).texture.is_some() {
                                continue;
                            }
                            let side = 4 * ss - 1;
                            let (z0, zx, zy) = (z[first], (z[first + side] - z[first]) / side as f32, (z[first + side * bw] - z[first]) / side as f32);
                            let whole_n = |t: &Lit| norm(add(t.n[0], add(t.n[1], t.n[2])));
                            let lead = whole_n(whole(own));
                            let mut last = id;
                            let joined = (0..4 * ss).all(|j| {
                                (0..4 * ss).all(|i| {
                                    let at = first + j * bw + i;
                                    let v = vis[at];
                                    if v != last {
                                        if v == u32::MAX {
                                            return false;
                                        }
                                        let q = &subs[v as usize];
                                        if q.who != own.who || q.mat != own.mat || dot(whole_n(whole(q)), lead) < 0.96 {
                                            return false;
                                        }
                                        last = v;
                                    }
                                    (z[at] - z0 - zx * i as f32 - zy * j as f32).abs() < z0 * 0.002
                                })
                            });
                            if !joined {
                                continue;
                            }
                        } else if !even_skin && (self.things[own.who as usize].sea.is_some() || self.things[own.who as usize].flame.is_some()) {
                            continue;
                        }
                        let place = |x: usize, y: usize| {
                            let v = vis[spot(tx + x, ty + y)];
                            (v, share(v, ((tx + x) * ss) as f32 + ss as f32 / 2.0, ((ty + y) * ss) as f32 + ss as f32 / 2.0))
                        };
                        if !even_skin {
                            let at = |x: usize, y: usize| {
                                let (v, k) = place(x, y);
                                sensed(tx + x, ty + y, spot(tx + x, ty + y), &subs[v as usize], k)
                            };
                            let c = [at(0, 0), at(3, 0), at(0, 3), at(3, 3)];
                            let blend = |x: usize, y: usize| c[0].mix(&c[1], x as f32 / 3.0).mix(&c[2].mix(&c[3], x as f32 / 3.0), y as f32 / 3.0);
                            if c.iter().any(|v| v.far(&c[0]) > 0.2) || at(1, 2).far(&blend(1, 2)) > 0.012 {
                                continue;
                            }
                            wants.clear();
                            wants.extend((0..16).map(|i| {
                                let (id, k) = place(i % 4, i / 4);
                                wide::Want { id, k, soft: blend(i % 4, i / 4) }
                            }));
                            let whole = desk.takes(own);
                            if whole {
                                desk.shade(&wants, &mut tones);
                            }
                            for y in 0..4 {
                                for x in 0..4 {
                                    let c = if whole { tones[y * 4 + x] } else { colour(&wants[y * 4 + x]) };
                                    let v = [c[0], c[1], c[2], 1.0];
                                    let i = spot(tx + x, ty + y);
                                    for j in (0..ss * ss).map(|s| i + s / ss * bw + s % ss) {
                                        px[j] = v;
                                    }
                                    ready[(ty + y - b0) * w + tx + x] = true;
                                }
                            }
                            continue;
                        }
                        let ask = |x: usize, y: usize| -> wide::Want {
                            let (id, k) = place(x, y);
                            wide::Want { id, k, soft: sensed(tx + x, ty + y, spot(tx + x, ty + y), &subs[id as usize], k) }
                        };
                        let [c @ .., mid] = five([ask(0, 0), ask(3, 0), ask(0, 3), ask(3, 3), ask(1, 2)]);
                        let even = (0..3).all(|k| {
                            let (lo, hi) = c.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[k]), h.max(v[k])));
                            hi - lo <= 0.003 + 0.06 * lo.abs()
                        });
                        let mut hold = |x: usize, y: usize, c: [f32; 3]| {
                            let i = spot(tx + x, ty + y);
                            let id = vis[i];
                            if (0..ss * ss).all(|s| vis[i + s / ss * bw + s % ss] == id) {
                                (0..ss * ss).for_each(|s| px[i + s / ss * bw + s % ss] = [c[0], c[1], c[2], 1.0]);
                                ready[(ty + y - b0) * w + tx + x] = true;
                            }
                        };
                        if !even {
                            [(0, 0), (3, 0), (0, 3), (3, 3)].iter().zip(c).for_each(|((x, y), c)| hold(*x, *y, c));
                            continue;
                        }
                        let blend = |x: usize, y: usize, k: usize| {
                            let (u, v) = (x as f32 / 3.0, y as f32 / 3.0);
                            (c[0][k] * (1.0 - u) + c[1][k] * u) * (1.0 - v) + (c[2][k] * (1.0 - u) + c[3][k] * u) * v
                        };
                        if (0..3).any(|k| (mid[k] - blend(1, 2, k)).abs() > 0.0005 + 0.006 * mid[k].abs()) {
                            [(0, 0), (3, 0), (0, 3), (3, 3), (1, 2)].iter().zip([c[0], c[1], c[2], c[3], mid]).for_each(|((x, y), c)| hold(*x, *y, c));
                            continue;
                        }
                        for y in 0..4 {
                            for x in 0..4 {
                                let v = [blend(x, y, 0), blend(x, y, 1), blend(x, y, 2), 1.0];
                                let i = spot(tx + x, ty + y);
                                for j in (0..ss * ss).map(|s| i + s / ss * bw + s % ss) {
                                    px[j] = v;
                                }
                                ready[(ty + y - b0) * w + tx + x] = true;
                            }
                        }
                    }
                }
                nearby.fill(None);
                for y in b0..b1 {
                    for x in 0..w {
                        if ready[(y - b0) * w + x] {
                            continue;
                        }
                        let all = ss * ss;
                        let spots: [usize; 16] = std::array::from_fn(|s| ((y - b0) * ss + s / ss) * bw + x * ss + s % ss);
                        let mut done = [false; 16];
                        for a in 0..all {
                            let id = vis[spots[a]];
                            if done[a] || id == u32::MAX {
                                continue;
                            }
                            let (mut mx, mut my, mut n) = (0.0f32, 0.0f32, 0.0f32);
                            for b in a..all {
                                if vis[spots[b]] == id {
                                    done[b] = true;
                                    mx += (x * ss + b % ss) as f32 + 0.5;
                                    my += (y * ss + b / ss) as f32 + 0.5;
                                    n += 1.0;
                                }
                            }
                            let (sb, k) = (&subs[id as usize], share(id, mx / n, my / n));
                            let given = match known(x, y, spots[a], sb) {
                                Some((s, true)) => s,
                                other => {
                                    let (wp, wn) = spot_of(sb, k);
                                    let lit = lit_at(wp, sunny(sb.who, wn), other.is_some());
                                    let kept = &mut nearby[x / 2];
                                    match (other, *kept) {
                                        (Some((s, _)), _) => Soft { lit, ..s },
                                        (None, Some(c)) if c.row == y / 2 && c.who == sb.who && dot(c.n, wn) > 0.985 && dot(sub(c.p, wp), sub(c.p, wp)) < self.cell * self.cell * 0.04 => Soft { lit, ..c.soft },
                                        _ => {
                                            let soft = cover(wp, wn, lit);
                                            *kept = Some(Nearby { row: y / 2, who: sb.who, p: wp, n: wn, soft });
                                            soft
                                        }
                                    }
                                }
                            };
                            let want = wide::Want { id, k, soft: given };
                            let mask = (a..all).filter(|b| vis[spots[*b]] == id).fold(0u16, |m, b| m | 1 << b);
                            let mut fill = |first: usize, mask: u16, c: V3| (0..all).filter(|b| mask >> b & 1 == 1).for_each(|b| px[first + b / ss * bw + b % ss] = [c[0], c[1], c[2], 1.0]);
                            if !desk.takes(sb) {
                                fill(spots[0], mask, colour(&want));
                                continue;
                            }
                            let q = wide::Queue::of(&mut waiting, sb);
                            q.wants.push(want);
                            q.to.push((spots[0], mask));
                            if q.wants.len() == 8 {
                                desk.shade(&q.wants, &mut tones);
                                q.to.iter().zip(&tones).for_each(|((first, mask), c)| fill(*first, *mask, *c));
                                q.wants.clear();
                                q.to.clear();
                            }
                        }
                    }
                }
                for q in waiting.drain(..) {
                    desk.shade(&q.wants, &mut tones);
                    for ((first, mask), c) in q.to.iter().zip(&tones) {
                        (0..ss * ss).filter(|b| mask >> b & 1 == 1).for_each(|b| px[first + b / ss * bw + b % ss] = [c[0], c[1], c[2], 1.0]);
                    }
                }
                if panes.is_some() {
                    for y in b0..b1 {
                        for x in 0..w {
                            let first = (y - b0) * ss * bw + x * ss;
                            if px[first][3] == 1.0 && (1..ss * ss).all(|k| px[first + k / ss * bw + k % ss] == px[first]) {
                                let p = px[first];
                                behind[y * w + x] = [p[0], p[1], p[2], z[first]];
                                continue;
                            }
                            let (mut c, mut n, mut far) = ([0.0f32; 3], 0.0f32, 0.0f32);
                            for k in 0..ss * ss {
                                let i = first + k / ss * bw + k % ss;
                                let p = px[i];
                                let p = if p[3] == 0.0 { back_px(x * ss + k % ss, y * ss + k / ss).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { p };
                                (0..3).for_each(|k| c[k] += p[k] * p[3]);
                                n += p[3];
                                far = far.max(z[i]);
                            }
                            behind[y * w + x] = [c[0] / n.max(1e-6), c[1] / n.max(1e-6), c[2] / n.max(1e-6), far];
                        }
                    }
                    if let Some((a, b)) = reach[b0 / band] {
                        let size = (b - a) * ss * (sy1 - sy0);
                        let (mut p, mut d, mut v): Kept = (Vec::with_capacity(size), Vec::with_capacity(size), Vec::with_capacity(size));
                        for y in 0..sy1 - sy0 {
                            let cut = y * bw + a * ss..y * bw + b * ss;
                            p.extend_from_slice(&px[cut.clone()]);
                            d.extend_from_slice(&z[cut.clone()]);
                            v.extend_from_slice(&vis[cut]);
                        }
                        stash[b0 / band] = Some((p, d, v));
                    }
                }
                if lenses {
                    solids.extend_from_slice(&px);
                    seen.clear();
                    seen.resize(px.len(), [0.0, 0.0, 0.0, -1.0]);
                }
            }
            for y in b0..b1 {
                let mut last: Option<([f32; 2], [f32; 3])> = None;
                rest.clear();
                if !deep.is_empty() {
                    for (x, v) in deep[y * w..(y + 1) * w].iter_mut().enumerate() {
                        let first = (y - b0) * ss * bw + x * ss;
                        *v = (0..ss * ss).map(|k| z[first + k / ss * bw + k % ss]).fold(0.0, f32::max);
                    }
                }
                match desk.level.filter(|_| ss == 2 && !beams) {
                    Some(level) => {
                        let row = (y - b0) * ss * bw;
                        let cut = [0, bw].map(|d| row + d + x_from * ss..row + d + x_to * ss);
                        let line = wide::Line { px: [&px[cut[0].clone()], &px[cut[1].clone()]], vis: [&vis[cut[0].clone()], &vis[cut[1].clone()]], from: x_from };
                        let marks = if glowing { &mut kept[y * w + x_from..y * w + x_to] } else { &mut [] };
                        finish.line(level, &line, &mut out[(y * w + x_from) * 4..(y * w + x_to) * 4], marks, &mut rest);
                    }
                    None => rest.extend(x_from..x_to),
                }
                for &x in &rest {
                    let mut acc = [0.0f32; 4];
                    let first = ((y - b0) * ss) * bw + x * ss;
                    let each = 1.0 / (ss * ss) as f32;
                    let bare = air.stars <= 0.0 && (0..ss * ss).all(|k| px[first + k / ss * bw + k % ss][3] == 0.0);
                    if bare {
                        if let Some(b) = back_at((x * ss) as f32 + ss as f32 / 2.0, (y * ss) as f32 + ss as f32 / 2.0) {
                            acc = [b[0], b[1], b[2], 1.0].map(|v| v / each);
                        }
                    }
                    if glowing {
                        let mut own = 0.0f32;
                        for k in (0..ss * ss).map(|k| k / ss * bw + k % ss) {
                            let id = vis[first + k];
                            if id == u32::MAX {
                                continue;
                            }
                            let sb = &subs[id as usize];
                            let mat = mat_of(sb.who as usize, sb.mat);
                            own += each * if mat.glow { 1.0 } else { 0.36 };
                            if mat.glow && !again {
                                let k = loud[sb.who as usize] * mat.halo();
                                let cell = &mut halo[y / 8 * hw + x / 8];
                                let c = px[first];
                                (0..3).for_each(|i| cell[i] += c[i] * k * each / 64.0);
                            }
                        }
                        kept[y * w + x] = (own * 255.0) as u8;
                    }
                    let alike = !bare && px[first][3] == 1.0 && (1..ss * ss).all(|k| px[first + k / ss * bw + k % ss] == px[first]);
                    if alike {
                        acc = px[first].map(|v| v / each);
                    }
                    for dy in 0..if bare || alike { 0 } else { ss } {
                        for dx in 0..ss {
                            let p = px[((y - b0) * ss + dy) * bw + x * ss + dx];
                            let p = if p[3] == 0.0 { back_px(x * ss + dx, y * ss + dy).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { p };
                            (0..4).for_each(|c| acc[c] += if c < 3 { p[c] * p[3] } else { p[3] });
                        }
                    }
                    let n = (ss * ss) as f32;
                    if beams {
                        let nx = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                        let ny = 1.0 - (y as f32 + 0.5) / h as f32 * 2.0;
                        let d = add(fwd, add(mul(right, nx * aspect / f), mul(up, ny / f)));
                        let ends = [0, ss - 1].map(|k| (1.0 / z[((y - b0) * ss + k) * bw + x * ss + k]).min(1e4));
                        let mut glow = [0.0f32; 3];
                        let same = last.filter(|(e, _)| x % 2 == 1 && (0..2).all(|k| (e[k] - ends[k]).abs() < e[k] * 0.01));
                        if let Some((_, g)) = same {
                            glow = g;
                        }
                        for l in lamps.iter().filter(|_| same.is_none()) {
                            let k = if (ends[0] - ends[1]).abs() < ends[0] * 0.05 { l.beam(eye, d, ends[0]) } else { (l.beam(eye, d, ends[0]) + l.beam(eye, d, ends[1])) * 0.5 };
                            (0..3).for_each(|c| glow[c] += l.c[c] * k);
                        }
                        last = Some((ends, glow));
                        let top = glow.iter().cloned().fold(0.0, f32::max);
                        if top > 0.0 {
                            let a = acc[3] / n;
                            acc[3] = (a + (1.0 - a) * top.min(1.0)) * n;
                            (0..3).for_each(|c| acc[c] += glow[c] * n);
                        }
                    }
                    let a = acc[3] / n;
                    let o = (y * w + x) * 4;
                    for c in 0..3 {
                        out[o + c] = if a > 0.0 { table[((acc[c] / n / a * 0.25).clamp(0.0, 1.0).sqrt() * 16384.0 + 0.5) as usize] } else { 0 };
                    }
                    out[o + 3] = (a * 255.0 + 0.5) as u8;
                }
            }
        }
        if glowing {
            kept.iter_mut().zip(&shut).for_each(|(k, s)| *k = (*k).max((s.min(1.0) * 255.0) as u8));
            bloom(&mut out, &kept, halo, [w, h, hw, hh], 1.0 - 0.6 * bright.min(1.0));
        }
        if let Some(l) = &lens {
            lens::soften(&mut out, &outlined(&deep, l), w, h, l);
        }
        if let Some(f) = far {
            *f.lock().unwrap() = deep;
        }
        out
    }

    fn studio(&self, air: &Air, bright: f32, rig: &Rig, r: V3, shine: f32) -> [f32; 3] {
        let blur = (1.0 - shine).clamp(0.0, 1.0);
        let up = r[1];
        let horizon = smooth(-0.04 - 0.2 * blur, 0.1 + 0.2 * blur, up);
        let Rig { key, side, home, lamp } = *rig;
        let soft = 0.04 + 0.25 * blur;
        let k1 = smooth(0.9 - soft, 0.95, dot(r, key)) * 3.2;
        let k2 = smooth(0.93 - soft, 0.97, dot(r, side)) * 1.6;
        let far = ((up - 0.5) / (0.05 + 0.2 * blur)).powi(2);
        let strip = if far > 12.0 { 0.0 } else { grown(-far) * smooth(0.75, 0.35, r[0].abs()) * 1.2 };
        let az = r[0].atan2(r[2]);
        let turn = std::f32::consts::TAU;
        let wrap = |d: f32| {
            let d = if d > turn / 2.0 { d - turn } else { d };
            let d = if d < -turn / 2.0 { d + turn } else { d };
            if d < -turn / 2.0 { d + turn } else { d }
        };
        let tall = smooth(0.75, 0.45, up.abs());
        let w = 0.07 + 0.25 * blur;
        let bar = |at: f32, w: f32| {
            let k = (wrap(az - home - at) / w).powi(2);
            if k > 9.0 || tall <= 0.0 && up.abs() > 0.95 { 0.0 } else { grown(-k) }
        };
        let strips = (bar(0.9, w) * 2.4 + bar(-1.7, w) * 1.4 + bar(-0.5, w + 0.42) * 0.5) * tall;
        let lift = 0.2 + 0.5 * power(up.max(0.0), 0.7) + 0.35 * bright.min(1.0);
        let flag = 1.0 - (0.5 * bright.min(1.0) + 0.1) * bar(0.3, 0.16 + 0.3 * blur).max(bar(-2.4, 0.4 + 0.3 * blur)) * smooth(0.95, 0.6, up.abs());
        let seen = air.zenith.map(|z| {
            let k = smooth(0.0, 0.6, up);
            [0, 1, 2].map(|c| air.horizon[c] + (z[c] - air.horizon[c]) * k)
        });
        [0, 1, 2].map(|c| {
            let low = air.ground[c] * (0.2 + 0.3 * bright.min(1.0));
            let high = seen.map_or(lamp[c] * lift, |s| s[c] * 0.75 + lamp[c] * lift * 0.35);
            low + (high * flag - low) * horizon + lamp[c] * (k1 + k2 + strip) * horizon.max(0.15) + lamp[c] * strips
        })
    }

    fn view(&self, t: f64, w: usize, h: usize) -> View {
        self.view_by(t, w, h, &keep::Twist::default())
    }

    fn stand(&self, t: f64, f: f32, aspect: f32, shots: &[Shot], lift: f32) -> View {
        let (eye, look, focus) = match shots.iter().rposition(|s| t >= s.at).or((!shots.is_empty()).then_some(0)) {
            Some(k) => {
                let mut a = self.aim(shots, k, t, f, aspect);
                let s = &shots[k];
                if k > 0 && t < s.at + s.time {
                    let b = self.aim(shots, k - 1, t, f, aspect);
                    let u = ((t - s.at) / s.time) as f32;
                    let u = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
                    if s.fly.is_some() || shots[k - 1].fly.is_some() {
                        a[3] -= ((a[3] - b[3]) / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                    }
                    a = std::array::from_fn(|i| b[i] + (a[i] - b[i]) * u);
                }
                let (right, up, fwd) = axes(a[3], a[4]);
                let focus = [a[0], a[1], a[2]];
                let look = add(focus, add(mul(right, a[6]), mul(up, a[7])));
                (sub(look, mul(fwd, a[5])), look, focus)
            }
            None => {
                let mut eye: V3 = [0, 1, 2].map(|i| self.camera[i].at(t));
                let mut look: V3 = [0, 1, 2].map(|i| self.look[i].at(t));
                eye[1] += lift;
                look[1] += lift;
                if let Some(o) = self.orbit {
                    let a = (t / o * std::f64::consts::TAU) as f32;
                    let r = ((eye[0] - look[0]).powi(2) + (eye[2] - look[2]).powi(2)).sqrt();
                    let a0 = (eye[0] - look[0]).atan2(eye[2] - look[2]);
                    eye = [look[0] + r * (a0 + a).sin(), eye[1], look[2] + r * (a0 + a).cos()];
                } else if let Some((d, long)) = self.drift {
                    let (s, c) = (d * (long / 2.0 - t) as f32).to_radians().sin_cos();
                    let (x, z) = (eye[0] - look[0], eye[2] - look[2]);
                    eye = [look[0] + x * c + z * s, eye[1], look[2] + z * c - x * s];
                }
                (eye, look, look)
            }
        };
        let fwd = norm(sub(look, eye));
        let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
        View { eye, focus, fwd, right, up: cross(right, fwd), f, aspect }
    }

    fn aim(&self, shots: &[Shot], k: usize, t: f64, f: f32, aspect: f32) -> [f32; 8] {
        let s = &shots[k];
        let end = shots.get(k + 1).map_or(s.end, |n| n.at + n.time);
        let t = t.clamp(s.at, end.max(s.at));
        if let Some(r) = &s.fly {
            return self.flown(s, r, t, f, aspect);
        }
        let gone = ((t - s.at) / (end - s.at).max(1e-3)) as f32;
        let mut fill = s.fill * (1.0 + (s.push - 1.0) * gone);
        let mut height = s.height.at(t);
        let mut angle = s.angle.at(t);
        let mut part = 0.0;
        if let Some(p) = s.path {
            let u = ((t - s.at) / s.over.unwrap_or(end - s.at).max(1e-3)).clamp(0.0, 1.0) as f32;
            let left = (1.0 - u).powf(1.7);
            angle += s.drift.map_or(1.2, |d| if s.by < 0.0 { -d } else { d }) * (end - t) as f32;
            match p {
                Course::Approach => (fill, angle, height) = (fill * (1.0 - 0.3 * left), angle + s.by * left, height + 5.0 * left),
                Course::Orbit => (angle, height) = (angle + s.by * left, height + 5.0 * left),
                Course::Follow => angle += s.by * left,
                Course::Rise => height = (height - s.by * left).max(height.min(3.0)),
                Course::Lower => (height, angle) = (height + s.by * left, angle + 10.0 * left),
                Course::FlyOver => (height, angle, fill) = (height + 34.0 * (std::f32::consts::PI * (1.0 - left)).sin().max(0.0), angle + s.by * left, fill * (1.0 - 0.3 * left)),
                Course::Reveal => {
                    angle += s.by * left;
                    part = 1.0 - (1.0 - smooth(0.0, 1.0, u)) * left.sqrt();
                    fill *= if s.keys.len() == 1 { 1.0 + 0.7 * (1.0 - part) } else { 1.0 };
                }
                Course::Handover => (angle, part) = (angle + s.by * left, smooth(0.0, 1.0, u)),
            }
        }
        if let Some(d) = s.drift.filter(|_| s.path.is_none()) {
            angle += d * (end - t) as f32;
        }
        let fill = fill.clamp(0.05, 3.0);
        let mut height = height.clamp(-30.0, 88.0);
        let angle = angle.to_radians();
        let spot = part * (s.keys.len() - 1) as f32;
        let near = (spot as usize).min(s.keys.len() - 1);
        let share = spot - near as f32;
        let pose = |height: f32| {
            let one = |key: usize| {
                let sets = &s.sets[key];
                let last = sets.len() - 1;
                let x = (t - s.at) * SHOT_RATE;
                let (mut sum, mut weight) = ([0.0f32; 8], 0.0f32);
                let from = (x - 5.0).ceil().max(0.0) as usize;
                for i in from.min(last)..=((x + 5.0).floor() as usize).min(last) {
                    let w = (1.0 - ((i as f64 - x) / 5.5).powi(2)).max(0.0) as f32 + 1e-4;
                    let a = s.solve(&sets[i], angle, height.to_radians(), fill, f, aspect);
                    (0..8).for_each(|c| sum[c] += a[c] * w);
                    weight += w;
                }
                sum.map(|v| v / weight)
            };
            let a = one(near);
            if share <= 0.0 {
                return a;
            }
            let b = one(near + 1);
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
        };
        let under = |a: &[f32; 8], height: f32| {
            let (right, up, fwd) = axes(angle, height.to_radians());
            let eye = sub(add([a[0], a[1], a[2]], add(mul(right, a[6]), mul(up, a[7]))), mul(fwd, a[5]));
            self.floor.is_some_and(|y| eye[1] < y + 0.08) && height < 60.0
        };
        let mut a = pose(height);
        if s.path.is_some() && under(&a, height) {
            let (mut lo, mut hi) = (height, 60.0);
            for _ in 0..9 {
                let mid = (lo + hi) / 2.0;
                if under(&pose(mid), mid) { lo = mid } else { hi = mid }
            }
            return pose(hi);
        }
        while under(&a, height) {
            height += 1.0;
            a = pose(height);
        }
        a
    }

    fn plan(&mut self, same: Option<u64>) {
        let dirs = around(72);
        let sets: Vec<Vec<Vec<Vec<V3>>>> = (0..self.shots.len())
            .map(|k| {
                let s = &self.shots[k];
                let end = self.shots.get(k + 1).map_or(s.end, |n| n.at + n.time);
                let n = ((end - s.at).max(0.0) * SHOT_RATE).ceil() as usize + 1;
                let key = same.map(|w| crate::film::hash(format!("{w}|{}|{}|{n}|{:?}", s.at, s.end, s.keys).as_bytes()));
                let old = key.and_then(|k| TRIED.with_borrow(|t| t.as_ref().and_then(|t| t.seen.get(&k).cloned())));
                let pick: Vec<bool> = (0..self.things.len()).map(|w| s.keys.iter().any(|k| k.contains(&w))).collect();
                let outer = old.unwrap_or_else(|| std::sync::Arc::new((0..n).into_par_iter().map(|i| {
                    let lits = self.set_of((s.at + i as f64 / SHOT_RATE).min(s.end - 1e-3), true, Some(&pick));
                    s.keys.iter().map(|who| {
                        let mut best = vec![(f32::MIN, [0.0f32; 3]); dirs.len()];
                        for l in lits.iter().filter(|l| who.contains(&l.who)) {
                            for p in l.p.iter().take(if l.p[0] == l.p[1] && l.p[1] == l.p[2] { 1 } else { 3 }).copied() {
                                for (b, d) in best.iter_mut().zip(&dirs) {
                                    let v = dot(p, *d);
                                    if v > b.0 {
                                        *b = (v, p);
                                    }
                                }
                            }
                        }
                        best.into_iter().filter(|b| b.0 > f32::MIN).map(|b| b.1).collect()
                    }).collect()
                }).collect()));
                if let Some(k) = key {
                    TRIED.with_borrow_mut(|t| if let Some(t) = t { t.seen.insert(k, outer.clone()); });
                }
                let wide = if s.still { n } else if s.path == Some(Course::Follow) { 2 } else { 7 };
                (0..s.keys.len()).map(|key| (0..n).map(|i| {
                    let mut p: Vec<V3> = outer[i.saturating_sub(wide)..(i + wide + 1).min(n)].iter().flat_map(|o| o[key].iter().copied()).collect();
                    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    p.dedup();
                    p
                }).collect()).collect()
            })
            .collect();
        for (s, x) in self.shots.iter_mut().zip(sets) {
            let stood = self.groups.iter().any(|g| g.scenery);
            s.sets = x.into_iter().map(|x| {
                let known = x.iter().find(|p| !p.is_empty()).cloned().unwrap_or(if stood { vec![[-0.9, 0.0, -0.6], [0.9, 0.0, 0.6], [-0.9, 1.6, 0.6], [0.9, 1.6, -0.6]] } else { vec![[0.0; 3]] });
                let mut held = known;
                x.into_iter().map(|p| { if !p.is_empty() { held = p; } held.clone() }).collect()
            }).collect();
        }
    }

    fn grid(&self, long: f64) -> f32 {
        let mut far: Vec<f32> = (0..24)
            .map(|i| {
                let v = self.view((i as f64 + 0.5) / 24.0 * long, 1000, 1000);
                let d = sub(v.focus, v.eye);
                dot(d, d).sqrt() / v.f
            })
            .collect();
        far.sort_by(f32::total_cmp);
        (far[9] / 27.0).clamp(0.002, 5.0)
    }

    fn below(&self, t: f64, fades: &[f32], skins: &[Option<Mat>]) -> Option<Floor> {
        let mut best: Option<(f32, Floor)> = None;
        for ((th, fade), skin) in self.things.iter().zip(fades).zip(skins) {
            if !th.ground || *fade < 0.5 || !th.inside.is_empty() || (0..3).any(|i| i != 1 && th.turn[i].at(t).abs() > 0.5) {
                continue;
            }
            let half = [0, 2].map(|c| th.mesh.pos.iter().map(|p| p[c].abs()).fold(0.0, f32::max) * th.scale[c].at(t) * th.size.as_ref().map_or(1.0, |s| s[c].at(t)));
            let area = half[0] * half[1];
            if best.as_ref().is_some_and(|b| b.0 >= area) {
                continue;
            }
            let mat = skin.as_ref().unwrap_or(&th.mesh.mats[0]);
            let color = mat.texture.as_ref().map_or(mat.color, |x| {
                let sum = (0..64).fold([0.0; 3], |s, i| add(s, x.at([(i % 8) as f32 / 8.0 + 0.06, (i / 8) as f32 / 8.0 + 0.06])));
                mul(sum, 1.0 / 64.0)
            });
            best = Some((area, Floor { y: th.pos[1].at(t), color, half, mid: [th.pos[0].at(t), th.pos[2].at(t)] }));
        }
        best.map(|b| b.1)
    }

    pub fn spots(&self, t: f64, w: usize, h: usize) -> Vec<[f32; 4]> {
        let v = self.view(t, w, h);
        let mut own = vec![[f32::MAX, f32::MAX, f32::MIN, f32::MIN]; self.things.len()];
        let mut pick = vec![false; self.things.len()];
        self.props.iter().flat_map(|p| &p.who).for_each(|k| pick[*k] = !self.things[*k].ground);
        for tri in self.set_of(t, true, Some(&pick)).iter() {
            for p in tri.p {
                let d = sub(p, v.eye);
                let z = dot(d, v.fwd).max(0.05);
                let (x, y) = ((dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5 * w as f32, (1.0 - dot(d, v.up) * v.f / z) * 0.5 * h as f32);
                let b = &mut own[tri.who];
                *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        let far = 20.0 * (w + h) as f32;
        self.props.iter().map(|p| {
            let b = p.who.iter().filter(|k| !self.things[**k].ground).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, k| { let b = own[*k]; [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] });
            if b[2] <= b[0] { [0.0; 4] } else { b.map(|v| v.clamp(-far, far)) }
        }).collect()
    }

    pub fn eye(&self, t: f64) -> [f32; 7] {
        let v = self.view(t, 100, 100);
        let a = self.air(t).0;
        let light = a.sun[0] + a.sun[2] + [a.sky, a.ground, a.sunlight, a.horizon, a.zenith.unwrap_or(a.horizon), a.back.unwrap_or(a.sky)].iter().flatten().sum::<f32>();
        [v.eye[0], v.eye[1], v.eye[2], v.fwd[0], v.fwd[1], v.fwd[2], light]
    }

    pub fn lead(&self) -> Option<usize> {
        let said: Vec<&String> = self.shots.iter().filter_map(|s| s.lead.as_ref()).collect();
        let name = said.iter().rev().max_by_key(|n| said.iter().filter(|m| m == n).count())?;
        self.props.iter().position(|p| p.named && p.name == **name)
    }

    fn points(&self, t: f64, pick: Option<&[bool]>) -> Vec<(usize, V3)> {
        self.set_of(t, true, pick).iter().step_by(5).filter(|l| self.things[l.who].emit.is_none() && self.things[l.who].flame.is_none() && self.things[l.who].sea.is_none()).map(|l| (l.who, l.p[0])).collect()
    }

    pub fn effort(&self, long: f64) -> Vec<f32> {
        let n = (long / 0.25).ceil().max(2.0) as usize;
        let mut pick = vec![false; self.things.len()];
        self.props.iter().flat_map(|p| &p.who).for_each(|k| pick[*k] = self.things[*k].sea.is_none() && self.things[*k].emit.is_none() && self.things[*k].flame.is_none());
        let mut own = vec![0.0f32; self.things.len()];
        let mut count = vec![0.0f32; self.things.len()];
        let mut last: Option<Vec<(usize, V3)>> = None;
        for from in (0..n).step_by(16) {
            let at: Vec<Vec<(usize, V3)>> = (from..(from + 16).min(n)).into_par_iter().map(|i| self.points(i as f64 * 0.25, Some(&pick))).collect();
            if last.is_none() {
                at[0].iter().for_each(|a| count[a.0] += 1.0);
            }
            let all: Vec<_> = last.take().into_iter().chain(at).collect();
            for w in all.windows(2).filter(|w| w[0].len() == w[1].len()) {
                for (a, b) in w[0].iter().zip(&w[1]) {
                    let d = sub(a.1, b.1);
                    own[a.0] = own[a.0].max(0.0) + dot(d, d).sqrt().min(2.0);
                }
            }
            last = all.into_iter().last();
        }
        self.props.iter().map(|p| {
            let (sum, n) = p.who.iter().fold((0.0, 0.0), |(s, n), k| (s + own[*k], n + count[*k]));
            if n > 0.0 { sum / n } else { 0.0 }
        }).collect()
    }

    pub fn steps(&self, frames: usize, fps: f64) -> Vec<Vec<(f32, [f32; 3], bool)>> {
        let mut home = vec![usize::MAX; self.things.len()];
        let mut order: Vec<usize> = (0..self.props.len()).collect();
        order.sort_by_key(|i| std::cmp::Reverse(self.props[*i].who.len()));
        order.iter().for_each(|i| self.props[*i].who.iter().for_each(|k| home[*k] = *i));
        let mut out = Vec::with_capacity(frames);
        let mut last: Option<Vec<(usize, V3)>> = None;
        for from in (0..=frames).step_by(16) {
            let next: Vec<Vec<(usize, V3)>> = (from..(from + 16).min(frames + 1)).into_par_iter().map(|i| self.points(i as f64 / fps, None)).collect();
            let at: Vec<_> = last.take().into_iter().chain(next).collect();
            out.par_extend(at.par_windows(2).map(|w| {
                let mut own = vec![(0, [0.0; 3], [f32::MAX; 3], [f32::MIN; 3]); self.props.len()];
                for (k, p) in w[0].iter().filter(|x| home[x.0] != usize::MAX) {
                    let o = &mut own[home[*k]];
                    *o = (o.0 + 1, add(o.1, *p), std::array::from_fn(|i| o.2[i].min(p[i])), std::array::from_fn(|i| o.3[i].max(p[i])));
                }
                let mut far = vec![0.0f32; self.props.len()];
                let same = w[0].len() == w[1].len();
                for (a, b) in w[0].iter().zip(&w[1]).filter(|(a, b)| same && a.0 == b.0 && home[a.0] != usize::MAX) {
                    let d = sub(a.1, b.1);
                    far[home[a.0]] += dot(d, d).sqrt();
                }
                own.iter().zip(&far).map(|(o, f)| {
                    let n = o.0.max(1) as f32;
                    let d = sub(o.3, o.2);
                    (if o.0 == 0 { 0.0 } else { f / n / dot(d, d).sqrt().max(0.05) }, mul(o.1, 1.0 / n), o.0 > 0)
                }).collect::<Vec<_>>()
            }));
            last = at.into_iter().last();
        }
        out
    }

    pub fn stir(&self, over: f64, w: usize, h: usize) -> f32 {
        let see = |t: f64| {
            let v = self.view(t, w, h);
            self.points(t, None).into_iter().map(|(who, p)| {
                let d = sub(p, v.eye);
                let z = dot(d, v.fwd);
                (who, (z > 0.05).then(|| [(dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5 * w as f32, (1.0 - dot(d, v.up) * v.f / z) * 0.5 * h as f32]))
            }).collect::<Vec<_>>()
        };
        let (a, b) = (see(0.0), see(over));
        let (mut each, mut both) = (vec![[0usize; 2]; self.things.len()], vec![]);
        a.iter().for_each(|p| each[p.0][0] += 1);
        b.iter().for_each(|p| each[p.0][1] += 1);
        for v in [a, b] {
            both.push(v.into_iter().filter(|p| each[p.0][0] == each[p.0][1]).collect::<Vec<_>>());
        }
        let (a, b) = (&both[0], &both[1]);
        let inside = |p: &[f32; 2]| p[0] > 0.0 && p[1] > 0.0 && p[0] < w as f32 && p[1] < h as f32;
        let mut far: Vec<f32> = a.iter().zip(b).filter_map(|(a, b)| Some((a.1.filter(inside)?, b.1?))).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).collect();
        far.sort_by(|a, b| b.total_cmp(a));
        far.get(far.len() / 50).copied().unwrap_or(0.0)
    }

    fn called(&self, k: usize) -> String {
        self.props.iter().filter(|p| p.named && p.who.contains(&k)).min_by_key(|p| p.who.len()).map_or_else(|| {
            let head = &self.things[k].head;
            format!("<{}{}>", head.chars().take(60).collect::<String>(), if head.chars().count() > 60 { "…" } else { "" })
        }, |p| p.name.clone())
    }

    pub fn strained(&self, long: f64, fps: f64) -> Vec<(Option<String>, String, f32, f64, f64)> {
        let mut out = vec![];
        for g in self.groups.iter().filter(|g| !g.joints.is_empty()) {
            let (from, to) = g.show.unwrap_or((0.0, long));
            for (joint, v) in &g.joints {
                let mut run: Option<(f32, f64, f64)> = None;
                let mut worst: Option<(f32, f64, f64)> = None;
                for i in 0..=(long * fps).round() as usize {
                    let t = i as f64 / fps;
                    let v = v.at(t);
                    if t >= from && t < to.min(long) && !(-0.25..=1.25).contains(&v) {
                        let far = |v: f32| (v - 0.5).abs();
                        run = Some(run.map_or((v, t, t + 1.0 / fps), |r| (if far(v) > far(r.0) { v } else { r.0 }, r.1, t + 1.0 / fps)));
                    } else {
                        run = None;
                    }
                    if let Some(r) = run.filter(|r| r.2 - r.1 > 0.5 && worst.is_none_or(|w| r.2 - r.1 > w.2 - w.1)) {
                        worst = Some(r);
                    }
                }
                out.extend(worst.map(|w| (g.id.clone(), joint.clone(), w.0, w.1, w.2)));
            }
        }
        out
    }

    pub fn rides(&self) -> &[std::sync::Arc<Ride>] {
        &self.rides
    }

    pub fn hazed(&self, long: f64, w: usize, h: usize) -> Option<(f32, f32, f64, f64)> {
        let mut worst: Option<(f32, f32, f64, f64)> = None;
        let mut run: Option<(f32, f32, f64, f64)> = None;
        let step = 0.25;
        let n = (long / step).ceil().max(1.0) as usize;
        for i in 0..=n {
            let t = (i as f64 * step).min(long);
            let air = self.air(t).0;
            let hit = air.haze.and_then(|hz| {
                let v = self.view(t, w, h);
                let d = sub(v.focus, v.eye);
                let dist = dot(d, d).sqrt();
                (hz < dist).then_some((hz, dist))
            });
            if let Some((hz, dist)) = hit {
                let end = (t + step).min(long);
                run = Some(run.map_or((hz, dist, t, end), |r| (r.0.min(hz), r.1.max(dist), r.2, end)));
                if let Some(r) = run.filter(|r| worst.is_none_or(|w| r.0 < w.0 || (r.0 == w.0 && r.3 - r.2 > w.3 - w.2))) {
                    worst = Some(r);
                }
            } else {
                run = None;
            }
        }
        worst
    }

    pub fn climbs(&self, times: &[f64]) -> Vec<(String, Vec<f64>, Vec<bool>)> {
        let along = |n: &Num| times.iter().map(|t| n.at(*t) as f64).collect::<Vec<f64>>();
        let on = |s: &Option<(f64, f64)>| times.iter().map(|t| s.is_none_or(|(a, b)| *t >= a && *t < b)).collect::<Vec<bool>>();
        let mut out = vec![];
        for (g, group) in self.groups.iter().enumerate().filter(|(_, g)| g.ask.is_none() && matches!(g.pos[1], Num::Live(_))) {
            if let Some(k) = (0..self.things.len()).find(|k| self.things[*k].inside.contains(&g)) {
                let own: Vec<usize> = (0..self.things.len()).filter(|k| self.things[*k].inside.contains(&g)).collect();
                let name = self.props.iter().find(|p| p.named && p.who == own).map_or_else(|| self.called(k), |p| p.name.clone());
                out.push((name, along(&group.pos[1]), on(&group.show)));
            }
        }
        for (k, th) in self.things.iter().enumerate().filter(|(_, th)| th.ask.is_none() && matches!(th.pos[1], Num::Live(_))) {
            out.push((self.called(k), along(&th.pos[1]), on(&th.show)));
        }
        out
    }

    pub fn skins(&self) -> Vec<(String, Vec<(f64, f64)>)> {
        self.things.iter().enumerate().filter_map(|(k, th)| Some((self.called(k), th.live.as_ref()?.runs.clone()))).collect()
    }

    pub fn shift(&self, a: f64, b: f64, w: usize, h: usize, least: f64) -> Vec<String> {
        let see = |t: f64| {
            let v = self.view(t, w, h);
            let mut all = vec![vec![]; self.things.len()];
            for (who, p) in self.points(t, None) {
                let d = sub(p, v.eye);
                let z = dot(d, v.fwd);
                all[who].push((z > 0.05).then(|| [(dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5 * w as f32, (1.0 - dot(d, v.up) * v.f / z) * 0.5 * h as f32]));
            }
            all
        };
        let (fades, one, two) = (self.fades(a), see(a), see(b));
        let inside = |p: &[f32; 2]| p[0] > 0.0 && p[1] > 0.0 && p[0] < w as f32 && p[1] < h as f32;
        let mut out: Vec<String> = vec![];
        for k in (0..self.things.len()).filter(|k| fades[*k] > 0.05 && one[*k].len() == two[*k].len()) {
            let th = &self.things[k];
            if th.emit.is_some() || th.flame.is_some() || th.sea.is_some() {
                out.push(self.called(k));
                continue;
            }
            let far: Vec<f32> = one[k].iter().zip(&two[k]).filter_map(|(a, b)| Some((a.filter(inside)?, (*b)?))).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).collect();
            if !far.is_empty() && far.iter().sum::<f32>() / far.len() as f32 > least as f32 {
                let name = self.called(k);
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    pub fn names(&self) -> Vec<(String, bool)> {
        self.props.iter().map(|p| (p.name.clone(), p.named)).collect()
    }
}

struct View {
    eye: V3,
    focus: V3,
    fwd: V3,
    right: V3,
    up: V3,
    f: f32,
    aspect: f32,
}

fn axes(angle: f32, height: f32) -> (V3, V3, V3) {
    let fwd = [-angle.sin() * height.cos(), -height.sin(), -angle.cos() * height.cos()];
    let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
    (right, cross(right, fwd), fwd)
}

type Corner = (V3, V3, V3, [f32; 2], V3);

fn clip_near(cam: &[V3; 3], tri: &Lit, near: f32) -> Vec<Corner> {
    let pts: Vec<Corner> = (0..3).map(|i| (cam[i], tri.p[i], tri.n[i], tri.uv[i], tri.rest[i])).collect();
    let mut out = vec![];
    for i in 0..3 {
        let (a, b) = (&pts[i], &pts[(i + 1) % 3]);
        let (ina, inb) = (a.0[2] >= near, b.0[2] >= near);
        if ina {
            out.push(a.clone());
        }
        if ina != inb {
            let k = (near - a.0[2]) / (b.0[2] - a.0[2]);
            let l = |p: V3, q: V3| add(p, mul(sub(q, p), k));
            out.push((l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), [a.3[0] + (b.3[0] - a.3[0]) * k, a.3[1] + (b.3[1] - a.3[1]) * k], l(a.4, b.4)));
        }
    }
    out
}

#[derive(Clone)]
struct ShadowMap {
    size: usize,
    depth: Vec<f32>,
    right: V3,
    up: V3,
    dir: V3,
    centre: V3,
    reach: f32,
    soft: f32,
    spans: Vec<[u32; 2]>,
    fine: Vec<[f32; 4]>,
    rough: Vec<[f32; 4]>,
    least: Vec<f32>,
    part: [usize; 4],
    base: Option<std::sync::Arc<ShadowMap>>,
    lines: Vec<u32>,
    used: std::sync::Arc<std::sync::atomic::AtomicBool>,
    sums: std::sync::Arc<std::sync::OnceLock<Sums>>,
}

type Sums = (Vec<[f32; 4]>, Vec<[f32; 4]>);

impl ShadowMap {
    fn seen(&self) -> Option<[usize; 4]> {
        let size = self.size;
        let rows = self.spans.iter().enumerate().filter(|s| s.1[0] < s.1[1]);
        let [x0, x1, y0, y1] = rows.fold([size, 0, size, 0], |b, (y, s)| [b[0].min(s[0] as usize), b[1].max(s[1] as usize), b[2].min(y), b[3].max(y + 1)]);
        (x0 < x1).then(|| [x0.saturating_sub(1), x1.min(size - 1), y0.saturating_sub(1), y1.min(size - 1)])
    }

    fn trim(&mut self) {
        let Some(part) = self.seen() else { return };
        let mut own = Vec::with_capacity((part[1] - part[0] + 1) * (part[3] - part[2] + 1));
        self.depth.chunks_exact(self.size).take(part[3] + 1).skip(part[2]).for_each(|row| own.extend_from_slice(&row[part[0]..=part[1]]));
        (self.depth, self.part) = (own, part);
    }

    fn over(base: std::sync::Arc<ShadowMap>, tris: &[[V3; 3]]) -> ShadowMap {
        let size = base.size;
        let mut s = ShadowMap { depth: vec![], spans: base.spans.clone(), fine: vec![], rough: vec![], least: vec![], lines: vec![u32::MAX; size], base: None, used: Default::default(), sums: Default::default(), ..*base };
        let (mut spans, mut lines, mut many) = (std::mem::take(&mut s.spans), std::mem::take(&mut s.lines), 0);
        s.strokes(tris.iter().copied(), |y, xa, xb, _, _| {
            spans[y] = [spans[y][0].min(xa as u32), spans[y][1].max(xb as u32 + 1)];
            lines[y] = 0;
        });
        lines.iter_mut().filter(|l| **l == 0).for_each(|l| {
            *l = many;
            many += 1;
        });
        s.spans = spans;
        s.part = s.seen().unwrap_or(s.part);
        let [x0, x1, ..] = s.part;
        let wide = x1 - x0 + 1;
        let mut depth = Vec::with_capacity(many as usize * wide);
        lines.iter().enumerate().filter(|l| *l.1 < u32::MAX).for_each(|(y, _)| depth.extend_from_slice(&base.depth[y * size + x0..=y * size + x1]));
        s.strokes(tris.iter().copied(), |y, xa, xb, from, step| {
            let at = lines[y] as usize * wide;
            for (i, d) in depth[at + xa - x0..=at + xb - x0].iter_mut().enumerate() {
                *d = d.min(from + step * i as f32);
            }
        });
        let again = base.used.swap(true, std::sync::atomic::Ordering::Relaxed);
        let sums = again.then(|| base.sums.get_or_init(|| base.sums((vec![], vec![]), 0..size.div_ceil(16))).clone());
        (s.depth, s.base) = (depth, Some(base));
        let bands: Vec<usize> = lines.chunks(16).enumerate().filter(|b| b.1.iter().any(|l| *l < u32::MAX)).map(|b| b.0).collect();
        s.lines = lines;
        match sums {
            Some(sums) => s.sum(sums, bands.into_iter()),
            None => s.sum((vec![], vec![]), 0..size.div_ceil(16)),
        }
        s
    }

    #[inline(always)]
    fn row(&self, y: usize) -> &[f32] {
        let [x0, x1, y0, y1] = self.part;
        let wide = x1 - x0 + 1;
        let y = y.clamp(y0, y1);
        let from = match &self.base {
            None => (y - y0) * wide,
            Some(b) if self.lines[y] == u32::MAX => return &b.depth[y * self.size + x0..=y * self.size + x1],
            Some(_) => self.lines[y] as usize * wide,
        };
        &self.depth[from..from + wide]
    }

    #[inline(always)]
    fn column(&self, x: usize) -> usize {
        x.clamp(self.part[0], self.part[1]) - self.part[0]
    }

    fn whole(&self, to: &mut [f32]) {
        let [x0, x1, y0, y1] = self.part;
        for (y, line) in to.chunks_exact_mut(self.size).enumerate() {
            if y < y0 || y > y1 {
                line.fill(f32::MAX);
                continue;
            }
            line[..x0].fill(f32::MAX);
            line[x0..=x1].copy_from_slice(self.row(y));
            line[x1 + 1..].fill(f32::MAX);
        }
    }

    fn new<'a>(id: u64, still: impl Iterator<Item = Face<'a>> + Clone, loose: impl Iterator<Item = Face<'a>> + Clone, sun: V3, soft: f32) -> std::sync::Arc<Self> {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let loose: Vec<[V3; 3]> = loose.map(|t| t.p).collect();
        still.clone().for_each(|t| grow(&mut lo, &mut hi, &t.p));
        loose.iter().for_each(|p| grow(&mut lo, &mut hi, p));
        let centre = mul(add(lo, hi), 0.5);
        let reach = (dot(sub(hi, lo), sub(hi, lo)).sqrt() * 0.5).max(0.01);
        let size = ((reach * 170.0) as usize).clamp(700, 2048);
        let dir = mul(sun, -1.0);
        let right = norm(cross(dir, if dir[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let up = cross(right, dir);
        let all = loose.is_empty();
        let held = kept(&MAPS, id, (all, lo.map(f32::to_bits), hi.map(f32::to_bits), sun.map(f32::to_bits), soft.to_bits()), || {
            let mut s = ShadowMap { size, depth: vec![f32::MAX; size * size], right, up, dir, centre, reach, soft, spans: vec![[u32::MAX, 0]; size], fine: vec![], rough: vec![], least: vec![], part: [0, size - 1, 0, size - 1], base: None, lines: vec![], used: Default::default(), sums: Default::default() };
            s.cast(still.map(|t| t.p));
            if all {
                s.sum((vec![], vec![]), 0..size.div_ceil(16));
                s.trim();
            }
            s
        });
        if all {
            return held;
        }
        std::sync::Arc::new(ShadowMap::over(held, &loose))
    }

    fn cast(&mut self, tris: impl Iterator<Item = [V3; 3]>) {
        let size = self.size;
        let (mut depth, mut spans) = (std::mem::take(&mut self.depth), std::mem::take(&mut self.spans));
        self.strokes(tris, |y, xa, xb, from, step| {
            spans[y] = [spans[y][0].min(xa as u32), spans[y][1].max(xb as u32 + 1)];
            for (i, d) in depth[y * size + xa..=y * size + xb].iter_mut().enumerate() {
                *d = d.min(from + step * i as f32);
            }
        });
        (self.depth, self.spans) = (depth, spans);
    }

    fn strokes(&self, tris: impl Iterator<Item = [V3; 3]>, mut put: impl FnMut(usize, usize, usize, f32, f32)) {
        let size = self.size;
        let s = self;
        tris.for_each(|t| {
            let q = [s.project(t[0]), s.project(t[1]), s.project(t[2])];
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if area.abs() < 1e-9 {
                return;
            }
            let ends = |c: usize| (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
            let ((left, right), (low, high)) = (ends(0), ends(1));
            let long = (right - left).max(high - low);
            let between = |a: f32, b: f32| (a - 0.51).ceil() > (b - 0.49).floor();
            if area.abs() > 1e-4 * long * long * (long + 1.0) && (between(low, high) || between(left, right)) {
                return;
            }
            let (x0, x1) = (left.floor().max(0.0) as usize, (right.ceil() as usize).min(size - 1));
            let (y0, y1) = (low.floor().max(0.0) as usize, (high.ceil() as usize).min(size - 1));
            let inv = 1.0 / area;
            let far = q.map(|v| v[2]);
            let step = slope(&q, inv, far);
            let rows = Rows::new(&q, inv);
            for y in y0..=y1 {
                let Some((xa, xb)) = rows.at(&q, inv, y as f32 + 0.5, x0, x1) else { continue };
                let from = dot(weights(&q, inv, xa as f32 + 0.5, y as f32 + 0.5), far);
                put(y, xa, xb, from, step);
            }
        });
    }

    fn sums(&self, (mut fine, mut rough): Sums, bands: impl Iterator<Item = usize>) -> Sums {
        const NONE: [f32; 4] = [f32::MAX, f32::MIN, 0.0, 0.0];
        let n = self.size / 4;
        let m = n / 4;
        fine.resize(n * n, NONE);
        rough.resize(m * m, NONE);
        let [x0, x1, ..] = self.part;
        for b in bands {
            let (first, last) = (b * 4, (b * 4 + 4).min(n));
            for k in first..last {
                let line = &mut fine[k * n..(k + 1) * n];
                line.fill(NONE);
                for y in k * 4..k * 4 + 4 {
                    let (from, to) = (self.spans[y][0] as usize / 4, (self.spans[y][1] as usize).div_ceil(4).min(n));
                    if from >= to {
                        continue;
                    }
                    let row = self.row(y);
                    for (x, e) in line[from..to].iter_mut().enumerate() {
                        let at = (from + x) * 4;
                        for d in &row[at.max(x0) - x0..(at + 4).min(x1 + 1) - x0] {
                            let on = *d < f32::MAX;
                            *e = [e[0].min(*d), if on { e[1].max(*d) } else { e[1] }, e[2] + if on { *d } else { 0.0 }, e[3] + if on { 1.0 } else { 0.0 }];
                        }
                    }
                }
            }
            if b < m {
                let sums = &mut rough[b * m..(b + 1) * m];
                sums.fill(NONE);
                for line in fine[first * n..last * n].chunks_exact(n) {
                    for (e, part) in sums.iter_mut().zip(line.chunks_exact(4)) {
                        for v in part {
                            *e = [e[0].min(v[0]), e[1].max(v[1]), e[2] + v[2], e[3] + v[3]];
                        }
                    }
                }
                sums.iter_mut().for_each(|e| *e = [e[0], e[1], e[2] / e[3].max(1.0), e[3] / 256.0]);
            }
            fine[(first * n).min(n * n)..last * n].iter_mut().for_each(|e| *e = [e[0], e[1], e[2] / e[3].max(1.0), e[3] / 16.0]);
        }
        (fine, rough)
    }

    fn sum(&mut self, from: Sums, bands: impl Iterator<Item = usize>) {
        (self.fine, self.rough) = self.sums(from, bands);
        let s = self;
        let m = s.size / 16;
        let across: Vec<f32> = (0..m * m).map(|i| s.rough[i / m * m + (i % m).saturating_sub(2)..i / m * m + (i % m + 3).min(m)].iter().fold(f32::MAX, |a, e| a.min(e[0]))).collect();
        s.least = (0..m * m).map(|i| ((i / m).saturating_sub(2)..(i / m + 3).min(m)).fold(f32::MAX, |a, j| a.min(across[j * m + i % m]))).collect();
    }

    fn above(&self, u: f32, v: f32, level: f32, slack: f32) -> [f32; 2] {
        let (list, k) = (&self.fine, 4);
        let n = (self.size / k) as i32;
        let (x, y) = (u / k as f32 - 0.5, v / k as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let mut out = [0.0f32; 2];
        for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
            for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                let (i, j) = (x0 as i32 + dx, y0 as i32 + dy);
                if i < 0 || j < 0 || i >= n || j >= n {
                    continue;
                }
                let e = &list[(j * n + i) as usize];
                if level - e[0] <= slack {
                    continue;
                }
                let gate = |d: f32| ((level - d) / slack - 1.0).clamp(0.0, 1.0);
                let (all, some) = (gate(e[1]), gate(e[0]));
                let part = ((e[1] - e[2]) / (e[1] - e[0]).max(1e-6)).clamp(0.0, 1.0);
                let w = wx * wy * e[3] * (some * part + (1.0 - some * part) * all);
                out[0] += w;
                out[1] += w * (e[0] + (e[2] - e[0]) * all);
            }
        }
        out
    }

    fn project(&self, p: V3) -> [f32; 3] {
        let d = sub(p, self.centre);
        let k = self.size as f32 / (2.0 * self.reach);
        [(dot(d, self.right) + self.reach) * k, (dot(d, self.up) + self.reach) * k, dot(d, self.dir)]
    }

    fn apart(&self, q: &[f32; 3], bias: f32) -> Option<f32> {
        let many = self.size / 16;
        let at = |v: f32| ((v / 16.0).max(0.0) as usize).min(many - 1);
        let lo = self.least[at(q[1]) * many + at(q[0])];
        (lo < f32::MAX).then_some(q[2] - bias - lo)
    }

    fn settled(&self, list: &[[f32; 4]], k: usize, reach: f32, q: &[f32; 3], lean: [f32; 2], bias: f32) -> Option<f32> {
        let many = self.size / k;
        let side = k as f32;
        let cells = |v: f32| (((v - reach) / side).max(0.0) as usize, (((v + reach) / side).max(0.0) as usize + 1).min(many));
        let ((i0, i1), (j0, j1)) = (cells(q[0]), cells(q[1]));
        let end = (many * k) as f32;
        let (mut open, mut shut) = (true, q[0] >= reach && q[1] >= reach && q[0] + reach < end && q[1] + reach < end);
        let room = (lean[0].abs() + lean[1].abs()) * side * 0.5;
        let slim = room.min(12.0 * self.reach / self.size as f32);
        if let Some(level) = wide::level().filter(|_| i0 < i1) {
            return self.quiet(level, list, [i0, i1, j0, j1], k, q, lean, q[2] - bias, [room, slim], shut);
        }
        for j in j0..j1 {
            let first = q[2] - bias + ((j as f32 + 0.5) * side - q[1]) * lean[1] - q[0] * lean[0];
            for (i, e) in list[j * many + i0.min(i1)..j * many + i1].iter().enumerate() {
                let level = first + ((i + i0) as f32 + 0.5) * side * lean[0];
                open &= e[0] >= level - slim;
                shut &= e[3] >= 0.999 && e[1] < level - room;
            }
            if !open && !shut {
                return None;
            }
        }
        Some(open as u8 as f32)
    }

    fn calm(&self, p: V3, n: V3, round: f32) -> Option<f32> {
        let px = 2.0 * self.reach / self.size as f32;
        let face = dot(n, mul(self.dir, -1.0));
        if face < 0.03 {
            return None;
        }
        let lean = [dot(n, self.right), dot(n, self.up)].map(|v| (v / face.max(0.05)).clamp(-6.0, 6.0) * px);
        let bias = px * 2.0;
        let q = self.project(add(p, mul(n, px * 1.5)));
        let tilt = lean[0].abs() + lean[1].abs();
        let more = round / px;
        let wide = match self.apart(&q, bias) {
            _ if more > 8.0 => 18.0,
            None => return Some(1.0),
            Some(apart) => ((apart + tilt * (24.0 + more)) * self.soft / px).clamp(2.2, 18.0),
        };
        self.settled(&self.rough, 16, wide + 2.0 + more, &q, lean, bias).or_else(|| if wide + more < 14.0 { self.settled(&self.fine, 4, wide + 1.0 + more, &q, lean, bias) } else { None })
    }

    fn light(&self, p: V3, n: V3, known: bool) -> f32 {
        let px = 2.0 * self.reach / self.size as f32;
        let face = dot(n, mul(self.dir, -1.0));
        if face <= 0.0 {
            return 0.0;
        }
        let lean = [dot(n, self.right), dot(n, self.up)].map(|v| (v / face.max(0.05)).clamp(-6.0, 6.0) * px);
        let bias = px * 2.0;
        let q = self.project(add(p, mul(n, px * 1.5)));
        let tilt = lean[0].abs() + lean[1].abs();
        let slack = tilt * 8.0 + px * 2.0;
        let Some(apart) = self.apart(&q, bias) else { return 1.0 };
        if apart <= -tilt * 48.0 {
            return 1.0;
        }
        let settled = |list: &[[f32; 4]], k: usize, reach: f32| self.settled(list, k, reach, &q, lean, bias);
        if !known {
            let reach = ((apart + tilt * 24.0) * self.soft / px).clamp(2.2, 18.0) + 2.0;
            if let Some(v) = settled(&self.rough, 16, reach) {
                return v;
            }
        }
        let found = wide::level().and_then(|l| self.search(l, &q, lean, bias, slack));
        let mut hit = found.unwrap_or([0.0; 2]);
        let many = self.size / 16;
        let (u, v) = (q[0] / 16.0 - 0.5, q[1] / 16.0 - 0.5);
        let (iu, iv) = (u.round(), v.round());
        let bell = |d: f32| { let d = d.abs(); if d < 0.5 { 0.75 - d * d } else { 0.5 * (1.5 - d).max(0.0).powi(2) } };
        for j in [iv - 1.0, iv, iv + 1.0].into_iter().filter(|_| found.is_none()) {
            for i in [iu - 1.0, iu, iu + 1.0] {
                if i < 0.0 || j < 0.0 || i >= many as f32 || j >= many as f32 {
                    continue;
                }
                let e = &self.rough[j as usize * many + i as usize];
                let level = q[2] - bias + (i - u) * 16.0 * lean[0] + (j - v) * 16.0 * lean[1];
                if level - e[0] <= slack {
                    continue;
                }
                let gate = |d: f32| ((level - d) / slack - 1.0).clamp(0.0, 1.0);
                let (all, some) = (gate(e[1]), gate(e[0]));
                let part = ((e[1] - e[2]) / (e[1] - e[0]).max(1e-6)).clamp(0.0, 1.0);
                let w = bell(i - u) * bell(j - v) * e[3] * (some * part + (1.0 - some * part) * all);
                hit[0] += w;
                hit[1] += w * (e[0] + (e[2] - e[0]) * all);
            }
        }
        let apart = if hit[0] > 1e-5 { (q[2] - hit[1] / hit[0]).max(0.0) } else { 0.0 };
        let wide = (apart * self.soft / px).clamp(2.4, 18.0);
        if let Some(v) = settled(&self.fine, 4, wide + 1.0) {
            return v;
        }
        let broad = smooth(4.5, 7.0, wide);
        let spots = [(-0.75, 0.55), (-0.25, 1.0), (0.25, 1.0), (0.75, 0.55)];
        let mut lit = 0.0;
        let vector = wide::level();
        let taps = vector.filter(|_| broad < 1.0).and_then(|l| self.near_taps(l, &q, lean, bias, wide));
        if let Some(v) = taps {
            lit = v;
        } else if broad < 1.0 {
            let last = self.size as i32 - 1;
            let mut sum = 0.0;
            for (y, wy) in spots {
                let fy = q[1] - 0.5 + y * wide;
                let y0 = fy.floor();
                let ay = fy - y0;
                for (x, wx) in spots {
                    let fx = q[0] - 0.5 + x * wide;
                    let x0 = fx.floor();
                    let ax = fx - x0;
                    let (i, j) = (x0 as i32, y0 as i32);
                    let w = wx * wy;
                    sum += w;
                    if i < 0 || j < 0 || i >= last || j >= last {
                        lit += w;
                        continue;
                    }
                    let level = q[2] - bias + (x0 + 0.5 - q[0]) * lean[0] + (y0 + 0.5 - q[1]) * lean[1];
                    let (c, d) = (self.column(i as usize), self.column(i as usize + 1));
                    let [a, b] = [self.row(j as usize), self.row(j as usize + 1)].map(|l| [l[c], l[d]]);
                    let t = |d: f32, l: f32| if l <= d { 1.0f32 } else { 0.0 };
                    let top = t(a[0], level) * (1.0 - ax) + t(a[1], level + lean[0]) * ax;
                    let bottom = t(b[0], level + lean[1]) * (1.0 - ax) + t(b[1], level + lean[0] + lean[1]) * ax;
                    lit += w * (top * (1.0 - ay) + bottom * ay);
                }
            }
            lit /= sum;
        }
        if let Some(l) = vector.filter(|_| broad > 0.0) {
            let v = 1.0 - self.far_taps(l, &q, lean, bias, wide, tilt * 3.0 + px * 2.0).clamp(0.0, 1.0);
            lit += (v - lit) * broad;
        } else if broad > 0.0 {
            let (mut shut, mut sum) = (0.0, 0.0);
            for (y, wy) in spots {
                for (x, wx) in spots {
                    let (ox, oy, w) = (x * wide, y * wide, wx * wy);
                    shut += w * self.above(q[0] + ox, q[1] + oy, q[2] + ox * lean[0] + oy * lean[1] - bias, tilt * 3.0 + px * 2.0)[0];
                    sum += w;
                }
            }
            let v = 1.0 - (shut / sum).clamp(0.0, 1.0);
            lit += (v - lit) * broad;
        }
        lit
    }
}

pub fn tag(src: &str, w: usize, h: usize, fps: f64, frames: usize) -> u64 {
    let mut x: u64 = 0xcbf29ce484222325;
    for b in format!("{src}|{w}|{h}|{fps}|{frames}|{}", env!("CARGO_PKG_VERSION")).bytes() {
        x = (x ^ b as u64).wrapping_mul(0x100000001b3);
    }
    x
}

pub fn folder(cache: &Path, tag: u64) -> PathBuf {
    cache.join("clips").join(format!("w{tag:016x}"))
}


const CURVE: u32 = 4;

fn insets(rings: &[Vec<[f32; 2]>], buried: &[Vec<bool>], round: f32, side: f32) -> Vec<Vec<[f32; 2]>> {
    let normal = |a: [f32; 2], b: [f32; 2]| {
        let (x, y) = ((b[1] - a[1]) * side, (a[0] - b[0]) * side);
        let l = x.hypot(y).max(1e-9);
        [x / l, y / l]
    };
    rings.iter().enumerate().map(|(ri, q)| {
        let n = q.len();
        (0..n).map(|i| {
            if buried[ri][i] {
                return [0.0; 2];
            }
            let (a, b) = (normal(q[(i + n - 1) % n], q[i]), normal(q[i], q[(i + 1) % n]));
            let (x, y) = (a[0] + b[0], a[1] + b[1]);
            let l = x.hypot(y).max(1e-6);
            let way = [-x / l, -y / l];
            let mut far = (round * 2.0 / l).min(round * 2.0);
            for (rj, o) in rings.iter().enumerate() {
                for j in 0..o.len() {
                    let next = (j + 1) % o.len();
                    if rj == ri && (j == i || next == i) {
                        continue;
                    }
                    let (c, e) = (o[j], o[next]);
                    let (ex, ey, cx, cy) = (e[0] - c[0], e[1] - c[1], c[0] - q[i][0], c[1] - q[i][1]);
                    let det = way[1] * ex - way[0] * ey;
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let (t, u) = ((cy * ex - cx * ey) / det, (way[0] * cy - way[1] * cx) / det);
                    if t > 1e-6 && (0.0..=1.0).contains(&u) {
                        far = far.min(t * 0.45);
                    }
                }
            }
            [way[0] * far, way[1] * far]
        }).collect()
    }).collect()
}

pub fn extrude(path: &vello_cpu::kurbo::BezPath, size: f32, depth: f32, whole: &vello_cpu::kurbo::BezPath, round: f32) -> Result<Mesh, String> {
    let rings = outline::rings(path);
    if rings.is_empty() {
        return Err("has no letters to draw".into());
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in rings.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    if !std::ptr::eq(path, whole) {
        use vello_cpu::kurbo::Shape;
        let b = whole.bounding_box();
        (x0, y0, x1, y1) = (b.x0, b.y0, b.x1, b.y1);
    }
    let k = size as f64 / 100.0;
    let map = |p: [f64; 2]| -> [f32; 2] { [((p[0] - (x0 + x1) / 2.0) * k) as f32, ((y1 - p[1]) * k) as f32] };
    let uvof = |p: [f64; 2]| -> [f32; 2] { [((p[0] - x0) / (x1 - x0).max(1e-6)) as f32, ((p[1] - y0) / (y1 - y0).max(1e-6)) as f32] };
    let outer = outline::outer(&rings);
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8]), Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let d = depth / 2.0;
    let round = round.clamp(0.0, d * 0.98);
    let buried: Vec<Vec<bool>> = rings.iter().enumerate().map(|(ri, r)| {
        r.iter().map(|p| (0..rings.len()).any(|o| o != ri && outer[o] && outer[ri] && outline::holds(&rings[o], *p)) && !(0..rings.len()).any(|h| !outer[h] && outline::holds(&rings[h], *p))).collect()
    }).collect();
    let flat: Vec<Vec<[f32; 2]>> = rings.iter().map(|r| r.iter().map(|p| map(*p)).collect()).collect();
    let largest = flat.iter().map(|q| (0..q.len()).map(|i| q[i][0] * q[(i + 1) % q.len()][1] - q[(i + 1) % q.len()][0] * q[i][1]).sum::<f32>()).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0);
    let way = if round > 0.0 { largest.signum() } else { 1.0 };
    let inward = if round > 0.0 { insets(&flat, &buried, round, way) } else { vec![] };
    let faces: Vec<Vec<[f64; 2]>> = if round > 0.0 {
        rings.iter().zip(&inward).map(|(r, w)| r.iter().zip(w).map(|(p, w)| [p[0] + w[0] as f64 / k, p[1] - w[1] as f64 / k]).collect()).collect()
    } else {
        rings.clone()
    };
    for (pts, tris) in outline::fill(&faces)? {
        for (z, nz) in [(d, 1.0f32), (-d, -1.0)] {
            let b = m.pos.len() as u32;
            for p in &pts {
                let q = map(*p);
                m.pos.push([q[0], q[1], z]);
                m.nor.push([0.0, 0.0, nz]);
                m.uv.push(uvof(*p));
            }
            for t in tris.chunks_exact(3) {
                let (a, c, e) = (b + t[0] as u32, b + t[1] as u32, b + t[2] as u32);
                m.tri.push(if nz > 0.0 { [a, c, e] } else { [a, e, c] });
                m.tri_mat.push(0);
            }
        }
    }
    for (ri, r) in rings.iter().enumerate() {
        let q = &flat[ri];
        let n = q.len();
        let edge = |i: usize| -> V3 {
            let (a, b) = (q[i % n], q[(i + 1) % n]);
            norm([(b[1] - a[1]) * way, -(b[0] - a[0]) * way, 0.0])
        };
        for i in 0..n {
            if buried[ri][i] && buried[ri][(i + 1) % r.len()] {
                continue;
            }
            let e = edge(i);
            let (before, after) = (edge(i + n - 1), edge(i + 1));
            let at_a = if dot(before, e) > 0.82 { norm(add(before, e)) } else { e };
            let at_b = if dot(after, e) > 0.82 { norm(add(after, e)) } else { e };
            let (a, b) = (q[i], q[(i + 1) % n]);
            let base = m.pos.len() as u32;
            let side = d - round;
            for (p, nn, z) in [(a, at_a, side), (b, at_b, side), (b, at_b, -side), (a, at_a, -side)] {
                m.pos.push([p[0], p[1], z]);
                m.nor.push(nn);
                m.uv.push([0.0, 0.0]);
            }
            m.tri.push([base, base + 1, base + 2]);
            m.tri.push([base, base + 2, base + 3]);
            m.tri_mat.extend([1, 1]);
            if round > 0.0 {
                let (wa, wb, ua, ub) = (inward[ri][i], inward[ri][(i + 1) % n], uvof(r[i]), uvof(r[(i + 1) % n]));
                for face in [1.0f32, -1.0] {
                    let from = m.pos.len() as u32;
                    for j in 0..=CURVE {
                        let (s, c) = (j as f32 / CURVE as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
                        for (p, w, nn, uv) in [(a, wa, at_a, ua), (b, wb, at_b, ub)] {
                            m.pos.push([p[0] + w[0] * (1.0 - c), p[1] + w[1] * (1.0 - c), face * (side + round * s)]);
                            m.nor.push(norm([nn[0] * c, nn[1] * c, face * s]));
                            m.uv.push(uv);
                        }
                    }
                    for j in 0..CURVE {
                        let [e, f, g, h] = [0, 1, 2, 3].map(|x| from + j * 2 + x);
                        m.tri.extend(if face > 0.0 { [[e, h, f], [e, g, h]] } else { [[e, f, h], [e, h, g]] });
                        m.tri_mat.extend([0, 0]);
                    }
                }
            }
        }
    }
    Ok(m)
}

pub fn spots(world: &World, frames: usize, fps: f64, w: usize, h: usize) -> Vec<Vec<[f32; 4]>> {
    (0..frames).into_par_iter().map(|i| world.spots(i as f64 / fps, w, h)).collect()
}

pub fn schema() -> serde_json::Value {
    let surfaces: Vec<&str> = SKINS.iter().map(|s| s.0).chain(["water (plane only)"]).collect();
    serde_json::json!({
        "units": "y is up, floor 0, 1 unit about one object. pos, turn (degrees), scale: \"x y z\". pos: bottom of thing model text flame lathe cut pressed mountain; middle of box, torus, plain: y = half their height",
        "formulas": "turn=\"0 {t*40} 0\". Also pos scale opacity sway, mesh size bend wave, light to reach cone beam, light and flame power, particles rate speed spread size, model speed, shot angle height, camera look fov sun haze spot stars, joints; no others",
        "world": {"light": "day, golden, studio, soft, night or space (stars): sets sun to spot", "sun": "from x y z", "sunlight, sky, ground": "colours", "background": "#a, or sky #above #horizon", "haze": "distance", "stars": "0 to 6", "spot": "pool of light, units", "window": "sun through 3x3 panes, blinds or door; window-on id, window-size \"w h\", window-soft 2 degrees", "wet": "0 to 1, floors", "focus": "soft: far blurs", "camera, look": "x y z, without a shot", "orbit": "8s a turn", "fov": "35", "shadows": "off", "aa": "1 to 4 (2)"},
        "shot": {"on": "ids", "move": "approach orbit rise lower fly-over follow reveal handover", "path": "0 2 9, 4 2 5: camera flies there, looks at on", "by": "degrees", "over": "seconds", "angle": "degrees", "height": "low, eye, high, top or degrees", "clear": "top 30%, left 45%, or words; also on world", "fill": "0.95", "push": "zoom, 1.1", "at": "2s or words", "time": "seconds, 0 cuts", "still": "stays put", "drift": "degrees/s after"},
        "mood": "<mood at=\"3s\" over=\"4s\" light=\"golden\"/> or sun to spot",
        "morph": "<morph on=\"ball\" to=\"vase\" at=\"2s\"/>",
        "coat": "<coat on color at over way edge/>: new material",
        "set": "<set name=\"meadow\" colors seed without light=\"0 to 1\" wind/> Lists: postyframes sets [name]",
        "thing": "<thing name=\"desk-lamp\" id=\"lamp\" pos turn scale colors=\"#main #second\"/> phone, laptop: screen=\"app.mp4\" (or .png; screen-start screen-skip screen-loop screen-volume screen-glare screen-fit=contain) or a <skin> inside. Lists: postyframes things 3d [name]",
        "mesh": {"shape": {"box": "round=0.08", "torus": "tube=0.1 arc=180", "disc": "inner=0.6", "for places": "grass flowers ferns stones (n, tones, clear) leaves fir hills woods curtain sweep", "lathe": "profile=\"radius height, …\"", "body": "cuts=\"x wide high lift, …\" round", "pipe": "path=\"x y z, …\" tube sharp", "leaf": "bend", "cut": "d=\"M0 0 …\" round", "pressed": "d=outline, then shapes, deep=0.04 ink=#floor", "mountain": "seed snow", "cloth, rope, chain": "moves=\"flag\": guide falls", "flag": "wave wind", "sea": "length wind shore", "plain": "sphere cylinder capsule cone wedge pyramid plane"}, "size": "wide high deep", "detail": "8 to 256", "surface": surfaces, "wet": "on a plane", "grain": "pattern size", "texture": "label.png", "flat": "sharp faces", "thin": "light shines through", "inside it": "<skin width=\"1024\" height=\"512\">HTML</skin>"},
        "mesh, model, text": {"color": "#a, or #a #b {ramp(t, 1, 2)}", "shine, metal, opacity": "0 to 1", "glass": "real; or =water", "glow": "bright; a small one lights what is near, light=off: not", "from, to": "seconds or words", "avoid": "words: keeps off", "id": "its name"},
        "path": "on thing, group, mesh, model, text: path=\"0 0 0, 3 0 1 2s, #id\" time at loop ease, turn: looks where it goes (front +x), lean: into curves, ground: over hills. Slows in corners; same point twice waits. {travelled}: how far",
        "model": "<model src=\"x.glb\" play=\"Run, Walk 6s\" speed=\"1\"/> 1 unit large; fit=\"none\": its own size",
        "text": "<text size=\"1\" fit=\"6 widest\" depth=\"0.2\" edge=\"#side\" round font weight>Halo</text>",
        "group": "<group id pos turn scale opacity from to> moves as one; float: rides the sea; join=\"#cup\": goes on from the last scene",
        "light": "<light pos color power reach/>; to cone=\"50\" beam=\"0.3\": a spotlight",
        "flame": "<flame pos size power light=\"off\"/>",
        "steam": "<steam on=\"#cup\" from to kind=\"smoke\"/>",
        "particles": "<particles pos rate life speed spread size grow gravity color opacity shine glow seed from to/>",
        "falling": "lands=\"1.8s\" falls tips push hang made=\"wood\" soft bounce mass grip solid: guide falls",
        "let": "<let open=\"ramp(t, 1, 2)\"/> names a formula; touch=\"#ball meets #cup\" or \"said now it\" a moment"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(inside: &str) -> World {
        let inside: String = inside.split_inclusive("/>").map(|x| x.strip_suffix("/>").map_or(x.to_string(), |x| format!("{x}></mesh>"))).collect();
        let page = scraper::Html::parse_fragment(&format!("<world camera=\"0 2 8\" look=\"0 1 0\">{inside}</world>"));
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        read(e, Path::new("."), 3.0, (1620, 1080, 30.0), &[]).unwrap_or_else(|m| panic!("{m}"))
    }

    #[test]
    fn fine_wood_comes_softly_as_the_camera_comes_near() {
        for i in 0..40 {
            let q = [i as f32 * 0.037, i as f32 * 0.0113, i as f32 * 0.0071];
            assert_eq!(close(q, 1.0 / 180.0), 0.0, "far away nothing is added");
            let mut last = 0.0;
            for k in (0..600).rev() {
                let now = close(q, k as f32 * 1e-5);
                assert!((now - last).abs() < 0.0015, "{q:?} at {k}: {last} {now}");
                last = now;
            }
        }
        let seen = (0..400).map(|i| close([0.3, i as f32 * 0.0031, 0.2], 0.0).abs()).fold(0.0, f32::max);
        assert!(seen > 0.05, "close to it the pores are there: {seen}");
    }

    #[test]
    fn a_picture_on_many_meshes_is_held_once_and_let_go_with_them() {
        let png = |v: u8| {
            let mut out = std::io::Cursor::new(vec![]);
            image::RgbaImage::from_fn(96, 80, |x, y| image::Rgba([x as u8, y as u8, v, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        let (one, other) = (png(17), png(18));
        let (a, b, c) = (Tex::shared(&one).unwrap(), Tex::shared(&one).unwrap(), Tex::shared(&other).unwrap());
        assert!(std::sync::Arc::ptr_eq(&a, &b) && !std::sync::Arc::ptr_eq(&a, &c));
        let gone = std::sync::Arc::downgrade(&a);
        let mut w = world(MIXED);
        let bare = w.weight();
        (w.things[0].mesh.mats[0].texture, w.things[1].mesh.mats[0].texture) = (Some(a), Some(b));
        let size = w.things[0].mesh.mats[0].texture.as_ref().unwrap().px.weight();
        assert_eq!(w.weight(), bare + size);
        drop(w);
        assert!(gone.upgrade().is_none());
        assert_eq!(Tex::shared(&one).unwrap().w, 96);
    }

    const MIXED: &str = r##"<mesh shape="plane" size="20 1 20" color="#dddddd"/><mesh shape="box" size="1 1 1" pos="-2 0.5 0"/><mesh shape="sphere" size="1" pos="{t} 0.5 0"/><group pos="2 0 0" turn="0 {t*40} 0"><mesh shape="box" size="1 2 1" pos="0 1 0"/></group><group pos="0 1 -2"><mesh shape="cone" size="1 1 1"/></group>"##;

    #[test]
    fn the_guide_says_what_stands_and_what_is_centred() {
        let low = |m: Mesh| m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        for kind in ["box", "sphere", "cylinder", "capsule", "cone", "torus", "wedge", "pyramid"] {
            let m = shape(kind, [1.0, 2.0, 1.0], 48, 0.3, 0.0, 360.0).unwrap();
            let high = m.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!((high + low(m)).abs() < 1e-3, "{kind}");
        }
        assert!(shape("box", [1.0, 2.0, 1.0], 48, 0.3, 0.1, 360.0).unwrap().pos.iter().any(|p| (p[1] + 1.0).abs() < 1e-3));
        let d = "M0 0 H100 V70 H0 Z M50 20 L70 50 H30 Z";
        for (kind, m) in [("cut", cut("M0 0 H60 V60 H0 Z", [1.0, 2.0, 0.2], 0.0).unwrap()), ("pressed", pressed(d, [2.0, 0.2, 1.0], 0.05).unwrap()), ("lathe", lathe("0 0, 0.4 0, 0.4 1", 24, 1.0).unwrap()), ("mountain", mountain([4.0, 2.0, 4.0], 60, 1.0))] {
            let y = low(m);
            assert!((-0.12..0.01).contains(&y), "{kind} {y}");
        }
        for kind in crate::scenery::SHAPES {
            if let Ok(m) = crate::scenery::shape(kind, [2.0, 2.0, 2.0], &|_| None, &colour) {
                println!("{kind} {:.2}", low(m));
            }
        }
        println!("leaf {:.2} flag {:.2} sea {:.2}", low(leaf([1.0, 1.0, 1.0], 0.35)), low(shape("flag", [1.0, 2.0, 1.0], 48, 0.3, 0.0, 360.0).unwrap()), low(shape("sea", [9.0, 0.5, 9.0], 48, 0.3, 0.0, 360.0).unwrap()));
    }

    #[test]
    fn a_body_has_no_hole_and_looks_outwards() {
        let bits = |p: V3| p.map(|v| (v + 0.0f32).to_bits());
        for cuts in ["0 1 1, 2 1 1", "0 0.2 0.2, 0.3 0.9 0.6, 1.8 1 0.8 0.1, 2.6 0.7 0.3", "0 0 0, 0.1 0.5 0.4, 1 0.8 1.2 0.4, 1.2 0 0 0.5", "-1 0 1, 0 1 1, 1 1 0", "0 1 1, 1 0 0, 2 1 1", "0 0 0, 1 2 0.1 1, 1.3 0.4 2 0.5, 5 0.1 0.1"] {
            for round in [0.0, 0.3, 0.8, 1.0] {
                for detail in [8, 48, 99] {
                    let m = body(cuts, round, detail, 1.5).unwrap();
                    assert!(m.pos.len() == m.nor.len() && m.pos.len() == m.uv.len() && m.tri.len() == m.tri_mat.len());
                    assert!(m.pos.iter().chain(&m.nor).flatten().all(|v| v.is_finite()) && m.uv.iter().flatten().all(|v| (-1e-4..=1.0001).contains(v)), "{cuts} {round}");
                    assert!(m.nor.iter().all(|n| (dot(*n, *n) - 1.0).abs() < 1e-3), "{cuts} {round}");
                    let mut edges: std::collections::HashMap<_, i32> = std::collections::HashMap::new();
                    let (mut volume, mut against) = (0.0, 0);
                    for t in &m.tri {
                        let [a, b, c] = t.map(|i| m.pos[i as usize]);
                        for (a, b) in [(a, b), (b, c), (c, a)] {
                            *edges.entry((bits(a), bits(b))).or_default() += 1;
                            *edges.entry((bits(b), bits(a))).or_default() -= 1;
                        }
                        let face = cross(sub(b, a), sub(c, a));
                        volume += dot(a, cross(b, c)) / 6.0;
                        let n = t.iter().fold([0.0; 3], |s, i| add(s, m.nor[*i as usize]));
                        against += (dot(face, n) < -1e-7) as usize;
                    }
                    assert!(edges.values().all(|n| *n == 0), "{cuts} round {round} detail {detail} has a hole");
                    assert!(volume > 0.0, "{cuts} {round} {volume}");
                    assert!(against * if detail == 8 { 50 } else { 200 } <= m.tri.len(), "{cuts} round {round} detail {detail}: {against} of {} look inwards", m.tri.len());
                }
            }
        }
    }

    #[test]
    fn a_body_runs_through_its_cuts_and_never_past_them() {
        let m = body("0 0.2 0.2, 0.3 0.9 0.6, 1.8 1 0.8 0.1, 2.6 0.7 0.3", 1.0, 48, 1.0).unwrap();
        let most = |c: usize| m.pos.iter().map(|p| p[c]).fold(f32::MIN, f32::max);
        assert!((most(0) - 2.6).abs() < 1e-5 && (most(2) - 0.5).abs() < 1e-5 && (most(1) - 0.5).abs() < 0.03, "{} {} {}", most(0), most(1), most(2));
        let front = |p: &V3| (p[0] - 1.8).abs() < 1e-5 && p[2] > 0.4999;
        assert!(m.pos.iter().zip(&m.uv).any(|(p, uv)| front(p) && (uv[1] - 0.5).abs() < 0.01 && (p[1] - 0.1).abs() < 1e-5));
        let volume = |round: f32| { let m = body("0 1 1, 2 1 1", round, 256, 1.0).unwrap(); m.tri.iter().map(|t| { let [a, b, c] = t.map(|i| m.pos[i as usize]); dot(a, cross(b, c)) / 6.0 }).sum::<f32>() };
        assert!((volume(0.0) - 2.0).abs() < 1e-3 && (volume(1.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-2 && volume(0.5) < 2.0 && volume(0.5) > volume(1.0));
        let square = body("0 1 1, 2 1 1", 0.0, 48, 1.0).unwrap();
        assert!(square.nor.iter().zip(&square.pos).filter(|(_, p)| p[1].abs() < 0.5 - 1e-6 || p[2].abs() < 0.5 - 1e-6).all(|(n, _)| n.iter().any(|v| v.abs() > 0.999)));
        let few = body("0 1 1, 2 1 1", 1.0, 8, 1.0).unwrap().tri.len();
        assert!(few * 8 < m.tri.len());
    }

    #[test]
    fn things_that_stand_still_are_shared_and_everything_keeps_its_place() {
        let w = world(MIXED);
        for t in [0.0, 0.7, 2.4] {
            let (own, shared) = (w.moved(t, w.alone(t, false, &|_| true, None)), w.placed(t, &w.fades(t)));
            assert!(own.iter().zip(w.set(t, false).iter()).all(|(a, b)| a.who == b.who && a.p == b.p && a.n == b.n));
            assert_eq!(own.len(), shared.iter().count());
            assert!(shared.fixed.len() > 14 && shared.moved.len() == 2 && shared.loose.is_empty(), "{} {}", shared.fixed.len(), shared.moved.len());
            assert!(own.iter().zip(shared.iter()).all(|(a, b)| (a.who, a.mat) == (b.who, b.mat) && a.p == b.p && a.n == b.n && a.rest == b.rest && a.uv == b.uv));
            assert!(shared.of(|_| true).zip(shared.iter()).all(|(f, l)| f.p == l.p && f.n() == l.n && f.uv() == l.uv));
        }
    }

    #[test]
    fn a_triangle_is_left_out_only_where_no_sample_can_touch_it() {
        let (mut kept, mut empty) = (0, 0);
        for i in 0..200_000u32 {
            let from = -4.0 + (i as f32 * 0.618_034).fract() * if i % 2 == 0 { 12.0 } else { 4000.0 };
            let to = from + (i as f32 * 0.414_213_57).fract() * 1.3;
            let touched = ((from - 0.51) as f64).ceil() <= ((to - 0.49) as f64).floor();
            assert!(!(touched && between(from, to)), "{from} {to}");
            empty += !touched as u32;
            kept += (!touched && !between(from, to)) as u32;
        }
        assert!(empty > 50_000 && kept * 10 < empty, "{kept} of {empty}");
    }

    fn sides(w: &World) -> Vec<usize> {
        w.things.iter().map(|th| th.mesh.tri.len()).collect()
    }

    #[test]
    fn a_ball_that_fades_gets_the_sides_its_outline_shows() {
        let ball = |size: &str, more: &str| sides(&world(&format!(r##"<mesh shape="plane" size="20 1 20" color="#dddddd"/><mesh shape="sphere" size="{size}" pos="0 1 0" {more}/>"##)))[1];
        let full = 48 * 24 * 2;
        assert_eq!(ball("1.6 0.1 0.4", ""), full);
        assert_eq!(ball("1.6 0.1 0.4", "opacity=\"0.5\""), full);
        assert!(ball("1.6 0.1 0.4", "opacity=\"{0.5}\"") < full / 2);
        assert!(ball("1.6 0.1 0.4", "opacity=\"{0.2}\"") < ball("1.6 0.1 0.4", "opacity=\"{0.9}\""));
        assert_eq!(ball("4", "opacity=\"{0.9}\""), full);
        assert_eq!(ball("1.6 0.1 0.4", "opacity=\"{t < 1 ? 1 : 0.2}\""), full);
    }

    #[test]
    fn small_round_things_get_fewer_sides_and_large_ones_and_large_shadows_keep_theirs() {
        let ball = |size: &str, more: &str| format!(r##"<mesh shape="plane" size="20 1 20" color="#dddddd"/><mesh shape="sphere" size="{size}" pos="0 1 0" {more}/>"##);
        let count = |inside: &str| sides(&world(inside))[1];
        let full = 48 * 24 * 2;
        assert_eq!(count(&ball("2", "")), full);
        assert!(count(&ball("0.1", "")) < full / 2);
        assert_eq!(count(&ball("0.1", "detail=\"48\"")), full);
        assert_eq!(count(&ball("0.1", "flat")), full);
        let near = r##"<mesh shape="sphere" size="0.1" pos="0 1 {t*2.6}"/>"##;
        let still = r##"<mesh shape="sphere" size="0.1" pos="0 1 0"/>"##;
        assert!(sides(&world(near))[0] > sides(&world(still))[0]);
        let lamp = r##"<mesh shape="plane" size="20 1 20"/><mesh shape="sphere" size="0.1" pos="0 1 0"/><light pos="0 1.2 0" to="0 0 0" cone="80" reach="9"/>"##;
        assert!(count(lamp) > count(&ball("0.1", "")));
    }

    #[test]
    fn the_sides_are_off_by_less_than_a_quarter_pixel_and_the_same_when_a_world_is_made_again() {
        for r in [0.3f32, 1.0, 4.0, 17.0, 60.0, 105.0] {
            let n = grain::sides(r, 4096) as f32;
            assert!(2.0 * r * (1.0 - (std::f32::consts::PI / n).cos()) <= grain::OFF, "{r} {n}");
        }
        for (size, n) in [([0.04, 0.9, 0.04], 12), ([0.5, 0.8, 0.5], 24), ([1.0, 1.0, 1.0], 32)] {
            let m = grain::pill(size, n);
            let (r, h) = (size[0] / 2.0, size[1] / 2.0);
            for p in &m.pos {
                let y = (p[1].abs() - (h - r)).max(0.0);
                assert!(((p[0] * p[0] + p[2] * p[2] + y * y).sqrt() - r).abs() < 1e-5);
            }
            assert!((m.pos.iter().map(|p| p[1]).fold(0.0, f32::max) - h).abs() < 1e-6);
        }
        let html = format!("<world camera=\"0 2 8\" look=\"0 1 0\">{}</world>", r##"<mesh shape="sphere" size="0.1" pos="{t} 1 0"></mesh><mesh shape="capsule" size="0.05 {0.3+t*0.2} 0.05" pos="1 1 0"></mesh><mesh shape="cone" size="0.2" pos="0 1 0"></mesh>"##);
        let page = scraper::Html::parse_fragment(&html);
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let made = read(e, Path::new("."), 3.0, (1620, 1080, 30.0), &[]).unwrap();
        let first = (sides(&made), made.things[1].remake.clone());
        let again = lend(made, 77, &html, Path::new("."), 3.0, vec![]).again().unwrap();
        assert_eq!((sides(&again), again.things[1].remake.clone()), first);
        assert!(first.0[0] < 48 * 24 * 2 && first.1.is_some_and(|x| x.0 == "pill"));
    }

    #[test]
    fn a_dropped_world_made_again_by_many_at_once_still_hears_the_sound_and_tells_of_a_lost_file() {
        let _alone = crate::room::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        use std::sync::{Arc, OnceLock};
        let dir = std::env::temp_dir().join(format!("pf-heard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 40, 40, 255])).save(dir.join("red.png")).unwrap();
        let html = r##"<world camera="0 2 8" look="0 1 0"><mesh shape="sphere" size="1" pos="0 {0.5 + loud(t) * 2} 0"></mesh><mesh shape="box" size="1 1 1" pos="2 0.5 0" texture="red.png"></mesh></world>"##;
        let lent = |level: fn(usize) -> f32, tag: u64| {
            let heard: crate::formula::Heard = Arc::new(OnceLock::from((0..400).map(|i| [level(i); 4]).collect::<Vec<_>>()));
            crate::formula::HEARD.set(Some((0.0, heard)));
            let page = scraper::Html::parse_fragment(html);
            let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
            let lent = lend(read(e, &dir, 3.0, (1620, 1080, 30.0), &[]).unwrap(), tag, html, &dir, 3.0, vec![]);
            crate::formula::HEARD.set(None);
            lent
        };
        let look = |l: &Lend| l.get().as_ref().as_ref().map(|w| [0.2, 0.9, 2.1].map(|t| w.frame(t, 90, 60)));
        let (loud, still) = (lent(|i| i as f32 % 37.0 / 37.0, 0x6865_6172_01), lent(|_| 0.0, 0x6865_6172_02));
        let before = look(&loud).unwrap();
        assert!(before != look(&still).unwrap());
        let hands = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
        for _ in 0..6 {
            assert!(crate::room::take::<Option<World>>(loud.tag).is_some());
            let all: Vec<_> = hands.install(|| (0..12usize).into_par_iter().with_max_len(1).map(|_| look(&loud)).collect());
            assert!(all.iter().all(|x| x.as_ref() == Some(&before)));
        }
        std::fs::remove_file(dir.join("red.png")).unwrap();
        crate::room::take::<Option<World>>(loud.tag);
        assert!(hands.install(|| look(&loud)).is_none());
        assert!(crate::clip::changed().is_some_and(|m| m.contains("changed or went away")));
        crate::clip::anew();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_world_that_goes_takes_its_shadow_map_and_light_grid_along() {
        let w = world(MIXED);
        w.frame(0.2, 90, 60);
        let id = w.id.0;
        let seen = || (MAPS.lock().unwrap().iter().filter(|x| x.1 == id).count(), NOOKS.lock().unwrap().iter().filter(|x| x.1 == id).count());
        let before = (0..50).map(|_| { w.frame(0.2, 90, 60); seen() }).find(|s| s.0 > 0 && s.1 > 0);
        assert!(before.is_some(), "a drawn world keeps a map and a grid: {:?}", seen());
        drop(w);
        assert_eq!(seen(), (0, 0));
    }

    #[test]
    fn a_cut_shadow_map_gives_the_same_light_as_a_whole_one() {
        let w = world(MIXED);
        let lits = w.set(0.7, false);
        let tris = lits.of(|who| who > 0);
        for sun in [[0.4f32, 0.8, 0.45], [-0.9, 0.2, 0.3]] {
            let cut = ShadowMap::new(w.id.0, tris.clone().filter(|l| w.still[l.who]), tris.clone().filter(|l| !w.still[l.who]), norm(sun), 0.06);
            let size = cut.size;
            let mut whole = ShadowMap { depth: vec![f32::MAX; size * size], spans: vec![[u32::MAX, 0]; size], part: [0, size - 1, 0, size - 1], base: None, lines: vec![], fine: vec![], rough: vec![], ..(*cut).clone() };
            whole.cast(tris.clone().map(|l| l.p));
            whole.sum((vec![], vec![]), 0..size.div_ceil(16));
            let moving: Vec<[V3; 3]> = tris.clone().filter(|l| !w.still[l.who]).map(|l| l.p).collect();
            let more = ShadowMap::over(cut.base.clone().unwrap(), &moving);
            assert!(cut.base.as_ref().unwrap().sums.get().is_some(), "the second use adds up what stands still once");
            for m in [&*cut, &more] {
                assert!(m.fine == whole.fine && m.rough == whole.rough && m.least == whole.least && m.depth == cut.depth);
            }
            assert!(cut.base.is_some() && cut.depth.len() * 2 < size * size, "only the rows of what moves are its own: {}", cut.depth.len());
            let mut back = vec![0.0; size * size];
            cut.whole(&mut back);
            assert!(back == whole.depth && cut.depth.len() < whole.depth.len(), "{} of {}", cut.depth.len(), whole.depth.len());
            for i in 0..14400 {
                let (x, z) = ((i % 120) as f32 * 0.09 - 5.4, (i / 120) as f32 * 0.09 - 5.4);
                let p = [x, 0.0, z];
                assert_eq!(cut.light(p, [0.0, 1.0, 0.0], false).to_bits(), whole.light(p, [0.0, 1.0, 0.0], false).to_bits(), "{p:?}");
            }
        }
    }

    #[test]
    fn a_small_texture_has_the_same_colours_as_a_full_one() {
        let px: Vec<[u8; 3]> = (0..=255u8).map(|v| [v, 255 - v, v / 2]).collect();
        let tint = [0.3, 1.0, 0.77];
        let small = Ink::small(std::sync::Arc::new(px.clone()), tint);
        for (i, p) in px.iter().enumerate() {
            let full = [0, 1, 2].map(|c| lin(p[c] as f32 / 255.0) * tint[c]);
            assert_eq!(small.at(i).map(f32::to_bits), full.map(f32::to_bits));
        }
        assert!(small.weight() < Ink::Full(vec![[0.0; 3]; 4096]).weight());
    }

    fn plain_bloom(out: &mut [u8], kept: &[u8], halo: Vec<[f32; 3]>, [w, h, hw, hh]: [usize; 4], gain: f32) {
        let sum: f32 = halo.iter().map(|c| c[0].max(c[1]).max(c[2]).min(1.5)).sum();
        if sum <= 0.0 {
            return;
        }
        let share = sum / (hw * hh) as f32;
        let gain = gain / (1.0 + (share / 0.014).powi(2));
        let tall = hh as f32;
        let layers = [(0.012, 0.5), (0.045, 0.7), (0.13, 0.8)].map(|(s, k)| (blurred(&halo, hw, hh, (s * tall).max(0.7)), k * gain));
        let light: Vec<[f32; 3]> = (0..hw * hh).map(|i| [0, 1, 2].map(|c| layers.iter().map(|(l, k)| l[i][c] * k).sum())).collect();
        let back: Vec<f32> = (0..256).map(|v| lin(v as f32 / 255.0)).collect();
        let table = shades();
        let loud: Vec<bool> = light.iter().map(|c| c[0].max(c[1]).max(c[2]) >= 0.0008).collect();
        for y in 0..h {
            let v = ((y as f32 + 0.5) / 8.0 - 0.5).clamp(0.0, hh as f32 - 1.0);
            let (y0, fy) = (v as usize, v.fract());
            let y1 = (y0 + 1).min(hh - 1);
            let (high, deep) = (&light[y0 * hw..(y0 + 1) * hw], &light[y1 * hw..(y1 + 1) * hw]);
            let rows = [&loud[y0 * hw..(y0 + 1) * hw], &loud[y1 * hw..(y1 + 1) * hw]];
            let Some(from) = (0..hw).find(|i| rows[0][*i] || rows[1][*i]) else { continue };
            let to = (0..hw).rev().find(|i| rows[0][*i] || rows[1][*i]).unwrap_or(from);
            for x in (from * 8).saturating_sub(8)..(to * 8 + 16).min(w) {
                let u = ((x as f32 + 0.5) / 8.0 - 0.5).clamp(0.0, hw as f32 - 1.0);
                let (x0, fx) = (u as usize, u.fract());
                let x1 = (x0 + 1).min(hw - 1);
                let (p, q, r, s) = (high[x0], high[x1], deep[x0], deep[x1]);
                let free = 1.0 - kept[y * w + x] as f32 / 255.0;
                let (gx, gy) = (1.0 - fx, 1.0 - fy);
                let mut g = [0.0f32; 3];
                for c in 0..3 {
                    g[c] = ((p[c] * gx + q[c] * fx) * gy + (r[c] * gx + s[c] * fx) * fy) * free;
                }
                let top = g[0].max(g[1]).max(g[2]);
                if top < 0.0008 {
                    continue;
                }
                let o = (y * w + x) * 4;
                let a = out[o + 3] as f32 / 255.0;
                let na = a + (1.0 - a) * top.min(1.0);
                for c in 0..3 {
                    let had = back[out[o + c] as usize] * a;
                    let now = (had + g[c] * (1.0 - had)) / na;
                    let raw = unroll(now);
                    out[o + c] = table[((raw * 0.25).clamp(0.0, 1.0).sqrt() * 16384.0 + 0.5) as usize].max(out[o + c]);
                }
                out[o + 3] = (na * 255.0 + 0.5) as u8;
            }
        }
    }

    #[test]
    fn the_quick_glow_is_the_plain_glow_to_the_last_bit() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        };
        let mut changed = 0;
        for (round, (w, h)) in [(320usize, 200usize), (200, 320), (333, 77), (9, 9), (640, 360), (17, 130)].into_iter().cycle().take(24).enumerate() {
            let (hw, hh) = (w.div_ceil(8), h.div_ceil(8));
            let solid = round % 3 == 0;
            let (mut px, mut kept) = (vec![0u8; w * h * 4], vec![0u8; w * h]);
            for (i, (p, k)) in px.as_chunks_mut::<4>().0.iter_mut().zip(&mut kept).enumerate() {
                p[3] = if solid || i / 37 % 3 > 0 { 255 } else { dice(256) as u8 };
                (0..3).for_each(|c| p[c] = dice(p[3] as u64 + 1) as u8);
                *k = if solid || i / 53 % 5 > 0 { 0 } else { dice(256) as u8 };
            }
            let mut halo = vec![[0.0f32; 3]; hw * hh];
            for _ in 0..1 + round * 2 {
                halo[dice((hw * hh) as u64) as usize] = [0; 3].map(|_| dice(3000) as f32 / 1000.0);
            }
            let (mut old, mut new, gain) = (px.clone(), px.clone(), 0.4 + dice(7) as f32 / 10.0);
            plain_bloom(&mut old, &kept, halo.clone(), [w, h, hw, hh], gain);
            bloom(&mut new, &kept, halo, [w, h, hw, hh], gain);
            assert!(old == new, "{w}x{h} round {round}");
            changed += (old != px) as usize;
        }
        assert!(changed >= 16, "the glow showed in {changed} of 24 pictures");
    }

    #[test]
    fn a_turn_worked_out_once_turns_every_corner_like_before() {
        let old = |p: V3, r: V3| {
            let both = |v: f32| {
                let (s, c) = crate::exact::sin_cos(v.to_radians() as f64);
                (s as f32, c as f32)
            };
            let ((sx, cx), (sy, cy), (sz, cz)) = (both(r[0]), both(r[1]), both(r[2]));
            let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
            let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
            [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy]
        };
        for i in 0..2000 {
            let r = [0, 1, 2].map(|c| rnd(i, c) * if i % 5 == 0 { 0.0 } else { 720.0 });
            let spin = Spin::new(r);
            for k in 0..8 {
                let p = [0, 1, 2].map(|c| rnd(i * 8 + k, c + 9) * 40.0);
                assert_eq!(spin.turn(p).map(f32::to_bits), old(p, r).map(f32::to_bits), "{p:?} turned by {r:?}");
            }
        }
    }

    #[test]
    fn shared_corners_give_back_every_corner_of_a_still_thing() {
        let mut lits: Vec<Lit> = vec![];
        for i in 0..4000u32 {
            let p = [0, 1, 2].map(|k| [0, 1, 2].map(|c| (rnd(i / 3 + k, c) * 9.0).round() * if i % 7 == 0 { -0.0 } else { 0.25 }));
            lits.push(Lit { p, rest: p, n: p, uv: [[0.0; 2]; 3], who: (i / 900) as usize, mat: 0 });
        }
        let (mut corners, mut fan, mut at) = (vec![], vec![], 0);
        for run in lits.chunk_by(|a, b| a.who == b.who) {
            let from = corners.len();
            joined(run, &mut corners, &mut fan);
            for l in run {
                assert_eq!(fan[at].map(|k| corners[from + k as usize].map(f32::to_bits)), l.p.map(|p| p.map(f32::to_bits)));
                at += 1;
            }
        }
        assert!(at == lits.len() && fan.len() == at && corners.len() * 2 < at * 3, "{} corners for {at} triangles", corners.len());
    }
}
