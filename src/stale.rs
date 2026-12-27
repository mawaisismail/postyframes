use crate::{
    check, draw,
    film::{self, Film, Kind, Problem},
    render, sound, truth,
};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

type Pairs = Vec<(String, String)>;

#[derive(Clone, Default, Debug)]
pub struct Way {
    pub size: Option<(u32, u32)>,
    pub set: Pairs,
    pub file: Option<String>,
    pub row: Option<String>,
    pub language: Option<String>,
    pub draft: bool,
    pub small: bool,
    pub blur: bool,
    pub captions: Option<String>,
}

#[derive(Clone, Debug)]
struct Said {
    name: String,
    from: String,
    at: String,
    said: String,
}

#[derive(Clone, Debug)]
struct Video {
    video: String,
    made: String,
    film: String,
    way: Way,
    said: Vec<Said>,
    read: Vec<Script>,
}

#[derive(Clone, Debug)]
struct Script {
    file: String,
    hash: String,
    text: Option<String>,
}

const KEEP: usize = 32 * 1024;

fn kept(dir: &Path, file: &str) -> Result<Script, String> {
    let data = fs::read(dir.join(file)).map_err(|_| format!("{file} is gone or can't be read"))?;
    let hash = format!("{:016x}", film::hash(&data));
    Ok(Script { file: file.to_string(), hash, text: (data.len() <= KEEP).then(|| String::from_utf8(data).ok()).flatten() })
}

fn line_apart(was: &str, now: &str) -> (usize, String, String) {
    let (a, b): (Vec<&str>, Vec<&str>) = (was.lines().collect(), now.lines().collect());
    let i = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (x, y): (Vec<char>, Vec<char>) = (a.get(i).unwrap_or(&"").trim().chars().collect(), b.get(i).unwrap_or(&"").trim().chars().collect());
    let start = x.iter().zip(&y).take_while(|(p, q)| p == q).count().saturating_sub(20);
    let cut = |v: &[char]| format!("{}{}{}", if start > 0 { "…" } else { "" }, v.iter().skip(start).take(56).collect::<String>(), if v.len() > start + 56 { "…" } else { "" });
    (i + 1, cut(&x), cut(&y))
}

struct Change {
    name: String,
    was: Option<String>,
    now: Result<String, String>,
    from: String,
    at: String,
    screen: Vec<(f64, f64)>,
    on: String,
    spoken: Vec<f64>,
    script: bool,
}

#[derive(Default)]
struct After {
    problems: Vec<Problem>,
    old_length: f64,
    length: f64,
    differ: usize,
    frames: usize,
    again: usize,
    pieces: usize,
    lines: usize,
    typed: Vec<String>,
    recorded: Vec<String>,
}

struct Report {
    file: PathBuf,
    video: Option<Video>,
    changes: Vec<Change>,
    edited: bool,
    after: Option<After>,
    broken: Option<String>,
    before: Vec<Problem>,
}

pub fn record_file(film: &Path) -> PathBuf {
    film.with_extension("said.json")
}

pub fn home(film: &Path) -> PathBuf {
    film.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf()
}

fn near(dir: &Path, file: &Path) -> String {
    let whole = |p: &Path| p.canonicalize().or_else(|_| p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().map(|d| d.join(p.file_name().unwrap_or_default())));
    let (Ok(a), Ok(b)) = (dir.canonicalize(), whole(file)) else { return file.to_string_lossy().to_string() };
    let (x, y): (Vec<_>, Vec<_>) = (a.components().collect(), b.components().collect());
    let same = x.iter().zip(&y).take_while(|(p, q)| p == q).count();
    if same < 2 {
        return b.to_string_lossy().to_string();
    }
    let up = std::iter::repeat_n("..".to_string(), x.len() - same);
    up.chain(y[same..].iter().map(|c| c.as_os_str().to_string_lossy().to_string())).collect::<Vec<_>>().join("/")
}

pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let z = (secs / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{month:02}-{day:02} {:02}:{:02} UTC", yoe + era * 400 + i64::from(month <= 2), secs / 3600 % 24, secs / 60 % 60)
}

fn template(film: &Path) -> Result<String, String> {
    let src = crate::film::film_text(film)?.replace("\r\n", "\n");
    Ok(crate::note::strip(&film::joined(&src, film)?))
}

fn names(text: &str) -> BTreeSet<String> {
    text.split("{{").skip(1).filter_map(|p| p.split_once("}}")).map(|p| p.0.split('|').next().unwrap_or("").trim().to_lowercase()).collect()
}

fn read(film: &Path) -> Vec<Video> {
    let Some(v) = fs::read_to_string(record_file(film)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return vec![] };
    let text = |v: &Value, k: &str| v[k].as_str().map(str::to_string);
    let one = |v: &Value| {
        let w = &v["with"];
        let size = text(w, "size").and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
        let set = w["set"].as_object().map_or(vec![], |o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect());
        let way = Way { size, set, file: text(w, "file"), row: text(w, "row"), language: text(w, "language"), draft: w["draft"] == true, small: w["small"] == true, blur: w["blur"] != false, captions: text(w, "captions").filter(|c| c == "srt" || c == "vtt") };
        let said = v["values"].as_array()?.iter().filter_map(|x| Some(Said { name: text(x, "name")?, from: text(x, "from")?, at: text(x, "at")?, said: text(x, "said")? })).collect();
        let read = v["read"].as_array().map_or(vec![], |a| a.iter().filter_map(|x| Some(Script { file: text(x, "file")?, hash: text(x, "hash")?, text: text(x, "text") })).collect());
        Some(Video { video: text(v, "video")?, made: text(v, "made")?, film: text(v, "film")?, way, said, read })
    };
    v["videos"].as_array().map_or(vec![], |a| a.iter().filter_map(one).collect())
}

