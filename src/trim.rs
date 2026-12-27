use crate::sound::plain;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    io::Read,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};

pub type Word = (String, f64, f64);

#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub at: f64,
    pub from: f64,
    pub long: f64,
    pub said: String,
    pub level: [f64; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub pieces: Vec<Piece>,
    pub out: Vec<(f64, f64, String)>,
    pub words: Vec<Word>,
    pub notes: Vec<(f64, String)>,
    pub spared: Option<String>,
    pub long: f64,
    pub whole: f64,
}

pub struct Ask<'a> {
    pub name: &'a str,
    pub keep: Option<&'a str>,
    pub drop: Option<&'a str>,
    pub pauses: Option<f64>,
    pub fps: f64,
}

pub struct Loud {
    level: Vec<f64>,
    floor: f64,
    speech: f64,
    calm: f64,
    long: f64,
}

const HOP: f64 = 0.005;
const TURN: u64 = 1 << 18;

static KNOWN: Mutex<Option<HashMap<PathBuf, (u128, Arc<Loud>)>>> = Mutex::new(None);

pub fn loud(file: &Path, words: &[Word]) -> Result<Arc<Loud>, String> {
    let age = std::fs::metadata(file).ok().map_or(0, |m| m.len() as u128 ^ m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos()));
    let age = age ^ words.len() as u128;
    if let Some(l) = KNOWN.lock().ok().and_then(|k| k.as_ref()?.get(file).filter(|x| x.0 == age).map(|x| x.1.clone())) {
        return Ok(l);
    }
    let mut run = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", crate::sound::MEDIA, "-ss", "0", "-i"]).arg(file).args(["-vn", "-af", "aresample=async=1:first_pts=0,highpass=f=90", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "ffmpeg was not found")?;
    let mut from = run.stdout.take().ok_or("ffmpeg did not start")?;
    let mut steps = Steps::new(16000.0);
    loop {
        let mut raw = vec![];
        let _ = (&mut from).take(TURN).read_to_end(&mut raw);
        if raw.is_empty() {
            break;
        }
        steps.feed(raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)));
    }
    let _ = run.wait();
    if steps.count == 0 {
        return Err(format!("\"{}\" has no sound, so there are no words to cut by", file.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())));
    }
    let made = Arc::new(measured(steps, words));
    if let Ok(mut k) = KNOWN.lock() {
        k.get_or_insert_default().insert(file.to_path_buf(), (age, made.clone()));
    }
    Ok(made)
}

struct Steps {
    rate: f64,
    hop: usize,
    half: usize,
    held: Vec<f32>,
    from: usize,
    count: usize,
    level: Vec<f64>,
}

impl Steps {
    fn new(rate: f64) -> Steps {
        Steps { rate, hop: (HOP * rate) as usize, half: (0.01 * rate) as usize, held: vec![], from: 0, count: 0, level: vec![] }
    }

    fn step(&mut self) {
        let at = self.level.len() * self.hop;
        let from = at.saturating_sub(self.half);
        let part = &self.held[from - self.from..(at + self.half).min(self.count) - self.from];
        let e = part.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / part.len().max(1) as f64;
        self.level.push((10.0 * e.max(1e-9).log10()).max(-80.0));
    }

    fn feed(&mut self, more: impl Iterator<Item = f32>) {
        self.held.extend(more);
        self.count = self.from + self.held.len();
        while self.level.len() * self.hop + self.half <= self.count {
            self.step();
        }
        let keep = (self.level.len() * self.hop).saturating_sub(self.half).clamp(self.from, self.count);
        self.held.drain(..keep - self.from);
        self.from = keep;
    }

    fn done(mut self) -> (Vec<f64>, f64) {
        while self.level.len() <= self.count / self.hop {
            self.step();
        }
        (self.level, self.count as f64 / self.rate)
    }
}

fn measured(steps: Steps, words: &[Word]) -> Loud {
    let (level, long) = steps.done();
    let share = |mut v: Vec<f64>, k: f64| {
        v.sort_by(f64::total_cmp);
        v.get(((v.len() as f64 - 1.0) * k).max(0.0) as usize).copied().unwrap_or(-80.0)
    };
    let step = |t: f64| ((t / HOP).max(0.0) as usize).min(level.len());
    let said: Vec<f64> = words.iter().filter(|w| w.2 > w.1).flat_map(|w| level[step(w.1)..step(w.2)].iter().copied()).collect();
    let floor = share(level.clone(), 0.05);
    let speech = share(if said.is_empty() { level.clone() } else { said }, 0.75).max(floor);
    let range = speech - floor;
    let calm = if range < 6.0 { f64::MIN } else { floor + (range * 0.3).max(4.0).min(range * 0.5) };
    Loud { floor, speech, calm, long, level }
}

impl Loud {
    fn at(&self, t: f64) -> f64 {
        self.level.get((t / HOP).round().max(0.0) as usize).copied().unwrap_or(-80.0)
    }

    fn calm(&self, a: f64, b: f64) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = vec![];
        let (i, j) = ((a / HOP).ceil().max(0.0) as usize, ((b / HOP).floor().max(0.0) as usize + 1).min(self.level.len()));
        let mut open = false;
        for k in i..j {
            let quiet = self.level[k] <= self.calm;
            match out.last_mut() {
                Some(r) if quiet && open => r.1 = k as f64 * HOP,
                _ if quiet => out.push((k as f64 * HOP, k as f64 * HOP)),
                _ => {}
            }
            open = quiet;
        }
        out.retain(|r| r.1 - r.0 >= 0.03);
        out
    }

    fn lowest(&self, a: f64, b: f64, near: f64) -> f64 {
        let steps = ((b - a) / HOP).max(0.0) as usize;
        let cost = |t: f64| self.at(t) + (t - near).abs() * 40.0;
        (0..=steps).map(|k| a + k as f64 * HOP).min_by(|p, q| cost(*p).total_cmp(&cost(*q))).unwrap_or(a)
    }
}

#[derive(Clone, Copy)]
struct Edge {
    best: f64,
    quiet: bool,
    room: (f64, f64),
}

