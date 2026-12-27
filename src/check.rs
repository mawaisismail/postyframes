use std::{cell::RefCell, collections::{HashMap, VecDeque}, rc::Rc};
use crate::{
    draw::{Canvas, Fact, shot},
    film::{Film, Kind, Problem},
    style::Fill,
};
use rayon::prelude::*;
use std::collections::BTreeMap;
use vello_cpu::kurbo::Rect;

type Id = (usize, usize);

pub struct Moment {
    pub t: f64,
    pub mixing: bool,
    pub lens: bool,
    pub facts: Vec<Fact>,
    pub look: u64,
    pub buried: Vec<(Id, Id)>,
    pub heard: crate::clear::Heard,
    pub hidden: Vec<(Id, Id, f64)>,
    pub crops: Vec<Crop>,
    pub letters: Vec<crate::over::Sample>,
}

#[derive(Clone)]
pub struct Crop {
    id: Id,
    by: Id,
    lost: [f64; 4],
    whole: bool,
    sides: bool,
    seen: f64,
}

fn crop(film: &Film, facts: &mut [Fact]) -> Vec<Crop> {
    let mut out = vec![];
    for i in 0..facts.len() {
        let f = &facts[i];
        let nodes = &film.scenes[f.scene].nodes;
        let Kind::Text(x) = &nodes[f.node].kind else { continue };
        if f.ink.is_empty() {
            continue;
        }
        let boxes: Vec<(usize, Rect)> = nodes[f.node].parents.iter().chain([&f.node]).filter(|p| **p > 0 && nodes[**p].style.clip).filter_map(|p| facts.iter().find(|g| (g.scene, g.node) == (f.scene, *p)).map(|g| (*p, g.rect))).collect();
        let Some(open) = boxes.iter().map(|b| b.1).reduce(|a, b| a.intersect(b)) else { continue };
        let letter = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale;
        let parts = x.glyphs.iter().map(|g| (g.span, if x.split { g.part } else { 0 })).collect::<std::collections::HashSet<_>>().len();
        let past = |l: &Rect, b: &Rect| [b.x0 - l.x0, l.x1 - b.x1, b.y0 - l.y0, l.y1 - b.y1].map(|v| v.max(0.0));
        let all = f.ink.iter().map(|l| past(l, &open)).fold([0.0f64; 4], |a, b| std::array::from_fn(|k| a[k].max(b[k])));
        let sides = all[0].max(all[1]) > letter * 0.3;
        let short = f.ink.iter().any(|l| {
            let p = past(l, &open);
            p[2] + p[3] > l.height() * 0.25
        });
        let worst = |b: &Rect| f.ink.iter().flat_map(|l| past(l, b)).fold(0.0, f64::max);
        let by = boxes.iter().max_by(|a, b| worst(&a.1).total_cmp(&worst(&b.1))).map_or(f.node, |b| b.0);
        out.push(Crop { id: (f.scene, f.node), by: (f.scene, by), lost: all, whole: f.ink.len() >= x.glyphs.len().min(parts) && !sides && !short, sides, seen: f.opacity });
        let cut = |all: &[Rect]| -> Vec<Rect> { all.iter().map(|r| r.intersect(open)).filter(|r| r.width() > 1.0 && r.height() > 1.0).collect() };
        facts[i].ink = cut(&f.ink);
    }
    out
}

type Held = BTreeMap<Id, (usize, usize, f64, f64, Option<Crop>)>;

fn cropping(held: &mut Held, m: &Moment, next: Option<&Moment>, step: f64) {
    for c in m.crops.iter().filter(|c| c.seen >= 0.5) {
        let e = held.entry(c.id).or_insert((0, 0, m.t, m.t, None));
        if c.whole {
            e.0 += 1;
            continue;
        }
        let calm = next.and_then(|n| n.crops.iter().find(|d| d.id == c.id)).is_some_and(|d| c.lost.iter().zip(&d.lost).all(|(a, b)| (a - b).abs() < 0.8));
        if calm {
            (e.2, e.3) = (if e.1 == 0 { m.t } else { e.2 }, m.t + step);
            e.1 += 1;
            e.4 = Some(c.clone());
        }
    }
}

fn cropped(film: &Film, held: Held) -> (std::collections::HashSet<Id>, Vec<Problem>) {
    let step = 1.0 / film.fps as f64;
    let mut out = vec![];
    for (id, (whole, cut, from, to, worst)) in &held {
        let nodes = &film.scenes[id.0].nodes;
        let n = &nodes[id.1];
        let (Some(c), Kind::Text(x)) = (worst, &n.kind) else { continue };
        if n.quiet || *whole as f64 * step >= 0.3 || (*cut as f64 * step) < 0.4 {
            continue;
        }
        let size = |x: &crate::film::Text| x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max);
        let own = size(x);
        let alike = held.keys().filter(|k| k.0 == id.0 && matches!(&nodes[k.1].kind, Kind::Text(y) if (size(y) - own).abs() < own * 0.02)).count();
        let head = n.head || n.parents.iter().any(|p| nodes[*p].head) || own >= film.w.min(film.h) as f64 * 0.065 && alike < 3;
        if !head && !c.sides && alike > 2 {
            continue;
        }
        let most = c.lost.iter().copied().fold(0.0, f64::max);
        let by = if c.by == *id { "its own box".to_string() } else { nodes[c.by.1].label.clone() };
        let text = format!("{} is cut by {by} (overflow: hidden) by {most:.0} px and is never whole, so it can't be read. Make the text smaller or the box bigger, or move it in{}", n.label, if head { "" } else { ". Leave it if it is only decoration" });
        out.push(Problem { error: head, code: "cut-text", text, place: film.scenes[id.0].id.clone(), time: Some((*from, *to)) });
    }
    (held.into_keys().collect(), out)
}

const CHUNK: usize = 512;
const MOST: usize = 64 << 20;

pub struct Moments<'a> {
    film: &'a Film,
    n: usize,
    held: RefCell<Recent>,
    keep: bool,
}

#[derive(Default)]
struct Recent {
    parts: VecDeque<(usize, Rc<Vec<Moment>>, usize)>,
    looks: HashMap<usize, Vec<u64>>,
}

pub struct One(Rc<Vec<Moment>>, usize);

impl std::ops::Deref for One {
    type Target = Moment;
    fn deref(&self) -> &Moment {
        &self.0[self.1]
    }
}

impl Moment {
    fn weight(&self) -> usize {
        let fact = |f: &Fact| size_of::<Fact>() + (f.ink.len() + f.drawn.len()) * size_of::<Rect>() + f.flat.as_ref().map_or(0, |x| x.1.len() * size_of::<Rect>()) + f.props.len() * 72 + f.words.len() * 120 + f.parts.len() * 56;
        size_of::<Moment>() + self.facts.iter().map(fact).sum::<usize>() * 5 / 4 + self.crops.len() * size_of::<Crop>() + self.letters.len() * 240 + (self.buried.len() + self.hidden.len()) * 40
    }
}

impl<'a> Moments<'a> {
    fn part(&self, k: usize) -> Rc<Vec<Moment>> {
        if let Some(p) = self.held.borrow().parts.iter().find(|p| p.0 == k) {
            return p.1.clone();
        }
        let made: Vec<Moment> = (k * CHUNK..((k + 1) * CHUNK).min(self.n)).into_par_iter().map_init(crate::over::Eye::default, |eye, f| moment(self.film, f, eye)).collect();
        let size = made.iter().map(Moment::weight).sum();
        let made = Rc::new(made);
        let mut h = self.held.borrow_mut();
        h.looks.entry(k).or_insert_with(|| made.iter().map(|m| m.look).collect());
        h.parts.push_back((k, made.clone(), size));
        while !self.keep && h.parts.len() > 3 && h.parts.iter().map(|p| p.2).sum::<usize>() > MOST {
            h.parts.pop_front();
        }
        made
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn get(&self, i: usize) -> Option<One> {
        (i < self.n).then(|| One(self.part(i / CHUNK), i % CHUNK))
    }

    fn look(&self, i: usize) -> u64 {
        let known = |k: usize| self.held.borrow().looks.get(&k).map(|l| l[i % CHUNK]);
        known(i / CHUNK).unwrap_or_else(|| self.part(i / CHUNK)[i % CHUNK].look)
    }

    pub fn span(&self, from: usize, to: usize) -> impl DoubleEndedIterator<Item = One> + '_ {
        (from..to.min(self.n)).filter_map(|i| self.get(i))
    }

    fn numbered(&self, from: usize, to: usize) -> impl Iterator<Item = (usize, One)> + '_ {
        (from..to.min(self.n)).filter_map(|i| Some((i, self.get(i)?)))
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = One> + '_ {
        self.span(0, self.n)
    }

    fn every(self) -> Vec<Moment> {
        let mut parts: Vec<_> = self.held.into_inner().parts.into_iter().collect();
        parts.sort_by_key(|p| p.0);
        parts.into_iter().filter_map(|p| Rc::into_inner(p.1)).flatten().collect()
    }

    fn scene(&self, i: usize) -> (usize, usize) {
        let fps = self.film.fps as f64;
        let start = (self.film.scenes[i].start * fps) as usize;
        let end = self.film.scenes.get(i + 1).map_or(self.n, |s| ((s.start + s.over) * fps).ceil() as usize + 2);
        (start.saturating_sub(2), end.min(self.n))
    }
}

fn moment(film: &Film, f: usize, eye: &mut crate::over::Eye) -> Moment {
    let t = f as f64 / film.fps as f64;
    let mut s = shot(film, t);
    let letters = if f.is_multiple_of(crate::over::stride(film)) { eye.look(film, &s, t) } else { vec![] };
    let heard = crate::clear::heard(film, t, &s.facts);
    let crops = crop(film, &mut s.facts);
    let i = film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0);
    let mixing = t < film.scenes[i].start + film.scenes[i].over;
    let buried = s.facts.iter().filter_map(|f| f.buried.and_then(|b| s.facts.get(b)).map(|g| ((f.scene, f.node), (g.scene, g.node)))).collect();
    let hidden = s.facts.iter().filter_map(|f| f.hidden.and_then(|(b, p)| s.facts.get(b).map(|g| ((f.scene, f.node), (g.scene, g.node), p)))).collect();
    Moment { t, mixing, lens: s.lens.is_some(), look: crate::draw::fingerprint(&s.ops), heard, buried, hidden, crops, letters, facts: s.facts.into_iter().filter(|f| f.buried.is_none()).collect() }
}

pub fn moments(film: &Film) -> Moments<'_> {
    Moments { film, n: (film.end() * film.fps as f64).round() as usize, held: RefCell::default(), keep: false }
}

fn meet(a: &[vello_cpu::kurbo::Point; 4], b: &[vello_cpu::kurbo::Point; 4]) -> (f64, f64, f64) {
    use vello_cpu::kurbo::Point;
    let size = |p: &[Point]| (0..p.len()).map(|i| p[i].x * p[(i + 1) % p.len()].y - p[(i + 1) % p.len()].x * p[i].y).sum::<f64>() / 2.0;
    let turn = size(b).signum();
    let mut now: Vec<Point> = a.to_vec();
    for i in 0..4 {
        let (p, q) = (b[i], b[(i + 1) % 4]);
        let side = |x: Point| ((q.x - p.x) * (x.y - p.y) - (q.y - p.y) * (x.x - p.x)) * turn;
        let mut next = vec![];
        for k in 0..now.len() {
            let (c, d) = (now[k], now[(k + 1) % now.len()]);
            let (sc, sd) = (side(c), side(d));
            if sc >= 0.0 {
                next.push(c);
            }
            if (sc >= 0.0) != (sd >= 0.0) {
                next.push(c + (d - c) * (sc / (sc - sd)));
            }
        }
        now = next;
        if now.len() < 3 {
            return (0.0, size(a).abs(), size(b).abs());
        }
    }
    (size(&now).abs(), size(a).abs(), size(b).abs())
}

fn in_rows(s: &crate::film::Scene, me: usize, seen: impl Fn(usize) -> bool) -> bool {
    let short = |k: usize| {
        let n = &s.nodes[k];
        let Kind::Text(x) = &n.kind else { return None };
        let head = n.head || n.parents.iter().any(|p| s.nodes[*p].head);
        (!head && x.words.split_whitespace().count() <= 4).then_some(n.style.weight as f64).zip(x.glyphs.iter().map(|g| g.size as f64).reduce(f64::max))
    };
    let Some(own) = short(me) else { return false };
    for (deep, up) in s.nodes[me].parents.iter().rev().take(4).enumerate() {
        if s.nodes[*up].parents.is_empty() {
            return false;
        }
        let alike = |k: usize| {
            let below = (0..deep).fold(vec![k], |all, _| all.iter().flat_map(|k| s.nodes[*k].kids.iter().copied()).collect());
            below.into_iter().filter(|k| *k == me || seen(*k)).filter_map(short).any(|o| o.0 == own.0 && (o.1 - own.1).abs() < own.1 * 0.02)
        };
        if s.nodes[*up].kids.iter().filter(|k| alike(**k)).count() >= 3 {
            return true;
        }
    }
    false
}

