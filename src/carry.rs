use crate::{
    draw,
    film::{Enter, Film, Frame, Frames, Kind, Move, Problem},
    style::{Anim, Ease, Len, Tf},
    track::{self, Who},
    world::carry::Shift,
};
use std::{path::Path, sync::Arc};
use vello_cpu::kurbo::{Affine, Point, Rect};

const LONG: f64 = 0.65;

#[derive(Clone, Debug)]
pub enum Body {
    Flat(Who),
    Solid(usize, usize, Vec<usize>),
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: (f64, f64),
    pub size: (f64, f64),
    pub turn: Option<f64>,
    pub speed: (f64, f64),
    pub grow: f64,
    pub spin: f64,
}

struct Taken {
    body: Body,
    name: String,
    label: String,
}

pub fn early(u: f64) -> f64 {
    1.0 - u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
}

pub fn late(u: f64) -> f64 {
    u - u * u * u * (6.0 - 8.0 * u + 3.0 * u * u)
}

fn wrap(a: f64) -> f64 {
    a - 360.0 * (a / 360.0).round()
}

type Held = Arc<Option<crate::world::World>>;

struct Stage(Held);

impl std::ops::Deref for Stage {
    type Target = crate::world::World;

    fn deref(&self) -> &crate::world::World {
        self.0.as_ref().as_ref().unwrap_or_else(|| unreachable!())
    }
}

fn world(film: &Film, s: usize, n: usize) -> Option<(&crate::clip::Clip, Stage)> {
    match &film.scenes[s].nodes[n].kind {
        Kind::Clip(c) => c.spots.as_ref().map(|x| x.world.get()).filter(|w| w.is_some()).map(|w| (c, Stage(w))),
        _ => None,
    }
}

fn points(film: &Film, b: &Body, t: f64) -> Vec<[f64; 2]> {
    let size = (film.w as f64, film.h as f64);
    let lens = |s: usize| draw::through(draw::lens(&film.scenes[s], t, size), 1.0, size);
    let put = |m: Affine, x: f64, y: f64| {
        let q = m * Point::new(x, y);
        [q.x, q.y]
    };
    match b {
        Body::Flat(w) => {
            let m = lens(w.scene());
            track::clouds(film, *w, t).concat().into_iter().map(|p| put(m, p[0], p[1])).collect()
        }
        Body::Solid(s, n, who) => {
            let Some((c, w)) = world(film, *s, *n) else { return vec![] };
            let m = lens(*s) * track::placed_clip(film, *s, *n, t, c.size);
            w.flat(who, t, c.size.0 as usize, c.size.1 as usize).into_iter().map(|p| put(m, p[0], p[1])).collect()
        }
    }
}

fn turn(film: &Film, b: &Body, t: f64) -> Option<f64> {
    match b {
        Body::Flat(w) => Some(track::turn(film, *w, t)),
        Body::Solid(s, n, who) => world(film, *s, *n)?.1.lean(who, t),
    }
}

fn bounds(p: &[[f64; 2]]) -> Rect {
    p.iter().fold(Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN), |r, p| Rect::new(r.x0.min(p[0]), r.y0.min(p[1]), r.x1.max(p[0]), r.y1.max(p[1])))
}

fn mean(p: &[[f64; 2]]) -> (f64, f64) {
    let n = p.len().max(1) as f64;
    p.iter().fold((0.0, 0.0), |a, p| (a.0 + p[0] / n, a.1 + p[1] / n))
}

