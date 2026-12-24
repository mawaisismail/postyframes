use crate::{
    draw::{self, Op, Shape2, Shot},
    film::{Film, Kind, Problem},
    marks::Look,
    spot::{self, Said, Want, find, words},
    style::Fill,
    vector::{Drawing, Ink},
};
use rayon::prelude::*;
use std::sync::atomic::Ordering;
use vello_cpu::kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Frame,
    Ring,
    Band,
    Bar,
    Hole,
    Arrow,
}

struct Hand {
    want: Want,
    name: String,
    sort: Sort,
    told: bool,
    tip: Option<(usize, bool)>,
}

#[derive(Clone)]
struct State {
    t: f64,
    r: Rect,
    line: Vec<Point>,
    alpha: f64,
    op: usize,
    tip: Option<(Point, Vec2)>,
}

#[derive(Clone, Debug)]
struct Goal {
    key: Key,
    name: String,
    r: Rect,
    alpha: f64,
    em: f64,
}

#[derive(Clone, Debug, PartialEq)]
enum Key {
    Words(usize, Option<usize>, u32, u32),
    Part(usize, usize, usize),
    Prop(usize, usize),
    Node(usize),
}

const HINTS: [&str; 16] = ["mark", "ring", "circle", "highlight", "underline", "arrow", "spotlight", "scribble", "callout", "pointer", "outline", "focus", "marker", "annot", "hilite", "lasso"];

fn hinted(name: &str) -> bool {
    let name = name.to_lowercase();
    HINTS.iter().any(|h| name.contains(h))
}

fn area(r: Rect) -> f64 {
    r.width().max(0.0) * r.height().max(0.0)
}

fn both(a: Rect, b: Rect) -> f64 {
    (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0) * (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0)
}

fn alike(a: Rect, b: Rect) -> f64 {
    let i = both(a, b);
    i / (area(a) + area(b) - i).max(1e-6)
}

fn ends(p: &BezPath) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    vello_cpu::kurbo::flatten(p.iter(), 0.2, |e| match e {
        vello_cpu::kurbo::PathEl::MoveTo(a) => out.push(vec![a]),
        vello_cpu::kurbo::PathEl::LineTo(a) => if let Some(l) = out.last_mut() { l.push(a) },
        vello_cpu::kurbo::PathEl::ClosePath => if let Some(l) = out.last_mut() { let a = l[0]; l.push(a) },
        _ => {}
    });
    out.retain(|l| l.len() > 1);
    out
}

