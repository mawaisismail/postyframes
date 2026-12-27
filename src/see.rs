use crate::{draw::{self, Canvas, Shot}, film::{self, Enter, Film, Kind, Problem}, render};
use image::{RgbaImage, imageops};
use std::{collections::BTreeMap, path::Path, sync::atomic::Ordering};
use vello_cpu::kurbo::{Point, Rect, Vec2};

type Key = (usize, usize, usize, u8);

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Words,
    Solid,
    Flat,
}

#[derive(Clone)]
pub struct Thing {
    pub key: Key,
    pub name: String,
    pub said: String,
    sort: Sort,
    pub named: bool,
    pub full: Rect,
    pub seen: Rect,
    ink: Vec<Rect>,
    base: Vec<f64>,
    pub shown: f64,
    pub size: f64,
    pub tint: Option<[f64; 3]>,
    calm: bool,
    open: f64,
}

impl Thing {
    fn away(&self) -> &'static str {
        if self.open < 0.02 { "hidden whole by a box with overflow: hidden" } else { "out of the picture" }
    }

    fn share(&self) -> f64 {
        area(self.seen) / area(self.full).max(1.0)
    }

    fn part(&self, film: &Film) -> f64 {
        area(self.seen) / (film.w as f64 * film.h as f64)
    }
}

pub struct Moment {
    pub t: f64,
    pub why: String,
}

struct Tick {
    t: f64,
    scene: usize,
    all: Vec<Thing>,
}

pub struct Seen {
    pub times: Vec<f64>,
    pub text: String,
    pub notes: Vec<String>,
    pub whys: Vec<String>,
    pub shots: Vec<RgbaImage>,
}

fn area(r: Rect) -> f64 {
    r.width().max(0.0) * r.height().max(0.0)
}

fn both(a: Rect, b: Rect) -> f64 {
    area(Rect::new(a.x0.max(b.x0), a.y0.max(b.y0), a.x1.min(b.x1), a.y1.min(b.y1)))
}

fn cutout(r: Rect, by: Rect) -> Rect {
    if both(r, by) > 0.0 { r.intersect(by) } else { Rect::ZERO }
}

fn eye(film: &Film, t: f64) -> Option<[f32; 7]> {
    let s = &film.scenes[scene(film, t)];
    s.nodes.iter().find_map(|n| match &n.kind {
        Kind::Clip(c) => c.spots.as_ref().and_then(|p| p.eye.get(c.index(t - s.start)).copied()),
        _ => None,
    })
}

fn scene(film: &Film, t: f64) -> usize {
    film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0)
}

fn shot(film: &Film, t: f64) -> Shot {
    draw::TELL.store(true, Ordering::Relaxed);
    let s = draw::shot(film, t);
    draw::TELL.store(false, Ordering::Relaxed);
    s
}

fn plain(c: [f32; 4]) -> [f64; 3] {
    [c[0] as f64, c[1] as f64, c[2] as f64]
}

const MOST: usize = 9;

pub fn sorted(film: &Film, shot: &Shot, t: f64) -> Vec<Thing> {
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let mut out = vec![];
    for (at, f) in shot.facts.iter().enumerate() {
        let wall = |r: Rect| crate::spot::window(film, shot, at).map_or(r, |w| crate::spot::overlap(r, w));
        let n = &film.scenes[f.scene].nodes[f.node];
        let base = Thing { key: (f.scene, f.node, 0, 0), name: n.label.clone(), said: String::new(), sort: Sort::Flat, named: n.label.contains('#'), full: f.rect, seen: cutout(f.rect, frame), open: 1.0, ink: vec![], base: vec![], shown: f.opacity, size: 0.0, tint: None, calm: n.quiet };
        match &n.kind {
            Kind::Text(x) => {
                let ink = f.ink.clone();
                let Some(all) = ink.iter().copied().reduce(|a, b| a.union(b)) else { continue };
                out.push(Thing { said: x.words.split_whitespace().collect::<Vec<_>>().join(" "), sort: Sort::Words, full: all, open: crate::spot::open(film, shot, at, all), seen: cutout(wall(all), frame), ink, base: rows(&f.base), size: x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale, tint: (!n.style.clip_text).then(|| plain(f.color.components)), ..base });
            }
            Kind::Drawing(d) => {
                for (i, r, size, seen, _) in &f.words {
                    let Some(said) = &d.pieces[*i].word else { continue };
                    let scene = &film.scenes[f.scene];
                    let live = |t: f64| d.says(*i, t).unwrap_or(said.0.clone());
                    let tint = match d.pieces[*i].fill {
                        crate::vector::Ink::Own(c) => Some(plain(c.components)),
                        crate::vector::Ink::Current => Some(plain(f.color.components)),
                        _ => None,
                    };
                    out.push(Thing { key: (f.scene, f.node, *i, 1), name: format!("\"{}\"", live(scene.dur)), said: live(t - scene.start), sort: Sort::Words, full: *r, open: crate::spot::open(film, shot, at, *r), seen: cutout(wall(*r), frame), ink: vec![*r], shown: *seen, size: *size, tint, ..base.clone() });
                }
                let mut parts: BTreeMap<usize, (Rect, f64)> = BTreeMap::new();
                for (i, r, seen, _) in &f.parts {
                    for g in d.pieces[*i].groups.iter().filter(|g| d.groups[**g].name.starts_with(['#', '.'])) {
                        parts.entry(*g).and_modify(|e| *e = (e.0.union(*r), e.1.max(*seen))).or_insert((*r, *seen));
                    }
                }
                for (g, (r, seen)) in parts {
                    let name = d.groups[g].name.clone();
                    out.push(Thing { key: (f.scene, f.node, g, 2), named: name.starts_with('#'), name, full: r, seen: cutout(r, frame), shown: seen, ..base.clone() });
                }
                if f.parts.is_empty() || area(f.rect) < area(frame) * 0.9 {
                    out.push(base);
                }
            }
            Kind::Clip(c) if c.spots.is_some() => {
                let Some(s) = &c.spots else { continue };
                for (i, full, seen) in &f.props {
                    let (name, named) = &s.names[*i];
                    out.push(Thing { key: (f.scene, f.node, *i, 3), name: name.clone(), sort: Sort::Solid, named: *named, full: *full, seen: cutout(*seen, frame), ..base.clone() });
                }
            }
            Kind::Box if f.node == 0 || n.moves.is_empty() && n.flight.is_none() && !n.label.contains('#') => {}
            Kind::Box if !f.solid && !n.label.contains('#') => {}
            _ if area(f.rect) > area(frame) * 0.97 => {}
            _ => out.push(base),
        }
    }
    out
}

pub fn standing(film: &Film, scene: usize, node: usize, group: Option<usize>, t: f64) -> bool {
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let now = shot(film, t);
    let Some(f) = now.facts.iter().find(|f| f.scene == scene && f.node == node) else { return false };
    let kind = &film.scenes[scene].nodes[node].kind;
    let there = |r: Rect, shown: f64| shown > 0.3 && area(r) > 1.0 && both(r, frame) > area(r) * 0.5;
    match (group, kind) {
        (Some(g), Kind::Drawing(d)) => {
            let all = f.parts.iter().filter(|p| d.pieces[p.0].groups.contains(&g)).map(|p| (p.1, p.2)).chain(f.words.iter().filter(|w| d.pieces[w.0].groups.contains(&g)).map(|w| (w.1, w.3))).reduce(|a, b| (a.0.union(b.0), a.1.max(b.1)));
            f.opacity > 0.3 && all.is_some_and(|a| there(a.0, a.1))
        }
        (_, Kind::Text(_)) => !f.ink.is_empty() && there(f.rect, f.opacity),
        _ => there(f.rect, f.opacity),
    }
}

pub fn only_words(film: &Film, times: impl Iterator<Item = f64>) -> Option<String> {
    let mut said = None;
    for t in times {
        let all = at(film, t);
        let there: Vec<&Thing> = all.iter().filter(|x| x.shown > 0.1 && area(x.seen) > 1.0 && !x.calm).collect();
        if there.iter().any(|x| x.sort != Sort::Words && !all.iter().any(|w| w.sort == Sort::Words && w.key.1 == x.key.1)) {
            return None;
        }
        said = said.or_else(|| there.iter().find(|x| x.sort == Sort::Words).map(|x| format!("\"{}\"", short(&x.said, 40))));
    }
    said
}

fn at(film: &Film, t: f64) -> Vec<Thing> {
    sorted(film, &shot(film, t), t)
}

pub fn closing(film: &Film, most: f64) -> Option<(String, f64)> {
    let end = film.at(f64::INFINITY);
    let there = |t: f64| at(film, t).into_iter().filter(|x| x.sort == Sort::Words && x.shown > 0.8 && x.said.chars().filter(|c| c.is_alphanumeric()).count() > 1);
    let main = there(end).max_by(|a, b| a.size.total_cmp(&b.size))?;
    let mut from = end;
    while end - from < most && from > 0.1 && there(from - 0.1).any(|x| x.key == main.key || x.said == main.said) {
        from -= 0.1;
    }
    Some((main.said, end - from + 1.0 / film.fps as f64))
}

fn ticks(film: &Film) -> Vec<Tick> {
    let n = (film.end() * film.fps as f64).round() as usize;
    draw::TELL.store(true, Ordering::Relaxed);
    let out = (0..n).map(|k| {
        let t = k as f64 / film.fps as f64;
        Tick { t, scene: scene(film, t), all: sorted(film, &draw::shot(film, t), t) }
    }).collect();
    draw::TELL.store(false, Ordering::Relaxed);
    out
}

fn way(v: Vec2) -> String {
    let (x, y) = (v.x.abs(), v.y.abs());
    let side = if v.x > 0.0 { "right" } else { "left" };
    let high = if v.y > 0.0 { "down" } else { "up" };
    if x > y * 2.4 { side.into() } else if y > x * 2.4 { high.into() } else { format!("{high}-{side}") }
}

fn slide(a: Rect, b: Rect) -> Vec2 {
    let one = |p: f64, q: f64| if p * q <= 0.0 { 0.0 } else if p.abs() < q.abs() { p } else { q };
    Vec2::new(one(b.x0 - a.x0, b.x1 - a.x1), one(b.y0 - a.y0, b.y1 - a.y1))
}

fn pieces<'a>(things: &'a [Thing], o: &'a Thing) -> Vec<&'a Thing> {
    let own: Vec<&Thing> = things.iter().filter(|x| o.sort == Sort::Solid && x.sort == Sort::Solid && !x.named && x.name == o.name && area(x.seen) > 1.0).collect();
    if own.is_empty() { vec![o] } else { own }
}

