use crate::{draw::{self, Canvas}, film::{Film, Kind}, note, style::Fill, tree::{self, Tree, bare}, vector::Ink};
use rayon::prelude::*;
use std::{collections::{BTreeMap, HashMap}, sync::atomic::Ordering};
use vello_cpu::kurbo::Rect;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Words,
    Box,
    Drawn,
    Solid,
    Picture,
    Ground,
}

#[derive(Clone)]
pub struct Spot {
    pub f: usize,
    pub r: Rect,
    pub o: f64,
    pub turn: f64,
    pub size: f64,
    pub look: u64,
    pub order: f64,
}

pub struct Track {
    pub key: String,
    pub who: String,
    pub scene: usize,
    pub sort: Sort,
    pub up: Vec<String>,
    pub words: String,
    pub tints: Vec<String>,
    pub made: u64,
    pub shapes: usize,
    pub many: bool,
    pub node: usize,
    pub calm: bool,
    pub spots: Vec<Spot>,
}

pub struct Story<'a> {
    pub film: &'a Film,
    pub tracks: Vec<Track>,
    pub tree: Tree,
    pub step: f64,
    pub pause: f64,
    pub bodies: Vec<Vec<(crate::doubt::Body, Rect)>>,
}

pub struct Change {
    pub who: String,
    pub scene: usize,
    pub said: Vec<String>,
    pub when: f64,
    pub gone: bool,
    pub up: Vec<String>,
}

pub fn pace(a: f64, b: f64) -> f64 {
    (a.max(b) / 20.0).ceil().max(1.0) / 30.0
}

pub fn area(r: Rect) -> f64 {
    r.width().max(0.0) * r.height().max(0.0)
}

pub fn meet(a: Rect, b: Rect) -> f64 {
    area(Rect::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1)))
}

pub use crate::style::hex;