fn edge(l: &Loud, words: &[Word], i: usize, start: bool) -> Edge {
    let mid = |w: &Word| (w.1 + w.2) / 2.0;
    let own = mid(&words[i]);
    let near = if start { words[i].1 } else { words[i].2 };
    let room = if start { (i.checked_sub(1).map_or((near - 0.6).max(0.0), |p| mid(&words[p])).min(own), own) } else { (own, words.get(i + 1).map_or((near + 0.6).min(l.long), mid).max(own)) };
    let run = l.calm(room.0, room.1).into_iter().min_by(|a, b| {
        let cost = |r: &(f64, f64)| (r.0 - near).max(near - r.1).max(0.0) - (r.1 - r.0).min(0.2) * 0.5;
        cost(a).total_cmp(&cost(b))
    });
    match run {
        Some((a, b)) if b - a < 0.14 => Edge { best: (a + b) / 2.0, quiet: true, room: (a, b) },
        Some((a, b)) if start => Edge { best: b - 0.07, quiet: true, room: (a, b) },
        Some((a, b)) => Edge { best: a + 0.1, quiet: true, room: (a, b) },
        None => {
            let (a, b) = ((near - 0.12).max(room.0), (near + 0.12).min(room.1).max((near - 0.12).max(room.0)));
            let best = l.lowest(a, b, near);
            Edge { best, quiet: l.at(best) <= l.calm || best < 0.02 || best > l.long - 0.02, room: (a, b) }
        }
    }
}

fn fixed(l: &Loud, t: f64) -> Edge {
    let t = t.clamp(0.0, l.long);
    Edge { best: t, quiet: true, room: ((t - 0.04).max(0.0), (t + 0.04).min(l.long)) }
}

fn said(words: &[Word]) -> String {
    words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")
}

fn brief(words: &[Word]) -> String {
    if words.len() > 16 { format!("{} … {}", said(&words[..8]), said(&words[words.len() - 6..])) } else { said(words) }
}

fn places(words: &[Word], phrase: &str) -> Vec<(usize, usize)> {
    let want = plain(phrase).concat();
    let bare: Vec<String> = words.iter().map(|w| plain(&w.0).concat()).collect();
    if want.is_empty() {
        return vec![];
    }
    let mut out: Vec<(usize, usize)> = vec![];
    for i in (0..bare.len()).filter(|i| !bare[*i].is_empty()) {
        let mut got = String::new();
        for (j, w) in bare.iter().enumerate().skip(i) {
            got += w;
            if got.len() >= want.len() {
                if got == want && out.last().is_none_or(|o| o.1 < i) {
                    out.push((i, j));
                }
                break;
            }
        }
    }
    out
}

fn nearest(words: &[Word], phrase: &str) -> Option<(usize, usize)> {
    let want = plain(phrase);
    let n = want.len().min(words.len());
    let bare: Vec<String> = words.iter().map(|w| plain(&w.0).concat()).collect();
    let hits = |i: usize| (0..n).map(|k| if bare[i + k] == want[k] { 3 } else if (k.saturating_sub(1)..=k + 1).any(|j| bare.get(i + j).is_some_and(|b| *b == want[k])) { 2 } else { 0 }).sum::<usize>();
    (0..=words.len() - n).max_by(|a, b| hits(*a).cmp(&hits(*b)).then(b.cmp(a))).filter(|i| n > 0 && hits(*i) >= n).map(|i| (i, i + n - 1))
}

fn time(s: &str) -> Option<f64> {
    s.trim().strip_suffix('s')?.trim().parse::<f64>().ok().filter(|v| *v >= 0.0)
}

enum Part {
    Words(usize, usize),
    Times(f64, f64),
    After(usize, f64),
}

type Asked = (Part, Option<(f64, f64)>);

fn parts(words: &[Word], list: &str, key: &str, name: &str, every: bool, whole: f64) -> Result<Vec<Asked>, String> {
    let mut out: Vec<Asked> = vec![];
    let find = |phrase: &str, after: Option<usize>, one: &str| -> Result<Vec<(usize, usize)>, String> {
        let (text, near) = match phrase.rsplit_once('@') {
            Some((a, t)) if time(t).is_some() => (a.trim(), time(t)),
            _ => (phrase.trim(), None),
        };
        let mut all = places(words, text);
        if let Some(a) = after {
            all.retain(|p| p.0 >= a);
            all.truncate(1);
        }
        if let Some(t) = near {
            all.sort_by(|a, b| (words[a.0].1 - t).abs().total_cmp(&(words[b.0].1 - t).abs()));
            all.truncate(1);
        }
        if all.is_empty() && every && FILLERS.contains(&plain(text).concat().as_str()) {
            return Ok(vec![]);
        }
        if all.is_empty() {
            let close = nearest(words, text).map_or(format!("Its words with their times: postyframes hear {name}"), |(i, j)| format!("The nearest is \"{}\" at {:.2}–{:.2} s: write it like that", said(&words[i..=j]), words[i].1, words[j].2));
            return Err(format!("{key}=\"{one}\": nobody says \"{text}\"{} in \"{name}\". {close}", if after.is_some() { " after the first words" } else { "" }));
        }
        if all.len() > 1 && !every {
            let when: Vec<String> = all.iter().take(6).map(|p| format!("{:.2} s", words[p.0].1)).collect();
            return Err(format!("{key}=\"{one}\": \"{text}\" is said {} times in \"{name}\", at {}. Say which: \"{text} @{:.2}s\", or write more of the words around it", all.len(), when.join(" and "), words[all[0].0].1));
        }
        Ok(all)
    };
    for one in list.split('|').map(str::trim).filter(|p| !p.is_empty()) {
        let (one, more) = match one.rsplit_once('+').and_then(|(a, t)| Some((a.trim(), time(t)?))) {
            Some((a, t)) if !every => (a, Some(t)),
            _ => (one, None),
        };
        if let Some((a, b)) = one.split_once('-').or(one.split_once('–')).and_then(|(a, b)| Some((time(a)?, time(b)?))) {
            if b <= a || a >= whole {
                return Err(format!("{key}=\"{one}\": the second time must come after the first, and \"{name}\" is {whole:.2} s long"));
            }
            let inside: Vec<usize> = (0..words.len()).filter(|i| (a..b).contains(&((words[*i].1 + words[*i].2) / 2.0))).collect();
            match (inside.first(), inside.last()) {
                (Some(i), Some(j)) if words[*i].1 - a < 0.3 && b - words[*j].2 < 0.3 => out.push((Part::Words(*i, *j), Some((a, b)))),
                _ => out.push((Part::Times(a, b.min(whole)), Some((a, b)))),
            }
        } else if let Some((a, b)) = one.split_once("..").or(one.split_once('…')) {
            for (i, j) in find(a.trim(), None, one)? {
                let end = find(b.trim_start_matches('.').trim(), Some(j + 1), one)?;
                out.push((Part::Words(i, end[0].1), None));
            }
        } else {
            out.extend(find(one, None, one)?.into_iter().map(|(i, j)| (Part::Words(i, j), None)));
        }
        if let Some(t) = more {
            let Some((Part::Words(_, j), _)) = out.last() else {
                return Err(format!("{key}=\"{one} +{t}s\": \"+\" follows words. A time range just ends later"));
            };
            let j = *j;
            let (end, next) = words.get(j + 1).map_or((whole, "the end of the file".to_string()), |w| (w.1, format!("\"{}\"", w.0)));
            if words[j].2 + t > end + 0.02 {
                return Err(format!("{key}=\"{one} +{t}s\": {next} comes {:.1} s after \"{}\" in \"{name}\". Write at most +{:.1}s", end - words[j].2, words[j].0, ((end - words[j].2 - 0.1).max(0.0) * 10.0).floor() / 10.0));
            }
            out.push((Part::After(j, t), None));
        }
    }
    if out.is_empty() && !every {
        return Err(format!("{key} is empty. Write the words to {key}, like {key}=\"First we open the box | Then we plug in .. turns green\""));
    }
    Ok(out)
}