fn write(film: &Path, all: &[Video]) -> Result<(), String> {
    let list: Vec<Value> = all
        .iter()
        .map(|v| {
            let w = &v.way;
            let mut with = serde_json::Map::new();
            let mut put = |k: &str, v: Option<Value>| v.into_iter().for_each(|v| drop(with.insert(k.into(), v)));
            put("size", w.size.map(|s| json!(format!("{}x{}", s.0, s.1))));
            put("set", (!w.set.is_empty()).then(|| json!(w.set.iter().cloned().collect::<BTreeMap<_, _>>())));
            put("file", w.file.as_ref().map(|f| json!(f)));
            put("row", w.row.as_ref().map(|f| json!(f)));
            put("language", w.language.as_ref().map(|f| json!(f)));
            put("draft", w.draft.then(|| json!(true)));
            put("small", w.small.then(|| json!(true)));
            put("captions", w.captions.as_ref().map(|c| json!(c)));
            put("blur", (!w.blur).then(|| json!(false)));
            let mut one = json!({"video": v.video, "made": v.made, "film": v.film, "with": with, "values": v.said.iter().map(|s| json!({"name": s.name, "from": s.from, "at": s.at, "said": s.said})).collect::<Vec<_>>()});
            if !v.read.is_empty() {
                one["read"] = v.read.iter().map(|s| json!({"file": s.file, "hash": s.hash, "text": s.text})).collect();
            }
            one
        })
        .collect();
    let to = record_file(film);
    let part = to.with_extension(format!("json.{}.part", std::process::id()));
    let text = serde_json::to_string_pretty(&json!({"about": "What each video made from this film says, and which file it came from. `postyframes stale` reads it. Keep it beside the film.", "videos": list})).map_err(|e| e.to_string())?;
    fs::write(&part, text + "\n").and_then(|_| fs::rename(&part, &to)).map_err(|e| format!("can't write {}: {e}", to.display()))
}

fn given(way: &Way, dir: &Path) -> Result<Pairs, String> {
    let Some(file) = &way.file else { return Ok(vec![]) };
    let path = dir.join(file);
    let path = path.to_string_lossy();
    if let Some(l) = &way.language {
        return crate::tongues::column(&path, l);
    }
    let want = way.row.clone().unwrap_or_default();
    let all = crate::rows(&path)?;
    let keys = row_names(&all);
    let i = keys.iter().position(|k| *k == want).ok_or_else(|| format!("{file} has no row \"{want}\" any more. It has: {}", keys.iter().take(12).cloned().collect::<Vec<_>>().join(", ")))?;
    Ok(all[i].clone())
}

pub fn row_names(all: &[Pairs]) -> Vec<String> {
    let first: Vec<Option<&String>> = all.iter().map(|r| r.first().map(|c| &c.1)).collect();
    first.iter().enumerate().map(|(i, k)| k.filter(|k| !k.trim().is_empty() && first.iter().filter(|x| **x == Some(k)).count() == 1).cloned().unwrap_or(format!("#{}", i + 1))).collect()
}

fn origin(way: &Way) -> String {
    way.language.as_ref().map(|l| format!("column {l}")).or(way.row.as_ref().map(|r| format!("row {r}"))).unwrap_or_default()
}

pub fn remember(film: &str, out: &str, way: &Way, values: &[(String, String)]) -> Result<(), String> {
    let film = Path::new(film);
    let dir = home(film);
    let text = template(film)?;
    let mut way = way.clone();
    way.file = way.file.map(|f| near(&dir, Path::new(&f)));
    let used = names(&text);
    let mut said: Vec<Said> = truth::files().into_iter().map(|f| Said { name: f.name, from: f.from, at: f.at, said: f.said }).collect();
    if let Some(from) = &way.file {
        said.extend(values.iter().filter(|v| used.contains(&v.0.to_lowercase()) && !way.set.iter().any(|s| s.0.eq_ignore_ascii_case(&v.0))).map(|(k, v)| Said { name: k.clone(), from: from.clone(), at: origin(&way), said: v.clone() }));
    }
    let files: Vec<Script> = film::READS.with_borrow(|r| r.iter().filter_map(|f| kept(&dir, f).ok()).collect());
    if said.is_empty() && files.is_empty() {
        return Ok(());
    }
    let made = Video { video: near(&dir, Path::new(out)), made: today(), film: format!("{:016x}", film::hash(text.as_bytes())), way, said, read: files };
    let mut all = read(film);
    let same = |a: &Way, b: &Way| (&a.size, &a.set, &a.file, &a.row, &a.language) == (&b.size, &b.set, &b.file, &b.row, &b.language);
    all.retain(|v| !same(&v.way, &made.way));
    all.push(made);
    write(film, &all)
}

fn films(place: &Path, deep: usize, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if place.is_file() {
        out.push(place.to_path_buf());
        return Ok(());
    }
    let mut all: Vec<PathBuf> = fs::read_dir(place).map_err(|e| format!("can't open {}: {e}", place.display()))?.flatten().map(|f| f.path()).collect();
    all.sort();
    for p in all {
        let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        if p.is_dir() && deep > 0 {
            films(&p, deep - 1, out)?;
        } else if p.extension().is_some_and(|e| e == "html") && fs::read_to_string(&p).is_ok_and(|t| t.contains("<film")) {
            out.push(p);
        }
    }
    Ok(())
}

pub fn load(film: &Path, way: &Way, values: &[(String, String)], old: &HashMap<String, String>) -> Result<(Film, Vec<Problem>), String> {
    *film::VALUES.write().map_err(|_| "values")? = values.iter().cloned().chain(way.set.clone()).collect();
    truth::OLD.set(old.clone());
    crate::lang::NOW.set(way.language.clone());
    let made = film::load(film, way.size);
    truth::OLD.set(HashMap::new());
    crate::lang::NOW.set(None);
    match made {
        Ok((film, bad)) if film.scenes.is_empty() => Err(bad.first().map_or(String::new(), |p| format!("{} {}", p.place, p.text))),
        made => made,
    }
}

pub fn fresh(old: &[Problem], new: Vec<Problem>) -> Vec<Problem> {
    let same = |a: &Problem, b: &Problem| (a.code, &a.place, a.error) == (b.code, &b.place, b.error);
    let more = |p: &Problem| new.iter().filter(|q| same(p, q)).count() > old.iter().filter(|q| same(p, q)).count();
    let keep: Vec<bool> = new.iter().map(|p| more(p) && !old.iter().any(|q| same(p, q) && q.text == p.text)).collect();
    new.into_iter().zip(keep).filter(|x| x.1).map(|x| x.0).collect()
}

pub fn nudged(was: &str) -> String {
    let next: String = was.chars().map(|c| c.to_digit(10).map_or(c, |d| char::from_digit((d + 1) % 9 + 1, 10).unwrap_or(c))).collect();
    if next == was { format!("{was} x") } else { next }
}

pub type Spot = (usize, usize, Option<usize>);

