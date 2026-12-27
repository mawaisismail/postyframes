use super::{Course, Num, Shot, V3, World, add, axes, cross, dot, mul, norm, sub, turned};
use crate::travel::Ride;
use std::sync::Arc;

const SLICES: usize = 6;
const PULSE: f64 = 0.05;

pub struct Crash {
    pub name: String,
    pub other: String,
    pub from: f64,
    pub to: f64,
    pub cure: Cure,
}

pub enum Cure {
    Move { said: usize, was: [f64; 3], new: [f64; 3] },
    Put { after: usize, new: [f64; 3] },
    Aside(f64),
    None,
}

type Wall = (usize, [V3; 3]);

pub struct Pierce {
    pub name: String,
    pub from: f64,
    pub to: f64,
}

fn crossed(a: V3, was: &[V3; 3], b: V3, is: &[V3; 3]) -> bool {
    let place = |p: V3, t: &[V3; 3]| {
        let (e, f, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
        let n = cross(e, f);
        let all = dot(n, n);
        (all > 1e-14).then(|| [dot(cross(d, f), n) / all, dot(cross(e, d), n) / all, dot(d, n) / all.sqrt()])
    };
    let (Some(p), Some(q)) = (place(a, was), place(b, is)) else { return false };
    if (p[2] > 0.0) == (q[2] > 0.0) {
        return false;
    }
    let u = p[2] / (p[2] - q[2]);
    let (x, y) = (p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u);
    x >= 0.0 && y >= 0.0 && x + y <= 1.0
}

pub(super) struct Frame {
    pub at: V3,
    pub x: V3,
    y: V3,
    pub z: V3,
}

impl Frame {
    pub fn own(&self, p: V3) -> V3 {
        let d = sub(p, self.at);
        [dot(d, self.x), dot(d, self.y), dot(d, self.z)]
    }

    fn aside(&self, by: f32) -> Frame {
        Frame { at: add(self.at, mul(self.z, by)), x: self.x, y: self.y, z: self.z }
    }
}

fn by_thing(all: &[Wall]) -> std::collections::BTreeMap<usize, Vec<&Wall>> {
    let mut out: std::collections::BTreeMap<usize, Vec<&Wall>> = Default::default();
    all.iter().for_each(|w| out.entry(w.0).or_default().push(w));
    out
}

pub(super) fn reach(p: &[V3]) -> (V3, V3) {
    p.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))))
}

fn cuts(tri: &[V3; 3], lo: V3, hi: V3) -> bool {
    let (a, b) = reach(tri);
    if (0..3).any(|i| a[i] >= hi[i] || b[i] <= lo[i]) {
        return false;
    }
    let mid = mul(add(lo, hi), 0.5);
    let half = mul(sub(hi, lo), 0.5);
    let p = tri.map(|v| sub(v, mid));
    let edges = [sub(p[1], p[0]), sub(p[2], p[1]), sub(p[0], p[2])];
    let apart = |axis: V3| {
        if dot(axis, axis) < 1e-12 {
            return false;
        }
        let far = (0..3).map(|i| half[i] * axis[i].abs()).sum::<f32>();
        let s = p.map(|v| dot(v, axis));
        s[0].min(s[1]).min(s[2]) >= far || s[0].max(s[1]).max(s[2]) <= -far
    };
    if apart(cross(edges[0], edges[1])) {
        return false;
    }
    !edges.iter().any(|e| (0..3).any(|i| {
        let mut one = [0.0; 3];
        one[i] = 1.0;
        apart(cross(one, *e))
    }))
}

fn within(tri: &[V3; 3], lo: V3, hi: V3) -> Vec<V3> {
    let mut p = tri.to_vec();
    for (i, edge, sign) in [(0, lo[0], 1.0f32), (0, hi[0], -1.0), (1, lo[1], 1.0), (1, hi[1], -1.0)] {
        let side = |v: &V3| (v[i] - edge) * sign;
        let mut next = vec![];
        for k in 0..p.len() {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            let (u, v) = (side(&a), side(&b));
            if u >= 0.0 {
                next.push(a);
            }
            if (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0) {
                next.push(add(a, mul(sub(b, a), u / (u - v))));
            }
        }
        p = next;
    }
    p
}

