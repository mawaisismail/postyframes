use crate::exact::{atan2, exp, sin_cos};
use crate::bodies::{Body, H, M, Part, Plane, Q, RATE, V, add, back, cross, dot, inverse, len, level, mul, rot, spun, sub, times, unit};

pub const SHOWN: f64 = 60.0;
pub const EARTH: f64 = 9.8;
const DT: f64 = 1.0 / RATE;
const LEAVE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    World(V),
    Body(usize, V),
}

#[derive(Clone, Debug)]
pub enum Law {
    Keep { long: f64, min: bool, max: bool },
    Pin,
    Hinge { axis: V, min: f64, max: f64 },
    Slide { axis: V, min: f64, max: f64, turns: bool },
}

#[derive(Clone, Debug, Default)]
pub struct Motor {
    pub to: Vec<f64>,
    pub speed: Option<f64>,
    pub force: f64,
    pub soft: f64,
    pub from: f64,
    pub until: f64,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub a: Hold,
    pub b: Hold,
    pub law: Law,
    pub soft: f64,
    pub damp: f64,
    pub tears: f64,
    pub from: f64,
    pub until: f64,
    pub motor: Option<Motor>,
    pub back: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: u32,
    pub b: u32,
    pub long: f64,
    pub give: f64,
    pub press: f64,
}

#[derive(Clone, Debug)]
pub struct Tie {
    pub point: usize,
    pub to: Hold,
    pub way: Vec<V>,
}

#[derive(Clone, Debug, Default)]
pub struct Net {
    pub at: Vec<V>,
    pub mass: f64,
    pub line: Option<f64>,
    pub links: Vec<Link>,
    pub faces: Vec<[usize; 3]>,
    pub ring: Vec<usize>,
    pub fill: Option<(f64, f64)>,
    pub ties: Vec<Tie>,
    pub thick: f64,
    pub apart: f64,
    pub free: Option<f64>,
    pub wind: V,
    pub drag: f64,
    pub calm: f64,
    pub grip: f64,
    pub skip: Vec<usize>,
    pub touch: bool,
    pub small: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Rules {
    pub nets: Vec<Net>,
    pub rules: Vec<Rule>,
    pub apart: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, Default)]
pub struct Spun {
    pub frames: Vec<Vec<[f32; 3]>>,
    pub met: Vec<(f64, usize, f64)>,
    pub still: Option<f64>,
    pub over: f64,
}

