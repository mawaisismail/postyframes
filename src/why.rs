use crate::{
    attempt::{self, Base, Row, Size, brief, changed, counts, hex, subject, walk, when},
    check::Moment,
    draw::Fact,
    film::{Kind as Is, Node, Problem},
    memo,
    source::{Kind, Origin},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, time::{Duration, Instant}};
use vello_cpu::kurbo::{Point, Rect};

type Id = (usize, usize);

#[derive(Clone, Debug)]
struct Who {
    id: Id,
    piece: Option<usize>,
    tag: Option<usize>,
    name: String,
    solid: Option<String>,
}

struct Life {
    from: f64,
    to: f64,
    at: Vec<(usize, Rect)>,
    size: f64,
}

struct Offer {
    spec: String,
    kind: &'static str,
}

struct Case<'a> {
    base: &'a Base,
    p: &'a Problem,
    who: Vec<Who>,
    t: f64,
}

struct Answer {
    late: bool,
    same: usize,
    p: Problem,
    cause: Vec<(String, String)>,
    sure: bool,
    good: Vec<Row>,
    near: Option<String>,
    tried: usize,
    reached: bool,
    hand: Vec<String>,
}

const MOST: usize = 30;

fn area(r: Rect) -> f64 {
    r.width().max(0.0) * r.height().max(0.0)
}

fn meet(a: Rect, b: Rect) -> f64 {
    area(Rect::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1)))
}

fn ink(f: &Fact, piece: Option<usize>) -> Option<Rect> {
    match piece {
        Some(p) => f.words.iter().find(|w| w.0 == p).map(|w| w.1),
        None => f.ink.iter().copied().reduce(|a, b| a.union(b)).or(Some(f.rect)),
    }
}

fn seen(f: &Fact, piece: Option<usize>) -> f64 {
    match piece {
        Some(p) => f.words.iter().find(|w| w.0 == p).map_or(0.0, |w| w.3),
        None => f.opacity,
    }
}

