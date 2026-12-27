use std::collections::BTreeSet;

use super::way::reach;
use super::{V3, World, add, dot, mul, sub};

const DROP: f64 = 0.3;
const SOON: f64 = 0.1;
const FAST: f64 = 3.5;
const PULL: f64 = 9.81;
const LATEST: f64 = 1.4;
const STAY: f64 = 1.5;
const SEEN: [f64; 3] = [0.5, 0.6, 0.8];

pub struct Falling {
    pub hidden: bool,
    pub high: Option<f64>,
    pub late: Option<(f64, f64)>,
    pub side: Option<(f64, [f64; 3])>,
}

#[derive(Clone, Copy)]
struct Bulk {
    lo: V3,
    hi: V3,
}

impl Bulk {
    fn by(&self, d: V3) -> Bulk {
        Bulk { lo: add(self.lo, d), hi: add(self.hi, d) }
    }

    fn mid(&self) -> V3 {
        mul(add(self.lo, self.hi), 0.5)
    }
}

impl World {
    fn bulk(&self, who: &[usize], t: f64) -> Option<Bulk> {
        let all: Vec<V3> = self.triangles(who, t).into_iter().flat_map(|w| w.1).collect();
        let (lo, hi) = reach(&all);
        (!all.is_empty()).then_some(Bulk { lo, hi })
    }

    fn corners_seen(&self, b: &Bulk, t: f64, w: usize, h: usize) -> [[f32; 3]; 8] {
        let v = self.view(t, w, h);
         std::array::from_fn(|k| {
            let d = sub([0, 1, 2].map(|i| if k >> i & 1 == 0 { b.lo[i] } else { b.hi[i] }), v.eye);
            [dot(d, v.right) * v.f / v.aspect, dot(d, v.up) * v.f, dot(d, v.fwd)]
        })
    }

    fn beyond(&self, b: &Bulk, t: f64, w: usize, h: usize) -> bool {
        let all = self.corners_seen(b, t, w, h);
        all.iter().any(|p| p[2] > 0.05) && (all.iter().all(|p| p[1] > p[2]) || all.iter().all(|p| p[0] > p[2]) || all.iter().all(|p| -p[0] > p[2]))
    }

    fn pull(&self, who: &[usize], here: f64, at: f64) -> f64 {
        if here < 0.05 {
            return PULL;
        }
        let y = |t: f64| self.bulk(who, t).map_or(0.0, |b| b.mid()[1] as f64);
        let g = 2.0 * (y(here) - y(at)) / (at - here).powi(2).max(1e-6);
        if (0.5..60.0).contains(&g) { g } else { PULL }
    }

    pub fn high_enough(&self, who: &[usize], here: f64, at: f64, w: usize, h: usize) -> Option<f64> {
        self.fits(&self.bulk(who, at)?, self.pull(who, here, at), at, self.own_lands(who).and_then(|l| l.1).map_or(0.0, |high| high * 1.15), w, h)
    }

    fn fits(&self, rest: &Bulk, g: f64, at: f64, least: f64, w: usize, h: usize) -> Option<f64> {
        (2..=120).map(|k| k as f64 * 0.2).skip_while(|d| *d < least).take_while(|d| at - (2.0 * d / g).sqrt() >= SOON).find(|d| self.beyond(&rest.by([0.0, *d as f32, 0.0]), at - (2.0 * d / g).sqrt(), w, h))
    }

    fn later(&self, rest: &Bulk, at: f64, least: f64, bare: Option<bool>, w: usize, h: usize) -> Option<(f64, f64)> {
        let steps = ((LATEST.max(at + 0.5) - at) / 0.05).floor().max(0.0) as usize;
        SEEN.iter().take(match bare { None => 1, Some(true) => 2, Some(false) => 3 }).find_map(|seen| (1..=steps).map(|k| at + 0.05 * k as f64).find_map(|to| {
            let high = self.fits(rest, PULL, to, least, w, h)?;
            if bare.is_none() {
                return Some((to, high));
            }
            let gone = (seen - to + (2.0 * high / PULL).sqrt()).max(0.0);
            let there = rest.by([0.0, (high - PULL * gone * gone / 2.0) as f32, 0.0]);
            (!self.beyond(&there, *seen, w, h)).then_some((to, high))
        }))
    }