fn range(one: &str) -> bool {
    one.split_once('-').or(one.split_once('–')).is_some_and(|(a, b)| time(a).is_some() && time(b).is_some())
}

pub fn seconds(list: &str) -> Option<String> {
    let all: Vec<&str> = list.split('|').map(str::trim).filter(|p| range(p)).collect();
    (!all.is_empty()).then(|| all.join(" | "))
}

pub fn timed(list: &str) -> bool {
    list.split('|').map(str::trim).filter(|p| !p.is_empty()).all(range)
}

pub fn snug(words: &[Word], l: &Loud) -> Vec<Word> {
    let mut out = words.to_vec();
    for i in 0..out.len() {
        let (a, b) = (out[i].1, out[i].2);
        let within: Vec<(f64, f64)> = l.calm(a, b).into_iter().filter(|r| r.1 - r.0 >= 0.3 && r.0 > a + 0.01 && r.1 < b - 0.01).collect();
        if let (Some(first), Some(last)) = (within.first(), within.last()) {
            let follows = i > 0 && a - words[i - 1].2 < 0.02;
            if follows && b - last.1 >= 0.05 || b - last.1 >= first.0 - a {
                out[i].1 = last.1;
            } else {
                out[i].2 = first.0;
            }
        }
        let (a, b) = (out[i].1, out[i].2);
        let (m, before) = ((a + b) / 2.0, if i == 0 { 0.0 } else { out[i - 1].2 });
        let after = words.get(i + 1).map_or(l.long, |w| w.2);
        for (x, y) in l.calm(before.min(a), after.max(b)).into_iter().filter(|r| r.1 - r.0 >= 0.15) {
            if x <= a + 0.01 && y > a && (y < m || y < after - 0.03) {
                out[i].1 = y;
                out[i].2 = out[i].2.max(y + 0.06);
            } else if x > a + 0.05 && x < b && y >= b - 0.01 {
                out[i].2 = x;
            }
        }
        let end = out[i].2;
        if let Some(w) = out.get_mut(i + 1).filter(|w| w.1 < end && w.2 > end) {
            w.1 = end;
        }
    }
    out
}