fn under(word: &Thing, over: &[&Thing]) -> f64 {
    let wide: f64 = word.ink.iter().map(|r| r.width()).sum::<f64>().max(1.0);
    let (mut hit, mut all) = (0.0, 0.0);
    for r in &word.ink {
        let n = ((r.width() / wide * 48.0).ceil() as usize).max(1);
        for (i, j) in (0..n).flat_map(|i| (0..5).map(move |j| (i, j))) {
            let p = Point::new(r.x0 + r.width() * (i as f64 + 0.5) / n as f64, r.y0 + r.height() * (j as f64 + 0.5) / 5.0);
            all += 1.0;
            hit += f64::from(over.iter().any(|o| o.seen.contains(p)));
        }
    }
    if all > 0.0 { hit / all } else { 0.0 }
}

fn holds(film: &Film, o: &Thing, word: &Thing) -> bool {
    let Some(Kind::Drawing(d)) = film.scenes.get(word.key.0).map(|s| &s.nodes[word.key.1].kind) else { return false };
    o.key.0 == word.key.0 && o.key.1 == word.key.1 && o.key.3 == 2 && word.key.3 == 1 && d.pieces[word.key.2].groups.contains(&o.key.2)
}

fn walk(v: Vec2) -> String {
    [(v.x, "right", "left"), (v.y, "down", "up")].iter().filter(|p| p.0.abs() >= 8.0).map(|p| format!("{:.0} px {}", p.0.abs(), if p.0 > 0.0 { p.1 } else { p.2 })).collect::<Vec<_>>().join(" and ")
}

fn series(all: &[Tick]) -> BTreeMap<Key, Vec<(usize, &Thing)>> {
    let mut out: BTreeMap<Key, Vec<(usize, &Thing)>> = BTreeMap::new();
    for (k, x) in all.iter().enumerate() {
        for th in x.all.iter().filter(|h| h.shown > 0.02 && area(h.full) > 1.0) {
            out.entry(th.key).or_default().push((k, th));
        }
    }
    out
}

fn cuts(film: &Film) -> Vec<f64> {
    let step = 1.0 / film.fps as f64;
    let n = (film.end() / step).round() as usize;
    let eyes: Vec<_> = (0..n).map(|k| eye(film, k as f64 * step)).collect();
    let far = |a: Option<[f32; 7]>, b: Option<[f32; 7]>| match (a, b) {
        (Some(a), Some(b)) => (0..6).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt(),
        _ => 0.0,
    };
    let go: Vec<f32> = eyes.windows(2).map(|w| far(w[0], w[1])).collect();
    (0..go.len()).filter(|k| {
        let near = [k.checked_sub(1).and_then(|k| go.get(k)), go.get(k + 1)].into_iter().flatten().fold(0.0f32, |a, b| a.max(*b));
        go[*k] > 0.25 && go[*k] > near * 6.0 && !film.scenes.iter().any(|s| (s.start - (*k + 1) as f64 * step).abs() < step * 1.5)
    }).map(|k| (k + 1) as f64 * step).collect()
}

fn short(said: &str, most: usize) -> String {
    if said.chars().count() <= most { said.to_string() } else { said.chars().take(most - 1).collect::<String>().trim_end().to_string() + "…" }
}

fn story(film: &Film, all: &[Tick], leaps: &[(f64, String)], most: usize) -> Vec<Moment> {
    let step = 1.0 / film.fps as f64;
    let side = (film.w as f64).min(film.h as f64);
    let last = film.end() - step;
    let mut picked = vec![Moment { t: 0.0, why: "the first frame".into() }, Moment { t: last, why: if film.back > 0.0 { "the last frame before the return" } else { "the last frame" }.into() }];
    let mut turns: Vec<(f64, String)> = vec![];
    for (i, s) in film.scenes.iter().enumerate().skip(1) {
        let how = format!("{:?}", s.enter).to_lowercase();
        turns.push(if s.enter == Enter::Cut { (s.start + step, format!("cut to scene {} ({})", i + 1, s.id)) } else { (s.start + s.over * 0.5, format!("scene {} ({}) arrives, {how}", i + 1, s.id)) });
    }
    turns.extend(cuts(film).into_iter().map(|t| (t, "the camera cuts".to_string())));
    turns.extend(crate::midway::all(film, most / 3).into_iter().map(|m| (m.t, m.why)));
    let lines = series(all);
    let mut words: Vec<(f64, f64, String, f64)> = vec![];
    let mut moves: Vec<(f64, String, f64)> = vec![];
    let worlds = lines.values().any(|v| v[0].1.sort == Sort::Solid && v[0].1.named);
    for v in lines.values() {
        let one = v[0].1;
        if one.calm {
            continue;
        }
        if one.sort == Sort::Words {
            let top = v.iter().map(|x| x.1.shown).fold(0.0, f64::max);
            let wide = v.iter().map(|x| area(x.1.full)).fold(0.0, f64::max);
            let most = v.iter().filter(|x| x.1.shown > 0.3).map(|x| x.1.open).fold(0.0, f64::max);
            if top < 0.3 || most < 0.85 || one.said.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
                continue;
            }
            let calm = |i: usize| v.get(i + 1).is_none_or(|n| (n.1.full.center() - v[i].1.full.center()).hypot() < side * 0.002 && (n.1.shown - v[i].1.shown).abs() < 0.02);
            let on = (0..v.len()).find(|i| v[*i].1.shown > top * 0.95 && v[*i].1.open > most * 0.95 && area(v[*i].1.full) > wide * 0.9 && calm(*i)).unwrap_or(v.len() / 2);
            words.push((all[v[on].0].t, all[v[v.len() - 1].0].t, format!("\"{}\"", short(&one.said, 34)), one.size));
            continue;
        }
        if one.sort == Sort::Solid && worlds && !one.named && !one.name.starts_with('#') {
            continue;
        }
        let go: Vec<f64> = v.windows(2).map(|p| if p[1].0 - p[0].0 == 1 { slide(p[0].1.full, p[1].1.full).hypot() } else { 0.0 }).collect();
        let turn = |k: usize| k > 0 && slide(v[k - 1].1.full, v[k].1.full).dot(slide(v[k].1.full, v[k + 1].1.full)) < 0.0;
        let mut i = 0;
        while i < go.len() {
            let from = i;
            let mut far = 0.0;
            while i < go.len() && go[i] > side * 0.12 * step && !(i > from && turn(i)) {
                far += go[i];
                i += 1;
            }
            if far > side * 0.08 {
                let mut sum = 0.0;
                let half = (from..i).find(|k| { sum += go[*k]; sum >= far / 2.0 }).unwrap_or(from);
                let long = (i - from) as f64 * step;
                let k = if long > 2.5 { (from..i).max_by(|a, b| go[*a].total_cmp(&go[*b])).unwrap_or(half) } else { half };
                let v0 = slide(v[k].1.full, v[(k + 1).min(v.len() - 1)].1.full);
                if v[k].1.share() > 0.2 && v[k].1.shown > 0.3 {
                    moves.push((all[v[k].0].t, format!("{}{} {}, moving {}", if one.sort == Sort::Solid && !one.named && one.name.starts_with('#') { "a part of " } else { "" }, one.name, if long > 2.5 { "at its fastest" } else { "in the middle of its way" }, way(v0)), far / side * if one.named { 2.0 } else { 1.0 }));
                }
            }
            i = i.max(from + 1);
        }
    }
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut groups: Vec<(f64, f64, Vec<String>)> = vec![];
    for (on, off, said, _) in words {
        match groups.last_mut() {
            Some(g) if on - g.0 < 0.45 && on < g.1 => {
                g.0 = on;
                g.1 = g.1.min(off);
                g.2.push(said);
            }
            _ => groups.push((on, off, vec![said])),
        }
    }
    let words: Vec<(f64, String)> = groups.into_iter().map(|g| (g.0, format!("{} fully on", if g.2.len() > 3 { format!("{} and {} more lines", g.2[..2].join(", "), g.2.len() - 2) } else { g.2.join(", ") }))).collect();
    let mut trouble: Vec<(f64, String)> = vec![];
    for v in lines.values().filter(|v| v[0].1.sort == Sort::Words && !v[0].1.calm) {
        let worst = v.iter().filter(|x| x.1.shown > 0.6).filter_map(|(k, w)| {
            all[*k].all.iter().filter(|o| o.named && o.sort == Sort::Solid && !o.calm && both(o.seen, w.full) > 0.0).map(|o| (under(w, &pieces(&all[*k].all, o)), all[*k].t, o.name.clone())).max_by(|a, b| a.0.total_cmp(&b.0))
        }).fold((0.12, 0.0, String::new()), |a, b| if b.0 > a.0 { b } else { a });
        if worst.0 > 0.12 {
            trouble.push((worst.1, format!("{} most on {}", short(&v[0].1.name, 34), worst.2)));
        }
    }
    trouble.extend(leaps.iter().map(|l| (l.0, l.1.split(" at once").next().unwrap_or("").split(" from one").next().unwrap_or("").to_string())));
    trouble.truncate(4);
    let near = |p: &[Moment], t: f64| p.iter().map(|m| (m.t - t).abs()).fold(f64::MAX, f64::min);
    for mut list in [turns, words, trouble] {
        while let Some(i) = (0..list.len()).max_by(|a, b| near(&picked, list[*a].0).total_cmp(&near(&picked, list[*b].0)).then(b.cmp(a))) {
            let (t, why) = list.swap_remove(i);
            if near(&picked, t) < 0.2 {
                if let Some(m) = picked.iter_mut().find(|m| (m.t - t).abs() < 0.2) {
                    m.why = if (t - m.t).abs() > step * 1.5 { format!("{}; {why} at {t:.1} s", m.why) } else { format!("{}; {why}", m.why) };
                }
            } else if picked.len() < most {
                picked.push(Moment { t: t.min(last), why });
            }
        }
    }
    let spare = (most.saturating_sub(picked.len())).div_ceil(2) + 1;
    for _ in 0..spare {
        if picked.len() >= most {
            break;
        }
        let gain = |m: &(f64, String, f64)| m.2.min(2.0) * near(&picked, m.0).min(1.0);
        let Some(i) = (0..moves.len()).filter(|i| near(&picked, moves[*i].0) >= 0.25).max_by(|a, b| gain(&moves[*a]).total_cmp(&gain(&moves[*b]))) else { break };
        let (t, why, _) = moves.swap_remove(i);
        picked.push(Moment { t: t.min(last), why });
    }
    picked.sort_by(|a, b| a.t.total_cmp(&b.t));
    while picked.len() < most {
        let Some(i) = (1..picked.len()).max_by(|a, b| (picked[*a].t - picked[*a - 1].t).total_cmp(&(picked[*b].t - picked[*b - 1].t))).filter(|i| picked[*i].t - picked[*i - 1].t > 0.8) else { break };
        let t = (picked[i].t + picked[i - 1].t) / 2.0;
        picked.insert(i, Moment { t: (t / step).round() * step, why: "between".into() });
    }
    picked
}

