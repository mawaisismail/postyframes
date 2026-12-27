use crate::{
    check::{Moment, Read},
    film::{self, Film, Kind as Is, Problem},
    found::{self, Found},
    memo,
    past::{self, Log, Text},
    source::{self, Files, Kind, Patch, Source, Trace},
};
use serde_json::{Value, json};
use std::{cell::OnceCell, collections::BTreeMap, path::{Path, PathBuf}};
use vello_cpu::kurbo::Rect;

pub type Size = Option<(u32, u32)>;

pub struct Base {
    pub path: PathBuf,
    pub size: Size,
    pub src: Source,
    pub film: Film,
    pub found: Found,
    pub trace: OnceCell<Trace>,
}

pub struct Row {
    pub label: String,
    pub files: Files,
    pub bad: Option<String>,
    pub gone: Vec<Problem>,
    pub new: Vec<Problem>,
    pub worse: Vec<(Problem, Problem)>,
    pub other: Vec<(Problem, Problem)>,
    pub left: (usize, usize),
    pub shown: Vec<Problem>,
    pub differs: Option<f64>,
    pub moves: Vec<Shift>,
    pub same: usize,
    pub broken: Vec<String>,
    pub film: Option<Film>,
    pub found: Option<Found>,
}

#[derive(Clone, Debug)]
pub struct Shift {
    pub key: String,
    pub label: String,
    pub tells: Vec<String>,
    pub far: f64,
    pub own: bool,
}

pub fn build(files: &Files, path: &Path, size: Size) -> Result<(Film, String), String> {
    film::OLD.set(files[1..].iter().cloned().collect());
    let made = film::shaped(&files[0].1, path, size).and_then(|s| film::read(&s, path).map(|r| (r, s)));
    film::OLD.take();
    let ((film, bad), src) = made?;
    if bad.is_empty() { Ok((film, src)) } else { Err(bad.iter().take(3).map(|p| format!("{}: {}", p.place, p.text)).collect::<Vec<_>>().join(". ")) }
}

fn wishes(path: &Path, files: &Files) -> String {
    past::whole(path, &Text { film: files[0].1.clone(), parts: files[1..].iter().cloned().collect() })
}

impl Base {
    pub fn open(path: &Path, size: Size) -> Result<Base, String> {
        memo::open(&home(path), true);
        let src = Source::read(source::gather(path)?);
        let (film, text) = build(&src.files, path, size).map_err(|m| format!("the film can't be read yet, so nothing can be tried on it: {m}"))?;
        let found = found::find(&film, &path.to_string_lossy(), Some(&text), &wishes(path, &src.files), false, None);
        Ok(Base { path: path.into(), size, src, film, found, trace: OnceCell::new() })
    }

    pub fn trace(&self) -> &Trace {
        self.trace.get_or_init(|| self.src.trace(&self.film, &self.path, self.size))
    }

    pub fn run(&self, label: &str, files: Files, touched: &[usize]) -> Row {
        let mut row = Row { label: label.into(), files, bad: None, gone: vec![], new: vec![], worse: vec![], other: vec![], left: (0, 0), shown: vec![], differs: None, moves: vec![], same: 0, broken: vec![], film: None, found: None };
        let (film, text) = match build(&row.files, &self.path, self.size) {
            Ok(x) => x,
            Err(m) => {
                row.bad = Some(m);
                return row;
            }
        };
        let found = found::find(&film, &self.path.to_string_lossy(), Some(&text), &wishes(&self.path, &row.files), false, Some(&self.film));
        let all = |f: &Found| f.list.iter().chain(&f.quiet).cloned().collect::<Vec<_>>();
        compare(&all(&self.found), &all(&found), &mut row);
        if found.quiet.is_empty() {
            row.shown = self.found.quiet.iter().filter(|q| found.list.iter().any(|p| p.code == q.code)).cloned().collect();
        }
        row.left.1 -= if found.quiet.is_empty() { 0 } else { row.left.1.min(found.quiet.len()) };
        let names: Vec<String> = touched.iter().map(|i| self.src.title(*i)).collect();
        (row.moves, row.same) = shifts((&self.film, &self.found), (&film, &found), &names);
        if row.moves.is_empty() {
            let look = |f: &Film, t: f64| crate::draw::fingerprint(&crate::draw::shot(f, t).ops);
            row.differs = self.found.moments.iter().step_by(4).map(|m| m.t).filter(|t| *t < film.end()).find(|t| look(&self.film, *t) != look(&film, *t));
        }
        (row.film, row.found) = (Some(film), Some(found));
        row
    }
}

pub fn home(path: &Path) -> PathBuf {
    path.parent().unwrap_or(Path::new("")).join(".postyframes")
}

fn fact(p: &Problem) -> &str {
    if p.code == "words-over-3d" { p.text.split_once(" s, worst at ").map_or(p.text.as_str(), |x| x.0) } else { &p.text }
}

pub fn subject(p: &Problem) -> String {
    let mut out = format!("{} {} ", p.code, p.place);
    let mut quote = false;
    for word in fact(p).split_inclusive(' ') {
        let odd = word.matches('"').count() % 2 == 1;
        let free = !quote && !word.starts_with(['#', '.', '"']) && word.chars().any(|c| c.is_ascii_digit());
        out += if free { "0 " } else { word };
        quote ^= odd;
    }
    out
}

fn head(p: &Problem) -> String {
    if p.code == "sparse" {
        return format!("sparse {} ", p.place);
    }
    let s = subject(p);
    let cut = [" is ", " sits ", " sticks ", " almost ", " has ", " in the drawing ", " runs ", " run ", " drifts "].iter().filter_map(|w| s.find(w)).min();
    cut.map_or(s.clone(), |i| s[..i].to_string())
}

fn numbers(p: &Problem) -> Vec<f64> {
    let mut quote = false;
    let mut out = vec![];
    let text = if p.code == "words-over-3d" { fact(p).rsplit_once(" for ").map_or("", |x| x.1) } else { &p.text };
    for word in text.split(' ') {
        if !quote && !word.starts_with(['#', '.', '"']) && (p.code != "sparse" || word.contains('%')) {
            let t: String = word.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            out.extend(t.trim_end_matches('.').parse::<f64>());
        }
        quote ^= word.matches('"').count() % 2 == 1;
    }
    out
}

fn weigh(a: &Problem, b: &Problem) -> i8 {
    if a.error != b.error {
        return if b.error { 1 } else { -1 };
    }
    let (p, q) = match (numbers(a).first().copied(), numbers(b).first().copied()) {
        (Some(p), Some(q)) => (p, q),
        _ => return 0,
    };
    let low = matches!(a.code, "contrast" | "too-small" | "too-fast" | "too-faint" | "small" | "small-open" | "small-close" | "empty" | "sparse" | "small-3d" | "music-short" | "voice-short");
    let (p, q) = if low { (-p, -q) } else { (p, q) };
    let room = p.abs().max(q.abs()) * 0.03 + 0.06;
    if q > p + room { 1 } else if q < p - room { -1 } else { 0 }
}