const SMEAR: f64 = 0.35;

pub fn legible(side: f64, brief: bool) -> (f64, f64) {
    let (least, good) = if brief { (0.043, 0.047) } else { (0.035, 0.04) };
    (side * least, (side * good).ceil())
}

fn gone(n: &crate::film::Node, end: f64) -> String {
    let comes = n.moves.iter().map(|m| &m.anim).filter(|a| !["leave", "pf-out"].contains(&a.name.as_str())).map(|a| a.delay).reduce(f64::min);
    let leaves = n.moves.iter().map(|m| &m.anim).filter(|a| a.name == "leave").min_by(|a, b| a.delay.total_cmp(&b.delay));
    let (Some(at), Some(l)) = (comes, leaves) else { return String::new() };
    if at < 0.05 || l.delay + l.dur > at + 0.05 {
        return String::new();
    }
    let (dur, then) = (crate::formula::says(l.dur), at + l.delay);
    let cure = if l.delay > 0.0 && then + l.dur <= end + 0.01 { format!(": write leave {dur}s {}s", crate::formula::says(then)) } else { String::new() };
    format!(". It leaves at {} s, before it comes at {} s. The time of leave counts from the start of the scene{cure}", crate::formula::says(l.delay), crate::formula::says(at))
}

fn area(r: Rect) -> f64 {
    r.width().max(0.0) * r.height().max(0.0)
}

fn shared(a: &[Rect], b: &[Rect]) -> Rect {
    let mut best = Rect::ZERO;
    for x in a {
        for y in b {
            let r = Rect::new(x.x0.max(y.x0), x.y0.max(y.y0), x.x1.min(y.x1), x.y1.min(y.y1));
            if r.width() > 2.0 && r.height() > 2.0 && area(r) > area(best) {
                best = r;
            }
        }
    }
    best
}

fn still(a: &Fact, b: Option<&Fact>) -> bool {
    b.is_some_and(|b| {
        let d = [a.rect.x0 - b.rect.x0, a.rect.y0 - b.rect.y0, a.rect.x1 - b.rect.x1, a.rect.y1 - b.rect.y1];
        d.iter().all(|x| x.abs() < 0.8) && a.ink.len() == b.ink.len() && a.ink.iter().zip(&b.ink).all(|(x, y)| (x.x0 - y.x0).abs() < 0.8 && (x.y0 - y.y0).abs() < 0.8)
    })
}

#[derive(Default)]
struct Word {
    rested: f64,
    from: f64,
    to: f64,
    size: f64,
    cut: f64,
    by: f64,
    near: f64,
    tight: f64,
    calm: Option<f64>,
    away: f64,
    far: f64,
    inside: bool,
}

struct Seen {
    from: f64,
    to: f64,
    frames: usize,
    size: f64,
}

