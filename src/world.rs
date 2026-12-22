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
            Some(f) => formula::read(f, &Names::new(), false).map(Num::Live),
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

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

struct Lamp {
    pos: Vec<Num>,
    color: V3,
    power: Num,
    reach: Num,
    inside: Vec<usize>,
    show: Option<(f64, f64)>,
}

struct Group {
    pos: Vec<Num>,
    turn: Vec<Num>,
    scale: Vec<Num>,
    fade: Num,
    show: Option<(f64, f64)>,
}

struct Thing {
    mesh: Mesh,
    size: Option<Vec<Num>>,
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
    emit: Option<Emit>,
    show: Option<(f64, f64)>,
}

pub struct World {
    things: Vec<Thing>,
    groups: Vec<Group>,
    lamps: Vec<Lamp>,
    camera: Vec<Num>,
    look: Vec<Num>,
    fov: Num,
    sun: V3,
    sky: V3,
    ground: V3,
    back: Option<V3>,
    zenith: Option<V3>,
    sunlight: V3,
    haze: Option<f32>,
    shadows: bool,
    orbit: Option<f64>,
    spot: Option<f32>,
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
        if c.value().name() != "group" {
            out.push((c, inside.to_vec()));
            continue;
        }
        let get = |k: &str, d: &str, want: usize, f: f32| nums(c.value().attr(k).unwrap_or(d), want, f).map_err(|m| format!("<group> {k}: {m}"));
        groups.push(Group { pos: get("pos", "0 0 0", 3, 0.0)?, turn: get("turn", "0 0 0", 3, 0.0)?, scale: get("scale", "1", 3, 1.0)?, fade: get("opacity", "1", 1, 1.0)?.remove(0), show: shown(c) });
        let mut chain = vec![groups.len() - 1];
        chain.extend_from_slice(inside);
        gather(c, &chain, groups, out)?;
    }
    Ok(())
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
        _ => return Err(format!("shape=\"{kind}\" is not known. Use box, sphere, cylinder, cone, torus, wedge, pyramid or plane")),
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

