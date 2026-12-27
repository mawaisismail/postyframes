use crate::alive::{put, swap, value};
use crate::cause;
use crate::clip::Small;
use crate::film::{self, Film, Kind};
use std::collections::HashMap;
use std::path::Path;

const ROOM: f64 = 1.08;
const PROOFS: usize = 3;
const AWAY: f64 = 0.25;
const TILT: f64 = 12.0;
const MOST: usize = 60;
const RETRIES: [(bool, f64, f64, f64); 8] = [(true, 1.0, 1.2, 0.0), (true, 1.33, 1.0, 0.0), (true, 1.33, 0.88, 0.6), (false, 1.06, 1.0, 0.0), (true, 1.33, -1.0, 0.6), (true, 1.08, 1.0, 0.0), (false, 0.94, 1.0, 0.0), (true, 1.0, 1.4, 0.0)];

struct Drop {
    id: String,
    after: Option<(String, f64)>,
    at: f64,
    high: Option<f64>,
    push: [f64; 3],
}

fn worlds<T>(film: &Film, mut ask: impl FnMut(&crate::world::World, f64) -> Option<T>) -> Option<T> {
    film.scenes.iter().flat_map(|s| s.nodes.iter().map(move |n| (s, n))).find_map(|(s, n)| {
        let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { return None };
        spots.world.get().as_ref().as_ref().and_then(|w| ask(w, film.reads(s)))
    })
}

fn split(when: &str) -> (String, Option<f64>) {
    match when.trim().rsplit_once(char::is_whitespace) {
        Some((time, high)) if cause::parse(when).is_err() && high.parse::<f64>().is_ok() => (time.trim().to_string(), high.parse().ok()),
        _ => (when.trim().to_string(), None),
    }
}

fn lands(src: &str, id: &str) -> Option<(usize, usize)> {
    cause::scan(src).iter().find(|t| t.get(src, "id") == Some(id.trim_start_matches('#')) && t.get(src, "lands").is_some()).map(|t| (t.from, t.to))
}

pub fn at(src: &str, id: &str) -> Option<f64> {
    drops(src).into_iter().find(|d| d.id == id).map(|d| d.at)
}

fn without(tag: &str, key: &str) -> String {
    value(tag, key).map_or(tag.to_string(), |v| tag.replacen(&format!(" {key}=\"{v}\""), "", 1))
}

fn stood(src: &str, id: &str, at: f64) -> String {
    let words = format!("{id} lands");
    let mut out: String = src.lines().filter(|l| !(l.trim_start().starts_with("<expect") && l.contains(&words))).map(|l| format!("{l}\n")).collect();
    if let Some(p) = lands(&out, id) {
        out = swap(&out, p, &without(&out[p.0..p.1].to_string(), "lands"));
    }
    for t in cause::scan(&out).iter().rev() {
        for (key, a, b) in t.attrs.iter().rev() {
            let (when, high) = if key == "lands" { split(&out[*a..*b]) } else { (out[*a..*b].to_string(), None) };
            let Ok(w) = cause::parse(&when) else { continue };
            if w.id == id && w.what == cause::What::Lands {
                let time = cause::neat((at + w.add).max(0.0));
                let high = high.map_or(String::new(), |h| format!(" {}", cause::neat(h)));
                out.replace_range(*a..*b, &if t.name == "let" { time } else { format!("{time}s{high}") });
            }
        }
    }
    out
}

fn drops(src: &str) -> Vec<Drop> {
    let mut out: Vec<Drop> = vec![];
    for t in cause::scan(src) {
        let (Some(id), Some(when)) = (t.get(src, "id"), t.get(src, "lands")) else { continue };
        let (time, high) = split(when);
        let push = t.get(src, "push").map(|p| p.split_whitespace().filter_map(|v| v.parse().ok()).collect::<Vec<f64>>()).and_then(|v| v.try_into().ok()).unwrap_or([0.0; 3]);
        let said = cause::parse(&time).ok();
        let at = if said.is_some() { f64::NAN } else { time.trim_end_matches('s').parse().unwrap_or(f64::NAN) };
        if said.is_none() && at.is_nan() {
            continue;
        }
        out.push(Drop { id: format!("#{id}"), after: said.map(|w| if w.what == cause::What::Lands { (w.id, w.add) } else { (time.clone(), 0.0) }), at, high, push });
    }
    out
}