pub fn luminance(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

pub struct Read {
    pub id: Id,
    pub piece: Option<usize>,
    pub t: f64,
    pub ratio: f64,
    pub need: f64,
    pub top: [f64; 3],
    pub back: [f64; 3],
}

pub struct Whole {
    pub list: Vec<Problem>,
    pub moments: Vec<Moment>,
    pub reads: Vec<Read>,
    pub covers: Vec<crate::over::Cover>,
    pub unread: Option<String>,
}

struct Pressed {
    from: f64,
    to: f64,
    said: String,
    wide: f64,
    high: f64,
}

fn squeezed(film: &Film, f: &Fact, frame: Rect) -> Option<(String, f64, f64)> {
    let side = frame.width().min(frame.height());
    let bad = |l: &(f64, f64)| crate::draw::unreadable(*l, side);
    let inside = |r: Rect| r.intersect(frame).area() > r.area() * 0.15 && r.x1 > 0.0 && r.y1 > 0.0 && r.x0 < frame.x1 && r.y0 < frame.y1;
    let mut said = String::new();
    let mut worst: Option<(f64, f64)> = None;
    match &film.scenes[f.scene].nodes[f.node].kind {
        Kind::Text(x) if f.opacity >= 0.5 && !f.ink.is_empty() && inside(f.rect) && bad(&f.letters[0]) => {
            said = x.words.split_whitespace().collect::<Vec<_>>().join(" ");
            worst = Some(f.letters[0]);
        }
        Kind::Drawing(d) => {
            let mut last: Option<Rect> = None;
            for (w, l) in f.words.iter().zip(&f.letters).filter(|(w, l)| w.3 >= 0.5 && inside(w.1) && bad(l)) {
                let Some(word) = &d.pieces[w.0].word else { continue };
                if last.is_some_and(|b| w.1.x0 - b.x1 > l.0 * 0.12 || w.1.x0 < b.x0) {
                    said.push(' ');
                }
                said += word.0.trim();
                last = Some(w.1);
                worst = Some(worst.map_or(*l, |o| if l.0.min(l.1) / l.0.max(l.1) < o.0.min(o.1) / o.0.max(o.1) { *l } else { o }));
            }
        }
        _ => {}
    }
    let (wide, high) = worst.filter(|_| said.chars().filter(|c| c.is_alphanumeric()).count() >= 3)?;
    Some((crate::film::short(&said).to_string(), wide, high))
}

pub fn check(film: &Film) -> Vec<Problem> {
    short(whole(film, false).list)
}

pub fn short(mut out: Vec<Problem>) -> Vec<Problem> {
    let mut count: BTreeMap<(String, &str), usize> = BTreeMap::new();
    let mut more: BTreeMap<(String, &str), usize> = BTreeMap::new();
    out.sort_by(|a, b| b.error.cmp(&a.error));
    out.retain(|p| {
        let k = (p.place.clone(), p.code);
        let n = count.entry(k.clone()).or_insert(0);
        *n += 1;
        if *n > 3 {
            *more.entry(k).or_insert(0) += 1;
        }
        *n <= 3
    });
    for ((place, code), n) in more {
        if let Some(p) = out.iter_mut().rev().find(|p| p.place == place && p.code == code) {
            p.text += &format!(". And {n} more like this in this scene");
        }
    }
    out.sort_by(|a, b| b.error.cmp(&a.error).then(a.time.map_or(0.0, |t| t.0).total_cmp(&b.time.map_or(0.0, |t| t.0))));
    out
}

pub fn pictured(film: &Film, facts: &[crate::draw::Fact]) -> bool {
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let shown = |k: &Kind| matches!(k, Kind::Image(..)) || matches!(k, Kind::Clip(c) if c.spots.is_none()) || matches!(k, Kind::Drawing(d) if d.photo);
    facts.iter().any(|f| f.opacity > 0.3 && area(f.rect.intersect(frame)) >= frame.area() * 0.8 && shown(&film.scenes[f.scene].nodes[f.node].kind))
}

pub fn whole(film: &Film, keep: bool) -> Whole {
    let all = Moments { keep, ..moments(film) };
    let step = 1.0 / film.fps as f64;
    let (w, h) = (film.w as f64, film.h as f64);
    let node = |id: Id| &film.scenes[id.0].nodes[id.1];
    let name = |id: Id| node(id).label.clone();
    let mut out: Vec<Problem> = film.notes.clone();
    out.extend(crate::judge::check(film));
    let mut hits: BTreeMap<(u8, Id, Id), Seen> = BTreeMap::new();
    let mut shown: BTreeMap<Id, (f64, f64, f64, f64, usize)> = BTreeMap::new();
    let mut raised: BTreeMap<Id, (f64, String, Option<&str>)> = BTreeMap::new();
    let mut rests: BTreeMap<Id, Vec<f64>> = BTreeMap::new();
    let mut free: BTreeMap<Id, std::collections::BTreeSet<u64>> = BTreeMap::new();
    let mut hit = |kind: u8, a: Id, b: Id, t: f64, size: f64| {
        let e = hits.entry((kind, a, b)).or_insert(Seen { from: t, to: t, frames: 0, size: 0.0 });
        (e.to, e.frames, e.size) = (t + step, e.frames + 1, e.size.max(size));
    };
    let mut faint: BTreeMap<Id, (f64, f64)> = BTreeMap::new();
    let said = |id: Id, piece: usize| match &node(id).kind {
        Kind::Drawing(d) => d.says(piece, film.scenes[id.0].dur).unwrap_or_default(),
        _ => String::new(),
    };
    let visible = |f: &crate::draw::Fact| f.node > 0 && f.opacity > 0.3 && (!f.ink.is_empty() || matches!(node((f.scene, f.node)).kind, Kind::Image(..) | Kind::Clip(_) | Kind::Lottie(_)) || (matches!(node((f.scene, f.node)).kind, Kind::Drawing(_)) && f.drawn.iter().any(|r| r.area() > 4.0 && r.area() < w * h * 0.8)) || !node((f.scene, f.node)).style.fills.is_empty());
    let parts = |f: &crate::draw::Fact| -> Vec<Rect> {
        match &node((f.scene, f.node)).kind {
            Kind::Drawing(_) => f.drawn.clone(),
            Kind::Clip(c) if c.spots.is_some() => f.drawn.clone(),
            _ => vec![f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect)],
        }
    };
    let staged = |m: &Moment| m.facts.iter().any(|f| f.opacity > 0.3 && !f.props.is_empty() && f.drawn.iter().any(|r| area(*r) >= w * h * 0.8));
    let filmed = |m: &Moment| pictured(film, &m.facts);
    let staged = |m: &Moment| staged(m) || filmed(m);
    let mut crossed: BTreeMap<(Id, usize, Id, usize), Seen> = BTreeMap::new();
    let mut lettered: BTreeMap<(Id, usize), Word> = BTreeMap::new();
    let mut pressed: BTreeMap<Id, Vec<Pressed>> = BTreeMap::new();
    let mut close: BTreeMap<(Id, usize, Id, usize), Seen> = BTreeMap::new();
    let frame = Rect::new(0.0, 0.0, w, h);
    let calm = |i: usize, id: Id, piece: usize, r: Rect| all.get(i + 1).is_some_and(|n| n.facts.iter().filter(|f| (f.scene, f.node) == id).flat_map(|f| &f.words).any(|b| b.0 == piece && (b.1.x0 - r.x0).abs() < 1.5 && (b.1.y0 - r.y0).abs() < 1.5));
    let mut blanks: Vec<Problem> = vec![];
    let mut gaps: Vec<Problem> = vec![];
    let mut blank: Option<f64> = None;
    let mut ears = crate::clear::ears(film);
    let mut bars: BTreeMap<usize, (usize, f64, f64, bool)> = BTreeMap::new();
    let mut borne: BTreeMap<Id, Vec<(usize, f64, f64)>> = BTreeMap::new();
    let mut cut3d: BTreeMap<(Id, usize), (usize, f64, f64, f64, Rect)> = BTreeMap::new();
    let mut arriving: HashMap<Id, (Rect, usize, f64)> = HashMap::new();
    let mut settled: HashMap<Id, bool> = HashMap::new();
    let mut stood: HashMap<Id, Rect> = HashMap::new();
    let mut lively = vec![false; film.scenes.len()];
    let mut hollow: Option<(f64, f64)> = None;
    let mut hangs: Option<(f64, f64, bool)> = None;
    let mut held: Held = BTreeMap::new();
    let mut bests: Vec<(f64, f64, f64)> = vec![(0.0, 0.0, 0.0); film.scenes.len()];
    let mut stills: Vec<(Option<(usize, f64, f64)>, Option<(usize, f64, f64)>)> = vec![(None, None); film.scenes.len()];
    let mut opened: Vec<Option<bool>> = vec![None; film.scenes.len()];
    let mut letters: Vec<crate::over::Sample> = vec![];
    let full = Rect::new(0.0, 0.0, w, h);
    let spans: Vec<(usize, usize)> = (0..film.scenes.len()).map(|i| all.scene(i)).collect();
    let at_frame = |k: usize| spans.partition_point(|s| s.1 <= k)..spans.partition_point(|s| s.0 <= k);
    for from in (0..all.len()).step_by(CHUNK) {
        let to = (from + CHUNK).min(all.len());
        for m in all.span(from, to) {
            letters.extend_from_slice(&m.letters);
            for f in m.facts.iter().filter(|f| f.opacity < 0.5 && f.opacity >= 0.01 && f.ink.iter().any(|r| area(r.intersect(Rect::new(0.0, 0.0, w, h))) > 1.0)) {
                let e = faint.entry((f.scene, f.node)).or_insert((0.0, m.t));
                if f.opacity > e.0 + 1e-6 {
                    *e = (f.opacity, m.t);
                }
            }
        }
        for (i, m) in all.numbered(from, to) {
            let next = all.get(i + 1);
            cropping(&mut held, &m, next.as_deref(), step);
            if m.lens && !m.mixing {
                for (si, s) in film.scenes.iter().enumerate() {
                    let Some(crate::film::Aim::Node(n)) = s.looks.iter().take_while(|k| m.t - s.start >= k.at + k.time).last().and_then(|k| k.aim) else { continue };
                    let Some(f) = m.facts.iter().find(|f| f.scene == si && f.node == n && f.opacity > 0.4) else { continue };
                    let own = m.facts.iter().filter(|g| g.scene == si && g.opacity > 0.1 && (g.node == n || s.nodes[g.node].parents.contains(&n)));
                    let r = own.flat_map(|g| if g.solid { vec![g.rect] } else { g.ink.iter().chain(&g.drawn).copied().collect() }).reduce(|a, b| a.union(b)).unwrap_or(f.rect);
                    let sides = [(r.x0 < 0.5, -f.rect.x0), (r.y0 < 0.5, -f.rect.y0), (r.x1 > w - 0.5, f.rect.x1 - w), (r.y1 > h - 0.5, f.rect.y1 - h)];
                    let cut = sides.iter().filter(|s| s.0).fold(0.0, |a: f64, s| a.max(s.1));
                    if cut > 4.0 && f.rect.width() < w && f.rect.height() < h {
                        hit(9, (si, n), (si, n), m.t, cut);
                    }
                }
            }
            for f in &m.facts {
                let id = (f.scene, f.node);
                let Kind::Text(x) = &node(id).kind else { continue };
                if f.ink.is_empty() || f.opacity < 0.5 {
                    continue;
                }
                let rest = !m.mixing && still(f, next.as_ref().and_then(|n| n.facts.iter().find(|g| (g.scene, g.node) == id)));
                let e = shown.entry(id).or_insert((m.t, m.t, f64::INFINITY, 0.0, 0));
                e.1 = m.t + step;
                free.entry(id).or_default().insert(m.t.to_bits());
                let parts = x.glyphs.iter().map(|g| (g.span, if x.split { g.part } else { 0 })).collect::<std::collections::HashSet<_>>().len();
                if f.ink.len() >= x.glyphs.len().min(parts) {
                    let (small, note) = heights(x);
                    let small = small * f.scale;
                    let far = film.scenes[f.scene].canvas.is_some() && crate::draw::lens(&film.scenes[f.scene], m.t - film.scenes[f.scene].start, (w, h)).is_some_and(|l| l.0 < 0.98);
                    (e.2, e.4) = (if far { e.2 } else { e.2.min(small) }, e.4 + 1);
                    if let Some((size, words, up)) = note.filter(|n| !far && raised.get(&id).is_none_or(|r| n.0 * f.scale < r.0)) {
                        raised.insert(id, (size * f.scale, words, up));
                    }
                    if rest {
                        e.3 = m.t;
                        rests.entry(id).or_default().push(m.t);
                    }
                }
                if m.mixing || node(id).quiet {
                    continue;
                }
                if let Some(h) = m.hidden.iter().find(|h| h.0 == id && rest) {
                    hit(4, id, h.1, m.t, h.2);
                    free.entry(id).or_default().remove(&m.t.to_bits());
                }
                let line = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
                let s = &film.scenes[f.scene];
                for n in s.nodes.iter().filter(|n| n.quiet) {
                    let Kind::Drawing(d) = &n.kind else { continue };
                    if d.groups.iter().all(|g| g.moves.is_empty()) || !m.facts.iter().any(|g| g.scene == f.scene && g.opacity > 0.4 && std::ptr::eq(node((g.scene, g.node)), n)) {
                        continue;
                    }
                    let base = crate::vector::fit(d.view, n.rect);
                    let slots = d.slots(m.t - s.start - n.since);
                    let now = crate::formula::Now { t: m.t - s.start, u: 0.0, slots: &slots };
                    let crosses = d.pieces.iter().filter(|p| p.groups.iter().any(|g| !d.groups[*g].moves.is_empty())).any(|p| {
                        let (at, seen) = p.groups.iter().map(|g| &d.groups[*g]).fold((base, p.opacity.0.max(p.opacity.1)), |(a, o), g| {
                            let live = g.live.as_ref().map(|l| l.at(&now));
                            let place = live.as_ref().and_then(|l| crate::vector::transform(l.get("transform")?).ok()).unwrap_or(g.place);
                            let shown = live.as_ref().and_then(|l| l.get("opacity")?.parse::<f64>().ok()).unwrap_or(1.0);
                            let pose = crate::draw::pose(g.look(now.t), &g.moves, now.t, g.area);
                            (a * place * pose.at, o * shown * pose.opacity)
                        });
                        if seen < 0.2 {
                            return false;
                        }
                        let r = at.transform_rect_bbox(vello_cpu::kurbo::Shape::bounding_box(&p.path)).inflate(1.0, 1.0);
                        area(r) < w * h * 0.004 && f.ink.iter().any(|i| i.inflate(0.0, -i.height() * 0.1).contains(r.center()))
                    });
                    if crosses {
                        hit(6, id, id, m.t, 0.0);
                        break;
                    }
                }
                for g in m.facts.iter().filter(|g| g.scene == f.scene && node((g.scene, g.node)).quiet && g.opacity > 0.4 && matches!(node((g.scene, g.node)).kind, Kind::Drawing(_) | Kind::Image(..))) {
                    let r = g.rect;
                    let over = shared(&f.ink, &[r]);
                    if area(r) < w * h * 0.02 && over.width() > r.width() * 0.2 && over.height() > 2.0 && !(r.x0 <= line.x0 && r.x1 >= line.x1) {
                        hit(6, id, id, m.t, 0.0);
                        break;
                    }
                }
                let ink = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
                let cut = (-ink.x0).max(-ink.y0).max(ink.x1 - w).max(ink.y1 - h);
                let room = ink.x0.min(w - ink.x1).min(ink.y0).min(h - ink.y1);
                if m.lens && (!rest || !s.looks.is_empty()) {
                    let seen = ink.intersect(Rect::new(0.0, 0.0, w, h));
                    if cut > 6.0 && area(seen) > area(ink) * 0.15 {
                        hit(10, id, id, m.t, cut);
                    }
                } else if rest && cut > 2.0 && area(ink.intersect(Rect::new(0.0, 0.0, w, h))) < area(ink) * 0.02 {
                } else if rest && cut > 2.0 {
                    hit(1, id, id, m.t, cut);
                } else if rest && h > w * 1.2 && (ink.x0 < w * 0.035 || ink.x1 > w * 0.965 || ink.y0 < h * 0.03 || ink.y1 > h * 0.97) {
                    hit(5, id, id, m.t, 0.0);
                } else if rest && h <= w * 1.2 && room < w.min(h) * 0.03 {
                    hit(11, id, id, m.t, w.min(h) * 0.03 - room);
                }
                let letter = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale;
                for g in m.facts.iter().filter(|g| rest && g.scene == f.scene && g.solid && g.order < f.order && g.opacity > 0.5 && g.ink.is_empty()) {
                    let r = g.shown;
                    if node(id).parents.contains(&g.node) || node((g.scene, g.node)).quiet || area(r) > w * h * 0.6 || r.height() < letter * 0.4 {
                        continue;
                    }
                    let over = shared(&[r], &[ink]);
                    let half = letter * 0.36;
                    let body = Rect::new(ink.x0, ink.center().y - ink.height() / 2.0 + letter * 0.14, ink.x1, ink.center().y + ink.height() / 2.0 - letter * 0.14);
                    let out = (r.y0 - body.y0).max(body.y1 - r.y1).max(r.x0 - body.x0).max(body.x1 - r.x1);
                    let nearer = |k: &&Fact| k.scene == f.scene && k.solid && k.opacity > 0.9 && k.order > g.order && k.order < f.order && k.ink.is_empty() && k.shown.inflate(1.0, 1.0).contains_rect(body);
                    if area(over) > area(ink) * 0.35 && out > half * 0.25 && !m.facts.iter().any(|k| nearer(&k)) {
                        hit(7, id, (g.scene, g.node), m.t, out);
                    }
                }
                for p in node(id).parents.iter().chain([&f.node]) {
                    let Some(q) = m.facts.iter().find(|g| (g.scene, g.node) == (f.scene, *p)) else { continue };
                    let s = &film.scenes[f.scene].nodes[*p].style;
                    let over = (q.rect.x0 - ink.x0).max(ink.x1 - q.rect.x1).max(q.rect.y0 - ink.y0).max(ink.y1 - q.rect.y1);
                    if rest && *p > 0 && over > 3.0 && (s.clip || !s.fills.is_empty() || s.border.0 > 0.0) {
                        hit(2, id, (f.scene, *p), m.t, over);
                    }
                }
                for g in &m.facts {
                    let other = (g.scene, g.node);
                    if other == id || g.opacity < 0.5 || g.scene != f.scene || node(other).quiet || node(other).parents.contains(&f.node) || node(id).parents.contains(&g.node) {
                        continue;
                    }
                    if let Kind::Text(y) = &node(other).kind
                        && rest && !g.ink.is_empty() && f.flat.is_none() && g.flat.is_none() {
                        let b = g.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
                        let size = y.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * g.scale;
                        let side = ink.x1.min(b.x1) - ink.x0.max(b.x0);
                        let low = f.ink.iter().map(|r| r.y1).fold(ink.y0, f64::max);
                        let high = g.ink.iter().map(|r| r.y0).fold(b.y1, f64::min);
                        let gap = if b.center().y > ink.center().y { (high - low).min((b.y0 - ink.y1).max(0.0)) } else { f64::MAX };
                        if side > 0.2 * ink.width().min(b.width()) && gap < letter.min(size) * 0.12 && letter.max(size) > letter.min(size) * 1.2 && letter.min(size) > h.min(w) * 0.05 {
                            hit(8, id, other, m.t, gap.max(0.0));
                        }
                    }
                    let both = match (&f.flat, &g.flat) {
                        (Some(a), Some(b)) if a.0 == b.0 => shared(&a.1, &b.1),
                        _ => shared(&f.ink, &g.ink),
                    };
                    if area(both) > 0.0 && id < other {
                        hit(3, id, other, m.t, both.height().min(both.width()));
                    } else if g.ink.is_empty() && g.solid && g.order > f.order {
                        let over = shared(&f.ink, &[g.shown]);
                        if area(over) > 0.12 * area(ink) {
                            hit(4, id, other, m.t, 100.0 * (area(over) / area(ink)).min(1.0));
                            free.entry(id).or_default().remove(&m.t.to_bits());
                        }
                    }
                }
            }
        }
        for (_, m) in all.numbered(from, to).filter(|(_, m)| !m.mixing) {
            for f in m.facts.iter().filter(|f| !f.letters.is_empty() && !node((f.scene, f.node)).quiet) {
                let Some((said, wide, high)) = squeezed(film, f, frame) else { continue };
                let runs = pressed.entry((f.scene, f.node)).or_default();
                match runs.last_mut().filter(|r| m.t - r.to < step * 0.5) {
                    Some(r) => r.to = m.t + step,
                    None => runs.push(Pressed { from: m.t, to: m.t + step, said, wide, high }),
                }
            }
        }
        for (i, m) in all.numbered(from, to).filter(|(_, m)| !m.mixing) {
            let words: Vec<(Id, usize, Rect, f64, f64, [vello_cpu::kurbo::Point; 4])> = m.facts.iter().filter(|f| !node((f.scene, f.node)).quiet).flat_map(|f| f.words.iter().map(move |w| ((f.scene, f.node), w.0, w.1, w.2, w.3, w.4))).collect();
            for (n, a) in words.iter().enumerate() {
                let rests = a.4 >= 0.6 && calm(i, a.0, a.1, a.2);
                if a.4 >= 0.6 {
                    let e = lettered.entry((a.0, a.1)).or_insert(Word { from: m.t, size: f64::INFINITY, ..Default::default() });
                    e.to = m.t + step;
                    let cut = (-a.2.x0).max(-a.2.y0).max(a.2.x1 - w).max(a.2.y1 - h);
                    let room = a.2.x0.min(w - a.2.x1).min(a.2.y0).min(h - a.2.y1);
                    let least = if h > w * 1.2 { if a.2.x0.min(w - a.2.x1) < a.2.y0.min(h - a.2.y1) { w * 0.035 } else { h * 0.03 } } else { w.min(h) * 0.03 };
                    let inside = area(a.2.intersect(frame)) > area(a.2) * 0.15;
                    e.inside |= inside;
                    if inside {
                        e.size = if e.size.is_finite() { e.size.max(a.3) } else { a.3 };
                        if rests {
                            e.rested = e.rested.max(a.3);
                        }
                    }
                    if m.lens && !film.scenes[a.0.0].looks.is_empty() {
                    } else if rests && cut > 3.0 && !inside {
                        (e.away, e.far) = (e.away + step, e.far.max(cut));
                    } else if rests && cut > 3.0 {
                        (e.cut, e.by) = (e.cut + step, e.by.max(cut));
                    } else if rests && cut <= 3.0 && room < least {
                        (e.near, e.tight) = (e.near + step, e.tight.max(least - room));
                    }
                    if rests && a.4 >= 0.9 && cut <= 0.0 {
                        e.calm = Some(m.t);
                    }
                }
                for b in &words[n + 1..] {
                    let both = a.2.intersect(b.2);
                    if area(both) > 0.0 && area(both.intersect(frame)) < area(both) * 0.15 {
                        continue;
                    }
                    let (small, big) = (a.3.min(b.3), a.3.max(b.3));
                    let side = a.2.x1.min(b.2.x1) - a.2.x0.max(b.2.x0);
                    let gap = (a.2.y0.max(b.2.y0) - a.2.y1.min(b.2.y1)).max(-both.height().max(0.0));
                    if rests && b.4 >= 0.6 && a.0.0 == b.0.0 && side > 0.2 * a.2.width().min(b.2.width()) && gap < small * 0.1 && gap > -small * 0.3 && big > small * 1.2 && small > w.min(h) * 0.03 && calm(i, b.0, b.1, b.2) {
                        let e = close.entry((a.0, a.1, b.0, b.1)).or_insert(Seen { from: m.t, to: m.t, frames: 0, size: 0.0 });
                        (e.to, e.frames, e.size) = (m.t + step, e.frames + 1, e.size.max(small * 0.25));
                    }
                    if a.4 < 0.2 || b.4 < 0.2 || a.0.0 != b.0.0 || both.width() <= 0.0 || both.height() <= 0.0 {
                        continue;
                    }
                    let (both, one, two) = meet(&a.5, &b.5);
                    if both > 0.15 * one.min(two) {
                        let e = crossed.entry((a.0, a.1, b.0, b.1)).or_insert(Seen { from: m.t, to: m.t, frames: 0, size: 0.0 });
                        (e.to, e.frames) = (m.t + step, e.frames + 1);
                    }
                }
            }
        }
        for m in all.span(from, to) {
            let empty = !m.facts.iter().any(visible);
            if empty && blank.is_none() {
                blank = Some(m.t);
            }
            if let Some(t) = blank.filter(|_| !empty) {
                blank = None;
                if t > 0.0 && m.t - t > 0.25 {
                    let place = film.scenes[m.facts.first().map_or(0, |f| f.scene)].id.clone();
                    blanks.push(Problem { error: false, code: "blank", text: format!("the frame is empty for {:.1} s. Start the next thing earlier, or keep something on screen", m.t - t), place, time: Some((t, m.t)) });
                }
            }
        }
        for m in all.span(from, to) {
            for f in m.facts.iter().filter(|f| f.opacity > 0.3) {
                let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &node((f.scene, f.node)).kind else { continue };
                for (i, full, seen) in &f.props {
                    if !s.names[*i].1 {
                        continue;
                    }
                    let share = crate::tell::share(*full, *seen, w, h);
                    if share > 0.2 && share < 0.9 && area(*full) < w * h * 1.5 {
                        let now = m.t - film.scenes[f.scene].start;
                        let list = borne.entry((f.scene, f.node)).or_insert_with(|| s.world.get().as_ref().as_ref().map_or(vec![], |x| x.upholds()));
                        if list.iter().any(|x| x.0 == *i && now >= x.1 && now < x.2) {
                            continue;
                        }
                        let e = cut3d.entry(((f.scene, f.node), *i)).or_insert((0, m.t, m.t, 1.0, *full));
                        e.0 += 1;
                        e.2 = m.t;
                        if share < e.3 {
                            (e.3, e.4) = (share, *full);
                        }
                    }
                }
            }
            let stage = m.facts.iter().find(|f| f.opacity > 0.3 && matches!(&node((f.scene, f.node)).kind, Kind::Clip(crate::clip::Clip { spots: Some(_), .. })) && f.rect.width() > w * 0.95 && f.rect.height() > h * 0.5);
            if let Some(stage) = stage {
                let edge = |r: Rect| r.y0 < h * 0.01 || r.y1 > h * 0.99;
                let words = |r: Rect| m.facts.iter().any(|f| f.opacity > 0.5 && matches!(node((f.scene, f.node)).kind, Kind::Text(_)) && f.ink.iter().any(|i| area(i.intersect(r)) > i.area() * 0.8));
                let bar = m.facts.iter().find(|f| f.order > stage.order && f.solid && f.opacity > 0.9 && f.rect.width() > w * 0.9 && (h * 0.1..h * 0.45).contains(&f.rect.height()) && edge(f.rect) && words(f.rect));
                let rest = if stage.rect.y0 > h * 0.1 { Rect::new(0.0, 0.0, w, stage.rect.y0) } else { Rect::new(0.0, stage.rect.y1, w, h) };
                let short = rest.height() > h * 0.1 && words(rest);
                if bar.is_some() || short {
                    let e = bars.entry(stage.scene).or_insert((0, m.t, m.t, bar.is_some()));
                    e.0 += 1;
                    e.2 = m.t;
                }
            }
        }
        if !ears.is_empty() {
            let known = all.span(from, to).flat_map(|m| m.heard.clone()).collect();
            crate::clear::listen(film, &mut ears, if to == all.len() { f64::MAX } else { to as f64 * step }, known);
        }
        for m in all.span(from, to).filter(|m| !m.mixing) {
            for f in m.facts.iter().filter(|f| f.node > 0 && (!f.ink.is_empty() || !f.drawn.is_empty() || f.solid)) {
                let id = (f.scene, f.node);
                let was = *stood.entry(id).or_insert(f.rect);
                if (was.x0 - f.rect.x0).abs().max((was.y0 - f.rect.y0).abs()).max((was.x1 - f.rect.x1).abs()).max((was.y1 - f.rect.y1).abs()) > 20.0 {
                    lively[f.scene] = true;
                }
                if settled.contains_key(&id) {
                    continue;
                }
                let marks = f.ink.len() + f.drawn.len();
                match arriving.get(&id) {
                    None if f.opacity >= 0.9 || m.t < film.scenes[f.scene].start + 0.07 => {
                        settled.insert(id, true);
                    }
                    None => {
                        arriving.insert(id, (f.rect, marks, f.scale));
                    }
                    Some(&(r, n, k)) if f.opacity >= 0.95 => {
                        let far = (r.x0 - f.rect.x0).abs().max((r.y0 - f.rect.y0).abs()).max((r.x1 - f.rect.x1).abs()).max((r.y1 - f.rect.y1).abs());
                        settled.insert(id, far > 3.0 || n != marks || (k - f.scale).abs() > 0.01);
                    }
                    _ => {}
                }
            }
        }
        for m in all.span(from, to).map(Some).chain((to == all.len()).then_some(None)) {
            let m = m.as_ref();
            let (gap, tilt) = m.filter(|m| !m.mixing && h > w * 1.2 && !staged(m)).map_or((0.0, 0.0), |m| {
                let full = Rect::new(0.0, 0.0, w, h);
                let rects: Vec<Rect> = m.facts.iter().filter(|f| visible(f)).flat_map(|f| parts(f)).map(|r| r.intersect(full)).filter(|r| area(*r) > 0.0 && area(*r) < w * h * 0.8).collect();
                let n = 48usize;
                let filled: Vec<bool> = (0..n).map(|k| {
                    let (y0, y1) = (h * k as f64 / n as f64, h * (k + 1) as f64 / n as f64);
                    let mut spans: Vec<(f64, f64)> = rects.iter().filter(|r| r.y0 < y1 && r.y1 > y0).map(|r| (r.x0, r.x1)).collect();
                    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let (mut reach, mut sum) = (0.0f64, 0.0);
                    for (a, b) in spans {
                        sum += (b - a.max(reach)).max(0.0);
                        reach = reach.max(b);
                    }
                    sum > w * 0.15
                }).collect();
                let (mut most, mut run) = (0usize, 0usize);
                for (k, f) in filled.iter().enumerate() {
                    run = if *f || k < 2 || k >= n - 2 { 0 } else { run + 1 };
                    most = most.max(run);
                }
                let (top, low) = (filled.iter().position(|f| *f).unwrap_or(0) as f64 / n as f64, filled.iter().rev().position(|f| *f).unwrap_or(0) as f64 / n as f64);
                let tilt = if low > 0.26 && low - top > 0.16 { low } else if top > 0.26 && top - low > 0.16 { -top } else { 0.0 };
                if filled.iter().any(|f| *f) { (h * most as f64 / n as f64, tilt) } else { (0.0, 0.0) }
            });
            match (m, hangs) {
                (Some(m), None) if tilt != 0.0 => hangs = Some((m.t, tilt.abs(), tilt > 0.0)),
                (Some(_), Some((t, g, low))) if tilt != 0.0 && (tilt > 0.0) == low => hangs = Some((t, g.min(tilt.abs()), low)),
                (m, Some((t, g, low))) => {
                    hangs = None;
                    let end = m.map_or(film.end(), |m| m.t);
                    if end - t > 2.5 {
                        let place = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                        gaps.push(Problem { error: false, code: "lopsided", text: format!("everything sits at the {} and the {} {:.0}% of the frame stays empty for {:.1} s. Make the drawing bigger until it fills that part, or centre the whole group", if low { "top" } else { "bottom" }, if low { "lower" } else { "upper" }, g * 100.0, end - t), place, time: Some((t, end)) });
                    }
                }
                _ => {}
            }
            match (m, hollow) {
                (Some(m), None) if gap > h * 0.38 => hollow = Some((m.t, gap)),
                (Some(_), Some((t, g))) if gap > h * 0.38 => hollow = Some((t, g.max(gap))),
                (m, Some((t, g))) => {
                    hollow = None;
                    let end = m.map_or(film.end(), |m| m.t);
                    if end - t > 1.4 {
                        let place = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                        gaps.push(Problem { error: false, code: "hollow", text: format!("{:.0}% of the height stays empty in one block for {:.1} s. Make the drawing bigger, or move things together", g / h * 100.0, end - t), place, time: Some((t, end)) });
                    }
                }
                _ => {}
            }
        }
        for (k, m) in all.numbered(from, to).filter(|(_, m)| !m.mixing) {
            for i in at_frame(k) {
                let best = &mut bests[i];
                if staged(&m) && m.facts.iter().any(|f| f.scene == i) {
                    best.0 = 1.0;
                }
                let used = m.facts.iter().filter(|f| f.scene == i && visible(f)).flat_map(|f| parts(f)).map(|r| r.intersect(full)).filter(|r| area(*r) > 0.0 && area(*r) < w * h * 0.8).reduce(|a, b| a.union(b));
                if let Some(r) = used {
                    let k = (r.height() / h).min(1.0).max(if w > h * 1.2 { r.width() / w * 0.7 } else { 0.0 });
                    if k > best.0 {
                        *best = (k, m.t, r.width() / w);
                    }
                }
            }
        }
        for (k, m) in all.numbered(from, to) {
            let Some(after) = all.get(k + 1) else { continue };
            for i in at_frame(k).filter(|i| k + 1 < spans[*i].1) {
                let (still, worst) = &mut stills[i];
                let wide = |f: &Fact| match &node((f.scene, f.node)).kind {
                    Kind::Drawing(_) if !f.drawn.is_empty() => f.drawn.iter().map(|r| r.intersect(full)).filter(|r| area(*r) > 0.0).reduce(|a, b| a.union(b)).map_or(0.0, area),
                    _ => area(f.rect),
                };
                let big = |f: &&Fact| f.scene == i && f.opacity > 0.5 && match &node((f.scene, f.node)).kind { Kind::Drawing(d) => !d.photo, Kind::Lottie(_) | Kind::Clip(_) => true, _ => false } && !node((f.scene, f.node)).quiet && wide(f) > w * h * 0.1;
                let Some(f) = m.facts.iter().filter(big).max_by(|a, b| wide(a).total_cmp(&wide(b))) else {
                    *still = None;
                    continue;
                };
                let same = after.facts.iter().any(|g| (g.scene, g.node) == (f.scene, f.node) && g.look == f.look);
                *still = match (same, *still) {
                    (true, Some((n, a, _))) if n == f.node => Some((n, a, after.t)),
                    (true, _) => Some((f.node, m.t, after.t)),
                    _ => None,
                };
                if let Some(x) = still.filter(|x| worst.is_none_or(|y| x.2 - x.1 > y.2 - y.1)) {
                    *worst = Some(x);
                }
            }
        }
        for (i, s) in film.scenes.iter().enumerate().skip(1).filter(|x| x.1.over > 0.0) {
            let at = s.start + s.over * 0.8;
            let near = (at * film.fps as f64) as usize;
            let near = if near as f64 / film.fps as f64 >= at { near } else { near + 1 };
            let Some(m) = (from..to).contains(&near).then(|| all.get(near)).flatten() else { continue };
            opened[i] = Some(m.facts.iter().filter(|f| f.scene == i && f.opacity > 0.5).any(|f| {
                let inked: f64 = f.ink.iter().chain(&f.drawn).map(|r| area(r.intersect(Rect::new(0.0, 0.0, w, h)))).sum();
                inked > w * h * 0.01 || f.solid && f.node != 0 && area(f.shown) > w * h * 0.01 && area(f.shown) < w * h * 0.9
            }));
        }
    }
    let (inside, cuts) = cropped(film, held);
    out.extend(cuts);
    let brief = |id: Id, piece: usize| lettered.get(&(id, piece)).is_none_or(|w| w.to - w.from < step * 1.5);
    let mut redrawn: BTreeMap<(Id, Id, String), Vec<(Seen, (Id, usize, Id, usize))>> = BTreeMap::new();
    for ((a, i, b, j), s) in crossed.iter().filter(|((a, i, b, j), s)| s.frames < 2 && (brief(*a, *i) || brief(*b, *j))) {
        for word in [said(*a, *i), said(*b, *j)] {
            redrawn.entry((*a, *b, word)).or_default().push((Seen { from: s.from, to: s.to, frames: 1, size: 0.0 }, (*a, *i, *b, *j)));
        }
    }
    let mut redrawn: Vec<Vec<(Seen, (Id, usize, Id, usize))>> = redrawn.into_values().flat_map(|mut l| {
        l.sort_by(|a, b| a.0.from.total_cmp(&b.0.from));
        let mut runs: Vec<Vec<(Seen, (Id, usize, Id, usize))>> = vec![];
        for x in l {
            match runs.last_mut() {
                Some(r) if x.0.from - r[r.len() - 1].0.from < 0.3 => r.push(x),
                _ => runs.push(vec![x]),
            }
        }
        runs
    }).collect();
    redrawn.sort_by_key(|l| std::cmp::Reverse(l.len()));
    let mut told: std::collections::BTreeSet<(Id, usize, Id, usize)> = Default::default();
    for list in redrawn {
        let list: Vec<_> = list.into_iter().filter(|x| !told.contains(&x.1)).collect();
        let hidden = letters.iter().filter(|s| s.lost > 0.3 && list.iter().any(|(_, (a, i, b, j))| s.word == (a.0, a.1, Some(*i)) || s.word == (b.0, b.1, Some(*j)))).count();
        if hidden > 0 {
            continue;
        }
        let mut times: Vec<f64> = list.iter().map(|x| x.0.from).collect();
        times.dedup();
        if times.len() < 2 {
            continue;
        }
        told.extend(list.iter().map(|x| x.1));
        crossed.insert(list[list.len() / 2].1, Seen { from: times[0], to: times[times.len() - 1] + step, frames: times.len(), size: 0.0 });
    }
    for ((a, i, b, j), s) in &crossed {
        let (one, two, long) = (said(*a, *i), said(*b, *j), s.frames as f64 * step);
        let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
        if s.frames < 2 || one == two || letters(&one) < 2 || letters(&two) < 2 {
            continue;
        }
        let text = if long < 0.12 {
            format!("\"{one}\" and \"{two}\" in the drawing pass through each other. Make the swap quick and dim one only while they cross, or move one around the other")
        } else {
            format!("\"{one}\" and \"{two}\" in the drawing are on top of each other for {long:.1} s. Take the first away before the second comes, or let one push the other out")
        };
        out.push(Problem { error: long >= 0.12, code: "overlap", text, place: film.scenes[a.0].id.clone(), time: Some((s.from, s.to)) });
    }
    for ((a, i, b, j), s) in &close {
        let (one, two) = (said(*a, *i), said(*b, *j));
        let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
        let live = |s: &str| s.contains('{');
        if s.frames as f64 * step < 0.4 || (letters(&one) < 2 && !live(&one)) || (letters(&two) < 2 && !live(&two)) || crossed.get(&(*a, *i, *b, *j)).is_some_and(|c| c.frames >= 2) {
            continue;
        }
        out.push(Problem { error: false, code: "crowded", text: format!("\"{one}\" and \"{two}\" in the drawing almost touch. Leave at least {:.0} px between them", s.size), place: film.scenes[a.0].id.clone(), time: Some((s.from, s.to)) });
    }
    let mut inked: Vec<(Id, usize, f64)> = vec![];
    let seen: std::collections::BTreeSet<String> = lettered.iter().filter(|(_, w)| w.inside).map(|((id, piece), _)| said(*id, *piece)).collect();
    for ((id, piece), Word { from, to, size, rested, cut, by, near, tight, calm, away, far, inside }) in &lettered {
        let size = if *rested > 0.0 { rested } else { size };
        let (one, place) = (said(*id, *piece), film.scenes[id.0].id.clone());
        let real = one.contains('{') || one.chars().filter(|c| c.is_alphanumeric()).count() >= 2;
        if let Some(t) = calm.filter(|_| real && !node(*id).quiet) {
            inked.push((*id, *piece, t));
        }
        if *cut >= 0.27 && real {
            out.push(Problem { error: true, code: "off-screen", text: format!("\"{one}\" in the drawing is cut off by the edge of the film by {by:.0} px"), place: place.clone(), time: Some((*from, *to)) });
        } else if *away >= 0.27 && !*inside && real && !seen.contains(&one) {
            out.push(Problem { error: true, code: "off-screen", text: format!("\"{one}\" in the drawing is outside the film all the time. Move it in by {far:.0} px, or take it out"), place: place.clone(), time: Some((*from, *to)) });
        } else if *near >= 0.5 && real {
            out.push(Problem { error: false, code: "edge", text: format!("\"{one}\" in the drawing is {tight:.0} px too close to the edge of the film. Move it further in"), place: place.clone(), time: Some((*from, *to)) });
        }
        let short = |s: &str| s.split_whitespace().count() <= 4;
        let row = short(&one) && lettered.iter().filter(|((o, p), x)| o == id && x.from < *to && x.to > *from && (x.size - size).abs() < size * 0.02 && short(&said(*o, *p))).count() >= 3;
        let brief = one.split_whitespace().count() > 1 && one.chars().any(char::is_lowercase) && to - from < film.end() * 0.9 && !row;
        let (least, good) = legible(w.min(h), brief);
        if to - from >= 0.3 && *size < least && one.chars().any(char::is_alphanumeric) {
            let own = match &node(*id).kind {
                Kind::Drawing(d) => d.pieces[*piece].word.as_ref().map(|x| (x.1 * good / size.max(0.1)).ceil()),
                _ => None,
            };
            let text = format!("\"{one}\" in the drawing is only {size:.0} px tall on a {w:.0} px wide film. Use at least {good:.0} px{}", own.filter(|o| (o - good).abs() > 1.5).map_or(String::new(), |o| format!(", so font-size {o:.0} in this drawing")));
            out.push(Problem { error: false, code: "too-small", text, place, time: Some((*from, *to)) });
        }
    }
    let mut covers = crate::over::find(film, &letters);
    covers.retain(|c| !hits.iter().any(|((kind, a, _), s)| *kind == 4 && s.to - s.from >= 0.21 && *a == (c.word.0, c.word.1) && s.from < c.time.1 && s.to > c.time.0));
    out.extend(covers.iter().map(|c| Problem { error: c.error, code: "covered", text: c.text.clone(), place: c.place.clone(), time: Some(c.time) }));
    for (id, runs) in &pressed {
        let Some(r) = runs.iter().max_by(|a, b| (a.to - a.from).total_cmp(&(b.to - b.from))).filter(|r| r.to - r.from >= 0.5) else { continue };
        let (times, how) = crate::draw::pressed((r.wide, r.high)).unwrap_or((1.0, "narrower"));
        let cure = if how == "narrower" { "Put fewer words in the line, break it into more lines, or make it less tall" } else { "Make it taller, or less wide" };
        let text = format!("the letters of \"{}\" are pressed {times:.0} times {how} than their font: about {:.0} px wide and {:.0} px tall, for {:.1} s. Nobody can read them. {cure}", r.said, r.wide * 0.6, r.high * 0.73, r.to - r.from);
        out.push(Problem { error: false, code: "squeezed", text, place: film.scenes[id.0].id.clone(), time: Some((r.from, r.to)) });
    }
    for ((kind, a, b), s) in &hits {
        if *kind == 6 && covers.iter().any(|c| c.words.contains(&(a.0, a.1, None))) {
            continue;
        }
        let place = film.scenes[a.0].id.clone();
        let time = Some((s.from, s.to));
        let brief = s.to - s.from < 0.27;
        if matches!(kind, 3 | 4) && s.to - s.from < 0.21 {
            continue;
        }
        let (error, code, text) = match kind {
            1 if s.to - s.from < 0.2 => continue,
            1 => (true, "off-screen", format!("{} is cut off by the edge of the film by {:.0} px", name(*a), s.size)),
            2 if a == b => (true, "overflow", format!("{} is bigger than its own box by {:.0} px. Make the text shorter or smaller, or the box bigger", name(*a), s.size)),
            2 => (true, "overflow", format!("{} sticks out of {} by {:.0} px. Make the text shorter or smaller, or the box bigger", name(*a), name(*b), s.size)),
            3 => (!brief, "overlap", format!("{} and {} are on top of each other by {:.0} px", name(*a), name(*b), s.size)),
            4 => {
                let need = crate::over::needs(film, (a.0, a.1, None));
                let life = shown.get(a).map_or((s.from, s.to), |x| (x.0, x.1));
                let clear = free.get(a).map_or(0.0, |f| f.len() as f64 * step);
                let long = life.1 - life.0 - clear;
                let free = format!(". Clear for {clear:.1} of {:.1} s, reading needs {need:.1}", life.1 - life.0);
                (!brief && !crate::over::spared(need, life, s.from, long), "covered", format!("{} is covered by {} ({:.0}%){free}", name(*a), name(*b), s.size))
            }
            7 | 8 | 9 if s.to - s.from < 0.4 => continue,
            10 if s.frames as f64 * step < 0.8 => continue,
            10 => (false, "off-screen", format!("{} is cut by the edge of the film for {:.1} s while the camera moves. Give it depth=\"0\" so it stays on the screen, or keep it inside what the camera shows", name(*a), s.frames as f64 * step)),
            9 => (true, "off-screen", format!("the camera follows {} but the edge of the film cuts it off by up to {:.0} px, because it is too close to the edge of the scene. Move it and its path further in, or use a smaller zoom", name(*a), s.size)),
            7 => (true, "spills", format!("{} sticks out of the panel {} behind it by {:.0} px. Put the text inside the panel and centre it with flex, or make the panel bigger", name(*a), name(*b), s.size)),
            8 => (false, "crowded", format!("{} and {} almost touch. Leave at least half a line between them", name(*a), name(*b))),
            6 if s.frames as f64 * step < 0.6 => continue,
            11 if s.to - s.from < 0.5 => continue,
            11 => (s.size > w.min(h) * 0.02, "edge", format!("{} is {:.0} px too close to the edge of the film and reads as cut off. Keep words at least {:.0} px from every edge: move it in or make it smaller", name(*a), s.size, (w.min(h) * 0.03).ceil())),
            6 => (false, "busy", format!("small decorations cross {} for {:.1} s. Keep them away from words", name(*a), s.frames as f64 * step)),
            _ => (false, "edge", format!("{} sits in the outer strip of the frame. A viewer reads it as pushed to the side or cut off, and phone apps put their buttons there. Move it in or make it smaller", name(*a))),
        };
        out.push(Problem { error, code, text, place, time });
    }
    let music = |c: &&crate::sound::Cue| !c.speech && (c.repeat || c.end - c.start > 4.0) && matches!(c.source, crate::sound::Source::File(..));
    if let Some(c) = film.cues.iter().filter(music).max_by(|a, b| a.end.total_cmp(&b.end)).filter(|c| c.end < film.dur - 1.0) {
        out.push(Problem { error: false, code: "music-short", text: format!("the music ends at {:.1} s and the film goes on to {:.1} s: {:.1} s without it. Add loop, take a skip that is {:.1} s smaller, or choose a longer piece", c.end, film.dur, film.dur - c.end, film.dur - c.end), place: film.scenes.iter().rfind(|s| s.start <= c.end).map_or(String::new(), |s| s.id.clone()), time: Some((c.end, film.dur)) });
    }
    for s in &film.scenes {
        for (n, c) in s.nodes.iter().filter_map(|n| if let Kind::Clip(c) = &n.kind { Some((n, c)) } else { None }) {
            let Some(shot) = c.shot.as_ref().filter(|x| x.volume.is_none() && x.sounds()) else { continue };
            if film.cues.iter().any(|q| matches!(&q.source, crate::sound::Source::File(p, _) if *p == shot.file)) {
                continue;
            }
            let text = format!("{}: \"{}\" has sound (loudest {:.0} dB in the part you use), and the film plays it silent. To hear it add volume=\"1\". If silence is meant, volume=\"0\" says so", n.label, shot.name, shot.loud.unwrap_or(0.0));
            out.push(Problem { error: false, code: "silent-video", text, place: s.id.clone(), time: Some((s.start + shot.shown.0.max(c.start), s.start + shot.shown.1)) });
        }
    }
    if film.asks() {
        let mut runs: Vec<(Id, usize, usize, f64)> = vec![];
        for (k, m) in all.numbered(0, all.len()) {
            let Some(next) = all.get(k + 1) else { continue };
            for f in m.facts.iter().filter(|f| f.opacity > 0.4 && !f.ink.is_empty() && matches!(node((f.scene, f.node)).kind, Kind::Text(_)) && !node((f.scene, f.node)).quiet) {
                let id = (f.scene, f.node);
                let Some(open) = film.asked(id) else { continue };
                let Some(then) = next.facts.iter().find(|n| (n.scene, n.node) == id) else { continue };
                let far = (then.rect.center() - f.rect.center()).hypot() * open / f.letters.iter().map(|l| l.1).fold(1.0, f64::max);
                if far < SMEAR {
                    continue;
                }
                match runs.iter_mut().find(|r| r.0 == id && r.2 + 1 == k) {
                    Some(r) => (r.2, r.3) = (k, r.3.max(far)),
                    None => runs.push((id, k, k, far)),
                }
            }
        }
        for (id, a, b, far) in runs.into_iter().filter(|r| (r.2 - r.1 + 1) as f64 * step >= 0.25) {
            let (from, to) = (a as f64 * step, (b + 1) as f64 * step);
            let least = film.asked(id).unwrap_or(0.0) * SMEAR / far;
            out.push(Problem { error: false, code: "smeared", text: format!("{} moves so fast from {from:.1} to {to:.1} s that shutter=\"{}\" blurs its words by up to {:.0}% of their size. To keep them readable write shutter=\"{:.2}\" or less on it, or move it slower", name(id), film.asked(id).unwrap_or(0.0), far * 100.0, (least * 100.0).floor() / 100.0), place: film.scenes[id.0].id.clone(), time: Some((from, to)) });
        }
    }
    for (id, (from, to, size, _, _)) in &shown {
        let place = film.scenes[id.0].id.clone();
        let Kind::Text(x) = &node(*id).kind else { continue };
        let scene = &film.scenes[id.0];
        let here: Vec<_> = film.said.iter().filter(|s| s.1 >= scene.start - 0.05 && s.1 < scene.start + scene.dur).cloned().collect();
        if let Some((start, end)) = crate::sound::span(&here, &x.words).filter(|s| crate::lang::starts(&x.words).len() > 1 && *to > s.0 && *to < s.1 - 0.15) {
            out.push(Problem { error: false, code: "voice-short", text: format!("{} is gone at {to:.1} s, but the voice says these words from {start:.1} to {end:.1} s. Keep it {:.1} s longer, or say less", node(*id).label, end - to), place: place.clone(), time: Some((*to, end)) });
        }
        if node(*id).quiet {
            continue;
        }
        let words = x.words.split_whitespace().count();
        let need = if crate::lang::foreign(&film.lang, &x.words) { crate::lang::time(&film.lang, &x.words) } else { 0.35 + words as f64 * 0.21 };
        let caption = node(*id).parents.iter().any(|p| film.scenes[id.0].nodes[*p].label == ".pf-caps");
        if to - from + 1e-6 < need && !caption {
            let text = format!("{} has {} but is readable for only {:.1} s. It needs about {need:.1} s", name(*id), if crate::lang::foreign("", &x.words) { crate::lang::size(&x.words) } else { format!("{words} words") }, to - from);
            out.push(Problem { error: false, code: "too-fast", text, place: place.clone(), time: Some((*from, *to)) });
        }
        let brief = words > 1 && x.words.chars().any(char::is_lowercase) && to - from < film.end() * 0.9 && !caption && !in_rows(scene, id.1, |k| shown.get(&(id.0, k)).is_some_and(|s| s.0 < *to && s.1 > *from));
        let (least, good) = legible(w.min(h), brief);
        if size.is_finite() && *size < least {
            let text = format!("{} is only {size:.0} px tall on a {w:.0} px wide film. Use at least {good:.0} px", name(*id));
            out.push(Problem { error: false, code: "too-small", text, place, time: Some((*from, *to)) });
        } else if let Some((size, said, tag)) = raised.get(id).filter(|r| r.0 < least * 0.65) {
            let text = format!("the {} \"{said}\" in {} is only {size:.0} px tall on a {w:.0} px wide film. Give {} at least {:.0} px", match *tag { Some("sub") => "lowered", Some(_) => "raised", None => "small" }, name(*id), tag.map_or("these words".into(), |t| format!("its <{t}>")), (good * 0.65).ceil());
            out.push(Problem { error: false, code: "too-small", text, place, time: Some((*from, *to)) });
        }
    }
    out.extend(crate::bounce::check(film));
    for (i, s) in film.scenes.iter().enumerate().skip(1) {
        if s.over <= 0.0 {
            continue;
        }
        let Some(there) = opened[i] else { continue };
        if !there {
            let text = format!("the scene opens empty: when the change into it is nearly over ({:.1} s), nothing is there yet. Let its main thing be there from 0 s, and bring in only the smaller things after", s.over * 0.8);
            out.push(Problem { error: false, code: "opens-empty", text, place: s.id.clone(), time: Some((s.start, s.start + s.over)) });
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        for n in &s.nodes {
            for m in &n.moves {
                let a = &m.anim;
                let hidden = m.frames.0.first().is_some_and(|f| f.opacity == Some(0.0));
                if a.delay > 0.0 && !a.before && hidden && n.style.opacity > 0.0 {
                    let text = format!("{} is visible before its \"{}\" animation starts, then jumps. Add \"both\" to the animation", n.label, a.name);
                    out.push(Problem { error: true, code: "flash", text, place: s.id.clone(), time: Some((s.start, s.start + a.delay)) });
                }
                if a.delay >= film.reads(s) && a.name != "pf-out" {
                    let text = format!("{}: \"{}\" starts at {:.1} s but the scene ends at {:.1} s", n.label, a.name, a.delay, film.reads(s));
                    out.push(Problem { error: true, code: "never-plays", text, place: s.id.clone(), time: None });
                }
            }
        }
        if let Some(n) = s.nodes.iter().enumerate().find(|(j, n)| matches!(n.kind, Kind::Text(_)) && !n.quiet && !shown.contains_key(&(i, *j)) && !inside.contains(&(i, *j)) && !s.nodes.iter().enumerate().any(|(k, o)| k != *j && o.label == n.label && shown.contains_key(&(i, k)))) {
            let (from, to) = all.scene(i);
            let over = all.span(from, to).find_map(|m| m.buried.iter().find(|b| b.0 == (i, n.0)).map(|b| b.1));
            let (code, text) = over.map_or_else(|| ("never-seen", format!("{} is never visible", n.1.label)), |b| ("covered", format!("{} is never visible, because {} covers it", n.1.label, name(b))));
            let text = if code == "never-seen" { text + &gone(n.1, film.reads(s)) } else { text };
            let dim = faint.get(&(i, n.0));
            let (code, text) = dim.map_or((code, text), |(o, t)| ("too-faint", format!("{} is on screen but too faint to read: its opacity is never above {:.2} (at {t:.1} s), and words need at least 0.50. Raise the opacity in its style or animation, and of what holds it. If it is only decoration, add the word decorative to its tag", n.1.label, (o * 100.0).floor() / 100.0)));
            out.push(Problem { error: true, code, text, place: s.id.clone(), time: dim.map(|d| (d.1, d.1)) });
        }
    }
    let first = all.iter().find(|m| m.facts.iter().any(|f| f.node > 0 && f.opacity > 0.5 && (!f.ink.is_empty() || matches!(node((f.scene, f.node)).kind, Kind::Image(..) | Kind::Clip(_) | Kind::Lottie(_) | Kind::Drawing(_)) || !node((f.scene, f.node)).style.fills.is_empty())));
    let t = first.map_or(film.end(), |m| m.t);
    if t > 0.35 {
        out.push(Problem { error: false, code: "slow-start", text: format!("nothing is on screen for the first {t:.1} s. People scroll past an empty start"), place: film.scenes[0].id.clone(), time: Some((0.0, t)) });
    }
    let dark = all.iter().take_while(|m| !m.facts.iter().any(visible)).count() as f64 / film.fps as f64;
    if film.dur > 3.0 && dark > 0.0 {
        out.push(Problem { error: false, code: "frame-zero", text: "the very first frame is empty. It is the cover people see before the film plays: have the main thing there at 0 s, large (no entrance on it, or start the entrance already half done with a negative delay). Words come when the brief says: do not move them earlier for this".into(), place: film.scenes[0].id.clone(), time: Some((0.0, 0.03)) });
    }
    out.extend(blanks);
    if let Some(m) = all.iter().find(|m| m.t >= 0.3) {
        let full = Rect::new(0.0, 0.0, w, h);
        let (mut words, mut picture) = (0.0, 0.0);
        for f in m.facts.iter().filter(|f| visible(f)) {
            let sum: f64 = parts(f).iter().map(|r| area(r.intersect(full))).filter(|a| *a < w * h * 0.8).sum();
            let props = f.props.iter().map(|p| area(p.2)).filter(|a| *a < w * h * 0.8).fold(0.0, f64::max);
            if f.ink.is_empty() { picture += sum.max(props) } else { words += sum }
        }
        if filmed(&m) {
            picture = w * h;
        }
        let place = film.scenes[0].id.clone();
        let text = match (words > w * h * 0.004, picture > w * h * 0.02) {
            (true, true) => None,
            (true, false) => Some("the film opens on words with nothing to look at. Show the main object from 0 s too, large, and let it move"),
            (false, true) => None,
            _ => Some("the film opens empty. People decide in the first second: show the main object from 0 s, large and already moving. Keep the words in the order and at the moments the brief gives"),
        };
        if let Some(text) = text.filter(|_| film.dur > 3.0) {
            out.push(Problem { error: false, code: "first-frame", text: text.into(), place, time: Some((0.0, 0.3)) });
        }
    }
    for (scene, (n, a, b, bar)) in bars {
        if n as f64 / film.fps as f64 >= 1.0 {
            let what = if bar { "a solid bar behind the words covers part of the 3D scene" } else { "the 3D scene stops where the words begin" };
            out.push(Problem { error: false, code: "bar-over-3d", text: format!("{what}, so the film looks like a slide with a title strip. Let the <world> fill the whole frame (inset: 0px), take the bar away and set the words on the scene's own calm wall, sky or background, with <shot clear=\"top 30%\"/> to keep that part free"), place: film.scenes[scene].id.clone(), time: Some((a, b)) });
        }
    }
    out.extend(crate::clear::problems(film, ears));
    out.extend(crate::lens::problems(film));
    out.extend(crate::travel::problems(film));
    let mut strayed: Vec<(Id, String)> = vec![];
    for (i, scene) in film.scenes.iter().enumerate() {
        for (j, n) in scene.nodes.iter().enumerate() {
            let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &n.kind else { continue };
            let held = s.world.get();
            for l in held.as_ref().as_ref().map_or(vec![], |x| x.strays(film.w as usize, film.h as usize)) {
                let id = l.name.trim_start_matches('#');
                let state = if l.least < 0.02 { "leaves the picture".to_string() } else { format!("is cut off (at worst only {:.0}% of it shows)", l.least * 100.0) };
                let text = format!("{} {state} for {:.1} s, because it moved and the camera did not: <shot at=\"{}s\" on=\"{id}\"> aims at the place where it was before it fell. move=\"follow\" on that shot keeps it in the picture", l.name, l.long, (l.at * 100.0).round() / 100.0);
                out.push(Problem { error: false, code: "cut-3d", text, place: scene.id.clone(), time: Some((scene.start + l.from, scene.start + l.to)) });
                strayed.push(((i, j), l.name));
            }
            for (id, joint, v, a, b) in held.as_ref().as_ref().map_or(vec![], |x| x.strained(film.scenes.get(i + 1).map_or(film.end(), |n| n.start) - scene.start, film.fps as f64)) {
                let who = id.map_or("a <thing>".to_string(), |i| format!("#{i}"));
                let text = format!("{joint} of {who} goes to {} for {:.1} s. It is made for 0 to 1; a bounce may go a little past that. This far out its parts can go through each other or hang in the air: look at it at {:.1} s. If you did not mean that, keep it in with {joint}=\"{{clamp(…, 0, 1)}}\"", (v * 100.0).round() / 100.0, b - a, scene.start + (a + b) / 2.0);
                out.push(Problem { error: false, code: "joint", text, place: scene.id.clone(), time: Some((scene.start + a, scene.start + b)) });
            }
            let furs = held.as_ref().as_ref().map_or(vec![], |x| x.furs());
            let more = |n: usize| if n > 1 { format!(" (and {} more parts)", n - 1) } else { String::new() };
            let small: Vec<(&String, f32, f64)> = furs.iter().filter_map(|f| f.1.map(|s| (&f.0, s.0, s.1))).collect();
            if let Some((who, px, t)) = small.iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
                let text = format!("{who}{}: its fur is only {px:.1} px long on the frame at {t:.1} s, too small to see hairs, and it can flicker when it moves. Bring it nearer, make fur longer, or leave fur out when it stays that small", more(small.len()));
                out.push(Problem { error: false, code: "fur-small", text, place: scene.id.clone(), time: Some((scene.start + t, scene.start + t)) });
            }
            let thin: Vec<&String> = furs.iter().filter(|f| f.2).map(|f| &f.0).collect();
            if let Some(who) = thin.first() {
                let text = format!("{who}{}: this fur needs more hairs than the engine draws (60,000 on one mesh, 200,000 in a world), so they stand further apart and are wider. A longer fur or a smaller thick needs fewer", more(thin.len()));
                out.push(Problem { error: false, code: "fur-many", text, place: scene.id.clone(), time: None });
            }
            if let Some((hz, dist, a, b)) = held.as_ref().as_ref().and_then(|x| x.hazed(film.scenes.get(i + 1).map_or(film.dur, |n| n.start) - scene.start, film.w as usize, film.h as usize)) {
                let want = (dist * 4.0).ceil().max(20.0);
                let text = format!("haze ({hz:.1}) ends nearer than the object of the shot ({dist:.1} units away), so it hides the scene. haze is a distance, not a density: use haze=\"{want:.0}\" or higher");
                out.push(Problem { error: false, code: "haze", text, place: scene.id.clone(), time: Some((scene.start + a, scene.start + b)) });
            }
        }
    }
    for (i, s) in crate::clear::screens(film) {
        let (place, from) = (film.scenes[i].id.clone(), film.scenes[i].start);
        if let Some((t, size, words)) = s.words.filter(|x| x.1 < w.min(h) * 0.024) {
            out.push(Problem { error: false, code: "screen-small", text: format!("{}: the largest words on the screen (\"{words}\") are only {size:.0} px tall on the frame. Bring it nearer, or show fewer and larger words", s.name), place: place.clone(), time: Some((from + t, from + t)) });
        }
        if let Some((a, b, most)) = s.slant {
            out.push(Problem { error: false, code: "screen-slant", text: format!("{}: the screen is turned {most:.0} degrees from the camera, over 35 for {:.1} s, so it is hard to read. Turn it to the camera while something happens on it", s.name, b - a), place, time: Some((from + a, from + b)) });
        }
    }
    let whole: Vec<(Id, usize)> = cut3d.keys().copied().collect();
    for ((id, i), (n, a, b, share, r)) in cut3d {
        let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &node(id).kind else { continue };
        if whole.iter().any(|(o, k)| *o == id && *k != i && s.names[i].0.strip_prefix(s.names[*k].0.as_str()).is_some_and(|r| r.starts_with('-'))) {
            continue;
        }
        if n as f64 / film.fps as f64 >= 1.0 && !strayed.iter().any(|x| x.0 == id && x.1 == s.names[i].0) {
            let sides: Vec<&str> = [(r.x0 < 0.0, "left"), (r.x1 > w, "right"), (r.y0 < 0.0, "top"), (r.y1 > h, "bottom")].iter().filter(|x| x.0).map(|x| x.1).collect();
            if sides.is_empty() {
                continue;
            }
            out.push(Problem { error: false, code: "cut-3d", text: format!("{} is cut off by the {} edge for {:.1} s (at worst only {:.0}% of it shows). <shot on=\"{}\"/> keeps it whole in the picture", s.names[i].0, sides.join(" and "), n as f64 / film.fps as f64, share * 100.0, s.names[i].0), place: film.scenes[id.0].id.clone(), time: Some((a, b)) });
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        let came: Vec<bool> = arriving.keys().filter(|id| id.0 == i).filter_map(|id| settled.get(id).copied()).collect();
        let flat = came.iter().filter(|x| !**x).count();
        if came.len() >= 3 && flat * 5 >= came.len() * 4 && !lively[i] && s.looks.is_empty() {
            out.push(Problem { error: false, code: "only-fades", text: format!("{flat} of {} things in this scene only fade in. Let them move: rise or slide in, grow (pop), draw themselves (draw), fly along a path, or count up", came.len()), place: s.id.clone(), time: Some((s.start, s.start + s.dur)) });
        }
    }
    out.extend(gaps);
    for (i, s) in film.scenes.iter().enumerate() {
        let best = &bests[i];
        let close = i > 0 && i + 1 == film.scenes.len() && s.dur < 4.0;
        if best.0 > 0.0 && best.0 < 0.42 && !close {
            out.push(Problem { error: false, code: "small", text: format!("the content fills only {:.0}% of the frame's height. Make the main thing bigger, or add a drawing that shows it", best.0 * 100.0), place: s.id.clone(), time: Some((best.1, best.1)) });
        }
    }
    let mut from = 0;
    for i in 1..=all.len() {
        if i == all.len() || all.look(i) != all.look(from) {
            let d = (i - from) as f64 * step;
            if d > 2.2 {
                let t = from as f64 / film.fps as f64;
                let s = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                out.push(Problem { error: d >= 3.0, code: "dead-time", text: format!("nothing moves for {d:.1} s. Give the scene camera=\"1.06\" for a slow drift, let the drawing keep doing something, or shorten the scene"), place: s, time: Some((t, t + d)) });
            }
            from = i;
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        let worst = &stills[i].1;
        if let Some((n, a, b)) = worst.as_ref().copied().filter(|x| x.2 - x.1 > 2.5) {
            out.push(Problem { error: b - a >= 5.0, code: "drawing-still", text: format!("{} does not change for {:.1} s while the film goes on. Let it show what the words say, or move a part of it", s.nodes[n].label, b - a), place: s.id.clone(), time: Some((a, b)) });
        }
    }
    if let Some(m) = all.iter().rev().find(|m| m.t < film.end() - 0.3 && !m.mixing).filter(|_| film.dur > 4.0) {
        let n = m.facts.iter().filter(|f| f.opacity > 0.5 && !f.ink.is_empty() && !node((f.scene, f.node)).quiet).count();
        if n > 5 {
            out.push(Problem { error: false, code: "full-ending", text: format!("the last picture still shows {n} separate texts, so the closing line is lost. Clear the frame, for example with a last scene that wipes in, and give the closing line the whole picture"), place: film.scenes.last().map_or(String::new(), |s| s.id.clone()), time: Some((m.t, m.t)) });
        }
    }
    out.extend(centred(film, &all));
    rests.iter().for_each(|(id, t)| {
        if let Some(s) = shown.get_mut(id) {
            s.3 = t[t.len() / 2];
        }
    });
    let (hard, reads) = contrast(film, &shown, &inked);
    let told = |p: &Problem| p.code == "contrast" && covers.iter().any(|c| c.joined && p.time.is_some_and(|t| t.0 >= c.time.0 && t.1 <= c.time.1) && p.text.starts_with(&film.scenes[c.word.0].nodes[c.word.1].label));
    out.extend(hard.into_iter().filter(|p| !told(p)));
    let poor = |r: &[Read]| r.iter().filter(|r| r.piece.is_none() && r.ratio < r.need - 0.05).map(|r| r.id).collect::<Vec<_>>();
    let mut bad = poor(&reads);
    let mut seen: BTreeMap<u64, Vec<Fact>> = BTreeMap::new();
    for share in [7, 1] {
        let other: BTreeMap<Id, _> = shown.iter().filter_map(|(id, s)| {
            let r = rests.get(id).filter(|r| r[r.len() - 1] - r[0] > 1.2 && !bad.contains(id))?;
            let t = r[r.len() * share / 8];
            [t, s.3].iter().for_each(|t| {
                seen.entry((t * 1000.0) as u64).or_insert_with(|| shot(film, *t).facts);
            });
            let behind = |t: f64| ground(film, *id, &seen[&((t * 1000.0) as u64)]);
            (behind(t) != behind(s.3)).then_some((*id, (s.0, s.1, s.2, t, s.4)))
        }).collect();
        if !other.is_empty() {
            let (more, read) = contrast(film, &other, &[]);
            bad.extend(poor(&read));
            out.extend(more.into_iter().filter(|p| !told(p)).map(|p| Problem { error: false, ..p }));
        }
    }
    for pair in film.scenes.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let ground = |s: &crate::film::Scene| s.nodes.first().map(|n| n.style.fills.clone()).unwrap_or_default();
        let carried = b.nodes.iter().filter_map(|n| n.join.as_ref()).any(|j| a.nodes.iter().any(|n| n.join.as_ref() == Some(j)) || j.starts_with('#'));
        if matches!(b.enter, crate::film::Enter::Cut) && ground(a) != ground(b) && b.dur > 0.5 && !carried {
            out.push(Problem { error: false, code: "hard-cut", text: format!("scene \"{}\" jumps in on a new background with a plain cut. Let it come out of the picture: enter=\"open #thing 0.6s\" (a circle grows from it), or wipe, push or zoom", b.id), place: b.id.clone(), time: Some((b.start, b.start)) });
        }
    }
    Whole { list: out, moments: if keep { all.every() } else { vec![] }, reads, covers, unread: crate::over::unread(film, &letters) }
}

fn centred(film: &Film, all: &Moments) -> Vec<Problem> {
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        for (j, n) in s.nodes.iter().enumerate() {
            let r = n.rect;
            let side = r.width().min(r.height());
            if n.quiet || n.kids.len() != 1 || side < 24.0 || r.width().max(r.height()) > side * 1.35 || side > film.w.min(film.h) as f64 * 0.45 || (n.style.fills.is_empty() && n.style.border.0 == 0.0) {
                continue;
            }
            let k = &s.nodes[n.kids[0]];
            let ink = match &k.kind {
                Kind::Text(t) => t.glyphs.iter().map(|g| g.rect).reduce(|a, b| a.union(b)),
                Kind::Drawing(_) => Some(k.rect),
                _ => None,
            };
            let Some(ink) = ink else { continue };
            let d = ink.center() - r.center();
            if d.x.abs().max(d.y.abs()) <= side * 0.08 {
                continue;
            }
            let (from, to) = all.scene(i);
            if let Some(m) = all.span(from, to).find(|m| m.facts.iter().any(|f| (f.scene, f.node) == (i, j) && f.opacity > 0.5)) {
                out.push(Problem { error: false, code: "off-centre", text: format!("{} sits {:.0} px beside the middle of {}. Centre it with display: flex, align-items: center and justify-content: center", k.label, d.x.abs().max(d.y.abs()), n.label), place: s.id.clone(), time: Some((m.t, m.t)) });
            }
        }
    }
    out
}