fn show(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn told(text: &str, name: &str) -> Option<usize> {
    text.match_indices(name).find(|(i, _)| !text[i + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_') && !(name.starts_with(char::is_alphanumeric) && text[..*i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '#' | '.' | '"')))).map(|m| m.0)
}

impl<'a> Case<'a> {
    fn new(base: &'a Base, p: &'a Problem) -> Case<'a> {
        let mut hits: Vec<(usize, usize, Who)> = vec![];
        for (s, sc) in base.film.scenes.iter().enumerate().filter(|x| x.1.id == p.place) {
            for (n, node) in sc.nodes.iter().enumerate() {
                if let Some(i) = told(&p.text, &node.label).filter(|_| node.label.starts_with(['#', '.']) || node.label.contains('"')) {
                    hits.push((i, node.label.len(), Who { id: (s, n), piece: None, tag: None, name: node.label.clone(), solid: None }));
                }
                if let Is::Drawing(d) = &node.kind {
                    for (k, piece) in d.pieces.iter().enumerate() {
                        let Some(w) = &piece.word else { continue };
                        let name = format!("\"{}\"", w.0);
                        if let Some(i) = p.text.find(&name).filter(|_| p.text.contains("in the drawing") || p.code.starts_with("small-") || p.text.starts_with("the text ")) {
                            hits.push((i, name.len(), Who { id: (s, n), piece: Some(k), tag: None, name, solid: None }));
                        }
                    }
                }
                if let Is::Clip(c) = &node.kind
                    && let Some(spots) = &c.spots {
                    for (name, _) in spots.names.iter().filter(|x| x.1) {
                        if let Some(i) = told(&p.text, name) {
                            hits.push((i, name.len(), Who { id: (s, n), piece: None, tag: base.src.find(name).first().copied(), name: name.clone(), solid: Some(name.clone()) }));
                        }
                    }
                }
                if p.code.starts_with("small-")
                    && let Is::Text(x) = &node.kind {
                    let said: String = x.words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
                    if let Some(i) = p.text.find(&format!("\"{said}\"")).filter(|_| !said.is_empty()) {
                        hits.push((i, said.len() + 2, Who { id: (s, n), piece: None, tag: None, name: node.label.clone(), solid: None }));
                    }
                }
            }
        }
        let mid = p.time.map_or(0.0, |(a, b)| (a + b) / 2.0);
        let mut who: Vec<Who> = vec![];
        let mut spots: Vec<usize> = hits.iter().map(|h| h.0).collect();
        spots.sort();
        spots.dedup();
        let mut past = 0;
        for i in spots {
            if i < past {
                continue;
            }
            let long = hits.iter().filter(|h| h.0 == i).map(|h| h.1).max().unwrap_or(0);
            past = i + long;
            let mut all: Vec<&Who> = hits.iter().filter(|h| h.0 == i && h.1 == long).map(|h| &h.2).collect();
            let now = nearest(&base.found.moments, mid);
            all.sort_by(|a, b| {
                let v = |w: &Who| now.and_then(|m| fact(m, w.id)).map_or(0.0, |f| seen(f, w.piece));
                v(b).total_cmp(&v(a))
            });
            if let Some(w) = all.first() {
                who.push((*w).clone());
            }
        }
        if p.code == "covered" && who.len() == 1
            && let Some(m) = nearest(&base.found.moments, mid)
            && let Some((f, own)) = fact(m, who[0].id).and_then(|f| Some((f, ink(f, who[0].piece)?))) {
            let over = m.facts.iter().filter(|g| {
                let n = &base.film.scenes[g.scene].nodes[g.node];
                g.scene == f.scene && g.order > f.order && g.opacity > 0.5 && !n.parents.contains(&f.node) && g.drawn.iter().chain(g.solid.then_some(&g.shown)).any(|r| meet(*r, own) > area(own) * 0.15)
            }).max_by(|a, b| meet(a.rect, own).total_cmp(&meet(b.rect, own)));
            if let Some(g) = over {
                who.push(Who { id: (g.scene, g.node), piece: None, tag: None, name: base.film.scenes[g.scene].nodes[g.node].label.clone(), solid: None });
            }
        }
        let cover = base.found.covers.iter().find(|c| p.code == "covered" && c.text == p.text && Some(c.time) == p.time);
        if let Some(c) = cover {
            let name = |w: crate::over::Word| match (&base.film.scenes[w.0].nodes[w.1].kind, w.2) {
                (Is::Drawing(d), Some(k)) => d.pieces[k].word.as_ref().map(|x| format!("\"{}\"", x.0)),
                _ => None,
            };
            let made = |w: crate::over::Word, piece: Option<usize>| Who { id: (w.0, w.1), piece, tag: None, name: name(w).unwrap_or_else(|| base.film.scenes[w.0].nodes[w.1].label.clone()), solid: None };
            who = vec![made(c.word, c.word.2), Who { tag: base.trace().of(&base.film, (c.thing.0, c.thing.1), c.thing.2), ..made(c.thing, None) }];
        }
        for (k, w) in who.iter_mut().enumerate() {
            if w.solid.is_none() && !(cover.is_some() && k == 1) {
                w.tag = base.trace().of(&base.film, w.id, w.piece);
            }
        }
        let t = who.first().filter(|w| w.solid.is_none()).map_or(mid, |w| {
            let (a, b) = p.time.unwrap_or((mid, mid));
            let on: Vec<f64> = base.found.moments.iter().filter(|m| m.t >= a - 1e-6 && m.t <= b + 1e-6 && fact(m, w.id).is_some_and(|f| seen(f, w.piece) > 0.5)).map(|m| m.t).collect();
            on.get(on.len() / 2).copied().unwrap_or(mid)
        });
        Case { base, p, who, t }
    }

    fn node(&self, id: Id) -> &'a Node {
        &self.base.film.scenes[id.0].nodes[id.1]
    }

    fn life(&self, w: &Who) -> Life {
        life(&self.base.found.moments, &self.base.film, w)
    }

    fn side(&self) -> f64 {
        self.base.film.w.min(self.base.film.h) as f64
    }

    fn handle(&self, w: &Who) -> Option<String> {
        w.tag.map(|i| self.base.src.handle(i))
    }

    fn origin(&self, w: &Who, name: &str) -> Option<Origin> {
        self.base.src.origin(w.tag?, name)
    }

    fn value(&self, w: &Who, name: &str) -> Option<String> {
        self.origin(w, name).map(|o| self.base.src.value(&o).to_string())
    }

    fn from(&self, o: &Origin) -> String {
        let src = &self.base.src;
        let place = src.place(o.file, o.value.start);
        match (&o.kind, o.handed) {
            (Kind::Rule(_), false) => format!("{}, {place}", o.from),
            (Kind::Rule(_), true) => format!("handed down by {} ({}), {place}", src.title(o.tag), o.from),
            (_, true) => format!("handed down by {}, {place}", src.title(o.tag)),
            (Kind::Inline, _) => format!("style of {}, {place}", src.title(o.tag)),
            (Kind::Attribute, _) => format!("attribute of {}, {place}", src.title(o.tag)),
        }
    }

    fn kin(&self, i: usize, name: &str) -> Vec<usize> {
        let src = &self.base.src;
        let t = &src.tags[i];
        let value = |k: usize| src.origin(k, name).map(|o| src.value(&o).to_string());
        let mine = value(i);
        let same = |a: usize, b: usize| src.tags[a].name == src.tags[b].name && src.attr(a, "class") == src.attr(b, "class");
        let up = |k: usize| src.tags[k].up;
        (0..src.tags.len()).filter(|k| *k == i || src.tags[*k].file == t.file && src.attr(*k, "id").is_none() && same(*k, i) && value(*k) == mine && (up(*k) == up(i) || up(*k).zip(up(i)).is_some_and(|(a, b)| up(a) == up(b) && same(a, b) && !matches!(src.tags[a].name.as_str(), "scene" | "svg" | "film")))).collect()
    }

    fn wide(&self, w: &Who, name: &str) -> Vec<Vec<String>> {
        let src = &self.base.src;
        let mut out = vec![];
        if let Some(Kind::Rule(k)) = self.origin(w, name).map(|o| o.kind) {
            let rule = &src.rules[k];
            if src.hits(k).len() > 1 && rule.head.starts_with('.') && !rule.head.contains([' ', ',', '>', ':']) {
                out.push(vec![rule.head.clone()]);
            }
        }
        if let Some(i) = w.tag {
            let kin = self.kin(i, name);
            if kin.len() > 1 && kin.len() < 40 && out.is_empty() {
                out.push(kin.iter().map(|k| src.handle(*k)).collect());
            } else {
                out.push(vec![src.handle(i)]);
            }
        }
        out
    }

    fn key(&self) -> Option<String> {
        let w = self.who.first()?;
        let name = match self.p.code {
            "too-small" => "font-size",
            "contrast" => if w.piece.is_some() { "fill" } else { "color" },
            "too-faint" => "opacity",
            "flash" => "animation",
            _ => return None,
        };
        let from = match self.origin(w, name).map(|o| o.kind) {
            Some(Kind::Rule(k)) => format!("rule {k}"),
            _ => format!("tag {}", w.tag.map(|i| self.kin(i, name)[0])?),
        };
        Some(format!("{} {from}", self.p.code))
    }

    fn walls(&self, m: &Moment, w: &Who, own: Rect, also: &[Id]) -> Vec<(Rect, String)> {
        let film = &self.base.film;
        let whole = film.w as f64 * film.h as f64;
        let me = self.node(w.id);
        let mut out = vec![];
        for f in m.facts.iter().filter(|f| f.scene == w.id.0 && f.opacity > 0.3) {
            let id = (f.scene, f.node);
            let n = self.node(id);
            let same = id == w.id;
            if n.quiet || me.parents.contains(&f.node) || n.parents.contains(&w.id.1) && w.piece.is_none() || same && w.piece.is_none() && w.solid.is_none() {
                continue;
            }
            let forced = also.contains(&id);
            let mut push = |r: Rect, name: String, big: f64| {
                if area(r) > 4.0 && area(r) < whole * big && (forced || meet(r, own) < area(own) * 0.5) {
                    out.push((r, name));
                }
            };
            match &n.kind {
                Is::Text(_) => {
                    if let Some(r) = f.ink.iter().copied().reduce(|a, b| a.union(b)) {
                        push(r, n.label.clone(), 1.0);
                    }
                }
                Is::Drawing(d) => {
                    for x in f.words.iter().filter(|x| !(same && w.piece == Some(x.0)) && x.3 > 0.3) {
                        push(x.1, d.pieces[x.0].word.as_ref().map_or("a word".into(), |s| format!("\"{}\"", s.0)), 1.0);
                    }
                    for r in f.drawn.iter().filter(|r| !f.words.iter().any(|x| meet(**r, x.1) > area(**r) * 0.8 && area(**r) < area(x.1) * 1.6)) {
                        push(*r, n.label.clone(), 0.35);
                    }
                }
                Is::Clip(c) if c.spots.is_some() => {
                    let Some(s) = &c.spots else { continue };
                    for (i, _, r) in &f.props {
                        push(*r, s.names[*i].0.clone(), 0.5);
                    }
                }
                Is::Image(..) | Is::Clip(_) | Is::Lottie(_) => push(f.rect, n.label.clone(), 0.6),
                Is::Box if f.solid => push(f.shown, n.label.clone(), 0.6),
                _ => {}
            }
        }
        out
    }

    fn free(&self, w: &Who, also: &[Id], gap: f64) -> Vec<(f64, f64)> {
        self.room(w, also, gap, None)
    }

    fn room(&self, w: &Who, also: &[Id], gap: f64, thing: Option<Id>) -> Vec<(f64, f64)> {
        let (fw, fh) = (self.base.film.w as f64, self.base.film.h as f64);
        let life = self.life(w);
        let edge = self.side() * 0.05;
        let few = life.at.len().div_ceil(40).max(1);
        let list: Vec<(Rect, Vec<Rect>)> = life.at.iter().step_by(few).map(|(k, r)| {
            let m = &self.base.found.moments[*k];
            let mut walls: Vec<Rect> = self.walls(m, w, *r, also).into_iter().map(|x| x.0).collect();
            walls.extend(thing.and_then(|i| fact(m, i)).iter().flat_map(|f| &f.drawn).filter(|b| area(**b) < fw * fh * 0.3 && meet(**b, *r) < area(*r) * 0.95));
            (*r, walls)
        }).collect();
        let calm: Vec<&(Rect, Vec<Rect>)> = list.iter().collect();
        let fits = |dx: f64, dy: f64| calm.iter().all(|(r, walls)| {
            let r = *r + vello_cpu::kurbo::Vec2::new(dx, dy);
            r.x0 >= edge && r.y0 >= edge && r.x1 <= fw - edge && r.y1 <= fh - edge && walls.iter().all(|b| meet(r.inflate(gap, gap), *b) <= 0.0)
        });
        let mut out = vec![];
        let far = |full: f64| (1..=((full * if thing.is_some() { 0.45 } else { 0.24 } / 6.0) as usize)).map(|k| k as f64 * 6.0);
        for way in [-1.0, 1.0] {
            out.extend(far(fh).find(|d| fits(0.0, d * way)).map(|d| (0.0, d * way)));
            out.extend(far(fw).find(|d| fits(d * way, 0.0)).map(|d| (d * way, 0.0)));
        }
        if out.is_empty() {
            for way in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                out.extend(far(fh.min(fw)).find(|d| fits(d * way.0, d * way.1)).map(|d| (d * way.0, d * way.1)));
            }
        }
        out.sort_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
        out
    }

    fn mates(&self, w: &Who, flat: bool) -> Vec<Who> {
        let life = self.life(w);
        let Some(me) = life.at.get(life.at.len() / 2).map(|x| x.1) else { return vec![] };
        let s = &self.base.film.scenes[w.id.0];
        let up = s.nodes[w.id.1].parents.last().copied();
        let mut out = vec![];
        for (n, node) in s.nodes.iter().enumerate().filter(|(n, x)| *n != w.id.1 && matches!(x.kind, Is::Text(_)) && !x.quiet) {
            let own = node.parents.last().copied() == up;
            let class = |l: &str| l.split(" \"").next().unwrap_or("").to_string();
            let alike = class(&node.label) == class(&s.nodes[w.id.1].label);
            let mut o = Who { id: (w.id.0, n), piece: None, tag: None, name: node.label.clone(), solid: None };
            let l = self.life(&o);
            let Some(r) = l.at.get(l.at.len() / 2).map(|x| x.1) else { continue };
            let line = if flat { (r.y0 - me.y0).abs() < 3.0 || (r.y1 - me.y1).abs() < 3.0 } else { (r.x0 - me.x0).abs() < 4.0 || (r.x1 - me.x1).abs() < 4.0 };
            let near = (r.center().x - me.center().x).abs() < 14.0 && (r.center().y - me.center().y).abs() < 14.0;
            let turn = l.from >= life.to - 0.3 || l.to <= life.from + 0.3;
            if own && line && l.from < life.to && l.to > life.from && !turn || alike && near && turn {
                o.tag = self.base.trace().of(&self.base.film, o.id, None);
                out.push(o);
            }
        }
        out
    }

    fn drawn_mates(&self, w: &Who, flat: bool) -> Vec<Who> {
        let Is::Drawing(d) = &self.node(w.id).kind else { return vec![] };
        let life = self.life(w);
        let Some(me) = life.at.get(life.at.len() / 2).map(|x| x.1) else { return vec![] };
        let mut out = vec![];
        for (k, _) in d.pieces.iter().enumerate().filter(|(k, p)| Some(*k) != w.piece && p.word.is_some()) {
            let mut o = Who { id: w.id, piece: Some(k), tag: None, name: String::new(), solid: None };
            let l = self.life(&o);
            let Some(r) = l.at.get(l.at.len() / 2).map(|x| x.1) else { continue };
            let line = if flat { (r.y1 - me.y1).abs() < 3.0 } else { (r.x0 - me.x0).abs() < 8.0 || (r.x1 - me.x1).abs() < 3.0 || (r.center().x - me.center().x).abs() < 2.0 };
            if line && (l.size / life.size.max(1.0) - 1.0).abs() < 0.2 && l.from < life.to && l.to > life.from {
                o.tag = self.base.trace().of(&self.base.film, o.id, o.piece);
                out.push(o);
            }
        }
        out
    }

    fn shift(&self, w: &Who, (dx, dy): (f64, f64), out: &mut Vec<Offer>) {
        let Some(h) = self.handle(w) else { return };
        if w.piece.is_some() {
            let mates = self.drawn_mates(w, dy.abs() > dx.abs());
            let src = &self.base.src;
            let rows: Vec<usize> = std::iter::once(w).chain(&mates).filter_map(|m| m.tag.and_then(|i| src.tags[i].up).filter(|u| src.tags[*u].name == "g")).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let own: Vec<usize> = std::iter::once(w).chain(&mates).filter_map(|m| m.tag).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            let each = |l: &[usize]| l.iter().map(|i| format!("{} move {} {}", src.handle(*i), dx.round(), dy.round())).collect::<Vec<_>>().join("; ");
            if !rows.is_empty() && rows.len() < 7 {
                out.push(Offer { spec: each(&rows), kind: "move" });
            }
            if own.len() > 1 && own.len() < 9 {
                out.push(Offer { spec: each(&own), kind: "move" });
                return;
            }
        }
        let mates: Vec<String> = self.mates(w, dy.abs() > dx.abs()).iter().filter_map(|m| self.handle(m)).filter(|m| *m != h).collect();
        if !mates.is_empty() && mates.len() < 6 {
            let all = std::iter::once(&h).chain(&mates).map(|h| format!("{h} move {} {}", dx.round(), dy.round())).collect::<Vec<_>>().join("; ");
            out.push(Offer { spec: all, kind: "move" });
            return;
        }
        out.push(Offer { spec: format!("{h} move {} {}", dx.round(), dy.round()), kind: "move" });
    }

    fn seat(&self, w: &Who) -> Option<(f64, f64)> {
        let s = &self.base.film.scenes[w.id.0];
        let me = &s.nodes[w.id.1];
        let class = |l: &str| l.split(" \"").next().unwrap_or("").to_string();
        if w.piece.is_some() || !me.label.starts_with('.') {
            return None;
        }
        let mid = |w: &Who| { let l = self.life(w); l.at.get(l.at.len() / 2).map(|x| x.1.center()) };
        let own = mid(w)?;
        let all: Vec<Point> = s.nodes.iter().enumerate().filter(|(n, x)| *n != w.id.1 && matches!(x.kind, Is::Text(_)) && class(&x.label) == class(&me.label) && x.parents.last() == me.parents.last()).filter_map(|(n, _)| mid(&Who { id: (w.id.0, n), ..w.clone() })).collect();
        let near = |p: &Point| all.iter().filter(|q| (**q - *p).hypot() < 10.0).count();
        let best = all.iter().max_by_key(|p| near(p)).filter(|p| near(p) > 1)?;
        let d = *best - own;
        (d.hypot() > 12.0).then_some((d.x, d.y))
    }

    fn group(&self, w: &Who, (dx, dy): (f64, f64), out: &mut Vec<Offer>) {
        let Some(i) = w.tag else { return };
        let src = &self.base.src;
        if let Some(up) = src.tags[i].up.filter(|u| !matches!(src.tags[*u].name.as_str(), "scene" | "film" | "svg" | "world")) {
            out.push(Offer { spec: format!("{} move {} {}", src.handle(up), dx.round(), dy.round()), kind: "move" });
        }
    }

    fn sized(&self, w: &Who, to: &[f64], out: &mut Vec<Offer>) {
        let now = self.life(w).size;
        let Some(i) = w.tag else { return };
        if now <= 0.0 {
            return;
        }
        let given = self.css_size(w, now);
        if self.base.src.attr(i, "fit").is_some() {
            let r = self.node(w.id).rect;
            let up = self.node(w.id).parents.last().map_or(r, |p| self.node((w.id.0, *p)).rect);
            let r = if self.value(w, "height").is_some() { r } else { up };
            let h = self.base.src.handle(i);
            for k in to {
                let lines = self.base.src.attr(i, "fit").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
                out.push(Offer { spec: format!("{h} height {:.0}px", r.height() * k), kind: "size" });
                out.push(Offer { spec: format!("{h} fit {}; {h} height {:.0}px", lines + 1, r.height() * k * (lines + 1) as f64 / lines as f64), kind: "size" });
            }
            return;
        }
        let whos = self.wide(w, "font-size");
        for k in to {
            let px = (given * k).round();
            for h in &whos {
                out.push(Offer { spec: each(h, &format!("font-size {px}{}", if self.base.src.within(i, "svg") { "" } else { "px" })), kind: "size" });
            }
        }
    }

    fn css_size(&self, w: &Who, now: f64) -> f64 {
        match &self.node(w.id).kind {
            Is::Text(x) => {
                let own = x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max);
                if own > 0.0 { own } else { now }
            }
            _ => self.value(w, "font-size").and_then(|v| v.trim_end_matches("px").parse().ok()).unwrap_or(now),
        }
    }

    fn start(&self, i: usize, d: f64) -> Option<String> {
        let src = &self.base.src;
        let h = src.handle(i);
        if let Some(at) = src.attr(i, "at") {
            let v: f64 = at.trim().trim_end_matches('s').parse().ok()?;
            if v + d >= 0.0 {
                return Some(format!("{h} at {}s", show(v + d)));
            }
        }
        let o = src.origin(i, "animation").filter(|o| !o.handed)?;
        let mut parts = crate::css::split_top(src.value(&o), ',');
        let mut words = crate::css::split_top(parts.first()?, ' ');
        let time = |w: &str| w.ends_with('s') && crate::style::seconds(w).is_ok();
        let spots: Vec<usize> = (0..words.len()).filter(|k| time(&words[*k])).collect();
        match spots[..] {
            [_, k, ..] => {
                let v = crate::style::seconds(&words[k]).ok()?;
                words[k] = format!("{}s", show(v + d));
            }
            [k] => words.insert(k + 1, format!("{}s", show(d))),
            _ => return None,
        }
        parts[0] = words.join(" ");
        if !words.iter().any(|w| matches!(w.as_str(), "both" | "backwards")) {
            parts[0] += " both";
        }
        Some(format!("{h} animation {}", parts.join(", ")))
    }

    fn cover(&self) -> Option<&'a crate::over::Cover> {
        self.base.found.covers.iter().find(|c| self.p.code == "covered" && c.text == self.p.text && Some(c.time) == self.p.time)
    }

    fn movers(&self, t: usize) -> Vec<usize> {
        let src = &self.base.src;
        std::iter::once(t).chain(src.above(t)).take_while(|i| !matches!(src.tags[*i].name.as_str(), "svg" | "scene" | "film" | "body")).filter(|i| src.attr(*i, "at").is_some() || src.origin(*i, "animation").is_some_and(|o| !o.handed) || src.attr(*i, "transform").is_some_and(|v| v.contains('{'))).collect()
    }

    fn passing(&self, w: &Who, c: &crate::over::Cover, out: &mut Vec<Offer>) {
        let src = &self.base.src;
        let l = self.life(w);
        let (from, to) = c.time;
        let words: Vec<usize> = c.words.iter().filter_map(|x| self.base.trace().of(&self.base.film, (x.0, x.1), x.2)).collect();
        let early = (to - l.from).max(0.0) + 0.06;
        let late = (l.to - from).max(0.0) + 0.06;
        let things: Vec<usize> = self.who.get(1).and_then(|b| b.tag).map_or(vec![], |t| self.movers(t));
        let later = |i: usize, d: f64| self.start(i, d).map(|spec| Offer { spec, kind: "time" });
        if early < 1.3 {
            out.extend(words.iter().take(1).filter_map(|i| later(*i, early)));
        }
        if late < 1.3 {
            out.extend(self.leave(w, from - 0.04).map(|spec| Offer { spec, kind: "time" }));
            for i in &things {
                out.extend(later(*i, late));
            }
        }
        if early < 1.3 {
            for i in &things {
                out.extend(later(*i, -early));
            }
        }
        if let Some(b) = self.who.get(1)
            && let Some(h) = b.tag.map(|t| std::iter::once(t).chain(src.above(t)).find(|i| src.tags[*i].name == "svg").unwrap_or(t)).map(|i| src.handle(i))
            && c.text.contains("in front of") {
            let top = self.value(w, "z-index").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
            out.push(Offer { spec: format!("{h} z-index {}", top - 1), kind: "order" });
        }
    }

    fn leave(&self, w: &Who, t: f64) -> Option<String> {
        let i = w.tag.filter(|i| !self.base.src.within(*i, "svg"))?;
        let start = self.base.film.scenes[w.id.0].start;
        Some(format!("{} until {}s", self.base.src.handle(i), show(((t - start) * 100.0).floor() / 100.0)))
    }

    fn handover(&self, a: &Who, b: &Who, out: &mut Vec<Offer>) {
        let (p, q) = (self.life(a), self.life(b));
        let (first, then, x, y) = if p.from <= q.from { (a, b, p, q) } else { (b, a, q, p) };
        let both = x.to.min(y.to) - y.from;
        if y.from - x.from > 0.6 && both > 0.0 && both < (x.to - x.from) * 0.55 {
            out.extend(self.leave(first, y.from).map(|spec| Offer { spec, kind: "time" }));
        }
        if x.to < y.to - 0.8 && both > 0.0
            && let Some(i) = then.tag {
            out.extend(self.start(i, x.to - y.from + 0.02).map(|spec| Offer { spec, kind: "time" }));
        }
    }

    fn dim(&self, w: &Who) -> Vec<(String, f64, String)> {
        let src = &self.base.src;
        let Some(i) = w.tag else { return vec![] };
        let m = nearest(&self.base.found.moments, self.t);
        let mut out = vec![];
        for k in std::iter::once(i).chain(src.above(i)).filter(|k| !matches!(src.tags[*k].name.as_str(), "film")) {
            let now = m.and_then(|m| self.base.trace().node(k).first().and_then(|id| {
                let f = fact(m, *id)?;
                let up = self.node(*id).parents.last().and_then(|p| fact(m, (id.0, *p))).map_or(1.0, |f| f.opacity);
                Some(f.opacity / up.max(0.01))
            }));
            if now.is_some_and(|v| v > 0.95) {
                continue;
            }
            if let Some(o) = src.origin(k, "opacity").filter(|o| !o.handed)
                && let Ok(v) = src.value(&o).parse::<f64>()
                && v < 0.95 {
                out.push((format!("{} opacity", src.handle(k)), v, format!("{}  ({})", src.value(&o), self.from(&o))));
            }
            if let Some(o) = src.origin(k, "animation").filter(|o| !o.handed) {
                for name in src.value(&o).split([' ', ',']) {
                    let stops = src.stops(name, "opacity");
                    let Some(low) = stops.iter().min_by(|a, b| a.2.total_cmp(&b.2)).filter(|s| s.2 > 0.05 && s.2 < 0.95 && now.is_none_or(|v| v < s.2 + 0.15)) else { continue };
                    let spec = format!("@{name} opacity");
                    if out.iter().all(|x: &(String, f64, String)| x.0 != spec) {
                        out.push((spec, low.2, format!("{} of {}  (@keyframes {name}, {})", low.2, src.title(k), src.place(low.0, low.1.start))));
                    }
                }
            }
        }
        out
    }

    fn crossing(&self, a: &Who, b: &Who) -> Vec<f64> {
        self.base.found.moments.iter().filter(|m| match (fact(m, a.id), fact(m, b.id)) {
            (Some(f), Some(g)) => seen(f, a.piece) > 0.1 && seen(g, b.piece) > 0.1 && ink(f, a.piece).zip(ink(g, b.piece)).is_some_and(|(r, s)| meet(r.inflate(2.0, 2.0), s) > 0.0),
            _ => false,
        }).map(|m| m.t).collect()
    }

    fn behind(&self, w: &Who) -> Option<(String, f64)> {
        let m = nearest(&self.base.found.moments, self.t)?;
        let f = fact(m, w.id)?;
        let c = ink(f, w.piece)?.center();
        let at = |m: &Moment, c: Point, order: usize| -> Option<(Id, usize)> {
            m.facts.iter().filter(|g| g.order < order && g.opacity > 0.5 && (g.scene, g.node) != w.id && (g.solid && g.shown.contains(c) || g.drawn.iter().any(|r| r.contains(c)) || !g.props.is_empty() && g.rect.contains(c))).max_by_key(|g| g.order).map(|g| ((g.scene, g.node), g.order))
        };
        if w.piece.is_some() {
            return None;
        }
        let (id, _) = at(m, c, f.order)?;
        let n = self.node(id);
        let own = Who { id, piece: None, tag: self.base.trace().of(&self.base.film, id, None), name: n.label.clone(), solid: None };
        let from = self.base.found.moments.iter().filter(|m| m.t <= self.t).rev().take_while(|m| fact(m, w.id).is_some_and(|f| ink(f, None).is_some_and(|r| at(m, r.center(), f.order).is_some_and(|x| x.0 == id)))).last().map_or(self.t, |m| m.t);
        let what = if let Is::Clip(c) = &n.kind { if c.spots.is_some() { "the 3D picture".to_string() } else { format!("the video {}", n.label) } } else { n.label.clone() };
        let line = own.tag.map(|i| format!(", {}", self.base.src.spot(i))).unwrap_or_default();
        Some((format!("{what}{line}"), from))
    }

    fn cause(&self) -> (Vec<(String, String)>, bool) {
        let mut out: Vec<(String, String)> = vec![];
        let src = &self.base.src;
        let mut sure = true;
        let main = self.who.first();
        let mut say = |k: &str, v: String| out.push((k.to_string(), v));
        let props = |c: &Case, w: &Who, names: &[&str]| -> Vec<(String, String)> {
            names.iter().filter_map(|n| c.origin(w, n).map(|o| (o.name.clone(), format!("{}  ({})", src.value(&o).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect::<String>(), c.from(&o))))).collect()
        };
        match (self.p.code, main) {
            ("contrast", Some(w)) => {
                let read = self.base.found.reads.iter().filter(|r| r.id == w.id && r.piece == w.piece).min_by(|a, b| (a.t - self.t).abs().total_cmp(&(b.t - self.t).abs()));
                let name = if w.piece.is_some() { "fill" } else { "color" };
                match self.origin(w, name) {
                    Some(o) => say("colour", format!("{}  ({})", src.value(&o), self.from(&o))),
                    None => {
                        if let Some(r) = read {
                            say("colour", format!("{}, the usual colour: the film sets none for it", hex(r.top)));
                        }
                    }
                }
                for (_, _, from) in self.dim(w) {
                    say("dimmed", format!("opacity {from}"));
                }
                if let Some(r) = read {
                    let (what, from) = self.behind(w).map_or(("the ground of the scene".into(), 0.0), |b| b);
                    say("behind", format!("{} on average: {what}{}", hex(r.back), if from > self.life(w).from + 0.1 { format!(", there from {from:.2} s") } else { String::new() }));
                    let same = (0..3).map(|i| (r.top[i] - r.back[i]).abs()).fold(0.0, f64::max);
                    say("cause", if same < 0.12 { "word and ground have nearly the same colour".into() } else { format!("both are {}: contrast {:.1}, needs {}", if lum(r.top).max(lum(r.back)) < 0.25 { "dark" } else if lum(r.top).min(lum(r.back)) > 0.35 { "light" } else { "of middle brightness" }, r.ratio, r.need) });
                }
            }
            ("covered", Some(w)) if self.cover().is_some() => {
                let (from, to) = self.p.time.unwrap_or_default();
                let l = self.life(w);
                let r = l.at.get(l.at.len() / 2).map_or(Rect::ZERO, |x| x.1);
                say(&w.name.chars().take(30).collect::<String>(), format!("x {:.0} y {:.0}, {:.0}×{:.0}, on screen {:.2}–{:.2} s", r.x0, r.y0, r.width(), r.height(), l.from, l.to));
                if let Some(t) = self.who.get(1).and_then(|w| w.tag) {
                    let times: Vec<String> = self.movers(t).into_iter().take(2).filter_map(|i| Some(format!("{} {}", src.handle(i), src.attr(i, "at").map(|v| format!("at {v}")).or_else(|| src.origin(i, "animation").filter(|o| !o.handed).map(|o| format!("animation {}", src.value(&o)))).or_else(|| src.attr(i, "transform").map(|v| format!("transform {}", v.chars().take(90).collect::<String>())))?))).collect();
                    say("crossed by", format!("{}, {}{}{}", src.handle(t), src.spot(t), if times.is_empty() { "" } else { ". It moves with " }, times.join(" and ")));
                }
                say("cause", format!("they share the place at {from:.2}–{to:.2} s"));
            }
            ("overlap" | "crowded" | "covered", Some(_)) => {
                for w in self.who.iter().take(2) {
                    let l = self.life(w);
                    let r = l.at.get(l.at.len() / 2).map_or(Rect::ZERO, |x| x.1);
                    let place = props(self, w, &["top", "bottom", "y", "transform", "at", "until", "animation"]).into_iter().map(|(k, v)| format!("{k} {v}")).take(3).collect::<Vec<_>>().join(", ");
                    let place = if place.is_empty() { self.flow(w) } else { place };
                    say(&w.name.chars().take(30).collect::<String>(), format!("x {:.0} y {:.0}, {:.0}×{:.0}, on screen {:.2}–{:.2} s. {place}", r.x0, r.y0, r.width(), r.height(), l.from, l.to));
                }
                if let [a, b, ..] = &self.who[..] {
                    let (x, y) = (self.life(a), self.life(b));
                    let both = x.to.min(y.to) - x.from.max(y.from);
                    let on = self.crossing(a, b);
                    let long = on.len() as f64 / self.base.film.fps as f64;
                    say("cause", if let (Some(p), Some(q)) = (on.first(), on.last())
                        && long < both * 0.6 && x.at.len() > on.len() * 3 / 2 { format!("they pass through each other at {p:.2}–{q:.2} s, and are apart the rest of the time: a movement brings them together") } else if both > 0.0 && both < (x.to - x.from).min(y.to - y.from) * 0.6 { format!("they share the place, and the first is still there for {both:.2} s when the second is") } else { format!("both have this place for {:.2} s", both.max(0.0)) });
                }
            }
            ("too-small" | "small-open" | "small-close", Some(w)) => {
                let l = self.life(w);
                match self.origin(w, "font-size") {
                    Some(o) => {
                        let given = src.value(&o).trim_end_matches("px").parse::<f64>().unwrap_or(l.size);
                        say("size", format!("font-size {}  ({}){}", src.value(&o), self.from(&o), if (given / l.size.max(1.0) - 1.0).abs() > 0.05 && src.value(&o).trim_end_matches("px").parse::<f64>().is_ok() { format!(", drawn ×{:.2} by what holds it", l.size / given) } else { String::new() }));
                    }
                    None if l.size <= 0.0 => {}
                    None => say("size", format!("{:.0} px, the usual size: the film sets none for it", l.size)),
                }
                if let Some(v) = w.tag.and_then(|i| src.attr(i, "fit")) {
                    let r = self.node(w.id).rect;
                    say("fit", format!("fit=\"{v}\" sets the size, not font-size: as large as {v} line{} can be in {:.0}×{:.0} px", if v == "1" { "" } else { "s" }, r.width(), r.height()));
                    props(self, w, &["width", "height"]).into_iter().for_each(|(k, v)| say(&k, v));
                }
            }
            ("off-screen" | "edge" | "overflow" | "spills" | "cut-text" | "off-centre", Some(w)) => {
                let l = self.life(w);
                let m = nearest(&self.base.found.moments, self.t);
                let r = m.and_then(|m| fact(m, w.id)).and_then(|f| ink(f, w.piece)).or(l.at.get(l.at.len() / 2).map(|x| x.1)).unwrap_or(Rect::ZERO);
                say("where", format!("x {:.0} to {:.0}, y {:.0} to {:.0} at {:.2} s, letters {:.0} px, in a frame of {}×{}", r.x0, r.x1, r.y0, r.y1, self.t, l.size, self.base.film.w, self.base.film.h));
                let given = props(self, w, &["left", "right", "top", "bottom", "width", "height", "x", "y", "transform", "white-space", "font-size"]);
                if given.is_empty() {
                    say("placed by", self.flow(w));
                }
                given.into_iter().take(5).for_each(|(k, v)| say(&k, v));
                if let Some(b) = self.who.get(1) {
                    let n = self.node(b.id).rect;
                    say(&b.name.chars().take(30).collect::<String>(), format!("the box, {:.0}×{:.0} px", n.width(), n.height()));
                    props(self, b, &["width", "height", "padding"]).into_iter().for_each(|(k, v)| say(&k, v));
                }
                if let (Some(a), Some(b)) = (m.and_then(|m| fact(m, w.id)), m.and_then(|m| nearest(&self.base.found.moments, m.t + 0.1)).and_then(|m| fact(m, w.id))) {
                    let d = b.rect.center() - a.rect.center();
                    if d.hypot() > 4.0
                        && let Some(o) = self.origin(w, "animation").or_else(|| self.origin(w, "path")) {
                        say("moving", format!("{} in 0.1 s, by {} {}  ({})", walk(d.x, d.y), o.name, src.value(&o), self.from(&o)));
                    }
                }
            }
            ("too-fast" | "never-plays" | "flash", Some(w)) => {
                let l = self.life(w);
                say("on screen", format!("{:.2}–{:.2} s", l.from, l.to));
                props(self, w, &["at", "until", "animation", "motion"]).into_iter().for_each(|(k, v)| say(&k, v));
                let s = &self.base.film.scenes[w.id.0];
                say("scene", format!("{} runs {:.2}–{:.2} s", s.id, s.start, s.start + s.dur));
            }
            ("too-faint" | "never-seen", Some(w)) => {
                let mut any = false;
                for (_, _, from) in self.dim(w) {
                    say("opacity", from);
                    any = true;
                }
                for (k, v) in props(self, w, &["at", "until", "animation"]) {
                    say(&k, v);
                    any = true;
                }
                sure = any;
            }
            ("cut-3d" | "cut-start" | "cut-close" | "small-3d" | "still-camera" | "still-start" | "words-over-3d" | "bar-over-3d", _) => {
                let worlds: Vec<usize> = self.worlds();
                for i in worlds.iter().take(1) {
                    for n in ["camera", "look", "fov", "orbit"] {
                        if let Some(v) = src.attr(*i, n) {
                            say(n, format!("{}  ({})", v.chars().take(110).collect::<String>(), src.spot(*i)));
                        }
                    }
                }
                for i in self.shots() {
                    say("shot", format!("{}  ({})", src.text(src.tags[i].file, src.tags[i].open.clone()), src.spot(i)));
                }
                for w in self.who.iter().filter(|w| w.solid.is_none()).take(1) {
                    let l = self.life(w);
                    let r = l.at.get(l.at.len() / 2).map_or(Rect::ZERO, |x| x.1);
                    say("words", format!("x {:.0} to {:.0}, y {:.0} to {:.0}, {:.2}–{:.2} s", r.x0, r.x1, r.y0, r.y1, l.from, l.to));
                }
            }
            ("dead-time" | "hard-cut" | "only-fades" | "opens-empty" | "drawing-still" | "blank" | "frame-zero" | "first-frame" | "slow-start" | "sparse" | "small" | "hollow" | "lopsided" | "empty" | "full-ending", _) => {
                if let Some(i) = src.find(&format!("#{}", self.p.place)).first().or(src.find(&self.p.place).first()) {
                    say("scene", format!("{}  ({})", src.text(src.tags[*i].file, src.tags[*i].open.clone()).chars().take(150).collect::<String>(), src.spot(*i)));
                }
                if matches!(self.p.code, "opens-empty" | "frame-zero" | "first-frame" | "slow-start" | "blank") {
                    for w in self.comers(self.p.time.map_or(0.0, |t| t.0)).into_iter().take(2) {
                        let l = self.life(&w);
                        let by = props(self, &w, &["at", "animation", "motion"]).into_iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ");
                        say("next", format!("{} comes at {:.2} s{}", w.name, l.from, if by.is_empty() { String::new() } else { format!(": {by}") }));
                    }
                }
            }
            (_, Some(w)) => {
                let all = props(self, w, &["left", "top", "width", "font-size", "color", "opacity", "at", "until", "animation"]);
                sure = !all.is_empty();
                all.into_iter().take(5).for_each(|(k, v)| say(&k, v));
            }
            ("no-effect", _) if self.p.text.contains(" takes only the first number") => say("size", format!("on a {} the numbers after the first do nothing: they can simply go", if self.p.text.contains(": a body takes") { "body" } else { "lathe" })),
            _ => sure = false,
        }
        let sure = sure && !out.is_empty();
        (out, sure)
    }

    fn flow(&self, w: &Who) -> String {
        let src = &self.base.src;
        let Some(up) = w.tag.and_then(|i| src.tags[i].up) else { return "its tag could not be traced in the film".into() };
        let many = ["display", "flex-direction", "justify-content", "align-items", "gap", "padding"].iter().filter_map(|n| src.origin(up, n).map(|o| format!("{n} {}", src.value(&o)))).collect::<Vec<_>>().join(", ");
        format!("placed in the flow of {} ({}){}", src.title(up), src.spot(up), if many.is_empty() { String::new() } else { format!(": {many}") })
    }

    fn scene(&self) -> Option<usize> {
        self.base.film.scenes.iter().position(|s| s.id == self.p.place)
    }

    fn worlds(&self) -> Vec<usize> {
        let src = &self.base.src;
        let own = self.scene().map(|s| s + 1).and_then(|n| (0..src.tags.len()).filter(|i| src.tags[*i].name == "scene" && src.attr(*i, "src").is_none()).nth(n - 1));
        (0..src.tags.len()).filter(|i| src.tags[*i].name == "world" && own.is_none_or(|o| src.above(*i).any(|u| u == o))).collect()
    }

    fn shots(&self) -> Vec<usize> {
        let src = &self.base.src;
        let w = self.worlds();
        (0..src.tags.len()).filter(|i| src.tags[*i].name == "shot" && src.above(*i).any(|u| w.contains(&u))).collect()
    }

    fn comers(&self, t: f64) -> Vec<Who> {
        let whole = self.base.film.w as f64 * self.base.film.h as f64;
        let mut first: BTreeMap<Id, (f64, f64)> = BTreeMap::new();
        for m in &self.base.found.moments {
            for f in m.facts.iter().filter(|f| f.node > 0 && f.opacity > 0.3 && (self.p.code == "blank" || f.scene == self.scene().unwrap_or(0))) {
                let page = Rect::new(0.0, 0.0, self.base.film.w as f64, self.base.film.h as f64);
                let size = match &self.node((f.scene, f.node)).kind {
                    Is::Text(_) => f.ink.iter().map(|r| meet(*r, page)).sum(),
                    Is::Box if !f.solid => 0.0,
                    _ => meet(f.rect, page),
                };
                if size > whole * 0.004 {
                    first.entry((f.scene, f.node)).or_insert((m.t, size));
                }
            }
        }
        let mut all: Vec<(Id, (f64, f64))> = first.into_iter().filter(|x| x.1.0 > t + 0.02).collect();
        all.sort_by(|a, b| {
            let rank = |x: &(Id, (f64, f64))| (x.1.0 * 4.0).round() - f64::from(u8::from(!matches!(self.node(x.0).kind, Is::Text(_)))) * 3.0 - (x.1.1 / whole).min(1.0);
            rank(a).total_cmp(&rank(b))
        });
        all.into_iter().map(|(id, _)| Who { id, piece: None, tag: self.base.trace().of(&self.base.film, id, None), name: self.node(id).label.clone(), solid: None }).collect()
    }

    fn palette(&self) -> Vec<([f64; 3], bool)> {
        let mut out: BTreeMap<String, ([f64; 3], bool, usize)> = BTreeMap::new();
        for r in &self.base.found.reads {
            if r.ratio >= r.need {
                out.entry(hex(r.top)).or_insert((r.top, true, 0)).2 += 3;
            }
        }
        for (_, text) in &self.base.src.files {
            for (i, _) in text.match_indices('#') {
                let h: String = text[i + 1..].chars().take_while(char::is_ascii_hexdigit).collect();
                if matches!(h.len(), 3 | 6)
                    && let Ok(c) = crate::style::color(&format!("#{h}")) {
                    let c = [c.components[0] as f64, c.components[1] as f64, c.components[2] as f64];
                    out.entry(hex(c)).or_insert((c, false, 0)).2 += 1;
                }
            }
        }
        let mut all: Vec<_> = out.into_values().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
        all.into_iter().map(|x| (x.0, x.1)).collect()
    }

    fn offers(&self) -> Vec<Offer> {
        let mut out: Vec<Offer> = vec![];
        let base = self.base;
        let src = &base.src;
        let (fw, fh) = (base.film.w as f64, base.film.h as f64);
        let side = self.side();
        let room = side * 0.05;
        let first = self.who.first();
        let mut add = |spec: String, kind: &'static str| out.push(Offer { spec, kind });
        if matches!(self.p.code, "off-screen" | "edge" | "overlap" | "crowded" | "covered" | "contrast" | "spills") {
            for w in self.who.iter().take(2).filter(|w| w.solid.is_none()) {
                if let (Some((dx, dy)), Some(h)) = (self.seat(w), self.handle(w)) {
                    add(format!("{h} move {} {}", dx.round(), dy.round()), "move");
                }
            }
        }
        match (self.p.code, first) {
            ("contrast", Some(w)) => {
                let Some(r) = base.found.reads.iter().filter(|r| r.id == w.id && r.piece == w.piece).min_by(|a, b| (a.t - self.t).abs().total_cmp(&(b.t - self.t).abs())) else { return out };
                let name = if w.piece.is_some() { "fill" } else { "color" };
                let whos = self.wide(w, name);
                for (spec, v, _) in self.dim(w) {
                    for k in 1..=7 {
                        let to = ((v * 20.0).round() / 20.0) + k as f64 * 0.05;
                        if to < 0.96 {
                            add(format!("{spec} {}", show(to)), "dim");
                        }
                    }
                }
                let far = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
                let mut good: Vec<([f64; 3], f64)> = self.palette().into_iter().filter(|c| ratio(c.0, r.back) >= r.need * 1.08 && far(c.0, r.top) > 0.02).map(|c| (c.0, if c.1 { 0.0 } else { 0.6 } + far(c.0, r.top) * 0.5)).collect();
                good.sort_by(|a, b| a.1.total_cmp(&b.1));
                let own = (1..=24).flat_map(|k| [0.0, 1.0].map(|to| r.top.map(|v| v + (to - v) * k as f64 / 24.0))).find(|c| ratio(*c, r.back) >= r.need * 1.1);
                let tint = r.top.iter().copied().fold(0.0, f64::max) - r.top.iter().copied().fold(1.0, f64::min);
                let near = own.filter(|c| far(*c, r.top) < 0.3 && (tint > 0.12 || good.is_empty()));
                for c in near.into_iter().chain(good.iter().take(4).map(|g| g.0)).chain(own) {
                    whos.iter().for_each(|h| add(each(h, &format!("{name} {}", hex(c))), "colour"));
                }
                if let Some((_, from)) = self.behind(w).filter(|b| b.1 > self.life(w).from + 0.8 && self.dim(w).is_empty() && !b.0.starts_with("the 3D")) {
                    self.leave(w, from).into_iter().for_each(|s| add(s, "time"));
                }
            }
            ("off-screen" | "edge", Some(w)) if w.solid.is_none() => {
                let l = self.life(w);
                let m = nearest(&base.found.moments, self.t);
                let Some(r) = m.and_then(|m| fact(m, w.id)).and_then(|f| ink(f, w.piece)).or(l.at.first().map(|x| x.1)) else { return out };
                if self.p.text.contains("while the camera moves") {
                    self.handle(w).into_iter().for_each(|h| add(format!("{h} depth 0"), "camera"));
                }
                let mates = |flat: bool| {
                    let all = if w.piece.is_some() { self.drawn_mates(w, flat) } else { self.mates(w, flat) };
                    all.iter().filter_map(|o| m.and_then(|m| fact(m, o.id)).and_then(|f| ink(f, o.piece))).fold(r, |a, b| a.union(b))
                };
                let (up, side_by) = (mates(false), mates(true));
                let r = Rect::new(up.x0, side_by.y0, up.x1, side_by.y1);
                let tall = fh > fw * 1.2;
                let (mx, my) = if tall { (fw * 0.045, fh * 0.036) } else { (side * 0.04, side * 0.04) };
                let dx = if r.width() > fw - 2.0 * mx { 0.0 } else if r.x0 < mx { mx - r.x0 } else if r.x1 > fw - mx { fw - mx - r.x1 } else { 0.0 };
                let dy = if r.height() > fh - 2.0 * my { 0.0 } else if r.y0 < my { my - r.y0 } else if r.y1 > fh - my { fh - my - r.y1 } else { 0.0 };
                let wide = r.width() > fw - 2.0 * mx;
                let mut list = vec![];
                if !wide && (dx != 0.0 || dy != 0.0) {
                    let d = (dx + dx.signum() * f64::from(u8::from(dx != 0.0)), dy + dy.signum() * f64::from(u8::from(dy != 0.0)));
                    self.shift(w, d, &mut list);
                    self.group(w, d, &mut list);
                }
                let h = self.handle(w);
                if wide && let Some(h) = &h {
                    if self.value(w, "white-space").is_some_and(|v| v == "nowrap") {
                        list.push(Offer { spec: format!("{h} white-space normal"), kind: "room" });
                    }
                    if w.piece.is_none() {
                        let left = self.node(w.id).rect.x0.max(mx.ceil());
                        list.push(Offer { spec: format!("{h} width {:.0}px", fw - left - mx), kind: "room" });
                        list.push(Offer { spec: format!("{h} left {:.0}px; {h} width {:.0}px; {h} white-space normal", mx.ceil(), fw - 2.0 * mx), kind: "room" });
                    }
                }
                if wide {
                    let k = (fw - 2.0 * mx) / r.width() * 0.99;
                    self.sized(w, &[k], &mut list);
                    if let Some(h) = &h
                        && w.piece.is_none() {
                        let k = self.css_size(w, l.size) * k;
                        list.push(Offer { spec: format!("{h} font-size {k:.0}px; {h} left {:.0}px", mx.ceil()), kind: "size" });
                    }
                } else {
                    self.sized(w, &[0.94, 0.88, 0.8], &mut list);
                }
                out.extend(list);
            }
            ("overflow" | "cut-text" | "spills", Some(w)) => {
                let much = self.p.text.split(" by ").last().and_then(|v| v.split(' ').next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(20.0);
                let own = Who { ..w.clone() };
                let boxed = self.who.get(1).unwrap_or(&own);
                let r = self.node(boxed.id).rect;
                let m = nearest(&base.found.moments, self.t);
                let text = m.and_then(|m| fact(m, w.id)).and_then(|f| ink(f, w.piece)).unwrap_or(Rect::ZERO);
                let mut list = vec![];
                if self.p.code == "spills" {
                    if text.width() + 24.0 < r.width() && text.height() + 12.0 < r.height() {
                        let c = m.and_then(|m| fact(m, boxed.id)).map_or(r, |f| f.shown);
                        let d = |a0: f64, a1: f64, b0: f64, b1: f64| { let pad = ((b1 - b0) - (a1 - a0)).max(0.0).min(40.0) / 2.0; if a0 < b0 + pad { b0 + pad - a0 } else if a1 > b1 - pad { b1 - pad - a1 } else { 0.0 } };
                        self.shift(w, (d(text.x0, text.x1, c.x0, c.x1), d(text.y0, text.y1, c.y0, c.y1)), &mut list);
                        self.shift(w, (c.center().x - text.center().x, c.center().y - text.center().y), &mut list);
                    }
                }
                let across = (r.x0 - text.x0).max(text.x1 - r.x1);
                let down = (r.y0 - text.y0).max(text.y1 - r.y1);
                if let Some(h) = self.handle(w) {
                    if across > 1.0 && self.value(w, "white-space").is_some_and(|v| v == "nowrap") {
                        list.push(Offer { spec: format!("{h} white-space normal"), kind: "room" });
                    }
                }
                if let Some(h) = self.handle(boxed) {
                    let pad = side * 0.02;
                    let (mut wide, mut high) = ((r.width() + across.max(0.0) * 2.0 + pad).round(), (r.height() + down.max(0.0) * 2.0 + pad).round());
                    let edge = fw - side * 0.04;
                    if r.x0 + wide > edge {
                        wide = (edge - r.x0).round();
                    }
                    high = high.min(fh - side * 0.04 - r.y0);
                    let mut sizes = vec![];
                    if across > 1.0 && wide > r.width() + 1.0 {
                        sizes.push(format!("{h} width {wide}px"));
                        let left = ((r.width() - wide) / 2.0).round();
                        if self.value(boxed, "left").is_some() {
                            sizes.push(format!("{h} width {wide}px; {h} move {left} 0"));
                        }
                    }
                    if down > 1.0 && high > r.height() + 1.0 {
                        sizes.push(format!("{h} height {high}px"));
                    }
                    if across > 1.0 && down > 1.0 {
                        sizes.push(format!("{h} width {wide}px; {h} height {high}px"));
                    }
                    if across > 1.0 {
                        let more = (r.height() + self.life(w).size * 1.1).round();
                        sizes.push(format!("{h} height {more}px; {h} white-space normal"));
                    }
                    if self.value(boxed, "height").is_some() {
                        sizes.push(format!("{h} height auto"));
                    }
                    sizes.push(format!("{h} width auto"));
                    list.extend(sizes.into_iter().map(|spec| Offer { spec, kind: "room" }));
                }
                let k = ((r.width() - 8.0) / (r.width() + 2.0 * across.max(0.0))).min(r.height() / (r.height() + 2.0 * down.max(0.0)));
                self.sized(w, &[k.clamp(0.5, 0.97), (1.0 - much / r.width().max(much)).clamp(0.5, 0.95) * 0.98], &mut list);
                out.extend(list);
            }
            ("overlap" | "covered" | "crowded", Some(a)) => {
                let mut list = vec![];
                if let Some(c) = self.cover() {
                    self.passing(a, c, &mut list);
                    let beside = self.who.get(1).map_or(vec![], |b| self.room(a, &[], side * 0.012, Some(b.id)));
                    for d in beside.into_iter().take(3) {
                        self.shift(a, d, &mut list);
                    }
                    self.sized(a, &[0.9, 0.8], &mut list);
                    out.extend(list);
                    return out;
                }
                let b = self.who.get(1);
                if self.p.code == "covered"
                    && let Some(b) = b {
                    let top = self.value(b, "z-index").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                    if let Some(h) = self.handle(a) {
                        list.push(Offer { spec: format!("{h} z-index {}", top + 1), kind: "order" });
                    }
                }
                if let Some(b) = b
                    && self.p.code != "crowded" {
                    self.handover(a, b, &mut list);
                }
                let gap = if self.p.code == "crowded" { a_size(self, a).min(b.map_or(1e9, |b| a_size(self, b))).max(side * 0.02) * 0.4 } else { side * 0.015 };
                let mut both: Vec<(&Who, &Who)> = b.map_or(vec![], |b| vec![(a, b), (b, a)]);
                both.retain(|(x, _)| x.piece.is_some() || matches!(self.node(x.id).kind, Is::Text(_)));
                both.sort_by(|x, y| a_size(self, x.0).total_cmp(&a_size(self, y.0)));
                for part in [1.0, 0.65] {
                    for (x, y) in &both {
                        for d in self.free(x, &[y.id], gap * part).into_iter().take(2) {
                            self.shift(x, d, &mut list);
                        }
                    }
                }
                for (x, y) in &both {
                    let (p, q) = (self.life(x), self.life(y));
                    if let (Some((_, r)), Some((_, s))) = (p.at.get(p.at.len() / 2), q.at.get(q.at.len() / 2)) {
                        let d = if r.center().y < s.center().y { s.y0 - r.y1 - gap } else { s.y1 - r.y0 + gap };
                        self.shift(x, (0.0, d), &mut list);
                        self.group(x, (0.0, d), &mut list);
                    }
                }
                if let Some(up) = a.tag.and_then(|i| src.tags[i].up).filter(|u| src.origin(*u, "display").is_some_and(|o| src.value(&o).contains("flex")) || src.tags[*u].name == "scene") {
                    let h = src.handle(up);
                    list.push(Offer { spec: format!("{h} gap {:.0}px", side * 0.05), kind: "room" });
                }
                for (x, _) in both.iter().rev() {
                    self.sized(x, &[0.9, 0.8], &mut list);
                }
                out.extend(list);
            }
            ("too-small", Some(w)) => {
                let need: f64 = self.p.text.split("at least ").nth(1).and_then(|v| v.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(side * 0.045);
                let mut list = vec![];
                let now = tall(self.p).unwrap_or(self.life(w).size).max(1.0);
                self.sized(w, &[need / now * 1.03, need / now * 1.003], &mut list);
                out.extend(list);
            }
            ("small-open" | "small-close", Some(w)) => {
                let want = side * if self.p.code == "small-open" { 0.17 } else { 0.2 };
                let least = side * if self.p.code == "small-open" { 0.122 } else { 0.163 };
                let now = self.p.text.split("\" are ").nth(1).and_then(|v| v.split(' ').next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(self.life(w).size).max(1.0);
                let mut list = vec![];
                self.sized(w, &[want / now, (want + least) / 2.0 / now, least / now], &mut list);
                if let Some(h) = self.handle(w)
                    && w.piece.is_none() {
                    for v in [want, least] {
                        list.push(Offer { spec: format!("{h} font-size {:.0}px; {h} line-height 1", self.css_size(w, now) * v / now), kind: "size" });
                    }
                }
                out.extend(list);
            }
            ("too-fast", Some(w)) => {
                let l = self.life(w);
                let need: f64 = self.p.text.split("about ").nth(1).and_then(|v| v.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(1.5);
                let more = need - (l.to - l.from) + 0.08;
                let s = &base.film.scenes[w.id.0];
                if let Some(i) = w.tag {
                    let h = src.handle(i);
                    if let Some(v) = src.attr(i, "until").and_then(|v| v.trim_end_matches('s').parse::<f64>().ok()) {
                        if v + more < s.dur {
                            add(format!("{h} until {}s", show(v + more)), "time");
                        }
                        add(format!("{h} until remove"), "time");
                    }
                    self.start(i, -more).into_iter().for_each(|s| add(s, "time"));
                    if let Some(up) = src.above(i).find(|u| src.attr(*u, "at").is_some()) {
                        self.start(up, -more).into_iter().for_each(|s| add(s, "time"));
                    }
                }
                add(format!("#{} duration {}s", s.id, show(s.dur + more)), "length");
            }
            ("too-faint" | "never-seen", Some(w)) => {
                if let Some(i) = w.tag {
                    for (spec, was, _) in self.dim(w) {
                        for v in [0.5, 0.7, 1.0].into_iter().filter(|v| *v > was + 0.04) {
                            add(format!("{spec} {}", show(v)), "dim");
                        }
                    }
                    add(format!("{} z-index 5", src.handle(i)), "order");
                }
            }
            ("flash", Some(w)) => {
                if let (Some(i), Some(v)) = (w.tag, self.value(w, "animation")) {
                    let all = crate::css::split_top(&v, ',').iter().map(|p| if p.split(' ').any(|x| matches!(x, "both" | "backwards")) { p.clone() } else { format!("{} both", p.replace(" forwards", "")) }).collect::<Vec<_>>().join(", ");
                    self.wide(w, "animation").iter().for_each(|h| add(each(h, &format!("animation {all}")), "time"));
                    let _ = i;
                }
            }
            ("never-plays", Some(w)) => {
                let s = &base.film.scenes[w.id.0];
                let late: f64 = self.p.text.split("starts at ").nth(1).and_then(|v| v.split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(s.dur);
                if let Some(i) = w.tag {
                    let time = |k: &str| src.attr(i, k).and_then(|v| v.trim().trim_end_matches('s').parse::<f64>().ok());
                    let (first, last) = (time("at").unwrap_or(0.0), time("until").unwrap_or(s.dur));
                    for k in [1.6, 1.0, 2.4, last - first] {
                        self.start(i, (last - k).max(first) - late).into_iter().for_each(|s| add(s, "time"));
                    }
                }
                add(format!("#{} duration {}s", s.id, show(late + 1.6)), "length");
            }
            ("off-centre", Some(w)) => {
                let up = self.who.get(1).and_then(|b| self.handle(b)).or_else(|| w.tag.and_then(|i| src.tags[i].up).map(|u| src.handle(u)));
                if let Some(h) = up {
                    add(format!("{h} display flex; {h} align-items center; {h} justify-content center"), "room");
                    add(format!("{h} display flex; {h} align-items center; {h} justify-content center; {h} padding 0px"), "room");
                    if let Some(k) = self.handle(w) {
                        add(format!("{h} display flex; {h} align-items center; {h} justify-content center; {k} margin 0px; {k} line-height 1"), "room");
                    }
                }
            }
            ("dead-time" | "drawing-still", _) => {
                for z in ["1.06", "1.1"] {
                    add(format!("#{} camera {z}", self.p.place), "camera");
                }
            }
            ("hard-cut", _) => {
                if let Some(s) = self.scene().map(|s| &base.film.scenes[s]) {
                    for (e, d) in [("wipe", 0.6), ("fade", 0.4), ("push", 0.5), ("zoom", 0.5)] {
                        add(format!("#{} enter {e} {d}s; #{} duration {}s", s.id, s.id, show(s.dur + d)), "change");
                    }
                }
            }
            ("only-fades", _) => {
                let all: Vec<usize> = (0..src.tags.len()).filter(|i| src.above(*i).any(|u| src.tags[u].name == "scene" && src.attr(u, "id") == Some(&self.p.place))).collect();
                for to in ["rise", "from-left"] {
                    let mut specs: Vec<String> = vec![];
                    for i in &all {
                        let w = Who { id: (0, 0), piece: None, tag: Some(*i), name: String::new(), solid: None };
                        let Some(o) = src.origin(*i, "animation").filter(|o| !o.handed && src.value(o).split([' ', ',']).any(|x| x == "fade")) else { continue };
                        let v = crate::css::split_top(src.value(&o), ',').iter().map(|p| crate::css::split_top(p, ' ').iter().map(|x| if x == "fade" { to.to_string() } else { x.clone() }).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(", ");
                        if let Some(h) = self.wide(&w, "animation").first() {
                            let s = each(h, &format!("animation {v}"));
                            if !specs.contains(&s) {
                                specs.push(s);
                            }
                        }
                    }
                    if !specs.is_empty() {
                        add(specs.join("; "), "movement");
                    }
                }
            }
            ("opens-empty" | "frame-zero" | "first-frame" | "slow-start" | "blank" | "sparse", _) => {
                let (a, b) = self.p.time.unwrap_or((0.0, 0.0));
                if matches!(self.p.code, "opens-empty" | "frame-zero" | "first-frame" | "slow-start") {
                    for i in self.drawn_late() {
                        let h = src.handle(i);
                        if let Some(o) = src.origin(i, "animation").filter(|o| !o.handed) {
                            let words = crate::css::split_top(src.value(&o), ' ');
                            let times: Vec<f64> = words.iter().filter(|w| w.ends_with('s')).filter_map(|w| crate::style::seconds(w).ok()).collect();
                            if let [d, wait, ..] = times[..] {
                                add_shift(self, i, -wait - d * 0.6, &mut add);
                            }
                        }
                        if src.attr(i, "at").is_some() {
                            add(format!("{h} at remove"), "time");
                        }
                    }
                }
                for w in self.comers(a).into_iter().take(3) {
                    let l = self.life(&w);
                    let Some(i) = w.tag else { continue };
                    let open = matches!(self.p.code, "opens-empty" | "frame-zero" | "first-frame" | "slow-start");
                    if matches!(self.node(w.id).kind, Is::Text(_)) && matches!(self.p.code, "frame-zero" | "first-frame") {
                        continue;
                    }
                    if !open {
                        self.start(i, a - l.from + 0.05).into_iter().for_each(|s| add(s, "time"));
                    } else {
                        let long = src.origin(i, "animation").and_then(|o| crate::css::split_top(src.value(&o), ' ').iter().find_map(|w| w.ends_with('s').then(|| crate::style::seconds(w).ok()).flatten())).unwrap_or(0.5);
                        let d = a - l.from - long * 0.6;
                        let like: Vec<usize> = (0..src.tags.len()).filter(|k| src.tags[*k].up == src.tags[i].up && src.tags[*k].name == src.tags[i].name && src.attr(*k, "class") == src.attr(i, "class")).collect();
                        let all: Vec<String> = like.iter().filter_map(|k| self.start(*k, d)).collect();
                        if all.len() > 1 && all.len() == like.len() && all.len() < 41 {
                            add(all.join("; "), "time");
                        }
                        self.start(i, d).into_iter().for_each(|s| add(s, "time"));
                        let h = src.handle(i);
                        let still = src.attr(i, "at").is_some();
                        let long = src.origin(i, "animation").map(|o| src.value(&o).to_string()).and_then(|v| crate::css::split_top(&v, ' ').iter().find_map(|w| w.ends_with('s').then(|| crate::style::seconds(w).ok()).flatten()));
                        if let Some(d) = long {
                            add(format!("{}{h} animation-delay -{}s", if still { format!("{h} at remove; ") } else { String::new() }, show(d * 0.6)), "time");
                        }
                        add(format!("{}{h} animation none", if still { format!("{h} at remove; ") } else { String::new() }), "time");
                    }
                }
                if matches!(self.p.code, "blank" | "sparse") {
                    let goers = self.goers(a, b);
                    for w in goers.into_iter().take(2) {
                        self.leave(&w, b + 0.1).into_iter().for_each(|s| add(s, "time"));
                    }
                }
            }
            ("no-effect", _) => {
                let Some((head, kind)) = ["lathe", "body"].iter().find_map(|k| Some((self.p.text.split_once(&format!(": a {k} takes only the first number"))?.0, *k))) else { return out };
                let Some(size) = head.rsplit_once("size=\"").map(|x| x.1.trim_end_matches('"')) else { return out };
                let all: Vec<String> = (0..src.tags.len()).filter(|i| src.attr(*i, "shape") == Some(kind) && src.attr(*i, "size").is_some_and(|v| v.split_whitespace().eq(size.split_whitespace()))).map(|i| format!("{} size {}", src.handle(i), size.split_whitespace().next().unwrap_or("1"))).collect();
                if !all.is_empty() {
                    add(all.join("; "), "size");
                }
            }
            ("cut-3d" | "cut-start" | "cut-close", _) => {
                let mut list = vec![];
                self.wider(&[1.08, 1.15, 1.25, 1.4], &mut list);
                out.extend(list);
            }
            ("small-3d", _) => {
                let mut list = vec![];
                self.wider(&[0.85, 0.75, 0.65], &mut list);
                out.extend(list);
            }
            ("still-camera" | "still-start", _) => {
                for i in self.worlds() {
                    let h = src.handle(i);
                    let shots = self.shots();
                    for s in &shots {
                        for m in ["orbit", "approach"] {
                            add(format!("{} move {m}", src.handle(*s)), "camera");
                        }
                    }
                    if let Some(v) = src.attr(i, "camera").filter(|_| shots.is_empty()) {
                        let p = v.split_whitespace().collect::<Vec<_>>();
                        if let [x, y, z] = p[..]
                            && let (Ok(a), Ok(_), Ok(_)) = (x.parse::<f64>(), y.parse::<f64>(), z.parse::<f64>()) {
                            for k in ["0.12", "0.25"] {
                                add(format!("{h} camera {{{a} + {k}*t}} {y} {z}"), "camera");
                            }
                        }
                    }
                }
            }
            ("small" | "hollow" | "lopsided" | "empty", _) => {
                if let Some(s) = self.scene()
                    && let Some(m) = nearest(&base.found.moments, self.t.max(self.p.time.map_or(0.0, |t| (t.0 + t.1) / 2.0))) {
                    let big = m.facts.iter().filter(|f| f.scene == s && f.node > 0 && f.opacity > 0.5 && !matches!(self.node((s, f.node)).kind, Is::Text(_) | Is::Box) && f.rect.width() < fw * 0.95).max_by(|a, b| area(a.rect).total_cmp(&area(b.rect)));
                    if let Some(f) = big
                        && let Some(i) = base.trace().of(&base.film, (s, f.node), None) {
                        let (h, r) = (src.handle(i), self.node((s, f.node)).rect);
                        for k in [1.2, 1.4, 1.6] {
                            let wide = (r.width() * k).min(fw - 2.0 * room);
                            let k = wide / r.width();
                            add(format!("{h} width {wide:.0}px; {h} height {:.0}px; {h} move {:.0} {:.0}", r.height() * k, (r.width() - wide) / 2.0, r.height() * (1.0 - k) / 2.0), "size");
                            add(format!("{h} width {wide:.0}px; {h} height {:.0}px", r.height() * k), "size");
                        }
                    }
                }
            }
            _ => {}
        }
        let mut told: Vec<String> = vec![];
        out.retain(|o| {
            let new = !told.contains(&o.spec);
            told.push(o.spec.clone());
            new
        });
        out
    }

    fn drawn_late(&self) -> Vec<usize> {
        let src = &self.base.src;
        let late = |i: usize| src.attr(i, "at").is_some_and(|v| crate::style::seconds(v).is_ok_and(|t| t > 0.05 && t < 2.5)) || src.origin(i, "animation").filter(|o| !o.handed).is_some_and(|o| crate::css::split_top(src.value(&o), ' ').iter().filter(|w| w.ends_with('s')).filter_map(|w| crate::style::seconds(w).ok()).nth(1).is_some_and(|t| t < 2.5));
        let mut all: Vec<usize> = (0..src.tags.len()).filter(|i| src.tags[*i].name != "text" && src.above(*i).last().is_some_and(|_| src.above(*i).any(|u| src.tags[u].name == "scene" && src.attr(u, "id").is_none_or(|v| v == self.p.place))) && late(*i) && (src.tags[*i].name == "svg" || src.within(*i, "svg") && !src.above(*i).any(late))).collect();
        all.sort_by_key(|i| std::cmp::Reverse(src.tags[*i].end - src.tags[*i].open.start));
        all.truncate(2);
        all
    }

    fn goers(&self, a: f64, b: f64) -> Vec<Who> {
        let mut last: BTreeMap<Id, f64> = BTreeMap::new();
        for m in &self.base.found.moments {
            for f in m.facts.iter().filter(|f| f.node > 0 && f.opacity > 0.3 && (!f.ink.is_empty() || f.solid)) {
                last.insert((f.scene, f.node), m.t);
            }
        }
        let mut all: Vec<(Id, f64)> = last.into_iter().filter(|x| x.1 < b && x.1 > a - 1.0).collect();
        all.sort_by(|x, y| y.1.total_cmp(&x.1));
        all.into_iter().map(|(id, _)| Who { id, piece: None, tag: self.base.trace().of(&self.base.film, id, None), name: self.node(id).label.clone(), solid: None }).filter(|w| w.tag.is_some_and(|i| self.base.src.attr(i, "until").is_some())).collect()
    }

    fn wider(&self, by: &[f64], out: &mut Vec<Offer>) {
        let src = &self.base.src;
        let shots = self.shots();
        for k in by {
            if !shots.is_empty() {
                let all = shots.iter().map(|i| format!("{} fill {}", src.handle(*i), show((src.attr(*i, "fill").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.95) / k * 100.0).round() / 100.0))).collect::<Vec<_>>().join("; ");
                out.push(Offer { spec: all, kind: "camera" });
                continue;
            }
            for i in self.worlds() {
                let h = src.handle(i);
                let was = src.attr(i, "fov").unwrap_or("36").trim();
                if let Ok(v) = was.parse::<f64>() {
                    out.push(Offer { spec: format!("{h} fov {}", show((v * k * 10.0).round() / 10.0)), kind: "camera" });
                } else if let Some(v) = was.strip_prefix('{').and_then(|v| v.strip_suffix('}')) {
                    out.push(Offer { spec: format!("{h} fov {{({v})*{}}}", show(*k)), kind: "camera" });
                }
            }
        }
    }

    fn harm(&self, row: &Row) -> Option<String> {
        let (film, found) = (row.film.as_ref()?, row.found.as_ref()?);
        let base = self.base;
        if (film.dur - base.film.dur).abs() > 0.02 {
            let more = film.dur - base.film.dur;
            if more > 1.5 || !matches!(self.p.code, "too-fast" | "never-plays") {
                return Some(format!("the film becomes {:.2} s long", film.dur));
            }
        }
        let side = self.side();
        let old = keys(&base.film);
        let new = keys(film);
        if matches!(self.p.code, "never-plays" | "too-fast" | "never-seen" | "too-faint")
            && let Some(w) = self.who.first().filter(|w| w.solid.is_none())
            && let Some(id) = new.get(&self.node(w.id).key) {
            let l = life(&found.moments, film, &Who { id: *id, ..w.clone() });
            if l.to - l.from < 0.6 {
                return Some(format!("{} would still not be seen", w.name));
            }
        }
        let moved: Vec<&attempt::Shift> = row.moves.iter().filter(|m| m.far > 0.004).collect();
        let every = (base.film.fps as usize / 6).max(1);
        for m in &moved {
            let (Some(a), Some(b)) = (old.get(&m.key), new.get(&m.key)) else { continue };
            let word = |f: &crate::film::Film, id: Id| matches!(f.scenes[id.0].nodes[id.1].kind, Is::Text(_));
            let (piece, a, b) = (None, *a, *b);
            if !word(&base.film, a) {
                continue;
            }
            let (x, y) = (Who { id: a, piece, tag: None, name: String::new(), solid: None }, Who { id: b, piece, tag: None, name: String::new(), solid: None });
            let (p, q) = (life(&base.found.moments, &base.film, &x), life(&found.moments, film, &y));
            if p.at.is_empty() {
                continue;
            }
            if p.size > 0.0 && q.size < p.size * 0.72 {
                return Some(format!("{} would shrink to {:.0} px", m.label, q.size));
            }
            if (q.to - q.from) < (p.to - p.from) * 0.5 {
                return Some(format!("{} would be on screen for only {:.1} s", m.label, q.to - q.from));
            }
            let mid = |l: &Life| l.at.get(l.at.len() / 2).map_or(Point::ZERO, |v| v.1.center());
            let far = mid(&q) - mid(&p);
            if (self.p.code != "off-screen" || self.who.first().is_some_and(|w| w.id != a)) && far.hypot() > side * 0.42 {
                return Some(format!("{} would move {}", m.label, walk(far.x, far.y)));
            }
            let there = touching(film, &found.moments, b, every);
            let before = touching(&base.film, &base.found.moments, a, every);
            for (name, part) in &there {
                let was = before.get(name).copied().unwrap_or(0.0);
                if *part > 0.05 && was < 0.02 {
                    return Some(format!("{} would lie on {name}", m.label));
                }
            }
        }
        if matches!(self.p.code, "frame-zero" | "opens-empty" | "first-frame" | "slow-start") {
            let part = crate::found::fills(film, &[0.0], None)[0];
            if part < 0.1 {
                return Some(format!("the first frame would still be nearly empty, with something in {:.0}% of it", part * 100.0));
            }
        }
        if let Some(t) = clash(base, row) {
            return Some(t);
        }
        let (was, now) = (tight(&base.film, &base.found.moments, every), tight(film, &found.moments, every));
        for (key, (name, share)) in &now {
            if *share > 0.8 && was.get(key).is_some_and(|w| w.1 < 0.9 && share - w.1 > 0.04) {
                return Some(format!("{name} would fill {:.0}% of the width of the shape it stands in", share * 100.0));
            }
        }
        let order = |film: &crate::film::Film, found: &crate::found::Found| -> Vec<String> {
            let mut first: BTreeMap<String, f64> = BTreeMap::new();
            for m in &found.moments {
                for f in m.facts.iter().filter(|f| f.opacity > 0.5 && !f.ink.is_empty()) {
                    first.entry(film.scenes[f.scene].nodes[f.node].key.clone()).or_insert(m.t);
                }
            }
            let mut v: Vec<(String, f64)> = first.into_iter().collect();
            v.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            v.into_iter().map(|x| x.0).collect()
        };
        if moved.iter().any(|m| m.tells.iter().any(|t| t.starts_with("comes "))) {
            let (a, b) = (order(&base.film, &base.found), order(film, found));
            let b: Vec<&String> = b.iter().filter(|k| a.contains(k)).collect();
            let a: Vec<&String> = a.iter().filter(|k| b.contains(k)).collect();
            if a != b {
                return Some("the words would come in another order".into());
            }
        }
        None
    }

    fn solve(&self, most: usize, until: Instant) -> Answer {
        let (cause, sure) = self.cause();
        let hand = crate::clear::offered(self.p);
        if !hand.is_empty() {
            return Answer { p: self.p.clone(), cause, sure, good: vec![], near: None, tried: 0, reached: false, late: false, same: 0, hand };
        }
        let mut good: Vec<(Row, &'static str)> = vec![];
        let mut near: Option<(usize, String)> = None;
        let mut tried = 0;
        let mut reached = false;
        let mut late = false;
        let mut spare = 0;
        let mut spot: Option<(Row, &'static str)> = None;
        let want = subject(self.p);
        for o in self.offers() {
            if good.len() >= most || tried >= MOST {
                break;
            }
            if spare > 3 || Instant::now() > until {
                late = good.is_empty() && spare < 4;
                break;
            }
            if good.iter().any(|g| g.1 == o.kind) {
                continue;
            }
            let Ok((files, touched)) = changed(self.base, &o.spec) else { continue };
            if files == self.base.src.files {
                continue;
            }
            tried += 1;
            let row = self.base.run(&o.spec, files, &touched);
            if row.bad.is_some() {
                continue;
            }
            let away = row.gone.iter().any(|p| subject(p) == want);
            let stays = row.other.iter().chain(&row.worse).find(|w| subject(&w.0) == want).map(|w| &w.1);
            let resized = stays.is_some_and(|p| tall(p) != tall(self.p));
            reached |= away || resized;
            let harm = if row.clean() && away { self.harm(&row) } else { None };
            if away && row.clean() && harm.is_none() {
                let alike = |r: &Row| r.gone.iter().filter(|p| p.code == self.p.code).count();
                let all = self.base.found.list.iter().filter(|p| p.code == self.p.code).count();
                if most == 1 && spare < 4 && alike(&row) < all {
                    spare += 1;
                    if spot.as_ref().is_none_or(|(s, _)| alike(&row) > alike(s)) {
                        spot = Some((row, o.kind));
                    }
                    continue;
                }
                good.push((row, o.kind));
                continue;
            }
            let (rank, why) = if away {
                let bad = row.new.iter().chain(row.worse.iter().map(|w| &w.1)).map(|p| format!("{}{}", p.code, when(p))).collect::<Vec<_>>().join(", ");
                (row.new.len() + row.worse.len(), harm.unwrap_or(format!("it brings {bad}")))
            } else {
                (100 - (stays.and_then(tall) > tall(self.p)) as usize, stays.map_or("the finding stays".into(), |p| format!("the finding stays: {}", brief(p))))
            };
            if near.as_ref().is_none_or(|n| rank < n.0) {
                near = Some((rank, format!("{}: {why}", o.spec)));
            }
        }
        if good.is_empty() {
            good.extend(spot);
            late = late && good.is_empty();
        }
        Answer { p: self.p.clone(), cause, sure, good: good.into_iter().map(|g| g.0).collect(), near: near.map(|n| n.1), tried, reached, late, same: 0, hand: vec![] }
    }
}

fn add_shift(c: &Case, i: usize, d: f64, add: &mut impl FnMut(String, &'static str)) {
    c.start(i, d).into_iter().for_each(|s| add(s, "time"));
}

fn each(group: &[String], change: &str) -> String {
    group.iter().map(|h| format!("{h} {change}")).collect::<Vec<_>>().join("; ")
}

fn a_size(c: &Case, w: &Who) -> f64 {
    c.life(w).size
}

fn pairs(film: &crate::film::Film, moments: &[Moment], every: usize) -> BTreeMap<(String, String), (String, String, f64)> {
    let mut out: BTreeMap<(String, String), (String, String, f64)> = BTreeMap::new();
    for m in moments.iter().step_by(every) {
        let mut all: Vec<(String, String, Vec<Rect>, usize)> = vec![];
        for f in m.facts.iter().filter(|f| f.opacity > 0.5) {
            let n = &film.scenes[f.scene].nodes[f.node];
            match &n.kind {
                Is::Text(_) if !f.ink.is_empty() => all.push((format!("{} {}", f.scene, n.key), n.label.clone(), f.ink.clone(), f.scene)),
                Is::Drawing(d) => all.extend(f.words.iter().filter(|w| w.3 > 0.5).map(|w| (format!("{} {} {}", f.scene, n.key, w.0), d.pieces[w.0].word.as_ref().map_or("a word".into(), |s| format!("\"{}\"", s.0)), vec![w.1], f.scene))),
                _ => {}
            }
        }
        for (i, a) in all.iter().enumerate() {
            for b in all[i + 1..].iter().filter(|b| b.3 == a.3) {
                let mut part: f64 = 0.0;
                for x in &a.2 {
                    for y in &b.2 {
                        let room = x.height().min(y.height()) * 0.1;
                        let small = area(*x).min(area(*y)).max(1.0);
                        part = part.max(meet(x.inflate(room, room), *y) / small);
                    }
                }
                if part > 0.0 {
                    let e = out.entry((a.0.clone(), b.0.clone())).or_insert((a.1.clone(), b.1.clone(), 0.0));
                    e.2 = e.2.max(part);
                }
            }
        }
    }
    out
}

fn clash(base: &Base, row: &Row) -> Option<String> {
    let (film, found) = (row.film.as_ref()?, row.found.as_ref()?);
    let every = (base.film.fps as usize / 6).max(1);
    let old = pairs(&base.film, &base.found.moments, every);
    pairs(film, &found.moments, every).into_iter().find(|(k, v)| v.2 > 0.02 && v.2 > old.get(k).map_or(0.0, |o| o.2) + 0.02).map(|(_, v)| format!("{} would come too close to {}", v.0, v.1))
}

fn touching(film: &crate::film::Film, moments: &[Moment], id: Id, every: usize) -> BTreeMap<String, f64> {
    let whole = film.w as f64 * film.h as f64;
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for m in moments.iter().step_by(every) {
        let Some(f) = fact(m, id).filter(|f| f.opacity > 0.5) else { continue };
        let Some(own) = f.ink.iter().copied().reduce(|a, b| a.union(b)).filter(|r| area(*r) > 1.0) else { continue };
        let me = &film.scenes[id.0].nodes[id.1];
        for g in m.facts.iter().filter(|g| g.scene == id.0 && g.node != id.1 && g.opacity > 0.4 && !me.parents.contains(&g.node)) {
            let n = &film.scenes[g.scene].nodes[g.node];
            if n.quiet {
                continue;
            }
            let mut push = |r: Rect, name: &str, big: f64| {
                if area(r) < whole * big {
                    let part = f.ink.iter().map(|i| meet(*i, r)).sum::<f64>() / f.ink.iter().map(|i| area(*i)).sum::<f64>().max(1.0);
                    if part < 0.97 || area(r) < area(own) * 2.0 {
                        let e = out.entry(name.to_string()).or_insert(0.0);
                        *e = e.max(part);
                    }
                }
            };
            match &n.kind {
                Is::Text(_) => g.ink.iter().for_each(|r| push(*r, &n.label, 1.0)),
                Is::Drawing(_) => g.drawn.iter().chain(g.words.iter().map(|w| &w.1)).for_each(|r| push(*r, &n.label, 0.3)),
                Is::Clip(c) if c.spots.is_some() => {
                    let Some(s) = &c.spots else { continue };
                    g.props.iter().filter(|p| s.names[p.0].1).for_each(|p| push(p.2, &s.names[p.0].0, 0.4));
                }
                Is::Box if !g.solid => {}
                _ => push(g.shown, &n.label, 0.5),
            }
        }
    }
    out
}

fn tight(film: &crate::film::Film, moments: &[Moment], every: usize) -> BTreeMap<String, (String, f64)> {
    let mut out: BTreeMap<String, (String, f64)> = BTreeMap::new();
    for m in moments.iter().step_by(every) {
        for f in m.facts.iter().filter(|f| f.opacity > 0.5) {
            let n = &film.scenes[f.scene].nodes[f.node];
            let mut put = |key: String, name: String, own: Rect, holds: &mut dyn Iterator<Item = Rect>| {
                let mid = own.center();
                let hold = holds.filter(|r| r.contains(mid) && area(*r) > area(own) * 1.05 && r.height() > own.height()).min_by(|a, b| area(*a).total_cmp(&area(*b)));
                if let Some(h) = hold {
                    let e = out.entry(key).or_insert((name, 0.0));
                    e.1 = e.1.max(own.width() / h.width());
                }
            };
            match &n.kind {
                Is::Drawing(d) => {
                    for w in f.words.iter().filter(|w| w.3 > 0.5) {
                        put(format!("{} {}", n.key, w.0), d.pieces[w.0].word.as_ref().map_or("a word".into(), |s| format!("\"{}\"", s.0)), w.1, &mut f.drawn.iter().copied());
                    }
                }
                Is::Text(_) => {
                    if let Some(own) = f.ink.iter().copied().reduce(|a, b| a.union(b)) {
                        let mut up = n.parents.iter().filter(|p| **p > 0).filter_map(|p| fact(m, (f.scene, *p))).filter(|g| g.solid).map(|g| g.rect);
                        put(n.key.clone(), n.label.clone(), own, &mut up);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn keys(film: &crate::film::Film) -> BTreeMap<String, Id> {
    film.scenes.iter().enumerate().flat_map(|(s, x)| x.nodes.iter().enumerate().map(move |(n, y)| (y.key.clone(), (s, n)))).collect()
}

fn fact(m: &Moment, id: Id) -> Option<&Fact> {
    m.facts.iter().find(|f| (f.scene, f.node) == id)
}

fn nearest(all: &[Moment], t: f64) -> Option<&Moment> {
    all.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs()))
}

fn life(moments: &[Moment], film: &crate::film::Film, w: &Who) -> Life {
    let mut out = Life { from: 0.0, to: 0.0, at: vec![], size: 0.0 };
    for (k, m) in moments.iter().enumerate() {
        let Some(f) = fact(m, w.id).filter(|f| seen(f, w.piece) > 0.5) else { continue };
        let Some(r) = ink(f, w.piece).filter(|r| area(*r) > 0.0) else { continue };
        if out.at.is_empty() {
            out.from = m.t;
        }
        out.to = m.t + 1.0 / film.fps as f64;
        out.at.push((k, r));
        let size = match (&film.scenes[w.id.0].nodes[w.id.1].kind, w.piece) {
            (_, Some(p)) => f.words.iter().find(|x| x.0 == p).map_or(0.0, |x| x.2),
            (Is::Text(x), _) => x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale,
            _ => 0.0,
        };
        out.size = out.size.max(size);
    }
    out
}

fn lum(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn effect(base: &Base, row: &Row, p: &Problem) -> String {
    let _ = base;
    let any = row.moves.iter().any(|m| m.own);
    let own = row.moves.iter().filter(|m| m.own || !any).take(2).map(|m| format!("{}: {}", m.label, m.tells.join("; "))).collect::<Vec<_>>().join(" | ");
    let gone = row.gone.iter().filter(|g| subject(g) != subject(p)).count();
    format!("{own}{}{}", if row.shown.is_empty() { "" } else { ". check will then also tell the finding it held back: empty" }, if gone > 0 { format!(". {gone} more finding{} with it", if gone == 1 { " goes" } else { "s go" }) } else { String::new() })
}

fn tall(p: &Problem) -> Option<f64> {
    p.text.split(" is only ").nth(1)?.split(' ').next()?.parse().ok()
}

fn decide(a: &Answer) -> &'static str {
    match a.p.code {
        "words-over-3d" | "bar-over-3d" => "which gives way, the words or the camera: give the words a calm part of the frame, or show them before or after this moment",
        "cut-3d" | "cut-start" | "cut-close" => "is the cut meant? If so leave it. If not, stand further back, or show less at once",
        "hangs-3d" => "does it stand or float: set it down, or let it move a little",
        "sudden-3d" => "how the thing gets there: carried, dropped, rolled in, grown, or shown by a cut",
        "let-twice" => "are these two moves or one: two names, or one line that holds both",
        "small-3d" => "what the shot is about: go near that one thing, or give it a shot of its own",
        "still-camera" | "still-start" => "what should live here: the camera, or one thing in the scene",
        "hollow" | "empty" | "sparse" | "lopsided" | "small" => "what belongs in the empty part: make the main thing larger, or bring in one thing the brief names. Moving what is there does not fill it",
        "too-small" if !a.reached => "where its size is written: nothing that was tried reached it, so whether it has room is not known. Give it the size that check names and look again",
        "too-small" => "what to give up: this text has no room to grow. Say it in fewer words, take a neighbour away, or give it a scene of its own",
        "squeezed" => "how the words are set: fewer in the line, more lines, or letters that keep more of their own shape",
        "small-open" | "small-close" => "how the film opens or closes: fewer words, on more lines, with the picture moved or made smaller to make room",
        "contrast" => "the ground under the words: no colour of the film reads on it all the time. Set the words on one calm colour, or move them off the picture",
        "edge" | "off-screen" | "cut-text" => "is it meant to leave the frame? If not, make the whole group smaller or lay it out again: there is no free place to move it to",
        "overlap" | "crowded" | "covered" => "which of the two matters at this moment: show one after the other, or lay the scene out again",
        "too-fast" => "what can go: fewer words, or a longer scene",
        "never-plays" | "never-seen" | "too-faint" => "is it still needed? If so, give it a time and a free place. If not, take it out",
        "dead-time" | "drawing-still" | "only-fades" => "what happens in this time: a movement that shows the subject at work, or a shorter scene",
        "first-frame" | "frame-zero" | "opens-empty" | "slow-start" | "blank" => "what is seen first: put the main thing of the film there from the first frame",
        "hard-cut" | "full-ending" | "flash" => "how the scenes are joined: what carries over from one to the next",
        "sound" | "sound-clip" | "sound-cut" | "sound-late" | "sound-masked" | "sound-loud" | "sound-words" | "voice-under" | "over-music" | "loop-sound" => "how it should sound: check names the volume or the time to write, and postyframes hear tells whether it worked",
        "voice-away" => "none about the picture: fetch the voice, then check again",
        "clear-lost" => "none about the picture: install a full build of ffmpeg, then check again",
        "voice-words" | "voice-language" | "voice-gone" => "what is said and by whom: the words of the line, its language and its speaker",
        "loop-short" | "loop-close" => "how long the close stands before the film goes back to its first picture: a longer last scene, or a shorter loop",
        "voice-short" | "music-short" => "how picture and sound end together: the check names the seconds that are missing",
        "brief" | "note" => "what was asked for: read the brief or the note again, and change the film or the note",
        "bounce" => "does something push it at that moment? If so leave it, or show what does. If not, lower the rebound, or let the engine bounce it with lands",
        "physics" => "how it should fall: change where it starts, what it lands on, or its time",
        "mirrored" => "is it meant? If not, backface-visibility: hidden on both faces shows each one only from its front",
        "pill" => "which shape is meant: 50% / 50% is an ellipse, 999px is a pill",
        "no-sign" => "the words: the sign goes, or an <icon> stands in its place. A font that has it, put in fonts/ beside the film, keeps the words as they are",
        "no-effect" => "none about the picture: what is written here does nothing, so it can go",
        _ => "is it meant? If so leave it. If not, change what the cause above names",
    }
}

fn write(base: &Base, a: &Answer, n: &mut usize, rows: &mut Vec<Row>, short: bool) -> String {
    let mut out = format!("{}{}\n", brief(&a.p), if a.same > 0 { format!("  (and {} more like it, from the same place in the film)", a.same) } else { String::new() });
    let most = if short { 3 } else { 12 };
    for (k, v) in a.cause.iter().take(most) {
        out += &format!("   {k:<10} {v}\n");
    }
    if !a.sure {
        out += "   cause      not certain: no single value in the film gives this\n";
    }
    if !a.hand.is_empty() {
        a.hand.iter().for_each(|h| out += &format!("   by hand    {h}\n"));
        return out + "              tested by check: it frees the words. Nothing else was tested, so check again after it\n";
    }
    if a.good.is_empty() {
        out += &format!("   no change  {}{}\n", if a.late { "found in the time for one call. Ask for this one alone, with its code or element" } else if a.tried == 0 { "none could be tried for this kind of finding" } else { "none of the changes tried removes it without harm" }, if a.tried > 0 { format!(" ({} tried)", a.tried) } else { String::new() });
        if let Some(m) = &a.near {
            out += &format!("   nearest    {m}\n");
        }
        if !a.late {
            out += &format!("   decide     {}\n", decide(a));
        }
        if !short && let Some((_, tip)) = a.p.text.split_once(". ") {
            out += &format!("   check says {}\n", tip.chars().take(260).collect::<String>());
        }
        return out;
    }
    for r in &a.good {
        *n += 1;
        out += &format!("   change {n}   {}\n              tried: it goes, nothing new. {}\n", r.label, if a.p.code == "no-effect" { "The picture stays as it is".into() } else { effect(base, r, &a.p) });
        rows.push(Row { label: r.label.clone(), files: r.files.clone(), film: None, found: None, bad: None, gone: vec![], new: vec![], worse: vec![], other: vec![], left: r.left, shown: vec![], differs: None, moves: vec![], same: r.same, broken: vec![] });
    }
    out
}

fn element(base: &Base, tag: usize, t: Option<f64>) -> String {
    let src = &base.src;
    let mut out = format!("{} <{}>, {}\n", src.handle(tag), src.tags[tag].name, src.spot(tag));
    let p = Problem { error: false, code: "", text: String::new(), place: String::new(), time: None };
    let c = Case { base, p: &p, who: vec![], t: t.unwrap_or(0.0) };
    let ids = base.trace().node(tag);
    for id in ids.iter().take(1) {
        let kid = base.film.scenes[id.0].nodes[id.1].kids.first().filter(|k| base.film.scenes[id.0].nodes[**k].key.ends_with("> text")).map_or(*id, |k| (id.0, *k));
        let w = Who { id: kid, piece: None, tag: Some(tag), name: String::new(), solid: None };
        let l = life(&base.found.moments, &base.film, &w);
        if l.at.is_empty() {
            out += "   now        never on screen\n";
        } else {
            let k = t.map_or(l.at.len() / 2, |t| (0..l.at.len()).min_by(|a, b| (base.found.moments[l.at[*a].0].t - t).abs().total_cmp(&(base.found.moments[l.at[*b].0].t - t).abs())).unwrap_or(0));
            let (m, r) = (&base.found.moments[l.at[k].0], l.at[k].1);
            let f = fact(m, kid);
            out += &format!("   now        at {:.2} s: x {:.0} y {:.0}, {:.0}×{:.0}{}, opacity {:.2}. On screen {:.2}–{:.2} s\n", m.t, r.x0, r.y0, r.width(), r.height(), if l.size > 0.0 { format!(", letters {:.0} px", l.size) } else { String::new() }, f.map_or(0.0, |f| f.opacity), l.from, l.to);
        }
        if let Some(r) = base.found.reads.iter().find(|r| r.id == kid) {
            out += &format!("   contrast   {:.1}, needs {}: {} on {}\n", r.ratio, r.need, hex(r.top), hex(r.back));
        }
    }
    if ids.is_empty()
        && let Some((_, l)) = attempt::groups(&base.film).into_iter().find(|(k, _)| k.ends_with(&format!(" > {}", src.title(tag)))) {
        out += &format!("   now        x {:.0} y {:.0}, {:.0}×{:.0}, opacity {:.2}. On screen {:.2}–{:.2} s of its scene\n", l.mid.x0, l.mid.y0, l.mid.width(), l.mid.height(), l.seen, l.from, l.to);
    }
    for n in ["left", "right", "top", "bottom", "x", "y", "pos", "size", "width", "height", "font-size", "color", "fill", "background", "opacity", "transform", "turn", "scale", "at", "until", "animation", "motion", "path"] {
        if let Some(o) = src.origin(tag, n) {
            out += &format!("   {:<10} {}  ({})\n", o.name, src.value(&o).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect::<String>(), c.from(&o));
        }
    }
    if src.origin(tag, "left").or(src.origin(tag, "top")).is_none() && !src.within(tag, "svg") && !src.solid(tag) {
        out += &format!("   place      {}\n", c.flow(&Who { id: (0, 0), piece: None, tag: Some(tag), name: String::new(), solid: None }));
    }
    out
}

fn as_json(a: &Answer, base: &Base, from: usize) -> Value {
    json!({"finding": brief(&a.p), "code": a.p.code, "cause": a.cause.iter().map(|c| json!({"what": c.0, "from": c.1})).collect::<Vec<_>>(), "certain": a.sure, "tried": a.tried, "like_it": a.same, "out_of_time": a.late, "by_hand": a.hand, "decide": if a.good.is_empty() && a.hand.is_empty() && !a.late { Some(decide(a)) } else { None }, "nearest": if a.good.is_empty() { a.near.clone() } else { None }, "changes": a.good.iter().enumerate().map(|(i, r)| json!({"number": from + i + 1, "change": r.label, "gives": effect(base, r, &a.p)})).collect::<Vec<_>>()})
}

pub fn why(path: &Path, size: Size, what: &[String], t: Option<f64>, json: bool) -> Result<bool, String> {
    let start = Instant::now();
    let base = Base::open(path, size)?;
    let t = t.map(|t| base.film.at(t));
    let list = {
        let mut l = base.found.list.clone();
        l.sort_by(|a, b| b.error.cmp(&a.error).then(a.time.map_or(0.0, |t| t.0).total_cmp(&b.time.map_or(0.0, |t| t.0))));
        l
    };
    let who = what.join(" ");
    let near = |p: &Problem| t.is_none_or(|t| p.time.is_none_or(|(a, b)| t >= a - 0.3 && t <= b + 0.3));
    let mut intro = String::new();
    let picked: Vec<Problem> = if who.is_empty() {
        list.iter().filter(|p| near(p)).cloned().collect()
    } else if let Some(p) = who.parse::<usize>().ok().and_then(|n| base.found.told().get(n.wrapping_sub(1)).cloned()) {
        vec![list.iter().find(|q| subject(q) == subject(&p)).cloned().unwrap_or(p)]
    } else if list.iter().any(|p| p.code == who) {
        list.iter().filter(|p| p.code == who && near(p)).cloned().collect()
    } else {
        let tags = base.src.find(&who);
        if tags.is_empty() {
            return Err(format!("{who} is not a finding, a number of one, or an element of this film. Elements: {}. Findings: {}", base.src.known(), if list.is_empty() { "none".into() } else { list.iter().map(|p| p.code).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ") }));
        }
        intro = element(&base, tags[0], t);
        list.iter().filter(|p| near(p) && Case::new(&base, p).who.iter().any(|w| w.tag.is_some_and(|i| tags.contains(&i)))).cloned().collect()
    };
    let one = picked.len() == 1;
    let until = start + Duration::from_secs(if one { 20 } else { 45 });
    let mut rows: Vec<Row> = vec![];
    let mut body = String::new();
    let mut items = vec![];
    let mut n = 0;
    let (mut fixed, mut left, mut by_hand) = (0, 0, 0);
    let mut firsts: Vec<(String, Problem)> = vec![];
    let mut answers: Vec<(Option<String>, Answer)> = vec![];
    let mut with: Vec<(Problem, usize)> = vec![];
    for (i, p) in picked.iter().enumerate() {
        let of = answers.iter().position(|(_, a)| a.good.first().is_some_and(|r| r.gone.iter().any(|g| subject(g) == subject(p) && g.time == p.time)));
        if let Some(k) = of {
            with.push((p.clone(), k));
            fixed += 1;
            continue;
        }
        let c = Case::new(&base, p);
        let key = c.key();
        if let Some((_, a)) = answers.iter_mut().find(|(k, a)| key.is_some() && *k == key && a.good.is_empty() && a.hand.is_empty()) {
            a.same += 1;
            left += 1;
            continue;
        }
        let rest = until.saturating_duration_since(Instant::now());
        let a = c.solve(if one { 2 } else { 1 }, Instant::now() + rest.mul_f64((3.0 / (picked.len() - i) as f64).clamp(0.2, 1.0)));
        if let Some(r) = a.good.first() {
            fixed += 1;
            firsts.push((r.label.clone(), p.clone()));
        } else if !a.hand.is_empty() {
            by_hand += 1;
        } else {
            left += 1;
        }
        answers.push((key, a));
    }
    let mut numbers = vec![];
    for (_, a) in &answers {
        items.push(as_json(a, &base, n));
        numbers.push(n + 1);
        body += &write(&base, a, &mut n, &mut rows, !one);
    }
    for (p, k) in &with {
        let r = &answers[*k].1.good[0];
        items.push(json!({"finding": brief(p), "code": p.code, "cause": [], "certain": true, "tried": 0, "nearest": null, "goes_with": numbers[*k], "changes": [{"number": numbers[*k], "change": r.label, "gives": if !r.shown.is_empty() { "goes with that change too. check will then also tell the finding it held back" } else { "goes with that change too" }}]}));
    }
    for k in 0..answers.len() {
        let also: Vec<String> = with.iter().filter(|w| w.1 == k).map(|w| brief(&w.0)).collect();
        if !also.is_empty() {
            body += &format!("change {} also removes: {}{}\n", numbers[k], also.iter().take(3).map(|t| t.chars().take(80).collect::<String>()).collect::<Vec<_>>().join(" | "), if also.len() > 3 { format!(" and {} more", also.len() - 3) } else { String::new() });
        }
    }
    let mut all = None;
    if firsts.len() > 1 {
        let mut spec = String::new();
        let mut best: Option<Row> = None;
        let mut count = 0;
        for (label, p) in &firsts {
            if best.as_ref().is_some_and(|b: &Row| b.gone.iter().any(|g| subject(g) == subject(p))) {
                count += 1;
                continue;
            }
            let next = if spec.is_empty() { label.clone() } else { format!("{spec}; {label}") };
            let Ok((files, touched)) = changed(&base, &next) else { continue };
            let row = base.run(&next, files, &touched);
            if row.clean() && clash(&base, &row).is_none() && row.gone.iter().any(|g| subject(g) == subject(p)) && row.gone.len() > best.as_ref().map_or(0, |b| b.gone.len()) {
                spec = next;
                count += 1;
                best = Some(row);
            }
        }
        if let Some(row) = best.filter(|_| count > 1) {
            n += 1;
            body += &format!("together     change {n}: {count} of these changes in one, tried: {} findings go, nothing new{}\n", row.gone.len(), if row.shown.is_empty() { "" } else { ". check will then also tell the finding it held back" });
            all = Some(json!({"number": n, "change": row.label, "gone": row.gone.len(), "held_back": !row.shown.is_empty()}));
            rows.push(row);
        }
    }
    memo::close();
    if !rows.is_empty() {
        attempt::keep_tries(&base, &rows);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    if json {
        println!("{}", json!({"element": intro, "findings": items, "together": all, "ms": ms.round()}));
        return Ok(true);
    }
    print!("{intro}");
    if picked.is_empty() {
        println!("{}", if intro.is_empty() { format!("nothing to explain{}: check finds {} in this film", t.map_or(String::new(), |t| format!(" at {t} s")), counts(&list)) } else { "   findings   none on it".to_string() });
        return Ok(true);
    }
    print!("{body}");
    println!("{fixed} of {} findings have a change that was tried and works{}. {ms:.0} ms", picked.len(), format!("{}{}", if by_hand > 0 { format!(", {by_hand} have a tested one to write by hand") } else { String::new() }, if left > 0 { format!(", {left} have none") } else { String::new() }));
    if !rows.is_empty() {
        println!("Write one into the film: postyframes apply {} {}. Take it back: --back", path.display(), if all.is_some() { n } else { 1 });
    }
    Ok(true)
}
