use crate::{film::{Film, Kind, Problem}, tell::{Key, Seen, Track}};
use std::collections::BTreeSet;

struct Touch {
    t: f64,
    drop: f64,
    rise: f64,
    before: f64,
    after: f64,
    rest: f64,
    top: f64,
    sharp: bool,
    whole: bool,
    thrown: bool,
    push: Option<String>,
}

impl Touch {
    fn gains(&self) -> bool {
        self.sharp && self.whole && self.thrown && self.rest < 0.2 && self.top - self.t - self.rest > 0.06 && self.push.is_none() && self.rise > self.drop * 1.05 && self.after > self.before * 1.03
    }
}

struct Hop {
    who: String,
    scene: usize,
    unit: &'static str,
    touches: Vec<Touch>,
}

fn turns(y: &[f64], least: f64) -> Vec<(usize, bool)> {
    let mut out: Vec<(usize, bool)> = vec![];
    let (mut hi, mut lo, mut up) = (0, 0, None);
    for i in 1..y.len() {
        if y[i] > y[hi] {
            hi = i;
        }
        if y[i] < y[lo] {
            lo = i;
        }
        if up != Some(false) && y[hi] - y[i] > least {
            out.push((hi, true));
            (up, lo) = (Some(false), i);
        } else if up != Some(true) && y[i] - y[lo] > least {
            out.push((lo, false));
            (up, hi) = (Some(true), i);
        }
    }
    match up {
        Some(true) => out.push((hi, true)),
        Some(false) => out.push((lo, false)),
        None => {}
    }
    out
}

fn touches(t: &[f64], y: &[f64], least: f64) -> Vec<Touch> {
    let all = turns(y, least);
    let step = if t.len() > 1 { t[1] - t[0] } else { 1.0 };
    let m = ((0.025 / step).round() as usize).max(1);
    let quick = |a: usize, b: usize| (a..b).map(|i| (y[i + 1] - y[i]).abs() / step).fold(0.0, f64::max);
    let mut out = vec![];
    for w in all.windows(3).filter(|w| !w[1].1) {
        let (a, l, b) = (w[0].0, w[1].0, w[2].0);
        let (drop, rise) = (y[a] - y[l], y[b] - y[l]);
        let near = y[l] + drop.min(rise) * 0.02;
        let i0 = (a..=l).rev().take_while(|i| y[*i] <= near).last().unwrap_or(l);
        let i1 = (l..=b).take_while(|i| y[*i] <= near).last().unwrap_or(l);
        let (p, q) = (i0.saturating_sub(m).max(a), (i1 + m).min(b));
        let before = (y[p] - y[i0]) / ((i0 - p).max(1) as f64 * step);
        let after = (y[q] - y[i1]) / ((q - i1).max(1) as f64 * step);
        let (most, back) = (quick(a, i0), quick(i1, b));
        out.push(Touch { t: t[i0], drop, rise, before, after, rest: t[i1] - t[i0], top: t[b], sharp: before > most * 0.5 && after > back * 0.5, whole: b + 1 < y.len() || quick(b.saturating_sub(m).max(i1), b) < back * 0.4, thrown: after > back * 0.8, push: None });
    }
    for i in 1..out.len() {
        let before: f64 = out[i - 1].rise;
        if (out[i].drop - before).abs() < before * 0.03 {
            out[i].drop = before;
        }
    }
    out
}

fn runs(seen: &[Seen], step: f64, side: f64) -> Vec<&[Seen]> {
    let mut out = vec![];
    let mut from = 0;
    for i in 1..=seen.len() {
        let torn = i == seen.len() || seen[i].t - seen[i - 1].t > step * 1.5 || (seen[i].r.center() - seen[i - 1].r.center()).hypot() > side * 0.12 * (step * 120.0).max(1.0);
        if torn {
            if i - from > 4 {
                out.push(&seen[from..i]);
            }
            from = i;
        }
    }
    out
}

fn heights(seen: &[Seen]) -> Vec<f64> {
    let (lo, hi) = seen.iter().fold((f64::MAX, f64::MIN), |(a, b), s| (a.min(s.turn), b.max(s.turn)));
    seen.iter().map(|s| if hi - lo > 2.0 { -s.r.center().y } else { -s.r.y1 }).collect()
}