fn rested(src: &str, all: &[Drop]) -> Option<(String, HashMap<String, f64>)> {
    let mut out = src.to_string();
    let mut when: HashMap<String, f64> = all.iter().filter(|d| d.after.is_none()).map(|d| (d.id.clone(), d.at)).collect();
    for d in all.iter().filter(|d| d.after.as_ref().is_some_and(|a| a.0.contains(' '))) {
        let p = lands(&out, &d.id)?;
        let tag = without(&without(&out[p.0..p.1].to_string(), "lands"), "push");
        out = swap(&out, p, &put(&tag, "from", &d.after.as_ref()?.0));
    }
    for _ in 0..all.len() {
        for d in all.iter().filter(|d| d.after.is_some()) {
            if let Some((t, add)) = d.after.as_ref().and_then(|a| Some((*when.get(&a.0)?, a.1))) {
                when.entry(d.id.clone()).or_insert(t + add);
            }
        }
    }
    for d in all {
        if let Some(p) = lands(&out, &d.id) {
            out = swap(&out, p, &without(&out[p.0..p.1].to_string(), "push"));
            out = stood(&out, &d.id, *when.get(&d.id)?);
        }
    }
    Some((out, when))
}

fn at_rest(src: &str, all: &[Drop], path: &Path) -> Option<(Film, HashMap<String, f64>)> {
    let (out, mut when) = rested(src, all)?;
    let film = film::read(&out, path).ok().filter(|r| r.1.iter().all(|p| !p.error))?.0;
    for d in all.iter().filter(|d| !when.contains_key(&d.id)).map(|d| (d.id.clone(), d.after.clone())).collect::<Vec<_>>() {
        let words = d.1?.0;
        let t = film.causes.iter().find(|c| c.words == words)?.film;
        when.insert(d.0, t);
    }
    Some((film, when))
}

fn told(deeds: &[(String, String)], done: &[(String, bool)]) -> String {
    done.iter().map(|(name, stands)| {
        let said = deeds.iter().find(|d| d.0 == *name).map_or(String::new(), |d| format!("\"{}\": ", d.1));
        let did = if *stands { "stands there from the first picture and does not fall" } else { "comes in from the side in a low arc" };
        format!("Not as the brief says it: {said}{name} {did}, because a fall from above the picture does not fit before it lands. Give it a later lands with a height, like lands=\"1.8s 5\", or a wider <shot>.\n")
    }).collect()
}

fn shots(src: &str) -> Vec<(usize, usize)> {
    cause::scan(src).iter().filter(|t| t.name == "shot").map(|t| (t.from, t.to)).collect()
}

pub fn seen_at_rest(text: String, path: &Path, look: impl Fn(String, &Path) -> String) -> String {
    let all = drops(&text);
    let Some((rest, _)) = Some(&all).filter(|a| !a.is_empty()).and_then(|a| rested(&text, a)) else { return look(text, path) };
    let best = look(rest, path);
    let (from, to) = (shots(&best), shots(&text));
    if from.len() != to.len() {
        return text;
    }
    from.iter().zip(&to).rev().fold(text.clone(), |out, (a, b)| swap(&out, *b, &best[a.0..a.1].to_string()))
}

const WIDEN: f64 = 0.3;

fn widen(src: &str, land: impl Fn(&str) -> Option<f64>) -> Option<String> {
    let all = shots(src);
    let tag = |k: usize| all.get(k).map(|p| &src[p.0..p.1]);
    let on = |k: usize| tag(k).and_then(|t| value(t, "on")).map(|v| v.split_whitespace().map(|w| format!("#{w}")).collect::<Vec<_>>());
    let secs = |k: usize, key: &str| tag(k).and_then(|t| value(t, key)).and_then(|v| v.trim_end_matches('s').parse::<f64>().ok());
    let (first, second, time) = (on(0)?, on(1)?, secs(1, "time")?);
    if first.len() != 1 || !second.contains(&first[0]) || !(0.5..=0.7).contains(&time) {
        return None;
    }
    let due = second.iter().filter(|id| !first.contains(id)).filter_map(|id| land(id)).min_by(f64::total_cmp)?;
    let to = secs(2, "at").map_or(due - WIDEN, |t| (due - WIDEN).min(t - time)).max(0.5);
    let to = (to * 100.0).round() / 100.0;
    (secs(1, "at")? != to).then(|| swap(src, all[1], &put(tag(1).unwrap_or(""), "at", &format!("{}s", cause::neat(to)))))
}