fn long(p: &[Point]) -> f64 {
    p.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn arrow(d: &Drawing, a: usize, b: usize) -> Option<(usize, bool)> {
    let lines: Vec<(usize, Vec<Point>)> = (a..b).flat_map(|i| ends(&d.pieces[i].path).into_iter().map(move |l| (i, l))).collect();
    let main = lines.iter().filter(|l| d.pieces[l.0].stroke != Ink::None && d.pieces[l.0].fill == Ink::None).max_by(|a, b| long(&a.1).total_cmp(&long(&b.1)))?;
    let size = long(&main.1);
    let (p, q) = (main.1[0], main.1[main.1.len() - 1]);
    if p.distance(q) < size * 0.6 {
        return None;
    }
    let near = |at: Point| lines.iter().any(|l| !std::ptr::eq(l, main) && (l.1.len() <= 8 || long(&l.1) < size * 0.8) && long(&l.1) < size * 1.1 && l.1.iter().map(|x| x.distance(at)).fold(f64::MAX, f64::min) < size * 0.06 && { let far = l.1.iter().map(|x| x.distance(at)).fold(0.0, f64::max); far > size * 0.03 && far < size * 0.5 });
    match (near(q), near(p)) {
        (true, false) => Some((main.0, true)),
        (false, true) => Some((main.0, false)),
        _ => None,
    }
}

fn hands(film: &Film, k: usize) -> Vec<Hand> {
    let nodes = &film.scenes[k].nodes;
    let side = (film.w as f64).min(film.h as f64);
    let mut out = vec![];
    for (i, n) in nodes.iter().enumerate().skip(1) {
        let s = &n.style;
        let told = hinted(&n.label);
        if n.quiet && !told {
            continue;
        }
        let r = n.rect;
        match &n.kind {
            Kind::Box if n.kids.is_empty() && r.width() > 2.0 && r.height() > 2.0 => {
                let fill = s.fills.iter().map(|f| match f {
                    Fill::Solid(c) => c.components[3] as f64,
                    Fill::Linear(_, s) | Fill::Stripes(_, _, s) | Fill::Radial(_, _, _, s) | Fill::Conic(_, _, _, s) => s.iter().map(|x| x.1.components[3] as f64).fold(0.0, f64::max),
                }).fold(0.0, f64::max);
                let line = s.border.0 > 0.5 && s.border.1.components[3] > 0.3 || s.edges.iter().filter(|e| e.0 > 0.5).count() == 4;
                let lone = s.edges.iter().filter(|e| e.0 > 0.5).count() == 1;
                let most = if told { 0.9 } else { 0.35 };
                let sort = if s.shadows.iter().any(|b| b.0[3] > side * 0.4) {
                    Sort::Hole
                } else if line && fill < 0.5 && area(r) < film.w as f64 * film.h as f64 * most {
                    Sort::Frame
                } else if (fill > 0.05 || lone) && r.height() < side * 0.03 && r.width() > r.height() * 5.0 && r.width() < film.w as f64 * 0.9 {
                    Sort::Bar
                } else if fill > 0.05 && r.height() < side * 0.25 && r.width() > r.height() * 0.6 && r.width() < film.w as f64 * 0.92 {
                    Sort::Band
                } else {
                    continue;
                };
                out.push(Hand { want: Want::Node(i), name: n.label.clone(), sort, told, tip: None });
            }
            Kind::Drawing(d) if !d.photo => {
                let few = d.pieces.len() <= 6;
                let mut spans: Vec<(String, usize, usize, bool)> = d.parts.iter().filter(|p| hinted(&p.0) && p.2 - p.1 <= 6).map(|p| (p.0.clone(), p.1, p.2, true)).collect();
                if few || told {
                    let whole = d.pieces.len();
                    if arrow(d, 0, whole).is_some() {
                        spans.push((n.label.clone(), 0, whole, told));
                    } else {
                        (0..whole).filter(|p| !spans.iter().any(|s| (s.1..s.2).contains(p))).collect::<Vec<_>>().into_iter().for_each(|p| spans.push((n.label.clone(), p, p + 1, told)));
                    }
                }
                for (name, a, b, told) in spans {
                    let want = Want::Pieces(i, a, b);
                    if let Some(tip) = arrow(d, a, b) {
                        out.push(Hand { want, name, sort: Sort::Arrow, told, tip: Some(tip) });
                        continue;
                    }
                    let Some(p) = d.pieces[a..b].iter().find(|p| p.stroke != Ink::None && p.word.is_none()) else {
                        let p = &d.pieces[a];
                        let r = p.path.bounding_box();
                        if p.word.is_none() && p.fill != Ink::None && told && b - a == 1 {
                            out.push(Hand { want, name, sort: if r.height() < r.width() * 0.12 { Sort::Bar } else { Sort::Band }, told, tip: None });
                        }
                        continue;
                    };
                    if p.fill != Ink::None && p.opacity.0 > 0.5 && !matches!(p.fill, Ink::Own(c) if c.components[3] < 0.5) {
                        continue;
                    }
                    let lines = ends(&p.path);
                    let Some(l) = lines.first().filter(|_| lines.len() == 1 || told) else { continue };
                    let r = p.path.bounding_box();
                    let shut = l[0].distance(l[l.len() - 1]) < r.width().max(r.height()) * 0.3 && long(l) > (r.width() + r.height()) * 1.3;
                    if shut && r.width().min(r.height()) > 1e-3 {
                        out.push(Hand { want, name, sort: Sort::Ring, told, tip: None });
                    } else if r.height() < r.width() * 0.16 {
                        out.push(Hand { want, name, sort: Sort::Bar, told, tip: None });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn state(film: &Film, k: usize, shot: &Shot, h: &Hand, t: f64) -> Option<State> {
    if h.sort == Sort::Hole {
        let f = shot.facts.iter().find(|f| f.node == h.want.node() && f.opacity > 0.02)?;
        let c = f.rect;
        let line = vec![Point::new(c.x0, c.y0), Point::new(c.x1, c.y0), Point::new(c.x1, c.y1), Point::new(c.x0, c.y1), Point::new(c.x0, c.y0)];
        return Some(State { t, r: c, line, alpha: f.opacity, op: f.ops.0, tip: None });
    }
    let s = find(film, k, shot, (0, 0), std::slice::from_ref(&h.want))?;
    if s.alpha < 0.02 {
        return None;
    }
    let f = shot.facts.iter().find(|f| f.node == h.want.node())?;
    let (a, b) = match &h.want {
        Want::Pieces(_, p, q) => shot.pieces.iter().filter(|x| x.0 >= f.ops.0 && x.1 <= f.ops.2 && (*p..*q).contains(&x.2)).fold((usize::MAX, 0), |s, x| (s.0.min(x.0), s.1.max(x.1))),
        _ => (f.ops.0, f.ops.2),
    };
    let lean = &s.tilts;
    let put = |p: &BezPath, m: &Affine| ends(p).into_iter().map(|l| l.into_iter().map(|q| spot::through(lean, *m * q)).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut line: Vec<Point> = vec![];
    let mut tip = None;
    for op in shot.ops.get(a..b.max(a))? {
        let Op::Draw(x, _, m, _) = op else { continue };
        match x {
            Shape2::Line(p, ..) | Shape2::Pen(p, _) => {
                let all = put(p, m);
                if h.tip.is_some() && tip.is_none() {
                    if let Some(l) = all.iter().max_by(|a, b| long(a).total_cmp(&long(b))).filter(|l| l.len() > 1) {
                        let n = l.len();
                        let back = |from: usize, step: isize| { let mut i = from as isize; while i + step >= 0 && ((i + step) as usize) < n && l[i as usize].distance(l[from]) < long(l) * 0.15 { i += step } l[from] - l[i as usize] };
                        tip = Some(if h.tip.is_some_and(|t| t.1) { (l[n - 1], back(n - 1, -1)) } else { (l[0], back(0, 1)) });
                    }
                }
                line.extend(all.into_iter().flatten());
            }
            Shape2::Path(p) => {
                if matches!(h.sort, Sort::Band | Sort::Bar) {
                    line.extend(put(p, m).into_iter().flatten());
                }
            }
            _ => {}
        }
    }
    let r = s.shown();
    Some(State { t, r, line, alpha: s.alpha * s.share.clamp(0.0, 1.0), op: a, tip })
}

impl Key {
    fn node(&self) -> usize {
        match self {
            Key::Words(n, ..) | Key::Part(n, ..) | Key::Prop(n, _) | Key::Node(n) => *n,
        }
    }
}

fn near<'a>(goals: &'a [Goal], h: &Hand) -> impl Iterator<Item = &'a Goal> + use<'a> {
    let own = h.want.node();
    goals.iter().filter(move |g| g.key.node() != own || matches!(g.key, Key::Words(_, Some(_), ..)))
}

fn goals(film: &Film, k: usize, shot: &Shot, said: &[Said]) -> Vec<Goal> {
    let nodes = &film.scenes[k].nodes;
    let frame = film.w as f64 * film.h as f64;
    let mut out = vec![];
    let mut lines: Vec<Vec<&Said>> = vec![];
    for w in said {
        match lines.iter_mut().find(|l| (l[0].node, l[0].piece, l[0].row) == (w.node, w.piece, w.row)) {
            Some(l) => l.push(w),
            None => lines.push(vec![w]),
        }
    }
    for l in &mut lines {
        l.sort_by_key(|w| w.range.0);
        for a in 0..l.len() {
            let mut r = l[a].rect;
            for b in a..l.len().min(a + 14) {
                r = r.union(l[b].rect);
                out.push(Goal { key: Key::Words(l[a].node, l[a].piece, l[a].range.0, l[b].range.1), name: l[a..=b].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), r, alpha: l[a..=b].iter().map(|w| w.alpha).fold(1.0, f64::min), em: l[a].em });
            }
        }
    }
    let mut blocks: Vec<(usize, Rect, f64, f64, usize)> = vec![];
    for l in &lines {
        let r = l.iter().map(|w| w.rect).reduce(|a, b| a.union(b)).unwrap_or_default();
        match blocks.iter_mut().find(|b| b.0 == l[0].node && l[0].piece.is_none()) {
            Some(b) => (b.1, b.4) = (b.1.union(r), b.4 + 1),
            None => blocks.push((l[0].node, r, l[0].alpha, l[0].em, 1)),
        }
    }
    out.extend(blocks.into_iter().filter(|b| b.4 > 1).map(|b| Goal { key: Key::Node(b.0), name: nodes[b.0].label.clone(), r: b.1, alpha: b.2, em: b.3 }));
    for f in &shot.facts {
        let n = &nodes[f.node];
        if f.node == 0 || f.opacity < 0.02 || n.quiet {
            continue;
        }
        match &n.kind {
            Kind::Clip(c) if c.spots.is_some() => {
                let Some(s) = &c.spots else { continue };
                for (i, r, _) in f.props.iter().filter(|p| s.names[p.0].1) {
                    out.push(Goal { key: Key::Prop(f.node, *i), name: s.names[*i].0.clone(), r: *r, alpha: f.opacity, em: 0.0 });
                }
            }
            Kind::Drawing(d) if !d.photo => {
                for (j, p) in d.parts.iter().enumerate().filter(|p| p.1.0.starts_with('#')) {
                    if let Some((r, a)) = f.parts.iter().filter(|x| (p.1..p.2).contains(&x.0)).map(|x| (x.1, x.2)).reduce(|a, b| (a.0.union(b.0), a.1.max(b.1))) {
                        out.push(Goal { key: Key::Part(f.node, j, 0), name: p.0.clone(), r, alpha: a, em: 0.0 });
                    }
                }
                if let Some(r) = f.drawn.iter().copied().reduce(|a, b| a.union(b)) {
                    out.push(Goal { key: Key::Node(f.node), name: n.label.clone(), r, alpha: f.opacity, em: 0.0 });
                }
            }
            Kind::Image(..) | Kind::Drawing(_) | Kind::Lottie(_) | Kind::Clip(_) if area(f.rect) < frame * 0.6 => out.push(Goal { key: Key::Node(f.node), name: n.label.clone(), r: f.rect, alpha: f.opacity, em: 0.0 }),
            Kind::Box if (n.label.contains('#') || !n.style.fills.is_empty()) && area(f.rect) < frame * 0.5 => out.push(Goal { key: Key::Node(f.node), name: n.label.clone(), r: f.rect, alpha: f.opacity, em: 0.0 }),
            _ => {}
        }
    }
    out
}

fn room(g: &Goal, side: f64) -> f64 {
    if g.em > 0.0 { g.em * 0.22 } else { side * 0.013 }
}

fn told_at(r: Rect) -> String {
    format!("x {:.0} y {:.0}, {:.0}×{:.0}", r.x0, r.y0, r.width(), r.height())
}

fn walk(v: Vec2) -> String {
    let all: Vec<String> = [(v.x, "right", "left"), (v.y, "down", "up")].iter().filter(|p| p.0.abs() >= 1.5).map(|p| format!("{:.0} px {}", p.0.abs(), if p.0 > 0.0 { p.1 } else { p.2 })).collect();
    if all.is_empty() { "0 px".into() } else { all.join(" and ") }
}

fn quoted(g: &Goal) -> String {
    if matches!(g.key, Key::Words(..)) { format!("\"{}\"", g.name) } else { g.name.clone() }
}

fn aim(film: &Film, k: usize, g: &Goal) -> String {
    match &g.key {
        Key::Words(n, p, a, _) => {
            let phrase = g.name.trim_end_matches([',', '.', ';', ':', '!', '?']);
            let before: usize = spot::word(film, k, phrase).iter().take_while(|w| match w {
                Want::Words(m, s, _) => m < n || m == n && matches!(s, spot::End::Front(v) if v < a),
                Want::Letters(m, q, r) => m < n || m == n && (Some(*q) < *p || Some(*q) == *p && r.0 < *a),
                _ => false,
            }).count();
            format!("'{}'{}", phrase.replace('"', ""), if before > 0 { format!(" {}", before + 1) } else { String::new() })
        }
        _ => {
            let own = |s: &str| s.split([' ', '"']).find(|w| w.contains('#')).map(|w| w[w.find('#').unwrap_or(0)..].to_string());
            own(&g.name).unwrap_or_else(|| g.name.split(" \"").next().unwrap_or("").to_string())
        }
    }
}

fn offer(film: &Film, k: usize, g: &Goal, look: &str, t: f64) -> String {
    let on = aim(film, k, g);
    if on.starts_with(['#', '.', '\'']) { format!("<mark on=\"{on}\" look=\"{look}\" at=\"{t:.1}s\"/>") } else { format!("give {on} an id, then <mark on=\"#id\" look=\"{look}\" at=\"{t:.1}s\"/>") }
}

fn hit(line: &[Point], r: Rect) -> bool {
    let r = r.inflate(-(r.width() * 0.04).clamp(1.0, 6.0), -(r.height() * 0.08).clamp(1.5, 8.0));
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return false;
    }
    line.windows(2).any(|w| {
        let n = (w[0].distance(w[1]) / 3.0).ceil().clamp(1.0, 800.0) as usize;
        (0..=n).any(|i| r.contains(w[0].lerp(w[1], i as f64 / n as f64)))
    })
}

struct Now {
    t: f64,
    goals: Vec<Goal>,
    said: Vec<Said>,
    own: Vec<Option<State>>,
    marks: Vec<(crate::marks::Drawn, Vec<String>)>,
}

fn look_of(s: Sort) -> &'static str {
    match s {
        Sort::Frame => "box",
        Sort::Ring => "ring",
        Sort::Band => "highlight",
        Sort::Bar => "underline",
        Sort::Hole => "spotlight",
        Sort::Arrow => "arrow",
    }
}

fn frames(film: &Film, k: usize, hands: &[Hand]) -> Vec<Now> {
    let s = &film.scenes[k];
    let n = (s.dur * film.fps as f64).round().max(1.0) as usize;
    (0..n).into_par_iter().map(|i| {
        let t = i as f64 / film.fps as f64;
        let mut shot = draw::alone(film, k, t);
        let own: Vec<Option<State>> = hands.iter().map(|h| state(film, k, &shot, h, t)).collect();
        let said = words(film, k, &shot);
        let goals = if own.iter().any(Option::is_some) { goals(film, k, &shot, &said) } else { vec![] };
        let marks = if s.marks.is_empty() {
            vec![]
        } else {
            crate::marks::draw(film, k, t, &mut shot, 0, 0);
            shot.marks.iter().map(|d| (d.clone(), crossed(d, &said))).collect()
        };
        Now { t, goals, said, own, marks }
    }).collect()
}

fn crossed(d: &crate::marks::Drawn, said: &[Said]) -> Vec<String> {
    said.iter().filter(|w| w.alpha > 0.3 && both(w.rect, d.target) < area(w.rect) * 0.5).filter(|w| d.lines.iter().any(|l| hit(&l.0.path_elements(0.1).collect::<Vec<_>>().iter().filter_map(|e| e.end_point()).collect::<Vec<_>>(), w.rect)) || d.tag.is_some_and(|t| both(t, w.rect) > area(w.rect) * 0.04)).map(|w| w.text.clone()).collect()
}

fn follow<'a>(n: &'a Now, key: &Key) -> Option<&'a Goal> {
    n.goals.iter().find(|g| g.key == *key)
}

pub fn check(film: &Film) -> Vec<Problem> {
    let mut out = vec![];
    let old = draw::TELL.swap(true, Ordering::Relaxed);
    for k in 0..film.scenes.len() {
        let hands = hands(film, k);
        if hands.is_empty() && film.scenes[k].marks.is_empty() {
            continue;
        }
        let all = frames(film, k, &hands);
        for (i, h) in hands.iter().enumerate() {
            out.extend(one(film, k, h, i, &all));
        }
        engine(film, k, &all, &mut out);
    }
    draw::TELL.store(old, Ordering::Relaxed);
    out
}

fn problem(film: &Film, k: usize, error: bool, name: &str, text: String, time: (f64, f64)) -> Problem {
    let start = film.scenes[k].start;
    Problem { error, code: "mark", text, place: format!("{} {name}", film.scenes[k].id), time: Some((start + time.0, start + time.1)) }
}

fn best<'a>(goals: &'a [Goal], r: Rect, side: f64, h: &Hand) -> Option<(f64, &'a Goal)> {
    let sort = h.sort;
    near(goals, h).filter(|g| g.alpha > 0.3 && area(g.r) > 9.0).map(|g| {
        let pad = if sort == Sort::Band { g.em * 0.08 } else { room(g, side) };
        let fit = alike(r, g.r.inflate(pad, pad)) - if matches!(g.key, Key::Words(..) | Key::Prop(..)) { 0.0 } else { 0.03 };
        let one = |a: f64, b: f64| a.min(b) / a.max(b).max(1.0);
        let like = one(r.width(), g.r.width() + pad * 2.0) * one(r.height(), g.r.height() + pad * 2.0);
        (fit, g, if fit > 0.05 { fit + like } else { fit })
    }).max_by(|a, b| a.2.total_cmp(&b.2)).map(|b| (b.0, b.1))
}

fn one(film: &Film, k: usize, h: &Hand, i: usize, all: &[Now]) -> Vec<Problem> {
    let (w, hh) = (film.w as f64, film.h as f64);
    let side = w.min(hh);
    let step = 1.0 / film.fps as f64;
    let live: Vec<(usize, &State)> = all.iter().enumerate().filter_map(|(n, x)| x.own[i].as_ref().map(|s| (n, s))).collect();
    let top = live.iter().map(|x| x.1.alpha).fold(0.0, f64::max);
    if top < 0.12 {
        return vec![];
    }
    let big = live.iter().map(|x| area(x.1.r)).fold(0.0, f64::max);
    let full: Vec<(usize, &State)> = live.iter().copied().filter(|x| x.1.alpha > top * 0.85 && (area(x.1.r) > big * 0.8 || h.sort == Sort::Arrow && area(x.1.r) > big * 0.6)).collect();
    if full.is_empty() {
        return vec![];
    }
    if h.sort == Sort::Arrow {
        return point(film, k, h, all, &full);
    }
    if h.sort == Sort::Bar {
        return bar(film, k, h, i, all, &full);
    }
    let picks: Vec<&(usize, &State)> = (0..9).map(|n| &full[(full.len() - 1) * n / 8]).collect();
    let fits: Vec<Option<(f64, &Goal)>> = picks.iter().map(|(n, s)| best(&all[*n].goals, s.r, side, h)).collect();
    let Some(at) = (0..picks.len()).filter(|n| fits[*n].is_some()).max_by(|a, b| fits[*a].map_or(0.0, |f| f.0).total_cmp(&fits[*b].map_or(0.0, |f| f.0)).then(b.cmp(a))) else { return vec![] };
    let Some((fit, goal)) = fits[at] else { return vec![] };
    let goal = goal.clone();
    let (n0, s0) = *picks[at];
    let mut out = vec![];
    let look = look_of(h.sort);
    let what = match h.sort { Sort::Frame => "box", Sort::Ring => "ring", Sort::Band => "band of colour", Sort::Hole => "bright opening", _ => "mark" };
    let life = (full[0].1.t, full[full.len() - 1].1.t + step);
    let since = live.iter().find(|x| x.1.alpha > top * 0.5).map_or(life.0, |x| x.1.t);
    let r = s0.r;
    let pad = if h.sort == Sort::Band { goal.em * 0.08 } else { room(&goal, side) };
    let ideal = goal.r.inflate(pad, pad);
    let fix = format!("Better: {}. By hand it belongs at {} and stands at {}", offer(film, k, &goal, look, since), told_at(ideal), told_at(r));
    let words: Vec<&Said> = all[n0].said.iter().filter(|w| w.alpha > 0.4 && w.node != h.want.node()).collect();
    let cut: Vec<&&Said> = words.iter().filter(|w| if h.sort == Sort::Band {
        let x = both(r, w.rect) / area(w.rect).max(1.0);
        let high = (r.y1.min(w.rect.y1) - r.y0.max(w.rect.y0)) / w.rect.height().max(1.0);
        let wide = (r.x1.min(w.rect.x1) - r.x0.max(w.rect.x0)) / w.rect.width().max(1.0);
        x > 0.02 && high > 0.3 && wide > 0.05 && wide < 0.93 && (1.0 - wide) * w.rect.width() > w.em * 0.12 && wide * w.rect.width() > w.em * 0.12
    } else {
        hit(&s0.line, w.rect)
    }).collect();
    let tight = area(r) < area(ideal).max(side * side * 0.002) * 5.0;
    let outside = 1.0 - both(r, goal.r) / area(goal.r).max(1.0);
    let shift = goal.r.center() - r.center();
    let close_by = fit > 0.22 || h.told;
    let line_like = h.sort != Sort::Band || r.height() < goal.em * 2.1 && r.height() > goal.em * 0.35 && s0.op < words.iter().map(|w| w.op).max().unwrap_or(0);
    if !cut.is_empty() && close_by && tight && line_like {
        let names: Vec<String> = cut.iter().take(3).map(|w| format!("\"{}\"", w.text)).collect();
        let sure = h.told || matches!(h.sort, Sort::Ring | Sort::Hole) || cut.len() < 3 && fit > 0.3;
        let inside = |w: &Said| both(w.rect, goal.r) > area(w.rect) * 0.5;
        if h.sort != Sort::Band && outside < 0.02 && !cut.iter().any(|w| inside(w)) {
            out.push(problem(film, k, false, &h.name, format!("this {what} fits around {} but its line runs over {} beside it. {fix}", quoted(&goal), names.join(" and ")), life));
            return out;
        }
        let how = if shift.hypot() < 3.0 { "but is too small for it".to_string() } else { format!("and its centre is off by {}", walk(-shift)) };
        let miss = if outside > 0.02 { format!(", {:.0}% of {} is outside", outside * 100.0, quoted(&goal)) } else { String::new() };
        out.push(problem(film, k, sure, &h.name, format!("this {what} cuts through {}{miss}. It probably means {}, {how}. {fix}", names.join(" and "), quoted(&goal)), life));
        return out;
    }
    let inside: Vec<&Goal> = near(&all[n0].goals, h).filter(|g| g.alpha > 0.3 && both(g.r, r) > area(g.r) * 0.6).collect();
    if inside.is_empty() && matches!(h.sort, Sort::Ring | Sort::Frame | Sort::Hole) && area(r) < w * hh * 0.12 {
        let like = |g: &&Goal| { let t = g.r.inflate(room(g, side), room(g, side)); let one = |a: f64, b: f64| (a / b).max(b / a); one(t.width(), r.width()) < 1.45 && one(t.height(), r.height()) < 1.6 };
        let close = |g: &Goal| { let d = g.r.center() - r.center(); (d.x.abs() / (r.width() + g.r.width())).max(d.y.abs() / (r.height() + g.r.height())) };
        let cand = near(&all[n0].goals, h).filter(|g| g.alpha > 0.5).filter(like).filter(|g| close(g) < if h.told { 1.8 } else { 1.0 }).min_by(|a, b| close(a).total_cmp(&close(b)));
        if let Some(g) = cand {
            let ideal = g.r.inflate(room(g, side), room(g, side));
            out.push(problem(film, k, h.told, &h.name, format!("this {what} surrounds nothing. {} beside it has its size: move it {}. Better: {}. By hand it belongs at {} and stands at {}", quoted(g), walk(g.r.center() - r.center()), offer(film, k, g, look, since), told_at(ideal), told_at(r)), life));
            return out;
        }
        if h.told && h.sort != Sort::Frame {
            out.push(problem(film, k, false, &h.name, format!("this {what} surrounds nothing the engine knows: no word, no named part, no element is inside x {:.0} y {:.0}, {:.0}×{:.0}. Inside a picture that can be right: `postyframes where picture.jpg` tells exact places, and <mark on=\"#photo 60% 30% 12% 8%\"/> keeps it there", r.x0, r.y0, r.width(), r.height()), life));
            return out;
        }
    }
    if fit > 0.25 && tight && h.sort != Sort::Band {
        let gaps = [goal.r.x0 - r.x0, r.x1 - goal.r.x1, goal.r.y0 - r.y0, r.y1 - goal.r.y1];
        let lop = |a: f64, b: f64, size: f64| (a - b).abs() > (size * 0.16).max(side * 0.008) && a.min(b) < a.max(b) * 0.3;
        let (x, y) = (lop(gaps[0], gaps[1], goal.r.height().min(goal.r.width())), lop(gaps[2], gaps[3], goal.r.height()));
        if (x || y) && (h.told || h.sort != Sort::Frame) {
            out.push(problem(film, k, false, &h.name, format!("this {what} stands crooked around {}: room left {:.0}, right {:.0}, above {:.0}, below {:.0} px, so its centre is off by {}. {fix}", quoted(&goal), gaps[0], gaps[1], gaps[2], gaps[3], walk(-shift)), life));
            return out;
        }
    }
    let below = all[n0].said.iter().filter(|w| both(w.rect, goal.r) > area(w.rect) * 0.5).map(|w| w.op).max();
    let above = below.is_none_or(|b| s0.op > b);
    let words = matches!(goal.key, Key::Words(..) | Key::Prop(..));
    if fit < 0.2 || !tight || !h.told && (h.sort == Sort::Band || !above || !words || h.sort == Sort::Frame && fit < 0.4) {
        return out;
    }
    out.extend(along(film, k, h, i, all, &live, &goal, (n0, top), what, look, since));
    out
}

#[allow(clippy::too_many_arguments)]
fn along(film: &Film, k: usize, h: &Hand, i: usize, all: &[Now], live: &[(usize, &State)], goal: &Goal, (n0, top): (usize, f64), what: &str, look: &str, since: f64) -> Option<Problem> {
    let side = (film.w as f64).min(film.h as f64);
    let fps = film.fps as f64;
    let step = 1.0 / fps;
    let base = follow(&all[n0], &goal.key)?.r;
    let own0 = all[n0].own[i].as_ref()?.r;
    let size = |n: usize| follow(&all[n], &goal.key).map(|g| (g.r.width() / base.width().max(1.0)).max(0.05));
    let gap = |n: usize, late: usize| -> Option<Vec2> {
        let g = follow(&all[n.checked_sub(late)?], &goal.key).filter(|g| g.alpha > 0.7)?;
        let s = all[n].own[i].as_ref().filter(|s| s.alpha > top * 0.6 && area(s.r) > area(own0) * 0.55)?;
        Some((s.r.center() - g.r.center()) / size(n)?)
    };
    let spread = |v: &[Vec2]| {
        let f = |g: fn(&Vec2) -> f64| v.iter().map(g).fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x), a.1.max(x)));
        let (x, y) = (f(|v| v.x), f(|v| v.y));
        (x.1 - x.0).hypot(y.1 - y.0)
    };
    let set = |late: usize| -> Vec<(usize, Vec2)> { (0..all.len()).filter_map(|n| gap(n, late).map(|g| (n, g))).collect() };
    let now = set(0);
    if now.len() > 3 {
        let spots: Vec<Vec2> = now.iter().filter_map(|x| follow(&all[x.0], &goal.key)).map(|g| g.r.center().to_vec2()).collect();
        let own: Vec<Vec2> = now.iter().filter_map(|x| all[x.0].own[i].as_ref()).map(|s| s.r.center().to_vec2()).collect();
        let (far, went) = (spread(&spots), spread(&own));
        let g0 = own0.center() - base.center();
        let good = (base.height() * 0.3).max(side * 0.012);
        let first = now.iter().position(|x| (x.1 - g0).hypot() < good);
        let tail: Vec<Vec2> = if went > far * 0.4 { now.iter().map(|x| x.1).collect() } else { now.iter().skip(first.unwrap_or(0)).map(|x| x.1).collect() };
        let off = spread(&tail);
        let long = now.iter().filter(|x| (x.1 - g0).hypot() > good).count();
        if far > side * 0.02 && off > good && off > far * 0.06 && long > 3 {
            let worst = now.iter().max_by(|a, b| (a.1 - g0).hypot().total_cmp(&(b.1 - g0).hypot()))?;
            let lag = (1..=18).map(|n| (spread(&set(n).iter().map(|x| x.1).collect::<Vec<_>>()), n)).filter(|x| x.0 < off * 0.35).min_by(|a, b| (a.0 + a.1 as f64 * 0.01 * off).total_cmp(&(b.0 + b.1 as f64 * 0.01 * off)));
            let span = (now.iter().find(|x| (x.1 - g0).hypot() > good).map_or(since, |x| all[x.0].t), now.iter().rev().find(|x| (x.1 - g0).hypot() > good).map_or(since, |x| all[x.0].t) + step);
            let text = match lag.filter(|_| went > far * 0.4) {
                Some((_, n)) => format!("this {what} runs {n} frame{} behind {}, up to {:.0} px at {:.2} s. Give both the same movement {:.2} s earlier, or let it follow by itself: {}", if n == 1 { "" } else { "s" }, quoted(goal), (worst.1 - g0).hypot(), film.scenes[k].start + all[worst.0].t, n as f64 * step, offer(film, k, goal, look, since)),
                None => format!("this {what} does not go with {}: {} moves {:.0} px, the {what} {:.0} px, so they are {:.0} px apart at {:.2} s. Let it follow by itself: {}", quoted(goal), quoted(goal), far, went, (worst.1 - g0).hypot(), film.scenes[k].start + all[worst.0].t, offer(film, k, goal, look, since)),
            };
            return Some(problem(film, k, true, &h.name, text, span));
        }
    }
    let ratio: Vec<(usize, f64)> = now.iter().filter_map(|x| {
        let (g, s) = (follow(&all[x.0], &goal.key)?.r, all[x.0].own[i].as_ref()?.r);
        Some((x.0, (s.width() / g.width().max(1.0)) / (own0.width() / base.width().max(1.0))))
    }).collect();
    let worse: Vec<&(usize, f64)> = ratio.iter().filter(|r| r.1.max(1.0 / r.1.max(1e-6)) > 1.13).collect();
    if worse.len() > 5 {
        let at = worse.iter().max_by(|a, b| (a.1.max(1.0 / a.1)).total_cmp(&(b.1.max(1.0 / b.1))))?;
        let g = follow(&all[at.0], &goal.key)?.r;
        return Some(problem(film, k, true, &h.name, format!("this {what} keeps its size while {} changes to {:.0}×{:.0} px at {:.2} s: it is then {:.0}% too {}. Let it follow by itself: {}", quoted(goal), g.width(), g.height(), film.scenes[k].start + all[at.0].t, (at.1.max(1.0 / at.1) - 1.0) * 100.0, if at.1 < 1.0 { "small" } else { "large" }, offer(film, k, goal, look, since)), (all[worse[0].0].t, all[worse[worse.len() - 1].0].t + step)));
    }
    if !h.told && !matches!(h.sort, Sort::Ring | Sort::Hole) {
        return None;
    }
    let first = live.iter().find(|x| x.1.alpha > top * 0.5)?.0;
    let last = live.iter().rev().find(|x| x.1.alpha > top * 0.5)?.0;
    let there: Vec<usize> = (0..all.len()).filter(|n| follow(&all[*n], &goal.key).is_some_and(|g| g.alpha > 0.15)).collect();
    let (a, b) = (*there.first()?, *there.last()?);
    if a > first + (fps * 0.2) as usize {
        return Some(problem(film, k, true, &h.name, format!("this {what} is there {:.1} s before {}, so it surrounds nothing until {:.2} s. Start it at {:.1}s, or: {}", (a - first) as f64 * step, quoted(goal), film.scenes[k].start + all[a].t, all[a].t + 0.2, offer(film, k, goal, look, all[a].t + 0.2)), (all[first].t, all[a].t)));
    }
    if last > b + (fps * 0.2) as usize {
        return Some(problem(film, k, true, &h.name, format!("this {what} stays {:.1} s after {} is gone. End it at {:.1}s, or: {}, which leaves with it", (last - b) as f64 * step, quoted(goal), all[b].t, offer(film, k, goal, look, since)), (all[b].t, all[last].t)));
    }
    None
}