struct Body(Vec<(V3, V3)>);

impl Body {
    fn new(tris: &[[V3; 3]]) -> Option<Body> {
        let all: Vec<V3> = tris.iter().flatten().copied().collect();
        let (lo, hi) = reach(&all);
        let size = sub(hi, lo);
        if all.is_empty() || size.iter().any(|v| *v <= 1e-4) {
            return None;
        }
        let floor = lo[1] + size[1] * 0.12;
        let step = (hi[1] - size[1] * 0.02 - floor) / SLICES as f32;
        Some(Body((0..SLICES).filter_map(|k| {
            let (a, b) = (floor + step * k as f32, floor + step * (k + 1) as f32);
            let part: Vec<V3> = tris.iter().filter(|t| { let (l, h) = reach(&t[..]); h[1] >= a && l[1] <= b }).flat_map(|t| within(t, [f32::MIN / 4.0, a, 0.0], [f32::MAX / 4.0, b, 0.0])).collect();
            if part.is_empty() {
                return None;
            }
            let (l, h) = reach(&part);
            let (dx, dz) = ((h[0] - l[0]) * 0.03, (h[2] - l[2]) * 0.03);
            Some(([l[0] + dx, a, l[2] + dz], [h[0] - dx, b, h[2] - dz]))
        }).collect()))
    }

    fn whole(&self) -> (V3, V3) {
        reach(&self.0.iter().flat_map(|b| [b.0, b.1]).collect::<Vec<_>>())
    }

    fn hits(&self, tri: &[V3; 3]) -> bool {
        self.0.iter().any(|(lo, hi)| cuts(tri, *lo, *hi))
    }
}

impl World {
    pub(super) fn borne_by(&self, outer: &[usize], t: f64, p: V3) -> V3 {
        outer.iter().fold(p, |p, g| {
            let [pos, turn, size] = self.group(*g, t);
            add(turned([0, 1, 2].map(|i| p[i] * size[i]), turn), pos)
        })
    }

    pub(super) fn pose_of(&self, r: &Ride, outer: &[usize], t: f64) -> Frame {
        let p = [0, 1, 2].map(|k| r.along(k, t) as f32);
        let (s, c) = (r.along(3, t) as f32).to_radians().sin_cos();
        let at = self.borne_by(outer, t, p);
        let x = norm(sub(self.borne_by(outer, t, add(p, [c, 0.0, -s])), at));
        let z = norm(cross(x, [0.0, 1.0, 0.0]));
        Frame { at, x, y: cross(z, x), z }
    }

    pub(super) fn bearers(&self, r: &Arc<Ride>) -> (Vec<usize>, Vec<usize>) {
        let own = |n: &[Num]| matches!(n.first(), Some(Num::Way(o, 0, _)) if Arc::ptr_eq(o, r));
        let mut outer = vec![];
        let who = (0..self.things.len()).filter(|k| {
            let th = &self.things[*k];
            let from = if own(&th.pos) { Some(0) } else { th.inside.iter().position(|g| own(&self.groups[*g].pos)).map(|i| i + 1) };
            if let Some(i) = from {
                outer = th.inside[i..].to_vec();
            }
            from.is_some()
        }).collect();
        (who, outer)
    }

    pub(super) fn whose(&self, k: usize) -> String {
        let name = self.called(k);
        self.props.iter().filter(|p| p.named && p.who.contains(&k) && name.strip_prefix(&p.name).is_some_and(|r| r.starts_with('-'))).map(|p| p.name.clone()).min_by_key(String::len).unwrap_or(name)
    }

