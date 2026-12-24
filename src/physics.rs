use crate::bodies::{self, dot, cross, Body, Hull, Part, Plane, Q, RATE, Run, V, about, add, back, len, level, mul, over, rot, spun, sub, touching, unit};
use crate::film::{Film, Frame, Frames, Kind, Move, Node, Span};
use crate::style::{Anim, Ease, Len, Tf};
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, BezPath, PathEl, Point, Rect, flatten};

pub const WORDS: [&str; 10] = ["tips", "falls", "lands", "push", "hang", "solid", "bounce", "mass", "grip", "made"];
const PULL: f64 = 9.8;
const DROP: f64 = 0.85;

#[derive(Clone, Debug, PartialEq)]
pub enum Push {
    Speed(V),
    At(String, f64),
}

#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub ids: Vec<String>,
    pub label: String,
    pub falls: Option<Option<f64>>,
    pub lands: Option<(Option<f64>, Option<f64>)>,
    pub push: Option<Push>,
    pub hang: Option<Vec<f64>>,
    pub tips: Option<(f64, V)>,
    pub solid: Option<bool>,
    pub bounce: Option<f64>,
    pub mass: f64,
    pub grip: Option<f64>,
    pub sound: Option<(String, f64)>,
    pub gap: Option<f64>,
    pub made: Option<&'static str>,
    pub soft: Option<f64>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Event {
    pub id: String,
    pub what: &'static str,
    pub other: Option<String>,
    pub at: f64,
    pub speed: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Told {
    pub events: Vec<Event>,
    pub lines: Vec<String>,
    pub notes: Vec<String>,
    pub sounds: Vec<(String, f64, f64)>,
    pub quiet: Vec<(String, f64, f64)>,
}

fn seconds(v: &str) -> Option<f64> {
    if let Some(t) = crate::pulse::seconds(v) {
        return t.ok();
    }
    v.trim().trim_end_matches('s').parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0)
}

impl Ask {
    pub fn read(get: &dyn Fn(&str) -> Option<String>, ids: Vec<String>, label: String) -> Result<Option<Ask>, String> {
        if WORDS.iter().all(|k| get(k).is_none()) {
            return Ok(None);
        }
        let mut a = Ask { ids, label, mass: 1.0, ..Default::default() };
        if let Some(v) = get("falls") {
            a.falls = Some(if v.trim().is_empty() { None } else { Some(seconds(&v).ok_or(format!("falls=\"{v}\" is when it is let go, like falls=\"0.5s\". Alone, falls means it is free from the start"))?) });
        }
        if let Some(t) = get("lands").and_then(|v| crate::pulse::seconds(&v)) {
            a.lands = Some((Some(t?), None));
        } else if let Some(v) = get("lands") {
            let bad = || format!("lands=\"{v}\" is when it touches down in the place it is drawn at, like lands=\"1.8s\". A second number is the height it comes from: lands=\"1.8s 6\"");
            let mut p = v.split_whitespace();
            let at = p.next().map(|x| seconds(x).ok_or_else(bad)).transpose()?;
            let high = p.next().map(|x| x.trim_end_matches("px").parse::<f64>().ok().filter(|h| *h > 0.0).ok_or_else(bad)).transpose()?;
            a.lands = Some((at, high));
        }
        if let Some(v) = get("push") {
            let bad = || format!("push=\"{v}\" is a speed, like push=\"4 0 0\" (units a second; in a flat film px, right and down: push=\"900 -300\"), or what it must hit and when: push=\"#pins 1.5s\"");
            let p: Vec<&str> = v.split_whitespace().collect();
            a.push = Some(if v.trim_start().starts_with('#') {
                let [id, t] = p[..] else { return Err(bad()) };
                Push::At(id.to_string(), seconds(t).filter(|t| *t > 0.0).ok_or_else(bad)?)
            } else {
                let n: Vec<f64> = p.iter().filter_map(|x| x.trim_end_matches("px").parse().ok()).collect();
                if n.len() != p.len() || !(2..=3).contains(&n.len()) {
                    return Err(bad());
                }
                Push::Speed([n[0], n[1], n.get(2).copied().unwrap_or(0.0)])
            });
        }
        if let Some(v) = get("hang") {
            let n: Vec<f64> = v.split_whitespace().filter_map(|x| x.trim_end_matches("px").parse().ok()).collect();
            if n.len() != v.split_whitespace().count() || !(2..=3).contains(&n.len()) {
                return Err(format!("hang=\"{v}\" is the fixed point it swings from, like hang=\"0 3 0\", or in a flat film hang=\"540 0\""));
            }
            a.hang = Some(n);
        }
        if let Some(v) = get("tips") {
            let bad = || format!("tips=\"{v}\" is when it falls over and to which side, like tips=\"1.5s\" or tips=\"1.5s left\" (right, left, front, back)");
            let mut p = v.split_whitespace();
            let t = p.next().and_then(seconds).ok_or_else(bad)?;
            let way = match p.next() {
                None | Some("right") => [1.0, 0.0, 0.0],
                Some("left") => [-1.0, 0.0, 0.0],
                Some("front") => [0.0, 0.0, 1.0],
                Some("back") => [0.0, 0.0, -1.0],
                _ => return Err(bad()),
            };
            if a.lands.is_some() || a.push.is_some() || a.falls.is_some() {
                return Err("tips stands alone: it is when a standing thing falls over. Leave out lands, falls and push".into());
            }
            a.falls = Some(Some(t));
            a.tips = Some((t, way));
        }
        a.solid = get("solid").map(|v| v.trim() != "off");
        let number = |k: &str, lo: f64, hi: f64, how: &str| get(k).map(|v| v.trim().parse::<f64>().ok().filter(|x| (lo..=hi).contains(x)).ok_or(format!("{k}=\"{v}\" is a number from {lo} to {hi}: {how}"))).transpose();
        a.bounce = number("bounce", 0.0, 0.95, "0 stops dead, 0.8 is a rubber ball")?;
        a.made = match get("made") {
            Some(v) => Some(crate::stuff::find(v.trim()).ok_or(format!("made=\"{v}\" is what it is made of: {}", crate::stuff::names()))?.name),
            None => get("data-made").and_then(|v| crate::stuff::find(&v)).map(|s| s.name),
        };
        a.mass = number("mass", 0.01, 100.0, "how heavy it is for its size, 1 is usual")?.or(a.stuff().map(|s| s.mass)).unwrap_or(1.0);
        a.grip = number("grip", 0.0, 2.0, "0 is ice, 0.5 is usual, 1 is rubber")?;
        a.soft = match get("soft").filter(|_| a.moves()) {
            None => None,
            Some(v) if v.trim().is_empty() => Some(0.5),
            Some(_) => number("soft", 0.0, 1.0, "how much it squashes when it hits something: 0.2 is a football, 0.5 a cushion, 1 jelly")?.filter(|v| *v > 0.0),
        };
        a.gap = get("stagger").and_then(|v| seconds(&v));
        if let Some(v) = get("sound") {
            let (n, g) = v.split_once(' ').map_or((v.as_str(), 0.5), |(n, g)| (n, g.trim().parse().unwrap_or(0.5)));
            a.sound = Some((n.to_string(), g));
        }
        if a.lands.is_some() && a.falls.is_some() {
            return Err("lands and falls can't be on one thing. lands: the place you give is where it comes to rest. falls: the place you give is where it starts".into());
        }
        if a.lands.is_some() && matches!(a.push, Some(Push::At(..))) {
            return Err("push=\"#id\" and lands can't be on one thing: it can't both end at its place and hit something. Use falls with push=\"#id\"".into());
        }
        if a.lands.is_some() && a.hang.is_some() {
            return Err("lands and hang can't be on one thing: what hangs does not land".into());
        }
        if a.moves() && a.solid == Some(false) {
            return Err("solid=\"off\" is for things that stand still: what falls always touches the others".into());
        }
        Ok(Some(a))
    }

    pub fn stuff(&self) -> Option<&'static crate::stuff::Stuff> {
        self.made.and_then(crate::stuff::find)
    }

    fn springs(&self) -> bool {
        self.bounce.or(self.stuff().map(|s| s.bounce)).is_some_and(|b| b > 0.45)
    }

    pub fn moves(&self) -> bool {
        self.falls.is_some() || self.lands.is_some() || self.push.is_some() || self.hang.is_some()
    }

    fn name(&self) -> String {
        self.ids.first().map(|i| if self.label.starts_with(i.as_str()) { self.label.clone() } else { i.clone() }).unwrap_or(self.label.clone())
    }
}

pub struct Item {
    pub ask: Ask,
    pub body: Body,
    pub origin: V,
    pub drop: f64,
}

pub struct Stage {
    pub items: Vec<Item>,
    pub planes: Vec<(Plane, String)>,
    pub gravity: f64,
    pub flat: bool,
    pub placed: bool,
    pub long: f64,
    pub unit: f64,
}

#[derive(Clone, Debug)]
pub struct Path {
    pub here: f64,
    pub com: V,
    pub steps: Vec<(V, Q)>,
    pub give: Vec<Give>,
}

#[derive(Clone, Copy, Debug)]
pub struct Give {
    pub off: V,
    pub way: V,
    pub tall: f64,
}

type Dips = Vec<(f64, f64)>;
type Ride = Option<(usize, f64, f64)>;

const WHOLE: Give = Give { off: [0.0; 3], way: [0.0, 1.0, 0.0], tall: 1.0 };

