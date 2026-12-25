use std::collections::BTreeMap;
use std::sync::Arc;
use crate::rules::{Mover, Rules, Told};

pub type V = [f64; 3];
pub type Q = [f64; 4];
pub type M = [V; 3];

pub const RATE: f64 = 120.0;
const DT: f64 = 1.0 / RATE;
const PARTS: usize = 4;
pub const H: f64 = DT / PARTS as f64;
const CORE: f64 = 0.93;

pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> V {
    let l = len(a);
    if l > 1e-12 { mul(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}
pub fn spun(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
pub fn back(q: Q) -> Q {
    [-q[0], -q[1], -q[2], q[3]]
}
pub fn level(q: Q) -> Q {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l > 1e-12 { [q[0] / l, q[1] / l, q[2] / l, q[3] / l] } else { [0.0, 0.0, 0.0, 1.0] }
}
pub fn rot(q: Q, v: V) -> V {
    let u = [q[0], q[1], q[2]];
    let t = mul(cross(u, v), 2.0);
    add(add(v, mul(t, q[3])), cross(u, t))
}
pub use crate::exact::sin_cos;

pub fn about(axis: V, angle: f64) -> Q {
    let (s, c) = sin_cos(angle / 2.0);
    let a = unit(axis);
    [a[0] * s, a[1] * s, a[2] * s, c]
}

pub fn times(m: &M, v: V) -> V {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
pub fn inverse(m: &M) -> M {
    let (a, b, c) = (cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1]));
    let d = dot(m[0], a);
    if d.abs() < 1e-30 {
        return [[0.0; 3]; 3];
    }
    let k = 1.0 / d;
    [[a[0] * k, b[0] * k, c[0] * k], [a[1] * k, b[1] * k, c[1] * k], [a[2] * k, b[2] * k, c[2] * k]]
}
fn turned(m: &M, q: Q) -> M {
    let r = [rot(q, [1.0, 0.0, 0.0]), rot(q, [0.0, 1.0, 0.0]), rot(q, [0.0, 0.0, 1.0])];
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                for l in 0..3 {
                    out[i][j] += r[k][i] * m[k][l] * r[l][j];
                }
            }
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Face {
    pub n: V,
    pub d: f64,
    pub ring: Vec<usize>,
}

#[derive(Clone)]
pub struct Hull {
    pub pts: Vec<V>,
    pub faces: Vec<Face>,
    pub mid: V,
}

impl std::fmt::Debug for Hull {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use std::hash::Hasher;
        let mut all: Vec<u8> = Vec::with_capacity(self.pts.len() * 24 + self.faces.len() * 72 + 32);
        let mut put = |v: u64| all.extend(v.to_le_bytes());
        put(self.pts.len() as u64);
        self.pts.iter().chain([&self.mid]).flatten().for_each(|v| put(v.to_bits()));
        for x in &self.faces {
            x.n.iter().chain([&x.d]).for_each(|v| put(v.to_bits()));
            put(x.ring.len() as u64);
            x.ring.iter().for_each(|k| put(*k as u64));
        }
        let mark = |salt: u8| {
            let mut h = std::hash::DefaultHasher::new();
            h.write_u8(salt);
            h.write(&all);
            h.finish()
        };
        write!(f, "Hull {:x} {:x}", mark(1), mark(2))
    }
}

#[derive(Clone, Debug)]
pub enum Part {
    Ball(V, f64),
    Hull(Arc<Hull>),
}

impl From<Hull> for Part {
    fn from(h: Hull) -> Part {
        Part::Hull(Arc::new(h))
    }
}

fn ring_of(pts: &[V], who: &[usize], n: V) -> Vec<usize> {
    let a = unit(cross(n, if n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let b = cross(n, a);
    let mut p: Vec<(f64, f64, usize)> = who.iter().map(|i| (dot(pts[*i], a), dot(pts[*i], b), *i)).collect();
    p.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1)));
    p.dedup_by_key(|x| x.2);
    let turn = |o: &(f64, f64, usize), a: &(f64, f64, usize), b: &(f64, f64, usize)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut out: Vec<(f64, f64, usize)> = vec![];
    for pass in 0..2 {
        let from = out.len();
        let each: Vec<_> = if pass == 0 { p.clone() } else { p.iter().rev().cloned().collect() };
        for x in each {
            while out.len() >= from + 2 && turn(&out[out.len() - 2], &out[out.len() - 1], &x) <= 1e-12 {
                out.pop();
            }
            out.push(x);
        }
        out.pop();
    }
    out.into_iter().map(|x| x.2).collect()
}

