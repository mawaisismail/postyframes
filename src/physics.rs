use crate::bodies::{self, dot, cross, Body, Hull, Part, Plane, Q, RATE, Run, V, about, add, back, len, level, mul, over, rot, spun, sub, touching, unit};
use crate::exact;
use crate::kinds::{self, Kind as Preset};
use crate::rules::{self, Rules};
use crate::film::{Film, Frame, Frames, Kind, Move, Node, Span};
use crate::style::{Anim, Ease, Len, Tf};
use std::sync::Arc;
use vello_cpu::kurbo::{Affine, BezPath, PathEl, Point, Rect, flatten};

pub const WORDS: [&str; 12] = ["moves", "goal", "tips", "falls", "lands", "push", "hang", "solid", "bounce", "mass", "grip", "made"];
const PULL: f64 = 9.8;
const DROP: f64 = 0.85;

#[derive(Clone, Debug, PartialEq)]
pub enum Push {
    Speed(V),
    At(String, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub what: &'static str,
    pub to: f64,
    pub at: f64,
    pub place: Option<Vec<f64>>,
}

impl Goal {
    pub fn throws(&self) -> bool {
        self.what == "stops" || self.what == "stands"
    }
}

#[derive(Debug)]
pub struct Strand {
    pub net: rules::Net,
    pub name: String,
    pub ids: Vec<String>,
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
    pub over: bool,
    pub hint: String,
    pub gap: Option<f64>,
    pub made: Option<&'static str>,
    pub soft: Option<f64>,
    pub kind: Option<String>,
    pub goal: Option<Goal>,
    pub hollow: Option<bool>,
    pub odd: Option<String>,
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
    pub sounds: Vec<(String, f64, f64, crate::sound::Written)>,
    pub knocks: Vec<crate::cues::Knock>,
    pub quiet: Vec<(String, f64, f64, crate::sound::Written)>,
    pub nets: Vec<Arc<rules::Spun>>,
    pub limbs: Vec<(String, String)>,
}

fn worded(name: &str) -> bool {
    name != "auto" && !crate::sound::EFFECTS.contains(&name) && !crate::sound::struck(name)
}

pub fn unclear(v: &str) -> Option<String> {
    goal(v).err()
}

fn goal(v: &str) -> Result<Goal, String> {
    let bad = || format!("goal=\"{v}\" is what must be reached and when: goal=\"turn 90 by 3s\" (degrees), goal=\"move 2 by 3s\" (how far it has gone), goal=\"speed 2 at 1s\". Or where it must end, and the throw is found for you: goal=\"stops at 3 0 1\", goal=\"stands at 3 0 1\" (upright, after one turn in the air), goal=\"stands at 3 0 1 turns 2\"");
    let p: Vec<&str> = v.split_whitespace().collect();
    if let Some(what) = ["stops", "stands"].into_iter().find(|w| p.first() == Some(w)) {
        let (p, turns) = match p[1..] {
            [ref a @ .., "turns", n] if what == "stands" => (a, n.parse::<f64>().ok().filter(|n| n.fract() == 0.0 && n.abs() <= 6.0).ok_or_else(bad)?),
            ref a => (a, 1.0),
        };
        let ["at", ref at @ ..] = *p else { return Err(bad()) };
        let place: Vec<f64> = at.iter().map(|x| x.trim_end_matches("px").parse::<f64>().map_err(|_| bad())).collect::<Result<_, _>>()?;
        if !(1..=3).contains(&place.len()) {
            return Err(bad());
        }
        return Ok(Goal { what, to: turns, at: 0.0, place: Some(place) });
    }
    let [what, to, "by" | "at", t] = p[..] else { return Err(bad()) };
    let what = ["turn", "move", "speed"].into_iter().find(|w| *w == what).ok_or_else(bad)?;
    Ok(Goal { what, to: to.trim_end_matches("px").parse().map_err(|_| bad())?, at: seconds(t).filter(|t| *t > 0.0).ok_or_else(bad)?, place: None })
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
        let mut a = Ask { ids, label, mass: 1.0, hint: crate::cues::hint(get), ..Default::default() };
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
        a.kind = get("moves").map(|v| v.trim().to_string());
        a.goal = get("goal").map(|v| goal(&v)).transpose()?;
        if a.goal.as_ref().is_some_and(Goal::throws) && (a.lands.is_some() || a.push.is_some() || a.hang.is_some() || a.tips.is_some() || a.kind.is_some()) {
            return Err("goal=\"stops at …\" and goal=\"stands at …\" find the whole throw. Leave out lands, push, hang, tips and moves; falls=\"1s\" says when it sets off".into());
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
            let (v, bad) = crate::sound::both(&v, get("volume").as_deref());
            a.odd = bad;
            a.sound = Some(crate::sound::asked(&v));
            a.over = crate::sound::over(get(crate::sound::OVER).as_deref())?;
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
        self.falls.is_some() || self.lands.is_some() || self.push.is_some() || self.hang.is_some() || self.kind.is_some() || self.goal.as_ref().is_some_and(Goal::throws)
    }

    fn name(&self) -> String {
        self.ids.first().map(|i| if self.label.starts_with(i.as_str()) { self.label.clone() } else { i.clone() }).unwrap_or(self.label.clone())
    }
}

#[derive(Debug)]
pub struct Item {
    pub ask: Ask,
    pub body: Body,
    pub origin: V,
    pub drop: f64,
}

#[derive(Debug)]
pub struct Stage {
    pub items: Vec<Item>,
    pub planes: Vec<(Plane, String)>,
    pub under: Vec<String>,
    pub gravity: f64,
    pub flat: bool,
    pub placed: bool,
    pub long: f64,
    pub unit: f64,
    pub strands: Vec<Strand>,
    pub rules: Vec<rules::Rule>,
    pub apart: Vec<(usize, usize)>,
    pub walks: Vec<(usize, kinds::Walk)>,
    pub dips: Vec<(String, Vec<V>)>,
    pub limbs: Vec<(usize, usize)>,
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

pub fn slip(b: &Body, p: &Path, t: f64) -> f64 {
    let end = p.steps.len() - 1;
    let k = ((t * RATE).round() as usize).min(end);
    let (a, z) = (k.saturating_sub(2), (k + 2).min(end));
    let long = (z - a).max(1) as f64 / RATE;
    let v = mul(sub(p.steps[z].0, p.steps[a].0), 1.0 / long);
    let d = spun(p.steps[z].1, back(p.steps[a].1));
    let w = mul([d[0], d[1], d[2]], 2.0 * d[3].signum() / long);
    let up = [0.0, 1.0, 0.0];
    let n = if len(v) > 1e-9 { let f = unit(v); sub(up, mul(f, dot(up, f))) } else { up };
    let down = mul(if len(n) > 1e-6 { unit(n) } else { up }, -1.0);
    let far = b.parts.iter().map(|x| x.far(p.steps[k].1, down)).fold(0.0, f64::max);
    let turn = cross(w, mul(down, far));
    let all = len(v) + len(turn);
    if all < 1e-6 { 0.0 } else { (len(add(v, turn)) / all).min(1.0) }
}

fn bounds(b: &Body) -> (V, V) {
    let (lo, hi) = b.parts.iter().map(|p| p.reach()).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
    let at = if b.fixed { [0.0; 3] } else { b.rest };
    (add(at, lo), add(at, hi))
}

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
    gain: Vec<f64>,
    throw: Vec<Option<(V, V)>>,
    far: Vec<bool>,
    force: Vec<f64>,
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
        b.asleep = free.is_none() && it.ask.push.is_none() && self.held[i] && it.ask.kind.is_none() && self.throw[i].is_none();
        match &it.ask.push {
            Some(Push::Speed(v)) => b.v = mul(*v, self.gain[i]),
            Some(Push::At(..)) if pushed => b.v = y.aim,
            Some(Push::At(..)) => b.free = f64::MAX,
            None if it.ask.goal.is_some() => {
                if let Some((axis, arm)) = self.s.pivot(i).filter(|_| !self.s.driven(i)) {
                    b.w = mul(axis, self.gain[i]);
                    b.v = cross(b.w, arm);
                }
            }
            None => {}
        }
        if !pushed && !b.asleep && free.is_some_and(|t| t > 0.0) {
            b.free = f64::MAX;
        }
        if let Some((v, w)) = self.throw[i] {
            (b.v, b.w) = (v, w);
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
        if self.held[i] && it.ask.hang.is_none() && it.ask.tips.is_none() && self.throw[i].is_none_or(|t| t.0[1] == 0.0) {
            if let Some(r) = b.ball() {
                b.w = [b.v[2] / r, 0.0, -b.v[0] / r];
            }
        }
        b
    }

    fn go(&self, long: f64, pushed: bool) -> Run {
        self.all(long, pushed).0
    }