fn between(a: Q, b: Q, k: f64) -> Q {
    let s = if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0.0 { -1.0 } else { 1.0 };
    level([0, 1, 2, 3].map(|i| a[i] + (b[i] * s - a[i]) * k))
}

impl Path {
    pub fn give(&self, t: f64) -> Give {
        let Some(end) = self.give.len().checked_sub(1) else { return WHOLE };
        let x = (t * RATE).clamp(0.0, end as f64);
        let i = x.floor() as usize;
        let k = x - i as f64;
        let (a, b) = (self.give[i], self.give[(i + 1).min(end)]);
        Give { off: add(a.off, mul(sub(b.off, a.off), k)), way: if a.tall == 1.0 { b.way } else { a.way }, tall: a.tall + (b.tall - a.tall) * k }
    }

    pub fn at(&self, t: f64) -> (V, Q) {
        let x = (t * RATE).clamp(0.0, (self.steps.len() - 1) as f64);
        let i = (x.floor() as usize).min(self.steps.len().saturating_sub(2));
        let k = x - i as f64;
        let (a, b) = (self.steps[i], self.steps[(i + 1).min(self.steps.len() - 1)]);
        (add(a.0, mul(sub(b.0, a.0), k)), between(a.1, b.1, k))
    }
}

const TILTS: [(f64, f64); 6] = [(15.0, 130.0), (9.0, 60.0), (5.0, 20.0), (2.0, 0.0), (0.0, 0.0), (0.0, 0.0)];

#[derive(Clone)]
struct Try {
    kind: usize,
    off: V,
    turn: Q,
    time: f64,
    aim: V,
    lob: f64,
}

struct Plan<'a> {
    s: &'a Stage,
    held: Vec<bool>,
    tries: Vec<Try>,
    planes: Vec<Plane>,
}

impl Plan<'_> {
    fn axis(&self, i: usize) -> V {
        if self.s.flat {
            return [0.0, 0.0, if i % 2 == 0 { 1.0 } else { -1.0 }];
        }
        let (s, c) = bodies::sin_cos(i as f64 * 2.4 + 0.7);
        [c, 0.0, s]
    }

    fn launch(&self, i: usize, pushed: bool) -> Body {
        let it = &self.s.items[i];
        let mut b = it.body.clone();
        if b.fixed {
            return b;
        }
        let g = self.s.gravity;
        let y = &self.tries[i];
        if it.ask.lands.is_some() {
            let t = (2.0 * it.drop / g).sqrt();
            let from = y.time - t;
            let start = (from.max(0.0) * RATE).ceil() / RATE;
            let gone = start - from;
            let speed = match &it.ask.push {
                Some(Push::Speed(v)) => [v[0], 0.0, v[2]],
                _ => [0.0; 3],
            };
            let (lo, hi) = b.parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
            let foot = (hi[0] - lo[0]).min(if self.s.flat { f64::MAX } else { hi[2] - lo[2] }) / 2.0;
            let sure = (foot / (-lo[1]).max(1e-6)).min(1.0) * 57.3 * 0.42;
            let (tilt, spin) = TILTS[y.kind.min(TILTS.len() - 1)];
            let (tilt, spin) = (tilt.min(sure).to_radians(), spin.to_radians());
            let axis = self.axis(i);
            let ball = b.ball().is_some();
            let axis = if ball { axis } else { rot(y.turn, axis) };
            let land = if ball { spun(about(axis, tilt), y.turn) } else { spun(about(axis, tilt), y.turn) };
            b.at = add(add(b.rest, y.off), sub([0.0, (t * t - gone * gone) * g / 2.0, 0.0], mul(speed, t - gone)));
            b.v = [speed[0], -g * gone, speed[2]];
            b.q = level(spun(about(axis, -spin * (t - gone)), land));
            b.w = mul(axis, spin);
            (b.here, b.free) = (start, start);
            b.steady = y.kind == 5;
            return b;
        }
        let free = it.ask.falls.flatten();
        b.free = free.unwrap_or(0.0);
        b.asleep = free.is_none() && it.ask.push.is_none() && self.held[i];
        match &it.ask.push {
            Some(Push::Speed(v)) => b.v = *v,
            Some(Push::At(..)) if pushed => b.v = y.aim,
            Some(Push::At(..)) => b.free = f64::MAX,
            None => {}
        }
        if !pushed && !b.asleep && free.is_some_and(|t| t > 0.0) {
            b.free = f64::MAX;
        }
        if let Some((_, way)) = it.ask.tips {
            let way = if self.s.flat && way[2] != 0.0 { [1.0, 0.0, 0.0] } else { way };
            let low = b.parts.iter().map(|p| p.reach().0[1]).fold(f64::MAX, f64::min);
            let foot = b.parts.iter().flat_map(|p| p.low(low + b.size * 0.02)).map(|p| dot(p, way)).fold(0.0, f64::max);
            let arm = add(mul(way, -foot), [0.0, -low, 0.0]);
            let rise = (len(arm) + low).max(b.size * 0.002);
            let far = dot(arm, arm) + b.size * b.size * 0.22;
            let w = mul(cross([0.0, 1.0, 0.0], way), (2.6 * g * rise / far).sqrt().max(0.25));
            (b.w, b.v) = (w, cross(w, arm));
        }
        if self.held[i] && it.ask.hang.is_none() && it.ask.tips.is_none() {
            if let Some(r) = b.ball() {
                b.w = [b.v[2] / r, 0.0, -b.v[0] / r];
            }
        }
        b
    }

    fn go(&self, long: f64, pushed: bool) -> Run {
        let all: Vec<Body> = (0..self.s.items.len()).map(|i| self.launch(i, pushed)).collect();
        #[cfg(test)]
        WORK.with_borrow_mut(|w| (w.0, w.1) = (w.0 + 1, w.1 + long));
        bodies::run(all, &self.planes, self.s.gravity, long, self.s.flat)
    }

    fn settled(&self, r: &Run, i: usize, down: f64) -> (V, Q, f64) {
        let p = &r.paths[i];
        let size = self.s.items[i].body.size;
        let from = (down * RATE) as usize;
        let mut calm = 0;
        for k in from + 1..p.len() {
            let turn = spun(p[k].1, back(p[k - 1].1));
            let quick = len(sub(p[k].0, p[k - 1].0)).max(2.0 * len([turn[0], turn[1], turn[2]]) * size * 0.6) * RATE;
            calm = if quick < 0.03 + 0.03 * size.min(1.0) { calm + 1 } else { 0 };
            if calm > 14 {
                return (p[k].0, p[k].1, k as f64 / RATE - down);
            }
        }
        let l = p[p.len() - 1];
        (l.0, l.1, f64::MAX)
    }

    fn first(&self, r: &Run, i: usize, from: f64) -> Option<f64> {
        r.touches.iter().filter(|t| (t.a == i || t.b == i) && t.t > from).map(|t| t.t).next()
    }

    fn hit(&self, r: &Run, i: usize, id: &str) -> Option<f64> {
        r.touches.iter().find(|t| {
            let o = if t.a == i { t.b } else if t.b == i { t.a } else { return false };
            self.s.items.get(o).is_some_and(|x| x.ask.ids.iter().any(|n| n == id))
        }).map(|t| t.t)
    }
}

fn beneath(s: &Stage, i: usize) -> (bool, Option<f64>) {
    let a = &s.items[i].body;
    let step = a.size * 0.03;
    let mut held = s.planes.iter().any(|p| p.0.only.is_none() && p.0.n[1] > 0.5 && over(a, &p.0) < step);
    let mut deep: Option<f64> = s.planes.iter().filter(|p| p.0.only.is_none()).map(|p| over(a, &p.0)).filter(|d| *d < -step).reduce(f64::min);
    let (lo, hi) = a.parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
    let (lo, hi) = (add(a.at, lo), add(a.at, hi));
    for (j, o) in s.items.iter().enumerate() {
        if j == i || matches!(o.ask.push, Some(Push::At(..))) || o.body.drive.is_some() && !o.body.fixed {
            continue;
        }
        let near = o.body.parts.iter().any(|p| {
            let (l, h) = p.reach();
            (0..3).all(|k| o.body.at[k] + l[k] <= hi[k] + step && o.body.at[k] + h[k] >= lo[k] - step * 1.5)
        });
        if !near {
            continue;
        }
        let now = touching(a, &o.body, [0.0; 3], 0.0, s.flat).unwrap_or(0.0).min(0.0);
        let next = touching(a, &o.body, [0.0, -step, 0.0], 0.0, s.flat).unwrap_or(0.0).min(0.0);
        held |= next < now - step * 0.4 || (now == 0.0 && next < -step * 0.05);
        if now < -step * 1.2 {
            deep = Some(deep.map_or(now, |d| d.min(now)));
        }
    }
    (held, deep)
}

