use crate::draw::{Op, Shape2, Shot};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use vello_cpu::{
    Pixmap, RenderContext, Resources,
    color::{AlphaColor, Srgb},
    kurbo::{Affine, Point, Rect, Shape, Vec2},
};

pub struct Mark {
    under: u64,
    look: u64,
    photo: Option<(u64, Affine, Rect)>,
    pub area: Rect,
}

impl Mark {
    fn same(&self, o: &Mark) -> bool {
        self.under == o.under
            && (self.look == o.look
                || self.photo.as_ref().zip(o.photo.as_ref()).is_some_and(|(a, b)| {
                    a.0 == b.0 && {
                        let (p, q) = (a.1.transform_rect_bbox(a.2), b.1.transform_rect_bbox(b.2));
                        [p.x0 - q.x0, p.y0 - q.y0, p.x1 - q.x1, p.y1 - q.y1].iter().all(|v| v.abs() < 0.3)
                    }
                }))
    }
}

enum Wrap {
    Plain,
    Cut(Rect),
    Grow(f64),
    Shade(Vec2, f64),
    All,
}

fn stretch(m: &Affine) -> f64 {
    let c = m.as_coeffs();
    c[0].hypot(c[1]).max(c[2].hypot(c[3]))
}

fn drawn(s: &Shape2, m: &Affine) -> Rect {
    let r = match s {
        Shape2::Path(p) | Shape2::Even(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _) => p.bounding_box(),
        Shape2::Shadow(r, _, b, _) => r.abs().inflate(*b as f64 * 2.6 + 1.0, *b as f64 * 2.6 + 1.0),
        Shape2::Line(p, w, _) => p.bounding_box().inflate(w * 2.5, w * 2.5),
        Shape2::Pen(p, s) => p.bounding_box().inflate(s.width * s.miter_limit.max(2.0), s.width * s.miter_limit.max(2.0)),
        Shape2::Glyphs(g) => {
            let k = g.size as f64 * 2.5;
            g.glyphs.iter().map(|x| Rect::new(x.x as f64, x.y as f64, x.x as f64, x.y as f64)).reduce(|a, b| a.union(b)).map_or(Rect::ZERO, |r| r.inflate(k, k))
        }
    };
    m.transform_rect_bbox(r).inflate(2.0, 2.0)
}

pub fn marks(ops: &[Op], full: Rect) -> Option<Vec<Mark>> {
    let none = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut out: Vec<Mark> = Vec::with_capacity(ops.len());
    let mut open: Vec<(usize, Wrap, u64)> = vec![];
    for (i, op) in ops.iter().enumerate() {
        let (under, look) = (open.last().map_or(0, |o| o.2), op.look(true));
        let photo = match op {
            Op::Draw(Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _), paint, m, a) => {
                let flat = Op::Draw(Shape2::Path(p.clone()), paint.clone(), Affine::IDENTITY, *a);
                let c = m.as_coeffs();
                let which = match op {
                    Op::Draw(Shape2::Image(_, tag, _, k), ..) => (*tag, 0, k.as_coeffs().map(f64::to_bits)),
                    Op::Draw(Shape2::Clip(_, tag, i, _, k), ..) => (*tag, i + 1, k.as_coeffs().map(f64::to_bits)),
                    _ => (0, 0, [0; 6]),
                };
                let mut h = DefaultHasher::new();
                (flat.look(true), which).hash(&mut h);
                (c[1].abs() < 1e-9 && c[2].abs() < 1e-9).then(|| (h.finish(), *m, p.bounding_box()))
            }
            _ => None,
        };
        let wrap = match op {
            Op::Frost(..) | Op::Mix(_) | Op::Fx(..) => return None,
            Op::Pop => {
                open.pop();
                out.push(Mark { under, look, photo, area: none });
                continue;
            }
            Op::Draw(s, _, m, _) => {
                let mut r = drawn(s, m);
                for (_, w, _) in open.iter().rev() {
                    r = match w {
                        Wrap::Plain => r,
                        Wrap::Cut(c) => r.intersect(*c),
                        Wrap::Grow(k) => r.inflate(*k, *k),
                        Wrap::Shade(v, k) => r.union((r + *v).inflate(*k, *k)),
                        Wrap::All => full,
                    };
                }
                let r = r.intersect(full);
                if r.width() > 0.0 && r.height() > 0.0 {
                    for (k, _, _) in &open {
                        let a = out[*k].area;
                        out[*k].area = if a.x0 > a.x1 { r } else { a.union(r) };
                    }
                    out.push(Mark { under, look, photo, area: r });
                } else {
                    out.push(Mark { under, look, photo, area: none });
                }
                continue;
            }
            Op::Layer(_) => Wrap::Plain,
            Op::Blur(k, m) => Wrap::Grow(*k as f64 * stretch(m) * 4.0 + 8.0),
            Op::Glow(n, _, m) => {
                let c = m.as_coeffs();
                Wrap::Shade(Vec2::new(c[0] * n[0] + c[2] * n[1], c[1] * n[0] + c[3] * n[1]), n[2] * stretch(m) * 4.0 + 8.0)
            }
            Op::Clip(p, m) | Op::Blend(_, _, p, m) => Wrap::Cut(m.transform_rect_bbox(p.bounding_box()).inflate(2.0, 2.0)),
            Op::Tilt(_) => Wrap::All,
        };
        let mut h = DefaultHasher::new();
        (under, look).hash(&mut h);
        open.push((i, wrap, h.finish()));
        out.push(Mark { under, look, photo, area: none });
    }
    Some(out)
}

