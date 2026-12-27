use super::{Lit, Mat, Mesh, Prop, SKINS, Skin, Surface, Thing, V3, World, add, colour, cross, dot, mul, noise, norm, sub, turned};
use std::sync::OnceLock;

const WHOLE: f32 = 0.3;

#[derive(Clone, Copy)]
enum Way {
    To(V3),
    From(V3),
}

#[derive(Clone, Copy)]
struct Front {
    way: Way,
    ragged: f32,
    band: f32,
}

pub struct Coat {
    said: String,
    who: Vec<usize>,
    twin: Vec<usize>,
    edge: Vec<usize>,
    home: Option<usize>,
    at: f64,
    over: f64,
    front: Front,
    span: OnceLock<[f32; 3]>,
}

const HANDED: f64 = 1.0;

pub struct Morph {
    said: String,
    a: Vec<usize>,
    b: Vec<usize>,
    veil: [Vec<usize>; 2],
    clear: bool,
    home: [Option<usize>; 2],
    at: f64,
    over: f64,
    made: [OnceLock<Option<Blend>>; 2],
}

pub struct Change<'a> {
    pub at: f64,
    pub end: f64,
    pub said: &'a str,
    pub who: [&'a [usize]; 2],
    pub coat: bool,
}

struct Side {
    lits: Vec<Lit>,
    far: Vec<f32>,
    near: Vec<u32>,
    mid: V3,
    ends: (V3, V3),
}

#[derive(Clone, Copy, PartialEq)]
enum Round {
    Ball,
    About(usize),
    No,
}

struct Blend {
    round: [Round; 2],
    snap: Turn,
    other: [Vec<Lit>; 2],
    lo: V3,
    cell: f32,
    n: [usize; 3],
    sides: [Side; 2],
    size: f32,
}

type Turn = [V3; 3];

fn by(m: &Turn, p: V3) -> V3 {
    add(add(mul(m[0], p[0]), mul(m[1], p[1])), mul(m[2], p[2]))
}

fn back(m: &Turn, p: V3) -> V3 {
    m.map(|c| dot(c, p))
}

fn mix(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn between(a: &Turn, b: &Turn, k: f32) -> Turn {
    let q = b.map(|c| back(a, c));
    let turn = ((q[0][0] + q[1][1] + q[2][2] - 1.0) / 2.0).clamp(-1.0, 1.0).acos();
    if turn < 1e-3 {
        return *b;
    }
    let mut axis = [q[1][2] - q[2][1], q[2][0] - q[0][2], q[0][1] - q[1][0]];
    if dot(axis, axis) < 1e-5 {
        let i = (0..3).max_by(|x, y| q[*x][*x].total_cmp(&q[*y][*y])).unwrap_or(1);
        axis = q[i];
        axis[i] += 1.0;
    }
    let axis = norm(axis);
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| by(a, super::carry::about(e, axis, turn * k)))
}

fn lean(r: &Turn, d: V3) -> Turn {
    let i = (0..3).max_by(|a, b| dot(r[*a], d).abs().total_cmp(&dot(r[*b], d).abs())).unwrap_or(1);
    let from = if dot(r[i], d) < 0.0 { mul(r[i], -1.0) } else { r[i] };
    let axis = cross(from, d);
    let long = dot(axis, axis).sqrt();
    if long < 1e-4 { *r } else { r.map(|v| super::carry::about(v, mul(axis, 1.0 / long), long.atan2(dot(from, d)))) }
}

fn snapped(a: &Turn, b: &Turn) -> Turn {
    let mut best = (f32::MIN, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    for x in 0..6 {
        for y in (0..6).filter(|y| y / 2 != x / 2) {
            let axis = |k: usize| -> V3 { std::array::from_fn(|i| if i == k / 2 { 1.0 - 2.0 * (k % 2) as f32 } else { 0.0 }) };
            let s = [axis(x), axis(y), cross(axis(x), axis(y))];
            let near = (0..3).map(|i| dot(by(a, s[i]), b[i])).sum::<f32>() + if y == 2 { 0.05 } else { 0.0 };
            if near > best.0 {
                best = (near, s);
            }
        }
    }
    best.1
}

fn round(lits: &[Lit], r: &Turn) -> Round {
    let all: Vec<V3> = lits.iter().flat_map(|l| l.p).map(|p| back(r, p)).collect();
    let (a, b) = box_of(all.iter().copied());
    let mid = mul(add(a, b), 0.5);
    let size = (0..3).map(|i| b[i] - a[i]).fold(0.0, f32::max);
    let same = |c: usize| {
        [-0.8f32, 0.0, 0.8].iter().all(|e| {
            let far = (0..16).map(|k| {
                let (s, o) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                let mut d = [0.0; 3];
                (d[c], d[(c + 1) % 3], d[(c + 2) % 3]) = (e.sin(), s * e.cos(), o * e.cos());
                all.iter().map(|p| dot(sub(*p, mid), d)).fold(f32::MIN, f32::max)
            });
            let (lo, hi) = far.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            hi - lo < size * 0.025
        })
    };
    match [1, 0, 2].map(same) {
        [true, true, true] => Round::Ball,
        [true, ..] => Round::About(1),
        [_, true, _] => Round::About(0),
        [_, _, true] => Round::About(2),
        _ => Round::No,
    }
}

fn frames(round: [Round; 2], snap: &Turn, a: Turn, b: Turn) -> [Turn; 2] {
    match round {
        [Round::Ball, _] => [b, b],
        [_, Round::Ball] => [a, a],
        [Round::About(c), _] => [lean(&b, a[c]), b],
        [_, Round::About(c)] => [a, lean(&a, b[c])],
        _ => [snap.map(|v| by(&a, v)), b],
    }
}

fn split(l: Lit, long: f32, out: &mut Vec<Lit>) {
    let far = |i: usize| { let d = sub(l.p[i], l.p[(i + 1) % 3]); dot(d, d) };
    let i = (0..3).max_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(0);
    if far(i) <= long * long {
        return out.push(l);
    }
    let j = (i + 1) % 3;
    let half = |v: &[V3; 3]| mul(add(v[i], v[j]), 0.5);
    let (p, rest, n, uv) = (half(&l.p), half(&l.rest), half(&l.n), [0, 1].map(|c| (l.uv[i][c] + l.uv[j][c]) * 0.5));
    for k in [i, j] {
        let mut one = l;
        (one.p[k], one.rest[k], one.n[k], one.uv[k]) = (p, rest, n, uv);
        split(one, long, out);
    }
}

fn nearest(p: V3, t: &[V3; 3]) -> [f32; 3] {
    let (ab, ac, ap) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = sub(p, t[1]);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3).max(1e-12);
        return [1.0 - v, v, 0.0];
    }
    let cp = sub(p, t[2]);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6).max(1e-12);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6)).max(1e-12);
        return [0.0, 1.0 - w, w];
    }
    let sum = (va + vb + vc).max(1e-12);
    [va / sum, vb / sum, vc / sum]
}

fn on(t: &[V3; 3], k: [f32; 3]) -> V3 {
    add(add(mul(t[0], k[0]), mul(t[1], k[1])), mul(t[2], k[2]))
}

