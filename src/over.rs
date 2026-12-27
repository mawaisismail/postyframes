use crate::{
    draw::{Canvas, Op, Paint, Shape2, Shot},
    film::{Film, Kind},
    vector::Ink,
};
use std::{borrow::Cow, collections::BTreeMap};
use vello_cpu::kurbo::{Affine, BezPath, Point, Rect, Shape, Stroke, StrokeOpts};

pub type Word = (usize, usize, Option<usize>);

#[derive(Clone, Debug)]
pub struct Sample {
    pub t: f64,
    pub word: Word,
    pub lost: f64,
    pub blind: bool,
    pub front: f64,
    pub hidden: f64,
    pub line: f64,
    pub by: Vec<(Word, String, f64)>,
}

fn luminance(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn ratio(x: f64, y: f64) -> f64 {
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

fn far(a: &[u8], b: &[u8]) -> f64 {
    static TABLE: std::sync::LazyLock<[[f64; 256]; 3]> = std::sync::LazyLock::new(|| [0, 1, 2].map(|k| std::array::from_fn(|v| luminance([0, 1, 2].map(|i| if i == k { v as f64 / 255.0 } else { 0.0 })))));
    let c = |p: &[u8]| TABLE[0][p[0] as usize] + TABLE[1][p[1] as usize] + TABLE[2][p[2] as usize];
    ratio(c(a), c(b))
}

pub fn bounds(s: &Shape2, m: &Affine) -> Rect {
    let r = match s {
        Shape2::Path(p) | Shape2::Even(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _) => p.bounding_box(),
        Shape2::Shadow(r, _, b, _) => r.abs().inflate(*b as f64 * 1.5, *b as f64 * 1.5),
        Shape2::Line(p, w, _) => p.bounding_box().inflate(*w, *w),
        Shape2::Pen(p, s) => p.bounding_box().inflate(s.width, s.width),
        Shape2::Glyphs(g) => g.ink,
    };
    m.transform_rect_bbox(r)
}

fn meets(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0
}

fn wraps(op: &Op) -> bool {
    !matches!(op, Op::Draw(..) | Op::Frost(..) | Op::Pop)
}

struct Near<'a> {
    ops: Vec<(usize, Cow<'a, Op>)>,
    unsure: bool,
}

fn near<'a>(ops: &'a [Op], sizes: &[Rect], own: &std::ops::Range<usize>, r: Rect) -> Near<'a> {
    let mut out: Vec<(usize, Cow<'a, Op>)> = vec![];
    let mut open: Vec<(usize, bool, Option<Rect>)> = vec![];
    let mut dead = 0usize;
    let mut unsure = false;
    for (i, op) in ops.iter().enumerate() {
        if dead > 0 {
            unsure |= matches!(op, Op::Draw(_, _, _, a) if *a > 0.004 && meets(sizes[i].inflate(20.0, 20.0), r));
            dead = if wraps(op) { dead + 1 } else if matches!(op, Op::Pop) { dead - 1 } else { dead };
            continue;
        }
        match op {
            Op::Pop => {
                let Some((from, ..)) = open.pop() else { continue };
                if out.len() == from + 1 {
                    out.pop();
                } else {
                    out.push((i, Cow::Owned(Op::Pop)));
                }
            }
            Op::Tilt(_) | Op::Blur(..) => dead = 1,
            Op::Frost(..) => {}
            Op::Draw(s, _, _, a) => {
                let b = open.iter().rev().fold(sizes[i], |b, w| w.2.map_or(if w.1 { b.inflate(40.0, 40.0) } else { b }, |c| b.intersect(c)));
                let world = matches!(s, Shape2::Clip(..));
                if *a > 0.004 && !world && b.width() > 0.0 && b.height() > 0.0 && (own.contains(&i) || meets(b, r)) {
                    out.push((i, Cow::Borrowed(op)));
                }
            }
            _ => {
                open.push((out.len(), matches!(op, Op::Glow(..)), if let Op::Clip(p, m) = op { Some(m.transform_rect_bbox(p.bounding_box())) } else { None }));
                out.push((i, if matches!(op, Op::Mix(_) | Op::Fx(..)) { Cow::Owned(Op::Layer(1.0)) } else { Cow::Borrowed(op) }));
            }
        }
    }
    Near { ops: out, unsure }
}

pub fn holds(op: &Op, p: Point) -> bool {
    let Op::Draw(s, paint, m, a) = op else { return false };
    let clear = match paint {
        Paint::Solid(c) => c.components[3] * a,
        Paint::Shade(..) | Paint::Tiles(_) => *a,
    };
    if clear < 0.12 || m.determinant().abs() < 1e-9 {
        return false;
    }
    let q = m.inverse() * p;
    let line = |p: &BezPath, s: &Stroke| p.bounding_box().inflate(s.width, s.width).contains(q) && vello_cpu::kurbo::stroke(p.iter(), s, &StrokeOpts::default(), 0.3).contains(q);
    match s {
        Shape2::Path(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _) => p.bounding_box().contains(q) && p.contains(q),
        Shape2::Even(p) => p.bounding_box().contains(q) && p.winding(q) % 2 != 0,
        Shape2::Shadow(r, _, _, _) => r.contains(q),
        Shape2::Line(p, w, _) => line(p, &Stroke::new(*w)),
        Shape2::Pen(p, s) => line(p, s),
        Shape2::Glyphs(g) => g.ink.contains(q),
    }
}

fn tint(op: &Op) -> Option<[f64; 3]> {
    match op {
        Op::Draw(_, Paint::Solid(c), _, a) if c.components[3] * a > 0.96 => Some([0, 1, 2].map(|i| c.components[i] as f64)),
        _ => None,
    }
}

fn risky(ops: &[(usize, Cow<Op>)], sizes: &[Rect], own: &std::ops::Range<usize>, thing: &dyn Fn(usize) -> bool, ink: &[Rect]) -> bool {
    let mine: Vec<Option<[f64; 3]>> = ops.iter().filter(|x| own.contains(&x.0) && matches!(*x.1, Op::Draw(..))).map(|x| tint(&x.1)).collect();
    let mut open: Vec<bool> = vec![];
    for (k, (i, op)) in ops.iter().enumerate() {
        let op: &Op = op;
        match op {
            Op::Pop => {
                open.pop();
            }
            Op::Draw(s, ..) => {
                if own.contains(i) || !thing(k) {
                    continue;
                }
                let plain = !open.contains(&true);
                if *i < own.start && plain
                    && let Some(c) = tint(op)
                    && mine.iter().all(|w| w.is_some_and(|w| ratio(luminance(w), luminance(c)) > 2.4)) {
                    continue;
                }
                let b = sizes[*i];
                for r in ink.iter().filter(|r| meets(**r, b)) {
                    let gap = (r.height() / 7.0).max(3.0);
                    let near = b.intersect(*r);
                    if matches!(s, Shape2::Line(..) | Shape2::Pen(..) | Shape2::Glyphs(_)) || b.width() < gap * 3.0 || b.height() < gap * 3.0 {
                        return true;
                    }
                    let (nx, ny) = ((near.width() / gap).ceil() as usize + 1, (near.height() / gap).ceil() as usize + 1);
                    if (0..ny).any(|y| (0..nx).any(|x| holds(op, Point::new(near.x0 + near.width() * x as f64 / (nx - 1) as f64, near.y0 + near.height() * y as f64 / (ny - 1) as f64)))) {
                        return true;
                    }
                }
            }
            Op::Clip(..) => open.push(false),
            Op::Layer(o) => open.push(*o < 0.98),
            Op::Frost(..) => {}
            _ => open.push(true),
        }
    }
    false
}

pub type Owner = Option<(usize, usize, Option<usize>)>;

pub fn owners(film: &Film, s: &Shot) -> Vec<Owner> {
    let mut out: Vec<Owner> = vec![None; s.ops.len()];
    for f in &s.facts {
        if let Some(own) = out.get_mut(f.ops.0..f.ops.2.min(s.ops.len())) {
            own.fill(Some((f.scene, f.node, None)));
        }
    }
    for (a, b, piece) in s.pieces.iter().rev() {
        for o in out.get_mut(*a..(*b).min(s.ops.len())).into_iter().flatten() {
            if let Some(o) = o.as_mut().filter(|o| matches!(film.scenes[o.0].nodes[o.1].kind, Kind::Drawing(_))) {
                o.2 = Some(*piece);
            }
        }
    }
    out.iter_mut().zip(&s.ops).filter(|(_, op)| !matches!(op, Op::Draw(..))).for_each(|(o, _)| *o = None);
    out
}

fn called(film: &Film, (k, n, piece): (usize, usize, Option<usize>)) -> String {
    let node = &film.scenes[k].nodes[n];
    let (Some(p), Kind::Drawing(d)) = (piece, &node.kind) else { return node.label.clone() };
    d.ids.iter().find(|x| x.1 == p).map(|x| x.0.clone()).or_else(|| d.named.iter().filter(|x| x.1.contains(&p) && (x.1.len() < 3 || x.1.len() * 2 < d.pieces.len())).min_by_key(|x| x.1.len()).map(|x| x.0.clone())).unwrap_or_else(|| match (d.pieces[p].fill, d.pieces[p].stroke) {
        (Ink::Own(c), _) | (_, Ink::Own(c)) => format!("the {} shape in {}", crate::style::hex(c), node.label),
        _ => format!("a shape in {}", node.label),
    })
}

pub fn sized(op: &Op, k: f64) -> Op {
    let m = Affine::scale(k);
    match op {
        _ if k == 1.0 => op.clone(),
        Op::Draw(s, p, a, o) => Op::Draw(s.clone(), p.clone(), m * *a, *o),
        Op::Clip(p, a) => Op::Clip(p.clone(), m * *a),
        Op::Blend(b, o, p, a) => Op::Blend(*b, *o, p.clone(), m * *a),
        Op::Glow(g, c, a) => Op::Glow(*g, *c, m * *a),
        _ => op.clone(),
    }
}

fn ground(film: &Film, o: Word, op: &Op, full: Rect) -> bool {
    let nodes = &film.scenes[o.0].nodes;
    let (Kind::Drawing(d), Some(p)) = (&nodes[o.1].kind, o.2) else { return false };
    let p = &d.pieces[p];
    let stands = p.live.is_none() && p.pen.is_none() && p.level.is_none() && p.word.is_none()
        && nodes[o.1].moves.is_empty() && nodes[o.1].parents.iter().all(|n| nodes[*n].moves.is_empty())
        && p.groups.iter().map(|g| &d.groups[*g]).all(|g| g.moves.is_empty() && g.looks.is_empty() && g.clip.is_none() && g.cuts.is_empty() && g.twin.is_none() && g.live.as_ref().is_none_or(|l| l.only("opacity")));
    let r = full.inset(-1.0);
    stands && [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1), (r.center().x, r.center().y)].iter().all(|c| holds(op, Point::new(c.0, c.1)))
}

