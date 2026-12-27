use crate::{
    draw::{Canvas, Fact, Op, Paint, Shape2, Shot},
    face::Face,
    film::{Film, Kind, Problem},
    over::{bounds, holds, owners, sized},
};
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};
use vello_cpu::{
    Pixmap,
    kurbo::{Affine, Point, Rect, Shape},
    peniko::{BlendMode, Mix},
};

type Id = (usize, usize);

const STEP: f64 = 0.5;
const SMALL: f64 = 0.06;
const LEAST: f64 = 0.15;
const CORE: f64 = 0.6;
const MIDDLE: f64 = 0.12;
const THICK: u8 = 153;
const SEEN: f64 = 0.6;
const FAINT: f32 = 0.3;
const GRID: usize = 64;

struct Look {
    id: Id,
    op: usize,
    source: u64,
    at: usize,
    place: Affine,
    seen: Rect,
}

struct Hit {
    t: f64,
    id: Id,
    share: f64,
    who: Vec<(usize, f64)>,
    faces: Vec<Rect>,
    facts: Vec<Fact>,
}

pub fn has(film: &Film) -> bool {
    film.scenes.iter().flat_map(|s| &s.nodes).any(real)
}

fn real(n: &crate::film::Node) -> bool {
    match &n.kind {
        Kind::Image(..) => true,
        Kind::Clip(c) => c.shot.is_some(),
        _ => false,
    }
}

fn odd(op: &Op) -> bool {
    match op {
        Op::Tilt(_) | Op::Mix(_) | Op::Fx(..) => true,
        Op::Blend(b, ..) => *b != BlendMode::default() && b.mix != Mix::Normal,
        _ => false,
    }
}

fn tells(mode: Mix, paint: &Paint) -> bool {
    let Paint::Solid(c) = paint else { return false };
    let [r, g, b, _] = c.components;
    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
    match mode {
        Mix::Normal => true,
        Mix::Screen | Mix::Lighten | Mix::ColorDodge | Mix::Difference | Mix::Exclusion => high > 0.4,
        Mix::Multiply | Mix::Darken | Mix::ColorBurn => low < 0.6,
        Mix::HardLight => high > 0.8 || low < 0.2,
        _ => false,
    }
}

fn wraps(op: &Op) -> bool {
    !matches!(op, Op::Draw(..) | Op::Frost(..) | Op::Pop)
}

fn looks(film: &Film, s: &Shot) -> Vec<Look> {
    let full = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let mut open: Vec<(bool, Option<Rect>, f32)> = vec![];
    let mut out = vec![];
    let owners = owners(film, s);
    for (op, o) in s.ops.iter().enumerate() {
        match o {
            Op::Pop => {
                open.pop();
            }
            Op::Draw(shape, _, m, a) if *a * open.iter().map(|o| o.2).product::<f32>() >= FAINT => {
                let (source, at, path, inner) = match shape {
                    Shape2::Image(_, tag, p, k) => (*tag, 0, p, k),
                    Shape2::Clip(_, tag, i, p, k) => (*tag, *i, p, k),
                    _ => continue,
                };
                let Some(id) = owners[op].map(|o| (o.0, o.1)).filter(|o| real(&film.scenes[o.0].nodes[o.1])) else { continue };
                if open.iter().any(|o| o.0) {
                    continue;
                }
                let seen = open.iter().filter_map(|o| o.1).fold(m.transform_rect_bbox(path.bounding_box()).intersect(full), |a, b| a.intersect(b));
                if seen.width() > 8.0 && seen.height() > 8.0 {
                    out.push(Look { id, op, source, at, place: *m * *inner, seen });
                }
            }
            o if wraps(o) => open.push((odd(o), if let Op::Clip(p, m) = o { Some(m.transform_rect_bbox(p.bounding_box())) } else { None }, if let Op::Layer(a) = o { *a } else { 1.0 })),
            _ => {}
        }
    }
    out
}

