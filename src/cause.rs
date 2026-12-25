use crate::{
    expect::Pledge,
    film::{Film, Problem},
    sound::Source,
    formula::{self, Names},
    known::closest,
    parts,
    track::{self, Life, Who},
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
};

pub struct Cause {
    pub who: String,
    pub key: String,
    pub words: String,
    pub at: f64,
    pub film: f64,
    pub scene: Option<usize>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct Moment {
    pub scene: usize,
    pub id: String,
    pub what: What,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Starts,
    Lands,
    Ends,
    Leaves,
    Meets(String),
}

#[derive(Clone, Debug)]
pub struct Want {
    pub id: String,
    pub what: What,
    pub nth: Option<usize>,
    pub add: f64,
}

pub enum Miss {
    Name(String),
    Never(String),
}

pub struct Tag {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub close: usize,
    pub attrs: Vec<(String, usize, usize)>,
    pub up: Option<usize>,
    pub scene: Option<usize>,
}

type Built = Result<(Film, Vec<Problem>), String>;

#[derive(Clone)]
struct Item {
    tag: usize,
    key: String,
    words: String,
    want: Want,
    spot: (usize, usize),
    named: Option<String>,
    scene: Option<usize>,
    line: usize,
}

const EVENTS: [&str; 5] = ["starts", "lands", "ends", "leaves", "meets"];
const TIMES: [&str; 8] = ["tips", "at", "until", "start", "from", "to", "falls", "lands"];
const FAR: f64 = 5000.0;
const LONG: f64 = 60.0;

thread_local! {
    static DRAFT: Cell<bool> = const { Cell::new(false) };
}

pub fn draft() -> bool {
    DRAFT.get()
}

pub fn neat(t: f64) -> String {
    let s = format!("{t:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn scan(src: &str) -> Vec<Tag> {
    let mut out: Vec<Tag> = vec![];
    let mut open: Vec<usize> = vec![];
    let (mut at, mut scenes) = (0, 0);
    while let Some(i) = src[at..].find('<').map(|i| at + i) {
        let tail = &src[i + 1..];
        if tail.starts_with("!--") {
            at = src[i..].find("-->").map_or(src.len(), |k| i + k + 3);
            continue;
        }
        if let Some(name) = tail.strip_prefix('/') {
            let name = name[..name.find('>').unwrap_or(0)].trim().to_ascii_lowercase();
            if let Some(k) = open.iter().rposition(|t| out[*t].name == name) {
                open.drain(k..).for_each(|t| out[t].close = i);
            }
            at = i + 1;
            continue;
        }
        if !tail.starts_with(|c: char| c.is_ascii_alphabetic()) {
            at = i + 1;
            continue;
        }
        let Some(end) = parts::tag_end(tail) else { break };
        let head = &tail[..end];
        let name = head[..head.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(head.len())].to_ascii_lowercase();
        let mut attrs = vec![];
        let mut k = name.len();
        while let Some(e) = head[k..].find('=').map(|e| k + e) {
            let word = head[k..e].split_whitespace().last().unwrap_or("").to_ascii_lowercase();
            let rest = &head[e + 1..];
            let gap = rest.len() - rest.trim_start().len();
            let Some(q) = rest.trim_start().chars().next().filter(|c| matches!(c, '"' | '\'')) else {
                k = e + 1;
                continue;
            };
            let a = e + 1 + gap + 1;
            let Some(b) = head[a..].find(q).map(|b| a + b) else { break };
            attrs.push((word, i + 1 + a, i + 1 + b));
            k = b + 1;
        }
        let to = i + 1 + end + 1;
        if name == "scene" {
            open.retain(|t| out[*t].name == "film");
            scenes += 1;
        }
        let scene = if name == "scene" { Some(scenes - 1) } else { open.iter().rev().find_map(|t| out[*t].scene) };
        out.push(Tag { from: i, to, close: to, attrs, up: open.last().copied(), scene, name: name.clone() });
        at = to;
        if head.ends_with('/') || ["img", "br", "hr", "input", "let", "expect", "camera", "meta", "link"].contains(&name.as_str()) {
            continue;
        }
        if name == "style" {
            at = src[to..].find("</style>").map_or(src.len(), |k| to + k);
        }
        let k = out.len() - 1;
        out[k].close = src.len();
        open.push(k);
    }
    out
}

impl Tag {
    pub fn get<'a>(&self, src: &'a str, key: &str) -> Option<&'a str> {
        self.attrs.iter().find(|a| a.0 == key).map(|a| &src[a.1..a.2])
    }
}

