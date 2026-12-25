use crate::{
    draw::{Fact, shot},
    film::{Film, Kind, Problem},
    world::{Lend, keep::{Info, Said}},
};
use rayon::prelude::*;
use std::{path::Path, sync::Arc};
use vello_cpu::kurbo::Rect;

thread_local! {
    pub static QUICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub static BARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PASSED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static WAITING: std::cell::RefCell<Vec<(u64, Arc<Lend>, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn wait(tag: u64, world: Arc<Lend>, listens: bool) {
    WAITING.with_borrow_mut(|w| {
        w.push((tag, world, listens));
        if w.len() > 4000 {
            w.remove(0);
        }
    });
}

pub fn waits(tag: u64) -> bool {
    WAITING.with_borrow(|w| w.iter().any(|x| x.0 == tag))
}

pub fn finish(film: &mut Film, cache: &Path, raw: &str) {
    crate::world::keep::source(raw);
    let all: Vec<(usize, usize, u64)> = film.scenes.iter().enumerate().flat_map(|(i, s)| s.nodes.iter().enumerate().filter_map(move |(j, n)| if let Kind::Clip(c) = &n.kind { Some((i, j, c.tag)) } else { None })).collect();
    for (i, j, tag) in all {
        let Some((_, mut lent, listens)) = WAITING.with_borrow_mut(|p| p.iter().position(|x| x.0 == tag).map(|k| p.remove(k))) else { continue };
        let mut mark = tag;
        if listens {
            let said = words(film, (i, j), 1.0 / crate::world::keep::RATE, true).0;
            let mut text = format!("{tag}");
            said.iter().for_each(|s| text += &format!("|{:.2} {} {:.3} {:.3?}", s.t, s.who, s.size, s.boxes));
            mark = crate::film::hash(text.as_bytes());
            let Some(settled) = lent.settled(mark, said) else { continue };
            lent = settled;
        }
        let quick = lent.get().as_ref().as_ref().is_some_and(|w| !w.joins().is_empty());
        dress(film, (i, j), lent, mark, cache, quick);
    }
}

pub fn dress(film: &mut Film, (i, j): (usize, usize), lent: Arc<Lend>, mark: u64, cache: &Path, quick: bool) {
    let (w, h, fps) = (film.w as usize, film.h as usize, film.fps as f64);
    let Kind::Clip(c) = &mut film.scenes[i].nodes[j].kind else { return };
    let frames = c.frames;
    let held = lent.get();
    let Some(world) = held.as_ref() else { return };
    let (stage, walk) = (lent.clone(), lent.clone());
    let draw: Arc<crate::clip::Draw> = Arc::new(move |i| {
        let k = crate::clip::small(w, h);
        let (w, h) = ((w as f64 / k).round() as usize, (h as f64 / k).round() as usize);
        let held = stage.get();
        let own = stage.own.load(std::sync::atomic::Ordering::Relaxed);
        let Some(stage) = held.as_ref() else { return vec![] };
        crate::world::OWN.set(own);
        let made = if crate::clip::rough() { stage.sketch(crate::clip::moment(i) / fps, w, h) } else { stage.frame(crate::clip::moment(i) / fps, w, h) };
        crate::world::OWN.set(false);
        made
    });
    (c.tag, c.dir) = (mark, crate::world::folder(cache, mark));
    let quick = quick || QUICK.get() || crate::cause::draft();
    c.spots = Some(Arc::new(crate::clip::Spots {
        names: world.names(),
        at: if quick { vec![vec![[0.0; 4]; world.names().len()]; frames] } else { crate::alive::boxes_of(world, frames, fps, w, h) },
        eye: if quick { vec![[0.0; 7]; frames] } else { (0..frames).into_par_iter().map(|i| world.eye(i as f64 / fps)).collect() },
        lead: world.lead(),
        effort: if quick { vec![0.0; world.names().len()] } else { crate::alive::effort_of(world, frames as f64 / fps) },
        stir: if quick { 0.0 } else { world.stir(0.3, w, h) },
        draw,
        steps: Arc::new(move || walk.get().as_ref().as_ref().map_or_else(Default::default, |w| w.steps(frames, fps))),
        world: lent,
    }));
    c.spots.iter().for_each(|s| crate::clip::live(mark, w as u16, h as u16, &s.draw));
}

fn words(film: &Film, (i, j): (usize, usize), step: f64, all: bool) -> (Vec<Said>, Vec<usize>) {
    let s = &film.scenes[i];
    let n = (film.reads(s) / step).ceil() as usize;
    named((0..n).into_par_iter().map(|k| {
        let t = k as f64 * step;
        near(film, (i, j), t, &shot(film, (s.start + t).min(film.end() - 1e-3)).facts, all)
    }).collect())
}

fn near(film: &Film, (i, j): (usize, usize), t: f64, facts: &[Fact], all: bool) -> Vec<(usize, Said)> {
    let s = &film.scenes[i];
    let (w, h) = (film.w as f64, film.h as f64);
        let Some(stage) = facts.iter().find(|f| (f.scene, f.node) == (i, j)) else { return vec![] };
        let place = crate::style::seat(stage.rect, (w, h), &s.nodes[j].style).transform_rect_bbox(Rect::new(0.0, 0.0, w, h));
        if place.width() < 8.0 || (stage.opacity < 0.3 && !all) {
            return vec![];
        }
        facts.iter().filter(|f| f.scene == i && f.order > stage.order && f.opacity > if all { 0.3 } else { 0.5 }).filter_map(|f| {
            let node = &s.nodes[f.node];
            let Kind::Text(x) = &node.kind else { return None };
            if node.quiet || f.ink.is_empty() || f.buried.is_some() {
                return None;
            }
            let card = (f.solid && f.opacity > 0.9) || facts.iter().any(|p| p.scene == i && p.node != j && p.order > stage.order && p.order < f.order && p.solid && p.opacity > 0.9 && f.ink.iter().all(|r| { let c = r.intersect(p.rect); c.width().max(0.0) * c.height().max(0.0) > r.area() * 0.95 }));
            if card {
                return None;
            }
            let mut boxes: Vec<Rect> = f.ink.iter().map(|r| r.intersect(Rect::new(0.0, 0.0, w, h)).intersect(stage.rect)).filter(|r| r.width() > 1.0 && r.height() > 1.0).collect();
            if boxes.len() > 12 {
                boxes = vec![boxes.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)];
            }
            if boxes.is_empty() {
                return None;
            }
            let size = node.text(t - s.start).unwrap_or(x).glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale;
            let boxes = boxes.iter().map(|r| [((r.x0 - place.x0) / place.width()) as f32, ((r.y0 - place.y0) / place.height()) as f32, ((r.x1 - place.x0) / place.width()) as f32, ((r.y1 - place.y0) / place.height()) as f32]).collect();
            Some((f.node, Said { t, who: 0, size: (size / place.height()).max(0.005) as f32, boxes }))
        }).collect()
}

fn named(found: Vec<Vec<(usize, Said)>>) -> (Vec<Said>, Vec<usize>) {
    let mut who: Vec<usize> = vec![];
    let mut out = vec![];
    for (node, mut said) in found.into_iter().flatten() {
        said.who = who.iter().position(|n| *n == node).unwrap_or_else(|| { who.push(node); who.len() - 1 });
        out.push(said);
    }
    (out, who)
}

const PACE: f64 = 1.0 / 12.0;

pub struct Ear {
    at: (usize, usize),
    found: Vec<Vec<(usize, Said)>>,
}

pub fn ears(film: &Film) -> Vec<Ear> {
    let stage = |i: usize| film.scenes[i].nodes.iter().enumerate().filter(|(_, n)| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some())).map(move |(j, _)| Ear { at: (i, j), found: vec![] });
    (0..film.scenes.len()).flat_map(stage).collect()
}