const OPENING: f64 = 0.5;

fn timed(clause: &str) -> Option<f64> {
    let all: Vec<String> = clause.split(|c: char| c.is_whitespace() || c == ',' || c == ':').filter(|w| !w.is_empty()).map(|w| w.trim_end_matches('.').to_lowercase()).collect();
    (1..all.len()).filter(|&i| matches!(all[i - 1].as_str(), "at" | "after")).find_map(|i| match all[i].strip_suffix('s') {
        Some(n) => n.parse().ok(),
        None => all.get(i + 1).filter(|w| matches!(w.as_str(), "s" | "sec" | "second" | "seconds")).and_then(|_| all[i].parse().ok()),
    })
}

fn clocks(deeds: &[(String, String)]) -> impl Iterator<Item = (&str, f64, bool)> {
    deeds.iter().filter_map(|(id, said)| {
        let low = said.to_lowercase();
        let has = |all: &[&str]| low.split(|c: char| !c.is_alphabetic()).any(|w| all.contains(&w));
        let lands = has(&["land", "lands", "landing"]);
        (lands || has(&["drop", "drops", "fall", "falls", "dropping", "falling"])).then_some(())?;
        Some((id.as_str(), timed(said)?, lands))
    })
}

fn clocked(text: String, deeds: &[(String, String)]) -> (String, String) {
    let (mut out, mut told) = (text, String::new());
    for (id, at, landing) in clocks(deeds) {
        let Some(d) = drops(&out).into_iter().find(|d| d.id == id) else { continue };
        let Some(p) = lands(&out, id) else { continue };
        let fall = (2.0 * d.high.unwrap_or(crate::physics::usual(9.81)) / 9.81).sqrt();
        let to = if landing { at } else { at + fall };
        let high = d.high.map_or(String::new(), |h| format!(" {}", cause::neat(h)));
        out = swap(&out, p, &put(&out[p.0..p.1], "lands", &format!("{}s{high}", cause::neat(to))));
        told += &format!("{id} starts to fall at {} s and lands at {} s: the brief gives {} s for the {}.\n", cause::neat((to - fall).max(0.0)), cause::neat(to), cause::neat(at), if landing { "landing" } else { "start of the fall" });
    }
    (out, told)
}

fn begun(text: &str, all: &[Drop], film: &Film, when: &HashMap<String, f64>, deeds: &[(String, String)]) -> Option<(String, String)> {
    let first = all.iter().filter(|d| d.after.is_none() && d.push == [0.0; 3]).min_by(|a, b| a.at.total_cmp(&b.at)).filter(|d| when.values().all(|t| *t >= d.at) && d.at < 1.6)?;
    if clocks(deeds).any(|c| c.0 == first.id) {
        return None;
    }
    let (to, high) = worlds(film, |w, _| w.already(&first.id, w.landed(&first.id).map_or(0.0, |t| t + 0.05), film.w as usize, film.h as usize))?;
    let mut out = text.to_string();
    for d in all {
        let Some(p) = lands(&out, &d.id) else { continue };
        let tag = out[p.0..p.1].to_string();
        if d.id == first.id {
            out = swap(&out, p, &put(&tag, "lands", &format!("{}s {}", cause::neat(to), cause::neat(high))));
        } else if let Some((_, add)) = d.after.as_ref().filter(|a| a.0 == first.id) {
            let high = d.high.map_or(String::new(), |h| format!(" {}", cause::neat(h)));
            out = swap(&out, p, &put(&tag, "lands", &format!("{} lands + {}s{high}", first.id, cause::neat(add + first.at - to))));
        }
    }
    Some((out, first.id.clone()))
}

pub fn raise(text: String, deeds: &[(String, String)], done: &mut Vec<(String, bool)>, path: &Path) -> String {
    if !text.contains(" lands=\"") {
        return text;
    }
    let _rough = Small::on();
    let text = clocked(text, deeds).0;
    let all = drops(&text);
    let Some((film, mut when)) = at_rest(&text, &all, path) else { return text };
    let (text, all) = match begun(&text, &all, &film, &when, deeds) {
        Some((now, first)) => {
            let all = drops(&now);
            when.extend(all.iter().filter(|d| d.id == first).map(|d| (d.id.clone(), d.at)));
            let start = when.get(&first).copied().unwrap_or(0.0);
            when.extend(all.iter().filter_map(|d| Some((d.id.clone(), start + d.after.as_ref().filter(|a| a.0 == first)?.1))));
            (now, all)
        }
        None => (text, all),
    };
    let (text, film) = match widen(&text, |id| when.get(id).copied()).and_then(|now| Some((at_rest(&now, &all, path)?.0, now))) {
        Some((film, now)) => (now, film),
        None => (text, film),
    };
    placed(text, &all, &film, &when, None, done)
}