fn box_of(all: impl Iterator<Item = V3>) -> (V3, V3) {
    all.fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (std::array::from_fn(|i| a[i].min(p[i])), std::array::from_fn(|i| b[i].max(p[i]))))
}

impl Front {
    fn at(&self, p: V3, size: f32) -> f32 {
        let plain = match self.way {
            Way::To(d) => dot(p, d),
            Way::From(c) => dot(sub(p, c), sub(p, c)).sqrt(),
        };
        if self.ragged <= 0.0 {
            return plain;
        }
        let q = mul(p, 7.0 / size.max(1e-4));
        plain + self.ragged * size * (0.1 * noise(q) + 0.045 * noise(mul(q, 2.7)))
    }

    fn slack(&self, size: f32) -> f32 {
        self.ragged * size * 0.15
    }

    fn level(&self, k: f32, lo: f32, hi: f32, size: f32) -> f32 {
        let s = self.slack(size) + 1e-4 * size;
        let k = k * k * (3.0 - 2.0 * k);
        (lo - s) + (hi - lo + 2.0 * s + self.band * size) * k
    }
}

fn halves(l: &Lit, v: &[V3; 3]) -> [(Lit, [V3; 3]); 4] {
    let m = [(0, 1), (1, 2), (2, 0)];
    let half = |x: &[V3; 3]| m.map(|(a, b)| mul(add(x[a], x[b]), 0.5));
    let (p, r, n, w) = (half(&l.p), half(&l.rest), half(&l.n), half(v));
    let uv = m.map(|(a, b)| [0, 1].map(|c| (l.uv[a][c] + l.uv[b][c]) * 0.5));
    let cut = |at: [(bool, usize); 3]| {
        let of = |x: &[V3; 3], y: &[V3; 3]| at.map(|(old, i)| if old { x[i] } else { y[i] });
        (Lit { p: of(&l.p, &p), rest: of(&l.rest, &r), n: of(&l.n, &n), uv: at.map(|(old, i)| if old { l.uv[i] } else { uv[i] }), who: l.who, mat: l.mat }, of(v, &w))
    };
    [cut([(true, 0), (false, 0), (false, 2)]), cut([(false, 0), (true, 1), (false, 1)]), cut([(false, 2), (false, 1), (true, 2)]), cut([(false, 0), (false, 1), (false, 2)])]
}

fn clip(l: &Lit, f: [f32; 3], out: &mut [Vec<Lit>; 2]) {
    let under = f.map(|v| v < 0.0);
    let count = under.iter().filter(|u| **u).count();
    let same = |who: &Lit| Lit { p: who.p, rest: who.rest, n: who.n, uv: who.uv, who: who.who, mat: who.mat };
    if count == 0 || count == 3 {
        out[(count == 0) as usize].push(same(l));
        return;
    }
    let one = (0..3).find(|i| under[*i] == (count == 1)).unwrap_or(0);
    let (b, c) = ((one + 1) % 3, (one + 2) % 3);
    let cut = |j: usize| (f[one] / (f[one] - f[j])).clamp(0.0, 1.0);
    let (kb, kc) = (cut(b), cut(c));
    let get = |i: usize, j: usize, k: f32| (mix(l.p[i], l.p[j], k), mix(l.rest[i], l.rest[j], k), mix(l.n[i], l.n[j], k), [0, 1].map(|x| l.uv[i][x] + (l.uv[j][x] - l.uv[i][x]) * k));
    let (o, pb, pc, qb, qc) = (get(one, one, 0.0), get(one, b, kb), get(one, c, kc), get(b, b, 0.0), get(c, c, 0.0));
    let made = |t: [(V3, V3, V3, [f32; 2]); 3]| Lit { p: t.map(|x| x.0), rest: t.map(|x| x.1), n: t.map(|x| x.2), uv: t.map(|x| x.3), who: l.who, mat: l.mat };
    let tip = (count == 2) as usize;
    out[tip].push(made([o, pb, pc]));
    out[1 - tip].push(made([pb, qb, qc]));
    out[1 - tip].push(made([pb, qc, pc]));
}

fn part(front: &Front, l: &Lit, v: [V3; 3], level: f32, size: f32, depth: u8, out: &mut [Vec<Lit>; 2]) {
    let f = v.map(|p| front.at(p, size) - level);
    let long = (0..3).map(|i| { let d = sub(v[i], v[(i + 1) % 3]); dot(d, d) }).fold(0.0, f32::max).sqrt();
    let reach = long + 2.0 * front.slack(size);
    let clear = f.iter().all(|x| *x > reach) || f.iter().all(|x| *x < -reach);
    let straight = matches!(front.way, Way::To(_)) && front.ragged <= 0.0;
    if clear || straight || depth == 0 || long < size * 0.022 {
        return clip(l, f, out);
    }
    for (l, v) in halves(l, &v) {
        part(front, &l, v, level, size, depth - 1, out);
    }
}