fn label(src: &str, t: &Tag) -> String {
    if let Some(id) = t.get(src, "id") {
        return format!("#{id}");
    }
    let said: String = if t.close > t.to { src[t.to..t.close].split('<').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ") } else { String::new() };
    if said.is_empty() {
        return format!("<{}>", t.name);
    }
    let cut: String = said.chars().take(24).collect();
    format!("<{}> \"{cut}{}\"", t.name, if cut.len() < said.len() { "…" } else { "" })
}

pub fn parse(v: &str) -> Result<Want, String> {
    const HOW: &str = "Say it like \"#lid lands\", \"#steam ends + 0.3s\" or \"#ball meets #cup\". The events are starts, lands, ends, leaves and meets";
    let v = v.trim();
    let cut = v.find(|c: char| c.is_whitespace() || c == '+').unwrap_or(v.len());
    let (id, rest) = v.split_at(cut);
    let mut words: Vec<String> = vec![];
    for w in rest.split_whitespace() {
        if w.starts_with('#') && !w.contains('+') {
            words.push(w.to_string());
            continue;
        }
        let mut cur = String::new();
        for c in w.chars() {
            if c == '+' || c == '-' {
                words.extend((!cur.is_empty()).then(|| std::mem::take(&mut cur)));
                words.push(c.to_string());
            } else {
                cur.push(c);
            }
        }
        words.extend((!cur.is_empty()).then_some(cur));
    }
    let mut it = words.into_iter().peekable();
    let Some(event) = it.next_if(|w| w != "+" && w != "-") else { return Err(format!("it names {id} but not what happens to it. {HOW}")) };
    let what = match event.to_ascii_lowercase().as_str() {
        "starts" => What::Starts,
        "lands" => What::Lands,
        "ends" => What::Ends,
        "leaves" => What::Leaves,
        "meets" => What::Meets(it.next().filter(|w| w.len() > 1 && w.starts_with('#')).ok_or(format!("\"meets\" needs the id of the other thing, like \"{id} meets #cup\""))?),
        w => {
            let near = match w {
                "begins" | "begin" | "appears" | "enters" | "moves" => Some("starts"),
                "stops" | "stop" | "finishes" | "done" | "settles" | "rests" => Some("ends"),
                "touches" | "hits" | "reaches" | "strikes" | "touch" | "hit" => Some("meets"),
                "exits" | "goes" | "disappears" | "gone" => Some("leaves"),
                "drops" | "arrives" | "falls" => Some("lands"),
                _ => closest(w, &EVENTS),
            };
            return Err(match near {
                Some("meets") => format!("\"{event}\" is not an event. Use meets and the id of the other thing: \"{id} meets #cup\""),
                Some(n) => format!("\"{event}\" is not an event. The nearest one is {n}: \"{id} {n}\""),
                None => format!("\"{event}\" is not an event. {HOW}"),
            });
        }
    };
    let nth = it.next_if(|w| w.parse::<usize>().is_ok()).and_then(|w| w.parse().ok());
    if nth == Some(0) {
        return Err("the first movement is number 1".into());
    }
    let mut add = 0.0;
    while let Some(sign) = it.next() {
        let n = it.next().filter(|_| sign == "+" || sign == "-").ok_or(format!("\"{sign}\" is not understood after the event. Only + or - and a time can follow, like \"{id} {event} + 0.3s\""))?;
        let s = n.parse::<f64>().or_else(|_| crate::style::seconds(&n)).map_err(|_| format!("\"{n}\" is not a time. Write \"{id} {event} {sign} 0.3s\""))?;
        add += if sign == "-" { -s } else { s };
    }
    Ok(Want { id: id.to_string(), what, nth, add })
}

pub fn says(v: &str) -> bool {
    let v = v.trim();
    v.starts_with('#') && v.split_whitespace().nth(1).is_some_and(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
}

fn timed(v: &str) -> usize {
    let whole = v.trim_end();
    match whole.rsplit_once(char::is_whitespace) {
        Some((time, high)) if high.parse::<f64>().is_ok_and(|h| h > 0.0) && parse(whole).is_err() && parse(time).is_ok() => time.trim_end().len(),
        _ => v.len(),
    }
}

fn beyond(v: &str) -> bool {
    says(v) && (v.contains('+') || v.contains(" - ") || v.split_whitespace().nth(1).is_some_and(|w| matches!(w.to_ascii_lowercase().as_str(), "lands" | "ends" | "leaves" | "meets")))
}

fn stay(film: &Film, who: Who, id: &str) -> String {
    track::arrives(film, who).map_or(String::new(), |t| format!(", or use \"{id} starts\", when it is first seen ({} s)", neat(t)))
}

pub fn moments(falls: &[(usize, crate::physics::Told)]) -> Vec<Moment> {
    let one = |scene: usize, e: &crate::physics::Event| {
        let what = match (e.what, &e.other) {
            ("starts", _) => What::Starts,
            ("lands", _) => What::Lands,
            ("ends", _) => What::Ends,
            ("meets", Some(o)) => What::Meets(o.clone()),
            _ => return None,
        };
        Some(Moment { scene, id: e.id.clone(), what, at: e.at })
    };
    falls.iter().flat_map(|(s, told)| told.events.iter().filter_map(move |e| one(*s, e))).collect()
}

fn given(all: &[Moment], w: &Want, scene: usize) -> Option<f64> {
    let same = |m: &&Moment| match (&m.what, &w.what) {
        (What::Meets(a), What::Meets(b)) => m.id == w.id && a == b || m.id == *b && *a == w.id,
        (a, b) => a == b && m.id == w.id,
    };
    let mut at: Vec<f64> = all.iter().filter(|m| m.scene == scene).filter(same).map(|m| m.at).collect();
    at.sort_by(f64::total_cmp);
    match w.nth {
        Some(n) => at.get(n - 1).copied(),
        None if w.what == What::Ends || w.what == What::Leaves => at.last().copied(),
        None => at.first().copied(),
    }
}

pub fn event(film: &Film, w: &Want, near: usize) -> Result<(usize, f64), Miss> {
    let find = |id: &str, near: usize| {
        track::find(film, id, near).ok_or_else(|| {
            let all = track::names(film);
            let list: Vec<&str> = all.iter().map(String::as_str).collect();
            let help = closest(id, &list).map_or_else(|| if list.is_empty() { "Nothing has an id yet".to_string() } else { format!("The ids here are {}", list.iter().take(12).copied().collect::<Vec<_>>().join(", ")) }, |n| format!("The nearest one is {n}"));
            Miss::Name(format!("nothing in this film has id=\"{}\". {help}", id.trim_start_matches('#')))
        })
    };
    if w.id == "#all" && w.what == What::Ends {
        let mine = film.moments.iter().filter(|m| m.id == "#all");
        return mine.clone().rfind(|m| m.scene <= near).or(mine.clone().next()).map(|m| (m.scene, m.at)).ok_or_else(|| Miss::Never("#all ends when everything that falls is still. Nothing falls here, or something still moves at the end of the scene".into()));
    }
    let who = find(&w.id, near)?;
    let s = who.scene();
    let id = &w.id;
    let dur = film.scenes[s].dur;
    if let Some(t) = given(&film.moments, w, s) {
        return Ok((s, t));
    }
    if let What::Meets(b) = &w.what {
        let other = find(b, s)?;
        if other.scene() != s {
            return Err(Miss::Never(format!("{id} and {b} are in different scenes, so they never meet")));
        }
        if who.solid() != other.solid() || matches!((who, other), (Who::Prop(_, a, _), Who::Prop(_, b, _)) if a != b) {
            return Err(Miss::Never(format!("{id} and {b} are not in the same space: one is inside a <world> and the other is not. Use an event of one of them, like \"{id} ends\"")));
        }
        return track::contact(film, who, other, w.nth.unwrap_or(1)).map(|t| (s, t)).map_err(|(d, t, _)| {
            Miss::Never(if d >= track::NEVER {
                format!("{id} and {b} are never on screen together, so they never meet")
            } else if w.nth.is_some_and(|n| n > 1) {
                format!("{id} and {b} do not meet {} times", w.nth.unwrap_or(1))
            } else if d <= track::close(who) {
                format!("{id} and {b} already touch at {} s, before anything moves, so there is no moment when they meet", neat(t))
            } else {
                format!("{id} and {b} never touch. They come closest at {} s, {} apart. Move one of them that much further", neat(t), track::far(who, d))
            })
        });
    }
    if w.what == What::Leaves {
        let out = track::leaving(film, who).into_iter().reduce(f64::max);
        return Ok((s, out.or_else(|| track::gone(film, who)).unwrap_or(dur)));
    }
    let Life { goes, loops } = track::life(film, who);
    let verb = match w.what { What::Lands => "lands", What::Ends => "ends", _ => "starts" };
    if goes.is_empty() {
        if w.what == What::Starts {
            return loops.or_else(|| track::arrives(film, who)).map(|t| (s, t)).ok_or_else(|| Miss::Never(format!("{id} is never seen in its scene, so it never starts")));
        }
        return Err(Miss::Never(if loops.is_some() { format!("{id} repeats for ever, so it never {verb}. Use \"{id} starts\", or give its animation a number of times") } else { format!("{id} does not move, so it never {verb}. Give it a movement, like style=\"animation: drop 0.7s both\"{}", stay(film, who, id)) }));
    }
    let k = w.nth.map_or(if w.what == What::Ends { goes.len() } else { 1 }, |n| n);
    let Some(g) = goes.get(k - 1) else {
        let list = goes.iter().map(|g| format!("{} to {} s", neat(g.from), neat(g.to))).collect::<Vec<_>>().join(", ");
        return Err(Miss::Never(format!("{id} has no movement number {k}. It moves {}: {list}", if goes.len() == 1 { "once".into() } else { format!("{} times", goes.len()) })));
    };
    let t = match w.what { What::Starts => g.from, What::Lands => g.land, _ => g.to };
    if g.open && w.what != What::Starts && t >= g.to - 1e-6 {
        return Err(Miss::Never(format!("{id} is still moving when its scene ends at {} s, so it never {verb}. Let it stop earlier, or make the scene longer", neat(dur))));
    }
    Ok((s, t))
}

fn value(film: &Film, it: &Item, voice: Option<usize>) -> Result<f64, Miss> {
    let (s, t) = event(film, &it.want, it.scene.unwrap_or(0))?;
    let t = t + it.want.add;
    if it.scene == Some(s) && voice.is_none() {
        return Ok(t);
    }
    let base = it.scene.map_or(0.0, |k| film.scenes.get(k).map_or(0.0, |s| s.start));
    let mut t = film.scenes[s].start + t - base;
    if let Some(v) = voice.filter(|v| *v > 0) {
        let before = film.cues.iter().filter(|c| c.speech && matches!(c.source, Source::File(..))).nth(v - 1).map_or(0.0, |c| c.end - base);
        t -= before.max(0.0);
    }
    Ok(t)
}

fn words(v: &str, all: bool, out: &mut HashSet<String>) {
    let (mut deep, mut cur) = (all as i32, String::new());
    for c in v.chars().chain([' ']) {
        if deep > 0 && (c.is_alphanumeric() || c == '_') {
            cur.push(c.to_ascii_lowercase());
            continue;
        }
        if !cur.is_empty() {
            out.insert(std::mem::take(&mut cur));
        }
        deep += (c == '{') as i32 - (c == '}') as i32;
    }
}

struct Page<'a> {
    src: &'a str,
    tags: &'a [Tag],
    items: &'a [Item],
}

impl Page<'_> {
    fn found(&self, id: &str, near: usize) -> Option<usize> {
        let id = id.trim_start_matches('#');
        (0..self.tags.len()).filter(|k| self.tags[*k].get(self.src, "id") == Some(id) && self.tags[*k].scene.is_some()).min_by_key(|k| {
            let s = self.tags[*k].scene.unwrap_or(0);
            if s <= near { near - s } else { 1000 + s }
        })
    }

    fn touching(&self, id: &str, near: usize, out: &mut Vec<usize>) {
        let Some(k) = self.found(id, near) else { return };
        let t = &self.tags[k];
        if t.name == "scene" {
            out.extend((0..self.items.len()).filter(|i| self.items[*i].tag == k && self.items[*i].key == "duration"));
            return;
        }
        let mut mine: Vec<usize> = (k..self.tags.len()).filter(|j| self.tags[*j].from < t.close.max(t.to)).collect();
        let mut up = t.up;
        while let Some(u) = up.filter(|u| self.tags[*u].name != "scene") {
            mine.push(u);
            up = self.tags[u].up;
        }
        let mut names = HashSet::new();
        for j in &mine {
            out.extend((0..self.items.len()).filter(|i| self.items[*i].tag == *j && self.items[*i].named.is_none()));
            if self.tags[*j].name != "let" {
                self.tags[*j].attrs.iter().for_each(|a| words(&self.src[a.1..a.2], false, &mut names));
            }
        }
        let lets: Vec<&(String, usize, usize)> = self.tags.iter().filter(|l| l.name == "let" && l.scene == t.scene).flat_map(|l| &l.attrs).collect();
        for _ in 0..8 {
            let before = names.len();
            for l in lets.iter().filter(|l| names.contains(&l.0)).collect::<Vec<_>>() {
                words(&self.src[l.1..l.2], true, &mut names);
            }
            if names.len() == before {
                break;
            }
        }
        out.extend((0..self.items.len()).filter(|i| self.items[*i].named.as_ref().is_some_and(|n| names.contains(n))));
    }

    fn needs(&self, i: usize, open: &[bool]) -> (Vec<usize>, bool) {
        let it = &self.items[i];
        let near = it.scene.unwrap_or(0);
        let mut out = vec![];
        self.touching(&it.want.id, near, &mut out);
        if let What::Meets(b) = &it.want.what {
            self.touching(b, near, &mut out);
        }
        let there = self.found(&it.want.id, near).and_then(|k| self.tags[k].scene);
        let mut clock = vec![];
        let long = |lo: usize, hi: usize, out: &mut Vec<usize>| out.extend((0..self.items.len()).filter(|k| self.items[*k].key == "duration" && self.items[*k].scene.is_some_and(|s| (lo..hi).contains(&s))));
        if let Some(s) = there {
            match it.scene {
                None => long(0, s, &mut clock),
                Some(n) if n != s => long(n.min(s), n.max(s), &mut clock),
                _ => {}
            }
            if self.tags.iter().any(|t| t.name == "scene" && t.scene == Some(s) && t.get(self.src, "id").is_some_and(|x| format!("#{x}") == it.want.id)) && it.want.what != What::Starts || it.want.what == What::Leaves {
                long(s, s + 1, &mut clock);
            }
        }
        clock.retain(|k| open[*k]);
        let must = !clock.is_empty();
        out.extend(clock);
        out.retain(|k| open[*k]);
        out.sort_unstable();
        out.dedup();
        (out, must)
    }
}