pub fn settled(shots: &mut [Shot]) {
    let Some((first, rest)) = shots.split_first_mut() else { return };
    for s in rest.iter_mut().filter(|s| s.ops.len() == first.ops.len()) {
        for (a, b) in first.ops.iter().zip(&mut s.ops) {
            let (Op::Draw(p, _, m, _), Op::Draw(q, _, n, _)) = (a, b) else { continue };
            let (from, to) = match (p, q) {
                (Shape2::Image(_, i, r, k), Shape2::Image(_, j, s, l)) if i == j && k == l => (r.bounding_box(), s.bounding_box()),
                (Shape2::Clip(_, i, f, r, k), Shape2::Clip(_, j, g, s, l)) if (i, f) == (j, g) && k == l => (r.bounding_box(), s.bounding_box()),
                _ => continue,
            };
            let (x, y) = (m.transform_rect_bbox(from), n.transform_rect_bbox(to));
            let (c, d) = (m.as_coeffs(), n.as_coeffs());
            if from == to && [c[1], c[2], d[1], d[2]].iter().all(|v| v.abs() < 1e-9) && [x.x0 - y.x0, x.y0 - y.y0, x.x1 - y.x1, x.y1 - y.y1].iter().all(|v| v.abs() < 0.3) {
                *n = *m;
            }
        }
    }
}

pub fn meets(a: &Rect, r: &Rect) -> bool {
    a.x0 < r.x1 && a.x1 > r.x0 && a.y0 < r.y1 && a.y1 > r.y0
}

fn differ(a: &[Mark], b: &[Mark], out: &mut Vec<Rect>) {
    let mut add = |m: &Mark| {
        if m.area.x0 < m.area.x1 {
            out.push(m.area);
        }
    };
    if a.len() == b.len() {
        a.iter().zip(b).filter(|(p, q)| !p.same(q)).for_each(|(p, q)| {
            add(p);
            add(q);
        });
        return;
    }
    let head = a.iter().zip(b).take_while(|(p, q)| p.same(q)).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(p, q)| p.same(q)).count();
    a[head..a.len() - tail].iter().for_each(&mut add);
    b[head..b.len() - tail].iter().for_each(&mut add);
}

pub fn changed(shots: &[Shot], w: u16, h: u16) -> Option<(Vec<Vec<Mark>>, Vec<Rect>)> {
    let full = Rect::new(0.0, 0.0, w as f64, h as f64);
    let marks: Vec<Vec<Mark>> = shots.iter().map(|s| marks(&s.ops, full)).collect::<Option<_>>()?;
    let mut all = vec![];
    for m in &marks[1..] {
        differ(&marks[0], m, &mut all);
    }
    let mut parts: Vec<Rect> = vec![];
    for r in all {
        let mut r = Rect::new((r.x0 / 4.0).floor() * 4.0, (r.y0 / 4.0).floor() * 4.0, (r.x1 / 4.0).ceil() * 4.0, (r.y1 / 4.0).ceil() * 4.0).intersect(full);
        while let Some(i) = parts.iter().position(|p| meets(p, &r) || p.union(r).area() < (p.area() + r.area()) * 1.25 + 12000.0) {
            r = r.union(parts.swap_remove(i));
        }
        parts.push(r);
    }
    (parts.iter().map(|r| r.area()).sum::<f64>() < full.area() * 0.8).then_some((marks, parts))
}