fn plate(film: &Film, word: Word, o: Word) -> bool {
    let (Kind::Drawing(d), Some(w), Some(p)) = (&film.scenes[o.0].nodes[o.1].kind, word.2, o.2) else { return false };
    (word.0, word.1) == (o.0, o.1) && d.pieces[p].live.is_none() && d.pieces[p].groups == d.pieces[w].groups
}

#[derive(Default)]
pub struct Eye {
    canvas: BTreeMap<(u16, u16), Canvas>,
    last: BTreeMap<Word, Kept>,
}

struct Kept {
    key: u64,
    sample: Sample,
}

impl Eye {
    pub fn look(&mut self, film: &Film, s: &Shot, t: f64) -> Vec<Sample> {
        look(film, &mut self.canvas, &mut self.last, s, t)
    }
}

fn look(film: &Film, canvas: &mut BTreeMap<(u16, u16), Canvas>, last: &mut BTreeMap<Word, Kept>, s: &Shot, t: f64) -> Vec<Sample> {
    let full = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let mut jobs: Vec<(Word, Vec<Rect>, std::ops::Range<usize>)> = vec![];
    for f in s.facts.iter().filter(|f| f.flat.is_none() && f.opacity > 0.5) {
        let n = &film.scenes[f.scene].nodes[f.node];
        if n.quiet {
            continue;
        }
        match &n.kind {
            Kind::Text(x) if x.words.chars().any(char::is_alphanumeric) && !f.ink.is_empty() => jobs.push(((f.scene, f.node, None), f.ink.clone(), f.ops.1..f.ops.2)),
            Kind::Drawing(d) => {
                let text = |k: usize| d.pieces[k].word.as_ref().map_or("", |x| x.0.as_str());
                let mut copies: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
                f.words.iter().filter(|w| w.3 > 0.0).for_each(|w| {
                    let e = copies.entry(text(w.0)).or_default();
                    *e = (e.0 + 1, w.0);
                });
                for w in f.words.iter().filter(|w| w.3 > 0.5 && copies.get(text(w.0)).is_some_and(|c| c.0 < 3 && c.1 == w.0) && d.pieces[w.0].word.as_ref().is_some_and(|x| x.0.contains('{') || x.0.chars().filter(|c| c.is_alphanumeric()).count() > 1)) {
                    if let Some(p) = s.pieces.iter().find(|p| p.2 == w.0 && p.0 >= f.ops.0 && p.1 <= f.ops.2) {
                        jobs.push(((f.scene, f.node, Some(w.0)), vec![w.1], p.0..p.1));
                    }
                }
            }
            _ => {}
        }
    }
    if jobs.is_empty() {
        return vec![];
    }
    let sizes: Vec<Rect> = s.ops.iter().map(|o| if let Op::Draw(s, _, m, _) = o { bounds(s, m) } else { Rect::ZERO }).collect();
    let owners = owners(film, s);
    let mut out = vec![];
    for (word, ink, own) in jobs {
        let Some(r) = ink.iter().copied().reduce(|a, b| a.union(b)).map(|r| r.inflate(2.0, 2.0).intersect(full)).filter(|r| r.width() > 4.0 && r.height() > 4.0) else { continue };
        let r = Rect::new(r.x0.floor(), r.y0.floor(), r.x1.ceil(), r.y1.ceil());
        let ups = &film.scenes[word.0].nodes[word.1].parents;
        let near = near(&s.ops, &sizes, &own, r);
        let whose: Vec<Owner> = near.ops.iter().map(|(i, _)| if own.contains(i) { None } else { owners[*i] }).collect();
        let thing = |k: usize| whose[k].filter(|o| !(near.ops[k].0 < own.start && ground(film, *o, &near.ops[k].1, full)) && o.1 != 0 && !(o.0 == word.0 && (ups.contains(&o.1) || word.2.is_none() && o.1 == word.1)) && !plate(film, word, *o) && !matches!(film.scenes[o.0].nodes[o.1].kind, Kind::Text(_)) && !matches!(*near.ops[k].1, Op::Draw(Shape2::Glyphs(_), ..)) && !(matches!(&film.scenes[o.0].nodes[o.1].kind, Kind::Drawing(d) if o.2.is_some_and(|p| d.pieces[p].word.is_some()))));
        let clean = Sample { t, word, lost: 0.0, blind: near.unsure, front: 0.0, hidden: 0.0, line: 0.0, by: vec![] };
        if near.unsure || !(0..near.ops.len()).any(|k| thing(k).is_some()) {
            out.push(clean);
            continue;
        }
        let mut key = near.ops.iter().fold(0u64, |h, (_, o)| h.rotate_left(9) ^ o.look(true).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        key ^= r.x0.to_bits().rotate_left(3) ^ r.y0.to_bits().rotate_left(17) ^ r.x1.to_bits().rotate_left(31);
        if let Some(k) = last.get(&word).filter(|k| k.key == key) {
            out.push(Sample { t, ..k.sample.clone() });
            continue;
        }
        if !risky(&near.ops, &sizes, &own, &|k| thing(k).is_some(), &ink) {
            last.insert(word, Kept { key, sample: clean.clone() });
            out.push(clean);
            continue;
        }
        let ops: Vec<Op> = near.ops.iter().map(|x| x.1.clone().into_owned()).collect();
        let mine = |k: usize| own.contains(&near.ops[k].0);
        let k = if r.area() > 50000.0 { 0.5 } else { 1.0 };
        let view = Rect::new(r.x0 * k, r.y0 * k, r.x1 * k, r.y1 * k);
        let part = |skip: Option<bool>| -> Vec<Op> { ops.iter().enumerate().filter(|(i, o)| skip != Some(mine(*i)) || !matches!(o, Op::Draw(..))).map(|(_, o)| sized(o, k)).collect() };
        let size = [view.width(), view.height()].map(|v| ((v / 64.0).ceil() * 64.0) as u16);
        if canvas.len() > 11 && !canvas.contains_key(&(size[0], size[1])) {
            canvas.pop_first();
        }
        let c = canvas.entry((size[0], size[1])).or_insert_with(|| Canvas::window(size[0], size[1]));
        c.aim(view);
        let mask = c.draw(&part(Some(false)), true).to_vec();
        let with = c.draw(&part(None), true).to_vec();
        let without = c.draw(&part(Some(true)), true).to_vec();
        let wide = c.wide();
        let mut gone: Vec<Point> = vec![];
        let mut all = 0.0;
        let step = ((view.area() / 20000.0).sqrt() as usize).max(1);
        for y in (0..view.height() as usize).step_by(step) {
            for x in (0..view.width() as usize).step_by(step) {
                let o = (y * wide + x) * 4;
                if mask[o + 3] < 128 {
                    continue;
                }
                let p = Point::new(r.x0 + (x as f64 + 0.5) / k, r.y0 + (y as f64 + 0.5) / k);
                all += 1.0;
                if without[o + 3] < 128 {
                    continue;
                }
                let v = far(&with[o..o + 3], &without[o..o + 3]);
                if v < 1.6 {
                    gone.push(p);
                }
            }
        }
        let mut sample = clean;
        if all > 0.0 && !gone.is_empty() {
            let lost = gone.len() as f64;
            let first = (0..near.ops.len()).find(|k| mine(*k)).unwrap_or(0);
            let every = gone.len().div_ceil(160);
            let mut votes: BTreeMap<(usize, usize, Option<usize>), (f64, f64)> = BTreeMap::new();
            let (mut n, mut ours, mut lines) = (0.0, 0.0, 0.0);
            for p in gone.iter().step_by(every) {
                n += 1.0;
                let top = (first..ops.len()).rev().find(|k| whose[*k].is_some() && holds(&ops[*k], *p)).map(|k| (k, true)).or_else(|| (0..first).rev().find(|k| whose[*k].is_some() && holds(&ops[*k], *p)).map(|k| (k, false)));
                if let Some((k, front)) = top.filter(|x| thing(x.0).is_some()) {
                    let e = votes.entry(whose[k].unwrap_or_default()).or_insert((0.0, 0.0));
                    e.0 += 1.0;
                    e.1 += f64::from(front);
                    ours += 1.0;
                    lines += f64::from(matches!(&ops[k], Op::Draw(Shape2::Line(..) | Shape2::Pen(..), ..)));
                }
            }
            let part = ours / n;
            sample.lost = lost / all * part;
            sample.hidden = lost / all;
            sample.front = votes.values().map(|v| v.1).sum::<f64>() / f64::max(ours, 1.0);
            sample.line = lines / f64::max(ours, 1.0);
            sample.by = votes.iter().map(|(o, v)| (*o, called(film, *o), v.0 / n)).collect();
            sample.by.sort_by(|a, b| b.2.total_cmp(&a.2));
        }
        last.insert(word, Kept { key, sample: sample.clone() });
        out.push(sample);
    }
    out
}

pub fn stride(film: &Film) -> usize {
    ((film.fps as f64 / 15.0).round() as usize).max(1)
}

pub struct Cover {
    pub place: String,
    pub time: (f64, f64),
    pub word: Word,
    pub thing: Word,
    pub words: Vec<Word>,
    pub joined: bool,
    pub text: String,
    pub error: bool,
}

struct Event {
    word: Word,
    from: f64,
    to: f64,
    most: f64,
    long: f64,
    front: bool,
    by: Vec<(Word, String, f64)>,
    life: (f64, f64),
    times: usize,
    joined: bool,
    lands: Option<bool>,
    under: bool,
}

const LEAST: f64 = 0.02;
const RESTS: f64 = 0.2;

fn guessed(film: &Film, w: Word) -> f64 {
    if said(film, w).contains(|c: char| c.is_ascii_digit() || c == '{') { 0.2 } else { 0.35 }
}

fn drawn(film: &Film, r: &[&Sample]) -> bool {
    let line = r.iter().map(|s| s.line).sum::<f64>() / r.len() as f64;
    line < 0.5 && makers(r).first().is_some_and(|b| matches!(film.scenes[b.0.0].nodes[b.0.1].kind, Kind::Drawing(_)))
}

fn lands(film: &Film, r: &[&Sample]) -> Option<bool> {
    let w = r[0].word;
    let nodes = &film.scenes[w.0].nodes;
    let by = makers(r);
    let thing = by.first().filter(|b| b.0.0 == w.0)?.0.1;
    let f = nodes[thing].parents.iter().chain([&thing]).rev().find_map(|p| nodes[*p].flight.as_ref()).filter(|f| !f.repeat)?;
    let home = nodes[w.1].parents.iter().rev().copied().find(|p| !nodes[*p].style.fills.is_empty()).unwrap_or(w.1);
    let end = f.line.last()?;
    let size = |r: Rect| r.width() * r.height();
    let near = |k: usize| nodes[k].rect.inflate(6.0, 6.0).contains(Point::new(end.1, end.2));
    let small = size(nodes[home].rect) < film.w as f64 * film.h as f64 * 0.15;
    (r[r.len() - 1].t >= f.at + f.time * 0.6 && (near(w.1) || small && near(home))).then_some(f.tip)
}

fn name_and_joined(film: &Film, r: &[&Sample]) -> bool {
    let w = r[0].word;
    let nodes = &film.scenes[w.0].nodes;
    let by = makers(r);
    w.2.is_none() && (nodes[w.1].called || nodes[w.1].parents.iter().any(|p| nodes[*p].called)) && !by.is_empty() && by.iter().all(|b| crate::carry::comes(film, b.0))
}

fn arrives(film: &Film, list: &[&Sample], r: &[&Sample], pace: f64, need: f64) -> bool {
    let last = r[r.len() - 1].t;
    let clear = list.iter().filter(|s| s.t > last).take_while(|s| s.lost < LEAST).count() as f64 * pace;
    last + pace <= list[0].t + 0.5 + 1e-6 && clear >= need && name_and_joined(film, r)
}

fn events(film: &Film, list: &[&Sample], pace: f64) -> Vec<Event> {
    let mut runs: Vec<Vec<&Sample>> = vec![];
    for s in list.iter().filter(|s| s.lost >= LEAST) {
        match runs.last_mut() {
            Some(r) if s.t - r[r.len() - 1].t < 0.3 => r.push(s),
            _ => runs.push(vec![s]),
        }
    }
    let (Some(first), Some(last)) = (list.first(), list.last()) else { return vec![] };
    let (born, gone) = (first.t, last.t);
    let need = needs(film, first.word);
    runs.into_iter().filter_map(|r| {
        let (a, b) = (r[0], r[r.len() - 1]);
        let most = r.iter().map(|s| s.lost).fold(0.0, f64::max);
        let front = r.iter().map(|s| s.front).sum::<f64>() > r.len() as f64 * 0.5;
        let long = r.len() as f64 * pace;
        let whole = r.len() as f64 > list.len() as f64 * 0.85;
        let enters = a.t < born + 0.1 && b.t < born + 0.2;
        let bared = front && a.t < born + 0.1 && a.lost > 0.85;
        let leaves = b.t > gone - 0.1 && (a.t > gone - 0.2 || b.lost > 0.5 && b.lost > a.lost);
        let struck = front && b.t > gone - 0.1 && long > 0.25 && b.lost > most * 0.8;
        let kept = r.iter().rposition(|s| s.hidden < 0.9).map_or(0, |k| k + 1);
        let read = list.iter().filter(|s| s.t < a.t && s.lost < LEAST).count() as f64 * pace;
        let swallowed = front && b.t > gone - 0.1 && kept < r.len() && read >= need;
        let little = most < 0.045 && (most < 0.03 || long < 0.4 || whole);
        let joined = name_and_joined(film, &r);
        let settles = joined && b.t > gone - 0.1 && long >= 0.5 && b.lost > most * 0.8 && !swallowed;
        let under = front && b.t > gone - 0.1 && long >= 0.5 && read < need && b.lost >= guessed(film, b.word) && b.lost > most * 0.8 && drawn(film, &r);
        let lands = lands(film, &r).filter(|_| front);
        let rests = b.lost;
        if lands.is_some() && (rests < RESTS || long < 0.1) {
            return None;
        }
        let struck = struck && lands.is_none();
        let leaves = leaves && lands.is_none();
        let swallowed = swallowed && lands.is_none();
        if gone - born < 0.3 || r.len() < 2 || little || !settles && !under && (enters || bared || leaves || struck) || swallowed || arrives(film, list, &r, pace, need) {
            return None;
        }
        Some(Event { word: list[0].word, from: a.t, to: b.t + pace, most, long, front, by: makers(&r), life: (born, gone + pace), times: 1, joined, lands, under })
    }).collect()
}

fn makers(r: &[&Sample]) -> Vec<(Word, String, f64)> {
    let mut by: BTreeMap<Word, (String, f64)> = BTreeMap::new();
    for (w, name, v) in r.iter().flat_map(|s| &s.by) {
        by.entry(*w).or_insert((name.clone(), 0.0)).1 += v;
    }
    let mut by: Vec<(Word, String, f64)> = by.into_iter().map(|x| (x.0, x.1.0, x.1.1)).collect();
    by.sort_by(|a, b| b.2.total_cmp(&a.2));
    by
}

fn said(film: &Film, w: Word) -> String {
    match (&film.scenes[w.0].nodes[w.1].kind, w.2) {
        (Kind::Drawing(d), Some(p)) => d.pieces[p].word.as_ref().map_or(String::new(), |x| x.0.clone()),
        (Kind::Text(x), _) => x.words.clone(),
        _ => String::new(),
    }
}

fn title(film: &Film, w: Word) -> String {
    let words = said(film, w);
    if words.contains('{') {
        return format!("a live number in {}", film.scenes[w.0].nodes[w.1].label);
    }
    if w.2.is_some() { format!("\"{words}\" in the drawing") } else { film.scenes[w.0].nodes[w.1].label.clone() }
}

pub fn needs(film: &Film, w: Word) -> f64 {
    let words = said(film, w);
    if crate::lang::foreign(&film.lang, &words) { crate::lang::time(&film.lang, &words) } else { 0.35 + words.split_whitespace().count() as f64 * 0.21 }
}

pub fn unread(film: &Film, all: &[Sample]) -> Option<String> {
    let mut by: BTreeMap<Word, (usize, usize)> = BTreeMap::new();
    all.iter().for_each(|s| {
        let e = by.entry(s.word).or_default();
        *e = (e.0 + usize::from(s.blind), e.1 + 1);
    });
    by.retain(|_, (n, of)| *n * 5 > *of * 2 && *n as f64 * stride(film) as f64 / film.fps as f64 >= 0.5);
    let mut names: Vec<String> = by.keys().map(|w| title(film, *w)).collect();
    names.dedup();
    let more = names.len().saturating_sub(3);
    names.truncate(3);
    (!names.is_empty()).then(|| format!("Not measured: whether a thing covers {}{}. They stand over a blurred or tilted picture, so look at the sheet", names.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }))
}