impl Hull {
    pub fn new(all: &[V]) -> Option<Hull> {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in all {
            for i in 0..3 {
                (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i]));
            }
        }
        let size = len(sub(hi, lo));
        if !size.is_finite() || size < 1e-9 {
            return None;
        }
        let eps = size * 1e-5;
        let mut pts: Vec<V> = vec![];
        for p in all {
            if !pts.iter().any(|q| len(sub(*p, *q)) < eps * 4.0) {
                pts.push(*p);
            }
        }
        let far = |f: &dyn Fn(V) -> f64| (0..pts.len()).max_by(|a, b| f(pts[*a]).total_cmp(&f(pts[*b])).then(b.cmp(a)));
        let a = far(&|p| -p[0] - p[1] * 0.01)?;
        let b = far(&|p| len(sub(p, pts[a])))?;
        let ab = unit(sub(pts[b], pts[a]));
        let c = far(&|p| len(cross(ab, sub(p, pts[a]))))?;
        let n = unit(cross(ab, sub(pts[c], pts[a])));
        let d = far(&|p| dot(n, sub(p, pts[a])).abs())?;
        if len(cross(ab, sub(pts[c], pts[a]))) < eps * 4.0 || dot(n, sub(pts[d], pts[a])).abs() < eps * 4.0 {
            return None;
        }
        let mid = mul(add(add(pts[a], pts[b]), add(pts[c], pts[d])), 0.25);
        let plane = |t: [usize; 3]| {
            let n = unit(cross(sub(pts[t[1]], pts[t[0]]), sub(pts[t[2]], pts[t[0]])));
            if dot(n, sub(mid, pts[t[0]])) > 0.0 { ([t[0], t[2], t[1]], mul(n, -1.0)) } else { (t, n) }
        };
        let mut tris: Vec<([usize; 3], V)> = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]].map(plane).to_vec();
        for i in 0..pts.len() {
            if [a, b, c, d].contains(&i) {
                continue;
            }
            let sees: Vec<bool> = tris.iter().map(|(t, n)| dot(*n, sub(pts[i], pts[t[0]])) > eps * 0.2).collect();
            if !sees.contains(&true) {
                continue;
            }
            let mut rim: Vec<(usize, usize)> = vec![];
            for (t, _) in tris.iter().zip(&sees).filter(|x| *x.1).map(|x| x.0) {
                for k in 0..3 {
                    let e = (t[k], t[(k + 1) % 3]);
                    match rim.iter().position(|r| *r == (e.1, e.0)) {
                        Some(j) => {
                            rim.swap_remove(j);
                        }
                        None => rim.push(e),
                    }
                }
            }
            let mut keep: Vec<([usize; 3], V)> = tris.into_iter().zip(sees).filter(|x| !x.1).map(|x| x.0).collect();
            for (p, q) in rim {
                let n = cross(sub(pts[q], pts[p]), sub(pts[i], pts[p]));
                if len(n) > eps * eps * 0.01 {
                    keep.push(([p, q, i], unit(n)));
                }
            }
            tris = keep;
        }
        let mut faces: Vec<Face> = vec![];
        let mut done = vec![false; tris.len()];
        for i in 0..tris.len() {
            if done[i] {
                continue;
            }
            let (mut who, mut n) = (vec![], [0.0; 3]);
            for j in i..tris.len() {
                let near = tris[j].0.iter().all(|k| dot(tris[i].1, sub(pts[*k], pts[tris[i].0[0]])).abs() < size * 0.004);
                if !done[j] && near && dot(tris[i].1, tris[j].1) > 0.995 {
                    done[j] = true;
                    who.extend(tris[j].0);
                    let t = tris[j].0;
                    n = add(n, cross(sub(pts[t[1]], pts[t[0]]), sub(pts[t[2]], pts[t[0]])));
                }
            }
            let n = unit(n);
            who.sort_unstable();
            who.dedup();
            let ring = ring_of(&pts, &who, n);
            if ring.len() >= 3 {
                let d = ring.iter().map(|k| dot(n, pts[*k])).fold(f64::MIN, f64::max);
                faces.push(Face { n, d, ring });
            }
        }
        let mut used: Vec<usize> = faces.iter().flat_map(|f| f.ring.iter().copied()).collect();
        used.sort_unstable();
        used.dedup();
        faces.iter_mut().for_each(|f| f.ring.iter_mut().for_each(|k| *k = used.binary_search(k).unwrap_or(0)));
        let pts: Vec<V> = used.iter().map(|k| pts[*k]).collect();
        let mid = mul(pts.iter().fold([0.0; 3], |s, p| add(s, *p)), 1.0 / pts.len().max(1) as f64);
        (faces.len() >= 4).then_some(Hull { pts, faces, mid })
    }

    pub fn flat(all: &[[f64; 2]], most: usize) -> Option<Hull> {
        let pts: Vec<V> = all.iter().map(|p| [p[0], p[1], 0.0]).collect();
        let who: Vec<usize> = (0..pts.len()).collect();
        let mut ring: Vec<V> = ring_of(&pts, &who, [0.0, 0.0, 1.0]).into_iter().map(|i| pts[i]).collect();
        let area = |a: V, b: V, c: V| cross(sub(b, a), sub(c, a))[2].abs();
        while ring.len() > most {
            let n = ring.len();
            let k = (0..n).min_by(|a, b| area(ring[(a + n - 1) % n], ring[*a], ring[(a + 1) % n]).total_cmp(&area(ring[(b + n - 1) % n], ring[*b], ring[(b + 1) % n])))?;
            ring.remove(k);
        }
        if ring.len() < 3 || (1..ring.len() - 1).map(|i| area(ring[0], ring[i], ring[i + 1])).sum::<f64>() < 1e-12 {
            return None;
        }
        let n = ring.len();
        let ahead = (1..n - 1).map(|i| cross(sub(ring[i], ring[0]), sub(ring[i + 1], ring[0]))[2]).sum::<f64>();
        if ahead < 0.0 {
            ring.reverse();
        }
        let faces = (0..n)
            .map(|i| {
                let e = sub(ring[(i + 1) % n], ring[i]);
                let out = unit([e[1], -e[0], 0.0]);
                Face { n: out, d: dot(out, ring[i]), ring: vec![i, (i + 1) % n] }
            })
            .collect();
        let mid = mul(ring.iter().fold([0.0; 3], |s, p| add(s, *p)), 1.0 / n as f64);
        Some(Hull { pts: ring, faces, mid })
    }

    fn mass(&self, flat: bool) -> (f64, V, M) {
        let (mut vol, mut mid, mut c) = (0.0, [0.0; 3], [[0.0; 3]; 3]);
        let mut take = |a: V, b: V, d: V, k: f64, four: f64, twenty: f64| {
            vol += k;
            let s = add(add(a, b), d);
            mid = add(mid, mul(s, k / four));
            for i in 0..3 {
                for j in 0..3 {
                    c[i][j] += k / twenty * (s[i] * s[j] + a[i] * a[j] + b[i] * b[j] + d[i] * d[j]);
                }
            }
        };
        if flat {
            for i in 0..self.pts.len() {
                let (a, b) = (self.pts[i], self.pts[(i + 1) % self.pts.len()]);
                take([0.0; 3], a, b, cross(a, b)[2] / 2.0, 3.0, 12.0);
            }
        } else {
            for f in &self.faces {
                for i in 1..f.ring.len() - 1 {
                    let (a, b, d) = (self.pts[f.ring[0]], self.pts[f.ring[i]], self.pts[f.ring[i + 1]]);
                    take(a, b, d, dot(a, cross(b, d)) / 6.0, 4.0, 20.0);
                }
            }
        }
        let vol = vol.max(1e-12);
        let mid = mul(mid, 1.0 / vol);
        for i in 0..3 {
            for j in 0..3 {
                c[i][j] -= vol * mid[i] * mid[j];
            }
        }
        (vol, mid, c)
    }
}

impl Part {
    fn mass(&self, flat: bool) -> (f64, V, M) {
        match self {
            Part::Hull(h) => h.mass(flat),
            Part::Ball(c, r) => {
                let pi = std::f64::consts::PI;
                let (m, k) = if flat { (pi * r * r, 0.25) } else { (pi * r * r * r * 4.0 / 3.0, 0.2) };
                let s = m * k * r * r;
                (m, *c, [[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]])
            }
        }
    }

    fn moved(&self, by: V) -> Part {
        match self {
            Part::Ball(c, r) => Part::Ball(add(*c, by), *r),
            Part::Hull(h) => Part::from(Hull { pts: h.pts.iter().map(|p| add(*p, by)).collect(), faces: h.faces.iter().map(|f| Face { n: f.n, d: f.d + dot(f.n, by), ring: f.ring.clone() }).collect(), mid: add(h.mid, by) }),
        }
    }

    pub fn holds(&self, other: &Part, slack: f64) -> bool {
        let pts: Vec<(V, f64)> = match other {
            Part::Ball(c, r) => vec![(*c, *r)],
            Part::Hull(h) => h.pts.iter().map(|p| (*p, 0.0)).collect(),
        };
        match self {
            Part::Ball(c, r) => pts.iter().all(|(p, k)| len(sub(*p, *c)) + k < r + slack),
            Part::Hull(h) => h.faces.iter().all(|f| pts.iter().all(|(p, k)| dot(f.n, sub(*p, h.pts[f.ring[0]])) + k < slack)),
        }
    }

    pub fn low(&self, under: f64) -> Vec<V> {
        match self {
            Part::Ball(c, r) => vec![sub(*c, [0.0, *r, 0.0])],
            Part::Hull(h) => h.pts.iter().filter(|p| p[1] <= under).copied().collect(),
        }
    }

    pub fn far(&self, q: Q, d: V) -> f64 {
        match self {
            Part::Ball(c, r) => dot(rot(q, *c), d) + r,
            Part::Hull(h) => h.pts.iter().map(|p| dot(rot(q, *p), d)).fold(f64::MIN, f64::max),
        }
    }

    pub fn reach(&self) -> (V, V) {
        match self {
            Part::Ball(c, r) => (sub(*c, [*r; 3]), add(*c, [*r; 3])),
            Part::Hull(h) => h.pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i])))),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    pub parts: Vec<Part>,
    pub rest: V,
    pub at: V,
    pub q: Q,
    pub v: V,
    pub w: V,
    pub mass: f64,
    spin: M,
    pub free: f64,
    pub here: f64,
    pub asleep: bool,
    pub grip: f64,
    pub bounce: f64,
    pub size: f64,
    pub hang: Option<V>,
    pub drive: Option<Vec<(V, Q, bool)>>,
    pub fixed: bool,
    pub team: usize,
    pub calm: f64,
    pub steady: bool,
    pub roll: f64,
}