pub type Heard = Vec<((usize, usize, usize), Vec<(usize, Said)>)>;

fn moment(film: &Film, i: usize, k: usize) -> f64 {
    (film.scenes[i].start + k as f64 * PACE).min(film.end() - 1e-3)
}

pub fn heard(film: &Film, t: f64, facts: &[Fact]) -> Heard {
    let mut out = vec![];
    for f in facts {
        let k = ((t - film.scenes[f.scene].start) / PACE).round().max(0.0) as usize;
        if matches!(&film.scenes[f.scene].nodes[f.node].kind, Kind::Clip(c) if c.spots.is_some()) && moment(film, f.scene, k).to_bits() == t.to_bits() {
            out.push(((f.scene, f.node, k), near(film, (f.scene, f.node), k as f64 * PACE, facts, false)));
        }
    }
    out
}

pub fn listen(film: &Film, ears: &mut [Ear], until: f64, mut known: std::collections::HashMap<(usize, usize, usize), Vec<(usize, Said)>>) {
    for ear in ears {
        let (i, j) = ear.at;
        let from = ear.found.len();
        let to = (from..(film.scenes[i].dur / PACE).ceil() as usize).take_while(|k| moment(film, i, *k) < until).last().map_or(from, |k| k + 1);
        let have: Vec<_> = (from..to).map(|k| known.remove(&(i, j, k))).collect();
        ear.found.par_extend(have.into_par_iter().enumerate().map(|(n, h)| h.unwrap_or_else(|| near(film, ear.at, (from + n) as f64 * PACE, &shot(film, moment(film, i, from + n)).facts, false))));
    }
}

pub fn passed() -> Vec<String> {
    PASSED.take()
}

pub struct Read {
    pub mean: f64,
    pub low: f64,
    pub lost: f64,
    pub weak: Rect,
}

