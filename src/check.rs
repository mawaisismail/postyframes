use std::collections::HashMap;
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
    pub hidden: Vec<(Id, Id, f64)>,
    pub crops: Vec<Crop>,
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
        let all = f.tight.iter().map(|l| past(l, &open)).fold([0.0f64; 4], |a, b| std::array::from_fn(|k| a[k].max(b[k])));
        let sides = all[0].max(all[1]) > letter * 0.3;
        let short = f.tight.iter().any(|l| {
            let p = past(l, &open);
            p[2] + p[3] > l.height() * 0.25
        });
        let worst = |b: &Rect| f.tight.iter().flat_map(|l| past(l, b)).fold(0.0, f64::max);
        let by = boxes.iter().max_by(|a, b| worst(&a.1).total_cmp(&worst(&b.1))).map_or(f.node, |b| b.0);
        out.push(Crop { id: (f.scene, f.node), by: (f.scene, by), lost: all, whole: f.ink.len() >= x.glyphs.len().min(parts) && !sides && !short, sides, seen: f.opacity });
        let cut = |all: &[Rect]| -> Vec<Rect> { all.iter().map(|r| r.intersect(open)).filter(|r| r.width() > 1.0 && r.height() > 1.0).collect() };
        let (ink, tight) = (cut(&f.ink), cut(&f.tight));
        (facts[i].ink, facts[i].tight) = (ink, tight);
    }
    out
}

fn cropped(film: &Film, all: &[Moment]) -> (std::collections::HashSet<Id>, Vec<Problem>) {
    let step = 1.0 / film.fps as f64;
    let mut held: BTreeMap<Id, (usize, usize, f64, f64, Option<Crop>)> = BTreeMap::new();
    for (i, m) in all.iter().enumerate() {
        for c in m.crops.iter().filter(|c| c.seen >= 0.5) {
            let e = held.entry(c.id).or_insert((0, 0, m.t, m.t, None));
            if c.whole {
                e.0 += 1;
                continue;
            }
            let calm = all.get(i + 1).and_then(|n| n.crops.iter().find(|d| d.id == c.id)).is_some_and(|d| c.lost.iter().zip(&d.lost).all(|(a, b)| (a - b).abs() < 0.8));
            if calm {
                (e.2, e.3) = (if e.1 == 0 { m.t } else { e.2 }, m.t + step);
                e.1 += 1;
                e.4 = Some(c.clone());
            }
        }
    }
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

pub fn moments(film: &Film) -> Vec<Moment> {
    let n = (film.dur * film.fps as f64).round() as usize;
    (0..n)
        .into_par_iter()
        .map(|f| {
            let t = f as f64 / film.fps as f64;
            let mut s = shot(film, t);
            let crops = crop(film, &mut s.facts);
            let i = film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0);
            let mixing = t < film.scenes[i].start + film.scenes[i].over;
            let buried = s.facts.iter().filter_map(|f| f.buried.and_then(|b| s.facts.get(b)).map(|g| ((f.scene, f.node), (g.scene, g.node)))).collect();
            let hidden = s.facts.iter().filter_map(|f| f.hidden.and_then(|(b, p)| s.facts.get(b).map(|g| ((f.scene, f.node), (g.scene, g.node), p)))).collect();
            Moment { t, mixing, lens: s.lens.is_some(), look: crate::draw::fingerprint(&s.ops), buried, hidden, crops, facts: s.facts.into_iter().filter(|f| f.buried.is_none()).collect() }
        })
        .collect()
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
    from: f64,
    to: f64,
    size: f64,
    cut: f64,
    by: f64,
    near: f64,
    tight: f64,
    calm: Option<f64>,
}

struct Seen {
    from: f64,
    to: f64,
    frames: usize,
    size: f64,
}

