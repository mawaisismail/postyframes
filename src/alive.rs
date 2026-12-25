use crate::{
    clip::Small,
    draw::{self, Canvas},
    film::{self, Film, Frame, Frames, Kind, Move, Scene},
    parts::{attrs, tag_end},
    style::{Anim, Ease, Tf},
};
use rayon::prelude::*;
use std::{path::Path, sync::Arc, sync::atomic::Ordering};
use vello_cpu::kurbo::Rect;

const STEP: f64 = 0.25;
const SIDE: usize = 135;
const SEEN: i32 = 18;
const STILL: f64 = 0.004;
const STIR: f64 = 0.0005;
const GAPS: usize = 4;
const DRIFT: f64 = 4.0;
const GOAL: f64 = 0.2;
const QUIET: f64 = 0.05;
const MOST: f64 = 0.38;
const CALM: f64 = 0.28;
const ROUGH: usize = 8;
const OVER: f64 = 2.4;
const FAR: f64 = 34.0;
const CLEAR: f64 = 4.0;
const FAINT: f64 = 3.0;
const GROUNDS: f64 = 1.9;

fn tags(src: &str, name: &str) -> Vec<(usize, usize)> {
    let open = format!("<{name}");
    src.match_indices(&open)
        .filter(|(i, _)| src[i + open.len()..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/'))
        .filter_map(|(i, _)| tag_end(&src[i..]).map(|e| (i, i + e + 1)))
        .collect()
}

pub fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let inner = tag.trim_start_matches('<').split_once(char::is_whitespace)?.1.trim_end_matches(['>', '/']);
    attrs(inner).get(name).copied()
}

pub fn put(tag: &str, name: &str, to: &str) -> String {
    let had = value(tag, name).and_then(|v| [format!(" {name}=\"{v}\""), format!(" {name}='{v}'")].into_iter().find(|h| tag.contains(h.as_str())));
    match had {
        Some(h) => tag.replacen(&h, &format!(" {name}=\"{to}\""), 1),
        None => {
            let end = if tag.ends_with("/>") { tag.len() - 2 } else { tag.len() - 1 };
            format!("{} {name}=\"{to}\"{}", tag[..end].trim_end(), &tag[end..])
        }
    }
}

pub fn swap(src: &str, (a, b): (usize, usize), tag: &str) -> String {
    format!("{}{tag}{}", &src[..a], &src[b..])
}

pub fn on(v: Option<&str>) -> Result<bool, String> {
    match v {
        None | Some("no" | "off") => Ok(false),
        Some("" | "yes" | "on") => Ok(true),
        Some(v) => Err(format!("<film alive=\"{v}\">: alive is yes or no. With yes no camera stands still: every <shot> goes on turning slowly, and a flat scene's large drawing comes slowly closer")),
    }
}

pub fn expand(src: &str) -> String {
    let Some((a, b)) = tags(src, "film").first().copied() else { return src.to_string() };
    if !on(value(&src[a..b], "alive")).unwrap_or(false) {
        return src.to_string();
    }
    let mut out = src.to_string();
    for (a, b) in tags(src, "world").into_iter().rev().filter(|(a, b)| value(&src[*a..*b], "drift").is_none()) {
        out = swap(&out, (a, b), &put(&src[a..b], "drift", &DRIFT.to_string()));
    }
    out
}

fn small(px: &[u8], w: usize, h: usize) -> Vec<[u8; 3]> {
    let k = (w.max(h) as f64 / SIDE as f64).max(1.0);
    let (sw, sh) = ((w as f64 / k).round().max(1.0) as usize, (h as f64 / k).round().max(1.0) as usize);
    let edge = |i: usize, n: usize, all: usize| (i * all / n, ((i + 1) * all / n).max(i * all / n + 1));
    let mut out = Vec::with_capacity(sw * sh);
    for y in 0..sh {
        let (y0, y1) = edge(y, sh, h);
        for x in 0..sw {
            let (x0, x1) = edge(x, sw, w);
            let mut sum = [0u32; 3];
            for row in y0..y1 {
                px[(row * w + x0) * 4..(row * w + x1) * 4].as_chunks::<4>().0.iter().for_each(|p| (0..3).for_each(|c| sum[c] += p[c] as u32));
            }
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            out.push(sum.map(|s| (s / n) as u8));
        }
    }
    out
}

fn drawn(film: &Film, times: &[f64]) -> Vec<Vec<[u8; 3]>> {
    let _small = Small::on();
    let last = film.end() - 0.5 / film.fps as f64;
    times.par_iter().map_init(|| Canvas::new(film), |c, t| small(&c.measured(film, t.min(last)), film.w as usize, film.h as usize)).collect()
}

fn apart(a: &[[u8; 3]], b: &[[u8; 3]]) -> f64 {
    a.iter().zip(b).filter(|(a, b)| (0..3).any(|c| (a[c] as i32 - b[c] as i32).abs() > SEEN)).count() as f64 / a.len().max(1) as f64
}

fn quarters(film: &Film, from: usize) -> Vec<Vec<[u8; 3]>> {
    drawn(film, &(from..=(film.end() / STEP + 0.02) as usize).map(|k| k as f64 * STEP).collect::<Vec<_>>())
}

fn steps(all: &[Vec<[u8; 3]>]) -> Vec<f64> {
    all.windows(2).map(|w| apart(&w[0], &w[1])).collect()
}

pub fn looks(film: &Film) -> Vec<Look> {
    quarters(film, 0)
}

pub type Look = Vec<[u8; 3]>;

pub fn stirs(film: &Film, runs: &[(f64, f64)], seen: &[Look]) -> Vec<(f64, f64)> {
    let cuts: Vec<f64> = film.scenes.iter().skip(1).map(|s| s.start).collect();
    let short: Vec<usize> = (0..runs.len()).filter(|i| runs[*i].1 - runs[*i].0 < 2.0 * STEP).collect();
    let few = short.len().min(GAPS);
    let asked: Vec<usize> = (0..few).map(|k| short[(2 * k + 1) * short.len() / (2 * few)]).collect();
    let crosses = |a: f64, b: f64| cuts.iter().any(|c| a < c - 1e-6 && b >= c - 1e-6);
    let (mut times, mut pairs, mut out) = (vec![], vec![], vec![]);
    for (i, (a, b)) in runs.iter().enumerate().filter(|r| r.1.1 > r.1.0) {
        let brief = b - a < 2.0 * STEP;
        if brief && !asked.contains(&i) {
            continue;
        }
        if !brief && !seen.is_empty() {
            let (first, last) = ((a / STEP - 1e-6).ceil() as usize, ((b / STEP + 1e-6) as usize).min(seen.len() - 1));
            for k in first..last {
                let (from, end) = (k as f64 * STEP, (k + 1) as f64 * STEP);
                if !crosses(from, end) && apart(&seen[k], &seen[k + 1]) > STIR {
                    out.push((if k == first { *a } else { from }, if k + 1 == last { *b } else { end }));
                }
            }
            continue;
        }
        let n = if brief { 1 } else { ((b - a) / (2.0 * STEP) - 1e-6).ceil() as usize };
        let at = times.len();
        times.extend((0..=n).map(|k| a + (b - a) * k as f64 / n as f64));
        pairs.extend((at..at + n).filter(|k| !crosses(times[*k], times[k + 1])).map(|k| (i, k)));
    }
    let all = drawn(film, &times);
    let live: Vec<(usize, usize)> = pairs.into_iter().filter(|p| apart(&all[p.1], &all[p.1 + 1]) > STIR).collect();
    out.extend(live.iter().map(|p| (times[p.1], times[p.1 + 1])));
    out.extend(short.iter().filter(|i| !asked.contains(i)).filter(|i| asked.iter().min_by_key(|a| a.abs_diff(**i)).is_some_and(|a| live.iter().any(|p| p.0 == *a))).map(|i| runs[*i]));
    out
}

fn rests(all: &[f64], dur: f64) -> String {
    let still = all.iter().filter(|v| **v < STILL).count();
    let mut runs: Vec<(usize, usize)> = vec![];
    for i in (0..all.len()).filter(|i| all[*i] < STILL) {
        match runs.last_mut() {
            Some(r) if r.1 == i => r.1 = i + 1,
            _ => runs.push((i, i + 1)),
        }
    }
    let list: Vec<String> = runs.iter().filter(|r| r.1 - r.0 > 1).map(|r| format!("{:.1}–{:.1} s", r.0 as f64 * STEP, (r.1 as f64 * STEP).min(dur))).collect();
    if list.is_empty() {
        return String::new();
    }
    format!("  For {:.0}% of the film a viewer sees almost nothing change (under 0.4% of the picture): {}.\n", still as f64 * 100.0 / all.len() as f64, list.join(", "))
}

fn opening(film: &Film) -> f64 {
    let all = drawn(film, &[0.0, STEP]);
    apart(&all[0], &all[1])
}

fn band(v: f64) -> usize {
    [0.01, 0.05, 0.1, 0.2, 0.4].iter().filter(|b| v >= **b).count()
}

pub fn stretches(all: &[f64]) -> Vec<(usize, usize, f64)> {
    let mean = |a: usize, b: usize| all[a..b].iter().sum::<f64>() / (b - a) as f64;
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, v) in all.iter().enumerate() {
        match out.last_mut() {
            Some(r) if band(*v) == band(all[r.1 - 1]) => r.1 = i + 1,
            _ => out.push((i, i + 1)),
        }
    }
    while out.len() > 1 {
        let short = (0..out.len()).filter(|i| out[*i].1 - out[*i].0 < 2 || out.len() > 14).min_by_key(|i| out[*i].1 - out[*i].0);
        let Some(i) = short else { break };
        let v = mean(out[i].0, out[i].1);
        let near = |j: usize| (mean(out[j].0, out[j].1) - v).abs();
        let j = if i == 0 { 1 } else if i + 1 == out.len() || near(i - 1) <= near(i + 1) { i - 1 } else { i + 1 };
        let (lo, hi) = (i.min(j), i.max(j));
        out[lo].1 = out[hi].1;
        out.remove(hi);
    }
    out.into_iter().map(|(a, b)| (a, b, mean(a, b))).collect()
}