fn labels(a: &Film, b: &Film) -> Vec<Spot> {
    let own = |f: &Film| -> Vec<(Spot, String)> { f.scenes.iter().enumerate().flat_map(|(s, x)| x.marks.iter().map(move |m| ((s, m.wants.first().map_or(0, |w| w.node()), None), m.label.as_ref().map_or(String::new(), |l| l.words.clone())))).collect() };
    own(a).into_iter().zip(own(b)).filter(|(x, y)| x.1 != y.1).map(|(x, _)| x.0).collect()
}

pub fn differs(a: &Film, b: &Film) -> Vec<Spot> {
    let there: HashMap<&str, (usize, usize)> = b.scenes.iter().enumerate().flat_map(|(s, x)| x.nodes.iter().enumerate().map(move |(n, y)| (y.key.as_str(), (s, n)))).collect();
    let (mut said, mut look) = (vec![], vec![]);
    let mut pairs = vec![];
    for (s, scene) in a.scenes.iter().enumerate() {
        for (n, node) in scene.nodes.iter().enumerate() {
            let Some(&(s2, n2)) = there.get(node.key.as_str()) else {
                said.push((s, n, None));
                continue;
            };
            pairs.push(((s, n), (s2, n2)));
            match (&node.kind, &b.scenes[s2].nodes[n2].kind) {
                (Kind::Text(x), Kind::Text(y)) if x.words != y.words => said.push((s, n, None)),
                (Kind::Drawing(x), Kind::Drawing(y)) => {
                    let mut whole = x.pieces.len() != y.pieces.len();
                    for (i, (p, q)) in x.pieces.iter().zip(&y.pieces).enumerate() {
                        if p.word.as_ref().map(|w| &w.0) != q.word.as_ref().map(|w| &w.0) {
                            said.push((s, n, Some(i)));
                        } else if p.path.elements() != q.path.elements() {
                            whole = true;
                        }
                    }
                    if whole {
                        look.push((s, n, None));
                    }
                }
                (Kind::Clip(x), Kind::Clip(y)) if x.tag != y.tag => said.push((s, n, None)),
                (Kind::Image(_, x), Kind::Image(_, y)) if x != y => said.push((s, n, None)),
                _ => {}
            }
        }
    }
    if !said.is_empty() {
        return said;
    }
    if !look.is_empty() {
        return look;
    }
    for (s, scene) in a.scenes.iter().enumerate() {
        let Some(other) = b.scenes.get(s) else { continue };
        for k in 1..6 {
            let (x, y) = (draw::shot(a, scene.start + scene.dur * k as f64 / 6.0), draw::shot(b, other.start + other.dur * k as f64 / 6.0));
            for f in x.facts.iter().filter(|f| f.scene == s && f.node > 0) {
                let mate = pairs.iter().find(|p| p.0 == (f.scene, f.node)).map(|p| p.1);
                if y.facts.iter().find(|g| Some((g.scene, g.node)) == mate).is_none_or(|g| g.look != f.look) && !look.contains(&(f.scene, f.node, None)) {
                    look.push((f.scene, f.node, None));
                }
            }
        }
    }
    look
}

pub fn spans(film: &Film, spots: &[Spot]) -> Vec<(f64, f64)> {
    let n = (film.dur * film.fps as f64).round() as usize;
    let frame = vello_cpu::kurbo::Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let step = 1.0 / film.fps as f64;
    let seen: Vec<bool> = (0..n)
        .into_par_iter()
        .map(|i| {
            draw::shot(film, i as f64 * step).facts.iter().filter(|f| f.opacity > 0.3 && f.rect.intersect(frame).area() > 0.0 || !f.words.is_empty()).any(|f| {
                spots.iter().filter(|s| (s.0, s.1) == (f.scene, f.node)).any(|s| match s.2 {
                    None => f.opacity > 0.3,
                    Some(p) => f.words.iter().any(|w| w.0 == p && w.3 > 0.3),
                })
            })
        })
        .collect();
    let mut out: Vec<(f64, f64)> = vec![];
    for (i, _) in seen.iter().enumerate().filter(|x| *x.1) {
        let t = i as f64 * step;
        match out.last_mut() {
            Some(s) if t - s.1 < step * 1.5 => s.1 = t + step,
            _ => out.push((t, t + step)),
        }
    }
    out
}

pub fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn spoken(film: &Film, said: &str) -> Vec<f64> {
    let want: Vec<String> = said.split_whitespace().map(letters).filter(|w| !w.is_empty()).collect();
    let all: Vec<(String, f64)> = film.said.iter().map(|w| (letters(&w.0), w.1)).filter(|w| !w.0.is_empty()).collect();
    if want.is_empty() || all.len() < want.len() {
        return vec![];
    }
    (0..=all.len() - want.len()).filter(|i| want.iter().zip(&all[*i..]).all(|(a, b)| *a == b.0)).map(|i| all[i].1).collect()
}

const MONEY: [&str; 22] = ["usd", "eur", "gbp", "aed", "pkr", "rs", "rs.", "sar", "inr", "chf", "cad", "aud", "jpy", "cny", "dollars", "euros", "pounds", "dirhams", "rupees", "cents", "million", "billion"];
const UNITS: [&str; 38] = ["ms", "km", "kg", "mg", "ml", "cl", "mm", "cm", "kb", "mb", "gb", "tb", "kwh", "kw", "mw", "wh", "mah", "mph", "km/h", "hz", "khz", "ghz", "mhz", "fps", "px", "k", "m", "bn", "x", "×", "percent", "litres", "liters", "tonnes", "tons", "miles", "stars", "points"];