pub fn pose(film: &Film, b: &Body, t: f64, near: f64) -> Option<Pose> {
    let (p, q) = (points(film, b, t), points(film, b, near));
    if p.is_empty() {
        return None;
    }
    let r = bounds(&p);
    let (c, dt) = (r.center(), near - t);
    let mut out = Pose { at: (c.x, c.y), size: (r.width().max(0.5), r.height().max(0.5)), turn: turn(film, b, t), speed: (0.0, 0.0), grow: 0.0, spin: 0.0 };
    if q.is_empty() {
        return Some(out);
    }
    if p.len() != q.len() {
        let c = bounds(&q).center();
        out.speed = ((c.x - out.at.0) / dt, (c.y - out.at.1) / dt);
        return Some(out);
    }
    let (a, z) = (mean(&p), mean(&q));
    let (mut dot, mut cross, mut all) = (0.0, 0.0, 0.0);
    for (p, q) in p.iter().zip(&q) {
        let (px, py, qx, qy) = (p[0] - a.0, p[1] - a.1, q[0] - z.0, q[1] - z.1);
        dot += px * qx + py * qy;
        cross += px * qy - py * qx;
        all += px * px + py * py;
    }
    let (k, angle) = if all > 1e-6 { (dot.hypot(cross) / all, cross.atan2(dot)) } else { (1.0, 0.0) };
    let (s, o) = angle.sin_cos();
    let (x, y) = (out.at.0 - a.0, out.at.1 - a.1);
    let to = (z.0 + k * (x * o - y * s), z.1 + k * (x * s + y * o));
    out.speed = ((to.0 - out.at.0) / dt, (to.1 - out.at.1) / dt);
    out.grow = k.max(1e-3).ln() / dt;
    out.spin = angle.to_degrees() / dt;
    Some(out)
}

fn before(film: &Film, i: usize, b: &Body) -> Option<Pose> {
    let t = film.scenes[i].start - film.scenes[i - 1].start - 1e-6;
    pose(film, b, t, t - 1.0 / film.fps as f64)
}

fn after(film: &Film, b: &Body) -> Option<Pose> {
    pose(film, b, 1e-6, 1.0 / film.fps as f64)
}

pub fn speed_of(film: &Film, i: usize, node: usize) -> (f64, f64) {
    before(film, i, &Body::Flat(Who::Node(i - 1, node))).map_or((0.0, 0.0), |p| p.speed)
}

pub fn stage_name(film: &Film, s: usize, name: &str) -> Option<Body> {
    (0..film.scenes[s].nodes.len()).filter_map(|n| world(film, s, n).map(|(c, w)| (n, c, w))).find_map(|(n, c, w)| {
        let k = c.spots.as_ref()?.names.iter().position(|x| x.0 == name)?;
        Some(Body::Solid(s, n, w.members(k)))
    })
}

pub fn stage(film: &Film, i: usize, name: &str, old: bool) -> Option<(Rect, (f64, f64))> {
    let body = stage_name(film, i - old as usize, name)?;
    let p = if old { before(film, i, &body) } else { pose(film, &body, film.scenes[i].over + 0.01, film.scenes[i].over + 0.02) }?;
    let (x, y) = (p.size.0 / 2.0, p.size.1 / 2.0);
    Some((Rect::new(p.at.0 - x, p.at.1 - y, p.at.0 + x, p.at.1 + y), p.speed))
}

pub fn slip(film: &Film, i: usize, (a, b): (usize, usize), at: f64, time: f64) -> Option<((f64, f64), (f64, f64))> {
    let dt = 1.0 / film.fps as f64;
    let old = pose(film, &Body::Flat(Who::Node(i, a)), at - 1e-6, at - dt)?;
    let new = pose(film, &Body::Flat(Who::Node(i, b)), at + 0.002, at + 0.002 + dt)?;
    let off = (old.at.0 - new.at.0, old.at.1 - new.at.1);
    let v = (old.speed.0 - new.speed.0, old.speed.1 - new.speed.1);
    (old.speed.0.hypot(old.speed.1) * dt > 0.4 && v.0.hypot(v.1) * dt > 0.4 && time > 0.05).then_some((off, v))
}

fn title(label: &str) -> String {
    label.split(' ').next().unwrap_or(label).to_string()
}

