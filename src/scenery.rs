use crate::world::{Mat, Mesh};

type V3 = [f32; 3];

pub const SHAPES: [&str; 11] = ["grass", "flowers", "ferns", "stones", "leaves", "fir", "hills", "woods", "panes", "curtain", "sweep"];

pub fn leafy(kind: &str) -> bool {
    matches!(kind, "grass" | "flowers" | "ferns" | "leaves" | "fir" | "woods")
}

pub(crate) struct Dice(pub(crate) u32);

impl Dice {
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9);
        let mut h = self.0;
        h = (h ^ (h >> 16)).wrapping_mul(0x21F0_AAAD);
        h = (h ^ (h >> 15)).wrapping_mul(0x735A_2D97);
        (h ^ (h >> 15)) as f32 / u32::MAX as f32
    }

    pub(crate) fn side(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }

    fn ball(&mut self) -> V3 {
        let (y, a) = (self.side(), self.next() * std::f32::consts::TAU);
        let r = (1.0 - y * y).max(0.0).sqrt();
        [a.cos() * r, y, a.sin() * r]
    }

    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n - 1)
    }
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}

fn norm(a: V3) -> V3 {
    mul(a, 1.0 / (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9))
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

struct Maker {
    m: Mesh,
}

impl Maker {
    fn new(tones: &[V3], steps: &[f32]) -> Maker {
        let mats = tones.iter().flat_map(|t| steps.iter().map(|k| Mat::plain(mul(*t, *k).map(|v| v.min(1.0))))).collect();
        Maker { m: Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats, tri_mat: vec![] } }
    }

    fn point(&mut self, p: V3, n: V3) -> u32 {
        self.m.pos.push(p);
        self.m.nor.push(norm(n));
        self.m.uv.push([0.5, 0.5]);
        self.m.pos.len() as u32 - 1
    }

    fn face(&mut self, t: [u32; 3], mat: usize) {
        self.m.tri.push(t);
        self.m.tri_mat.push(mat.min(self.m.mats.len() - 1) as u16);
    }

    fn sheet(&mut self, rows: usize, cols: usize, mat: usize, f: &dyn Fn(f32, f32) -> (V3, V3)) {
        let b = self.m.pos.len() as u32;
        for i in 0..=rows {
            for j in 0..=cols {
                let (p, n) = f(j as f32 / cols as f32, i as f32 / rows as f32);
                self.point(p, n);
            }
        }
        let k = cols as u32 + 1;
        for i in 0..rows as u32 {
            for j in 0..cols as u32 {
                let a = b + i * k + j;
                self.face([a, a + k, a + 1], mat);
                self.face([a + 1, a + k, a + k + 1], mat);
            }
        }
    }

    fn blob(&mut self, at: V3, r: V3, rows: usize, cols: usize, mats: &dyn Fn(f32) -> usize, rough: f32, seed: f32) {
        let b = self.m.pos.len() as u32;
        for i in 0..=rows {
            for j in 0..=cols {
                let (a, v) = ((j % cols) as f32 / cols as f32 * std::f32::consts::TAU, i as f32 / rows as f32 * std::f32::consts::PI);
                let d = [a.cos() * v.sin(), v.cos(), a.sin() * v.sin()];
                let k = 1.0 + rough * crate::world::noise([d[0] * 2.3 + seed, d[1] * 2.3, d[2] * 2.3 - seed]);
                self.point(add(at, [d[0] * r[0] * k, d[1] * r[1] * k, d[2] * r[2] * k]), [d[0] / r[0], d[1] / r[1], d[2] / r[2]]);
            }
        }
        let k = cols as u32 + 1;
        for i in 0..rows as u32 {
            let mat = mats(1.0 - (i as f32 + 0.5) / rows as f32);
            for j in 0..cols as u32 {
                let a = b + i * k + j;
                self.face([a, a + k, a + 1], mat);
                self.face([a + 1, a + k, a + k + 1], mat);
            }
        }
    }
}

