use super::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

pub const RATE: f64 = 10.0;
const MOST: f32 = 0.36;
const LETTER: f32 = 0.35;
const BLOCKS: f32 = 0.04;
const HIDES: f32 = 0.25;

#[derive(Clone)]
pub struct Said {
    pub t: f64,
    pub who: usize,
    pub size: f32,
    pub boxes: Vec<[f32; 4]>,
}

#[derive(Clone)]
pub struct Front {
    pub piece: usize,
    pub who: usize,
    pub share: f32,
    pub hides: f32,
}

pub struct Stop {
    piece: usize,
    pub who: usize,
    pub share: f32,
    pub hides: f32,
    pub from: f64,
    pub to: f64,
}

pub struct Info {
    pub label: String,
    pub place: [f64; 4],
    pub fit: bool,
    pub free: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Auto {
    Any,
    Side(usize),
}

#[derive(Clone, Default)]
pub struct Keep([Vec<f32>; 4]);

#[derive(Clone, Default)]
pub struct Twist {
    lift: Option<Num>,
    fov: Option<f32>,
    shots: Option<Vec<Shot>>,
    keep: Option<Keep>,
    avoid: Vec<usize>,
    said: Option<std::sync::Arc<Vec<Said>>>,
    shift: Option<(Vec<usize>, V3)>,
    pub(super) gone: Vec<usize>,
}

struct Tri {
    p: [V3; 3],
    mat: u16,
}

pub struct Pulled {
    tw: Twist,
    left: Vec<Fault>,
    holds: bool,
}

type Cache = Mutex<HashMap<(u64, usize), std::sync::Arc<Vec<Tri>>>>;

struct Grid {
    at: [f32; 2],
    cell: [f32; 2],
    n: [usize; 2],
    inside: Vec<bool>,
    who: Vec<u32>,
    near: Vec<f32>,
    veil: Vec<(f32, u32)>,
}

struct Hit {
    who: usize,
    letters: f32,
    small: bool,
    veil: bool,
    low: [f32; 4],
    deep: f32,
}

pub struct Fault {
    pub who: usize,
    pub from: f64,
    pub to: f64,
    pub secs: f64,
    pub letters: f32,
    pub at: f64,
    pub small: bool,
    pub veil: bool,
    pub named: String,
    key: String,
    pub things: Vec<usize>,
    low: [f32; 4],
    deep: f32,
}

pub(super) fn meets(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

fn union(all: &[[f32; 4]]) -> [f32; 4] {
    all.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

pub fn side(b: &[f32; 4]) -> usize {
    let need = [b[2], b[3], 1.0 - b[0], 1.0 - b[1]];
    [1, 3, 0, 2].into_iter().min_by(|a, b| need[*a].total_cmp(&need[*b])).unwrap_or(1)
}

fn tidy(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

impl Keep {
    fn at(&self, side: usize, t: f64) -> f32 {
        let q = &self.0[side];
        if q.is_empty() {
            return 0.0;
        }
        let x = (t * RATE).max(0.0);
        let i = x as usize;
        let u = (x - i as f64) as f32;
        let g = |k: isize| q[(i as isize + k).clamp(0, q.len() as isize - 1) as usize];
        let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
        (b + 0.5 * u * (c - a + u * (2.0 * a - 5.0 * b + 4.0 * c - d + u * (3.0 * (b - c) + d - a)))).clamp(0.0, MOST)
    }

    pub fn idle(&self) -> bool {
        self.0.iter().all(|q| q.iter().all(|v| *v < 1e-4))
    }
}

fn drawn_back(v: &mut View, side: usize, q: f32) {
    if q <= 1e-4 {
        return;
    }
    let d = dot(sub(v.focus, v.eye), v.fwd).max(0.05);
    let far = d / (1.0 - q);
    let pull = (d - far) / v.f;
    let slide = match side {
        1 => mul(v.up, -0.94 * pull),
        3 => mul(v.up, 0.94 * pull),
        0 => mul(v.right, 0.94 * v.aspect * pull),
        _ => mul(v.right, -0.94 * v.aspect * pull),
    };
    v.eye = add(sub(v.eye, mul(v.fwd, far - d)), slide);
}

impl World {
    pub(super) fn view_by(&self, t: f64, w: usize, h: usize, tw: &Twist) -> View {
        let f = 1.0 / (tw.fov.unwrap_or_else(|| self.fov.at(t)).clamp(5.0, 150.0).to_radians() / 2.0).tan();
        let aspect = w as f32 / h as f32;
        let mut v = self.stand(t, f, aspect, tw.shots.as_ref().unwrap_or(&self.shots), tw.lift.as_ref().map_or(0.0, |l| l.at(t)));
        if let Some(k) = tw.keep.as_ref().or(self.keep.as_ref()) {
            (0..4).for_each(|side| drawn_back(&mut v, side, k.at(side, t)));
        }
        v
    }

    pub fn listens(&self) -> bool {
        self.clear.is_some() || self.shots.iter().any(|s| s.clear) || self.shy.iter().any(|s| *s)
    }

    pub fn settle(&mut self, said: Vec<Said>, long: f64, key: u64) {
        self.said = said;
        let part = |name: &str| crate::film::hash(format!("{name} {key:x}").as_bytes());
        if (0..self.things.len()).any(|k| self.shy[k] && self.things[k].coarse) {
            let out = crate::memo::kept(part("left out"), self.things.len(), || {
                let gone = self.left_out(&self.said, &|k| self.shy[k]);
                (0..self.things.len()).map(|k| gone.contains(&k) as u8 as f64).collect()
            });
            self.gone = (0..out.len()).filter(|k| out[*k] > 0.5).collect();
        }
        if self.clear.is_none() && !self.shots.iter().any(|s| s.clear) {
            return;
        }
        let shots = World::framed(&self.said, &self.shots);
        self.shots = shots;
        let auto = self.clear;
        let n = (long * RATE).ceil() as usize + 1;
        let back = crate::memo::kept(part("drawn back"), 4 * n, || {
            let keep = self.keeper(&self.said, long, &Twist::default(), |t| auto.is_some() || self.shots.iter().rposition(|s| t >= s.at).is_some_and(|k| self.shots[k].clear));
            keep.0.iter().flat_map(|q| (0..n).map(|i| q.get(i).map_or(0.0, |v| *v as f64))).collect()
        });
        let keep = Keep(std::array::from_fn(|side| {
            let q = &back[side * n..(side + 1) * n];
            if q.iter().all(|v| *v == 0.0) { vec![] } else { q.iter().map(|v| *v as f32).collect() }
        }));
        self.keep = Some(keep).filter(|k| !k.idle());
        self.cell = self.grid(long);
    }

    fn framed(said: &[Said], shots: &[Shot]) -> Vec<Shot> {
        let mut out = shots.to_vec();
        for k in 0..out.len() {
            let Some(auto) = out[k].auto else { continue };
            let end = out.get(k + 1).map_or(f64::MAX, |n| n.at);
            let own: Vec<&Said> = said.iter().filter(|s| s.t >= out[k].at - 0.05 && s.t < end).collect();
            let want = match auto {
                Auto::Side(s) => Some(s),
                Auto::Any => own.first().map(|s| side(&union(&s.boxes))),
            };
            let Some(want) = want else { continue };
            let all: Vec<[f32; 4]> = own.iter().filter(|s| auto != Auto::Any || side(&union(&s.boxes)) == want).flat_map(|s| s.boxes.iter().copied()).collect();
            let deep = if all.is_empty() { 0.28 } else { let u = union(&all); [u[2], u[3], 1.0 - u[0], 1.0 - u[1]][want] + 0.02 }.clamp(0.1, 0.62);
            out[k].free = [0.06, 0.06, 0.94, 0.94];
            out[k].free[want] = if want < 2 { deep + 0.02 } else { 0.98 - deep };
        }
        out
    }

    pub(super) fn piece(&self, who: usize) -> usize {
        let th = &self.things[who];
        let to = th.inside.iter().position(|g| self.groups[*g].scenery).unwrap_or(0);
        th.inside[..to].last().map_or(self.groups.len() + who, |g| *g)
    }

    fn left_out(&self, said: &[Said], may: &dyn Fn(usize) -> bool) -> Vec<usize> {
        let at = self.at_all(0.0);
        let mut pieces: BTreeMap<usize, (V3, V3, Vec<usize>)> = BTreeMap::new();
        for k in (0..self.things.len()).filter(|k| self.things[*k].coarse && may(*k)) {
            let e = pieces.entry(self.piece(k)).or_insert(([f32::MAX; 3], [f32::MIN; 3], vec![]));
            for c in self.corners(k, 0.0, &at) {
                (e.0, e.1) = ([0, 1, 2].map(|i| e.0[i].min(c[i])), [0, 1, 2].map(|i| e.1[i].max(c[i])));
            }
            e.2.push(k);
        }
        let base = |k: usize| { let th = &self.things[k]; th.ground || th.endless || th.sea.is_some() || matches!(th.kind, "sweep" | "panes" | "plane" | "hills" | "mountain" | "grass" | "curtain") };
        let large = self.groups.iter().zip(&at).filter(|(g, _)| g.scenery).map(|(_, a)| a[2][0].abs()).fold(1.0f32, f32::max);
        pieces.retain(|_, p| {
            let mut wide = sub(p.1, p.0);
            wide.sort_by(|a, b| b.total_cmp(a));
            wide[1] < 3.2 * large && !(wide[0] > 7.0 * large && wide[1] > 0.6 * large) && !(p.2.len() == 1 && (base(p.2[0]) || matches!(self.things[p.2[0]].kind, "flowers" | "ferns" | "stones" | "woods")))
        });
        let times: Vec<&Said> = said.iter().filter(|s| (s.t / 0.2).fract() < 0.51 || said.len() < 40).collect();
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        for _ in 0..4 {
            let tw = Twist { gone: gone.iter().flat_map(|p| pieces[p].2.iter().copied()).collect(), ..Default::default() };
            let met: BTreeSet<usize> = times.par_iter().flat_map_iter(|s| self.hits(s, &tw, None, false).0.into_iter().filter(|h| h.letters > 0.06).map(|h| h.who)).collect();
            let more: Vec<usize> = pieces.iter().filter(|(p, x)| !gone.contains(p) && x.2.iter().any(|k| met.contains(k))).map(|(p, _)| *p).collect();
            if more.is_empty() {
                break;
            }
            gone.extend(more);
            while let Some(p) = pieces.iter().find(|(p, x)| {
                let mid = [(x.0[0] + x.1[0]) / 2.0, (x.0[2] + x.1[2]) / 2.0];
                !gone.contains(p) && x.0[1] > 0.02 && gone.iter().map(|g| &pieces[g]).any(|g| (x.0[1] - g.1[1]).abs() < 0.07 && mid[0] > g.0[0] && mid[0] < g.1[0] && mid[1] > g.0[2] && mid[1] < g.1[2])
            }).map(|x| *x.0) {
                gone.insert(p);
            }
        }
        gone.iter().flat_map(|p| pieces[p].2.iter().copied()).collect()
    }

    pub(super) fn at_all(&self, t: f64) -> Vec<[V3; 3]> {
        (0..self.groups.len()).map(|g| self.group(g, t)).collect()
    }

    pub(super) fn corners(&self, who: usize, t: f64, at: &[[V3; 3]]) -> [V3; 8] {
        let th = &self.things[who];
        let of = |v: &[Num]| -> V3 { [0, 1, 2].map(|i| v[i].at(t)) };
        let (pos, turn, scale) = (of(&th.pos), of(&th.turn), of(&th.scale));
        let size = th.size.as_ref().map_or([1.0; 3], |s| of(s));
        let (mut lo, mut hi) = self.bulk[who];
        if let Some(w) = th.weave.as_ref().filter(|w| w.spun.is_some()) {
            (lo, hi) = w.at(t).iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        } else if let Some(e) = &th.emit {
            let ends: Vec<V3> = [0.0, 0.5, 1.0].map(|k| { let a = e.life * k; [e.vel[0] * a, e.vel[1] * a - 0.5 * e.gravity * a * a, e.vel[2] * a] }).to_vec();
            let wide = e.spread * (0.15 + e.life) + e.size * e.grow.max(1.0) * 1.3;
            lo = [0, 1, 2].map(|c| pos[c] + ends.iter().map(|p| p[c]).fold(f32::MAX, f32::min) - wide);
            hi = [0, 1, 2].map(|c| pos[c] + ends.iter().map(|p| p[c]).fold(f32::MIN, f32::max) + wide);
        } else if th.rig.is_some() || th.wave.is_some() || th.sea.is_some() || th.sway.is_some() || th.flame.is_some() {
            let more = mul(sub(hi, lo), 0.15);
            (lo, hi) = (sub(lo, more), add(hi, more));
        }
        std::array::from_fn(|k| {
            let v = [if k & 1 == 0 { lo[0] } else { hi[0] }, if k & 2 == 0 { lo[1] } else { hi[1] }, if k & 4 == 0 { lo[2] } else { hi[2] }];
            let v = if th.emit.is_some() { v } else { add(turned([0, 1, 2].map(|c| v[c] * scale[c] * size[c]), turn), pos) };
            self.outward(who, v, at)
        })
    }

    pub(super) fn outward(&self, who: usize, v: V3, at: &[[V3; 3]]) -> V3 {
        self.things[who].inside.iter().fold(v, |v, g| {
            let [pos, turn, sc] = at[*g];
            add(turned([v[0] * sc[0], v[1] * sc[1], v[2] * sc[2]], turn), pos)
        })
    }

    fn seen(v: &View, p: V3) -> Option<[f32; 3]> {
        let d = sub(p, v.eye);
        let z = dot(d, v.fwd);
        (z > 0.05).then(|| [(dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5, (1.0 - dot(d, v.up) * v.f / z) * 0.5, z])
    }

    pub(super) fn frame_of(v: &View, corners: &[V3]) -> Option<([f32; 4], f32)> {
        let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut near = f32::MAX;
        for c in corners {
            let [x, y, z] = World::seen(v, *c)?;
            out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
            near = near.min(z);
        }
        Some((out, near))
    }

    pub(super) fn shyness(&self, t: f64, tw: &Twist) -> Vec<(usize, f32)> {
        let said = tw.said.as_ref().map_or(&self.said[..], |s| &s[..]);
        if said.is_empty() {
            return vec![];
        }
        let units: BTreeMap<usize, Vec<usize>> = (0..self.things.len()).filter(|k| (self.shy[*k] || tw.avoid.contains(k)) && self.things[*k].emit.is_none() && !self.things[*k].coarse).fold(BTreeMap::new(), |mut m, k| { m.entry(self.kin(k)).or_insert_with(Vec::new).push(k); m });
        if units.is_empty() {
            return vec![];
        }
        let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, tw);
        let at = self.at_all(t);
        units.into_values().flat_map(|all| {
            let low = all.iter().filter_map(|k| World::frame_of(&v, &self.corners(*k, t, &at))).map(|b| self.room(said, t, &b.0)).fold(1.0f32, f32::min);
            all.into_iter().map(move |k| (k, low))
        }).collect()
    }

    fn room(&self, said: &[Said], t: f64, b: &[f32; 4]) -> f32 {
        let from = said.partition_point(|s| s.t < t - 0.45);
        said[from..].iter().take_while(|s| s.t <= t + 0.45).fold(1.0f32, |low, s| {
            let weight = 1.0 - smooth(0.12, 0.42, (s.t - t).abs() as f32);
            s.boxes.iter().fold(low, |low, w| {
                let (dx, dy) = ((w[0] - b[2]).max(b[0] - w[2]).max(0.0) * self.wide, (w[1] - b[3]).max(b[1] - w[3]).max(0.0));
                let gap = dx.hypot(dy) - s.size * 0.06;
                low.min(1.0 - weight * (1.0 - smooth(0.0, s.size * 0.45, gap)))
            })
        })
    }

    pub(super) fn aside(&self, who: usize, t: f64) -> Option<(View, Vec<[V3; 3]>)> {
        (self.shy[who] && !self.said.is_empty()).then(|| (self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, &Twist::default()), self.at_all(t)))
    }

    pub(super) fn spare(&self, who: usize, t: f64, p: V3, r: f32, (v, at): &(View, Vec<[V3; 3]>)) -> f32 {
        let Some([x, y, z]) = World::seen(v, self.outward(who, p, at)) else { return 1.0 };
        let r = r * self.things[who].inside.iter().map(|g| at[*g][2].iter().copied().fold(0.0, f32::max)).product::<f32>() * v.f / z / 2.0;
        self.room(&self.said, t, &[x - r / v.aspect, y - r, x + r / v.aspect, y + r])
    }

    fn kin(&self, who: usize) -> usize {
        self.things[who].inside.iter().rfind(|g| !self.groups[**g].scenery).map_or(self.groups.len() + who, |g| *g)
    }

    fn tris(&self, t: f64, pick: &[bool], cache: Option<&Cache>) -> Vec<(usize, std::sync::Arc<Vec<Tri>>)> {
        let stamp = (t * 1000.0).round() as u64;
        let mut out = vec![];
        let mut want = pick.to_vec();
        if let Some(c) = cache.and_then(|c| c.lock().ok()) {
            for k in (0..pick.len()).filter(|k| pick[*k]) {
                if let Some(x) = c.get(&(stamp, k)) {
                    out.push((k, x.clone()));
                    want[k] = false;
                }
            }
        }
        if want.iter().any(|w| *w) {
            let mut made: Vec<Vec<Tri>> = (0..pick.len()).map(|_| vec![]).collect();
            for l in self.set_of(t, false, Some(&want)).iter() {
                made[l.who].push(Tri { p: l.p, mat: l.mat });
            }
            let made: Vec<_> = made.into_iter().enumerate().filter(|(k, _)| want[*k]).map(|(k, m)| (k, std::sync::Arc::new(m))).collect();
            if let Some(mut c) = cache.and_then(|c| c.lock().ok()) {
                made.iter().for_each(|(k, m)| { c.insert((stamp, *k), m.clone()); });
            }
            out.extend(made);
        }
        out
    }

    fn still(&self, who: usize, t: f64, v: &View, size: f32) -> bool {
        let mid = |t: f64| {
            let at = if self.things[who].inside.is_empty() { vec![] } else { self.at_all(t) };
            let c = self.corners(who, t, &at);
            World::seen(v, mul(add(c[0], c[7]), 0.5))
        };
        match (mid(t), mid(t + 0.15)) {
            (Some(a), Some(b)) => ((a[0] - b[0]) * v.aspect).hypot(a[1] - b[1]) < size * 0.08,
            _ => false,
        }
    }

    fn thin(&self, who: usize) -> bool {
        let th = &self.things[who];
        let (lo, hi) = self.bulk[who];
        let mut dims: V3 = std::array::from_fn(|i| (hi[i] - lo[i]) * (th.scale[i].at(0.0) * th.size.as_ref().map_or(1.0, |s| s[i].at(0.0))).abs());
        dims.sort_by(|a, b| b.total_cmp(a));
        dims[1] < 0.3 && dims[0] > dims[1] * 6.0
    }

    fn calm(&self, who: usize, b: &Option<([f32; 4], f32)>) -> bool {
        let th = &self.things[who];
        let share = b.as_ref().map_or(1.0, |(b, _)| (b[2].min(1.0) - b[0].max(0.0)).max(0.0) * (b[3].min(1.0) - b[1].max(0.0)).max(0.0));
        th.ground || th.endless || th.sea.is_some() || (th.coarse && share > 0.1 && !self.thin(who)) || (share >= 0.45 && matches!(th.kind, "box" | "plane" | "mountain" | "panes" | "sweep" | "curtain" | "hills" | "woods"))
    }

    fn hits(&self, s: &Said, tw: &Twist, cache: Option<&Cache>, loose: bool) -> (Vec<Hit>, Grid, Vec<bool>) {
        let v = self.view_by(s.t, 1000, (1000.0 / self.wide).round() as usize, tw);
        let at = self.at_all(s.t);
        let fades = self.fades_by(s.t, tw);
        let boxes: Vec<[f32; 4]> = s.boxes.iter().map(|b| [b[0] - s.size * 0.05 / self.wide, b[1] - s.size * 0.05, b[2] + s.size * 0.05 / self.wide, b[3] + s.size * 0.05]).collect();
        let zone = union(&boxes);
        let mut frames: Vec<Option<([f32; 4], f32)>> = vec![None; self.things.len()];
        let mut pick = vec![false; self.things.len()];
        let mut calm = vec![false; self.things.len()];
        for (k, th) in self.things.iter().enumerate().filter(|(k, _)| fades[*k] > 0.12) {
            let mut c = self.corners(k, s.t, &at);
            if let Some((_, by)) = tw.shift.as_ref().filter(|x| x.0.contains(&k)) {
                c = c.map(|p| add(p, *by));
            }
            frames[k] = World::frame_of(&v, &c);
            calm[k] = self.calm(k, &frames[k]);
            let behind = frames[k].is_none() && c.iter().all(|p| dot(sub(*p, v.eye), v.fwd) < 0.05);
            pick[k] = !behind && frames[k].is_none_or(|b| meets(&b.0, &zone)) && !(calm[k] && (th.mesh.tri.len() > 6000 || loose)) && !(loose && (th.coarse || th.emit.is_some() || th.flame.is_some())) && !(th.emit.is_some() && tw.avoid.contains(&k));
        }
        if loose {
            for k in (0..pick.len()).filter(|k| self.things[*k].inside.is_empty()) {
                pick[k] &= !frames[k].is_some_and(|(b, _)| (b[2] - b[0]) * self.wide < s.size * 1.9 && b[3] - b[1] < s.size * 1.9 && !self.still(k, s.t, &v, s.size));
            }
        }
        let cell = (s.size / 14.0).max((zone[3] - zone[1]) / 150.0);
        let step = [(cell / self.wide).max((zone[2] - zone[0]) / 260.0), cell];
        let n = [((zone[2] - zone[0]) / step[0]).ceil().max(1.0) as usize, ((zone[3] - zone[1]) / step[1]).ceil().max(1.0) as usize];
        let mut g = Grid { at: [zone[0], zone[1]], cell: step, n, inside: vec![false; n[0] * n[1]], who: vec![0; n[0] * n[1]], near: vec![0.0; n[0] * n[1]], veil: vec![(0.0, 0); n[0] * n[1]] };
        for y in 0..n[1] {
            for x in 0..n[0] {
                let p = [zone[0] + (x as f32 + 0.5) * step[0], zone[1] + (y as f32 + 0.5) * step[1]];
                g.inside[y * n[0] + x] = boxes.iter().any(|b| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3]);
            }
        }
        let mut out = vec![];
        if !(0..pick.len()).any(|k| pick[k] && !calm[k]) {
            return (out, g, calm);
        }
        for (k, all) in self.tris(s.t, &pick, cache) {
            let by = tw.shift.as_ref().filter(|x| x.0.contains(&k)).map_or([0.0; 3], |x| x.1);
            let th = &self.things[k];
            for tri in all.iter() {
                let mat = th.mesh.mats.get(tri.mat as usize).or(th.mesh.mats.first());
                let alpha = mat.map_or(1.0, |m| m.alpha) * fades[k] * if th.soft { 0.5 } else { 1.0 };
                g.lay(&v, tri.p.map(|p| add(p, by)), k as u32 + 1, alpha);
            }
        }
        let one = step[0] * self.wide * step[1] / (LETTER * s.size * s.size);
        let all = g.inside.iter().filter(|i| **i).count().max(1);
        let mut own: BTreeMap<(usize, bool), (usize, [f32; 4], f32)> = BTreeMap::new();
        for y in 0..n[1] {
            for x in 0..n[0] {
                let i = y * n[0] + x;
                let who = if g.veil[i].0 > 0.3 { Some((g.veil[i].1 as usize - 1, true)) } else { (g.who[i] > 0).then(|| (g.who[i] as usize - 1, false)) };
                let Some(who) = who.filter(|_| g.inside[i]) else { continue };
                let e = own.entry(who).or_insert((0, [f32::MAX, f32::MAX, f32::MIN, f32::MIN], 0.0));
                let p = [zone[0] + x as f32 * step[0], zone[1] + y as f32 * step[1]];
                e.0 += 1;
                e.1 = union(&[e.1, [p[0], p[1], p[0] + step[0], p[1] + step[1]]]);
                e.2 = e.2.max(g.near[i]);
            }
        }
        for ((k, veil), (cells, low, near)) in own {
            let flat = matches!(self.things[k].kind, "box" | "plane") && cells as f32 > all as f32 * 0.97;
            if calm[k] || flat {
                calm[k] = true;
                continue;
            }
            let kin: Vec<[f32; 4]> = (0..self.things.len()).filter(|j| self.kin(*j) == self.kin(k)).filter_map(|j| frames[j].map(|b| b.0)).collect();
            if self.things[k].emit.is_none() && kin.len() == 1 && ((kin[0][2] - kin[0][0]) * self.wide).min(kin[0][3] - kin[0][1]) < s.size * 0.07 && cells as f32 * one < 0.4 {
                continue;
            }
            let b = union(&kin);
            let small = self.things[k].emit.is_none() && !self.things[k].coarse && (b[2] - b[0]) * self.wide < s.size * 1.9 && b[3] - b[1] < s.size * 1.9 && !self.still(k, s.t, &v, s.size);
            out.push(Hit { who: k, letters: cells as f32 * one, small, veil, low, deep: if near > 0.0 { 1.0 / near } else { frames[k].map_or(1.0, |f| f.1) } });
        }
        (out, g, calm)
    }

    pub fn keeper(&self, said: &[Said], long: f64, tw: &Twist, on: impl Fn(f64) -> bool + Sync) -> Keep {
        let n = (long * RATE).ceil() as usize + 1;
        let mut need = [(); 4].map(|_| vec![0.0f32; n]);
        let blank = Twist { keep: Some(Keep::default()), ..tw.clone() };
        let found: Vec<Vec<(usize, f32)>> = (0..n).into_par_iter().map(|i| {
            let t = i as f64 / RATE;
            if !on(t) {
                return vec![];
            }
            said.iter().filter(|s| (s.t - t).abs() < 0.5 / RATE).filter_map(|s| {
                let u = union(&s.boxes);
                let side = side(&u);
                let past = match side { 1 => [u[0], -1.0, u[2], u[3]], 3 => [u[0], u[1], u[2], 2.0], 0 => [-1.0, u[1], u[2], u[3]], _ => [u[0], u[1], 2.0, u[3]] };
                let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, &blank);
                let at = self.at_all(t);
                let near = (0..self.things.len()).any(|k| !self.things[k].coarse && !self.things[k].ground && World::frame_of(&v, &self.corners(k, t, &at)).is_none_or(|b| meets(&b.0, &past)));
                if !near {
                    return None;
                }
                let cache: Cache = Default::default();
                let bad = |q: f32| {
                    let mut k = Keep::default();
                    k.0[side] = vec![q];
                    let hits = self.hits(s, &Twist { keep: Some(k), ..tw.clone() }, Some(&cache), true).0;
                    hits.iter().filter(|h| !h.small && !h.veil).map(|h| h.letters).sum::<f32>() > 0.04
                };
                if !bad(0.0) || bad(MOST) {
                    return None;
                }
                let (mut lo, mut hi) = (0.0, MOST);
                for _ in 0..5 {
                    let mid = (lo + hi) / 2.0;
                    if bad(mid) { lo = mid } else { hi = mid }
                }
                Some((side, (hi + 0.012).min(MOST)))
            }).collect()
        }).collect();
        for (i, f) in found.into_iter().enumerate() {
            f.into_iter().for_each(|(side, q)| need[side][i] = need[side][i].max(q));
        }
        let r = 9isize;
        Keep(need.map(|q| {
            if q.iter().all(|v| *v == 0.0) {
                return vec![];
            }
            let g = |q: &[f32], i: isize| q[i.clamp(0, n as isize - 1) as usize];
            let wide: Vec<f32> = (0..n as isize).map(|i| (-r..=r).map(|k| g(&q, i + k)).fold(0.0, f32::max)).collect();
            (0..n as isize).map(|i| {
                let (s, w) = (-r..=r).fold((0.0, 0.0), |(s, w), k| { let a = 0.5 + 0.5 * (k as f32 / (r as f32 + 1.0) * std::f32::consts::PI).cos(); (s + a * g(&wide, i + k), w + a) });
                s / w
            }).collect()
        }))
    }

    pub(super) fn told(&self, things: &[usize], small: bool) -> String {
        let one = things[0];
        let line = |k: usize| line_of(&self.things[k].head).map_or(String::new(), |l| format!(", line {l}"));
        let looks = |k: usize| format!("{}{}", self.things[k].kind, self.things[k].tone);
        let name = |k: usize| self.props.iter().filter(|p| p.named && p.who.contains(&k)).min_by_key(|p| p.who.len());
        if small && things.len() > 1 {
            let ids: BTreeSet<&str> = things.iter().filter_map(|k| name(*k)).map(|p| p.name.as_str()).collect();
            let ids: Vec<&str> = ids.into_iter().collect();
            let own = if ids.is_empty() { String::new() } else { format!("{}{}: ", ids.iter().take(4).copied().collect::<Vec<_>>().join(" "), if ids.len() > 4 { " …" } else { "" }) };
            let kind = if self.things[one].kind == "leaf" { "leaves".to_string() } else { format!("{}s", self.things[one].kind) };
            let lines: BTreeSet<usize> = things.iter().filter_map(|k| line_of(&self.things[*k].head)).collect();
            let more = if lines.len() > 1 { format!("; all: lines {}{}", lines.iter().take(8).map(|l| l.to_string()).collect::<Vec<_>>().join(", "), if lines.len() > 8 { " …" } else { "" }) } else { String::new() };
            return format!("{} moving {kind} ({own}one is the {}{}{more})", things.len(), looks(one), line(one));
        }
        if self.things[one].coarse {
            return match &self.pieces[one] {
                Some(p) => format!("the {p} of the ready place"),
                None => format!("the {} of the ready place", looks(one)),
            };
        }
        match name(one) {
            Some(p) if p.who.len() == 1 => format!("{} ({}{})", p.name, looks(one), line(one)),
            Some(p) => format!("{} (its {}{})", p.name, looks(one), line(one)),
            None => format!("the {}{}", looks(one), line(one).replacen(", ", " in ", 1)),
        }
    }

    pub fn fronts(&self, t: f64, tw: &Twist) -> Vec<Front> {
        let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, tw);
        let main: BTreeSet<usize> = match self.shots.iter().rposition(|s| t >= s.at).or((!self.shots.is_empty()).then_some(0)) {
            Some(k) => self.shots[k].keys.iter().flatten().copied().collect(),
            None => self.lead().map_or(vec![], |p| self.props[p].who.clone()).into_iter().collect(),
        };
        let at = self.at_all(t);
        let fades = self.fades_by(t, tw);
        let deep = |k: usize| self.corners(k, t, &at).map(|p| dot(sub(p, v.eye), v.fwd));
        let (near, far) = main.iter().filter(|k| fades[**k] > 0.12).flat_map(|k| deep(*k)).fold((f32::MAX, f32::MIN), |a, z| (a.0.min(z), a.1.max(z)));
        if near >= far || far < 0.05 {
            return vec![];
        }
        let near = near.max(0.05);
        let own: BTreeSet<usize> = main.iter().map(|k| self.kin(*k)).collect();
        let mut pick = vec![false; self.things.len()];
        for (k, th) in self.things.iter().enumerate() {
            pick[k] = fades[k] > 0.5 && th.emit.is_none() && th.flame.is_none() && !th.soft && !deep(k).iter().all(|z| *z < 0.05);
        }
        let n = [80usize, (80.0 / self.wide).round().max(8.0) as usize];
        let blank = || Grid { at: [0.0; 2], cell: [1.0 / n[0] as f32, 1.0 / n[1] as f32], n, inside: vec![], who: vec![0; n[0] * n[1]], near: vec![0.0; n[0] * n[1]], veil: vec![(0.0, 0); n[0] * n[1]] };
        let (mut g, mut m) = (blank(), blank());
        for l in self.set_of(t, false, Some(&pick)).iter() {
            let mat = self.things[l.who].mesh.mats.get(l.mat as usize).or(self.things[l.who].mesh.mats.first());
            let alpha = mat.map_or(1.0, |m| m.alpha) * fades[l.who];
            g.lay(&v, l.p, l.who as u32 + 1, alpha);
            if main.contains(&l.who) {
                m.lay(&v, l.p, l.who as u32 + 1, alpha);
            }
        }
        let body = m.who.iter().filter(|w| **w > 0).count().max(1) as f32;
        let all = (n[0] * n[1]) as f32;
        let mut found: BTreeMap<usize, Front> = BTreeMap::new();
        for i in 0..g.who.len() {
            let Some(k) = (g.who[i] as usize).checked_sub(1) else { continue };
            let z = 1.0 / g.near[i];
            let th = &self.things[k];
            if main.contains(&k) || own.contains(&self.kin(k)) || th.ground || th.endless || th.sea.is_some() {
                continue;
            }
            let over = m.who[i] > 0 && m.near[i] < g.near[i] * 0.98;
            if !over && z > near * 0.75 {
                continue;
            }
            let piece = if th.coarse { self.things.iter().position(|o| o.coarse && o.kind == th.kind).unwrap_or(k) + 1_000_000 } else { self.piece(k) };
            let e = found.entry(piece).or_insert(Front { piece, who: k, share: 0.0, hides: 0.0 });
            e.share += 1.0 / all;
            e.hides += over as u8 as f32 / body;
        }
        found.into_values().collect()
    }