fn compare(a: &[Problem], b: &[Problem], row: &mut Row) {
    let mut free: Vec<Option<&Problem>> = b.iter().map(Some).collect();
    let mut lost: Vec<&Problem> = vec![];
    let near = |p: &Problem, q: &Problem| p.time.map_or(0.0, |t| t.0) - q.time.map_or(0.0, |t| t.0);
    let mut pairs: Vec<(&Problem, &Problem)> = vec![];
    for p in a {
        let hit = (0..free.len()).filter(|i| free[*i].is_some_and(|q| q.code == p.code && subject(q) == subject(p))).min_by(|x, y| free[*x].map_or(9e9, |q| near(p, q).abs()).total_cmp(&free[*y].map_or(9e9, |q| near(p, q).abs())));
        match hit.and_then(|i| free[i].take()) {
            Some(q) => pairs.push((p, q)),
            None => lost.push(p),
        }
    }
    for p in lost {
        match (0..free.len()).find(|i| free[*i].is_some_and(|q| q.code == p.code && head(q) == head(p))).and_then(|i| free[i].take()) {
            Some(q) => pairs.push((p, q)),
            None => row.gone.push(p.clone()),
        }
    }
    row.new = free.into_iter().flatten().cloned().collect();
    for (p, q) in pairs {
        match weigh(p, q) {
            1 => row.worse.push((p.clone(), q.clone())),
            0 if fact(p) == fact(q) => {}
            _ => row.other.push((p.clone(), q.clone())),
        }
        if q.error { row.left.0 += 1 } else { row.left.1 += 1 }
    }
}

pub struct Life {
    label: String,
    parent: Option<String>,
    pub from: f64,
    pub to: f64,
    pub mid: Rect,
    size: f64,
    pub seen: f64,
    track: Vec<(i64, Rect, f64)>,
    look: u64,
    tint: Option<[f64; 3]>,
    said: String,
}

fn track(on: &[&Seen]) -> Vec<(i64, Rect, f64)> {
    on.iter().map(|s| ((s.t * 1000.0).round() as i64, s.r, s.size)).collect()
}