fn bright(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (a, b) = (bright(a), bright(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn hex(c: [f64; 3]) -> String {
    format!("#{}", c.map(|v| format!("{:02x}", (v * 255.0).round().clamp(0.0, 255.0) as u8)).concat())
}

fn mean(px: &[u8], (w, h): (usize, usize), r: Rect, n: (usize, usize)) -> Option<[f64; 3]> {
    let (mut sum, mut k) = ([0.0; 3], 0.0);
    for j in 0..n.1 {
        for i in 0..n.0 {
            let (x, y) = (r.x0 + r.width() * (i as f64 + 0.5) / n.0 as f64, r.y0 + r.height() * (j as f64 + 0.5) / n.1 as f64);
            if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 {
                continue;
            }
            let o = (y as usize * w + x as usize) * 4;
            (0..3).for_each(|c| sum[c] += px[o + c] as f64 / 255.0);
            k += 1.0;
        }
    }
    (k > 0.0).then(|| sum.map(|v| v / k))
}

fn legible(film: &Film, bare: &[u8], th: &Thing) -> Option<(f64, f64, Vec<[f64; 3]>)> {
    let tint = th.tint?;
    let size = (film.w as usize, film.h as usize);
    let wide: f64 = th.ink.iter().map(|r| r.width()).sum();
    let mut spots = vec![];
    for r in &th.ink {
        let n = ((r.width() / wide.max(1.0) * 24.0).round() as usize).max(1);
        for i in 0..n {
            for j in 0..2 {
                let cell = Rect::new(r.x0 + r.width() * i as f64 / n as f64, r.y0 + r.height() * j as f64 / 2.0, r.x0 + r.width() * (i + 1) as f64 / n as f64, r.y0 + r.height() * (j + 1) as f64 / 2.0);
                spots.extend(mean(bare, size, cell, (5, 4)));
            }
        }
    }
    if spots.is_empty() {
        return None;
    }
    let mut each: Vec<f64> = spots.iter().map(|b| ratio(std::array::from_fn(|i| tint[i] * th.shown + b[i] * (1.0 - th.shown)), *b)).collect();
    each.sort_by(f64::total_cmp);
    Some((each[each.len() / 2], each[each.len() / 10], spots))
}

fn repaint(tint: [f64; 3], under: &[[f64; 3]], need: f64) -> Option<([f64; 3], f64)> {
    let low = |c: [f64; 3]| {
        let mut all: Vec<f64> = under.iter().map(|b| ratio(c, *b)).collect();
        all.sort_by(f64::total_cmp);
        all[all.len() / 10]
    };
    (1..=20).flat_map(|k| [0.0, 1.0].map(|to| tint.map(|v| v + (to - v) * k as f64 / 20.0))).map(|c| (c, low(c))).find(|c| c.1 >= need * 1.05)
}

fn free(film: &Film, all: &[Tick], word: &Thing) -> Option<f64> {
    let (w, h) = (film.w as f64, film.h as f64);
    let edge = w.min(h) * 0.05;
    let walls: Vec<Rect> = all.iter().step_by(2).filter(|x| x.all.iter().any(|t| t.key == word.key && t.shown > 0.3)).flat_map(|x| x.all.iter().filter(|t| t.key != word.key && t.shown > 0.3 && !t.calm && (t.named || t.sort == Sort::Words)).flat_map(|t| pieces(&x.all, t)).map(|t| t.seen).filter(|r| area(*r) < w * h * 0.8)).collect();
    let r = word.full;
    let mut to: Vec<f64> = (0..).map(|k| edge + k as f64 * 10.0).take_while(|y| y + r.height() < h - edge).collect();
    to.sort_by(|a, b| (a - r.y0).abs().total_cmp(&(b - r.y0).abs()));
    to.into_iter().find(|y| walls.iter().all(|b| both(Rect::new(r.x0 - 8.0, y - 8.0, r.x1 + 8.0, y + r.height() + 8.0), *b) == 0.0)).map(|y| y - r.y0)
}

fn jumps(film: &Film, all: &[Tick]) -> Vec<(f64, String)> {
    let side = (film.w as f64).min(film.h as f64);
    let step = 1.0 / film.fps as f64;
    let cut = cuts(film);
    let mut out = vec![];
    for v in series(all).values().filter(|v| v[0].1.named && !v[0].1.calm || v[0].1.sort == Sort::Words) {
        let go: Vec<f64> = v.windows(2).map(|p| if p[1].0 - p[0].0 == 1 && p[0].1.shown > 0.3 && p[1].1.shown > 0.3 && p[0].1.share() > 0.3 && p[1].1.share() > 0.3 { slide(p[0].1.full, p[1].1.full).hypot() } else { 0.0 }).collect();
        for k in 0..go.len() {
            let near = [k.checked_sub(1).map(|k| go[k]), go.get(k + 1).copied()].into_iter().flatten().fold(0.0, f64::max);
            let t = all[v[k + 1].0].t;
            if go[k] > side * 0.08 && go[k] > near * 5.0 && !cut.iter().any(|c| (c - t).abs() < step * 1.5) && all[v[k].0].scene == all[v[k + 1].0].scene {
                let d = slide(v[k].1.full, v[k + 1].1.full);
                out.push((t, format!("{} jumps {} from one frame to the next at {t:.2} s, and moves {:.0} px a frame around it. Join the two positions: let the second formula start where the first ends", v[k].1.name, walk(d), near)));
            }
        }
    }
    let mut flips: Vec<(f64, &str, bool, Rect)> = vec![];
    let free = |k: usize| !cut.iter().any(|c| (c - all[k].t).abs() < step * 1.5) && all[k - 1].scene == all[k].scene;
    for k in (1..all.len()).filter(|k| free(*k)) {
        for (here, there, what) in [(k, k - 1, "appears"), (k - 1, k, "is gone")] {
            let keys: std::collections::HashSet<Key> = all[there].all.iter().filter(|x| x.sort == Sort::Solid && area(x.full) > 1.0).map(|x| x.key).collect();
            let mut new: BTreeMap<&str, Rect> = BTreeMap::new();
            for x in all[here].all.iter().filter(|x| x.sort == Sort::Solid && !x.named && area(x.seen) > 4.0 && !keys.contains(&x.key)) {
                new.entry(if x.name.starts_with('#') { &x.name } else { "something without an id" }).and_modify(|r| *r = r.union(x.seen)).or_insert(x.seen);
            }
            for (name, r) in new.into_iter().filter(|n| area(n.1) > side * side * 0.004) {
                flips.push((all[k].t, name, what == "appears", r));
            }
        }
    }
    let turned = crate::carry::morphs(film);
    flips.retain(|f| !turned.iter().any(|(from, to, who)| f.0 > from - step * 2.0 && f.0 < to + step * 2.0 && who.iter().any(|w| w == f.1)));
    for (t, name, comes, r) in flips.iter().filter(|f| flips.iter().filter(|g| g.1 == f.1).count() <= 3) {
        out.push((*t, format!("{}{name} {} at once at {t:.2} s, inside the picture at x {:.0} y {:.0}, {:.0}×{:.0}. Let it {}, or {} scale 0", if name.starts_with('#') { "a part of " } else { "" }, if *comes { "appears" } else { "is gone" }, r.x0, r.y0, r.width(), r.height(), if *comes { "come from outside the frame" } else { "leave the frame" }, if *comes { "grow from" } else { "shrink to" })));
    }
    out
}

fn picture(film: &Film, canvas: &mut Canvas, t: f64) -> Result<RgbaImage, String> {
    RgbaImage::from_raw(film.w as u32, film.h as u32, render::over_grey(canvas.average(film, t.clamp(0.0, film.dur - 0.001), 1, 0.0))).ok_or("the picture could not be made".into())
}

fn apart(a: (&std::path::Path, u64, usize, f64), b: (&std::path::Path, u64, usize, f64)) -> f64 {
    let small = |p: (&std::path::Path, u64, usize, f64)| -> Vec<f64> {
        let m = crate::clip::frame(p.0, p.1, p.2);
        let (w, h) = (m.width() as usize, m.height() as usize);
        let raw = m.data_as_u8_slice();
        let (nx, ny) = (64usize.min(w), 64usize.min(h));
        (0..nx * ny).map(|k| {
            let (x0, x1) = (k % nx * w / nx, (k % nx + 1) * w / nx);
            let (y0, y1) = (k / nx * h / ny, (k / nx + 1) * h / ny);
            let sum: usize = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).map(|i| raw[i] as usize * 3 + raw[i + 1] as usize * 6 + raw[i + 2] as usize).sum();
            sum as f64 / ((x1 - x0) * (y1 - y0) * 10) as f64
        }).collect()
    };
    let (p, q) = (small(a), small(b));
    p.iter().zip(&q).map(|(a, b)| (a - b).abs()).sum::<f64>() / p.len().max(1) as f64 / 2.55
}

fn trimmed(n: &crate::film::Node, c: &crate::clip::Clip, x: &crate::clip::Shot, plan: &crate::trim::Plan, loud: &crate::trim::Loud, start: f64) -> String {
    let mut out = format!("  {} \"{}\"  {:.2} s of its {:.2} s kept in {} piece{}, {:.2} s taken out{}\n", n.label, x.name, plan.long, plan.whole, plan.pieces.len(), if plan.pieces.len() == 1 { "" } else { "s" }, plan.out.iter().map(|o| o.1 - o.0).sum::<f64>(), if x.volume == Some(0.0) { "; SILENT as asked" } else { "" });
    let mut plain = false;
    for (i, p) in plan.pieces.iter().enumerate() {
        if let Some(b) = i.checked_sub(1).map(|b| &plan.pieces[b]) {
            let (old, new) = (&c.cuts[i - 1], &c.cuts[i]);
            let jump = apart((&old.dir, old.tag, old.frames - 1, 1.0), (&new.dir, new.tag, 0, 1.0));
            let usual = if old.frames > 1 { apart((&old.dir, old.tag, old.frames - 2, 1.0), (&old.dir, old.tag, old.frames - 1, 1.0)) } else { 0.0 };
            plain |= old.grown == new.grown;
            out += &format!("    cut at {:.2} s: sound {:.0} and {:.0} dB under the speech; the picture changes by {jump:.1}% (from frame to frame before it {usual:.1}%){}\n", start + p.at, loud.under(b.level[1]), loud.under(p.level[0]), if new.grown != old.grown { format!(", shown ×{:.2}", new.grown) } else { String::new() });
        }
        out += &format!("    {:.2}–{:.2} s  is {:.2}–{:.2} s of the file  \"{}\"\n", start + p.at, start + p.at + p.long, p.from, p.from + p.long, p.said);
    }
    for o in plan.out.iter().take(24) {
        out += &format!("    out {:.2}–{:.2} s ({:.2} s)  {}\n", o.0, o.1, o.1 - o.0, if o.2.is_empty() { "no words".to_string() } else { format!("\"{}\"", o.2) });
    }
    if plan.out.len() > 24 {
        out += &format!("    and {} more taken out\n", plan.out.len() - 24);
    }
    if plain {
        out += "    A small change of picture at a cut reads as a jump of the same shot: punch=\"1.08\" makes the picture larger or smaller again at a cut, at most every 4 s\n";
    }
    if c.cuts.iter().any(|c| c.grown > 1.0) || n.style.cover && (c.size.0 as f64 * n.rect.height() / (c.size.1 as f64 * n.rect.width().max(1.0)) - 1.0).abs() > 0.03 {
        out += "    The picture is cut to its place or made larger around its middle. The line \"face\" below says where one was found; whether it is cut well, look at it with postyframes sheet\n";
    }
    out
}

fn captions(film: &Film) -> String {
    let Some(r) = crate::zones::talk(film.w as f64, film.h as f64, &film.posts) else { return String::new() };
    let own = film.scenes.iter().flat_map(|s| &s.nodes).any(|n| n.label == ".pf-caps" && (n.rect.x0 - r.x0).abs() < 1.0 && (n.rect.x1 - r.x1).abs() < 1.0 && (n.rect.y1 - r.y1).abs() < 1.0);
    if own { format!("Captions stand in {}: x {:.0} to {:.0}, y {:.0} to {:.0}\n", crate::zones::told(&film.posts), r.x0, r.x1, r.y0, r.y1) } else { String::new() }
}

fn beats(film: &Film, all: &[Tick]) -> String {
    let mut out = String::new();
    let mut born: BTreeMap<(usize, usize), (f64, String)> = BTreeMap::new();
    for k in all {
        for x in k.all.iter().filter(|x| (x.named || x.sort == Sort::Words) && x.shown > 0.02) {
            let caption = film.scenes[x.key.0].nodes[x.key.1].parents.iter().any(|p| film.scenes[x.key.0].nodes[*p].label == ".pf-caps");
            if !caption {
                born.entry((x.key.0, x.key.1)).or_insert_with(|| (k.t, x.name.clone()));
            }
        }
    }
    for s in film.songs.iter().filter(|s| s.end - s.start > 2.0) {
        let p = match s.pulse() {
            Ok(p) => p,
            Err(m) => {
                out += &format!("  \"{}\"  no certain beat: {m}\n", s.src);
                continue;
            }
        };
        let times = s.beats(&p, film.dur);
        let list: Vec<String> = times.iter().take(24).map(|t| format!("{t:.2}")).collect();
        out += &format!("  \"{}\"  {:.1} beats a minute, one every {:.3} s, steady within {:.0} ms. In the film at {}{}\n", s.src, p.tempo(), p.period, (p.loose * 1000.0).max(5.0), list.join(" "), if times.len() > 24 { format!(" … {} beats, the last at {:.2} s", times.len(), times[times.len() - 1]) } else { String::new() });
        let near = |t: f64| times.iter().enumerate().min_by(|a, b| (a.1 - t).abs().total_cmp(&(b.1 - t).abs())).filter(|b| (b.1 - t).abs() <= p.period * 0.51).map(|(i, b)| format!("{t:.2} s, {:+.0} ms from beat {}", (t - b) * 1000.0, i + 1));
        let cuts: Vec<String> = film.scenes.iter().skip(1).filter_map(|x| near(x.start).map(|n| format!("{} {n}", x.id))).take(16).collect();
        if !cuts.is_empty() {
            out += &format!("    cuts: {}\n", cuts.join("; "));
        }
        let mut seen: Vec<&(f64, String)> = born.iter().filter(|b| b.1.0 > film.scenes[b.0.0].start + 0.1).map(|b| b.1).collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let come: Vec<String> = seen.into_iter().filter_map(|(t, n)| near(*t).map(|x| format!("{n} {x}"))).take(16).collect();
        if !come.is_empty() {
            out += &format!("    first seen: {}\n", come.join("; "));
        }
    }
    if out.is_empty() { out } else { format!("Beat (counted from the start of the music; at=\"beat 3\" counts from the start of its scene):\n{out}") }
}

fn footage(film: &Film, all: &[Tick]) -> String {
    let mut out = String::new();
    let mut talks = false;
    for s in &film.scenes {
        for (n, c) in s.nodes.iter().filter_map(|n| if let crate::film::Kind::Clip(c) = &n.kind { Some((n, c)) } else { None }) {
            let Some(x) = &c.shot else { continue };
            let from = x.shown.0.max(c.start);
            talks |= s.start < 3.0 && x.cut.as_ref().is_some_and(|c| !c.0.words.is_empty()) || film.cues.iter().any(|q| q.speech && q.start < 3.0 && matches!(&q.source, crate::sound::Source::File(_, t) if *t == c.tag));
            if let Some((plan, loud)) = &x.cut {
                out += &trimmed(n, c, x, plan, loud, s.start + c.start);
                continue;
            }
            let into = |t: f64| x.skip + c.speed.place((t - c.start).max(0.0));
            let mut say = vec![format!("{:.2}–{:.2} s shows {:.2}–{:.2} s of its {:.2} s{}", s.start + from, s.start + x.shown.1, into(from), if c.repeat { into(x.shown.1).min(x.long) } else { into(x.shown.1) }, x.long, if c.repeat { ", then again from the start" } else { "" })];
            if c.speed.changes() {
                say.push(format!("speed {}", c.speed.told(s.start + c.start)));
            }
            if let Some(end) = c.speed.when(x.long - x.skip).map(|t| c.start + t).filter(|t| c.speed.changes() && !c.repeat && *t < s.dur) {
                say.push(format!("the file ends at {:.2} s", s.start + end));
            }
            say.push(match (x.loud, x.volume) {
                (None, _) => "the file has no sound".into(),
                (Some(_), _) if !x.sounds() => "its sound is silence".into(),
                (Some(_), Some(v)) if v > 0.0 => format!("sound at volume {v}"),
                (Some(l), Some(_)) => format!("SILENT as asked, the file has sound (loudest {l:.0} dB)"),
                (Some(l), None) => format!("SILENT, but the file has sound (loudest {l:.0} dB): volume=\"1\" plays it, volume=\"0\" says silence is meant"),
            });
            if x.turned != 0 {
                say.push(format!("turned upright from its {}° tag", x.turned));
            }
            if x.uneven {
                say.push("uneven frame rate, each picture placed by its own time".into());
            }
            if let Some(l) = &x.light {
                say.push(format!("HDR ({l}) brought down to normal colours"));
            }
            out += &format!("  {} \"{}\"  {}\n", n.label, x.name, say.join("; "));
        }
    }
    let titled = all.iter().filter(|k| k.t <= 3.0).flat_map(|k| &k.all).any(|x| x.sort == Sort::Words && x.shown > 0.5 && !film.scenes[x.key.0].nodes[x.key.1].parents.iter().any(|p| film.scenes[x.key.0].nodes[*p].label == ".pf-caps"));
    if talks && !titled {
        out += "  In the first 3 s only captions are written on the picture. A title that says what it is about helps people who see it without sound\n";
    }
    if out.is_empty() { out } else { format!("Footage:\n{out}") }
}

pub fn facts(film: &Film, most: usize, own: &[f64], buttons: usize) -> Result<Seen, String> {
    let all = ticks(film);
    let leaps = jumps(film, &all);
    let list = if own.is_empty() { story(film, &all, &leaps, most) } else { own.iter().map(|t| Moment { t: *t, why: "asked for".into() }).collect() };
    let (w, h) = (film.w as f64, film.h as f64);
    let (side, step) = (w.min(h), 1.0 / film.fps as f64);
    let mut canvas = Canvas::new(film);
    let mut out = format!("{} moments of {:.1} s, {}×{}. x y and size in px; % is the share of the frame; contrast is typical / at its weakest tenth; since: against the moment before.\n", list.len(), film.dur, film.w, film.h) + &crate::seam::line(film).map_or(String::new(), |l| l + "\n") + &footage(film, &all) + &beats(film, &all) + &captions(film) + &crate::zones::facts(film, buttons);
    let mut seen = Seen { times: vec![], text: String::new(), notes: vec![], whys: vec![], shots: vec![] };
    let mut fixes: BTreeMap<(String, u8), (f64, f64, f64, usize, String)> = BTreeMap::new();
    let mut fix = |who: &str, kind: u8, t: f64, bad: f64, text: String| {
        let e = fixes.entry((who.to_string(), kind)).or_insert((t, t, bad, 0, text.clone()));
        (e.1, e.3) = (t, e.3 + 1);
        if bad > e.2 {
            (e.2, e.4) = (bad, text);
        }
    };
    let mut before: Vec<Thing> = vec![];
    let mut last: BTreeMap<Key, Vec<String>> = BTreeMap::new();
    let mut left_out = false;
    for m in &list {
        let now = shot(film, m.t);
        let mixing = film.scenes.get(scene(film, m.t)).is_some_and(|s| m.t < s.start + s.over);
        let mut fix = |who: &str, kind: u8, t: f64, bad: f64, text: String| if mixing { left_out = true } else { fix(who, kind, t, bad, text) };
        let things = sorted(film, &now, m.t);
        let bare = render::over_grey(canvas.draw(&now.unlettered(film), false).to_vec());
        let full = picture(film, &mut canvas, m.t)?;
        let size = (film.w as usize, film.h as usize);
        let (t0, t1) = ((m.t - step).max(0.0), (m.t + step).min(film.end() - 0.001));
        let (a, b) = if scene(film, t0) == scene(film, m.t) { (at(film, t0), at(film, t1)) } else { (things.clone(), at(film, t1)) };
        let long = if scene(film, t0) == scene(film, m.t) { t1 - t0 } else { t1 - m.t }.max(1e-6);
        let speed = |k: Key| {
            let (p, q) = (a.iter().find(|x| x.key == k)?, b.iter().find(|x| x.key == k)?);
            let v = slide(p.full, q.full) / long;
            (v.hypot() > side * 0.01).then_some(v)
        };
        let cam = match (eye(film, t0), eye(film, t1)) {
            (Some(a), Some(b)) => if (0..6).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt() > 0.0006 { ", camera moving" } else { ", camera still" },
            _ => "",
        };
        out += &format!("\n{:.2} s  {}  ({:.0}% of the frame has something in it{cam})\n", m.t, m.why, crate::used(&full) * 100.0);
        for f in now.facts.iter().filter(|f| f.opacity > 0.05) {
            let s = &film.scenes[f.scene];
            let crate::film::Kind::Clip(c) = &s.nodes[f.node].kind else { continue };
            if let Some(x) = c.shot.as_ref().filter(|_| !c.speed.even()) {
                let here = (m.t - s.start - c.start).max(0.0);
                let far = c.speed.place(here);
                let round = c.frames as f64 / c.fps;
                let (at, over) = if c.repeat { (far % round, false) } else { (far.min(round), far >= round) };
                out += &format!("  {} shows {:.2} s of \"{}\" at speed {:.2}{}\n", s.nodes[f.node].label, x.skip + at, x.name, c.speed.at(here), if over { ", its last picture: the clip has run out" } else { "" });
            }
        }
        for (who, r) in crate::veil::seen(film, &now) {
            out += &format!("  face in {who}  x {:.0} y {:.0}, {:.0}×{:.0}\n", r.x0, r.y0, r.width(), r.height());
        }
        let solids = things.iter().any(|x| x.sort == Sort::Solid && x.named);
        let mut show: Vec<&Thing> = things.iter().filter(|x| x.shown > 0.05 && !x.calm && (x.sort != Sort::Words || !x.said.is_empty()) && !(x.sort == Sort::Solid && solids && !x.named) && (x.sort == Sort::Words || x.named || x.part(film) > 0.01) && x.part(film) < 0.97).collect();
        let weight = |x: &Thing| match (x.sort, x.named) { (Sort::Words, _) => 3.0, (_, true) => 2.0, _ => 0.0 } + x.part(film).sqrt() + speed(x.key).map_or(0.0, |v| (v.hypot() / side).min(1.0) * 0.5);
        show.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
        let hidden = show.len().saturating_sub(MOST);
        let (mut calm, mut note) = (vec![], String::new());
        for x in show.into_iter().take(MOST) {
            let c = x.full;
            let was = before.iter().find(|p| p.key == x.key);
            let v = speed(x.key);
            let part = x.part(film);
            let cut: Vec<(f64, &str)> = [(-c.x0, "left"), (c.x1 - w, "right"), (-c.y0, "top"), (c.y1 - h, "bottom")].into_iter().filter(|p| p.0 > 1.0).collect();
            let mut say = vec![if area(x.seen) < 1.0 { x.away().to_string() } else { format!("x {:.0} y {:.0}, {:.0}×{:.0}, {}", c.x0, c.y0, c.width(), c.height(), if part < 0.01 { "under 1%".into() } else { format!("{:.0}%", part * 100.0) }) }];
            if x.sort == Sort::Words {
                say.push(format!("letters {:.0} px{}{}", x.size, on_lines(&x.base), if x.said.is_empty() || x.key.3 != 0 { String::new() } else { alone(film, x.key.0, x.key.1, x.size) }));
                let (least, good) = crate::check::legible(side, false);
                if x.size < least {
                    fix(&x.name, 0, m.t, least - x.size, format!("letters are {:.0} px, too small on a phone: font-size {good:.0}px or more", x.size));
                }
            }
            if (0.02..0.85).contains(&x.open) {
                say.push(format!("a box with overflow: hidden cuts it, {:.0}% shows", x.open * 100.0));
            }
            if x.shown < 0.97 {
                say.push(format!("opacity {:.2}", x.shown));
            }
            if area(x.seen) >= 1.0 && !cut.is_empty() {
                let which = cut.iter().map(|p| format!("{} by {:.0} px", p.1, p.0)).collect::<Vec<_>>().join(", ");
                say.push(format!("cut {which}, {:.0}% shows", x.share() * 100.0));
                if x.named && note.is_empty() && !mixing {
                    note = format!("{} cut {}, {:.0}% shows", x.name, cut.iter().map(|p| p.1).collect::<Vec<_>>().join(" "), x.share() * 100.0);
                }
                let fits = (w / c.width()).min(h / c.height()) * 0.94;
                let to = if fits < 1.0 { format!("it is larger than the frame: draw it ×{fits:.2} to fit") } else { format!("it fits when it is {}", walk(cut.iter().fold(Vec2::ZERO, |s, p| s + match p.1 { "left" => Vec2::new(p.0 + 9.0, 0.0), "right" => Vec2::new(-p.0 - 9.0, 0.0), "top" => Vec2::new(0.0, p.0 + 9.0), _ => Vec2::new(0.0, -p.0 - 9.0) }))) };
                if (x.named || x.sort == Sort::Words) && x.share() < 0.97 {
                    fix(&x.name, 1, m.t, 1.0 - x.share(), format!("cut {which} ({:.0}% shows): {to}", x.share() * 100.0));
                }
            } else if x.sort == Sort::Words && area(x.seen) >= 1.0 {
                let gap = [(c.x0, "left"), (w - c.x1, "right"), (c.y0, "top"), (h - c.y1, "bottom")].into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, ""));
                say.push(format!("{:.0} px from the {} edge", gap.0, gap.1));
                if gap.0 < side * 0.04 && v.is_none() {
                    fix(&x.name, 2, m.t, side * 0.04 - gap.0, format!("only {:.0} px from the {} edge: move it {:.0} px in", gap.0, gap.1, (side * 0.05 - gap.0).ceil()));
                }
            }
            if let Some((mid, low, under)) = legible(film, &bare, x).filter(|_| x.sort == Sort::Words) {
                say.push(format!("contrast {mid:.1} / {low:.1}"));
                let need = if x.size > side * 0.05 { 3.0 } else { 4.5 };
                if low < need && x.shown > 0.9 {
                    let to = repaint(x.tint.unwrap_or_default(), &under, need).map_or("no single colour works on all of it: move the words or calm what is behind them".into(), |(c, r)| format!("color {} gives {r:.1}, or move the words", hex(c)));
                    fix(&x.name, 3, m.t, need - low, format!("contrast falls to {low:.1} on a part of the letters (needs {need}): {to}"));
                    if note.is_empty() && !mixing {
                        note = format!("words {low:.1} contrast at the weakest");
                    }
                }
            }
            if x.sort == Sort::Words {
                for o in things.iter().filter(|o| o.key != x.key && o.named && !o.calm && o.sort != Sort::Words && (o.sort == Sort::Solid || o.part(film) < 0.8)) {
                    let own = pieces(&things, o);
                    let hit = under(x, &own);
                    if hit <= 0.05 || holds(film, o, x) || o.sort != Sort::Solid && both(o.seen, x.full) > area(x.full) * 0.98 {
                        continue;
                    }
                    let there = own.iter().map(|p| p.seen).filter(|r| x.ink.iter().any(|i| both(*i, *r) > 0.0)).reduce(|a, b| a.union(b)).unwrap_or(o.seen);
                    say.push(format!("{:.0}% of it on {}{}", hit * 100.0, o.name, if own.len() > 1 { format!(" (its part at x {:.0} y {:.0}, {:.0}×{:.0})", there.x0, there.y0, there.width(), there.height()) } else { String::new() }));
                    if hit > 0.12 {
                        let life: Vec<(f64, f64)> = all.iter().filter_map(|k| {
                            let (word, o) = (k.all.iter().find(|w| w.key == x.key && w.shown > 0.3)?, k.all.iter().find(|q| q.key == o.key));
                            Some((k.t, o.map_or(0.0, |o| under(word, &pieces(&k.all, o)))))
                        }).collect();
                        let hits: Vec<f64> = life.iter().filter(|l| l.1 > 0.08).map(|l| l.0).collect();
                        let (from, to) = (hits.first().copied().unwrap_or(m.t), hits.last().copied().unwrap_or(m.t));
                        let top = x.full.center().y < h / 2.0;
                        let way = if hits.len() * 2 < life.len() {
                            format!("it only passes there: keep {} {} y {:.0} until {to:.2} s", o.name, if top { "below" } else { "above" }, if top { x.full.y1 + side * 0.02 } else { x.full.y0 - side * 0.02 })
                        } else if let Some(d) = free(film, &all, x) {
                            format!("the words are free of every named thing the whole time when they are {}", walk(Vec2::new(0.0, d)))
                        } else if o.sort != Sort::Solid {
                            format!("no height is free the whole time at this size: make {} smaller or keep it {} y {:.0}, or give the words a ground of their own", o.name, if top { "below" } else { "above" }, if top { x.full.y1 + side * 0.02 } else { x.full.y0 - side * 0.02 })
                        } else {
                            format!("no height is free the whole time at this size: clear=\"{} {:.0}%\" on the shot keeps it free", if top { "top" } else { "bottom" }, if top { x.full.y1 / h * 100.0 + 2.0 } else { (h - x.full.y0) / h * 100.0 + 2.0 }.ceil())
                        };
                        fix(&x.name, 4, m.t, hit, format!("{:.0}% of the letters lie on {} at {:.2} s, from {from:.2} to {to:.2} s: {way}", hit * 100.0, o.name, m.t));
                    }
                }
            } else if part > 0.02 && !now.facts.is_empty() {
                let core = Rect::from_center_size(x.seen.center(), (x.seen.width() * 0.6, x.seen.height() * 0.6));
                let ring: Vec<[f64; 3]> = [Rect::new(x.seen.x0 - 24.0, x.seen.y0, x.seen.x0 - 4.0, x.seen.y1), Rect::new(x.seen.x1 + 4.0, x.seen.y0, x.seen.x1 + 24.0, x.seen.y1), Rect::new(x.seen.x0, x.seen.y0 - 24.0, x.seen.x1, x.seen.y0 - 4.0), Rect::new(x.seen.x0, x.seen.y1 + 4.0, x.seen.x1, x.seen.y1 + 24.0)].into_iter().filter_map(|r| mean(&bare, size, r, (12, 12))).collect();
                if let Some(own) = mean(&bare, size, core, (24, 24)).filter(|_| !ring.is_empty()) {
                    let round = std::array::from_fn(|i| ring.iter().map(|c| c[i]).sum::<f64>() / ring.len() as f64);
                    say.push(format!("mean colour {} on {}, {:.1}", hex(own), hex(round), ratio(own, round)));
                }
            }
            if let Some(v) = v {
                say.push(format!("moving {} {:.0} px/s", way(v), v.hypot()));
                if note.is_empty() && x.sort != Sort::Words {
                    note = format!("{} {} {:.0} px/s", x.name, way(v), v.hypot());
                }
            }
            let now_said: Vec<String> = say.iter().filter(|s| s.contains("contrast") || s.contains("% of it on")).cloned().collect();
            if let Some(p) = was {
                let d = c.center() - p.full.center();
                let grow = (area(c) / area(p.full).max(1.0)).sqrt();
                let mut new = vec![];
                if d.hypot() > side * 0.01 {
                    new.push(walk(d));
                }
                if !(0.95..=1.05).contains(&grow) {
                    new.push(format!("×{grow:.2} in size"));
                }
                if new.is_empty() && v.is_none() && now_said == last.get(&x.key).cloned().unwrap_or_default() && x.sort == p.sort && (x.shown - p.shown).abs() < 0.05 {
                    calm.push(x.name.clone());
                    continue;
                }
                new.retain(|n| !n.is_empty());
                say.push(if new.is_empty() { "since: same place".into() } else { format!("since: {}", new.join(", ")) });
            } else if !before.is_empty() {
                say.push("new".into());
            }
            if part < 0.0005 && was.is_none_or(|p| area(p.seen) < 1.0) {
                calm.push(format!("{} ({})", x.name, x.away()));
                continue;
            }
            last.insert(x.key, now_said);
            out += &format!("  {}  {}\n", x.name, say.join("; "));
        }
        let gone: Vec<String> = before.iter().filter(|p| p.shown > 0.3 && !p.calm && (p.sort == Sort::Words || p.named) && !things.iter().any(|x| x.key == p.key && x.shown > 0.05)).map(|p| p.name.clone()).collect();
        if !gone.is_empty() {
            out += &format!("  gone: {}\n", gone.iter().take(8).cloned().collect::<Vec<_>>().join(", "));
        }
        for m in crate::judge::facts(film, m.t).into_iter().filter(|m| !m.contains(": not on screen now")) {
            out += &format!("  {m}\n");
        }
        if !calm.is_empty() {
            out += &format!("  not changed: {}\n", calm.join(", "));
        }
        if hidden > 0 {
            out += &format!("  and {hidden} smaller things: postyframes facts film.html --at {:.2}\n", m.t);
        }
        seen.times.push(m.t);
        seen.notes.push(format!("{:.1} s  {}{}", m.t, m.why, if note.is_empty() { String::new() } else { format!(". {note}") }));
        seen.whys.push(format!("{:.1} s {}", m.t, m.why));
        seen.shots.push(full);
        before = things;
    }
    let mut end: Vec<String> = fixes.into_iter().map(|((who, _), (a, b, _, n, text))| format!("{who}, {}: {text}", if n == 1 { format!("{a:.2} s") } else { format!("{n} moments from {a:.2} to {b:.2} s") })).collect();
    let more = leaps.len().saturating_sub(6);
    end.extend(leaps.into_iter().take(6).map(|l| l.1));
    if more > 0 {
        end.push(format!("and {more} more jumps like these"));
    }
    let aside = if left_out { "Moments in the middle of a scene change are shown, not judged." } else { "" };
    let calm = format!("number is outside the usual range in the {} moments and at most {MOST} things in each that were looked at.", list.len());
    out += &match (end.is_empty(), left_out) {
        (true, false) => format!("\nNo {calm}\n"),
        (true, true) => format!("\n{aside} No other {calm}\n"),
        (false, _) => format!("\nOutside the usual range, with the value that changes it:\n{}\n{}", end.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"), if left_out { format!("{aside}\n") } else { String::new() }),
    };
    seen.text = out;
    Ok(seen)
}

fn safe(s: &str) -> String {
    s.chars().map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '{' => "&#123;".into(), '}' => "&#125;".into(), c => c.to_string() }).collect()
}