fn bar(film: &Film, k: usize, h: &Hand, i: usize, all: &[Now], full: &[(usize, &State)]) -> Vec<Problem> {
    let widest = full.iter().map(|x| x.1.r.width()).fold(0.0, f64::max);
    let full: Vec<&(usize, &State)> = full.iter().filter(|x| x.1.r.width() > widest * 0.98).collect();
    let (n0, s) = *full[full.len() / 2];
    let r = s.r;
    let life = (full[0].1.t, full[full.len() - 1].1.t + 1.0 / film.fps as f64);
    let y = r.center().y;
    let lines = near(&all[n0].goals, h).filter(|g| matches!(g.key, Key::Words(..)) && g.alpha > 0.4 && g.em > r.height() * 1.6);
    let base = |g: &Goal| all[n0].said.iter().find(|w| matches!(&g.key, Key::Words(n, p, a, _) if w.node == *n && w.piece == *p && w.range.0 == *a)).map_or(g.r.y1, |w| w.base);
    let fits: Vec<(f64, &Goal, f64)> = lines.filter_map(|g| {
        let up = (base(g) - y) / g.em;
        let wide = (r.x1.min(g.r.x1) - r.x0.max(g.r.x0)).max(0.0);
        (wide > r.width().min(g.r.width()) * 0.35 && (-0.34..0.95).contains(&up)).then(|| ((r.x0 - g.r.x0).abs() + (r.x1 - g.r.x1).abs() + 2.0 * (r.width() - g.r.width()).abs() + (up + 0.1).abs() * g.em * 0.3, g, up))
    }).collect();
    let Some((_, g, up)) = fits.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { return vec![] };
    let em = g.em;
    let pen = r.height().max(em * 0.05);
    let ideal = Rect::new(g.r.x0, g.r.y1 + em * 0.08, g.r.x1, g.r.y1 + em * 0.08 + pen);
    let offer = offer(film, k, g, "underline", life.0);
    let fix = format!("Better: {offer}. By hand it belongs at {} and stands at {}", told_at(ideal), told_at(r));
    let low = r.y0 < base(g) - em * 0.05;
    if low && up < 0.16 {
        return vec![problem(film, k, h.told || h.sort == Sort::Bar && up > 0.02, &h.name, format!("this line cuts through the feet of {}: it is {:.0} px too high for an underline. {fix}", quoted(g), base(g) + em * 0.1 - y), life)];
    }
    let (a, b) = (r.x0 - g.r.x0, r.x1 - g.r.x1);
    let mid = |x: f64| all[n0].said.iter().find(|w| matches!(&g.key, Key::Words(n, p, ..) if w.node == *n && w.piece == *p) && (w.rect.center().y - g.r.center().y).abs() < em * 0.6 && x > w.rect.x0 + em * 0.22 && x < w.rect.x1 - em * 0.22);
    let loose = [(r.x0, "starts", a), (r.x1, "ends", b)].into_iter().filter_map(|(x, say, d)| mid(x).filter(|_| d.abs() > em * 0.22).map(|w| (say, w.text.clone(), d))).next();
    if let Some((say, word, _)) = loose.filter(|_| h.told || matches!(h.want, Want::Pieces(..)) || r.width() > g.r.width() * 0.75 && up > -0.3 && r.width() > em * 1.5) {
        let error = h.told;
        return vec![problem(film, k, error, &h.name, format!("this line {say} in the middle of \"{word}\". It probably means {}: its centre is off by {}. {fix}", quoted(g), walk(Vec2::new(r.center().x - g.r.center().x, 0.0))), life)];
    }
    let live: Vec<(usize, &State)> = all.iter().enumerate().filter_map(|(n, x)| x.own[i].as_ref().map(|s| (n, s))).collect();
    let top = live.iter().map(|x| x.1.alpha).fold(0.0, f64::max);
    if (a.abs() + b.abs()) < em * 1.2 || h.told {
        return along(film, k, h, i, all, &live, g, (n0, top), "line", "underline", life.0).into_iter().collect();
    }
    vec![]
}