fn paint(fills: &[Fill]) -> Vec<String> {
    match fills.first() {
        Some(Fill::Solid(c)) if c.components[3] > 0.01 => vec![hex(*c)],
        Some(f @ (Fill::Linear(..) | Fill::Radial(..) | Fill::Conic(..) | Fill::Sheet(_))) => f.tones().into_iter().map(hex).collect(),
        _ => vec![],
    }
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

impl Track {
    pub fn from(&self) -> usize {
        self.spots.first().map_or(0, |s| s.f)
    }

    pub fn to(&self) -> usize {
        self.spots.last().map_or(0, |s| s.f + 1)
    }

    pub fn best(&self) -> Option<&Spot> {
        let top = self.spots.iter().map(|s| s.o).fold(0.0, f64::max);
        let mid = (self.from() + self.to()) as f64 / 2.0;
        self.spots.iter().filter(|s| s.o > top * 0.97).min_by(|a, b| (a.f as f64 - mid).abs().total_cmp(&(b.f as f64 - mid).abs()))
    }

    pub fn calm_at(&self) -> Option<&Spot> {
        let best = self.best()?;
        let still = |i: usize| self.spots.get(i + 1).is_none_or(|n| (n.r.center() - self.spots[i].r.center()).hypot() < 0.8 && (n.o - self.spots[i].o).abs() < 0.01);
        (0..self.spots.len()).filter(|i| self.spots[*i].o > best.o * 0.97 && still(*i)).map(|i| &self.spots[i]).min_by_key(|s| s.f.abs_diff(best.f)).or(Some(best))
    }
}

struct Seen {
    key: String,
    node: usize,
    scene: usize,
    r: Rect,
    o: f64,
    turn: f64,
    size: f64,
    look: u64,
    order: f64,
    tint: Option<String>,
}

fn at(film: &Film, facts: Vec<draw::Fact>, t: f64) -> Vec<Seen> {
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let mut out: Vec<Seen> = vec![];
    let seen = |r: Rect, o: f64| o > 0.05 && area(r) > 1.0 && meet(r, frame) > area(r) * 0.01;
    for (k, f) in facts.into_iter().enumerate() {
        let n = &film.scenes[f.scene].nodes[f.node];
        let base = |key: String, r: Rect, o: f64| Seen { key, node: f.node, scene: f.scene, r, o, turn: f.turn, size: 0.0, look: 0, order: k as f64, tint: None };
        if let Kind::Text(x) = &n.kind {
            if let Some(r) = f.ink.iter().copied().reduce(|a, b| a.union(b)).filter(|r| seen(*r, f.opacity)) {
                let size = n.text(t - film.scenes[f.scene].start).unwrap_or(x).glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale;
                out.push(Seen { size, look: f.look, tint: (!n.style.clip_text).then(|| hex(f.color)), ..base(String::new(), r, f.opacity) });
            }
            continue;
        }
        if f.node == 0 || seen(f.rect, f.opacity) {
            out.push(Seen { look: f.look, ..base(String::new(), f.rect, f.opacity) });
        }
        match &n.kind {
            Kind::Drawing(d) => {
                for (i, (name, range)) in d.named.iter().enumerate().filter(|(i, n)| !d.named[..*i].iter().any(|m| m.0 == n.0)) {
                    let mine = || f.parts.iter().filter(|p| d.named[i..].iter().any(|n| n.0 == *name && n.1.contains(&p.0)) && p.2 > 0.05 && d.pieces[p.0].word.is_none());
                    let Some(r) = mine().map(|p| p.1).reduce(|a, b| a.union(b)) else { continue };
                    let o = mine().map(|p| p.2).fold(0.0, f64::max) * f.opacity;
                    if seen(r, o) {
                        out.push(Seen { turn: mine().next().map_or(0.0, |p| p.3), order: k as f64 + range.end as f64 / (d.pieces.len() + 2) as f64, ..base(name.clone(), r, o) });
                    }
                }
                for (i, r, size, o, _) in &f.words {
                    let o = o * f.opacity;
                    if seen(*r, o) && d.pieces[*i].word.is_some() {
                        out.push(Seen { size: *size, order: k as f64 + (*i as f64 + 1.0) / (d.pieces.len() + 2) as f64, ..base(format!("text {i}"), *r, o) });
                    }
                }
            }
            Kind::Clip(c) => {
                let Some(s) = &c.spots else { continue };
                for (i, full, shown) in &f.props {
                    if s.names[*i].1 && seen(*full, f.opacity) && meet(*shown, frame) > 1.0 {
                        out.push(Seen { turn: 0.0, ..base(s.names[*i].0.clone(), *full, f.opacity) });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn sketch(p: &crate::vector::Piece) -> String {
    format!("{}{:?}{:?}{}{:?}", p.path.to_svg(), p.fill, p.stroke, p.width, p.word)
}

impl<'a> Story<'a> {
    pub fn new(film: &'a Film, src: &str, step: f64) -> Story<'a> {
        let tree = tree::read(src);
        let n = (film.dur / step).round().max(1.0) as usize;
        draw::TELL.store(true, Ordering::Relaxed);
        let every = (0.2 / step).round().max(1.0) as usize;
        let (frames, bodies): (Vec<Vec<Seen>>, Vec<Option<_>>) = (0..n).into_par_iter().map(|k| {
            let t = k as f64 * step + 1e-9;
            let facts = draw::shot(film, t).facts;
            let bodies = k.is_multiple_of(every).then(|| crate::doubt::bodies(film, &facts));
            (at(film, facts, t), bodies)
        }).unzip();
        draw::TELL.store(false, Ordering::Relaxed);
        let mut tracks: Vec<Track> = vec![];
        let mut index: HashMap<(usize, usize, String), usize> = HashMap::new();
        let mut twins: HashMap<(usize, String), usize> = HashMap::new();
        for (f, all) in frames.into_iter().enumerate() {
            for s in all {
                let i = *index.entry((s.scene, s.node, s.key.clone())).or_insert_with(|| {
                    let mut t = Track::made(film, &tree, &s);
                    let k = twins.entry((t.scene, t.key.clone())).or_insert(0);
                    *k += 1;
                    if *k > 1 {
                        t.key += &format!(" ~{k}");
                    }
                    tracks.push(t);
                    tracks.len() - 1
                });
                let t = &mut tracks[i];
                if let Some(c) = s.tint {
                    if t.spots.iter().all(|x| x.o <= s.o + 0.01) {
                        t.tints = vec![c];
                    }
                }
                t.spots.push(Spot { f, r: s.r, o: s.o, turn: s.turn, size: s.size, look: s.look, order: s.order });
            }
        }
        Story { film, tracks, tree, step, pause: every as f64 * step, bodies: bodies.into_iter().flatten().collect() }
    }

    pub fn time(&self, f: usize) -> f64 {
        (f as f64 * self.step).min(self.film.dur - 0.01).max(0.0)
    }

    fn source(&self, t: &Track) -> Option<usize> {
        let own = self.tree.find(&t.who);
        let place = self.tree.scene(&self.film.scenes[t.scene].id);
        own.iter().copied().find(|i| place.is_some_and(|s| self.tree.under(*i, s))).or(own.first().copied()).filter(|_| t.who.starts_with('#') || own.len() == 1)
    }

    pub fn side(&self) -> f64 {
        (self.film.w as f64).min(self.film.h as f64)
    }
}

impl Track {
    fn made(film: &Film, tree: &Tree, s: &Seen) -> Track {
        let scene = &film.scenes[s.scene];
        let n = &scene.nodes[s.node];
        let mut up: Vec<String> = n.parents.iter().map(|p| bare(&scene.nodes[*p].label).to_string()).collect();
        let mut t = Track { key: String::new(), who: n.label.clone(), scene: s.scene, sort: Sort::Box, up: vec![], words: String::new(), tints: vec![], made: 0, shapes: 0, many: false, node: s.node, calm: n.quiet, spots: vec![] };
        let dye = |pieces: &[&crate::vector::Piece]| {
            let mut out: Vec<String> = vec![];
            for c in pieces.iter().flat_map(|p| [p.fill, p.stroke]) {
                if let Ink::Own(c) = c {
                    let c = hex(c);
                    if out.len() < 12 && !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
            out
        };
        match &n.kind {
            _ if s.node == 0 && s.key.is_empty() => {
                (t.sort, t.who, t.tints) = (Sort::Ground, format!("ground of {}", scene.id), paint(&n.style.fills));
            }
            Kind::Text(x) => {
                (t.sort, t.words) = (Sort::Words, x.words.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            Kind::Drawing(d) if s.key.starts_with("text ") => {
                let i: usize = s.key[5..].parse().unwrap_or(0);
                let said = d.pieces[i].word.as_ref().map_or(String::new(), |w| w.0.clone());
                let id = d.ids.iter().find(|x| x.1 == i).map(|x| x.0.clone());
                up.push(bare(&n.label).to_string());
                (t.sort, t.who, t.words, t.tints) = (Sort::Words, id.map_or(format!("\"{said}\""), |id| format!("{id} \"{said}\"")), said, dye(&[&d.pieces[i]]));
            }
            Kind::Drawing(d) => {
                t.sort = if d.photo { Sort::Picture } else { Sort::Drawn };
                let mine: Vec<&crate::vector::Piece> = if s.key.is_empty() {
                    d.pieces.iter().enumerate().filter(|(i, _)| !d.named.iter().any(|r| r.1.contains(i))).map(|p| p.1).collect()
                } else {
                    up.push(bare(&n.label).to_string());
                    t.who = s.key.clone();
                    t.many = d.named.iter().filter(|r| r.0 == s.key).count() > 1;
                    d.named.iter().find(|r| r.0 == s.key).map_or(vec![], |r| d.pieces[r.1.clone()].iter().collect())
                };
                (t.tints, t.shapes, t.made) = (dye(&mine), mine.len(), crate::film::hash(mine.iter().map(|p| sketch(p)).collect::<String>().as_bytes()));
            }
            Kind::Clip(c) if c.spots.is_some() && !s.key.is_empty() => {
                up.push(bare(&n.label).to_string());
                (t.sort, t.who) = (Sort::Solid, s.key.clone());
                if let Some(i) = tree.find(&s.key).first() {
                    let kids: Vec<usize> = tree.inside(*i).into_iter().chain([*i]).collect();
                    t.shapes = kids.iter().filter(|k| matches!(tree.tags[**k].name.as_str(), "mesh" | "text" | "model")).count();
                }
            }
            Kind::Image(_, tag) => (t.sort, t.made) = (Sort::Picture, *tag),
            Kind::Clip(c) if c.spots.is_none() => (t.sort, t.made) = (Sort::Picture, c.tag),
            Kind::Lottie(_) => t.sort = Sort::Picture,
            _ => t.tints = paint(&n.style.fills),
        }
        if t.who.starts_with('#') {
            for i in tree.find(&t.who).first().map_or(vec![], |i| tree.above(*i)) {
                up.extend(tree.tags[i].get("id").map(|id| format!("#{id}")));
                up.extend(tree.tags[i].get("class").into_iter().flat_map(str::split_whitespace).map(|c| format!(".{c}")));
            }
        }
        up.sort();
        up.dedup();
        t.up = up;
        t.key = if t.sort == Sort::Words && t.who.starts_with('#') { format!("{} words", bare(&t.who)) } else { t.who.clone() };
        t
    }
}

fn slide(a: Rect, b: Rect) -> (f64, f64) {
    let one = |p: f64, q: f64| if p * q <= 0.0 { 0.0 } else if p.abs() < q.abs() { p } else { q };
    (one(b.x0 - a.x0, b.x1 - a.x1), one(b.y0 - a.y0, b.y1 - a.y1))
}

pub fn walk(x: f64, y: f64, least: f64) -> String {
    [(x, "right", "left"), (y, "down", "up")].iter().filter(|p| p.0.abs() >= least).map(|p| format!("{:.0} px {}", p.0.abs(), if p.0 > 0.0 { p.1 } else { p.2 })).collect::<Vec<_>>().join(" and ")
}

fn later(d: f64) -> String {
    format!("{:.1} s {}", d.abs(), if d > 0.0 { "later" } else { "earlier" })
}

fn luminance(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

pub struct Read {
    pub mean: f64,
    pub low: f64,
    pub lost: f64,
    pub weak: Rect,
}

pub fn contrast(film: &Film, canvas: &mut Canvas, t: f64, scene: usize, node: usize) -> Option<Read> {
    let s = draw::shot(film, t);
    let f = s.facts.iter().find(|f| (f.scene, f.node) == (scene, node))?;
    let n = &film.scenes[scene].nodes[node];
    if !matches!(n.kind, Kind::Text(_)) || n.style.clip_text {
        return None;
    }
    let (w, h) = (film.w as usize, film.h as usize);
    let ink = [0, 1, 2].map(|i| f.color.components[i] as f64);
    let a = f.color.components[3] as f64 * f.opacity;
    let px = canvas.draw(&s.ops, false);
    let mut each: Vec<(f64, f64, Rect)> = vec![];
    let (mut all, mut n) = ([0.0; 3], 0.0);
    let ratio = |back: [f64; 3]| {
        let (x, y) = (luminance([0, 1, 2].map(|i| ink[i] * a + back[i] * (1.0 - a))), luminance(back));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    for r in &f.ink {
        let cells = ((r.width() / r.height().max(1.0)).ceil() as usize).clamp(1, 16);
        for c in 0..cells {
            let cell = Rect::new(r.x0 + r.width() * c as f64 / cells as f64, r.y0, r.x0 + r.width() * (c + 1) as f64 / cells as f64, r.y1);
            let (mut sum, mut k, mut gone) = ([0.0; 3], 0.0, 0.0);
            for (i, j) in (0..6).flat_map(|i| (0..6).map(move |j| (i, j))) {
                let (x, y) = (cell.x0 + cell.width() * (i as f64 + 0.5) / 6.0, cell.y0 + cell.height() * (j as f64 + 0.5) / 6.0);
                if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 {
                    continue;
                }
                let o = (y as usize * w + x as usize) * 4;
                (0..3).for_each(|i| sum[i] += px[o + i] as f64 / 255.0);
                k += 1.0;
                gone += f64::from(ratio([0, 1, 2].map(|i| px[o + i] as f64 / 255.0)) < 1.35);
            }
            if k > 0.0 {
                (0..3).for_each(|i| all[i] += sum[i]);
                n += k;
                each.push((ratio(sum.map(|v| v / k)), gone / k, cell));
            }
        }
    }
    let (low, _, weak) = *each.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    let (_, lost, spot) = *each.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(Read { mean: ratio(all.map(|v| v / n)), low, lost, weak: if lost > 0.12 { spot } else { weak } })
}

fn light(tree: &Tree, i: usize) -> tree::Facts {
    let mut out = tree::Facts::new();
    for w in tree.above(i).into_iter().filter(|k| tree.tags[*k].name == "world") {
        for (k, v) in tree.own(w).into_iter().filter(|a| ["light", "sun", "sunlight", "sky", "ground"].contains(&a.0.as_str())) {
            out.insert(format!("light of its <world>: {k}"), v);
        }
    }
    out
}

fn deep(a: &Tree, i: usize, b: &Tree, j: usize) -> Vec<(String, String, String)> {
    let (x, y) = (a.inside(i), b.inside(j));
    if x.len() != y.len() || x.iter().zip(&y).any(|(p, q)| a.tags[*p].name != b.tags[*q].name) {
        return vec![("parts inside".into(), x.len().to_string(), y.len().to_string())];
    }
    let mut out: Vec<(String, String, String)> = vec![];
    for (p, q) in x.iter().zip(&y) {
        for d in tree::apart(&a.own(*p), &b.own(*q)) {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

fn tell(d: &(String, String, String)) -> String {
    let word = if matches!(d.0.as_str(), "color" | "colors") { "colour" } else { &d.0 };
    format!("{word} {} → {}", tree::short(&d.1, 40), tree::short(&d.2, 40))
}

fn compare(a: &Story, x: &Track, b: &Story, y: &Track) -> Option<(Vec<String>, f64)> {
    let (side, step) = (b.side(), b.step);
    let solid = y.sort == Sort::Solid;
    let least = if solid { side * 0.008 } else { 1.5 };
    let mut out: Vec<String> = vec![];
    let mut place = false;
    let mut when = y.best().map_or(0.0, |s| b.time(s.f));
    if x.words != y.words {
        out.push(format!("words \"{}\" → \"{}\"", tree::short(&x.words, 40), tree::short(&y.words, 40)));
    }
    let n = x.spots.len().min(y.spots.len());
    let pairs: Vec<(&Spot, &Spot)> = x.spots[..n].iter().zip(&y.spots[..n]).collect();
    let mid = |f: &dyn Fn(&(&Spot, &Spot)) -> f64| middle(pairs.iter().map(f).collect());
    if y.sort != Sort::Ground {
        let (dx, dy) = (mid(&|p| slide(p.0.r, p.1.r).0), mid(&|p| slide(p.0.r, p.1.r).1));
        let (wide, high) = (mid(&|p| p.1.r.width() / p.0.r.width().max(0.1)), mid(&|p| p.1.r.height() / p.0.r.height().max(0.1)));
        let grown = (wide - 1.0).abs().max((high - 1.0).abs()) > if solid { 0.03 } else { 0.004 } && mid(&|p| (p.1.r.width() - p.0.r.width()).abs().max((p.1.r.height() - p.0.r.height()).abs())) > least;
        let letters = (mid(&|p| p.0.size), mid(&|p| p.1.size));
        let bigger = y.sort == Sort::Words && (letters.0 - letters.1).abs() > 0.6;
        let went = walk(dx, dy, if bigger { (letters.0 - letters.1).abs().max(least) } else { least });
        if !went.is_empty() {
            out.push(format!("moved {went}"));
            place = true;
        }
        if bigger {
            out.push(format!("letters {:.0} → {:.0} px", letters.0, letters.1));
            place = true;
        } else if grown && x.words == y.words {
            let (p, q) = (mid(&|p| p.0.r.width()), mid(&|p| p.1.r.width()));
            let (r, s) = (mid(&|p| p.0.r.height()), mid(&|p| p.1.r.height()));
            out.push(format!("size {p:.0}×{r:.0} → {q:.0}×{s:.0} px"));
            place = true;
        }
        let turn = mid(&|p| (p.1.turn - p.0.turn + 540.0).rem_euclid(360.0) - 180.0);
        if turn.abs() > 1.5 {
            out.push(format!("turned {turn:.0}°"));
            place = true;
        }
        let fade = (mid(&|p| p.0.o), mid(&|p| p.1.o));
        if (fade.0 - fade.1).abs() > 0.04 {
            out.push(format!("opacity {:.2} → {:.2}", fade.0, fade.1));
            place = true;
        }
        let moved = (a.film.scenes[x.scene].start, b.film.scenes[y.scene].start);
        let shift = moved.1 - moved.0;
        let (from, to) = ((x.from() as f64 * a.step, y.from() as f64 * step), (x.to() as f64 * a.step, y.to() as f64 * step));
        let (ds, de) = (from.1 - from.0, to.1 - to.0);
        let slack = step * 1.6;
        if ds.abs() >= slack {
            out.push(if (ds - shift).abs() < slack && shift.abs() >= slack { format!("starts {} with its scene", later(ds)) } else { format!("starts {} ({:.1} → {:.1} s)", later(ds), from.0, from.1) });
            place = true;
        }
        if (de - ds).abs() >= slack && de.abs() >= slack {
            let ends = (a.film.scenes[x.scene].start + a.film.scenes[x.scene].dur - to.0).abs() < slack && (b.film.scenes[y.scene].start + b.film.scenes[y.scene].dur - to.1).abs() < slack;
            out.push(format!("ends {}{}", later(de), if ends { " with its scene".into() } else { format!(" ({:.1} → {:.1} s)", to.0, to.1) }));
            place = true;
        }
        let drift = |p: &(&Spot, &Spot)| p.1.r.center() - p.0.r.center();
        let (mx, my) = (mid(&|p| drift(p).x), mid(&|p| drift(p).y));
        let worst = pairs.iter().map(|p| (((drift(p).x - mx).powi(2) + (drift(p).y - my).powi(2)).sqrt(), p.1.f)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0));
        if worst.0 > (side * if solid { 0.03 } else { 0.012 }).max(least) && !grown {
            let go = |t: &Track| t.spots.iter().position(|s| (s.r.center() - t.spots[0].r.center()).hypot() > side * 0.012);
            let late = match (go(x), go(y)) {
                (Some(p), Some(q)) => (q as f64 - p as f64) * step,
                _ => 0.0,
            };
            let k = (late / step).round() as isize;
            let rest = (0..n).filter_map(|i| Some((&x.spots[i], y.spots.get(i.checked_add_signed(k)?)?))).map(|p| (drift(&p) - vello_cpu::kurbo::Vec2::new(mx, my)).hypot()).fold(0.0, f64::max);
            out.push(if late.abs() >= slack && rest < worst.0 * 0.4 { format!("its movement starts {}", later(late)) } else { format!("moves differently, up to {:.0} px apart at {:.1} s", worst.0, b.time(worst.1)) });
            place = true;
            when = b.time(worst.1);
        }
        let shapes = pairs.iter().map(|p| (p.1.r.width() - p.0.r.width()).abs().max((p.1.r.height() - p.0.r.height()).abs())).fold(0.0, f64::max);
        if !place && x.words == y.words && shapes > (side * 0.02).max(least) {
            out.push("grows or turns differently".into());
            place = true;
        }
    }
    let placed = out.len();
    if x.tints != y.tints {
        let less: Vec<&String> = x.tints.iter().filter(|c| !y.tints.contains(c)).collect();
        let more: Vec<&String> = y.tints.iter().filter(|c| !x.tints.contains(c)).collect();
        let list = |v: Vec<&String>| if v.is_empty() { "none".into() } else { v.into_iter().take(3).cloned().collect::<Vec<_>>().join(" ") };
        if !less.is_empty() || !more.is_empty() {
            out.push(format!("colour {} → {}", list(less), list(more)));
        }
    }
    let still = (a.film.scenes[x.scene].start - b.film.scenes[y.scene].start).abs() < 1e-9;
    let look = still && y.sort != Sort::Solid && y.sort != Sort::Ground && pairs.iter().filter(|p| p.0.look != p.1.look).count() * 3 > n;
    let redrawn = x.made != y.made;
    let (mut cause, mut other) = (vec![], vec![]);
    if let (Some(i), Some(j)) = (a.source(x), b.source(y)) {
        let own = tree::apart(&a.tree.own(i), &b.tree.own(j));
        let kids = if solid { deep(&a.tree, i, &b.tree, j) } else { vec![] };
        cause = own.iter().filter(|d| tree::placed(&d.0)).cloned().collect();
        let near = tree::apart(&light(&a.tree, i), &light(&b.tree, j));
        let hue = ["color", "background", "background-color", "fill", "stroke", "class"];
        other = if solid { own.iter().filter(|d| !place || !tree::placed(&d.0)).chain(&kids).filter(|d| !(place && tree::placed(&d.0))).chain(&near).cloned().collect() } else if look || redrawn { own.iter().filter(|d| !tree::placed(&d.0) && !d.0.starts_with("--") && !hue.contains(&d.0.as_str())).cloned().collect() } else { vec![] };
        for (p, q) in a.tree.above(i).iter().zip(b.tree.above(j)).filter(|_| !solid) {
            let far = |f: tree::Facts| f.into_iter().filter(|d| ["filter", "backdrop-filter", "clip-path", "mask", "overflow", "mix-blend-mode"].contains(&d.0.as_str())).collect::<tree::Facts>();
            let up = &b.tree.tags[q];
            let name = up.get("id").map(|i| format!("#{i}")).or(up.get("class").map(|c| format!(".{}", c.split(' ').next().unwrap_or("")))).unwrap_or(up.name.clone());
            other.extend(tree::apart(&far(a.tree.own(*p)), &far(b.tree.own(q))).into_iter().map(|d| (format!("around it, {name}: {}", d.0), d.1, d.2)));
        }
    }
    if place && !cause.is_empty() && cause.len() < 4 {
        if let Some(l) = placed.checked_sub(1).and_then(|i| out.get_mut(i)) {
            *l += &format!(" ({})", cause.iter().take(2).map(tell).collect::<Vec<_>>().join(", "));
        }
    }
    let more = other.len().saturating_sub(3);
    out.extend(other.iter().take(3).map(tell));
    if more > 0 {
        out.push(format!("{more} more values"));
    }
    if out.is_empty() && redrawn {
        out.push(if x.shapes == y.shapes { "drawn differently".into() } else { format!("drawn from {} shapes, was {}", y.shapes, x.shapes) });
    } else if out.is_empty() && look {
        out.push("looks different".into());
    }
    (!out.is_empty()).then_some((out, when))
}

fn pairs(a: &Story, b: &Story) -> Vec<(Option<usize>, Option<usize>)> {
    let ids = |s: &Story| s.film.scenes.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let (sa, sb) = (ids(a), ids(b));
    let mut left: Vec<usize> = (0..a.tracks.len()).collect();
    let mut found: Vec<Option<usize>> = vec![None; b.tracks.len()];
    let rules: [&dyn Fn(&Track, &Track) -> bool; 4] = [
        &|x, y| x.key == y.key && sa[x.scene] == sb[y.scene],
        &|x, y| x.key == y.key && x.sort != Sort::Ground,
        &|x, y| x.sort == Sort::Words && y.sort == Sort::Words && bare(&x.who) == bare(&y.who) && x.node == y.node && sa[x.scene] == sb[y.scene],
        &|x, y| x.sort == y.sort && bare(&x.who) == bare(&y.who) && sa[x.scene] == sb[y.scene] && !y.who.starts_with('#'),
    ];
    for rule in rules {
        for (j, y) in b.tracks.iter().enumerate().filter(|(j, _)| found[*j].is_none()).collect::<Vec<_>>() {
            if let Some(k) = left.iter().position(|i| rule(&a.tracks[*i], y)) {
                found[j] = Some(left.remove(k));
            }
        }
    }
    found.into_iter().enumerate().map(|(j, i)| (i, Some(j))).chain(left.into_iter().map(|i| (Some(i), None))).collect()
}

pub fn changes(a: &Story, b: &Story, only: Option<&dyn Fn(&Track) -> bool>) -> Vec<Change> {
    let wanted = |t: &Track| only.is_none_or(|f| f(t));
    let list: Vec<_> = pairs(a, b).into_iter().filter(|(i, j)| i.is_some_and(|i| wanted(&a.tracks[i])) || j.is_some_and(|j| wanted(&b.tracks[j]))).collect();
    let print = |s: &Story, t: &Track| t.calm_at().map(|k| (s.time(k.f), draw::fingerprint(&draw::shot(s.film, s.time(k.f)).ops)));
    let reads: BTreeMap<usize, (Option<Read>, Option<Read>)> = list.par_iter().filter_map(|(i, j)| {
        let (i, j) = ((*i)?, (*j)?);
        let (x, y) = (&a.tracks[i], &b.tracks[j]);
        if y.sort != Sort::Words {
            return None;
        }
        let (p, q) = (print(a, x)?, print(b, y)?);
        (p.1 != q.1).then(|| (j, (contrast(a.film, &mut Canvas::new(a.film), p.0, x.scene, x.node), contrast(b.film, &mut Canvas::new(b.film), q.0, y.scene, y.node))))
    }).collect();
    let mut out: Vec<Change> = list.into_iter().filter_map(|(i, j)| match (i, j) {
        (Some(i), Some(j)) => {
            let (x, y) = (&a.tracks[i], &b.tracks[j]);
            let (mut said, when) = compare(a, x, b, y).unwrap_or((vec![], y.calm_at().map_or(0.0, |s| b.time(s.f))));
            if let Some((Some(p), Some(q))) = reads.get(&j).filter(|r| matches!(r, (Some(p), Some(q)) if (p.mean - q.mean).abs() > 0.45 && (p.mean / q.mean).ln().abs() > 0.1 && p.mean.min(q.mean) < 9.0)) {
                said.push(format!("contrast {:.1} → {:.1}", p.mean, q.mean));
            }
            (!said.is_empty()).then(|| Change { who: y.who.clone(), scene: y.scene, said, when, gone: false, up: y.up.clone() })
        }
        (None, Some(j)) => {
            let y = &b.tracks[j];
            let s = y.best()?;
            Some(Change { who: y.who.clone(), scene: y.scene, said: vec![format!("new, {:.1}–{:.1} s", b.time(y.from()), y.to() as f64 * b.step)], when: b.time(s.f), gone: false, up: y.up.clone() })
        }
        (Some(i), None) => {
            let x = &a.tracks[i];
            Some(Change { who: x.who.clone(), scene: x.scene.min(b.film.scenes.len() - 1), said: vec!["gone".into()], when: a.time(x.from()).min(b.film.dur - 0.01), gone: true, up: x.up.clone() })
        }
        _ => None,
    }).collect();
    let told: Vec<(String, Vec<String>)> = out.iter().map(|c| (bare(&c.who).to_string(), c.said.clone())).collect();
    let inner: Vec<String> = out.iter().flat_map(|c| c.up.clone()).collect();
    out.retain(|c| !(c.said.len() == 1 && ["looks different", "drawn differently"].contains(&c.said[0].as_str()) && inner.iter().any(|u| u == bare(&c.who))));
    out.retain(|c| !c.up.iter().any(|u| told.iter().any(|t| t.0 == *u && t.1 == c.said)));
    out
}

pub fn whole(a: &Story, b: &Story) -> Vec<String> {
    let mut out = vec![];
    if (a.film.w, a.film.h) != (b.film.w, b.film.h) {
        out.push(format!("size {}×{} → {}×{}", a.film.w, a.film.h, b.film.w, b.film.h));
    }
    if (a.film.dur - b.film.dur).abs() > 0.02 {
        out.push(format!("length {:.1} → {:.1} s", a.film.dur, b.film.dur));
    }
    let ids = |s: &Story| s.film.scenes.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
    let (x, y) = (ids(a), ids(b));
    if x != y {
        out.push(format!("scenes {} → {}", x.join(" "), y.join(" ")));
    }
    for q in &b.film.scenes {
        if let Some(p) = a.film.scenes.iter().find(|p| p.id == q.id) {
            out.extend(scene(p, q).into_iter().map(|s| format!("scene {}: {s}", q.id)));
        }
    }
    let sounds = |s: &Story| s.film.cues.iter().map(|c| format!("{:.2} {:.2} {:.2} {:?}", c.start, c.end, c.volume, tree::short(&sound(c), 200))).collect::<Vec<_>>();
    let (p, q) = (sounds(a), sounds(b));
    if p != q {
        let fresh = b.film.cues.iter().zip(&q).filter(|(_, s)| !p.contains(s)).take(3).map(|(c, _)| format!("{} at {:.1} s", sound(c), c.start)).collect::<Vec<_>>().join(", ");
        out.push(format!("sound: {} cues, was {}{}", q.len(), p.len(), if fresh.is_empty() { String::new() } else { format!("; now {fresh}") }));
    }
    out
}

pub fn sound(c: &crate::sound::Cue) -> String {
    match &c.source {
        crate::sound::Source::File(p, _) => p.file_name().map_or("sound".into(), |n| n.to_string_lossy().to_string()),
        crate::sound::Source::Made(r) => r.name(),
        _ => "effect".into(),
    }
}

fn scene(p: &crate::film::Scene, q: &crate::film::Scene) -> Vec<String> {
    let mut out = vec![];
    if (p.dur - q.dur).abs() > 0.02 {
        out.push(format!("{:.1} → {:.1} s long", p.dur, q.dur));
    }
    if (p.start - q.start).abs() > 0.05 {
        out.push(format!("starts {}", later(q.start - p.start)));
    }
    if p.enter != q.enter || (p.over - q.over).abs() > 0.02 {
        out.push(format!("arrives by {:?} {:.1} s, was {:?} {:.1} s", q.enter, q.over, p.enter, p.over).to_lowercase());
    }
    out
}

pub fn lines(list: &[Change], most: usize, stamp: bool) -> Vec<String> {
    let mut groups: Vec<(Vec<&Change>, String)> = vec![];
    for c in list {
        let said = c.said.join(", ");
        match groups.iter_mut().find(|g| g.1 == said) {
            Some(g) => g.0.push(c),
            None => groups.push((vec![c], said)),
        }
    }
    let mut out: Vec<String> = groups.iter().take(most).map(|(who, said)| {
        let names = who.iter().take(3).map(|c| tree::short(&c.who, 40)).collect::<Vec<_>>().join(", ");
        let more = who.len().saturating_sub(3);
        format!("{names}{}: {said}{}", if more > 0 { format!(" and {more} more") } else { String::new() }, if stamp && !who[0].gone { format!(", see {:.1} s", who[0].when) } else { String::new() })
    }).collect();
    let rest: usize = groups.iter().skip(most).map(|g| g.0.len()).sum();
    if rest > 0 {
        out.push(format!("{rest} more things changed"));
    }
    out
}

pub fn belongs(tree: &Tree, about: &str) -> impl Fn(&Track) -> bool {
    let about = about.to_string();
    let named: Vec<String> = if about.starts_with('.') { tree.find(&about).iter().filter_map(|i| tree.tags[*i].get("id")).map(|i| format!("#{i}")).collect() } else { vec![] };
    move |t: &Track| bare(&t.who) == about || t.up.contains(&about) || named.iter().any(|n| bare(&t.who) == n || t.up.contains(n))
}

pub fn notes(film: &Film, src: &str, old: impl FnOnce() -> Option<(Film, String)>, before: &str) -> Vec<String> {
    let (now, then) = (note::all(src), note::all(before));
    let mut out: Vec<String> = then.iter().filter(|n| !n.text.is_empty() && !now.iter().any(|m| m.about == n.about)).map(|n| format!("The note for {} is no longer in the film. It said: {}", if n.about.is_empty() { "film" } else { &n.about }, tree::short(&n.text, 200))).collect();
    if now.iter().all(|n| n.text.is_empty()) {
        return out;
    }
    let Some((old, before)) = old() else { return out };
    let step = pace(film.dur, old.dur);
    let (a, b) = (Story::new(&old, &before, step), Story::new(film, src, step));
    for n in now.iter().filter(|n| !n.text.is_empty()) {
        let said = if n.about.is_empty() || n.about == "film" {
            whole(&a, &b).iter().filter(|w| !w.starts_with("scene ")).cloned().collect::<Vec<_>>().join(", ")
        } else if let Some(i) = b.film.scenes.iter().position(|s| s.id == n.about.trim_start_matches('#')) {
            let id = &b.film.scenes[i].id;
            let mut said = a.film.scenes.iter().find(|s| s.id == *id).map_or(vec!["new".to_string()], |s| scene(s, &b.film.scenes[i]));
            let own = b.film.scenes[i].start - a.film.scenes.iter().find(|s| s.id == *id).map_or(0.0, |s| s.start);
            let list: Vec<Change> = changes(&a, &b, None).into_iter().filter(|c| b.film.scenes[c.scene].id == *id && !(own.abs() > 0.05 && c.said.iter().all(|s| s.contains("with its scene")))).collect();
            said.extend(lines(&list, 2, false));
            said.join(", ")
        } else {
            let mine = belongs(&b.tree, &n.about);
            let was = belongs(&a.tree, &n.about);
            let list = changes(&a, &b, Some(&|t: &Track| mine(t) || was(t)));
            let (own, kids): (Vec<Change>, Vec<Change>) = list.into_iter().partition(|c| bare(&c.who) == n.about || n.about.starts_with('.'));
            let mut said: Vec<String> = own.iter().take(1).flat_map(|c| c.said.clone()).collect();
            if own.is_empty() || !own[0].gone {
                said.extend(lines(&kids.into_iter().filter(|k| k.said != said).collect::<Vec<_>>(), 2, false).into_iter().map(|l| format!("inside it {l}")));
            }
            said.dedup();
            said.join(", ")
        };
        if !said.is_empty() {
            let who = if n.about.is_empty() { "film" } else { &n.about };
            out.push(format!("You changed {who}: {}. Note: {}", tree::short(&said, 260), tree::short(&n.text, 240)));
        }
    }
    out
}