pub fn neat(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

const BEYOND: f64 = 30.0;

#[cfg(test)]
thread_local! {
    pub static WORK: std::cell::RefCell<(usize, f64)> = const { std::cell::RefCell::new((0, 0.0)) };
}

impl Stage {
    fn place(&self, p: V) -> String {
        if self.flat { format!("{:.0} {:.0}", p[0] * self.unit, -p[1] * self.unit) } else { format!("{} {} {}", neat(p[0]), neat(p[1]), neat(p[2])) }
    }

    fn far(&self, d: f64) -> String {
        if self.flat { format!("{:.0} px", d * self.unit) } else { neat(d) }
    }

    fn who(&self, i: usize) -> String {
        match self.items.get(i) {
            Some(x) => x.ask.name(),
            None => self.planes.get(i - self.items.len()).map_or("the floor".into(), |p| p.1.clone()),
        }
    }

    fn mark(&self) -> (u64, u64) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let (mut a, mut b) = (DefaultHasher::new(), DefaultHasher::new());
        b.write_u8(7);
        let mut put = |v: f64| {
            a.write_u64(v.to_bits());
            b.write_u64(v.to_bits());
        };
        [self.gravity, self.long, self.unit, self.flat as u8 as f64, self.items.len() as f64, self.planes.len() as f64].into_iter().for_each(&mut put);
        for (p, _) in &self.planes {
            p.n.into_iter().chain([p.d, p.only.map_or(-1.0, |o| o as f64)]).for_each(&mut put);
        }
        for it in &self.items {
            it.body.mark(&mut put);
            it.origin.into_iter().chain([it.drop]).for_each(&mut put);
        }
        for h in [&mut a, &mut b] {
            for it in &self.items {
                format!("{:?}", it.ask).hash(h);
            }
            for p in &self.planes {
                p.1.hash(h);
            }
        }
        (a.finish(), b.finish())
    }

    pub fn solve(self) -> (Vec<Option<Path>>, Told) {
        type Known = std::collections::HashMap<(u64, u64), (Vec<Option<Path>>, Told)>;
        static KNOWN: std::sync::LazyLock<std::sync::Mutex<Known>> = std::sync::LazyLock::new(Default::default);
        let mark = self.mark();
        if let Some(k) = KNOWN.lock().ok().and_then(|k| k.get(&mark).cloned()) {
            return k;
        }
        let out = self.work();
        if let Ok(mut k) = KNOWN.lock() {
            if k.len() >= 24 {
                k.clear();
            }
            k.insert(mark, out.clone());
        }
        out
    }

    fn work(mut self) -> (Vec<Option<Path>>, Told) {
        let mut told = Told::default();
        let n = self.items.len();
        if self.gravity <= 0.0 && self.items.iter().any(|i| i.ask.lands.is_some()) {
            told.notes.push("lands needs gravity: with gravity=\"0\" nothing comes down. Leave gravity out, or use falls and push".into());
            self.items.iter_mut().filter(|i| i.ask.lands.is_some()).for_each(|i| (i.ask.lands, i.ask.falls) = (None, Some(None)));
        }
        let mut order: Vec<usize> = (0..n).filter(|i| self.items[*i].ask.lands.is_some_and(|l| l.0.is_none())).collect();
        order.sort_by(|a, b| {
            let low = |i: usize| (self.items[i].body.rest[1] / self.items[i].body.size.max(1e-6)).round();
            low(*a).total_cmp(&low(*b)).then(a.cmp(b))
        });
        for (k, i) in order.iter().enumerate() {
            let t = 0.8 + k as f64 * (0.18f64).min((self.long * 0.4).max(0.5) / order.len() as f64);
            self.items[*i].ask.lands = self.items[*i].ask.lands.map(|l| (Some(t), l.1));
        }
        let looked: Vec<(bool, Option<f64>)> = (0..n).map(|i| if self.items[i].body.fixed { (true, None) } else { beneath(&self, i) }).collect();
        let mut planes = self.planes.clone();
        for i in 0..n {
            let it = &self.items[i];
            if let Some(d) = looked[i].1 {
                told.notes.push(format!("{} is placed inside another thing, {} deep, so it is pushed out. Move it apart", it.ask.name(), self.far(-d)));
            }
            if it.ask.lands.is_some() && !looked[i].0 {
                let low = it.body.parts.iter().map(|p| p.reach().0[1]).fold(f64::MAX, f64::min) + it.body.rest[1];
                planes.push((Plane { n: [0.0, 1.0, 0.0], d: low, only: Some(i) }, "its place".into()));
            }
        }
        self.planes = planes;
        let wants: Vec<Option<f64>> = self.items.iter().map(|i| i.ask.lands.and_then(|l| l.0)).collect();
        let crowd = wants.iter().flatten().count();
        if crowd > 24 {
            self.items.iter_mut().filter(|i| i.ask.lands.is_some() && !i.ask.springs()).for_each(|i| i.body.bounce = 0.04);
        }
        let tries = (0..n).map(|i| Try { kind: if crowd > 60 { 4 } else if crowd > 24 { 1 } else { 0 }, off: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], time: wants[i].unwrap_or(0.0), aim: [0.0; 3], lob: 0.0 }).collect();
        let mut plan = Plan { s: &self, held: looked.iter().map(|l| l.0).collect(), tries, planes: self.planes.iter().map(|p| p.0).collect() };
        let landing: Vec<usize> = (0..n).filter(|i| wants[*i].is_some_and(|t| t <= self.long + BEYOND)).collect();
        let mut wrong: Vec<Option<(V, Q)>> = vec![None; n];
        let end = landing.iter().filter_map(|i| wants[*i]).fold(0.0, f64::max) + if landing.iter().any(|i| self.items[*i].ask.springs()) { 3.6 } else { 1.8 };
        let mut best: Option<(f64, Vec<Try>)> = None;
        let (mut stuck, mut was) = (0, f64::MAX);
        for round in 0..match landing.len() { 0 => 0, 1..=24 => 16, 25..=60 => 9, 61..=150 => 6, _ => 4 } {
            let r = plan.go(end, false);
            let mut worst = 0.0f64;
            let mut next = plan.tries.clone();
            for &i in &landing {
                let b = &self.items[i].body;
                let want = wants[i].unwrap_or(0.0);
                let down = plan.first(&r, i, 0.0);
                let (at, q, long) = plan.settled(&r, i, down.unwrap_or(want));
                let off = sub(at, b.rest);
                let y = &mut next[i];
                let late = down.map_or(0.0, |d| want - d);
                let mut bad = len([off[0], 0.0, off[2]]) / b.size + late.abs() * 0.5;
                if late.abs() > 0.002 {
                    y.time += late;
                }
                if b.ball().is_some() {
                    y.turn = level(spun(y.turn, back(q)));
                    y.off = sub(y.off, [off[0], 0.0, off[2]]);
                } else {
                    let up = rot(q, if self.flat { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
                    let right = if self.flat { up[0] } else { up[1] };
                    if right < 0.9985 || off[1].abs() > b.size * 0.06 || long > 0.75 && y.kind + 1 < TILTS.len() && self.items[i].ask.push.is_none() && !self.items[i].ask.springs() {
                        bad += 10.0;
                        if y.kind + 1 < TILTS.len() {
                            y.kind += 1;
                            (y.off, y.turn) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0]);
                        }
                    } else {
                        if !self.flat {
                            y.turn = level(spun(back(level([0.0, q[1], 0.0, q[3]])), y.turn));
                        }
                        let k = if round > 6 { 0.6 } else { 1.0 };
                        y.off = sub(y.off, [off[0] * k, 0.0, off[2] * k]);
                    }
                }
                worst += bad;
            }
            if best.as_ref().is_none_or(|b| worst < b.0) {
                best = Some((worst, plan.tries.clone()));
            }
            stuck = if best.as_ref().is_some_and(|b| b.0 < worst * 0.98) || round > 0 && worst > was * 0.98 { stuck + 1 } else { 0 };
            was = worst;
            if worst < 0.003 * landing.len() as f64 || self.placed && stuck > 2 {
                break;
            }
            plan.tries = next;
        }
        if let Some((_, t)) = best {
            plan.tries = t;
            let r = plan.go(end, false);
            for &i in &landing {
                let down = plan.first(&r, i, 0.0).unwrap_or(0.0);
                let (at, q, _) = plan.settled(&r, i, down);
                wrong[i] = Some((sub(at, self.items[i].body.rest), q));
            }
        }
        let aimed: Vec<(usize, String, f64)> = (0..n).filter_map(|i| if let Some(Push::At(id, t)) = &self.items[i].ask.push { Some((i, id.clone(), *t)) } else { None }).collect();
        let mut missed = vec![];
        let mut ready: Vec<(usize, String, f64, f64, bool)> = vec![];
        for (i, id, t) in aimed {
            let b = &self.items[i].body;
            let goal = (0..n).filter(|j| *j != i && self.items[*j].ask.ids.iter().any(|x| *x == id)).map(|j| {
                let o = &self.items[j].body;
                let (lo, hi) = o.parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
                (add(o.at, mul(add(lo, hi), 0.5)), o.at[1] + lo[1] < b.rest[1] + b.size * 0.4 && o.at[1] + hi[1] > b.rest[1])
            }).min_by(|x, y| len(sub(x.0, b.rest)).total_cmp(&len(sub(y.0, b.rest))));
            let from = self.items[i].ask.falls.flatten().unwrap_or(0.0);
            let Some((goal, level)) = goal else {
                told.notes.push(format!("{}: push=\"{id}\" names nothing that can be hit here. Give that thing the id{}", self.items[i].ask.name(), if self.flat { " and falls or solid" } else { "" }));
                continue;
            };
            if t <= from + 0.05 {
                told.notes.push(format!("{} is let go at {} s and can't hit {id} at {} s. Give it more time", self.items[i].ask.name(), neat(from), neat(t)));
                continue;
            }
            let far = sub(goal, b.rest);
            let roll = plan.held[i] && self.items[i].ask.hang.is_none() && level;
            let long = t - from;
            plan.tries[i].lob = long;
            plan.tries[i].aim = if roll {
                let d = [far[0], 0.0, far[2]];
                add(mul(d, 1.0 / long), if b.ball().is_some() { [0.0; 3] } else { mul(unit(d), 0.5 * self.gravity * 0.5 * long) })
            } else {
                add(mul(far, 1.0 / long), [0.0, self.gravity * long / 2.0, 0.0])
            };
            ready.push((i, id, t, from, roll));
        }
        let last = ready.iter().map(|r| r.2).fold(0.0, f64::max) + 1.0;
        for round in 0..if ready.is_empty() { 0 } else { 14 } {
            let r = plan.go(last.min(self.long + 1.0), true);
            let mut fine = true;
            missed.clear();
            for (i, id, t, from, roll) in &ready {
                let got = plan.hit(&r, *i, id);
                if got.is_some_and(|g| (g - t).abs() < 0.012) {
                    continue;
                }
                fine = false;
                missed.push((*i, id.clone(), *t, got));
                if round == 13 {
                    continue;
                }
                let y = &mut plan.tries[*i];
                if *roll {
                    let k = got.map_or(if round < 4 { 1.35 } else { 1.0 }, |g| ((g - from) / (t - from)).clamp(0.5, 2.0));
                    y.aim = mul(y.aim, k);
                } else if let Some(g) = got {
                    let far = sub(y.aim, [0.0, self.gravity * y.lob / 2.0, 0.0]);
                    let far = mul(far, y.lob);
                    y.lob = (y.lob + t - g).max(0.05);
                    y.aim = add(mul(far, 1.0 / y.lob), [0.0, self.gravity * y.lob / 2.0, 0.0]);
                }
            }
            if fine {
                break;
            }
        }
        let shot = if missed.is_empty() { Run { paths: vec![], touches: vec![] } } else { plan.go(last.min(self.long + 1.0), true) };
        for (i, id, t, got) in missed {
            let me = self.items[i].ask.name();
            let from = self.items[i].ask.falls.flatten().unwrap_or(0.0);
            let way = shot.touches.iter().find(|x| (x.a == i || x.b == i) && x.t > from + 0.05).map(|x| (self.who(if x.a == i { x.b } else { x.a }), x.t));
            told.notes.push(match got {
                Some(g) => format!("{me} hits {id} at {} s, not at {} s: that is as close as it gets. Give it another start or another time", neat(g), neat(t)),
                None => match way {
                    Some((o, at)) => format!("{me} never reaches {id}: it hits {o} first, at {} s. Aim at {o}, or put it on a free line to {id}", neat(at)),
                    None => format!("{me} never reaches {id}: it falls short. Give it less time, or put it nearer"),
                },
            });
        }
        let r = plan.go(self.long, true);
        let mut paths: Vec<Option<Path>> = vec![];
        for (i, steps) in r.paths.iter().enumerate() {
            let it = &self.items[i];
            if it.body.fixed {
                paths.push(None);
                continue;
            }
            let mut steps = steps.clone();
            let b = plan.launch(i, true);
            if let (Some((off, q)), Some(down)) = (wrong[i], plan.first(&r, i, 0.0)) {
                let far = len(off);
                let ball = it.body.ball().is_some();
                let tip = 2.0 * len([q[0], q[1], q[2]]);
                let flush = !self.flat && rot(q, [0.0, 1.0, 0.0])[1] > 0.999 && off[1].abs() < it.body.size * 0.02 && far < it.body.size * 0.35 && tip < 0.7;
                if far < it.body.size * 0.05 && (tip < 0.12 || ball) || flush {
                    let fix = back(q);
                    for (k, s) in steps.iter_mut().enumerate() {
                        let t = k as f64 / RATE;
                        let x = ((t - b.here) / (down - b.here).max(0.02)).clamp(0.0, 1.0);
                        s.0 = sub(s.0, mul(off, x));
                        let turn = between([0.0, 0.0, 0.0, 1.0], fix, x);
                        s.1 = if ball { level(spun(s.1, turn)) } else { level(spun(turn, s.1)) };
                    }
                } else {
                    told.notes.push(format!("{} can't come to rest where you placed it: it ends {} away{}. Give it flat ground there, or more room", it.ask.name(), self.far(far), if tip > 0.12 { format!(", turned by {:.0}°", (tip.min(2.0) / 2.0).asin().to_degrees() * 2.0) } else { String::new() }));
                }
            }
            paths.push(Some(Path { here: if it.ask.lands.is_some() && b.here > 1e-6 { b.here } else { 0.0 }, com: it.body.rest, steps, give: vec![] }));
        }
        let (dips, rides) = self.squash(&r, &mut paths);
        self.report(&plan, &r, &paths, (&dips, &rides), &mut told);
        (paths, told)
    }

    fn squash(&self, r: &Run, paths: &mut [Option<Path>]) -> (Vec<Dips>, Vec<Ride>) {
        let n = self.items.len();
        let mut dips = vec![vec![]; n];
        let mut rides: Vec<Ride> = vec![None; n];
        let weak = |j: usize, mass: f64| self.items.get(j).and_then(|x| x.ask.soft).map_or(0.0, |s| 0.075 * s * mass.sqrt());
        if (0..n).all(|i| weak(i, 1.0) == 0.0) {
            return (dips, rides);
        }
        let most = if self.flat { 0.42 } else { 0.55 };
        let cap = |x: f64| most * (1.0 - (-x / most).exp());
        let mut gives: Vec<Vec<Give>> = (0..n).map(|i| if weak(i, 1.0) > 0.0 || paths[i].is_some() && r.touches.iter().any(|t| t.a == i && weak(t.b, 1.0) > 0.0 || t.b == i && weak(t.a, 1.0) > 0.0) { paths[i].as_ref().map_or(vec![], |p| vec![WHOLE; p.steps.len()]) } else { vec![] }).collect();
        let mut moves: Vec<(usize, usize, usize, Give)> = vec![];
        let hits: Vec<&bodies::Touch> = r.touches.iter().filter(|t| t.speed > 0.3).collect();
        for i in 0..n {
            let Some(p) = &paths[i] else { continue };
            let mine: Vec<&&bodies::Touch> = hits.iter().filter(|t| t.a == i || t.b == i).collect();
            let end = p.steps.len() - 1;
            for (order, t) in mine.iter().enumerate() {
                let (j, d) = if t.a == i { (t.b, t.n) } else { (t.a, mul(t.n, -1.0)) };
                let (own, other) = (weak(i, self.items[i].ask.mass), weak(j, self.items[i].ask.mass));
                let k = (t.t * RATE) as usize;
                if own + other == 0.0 || k < 1 || k + 2 > end {
                    continue;
                }
                let speed = |a: usize| dot(mul(sub(p.steps[a + 1].0, p.steps[a].0), RATE), d);
                let (before, after) = (speed(k - 1), speed(k + 1));
                let jump = before - after;
                if before < 0.3 || jump < 0.3 * t.speed {
                    continue;
                }
                let far = |who: usize, q: Q, d: V| self.items[who].body.parts.iter().map(|x| x.far(q, d)).fold(1e-6, f64::max);
                let h = far(i, p.steps[k].1, d);
                let seen = paths.get(j).and_then(|x| x.as_ref()).filter(|_| other > 0.0).map(|x| (far(j, x.steps[k].1, mul(d, -1.0)), far(j, x.steps[k].1, d)));
                let deep = [cap(own * before) * h, seen.map_or(0.0, |s| cap(other * before) * (s.0 + s.1))];
                let goal = deep[0].hypot(deep[1]);
                if goal < 1e-6 {
                    continue;
                }
                let share = deep[0] * deep[0] / (goal * goal);
                let next = mine[order + 1..].iter().map(|x| x.t).find(|x| *x > t.t + 0.05).unwrap_or(self.long + 1.0);
                let start = p.at(t.t).0;
                let gap = |x: f64| dot(sub(start, p.at(t.t + x).0), d).max(0.0);
                let hops = after < -0.15 * before;
                let push = |x: f64, long: f64| if x < long { jump * x * (1.0 - x / long).powi(2) } else { 0.0 };
                let (mut lo, mut long) = (0.0, (0.9 * (next - t.t)).min(0.7));
                if hops {
                    let dip = |long: f64| (1..32).map(|m| m as f64 / 32.0 * long).map(|x| push(x, long) - gap(x)).fold(0.0, f64::max);
                    if dip(long) > goal {
                        for _ in 0..24 {
                            let mid = (lo + long) / 2.0;
                            if dip(mid) > goal { long = mid } else { lo = mid }
                        }
                    }
                }
                let turns = 0.738 * jump / goal;
                let leave = (1..=(long * 960.0) as usize).map(|m| m as f64 / 960.0).find(|x| *x > 0.01 && push(*x, long) <= gap(*x)).unwrap_or(long);
                let slope = (((push(leave - 0.004, long) - gap(leave - 0.004)) / 0.004) * share / h).max(0.0);
                let beat = (std::f64::consts::PI / leave.max(0.02)).max(slope / 0.22);
                let mut low = (0.0, 0.0);
                for m in k + 1..=end {
                    let x = m as f64 / RATE - t.t;
                    if x < 0.0 || m as f64 / RATE > next || x > 6.0 {
                        if x > 0.0 { break } else { continue }
                    }
                    let fade = 1.0 - (x / (next - t.t)).powi(6);
                    let (off, pressed) = if hops {
                        let pressed = (push(x, long) - gap(x)).max(0.0);
                        if x < leave { (push(x, long), pressed) } else {
                            let y = x - leave;
                            let ring = -slope / beat * (-0.22 * beat * y).exp() * bodies::sin_cos(beat * y).0 * (1.0 - (y / (next - t.t - leave).max(0.01)).min(1.0)).powi(2);
                            let below = (-ring * h - gap(x) + push(x, long)).max(0.0);
                            (push(x, long) - below, if share > 0.0 { ring * h / share } else { 0.0 })
                        }
                    } else {
                        let v = jump / (turns * 0.9755) * (-0.22 * turns * x).exp() * bodies::sin_cos(turns * 0.9755 * x).0 * fade;
                        (v, if v > 0.0 { (v - gap(x)).max(0.0) } else { v })
                    };
                    if pressed > low.1 {
                        low = (m as f64 / RATE, pressed);
                    }
                    let mut put = |who: usize, off: V, way: V, tall: f64| {
                        if let Some(g) = gives[who].get_mut(m) {
                            let less = (g.tall - 1.0).abs() < (tall - 1.0).abs();
                            *g = Give { off: add(g.off, off), way: if less { way } else { g.way }, tall: if dot(g.way, way).abs() > 0.9 { (g.tall + tall - 1.0).max(1.0 - most) } else if less { tall } else { g.tall } };
                        }
                    };
                    put(i, mul(d, off), d, 1.0 - share * pressed / h);
                    if own > 0.0 {
                        moves.push((i, j, m, Give { off: mul(d, off), way: d, tall: 1.0 - share * pressed / h }));
                    }
                    if let Some((near, back)) = seen {
                        let part = (1.0 - share) * pressed;
                        put(j, mul(d, part * back / (near + back)), d, 1.0 - part / (near + back));
                        moves.push((j, i, m, Give { off: mul(d, part * back / (near + back)), way: d, tall: 1.0 - part / (near + back) }));
                    }
                }
                if own > 0.0 {
                    dips[i].push((low.0, 1.0 - share * low.1 / h));
                }
                if let Some((near, back)) = seen {
                    dips[j].push((low.0, 1.0 - (1.0 - share) * low.1 / (near + back)));
                }
            }
        }
        for (j, other, m, g) in moves {
            if (g.tall - 1.0).abs() < 0.002 && len(g.off) < self.items[j].body.size * 0.002 {
                continue;
            }
            let posed = |i: usize| {
                let mut b = self.items[i].body.clone();
                (b.at, b.q) = paths[i].as_ref()?.steps[m];
                Some(b)
            };
            let Some(under) = posed(j) else { continue };
            let shift = |p: V| {
                let r = sub(p, under.at);
                let along = dot(r, g.way);
                let side = if self.flat { 1.0 / g.tall } else { 1.0 / g.tall.sqrt() };
                add(g.off, add(mul(g.way, along * (g.tall - 1.0)), mul(sub(r, mul(g.way, along)), side - 1.0)))
            };
            let mut taken = vec![j, other];
            let mut open = vec![(under.clone(), None::<V>)];
            while let Some((low, whole)) = open.pop() {
                for i in 0..n {
                    if taken.contains(&i) || paths[i].as_ref().is_none_or(|p| m as f64 / RATE + 1e-9 < p.here) {
                        continue;
                    }
                    let Some(b) = posed(i) else { continue };
                    let near = b.size * 0.08;
                    if len(sub(b.at, low.at)) > (b.size + low.size) * 2.0 {
                        continue;
                    }
                    let down = |b: &Body| b.parts.iter().map(|x| x.far(b.q, [0.0, -1.0, 0.0])).fold(f64::MIN, f64::max);
                    let foot = [b.at[0], b.at[1] - down(&b), b.at[2]];
                    if foot[1] < low.at[1] {
                        continue;
                    }
                    let Some(gap) = touching(&b, &low, [0.0; 3], near, self.flat) else { continue };
                    let held = 1.0 - (gap.max(0.0) / near).min(1.0);
                    let by = whole.unwrap_or_else(|| { let s = shift(foot); [g.off[0], s[1], g.off[2]] });
                    let by = mul(by, held);
                    if gives[i].is_empty() {
                        gives[i] = vec![WHOLE; paths[i].as_ref().map_or(0, |p| p.steps.len())];
                    }
                    gives[i][m].off = add(gives[i][m].off, by);
                    if len(by) > rides[i].map_or(self.items[i].body.size * 0.04, |r| r.1) {
                        rides[i] = Some((j, len(by), m as f64 / RATE));
                    }
                    taken.push(i);
                    open.push((b, Some(by)));
                }
            }
        }
        for (p, g) in paths.iter_mut().zip(gives) {
            if let Some(p) = p.as_mut().filter(|_| g.iter().any(|g| g.tall != 1.0 || g.off != [0.0; 3])) {
                p.give = g;
            }
        }
        dips.iter_mut().for_each(|d| d.sort_by(|a, b| a.0.total_cmp(&b.0)));
        (dips, rides)
    }

    fn report(&self, plan: &Plan, r: &Run, paths: &[Option<Path>], (dips, rides): (&[Dips], &[Ride]), told: &mut Told) {
        let n = self.items.len();
        let mut lines: Vec<(usize, String, Option<f64>)> = vec![];
        let mut lost = vec![];
        for i in 0..n {
            let (it, Some(p)) = (&self.items[i], &paths[i]) else { continue };
            if p.here >= self.long {
                if let Some(t) = it.ask.lands.and_then(|l| l.0) {
                    told.notes.push(format!("{} lands at {} s, but its scene ends at {} s, so it is never seen. Let it land before the end, or make the scene longer", it.ask.name(), neat(t), neat(self.long)));
                }
                continue;
            }
            let size = it.body.size;
            let end = p.steps[p.steps.len() - 1];
            let off = |a: &(V, Q), b: &(V, Q)| {
                let d = spun(a.1, back(b.1));
                len(sub(a.0, b.0)).max(len([d[0], d[1], d[2]]) * size)
            };
            let first = p.steps[(p.here * RATE) as usize];
            let went = p.steps.iter().position(|s| off(s, &first) > size * 0.01).map(|k| (k as f64 - 1.0).max(0.0) / RATE);
            let rest = p.steps.iter().rposition(|s| off(s, &end) > size * 0.006).map_or(0, |k| k + 1);
            let before = p.steps[p.steps.len().saturating_sub(20)];
            let rest = if rest + 12 >= p.steps.len() && off(&before, &end) > size * 0.006 { None } else { Some(rest as f64 / RATE) };
            let wobbly = p.give.iter().rposition(|g| (g.tall - 1.0).abs() > 0.01 || len(g.off) > size * 0.01).map_or(0.0, |k| (k + 1) as f64 / RATE);
            let rest = rest.map(|t| t.max(wobbly));
            let begin = it.ask.falls.flatten().unwrap_or(p.here);
            let mut touched: Vec<(f64, usize, f64, f64)> = r.touches.iter().filter(|t| t.a == i || t.b == i).map(|t| (t.t, if t.a == i { t.b } else { t.a }, t.speed, if t.a == i { -t.n[1] } else { t.n[1] })).collect();
            touched.retain(|t| t.0 + 1e-6 >= it.ask.falls.flatten().unwrap_or(0.0));
            if it.ask.lands.is_none() && plan.held[i] {
                touched.retain(|t| t.0 > begin + 0.06 && (t.2 > 0.25 || t.2 > 0.1 && self.items.get(t.1).is_some_and(|o| !o.body.fixed)));
            }
            let lands: Vec<&(f64, usize, f64, f64)> = touched.iter().enumerate().filter(|(k, t)| (*k == 0 && it.ask.falls.is_none_or(|_| !plan.held[i]) && it.ask.push.is_none() || t.2 > 0.35) && t.3 > 0.5 && it.ask.hang.is_none()).map(|x| x.1).collect();
            let named: Vec<&String> = it.ask.ids.iter().collect();
            let mut put = |what: &'static str, other: Option<String>, at: f64, speed: f64| {
                for id in &named {
                    told.events.push(Event { id: id.to_string(), what, other: other.clone(), at, speed });
                }
            };
            let start = if it.ask.lands.is_some() { Some(p.here) } else { went };
            if let Some(t) = start {
                put("starts", None, t, 0.0);
            }
            lands.iter().for_each(|t| put("lands", None, t.0, t.2));
            if let (Some(t), Some(_)) = (rest, start) {
                put("ends", None, t, 0.0);
            }
            for t in &touched {
                if let Some(o) = self.items.get(t.1) {
                    o.ask.ids.iter().filter(|x| !it.ask.ids.contains(x)).for_each(|x| put("meets", Some(x.clone()), t.0, t.2));
                }
            }
            {
                let own = it.ask.sound.clone().filter(|s| s.0 != "auto");
                let gain = it.ask.sound.as_ref().map_or(0.5, |s| s.1);
                let list = if it.ask.sound.is_some() { &mut told.sounds } else { &mut told.quiet };
                let mut last = -1.0;
                for t in touched.iter().filter(|t| t.2 > 0.7).take(40) {
                    if t.0 - last > 0.11 && list.iter().filter(|s| (s.1 - t.0).abs() < 0.03).count() < 2 && list.len() < 60 {
                        last = t.0;
                        let force = (t.2 / 6.0).clamp(0.12, 1.0);
                        let name = own.as_ref().map_or_else(|| format!("{} {:.2} {force:.2}", it.ask.made.unwrap_or("wood"), (0.6 / size.max(0.02)).sqrt().clamp(0.55, 2.2)), |s| s.0.clone());
                        list.push((name, t.0, gain * force));
                    }
                }
            }
            let mut said = vec![];
            match (&it.ask.lands, start) {
                (Some(_), _) => said.push(format!("comes down from {} s", neat(p.here))),
                (None, Some(t)) => said.push(format!("{} at {} s", if it.ask.tips.is_some() { "tips over" } else if it.ask.push.is_some() { "sets off" } else if it.ask.hang.is_some() { "swings" } else if plan.held[i] { "is moved" } else { "falls" }, neat(t))),
                (None, None) => said.push("stands still the whole time".into()),
            }
            if let Some(l) = lands.first() {
                said.push(format!("lands at {} s{}{}", neat(l.0), if self.planes.get(l.1.wrapping_sub(n)).is_some_and(|p| p.0.only.is_some()) { String::new() } else { format!(" on {}", self.who(l.1)) }, if lands.len() > 1 { format!(" (again {})", lands[1..].iter().take(4).map(|l| neat(l.0)).collect::<Vec<_>>().join(", ")) } else { String::new() }));
            }
            let deep: Vec<&(f64, f64)> = dips[i].iter().filter(|d| d.1 < 0.985).collect();
            if let Some(d) = deep.first() {
                let more: Vec<String> = deep[1..].iter().take(3).map(|d| format!("{:.0}% at {} s", d.1 * 100.0, neat(d.0))).collect();
                said.push(format!("squashes to {:.0}% at {} s{}", d.1 * 100.0, neat(d.0), if more.is_empty() { String::new() } else { format!(" (again {})", more.join(", ")) }));
            }
            if let Some((on, far, t)) = rides[i] {
                said.push(format!("rides on {} as it squashes, {} at most, at {} s", self.who(on), self.far(far), neat(t)));
            }
            let mut met: Vec<(String, f64, f64)> = vec![];
            for t in touched.iter().filter(|t| t.1 < n && lands.first().is_none_or(|l| l.0 != t.0 || l.1 != t.1)) {
                let w = self.who(t.1);
                if !met.iter().any(|m| m.0 == w) {
                    met.push((w, t.0, t.2));
                }
            }
            if !met.is_empty() {
                said.push(format!("meets {}{}", met.iter().take(5).map(|m| format!("{} at {} s", m.0, neat(m.1))).collect::<Vec<_>>().join(", "), if met.len() > 5 { format!(" and {} more", met.len() - 5) } else { String::new() }));
            }
            if start.is_some() {
                let at = add(end.0, rot(end.1, sub(it.origin, p.com)));
                let whole = |v: f64| v.round() as i64;
                let turn = if self.flat { Some(whole(-degrees(end.1))).filter(|a| *a != 0).map(|a| format!(", turned by {a}°")) } else { Some(euler(end.1).map(whole)).filter(|e| e.iter().any(|v| *v != 0)).map(|e| format!(", turned by {} {} {}", e[0], e[1], e[2])) }.unwrap_or_default();
                let deep = end.0[1] < it.body.rest[1] - 60.0 * size.max(0.2) && !self.flat;
                if deep {
                    lost.push(it.ask.name());
                }
                said.push(match rest {
                    Some(t) => format!("still from {} s at {}{turn}", neat(t), self.place(at)),
                    None if deep => "falls for ever".into(),
                    None => format!("still moving at the end, at {}", self.place(at)),
                });
            }
            lines.push((i, format!("  {}  {}", it.ask.name(), said.join("; ")), if start.is_some() { rest.or(Some(f64::MAX)) } else { None }));
        }
        if !lost.is_empty() {
            told.notes.push(format!("{} {} for ever: there is nothing under {}. Add a floor, <mesh shape=\"plane\" size=\"30 1 30\"/>", lost.iter().take(4).cloned().collect::<Vec<_>>().join(", "), if lost.len() == 1 { "falls" } else { "fall" }, if lost.len() == 1 { "it" } else { "them" }));
        }
        let all = lines.iter().filter_map(|l| l.2).reduce(f64::max);
        let moving: Vec<String> = lines.iter().filter(|l| l.2 == Some(f64::MAX)).map(|l| self.who(l.0)).collect();
        let more = lines.len().saturating_sub(16);
        let quiet = lines.len();
        told.lines = lines.into_iter().take(16).map(|l| l.1).collect();
        if more > 0 {
            told.lines.push(format!("  and {more} more of {quiet}"));
        }
        if let Some(t) = all {
            told.lines.push(if t == f64::MAX { format!("  Not everything is still at the end ({} s): {}", neat(self.long), moving.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) } else { format!("  Everything is still from {} s", neat(t)) });
            if t < f64::MAX {
                told.events.push(Event { id: "#all".into(), what: "ends", other: None, at: t, speed: 0.0 });
            }
        }
        told.events.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
}