fn above(film: &Film, s: &Shot, l: &Look) -> Option<Vec<(usize, usize)>> {
    let nodes = &film.scenes[l.id.0].nodes;
    let spots = |r: Rect| {
        let r = Rect::from_center_size(r.center(), (r.width() * 0.84, r.height() * 0.84));
        [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1), (r.center().x, r.center().y)].map(Point::from)
    };
    let owners = owners(film, s);
    let mut open: Vec<(bool, Option<Mix>)> = vec![];
    let mut out = vec![];
    for (i, op) in s.ops.iter().enumerate() {
        match op {
            Op::Pop => {
                open.pop();
            }
            Op::Mix(mode) => open.push((false, Some(*mode))),
            o if wraps(o) => open.push((odd(o), None)),
            _ => {}
        }
        let (Op::Draw(shape, paint, m, a), Some(o)) = (op, owners[i]) else { continue };
        let mut modes = open.iter().filter_map(|o| o.1).peekable();
        if open.iter().any(|o| o.0) || modes.peek().is_some() && !(matches!(shape, Shape2::Glyphs(_)) && modes.all(|mode| tells(mode, paint))) {
            continue;
        }
        if i <= l.op || *a < 0.3 || o.0 != l.id.0 || o.1 == l.id.1 || nodes[l.id.1].parents.contains(&o.1) || bounds(shape, m).intersect(l.seen).area() <= 0.0 {
            continue;
        }
        if spots(l.seen).iter().all(|p| holds(op, *p)) && !matches!(shape, Shape2::Glyphs(_)) {
            let thick = match (shape, paint) {
                (Shape2::Image(..) | Shape2::Clip(..), _) => *a > 0.9,
                (_, Paint::Solid(c)) => c.components[3] * a > 0.9,
                _ => false,
            };
            if thick {
                return None;
            }
            continue;
        }
        let n = &nodes[o.1];
        let wanted = |k: usize| nodes[k].face || nodes[k].quiet;
        if wanted(o.1) || n.parents.iter().any(|p| wanted(*p)) {
            continue;
        }
        out.push((i, o.1));
    }
    Some(out)
}

fn only(s: &Shot, keep: &BTreeSet<usize>, k: f64) -> Vec<Op> {
    let mut out: Vec<Op> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut dead = 0usize;
    for (i, op) in s.ops.iter().enumerate() {
        if dead > 0 {
            dead = if wraps(op) { dead + 1 } else if matches!(op, Op::Pop) { dead - 1 } else { dead };
            continue;
        }
        match op {
            o if odd(o) => dead = 1,
            Op::Pop => {
                let Some(from) = open.pop() else { continue };
                if out.len() == from + 1 {
                    out.pop();
                } else {
                    out.push(Op::Pop);
                }
            }
            Op::Frost(..) => {}
            Op::Draw(..) => if keep.contains(&i) { out.push(sized(op, k)) },
            _ => {
                open.push(out.len());
                out.push(sized(op, k));
            }
        }
    }
    out
}