pub enum Glide {
    Live(Range<usize>, Vec<usize>),
    Sheet(Range<usize>, Vec<usize>, Vec<Vec2>),
}

pub fn close(ops: &[Op], i: usize) -> usize {
    let mut deep = 0;
    ops[i..]
        .iter()
        .position(|o| {
            deep += match o {
                Op::Pop => -1,
                Op::Draw(..) | Op::Frost(..) => 0,
                _ => 1,
            };
            deep == 0
        })
        .map_or(ops.len(), |n| i + n + 1)
}

fn plain(ops: &[Op]) -> bool {
    !ops.iter().any(|o| matches!(o, Op::Blend(..) | Op::Frost(..) | Op::Mix(_) | Op::Fx(..)))
}

pub fn loose(ops: &mut Vec<Op>, full: Rect) -> Vec<usize> {
    let mut gone = vec![false; ops.len()];
    for i in 0..ops.len() {
        let wide = matches!(&ops[i], Op::Clip(p, m) if {
            let (c, b) = (m.as_coeffs(), p.bounding_box());
            let r = m.transform_rect_bbox(b);
            c[1] == 0.0 && c[2] == 0.0 && p.elements().len() <= 5 && (p.area().abs() - b.area()).abs() < 1e-6 * b.area() && r.x0 <= full.x0 && r.y0 <= full.y0 && r.x1 >= full.x1 && r.y1 >= full.y1
        });
        if !wide {
            continue;
        }
        let end = close(ops, i);
        if plain(&ops[i + 1..end]) && matches!(ops[end - 1], Op::Pop) {
            (gone[i], gone[end - 1]) = (true, true);
        }
    }
    if !gone.contains(&true) {
        return vec![];
    }
    let mut at = vec![0];
    gone.iter().for_each(|g| at.push(at[at.len() - 1] + !g as usize));
    let mut old = gone.iter();
    ops.retain(|_| old.next() == Some(&false));
    at
}

impl Glide {
    pub fn plan(shots: &[Shot], w: u16, h: u16) -> Option<Vec<Glide>> {
        let full = Rect::new(0.0, 0.0, w as f64, h as f64);
        let ops = &shots[0].ops;
        if shots.len() < 8 || shots.iter().any(|s| s.ops.len() != ops.len()) {
            return None;
        }
        let areas = marks(ops, full.inflate(full.width(), full.height()))?;
        let ways: Vec<Option<Option<Vec<Vec2>>>> = ops
            .iter()
            .enumerate()
            .map(|(i, op)| {
                let look = op.look(false);
                if matches!(op, Op::Tilt(_)) || shots[1..].iter().any(|s| s.ops[i].look(false) != look) {
                    return None;
                }
                let Some(at) = op.place() else { return Some(None) };
                shots.iter().map(|s| s.ops[i].place().map(|p| p.translation() - at.translation())).collect::<Option<Vec<Vec2>>>().map(Some)
            })
            .collect();
        let mut out = vec![];
        Self::walk(ops, &ways, &areas, full, 0..ops.len(), &[], &mut out);
        let sheets = out.iter().filter(|g| matches!(g, Glide::Sheet(..))).count();
        (sheets > 0 && sheets < 5).then_some(out)
    }

