use crate::{draw::{self, Canvas}, film::{Film, Kind, Problem}, past::{self, Log}, render, retell, same::{self, Sort, Story, Track, area, meet}, tree::{self, bare}, vector::Alive};
use image::{RgbaImage, imageops};
use rayon::prelude::*;
use std::path::Path;
use vello_cpu::kurbo::Rect;

pub struct Doubt {
    pub t: f64,
    pub who: String,
    pub ask: String,
    pub r: Rect,
    more: Vec<f64>,
    kind: &'static str,
    sign: String,
    weight: f64,
}

fn picture(film: &Film, canvas: &mut Canvas, t: f64) -> Vec<u8> {
    render::over_grey(canvas.average(film, t.clamp(0.0, film.dur - 0.01), 1, 0.0))
}

fn letters(film: &Film, canvas: &mut Canvas, t: f64, r: Rect) -> f64 {
    let s = draw::shot(film, t);
    let with = canvas.draw(&s.ops, true).to_vec();
    let bare = canvas.draw(&s.ops, false);
    let (w, h) = (film.w as usize, film.h as usize);
    let (x0, x1, y0, y1) = (r.x0.max(0.0) as usize, (r.x1.max(0.0) as usize).min(w), r.y0.max(0.0) as usize, (r.y1.max(0.0) as usize).min(h));
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).map(|o| (0..3).map(|k| (with[o + k] as f64 - bare[o + k] as f64).abs()).sum::<f64>()).sum()
}

fn told(list: &[Problem], w: &Track) -> bool {
    list.iter().any(|p| p.code == "covered" && (p.text.contains(&w.who) || p.text.contains(&said(w))))
}