fn turned(film: &Film, a: f64, b: f64) -> Option<f64> {
    let s = film.scenes.iter().rfind(|s| a >= s.start - 1e-6)?;
    let (clip, spots) = s.nodes.iter().find_map(|n| match &n.kind {
        Kind::Clip(c) => c.spots.as_ref().map(|p| (c, p)),
        _ => None,
    })?;
    let ways: Vec<[f32; 3]> = (0..=((b - a) * 10.0).round() as usize).filter_map(|k| spots.eye.get(clip.index(a + k as f64 / 10.0 - s.start))).map(|e| [e[3], e[4], e[5]]).collect();
    let sum: f64 = ways.windows(2).map(|w| (0..3).map(|i| w[0][i] * w[1][i]).sum::<f32>().clamp(-1.0, 1.0).acos() as f64).sum();
    Some(sum.to_degrees() / (b - a))
}

fn share(v: f64) -> String {
    if v < 0.01 { "under 1%".into() } else { format!("{:.0}%", v * 100.0) }
}

pub fn tell(film: &Film, seen: &[Look]) -> String {
    let all = steps(seen);
    if all.is_empty() {
        return String::new();
    }
    let mut out = String::from("\nHow much of the picture changes in a quarter second:\n");
    for (a, b, v) in stretches(&all) {
        let (from, to) = (a as f64 * STEP, (b as f64 * STEP).min(film.end()));
        let (lo, hi) = all[a..b].iter().fold((f64::MAX, 0.0f64), |(l, h), v| (l.min(*v), h.max(*v)));
        let spread = if hi - lo > 0.03 { format!(" ({} to {})", share(lo), share(hi)) } else { String::new() };
        let camera = turned(film, from, to).map_or(String::new(), |d| format!(", the 3D camera turns {d:.1}° a second"));
        out += &format!("  {from:.1}–{to:.1} s  {}{spread}{camera}\n", share(v));
    }
    out + &rests(&all, film.end()) + &format!("  The first quarter second: {}.\n", share(all[0]))
}