impl Spun {
    pub fn at(&self, t: f64) -> Vec<[f32; 3]> {
        let Some(end) = self.frames.len().checked_sub(1) else { return vec![] };
        let x = (t * SHOWN).clamp(0.0, end as f64);
        let i = x.floor() as usize;
        let (a, b, k) = (&self.frames[i], &self.frames[(i + 1).min(end)], (x - i as f64) as f32);
        a.iter().zip(b).map(|(a, b)| [0, 1, 2].map(|j| a[j] + (b[j] - a[j]) * k)).collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Told {
    pub nets: Vec<Spun>,
    pub broke: Vec<(f64, usize)>,
    pub angles: Vec<Vec<f32>>,
}

pub fn mark(nets: &[&Net], rules: &[Rule], apart: &[(usize, usize)], put: &mut dyn FnMut(f64)) {
    [nets.len(), rules.len(), apart.len()].into_iter().chain(apart.iter().flat_map(|a| [a.0, a.1])).for_each(|v| put(v as f64));
    let hold = |h: &Hold, put: &mut dyn FnMut(f64)| match h {
        Hold::World(p) => p.iter().chain(&[-1.0]).for_each(|v| put(*v)),
        Hold::Body(b, p) => p.iter().chain(&[*b as f64]).for_each(|v| put(*v)),
    };
    for n in nets {
        n.at.iter().flatten().for_each(|v| put(*v));
        n.links.iter().flat_map(|l| [l.a as f64, l.b as f64, l.long, l.give, l.press]).for_each(&mut *put);
        n.faces.iter().flatten().chain(&n.ring).chain(&n.skip).for_each(|v| put(*v as f64));
        for t in &n.ties {
            put(t.point as f64);
            hold(&t.to, put);
            t.way.iter().flatten().for_each(|v| put(*v));
        }
        let (a, b) = n.fill.unwrap_or((-1.0, -1.0));
        n.wind.into_iter().chain([n.mass, n.line.unwrap_or(-1.0), a, b, n.thick, n.apart, n.free.unwrap_or(-1.0), n.drag, n.calm, n.grip, n.small as f64, n.touch as u8 as f64]).for_each(&mut *put);
    }
    for r in rules {
        hold(&r.a, put);
        hold(&r.b, put);
        let law = match &r.law {
            Law::Keep { long, min, max } => [1.0, *long, *min as u8 as f64, *max as u8 as f64, 0.0, 0.0, 0.0],
            Law::Pin => [2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Law::Hinge { axis, min, max } => [3.0, axis[0], axis[1], axis[2], *min, *max, 0.0],
            Law::Slide { axis, min, max, turns } => [4.0, axis[0], axis[1], axis[2], *min, *max, *turns as u8 as f64],
        };
        law.into_iter().chain([r.soft, r.damp, r.tears, r.from, r.until]).chain(r.back.into_iter().flat_map(|b| [b.0, b.1])).for_each(&mut *put);
        if let Some(m) = &r.motor {
            m.to.iter().copied().chain([m.speed.unwrap_or(f64::MAX), m.force, m.soft, m.from, m.until]).for_each(&mut *put);
        }
    }
}

struct Near {
    who: u32,
    body: u32,
    part: u32,
}

const WIDE: usize = 8;

struct Pack {
    a: [u32; WIDE],
    b: [u32; WIDE],
    n: usize,
    row: bool,
    long: [f64; WIDE],
    give: [f64; WIDE],
    press: [f64; WIDE],
}

impl Pack {
    fn all(links: &[Link], count: usize) -> Vec<Pack> {
        let mut seen = vec![0u32; count];
        let mut out: Vec<Pack> = vec![];
        for c in links {
            let k = out.len() as u32;
            let new = out.last().is_none_or(|p| p.n == WIDE) || seen[c.a as usize] == k || seen[c.b as usize] == k;
            if new {
                out.push(Pack { a: [c.a; WIDE], b: [c.b; WIDE], n: 0, row: false, long: [1.0; WIDE], give: [0.0; WIDE], press: [0.0; WIDE] });
            }
            let k = out.len();
            let p = &mut out[k - 1];
            (p.a[p.n], p.b[p.n], p.long[p.n], p.give[p.n], p.press[p.n]) = (c.a, c.b, c.long, c.give, c.press);
            p.n += 1;
            (seen[c.a as usize], seen[c.b as usize]) = (k as u32, k as u32);
        }
        out.iter_mut().for_each(|p| p.row = p.n == WIDE && (0..WIDE as u32).all(|k| p.a[k as usize] == p.a[0] + k && p.b[k as usize] == p.b[0] + k));
        out
    }

    #[inline(always)]
    fn pull(&self, d: &[[f64; WIDE]; 3], wa: &[f64; WIDE], wb: &[f64; WIDE], hh: f64) -> [f64; WIDE] {
        let mut p = [0.0f64; WIDE];
        for k in 0..WIDE {
            let far = (d[0][k] * d[0][k] + d[1][k] * d[1][k] + d[2][k] * d[2][k]).sqrt();
            let off = far - self.long[k];
            let soft = if off > 0.0 { self.give[k] } else { self.press[k] };
            p[k] = off / ((far + 1e-12) * (wa[k] + wb[k] + soft * hh + 1e-12));
        }
        p
    }

    #[inline(always)]
    fn row(&self, x: &mut [V], w: &[f64], hh: f64) -> bool {
        let (i, j) = (self.a[0] as usize, self.b[0] as usize);
        if !self.row || i + WIDE > j {
            return false;
        }
        let (low, high) = x.split_at_mut(j);
        let (Some(a), Some(b)) = (low[i..].first_chunk_mut::<WIDE>(), high.first_chunk_mut::<WIDE>()) else { return false };
        let (Some(wa), Some(wb)) = (w[i..].first_chunk::<WIDE>(), w[j..].first_chunk::<WIDE>()) else { return false };
        let mut d = [[0.0f64; WIDE]; 3];
        for k in 0..WIDE {
            (d[0][k], d[1][k], d[2][k]) = (b[k][0] - a[k][0], b[k][1] - a[k][1], b[k][2] - a[k][2]);
        }
        let p = self.pull(&d, wa, wb, hh);
        for k in 0..WIDE {
            let (pa, pb) = (p[k] * wa[k], p[k] * wb[k]);
            a[k] = [a[k][0] + d[0][k] * pa, a[k][1] + d[1][k] * pa, a[k][2] + d[2][k] * pa];
            b[k] = [b[k][0] - d[0][k] * pb, b[k][1] - d[1][k] * pb, b[k][2] - d[2][k] * pb];
        }
        true
    }

    #[inline(always)]
    fn solve(&self, x: &mut [V], w: &[f64], hh: f64) {
        if self.row(x, w, hh) {
            return;
        }
        let mut d = [[0.0f64; WIDE]; 3];
        let (mut wa, mut wb) = ([0.0f64; WIDE], [0.0f64; WIDE]);
        for k in 0..WIDE {
            let (i, j) = (self.a[k] as usize, self.b[k] as usize);
            (d[0][k], d[1][k], d[2][k]) = (x[j][0] - x[i][0], x[j][1] - x[i][1], x[j][2] - x[i][2]);
            (wa[k], wb[k]) = (w[i], w[j]);
        }
        let p = self.pull(&d, &wa, &wb, hh);
        for k in 0..self.n {
            let (i, j) = (self.a[k] as usize, self.b[k] as usize);
            let (pa, pb) = (p[k] * wa[k], p[k] * wb[k]);
            x[i] = [x[i][0] + d[0][k] * pa, x[i][1] + d[1][k] * pa, x[i][2] + d[2][k] * pa];
            x[j] = [x[j][0] - d[0][k] * pb, x[j][1] - d[1][k] * pb, x[j][2] - d[2][k] * pb];
        }
    }
}

struct Live {
    x: Vec<V>,
    packs: Vec<Pack>,
    v: Vec<V>,
    was: Vec<V>,
    w: Vec<f64>,
    tied: Vec<bool>,
    near: Vec<Near>,
    close: Vec<(u32, u32, f64)>,
    asleep: bool,
    quiet: f64,
    out: Spun,
    tall: f64,
    blown: Vec<V>,
    sway: Vec<f64>,
    gust: f64,
    since: Vec<V>,
    through: Vec<bool>,
}

struct Set {
    aa: V,
    ab: V,
    ra: V,
    rb: V,
    turn: Q,
    angle: f64,
    last: f64,
    pull: f64,
    broken: bool,
}

pub struct Mover {
    r: Rules,
    leads: Vec<usize>,
    live: Vec<Live>,
    set: Vec<Set>,
    pub joined: Vec<bool>,
    pub pairs: Vec<(usize, usize)>,
    pub apart: Vec<(usize, usize)>,
    pub busy: Vec<bool>,
    told: Told,
    small: usize,
}

fn side(axis: V) -> V {
    unit(cross(axis, if axis[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }))
}

struct Bodies<'a> {
    was: Vec<(V, Q)>,
    all: &'a mut [Body],
    im: &'a [f64],
    ii: &'a [M],
    on: &'a [bool],
    flat: bool,
    leads: usize,
}

impl Bodies<'_> {
    fn arm(&self, h: &Hold) -> V {
        match h {
            Hold::World(_) => [0.0; 3],
            Hold::Body(b, p) => rot(self.all[*b].q, *p),
        }
    }

    fn place(&self, h: &Hold) -> V {
        match h {
            Hold::World(p) => *p,
            Hold::Body(b, p) => add(self.all[*b].at, rot(self.all[*b].q, *p)),
        }
    }

    fn free(&self, h: &Hold) -> Option<usize> {
        match h {
            Hold::Body(b, _) if self.on[*b] && self.leads != *b => Some(*b),
            _ => None,
        }
    }

    fn weigh(&self, h: &Hold, n: V) -> f64 {
        self.free(h).map_or(0.0, |b| {
            let x = cross(self.arm(h), n);
            self.im[b] + dot(x, times(&self.ii[b], x))
        })
    }

    fn block(&self, h: &Hold, k: &mut M) {
        let Some(b) = self.free(h) else { return };
        let r = self.arm(h);
        for axis in 0..3 {
            let mut e = [0.0; 3];
            e[axis] = 1.0;
            let col = add(mul(e, self.im[b]), cross(times(&self.ii[b], cross(r, e)), r));
            for row in 0..3 {
                k[row][axis] += col[row];
            }
        }
    }

    fn turn(&mut self, b: usize, by: V) {
        let q = self.all[b].q;
        let d = spun([by[0] / 2.0, by[1] / 2.0, by[2] / 2.0, 0.0], q);
        self.all[b].q = level([q[0] + d[0], q[1] + d[1], q[2] + d[2], q[3] + d[3]]);
    }

    fn shove(&mut self, h: &Hold, p: V) {
        if let Some(b) = self.free(h) {
            let r = self.arm(h);
            self.all[b].at = add(self.all[b].at, mul(p, self.im[b]));
            self.turn(b, times(&self.ii[b], cross(r, p)));
        }
    }

    fn twist(&mut self, h: &Hold, p: V) {
        if let Some(b) = self.free(h) {
            self.turn(b, times(&self.ii[b], p));
        }
    }

    fn eases(&self, h: &Hold, n: V) -> f64 {
        self.free(h).map_or(0.0, |b| dot(n, times(&self.ii[b], n)))
    }

    fn gone(&self, h: &Hold, long: f64) -> V {
        match h {
            Hold::Body(b, at) if self.on[*b] => sub(add(self.all[*b].at, self.arm(h)), add(self.was[*b].0, rot(self.was[*b].1, *at))),
            _ => mul(self.quick(h).0, long),
        }
    }

    fn quick(&self, h: &Hold) -> (V, V) {
        match h {
            Hold::World(_) => ([0.0; 3], [0.0; 3]),
            Hold::Body(b, _) => (add(self.all[*b].v, cross(self.all[*b].w, self.arm(h))), self.all[*b].w),
        }
    }

    fn kick(&mut self, h: &Hold, p: V, turn: V) {
        if let Some(b) = self.free(h) {
            let r = self.arm(h);
            self.all[b].v = add(self.all[b].v, mul(p, self.im[b]));
            self.all[b].w = add(self.all[b].w, times(&self.ii[b], add(cross(r, p), turn)));
        }
    }

    fn q(&self, h: &Hold) -> Q {
        match h {
            Hold::World(_) => [0.0, 0.0, 0.0, 1.0],
            Hold::Body(b, _) => self.all[*b].q,
        }
    }
}

fn into(p: &Part, at: V, thick: f64) -> Option<(V, f64)> {
    match p {
        Part::Ball(c, r) => {
            let d = sub(at, *c);
            let l = len(d);
            (l < r + thick).then(|| (if l > 1e-9 { mul(d, 1.0 / l) } else { [0.0, 1.0, 0.0] }, r + thick - l))
        }
        Part::Hull(h) => {
            let mut best = (f64::MIN, [0.0, 1.0, 0.0]);
            for f in &h.faces {
                let s = dot(f.n, sub(at, h.pts[f.ring[0]]));
                if s > thick {
                    return None;
                }
                if s > best.0 {
                    best = (s, f.n);
                }
            }
            Some((best.1, thick - best.0))
        }
    }
}

fn volume(n: &Net, x: &[V]) -> f64 {
    if n.ring.is_empty() {
        n.faces.iter().map(|f| dot(x[f[0]], cross(x[f[1]], x[f[2]]))).sum::<f64>() / 6.0
    } else {
        (0..n.ring.len()).map(|i| (x[n.ring[i]], x[n.ring[(i + 1) % n.ring.len()]])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / 2.0
    }
}

impl Mover {
    pub fn new(mut r: Rules, all: &[Body], planes: &[Plane], gravity: f64, flat: bool) -> Mover {
        let mut joined = vec![false; all.len()];
        let (mut pairs, mut apart) = (vec![], r.apart.clone());
        let body = |h: &Hold| if let Hold::Body(b, _) = h { Some(*b) } else { None };
        for x in &r.rules {
            for b in [body(&x.a), body(&x.b)].into_iter().flatten() {
                joined[b] = true;
            }
            if let (Some(a), Some(b)) = (body(&x.a), body(&x.b)) {
                pairs.push((a, b));
                if !matches!(x.law, Law::Keep { .. }) {
                    apart.push((a.min(b), a.max(b)));
                }
            }
        }
        for n in &r.nets {
            let on: Vec<usize> = n.ties.iter().filter_map(|t| body(&t.to)).collect();
            on.iter().for_each(|b| joined[*b] = true);
            on.iter().skip(1).filter(|b| **b != on[0]).for_each(|b| pairs.push((on[0], *b)));
        }
        let set = r.rules.iter().map(|x| {
            let (qa, qb) = ([&x.a, &x.b].map(|h| match h { Hold::Body(b, _) => all[*b].q, _ => [0.0, 0.0, 0.0, 1.0] })).into();
            let axis = match x.law { Law::Hinge { axis, .. } | Law::Slide { axis, .. } => unit(axis), _ => [0.0, 1.0, 0.0] };
            let s = side(axis);
            Set { aa: rot(back(qa), axis), ab: rot(back(qb), axis), ra: rot(back(qa), s), rb: rot(back(qb), s), turn: level(spun(back(qa), qb)), angle: 0.0, last: 0.0, pull: 0.0, broken: false }
        }).collect();
        let small = r.nets.iter().map(|n| n.small).max().unwrap_or(1).max(1);
        for n in r.nets.iter_mut().filter(|n| n.line.is_some()) {
            let load: f64 = n.ties.iter().filter_map(|t| body(&t.to)).map(|b| if all[b].fixed || all[b].drive.is_some() { 0.0 } else { all[b].mass }).sum();
            let h = H / small as f64;
            n.mass = n.mass.max(5.0 * gravity * load * h * h / n.links[0].long);
        }
        let live = r.nets.iter().map(|n| {
            let mut tied = vec![false; n.at.len()];
            n.ties.iter().for_each(|t| tied[t.point] = true);
            let w = tied.iter().map(|t| if *t { 0.0 } else { 1.0 / n.mass }).collect();
            let (lo, hi) = n.at.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
            Live { x: n.at.clone(), packs: if n.line.is_some() { vec![] } else { Pack::all(&n.links, n.at.len()) }, v: vec![[0.0; 3]; n.at.len()], was: n.at.clone(), w, tied, near: vec![], close: vec![], asleep: false, quiet: 0.0, out: Spun::default(), tall: (hi - lo).max(0.01), blown: vec![[0.0; 3]; n.at.len()], sway: vec![0.0; n.faces.len()], gust: 1.0, since: vec![], through: vec![] }
        }).collect();
        let told = Told { nets: vec![], broke: vec![], angles: vec![vec![]; r.rules.len()] };
        let leads = r.rules.iter().map(|x| match (&x.a, x.back) {
            (Hold::Body(a, _), Some(_)) if r.rules.iter().any(|y| y.back.is_some() && matches!(y.b, Hold::Body(b, _) if b == *a)) => *a,
            _ => usize::MAX,
        }).collect();
        let mut m = Mover { leads, joined, pairs, apart, busy: vec![false; all.len()], live, set, told, small, r };
        m.settle(all, planes, gravity, flat);
        m
    }

    fn settle(&mut self, all: &[Body], planes: &[Plane], gravity: f64, flat: bool) {
        let n = all.len();
        let (im, ii, on) = (vec![0.0; n], vec![[[0.0; 3]; 3]; n], vec![false; n]);
        let mut all = all.to_vec();
        for k in 0..self.r.nets.len() {
            if self.r.nets[k].free.is_some() || self.r.nets[k].ties.is_empty() {
                continue;
            }
            let there = vec![true; n];
            for step in 0..(5.0 * RATE) as usize {
                self.look(k, &all, &there, gravity, -9.0 + step as f64 * DT);
                let was = all.iter().map(|b| (b.at, b.q)).collect();
                let mut b = Bodies { was, all: &mut all, im: &im, ii: &ii, on: &on, flat, leads: usize::MAX };
                for _ in 0..4 {
                    for small in 0..self.small {
                        self.net(k, &mut b, planes, gravity, H / self.small as f64, 0.0, -9.0 + step as f64 * DT, 2.5, small == 0);
                    }
                }
                if step > 60 && self.live[k].v.iter().all(|v| dot(*v, *v) < 2.5e-5) {
                    break;
                }
            }
            self.live[k].out.met.clear();
            if self.r.nets[k].wind == [0.0; 3] {
                self.live[k].v.fill([0.0; 3]);
            }
        }
    }

    pub fn look(&mut self, k: usize, all: &[Body], there: &[bool], gravity: f64, t: f64) {
        let (n, l) = (&self.r.nets[k], &mut self.live[k]);
        let quick = l.v.iter().map(|v| dot(*v, *v)).fold(0.0, f64::max).sqrt() * DT * 1.3 + gravity * DT * DT;
        let (lo, hi) = l.x.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        l.near.clear();
        if n.touch {
            for (b, body) in all.iter().enumerate() {
                if !there[b] || n.skip.contains(&b) || body.parts.is_empty() {
                    continue;
                }
                let slack = n.thick + quick + (len(body.v) + len(body.w) * body.size) * DT * 1.5 + 0.005;
                for (p, part) in body.parts.iter().enumerate() {
                    let (a, z) = part.reach();
                    let mid = add(body.at, rot(body.q, mul(add(a, z), 0.5)));
                    let r = len(sub(z, a)) / 2.0 + slack;
                    if (0..3).any(|i| mid[i] + r < lo[i] || mid[i] - r > hi[i]) {
                        continue;
                    }
                    let q = back(body.q);
                    for (who, x) in l.x.iter().enumerate() {
                        let d = sub(*x, mid);
                        if dot(d, d) > r * r {
                            continue;
                        }
                        let at = rot(q, sub(*x, body.at));
                        if (0..3).all(|i| at[i] > a[i] - slack && at[i] < z[i] + slack) {
                            l.near.push(Near { who: who as u32, body: b as u32, part: p as u32 });
                        }
                    }
                }
            }
        }
        if n.drag > 0.0 && n.wind != [0.0; 3] {
            l.gust = 1.0 + 0.3 * sin_cos(t * 1.9).0 + 0.18 * sin_cos(t * 4.7 + 1.0).0;
            let mut last = (usize::MAX, 0.0);
            for (s, f) in l.sway.iter_mut().zip(&n.faces).filter(|_| ((t * RATE).round() as i64).rem_euclid(2) == 0) {
                if f[0] != last.0 {
                    last = (f[0], 0.35 * sin_cos(l.x[f[0]][0] * 2.3 + l.x[f[0]][1] * 1.1 - t * 5.0).0);
                }
                *s = last.1;
            }
        }
        let room = n.apart * 0.5;
        if n.apart > 0.0 && (l.since.is_empty() || l.x.iter().zip(&l.since).any(|(a, b)| { let d = sub(*a, *b); dot(d, d) > room * room })) {
            l.since.clone_from(&l.x);
            l.close.clear();
            let cell = n.apart * 2.0;
            let size = (l.x.len() * 2).next_power_of_two();
            let row = |y: usize, z: usize| y.wrapping_mul(73856093) ^ z.wrapping_mul(19349663);
            let part = 1.0 / cell;
            let cells: Vec<[usize; 3]> = l.x.iter().map(|p| [0, 1, 2].map(|i| ((p[i] - lo[i]) * part) as usize + 1)).collect();
            let keys: Vec<usize> = cells.iter().map(|c| row(c[1], c[2]).wrapping_add(c[0]) & (size - 1)).collect();
            let mut first = vec![0u32; size + 1];
            keys.iter().for_each(|k| first[k + 1] += 1);
            (0..size).for_each(|i| first[i + 1] += first[i]);
            let mut fill = first.clone();
            let mut who = vec![([0.0; 3], 0u32); l.x.len()];
            for (i, k) in keys.iter().enumerate() {
                who[fill[*k] as usize] = (l.x[i], i as u32);
                fill[*k] += 1;
            }
            let (near, rest) = (cell * cell, n.apart * n.apart * 3.3);
            for (i, p) in l.x.iter().enumerate() {
                let c = cells[i];
                for (y, z) in [(c[1], c[2]), (c[1] + 1, c[2]), (c[1] - 1, c[2] + 1), (c[1], c[2] + 1), (c[1] + 1, c[2] + 1)] {
                    let own = (y, z) == (c[1], c[2]);
                    let from = row(y, z).wrapping_add(c[0] - 1) & (size - 1);
                    let mut take = |a: usize, b: usize| for (q, j) in &who[first[a] as usize..first[b] as usize] {
                        let d = sub(*q, *p);
                        let j = *j as usize;
                        if dot(d, d) < near && (!own || j > i) && cells[j][1] == y && cells[j][2] == z {
                            let s = sub(n.at[j], n.at[i]);
                            if dot(s, s) > rest {
                                l.close.push((i.min(j) as u32, i.max(j) as u32, n.apart));
                            }
                        }
                    };
                    if from + 3 <= size {
                        take(from, from + 3);
                    } else {
                        take(from, size);
                        take(0, from + 3 - size);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn net(&mut self, k: usize, b: &mut Bodies, planes: &[Plane], gravity: f64, h: f64, part: f64, t: f64, calm: f64, fresh: bool) {
        let (n, l) = (&self.r.nets[k], &mut self.live[k]);
        let real = b.all.len() - planes.len();
        let count = l.x.len();
        let slow = 1.0 / (1.0 + calm.max(n.calm) * h);
        if n.drag > 0.0 && !n.faces.is_empty() && fresh {
            let whole = h * self.small as f64;
            l.blown.fill([0.0; 3]);
            let slow = self.small as f64;
            for (f, sway) in n.faces.iter().zip(&l.sway) {
                let mid = mul(add(l.v[f[0]], add(l.v[f[1]], l.v[f[2]])), 1.0 / 3.0);
                let s = cross(sub(l.x[f[1]], l.x[f[0]]), sub(l.x[f[2]], l.x[f[0]]));
                let area = len(s);
                if area < 1e-12 {
                    continue;
                }
                let s = mul(s, 1.0 / area);
                let blow = [(n.wind[0] + n.wind[2] * sway) * l.gust, n.wind[1] * l.gust, (n.wind[2] - n.wind[0] * sway) * l.gust];
                let go = dot(sub(blow, mid), s);
                let much = (n.drag * area * go.abs() * whole / (6.0 * n.mass)).min(0.3) * go / slow;
                let rel = sub(blow, mid);
                let along = sub(rel, mul(s, go));
                let rub = (n.drag * 0.12 * area * len(rel) * whole / (6.0 * n.mass)).min(0.3) / slow;
                let push = add(mul(s, much), mul(along, rub));
                f.iter().for_each(|i| l.blown[*i] = add(l.blown[*i], push));
            }
        }
        for i in 0..count {
            l.was[i] = l.x[i];
            if l.w[i] > 0.0 {
                let v = &mut l.v[i];
                *v = add(*v, l.blown[i]);
                v[1] -= gravity * h;
                *v = mul(*v, slow);
                l.x[i] = add(l.x[i], mul(*v, h));
            }
        }
        for tie in &n.ties {
            l.x[tie.point] = if tie.way.is_empty() { b.place(&tie.to) } else {
                let i = ((t.max(0.0) + part * DT) * RATE).round() as usize;
                tie.way[i.min(tie.way.len() - 1)]
            };
        }
        if let Some(give) = n.line {
            Mover::string(n, l, b, h, give);
        } else {
            let hh = 1.0 / (h * h);
            for eight in &l.packs {
                eight.solve(&mut l.x, &l.w, hh);
            }
        }
        if let Some((want, soft)) = n.fill {
            let c = volume(n, &l.x) - want;
            let mut g = vec![[0.0; 3]; count];
            if n.ring.is_empty() {
                for f in &n.faces {
                    let (p, q, r) = (l.x[f[0]], l.x[f[1]], l.x[f[2]]);
                    g[f[0]] = add(g[f[0]], mul(cross(q, r), 1.0 / 6.0));
                    g[f[1]] = add(g[f[1]], mul(cross(r, p), 1.0 / 6.0));
                    g[f[2]] = add(g[f[2]], mul(cross(p, q), 1.0 / 6.0));
                }
            } else {
                let m = n.ring.len();
                for i in 0..m {
                    let (p, q) = (l.x[n.ring[(i + m - 1) % m]], l.x[n.ring[(i + 1) % m]]);
                    g[n.ring[i]] = [(q[1] - p[1]) / 2.0, (p[0] - q[0]) / 2.0, 0.0];
                }
            }
            let w: f64 = g.iter().zip(&l.w).map(|(g, w)| dot(*g, *g) * w).sum::<f64>() + soft / (h * h);
            if w > 0.0 {
                for i in 0..count {
                    l.x[i] = sub(l.x[i], mul(g[i], c / w * l.w[i]));
                }
            }
        }
        for (i, j, room) in &l.close {
            let (i, j) = (*i as usize, *j as usize);
            let d = sub(l.x[j], l.x[i]);
            let far = dot(d, d);
            let w = l.w[i] + l.w[j];
            if far >= room * room || far < 1e-18 || w == 0.0 {
                continue;
            }
            let far = far.sqrt();
            let p = mul(d, (room - far) / far / w);
            l.x[i] = sub(l.x[i], mul(p, l.w[i]));
            l.x[j] = add(l.x[j], mul(p, l.w[j]));
            let slip = sub(sub(l.x[j], l.was[j]), sub(l.x[i], l.was[i]));
            let p = mul(slip, 0.2 / w);
            l.x[i] = add(l.x[i], mul(p, l.w[i]));
            l.x[j] = sub(l.x[j], mul(p, l.w[j]));
        }
        for c in &l.near {
            let (who, o) = (c.who as usize, c.body as usize);
            if l.w[who] == 0.0 {
                continue;
            }
            let (at, q) = (b.all[o].at, b.all[o].q);
            let local = rot(back(q), sub(l.x[who], at));
            let Some((s, deep)) = into(&b.all[o].parts[c.part as usize], local, n.thick) else { continue };
            let s = if b.flat { let s = rot(q, s); unit([s[0], s[1], 0.0]) } else { rot(q, s) };
            let spot = Hold::Body(o, sub(local, mul(rot(back(q), s), n.thick)));
            let wb = b.weigh(&spot, s);
            let ground = b.quick(&spot).0;
            let toward = -dot(sub(sub(l.x[who], l.was[who]), b.gone(&spot, h)), s);
            let push = deep.min(toward.max(0.0) + LEAVE * h) / (l.w[who] + wb);
            l.x[who] = add(l.x[who], mul(s, push * l.w[who]));
            b.shove(&spot, mul(s, -push));
            let slip = sub(sub(l.x[who], l.was[who]), mul(ground, h));
            let slip = sub(slip, mul(s, dot(slip, s)));
            let far = len(slip);
            if far > 1e-12 {
                let way = mul(slip, 1.0 / far);
                let w = l.w[who] + b.weigh(&spot, way);
                let p = (far / w).min((n.grip * b.all[o].grip).sqrt() * push);
                l.x[who] = sub(l.x[who], mul(way, p * l.w[who]));
                b.shove(&spot, mul(way, p));
            }
            if !l.out.met.iter().any(|m| m.1 == o) {
                l.out.met.push((t.max(0.0), o, -dot(sub(l.v[who], ground), s)));
            }
        }
        if n.touch {
            let grip = (n.grip * 0.55).sqrt();
            for (pi, p) in planes.iter().enumerate().filter(|p| p.1.only.is_none()) {
                for i in 0..count {
                    let deep = p.d + n.thick - dot(p.n, l.x[i]);
                    if deep > 0.0 && l.w[i] > 0.0 {
                        l.x[i] = add(l.x[i], mul(p.n, deep));
                        let d = sub(l.x[i], l.was[i]);
                        let slip = sub(d, mul(p.n, dot(d, p.n)));
                        let far = len(slip);
                        if far > 1e-12 {
                            l.x[i] = sub(l.x[i], mul(slip, (grip * deep / far).min(1.0)));
                        }
                        if !l.out.met.iter().any(|m| m.1 == real + pi) {
                            l.out.met.push((t.max(0.0), real + pi, -dot(l.v[i], p.n)));
                        }
                    }
                }
            }
        }
        let k = 1.0 / h;
        for i in 0..count {
            l.v[i] = mul(sub(l.x[i], l.was[i]), k);
        }
    }

    fn wait(&mut self, k: usize, b: &mut Bodies, h: f64) {
        let (n, l) = (&self.r.nets[k], &self.live[k]);
        for c in &l.near {
            let (at, q) = (b.all[c.body as usize].at, b.all[c.body as usize].q);
            let local = rot(back(q), sub(l.x[c.who as usize], at));
            let Some((s, deep)) = into(&b.all[c.body as usize].parts[c.part as usize], local, n.thick) else { continue };
            let s = if b.flat { let s = rot(q, s); unit([s[0], s[1], 0.0]) } else { rot(q, s) };
            let spot = Hold::Body(c.body as usize, sub(local, mul(rot(back(q), s), n.thick)));
            let wb = b.weigh(&spot, s);
            if wb > 0.0 && !l.through[c.body as usize] {
                let toward = dot(b.gone(&spot, h), s);
                b.shove(&spot, mul(s, -deep.min(toward.max(0.0) + LEAVE * h) / wb));
            }
        }
    }

    fn string(n: &Net, l: &mut Live, b: &mut Bodies, h: f64, give: f64) {
        let m = l.x.len() - 1;
        let long = n.links[0].long;
        let ends = [0, m].map(|e| n.ties.iter().find(|t| t.point == e && t.way.is_empty()).map(|t| t.to));
        let soft = give / (h * h);
        let (mut way, mut off) = (vec![[0.0; 3]; m], vec![0.0; m]);
        for _ in 0..2 {
            for i in 0..m {
                let d = sub(l.x[i + 1], l.x[i]);
                let far = len(d).max(1e-12);
                (way[i], off[i]) = (mul(d, 1.0 / far), far - long);
            }
            let w = |i: usize, d: V| if l.tied[i] { ends[(i > 0) as usize].map_or(0.0, |e| b.weigh(&e, d)) } else { l.w[i] };
            let (mut up, mut to) = (vec![0.0; m], vec![0.0; m]);
            for i in 0..m {
                let main = w(i, way[i]) + w(i + 1, way[i]) + soft + 1e-9;
                let low = if i > 0 { -l.w[i] * dot(way[i - 1], way[i]) } else { 0.0 };
                let high = if i + 1 < m { -l.w[i + 1] * dot(way[i], way[i + 1]) } else { 0.0 };
                let k = main - if i > 0 { low * up[i - 1] } else { 0.0 };
                up[i] = high / k;
                to[i] = (off[i] - if i > 0 { low * to[i - 1] } else { 0.0 }) / k;
            }
            for i in (0..m - 1).rev() {
                to[i] -= up[i] * to[i + 1];
            }
            for i in 0..m {
                let p = mul(way[i], to[i]);
                l.x[i] = add(l.x[i], mul(p, l.w[i]));
                l.x[i + 1] = sub(l.x[i + 1], mul(p, l.w[i + 1]));
            }
            for (e, i, p) in [(0, 0, mul(way[0], to[0])), (1, m, mul(way[m - 1], -to[m - 1]))] {
                if let Some(hold) = &ends[e] {
                    b.shove(hold, p);
                    l.x[i] = b.place(hold);
                }
            }
        }
        for c in &n.links[m..] {
            let (i, j) = (c.a as usize, c.b as usize);
            let d = sub(l.x[j], l.x[i]);
            let far = len(d);
            let off = far - c.long;
            let w = l.w[i] + l.w[j] + if off > 0.0 { c.give } else { c.press } / (h * h);
            if w > 0.0 && far > 1e-12 && w < 1e18 {
                let p = mul(d, off / (far * w));
                l.x[i] = add(l.x[i], mul(p, l.w[i]));
                l.x[j] = sub(l.x[j], mul(p, l.w[j]));
            }
        }
    }

    fn rule(r: &Rule, s: &mut Set, b: &mut Bodies, h: f64, t: f64) {
        let soft = r.soft / (h * h);
        let (pa, pb) = (b.place(&r.a), b.place(&r.b));
        let mut pull = 0.0f64;
        match r.law {
            Law::Keep { long, min, max } => {
                let d = sub(pb, pa);
                let far = len(d);
                let off = far - long;
                if far > 1e-12 && !(min && off > 0.0 || max && off < 0.0) {
                    let n = mul(d, 1.0 / far);
                    let w = b.weigh(&r.a, n) + b.weigh(&r.b, n) + soft;
                    if w > 0.0 {
                        let p = off / w;
                        b.shove(&r.a, mul(n, p));
                        b.shove(&r.b, mul(n, -p));
                        pull = p.abs();
                    }
                }
            }
            Law::Pin | Law::Hinge { .. } => {
                let d = sub(pb, pa);
                let mut k = [[0.0; 3]; 3];
                b.block(&r.a, &mut k);
                b.block(&r.b, &mut k);
                (0..3).for_each(|i| k[i][i] += soft + 1e-12);
                if b.flat {
                    k[2] = [0.0, 0.0, 1.0];
                    (k[0][2], k[1][2]) = (0.0, 0.0);
                }
                let mut p = times(&inverse(&k), d);
                if b.flat {
                    p[2] = 0.0;
                }
                b.shove(&r.a, p);
                b.shove(&r.b, mul(p, -1.0));
                pull = len(p);
            }
            Law::Slide { min, max, turns, .. } => {
                let axis = rot(b.q(&r.a), s.aa);
                let d = sub(pb, pa);
                let along = dot(d, axis);
                let past = if along > max { along - max } else if along < min { along - min } else { 0.0 };
                let mut off = add(sub(d, mul(axis, along)), mul(axis, past));
                if b.flat {
                    off[2] = 0.0;
                }
                let far = len(off);
                if far > 1e-12 {
                    let n = mul(off, 1.0 / far);
                    let w = b.weigh(&r.a, n) + b.weigh(&r.b, n) + soft;
                    if w > 0.0 {
                        b.shove(&r.a, mul(n, far / w));
                        b.shove(&r.b, mul(n, -far / w));
                        pull = far / w;
                    }
                }
                if !turns {
                    let mut e = spun(b.q(&r.b), back(spun(b.q(&r.a), s.turn)));
                    if e[3] < 0.0 {
                        e = e.map(|v| -v);
                    }
                    Mover::even(b, r, [2.0 * e[0], 2.0 * e[1], 2.0 * e[2]], 0.0, f64::MAX);
                }
                s.angle = along;
            }
        }
        if let Law::Hinge { min, max, .. } = r.law {
            if !b.flat {
                let (x, y) = (rot(b.q(&r.a), s.aa), rot(b.q(&r.b), s.ab));
                Mover::even(b, r, cross(x, y), 0.0, f64::MAX);
            }
            let now = Mover::turned(r, s, b);
            s.angle = now;
            let past = if now > max { now - max } else if now < min { now - min } else { 0.0 };
            if past != 0.0 {
                let axis = rot(b.q(&r.a), s.aa);
                Mover::even(b, r, mul(axis, past), 0.0, f64::MAX);
            }
        }
        if let Some(m) = r.motor.as_ref().filter(|m| t >= m.from && t < m.until) {
            let hinge = matches!(r.law, Law::Hinge { .. });
            let now = if hinge { Mover::turned(r, s, b) } else { dot(sub(b.place(&r.b), b.place(&r.a)), rot(b.q(&r.a), s.aa)) };
            let axis = rot(b.q(&r.a), s.aa);
            let quick = m.speed.unwrap_or(f64::MAX);
            let gone = now - s.last;
            let off = match m.to.get(((t * RATE) as usize).min(m.to.len().wrapping_sub(1))) {
                Some(to) => {
                    let want = (to - s.last).clamp(-(quick.abs() * h).min(1e18), (quick.abs() * h).min(1e18));
                    gone - want
                }
                None => gone - quick * h,
            };
            let most = m.force * h * h;
            if hinge {
                Mover::even(b, r, mul(axis, off), m.soft / (h * h), most);
            } else {
                let w = b.weigh(&r.a, axis) + b.weigh(&r.b, axis) + m.soft / (h * h);
                if w > 0.0 {
                    let p = (off / w).clamp(-most, most);
                    b.shove(&r.a, mul(axis, p));
                    b.shove(&r.b, mul(axis, -p));
                }
            }
        }
        s.pull = s.pull.max(pull / (h * h));
    }

    fn turned(r: &Rule, s: &Set, b: &Bodies) -> f64 {
        let (qa, qb) = (b.q(&r.a), b.q(&r.b));
        let (axis, x, y) = (rot(qa, s.aa), rot(qa, s.ra), rot(qb, s.rb));
        let now = atan2(dot(cross(x, y), axis), dot(x, y));
        let round = std::f64::consts::TAU;
        now + ((s.angle - now) / round).round() * round
    }

    fn even(b: &mut Bodies, r: &Rule, by: V, soft: f64, most: f64) {
        let far = len(by);
        if far < 1e-13 {
            return;
        }
        let n = mul(by, 1.0 / far);
        let w = b.eases(&r.a, n) + b.eases(&r.b, n) + soft;
        if w > 0.0 {
            let p = (far / w).min(most);
            b.twist(&r.a, mul(n, p));
            b.twist(&r.b, mul(n, -p));
        }
    }

    fn damp(r: &Rule, s: &Set, b: &mut Bodies, h: f64) {
        let k = 1.0 - 1.0 / (1.0 + r.damp * h);
        let ((va, wa), (vb, wb)) = (b.quick(&r.a), b.quick(&r.b));
        if let Law::Hinge { .. } | Law::Pin = r.law {
            let d = sub(wb, wa);
            let d = if let Law::Hinge { .. } = r.law { let axis = rot(b.q(&r.a), s.aa); mul(axis, dot(axis, d)) } else { d };
            let far = len(d);
            if far > 1e-12 {
                let n = mul(d, 1.0 / far);
                let w = b.eases(&r.a, n) + b.eases(&r.b, n);
                if w > 0.0 {
                    let p = mul(n, far * k / w);
                    b.kick(&r.a, [0.0; 3], p);
                    b.kick(&r.b, [0.0; 3], mul(p, -1.0));
                }
            }
        } else {
            let n = if let Law::Slide { .. } = r.law { rot(b.q(&r.a), s.aa) } else { unit(sub(b.place(&r.b), b.place(&r.a))) };
            let w = b.weigh(&r.a, n) + b.weigh(&r.b, n);
            if w > 0.0 {
                let p = mul(n, dot(sub(vb, va), n) * k / w);
                b.kick(&r.a, p, [0.0; 3]);
                b.kick(&r.b, mul(p, -1.0), [0.0; 3]);
            }
        }
    }

    fn back(r: &Rule, s: &mut Set, b: &mut Bodies, h: f64, gravity: f64) {
        let (Some((swings, calm)), Some(it)) = (r.back, b.free(&r.b)) else { return };
        let (fade, round) = (3.0 / calm, std::f64::consts::TAU * swings);
        let stay = exp(-2.0 * fade * h);
        let pull = (2.0 * exp(-fade * h) * sin_cos(round * h).1 - 1.0 - stay) / h;
        let mut e = spun(b.q(&r.b), back(spun(b.q(&r.a), s.turn)));
        if e[3] < 0.0 {
            e = e.map(|v| -v);
        }
        let far = len([e[0], e[1], e[2]]);
        let e = mul([e[0], e[1], e[2]], if far > 1e-9 { 2.0 * atan2(far, e[3]) / far } else { 2.0 });
        if let Law::Pin = r.law {
            s.angle = len(e);
        }
        let quick = sub(b.quick(&r.b).1, b.quick(&r.a).1);
        let axis = rot(b.q(&r.a), s.aa);
        let own = |v: V| match r.law {
            Law::Hinge { .. } => mul(axis, dot(axis, v)),
            _ => v,
        };
        let weighs = |v: V| if b.flat { [0.0, 0.0, v[2] / b.ii[it][2][2]] } else { times(&inverse(&b.ii[it]), v) };
        let mass = 1.0 / b.im[it];
        let arm = mul(b.arm(&r.b), -1.0);
        let whole = |v: V| add(weighs(v), mul(cross(arm, cross(v, arm)), mass));
        let load = |arm: V| cross(arm, [0.0, gravity * mass * h, 0.0]);
        let turn = own(add(sub(mul(quick, stay), quick), mul(e, pull)));
        let hold = own(load(arm));
        let size = |v: V| { let l = len(v); if l > 1e-12 { dot(v, whole(v)) / (l * l) } else { 1.0 } };
        let hold = match r.law {
            Law::Hinge { .. } => mul(hold, 1.0 / size(axis)),
            _ if b.flat => mul(hold, 1.0 / size([0.0, 0.0, 1.0])),
            _ => times(&inverse(&[whole([1.0, 0.0, 0.0]), whole([0.0, 1.0, 0.0]), whole([0.0, 0.0, 1.0])]), hold),
        };
        let turn = add(turn, hold);
        let l = len(turn);
        if l < 1e-13 {
            return;
        }
        let share = 1.0 / (1.0 + size(turn) * b.eases(&r.a, mul(turn, 1.0 / l)));
        let turn = mul(turn, share);
        let push = mul(cross(turn, arm), mass);
        let spin = weighs(turn);
        b.all[it].v = add(b.all[it].v, mul(push, 1.0 / mass));
        b.all[it].w = add(b.all[it].w, turn);
        b.kick(&r.a, mul(push, -1.0), mul(spin, -1.0));
    }

    pub fn parted(&self, all: &[Body]) -> bool {
        let place = |h: &Hold| match h { Hold::World(p) => *p, Hold::Body(b, p) => add(all[*b].at, rot(all[*b].q, *p)) };
        let driven = |h: &Hold| matches!(h, Hold::Body(b, _) if all[*b].drive.is_some());
        self.r.rules.iter().any(|r| matches!(r.law, Law::Pin | Law::Hinge { .. }) && r.soft == 0.0 && (driven(&r.a) || driven(&r.b)) && len(sub(place(&r.a), place(&r.b))) > 1e-5)
    }

    pub fn join(&mut self, all: &mut [Body], im: &[f64], ii: &[M], on: &[bool], flat: bool) {
        let was = all.iter().map(|b| (b.at, b.q)).collect();
        let mut b = Bodies { was, all, im, ii, on, flat, leads: usize::MAX };
        for (r, s) in self.r.rules.iter().zip(&mut self.set) {
            Mover::rule(r, s, &mut b, H, -1.0);
            s.pull = 0.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn part(&mut self, all: &mut [Body], im: &[f64], ii: &[M], on: &[bool], there: &[bool], planes: &[Plane], gravity: f64, t: f64, part: usize, flat: bool) {
        let h = H / self.small as f64;
        let was = all.iter().map(|b| (b.at, b.q)).collect();
        let mut b = Bodies { was, all, im, ii, on, flat, leads: usize::MAX };
        let moving: Vec<usize> = (0..self.joined.len()).filter(|i| self.busy[*i] && on[*i]).collect();
        let mut old = vec![([0.0; 3], [0.0; 4]); moving.len()];
        for small in 0..self.small {
            let now = t + part as f64 * H + small as f64 * h;
            for (o, i) in old.iter_mut().zip(&moving) {
                let x = &mut b.all[*i];
                *o = (x.at, x.q);
                b.was[*i] = *o;
                x.at = add(x.at, mul(x.v, h));
                let w = x.w;
                b.turn(*i, mul(w, h));
            }
            for k in 0..self.r.rules.len() {
                let (r, s) = (&self.r.rules[k], &mut self.set[k]);
                if let (Law::Hinge { .. } | Law::Slide { .. }, true) = (&r.law, r.motor.is_some()) {
                    s.last = s.angle;
                }
                let lives = |x: &Hold| if let Hold::Body(b, _) = x { there[*b] } else { true };
                if !s.broken && now >= r.from && now < r.until && lives(&r.a) && lives(&r.b) && (b.free(&r.a).is_some() || b.free(&r.b).is_some()) {
                    b.leads = self.leads[k];
                    Mover::rule(r, s, &mut b, h, now);
                    b.leads = usize::MAX;
                }
            }
            for k in 0..self.r.nets.len() {
                if self.r.nets[k].free.is_some_and(|f| now + 1e-9 < f) {
                    self.wait(k, &mut b, h);
                } else if !self.live[k].asleep {
                    self.net(k, &mut b, planes, gravity, h, part as f64 / 4.0, t, 0.0, small == 0 && part.is_multiple_of(2));
                }
            }
            for (o, i) in old.iter().zip(&moving) {
                let x = &mut b.all[*i];
                x.v = mul(sub(x.at, o.0), 1.0 / h);
                let mut d = spun(x.q, back(o.1));
                if d[3] < 0.0 {
                    d = d.map(|v| -v);
                }
                x.w = [2.0 * d[0] / h, 2.0 * d[1] / h, 2.0 * d[2] / h];
            }
            for k in 0..self.r.rules.len() {
                let (r, s) = (&self.r.rules[k], &mut self.set[k]);
                if r.damp > 0.0 && !s.broken && now >= r.from && now < r.until {
                    Mover::damp(r, s, &mut b, h);
                }
                if r.back.is_some() && !s.broken && now >= r.from && now < r.until && b.free(&r.b).is_some_and(|i| there[i]) {
                    b.leads = self.leads[k];
                    Mover::back(r, s, &mut b, h, gravity);
                    b.leads = usize::MAX;
                }
            }
        }
    }

    pub fn begin(&mut self, step: usize, all: &[Body], planes: &[Plane], there: &[bool], on: &[bool], gravity: f64) {
        let t = step as f64 * DT;
        let real = all.len() - planes.len();
        self.busy.copy_from_slice(&self.joined);
        for k in 0..self.live.len() {
            if step.is_multiple_of((RATE / SHOWN) as usize) {
                let x = self.live[k].x.iter().map(|p| p.map(|v| v as f32)).collect();
                self.live[k].out.frames.push(x);
            }
            let stirs = |b: usize| len(all[b].v) + len(all[b].w) * all[b].size > 0.02;
            if self.live[k].asleep {
                let l = &self.live[k];
                let (lo, hi) = l.x.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
                let hit = (0..real).any(|b| there[b] && stirs(b) && {
                    let r = all[b].parts.iter().map(|p| { let (a, z) = p.reach(); len(a).max(len(z)) }).fold(0.0, f64::max) + 0.05 + len(all[b].v) * DT;
                    (0..3).all(|i| all[b].at[i] + r > lo[i] && all[b].at[i] - r < hi[i])
                });
                let drawn = self.r.nets[k].ties.iter().any(|t| matches!(t.to, Hold::Body(b, _) if stirs(b)));
                if !hit && !drawn {
                    continue;
                }
                (self.live[k].asleep, self.live[k].quiet) = (false, 0.0);
            }
            if self.r.nets[k].free.is_none_or(|f| t + DT >= f) || self.live[k].through.is_empty() || (0..real).any(|b| there[b] && on[b] && !all[b].fixed) {
                self.look(k, all, there, gravity, t);
                if self.live[k].through.is_empty() {
                    let (n, l) = (&self.r.nets[k], &mut self.live[k]);
                    l.through = vec![false; all.len()];
                    for c in &l.near {
                        let b = &all[c.body as usize];
                        l.through[c.body as usize] |= into(&b.parts[c.part as usize], rot(back(b.q), sub(l.x[c.who as usize], b.at)), n.thick).is_some();
                    }
                }
                for c in &self.live[k].near {
                    if on[c.body as usize] {
                        self.busy[c.body as usize] = true;
                    }
                }
            }
        }
    }

    pub fn end(&mut self, step: usize) {
        let t = (step + 1) as f64 * DT;
        for (k, l) in self.live.iter_mut().enumerate() {
            let n = &self.r.nets[k];
            if l.asleep || n.free.is_some_and(|f| t < f) {
                continue;
            }
            let quick = (l.v.iter().map(|v| dot(*v, *v)).sum::<f64>() / l.v.len() as f64).sqrt();
            let still = quick < 0.03 + 0.02 * l.tall.min(1.0) && n.wind == [0.0; 3] && n.ties.iter().all(|t| t.way.len() < 2);
            l.quiet = if still { l.quiet + DT } else { 0.0 };
            if l.quiet > 0.4 {
                l.asleep = true;
                l.v.fill([0.0; 3]);
            }
        }
        for (k, s) in self.set.iter_mut().enumerate() {
            let r = &self.r.rules[k];
            if !s.broken && r.tears > 0.0 && s.pull > r.tears {
                s.broken = true;
                self.told.broke.push((t, k));
            }
            s.pull = 0.0;
            if r.back.is_some() || matches!(r.law, Law::Hinge { .. } | Law::Slide { .. }) {
                self.told.angles[k].push(s.angle as f32);
            }
        }
    }

    pub fn restless(&self, i: usize, t: f64) -> bool {
        let on = |h: &Hold| matches!(h, Hold::Body(b, _) if *b == i);
        self.r.rules.iter().any(|r| (on(&r.a) || on(&r.b)) && (r.motor.as_ref().is_some_and(|m| m.until > t && (m.to.len() > 1 || m.from > t || m.speed.is_some())) || r.until > t && r.until < 1e8 || r.from > t))
            || self.live.iter().zip(&self.r.nets).any(|(l, n)| !l.asleep && (n.ties.iter().any(|t| on(&t.to)) || l.near.iter().any(|c| c.body as usize == i)))
    }

    pub fn done(mut self) -> Told {
        for (l, n) in self.live.into_iter().zip(&self.r.nets) {
            let mut s = l.out;
            let far = |i: usize| s.frames[i].iter().zip(&s.frames[s.frames.len() - 1]).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max)).fold(0.0, f32::max);
            s.still = if l.asleep || s.frames.len() > 1 && far(s.frames.len() - 2) < 5e-4 { (0..s.frames.len()).rev().find(|i| far(*i) > 0.004).map_or(Some(0.0), |i| Some((i + 1) as f64 / SHOWN)) } else { None };
            s.over = n.links.iter().filter(|c| c.give == 0.0).map(|c| len(sub(l.x[c.b as usize], l.x[c.a as usize])) / c.long - 1.0).fold(0.0, f64::max);
            self.told.nets.push(s);
        }
        self.told
    }
}
