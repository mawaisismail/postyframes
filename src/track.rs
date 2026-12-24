use crate::{
    draw,
    film::{Film, Kind, Move, Node},
    formula::Now,
    vector::{Alive, Drawing, Ink},
};
use rayon::prelude::*;
use vello_cpu::kurbo::{Affine, PathEl, Point, Rect, RoundedRect, Shape, flatten};

pub type P = [f64; 3];
type Cloud = Vec<P>;

pub const NEVER: f64 = 1e9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Who {
    Scene(usize),
    Node(usize, usize),
    Group(usize, usize, usize),
    Piece(usize, usize, usize),
    Prop(usize, usize, usize),
}

impl Who {
    pub fn scene(&self) -> usize {
        match *self {
            Who::Scene(s) | Who::Node(s, _) | Who::Group(s, ..) | Who::Piece(s, ..) | Who::Prop(s, ..) => s,
        }
    }
    pub fn solid(&self) -> bool {
        matches!(self, Who::Prop(..))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Go {
    pub from: f64,
    pub to: f64,
    pub land: f64,
    pub open: bool,
}

#[derive(Default)]
pub struct Life {
    pub goes: Vec<Go>,
    pub loops: Option<f64>,
}

struct Unit<'a> {
    spans: Vec<(f64, f64)>,
    at: Box<dyn Fn(f64) -> Cloud + 'a>,
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn long(a: P) -> f64 {
    dot(a, a).sqrt()
}

pub fn mid(c: &[P]) -> P {
    let (lo, hi) = bounds(c);
    [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0)
}

pub fn bounds(c: &[P]) -> (P, P) {
    c.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))))
}

fn nearest(simplex: &mut Vec<P>) -> P {
    let mut best: Option<(f64, P, usize)> = None;
    for set in 1usize..1 << simplex.len() {
        let on: Vec<P> = (0..simplex.len()).filter(|i| set >> i & 1 == 1).map(|i| simplex[i]).collect();
        let n = on.len() - 1;
        let side: Vec<P> = on[1..].iter().map(|p| sub(*p, on[0])).collect();
        let mut m = vec![vec![0.0; n + 1]; n];
        for i in 0..n {
            (0..n).for_each(|j| m[i][j] = dot(side[i], side[j]));
            m[i][n] = -dot(side[i], on[0]);
        }
        let mut sound = true;
        for i in 0..n {
            let k = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap_or(i);
            m.swap(i, k);
            if m[i][i].abs() < 1e-14 {
                sound = false;
                break;
            }
            for r in 0..n {
                if r != i {
                    let f = m[r][i] / m[i][i];
                    (i..=n).for_each(|c| m[r][c] -= f * m[i][c]);
                }
            }
        }
        if !sound {
            continue;
        }
        let k: Vec<f64> = (0..n).map(|i| m[i][n] / m[i][i]).collect();
        if k.iter().any(|v| *v < -1e-9) || k.iter().sum::<f64>() > 1.0 + 1e-9 {
            continue;
        }
        let v = [0, 1, 2].map(|c| on[0][c] + (0..n).map(|i| k[i] * side[i][c]).sum::<f64>());
        let d = dot(v, v);
        if best.is_none_or(|b| d < b.0 - 1e-15) {
            best = Some((d, v, set));
        }
    }
    let (_, v, set) = best.unwrap_or((0.0, [0.0; 3], 1));
    let mut i = 0;
    simplex.retain(|_| {
        i += 1;
        set >> (i - 1) & 1 == 1
    });
    v
}

fn apart(a: &[P], b: &[P]) -> P {
    let far = |c: &[P], d: P| c.iter().copied().max_by(|x, y| dot(*x, d).total_cmp(&dot(*y, d))).unwrap_or([0.0; 3]);
    let back = |v: P| v.map(|x| -x);
    let mut simplex = vec![sub(a[0], b[0])];
    let mut v = simplex[0];
    for _ in 0..60 {
        let size = dot(v, v);
        if size < 1e-12 {
            return [0.0; 3];
        }
        let w = sub(far(a, back(v)), far(b, v));
        if size - dot(v, w) <= 1e-7 * size + 1e-12 || simplex.contains(&w) {
            return v;
        }
        simplex.push(w);
        v = nearest(&mut simplex);
        if simplex.len() == 4 {
            return [0.0; 3];
        }
    }
    v
}

pub fn gap(a: &[Cloud], b: &[Cloud]) -> Option<(f64, P)> {
    let boxes = |c: &[Cloud]| c.iter().map(|c| bounds(c)).collect::<Vec<_>>();
    let (x, y) = (boxes(a), boxes(b));
    let mut pairs: Vec<(f64, usize, usize)> = (0..a.len()).flat_map(|i| (0..b.len()).map(move |j| (i, j))).map(|(i, j)| (long([0, 1, 2].map(|k| (x[i].0[k] - y[j].1[k]).max(y[j].0[k] - x[i].1[k]).max(0.0))), i, j)).collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f64, P)> = None;
    for (low, i, j) in pairs {
        if best.is_some_and(|b| low >= b.0) {
            break;
        }
        let v = apart(&a[i], &b[j]);
        if best.is_none_or(|b| long(v) < b.0) {
            best = Some((long(v), v.map(|x| -x)));
        }
    }
    best
}

fn named(n: &Node, id: &str) -> bool {
    n.label.split(' ').next() == Some(id)
}