fn boxes(film: &Film, i: usize, j: usize, t: f64) -> (Vec<Rect>, Vec<Rect>) {
    draw::TELL.store(true, Ordering::Relaxed);
    let shot = draw::shot(film, t);
    draw::TELL.store(false, Ordering::Relaxed);
    let (mut parts, mut words) = (vec![], vec![]);
    for f in shot.facts.iter().filter(|f| f.scene == i && f.opacity > 0.1) {
        if f.node == j {
            parts.extend(f.parts.iter().filter(|p| p.2 > 0.05).map(|p| p.1));
        } else if !film.scenes[i].nodes[f.node].quiet {
            words.extend(f.ink.iter().copied().filter(|_| matches!(film.scenes[i].nodes[f.node].kind, Kind::Text(_))));
        }
    }
    (parts, words)
}

fn meets(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn room(film: &Film, i: usize, j: usize) -> Option<f64> {
    let s = &film.scenes[i];
    let (w, h) = (film.w as f64, film.h as f64);
    let gap = w.min(h) * 0.015;
    let whole = |r: Rect| r.x0 >= gap && r.y0 >= gap && r.x1 <= w - gap && r.y1 <= h - gap;
    let r = s.nodes[j].rect;
    let o = (r.x0 + s.nodes[j].style.origin.0.of(r.width()), r.y0 + s.nodes[j].style.origin.1.of(r.height()));
    let seen: Vec<_> = (1..=8).map(|k| boxes(film, i, j, s.start + s.over + (s.dur - s.over) * k as f64 / 8.2)).collect();
    let all = seen.iter().flat_map(|x| x.0.iter().copied()).reduce(|a, b| a.union(b))?;
    let all = all.intersect(Rect::new(0.0, 0.0, w, h));
    if all.width().max(0.0) * all.height().max(0.0) < w * h * 0.06 {
        return None;
    }
    let fits = |k: f64| seen.iter().all(|(parts, words)| {
        parts.iter().all(|p| {
            let q = Rect::new(o.0 + (p.x0 - o.0) * k, o.1 + (p.y0 - o.1) * k, o.0 + (p.x1 - o.0) * k, o.1 + (p.y1 - o.1) * k);
            (!whole(*p) || whole(q)) && words.iter().all(|x| meets(p.inflate(gap, gap), *x) || !meets(q.inflate(gap, gap), *x))
        })
    });
    Some((0..=12).map(|k| 1.24 - 0.02 * k as f64).find(|k| fits(*k)).unwrap_or(1.0))
}

fn calm(s: &Scene, j: usize) -> bool {
    let n = &s.nodes[j];
    matches!(&n.kind, Kind::Drawing(d) if !d.photo) && !n.quiet && n.flight.is_none() && n.track.is_none() && n.acts.is_none() && !n.moves.iter().any(|m| matches!(m.anim.name.as_str(), "zoom" | "drift" | "swing" | "spin") && m.anim.dur * m.anim.count > s.dur * 0.6)
}

pub fn pushed(s: &Scene, j: usize) -> Option<f64> {
    let size = |f: &Frame| if let Some([Tf::Scale(k, _)]) = f.tf.as_deref() { Some(*k) } else { None };
    s.nodes[j].moves.iter().filter(|m| m.anim.name == "zoom" && m.anim.dur == s.dur && m.anim.ease == Ease::Linear).find_map(|m| if let [a, b] = &m.frames.0[..] { Some(size(b)? / size(a)?) } else { None })
}

fn to_the_edges(film: &Film, i: usize, j: usize) -> bool {
    let s = &film.scenes[i];
    let parts = boxes(film, i, j, s.start + s.over + (s.dur - s.over) / 2.0).0;
    parts.iter().any(|p| p.x0 <= 1.0) && parts.iter().any(|p| p.x1 >= film.w as f64 - 1.0)
}

pub fn push(film: &mut Film) {
    let last = film.scenes.len() - 1;
    for i in 0..film.scenes.len() {
        let s = &film.scenes[i];
        let world = s.nodes.iter().any(|n| matches!(&n.kind, Kind::Clip(_)));
        if world || i == last && last > 0 || !s.looks.is_empty() || s.drift != 1.0 || !s.story.is_empty() || s.dur < 1.2 {
            continue;
        }
        let list: Vec<(usize, f64)> = (0..s.nodes.len()).filter(|j| calm(s, *j)).filter_map(|j| room(film, i, j).map(|k| (j, k))).collect();
        let (dur, all) = (s.dur, (s.dur * 0.03).clamp(0.05, 0.22));
        for (j, high) in list {
            let edged = to_the_edges(film, i, j);
            let n = &mut film.scenes[i].nodes[j];
            let high = high.min(1.0 + all);
            let low = if n.join.is_some() || edged { 1.0 } else { high - all };
            if high - low < 0.02 {
                continue;
            }
            let at = |at: f64, k: f64| Frame { at, tf: Some(vec![Tf::Scale(k, k)]), ..Default::default() };
            let anim = Anim { name: "zoom".into(), dur, delay: 0.0, ease: Ease::Linear, count: 1.0, alternate: false, reverse: false, before: true, after: true };
            n.moves.push(Move { anim, frames: Arc::new(Frames(vec![at(0.0, low), at(1.0, high)])) });
        }
    }
}

pub fn carried(e: scraper::ElementRef) -> bool {
    e.value().id().is_some_and(|id| e.tree().nodes().any(|n| n.value().as_element().and_then(|x| x.attr("join")).is_some_and(|j| j.strip_prefix('#') == Some(id))))
}

fn covered(film: &Film) -> f64 {
    let frame = film.w as f64 * film.h as f64;
    let area = |r: Rect| r.width().max(0.0) * r.height().max(0.0);
    draw::TELL.store(true, Ordering::Relaxed);
    let all = (0..(film.end() * 4.0) as usize).map(|k| {
        let shot = draw::shot(film, k as f64 * STEP + 0.01);
        let (mut ink, mut things) = (vec![], vec![]);
        for f in &shot.facts {
            match &film.scenes[f.scene].nodes[f.node].kind {
                Kind::Text(_) if f.opacity > 0.4 => ink.extend(f.ink.iter().copied()),
                Kind::Clip(c) => things.extend(c.spots.iter().flat_map(|s| f.props.iter().filter(|p| s.names[p.0].1).map(|p| p.2))),
                _ => {}
            }
        }
        things.retain(|r| area(*r) > 1.0 && area(*r) < frame * 0.7);
        let sum: f64 = ink.iter().map(|r| area(*r)).sum::<f64>().max(1.0);
        ink.iter().map(|r| things.iter().map(|q| if meets(*r, *q) { area(r.intersect(*q)) } else { 0.0 }).fold(0.0, f64::max)).sum::<f64>() / sum
    }).fold(0.0, f64::max);
    draw::TELL.store(false, Ordering::Relaxed);
    all
}

struct State {
    first: f64,
    words: f64,
    whole: f64,
    large: f64,
}

fn state(film: &Film) -> State {
    let lens = crate::lens::read(film);
    let l = lens.first();
    State { first: opening(film), words: covered(film), whole: l.and_then(|l| l.seen.first().copied().flatten()).unwrap_or(1.0), large: l.and_then(|l| l.size.first()).map_or(0.0, |s| s.0.min(1.0) * s.1.min(1.0)) }
}

fn quiet(all: &[f64], end: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for k in (0..all.len()).filter(|k| (*k + 1) as f64 * STEP <= end && all[*k] < QUIET) {
        match out.last_mut() {
            Some(r) if r.1 == k => r.1 = k + 1,
            _ => out.push((k, k + 1)),
        }
    }
    out.into_iter().filter(|r| r.1 - r.0 >= 4).map(|r| (r.0 as f64 * STEP, r.1 as f64 * STEP)).collect()
}

pub fn swings(draft: &str, path: &Path) -> String {
    let Some(f) = tags(draft, "film").first().copied().filter(|_| draft.contains("<shot")) else { return draft.to_string() };
    let text = swap(draft, f, &put(&draft[f.0..f.1], "alive", "yes"));
    let _rough = Small::on();
    film::read(&text, path).ok().filter(|r| r.1.iter().all(|p| !p.error)).map_or(draft.to_string(), |r| flow(&text, r.0.dur))
}

pub fn start(draft: &str, path: &Path) -> (String, String) {
    let Some(f) = tags(draft, "film").first().copied() else { return (draft.to_string(), String::new()) };
    let text = swap(draft, f, &put(&draft[f.0..f.1], "alive", "yes"));
    if text.contains("<world") {
        let (text, said) = solid(text, path);
        let (text, even) = one_ground(text, path);
        let (text, more) = legible(text, path);
        (text, said + &even + &more)
    } else {
        flat(text)
    }
}

fn luminance(c: [f64; 3]) -> f64 {
    let f = |v: f64| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn behind(film: &Film, canvas: &mut Canvas, t: f64, who: &[(usize, usize)]) -> Vec<((usize, usize), Rect, Vec<f64>)> {
    let s = draw::shot(film, t);
    let shown: Vec<_> = s.facts.iter().filter(|f| who.contains(&(f.scene, f.node)) && !f.ink.is_empty() && f.opacity > 0.5).collect();
    if shown.is_empty() {
        return vec![];
    }
    let (w, h) = (film.w as f64, film.h as f64);
    let px = canvas.draw(&s.ops, false);
    let one = |f: &draw::Fact| {
        let mut all = vec![];
        for r in &f.ink {
            let side = (r.height() / 3.0).max(4.0);
            let (n, m) = ((r.width() / side).ceil().max(1.0) as usize, 3);
            for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
                let (mut sum, mut k) = ([0.0; 3], 0.0);
                for (a, b) in (0..4).flat_map(|a| (0..4).map(move |b| (a, b))) {
                    let (x, y) = (r.x0 + r.width() * (i as f64 + (a as f64 + 0.5) / 4.0) / n as f64, r.y0 + r.height() * (j as f64 + (b as f64 + 0.5) / 4.0) / m as f64);
                    if x < 0.0 || y < 0.0 || x >= w || y >= h {
                        continue;
                    }
                    let o = (y as usize * film.w as usize + x as usize) * 4;
                    (0..3).for_each(|c| sum[c] += px[o + c] as f64 / 255.0);
                    k += 1.0;
                }
                if k > 0.0 {
                    all.push(luminance(sum.map(|v| v / k)));
                }
            }
        }
        all
    };
    shown.into_iter().map(|f| ((f.scene, f.node), f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect), one(f))).collect()
}