impl Side {
    fn new(lits: Vec<Lit>, mid: V3, ends: (V3, V3), lo: V3, cell: f32, n: [usize; 3]) -> Side {
        let total = n[0] * n[1] * n[2];
        let id = |x: usize, y: usize, z: usize| x + n[0] * (y + n[1] * z);
        let node = |i: usize| [lo[0] + (i % n[0]) as f32 * cell, lo[1] + (i / n[0] % n[1]) as f32 * cell, lo[2] + (i / n[0] / n[1]) as f32 * cell];
        let (mut far, mut near) = (vec![f32::MAX; total], vec![u32::MAX; total]);
        let gap = |i: usize, t: usize| {
            let p = node(i);
            let d = sub(p, on(&lits[t].p, nearest(p, &lits[t].p)));
            dot(d, d)
        };
        for (t, l) in lits.iter().enumerate() {
            let (a, b) = box_of(l.p.into_iter());
            let from: [usize; 3] = std::array::from_fn(|i| (((a[i] - lo[i]) / cell).floor() - 1.0).max(0.0) as usize);
            let to: [usize; 3] = std::array::from_fn(|i| ((((b[i] - lo[i]) / cell).ceil() + 1.0).max(0.0) as usize).min(n[i] - 1));
            for z in from[2]..=to[2] {
                for y in from[1]..=to[1] {
                    for x in from[0]..=to[0] {
                        let i = id(x, y, z);
                        let d = gap(i, t);
                        if d < far[i] {
                            (far[i], near[i]) = (d, t as u32);
                        }
                    }
                }
            }
        }
        let sweep = |far: &mut Vec<f32>, near: &mut Vec<u32>, may: &dyn Fn(usize) -> bool| {
            for turn in 0..8 {
                let run = |c: usize, up: bool| -> Vec<usize> { if up { (0..n[c]).collect() } else { (0..n[c]).rev().collect() } };
                let up = [turn & 1 == 0, turn & 2 == 0, turn & 4 == 0];
                let (xs, ys, zs) = (run(0, up[0]), run(1, up[1]), run(2, up[2]));
                for &z in &zs {
                    for &y in &ys {
                        for &x in &xs {
                            let i = id(x, y, z);
                            if !may(i) {
                                continue;
                            }
                            let mut last = near[i];
                            for (c, v) in [x, y, z].into_iter().enumerate() {
                                if up[c] && v == 0 || !up[c] && v + 1 == n[c] {
                                    continue;
                                }
                                let step = [1, n[0], n[0] * n[1]][c];
                                let t = near[if up[c] { i - step } else { i + step }];
                                if t == u32::MAX || t == near[i] || t == last {
                                    continue;
                                }
                                last = t;
                                let d = gap(i, t as usize);
                                if d < far[i] {
                                    (far[i], near[i]) = (d, t);
                                }
                            }
                        }
                    }
                }
            }
        };
        sweep(&mut far, &mut near, &|_| true);
        let mut names: Vec<usize> = lits.iter().map(|l| l.who).collect();
        names.sort_unstable();
        names.dedup();
        let mut inside = vec![false; total];
        let mut walls = vec![0u8; total];
        for who in names {
            let mut votes = vec![0u8; total];
            for c in 0..3 {
                let (u, v) = ((c + 1) % 3, (c + 2) % 3);
                let step = [1, n[0], n[0] * n[1]];
                let mut hits: Vec<Vec<(f32, i32)>> = vec![vec![]; n[u] * n[v]];
                for l in lits.iter().filter(|l| l.who == who) {
                    let (a, b) = box_of(l.p.into_iter());
                    let at = |x: f32, i: usize| (x - lo[i]) / cell - 0.0137;
                    let (u0, u1) = (at(a[u], u).ceil().max(0.0) as usize, at(b[u], u).floor());
                    let (v0, v1) = (at(a[v], v).ceil().max(0.0) as usize, at(b[v], v).floor());
                    if u1 < 0.0 || v1 < 0.0 {
                        continue;
                    }
                    let q = l.p.map(|p| [at(p[u], u), at(p[v], v)]);
                    let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
                    if area.abs() < 1e-9 {
                        continue;
                    }
                    let face = add(l.n[0], add(l.n[1], l.n[2]));
                    let geo = cross(sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
                    let sign = if dot(geo, face) * geo[c] > 0.0 { -1 } else { 1 };
                    for i in u0..=(u1 as usize).min(n[u] - 1) {
                        for j in v0..=(v1 as usize).min(n[v] - 1) {
                            let e = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (j as f32 - a[1]) - (b[1] - a[1]) * (i as f32 - a[0])) / area;
                            let k = [e(q[1], q[2]), e(q[2], q[0]), e(q[0], q[1])];
                            if k.iter().all(|x| *x >= 0.0) {
                                hits[i + n[u] * j].push(((0..3).map(|m| l.p[m][c] * k[m]).sum(), sign));
                            }
                        }
                    }
                }
                for (h, line) in hits.iter_mut().enumerate().filter(|(_, l)| !l.is_empty()) {
                    line.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let base = h % n[u] * step[u] + h / n[u] * step[v];
                    let (mut k, mut deep) = (0, 0);
                    for m in 0..n[c] {
                        let x = lo[c] + m as f32 * cell;
                        while k < line.len() && line[k].0 <= x {
                            deep += line[k].1;
                            k += 1;
                        }
                        votes[base + m * step[c]] += (deep > 0) as u8;
                        walls[base + m * step[c]] |= ((line[0].0 <= x) as u8 | ((line[line.len() - 1].0 > x) as u8) << 1) << (2 * c);
                    }
                }
            }
            let own = |i: usize| near[i] != u32::MAX && lits[near[i] as usize].who == who && far[i] < cell * cell * 1.5;
            let (all, deep) = (0..total).filter(|i| own(*i)).fold((0, 0), |(a, b), i| (a + 1, b + (votes[i] >= 2) as usize));
            if deep * 8 >= all {
                (0..total).filter(|i| votes[*i] >= 2).for_each(|i| inside[i] = true);
            }
            if deep * 5 < all {
                let thin: Vec<usize> = (0..total).filter(|i| own(*i) && !inside[*i] && walls[*i].count_ones() < 5).collect();
                thin.into_iter().for_each(|i| far[i] = -far[i]);
            }
        }
        let full: Vec<bool> = (0..total).map(|i| inside[i] || walls[i].count_ones() >= 5).collect();
        (0..total).filter(|i| full[*i]).for_each(|i| (far[i], near[i]) = (f32::MAX, u32::MAX));
        sweep(&mut far, &mut near, &|i| full[i]);
        for i in 0..total {
            far[i] = if far[i] < 0.0 { (-far[i]).sqrt() - 0.6 * cell } else if full[i] { -far[i].sqrt() } else { far[i].sqrt() };
        }
        for _ in 0..2 {
            for s in [1, n[0], n[0] * n[1]] {
                let was = far.clone();
                for i in s..total - s {
                    far[i] = was[i] * 0.5 + (was[i - s] + was[i + s]) * 0.25;
                }
            }
        }
        Side { lits, far, near, mid, ends }
    }

    fn hit(&self, p: V3, ids: &[usize; 8]) -> (usize, [f32; 3]) {
        let mut best = (0, [1.0, 0.0, 0.0], f32::MAX);
        let mut seen = [u32::MAX; 8];
        for (k, i) in ids.iter().enumerate() {
            let t = self.near[*i];
            if t == u32::MAX || seen[..k].contains(&t) {
                continue;
            }
            seen[k] = t;
            let w = nearest(p, &self.lits[t as usize].p);
            let d = sub(p, on(&self.lits[t as usize].p, w));
            if dot(d, d) < best.2 {
                best = (t as usize, w, dot(d, d));
            }
        }
        (best.0, best.1)
    }
}

struct Spot {
    p: V3,
    n: V3,
    hit: [(usize, [f32; 3]); 2],
}

