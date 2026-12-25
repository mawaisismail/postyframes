use crate::{
    draw::{Op, Shape2, Shot, project},
    film::{Film, Glyphs, Kind, Node, Text, outlines},
};
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use vello_cpu::kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Front(u32),
    Back(u32),
}

impl End {
    fn at(self, long: u32) -> u32 {
        match self {
            End::Front(v) => v,
            End::Back(v) => long.saturating_sub(v),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    Node(usize),
    Words(usize, End, End),
    Said(usize, Vec<(u32, u32, u32)>),
    Row(usize, usize),
    Pieces(usize, usize, usize),
    Letters(usize, usize, (u32, u32)),
    Prop(usize, String),
    Share(usize, [f64; 4]),
}

impl Want {
    pub fn node(&self) -> usize {
        match self {
            Want::Node(n) | Want::Words(n, ..) | Want::Said(n, _) | Want::Row(n, _) | Want::Pieces(n, ..) | Want::Letters(n, ..) | Want::Prop(n, _) | Want::Share(n, _) => *n,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub ink: Rect,
    pub base: Option<f64>,
    pub em: f64,
    pub back: bool,
    pub key: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct Spot {
    pub tilts: Vec<[f64; 9]>,
    pub turn: f64,
    pub lines: Vec<Line>,
    pub alpha: f64,
    pub own: f64,
    pub share: f64,
    pub scale: f64,
    pub under: usize,
    pub orders: (usize, usize),
}

impl Spot {
    pub fn all(&self) -> Rect {
        self.lines.iter().map(|l| l.ink).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
    }

    pub fn out(&self, p: Point) -> Point {
        through(&self.tilts, Affine::rotate(self.turn) * p)
    }

    pub fn seen(&self) -> f64 {
        self.alpha * ((self.share - 0.15) / 0.55).clamp(0.0, 1.0)
    }

    pub fn frame(&self, r: Rect) -> Rect {
        around([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().map(|p| self.out(Point::new(p.0, p.1))))
    }

    pub fn shown(&self) -> Rect {
        self.lines.iter().map(|l| self.frame(l.ink)).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
    }
}

pub fn around(p: impl Iterator<Item = Point>) -> Rect {
    p.map(|p| Rect::from_points(p, p)).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
}

pub fn through(tilts: &[[f64; 9]], p: Point) -> Point {
    tilts.iter().rev().fold(p, |p, m| project(m, p.x, p.y).map_or(p, |q| Point::new(q.0, q.1)))
}

type Mold = (u64, u32, u32, bool, bool, u64);

thread_local! {
    static SHAPES: RefCell<HashMap<Mold, Arc<(BezPath, Rect)>>> = RefCell::new(HashMap::new());
}

pub fn letter(g: &Glyphs, i: usize) -> Arc<(BezPath, Rect)> {
    let axes = g.coords.iter().fold(7u64, |h, c| h.wrapping_mul(1_000_003) ^ *c as u16 as u64);
    let key = (g.tag, g.size.to_bits(), g.glyphs[i].id, g.skew, g.bold, axes);
    if let Some(p) = SHAPES.with_borrow(|s| s.get(&key).cloned()) {
        return p;
    }
    let one = Glyphs { glyphs: vec![vello_cpu::Glyph { id: g.glyphs[i].id, x: 0.0, y: 0.0 }], at: Arc::new([]), ..g.clone() };
    let path = outlines(&one);
    let grow = if g.bold { g.size as f64 * 0.01 } else { 0.0 };
    let made = Arc::new((path.clone(), if path.elements().is_empty() { Rect::ZERO } else { path.bounding_box().inflate(grow, grow) }));
    SHAPES.with_borrow_mut(|s| {
        if s.len() > 20_000 {
            s.clear();
        }
        s.insert(key, made.clone());
    });
    made
}

pub fn run_box(g: &Glyphs) -> Option<Rect> {
    (0..g.glyphs.len()).filter_map(|i| letter_box(g, i, Affine::IDENTITY)).reduce(|a, b| a.union(b))
}

pub fn letter_box(g: &Glyphs, i: usize, t: Affine) -> Option<Rect> {
    let made = letter(g, i);
    if made.1.area() <= 0.0 {
        return None;
    }
    let t = t * Affine::translate((g.glyphs[i].x as f64, g.glyphs[i].y as f64));
    let c = t.as_coeffs();
    Some(if c[1].abs() + c[2].abs() < 1e-9 { t.transform_rect_bbox(made.1) } else { (t * made.0.clone()).bounding_box() })
}

fn plain(text: &str) -> Vec<(char, usize, usize)> {
    let mut out: Vec<(char, usize, usize)> = vec![];
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let c = match c {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2013}' | '\u{2014}' | '\u{2011}' => '-',
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{00ad}' => continue,
            c if c.is_whitespace() => ' ',
            c => c,
        };
        if c == ' ' && out.last().is_none_or(|l| l.0 == ' ') {
            continue;
        }
        out.extend(c.to_lowercase().map(|c| (c, i, end)));
    }
    while out.last().is_some_and(|l| l.0 == ' ') {
        out.pop();
    }
    out
}

pub fn places(text: &str, phrase: &str) -> Vec<(usize, usize)> {
    let source = text;
    let (text, want) = (plain(text), plain(phrase));
    if want.is_empty() || want.len() > text.len() {
        return vec![];
    }
    let hits: Vec<usize> = (0..=text.len() - want.len()).filter(|i| want.iter().zip(&text[*i..]).all(|(a, b)| a.0 == b.0)).collect();
    let word = |i: usize| {
        let edge = |a: Option<&(char, usize, usize)>, b: char| a.is_none_or(|a| !(a.0.is_alphanumeric() && b.is_alphanumeric()));
        edge(i.checked_sub(1).and_then(|k| text.get(k)), want[0].0) && edge(text.get(i + want.len()), want[want.len() - 1].0)
    };
    let starts = if want.iter().any(|w| crate::lang::close_script(w.0)) { crate::lang::starts(source) } else { vec![] };
    let begins = |k: usize| text.get(k).is_none_or(|x| starts.binary_search(&x.1).is_ok() || !x.0.is_alphanumeric() && !crate::lang::mark_of(x.0));
    let whole: Vec<usize> = hits.iter().copied().filter(|i| if starts.is_empty() { word(*i) } else { begins(*i) && begins(i + want.len()) }).collect();
    let pick = if whole.is_empty() { hits } else { whole };
    pick.into_iter().map(|i| (text[i].1, text[i + want.len() - 1].2)).collect()
}

pub fn numbers(text: &str) -> Vec<(usize, usize)> {
    let c: Vec<(usize, char)> = text.char_indices().collect();
    let end = |i: usize| c.get(i).map_or(text.len(), |x| x.0);
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if !c[i].1.is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut a = i;
        while a > 0 && matches!(c[a - 1].1, '$' | '€' | '£' | '¥' | '₹' | '+' | '-' | '−' | '#') {
            a -= 1;
        }
        let mut b = i;
        while b < c.len() && (c[b].1.is_ascii_digit() || matches!(c[b].1, '.' | ',' | ':') && c.get(b + 1).is_some_and(|n| n.1.is_ascii_digit())) {
            b += 1;
        }
        while b < c.len() && matches!(c[b].1, '%' | '°' | '€' | '£' | '+' | '×') {
            b += 1;
        }
        out.push((end(a), end(b)));
        i = b.max(i + 1);
    }
    out
}

pub fn ends(x: &Text, (a, b): (usize, usize)) -> (End, End) {
    let long = x.words.len();
    let plain = (End::Front(a as u32), End::Front(b as u32));
    if x.count.is_none() {
        return plain;
    }
    let Some(n) = numbers(&x.words).into_iter().max_by_key(|n| (n.1 - n.0, n.0)) else { return plain };
    let start = if a <= n.0 { End::Front(a as u32) } else if a >= n.1 { End::Back((long - a) as u32) } else { End::Front(n.0 as u32) };
    let stop = if b <= n.0 { End::Front(b as u32) } else { End::Back((long - b.max(n.1)) as u32) };
    (start, stop)
}

enum Take<'a> {
    Whole,
    Words(End, End, Option<u32>),
    Said(&'a [(u32, u32, u32)]),
    Row(usize),
    Boxes(Vec<Rect>, Rect),
    Prop(&'a str, &'a Node),
    Share([f64; 4], &'a Node),
}

struct Item {
    rect: Rect,
    base: Option<f64>,
    em: f64,
    key: (usize, usize),
    first: (u32, f64),
    last: (u32, f64),
    tilts: Vec<[f64; 9]>,
    alpha: (f64, f64),
    full: f64,
    clear: f64,
    scale: f64,
}

enum Wrap {
    Tilt([f64; 9]),
    Clip(usize, BezPath, Affine),
    Layer(f64),
    Other,
}

pub fn size(n: &Node) -> Option<(f64, f64)> {
    match &n.kind {
        Kind::Image(p, _) => Some((p.width() as f64, p.height() as f64)),
        Kind::Clip(c) => Some((c.size.0 as f64, c.size.1 as f64)),
        _ => None,
    }
}

pub fn find(film: &Film, k: usize, shot: &Shot, (first, start): (usize, usize), wants: &[Want]) -> Option<Spot> {
    let nodes = &film.scenes[k].nodes;
    let mut ranges: Vec<(usize, usize, usize, Take)> = vec![];
    let mut orders = (usize::MAX, 0);
    let mut turn = None;
    let mut under = usize::MAX;
    for w in wants {
        let Some(i) = (first..shot.facts.len()).find(|i| shot.facts[*i].scene == k && shot.facts[*i].node == w.node()) else { continue };
        let f = &shot.facts[i];
        let n = &nodes[f.node];
        let last = (i..shot.facts.len()).take_while(|j| shot.facts[*j].ops.0 < f.ops.2.max(f.ops.0 + 1)).last().unwrap_or(i);
        orders = (orders.0.min(i), orders.1.max(last));
        let mut body = f.ops.1;
        match w {
            Want::Node(_) => ranges.push((f.ops.0, f.ops.2, f.node, Take::Whole)),
            Want::Words(_, a, b) => ranges.push((f.ops.1, f.ops.2, f.node, Take::Words(*a, *b, changes(n).then(|| n.texts().next().map_or(0, |x| mark(&x.words)))))),
            Want::Said(_, all) => ranges.push((f.ops.1, f.ops.2, f.node, Take::Said(all))),
            Want::Row(_, r) => ranges.push((f.ops.1, f.ops.2, f.node, Take::Row(*r))),
            Want::Pieces(_, a, b) => {
                let own: Vec<_> = shot.pieces.iter().filter(|p| p.0 >= f.ops.0 && p.1 <= f.ops.2 && (*a..*b).contains(&p.2)).collect();
                body = own.iter().map(|p| p.0).min().unwrap_or(body);
                ranges.extend(own.into_iter().map(|p| (p.0, p.1, f.node, Take::Whole)));
            }
            Want::Letters(_, p, (a, b)) => {
                let Kind::Drawing(d) = &n.kind else { continue };
                let boxes: Vec<Rect> = d.letters.iter().filter(|l| l.0 == *p && l.1.0 < *b && l.1.1 > *a).map(|l| l.2).collect();
                if let Some(q) = shot.pieces.iter().find(|q| q.0 >= f.ops.0 && q.1 <= f.ops.2 && q.2 == *p) {
                    body = q.0;
                    ranges.push((q.0, q.1, f.node, if boxes.is_empty() { Take::Whole } else { Take::Boxes(boxes, home(d, *p)) }));
                }
            }
            Want::Prop(_, name) => ranges.push((f.ops.1, f.ops.2, f.node, Take::Prop(name, n))),
            Want::Share(_, r) => ranges.push((f.ops.1, f.ops.2, f.node, Take::Share(*r, n))),
        }
        under = under.min(body);
        if !matches!(w, Want::Prop(..)) && matches!(w, Want::Node(_) | Want::Share(..)) {
            turn.get_or_insert(f.turn.to_radians());
        }
    }
    let (from, to) = (ranges.iter().map(|r| r.0).min()?, ranges.iter().map(|r| r.1).max()?);
    let mut stack: Vec<Wrap> = vec![];
    let mut items: Vec<Item> = vec![];
    for (i, op) in shot.ops.iter().enumerate().take(to).skip(start) {
        match op {
            Op::Pop => {
                stack.pop();
                continue;
            }
            Op::Tilt(m) => stack.push(Wrap::Tilt(*m)),
            Op::Clip(p, m) => stack.push(Wrap::Clip(i, p.clone(), *m)),
            Op::Layer(o) => stack.push(Wrap::Layer(*o as f64)),
            Op::Frost(..) => continue,
            Op::Draw(..) => {}
            _ => stack.push(Wrap::Other),
        }
        let Op::Draw(shape, _, m, a) = op else { continue };
        if i < from {
            continue;
        }
        for (r0, _, node, take) in ranges.iter().filter(|r| (r.0..r.1).contains(&i)) {
            let c = m.as_coeffs();
            let scale = m.determinant().abs().sqrt();
            let turn = *turn.get_or_insert_with(|| if scale > 1e-6 { c[1].atan2(c[0]) } else { 0.0 });
            let go = Affine::rotate(-turn) * *m;
            let mut boxes: Vec<(Rect, Option<f64>, f64, (usize, usize), u32)> = vec![];
            let solid = (*node, usize::MAX);
            match (take, shape) {
                (Take::Whole | Take::Words(..) | Take::Said(_) | Take::Row(_), Shape2::Glyphs(g)) => {
                    let long = g.long;
                    let (from, to) = match take {
                        Take::Words(_, _, Some(own)) if *own != g.said => continue,
                        Take::Words(a, b, _) => (a.at(long), b.at(long)),
                        Take::Said(all) => match all.iter().find(|x| x.0 == g.said) {
                            Some(x) => (x.1, x.2),
                            None => continue,
                        },
                        _ => (0, u32::MAX),
                    };
                    if matches!(take, Take::Row(r) if *r != g.row) {
                        continue;
                    }
                    for (n, at) in g.at.iter().enumerate().filter(|x| x.1.0 < to && x.1.1 > from) {
                        let base = go * Point::new(g.glyphs[n].x as f64, g.glyphs[n].y as f64);
                        if let Some(r) = letter_box(g, n, go) {
                            boxes.push((r, Some(base.y), g.size as f64 * scale, (*node, g.row), at.0));
                        }
                    }
                }
                (Take::Whole, Shape2::Path(p) | Shape2::Even(p)) if !p.elements().is_empty() => boxes.push(((go * p.clone()).bounding_box(), None, 0.0, solid, 0)),
                (Take::Whole, Shape2::Line(p, w, _)) if !p.elements().is_empty() => boxes.push(((go * p.clone()).bounding_box().inflate(w * scale / 2.0, w * scale / 2.0), None, 0.0, solid, 0)),
                (Take::Whole, Shape2::Pen(p, s)) if !p.elements().is_empty() => boxes.push(((go * p.clone()).bounding_box().inflate(s.width * scale / 2.0, s.width * scale / 2.0), None, 0.0, solid, 0)),
                (Take::Whole, Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _)) => boxes.push(((go * p.clone()).bounding_box(), None, 0.0, solid, 0)),
                (Take::Boxes(all, home), Shape2::Path(p) | Shape2::Even(p)) if !p.elements().is_empty() => match moved(*home, p.bounding_box()) {
                    Some(way) => boxes.extend(all.iter().map(|r| ((go * way).transform_rect_bbox(*r), None, 0.0, solid, 0))),
                    None => boxes.push(((go * p.clone()).bounding_box(), None, 0.0, solid, 0)),
                },
                (Take::Share([x, y, w, h], n), Shape2::Image(_, _, p, inner) | Shape2::Clip(_, _, _, p, inner)) => {
                    let Some((wide, high)) = size(n) else { continue };
                    let r = Rect::new(x * wide, y * high, (x + w) * wide, (y + h) * high);
                    let r = (go * *inner).transform_rect_bbox(r);
                    let inside = (go * p.clone()).bounding_box();
                    if r.x1 <= inside.x0 || r.x0 >= inside.x1 || r.y1 <= inside.y0 || r.y0 >= inside.y1 {
                        items.push(Item { rect: r, base: None, em: 0.0, key: solid, first: (0, 0.0), last: (0, 0.0), tilts: vec![], alpha: (*a as f64, *a as f64), full: r.area().max(1.0), clear: 0.0, scale });
                        continue;
                    }
                    boxes.push((r.intersect(inside), None, 0.0, solid, 0));
                }
                (Take::Prop(name, n), Shape2::Clip(_, _, now, _, inner)) => {
                    let Kind::Clip(c) = &n.kind else { continue };
                    let Some(s) = &c.spots else { continue };
                    let Some(at) = s.at.get(*now) else { continue };
                    let own = |same: bool| s.names.iter().zip(at).filter(|(n, b)| n.0 == **name && n.1 == same && b[2] > b[0]).map(|(_, b)| Rect::new(b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64)).reduce(|a, b| a.union(b));
                    if let Some(r) = own(true).or_else(|| own(false)) {
                        boxes.push(((go * *inner).transform_rect_bbox(r), None, 0.0, solid, 0));
                    }
                }
                _ => {}
            }
            if boxes.is_empty() {
                continue;
            }
            let own = *a as f64;
            let alpha = stack.iter().fold(own, |o, w| if let Wrap::Layer(k) = w { o * k } else { o });
            let tilts: Vec<[f64; 9]> = stack.iter().filter_map(|w| if let Wrap::Tilt(m) = w { Some(*m) } else { None }).collect();
            let mut depth = 0;
            let mut walls: Vec<(bool, usize, Rect)> = vec![];
            for w in &stack {
                match w {
                    Wrap::Tilt(_) => depth += 1,
                    Wrap::Clip(at, p, m) => walls.push((*at >= *r0 && matches!(take, Take::Whole), depth, (Affine::rotate(-turn) * *m * p.clone()).bounding_box())),
                    _ => {}
                }
            }
            for (r, base, em, key, at) in boxes {
                let mut r = r;
                let full = r.area().max(1e-6);
                let mut left = r;
                for (inner, deep, wall) in walls.iter() {
                    let wall = if *deep == tilts.len() { *wall } else { continue };
                    if wall.x1 <= left.x0 || wall.x0 >= left.x1 || wall.y1 <= left.y0 || wall.y0 >= left.y1 {
                        left = Rect::from_origin_size(left.origin(), (0.0, 0.0));
                    } else {
                        left = left.intersect(wall);
                    }
                    if *inner {
                        r = left;
                    }
                }
                if matches!(take, Take::Whole) && r.area() <= 0.0 && full > 1.0 {
                    continue;
                }
                let full = r.area().max(1e-6);
                items.push(Item { rect: r, base, em, key, first: (at, r.center().x), last: (at, r.center().x), tilts: tilts.clone(), alpha: (own, alpha), full, clear: left.area().min(full), scale });
            }
        }
    }
    let first = items.first()?;
    let turn = turn.unwrap_or(0.0);
    let same = items.iter().all(|i| i.tilts == first.tilts);
    let (tilts, mut turned) = if same { (first.tilts.clone(), turn) } else { (vec![], 0.0) };
    if turned.abs() < 1e-5 {
        turned = 0.0;
    }
    let alpha = items.iter().map(|i| i.alpha.1).fold(0.0, f64::max);
    let own = items.iter().map(|i| i.alpha.0).fold(0.0, f64::max);
    let whole: f64 = items.iter().map(|i| i.full).sum();
    let share = items.iter().map(|i| i.clear).sum::<f64>() / whole.max(1e-6);
    let scale = items.iter().map(|i| i.scale).fold(0.0, f64::max);
    let mut lines: Vec<(Line, (u32, f64), (u32, f64))> = vec![];
    for i in &items {
        if i.alpha.1 < alpha * 0.05 {
            continue;
        }
        let r = if same { i.rect } else { around([(i.rect.x0, i.rect.y0), (i.rect.x1, i.rect.y0), (i.rect.x1, i.rect.y1), (i.rect.x0, i.rect.y1)].iter().map(|p| through(&i.tilts, Affine::rotate(turn) * Point::new(p.0, p.1)))) };
        match lines.iter_mut().find(|l| l.0.key == i.key) {
            Some(l) => {
                l.0.ink = l.0.ink.union(r);
                l.0.em = l.0.em.max(i.em);
                if i.first.0 < l.1.0 {
                    l.1 = i.first;
                }
                if i.last.0 >= l.2.0 {
                    l.2 = i.last;
                }
            }
            None => lines.push((Line { ink: r, base: i.base, em: i.em, back: false, key: i.key }, i.first, i.last)),
        }
    }
    let mut lines: Vec<Line> = lines.into_iter().map(|(l, a, b)| Line { back: b.1 < a.1 - 0.01, ..l }).collect();
    lines.sort_by(|a, b| a.ink.y0.total_cmp(&b.ink.y0));
    if lines.is_empty() {
        return None;
    }
    let mut out = Spot { tilts, turn: turned, lines, alpha, own, share, scale, under, orders };
    if out.tilts.is_empty() {
        let over: Vec<&(usize, BezPath)> = shot.covers.iter().filter(|c| c.0 > orders.1).collect();
        if !over.is_empty() {
            let r = out.all();
            let dots: Vec<Point> = (0..7).flat_map(|i| (0..5).map(move |j| Point::new(r.x0 + r.width() * (i as f64 + 0.5) / 7.0, r.y0 + r.height() * (j as f64 + 0.5) / 5.0))).map(|p| out.out(p)).collect();
            let hid = dots.iter().filter(|p| over.iter().any(|c| c.1.contains(**p))).count() as f64 / dots.len() as f64;
            out.share *= 1.0 - hid;
        }
    }
    Some(out)
}

pub fn word(film: &Film, k: usize, phrase: &str) -> Vec<Want> {
    let mut out = vec![];
    for (i, n) in film.scenes[k].nodes.iter().enumerate() {
        out.extend(said(n, i, phrase));
    }
    out
}

pub fn window(film: &Film, shot: &Shot, i: usize) -> Option<Rect> {
    let f = &shot.facts[i];
    let nodes = &film.scenes[f.scene].nodes;
    let boxes = nodes[f.node].parents.iter().chain([&f.node]).filter(|p| **p > 0 && nodes[**p].style.clip);
    boxes.filter_map(|p| shot.facts.iter().find(|g| (g.scene, g.node) == (f.scene, *p)).map(|g| g.rect)).reduce(|a, b| overlap(a, b))
}

pub fn overlap(a: Rect, b: Rect) -> Rect {
    let r = Rect::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1));
    if r.x1 > r.x0 && r.y1 > r.y0 { r } else { Rect::from_origin_size(a.origin(), (0.0, 0.0)) }
}

pub fn open(film: &Film, shot: &Shot, i: usize, r: Rect) -> f64 {
    window(film, shot, i).map_or(1.0, |w| overlap(r, w).area() / r.area().max(1e-6))
}

pub fn shares(film: &Film, shot: &Shot, i: usize, x: &Text) -> Option<Vec<(usize, usize, f64)>> {
    let wall = window(film, shot, i)?;
    let f = &shot.facts[i];
    let n = &film.scenes[f.scene].nodes[f.node];
    let some = f.ink.iter().map(|r| overlap(*r, wall).area() / r.area().max(1e-6)).fold(0.0, f64::max);
    Some(split(&x.words).into_iter().map(|(a, b)| {
        let want = if changes(n) {
            Want::Said(f.node, vec![(mark(&x.words), a, b)])
        } else {
            let (a, b) = ends(x, (a as usize, b as usize));
            Want::Words(f.node, a, b)
        };
        (a as usize, b as usize, find(film, f.scene, shot, (i, 0), &[want]).map_or(some, |s| s.share))
    }).collect())
}

pub fn kept(text: &str, words: impl Iterator<Item = (usize, usize, bool)>) -> String {
    let (mut out, mut last, mut shows) = (String::new(), 0, false);
    for (a, b, on) in words {
        shows = on;
        if on {
            out += &text[last..b];
        } else {
            out.push(' ');
        }
        last = b.max(a);
    }
    if shows {
        out += &text[last..];
    }
    out.trim().to_string()
}

pub fn stands(film: &Film, shot: &Shot, i: usize) -> bool {
    let r = shot.facts[i].rect;
    let r = window(film, shot, i).map_or(r, |w| overlap(r, w));
    overlap(r, Rect::new(0.0, 0.0, film.w as f64, film.h as f64)).area() > r.area() * 0.5
}

#[derive(Default)]
pub struct Passing {
    pub text: String,
    pub words: Vec<(usize, usize, Option<(f64, f64)>)>,
}

impl Passing {
    pub fn add(&mut self, text: &str, t: f64, all: &[(usize, usize, f64)]) {
        if self.text != text {
            (self.text, self.words) = (text.to_string(), all.iter().map(|w| (w.0, w.1, None)).collect());
        }
        for (own, now) in self.words.iter_mut().zip(all).filter(|(_, n)| n.2 > 0.97) {
            own.2 = Some((own.2.map_or(t, |o| o.0), t));
        }
    }