fn sound(text: &str, path: &Path) -> Option<Film> {
    film::read(text, path).ok().filter(|r| r.1.iter().all(|p| !p.error)).map(|r| r.0)
}

fn uneven(l: &[f64]) -> f64 {
    let mut l = l.to_vec();
    l.sort_by(f64::total_cmp);
    if l.is_empty() { 1.0 } else { (l[l.len() * 9 / 10] + 0.05) / (l[l.len() / 10] + 0.05) }
}

fn one_ground(mut text: String, path: &Path) -> (String, String) {
    let _rough = Small::on();
    let mut said = String::new();
    let count = tags(&text, "shot").len();
    if text.matches("<world").count() != 1 {
        return (text, said);
    }
    let Some(mut film) = sound(&text, path).filter(|f| f.scenes.first().is_some_and(|s| s.nodes.iter().any(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some())))) else { return (text, said) };
    for k in 0..count {
        let when = |text: &str, k: usize, d: f64| tags(text, "shot").get(k).map(|t| value(&text[t.0..t.1], "at").and_then(|v| v.trim_end_matches('s').parse::<f64>().ok()).unwrap_or(0.0)).unwrap_or(d);
        let from = when(&text, k, 0.0) + if k == 0 { 0.4 } else { 1.0 };
        let to = when(&text, k + 1, film.scenes[0].dur).min(film.scenes[0].dur);
        if to - from < 0.4 {
            continue;
        }
        let at: Vec<f64> = (0..4).map(|i| from + (to - from) * (i as f64 + 0.5) / 4.0).collect();
        let grade = |film: &Film| -> f64 {
            let who: Vec<(usize, usize)> = film.scenes[0].nodes.iter().enumerate().filter(|(_, n)| matches!(n.kind, Kind::Text(_))).map(|(j, _)| (0, j)).collect();
            let all: Vec<f64> = at.par_iter().map_init(|| Canvas::new(film), |c, t| behind(film, c, *t, &who).iter().map(|b| uneven(&b.2)).fold(1.0, f64::max)).collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        let was = grade(&film);
        if was < GROUNDS {
            continue;
        }
        let held = state(&film);
        let t = tags(&text, "shot")[k];
        let tag = text[t.0..t.1].to_string();
        let num = |n: &str| value(&tag, n).and_then(|v| v.parse::<f64>().ok());
        let mut tries: Vec<Vec<(&str, f64)>> = vec![];
        if let Some(a) = num("angle").filter(|a| a.abs() > 6.0) {
            tries.push(vec![("angle", -a)]);
            tries.push(vec![("angle", a * 0.4)]);
        }
        if let Some(h) = num("height") {
            tries.extend([10.0, 20.0, -7.0].iter().map(|d| vec![("height", (h + d).clamp(4.0, 50.0))]));
            if let Some(a) = num("angle").filter(|a| a.abs() > 6.0) {
                tries.push(vec![("angle", -a), ("height", h + 10.0)]);
                tries.push(vec![("angle", a * 0.4), ("height", h + 10.0)]);
            }
        }
        let mut best: Option<(f64, String, Film, String)> = None;
        for way in tries {
            let new = way.iter().fold(tag.clone(), |s, (n, v)| put(&s, n, &format!("{v:.0}")));
            let new = match num("by").filter(|_| way[0].0 == "angle" && way[0].1 * num("angle").unwrap_or(0.0) < 0.0) {
                Some(b) => put(&new, "by", &format!("{:.0}", -b)),
                None => new,
            };
            let out = swap(&text, t, &new);
            let Some(now) = sound(&out, path) else { continue };
            let g = grade(&now);
            if g > was * 0.72 || best.as_ref().is_some_and(|b| g >= b.0) {
                continue;
            }
            let s = state(&now);
            if s.words <= held.words + 0.02 && s.whole >= held.whole.min(0.98) - 0.02 && s.large >= held.large * 0.85 && s.first >= held.first.min(GOAL) * 0.8 {
                best = Some((g, out, now, way.iter().map(|(n, v)| format!("{n}=\"{v:.0}\"")).collect::<Vec<_>>().join(" ")));
            }
        }
        if let Some((g, out, now, way)) = best {
            said += &format!("Words: an edge ran behind them (light to dark {was:.1} to 1), with {way} on shot {} it is {g:.1} to 1.\n", k + 1);
            (text, film) = (out, now);
        }
    }
    (text, said)
}