fn joins(film: &Film, s: usize) -> Vec<Taken> {
    let mut out = vec![];
    for (n, node) in film.scenes[s].nodes.iter().enumerate() {
        if let Some(j) = &node.join {
            out.push(Taken { body: Body::Flat(Who::Node(s, n)), name: j.clone(), label: title(&node.label) });
        }
        if let Kind::Drawing(d) = &node.kind {
            out.extend(d.groups.iter().enumerate().filter_map(|(g, x)| x.join.as_ref().map(|j| Taken { body: Body::Flat(Who::Group(s, n, g)), name: j.clone(), label: x.name.clone() })));
        }
        if let Some((_, w)) = world(film, s, n) {
            out.extend(w.joins().iter().map(|j| Taken { body: Body::Solid(s, n, j.who.clone()), name: j.name.clone(), label: j.label.clone() }));
        }
    }
    out
}

fn source(film: &Film, s: usize, name: &str) -> Option<Body> {
    if !name.starts_with('#') {
        return joins(film, s).into_iter().find(|t| t.name == name).map(|t| t.body);
    }
    track::find(film, name, s).filter(|w| w.scene() == s).map(|w| match w {
        Who::Prop(s, n, k) => Body::Solid(s, n, world(film, s, n).map_or(vec![], |x| x.1.members(k))),
        w => Body::Flat(w),
    })
}

#[derive(Clone, Copy, Default)]
struct Plan {
    x: f64,
    y: f64,
    size: (f64, f64),
    turn: f64,
    speed: (f64, f64),
    grow: f64,
    spin: f64,
}

impl Plan {
    fn at(&self, u: f64, long: f64) -> (f64, f64, (f64, f64), f64) {
        let (a, b) = (early(u), late(u) * long);
        let k = |v: f64| (v * a + self.grow * b).exp();
        (self.x * a + self.speed.0 * b, self.y * a + self.speed.1 * b, (k(self.size.0), k(self.size.1)), self.turn * a + self.spin * b)
    }
}

struct Hand<'a> {
    film: &'a mut Film,
    body: Body,
    long: f64,
    set: bool,
}