fn placed(text: String, all: &[Drop], film: &Film, when: &HashMap<String, f64>, short: Option<&[String]>, done: &mut Vec<(String, bool)>) -> String {
    let mut order: Vec<&Drop> = all.iter().filter(|d| when.get(&d.id).is_some_and(|t| *t > OPENING || d.high.is_none())).collect();
    order.sort_by(|a, b| when[&a.id].total_cmp(&when[&b.id]));
    let mut moved: HashMap<String, f64> = HashMap::new();
    let mut out = text;
    let mut wait = 0.0;
    let soonest = when.values().copied().fold(f64::MAX, f64::min);
    let falling: Vec<String> = all.iter().map(|d| d.id.clone()).collect();
    let bare = worlds(film, |w, _| Some(w.empty_first(&falling, film.w as usize, film.h as usize))).unwrap_or(true);
    for d in order {
        let shift = d.after.as_ref().map_or(wait, |a| moved.get(&a.0).copied().unwrap_or(0.0));
        let at = when[&d.id] + shift;
        moved.insert(d.id.clone(), shift);
        let cut = short.is_some_and(|s| s.contains(&d.id));
        let least = if cut { d.high.unwrap_or(crate::physics::usual(9.81)) * 1.15 + 0.2 } else { 0.0 };
        let Some(mut f) = worlds(film, |w, _| w.falling(&d.id, at, d.high, d.push, least, (at < soonest + 0.05).then_some(bare), film.w as usize, film.h as usize)) else { continue };
        f.hidden |= short.is_some() && !cut;
        let Some(p) = lands(&out, &d.id).filter(|_| !f.hidden || d.after.is_none() && shift > 0.0) else { continue };
        let tag = out[p.0..p.1].to_string();
        let time = split(value(&tag, "lands").unwrap_or("")).0;
        let first = !time.starts_with('#');
        let time = if first && shift > 0.0 { format!("{}s", cause::neat(at)) } else { time };
        let time = if !first && !time.contains('+') && !time.contains(" - ") { format!("{time} + 0s") } else { time };
        let up = |h: f64, at: f64| cause::neat(((h * ROOM).min(9.81 * (at - 0.06).powi(2) / 2.0) * 10.0).floor() / 10.0);
        match (f.high, f.late, f.side) {
            _ if f.hidden => out = swap(&out, p, &put(&tag, "lands", &format!("{time}{}", d.high.map_or(String::new(), |h| format!(" {}", cause::neat(h)))))),
            (Some(h), ..) => out = swap(&out, p, &put(&tag, "lands", &format!("{time} {}", up(h, at)))),
            (_, Some((to, h)), _) if first || time.contains(" + ") => {
                let time = match time.rsplit_once(" + ") {
                    Some((base, by)) if !first => format!("{base} + {}s", cause::neat(by.trim_end_matches('s').parse().unwrap_or(0.0) + to - at)),
                    _ => format!("{}s", cause::neat(to)),
                };
                out = swap(&out, p, &put(&tag, "lands", &format!("{time} {}", up(h, to))));
                moved.insert(d.id.clone(), shift + to - at);
                wait += to - at;
            }
            (.., Some((h, v))) if !tag.contains(" push=") => {
                out = swap(&out, p, &put(&put(&tag, "lands", &format!("{time} {}", cause::neat(h))), "push", &v.map(cause::neat).join(" ")));
                done.push((d.id.clone(), false));
            }
            _ => stand(&mut out, d, at, done),
        }
    }
    out
}

fn stand(out: &mut String, d: &Drop, at: f64, done: &mut Vec<(String, bool)>) {
    if done.iter().any(|x| x.0 == d.id)
        && let Some(p) = lands(out, &d.id) {
        *out = swap(out, p, &without(&out[p.0..p.1].to_string(), "push"));
    }
    *out = stood(out, &d.id, at);
    done.retain(|x| x.0 != d.id);
    done.push((d.id.clone(), true));
}

