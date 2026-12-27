use crate::{draw::{self, Op, Shape2}, film::{COUNT_RATE, Enter, Film, Glyphs, Kind}};
use vello_cpu::kurbo::{PathEl, Point, Rect};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy)]
pub struct Seen {
    pub t: f64,
    pub r: Rect,
    pub o: f64,
    pub turn: f64,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub from: f64,
    pub rest: f64,
    pub to: f64,
    pub who: String,
    pub what: String,
    pub weight: f64,
}

struct Line {
    from: f64,
    rest: f64,
    to: f64,
    who: String,
    what: String,
    fade: bool,
    enter: bool,
    sig: String,
}

#[derive(Clone)]
pub struct Moved {
    pub from: f64,
    pub to: f64,
    pub path: String,
    pub who: String,
    pub what: String,
}

impl Moved {
    pub fn line(&self) -> String {
        format!("{}  {}  {}", span(self.from, self.to).trim(), self.who, self.what)
    }
}

fn path(film: &Film, known: &mut Known, (scene, node, key): Key) -> String {
    let nodes = &film.scenes[scene].nodes;
    let mut out: Vec<&str> = nodes[node].parents.iter().map(|p| nodes[*p].label.as_str()).collect();
    out.push(&nodes[node].label);
    if let Kind::Drawing(d) = &nodes[node].kind {
        let it = known.entry((scene, node)).or_insert_with(|| names(d));
        let piece = if key < 0 { Some((-key - 1) as usize) } else { it.firsts.get(&(key as usize)).copied() }.and_then(|i| d.pieces.get(i));
        out.extend(piece.iter().flat_map(|p| p.groups.iter()).map(|g| d.groups[*g].name.as_str()));
    }
    format!(" {} ", out.join(" "))
}

pub type Key = (usize, usize, i64);

#[derive(Default)]
struct Names {
    words: HashMap<i64, usize>,
    named: HashMap<usize, usize>,
    firsts: HashMap<usize, usize>,
}

type Known = HashMap<(usize, usize), Names>;

fn names(d: &crate::vector::Drawing) -> Names {
    let mut out = Names::default();
    for (i, p) in d.walk().enumerate() {
        if let Some(g) = p.groups.last() {
            out.firsts.entry(*g).or_insert(i);
        }
        if p.word.is_some() {
            out.words.entry(p.groups.last().map_or(-(i as i64) - 1, |g| *g as i64)).or_insert(i);
        }
    }
    for (k, n) in d.named.iter().enumerate().filter(|n| n.1.1.len() == 1) {
        out.named.entry(n.1.start).or_insert(k);
    }
    out
}

fn titled(film: &Film, known: &mut Known, (scene, node, key): Key, apart: bool) -> String {
    let n = &film.scenes[scene].nodes[node];
    match &n.kind {
        Kind::Drawing(d) if !d.photo => {
            let it = known.entry((scene, node)).or_insert_with(|| names(d));
            let word = it.words.get(&key).and_then(|i| d.says(*i, film.scenes[scene].dur)).map_or(String::new(), |w| format!(" \"{w}\""));
            let name = if key >= 0 { d.groups[key as usize].name.clone() } else {
                let p = (-key - 1) as usize;
                it.named.get(&p).map_or("shape".to_string(), |k| d.named[*k].0.clone())
            };
            format!("{} › {name}{word}", n.label)
        }
        Kind::Text(x) if x.split && apart => format!("{}, letter by letter", n.label),
        _ => n.label.clone(),
    }
}

fn placed(film: &Film, shot: &draw::Shot, t: f64) -> Vec<(Key, Seen)> {
    let mut out = vec![];
    for f in &shot.facts {
        let n = &film.scenes[f.scene].nodes[f.node];
        match &n.kind {
            Kind::Drawing(d) if !d.photo => {
                let mut here: BTreeMap<i64, (Rect, f64, f64)> = BTreeMap::new();
                for (i, r, o, turn) in &f.parts {
                    let key = d.pieces[*i].groups.last().map_or(-(*i as i64) - 1, |g| d.groups[*g].twin.unwrap_or(*g) as i64);
                    here.entry(key).and_modify(|e| *e = (e.0.union(*r), e.1.max(*o), e.2)).or_insert((*r, *o, *turn));
                }
                out.extend(here.into_iter().map(|(key, (r, o, turn))| ((f.scene, f.node, key), Seen { t, r, o, turn })));
            }
            Kind::Box if n.moves.is_empty() && n.flight.is_none() && n.track.is_none() && n.acts.is_none() => {}
            _ if f.opacity <= 0.02 => {}
            _ => {
                let apart = matches!(&n.kind, Kind::Text(x) if x.split) && f.ink.len() > 1;
                let r = if apart { f.ink[0] } else { f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect) };
                out.push(((f.scene, f.node, 0), Seen { t, r, o: f.opacity, turn: f.turn }));
            }
        }
    }
    out
}

fn span(a: f64, b: f64) -> String {
    format!("{a:5.2}–{b:.2}s")
}

pub type Track = (Key, String, Vec<Seen>);

pub fn tracks(film: &Film, step: f64, from: f64, to: f64, only: Option<&std::collections::BTreeSet<Key>>) -> Vec<Track> {
    let n = ((to - from) / step).ceil() as usize;
    draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
    let seen: Vec<Vec<(Key, bool, Seen)>> = (0..n).into_par_iter().map(|k| {
        let t = (from + k as f64 * step).min(film.dur - 0.001);
        let shot = draw::shot(film, t);
        let root: Vec<Option<Rect>> = film.scenes.iter().enumerate().map(|(i, _)| shot.facts.iter().find(|f| f.scene == i && f.node == 0).map(|f| f.rect)).collect();
        placed(film, &shot, t).into_iter().filter(|p| only.is_none_or(|o| o.contains(&p.0))).map(|(key, mut s)| {
            if let Some(r) = root[key.0].filter(|r| r.width() > 1.0 && r.height() > 1.0) {
                let (kx, ky) = (film.w as f64 / r.width(), film.h as f64 / r.height());
                s.r = Rect::new((s.r.x0 - r.x0) * kx, (s.r.y0 - r.y0) * ky, (s.r.x1 - r.x0) * kx, (s.r.y1 - r.y0) * ky);
            }
            (key, shot.facts.iter().any(|f| (f.scene, f.node) == (key.0, key.1) && f.ink.len() > 1), s)
        }).collect()
    }).collect();
    draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut all: BTreeMap<Key, (String, Vec<Seen>)> = BTreeMap::new();
    let mut known = Known::new();
    for (key, apart, s) in seen.into_iter().flatten() {
        all.entry(key).or_insert_with(|| (titled(film, &mut known, key, apart), vec![])).1.push(s);
    }
    all.into_iter().map(|(k, (w, s))| (k, w, s)).collect()
}