fn pusher(all: &[Track], me: Key, touch: &Touch, side: f64) -> Option<String> {
    let at = |s: &[Seen], t: f64| s.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).copied().filter(|x| (x.t - t).abs() < 0.03);
    let own = &all.iter().find(|x| x.0 == me)?.2;
    let (t, end) = (touch.t, touch.t + touch.rest);
    let here = at(own, t)?;
    let gone = (at(own, end + 0.06)?.r.center() - at(own, end)?.r.center(), here.r.center() - at(own, t - 0.06)?.r.center());
    all.iter().filter(|x| x.0 != me && x.0.0 == me.0).find_map(|(_, who, s)| {
        let (a, b, c, d) = (at(s, t - 0.06)?, at(s, t)?, at(s, end)?, at(s, end + 0.06)?);
        let (before, after) = (b.r.center() - a.r.center(), d.r.center() - c.r.center());
        let with = (after - gone.0).hypot() < gone.0.hypot() * 0.3 && (before - gone.1).hypot() < gone.1.hypot() * 0.3;
        let moves = before.hypot().max(after.hypot()) > side * 0.008;
        let close = b.r.inflate(side * 0.02, side * 0.02).intersect(here.r).area() > 0.0 && b.r.area() < side * side * 0.6;
        (moves && close && !with && b.o > 0.1).then(|| who.clone())
    })
}

fn hops(film: &Film) -> Vec<Hop> {
    let side = (film.w as f64).min(film.h as f64);
    let least = side * 0.04;
    let mut out = vec![];
    let coarse = 1.0 / 30.0;
    let first = crate::tell::tracks(film, coarse, 0.0, film.end(), None);
    let mut fine: BTreeSet<Key> = BTreeSet::new();
    let (mut from, mut to) = (f64::MAX, 0.0f64);
    for (key, _, seen) in &first {
        for r in runs(seen, coarse, side) {
            let y = heights(r);
            if turns(&y, least * 0.8).windows(3).any(|w| !w[1].1) {
                fine.insert(*key);
                (from, to) = (from.min(r[0].t), to.max(r[r.len() - 1].t + coarse));
            }
        }
    }
    if !fine.is_empty() {
        let step = 1.0 / 120.0;
        for (key, who, seen) in crate::tell::tracks(film, step, from, to.min(film.end()), Some(&fine)) {
            let start = film.scenes[key.0].start;
            let falls: Vec<f64> = film.falls.iter().filter(|f| f.0 == key.0).flat_map(|f| f.1.events.iter().map(|e| start + e.at)).collect();
            let mut all = vec![];
            for r in runs(&seen, step, side) {
                let t: Vec<f64> = r.iter().map(|s| s.t).collect();
                all.extend(touches(&t, &heights(r), least));
            }
            if all.is_empty() || all.iter().any(|x| falls.iter().any(|f| (f - x.t).abs() < 0.05)) {
                continue;
            }
            all.iter_mut().filter(|x| x.sharp).for_each(|x| x.push = pusher(&first, key, x, side));
            out.push(Hop { who, scene: key.0, unit: "px", touches: all });
        }
    }
    for (i, s) in film.scenes.iter().enumerate() {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(p), .. }) = &n.kind else { continue };
            let times: Vec<f64> = (0..(film.reads(s) * 120.0) as usize).map(|k| k as f64 / 120.0).collect();
            let held = p.world.get();
            for (who, y, on) in held.as_ref().as_ref().map_or(vec![], |w| w.climbs(&times)) {
                let kept: Vec<usize> = (0..times.len()).filter(|k| on[*k]).collect();
                let (t, y): (Vec<f64>, Vec<f64>) = kept.iter().map(|k| (s.start + times[*k], y[*k])).unzip();
                let all = if y.len() > 4 { touches(&t, &y, 0.08) } else { vec![] };
                if !all.is_empty() {
                    out.push(Hop { who, scene: i, unit: "units", touches: all });
                }
            }
        }
    }
    let mut one: Vec<(Hop, usize)> = vec![];
    for h in out {
        let same = |a: &Hop| a.scene == h.scene && a.unit == h.unit && a.touches.len() == h.touches.len() && a.touches.iter().zip(&h.touches).all(|(a, b)| (a.t - b.t).abs() < 0.02 && (a.rise - b.rise).abs() <= a.rise * 0.1);
        match one.iter_mut().find(|o| same(&o.0)) {
            Some(o) => o.1 += 1,
            None => one.push((h, 0)),
        }
    }
    one.into_iter().map(|(mut h, n)| {
        if n > 0 {
            h.who = format!("{} (and {n} more with it)", h.who);
        }
        h
    }).collect()
}