impl Blend {
    fn new(mut all: [Vec<Lit>; 2], turns: [Turn; 2], round: [Round; 2], snap: Turn, fine: usize) -> Option<Blend> {
        let mut mids = [[0.0; 3]; 2];
        let mut boxes = [([0.0; 3], [0.0; 3]); 2];
        for (k, lits) in all.iter_mut().enumerate() {
            lits.retain(|l| {
                let g = cross(sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
                dot(g, g) > 1e-18
            });
            if lits.is_empty() {
                return None;
            }
            lits.iter_mut().for_each(|l| (l.p, l.n) = (l.p.map(|p| back(&turns[k], p)), l.n.map(|n| back(&turns[k], n))));
            let (a, b) = box_of(lits.iter().flat_map(|l| l.p));
            let mid = mul(add(a, b), 0.5);
            lits.iter_mut().for_each(|l| l.p = l.p.map(|p| sub(p, mid)));
            mids[k] = by(&turns[k], mid);
        }
        let spans = [0, 1].map(|k| { let (a, b) = box_of(all[k].iter().flat_map(|l| l.p)); sub(b, a) });
        let most = spans.iter().flatten().copied().fold(1e-3, f32::max);
        for k in 0..2 {
            let fit: V3 = std::array::from_fn(|i| (spans[0][i].max(spans[1][i]) / spans[k][i].max(most * 0.02)).clamp(1.0, 12.0));
            for l in &mut all[k] {
                l.p = l.p.map(|p| std::array::from_fn(|i| p[i] * fit[i]));
                l.n = l.n.map(|n| norm(std::array::from_fn(|i| n[i] / fit[i])));
            }
            boxes[k] = (mul(spans[k], -0.5), mul(spans[k], 0.5));
        }
        let (a, b) = box_of(all.iter().flatten().flat_map(|l| l.p));
        let size = (0..3).map(|i| b[i] - a[i]).fold(0.0, f32::max).max(1e-3);
        let cell = size / fine as f32;
        let lo = a.map(|v| v - cell * 2.3);
        let n = std::array::from_fn(|i| ((b[i] - a[i]) / cell).ceil() as usize + 6);
        let [x, y] = all.map(|v| {
            let mut out = Vec::with_capacity(v.len() * 2);
            v.into_iter().for_each(|l| split(l, cell * 2.2, &mut out));
            out
        });
        let (x, y) = std::thread::scope(|s| {
            let x = s.spawn(|| Side::new(x, mids[0], boxes[0], lo, cell, n));
            let y = Side::new(y, mids[1], boxes[1], lo, cell, n);
            (x.join().ok(), y)
        });
        let mut made = Blend { round, snap, other: [vec![], vec![]], lo, cell, n, sides: [x?, y], size };
        made.other = [0, 1].map(|side| {
            made.sides[side].lits.iter().map(|l| {
                let spots = [0, 1, 2].map(|c| {
                    let q: [usize; 3] = std::array::from_fn(|i| ((l.p[c][i] - lo[i]) / cell).clamp(0.0, n[i] as f32 - 1.001) as usize);
                    let ids = std::array::from_fn(|m| q[0] + (m & 1) + (q[1] + (m >> 1 & 1)) * n[0] + (q[2] + (m >> 2)) * n[0] * n[1]);
                    Spot { p: l.p[c], n: l.n[c], hit: [made.sides[1 - side].hit(l.p[c], &ids); 2] }
                });
                made.dress(&spots, [0, 1, 2], 1 - side)
            }).collect()
        });
        Some(made)
    }

    fn pieces(&self, f: &[f32], under: f32) -> (usize, Vec<usize>) {
        let step = [1, self.n[0], self.n[0] * self.n[1]];
        let mut left: Vec<bool> = f.iter().map(|v| *v < under).collect();
        let all = left.iter().filter(|v| **v).count();
        let (mut count, mut crumbs) = (0, vec![]);
        for i in 0..left.len() {
            if !left[i] {
                continue;
            }
            left[i] = false;
            let (mut todo, mut size) = (vec![i], vec![]);
            while let Some(i) = todo.pop() {
                size.push(i);
                for n in step.iter().flat_map(|s| [i.wrapping_sub(*s), i + s]) {
                    if left.get(n) == Some(&true) {
                        left[n] = false;
                        todo.push(n);
                    }
                }
            }
            if size.len() * 50 > all { count += 1 } else { crumbs.append(&mut size) }
        }
        (count, crumbs)
    }

    fn broken(&self) -> Option<(f32, usize)> {
        let [a, b] = [0, 1].map(|i| &self.sides[i].far);
        let whole = self.pieces(a, self.cell * 0.8).0.max(self.pieces(b, self.cell * 0.8).0);
        [0.3f32, 0.4, 0.5, 0.6, 0.7].iter().map(|u| {
            let k = u * u * (3.0 - 2.0 * u);
            let f: Vec<f32> = a.iter().zip(b).map(|(a, b)| a + (b - a) * k).collect();
            (*u, self.pieces(&f, 0.0).0)
        }).filter(|(_, n)| *n > whole).max_by_key(|(_, n)| *n)
    }

    fn skin(&self, k: f32) -> (Vec<Spot>, Vec<[u32; 3]>) {
        let n = self.n;
        let mut f: Vec<f32> = self.sides[0].far.iter().zip(&self.sides[1].far).map(|(a, b)| a + (b - a) * k).collect();
        self.pieces(&f, 0.0).1.into_iter().for_each(|i| f[i] = self.cell * 0.05);
        let step = [1, n[0], n[0] * n[1]];
        let mut name = vec![u32::MAX; f.len()];
        let mut spots: Vec<Spot> = vec![];
        let eight: [usize; 8] = std::array::from_fn(|c| (c & 1) + (c >> 1 & 1) * step[1] + (c >> 2) * step[2]);
        for z in 0..n[2] - 1 {
            for y in 0..n[1] - 1 {
                for x in 0..n[0] - 1 {
                    let i = x + y * step[1] + z * step[2];
                    let v = eight.map(|o| f[i + o]);
                    let low = v.iter().filter(|v| **v < 0.0).count();
                    if low == 0 || low == 8 {
                        continue;
                    }
                    let (mut sum, mut count) = ([0.0f32; 3], 0.0);
                    for a in 0..8usize {
                        for c in 0..3 {
                            let b = a | 1 << c;
                            if b == a || (v[a] < 0.0) == (v[b] < 0.0) {
                                continue;
                            }
                            let mut p = [(a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32];
                            p[c] += v[a] / (v[a] - v[b]);
                            sum = add(sum, p);
                            count += 1.0;
                        }
                    }
                    let q = mul(sum, 1.0 / count);
                    let p = add(self.lo, mul(add([x as f32, y as f32, z as f32], q), self.cell));
                    let ids = eight.map(|o| i + o);
                    let hit = [self.sides[0].hit(p, &ids), self.sides[1].hit(p, &ids)];
                    let s = Spot { p, n: [0.0; 3], hit };
                    name[i] = spots.len() as u32;
                    spots.push(s);
                }
            }
        }
        let mut tris = vec![];
        for z in 1..n[2] - 1 {
            for y in 1..n[1] - 1 {
                for x in 1..n[0] - 1 {
                    let i = x + y * step[1] + z * step[2];
                    for c in 0..3 {
                        let (a, b) = (f[i] < 0.0, f[i + step[c]] < 0.0);
                        if a == b {
                            continue;
                        }
                        let (d, e) = (step[(c + 1) % 3], step[(c + 2) % 3]);
                        let q = [name[i], name[i - d], name[i - d - e], name[i - e]];
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let q = if a { q } else { [q[0], q[3], q[2], q[1]] };
                        tris.push([q[0], q[1], q[2]]);
                        tris.push([q[0], q[2], q[3]]);
                    }
                }
            }
        }
        let ring = |pull: f32, spots: &mut Vec<Spot>| {
            let mut sum = vec![([0.0f32; 3], 0.0f32); spots.len()];
            for t in &tris {
                for c in 0..3 {
                    let (a, b) = (t[c] as usize, t[(c + 1) % 3] as usize);
                    sum[a] = (add(sum[a].0, spots[b].p), sum[a].1 + 1.0);
                    sum[b] = (add(sum[b].0, spots[a].p), sum[b].1 + 1.0);
                }
            }
            spots.iter_mut().zip(sum).filter(|(_, s)| s.1 > 0.0).for_each(|(p, s)| p.p = mix(p.p, mul(s.0, 1.0 / s.1), pull));
        };
        for _ in 0..3 {
            ring(0.5, &mut spots);
            ring(-0.52, &mut spots);
        }
        for t in &tris {
            let [a, b, c] = t.map(|i| spots[i as usize].p);
            let n = cross(sub(b, a), sub(c, a));
            t.iter().for_each(|i| spots[*i as usize].n = add(spots[*i as usize].n, n));
        }
        spots.iter_mut().for_each(|p| p.n = norm(p.n));
        (spots, tris)
    }

    fn bent(&self, side: usize, k: f32, melt: f32) -> Vec<Lit> {
        let n = self.n;
        let f: Vec<f32> = self.sides[0].far.iter().zip(&self.sides[1].far).map(|(a, b)| a + (b - a) * k).collect();
        let look = |all: &[f32], p: V3| -> (f32, V3) {
            let q: V3 = std::array::from_fn(|i| ((p[i] - self.lo[i]) / self.cell).clamp(0.0, n[i] as f32 - 1.001));
            let c = q.map(|v| v as usize);
            let w: V3 = std::array::from_fn(|i| q[i] - c[i] as f32);
            let at = |m: usize| all[c[0] + (m & 1) + (c[1] + (m >> 1 & 1)) * n[0] + (c[2] + (m >> 2)) * n[0] * n[1]];
            let part = |m: usize, skip: usize| (0..3).filter(|i| *i != skip).map(|i| if m >> i & 1 == 1 { w[i] } else { 1.0 - w[i] }).product::<f32>();
            let v = (0..8).map(|m| at(m) * part(m, 3)).sum();
            (v, std::array::from_fn(|i| (0..8).map(|m| at(m) * part(m, i) * if m >> i & 1 == 1 { 1.0 } else { -1.0 }).sum::<f32>() / self.cell))
        };
        let most = self.size * 0.45;
        let mut all: Vec<Lit> = self.sides[side].lits.iter().map(|l| {
            let mut out = *l;
            for c in 0..3 {
                let want = look(&self.sides[side].far, l.p[c]).0 * (1.0 - melt);
                let mut p = l.p[c];
                for _ in 0..10 {
                    let (v, g) = look(&f, p);
                    let long = dot(g, g);
                    if long < 0.04 {
                        break;
                    }
                    let step = ((want - v) / long.max(0.3)).clamp(-self.cell * 3.0, self.cell * 3.0);
                    p = add(p, mul(g, step));
                    if step.abs() < self.cell * 0.02 {
                        break;
                    }
                }
                let off = sub(p, l.p[c]);
                let long = dot(off, off).sqrt();
                out.p[c] = if long > most { add(l.p[c], mul(off, most / long)) } else { p };
            }
            out
        }).collect();
        self.even(&self.sides[side].lits, &mut all, melt);
        for (a, b) in self.sides[side].lits.iter().zip(&mut all) {
            let face = |l: &Lit| norm(cross(sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0])));
            let (from, to) = (face(a), face(b));
            let axis = cross(from, to);
            let long = dot(axis, axis).sqrt();
            if long > 1e-4 {
                b.n = b.n.map(|n| super::carry::about(n, mul(axis, 1.0 / long), long.atan2(dot(from, to))));
            }
        }
        all.iter_mut().for_each(|l| {
            for c in 0..3 {
                let h = self.cell;
                let g: V3 = std::array::from_fn(|i| {
                    let side = |d: f32| { let mut p = l.p[c]; p[i] += d; look(&f, p).0 };
                    side(h) - side(-h)
                });
                if melt > 0.0 && dot(g, g) > 1e-12 {
                    l.n[c] = norm(mix(l.n[c], norm(g), melt));
                }
            }
        });
        all
    }