fn way(dx: f64, dy: f64) -> String {
    let mut out = vec![];
    if dx.abs() >= 8.0 {
        out.push(format!("{:.0} px {}", dx.abs(), if dx > 0.0 { "right" } else { "left" }));
    }
    if dy.abs() >= 8.0 {
        out.push(format!("{:.0} px {}", dy.abs(), if dy > 0.0 { "down" } else { "up" }));
    }
    out.join(" and ")
}

thread_local! {
    pub static ENTERS: std::cell::RefCell<Vec<(f64, f64, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
    pub static MOVED: std::cell::RefCell<Vec<Moved>> = const { std::cell::RefCell::new(Vec::new()) };
}

type Stage = BTreeMap<(usize, usize, usize), Vec<(f64, Rect, Rect)>>;
type Said = Vec<(f64, String, Vec<Rect>)>;

pub fn share(full: Rect, seen: Rect, w: f64, h: f64) -> f64 {
    let c = full.center();
    if full.area() < 1.0 {
        return f64::from(c.x >= 0.0 && c.y >= 0.0 && c.x <= w && c.y <= h);
    }
    seen.width().max(0.0) * seen.height().max(0.0) / full.area()
}

fn stage(film: &Film, props: &Stage, said: &Said, step: f64) -> String {
    let (w, h) = (film.w as f64, film.h as f64);
    let place = |r: &Rect| {
        let c = r.center();
        let x = if c.x < w * 0.36 { "left" } else if c.x > w * 0.64 { "right" } else { "centre" };
        let y = if c.y < h * 0.36 { "top " } else if c.y > h * 0.64 { "bottom " } else { "" };
        format!("{y}{x}, {:.0}×{:.0}% of the picture", r.width() / w * 100.0, r.height() / h * 100.0)
    };
    let mut out = String::new();
    let mut all: Vec<(usize, bool, String, Vec<(f64, Rect, Rect)>)> = vec![];
    for ((scene, n, i), seen) in props {
        let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &film.scenes[*scene].nodes[*n].kind else { continue };
        let (name, id) = &s.names[*i];
        if !id && name.starts_with('#') {
            continue;
        }
        match all.iter_mut().find(|a| !id && !a.1 && a.0 == *scene && a.2 == *name) {
            Some(a) => for x in seen {
                match a.3.iter_mut().find(|y| y.0 == x.0) {
                    Some(y) => (y.1, y.2) = (y.1.union(x.1), if x.2.area() <= 0.0 { y.2 } else if y.2.area() <= 0.0 { x.2 } else { y.2.union(x.2) }),
                    None => a.3.push(*x),
                }
            },
            None => all.push((*scene, *id, name.clone(), seen.clone())),
        }
    }
    let travels = if all.is_empty() { vec![] } else { travel(film) };
    let moves = |scene: usize, name: &str| {
        let s = &film.scenes[scene];
        let mut out: Vec<(&str, f64, f64)> = vec![];
        for e in travels.iter().filter(|e| e.who == name && e.to > e.from && e.from >= s.start - 1e-6 && e.from < s.start + s.dur) {
            match out.iter_mut().find(|o| o.0 == e.what && o.1 <= e.to && e.from <= o.2) {
                Some(o) => (o.1, o.2) = (o.1.min(e.from), o.2.max(e.to)),
                None => out.push((&e.what, e.from, e.to)),
            }
        }
        out.iter().take(4).map(|o| format!("{} {:.1}–{:.1} s", o.0, o.1, o.2)).collect::<Vec<_>>()
    };
    all.retain(|a| a.1 || !moves(a.0, &a.2).is_empty());
    let (total, named) = (all.len(), all.iter().filter(|a| a.1).count());
    all.sort_by_key(|a| !a.1);
    for (scene, _, name, seen) in all.iter_mut().take(24) {
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let state = |x: &(f64, Rect, Rect)| {
            let share = share(x.1, x.2, w, h);
            if share > 0.95 { 0u8 } else if share > 0.02 { 1 } else { 2 }
        };
        let mut runs: Vec<(u8, usize, usize)> = vec![];
        for k in 0..seen.len() {
            let gap = k > 0 && seen[k].0 - seen[k - 1].0 > step * 1.5;
            match runs.last_mut() {
                Some(r) if r.0 == state(&seen[k]) && !gap => r.2 = k,
                _ => runs.push((state(&seen[k]), k, k)),
            }
        }
        let mut said_of = vec![];
        for (st, a, b) in runs.iter().filter(|r| r.2 > r.1 + 1 || runs.len() == 1).take(8) {
            let (x, y) = (&seen[*a], &seen[*b]);
            let when = format!("{:.1}–{:.1} s", x.0, y.0 + step);
            said_of.push(match st {
                0 => {
                    let far = (x.1.center() - y.1.center()).hypot() > w.min(h) * 0.05 || (x.1.area() / y.1.area().max(1.0)).ln().abs() > 0.2;
                    if far { format!("{when} whole, from {} to {}", place(&x.1), place(&y.1)) } else { format!("{when} whole, {}", place(&x.1)) }
                }
                1 => {
                    let worst = seen[*a..=*b].iter().min_by(|p, q| (p.2.area() / p.1.area().max(1.0)).total_cmp(&(q.2.area() / q.1.area().max(1.0)))).unwrap_or(x);
                    let sides: Vec<&str> = [(worst.1.x0 < 0.0, "left"), (worst.1.x1 > w, "right"), (worst.1.y0 < 0.0, "top"), (worst.1.y1 > h, "bottom")].iter().filter(|x| x.0).map(|x| x.1).collect();
                    format!("{when} CUT by the {} edge (down to {:.0}% of it)", sides.join(" and "), worst.2.area() / worst.1.area().max(1.0) * 100.0)
                }
                _ => format!("{when} out of the picture"),
            });
        }
        let mut hits: Vec<(String, f64, f64)> = vec![];
        for x in seen {
            for (_, label, ink) in said.iter().filter(|s| (s.0 - x.0).abs() < step * 0.4) {
                let all: f64 = ink.iter().map(|r| r.area()).sum();
                let hit: f64 = ink.iter().map(|r| { let q = r.intersect(x.2); q.width().max(0.0) * q.height().max(0.0) }).sum();
                if hit > all * 0.12 {
                    match hits.iter_mut().find(|e| e.0 == *label) {
                        Some(e) => e.2 = x.0,
                        None => hits.push((label.clone(), x.0, x.0)),
                    }
                }
            }
        }
        said_of.extend(hits.iter().filter(|e| e.2 - e.1 > 0.15).map(|e| format!("BEHIND THE WORDS {} {:.1}–{:.1} s", e.0, e.1, e.2)));
        said_of.extend(moves(*scene, name));
        out += &format!("  {name}  {}\n", said_of.join("; "));
    }
    if total > 24 {
        out += &format!("  and {} more\n", total - 24);
    }
    match (props.is_empty(), total) {
        (true, _) => String::new(),
        (_, 0) => "\n3D: give the objects the brief names an id, like <group id=\"lamp\">, and this tells where each one is in the picture, when an edge cuts it and which words it touches.\n".into(),
        _ => format!("\n3D objects in the picture:\n{out}{}", if named == 0 { "Give the ones the brief names an id, like id=\"lamp\": then marks, shots and the check know them too.\n" } else { "" }),
    }
}

pub fn tell(film: &Film, seen: &[crate::alive::Look]) -> String {
    told(film, (2.0 / film.fps as f64).max(1.0 / 20.0), true, Some(seen)).0
}

pub fn note(film: &Film) {
    told(film, (2.0 / film.fps as f64).max(1.0 / 20.0), true, None);
}

fn solid(film: &Film) -> Vec<Event> {
    let mut packed: Vec<(Event, usize)> = vec![];
    let slack = 2.5 / film.fps as f64;
    for e in travel(film) {
        match packed.iter_mut().find(|(p, _)| p.what == e.what && (p.weight > 0.0 && e.weight > 0.0 || p.who == e.who) && (p.from - e.from).abs() < slack && (p.rest - e.rest).abs() < slack) {
            Some((p, n)) => *n += usize::from(p.who != e.who),
            None => packed.push((e, 0)),
        }
    }
    packed.into_iter().map(|(mut e, n)| {
        if n > 0 {
            e.who = format!("{} and {n} more with no id", e.who);
        }
        e
    }).collect()
}

fn travel(film: &Film) -> Vec<Event> {
    let mut out = vec![];
    for scene in &film.scenes {
        for n in &scene.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(s), fps, .. }) = &n.kind else { continue };
            let steps = (s.steps)();
            let inside = |k: usize, i: usize| s.at.get(k).and_then(|a| a.get(i)).is_some_and(|b| b[2] > b[0] && b[2] > 0.0 && b[3] > 0.0 && b[0] < film.w as f32 && b[1] < film.h as f32);
            let time = |k: usize| scene.start + k as f64 / fps;
            for (i, (name, named)) in s.names.iter().enumerate() {
                let live: Vec<bool> = steps.iter().map(|x| x[i].0 as f64 * fps > 0.05).collect();
                let mut runs: Vec<(usize, usize)> = vec![];
                for k in (0..steps.len()).filter(|k| live[*k]) {
                    match runs.last_mut() {
                        Some(r) if k - r.1 <= 4 => r.1 = k,
                        _ => runs.push((k, k)),
                    }
                }
                let plain = if *named || name.starts_with(['#', '.']) { 0.0 } else { 0.02 };
                for k in 1..steps.len() {
                    if steps[k][i].2 && !steps[k - 1][i].2 && inside(k, i) {
                        out.push(Event { from: time(k), rest: time(k), to: time(k), who: name.clone(), what: "appears".into(), weight: plain });
                    }
                }
                for (a, b) in runs.into_iter().filter(|r| r.1 - r.0 >= 2 && (r.0..=r.1).any(|k| inside(k, i))) {
                    let whole: f32 = steps[a..=b].iter().map(|x| x[i].0).sum();
                    if whole < 0.06 {
                        continue;
                    }
                    let mut sum = 0.0;
                    let rest = (a..=b).find(|k| { sum += steps[*k][i].0; sum > whole * 0.94 }).unwrap_or(b);
                    let (p, q) = (steps[a][i].1, steps[(b + 1).min(steps.len() - 1)][i].1);
                    let far: [f32; 3] = std::array::from_fn(|j| q[j] - p[j]);
                    let what = if far[1].abs() > 0.25 && far[1].abs() > far[0].hypot(far[2]) * 0.6 { if far[1] < 0.0 { "comes down" } else { "goes up" } } else if far[0].hypot(far[2]) > 0.25 { "travels" } else { "moves" };
                    let end = if b + 2 >= steps.len() { scene.start + film.reads(scene) } else { time(b + 1) };
                    out.push(Event { from: time(a), rest: if end >= scene.start + film.reads(scene) { end } else { time(rest + 1) }, to: end, who: name.clone(), what: what.into(), weight: plain });
                    for k in a + 1..=b.min(steps.len() - 2) {
                        let fall = steps[k][i].1[1] - steps[k - 1][i].1[1];
                        let next = steps[k + 1][i].1[1] - steps[k][i].1[1];
                        if (fall as f64) * fps < -0.6 && next > fall * 0.3 && k + 3 < b {
                            out.push(Event { from: time(k), rest: time(k), to: time(k), who: name.clone(), what: "lands".into(), weight: plain });
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn events(film: &Film) -> Vec<Event> {
    let mut out = told(film, 1.0 / film.fps as f64, false, None).1;
    out.extend(solid(film));
    out.extend(strokes(film));
    out.extend(counts(film));
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}

fn strokes(film: &Film) -> Vec<Event> {
    use crate::marks::{LOOKS, Look};
    let drawn = |l: Look| matches!(l, Look::Ring | Look::Box | Look::Underline | Look::Highlight | Look::Arrow | Look::Bracket);
    film.scenes.iter().flat_map(|s| s.marks.iter().filter(|m| drawn(m.look)).map(move |m| {
        let from = s.start + m.at;
        Event { from, rest: from + m.time, to: from + m.time, who: format!("the {} on {}", LOOKS[m.look as usize], m.on), what: "is drawn".into(), weight: 0.05 }
    })).collect()
}

fn counts(film: &Film) -> Vec<Event> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Text(x) = &n.kind else { continue };
            let Some(c) = &x.count else { continue };
            let same = |k: &[Glyphs]| k.iter().flat_map(|g| g.glyphs.iter().map(|g| g.id)).eq(x.glyphs.iter().flat_map(|g| g.glyphs.iter().map(|g| g.id)));
            let last = c.steps.iter().rposition(|k| !same(k)).map_or(0, |k| k + 1);
            let from = s.start + c.delay;
            let rest = from + last as f64 / COUNT_RATE;
            out.push(Event { from, rest, to: rest, who: n.label.clone(), what: "counts".into(), weight: 0.05 });
        }
    }
    out
}

fn outline(op: &Op) -> Option<(bool, Vec<Point>)> {
    let (clip, path, at) = match op {
        Op::Clip(p, t) | Op::Blend(_, _, p, t) => (true, p, *t),
        Op::Draw(Shape2::Path(p) | Shape2::Even(p) | Shape2::Pen(p, _) | Shape2::Line(p, ..), _, t, a) if *a > 0.02 => (false, p, *t),
        _ => return None,
    };
    let spot = |e: &PathEl| match e {
        PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => Some(at * *p),
        PathEl::ClosePath => None,
    };
    Some((clip, path.elements().iter().filter_map(spot).collect()))
}

fn apart(a: &[Point], b: &[Point], frame: Rect) -> f64 {
    let hold = |p: &Point| Point::new(p.x.clamp(frame.x0, frame.x1), p.y.clamp(frame.y0, frame.y1));
    if a.len() == b.len() {
        return a.iter().zip(b).map(|(a, b)| hold(a).distance(hold(b))).fold(0.0, f64::max);
    }
    let round = |v: &[Point]| v.iter().map(hold).fold(None, |r: Option<Rect>, p| Some(r.map_or(Rect::from_points(p, p), |r| r.union_pt(p))));
    match (round(a), round(b)) {
        (Some(a), Some(b)) => [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1].iter().fold(0.0, |m, v| v.abs().max(m)),
        _ => 0.0,
    }
}

fn hushed(film: &Film, step: f64, count: usize, busy: &mut [bool]) -> Vec<Line> {
    let least = (film.w as f64).min(film.h as f64) * 0.0016;
    let (w, h) = (film.w as usize, film.h as usize);
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let when = |k: usize| (k as f64 * step).min(film.end() - 0.001);
    let mut found: BTreeMap<(String, &'static str), Vec<usize>> = BTreeMap::new();
    let skins: Vec<(usize, f64, Vec<(String, Vec<(f64, f64)>)>)> = film.scenes.iter().enumerate().flat_map(|(i, s)| s.nodes.iter().filter_map(move |n| match &n.kind {
        Kind::Clip(crate::clip::Clip { spots: Some(p), .. }) => Some((i, s.start, p.world.get().as_ref().as_ref().map_or(vec![], |w| w.skins()))),
        _ => None,
    })).collect();
    for (_, start, all) in &skins {
        for (who, runs) in all {
            for k in (0..count).filter(|k| runs.iter().any(|r| when(*k) + step > start + r.0 + 1e-6 && when(*k) < start + r.1 - 1e-6)) {
                found.entry((who.clone(), "the picture on its skin moves")).or_default().push(k);
            }
        }
    }
    let mut last: Option<(usize, draw::Shot)> = None;
    for k in (0..count.saturating_sub(1)).filter(|k| !busy[*k] && !busy[*k + 1]) {
        let one = match last.take() {
            Some((i, s)) if i == k => s,
            _ => draw::shot(film, when(k)),
        };
        let two = draw::shot(film, when(k + 1));
        for f in &one.facts {
            let Some(g) = two.facts.iter().find(|g| (g.scene, g.node) == (f.scene, f.node)) else { continue };
            let n = &film.scenes[f.scene].nodes[f.node];
            match &n.kind {
                Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) if f.opacity > 0.02 => {
                    let start = film.scenes[f.scene].start;
                    let held = s.world.get();
                    for who in held.as_ref().as_ref().map_or(vec![], |x| x.shift(when(k) - start, when(k + 1) - start, w, h, least)) {
                        found.entry((who, "moves")).or_default().push(k);
                    }
                }
                Kind::Drawing(_) if f.opacity > 0.02 && f.ops.2 - f.ops.0 == g.ops.2 - g.ops.0 => {
                    let pairs = one.ops[f.ops.0..f.ops.2].iter().zip(&two.ops[g.ops.0..g.ops.2]);
                    let far = pairs.filter_map(|(a, b)| Some((outline(a)?, outline(b)?))).filter(|(a, b)| a.0 == b.0 && apart(&a.1, &b.1, frame) > least).map(|x| x.0.0).max();
                    if let Some(clip) = far {
                        found.entry((n.label.clone(), if clip { "the edge that cuts it (clip or mask) moves" } else { "its shape changes" })).or_default().push(k);
                    }
                }
                _ => {}
            }
        }
        last = Some((k + 1, two));
    }
    let mut out = vec![];
    for ((who, what), at) in found {
        let mut runs: Vec<(usize, usize)> = vec![];
        for k in at {
            (busy[k], busy[k + 1]) = (true, true);
            match runs.last_mut() {
                Some(r) if k - r.1 <= 2 => r.1 = k,
                _ => runs.push((k, k)),
            }
        }
        for (a, b) in runs.into_iter().filter(|r| r.1 > r.0) {
            let (from, to) = (when(a), when(b + 1));
            out.push(Line { from, rest: to, to, who: who.clone(), what: what.into(), fade: false, enter: false, sig: String::new() });
        }
    }
    out
}

fn creeps(film: &Film, &(scene, node, _): &Key, who: &str, seen: &[Seen], runs: &[(usize, usize)], step: f64) -> Vec<Line> {
    let side = (film.w as f64).min(film.h as f64);
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let s = &film.scenes[scene];
    if s.nodes[node].parents.iter().chain([&node]).any(|n| crate::alive::pushed(s, *n).is_some()) {
        return vec![];
    }
    let back = (0.5 / step).ceil() as usize;
    let turn = |a: &Seen, b: &Seen| {
        let d = b.turn - a.turn;
        d - 360.0 * (d / 360.0).round()
    };
    let mut out: Vec<(usize, usize)> = vec![];
    for i in back..seen.len() {
        let (a, b) = (&seen[i - back], &seen[i]);
        let whole = b.t - a.t < step * (back as f64 + 0.5) && !runs.iter().any(|r| r.0 < i && r.1 > i - back);
        let edge = [a.r.x0 - b.r.x0, a.r.y0 - b.r.y0, a.r.x1 - b.r.x1, a.r.y1 - b.r.y1].iter().fold(0.0, |m: f64, v| m.max(v.abs()));
        if !whole || b.o < 0.05 || b.r.intersect(frame).area() <= 0.0 || edge < side * 0.003 && turn(a, b).abs() < 0.5 {
            continue;
        }
        match out.last_mut() {
            Some(r) if i - back <= r.1 => r.1 = i,
            _ => out.push((i - back, i)),
        }
    }
    out.into_iter().filter(|r| seen[r.1].t - seen[r.0].t >= 0.99).map(|(a, b)| {
        let (x, y) = (&seen[a], &seen[b]);
        let v = y.r.center() - x.r.center();
        let grow = (y.r.width() * y.r.height()).max(1.0).sqrt() / (x.r.width() * x.r.height()).max(1.0).sqrt();
        let turned: f64 = (a..b).map(|i| turn(&seen[i], &seen[i + 1])).sum();
        let mut what: Vec<String> = Some(way(v.x, v.y)).filter(|w| !w.is_empty()).into_iter().collect();
        if turned.abs() > 1.0 {
            what.push(format!("turning {turned:.0}°"));
        } else if (grow - 1.0).abs() > 0.01 {
            what.push(format!("{} ×{grow:.2}", if grow > 1.0 { "growing" } else { "shrinking" }));
        }
        let what = if what.is_empty() { "moves slowly in place".to_string() } else { format!("moves slowly, {}", what.join(", ")) };
        Line { from: x.t, rest: y.t, to: y.t, who: who.to_string(), what, fade: false, enter: false, sig: String::new() }
    }).collect()
}

fn told(film: &Film, step: f64, words: bool, look: Option<&[crate::alive::Look]>) -> (String, Vec<Event>) {
    let side = (film.w as f64).min(film.h as f64);
    let count = (film.end() / step).ceil() as usize;
    let mut all: BTreeMap<(usize, usize, i64), (String, Vec<Seen>)> = BTreeMap::new();
    let mut known = Known::new();
    let (mut props, mut said): (Stage, Said) = (BTreeMap::new(), vec![]);
    let mut glides: Vec<usize> = vec![];
    draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
    for k in 0..count {
        let t = (k as f64 * step).min(film.end() - 0.001);
        let shot = draw::shot(film, t);
        for f in &shot.facts {
            let n = &film.scenes[f.scene].nodes[f.node];
            if let Kind::Clip(c) = &n.kind {
                let here = t - film.scenes[f.scene].start;
                if c.shot.is_some() && f.opacity > 0.3 && c.index(here) != c.index(here + step) {
                    glides.push(k);
                }
                if let Some(s) = &c.spots {
                    let i = c.index(t - film.scenes[f.scene].start);
                    if let (Some(a), Some(b)) = (s.eye.get(i), s.eye.get(i + 1)) {
                        if a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.0008) {
                            glides.push(k);
                        }
                    }
                }
            }
            for (i, full, seen) in &f.props {
                props.entry((f.scene, f.node, *i)).or_default().push((t, *full, *seen));
            }
            if matches!(n.kind, Kind::Text(_)) && f.opacity > 0.4 && !f.ink.is_empty() {
                said.push((t, n.label.clone(), f.ink.clone()));
            }
        }
        for (key, seen) in placed(film, &shot, t) {
            all.entry(key).or_insert_with(|| (titled(film, &mut known, key, shot.facts.iter().any(|f| (f.scene, f.node) == (key.0, key.1) && f.ink.len() > 1)), vec![])).1.push(seen);
        }
    }
    draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut lines: Vec<Line> = vec![];
    let mut busy = vec![false; count + 1];
    glides.iter().for_each(|k| busy[*k] = true);
    for s in &film.scenes {
        for l in s.story.iter().filter(|l| l.did.contains(" are typed ") || l.did.contains(" counts to ")) {
            (((s.start + l.from) / step) as usize..=(((s.start + l.to) / step) as usize).min(count)).for_each(|k| busy[k] = true);
        }
    }
    for s in &film.scenes {
        for (j, n) in s.nodes.iter().enumerate() {
            let Some(k) = crate::alive::pushed(s, j) else { continue };
            busy[(s.start / step) as usize..=(((s.start + film.reads(s)) / step) as usize).min(count)].fill(true);
            lines.push(Line { from: s.start, rest: s.start + film.reads(s), to: s.start + film.reads(s), who: n.label.clone(), what: format!("comes slowly closer, ×{k:.2} (alive on <film>)"), fade: false, enter: false, sig: String::new() });
        }
    }
    for seen in props.values() {
        for x in seen.windows(2).filter(|x| x[1].2.width() > 1.0 && x[1].2.height() > 1.0) {
            let (a, b) = (x[0].1, x[1].1);
            if (a.center() - b.center()).hypot() > side * 0.0012 || (a.width() - b.width()).abs() + (a.height() - b.height()).abs() > side * 0.0016 {
                busy[((x[1].0 / step).round() as usize).min(count)] = true;
                busy[((x[0].0 / step).round() as usize).min(count)] = true;
            }
        }
    }
    MOVED.take();
    let mut slow: Vec<Line> = vec![];
    for (spot @ (scene, node, _), (who, seen)) in &all {
        let had = lines.len();
        let node_at = *node;
        let s = &film.scenes[*scene];
        let (start, end) = (s.start, (s.start + s.dur).min(film.end()));
        let changed = |a: &Seen, b: &Seen| {
            let far = (b.r.center() - a.r.center()).hypot() > side * 0.002;
            let size = (b.r.width() - a.r.width()).abs() > a.r.width().max(4.0) * 0.012 || (b.r.height() - a.r.height()).abs() > a.r.height().max(4.0) * 0.012;
            far || size || (b.turn - a.turn).abs() > 1.0 || (b.o - a.o).abs() > 0.02
        };
        let mut runs: Vec<(usize, usize)> = vec![];
        for i in 1..seen.len() {
            if seen[i].t - seen[i - 1].t > step * 1.5 || !changed(&seen[i - 1], &seen[i]) {
                continue;
            }
            match runs.last_mut() {
                Some(r) if i - r.1 <= 2 => r.1 = i,
                _ => runs.push((i - 1, i)),
            }
        }
        slow.extend(creeps(film, spot, who, seen, &runs, step));
        let first = seen[0];
        let last = seen[seen.len() - 1];
        let track = s.nodes.get(node_at).and_then(|n| n.track.as_ref());
        let near = |at: f64, t: f64| (start + at - t).abs() < step * 2.5;
        let takes = track.is_some_and(|k| k.start == 0.0 && k.then.first().is_some_and(|x| near(x.at, first.t)));
        let hands = track.is_some_and(|k| k.then.last().is_some_and(|x| x.time < 0.01 && near(x.at, last.t)));
        if takes && first.t > start + step * 1.5 {
            lines.push(Line { from: first.t, rest: first.t, to: first.t, who: who.clone(), what: "takes over the box before it".into(), fade: false, enter: true, sig: String::new() });
        } else if runs.first().is_none_or(|r| r.0 > 0) && first.t > start + step * 1.5 {
            lines.push(Line { from: first.t, rest: first.t, to: first.t, who: who.clone(), what: "appears at once, with no movement".into(), fade: false, enter: true, sig: String::new() });
            ENTERS.with_borrow_mut(|e| e.push((first.t, first.t, 3)));
        }
        for (a, b) in &runs {
            let (x, y) = (seen[*a], seen[*b]);
            for k in (x.t / step).round() as usize..=((y.t / step).round() as usize).min(count) {
                busy[k] = true;
            }
            let mut what = vec![];
            let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
            let out_of = |r: Rect| r.intersect(frame).area() < r.area().max(1.0) * 0.1;
            let enters = (*a == 0 && (x.t > start + step * 1.5 || x.o < 0.5)) || (out_of(x.r) && !out_of(y.r));
            let leaves = (*b == seen.len() - 1 && y.t < end - step * 2.5) || (out_of(y.r) && !out_of(x.r)) || (y.o < 0.05 && x.o > 0.5);
            let v = y.r.center() - x.r.center();
            let long = v.hypot();
            let path: f64 = (*a..*b).map(|i| (seen[i + 1].r.center() - seen[i].r.center()).hypot()).sum();
            if long > side * 0.01 {
                let past = (*a..=*b).any(|i| (seen[i].r.center() - x.r.center()).dot(v) / long > long * 1.03);
                let to = Some(way(v.x, v.y)).filter(|w| !w.is_empty()).unwrap_or_else(|| format!("{long:.0} px"));
                what.push(format!("moves {to}{}", if past { ", goes past and comes back" } else if path > long * 1.25 { ", not in a straight line" } else { "" }));
            } else if path > side * 0.03 {
                what.push(format!("shakes or bounces in place ({path:.0} px of travel)"));
            }
            let grow = (y.r.width() * y.r.height()).max(1.0).sqrt() / (x.r.width() * x.r.height()).max(1.0).sqrt();
            let turned: f64 = (*a..*b).map(|i| {
                let d = seen[i + 1].turn - seen[i].turn;
                d - 360.0 * (d / 360.0).round()
            }).sum();
            let swung = (*a..*b).map(|i| (seen[i + 1].turn - seen[i].turn).abs()).fold(0.0, f64::max);
            if turned.abs() > 3.0 {
                what.push(format!("turns {:.0}°", turned));
            } else if swung > 2.0 {
                what.push("swings and comes to rest".into());
            } else if grow > 1.08 && x.r.width().min(x.r.height()) < 3.0 {
                what.push("opens up from nothing".into());
            } else if grow > 1.08 {
                what.push(format!("grows ×{grow:.1}"));
            } else if grow < 0.92 {
                what.push(format!("shrinks ×{grow:.1}"));
            }
            let fade = if y.o - x.o > 0.1 { Some("fades in") } else if x.o - y.o > 0.1 { Some("fades out") } else { None };
            let only = what.is_empty() && fade.is_some();
            if let Some(f) = fade {
                what.push(if only { format!("only {f}") } else { f.to_string() });
            }
            if what.is_empty() {
                what.push("changes a little".into());
            }
            if enters {
                let kind = if only { 0 } else if what.iter().any(|w| w.starts_with("grows") || w.starts_with("opens")) { 2 } else { 1 };
                ENTERS.with_borrow_mut(|e| e.push((x.t, y.t, kind)));
            }
            let lead = if enters { "enters: " } else if leaves { "leaves: " } else { "" };
            let aim = if long <= side * 0.01 { "in place" } else if v.x.abs() > v.y.abs() { if v.x > 0.0 { "right" } else { "left" } } else if v.y > 0.0 { "down" } else { "up" };
            let sig = if who.contains('"') || !who.contains(" › ") { String::new() } else { format!("{}|{lead}move {aim}{}{}", who.split(" › ").next().unwrap_or(""), if turned.abs() > 3.0 { ", turning" } else { "" }, fade.map_or(String::new(), |f| format!(", {f}"))) };
            let away = |s: &Seen| (s.r.center() - y.r.center()).hypot() / side + ((s.r.width() - y.r.width()).abs() + (s.r.height() - y.r.height()).abs()) / side + (s.o - y.o).abs() * 0.3;
            let most = (*a..=*b).max_by(|i, j| away(&seen[*i]).total_cmp(&away(&seen[*j]))).unwrap_or(*a);
            let rest = (most..=*b).find(|i| away(&seen[*i]) <= away(&seen[most]) * 0.08).map_or(y.t, |i| seen[i].t);
            lines.push(Line { from: x.t, rest, to: y.t, who: who.clone(), what: format!("{lead}{}", what.join(", ")), fade: only, enter: enters, sig });
        }
        if !hands && runs.last().is_none_or(|r| r.1 < seen.len() - 1) && last.t < end - step * 2.5 {
            lines.push(Line { from: last.t, rest: last.t, to: last.t, who: who.clone(), what: "is gone at once, with no movement".into(), fade: false, enter: false, sig: String::new() });
        }
        let path = path(film, &mut known, *spot);
        MOVED.with_borrow_mut(|m| m.extend(lines[had..].iter().map(|l| Moved { from: l.from, to: l.to, path: path.clone(), who: l.who.clone(), what: l.what.clone() })));
    }
    for (i, s) in film.scenes.iter().enumerate().filter(|(i, _)| *i > 0) {
        let how = if s.enter == Enter::Cut { "a cut".to_string() } else { format!("{:?} over {:.1} s", s.enter, s.over).to_lowercase() };
        lines.push(Line { from: s.start, rest: s.start + s.over, to: s.start + s.over, who: format!("scene {} ({})", i + 1, s.id), what: format!("arrives with {how}"), fade: false, enter: false, sig: String::new() });
        if s.enter != Enter::Cut {
            for k in (s.start / step) as usize..=(((s.start + s.over) / step) as usize).min(count) {
                busy[k] = true;
            }
        }
    }
    let quiet = hushed(film, step, count, &mut busy);
    let events = lines.iter().map(|l| Event { from: l.from, rest: l.rest, to: l.to, who: l.who.clone(), what: l.what.clone(), weight: if l.enter || l.who.starts_with("scene ") { 0.0 } else if l.what.starts_with("changes") { 0.12 } else { 0.05 } }).collect();
    let mut swaps: BTreeMap<String, (Vec<f64>, Vec<f64>)> = BTreeMap::new();
    for l in &lines {
        if l.what.starts_with("appears at once") {
            swaps.entry(l.who.clone()).or_default().0.push(l.from);
        } else if l.what.starts_with("is gone at once") {
            swaps.entry(l.who.clone()).or_default().1.push(l.from);
        }
    }
    let near = |all: &[f64], t: f64| all.iter().any(|x| (x - t).abs() < step * 2.5);
    lines.retain(|l| {
        let Some((came, went)) = swaps.get(&l.who) else { return true };
        !(l.what.starts_with("appears at once") && near(went, l.from) || l.what.starts_with("is gone at once") && near(came, l.from))
    });
    let enters = lines.iter().filter(|l| l.enter).count();
    let fades = lines.iter().filter(|l| l.enter && l.fade).count();
    let cuts = lines.iter().filter(|l| l.what.starts_with("appears at once")).count();
    lines.extend(quiet);
    for l in slow {
        busy[(l.from / step).round() as usize..=((l.to / step).round() as usize).min(count)].fill(true);
        lines.push(l);
    }
    lines.sort_by(|a, b| a.sig.cmp(&b.sig).then(a.from.total_cmp(&b.from)));
    let mut packed: Vec<Line> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        let mut to = lines[i].to;
        while !lines[i].sig.is_empty() && j < lines.len() && lines[j].sig == lines[i].sig && lines[j].from <= to + 0.5 {
            to = to.max(lines[j].to);
            j += 1;
        }
        if j - i >= 3 {
            let (base, what) = lines[i].sig.split_once('|').unwrap_or(("", ""));
            packed.push(Line { from: lines[i].from, rest: to, to, who: format!("{base} › {} parts", j - i), what: what.replacen("move", "move", 1), fade: false, enter: false, sig: String::new() });
        } else {
            for l in &lines[i..j] {
                packed.push(Line { from: l.from, rest: l.rest, to: l.to, who: l.who.clone(), what: l.what.clone(), fade: l.fade, enter: l.enter, sig: String::new() });
            }
        }
        i = j;
    }
    let mut lines = packed;
    lines.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)));
    let mut out = String::new();
    for s in film.scenes.iter().filter(|s| !s.story.is_empty()) {
        out += &format!("The story of scene {} ({}), with the times the engine worked out. To change one, add \"for 0.8s\" to its line, put \"wait 0.5s\" before it, or start it with \"at 2.4s: \" (seconds in the scene; the times here are seconds in the film):\n", film.scenes.iter().position(|x| std::ptr::eq(x, s)).unwrap_or(0) + 1, s.id);
        for l in &s.story {
            out += &format!("{}  {}  →  {}\n", span(s.start + l.from, s.start + l.to), l.line, l.did);
        }
        out += "What moves:\n";
    }
    let mut i = 0;
    let mut shown = 0;
    while i < lines.len() {
        let l = &lines[i];
        let stem = |w: &str| w.split(" \"").next().unwrap_or(w).to_string();
        let same = lines[i..].iter().take_while(|x| (x.from - l.from).abs() < step * 1.5 && (x.to - l.to).abs() < step * 2.5 && x.what.split(' ').take(2).eq(l.what.split(' ').take(2)) && stem(&x.who) == stem(&l.who)).count();
        if shown < 90 {
            let who = if same > 1 { format!("{} (and {} more like it)", l.who, same - 1) } else { l.who.clone() };
            out += &format!("{}  {who}  {}\n", if l.to - l.from < step / 2.0 { format!("{:5.2}s      ", l.from) } else { span(l.from, l.to) }, l.what);
            shown += 1;
        }
        i += same.max(1);
    }
    if shown == 90 && lines.len() > 90 {
        out += "… more movements follow, the list stops at 90 lines\n";
    }
    let drifts = |(a, b): &(f64, f64)| film.scenes.iter().any(|s| {
        let (a, b) = (a.max(s.start) + 0.05, b.min(s.start + film.reads(s)) - 0.05);
        let eye = |t: f64| crate::draw::lens(s, t - s.start, (film.w as f64, film.h as f64)).unwrap_or((1.0, vello_cpu::kurbo::Point::new(film.w as f64 / 2.0, film.h as f64 / 2.0)));
        b - a > 0.5 && { let (x, y) = (eye(a), eye(b)); (x.0 - y.0).abs() > 0.002 || (x.1 - y.1).hypot() > 1.0 }
    });
    if let Some(seen) = look {
        let mut rest: Vec<(f64, f64)> = vec![];
        for k in (0..count).filter(|k| !busy[*k]) {
            let (a, b) = (k as f64 * step, ((k + 1) as f64 * step).min(film.end()));
            match rest.last_mut() {
                Some(r) if (r.1 - a).abs() < step * 0.5 => r.1 = b,
                _ => rest.push((a, b)),
            }
        }
        rest.retain(|r| !drifts(r));
        for (a, b) in crate::alive::stirs(film, &rest, seen) {
            (0..count).filter(|k| (*k as f64 + 0.5) * step > a && (*k as f64 + 0.5) * step < b).for_each(|k| busy[k] = true);
        }
    }
    let mut still: Vec<(f64, f64)> = vec![];
    let mut k = 0;
    while k < count {
        if busy[k] {
            k += 1;
            continue;
        }
        let from = k;
        while k < count && !busy[k] {
            k += 1;
        }
        if (k - from) as f64 * step >= 1.0 {
            still.push((from as f64 * step, (k as f64 * step).min(film.end())));
        }
    }
    let moving = busy.iter().take(count).filter(|b| **b).count() as f64 / count.max(1) as f64;
    out += &format!("\nSomething moves during {:.0}% of the film. {enters} things enter: {fades} only fade in, {cuts} appear with no movement.\n", moving * 100.0);
    if still.is_empty() {
        out += "No stretch of a second or more without movement.\n";
    } else {
        let (slow, still): (Vec<_>, Vec<_>) = still.into_iter().partition(drifts);
        let list = |all: &[(f64, f64)]| all.iter().map(|s| format!("{:.1}–{:.1} s", s.0, s.1)).collect::<Vec<_>>().join(", ");
        if !still.is_empty() {
            out += &format!("Nothing moves: {}.\n", list(&still));
        }
        if !slow.is_empty() {
            out += &format!("Only the slow camera moves: {}.\n", list(&slow));
        }
    }
    if enters >= 3 && (fades + cuts) * 2 > enters {
        out += "More than half of the entrances are fades or cuts. Give the main things a movement: motion=\"fall\", \"stamp\", \"settle\", \"gather\", or animation: rise, pop, from-left.\n";
    }
    if !words {
        return (String::new(), events);
    }
    (out + &crate::ramp::tell(film) + &crate::bounce::tell(film) + &stage(film, &props, &said, step) + &crate::lens::tell(film) + &crate::travel::tell(film) + &crate::physics::tell(film), events)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn searched(film: &Film, (scene, node, key): Key) -> String {
        let nodes = &film.scenes[scene].nodes;
        let mut out: Vec<&str> = nodes[node].parents.iter().map(|p| nodes[*p].label.as_str()).collect();
        out.push(&nodes[node].label);
        if let Kind::Drawing(d) = &nodes[node].kind {
            let piece = if key < 0 { d.pieces.get((-key - 1) as usize) } else { d.walk().find(|p| p.groups.last() == Some(&(key as usize))) };
            out.extend(piece.iter().flat_map(|p| p.groups.iter()).map(|g| d.groups[*g].name.as_str()));
        }
        format!(" {} ", out.join(" "))
    }

    #[test]
    fn ten_times_the_shapes_are_ten_times_the_pieces_to_walk() {
        let walked = |n: usize| {
            let shapes: String = (0..n).map(|i| format!("<g id=\"g{i}\" style=\"opacity: 0.9\"><circle cx=\"{}\" cy=\"{}\" r=\"5\"/></g>", i * 37 % 1000, i * 61 % 1000)).collect();
            let film = format!("<film width=\"1000\" height=\"1000\" fps=\"10\"><scene duration=\"1s\"><svg viewBox=\"0 0 1000 1000\" style=\"position: absolute; inset: 0px\">{shapes}</svg></scene></film>");
            let film = crate::film::read(&film, std::path::Path::new("film.html")).unwrap_or_else(|m| panic!("{m}")).0;
            let node = film.scenes[0].nodes.iter().position(|n| matches!(n.kind, Kind::Drawing(_))).unwrap();
            let mut known = Known::new();
            crate::vector::WALKED.set(0);
            for g in 0..n {
                let told = path(&film, &mut known, (0, node, g as i64));
                assert!(told.contains(&format!("#g{g} ")), "{told}");
            }
            crate::vector::WALKED.get()
        };
        let (few, many) = (walked(300), walked(3000));
        assert!(few >= 300, "only {few} pieces walked for 300 shapes");
        assert!(many <= few * 12, "{few} pieces walked for 300 shapes, {many} for 3000");
    }

    #[test]
    fn every_film_of_the_repository_keeps_the_paths_of_its_shapes() {
        let mut look: Vec<std::path::PathBuf> = ["examples", "templates", "docs", "tests"].iter().map(|d| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).collect();
        let mut shapes = 0;
        while let Some(at) = look.pop() {
            if at.is_dir() {
                look.extend(std::fs::read_dir(&at).unwrap().flatten().map(|f| f.path()));
                continue;
            }
            let Some(text) = at.extension().filter(|e| *e == "html").and_then(|_| std::fs::read_to_string(&at).ok()).filter(|t| t.contains("<film")) else { continue };
            let Ok((film, _)) = crate::film::read(&text, &at) else { continue };
            let mut known = Known::new();
            for (i, s) in film.scenes.iter().enumerate() {
                for (j, n) in s.nodes.iter().enumerate() {
                    let Kind::Drawing(d) = &n.kind else { continue };
                    for key in -(d.pieces.len() as i64)..d.groups.len() as i64 {
                        assert_eq!(path(&film, &mut known, (i, j, key)), searched(&film, (i, j, key)), "{}", at.display());
                        shapes += 1;
                    }
                }
            }
        }
        assert!(shapes > 100, "only {shapes} shapes");
    }
}