fn shared(a: &Life, b: &Life) -> Option<[(Rect, f64); 2]> {
    let on: Vec<(&(i64, Rect, f64), &(i64, Rect, f64))> = a.track.iter().filter_map(|x| b.track.binary_search_by_key(&x.0, |y| y.0).ok().map(|k| (x, &b.track[k]))).collect();
    let of = |l: Vec<&(i64, Rect, f64)>| {
        let half = |get: &dyn Fn(&(i64, Rect, f64)) -> f64| middle(l.iter().map(|x| get(x)).collect());
        (Rect::new(half(&|x| x.1.x0), half(&|x| x.1.y0), half(&|x| x.1.x1), half(&|x| x.1.y1)), half(&|x| x.2))
    };
    (on.len() > 2).then(|| [of(on.iter().map(|x| x.0).collect()), of(on.iter().map(|x| x.1).collect())])
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

struct Seen {
    t: f64,
    r: Rect,
    size: f64,
    seen: f64,
    look: u64,
}

fn lives(film: &Film, moments: &[Moment]) -> BTreeMap<String, Life> {
    let mut all: BTreeMap<String, (String, Option<String>, Option<[f64; 3]>, String, Vec<Seen>)> = BTreeMap::new();
    let whole = film.w as f64 * film.h as f64;
    let step = 1.0 / film.fps as f64;
    for m in moments {
        for f in &m.facts {
            let s = &film.scenes[f.scene];
            let n = &s.nodes[f.node];
            let up = n.parents.last().map(|p| s.nodes[*p].key.clone());
            let t = m.t - s.start;
            let mut put = |key: String, label: String, up: Option<String>, tint: Option<[f64; 3]>, said: String, seen: Seen| all.entry(key).or_insert_with(|| (label, up, tint, said, vec![])).4.push(seen);
            let (r, size, tint, said) = match &n.kind {
                Is::Text(x) => {
                    let Some(r) = f.ink.iter().copied().reduce(|a, b| a.union(b)) else { continue };
                    (r, x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale, Some(std::array::from_fn(|i| f.color.components[i] as f64)), x.words.clone())
                }
                _ => (f.rect, 0.0, None, String::new()),
            };
            let text = said.split_whitespace().collect::<Vec<_>>().join(" ");
            put(n.key.clone(), n.label.clone(), up, tint, text, Seen { t, r, size, seen: f.opacity, look: f.look });
            if let Is::Drawing(d) = &n.kind {
                for (i, r, size, seen, _) in &f.words {
                    let Some(w) = &d.pieces[*i].word else { continue };
                    let tint = if let crate::vector::Ink::Own(c) = d.pieces[*i].fill { Some(std::array::from_fn(|k| c.components[k] as f64)) } else { None };
                    put(format!("{} > {i}", n.key), format!("\"{}\"", w.0), Some(n.key.clone()), tint, w.0.clone(), Seen { t, r: *r, size: *size, seen: *seen, look: 0 });
                }
            }
            if let Is::Clip(c) = &n.kind
                && let Some(spots) = &c.spots {
                for (i, full, _) in &f.props {
                    let (name, named) = &spots.names[*i];
                    if *named && full.area() < whole * 6.0 {
                        put(format!("{} > {name}", n.key), name.clone(), Some(n.key.clone()), None, String::new(), Seen { t, r: *full, size: 0.0, seen: f.opacity, look: 0 });
                    }
                }
            }
        }
    }
    all.into_iter().map(|(key, (label, parent, tint, said, v))| {
        let top = v.iter().map(|s| s.seen).fold(0.0, f64::max);
        let on: Vec<&Seen> = v.iter().filter(|s| s.seen > top * 0.5).collect();
        let half = |get: &dyn Fn(&Seen) -> f64| middle(on.iter().map(|s| get(s)).collect());
        let mid = Rect::new(half(&|s| s.r.x0), half(&|s| s.r.y0), half(&|s| s.r.x1), half(&|s| s.r.y1));
        let look = v.iter().fold(0u64, |h, s| h.wrapping_mul(1099511628211).wrapping_add(s.look ^ (s.r.x0 * 8.0).round() as i64 as u64 ^ ((s.r.y0 * 8.0).round() as i64 as u64) << 20 ^ ((s.seen * 200.0).round() as u64) << 40));
        (key, Life { label, parent, from: on.first().map_or(0.0, |s| s.t), to: on.last().map_or(0.0, |s| s.t + step), mid, size: half(&|s| s.size), seen: top, track: track(&on), look, tint, said })
    }).collect()
}

pub fn groups(film: &Film) -> BTreeMap<String, Life> {
    use std::sync::atomic::Ordering;
    let step = 2.0 / film.fps as f64;
    let mut all: BTreeMap<(usize, usize, usize), Vec<Seen>> = BTreeMap::new();
    crate::draw::TELL.store(true, Ordering::Relaxed);
    for k in 0..(film.end() / step) as usize {
        let t = k as f64 * step;
        for f in crate::draw::shot(film, t).facts {
            let s = &film.scenes[f.scene];
            let Is::Drawing(d) = &s.nodes[f.node].kind else { continue };
            let mut now: BTreeMap<usize, (Rect, f64)> = BTreeMap::new();
            for (i, r, seen, _) in &f.parts {
                for g in d.pieces[*i].groups.iter().filter(|g| d.groups[**g].name.starts_with('#')) {
                    now.entry(*g).and_modify(|e| *e = (e.0.union(*r), e.1.max(*seen))).or_insert((*r, *seen));
                }
            }
            for (g, (r, seen)) in now {
                all.entry((f.scene, f.node, g)).or_default().push(Seen { t: t - s.start, r, size: 0.0, seen, look: 0 });
            }
        }
    }
    crate::draw::TELL.store(false, Ordering::Relaxed);
    all.into_iter().filter_map(|((s, n, g), v)| {
        let node = &film.scenes[s].nodes[n];
        let Is::Drawing(d) = &node.kind else { return None };
        let top = v.iter().map(|s| s.seen).fold(0.0, f64::max);
        let on: Vec<&Seen> = v.iter().filter(|s| s.seen > top * 0.5).collect();
        let half = |get: &dyn Fn(&Seen) -> f64| middle(on.iter().map(|s| get(s)).collect());
        let mid = Rect::new(half(&|s| s.r.x0), half(&|s| s.r.y0), half(&|s| s.r.x1), half(&|s| s.r.y1));
        Some((format!("{} > {}", node.key, d.groups[g].name), Life { label: d.groups[g].name.clone(), parent: Some(node.key.clone()), from: on.first().map_or(0.0, |s| s.t), to: on.last().map_or(0.0, |s| s.t + step), mid, size: 0.0, seen: top, track: track(&on), look: 0, tint: None, said: String::new() }))
    }).collect()
}

pub fn walk(x: f64, y: f64) -> String {
    [(x, "right", "left"), (y, "down", "up")].iter().filter(|p| p.0.abs() >= 1.0).map(|p| format!("{:.0} px {}", p.0.abs(), if p.0 > 0.0 { p.1 } else { p.2 })).collect::<Vec<_>>().join(" and ")
}

pub fn hex(c: [f64; 3]) -> String {
    format!("#{}", c.map(|v| format!("{:02x}", (v * 255.0).round().clamp(0.0, 255.0) as u8)).concat())
}

fn near(a: &str, b: &str) -> bool {
    a.split(" \"").next() == Some(b) || a == b || a.trim_matches('"') == b.trim_matches('"')
}

fn shifts((f, a): (&Film, &Found), (g, b): (&Film, &Found), names: &[String]) -> (Vec<Shift>, usize) {
    let (mut p, mut q) = (lives(f, &a.moments), lives(g, &b.moments));
    let drawn = |m: &BTreeMap<String, Life>, n: &BTreeMap<String, Life>| m.iter().any(|(k, x)| n.get(k).is_none_or(|y| y.look != x.look));
    let art = |film: &Film| film.scenes.iter().flat_map(|s| &s.nodes).any(|n| matches!(&n.kind, Is::Drawing(d) if d.groups.iter().any(|g| g.name.starts_with('#'))));
    if (art(f) || art(g)) && drawn(&p, &q) {
        p.extend(groups(f));
        q.extend(groups(g));
    }
    let reads = |film: &Film, r: &[Read]| -> BTreeMap<String, (f64, f64)> { r.iter().map(|r| { let k = &film.scenes[r.id.0].nodes[r.id.1].key; (r.piece.map_or(k.clone(), |i| format!("{k} > {i}")), (r.ratio, r.need)) }).collect() };
    let (one, two) = (reads(f, &a.reads), reads(g, &b.reads));
    let side = f.w.min(f.h) as f64;
    let mut out: Vec<(Shift, Option<String>, (f64, f64))> = vec![];
    let mut same = 0;
    for (k, x) in &p {
        let own = names.iter().any(|n| near(&x.label, n));
        let Some(y) = q.get(k) else {
            out.push((Shift { key: k.clone(), label: x.label.clone(), tells: vec!["is gone".into()], far: 1.0, own }, x.parent.clone(), (0.0, 0.0)));
            continue;
        };
        let mut tells = vec![];
        let [(was, had), (now, has)] = shared(x, y).unwrap_or([(x.mid, x.size), (y.mid, y.size)]);
        let d = now.center() - was.center();
        let grow = if had > 0.0 { has / had } else { (now.area().max(1.0) / was.area().max(1.0)).sqrt() };
        if x.said != y.said {
            tells.push(format!("says \"{}\"", y.said));
        }
        if d.hypot() >= 1.0 {
            tells.push(format!("{} (now x {:.0} y {:.0})", walk(d.x, d.y), now.x0, now.y0));
        }
        if (grow - 1.0).abs() > 0.005 {
            tells.push(if had > 0.0 { format!("letters {:.0} → {:.0} px", had, has) } else { format!("{:.0}×{:.0} → {:.0}×{:.0} px", was.width(), was.height(), now.width(), now.height()) });
        } else if had > 0.0 && (now.height() - was.height()).abs() > had * 0.5 {
            tells.push(format!("{} → {} lines", (was.height() / had).round().max(1.0), (now.height() / has).round().max(1.0)));
        }
        let (come, go) = (y.from - x.from, y.to - x.to);
        if come.abs() > 0.02 {
            tells.push(format!("comes {:.2} s {}, at {:.2} s", come.abs(), if come > 0.0 { "later" } else { "earlier" }, y.from));
        }
        if go.abs() > 0.02 {
            tells.push(format!("goes {:.2} s {}, at {:.2} s", go.abs(), if go > 0.0 { "later" } else { "earlier" }, y.to));
        }
        if (y.seen - x.seen).abs() > 0.02 {
            tells.push(format!("opacity {:.2} → {:.2}", x.seen, y.seen));
        }
        if let (Some(c), Some(e)) = (x.tint, y.tint)
            && hex(c) != hex(e) {
            tells.push(format!("colour {} → {}", hex(c), hex(e)));
        }
        if let (Some(c), Some(e)) = (one.get(k), two.get(k))
            && (c.0 - e.0).abs() > 0.15 {
            tells.push(format!("contrast {:.1} → {:.1} (needs {})", c.0, e.0, e.1));
        }
        if tells.is_empty() && x.look != y.look {
            tells.push("looks or moves differently".into());
        }
        if tells.is_empty() {
            same += 1;
            continue;
        }
        let far = d.hypot() / side + (grow - 1.0).abs() + come.abs() * 0.3 + go.abs() * 0.3;
        out.push((Shift { key: k.clone(), label: x.label.clone(), tells, far, own }, x.parent.clone(), (d.x.round(), d.y.round())));
    }
    for (k, y) in q.iter().filter(|y| !p.contains_key(y.0)) {
        out.push((Shift { key: k.clone(), label: y.label.clone(), tells: vec!["is new".into()], far: 0.5, own: names.iter().any(|n| near(&y.label, n)) }, y.parent.clone(), (0.0, 0.0)));
    }
    let held: Vec<(String, (f64, f64), usize)> = out.iter().map(|x| (x.0.key.clone(), x.2, x.0.tells.len())).collect();
    let mut hidden: BTreeMap<String, usize> = BTreeMap::new();
    let mut list: Vec<Shift> = vec![];
    for (s, up, d) in out {
        let twin = up.as_ref().and_then(|u| held.iter().find(|h| h.0 == *u));
        let vague = s.tells.len() == 1 && s.tells[0].starts_with("looks or");
        let mine = held.iter().any(|h| h.0.starts_with(&format!("{} > ", s.key)));
        if vague && mine {
            continue;
        }
        if let Some(t) = twin.filter(|t| t.1 == d && d != (0.0, 0.0) && s.tells.len() <= t.2 && !s.own) {
            *hidden.entry(t.0.clone()).or_default() += 1;
            continue;
        }
        list.push(s);
    }
    for s in &mut list {
        if let Some(n) = hidden.get(&s.key) {
            s.tells.push(format!("with {n} thing{} in it", if *n == 1 { "" } else { "s" }));
        }
    }
    list.sort_by(|a, b| b.own.cmp(&a.own).then(b.far.total_cmp(&a.far)));
    (list, same)
}

const VERBS: [&str; 14] = ["h1", "h2", "h3", "p", "span", "li", "div", "b", "em", "img", "svg", "world", "g", "strong"];

fn split_who(spec: &str, src: &Source) -> Result<(Vec<usize>, String, String), String> {
    let spec = spec.trim();
    let first = spec.chars().next().ok_or("an empty change. Write what, which value, the new value: \"#title font-size 180px\"")?;
    if matches!(first, '"' | '\'') {
        let end = spec[1..].find(first).ok_or(format!("{spec}: the words are missing their closing quote"))? + 1;
        return Ok((src.find(&spec[..=end]), spec[..=end].to_string(), spec[end + 1..].trim().to_string()));
    }
    let words: Vec<&str> = spec.split_whitespace().collect();
    if words[0] == "line" && words.len() > 1 {
        let who = format!("line {}", words[1]);
        return Ok((src.find(&who), who, words[2..].join(" ")));
    }
    let marked = |w: &str| w.starts_with(['#', '.']) && !w.trim_start_matches(['#', '.']).starts_with(|c: char| c.is_ascii_digit());
    let mut n = 0;
    if words[0] == "scene" && words.len() > 2 && !src.find(&format!("#{}", words[1].trim_start_matches('#'))).is_empty() {
        let who = format!("#{}", words[1].trim_start_matches('#'));
        return Ok((src.find(&who), who, words[2..].join(" ")));
    }
    while n < words.len() && (marked(words[n]) || (n > 0 && (VERBS.contains(&words[n]) || words[n] == ">"))) {
        n += 1;
    }
    let mut who = words[..n].join(" ");
    if n == 0 {
        let hit = src.find(words[0]);
        let solid = ["camera", "look", "fov", "orbit", "sun", "sunlight", "sky", "ground", "background", "haze", "light", "clear", "spot", "stars"];
        let worlds: Vec<usize> = (0..src.tags.len()).filter(|i| src.tags[*i].name == "world").collect();
        if solid.contains(&words[0].trim_end_matches(':')) && worlds.len() == 1 && words.get(1).is_none_or(|w| !src.tags[worlds[0]].attrs.iter().any(|a| a.name == *w)) {
            return Ok((worlds, "world".into(), spec.to_string()));
        }
        if hit.is_empty() {
            return Ok((vec![], words[0].to_string(), words[1..].join(" ")));
        }
        who = words[0].to_string();
        n = 1;
    }
    Ok((src.find(&who), who, words[n..].join(" ")))
}

pub fn css_name(name: &str) -> bool {
    let mut s = crate::style::Style::root(100.0);
    let u = crate::style::Units { em: 10.0, w: 100.0, h: 100.0 };
    name.starts_with("--") || crate::short::known(name) || crate::style::apply(&mut s, &mut crate::style::base_layout(), name, "\u{1}", &u).map_or_else(|m| !m.contains("not supported"), |_| true)
}

fn add(value: &str, d: f64) -> Option<String> {
    let v = value.trim();
    let show = |x: f64| { let t = format!("{x:.1}"); t.trim_end_matches('0').trim_end_matches('.').to_string() };
    if let Ok(n) = v.trim_end_matches("px").parse::<f64>() {
        return Some(format!("{}{}", show(n + d), if v.ends_with("px") { "px" } else { "" }));
    }
    let inner = v.strip_prefix('{').and_then(|v| v.strip_suffix('}')).filter(|v| !v.contains(['{', '}']))?;
    Some(format!("{{({inner}) {} {}}}", if d < 0.0 { "-" } else { "+" }, show(d.abs())))
}

fn moved(base: &Base, src: &Source, i: usize, (dx, dy): (f64, f64)) -> Result<Vec<(String, String, bool)>, String> {
    let t = &src.tags[i];
    let who = src.title(i);
    if src.solid(i) {
        return Err(format!("{who} is a 3D thing: give its pos, like \"{who} pos 0 1.2 0\""));
    }
    let mut out = vec![];
    if src.within(i, "svg") {
        let k = scale(base, i);
        for (name, d) in [("x", dx / k), ("y", dy / k)].into_iter().filter(|x| x.1.abs() > 0.05) {
            let (name, was) = match (t.name.as_str(), name) {
                ("text" | "rect" | "image" | "use", n) => (n.to_string(), src.attr(i, n).unwrap_or("0")),
                ("circle" | "ellipse", n) => (format!("c{n}"), src.attr(i, &format!("c{n}")).unwrap_or("0")),
                _ => {
                    let was = src.attr(i, "transform").unwrap_or("").trim().to_string();
                    let step = format!("translate({:.1} {:.1})", dx / k, dy / k);
                    return Ok(vec![("transform".into(), if was.is_empty() { step } else { format!("{step} {was}") }, true)]);
                }
            };
            out.push((name, add(was, d).ok_or(format!("{who}: the place {was} can't be moved by a number"))?, true));
        }
        return Ok(out);
    }
    let node = base.trace().node(i).first().copied().ok_or(format!("{who} is not laid out in the film"))?;
    let n = &base.film.scenes[node.0].nodes[node.1];
    let up = n.parents.last().map_or(Rect::ZERO, |p| base.film.scenes[node.0].nodes[*p].rect);
    let free = src.origin(i, "position").is_some_and(|o| matches!(src.value(&o), "absolute" | "fixed"));
    for (d, near, far, a, b) in [(dx, "left", "right", n.rect.x0 - up.x0, up.x1 - n.rect.x1), (dy, "top", "bottom", n.rect.y0 - up.y0, up.y1 - n.rect.y1)].into_iter().filter(|x| x.0.abs() > 0.05) {
        let has = |k: &str| src.origin(i, k).filter(|o| src.value(o) != "auto").map(|o| src.value(&o).to_string());
        let (one, two) = (has(near), has(far));
        if free {
            if one.is_some() || two.is_none() {
                out.push((near.to_string(), format!("{:.0}px", a + d), false));
            }
            if two.is_some() {
                out.push((far.to_string(), format!("{:.0}px", b - d), false));
            }
        } else {
            let was = one.unwrap_or("0px".into());
            out.push((near.to_string(), add(&was, d).ok_or(format!("{who}: {near} {was} can't be moved by a number"))?, false));
        }
    }
    Ok(out)
}

fn scale(base: &Base, i: usize) -> f64 {
    let svg = base.src.above(i).filter(|k| base.src.tags[*k].name == "svg").last();
    let node = svg.and_then(|s| base.trace().node(s).first().copied());
    node.and_then(|(s, n)| if let Is::Drawing(d) = &base.film.scenes[s].nodes[n].kind { let r = base.film.scenes[s].nodes[n].rect; Some((r.width() / d.view.width()).min(r.height() / d.view.height())) } else { None }).filter(|k| *k > 0.0).unwrap_or(1.0)
}

fn one(base: &Base, src: &Source, spec: &str) -> Result<(Vec<Patch>, Vec<usize>), String> {
    if let Some(rest) = spec.trim().strip_prefix('@') {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let [frames, name, value] = words[..] else { return Err(format!("{spec}: write the keyframes, the property and its new lowest value, like \"@sink opacity 0.7\"")) };
        let stops = src.stops(frames, name);
        let low = stops.iter().map(|s| s.2).fold(f64::INFINITY, f64::min);
        if stops.is_empty() {
            return Err(format!("no @keyframes {frames} sets {name} to a plain number. There is: {}", src.frames.iter().filter_map(|f| f.head.split_whitespace().nth(1).map(|n| format!("@{n}"))).collect::<Vec<_>>().join(", ")));
        }
        let on = (0..src.tags.len()).filter(|i| src.origin(*i, "animation").is_some_and(|o| !o.handed && src.value(&o).split([' ', ',']).any(|w| w == frames))).collect();
        return Ok((stops.into_iter().filter(|s| s.2 == low).map(|(file, at, _)| Patch { file, at, text: value.into() }).collect(), on));
    }
    let (hits, who, rest) = split_who(spec, src)?;
    if hits.is_empty() {
        return Err(format!("nothing in the film is called {who}. There is: {}", src.known()));
    }
    let (name, value) = rest.split_once([' ', ':', '=']).map_or((rest.as_str(), ""), |(a, b)| (a, b));
    let name = name.trim().trim_end_matches([':', '=']).to_string();
    let mut value = value.trim().trim_start_matches([':', '=']).trim().trim_end_matches(';').trim().to_string();
    if value.len() > 1 && value.starts_with(['"', '\'']) && value.ends_with(&value[..1]) && !value[1..value.len() - 1].contains(&value[..1]) {
        value = value[1..value.len() - 1].to_string();
    }
    if name.is_empty() || value.is_empty() {
        return Err(format!("{spec}: write which value and the new one, like \"{who} font-size 180px\", \"{who} at 2.1s\" or \"{who} move 0 -40\""));
    }
    let sheet = who.starts_with('.') && !who.contains('[') || who == "film";
    if sheet && css_name(&name) && !hits.iter().any(|i| src.tags[*i].attrs.iter().any(|a| a.name == name)) {
        let flat = |h: &str| h.split_whitespace().collect::<Vec<_>>().join(" ");
        let rule = (0..src.rules.len()).filter(|k| flat(&src.rules[*k].head) == who).max_by_key(|k| (src.rules[*k].decls.iter().any(|d| d.name == name), *k));
        if let Some(k) = rule.filter(|_| hits.len() > 1 || who == "film") {
            return Ok((vec![src.put_rule(k, &name, &value)], hits));
        }
    }
    if hits.len() > 1 && !sheet && !who.starts_with('#') {
        return Err(format!("{who} is {} things: {}. Name one, like {}", hits.len(), hits.iter().take(6).map(|i| format!("{} ({})", src.handle(*i), src.spot(*i))).collect::<Vec<_>>().join(", "), src.handle(hits[0])));
    }
    let mut out = vec![];
    for i in &hits {
        let t = &src.tags[*i];
        if name == "move" {
            let p: Vec<f64> = value.replace(',', " ").split_whitespace().filter_map(|v| v.trim_end_matches("px").parse().ok()).collect();
            let [dx, dy] = p[..] else { return Err(format!("{spec}: move needs two numbers, right and down: \"{who} move 0 -40\"")) };
            let mut files = src.files.clone();
            let mut now = None;
            for (n, v, plain) in moved(base, src, *i, (dx, dy))? {
                let s: &Source = now.as_ref().unwrap_or(src);
                files = s.with(&[if plain { s.put_attr(*i, &n, Some(&v)) } else { s.put(*i, &n, &v) }]);
                now = Some(Source::read(files.clone()));
            }
            out.extend(hunks(&src.files, &files));
            continue;
        }
        if name == "text" && !t.attrs.iter().any(|a| a.name == "text") {
            let inner = t.open.end..src.text(t.file, t.open.start..t.end).rfind("</").map_or(t.open.end, |e| t.open.start + e);
            if src.text(t.file, inner.clone()).contains('<') {
                return Err(format!("{who} holds other elements, so its words can't be changed in one go"));
            }
            out.push(Patch { file: t.file, at: inner, text: value.replace('&', "&amp;").replace('<', "&lt;") });
            continue;
        }
        let has = t.attrs.iter().any(|a| a.name == name);
        if matches!(value.as_str(), "remove" | "off!") {
            if has {
                out.push(src.put_attr(*i, &name, None));
            } else if let Some(d) = src.inline(*i).into_iter().rfind(|d| d.name == name) {
                let end = src.text(t.file, d.all.end..t.open.end).find(|c: char| c != ';' && c != ' ').map_or(d.all.end, |k| d.all.end + k);
                out.push(Patch { file: t.file, at: d.all.start..end, text: String::new() });
            } else {
                return Err(format!("{who} has no {name} of its own to remove"));
            }
            continue;
        }
        let drawn = src.within(*i, "svg");
        let styled = src.inline(*i).iter().any(|d| d.name == name) || src.origin(*i, &name).is_some_and(|o| !o.handed && matches!(o.kind, Kind::Rule(_)));
        if has && !(drawn && styled) || src.solid(*i) || drawn && !styled && name != "animation" || !css_name(&name) {
            out.push(src.put_attr(*i, &name, Some(&value)));
        } else {
            out.push(src.put(*i, &name, &value));
        }
    }
    Ok((out, hits))
}

pub fn hunks(a: &Files, b: &Files) -> Vec<Patch> {
    a.iter().zip(b).enumerate().filter(|(_, (x, y))| x.1 != y.1).map(|(k, (x, y))| {
        let (x, y) = (&x.1, &y.1);
        let mut i = x.bytes().zip(y.bytes()).take_while(|(p, q)| p == q).count();
        while !x.is_char_boundary(i) || !y.is_char_boundary(i) {
            i -= 1;
        }
        let mut j = x[i..].bytes().rev().zip(y[i..].bytes().rev()).take_while(|(p, q)| p == q).count();
        while !x.is_char_boundary(x.len() - j) || !y.is_char_boundary(y.len() - j) {
            j -= 1;
        }
        Patch { file: k, at: i..x.len() - j, text: y[i..y.len() - j].to_string() }
    }).collect()
}

pub fn changed(base: &Base, spec: &str) -> Result<(Files, Vec<usize>), String> {
    let mut files = base.src.files.clone();
    let mut touched = vec![];
    let mut now: Option<Source> = None;
    for part in crate::css::split_top(spec, ';') {
        let src = now.as_ref().unwrap_or(&base.src);
        let (patches, hits) = one(base, src, &part)?;
        files = src.with(&patches);
        touched.extend(hits);
        now = Some(Source::read(files.clone()));
    }
    if touched.is_empty() {
        return Err("no change was given. Write it like \"#title font-size 180px\"".into());
    }
    Ok((files, touched))
}

impl Row {
    pub fn clean(&self) -> bool {
        self.bad.is_none() && self.new.is_empty() && self.worse.is_empty() && self.broken.is_empty()
    }

    fn rank(&self) -> (usize, usize, usize, usize, usize, u64) {
        let bad = |l: &mut dyn Iterator<Item = &Problem>| { let mut n = (0, 0); l.for_each(|p| if p.error { n.0 += 1 } else { n.1 += 1 }); n };
        let new = bad(&mut self.new.iter().chain(self.worse.iter().map(|w| &w.1)));
        let gone = bad(&mut self.gone.iter());
        (usize::from(self.bad.is_some()), new.0, new.1 + self.broken.len(), 999 - gone.0.min(999), 999 - gone.1.min(999), (self.moves.iter().map(|m| m.far).sum::<f64>() * 1000.0) as u64)
    }
}

pub fn when(p: &Problem) -> String {
    p.time.map_or(String::new(), |(a, b)| if b - a < 0.05 { format!(" at {a:.2} s") } else { format!(" {a:.2}–{b:.2} s") })
}

pub fn brief(p: &Problem) -> String {
    let mut end = p.text.len();
    let mut quote = false;
    for (i, c) in p.text.char_indices() {
        quote ^= c == '"';
        if c == '.' && !quote && p.text[i + 1..].starts_with(' ') {
            end = i;
            break;
        }
    }
    let text: String = p.text[..end].chars().take(150).collect();
    format!("{} {}{}: {text}", if p.error { "error" } else { "warning" }, p.code, when(p))
}

fn tally(e: usize, w: usize) -> String {
    format!("{e} error{}, {w} warning{}", if e == 1 { "" } else { "s" }, if w == 1 { "" } else { "s" })
}

pub fn counts(list: &[Problem]) -> String {
    let e = list.iter().filter(|p| p.error).count();
    tally(e, list.len() - e)
}

fn some(out: &mut String, head: &str, all: Vec<String>, most: usize) {
    let more = all.len().saturating_sub(most);
    for (i, l) in all.into_iter().take(most).enumerate() {
        *out += &format!("   {:<9}{l}\n", if i == 0 { head } else { "" });
    }
    if more > 0 {
        *out += &format!("   {:<9}and {more} more\n", "");
    }
}

pub fn tell(row: &Row, n: usize) -> String {
    let mut out = format!("{n}  {}\n", row.label);
    if let Some(m) = &row.bad {
        return out + &format!("   can't be tried: {m}\n");
    }
    if row.gone.is_empty() {
        out += "   gone     nothing\n";
    }
    some(&mut out, "gone", row.gone.iter().map(brief).collect(), 4);
    if row.new.is_empty() && row.worse.is_empty() {
        out += "   new      nothing\n";
    }
    let held = row.found.as_ref().is_some_and(|f| !f.quiet.is_empty());
    some(&mut out, "new", row.new.iter().map(|p| brief(p) + if held && p.code == "empty" { " (check tells it once no error is left)" } else { "" }).collect(), 4);
    some(&mut out, "worse", row.worse.iter().map(|w| brief(&w.1)).collect(), 3);
    some(&mut out, "still", row.other.iter().map(|w| brief(&w.1)).collect(), 3);
    some(&mut out, "shows", row.shown.iter().map(|p| format!("{} (there already: check tells it only when no error is left)", brief(p))).collect(), 2);
    some(&mut out, "not kept", row.broken.clone(), 4);
    some(&mut out, "changes", row.moves.iter().map(|m| format!("{}: {}", m.label, m.tells.join("; "))).collect(), 5);
    if let Some(t) = row.differs {
        out += &format!("   changes  the picture, from {t:.2} s on; no place, size or time\n");
    } else if row.moves.is_empty() && row.broken.is_empty() {
        out += "   changes  nothing that can be seen: something else decides this value (fit, a movement, a later rule)\n";
    }
    out + &format!("   same     {} other element{}; {} stay\n", row.same, if row.same == 1 { "" } else { "s" }, tally(row.left.0, row.left.1))
}

fn problem(p: &Problem) -> Value {
    json!({"level": if p.error { "error" } else { "warning" }, "code": p.code, "where": p.place, "from": p.time.map(|t| (t.0 * 100.0).round() / 100.0), "to": p.time.map(|t| (t.1 * 100.0).round() / 100.0), "message": p.text})
}

pub fn row_json(row: &Row, n: usize) -> Value {
    let all = |l: &[Problem]| l.iter().map(problem).collect::<Vec<_>>();
    json!({"number": n, "change": row.label, "cannot": row.bad, "gone": all(&row.gone), "new": all(&row.new), "worse": row.worse.iter().map(|w| problem(&w.1)).collect::<Vec<_>>(), "not_kept": row.broken, "changes": row.moves.iter().map(|m| json!({"element": m.label, "what": m.tells})).collect::<Vec<_>>(), "same": row.same, "errors": row.left.0 + row.new.iter().filter(|p| p.error).count(), "warnings": row.left.1 + row.new.iter().filter(|p| !p.error).count()})
}

fn keeps(base: &Base, row: &mut Row, keep: &str) -> Result<(), String> {
    for who in keep.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let scene = who.trim_start_matches("scene ").trim_start_matches('#');
        let whole = base.film.scenes.iter().any(|s| s.id == scene);
        let names: Vec<String> = base.src.find(who).iter().map(|i| base.src.title(*i)).collect();
        if !whole && names.is_empty() {
            return Err(format!("--keep {who}: nothing in the film is called that. There is: {}", base.src.known()));
        }
        let (hit, rest): (Vec<Shift>, Vec<Shift>) = std::mem::take(&mut row.moves).into_iter().partition(|m| if whole { m.key == scene || m.key.starts_with(&format!("{scene} > ")) } else { names.iter().any(|n| near(&m.label, n) || m.key.split(" > ").any(|k| k.split('[').next() == Some(n.as_str()))) });
        row.moves = rest;
        row.broken.extend(hit.iter().map(|m| format!("{}: {}", m.label, m.tells.join("; "))));
    }
    Ok(())
}