fn crossings(s: &Story, list: &[Problem], out: &mut Vec<Doubt>) {
    let mut found: Vec<(f64, usize, usize, usize, usize, Rect)> = vec![];
    for (i, w) in s.tracks.iter().enumerate().filter(|(_, w)| w.sort == Sort::Words && !w.calm && !told(list, w) && w.words.chars().filter(|c| c.is_alphabetic()).count() > 1) {
        let from = w.from();
        for (j, d) in s.tracks.iter().enumerate().filter(|(_, d)| matches!(d.sort, Sort::Drawn | Sort::Box | Sort::Picture) && !w.up.contains(&bare(&d.who).to_string())) {
            let mut best: Option<(f64, usize, Rect)> = None;
            let (mut clean, mut far) = (None, 0.0);
            for p in &w.spots {
                let over = d.spots.get(p.f.wrapping_sub(d.from())).filter(|q| q.f == p.f).or_else(|| d.spots.iter().find(|q| q.f == p.f));
                let hit = over.filter(|q| q.order > p.order && q.o > 0.1 && area(q.r) < s.film.w as f64 * s.film.h as f64 * 0.7).map_or(0.0, |q| meet(q.r, p.r) / area(p.r).max(1.0));
                if hit < 0.01 && p.o > far && p.f > from + 3 {
                    (clean, far) = (Some(p.f), p.o);
                }
                if hit > 0.06 && p.o > 0.5 && best.is_none_or(|b| hit > b.0) {
                    best = Some((hit, p.f, p.r));
                }
            }
            if let (Some((hit, f, r)), Some(c)) = (best, clean) {
                found.push((hit, i, j, f, c, r));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(4);
    let real: Vec<Doubt> = found.par_iter().filter_map(|(_, i, j, f, c, r)| {
        let mut canvas = Canvas::new(s.film);
        let (w, d) = (&s.tracks[*i], &s.tracks[*j]);
        let calm = w.spots.iter().find(|p| p.f == *c)?;
        let (full, now) = (letters(s.film, &mut canvas, s.time(*c), calm.r) / area(calm.r).max(1.0), letters(s.film, &mut canvas, s.time(*f), *r) / area(*r).max(1.0));
        let lost = 1.0 - now / full.max(1e-6);
        (0.04..0.6).contains(&lost).then(|| Doubt { t: s.time(*f), who: w.who.clone(), ask: format!("{} lies over {} and takes {:.0}% of its letters away: can each one be read?", tree::short(&d.who, 30), said(w), lost * 100.0), r: *r, more: vec![], kind: "over", sign: format!("{} {:.2}", d.who, lost), weight: 0.85 + lost })
    }).collect();
    out.extend(real);
}

fn said(w: &Track) -> String {
    format!("\"{}\"", tree::short(&w.words, 30))
}

fn letters_on_pictures(s: &Story, list: &[Problem], out: &mut Vec<Doubt>) {
    let short = s.side();
    let under = |p: &same::Spot| s.tracks.iter().any(|d| {
        let near = |q: &same::Spot| q.f == p.f && meet(q.r, p.r) > area(p.r) * 0.01;
        match d.sort {
            Sort::Solid => d.spots.iter().any(near),
            Sort::Drawn | Sort::Picture => d.spots.iter().any(|q| q.order < p.order && near(q)),
            _ => false,
        }
    });
    let some: Vec<(&Track, &same::Spot)> = s.tracks.iter().filter(|w| w.sort == Sort::Words && !w.calm && !w.who.starts_with('"') && !told(list, w) && !list.iter().any(|p| p.code.contains("contrast") && (p.text.contains(&w.who) || p.text.contains(&said(w))))).flat_map(|w| (1..6).filter_map(move |k| w.spots.get(w.spots.len() * k / 6)).filter(|p| p.o > 0.9 && under(p)).map(move |p| (w, p))).take(40).collect();
    let mut real: Vec<(usize, Doubt)> = some.par_iter().filter_map(|(w, p)| {
        let t = s.time(p.f);
        let read = same::contrast(s.film, &mut Canvas::new(s.film), t, w.scene, w.node)?;
        let need = if p.size > short * 0.05 { 3.0 } else { 4.5 };
        let c = read.weak.center();
        let where_ = format!("x {:.0} y {:.0}", c.x, c.y);
        let ask = if read.lost > 0.12 && read.mean >= need {
            format!("something in the colour of the letters lies behind {} at {where_}: can the letter there be read?", said(w))
        } else if read.low < need * 0.8 && read.mean >= need {
            format!("{} has contrast {:.1} on the whole but {:.1} at {where_}: can the letter there be read?", said(w), read.mean, read.low)
        } else {
            return None;
        };
        Some((w.node, Doubt { t, who: w.who.clone(), ask, r: p.r, more: vec![], kind: "weak", sign: format!("{:.0} {:.0}", read.low * 2.0, read.lost * 10.0), weight: 0.75 + read.lost.min(0.5) + (need - read.low).max(0.0) / need * 0.3 }))
    }).collect();
    real.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight));
    let mut seen = vec![];
    out.extend(real.into_iter().filter(|r| if seen.contains(&r.0) { false } else { seen.push(r.0); true }).map(|r| r.1));
}

fn shapes(s: &Story, src: &str, text: &str, log: &Log, file: &Path, out: &mut Vec<Doubt>) {
    let low = text.to_lowercase();
    let list: Vec<retell::Thing> = retell::things(s, src).into_iter().filter(|d| d.meant.is_some() && !retell::told(log, d)).collect();
    let worth = |d: &retell::Thing| 0.5 + d.share.min(0.4) + d.long / s.film.dur * 0.2 + if d.meant.iter().any(|m| m.split(' ').any(|w| low.contains(w))) { 0.15 } else { 0.0 };
    let Some(top) = list.iter().max_by(|a, b| worth(a).total_cmp(&worth(b))) else { return };
    let names: Vec<String> = list.iter().take(4).map(|d| if d.who.trim_start_matches('#') == d.meant.as_deref().unwrap_or("") { d.who.clone() } else { format!("{} ({})", d.who, d.meant.as_deref().unwrap_or("")) }).collect();
    let many = names.len() > 1;
    let ask = format!("{}, drawn by hand: would someone who knows nothing of the film name {}? You can't tell, a fresh copy of you can: `postyframes retell {}`", names.join(", "), if many { "them so" } else { "it so" }, file.display());
    out.push(Doubt { t: top.t, who: top.who.clone(), ask, r: top.r, more: vec![], kind: "shape", sign: list.iter().map(|d| d.sign.as_str()).collect::<Vec<_>>().join(" "), weight: worth(top) });
}

fn full(p: &vello_cpu::kurbo::BezPath) -> f64 {
    let mut all: Vec<vello_cpu::kurbo::Point> = vec![];
    vello_cpu::kurbo::flatten(p.iter(), 0.5, |e| if let vello_cpu::kurbo::PathEl::MoveTo(q) | vello_cpu::kurbo::PathEl::LineTo(q) = e { all.push(q) });
    if all.len() < 3 {
        return 1.0;
    }
    let size = |v: &[vello_cpu::kurbo::Point]| (0..v.len()).map(|i| v[i].to_vec2().cross(v[(i + 1) % v.len()].to_vec2())).sum::<f64>().abs() / 2.0;
    let own = size(&all);
    all.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |v: &mut dyn Iterator<Item = vello_cpu::kurbo::Point>| v.fold(vec![], |mut h: Vec<vello_cpu::kurbo::Point>, q| {
        while h.len() > 1 && (h[h.len() - 1] - h[h.len() - 2]).cross(q - h[h.len() - 1]) <= 0.0 {
            h.pop();
        }
        h.push(q);
        h
    });
    let mut hull = half(&mut all.iter().copied());
    hull.pop();
    hull.extend(half(&mut all.iter().rev().copied()));
    own / size(&hull).max(1e-6)
}

fn morphs(s: &Story, out: &mut Vec<Doubt>) {
    for (k, scene) in s.film.scenes.iter().enumerate() {
        for (i, n) in scene.nodes.iter().enumerate() {
            let Kind::Drawing(d) = &n.kind else { continue };
            for (j, p) in d.pieces.iter().enumerate() {
                let Some(Alive::Morph { shapes, start, each, hold }) = p.live.as_deref() else { continue };
                if shapes.iter().take(2).all(|s| full(s) > 0.85) {
                    continue;
                }
                let t = scene.start + start + hold + each * 0.5;
                if t >= s.film.end() || start + hold + each > scene.dur + 0.1 {
                    continue;
                }
                draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
                let shot = draw::shot(s.film, t);
                draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
                let Some(r) = shot.facts.iter().find(|f| (f.scene, f.node) == (k, i)).and_then(|f| f.parts.iter().find(|x| x.0 == j && x.2 > 0.3)).map(|x| x.1) else { continue };
                let share = area(r) / (s.film.w as f64 * s.film.h as f64);
                if share > 0.01 {
                    let who = d.ids.iter().find(|x| x.1 == j).map_or_else(|| format!("a shape in {} at x {:.0} y {:.0}", n.label, r.center().x, r.center().y), |x| x.0.clone());
                    out.push(Doubt { t, ask: format!("{who} is halfway from one shape to the next: is it a clean shape, or does it cross itself?"), who, r, more: vec![], kind: "morph", sign: film_hash(&p.path), weight: 0.55 + share.min(0.3) });
                }
            }
        }
    }
}

fn film_hash(p: &vello_cpu::kurbo::BezPath) -> String {
    format!("{:x}", crate::film::hash(p.to_svg().as_bytes()))
}

fn prints(s: &Story, out: &mut Vec<Doubt>) {
    let frame = Rect::new(0.0, 0.0, s.film.w as f64, s.film.h as f64);
    for (i, t) in s.tree.tags.iter().enumerate().filter(|(_, t)| t.name == "skin") {
        let Some(id) = s.tree.above(i).iter().find_map(|k| s.tree.tags[*k].get("id").filter(|_| matches!(s.tree.tags[*k].name.as_str(), "mesh" | "group"))) else { continue };
        let Some(d) = s.tracks.iter().find(|d| d.sort == Sort::Solid && d.who == format!("#{id}")) else { continue };
        let words = t.said.clone();
        if words.chars().filter(|c| c.is_alphabetic()).count() < 2 {
            continue;
        }
        let Some(best) = d.spots.iter().max_by(|a, b| meet(a.r, frame).total_cmp(&meet(b.r, frame))) else { continue };
        let share = meet(best.r, frame) / area(frame);
        if share > 0.02 {
            out.push(Doubt { t: s.time(best.f), who: d.who.clone(), ask: format!("\"{}\" is printed on {}: does it face the camera, whole and not stretched?", tree::short(&words, 30), d.who), r: best.r, more: vec![], kind: "print", sign: words, weight: 0.75 + share.min(0.3) });
        }
    }
}

fn photos(s: &Story, out: &mut Vec<Doubt>) {
    for d in s.tracks.iter().filter(|d| d.sort == Sort::Picture && !d.calm) {
        let n = &s.film.scenes[d.scene].nodes[d.node];
        let Kind::Image(p, _) = &n.kind else { continue };
        if !n.style.cover || n.style.stretch {
            continue;
        }
        let (own, now) = (p.width() as f64 / p.height() as f64, n.rect.width() / n.rect.height().max(1.0));
        let kept = (own / now).min(now / own);
        if let Some(b) = d.best().filter(|_| kept < 0.8) {
            out.push(Doubt { t: s.time(b.f), who: d.who.clone(), ask: format!("{} shows only {:.0}% of its picture: is the part that matters in it? object-position: left, right or 30% 50% chooses the part", d.who, kept * 100.0), r: b.r, more: vec![], kind: "photo", sign: format!("{} {kept:.2}", d.made), weight: 0.7 + (1.0 - kept) * 0.4 });
        }
    }
}

fn mood(s: &Story, text: &str, out: &mut Vec<Doubt>) {
    let line = text.lines().find(|l| l.to_lowercase().contains("mood:")).unwrap_or("");
    let said = line.split_once(':').map_or("", |x| x.1).trim_matches(['*', ' ', '.']);
    let has = |list: &[&str]| said.to_lowercase().split(|c: char| !c.is_alphabetic()).find(|w| list.contains(w)).map(str::to_string);
    let (bright, dark) = (has(&["bright", "fresh", "sunny", "cheerful", "joyful", "airy", "light", "playful", "clean"]), has(&["dark", "moody", "night", "mysterious", "dramatic"]));
    if bright.is_some() == dark.is_some() {
        return;
    }
    let times: Vec<f64> = (0..5).map(|i| s.film.end() * (i as f64 + 0.5) / 5.0).collect();
    let light: Vec<f64> = times.par_iter().map(|t| {
        let px = picture(s.film, &mut Canvas::new(s.film), *t);
        let n = px.len() / 4 / 16;
        px.chunks_exact(64).map(|p| p[0] as f64 * 0.299 + p[1] as f64 * 0.587 + p[2] as f64 * 0.114).sum::<f64>() / n.max(1) as f64 / 2.55
    }).collect();
    let mean = light.iter().sum::<f64>() / 5.0;
    let far = if bright.is_some() { 40.0 - mean } else { mean - 60.0 };
    if far < 0.0 {
        return;
    }
    let i = (0..5).max_by(|a, b| if bright.is_some() { light[*b].total_cmp(&light[*a]) } else { light[*a].total_cmp(&light[*b]) }).unwrap_or(0);
    let word = bright.or(dark).unwrap_or_default();
    out.push(Doubt { t: times[i], who: "the frame".into(), ask: format!("the brief asks for a {word} mood, and the whole frame is at {:.0}% brightness here ({mean:.0}% on average): is that the mood?", light[i]), r: Rect::new(0.0, 0.0, s.film.w as f64, s.film.h as f64), more: vec![], kind: "mood", sign: format!("{:.0}", mean / 5.0), weight: 0.8 + far / 100.0 });
}

pub type Body = (usize, usize, Option<usize>);

fn sizes(d: &crate::vector::Drawing) -> Vec<usize> {
    let mut out = vec![0; d.groups.len()];
    for p in d.walk() {
        p.groups.iter().enumerate().filter(|(i, g)| !p.groups[..*i].contains(g)).for_each(|(_, g)| out[*g] += 1);
    }
    out
}

pub fn bodies(film: &Film, facts: &[draw::Fact]) -> Vec<(Body, Rect)> {
    let whole = film.w as f64 * film.h as f64;
    let mut out: Vec<(Body, Rect)> = vec![];
    for f in facts.iter().filter(|f| f.opacity > 0.6 && f.node != 0 && f.flat.is_none()) {
        let n = &film.scenes[f.scene].nodes[f.node];
        if n.quiet {
            continue;
        }
        let Kind::Drawing(d) = &n.kind else {
            if matches!(n.kind, Kind::Box | Kind::Image(..)) && f.solid && !n.style.fills.is_empty() || matches!(n.kind, Kind::Image(..)) || matches!(&n.kind, Kind::Clip(c) if c.spots.is_none()) {
                out.push(((f.scene, f.node, None), f.rect));
            }
            continue;
        };
        let many = sizes(d);
        let mut all: std::collections::BTreeMap<usize, Rect> = Default::default();
        for p in f.parts.iter().filter(|p| p.2 > 0.6) {
            let x = &d.pieces[p.0];
            if x.word.is_some() || x.groups.iter().any(|g| d.groups[*g].clip.is_some()) || area(p.1) > whole * 0.5 {
                continue;
            }
            let id = x.groups.iter().copied().find(|g| many[*g] * 10 < d.pieces.len() * 6).map_or(p.0, |g| d.pieces.len() + g);
            all.entry(id).and_modify(|r| *r = r.union(p.1)).or_insert(p.1);
        }
        out.extend(all.into_iter().map(|(i, r)| ((f.scene, f.node, Some(i)), r)));
    }
    out
}

fn named(film: &Film, (k, n, i): Body) -> String {
    let node = &film.scenes[k].nodes[n];
    let (Kind::Drawing(d), Some(i)) = (&node.kind, i) else { return node.label.clone() };
    let own: Vec<usize> = if i < d.pieces.len() { vec![i] } else { (0..d.pieces.len()).filter(|p| d.pieces[*p].groups.contains(&(i - d.pieces.len()))).collect() };
    let Some(first) = own.first() else { return node.label.clone() };
    let fits = |r: &std::ops::Range<usize>| own.iter().all(|p| r.contains(p)) && r.len() * 10 < d.pieces.len() * 6;
    if let Some(x) = d.named.iter().filter(|x| fits(&x.1)).min_by_key(|x| x.1.len()) {
        return x.0.clone();
    }
    let ink = own.iter().find_map(|p| match (d.pieces[*p].fill, d.pieces[*p].stroke) {
        (crate::vector::Ink::Own(c), _) | (_, crate::vector::Ink::Own(c)) => Some(same::hex(c)),
        _ => None,
    });
    format!("the {}{} in {}", ink.map_or(String::new(), |c| c + " "), if own.len() > 1 { format!("drawing of {} shapes, the {}. shape on,", own.len(), first + 1) } else { "shape".into() }, node.label)
}

struct Edge {
    body: Body,
    at: f64,
    to: f64,
    t: f64,
    long: f64,
    share: f64,
    sides: Vec<&'static str>,
    r: Rect,
}

fn edges(s: &Story) -> Vec<Edge> {
    let film = s.film;
    let (w, h, side) = (film.w as f64, film.h as f64, film.w.min(film.h) as f64);
    let frame = Rect::new(0.0, 0.0, w, h);
    let mut by: std::collections::BTreeMap<Body, Vec<(usize, Rect)>> = Default::default();
    for (k, list) in s.bodies.iter().enumerate() {
        list.iter().for_each(|&(b, r)| by.entry(b).or_default().push((k, r)));
    }
    let mut list = vec![];
    for (body, spots) in by {
        let past = |r: &Rect| 1.0 - meet(*r, frame) / area(*r).max(1.0);
        let still = |i: usize| spots.get(i + 1).or(spots.get(i.wrapping_sub(1))).is_some_and(|b| (b.1.center() - spots[i].1.center()).hypot() < side * 0.02 && (b.1.width() - spots[i].1.width()).abs() < side * 0.03);
        let cut: Vec<usize> = (0..spots.len()).filter(|i| {
            let r = &spots[*i].1;
            let across = r.x0 < 0.0 && r.x1 > w || r.y0 < 0.0 && r.y1 > h;
            still(*i) && !across && area(*r) > side * side * 0.012 && (0.03..0.45).contains(&past(r))
        }).collect();
        let long = cut.len() as f64 * s.pause;
        let Some(mid) = cut.get(cut.len() / 2).copied() else { continue };
        let r = spots[mid].1;
        if long < 0.8 || area(r) <= w * h * 0.02 {
            continue;
        }
        let (wide, high) = (r.width().max(1.0), r.height().max(1.0));
        let mut sides = vec![(-r.x0 / wide, "left"), ((r.x1 - w) / wide, "right"), (-r.y0 / high, "top"), ((r.y1 - h) / high, "bottom")];
        sides.sort_by(|a, b| b.0.total_cmp(&a.0));
        let sides = sides.iter().enumerate().filter(|(i, x)| *i == 0 || x.0 > 0.03).map(|(_, x)| x.1).collect();
        let time = |i: usize| spots[i].0 as f64 * s.pause;
        list.push(Edge { body, at: time(cut[0]), to: time(cut[cut.len() - 1]), t: time(mid), long, share: past(&r), sides, r });
    }
    list
}

fn both(sides: &[&str]) -> String {
    format!("{} edge{}", sides.join(" and "), if sides.len() == 1 { "" } else { "s" })
}

fn cuts(s: &Story, out: &mut Vec<Doubt>) -> Vec<Doubt> {
    let film = s.film;
    let ask = |e: &Edge| {
        let who = named(film, e.body);
        let picture = matches!(film.scenes[e.body.0].nodes[e.body.1].kind, Kind::Image(..) | Kind::Clip(_));
        let words = if picture { " If there are words at that edge, they are cut" } else { "" };
        let ask = format!("{who} rests with {:.0}% of it past the {} ({:.1}\u{2013}{:.1} s): is it meant to be cut?{words}", e.share * 100.0, both(&e.sides), e.at, e.to);
        Doubt { t: e.t, who, ask, r: e.r, more: vec![], kind: "cut", sign: format!("{} {:.0}", e.sides.join(" "), e.share * 20.0), weight: 0.62 }
    };
    let (drawn, mut whole): (Vec<Edge>, Vec<Edge>) = edges(s).into_iter().partition(|e| e.body.2.is_some());
    out.extend(drawn.iter().max_by(|a, b| (a.long * a.share).total_cmp(&(b.long * b.share))).map(ask));
    whole.retain(|e| e.sides.iter().any(|x| ["left", "right"].contains(x)));
    let have: Vec<(usize, usize)> = whole.iter().map(|e| (e.body.0, e.body.1)).collect();
    whole.retain(|e| !film.scenes[e.body.0].nodes[e.body.1].parents.iter().any(|p| have.contains(&(e.body.0, *p))));
    if whole.len() <= 3 {
        return whole.iter().map(ask).collect();
    }
    whole.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut names: Vec<String> = vec![];
    for e in &whole {
        let one = format!("{} ({:.1}\u{2013}{:.1} s)", named(film, e.body), e.at, e.to);
        if !names.contains(&one) {
            names.push(one);
        }
    }
    let more = names.len().saturating_sub(6);
    names.truncate(6);
    let rest = if more > 0 { format!(" and {more} more") } else { String::new() };
    let top = whole.iter().max_by(|a, b| (a.long * a.share).total_cmp(&(b.long * b.share))).unwrap();
    vec![Doubt { t: top.t, who: "the edges".into(), ask: format!("{} things rest cut by an edge of the film: {}{rest}. Are they meant to be cut?", whole.len(), names.join(", ")), r: top.r, more: vec![], kind: "cut", sign: format!("{} {}", whole.len(), names.join(" ")), weight: 0.62 }]
}

const TURNS: &str = " turns becomes become transforms splits folds unfolds unfold twirl twirls bends curls breaks opens flips morphs melts gathers gather builds build cracks flattens wraps peels pours closes assembles shape ";

fn beats(s: &Story, text: &str, out: &mut Vec<Doubt>) {
    let Some(line) = text.lines().find(|l| l.to_lowercase().contains("what is seen")).and_then(|l| l.split_once(":**").or(l.split_once(':'))) else { return };
    for (k, said) in line.1.split_inclusive(". ").map(str::trim).enumerate() {
        let turns = said.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 3 && TURNS.contains(&format!(" {w} "))).count();
        let Some(words) = said.split('"').nth(1).map(|w| w.to_lowercase()).filter(|w| w.len() > 2 && turns > 0) else { continue };
        let Some(w) = s.tracks.iter().find(|w| w.sort == Sort::Words && w.words.to_lowercase().contains(&words)) else { continue };
        let t = s.time(w.from());
        let ask = format!("around {t:.1} s the brief wants \"{}\" Do these three moments show it?", tree::short(said, 150));
        let more = [-0.7, 0.2, 1.1].map(|d| (t + d).clamp(0.0, s.film.end() - 0.05)).to_vec();
        out.push(Doubt { t, who: format!("beat {k}"), ask, r: Rect::new(0.0, 0.0, s.film.w as f64, s.film.h as f64), more, kind: "beat", sign: said.into(), weight: 0.46 + turns.min(3) as f64 * 0.06 });
    }
}