impl Body {
    pub fn new(parts: Vec<Part>, flat: bool, weight: f64) -> Body {
        let all: Vec<(f64, V, M)> = parts.iter().map(|p| p.mass(flat)).collect();
        let mass: f64 = all.iter().map(|m| m.0).sum();
        let at = mul(all.iter().fold([0.0; 3], |s, m| add(s, mul(m.1, m.0))), 1.0 / mass.max(1e-12));
        let mut c = [[0.0; 3]; 3];
        for (m, p, own) in &all {
            let d = sub(*p, at);
            for i in 0..3 {
                for j in 0..3 {
                    c[i][j] += own[i][j] + m * d[i] * d[j];
                }
            }
        }
        let trace = c[0][0] + c[1][1] + c[2][2];
        let mut inertia = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                inertia[i][j] = (if i == j { trace } else { 0.0 } - c[i][j]) * weight;
            }
        }
        let spin = if flat { [[0.0; 3], [0.0; 3], [0.0, 0.0, 1.0 / inertia[2][2].max(1e-15)]] } else { inverse(&inertia) };
        let (lo, hi) = parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
        let s = sub(hi, lo);
        let size = if flat { (s[0] + s[1]) / 2.0 } else { (s[0] + s[1] + s[2]) / 3.0 };
        let parts = parts.iter().map(|p| p.moved(mul(at, -1.0))).collect();
        Body { parts, rest: at, at, q: [0.0, 0.0, 0.0, 1.0], v: [0.0; 3], w: [0.0; 3], mass: mass * weight, spin, free: 0.0, here: 0.0, asleep: false, grip: 0.55, bounce: 0.25, size, hang: None, drive: None, fixed: false, team: 0, calm: 0.0, steady: false, roll: 0.025 }
    }

    pub fn wall(parts: Vec<Part>, grip: f64, bounce: f64) -> Body {
        let (lo, hi) = parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
        let size = if parts.is_empty() { 1.0 } else { len(sub(hi, lo)) / 3.0 };
        Body { parts, rest: [0.0; 3], at: [0.0; 3], q: [0.0, 0.0, 0.0, 1.0], v: [0.0; 3], w: [0.0; 3], mass: 0.0, spin: [[0.0; 3]; 3], free: f64::MAX, here: 0.0, asleep: false, grip, bounce, size, hang: None, drive: None, fixed: true, team: 0, calm: 0.0, steady: false, roll: 0.025 }
    }

    pub fn ball(&self) -> Option<f64> {
        match self.parts[..] {
            [Part::Ball(_, r)] => Some(r),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub n: V,
    pub d: f64,
    pub only: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub t: f64,
    pub a: usize,
    pub b: usize,
    pub speed: f64,
    pub n: V,
}

pub struct Run {
    pub paths: Vec<Vec<(V, Q)>>,
    pub touches: Vec<Touch>,
}

#[derive(Clone, Copy)]
struct Spot {
    la: V,
    lb: V,
    base: f64,
    gap: f64,
    ra: V,
    rb: V,
    push: f64,
    most: f64,
    drag: [f64; 2],
    before: f64,
    mass: [f64; 3],
}

#[derive(Clone)]
struct Contact {
    key: (u32, u32, u32, u32),
    n: V,
    t: [V; 2],
    grip: f64,
    bounce: f64,
    pts: Vec<Spot>,
}

struct Shown {
    pts: Vec<V>,
    normals: Vec<V>,
    mid: V,
    lo: V,
    hi: V,
}

struct Hit {
    n: V,
    pts: Vec<(V, V, f64)>,
}

fn farthest(pts: &[V], d: V) -> usize {
    let (mut best, mut k) = (f64::MIN, 0);
    for (i, p) in pts.iter().enumerate() {
        let x = dot(*p, d);
        if x > best {
            (best, k) = (x, i);
        }
    }
    k
}

fn on_line(a: V, b: V) -> [f64; 2] {
    let ab = sub(b, a);
    let l = dot(ab, ab);
    let t = if l > 1e-18 { (-dot(a, ab) / l).clamp(0.0, 1.0) } else { 0.0 };
    [1.0 - t, t]
}

fn on_triangle(a: V, b: V, c: V) -> [f64; 3] {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let (d1, d2) = (-dot(ab, a), -dot(ac, a));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let (d3, d4) = (-dot(ab, b), -dot(ac, b));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let (d5, d6) = (-dot(ab, c), -dot(ac, c));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let k = 1.0 / (va + vb + vc);
    [1.0 - vb * k - vc * k, vb * k, vc * k]
}

fn apart(a: &dyn Fn(V) -> V, b: &dyn Fn(V) -> V, first: V) -> Option<(V, V)> {
    let mut set: Vec<(V, V, V)> = Vec::with_capacity(4);
    let mut d = first;
    let mut share: Vec<f64> = vec![];
    for _ in 0..32 {
        let (p, q) = (a(mul(d, -1.0)), b(d));
        let w = sub(p, q);
        if !set.is_empty() && (dot(d, d) - dot(d, w) <= 1e-10 * dot(d, d) || set.iter().any(|s| len(sub(s.0, w)) < 1e-12)) {
            break;
        }
        set.push((w, p, q));
        share = match set.len() {
            1 => vec![1.0],
            2 => on_line(set[0].0, set[1].0).to_vec(),
            3 => on_triangle(set[0].0, set[1].0, set[2].0).to_vec(),
            _ => {
                let mut best: Option<(f64, Vec<f64>)> = None;
                for f in [[0, 1, 2, 3], [0, 1, 3, 2], [0, 2, 3, 1], [1, 2, 3, 0]] {
                    let [i, j, k, o] = f;
                    let n = cross(sub(set[j].0, set[i].0), sub(set[k].0, set[i].0));
                    let (own, zero) = (dot(n, sub(set[o].0, set[i].0)), -dot(n, set[i].0));
                    if own * zero > 0.0 {
                        continue;
                    }
                    let s = on_triangle(set[i].0, set[j].0, set[k].0);
                    let p = add(add(mul(set[i].0, s[0]), mul(set[j].0, s[1])), mul(set[k].0, s[2]));
                    let far = dot(p, p);
                    if best.as_ref().is_none_or(|b| far < b.0) {
                        let mut all = vec![0.0; 4];
                        (all[i], all[j], all[k]) = (s[0], s[1], s[2]);
                        best = Some((far, all));
                    }
                }
                best?.1
            }
        };
        let mut k = 0;
        set.retain(|_| {
            k += 1;
            share[k - 1] > 1e-14
        });
        share.retain(|s| *s > 1e-14);
        d = set.iter().zip(&share).fold([0.0; 3], |s, (p, k)| add(s, mul(p.0, *k)));
        if dot(d, d) < 1e-16 {
            return None;
        }
    }
    let sum = |f: &dyn Fn(&(V, V, V)) -> V| set.iter().zip(&share).fold([0.0; 3], |s, (p, k)| add(s, mul(f(p), *k)));
    Some((sum(&|p| p.1), sum(&|p| p.2)))
}

fn reduced(mut pts: Vec<(V, V, f64)>, n: V) -> Vec<(V, V, f64)> {
    if pts.len() <= 4 {
        return pts;
    }
    let take = |pts: &mut Vec<(V, V, f64)>, f: &dyn Fn(&(V, V, f64)) -> f64| {
        let k = (0..pts.len()).max_by(|a, b| f(&pts[*a]).total_cmp(&f(&pts[*b])).then(b.cmp(a))).unwrap_or(0);
        pts.swap_remove(k)
    };
    let a = take(&mut pts, &|p| -p.2);
    let b = take(&mut pts, &|p| len(sub(p.0, a.0)));
    let side = cross(n, sub(b.0, a.0));
    let c = take(&mut pts, &|p| dot(side, sub(p.0, a.0)));
    let d = take(&mut pts, &|p| -dot(side, sub(p.0, a.0)));
    vec![a, b, c, d]
}

fn clipped(face: (&[V], V), other: &[V], n: V, near: f64, flat: bool) -> Vec<(V, V, f64)> {
    let (ring, fnn) = face;
    let d = dot(fnn, ring[0]);
    let mut poly: Vec<V> = other.to_vec();
    if flat {
        let side = unit(sub(ring[1], ring[0]));
        for (s, k) in [(side, ring[1]), (mul(side, -1.0), ring[0])] {
            let lim = dot(s, k);
            let (x, y) = (dot(s, poly[0]) - lim, dot(s, poly[1]) - lim);
            if x > 0.0 && y > 0.0 {
                return vec![];
            }
            if x > 0.0 || y > 0.0 {
                let p = add(poly[0], mul(sub(poly[1], poly[0]), x / (x - y)));
                poly[if x > 0.0 { 0 } else { 1 }] = p;
            }
        }
    } else {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let s = unit(cross(sub(b, a), fnn));
            let lim = dot(s, a);
            let mut next: Vec<V> = Vec::with_capacity(poly.len() + 1);
            for j in 0..poly.len() {
                let (p, q) = (poly[j], poly[(j + 1) % poly.len()]);
                let (x, y) = (dot(s, p) - lim, dot(s, q) - lim);
                if x <= 0.0 {
                    next.push(p);
                }
                if (x < 0.0 && y > 0.0) || (x > 0.0 && y < 0.0) {
                    next.push(add(p, mul(sub(q, p), x / (x - y))));
                }
            }
            poly = next;
            if poly.is_empty() {
                return vec![];
            }
        }
    }
    let _ = n;
    poly.into_iter().filter_map(|p| {
        let s = dot(fnn, p) - d;
        (s < near).then(|| (sub(p, mul(fnn, s)), p, s))
    }).collect()
}