pub fn plan(words: &[Word], l: &Loud, ask: &Ask) -> Result<Plan, String> {
    let words = &snug(words, l)[..];
    let whole = l.long;
    let n = words.len();
    let mut asked = match ask.keep {
        Some(k) => parts(words, k, "keep", ask.name, false, whole)?,
        None => vec![(Part::Times(0.0, whole), None)],
    };
    if let Some(d) = ask.drop {
        let gone = parts(words, d, "drop", ask.name, true, whole)?;
        for (g, _) in gone {
            let mut next = vec![];
            for (p, by) in asked {
                let span = |p: &Part| match p { Part::Words(i, j) => (words[*i].1, words[*j].2), Part::Times(a, b) => (*a, *b), Part::After(j, t) => (words[*j].2, words[*j].2 + t) };
                let ((a, b), (x, y)) = (span(&p), span(&g));
                if let Part::After(j, _) = p {
                    if !(x..y).contains(&((words[j].1 + words[j].2) / 2.0)) { next.push((p, by)) }
                    continue;
                }
                if y <= a || x >= b {
                    next.push((p, by));
                    continue;
                }
                let (first, last) = match p {
                    Part::Words(i, j) => (i, j + 1),
                    Part::Times(a, b) => ((0..n).find(|i| words[*i].1 >= a - 0.01).unwrap_or(n), (0..n).rfind(|i| words[*i].2 <= b + 0.6).map_or(0, |i| i + 1)),
                    Part::After(..) => (n, n),
                };
                let (i, j) = match g {
                    Part::Words(i, j) => (i, j),
                    Part::After(..) => continue,
                    Part::Times(x, y) => {
                        let hit: Vec<usize> = (first..last).filter(|i| (x..y).contains(&((words[*i].1 + words[*i].2) / 2.0))).collect();
                        match (hit.first(), hit.last()) {
                            (Some(i), Some(j)) => (*i, *j),
                            _ => {
                                if x > a { next.push((Part::Times(a, x), by)) }
                                if y < b { next.push((Part::Times(y, b), by)) }
                                continue;
                            }
                        }
                    }
                };
                if i > first { next.push((Part::Words(first, i - 1), by)) }
                if j + 1 < last { next.push((Part::Words(j + 1, last - 1), by)) }
            }
            asked = next;
        }
    }
    let mut joined: Vec<Asked> = vec![];
    for (p, by) in asked {
        match (joined.last_mut(), &p) {
            (Some((Part::Words(_, j), was)), Part::Words(a, b)) if *a == *j + 1 && *b >= *a && (*was == by || ask.pauses.is_none()) => *j = *b,
            _ => joined.push((p, by)),
        }
    }
    let mut notes = vec![];
    let mut spans: Vec<(Edge, Edge)> = vec![];
    let mut spared: Vec<String> = vec![];
    for (p, by) in &joined {
        let (a, b) = match p {
            Part::After(j, t) => {
                if let Some(s) = spans.last_mut() {
                    s.1 = fixed(l, words[*j].2 + t);
                }
                continue;
            }
            Part::Times(a, b) => (fixed(l, *a), fixed(l, *b)),
            Part::Words(i, j) => {
                let (a, b) = (edge(l, words, *i, true), edge(l, words, *j, false));
                for (e, k, start) in [(a, *i, true), (b, *j, false)] {
                    if e.quiet {
                        continue;
                    }
                    let other = if start { (0..k).rev().find(|m| edge(l, words, *m, true).quiet) } else { (k + 1..n).find(|m| edge(l, words, *m, false).quiet) };
                    let cure = other.map_or("No quiet point follows: end the piece somewhere else".to_string(), |m| if start { format!("The words run together. Begin the piece at \"{}\" ({:.2} s), where it is quiet", said(&words[m..=k]), words[m].1) } else { format!("The words run together. End the piece with \"{}\" ({:.2} s), where it is quiet", said(&words[k..=m]), words[m].2) });
                    notes.push((e.best, format!("the cut {} \"{}\" at {:.2} s of \"{}\" has no quiet point: at best {:.0} dB under the speech. {cure}", if start { "before" } else { "after" }, words[k].0, e.best, ask.name, l.speech - l.at(e.best))));
                }
                (a, b)
            }
        };
        let mut from = a;
        if let Some(most) = ask.pauses {
            let half = most / 2.0;
            for (x, y) in l.calm(a.best, b.best).into_iter().filter(|r| r.1 - r.0 > most + 0.1) {
                let (x0, y0) = (if x <= a.best + 0.02 { a.best } else { x + half }, if y >= b.best - 0.02 { b.best } else { y - half });
                if y0 - x0 < 0.05 || words.iter().any(|w| { let m = (w.1 + w.2) / 2.0; m > x0 && m < y0 && l.at(m) > l.calm }) {
                    continue;
                }
                if let Some((s, e)) = by {
                    let named = format!("{s}s-{e}s");
                    if !spared.contains(&named) {
                        spared.push(named);
                    }
                    continue;
                }
                let calm = |t: f64| Edge { best: t, quiet: true, room: (x, y) };
                if x0 > from.best + 0.1 {
                    spans.push((from, calm(x0)));
                }
                from = calm(y0);
            }
        }
        if b.best > from.best + 0.05 {
            spans.push((from, b));
        }
    }
    let spared = (!spared.is_empty()).then(|| format!("Pauses: {} of \"{}\" {} whole, because {} asked for by seconds. pauses shortens only pieces found by their words. To make one shorter, write other seconds", spared.join(" and "), ask.name, if spared.len() == 1 { "stays" } else { "stay" }, if spared.len() == 1 { "it is" } else { "they are" }));
    let mut out = Plan { whole, notes, spared, ..Plan::default() };
    let mut frames = 0usize;
    for (a, b) in spans {
        let cost = |e: &Edge, t: f64| (l.at(t) - l.calm.max(l.floor)).max(0.0) + (t - e.best).abs() * 40.0 + if t < e.room.0 - 1e-9 || t > e.room.1 + 1e-9 { 30.0 } else { 0.0 };
        let mut best = (f64::MAX, a.best, 1usize);
        for k in -7i32..=7 {
            let x = a.best + k as f64 * HOP;
            let long = ((b.best - x) * ask.fps).round() as i64;
            for n in long - 1..=long + 1 {
                let y = x + n as f64 / ask.fps;
                if x < 0.0 || n < 1 || y > whole + 0.5 / ask.fps {
                    continue;
                }
                let c = cost(&a, x) + cost(&b, y);
                if c < best.0 {
                    best = (c, x, n as usize);
                }
            }
        }
        let (from, long) = (best.1, best.2 as f64 / ask.fps);
        let at = frames as f64 / ask.fps;
        let mine: Vec<Word> = words.iter().filter(|w| { let m = (w.1 + w.2) / 2.0; m >= from && m < from + long }).cloned().collect();
        out.words.extend(mine.iter().map(|w| (w.0.clone(), at + (w.1 - from).max(0.0), at + (w.2 - from).min(long))));
        out.pieces.push(Piece { at, from, long, said: brief(&mine), level: [l.at(from), l.at(from + long)] });
        frames += best.2;
    }
    if out.pieces.is_empty() {
        return Err(format!("nothing of \"{}\" is left after this cut", ask.name));
    }
    out.long = frames as f64 / ask.fps;
    let mut kept: Vec<(f64, f64)> = out.pieces.iter().map(|p| (p.from, p.from + p.long)).collect();
    kept.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut at = 0.0;
    for (a, b) in kept.into_iter().chain([(whole, whole)]) {
        if a - at > 0.05 {
            let mine: Vec<Word> = words.iter().filter(|w| { let m = (w.1 + w.2) / 2.0; m >= at && m < a }).cloned().collect();
            out.out.push((at, a, brief(&mine)));
        }
        at = at.max(b);
    }
    Ok(out)
}

const FILLERS: [&str; 26] = ["um", "umm", "uhm", "uh", "uhh", "er", "erm", "hm", "hmm", "mhm", "mm", "ah", "eh", "äh", "ähm", "öh", "öhm", "euh", "heu", "ehm", "eeh", "este", "ehh", "ähh", "uhu", "ahm"];