fn degrees(q: Q) -> f64 {
    let a = 2.0 * q[2].atan2(q[3]).to_degrees();
    a - 360.0 * (a / 360.0).round()
}

pub fn euler(q: Q) -> [f64; 3] {
    let (x, y, z) = (rot(q, [1.0, 0.0, 0.0]), rot(q, [0.0, 1.0, 0.0]), rot(q, [0.0, 0.0, 1.0]));
    let up = (-z[1]).clamp(-1.0, 1.0);
    let a = up.asin();
    let (b, c) = if up.abs() < 0.99999 { (z[0].atan2(z[2]), x[1].atan2(y[1])) } else { ((-x[2]).atan2(x[0]), 0.0) };
    [a.to_degrees(), b.to_degrees(), c.to_degrees()]
}

pub fn even(v: f64) -> f64 {
    (v * 1e5).round() / 1e5
}

pub struct Wish {
    pub node: usize,
    pub group: Option<usize>,
    pub ask: Ask,
}

enum Target {
    Node(usize),
    Group(usize, usize, Affine),
    Letters(usize, usize, Rect),
}

fn dots(path: &BezPath, m: Affine) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = vec![];
    flatten(m * path.clone(), 0.5, |e| match e {
        PathEl::MoveTo(p) => out.push(vec![[p.x, p.y]]),
        PathEl::LineTo(p) => {
            if let Some(l) = out.last_mut() {
                l.push([p.x, p.y]);
            }
        }
        PathEl::ClosePath => {
            if let Some(l) = out.last_mut() {
                let f = l[0];
                l.push(f);
            }
        }
        _ => {}
    });
    out
}