pub fn figures(text: &str) -> Vec<String> {
    let all: Vec<&str> = text.split_whitespace().collect();
    let trim = |w: &str| w.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ',' | '.' | '!' | '?' | ';' | ':' | '“' | '”' | '«' | '»' | '…')).to_string();
    let coin = |c: char| "$€£¥₹₽₩₺₨₫฿₴₦₱₪".contains(c);
    let mut out = vec![];
    for (i, w) in all.iter().enumerate() {
        let t = trim(w);
        let (Some(a), Some(b)) = (t.find(|c: char| c.is_ascii_digit()), t.rfind(|c: char| c.is_ascii_digit())) else { continue };
        let (pre, body, post) = (&t[..a], &t[a..=b], t[b + 1..].trim_start_matches(['+', '-']));
        if body.chars().any(|c| !c.is_ascii_digit() && c != ',' && c != '.') || body.matches('.').count() > 1 || !pre.chars().all(|c| coin(c) || matches!(c, '+' | '-' | '~' | '<' | '>' | '≈' | '−')) {
            continue;
        }
        let (before, after) = (i.checked_sub(1).map_or(String::new(), |k| trim(all[k]).to_lowercase()), all.get(i + 1).map_or(String::new(), |w| trim(w)));
        let money = pre.chars().any(coin) || post.chars().any(coin);
        let named = MONEY.contains(&before.as_str());
        let unit = post.starts_with(['%', '‰']) || UNITS.contains(&post.to_lowercase().as_str());
        let loose = post.is_empty() && (UNITS[..25].contains(&after.to_lowercase().as_str()) || UNITS[30..].contains(&after.to_lowercase().as_str()) || MONEY.contains(&after.to_lowercase().as_str()) || after.starts_with('%'));
        let digits = body.chars().filter(char::is_ascii_digit).count();
        let year = digits == 4 && !body.contains([',', '.']) && matches!(body.parse::<u32>(), Ok(1900..=2099));
        if !(money || named || unit || loose || digits >= 3 && post.is_empty() && !year) {
            continue;
        }
        let shown = if named { format!("{} {t}", trim(all[i - 1])) } else if money || unit || !after.chars().next().is_some_and(char::is_alphabetic) && !after.starts_with('%') || w.ends_with([',', '.', '!', '?', ';', ':']) { t.clone() } else { format!("{t} {after}") };
        if !out.contains(&shown) {
            out.push(shown);
        }
    }
    out
}

fn typed(text: &str, figure: &str) -> bool {
    let core: String = figure.split_whitespace().find(|w| w.contains(|c: char| c.is_ascii_digit())).unwrap_or(figure).into();
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_digit());
    text.match_indices(core.as_str()).any(|(i, _)| {
        let rest = &text[i + core.len()..];
        let more = rest.starts_with([',', '.']) && rest[1..].starts_with(|c: char| c.is_ascii_digit());
        edge(text[..i].chars().next_back()) && edge(rest.chars().next()) && !more
    })
}

fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    for (open, close) in [("<style", "</style>"), ("<script", "</script>"), ("<!--", "-->")] {
        let mut now = String::new();
        let whole = if out.is_empty() { rest.to_string() } else { out.clone() };
        rest = &whole;
        while let Some(i) = rest.find(open) {
            now += &rest[..i];
            rest = rest[i..].find(close).map_or("", |j| &rest[i + j + close.len()..]);
        }
        out = now + rest;
        rest = "";
    }
    out
}

pub fn words(film: &Film) -> Vec<(String, Spot)> {
    let mut out = vec![];
    for (s, scene) in film.scenes.iter().enumerate() {
        for (n, node) in scene.nodes.iter().enumerate() {
            match &node.kind {
                Kind::Text(t) => out.push((t.words.clone(), (s, n, None))),
                Kind::Drawing(d) => out.extend(d.pieces.iter().enumerate().filter_map(|(i, p)| p.word.as_ref().map(|w| (w.0.clone(), (s, n, Some(i)))))),
                _ => {}
            }
        }
    }
    out
}

fn loose(film: &Film, text: &str) -> Vec<(String, f64)> {
    let text = bare(&truth::split(text).0);
    let mut out: Vec<(String, f64)> = vec![];
    let tags = film.scenes.iter().enumerate().flat_map(|(s, x)| x.marks.iter().filter_map(move |m| Some((m.label.as_ref()?.words.clone(), (s, m.wants.first()?.node(), None)))));
    for (said, spot) in words(film).into_iter().chain(tags) {
        for f in figures(&said).into_iter().filter(|f| typed(&text, f)) {
            if out.iter().all(|o| o.0 != f)
                && let Some(s) = spans(film, &[spot]).first()
            {
                out.push((f, s.0));
            }
        }
    }
    let voice = film.said.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
    for f in figures(&voice).into_iter().filter(|f| typed(&text, f)) {
        if out.iter().all(|o| !typed(&o.0, &f)) {
            out.push((f.clone(), spoken(film, &f).first().copied().unwrap_or(0.0)));
        }
    }
    out
}

fn clip(s: &str) -> String {
    if s.chars().count() > 60 { s.chars().take(57).collect::<String>() + "…" } else { s.to_string() }
}

fn pair(was: &str, now: &str) -> (String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (was.chars().collect(), now.chars().collect());
    if a.len().max(b.len()) <= 60 {
        return (was.into(), now.into());
    }
    let edge = |c: char| c.is_whitespace() || matches!(c, '|' | ',');
    let mut from = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    while from > 0 && !matches!(a[from - 1], '|' | ',') {
        from -= 1;
    }
    let mut tail = a[from..].iter().rev().zip(b[from..].iter().rev()).take_while(|(x, y)| x == y).count();
    while tail > 0 && !edge(a[a.len() - tail]) {
        tail -= 1;
    }
    let cut = |v: &[char]| clip(&format!("{}{}{}", if from > 0 { "… " } else { "" }, v[from..v.len() - tail].iter().collect::<String>().trim(), if tail > 0 { " …" } else { "" }));
    (cut(&a), cut(&b))
}

fn settings(way: &Way) -> render::Set {
    render::Set { blur: way.blur, draft: way.draft, small: way.small, light: false, part: None, only: None, plain: false }
}