pub fn find(film: &Film, id: &str, near: usize) -> Option<Who> {
    let order = (0..film.scenes.len()).filter(|s| *s <= near).rev().chain(near + 1..film.scenes.len());
    for s in order {
        for (i, n) in film.scenes[s].nodes.iter().enumerate() {
            if named(n, id) {
                return Some(if i == 0 { Who::Scene(s) } else { Who::Node(s, i) });
            }
            match &n.kind {
                Kind::Drawing(d) => {
                    if let Some(g) = d.groups.iter().position(|g| g.name == id) {
                        return Some(Who::Group(s, i, g));
                    }
                    if let Some(p) = d.ids.iter().find(|p| p.0 == id) {
                        return Some(Who::Piece(s, i, p.1));
                    }
                }
                Kind::Clip(c) => {
                    if let Some(k) = c.spots.as_ref().and_then(|x| x.names.iter().position(|p| p.1 && p.0 == id)) {
                        return Some(Who::Prop(s, i, k));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

pub fn names(film: &Film) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in film.scenes.iter().flat_map(|s| &s.nodes) {
        out.extend(n.label.split(' ').next().filter(|l| l.starts_with('#')).map(String::from));
        match &n.kind {
            Kind::Drawing(d) => out.extend(d.groups.iter().map(|g| g.name.clone()).chain(d.ids.iter().map(|i| i.0.clone())).filter(|l| l.starts_with('#'))),
            Kind::Clip(c) => out.extend(c.spots.iter().flat_map(|s| s.names.iter().filter(|p| p.1).map(|p| p.0.clone()))),
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|x| !x.starts_with("#pf-") && seen.insert(x.clone()));
    out
}

fn corners(r: Rect, m: Affine) -> Cloud {
    [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().map(|p| m * Point::new(p.0, p.1)).map(|p| [p.x, p.y, 0.0]).collect()
}

fn finite(moves: &[Move]) -> Vec<Move> {
    moves.iter().filter(|m| m.anim.name != "leave" && m.anim.count.is_finite()).cloned().collect()
}

fn spans(moves: &[Move], late: f64) -> Vec<(f64, f64)> {
    finite(moves).iter().map(|m| (m.anim.delay, m.anim.delay + m.anim.dur * m.anim.count + late)).collect()
}

fn endless(moves: &[Move]) -> Option<f64> {
    moves.iter().filter(|m| !m.anim.count.is_finite()).map(|m| m.anim.delay).reduce(f64::min)
}

fn early(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    a.into_iter().chain(b).reduce(f64::min)
}

fn node_units<'a>(film: &'a Film, s: usize, i: usize) -> (Vec<Unit<'a>>, Option<f64>) {
    let n = &film.scenes[s].nodes[i];
    let mut out: Vec<Unit> = vec![];
    let mut forever = endless(&n.moves);
    let mut own = spans(&n.moves, if let Kind::Drawing(d) = &n.kind { d.stagger * d.pieces.len().saturating_sub(1) as f64 } else { 0.0 });
    if let Some(f) = &n.flight {
        if f.repeat { forever = early(forever, Some(f.at)) } else { own.push((f.at, f.at + f.time)) }
    }
    if let Some(k) = &n.track {
        own.extend(k.then.iter().filter(|s| s.time > 0.01).map(|s| (s.at, s.at + s.time)));
        own.extend(k.seen.iter().filter(|s| s.1 > 0.01 && s.2 > 0.5).map(|s| (s.0, s.0 + s.1)));
    }
    own.extend(n.hand.iter().map(|l| (l.at, l.at + l.time)));
    if !own.is_empty() {
        let moves = finite(&n.moves);
        out.push(Unit { spans: own, at: Box::new(move |t| corners(draw::area(n, t), draw::carried(n, t) * draw::pose(&n.style, &moves, t, draw::area(n, t)).at)) });
    }
    for k in std::iter::once(i).chain(n.kids.iter().copied().filter(|k| film.scenes[s].nodes[*k].key == format!("{} > text", n.key))) {
        let Kind::Text(x) = &film.scenes[s].nodes[k].kind else { continue };
        if let Some(c) = &x.count {
            let to = c.delay + c.steps.len() as f64 / crate::film::COUNT_RATE;
            out.push(Unit { spans: vec![(c.delay, to)], at: Box::new(|_| vec![]) });
        }
        if x.split {
            let (first, last) = (x.stagger.first().copied().unwrap_or(0.0), x.stagger.last().copied().unwrap_or(0.0));
            let moves = finite(&x.spans[0].moves);
            forever = early(forever, endless(&x.spans[0].moves));
            let area = x.glyphs.last().map_or(n.rect, |g| g.rect);
            let own: Vec<(f64, f64)> = spans(&moves, 0.0).iter().map(|s| (s.0 + first, s.1 + last)).collect();
            if !own.is_empty() {
                out.push(Unit { spans: own, at: Box::new(move |t| corners(area, draw::pose(&x.spans[0].style, &moves, t - last, area).at)) });
            }
        }
    }
    (out, forever)
}

fn timed(d: &Drawing, p: usize, since: f64) -> Vec<(f64, f64)> {
    let x = &d.pieces[p];
    let mut out = vec![];
    if let Some(Alive::Morph { shapes, start, each, hold }) = x.live.as_deref() {
        out.push((start + hold, start + (each + hold) * (shapes.len() - 1) as f64));
    }
    if let Some(l) = &x.level {
        out.push((l.start, l.start + l.time));
    }
    out.iter_mut().for_each(|x| *x = (x.0 + since, x.1 + since));
    out
}

fn group_units<'a>(film: &'a Film, s: usize, i: usize, g: usize) -> (Vec<Unit<'a>>, Option<f64>) {
    let Kind::Drawing(d) = &film.scenes[s].nodes[i].kind else { return (vec![], None) };
    let x = &d.groups[g];
    let mut own = spans(&x.moves, 0.0);
    d.ids.iter().filter(|p| p.0 == x.name).for_each(|p| own.extend(timed(d, p.1, film.scenes[s].nodes[i].since)));
    if own.is_empty() {
        return (vec![], endless(&x.moves));
    }
    let moves = finite(&x.moves);
    (vec![Unit { spans: own, at: Box::new(move |t| corners(x.area, draw::pose(&x.style, &moves, t, x.area).at)) }], endless(&x.moves))
}

fn moving(live: &crate::vector::Attrs, then: &crate::vector::Attrs) -> bool {
    live != then
}

fn lively(d: &Drawing, pieces: &[usize], from: Option<usize>, dur: f64) -> bool {
    let at = |t: f64| {
        let slots = d.slots(t);
        let now = Now { t, u: 0.0, slots: &slots };
        let mut all = vec![];
        for p in pieces {
            let x = &d.pieces[*p];
            for g in x.groups.iter().skip_while(|g| from.is_some_and(|f| **g != f)) {
                all.push(d.groups[*g].live.as_ref().map(|l| l.at(&now)).unwrap_or_default());
            }
            if let Some(Alive::Shape(_, l)) = x.live.as_deref() {
                all.push(l.at(&now));
            }
            if let Some(Alive::Text { at: Some(l), .. }) = x.live.as_deref() {
                all.push(l.at(&now));
            }
        }
        all
    };
    let first = at(0.0);
    (1..=40).any(|k| at(dur * k as f64 / 40.0).iter().zip(&first).any(|(a, b)| moving(a, b)))
}

fn members(d: &Drawing, who: Who) -> Vec<usize> {
    match who {
        Who::Group(_, _, g) => (0..d.pieces.len()).filter(|p| d.pieces[*p].groups.contains(&g)).collect(),
        Who::Piece(_, _, p) => vec![p],
        _ => (0..d.pieces.len()).collect(),
    }
}

fn placed(d: &Drawing, p: usize, t: f64, from: Option<usize>) -> (Affine, f64) {
    let slots = d.slots(t);
    let now = Now { t, u: 0.0, slots: &slots };
    d.pieces[p].groups.iter().skip_while(|g| from.is_some_and(|f| **g != f)).fold((Affine::IDENTITY, 1.0), |(m, o), g| {
        let g = &d.groups[*g];
        let q = draw::pose(&g.style, &g.moves, t, g.area);
        let (at, seen) = g.live.as_ref().map_or((g.place, 1.0), |l| {
            let a = l.at(&now);
            (a.get("transform").and_then(|v| crate::vector::transform(v).ok()).unwrap_or(g.place), a.get("opacity").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0))
        });
        (m * at * q.at, o * q.opacity * seen)
    })
}

fn outline(d: &Drawing, p: usize, t: f64) -> std::borrow::Cow<'_, vello_cpu::kurbo::BezPath> {
    let slots = d.slots(t);
    let said = Now { t, u: 0.0, slots: &slots };
    d.pieces[p].live.as_ref().and_then(|l| l.path(t, &slots, &said).ok()).map_or(std::borrow::Cow::Borrowed(&d.pieces[p].path), std::borrow::Cow::Owned)
}

fn piece_cloud(d: &Drawing, p: usize, t: f64, up: Affine) -> Option<Cloud> {
    let x = &d.pieces[p];
    let (m, seen) = placed(d, p, t, None);
    if seen <= 0.05 || x.fill == Ink::None && x.stroke == Ink::None {
        return None;
    }
    let path = outline(d, p, t);
    let half = if x.stroke == Ink::None { 0.0 } else { x.width / 2.0 };
    let mut out = vec![];
    let r = path.bounding_box();
    flatten(path.iter(), (r.width().max(r.height()) * 0.0005).max(0.01), |e| {
        if let PathEl::MoveTo(q) | PathEl::LineTo(q) = e {
            for (dx, dy) in if half > 0.0 { vec![(half, 0.0), (-half, 0.0), (0.0, half), (0.0, -half)] } else { vec![(0.0, 0.0)] } {
                let q = up * m * Point::new(q.x + dx, q.y + dy);
                out.push([q.x, q.y, 0.0]);
            }
        }
    });
    (!out.is_empty()).then_some(out)
}

fn alpha(n: &Node, t: f64) -> f64 {
    n.track.as_ref().map_or(1.0, |k| k.alpha(t))
}

fn node_clouds(film: &Film, s: usize, i: usize, t: f64, up: Affine, seen: f64, out: &mut Vec<Cloud>) {
    let n = &film.scenes[s].nodes[i];
    let own = draw::area(n, t);
    let q = draw::pose(&n.style, &n.moves, t, own);
    let seen = seen * q.opacity * alpha(n, t);
    if seen <= 0.05 {
        return;
    }
    let m = up * draw::carried(n, t) * q.at;
    let turned = n.track.as_ref().filter(|k| !k.then.is_empty()).map(|k| k.at(t));
    let style = turned.as_ref().map_or(&n.style, |k| &k.style);
    let framed = !style.fills.is_empty() || style.border.0 > 0.0;
    match &n.kind {
        Kind::Text(x) if !framed => out.extend(turned.as_ref().and_then(|k| k.glyphs.as_ref()).unwrap_or(&x.glyphs).iter().map(|g| corners(Rect::new(g.rect.x0, g.rect.y0, g.rect.x1, g.ink.y1.clamp(g.rect.y1 - g.size as f64 * 0.2, g.rect.y1)), m))),
        Kind::Drawing(d) => {
            let place = m * d.place(own, style);
            out.extend((0..d.pieces.len()).filter_map(|p| piece_cloud(d, p, t - n.since, place)));
        }
        Kind::Box | Kind::Text(_) if !framed => {}
        Kind::Box | Kind::Text(_) => {
            let r = style.radius[0].of(own.width()).min(own.width().min(own.height()) / 2.0);
            let mut c = vec![];
            flatten(RoundedRect::from_rect(own, r).path_elements(0.2), 0.2, |e| {
                if let PathEl::MoveTo(q) | PathEl::LineTo(q) = e {
                    let q = m * q;
                    c.push([q.x, q.y, 0.0]);
                }
            });
            out.push(c);
        }
        _ => out.push(corners(own, m)),
    }
    n.kids.iter().for_each(|k| node_clouds(film, s, *k, t, m, seen, out));
}

fn above(film: &Film, s: usize, i: usize, t: f64) -> (Affine, f64) {
    let all = &film.scenes[s].nodes;
    all[i].parents.iter().fold((Affine::IDENTITY, 1.0), |(m, o), p| {
        let q = draw::pose(&all[*p].style, &all[*p].moves, t, draw::area(&all[*p], t));
        (m * draw::carried(&all[*p], t) * q.at, o * q.opacity * alpha(&all[*p], t))
    })
}

pub fn clouds(film: &Film, who: Who, t: f64) -> Vec<Cloud> {
    let mut out = vec![];
    match who {
        Who::Scene(s) => out.push(corners(film.scenes[s].nodes[0].rect, Affine::IDENTITY)),
        Who::Node(s, i) => {
            let (m, seen) = above(film, s, i, t);
            node_clouds(film, s, i, t, m, seen, &mut out);
        }
        Who::Group(s, i, _) | Who::Piece(s, i, _) => {
            let n = &film.scenes[s].nodes[i];
            let Kind::Drawing(d) = &n.kind else { return out };
            let (m, seen) = above(film, s, i, t);
            let own = draw::area(n, t);
            let q = draw::pose(&n.style, &n.moves, t, own);
            if seen * q.opacity * alpha(n, t) > 0.05 {
                let place = m * draw::carried(n, t) * q.at * d.place(own, &n.style);
                out.extend(members(d, who).into_iter().filter_map(|p| piece_cloud(d, p, t - n.since, place)));
            }
        }
        Who::Prop(s, i, k) => {
            if let Kind::Clip(crate::clip::Clip { spots: Some(x), .. }) = &film.scenes[s].nodes[i].kind {
                let held = x.world.get();
                if let Some(world) = held.as_ref().as_ref().filter(|w| w.faded(k, t) > 0.05) {
                    out = world.clouds(k, t);
                }
            }
        }
    }
    out
}

pub fn screen(film: &Film, who: Who, t: f64) -> Option<Rect> {
    let s = who.scene();
    let scene = &film.scenes[s];
    let size = (film.w as f64, film.h as f64);
    let lens = draw::through(draw::lens(scene, t, size), 1.0, size);
    if let Who::Prop(_, i, k) = who {
        let n = &scene.nodes[i];
        let Kind::Clip(c) = &n.kind else { return None };
        let x = c.spots.as_ref()?;
        let held = x.world.get();
        let world = held.as_ref().as_ref()?;
        if world.faded(k, t) <= 0.05 {
            return None;
        }
        let b = *world.spots(t, c.size.0 as usize, c.size.1 as usize).get(k)?;
        if b[2] <= b[0] {
            return None;
        }
        let (m, _) = above(film, s, i, t);
        let own = draw::area(n, t);
        let zoom = (own.width() / c.size.0 as f64).min(own.height() / c.size.1 as f64);
        let mid = own.center();
        let place = Affine::translate((mid.x - c.size.0 as f64 * zoom / 2.0, mid.y - c.size.1 as f64 * zoom / 2.0)) * Affine::scale(zoom);
        return Some((lens * m * place).transform_rect_bbox(Rect::new(b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64)));
    }
    let all: Vec<P> = clouds(film, who, t).concat();
    if all.is_empty() {
        return None;
    }
    let (lo, hi) = bounds(&all);
    Some(lens.transform_rect_bbox(Rect::new(lo[0], lo[1], hi[0], hi[1])))
}

fn touch(at: &dyn Fn(f64) -> Cloud, from: f64, to: f64, down: [f64; 3], small: f64) -> f64 {
    let n = (((to - from) * 480.0).ceil() as usize).clamp(8, 9600);
    let dt = (to - from) / n as f64;
    let all: Vec<Cloud> = (0..=n + 2).map(|i| at((from + dt * i as f64).min(to))).collect();
    if all.iter().any(|c| c.is_empty() || c.len() != all[0].len()) {
        return to;
    }
    let fall: Vec<f64> = all.iter().map(|c| dot(mid(c), down)).collect();
    let fast = all.windows(2).map(|w| long(sub(mid(&w[1]), mid(&w[0])))).fold(0.0, f64::max);
    let mut first = to;
    for i in 1..n {
        let (v, late) = (fall[i] - fall[i - 1], fall[i + 2] - fall[i + 1]);
        if v > fast * 0.2 && v > small * dt * 5.0 && late < v * 0.35 {
            let (a, wide) = (from + dt * (i as f64 - 1.0), dt * 3.0);
            let near: Vec<f64> = (0..=240).map(|k| dot(mid(&at((a + wide * k as f64 / 240.0).min(to))), down)).collect();
            let low = near.iter().copied().fold(f64::MIN, f64::max);
            let tiny = v / 240.0;
            first = a + wide * near.iter().position(|x| *x >= low - tiny).unwrap_or(0) as f64 / 240.0;
            break;
        }
    }
    let rest = all[n].concat_with(&all[0]);
    let size: f64 = rest.iter().map(|v| dot(*v, *v)).sum();
    if size.sqrt() > small {
        let left = |c: &Cloud| 1.0 - c.iter().zip(&all[0]).zip(&rest).map(|((p, q), v)| dot(sub(*p, *q), *v)).sum::<f64>() / size;
        let reach = |most: f64| {
            let mut was = 1.0;
            for (i, c) in all.iter().enumerate().take(n + 1) {
                let s = left(c);
                if s <= most {
                    let part = if was > s { ((was - most) / (was - s)).clamp(0.0, 1.0) } else { 1.0 };
                    return from + dt * (i as f64 - 1.0 + part);
                }
                was = s;
            }
            to
        };
        let (near, there) = (reach(0.002), reach(0.0001));
        return first.min(if there - near < 0.02 { there } else { near }).max(from);
    }
    first
}

trait Between {
    fn concat_with(&self, from: &Cloud) -> Vec<P>;
}

impl Between for Cloud {
    fn concat_with(&self, from: &Cloud) -> Vec<P> {
        self.iter().zip(from).map(|(a, b)| sub(*a, *b)).collect()
    }
}

fn joined(mut all: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = vec![];
    for s in all {
        match out.last_mut() {
            Some(l) if s.0 <= l.1 + 0.02 => l.1 = l.1.max(s.1),
            _ => out.push(s),
        }
    }
    out
}

fn settled(units: &[Unit], small: f64) -> Vec<Go> {
    joined(units.iter().flat_map(|u| u.spans.iter().copied()).collect())
        .into_iter()
        .map(|(from, to)| {
            let land = units
                .iter()
                .filter_map(|u| {
                    let own = joined(u.spans.iter().copied().filter(|s| s.0 >= from - 1e-6 && s.1 <= to + 1e-6).collect());
                    let (a, b) = (own.first()?.0, own.last()?.1);
                    Some(if b - a < 1e-4 { b } else { touch(&*u.at, a, b, [0.0, 1.0, 0.0], small) })
                })
                .fold(from, f64::max);
            Go { from, to, land, open: false }
        })
        .collect()
}

fn still(all: &[Cloud], b: usize, last: usize, tiny: f64, calm: usize) -> usize {
    let off = |i: usize| if all[i].len() == all[last].len() { all[i].iter().zip(&all[last]).map(|(p, q)| long(sub(*p, *q))).fold(0.0, f64::max) } else { 0.0 };
    if last < b + calm || (last - calm..last).any(|i| off(i) > tiny) {
        return b;
    }
    (b..last).rev().find(|i| off(*i) > tiny).map_or(b, |i| i + 1)
}

fn sampled(at: &(dyn Fn(f64) -> Cloud + Sync), dur: f64, down: P, small: f64) -> Vec<Go> {
    let rate = if dur > 40.0 { 60.0 } else { 120.0 };
    let n = (dur * rate).ceil().max(2.0) as usize;
    let dt = dur / n as f64;
    let all: Vec<Cloud> = (0..=n).into_par_iter().map(|i| at(i as f64 * dt)).collect();
    let speed: Vec<f64> = all.windows(2).map(|w| if w[0].len() == w[1].len() { w[0].iter().zip(&w[1]).map(|(a, b)| long(sub(*a, *b))).fold(0.0, f64::max) / dt } else { 0.0 }).collect();
    let mut order = speed.clone();
    order.sort_by(f64::total_cmp);
    let (calm, peak) = (order[order.len() / 10], order[order.len() - 1]);
    if peak < small {
        return vec![];
    }
    let limit = (calm * 1.6 + 0.01 * (peak - calm)).max(peak * 0.01).max(small);
    if limit >= peak {
        return vec![Go { from: 0.0, to: dur, land: dur, open: true }];
    }
    let mut runs: Vec<(usize, usize)> = vec![];
    for (i, _) in speed.iter().enumerate().filter(|v| *v.1 > limit) {
        match runs.last_mut() {
            Some(r) if i <= r.1 + (0.12 * rate) as usize => r.1 = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    runs.retain(|r| (r.0..r.1).map(|i| speed[i] * dt).sum::<f64>() > small);
    let next: Vec<usize> = runs.iter().skip(1).map(|r| r.0).chain([n]).collect();
    runs.into_iter()
        .zip(next)
        .map(|((a, b), last)| {
            let b = still(&all, b, last, small * 0.1, (0.15 * rate) as usize);
            let (mut from, to, open) = (a as f64 * dt, b as f64 * dt, b >= n);
            if a > 0 {
                let away = |t: f64| { let c = at(t); c.len() == all[a].len() && c.iter().zip(&all[a]).any(|(p, q)| long(sub(*p, *q)) > small * 0.05) };
                let (mut x, mut y) = (from, from + dt);
                for _ in 0..8 {
                    let m = (x + y) / 2.0;
                    if away(m) { y = m } else { x = m }
                }
                from = y;
            }
            Go { from, to, land: if open && b - a < 4 { to } else { touch(at, from, to, down, small) }, open }
        })
        .collect()
}

type Seen = std::collections::HashMap<(u64, usize, u64), Vec<Go>>;

static SEEN: std::sync::LazyLock<std::sync::Mutex<Seen>> = std::sync::LazyLock::new(Default::default);

pub fn life(film: &Film, who: Who) -> Life {
    let s = who.scene();
    let dur = film.scenes[s].dur;
    let mut out = Life::default();
    match who {
        Who::Scene(_) => out.goes.push(Go { from: 0.0, to: dur, land: dur, open: false }),
        Who::Prop(_, i, k) => {
            let Kind::Clip(crate::clip::Clip { spots: Some(x), tag, .. }) = &film.scenes[s].nodes[i].kind else { return out };
            let key = (*tag, k, dur.to_bits());
            if let Some(goes) = SEEN.lock().ok().and_then(|m| m.get(&key).cloned()) {
                out.goes = goes;
                return out;
            }
            let held = x.world.get();
            if let Some(world) = held.as_ref().as_ref().filter(|w| !w.alive(k)) {
                let size = bounds(&world.clouds(k, 0.0).concat());
                let small = (long(sub(size.1, size.0)) * 0.01).max(0.005);
                out.goes = sampled(&|t| world.clouds(k, t).concat(), dur, [0.0, -1.0, 0.0], small);
                SEEN.lock().iter_mut().for_each(|m| { m.insert(key, out.goes.clone()); });
            }
        }
        Who::Node(_, i) => {
            let nodes = &film.scenes[s].nodes;
            let mut take = |list: &[usize]| {
                let mut units = vec![];
                for k in list {
                    let (u, e) = node_units(film, s, *k);
                    units.extend(u);
                    out.loops = early(out.loops, e);
                    if let Kind::Drawing(d) = &nodes[*k].kind {
                        if list.len() > 1 || *k != i {
                            (0..d.groups.len()).for_each(|g| units.extend(group_units(film, s, *k, g).0));
                        }
                    }
                }
                units
            };
            let mut units = take(&[i]);
            if units.is_empty() {
                let kids: Vec<usize> = (0..nodes.len()).filter(|k| nodes[*k].parents.contains(&i)).collect();
                units = take(&kids);
                if let Kind::Drawing(d) = &nodes[i].kind {
                    (0..d.groups.len()).for_each(|g| units.extend(group_units(film, s, i, g).0));
                    (0..d.pieces.len()).for_each(|p| units.extend(timed(d, p, nodes[i].since).into_iter().map(|x| Unit { spans: vec![x], at: Box::new(|_| vec![]) })));
                    if units.is_empty() && lively(d, &members(d, who), None, dur) {
                        out.goes = part_goes(film, s, i, who, dur);
                        return out;
                    }
                }
            }
            for p in nodes[i].parents.iter().rev().filter(|p| **p > 0) {
                if units.is_empty() {
                    units = take(&[*p]);
                }
            }
            out.goes = settled(&units, 1.0);
        }
        Who::Group(_, i, _) | Who::Piece(_, i, _) => {
            let Kind::Drawing(d) = &film.scenes[s].nodes[i].kind else { return out };
            let mine = members(d, who);
            let from = if let Who::Group(_, _, g) = who { Some(g) } else { None };
            let mut units = vec![];
            if let Some(g) = from {
                let (u, e) = group_units(film, s, i, g);
                (units, out.loops) = (u, e);
            }
            if lively(d, &mine, from.or(Some(usize::MAX)), dur) {
                out.goes = part_goes(film, s, i, who, dur);
                return out;
            }
            if units.is_empty() {
                let mut inner: Vec<usize> = mine.iter().flat_map(|p| d.pieces[*p].groups.iter().copied().skip_while(|g| from.is_none_or(|f| *g != f)).skip(1)).collect();
                inner.sort_unstable();
                inner.dedup();
                inner.into_iter().for_each(|g| units.extend(group_units(film, s, i, g).0));
                mine.iter().for_each(|p| units.extend(timed(d, *p, film.scenes[s].nodes[i].since).into_iter().map(|x| Unit { spans: vec![x], at: Box::new(|_| vec![]) })));
            }
            if units.is_empty() {
                let up: Vec<usize> = mine.first().map_or(vec![], |p| d.pieces[*p].groups.iter().copied().take_while(|g| from != Some(*g)).collect());
                for g in up.into_iter().rev() {
                    if units.is_empty() {
                        units = group_units(film, s, i, g).0;
                    }
                }
            }
            for p in std::iter::once(&i).chain(film.scenes[s].nodes[i].parents.iter().rev()).filter(|p| **p > 0) {
                if units.is_empty() {
                    units = node_units(film, s, *p).0;
                }
            }
            out.goes = settled(&units, d.view.width() / film.w as f64);
        }
    }
    out
}

fn part_goes(film: &Film, s: usize, i: usize, who: Who, dur: f64) -> Vec<Go> {
    let Kind::Drawing(d) = &film.scenes[s].nodes[i].kind else { return vec![] };
    let from = if let Who::Group(_, _, g) = who { Some(g) } else { None };
    let mine = members(d, who);
    let at = |t: f64| {
        mine.iter().flat_map(|p| corners(outline(d, *p, t).bounding_box(), placed(d, *p, t, from).0)).collect::<Cloud>()
    };
    let since = film.scenes[s].nodes[i].since;
    let mut out = sampled(&at, (dur - since).max(0.1), [0.0, 1.0, 0.0], d.view.width() / film.w as f64);
    out.iter_mut().for_each(|g| (g.from, g.to, g.land) = (g.from + since, g.to + since, g.land + since));
    out
}

pub fn leaving(film: &Film, who: Who) -> Vec<f64> {
    let story = |n: &Node| n.track.iter().flat_map(|k| k.seen.iter().filter(|s| s.2 < 0.5).map(|s| s.0 + s.1)).collect::<Vec<_>>();
    let ends = |m: &[Move]| m.iter().filter(|m| m.anim.name == "leave").map(|m| m.anim.delay + m.anim.dur).collect::<Vec<_>>();
    match who {
        Who::Node(s, i) => film.scenes[s].nodes[i].parents.iter().chain([&i]).flat_map(|k| { let n = &film.scenes[s].nodes[*k]; let mut out = ends(&n.moves); out.extend(story(n)); out }).collect(),
        Who::Group(s, i, _) | Who::Piece(s, i, _) => {
            let mut out = leaving(film, Who::Node(s, i));
            if let Kind::Drawing(d) = &film.scenes[s].nodes[i].kind {
                let own: Vec<usize> = members(d, who).first().map_or(vec![], |p| d.pieces[*p].groups.clone());
                out.extend(own.iter().take_while(|g| if let Who::Group(_, _, k) = who { **g <= k } else { true }).flat_map(|g| ends(&d.groups[*g].moves)));
            }
            out
        }
        _ => vec![],
    }
}

pub fn seen(film: &Film, who: Who, t: f64) -> bool {
    let full = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    screen(film, who, t).is_some_and(|r| r.x1 > full.x0 && r.x0 < full.x1 && r.y1 > full.y0 && r.y0 < full.y1)
}

pub fn gone(film: &Film, who: Who) -> Option<f64> {
    let dur = film.scenes[who.scene()].dur;
    let n = (dur * 60.0).ceil() as usize;
    let there: Vec<bool> = (0..=n).into_par_iter().map(|i| seen(film, who, (i as f64 / 60.0).min(dur - 1e-4))).collect();
    let first = there.iter().position(|v| *v)?;
    let next = there[first..].iter().position(|v| !*v)? + first;
    let (mut a, mut b) = ((next - 1) as f64 / 60.0, next as f64 / 60.0);
    for _ in 0..8 {
        let m = (a + b) / 2.0;
        if seen(film, who, m) { a = m } else { b = m }
    }
    Some(b)
}

pub fn arrives(film: &Film, who: Who) -> Option<f64> {
    let dur = film.scenes[who.scene()].dur;
    let n = (dur * 60.0).ceil() as usize;
    (0..=n).into_par_iter().map(|i| (i as f64 / 60.0).min(dur - 1e-4)).find_first(|t| seen(film, who, *t))
}

pub fn near(film: &Film, a: Who, b: Who, t: f64) -> Option<(f64, P)> {
    gap(&clouds(film, a, t), &clouds(film, b, t))
}

pub fn close(a: Who) -> f64 {
    if a.solid() { 0.01 } else { 1.0 }
}

pub fn far(who: Who, d: f64) -> String {
    if who.solid() { format!("{d:.2} units") } else { format!("{d:.0} px") }
}

pub fn contact(film: &Film, a: Who, b: Who, nth: usize) -> Result<f64, (f64, f64, P)> {
    let dur = film.scenes[a.scene()].dur;
    let rate = if a.solid() { 60.0 } else { 120.0 };
    let n = (dur * rate).ceil() as usize;
    let all: Vec<Option<(f64, P)>> = (0..=n).into_par_iter().map(|i| near(film, a, b, (i as f64 / rate).min(dur))).collect();
    let small = close(a);
    let d = |i: usize| all[i].map_or(f64::MAX, |g| g.0);
    let at = |t: f64| near(film, a, b, t).map_or(f64::MAX, |g| g.0);
    let mut met = 0;
    let mut i = 0;
    while i < n {
        i += 1;
        if d(i - 1) <= small {
            continue;
        }
        let mut hit = (d(i) <= small).then_some(i as f64 / rate);
        let (before, after) = (d(i - 1), if i < n { d(i + 1) } else { f64::MAX });
        if hit.is_none() && d(i) <= before && d(i) <= after && after < f64::MAX && d(i) <= small + (before - d(i)).max(after - d(i)) {
            let (mut x, mut y) = ((i - 1) as f64 / rate, (i + 1) as f64 / rate);
            for _ in 0..24 {
                let (p, q) = (x + (y - x) * 0.382, x + (y - x) * 0.618);
                if at(p) <= small {
                    y = p;
                    break;
                }
                if at(p) <= at(q) { y = q } else { x = p }
            }
            hit = (at(y) <= small).then_some(y);
        }
        let Some(mut y) = hit else { continue };
        met += 1;
        if met == nth {
            let mut x = (i - 1) as f64 / rate;
            for _ in 0..10 {
                let m = (x + y) / 2.0;
                if at(m) <= small { y = m } else { x = m }
            }
            return Ok(y);
        }
    }
    let best = all.iter().enumerate().filter_map(|(i, g)| g.map(|g| (g.0, i as f64 / rate, g.1))).min_by(|a, b| a.0.total_cmp(&b.0));
    Err(best.unwrap_or((NEVER, 0.0, [0.0; 3])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gap_between_two_shapes_is_exact() {
        let square = |x: f64| vec![[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x + 1.0, 1.0, 0.0], [x, 1.0, 0.0]];
        let (d, v) = gap(&[square(0.0)], &[square(3.0)]).unwrap();
        assert!((d - 2.0).abs() < 1e-6 && (v[0] - 2.0).abs() < 1e-6, "{d} {v:?}");
        assert!(gap(&[square(0.0)], &[square(0.5)]).unwrap().0 < 1e-6);
        let cube = |x: f64, y: f64| (0..8).map(|i| [x + (i & 1) as f64, y + (i >> 1 & 1) as f64, (i >> 2) as f64]).collect::<Vec<_>>();
        assert!((gap(&[cube(0.0, 0.0)], &[cube(2.0, 2.0)]).unwrap().0 - 2f64.sqrt()).abs() < 1e-6);
        assert!(gap(&[cube(0.0, 0.0)], &[cube(0.9, 0.9)]).unwrap().0 < 1e-6);
    }

    #[test]
    fn a_movement_is_remembered_only_for_the_same_world() {
        let read = |over: &str, long: &str| {
            let text = format!("<film width=\"160\" height=\"90\" fps=\"30\"><scene duration=\"{long}\"><world style=\"position: absolute; inset: 0px\"><mesh id=\"a\" shape=\"box\" pos=\"{{ramp(t, 0.5, {over})}} 0 0\"/></world></scene></film>");
            let film = crate::film::read(&text, std::path::Path::new("remember.html")).unwrap().0;
            life(&film, find(&film, "#a", 0).unwrap()).goes.first().map(|g| (g.from, g.to)).unwrap()
        };
        let (one, two, again, long) = (read("1.0", "3s"), read("2.0", "3s"), read("1.0", "3s"), read("1.0", "4s"));
        assert!((one.1 - 1.0).abs() < 0.1 && (two.1 - 2.0).abs() < 0.1, "{one:?} {two:?}");
        assert!(one == again && (long.1 - 1.0).abs() < 0.1, "{again:?} {long:?}");
    }

    #[test]
    fn a_landing_is_the_first_contact() {
        let ball = |t: f64| vec![[0.0, if t < 1.0 { 4.0 * (1.0 - t * t) } else { (0.6 * ((t - 1.0) * 6.0).sin().abs() * (2.0 - t)).max(0.0) }, 0.0]];
        let g = sampled(&ball, 3.0, [0.0, -1.0, 0.0], 0.01);
        assert!((g[0].land - 1.0).abs() < 0.004, "{:?}", g[0]);
        let ease = |t: f64| { let p = (t - 1.0).clamp(0.0, 1.0); vec![[p * p * (3.0 - 2.0 * p), 0.0, 0.0]] };
        let g = sampled(&ease, 3.0, [0.0, -1.0, 0.0], 0.01);
        assert!((g[0].from - 1.0).abs() < 0.03 && (g[0].to - 2.0).abs() < 0.03, "{:?}", g[0]);
    }
}

pub fn placed_clip(film: &Film, s: usize, i: usize, t: f64, size: (u16, u16)) -> Affine {
    let n = &film.scenes[s].nodes[i];
    let own = draw::area(n, t);
    let zoom = (own.width() / size.0 as f64).min(own.height() / size.1 as f64);
    let mid = own.center();
    above(film, s, i, t).0 * draw::pose(&n.style, &n.moves, t, own).at * Affine::translate((mid.x - size.0 as f64 * zoom / 2.0, mid.y - size.1 as f64 * zoom / 2.0)) * Affine::scale(zoom)
}

pub fn turn(film: &Film, who: Who, t: f64) -> f64 {
    let (s, i) = match who {
        Who::Scene(_) | Who::Prop(..) => return 0.0,
        Who::Node(s, i) | Who::Group(s, i, _) | Who::Piece(s, i, _) => (s, i),
    };
    let n = &film.scenes[s].nodes[i];
    let mut m = above(film, s, i, t).0 * draw::carried(n, t) * draw::pose(&n.style, &n.moves, t, draw::area(n, t)).at;
    if let (Kind::Drawing(d), Some(p)) = (&n.kind, if matches!(who, Who::Node(..)) { None } else if let Kind::Drawing(d) = &n.kind { members(d, who).first().copied() } else { None }) {
        let (slots, t) = (d.slots(t - n.since), t - n.since);
        let now = Now { t, u: 0.0, slots: &slots };
        for k in &d.pieces[p].groups {
            let g = &d.groups[*k];
            let at = g.live.as_ref().and_then(|l| l.at(&now).get("transform").and_then(|v| crate::vector::transform(v).ok())).unwrap_or(g.place);
            m = m * at * draw::pose(&g.style, &g.moves, t, g.area).at;
            if matches!(who, Who::Group(_, _, x) if x == *k) {
                break;
            }
        }
    }
    let c = m.as_coeffs();
    c[1].atan2(c[0]).to_degrees()
}