    fn walk(ops: &[Op], ways: &[Option<Option<Vec<Vec2>>>], areas: &[Mark], full: Rect, at: Range<usize>, under: &[usize], out: &mut Vec<Glide>) {
        let near = |a: &[Vec2], b: &[Vec2]| a.iter().zip(b).all(|(p, q)| (*p - *q).hypot() < 0.01);
        let mut run: Option<(Range<usize>, Option<Vec<Vec2>>)> = None;
        let flush = |run: &mut Option<(Range<usize>, Option<Vec<Vec2>>)>, out: &mut Vec<Glide>| {
            let Some((r, way)) = run.take() else { return };
            let area = areas[r.clone()].iter().filter(|m| m.area.x0 < m.area.x1).map(|m| m.area.area()).sum::<f64>();
            let far = way.iter().flatten().map(|v| v.hypot()).fold(0.0, f64::max);
            let along = under.iter().all(|u| match (&ways[*u], &way) {
                (Some(Some(v)), Some(w)) => near(v, w),
                (Some(Some(v)), None) => v.iter().all(|v| v.hypot() < 0.01),
                (Some(None), w) => w.iter().flatten().all(|v| v.hypot() < 0.01),
                (None, _) => false,
            });
            out.push(if along && area > full.area() * 0.3 && (far < 0.01 || (far > 16.0 || far > 6.0 && way.as_ref().is_some_and(|w| w.len() >= 12)) && far < full.height() * 0.5) { Glide::Sheet(r, under.to_vec(), way.unwrap_or_default()) } else { Glide::Live(r, under.to_vec()) });
        };
        let mut i = at.start;
        while i < at.end {
            let end = if matches!(ops[i], Op::Draw(..)) { i + 1 } else { close(ops, i) };
            let mut way: Option<&Vec<Vec2>> = None;
            let rigid = ways[i..end].iter().all(|w| match w {
                None => false,
                Some(None) => true,
                Some(Some(v)) => way.is_none_or(|w| near(w, v)) && {
                    way = Some(v);
                    true
                },
            });
            if rigid {
                match &mut run {
                    Some((r, w)) if w.as_ref().zip(way).is_none_or(|(a, b)| near(a, b)) => {
                        r.end = end;
                        *w = w.take().or(way.cloned());
                    }
                    _ => {
                        flush(&mut run, out);
                        run = Some((i..end, way.cloned()));
                    }
                }
            } else {
                flush(&mut run, out);
                if matches!(ops[i], Op::Clip(..)) && plain(&ops[i + 1..end]) {
                    Self::walk(ops, ways, areas, full, i + 1..end - 1, &[under, &[i]].concat(), out);
                } else {
                    out.push(Glide::Live(i..end, under.to_vec()));
                }
            }
            i = end;
        }
        flush(&mut run, out);
    }
}

type Flat = VecDeque<(u64, Arc<Pixmap>)>;
static BASES: Mutex<Flat> = Mutex::new(VecDeque::new());

pub fn base(key: u64, make: impl FnOnce() -> Pixmap) -> Arc<Pixmap> {
    if let Some(p) = BASES.lock().ok().and_then(|l| l.iter().find(|x| x.0 == key).map(|x| x.1.clone())) {
        return p;
    }
    let made = Arc::new(make());
    if let Ok(mut l) = BASES.lock() {
        if l.iter().all(|x| x.0 != key) {
            l.push_back((key, made.clone()));
        }
        if l.len() > 2 {
            l.pop_front();
        }
    }
    made
}

fn deep(op: &Op) -> i32 {
    match op {
        Op::Pop => -1,
        Op::Draw(..) | Op::Frost(..) => 0,
        _ => 1,
    }
}

pub fn depth(ops: &[Op]) -> i32 {
    ops.iter().map(deep).sum()
}

pub fn level(a: &[Op], b: &[Op]) -> usize {
    level_by(a, b, |o| o.look(true))
}

fn level_by(a: &[Op], b: &[Op], look: impl Fn(&Op) -> u64) -> usize {
    let (mut depth, mut end) = (0, 0);
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        if look(p) != look(q) {
            break;
        }
        depth += deep(p);
        if depth == 0 {
            end = i + 1;
        }
    }
    end
}

pub fn steady(ops: &[Op], next: &[Op], w: u16, h: u16) -> Option<(usize, u64)> {
    let full = Rect::new(0.0, 0.0, w as f64, h as f64);
    let one = |o: &Op| crate::draw::same_picture(std::slice::from_ref(o), true, (w, h));
    let end = level_by(ops, next, one);
    let marks = marks(ops, full)?;
    let work: f64 = ops[..end]
        .iter()
        .zip(&marks)
        .filter(|(_, m)| m.area.x0 < m.area.x1)
        .map(|(o, m)| {
            m.area.area()
                * match o {
                    Op::Blur(..) | Op::Glow(..) | Op::Tilt(_) => 6.0,
                    Op::Draw(Shape2::Shadow(..) | Shape2::Image(..) | Shape2::Clip(..), ..) => 2.0,
                    Op::Draw(_, crate::draw::Paint::Shade(..) | crate::draw::Paint::Tiles(_), ..) => 2.0,
                    _ => 0.0,
                }
        })
        .sum();
    if work < full.area() * 0.8 {
        return None;
    }
    Some((end, crate::draw::same_picture(&ops[..end], true, (w, h))))
}