fn hulls(a: &Hull, sa: &Shown, b: &Hull, sb: &Shown, near: f64, flat: bool) -> Option<Hit> {
    let gap = |n: V| dot(n, sb.pts[farthest(&sb.pts, mul(n, -1.0))]) - dot(n, sa.pts[farthest(&sa.pts, n)]);
    let mut points = None;
    let mut n = [0.0; 3];
    let mut sep = f64::MIN;
    let core = |s: &Shown, d: V| add(s.mid, mul(sub(s.pts[farthest(&s.pts, d)], s.mid), CORE));
    let found = if flat { None } else { apart(&|d| core(sa, d), &|d| core(sb, d), sub(sa.mid, sb.mid)) };
    if let Some((p, q)) = found {
        n = unit(sub(q, p));
        sep = gap(n);
        points = Some(mul(add(p, q), 0.5));
        if sep > near {
            return None;
        }
    }
    let slack = if found.is_some() { 0.003 * (len(sub(sa.hi, sa.lo)).min(len(sub(sb.hi, sb.lo)))) } else { 0.0 };
    let mut face: Option<(bool, usize, f64)> = None;
    for (own, side) in [(sa, true), (sb, false)] {
        for (i, f) in own.normals.iter().enumerate() {
            let out = if side { *f } else { mul(*f, -1.0) };
            if found.is_some() && dot(out, n) < 0.95 {
                continue;
            }
            let g = gap(out);
            if g > near {
                return None;
            }
            if face.is_none_or(|x| g > x.2 + if x.0 != side { near * 0.02 + 1e-6 } else { 1e-9 }) {
                face = Some((side, i, g));
            }
        }
    }
    if let Some((side, i, g)) = face.filter(|f| f.2 > sep - slack) {
        let (ha, own, hb, other) = if side { (a, sa, b, sb) } else { (b, sb, a, sa) };
        let out = own.normals[i];
        let ring: Vec<V> = ha.faces[i].ring.iter().map(|k| own.pts[*k]).collect();
        let j = (0..other.normals.len()).min_by(|x, y| dot(other.normals[*x], out).total_cmp(&dot(other.normals[*y], out))).unwrap_or(0);
        let facing: Vec<V> = hb.faces[j].ring.iter().map(|k| other.pts[*k]).collect();
        let pts = clipped((&ring, out), &facing, out, near, flat);
        let n = if side { out } else { mul(out, -1.0) };
        let pts = reduced(pts, out);
        if !pts.is_empty() {
            return Some(Hit { n, pts: pts.into_iter().map(|p| if side { p } else { (p.1, p.0, p.2) }).collect() });
        }
        let k = farthest(&other.pts, mul(out, -1.0));
        let p = other.pts[k];
        let on = sub(p, mul(out, g));
        return Some(Hit { n, pts: vec![if side { (on, p, g) } else { (p, on, g) }] });
    }
    let mid = points?;
    Some(Hit { n, pts: vec![(sub(mid, mul(n, sep / 2.0)), add(mid, mul(n, sep / 2.0)), sep)] })
}