fn read(film: &Film, e: &Event) -> bool {
    spared(needs(film, e.word), e.life, e.from, e.long)
}

pub fn spared(need: f64, life: (f64, f64), from: f64, long: f64) -> bool {
    life.1 - life.0 - long > need && (from - life.0 >= need || long < need)
}

fn twin(film: &Film, all: &[Sample], e: &Event, pace: f64) -> bool {
    let words = said(film, e.word);
    let clear = all.iter().filter(|s| s.word != e.word && s.t >= e.from && s.t < e.to && s.lost < 0.2 && said(film, s.word) == words).count();
    clear as f64 * pace >= needs(film, e.word)
}

pub fn find(film: &Film, all: &[Sample]) -> Vec<Cover> {
    let pace = stride(film) as f64 / film.fps as f64;
    let mut seen: BTreeMap<Word, usize> = BTreeMap::new();
    all.iter().for_each(|s| *seen.entry(s.word).or_default() += 1);
    let mut same: BTreeMap<(usize, usize, String), Word> = BTreeMap::new();
    let mut by: BTreeMap<Word, Vec<&Sample>> = BTreeMap::new();
    for s in all {
        let brief = s.word.2.is_some() && seen[&s.word] < 2;
        let word = if brief { *same.entry((s.word.0, s.word.1, said(film, s.word))).or_insert(s.word) } else { s.word };
        by.entry(word).or_default().push(s);
    }
    let mut groups: Vec<Vec<Event>> = vec![];
    let mut every: Vec<Event> = by.values().flat_map(|l| events(film, l, pace)).collect();
    every.retain(|e| !e.under || !twin(film, all, e, pace));
    every.sort_by(|a, b| a.from.total_cmp(&b.from));
    for e in every {
        let Some(top) = e.by.first() else { continue };
        let fits = |g: &Vec<Event>| g.iter().any(|x| x.word.0 == e.word.0 && x.front == e.front && x.by[0].0.1 == top.0.1 && e.from < x.to + if x.word == e.word { 1.6 } else { 0.5 });
        match groups.iter_mut().find(|g| fits(g)) {
            Some(g) => match g.iter_mut().find(|x| x.word == e.word) {
                Some(x) => {
                    if e.most > x.most {
                        (x.most, x.by) = (e.most, e.by);
                    }
                    (x.to, x.long, x.times) = (e.to.max(x.to), x.long + e.long, x.times + 1);
                }
                None => g.push(e),
            },
            None => groups.push(vec![e]),
        }
    }
    groups.into_iter().map(|mut g| {
        g.sort_by(|a, b| b.most.total_cmp(&a.most));
        let (from, to) = g.iter().fold((f64::MAX, 0.0f64), |v, e| (v.0.min(e.from), v.1.max(e.to)));
        let e = &g[0];
        let mut words: Vec<String> = g.iter().map(|x| title(film, x.word)).collect();
        words.dedup();
        let more = words.len().saturating_sub(3);
        words.truncate(3);
        let mut things: Vec<&str> = vec![];
        e.by.iter().filter(|b| b.2 > e.by[0].2 * 0.2).for_each(|b| if !things.contains(&b.1.as_str()) { things.push(&b.1) });
        let several = things.len() > 1;
        let others = things.len().saturating_sub(2);
        things.truncate(2);
        let life = e.life.1 - e.life.0;
        let stays = e.long > life * 0.8;
        let thing = format!("{}{}", things.join(" and "), if others > 0 { format!(" and {others} more") } else { String::new() });
        let how = match (e.front, stays) {
            (true, true) => "in front of",
            (true, false) if several => "pass in front of",
            (true, false) => "passes in front of",
            (false, true) => "behind",
            (false, false) if several => "pass behind",
            (false, false) => "passes behind",
        };
        let need = needs(film, e.word);
        let clear = (life - e.long).max(0.0);
        let tail = if e.lands == Some(false) && things.len() == 1 { "It comes to rest there with its middle. Is it a pointer? Write tip on it, and its point lands beside the words" } else if e.lands.is_some() { "Let its path end beside the words, or make it smaller" } else if stays { "Move the words or the drawing to a free place" } else { "Let it pass before the words come or after they go, or lead it around them" };
        let text = format!("{}{} {} up to {:.0}% of {} letters{}: {thing}, {how} {}{}. Clear for {clear:.1} of {life:.1} s, reading needs {need:.1}. {tail}", words.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }, if words.len() > 1 { "lose" } else { "loses" }, e.most * 100.0, if words.len() > 1 { "their" } else { "its" }, if e.times > 1 { format!(", {} times", e.times) } else { String::new() }, if words.len() > 1 { "them" } else { "it" }, if e.front { "" } else { " in nearly their colour" });
        Cover { place: film.scenes[e.word.0].id.clone(), time: (from, to), word: e.word, thing: e.by[0].0, words: g.iter().map(|x| x.word).collect(), joined: g.iter().any(|x| x.joined), text, error: e.most > 0.3 && e.long > 0.3 && g.iter().any(|x| !x.under && x.most > 0.3 && x.long > 0.3 && !read(film, x)) }
    }).collect()
}