fn study(file: &Path, v: &Video) -> Report {
    let dir = home(file);
    let mut r = Report { file: file.to_path_buf(), video: Some(v.clone()), changes: vec![], edited: false, after: None, broken: None, before: vec![] };
    let text = match template(file) {
        Ok(t) => t,
        Err(m) => {
            r.broken = Some(m);
            return r;
        }
    };
    r.edited = format!("{:016x}", film::hash(text.as_bytes())) != v.film;
    let new = given(&v.way, &dir);
    let mut ways = new.as_ref().map_or(vec![], |r| r.clone());
    ways.extend(v.way.set.iter().cloned());
    let asked = truth::named(truth::split(&text).1, &ways);
    let set = |n: &str| v.way.set.iter().any(|s| s.0.eq_ignore_ascii_case(n));
    let mut now: Vec<(String, String, String, Result<String, String>)> = vec![];
    for a in asked {
        match a {
            Ok(a) if a.from.is_empty() || set(&a.name) => {}
            Ok(a) => now.push((a.name.clone(), a.from.clone(), a.at.clone(), a.read(&dir))),
            Err(m) => r.broken = Some(m),
        }
    }
    if let Some(from) = &v.way.file {
        let used = names(&text);
        let mine: Vec<&Said> = v.said.iter().filter(|s| s.from == *from).collect();
        match &new {
            Ok(row) => {
                now.extend(row.iter().filter(|c| used.contains(&c.0.to_lowercase()) && !set(&c.0)).map(|(k, x)| (k.clone(), from.clone(), origin(&v.way), Ok(x.clone()))));
                now.extend(mine.iter().filter(|s| used.contains(&s.name.to_lowercase()) && !row.iter().any(|c| c.0 == s.name)).map(|s| (s.name.clone(), from.clone(), s.at.clone(), Err(format!("{from} has no column \"{}\" any more", s.name)))));
            }
            Err(m) => match mine.first() {
                Some(s) => now.push((s.name.clone(), from.clone(), s.at.clone(), Err(m.clone()))),
                None => r.broken = Some(m.clone()),
            },
        }
    }
    let was = |n: &str| v.said.iter().find(|s| s.name.eq_ignore_ascii_case(n)).map(|s| s.said.clone());
    for (name, from, at, now) in &now {
        let old = was(name);
        if now.as_ref().ok() != old.as_ref() {
            r.changes.push(Change { name: name.clone(), was: old, now: now.clone(), from: from.clone(), at: at.clone(), screen: vec![], on: String::new(), spoken: vec![], script: false });
        }
    }
    for s in &v.read {
        let (at, was, now) = match kept(&dir, &s.file) {
            Ok(n) if n.hash == s.hash => continue,
            Ok(n) => match (&s.text, &n.text) {
                (Some(a), Some(b)) => {
                    let (line, a, b) = line_apart(a, b);
                    (format!("line {line}"), a, Ok(b))
                }
                _ => (String::new(), String::new(), Ok(String::new())),
            },
            Err(m) => (String::new(), String::new(), Err(m)),
        };
        r.changes.push(Change { name: s.file.clone(), was: Some(was), now, from: s.file.clone(), at, screen: vec![], on: String::new(), spoken: vec![], script: true });
    }
    if r.changes.is_empty() || r.broken.is_some() {
        return r;
    }
    let past: HashMap<String, String> = now.iter().filter_map(|n| was(&n.0).or(n.3.clone().ok()).map(|s| (n.0.clone(), s))).collect();
    let next: HashMap<String, String> = now.iter().filter_map(|n| n.3.clone().ok().or(was(&n.0)).map(|s| (n.0.clone(), s))).collect();
    let row = |all: &HashMap<String, String>| -> Pairs {
        let mut row: Pairs = new.clone().unwrap_or_default();
        if v.way.file.is_some() {
            row.retain(|c| !all.contains_key(&c.0));
            row.extend(v.said.iter().map(|s| &s.name).chain(now.iter().map(|n| &n.0)).collect::<BTreeSet<_>>().into_iter().filter_map(|n| all.get(n).map(|x| (n.clone(), x.clone()))));
        }
        row
    };
    sound::DRY.set(Some(0));
    let before = |but: &str| film::OLD.set(v.read.iter().filter(|s| s.file != but).filter_map(|s| Some((s.file.clone(), s.text.clone()?))).collect());
    before("");
    let old = load(file, &v.way, &row(&past), &past);
    if let Ok((old, _)) = &old {
        for c in &mut r.changes {
            let mut probe = past.clone();
            if c.script {
                before(&c.name);
            } else {
                probe.insert(c.name.clone(), c.now.clone().unwrap_or_else(|_| nudged(c.was.as_deref().unwrap_or(""))));
            }
            let other = load(file, &v.way, &row(&probe), &probe);
            before("");
            if let Ok((other, _)) = other {
                let spots = Some(differs(old, &other)).filter(|s| !s.is_empty()).unwrap_or_else(|| labels(old, &other));
                c.screen = spans(old, &spots);
                let mut on: Vec<String> = vec![];
                for s in &spots {
                    let n = &old.scenes[s.0].nodes[s.1];
                    let label = match (&n.kind, s.2) {
                        (Kind::Drawing(d), Some(p)) => format!("{} \"{}\"", n.label, d.pieces[p].word.as_ref().map_or("", |w| w.0.as_str())),
                        _ => n.label.clone(),
                    };
                    if !on.contains(&label) {
                        on.push(label);
                    }
                }
                let more = on.len().saturating_sub(2);
                c.on = on[..on.len() - more].join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() };
                if old.said.iter().map(|w| &w.0).ne(other.said.iter().map(|w| &w.0)) {
                    let i = old.said.iter().zip(&other.said).take_while(|(a, b)| a.0 == b.0).count();
                    let hit = c.was.as_ref().map_or(vec![], |w| spoken(old, w));
                    c.spoken = if hit.is_empty() { old.said.get(i.min(old.said.len() - 1)).map(|w| w.1).into_iter().collect() } else { hit };
                }
            }
        }
    }
    film::OLD.take();
    if r.changes.iter().any(|c| c.now.is_err()) {
        sound::DRY.set(None);
        return r;
    }
    sound::DRY.set(Some(0));
    let new = load(file, &v.way, &row(&next), &next);
    let lines = sound::DRY.take().unwrap_or(0);
    let (new, problems) = match new {
        Ok(n) => n,
        Err(m) => {
            r.broken = Some(format!("with the new values the film can't be read: {m}"));
            return r;
        }
    };
    let mut after = After { problems, lines, length: new.dur, ..Default::default() };
    if after.problems.iter().all(|p| !p.error) {
        after.problems = check::check(&new);
        if let Ok((old, _)) = &old {
            r.before = check::check(old);
            after.problems = fresh(&r.before, after.problems);
        }
    }
    let end = Path::new(&v.video).extension().map_or("mp4".into(), |e| e.to_string_lossy().to_string());
    let saved = render::coder(&end).map_or(end.clone(), |c| c.1.to_string());
    let (pieces, plan, _) = render::plan(&new, &dir.join(".postyframes"), &settings(&v.way), &saved);
    after.frames = pieces.last().map_or(0, |p| p.1);
    after.pieces = pieces.len();
    after.again = plan.iter().filter(|p| !p.1.exists()).count();
    if let Ok((old, _)) = &old {
        after.old_length = old.dur;
        let past = render::plan(old, &dir.join(".postyframes"), &settings(&v.way), &saved).1;
        let flat = |p: Vec<(Vec<(u64, usize)>, PathBuf)>| p.into_iter().flat_map(|p| p.0).collect::<Vec<_>>();
        let (a, b) = (flat(past), flat(plan));
        after.differ = (0..b.len()).filter(|i| a.get(*i) != b.get(*i)).count();
    } else {
        (after.old_length, after.differ) = (new.dur, after.frames);
    }
    let clean = bare(&truth::split(&text).0);
    for c in r.changes.iter().filter(|c| !c.script) {
        for f in c.was.iter().flat_map(|w| figures(w)).filter(|f| typed(&clean, f)) {
            for (said, spot) in words(&new).into_iter().filter(|w| typed(&w.0, &f)) {
                if let Some(s) = spans(&new, &[spot]).first() {
                    after.typed.push(format!("\"{}\" at {:.1} s", clip(&said), s.0));
                }
            }
        }
        let recorded = text.split("<voice").skip(1).filter_map(|v| v.split_once('>')).filter(|v| v.0.contains(" src=")).map(|v| crate::parts::attrs(v.0).get("src").unwrap_or(&"").to_string()).collect::<Vec<_>>();
        if let (Some(was), false) = (&c.was, recorded.is_empty())
            && c.spoken.is_empty()
            && let Some(t) = spoken(&new, was).first().or_else(|| figures(was).first().and_then(|f| new.said.iter().find(|w| typed(&w.0, &f.replace(['$', '€', '£', '%'], ""))).map(|w| &w.1)))
        {
            after.recorded.push(format!("\"{was}\" at {t:.1} s in {}", recorded.join(", ")));
        }
    }
    after.typed.dedup();
    r.after = Some(after);
    r
}