fn rise(x: f32, z: f32, size: V3, seed: f32, island: bool) -> f32 {
    let k = 1.0 / (size[1] * 4.5).max(0.01);
    let q = [x * size[0] * 0.5 * k + seed * 11.3, seed * 3.7, z * size[2] * 0.5 * k - seed * 5.9];
    let roll = crate::world::noise(q) * 0.62 + crate::world::noise(q.map(|v| v * 2.3 + 4.0)) * 0.24 + crate::world::noise(q.map(|v| v * 6.1 + 9.0)) * 0.05;
    let foot = smooth(1.0, 0.1, z);
    let ends = if island { smooth(1.0, 0.35, x.abs()) } else { 1.0 };
    size[1] * foot * ends * (0.62 + roll * 0.72).max(0.08)
}

fn sprig(k: &mut Maker, d: &mut Dice, at: V3, tall: f32, wide: f32, tones: usize) {
    let tone = d.pick(tones);
    let (sides, tiers) = (14, 6);
    for tier in 0..tiers {
        let v = tier as f32 / tiers as f32;
        let (y0, y1) = (tall * (0.08 + v * 0.84), tall * (0.34 + v * 0.8).min(1.0));
        let r = wide * 0.5 * (1.0 - v * 0.86);
        let spin = d.next() * 6.3;
        let tip = k.point(add(at, [0.0, y1, 0.0]), [0.0, 0.8, 0.6]);
        let ring: Vec<u32> = (0..sides)
            .map(|i| {
                let a = spin + i as f32 / sides as f32 * std::f32::consts::TAU;
                let out = i % 2 == 0;
                let q = r * if out { 0.85 + 0.35 * d.next() } else { 0.5 + 0.12 * d.next() };
                k.point(add(at, [a.cos() * q, y0 + tall * if out { -0.02 * d.next() } else { 0.05 }, a.sin() * q]), [a.cos(), if out { 0.75 } else { 0.1 }, a.sin()])
            })
            .collect();
        for i in 0..sides {
            k.face([tip, ring[i], ring[(i + 1) % sides]], tone * 3 + if i % 4 == 0 { 0 } else if d.next() < 0.3 { 2 } else { 1 });
        }
    }
}