fn astray(film: &Film, d: &Drop) -> bool {
    film.falls.iter().flat_map(|f| &f.1.notes).any(|n| n.strip_prefix(d.id.as_str()).is_some_and(|r| r.starts_with(" can't come to rest")))
}

fn blocked(film: &Film, all: &[Drop], furnished: bool) -> bool {
    all.iter().any(|d| {
        if furnished && astray(film, d) {
            return true;
        }
        let Some(due) = worlds(film, |w, _| w.landed(&d.id)) else { return false };
        let own = |l: &&String| l.trim_start().strip_prefix(d.id.as_str()).is_some_and(|r| r.starts_with(' '));
        film.falls.iter().flat_map(|f| &f.1.lines).filter(own).filter_map(|l| l.split_once("lands at ")).any(|(_, l)| {
            let first = l.split([';', '(']).next().unwrap_or(l);
            first.contains(" of the place") && first.split(' ').next().and_then(|t| t.parse::<f64>().ok()).is_some_and(|t| t < due - 0.05)
        })
    })
}

fn freed(src: &str, all: &[Drop], path: &Path) -> Option<(String, Film)> {
    let tags = cause::scan(src);
    let t = tags.iter().find(|t| t.name == "set")?;
    let (tag, had) = (&src[t.from..t.to], t.get(src, "without").unwrap_or(""));
    let place = crate::sets::all().into_iter().find(|s| Some(s.name) == t.get(src, "name"))?;
    place.pieces().iter().filter(|p| !had.split_whitespace().any(|h| h == p.to_string())).find_map(|p| {
        let now = swap(src, (t.from, t.to), &put(tag, "without", format!("{had} {p}").trim()));
        let film = film::read(&now, path).ok()?.0;
        (!blocked(&film, all, true)).then_some((now, film))
    })
}

fn strayed(src: &str, film: &Film, d: &Drop) -> bool {
    let Some(want) = lands(src, &d.id).and_then(|p| value(&src[p.0..p.1], "pos")).map(|v| v.split_whitespace().filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 3) else { return false };
    let own = |l: &&String| l.trim_start().strip_prefix(d.id.as_str()).is_some_and(|r| r.starts_with(' '));
    let Some(line) = film.falls.iter().flat_map(|f| &f.1.lines).find(own) else { return false };
    let Some((_, end)) = line.split_once("still from ").and_then(|l| l.1.split_once(" at ")) else { return true };
    let (place, turned) = end.split_once(", turned by ").unwrap_or((end, "0 0 0"));
    let three = |t: &str| t.split(|c: char| c.is_whitespace() || c == ';' || c == ',').filter_map(|n| n.parse::<f64>().ok()).take(3).collect::<Vec<_>>();
    let (at, turn) = (three(place), three(turned));
    let away = at.iter().zip(&want).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
    away > AWAY || turn.len() == 3 && turn[0].abs().max(turn[2].abs()) > TILT && away > 0.03
}