pub struct Sheet {
    flat: Arc<Pixmap>,
    spans: Vec<[usize; 4]>,
    pad: Vec2,
    now: Option<((u8, u8), Arc<Pixmap>)>,
}

impl Sheet {
    pub fn new(flat: Pixmap, pad: Vec2) -> Sheet {
        let spans = flat
            .data_as_u8_slice()
            .chunks_exact(flat.width() as usize * 4)
            .map(|row| {
                let row = row.as_chunks::<4>().0;
                let Some(a) = row.iter().position(|p| p[3] > 0) else { return [0; 4] };
                let b = row.iter().rposition(|p| p[3] > 0).map_or(a, |b| b + 1);
                let c = row.iter().position(|p| p[3] == 255).unwrap_or(b);
                let d = c + row[c..b].iter().take_while(|p| p[3] == 255).count();
                [a, c, d, b]
            })
            .collect();
        Sheet { flat: Arc::new(flat), spans, pad, now: None }
    }

    pub fn put(&mut self, v: Vec2, to: &mut Pixmap) {
        let (p, at) = self.at(v);
        let moved = Sheet::part(v).1;
        let (w, line) = (to.width() as i64, p.width() as usize * 4);
        let (dx, dy) = (at.x as i64, at.y as i64);
        let more = (moved.0 > 0) as usize;
        let none = [0usize; 4];
        for (y, row) in to.data_as_u8_slice_mut().chunks_exact_mut(w as usize * 4).enumerate() {
            let from = y as i64 - dy;
            if from < 0 || from >= p.height() as i64 {
                continue;
            }
            let from = from as usize;
            let mut s = self.spans[from];
            if moved.1 > 0 {
                let o = if from > 0 { self.spans[from - 1] } else { none };
                s = if s[3] == 0 { o } else if o[3] == 0 { s } else { [s[0].min(o[0]), s[1].max(o[1]), s[2].min(o[2]), s[3].max(o[3])] };
                if self.spans[from][3] == 0 || o[3] == 0 || s[1] > s[2] {
                    s = [s[0], s[0], s[0], s[3]];
                }
            }
            if s[3] == 0 {
                continue;
            }
            let (c, d) = if s[2] > s[1] + more { (s[1] + more, s[2]) } else { (s[0], s[0]) };
            let s = [s[0], c, d, s[3] + more].map(|v| (v as i64).min((w - dx).clamp(0, p.width() as i64)).max((-dx).clamp(0, p.width() as i64)) as usize);
            let src = &p.data_as_u8_slice()[from * line..(from + 1) * line];
            let spot = |v: usize| (v as i64 + dx) as usize * 4;
            for (a, b) in [(s[0], s[1]), (s[2], s[3])] {
                if a < b {
                    for (o, i) in row[spot(a)..spot(b)].as_chunks_mut::<4>().0.iter_mut().zip(src[a * 4..b * 4].as_chunks::<4>().0) {
                        let left = 255 - i[3] as u32;
                        *o = [0, 1, 2, 3].map(|n| (i[n] as u32 + (o[n] as u32 * left + 127) / 255) as u8);
                    }
                }
            }
            if s[1] < s[2] {
                row[spot(s[1])..spot(s[2])].copy_from_slice(&src[s[1] * 4..s[2] * 4]);
            }
        }

    }

    pub fn part(v: Vec2) -> (Vec2, (u8, u8)) {
        let eight = |v: f64| {
            let k = (v * 8.0).round();
            let whole = (k / 8.0).floor();
            (whole, (k - whole * 8.0) as u8)
        };
        let (x, y) = (eight(v.x), eight(v.y));
        (Vec2::new(x.0, y.0), (x.1, y.1))
    }