impl Hand<'_> {
    fn write(&mut self, p: &Plan) {
        let n = (self.long * self.film.fps as f64 * 2.0).ceil().max(4.0) as usize;
        if let Body::Solid(s, k, who) = &self.body {
            let Some((c, w)) = world(self.film, *s, *k) else { return };
            let path: Vec<Shift> = (0..=n).map(|i| p.at(i as f64 / n as f64, self.long)).map(|(x, y, k, turn)| Shift { x, y, size: (k.0 * k.1).sqrt(), turn }).collect();
            w.hold(who, self.long / n as f64, &path, (c.size.0 as usize, c.size.1 as usize));
            return;
        }
        let frames = (0..=n).map(|i| {
            let u = i as f64 / n as f64;
            let (x, y, k, a) = p.at(u, self.long);
            Frame { at: u, tf: Some(vec![Tf::Move(Len::Px(x), Len::Px(y)), Tf::Rotate(a), Tf::Scale(k.0, k.1)]), ..Default::default() }
        }).collect();
        let anim = Anim { name: "fade".into(), dur: self.long, delay: 0.0, ease: Ease::Linear, count: 1.0, alternate: false, reverse: false, before: true, after: true };
        let made = Move { anim, frames: Arc::new(Frames(frames)) };
        let moves = match self.body {
            Body::Flat(Who::Node(s, n)) => &mut self.film.scenes[s].nodes[n].moves,
            Body::Flat(Who::Group(s, n, g)) => match &mut self.film.scenes[s].nodes[n].kind {
                Kind::Drawing(d) => &mut d.groups[g].moves,
                _ => return,
            },
            _ => return,
        };
        if self.set {
            moves.pop();
        }
        moves.push(made);
        self.set = true;
    }

    fn plain(&self) -> bool {
        let Body::Flat(Who::Node(s, n)) = self.body else { return false };
        let n = &self.film.scenes[s].nodes[n];
        matches!(n.kind, Kind::Box) && n.kids.is_empty()
    }

    fn probe(&mut self, x: f64, y: f64, own: &Pose) -> (f64, f64) {
        self.write(&Plan { x, y, ..Default::default() });
        after(self.film, &self.body).map_or((x, y), |q| (q.at.0 - own.at.0, q.at.1 - own.at.1))
    }

    fn take(&mut self, old: &Pose) -> bool {
        let done = self.carry(old);
        if !done {
            self.undo();
        }
        done
    }

    fn undo(&mut self) {
        match self.body {
            Body::Solid(s, k, ref who) => {
                if let Some((_, w)) = world(self.film, s, k) {
                    w.drop_carry(who);
                }
            }
            Body::Flat(Who::Node(s, n)) if self.set => drop(self.film.scenes[s].nodes[n].moves.pop()),
            Body::Flat(Who::Group(s, n, g)) if self.set => {
                if let Kind::Drawing(d) = &mut self.film.scenes[s].nodes[n].kind {
                    d.groups[g].moves.pop();
                }
            }
            _ => {}
        }
        self.set = false;
    }

    fn carry(&mut self, old: &Pose) -> bool {
        let Some(own) = after(self.film, &self.body) else { return false };
        let (a, b) = (self.probe(20.0, 0.0, &own), self.probe(0.0, 20.0, &own));
        let whole = (a.0 * b.1 - a.1 * b.0) / 400.0;
        if whole.abs() < 1e-6 {
            return false;
        }
        let back = |x: f64, y: f64| ((x * b.1 - y * b.0) / 20.0 / whole, (y * a.0 - x * a.1) / 20.0 / whole);
        let each = self.plain();
        let mut p = Plan::default();
        self.write(&p);
        for round in 0..6 {
            let Some(new) = after(self.film, &self.body) else { return false };
            let d = back(old.at.0 - new.at.0, old.at.1 - new.at.1);
            (p.x, p.y) = (p.x + d.0, p.y + d.1);
            let k = ((old.size.0 / new.size.0).ln(), (old.size.1 / new.size.1).ln());
            let k = if each { k } else { ((k.0 + k.1) / 2.0, (k.0 + k.1) / 2.0) };
            p.size = (p.size.0 + k.0, p.size.1 + k.1);
            if let (Some(a), Some(b)) = (old.turn, new.turn) {
                p.turn += wrap(a - b);
            }
            let v = back(old.speed.0 - new.speed.0, old.speed.1 - new.speed.1);
            p.speed = (p.speed.0 + v.0, p.speed.1 + v.1);
            p.grow = (p.grow + old.grow - new.grow).clamp(-3.0, 3.0);
            p.spin += old.spin - new.spin;
            if round == 1 && p.turn * p.spin > 0.0 && 360.0 - p.turn.abs() < p.spin.abs() * self.long * 1.3 {
                p.turn -= 360.0 * p.spin.signum();
            }
            self.write(&p);
        }
        true
    }
}

pub fn comes(film: &Film, (s, n, piece): (usize, usize, Option<usize>)) -> bool {
    let node = &film.scenes[s].nodes[n];
    let Kind::Drawing(d) = &node.kind else { return false };
    let mut names: Vec<&String> = node.parents.iter().filter_map(|p| film.scenes[s].nodes[*p].join.as_ref()).chain(&node.join).collect();
    names.extend(piece.iter().flat_map(|p| &d.pieces[*p].groups).filter_map(|g| d.groups[*g].join.as_ref()));
    s > 0 && names.into_iter().any(|name| source(film, s - 1, name).is_some())
}