fn again(words: &[Word]) -> Vec<(usize, usize, usize)> {
    let mut all: Vec<(String, usize)> = vec![];
    for (i, w) in words.iter().enumerate() {
        let low = w.0.to_lowercase().replace('’', "'");
        let split = [("n't", "not"), ("'re", "are"), ("'m", "am"), ("'ll", "will"), ("'ve", "have")].iter().find_map(|(end, full)| Some((low.trim_end_matches(|c: char| !c.is_alphanumeric()).strip_suffix(end)?.to_string(), *full)));
        match split {
            Some((a, b)) => all.extend([(plain(&a).concat(), i), (b.to_string(), i)]),
            None => all.push((plain(&w.0).concat(), i)),
        }
    }
    all.retain(|t| !t.0.is_empty());
    let begins = |k: usize| k == 0 || all[k - 1].1 != all[k].1 && {
        let (p, w) = (&words[all[k].1 - 1], &words[all[k].1]);
        crate::lang::stops(&p.0) || FILLERS.contains(&plain(&p.0).concat().as_str()) || w.1 - p.2 > 0.4
    };
    let mut out: Vec<(usize, usize, usize)> = vec![];
    let mut i = 0;
    while i < all.len() {
        let best = (i + 1..all.len()).filter(|j| begins(i) && begins(*j)).take_while(|j| words[all[*j].1].1 - words[all[i].1].1 < 90.0).map(|j| ((0..j - i).take_while(|k| j + k < all.len() && all[i + k].0 == all[j + k].0).count(), j)).filter(|x| x.0 >= 3).max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        match best {
            Some((n, j)) => {
                out.push((all[i].1, all[j].1, all[i + n - 1].1 + 1 - all[i].1));
                i += n;
            }
            None => i += 1,
        }
    }
    let mut whole: Vec<(usize, usize, usize)> = vec![];
    for (i, j, n) in out {
        match whole.last_mut() {
            Some(w) if i >= w.0 + w.2 && i <= w.0 + w.2 + 2 && j >= w.1 + w.2 && j <= w.1 + w.2 + 2 && i + n <= w.1 => w.2 = i + n - w.0,
            _ => whole.push((i, j, n)),
        }
    }
    whole
}

const OPENERS: [&str; 24] = ["so", "no", "yes", "yeah", "well", "now", "hi", "hey", "and", "but", "or", "ok", "okay", "then", "oh", "also", "here", "nein", "ja", "oui", "non", "si", "sí", "bon"];

pub fn alone(words: &[Word], l: &Loud) -> String {
    let gap = |i: usize| l.calm((words[i].1 + words[i].2) / 2.0, (words[i + 1].1 + words[i + 1].2) / 2.0).into_iter().map(|r| r.1 - r.0).fold(0.0, f64::max);
    let mut out = String::new();
    for i in 1..words.len().saturating_sub(1) {
        let (w, bare) = (&words[i], plain(&words[i].0).concat());
        let (before, after) = (gap(i - 1), gap(i));
        if bare.is_empty() || bare.chars().count() > 4 || FILLERS.contains(&bare.as_str()) || OPENERS.contains(&bare.as_str()) && w.0.ends_with(',') || crate::lang::stops(&w.0) && !w.0.ends_with(',') {
            continue;
        }
        let name = w.0.trim_matches(|c: char| !c.is_alphanumeric());
        if after >= 1.0 && !w.0.ends_with(',') && crate::lang::stops(&words[i - 1].0) {
            out += &format!("\"{name}\" is heard at {:.2} s, before a pause of {after:.1} s, but it seems to begin the next sentence. Begin that piece at \"{}\", and end the one before with \"{}\"\n", w.1, said(&words[i + 1..(i + 4).min(words.len())]), words[i - 1].0);
        } else if before.min(after) >= 0.06 && before.max(after) >= 0.25 && w.0.ends_with(',') {
            out += &format!("\"{name}\" at {:.2} s stands alone between two pauses ({:.1} s long). A filler heard wrongly? Then drop=\"{name} @{:.2}s\"\n", w.1, w.2 - w.1, w.1);
        }
    }
    out
}

pub fn talk(words: &[Word], l: Option<&Loud>) -> String {
    let near = l.map(|l| snug(words, l));
    let words = near.as_deref().unwrap_or(words);
    let mut out = String::new();
    let gap = |i: usize| l.map_or(words[i + 1].1 - words[i].2, |l| {
        let (a, b) = ((words[i].1 + words[i].2) / 2.0, (words[i + 1].1 + words[i + 1].2) / 2.0);
        l.calm(a, b).into_iter().map(|r| r.1 - r.0).fold(0.0, f64::max)
    });
    let rest = |i: usize| l.map_or((words[i].2, words[i + 1].1), |l| {
        let (a, b) = ((words[i].1 + words[i].2) / 2.0, (words[i + 1].1 + words[i + 1].2) / 2.0);
        l.calm(a, b).into_iter().max_by(|p, q| (p.1 - p.0).total_cmp(&(q.1 - q.0))).unwrap_or((words[i].2, words[i + 1].1))
    });
    let mut from = 0;
    for i in 0..words.len() {
        let pause = if i + 1 < words.len() { gap(i) } else { 0.0 };
        if i + 1 == words.len() || pause > 0.5 || crate::lang::stops(&words[i].0) && !words[i].0.ends_with(',') || i - from >= 24 {
            out += &format!("  {:6.2}–{:.2}  {}\n", words[from].1, words[i].2, said(&words[from..=i]));
            if pause > 0.5 {
                let r = rest(i);
                out += &format!("  {:6.2}–{:.2}  pause {pause:.2} s\n", r.0, r.1);
            }
            from = i + 1;
        }
    }
    out += &hints(words, l);
    let pauses: Vec<f64> = (0..words.len().saturating_sub(1)).map(gap).filter(|g| *g > 0.5).collect();
    if !pauses.is_empty() {
        out += &format!("{} pause{} over 0.5 s, {:.1} s in all. To shorten them: pauses=\"out\"\n", pauses.len(), if pauses.len() == 1 { "" } else { "s" }, pauses.iter().sum::<f64>());
    }
    out
}

