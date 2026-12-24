use super::{V3, World, add, cross, dot, mul, norm, sub, turned};
use std::sync::Arc;

pub struct Join {
    pub name: String,
    pub label: String,
    pub who: Vec<usize>,
}

pub struct Carry {
    pub who: Vec<usize>,
    also: Vec<usize>,
    step: f64,
    keys: Vec<[V3; 4]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Shift {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub turn: f64,
}

pub(super) fn about(p: V3, axis: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    add(add(mul(p, c), mul(cross(axis, p), s)), mul(axis, dot(axis, p) * (1.0 - c)))
}

fn middle(all: &[V3]) -> V3 {
    let (lo, hi) = all.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (std::array::from_fn(|i| a[i].min(p[i])), std::array::from_fn(|i| b[i].max(p[i]))));
    std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0)
}

impl Carry {
    fn at(&self, t: f64) -> Option<[V3; 4]> {
        let x = t.max(0.0) / self.step;
        let i = x as usize;
        let (a, b) = (self.keys.get(i)?, self.keys.get(i + 1)?);
        let u = (x - i as f64) as f32;
        Some(std::array::from_fn(|k| std::array::from_fn(|c| a[k][c] + (b[k][c] - a[k][c]) * u)))
    }

    pub fn mark(&self) -> String {
        format!("{:?}{:.4}{:.4?}", self.who, self.step, self.keys)
    }
}

pub type Kept = Arc<std::sync::RwLock<Vec<Arc<Carry>>>>;

impl World {
    pub(super) fn carried(&self, t: f64, lits: &mut [super::Lit]) {
        for c in self.carry.read().iter().flat_map(|c| c.iter()) {
            let Some(m) = c.at(t) else { continue };
            let by = |p: V3| add(add(mul(m[0], p[0]), mul(m[1], p[1])), mul(m[2], p[2]));
            for l in lits.iter_mut().filter(|l| c.who.contains(&l.who) || c.also.contains(&l.who)) {
                l.p = l.p.map(|p| add(by(p), m[3]));
                l.n = l.n.map(|n| norm(by(n)));
            }
        }
    }

    pub fn joins(&self) -> &[Join] {
        &self.joins
    }

    pub fn members(&self, prop: usize) -> Vec<usize> {
        self.props.get(prop).map_or(vec![], |p| p.who.clone())
    }

    pub fn carries(&self) -> String {
        self.carry.read().iter().flat_map(|c| c.iter()).map(|c| c.mark()).collect()
    }

    pub fn drop_carry(&self, who: &[usize]) {
        if let Ok(mut c) = self.carry.write() {
            c.retain(|c| c.who != who);
        }
    }

    fn body(&self, who: &[usize], t: f64) -> Vec<V3> {
        let solid = |k: &usize| { let th = &self.things[*k]; th.emit.is_none() && th.flame.is_none() && th.sea.is_none() };
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k) && solid(&k)).collect();
        self.any_of(t, true, Some(&pick), true).iter().flat_map(|l| l.p).collect()
    }

    pub fn flat(&self, who: &[usize], t: f64, w: usize, h: usize) -> Vec<[f64; 2]> {
        let v = self.view(t, w, h);
        let fades = self.fades(t);
        if who.iter().all(|k| fades[*k] <= 0.05) {
            return vec![];
        }
        self.body(who, t).iter().map(|p| {
            let d = sub(*p, v.eye);
            let z = dot(d, v.fwd).max(0.05);
            [((dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5 * w as f32) as f64, ((1.0 - dot(d, v.up) * v.f / z) * 0.5 * h as f32) as f64]
        }).collect()
    }

    pub fn lean(&self, who: &[usize], t: f64) -> Option<f64> {
        let v = self.view(t, 100, 100);
        let first = &self.things[*who.first()?];
        let mut up = [0.0, 1.0, 0.0];
        if who.len() == 1 {
            up = turned(up, [0, 1, 2].map(|i| first.turn[i].at(t)));
        }
        for g in first.inside.iter().filter(|g| who.iter().all(|k| self.things[*k].inside.contains(g))) {
            up = turned(up, self.group(*g, t)[1]);
        }
        if let Some(m) = self.carry.read().ok()?.iter().find(|c| c.who == who).and_then(|c| c.at(t)) {
            up = norm(add(add(mul(m[0], up[0]), mul(m[1], up[1])), mul(m[2], up[2])));
        }
        let (x, y) = (dot(up, v.right), dot(up, v.up));
        (x.hypot(y) > 0.35).then(|| (x.atan2(y) as f64).to_degrees())
    }

    pub fn hold(&self, who: &[usize], step: f64, path: &[Shift], (w, h): (usize, usize)) {
        self.drop_carry(who);
        let last = (path.len() - 1).max(1) as f64;
        for start in [1.0, 0.8, 0.62, 0.45, 0.3] {
            let made: Vec<([V3; 4], bool)> = path.iter().enumerate().map(|(i, s)| {
                let t = i as f64 * step;
                let u = i as f64 / last;
                let m = 1.0 - (1.0 - start) * (1.0 - u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)) as f32;
                self.shifted(who, t, s, m, (w, h))
            }).collect();
            if made.iter().all(|k| k.1) || start < 0.31 {
                if let Ok(mut c) = self.carry.write() {
                    c.push(Arc::new(Carry { also: self.heirs(who, step * last), who: who.to_vec(), step, keys: made.into_iter().map(|k| k.0).collect() }));
                }
                return;
            }
        }
    }

    fn shifted(&self, who: &[usize], t: f64, s: &Shift, m: f32, (w, h): (usize, usize)) -> ([V3; 4], bool) {
        let v = self.view(t, w, h);
        let all = self.body(who, t);
        let c = middle(&all);
        let px = 2.0 * dot(sub(c, v.eye), v.fwd).max(0.05) / v.f / h as f32;
        let to = add(c, add(mul(v.right, s.x as f32 * px), mul(v.up, -s.y as f32 * px)));
        let axis = norm(sub(to, v.eye));
        let lin: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| mul(about(e, axis, (s.turn as f32).to_radians()), s.size as f32 * m));
        let by = |p: V3| add(add(mul(lin[0], p[0]), mul(lin[1], p[1])), mul(lin[2], p[2]));
        let off = sub(add(v.eye, mul(sub(to, v.eye), m)), by(c));
        let (lo, hi) = all.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        let low = all.iter().map(|p| add(by(*p), off)[1]).fold(f32::MAX, f32::min);
        ([lin[0], lin[1], lin[2], off], low >= lo - (hi - lo) * 0.03 - 0.004)
    }
}