fn scaled(pts: &[[f64; 2]], unit: f64) -> Vec<[f64; 2]> {
    pts.iter().map(|p| [even(p[0] / unit), even(-p[1] / unit)]).collect()
}

fn part(pts: &[[f64; 2]], unit: f64) -> Option<Part> {
    let p = scaled(pts, unit);
    let (lo, hi) = p.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let hull = Hull::flat(&p, 16)?;
    let far = |p: &[f64; 2]| ((p[0] - mid[0]).powi(2) + (p[1] - mid[1]).powi(2)).sqrt();
    let (near, most) = hull.pts.iter().map(|p| far(&[p[0], p[1]])).fold((f64::MAX, 0.0f64), |a, d| (a.0.min(d), a.1.max(d)));
    if hull.pts.len() >= 10 && (w - h).abs() < 0.03 * w && near > most * 0.95 {
        return Some(Part::Ball([mid[0], mid[1], 0.0], (w + h) / 4.0));
    }
    Some(Part::from(hull))
}

fn area(p: &[[f64; 2]]) -> f64 {
    (0..p.len()).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        a[0] * b[1] - a[1] * b[0]
    }).sum::<f64>().abs() / 2.0
}

fn walls(lines: &[Vec<[f64; 2]>], fill: bool, thick: f64, unit: f64, out: &mut Vec<Part>) {
    for l in lines {
        let hull = Hull::flat(&scaled(l, unit), 40);
        let whole = hull.as_ref().is_some_and(|h| {
            let q: Vec<[f64; 2]> = h.pts.iter().map(|p| [p[0], p[1]]).collect();
            area(l) / (unit * unit) > 0.94 * area(&q)
        });
        if fill && whole {
            out.extend(part(l, unit));
            continue;
        }
        for w in l.windows(2) {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let long = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if long < 0.5 {
                continue;
            }
            let k = thick.max(4.0) / 2.0 / long;
            let s = [-d[1] * k, d[0] * k];
            let quad = [[w[0][0] + s[0], w[0][1] + s[1]], [w[1][0] + s[0], w[1][1] + s[1]], [w[1][0] - s[0], w[1][1] - s[1]], [w[0][0] - s[0], w[0][1] - s[1]]];
            out.extend(Hull::flat(&scaled(&quad, unit), 8).map(Part::from));
        }
    }
}