    fn from_side(&self, rest: &Bulk, at: f64, w: usize, h: usize) -> Option<(f64, [f64; 3])> {
        let long = (at - SOON).min(0.9);
        if long < 0.3 {
            return None;
        }
        let high = (PULL * long * long / 2.0 * 10.0).floor() / 10.0;
        let long = (2.0 * high / PULL).sqrt();
        let v = self.view(at - long, w, h);
        let way = [v.right[0], 0.0, v.right[2]];
        let k = dot(way, way).sqrt().max(1e-6);
        let first = if dot(sub(rest.mid(), v.eye), v.right) < 0.0 { -1.0 } else { 1.0 };
        [first, -first].into_iter().flat_map(|s| (3..=(FAST * 2.0) as usize).map(move |n| (n as f64 * 0.5, s))).filter(|(n, s)| {
            let off = mul(way, (s * n * long) as f32 / k);
            self.beyond(&rest.by(add(off, [0.0, high as f32, 0.0])), at - long, w, h)
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(n, s)| (high, [-s * n * way[0] as f64 / k as f64, 0.0, -s * n * way[2] as f64 / k as f64]))
    }

    pub fn already(&self, name: &str, at: f64, w: usize, h: usize) -> Option<(f64, f64)> {
        let rest = self.bulk(&self.props.iter().find(|p| p.named && p.name == name)?.who, at)?;
        let first = self.said.iter().map(|s| s.t).fold(f64::MAX, f64::min);
        let words: Vec<[f32; 4]> = self.said.iter().filter(|s| s.t < first + 0.1 && s.t < 0.6).flat_map(|s| s.boxes.iter().copied()).collect();
        let high: Vec<f64> = (3..=60).map(|k| k as f64 * 0.2).collect();
        let from = high.iter().position(|d| self.beyond(&rest.by([0.0, *d as f32, 0.0]), 0.0, w, h)).unwrap_or(high.len() - 1);
        let clear = |to: f64, d: f64| {
            let left = d - PULL * ((2.0 * d / PULL).sqrt() - to).max(0.0).powi(2) / 2.0;
            let all = self.corners_seen(&rest.by([0.0, left as f32, 0.0]), 0.0, w, h);
            if all.iter().any(|p| p[2] <= 0.05) {
                return false;
            }
            let on = all.map(|p| [(p[0] / p[2] + 1.0) / 2.0, (1.0 - p[1] / p[2]) / 2.0]);
            let b = on.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
            b[0] >= 0.0 && b[1] >= 0.0 && b[2] <= 1.0 && b[3] <= 1.0 && !words.iter().any(|q| super::keep::meets(&[b[0] - 0.01, b[1] - 0.015, b[2] + 0.01, b[3]], q))
        };
        let times = [0.35, 0.3, 0.25, 0.2];
        times.iter().map(|t| (*t, high[from])).chain((0..from).rev().map(|k| (0.2, high[k]))).find(|(t, d)| clear(*t, *d))
    }

    pub fn falling(&self, name: &str, at: f64, high: Option<f64>, push: [f64; 3], least: f64, bare: Option<bool>, w: usize, h: usize) -> Option<Falling> {
        let rest = self.bulk(&self.props.iter().find(|p| p.named && p.name == name)?.who, at + 0.05)?;
        let drop = high.unwrap_or(crate::physics::usual(PULL));
        let long = (2.0 * drop / PULL).sqrt();
        let start = rest.by([(-push[0] * long) as f32, drop as f32, (-push[2] * long) as f32]);
        Some(Falling { hidden: least == 0.0 && at - long >= SOON * 0.5 && self.beyond(&start, at - long, w, h), high: self.fits(&rest, PULL, at, least, w, h), late: self.later(&rest, at, least, bare, w, h), side: self.from_side(&rest, at, w, h) })
    }

    pub fn enough(&self, name: &str, here: f64, w: usize, h: usize) -> Option<(f64, f64)> {
        let who = &self.props.iter().find(|p| p.named && p.name == name)?.who;
        let at = self.landing(who).filter(|at| *at > here)?;
        self.high_enough(who, here, at, w, h).map(|high| (at, high))
    }

    pub fn too_low(&self, name: &str, here: f64, w: usize, h: usize) -> Option<(f64, f64)> {
        let who = &self.props.iter().find(|p| p.named && p.name == name)?.who;
        let first = self.bulk(who, here)?;
        let high = |t: f64| self.bulk(who, t).map(|b| b.mid()[1] as f64);
        let top = high(here)?;
        let mut low = top;
        let mut down = None;
        for k in 1..=100 {
            let y = high(here + k as f64 * 0.02)?;
            if y > low - 1e-4 && (top - low > DROP || k > 5) {
                down = Some(top - low);
                break;
            }
            if y > top + 1e-3 {
                return None;
            }
            low = low.min(y);
        }
        let down = down.filter(|d| *d > DROP)?;
        let more = (1..=120).map(|k| k as f64 * 0.2).find(|d| self.beyond(&first.by([0.0, *d as f32, 0.0]), here, w, h))?;
        Some((down, ((down + more) * 10.0).ceil() / 10.0))
    }

    pub fn upholds(&self) -> Vec<(usize, f64, f64)> {
        let mut out = vec![];
        for (k, s) in self.shots.iter().enumerate() {
            let t = s.at + s.time + 0.01;
            let to = self.shots.get(k + 1).map_or(f64::MAX, |n| n.at);
            let on: Vec<Bulk> = s.keys.iter().filter_map(|who| self.bulk(who, t)).collect();
            for (i, p) in self.props.iter().enumerate().filter(|(_, p)| p.named && !s.keys.iter().flatten().any(|w| p.who.contains(w))) {
                let Some(b) = self.bulk(&p.who, t) else { continue };
                let bears = |a: &Bulk| { let m = a.mid(); (a.lo[1] - b.hi[1]).abs() < 0.05 && (0..3).step_by(2).all(|x| m[x] > b.lo[x] && m[x] < b.hi[x]) };
                if on.iter().any(bears) {
                    out.push((i, s.at, to));
                }
            }
        }
        out
    }

    pub fn empty_first(&self, falling: &[String], w: usize, h: usize) -> bool {
        let gone: Vec<usize> = self.props.iter().filter(|p| falling.contains(&p.name)).flat_map(|p| p.who.iter().copied()).collect();
        let (spots, fades) = (self.spots(0.0, w, h), self.fades(0.0));
        !self.props.iter().zip(spots).any(|(p, b)| {
            let (x, y) = (b[2].min(w as f32) - b[0].max(0.0), b[3].min(h as f32) - b[1].max(0.0));
            p.named && p.who.iter().any(|k| fades[*k] > 0.5) && !p.who.iter().any(|k| gone.contains(k)) && x > 0.0 && y > 0.0 && x * y > 0.01 * (w * h) as f32
        })
    }

    pub fn landed(&self, name: &str) -> Option<f64> {
        self.landing(&self.props.iter().find(|p| p.named && p.name == name)?.who)
    }

    pub fn moves_on(&self, name: &str) -> bool {
        let Some(who) = self.props.iter().find(|p| p.named && p.name == name).map(|p| &p.who) else { return false };
        let Some(at) = self.landing(who) else { return false };
        let fades = self.fades(at + STAY);
        who.iter().all(|k| fades[*k] < 0.5)
    }

    pub(super) fn place_part(&self, who: usize) -> String {
        let th = &self.things[who];
        let own = th.inside.iter().take_while(|g| !self.groups[**g].scenery).find_map(|g| self.groups[*g].thing.as_deref());
        format!("the {} of the place", own.unwrap_or(if th.kind.is_empty() { "furniture" } else { th.kind }))
    }

    pub fn unseen(&self) -> Vec<String> {
        let here = |k: &usize| self.things[*k].inside.iter().any(|g| self.groups[*g].scenery);
        let seen: BTreeSet<String> = (0..self.things.len()).filter(|k| here(k) && !self.gone.contains(k)).map(|k| self.place_part(k)).collect();
        let gone: BTreeSet<String> = self.gone.iter().map(|k| self.place_part(*k)).collect();
        gone.difference(&seen).cloned().collect()
    }

    pub fn lands_later(&self, who: usize, t: f64) -> bool {
        self.landing(&[who]).is_some_and(|l| l > t)
    }

    fn own_lands(&self, who: &[usize]) -> Option<(Option<f64>, Option<f64>)> {
        let own = |a: &Option<crate::physics::Ask>| a.as_ref().and_then(|a| a.lands).filter(|l| l.0.is_some());
        let one = *who.first()?;
        self.things[one].inside.iter().find_map(|g| own(&self.groups[*g].ask)).or_else(|| own(&self.things[one].ask))
    }

    pub(super) fn landing(&self, who: &[usize]) -> Option<f64> {
        self.own_lands(who).and_then(|l| l.0)
    }

    pub fn cut_in(&self, name: &str, fps: f64, long: f64, w: usize, h: usize) -> bool {
        let Some(at) = self.props.iter().position(|p| p.named && p.name == name) else { return false };
        let who = &self.props[at].who;
        let frames = (long * fps) as usize;
        let Some(k) = (0..frames).find(|k| { let f = self.fades(*k as f64 / fps); who.iter().any(|i| f[*i] > 0.5) }) else { return false };
        let b = self.spots(k as f64 / fps, w, h)[at];
        k == 0 || !(b[3] <= 0.0 || b[2] <= 0.0 || b[0] >= w as f32)
    }
}