fn legible(text: String, path: &Path) -> (String, String) {
    let _rough = Small::on();
    let Some(film) = film::read(&text, path).ok().filter(|r| r.1.iter().all(|p| !p.error)).map(|r| r.0) else { return (text, String::new()) };
    let mut spots: Vec<(usize, usize)> = ["h1", "p"].iter().flat_map(|n| tags(&text, n)).filter(|t| value(&text[t.0..t.1], "class") == Some("word")).collect();
    spots.sort_unstable();
    let who: Vec<(usize, usize)> = film.scenes.iter().enumerate().flat_map(|(i, s)| s.nodes.iter().enumerate().filter(|(_, n)| matches!(n.kind, Kind::Text(_))).map(move |(j, _)| (i, j))).collect();
    if spots.is_empty() || spots.len() != who.len() {
        return (text, String::new());
    }
    let n = (film.end() / 0.5) as usize;
    let seen: Vec<_> = (0..n).into_par_iter().map_init(|| Canvas::new(&film), |c, k| behind(&film, c, k as f64 * 0.5 + 0.35, &who)).flatten().collect();
    let mut lines: Vec<(Rect, Vec<f64>)> = vec![(Rect::ZERO, vec![]); who.len()];
    for (id, r, l) in seen {
        let k = who.iter().position(|w| *w == id).unwrap_or(0);
        lines[k].0 = if lines[k].1.is_empty() { r } else { lines[k].0.union(r) };
        lines[k].1.extend(l);
    }
    let tone = |hex: &str| {
        let v = u32::from_str_radix(hex, 16).unwrap_or(0);
        luminance([16, 8, 0].map(|s| (v >> s & 255) as f64 / 255.0))
    };
    let weak = |ink: f64, all: &[f64]| {
        let mut r: Vec<f64> = all.iter().map(|b| (ink.max(*b) + 0.05) / (ink.min(*b) + 0.05)).collect();
        r.sort_by(f64::total_cmp);
        r.get(r.len() / 20).copied().unwrap_or(21.0)
    };
    let Some(at) = text.find("; color: #").map(|i| i + 10).filter(|i| text.len() > i + 6 && text[*i..i + 6].chars().all(|c| c.is_ascii_hexdigit())) else { return (text, String::new()) };
    let own = text[at..at + 6].to_string();
    let toward = |to: f64, k: f64| {
        let v = u32::from_str_radix(&own, 16).unwrap_or(0);
        [16, 8, 0].iter().map(|s| format!("{:02x}", ((v >> s & 255) as f64 * (1.0 - k) + to * k).round() as u8)).collect::<String>()
    };
    let (deep, pale) = (toward(0.0, if tone(&own) > 0.3 { 0.88 } else { 0.55 }), toward(255.0, 0.9));
    let inks = [own.as_str(), deep.as_str(), pale.as_str()];
    let worst = |ink: &str| lines.iter().map(|l| weak(tone(ink), &l.1)).fold(21.0, f64::min);
    if worst(&own) >= CLEAR {
        return (text, String::new());
    }
    let one = inks.iter().copied().max_by(|a, b| worst(a).total_cmp(&worst(b)).then(b.cmp(a))).unwrap_or(inks[0]);
    let (mut out, mut said) = (text.clone(), vec![]);
    let mut calm: Vec<(usize, Rect, String)> = vec![];
    for (k, t) in spots.iter().enumerate().rev() {
        let l = &lines[k];
        let ink = one;
        let least = weak(tone(ink), &l.1);
        if ink != own {
            let tag = &text[t.0..t.1];
            let style = value(tag, "style").map_or(String::new(), |s| format!("{s}; "));
            out = swap(&out, *t, &put(tag, "style", &format!("{style}color: #{ink}")));
        }
        if least < FAINT {
            calm.push((t.0, l.0, if tone(ink) > 0.4 { "0, 0, 0" } else { "255, 255, 255" }.into()));
        }
        said.push(format!("line {} #{ink}{}", k + 1, if least < FAINT { " on a calmed ground" } else { "" }));
    }
    if let Some(first) = spots.first().map(|s| s.0).filter(|_| !calm.is_empty()) {
        let r = calm.iter().map(|c| c.1).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        let (h, pad) = (film.h as f64, r.height() * 0.45);
        let (a, b) = ((r.y0 - pad).max(0.0), (r.y1 + pad).min(h));
        let shade = &calm[0].2;
        let ends = if a <= h * 0.12 { format!("rgba({shade}, 0.5) 0%, rgba({shade}, 0.45) 60%, rgba({shade}, 0) 100%") } else if b >= h * 0.88 { format!("rgba({shade}, 0) 0%, rgba({shade}, 0.45) 40%, rgba({shade}, 0.5) 100%") } else { format!("rgba({shade}, 0) 0%, rgba({shade}, 0.45) 30%, rgba({shade}, 0.45) 70%, rgba({shade}, 0) 100%") };
        let (a, b) = (if a <= h * 0.12 { 0.0 } else { a }, if b >= h * 0.88 { h } else { b });
        let line = out[..first].rfind('\n').map_or(first, |i| i + 1);
        out.insert_str(line, &format!("    <div id=\"calm\" style=\"position: absolute; left: 0px; top: {:.0}px; width: {}px; height: {:.0}px; background: linear-gradient(180deg, {ends})\"></div>\n", a, film.w, b - a));
    }
    said.reverse();
    (out, format!("Words: #{own} fell to contrast {:.1} on what passes behind it, so {}.\n", worst(&own), said.join(", ")))
}