fn luminance(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

pub fn check(film: &Film) -> Vec<Problem> {
    let all = moments(film);
    let step = 1.0 / film.fps as f64;
    let (w, h) = (film.w as f64, film.h as f64);
    let node = |id: Id| &film.scenes[id.0].nodes[id.1];
    let name = |id: Id| node(id).label.clone();
    let mut out: Vec<Problem> = film.notes.clone();
    let mut hits: BTreeMap<(u8, Id, Id), Seen> = BTreeMap::new();
    let (inside, cuts) = cropped(film, &all);
    out.extend(cuts);
    let mut shown: BTreeMap<Id, (f64, f64, f64, f64, usize)> = BTreeMap::new();
    let mut rests: BTreeMap<Id, Vec<f64>> = BTreeMap::new();
    let mut hit = |kind: u8, a: Id, b: Id, t: f64, size: f64| {
        let e = hits.entry((kind, a, b)).or_insert(Seen { from: t, to: t, frames: 0, size: 0.0 });
        (e.to, e.frames, e.size) = (t + step, e.frames + 1, e.size.max(size));
    };
    let mut faint: BTreeMap<Id, (f64, f64)> = BTreeMap::new();
    for m in &all {
        for f in m.facts.iter().filter(|f| f.opacity < 0.5 && f.opacity >= 0.01 && f.ink.iter().any(|r| area(r.intersect(Rect::new(0.0, 0.0, w, h))) > 1.0)) {
            let e = faint.entry((f.scene, f.node)).or_insert((0.0, m.t));
            if f.opacity > e.0 + 1e-6 {
                *e = (f.opacity, m.t);
            }
        }
    }
    for (i, m) in all.iter().enumerate() {
        let next = all.get(i + 1);
        if m.lens && !m.mixing {
            for (si, s) in film.scenes.iter().enumerate() {
                let Some(crate::film::Aim::Node(n)) = s.looks.iter().take_while(|k| m.t - s.start >= k.at + k.time).last().and_then(|k| k.aim) else { continue };
                let Some(f) = m.facts.iter().find(|f| f.scene == si && f.node == n && f.opacity > 0.4) else { continue };
                let cut = (-f.rect.x0).max(-f.rect.y0).max(f.rect.x1 - w).max(f.rect.y1 - h);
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
            let rest = !m.mixing && still(f, next.and_then(|n| n.facts.iter().find(|g| (g.scene, g.node) == id)));
            let e = shown.entry(id).or_insert((m.t, m.t, f64::INFINITY, 0.0, 0));
            e.1 = m.t + step;
            let parts = x.glyphs.iter().map(|g| (g.span, if x.split { g.part } else { 0 })).collect::<std::collections::HashSet<_>>().len();
            if f.ink.len() >= x.glyphs.len().min(parts) {
                let small = x.glyphs.iter().map(|g| g.size as f64).fold(f64::INFINITY, f64::min) * f.scale;
                (e.2, e.4) = (e.2.min(small), e.4 + 1);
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
            }
            let line = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            let s = &film.scenes[f.scene];
            for n in s.nodes.iter().filter(|n| n.quiet) {
                let Kind::Drawing(d) = &n.kind else { continue };
                if d.groups.iter().all(|g| g.moves.is_empty()) || !m.facts.iter().any(|g| g.scene == f.scene && g.opacity > 0.4 && std::ptr::eq(node((g.scene, g.node)), n)) {
                    continue;
                }
                let base = crate::vector::fit(d.view, n.rect);
                let crosses = d.pieces.iter().filter(|p| p.groups.iter().any(|g| !d.groups[*g].moves.is_empty())).any(|p| {
                    let at = p.groups.iter().fold(base, |a, g| a * d.groups[*g].place * crate::draw::pose(&d.groups[*g].style, &d.groups[*g].moves, m.t - s.start, d.groups[*g].area).at);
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
                if area(over) > area(ink) * 0.35 && out > half * 0.25 {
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
                    let low = f.tight.iter().map(|r| r.y1).fold(ink.y0, f64::max);
                    let high = g.tight.iter().map(|r| r.y0).fold(b.y1, f64::min);
                    let gap = if b.center().y > ink.center().y { (high - low).min((b.y0 - ink.y1).max(0.0)) } else { f64::MAX };
                    if side > 0.2 * ink.width().min(b.width()) && gap < letter.min(size) * 0.12 && letter.max(size) > letter.min(size) * 1.2 && letter.min(size) > h.min(w) * 0.05 {
                        hit(8, id, other, m.t, gap.max(0.0));
                    }
                }
                let both = match (&f.flat, &g.flat) {
                    (Some(a), Some(b)) if a.0 == b.0 => shared(&a.1, &b.1),
                    _ => shared(&f.tight, &g.tight),
                };
                if area(both) > 0.0 && id < other {
                    hit(3, id, other, m.t, both.height().min(both.width()));
                } else if g.ink.is_empty() && g.solid && g.order > f.order {
                    let over = shared(&f.ink, &[g.shown]);
                    if area(over) > 0.12 * area(ink) {
                        hit(4, id, other, m.t, 100.0 * (area(over) / area(ink)).min(1.0));
                    }
                }
            }
        }
    }
    let said = |id: Id, piece: usize| match &node(id).kind {
        Kind::Drawing(d) => d.pieces.get(piece).and_then(|p| p.word.as_ref()).map_or(String::new(), |w| w.0.clone()),
        _ => String::new(),
    };
    let mut crossed: BTreeMap<(Id, usize, Id, usize), Seen> = BTreeMap::new();
    let mut lettered: BTreeMap<(Id, usize), Word> = BTreeMap::new();
    let mut close: BTreeMap<(Id, usize, Id, usize), Seen> = BTreeMap::new();
    let frame = Rect::new(0.0, 0.0, w, h);
    let calm = |i: usize, id: Id, piece: usize, r: Rect| all.get(i + 1).is_some_and(|n| n.facts.iter().filter(|f| (f.scene, f.node) == id).flat_map(|f| &f.words).any(|b| b.0 == piece && (b.1.x0 - r.x0).abs() < 1.5 && (b.1.y0 - r.y0).abs() < 1.5));
    for (i, m) in all.iter().enumerate().filter(|(_, m)| !m.mixing) {
        let words: Vec<(Id, usize, Rect, f64, f64, [vello_cpu::kurbo::Point; 4])> = m.facts.iter().filter(|f| !node((f.scene, f.node)).quiet).flat_map(|f| f.words.iter().map(move |w| ((f.scene, f.node), w.0, w.1, w.2, w.3, w.4))).collect();
        for (n, a) in words.iter().enumerate() {
            let rests = a.4 >= 0.6 && calm(i, a.0, a.1, a.2);
            if a.4 >= 0.6 {
                let e = lettered.entry((a.0, a.1)).or_insert(Word { from: m.t, size: f64::INFINITY, ..Default::default() });
                (e.to, e.size) = (m.t + step, if e.size.is_finite() { e.size.max(a.3) } else { a.3 });
                let cut = (-a.2.x0).max(-a.2.y0).max(a.2.x1 - w).max(a.2.y1 - h);
                let room = a.2.x0.min(w - a.2.x1).min(a.2.y0).min(h - a.2.y1);
                let least = if h > w * 1.2 { if a.2.x0.min(w - a.2.x1) < a.2.y0.min(h - a.2.y1) { w * 0.035 } else { h * 0.03 } } else { w.min(h) * 0.03 };
                if m.lens && !film.scenes[a.0.0].looks.is_empty() {
                } else if rests && cut > 3.0 && area(a.2.intersect(frame)) > area(a.2) * 0.15 {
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
    for ((id, piece), Word { from, to, size, cut, by, near, tight, calm }) in &lettered {
        let (one, place) = (said(*id, *piece), film.scenes[id.0].id.clone());
        let real = one.contains('{') || one.chars().filter(|c| c.is_alphanumeric()).count() >= 2;
        if let Some(t) = calm.filter(|_| real && !node(*id).quiet) {
            inked.push((*id, *piece, t));
        }
        if *cut >= 0.27 && real {
            out.push(Problem { error: true, code: "off-screen", text: format!("\"{one}\" in the drawing is cut off by the edge of the film by {by:.0} px"), place: place.clone(), time: Some((*from, *to)) });
        } else if *near >= 0.5 && real {
            out.push(Problem { error: false, code: "edge", text: format!("\"{one}\" in the drawing is {tight:.0} px too close to the edge of the film. Move it further in"), place: place.clone(), time: Some((*from, *to)) });
        }
        if to - from >= 0.3 && *size < w.min(h) * 0.055 && one.chars().any(char::is_alphanumeric) {
            let text = format!("\"{one}\" in the drawing is only {size:.0} px tall on a {w:.0} px wide film. Use at least {:.0} px", (w.min(h) * 0.06).ceil());
            out.push(Problem { error: false, code: "too-small", text, place, time: Some((*from, *to)) });
        }
    }
    for ((kind, a, b), s) in &hits {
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
            4 => (!brief, "covered", format!("{} is covered by {} ({:.0}%)", name(*a), name(*b), s.size)),
            7 | 8 | 9 if s.to - s.from < 0.4 => continue,
            10 if s.frames as f64 * step < 0.8 => continue,
            10 => (false, "off-screen", format!("{} is cut by the edge of the film for {:.1} s while the camera moves. Give it depth=\"0\" so it stays on the screen, or keep it inside what the camera shows", name(*a), s.frames as f64 * step)),
            9 => (true, "off-screen", format!("the camera follows {} but the edge of the film cuts it off by {:.0} px, because it is too close to the edge of the scene. Move it and its path further in, or use a smaller zoom", name(*a), s.size)),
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
    for (id, (from, to, size, _, _)) in &shown {
        let place = film.scenes[id.0].id.clone();
        let Kind::Text(x) = &node(*id).kind else { continue };
        if node(*id).quiet {
            continue;
        }
        let words = x.words.split_whitespace().count();
        let need = 0.35 + words as f64 * 0.21;
        let caption = node(*id).parents.iter().any(|p| film.scenes[id.0].nodes[*p].label == ".pf-caps");
        if to - from + 1e-6 < need && !caption {
            let text = format!("{} has {words} words but is readable for only {:.1} s. It needs about {need:.1} s", name(*id), to - from);
            out.push(Problem { error: false, code: "too-fast", text, place: place.clone(), time: Some((*from, *to)) });
        }
        let least = if words > 1 && x.words.chars().any(char::is_lowercase) && to - from < film.dur * 0.9 && !caption { 0.043 } else { 0.033 };
        if size.is_finite() && *size < w.min(h) * least {
            let text = format!("{} is only {size:.0} px tall on a {w:.0} px wide film. Use at least {:.0} px", name(*id), (w.min(h) * (least + 0.004)).ceil());
            out.push(Problem { error: false, code: "too-small", text, place, time: Some((*from, *to)) });
        }
    }
    for (i, s) in film.scenes.iter().enumerate().skip(1) {
        if s.over <= 0.0 {
            continue;
        }
        let at = s.start + s.over * 0.8;
        let Some(m) = all.iter().find(|m| m.t >= at) else { continue };
        let there = m.facts.iter().filter(|f| f.scene == i && f.opacity > 0.5).any(|f| {
            let inked: f64 = f.ink.iter().chain(&f.drawn).map(|r| area(r.intersect(Rect::new(0.0, 0.0, w, h)))).sum();
            inked > w * h * 0.01 || f.solid && f.node != 0 && area(f.shown) > w * h * 0.01 && area(f.shown) < w * h * 0.9
        });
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
                if a.delay >= s.dur {
                    let text = format!("{}: \"{}\" starts at {:.1} s but the scene ends at {:.1} s", n.label, a.name, a.delay, s.dur);
                    out.push(Problem { error: true, code: "never-plays", text, place: s.id.clone(), time: None });
                }
            }
        }
        if let Some(n) = s.nodes.iter().enumerate().find(|(j, n)| matches!(n.kind, Kind::Text(_)) && !n.quiet && !shown.contains_key(&(i, *j)) && !inside.contains(&(i, *j)) && !s.nodes.iter().enumerate().any(|(k, o)| k != *j && o.label == n.label && shown.contains_key(&(i, k)))) {
            let over = all.iter().flat_map(|m| &m.buried).find(|b| b.0 == (i, n.0)).map(|b| b.1);
            let (code, text) = over.map_or_else(|| ("never-seen", format!("{} is never visible", n.1.label)), |b| ("covered", format!("{} is never visible, because {} covers it", n.1.label, name(b))));
            let dim = faint.get(&(i, n.0));
            let (code, text) = dim.map_or((code, text), |(o, t)| ("too-faint", format!("{} is on screen but too faint to read: its opacity is never above {:.2} (at {t:.1} s), and words need at least 0.50. Raise the opacity in its style or animation, and of what holds it. If it is only decoration, add the word decorative to its tag", n.1.label, (o * 100.0).floor() / 100.0)));
            out.push(Problem { error: true, code, text, place: s.id.clone(), time: dim.map(|d| (d.1, d.1)) });
        }
    }
    let first = all.iter().find(|m| m.facts.iter().any(|f| f.node > 0 && f.opacity > 0.5 && (!f.ink.is_empty() || matches!(node((f.scene, f.node)).kind, Kind::Image(..) | Kind::Clip(_) | Kind::Lottie(_) | Kind::Drawing(_)) || !node((f.scene, f.node)).style.fills.is_empty())));
    let t = first.map_or(film.dur, |m| m.t);
    if t > 0.35 {
        out.push(Problem { error: false, code: "slow-start", text: format!("nothing is on screen for the first {t:.1} s. People scroll past an empty start"), place: film.scenes[0].id.clone(), time: Some((0.0, t)) });
    }
    let visible = |f: &crate::draw::Fact| f.node > 0 && f.opacity > 0.3 && (!f.ink.is_empty() || matches!(node((f.scene, f.node)).kind, Kind::Image(..) | Kind::Clip(_) | Kind::Lottie(_)) || (matches!(node((f.scene, f.node)).kind, Kind::Drawing(_)) && f.drawn.iter().any(|r| r.area() > 4.0 && r.area() < w * h * 0.8)) || !node((f.scene, f.node)).style.fills.is_empty());
    let parts = |f: &crate::draw::Fact| -> Vec<Rect> {
        match &node((f.scene, f.node)).kind {
            Kind::Drawing(_) => f.drawn.clone(),
            Kind::Clip(c) if c.spots.is_some() => f.drawn.clone(),
            _ => vec![f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect)],
        }
    };
    let staged = |m: &Moment| m.facts.iter().any(|f| f.opacity > 0.3 && !f.props.is_empty() && f.drawn.iter().any(|r| area(*r) >= w * h * 0.8));
    let dark = all.iter().take_while(|m| !m.facts.iter().any(visible)).count() as f64 / film.fps as f64;
    if film.dur > 3.0 && dark > 0.0 {
        out.push(Problem { error: false, code: "frame-zero", text: "the very first frame is empty. It is the cover people see before the film plays: have the main thing there at 0 s, large (no entrance on it, or start the entrance already half done with a negative delay). Words come when the brief says: do not move them earlier for this".into(), place: film.scenes[0].id.clone(), time: Some((0.0, 0.03)) });
    }
    let mut blank: Option<f64> = None;
    for m in &all {
        let empty = !m.facts.iter().any(visible);
        if empty && blank.is_none() {
            blank = Some(m.t);
        }
        if let Some(t) = blank.filter(|_| !empty) {
            blank = None;
            if t > 0.0 && m.t - t > 0.25 {
                let place = film.scenes[m.facts.first().map_or(0, |f| f.scene)].id.clone();
                out.push(Problem { error: false, code: "blank", text: format!("the frame is empty for {:.1} s. Start the next thing earlier, or keep something on screen", m.t - t), place, time: Some((t, m.t)) });
            }
        }
    }
    if let Some(m) = all.iter().find(|m| m.t >= 0.3) {
        let full = Rect::new(0.0, 0.0, w, h);
        let (mut words, mut picture) = (0.0, 0.0);
        for f in m.facts.iter().filter(|f| visible(f)) {
            let sum: f64 = parts(f).iter().map(|r| area(r.intersect(full))).filter(|a| *a < w * h * 0.8).sum();
            let props = f.props.iter().map(|p| area(p.2)).filter(|a| *a < w * h * 0.8).fold(0.0, f64::max);
            if f.ink.is_empty() { picture += sum.max(props) } else { words += sum }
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
    let mut over3d: BTreeMap<Id, (usize, f64, f64, f64, String)> = BTreeMap::new();
    let mut bars: BTreeMap<usize, (usize, f64, f64, bool)> = BTreeMap::new();
    let mut cut3d: BTreeMap<(Id, usize), (usize, f64, f64, f64, Rect)> = BTreeMap::new();
    for m in &all {
        let mut solid: Vec<(Rect, &str)> = vec![];
        let mut known: Vec<(Rect, &str)> = vec![];
        for f in m.facts.iter().filter(|f| f.opacity > 0.3) {
            let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &node((f.scene, f.node)).kind else { continue };
            for (i, full, seen) in &f.props {
                let (name, named) = &s.names[*i];
                if !named {
                    if seen.width() > 1.0 && seen.height() > 1.0 && area(*seen) < w * h * 0.6 {
                        solid.push((*seen, name));
                    }
                    continue;
                }
                if seen.width() > 1.0 && seen.height() > 1.0 && area(*seen) < w * h * 0.6 {
                    known.push((*seen, name));
                }
                let share = area(*seen) / area(*full).max(1.0);
                if share > 0.2 && share < 0.9 && area(*full) < w * h * 1.5 {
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
        if solid.is_empty() && known.is_empty() {
            continue;
        }
        for f in m.facts.iter().filter(|f| f.node > 0 && f.opacity > 0.5 && !f.ink.is_empty() && matches!(node((f.scene, f.node)).kind, Kind::Text(_))) {
            let ink: f64 = f.ink.iter().map(|r| r.area()).sum();
            if m.facts.iter().any(|p| p.order <= f.order && p.solid && p.opacity > 0.9 && m.facts.iter().any(|c| !c.props.is_empty() && c.order < p.order) && f.ink.iter().all(|r| area(r.intersect(p.rect)) > r.area() * 0.95)) {
                continue;
            }
            let behind = |b: &&(Rect, &str)| f.ink.iter().map(|r| area(r.intersect(b.0))).sum::<f64>() < ink * 0.98 || area(b.0) < f.ink.iter().copied().reduce(|a, b| a.union(b)).map_or(0.0, area) * 2.0;
            let solid: Vec<_> = solid.iter().filter(behind).copied().collect();
            let known: Vec<_> = known.iter().filter(behind).copied().collect();
            let hit: f64 = f.ink.iter().map(|r| solid.iter().map(|b| area(r.intersect(b.0))).sum::<f64>().min(r.area())).sum();
            let most = |b: &(Rect, &str)| f.ink.iter().map(|r| area(r.intersect(b.0))).sum::<f64>();
            let worst = known.iter().max_by(|a, b| most(a).total_cmp(&most(b)).then(area(b.0).total_cmp(&area(a.0))));
            let own = worst.map_or(0.0, most);
            if ink > 0.0 && (hit / ink > 0.2 || own / ink > 0.12) {
                let who = solid.iter().chain(worst).max_by(|a, b| most(a).total_cmp(&most(b))).map_or(String::new(), |b| b.1.to_string());
                let hit = hit.max(own);
                let e = over3d.entry((f.scene, f.node)).or_insert((0, m.t, m.t, 0.0, String::new()));
                e.0 += 1;
                e.2 = m.t;
                if hit / ink > e.3 {
                    (e.3, e.4) = (hit / ink, who);
                }
            }
        }
    }
    for (scene, (n, a, b, bar)) in bars {
        if n as f64 / film.fps as f64 >= 1.0 {
            let what = if bar { "a solid bar behind the words covers part of the 3D scene" } else { "the 3D scene stops where the words begin" };
            out.push(Problem { error: false, code: "bar-over-3d", text: format!("{what}, so the film looks like a slide with a title strip. Let the <world> fill the whole frame (inset: 0px), take the bar away and set the words on the scene's own calm wall, sky or background, with <shot clear=\"top 30%\"/> to keep that part free"), place: film.scenes[scene].id.clone(), time: Some((a, b)) });
        }
    }
    for (id, (n, a, b, share, who)) in over3d {
        if n as f64 / film.fps as f64 >= 0.3 {
            out.push(Problem { error: false, code: "words-over-3d", text: format!("{} sits over the 3D object {who} ({:.0}% of its letters) for {:.1} s. Words on a shiny or busy object are hard to read and look unfinished: give them clear space beside or above it. <shot clear=\"top 30%\"/> places the camera so that part stays free. Keep the scene's colours as the brief asks: do not darken or tint the whole scene to make words readable", node(id).label, share * 100.0, n as f64 / film.fps as f64), place: film.scenes[id.0].id.clone(), time: Some((a, b)) });
        }
    }
    out.extend(crate::lens::problems(film));
    let whole: Vec<(Id, usize)> = cut3d.keys().copied().collect();
    for ((id, i), (n, a, b, share, r)) in cut3d {
        let Kind::Clip(crate::clip::Clip { spots: Some(s), .. }) = &node(id).kind else { continue };
        if whole.iter().any(|(o, k)| *o == id && *k != i && s.names[i].0.strip_prefix(s.names[*k].0.as_str()).is_some_and(|r| r.starts_with('-'))) {
            continue;
        }
        if n as f64 / film.fps as f64 >= 1.0 {
            let sides: Vec<&str> = [(r.x0 < 0.0, "left"), (r.x1 > w, "right"), (r.y0 < 0.0, "top"), (r.y1 > h, "bottom")].iter().filter(|x| x.0).map(|x| x.1).collect();
            if sides.is_empty() {
                continue;
            }
            out.push(Problem { error: false, code: "cut-3d", text: format!("{} is cut off by the {} edge for {:.1} s (at worst only {:.0}% of it shows). <shot on=\"{}\"/> keeps it whole in the picture", s.names[i].0, sides.join(" and "), n as f64 / film.fps as f64, share * 100.0, s.names[i].0), place: film.scenes[id.0].id.clone(), time: Some((a, b)) });
        }
    }
    let mut arriving: HashMap<Id, (Rect, usize, f64)> = HashMap::new();
    let mut settled: HashMap<Id, bool> = HashMap::new();
    let mut stood: HashMap<Id, Rect> = HashMap::new();
    let mut lively = vec![false; film.scenes.len()];
    for m in all.iter().filter(|m| !m.mixing) {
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
    for (i, s) in film.scenes.iter().enumerate() {
        let came: Vec<bool> = arriving.keys().filter(|id| id.0 == i).filter_map(|id| settled.get(id).copied()).collect();
        let flat = came.iter().filter(|x| !**x).count();
        if came.len() >= 3 && flat * 5 >= came.len() * 4 && !lively[i] && s.looks.is_empty() {
            out.push(Problem { error: false, code: "only-fades", text: format!("{flat} of {} things in this scene only fade in. Let them move: rise or slide in, grow (pop), draw themselves (draw), fly along a path, or count up", came.len()), place: s.id.clone(), time: Some((s.start, s.start + s.dur)) });
        }
    }
    let mut hollow: Option<(f64, f64)> = None;
    let mut hangs: Option<(f64, f64, bool)> = None;
    for m in all.iter().map(Some).chain([None]) {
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
            (Some(_), Some((t, g, low))) if tilt != 0.0 && (tilt > 0.0) == low => hangs = Some((t, g.max(tilt.abs()), low)),
            (m, Some((t, g, low))) => {
                hangs = None;
                let end = m.map_or(film.dur, |m| m.t);
                if end - t > 2.5 {
                    let place = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                    out.push(Problem { error: false, code: "lopsided", text: format!("everything sits at the {} and the {} {:.0}% of the frame stays empty for {:.1} s. Make the drawing bigger until it fills that part, or centre the whole group", if low { "top" } else { "bottom" }, if low { "lower" } else { "upper" }, g * 100.0, end - t), place, time: Some((t, end)) });
                }
            }
            _ => {}
        }
        match (m, hollow) {
            (Some(m), None) if gap > h * 0.38 => hollow = Some((m.t, gap)),
            (Some(_), Some((t, g))) if gap > h * 0.38 => hollow = Some((t, g.max(gap))),
            (m, Some((t, g))) => {
                hollow = None;
                let end = m.map_or(film.dur, |m| m.t);
                if end - t > 1.4 {
                    let place = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                    out.push(Problem { error: false, code: "hollow", text: format!("{:.0}% of the height stays empty in one block for {:.1} s. Make the drawing bigger, or move things together", g / h * 100.0, end - t), place, time: Some((t, end)) });
                }
            }
            _ => {}
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        let full = Rect::new(0.0, 0.0, w, h);
        let mut best: (f64, f64, f64) = (0.0, 0.0, 0.0);
        for m in all.iter().filter(|m| !m.mixing) {
            if staged(m) && m.facts.iter().any(|f| f.scene == i) {
                best.0 = 1.0;
            }
            let used = m.facts.iter().filter(|f| f.scene == i && visible(f)).flat_map(|f| parts(f)).map(|r| r.intersect(full)).filter(|r| area(*r) > 0.0 && area(*r) < w * h * 0.8).reduce(|a, b| a.union(b));
            if let Some(r) = used {
                let k = (r.height() / h).min(1.0).max(if w > h * 1.2 { r.width() / w * 0.7 } else { 0.0 });
                if k > best.0 {
                    best = (k, m.t, r.width() / w);
                }
            }
        }
        let close = i > 0 && i + 1 == film.scenes.len() && s.dur < 4.0;
        if best.0 > 0.0 && best.0 < 0.42 && !close {
            out.push(Problem { error: false, code: "small", text: format!("the content fills only {:.0}% of the frame's height. Make the main thing bigger, or add a drawing that shows it", best.0 * 100.0), place: s.id.clone(), time: Some((best.1, best.1)) });
        }
    }
    let mut from = 0;
    for i in 1..=all.len() {
        if i == all.len() || all[i].look != all[from].look {
            let d = (i - from) as f64 * step;
            if d > 2.2 {
                let t = all[from].t;
                let s = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).map_or(String::new(), |s| s.id.clone());
                out.push(Problem { error: d >= 3.0, code: "dead-time", text: format!("nothing moves for {d:.1} s. Give the scene camera=\"1.06\" for a slow drift, let the drawing keep doing something, or shorten the scene"), place: s, time: Some((t, t + d)) });
            }
            from = i;
        }
    }
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Drawing(d) = &n.kind else { continue };
            let k = (n.rect.width() / d.view.width()).min(n.rect.height() / d.view.height());
            if let Some((t, size)) = d.labels.iter().map(|l| (&l.0, l.1 * k)).filter(|l| l.1 < w.min(h) * 0.03).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|_| !n.quiet) {
                out.push(Problem { error: false, code: "too-small", text: format!("the text \"{t}\" in {} is only {size:.0} px tall. Use at least {:.0} px, so font-size {:.0} in this drawing", n.label, (w.min(h) * 0.037).ceil(), (w.min(h) * 0.037 / k).ceil()), place: s.id.clone(), time: Some((s.start, s.start + s.dur)) });
            }
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        let big = |f: &&Fact| f.scene == i && f.opacity > 0.5 && match &node((f.scene, f.node)).kind { Kind::Drawing(d) => !d.photo, Kind::Lottie(_) | Kind::Clip(_) => true, _ => false } && !node((f.scene, f.node)).quiet && area(f.rect) > w * h * 0.1;
        let mut still: Option<(usize, f64, f64)> = None;
        let mut worst: Option<(usize, f64, f64)> = None;
        for p in all.windows(2) {
            let Some(f) = p[0].facts.iter().filter(big).max_by(|a, b| area(a.rect).total_cmp(&area(b.rect))) else {
                still = None;
                continue;
            };
            let same = p[1].facts.iter().any(|g| (g.scene, g.node) == (f.scene, f.node) && g.look == f.look);
            still = match (same, still) {
                (true, Some((n, a, _))) if n == f.node => Some((n, a, p[1].t)),
                (true, _) => Some((f.node, p[0].t, p[1].t)),
                _ => None,
            };
            if let Some(x) = still.filter(|x| worst.is_none_or(|y| x.2 - x.1 > y.2 - y.1)) {
                worst = Some(x);
            }
        }
        if let Some((n, a, b)) = worst.filter(|x| x.2 - x.1 > 2.5) {
            out.push(Problem { error: b - a >= 5.0, code: "drawing-still", text: format!("{} does not change for {:.1} s while the film goes on. Let it show what the words say, or move a part of it", s.nodes[n].label, b - a), place: s.id.clone(), time: Some((a, b)) });
        }
    }
    if let Some(m) = all.iter().rev().find(|m| m.t < film.dur - 0.3 && !m.mixing).filter(|_| film.dur > 4.0) {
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
    out.extend(contrast(film, &shown, &inked));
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
    for pair in film.scenes.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let ground = |s: &crate::film::Scene| s.nodes.first().map(|n| n.style.fills.clone()).unwrap_or_default();
        let carried = b.nodes.iter().filter_map(|n| n.join.as_ref()).any(|j| a.nodes.iter().any(|n| n.join.as_ref() == Some(j)));
        if matches!(b.enter, crate::film::Enter::Cut) && ground(a) != ground(b) && b.dur > 0.5 && !carried {
            out.push(Problem { error: false, code: "hard-cut", text: format!("scene \"{}\" jumps in on a new background with a plain cut. Let it come out of the picture: enter=\"open #thing 0.6s\" (a circle grows from it), or wipe, push or zoom", b.id), place: b.id.clone(), time: Some((b.start, b.start)) });
        }
    }
    out.sort_by(|a, b| b.error.cmp(&a.error).then(a.time.map_or(0.0, |t| t.0).total_cmp(&b.time.map_or(0.0, |t| t.0))));
    out
}

fn centred(film: &Film, all: &[Moment]) -> Vec<Problem> {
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
            let seen = all.iter().find(|m| m.facts.iter().any(|f| (f.scene, f.node) == (i, j) && f.opacity > 0.5));
            if let Some(m) = seen.filter(|_| d.x.abs().max(d.y.abs()) > side * 0.08) {
                out.push(Problem { error: false, code: "off-centre", text: format!("{} sits {:.0} px beside the middle of {}. Centre it with display: flex, align-items: center and justify-content: center", k.label, d.x.abs().max(d.y.abs()), n.label), place: s.id.clone(), time: Some((m.t, m.t)) });
            }
        }
    }
    out
}

fn contrast(film: &Film, shown: &BTreeMap<Id, (f64, f64, f64, f64, usize)>, inked: &[(Id, usize, f64)]) -> Vec<Problem> {
    let jobs: Vec<_> = shown.iter().filter(|(id, s)| s.3 > 0.0 && !film.scenes[id.0].nodes[id.1].quiet).collect();
    let mut times: BTreeMap<u64, (Vec<Id>, Vec<(Id, usize)>)> = BTreeMap::new();
    jobs.iter().for_each(|(id, s)| times.entry((s.3 * 1000.0) as u64).or_default().0.push(**id));
    inked.iter().for_each(|(id, piece, t)| times.entry((t * 1000.0) as u64).or_default().1.push((*id, *piece)));
    let times: Vec<_> = times.into_iter().collect();
    times
        .par_iter()
        .map_init(
            || Canvas::new(film),
            |c, (ms, (ids, words))| {
                let t = *ms as f64 / 1000.0;
                let mut s = shot(film, t);
                crop(film, &mut s.facts);
                let px = c.draw(&s.ops, false).to_vec();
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
                    let (mut sum, mut k) = ([0.0; 3], 0.0);
                    let ring = w.1.inflate(3.0, 3.0);
                    let spots = (0..24).flat_map(|i| {
                        let x = ring.x0 + ring.width() * (i as f64 + 0.5) / 24.0;
                        [(x, ring.y0), (x, ring.y1)]
                    });
                    let sides = (0..6).flat_map(|i| {
                        let y = ring.y0 + ring.height() * (i as f64 + 0.5) / 6.0;
                        [(ring.x0, y), (ring.x1, y)]
                    });
                    for (x, y) in spots.chain(sides) {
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
                    if k < 20.0 {
                        continue;
                    }
                    let back = sum.map(|v| v / k);
                    let a = ink.components[3] as f64 * w.3;
                    let (top, under) = (luminance(std::array::from_fn(|j| ink.components[j] as f64 * a + back[j] * (1.0 - a))), luminance(back));
                    let ratio = (top.max(under) + 0.05) / (top.min(under) + 0.05);
                    let need = if w.2 > film.w.min(film.h) as f64 * 0.05 { 3.0 } else { 4.5 };
                    if ratio < need - 0.05 {
                        let said = p.word.as_ref().map_or("", |x| x.0.as_str());
                        out.push(Problem { error: ratio < 2.0, code: "contrast", text: format!("\"{said}\" in the drawing is hard to read on its background (contrast {ratio:.1}, needs {need})"), place: film.scenes[id.0].id.clone(), time: Some((t, t)) });
                    }
                }
                for id in ids {
                    let n = &film.scenes[id.0].nodes[id.1];
                    let Some(f) = s.facts.iter().find(|f| (f.scene, f.node) == *id) else { continue };
                    let Kind::Text(x) = &n.kind else { continue };
                    let fill = n.style.fills.first();
                    let inks: Vec<_> = match fill {
                        Some(Fill::Linear(_, s) | Fill::Radial(.., s)) if n.style.clip_text => s.iter().map(|x| x.1).collect(),
                        _ => vec![f.color],
                    };
                    let (mut sum, mut k) = ([0.0; 3], 0.0);
                    for r in &f.ink {
                        for gy in 0..6 {
                            for gx in 0..24 {
                                let x = r.x0 + r.width() * (gx as f64 + 0.5) / 24.0;
                                let y = r.y0 + r.height() * (gy as f64 + 0.5) / 6.0;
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
                        }
                    }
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
                    if ratio < need - 0.05 {
                        out.push(Problem {
                            error: ratio < 2.0,
                            code: "contrast",
                            text: format!("{} is hard to read on its background (contrast {ratio:.1}, needs {need})", n.label),
                            place: film.scenes[id.0].id.clone(),
                            time: Some((t, t)),
                        });
                    }
                }
                out
            },
        )
        .flatten()
        .collect()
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
        let p = x.get(i).map_or_else(empty, |m| map(a, m));
        let q = y.get(i).map_or_else(empty, |m| map(b, m));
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