pub fn hints(words: &[Word], l: Option<&Loud>) -> String {
    let mut out = String::new();
    let um: Vec<&Word> = words.iter().filter(|w| FILLERS.contains(&plain(&w.0).concat().as_str())).collect();
    if !um.is_empty() {
        let mut kinds: Vec<String> = um.iter().map(|w| plain(&w.0).concat()).collect();
        kinds.sort();
        kinds.dedup();
        out += &format!("Filler words: {}. To take them out: drop=\"{}\"\n", um.iter().take(20).map(|w| format!("\"{}\" {:.2} s", w.0.trim_matches(|c: char| !c.is_alphanumeric()), w.1)).collect::<Vec<_>>().join(", "), kinds.join(" | "));
    }
    if let Some(l) = l {
        out += &alone(words, l);
    }
    for (i, j, n) in again(words).into_iter().take(12) {
        out += &format!("Said again: \"{}\" at {:.2} s and at {:.2} s. To keep only the later one: drop=\"{:.2}s-{:.2}s\"\n", brief(&words[i..i + n]), words[i].1, words[j].1, words[i].1, words[j - 1].2);
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum Aim {
    Middle,
    Face,
    At(f64, f64),
}

pub fn punch(s: &str) -> Option<(f64, Aim)> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let part = |w: &str| w.strip_suffix('%')?.parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v)).map(|v| v / 100.0);
    let aim = match words[..] {
        [_] => Aim::Middle,
        [_, "face"] => Aim::Face,
        [_, x, y] => Aim::At(part(x)?, part(y)?),
        _ => return None,
    };
    words[0].parse().ok().filter(|v| (1.0..=2.0).contains(v)).map(|v| (v, aim))
}

pub const LONG: f64 = 0.7;
pub const REST: f64 = 0.2;

pub struct Rest {
    pub from: f64,
    pub to: f64,
    pub before: String,
    pub after: String,
}

#[derive(Default)]
pub struct Rests {
    pub out: Vec<Rest>,
    pub left: Vec<(f64, f64, String)>,
    pub why: Option<String>,
}

pub fn rests(words: &[Word], l: &Loud, turns: &[f64], tuned: impl Fn(f64, f64) -> bool) -> Rests {
    let words = &snug(words, l)[..];
    let mut r = Rests::default();
    let deep = l.speech - l.floor;
    if deep < 12.0 {
        r.why = Some(format!("the quietest moments are only {deep:.0} dB under the loud ones, so something sounds all the time: music, noise, or nobody speaks"));
        return r;
    }
    let step = |t: f64| ((t / HOP).round().max(0.0) as usize).min(l.level.len());
    let mean = |a: f64, b: f64| {
        let part = &l.level[step(a)..step(b).max(step(a) + 1).min(l.level.len())];
        10.0 * (part.iter().map(|v| 10f64.powf(v / 10.0)).sum::<f64>() / part.len().max(1) as f64).max(1e-9).log10()
    };
    let heard = l.speech - 40.0;
    let (mut music, mut all) = (0, 0);
    for (x, y) in l.calm(0.0, l.long).into_iter().filter(|p| p.1 - p.0 >= LONG) {
        let mut sorted = l.level[step(x)..step(y)].to_vec();
        sorted.sort_by(f64::total_cmp);
        let ground = sorted[sorted.len() / 4];
        let over = |k: usize| l.level[k] > ground + 6.0;
        let (first, last) = (step(x), step(y).min(l.level.len() - 1));
        let gap = |s: f64| (s / HOP) as usize;
        let mut end = first;
        for k in first..last {
            if over(k) {
                end = k;
            } else if k - end > gap(0.05) {
                break;
            }
        }
        let mut begin = last;
        let (mut k, mut wait) = (last, gap(0.25));
        while k > end && begin - k <= wait && last - k < gap(1.2) {
            if over(k) {
                (begin, wait) = (k, gap(0.1));
            }
            k -= 1;
        }
        let (opens, closes) = (x < 0.05, y > l.long - 0.05);
        let from = if opens { 0.0 } else { (x + REST).max(end as f64 * HOP + 0.1) + if closes { REST } else { 0.0 } };
        let to = if closes { l.long } else { (y - REST).min(begin as f64 * HOP - 0.05) };
        if to - from < 0.28 {
            continue;
        }
        let soft = words.iter().find(|w| (from..to).contains(&((w.1 + w.2) / 2.0)));
        let turn = turns.iter().find(|t| (x - 0.5..y + 0.5).contains(*t));
        let (a, b) = (mean(from - 0.1, from), mean(to, to + 0.1));
        let mut inner = l.level[step(from)..step(to)].to_vec();
        inner.sort_by(f64::total_cmp);
        let spread = inner[inner.len() * 9 / 10] - inner[inner.len() / 10];
        let loud = inner[inner.len() * 9 / 10] > heard;
        let song = (loud && spread > 9.0) || (ground > heard - 10.0 && tuned(from, to));
        all += 1;
        music += usize::from(song);
        let why = if let Some(w) = soft {
            Some(format!("\"{}\" is said softly there", w.0))
        } else if let Some(t) = turn {
            Some(format!("the picture changes at {t:.1} s"))
        } else if song {
            Some("something else is heard there: music, or a sound".to_string())
        } else if !opens && !closes && a.max(b) > heard && (a - b).abs() > 4.0 {
            Some(format!("the sound under the voice is {:.0} dB {} after it: the cut would be heard", (a - b).abs(), if b > a { "louder" } else { "softer" }))
        } else {
            None
        };
        if let Some(why) = why {
            r.left.push((x, y, why));
            continue;
        }
        let near = |from: usize, to: usize| said(&words[from..to]);
        let i = words.iter().position(|w| (w.1 + w.2) / 2.0 > to).unwrap_or(words.len());
        r.out.push(Rest { from, to, before: near(i.saturating_sub(3), i), after: near(i, (i + 3).min(words.len())) });
    }
    let mut joined: Vec<Rest> = vec![];
    for next in std::mem::take(&mut r.out) {
        let click = |a: f64, b: f64| b - a < 0.6 && l.level[step(a)..step(b)].iter().all(|v| *v < l.speech - 12.0) && !words.iter().any(|w| (a..b).contains(&((w.1 + w.2) / 2.0)));
        match joined.last_mut().filter(|p| click(p.to, next.from)) {
            Some(p) => (p.to, p.after) = (next.to, next.after),
            None => joined.push(next),
        }
    }
    r.out = joined;
    if music * 2 >= all && music > 0 {
        r = Rests { why: Some("music, or another sound, goes on under the voice, and it would jump at every cut".into()), ..Rests::default() };
    } else if r.out.is_empty() && r.left.is_empty() {
        r.why = Some(format!("no quiet moment is longer than {LONG} s. Either nobody pauses that long, or music or noise goes on under the voice and fills the pauses"));
    }
    r
}