fn far(v: f64, unit: &str) -> String {
    if unit == "px" { format!("{v:.0} px") } else { format!("{v:.2}") }
}

fn limit(h: &Hop, i: usize) -> String {
    let t = &h.touches[i];
    let keep = i.checked_sub(1).map(|k| &h.touches[k]).filter(|p| p.sharp && !p.gains() && p.drop > 0.0).map(|p| p.rise / p.drop).filter(|k| (0.05..0.97).contains(k));
    format!("at most {}{}", far(t.drop, h.unit), keep.map_or(String::new(), |k| format!(", and {} to keep the share of the bounce before", far(t.drop * k, h.unit))))
}

pub fn tell(film: &Film) -> String {
    let all = hops(film);
    let mut out = String::new();
    for h in all.iter().take(12) {
        let mut line = format!("  {}  ", h.who);
        let soft = h.touches.iter().all(|t| !t.sharp);
        if soft && h.touches.len() > 2 {
            let t = &h.touches[0];
            let gap = (h.touches[h.touches.len() - 1].t - t.t) / (h.touches.len() - 1) as f64;
            out += &format!("{line}up and down softly {} times, about {} each, every {gap:.2} s from {:.2} s\n", h.touches.len(), far(t.drop, h.unit), t.t);
            continue;
        }
        for (i, t) in h.touches.iter().take(6).enumerate() {
            if i == 0 {
                line += &format!("down {}", far(t.drop, h.unit));
            }
            let speed = |v: f64| if h.unit == "px" { format!("{v:.0}") } else { format!("{v:.1}") };
            line += &if t.sharp { format!(", touches at {:.2} s ({} {}/s down, {} up)", t.t, speed(t.before), h.unit, speed(t.after)) } else { format!(", turns softly at {:.2} s", t.t) };
            if t.rest >= 0.2 {
                line += &format!(", rests {:.2} s", t.rest);
            }
            line += &format!(", up {} to its top at {:.2} s", far(t.rise, h.unit), t.top);
            if let Some(p) = &t.push {
                line += &format!(" ({p} moves against it)");
            }
            if t.gains() {
                line += &format!(": HIGHER than it came down, and nothing pushes it. Make it {}", limit(h, i));
            }
        }
        if h.touches.len() > 6 {
            line += &format!(", and {} more", h.touches.len() - 6);
        }
        out += &format!("{line}\n");
    }
    if out.is_empty() { out } else { format!("\nUp and down again (heights in px, in a world in units; times in the film):\n{out}{}", if all.len() > 12 { format!("  and {} more things\n", all.len() - 12) } else { String::new() }) }
}

pub fn check(film: &Film) -> Vec<Problem> {
    let mut out = vec![];
    for h in hops(film) {
        let Some(i) = h.touches.iter().position(Touch::gains) else { continue };
        let t = &h.touches[i];
        out.push(Problem {
            error: false,
            code: "bounce",
            text: format!("{} comes down {} and jumps back {} at {:.2} s, higher than it fell, and nothing pushes it. A bounce loses height: make it {}, or let the engine work it out with lands=\"{:.2}s\"", h.who, far(t.drop, h.unit), far(t.rise, h.unit), t.t, limit(&h, i), h.touches[0].t - film.scenes[h.scene].start),
            place: film.scenes[h.scene].id.clone(),
            time: Some((t.t, t.top)),
        });
    }
    out
}