pub fn overlay(page: &mut RgbaImage, body: &str) -> Result<(), String> {
    let (w, h) = (page.width().next_multiple_of(2).clamp(64, 4096), page.height().next_multiple_of(2).clamp(64, 4096));
    let src = format!("<film width=\"{w}\" height=\"{h}\" fps=\"10\"><style>film {{ background: transparent; font-family: Inter; color: #ffffff }} p, svg {{ position: absolute; margin: 0px }}</style><scene duration=\"1s\" style=\"padding: 0px\">{body}</scene></film>");
    let (film, bad) = film::read(&src, Path::new("labels.html"))?;
    if let Some(p) = bad.first() {
        return Err(p.text.clone());
    }
    let px = Canvas::new(&film).average(&film, 0.0, 1, 0.0);
    for (x, y, p) in page.enumerate_pixels_mut() {
        let o = (y as usize * w as usize + x as usize) * 4;
        if o + 3 >= px.len() || px[o + 3] == 0 {
            continue;
        }
        let rest = 255 - px[o + 3] as u32;
        (0..3).for_each(|c| p.0[c] = (px[o + c] as u32 + p.0[c] as u32 * rest / 255).min(255) as u8);
    }
    Ok(())
}

pub fn label(x: f64, y: f64, wide: f64, size: f64, ground: &str, text: &str) -> String {
    format!("<p style=\"left: {x:.0}px; top: {y:.0}px; width: {wide:.0}px; font-size: {size:.0}px; line-height: 1.25; font-weight: 600; color: #ffffff; {ground}\">{}</p>", safe(text))
}