    pub fn fronted(&self, limbs: &[(String, String)], long: f64) -> Vec<String> {
        const PART: f32 = 0.05;
        let of = |id: &str| self.props.iter().find(|p| p.named && p.name == id).map(|p| &p.who);
        let step = 0.1;
        let mut out = vec![];
        for (limb, head) in limbs {
            let (Some(a), Some(b)) = (of(limb), of(head)) else { continue };
            let all: Vec<f32> = (0..(long / step) as usize).into_par_iter().map(|k| self.before(a, b, k as f64 * step)).collect();
            let mut runs: Vec<(f64, f64, f32)> = vec![];
            for (k, v) in all.iter().enumerate().filter(|v| *v.1 >= PART) {
                let t = k as f64 * step;
                match runs.last_mut().filter(|r| t - r.1 < step * 2.5) {
                    Some(r) => (r.1, r.2) = (t, r.2.max(*v)),
                    None => runs.push((t, t, *v)),
                }
            }
            runs.retain(|r| r.1 - r.0 > step * 0.5);
            if !runs.is_empty() {
                let most = runs.iter().map(|r| r.2).fold(0.0, f32::max);
                let more = if runs.len() > 5 { format!(" and {} more times", runs.len() - 5) } else { String::new() };
                out.push(format!("  {limb}  covers {head} for the camera from {}{more}: {:.0}% of it at most", runs.iter().take(5).map(|r| format!("{:.1} to {:.1} s", r.0, r.1)).collect::<Vec<_>>().join(", "), most * 100.0));
            }
        }
        out
    }