    fn all(&self, long: f64, pushed: bool) -> (Run, rules::Told) {
        let all: Vec<Body> = (0..self.s.items.len()).map(|i| self.launch(i, pushed)).collect();
        WORK.with_borrow_mut(|w| (w.0, w.1) = (w.0 + 1, w.1 + long));
        let some = !self.s.rules.is_empty() || !self.s.strands.is_empty();
        let rules = some.then(|| Rules { nets: self.s.strands.iter().zip(&self.far).filter(|n| !n.1).map(|n| n.0.net.clone()).collect(), rules: self.s.rules.iter().zip(&self.force).map(|(r, k)| { let mut r = r.clone(); r.motor.iter_mut().for_each(|m| m.force *= k); r }).collect(), apart: self.s.apart.clone() });
        bodies::ruled(all, &self.planes, self.s.gravity, long, self.s.flat, rules)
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

thread_local! {
    pub static WORK: std::cell::RefCell<(usize, f64)> = const { std::cell::RefCell::new((0, 0.0)) };
}

mod kept;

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
        use std::hash::{DefaultHasher, Hasher};
        struct Both(DefaultHasher, DefaultHasher);
        impl std::fmt::Write for Both {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.write(s.as_bytes());
                self.1.write(s.as_bytes());
                Ok(())
            }
        }
        let mut b = Both(DefaultHasher::new(), DefaultHasher::new());
        b.1.write_u8(7);
        let _ = std::fmt::write(&mut b, format_args!("{self:?}"));
        (b.0.finish(), b.1.finish())
    }