fn flat(text: String) -> (String, String) {
    let done = || {
        let end = text.find("<ending")?;
        let svg = tags(&text, "svg").into_iter().find(|t| t.0 > end)?;
        let thing = tags(&text, "thing").into_iter().find(|t| t.0 > svg.0)?;
        let name = value(&text[thing.0..thing.1], "name")?.to_string();
        let id = tags(&text[..end], "thing").into_iter().map(|t| &text[t.0..t.1]).find(|t| value(t, "name") == Some(&name)).and_then(|t| value(t, "id"))?.to_string();
        let out = swap(&text, svg, &put(&text[svg.0..svg.1], "join", &format!("#{id}")));
        let close = tags(&out, "scene").into_iter().rfind(|t| t.0 < end)?;
        let out = swap(&out, close, &put(&out[close.0..close.1], "enter", "cut"));
        Some((out, format!("The {id} goes on into the close: join=\"#{id}\" there takes it over from where it stands. alive=\"yes\" on <film> brings a large drawing slowly closer while nothing else moves.\n")))
    };
    done().unwrap_or((text.clone(), String::new()))
}

fn flow(text: &str, long: f64) -> String {
    let mut out = text.to_string();
    let n = tags(text, "shot").len();
    let mut end: Option<f64> = None;
    for k in 0..n {
        let all = tags(&out, "shot");
        let at = |k: usize, name: &str, d: f64| all.get(k).and_then(|t| value(&out[t.0..t.1], name)).and_then(|v| v.trim_end_matches('s').parse::<f64>().ok()).unwrap_or(d);
        let tag = out[all[k].0..all[k].1].to_string();
        let angle = value(&tag, "angle").and_then(|v| v.parse::<f64>().ok());
        let turns = value(&tag, "by").is_some() && !matches!(value(&tag, "move"), None | Some("rise" | "lower"));
        if let (Some(e), Some(a), true) = (end, angle, turns) {
            let lasts = if k + 1 < n { at(k + 1, "at", long) + at(k + 1, "time", 1.2) } else { long } - at(k, "at", 0.0);
            let slow = at(k, "drift", if k + 1 < n { DRIFT } else { DRIFT / 2.0 }) * lasts;
            let way = if e < a { -1.0 } else { 1.0 };
            let by = way * ((e - a).abs() - slow).clamp(14.0, 45.0);
            out = swap(&out, all[k], &put(&tag, "by", &format!("{by:.0}")));
        }
        end = angle;
    }
    out
}