    fn even(&self, old: &[Lit], new: &mut [Lit], melt: f32) {
        let wide = self.cell * 1.5;
        let n: [usize; 3] = self.n.map(|v| (v as f32 / 1.5) as usize + 3);
        let spot = |p: V3| -> [(usize, f32); 8] {
            let q: V3 = std::array::from_fn(|i| ((p[i] - self.lo[i]) / wide).clamp(0.0, n[i] as f32 - 1.001));
            let c = q.map(|v| v as usize);
            std::array::from_fn(|m| {
                let part = (0..3).map(|i| { let w = q[i] - c[i] as f32; if m >> i & 1 == 1 { w } else { 1.0 - w } }).product();
                (c[0] + (m & 1) + (c[1] + (m >> 1 & 1)) * n[0] + (c[2] + (m >> 2)) * n[0] * n[1], part)
            })
        };
        let mut sum = vec![[0.0f32; 4]; n[0] * n[1] * n[2]];
        for (a, b) in old.iter().zip(new.iter()) {
            let [u, v] = [sub(a.p[1], a.p[0]), sub(a.p[2], a.p[0])];
            let area = dot(cross(u, v), cross(u, v)).sqrt().max(1e-9);
            for c in 0..3 {
                let off = sub(b.p[c], a.p[c]);
                for (at, part) in spot(a.p[c]) {
                    let part = part * area;
                    (0..3).for_each(|i| sum[at][i] += off[i] * part);
                    sum[at][3] += part;
                }
            }
        }
        for _ in 0..3 {
            for step in [1, n[0], n[0] * n[1]] {
                let was = sum.clone();
                for at in step..sum.len() - step {
                    sum[at] = std::array::from_fn(|i| was[at][i] * 0.5 + (was[at - step][i] + was[at + step][i]) * 0.25);
                }
            }
        }
        for (a, b) in old.iter().zip(new.iter_mut()) {
            for c in 0..3 {
                let all = spot(a.p[c]).iter().fold([0.0f32; 4], |o, (at, part)| std::array::from_fn(|i| o[i] + sum[*at][i] * part));
                if all[3] > 0.0 {
                    b.p[c] = mix(std::array::from_fn(|i| a.p[c][i] + all[i] / all[3]), b.p[c], melt);
                }
            }
        }
    }

    fn dress(&self, spots: &[Spot], t: [u32; 3], side: usize) -> Lit {
        let s = t.map(|i| &spots[i as usize]);
        let all = &self.sides[side].lits;
        let mid = &all[s[0].hit[side].0];
        let of = |x: &Spot| -> (V3, [f32; 2]) {
            let (h, k) = x.hit[side];
            let l = if all[h].who == mid.who && all[h].mat == mid.mat { &all[h] } else { mid };
            (on(&l.rest, k), [0, 1].map(|c| l.uv[0][c] * k[0] + l.uv[1][c] * k[1] + l.uv[2][c] * k[2]))
        };
        let got = s.map(of);
        let torn = (0..3).any(|i| (0..2).any(|c| (got[i].1[c] - got[(i + 1) % 3].1[c]).abs() > 0.3));
        Lit { p: s.map(|x| x.p), rest: got.map(|g| g.0), n: s.map(|x| x.n), uv: if torn { [got[0].1; 3] } else { got.map(|g| g.1) }, who: mid.who, mat: mid.mat }
    }
}