impl Report {
    fn stale(&self) -> bool {
        !self.changes.is_empty()
    }

    fn gone(&self) -> bool {
        self.broken.is_some() || self.changes.iter().any(|c| c.now.is_err())
    }

    fn ready(&self) -> bool {
        !self.gone() && self.after.as_ref().is_some_and(|a| a.problems.iter().all(|p| !p.error) && a.recorded.is_empty() && a.typed.is_empty())
    }

    fn name(&self, root: &Path) -> String {
        let short = self.file.strip_prefix(root).ok().filter(|p| !p.as_os_str().is_empty()).unwrap_or(&self.file).display().to_string();
        match self.video.as_ref().map(|v| origin(&v.way)).filter(|o| !o.is_empty()) {
            Some(o) => format!("{short} ({o})"),
            None => short,
        }
    }

    fn asks(&self, name: &str) -> bool {
        fs::read_to_string(&self.file).ok().and_then(|t| crate::film::joined(&t, &self.file).ok()).is_none_or(|t| truth::asks(&crate::note::strip(&t), name))
    }

    fn subtitles(&self) -> Option<String> {
        let v = self.video.as_ref()?;
        let file = crate::subs::beside(Path::new(&v.video), v.way.captions.as_ref()?);
        home(&self.file).join(&file).exists().then(|| file.to_string_lossy().to_string())
    }

    fn state(&self) -> &'static str {
        if self.gone() { "source gone" } else if self.stale() { "out of date" } else { "true" }
    }

    fn text(&self, root: &Path) -> String {
        let mut out = format!("{}  {}", self.name(root), self.state().to_uppercase());
        if let Some(v) = &self.video {
            out += &format!(". Video {}, made {}", v.video, v.made);
        }
        out.push('\n');
        if let Some(f) = self.subtitles() {
            out += &format!("  its subtitle file {f} is out of date with it: `refresh` writes it again beside the new video\n");
        }
        for c in &self.changes {
            if c.script {
                out += &match (&c.now, c.at.is_empty()) {
                    (Err(m), _) => format!("  {m}. The film's script reads it\n"),
                    (Ok(_), true) => format!("  {}, which the film's script reads, has changed\n", c.name),
                    (Ok(n), false) => format!("  {}, which the film's script reads, has changed. The first change is in {}: was \"{}\", now \"{n}\"\n", c.name, c.at, c.was.as_deref().unwrap_or("")),
                };
            }
            let (old, new) = pair(c.was.as_deref().unwrap_or(""), c.now.as_deref().unwrap_or(""));
            let was = if c.was.is_none() { "not in the video yet".into() } else if c.now.is_err() { format!("was \"{}\"", clip(c.was.as_deref().unwrap_or(""))) } else { format!("was \"{old}\"") };
            out += &match &c.now {
                _ if c.script => String::new(),
                Ok(n) => format!("  {}: {was}, {} at {} says \"{}\"\n", c.name, c.from, c.at, if c.was.is_some() { new } else { clip(n) }),
                Err(m) => format!("  {}: {was}. {m}\n", c.name),
            };
            let mut when = vec![];
            if !c.screen.is_empty() {
                when.push(format!("on screen {} ({})", c.screen.iter().take(4).map(|s| format!("{:.1}–{:.1} s", s.0, s.1)).collect::<Vec<_>>().join(", "), c.on));
            }
            if !c.spoken.is_empty() {
                when.push(format!("spoken at {}", c.spoken.iter().map(|t| format!("{t:.1} s")).collect::<Vec<_>>().join(", ")));
            }
            out += &format!("    {}\n", if when.is_empty() { format!("nothing on screen or in the voice changes{}", if c.script || self.asks(&c.name) { String::new() } else { format!(": {0} is not used in this film. Write {{{{{0}}}}} where its value belongs", c.name) }) } else { when.join(", ") });
        }
        if let Some(m) = &self.broken {
            out += &format!("  {m}\n");
        }
        if let Some(a) = &self.after {
            let errors: Vec<&Problem> = a.problems.iter().filter(|p| p.error).collect();
            let about = if a.lines > 0 { "about " } else { "" };
            let length = if (a.length - a.old_length).abs() < 0.05 { "same length".into() } else { format!("{about}{:.1} s long, was {:.1} s", a.length, a.old_length) };
            let voice = if a.lines > 0 { format!(", {} voice line{} spoken again", a.lines, if a.lines == 1 { "" } else { "s" }) } else { String::new() };
            out += &format!("  after the change: {}, {length}, {about}{} of {} frames differ, {} of {} seconds to draw{voice}\n", if errors.is_empty() { "fits, no new errors".to_string() } else { format!("{} new error{}", errors.len(), if errors.len() == 1 { "" } else { "s" }) }, a.differ, a.frames, a.again, a.pieces);
            a.problems.iter().filter(|p| p.error).chain(a.problems.iter().filter(|p| !p.error)).take(4).for_each(|p| out += &format!("    {}\n", crate::show(p)));
            if !a.typed.is_empty() {
                out += &format!("    still says the old value, typed by hand: {}. Write {{{{{}}}}} there\n", a.typed.join(", "), self.changes.iter().find(|c| !c.script).map_or("", |c| c.name.as_str()));
            }
            if !a.recorded.is_empty() {
                out += &format!("    the recording still says {}. Record it again\n", a.recorded.join(", "));
            }
        }
        if self.edited && self.stale() {
            out += "  the film file was edited after this video was made, so those edits come along too\n";
        }
        out
    }

    fn json(&self, root: &Path) -> Value {
        let changes: Vec<Value> = self.changes.iter().map(|c| json!({"name": c.name, "was": c.was, "now": c.now.as_ref().ok(), "error": c.now.as_ref().err(), "from": c.from, "at": c.at, "on_screen": c.screen.iter().map(|s| [(s.0 * 100.0).round() / 100.0, (s.1 * 100.0).round() / 100.0]).collect::<Vec<_>>(), "spoken": c.spoken})).collect();
        let after = self.after.as_ref().map(|a| json!({"errors": a.problems.iter().filter(|p| p.error).map(|p| p.text.clone()).collect::<Vec<_>>(), "length": a.length, "frames_differ": a.differ, "frames": a.frames, "seconds_to_draw": a.again, "voice_lines": a.lines, "typed_by_hand": a.typed, "recording": a.recorded}));
        json!({"film": self.name(root), "state": self.state(), "video": self.video.as_ref().map(|v| &v.video), "subtitles": self.subtitles(), "changes": changes, "error": self.broken, "after": after, "edited": self.edited, "ready": self.ready()})
    }
}