pub fn join(film: &mut Film, cache: &Path, problems: &mut Vec<Problem>) {
    for i in 0..film.scenes.len() {
        for new in joins(film, i) {
            let name = &new.name;
            let (place, start) = (film.scenes[i].id.clone(), film.scenes[i].start);
            let mut say = |text: String, time| problems.push(Problem { error: false, code: "attribute", text, place: place.clone(), time });
            let Some(old) = i.checked_sub(1).and_then(|b| source(film, b, name)) else {
                if name.starts_with('#') {
                    say(format!("join=\"{name}\" takes over what has that id in the scene before, and nothing visible there has id=\"{}\" at its end", &name[1..]), None);
                } else if i + 1 >= film.scenes.len() || !joins(film, i + 1).iter().any(|t| t.name == *name) {
                    say(format!("join=\"{name}\" needs the same join on an element of the scene before or after this one"), None);
                }
                continue;
            };
            let Some(was) = before(film, i, &old) else {
                say(format!("join=\"{name}\": it is already gone when the scene before ends, so nothing can be carried over"), Some((start, start)));
                continue;
            };
            let long = LONG.min(film.scenes[i].dur * 0.9);
            if !(Hand { film, body: new.body.clone(), long, set: false }).take(&was) {
                say(format!("join=\"{name}\" on {}: it is not there in the first frame of its scene, so it can't go on from {name}. Take away its at= or its entrance", new.label), Some((start, start)));
            }
        }
        for n in 0..film.scenes[i].nodes.len() {
            let Some((c, w)) = world(film, i, n).filter(|x| !x.1.joins().is_empty()) else { continue };
            let mark = crate::film::hash(format!("{}|{}", c.tag, w.carries()).as_bytes());
            let Some(lent) = c.spots.as_ref().map(|x| x.world.clone()) else { continue };
            crate::clear::dress(film, (i, n), lent, mark, cache, false);
        }
    }
}

type Seen = (String, Pose, f64);

fn things(film: &Film, s: usize) -> Vec<(Body, String, f64)> {
    let mut out = vec![];
    for (n, node) in film.scenes[s].nodes.iter().enumerate().skip(1).filter(|(_, n)| !n.quiet) {
        let name = title(&node.label);
        let own = Body::Flat(Who::Node(s, n));
        match &node.kind {
            Kind::Drawing(d) => {
                let inner: Vec<usize> = (0..d.groups.len()).filter(|g| d.groups[*g].name.starts_with('#') || d.groups[*g].join.is_some()).collect();
                if inner.is_empty() || name.starts_with('#') || node.join.is_some() {
                    out.push((own, name, 0.9));
                }
                out.extend(inner.into_iter().map(|g| (Body::Flat(Who::Group(s, n, g)), d.groups[g].name.clone(), 1.0)));
            }
            Kind::Clip(c) => match world(film, s, n) {
                Some((_, w)) => out.extend(c.spots.iter().flat_map(|x| x.names.iter().enumerate()).filter(|x| x.1.1).map(|(k, x)| (Body::Solid(s, n, w.members(k)), x.0.clone(), 1.0))),
                None => out.push((own, name, 0.9)),
            },
            Kind::Text(_) if node.style.fills.is_empty() => out.push((own, name, 0.2)),
            _ if name.starts_with('#') || !node.style.fills.is_empty() => out.push((own, name, 0.6)),
            _ => {}
        }
    }
    out
}

fn shown(film: &Film, list: Vec<(Body, String, f64)>, of: &dyn Fn(&Body) -> Option<Pose>) -> Vec<Seen> {
    let (w, h) = (film.w as f64, film.h as f64);
    let side = |c: f64, s: f64, all: f64| ((c + s / 2.0).min(all) - (c - s / 2.0).max(0.0)).max(0.0);
    let mut out: Vec<Seen> = list.into_iter().filter_map(|(b, name, k)| {
        let p = of(&b)?;
        let share = side(p.at.0, p.size.0, w) * side(p.at.1, p.size.1, h) / (w * h);
        (share > 0.003 && share < 0.7 && p.size.0 < w * 1.3).then_some((name, p, share * k))
    }).collect();
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    out
}

fn moving(p: &Pose, fps: f64) -> String {
    let v = p.speed.0.hypot(p.speed.1);
    let mut out = if v < 0.3 * fps {
        "standing still".to_string()
    } else {
        let way: Vec<&str> = [(p.speed.0, "right", "left"), (p.speed.1, "down", "up")].iter().filter(|w| w.0.abs() > v * 0.38).map(|w| if w.0 > 0.0 { w.1 } else { w.2 }).collect();
        format!("moving {v:.0} px a second ({:.1} a frame) {}", v / fps, way.join(" and "))
    };
    if p.spin.abs() >= 8.0 {
        out += &format!(", turning {:.0}° a second", p.spin);
    }
    if p.grow.abs() >= 0.08 {
        out += &format!(", {} {:.0}% a second", if p.grow > 0.0 { "growing" } else { "shrinking" }, (p.grow.exp() - 1.0).abs() * 100.0);
    }
    out
}