    pub fn at(&mut self, v: Vec2) -> (Arc<Pixmap>, Vec2) {
        let (whole, part) = Sheet::part(v);
        if part == (0, 0) {
            return (self.flat.clone(), whole - self.pad);
        }
        if self.now.as_ref().is_none_or(|n| n.0 != part) {
            let old = self.now.take().and_then(|n| Arc::into_inner(n.1)).unwrap_or_else(|| Pixmap::new(self.flat.width(), self.flat.height()));
            self.now = Some((part, Arc::new(nudge(&self.flat, old, part))));
        }
        (self.now.as_ref().map_or(&self.flat, |n| &n.1).clone(), whole - self.pad)
    }
}

fn nudge(src: &Pixmap, mut out: Pixmap, (x, y): (u8, u8)) -> Pixmap {
    out.data_as_u8_slice_mut().copy_from_slice(src.data_as_u8_slice());
    out.set_may_have_transparency(src.may_have_transparency());
    let line = src.width() as usize * 4;
    let blend = |o: &mut [u8], a: &[u8], b: &[u8], k: u16| o.iter_mut().zip(a).zip(b).for_each(|((o, a), b)| *o = ((*a as u16 * k + *b as u16 * (8 - k) + 4) >> 3) as u8);
    if x > 0 {
        for (o, s) in out.data_as_u8_slice_mut().chunks_exact_mut(line).zip(src.data_as_u8_slice().chunks_exact(line)) {
            blend(&mut o[4..], &s[..line - 4], &s[4..], x as u16);
        }
    }
    if y > 0 {
        let all = out.data_as_u8_slice_mut();
        for i in (1..src.height() as usize).rev() {
            let (above, row) = all[(i - 1) * line..(i + 1) * line].split_at_mut(line);
            row.iter_mut().zip(above).for_each(|(o, a)| *o = ((*a as u16 * y as u16 + *o as u16 * (8 - y as u16) + 4) >> 3) as u8);
        }
    }
    out
}

type Kept = VecDeque<(u64, [u16; 4], Arc<Pixmap>)>;
static SCALED: Mutex<Kept> = Mutex::new(VecDeque::new());
static ROOM: AtomicUsize = AtomicUsize::new(48 << 20);

pub fn room() -> usize {
    ROOM.load(Ordering::Relaxed)
}

pub fn held() -> usize {
    let scaled = SCALED.lock().map_or(0, |l| l.iter().map(|x| x.2.data().len() * 4).sum::<usize>());
    let bases = BASES.lock().map_or(0, |l| l.iter().map(|x| x.1.data().len() * 4).sum::<usize>());
    scaled + bases + crate::draw::flats()
}

pub fn shrink(bytes: usize) {
    ROOM.store(bytes, Ordering::Relaxed);
    if let Ok(mut l) = SCALED.lock() {
        trim(&mut l);
    }
    if bytes == 0 && let Ok(mut l) = BASES.lock() {
        l.clear();
    }
}

fn trim(l: &mut Kept) {
    while l.len() > 1 && l.iter().map(|x| x.2.data().len() * 4).sum::<usize>() > room() {
        l.pop_front();
    }
}

pub fn scaled(src: &Pixmap, look: (u64, usize), m: &Affine, seen: Rect) -> Option<(Arc<Pixmap>, Point)> {
    let c = m.as_coeffs();
    if c[1].abs() > 1e-9 || c[2].abs() > 1e-9 || c[0] < 1e-3 || c[3] < 1e-3 || seen.width() < 1.0 || seen.height() < 1.0 {
        return None;
    }
    let at = [seen.x0.floor() as u16, seen.y0.floor() as u16, seen.x1.ceil() as u16, seen.y1.ceil() as u16];
    let mut h = DefaultHasher::new();
    (look, c.map(f64::to_bits)).hash(&mut h);
    let key = h.finish();
    if let Some((_, r, p)) = SCALED.lock().ok()?.iter().find(|x| x.0 == key && x.1[0] <= at[0] && x.1[1] <= at[1] && x.1[2] >= at[2] && x.1[3] >= at[3]) {
        return Some((p.clone(), Point::new(r[0] as f64, r[1] as f64)));
    }
    let made = Arc::new(resize(src, [c[0], c[3], c[4], c[5]], at));
    keep(key, at, made.clone());
    Some((made, Point::new(at[0] as f64, at[1] as f64)))
}