fn fitting(text: &str, wide: f64, size: f64, lines: usize) -> String {
    short(text, ((wide / (size * 0.56)) as usize * lines).saturating_sub(4).max(8))
}

pub fn sheet(film: &Film, seen: &Seen, big: bool, small: bool) -> Result<RgbaImage, String> {
    let k = if big { 2 } else { 1 };
    let width = 1520 * k;
    let columns = (if film.w > film.h { if small { 4 } else { 3 } } else if film.w == film.h { 4 } else if small { 8 } else { 6 }).min(seen.shots.len()).max(1) as u32;
    let most = if film.w > film.h { 500 } else { 370 } * k;
    let wide = ((width - 8) / columns - 8).min(most);
    let high = (wide as f64 * film.h as f64 / film.w as f64).round() as u32;
    let lines = if wide < 220 * k { 4 } else { 3 };
    let size = 15.0 * k as f64;
    let tall = (size * 1.25 * lines as f64) as u32 + 10;
    let rows = (seen.shots.len() as u32).div_ceil(columns);
    let mut page = RgbaImage::from_pixel(width, rows * (high + tall) + 8, image::Rgba([44, 46, 50, 255]));
    let mut body = String::new();
    for (i, (full, note)) in seen.shots.iter().zip(&seen.notes).enumerate() {
        let (x, y) = (8 + (i as u32 % columns) * (wide + 8), 8 + (i as u32 / columns) * (high + tall));
        imageops::replace(&mut page, &imageops::resize(full, wide, high, imageops::FilterType::Triangle), x as i64, y as i64);
        body += &label(x as f64, (y + high + 3) as f64, wide as f64, size, "", &fitting(note, wide as f64, size, lines));
    }
    overlay(&mut page, &body)?;
    Ok(page)
}