    fn before(&self, limb: &[usize], head: &[usize], t: f64) -> f32 {
        let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, &Twist::default());
        let at = self.at_all(t);
        let mut lo = [f32::MAX; 2];
        let mut hi = [f32::MIN; 2];
        for p in head.iter().flat_map(|k| self.corners(*k, t, &at)) {
            let d = sub(p, v.eye);
            let z = dot(d, v.fwd);
            if z < 0.05 {
                return 0.0;
            }
            let s = [(dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5, (1.0 - dot(d, v.up) * v.f / z) * 0.5];
            (0..2).for_each(|i| (lo[i], hi[i]) = (lo[i].min(s[i]), hi[i].max(s[i])));
        }
        (0..2).for_each(|i| (lo[i], hi[i]) = (lo[i].max(0.0), hi[i].min(1.0)));
        if hi[0] - lo[0] < 1e-4 || hi[1] - lo[1] < 1e-4 {
            return 0.0;
        }
        let n = [40usize; 2];
        let blank = || Grid { at: lo, cell: [0, 1].map(|i| (hi[i] - lo[i]) / n[i] as f32), n, inside: vec![], who: vec![0; n[0] * n[1]], near: vec![0.0; n[0] * n[1]], veil: vec![(0.0, 0); n[0] * n[1]] };
        let (mut face, mut arm) = (blank(), blank());
        let fades = self.fades(t);
        let pick: Vec<bool> = (0..self.things.len()).map(|k| fades[k] > 0.5 && (limb.contains(&k) || head.contains(&k))).collect();
        for l in self.set_of(t, false, Some(&pick)).iter() {
            if limb.contains(&l.who) { arm.lay(&v, l.p, 1, 1.0) } else { face.lay(&v, l.p, 1, 1.0) }
        }
        let all = face.who.iter().filter(|w| **w > 0).count().max(1);
        (0..face.who.len()).filter(|i| face.who[*i] > 0 && arm.who[*i] > 0 && arm.near[*i] > face.near[*i]).count() as f32 / all as f32
    }