fn told(p: &Pose, fps: f64) -> String {
    format!("at {:.0},{:.0}, {:.0}×{:.0} px, {}", p.at.0, p.at.1, p.size.0, p.size.1, moving(p, fps))
}

pub struct Cut {
    pub carried: bool,
    pub text: String,
}

fn pair(film: &Film, old: &[Seen], new: &[Seen], at: f64) -> Cut {
    let fps = film.fps as f64;
    let same = old.iter().find_map(|a| new.iter().find(|b| a.0 == b.0 && a.0.starts_with('#')).map(|b| (a, b)));
    let (a, b) = same.map_or((old.first(), new.first()), |(a, b)| (Some(a), Some(b)));
    let (Some(a), Some(b)) = (a, b) else {
        let why = match (a, b) {
            (Some(a), _) => format!("Before {} {}; the new scene has no thing in its first frame. Draw it there again with join=\"{}\"", a.0, told(&a.1, fps), a.0),
            (_, Some(b)) => format!("The scene before ends with no thing in the picture; after {} {}", b.0, told(&b.1, fps)),
            _ => "No thing is in the picture on either side".into(),
        };
        return Cut { carried: false, text: format!("cut at {at:.1} s: nothing carried. {why}.") };
    };
    let (p, q) = (&a.1, &b.1);
    let near = (p.at.0 - q.at.0).hypot(p.at.1 - q.at.1) < film.w.min(film.h) as f64 * 0.03 && (p.size.0 / q.size.0).ln().abs() < 0.2 && (p.size.1 / q.size.1).ln().abs() < 0.2;
    let own = a.0.starts_with('#');
    let id = if own { a.0.as_str() } else { "#main" };
    if near {
        let jump = (p.speed.0 - q.speed.0).hypot(p.speed.1 - q.speed.1) / fps;
        let fix = if jump > 1.0 { format!(" Its speed jumps by {jump:.1} px a frame: join=\"{id}\" on {} keeps it.", b.0) } else { String::new() };
        return Cut { carried: true, text: format!("cut at {at:.1} s: {} stands where {} was. Before {}; after {}.{fix}", b.0, a.0, told(p, fps), told(q, fps)) };
    }
    let give = if own { String::new() } else { format!("Give {} id=\"main\", then ", a.0) };
    Cut { carried: false, text: format!("cut at {at:.1} s: nothing carried. Before {} {}; after {} {}. {give}join=\"{id}\" on {} would carry it.", a.0, told(p, fps), b.0, told(q, fps), b.0) }
}

pub fn cuts(film: &Film) -> Vec<Cut> {
    let fps = film.fps as f64;
    (1..film.scenes.len()).map(|i| {
        let s = &film.scenes[i];
        let mut parts = vec![];
        for new in joins(film, i) {
            let Some(old) = source(film, i - 1, &new.name) else { continue };
            if let (Some(a), Some(b)) = (before(film, i, &old), after(film, &new.body)) {
                let who = if new.label == new.name { new.name.clone() } else { format!("{} as {}", new.name, new.label) };
                parts.push(format!("carries {who}. Before {}; after {}", told(&a, fps), told(&b, fps)));
            }
        }
        if let (Enter::Grow | Enter::Into | Enter::Cells, Some(name)) = (s.enter, &s.out_of) {
            let label = name.parse::<usize>().ok().and_then(|n| film.scenes[i - 1].nodes.get(n)).map_or(name.clone(), |n| title(&n.label));
            let v = s.rush.0.hypot(s.rush.1);
            let fast = if v > 0.3 * fps { format!(" and goes on at its {:.1} px a frame", v / fps) } else { String::new() };
            parts.push(if s.enter == Enter::Cells { format!("carries {label}: this scene eats outwards from it in blocks") } else if s.enter == Enter::Grow { format!("carries {label}: this scene grows out of it{fast}") } else { format!("carries {label}: the scene before shrinks into it") });
        }
        if parts.is_empty() {
            let old = shown(film, things(film, i - 1), &|b| before(film, i, b));
            return pair(film, &old, &shown(film, things(film, i), &|b| after(film, b)), s.start);
        }
        Cut { carried: true, text: format!("cut at {:.1} s: {}.", s.start, parts.join(". It also ")) }
    }).collect()
}