pub fn read(e: scraper::ElementRef, dir: &Path, texts: &[vello_cpu::kurbo::BezPath]) -> Result<World, String> {
    let mut texts = texts.iter();
    let mood: &[(&str, &str)] = match e.value().attr("light").map(str::trim) {
        None => &[],
        Some("day") => &[("sun", "-1 2.2 1.3"), ("sunlight", "#fff6e8"), ("sky", "#dfe8f4"), ("ground", "#8d8272"), ("background", "sky #4a82cf"), ("haze", "70")],
        Some("golden") => &[("sun", "-2 0.75 1.2"), ("sunlight", "#ffc98a"), ("sky", "#c9cde0"), ("ground", "#6e4a33"), ("background", "sky #6d86c0"), ("haze", "55")],
        Some("studio") => &[("sun", "-1 2 1.6"), ("sunlight", "#fffaf2"), ("sky", "#f2ede6"), ("ground", "#2c2622"), ("background", "#0f0f12"), ("spot", "3")],
        Some("soft") => &[("sun", "-0.6 2.5 1.4"), ("sunlight", "#fffdf8"), ("sky", "#ffffff"), ("ground", "#d9d2c8"), ("background", "#f4f1ec")],
        Some("night") => &[("sun", "1 1.4 1"), ("sunlight", "#9fb6ff"), ("sky", "#3a4a78"), ("ground", "#141824"), ("background", "sky #0d1630"), ("haze", "45")],
        Some(v) => return Err(format!("light=\"{v}\" is not a light. Use day, golden, studio, soft or night (each sets sun, sky, ground, background and haze; any of those you also give wins)")),
    };
    let a = |k: &str| e.value().attr(k).or_else(|| mood.iter().find(|m| m.0 == k).map(|m| m.1));
    let triple = |k: &str, d: &str| nums(a(k).unwrap_or(d), 3, 0.0).map_err(|m| format!("{k}: {m}"));
    let mut things = vec![];
    let (mut groups, mut parts) = (vec![], vec![]);
    gather(e, &[], &mut groups, &mut parts)?;
    let mut lamps = vec![];
    for (c, inside) in parts {
        if c.value().name() == "light" {
            let get = |k: &str, d: &str, want: usize| nums(c.value().attr(k).unwrap_or(d), want, 0.0).map_err(|m| format!("<light> {k}: {m}"));
            lamps.push(Lamp { pos: get("pos", "0 1 0", 3)?, color: colour(c.value().attr("color").unwrap_or("#ffd9a0")).map_err(|m| format!("<light> color: {m}"))?, power: get("power", "1", 1)?.remove(0), reach: get("reach", "4", 1)?.remove(0), inside, show: shown(c) });
            continue;
        }
        let tag = c.value().name();
        let g = |k: &str| c.value().attr(k);
        let place = format!("<{tag}>");
        let mut rig = None;
        let mut speed = Num::Still(1.0);
        let mut grows = None;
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
                let tube = g("tube").map(|v| v.parse::<f32>().map_err(|_| format!("{place} tube=\"{v}\" is how thick a ring is next to its size, from 0.02 to 0.5, like tube=\"0.08\""))).transpose()?.unwrap_or(0.3).clamp(0.01, 0.5);
                let round = g("round").map(|v| v.parse::<f32>().map_err(|_| format!("{place} round=\"{v}\" is how round a box's edges are in units, like round=\"0.08\""))).transpose()?.unwrap_or(0.0).max(0.0);
                let arc = g("arc").map(|v| v.parse::<f32>().map_err(|_| format!("{place} arc=\"{v}\" is how much of a torus is there, in degrees, like arc=\"180\" for half a ring"))).transpose()?.unwrap_or(360.0).clamp(1.0, 360.0);
                shape(kind, size, detail, tube, round, arc).map_err(|x| format!("{place} {x}"))?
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
            other => return Err(format!("<{other}> can't be inside <world>. Use <mesh shape=\"box\"/>, <model src=\"chair.glb\"/>, <text>Halo</text>, <particles/>, <light pos=\"0 1 0\"/> or a <group> of them")),
        };
        if let Some(cv) = g("color") {
            let c = colour(cv).map_err(|m| format!("{place} color: {m}"))?;
            let keep = if tag == "text" && g("edge").is_some() { 1 } else { usize::MAX };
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
        let shine = match g("shine") {
            Some(v) => Some(v.parse::<f32>().map_err(|_| format!("{place} shine=\"{v}\" is a number from 0 to 1"))?.clamp(0.0, 1.0)),
            None if tag == "mesh" => Some(0.35),
            None if tag == "particles" => Some(0.0),
            None => None,
        };
        things.push(Thing { mesh, size: grows, fade, inside, rig, speed, pos: num3("pos", "0 0 0", 0.0)?, turn: num3("turn", "0 0 0", 0.0)?, scale: num3("scale", "1", 1.0)?, shine, flat: g("flat").is_some(), ground: c.value().name() == "mesh" && g("shape") == Some("plane"), emit, show: shown(c) });
    }
    if things.is_empty() {
        return Err("<world> is empty. Put shapes in it: <mesh shape=\"box\" color=\"#e4572e\" turn=\"0 {t*40} 0\"/>".into());
    }
    let sun = nums(a("sun").unwrap_or("-1 2 1.5"), 3, 0.0)?.iter().map(|n| n.at(0.0)).collect::<Vec<_>>();
    Ok(World {
        things,
        groups,
        lamps,
        camera: triple("camera", "0 1.6 5")?,
        look: triple("look", "0 0.3 0")?,
        fov: nums(a("fov").unwrap_or("35"), 1, 35.0)?.remove(0),
        sun: norm([sun[0], sun[1], sun[2]]),
        sky: colour(a("sky").unwrap_or("#ffffff"))?,
        sunlight: colour(a("sunlight").unwrap_or("#ffffff"))?,
        ground: colour(a("ground").unwrap_or("#8a8178"))?,
        back: match a("background").map(str::trim) {
            None | Some("none") | Some("transparent") => None,
            Some(v) if v.starts_with("sky") => Some(colour(a("sky").unwrap_or("#ffffff"))?),
            Some(v) => Some(colour(v)?),
        },
        zenith: match a("background").map(str::trim) {
            Some(v) if v.starts_with("sky") => Some(colour(v[3..].trim()).or_else(|_| colour("#5b8fd6"))?),
            _ => None,
        },
        haze: a("haze").map(|v| v.parse::<f32>().map_err(|_| format!("haze=\"{v}\" is how far away things fade into the sky, in units, like haze=\"30\""))).transpose()?.map(|v| v.max(0.5)),
        shadows: a("shadows") != Some("off"),
        spot: a("spot").map(|v| v.parse::<f32>().map_err(|_| format!("spot=\"{v}\" is the size of the pool of light around the look point, in units, like spot=\"3\""))).transpose()?.map(|v| v.max(0.1)),
        orbit: a("orbit").map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("orbit=\"{v}\" is the time of one turn, like orbit=\"12s\""))).transpose()?,
    })
}