    pub fn said(&self) -> String {
        kept(&self.text, self.words.iter().map(|w| (w.0, w.1, w.2.is_some())))
    }

    pub fn phrase(&self, key: &str) -> Option<(f64, f64)> {
        let words: Vec<(String, Option<(f64, f64)>)> = self.words.iter().flat_map(|w| crate::brief::plain(&self.text[w.0..w.1]).split_whitespace().map(|p| (p.to_string(), w.2)).collect::<Vec<_>>()).collect();
        let want: Vec<&str> = key.split_whitespace().collect();
        if want.is_empty() {
            return None;
        }
        words.windows(want.len()).filter(|w| w.iter().zip(&want).all(|(a, b)| a.0 == *b)).find_map(|w| {
            let times: Vec<(f64, f64)> = w.iter().map(|x| x.1).collect::<Option<_>>()?;
            times.windows(2).all(|p| p[0].0 <= p[1].0).then(|| (times[0].0, times[times.len() - 1].1))
        })
    }
}

fn home(d: &crate::vector::Drawing, piece: usize) -> Rect {
    d.letters.iter().filter(|l| l.0 == piece).map(|l| l.2).reduce(|a, b| a.union(b)).unwrap_or(d.pieces[piece].path.bounding_box())
}

fn moved(from: Rect, to: Rect) -> Option<Affine> {
    let (kx, ky) = (to.width() / from.width().max(1e-6), to.height() / from.height().max(1e-6));
    ((kx - ky).abs() < 0.02 * kx.max(ky)).then(|| Affine::translate(to.origin().to_vec2()) * Affine::scale_non_uniform(kx, ky) * Affine::translate(-from.origin().to_vec2()))
}

fn mark(text: &str) -> u32 {
    crate::film::hash(text.as_bytes()) as u32
}

pub fn changes(n: &Node) -> bool {
    n.texts().nth(1).is_some()
}

pub fn said(n: &Node, i: usize, phrase: &str) -> Vec<Want> {
    match &n.kind {
        Kind::Text(_) if changes(n) => {
            let mut all: Vec<Vec<(u32, u32, u32)>> = vec![];
            for x in n.texts() {
                for (k, p) in places(&x.words, phrase).into_iter().enumerate() {
                    let one = (mark(&x.words), p.0 as u32, p.1 as u32);
                    match all.get_mut(k) {
                        Some(l) if l.contains(&one) => {}
                        Some(l) => l.push(one),
                        None => all.push(vec![one]),
                    }
                }
            }
            all.into_iter().map(|l| Want::Said(i, l)).collect()
        }
        Kind::Text(x) => places(&x.words, phrase).into_iter().map(|p| ends(x, p)).map(|(a, b)| Want::Words(i, a, b)).collect(),
        Kind::Drawing(d) => d.pieces.iter().enumerate().filter_map(|(k, p)| p.word.as_ref().map(|w| (k, w))).flat_map(|(k, w)| places(&w.0, phrase).into_iter().map(move |p| Want::Letters(i, k, (p.0 as u32, p.1 as u32))).collect::<Vec<_>>()).collect(),
        _ => vec![],
    }
}

pub fn unit(v: Vec2) -> Vec2 {
    if v.hypot() > 1e-9 { v / v.hypot() } else { Vec2::new(0.0, -1.0) }
}

#[derive(Clone, Debug)]
pub struct Said {
    pub node: usize,
    pub piece: Option<usize>,
    pub text: String,
    pub range: (u32, u32),
    pub row: usize,
    pub rect: Rect,
    pub base: f64,
    pub em: f64,
    pub alpha: f64,
    pub op: usize,
}

pub fn words(film: &Film, k: usize, shot: &Shot) -> Vec<Said> {
    let nodes = &film.scenes[k].nodes;
    let mut out: Vec<Said> = vec![];
    for f in shot.facts.iter().filter(|f| f.scene == k && f.opacity > 0.02) {
        match &nodes[f.node].kind {
            Kind::Text(x) => {
                let now = shot.ops[f.ops.0..f.ops.2].iter().find_map(|o| if let Op::Draw(Shape2::Glyphs(g), ..) = o { Some(g.said) } else { None });
                let x = now.filter(|_| changes(&nodes[f.node])).and_then(|s| nodes[f.node].texts().find(|x| mark(&x.words) == s)).unwrap_or(x);
                let mut tilts: Vec<Option<[f64; 9]>> = vec![];
                let mut wraps: Vec<f64> = vec![];
                let cuts: Vec<(u32, u32)> = split(&x.words);
                for (i, op) in shot.ops.iter().enumerate().take(f.ops.2).skip(f.ops.0) {
                    match op {
                        Op::Pop => {
                            tilts.pop();
                            wraps.pop();
                        }
                        Op::Tilt(m) => {
                            tilts.push(Some(*m));
                            wraps.push(1.0);
                        }
                        Op::Layer(o) => {
                            tilts.push(None);
                            wraps.push(*o as f64);
                        }
                        Op::Draw(Shape2::Glyphs(g), _, m, a) => {
                            let lean: Vec<[f64; 9]> = tilts.iter().flatten().copied().collect();
                            for n in 0..g.glyphs.len() {
                                let Some(r) = letter_box(g, n, *m) else { continue };
                                let at = g.at[n];
                                let cut = if x.count.is_some() { (0, x.words.len() as u32) } else { match cuts.iter().copied().find(|c| c.0 <= at.0 && at.0 < c.1) {
                                    Some(c) => c,
                                    None => continue,
                                } };
                                let r = if lean.is_empty() { r } else { around([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().map(|p| through(&lean, Point::new(p.0, p.1)))) };
                                let base = through(&lean, *m * Point::new(g.glyphs[n].x as f64, g.glyphs[n].y as f64)).y;
                                match out.iter_mut().rev().take(60).find(|w| w.node == f.node && w.piece.is_none() && w.range == cut && w.row == g.row) {
                                    Some(w) => w.rect = w.rect.union(r),
                                    None => out.push(Said { node: f.node, piece: None, text: x.words.get(cut.0 as usize..cut.1 as usize).unwrap_or("").trim().to_string(), range: cut, row: g.row, rect: r, base, em: g.size as f64 * m.determinant().abs().sqrt(), alpha: f.opacity * if wraps.iter().any(|w| *w < 1.0) { *a as f64 } else { (*a as f64 / f.opacity).min(1.0) }, op: i }),
                                }
                            }
                        }
                        Op::Draw(..) | Op::Frost(..) => {}
                        _ => {
                            tilts.push(None);
                            wraps.push(1.0);
                        }
                    }
                }
            }
            Kind::Drawing(d) => {
                for (i, r, size, seen, _) in &f.words {
                    let Some(w) = &d.pieces[*i].word else { continue };
                    let op = shot.pieces.iter().find(|p| p.2 == *i && p.0 >= f.ops.0 && p.1 <= f.ops.2).map_or(f.ops.1, |p| p.0);
                    let own: Vec<_> = d.letters.iter().filter(|l| l.0 == *i).collect();
                    let turn = shot.ops[op.min(shot.ops.len() - 1)..].iter().find_map(|o| if let Op::Draw(s, _, m, _) = o { Some((s, *m)) } else { None }).map_or(Some(Affine::IDENTITY), |(s, m)| match s {
                        Shape2::Path(p) | Shape2::Even(p) if !p.elements().is_empty() => moved(home(d, *i), p.bounding_box()).map(|w| m * w),
                        _ => Some(m),
                    });
                    let mut any = false;
                    for (c, turn) in split(&w.0).into_iter().filter_map(|c| Some((c, turn?))) {
                        let Some(r) = own.iter().filter(|l| l.1.0 >= c.0 && l.1.0 < c.1).map(|l| turn.transform_rect_bbox(l.2)).reduce(|a, b| a.union(b)) else { continue };
                        any = true;
                        out.push(Said { node: f.node, piece: Some(*i), text: w.0[c.0 as usize..c.1 as usize].to_string(), range: c, row: 0, rect: r, base: r.y1, em: *size, alpha: *seen, op });
                    }
                    if !any {
                        out.push(Said { node: f.node, piece: Some(*i), text: w.0.clone(), range: (0, w.0.len() as u32), row: 0, rect: *r, base: r.y1, em: *size, alpha: *seen, op });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn split(text: &str) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = vec![];
    let mut open = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_whitespace(), open) {
            (true, Some(a)) => {
                let word = &text[a as usize..i];
                let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '$' | '€' | '£' | '%' | '+' | '#' | '@' | '&'));
                let from = if bare.is_empty() { a } else { a + (bare.as_ptr() as usize - word.as_ptr() as usize) as u32 };
                out.push((from, if bare.is_empty() { i as u32 } else { from + bare.len() as u32 }));
                open = None;
            }
            (false, None) => open = Some(i as u32),
            _ => {}
        }
    }
    out
}