    pub fn stops(&self, from: f64, to: f64, tw: &Twist) -> Vec<Stop> {
        let step = 0.2;
        let all: Vec<(f64, Vec<Front>)> = (0..((to - from) / step).ceil() as usize).into_par_iter().map(|k| { let t = from + k as f64 * step; (t, self.fronts(t, tw)) }).collect();
        let mut out: Vec<Stop> = vec![];
        for (t, found) in all {
            for f in found.into_iter().filter(|f| f.share >= BLOCKS || (f.hides >= HIDES && self.things[f.who].coarse)) {
                match out.iter_mut().find(|s| s.piece == f.piece && t - s.to < step * 3.5) {
                    Some(s) => {
                        s.to = t + step;
                        if f.share > s.share {
                            (s.who, s.share) = (f.who, f.share);
                        }
                        s.hides = s.hides.max(f.hides);
                    }
                    None => out.push(Stop { piece: f.piece, who: f.who, share: f.share, hides: f.hides, from: t, to: t + step }),
                }
            }
        }
        out.retain(|s| s.to - s.from > step * 1.5);
        out
    }

    pub fn told_of(&self, stop: &Stop) -> String {
        self.told(&[stop.who], false)
    }

    pub fn faults(&self, said: &[Said], step: f64, tw: &Twist) -> Vec<Fault> {
        let all: Vec<Vec<Hit>> = said.par_iter().map(|s| self.hits(s, tw, None, false).0).collect();
        let mut keyed: BTreeMap<(usize, String), Vec<(f64, f32, Vec<&Hit>)>> = BTreeMap::new();
        for (s, hits) in said.iter().zip(&all) {
            for h in hits {
                let th = &self.things[h.who];
                if (h.small || th.kind == "leaf") && h.letters < 0.16 {
                    continue;
                }
                let key = if h.small || th.kind == "leaf" { format!("~{} {}", th.kind, th.bulky) } else {
                    let name = if th.coarse { None } else { self.props.iter().filter(|p| p.named && p.who.contains(&h.who)).min_by_key(|p| p.who.len()).map(|p| p.name.clone()) };
                    name.unwrap_or(format!("{} {}{}", self.kin(h.who), if th.coarse { th.kind } else { "" }, if h.veil { "veil" } else { "" }))
                };
                let runs = keyed.entry((s.who, key)).or_default();
                match runs.last_mut().filter(|r| r.0 == s.t) {
                    Some(r) => { r.1 += h.letters; r.2.push(h) }
                    None => runs.push((s.t, h.letters, vec![h])),
                }
            }
        }
        let mut out: Vec<Fault> = vec![];
        for ((who, key), at) in keyed {
            let gang = key.starts_with('~');
            let mut runs: Vec<&[(f64, f32, Vec<&Hit>)]> = vec![];
            let mut from = 0;
            for i in 1..=at.len() {
                if i == at.len() || (!gang && at[i].0 - at[i - 1].0 > 0.5) {
                    runs.push(&at[from..i]);
                    from = i;
                }
            }
            for run in runs {
                let Some(worst) = run.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                let veil = worst.2.iter().all(|h| h.veil);
                let secs = run.iter().filter(|r| r.1 >= 0.1).count() as f64 * step;
                let mut sum: BTreeMap<usize, f32> = BTreeMap::new();
                run.iter().flat_map(|r| &r.2).for_each(|h| *sum.entry(h.who).or_default() += h.letters);
                let mut things: Vec<usize> = sum.keys().copied().collect();
                things.sort_by(|a, b| sum[b].total_cmp(&sum[a]));
                let bad = if veil { worst.1 >= 0.7 && secs >= 0.4 } else if gang { worst.1 >= 0.25 && secs >= if things.len() > 1 { 0.25 } else { 0.45 } } else { (worst.1 >= 0.3 && secs >= 0.25) || (worst.1 >= 0.12 && secs >= 0.8) };
                if !bad {
                    continue;
                }
                let main = worst.2.iter().max_by(|a, b| a.letters.total_cmp(&b.letters)).map_or(1.0, |h| h.deep);
                let low = union(&run.iter().flat_map(|r| r.2.iter().map(|h| h.low)).collect::<Vec<_>>());
                out.push(Fault { who, from: run[0].0, to: run[run.len() - 1].0 + step, secs, letters: worst.1, at: worst.0, small: gang && worst.2.iter().any(|h| h.small), veil, named: self.told(&things, gang), key: key.clone(), things, low, deep: main });
            }
        }
        out.sort_by(|a, b| a.who.cmp(&b.who).then(b.letters.total_cmp(&a.letters)));
        let mut joined: Vec<Fault> = vec![];
        for f in out {
            let gang = f.key.starts_with('~');
            match joined.iter_mut().find(|g| g.who == f.who && !gang && !g.key.starts_with('~') && g.veil == f.veil && self.things[g.things[0]].coarse == self.things[f.things[0]].coarse && f.from < g.to + 0.3 && f.to > g.from - 0.3) {
                Some(g) => {
                    (g.from, g.to) = (g.from.min(f.from), g.to.max(f.to));
                    g.secs = g.secs.max(f.secs);
                    g.low = union(&[g.low, f.low]);
                    g.things.extend(&f.things);
                    if g.named.matches(", also ").count() < 1 && !g.named.contains(f.named.split(" (").next().unwrap_or("")) {
                        g.named += &format!(", also {}", f.named);
                    }
                }
                None => joined.push(f),
            }
        }
        joined.sort_by(|a, b| a.from.total_cmp(&b.from));
        joined
    }