fn point(film: &Film, k: usize, h: &Hand, all: &[Now], full: &[(usize, &State)]) -> Vec<Problem> {
    let (w, hh) = (film.w as f64, film.h as f64);
    let side = w.min(hh);
    let (n0, s) = full[full.len() * 2 / 3];
    let Some((tip, way)) = s.tip else { return vec![] };
    if s.r.width() > w * 0.6 && !h.told {
        return vec![];
    }
    let way = spot::unit(way);
    let life = (full[0].1.t, full[full.len() - 1].1.t + 1.0 / film.fps as f64);
    let list: Vec<&Goal> = near(&all[n0].goals, h).filter(|g| g.alpha > 0.4 && area(g.r) < w * hh * 0.35).collect();
    let reach = side * 0.13;
    let hits = |g: &&&Goal| (0..=14).any(|n| g.r.inflate(side * 0.022, side * 0.022).contains(tip + way * reach * n as f64 / 14.0));
    let into: Vec<&&Goal> = list.iter().filter(hits).collect();
    if let Some(word) = all[n0].said.iter().find(|x| x.alpha > 0.4 && x.rect.inflate(-x.em * 0.08, -x.em * 0.08).contains(tip)) {
        let g = Goal { key: Key::Words(word.node, word.piece, word.range.0, word.range.1), name: word.text.clone(), r: word.rect, alpha: 1.0, em: word.em };
        let back = (0..200).map(|n| n as f64 * 2.0).find(|d| !word.rect.inflate(side * 0.012, side * 0.012).contains(tip - way * *d)).unwrap_or(0.0);
        return vec![problem(film, k, h.told, &h.name, format!("the tip of this arrow lies on the letters of \"{}\" at {:.0},{:.0}: move it {}. Better: {}", word.text, tip.x, tip.y, walk(way * -back), offer(film, k, &g, "arrow", life.0)), life)];
    }
    if !into.is_empty() {
        return vec![];
    }
    let far = |g: &Goal| { let p = Point::new(tip.x.clamp(g.r.x0, g.r.x1), tip.y.clamp(g.r.y0, g.r.y1)); (p - tip).hypot() };
    let ahead = |g: &Goal| (g.r.center() - tip).dot(way) > 0.0;
    let near = list.iter().filter(|g| far(g) < side * if h.told { 0.7 } else { 0.45 } && (ahead(g) || h.told)).min_by(|a, b| (far(a) * if ahead(a) { 1.0 } else { 1.6 }).total_cmp(&(far(b) * if ahead(b) { 1.0 } else { 1.6 })));
    let Some(g) = near else { return vec![] };
    let whole = list.iter().filter(|x| matches!((&x.key, &g.key), (Key::Words(a, b, ..), Key::Words(c, d, ..)) if a == c && b == d) && (x.r.y0 - g.r.y0).abs() < g.em * 0.4).max_by(|a, b| a.r.width().total_cmp(&b.r.width())).filter(|x| x.name.len() < 28).unwrap_or(g);
    let p = Point::new(tip.x.clamp(whole.r.x0, whole.r.x1), tip.y.clamp(whole.r.y0, whole.r.y1));
    vec![problem(film, k, h.told, &h.name, format!("this arrow points at nothing: within {reach:.0} px of its tip at {:.0},{:.0} there is no word and no element. The nearest is {}, {}. Better: {}", tip.x, tip.y, quoted(whole), walk(p - tip), offer(film, k, whole, "arrow", life.0)), life)]
}