fn steady(src: String, path: &Path) -> (String, String) {
    let bad = |src: &str| {
        let film = film::read(src, path).ok()?.0;
        let mut all: Vec<(f64, Drop)> = drops(src).into_iter().filter_map(|d| Some((worlds(&film, |w, _| w.landed(&d.id))?, d))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let off: Vec<usize> = (0..all.len()).filter(|i| strayed(src, &film, &all[*i].1) && worlds(&film, |w, _| Some(w.moves_on(&all[*i].1.id))) != Some(true)).collect();
        Some((off, all))
    };
    let Some((off, all)) = bad(&src) else { return (src, String::new()) };
    let mut best = (src.clone(), off.clone());
    let spent = || crate::physics::WORK.with_borrow(|w| w.0);
    let (begun, mut tried) = (spent(), 0);
    for (last, high, wide, near) in RETRIES {
        if best.1.is_empty() || spent() - begun >= MOST {
            break;
        }
        let i = if last { all.len() - 1 } else { off[0] };
        let (at, d) = &all[i];
        let Some(p) = lands(&src, &d.id) else { break };
        let tag = src[p.0..p.1].to_string();
        let time = split(value(&tag, "lands").unwrap_or("")).0;
        let up = d.high.unwrap_or(crate::physics::usual(9.81)) * high;
        let up = if *at > OPENING { up.min(9.81 * (at - 0.06).powi(2) / 2.0) } else { up };
        let mut now = put(&tag, "lands", &format!("{time} {}", cause::neat(up)));
        if wide > 1.0 && src.contains("<set name=\"stage\"") {
            continue;
        }
        if wide != 1.0 || near > 0.0 {
            let Some(pos) = value(&tag, "pos").map(|v| v.split_whitespace().filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 3) else { continue };
            now = put(&now, "pos", &format!("{} {} {}", cause::neat(pos[0] * wide), cause::neat(pos[1]), cause::neat(pos[2] + near)));
        }
        let text = swap(&src, p, &now);
        tried += 1;
        if let Some((left, _)) = bad(&text).filter(|n| n.0.len() < best.1.len()) {
            best = (text, left);
        }
    }
    let ids: Vec<String> = all.into_iter().map(|a| a.1.id).collect();
    let more = if tried > 0 { format!(", also with {tried} other heights or places") } else { String::new() };
    let told = best.1.iter().filter_map(|i| ids.get(*i)).map(|id| format!("{id} does not come to rest where the draft puts it: it ends tilted or pushed aside{more}. `postyframes motion` says where; give it more room in pos, or another height in lands.\n")).collect();
    (best.0, told)
}

pub fn prove(text: String, deeds: &[(String, String)], mut done: Vec<(String, bool)>, path: &Path) -> (String, String) {
    let mut out = clocked(text, deeds).0;
    let _rough = Small::on();
    let mut searched = false;
    for round in 1..=PROOFS {
        let all = drops(&out);
        if all.is_empty() {
            break;
        }
        let Ok((mut film, _)) = film::read(&out, path) else { break };
        if !searched && blocked(&film, &all, !out.contains("<set name=\"stage\"") && out.contains("<set ")) {
            searched = true;
            if let Some((now, free)) = freed(&out, &all, path) {
                (out, film) = (now, free);
            }
        }
        if round == 1 {
            let when: HashMap<String, f64> = all.iter().filter_map(|d| Some((d.id.clone(), worlds(&film, |x, _| x.landed(&d.id))?))).collect();
            if let Some(now) = begun(&out, &all, &film, &when, deeds).filter(|n| n.0 != out).map(|(now, id)| now.replace(&format!("<expect what=\"{id}\" moves=\"down 3\""), &format!("<expect what=\"{id}\" moves=\"down 1\"")))
                && let Ok((again, _)) = film::read(&now, path) {
                (out, film) = (now, again);
            }
        }
        if let Some(now) = widen(&out, |id| worlds(&film, |x, _| x.landed(id)))
            && let Ok((again, _)) = film::read(&now, path) {
            (out, film) = (now, again);
        }
        let (w, h, fps) = (film.w as usize, film.h as usize, film.fps as f64);
        let short: Vec<String> = all.iter().filter(|d| worlds(&film, |x, long| Some(x.cut_in(&d.id, fps, long, w, h))) == Some(true)).filter(|d| worlds(&film, |x, _| x.landed(&d.id)).is_none_or(|t| t > OPENING)).map(|d| d.id.clone()).collect();
        if short.is_empty() {
            break;
        }
        let when: HashMap<String, f64> = all.iter().filter_map(|d| Some((d.id.clone(), worlds(&film, |x, _| x.landed(&d.id))?))).collect();
        if round < PROOFS {
            out = placed(out, &all, &film, &when, Some(&short), &mut done);
            continue;
        }
        for d in all.iter().filter(|d| short.contains(&d.id)) {
            if let Some(at) = when.get(&d.id) {
                stand(&mut out, d, *at, &mut done);
            }
        }
    }
    let (out, loose) = steady(out, path);
    let (out, clock) = clocked(out, deeds);
    let mut told = told(deeds, &done) + &clock + &loose;
    let all = drops(&out);
    if let Some(film) = Some(&all).filter(|a| !a.is_empty()).and_then(|_| film::read(&out, path).ok()).map(|f| f.0) {
        let ids: Vec<String> = all.iter().map(|d| d.id.clone()).collect();
        let soon = all.iter().filter_map(|d| worlds(&film, |w, _| w.landed(&d.id))).fold(f64::MAX, f64::min);
        if soon > OPENING && worlds(&film, |w, _| Some(w.empty_first(&ids, film.w as usize, film.h as usize))) == Some(true) {
            told += &format!("The opening is empty: at 0 s the picture shows the place and the words, and the first thing lands at {} s. The first picture is also the cover: show the subject there too.\n", cause::neat(soon));
        }
    }
    (out, told)
}