fn asked_before(film: &Path) -> (PathBuf, serde_json::Map<String, Value>) {
    let file = home(film).join(".postyframes").join("asked.json");
    let all = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    (file, all)
}

struct Sweep {
    root: PathBuf,
    reports: Vec<Report>,
    fresh: Vec<String>,
    broken: Vec<(String, String)>,
}

fn sweep(places: &[String]) -> Result<Sweep, String> {
    let place = places.first().ok_or("which folder? postyframes stale films/")?;
    let mut all = vec![];
    for p in places {
        films(Path::new(p), 5, &mut all)?;
    }
    if all.is_empty() {
        return Err(format!("there is no film in {place}. A film is an .html file with a <film> in it"));
    }
    let root = if Path::new(place).is_dir() { PathBuf::from(place) } else { home(Path::new(place)) };
    let mut out = Sweep { root, reports: vec![], fresh: vec![], broken: vec![] };
    for f in all {
        let made = read(&f);
        let name = f.strip_prefix(&out.root).unwrap_or(&f).display().to_string();
        if made.is_empty() {
            match template(&f) {
                Ok(t) if t.contains("<source") && truth::split(&t).1.iter().any(|a| a.as_ref().is_ok_and(|a| !a.from.is_empty())) => {
                    let bad: Vec<String> = truth::named(truth::split(&t).1, &[]).into_iter().filter_map(|a| a.and_then(|a| a.read(&home(&f))).err()).collect();
                    if bad.is_empty() { out.fresh.push(name) } else { out.broken.push((name, bad.join("; "))) }
                }
                Err(m) => out.broken.push((name, m)),
                _ => {}
            }
        }
        out.reports.extend(if made.is_empty() { vec![Report { file: f, video: None, changes: vec![], edited: false, after: None, broken: None, before: vec![] }] } else { made.iter().map(|v| study(&f, v)).collect() });
    }
    Ok(out)
}

fn unsourced(reports: &[Report], root: &Path, all: bool) -> (Vec<String>, usize) {
    let (mut out, mut known, mut done) = (vec![], 0, BTreeSet::new());
    for r in reports.iter().filter(|r| r.broken.is_none()) {
        if !done.insert(r.file.clone()) {
            continue;
        }
        let Ok(text) = template(&r.file) else { continue };
        let way = r.video.as_ref().map_or(Way { blur: true, ..Default::default() }, |v| v.way.clone());
        let past = r.video.as_ref().map_or(HashMap::new(), |v| v.said.iter().map(|s| (s.name.clone(), s.said.clone())).collect());
        let row = given(&way, &home(&r.file)).unwrap_or_default();
        sound::DRY.set(Some(0));
        let film = load(&r.file, &way, &row, &past);
        sound::DRY.set(None);
        let Ok((film, _)) = film else { continue };
        let found = loose(&film, &text);
        let (file, mut before) = asked_before(&r.file);
        let key = r.file.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        let told: Vec<String> = before.get(&key).and_then(Value::as_array).map_or(vec![], |a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect());
        let new: Vec<&(String, f64)> = found.iter().filter(|f| all || !told.contains(&f.0)).collect();
        known += found.len() - new.len();
        if new.is_empty() {
            continue;
        }
        let more = new.len().saturating_sub(6);
        out.push(format!("{}: {}{}", r.file.strip_prefix(root).unwrap_or(&r.file).display(), new.iter().take(6).map(|f| format!("\"{}\" at {:.1} s", f.0, f.1)).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }));
        before.insert(key, json!(told.iter().cloned().chain(new.iter().map(|f| f.0.clone())).collect::<BTreeSet<_>>()));
        if fs::create_dir_all(home(&file)).is_ok() {
            let _ = fs::write(&file, Value::Object(before).to_string());
        }
    }
    (out, known)
}