fn write(src: &str, tags: &[Tag], items: &[Item], vals: &[f64]) -> String {
    let mut order: Vec<usize> = (0..items.len()).filter(|i| items[*i].named.is_none()).collect();
    order.sort_by_key(|i| items[*i].spot.0);
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for i in order {
        let (a, b) = items[i].spot;
        out += &src[at..a];
        out += &format!("{:.5}s", vals[i].max(0.0));
        if items[i].key == "at" && tags[items[i].tag].name == "sound" {
            let q = &src[b..b + 1];
            out += &format!("{q} data-pf-at={q}{}", items[i].words);
        }
        at = b;
    }
    out += &src[at..];
    for (i, it) in items.iter().enumerate().filter(|x| x.1.named.is_some()) {
        out = out.replace(&src[it.spot.0..it.spot.1], &format!("{:.5}", vals[i]));
    }
    out
}

fn blank(src: &str, from: usize, to: usize) -> String {
    src[from..to].chars().map(|c| if c == '\n' { '\n' } else { ' ' }).collect()
}

fn lines(first: &str, key: &str, raw: &str) -> usize {
    [format!("{key}=\"{raw}\""), format!("{key}='{raw}'"), raw.to_string()].iter().find_map(|p| first.find(p.as_str())).map_or(0, |i| first[..i].matches('\n').count() + 1)
}