fn engine(film: &Film, k: usize, all: &[Now], out: &mut Vec<Problem>) {
    let s = &film.scenes[k];
    let (w, h) = (film.w as f64, film.h as f64);
    let step = 1.0 / film.fps as f64;
    for (n, m) in s.marks.iter().enumerate() {
        let place = format!("mark {}", m.name);
        if m.at >= s.dur - step {
            out.push(problem(film, k, true, &place, format!("it starts at {:.1} s, but the scene ends at {:.1} s. Use a time up to {:.1}s", m.at, s.dur, (s.dur - m.time - 0.6).max(0.0)), (s.dur - step, s.dur)));
            continue;
        }
        if m.until <= m.at + step {
            out.push(problem(film, k, true, &place, format!("until ({:.1} s) comes before it starts ({:.1} s), so it never shows", m.until, m.at), (m.at.min(s.dur), m.at.min(s.dur))));
            continue;
        }
        let span = (m.at, m.until.min(s.dur));
        let on: Vec<(f64, &(crate::marks::Drawn, Vec<String>))> = all.iter().filter_map(|x| x.marks.iter().find(|d| d.0.mark == n && d.0.alpha > 0.1).map(|d| (x.t, d))).filter(|x| x.0 >= m.at - 1e-6).collect();
        if on.is_empty() {
            let mut when: Vec<f64> = vec![];
            let mut cropped = false;
            for i in 0..all.len() {
                let shot = draw::alone(film, k, all[i].t);
                if let Some(p) = find(film, k, &shot, (0, 0), &m.wants) {
                    cropped |= p.share <= 0.01 && p.alpha > 0.3;
                    if p.seen() > 0.3 {
                        when.push(all[i].t);
                    }
                }
            }
            let text = match (when.first(), when.last()) {
                (Some(a), Some(b)) => format!("its target is not in the picture while the mark should show ({:.1} to {:.1} s), so nothing is drawn. The target is there from {a:.1} to {b:.1} s: use at=\"{:.1}s\", or leave at out", span.0, span.1, a + 0.2),
                _ if cropped => "its place lies in the part of the picture that is cut off here, so nothing is drawn. Make the element's shape closer to the picture's, or use object-fit: contain".into(),
                _ => "its target is never visible in this scene, so nothing is drawn".into(),
            };
            out.push(problem(film, k, true, &place, text, span));
            continue;
        }
        let start = on[0].0;
        if start > m.at + 0.25 {
            out.push(problem(film, k, false, &place, format!("it should start at {:.1} s, but its target only shows at {start:.1} s. Use at=\"{:.1}s\", or leave at out: then it waits until the target has arrived", m.at, start + 0.1), (m.at, start)));
        }
        let long = on.len() as f64 * step;
        if long < m.time + 0.3 && !matches!(m.look, Look::Pointer | Look::Tap) {
            out.push(problem(film, k, false, &place, format!("it is on screen for only {long:.1} s, and needs {:.1} s to be drawn. Start it {:.1} s earlier, or give it time=\"{:.1}s\"", m.time, m.time + 0.6 - long, (long * 0.4).max(0.15)), span));
        }
        let done: Vec<&(f64, &(crate::marks::Drawn, Vec<String>))> = on.iter().filter(|x| x.1.0.done > 0.98).collect();
        let crossed: Vec<_> = done.iter().filter(|x| !x.1.1.is_empty()).collect();
        if !matches!(m.look, Look::Magnifier | Look::Spotlight | Look::Pointer | Look::Tap | Look::Highlight) && crossed.len() > done.len() / 5 && !crossed.is_empty() {
            let d = crossed[0].1;
            let tag = d.0.tag.is_some_and(|t| all.iter().find(|x| (x.t - crossed[0].0).abs() < step * 0.5).is_some_and(|x| x.said.iter().any(|w| d.1.contains(&w.text) && both(w.rect, t) > 0.0)));
            let how = if tag || matches!(m.look, Look::Label | Look::Arrow) { "no side is free around the target. Make room there, choose side=\"left\" (right, top, bottom), or use a shorter label" } else { "the lines or words stand too close. A larger line-height or word-spacing gives it room, or use look=\"highlight\"" };
            out.push(problem(film, k, false, &place, format!("it touches {}: {how}", d.1.iter().take(3).map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" and ")), (crossed[0].0, crossed[crossed.len() - 1].0 + step)));
        }
        let lies = |d: &crate::marks::Drawn| d.tag.is_some_and(|t| both(t, d.target) > area(t).min(area(d.target)) * 0.05);
        let over: Vec<_> = done.iter().filter(|x| matches!(m.look, Look::Arrow | Look::Label) && lies(&x.1.0)).collect();
        if over.len() > done.len() / 5 && !over.is_empty() {
            out.push(problem(film, k, false, &place, format!("its label lies on its own target, because there is too little room {}. Leave side out, choose another side, or use a shorter label", if m.side.is_some() { "on that side" } else { "around it" }), (over[0].0, over[over.len() - 1].0 + step)));
        }
        let frame = Rect::new(0.0, 0.0, w, h);
        let lost: Vec<_> = done.iter().filter(|x| m.look != Look::Spotlight && both(x.1.0.target, frame) > area(x.1.0.target) * 0.98 && both(x.1.0.inner, frame) < area(x.1.0.inner) * 0.96).collect();
        if lost.len() > done.len() / 4 && !lost.is_empty() {
            out.push(problem(film, k, false, &place, format!("a part of it is outside the frame ({}). Move the target away from the edge, or give a smaller room", told_at(lost[0].1.0.inner)), (lost[0].0, lost[lost.len() - 1].0 + step)));
        }
    }
}