fn names(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(i, _)| !text[i + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_'))
}

fn culprits(p: &Problem, things: &[Thing]) -> Vec<Thing> {
    let mut out: Vec<Thing> = vec![];
    for x in things.iter().filter(|x| x.shown > 0.2 && x.share() > 0.04) {
        let told = x.name.contains(['#', '.', '"', ' ']) && names(&p.text, &x.name) || x.said.chars().count() > 1 && x.sort == Sort::Words && p.text.contains(&format!("\"{}\"", x.said.chars().take(40).collect::<String>()));
        if told && !out.iter().any(|o| o.name == x.name && (x.sort == Sort::Solid || (o.seen.center() - x.seen.center()).hypot() < 4.0)) {
            out.push(x.clone());
        }
    }
    out.truncate(4);
    out
}

fn blame(film: &Film, p: &Problem, t: f64) -> Option<(f64, Vec<Thing>)> {
    let (a, b) = p.time?;
    if t < a - 0.02 || t > b + 0.04 {
        return None;
    }
    let who = culprits(p, &at(film, t));
    if who.is_empty() {
        return None;
    }
    let lost = who.iter().map(|x| if x.share() > 0.99 { 0.0 } else { 1.0 - (x.share() - 0.5).abs() }).fold(0.0, f64::max);
    let meet = if who.len() > 1 { both(who[0].seen, who[1].seen) / area(who[0].seen).min(area(who[1].seen)).max(1.0) } else { 0.0 };
    let dim = who.iter().map(|x| x.shown).fold(1.0, f64::min);
    Some((who.len() as f64 * 2.0 + meet + lost + dim, who))
}

pub struct Mark {
    pub t: f64,
    pub on: Vec<(usize, Vec<Thing>)>,
}

pub fn marked(film: &Film, list: &[Problem], most: usize, take: impl Fn(&Problem) -> bool) -> Vec<Mark> {
    let mut best: Vec<(usize, f64, f64)> = vec![];
    for (i, p) in list.iter().enumerate().filter(|x| take(x.1)) {
        let Some((a, b)) = p.time else { continue };
        let n = (((b - a) * 8.0).ceil() as usize).clamp(1, 24);
        let top = (0..=n).map(|k| (a + (b - a) * k as f64 / n as f64).min(film.end() - 0.01)).filter_map(|t| blame(film, p, t).map(|x| (t, x.0))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0)));
        if let Some((t, v)) = top {
            best.push((i, t, v));
        }
    }
    let mut out = vec![];
    let mut left = best.clone();
    while !left.is_empty() && out.len() < most {
        let on = |t: f64| left.iter().filter_map(|(i, _, v)| blame(film, &list[*i], t).filter(|x| x.0 >= v - 0.45).map(|x| (*i, x.1))).collect::<Vec<_>>();
        let Some((t, on)) = left.iter().map(|x| (x.1, on(x.1))).max_by_key(|x| (x.1.iter().map(|o| if list[o.0].error { 10 } else { 1 }).sum::<usize>(), usize::MAX - (x.0 * 1000.0) as usize)) else { break };
        if on.is_empty() {
            break;
        }
        left.retain(|x| !on.iter().any(|o| o.0 == x.0));
        out.push(Mark { t, on });
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

pub fn marks_at(film: &Film, list: &[Problem], t: f64) -> Mark {
    Mark { t, on: list.iter().enumerate().filter_map(|(i, p)| blame(film, p, t).map(|x| (i, x.1))).collect() }
}

pub fn draw_marks(film: &Film, list: &[Problem], m: &Mark, wide: u32) -> Result<RgbaImage, String> {
    let full = picture(film, &mut Canvas::new(film), m.t)?;
    let k = wide as f64 / film.w as f64;
    let high = (film.h as f64 * k).round() as u32;
    let mut page = imageops::resize(&full, wide, high, imageops::FilterType::Triangle);
    let mut body = format!("<svg viewBox=\"0 0 {wide} {high}\" style=\"left: 0px; top: 0px; width: {wide}px; height: {high}px\">");
    let mut tags = label(6.0, high as f64 - 28.0, 74.0, 16.0, "background: #101216; padding: 2px 6px", &format!("{:.2} s", m.t));
    let mut used: Vec<Rect> = vec![];
    let mut boxes: Vec<(Rect, String, bool, Vec<usize>)> = vec![];
    for (i, who) in &m.on {
        for x in who {
            match boxes.iter_mut().find(|b| b.1 == x.name && (b.0.center() - x.seen.center()).hypot() < 4.0) {
                Some(b) => {
                    b.2 |= list[*i].error;
                    b.3.push(i + 1);
                }
                None => boxes.push((x.seen, x.name.clone(), list[*i].error, vec![i + 1])),
            }
        }
    }
    boxes.sort_by(|a, b| area(b.0).total_cmp(&area(a.0)));
    for (seen, name, error, numbers) in boxes {
        let color = if error { "#ff2d3d" } else { "#ff8a00" };
        let r = Rect::new(seen.x0 * k, seen.y0 * k, seen.x1 * k, seen.y1 * k).inflate(3.0, 3.0).intersect(Rect::new(2.0, 2.0, wide as f64 - 2.0, high as f64 - 2.0));
        for (c, w) in [("#ffffff", 6.0), (color, 3.0)] {
            body += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{w}\"/>", r.x0, r.y0, r.width(), r.height());
        }
        let text = format!("{}{}", numbers.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(","), if name.contains('"') { String::new() } else { format!(" {}", short(&name, 20)) });
        let long = text.chars().count() as f64 * 9.0 + 14.0;
        let left = r.x0.min(wide as f64 - long - 4.0).max(4.0);
        let right = (r.x1 - long).max(4.0);
        let ways = [(left, r.y0 - 24.0), (right, r.y0 - 24.0), (left, r.y1), (right, r.y1), (r.x0 - long, r.y0), (r.x1, r.y0), (left, r.y0 + 3.0), (right, r.y1 - 26.0)];
        let spot = ways.iter().map(|p| Rect::new(0.0, 0.0, long, 24.0) + Vec2::new(p.0, p.1)).find(|s| s.x0 >= 0.0 && s.y0 >= 0.0 && s.x1 <= wide as f64 && s.y1 <= high as f64 - 30.0 && !used.iter().any(|u| both(*u, *s) > 0.0)).unwrap_or(Rect::new(0.0, 0.0, long, 24.0) + Vec2::new(left, (r.y0 + 3.0).min(high as f64 - 56.0)));
        used.push(spot);
        tags += &label(spot.x0, spot.y0, long, 16.0, &format!("background: {}; padding: 2px 6px; white-space: nowrap", if error { "#c81526" } else { "#b35c00" }), &text);
    }
    overlay(&mut page, &(body + "</svg>" + &tags))?;
    Ok(page)
}