fn names(said: &str) -> [&str; 2] {
    let mut ids = said.split_whitespace().filter(|w| w.starts_with('#'));
    let a = ids.next().unwrap_or("");
    [a, ids.next().unwrap_or(a)]
}

fn at_ends(film: &Film, s: usize, n: usize, c: &crate::world::morph::Change) -> [Option<Rect>; 2] {
    let last = film.scenes[s].dur - 1e-3;
    [(0, c.at - 1e-3), (1, c.end + 1e-3)].map(|(k, t)| {
        let p = points(film, &Body::Solid(s, n, c.who[k].to_vec()), t.clamp(0.0, last));
        (!p.is_empty()).then(|| bounds(&p))
    })
}

fn place(r: &Rect) -> String {
    format!("{:.0},{:.0} ({:.0}×{:.0} px)", r.center().x, r.center().y, r.width(), r.height())
}

fn turned(film: &Film) -> String {
    let mut out = String::new();
    for (i, s) in film.scenes.iter().enumerate() {
        for (n, w) in (0..s.nodes.len()).filter_map(|n| world(film, i, n).map(|w| (n, w.1))) {
            for c in w.turns() {
                let there = match at_ends(film, i, n, &c) {
                    [Some(a), Some(b)] if (a.center() - b.center()).hypot() < 4.0 && (a.width() - b.width()).abs() < 4.0 => format!(", at {}", place(&a)),
                    [Some(a), Some(b)] => format!(", from {} to {}", place(&a), place(&b)),
                    _ => String::new(),
                };
                out += &format!("  {:.1}–{:.1} s  {}{there}\n", s.start + c.at, s.start + c.end, c.said);
            }
        }
    }
    if out.is_empty() { out } else { format!("\nOne thing into another:\n{out}") }
}

pub fn now(film: &Film, s: usize, t: f64) -> Vec<String> {
    let mut out = vec![];
    for (n, w) in (0..film.scenes[s].nodes.len()).filter_map(|n| world(film, s, n).map(|w| (n, w.1))) {
        for c in w.turns().iter().filter(|c| t >= c.at && t < c.end) {
            let who: Vec<usize> = c.who.concat();
            let p = points(film, &Body::Solid(s, n, who), t);
            let there = if p.is_empty() { String::new() } else { format!(", now at {}", place(&bounds(&p))) };
            out.push(format!("{}: {:.0}% done{there}", c.said, (t - c.at) / (c.end - c.at) * 100.0));
        }
    }
    out
}

pub fn changes(film: &Film) -> Vec<crate::midway::Mid> {
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        for (_, w) in (0..s.nodes.len()).filter_map(|n| world(film, i, n)) {
            out.extend(w.turns().iter().filter(|c| c.at < s.dur).map(|c| crate::midway::Mid { t: s.start + (c.at + c.end.min(s.dur)) / 2.0, why: format!("{}, halfway", c.said) }));
        }
        if let Some(j) = joins(film, i).first().filter(|_| i > 0) {
            out.push(crate::midway::Mid { t: s.start + LONG / 2.0, why: format!("{} comes over from the scene before", j.name) });
        }
    }
    out
}

pub fn morphs(film: &Film) -> Vec<(f64, f64, [String; 2])> {
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        for (_, w) in (0..s.nodes.len()).filter_map(|n| world(film, i, n)) {
            out.extend(w.turns().iter().filter(|c| !c.coat).map(|c| (s.start + c.at, s.start + c.end, names(c.said).map(|n| n.to_string()))));
        }
    }
    out
}