fn key(d: &Doubt) -> String {
    if d.kind == "cut" {
        return format!("cut {} {:.0}", d.who, d.t * 2.0);
    }
    format!("{} {}", d.kind, bare(&d.who))
}

fn sign(film: &Film, d: &Doubt) -> String {
    let k = |v: f64| (v / film.w.min(film.h) as f64 * 20.0).round();
    format!("{} {} {} {} {} {:.0}", d.sign, k(d.r.x0), k(d.r.y0), k(d.r.x1), k(d.r.y1), d.t * 2.0)
}

pub fn ask(film: &Film, file: &Path, list: &[Problem], open: bool) -> Vec<Doubt> {
    let Ok(text) = past::text(file) else { return vec![] };
    let src = past::whole(file, &text);
    let log = Log::open(file);
    let s = Story::new(film, &src, same::pace(film.dur, film.dur));
    let brief = past::brief(film, file).0;
    let mut out = vec![];
    crossings(&s, list, &mut out);
    letters_on_pictures(&s, list, &mut out);
    shapes(&s, &src, &brief, &log, file, &mut out);
    morphs(&s, &mut out);
    prints(&s, &mut out);
    photos(&s, &mut out);
    let mut cut = cuts(&s, &mut out);
    mood(&s, &brief, &mut out);
    if !open || log.answered.keys().filter(|k| k.starts_with("beat")).count() < 2 {
        beats(&s, &brief, &mut out);
    }
    if open {
        let new = |d: &Doubt| log.answered.get(&key(d)) != Some(&sign(film, d));
        out.retain(new);
        cut.retain(new);
    }
    let mut best = cut;
    while best.len() < 3 && !out.is_empty() {
        let worth = |d: &Doubt| d.weight - best.iter().map(|b| if b.kind == d.kind { 0.3 } else { 0.0 } + if bare(&b.who) == bare(&d.who) { 0.5 } else { 0.0 }).sum::<f64>();
        let Some(i) = (0..out.len()).max_by(|a, b| worth(&out[*a]).total_cmp(&worth(&out[*b]))).filter(|i| worth(&out[*i]) >= 0.45) else { break };
        best.push(out.swap_remove(i));
    }
    best.sort_by(|a, b| a.t.total_cmp(&b.t));
    best
}