fn span(spec: &str) -> Option<(String, f64, f64, String, String)> {
    let i = spec.find("..")?;
    let start = spec[..i].rfind(|c: char| c.is_whitespace() || matches!(c, '(' | ':' | '"')).map_or(0, |k| k + 1);
    let end = spec[i + 2..].find(|c: char| c.is_whitespace() || matches!(c, ')' | ';' | '"')).map_or(spec.len(), |k| i + 2 + k);
    let part = |v: &str| { let k = v.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-'))).unwrap_or(v.len()); Some((v[..k].parse::<f64>().ok()?, v[k..].to_string())) };
    let ((a, u), (b, v)) = (part(&spec[start..i])?, part(&spec[i + 2..end])?);
    let unit = if v.is_empty() { u.clone() } else { v };
    (a != b).then(|| (spec[..start].to_string(), a, b, unit, spec[end..].to_string()))
}

fn ladder(base: &Base, spec: &str, keep: Option<&str>) -> Result<(String, Option<Row>), String> {
    let (left, a, b, unit, right) = span(spec).ok_or("a range is written like 310px..480px")?;
    let fine = if (b - a).abs() < 12.0 { 100.0 } else { 1.0 };
    let round = |v: f64| (v * fine).round() / fine;
    let run = |v: f64| -> Result<Row, String> {
        let label = format!("{left}{v}{unit}{right}");
        let (files, touched) = changed(base, &label)?;
        let mut row = base.run(&label, files, &touched);
        if let Some(k) = keep {
            keeps(base, &mut row, k)?;
        }
        Ok(row)
    };
    let mut all: Vec<(f64, Row)> = vec![];
    for k in 0..9 {
        let v = round(a + (b - a) * k as f64 / 8.0);
        if all.iter().all(|x| x.0 != v) {
            all.push((v, run(v)?));
        }
    }
    let kind = |r: &Row| {
        let mut v: Vec<String> = r.new.iter().chain(r.worse.iter().map(|w| &w.1)).map(subject).chain(r.bad.clone()).chain(r.broken.iter().map(|b| b.split(':').next().unwrap_or("").to_string())).collect();
        v.sort();
        v
    };
    for _ in 0..4 {
        let gaps: Vec<usize> = (1..all.len()).filter(|i| kind(&all[*i].1) != kind(&all[*i - 1].1) && (all[*i].0 - all[*i - 1].0).abs() > 1.5 / fine).take(3).collect();
        for i in gaps.into_iter().rev() {
            let v = round((all[i].0 + all[i - 1].0) / 2.0);
            all.insert(i, (v, run(v)?));
        }
    }
    let mut out = format!("{spec}: {} values tried\n", all.len());
    let mut i = 0;
    while i < all.len() {
        let mut j = i;
        while j + 1 < all.len() && kind(&all[j + 1].1) == kind(&all[i].1) {
            j += 1;
        }
        let r = &all[i].1;
        let what = if r.clean() { "nothing new".to_string() } else { r.new.iter().chain(r.worse.iter().map(|w| &w.1)).map(brief).chain(r.bad.clone()).chain(r.broken.iter().map(|b| format!("not kept: {b}"))).take(3).collect::<Vec<_>>().join(" | ") };
        let gone = if r.gone.is_empty() { String::new() } else { format!(". gone: {}", r.gone.iter().map(|p| p.code).collect::<Vec<_>>().join(", ")) };
        out += &format!("   {}  {what}{gone}\n", if i == j { format!("{}{unit}", all[i].0) } else { format!("{} to {}{unit}", all[i].0, all[j].0) });
        i = j + 1;
    }
    let best = (0..all.len()).filter(|i| all[*i].1.clean()).max_by_key(|i| (all[*i].1.gone.len(), *i));
    if best.is_none() {
        out += "   no value in this range is free of new findings\n";
    }
    Ok((out, best.map(|i| all.swap_remove(i).1)))
}

pub fn attempt(path: &Path, size: Size, specs: &[String], keep: Option<&str>, as_json: bool) -> Result<bool, String> {
    if specs.is_empty() {
        return Err("try needs a change: postyframes try film.html \"#title font-size 180px\" \"#lid at 2.1s\". Two changes at once: \"#a at 1s; #b at 2s\". A range: \"#price font-size 310px..480px\"".into());
    }
    let start = std::time::Instant::now();
    let base = Base::open(path, size)?;
    let mut rows = vec![];
    let mut said = String::new();
    for spec in specs {
        if span(spec).is_some() {
            let (text, row) = ladder(&base, spec, keep)?;
            said += &text;
            rows.extend(row);
            continue;
        }
        match changed(&base, spec) {
            Ok((files, _)) if files == base.src.files => rows.push(Row { bad: Some("the film already says that, so nothing changes".into()), ..empty(spec, files) }),
            Ok((files, touched)) => {
                let mut row = base.run(spec, files, &touched);
                if let Some(k) = keep {
                    keeps(&base, &mut row, k)?;
                }
                rows.push(row);
            }
            Err(m) => rows.push(Row { bad: Some(m), ..empty(spec, base.src.files.clone()) }),
        }
    }
    rows.sort_by_key(Row::rank);
    memo::close();
    keep_tries(&base, &rows);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    if as_json {
        println!("{}", json!({"now": {"errors": base.found.list.iter().filter(|p| p.error).count(), "warnings": base.found.list.iter().filter(|p| !p.error).count()}, "tried": rows.iter().enumerate().map(|(i, r)| row_json(r, i + 1)).collect::<Vec<_>>(), "range": said}));
        return Ok(rows.iter().any(|r| r.bad.is_none()));
    }
    println!("now: {}. Nothing was written, {:.0} ms", counts(&base.found.list), ms);
    print!("{said}");
    rows.iter().enumerate().for_each(|(i, r)| print!("{}", tell(r, i + 1)));
    if let Some(i) = rows.iter().position(|r| r.bad.is_none()) {
        println!("Write one into the film: postyframes apply {} {}", path.display(), i + 1);
    }
    Ok(rows.iter().any(|r| r.bad.is_none()))
}

fn empty(label: &str, files: Files) -> Row {
    Row { label: label.into(), files, bad: None, gone: vec![], new: vec![], worse: vec![], other: vec![], left: (0, 0), shown: vec![], differs: None, moves: vec![], same: 0, broken: vec![], film: None, found: None }
}

fn stem(path: &Path) -> String {
    path.file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string())
}