fn told(place: &str, it: &Item, m: String) -> Problem {
    let line = if it.line > 0 { format!(" (line {})", it.line) } else { String::new() };
    Problem { error: true, code: "cause", text: format!("{}=\"{}\"{line}: {m}", it.key, it.words), place: place.to_string(), time: None }
}

pub fn solve(first: &str, build: &mut dyn FnMut(&str) -> Built) -> Built {
    let mut src = first.to_string();
    let mut tokens: Vec<(String, String)> = vec![];
    if first.contains("<let") {
        let mut swaps = vec![];
        for t in scan(first).iter().filter(|t| t.name == "let") {
            for (_, a, b) in t.attrs.iter().filter(|a| says(&first[a.1..a.2])) {
                swaps.push((*a, *b));
            }
        }
        for (a, b) in swaps.into_iter().rev() {
            let name = format!("pfcause{}z", tokens.len());
            tokens.push((name.clone(), src[a..b].to_string()));
            src.replace_range(a..b, &name);
        }
    }
    let mut src = formula::repeat(&formula::tidy(&src), &Names::new(), &mut 20_000_000)?;
    let mut problems: Vec<Problem> = vec![];
    let mut pledges = vec![];
    if src.contains("<expect") {
        let tags = scan(&src);
        for t in tags.iter().filter(|t| t.name == "expect") {
            let head = src[t.from..t.to].to_string();
            let attrs = t.attrs.iter().map(|a| (a.0.clone(), src[a.1..a.2].to_string())).collect();
            let line = first.find(&head).map_or(0, |i| first[..i].matches('\n').count() + 1);
            pledges.push(Pledge { scene: t.scene, attrs, line, text: head.split_whitespace().collect::<Vec<_>>().join(" ") });
        }
        for t in tags.iter().rev().filter(|t| t.name == "expect") {
            let end = if src[t.to..].starts_with("</expect>") { t.to + 9 } else { t.to };
            let gap = blank(&src, t.from, end);
            src.replace_range(t.from..end, &gap);
        }
    }
    let hint = src.contains("=\"#") || src.contains("='#") || src.contains("=\" #") || !tokens.is_empty();
    let tags = if hint { scan(&src) } else { vec![] };
    let mut items: Vec<Item> = vec![];
    for (k, t) in tags.iter().enumerate() {
        for (key, a, b) in &t.attrs {
            let v = &src[*a..*b];
            let named = t.name == "let";
            let raw = if named {
                let bare = v.trim_matches(['{', '}']);
                let Some(x) = tokens.iter().find(|x| x.0 == bare) else { continue };
                x.1.clone()
            } else {
                let time = TIMES.contains(&key.as_str()) || key == "duration" && t.name == "scene";
                let sure = ["at", "until", "start", "duration"].contains(&key.as_str());
                if !time || !v.trim().starts_with('#') || !sure && !says(v) || t.name == "mark" && !beyond(v) {
                    continue;
                }
                v[..if key == "lands" { timed(v) } else { v.len() }].to_string()
            };
            let line = lines(first, key, &raw);
            let mut it = Item { tag: k, key: key.clone(), words: raw.trim().to_string(), want: Want { id: String::new(), what: What::Starts, nth: None, add: 0.0 }, spot: (*a, if named { *b } else { a + raw.len() }), named: named.then(|| key.clone()), scene: t.scene, line };
            if named {
                let open = v.find("pfcause").unwrap_or(0);
                it.spot = (a + open, a + v.trim_end_matches('}').len());
            }
            match parse(&raw) {
                Ok(w) => it.want = w,
                Err(m) => problems.push(told(&label(&src, t), &it, m)),
            }
            items.push(it);
        }
    }
    if items.is_empty() {
        let (mut film, bad) = build(&src)?;
        film.pledges = pledges;
        return Ok((film, bad));
    }
    let page = Page { src: &src, tags: &tags, items: &items };
    let place = |i: usize| if items[i].named.is_some() { "<let>".to_string() } else { label(&src, &tags[items[i].tag]) };
    let mut voices: HashMap<usize, usize> = HashMap::new();
    tags.iter().enumerate().filter(|t| t.1.name == "voice" && t.1.scene.is_some()).enumerate().for_each(|(n, (k, _))| {
        voices.insert(k, n);
    });
    let voice = |i: usize| {
        let n = *voices.get(&items[i].tag)?;
        let same = voices.iter().any(|(k, m)| *m + 1 == n && tags[*k].scene == items[i].scene);
        Some(if same { n } else { 0 })
    };
    let n = items.len();
    let mut open: Vec<bool> = items.iter().map(|i| !i.want.id.is_empty()).collect();
    let mut vals: Vec<f64> = vec![0.0; n];
    let safe = |i: usize| match items[i].key.as_str() {
        "duration" => 4.0,
        "until" | "to" if items[i].named.is_none() => 3600.0,
        _ => 0.0,
    };
    (0..n).filter(|i| !open[*i]).for_each(|i| vals[i] = safe(i));
    let mark = {
        let mut text: Vec<String> = items.iter().map(|i| format!("{} {} {}", i.tag, i.key, i.words)).collect();
        for (k, part) in src.split("<shot").enumerate() {
            let rest = if k == 0 { part } else { part.split_once('>').map_or("", |p| p.1) };
            text.extend(rest.split_whitespace().map(str::to_string));
        }
        text.join(" ")
    };
    let who = items.iter().map(|i| format!("{:?} {} {}", i.scene, i.key, i.words)).collect::<Vec<_>>().join("\n");
    let (mut sure, mut near) = (false, false);
    if let Some(k) = KNOWN.with_borrow(|k| k.as_ref().filter(|k| k.0 == mark || k.3 == who).cloned()) {
        near = k.0 != mark;
        (vals, sure) = (k.1, k.2 && !near);
        open.fill(false);
    }
    let mut try_with = |vals: &[f64]| -> Built {
        let was = DRAFT.replace(true);
        let made = build(&write(&src, &tags, &items, vals));
        DRAFT.set(was);
        made
    };
    while open.contains(&true) {
        let now: Vec<f64> = (0..n).map(|i| if !open[i] { vals[i] } else if items[i].key == "duration" { LONG } else { FAR + 100.0 * i as f64 }).collect();
        let film = try_with(&now)?.0;
        let mut got = false;
        let mut stuck: Vec<(usize, Vec<usize>, Option<String>)> = vec![];
        let was = open.clone();
        for i in (0..n).filter(|i| was[*i]) {
            let (needs, must) = page.needs(i, &was);
            if must {
                stuck.push((i, needs, None));
                continue;
            }
            match value(&film, &items[i], voice(i)) {
                Ok(v) if v < FAR - 1000.0 && (needs.is_empty() || items[i].want.what != What::Leaves && (items[i].want.what != What::Ends || items[i].want.nth.is_some())) => {
                    (vals[i], open[i], got) = (v, false, true);
                }
                Err(Miss::Name(m)) => {
                    problems.push(told(&place(i), &items[i], m));
                    (vals[i], open[i], got) = (safe(i), false, true);
                }
                Err(Miss::Never(m)) if needs.is_empty() => {
                    problems.push(told(&place(i), &items[i], m));
                    (vals[i], open[i], got) = (safe(i), false, true);
                }
                Err(Miss::Never(m)) => stuck.push((i, needs, Some(m))),
                Ok(_) => stuck.push((i, needs, None)),
            }
        }
        if got {
            continue;
        }
        let next = |i: usize| stuck.iter().find(|s| s.0 == i).and_then(|s| s.1.iter().copied().find(|k| open[*k]));
        let mut path = vec![stuck[0].0];
        while let Some(k) = next(path[path.len() - 1]) {
            if let Some(a) = path.iter().position(|p| *p == k) {
                path.drain(..a);
                break;
            }
            path.push(k);
        }
        if let ([only], Some(m)) = (&path[..], stuck.iter().find(|s| s.0 == path[0]).and_then(|s| s.2.clone())) {
            if matches!(items[*only].want.what, What::Meets(_)) || !stuck.iter().any(|s| s.0 == *only && s.1.contains(only)) {
                problems.push(told(&place(*only), &items[*only], m));
                (vals[*only], open[*only]) = (safe(*only), false);
                continue;
            }
        }
        let name = |i: usize| format!("{}{}=\"{}\"{}", place(i) + " ", items[i].key, items[i].words, if items[i].line > 0 { format!(" on line {}", items[i].line) } else { String::new() });
        let mut text = if path.len() == 1 { format!("{} waits for itself", name(path[0])) } else { format!("these wait for each other in a circle: {}, and that waits for the first again", path.iter().map(|i| name(*i)).collect::<Vec<_>>().join(", which waits for ")) };
        text += &format!(". Give {} a time in seconds, like {}=\"{}\"", if path.len() == 1 { "it" } else { "one of them" }, items[path[0]].key, if items[path[0]].named.is_some() { "0.5" } else if items[path[0]].key == "duration" { "4s" } else { "0.5s" });
        problems.push(Problem { error: true, code: "cause", text, place: place(path[0]), time: None });
        for i in path {
            (vals[i], open[i]) = (safe(i), false);
        }
    }
    let good: Vec<usize> = (0..n).filter(|i| !items[*i].want.id.is_empty()).collect();
    if problems.is_empty() && !sure {
        for turn in 0..=n + 8 {
            let film = try_with(&vals)?.0;
            let mut worst = (0.0, 0);
            for i in &good {
                match value(&film, &items[*i], voice(*i)) {
                    Ok(v) => {
                        let d = (v - vals[*i]).abs();
                        if d > worst.0 {
                            worst = (d, *i);
                        }
                        vals[*i] = v;
                    }
                    Err(Miss::Name(m) | Miss::Never(m)) => {
                        problems.push(told(&place(*i), &items[*i], m));
                        vals[*i] = safe(*i);
                    }
                }
            }
            if worst.0 < 0.002 || !problems.is_empty() {
                break;
            }
            if turn == n + 8 {
                problems.push(told(&place(worst.1), &items[worst.1], "this time never settles, because what it waits for moves with it. Give it a time in seconds".into()));
            }
        }
    }
    if near && !problems.is_empty() {
        keep(true);
        return solve(first, build);
    }
    let (mut film, mut bad) = build(&write(&src, &tags, &items, &vals))?;
    if problems.is_empty() {
        let still = |i: &Item| !matches!(i.want.what, What::Leaves | What::Starts) || track::find(&film, &i.want.id, i.scene.unwrap_or(0)).is_some_and(|w| !w.solid());
        let all = items.iter().all(still);
        KNOWN.with_borrow_mut(|k| if let Some(k) = k { *k = (mark, vals.clone(), all, who) });
        for i in 0..n {
            let it = &items[i];
            let scene = it.scene.and_then(|k| film.scenes.get(k));
            let base = scene.map_or(0.0, |s| s.start) + voice(i).filter(|v| *v > 0).and_then(|v| film.cues.iter().filter(|c| c.speech).nth(v - 1)).map_or(0.0, |c| c.end - scene.map_or(0.0, |s| s.start));
            let dur = scene.map_or(film.dur, |s| s.dur);
            if vals[i] < -0.002 && it.key != "duration" && it.named.is_none() {
                film.notes.push(Problem { error: false, code: "cause", text: format!("{}=\"{}\" comes out {} s before this scene begins, so it happens at once. Refer to something later, or put this in the scene before", it.key, it.words, neat(-vals[i])), place: place(i), time: Some((base, base)) });
            }
            if ["at", "start", "from"].contains(&it.key.as_str()) && it.named.is_none() && vals[i] > dur - 0.02 && it.scene.is_some() {
                let mut p = told(&place(i), it, format!("this comes out at {} s, but its scene ends at {} s, so it is never seen. Give the scene duration=\"{:.1}s\", or duration=\"{}\" so that it always waits", neat(vals[i]), neat(dur), vals[i] + 1.5, if it.want.add > 0.0 { format!("{} + {}s", it.words.split(['+']).next().unwrap_or("").trim(), neat(it.want.add + 1.5)) } else { format!("{} + 1.5s", it.words) }));
                p.time = Some((base + vals[i], base + vals[i]));
                bad.push(p);
            }
            film.causes.push(Cause { who: place(i), key: it.key.clone(), words: it.words.clone(), at: vals[i].max(0.0), film: base + vals[i].max(0.0), scene: it.scene, line: it.line });
        }
    }
    bad.extend(problems);
    film.pledges = pledges;
    Ok((film, bad))
}