fn box_of(n: &Node) -> Vec<[f64; 2]> {
    let r = n.rect;
    let most = r.width().min(r.height()) / 2.0;
    let c = n.style.radius.map(|x| x.of(r.width()).min(most));
    let mut out = vec![];
    for (i, (x, y, a)) in [(r.x0, r.y0, 180.0f64), (r.x1, r.y0, 270.0), (r.x1, r.y1, 0.0), (r.x0, r.y1, 90.0)].into_iter().enumerate() {
        let k = c[i];
        let (cx, cy) = (if x == r.x0 { x + k } else { x - k }, if y == r.y0 { y + k } else { y - k });
        let steps = if k < 1.0 { 0 } else { 5 };
        for s in 0..=steps {
            let (sn, cs) = bodies::sin_cos((a + if steps == 0 { 45.0 } else { s as f64 * 90.0 / steps as f64 }).to_radians());
            out.push(if k < 1.0 { [x, y] } else { [cx + k * cs, cy + k * sn] });
        }
    }
    let m = Affine::translate(r.center().to_vec2()) * crate::draw::pose(&n.style, &[], 0.0, r).at.with_translation(Default::default()) * Affine::translate(-r.center().to_vec2());
    out.into_iter().map(|p| {
        let q = m * Point::new(p[0], p[1]);
        [q.x, q.y]
    }).collect()
}