fn sum(files: &Files) -> String {
    format!("{:016x}", film::hash(json!(files).to_string().as_bytes()))
}

fn put(to: &Path, text: &str) -> Result<(), String> {
    let part = to.with_extension(format!("{}.part", std::process::id()));
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).and_then(|_| std::fs::write(&part, text)).and_then(|_| std::fs::rename(&part, to)).map_err(|e| format!("can't write {}: {e}", to.display()))
}

pub fn keep_tries(base: &Base, rows: &[Row]) {
    let list: Vec<Value> = rows.iter().map(|r| if r.bad.is_some() { Value::Null } else { json!({"change": r.label, "files": r.files}) }).collect();
    let _ = put(&home(&base.path).join(format!("tried-{}.json", stem(&base.path))), &json!({"of": sum(&base.src.files), "tried": list}).to_string());
}

fn files_of(v: &Value) -> Option<Files> {
    v.as_array()?.iter().map(|p| Some((p[0].as_str()?.to_string(), p[1].as_str()?.to_string()))).collect()
}

fn write(path: &Path, now: &Files, next: &Files) -> Result<Vec<String>, String> {
    let dir = path.parent().unwrap_or(Path::new(""));
    let mut out = vec![];
    for (a, b) in now.iter().zip(next).filter(|(a, b)| a.1 != b.1) {
        let to = if a.0.is_empty() { path.to_path_buf() } else { dir.join(&a.0) };
        put(&to, &b.1)?;
        for p in hunks(&vec![a.clone()], &vec![b.clone()]) {
            let (first, last) = (source::line(&b.1, p.at.start), source::line(&b.1, p.at.start + p.text.len()));
            for (k, l) in b.1.lines().enumerate().skip(first - 1).take((last - first + 1).min(4)) {
                out.push(format!("{} line {}: {}", to.display(), k + 1, l.trim().chars().take(200).collect::<String>()));
            }
        }
    }
    Ok(out)
}