impl Loud {
    pub fn under(&self, level: f64) -> f64 {
        self.speech - level.max(self.floor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fed(raw: &[f32], turn: usize) -> Steps {
        let mut s = Steps::new(16000.0);
        raw.chunks(turn).for_each(|c| s.feed(c.iter().copied()));
        s
    }

    #[test]
    fn the_loudness_is_the_same_in_blocks_of_any_size() {
        for n in [0usize, 1, 79, 80, 159, 160, 161, 16_000, 33_333] {
            let raw: Vec<f32> = (0..n).map(|i| (i as f32 * 0.21).sin() * (i as f32 * 0.0007).cos()).collect();
            let want: Vec<u64> = (0..=n / 80).map(|i| {
                let part = &raw[(i * 80).saturating_sub(160).min(n)..(i * 80 + 160).min(n)];
                let e: f64 = part.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / part.len().max(1) as f64;
                (10.0 * e.max(1e-9).log10()).max(-80.0).to_bits()
            }).collect();
            for turn in [1, 37, 160, 4000, 1 << 16] {
                let mut s = fed(&raw, turn);
                assert!(s.held.len() <= 400, "{} samples are held", s.held.len());
                s.held.shrink_to_fit();
                let (level, long) = s.done();
                assert!(level.iter().map(|v| v.to_bits()).eq(want.iter().copied()) && long == n as f64 / 16000.0, "{n} samples in blocks of {turn}");
            }
        }
    }

    fn talk(all: &[(&str, f64, f64)]) -> (Vec<Word>, Loud) {
        let long = all.last().unwrap().2 + 0.6;
        let mut raw = vec![0f32; (long * 16000.0) as usize];
        for (_, a, b) in all {
            for (i, s) in raw.iter_mut().enumerate().take((b * 16000.0) as usize).skip((a * 16000.0) as usize) {
                *s = 0.4 * (i as f32 * 0.3).sin();
            }
        }
        let words: Vec<Word> = all.iter().map(|w| (w.0.to_string(), w.1, w.2)).collect();
        let l = measured(fed(&raw, 777), &words);
        (words, l)
    }

    fn ask<'a>(keep: Option<&'a str>, drop: Option<&'a str>, pauses: Option<f64>) -> Ask<'a> {
        Ask { name: "t.mp4", keep, drop, pauses, fps: 30.0 }
    }

    const SAID: [(&str, f64, f64); 9] = [("First", 0.5, 0.8), ("open", 0.9, 1.2), ("it,", 1.3, 1.5), ("um,", 2.5, 2.7), ("then", 4.0, 4.3), ("plug", 4.4, 4.7), ("it", 4.8, 4.95), ("in", 4.951, 5.2), ("now.", 5.4, 5.8)];

    #[test]
    fn pieces_start_and_end_in_quiet_and_on_whole_frames() {
        let (w, l) = talk(&SAID);
        let p = plan(&w, &l, &ask(Some("First .. it | then plug it in"), None, None)).unwrap();
        assert_eq!(p.words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["First", "open", "it,", "then", "plug", "it", "in"]);
        assert!(p.notes.is_empty() && p.pieces.len() == 2, "{p:?}");
        for x in &p.pieces {
            assert!((x.long * 30.0 - (x.long * 30.0).round()).abs() < 1e-6);
            for t in [x.from, x.from + x.long] {
                assert!(!SAID.iter().any(|w| t > w.1 - 0.01 && t < w.2 + 0.01), "{t} is inside a word");
            }
        }
        assert!((p.words[3].1 - p.pieces[1].at - 0.07).abs() < 0.04, "{p:?}");
        assert!((p.out.iter().map(|o| o.1 - o.0).sum::<f64>() + p.long - p.whole).abs() < 0.001);
    }

    #[test]
    fn a_phrase_must_be_there_once() {
        let (w, l) = talk(&SAID);
        let no = |k: &str| plan(&w, &l, &ask(Some(k), None, None)).unwrap_err();
        assert!(no("it").contains("said 2 times in \"t.mp4\", at 1.30 s and 4.80 s. Say which: \"it @1.30s\""), "{}", no("it"));
        assert!(no("then plug them").contains("The nearest is \"then plug it\" at 4.00–4.95 s"), "{}", no("then plug them"));
        assert!(no("goodbye").contains("postyframes hear t.mp4"));
        assert_eq!(plan(&w, &l, &ask(Some("it @5s"), None, None)).unwrap().words[0].0, "it");
        let tight = plan(&w, &l, &ask(Some("then .. it"), None, None)).unwrap();
        assert!(tight.notes.len() == 1 && tight.notes[0].1.contains("End the piece with \"it in\" (5.20 s)"), "{:?}", tight.notes);
        assert_eq!(plan(&w, &l, &ask(Some("3.9s-5.3s | 0.4s-1.6s"), None, None)).unwrap().words[4].0, "First");
    }

    #[test]
    fn a_sound_without_quiet_never_counts_as_quiet() {
        let raw: Vec<f32> = (0..96000).map(|i| 0.4 * (i as f32 * 0.3).sin()).collect();
        let w: Vec<Word> = [("one", 0.5, 1.0), ("two", 1.0, 1.517), ("three", 1.517, 2.5)].iter().map(|w| (w.0.to_string(), w.1, w.2)).collect();
        let l = measured(fed(&raw, 4000), &w);
        let p = plan(&w, &l, &ask(Some("two"), None, None)).unwrap();
        assert!(p.notes.len() == 2 && (p.pieces[0].from - 1.0).abs() < 0.05 && (p.long - 0.517).abs() < 0.06, "{p:?}");
        let p = plan(&w, &l, &ask(None, None, Some(0.3))).unwrap();
        assert!(p.pieces.len() == 1 && (p.long - 6.0).abs() < 0.05, "{p:?}");
    }

    #[test]
    fn a_recording_says_what_could_go() {
        let (w, l) = talk(&[("So", 0.5, 0.7), ("we", 0.8, 0.9), ("open", 1.0, 1.2), ("the", 1.3, 1.4), ("bag.", 1.5, 1.8), ("Uh,", 2.8, 3.0), ("so", 3.2, 3.4), ("we", 3.5, 3.6), ("open", 3.7, 3.9), ("the", 4.0, 4.1), ("box.", 4.2, 4.6), ("Done.", 6.0, 6.4)]);
        let text = super::talk(&w, Some(&l));
        assert!(text.contains("Said again: \"So we open the\" at 0.50 s and at 3.20 s. To keep only the later one: drop=\"0.50s-3.00s\""), "{text}");
        assert!(text.contains("\"Uh\" 2.80 s. To take them out: drop=\"uh\"") && text.matches("  pause ").count() == 2 && text.contains("2 pauses over 0.5 s"), "{text}");
        let p = plan(&w, &l, &ask(None, Some("0.50s-3.00s"), None)).unwrap();
        assert_eq!(said(&p.words), "so we open the box. Done.");
    }

    #[test]
    fn a_piece_may_stay_longer_than_its_words() {
        let (w, l) = talk(&SAID);
        let p = plan(&w, &l, &ask(Some("First .. it +0.8s | then .. now"), None, Some(0.25))).unwrap();
        assert!(p.pieces.len() == 2 && (p.pieces[0].from + p.pieces[0].long - 2.3).abs() < 0.05, "{p:?}");
        let no = plan(&w, &l, &ask(Some("First .. it +2s"), None, None)).unwrap_err();
        assert!(no.contains("\"um,\" comes 1.0 s after \"it,\"") && no.contains("at most +0.9s"), "{no}");
        let p = plan(&w, &l, &ask(Some("First .. it +0.8s | then .. now"), Some("open it"), None)).unwrap();
        assert!(p.long < 3.0 && said(&p.words) == "First then plug it in now.", "{p:?}");
    }

    #[test]
    fn a_word_heard_too_early_keeps_its_place_in_the_cut() {
        let (mut w, l) = talk(&[("me.", 0.5, 0.9), ("It", 2.2, 2.3), ("knows", 2.35, 2.8), ("me.", 2.9, 3.3)]);
        w[1] = ("It".into(), 1.7, 2.15);
        w[2].1 = 2.15;
        let p = plan(&w, &l, &ask(None, None, Some(0.3))).unwrap();
        assert_eq!(said(&p.words), "me. It knows me.");
        assert!((p.words[1].1 - p.words[0].2 - 0.3).abs() < 0.05 && p.out.iter().all(|o| o.2.is_empty()), "{p:?}");
        assert!(super::talk(&w, Some(&l)).contains("2.19–3.30  It knows me."), "{}", super::talk(&w, Some(&l)));
    }

    #[test]
    fn a_word_alone_is_asked_about() {
        let (w, l) = talk(&[("So", 0.5, 0.8), ("yes.", 0.81, 1.2), ("Arm,", 1.7, 1.9), ("it", 2.1, 2.3), ("works.", 2.31, 2.9), ("And", 3.0, 3.2), ("there", 6.0, 6.3), ("it", 6.31, 6.5), ("is.", 6.51, 7.0)]);
        let text = alone(&w, &l);
        assert!(text.contains("\"Arm\" at 1.70 s stands alone") && text.contains("drop=\"Arm @1.70s\""), "{text}");
        assert!(text.contains("\"And\" is heard at 3.00 s, before a pause of 2.8 s") && text.contains("Begin that piece at \"there it is.\""), "{text}");
        assert_eq!(text.lines().count(), 2, "{text}");
        assert_eq!(plan(&w, &l, &ask(None, Some("Arm @1.70s"), None)).unwrap().words.len(), 8);
    }

    #[test]
    fn a_sentence_said_again_with_one_more_word_is_one_repeat() {
        let one = ["These", "are", "mine,", "the", "red", "one", "is", "late."];
        let two = ["These", "are", "mine,", "and", "the", "red", "one", "is", "late."];
        let at = |list: &[&str], from: f64| list.iter().enumerate().map(|(i, w)| (w.to_string(), from + i as f64 * 0.3, from + i as f64 * 0.3 + 0.2)).collect::<Vec<Word>>();
        let all = [at(&one, 0.5), at(&two, 4.5)].concat();
        let text = super::talk(&all, None);
        assert!(text.matches("Said again").count() == 1 && text.contains("drop=\"0.50s-2.80s\""), "{text}");
    }

    #[test]
    fn words_and_pauses_are_taken_out() {
        let (w, l) = talk(&SAID);
        let p = plan(&w, &l, &ask(None, Some("um"), Some(0.25))).unwrap();
        assert!(p.words.len() == 8 && !p.words.iter().any(|w| w.0 == "um,"), "{p:?}");
        assert!(p.long < 3.4 && p.long > 2.9, "{}", p.long);
        let p = plan(&w, &l, &ask(None, None, Some(0.25))).unwrap();
        assert!(p.words.len() == 9 && p.words.windows(2).all(|w| w[1].1 - w[0].2 < 0.32), "{p:?}");
    }

    #[test]
    fn a_piece_asked_for_by_seconds_stays_whole() {
        let (w, l) = talk(&SAID);
        let long = |p: &Plan| p.pieces.iter().map(|x| x.long).collect::<Vec<_>>();
        let p = plan(&w, &l, &ask(Some("First .. it | 2.9s-3.8s | then plug it in"), None, Some(0.3))).unwrap();
        assert!(p.pieces.len() == 3 && (p.pieces[1].from - 2.9).abs() < 0.05 && (long(&p)[1] - 0.9).abs() < 0.05, "{p:?}");
        assert!(p.spared.as_deref().is_some_and(|s| s.contains("2.9s-3.8s of \"t.mp4\" stays whole")), "{:?}", p.spared);
        let p = plan(&w, &l, &ask(Some("0.4s-2.8s | then .. now"), None, Some(0.3))).unwrap();
        assert!(p.pieces.len() == 2 && long(&p)[0] > 2.1 && p.spared.is_some(), "{p:?}");
        let p = plan(&w, &l, &ask(Some("First .. um"), None, Some(0.3))).unwrap();
        assert!(p.long < 1.9 && p.spared.is_none(), "{p:?}");
        assert!(plan(&w, &l, &ask(Some("0.4s-1.6s"), None, Some(0.3))).unwrap().spared.is_none());
    }
}