fn frames(p: &Path, c: Point, local: Affine, o: Point, unit: f64, long: f64) -> Move {
    let inv = local.inverse();
    let flip = if local.determinant() < 0.0 { -1.0 } else { 1.0 };
    let mut last = 0.0;
    let lean = { let c = local.as_coeffs(); c[1].atan2(c[0]) };
    let mut slant = 0.0;
    let all: Vec<[f64; 5]> = p.steps.iter().enumerate().map(|(k, (at, q))| {
        let g = p.give.get(k).copied().unwrap_or(WHOLE);
        if let Some(w) = p.give.get(k).filter(|g| g.tall != 1.0).or(p.give.get(k + 1).filter(|g| g.tall != 1.0)) {
            let w = if w.way[1] < 0.0 { mul(w.way, -1.0) } else { w.way };
            slant = (-w[1]).atan2(w[0]);
        }
        let at = add(*at, g.off);
        let press = if g.tall == 1.0 { Affine::IDENTITY } else { Affine::rotate(slant) * Affine::scale_non_uniform(g.tall, 1.0 / g.tall) * Affine::rotate(-slant) };
        let raw = -2.0 * q[2].atan2(q[3]);
        let turn = last + { let d = raw - last; d - std::f64::consts::TAU * (d / std::f64::consts::TAU).round() };
        last = turn;
        let d = Affine::translate((at[0] * unit, -at[1] * unit)) * press * Affine::rotate(turn) * Affine::translate(-c.to_vec2());
        let m = inv * d * local;
        let to = m * o - o;
        [to.x, to.y, (turn * flip).to_degrees(), g.tall, ((slant - lean) * flip).to_degrees()]
    }).collect();
    let scale = local.determinant().abs().sqrt().max(1e-9);
    let (near, tip) = (0.12 / scale, 0.08);
    let mut keep = vec![0usize];
    let end = all.len() - 1;
    let mut from = 0;
    while from < end {
        let mut to = from + 1;
        while to < end && to - from < 48 {
            let n = to + 1;
            let (a, b) = (all[from], all[n]);
            let fine = (from + 1..n).all(|k| {
                let x = (k - from) as f64 / (n - from) as f64;
                let m = all[k];
                (a[0] + (b[0] - a[0]) * x - m[0]).abs() < near && (a[1] + (b[1] - a[1]) * x - m[1]).abs() < near && (a[2] + (b[2] - a[2]) * x - m[2]).abs() < tip && (a[3] + (b[3] - a[3]) * x - m[3]).abs() < 0.002 && a[4] == m[4]
            });
            let still = a == b;
            if !fine && !still {
                break;
            }
            to = n;
        }
        keep.push(to);
        from = to;
    }
    let span = end as f64 / RATE;
    let made = if p.give.is_empty() {
        keep.into_iter().map(|k| Frame { at: k as f64 / end as f64, tf: Some(vec![Tf::Move(Len::Px(all[k][0]), Len::Px(all[k][1])), Tf::Rotate(all[k][2])]), ..Default::default() }).collect()
    } else {
        keep.into_iter().map(|k| Frame { at: k as f64 / end as f64, tf: Some(vec![Tf::Move(Len::Px(all[k][0]), Len::Px(all[k][1])), Tf::Rotate(all[k][4]), Tf::Scale(all[k][3], 1.0 / all[k][3]), Tf::Rotate(all[k][2] - all[k][4])]), ..Default::default() }).collect()
    };
    let _ = long;
    Move { anim: Anim { name: "fade".into(), dur: span, delay: 0.0, ease: Ease::Linear, count: 1.0, alternate: false, reverse: false, before: true, after: true }, frames: Arc::new(Frames(made)) }
}

fn stood(nodes: &[Node], node: usize, group: Option<usize>, t: f64) -> (Affine, f64) {
    let mut m = Affine::IDENTITY;
    let mut o = 1.0;
    for p in nodes[node].parents.iter().chain([&node]) {
        let n = &nodes[*p];
        if let Some(f) = &n.flight {
            let (x, y, turn) = f.spot(t);
            let c = n.spot(t).center();
            m = m * Affine::translate((x - c.x, y - c.y)) * if f.turn { Affine::rotate_about(turn.to_radians(), c) } else { Affine::IDENTITY };
        }
        let q = crate::draw::pose(&n.look(t), &n.moves, t, n.spot(t));
        m *= q.at;
        o *= q.opacity;
    }
    if let (Some(g), Kind::Drawing(d)) = (group, &nodes[node].kind) {
        let f = vector_fit(d.view, nodes[node].rect);
        let mut own = f;
        let q = crate::draw::pose(&d.groups[g].style, &d.groups[g].moves, t, d.groups[g].area);
        own *= d.groups[g].place * q.at * d.groups[g].place.inverse();
        m *= own * f.inverse();
        o *= q.opacity;
    }
    (m, o)
}

fn vector_fit(view: Rect, into: Rect) -> Affine {
    crate::vector::fit(view, into)
}