fn asked(things: &[Thing], who: &str) -> Vec<Thing> {
    let flat = |s: &str| s.trim().trim_matches('"').split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let want = flat(who);
    let bare = want.trim_start_matches('#');
    let ways: [&dyn Fn(&Thing) -> bool; 5] = [&|x| x.name.to_lowercase().split([' ', '#']).filter(|n| !n.is_empty()).any(|n| n == bare) && x.name.contains('#'), &|x| x.name.to_lowercase() == want, &|x| flat(&x.said) == want, &|x| !x.said.is_empty() && flat(&x.said).contains(&want), &|x| x.name.to_lowercase().split('"').next().unwrap_or("").trim() == want];
    ways.iter().map(|w| things.iter().filter(|x| w(x)).cloned().collect::<Vec<_>>()).find(|l| !l.is_empty()).unwrap_or_default()
}

pub fn rows(base: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = vec![];
    for y in base.iter().map(|b| b.round()) {
        if !out.iter().any(|o| (o - y).abs() < 3.0) {
            out.push(y);
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

pub fn alone(film: &Film, scene: usize, node: usize, size: f64) -> String {
    let Kind::Text(x) = &film.scenes[scene].nodes[node].kind else { return String::new() };
    let said: Vec<&str> = x.lines.iter().map(|r| x.words.get(r.clone()).unwrap_or("").trim()).filter(|l| !l.is_empty()).collect();
    let (Some(last), n) = (said.last(), said.len()) else { return String::new() };
    let single = |l: &str| l.split_whitespace().count() == 1;
    if size < film.w.min(film.h) as f64 * 0.065 || n < 2 || !single(last) || said[..n - 1].iter().any(|l| single(l)) {
        return String::new();
    }
    let cure = if x.fit { "text-wrap: balance shares the words out".to_string() } else { format!("fit=\"{}\" sets it on {}", n - 1, if n == 2 { "one line".to_string() } else { format!("{} lines", n - 1) }) };
    format!(", its last line is the single word \"{last}\": {cure}")
}

fn on_lines(base: &[f64]) -> String {
    match base.len() {
        0 => String::new(),
        1 => format!(" on baseline y {:.0}", base[0]),
        n => format!(" on baselines y {}{}", base.iter().take(5).map(|y| format!("{y:.0}")).collect::<Vec<_>>().join(", "), if n > 5 { " …" } else { "" }),
    }
}

pub fn baselines(base: &[f64]) -> String {
    on_lines(&rows(base))
}

fn called(film: &Film, t: f64, who: &str) -> Vec<Thing> {
    let things = at(film, t);
    let whole = asked(&things, who);
    let flat = |s: &str| s.trim().trim_matches('"').split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if who.starts_with('#') || whole.iter().any(|x| x.said.is_empty() || flat(&x.said) == flat(who)) {
        return whole;
    }
    let k = scene(film, t);
    let phrase = who.trim().trim_matches('"').trim_matches('\'');
    let wants = crate::spot::word(film, k, phrase);
    if wants.is_empty() {
        return whole;
    }
    let now = draw::shot(film, t);
    let first = now.facts.iter().position(|f| f.scene == k).unwrap_or(0);
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let out: Vec<Thing> = wants.iter().filter_map(|w| {
        let s = crate::spot::find(film, k, &now, (first, 0), std::slice::from_ref(w))?;
        let near = things.iter().find(|x| x.key.0 == k && x.key.1 == w.node() && x.sort == Sort::Words)?;
        let ink: Vec<Rect> = s.lines.iter().map(|l| s.frame(l.ink)).collect();
        let full = s.shown();
        let base = s.lines.iter().filter_map(|l| l.base.map(|b| s.out(Point::new(l.ink.center().x, b)).y.round())).collect();
        Some(Thing { name: format!("\"{phrase}\""), said: phrase.to_string(), full, seen: cutout(full, frame), ink, base, shown: s.alpha, ..near.clone() })
    }).collect();
    if out.is_empty() { whole } else { out }
}

fn single(all: Vec<Thing>) -> Option<Thing> {
    all.into_iter().filter(|x| x.shown > 0.02 && area(x.seen) > 1.0).max_by(|a, b| (area(a.seen) * a.shown).total_cmp(&(area(b.seen) * b.shown)))
}

fn known(film: &Film) -> String {
    let mut out: Vec<String> = vec![];
    for k in 0..12 {
        for x in at(film, film.end() * (k as f64 + 0.5) / 12.0).into_iter().filter(|x| x.named || x.sort == Sort::Words) {
            if !out.contains(&x.name) {
                out.push(x.name);
            }
        }
    }
    out.truncate(24);
    out.join(", ")
}

fn best(film: &Film, who: &str) -> Option<f64> {
    let n = (film.end() / 0.1).ceil() as usize;
    (0..n).map(|k| k as f64 * 0.1).filter_map(|t| single(called(film, t, who)).map(|x| (t, (x.share() * x.shown * 20.0).round(), area(x.seen)))).max_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)).then(b.0.total_cmp(&a.0))).map(|x| x.0)
}

pub fn close(film: &Film, who: &str, t: Option<f64>) -> Result<(RgbaImage, String), String> {
    let top = best(film, who).ok_or_else(|| format!("nothing called {who} is ever on screen. There is: {}", known(film)))?;
    let t = t.unwrap_or(top).min(film.dur - 0.001);
    let x = single(called(film, t, who)).ok_or_else(|| format!("{who} is not in the picture at {t:.2} s. It is seen best at {top:.1} s"))?;
    let (w, h) = (film.w as f64, film.h as f64);
    let r = x.seen;
    let room = (r.width().max(r.height()) * 0.12).max(24.0);
    let least = w.min(h) * 0.22;
    let c = r.center();
    let half = ((r.width() / 2.0 + room).max(least / 2.0), (r.height() / 2.0 + room).max(least / 2.0));
    let (x0, y0) = ((c.x - half.0).max(0.0).floor() as u32, (c.y - half.1).max(0.0).floor() as u32);
    let (x1, y1) = ((c.x + half.0).min(w).ceil() as u32, (c.y + half.1).min(h).ceil() as u32);
    let full = picture(film, &mut Canvas::new(film), t)?;
    let crop = imageops::crop_imm(&full, x0, y0, (x1 - x0).max(1), (y1 - y0).max(1)).to_image();
    let long = crop.width().max(crop.height()) as f64;
    let k = if long > 1100.0 { 1100.0 / long } else { (900.0 / long).floor().clamp(1.0, 3.0) };
    let out = if k == 1.0 { crop } else { imageops::resize(&crop, (crop.width() as f64 * k).round() as u32, (crop.height() as f64 * k).round() as u32, imageops::FilterType::CatmullRom) };
    let letters = if x.size > 0.0 { format!("letters {:.0} px{}, ", x.size, on_lines(&x.base)) } else { String::new() };
    let cut = if x.share() < 0.98 { format!(", {:.0}% of it is inside the frame", x.share() * 100.0) } else { String::new() };
    Ok((out, format!("{t:.2}s  {}  x {:.0} y {:.0}, {:.0}×{:.0} px, {letters}{:.1}% of the frame{cut}. Shown {}", x.name, x.full.x0, x.full.y0, x.full.width(), x.full.height(), x.part(film) * 100.0, if k == 1.0 { "at full size".into() } else { format!("×{k:.2}") })))
}

struct Track {
    name: String,
    at: Vec<(f64, Point, Rect)>,
    path: f64,
    rank: f64,
}