pub fn apply(path: &Path, size: Size, what: &[String], back: bool) -> Result<bool, String> {
    let now = source::gather(path)?;
    let mut log = Log::open(path);
    if back {
        let _ = crate::clear::quick(|| film::load(path, size));
        return take_back(path, &now, log);
    }
    let spec = what.join("; ");
    if spec.is_empty() {
        return Err("apply needs the number of a try, or a change: postyframes apply film.html 1. Take the last one back: postyframes apply film.html --back".into());
    }
    let (label, next) = if let Ok(n) = spec.parse::<usize>() {
        let v: Value = std::fs::read_to_string(home(path).join(format!("tried-{}.json", stem(path)))).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or("nothing was tried on this film yet. First: postyframes try film.html \"#title font-size 180px\"")?;
        if v["of"].as_str() != Some(&sum(&now)) {
            return Err("the film was changed after that try, so its answer no longer holds. Try it again first".into());
        }
        let one = &v["tried"][n.wrapping_sub(1)];
        let files = files_of(&one["files"]).ok_or(format!("there is no try number {n} that worked"))?;
        (one["change"].as_str().unwrap_or("").to_string(), files)
    } else {
        let src = Source::read(now.clone());
        let (film, _) = build(&now, path, size)?;
        let base = Base { path: path.into(), size, src, film, found: Found { list: vec![], extra: 0, quiet: vec![], moments: vec![], reads: vec![], covers: vec![], unread: None, fine: true, took: 0.0, sheet: None, line: String::new(), kept: vec![], aside: None }, trace: OnceCell::new() };
        let (files, _) = changed(&base, &spec)?;
        build(&files, path, size).map_err(|m| format!("not written, the film could no longer be read: {m}"))?;
        (spec, files)
    };
    if next == now {
        println!("nothing to write: the film already says that");
        return Ok(true);
    }
    let _ = crate::clear::quick(|| film::load(path, size));
    if log.keep(path, &past::text(path)?, "before a change") == 0 {
        return Err("nothing was written: the version before it can't be kept, so there would be no way back".into());
    }
    let lines = write(path, &now, &next)?;
    let n = log.keep(path, &past::text(path)?, &format!("{APPLIED}{}", crate::tree::short(&label, 90)));
    log.close(path);
    println!("written: {label}");
    lines.iter().for_each(|l| println!("  {l}"));
    println!("Kept as version {n}. Take it back: postyframes apply {} --back", path.display());
    Ok(true)
}