pub fn judge(film: &Film, problems: &mut Vec<Problem>) {
    let neat = crate::cause::neat;
    let (fw, fh) = (film.w as f64, film.h as f64);
    for (i, s) in film.scenes.iter().enumerate() {
        for (n, w) in (0..s.nodes.len()).filter_map(|n| world(film, i, n).map(|w| (n, w.1))) {
            for (t, n, said) in w.breaks().into_iter().filter(|b| b.0 < s.dur) {
                let [a, b] = names(said);
                problems.push(Problem { error: false, code: "change", text: format!("{said}: on the way it falls into {n} pieces at {} s, because one of them is thin where the other one is empty. Turn {a} into something of a like build, or cut to a new scene with {b} in it and give it join=\"{a}\", or let that scene enter=\"grow {a}\"", neat(t)), place: s.id.clone(), time: Some((s.start + t, s.start + t)) });
            }
            let all = w.turns();
            for (k, c) in all.iter().enumerate() {
                let ids = names(c.said);
                let mut say = |text: String| problems.push(Problem { error: false, code: "change", text: format!("{}: {text}", c.said), place: s.id.clone(), time: Some((s.start + c.at, s.start + c.end)) });
                if c.at >= s.dur {
                    say(format!("it starts at {} s, but its scene ends at {} s, so it is never seen. Give at= an earlier time", neat(c.at), neat(s.dur)));
                    continue;
                }
                if c.end > s.dur + 0.02 {
                    let long = c.end - c.at;
                    say(format!("it ends at {} s, but its scene ends at {} s, so it is never finished. {}", neat(c.end), neat(s.dur), if s.dur - long >= 0.1 { format!("Start it at {} s or earlier", neat(s.dur - long)) } else { format!("Give over=\"{}s\"", neat((s.dur - c.at).max(0.1))) }));
                }
                if let Some(o) = all[..k].iter().find(|o| !o.coat && !c.coat && c.at < o.end - 1e-3 && o.who.iter().any(|w| c.who.iter().any(|v| w.iter().any(|x| v.contains(x))))) {
                    say(format!("it starts at {} s, while \"{}\" still runs until {} s, so two bodies stand in one place. Give at=\"{}s\"", neat(c.at), o.said, neat(o.end), neat(o.end)));
                }
                let ends = at_ends(film, i, n, c);
                if let Some(k) = (0..2).find(|k| ends[*k].is_none()) {
                    say(format!("{} is not there at {} s. Take away from= and to= on it, or give at= another time", ids[k], neat([c.at, c.end.min(s.dur)][k])));
                    continue;
                }
                for (k, r) in ends.iter().flatten().enumerate() {
                    let seen = r.intersect(Rect::new(0.0, 0.0, fw, fh));
                    let share = seen.width().max(0.0) * seen.height().max(0.0) / r.area().max(1.0);
                    if share < 0.4 {
                        say(format!("only {:.0}% of {} is in the picture at {} s, so nobody sees it happen. Aim the camera at it: <shot on=\"{}\"/>", share * 100.0, ids[k], neat([c.at, c.end][k]), if ids[0] == ids[1] { ids[0][1..].to_string() } else { format!("{} {}", &ids[0][1..], &ids[1][1..]) }));
                        break;
                    }
                    if r.width().max(r.height()) < fw.min(fh) * 0.08 {
                        say(format!("{} is only {:.0}×{:.0} px at {} s, too small to see it change. Bring the camera closer: <shot on=\"{}\" at=\"{}s\"/>", ids[k], r.width(), r.height(), neat([c.at, c.end][k]), &ids[k][1..], neat((c.at - 0.6).max(0.0))));
                        break;
                    }
                }
            }
        }
    }
}

pub fn tell(film: &Film) -> String {
    let all = cuts(film);
    if all.is_empty() {
        return turned(film);
    }
    format!("\nWhat each cut carries ({} of {}):\n{}{}", all.iter().filter(|c| c.carried).count(), all.len(), all.iter().map(|c| format!("  {}\n", c.text)).collect::<String>(), turned(film))
}