pub fn lines(all: &[Doubt]) -> Vec<String> {
    all.iter().map(|d| format!("  {:.1} s  {}", d.t, d.ask)).collect()
}

pub fn show(film: &Film, file: &Path, all: &[Doubt], out: &str) -> Result<(), String> {
    let high = 620u32;
    let (w, h) = (film.w as f64, film.h as f64);
    let panels: Vec<RgbaImage> = all.par_iter().map(|d| {
        if !d.more.is_empty() {
            let tall = (high as f64 * if w > h { 0.5 } else { 0.8 }) as u32;
            let wide = (tall as f64 * w / h) as u32;
            let mut strip = RgbaImage::from_pixel((wide + 4) * d.more.len() as u32 - 4, tall, image::Rgba([44, 46, 50, 255]));
            for (i, t) in d.more.iter().enumerate() {
                let full = RgbaImage::from_raw(film.w as u32, film.h as u32, picture(film, &mut Canvas::new(film), *t)).ok_or("the picture could not be made")?;
                imageops::replace(&mut strip, &imageops::resize(&full, wide, tall, imageops::FilterType::CatmullRom), (i as u32 * (wide + 4)) as i64, 0);
            }
            return Ok(strip);
        }
        let full = RgbaImage::from_raw(film.w as u32, film.h as u32, picture(film, &mut Canvas::new(film), d.t)).ok_or("the picture could not be made")?;
        let least = w.min(h) * 0.42;
        let (wide, tall) = ((d.r.width() * 1.3).max(least).min(w), (d.r.height() * 1.3).max(least).min(h));
        let (wide, tall) = (wide.max(tall * 0.7).min(w), tall.max(wide * 0.6).min(h));
        let c = d.r.center();
        let (x, y) = ((c.x - wide / 2.0).clamp(0.0, w - wide), (c.y - tall / 2.0).clamp(0.0, h - tall));
        let cut = imageops::crop_imm(&full, x as u32, y as u32, wide as u32, tall as u32).to_image();
        let k = (high as f64 / tall).min(760.0 / wide);
        Ok(imageops::resize(&cut, (wide * k) as u32, (tall * k) as u32, imageops::FilterType::CatmullRom))
    }).collect::<Result<_, String>>()?;
    let mut page = RgbaImage::from_pixel(panels.iter().map(|p| p.width() + 10).sum::<u32>() + 10, panels.iter().map(|p| p.height()).max().unwrap_or(0) + 20, image::Rgba([44, 46, 50, 255]));
    let mut x = 10;
    for p in &panels {
        imageops::replace(&mut page, p, x, 10);
        x += p.width() as i64 + 10;
    }
    crate::film::free(out)?;
    image::DynamicImage::ImageRgba8(page).to_rgb8().save(out).map_err(|e| format!("can't write {out}: {e}"))?;
    past::looked(film, file, &all.iter().flat_map(|d| if d.more.is_empty() { vec![d.t] } else { d.more.clone() }).collect::<Vec<_>>(), false);
    let mut log = Log::open(file);
    log.answered.extend(all.iter().map(|d| (key(d), sign(film, d))));
    log.close(file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(n: usize) -> Film {
        let shapes: String = (0..n).map(|i| format!("<g id=\"g{i}\" style=\"opacity: 0.9\"><circle cx=\"{}\" cy=\"{}\" r=\"5\"/></g>", i * 37 % 1000, i * 61 % 1000)).collect();
        let film = format!("<film width=\"1000\" height=\"1000\" fps=\"10\"><scene duration=\"1s\"><svg viewBox=\"0 0 1000 1000\" style=\"position: absolute; inset: 0px\"><g id=\"all\" style=\"opacity: 0.9\">{shapes}</g></svg></scene></film>");
        crate::film::read(&film, std::path::Path::new("film.html")).unwrap_or_else(|m| panic!("{m}")).0
    }

    #[test]
    fn ten_times_the_shapes_are_ten_times_the_pieces_to_walk() {
        let walked = |n: usize| {
            let film = drawn(n);
            let mut facts = draw::shot(&film, 0.5).facts;
            for f in &mut facts {
                if matches!(film.scenes[f.scene].nodes[f.node].kind, Kind::Drawing(_)) {
                    f.parts = (0..n).map(|i| (i, Rect::new(0.0, 0.0, 9.0, 9.0), 1.0, 0.0)).collect();
                }
            }
            crate::vector::WALKED.set(0);
            assert_eq!(bodies(&film, &facts).iter().filter(|b| b.0.2.is_some()).count(), n);
            crate::vector::WALKED.get()
        };
        let (few, many) = (walked(300), walked(3000));
        assert!(many <= few * 12, "{few} pieces walked for 300 shapes, {many} for 3000");
    }

    #[test]
    fn a_group_is_as_large_as_the_pieces_that_name_it() {
        let film = drawn(40);
        let Some(Kind::Drawing(d)) = film.scenes[0].nodes.iter().map(|n| &n.kind).find(|k| matches!(k, Kind::Drawing(_))) else { panic!("no drawing") };
        let searched: Vec<usize> = (0..d.groups.len()).map(|g| d.pieces.iter().filter(|p| p.groups.contains(&g)).count()).collect();
        assert_eq!(sizes(d), searched);
        assert!(searched.contains(&40) && searched.contains(&1), "{searched:?}");
    }
}