pub fn shape<'a>(kind: &str, size: V3, get: &dyn Fn(&str) -> Option<&'a str>, colour: &dyn Fn(&str) -> Result<V3, String>) -> Result<Mesh, String> {
    let number = |k: &str, d: f32| -> Result<f32, String> { get(k).map_or(Ok(d), |v| v.trim().parse().map_err(|_| format!("{k}=\"{v}\" is a number"))) };
    let usual = match kind {
        "flowers" => "#ffffff #f6c945 #e8618c",
        "hills" => "#6f9f4f",
        "stones" => "#8b867d #a39d92 #75716a",
        "panes" => "#ffd38a",
        "curtain" | "sweep" => "#efe7da",
        _ => "#3f7a35 #4f8f3d #6aa84a",
    };
    let tones = get("tones").or(get("color")).unwrap_or(usual).split_whitespace().map(colour).collect::<Result<Vec<V3>, String>>()?;
    if tones.is_empty() {
        return Err("tones is a list of colours, like tones=\"#3f7a35 #6aa84a\"".into());
    }
    let seed = number("seed", 1.0)?;
    let island = get("island").is_some();
    let mut d = Dice((seed * 7919.0) as i32 as u32 ^ (size[0] * 131.0) as u32);
    let n = |usual: f32| -> Result<usize, String> { Ok(number("n", usual)?.clamp(1.0, 20000.0) as usize) };
    let free = number("clear", 0.0)?;
    let at: Vec<f32> = get("pos").unwrap_or("0 0 0").split_whitespace().map(|v| v.parse().unwrap_or(0.0)).collect();
    let (ox, oz) = (at.first().copied().unwrap_or(0.0), at.get(2).copied().unwrap_or(0.0));
    let [w, h, l] = size;
    let spot = |d: &mut Dice, i: usize, n: usize| -> Option<(f32, f32, f32)> {
        let cols = ((n as f32 * w / l.max(0.01)).sqrt().ceil() as usize).max(1);
        let rows = n.div_ceil(cols).max(1);
        let (x, z) = (((i % cols) as f32 + d.next()) / cols as f32 * w - w / 2.0, ((i / cols) as f32 + d.next()) / rows as f32 * l - l / 2.0);
        let r = ((x + ox).powi(2) + (z + oz).powi(2)).sqrt() / free.max(0.001);
        let k = if free > 0.0 { smooth(0.95, 1.9, r) } else { 1.0 };
        (k > 0.0).then_some((x, z, k))
    };
    let made = match kind {
        "grass" => {
            let wide = number("wide", h * 0.09)?;
            let n = n(1500.0)?;
            let mut k = Maker::new(&tones, &[0.55, 0.8, 1.12]);
            for i in 0..n {
                let Some((x, z, low)) = spot(&mut d, i, n) else { continue };
                let clump = 0.75 + 0.5 * crate::world::noise([x * 0.9 / h.max(0.1) * 0.4 + seed, 2.0, z * 0.9 / h.max(0.1) * 0.4]);
                let tall = h * (0.5 + 0.5 * d.next()) * clump * (0.35 + 0.65 * low);
                let (a, lean) = (d.next() * std::f32::consts::TAU, tall * (0.12 + 0.5 * d.next().powi(2)));
                let yaw = d.side() * 1.1;
                let side = mul([yaw.cos(), 0.0, yaw.sin()], wide * (0.6 + 0.6 * d.next()) * 0.5);
                let go = [a.cos() * lean, 0.0, a.sin() * lean];
                let up = [go[0] / tall * 0.7 + d.side() * 0.25, 1.0, go[2] / tall * 0.7 + 0.35];
                let (low, mid, tip) = ([x, -0.01, z], [x + go[0] * 0.3, tall * 0.52, z + go[2] * 0.3], [x + go[0], tall, z + go[2]]);
                let tone = (((crate::world::noise([x * 0.5 + 30.0, seed, z * 0.5]) * 0.8 + 0.5) + d.side() * 0.4).clamp(0.0, 0.999) * tones.len() as f32) as usize;
                let p = [k.point(add(low, mul(side, -1.0)), up), k.point(add(low, side), up), k.point(add(mid, mul(side, -0.72)), up), k.point(add(mid, mul(side, 0.72)), up), k.point(tip, up)];
                k.face([p[0], p[1], p[3]], tone * 3);
                k.face([p[0], p[3], p[2]], tone * 3 + 1);
                k.face([p[2], p[3], p[4]], tone * 3 + 2);
            }
            k
        }
        "flowers" => {
            let n = n(120.0)?;
            let head = number("wide", h * 0.3)? * 0.5;
            let mut k = Maker::new(&tones, &[0.72, 1.0]);
            let base = k.m.mats.len();
            for c in ["#4f8a3a", "#f2b632", "#a86a1c"] {
                k.m.mats.push(Mat::plain(colour(c)?));
            }
            for i in 0..n {
                let Some((x, z, low)) = spot(&mut d, i, n) else { continue };
                let patch = crate::world::noise([x * 0.35 + seed * 3.0, 5.0, z * 0.35]);
                if n > 60 && d.next() > 0.55 + patch {
                    continue;
                }
                let tall = h * (0.6 + 0.4 * d.next()) * (0.4 + 0.6 * low);
                let (a, lean) = (d.next() * std::f32::consts::TAU, tall * 0.2 * d.next());
                let top = [x + a.cos() * lean, tall, z + a.sin() * lean];
                let thin = head * 0.13;
                let p = [k.point([x - thin, 0.0, z], [0.0, 1.0, 0.4]), k.point([x + thin, 0.0, z], [0.0, 1.0, 0.4]), k.point(top, [0.0, 1.0, 0.4])];
                k.face([p[0], p[1], p[2]], base);
                let face = norm([a.cos() * 0.35 + d.side() * 0.2, 0.75, 0.55 + d.side() * 0.3]);
                let u = norm(cross(face, [0.0, 0.0, 1.0]));
                let v = cross(face, u);
                let tone = ((crate::world::noise([x * 0.3 - seed, 8.0, z * 0.3]) * 0.9 + 0.5 + d.side() * 0.35).clamp(0.0, 0.999) * tones.len() as f32) as usize;
                let r = head * (0.75 + 0.5 * d.next());
                let mid = k.point(top, face);
                let petals = 6;
                for q in 0..petals {
                    let at = |f: f32, r: f32| -> V3 {
                        let a = (q as f32 + f) / petals as f32 * std::f32::consts::TAU;
                        add(top, add(add(mul(u, a.cos() * r), mul(v, a.sin() * r)), mul(face, r * 0.22)))
                    };
                    let (s, e, t1, t2) = (at(0.02, r * 0.5), at(0.98, r * 0.5), at(0.26, r), at(0.74, r));
                    let ids = [s, e, t1, t2].map(|p| k.point(p, face));
                    k.face([mid, ids[0], ids[1]], tone * 2);
                    k.face([ids[0], ids[2], ids[3]], tone * 2 + 1);
                    k.face([ids[0], ids[3], ids[1]], tone * 2 + 1);
                }
                let c = add(top, mul(face, r * 0.2));
                let ring: Vec<u32> = (0..5).map(|q| {
                    let a = q as f32 / 5.0 * std::f32::consts::TAU;
                    k.point(add(c, add(mul(u, a.cos() * r * 0.27), mul(v, a.sin() * r * 0.27))), face)
                }).collect();
                let c = k.point(add(c, mul(face, r * 0.12)), face);
                (0..5).for_each(|q| k.face([c, ring[q], ring[(q + 1) % 5]], base + 1));
            }
            k
        }
        "ferns" => {
            let n = n(30.0)?;
            let mut k = Maker::new(&tones, &[0.55, 0.85, 1.15]);
            for i in 0..n {
                let Some((x, z, low)) = spot(&mut d, i, n) else { continue };
                let tall = h * (0.55 + 0.45 * d.next()) * (0.4 + 0.6 * low);
                let tone = d.pick(tones.len());
                let fronds = 8;
                let spin = d.next() * 6.3;
                for f in 0..fronds {
                    let a = spin + (f as f32 + d.side() * 0.3) / fronds as f32 * std::f32::consts::TAU;
                    let (out, side) = ([a.cos(), 0.0, a.sin()], [-a.sin(), 0.0, a.cos()]);
                    let far = tall * (0.85 + 0.5 * d.next());
                    let at = |s: f32| [x + out[0] * far * s, tall * (1.9 * s - 1.25 * s * s) * 1.35, z + out[2] * far * s];
                    let pairs = 9;
                    for g in 0..pairs {
                        let s = 0.14 + 0.84 * g as f32 / pairs as f32;
                        let wide = far * 0.3 * (1.0 - s).powf(0.7) * smooth(0.0, 0.3, s) + far * 0.015;
                        for q in [-1.0f32, 1.0] {
                            let (p0, p1) = (at(s), at(s + 0.085));
                            let tip = add(add(at(s + 0.08), mul(side, q * wide)), [0.0, -wide * 0.3, 0.0]);
                            let up = [out[0] * s * 0.6, 1.0, out[2] * s * 0.6 + 0.25];
                            let ids = [p0, p1, tip].map(|p| k.point(p, add(up, mul(side, q * 0.3))));
                            k.face(ids, tone * 3 + if s < 0.35 { 0 } else if s < 0.7 { 1 } else { 2 });
                        }
                    }
                }
            }
            k
        }
        "stones" => {
            let n = n(60.0)?;
            let mut k = Maker::new(&tones, &[1.0]);
            for i in 0..n {
                let Some((x, z, _)) = spot(&mut d, i, n) else { continue };
                let s = h * (0.25 + 0.75 * d.next().powi(2));
                let tone = d.pick(tones.len());
                let r = [s * (0.7 + 0.5 * d.next()), s * (0.35 + 0.25 * d.next()), s * (0.6 + 0.4 * d.next())];
                k.blob([x, r[1] * 0.45, z], r, 6, 9, &|_| tone, 0.4, d.next() * 50.0);
            }
            k
        }
        "panes" => {
            let grid = |k: &str, usual: f32| -> Result<usize, String> { Ok(number(k, usual)?.clamp(1.0, 60.0) as usize) };
            let (cols, rows) = (grid("cols", 5.0)?, grid("rows", 8.0)?);
            let part = number("part", 1.0)?;
            let bond = get("bond").is_some();
            let (gx, gy) = (number("gap", 0.35)?.clamp(0.0, 0.9), number("bars", 0.35)?.clamp(0.0, 0.9));
            let mut k = Maker::new(&tones, &[1.0]);
            let (cw, ch) = (w / cols as f32, h / rows as f32);
            for i in 0..rows {
                for j in 0..cols {
                    let tone = d.pick(tones.len());
                    if d.next() > part {
                        continue;
                    }
                    let (x, y) = ((j as f32 + 0.5 + if bond && i % 2 == 1 { 0.5 } else { 0.0 }) * cw - w / 2.0, (i as f32 + 0.5) * ch);
                    let (a, b) = (cw * (1.0 - gx) / 2.0, ch * (1.0 - gy) / 2.0);
                    let q = [[-a, -b], [a, -b], [a, b], [-a, b]].map(|o| k.point([x + o[0], y + o[1], 0.0], [0.0, 0.0, 1.0]));
                    k.face([q[0], q[1], q[2]], tone);
                    k.face([q[0], q[2], q[3]], tone);
                }
            }
            k
        }
        "leaves" => {
            let n = n(700.0)?;
            let leaf = number("wide", (w * h * l).cbrt() * 0.075)?;
            let blobs = number("blobs", 7.0)?.clamp(1.0, 24.0) as usize;
            let mut k = Maker::new(&tones, &[1.0]);
            let dark = k.m.mats.len();
            k.m.mats.push(Mat::plain(mul(tones[0], 0.4)));
            let half = [w / 2.0, h / 2.0, l / 2.0];
            let size = if blobs == 1 { 1.0 } else { 0.56 };
            let parts: Vec<(V3, f32)> = (0..blobs)
                .map(|i| {
                    let a = i as f32 * 2.4 + d.next() * 0.7;
                    let y = if blobs == 1 { 0.0 } else { (i as f32 + 0.5) / blobs as f32 * 1.7 - 0.85 };
                    let r = (1.0 - y * y).sqrt() * (0.75 + 0.25 * d.next());
                    let s = size * (0.8 + 0.4 * d.next());
                    (mul([a.cos() * r, y, a.sin() * r], 1.0 - s), s)
                })
                .collect();
            for (c, s) in &parts {
                k.blob([c[0] * half[0], c[1] * half[1] + half[1], c[2] * half[2]], half.map(|v| v * s * 0.86), 6, 9, &|_| dark, 0.12, seed);
            }
            let mut tries = 0;
            let mut left = n;
            while left > 0 && tries < n * 6 {
                tries += 1;
                let (c, s) = parts[d.pick(blobs)];
                let dir = d.ball();
                let p = add(c, mul(dir, s * (0.86 + 0.2 * d.next())));
                if parts.iter().any(|(o, r)| { let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]]; (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt() < r * 0.84 }) {
                    continue;
                }
                left -= 1;
                let at = [p[0] * half[0], p[1] * half[1] + half[1], p[2] * half[2]];
                let light = dir[1] * 0.34 + p[1] * 0.3 + 0.45 + d.side() * 0.24;
                let tone = (light.clamp(0.0, 0.999) * tones.len() as f32) as usize;
                let face = norm(add(dir, mul(d.ball(), 0.75)));
                let u = norm(cross(face, d.ball()));
                let v = cross(face, u);
                let s = leaf * (0.7 + 0.6 * d.next());
                let up = norm(add(dir, [0.0, 0.35, 0.0]));
                let q = [mul(u, -s), add(mul(v, s * 0.5), mul(face, s * 0.15)), mul(u, s), add(mul(v, -s * 0.5), mul(face, s * 0.15))].map(|o| k.point(add(at, o), add(up, mul(face, 0.35))));
                k.face([q[0], q[1], q[2]], tone);
                k.face([q[0], q[2], q[3]], tone);
            }
            k
        }
        "fir" => {
            let tiers = n(11.0)?.min(40);
            let mut k = Maker::new(&tones, &[0.45, 0.8, 1.15]);
            let trunk = k.m.mats.len();
            k.m.mats.push(Mat::plain(colour("#5a4030")?));
            let r = w * 0.035;
            k.sheet(1, 8, trunk, &|u, v| {
                let a = u * std::f32::consts::TAU;
                ([a.cos() * r * (1.0 - v * 0.8), v * h * 0.9, a.sin() * r * (1.0 - v * 0.8)], [a.cos(), 0.0, a.sin()])
            });
            for t in 0..tiers {
                let v = t as f32 / tiers as f32;
                let y = h * (0.1 + 0.86 * v);
                let long = w * 0.5 * (1.0 - v).powf(0.85) + w * 0.03;
                let many = (8.0 + (1.0 - v) * 7.0) as usize;
                let spin = d.next() * 6.3;
                let tone = d.pick(tones.len());
                for b in 0..many {
                    let a = spin + (b as f32 + d.side() * 0.3) / many as f32 * std::f32::consts::TAU;
                    let far = long * (0.8 + 0.35 * d.next());
                    let (out, side) = ([a.cos(), 0.0, a.sin()], [-a.sin(), 0.0, a.cos()]);
                    let drop = far * (0.42 + 0.2 * d.next());
                    let lift = d.side() * h * 0.015;
                    let at = |s: f32| add(mul(out, far * s), [0.0, y + lift - drop * s * s + far * 0.12 * s, 0.0]);
                    let up = |s: f32| [out[0] * (0.5 + s), 0.75, out[2] * (0.5 + s)];
                    for (g, s) in [0.08f32, 0.24, 0.4, 0.55, 0.7, 0.82].iter().enumerate() {
                        let g = g / 2;
                        let wide = far * (0.4 - 0.3 * s) * (0.8 + 0.4 * d.next());
                        for q in [-1.0f32, 1.0] {
                            let ids = [(at(*s), up(*s)), (at(s + 0.18), up(s + 0.18)), (add(add(at(s + 0.2), mul(side, q * wide)), [0.0, -wide * 0.28, 0.0]), add(up(*s), mul(side, q * 0.5)))].map(|(p, n)| k.point(p, n));
                            k.face(ids, tone * 3 + g);
                        }
                    }
                }
            }
            let tip = [k.point([-w * 0.02, h * 0.9, 0.0], [0.0, 0.5, 1.0]), k.point([w * 0.02, h * 0.9, 0.0], [0.0, 0.5, 1.0]), k.point([0.0, h, 0.0], [0.0, 1.0, 0.5])];
            k.face(tip, 2);
            k
        }
        "hills" => {
            let mut k = Maker::new(&tones[..1], &[1.0]);
            let (cols, rows) = (n(96.0)?.clamp(8, 240), 18);
            k.sheet(rows, cols, 0, &|u, v| {
                let (x, z) = (u * 2.0 - 1.0, 1.0 - v * 1.45);
                let e = 0.012;
                let dx = (rise(x + e, z, size, seed, island) - rise(x - e, z, size, seed, island)) / (e * w);
                let dz = (rise(x, z + e, size, seed, island) - rise(x, z - e, size, seed, island)) / (e * l);
                ([x * w / 2.0, rise(x, z, size, seed, island) - 0.02, z * l / 2.0], [-dx, 1.0, -dz])
            });
            k
        }
        "woods" => {
            let n = n(120.0)?;
            let tall = number("tall", h * 0.35)?;
            let round = get("of") == Some("round");
            let mut k = Maker::new(&tones, &[0.5, 0.82, 1.12]);
            let patch = number("patch", 0.0)?;
            for _ in 0..n {
                let (x, z) = (d.side(), 0.86 - d.next() * 1.1);
                if crate::world::noise([x * w * 0.5 / (tall * 7.0) + seed, 3.0, z * l * 0.5 / (tall * 7.0)]) < patch {
                    continue;
                }
                let at = [x * w / 2.0, rise(x, z, size, seed, island) - tall * 0.05, z * l / 2.0];
                let s = tall * (0.65 + 0.6 * d.next());
                if round {
                    let tone = d.pick(tones.len());
                    let r = [s * 0.4, s * (0.36 + 0.1 * d.next()), s * 0.36];
                    let mid = add(at, [0.0, r[1] + s * 0.14, 0.0]);
                    let stem = [[-0.035, 0.0], [0.035, 0.0], [0.0, 0.5]].map(|q| k.point(add(at, [q[0] * s, q[1] * s, 0.0]), [0.0, 0.3, 1.0]));
                    k.face(stem, 0);
                    let lump = d.next() * 40.0;
                    k.blob(mid, mul(r, 0.9), 8, 12, &|v| tone * 3 + (v > 0.55) as usize, 0.3, lump);
                    for _ in 0..number("leafs", 110.0)? as usize {
                        let dir = d.ball();
                        if dir[2] < -0.35 {
                            continue;
                        }
                        let q = 0.93 * (1.0 + 0.3 * crate::world::noise([dir[0] * 2.3 + lump, dir[1] * 2.3, dir[2] * 2.3 - lump])) + 0.05 * d.side();
                        let c = add(mid, [dir[0] * r[0] * q, dir[1] * r[1] * q, dir[2] * r[2] * q]);
                        let face = norm(add(dir, mul(d.ball(), 0.7)));
                        let u = norm(cross(face, d.ball()));
                        let v = cross(face, u);
                        let l = s * (0.045 + 0.04 * d.next());
                        let lit = (dir[1] * 0.5 + 0.5 + d.side() * 0.3).clamp(0.0, 0.99);
                        let ids = [mul(u, -l), mul(v, l * 0.6), mul(u, l), mul(v, -l * 0.6)].map(|o| k.point(add(c, o), add(dir, [0.0, 0.3, 0.0])));
                        let mat = tone * 3 + (lit * 3.0) as usize;
                        k.face([ids[0], ids[1], ids[2]], mat);
                        k.face([ids[0], ids[2], ids[3]], mat);
                    }
                } else {
                    sprig(&mut k, &mut d, at, s * 1.25, s * 0.55, tones.len());
                }
            }
            k
        }
        "curtain" => {
            let folds = number("n", (w / (l * 1.6).max(0.02)).round().max(1.0))?.clamp(1.0, 60.0);
            let mut k = Maker::new(&tones[..1], &[1.0]);
            let z = |u: f32, v: f32| {
                let q = u * folds + 0.35 * crate::world::noise([u * folds * 0.45 + seed, v * 0.8, 1.0]) * (0.3 + v);
                let deep = l * 0.5 * (0.55 + 0.45 * v) * (0.8 + 0.4 * crate::world::noise([u * folds * 0.6, seed, 7.0]));
                deep * (q * std::f32::consts::TAU).sin()
            };
            k.sheet(8, (folds as usize * 10).min(400), 0, &|u, v| {
                let e = 0.002;
                let (dx, dy) = ((z(u + e, v) - z(u - e, v)) / (2.0 * e * w), (z(u, v + e) - z(u, v - e)) / (2.0 * e * h));
                ([(u - 0.5) * w, -v * h, z(u, v)], [-dx, dy, 1.0])
            });
            k
        }
        _ => {
            let r = number("round", h * 0.35)?.min(h * 0.95).min(l * 0.95).max(0.01);
            let mut k = Maker::new(&tones[..1], &[1.0]);
            let (floor, curve) = (l - r, r * std::f32::consts::FRAC_PI_2);
            let all = floor + curve + h - r;
            let stops: Vec<f32> = (0..=2).map(|i| i as f32 / 2.0 * floor).chain((1..=20).map(|i| floor + i as f32 / 20.0 * curve)).chain((1..=2).map(|i| floor + curve + i as f32 / 2.0 * (h - r))).collect();
            let rows = stops.len() - 1;
            k.sheet(rows, 4, 0, &|u, v| {
                let s = stops[(v * rows as f32).round() as usize].min(all);
                let (y, z, ny, nz) = if s <= floor {
                    (0.0, -s, 1.0, 0.0)
                } else if s < floor + curve {
                    let a = (s - floor) / r;
                    (r - r * a.cos(), -floor - r * a.sin(), a.cos(), a.sin())
                } else {
                    (s - floor - curve + r, -l, 0.0, 1.0)
                };
                ([(u - 0.5) * w, y, z + l * 0.5], [0.0, ny, nz])
            });
            k
        }
    };
    if made.m.tri.is_empty() {
        return Err(format!("this {kind} is empty: make size or n larger, or clear smaller"));
    }
    Ok(made.m)
}