fn covered(s: &Shot, front: &[(usize, usize)], face: Rect) -> Option<(f64, Vec<(usize, f64)>)> {
    let near: Vec<(usize, usize)> = front.iter().copied().filter(|(i, _)| matches!(&s.ops[*i], Op::Draw(shape, _, m, _) if bounds(shape, m).intersect(face).area() > 0.0)).collect();
    if near.is_empty() {
        return None;
    }
    let k = GRID as f64 / face.width().max(face.height());
    let view = Affine::scale(k).transform_rect_bbox(face);
    let mut c = Canvas::window(GRID as u16, GRID as u16);
    c.aim(view);
    let px = c.draw(&only(s, &near.iter().map(|n| n.0).collect(), k), true).to_vec();
    let wide = c.wide();
    let words: Vec<usize> = near.iter().filter(|(i, n)| matches!(&s.ops[*i], Op::Draw(Shape2::Glyphs(_), ..)) && s.facts.iter().any(|f| f.node == *n && f.opacity > 0.5)).map(|n| n.0).collect();
    let (mut all, mut lost) = (0.0, 0.0);
    let mut core = (0.0, 0.0);
    let mut votes: BTreeMap<usize, f64> = BTreeMap::new();
    for y in (0..view.height() as usize).step_by(2) {
        for x in (0..view.width() as usize).step_by(2) {
            let (u, v) = ((x as f64 + 0.5) / view.width() * 2.0 - 1.0, (y as f64 + 0.5) / view.height() * 2.0 - 1.0);
            if u * u + v * v > 1.0 {
                continue;
            }
            all += 1.0;
            let mid = f64::from(u * u + v * v <= CORE * CORE);
            core.0 += mid;
            let p = Point::new(face.x0 + (x as f64 + 0.5) / k, face.y0 + (y as f64 + 0.5) / k);
            let word = words.iter().rev().find(|i| holds(&s.ops[**i], p));
            if word.is_none() && px[(y * wide + x) * 4 + 3] < THICK {
                continue;
            }
            lost += 1.0;
            core.1 += mid;
            let top = near.iter().rev().find(|(i, _)| holds(&s.ops[*i], p)).or(near.last());
            if let Some((_, n)) = top {
                *votes.entry(*n).or_default() += 1.0;
            }
        }
    }
    let mut votes: Vec<(usize, f64)> = votes.into_iter().collect();
    votes.sort_by(|a, b| b.1.total_cmp(&a.1));
    (core.0 > 0.0 && (lost / all >= LEAST || core.1 / core.0 >= MIDDLE)).then_some((lost / all, votes))
}

fn on_film(film: &Film, l: &Look, size: (f64, f64), f: &Face) -> Option<Rect> {
    let r = l.place.transform_rect_bbox(Rect::new(f.x * size.0, f.y * size.1, (f.x + f.w) * size.0, (f.y + f.h) * size.1));
    let big = r.width().min(r.height()) >= film.w.min(film.h) as f64 * SMALL;
    (big && r.intersect(l.seen).area() >= r.area() * SEEN).then_some(r)
}

struct Source<'a> {
    size: (f64, f64),
    get: Box<dyn Fn() -> Arc<Pixmap> + Send + Sync + 'a>,
}

fn source<'a>(s: &'a Shot, op: usize) -> Option<Source<'a>> {
    match &s.ops[op] {
        Op::Draw(Shape2::Image(p, ..), ..) => Some(Source { size: (p.width() as f64, p.height() as f64), get: Box::new(|| p.get()) }),
        Op::Draw(Shape2::Clip(d, tag, i, ..), ..) => Some(Source { size: (0.0, 0.0), get: Box::new(|| crate::clip::frame(d, *tag, *i)) }),
        _ => None,
    }
}

fn size(film: &Film, l: &Look, s: &Source) -> (f64, f64) {
    match &film.scenes[l.id.0].nodes[l.id.1].kind {
        Kind::Clip(c) => (c.size.0 as f64, c.size.1 as f64),
        _ => s.size,
    }
}

type Got = BTreeMap<(u64, usize), Vec<Face>>;

fn found(all: &[(&Shot, &Look)]) -> Got {
    let mut wanted: BTreeMap<u64, BTreeMap<usize, (&Shot, usize)>> = BTreeMap::new();
    all.iter().for_each(|(s, l)| {
        wanted.entry(l.source).or_default().entry(l.at).or_insert((s, l.op));
    });
    wanted.into_iter().flat_map(|(tag, list)| {
        let jobs = list.into_iter().filter_map(|(at, (s, op))| Some((at, source(s, op)?.get))).collect();
        crate::face::kept(tag, jobs).into_iter().map(move |(at, f)| ((tag, at), f))
    }).collect()
}