fn tracks(film: &Film, a: f64, b: f64, on: Option<&str>) -> Vec<Track> {
    let step = 1.0 / film.fps as f64;
    let mut all: BTreeMap<Key, (Thing, Vec<(f64, Point, Rect)>)> = BTreeMap::new();
    let n = ((b - a) / step).round() as usize;
    let mut solids = false;
    for k in 0..=n {
        let t = (a + k as f64 * step).min(film.dur - 0.001);
        let list = at(film, t);
        solids |= list.iter().any(|x| x.sort == Sort::Solid && x.named);
        let list = on.map_or(list, |o| called(film, t, o));
        for x in list.into_iter().filter(|x| x.shown > 0.15 && x.share() > 0.02 && !x.calm) {
            let e = all.entry(x.key).or_insert_with(|| (x.clone(), vec![]));
            let c = e.1.last().map_or(x.full.center(), |p: &(f64, Point, Rect)| p.1 + slide(e.0.full, x.full));
            e.1.push((t, c, x.seen));
            e.0 = x;
        }
    }
    let (w, h) = (film.w as f64, film.h as f64);
    let mut out: Vec<Track> = all.into_values().filter(|(x, v)| v.len() > 2 && !(x.sort == Sort::Solid && solids && !x.named && !x.name.starts_with('#')) && (on.is_some() || v.iter().map(|p| area(p.2)).fold(0.0, f64::max) < w * h * 0.8)).map(|(x, at)| {
        let path = at.windows(2).map(|p| (p[1].1 - p[0].1).hypot()).sum::<f64>();
        let name = if x.sort == Sort::Solid && !x.named && x.name.starts_with('#') { format!("a part of {}", x.name) } else { x.name };
        Track { name, at, path, rank: path * if x.named { 2.0 } else { 1.0 } }
    }).filter(|k| on.is_some() || k.path > w.min(h) * 0.02).collect();
    out.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    let mut kept: Vec<Track> = vec![];
    for k in out {
        let loose = if k.name.starts_with("a part") { w.min(h) * 0.12 } else { 1.5 };
        let end = |k: &Track| k.at[k.at.len() - 1].1;
        let same = loose > 2.0 && kept.iter().any(|o| o.name == k.name && (end(o) - end(&k)).hypot() < loose) || kept.iter().any(|o| o.at.len() == k.at.len() && o.at.iter().zip(&k.at).all(|(p, q)| ((p.1 - o.at[0].1) - (q.1 - k.at[0].1)).hypot() < loose));
        if !same && kept.len() < 5 {
            kept.push(k);
        }
    }
    kept
}

fn told(film: &Film, k: &Track) -> String {
    let go: Vec<Vec2> = k.at.windows(2).map(|p| p[1].1 - p[0].1).collect();
    let (first, last) = (k.at[0], k.at[k.at.len() - 1]);
    let fast = (0..go.len()).max_by(|a, b| go[*a].hypot().total_cmp(&go[*b].hypot())).unwrap_or(0);
    let fps = film.fps as f64;
    let side = (film.w as f64).min(film.h as f64);
    let mut out = format!("{}  {:.2}–{:.2} s: from {:.0},{:.0} to {:.0},{:.0}, path {:.0} px, fastest {:.0} px/s at {:.2} s ({:.0} px a frame)", k.name, first.0, last.0, first.1.x, first.1.y, last.1.x, last.1.y, k.path, go[fast].hypot() * fps, k.at[fast].0, go[fast].hypot());
    let mut back = vec![];
    let mut old = Vec2::ZERO;
    for (i, v) in go.iter().enumerate().filter(|v| v.1.hypot() > side * 0.0015) {
        if old.hypot() > 0.0 && v.dot(old) < 0.0 {
            back.push(format!("{:.2}", k.at[i].0));
        }
        old = *v;
    }
    if !back.is_empty() {
        out += &format!(", turns back at {} s", back.iter().take(6).cloned().collect::<Vec<_>>().join(", "));
    }
    for i in 0..go.len() {
        let near = [i.checked_sub(1).map(|i| go[i]), go.get(i + 1).copied()].into_iter().flatten().map(|v| v.hypot()).fold(0.0, f64::max);
        if go[i].hypot() > side * 0.06 && go[i].hypot() > near * 4.0 {
            out += &format!(", JUMPS {:.0} px at {:.2} s", go[i].hypot(), k.at[i + 1].0);
        }
    }
    let still = go.iter().filter(|v| v.hypot() < side * 0.0004).count();
    if still * 10 > go.len() * 2 {
        out += &format!(", stands still {:.0}% of the time", still as f64 / go.len() as f64 * 100.0);
    }
    out
}

pub fn around(film: &Film, t: f64, over: f64, on: Option<&str>) -> Result<(RgbaImage, String), String> {
    let step = 1.0 / film.fps as f64;
    let over = over.clamp(step * 7.0, film.dur);
    let a = (t - over / 2.0).clamp(0.0, film.dur - over);
    let a = (a / step).round() * step;
    let b = (a + over).min(film.dur - step);
    let paths = tracks(film, a, b, on);
    if let (Some(o), true) = (on, paths.is_empty()) {
        return Err(best(film, o).map_or_else(|| format!("nothing called {o} is ever on screen. There is: {}", known(film)), |t| format!("{o} is not in the picture from {a:.2} to {b:.2} s. It is seen best at {t:.1} s")));
    }
    let (w, h) = (film.w as f64, film.h as f64);
    let view = match on.and_then(|_| paths.iter().flat_map(|k| k.at.iter().map(|p| p.2)).filter(|r| area(*r) > 1.0).reduce(|a, b| a.union(b))) {
        Some(r) => {
            let r = r.inflate((r.width() * 0.1).max(30.0), (r.height() * 0.1).max(30.0));
            let (wide, high) = (r.width().max(w * 0.2).max(r.height() * 0.5), r.height().max(h * 0.2).max(r.width() * 0.5));
            let (wide, high) = (wide.min(w), high.min(h));
            let (x, y) = ((r.center().x - wide / 2.0).clamp(0.0, w - wide), (r.center().y - high / 2.0).clamp(0.0, h - high));
            Rect::new(x.floor(), y.floor(), (x + wide).ceil().min(w), (y + high).ceil().min(h))
        }
        None => Rect::new(0.0, 0.0, w, h),
    };
    let shape = view.height() / view.width();
    let tall = shape > 1.15;
    let wide = if tall { 186.0 } else { 370.0 };
    let high = (wide * shape).round();
    let grid = (2.0 * (high + 30.0) + 8.0).round();
    let (px, py, pw) = if tall { (8.0 + 4.0 * (wide + 8.0), 8.0, ((grid - 16.0) / shape).min(1520.0 - 16.0 - 4.0 * (wide + 8.0))) } else { (8.0, grid, 1000.0f64.min(760.0 / shape)) };
    let ph = (pw * shape).round();
    let total = if tall { grid.max(ph + 16.0) } else { grid + ph + 8.0 };
    let full = if tall { px + pw + 8.0 } else { 1520.0 };
    let mut page = RgbaImage::from_pixel(full.ceil() as u32, total.ceil() as u32, image::Rgba([44, 46, 50, 255]));
    let mut canvas = Canvas::new(film);
    let cut = |p: &RgbaImage| imageops::crop_imm(p, view.x0 as u32, view.y0 as u32, view.width() as u32, view.height() as u32).to_image();
    let mut body = String::new();
    let mut times = vec![];
    for i in 0..8 {
        let at = ((a + (b - a) * i as f64 / 7.0) / step).round() * step;
        times.push(at);
        let p = cut(&picture(film, &mut canvas, at)?);
        let (x, y) = (8.0 + (i % 4) as f64 * (wide + 8.0), 8.0 + (i / 4) as f64 * (high + 30.0));
        imageops::replace(&mut page, &imageops::resize(&p, wide as u32, high as u32, imageops::FilterType::Triangle), x as i64, y as i64);
        body += &label(x, y + high + 3.0, wide, 16.0, "", &format!("{at:.2} s"));
    }
    let p = cut(&picture(film, &mut canvas, (a + b) / 2.0)?);
    let mut p = imageops::resize(&p, pw.round() as u32, ph as u32, imageops::FilterType::Triangle);
    p.pixels_mut().for_each(|p| (0..3).for_each(|c| p.0[c] = (p.0[c] as u32 * 6 / 10 + 20) as u8));
    imageops::replace(&mut page, &p, px as i64, py as i64);
    let k = pw / view.width();
    let spot = |p: Point| ((p.x - view.x0) * k, (p.y - view.y0) * k);
    let mut art = format!("<svg viewBox=\"0 0 {pw:.0} {ph:.0}\" style=\"left: {px:.0}px; top: {py:.0}px; width: {pw:.0}px; height: {ph:.0}px\">");
    let mut tags = String::new();
    let mut taken: Vec<Rect> = vec![];
    for (i, k) in paths.iter().enumerate() {
        let color = ["#ffd400", "#29e0ff", "#ff5ce1", "#7dff4a", "#ffffff"][i % 5];
        let line = k.at.iter().map(|p| spot(p.1)).map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect::<Vec<_>>().join(" ");
        art += &format!("<polyline points=\"{line}\" fill=\"none\" stroke=\"#101216\" stroke-width=\"5\"/><polyline points=\"{line}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\"/>");
        for (j, q) in k.at.iter().enumerate() {
            let c = spot(q.1);
            let r = if j == 0 || j + 1 == k.at.len() { 8.0 } else { 3.5 };
            art += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{r}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>", c.0, c.1, if j == 0 { "#101216" } else { color }, if j == 0 { color } else { "#101216" }, if j == 0 { 3 } else { 1 });
        }
        let end = spot(k.at[k.at.len() - 1].1);
        let long = short(&k.name, 26).chars().count() as f64 * 9.2 + 14.0;
        let mut r = Rect::new(0.0, 0.0, long, 24.0) + Vec2::new((end.0 + 12.0).clamp(2.0, (pw - long - 2.0).max(2.0)), (end.1 - 12.0).clamp(2.0, ph - 28.0));
        while taken.iter().any(|t| both(*t, r) > 0.0) && r.y1 < ph - 28.0 {
            r = r + Vec2::new(0.0, 26.0);
        }
        taken.push(r);
        tags += &format!("<p style=\"left: {:.0}px; top: {:.0}px; width: {long:.0}px; font-size: 16px; line-height: 1.25; font-weight: 600; background: #101216; color: {color}; padding: 2px 6px; white-space: nowrap\">{}</p>", px + r.x0, py + r.y0, safe(&short(&k.name, 26)));
    }
    overlay(&mut page, &(body + &art + "</svg>" + &tags))?;
    let cam = match (eye(film, a), eye(film, b)) {
        (Some(p), Some(q)) => {
            let far = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>().sqrt();
            let turn = (0..3).map(|i| p[i + 3] * q[i + 3]).sum::<f32>().clamp(-1.0, 1.0).acos().to_degrees();
            if far < 0.01 && turn < 0.1 { "The camera stands still.\n".into() } else { format!("The camera moves too ({far:.2} units, {turn:.0}°), so a thing that stands still in the world moves in the picture.\n") }
        }
        _ => String::new(),
    };
    let list = if paths.is_empty() { "nothing with a name or words moves here\n".into() } else { paths.iter().map(|k| told(film, k) + "\n").collect::<String>() };
    Ok((page, format!("{list}{cam}Pictures at {} s. In the large one a dot is one frame, wide gaps are fast; the ring is where it starts.\n", times.iter().map(|t| format!("{t:.2}")).collect::<Vec<_>>().join(" "))))
}