    pub fn shows(&self, f: &Fault, said: &[Said]) -> bool {
        let Some(s) = said.iter().find(|s| s.who == f.who && (s.t - f.at).abs() < 1e-6) else { return true };
        let (hits, g, _) = self.hits(s, &Twist::default(), None, false);
        let own: BTreeSet<u32> = hits.iter().filter(|h| f.things.contains(&h.who)).map(|h| h.who as u32 + 1).collect();
        let k = 260.0 / self.wide.max(1.0);
        let (w, h) = ((k * self.wide).round().max(8.0) as usize, k.round().max(8.0) as usize);
        let px = self.sketch(s.t, w, h);
        let (mut a, mut b, mut all) = (vec![], vec![], vec![]);
        for y in 0..g.n[1] {
            for x in 0..g.n[0] {
                let i = y * g.n[0] + x;
                if !g.inside[i] {
                    continue;
                }
                let p = [g.at[0] + (x as f32 + 0.5) * g.cell[0], g.at[1] + (y as f32 + 0.5) * g.cell[1]];
                if !(0.0..1.0).contains(&p[0]) || !(0.0..1.0).contains(&p[1]) {
                    continue;
                }
                let o = ((p[1] * h as f32) as usize * w + (p[0] * w as f32) as usize) * 4;
                let c = [px[o] as f32, px[o + 1] as f32, px[o + 2] as f32];
                let who = if g.veil[i].0 > 0.3 { g.veil[i].1 } else { g.who[i] };
                all.push(c);
                if own.contains(&who) { a.push(c) } else { b.push(c) }
            }
        }
        let mean = |v: &[V3]| mul(v.iter().fold([0.0; 3], |s, c| add(s, *c)), 1.0 / v.len().max(1) as f32);
        let spread = |v: &[V3]| { let m = mean(v); (v.iter().map(|c| { let d = sub(*c, m); dot(d, d) }).sum::<f32>() / v.len().max(1) as f32).sqrt() };
        if a.is_empty() {
            return true;
        }
        let d = sub(mean(&a), mean(&b));
        if f.veil {
            return b.len() < 5 || d.iter().any(|v| v.abs() > 12.0);
        }
        (b.len() > 4 && d.iter().any(|v| v.abs() > 20.0)) || spread(&a) > 26.0 || (b.len() <= 4 && spread(&all) > 14.0)
    }