pub fn forget() {
    if let Ok(mut l) = BASES.lock() {
        l.clear();
    }
    if let Ok(mut l) = SCALED.lock() {
        l.clear();
    }
}

fn shape(op: &Op) -> Option<u64> {
    let Op::Draw(Shape2::Shadow(r, round, blur, _), crate::draw::Paint::Solid(c), m, a) = op else { return None };
    let mut h = DefaultHasher::new();
    let k = m.as_coeffs();
    ([r.x0, r.y0, r.x1, r.y1].map(f64::to_bits), [*round, *blur, *a].map(f32::to_bits), c.components.map(f32::to_bits), [k[0], k[1], k[2], k[3]].map(whole)).hash(&mut h);
    Some(h.finish())
}

pub fn calm(shots: &mut [Shot], next: Option<&Shot>) {
    let mut seen: HashMap<u64, usize> = HashMap::new();
    for s in shots.iter().chain(next) {
        s.ops.iter().filter_map(shape).collect::<HashSet<u64>>().into_iter().for_each(|k| *seen.entry(k).or_default() += 1);
    }
    for op in shots.iter_mut().flat_map(|s| &mut s.ops) {
        let twice = shape(op).is_some_and(|k| seen.get(&k).is_some_and(|n| *n > 1));
        if let Op::Draw(Shape2::Shadow(_, _, _, calm), ..) = op {
            *calm = twice;
        }
    }
}

fn whole(v: f64) -> i64 {
    (v * 65536.0).round() as i64
}

