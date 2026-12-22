use crate::formula::{self, Expr, Names, Now};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

type V3 = [f32; 3];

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

pub struct Tex {
    pub w: u32,
    pub h: u32,
    pub px: Vec<V3>,
    pub a: Option<Vec<u8>>,
}

impl Tex {
    fn spot(&self, uv: [f32; 2]) -> usize {
        let u = uv[0].rem_euclid(1.0);
        let v = uv[1].rem_euclid(1.0);
        ((v * self.h as f32) as usize).min(self.h as usize - 1) * self.w as usize + ((u * self.w as f32) as usize).min(self.w as usize - 1)
    }
    fn at(&self, uv: [f32; 2]) -> V3 {
        self.px[self.spot(uv)]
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

fn noise(p: V3) -> f32 {
    let b = p.map(f32::floor);
    let f = [0, 1, 2].map(|i| p[i] - b[i]).map(|v| v * v * (3.0 - 2.0 * v));
    let b = b.map(|v| v as i32);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let row = |y: i32, z: i32| mix(cell(b[0], b[1] + y, b[2] + z), cell(b[0] + 1, b[1] + y, b[2] + z), f[0]);
    mix(mix(row(0, 0), row(1, 0), f[1]), mix(row(0, 1), row(1, 1), f[1]), f[2])
}

fn cloud(p: V3, octaves: usize, blur: f32) -> f32 {
    let (mut sum, mut k, mut f) = (0.0, 0.5, 1.0f32);
    for _ in 0..octaves {
        let seen = (1.0 - blur * f * 1.2).clamp(0.0, 1.0);
        if seen <= 0.0 {
            break;
        }
        sum += k * seen * noise(p.map(|v| v * f + 7.3 * f));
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

struct Surface {
    skin: Skin,
    grain: f32,
    long: usize,
    snow: Option<f32>,
    top: f32,
}

impl Surface {
    fn tint(&self, p: V3, n: V3, blur: f32) -> V3 {
        let q = p.map(|v| v / self.grain);
        let b = blur / self.grain;
        let fine = |f: f32| (1.0 - b * f * 1.2).clamp(0.0, 1.0);
        let (l, a, c) = (q[self.long], q[(self.long + 1) % 3], q[(self.long + 2) % 3]);
        let grey = |v: f32| [v, v, v];
        match self.skin {
            Skin::Wood => {
                let warp = cloud([l * 0.7, a * 2.2, c * 2.2], 3, b * 2.2);
                let ring = ((a * 1.7 + c * 2.3 + warp * 1.6) * 9.0).sin() * fine(4.0);
                let hair = noise([l * 3.0, a * 55.0, c * 55.0]) * fine(55.0);
                let v = 0.9 + ring * 0.11 + warp * 0.22 + hair * 0.09;
                [v, v * (0.985 + ring * 0.02), v * (0.96 + ring * 0.03)]
            }
            Skin::Planks => {
                let (edge, tone, id) = plank(q, b);
                let along = q[2] * 0.9 + id * 17.0;
                let warp = cloud([q[0] * 5.0 + id * 9.0, id * 3.0, along], 3, b * 5.0);
                let ring = ((q[0] * 6.0 + warp * 1.3) * 7.0).sin() * fine(7.0);
                let hair = noise([q[0] * 70.0, id, along * 3.0]) * fine(70.0);
                let v = (0.95 + tone * 0.13 + ring * 0.045 + warp * 0.1 + hair * 0.06) * (0.62 + 0.38 * edge);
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
                let vein = 1.0 - ((q[0] * 1.3 + q[1] * 2.1 + q[2] * 0.9 + w * 3.4) * 2.4).sin().abs();
                let v = vein.powi(7);
                [1.0 - v * 0.42 + w * 0.06, 1.0 - v * 0.4 + w * 0.06, 1.0 - v * 0.36 + w * 0.06]
            }
            Skin::Brushed => {
                let h = noise([l * 1.4, a * 90.0, c * 90.0]) * fine(90.0) + 0.6 * noise([l * 0.8, a * 28.0, c * 28.0]) * fine(28.0);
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
                let blade = noise([q[0] * 38.0, q[1] * 8.0, q[2] * 38.0]) * fine(38.0) + noise([q[0] * 14.0, q[1] * 4.0, q[2] * 14.0]) * 0.6 * fine(14.0);
                let v = 0.95 + big * 0.4 + blade * 0.17;
                [v * (1.0 + big * 0.25), v, v * 0.92]
            }
            Skin::Fabric => {
                let (x, y) = if n[1].abs() > 0.7 { (q[0], q[2]) } else { (q[0] + q[2], q[1]) };
                let k = fine(30.0);
                let w = (x * 180.0).sin() * (y * 180.0).sin() * k;
                grey(0.96 + w * 0.09 + cloud(q.map(|v| v * 3.0), 3, b * 3.0) * 0.1)
            }
            Skin::Rock => {
                let big = cloud(q.map(|v| v * 2.2), 5, b * 2.2);
                let layer = ((q[1] * 9.0 + big * 4.0).sin()) * fine(3.0);
                let v = 0.92 + big * 0.5 + layer * 0.06;
                [v, v * 0.985, v * 0.97]
            }
        }
    }

    fn high(&self, p: V3, n: V3, blur: f32) -> f32 {
        let q = p.map(|v| v / self.grain);
        let b = blur / self.grain;
        let fine = |f: f32| (1.0 - b * f * 1.2).clamp(0.0, 1.0);
        let (l, a, c) = (q[self.long], q[(self.long + 1) % 3], q[(self.long + 2) % 3]);
        match self.skin {
            Skin::Wood if fine(55.0) > 0.0 => noise([l * 3.0, a * 55.0, c * 55.0]) * fine(55.0) * 0.004,
            Skin::Planks => plank(q, b).0 * 0.008,
            Skin::Wood | Skin::Marble => 0.0,
            Skin::Stone => cloud(q.map(|v| v * 24.0), 2, b * 24.0) * 0.004,
            Skin::Brushed if fine(90.0) > 0.0 => noise([l * 1.4, a * 90.0, c * 90.0]) * fine(90.0) * 0.0012,
            Skin::Brushed => 0.0,
            Skin::Crust => cloud(q.map(|v| v * 3.0), 3, b * 3.0) * 0.03 + cloud(q.map(|v| v * 19.0), 2, b * 19.0) * 0.014,
            Skin::Brick => {
                let m = [0, 1, 2].map(|i| n[i].abs());
                let (u, v) = if m[1] > m[0] && m[1] > m[2] { (q[0], q[2]) } else if m[0] > m[2] { (q[2], q[1]) } else { (q[0], q[1]) };
                let row = (v * 7.0).floor();
                let x = u * 3.0 + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
                let (fx, fy) = (x - x.floor(), v * 7.0 - row);
                let soft = (b * 7.0).max(0.03);
                smooth(0.07 - soft * 0.5, 0.07 + soft, (fx.min(1.0 - fx) * 2.33).min(fy.min(1.0 - fy))) * 0.015
            }
            Skin::Grass => noise([q[0] * 38.0, q[1] * 8.0, q[2] * 38.0]) * fine(38.0) * 0.012,
            Skin::Fabric => {
                let (x, y) = if n[1].abs() > 0.7 { (q[0], q[2]) } else { (q[0] + q[2], q[1]) };
                (x * 180.0).sin() * (y * 180.0).sin() * fine(30.0) * 0.002
            }
            Skin::Rock => cloud(q.map(|v| v * 2.2), 4, b * 2.2) * 0.07,
        }
    }
}

impl Mat {
    pub fn plain(color: V3) -> Mat {
        Mat { color, texture: None, metal: 0.0, rough: 0.6, alpha: 1.0, cut: None, blend: false, glow: false }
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
}

impl Num {
    fn at(&self, t: f64) -> f32 {
        match self {
            Num::Still(v) => *v,
            Num::Live(e) => e.at(&Now { t, u: 0.0, slots: &[] }) as f32,
        }
    }
}

thread_local! {
    static LETS: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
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
            Some(f) => formula::read(&LETS.with_borrow(|l| spell(f, l)), &Names::new(), false).map(Num::Live),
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
    let c = crate::style::color(v)?;
    let [r, g, b, _] = c.components;
    Ok([lin(r), lin(g), lin(b)])
}

pub fn lin(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn roll(c: f32) -> f32 {
    if c <= 0.75 { c } else { 0.75 + 0.25 * (1.0 - (-(c - 0.75) / 0.25).exp()) }
}

fn rich(c: V3) -> V3 {
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let c = c.map(|v| (light + (v - light) * 1.14).max(0.0));
    let top = c[0].max(c[1]).max(c[2]);
    let low = c[0].min(c[1]).min(c[2]);
    if top <= 0.55 {
        return c;
    }
    let held = 0.55 + 0.33 * (1.0 - (-(top - 0.55) / 0.33).exp());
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

struct Shot {
    at: f64,
    end: f64,
    time: f64,
    who: Vec<usize>,
    angle: Num,
    height: Num,
    free: [f32; 4],
    fill: f32,
    push: f32,
    still: bool,
    sets: Vec<Vec<V3>>,
}

struct Prop {
    name: String,
    named: bool,
    who: Vec<usize>,
}

struct Lamp {
    pos: Vec<Num>,
    color: V3,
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
    fn new(tris: &[&Lit], at: V3, dir: V3, half: f32, reach: f32) -> Self {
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
        let peak = |s: f32| 2.0 * (s.sin() - 1.0).exp() - 0.73;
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
        let f = |x: f32, z: f32| {
            let a = (1.0 - blur * 3.0).clamp(0.0, 1.0);
            let b = (1.0 - blur * 9.0).clamp(0.0, 1.0);
            noise([x * 2.1, z * 3.0 - t * 1.1, t * 0.7]) * 0.05 * a + noise([x * 6.3 + 4.0, z * 8.0 - t * 2.0, t * 1.1]) * 0.014 * b
        };
        let e = blur.max(0.01);
        let h = f(x, z);
        [(f(x + e, z) - h) / e, (f(x, z + e) - h) / e]
    }
}

struct Group {
    pos: Vec<Num>,
    turn: Vec<Num>,
    scale: Vec<Num>,
    fade: Num,
    show: Option<(f64, f64)>,
    float: bool,
}

struct Thing {
    mesh: Mesh,
    outer: Option<Mesh>,
    size: Option<Vec<Num>>,
    remake: Option<(String, usize, f32)>,
    tint: Option<(V3, V3, Num, usize)>,
    surface: Option<Surface>,
    wave: Option<(f32, f32, f32)>,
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
    flat: bool,
    ground: bool,
    closed: bool,
    endless: bool,
    emit: Option<Emit>,
    show: Option<(f64, f64)>,
}

pub struct World {
    things: Vec<Thing>,
    groups: Vec<Group>,
    lamps: Vec<Lamp>,
    shots: Vec<Shot>,
    props: Vec<Prop>,
    floor: Option<f32>,
    camera: Vec<Num>,
    look: Vec<Num>,
    fov: Num,
    air: Air,
    moods: Vec<(f64, f64, Air)>,
    shadows: bool,
    aa: usize,
    orbit: Option<f64>,
}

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
}

const AIR: [&str; 8] = ["sun", "sunlight", "sky", "ground", "background", "haze", "spot", "stars"];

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
            stars: a("stars").map(|v| if v.trim().is_empty() { Ok(1.0) } else { v.parse::<f32>().map_err(|_| format!("stars=\"{v}\" is how many stars the sky has: 1 is a clear night, 3 is full of them, 0 is none")) }).transpose()?.unwrap_or(0.0).clamp(0.0, 6.0),
            haze: a("haze").map(|v| v.parse::<f32>().map_err(|_| format!("haze=\"{v}\" is how far away things fade into the sky, in units, like haze=\"30\""))).transpose()?.map(|v| v.max(0.5)),
            spot,
            dim: if spot.is_some() { 1.0 } else { 0.0 },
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

fn mood(name: Option<&str>) -> Result<&'static [(&'static str, &'static str)], String> {
    Ok(match name.map(str::trim) {
        None => &[],
        Some("day") => &[("sun", "-1 2.2 1.3"), ("sunlight", "#fff6e8"), ("sky", "#dfe8f4"), ("ground", "#8d8272"), ("background", "sky #4a82cf"), ("haze", "70")],
        Some("golden") => &[("sun", "-2 0.75 1.2"), ("sunlight", "#ffc98a"), ("sky", "#c9cde0"), ("ground", "#6e4a33"), ("background", "sky #5f7fc4 #ffc08a"), ("haze", "55")],
        Some("studio") => &[("sun", "-1 2 1.6"), ("sunlight", "#fffaf2"), ("sky", "#f2ede6"), ("ground", "#2c2622"), ("background", "#0f0f12"), ("spot", "3")],
        Some("soft") => &[("sun", "-0.6 2.5 1.4"), ("sunlight", "#fffdf8"), ("sky", "#ffffff"), ("ground", "#d9d2c8"), ("background", "#f4f1ec")],
        Some("night") => &[("sun", "1 1.4 1"), ("sunlight", "#9fb6ff"), ("sky", "#3a4a78"), ("ground", "#141824"), ("background", "sky #0d1630 #2b3a66"), ("haze", "45"), ("stars", "1")],
        Some(v) => return Err(format!("light=\"{v}\" is not a light. Use day, golden, studio, soft or night (each sets sun, sky, ground, background and haze; any of those you also give wins)")),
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

fn gather<'a>(e: scraper::ElementRef<'a>, inside: &[usize], groups: &mut Vec<Group>, out: &mut Vec<(scraper::ElementRef<'a>, Vec<usize>)>) -> Result<(), String> {
    for c in e.children().filter_map(scraper::ElementRef::wrap) {
        if c.value().name() == "let" {
            continue;
        }
        if c.value().name() != "group" {
            out.push((c, inside.to_vec()));
            continue;
        }
        let get = |k: &str, d: &str, want: usize, f: f32| nums(c.value().attr(k).unwrap_or(d), want, f).map_err(|m| format!("<group> {k}: {m}"));
        groups.push(Group { pos: get("pos", "0 0 0", 3, 0.0)?, turn: get("turn", "0 0 0", 3, 0.0)?, scale: get("scale", "1", 3, 1.0)?, fade: get("opacity", "1", 1, 1.0)?.remove(0), show: shown(c), float: c.value().attr("float").is_some() });
        let mut chain = vec![groups.len() - 1];
        chain.extend_from_slice(inside);
        gather(c, &chain, groups, out)?;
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

fn pipe(path: &str, r: f32, n: usize, sharp: bool) -> Result<Mesh, String> {
    let stops: Vec<V3> = path
        .split(',')
        .map(|x| x.split_whitespace().filter_map(|v| v.parse().ok()).collect::<Vec<f32>>())
        .map(|v| <[f32; 3]>::try_from(v).map_err(|_| "path is the points a pipe runs through, x y z each, like path=\"0 0 0, 0 1 0, 0.5 1.4 0\"".to_string()))
        .collect::<Result<_, _>>()?;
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
    Ok(m)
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

fn cut(d: &str, size: [f32; 3]) -> Result<Mesh, String> {
    use vello_cpu::kurbo::{Affine, BezPath, Shape};
    let path = BezPath::from_svg(d).map_err(|_| "d is an outline like in an SVG path, like d=\"M0 0 H60 L80 30 V60 H0 Z\"".to_string())?;
    let b = path.bounding_box();
    if b.width() < 1e-6 || b.height() < 1e-6 {
        return Err("d is an outline like in an SVG path, like d=\"M0 0 H60 L80 30 V60 H0 Z\"".into());
    }
    let mut m = extrude(&(Affine::scale_non_uniform(200.0 / b.width(), 200.0 / b.height()) * path), 1.0, size[2])?;
    for (p, n) in m.pos.iter_mut().zip(&mut m.nor) {
        *p = [p[0] * size[0] / 2.0, p[1] * size[1] / 2.0, p[2]];
        *n = norm([n[0] * size[1], n[1] * size[0], n[2] * size[0].max(size[1])]);
    }
    m.mats.truncate(1);
    m.tri_mat.fill(0);
    Ok(m)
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
                    for (iv, v) in vs.iter().enumerate() {
                        for (iu, u) in us.iter().enumerate() {
                            let mut x = [0.0f32; 3];
                            x[axis] = side * half[axis];
                            x[ua] = *u;
                            x[va] = *v;
                            let q = [0, 1, 2].map(|i| x[i].clamp(-(half[i] - r), half[i] - r));
                            let nn = norm(sub(x, q));
                            m.pos.push(add(q, mul(nn, r)));
                            m.nor.push(nn);
                            m.uv.push([iu as f32 / (us.len() - 1) as f32, 1.0 - iv as f32 / (vs.len() - 1) as f32]);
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
        _ => return Err(format!("shape=\"{kind}\" is not known. Use box, sphere, cylinder, capsule, cone, torus, wedge, pyramid, plane, lathe (with profile=), mountain, flag, sea, pipe (with path=), leaf or cut (with d=)")),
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

pub fn read(e: scraper::ElementRef, dir: &Path, long: f64, texts: &[vello_cpu::kurbo::BezPath]) -> Result<World, String> {
    let mut texts = texts.iter();
    let mut lets: Vec<(String, String)> = vec![];
    for l in e.descendants().filter_map(scraper::ElementRef::wrap).filter(|c| c.value().name() == "let" && !c.ancestors().filter_map(scraper::ElementRef::wrap).any(|x| x.value().name() == "skin")) {
        lets.extend(l.value().attrs().map(|(n, v)| (n.to_ascii_lowercase(), v.trim().trim_start_matches('{').trim_end_matches('}').to_string())));
    }
    LETS.with_borrow_mut(|l| *l = lets);
    let a = |k: &str| e.value().attr(k);
    let triple = |k: &str, d: &str| nums(a(k).unwrap_or(d), 3, 0.0).map_err(|m| format!("{k}: {m}"));
    let mut things = vec![];
    let (mut groups, mut parts) = (vec![], vec![]);
    gather(e, &[], &mut groups, &mut parts)?;
    let mut lamps = vec![];
    let mut aims = vec![];
    let mut turns = vec![];
    let mut props: Vec<Prop> = vec![];
    let mut floor: Option<f32> = None;
    for (c, inside) in parts {
        if c.value().name() == "shot" {
            aims.push(c);
            continue;
        }
        if c.value().name() == "mood" {
            turns.push(c);
            continue;
        }
        if c.value().name() == "light" {
            let get = |k: &str, d: &str, want: usize| nums(c.value().attr(k).unwrap_or(d), want, 0.0).map_err(|m| format!("<light> {k}: {m}"));
            lamps.push(Lamp { pos: get("pos", "0 1 0", 3)?, color: colour(c.value().attr("color").unwrap_or("#ffd9a0")).map_err(|m| format!("<light> color: {m}"))?, power: get("power", "1", 1)?.remove(0), reach: get("reach", if c.value().attr("to").or(c.value().attr("cone")).is_some() { "8" } else { "4" }, 1)?.remove(0), inside, show: shown(c), flame: None, grow: Num::Still(1.0), cone: if ["to", "cone", "beam"].iter().any(|k| c.value().attr(k).is_some()) { Some((get("to", "0 0 0", 3)?, get("cone", "50", 1)?.remove(0), get("beam", "0.3", 1)?.remove(0))) } else { None } });
            continue;
        }
        let tag = c.value().name();
        let g = |k: &str| c.value().attr(k);
        let place = format!("<{tag}>");
        let mut rig = None;
        let mut speed = Num::Still(1.0);
        let mut grows = None;
        let mut remake = None;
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
                let detail = g("detail").and_then(|v| v.parse().ok()).unwrap_or(48usize).clamp(8, 256);
                let tube = g("tube").map(|v| v.parse::<f32>().map_err(|_| format!("{place} tube=\"{v}\" is the tube's radius as a share of the ring's radius (half its size), from 0.01 to 0.5, like tube=\"0.08\""))).transpose()?.unwrap_or(0.3).clamp(0.01, 0.5);
                let round = g("round").map(|v| v.parse::<f32>().map_err(|_| format!("{place} round=\"{v}\" is how round a box's edges are in units, like round=\"0.08\""))).transpose()?.unwrap_or(0.0).max(0.0);
                let arc = g("arc").map(|v| v.parse::<f32>().map_err(|_| format!("{place} arc=\"{v}\" is how much of a torus is there, in degrees, like arc=\"180\" for half a ring"))).transpose()?.unwrap_or(360.0).clamp(1.0, 360.0);
                if grows.is_some() && (kind == "capsule" || (kind == "box" && round > 0.0)) {
                    remake = Some((kind.to_string(), detail, round));
                }
                match kind {
                    "lathe" => lathe(g("profile").unwrap_or(""), detail, size[0]).map_err(|x| format!("{place} {x}"))?,
                    "pipe" => pipe(g("path").unwrap_or(""), g("tube").and_then(|v| v.parse().ok()).unwrap_or(0.05), g("detail").map_or(14, |_| detail), g("sharp").is_some()).map_err(|x| format!("{place} {x}"))?,
                    "leaf" => leaf(size, g("bend").and_then(|v| v.parse().ok()).unwrap_or(0.35)),
                    "cut" => cut(g("d").unwrap_or(""), size).map_err(|x| format!("{place} {x}"))?,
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
                let (m, r) = crate::model::load(dir, src, g("play")).map_err(|m| format!("{place} {m}"))?;
                rig = r;
                m
            }
            "text" => {
                let size = g("size").map(|v| v.parse::<f32>().map_err(|_| format!("{place} size=\"{v}\" is the letter size in units, like size=\"1\""))).transpose()?.unwrap_or(1.0);
                let depth = g("depth").map(|v| v.parse::<f32>().map_err(|_| format!("{place} depth=\"{v}\" is how thick the letters are, like depth=\"0.2\""))).transpose()?.unwrap_or(0.2 * size);
                let path = texts.next().ok_or(format!("{place} has no words"))?;
                let mut m = extrude(path, size, depth).map_err(|x| format!("{place} {x}"))?;
                if let Some(c) = g("edge") {
                    m.mats[1].color = colour(c).map_err(|x| format!("{place} edge: {x}"))?;
                }
                m
            }
            other => return Err(format!("<{other}> can't be inside <world>. Use <mesh shape=\"box\"/>, <model src=\"chair.glb\"/>, <text>Halo</text>, <particles/>, <flame/>, <light pos=\"0 1 0\"/>, <shot/> or a <group> of them")),
        };
        let mut tint = None;
        if let Some(cv) = g("color") {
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
        if let Some(k) = c.children().filter_map(scraper::ElementRef::wrap).find(|k| k.value().name() == "skin") {
            let num = |n: &str, d: u32| k.value().attr(n).and_then(|v| v.trim_end_matches("px").parse::<u32>().ok()).unwrap_or(d).clamp(16, 4096);
            let (sw, sh) = (num("width", 1024), num("height", 512));
            let src = format!(r#"<film width="{sw}" height="{sh}" fps="30"><scene duration="1s">{}</scene></film>"#, k.inner_html());
            let (f, probs) = crate::film::read(&src, &dir.join("skin.html")).map_err(|m| format!("{place} <skin>: {m}"))?;
            if let Some(p) = probs.iter().find(|p| p.error) {
                return Err(format!("{place} <skin>: {}", p.text));
            }
            let shot = crate::draw::shot(&f, 0.0);
            let mut cv = crate::draw::Canvas::new(&f);
            let raw = cv.draw(&shot.ops, true);
            let un = |i: usize| {
                let a = raw[i * 4 + 3] as f32 / 255.0;
                [0, 1, 2].map(|c| if a > 0.0 { lin((raw[i * 4 + c] as f32 / 255.0 / a).min(1.0)) } else { 0.0 })
            };
            let n = f.w as usize * f.h as usize;
            let px = (0..n).map(un).collect();
            let a = (0..n).any(|i| raw[i * 4 + 3] < 255).then(|| (0..n).map(|i| raw[i * 4 + 3]).collect());
            if let Some(m) = mesh.mats.first_mut() {
                m.texture = Some(std::sync::Arc::new(Tex { w: f.w as u32, h: f.h as u32, px, a }));
                if m.texture.as_ref().is_some_and(|t| t.a.is_some()) && m.cut.is_none() && !m.blend {
                    m.cut = Some(0.5);
                }
            }
        }
        if let Some(file) = g("texture") {
            let bytes = crate::film::fetch(dir, file).map_err(|m| format!("{place} texture: {m}"))?;
            let img = image::load_from_memory(&bytes).map_err(|e| format!("{place} texture \"{file}\" can't be read: {e}"))?.to_rgba8();
            let (w, h) = img.dimensions();
            let px = img.pixels().map(|p| [lin(p[0] as f32 / 255.0), lin(p[1] as f32 / 255.0), lin(p[2] as f32 / 255.0)]).collect();
            let a = img.pixels().any(|p| p[3] < 255).then(|| img.pixels().map(|p| p[3]).collect());
            let cut = a.is_some();
            if let Some(m) = mesh.mats.first_mut() {
                m.texture = Some(std::sync::Arc::new(Tex { w, h, px, a }));
                if cut && m.cut.is_none() && !m.blend {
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
            let v: Vec<f32> = g("speed").unwrap_or("0 1 0").split_whitespace().filter_map(|x| x.parse().ok()).collect();
            let vel = match v[..] {
                [a, b, c] => [a, b, c],
                _ => return Err(format!("{place} speed is where the particles fly, in units a second, like speed=\"0 1.5 0\"")),
            };
            let base = mesh.mats[0].clone();
            let alpha = base.alpha;
            mesh.mats = (1..=8).map(|k| Mat { alpha: k as f32 / 8.0, blend: k < 8 || alpha < 1.0, ..base.clone() }).collect();
            mesh.tri_mat = vec![0; mesh.tri.len()];
            Some(Emit { rate: one("rate", 30.0)?.clamp(0.1, 400.0), life: one("life", 1.5)?.clamp(0.05, 30.0), vel, spread: one("spread", 0.3)?.max(0.0), size: one("size", 0.06)?.max(0.001), grow: one("grow", 1.0)?.max(0.0), gravity: one("gravity", 0.0)?, alpha, seed: one("seed", 1.0)? as u32 })
        } else {
            None
        };
        let skin = match g("surface") {
            Some("water") if matches!(g("shape"), Some("plane" | "sea")) => None,
            Some("water") => return Err(format!("{place} surface=\"water\" is for a plane (a pool, a puddle). For moving waves use <mesh shape=\"sea\" size=\"24 0.5 16\"/>")),
            Some(v) => Some(SKINS.iter().find(|k| k.0 == v).map(|k| k.1).ok_or(format!("{place} surface=\"{v}\" is not a surface. Use {}", SKINS.map(|k| k.0).join(", ")))?),
            None if g("shape") == Some("mountain") => Some(Skin::Rock),
            None => None,
        };
        let skin = if skin == Some(Skin::Wood) && g("shape") == Some("plane") { Some(Skin::Planks) } else { skin };
        let surface = skin.map(|skin| -> Result<Surface, String> {
            let (lo, hi) = mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
            let span = [0, 1, 2].map(|i| hi[i] - lo[i]);
            let long = (0..3).max_by(|a, b| span[*a].total_cmp(&span[*b])).unwrap_or(0);
            let wide = span.iter().cloned().fold(0.0, f32::max);
            let grain = one("grain", if skin == Skin::Rock { (wide / 2.5).max(1.0) } else { 1.0 })?.max(0.01);
            Ok(Surface { skin, grain, long, snow: g("snow").map(|_| one("snow", 0.6)).transpose()?, top: hi[1] })
        });
        let surface = surface.transpose()?;
        let wave = if g("shape") == Some("flag") { Some((one("wave", 0.12)?, mesh.pos.iter().map(|p| p[0]).fold(0.0, f32::max).max(1e-4), one("wind", 1.0)?)) } else { None };
        let sea = if tag == "mesh" && (g("shape") == Some("sea") || g("surface") == Some("water")) {
            let waves = g("shape") == Some("sea");
            let deep = mesh.pos.iter().map(|p| p[2]).fold(0.0, f32::max).max(0.01);
            let tall = if waves { g("size").and_then(|v| v.split_whitespace().nth(1)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.5) } else { 0.0 };
            Some(Sea { amp: tall * 0.58, long: one("length", (tall * 6.0).max(1.2))?.max(0.05), speed: one("wind", 1.0)?, deep, shore: g("shore").is_some() })
        } else {
            None
        };
        let endless = g("shape") == Some("plane") && mesh.pos.iter().map(|p| p[0].abs().min(p[2].abs())).fold(f32::MAX, f32::min) >= 6.0;
        let flame = (tag == "flame").then(|| things.len() as u32 + 1);
        if flame.is_some() && g("light") != Some("off") {
            let s: f32 = g("size").and_then(|v| v.parse().ok()).unwrap_or(0.4);
            let mut pos = num3("pos", "0 0 0", 0.0)?;
            pos[1] = match &pos[1] {
                Num::Still(v) => Num::Still(v + s * 0.55),
                live => live.clone(),
            };
            lamps.push(Lamp { pos, color: colour("#ff9d45")?, power: Num::Still(one("power", 1.6)?), reach: Num::Still(s * 14.0), inside: inside.clone(), show: shown(c), flame, grow: num3("scale", "1", 1.0)?.remove(1), cone: None });
        }
        if tag == "mesh" && g("glow").is_some() && g("light") != Some("off") && lamps.len() < 8 {
            let size: Vec<f32> = g("size").unwrap_or("1").split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let (thin, wide) = (size.iter().copied().fold(f32::MAX, f32::min), size.iter().copied().fold(0.0f32, f32::max));
            if (0.08..=1.2).contains(&thin) && wide <= 1.6 {
                let power = match nums(g("opacity").unwrap_or("1"), 1, 1.0)?.remove(0) {
                    Num::Still(v) => Num::Still(v * 0.8),
                    live => live,
                };
                lamps.push(Lamp { pos: num3("pos", "0 0 0", 0.0)?, color: tint.as_ref().map_or_else(|| colour(g("color").unwrap_or("#ffffff")), |t| Ok(t.0)).map_err(|m| format!("{place} color: {m}"))?, power, reach: Num::Still(1.2 + wide * 6.0), inside: inside.clone(), show: shown(c), flame: None, grow: Num::Still(1.0), cone: None });
            }
        }
        let shine = match g("shine") {
            Some(v) => Some(v.parse::<f32>().map_err(|_| format!("{place} shine=\"{v}\" is a number from 0 to 1"))?.clamp(0.0, 1.0)),
            None if sea.is_some() => Some(0.55),
            None if tag == "mesh" => Some(match skin {
                Some(Skin::Crust) => 0.12,
                Some(Skin::Stone | Skin::Rock | Skin::Brick | Skin::Fabric | Skin::Grass) => 0.05,
                Some(Skin::Marble) => 0.7,
                _ => 0.35,
            }),
            None if tag == "particles" => Some(0.0),
            None => None,
        };
        let me = things.len();
        for name in std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).filter_map(|x| x.value().attr("id")) {
            let name = format!("#{name}");
            match props.iter_mut().find(|p| p.name == name) {
                Some(p) => p.who.push(me),
                None => props.push(Prop { name, named: true, who: vec![me] }),
            }
        }
        if tag == "mesh" && g("shape") == Some("plane") {
            floor = Some(num3("pos", "0 0 0", 0.0)?[1].at(0.0)).filter(|_| inside.is_empty()).or(floor);
        }
        let outer = (rig.is_none() && wave.is_none() && sea.is_none() && flame.is_none() && emit.is_none() && mesh.pos.len() > 60).then(|| {
            let mut keep: Vec<u32> = around(110).iter().filter_map(|d| (0..mesh.pos.len() as u32).max_by(|a, b| dot(mesh.pos[*a as usize], *d).total_cmp(&dot(mesh.pos[*b as usize], *d)))).collect();
            keep.sort_unstable();
            keep.dedup();
            let pick = |k: &u32| mesh.pos[*k as usize];
            Mesh { pos: keep.iter().map(pick).collect(), nor: vec![[0.0, 1.0, 0.0]; keep.len()], uv: vec![], tri: (0..keep.len() as u32).map(|i| [i, i, i]).collect(), mats: mesh.mats.iter().take(1).cloned().collect(), tri_mat: vec![] }
        });
        let closed = tag == "mesh" && g("arc").is_none() && matches!(g("shape"), Some("box" | "sphere" | "cylinder" | "capsule" | "cone" | "torus" | "wedge" | "pyramid"));
        things.push(Thing { mesh, closed, outer, surface, remake, tint, wave, sea, flame, size: grows, fade, inside, rig, speed, pos: num3("pos", "0 0 0", 0.0)?, turn: num3("turn", "0 0 0", 0.0)?, scale: num3("scale", "1", 1.0)?, shine, flat: g("flat").is_some(), ground: c.value().name() == "mesh" && matches!(g("shape"), Some("plane" | "sea")), endless, emit, show: shown(c) });
    }
    if things.is_empty() {
        return Err("<world> is empty. Put shapes in it: <mesh shape=\"box\" color=\"#e4572e\" turn=\"0 {t*40} 0\"/>".into());
    }
    let whole: Vec<usize> = (0..things.len()).filter(|k| !things[*k].ground).collect();
    for k in &whole {
        let th: &Thing = &things[*k];
        if props.iter().filter(|p| !p.named).count() < 400 && th.emit.is_none() && th.flame.is_none() && !th.mesh.mats.iter().any(|m| m.glow || m.alpha < 0.5) {
            let near = props.iter().filter(|p| p.named && p.who.contains(k)).min_by_key(|p| p.who.len()).map(|p| p.name.clone());
            props.push(Prop { name: near.unwrap_or(format!("object {}", k + 1)), named: false, who: vec![*k] });
        }
    }
    let mut shots: Vec<Shot> = vec![];
    for c in aims {
        let g = |k: &str| c.value().attr(k);
        let secs = |k: &str, d: f64| g(k).map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("<shot> {k}=\"{v}\" is a time, like {k}=\"2.5s\""))).transpose().map(|v| v.unwrap_or(d));
        let part = |k: &str, d: f32| g(k).map(|v| v.parse::<f32>().map_err(|_| format!("<shot> {k}=\"{v}\" is a number, like {k}=\"{d}\""))).transpose().map(|v| v.unwrap_or(d));
        let mut who = vec![];
        for n in g("on").unwrap_or("").split_whitespace() {
            let n = format!("#{}", n.trim_start_matches('#'));
            let p = props.iter().find(|p| p.named && p.name == n).ok_or_else(|| {
                let known: Vec<&str> = props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect();
                format!("<shot> on=\"{n}\" is not in this world. {}", if known.is_empty() { "Give the object an id, like <group id=\"lamp\">".to_string() } else { format!("It has {}", known.join(", ")) })
            })?;
            who.extend(&p.who);
        }
        if who.is_empty() {
            who = whole.clone();
        }
        let level = match g("height") {
            Some("low") => "5",
            Some("eye") => "12",
            Some("high") => "35",
            Some("top") => "80",
            Some(v) => v,
            None => "12",
        };
        let mut free = [0.06f32, 0.06, 0.94, 0.94];
        let words: Vec<&str> = g("clear").unwrap_or("").split_whitespace().collect();
        for w in words.chunks(2) {
            let size = w.get(1).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).filter(|v| (0.0..=80.0).contains(v));
            let (Some(size), Some(side)) = (size, ["left", "top", "right", "bottom"].iter().position(|s| *s == w[0])) else {
                return Err("<shot> clear is the part of the picture to leave free for words, like clear=\"top 30%\" or clear=\"left 45%\"".into());
            };
            free[side] = if side < 2 { size / 100.0 + 0.02 } else { 0.98 - size / 100.0 };
        }
        if free[2] - free[0] < 0.1 || free[3] - free[1] < 0.1 {
            return Err("<shot> clear leaves no room for the objects".into());
        }
        shots.push(Shot { at: secs("at", 0.0)?, end: long, time: secs("time", 1.2)?.max(0.0), who, angle: nums(g("angle").unwrap_or("20"), 1, 0.0).map_err(|m| format!("<shot> angle: {m}"))?.remove(0), height: nums(level, 1, 0.0).map_err(|m| format!("<shot> height: {m}. Or use low, eye, high or top"))?.remove(0), free, fill: part("fill", 0.95)?, push: part("push", 1.0)?, still: g("still").is_some(), sets: vec![] });
    }
    shots.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut set = given(e, &[])?;
    let air = Air::read(&set)?;
    let mut moods = vec![];
    for m in turns {
        let secs = |k: &str| m.value().attr(k).map(|v| v.trim().trim_end_matches('s').parse::<f64>().map_err(|_| format!("<mood> {k}=\"{v}\" is a time, like {k}=\"3s\""))).transpose();
        let at = secs("at")?.ok_or("<mood> needs at=\"3s\", when the light starts to change: <mood at=\"3s\" over=\"4s\" light=\"golden\"/>")?;
        if m.value().attr("light").is_none() && AIR.iter().all(|k| m.value().attr(k).is_none()) {
            return Err("<mood> needs what the light becomes: light=\"day\", golden, studio, soft or night, or any of sun, sunlight, sky, ground, background, haze, stars and spot".into());
        }
        moods.push((at, secs("over")?.unwrap_or(2.0).max(0.0), m));
    }
    moods.sort_by(|a, b| a.0.total_cmp(&b.0));
    let moods = moods
        .into_iter()
        .map(|(at, over, m)| {
            set = given(m, &set)?;
            Ok((at, over, Air::read(&set)?))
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
        orbit: a("orbit").map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("orbit=\"{v}\" is the time of one turn, like orbit=\"12s\""))).transpose()?,
    };
    made.plan();
    Ok(made)
}

fn span(q: [[f32; 2]; 3], inv: f32, y: f32, x0: usize, x1: usize) -> (usize, usize) {
    let (mut lo, mut hi) = (x0 as f32, x1 as f32);
    for (a, b) in [(q[1], q[2]), (q[2], q[0]), (q[0], q[1])] {
        let slope = -(b[1] - a[1]) * inv;
        let start = ((b[0] - a[0]) * (y - a[1]) + (b[1] - a[1]) * (a[0] - 0.5)) * inv;
        if slope > 0.0 {
            lo = lo.max(-start / slope - 1.0);
        } else if slope < 0.0 {
            hi = hi.min(-start / slope + 1.0);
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

fn slope(q: &[[f32; 3]; 3], inv: f32, v: [f32; 3]) -> f32 {
    -((q[2][1] - q[1][1]) * v[0] + (q[0][1] - q[2][1]) * v[1] + (q[1][1] - q[0][1]) * v[2]) * inv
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

struct Lit {
    p: [V3; 3],
    rest: [V3; 3],
    n: [V3; 3],
    uv: [[f32; 2]; 3],
    who: usize,
    mat: u16,
}

fn turned(p: V3, r: V3) -> V3 {
    let (sx, cx) = r[0].to_radians().sin_cos();
    let (sy, cy) = r[1].to_radians().sin_cos();
    let (sz, cz) = r[2].to_radians().sin_cos();
    let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
    let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
    [p[0] * cy + p[2] * sy, p[1], -p[0] * sy + p[2] * cy]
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
    fn fades(&self, t: f64) -> Vec<f32> {
        let off = |s: &Option<(f64, f64)>| s.is_some_and(|(a, b)| t < a || t >= b);
        let own: Vec<f32> = self.groups.iter().map(|g| if off(&g.show) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }).collect();
        self.things.iter().map(|th| if off(&th.show) { 0.0 } else { th.inside.iter().fold(th.fade.at(t).clamp(0.0, 1.0), |k, g| k * own[*g]) }).collect()
    }

    fn group(&self, g: usize, t: f64) -> [V3; 3] {
        let g = &self.groups[g];
        let [mut pos, mut turn, sc]: [V3; 3] = [&g.pos, &g.turn, &g.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)));
        if let Some((th, sea)) = self.things.iter().find_map(|h| h.sea.as_ref().map(|s| (h, s))).filter(|_| g.float) {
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

    fn placed(&self, t: f64) -> Vec<Lit> {
        self.set(t, false)
    }

    fn set(&self, t: f64, rough: bool) -> Vec<Lit> {
        let mut out = self.alone(t, rough);
        let at: Vec<[V3; 3]> = (0..self.groups.len()).map(|g| self.group(g, t)).collect();
        for lit in &mut out {
            for g in &self.things[lit.who].inside {
                let [pos, turn, sc] = at[*g];
                lit.p = lit.p.map(|v| add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos));
                let inv = sc.map(|v| 1.0 / v.max(1e-6));
                lit.n = lit.n.map(|v| norm(turned([v[0] * inv[0], v[1] * inv[1], v[2] * inv[2]], turn)));
            }
        }
        out
    }

    fn alone(&self, t: f64, rough: bool) -> Vec<Lit> {
        let mut out = vec![];
        let fades = self.fades(t);
        for (who, th) in self.things.iter().enumerate() {
            if fades[who] <= 0.0 {
                continue;
            }
            let pos: V3 = [0, 1, 2].map(|i| th.pos[i].at(t));
            let turn: V3 = [0, 1, 2].map(|i| th.turn[i].at(t));
            let size: V3 = [0, 1, 2].map(|i| th.size.as_ref().map_or(1.0, |s| s[i].at(t)));
            let fresh = th.remake.as_ref().filter(|_| !rough).and_then(|(kind, n, round)| shape(kind, size.map(|v| v.max(1e-4)), *n, 0.3, *round, 360.0).ok());
            let sc: V3 = [0, 1, 2].map(|i| th.scale[i].at(t) * if fresh.is_some() { 1.0 } else { size[i] });
            let m = fresh.as_ref().or(th.outer.as_ref().filter(|_| rough)).unwrap_or(&th.mesh);
            if let Some(em) = &th.emit {
                let t = t as f32;
                let first = ((t - em.life) * em.rate).floor().max(0.0) as u32;
                let last = (t * em.rate).floor().max(0.0) as u32;
                for i in first..=last {
                    let born = i as f32 / em.rate;
                    let age = t - born;
                    if age < 0.0 || age >= em.life {
                        continue;
                    }
                    let k = age / em.life;
                    let s = em.seed;
                    let jit = [rnd(i, s * 3 + 1), rnd(i, s * 3 + 2), rnd(i, s * 3 + 3)];
                    let v = [0, 1, 2].map(|c| em.vel[c] + jit[c] * em.spread);
                    let start = [0, 1, 2].map(|c| pos[c] + jit[(c + 1) % 3] * em.spread * 0.15);
                    let at = [start[0] + v[0] * age, start[1] + v[1] * age - 0.5 * em.gravity * age * age, start[2] + v[2] * age];
                    let r = em.size * (1.0 + (em.grow - 1.0) * k) * (1.0 + 0.3 * rnd(i, s + 7)) * sc[0];
                    let a = em.alpha * (k / 0.12).min(1.0) * (1.0 - k).powf(0.8);
                    let level = ((a * 8.0).round() as i32).clamp(0, 8);
                    if level == 0 || r <= 0.0 {
                        continue;
                    }
                    for tri in &m.tri {
                        let idx = tri.map(|q| q as usize);
                        let pp = idx.map(|q| add(mul(m.pos[q], r), at));
                        let nn = idx.map(|q| m.nor[q]);
                        out.push(Lit { p: pp, rest: pp, n: nn, uv: [[0.0, 0.0]; 3], who, mat: (level - 1) as u16 });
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
            let bent: Option<(Vec<V3>, Vec<V3>)> = if let Some((amp, wide, wind)) = th.wave {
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
            let p: Vec<V3> = bp.iter().map(|v| add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos)).collect();
            let inv = [1.0 / sc[0].max(1e-6), 1.0 / sc[1].max(1e-6), 1.0 / sc[2].max(1e-6)];
            let n: Vec<V3> = bn.iter().map(|v| norm(turned([v[0] * inv[0], v[1] * inv[1], v[2] * inv[2]], turn))).collect();
            for (ti, tri) in m.tri.iter().enumerate() {
                let i = tri.map(|k| k as usize);
                if i.iter().any(|k| *k >= p.len()) {
                    continue;
                }
                let pp = i.map(|k| p[k]);
                let nn = if th.flat { [norm(cross(sub(pp[1], pp[0]), sub(pp[2], pp[0]))); 3] } else { i.map(|k| n[k]) };
                out.push(Lit { p: pp, rest: i.map(|k| m.pos[k]), n: nn, uv: i.map(|k| m.uv.get(k).copied().unwrap_or([0.0, 0.0])), who, mat: m.tri_mat.get(ti).copied().unwrap_or(0) });
            }
        }
        out
    }

    fn air(&self, t: f64) -> (Air, Option<(Air, Air, f32)>) {
        let mut now = self.air;
        for (at, over, next) in &self.moods {
            if t >= at + over {
                now = *next;
            } else if t > *at {
                let k = ((t - at) / over) as f32;
                let k = k * k * (3.0 - 2.0 * k);
                return (now.mix(next, k), Some((now, *next, k)));
            }
        }
        (now, None)
    }

    pub fn frame(&self, t: f64, w: usize, h: usize) -> Vec<u8> {
        let ss = self.aa;
        let (bw, bh) = (w * ss, h * ss);
        let tris = self.placed(t);
        let fades = self.fades(t);
        let tints: Vec<Option<(V3, usize)>> = self.things.iter().map(|th| {
            th.tint.as_ref().map(|(a, b, k, keep)| {
                let k = k.at(t).clamp(0.0, 1.0);
                ([0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k), *keep)
            })
        }).collect();
        let View { eye, focus: look, fwd, right, up, f, aspect } = self.view(t, bw, bh);
        let mat_of = |who: usize, m: u16| {
            let ms = &self.things[who].mesh.mats;
            &ms[(m as usize).min(ms.len() - 1)]
        };
        let (air, sides) = self.air(t);
        let back_dir = |d: V3| -> Option<V3> {
            let Some((from, to, k)) = sides else { return air.toward(d) };
            let (a, b) = (from.toward(d), to.toward(d));
            a.zip(b).map(|(a, b)| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * k)).or(a).or(b)
        };
        let back_px = |gx: usize, gy: usize| -> Option<V3> {
            if air.zenith.is_none() {
                return air.back;
            }
            let nx = (gx as f32 + 0.5) / bw as f32 * 2.0 - 1.0;
            let ny = 1.0 - (gy as f32 + 0.5) / bh as f32 * 2.0;
            let d = add(fwd, add(mul(right, nx * aspect / f), mul(up, ny / f)));
            let sky = back_dir(d);
            if air.stars <= 0.0 {
                return sky;
            }
            let shown = star(d, air.stars.max(1.0), t) * air.stars.min(1.0);
            sky.map(|c| c.map(|x| x + (1.0 - x).max(0.0) * shown))
        };
        let casters: Vec<&Lit> = tris.iter().filter(|t| self.things[t.who].emit.is_none() && fades[t.who] >= 0.5 && !self.things[t.who].ground && !mat_of(t.who, t.mat).glow && !(mat_of(t.who, t.mat).blend && mat_of(t.who, t.mat).alpha < 0.5)).collect();
        let faced: Vec<&Lit> = casters
            .iter()
            .copied()
            .filter(|t| {
                !self.things[t.who].closed || {
                    let geo = cross(sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
                    dot(geo, add(t.n[0], add(t.n[1], t.n[2]))).signum() * dot(geo, air.sun) >= 0.0
                }
            })
            .collect();
        let shadow = if self.shadows && !casters.is_empty() { Some(ShadowMap::new(&faced, air.sun)) } else { None };
        let near = 0.05f32;
        struct Sub {
            scr: [[f32; 3]; 3],
            area: f32,
            full: u32,
            cut: bool,
            who: u32,
            mat: u16,
            low: f32,
            high: f32,
            clear: bool,
            far: f32,
        }
        let mut subs: Vec<Sub> = vec![];
        let mut extra: Vec<Lit> = vec![];
        let screen = |c: V3| [(c[0] * f / aspect / c[2] + 1.0) * 0.5 * bw as f32, (1.0 - c[1] * f / c[2]) * 0.5 * bh as f32, c[2]];
        let (edge, side) = (1.0 / f, aspect / f);
        let mut keep = |scr: [V3; 3], full: usize, cut: bool, tri: &Lit, clear: bool| {
            let area = (scr[1][0] - scr[0][0]) * (scr[2][1] - scr[0][1]) - (scr[2][0] - scr[0][0]) * (scr[1][1] - scr[0][1]);
            if area.abs() >= 1e-9 {
                let low = scr.iter().map(|s| s[1]).fold(f32::MAX, f32::min);
                let high = scr.iter().map(|s| s[1]).fold(f32::MIN, f32::max);
                subs.push(Sub { scr, area, full: full as u32, cut, who: tri.who as u32, mat: tri.mat, low, high, clear, far: scr[0][2] + scr[1][2] + scr[2][2] });
            }
        };
        for (at, tri) in tris.iter().enumerate() {
            let cam: [V3; 3] = tri.p.map(|p| {
                let d = sub(p, eye);
                [dot(d, right), dot(d, up), dot(d, fwd)]
            });
            let out = |k: fn(&V3) -> f32, r: f32| cam.iter().all(|c| k(c) > c[2] * r);
            if cam.iter().all(|c| c[2] < near) || cam.iter().all(|c| c[2] >= near) && (out(|c| c[0], side) || out(|c| -c[0], side) || out(|c| c[1], edge) || out(|c| -c[1], edge)) {
                continue;
            }
            let clear = mat_of(tri.who, tri.mat).blend || fades[tri.who] < 1.0;
            if cam.iter().all(|c| c[2] >= near) {
                if self.things[tri.who].closed && !clear {
                    let geo = cross(sub(tri.p[1], tri.p[0]), sub(tri.p[2], tri.p[0]));
                    let out = dot(geo, add(tri.n[0], add(tri.n[1], tri.n[2]))).signum();
                    if out * dot(geo, sub(eye, tri.p[0])) < 0.0 {
                        continue;
                    }
                }
                keep(cam.map(screen), at, false, tri, clear);
                continue;
            }
            let poly = clip_near(&cam, tri, near);
            for k in 1..poly.len().saturating_sub(1) {
                let c = [&poly[0], &poly[k], &poly[k + 1]];
                keep(c.map(|c| screen(c.0)), extra.len(), true, tri, clear);
                extra.push(Lit { p: c.map(|c| c.1), n: c.map(|c| c.2), uv: c.map(|c| c.3), rest: c.map(|c| c.4), who: tri.who, mat: tri.mat });
            }
        }
        let whole = |q: &Sub| -> &Lit { if q.cut { &extra[q.full as usize] } else { &tris[q.full as usize] } };
        subs.sort_by(|a, b| a.clear.cmp(&b.clear).then(if a.clear { b.far.total_cmp(&a.far) } else { std::cmp::Ordering::Equal }));
        let lamps: Vec<Bulb> = self
            .lamps
            .iter()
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
                let shade = aim.filter(|_| self.shadows).map(|a| ConeShadow::new(&casters, p, a.0, a.1.acos(), reach));
                Some(Bulb { p, c: mul(l.color, power), reach, aim, shade })
            })
            .collect();
        let shade = |sb: &Sub, k: [f32; 3]| -> ([f32; 3], [f32; 3], f32) {
            let fl = whole(sb);
            let th = &self.things[sb.who as usize];
            let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
            let uv = [0, 1].map(|c| fl.uv[0][c] * k[0] + fl.uv[1][c] * k[1] + fl.uv[2][c] * k[2]);
            let mix3 = |a: [V3; 3]| [0, 1, 2].map(|c| a[0][c] * k[0] + a[1][c] * k[1] + a[2][c] * k[2]);
            let wp = mix3(fl.p);
            let n = norm(mix3(fl.n));
            let view = norm(sub(eye, wp));
            let geo = cross(sub(fl.p[1], fl.p[0]), sub(fl.p[2], fl.p[0]));
            let geo = if dot(geo, n) < 0.0 { mul(geo, -1.0) } else { geo };
            let n = if dot(geo, view) < 0.0 { mul(n, -1.0) } else { n };
            let color = match &tints[sb.who as usize] {
                Some((c, keep)) if sb.mat as usize != *keep => *c,
                _ => mat.color,
            };
            let mut base = mat.texture.as_ref().map_or(color, |x| x.at(uv));
            let smooth_n = n;
            let mut n = n;
            if let Some(sf) = &th.surface {
                let q = mix3(fl.rest);
                let away = dot(sub(wp, eye), fwd).max(near);
                let (r1, r2) = (sub(fl.rest[1], fl.rest[0]), sub(fl.rest[2], fl.rest[0]));
                let w1 = sub(fl.p[1], fl.p[0]);
                let (rl, wl) = (dot(r1, r1).sqrt().max(1e-9), dot(w1, w1).sqrt().max(1e-9));
                let blur = 2.0 * away / (f * h as f32) * (rl / wl) / dot(n, view).max(0.25);
                let rn = norm(cross(r1, r2));
                let tint = sf.tint(q, rn, blur);
                let high = sf.high(q, rn, blur);
                base = [0, 1, 2].map(|c| (base[c] * tint[c].max(0.0).powf(1.7)).clamp(0.0, 1.0));
                let (o1, t1) = (mul(r1, 1.0 / rl), mul(w1, 1.0 / wl));
                let o2 = cross(rn, o1);
                let face = norm(cross(w1, sub(fl.p[2], fl.p[0])));
                let t2 = cross(face, t1);
                let step = blur.max(0.002 * sf.grain);
                let slope = |o: V3| ((sf.high(add(q, mul(o, step)), rn, blur) - high) * sf.grain / step).clamp(-1.0, 1.0);
                let (s1, s2) = (slope(o1), slope(o2));
                if let Some(level) = sf.snow {
                    let up = dot(n, [0.0, 1.0, 0.0]);
                    let y = q[1] / sf.top.max(1e-6) + cloud(q.map(|v| v * 5.0 / sf.top.max(1e-6)), 4, 0.0) * 0.22;
                    let k = smooth(level - 0.03, level + 0.05, y) * smooth(0.25, 0.5, up);
                    base = [0, 1, 2].map(|c| base[c] + ([0.9, 0.93, 0.97][c] - base[c]) * k);
                }
                n = norm(sub(n, add(mul(t1, s1), mul(t2, s2))));
            }
            let mut foam = None;
            if let Some(sea) = &th.sea {
                let q = mix3(fl.rest);
                let away = dot(sub(wp, eye), fwd).max(near);
                let blur = 2.0 * away / (f * h as f32) / dot(n, view).max(0.12);
                let (c, k) = sea.look(q[0], q[2], t as f32, base, blur);
                let [gx, gz] = sea.ripple(q[0], q[2], t as f32, blur);
                base = c;
                n = norm(sub(n, mul([gx, 0.0, gz], 1.0 - 0.5 * k)));
                foam = Some(k);
            }
            let shine = th.shine.unwrap_or((1.0 - mat.rough) * 0.9);
            let metal = mat.metal;
            let lit = shadow.as_ref().map_or(1.0, |s| s.light(wp, smooth_n));
            let diff = dot(n, air.sun).max(0.0) * lit;
            let hemi = n[1] * 0.5 + 0.5;
            let amb = [0, 1, 2].map(|c| air.ground[c] + (air.sky[c] - air.ground[c]) * hemi);
            let half = norm(add(air.sun, view));
            let spec = if lit * shine > 0.0 { dot(n, half).max(0.0).powf(8.0 + 120.0 * shine) * shine * 0.6 * lit } else { 0.0 };
            let sl = air.sunlight;
            let facing = dot(n, view).max(0.0);
            let rim = (1.0 - facing).powi(3) * 0.12;
            let pool = air.spot.map_or(1.0, |r| {
                let dx = wp[0] - look[0];
                let dz = wp[2] - look[2];
                let d = (dx * dx + dz * dz).sqrt();
                let k = ((d - r) / (0.8 * r)).clamp(0.0, 1.0);
                1.0 - k * k * (3.0 - 2.0 * k) * air.dim
            });
            let diff = diff * pool;
            let amb = amb.map(|a| a * (0.1 + 0.9 * pool) * (1.0 - 0.65 * air.dim * (1.0 - lit)));
            let col = if metal > 0.0 || shine > 0.55 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let env = self.studio(&air, bounce, shine);
                let coat = if metal > 0.0 { 0.0 } else { (0.04 + 0.96 * (1.0 - facing).powi(5)) * (shine - 0.55) * 2.0 };
                [0, 1, 2].map(|c| {
                    let plain = base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]);
                    let shiny = base[c] * (env[c] * 1.1 * (0.35 + 0.65 * pool) + diff * 0.1);
                    plain + (shiny - plain) * metal + env[c] * coat + rim * amb[c]
                })
            } else {
                [0, 1, 2].map(|c| base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]) + rim * amb[c])
            };
            let mut gloss = [0, 1, 2].map(|c| spec * sl[c] * (1.0 + (base[c] - 1.0) * metal));
            let mut col = col;
            if let Some(k) = foam {
                let mut bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                bounce[1] = bounce[1].abs().max(0.02);
                let env = if air.zenith.is_some() { back_dir(bounce).unwrap_or(air.sky) } else { [0, 1, 2].map(|c| air.sky[c] * 0.6 + air.back.map_or(air.sky[c], |b| b[c]) * 0.4) };
                let fr = (0.03 + 0.75 * (1.0 - facing).powi(4)) * (1.0 - k);
                col = [0, 1, 2].map(|c| col[c] + (env[c].min(1.2) - col[c]) * fr);
                gloss = gloss.map(|g| g * (1.0 - k));
            }
            for lamp in &lamps {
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
                let mut fall = (1.0 - q * q).powi(2) / (1.0 + 6.0 * q * q) * cone;
                if let Some(s) = &lamp.shade {
                    fall *= s.light(wp, smooth_n);
                }
                let face = ((dot(n, dir) + 0.15) / 1.15).max(0.0);
                let gl = dot(n, norm(add(dir, view))).max(0.0).powf(8.0 + 120.0 * shine) * shine * 0.8;
                let soft = if metal > 0.0 { dot(n, norm(add(dir, view))).max(0.0).powi(9) * 1.5 } else { 0.0 };
                for k in 0..3 {
                    col[k] += base[k] * c[k] * fall * face * (1.0 - 0.6 * metal) * if lamp.aim.is_some() { 0.7 } else { 1.0 };
                    gloss[k] += c[k] * fall * gl * (1.0 + (base[k] - 1.0) * metal) + metal * base[k] * c[k] * fall * soft;
                }
            }
            if mat.blend && shine > 0.6 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let env = self.studio(&air, bounce, 0.97);
                let fr = 0.05 + 0.95 * (1.0 - facing).powi(4);
                gloss = [0, 1, 2].map(|c| gloss[c] + ((env[c] - 0.55).max(0.0) * 1.6 + env[c] * 0.15) * (0.35 + 0.65 * fr));
            }
            let (col, gloss) = if mat.glow {
                let mut c = base.map(|v| v * 1.15);
                if th.flame.is_some() {
                    let y = 1.0 - uv[1];
                    let core = facing.powi(2) * smooth(0.95, 0.15, y);
                    let blue = smooth(0.2, 0.0, y);
                    c = [0, 1, 2].map(|i| (c[i] + ([1.5, 1.1, 0.55][i] - c[i]) * core) * (1.0 - blue * 0.6) + [0.02, 0.06, 0.25][i] * blue);
                }
                (c, [0.0; 3])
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
                    let k = 1.0 - (-(dist / hz).powi(2)).exp();
                    let fog = back_dir(sub(wp, eye)).unwrap_or(air.sky);
                    ([0, 1, 2].map(|c| col[c] + (fog[c] - col[c]) * k), gloss.map(|g| g * (1.0 - k)))
                }
                None => (col, gloss),
            };
            (col, gloss, facing)
        };
        let plain = |sb: &Sub| -> bool {
            let th = &self.things[sb.who as usize];
            th.surface.is_none() && th.sea.is_none() && th.flame.is_none() && mat_of(sb.who as usize, sb.mat).texture.is_none()
        };
        let alpha_at = |sb: &Sub, k: [f32; 3]| -> Option<f32> {
            let fl = whole(sb);
            let th = &self.things[sb.who as usize];
            let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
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
        let table = shades();
        let mut out = vec![0u8; w * h * 4];
        let mut z = vec![0.0f32; bw * band * ss];
        let mut px: Vec<[f32; 4]> = vec![[0.0; 4]; bw * band * ss];
        let mut vis: Vec<u32> = vec![u32::MAX; bw * band * ss];
        let share = |id: u32, x: f32, y: f32| -> [f32; 3] {
            let sb = &subs[id as usize];
            let w = weights(&sb.scr, 1.0 / sb.area, x, y);
            let iz = [0, 1, 2].map(|c| w[c] / sb.scr[c][2]);
            let sum = iz[0] + iz[1] + iz[2];
            iz.map(|v| v / sum)
        };
        for b0 in (0..h).step_by(band) {
            let b1 = (b0 + band).min(h);
            let (sy0, sy1) = (b0 * ss, b1 * ss);
            z.fill(0.0);
            px.fill([0.0; 4]);
            vis.fill(u32::MAX);
            let mut owner: Vec<u32> = vec![u32::MAX; px.len()];
            for clear in [false, true] {
                for si in bins[b0 / band][clear as usize].iter().map(|i| *i as usize) {
                    let sb = &subs[si];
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
                    let mat = mat_of(sb.who as usize, sb.mat);
                    let holes = mat.cut.is_some();
                    for y in y0..=y1 as usize {
                        let Some((xa, xb)) = row(&scr, inv, y as f32 + 0.5, x0, x1 as usize) else { continue };
                        let from = dot(weights(&scr, inv, xa as f32 + 0.5, y as f32 + 0.5), close);
                        let start = (y - sy0) * bw;
                        if !clear && !holes {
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
                            let Some(alpha) = alpha_at(sb, k) else { continue };
                            if !clear {
                                z[i] = depth;
                                vis[i] = si as u32;
                                continue;
                            }
                            let (col, gloss, facing) = shade(sb, k);
                            let fade = fades[sb.who as usize];
                            let solid = !mat_of(sb.who as usize, sb.mat).blend;
                            if solid && fade < 1.0 && self.things[sb.who as usize].emit.is_none() {
                                let mix = |v: [V3; 3]| [0, 1, 2].map(|c| v[0][c] * k[0] + v[1][c] * k[1] + v[2][c] * k[2]);
                                if dot(mix(fl.n), sub(eye, mix(fl.p))) < 0.0 {
                                    continue;
                                }
                            }
                            let gloss = gloss.map(|g| g * fade);
                            let puff = self.things[sb.who as usize].emit.is_some() && gloss.iter().all(|g| *g < 0.05);
                            let mat = mat_of(sb.who as usize, sb.mat);
                            if mat.glow {
                                let a = alpha * fade * facing.powf(0.8);
                                let d = px[i];
                                let d = if d[3] == 0.0 { back_px(x, y).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { d };
                                let na = (d[3] + a).min(1.0);
                                px[i] = [0, 1, 2, 3].map(|c| if c == 3 { na } else { (d[c] * d[3] + col[c] * a) / na.max(1e-6) });
                                continue;
                            }
                            let edge = (1.0 - facing).powf(1.6);
                            let (a, col) = if puff { (alpha * facing.powf(1.8), col) } else if solid { (alpha, col) } else { (alpha + (1.0 - alpha) * edge * 0.85, col.map(|v| v * (1.0 - 0.7 * edge))) };
                            let a = a * fade;
                            let lens = !puff && alpha < 0.8 && self.things[sb.who as usize].shine.unwrap_or(0.0) > 0.6;
                            let (sx, sy, si2) = if lens {
                                let n = norm([0, 1, 2].map(|c| fl.n[0][c] * k[0] + fl.n[1][c] * k[1] + fl.n[2][c] * k[2]));
                                let reach = bw as f32 * 0.035;
                                let nx = (x as f32 - dot(n, right) * reach).round().clamp(0.0, bw as f32 - 1.0) as usize;
                                let ny = (y as f32 + dot(n, up) * reach * 0.5).round().clamp(sy0 as f32, sy1 as f32 - 1.0) as usize;
                                let j = (ny - sy0) * bw + nx;
                                if owner[j] == sb.who { (x, y, i) } else { (nx, ny, j) }
                            } else {
                                (x, y, i)
                            };
                            owner[i] = sb.who;
                            let mut d = px[si2];
                            if d[3] == 0.0 {
                                if let Some(b) = back_px(sx, sy) {
                                    d = [b[0], b[1], b[2], 1.0];
                                }
                            }
                            let oa = a + d[3] * (1.0 - a);
                            px[i] = [0, 1, 2, 3].map(|c| if c == 3 { oa } else { (col[c] * a + d[c] * d[3] * (1.0 - a)) / oa.max(1e-6) + gloss[c] });
                        }
                    }
                }
                if clear {
                    continue;
                }
                let mut ready = vec![false; w * (b1 - b0)];
                let spot = |x: usize, y: usize| ((y - b0) * ss) * bw + x * ss;
                for ty in (b0..(b1 + 1).saturating_sub(4)).step_by(4) {
                    for tx in (0..(w + 1).saturating_sub(4)).step_by(4) {
                        let id = vis[spot(tx, ty)];
                        if id == u32::MAX || !plain(&subs[id as usize]) {
                            continue;
                        }
                        let first = spot(tx, ty);
                        if (0..4 * ss).any(|j| vis[first + j * bw..first + j * bw + 4 * ss].iter().any(|v| *v != id)) {
                            continue;
                        }
                        let at = |x: usize, y: usize| -> [f32; 3] {
                            let (col, gloss, _) = shade(&subs[id as usize], share(id, ((tx + x) * ss + ss / 2) as f32, ((ty + y) * ss + ss / 2) as f32));
                            [0, 1, 2].map(|c| col[c] + gloss[c])
                        };
                        let c = [at(0, 0), at(3, 0), at(0, 3), at(3, 3)];
                        let even = (0..3).all(|k| {
                            let (lo, hi) = c.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[k]), h.max(v[k])));
                            hi - lo <= 0.002 + 0.03 * lo.abs()
                        });
                        if !even {
                            continue;
                        }
                        let mid = at(1, 2);
                        let blend = |x: usize, y: usize, k: usize| {
                            let (u, v) = (x as f32 / 3.0, y as f32 / 3.0);
                            (c[0][k] * (1.0 - u) + c[1][k] * u) * (1.0 - v) + (c[2][k] * (1.0 - u) + c[3][k] * u) * v
                        };
                        if (0..3).any(|k| (mid[k] - blend(1, 2, k)).abs() > 0.0005 + 0.006 * mid[k].abs()) {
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
                            let (col, gloss, _) = shade(&subs[id as usize], share(id, mx / n, my / n));
                            let c = [col[0] + gloss[0], col[1] + gloss[1], col[2] + gloss[2], 1.0];
                            for b in a..all {
                                if vis[spots[b]] == id {
                                    px[spots[b]] = c;
                                }
                            }
                        }
                    }
                }
            }
            for y in b0..b1 {
                for x in 0..w {
                    let mut acc = [0.0f32; 4];
                    for dy in 0..ss {
                        for dx in 0..ss {
                            let p = px[((y - b0) * ss + dy) * bw + x * ss + dx];
                            let p = if p[3] == 0.0 { back_px(x * ss + dx, y * ss + dy).map_or([0.0; 4], |b| [b[0], b[1], b[2], 1.0]) } else { p };
                            (0..4).for_each(|c| acc[c] += if c < 3 { p[c] * p[3] } else { p[3] });
                        }
                    }
                    let n = (ss * ss) as f32;
                    if lamps.iter().any(|l| l.aim.is_some_and(|a| a.3 > 0.0)) {
                        let nx = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                        let ny = 1.0 - (y as f32 + 0.5) / h as f32 * 2.0;
                        let d = add(fwd, add(mul(right, nx * aspect / f), mul(up, ny / f)));
                        let ends = [0, ss - 1].map(|k| (1.0 / z[((y - b0) * ss + k) * bw + x * ss + k]).min(1e4));
                        let mut glow = [0.0f32; 3];
                        for l in &lamps {
                            let k = if (ends[0] - ends[1]).abs() < ends[0] * 0.05 { l.beam(eye, d, ends[0]) } else { (l.beam(eye, d, ends[0]) + l.beam(eye, d, ends[1])) * 0.5 };
                            (0..3).for_each(|c| glow[c] += l.c[c] * k);
                        }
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
        out
    }

    fn studio(&self, air: &Air, r: V3, shine: f32) -> [f32; 3] {
        let blur = (1.0 - shine).clamp(0.0, 1.0);
        let up = r[1];
        let horizon = smooth(-0.04 - 0.2 * blur, 0.1 + 0.2 * blur, up);
        let key = norm([air.sun[0], air.sun[1].max(0.2) + 0.25, air.sun[2]]);
        let side = norm([-air.sun[0] - 0.4 * air.sun[2], 0.3, -air.sun[2] + 0.4 * air.sun[0]]);
        let soft = 0.04 + 0.25 * blur;
        let k1 = smooth(0.9 - soft, 0.95, dot(r, key)) * 3.2;
        let k2 = smooth(0.93 - soft, 0.97, dot(r, side)) * 1.6;
        let strip = (-((up - 0.5) / (0.05 + 0.2 * blur)).powi(2)).exp() * smooth(0.75, 0.35, r[0].abs()) * 1.2;
        let az = r[0].atan2(r[2]);
        let home = air.sun[0].atan2(air.sun[2]);
        let wrap = |d: f32| (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let tall = smooth(0.75, 0.45, up.abs());
        let w = 0.07 + 0.25 * blur;
        let strips = ((-(wrap(az - home - 0.9) / w).powi(2)).exp() * 2.4 + (-(wrap(az - home + 1.7) / w).powi(2)).exp() * 1.4) * tall;
        let lift = 0.12 + 0.5 * up.max(0.0).powf(0.7);
        [0, 1, 2].map(|c| {
            let low = air.ground[c] * 0.12;
            let high = air.sky[c] * lift;
            low + (high - low) * horizon + air.sky[c] * (k1 + k2 + strip) * horizon.max(0.15) + air.sky[c] * strips
        })
    }

    fn view(&self, t: f64, w: usize, h: usize) -> View {
        let f = 1.0 / (self.fov.at(t).clamp(5.0, 150.0).to_radians() / 2.0).tan();
        let aspect = w as f32 / h as f32;
        let (eye, look, focus) = match self.shots.iter().rposition(|s| t >= s.at).or((!self.shots.is_empty()).then_some(0)) {
            Some(k) => {
                let mut a = self.aim(k, t, f, aspect);
                let s = &self.shots[k];
                if k > 0 && t < s.at + s.time {
                    let b = self.aim(k - 1, t, f, aspect);
                    let u = ((t - s.at) / s.time) as f32;
                    let u = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
                    a = std::array::from_fn(|i| b[i] + (a[i] - b[i]) * u);
                }
                let (right, up, fwd) = axes(a[3], a[4]);
                let focus = [a[0], a[1], a[2]];
                let look = add(focus, add(mul(right, a[6]), mul(up, a[7])));
                (sub(look, mul(fwd, a[5])), look, focus)
            }
            None => {
                let mut eye: V3 = [0, 1, 2].map(|i| self.camera[i].at(t));
                let look: V3 = [0, 1, 2].map(|i| self.look[i].at(t));
                if let Some(o) = self.orbit {
                    let a = (t / o * std::f64::consts::TAU) as f32;
                    let r = ((eye[0] - look[0]).powi(2) + (eye[2] - look[2]).powi(2)).sqrt();
                    let a0 = (eye[0] - look[0]).atan2(eye[2] - look[2]);
                    eye = [look[0] + r * (a0 + a).sin(), eye[1], look[2] + r * (a0 + a).cos()];
                }
                (eye, look, look)
            }
        };
        let fwd = norm(sub(look, eye));
        let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
        View { eye, focus, fwd, right, up: cross(right, fwd), f, aspect }
    }

    fn aim(&self, k: usize, t: f64, f: f32, aspect: f32) -> [f32; 8] {
        let s = &self.shots[k];
        let end = self.shots.get(k + 1).map_or(s.end, |n| n.at + n.time);
        let t = t.clamp(s.at, end.max(s.at));
        let gone = ((t - s.at) / (end - s.at).max(1e-3)) as f32;
        let fill = (s.fill * (1.0 + (s.push - 1.0) * gone)).clamp(0.05, 3.0);
        let last = s.sets.len() - 1;
        let x = (t - s.at) * SHOT_RATE;
        let mut height = s.height.at(t).clamp(-30.0, 88.0);
        let angle = s.angle.at(t).to_radians();
        loop {
            let (mut sum, mut weight) = ([0.0f32; 8], 0.0f32);
            let from = (x - 5.0).ceil().max(0.0) as usize;
            for i in from.min(last)..=((x + 5.0).floor() as usize).min(last) {
                let w = (1.0 - ((i as f64 - x) / 5.5).powi(2)).max(0.0) as f32 + 1e-4;
                let a = s.solve(&s.sets[i], angle, height.to_radians(), fill, f, aspect);
                (0..8).for_each(|c| sum[c] += a[c] * w);
                weight += w;
            }
            let a = sum.map(|v| v / weight);
            let (right, up, fwd) = axes(angle, height.to_radians());
            let eye = sub(add([a[0], a[1], a[2]], add(mul(right, a[6]), mul(up, a[7]))), mul(fwd, a[5]));
            if self.floor.is_some_and(|y| eye[1] < y + 0.08) && height < 60.0 {
                height += 1.0;
                continue;
            }
            return a;
        }
    }

    fn plan(&mut self) {
        let dirs = around(72);
        let sets: Vec<Vec<Vec<V3>>> = (0..self.shots.len())
            .map(|k| {
                let s = &self.shots[k];
                let end = self.shots.get(k + 1).map_or(s.end, |n| n.at + n.time);
                let n = ((end - s.at).max(0.0) * SHOT_RATE).ceil() as usize + 1;
                let outer: Vec<Vec<V3>> = (0..n).into_par_iter().map(|i| {
                    let mut best = vec![(f32::MIN, [0.0f32; 3]); dirs.len()];
                    for l in self.set((s.at + i as f64 / SHOT_RATE).min(s.end - 1e-3), true).iter().filter(|l| s.who.contains(&l.who)) {
                        for p in l.p {
                            for (b, d) in best.iter_mut().zip(&dirs) {
                                let v = dot(p, *d);
                                if v > b.0 {
                                    *b = (v, p);
                                }
                            }
                        }
                    }
                    best.into_iter().filter(|b| b.0 > f32::MIN).map(|b| b.1).collect()
                }).collect();
                let wide = if s.still { n } else { 7 };
                (0..n).map(|i| {
                    let mut p: Vec<V3> = outer[i.saturating_sub(wide)..(i + wide + 1).min(n)].concat();
                    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    p.dedup();
                    p
                }).collect()
            })
            .collect();
        for (s, x) in self.shots.iter_mut().zip(sets) {
            let known = x.iter().find(|p| !p.is_empty()).cloned().unwrap_or(vec![[0.0; 3]]);
            let mut held = known;
            s.sets = x.into_iter().map(|p| { if !p.is_empty() { held = p; } held.clone() }).collect();
        }
    }

    pub fn spots(&self, t: f64, w: usize, h: usize) -> Vec<[f32; 4]> {
        let v = self.view(t, w, h);
        let mut own = vec![[f32::MAX, f32::MAX, f32::MIN, f32::MIN]; self.things.len()];
        for tri in self.set(t, true) {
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

struct ShadowMap {
    blocks: Blocks,
    size: usize,
    depth: Vec<f32>,
    right: V3,
    up: V3,
    dir: V3,
    centre: V3,
    reach: f32,
}

impl ShadowMap {
    fn new(tris: &[&Lit], sun: V3) -> Self {
        let (lo, hi) = tris.iter().flat_map(|t| t.p.iter()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let centre = mul(add(lo, hi), 0.5);
        let reach = (dot(sub(hi, lo), sub(hi, lo)).sqrt() * 0.5).max(0.01);
        let size = ((reach * 170.0) as usize).clamp(700, 2048);
        let dir = mul(sun, -1.0);
        let right = norm(cross(dir, if dir[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let up = cross(right, dir);
        let mut s = ShadowMap { blocks: Blocks { n: 0, ends: vec![] }, size, depth: vec![f32::MAX; size * size], right, up, dir, centre, reach };
        for t in tris {
            let q = t.p.map(|p| s.project(p));
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if area.abs() < 1e-9 {
                continue;
            }
            let x0 = q.iter().map(|v| v[0]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
            let x1 = (q.iter().map(|v| v[0]).fold(f32::MIN, f32::max).ceil() as usize).min(size - 1);
            let y0 = q.iter().map(|v| v[1]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
            let y1 = (q.iter().map(|v| v[1]).fold(f32::MIN, f32::max).ceil() as usize).min(size - 1);
            let inv = 1.0 / area;
            let far = q.map(|v| v[2]);
            let step = slope(&q, inv, far);
            for y in y0..=y1 {
                let Some((xa, xb)) = row(&q, inv, y as f32 + 0.5, x0, x1) else { continue };
                let from = dot(weights(&q, inv, xa as f32 + 0.5, y as f32 + 0.5), far);
                for (i, d) in s.depth[y * size + xa..=y * size + xb].iter_mut().enumerate() {
                    *d = d.min(from + step * i as f32);
                }
            }
        }
        s.blocks = Blocks::new(&s.depth, size);
        s
    }

    fn project(&self, p: V3) -> [f32; 3] {
        let d = sub(p, self.centre);
        let k = self.size as f32 / (2.0 * self.reach);
        [(dot(d, self.right) + self.reach) * k, (dot(d, self.up) + self.reach) * k, dot(d, self.dir)]
    }

    fn light(&self, p: V3, n: V3) -> f32 {
        let px = 2.0 * self.reach / self.size as f32;
        let face = dot(n, mul(self.dir, -1.0));
        if face <= 0.0 {
            return 0.0;
        }
        let lean = [dot(n, self.right), dot(n, self.up)].map(|v| (v / face.max(0.05)).clamp(-6.0, 6.0) * px);
        let bias = px * 2.0;
        let q = self.project(add(p, mul(n, px * 1.5)));
        let swing = (lean[0].abs() + lean[1].abs()) * 7.0;
        if let Some(v) = self.blocks.sure(q[0], q[1], 7.0, q[2] - swing - bias, q[2] + swing - bias, self.size) {
            return v;
        }
        let test = |x: i32, y: i32| -> f32 {
            if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                return 1.0;
            }
            let level = q[2] + (x as f32 + 0.5 - q[0]) * lean[0] + (y as f32 + 0.5 - q[1]) * lean[1];
            if level - bias <= self.depth[y as usize * self.size + x as usize] { 1.0 } else { 0.0 }
        };
        let ends = [(0, 0), (-5, -5), (5, -5), (-5, 5), (5, 5), (0, 5), (0, -5), (5, 0), (-5, 0)].map(|(x, y)| test(q[0] as i32 + x, q[1] as i32 + y));
        if ends.iter().all(|v| *v == ends[0]) {
            return ends[0];
        }
        let mut lit = 0.0;
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                let (fx, fy) = (q[0] - 0.5 + dx as f32 * 1.6, q[1] - 0.5 + dy as f32 * 1.6);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (ax, ay) = (fx - x0, fy - y0);
                let (x0, y0) = (x0 as i32, y0 as i32);
                let top = test(x0, y0) * (1.0 - ax) + test(x0 + 1, y0) * ax;
                let bottom = test(x0, y0 + 1) * (1.0 - ax) + test(x0 + 1, y0 + 1) * ax;
                lit += top * (1.0 - ay) + bottom * ay;
            }
        }
        lit / 25.0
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


fn ring_area(r: &[[f64; 2]]) -> f64 {
    (0..r.len()).map(|i| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        a[0] * b[1] - b[0] * a[1]
    }).sum::<f64>() / 2.0
}

fn holds(r: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut inside = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn extrude(path: &vello_cpu::kurbo::BezPath, size: f32, depth: f32) -> Result<Mesh, String> {
    use vello_cpu::kurbo::PathEl;
    let mut rings: Vec<Vec<[f64; 2]>> = vec![];
    let mut cur: Vec<[f64; 2]> = vec![];
    vello_cpu::kurbo::flatten(path.iter(), 0.15, |el| match el {
        PathEl::MoveTo(p) => {
            if cur.len() > 2 {
                rings.push(std::mem::take(&mut cur));
            }
            cur = vec![[p.x, p.y]];
        }
        PathEl::LineTo(p) => cur.push([p.x, p.y]),
        PathEl::ClosePath => {
            if cur.len() > 2 {
                rings.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() > 2 {
        rings.push(cur);
    }
    for r in &mut rings {
        r.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        while r.len() > 1 && (r[0][0] - r[r.len() - 1][0]).abs() < 1e-6 && (r[0][1] - r[r.len() - 1][1]).abs() < 1e-6 {
            r.pop();
        }
    }
    rings.retain(|r| r.len() >= 3 && ring_area(r).abs() > 1e-3);
    if rings.is_empty() {
        return Err("has no letters to draw".into());
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in rings.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    let k = size as f64 / 100.0;
    let map = |p: [f64; 2]| -> [f32; 2] { [((p[0] - (x0 + x1) / 2.0) * k) as f32, ((y1 - p[1]) * k) as f32] };
    let uvof = |p: [f64; 2]| -> [f32; 2] { [((p[0] - x0) / (x1 - x0).max(1e-6)) as f32, ((p[1] - y0) / (y1 - y0).max(1e-6)) as f32] };
    let areas: Vec<f64> = rings.iter().map(|r| ring_area(r)).collect();
    let way = areas.iter().cloned().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0).signum();
    let outer: Vec<bool> = areas.iter().map(|a| a.signum() == way).collect();
    let within = |o: usize, h: usize| rings[h].iter().filter(|p| holds(&rings[o], **p)).count() * 2 > rings[h].len();
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8]), Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    let d = depth / 2.0;
    for o in (0..rings.len()).filter(|i| outer[*i]) {
        let holes: Vec<usize> = (0..rings.len()).filter(|h| !outer[*h] && areas[*h].abs() < areas[o].abs() && within(o, *h)).collect();
        let mut flat = vec![];
        let mut starts = vec![];
        let mut pts: Vec<[f64; 2]> = vec![];
        for (n, r) in std::iter::once(o).chain(holes.iter().copied()).enumerate() {
            if n > 0 {
                starts.push(pts.len());
            }
            for p in &rings[r] {
                flat.extend([p[0], p[1]]);
                pts.push(*p);
            }
        }
        let tris = earcutr::earcut(&flat, &starts, 2).map_err(|e| format!("can't fill the letters: {e:?}"))?;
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
        let buried = |p: [f64; 2]| (0..rings.len()).any(|o| o != ri && outer[o] && outer[ri] && holds(&rings[o], p)) && !(0..rings.len()).any(|h| !outer[h] && holds(&rings[h], p));
        let q: Vec<[f32; 2]> = r.iter().map(|p| map(*p)).collect();
        let n = q.len();
        let edge = |i: usize| -> V3 {
            let (a, b) = (q[i % n], q[(i + 1) % n]);
            norm([b[1] - a[1], -(b[0] - a[0]), 0.0])
        };
        for i in 0..n {
            let (a, b) = (r[i], r[(i + 1) % n]);
            if buried(a) && buried(b) {
                continue;
            }
            let e = edge(i);
            let (before, after) = (edge(i + n - 1), edge(i + 1));
            let at_a = if dot(before, e) > 0.82 { norm(add(before, e)) } else { e };
            let at_b = if dot(after, e) > 0.82 { norm(add(after, e)) } else { e };
            let (a, b) = (q[i], q[(i + 1) % n]);
            let base = m.pos.len() as u32;
            for (p, nn, z) in [(a, at_a, d), (b, at_b, d), (b, at_b, -d), (a, at_a, -d)] {
                m.pos.push([p[0], p[1], z]);
                m.nor.push(nn);
                m.uv.push([0.0, 0.0]);
            }
            m.tri.push([base, base + 1, base + 2]);
            m.tri.push([base, base + 2, base + 3]);
            m.tri_mat.extend([1, 1]);
        }
    }
    Ok(m)
}

pub fn spots(world: &World, frames: usize, fps: f64, w: usize, h: usize) -> Vec<Vec<[f32; 4]>> {
    (0..frames).into_par_iter().map(|i| world.spots(i as f64 / fps, w, h)).collect()
}