    fn whole(&self, tw: &Twist, long: f64) -> f32 {
        let at: Vec<f32> = (0..12).into_par_iter().map(|i| {
            let t = (i as f64 + 0.5) / 12.0 * long;
            let v = self.view_by(t, 1000, (1000.0 / self.wide).round() as usize, tw);
            let (mut sum, mut n) = (0.0, 0.0);
            let who: BTreeSet<usize> = self.props.iter().filter(|p| p.named).chain(self.props.iter()).take(60).flat_map(|p| p.who.iter().copied()).collect();
            let groups = self.at_all(t);
            for k in who {
                for c in self.corners(k, t, &groups) {
                    n += 1.0;
                    sum += World::seen(&v, c).is_some_and(|p| p[0] > 0.0 && p[1] > 0.0 && p[0] < 1.0 && p[1] < 1.0) as u8 as f32;
                }
            }
            sum / f32::max(n, 1.0)
        }).collect();
        at.iter().sum::<f32>() / 12.0
    }

    pub fn offers(&self, f: &Fault, count: usize, said: &[Said], step: f64, info: &[Info], long: f64, (w, h): (f64, f64), kept: &std::cell::OnceCell<Pulled>) -> Vec<String> {
        let cache: Cache = Default::default();
        let own: Vec<&Said> = said.iter().filter(|s| s.who == f.who).collect();
        let window: Vec<&Said> = own.iter().copied().filter(|s| s.t > f.from - 0.35 && s.t < f.to + 0.35).collect();
        let few: Vec<Said> = {
            let k = window.len().div_ceil(9).max(1);
            window.iter().enumerate().filter(|(i, s)| i % k == 0 || (s.t - f.at).abs() < 1e-6).map(|(_, s)| (*s).clone()).collect()
        };
        let clean = |tw: &Twist, few: &[Said]| few.par_iter().all(|s| self.hits(s, tw, Some(&cache), false).0.iter().filter(|h| h.small == f.small && h.veil == f.veil).map(|h| h.letters).sum::<f32>() < 0.1);
        let frees = |left: &[Fault]| left.len() < count && !left.iter().any(|g| g.who == f.who && g.from < f.to && g.to > f.from && g.veil == f.veil && (g.key == f.key || g.things.iter().any(|k| f.things.contains(k))));
        let sure = |tw: &Twist, all: &[Said]| frees(&self.faults(all, step, tw));
        let shown = std::cell::OnceCell::new();
        let holds = |tw: &Twist| self.whole(tw, long) > *shown.get_or_init(|| self.whole(&Twist::default(), long)) - 0.04;
        let mut scene: Vec<String> = vec![];
        let mut words: Vec<String> = vec![];
        let tag = |k: usize| { let th = &self.things[k]; format!("<{}>", th.head.split_whitespace().next().unwrap_or("mesh")) };
        let zone = union(&window.iter().flat_map(|s| s.boxes.iter().copied()).collect::<Vec<_>>());
        let side = side(&zone);
        let (first, last) = (own.first().map_or(0.0, |s| s.t), own.last().map_or(0.0, |s| s.t + step));
        let many = f.things.len() > 1;
        if f.key.starts_with('~') || self.things[f.things[0]].emit.is_some() {
            let kind = self.things[f.things[0]].kind;
            let same: Vec<usize> = (0..self.things.len()).filter(|k| f.things.contains(k) || (f.key.starts_with('~') && self.things[*k].kind == kind && self.things[*k].bulky == self.things[f.things[0]].bulky && !self.things[*k].coarse)).collect();
            let tw = Twist { avoid: same, said: Some(std::sync::Arc::new(said.to_vec())), ..Default::default() };
            if !f.things.iter().all(|k| self.shy[*k]) && clean(&tw, &few) && sure(&tw, said) {
                scene.push(format!("add avoid=\"words\" to {} {} (or to the <group> that holds {}): near the words {} out and {} back after them", if many { "each of these" } else { "this" }, tag(f.things[0]), if many { "them" } else { "it" }, if many { "they fade" } else { "it fades" }, if many { "come" } else { "comes" }));
            }
            if self.things[f.things[0]].emit.is_none() && !self.things[f.things[0]].coarse {
                let unit = 2.0 * f.deep / self.view_by(f.at, 1000, 1000, &Twist::default()).f;
                for k in [0.06, 0.1, 0.16, 0.22, 0.3] {
                    let d = (unit * k * 20.0).round().max(1.0) / 20.0 * if side == 3 { 1.0 } else { -1.0 };
                    let tw = Twist { shift: Some((f.things.clone(), [0.0, d, 0.0])), ..Default::default() };
                    if clean(&tw, &few) && sure(&tw, said) {
                        words.push(format!("move {} path {} by {}, if nothing else hangs on it (the second number of pos)", if many { "their" } else { "its" }, if d < 0.0 { "down" } else { "up" }, tidy(d.abs() as f64, 2)));
                        break;
                    }
                }
            }
        }
        if self.things[f.things[0]].coarse {
            let shy = self.shy[f.things[0]];
            let tw = Twist { gone: self.left_out(said, &|_| true), ..Default::default() };
            if shy && let Some(p) = &self.pieces[f.things[0]] {
                let tw = Twist { gone: (0..self.things.len()).filter(|k| self.pieces[*k].as_ref() == Some(p)).collect(), ..Default::default() };
                if sure(&tw, said) {
                    scene.push(format!("add {p} to without=\"…\" on the <set>: avoid=\"words\" is there and does not catch it"));
                }
            }
            if !shy && !tw.gone.is_empty() && sure(&tw, said) {
                scene.push("add avoid=\"words\" to the <set>: what of the place would stand behind the words is left out".to_string());
            }
        }
        if scene.is_empty() && words.is_empty() {
            if first > 0.2 && f.from <= first + 0.35 && f.to - first <= 0.9 {
                let at = ((f.to + 0.04) * 10.0).ceil() / 10.0;
                let kept: Vec<Said> = said.iter().filter(|s| s.who != f.who || s.t >= at).cloned().collect();
                if last - at >= 1.3 && sure(&Twist::default(), &kept) {
                    scene.push(format!("let the words come later, when it has passed: at=\"{}s\"", tidy(at, 1)));
                }
            } else if f.to >= last - 0.35 && last - f.from <= 0.9 && last < long - 0.3 {
                let to = ((f.from - 0.04) * 10.0).floor() / 10.0;
                let kept: Vec<Said> = said.iter().filter(|s| s.who != f.who || s.t < to).cloned().collect();
                if to - first >= 1.3 && sure(&Twist::default(), &kept) {
                    scene.push(format!("take the words away before it comes: until=\"{}s\"", tidy(to, 1)));
                }
            }
            if scene.is_empty() && self.clear.is_none() && !self.shots.iter().any(|s| s.clear) {
                let all = kept.get_or_init(|| {
                    let mut tw = Twist::default();
                    if !self.shots.is_empty() {
                        let mut mine = self.shots.clone();
                        mine.iter_mut().for_each(|s| s.auto = Some(Auto::Any));
                        tw.shots = Some(World::framed(said, &mine));
                    }
                    let keep = self.keeper(said, long, &tw, |_| true);
                    tw.keep = Some(keep);
                    Pulled { left: self.faults(said, step, &tw), holds: holds(&tw), tw }
                });
                if all.holds && frees(&all.left) && clean(&all.tw, &few) {
                    scene.push(format!("add clear=\"words\" to {}: the camera then keeps back as far as the words need", if self.shots.is_empty() { "the <world>" } else { "every <shot>" }));
                }
            }
            if scene.is_empty() && !self.shots.is_empty() {
                scene.extend(self.reshot(f, side, &|tw| clean(tw, &few) && sure(tw, said) && holds(tw)));
            }
            if scene.is_empty() && self.shots.is_empty() {
                scene.extend(self.lifted(f, side, long, &|tw| clean(tw, &few) && sure(tw, said) && holds(tw)));
            }
        }
        if let Some(i) = info.get(f.who).filter(|_| words.is_empty()) {
            let tall = zone[3] - zone[1];
            let mut tries: Vec<(f32, f32)> = (1..=26).flat_map(|k| [k as f32 * 0.02, k as f32 * -0.02]).map(|d| (0.0, d)).collect();
            if zone[2] - zone[0] < 0.6 {
                tries.extend((1..=20).flat_map(|k| [k as f32 * 0.025, k as f32 * -0.025]).map(|d| (d, 0.0)));
                tries.sort_by(|a, b| (a.0.abs() * self.wide + a.1.abs()).total_cmp(&(b.0.abs() * self.wide + b.1.abs())));
            }
            let all = union(&own.iter().flat_map(|s| s.boxes.iter().copied()).collect::<Vec<_>>());
            let edge = if w < h { [0.035, 0.04] } else { [0.03, 0.03] };
            let moved = |s: &Said, k: f32, d: [f32; 2]| {
                let (cx, ey) = ((all[0] + all[2]) / 2.0, if side == 3 { all[3] } else { all[1] });
                Said { size: s.size * k, boxes: s.boxes.iter().map(|b| [cx + (b[0] - cx) * k + d[0], ey + (b[1] - ey) * k + d[1], cx + (b[2] - cx) * k + d[0], ey + (b[3] - ey) * k + d[1]]).collect(), ..s.clone() }
            };
            let alone = |b: &[f32; 4]| !said.iter().any(|s| s.who != f.who && s.t >= first - 1e-6 && s.t < last && s.boxes.iter().any(|o| meets(b, o)));
            let quick: Vec<Said> = { let k = own.len().div_ceil(14).max(1); own.iter().enumerate().filter(|(i, _)| i % k == 0).map(|(_, s)| (*s).clone()).chain(few.iter().cloned()).collect() };
            let place = |k: f32, dx: f32, dy: f32| -> bool {
                let b = moved(&Said { t: 0.0, who: 0, size: 1.0, boxes: vec![all] }, k, [dx, dy]).boxes[0];
                if (b[0] < edge[0] && dx < 0.0) || (b[2] > 1.0 - edge[0] && dx > 0.0) || b[1] < edge[1] || b[3] > 1.0 - edge[1] || !alone(&b) {
                    return false;
                }
                let q: Vec<Said> = quick.iter().map(|s| moved(s, k, [dx, dy])).collect();
                if !clean(&Twist::default(), &q) {
                    return false;
                }
                let kept: Vec<Said> = said.iter().map(|s| if s.who == f.who { moved(s, k, [dx, dy]) } else { s.clone() }).collect();
                sure(&Twist::default(), &kept)
            };
            if i.free {
                if let Some((dx, dy)) = tries.into_iter().find(|d| place(1.0, d.0, d.1)) {
                    let (left, top) = (i.place[0] + dx as f64 * w, i.place[1] + dy as f64 * h);
                    words.push(if dx == 0.0 { format!("put the words {:.0} px {}, with top: {top:.0}px", (dy.abs() as f64) * h, if dy > 0.0 { "lower" } else { "higher" }) } else { format!("put the words {:.0} px to the {}, with left: {left:.0}px", (dx.abs() as f64) * w, if dx > 0.0 { "right" } else { "left" }) });
                } else if i.fit && let Some(k) = [0.9f32, 0.8, 0.7].into_iter().find(|k| place(*k, 0.0, 0.0)) && tall > 0.0 {
                    let [x, y, bw, bh] = i.place;
                    let k = k as f64;
                    let mid = (all[0] + all[2]) as f64 / 2.0 * w;
                    let foot = if side == 3 { all[3] } else { all[1] } as f64 * h;
                    words.push(format!("make the words {:.0}% as large: left: {:.0}px; top: {:.0}px; width: {:.0}px; height: {:.0}px", k * 100.0, mid + (x - mid) * k, foot + (y - foot) * k, bw * k, bh * k));
                }
            }
        }
        scene.into_iter().take(1).chain(words.into_iter().take(1)).collect()
    }