type Solved = (String, Vec<f64>, bool, String);

thread_local! {
    static KNOWN: std::cell::RefCell<Option<Solved>> = const { std::cell::RefCell::new(None) };
}

pub fn keep(on: bool) {
    KNOWN.set(on.then(Default::default));
}

pub fn tell(film: &Film) -> String {
    if film.causes.is_empty() {
        return String::new();
    }
    let mut order: Vec<&Cause> = film.causes.iter().collect();
    order.sort_by(|a, b| a.film.total_cmp(&b.film));
    let mut out = String::from("\nTimes worked out from a cause:\n");
    for c in order {
        let here = if (c.film - c.at).abs() > 0.005 && c.scene.is_some() { format!(", {} s in its scene", neat(c.at)) } else { String::new() };
        let line = if c.line > 0 { format!("  line {}", c.line) } else { String::new() };
        out += &format!("{:.2} s  {} {}  when {}{here}{line}\n", c.film, c.who, c.key, c.words);
    }
    out
}

fn short(c: &Cause) -> String {
    format!("{} {:.2} s (when {})", c.key, c.film, c.words)
}

pub fn of(film: &Film, scene: usize, name: &str) -> String {
    let id = name.split(' ').next().unwrap_or("");
    let all: Vec<String> = film.causes.iter().filter(|c| c.scene == Some(scene) && c.who == id).map(short).collect();
    if all.is_empty() { String::new() } else { format!("  {}", all.join(", ")) }
}