struct Lit {
    p: [V3; 3],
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

impl World {
    fn fades(&self, t: f64) -> Vec<f32> {
        let off = |s: &Option<(f64, f64)>| s.is_some_and(|(a, b)| t < a || t >= b);
        let own: Vec<f32> = self.groups.iter().map(|g| if off(&g.show) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }).collect();
        self.things.iter().map(|th| if off(&th.show) { 0.0 } else { th.inside.iter().fold(th.fade.at(t).clamp(0.0, 1.0), |k, g| k * own[*g]) }).collect()
    }

    fn placed(&self, t: f64) -> Vec<Lit> {
        let mut out = self.alone(t);
        let at: Vec<[V3; 3]> = self.groups.iter().map(|g| [&g.pos, &g.turn, &g.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)))).collect();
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

    fn alone(&self, t: f64) -> Vec<Lit> {
        let mut out = vec![];
        let fades = self.fades(t);
        for (who, th) in self.things.iter().enumerate() {
            if fades[who] <= 0.0 {
                continue;
            }
            let pos: V3 = [0, 1, 2].map(|i| th.pos[i].at(t));
            let turn: V3 = [0, 1, 2].map(|i| th.turn[i].at(t));
            let sc: V3 = [0, 1, 2].map(|i| th.scale[i].at(t) * th.size.as_ref().map_or(1.0, |s| s[i].at(t)));
            let m = &th.mesh;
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
                        out.push(Lit { p: pp, n: nn, uv: [[0.0, 0.0]; 3], who, mat: (level - 1) as u16 });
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
            let (bp, bn) = posed.as_ref().map_or((&m.pos, &m.nor), |x| (&x.0, &x.1));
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
                out.push(Lit { p: pp, n: nn, uv: i.map(|k| m.uv.get(k).copied().unwrap_or([0.0, 0.0])), who, mat: m.tri_mat.get(ti).copied().unwrap_or(0) });
            }
        }
        out
    }

    pub fn frame(&self, t: f64, w: usize, h: usize) -> Vec<u8> {
        let ss = 2usize;
        let (bw, bh) = (w * ss, h * ss);
        let tris = self.placed(t);
        let fades = self.fades(t);
        let mut eye: V3 = [0, 1, 2].map(|i| self.camera[i].at(t));
        let look: V3 = [0, 1, 2].map(|i| self.look[i].at(t));
        if let Some(o) = self.orbit {
            let a = (t / o * std::f64::consts::TAU) as f32;
            let r = ((eye[0] - look[0]).powi(2) + (eye[2] - look[2]).powi(2)).sqrt();
            let a0 = (eye[0] - look[0]).atan2(eye[2] - look[2]);
            eye = [look[0] + r * (a0 + a).sin(), eye[1], look[2] + r * (a0 + a).cos()];
        }
        let fwd = norm(sub(look, eye));
        let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
        let up = cross(right, fwd);
        let f = 1.0 / (self.fov.at(t).clamp(5.0, 150.0).to_radians() / 2.0).tan();
        let aspect = bw as f32 / bh as f32;
        let mat_of = |who: usize, m: u16| {
            let ms = &self.things[who].mesh.mats;
            &ms[(m as usize).min(ms.len() - 1)]
        };
        let back_dir = |d: V3| -> Option<V3> {
            let Some(z) = self.zenith else { return self.back };
            let up = norm(d)[1];
            let horizon = [0, 1, 2].map(|c| z[c] + (1.0 - z[c]) * 0.62);
            Some(if up >= 0.0 {
                let k = smooth(0.0, 0.55, up);
                [0, 1, 2].map(|c| horizon[c] + (z[c] - horizon[c]) * k)
            } else {
                let k = smooth(0.0, -0.12, up);
                [0, 1, 2].map(|c| horizon[c] + (self.ground[c] * 0.7 - horizon[c]) * k)
            })
        };
        let back_px = |gx: usize, gy: usize| -> Option<V3> {
            if self.zenith.is_none() {
                return self.back;
            }
            let nx = (gx as f32 + 0.5) / bw as f32 * 2.0 - 1.0;
            let ny = 1.0 - (gy as f32 + 0.5) / bh as f32 * 2.0;
            back_dir(add(fwd, add(mul(right, nx * aspect / f), mul(up, ny / f))))
        };
        let casters: Vec<&Lit> = tris.iter().filter(|t| self.things[t.who].emit.is_none() && fades[t.who] >= 0.5 && !mat_of(t.who, t.mat).glow && !(mat_of(t.who, t.mat).blend && mat_of(t.who, t.mat).alpha < 0.5)).collect();
        let shadow = if self.shadows && !casters.is_empty() { Some(ShadowMap::new(&casters, self.sun)) } else { None };
        let near = 0.05f32;
        struct Sub {
            scr: [[f32; 3]; 3],
            area: f32,
            wps: [V3; 3],
            nns: [V3; 3],
            uvs: [[f32; 2]; 3],
            who: usize,
            mat: u16,
            low: f32,
            high: f32,
            clear: bool,
            far: f32,
        }
        let mut subs = vec![];
        for tri in &tris {
            let cam: [V3; 3] = tri.p.map(|p| {
                let d = sub(p, eye);
                [dot(d, right), dot(d, up), dot(d, fwd)]
            });
            let poly = clip_near(&cam, tri, near);
            for k in 1..poly.len().saturating_sub(1) {
                let c = [&poly[0], &poly[k], &poly[k + 1]];
                let scr = c.map(|c| [(c.0[0] * f / aspect / c.0[2] + 1.0) * 0.5 * bw as f32, (1.0 - c.0[1] * f / c.0[2]) * 0.5 * bh as f32, c.0[2]]);
                let area = (scr[1][0] - scr[0][0]) * (scr[2][1] - scr[0][1]) - (scr[2][0] - scr[0][0]) * (scr[1][1] - scr[0][1]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let low = scr.iter().map(|s| s[1]).fold(f32::MAX, f32::min);
                let high = scr.iter().map(|s| s[1]).fold(f32::MIN, f32::max);
                subs.push(Sub { scr, area, wps: c.map(|c| c.1), nns: c.map(|c| c.2), uvs: c.map(|c| c.3), who: tri.who, mat: tri.mat, low, high, clear: mat_of(tri.who, tri.mat).blend || fades[tri.who] < 1.0, far: scr[0][2] + scr[1][2] + scr[2][2] });
            }
        }
        subs.sort_by(|a, b| a.clear.cmp(&b.clear).then(if a.clear { b.far.total_cmp(&a.far) } else { std::cmp::Ordering::Equal }));
        debug_assert!(ss == 2);
        let lamps: Vec<(V3, V3, f32)> = self
            .lamps
            .iter()
            .filter(|l| l.show.is_none_or(|(a, b)| t >= a && t < b))
            .map(|l| {
                let mut p: V3 = [0, 1, 2].map(|i| l.pos[i].at(t));
                let mut power = l.power.at(t).max(0.0);
                for g in l.inside.iter().map(|g| &self.groups[*g]) {
                    let [pos, turn, sc]: [V3; 3] = [&g.pos, &g.turn, &g.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)));
                    p = add(turned([p[0] * sc[0], p[1] * sc[1], p[2] * sc[2]], turn), pos);
                    power *= if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) };
                }
                (p, mul(l.color, power), l.reach.at(t).max(0.01))
            })
            .collect();
        let shade = |sb: &Sub, k: [f32; 3]| -> ([f32; 3], [f32; 3], f32) {
            let th = &self.things[sb.who];
            let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
            let uv = [0, 1].map(|c| sb.uvs[0][c] * k[0] + sb.uvs[1][c] * k[1] + sb.uvs[2][c] * k[2]);
            let mix3 = |a: [V3; 3]| [0, 1, 2].map(|c| a[0][c] * k[0] + a[1][c] * k[1] + a[2][c] * k[2]);
            let wp = mix3(sb.wps);
            let n = norm(mix3(sb.nns));
            let view = norm(sub(eye, wp));
            let n = if dot(n, view) < 0.0 { mul(n, -1.0) } else { n };
            let base = mat.texture.as_ref().map_or(mat.color, |x| x.at(uv));
            let shine = th.shine.unwrap_or((1.0 - mat.rough) * 0.9);
            let metal = mat.metal;
            let lit = shadow.as_ref().map_or(1.0, |s| s.light(wp, n));
            let diff = dot(n, self.sun).max(0.0) * lit;
            let hemi = n[1] * 0.5 + 0.5;
            let amb = [0, 1, 2].map(|c| self.ground[c] + (self.sky[c] - self.ground[c]) * hemi);
            let half = norm(add(self.sun, view));
            let spec = dot(n, half).max(0.0).powf(8.0 + 120.0 * shine) * shine * 0.6 * lit;
            let sl = self.sunlight;
            let facing = dot(n, view).max(0.0);
            let rim = (1.0 - facing).powi(3) * 0.12;
            let pool = self.spot.map_or(1.0, |r| {
                let dx = wp[0] - look[0];
                let dz = wp[2] - look[2];
                let d = (dx * dx + dz * dz).sqrt();
                let k = ((d - r) / (0.8 * r)).clamp(0.0, 1.0);
                1.0 - k * k * (3.0 - 2.0 * k)
            });
            let diff = diff * pool;
            let amb = amb.map(|a| a * (0.1 + 0.9 * pool) * if self.spot.is_some() { 0.35 + 0.65 * lit } else { 1.0 });
            let col = if metal > 0.0 || shine > 0.55 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let env = self.studio(bounce, shine);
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
            for (p, c, reach) in &lamps {
                let to = sub(*p, wp);
                let d = dot(to, to).sqrt();
                let q = d / reach;
                if q >= 1.0 {
                    continue;
                }
                let dir = mul(to, 1.0 / d.max(1e-4));
                let fall = (1.0 - q * q).powi(2) / (1.0 + 6.0 * q * q);
                let face = ((dot(n, dir) + 0.15) / 1.15).max(0.0);
                let gl = dot(n, norm(add(dir, view))).max(0.0).powf(8.0 + 120.0 * shine) * shine * 0.8;
                for k in 0..3 {
                    col[k] += base[k] * c[k] * fall * face * (1.0 - 0.6 * metal);
                    gloss[k] += c[k] * fall * gl * (1.0 + (base[k] - 1.0) * metal);
                }
            }
            if mat.blend && shine > 0.6 {
                let bounce = sub(mul(n, 2.0 * dot(n, view)), view);
                let env = self.studio(bounce, 0.97);
                let fr = 0.05 + 0.95 * (1.0 - facing).powi(4);
                gloss = [0, 1, 2].map(|c| gloss[c] + ((env[c] - 0.55).max(0.0) * 1.6 + env[c] * 0.15) * (0.35 + 0.65 * fr));
            }
            let (col, gloss) = if mat.glow { (base.map(|v| v * 1.15), [0.0; 3]) } else { (col, gloss) };
            let (col, gloss) = match self.haze {
                Some(hz) => {
                    let dist = (dot(sub(wp, eye), sub(wp, eye))).sqrt();
                    let k = 1.0 - (-(dist / hz).powi(2)).exp();
                    let fog = back_dir(sub(wp, eye)).unwrap_or(self.sky);
                    ([0, 1, 2].map(|c| col[c] + (fog[c] - col[c]) * k), gloss.map(|g| g * (1.0 - k)))
                }
                None => (col, gloss),
            };
            (col, gloss, facing)
        };
        let alpha_at = |sb: &Sub, k: [f32; 3]| -> Option<f32> {
            let th = &self.things[sb.who];
            let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
            let a = match &mat.texture {
                Some(x) if x.a.is_some() => mat.alpha * x.alpha([0, 1].map(|c| sb.uvs[0][c] * k[0] + sb.uvs[1][c] * k[1] + sb.uvs[2][c] * k[2])),
                _ => mat.alpha,
            };
            match mat.cut {
                Some(c) if a < c => None,
                Some(_) => Some(1.0),
                None => Some(a),
            }
        };
        let band = 32usize;
        let mut out = vec![0u8; w * h * 4];
        let mut z = vec![f32::MAX; bw * band * ss];
        let mut px: Vec<[f32; 4]> = vec![[0.0; 4]; bw * band * ss];
        let mut vis: Vec<(u32, [f32; 3])> = vec![(u32::MAX, [0.0; 3]); bw * band * ss];
        for b0 in (0..h).step_by(band) {
            let b1 = (b0 + band).min(h);
            let (sy0, sy1) = (b0 * ss, b1 * ss);
            z.fill(f32::MAX);
            px.fill([0.0; 4]);
            vis.fill((u32::MAX, [0.0; 3]));
            let mut owner: Vec<u32> = vec![u32::MAX; px.len()];
            for clear in [false, true] {
                for (si, sb) in subs.iter().enumerate().filter(|(_, q)| q.clear == clear && q.high >= sy0 as f32 && q.low <= sy1 as f32) {
                    let scr = sb.scr;
                    let area = sb.area;
                    let x0 = scr.iter().map(|s| s[0]).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
                    let x1 = (scr.iter().map(|s| s[0]).fold(f32::MIN, f32::max).ceil() as isize).min(bw as isize - 1);
                    let y0 = (sb.low.floor().max(0.0) as usize).max(sy0);
                    let y1 = (sb.high.ceil() as isize).min(sy1 as isize - 1);
                    if x1 < 0 || y1 < y0 as isize {
                        continue;
                    }
                    for y in y0..=y1 as usize {
                        for x in x0..=x1 as usize {
                            let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
                            let e = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (qy - a[1]) - (b[1] - a[1]) * (qx - a[0]);
                            let (w0, w1, w2) = (e(scr[1], scr[2]) / area, e(scr[2], scr[0]) / area, e(scr[0], scr[1]) / area);
                            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                                continue;
                            }
                            let iz = [w0 / scr[0][2], w1 / scr[1][2], w2 / scr[2][2]];
                            let sum = iz[0] + iz[1] + iz[2];
                            let depth = 1.0 / sum;
                            let i = (y - sy0) * bw + x;
                            if depth >= z[i] {
                                continue;
                            }
                            let k = iz.map(|v| v / sum);
                            let Some(alpha) = alpha_at(sb, k) else { continue };
                            if !clear {
                                z[i] = depth;
                                vis[i] = (si as u32, k);
                                continue;
                            }
                            let (col, gloss, facing) = shade(sb, k);
                            let fade = fades[sb.who];
                            let solid = !mat_of(sb.who, sb.mat).blend;
                            if solid && fade < 1.0 && self.things[sb.who].emit.is_none() {
                                let mix = |v: [V3; 3]| [0, 1, 2].map(|c| v[0][c] * k[0] + v[1][c] * k[1] + v[2][c] * k[2]);
                                if dot(mix(sb.nns), sub(eye, mix(sb.wps))) < 0.0 {
                                    continue;
                                }
                            }
                            let gloss = gloss.map(|g| g * fade);
                            let puff = self.things[sb.who].emit.is_some() && gloss.iter().all(|g| *g < 0.05);
                            let mat = mat_of(sb.who, sb.mat);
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
                            let lens = !puff && alpha < 0.8 && self.things[sb.who].shine.unwrap_or(0.0) > 0.6;
                            let (sx, sy, si2) = if lens {
                                let n = norm([0, 1, 2].map(|c| sb.nns[0][c] * k[0] + sb.nns[1][c] * k[1] + sb.nns[2][c] * k[2]));
                                let reach = bw as f32 * 0.035;
                                let nx = (x as f32 - dot(n, right) * reach).round().clamp(0.0, bw as f32 - 1.0) as usize;
                                let ny = (y as f32 + dot(n, up) * reach * 0.5).round().clamp(sy0 as f32, sy1 as f32 - 1.0) as usize;
                                let j = (ny - sy0) * bw + nx;
                                if owner[j] == sb.who as u32 { (x, y, i) } else { (nx, ny, j) }
                            } else {
                                (x, y, i)
                            };
                            owner[i] = sb.who as u32;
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
                for y in b0..b1 {
                    for x in 0..w {
                        let spots: [usize; 4] = [0, 1, 2, 3].map(|s| ((y - b0) * ss + s / 2) * bw + x * ss + s % 2);
                        let mut done = [false; 4];
                        for a in 0..4 {
                            if done[a] || vis[spots[a]].0 == u32::MAX {
                                continue;
                            }
                            let id = vis[spots[a]].0;
                            let mut k = [0.0f32; 3];
                            let mut n = 0.0;
                            for b in a..4 {
                                if vis[spots[b]].0 == id {
                                    done[b] = true;
                                    let kb = vis[spots[b]].1;
                                    k = [k[0] + kb[0], k[1] + kb[1], k[2] + kb[2]];
                                    n += 1.0;
                                }
                            }
                            let (col, gloss, _) = shade(&subs[id as usize], k.map(|v| v / n));
                            let c = [col[0] + gloss[0], col[1] + gloss[1], col[2] + gloss[2], 1.0];
                            for b in a..4 {
                                if vis[spots[b]].0 == id {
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
                    let a = acc[3] / n;
                    let o = (y * w + x) * 4;
                    for c in 0..3 {
                        out[o + c] = if a > 0.0 { srgb(roll(acc[c] / n / a)) } else { 0 };
                    }
                    out[o + 3] = (a * 255.0 + 0.5) as u8;
                }
            }
        }
        out
    }

    fn studio(&self, r: V3, shine: f32) -> [f32; 3] {
        let blur = (1.0 - shine).clamp(0.0, 1.0);
        let up = r[1];
        let horizon = smooth(-0.04 - 0.2 * blur, 0.1 + 0.2 * blur, up);
        let key = norm([self.sun[0], self.sun[1].max(0.2) + 0.25, self.sun[2]]);
        let side = norm([-self.sun[0] - 0.4 * self.sun[2], 0.3, -self.sun[2] + 0.4 * self.sun[0]]);
        let soft = 0.04 + 0.25 * blur;
        let k1 = smooth(0.9 - soft, 0.95, dot(r, key)) * 3.2;
        let k2 = smooth(0.93 - soft, 0.97, dot(r, side)) * 1.6;
        let strip = (-((up - 0.5) / (0.05 + 0.2 * blur)).powi(2)).exp() * smooth(0.75, 0.35, r[0].abs()) * 1.2;
        let az = r[0].atan2(r[2]);
        let home = self.sun[0].atan2(self.sun[2]);
        let wrap = |d: f32| (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let tall = smooth(0.75, 0.45, up.abs());
        let w = 0.07 + 0.25 * blur;
        let strips = ((-(wrap(az - home - 0.9) / w).powi(2)).exp() * 2.4 + (-(wrap(az - home + 1.7) / w).powi(2)).exp() * 1.4) * tall;
        let lift = 0.12 + 0.5 * up.max(0.0).powf(0.7);
        [0, 1, 2].map(|c| {
            let low = self.ground[c] * 0.12;
            let high = self.sky[c] * lift;
            low + (high - low) * horizon + self.sky[c] * (k1 + k2 + strip) * horizon.max(0.15) + self.sky[c] * strips
        })
    }

    pub fn outline(&self, t: f64, w: usize, h: usize) -> [u16; 4] {
        let tris = self.placed(t);
        let mut eye: V3 = [0, 1, 2].map(|i| self.camera[i].at(t));
        let look: V3 = [0, 1, 2].map(|i| self.look[i].at(t));
        if let Some(o) = self.orbit {
            let a = (t / o * std::f64::consts::TAU) as f32;
            let r = ((eye[0] - look[0]).powi(2) + (eye[2] - look[2]).powi(2)).sqrt();
            let a0 = (eye[0] - look[0]).atan2(eye[2] - look[2]);
            eye = [look[0] + r * (a0 + a).sin(), eye[1], look[2] + r * (a0 + a).cos()];
        }
        let fwd = norm(sub(look, eye));
        let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
        let up = cross(right, fwd);
        let f = 1.0 / (self.fov.at(t).clamp(5.0, 150.0).to_radians() / 2.0).tan();
        let aspect = w as f32 / h as f32;
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in tris.iter().filter(|t| !self.things[t.who].ground).flat_map(|t| t.p.iter()) {
            let d = sub(*p, eye);
            let z = dot(d, fwd);
            let (sx, sy) = if z > 0.05 {
                ((dot(d, right) * f / aspect / z + 1.0) * 0.5 * w as f32, (1.0 - dot(d, up) * f / z) * 0.5 * h as f32)
            } else {
                (if dot(d, right) < 0.0 { f32::MIN } else { f32::MAX }, if dot(d, up) > 0.0 { f32::MIN } else { f32::MAX })
            };
            (x0, y0, x1, y1) = (x0.min(sx), y0.min(sy), x1.max(sx), y1.max(sy));
        }
        if x1 <= x0 || y1 <= y0 {
            return [0; 4];
        }
        let c = |v: f32, m: usize| v.clamp(0.0, m as f32) as u16;
        [c(x0, w), c(y0, h), c(x1.ceil(), w), c(y1.ceil(), h)]
    }
}

type Corner = (V3, V3, V3, [f32; 2]);

fn clip_near(cam: &[V3; 3], tri: &Lit, near: f32) -> Vec<Corner> {
    let pts: Vec<Corner> = (0..3).map(|i| (cam[i], tri.p[i], tri.n[i], tri.uv[i])).collect();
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
            out.push((l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), [a.3[0] + (b.3[0] - a.3[0]) * k, a.3[1] + (b.3[1] - a.3[1]) * k]));
        }
    }
    out
}

struct ShadowMap {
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
        let size = 2048;
        let (lo, hi) = tris.iter().flat_map(|t| t.p.iter()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let centre = mul(add(lo, hi), 0.5);
        let reach = (dot(sub(hi, lo), sub(hi, lo)).sqrt() * 0.5).max(0.01);
        let dir = mul(sun, -1.0);
        let right = norm(cross(dir, if dir[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
        let up = cross(right, dir);
        let mut s = ShadowMap { size, depth: vec![f32::MAX; size * size], right, up, dir, centre, reach };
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
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let e = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
                    let w = [e(q[1], q[2]) / area, e(q[2], q[0]) / area, e(q[0], q[1]) / area];
                    if w.iter().any(|v| *v < 0.0) {
                        continue;
                    }
                    let d = w[0] * q[0][2] + w[1] * q[1][2] + w[2] * q[2][2];
                    let i = y * size + x;
                    if d < s.depth[i] {
                        s.depth[i] = d;
                    }
                }
            }
        }
        s
    }

    fn project(&self, p: V3) -> [f32; 3] {
        let d = sub(p, self.centre);
        let k = self.size as f32 / (2.0 * self.reach);
        [(dot(d, self.right) + self.reach) * k, (dot(d, self.up) + self.reach) * k, dot(d, self.dir)]
    }

    fn light(&self, p: V3, n: V3) -> f32 {
        let bias = self.reach * 0.004 * (1.0 + 2.0 * (1.0 - dot(n, mul(self.dir, -1.0)).abs()));
        let q = self.project(add(p, mul(n, self.reach * 0.002)));
        let test = |x: i32, y: i32| -> f32 {
            if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                return 1.0;
            }
            if q[2] - bias <= self.depth[y as usize * self.size + x as usize] { 1.0 } else { 0.0 }
        };
        let mut lit = 0.0;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (fx, fy) = (q[0] - 0.5 + dx as f32 * 1.6, q[1] - 0.5 + dy as f32 * 1.6);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (ax, ay) = (fx - x0, fy - y0);
                let (x0, y0) = (x0 as i32, y0 as i32);
                let top = test(x0, y0) * (1.0 - ax) + test(x0 + 1, y0) * ax;
                let bottom = test(x0, y0 + 1) * (1.0 - ax) + test(x0 + 1, y0 + 1) * ax;
                lit += top * (1.0 - ay) + bottom * ay;
            }
        }
        lit / 9.0
    }
}

pub fn tag(src: &str, w: usize, h: usize, fps: f64, frames: usize) -> u64 {
    let mut x: u64 = 0xcbf29ce484222325;
    for b in format!("{src}|{w}|{h}|{fps}|{frames}|w1").bytes() {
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

pub fn outlines(world: &World, frames: usize, fps: f64, w: usize, h: usize) -> Vec<[u16; 4]> {
    (0..frames).into_par_iter().map(|i| world.outline(i as f64 / fps, w, h)).collect()
}