fn ball_hull(c: V, r: f64, h: &Hull, s: &Shown, near: f64, flat: bool) -> Option<Hit> {
    let best = (0..s.normals.len()).map(|i| (dot(s.normals[i], sub(c, s.pts[h.faces[i].ring[0]])), i)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    if best.0 - r > near {
        return None;
    }
    let (n, far, on) = if best.0 <= 1e-9 {
        let n = s.normals[best.1];
        (mul(n, -1.0), best.0, sub(c, mul(n, best.0)))
    } else {
        let on = if flat {
            let f = &h.faces[best.1].ring;
            let (a, b) = (s.pts[f[0]], s.pts[f[1]]);
            let k = on_line(sub(a, c), sub(b, c));
            add(mul(a, k[0]), mul(b, k[1]))
        } else {
            apart(&|_| c, &|d| s.pts[farthest(&s.pts, d)], sub(c, s.mid))?.1
        };
        let d = sub(on, c);
        (unit(d), len(d), on)
    };
    let sep = far - r;
    (sep < near).then(|| Hit { n, pts: vec![(add(c, mul(n, r)), on, sep)] })
}

fn meet(a: &Part, sa: &Shown, b: &Part, sb: &Shown, near: f64, flat: bool) -> Option<Hit> {
    match (a, b) {
        (Part::Ball(_, r), Part::Ball(_, s)) => {
            let d = sub(sb.mid, sa.mid);
            let l = len(d);
            let n = if l > 1e-9 { mul(d, 1.0 / l) } else { [0.0, 1.0, 0.0] };
            let sep = l - r - s;
            (sep < near).then(|| Hit { n, pts: vec![(add(sa.mid, mul(n, *r)), sub(sb.mid, mul(n, *s)), sep)] })
        }
        (Part::Ball(_, r), Part::Hull(h)) => ball_hull(sa.mid, *r, h, sb, near, flat),
        (Part::Hull(h), Part::Ball(_, r)) => ball_hull(sb.mid, *r, h, sa, near, flat).map(|x| Hit { n: mul(x.n, -1.0), pts: x.pts.into_iter().map(|p| (p.1, p.0, p.2)).collect() }),
        (Part::Hull(g), Part::Hull(h)) => hulls(g, sa, h, sb, near, flat),
    }
}

fn show(p: &Part, at: V, q: Q) -> Shown {
    match p {
        Part::Ball(c, r) => {
            let mid = add(at, rot(q, *c));
            Shown { pts: vec![], normals: vec![], mid, lo: sub(mid, [*r; 3]), hi: add(mid, [*r; 3]) }
        }
        Part::Hull(h) => {
            let pts: Vec<V> = h.pts.iter().map(|p| add(at, rot(q, *p))).collect();
            let (lo, hi) = pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
            Shown { pts, normals: h.faces.iter().map(|f| rot(q, f.n)).collect(), mid: add(at, rot(q, h.mid)), lo, hi }
        }
    }
}

fn cut_off(p: &Part, s: &Shown, w: &Plane, near: f64) -> Option<Hit> {
    let n = mul(w.n, -1.0);
    let pts: Vec<(V, V, f64)> = match p {
        Part::Ball(_, r) => vec![sub(s.mid, mul(w.n, *r))],
        Part::Hull(_) => s.pts.clone(),
    }
    .into_iter()
    .filter_map(|p| {
        let sep = dot(w.n, p) - w.d;
        (sep < near).then(|| (p, sub(p, mul(w.n, sep)), sep))
    })
    .collect();
    (!pts.is_empty()).then(|| Hit { n, pts: reduced(pts, n) })
}

pub fn touching(a: &Body, b: &Body, by: V, near: f64, flat: bool) -> Option<f64> {
    let mut deep: Option<f64> = None;
    for p in &a.parts {
        let sp = show(p, add(a.at, by), a.q);
        for r in &b.parts {
            let sr = show(r, b.at, b.q);
            if (0..3).any(|i| sp.lo[i] > sr.hi[i] + near || sr.lo[i] > sp.hi[i] + near) {
                continue;
            }
            if let Some(h) = meet(p, &sp, r, &sr, near, flat) {
                let s = h.pts.iter().map(|x| x.2).fold(f64::MAX, f64::min);
                deep = Some(deep.map_or(s, |d| d.min(s)));
            }
        }
    }
    deep
}

pub fn over(a: &Body, w: &Plane) -> f64 {
    a.parts.iter().map(|p| {
        let s = show(p, a.at, a.q);
        match p {
            Part::Ball(_, r) => dot(w.n, s.mid) - r - w.d,
            Part::Hull(_) => s.pts.iter().map(|p| dot(w.n, *p)).fold(f64::MAX, f64::min) - w.d,
        }
    }).fold(f64::MAX, f64::min)
}

struct Soft {
    rate: f64,
    mass: f64,
    push: f64,
}

fn softness(hertz: f64, damp: f64) -> Soft {
    let w = std::f64::consts::TAU * hertz;
    let a1 = 2.0 * damp + H * w;
    let a2 = H * w * a1;
    let a3 = 1.0 / (1.0 + a2);
    Soft { rate: w / a1, mass: a2 * a3, push: a3 }
}

#[allow(dead_code)]
pub fn run(bodies: Vec<Body>, planes: &[Plane], gravity: f64, long: f64, flat: bool) -> Run {
    ruled(bodies, planes, gravity, long, flat, None).0
}

pub fn ruled(bodies: Vec<Body>, planes: &[Plane], gravity: f64, long: f64, flat: bool, rules: Option<Rules>) -> (Run, Told) {
    let mut all: Vec<Body> = bodies;
    let real = all.len();
    all.extend(planes.iter().map(|_| Body::wall(vec![], 0.55, 0.0)));
    let n = all.len();
    let steps = (long * RATE).ceil() as usize + 1;
    let mut paths: Vec<Vec<(V, Q)>> = all[..real].iter().map(|b| if b.fixed { vec![] } else { Vec::with_capacity(steps) }).collect();
    let mut touches: Vec<Touch> = vec![];
    let mut last: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut old: Vec<Contact> = vec![];
    let mut calm = vec![0.0f64; n];
    let mut mover = rules.map(|r| Mover::new(r, &all, planes, gravity, flat));
    let mut im = vec![0.0f64; n];
    let mut ii: Vec<M> = vec![[[0.0; 3]; 3]; n];
    let mut there = vec![false; n];
    let mut tame = vec![f64::MAX; n];
    let mut shown: Vec<Vec<Shown>> = all.iter().map(|b| b.parts.iter().map(|p| show(p, b.at, b.q)).collect()).collect();
    let (hard, soft) = (softness(120.0, 10.0), softness(60.0, 10.0));
    let tie = softness(60.0, 2.0);
    let mut held: Vec<V> = vec![[0.0; 3]; n];
    let hooks: Vec<Option<V>> = all.iter().map(|b| b.hang.map(|h| rot(back(b.q), sub(h, b.at)))).collect();
    let planes_at = |i: usize| &planes[i - real];
    let mut walled = false;
    let mut pressed = vec![false; n];
    let (mut away, mut posed) = (vec![false; real], vec![None::<(V, Q)>; real]);
    let reach: Vec<f64> = all[..real].iter().map(|b| b.parts.iter().map(|p| match p {
        Part::Ball(c, r) => len(*c) + r,
        Part::Hull(h) => h.pts.iter().map(|p| len(*p)).fold(0.0, f64::max),
    }).fold(0.0, f64::max)).collect();
    let mut boxes: Vec<(V, V, f64)> = vec![([0.0; 3], [0.0; 3], 0.0); real];
    if let Some(m) = mover.as_mut() {
        for b in all.iter_mut() {
            if let Some((p, q, _)) = b.drive.as_ref().and_then(|d| d.first()).copied() {
                (b.at, b.q) = (p, q);
            }
        }
        if m.parted(&all) {
            let on: Vec<bool> = (0..n).map(|i| i < real && m.joined[i] && !all[i].fixed && all[i].drive.is_none()).collect();
            let im: Vec<f64> = (0..n).map(|i| if on[i] { 1.0 / all[i].mass } else { 0.0 }).collect();
            for _ in 0..400 {
                let ii: Vec<M> = (0..n).map(|i| if !on[i] { [[0.0; 3]; 3] } else if flat { all[i].spin } else { turned(&all[i].spin, all[i].q) }).collect();
                m.join(&mut all, &im, &ii, &on, flat);
            }
        }
    }
    for step in 0..steps {
        let t = step as f64 * DT;
        let mut changed = false;
        for i in 0..real {
            let b = &mut all[i];
            let mut now = t + 1e-9 >= b.here;
            if let Some(d) = &b.drive {
                let k = step.min(d.len() - 1);
                let (p, q, on) = d[k];
                let (p2, q2, _) = d[(k + 1).min(d.len() - 1)];
                now &= on;
                let mut dq = spun(q2, back(q));
                if dq[3] < 0.0 {
                    dq = dq.map(|v| -v);
                }
                let go = sub(p2, p);
                let leaps = len(go) > b.size.max(1e-6) && [k.checked_sub(1).map(|j| (j, k)), Some((k + 1, k + 2))].into_iter().flatten().all(|(i, j)| len(sub(d[j.min(d.len() - 1)].0, d[i.min(d.len() - 1)].0)) < 0.2 * len(go));
                let rate = if leaps { 0.0 } else { RATE };
                (b.at, b.q, b.v, b.w) = (p, q, mul(go, rate), [2.0 * dq[0] * rate, 2.0 * dq[1] * rate, 2.0 * dq[2] * rate]);
            } else if im[i] == 0.0 && !b.fixed && now && t + 1e-9 >= b.free {
                im[i] = 1.0 / b.mass;
                changed |= !b.asleep;
            }
            changed |= now != there[i];
            there[i] = now;
            if !b.fixed {
                paths[i].push((b.at, b.q));
            }
        }
        (real..n).for_each(|i| there[i] = true);
        if changed {
            for i in 0..real {
                if im[i] > 0.0 && t > 1e-9 {
                    (all[i].asleep, calm[i]) = (false, 0.0);
                }
            }
        }
        if step + 1 == steps {
            break;
        }
        let live = |all: &[Body], i: usize| !all[i].asleep && im[i] > 0.0 && there[i];
        let driven = |all: &[Body], i: usize| all[i].drive.is_some() && there[i] && (dot(all[i].v, all[i].v) > 1e-12 || dot(all[i].w, all[i].w) > 1e-12);
        if mover.is_none() && !(0..real).any(|i| live(&all, i) || driven(&all, i)) {
            continue;
        }
        for i in 0..real {
            if live(&all, i) || (im[i] > 0.0 && step == 0) {
                shown[i] = all[i].parts.iter().map(|p| show(p, all[i].at, all[i].q)).collect();
            }
            if im[i] > 0.0 {
                ii[i] = if flat { all[i].spin } else { turned(&all[i].spin, all[i].q) };
            }
        }
        for i in (0..real).filter(|i| all[*i].drive.is_none()).chain((0..real).filter(|i| all[*i].drive.is_some())) {
            if walled && all[i].fixed && all[i].drive.is_none() {
                continue;
            }
            if all[i].drive.is_some() {
                let (at, r) = (all[i].at, reach[i]);
                let quick = (len(all[i].v) + len(all[i].w) * all[i].size) * DT;
                let near = (0..real).any(|j| im[j] > 0.0 && there[j] && {
                    let near = quick + boxes[j].2 + all[i].size.min(all[j].size) * 0.03 + r * 1.0001;
                    (0..3).all(|k| boxes[j].0[k] <= at[k] + near && boxes[j].1[k] >= at[k] - near)
                });
                away[i] = !near;
                if !near {
                    boxes[i] = (sub(at, [r; 3]), add(at, [r; 3]), quick);
                    continue;
                }
                if posed[i] != Some((all[i].at, all[i].q)) {
                    shown[i] = all[i].parts.iter().map(|p| show(p, all[i].at, all[i].q)).collect();
                    posed[i] = Some((all[i].at, all[i].q));
                }
            }
            let (lo, hi) = shown[i].iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), s| ([0, 1, 2].map(|k| lo[k].min(s.lo[k])), [0, 1, 2].map(|k| hi[k].max(s.hi[k]))));
            let quick = (len(all[i].v) + len(all[i].w) * all[i].size) * DT;
            boxes[i] = (lo, hi, quick);
        }
        walled = true;
        let mut order: Vec<usize> = (0..real).filter(|i| there[*i]).collect();
        order.sort_by(|a, b| boxes[*a].0[0].total_cmp(&boxes[*b].0[0]).then(a.cmp(b)));
        let mut fresh: Vec<Contact> = vec![];
        let mut found: Vec<((u32, u32, u32, u32), Hit, usize, usize)> = vec![];
        let widest = (0..real).filter(|i| there[*i]).map(|i| boxes[i].2).fold(0.0, f64::max);
        for (k, &i) in order.iter().enumerate() {
            for &j in &order[k + 1..] {
                let slack = (all[i].size.min(all[j].size)) * 0.03;
                if boxes[j].0[0] > boxes[i].1[0] + boxes[i].2 + widest + slack + 0.2 * all[i].size {
                    break;
                }
                if away[i] || away[j] || im[i] == 0.0 && im[j] == 0.0 || all[i].team > 0 && all[i].team == all[j].team || mover.as_ref().is_some_and(|m| m.apart.contains(&(i.min(j), i.max(j)))) {
                    continue;
                }
                let near = boxes[i].2 + boxes[j].2 + slack;
                if (0..3).any(|k| boxes[i].0[k] > boxes[j].1[k] + near || boxes[j].0[k] > boxes[i].1[k] + near) {
                    continue;
                }
                let (a, b) = (i.min(j), i.max(j));
                if !live(&all, a) && !live(&all, b) && !driven(&all, a) && !driven(&all, b) {
                    let from = old.partition_point(|c| (c.key.0, c.key.2) < (a as u32, b as u32));
                    fresh.extend(old[from..].iter().take_while(|c| (c.key.0, c.key.2) == (a as u32, b as u32)).cloned());
                    continue;
                }
                for (pa, sa) in shown[a].iter().enumerate() {
                    if (0..3).any(|k| sa.lo[k] > boxes[b].1[k] + near || boxes[b].0[k] > sa.hi[k] + near) {
                        continue;
                    }
                    for (pb, sb) in shown[b].iter().enumerate() {
                        if (0..3).any(|k| sa.lo[k] > sb.hi[k] + near || sb.lo[k] > sa.hi[k] + near) {
                            continue;
                        }
                        if let Some(h) = meet(&all[a].parts[pa], sa, &all[b].parts[pb], sb, near, flat) {
                            found.push(((a as u32, pa as u32, b as u32, pb as u32), h, a, b));
                        }
                    }
                }
            }
        }
        for i in (0..real).filter(|i| there[*i] && im[*i] > 0.0) {
            for j in real..n {
                let w = planes_at(j);
                if w.only.is_some_and(|o| o != i) || mover.as_ref().is_some_and(|m| m.apart.contains(&(i, j))) {
                    continue;
                }
                if !live(&all, i) {
                    let from = old.partition_point(|c| (c.key.0, c.key.2) < (i as u32, j as u32));
                    fresh.extend(old[from..].iter().take_while(|c| (c.key.0, c.key.2) == (i as u32, j as u32)).cloned());
                    continue;
                }
                let near = boxes[i].2 + all[i].size * 0.03;
                for (pa, sa) in shown[i].iter().enumerate() {
                    if let Some(h) = cut_off(&all[i].parts[pa], sa, w, near) {
                        found.push(((i as u32, pa as u32, j as u32, 0), h, i, j));
                    }
                }
            }
        }
        let same = |k: &(u32, u32, u32, u32)| (k.0, k.2, k.1, k.3);
        for (key, hit, a, b) in found {
            let kept = old.binary_search_by(|c| same(&c.key).cmp(&same(&key))).ok().map(|k| &old[k]);
            let n = hit.n;
            let t1 = if flat { [-n[1], n[0], 0.0] } else { unit(cross(n, if n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })) };
            let t = [t1, if flat { [0.0; 3] } else { cross(n, t1) }];
            let close = (0.08 * all[a].size.min(all[b].size)).powi(2);
            let pts = hit.pts.iter().map(|(p, q, sep)| {
                let (ra, rb) = (sub(*p, all[a].at), sub(*q, all[b].at));
                let la = rot(back(all[a].q), ra);
                let lb = rot(back(all[b].q), rb);
                let was = kept.and_then(|c| c.pts.iter().map(|s| (s, dot(sub(s.la, la), sub(s.la, la)))).filter(|s| s.1 < close).min_by(|x, y| x.1.total_cmp(&y.1)).map(|s| (s.0, c)));
                let (push, drag) = was.map_or((0.0, [0.0; 2]), |(s, c)| {
                    let old = add(mul(c.t[0], s.drag[0]), mul(c.t[1], s.drag[1]));
                    (s.push, [dot(old, t[0]), dot(old, t[1])])
                });
                let weigh = |d: V| {
                    let (x, y) = (cross(ra, d), cross(rb, d));
                    let k = im[a] + im[b] + dot(x, times(&ii[a], x)) + dot(y, times(&ii[b], y));
                    if k > 1e-15 && dot(d, d) > 0.5 { 1.0 / k } else { 0.0 }
                };
                let speed = sub(add(all[b].v, cross(all[b].w, rb)), add(all[a].v, cross(all[a].w, ra)));
                Spot { la, lb, base: sep - dot(sub(*q, *p), n), gap: *sep, ra, rb, push, most: 0.0, drag, before: dot(speed, n), mass: [weigh(n), weigh(t[0]), weigh(t[1])] }
            }).collect();
            fresh.push(Contact { key, n, t, grip: (all[a].grip * all[b].grip).sqrt(), bounce: all[a].bounce.max(all[b].bounce), pts });
        }
        fresh.sort_by_key(|c| same(&c.key));
        let mut woken: Vec<usize> = vec![];
        for c in &fresh {
            let (a, b) = (c.key.0 as usize, c.key.2 as usize);
            let (la, lb) = (live(&all, a) || driven(&all, a), live(&all, b) || driven(&all, b));
            let near = c.pts.iter().any(|p| p.base + dot(sub(add(all[b].at, p.rb), add(all[a].at, p.ra)), c.n) + (p.before - gravity * DT).min(0.0) * DT * 1.5 < 0.004 * all[a].size.min(all[b].size) && p.before < -0.02);
            if la != lb && near {
                let who = if la { b } else { a };
                if im[who] > 0.0 && all[who].asleep {
                    woken.push(who);
                }
            }
        }
        while let Some(i) = woken.pop() {
            if !all[i].asleep {
                continue;
            }
            (all[i].asleep, calm[i]) = (false, 0.0);
            for c in &fresh {
                let (a, b) = (c.key.0 as usize, c.key.2 as usize);
                if a == i && im[b] > 0.0 && all[b].asleep {
                    woken.push(b);
                } else if b == i && im[a] > 0.0 && all[a].asleep {
                    woken.push(a);
                }
            }
        }
        if let Some(m) = &mover {
            for (i, now) in m.joined.iter().enumerate() {
                if *now && all[i].asleep && im[i] > 0.0 && m.restless(i, t) {
                    (all[i].asleep, calm[i]) = (false, 0.0);
                }
            }
            for _ in 0..4 {
                for &(a, b) in &m.pairs {
                    for (a, b) in [(a, b), (b, a)] {
                        if (live(&all, a) && calm[a] == 0.0 || driven(&all, a)) && im[b] > 0.0 && all[b].asleep {
                            (all[b].asleep, calm[b]) = (false, 0.0);
                        }
                    }
                }
            }
        }
        let on: Vec<bool> = (0..n).map(|i| live(&all, i)).collect();
        if let Some(m) = &mut mover {
            m.begin(step, &all, planes, &there, &on, gravity);
        }
        let w_of = |i: usize| if on[i] { im[i] } else { 0.0 };
        let mut work: Vec<usize> = (0..fresh.len()).filter(|k| on[fresh[*k].key.0 as usize] || on[fresh[*k].key.2 as usize]).collect();
        work.sort_by(|x, y| {
            let low = |k: usize| fresh[k].pts.first().map_or(0.0, |p| all[fresh[k].key.0 as usize].at[1] + p.ra[1]);
            low(*x).total_cmp(&low(*y)).then(x.cmp(y))
        });
        let kick = |all: &mut [Body], ii: &[M], a: usize, b: usize, ra: V, rb: V, p: V| {
            if on[a] {
                all[a].v = sub(all[a].v, mul(p, im[a]));
                all[a].w = sub(all[a].w, times(&ii[a], cross(ra, p)));
            }
            if on[b] {
                all[b].v = add(all[b].v, mul(p, im[b]));
                all[b].w = add(all[b].w, times(&ii[b], cross(rb, p)));
            }
        };
        let mut rests: Vec<bool> = (0..n).map(|i| pressed[i] && all[i].ball().is_some()).collect();
        for c in &fresh {
            if c.pts.iter().any(|p| p.push > 0.0) {
                (rests[c.key.0 as usize], rests[c.key.2 as usize]) = (true, true);
            }
        }
        for part in 0..PARTS {
            for i in 0..real {
                if !on[i] {
                    continue;
                }
                all[i].v[1] -= gravity * H;
                let slow = if hooks[i].is_some() { 0.03 } else if rests[i] { if all[i].ball().is_some() { 0.0 } else { 1.2 } } else { 0.02 };
                all[i].w = mul(all[i].w, 1.0 / (1.0 + H * slow));
                if let (true, Some(r)) = (rests[i], all[i].ball()) {
                    let less = all[i].roll * gravity / r * (ii[i][2][2] * r * r / im[i] + 1.0) * H;
                    let quick = len(all[i].w);
                    all[i].w = if quick <= less { [0.0; 3] } else { mul(all[i].w, 1.0 - less / quick) };
                }
                if all[i].calm > 0.0 && t > tame[i] && t < tame[i] + 0.7 {
                    let k = 1.0 / (1.0 + H * all[i].calm);
                    (all[i].v[0], all[i].v[2]) = (all[i].v[0] * k, all[i].v[2] * k);
                }
                if all[i].steady && t > tame[i] {
                    let q = all[i].q;
                    let s = if q[3] < 0.0 { -2.0 } else { 2.0 };
                    let pull = mul([q[0], q[1], q[2]], s * 1600.0 * H);
                    all[i].w = mul(sub(all[i].w, pull), 1.0 / (1.0 + H * 80.0));
                }
                if hooks[i].is_some() {
                    all[i].v = mul(all[i].v, 1.0 / (1.0 + H * 0.03));
                }
            }
            for i in 0..real {
                if let (Some(_), true) = (hooks[i], on[i]) {
                    let r = rot(all[i].q, hooks[i].unwrap_or_default());
                    let p = held[i];
                    all[i].v = add(all[i].v, mul(p, im[i]));
                    all[i].w = add(all[i].w, times(&ii[i], cross(r, p)));
                }
            }
            for &k in &work {
                let c = &fresh[k];
                let (a, b) = (c.key.0 as usize, c.key.2 as usize);
                for p in &c.pts {
                    let imp = add(mul(c.n, p.push), add(mul(c.t[0], p.drag[0]), mul(c.t[1], p.drag[1])));
                    kick(&mut all, &ii, a, b, p.ra, p.rb, imp);
                }
            }
            for bias in [true, false] {
                for i in 0..real {
                    let (Some(l), true) = (hooks[i], on[i]) else { continue };
                    let r = rot(all[i].q, l);
                    let goal = all[i].hang.unwrap_or_default();
                    let off = sub(add(all[i].at, r), goal);
                    let v = add(all[i].v, cross(all[i].w, r));
                    let mut k: M = [[0.0; 3]; 3];
                    for axis in 0..3 {
                        let mut e = [0.0; 3];
                        e[axis] = 1.0;
                        let col = add(mul(e, im[i]), cross(times(&ii[i], cross(r, e)), r));
                        for row in 0..3 {
                            k[row][axis] = col[row];
                        }
                    }
                    if flat {
                        k[2][2] = 1.0;
                    }
                    let inv = inverse(&k);
                    let want = if bias { add(v, mul(off, tie.rate)) } else { v };
                    let mut p = mul(times(&inv, want), -1.0);
                    if bias {
                        p = sub(mul(p, tie.mass), mul(held[i], tie.push));
                    }
                    if flat {
                        p[2] = 0.0;
                    }
                    held[i] = add(held[i], p);
                    all[i].v = add(all[i].v, mul(p, im[i]));
                    all[i].w = add(all[i].w, times(&ii[i], cross(r, p)));
                }
                for &k in &work {
                    let (n, t, grip) = (fresh[k].n, fresh[k].t, fresh[k].grip);
                    let (a, b) = (fresh[k].key.0 as usize, fresh[k].key.2 as usize);
                    let s = if w_of(a) == 0.0 || w_of(b) == 0.0 { &hard } else { &soft };
                    for p in &mut fresh[k].pts {
                        let now = sub(add(all[b].at, rot(all[b].q, p.lb)), add(all[a].at, rot(all[a].q, p.la)));
                        let sep = p.base + dot(now, n);
                        let speed = sub(add(all[b].v, cross(all[b].w, p.rb)), add(all[a].v, cross(all[a].w, p.ra)));
                        let vn = dot(speed, n);
                        let (add_v, mass, push) = if sep > 0.0 { (sep / H, 1.0, 0.0) } else if bias { ((s.rate * sep).max(-3.0), s.mass, s.push) } else { (0.0, 1.0, 0.0) };
                        let d = -p.mass[0] * mass * (vn + add_v) - push * p.push;
                        let next = (p.push + d).max(0.0);
                        let d = next - p.push;
                        p.push = next;
                        p.most = p.most.max(next);
                        kick(&mut all, &ii, a, b, p.ra, p.rb, mul(n, d));
                    }
                    for p in &mut fresh[k].pts {
                        let speed = sub(add(all[b].v, cross(all[b].w, p.rb)), add(all[a].v, cross(all[a].w, p.ra)));
                        let want = [p.drag[0] - p.mass[1] * dot(speed, t[0]), p.drag[1] - p.mass[2] * dot(speed, t[1])];
                        let (l, most) = ((want[0] * want[0] + want[1] * want[1]).sqrt(), grip * p.push);
                        let next = if l > most { [want[0] * most / l, want[1] * most / l] } else { want };
                        let imp = add(mul(t[0], next[0] - p.drag[0]), mul(t[1], next[1] - p.drag[1]));
                        p.drag = next;
                        kick(&mut all, &ii, a, b, p.ra, p.rb, imp);
                    }
                }
                if bias {
                    for i in 0..real {
                        if on[i] && mover.as_ref().is_none_or(|m| !m.busy[i]) {
                            let b = &mut all[i];
                            b.at = add(b.at, mul(b.v, H));
                            let w = b.w;
                            let d = spun([w[0] * H / 2.0, w[1] * H / 2.0, w[2] * H / 2.0, 0.0], b.q);
                            b.q = level([b.q[0] + d[0], b.q[1] + d[1], b.q[2] + d[2], b.q[3] + d[3]]);
                        } else if driven(&all, i) {
                            let b = &mut all[i];
                            b.at = add(b.at, mul(b.v, H));
                            let w = b.w;
                            let d = spun([w[0] * H / 2.0, w[1] * H / 2.0, w[2] * H / 2.0, 0.0], b.q);
                            b.q = level([b.q[0] + d[0], b.q[1] + d[1], b.q[2] + d[2], b.q[3] + d[3]]);
                        }
                    }
                    if let Some(m) = &mut mover {
                        m.part(&mut all, &im, &ii, &on, &there, planes, gravity, t, part, flat);
                    }
                }
            }
        }
        for &k in &work {
            let (n, e) = (fresh[k].n, fresh[k].bounce);
            let (a, b) = (fresh[k].key.0 as usize, fresh[k].key.2 as usize);
            for p in &mut fresh[k].pts {
                if e <= 0.0 || p.before > -0.6 || p.most <= 0.0 {
                    continue;
                }
                let speed = sub(add(all[b].v, cross(all[b].w, p.rb)), add(all[a].v, cross(all[a].w, p.ra)));
                let d = -p.mass[0] * (dot(speed, n) + e * p.before);
                let next = (p.push + d).max(0.0);
                let d = next - p.push;
                p.push = next;
                kick(&mut all, &ii, a, b, p.ra, p.rb, mul(n, d));
            }
        }
        for &k in &work {
            let c = &fresh[k];
            if c.pts.iter().all(|p| p.most <= 0.0) {
                continue;
            }
            let who = (c.key.0 as usize, c.key.2 as usize);
            let new = last.insert(who, step).is_none_or(|l| l + 6 < step);
            let hard = c.pts.iter().map(|p| -p.before).fold(0.0, f64::max);
            if new && hard > 0.3 {
                for (i, o) in [who, (who.1, who.0)] {
                    if all[i].steady && tame[i] < t - 0.3 && (im[o] > 0.0 || driven(&all, o)) {
                        all[i].steady = false;
                    }
                }
            }
            if new {
                (tame[who.0], tame[who.1]) = (tame[who.0].min(t), tame[who.1].min(t));
                let soon = c.pts.iter().filter(|p| p.before < -1e-6).map(|p| (p.gap / -p.before).clamp(0.0, DT)).fold(DT, f64::min);
                touches.push(Touch { t: t + soon, a: who.0, b: who.1, speed: hard, n: c.n });
            }
        }
        let mut root: Vec<usize> = (0..n).collect();
        fn top(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        if let Some(m) = &mut mover {
            m.end(step);
            for &(a, b) in &m.pairs {
                if im[a] > 0.0 && im[b] > 0.0 {
                    let (x, y) = (top(&mut root, a), top(&mut root, b));
                    root[x.max(y)] = x.min(y);
                }
            }
        }
        let mut stirred = vec![false; n];
        for &k in &work {
            let c = &fresh[k];
            let (a, b) = (c.key.0 as usize, c.key.2 as usize);
            if c.pts.iter().all(|p| p.most <= 0.0) {
                continue;
            }
            if im[a] > 0.0 && im[b] > 0.0 {
                let (x, y) = (top(&mut root, a), top(&mut root, b));
                root[x.max(y)] = x.min(y);
            } else if driven(&all, a) {
                stirred[b] = true;
            } else if driven(&all, b) {
                stirred[a] = true;
            }
        }
        let mut least = vec![f64::MAX; n];
        for i in 0..real {
            if !on[i] {
                continue;
            }
            let b = &all[i];
            let quick = len(b.v).max(len(b.w) * b.size * 0.6);
            let still = quick < 0.025 + 0.02 * b.size.min(1.0) && !stirred[i] && (rests[i] || b.hang.is_some() || gravity == 0.0 || mover.as_ref().is_some_and(|m| m.busy[i])) && mover.as_ref().is_none_or(|m| !m.busy[i] || !m.restless(i, t));
            calm[i] = if still { calm[i] + DT } else { 0.0 };
            let r = top(&mut root, i);
            least[r] = least[r].min(calm[i]);
        }
        for i in 0..real {
            if on[i] && least[top(&mut root, i)] > if all[i].hang.is_some() || mover.as_ref().is_some_and(|m| m.busy[i]) { 0.6 } else { 0.25 } {
                (all[i].asleep, all[i].v, all[i].w) = (true, [0.0; 3], [0.0; 3]);
            }
        }
        pressed.fill(false);
        for c in fresh.iter().filter(|c| c.pts.iter().any(|p| p.most > 0.0)) {
            (pressed[c.key.0 as usize], pressed[c.key.2 as usize]) = (true, true);
        }
        old = fresh;
    }
    (Run { paths, touches }, mover.map_or(Told::default(), Mover::done))
}