pub fn shade(r: &Rect, round: f32, blur: f32, color: AlphaColor<Srgb>, m: &Affine, full: Rect) -> Option<(Arc<Pixmap>, Point)> {
    let c = m.as_coeffs();
    let grow = blur as f64 * 2.5;
    let area = m.transform_rect_bbox(r.abs().inflate(grow, grow)).inflate(2.0, 2.0);
    let soft = blur as f64 * (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
    if soft < 4.0 || !meets(&area, &full) || area.width() > full.width() * 1.5 || area.height() > full.height() * 1.5 {
        return None;
    }
    let fine = |v: f64| (v * 8.0).round() / 8.0;
    let snap = Vec2::new(fine(c[4]) - c[4], fine(c[5]) - c[5]);
    let m = Affine::translate(snap) * *m;
    let from = Point::new((area.x0 + snap.x).floor(), (area.y0 + snap.y).floor());
    let to = Point::new((area.x1 + snap.x).ceil(), (area.y1 + snap.y).ceil());
    let own = Affine::translate(-from.to_vec2()) * m;
    let bits = own.as_coeffs().map(whole);
    let own = Affine::new(bits.map(|v| v as f64 / 65536.0));
    let mut h = DefaultHasher::new();
    ("shade", bits, [r.x0, r.y0, r.x1, r.y1].map(f64::to_bits), [round, blur].map(f32::to_bits), color.components.map(f32::to_bits)).hash(&mut h);
    let key = h.finish();
    if let Some(x) = SCALED.lock().ok()?.iter().find(|x| x.0 == key) {
        return Some((x.2.clone(), from));
    }
    let (w, h) = ((to.x - from.x) as u16, (to.y - from.y) as u16);
    let mut cx = RenderContext::new(w, h);
    cx.set_transform(own);
    cx.set_paint(color);
    cx.fill_blurred_rounded_rect(r, round, blur);
    cx.flush();
    let mut map = Pixmap::new(w, h);
    cx.render(&mut map, &mut Resources::new());
    let made = Arc::new(map);
    keep(key, [0, 0, w, h], made.clone());
    Some((made, from))
}

fn keep(key: u64, at: [u16; 4], made: Arc<Pixmap>) {
    if let Ok(mut l) = SCALED.lock() {
        l.push_back((key, at, made));
        trim(&mut l);
    }
}

fn pull(from: f64, scale: f64, size: usize, a: u16, b: u16) -> Vec<([usize; 4], [f32; 4])> {
    (a..b)
        .map(|i| {
            let p = ((i as f64 + 0.5 - from) / scale) as f32 + 0.5;
            let base = p.floor();
            let f = p - base;
            let at = [-2.0f32, -1.0, 0.0, 1.0].map(|k| (base + k).clamp(0.0, size as f32 - 1.0) as usize);
            let (s, t) = (1.0 / 18.0, 1.0 / 3.0);
            let w = [
                s + f * (-0.5 + f * (0.5 + t - f * 7.0 / 18.0)),
                16.0 / 18.0 + f * f * (-2.0 + f * 7.0 / 6.0),
                s + f * (0.5 + f * (1.5 - f * 7.0 / 6.0)),
                f * f * (-t + f * 7.0 / 18.0),
            ];
            (at, w)
        })
        .collect()
}

fn resize(src: &Pixmap, [sx, sy, tx, ty]: [f64; 4], at: [u16; 4]) -> Pixmap {
    let (sw, sh) = (src.width() as usize, src.height() as usize);
    let (w, h) = ((at[2] - at[0]).max(1), (at[3] - at[1]).max(1));
    let across = pull(tx, sx, sw, at[0], at[0] + w);
    let down = pull(ty, sy, sh, at[1], at[1] + h);
    let (first, last) = across.iter().fold((usize::MAX, 0), |(a, b), (i, _)| (a.min(i[0]), b.max(i[3])));
    let across: Vec<([usize; 4], [f32; 4])> = across.into_iter().map(|(i, w)| (i.map(|v| v - first), w)).collect();
    let bytes = src.data_as_u8_slice();
    let mut wide = vec![[0.0f32; 4]; last - first + 1];
    let mut lines: Vec<(usize, Vec<[f32; 4]>)> = (0..5).map(|_| (usize::MAX, vec![[0.0; 4]; w as usize])).collect();
    let mut out = Pixmap::new(w, h);
    for (row, (rows, k)) in out.data_as_u8_slice_mut().chunks_exact_mut(w as usize * 4).zip(&down) {
        for y in rows {
            if lines.iter().any(|l| l.0 == *y) {
                continue;
            }
            let Some(free) = lines.iter().position(|l| !rows.contains(&l.0)) else { continue };
            let from = (y * sw + first) * 4;
            for (o, p) in wide.iter_mut().zip(bytes[from..].as_chunks::<4>().0) {
                *o = [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32];
            }
            lines[free].0 = *y;
            for (o, (i, k)) in lines[free].1.iter_mut().zip(&across) {
                let (a, b, c, d) = (wide[i[0]], wide[i[1]], wide[i[2]], wide[i[3]]);
                *o = [0, 1, 2, 3].map(|n| a[n] * k[0] + b[n] * k[1] + c[n] * k[2] + d[n] * k[3]);
            }
        }
        let line = |y: usize| lines.iter().find(|l| l.0 == y).map_or(&lines[0].1, |l| &l.1);
        let [a, b, c, d] = rows.map(line);
        for ((((o, a), b), c), d) in row.as_chunks_mut::<4>().0.iter_mut().zip(a).zip(b).zip(c).zip(d) {
            let v = [0, 1, 2, 3].map(|n| a[n] * k[0] + b[n] * k[1] + c[n] * k[2] + d[n] * k[3]);
            let top = v[3].clamp(0.0, 255.0);
            *o = v.map(|x| (x.min(top).max(0.0) + 0.5) as i32 as u8);
        }
    }
    out.set_may_have_transparency(src.may_have_transparency());
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pixel_takes_all_of_its_colour_from_its_neighbours() {
        for (_, w) in super::pull(3.7, 1.31, 90, 0, 110) {
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{w:?}");
        }
    }

    #[test]
    fn only_a_clip_that_hides_nothing_is_left_out() {
        use super::*;
        let full = Rect::new(0.0, 0.0, 100.0, 100.0);
        let left = |p: vello_cpu::kurbo::BezPath| {
            let mut ops = vec![Op::Clip(p, Affine::IDENTITY), Op::Layer(1.0), Op::Pop, Op::Pop];
            loose(&mut ops, full);
            ops.len()
        };
        let wide = Rect::new(-1e5, -1e5, 1e5, 1e5).to_path(0.1);
        let mut hole = wide.clone();
        hole.extend(Rect::new(46.0, 40.0, 54.0, 60.0).to_path(0.1).reverse_subpaths());
        assert_eq!([left(wide), left(full.to_path(0.1)), left(hole), left(Rect::new(1.0, 0.0, 100.0, 100.0).to_path(0.1))], [2, 2, 4, 4]);
    }
}