pub fn rest(film: &Film, scene: usize, told: &[&str]) -> String {
    let told: HashSet<&str> = told.iter().filter_map(|n| n.split(' ').next()).collect();
    film.causes.iter().filter(|c| c.scene.is_none_or(|s| s == scene) && !told.contains(c.who.as_str())).map(|c| format!("{}  {}\n", c.who, short(c))).collect()
}

pub fn json(film: &Film, scene: usize) -> serde_json::Value {
    film.causes.iter().filter(|c| c.scene.is_none_or(|s| s == scene)).map(|c| serde_json::json!({"element": c.who, "attribute": c.key, "time": (c.film * 1000.0).round() / 1000.0, "when": c.words, "line": c.line})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_given_moment_is_used_before_a_measured_one() {
        let all = [("#ball", What::Lands, 1.4), ("#ball", What::Lands, 0.8), ("#ball", What::Meets("#cup".into()), 2.0), ("#ball", What::Ends, 3.0)].map(|(id, what, at)| Moment { scene: 1, id: id.into(), what, at });
        let at = |v: &str, scene: usize| given(&all, &parse(v).unwrap_or_else(|m| panic!("{m}")), scene);
        assert_eq!(at("#ball lands", 1), Some(0.8));
        assert_eq!(at("#ball lands 2", 1), Some(1.4));
        assert_eq!(at("#cup meets #ball", 1), Some(2.0));
        assert_eq!(at("#ball ends + 1s", 1), Some(3.0));
        assert_eq!(at("#ball lands", 0), None);
        assert_eq!(at("#cup lands", 1), None);
    }

    fn film(body: &str) -> String {
        format!("<film width=\"400\" height=\"400\"><style>div {{ position: absolute; left: 100px; top: 200px; width: 80px; height: 80px }}</style>{body}</film>")
    }

    fn times(src: &str) -> (Vec<f64>, Vec<String>) {
        let (film, bad) = crate::film::read(src, std::path::Path::new("cause-test.html")).unwrap_or_else(|m| panic!("{m}"));
        (film.causes.iter().map(|c| c.at).collect(), bad.iter().filter(|p| p.code == "cause").map(|p| p.text.clone()).collect())
    }

    fn world(size: &str, top: &str, angle: i32) -> String {
        film(&format!("<scene duration=\"6s\"><world light=\"soft\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"20 1 20\"/><mesh id=\"a\" shape=\"box\" size=\"{size}\" pos=\"0 {top} 0\" falls=\"0.5s\"/><mesh id=\"b\" shape=\"box\" size=\"0.5\" pos=\"3 0.25 0\" lands=\"#a ends + 1s\"/><shot on=\"a b\" angle=\"{angle}\"/></world><div at=\"#b lands\"></div></scene>"))
    }

    #[test]
    fn remembered_times_give_way_when_a_size_or_a_place_changes() {
        let all = [("1", "3", 0), ("1", "3", 20), ("0.4", "3", 20), ("0.4", "4.5", 20), ("1", "3", -10)].map(|(s, y, a)| world(s, y, a));
        let cold: Vec<_> = all.iter().map(|f| times(f)).collect();
        keep(true);
        let warm: Vec<_> = all.iter().map(|f| times(f)).collect();
        keep(false);
        assert_eq!(cold, warm);
        assert!(cold[0].0.len() == 2 && cold[0].1.is_empty() && cold[0] == cold[1] && cold[2] != cold[3], "{cold:?}");
    }

    #[test]
    fn a_circle_is_told_with_remembered_times_too() {
        let line = |a: &str| film(&format!("<scene duration=\"4s\"><div id=\"a\" at=\"{a}\" motion=\"fall\"></div><div id=\"b\" at=\"#a ends\" motion=\"fall\"></div></scene>"));
        let (good, circle) = (line("1s"), line("#b ends"));
        keep(true);
        let (first, wrong, again, after) = (times(&good), times(&circle), times(&circle), times(&good));
        keep(false);
        assert!(first.1.is_empty() && first == after, "{first:?} {after:?}");
        assert!(wrong.1.iter().any(|m| m.contains("wait for each other in a circle")) && wrong.1 == again.1, "{wrong:?}");
    }
}