fn seen_through(all: &[Thing], who: &[usize]) -> f32 {
    let mut sum = [0.0f32; 2];
    for th in who.iter().map(|k| &all[*k]) {
        for (i, t) in th.mesh.tri.iter().enumerate() {
            let [a, b, c] = t.map(|v| th.mesh.pos[v as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let mat = th.mesh.tri_mat.get(i).and_then(|m| th.mesh.mats.get(*m as usize)).or(th.mesh.mats.first());
            sum[(th.glass.is_some() || mat.is_some_and(|m| m.blend)) as usize] += dot(n, n).sqrt();
        }
    }
    sum[1] / (sum[0] + sum[1]).max(1e-9)
}

fn twin(th: &Thing, mats: Vec<Mat>, shine: Option<f32>, surface: Option<Surface>) -> Thing {
    let (a, b) = box_of(th.mesh.pos.iter().copied());
    let pos: Vec<V3> = (0..8).map(|i| std::array::from_fn(|c| if i >> c & 1 == 0 { a[c] } else { b[c] })).collect();
    Thing {
        shows: None,
        grain: None,
        mesh: Mesh { nor: vec![[0.0, 1.0, 0.0]; 8], uv: vec![[0.0; 2]; 8], pos, tri: vec![], mats, tri_mat: vec![] },
        block: 0,
        outer: None,
        size: th.size.clone(),
        remake: None,
        bend: None,
        tint: None,
        surface,
        weave: None,
        wave: None,
        sea: None,
        flame: None,
        fade: th.fade.clone(),
        inside: th.inside.clone(),
        rig: None,
        speed: th.speed.clone(),
        pos: th.pos.clone(),
        turn: th.turn.clone(),
        scale: th.scale.clone(),
        shine,
        flat: false,
        ground: false,
        closed: false,
        endless: false,
        emit: None,
        show: th.show,
        sway: None,
        leafy: false,
        thin: th.thin,
        slab: false,
        shadow: th.shadow,
        oneside: th.oneside,
        soft: false,
        mirror: false,
        coarse: th.coarse,
        fur: None,
        kind: th.kind,
        tone: th.tone.clone(),
        bulky: th.bulky.clone(),
        head: th.head.clone(),
        ask: None,
        line: None,
        live: None,
        letters: None,
        lamps: (0, 0),
        glass: None,
        pool: th.pool,
        wet: th.wet,
        air: 0.0,
        night: false,
        pourable: false,
        liquid: false,
    }
}

impl World {
    pub(super) fn redone(&self, who: &impl Fn(&usize) -> bool) -> bool {
        self.morphs.iter().any(|m| m.a.iter().chain(&m.b).any(who)) || self.coats.iter().any(|c| c.who.iter().any(who))
    }

    pub(super) fn changed(&self, who: &[usize]) -> f64 {
        let handed = if who.iter().any(|k| self.bound(*k)) { HANDED } else { 0.0 };
        self.morphs.iter().filter(|m| m.a.iter().chain(&m.b).any(|k| who.contains(k))).map(|m| m.at + m.over).fold(handed, f64::max)
    }

    pub(super) fn dressed(&mut self, asked: &[scraper::ElementRef]) -> Result<(), String> {
        for c in asked {
            let tag = c.value().name();
            let g = |k: &str| c.value().attr(k).map(str::trim);
            let like = if tag == "morph" { "<morph on=\"ball\" to=\"vase\" at=\"2s\" over=\"0.9s\"/>" } else { "<coat on=\"pot\" color=\"#e8a33c\" metal=\"1\" at=\"1s\" over=\"1.2s\"/>" };
            let find = |k: &str| -> Result<(Vec<usize>, Option<usize>), String> {
                let v = g(k).ok_or(format!("<{tag}> needs {k}, the id of a thing in this world: {like}"))?;
                let n = format!("#{}", v.trim_start_matches('#'));
                let named = || self.props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
                let p = self.props.iter().find(|p| p.named && p.name == n).ok_or_else(|| format!("<{tag}> {k}=\"{v}\" is not in this world. It has {}", named()))?;
                let who: Vec<usize> = p.who.iter().copied().filter(|k| { let t = &self.things[*k]; t.emit.is_none() && t.flame.is_none() && t.sea.is_none() && !t.ground && !t.mesh.tri.is_empty() }).collect();
                if who.is_empty() {
                    return Err(format!("<{tag}> {k}=\"{v}\" has no solid body. It works on mesh, thing, model, text and group"));
                }
                Ok((who, self.groups.iter().position(|x| x.id.as_deref() == Some(&n[1..]))))
            };
            let secs = |k: &str| g(k).map(|v| v.trim_end_matches('s').parse::<f64>().map_err(|_| format!("<{tag}> {k}=\"{v}\" is a time, like {k}=\"2s\""))).transpose();
            let at = secs("at")?.ok_or(format!("<{tag}> needs at, when it starts: {like}"))?;
            let over = secs("over")?.unwrap_or(0.9).max(0.05);
            let rate = |k: &str| g(k).map(|v| v.parse::<f32>().map(|v| v.clamp(0.0, 1.0)).map_err(|_| format!("<{tag}> {k}=\"{v}\" is a number from 0 to 1"))).transpose();
            let ink = |k: &str| g(k).map(|v| colour(v).map_err(|m| format!("<{tag}> {k}: {m}"))).transpose();
            let way = match (g("point"), g("way").unwrap_or("up")) {
                (Some(p), _) => {
                    let v: Vec<f32> = p.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    let [x, y, z] = v[..] else { return Err(format!("<{tag}> point=\"{p}\" is the place on the thing where it starts, in the thing's own measures, like point=\"0 0.8 0.3\"")) };
                    Way::From([x, y, z])
                }
                (_, "up") => Way::To([0.0, 1.0, 0.0]),
                (_, "down") => Way::To([0.0, -1.0, 0.0]),
                (_, "right") => Way::To([1.0, 0.0, 0.0]),
                (_, "left") => Way::To([-1.0, 0.0, 0.0]),
                (_, "front") => Way::To([0.0, 0.0, 1.0]),
                (_, "back") => Way::To([0.0, 0.0, -1.0]),
                (_, v) => return Err(format!("<{tag}> way=\"{v}\" is where it runs to: up, down, left, right, front or back. Or give point=\"0 0.8 0.3\", the place where it starts")),
            };
            let glow = ink("edge")?;
            let front = Front { way, ragged: rate("ragged")?.unwrap_or(0.3), band: if glow.is_some() { 0.035 } else { 0.0 } };
            let first = self.things.len();
            let lit = |s: &World, k: usize, c: V3| twin(&s.things[k], vec![Mat { glow: true, ..Mat::plain(c) }], Some(0.0), None);
            let (who, home) = find("on")?;
            let mut made: Vec<(usize, Thing)> = vec![];
            if tag == "morph" {
                let (to, dest) = find("to")?;
                if to.iter().any(|k| who.contains(k)) {
                    return Err("<morph> goes from one thing to another one: on and to need two different ids".into());
                }
                for k in &who {
                    let s = self.things[*k].show.get_or_insert((f64::MIN, f64::MAX));
                    s.1 = s.1.min(at + over);
                }
                for k in &to {
                    let s = self.things[*k].show.get_or_insert((f64::MIN, f64::MAX));
                    s.0 = s.0.max(at);
                }
                for k in who.iter().chain(&to) {
                    let th = &self.things[*k];
                    made.push((*k, Thing { show: Some((at, at + over)), tint: th.tint.clone(), ..twin(th, th.mesh.mats.clone(), th.shine, th.surface.clone()) }));
                }
                let clear = seen_through(&self.things, &who).max(seen_through(&self.things, &to)) > 0.35;
                self.morphs.push(Morph { said: format!("#{} turns into #{}", g("on").unwrap_or("").trim_start_matches('#'), g("to").unwrap_or("").trim_start_matches('#')), veil: [(first..first + who.len()).collect(), (first + who.len()..first + who.len() + to.len()).collect()], a: who, clear, b: to, home: [home, dest], at, over, made: Default::default() });
            } else {
                let kind = g("surface").map(|v| SKINS.iter().find(|k| k.0 == v).map(|k| k.1).ok_or(format!("<coat> surface=\"{v}\" is not a surface. Use {}", SKINS.map(|k| k.0).join(", ")))).transpose()?;
                let base = ink("color")?;
                if base.is_none() && kind.is_none() {
                    return Err(format!("<coat> needs color or surface, what the thing is covered with: {like}"));
                }
                let mat = Mat { metal: rate("metal")?.unwrap_or(0.0), glow: g("glow").is_some(), ..Mat::plain(base.unwrap_or([0.8, 0.8, 0.8])) };
                let shine = rate("shine")?.unwrap_or(if mat.metal > 0.0 { 0.85 } else { 0.35 });
                for k in &who {
                    let (a, b) = self.bulk[*k];
                    let long = (0..3).max_by(|x, y| (b[*x] - a[*x]).total_cmp(&(b[*y] - a[*y]))).unwrap_or(0);
                    let grain = if kind == Some(Skin::Rock) { ((b[long] - a[long]) / 2.5).max(1.0) } else { 1.0 };
                    made.push((*k, twin(&self.things[*k], vec![mat.clone()], Some(shine), kind.map(|skin| Surface { skin, grain, long, snow: None, top: b[1] }))));
                }
                if let Some(c) = glow {
                    who.iter().for_each(|k| made.push((*k, lit(self, *k, c))));
                }
                let n = who.len();
                self.coats.push(Coat { said: format!("#{} is covered with {} {}", g("on").unwrap_or("").trim_start_matches('#'), g("surface").or(g("color")).unwrap_or(""), g("point").map_or(format!("running {}", g("way").unwrap_or("up")), |p| format!("from the point {p} on it"))), twin: (first..first + n).collect(), edge: if glow.is_some() { (first + n..first + n * 2).collect() } else { vec![] }, who, home, at, over, front, span: OnceLock::new() });
            }
            for (from, th) in made {
                let me = self.things.len();
                self.props.iter_mut().filter(|p| p.who.contains(&from)).for_each(|p: &mut Prop| p.who.push(me));
                self.shots.iter_mut().flat_map(|s| s.keys.iter_mut()).filter(|k| k.contains(&from)).for_each(|k| k.push(me));
                self.bulk.push(self.bulk[from]);
                self.heirs.push((from, me));
                self.shy.push(self.shy[from]);
                self.pieces.push(self.pieces[from].clone());
                self.things.push(th);
            }
        }
        self.morphs.sort_by(|a, b| a.at.total_cmp(&b.at));
        self.coats.sort_by(|a, b| a.at.total_cmp(&b.at));
        Ok(())
    }

    pub fn turns(&self) -> Vec<Change<'_>> {
        let morphs = self.morphs.iter().map(|m| Change { at: m.at, end: m.at + m.over, said: &m.said, who: [&m.a, &m.b], coat: false });
        let mut all: Vec<Change> = morphs.chain(self.coats.iter().map(|c| Change { at: c.at, end: c.at + c.over, said: &c.said, who: [&c.who, &c.who], coat: true })).collect();
        all.sort_by(|a, b| a.at.total_cmp(&b.at));
        all
    }

    pub fn breaks(&self) -> Vec<(f64, usize, &str)> {
        self.morphs.iter().filter_map(|m| self.blend(m, false)?.broken().map(|(u, n)| (m.at + m.over * u as f64, n, m.said.as_str()))).collect()
    }

    fn morphing(&self, t: f64) -> impl Iterator<Item = &Morph> {
        self.morphs.iter().filter(move |m| t >= m.at && t < m.at + m.over)
    }

    pub(super) fn worn_by(&self, t: f64, pick: Option<&[bool]>) -> Option<Vec<bool>> {
        let busy: Vec<&Morph> = self.morphing(t).collect();
        (!busy.is_empty()).then(|| (0..self.things.len()).map(|k| pick.is_none_or(|p| p[k]) && !busy.iter().any(|m| m.a.contains(&k) || m.b.contains(&k))).collect())
    }

    pub(super) fn heirs(&self, who: &[usize], until: f64) -> Vec<usize> {
        self.morphs.iter().filter(|m| m.at < until && m.a.iter().any(|k| who.contains(k))).flat_map(|m| m.b.iter().chain(&m.veil[1])).copied().collect()
    }

    fn poise(&self, who: usize, home: Option<usize>, t: f64) -> (Turn, V3, f32) {
        let th = &self.things[who];
        let mut p = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut put = |pos: V3, turn: V3, sc: V3| p = p.map(|v| add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos));
        if home.is_none() {
            let get = |v: &Vec<super::Num>| [0, 1, 2].map(|i| v[i].at(t));
            put(get(&th.pos), get(&th.turn), get(&th.scale));
        }
        let skip = home.and_then(|h| th.inside.iter().position(|g| *g == h)).unwrap_or(0);
        for g in &th.inside[skip..] {
            let [pos, turn, sc] = self.group(*g, t);
            put(pos, turn, sc);
        }
        let x = norm(sub(p[1], p[0]));
        let y = sub(p[2], p[0]);
        let y = norm(sub(y, mul(x, dot(x, y))));
        let size = { let d = sub(p[1], p[0]); dot(d, d).sqrt().max(1e-5) };
        ([x, y, cross(x, y)], p[0], size)
    }

    fn blend<'a>(&self, m: &'a Morph, rough: bool) -> Option<&'a Blend> {
        m.made[rough as usize].get_or_init(|| {
            let take = |who: &[usize], t: f64| {
                let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
                self.moved(t, self.bare(t, false, Some(&pick), true))
            };
            let all = [take(&m.a, m.at), take(&m.b, m.at + m.over)];
            let turn = |t: f64| [self.poise(m.a[0], m.home[0], t).0, self.poise(m.b[0], m.home[1], t).0];
            let ends = [turn(m.at), turn(m.at + m.over)];
            let round = [round(&all[0], &ends[0][0]), round(&all[1], &ends[1][1])];
            let [a, b] = turn(m.at + m.over / 2.0);
            let snap = snapped(&a, &b);
            let turns = [0, 1].map(|i| frames(round, &snap, ends[i][0], ends[i][1])[i]);
            Blend::new(all, turns, round, snap, if rough { 20 } else { 54 })
        }).as_ref()
    }

    pub(super) fn veils(&self, t: f64, fades: &mut [f32]) {
        for m in self.morphing(t) {
            let u = ((t - m.at) / m.over) as f32;
            let k = u * u * (3.0 - 2.0 * u);
            m.veil[0].iter().for_each(|w| fades[*w] *= 1.0 - k);
            m.veil[1].iter().for_each(|w| fades[*w] *= k);
            if m.clear {
                m.a.iter().for_each(|w| fades[*w] *= ((1.0 - k) * 1.6).min(1.0));
            }
        }
    }

    pub(super) fn morphed(&self, t: f64, rough: bool, pick: Option<&[bool]>, out: &mut Vec<Lit>) {
        for m in self.morphing(t) {
            let has = |v: &[usize]| pick.is_none_or(|p| v.iter().any(|k| p[*k]));
            let (a, b) = (has(&m.a), has(&m.b));
            if !a && !b {
                continue;
            }
            let Some(s) = self.blend(m, rough) else { continue };
            let u = ((t - m.at) / m.over) as f32;
            let k = u * u * (3.0 - 2.0 * u);
            let at = |i: usize, start: f64| {
                let who = [&m.a, &m.b][i][0];
                let (r0, o0, s0) = self.poise(who, m.home[i], start);
                let (r, o, size) = self.poise(who, m.home[i], t);
                let mid = mul(back(&r0, sub(s.sides[i].mid, o0)), 1.0 / s0);
                (r, add(o, by(&r, mul(mid, size))), size / s0)
            };
            let ((ra, ca, sa), (rb, cb, sb)) = (at(0, m.at), at(1, m.at + m.over));
            let [ra, rb] = frames(s.round, &s.snap, ra, rb);
            let (turn, mid, size) = (between(&ra, &rb, k), mix(ca, cb, k), sa + (sb - sa) * k);
            let [(a0, a1), (b0, b1)] = [0, 1].map(|i| s.sides[i].ends);
            let (to, up) = (mix(a0, b0, k), mix(a1, b1, k));
            let grown = |lo: V3, hi: V3| -> V3 { std::array::from_fn(|i| ((up[i] - to[i]) / (hi[i] - lo[i]).max(1e-5)).clamp(0.01, 100.0)) };
            let from = out.len();
            let mut two = if u < WHOLE || u > 1.0 - WHOLE {
                let side = (u > 0.5) as usize;
                let own = {
                    let near = u.min(1.0 - u) / WHOLE;
                    s.bent(side, k, near * near * (3.0 - 2.0 * near))
                };
                let other = own.iter().zip(&s.other[side]).map(|(l, o)| Lit { p: l.p, n: l.n, ..*o }).collect();
                if side == 0 { [own, other] } else { [other, own] }
            } else {
                let (spots, tris) = s.skin(k);
                [0, 1].map(|side| tris.iter().map(|t| s.dress(&spots, *t, side)).collect::<Vec<Lit>>())
            };
            let (lo, hi) = box_of(two[0].iter().flat_map(|l| l.p));
            let grow = grown(lo, hi);
            let over = (m.clear || u < 0.5) as usize;
            for (side, lits) in two.iter_mut().enumerate() {
                for l in lits.iter_mut() {
                    l.n = l.n.map(|n| norm(std::array::from_fn(|i| n[i] / grow[i])));
                    let off = if side == over { 0.0015 * s.size } else { 0.0 };
                    l.p = std::array::from_fn(|c| std::array::from_fn(|i| to[i] + (l.p[c][i] - lo[i]) * grow[i] + l.n[c][i] * off));
                    if side == over {
                        l.who = [&m.a, &m.b][side].iter().position(|k| *k == l.who).map_or(m.veil[side][0], |i| m.veil[side][i]);
                    }
                }
            }
            let [old, new] = two;
            if a {
                out.extend(old);
            }
            if b {
                out.extend(new);
            }
            for l in &mut out[from..] {
                l.p = l.p.map(|p| add(mid, by(&turn, mul(p, size))));
                l.n = l.n.map(|n| norm(by(&turn, n)));
            }
        }
    }

    fn local(&self, l: &Lit, home: Option<usize>, t: f64) -> [V3; 3] {
        let th = &self.things[l.who];
        let Some(h) = home else {
            let k: V3 = [0, 1, 2].map(|i| th.scale[i].at(t));
            return l.rest.map(|p| [p[0] * k[0], p[1] * k[1], p[2] * k[2]]);
        };
        let get = |v: &Vec<super::Num>| [0, 1, 2].map(|i| v[i].at(t));
        let (pos, turn, sc) = (get(&th.pos), get(&th.turn), get(&th.scale));
        let mut p = l.rest.map(|v| add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos));
        for g in th.inside.iter().take_while(|g| **g != h) {
            let [pos, turn, sc] = self.group(*g, t);
            p = p.map(|v| add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos));
        }
        p
    }

    pub(super) fn coated(&self, t: f64, out: &mut Vec<Lit>) {
        for c in self.coats.iter().filter(|c| t >= c.at) {
            let span = c.span.get_or_init(|| {
                let pick: Vec<bool> = (0..self.things.len()).map(|k| c.who.contains(&k)).collect();
                let all: Vec<V3> = self.bare(c.at + c.over, false, Some(&pick), true).iter().flat_map(|l| self.local(l, c.home, c.at + c.over)).collect();
                let (a, b) = box_of(all.iter().copied());
                let size = (0..3).map(|i| b[i] - a[i]).fold(0.0, f32::max).max(1e-3);
                let plain = Front { ragged: 0.0, ..c.front };
                let (lo, hi) = all.iter().map(|p| plain.at(*p, size)).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
                [if matches!(c.front.way, Way::From(_)) { 0.0 } else { lo }, hi, size]
            });
            let [lo, hi, size] = *span;
            let u = (((t - c.at) / c.over) as f32).min(1.0);
            let place = |who: usize| c.who.iter().position(|k| *k == who);
            if u >= 1.0 {
                out.iter_mut().for_each(|l| if let Some(i) = place(l.who) { (l.who, l.mat) = (c.twin[i], 0) });
                continue;
            }
            let level = c.front.level(u, lo, hi, size);
            let mut next = Vec::with_capacity(out.len());
            for l in out.drain(..) {
                let Some(i) = place(l.who) else {
                    next.push(l);
                    continue;
                };
                let v = self.local(&l, c.home, t);
                let mut two = [vec![], vec![]];
                part(&c.front, &l, v, level, size, 7, &mut two);
                let [new, old] = two;
                next.extend(old);
                for mut l in new {
                    (l.who, l.mat) = (c.twin[i], 0);
                    if c.edge.is_empty() {
                        next.push(l);
                        continue;
                    }
                    l.who = c.who[i];
                    let v = self.local(&l, c.home, t);
                    let mut two = [vec![], vec![]];
                    part(&c.front, &l, v, level - c.front.band * size, size, 5, &mut two);
                    for (side, who) in [(0, c.twin[i]), (1, c.edge[i])] {
                        next.extend(two[side].drain(..).map(|l| Lit { who, mat: 0, ..l }));
                    }
                }
            }
            *out = next;
        }
    }
}