    fn reshot(&self, f: &Fault, side: usize, good: &dyn Fn(&Twist) -> bool) -> Option<String> {
        let k = self.shots.iter().rposition(|s| f.at >= s.at).unwrap_or(0);
        let s = &self.shots[k];
        let name = if self.shots.len() == 1 { "the <shot>".to_string() } else { format!("the <shot> that starts at {} s", tidy(s.at, 1)) };
        let with = |change: &dyn Fn(&mut Shot)| {
            let mut all = self.shots.clone();
            change(&mut all[k]);
            Twist { shots: Some(all), ..Default::default() }
        };
        let free = if side < 2 { s.free[side] - 0.02 } else { 0.98 - s.free[side] };
        for d in [0.04, 0.08, 0.13, 0.2] {
            let now = ((free.max(0.05) + d) * 100.0).round() / 100.0;
            if now > 0.6 {
                break;
            }
            let tw = with(&|s| s.free[side] = if side < 2 { now + 0.02 } else { 0.98 - now });
            if good(&tw) {
                return Some(format!("give {name} clear=\"{} {:.0}%\"", ["left", "top", "right", "bottom"][side], now * 100.0));
            }
        }
        if let Num::Still(h) = s.height {
            for d in [4.0f32, -4.0, 8.0, -8.0, 14.0, -14.0, 20.0] {
                let now = (h + d).clamp(2.0, 80.0);
                if good(&with(&|s| s.height = Num::Still(now))) {
                    return Some(format!("give {name} height=\"{}\"", tidy(now as f64, 1)));
                }
            }
        }
        if let Num::Still(a) = s.angle {
            for d in [8.0f32, -8.0, 16.0, -16.0, 28.0, -28.0] {
                if good(&with(&|s| s.angle = Num::Still(a + d))) {
                    return Some(format!("give {name} angle=\"{}\"", tidy((a + d) as f64, 1)));
                }
            }
        }
        for m in [0.9f32, 0.8, 0.7] {
            let now = (s.fill * m * 100.0).round() / 100.0;
            if good(&with(&|s| s.fill = now)) {
                return Some(format!("give {name} fill=\"{}\"", tidy(now as f64, 2)));
            }
        }
        None
    }