    pub fn solve(self) -> (Vec<Option<Path>>, Told) {
        type Known = std::collections::HashMap<(u64, u64), (Vec<Option<Path>>, Told)>;
        static KNOWN: std::sync::LazyLock<std::sync::Mutex<Known>> = std::sync::LazyLock::new(Default::default);
        let mark = self.mark();
        if let Some(k) = KNOWN.lock().ok().and_then(|k| k.get(&mark).cloned()) {
            return k;
        }
        let out = crate::memo::shelf(mark).and_then(|b| kept::read(&b)).unwrap_or_else(|| {
            let out = self.work();
            crate::memo::shelve(mark, || kept::write(&out));
            out
        });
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
        told.notes.extend(self.items.iter().filter_map(|i| Some(format!("{}: {}", i.ask.name(), i.ask.odd.as_ref()?))));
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
            if let Some(d) = looked[i].1.filter(|_| it.ask.kind.is_none()) {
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
        let mut plan = Plan { s: &self, held: looked.iter().map(|l| l.0).collect(), tries, planes: self.planes.iter().map(|p| p.0).collect(), gain: vec![1.0; n], throw: vec![None; n], far: vec![false; self.strands.len()], force: vec![1.0; self.rules.len()] };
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
        self.reach(&mut plan, &mut told);
        let (r, ruled) = plan.all(self.long, true);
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
        self.report(&plan, &r, &paths, (&dips, &rides), &ruled, &mut told);
        self.strung(&r, &ruled, &mut told);
        self.gaps(&r, &mut told);
        self.inside(&r, &mut told);
        told.nets = ruled.nets.into_iter().map(Arc::new).collect();
        (paths, told)
    }

    fn knocks(&self, i: usize, (p, paths): (&Path, &[Option<Path>]), touched: &[(f64, usize, f64, f64)], told: &mut Told) {
        let it = &self.items[i];
        let words = it.ask.sound.as_ref().filter(|s| worded(&s.0));
        let base = crate::cues::Knock { ids: it.ask.ids.clone(), label: it.ask.name(), words: words.map(|w| w.0.clone()), volume: words.map_or(0.5, |w| w.1), mine: format!("{} {}", it.ask.hint, it.ask.ids.first().map_or("", |i| i.trim_start_matches('#'))), mass: it.ask.mass, size: it.body.size, hollow: it.ask.hollow, over: it.ask.over, ..Default::default() };
        let on = |mut k: crate::cues::Knock, other: usize| {
            match self.items.get(other) {
                Some(o) => {
                    k.on = format!("{} {}", o.ask.hint, o.ask.ids.first().map_or("", |i| i.trim_start_matches('#')));
                    k.on_ids = o.ask.ids.clone();
                    k.on_words = o.ask.sound.as_ref().map(|s| s.0.clone());
                }
                None => {
                    k.on = self.under.get(other - self.items.len()).cloned().unwrap_or_default();
                    k.on_ids = self.planes.get(other - self.items.len()).map(|p| p.1.clone()).into_iter().collect();
                }
            }
            k
        };
        let mut last: Vec<(usize, f64)> = vec![];
        let mut n = 0;
        for t in touched.iter().filter(|t| t.2 > 0.15) {
            let twice = t.1 < i && words.is_some() && self.items.get(t.1).is_some_and(|o| o.ask.sound.is_some() && !o.body.fixed);
            if twice || n > 40 || last.iter().any(|l| l.0 == t.1 && t.0 - l.1 < 0.035) {
                continue;
            }
            last.retain(|l| l.0 != t.1);
            last.push((t.1, t.0));
            n += 1;
            told.knocks.push(on(crate::cues::Knock { at: t.0, speed: t.2, spot: p.at(t.0).0, ..base.clone() }, t.1));
        }
        if words.is_none() || self.walks.iter().any(|w| w.0 == i) || it.ask.hang.is_some() {
            return;
        }
        let first = touched.first().map_or((0.0, self.items.len()), |t| (t.0, t.1));
        let whole = crate::cues::runs(p, it.body.size, self.gravity, 0.0);
        let early = whole.first().map(|w| w.1[0].0).filter(|t| touched.is_empty() || *t < first.0).and_then(|t| Some((t, self.lies(i, (p, paths), t)?)));
        if early.is_none() && touched.is_empty() && self.planes.is_empty() {
            return;
        }
        let all = if early.is_some() || first.0 <= 0.0 { whole } else { crate::cues::runs(p, it.body.size, self.gravity, first.0) };
        for (rolls, way) in all.into_iter().take(6) {
            let met = touched.iter().rev().find(|t| t.0 <= way[0].0 + 0.05 && t.3 > 0.5).map(|t| t.1);
            let under = early.filter(|e| e.0 == way[0].0).map(|e| e.1).or(met).unwrap_or(first.1);
            told.knocks.push(on(crate::cues::Knock { at: way[0].0, speed: way.iter().map(|w| w.1).fold(0.0, f64::max), spot: way[0].2, rolls, slip: way.iter().map(|w| slip(&it.body, p, w.0)).collect(), way, ..base.clone() }, under));
        }
    }

    fn lies(&self, i: usize, (p, paths): (&Path, &[Option<Path>]), t: f64) -> Option<usize> {
        let near = 0.03 * self.items[i].body.size;
        let mut own = self.items[i].body.clone();
        (own.at, own.q) = p.at(t);
        let go = |a: V, b: V| len(sub(b, a));
        let mine = go(own.at, p.at(t + 0.1).0);
        let items = self.items.iter().enumerate().filter(|(j, _)| *j != i && !self.apart.contains(&(i.min(*j), i.max(*j)))).filter_map(|(j, o)| {
            let mut other = o.body.clone();
            let at = |t: f64| match (&paths[j], &o.body.drive) {
                (Some(p), _) => p.at(t),
                (None, Some(d)) => { let d = d[((t * RATE) as usize).min(d.len() - 1)]; (d.0, d.1) }
                _ => (o.body.at, o.body.q),
            };
            (other.at, other.q) = at(t);
            let gap = touching(&own, &other, [0.0; 3], near, self.flat)?;
            let carried = sub(sub(p.at(t + 0.1).0, own.at), sub(at(t + 0.1).0, other.at));
            (len(carried) > 0.3 * mine).then_some((gap, j))
        });
        let planes = self.planes.iter().enumerate().map(|(k, w)| (over(&own, &w.0), self.items.len() + k)).filter(|w| w.0.abs() < near);
        items.chain(planes).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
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
        let cap = |x: f64| most * (1.0 - exact::exp(-x / most));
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
                let goal = exact::hypot(deep[0], deep[1]);
                if goal < 1e-6 {
                    continue;
                }
                let share = deep[0] * deep[0] / (goal * goal);
                let next = mine[order + 1..].iter().map(|x| x.t).find(|x| *x > t.t + 0.05).unwrap_or(self.long + 1.0);
                let start = p.at(t.t).0;
                let gap = |x: f64| dot(sub(start, p.at(t.t + x).0), d).max(0.0);
                let hops = after < -0.15 * before;
                let push = |x: f64, long: f64| if x < long { jump * x * (1.0 - x / long) * (1.0 - x / long) } else { 0.0 };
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
                    let fade = 1.0 - exact::pow(x / (next - t.t), 6.0);
                    let (off, pressed) = if hops {
                        let pressed = (push(x, long) - gap(x)).max(0.0);
                        if x < leave { (push(x, long), pressed) } else {
                            let y = x - leave;
                            let ring = -slope / beat * exact::exp(-0.22 * beat * y) * bodies::sin_cos(beat * y).0 * (1.0 - (y / (next - t.t - leave).max(0.01)).min(1.0)).powi(2);
                            let below = (-ring * h - gap(x) + push(x, long)).max(0.0);
                            (push(x, long) - below, if share > 0.0 { ring * h / share } else { 0.0 })
                        }
                    } else {
                        let v = jump / (turns * 0.9755) * exact::exp(-0.22 * turns * x) * bodies::sin_cos(turns * 0.9755 * x).0 * fade;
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

    fn report(&self, plan: &Plan, r: &Run, paths: &[Option<Path>], (dips, rides): (&[Dips], &[Ride]), ruled: &rules::Told, told: &mut Told) {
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
            match self.walks.iter().find(|w| w.0 == i) {
                Some((_, w)) => {
                    let steps = &w.steps;
                    let far: Vec<f64> = steps.windows(2).map(|s| len(sub(s[1].2, s[0].2))).collect();
                    let long = far.iter().copied().fold(1e-6, f64::max);
                    let under = |t: f64| touched.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map_or(self.items.len(), |x| x.1);
                    let steps: Vec<(f64, usize, f64, f64)> = steps.iter().skip(1).zip(&far).filter(|s| *s.1 > 0.1 * long).map(|(s, f)| (s.0, under(s.0), 0.9 * (f / long).max(0.3), 1.0)).chain(w.jumps.iter().filter(|j| j.at + j.air < self.long).map(|j| (j.at + j.air, under(j.at + j.air), j.speed, 1.0))).collect();
                    let old = told.knocks.len();
                    self.knocks(i, (p, paths), &steps, told);
                    let mut order: Vec<f64> = steps.iter().map(|s| s.0).collect();
                    order.sort_by(f64::total_cmp);
                    for k in told.knocks[old..].iter_mut() {
                        k.step = Some(crate::cues::Step { nth: order.iter().filter(|t| **t < k.at).count(), ..self.tread(i, k.at) });
                    }
                }
                None => self.knocks(i, (p, paths), &touched, told),
            }
            if it.ask.sound.as_ref().is_none_or(|s| !worded(&s.0)) {
                let own = it.ask.sound.clone().filter(|s| s.0 != "auto");
                let gain = it.ask.sound.as_ref().map_or(0.5, |s| s.1);
                let list = if it.ask.sound.is_some() { &mut told.sounds } else { &mut told.quiet };
                let mut last = -1.0;
                for t in touched.iter().filter(|t| t.2 > 0.7).take(40) {
                    if t.0 - last > 0.11 && list.iter().filter(|s| (s.1 - t.0).abs() < 0.03).count() < 2 && list.len() < 60 {
                        last = t.0;
                        let force = (t.2 / 6.0).clamp(0.12, 1.0);
                        let name = own.as_ref().map_or_else(|| format!("{} {:.2} {force:.2}", it.ask.made.unwrap_or("wood"), (0.6 / size.max(0.02)).sqrt().clamp(0.55, 2.2)), |s| s.0.clone());
                        list.push((name, t.0, gain * force, crate::sound::Written { before: format!("On {} write: ", it.ask.name()), text: format!("sound=\"{}\"{}", own.as_ref().map_or("auto", |s| s.0.as_str()), crate::sound::tail(it.ask.over)), gain }));
                    }
                }
            }
            let mut said = vec![];
            match (&it.ask.lands, start) {
                (Some(_), _) => said.push(format!("comes down from {} s", neat(p.here))),
                (None, Some(t)) => said.push(format!("{} at {} s", if it.ask.tips.is_some() { "tips over" } else if it.ask.push.is_some() { "sets off" } else if it.ask.hang.is_some() { "swings" } else if plan.held[i] { "is moved" } else { "falls" }, neat(t))),
                (None, None) => said.push("stands still the whole time".into()),
            }
            if let Some((_, w)) = self.walks.iter().find(|w| w.0 == i) {
                let (beat, steps) = (&w.beat, &w.steps);
                let far: Vec<f64> = steps.windows(2).map(|s| len(sub(s[1].2, s[0].2))).collect();
                let long = far.iter().copied().fold(0.0, f64::max);
                let slides = steps.iter().flat_map(|s| (0..r.paths[i].len()).filter(|k| (s.0 * RATE - 0.5..s.1 * RATE + 0.5).contains(&(*k as f64))).map(|k| { let d = sub(r.paths[i][k].0, s.2); if d[1] > 1e-6 { 0.0 } else { len([d[0], 0.0, d[2]]) } })).fold(0.0, f64::max);
                let list = if it.ask.sound.is_some() { &mut told.sounds } else { &mut told.quiet };
                for (s, f) in steps.iter().skip(1).zip(&far).filter(|s| *s.1 > 0.1 * long) {
                    if list.len() < 60 && it.ask.sound.as_ref().is_none_or(|s| !worded(&s.0)) {
                        let (name, gain) = it.ask.sound.clone().filter(|s| s.0 != "auto").unwrap_or((format!("{} {:.2} 0.30", it.ask.made.unwrap_or("rubber"), (0.6 / it.body.size.max(0.02)).sqrt().clamp(0.55, 2.2)), it.ask.sound.as_ref().map_or(0.5, |s| s.1)));
                        list.push((name, s.0, gain * (0.35 * f / long).max(0.12), crate::sound::Written { before: format!("On {} write: ", it.ask.name()), text: format!("sound=\"{}\"{}", it.ask.sound.as_ref().map_or("auto", |s| s.0.as_str()), crate::sound::tail(it.ask.over)), gain }));
                    }
                }
                said = vec![format!("takes {} steps, {} long at most, {} a second with both feet", far.iter().filter(|f| **f > 0.1 * long).count(), self.far(long), neat(*beat)), if slides < 1e-6 { "does not slide while it is down".into() } else { format!("slides {} while it is down", self.far(slides)) }];
                if long < 1e-6 {
                    said.remove(0);
                }
                if w.shift > 0.0 {
                    said.push(format!("the body goes {} over it", self.far(w.shift)));
                }
                for j in w.jumps.iter().filter(|j| j.at < self.long) {
                    let to = j.at + j.air;
                    said.push(format!("jumps {} high at {} s, lands at {} s", self.far(j.high), neat(j.at), neat(to)));
                    if to < self.long && it.ask.sound.as_ref().is_none_or(|s| !worded(&s.0)) {
                        let list = if it.ask.sound.is_some() { &mut told.sounds } else { &mut told.quiet };
                        let (name, gain) = it.ask.sound.clone().filter(|s| s.0 != "auto").unwrap_or((format!("{} {:.2} 0.60", it.ask.made.unwrap_or("rubber"), (0.6 / it.body.size.max(0.02)).sqrt().clamp(0.55, 2.2)), it.ask.sound.as_ref().map_or(0.5, |s| s.1)));
                        list.push((name, to, gain * (0.14 * j.speed).clamp(0.2, 0.8), crate::sound::Written { before: format!("On {} write: ", it.ask.name()), text: format!("sound=\"{}\"{}", it.ask.sound.as_ref().map_or("auto", |s| s.0.as_str()), crate::sound::tail(it.ask.over)), gain }));
                    }
                }
            } else if let Some(way) = self.turned(i, ruled) {
                said.clear();
                said.extend(way);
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
        let goals = std::mem::take(&mut told.lines);
        told.lines = lines.into_iter().take(16).map(|l| l.1).collect();
        told.lines.extend(goals);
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

impl Stage {
    fn legs(&mut self) {
        let body = |h: &rules::Hold| if let rules::Hold::Body(b, at) = h { Some((*b, *at)) } else { None };
        let held = |b: usize, but: usize| self.rules.iter().filter(|r| body(&r.b).is_some_and(|x| x.0 == b)).filter_map(|r| body(&r.a)).find(|p| p.0 != but);
        let mut found: Vec<(usize, [usize; 2], kinds::Leg)> = vec![];
        for (foot, ..) in &self.walks {
            for r in &self.rules {
                let (Some((f, on)), Some((shin, _))) = (body(&r.a), body(&r.b)) else { continue };
                if f != *foot {
                    continue;
                }
                let Some((thigh, _)) = held(shin, f) else { continue };
                let Some((hips, hip)) = held(thigh, shin) else { continue };
                if self.items[hips].body.fixed && self.items[hips].body.drive.is_some() {
                    found.push((hips, [shin, thigh], kinds::Leg { hip, ankle: add(self.items[f].body.rest, on), foot: f }));
                }
            }
        }
        let bodies: Vec<Body> = self.items.iter().map(|i| i.body.clone()).collect();
        let walks = std::mem::take(&mut self.walks);
        let parts: Vec<usize> = found.iter().flat_map(|f| [f.1[0], f.1[1], f.2.foot]).collect();
        let mut wholes: Vec<String> = vec![];
        walks.iter().filter(|w| found.iter().any(|f| f.2.foot == w.0) || w.1.shift > 0.0 || !w.1.jumps.is_empty()).for_each(|w| if !wholes.contains(&w.1.on) { wholes.push(w.1.on.clone()) });
        for whole in wholes {
            let mine: Vec<&(usize, kinds::Walk)> = walks.iter().filter(|w| w.1.on == whole).collect();
            let (legs, rest): (Vec<_>, Vec<_>) = found.into_iter().partition(|f| mine.iter().any(|w| w.0 == f.2.foot));
            found = rest;
            let Some(on) = legs.first().map(|f| f.0).or(self.named(&whole)).and_then(|h| bodies[h].drive.as_ref()) else { continue };
            let legs: Vec<kinds::Leg> = legs.into_iter().map(|f| f.2).collect();
            let dip = kinds::rides(on, &legs, &bodies, &mine.iter().map(|w| &w.1).collect::<Vec<_>>());
            for (i, it) in self.items.iter_mut().enumerate().filter(|i| i.1.ask.ids.contains(&whole)) {
                if it.body.fixed {
                    it.body.drive.iter_mut().flatten().zip(&dip).for_each(|(p, d)| p.0 = add(p.0, *d));
                }
                self.apart.extend(parts.iter().filter(|p| **p != i).map(|p| (i.min(*p), i.max(*p))));
            }
            self.dips.push((whole, dip));
        }
        self.walks = walks;
        for (k, a) in parts.iter().enumerate() {
            self.apart.extend(parts[k + 1..].iter().map(|b| (*a.min(b), *a.max(b))));
            self.apart.extend((0..self.planes.len()).map(|j| (*a, self.items.len() + j)));
        }
    }

    fn named(&self, id: &str) -> Option<usize> {
        let own = |i: &usize| self.items[*i].ask.ids.first().is_some_and(|x| x == id);
        let all: Vec<usize> = (0..self.items.len()).filter(|i| self.items[*i].ask.ids.iter().any(|x| x == id)).collect();
        let first = *all.iter().find(|i| own(i)).or(all.first())?;
        if !self.items[first].body.fixed {
            return Some(first);
        }
        let low = |i: usize| self.items[i].body.parts.iter().map(|p| p.reach().0[1]).fold(f64::MAX, f64::min);
        all.into_iter().filter(|i| self.items[*i].body.fixed).min_by(|a, b| low(*a).total_cmp(&low(*b)).then(a.cmp(b)))
    }

    pub fn tie(&mut self, own: &[Preset], ground: kinds::Ground) -> Result<(), String> {
        let mut bodies: Vec<Body> = self.items.iter().map(|i| i.body.clone()).collect();
        for i in 0..self.items.len() {
            let Some(spec) = &self.items[i].ask.kind else { continue };
            let name = self.items[i].ask.name();
            let (_, lines) = kinds::read(spec, own).map_err(|m| format!("{name} {m}"))?;
            let Some(l) = lines.iter().find(|l| l.word == "step") else { continue };
            let mut jumps: Vec<(f64, Option<f64>)> = vec![];
            for o in self.items.iter().filter_map(|i| i.ask.kind.as_ref()) {
                for x in kinds::read(o, own).map(|k| k.1).unwrap_or_default().iter().filter(|x| x.word == "step" && x.on() == l.on()) {
                    jumps.extend(kinds::jumps(x).map_err(|m| format!("{name} {m}"))?);
                }
            }
            jumps.sort_by(|a, b| a.0.total_cmp(&b.0));
            jumps.dedup_by(|a, b| a.0 == b.0);
            let find = |id: &str| self.named(id);
            let site = kinds::Site { flat: self.flat, unit: if self.flat { self.unit } else { 1.0 }, find: &find, bodies: &bodies, long: self.long };
            let w = kinds::walk(l, i, &site, &jumps, self.gravity, ground).map_err(|m| format!("{name} {m}"))?;
            bodies[i].drive = Some(w.drive.clone());
            self.items[i].body.drive = Some(w.drive.clone());
            let made = self.items[i].ask.made.unwrap_or("rubber");
            if let Some(s) = self.items[i].ask.sound.as_mut().filter(|s| s.0 == "auto") {
                s.0 = format!("{made} shoe");
            }
            self.walks.push((i, w));
        }
        if self.flat && !self.walks.is_empty() {
            return Err("moves=\"foot\" needs a <world>. In a flat film turn the legs with moves=\"walker\"".into());
        }
        let find = |id: &str| self.named(id);
        let site = kinds::Site { flat: self.flat, unit: if self.flat { self.unit } else { 1.0 }, find: &find, bodies: &bodies, long: self.long };
        let (mut all, mut apart) = (vec![], vec![]);
        for (i, it) in self.items.iter().enumerate() {
            let Some(spec) = &it.ask.kind else { continue };
            let name = it.ask.name();
            let (_, lines) = kinds::read(spec, own).map_err(|m| format!("{name} {m}"))?;
            all.extend(kinds::joints(&lines, i, &site).map_err(|m| format!("{name} {m}"))?);
            if let Some(l) = lines.iter().find(|l| l.word == "swing") {
                let (on, w) = self.beside(l, i, &bodies).map_err(|m| format!("{name} {m}"))?;
                all.push(kinds::swings(l, i, on, &self.walks[w].1, &site).map_err(|m| format!("{name} {m}"))?);
            }
            for (j, p) in self.planes.iter().enumerate() {
                if over(&it.body, &p.0) < it.body.size * 0.02 {
                    apart.push((i, self.items.len() + j));
                }
            }
            for (j, o) in self.items.iter().enumerate() {
                if i != j && (o.body.fixed || o.ask.kind.is_some()) && touching(&it.body, &o.body, [0.0; 3], 0.0, self.flat).is_some_and(|d| d < 1e-4) {
                    apart.push((i.min(j), i.max(j)));
                }
            }
        }
        self.apart.extend(apart);
        self.rules = all;
        self.limbs = self.hanging(&bodies);
        self.legs();
        Ok(())
    }

    fn hanging(&self, bodies: &[Body]) -> Vec<(usize, usize)> {
        let holds = |b: usize| self.rules.iter().find_map(|r| match (&r.law, &r.a, &r.b) {
            (rules::Law::Pin | rules::Law::Hinge { .. }, rules::Hold::Body(a, _), rules::Hold::Body(i, p)) if *i == b => Some((*a, add(bodies[b].rest, *p))),
            _ => None,
        });
        if self.flat {
            return vec![];
        }
        let mut out = vec![];
        for i in (0..self.items.len()).filter(|i| !bodies[*i].fixed) {
            let Some((mut on, mut top)) = holds(i) else { continue };
            let (lo, hi) = bounds(&bodies[i]);
            if (lo[1] + hi[1]) / 2.0 > top[1] - 0.2 * (hi[1] - lo[1]) {
                continue;
            }
            for _ in 0..6 {
                let Some((next, p)) = holds(on) else { break };
                (on, top) = (next, p);
            }
            let ids = &self.items[on].ask.ids;
            let whole = (0..self.items.len()).filter(|b| *b != on && bodies[*b].fixed && self.items[*b].ask.ids.iter().any(|x| ids.contains(x)));
            let above = whole.filter(|b| { let (lo, hi) = bounds(&bodies[*b]); lo[1] > top[1] - 0.15 * (hi[1] - lo[1]) });
            let big = |b: &usize| { let (lo, hi) = bounds(&bodies[*b]); len(sub(hi, lo)) };
            if let Some(head) = above.max_by(|a, b| big(a).total_cmp(&big(b)).then(b.cmp(a))) {
                out.push((i, head));
            }
        }
        out
    }

    fn inside(&self, r: &Run, told: &mut Told) {
        let place = |i: usize, k: usize| match (r.paths[i].get(k), &self.items[i].body.drive) {
            (Some(p), _) => *p,
            (None, Some(d)) => { let d = d[k.min(d.len() - 1)]; (d.0, d.1) }
            _ => ([0.0; 3], [0.0, 0.0, 0.0, 1.0]),
        };
        let own = |x: usize| self.items[x].ask.ids.iter().min_by_key(|n| self.items.iter().filter(|o| o.ask.ids.contains(n)).count()).cloned();
        for (i, head) in &self.limbs {
            let mut runs: Vec<(f64, f64, f64)> = vec![];
            for k in (0..r.paths[*i].len()).step_by(4) {
                let [a, b] = [*i, *head].map(|x| { let mut b = self.items[x].body.clone(); (b.at, b.q) = place(x, k); b });
                let deep = -touching(&a, &b, [0.0; 3], 0.0, false).unwrap_or(0.0);
                if deep < 0.02 * self.items[*head].body.size {
                    continue;
                }
                let t = k as f64 / RATE;
                match runs.last_mut().filter(|l| t - l.1 < 0.15) {
                    Some(l) => (l.1, l.2) = (t, l.2.max(deep)),
                    None => runs.push((t, t, deep)),
                }
            }
            for (from, to, deep) in runs.into_iter().take(4) {
                told.lines.push(format!("  {}  goes {} into {} from {} to {} s", self.items[*i].ask.name(), self.far(deep), own(*head).unwrap_or(self.items[*head].ask.name()), neat(from), neat(to)));
            }
            told.limbs.extend(own(*i).zip(own(*head)));
        }
    }

    fn tread(&self, i: usize, at: f64) -> crate::cues::Step {
        let it = &self.items[i];
        let Some((_, w)) = self.walks.iter().find(|w| w.0 == i) else { return Default::default() };
        let d = &w.drive;
        let end = d.len() - 1;
        let k = ((at * RATE - 1e-6).ceil() as usize).min(end);
        let low = |k: usize| d[k].0[1] - it.body.parts.iter().map(|p| p.far(d[k].1, [0.0, -1.0, 0.0])).fold(f64::MIN, f64::max);
        let ground = low(k);
        let mut j = k;
        while j > 0 && (j == k || low(j) <= ground + 1e-6 * it.body.size) {
            j -= 1;
        }
        let part = ((low(j) - ground) / (low(j) - low(j + 1)).max(1e-12)).clamp(0.0, 1.0);
        let level = |v: V| [v[0], 0.0, v[2]];
        let was = d[..k].iter().rposition(|p| len(level(sub(d[k].0, p.0))) > 0.5 * it.body.size).unwrap_or(0);
        let far = level(sub(d[k].0, d[was].0));
        let way = if len(far) > 1e-6 { unit(far) } else { rot(d[k].1, [1.0, 0.0, 0.0]) };
        let tilt = |j: usize| { let f = rot(spun(d[j].1, back(d[k].1)), way); exact::atan2(f[1], exact::hypot(f[0], f[2])).to_degrees() };
        let before = j.saturating_sub(1);
        let wide = (j + 1 - before).max(1) as f64 / RATE;
        let later = (((at + 0.1) * RATE) as usize).min(end);
        let feet: Vec<V> = self.walks.iter().filter(|o| o.1.on == w.on && o.0 != i).filter_map(|o| {
            let later = later.min(o.1.drive.len() - 1);
            let p = o.1.drive[later].0;
            (p[1] - o.1.base[later] < 1e-6).then_some(level(p))
        }).collect();
        let hips = self.named(&w.on).and_then(|h| Some((self.items[h].body.drive.as_ref()?, bounds(&self.items[h].body)))).map(|(d, (lo, hi))| {
            let p = d[later.min(d.len() - 1)];
            level(add(p.0, rot(p.1, mul(add(lo, hi), 0.5))))
        });
        let me = level(d[later].0);
        let load = match (feet.first(), hips) {
            (Some(o), Some(h)) if len(sub(me, *o)) > 1e-6 => (dot(sub(h, *o), sub(me, *o)) / dot(sub(me, *o), sub(me, *o))).clamp(0.0, 1.0),
            _ => 1.0,
        };
        let side = hips.map_or(0.0, |h| dot(sub(me, h), cross([0.0, 1.0, 0.0], way)));
        let clean = |v: f64| if v.abs() < 1e-9 { 0.0 } else { v };
        if let Some(jump) = w.jumps.iter().find(|j| (j.at + j.air - at).abs() < 1e-6) {
            let from = d[((jump.at * RATE) as usize).min(end)].0;
            return crate::cues::Step { nth: 0, left: side > 0.0, load, down: jump.speed, along: clean(len(level(sub(d[k].0, from))) / jump.air), turn: 0.0, flat: 0.0 };
        }
        crate::cues::Step { nth: 0, left: side > 0.0, load, down: clean((low(before) - low(j + 1)) / wide).max(0.0), along: clean(len(level(sub(d[j + 1].0, d[before].0))) / wide), turn: clean(tilt(j) + (tilt(j + 1) - tilt(j)) * part), flat: clean((k - j) as f64 / RATE - part / RATE).max(0.0) }
    }

    fn beside(&self, l: &kinds::Line, i: usize, bodies: &[Body]) -> Result<(usize, usize), String> {
        let bounds = |b: usize| bounds(&bodies[b]);
        let mid = |b: usize| { let (lo, hi) = bounds(b); mul(add(lo, hi), 0.5) };
        let away = |p: V, b: usize| { let (lo, hi) = bounds(b); len([0, 1, 2].map(|k| (lo[k] - p[k]).max(p[k] - hi[k]).max(0.0))) };
        let shoulder = { let (lo, hi) = bounds(i); [(lo[0] + hi[0]) / 2.0, hi[1], (lo[2] + hi[2]) / 2.0] };
        let foot = match l.get("foot") {
            Some(id) => {
                let f = self.named(id).ok_or(format!("there is nothing solid called {id} here"))?;
                self.walks.iter().position(|w| w.0 == f).ok_or(format!("{id} does not walk. Give it moves=\"foot on=#body\""))?
            }
            None => {
                let near = |w: &usize| { let on = &self.walks[*w].1.on; (0..self.items.len()).filter(|b| self.items[*b].ask.ids.contains(on)).map(|b| away(shoulder, b)).fold(f64::MAX, f64::min) };
                let best = (0..self.walks.len()).min_by(|a, b| near(a).total_cmp(&near(b))).ok_or("needs a figure with feet that walk, moves=\"foot on=#body\"")?;
                let on = &self.walks[best].1.on;
                let feet: Vec<usize> = (0..self.walks.len()).filter(|w| self.walks[*w].1.on == *on).collect();
                let hips = self.named(on).map_or([0.0; 3], mid);
                let out = |b: V| { let d = sub(b, hips); [d[0], 0.0, d[2]] };
                let same: Vec<usize> = feet.into_iter().filter(|w| { let o = self.walks[*w].1.over.first().copied().unwrap_or([0.0; 3]); dot(out(shoulder), o) > 0.02 * len(sub(shoulder, hips)) }).collect();
                match same[..] {
                    [one] => one,
                    _ => return Err("is not clearly on one side of a figure. Say which foot is on its side: foot=#footL".into()),
                }
            }
        };
        let on = match l.on() {
            Some(id) => self.named(id).ok_or(format!("there is nothing solid called {id} here"))?,
            None if l.get("elbow").is_some() => {
                let all = (0..self.items.len()).filter(|b| *b != i && self.items[*b].ask.kind.as_ref().is_some_and(|k| k.split_whitespace().next() == Some("upper-arm")));
                all.min_by(|a, b| away(shoulder, *a).total_cmp(&away(shoulder, *b)).then(a.cmp(b))).ok_or("has no upper arm. Give one moves=\"upper-arm\", or say on=#armL")?
            }
            None => {
                let whole = &self.walks[foot].1.on;
                let all = (0..self.items.len()).filter(|b| *b != i && bodies[*b].fixed && self.items[*b].ask.ids.contains(whole));
                let above = |b: usize| mid(b)[1] > shoulder[1];
                all.min_by(|a, b| above(*a).cmp(&above(*b)).then(away(shoulder, *a).total_cmp(&away(shoulder, *b))).then(a.cmp(b))).ok_or("has no body to hang on. Say on=#body")?
            }
        };
        Ok((on, foot))
    }

    fn joint(&self, i: usize) -> Option<usize> {
        self.rules.iter().position(|r| matches!(r.b, rules::Hold::Body(b, _) if b == i) && matches!(r.law, rules::Law::Hinge { .. } | rules::Law::Slide { .. }))
    }

    fn driven(&self, i: usize) -> bool {
        self.joint(i).is_some_and(|k| self.rules[k].motor.is_some())
    }

    fn pivot(&self, i: usize) -> Option<(V, V)> {
        let r = &self.rules[self.joint(i)?];
        match (&r.law, r.b) {
            (rules::Law::Hinge { axis, .. }, rules::Hold::Body(_, at)) => Some((*axis, mul(at, -1.0))),
            _ => None,
        }
    }

    fn throw(&self, i: usize, goal: &Goal, plan: &mut Plan, told: &mut Told) {
        let it = &self.items[i];
        let (b, g, name) = (&it.body, self.gravity, it.ask.name());
        let from = it.ask.falls.flatten().unwrap_or(0.0);
        let place = goal.place.clone().unwrap_or_default();
        let get = |k: usize| place.get(k).copied();
        let end: V = if self.flat { [get(0).unwrap_or(0.0) / self.unit, b.rest[1], 0.0] } else { [get(0).unwrap_or(0.0), b.rest[1], get(2).or(get(1)).unwrap_or(0.0)] };
        let low = b.parts.iter().map(|p| p.reach().0[1]).fold(f64::MAX, f64::min);
        let ground = if self.flat { b.rest[1] + low } else if place.len() == 3 { place[1] } else { 0.0 };
        let gap = sub(end, b.rest);
        let far = len(gap);
        if far < 1e-3 || g <= 0.0 {
            told.notes.push(format!("{name}: its goal is {}", if g <= 0.0 { "a place to rest, and without gravity nothing comes to rest" } else { "where it stands already. Give it another place" }));
            return;
        }
        let way = unit(gap);
        let round = cross([0.0, 1.0, 0.0], way);
        let fine = (0.01 * far).max(0.03 * b.size);
        let stands = goal.what == "stands";
        let run = |plan: &mut Plan, v: V, w: V| -> (V, f64, bool, f64) {
            plan.throw[i] = Some((v, w));
            let long = if stands { (from + 4.0).min(self.long) } else { self.long };
            let r = plan.all(long, true).0;
            let p = &r.paths[i];
            let l = p.len() - 1;
            let last = p[l];
            let quiet = len(sub(p[l].0, p[l.saturating_sub(12)].0)) < 0.01 * b.size;
            let up = rot(last.1, if self.flat { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] });
            let still = p.iter().rposition(|q| len(sub(q.0, last.0)) > 0.01 * b.size).map_or(0.0, |k| (k + 1) as f64 / RATE);
            (sub(last.0, b.rest), if self.flat { up[0] } else { up[1] }, quiet, still)
        };
        let miss = |at: V| { let d = sub(at, gap); [d[0], 0.0, d[2]] };
        let (lo, hi) = ([0, 1, 2].map(|k| b.rest[k].min(end[k]) - b.size), [0, 1, 2].map(|k| b.rest[k].max(end[k]) + b.size));
        plan.far = self.strands.iter().map(|n| {
            let (a, z) = n.net.at.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(a, z), p| ([0, 1, 2].map(|k| a[k].min(p[k])), [0, 1, 2].map(|k| z[k].max(p[k]))));
            let more = 0.3 * len(sub(z, a));
            let tied = n.net.ties.iter().any(|t| matches!(t.to, rules::Hold::Body(..)));
            !tied && !n.net.ties.is_empty() && [0, 2].iter().any(|k| a[*k] - more > hi[*k] || z[*k] + more < lo[*k])
        }).collect();
        let mut found: Option<(V, V, V, f64)> = None;
        let mut near: Option<(f64, V, V, V)> = None;
        if stands {
            let rise = ground - low - b.rest[1];
            'all: for (high, side) in [(1.0, -1.0), (1.0, 1.0), (1.8, -1.0), (1.8, 1.0)] {
                let top = rise.max(0.0) + (0.9 * b.size).max(0.25 * far) * high;
                let up = (2.0 * g * top).sqrt();
                let time = up / g + (2.0 * (top - rise) / g).sqrt();
                let spin = side * std::f64::consts::TAU * goal.to / time;
                let throw = |k: f64, to: V| (add(mul(to, 1.0 / time), [0.0, up, 0.0]), mul(round, spin * k));
                let mut good: Vec<(f64, V)> = vec![];
                for j in 0..18 {
                    let k = 0.76 + 0.02 * j as f64;
                    let (v, w) = throw(k, gap);
                    let (at, right, quiet, _) = run(plan, v, w);
                    if right > 0.995 && quiet {
                        good.push((k, at));
                    }
                    let d = len(miss(at)) + if right > 0.995 { 0.0 } else { 100.0 };
                    if near.is_none_or(|n| d < n.0) {
                        near = Some((d, v, w, at));
                    }
                }
                let turns: Vec<f64> = good.iter().map(|g| g.0).collect();
                good.sort_by(|a, b| {
                    let room = |k: f64| [-0.02, 0.02].iter().filter(|o| turns.iter().any(|g| (g - k - *o).abs() < 0.005)).count();
                    room(b.0).cmp(&room(a.0)).then(len(miss(a.1)).total_cmp(&len(miss(b.1))))
                });
                for (first, at) in good.into_iter().take(3) {
                    let (mut k, mut to, mut at) = (first, gap, at);
                    for _ in 0..8 {
                        if len(miss(at)) < fine {
                            let (v, w) = throw(k, to);
                            let (at, _, _, still) = run(plan, v, w);
                            found = Some((v, w, at, still));
                            break 'all;
                        }
                        to = sub(to, mul(miss(at), 0.8));
                        let next = [0.0, 0.01, -0.01, 0.02, -0.02, 0.03, -0.03, 0.05, -0.05].into_iter().find_map(|o| {
                            let (v, w) = throw(k + o, to);
                            let (now, right, quiet, _) = run(plan, v, w);
                            (right > 0.995 && quiet).then_some((k + o, now, v, w))
                        });
                        let Some((now, end, v, w)) = next else { break };
                        (k, at) = (now, end);
                        let d = len(miss(at));
                        if near.is_none_or(|n| d < n.0) {
                            near = Some((d, v, w, at));
                        }
                    }
                }
            }
        } else {
            let most = 1.5 * (2.0 * g * far).sqrt() + 1.0;
            let mut aim = way;
            for _ in 0..4 {
                let mut value = |plan: &mut Plan, x: f64| {
                    let (at, _, quiet, still) = run(plan, mul(aim, x), [0.0; 3]);
                    let d = len(miss(at));
                    if near.is_none_or(|n| d < n.0) {
                        near = Some((d, mul(aim, x), [0.0; 3], at));
                    }
                    (x, dot(at, way) - far, at, quiet, still)
                };
                let mut a = (0.0, -far, [0.0; 3], true, 0.0);
                let mut hit = None;
                for j in 1..=16 {
                    let x = j as f64 / 16.0;
                    let m = value(plan, most * x * (0.3 + 0.7 * x));
                    if m.1 >= 0.0 {
                        hit = Some(m);
                        break;
                    }
                    a = m;
                }
                let Some(mut b) = hit else { break };
                for _ in 0..14 {
                    if b.1.abs() < 0.5 * fine {
                        break;
                    }
                    let m = value(plan, (a.0 + b.0) / 2.0);
                    if m.1.abs() < 0.5 * fine {
                        b = m;
                    } else if m.1 < 0.0 { a = m } else { b = m }
                }
                if len(miss(b.2)) < fine && b.3 {
                    found = Some((mul(aim, b.0), [0.0; 3], b.2, b.4));
                    break;
                }
                let aside = sub(miss(b.2), mul(way, dot(miss(b.2), way)));
                if len(aside) < 0.5 * fine {
                    break;
                }
                aim = unit(sub(mul(aim, far), aside));
            }
        }
        plan.far.fill(false);
        let said = |v: V| if self.flat { format!("{:.0} px a second to the side and {:.0} up", v[0] * self.unit, v[1] * self.unit) } else { format!("a speed of {} {} {}", neat(v[0]), neat(v[1]), neat(v[2])) };
        let spot = |at: V| if self.flat { format!("{:.0} px", (b.rest[0] + at[0]) * self.unit) } else { format!("{} {}", neat(b.rest[0] + at[0]), neat(b.rest[2] + at[2])) };
        match (found, near) {
            (Some((v, w, at, still)), _) => {
                plan.throw[i] = Some((v, w));
                told.lines.push(format!("  {name}  reaches its goal: {} at {} ({}) from {} s, thrown with {}{}", if stands { "stands upright" } else { "stops" }, spot(at), if self.flat { "from the left" } else { "x z" }, neat(still), said(v), if stands { format!(" and {:.0}° a second of spin", len(w) * 57.29577951308232) } else { String::new() }));
            }
            (None, Some((_, v, w, at))) => {
                plan.throw[i] = Some((v, w));
                told.notes.push(format!("{name} does not reach its goal: at the nearest it {} at {}, not at {}. {}", if stands { "ends" } else { "comes to rest" }, spot(at), spot(gap), if stands { "Things with a wide foot stand up best: give it a lower bounce, a nearer place, or another number of turns" } else { "Something stops it, or the scene is too short for it to come to rest" }));
            }
            _ => {}
        }
    }

    fn reach(&self, plan: &mut Plan, told: &mut Told) {
        for i in 0..self.items.len() {
            let Some(goal) = self.items[i].ask.goal.clone() else { continue };
            if goal.throws() {
                self.throw(i, &goal, plan, told);
                continue;
            }
            let it = &self.items[i];
            let name = it.ask.name();
            let joint = self.joint(i);
            let turning = matches!(joint.map(|k| &self.rules[k].law), Some(rules::Law::Hinge { .. }));
            if goal.at > self.long {
                told.notes.push(format!("{name}: the goal is at {} s, after the scene ends ({} s)", neat(goal.at), neat(self.long)));
                continue;
            }
            if goal.what == "turn" && !turning {
                told.notes.push(format!("{name}: goal=\"turn …\" needs something it turns about, like moves=\"door\""));
                continue;
            }
            let push = matches!(it.ask.push, Some(Push::Speed(_)));
            let motor = !push && self.driven(i);
            if !push && !motor && !turning {
                told.notes.push(format!("{name}: a goal needs one thing the engine may choose. Give it push=\"1 0 0\" for the direction"));
                continue;
            }
            let unit = if goal.what == "turn" { 57.29577951308232 } else if self.flat { self.unit } else { 1.0 };
            let step = (goal.at * RATE).round() as usize;
            let value = |plan: &mut Plan, k: f64| -> f64 {
                if motor { plan.force[joint.unwrap_or(0)] = k } else { plan.gain[i] = k }
                let (r, said) = plan.all(goal.at + 0.05, true);
                let p = &r.paths[i];
                let s = step.min(p.len() - 1);
                match goal.what {
                    "turn" => said.angles[joint.unwrap_or(0)].get(s.saturating_sub(1)).map_or(0.0, |a| *a as f64) * unit,
                    "move" => len(sub(p[s].0, p[0].0)) * unit,
                    _ => len(sub(p[s].0, p[s.saturating_sub(2)].0)) * RATE / 2.0 * unit,
                }
            };
            let (from, to) = if motor { (0.02, 8.0) } else if push { (0.0, 8.0) } else if goal.to < 0.0 { (0.0, -14.0) } else { (0.0, 14.0) };
            let many = 16;
            let at = |j: usize| { let x = j as f64 / many as f64; from + (to - from) * x * (0.3 + 0.7 * x) };
            let all: Vec<(f64, f64)> = (0..=many).map(|j| (at(j), value(plan, at(j)))).collect();
            let fine = (goal.to.abs() * 0.01).max(if goal.what == "turn" { 0.5 } else { 0.01 * if self.flat { self.unit } else { 1.0 } });
            let mut found: Option<(f64, f64)> = all.iter().find(|a| (a.1 - goal.to).abs() < fine).copied();
            for w in all.windows(2) {
                if found.is_some_and(|f| f.0.abs() <= w[0].0.abs()) {
                    break;
                }
                if (w[0].1 - goal.to) * (w[1].1 - goal.to) > 0.0 {
                    continue;
                }
                let (mut a, mut b) = (w[0], w[1]);
                for _ in 0..12 {
                    let k = (a.0 + b.0) / 2.0;
                    let m = (k, value(plan, k));
                    if (m.1 - goal.to).abs() < fine {
                        found = Some(m);
                        break;
                    }
                    if (m.1 - goal.to) * (a.1 - goal.to) > 0.0 { a = m } else { b = m }
                }
                if found.is_some() {
                    break;
                }
            }
            let show = |v: f64| if goal.what == "turn" { format!("{v:.0}°") } else if self.flat { format!("{v:.0} px") } else { neat(v) };
            let with = |k: f64| if motor {
                format!("{k:.2} times the force of its motor")
            } else if let Some(Push::Speed(v)) = &it.ask.push {
                let v = mul(*v, k * if self.flat { self.unit } else { 1.0 });
                if self.flat { format!("push=\"{:.0} {:.0}\"", v[0], -v[1]) } else { format!("push=\"{} {} {}\"", neat(v[0]), neat(v[1]), neat(v[2])) }
            } else {
                format!("a shove of {:.0}° a second", k.abs() * 57.29577951308232)
            };
            let best = found.or_else(|| all.iter().min_by(|a, b| (a.1 - goal.to).abs().total_cmp(&(b.1 - goal.to).abs())).copied()).unwrap_or((1.0, 0.0));
            let word = match goal.what { "turn" => "turns", "move" => "goes", _ => "has a speed of" };
            if found.is_some() {
                let more = value(plan, best.0 * 1.02);
                let sharp = if (more - best.1).abs() > fine * 4.0 { format!(". Take care: 2% more gives {}", show(more)) } else { String::new() };
                told.lines.push(format!("  {name}  reaches its goal: {word} {} at {} s, with {}{sharp}", show(best.1), neat(goal.at), with(best.0)));
            } else {
                let end = joint.and_then(|k| match self.rules[k].law { rules::Law::Hinge { min, max, .. } if goal.what == "turn" => Some((min * unit, max * unit)), _ => None }).filter(|e| goal.to < e.0 - 0.5 || goal.to > e.1 + 0.5);
                told.notes.push(format!("{name} does not reach its goal: {word} {} at {} s at the nearest, not {}{}", show(best.1), neat(goal.at), show(goal.to), match end {
                    Some((a, b)) => format!(". Its hinge ends at {} and {}: give it another min or max", show(a), show(b)),
                    None => format!(", with {}. Give it more time, or take away what stops it", with(best.0)),
                }));
            }
            if motor { plan.force[joint.unwrap_or(0)] = best.0 } else { plan.gain[i] = best.0 }
        }
    }

    fn turned(&self, i: usize, ruled: &rules::Told) -> Option<Vec<String>> {
        let mine = |r: &rules::Rule| matches!(r.b, rules::Hold::Body(b, _) if b == i);
        if let Some(k) = self.rules.iter().position(|r| mine(r) && r.back.is_some()) {
            return Some(self.trails(k, ruled));
        }
        let k = self.rules.iter().position(|r| mine(r) && matches!(r.law, rules::Law::Hinge { .. } | rules::Law::Slide { .. }))?;
        let turns = matches!(self.rules[k].law, rules::Law::Hinge { .. });
        let all: Vec<f64> = ruled.angles[k].iter().map(|a| if turns { (*a as f64).to_degrees() } else { *a as f64 }).collect();
        let (first, last) = (*all.first()?, *all.last()?);
        let (word, tiny, unit) = if turns { ("turns", 1.0, "°") } else { ("slides", 0.01, "") };
        let show = |v: f64| if turns { format!("{v:.0}{unit}").replace("-0°", "0°") } else { self.far(v) };
        let (lo, hi) = all.iter().fold((f64::MAX, f64::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
        if hi - lo < tiny {
            return Some(vec![format!("does not {}", if turns { "turn" } else { "slide" })]);
        }
        let time = |k: usize| neat(k as f64 / RATE);
        let from = all.iter().position(|v| (v - first).abs() > tiny * 0.5).unwrap_or(0);
        let to = all.iter().rposition(|v| (v - last).abs() > tiny * 0.5).map_or(0, |k| k + 1);
        let mut peaks: Vec<(usize, f64)> = vec![(0, first)];
        let mut way = 0.0f64;
        for (k, v) in all.iter().enumerate() {
            let l = peaks.len() - 1;
            if (v - peaks[l].1) * way > 0.0 {
                peaks[l] = (k, *v);
            } else if (v - peaks[l].1).abs() > tiny * 3.0 {
                way = v - peaks[l].1;
                peaks.push((k, *v));
            }
        }
        let mut said = vec![if peaks.len() > 3 {
            format!("{} between {} and {}, {} times, from {} s", if turns { "swings" } else { "moves" }, show(lo), show(hi), peaks.len() - 1, time(from))
        } else {
            format!("{word} {} to {} from {} to {} s{}", show(first), show(last), time(from), time(to.min(all.len() - 1)), if (hi - last).abs() > tiny * 3.0 && (hi - first).abs() > tiny * 3.0 { format!(", as far as {}", show(hi)) } else if (lo - last).abs() > tiny * 3.0 && (lo - first).abs() > tiny * 3.0 { format!(", as far as {}", show(lo)) } else { String::new() })
        }];
        if let rules::Law::Hinge { min, max, .. } | rules::Law::Slide { min, max, .. } = self.rules[k].law {
            let k = if turns { 57.29577951308232 } else { 1.0 };
            for (v, end) in [(hi, max * k), (lo, min * k)] {
                if (v - end).abs() < tiny * 0.5 && end.abs() > tiny {
                    said.push(format!("stopped by its end at {}", show(end)));
                }
            }
        }
        for (t, b) in &ruled.broke {
            if *b == k {
                said.push(format!("breaks off at {} s", neat(*t)));
            }
        }
        Some(said)
    }

    fn gaps(&self, r: &Run, told: &mut Told) {
        for rule in self.rules.iter().filter(|r| matches!(r.law, rules::Law::Pin | rules::Law::Hinge { .. }) && r.soft == 0.0 && r.tears == 0.0) {
            let (rules::Hold::Body(a, pa), rules::Hold::Body(b, pb)) = (&rule.a, &rule.b) else { continue };
            let steps = r.paths[*b].len();
            let at = |i: usize, p: &V, k: usize| -> Option<V> {
                let (o, q) = match (r.paths[i].get(k), &self.items[i].body.drive) {
                    (Some(p), _) => *p,
                    (None, Some(d)) => { let d = d[k.min(d.len() - 1)]; (d.0, d.1) }
                    _ => ([0.0; 3], [0.0, 0.0, 0.0, 1.0]),
                };
                Some(add(o, rot(q, *p)))
            };
            let (when, gap) = (0..steps).filter_map(|k| Some((k, len(sub(at(*a, pa, k)?, at(*b, pb, k)?))))).fold((0, 0.0f64), |a, b| if b.1 > a.1 { b } else { a });
            if gap > 0.05 * self.items[*b].body.size {
                let legs = self.walks.iter().any(|w| w.0 == *a);
                told.notes.push(format!("{} comes off {} by {} at {} s: {}", self.who(*b), self.who(*a), self.far(gap), neat(when as f64 / RATE), if legs { "the leg is too short for this step. Let the body stand lower, so the knees bend a little, or give both feet a higher beat" } else { "what holds it is pulled two ways. Look at its min and max, or at what stands in its way" }));
            }
        }
    }

    fn trails(&self, k: usize, ruled: &rules::Told) -> Vec<String> {
        let all: Vec<f64> = ruled.angles[k].iter().map(|a| (*a as f64).to_degrees().abs()).collect();
        let on = match (self.rules[k].a, self.rules[k].b) {
            (rules::Hold::Body(a, _), rules::Hold::Body(b, _)) => self.items[b].ask.kind.as_ref().and_then(|k| k.split([' ', '=', ',']).find(|w| w.starts_with('#'))).map_or(self.who(a), str::to_string),
            _ => "its place".into(),
        };
        let (at, most) = all.iter().enumerate().fold((0, 0.0f64), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        if most < 1.0 {
            return vec![format!("does not swing on {on}: that moves too slowly, or not at all")];
        }
        let time = |k: usize| neat(k as f64 / RATE);
        vec![format!("follows {on} and swings up to {most:.0}° ({} s)", time(at))]
    }

    fn strung(&self, r: &Run, ruled: &rules::Told, told: &mut Told) {
        let _ = r;
        for (n, s) in self.strands.iter().zip(&ruled.nets) {
            let loose = n.net.ties.is_empty();
            let mut said = vec![match n.net.free {
                Some(t) => format!("is let go at {} s", neat(t)),
                None if loose => "falls from the start".into(),
                None if n.net.wind != [0.0; 3] => "moves in the wind".into(),
                None => "hangs".to_string(),
            }];
            let mut met: Vec<(String, f64)> = vec![];
            for (t, k, _) in &s.met {
                let who = self.who(*k);
                if !met.iter().any(|m| m.0 == who) {
                    met.push((who, *t));
                }
            }
            if !met.is_empty() {
                said.push(format!("touches {}", met.iter().take(4).map(|m| format!("{} at {} s", m.0, neat(m.1))).collect::<Vec<_>>().join(", ")));
            }
            said.push(s.still.map_or("still moving at the end".into(), |t| format!("still from {} s", neat(t))));
            if s.over > 0.09 {
                told.notes.push(format!("{} is stretched by {:.0}% at the end: what hangs on it is too heavy, or its ends move too far apart. Make it longer or the load lighter", n.name, s.over * 100.0));
            }
            told.lines.push(format!("  {}  {}", n.name, said.join("; ")));
            for id in &n.ids {
                let mut put = |what: &'static str, other: Option<String>, at: f64, speed: f64| told.events.push(Event { id: id.clone(), what, other, at, speed });
                if let Some(t) = n.net.free.or(loose.then_some(0.0)) {
                    put("starts", None, t, 0.0);
                }
                for (t, k, v) in &s.met {
                    if let Some(o) = self.items.get(*k) {
                        o.ask.ids.iter().filter(|x| !n.ids.contains(x)).for_each(|x| put("meets", Some(x.clone()), *t, *v));
                    }
                }
                if let Some(m) = s.met.first() {
                    put("lands", None, m.0, m.2);
                }
                if let Some(t) = s.still {
                    put("ends", None, t, 0.0);
                }
            }
        }
        if !self.strands.is_empty() {
            told.events.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
    }
}

fn degrees(q: Q) -> f64 {
    let a = 2.0 * exact::atan2(q[2], q[3]).to_degrees();
    a - 360.0 * (a / 360.0).round()
}

pub fn euler(q: Q) -> [f64; 3] {
    let (x, y, z) = (rot(q, [1.0, 0.0, 0.0]), rot(q, [0.0, 1.0, 0.0]), rot(q, [0.0, 0.0, 1.0]));
    let up = (-z[1]).clamp(-1.0, 1.0);
    let a = exact::asin(up);
    let (b, c) = if up.abs() < 0.99999 { (exact::atan2(z[0], z[2]), exact::atan2(x[1], y[1])) } else { (exact::atan2(-x[2], x[0]), 0.0) };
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
    let lean = { let c = local.as_coeffs(); exact::atan2(c[1], c[0]) };
    let mut slant = 0.0;
    let all: Vec<[f64; 5]> = p.steps.iter().enumerate().map(|(k, (at, q))| {
        let g = p.give.get(k).copied().unwrap_or(WHOLE);
        if let Some(w) = p.give.get(k).filter(|g| g.tall != 1.0).or(p.give.get(k + 1).filter(|g| g.tall != 1.0)) {
            let w = if w.way[1] < 0.0 { mul(w.way, -1.0) } else { w.way };
            slant = exact::atan2(-w[1], w[0]);
        }
        let at = add(*at, g.off);
        let press = if g.tall == 1.0 { Affine::IDENTITY } else { Affine::rotate(slant) * Affine::scale_non_uniform(g.tall, 1.0 / g.tall) * Affine::rotate(-slant) };
        let raw = -2.0 * exact::atan2(q[2], q[3]);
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

pub fn flat(nodes: &mut [Node], wishes: Vec<Wish>, scene: &dyn Fn(&str) -> Option<String>, size: (f64, f64), long: f64, own: &[Preset]) -> Result<Told, String> {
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
    let mut stage = Stage { items: vec![], planes: vec![], under: vec![], gravity, flat: true, placed: false, long, unit, strands: vec![], rules: vec![], apart: vec![], walks: vec![], dips: vec![], limbs: vec![] };
    if edges != "off" {
        stage.planes.push((Plane { n: [0.0, 1.0, 0.0], d: -h / unit, only: None }, "the bottom edge".into()));
        if edges != "floor" {
            stage.planes.push((Plane { n: [1.0, 0.0, 0.0], d: 0.0, only: None }, "the left edge".into()));
            stage.planes.push((Plane { n: [-1.0, 0.0, 0.0], d: -w / unit, only: None }, "the right edge".into()));
        }
    }
    let mut targets: Vec<Option<Target>> = vec![];
    let mut lines: Vec<(usize, usize, Ask)> = vec![];
    for Wish { node, group, mut ask } in wishes {
        if let Some(spec) = &ask.kind {
            let (kind, rules) = kinds::read(spec, own).map_err(|m| format!("{} {m}", ask.name()))?;
            if let Some(form) = rules.iter().find(|l| l.word == "points") {
                match (&nodes[node].kind, group) {
                    (Kind::Drawing(_), Some(g)) if form.args.first().is_some_and(|a| a == "line") && kind != "chain" => lines.push((node, g, ask)),
                    (Kind::Drawing(_), _) if form.args.first().is_some_and(|a| a == "line") && kind != "chain" => return Err(format!("{}: moves=\"{kind}\" goes on the <path> or <line> itself, not on the <svg>", ask.name())),
                    _ => return Err(format!("{}: moves=\"{kind}\" is for {}", ask.name(), if kind == "rope" { "a <path> or <line> in an <svg>, or shape=\"rope\" in a <world>" } else { "a mesh in a <world>" })),
                }
                continue;
            }
        }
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
                        let turn = (-exact::atan2(c[1], c[0]) * 1e6).round() / 1e6;
                        ([even(c[4] / unit), even(-c[5] / unit), 0.0], about([0.0, 0.0, 1.0], turn), o > 0.05)
                    }).collect());
                }
            }
            let origin = body.rest;
            stage.items.push(Item { ask, body, origin, drop: high / unit });
            targets.push(moves.then_some(target));
        }
    }
    let mut drawn: Vec<(usize, usize, Affine)> = vec![];
    for (node, g, ask) in lines {
        let n = &nodes[node];
        let Kind::Drawing(d) = &n.kind else { continue };
        let Some((k, p)) = d.pieces.iter().enumerate().find(|(_, p)| p.groups.contains(&g)) else { continue };
        let m = p.groups.iter().fold(vector_fit(d.view, n.rect), |m, k| m * d.groups[*k].place);
        let stops: Vec<V> = dots(&p.path, m).into_iter().next().unwrap_or_default().iter().map(|q| [q[0] / unit, -q[1] / unit, 0.0]).collect();
        let far: f64 = stops.windows(2).map(|p| len(sub(p[1], p[0]))).sum();
        if stops.len() < 2 || far < 1e-3 {
            return Err(format!("{}: a rope needs a path with a length, like <path d=\"M100 100 L100 500\"/>", ask.name()));
        }
        let thick = (p.width * m.determinant().abs().sqrt() / 2.0 / unit).max(0.002);
        let count = ((far / (thick * 1.6).max(far / 50.0)).round() as usize).clamp(6, 60) + 1;
        let at = kinds::strung(&stops, count);
        let bodies: Vec<Body> = stage.items.iter().map(|i| i.body.clone()).collect();
        let find = |id: &str| stage.items.iter().position(|i| i.ask.ids.first().is_some_and(|x| x == id)).or_else(|| stage.items.iter().position(|i| i.ask.ids.iter().any(|x| x == id)));
        let site = kinds::Site { flat: true, unit, find: &find, bodies: &bodies, long };
        let name = ask.name();
        let (_, rules) = kinds::read(ask.kind.as_deref().unwrap_or("rope"), own)?;
        let (net, _) = kinds::net(&rules, kinds::Form::Line { at, thick, long: far }, &name, ask.mass, ask.falls.map(|f| f.unwrap_or(0.0)), &site)?;
        drawn.push((node, k, m.inverse() * Affine::scale_non_uniform(unit, -unit)));
        stage.strands.push(Strand { net, name, ids: ask.ids.clone() });
    }
    stage.tie(own, &|_, _| None)?;
    let (paths, mut told) = stage.solve();
    crate::cues::flat(&mut told.knocks, w / unit);
    for ((node, k, back), spun) in drawn.into_iter().zip(&told.nets) {
        if let Kind::Drawing(d) = &mut nodes[node].kind {
            d.pieces[k].live = Some(Box::new(crate::vector::Alive::Net { spun: spun.clone(), back }));
        }
    }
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
                    (style.opacity, style.tf, style.own, style.blur, style.cut) = (1.0, vec![], [None; 3], 0.0, None);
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
        for n in s.nodes.iter().filter(|_| !t.limbs.is_empty()) {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            if let Some(w) = spots.world.get().as_ref() {
                w.fronted(&t.limbs, film.reads(s)).into_iter().for_each(|l| out += &format!("{l}\n"));
            }
        }
    }
    out
}