pub fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub fn stale(places: &[String], as_json: bool, all: bool) -> Result<bool, String> {
    let start = Instant::now();
    let s = sweep(places)?;
    let (numbers, known) = unsourced(&s.reports, &s.root, all);
    let old: Vec<&Report> = s.reports.iter().filter(|r| r.stale() || r.gone()).collect();
    if as_json {
        println!("{}", json!({"films": s.reports.iter().filter(|r| r.video.is_some()).map(|r| r.json(&s.root)).collect::<Vec<_>>(), "not_made_yet": s.fresh, "cannot_be_read": s.broken, "numbers_without_a_source": numbers}));
        return Ok(old.is_empty() && s.broken.is_empty());
    }
    old.iter().for_each(|r| print!("{}", r.text(&s.root)));
    s.broken.iter().for_each(|b| println!("{}  CAN'T BE READ\n  {}", b.0, b.1));
    let fine: Vec<String> = s.reports.iter().filter(|r| r.video.is_some() && !r.stale() && !r.gone()).map(|r| r.name(&s.root)).collect();
    if !fine.is_empty() {
        println!("{} sources say: {}", if fine.len() == 1 { "1 video says what its".into() } else { format!("{} videos say what their", fine.len()) }, fine.join(", "));
    }
    if !s.fresh.is_empty() {
        println!("no video made yet, so nothing to compare: {}", s.fresh.join(", "));
    }
    if !numbers.is_empty() {
        println!("numbers without a source, named once:");
        numbers.iter().for_each(|n| println!("  {n}"));
        println!("  If one can change, put it in a file: <source name=\"users\" from=\"facts.json\" at=\"users\" as=\"0,000\"/> and write {{{{users}}}}");
    }
    if known > 0 {
        println!("{} without a source, named before. `--all` shows {} again", count(known, "number"), if known == 1 { "it" } else { "them" });
    }
    let ready = old.iter().filter(|r| r.ready()).count();
    println!("{} looked at in {:.1} s: {} out of date, {} with a source that is gone or unreadable", count(s.reports.iter().map(|r| &r.file).collect::<BTreeSet<_>>().len(), "film"), start.elapsed().as_secs_f64(), old.iter().filter(|r| !r.gone()).count(), old.iter().filter(|r| r.gone()).count() + s.broken.len());
    if ready > 0 {
        println!("Next: postyframes refresh {} -o new/ makes {} beside the old {}", places.join(" "), count(ready, "new video"), if ready == 1 { "one" } else { "ones" });
    }
    Ok(old.is_empty() && s.broken.is_empty())
}

pub fn refresh(places: &[String], out: Option<&str>) -> Result<bool, String> {
    let to = PathBuf::from(out.ok_or("refresh needs a folder for the new videos: postyframes refresh films/ -o new/")?);
    if to.extension().is_some() || to.is_file() {
        return Err("refresh writes a folder: -o new/".into());
    }
    let s = sweep(places)?;
    let (mut made, mut left) = (0, vec![]);
    let mut taken = BTreeSet::new();
    let mut see = BTreeSet::new();
    for r in s.reports.iter().filter(|r| r.stale() || r.gone()) {
        let name = r.name(&s.root);
        let Some(v) = &r.video else { continue };
        if !r.ready() {
            left.push(format!("{}", r.text(&s.root).trim_end()));
            continue;
        }
        let inner = home(&r.file).strip_prefix(&s.root).map(Path::to_path_buf).unwrap_or_default();
        let target = to.join(inner).join(Path::new(&v.video).file_name().unwrap_or_default());
        if target.exists() || !taken.insert(target.clone()) {
            left.push(format!("{name}: {} is already there and is not replaced. Give an empty folder with -o", target.display()));
            continue;
        }
        let start = Instant::now();
        crate::clip::anew();
        let row = given(&v.way, &home(&r.file))?;
        let done = load(&r.file, &v.way, &row, &HashMap::new()).and_then(|(film, bad)| {
            let bad: Vec<Problem> = if bad.iter().any(|p| p.error) { bad } else { fresh(&r.before, check::check(&film)) }.into_iter().filter(|p| p.error && p.code != "no-sign").collect();
            if !bad.is_empty() {
                return Err(bad.iter().take(4).map(crate::show).collect::<Vec<_>>().join("\n    "));
            }
            fs::create_dir_all(home(&target)).map_err(|e| format!("can't make {}: {e}", home(&target).display()))?;
            let d = render::render(&film, &target, &home(&r.file).join(".postyframes"), &settings(&v.way))?;
            remember(&r.file.to_string_lossy(), &target.to_string_lossy(), &Way { file: v.way.file.as_ref().map(|f| home(&r.file).join(f).to_string_lossy().to_string()), ..v.way.clone() }, &row)?;
            let notes = crate::past::checked(&film, &r.file, v.way.size, "render", None, Some(&target.to_string_lossy())).notes.into_iter().chain(crate::owes(&film)).chain(crate::beside(&film, &target.to_string_lossy())).collect::<Vec<_>>();
            let subtitles = v.way.captions.as_ref().map(|c| crate::subs::told(&film, &target, c));
            Ok((film.dur, d, subtitles.into_iter().chain(notes).collect::<Vec<_>>()))
        });
        match done {
            Ok((long, d, notes)) => {
                made += 1;
                if v.way.file.is_none() {
                    see.insert(r.file.display().to_string());
                }
                let what: Vec<String> = r.changes.iter().map(|c| {
                    if c.script {
                        return format!("{} changed", c.name);
                    }
                    let (old, new) = pair(c.was.as_deref().unwrap_or("new"), c.now.as_deref().unwrap_or(""));
                    format!("{} {old} → {new}", c.name)
                }).collect();
                println!("{}  {}. {long:.1} s of film in {:.1} s, drew {} of {} seconds ({} of {} frames)", target.display(), what.join(", "), start.elapsed().as_secs_f64(), d.made, d.pieces, d.drawn, d.frames);
                notes.iter().for_each(|n| println!("{n}"));
            }
            Err(m) => left.push(format!("{name}: not made\n    {m}")),
        }
    }
    if !left.is_empty() {
        println!("not made:");
        left.iter().for_each(|l| println!("{l}"));
    }
    s.broken.iter().for_each(|b| println!("{}  CAN'T BE READ\n  {}", b.0, b.1));
    if made + left.len() + s.broken.len() == 0 {
        println!("Every video says what its sources say. Nothing to make");
    } else {
        println!("{} made. The old videos are untouched, nothing was published.{}", count(made, "new video"), if see.is_empty() { String::new() } else { format!(" See them before you use them: postyframes look {}", see.into_iter().collect::<Vec<_>>().join(" ")) });
    }
    Ok(left.is_empty() && s.broken.is_empty())
}

#[cfg(test)]
mod tests {
    use super::figures;

    #[test]
    fn only_numbers_that_can_grow_old_are_named() {
        for t in ["Open 24/7", "3 steps", "Since 2019", "at 10:30", "Order by 11", "version 2.0.1", "Gate B12", "Call 555-0199", "2 for 1", "iPhone 15", "5 minutes", "1st of May"] {
            assert!(figures(t).is_empty(), "{t}: {:?}", figures(t));
        }
        for (t, want) in [("Only $12 a month.", "$12"), ("9,100 users.", "9,100 users"), ("up 42% now", "42%"), ("AED 45 today", "AED 45"), ("loads in 80 ms", "80 ms"), ("3x faster", "3x"), ("€9.50!", "€9.50"), ("10k teams", "10k"), ("350 cafés", "350 cafés"), ("5 GB free", "5 GB")] {
            assert_eq!(figures(t), [want], "{t}");
        }
    }
}