const APPLIED: &str = "apply: ";
const TAKEN: &str = "apply taken back";

fn take_back(path: &Path, now: &Files, mut log: Log) -> Result<bool, String> {
    let mut open: Vec<(usize, String)> = vec![];
    for k in &log.all {
        if let Some(label) = k.by.strip_prefix(APPLIED) {
            open.push((k.n, label.to_string()));
        } else if k.by == TAKEN {
            open.pop();
        }
    }
    let (n, label) = open.pop().ok_or(format!("there is nothing left to take back: no applied change is kept. All versions: postyframes back {}", path.display()))?;
    let files = |t: Text| -> Files { now.iter().map(|(name, text)| (name.clone(), if name.is_empty() { t.film.clone() } else { t.parts.get(name.trim_start_matches("./")).unwrap_or(text).clone() })).collect() };
    let (old, new) = (files(past::fetch(path, n - 1)?), files(past::fetch(path, n)?));
    let next = if *now == new { old } else { undo(now, &old, &new).ok_or(format!("the film was changed at the same place after \"{label}\", so it is not taken back. The whole film as it was before that: postyframes back {} {}", path.display(), n - 1))? };
    if log.keep(path, &past::text(path)?, "before going back") == 0 {
        return Err("nothing was written: the film as it is now can't be kept".into());
    }
    let lines = write(path, now, &next)?;
    log.keep(path, &past::text(path)?, TAKEN);
    log.close(path);
    println!("taken back: {label}");
    lines.iter().for_each(|l| println!("  {l}"));
    Ok(true)
}

fn undo(now: &Files, old: &Files, new: &Files) -> Option<Files> {
    let mut out = now.clone();
    for p in hunks(old, new) {
        let (text, was) = (&new[p.file].1, &old[p.file].1);
        let (a, b) = (p.at.start, p.at.start + p.text.len());
        let edge = |mut i: usize, up: bool| { while !text.is_char_boundary(i) { if up { i += 1 } else { i -= 1 } } i };
        let (from, to) = (edge(a.saturating_sub(40), false), edge((b + 40).min(text.len()), true));
        let find = &text[from..to];
        let mut hits = out[p.file].1.match_indices(find).map(|m| m.0);
        let (at, more) = (hits.next()?, hits.next());
        if more.is_some() {
            return None;
        }
        let put = format!("{}{}{}", &text[from..a], &was[p.at.clone()], &text[b..to]);
        out[p.file].1.replace_range(at..at + find.len(), &put);
    }
    Some(out)
}