    fn bars(&self, k: usize) -> bool {
        let th = &self.things[k];
        let let_by = |a: &Option<crate::physics::Ask>| a.as_ref().is_some_and(|a| a.solid == Some(false));
        let soft = th.leafy || th.sway.is_some() || th.emit.is_some() || th.flame.is_some() || th.sea.is_some() || th.wave.is_some() || th.weave.is_some() || th.live.is_some();
        !soft && !th.ground && self.stays(th) && !let_by(&th.ask) && !th.inside.iter().any(|g| let_by(&self.groups[*g].ask))
    }

    pub(super) fn triangles(&self, who: &[usize], t: f64) -> Vec<Wall> {
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        self.places_only(|| self.any_of(t, false, Some(&pick), true)).of(|_| true).filter(|l| l.p[0] != l.p[1] && l.p[1] != l.p[2]).map(|l| (l.who, l.p)).collect()
    }

    pub fn crashes(&self) -> Vec<Crash> {
        let mut out = vec![];
        if self.rides.is_empty() {
            return out;
        }
        let bars: Vec<usize> = (0..self.things.len()).filter(|k| self.bars(*k)).collect();
        let walls = self.triangles(&bars, 0.0);
        for r in &self.rides {
            let (who, outer) = self.bearers(r);
            if who.is_empty() {
                continue;
            }
            let start = self.pose_of(r, &outer, r.at);
            let own: Vec<[V3; 3]> = self.triangles(&who, r.at).iter().map(|w| w.1.map(|p| start.own(p))).collect();
            let Some(body) = Body::new(&own) else { continue };
            let (lo, hi) = body.whole();
            let far = (0..3).map(|i| lo[i].abs().max(hi[i].abs()).powi(2)).sum::<f32>().sqrt();
            let count = ((r.time / PULSE).ceil() as usize).clamp(2, 1200);
            let times: Vec<f64> = (0..=count).map(|i| r.at + r.time * i as f64 / count as f64 * 0.9999).collect();
            let frames: Vec<Frame> = times.iter().map(|t| self.pose_of(r, &outer, *t)).collect();
            let (a, b) = reach(&frames.iter().map(|f| f.at).collect::<Vec<_>>());
            let near: Vec<&Wall> = walls.iter().filter(|w| { let (l, h) = reach(&w.1); !who.contains(&w.0) && !r.lie.get().is_some_and(|l| l.trod.contains(&w.0)) && (0..3).all(|i| l[i] < b[i] + far && h[i] > a[i] - far) }).collect();
            let mut met: Vec<(String, Vec<bool>)> = vec![];
            for (i, f) in frames.iter().enumerate() {
                for w in &near {
                    let (l, h) = reach(&w.1);
                    if (0..3).any(|i| l[i] > f.at[i] + far || h[i] < f.at[i] - far) || !body.hits(&w.1.map(|p| f.own(p))) {
                        continue;
                    }
                    let name = self.whose(w.0);
                    let k = met.iter().position(|m| m.0 == name).unwrap_or_else(|| {
                        met.push((name, vec![false; frames.len()]));
                        met.len() - 1
                    });
                    met[k].1[i] = true;
                }
            }
            for (other, on) in met {
                if on[0] || on.iter().filter(|x| **x).count() * 10 > on.len() * 6 {
                    continue;
                }
                let first = on.iter().position(|x| *x).unwrap_or(0);
                let last = first + on[first..].iter().take_while(|x| **x).count() - 1;
                let mid = (first + last) / 2;
                let cure = self.cure(r, &body, &near, &frames[mid], times[mid], &other, outer.is_empty());
                out.push(Crash { name: r.name.clone(), other, from: times[first], to: times[last], cure });
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn cure(&self, r: &Ride, body: &Body, near: &[&Wall], f: &Frame, t: f64, other: &str, plain: bool) -> Cure {
        let (lo, hi) = body.whole();
        let wide = hi[2] - lo[2];
        let own = near.iter().filter(|w| self.whose(w.0) == other).flat_map(|w| within(&w.1.map(|p| f.own(p)), lo, hi)).collect::<Vec<_>>();
        if own.is_empty() {
            return Cure::None;
        }
        let (l, h) = reach(&own);
        let mut ways = [h[2] - lo[2] + wide * 0.1, l[2] - hi[2] - wide * 0.1];
        ways.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let clear = |by: &f32| {
            let g = f.aside(*by);
            by.abs() < wide * 3.0 && !near.iter().any(|w| body.hits(&w.1.map(|p| g.own(p))))
        };
        let Some(by) = ways.into_iter().find(clear) else { return Cure::None };
        if !plain {
            return Cure::Aside(by.abs() as f64);
        }
        let shift = mul(f.z, by).map(f64::from);
        let here = r.along(4, t);
        let Some(stop) = r.stops.iter().min_by(|a, b| (a.far - here).abs().total_cmp(&(b.far - here).abs())) else { return Cure::None };
        let moved = |p: [f64; 3]| [0, 1, 2].map(|i| ((p[i] + shift[i]) * 100.0).round() / 100.0);
        if (stop.far - here).abs() <= ((hi[0] - lo[0]) as f64).max(r.far * 0.08) {
            return Cure::Move { said: stop.said, was: stop.at, new: moved(stop.at) };
        }
        let after = r.stops.iter().rev().find(|s| s.far <= here).map_or(1, |s| s.said);
        Cure::Put { after, new: moved([0, 1, 2].map(|k| r.along(k, t))) }
    }

    pub fn pierced(&self, eyes: &[[f32; 7]], fps: f64) -> Vec<Pierce> {
        let eye = |k: usize| [eyes[k][0], eyes[k][1], eyes[k][2]];
        let last = eyes.len().saturating_sub(1);
        let mut out: Vec<Pierce> = vec![];
        let long = |a: V3| dot(a, a).sqrt();
        if last == 0 {
            return out;
        }
        let hard = |k: &usize| {
            let th = &self.things[*k];
            !th.leafy && !th.oneside && th.glass.is_none() && th.sway.is_none() && th.emit.is_none() && th.flame.is_none() && th.sea.is_none() && th.wave.is_none() && th.weave.is_none() && th.mesh.mats.iter().any(|m| m.alpha > 0.9)
        };
        let all: Vec<usize> = (0..self.things.len()).filter(hard).collect();
        let (firm, loose): (Vec<usize>, Vec<usize>) = all.into_iter().partition(|k| self.stays(&self.things[*k]));
        let mut found: Vec<(usize, usize)> = vec![];
        let mut look = |was: &[Wall], is: &[Wall], a: usize, b: usize| {
            for (w, i) in was.iter().zip(is) {
                if crossed(eye(a), &w.1, eye(b), &i.1) {
                    found.push((w.0, b));
                }
            }
        };
        let path: Vec<V3> = (0..=last).map(eye).collect();
        let (lo, hi) = reach(&path);
        let walls: Vec<Wall> = self.triangles(&firm, 0.0).into_iter().filter(|w| { let (l, h) = reach(&w.1); (0..3).all(|i| l[i] <= hi[i] && h[i] >= lo[i]) }).collect();
        for k in 0..last {
            if long(sub(eye(k + 1), eye(k))) > 1e-7 {
                look(&walls, &walls, k, k + 1);
            }
        }
        let step = ((fps / 10.0).round() as usize).max(1);
        let boxes = |t: f64| {
            let pick: Vec<bool> = (0..self.things.len()).map(|k| loose.contains(&k)).collect();
            let mut b = vec![([f32::MAX; 3], [f32::MIN; 3]); self.things.len()];
            for l in self.set_of(t, true, Some(&pick)).iter() {
                let (lo, hi) = &mut b[l.who];
                for p in l.p {
                    (0..3).for_each(|i| (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i])));
                }
            }
            b
        };
        if !loose.is_empty() {
            let mut was = boxes(0.0);
            for a in (0..last).step_by(step) {
                let b = (a + step).min(last);
                let is = boxes(b as f64 / fps);
                let near: Vec<usize> = loose.iter().copied().filter(|k| {
                    let (l, h) = ([0, 1, 2].map(|i| was[*k].0[i].min(is[*k].0[i])), [0, 1, 2].map(|i| was[*k].1[i].max(is[*k].1[i])));
                    let more = 0.1 * long(sub(h, l));
                    h[0] >= l[0] && (a..=b).any(|f| (0..3).all(|i| path[f][i] >= l[i] - more && path[f][i] <= h[i] + more))
                }).collect();
                if !near.is_empty() {
                    let mut old = self.triangles(&near, a as f64 / fps);
                    for f in a..b {
                        let new = self.triangles(&near, (f + 1) as f64 / fps);
                        if old.len() == new.len() {
                            look(&old, &new, f, f + 1);
                        }
                        old = new;
                    }
                }
                was = is;
            }
        }
        found.sort_by_key(|f| f.1);
        for (who, k) in found {
            let (t, half) = (k as f64 / fps, (k as f64 - 0.5) / fps);
            if self.fades(t)[who] < 0.5 {
                continue;
            }
            let way = long(sub(eye(k), eye(k - 1)));
            let mid = self.view(half, 100, 100).eye;
            if way > 1e-4 && long(sub(mid, eye(k))).max(long(sub(mid, eye(k - 1)))) > way * 0.9 {
                continue;
            }
            let name = self.whose(who);
            match out.iter_mut().find(|p| p.name == name) {
                Some(p) => p.to = t,
                None => out.push(Pierce { name, from: t, to: t }),
            }
        }
        out
    }

    pub fn grounded(&self, r: &Arc<Ride>) -> bool {
        let Some(floor) = self.floor else { return false };
        let (who, _) = self.bearers(r);
        let p: Vec<V3> = self.triangles(&who, r.at).iter().flat_map(|w| w.1).collect();
        if p.is_empty() || !r.level() {
            return false;
        }
        let (lo, hi) = reach(&p);
        lo[1] < floor + ((hi[1] - lo[1]) * 0.1).max(0.02)
    }

    pub(super) fn flown(&self, s: &Shot, r: &Ride, t: f64, f: f32, aspect: f32) -> [f32; 8] {
        let eye = [0, 1, 2].map(|k| r.along(k, t) as f32);
        let sets = &s.sets[0];
        let x = (t - s.at) * super::SHOT_RATE;
        let last = sets.len() - 1;
        let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
        for i in ((x - 5.0).ceil().max(0.0) as usize).min(last)..=((x + 5.0).floor().max(0.0) as usize).min(last) {
            let w = (1.0 - ((i as f64 - x) / 5.5).powi(2)).max(0.0) as f32 + 1e-4;
            let (lo, hi) = reach(&sets[i]);
            sum = add(sum, mul(add(lo, hi), 0.5 * w));
            weight += w;
        }
        let to = mul(sum, 1.0 / weight);
        let d = sub(to, eye);
        let long = dot(d, d).sqrt().max(1e-4);
        let [l, top, right, low] = s.free;
        let (tx, ty) = (((l + right) - 1.0) * aspect / f, (1.0 - (top + low)) / f);
        let mut angle = (-d[0]).atan2(-d[2]);
        let mut height = (-d[1] / long).asin();
        for _ in 0..4 {
            let (a, b, c) = axes(angle, height);
            let z = dot(d, c).max(1e-4);
            angle += tx.atan() - (dot(d, a) / z).atan();
            height = (height + ty.atan() - (dot(d, b) / z).atan()).clamp(-1.5, 1.5);
        }
        let (a, b, c) = axes(angle, height);
        let z = dot(d, c).max(0.05);
        let off = sub(add(eye, mul(c, z)), to);
        [to[0], to[1], to[2], angle, height, z, dot(off, a), dot(off, b)]
    }
}

pub(super) fn follows(s: &Shot) -> bool {
    s.path == Some(Course::Follow) || s.fly.is_some()
}

impl World {
    pub fn sudden(&self, at: &[Vec<[f32; 4]>], eyes: &[[f32; 7]], fps: f64, (w, h): (f32, f32)) -> Vec<(String, f64, Option<String>)> {
        let later = (fps * 0.25).ceil() as usize;
        let last = at.len().min(eyes.len());
        let shown = |b: [f32; 4]| (b[2].min(w) - b[0].max(0.0)).max(0.0) * (b[3].min(h) - b[1].max(0.0)).max(0.0);
        let whole = |b: [f32; 4]| (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
        let step = |k: usize| (0..6).map(|i| (eyes[k][i] - eyes[k - 1][i]).powi(2)).sum::<f32>().sqrt();
        let cut = |k: usize| {
            let near = [k.checked_sub(1).filter(|k| *k > 0), Some(k + 1).filter(|k| *k < last)].into_iter().flatten().map(step).fold(0.0, f32::max);
            step(k) > 0.05 && step(k) > 5.0 * near
        };
        let changes = self.things.iter().any(|t| t.show.is_some() || !matches!(t.fade, Num::Still(_))) || self.groups.iter().any(|g| g.show.is_some() || !matches!(g.fade, Num::Still(_)));
        if !changes || last < 3 || eyes.iter().all(|e| e.iter().all(|v| *v == 0.0)) {
            return vec![];
        }
        let fades: Vec<Vec<f32>> = (0..last).map(|k| self.fades(k as f64 / fps)).collect();
        let props: Vec<usize> = (0..self.props.len()).filter(|i| {
            let p = &self.props[*i];
            let part = self.props.iter().any(|o| o.named && o.name != p.name && p.name.strip_prefix(o.name.as_str()).is_some_and(|r| r.starts_with('-')) && p.who.iter().all(|k| o.who.contains(k)));
            p.named && !part && !p.who.is_empty() && !p.who.iter().any(|k| self.bound(*k) || self.things[*k].ground || self.things[*k].soft || self.things[*k].emit.is_some() || self.things[*k].flame.is_some())
        }).collect();
        let light = |i: usize, k: usize| self.props[i].who.iter().map(|t| fades[k][*t]).fold(0.0, f32::max);
        let mut out = vec![];
        for i in &props {
            let comes: Vec<usize> = (2..last).filter(|k| light(*i, k - 1) < 0.05 && light(*i, *k) > 0.7).collect();
            if comes.len() > 3 {
                continue;
            }
            for k in comes {
                let (now, then) = (at[k][*i], at[(k + later).min(last - 1)][*i]);
                if cut(k) || shown(now) < 0.004 * w * h || whole(now) < 0.5 * whole(then) || shown(now) < 0.5 * whole(now) {
                    continue;
                }
                let swapped = props.iter().any(|o| o != i && light(*o, k - 1) > 0.7 && light(*o, k) < 0.05 && {
                    let b = at[k - 1][*o];
                    let both = [now[0].max(b[0]), now[1].max(b[1]), now[2].min(b[2]), now[3].min(b[3])];
                    whole(both) > 0.3 * whole(now).min(whole(b))
                });
                let within = props.iter().any(|o| self.props[*o].who.len() > self.props[*i].who.len() && light(*o, k - 1) < 0.05 && self.props[*i].who.iter().all(|t| self.props[*o].who.contains(t)));
                if swapped || within {
                    continue;
                }
                let (name, who, t) = (self.props[*i].name.clone(), &self.props[*i].who, k as f64 / fps);
                if !self.covered(who, t) {
                    out.push((name, t, None));
                } else if let Some((t, wall)) = self.pushed(who, t, fps) {
                    out.push((name, t, Some(wall)));
                }
            }
        }
        out
    }

    fn pushed(&self, who: &[usize], from: f64, fps: f64) -> Option<(f64, String)> {
        let steps = (fps * 0.6).ceil() as usize;
        let spots = |t: f64| -> Vec<V3> {
            let own = self.triangles(who, t);
            own.iter().step_by((own.len() / 40).max(1)).map(|w| mul(add(add(w.1[0], w.1[1]), w.1[2]), 1.0 / 3.0)).collect()
        };
        let rest: Vec<usize> = (0..self.things.len()).filter(|k| !who.contains(k) && !self.things[*k].ground && self.things[*k].glass.is_none()).collect();
        let mut was = spots(from);
        let mut gone = vec![false; was.len()];
        let mut last = None;
        for j in 1..=steps {
            let (a, b) = (from + (j - 1) as f64 / fps, from + j as f64 / fps);
            let is = spots(b);
            if is.len() != was.len() {
                return None;
            }
            let (lo, hi) = reach(&was.iter().chain(&is).copied().collect::<Vec<_>>());
            let fades = self.fades(b);
            let near = |w: &(&Wall, &Wall)| { let (l, h) = reach(&w.0.1); fades[w.0.0] > 0.5 && !self.opened(w.0.0, b) && (0..3).all(|i| l[i] <= hi[i] + 0.1 && h[i] >= lo[i] - 0.1) };
            let (old, new) = (self.triangles(&rest, a), self.triangles(&rest, b));
            let (old, new) = (by_thing(&old), by_thing(&new));
            let walls: Vec<(&Wall, &Wall)> = old.iter().filter_map(|(k, o)| new.get(k).filter(|n| n.len() == o.len()).map(|n| (o, n))).flat_map(|(o, n)| o.iter().copied().zip(n.iter().copied())).filter(near).collect();
            for (k, (p, q)) in was.iter().zip(&is).enumerate() {
                if let Some(w) = walls.iter().find(|w| crossed(*p, &w.0.1, *q, &w.1.1)) {
                    gone[k] = true;
                    last = Some(w.0.0);
                }
            }
            if let Some(wall) = last.filter(|_| gone.iter().filter(|g| **g).count() * 10 > gone.len() * 3 && !self.covered(who, b)) {
                return Some((b, self.whose(wall)));
            }
            was = is;
        }
        None
    }

    fn opened(&self, k: usize, t: f64) -> bool {
        self.things[k].inside.iter().flat_map(|g| &self.groups[*g].joints).any(|(joint, v)| crate::things::OPENS.contains(&joint.as_str()) && v.at(t) > 0.33)
    }

    fn covered(&self, who: &[usize], t: f64) -> bool {
        let own = self.triangles(who, t);
        let points: Vec<V3> = own.iter().step_by((own.len() / 40).max(1)).map(|w| mul(add(add(w.1[0], w.1[1]), w.1[2]), 1.0 / 3.0)).collect();
        if points.is_empty() {
            return true;
        }
        let eye = self.view(t, 100, 100).eye;
        let fades = self.fades(t);
        let rest: Vec<usize> = (0..self.things.len()).filter(|k| !who.contains(k) && fades[*k] > 0.5 && self.things[*k].glass.is_none()).collect();
        let (lo, hi) = reach(&points.iter().copied().chain([eye]).collect::<Vec<_>>());
        let walls: Vec<Wall> = self.triangles(&rest, t).into_iter().filter(|w| { let (l, h) = reach(&w.1); (0..3).all(|i| l[i] <= hi[i] && h[i] >= lo[i]) }).collect();
        let hidden = points.iter().filter(|p| walls.iter().any(|w| crossed(eye, &w.1, **p, &w.1))).count();
        hidden * 5 > points.len() * 4
    }
}