    fn lifted(&self, f: &Fault, side: usize, long: f64, good: &dyn Fn(&Twist) -> bool) -> Option<String> {
        let v = self.view_by(f.at, 1000, 1000, &Twist::default());
        let unit = 2.0 * f.deep / v.f;
        let sign = if side == 3 { -1.0 } else { 1.0 };
        let deep = (if side == 3 { 1.0 - f.low[1] } else { f.low[3] }).max(0.02);
        for m in [0.35f32, 0.6, 0.85, 1.1, 1.5, 2.0, -0.35, -0.7, -1.1] {
            let course = if m * sign < 0.0 { "lower" } else { "raise" };
            let d = ((unit * m.abs() * deep * 20.0).round().max(1.0) / 20.0 * sign * m.signum()) as f64;
            if good(&Twist { lift: Some(Num::Still(d as f32)), ..Default::default() }) {
                return Some(format!("{course} the camera: add {} to the second number of both camera and look", tidy(d, 2)));
            }
            let (a, b) = (((f.from - 0.9) * 10.0).floor() / 10.0, ((f.from - 0.1) * 10.0).floor() / 10.0);
            let (c, e) = (((f.to + 0.1) * 10.0).ceil() / 10.0, ((f.to + 0.9) * 10.0).ceil() / 10.0);
            let (come, go) = (b > 0.1, c < long - 0.1);
            let path = match (come, go) {
                (true, true) => format!("{}*(ramp(t, {a:.1}, {b:.1}) - ramp(t, {c:.1}, {e:.1}))", tidy(d, 2)),
                (true, false) => format!("{}*ramp(t, {a:.1}, {b:.1})", tidy(d, 2)),
                (false, true) => format!("{}*(1 - ramp(t, {c:.1}, {e:.1}))", tidy(d, 2)),
                _ => continue,
            };
            let Some(lift) = nums(&format!("{{{path}}}"), 1, 0.0).ok().map(|mut v| v.remove(0)) else { continue };
            if good(&Twist { lift: Some(lift), ..Default::default() }) {
                return Some(format!("{course} the camera for that time: add {path} to the second number of both camera and look"));
            }
        }
        if let Num::Still(fov) = self.fov {
            for d in [2.0f32, 4.0, 7.0, 10.0, 14.0] {
                if good(&Twist { fov: Some(fov + d), ..Default::default() }) {
                    return Some(format!("give the <world> fov=\"{}\"", tidy((fov + d) as f64, 1)));
                }
            }
        }
        None
    }
}

impl Grid {
    fn lay(&mut self, v: &View, p: [V3; 3], who: u32, alpha: f32) {
        if alpha < 0.06 {
            return;
        }
        let near = 0.05f32;
        let cam = p.map(|p| { let d = sub(p, v.eye); [dot(d, v.right), dot(d, v.up), dot(d, v.fwd)] });
        if cam.iter().all(|c| c[2] < near) {
            return;
        }
        let mut poly = [[0.0f32; 3]; 4];
        let mut n = 0;
        for i in 0..3 {
            let (a, b) = (cam[i], cam[(i + 1) % 3]);
            if a[2] >= near {
                poly[n] = a;
                n += 1;
            }
            if (a[2] >= near) != (b[2] >= near) && n < 4 {
                poly[n] = add(a, mul(sub(b, a), (near - a[2]) / (b[2] - a[2])));
                n += 1;
            }
        }
        let s: [V3; 4] = std::array::from_fn(|k| if k < n { let c = poly[k]; [((c[0] * v.f / v.aspect / c[2] + 1.0) * 0.5 - self.at[0]) / self.cell[0], ((1.0 - c[1] * v.f / c[2]) * 0.5 - self.at[1]) / self.cell[1], 1.0 / c[2]] } else { [0.0; 3] });
        if (0..2).any(|i| s[..n].iter().all(|p| p[i] < 0.0) || s[..n].iter().all(|p| p[i] > self.n[i] as f32)) {
            return;
        }
        for k in 1..n.saturating_sub(1) {
            let (a, b, c) = (s[0], s[k], s[k + 1]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let low = |i: usize| (a[i].min(b[i]).min(c[i]) - 0.5).ceil().max(0.0) as usize;
            let high = |i: usize| ((a[i].max(b[i]).max(c[i]) - 0.5).floor() + 1.0).clamp(0.0, self.n[i] as f32) as usize;
            for y in low(1)..high(1) {
                for x in low(0)..high(0) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let u = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) / area;
                    let w = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area;
                    if u < 0.0 || w < 0.0 || u + w > 1.0 {
                        continue;
                    }
                    let i = y * self.n[0] + x;
                    let z = a[2] + (b[2] - a[2]) * u + (c[2] - a[2]) * w;
                    if alpha < 0.6 {
                        let e = &mut self.veil[i];
                        *e = (1.0 - (1.0 - e.0) * (1.0 - alpha * 0.6), who);
                    } else if z > self.near[i] {
                        (self.near[i], self.who[i]) = (z, who);
                    }
                }
            }
        }
    }
}

thread_local! {
    static SOURCE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub fn source(src: &str) {
    SOURCE.with_borrow_mut(|s| *s = src.to_string());
}

fn line_of(head: &str) -> Option<usize> {
    let parts: Vec<&str> = head.split("\" ").map(|p| p.trim().trim_start_matches(|c: char| c != ' ').trim()).chain(head.split("\" ").skip(1)).map(|p| p.trim_end_matches('"')).filter(|p| p.contains("=\"") && !p.ends_with("=\"")).collect();
    if parts.is_empty() {
        return None;
    }
    SOURCE.with_borrow(|s| {
        s.lines().enumerate().map(|(i, l)| (i + 1, parts.iter().filter(|p| l.contains(&format!("{p}\""))).map(|p| p.len().min(24) + 6).sum::<usize>())).filter(|x| x.1 >= 24).min_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))).map(|x| x.0)
    })
}