fn ground(film: &Film, id: Id, facts: &[Fact]) -> Vec<(usize, u64, [i64; 4])> {
    let Some(own) = facts.iter().find(|f| (f.scene, f.node) == id) else { return vec![] };
    let ink = own.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(own.rect);
    let tint = |f: &Fact| std::array::from_fn(|k| (f.color.components[k] * 16.0).round() as i64);
    let under = facts.iter().filter(|f| f.order < own.order && f.opacity > 0.05 && area(f.rect.intersect(ink)) > area(ink) * 0.2);
    let flat = |f: &Fact| if matches!(film.scenes[f.scene].nodes[f.node].kind, Kind::Box) { f.look } else { 0 };
    std::iter::once((0, 0, tint(own))).chain(under.map(|f| (f.node + 1, flat(f), [(f.opacity * 8.0).round() as i64, f.scene as i64, 0, 0]))).collect()
}

fn heights(x: &crate::film::Text) -> (f64, Option<(f64, String, Option<&'static str>)>) {
    let lift = |g: &crate::film::Glyphs| {
        let mut sum = x.spans.get(g.span).map_or(0.0, |s| s.style.lift);
        let mut i = g.span;
        while let Some(s) = x.spans.get(i).filter(|_| i > 0) {
            sum += s.style.sits.map_or(0.0, |v| v.rise());
            i = s.style.holder.min(i - 1);
        }
        sum
    };
    let least = |all: &mut dyn Iterator<Item = &crate::film::Glyphs>| all.map(|g| g.size as f64).fold(f64::INFINITY, f64::min);
    let line = least(&mut x.glyphs.iter().filter(|g| lift(g) == 0.0));
    if !line.is_finite() {
        return (least(&mut x.glyphs.iter()), None);
    }
    let mut words: BTreeMap<usize, (f64, String, Option<&'static str>)> = BTreeMap::new();
    for g in x.glyphs.iter().filter(|g| lift(g) != 0.0) {
        let w = words.entry(g.span).or_insert((f64::INFINITY, String::new(), x.spans.get(g.span).filter(|s| s.style.lift != 0.0).map(|_| if lift(g) > 0.0 { "sup" } else { "sub" })));
        w.0 = w.0.min(g.size as f64);
        g.at.iter().for_each(|c| w.1 += x.words.get(c.0 as usize..c.1 as usize).unwrap_or(""));
    }
    (line, words.into_values().filter(|w| w.1.chars().filter(|c| !c.is_whitespace()).count() > 2).min_by(|a, b| a.0.total_cmp(&b.0)))
}

fn contrast(film: &Film, shown: &BTreeMap<Id, (f64, f64, f64, f64, usize)>, inked: &[(Id, usize, f64)]) -> (Vec<Problem>, Vec<Read>) {
    let jobs: Vec<_> = shown.iter().filter(|(id, s)| s.3 > 0.0 && !film.scenes[id.0].nodes[id.1].quiet).collect();
    let mut times: BTreeMap<u64, (Vec<Id>, Vec<(Id, usize)>)> = BTreeMap::new();
    jobs.iter().for_each(|(id, s)| times.entry((s.3 * 1000.0) as u64).or_default().0.push(**id));
    inked.iter().for_each(|(id, piece, t)| times.entry((t * 1000.0) as u64).or_default().1.push((*id, *piece)));
    let times: Vec<_> = times.into_iter().collect();
    let made: Vec<(Option<Problem>, Option<Read>)> = times
        .par_iter()
        .map_init(
            || std::cell::RefCell::new(Canvas::new(film)),
            |c, (ms, (ids, words))| {
                let t = *ms as f64 / 1000.0;
                let mut s = shot(film, t);
                crop(film, &mut s.facts);
                let bare = crate::draw::fingerprint_bare(&s.plain());
                let px = std::cell::OnceCell::new();
                let mean = |kind: u8, ink: &[Rect], spots: &mut dyn Iterator<Item = (f64, f64)>| -> ([f64; 3], f64) {
                    let mut key = format!("mean {kind} {bare} {} {}", film.w, film.h);
                    ink.iter().for_each(|r| key += &format!(" {:.3} {:.3} {:.3} {:.3}", r.x0, r.y0, r.x1, r.y1));
                    let v = crate::memo::numbers(crate::film::hash(key.as_bytes()), || {
                        let px: &Vec<u8> = px.get_or_init(|| c.borrow_mut().draw(&s.plain(), false).to_vec());
                        let (mut sum, mut k) = ([0.0; 3], 0.0);
                        for (x, y) in spots {
                            if x < 0.0 || y < 0.0 || x >= film.w as f64 || y >= film.h as f64 {
                                continue;
                            }
                            let o = (y as usize * film.w as usize + x as usize) * 4;
                            if px[o + 3] < 128 {
                                continue;
                            }
                            (0..3).for_each(|j| sum[j] += px[o + j] as f64 / 255.0);
                            k += 1.0;
                        }
                        vec![sum[0], sum[1], sum[2], k]
                    });
                    ([v[0], v[1], v[2]], v[3])
                };
                let mut out = vec![];
                for (id, piece) in words {
                    let n = &film.scenes[id.0].nodes[id.1];
                    let Kind::Drawing(d) = &n.kind else { continue };
                    let Some(f) = s.facts.iter().find(|f| (f.scene, f.node) == *id) else { continue };
                    let (Some(w), Some(p)) = (f.words.iter().find(|w| w.0 == *piece), d.pieces.get(*piece)) else { continue };
                    let ink = match p.fill {
                        crate::vector::Ink::Own(c) => c,
                        crate::vector::Ink::Current => f.color,
                        _ => continue,
                    };
                    let lent = p.fill == crate::vector::Ink::Current && (f.lent || p.groups.iter().any(|g| !d.groups[*g].style.hues.is_empty()));
                    let ring = w.1.inflate(3.0, 3.0);
                    let spots = (0..24).flat_map(|i| {
                        let x = ring.x0 + ring.width() * (i as f64 + 0.5) / 24.0;
                        [(x, ring.y0), (x, ring.y1)]
                    });
                    let sides = (0..6).flat_map(|i| {
                        let y = ring.y0 + ring.height() * (i as f64 + 0.5) / 6.0;
                        [(ring.x0, y), (ring.x1, y)]
                    });
                    let (sum, k) = mean(1, &[ring], &mut spots.chain(sides));
                    if k < 20.0 {
                        continue;
                    }
                    let back = sum.map(|v| v / k);
                    let a = ink.components[3] as f64 * w.3;
                    let (top, under) = (luminance(std::array::from_fn(|j| ink.components[j] as f64 * a + back[j] * (1.0 - a))), luminance(back));
                    let ratio = (top.max(under) + 0.05) / (top.min(under) + 0.05);
                    let need = if w.2 > film.w.min(film.h) as f64 * 0.05 { 3.0 } else { 4.5 };
                    let said = p.word.as_ref().map_or("", |x| x.0.as_str());
                    let read = Read { id: *id, piece: Some(*piece), t, ratio, need, top: std::array::from_fn(|j| ink.components[j] as f64), back };
                    out.push((None, Some(read)));
                    if ratio < need - 0.05 {
                        out.push((Some(Problem { error: ratio < 2.0 && !lent, code: "contrast", text: format!("\"{said}\" in the drawing is hard to read on its background (contrast {ratio:.1}, needs {need})"), place: film.scenes[id.0].id.clone(), time: Some((t, t)) }), None));
                    }
                }
                for id in ids {
                    let n = &film.scenes[id.0].nodes[id.1];
                    let Some(f) = s.facts.iter().find(|f| (f.scene, f.node) == *id) else { continue };
                    let Kind::Text(x) = &n.kind else { continue };
                    let fill = n.style.fills.first();
                    let inks: Vec<_> = match fill {
                        Some(f @ (Fill::Linear(..) | Fill::Radial(..) | Fill::Conic(..) | Fill::Sheet(_))) if n.style.clip_text => f.tones(),
                        _ => vec![f.color],
                    };
                    let (sum, k) = mean(2, &f.ink, &mut f.ink.iter().flat_map(|r| (0..6).flat_map(move |gy| (0..24).map(move |gx| (r.x0 + r.width() * (gx as f64 + 0.5) / 24.0, r.y0 + r.height() * (gy as f64 + 0.5) / 6.0)))));
                    if k == 0.0 {
                        continue;
                    }
                    let back = sum.map(|v| v / k);
                    let under = luminance(back);
                    let ratio = inks
                        .iter()
                        .map(|c| {
                            let a = c.components[3] as f64 * f.opacity;
                            let top = luminance(std::array::from_fn(|j| c.components[j] as f64 * a + back[j] * (1.0 - a)));
                            (top.max(under) + 0.05) / (top.min(under) + 0.05)
                        })
                        .fold(0.0, f64::max);
                    let size = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale;
                    let need = if size > film.w.min(film.h) as f64 * 0.05 { 3.0 } else { 4.5 };
                    out.push((None, Some(Read { id: *id, piece: None, t, ratio, need, top: std::array::from_fn(|j| f.color.components[j] as f64), back })));
                    if ratio < need - 0.05 {
                        out.push((Some(Problem {
                            error: ratio < 2.0 && !f.lent,
                            code: "contrast",
                            text: format!("{} is hard to read on its background (contrast {ratio:.1}, needs {need})", n.label),
                            place: film.scenes[id.0].id.clone(),
                            time: Some((t, t)),
                        }), None));
                    }
                }
                out
            },
        )
        .flatten()
        .collect();
    let (mut list, mut reads) = (vec![], vec![]);
    for (p, r) in made {
        list.extend(p);
        reads.extend(r);
    }
    (list, reads)
}

pub fn diff(a: &Film, b: &Film) -> (Vec<(String, String, f64, f64)>, usize) {
    let (x, y) = (moments(a), moments(b));
    let map = |film: &Film, m: &Moment| -> BTreeMap<String, (u64, Rect, String, f64)> {
        m.facts
            .iter()
            .map(|f| {
                let n = &film.scenes[f.scene].nodes[f.node];
                let words = if let Kind::Text(t) = &n.kind { t.words.clone() } else { String::new() };
                (n.key.clone(), (f.look, f.rect, words, f.opacity))
            })
            .collect()
    };
    let name = |film: &Film, k: &str| film.scenes.iter().flat_map(|s| &s.nodes).find(|n| n.key == k).map_or(k.to_string(), |n| n.label.clone());
    let mut seen: BTreeMap<String, (String, std::collections::BTreeSet<&str>, f64, f64)> = BTreeMap::new();
    let mut keys: std::collections::BTreeSet<String> = Default::default();
    let step = 1.0 / b.fps as f64;
    let empty = || BTreeMap::new();
    for i in 0..x.len().max(y.len()) {
        let t = i as f64 * step;
        let p = x.get(i).map_or_else(empty, |m| map(a, &m));
        let q = y.get(i).map_or_else(empty, |m| map(b, &m));
        for k in p.keys().chain(q.keys()) {
            keys.insert(k.clone());
            let mut what = vec![];
            match (p.get(k), q.get(k)) {
                (Some(u), Some(v)) if u.0 != v.0 || (u.3 - v.3).abs() > 0.004 => {
                    if u.2 != v.2 {
                        what.push("text");
                    }
                    let d = (u.1.origin() - v.1.origin()).hypot();
                    if d > 0.5 {
                        what.push("position");
                    }
                    if (u.1.width() - v.1.width()).abs() > 0.5 || (u.1.height() - v.1.height()).abs() > 0.5 {
                        what.push("size");
                    }
                    if (u.3 - v.3).abs() > 0.004 {
                        what.push("fade");
                    }
                    if what.is_empty() {
                        what.push("look");
                    }
                }
                (None, Some(_)) => what.push("appears"),
                (Some(_), None) => what.push("gone"),
                _ => {}
            }
            if !what.is_empty() {
                let label = || if q.contains_key(k) { name(b, k) } else { name(a, k) };
                let e = seen.entry(k.clone()).or_insert_with(|| (label(), Default::default(), t, t));
                e.1.extend(what);
                e.3 = t + step;
            }
        }
    }
    let same = keys.len() - seen.len();
    (seen.into_values().map(|(n, w, a, b)| (n, w.into_iter().collect::<Vec<_>>().join(", "), a, b)).collect(), same)
}