fn solid(text: String, path: &Path) -> (String, String) {
    let read = |s: &str| film::read(s, path).ok().filter(|r| r.1.iter().all(|p| !p.error)).map(|r| r.0);
    let shots = |s: &str| tags(s, "shot");
    let _rough = Small::on();
    let Some(film) = read(&text).filter(|_| !shots(&text).is_empty()) else { return (text, String::new()) };
    let was = state(&film);
    let text = flow(&text, film.dur);
    let first = shots(&text)[0];
    let tag = text[first.0..first.1].to_string();
    let num = |k: &str, d: f64| value(&tag, k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(d);
    let (by, angle, how) = (num("by", 14.0).abs(), num("angle", 0.0), value(&tag, "move").unwrap_or(""));
    let turns = !matches!(how, "rise" | "lower" | "");
    let side = if angle > 0.0 { -1.0 } else { 1.0 };
    let ends = shots(&text).get(1).and_then(|t| value(&text[t.0..t.1], "at")).and_then(|v| v.trim_end_matches('s').parse::<f64>().ok()).unwrap_or(film.dur);
    let mut best: Option<(String, f64, f64)> = None;
    let mut to = by;
    for _ in 0..4 {
        let mut new = put(&tag, "by", &format!("{:.0}", if turns { to * side } else { to }));
        if ends > OVER + 0.6 && value(&tag, "over").is_none() {
            new = put(&new, "over", &format!("{OVER}s"));
        }
        let out = swap(&text, first, &new);
        let Some(now) = read(&out).map(|f| state(&f)) else { break };
        let safe = now.words <= was.words + 0.02 && now.whole >= was.whole.min(0.98) - 0.02 && now.large >= was.large * 0.8;
        let better = best.as_ref().is_none_or(|b| if now.first >= GOAL { b.1 < GOAL || to < b.2 } else { now.first > b.1 });
        if safe && better && (now.first <= MOST || to <= by) {
            best = Some((out, now.first, to));
        }
        let next = if !safe || now.first > MOST { (to * 0.7).max(by) } else if now.first < GOAL { (to * (GOAL * 1.12 / now.first.max(0.03)).clamp(1.25, 2.6)).min(FAR) } else { break };
        if (next - to).abs() < 1.5 {
            break;
        }
        to = next;
    }
    let best = best.map_or((text, was.first), |b| (b.0, b.1));
    let mut text = best.0;
    let mut seen = read(&text).map_or(vec![], |f| quarters(&f, 0));
    let mut all = steps(&seen);
    for _ in 0..2 {
        let still = quiet(&all, film.end() - 1.5);
        if still.is_empty() {
            break;
        }
        let list = shots(&text);
        let from = |k: usize| list.get(k).map_or(film.dur, |t| value(&text[t.0..t.1], "at").and_then(|v| v.trim_end_matches('s').parse().ok()).unwrap_or(0.0));
        let raised = |skip: usize| {
            let mut out = text.clone();
            let mut same = 0;
            for (k, t) in list.iter().enumerate().skip(skip).rev().filter(|(k, _)| still.iter().any(|s| s.0 < from(*k + 1) && s.1 > from(*k))) {
                let had: f64 = value(&text[t.0..t.1], "drift").and_then(|v| v.parse().ok()).unwrap_or(DRIFT);
                out = swap(&out, *t, &put(&text[t.0..t.1], "drift", &format!("{}", had + 2.0)));
                same = (from(k) / STEP).floor() as usize;
            }
            let film = read(&out).filter(|f| out != text && covered(f) <= was.words + 0.02)?;
            let calm = |v: f64| v <= (all.first().copied().unwrap_or(0.0) + 0.02).max(CALM);
            if same < 2 && !calm(opening(&film)) {
                return None;
            }
            let same = same.min(seen.len());
            let now: Vec<_> = seen[..same].iter().cloned().chain(quarters(&film, same)).collect();
            Some((out, now))
        };
        let Some(next) = raised(0).or_else(|| raised(1)) else { break };
        (text, seen) = next;
        all = steps(&seen);
    }
    let opens = all.first().copied().unwrap_or(best.1);
    let said = format!("Movement: {} of the picture changes in the first quarter second{}, {} on average before the close. alive=\"yes\" on <film> keeps every camera turning {DRIFT}° a second; drift=\"0\" on a <shot> stands still.\n", share(opens), if opens > was.first + 0.005 { format!(" ({} before the first <shot> was given more way)", share(was.first)) } else { String::new() }, share(all.iter().take(all.len().saturating_sub(6)).sum::<f64>() / all.len().saturating_sub(6).max(1) as f64));
    (text, said)
}

pub fn boxes_of(world: &crate::world::World, frames: usize, fps: f64, w: usize, h: usize) -> Vec<Vec<[f32; 4]>> {
    if !crate::clip::rough() {
        return crate::world::spots(world, frames, fps, w, h);
    }
    let few: Vec<Vec<[f32; 4]>> = (0..frames.div_ceil(ROUGH)).into_par_iter().map(|k| world.spots((k * ROUGH) as f64 / fps, w, h)).collect();
    (0..frames).map(|i| few[i / ROUGH].clone()).collect()
}

pub fn effort_of(world: &crate::world::World, long: f64) -> Vec<f32> {
    if crate::clip::rough() && world.lead().is_some() { vec![0.0; world.names().len()] } else { world.effort(long) }
}