pub fn line(who: &str, r: Rect) -> String {
    format!("face in {who}  x {:.0} y {:.0}, {:.0}×{:.0}", r.x0, r.y0, r.width(), r.height())
}

pub fn seen(film: &Film, s: &Shot) -> Vec<(String, Rect)> {
    if !has(film) {
        return vec![];
    }
    let all = looks(film, s);
    let got = found(&all.iter().map(|l| (s, l)).collect::<Vec<_>>());
    all.iter().flat_map(|l| {
        let size = source(s, l.op).map_or((1.0, 1.0), |x| size(film, l, &x));
        got.get(&(l.source, l.at)).into_iter().flatten().filter_map(move |f| Some((film.scenes[l.id.0].nodes[l.id.1].label.clone(), on_film(film, l, size, f)?)))
    }).collect()
}

fn hits(film: &Film) -> Vec<Hit> {
    let times: Vec<f64> = (0..(film.end() / STEP) as usize).map(|k| (k as f64 + 0.5) * STEP).filter(|t| {
        film.scenes.iter().rfind(|s| *t >= s.start - 1e-9).is_some_and(|s| *t >= s.start + s.over && s.nodes.iter().any(real))
    }).collect();
    let all: Vec<(f64, Shot, Vec<Look>)> = times.par_iter().filter_map(|t| {
        let s = crate::draw::shot(film, *t);
        let list: Vec<Look> = looks(film, &s).into_iter().filter(|l| above(film, &s, l).is_some_and(|a| !a.is_empty())).collect();
        (!list.is_empty()).then_some((*t, s, list))
    }).collect();
    let got = found(&all.iter().flat_map(|(_, s, l)| l.iter().map(move |l| (s, l))).collect::<Vec<_>>());
    all.par_iter().flat_map_iter(|(t, s, list)| {
        list.iter().filter_map(|l| {
            let size = size(film, l, &source(s, l.op)?);
            let faces: Vec<Rect> = got.get(&(l.source, l.at))?.iter().filter_map(|f| on_film(film, l, size, f)).collect();
            let front = above(film, s, l)?;
            let (share, who) = faces.iter().filter_map(|f| covered(s, &front, *f)).max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some(Hit { t: *t, id: l.id, share, who, faces, facts: s.facts.clone() })
        }).collect::<Vec<_>>()
    }).collect()
}

fn ink(f: &Fact) -> Rect {
    f.ink.iter().chain(&f.drawn).copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect)
}

fn free(film: &Film, run: &[&Hit], who: usize) -> Option<Rect> {
    let (w, h) = (film.w as f64, film.h as f64);
    let nodes = &film.scenes[run[0].id.0].nodes;
    let kin = |n: usize| n == who || nodes[who].parents.contains(&n) || nodes[n].parents.contains(&who);
    let clip = run[0].id.1;
    let mut wall: Vec<Rect> = vec![];
    let mut heads: Vec<Rect> = vec![];
    let mut own: Option<Rect> = None;
    for x in run {
        heads.extend(&x.faces);
        for f in x.facts.iter().filter(|f| f.scene == x.id.0 && f.opacity > 0.05) {
            if f.node == who {
                let r = ink(f);
                own = Some(own.map_or(r, |o| Rect::from_origin_size(o.origin(), (o.width().max(r.width()), o.height().max(r.height())))));
            }
            let n = &nodes[f.node];
            let shows = f.solid || !f.ink.is_empty() || !f.drawn.is_empty() || !matches!(n.kind, Kind::Box | Kind::Text(_));
            let r = ink(f);
            if !shows || kin(f.node) || f.node == clip || nodes[clip].parents.contains(&f.node) || r.width() * r.height() > w * h * 0.7 {
                continue;
            }
            wall.push(r.inflate(w * 0.012, w * 0.012));
        }
    }
    let own = own?;
    let room = crate::zones::talk(w, h, &film.posts).unwrap_or(Rect::new(w * 0.05, h * 0.05, w * 0.95, h * 0.95));
    let (a, b) = (own.width() + w * 0.01, own.height() + w * 0.01);
    let around = |by: f64| -> Vec<Rect> { heads.iter().map(|f| Rect::new(f.x0 - f.width() * by, f.y0 - f.height() * (by + 0.3), f.x1 + f.width() * by, f.y1 + f.height() * by)).collect() };
    let mut best: Option<(f64, Rect)> = None;
    for heads in [around(0.7), around(0.15)] {
        if best.is_some() {
            break;
        }
        for (i, j) in (0..=60).flat_map(|i| (0..=60).map(move |j| (i, j))) {
            let (x, y) = (room.x0 + (room.width() - a) * j as f64 / 60.0, room.y0 + (room.height() - b) * i as f64 / 60.0);
            let r = Rect::new(x, y, x + a, y + b);
            if a > room.width() || b > room.height() || wall.iter().chain(&heads).any(|o| o.x0 < r.x1 && o.x1 > r.x0 && o.y0 < r.y1 && o.y1 > r.y0) {
                continue;
            }
            let far = (r.center() - own.center()).hypot();
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, r));
            }
        }
    }
    best.map(|b| b.1)
}