pub fn contrast(film: &Film, canvas: &mut crate::draw::Canvas, t: f64, scene: usize, node: usize) -> Option<Read> {
    let s = shot(film, t);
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
        let (x, y) = (crate::check::luminance([0, 1, 2].map(|i| ink[i] * a + back[i] * (1.0 - a))), crate::check::luminance(back));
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

fn readable(film: &Film, (i, node): (usize, usize), at: &[(f64, f32)], left: f64) -> Option<f64> {
    let Kind::Text(x) = &film.scenes[i].nodes[node].kind else { return None };
    let count = x.words.split_whitespace().count() as f64;
    let need = if crate::lang::foreign(&film.lang, &x.words) { crate::lang::time(&film.lang, &x.words) } else { 0.3 + 0.25 * count }.max(0.8);
    if at.is_empty() || left + 0.05 < need {
        return None;
    }
    at.par_iter().map(|(t, size)| {
        let read = contrast(film, &mut crate::draw::Canvas::new(film), film.scenes[i].start + t, i, node)?;
        (read.low >= if *size > 0.05 { 3.0 } else { 4.5 } && read.lost <= 0.12).then_some(read.low)
    }).collect::<Option<Vec<f64>>>().map(|all| all.into_iter().fold(f64::MAX, f64::min))
}

pub fn problems(film: &Film, ears: Vec<Ear>) -> Vec<Problem> {
    let step = PACE;
    PASSED.take();
    let mut out: Vec<Problem> = vec![];
    for Ear { at: (i, j), found } in ears {
        let s = &film.scenes[i];
        {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &s.nodes[j].kind else { continue };
            let (said, who) = named(found);
            if said.is_empty() {
                continue;
            }
            let held = spots.world.get();
            let Some(world) = held.as_ref() else { continue };
            for part in world.unseen() {
                for line in film.falls.iter().filter(|f| f.0 == i).flat_map(|f| &f.1.lines).filter(|l| l.contains(&format!(" on {part}"))) {
                    let (who, at) = (line.split_whitespace().next().unwrap_or("a thing").trim_start_matches('#'), line.split(&part).next().and_then(|l| l.rsplit(" at ").next()).and_then(|l| l.split(' ').next()).unwrap_or(""));
                    let name = part.trim_start_matches("the ").trim_end_matches(" of the place");
                    let text = format!("#{who} hits {part} at {at} s, and nobody sees it: it is left out of the picture because it stands behind the words. Take it away for good with without=\"{name}\" on the <set>, or let #{who} land somewhere else");
                    out.push(Problem { error: false, code: "physics", text, place: s.id.clone(), time: None });
                }
            }
            let info: Vec<Info> = who.iter().map(|k| {
                let n = &s.nodes[*k];
                Info { label: n.label.clone(), place: [n.rect.x0, n.rect.y0, n.rect.width(), n.rect.height()], fit: matches!(&n.kind, Kind::Text(x) if x.fit), free: n.parents.len() <= 1 }
            }).collect();
            let faults: Vec<_> = world.faults(&said, step, &Default::default()).into_iter().filter(|f| world.shows(f, &said)).collect();
            let kept = std::cell::OnceCell::new();
            for f in &faults {
                let quick = f.secs < 0.5 && !f.veil && f.things.iter().all(|k| world.lands_later(*k, f.from));
                if quick {
                    let own = || said.iter().filter(|s| s.who == f.who);
                    let at: Vec<(f64, f32)> = own().filter(|s| s.t >= f.from - 1e-6 && s.t < f.to).map(|s| (s.t, s.size)).collect();
                    let left = (own().count() - at.len()) as f64 * step;
                    if let Some(low) = readable(film, (i, who[f.who]), &at, left) {
                        PASSED.with_borrow_mut(|p| p.push(format!("{} passes behind the words {} for {:.1} s at {:.1} s, on the way down. The words stay in front and readable (contrast {low:.1} at least)", f.named, info[f.who].label, f.secs, s.start + f.from)));
                        continue;
                    }
                }
                let offers = if BARE.get() { vec![] } else { world.offers(f, faults.len(), &said, step, &info, s.dur, (film.w as f64, film.h as f64), &kept) };
                let much = if f.letters >= 1.5 { format!("{:.0} letters", f.letters) } else if f.letters >= 0.75 { "a whole letter".to_string() } else { "part of a letter".to_string() };
                let fix = match offers.len() {
                    0 => "No single change that was tested frees them: change the shot, or show the words before or after this moment".to_string(),
                    1 => format!("Tested, frees the words: {}", offers[0]),
                    _ => format!("Tested, each frees the words: 1) {}. 2) {}", offers[0], offers[1]),
                };
                let text = format!("{} {} the words {} for {:.1} s, worst at {:.1} s ({much}). {fix}", f.named, match (f.veil, f.named.contains(" moving ")) { (true, _) => "drifts through", (_, true) => "run into", _ => "runs into" }, info[f.who].label, f.secs, s.start + f.at);
                out.push(Problem { error: false, code: "words-over-3d", text, place: s.id.clone(), time: Some((s.start + f.from, s.start + f.to)) });
            }
        }
    }
    out
}

pub fn quick<T>(make: impl FnOnce() -> T) -> T {
    let was = QUICK.replace(true);
    let out = make();
    QUICK.set(was);
    out
}

pub fn offered(p: &Problem) -> Vec<String> {
    if let Some((_, one)) = p.text.split_once("Tested, frees the words: ") {
        return vec![one.to_string()];
    }
    let Some((_, two)) = p.text.split_once("Tested, each frees the words: 1) ") else { return vec![] };
    two.split(". 2) ").map(str::to_string).collect()
}

fn trouble(src: &str, path: &Path, limit: f64) -> Option<Vec<(f64, f64, f64)>> {
    QUICK.set(true);
    let film = crate::film::read(src, path);
    QUICK.set(false);
    let film = film.ok()?.0;
    let mut out = vec![];
    let mut whole = 0.0;
    for (i, s) in film.scenes.iter().enumerate() {
        for (j, n) in s.nodes.iter().enumerate() {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            let said = words(&film, (i, j), 0.125, false).0;
            let held = spots.world.get();
            let Some(world) = held.as_ref() else { continue };
            let found = world.faults(&said, 0.125, &Default::default());
            let weigh = |f: &crate::world::keep::Fault| f.secs * (0.5 + f.letters as f64);
            let mut order: Vec<usize> = (0..found.len()).collect();
            order.sort_by(|a, b| weigh(&found[*b]).total_cmp(&weigh(&found[*a])));
            let mut seen = vec![false; found.len()];
            for k in order {
                seen[k] = world.shows(&found[k], &said);
                whole += if seen[k] { weigh(&found[k]) } else { 0.0 };
                if whole > limit {
                    return None;
                }
            }
            out.extend(found.iter().zip(seen).filter(|f| f.1).map(|(f, _)| (f.from, f.to, weigh(f))));
        }
    }
    Some(out)
}

fn with(line: &str, key: &str, value: &str) -> String {
    let mark = format!(" {key}=\"");
    let Some(a) = line.find(&mark).map(|i| i + mark.len()) else { return line.to_string() };
    let Some(b) = line[a..].find('"').map(|i| a + i) else { return line.to_string() };
    format!("{}{value}{}", &line[..a], &line[b..])
}

const TRIES: usize = 32;
const ENOUGH: f64 = 0.15;

pub fn mend(src: String, path: &Path) -> String {
    let sum = |t: &[(f64, f64, f64)]| t.iter().map(|f| f.2).sum::<f64>();
    let get = |line: &str, key: &str| crate::things::value(line, key).map(str::to_string);
    let (mut best, Some(mut left)) = (src.clone(), if src.contains("<shot") { trouble(&src, path, f64::MAX) } else { None }) else { return src };
    let mut spent = 0;
    for _ in 0..3 {
        let Some(worst) = left.iter().max_by(|a, b| a.2.total_cmp(&b.2)).copied() else { break };
        let lines: Vec<String> = best.lines().map(str::to_string).collect();
        let shots: Vec<(usize, f64)> = lines.iter().enumerate().filter(|(_, l)| l.trim_start().starts_with("<shot")).map(|(i, l)| (i, get(l, "at").and_then(|v| v.trim_end_matches('s').parse().ok()).unwrap_or(0.0))).collect();
        let mut all: Vec<String> = vec![];
        shots.iter().filter_map(|s| get(&lines[s.0], "on")).flat_map(|v| v.split_whitespace().map(str::to_string).collect::<Vec<_>>()).for_each(|id| if !all.contains(&id) { all.push(id) });
        let mut tries: Vec<(usize, usize, String)> = vec![];
        for (k, (i, _)) in shots.iter().enumerate().filter(|(k, s)| s.1 < worst.1 && shots.get(k + 1).is_none_or(|n| n.1 + 1.2 > worst.0)) {
            let line = &lines[*i];
            let mut rank = 0;
            let mut put = |l: String| {
                rank += 1;
                if l != *line {
                    tries.push((rank, *i, l));
                }
            };
            let close = k == 0 && crate::stage::opened();
            let wide = if close { line.clone() } else { with(line, "on", &all.join(" ")) };
            put(wide.clone());
            let num = |key: &str| get(line, key).and_then(|v| v.parse::<f64>().ok());
            if let Some(h) = num("height") {
                put(with(line, "height", &format!("{}", h + 10.0)));
                put(with(&wide, "height", &format!("{}", h + 18.0)));
                put(with(line, "height", &format!("{}", (h * 0.4).max(3.0).round())));
            }
            if let Some(a) = num("angle") {
                put(with(line, "angle", &format!("{}", -a)));
                put(with(line, "angle", &format!("{}", a * 0.3)));
            }
            if k > 0 {
                put(with(line, "time", "0"));
            }
        }
        let mut found: Option<(String, Vec<(f64, f64, f64)>)> = None;
        tries.sort_by_key(|t| t.0);
        let mut good: Vec<(usize, String, f64)> = vec![];
        for (_, i, l) in tries.into_iter().take(TRIES.saturating_sub(spent + 1)) {
            spent += 1;
            let mut now = lines.clone();
            now[i] = l.clone();
            let t = now.join("\n") + "\n";
            let Some(f) = trouble(&t, path, sum(&left) * 1.0001) else { continue };
            if sum(&f) < sum(&left) {
                match good.iter_mut().find(|g| g.0 == i) {
                    Some(g) if g.2 <= sum(&f) => {}
                    Some(g) => (g.1, g.2) = (l, sum(&f)),
                    None => good.push((i, l, sum(&f))),
                }
            }
            let done = f.is_empty() || sum(&f) < sum(&left) * ENOUGH;
            if found.as_ref().is_none_or(|x| sum(&f) < sum(&x.1)) {
                found = Some((t, f));
            }
            if done {
                break;
            }
        }
        if good.len() > 1 && spent < TRIES && found.as_ref().is_some_and(|x| !x.1.is_empty()) {
            spent += 1;
            let mut now = lines.clone();
            good.into_iter().for_each(|(i, l, _)| now[i] = l);
            let t = now.join("\n") + "\n";
            if let Some(f) = trouble(&t, path, sum(&left) * 1.0001).filter(|f| found.as_ref().is_some_and(|x| sum(f) < sum(&x.1))) {
                found = Some((t, f));
            }
        }
        let Some((now, found)) = found else { break };
        if sum(&found) >= sum(&left) * 0.97 {
            break;
        }
        (best, left) = (now, found);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chip;

    const FILM: &str = r##"<film width="320" height="320" fps="30"><scene id="a" duration="2.1s" style="padding:0px"><world light="soft" clear="words" camera="0 1.2 6" look="0 1.2 0" style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30"/><mesh id="low" shape="box" size="1.2 0.7 1" pos="0 0.35 0" color="#c98f55" lands="0.7s"/><mesh shape="sphere" size="0.3" pos="{-1 + t} 2.4 0" color="#e4572e" avoid="words"/></world><h1 style="position:absolute; left:30px; top:20px; width:260px; margin:0px; font-size:40px">Lift it</h1></scene>
<scene id="b" duration="1.3s" style="padding:0px"><world light="soft" camera="0 1.2 6" look="0 1.2 0" style="position:absolute; inset:0px"><mesh id="pole" shape="cylinder" size="0.3 3 0.3" pos="{-1 + 2*t} 1.5 0" color="#20262b"/></world><h1 style="position:absolute; left:30px; top:20px; width:260px; margin:0px; font-size:40px">Lift it</h1></scene></film>"##;

    #[test]
    fn a_film_says_before_its_first_picture_which_shader_draws_it_and_both_draw_the_same() {
        let film = |inside: &str| {
            let src = format!(r##"<film width="320" height="180" fps="30"><scene duration="1s" style="padding:0px">{inside}</scene></film>"##);
            crate::film::read(&src, Path::new("shader.html")).unwrap_or_else(|m| panic!("{inside}: {m}")).0
        };
        let world = |more: &str, inside: &str| format!(r##"<world light="soft" camera="{{0.4*t}} 1.6 5" look="0 0.8 0" style="position:absolute; inset:0px" {more}><mesh shape="plane" size="20 1 20" color="#b9b2a4"/><mesh shape="box" size="1 1 1" pos="0 0.5 0" color="#c98f55"/>{inside}</world>"##);
        let spots = |f: &Film| f.scenes[0].nodes.iter().find_map(|n| if let Kind::Clip(c) = &n.kind { c.spots.clone() } else { None }).unwrap();
        let _look = crate::clip::LOOK.read().unwrap_or_else(|e| e.into_inner());
        let own_way = chip::on() && chip::tag() == "chip" && chip::told().0 == "chip";
        let usual = ["", r##"<mesh shape="sphere" size="0.8" pos="1 0.6 0.8" color="#4aa3e8" opacity="0.4" shine="0.9"/>"##, r##"<light pos="1 2 1" color="#ffd08a" power="2"/>"##, r##"<particles pos="-1 0.4 0.5" rate="20" life="1" speed="0 1 0" size="0.3" color="#ffffff" opacity="0.3"/>"##, r##"<mesh shape="box" size="1 1 1" pos="-1.4 0.5 0" surface="wood"/>"##];
        if !own_way {
            use std::io::Write;
            assert!(chip::tag() != "chip" || chip::fault().is_none(), "the chip stopped before this test: {}", chip::why());
            let _ = writeln!(std::io::stderr(), "the small shader was not compared with the usual one, Apple's own way is not in use here: {:?}", chip::told());
        }
        for inside in usual {
            let f = film(&world("", inside));
            let s = spots(&f);
            assert!(s.world.everyday, "{inside}");
            let draw = |own: bool| {
                s.world.own.store(own, std::sync::atomic::Ordering::Relaxed);
                [3, 24].map(|i| ((s.draw)(i), chip::BY.get()))
            };
            for ((small, a), (usual, b)) in draw(true).into_iter().zip(draw(false)) {
                let who = if own_way { ("the small shader", "the usual shader") } else { (b, b) };
                assert_eq!((a, b), who, "not drawn as asked, {}: {inside}", chip::why());
                assert_eq!(small.len(), usual.len(), "{inside}");
                let far: Vec<u8> = small.chunks_exact(4).zip(usual.chunks_exact(4)).map(|(p, q)| (0..4).map(|k| p[k].abs_diff(q[k])).max().unwrap_or(0)).filter(|d| *d > 0).collect();
                assert!(far.is_empty(), "{a} and {b} differ in {} of {} pixels, by {} at most: {inside}", far.len(), small.len() / 4, far.iter().max().unwrap_or(&0));
            }
        }
        let rare = [
            ("", r##"<light pos="0 2 0" to="0 0 0" cone="50" color="#ffd08a" power="3"/>"##),
            (r##"background="sky #4aa3e8 #cfeaf8""##, ""),
            ("", r##"<mood at="0.3s" over="0.3s" background="sky #4a82cf"/>"##),
            ("", r##"<mesh shape="sea" size="20 0.4 12" length="3" pos="0 0.05 -6" color="#1f8fa6"/>"##),
            ("", r##"<flame pos="0 1.1 0" size="0.4"/>"##),
            ("", r##"<mesh shape="sphere" size="0.6" pos="1 0.4 1" color="#c98f55 #4aa3e8 {t}"/>"##),
            ("", r##"<mesh shape="box" size="1 1 1" pos="-1.4 0.5 0" surface="stone" snow="0.6"/>"##),
            ("", r##"<mesh shape="plane" size="6 1 6" pos="0 0.01 0" wet="0.8"/>"##),
            ("", r##"<mesh shape="sphere" size="0.6" pos="1 0.4 1" color="#ffffff" opacity="0.4" soft/>"##),
            ("", r##"<mesh shape="sphere" size="0.6" pos="1 0.4 1" color="#ffd08a" night/>"##),
        ];
        for (more, inside) in rare {
            assert!(!spots(&film(&world(more, inside))).world.everyday, "{more} {inside}");
        }
    }

    #[test]
    fn a_world_that_was_dropped_comes_back_the_same_and_the_one_walk_hears_every_word() {
        let _alone = crate::room::ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("pf-lend-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let film = crate::film::read(FILM, &dir.join("f.html")).unwrap().0;
        let spots: Vec<_> = film.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| if let Kind::Clip(c) = &n.kind { c.spots.clone() } else { None }).collect();
        assert_eq!(spots.len(), 2);
        for s in spots {
            let held = s.world.get();
            let kept = held.as_ref().as_ref().unwrap();
            let before = (kept.frame(0.4, 160, 160), kept.frame(1.1, 160, 160), kept.steps(37, 30.0));
            crate::room::shrink(0, 64 << 20);
            let again = s.world.get();
            crate::room::shrink(144 << 20, 64 << 20);
            assert!(!Arc::ptr_eq(&held, &again));
            let fresh = again.as_ref().as_ref().unwrap();
            assert!(before == (fresh.frame(0.4, 160, 160), fresh.frame(1.1, 160, 160), fresh.steps(37, 30.0)));
        }
        let mut alone = ears(&film);
        listen(&film, &mut alone, f64::MAX, Default::default());
        let all: Vec<String> = problems(&film, alone).into_iter().map(|p| p.text).collect();
        let walked: Vec<String> = crate::check::check(&film).into_iter().filter(|p| p.code == "words-over-3d").map(|p| p.text).collect();
        assert!(!all.is_empty());
        assert_eq!(all, walked);
        let _ = std::fs::remove_dir_all(dir);
    }
}

const HIDDEN: f32 = 0.05;

pub fn nearer(film: &Film) -> Vec<String> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            let held = spots.world.get();
            let Some(world) = held.as_ref() else { continue };
            for f in world.stops(0.0, film.reads(s), &Default::default()) {
                let hides = if f.hides >= HIDDEN { format!("hides {:.0}% of the main thing", f.hides * 100.0) } else { "hides under 5% of the main thing".to_string() };
                out.push(format!("{:.1}–{:.1} s  {}: {:.0}% of the picture, {hides}", s.start + f.from, s.start + f.to.min(film.reads(s)), world.told_of(&f), f.share * 100.0));
            }
        }
    }
    out
}

const MOST: usize = 8;

pub fn screens(film: &Film) -> Vec<(usize, crate::world::screen::Seen)> {
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            out.extend(spots.world.get().as_ref().as_ref().map_or(vec![], |w| w.screens(film.reads(s), n.rect.width(), n.rect.height())).into_iter().map(|x| (i, x)));
        }
    }
    out
}

pub fn twice(film: &Film) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in film.scenes.iter().flat_map(|s| &s.nodes) {
        let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
        for l in spots.world.get().as_ref().as_ref().map_or(vec![], |w| w.twice()) {
            if !out.contains(&l) && out.len() < MOST {
                out.push(l);
            }
        }
    }
    out
}

pub fn lamps(film: &Film) -> Vec<(usize, crate::world::lamps::Lit)> {
    let mut out = vec![];
    for (i, s) in film.scenes.iter().enumerate() {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            out.extend(spots.world.get().as_ref().as_ref().map_or(vec![], |w| w.lit(film.reads(s), n.rect.width(), n.rect.height())).into_iter().map(|x| (i, x)));
        }
    }
    out
}

pub fn lights(film: &Film) -> Vec<String> {
    lamps(film).into_iter().map(|(i, l)| l.tell(film.scenes[i].start)).collect()
}

const FACING: f32 = 45.0;
const KEPT: f32 = 28.0;
const AS_BROAD: f32 = 0.98;
const SLIM: f32 = 1.7;
const TALL: f32 = 0.7;
const WIDE: f32 = 0.5;
const THIN: f32 = 0.6;
const FIRST: f32 = 0.85;
const LAST: f32 = 0.75;
const ASIDE: i32 = 18;
const PACES: [f64; 7] = [1.0, 0.89, 0.78, 0.67, 0.5, 0.33, 0.2];

fn faces(line: &str) -> bool {
    let Some(name) = crate::things::value(line, "name").filter(|_| line.trim_start().starts_with("<thing")) else { return false };
    crate::things::solids().into_iter().find(|s| s.name == name).is_some_and(|s| {
        let parts = s.note.split("Colours: ").nth(1).unwrap_or("");
        !s.note.contains("side view") && parts.split(|c: char| !c.is_alphabetic()).any(|w| ["face", "dial", "screen", "label", "display", "emblem"].contains(&w))
    })
}

fn turning(line: &str) -> Option<(f64, f64)> {
    let (from, rest) = crate::things::value(line, "turn")?.strip_prefix("0 {")?.strip_suffix("*t} 0")?.split_once(" + ")?;
    Some((from.parse().ok()?, rest.parse().ok()?))
}

pub fn broad(src: String, path: &Path) -> String {
    let led: Vec<&str> = src.lines().filter(|l| l.trim_start().starts_with("<shot")).filter_map(|l| crate::things::value(l, "on")).flat_map(str::split_whitespace).collect();
    let Some((line, id, (from, pace))) = src.lines().find_map(|l| Some((l, crate::things::value(l, "id").filter(|id| led.contains(id))?, turning(l)?))) else { return src };
    QUICK.set(true);
    let film = crate::film::read(&src, path);
    QUICK.set(false);
    let Ok((film, _)) = film else { return src };
    let ways: Vec<(f64, f64)> = PACES.iter().flat_map(|p| (-ASIDE..=ASIDE).map(move |k| (*p, k as f64 * 5.0))).collect();
    let face = faces(line);
    let seen = film.scenes.iter().flat_map(|s| s.nodes.iter().map(move |n| (s, n))).find_map(|(s, n)| {
        let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { return None };
        let times: Vec<f64> = [0.0, 0.25, 0.5, 0.75].into_iter().chain((2..(s.dur * 2.0) as usize).map(|i| i as f64 / 2.0)).chain([s.dur - 0.05]).collect();
        let held = spots.world.get();
        let world = held.as_ref().as_ref()?;
        let by = |k: usize, t: f64| ways[k].1 + (ways[k].0 - 1.0) * pace * t;
        let part: Vec<Vec<f32>> = if face {
            world.seen_from(id, &times)?.into_iter().zip(&times).map(|(eye, t)| (0..ways.len()).map(|k| {
                let off = ((from + pace * t + by(k, *t)) as f32 - eye).rem_euclid(360.0);
                FACING / off.min(360.0 - off).max(1.0)
            }).collect()).collect()
        } else {
            let seen = world.sides(id, &times, ways.len(), |k, t| by(k, t) as f32)?;
            let (least, most) = seen.iter().flatten().fold((f32::MAX, 0.0f32), |m, a| (m.0.min(*a), m.1.max(*a)));
            if most <= 0.0 || least > THIN * most {
                return None;
            }
            seen.into_iter().map(|row| row.into_iter().map(|a| a / most).collect()).collect()
        };
        Some((times, part, s.dur - 2.0))
    });
    let Some((times, seen, close)) = seen else { return src };
    let part = |k: usize, from: f64, to: f64| times.iter().zip(&seen).filter(|(t, _)| (from..=to).contains(*t)).map(|(_, row)| row[k]).fold(f32::MAX, f32::min);
    let (first, last, least) = if face { (1.0, 1.0, FACING / 80.0) } else { (FIRST, LAST, THIN) };
    let now = ASIDE as usize;
    let end = |k: usize| seen.last().map_or(0.0, |row| row[k]);
    let kept = if face { FACING / KEPT } else { AS_BROAD * end(now) };
    let holds = |k: usize| (part(k, 0.0, 1.0) / first).min(part(k, close, f64::MAX) / last).min(part(k, 0.0, f64::MAX) / least).min(end(k) / kept.max(1e-3));
    if holds(now) >= 1.0 {
        return src;
    }
    let side = 2 * ASIDE as usize + 1;
    let top = |a: &usize, b: &usize| holds(*a).total_cmp(&holds(*b)).then(ways[*b].1.abs().total_cmp(&ways[*a].1.abs()));
    let Some(best) = (0..PACES.len()).filter_map(|p| (p * side..(p + 1) * side).max_by(top).filter(|k| holds(*k) >= 1.0)).next().or_else(|| (0..ways.len()).max_by(top)) else { return src };
    if holds(best) <= holds(now) {
        return src;
    }
    let short = |v: f64| format!("{}", (v * 100.0).round() / 100.0);
    let put = line.replacen(&format!("{{{}}}", crate::things::value(line, "turn").and_then(|v| v.strip_prefix("0 {")?.strip_suffix("} 0")).unwrap_or("")), &format!("{{{} + {}*t}}", short(from + ways[best].1), short(pace * ways[best].0)), 1);
    src.replacen(line, &put, 1)
}

pub fn close_up(src: String, path: &Path) -> String {
    let Some(line) = src.lines().find(|l| l.trim_start().starts_with("<shot")) else { return src };
    let get = |key: &str| crate::things::value(line, key);
    let (Some("approach"), Some(id), Some(clear)) = (get("move"), get("on").filter(|v| !v.contains(' ')), get("clear")) else { return src };
    let taken = clear.strip_prefix("top ").or(clear.strip_prefix("bottom ")).and_then(|v| v.trim_end_matches('%').parse::<f32>().ok()).unwrap_or(0.0) / 100.0;
    QUICK.set(true);
    let film = crate::film::read(&src, path);
    QUICK.set(false);
    let Ok((film, _)) = film else { return src };
    let small = film.scenes.iter().flat_map(|s| &s.nodes).find_map(|n| {
        let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { return None };
        let b = spots.world.get().as_ref().as_ref()?.shown(id, 0.0, film.w as usize, film.h as usize)?;
        let (wide, tall) = (b[2] - b[0], b[3] - b[1]);
        let high = tall / ((1.0 - taken) * film.h as f32);
        let slim = tall > SLIM * wide;
        (high < TALL && (slim || wide < WIDE * film.w as f32)).then_some(slim)
    });
    let Some(slim) = small else { return src };
    let near = match get("over") {
        Some(_) => src.clone(),
        None if slim => src.replacen(line, &with(&with(line, "move", "orbit"), "fill", "0.86"), 1),
        None => src.replacen(line, &line.replacen(" fill=", " over=\"2.4s\" fill=", 1), 1),
    };
    let side = clear.split(' ').next().filter(|s| ["top", "bottom"].contains(s)).unwrap_or(clear);
    near.lines().map(|l| if l.trim_start().starts_with("<shot") && crate::things::value(l, "clear") == Some(clear) { with(l, "clear", side) + "\n" } else { format!("{l}\n") }).collect()
}

const FRONTS: [(&str, &str, &str); 3] = [
    ("street", "0", "color=\"#a9a49b\" surface=\"brick\" grain=\"2.6\""),
    ("terrace", "4", "color=\"{0}\" surface=\"planks\" shine=\"0.4\""),
    ("living-room", "8", "color=\"{2}\" surface=\"planks\" shine=\"0.45\""),
];

fn past(src: &str, path: &Path) -> f32 {
    QUICK.set(true);
    let film = crate::film::read(src, path);
    QUICK.set(false);
    film.map_or(0.0, |f| ends(&f.0).iter().map(|e| e.2).sum())
}

pub fn firm(src: String, path: &Path) -> String {
    if !src.contains("<set ") || !src.contains("<shot") {
        return src;
    }
    let mut left = past(&src, path);
    if left == 0.0 {
        return src;
    }
    let mut best = src;
    let line = best.lines().find(|l| l.trim_start().starts_with("<set ")).unwrap_or("").to_string();
    let name = crate::things::value(&line, "name").unwrap_or("");
    if let Some(front) = FRONTS.iter().find(|f| f.0 == name) {
        let own: Vec<String> = crate::things::value(&line, "colors").map(|c| c.split_whitespace().map(str::to_string).collect()).or(crate::sets::all().into_iter().find(|p| p.name == name).map(|p| p.colors.iter().map(|c| c.to_string()).collect())).unwrap_or_default();
        let look = own.iter().enumerate().fold(front.2.to_string(), |s, (i, c)| s.replace(&format!("{{{i}}}"), c));
        let now = best.replacen(&line, &format!("{line}\n    <mesh shape=\"plane\" size=\"160 1 70\" pos=\"0 -0.02 {}\" {look} shadow=\"off\"/>", front.1.parse::<f64>().unwrap_or(0.0) + 34.0), 1);
        let rest = past(&now, path);
        if rest < left {
            (best, left) = (now, rest);
        }
    }
    if left == 0.0 {
        return best;
    }
    let hero = best.lines().find(|l| l.trim_start().starts_with("<shot")).and_then(|l| crate::things::value(l, "on")).and_then(|v| v.split_whitespace().next()).map(str::to_string);
    if let Some(hero) = hero {
        let lines: Vec<String> = best.lines().map(str::to_string).collect();
        for i in (0..lines.len()).filter(|i| lines[*i].trim_start().starts_with("<shot")) {
            let mut now: Vec<String> = best.lines().map(str::to_string).collect();
            now[i] = with(&now[i], "on", &hero);
            let now = now.join("\n") + "\n";
            let rest = if now == best { left } else { past(&now, path) };
            if rest < left {
                (best, left) = (now, rest);
            }
        }
    }
    best
}

fn ends(film: &Film) -> Vec<(f64, f64, f32)> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            out.extend(spots.world.get().as_ref().as_ref().map_or(vec![], |w| w.brinks(film.reads(s), n.rect.width(), n.rect.height())).into_iter().map(|(a, b, part)| (s.start + a, s.start + b, part)));
        }
    }
    out
}

pub fn brinks(film: &Film) -> Vec<String> {
    ends(film).into_iter().map(|(a, b, part)| format!("{a:.1} to {b:.1} s: {:.0}% of the picture looks past the end of the ground into nothing. Bring the camera nearer (a <shot> on fewer things), or make the ground larger", (part * 100.0).max(1.0))).collect()
}

const STANDS: [&str; 52] = ["cup", "desk-lamp", "plant", "pot", "succulent", "cardboard-box", "chair", "armchair", "table", "stool", "bed", "vase", "candle", "clock", "gift", "suitcase", "kettle", "scooter", "car", "van", "truck", "bus", "bicycle", "tree", "pine", "palm", "bush", "house", "shop", "tower", "street-lamp", "traffic-light", "bench", "parasol", "deck-chair", "tent", "trophy", "bowl", "jar", "telescope", "campfire", "wineglass", "birthday-cake", "washing-machine", "espresso-machine", "sofa", "piggy-bank", "watering-can", "lighthouse", "brick-oven", "loaf", "food-truck"];
const HANGS: f64 = 0.8;
const GAP: f32 = 0.05;
const LARGE: f32 = 0.15;

pub fn hanging(film: &Film) -> Vec<Problem> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            let held = spots.world.get();
            let Some(world) = held.as_ref().as_ref().filter(|w| w.holds(&STANDS) && w.has_floor()) else { continue };
            for l in world.resting(film.reads(s)).0.into_iter().filter(|l| l.to - l.from.max(l.free) > HANGS && l.seen >= LARGE && STANDS.contains(&l.kind.as_str())) {
                let Some((gap, on)) = l.gap.filter(|g| g.0 >= GAP) else { continue };
                let text = format!("{} hangs in the air for {:.1} s: it stands still {gap:.2} above {on} and touches nothing. Set it down with {gap:.2} less in pos y. If it is meant to float, let it move a little: pos y {{{gap:.2} + 0.04*sin(t*2)}}", l.who, l.to - l.from);
                out.push(Problem { error: false, code: "hangs-3d", text, place: s.id.clone(), time: Some((s.start + l.from, s.start + l.to)) });
            }
        }
    }
    out
}

pub fn resting(film: &Film) -> [Vec<String>; 3] {
    let (mut loose, mut inside, mut edges) = (vec![], vec![], vec![]);
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            let held = spots.world.get();
            let Some(world) = held.as_ref() else { continue };
            let (a, b, c) = world.resting(film.reads(s));
            for l in a {
                let gap = l.gap.map_or(", with nothing below it".to_string(), |(g, on)| format!(": {g:.2} above {on}, {g:.2} less in pos y sets it down"));
                loose.push(format!("{:.1}–{:.1} s  {}{gap}", s.start + l.from, s.start + l.to, l.who));
            }
            for x in c {
                edges.push(format!("{:.1}–{:.1} s  {}: {:.0}% of its foot is on {}, the rest is over the edge. Move it in, or make what carries it larger", s.start + x.from, s.start + x.to, x.who, x.part * 100.0, x.on));
            }
            for x in b {
                inside.push(format!("{:.1}–{:.1} s  {} and {}: {:.0}% of {} is inside the other, \"{}\" more in its pos parts them", s.start + x.from, s.start + x.to, x.a, x.b, x.part * 100.0, x.a, x.way.map(|v| format!("{v:.2}").replace("-0.00", "0").replace("0.00", "0")).join(" ")));
            }
        }
    }
    for all in [&mut loose, &mut inside, &mut edges] {
        let more = all.len().saturating_sub(MOST);
        all.truncate(MOST);
        if more > 0 {
            all.push(format!("and {more} more"));
        }
    }
    [loose, inside, edges]
}