pub fn facts(film: &Film, t: f64) -> Vec<String> {
    let k = film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0);
    let at = t - film.scenes[k].start;
    let old = draw::TELL.swap(true, Ordering::Relaxed);
    let mut shot = draw::alone(film, k, at);
    let hands = hands(film, k);
    let said = words(film, k, &shot);
    let mut out = vec![];
    let side = (film.w as f64).min(film.h as f64);
    let whole = if hands.is_empty() { vec![] } else { goals(film, k, &shot, &said) };
    for h in &hands {
        let Some(s) = state(film, k, &shot, h, at).filter(|s| s.alpha > 0.1) else { continue };
        let list: Vec<Goal> = near(&whole, h).cloned().collect();
        if let Some((tip, way)) = s.tip {
            let way = spot::unit(way);
            let hit = list.iter().filter(|g| g.alpha > 0.3).filter(|g| (0..=14).any(|n| g.r.inflate(side * 0.022, side * 0.022).contains(tip + way * side * 0.13 * n as f64 / 14.0))).min_by(|a, b| area(a.r).total_cmp(&area(b.r)));
            out.push(format!("drawn arrow {}: tip at {:.0},{:.0}, points at {}", h.name, tip.x, tip.y, hit.map_or("nothing".into(), quoted)));
            continue;
        }
        let Some((fit, g)) = best(&list, s.r, side, h).filter(|b| b.0 > 0.2 || h.told) else { continue };
        if h.sort == Sort::Frame && !h.told && fit < 0.4 || h.sort == Sort::Bar && !h.told || h.sort == Sort::Band && !h.told && fit < 0.5 {
            continue;
        }
        let outside = 1.0 - both(s.r, g.r) / area(g.r).max(1.0);
        let cut: Vec<String> = said.iter().filter(|w| w.alpha > 0.3 && h.sort != Sort::Band && h.sort != Sort::Bar && hit(&s.line, w.rect)).take(3).map(|w| format!("\"{}\"", w.text)).collect();
        out.push(format!("drawn {} {}: {}; closest to {} ({}), centre off by {}, {:.0}% of it outside{}", look_of(h.sort), h.name, told_at(s.r), quoted(g), told_at(g.r), walk(s.r.center() - g.r.center()), outside * 100.0, if cut.is_empty() { ", cuts no word".into() } else { format!(", cuts {}", cut.join(" and ")) }));
    }
    if !film.scenes[k].marks.is_empty() {
        crate::marks::draw(film, k, at, &mut shot, 0, 0);
        for d in &shot.marks {
            let m = &film.scenes[k].marks[d.mark];
            let r = d.inner;
            let mut say = vec![told_at(r), format!("its target {}", told_at(d.target))];
            if matches!(m.look, Look::Ring | Look::Box | Look::Highlight | Look::Spotlight | Look::Magnifier) {
                let outside = 1.0 - both(r, d.target) / area(d.target).max(1.0);
                say.push(format!("room left {:.0}, right {:.0}, above {:.0}, below {:.0} px", d.target.x0 - r.x0, r.x1 - d.target.x1, d.target.y0 - r.y0, r.y1 - d.target.y1));
                say.push(format!("centre off by {}, {:.0}% of the target outside", walk(r.center() - d.target.center()), (outside * 100.0).max(0.0)));
            }
            if let Some(p) = d.tip {
                say.push(format!("its point at {:.0},{:.0}", p.x, p.y));
            }
            if let (Some(t), Some(l)) = (d.tag, &m.label) {
                say.push(format!("label \"{}\" at {}", l.words, told_at(t)));
            }
            let cut = crossed(d, &said);
            if m.look != Look::Magnifier && m.look != Look::Spotlight {
                say.push(if cut.is_empty() { "touches no other word".into() } else { format!("touches {}", cut.iter().take(3).map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")) });
            }
            if matches!(m.look, Look::Ring | Look::Box) {
                let pen = d.lines.first().map_or(0.0, |l| l.1) / 2.0;
                let far = |w: Rect| (w.x0 - r.x1).max(r.x0 - w.x1).max(w.y0 - r.y1).max(r.y0 - w.y1) - pen;
                if let Some((air, w)) = said.iter().filter(|w| w.alpha > 0.3 && both(w.rect, d.target) < area(w.rect) * 0.5).map(|w| (far(w.rect), w)).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|a| a.0 < side * 0.03) {
                    say.push(format!("its line is {:.0} px from \"{}\"{}", air.max(0.0), w.text, if air < side * 0.0023 { ". There is no more room between them: use look=\"underline\" or \"highlight\", or larger letters" } else { "" }));
                }
            }
            if d.done < 0.99 {
                say.push(format!("{:.0}% drawn", d.done * 100.0));
            }
            if d.alpha < 0.98 {
                say.push(format!("opacity {:.2}", d.alpha));
            }
            say.push(format!("on from {:.2} to {:.2} s", film.scenes[k].start + m.at, film.scenes[k].start + m.until.min(film.scenes[k].dur)));
            out.push(format!("mark {}: {}", m.name, say.join("; ")));
        }
        for m in film.scenes[k].marks.iter().enumerate().filter(|m| !shot.marks.iter().any(|d| d.mark == m.0)).map(|m| m.1).take(8) {
            out.push(format!("mark {}: not on screen now; on from {:.2} to {:.2} s", m.name, film.scenes[k].start + m.at, film.scenes[k].start + m.until.min(film.scenes[k].dur)));
        }
    }
    draw::TELL.store(old, Ordering::Relaxed);
    out
}