fn name(film: &Film, scene: usize, n: usize) -> (usize, String) {
    let nodes = &film.scenes[scene].nodes;
    match nodes[n].parents.iter().copied().chain([n]).find(|p| nodes[*p].label == ".pf-caps") {
        Some(p) => (p, "a caption".into()),
        None => (n, nodes[n].label.clone()),
    }
}

pub fn problems(film: &Film, file: &Path) -> Vec<Problem> {
    if !has(film) {
        return vec![];
    }
    let all = crate::memo::beside(file.parent().unwrap_or(Path::new("")), || hits(film));
    let mut runs: Vec<Vec<&Hit>> = vec![];
    for h in &all {
        match runs.iter_mut().find(|r| r[0].id == h.id && h.t - r[r.len() - 1].t < STEP * 1.5) {
            Some(r) => r.push(h),
            None => runs.push(vec![h]),
        }
    }
    runs.into_iter().filter(|r| r.len() > 1).map(|r| {
        let scene = &film.scenes[r[0].id.0];
        let mut votes: BTreeMap<(usize, String), f64> = BTreeMap::new();
        for (n, v) in r.iter().flat_map(|h| &h.who) {
            *votes.entry(name(film, r[0].id.0, *n)).or_default() += v;
        }
        let mut votes: Vec<((usize, String), f64)> = votes.into_iter().collect();
        votes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (who, said) = votes[0].0.clone();
        let also = votes.get(1).filter(|v| v.1 > votes[0].1 * 0.3).map_or(String::new(), |v| format!(" and {}", v.0.1));
        let most = r.iter().map(|h| h.share).fold(0.0, f64::max);
        let (from, to) = (r[0].t - STEP / 2.0, r[r.len() - 1].t + STEP / 2.0);
        let place = free(film, &r, who).map_or("Nothing of its size is free beside the face: make it smaller, or show it before or after".to_string(), |b| {
            let part = ["upper", "middle", "lower"][((b.center().y / film.h as f64 * 3.0) as usize).min(2)];
            format!("Free in that time, large enough for it: x {:.0} to {:.0}, y {:.0} to {:.0}, in the {part} third", b.x0, b.x1, b.y0, b.y1)
        });
        let text = format!("{said}{also} {} up to {:.0}% of a face in {} from {from:.1} to {to:.1} s. {place}. If the cover is wanted, write over=\"face\" on {}", if also.is_empty() { "covers" } else { "cover" }, most * 100.0, scene.nodes[r[0].id.1].label, if also.is_empty() { "it" } else { "both" });
        Problem { error: false, code: "face-covered", text, place: scene.id.clone(), time: Some((from, to)) }
    }).collect()
}