pub fn flat(nodes: &mut [Node], wishes: Vec<Wish>, scene: &dyn Fn(&str) -> Option<String>, size: (f64, f64), long: f64) -> Result<Told, String> {
    if !wishes.iter().any(|w| w.ask.moves()) {
        return Ok(Told::default());
    }
    let (w, h) = size;
    let unit = w.max(h) / 3.1;
    let gravity = pull(scene("gravity"))?;
    let edges = scene("solid");
    let edges = edges.as_deref().map_or("all", str::trim);
    if !["all", "", "floor", "off"].contains(&edges) {
        return Err(format!("solid=\"{edges}\" on a <scene> is which edges of the picture stop things: all (floor and sides, the usual), floor or off"));
    }
    let mut stage = Stage { items: vec![], planes: vec![], gravity, flat: true, placed: false, long, unit };
    if edges != "off" {
        stage.planes.push((Plane { n: [0.0, 1.0, 0.0], d: -h / unit, only: None }, "the bottom edge".into()));
        if edges != "floor" {
            stage.planes.push((Plane { n: [1.0, 0.0, 0.0], d: 0.0, only: None }, "the left edge".into()));
            stage.planes.push((Plane { n: [-1.0, 0.0, 0.0], d: -w / unit, only: None }, "the right edge".into()));
        }
    }
    let mut targets: Vec<Option<Target>> = vec![];
    for Wish { node, group, mut ask } in wishes {
        let n = &nodes[node];
        let mut shapes: Vec<(Vec<Part>, Target, String, f64)> = vec![];
        let mut local = Affine::IDENTITY;
        match (&n.kind, group) {
            (Kind::Drawing(d), g) => {
                let base = vector_fit(d.view, n.rect);
                let mut parts = vec![];
                let mut cloud: Vec<[f64; 2]> = vec![];
                for p in d.pieces.iter().filter(|p| g.is_none_or(|g| p.groups.contains(&g))) {
                    let m = p.groups.iter().fold(base, |m, k| m * d.groups[*k].place);
                    let lines = dots(&p.path, m);
                    let k = m.determinant().abs().sqrt();
                    let fill = !matches!(p.fill, crate::vector::Ink::None);
                    if ask.moves() {
                        let grow = if matches!(p.stroke, crate::vector::Ink::None) { 0.0 } else { p.width * k / 2.0 };
                        for q in lines.iter().flatten() {
                            cloud.push(*q);
                            if grow > 0.0 {
                                cloud.extend([[q[0] - grow, q[1]], [q[0] + grow, q[1]], [q[0], q[1] - grow], [q[0], q[1] + grow]]);
                            }
                        }
                    } else {
                        walls(&lines, fill, p.width * k, unit, &mut parts);
                    }
                }
                if ask.moves() {
                    parts.extend(part(&cloud, unit));
                }
                let low = cloud.iter().map(|p| p[1]).fold(0.0, f64::max);
                let target = match g {
                    Some(g) => {
                        let up = d.pieces.iter().find(|p| p.groups.contains(&g)).map_or(vec![], |p| p.groups.iter().copied().take_while(|k| *k != g).collect::<Vec<_>>());
                        let above = up.iter().fold(base, |m, k| m * d.groups[*k].place);
                        local = above;
                        if d.groups[g].live.is_some() && ask.moves() {
                            return Err(format!("{}: a formula in transform or opacity and falling can't be on one thing. Put it in a <g> of its own", ask.name()));
                        }
                        Target::Group(node, g, above * d.groups[g].place)
                    }
                    None => Target::Node(node),
                };
                shapes.push((parts, target, String::new(), low));
            }
            (Kind::Text(x), _) if x.split && ask.moves() => {
                let mut parts: Vec<(usize, Rect, Vec<[f64; 2]>)> = vec![];
                for g in &x.glyphs {
                    let path = crate::film::outlines(g);
                    let ink: Vec<[f64; 2]> = dots(&path, Affine::IDENTITY).into_iter().flatten().collect();
                    match parts.iter_mut().find(|p| p.0 == g.part) {
                        Some(p) => {
                            p.1 = p.1.union(g.rect);
                            p.2.extend(ink);
                        }
                        None => parts.push((g.part, g.rect, ink)),
                    }
                }
                let letters: Vec<char> = x.words.chars().filter(|c| !c.is_whitespace()).collect();
                let words: Vec<&str> = x.words.split_whitespace().collect();
                let count = parts.len();
                for (k, r, ink) in parts {
                    let cloud = if ask.lands.is_some() {
                        let b = ink.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])]);
                        vec![[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]]
                    } else {
                        ink
                    };
                    let name = if count == words.len() && count != letters.len() { words[k].to_string() } else { letters.get(k).map_or(k.to_string(), |c| c.to_string()) };
                    if let Some(p) = part(&cloud, unit) {
                        shapes.push((vec![p], Target::Letters(node, k, r), name, r.y1));
                    }
                }
            }
            (Kind::Text(x), _) => {
                let mut parts = vec![];
                let mut cloud = vec![];
                for g in &x.glyphs {
                    let ink: Vec<[f64; 2]> = dots(&crate::film::outlines(g), Affine::IDENTITY).into_iter().flatten().collect();
                    let b = ink.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])]);
                    if b[2] > b[0] {
                        let q = [[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]];
                        cloud.extend(q);
                        parts.extend(part(&q, unit));
                    }
                }
                if !n.style.fills.is_empty() && !n.style.clip_text {
                    let b = box_of(n);
                    cloud = b.clone();
                    parts = part(&b, unit).into_iter().collect();
                }
                if ask.moves() {
                    parts = part(&cloud, unit).into_iter().collect();
                }
                shapes.push((parts, Target::Node(node), String::new(), n.rect.y1));
            }
            _ => shapes.push((part(&box_of(n), unit).into_iter().collect(), Target::Node(node), String::new(), n.rect.y1)),
        }
        let k = local.determinant().abs().sqrt();
        ask.push = ask.push.map(|p| if let Push::Speed(v) = p { Push::Speed([v[0] * k / unit, -v[1] * k / unit, 0.0]) } else { p });
        let hang = ask.hang.as_ref().map(|v| local * Point::new(v[0], v[1])).map(|p| [even(p.x / unit), even(-p.y / unit), 0.0]);
        let gap = ask.gap.unwrap_or(0.07);
        for (j, (parts, target, name, low)) in shapes.into_iter().enumerate() {
            if parts.is_empty() {
                continue;
            }
            let mut ask = ask.clone();
            if !name.is_empty() {
                ask.label = format!("{} \"{name}\"", ask.name());
                if let Some((Some(t), _)) = &mut ask.lands {
                    *t += j as f64 * gap;
                }
                if let (Some(Some(t)), Some(gap)) = (&mut ask.falls, ask.gap) {
                    *t += j as f64 * gap;
                }
            }
            let moves = ask.moves();
            let mut body = if moves { Body::new(parts, true, ask.mass) } else { Body::wall(parts, 0.55, 0.0) };
            body.hang = hang;
            finish(&mut body, &ask);
            if !name.is_empty() && ask.lands.is_some() {
                body.team = node + 1;
            }
            let (lo, hi) = body.parts.iter().map(Part::reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
            let (lo, hi) = (add(body.at, lo), add(body.at, hi));
            if let (Some(Some(t)), true) = (ask.falls, hi[0] < 0.01 || lo[0] > w / unit - 0.01 || lo[1] > -0.01 || hi[1] < 0.01 - h / unit) {
                body.here = t;
            }
            let high = ask.lands.and_then(|l| l.1).map_or((low + 0.25 * body.size * unit).max(200.0), |v| v * k);
            if !moves {
                let own = |n: &Node| !n.moves.is_empty() || n.flight.is_some() || n.acts.is_some();
                let alive = nodes[node].parents.iter().chain([&node]).any(|p| own(&nodes[*p])) || matches!((&nodes[node].kind, group), (Kind::Drawing(d), Some(g)) if !d.groups[g].moves.is_empty());
                if alive {
                    let steps = (long * RATE).ceil() as usize + 2;
                    body.drive = Some((0..steps).map(|s| {
                        let (m, o) = stood(nodes, node, group, s as f64 / RATE);
                        let c = m.as_coeffs();
                        let turn = (-c[1].atan2(c[0]) * 1e6).round() / 1e6;
                        ([even(c[4] / unit), even(-c[5] / unit), 0.0], about([0.0, 0.0, 1.0], turn), o > 0.05)
                    }).collect());
                }
            }
            let origin = body.rest;
            stage.items.push(Item { ask, body, origin, drop: high / unit });
            targets.push(moves.then_some(target));
        }
    }
    let (paths, mut told) = stage.solve();
    for (path, target) in paths.iter().zip(&targets) {
        let (Some(p), Some(t)) = (path, target) else { continue };
        let c = Point::new(p.com[0] * unit, -p.com[1] * unit);
        match t {
            Target::Node(i) => {
                let n = &mut nodes[*i];
                let o = n.rect.origin() + vello_cpu::kurbo::Vec2::new(n.style.origin.0.of(n.rect.width()), n.style.origin.1.of(n.rect.height()));
                n.moves.insert(0, frames(p, c, Affine::IDENTITY, o, unit, long));
            }
            Target::Group(i, g, local) => {
                if let Kind::Drawing(d) = &mut nodes[*i].kind {
                    let g = &mut d.groups[*g];
                    let o = g.area.origin() + vello_cpu::kurbo::Vec2::new(g.style.origin.0.of(g.area.width()), g.style.origin.1.of(g.area.height()));
                    g.moves.insert(0, frames(p, c, *local, o, unit, long));
                }
            }
            Target::Letters(i, k, r) => {
                if let Kind::Text(x) = &mut nodes[*i].kind {
                    let mut style = x.glyphs.iter().find(|g| g.part == *k).map_or(x.spans[0].style.clone(), |g| x.spans[g.span].style.clone());
                    (style.opacity, style.tf, style.blur, style.cut) = (1.0, vec![], 0.0, None);
                    if !style.clip_text {
                        style.fills.clear();
                    }
                    let o = r.origin() + vello_cpu::kurbo::Vec2::new(style.origin.0.of(r.width()), style.origin.1.of(r.height()));
                    let made = frames(p, c, Affine::IDENTITY, o, unit, long);
                    let new = x.spans.len();
                    x.spans.push(Span { style, moves: vec![made], looks: vec![] });
                    x.glyphs.iter_mut().filter(|g| g.part == *k).for_each(|g| g.span = new);
                }
            }
        }
    }
    let frame = Rect::new(0.0, 0.0, w, h);
    let mut covers: Vec<(String, String)> = vec![];
    for (path, item) in paths.iter().zip(targets.iter()).filter_map(|(p, t)| Some((p.as_ref()?, t.as_ref()?))) {
        let (node, label) = match item {
            Target::Node(i) => (*i, nodes[*i].label.clone()),
            Target::Group(i, g, _) => (*i, match &nodes[*i].kind { Kind::Drawing(d) => d.groups[*g].name.clone(), _ => String::new() }),
            Target::Letters(i, ..) => (*i, nodes[*i].label.clone()),
        };
        let end = path.steps[path.steps.len() - 1].0;
        let mid = Point::new(end[0] * unit, -end[1] * unit);
        if !frame.contains(mid) {
            continue;
        }
        for (j, n) in nodes.iter().enumerate().filter(|(j, n)| *j != node && !n.quiet && matches!(n.kind, Kind::Text(_)) && !n.parents.contains(&node)) {
            let Kind::Text(x) = &n.kind else { continue };
            if x.glyphs.iter().any(|g| g.rect.contains(mid)) && !covers.iter().any(|c| c.1 == nodes[j].label) {
                covers.push((label.clone(), nodes[j].label.clone()));
            }
        }
    }
    for (a, b) in covers.into_iter().take(4) {
        told.notes.push(format!("{a} comes to rest on the words {b}. Give the words solid, and it keeps off them"));
    }
    Ok(told)
}

pub fn finish(b: &mut Body, a: &Ask) {
    let stuff = a.stuff().filter(|_| a.moves());
    if let Some(v) = a.bounce.or(stuff.map(|s| s.bounce).filter(|v| a.lands.is_none() || a.springs() || *v < 0.18).map(|v| if a.lands.is_some() { v.min(0.55) } else { v })) {
        b.bounce = v;
    } else if a.lands.is_some() {
        b.bounce = 0.18;
    }
    if let Some(s) = a.stuff() {
        b.roll = s.roll;
    }
    if a.lands.is_some() && a.push.is_none() {
        b.calm = 9.0;
    }
    if let Some(v) = a.grip.or(a.stuff().map(|s| s.grip)) {
        b.grip = v;
    }
}

pub fn pull(v: Option<String>) -> Result<f64, String> {
    let Some(v) = v else { return Ok(PULL) };
    v.trim().parse::<f64>().ok().filter(|k| (0.0..=5.0).contains(k)).map(|k| k * PULL).ok_or(format!("gravity=\"{v}\" is how strongly things fall, from 0 (space) to 5. 1 is the earth, 0.17 the moon"))
}

pub fn usual(gravity: f64) -> f64 {
    gravity * DROP * DROP / 2.0
}

pub fn tell(film: &Film) -> String {
    let mut out = String::new();
    for (i, t) in film.falls.iter().filter(|f| !f.1.lines.is_empty()) {
        let s = &film.scenes[*i];
        let world = !t.lines[0].is_empty() && s.nodes.iter().any(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some()));
        out += &format!("\nPhysics in scene {} (seconds of the scene; places are {}):\n{}\n", s.id, if world { "x y z" } else { "the middle in px: x from the left, y from the top" }, t.lines.join("\n"));
    }
    out
}
