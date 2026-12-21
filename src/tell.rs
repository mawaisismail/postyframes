use crate::{draw, film::{Enter, Film, Kind}};
use vello_cpu::kurbo::Rect;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Seen {
    t: f64,
    r: Rect,
    o: f64,
    turn: f64,
}

struct Line {
    from: f64,
    to: f64,
    who: String,
    what: String,
    fade: bool,
    enter: bool,
    sig: String,
}

fn span(a: f64, b: f64) -> String {
    format!("{a:5.2}–{b:.2}s")
}

fn way(dx: f64, dy: f64) -> String {
    let mut out = vec![];
    if dx.abs() >= 8.0 {
        out.push(format!("{:.0} px {}", dx.abs(), if dx > 0.0 { "right" } else { "left" }));
    }
    if dy.abs() >= 8.0 {
        out.push(format!("{:.0} px {}", dy.abs(), if dy > 0.0 { "down" } else { "up" }));
    }
    out.join(" and ")
}

thread_local! {
    pub static ENTERS: std::cell::RefCell<Vec<(f64, f64, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn tell(film: &Film) -> String {
    let step = (2.0 / film.fps as f64).max(1.0 / 20.0);
    let side = (film.w as f64).min(film.h as f64);
    let count = (film.dur / step).ceil() as usize;
    let mut all: BTreeMap<(usize, usize, i64), (String, Vec<Seen>)> = BTreeMap::new();
    draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
    for k in 0..count {
        let t = (k as f64 * step).min(film.dur - 0.001);
        let shot = draw::shot(film, t);
        for f in &shot.facts {
            let n = &film.scenes[f.scene].nodes[f.node];
            match &n.kind {
                Kind::Drawing(d) => {
                    let mut here: BTreeMap<i64, (Rect, f64, f64)> = BTreeMap::new();
                    for (i, r, o, turn) in &f.parts {
                        let key = d.pieces[*i].groups.last().map_or(-(*i as i64) - 1, |g| *g as i64);
                        here.entry(key).and_modify(|e| *e = (e.0.union(*r), e.1.max(*o), e.2)).or_insert((*r, *o, *turn));
                    }
                    for (key, (r, o, turn)) in here {
                        let e = all.entry((f.scene, f.node, key)).or_insert_with(|| {
                            let word = d.pieces.iter().enumerate().find(|(i, p)| p.word.is_some() && p.groups.last().map_or(-(*i as i64) - 1, |g| *g as i64) == key).and_then(|p| p.1.word.as_ref()).map_or(String::new(), |w| format!(" \"{}\"", w.0));
                            let name = if key >= 0 { d.groups[key as usize].name.clone() } else { "shape".to_string() };
                            (format!("{} › {name}{word}", n.label), vec![])
                        });
                        e.1.push(Seen { t, r, o, turn });
                    }
                }
                Kind::Box if n.moves.is_empty() && n.flight.is_none() => {}
                _ => {
                    if f.opacity <= 0.02 {
                        continue;
                    }
                    let apart = matches!(&n.kind, Kind::Text(x) if x.split) && f.ink.len() > 1;
                    let r = if apart { f.ink[0] } else { f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect) };
                    let who = if apart { format!("{}, letter by letter", n.label) } else { n.label.clone() };
                    all.entry((f.scene, f.node, 0)).or_insert_with(|| (who, vec![])).1.push(Seen { t, r, o: f.opacity, turn: f.turn });
                }
            }
        }
    }
    draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut lines: Vec<Line> = vec![];
    let mut busy = vec![false; count + 1];
    for ((scene, _, _), (who, seen)) in &all {
        let s = &film.scenes[*scene];
        let (start, end) = (s.start, (s.start + s.dur).min(film.dur));
        let changed = |a: &Seen, b: &Seen| {
            let far = (b.r.center() - a.r.center()).hypot() > side * 0.002;
            let size = (b.r.width() - a.r.width()).abs() > a.r.width().max(4.0) * 0.012 || (b.r.height() - a.r.height()).abs() > a.r.height().max(4.0) * 0.012;
            far || size || (b.turn - a.turn).abs() > 1.0 || (b.o - a.o).abs() > 0.02
        };
        let mut runs: Vec<(usize, usize)> = vec![];
        for i in 1..seen.len() {
            if seen[i].t - seen[i - 1].t > step * 1.5 || !changed(&seen[i - 1], &seen[i]) {
                continue;
            }
            match runs.last_mut() {
                Some(r) if i - r.1 <= 2 => r.1 = i,
                _ => runs.push((i - 1, i)),
            }
        }
        let first = seen[0];
        let last = seen[seen.len() - 1];
        if runs.first().is_none_or(|r| r.0 > 0) && first.t > start + step * 1.5 {
            lines.push(Line { from: first.t, to: first.t, who: who.clone(), what: "appears at once, with no movement".into(), fade: false, enter: true, sig: String::new() });
            ENTERS.with_borrow_mut(|e| e.push((first.t, first.t, 3)));
        }
        for (a, b) in &runs {
            let (x, y) = (seen[*a], seen[*b]);
            for k in (x.t / step).round() as usize..=((y.t / step).round() as usize).min(count) {
                busy[k] = true;
            }
            let mut what = vec![];
            let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
            let out_of = |r: Rect| r.intersect(frame).area() < r.area().max(1.0) * 0.1;
            let enters = (*a == 0 && (x.t > start + step * 1.5 || x.o < 0.5)) || (out_of(x.r) && !out_of(y.r));
            let leaves = (*b == seen.len() - 1 && y.t < end - step * 2.5) || (out_of(y.r) && !out_of(x.r)) || (y.o < 0.05 && x.o > 0.5);
            let v = y.r.center() - x.r.center();
            let long = v.hypot();
            let path: f64 = (*a..*b).map(|i| (seen[i + 1].r.center() - seen[i].r.center()).hypot()).sum();
            if long > side * 0.01 {
                let past = (*a..=*b).any(|i| (seen[i].r.center() - x.r.center()).dot(v) / long > long * 1.03);
                what.push(format!("moves {}{}", way(v.x, v.y), if past { ", goes past and comes back" } else if path > long * 1.25 { ", not in a straight line" } else { "" }));
            } else if path > side * 0.03 {
                what.push(format!("shakes or bounces in place ({path:.0} px of travel)"));
            }
            let grow = (y.r.width() * y.r.height()).max(1.0).sqrt() / (x.r.width() * x.r.height()).max(1.0).sqrt();
            let turned: f64 = (*a..*b).map(|i| {
                let d = seen[i + 1].turn - seen[i].turn;
                d - 360.0 * (d / 360.0).round()
            }).sum();
            let swung = (*a..*b).map(|i| (seen[i + 1].turn - seen[i].turn).abs()).fold(0.0, f64::max);
            if turned.abs() > 3.0 {
                what.push(format!("turns {:.0}°", turned));
            } else if swung > 2.0 {
                what.push("swings and comes to rest".into());
            } else if grow > 1.08 && x.r.width().min(x.r.height()) < 3.0 {
                what.push("opens up from nothing".into());
            } else if grow > 1.08 {
                what.push(format!("grows ×{grow:.1}"));
            } else if grow < 0.92 {
                what.push(format!("shrinks ×{grow:.1}"));
            }
            let fade = if y.o - x.o > 0.1 { Some("fades in") } else if x.o - y.o > 0.1 { Some("fades out") } else { None };
            let only = what.is_empty() && fade.is_some();
            if let Some(f) = fade {
                what.push(if only { format!("only {f}") } else { f.to_string() });
            }
            if what.is_empty() {
                what.push("changes a little".into());
            }
            if enters {
                let kind = if only { 0 } else if what.iter().any(|w| w.starts_with("grows") || w.starts_with("opens")) { 2 } else { 1 };
                ENTERS.with_borrow_mut(|e| e.push((x.t, y.t, kind)));
            }
            let lead = if enters { "enters: " } else if leaves { "leaves: " } else { "" };
            let aim = if long <= side * 0.01 { "in place" } else if v.x.abs() > v.y.abs() { if v.x > 0.0 { "right" } else { "left" } } else if v.y > 0.0 { "down" } else { "up" };
            let sig = if who.contains('"') || !who.contains(" › ") { String::new() } else { format!("{}|{lead}move {aim}{}{}", who.split(" › ").next().unwrap_or(""), if turned.abs() > 3.0 { ", turning" } else { "" }, fade.map_or(String::new(), |f| format!(", {f}"))) };
            lines.push(Line { from: x.t, to: y.t, who: who.clone(), what: format!("{lead}{}", what.join(", ")), fade: only, enter: enters, sig });
        }
        if runs.last().is_none_or(|r| r.1 < seen.len() - 1) && last.t < end - step * 2.5 {
            lines.push(Line { from: last.t, to: last.t, who: who.clone(), what: "is gone at once, with no movement".into(), fade: false, enter: false, sig: String::new() });
        }
    }
    for (i, s) in film.scenes.iter().enumerate().filter(|(i, _)| *i > 0) {
        let how = if s.enter == Enter::Cut { "a cut".to_string() } else { format!("{:?} over {:.1} s", s.enter, s.over).to_lowercase() };
        lines.push(Line { from: s.start, to: s.start + s.over, who: format!("scene {} ({})", i + 1, s.id), what: format!("arrives with {how}"), fade: false, enter: false, sig: String::new() });
        if s.enter != Enter::Cut {
            for k in (s.start / step) as usize..=(((s.start + s.over) / step) as usize).min(count) {
                busy[k] = true;
            }
        }
    }
    let enters = lines.iter().filter(|l| l.enter).count();
    let fades = lines.iter().filter(|l| l.enter && l.fade).count();
    let cuts = lines.iter().filter(|l| l.what.starts_with("appears at once")).count();
    lines.sort_by(|a, b| a.sig.cmp(&b.sig).then(a.from.total_cmp(&b.from)));
    let mut packed: Vec<Line> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let mut j = i + 1;
        let mut to = lines[i].to;
        while !lines[i].sig.is_empty() && j < lines.len() && lines[j].sig == lines[i].sig && lines[j].from <= to + 0.5 {
            to = to.max(lines[j].to);
            j += 1;
        }
        if j - i >= 3 {
            let (base, what) = lines[i].sig.split_once('|').unwrap_or(("", ""));
            packed.push(Line { from: lines[i].from, to, who: format!("{base} › {} parts", j - i), what: what.replacen("move", "move", 1), fade: false, enter: false, sig: String::new() });
        } else {
            for l in &lines[i..j] {
                packed.push(Line { from: l.from, to: l.to, who: l.who.clone(), what: l.what.clone(), fade: l.fade, enter: l.enter, sig: String::new() });
            }
        }
        i = j;
    }
    let mut lines = packed;
    lines.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)));
    let mut out = String::new();
    let mut i = 0;
    let mut shown = 0;
    while i < lines.len() {
        let l = &lines[i];
        let stem = |w: &str| w.split(" \"").next().unwrap_or(w).to_string();
        let same = lines[i..].iter().take_while(|x| (x.from - l.from).abs() < step * 1.5 && (x.to - l.to).abs() < step * 2.5 && x.what.split(' ').take(2).eq(l.what.split(' ').take(2)) && stem(&x.who) == stem(&l.who)).count();
        if shown < 90 {
            let who = if same > 1 { format!("{} (and {} more like it)", l.who, same - 1) } else { l.who.clone() };
            out += &format!("{}  {who}  {}\n", if l.to - l.from < step / 2.0 { format!("{:5.2}s      ", l.from) } else { span(l.from, l.to) }, l.what);
            shown += 1;
        }
        i += same.max(1);
    }
    if shown == 90 && lines.len() > 90 {
        out += "… more movements follow, the list stops at 90 lines\n";
    }
    let mut still: Vec<(f64, f64)> = vec![];
    let mut k = 0;
    while k < count {
        if busy[k] {
            k += 1;
            continue;
        }
        let from = k;
        while k < count && !busy[k] {
            k += 1;
        }
        if (k - from) as f64 * step >= 1.0 {
            still.push((from as f64 * step, (k as f64 * step).min(film.dur)));
        }
    }
    let moving = busy.iter().take(count).filter(|b| **b).count() as f64 / count.max(1) as f64;
    out += &format!("\nSomething moves during {:.0}% of the film. {enters} things enter: {fades} only fade in, {cuts} appear with no movement.\n", moving * 100.0);
    if still.is_empty() {
        out += "No stretch of a second or more without movement.\n";
    } else {
        out += &format!("Nothing moves: {}.\n", still.iter().map(|s| format!("{:.1}–{:.1} s", s.0, s.1)).collect::<Vec<_>>().join(", "));
    }
    if enters >= 3 && (fades + cuts) * 2 > enters {
        out += "More than half of the entrances are fades or cuts. Give the main things a movement: motion=\"fall\", \"stamp\", \"settle\", \"gather\", or animation: rise, pop, from-left.\n";
    }
    out
}
