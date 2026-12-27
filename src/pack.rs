use crate::{
    bare::Bare,
    draw::Canvas,
    film::{self, Film, Kind},
    render::{self, Set},
    sound,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD: &str = env!("PF_BUILD");
pub const FILM: &str = "postyframes-film.html";
pub const LIST: &str = "postyframes-pack.json";
const FACTS: &str = "postyframes-sound.json";
const TRACK: &str = "postyframes-sound.m4a";
const SIDE: &str = "postyframes-side.json";
const MOST_FILES: usize = 4000;
const MOST_LIST: u64 = 4 << 20;
const BIG_FONT: usize = 30 << 20;

pub enum From {
    Path(PathBuf),
    Bytes(Vec<u8>),
    Patched(PathBuf, crate::bare::Patch),
}

pub struct Item {
    pub name: String,
    pub sum: String,
    pub bytes: u64,
    pub from: From,
}

pub struct Packed {
    pub sum: String,
    pub list: String,
    pub items: Vec<Item>,
    pub about: About,
    pub notes: Vec<String>,
    pub washed: Vec<String>,
}

#[derive(Clone)]
pub struct About {
    pub name: String,
    pub kind: String,
    pub encoder: String,
    pub blur: bool,
    pub draft: bool,
    pub fps: usize,
    pub frames: usize,
    pub loose: bool,
    pub from: String,
    pub keys: Vec<String>,
    pub faces: Vec<String>,
    pub asked: Vec<film::Asked>,
    pub files: Vec<(String, u64, String)>,
}

pub struct Made {
    pub piece: usize,
    pub path: PathBuf,
}

pub fn machine() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

pub fn ffmpeg() -> String {
    let out = Command::new("ffmpeg").arg("-version").output();
    out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().nth(2).map(str::to_string)).unwrap_or("none".into())
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}

pub fn digest(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

pub fn digest_file(p: &Path) -> Result<(String, u64), String> {
    let say = |e: std::io::Error| format!("can't read {}: {e}", p.display());
    digest_of(fs::File::open(p).map_err(say)?, p)
}

fn digest_of(mut f: impl Read, p: &Path) -> Result<(String, u64), String> {
    let say = |e: std::io::Error| format!("can't read {}: {e}", p.display());
    let (mut h, mut all, mut n) = (Sha256::new(), vec![0; 1 << 16], 0);
    loop {
        let k = f.read(&mut all).map_err(say)?;
        if k == 0 {
            return Ok((hex(&h.finalize()), n));
        }
        h.update(&all[..k]);
        n += k as u64;
    }
}

pub fn is_sum(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn safe(name: &str) -> bool {
    let plain = |c: &str| !c.is_empty() && !c.starts_with('.') && !c.ends_with(['.', ' ']) && !c.contains([':', '\\', '\0', '<', '>', '"', '|', '?', '*']) && !c.chars().any(char::is_control);
    let device = |c: &str| {
        let stem = c.split('.').next().unwrap_or("").to_ascii_lowercase();
        ["con", "prn", "aux", "nul"].contains(&stem.as_str()) || stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit())
    };
    name.len() <= 300 && name.split('/').all(|c| plain(c) && !device(c)) && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)))
}

pub fn spans(list: &[usize]) -> String {
    let mut all = list.to_vec();
    all.sort();
    all.dedup();
    let mut out: Vec<(usize, usize)> = vec![];
    for i in all {
        match out.last_mut() {
            Some(s) if s.1 + 1 == i => s.1 = i,
            _ => out.push((i, i)),
        }
    }
    out.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(",")
}

pub fn unspan(s: &str) -> Result<Vec<usize>, String> {
    let bad = || format!("\"{s}\" is not a list of pieces. Use --pieces 3,7-9");
    let mut out = vec![];
    for x in s.split(',').map(str::trim) {
        let (a, b) = x.split_once('-').unwrap_or((x, x));
        let (a, b): (usize, usize) = (a.parse().map_err(|_| bad())?, b.parse().map_err(|_| bad())?);
        if b < a || b - a > 100_000 {
            return Err(bad());
        }
        out.extend(a..=b);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

impl About {
    fn json(&self) -> Value {
        json!({"pack": 1, "postyframes": VERSION, "build": BUILD, "kind": self.kind, "encoder": self.encoder, "blur": self.blur, "draft": self.draft, "fps": self.fps, "frames": self.frames, "loose": self.loose, "from": self.from, "keys": self.keys, "faces": self.faces, "asked": self.asked, "files": self.files})
    }

    pub fn read(text: &[u8]) -> Result<About, String> {
        let bad = |what: &str| format!("the pack's list can't be read: {what}");
        let v: Value = serde_json::from_slice(text).map_err(|e| bad(&e.to_string()))?;
        let made = v["postyframes"].as_str().ok_or_else(|| bad("no version"))?;
        if let Some(other) = differs(made, v["build"].as_str().unwrap_or("unknown")) {
            return Err(format!("this pack was made by {other}. All machines need the same release, so that every piece looks the same"));
        }
        if v["pack"] != 1 {
            return Err(bad("it is another kind of pack"));
        }
        let s = |k: &str| v[k].as_str().map(str::to_string).ok_or_else(|| bad(k));
        let n = |k: &str| v[k].as_u64().map(|x| x as usize).ok_or_else(|| bad(k));
        let files = v["files"].as_array().ok_or_else(|| bad("files"))?.iter().map(|f| Some((f[0].as_str()?.to_string(), f[1].as_u64()?, f[2].as_str()?.to_string()))).collect::<Option<Vec<_>>>().ok_or_else(|| bad("files"))?;
        let words = |k: &str| v[k].as_array().and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()).ok_or_else(|| bad(k));
        let (keys, faces) = (words("keys")?, words("faces")?);
        let a = About { name: "film".into(), kind: s("kind")?, encoder: s("encoder")?, blur: v["blur"] == true, draft: v["draft"] == true, fps: n("fps")?, frames: n("frames")?, loose: v["loose"] == true, from: s("from")?, keys, faces, asked: serde_json::from_value(v["asked"].clone()).unwrap_or_default(), files };
        let mut seen = HashSet::new();
        if let Some(f) = a.files.iter().find(|f| !safe(&f.0) || !is_sum(&f.2) || f.0 == LIST || !seen.insert(f.0.to_lowercase())) {
            return Err(bad(&format!("the file name \"{}\" is not allowed", f.0.chars().take(80).collect::<String>())));
        }
        if a.files.len() > MOST_FILES || !["mp4", "webm", "mov"].contains(&a.kind.as_str()) || !["ffmpeg", "openh264"].contains(&a.encoder.as_str()) || !(10..=120).contains(&a.fps) || a.keys.len() != a.frames.div_ceil(a.fps) || a.keys.is_empty() {
            return Err(bad("its values do not fit together"));
        }
        Ok(a)
    }

    pub fn set(&self, only: Option<Vec<usize>>) -> Set {
        Set { blur: self.blur, draft: self.draft, small: false, light: false, part: None, only, plain: true }
    }

    pub fn saved(&self) -> &str {
        if self.encoder == "openh264" { "264" } else { &self.kind }
    }

    pub fn first(&self, i: usize) -> usize {
        self.keys.iter().position(|k| *k == self.keys[i]).unwrap_or(i)
    }

    pub fn unique(&self) -> Vec<usize> {
        let mut seen = HashSet::new();
        (0..self.keys.len()).filter(|i| seen.insert(&self.keys[*i])).collect()
    }
}

fn neighbours(dir: &Path, name: &str) -> Vec<String> {
    let Some(v) = fs::read(dir.join(name)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return vec![] };
    let home = name.rsplit_once('/').map_or("", |x| x.0);
    let mut out = vec![];
    for u in ["buffers", "images"].iter().flat_map(|k| v[*k].as_array().into_iter().flatten()).filter_map(|x| x["uri"].as_str()).filter(|u| !u.starts_with("data:")) {
        let (mut plain, b, mut i) = (vec![], u.as_bytes(), 0);
        while i < b.len() {
            match (b[i], u.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
                (b'%', Some(v)) => {
                    plain.push(v);
                    i += 3;
                }
                (c, _) => {
                    plain.push(c);
                    i += 1;
                }
            }
        }
        let plain = String::from_utf8_lossy(&plain).trim_start_matches("./").to_string();
        out.push(if home.is_empty() { plain } else { format!("{home}/{plain}") });
    }
    out
}

pub fn differs(version: &str, build: &str) -> Option<String> {
    match (version == VERSION, build == BUILD) {
        (true, true) => None,
        (true, false) => Some(format!("another build of postyframes {VERSION} (its source is {build}, here it is {BUILD})")),
        _ => Some(format!("postyframes {version}, and this is {VERSION}")),
    }
}

fn keys(film: &Film, plan: &render::Seconds) -> Vec<String> {
    plan.1.iter().map(|p| format!("{:016x}", film::hash(format!("{} {} {} {:?}", film.w, film.h, film.grain.to_bits(), p.0).as_bytes()))).collect()
}

fn fonts() -> Vec<String> {
    let mut all: Vec<String> = film::FACES.with_borrow(|f| f.iter().map(|f| digest(f.data.data())).collect());
    all.sort();
    all.dedup();
    all
}

fn asked(dir: &Path, lang: &str) -> Vec<film::Asked> {
    use parley::fontique::{FamilyId, GenericFamily, Script, ScriptExt};
    use skrifa::MetadataProvider;
    let own: Vec<parley::FontData> = film::FACES.with_borrow(|f| f.iter().filter(|f| !film::PACKED.iter().any(|p| *p == f.data.data())).cloned().collect());
    if own.is_empty() {
        return vec![];
    }
    let Ok(mut cx) = film::typefaces(dir) else { return vec![] };
    let shown = |sample: &str| own.iter().any(|f| skrifa::FontRef::from_index(f.data.data(), f.index).is_ok_and(|r| !sample.contains(char::is_alphabetic) || sample.chars().filter(|c| c.is_alphabetic()).any(|c| r.charmap().map(c).is_some())));
    let mut held: HashMap<FamilyId, Option<(String, String)>> = Default::default();
    let mut names = |cx: &mut parley::FontContext, ids: Vec<FamilyId>| -> Vec<(String, String)> {
        ids.into_iter()
            .filter_map(|id| {
                held.entry(id)
                    .or_insert_with(|| {
                        let family = cx.collection.family(id)?;
                        family.fonts().iter().find_map(|f| f.load(Some(&mut cx.source_cache)).filter(|d| own.iter().any(|o| o.data.data() == d.data()))).map(|d| (digest(d.data()), family.name().to_string()))
                    })
                    .clone()
            })
            .collect()
    };
    let mut out = vec![];
    for word in GenericFamily::all() {
        let ids = cx.collection.generic_families(*word).collect();
        out.push((word.to_string(), String::new(), names(&mut cx, ids)));
    }
    let common = [*b"Zyyy", *b"Zinh", *b"Latn"].map(Script::from_bytes);
    for script in common.into_iter().chain(Script::all_samples().iter().filter(|s| !common.contains(&s.0) && shown(s.1)).map(|s| s.0)) {
        for lang in ["", lang].iter().take(if lang.is_empty() { 1 } else { 2 }) {
            let mut one = (format!("#{}", script.as_str()), lang.to_string(), vec![]);
            let ids = film::script_of(&one).map_or(vec![], |k| cx.collection.fallback_families(k).collect());
            one.2 = names(&mut cx, ids);
            out.push(one);
        }
    }
    out.retain(|a: &film::Asked| !a.2.is_empty());
    out
}

fn loose(film: &Film) -> bool {
    film.scenes.iter().flat_map(|s| &s.nodes).any(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_none()))
}

pub fn home(file: &str) -> PathBuf {
    Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes")
}

pub fn make(film: &Film, file: &str, size: Option<(u32, u32)>, name: &str, kind: &str, set: &Set) -> Result<Packed, String> {
    if film.clear && kind == "mp4" {
        return Err("this film has a see-through background, and .mp4 can't hold that. Use webm for the web, or mov for video editors".into());
    }
    let (own, saved) = render::coder(kind)?;
    let dir = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let taken = film::TAKEN.with_borrow(|t| t.clone());
    let faces = film::FACES.with_borrow(|f| f.clone());
    let facts = sound::KEPT.with_borrow(|k| k.clone());
    let mut names: Vec<String> = taken.iter().map(|n| n.trim_start_matches("./").replace('\\', "/")).collect();
    names.extend(names.clone().iter().filter(|n| n.to_ascii_lowercase().ends_with(".gltf")).flat_map(|n| neighbours(dir, n)));
    names.sort();
    names.dedup();
    let text = film::source(Path::new(file), size)?;
    let data: HashSet<String> = crate::truth::files().iter().map(|f| f.from.trim_start_matches("./").replace('\\', "/")).collect();
    let code: String = names.iter().filter(|n| [".js", ".mjs"].iter().any(|e| n.ends_with(e))).filter_map(|n| fs::read_to_string(dir.join(n)).ok()).collect();
    names.retain(|n| !data.contains(n) || text.contains(n.as_str()) || code.contains(n.as_str()));
    let (mut items, mut notes, mut washed) = (vec![], vec![], vec![]);
    for n in names {
        if !safe(&n) {
            return Err(format!("\"{n}\" can't be packed. Write its path from the film's folder, in plain names: no \"..\", no name that starts with a dot"));
        }
        let path = crate::objects::place(dir, &n);
        if path == dir.join(&n) {
            film::inside(dir, &n)?;
        }
        let from = match crate::bare::copy(&path, &n)? {
            Bare::Same => From::Path(path),
            Bare::Unknown => {
                notes.push(crate::bare::unknown(&n));
                From::Path(path)
            }
            Bare::New(b) => From::Bytes(b),
            Bare::Patched(p) => From::Patched(path, p),
        };
        let (sum, bytes) = match &from {
            From::Path(p) => digest_file(p)?,
            From::Bytes(b) => (digest(b), b.len() as u64),
            From::Patched(f, p) => digest_of(p.open(f).map_err(|e| format!("can't read {}: {e}", f.display()))?, f)?,
        };
        if !matches!(from, From::Path(_)) {
            washed.push(n.clone());
        }
        items.push(Item { name: n, sum, bytes, from });
    }
    let mut add = |name: String, b: Vec<u8>| items.push(Item { name, sum: digest(&b), bytes: b.len() as u64, from: From::Bytes(b) });
    let mut known: HashSet<String> = film::PACKED.iter().map(|b| digest(b)).collect();
    if let Ok(all) = fs::read_dir(dir.join("fonts")) {
        known.extend(all.flatten().filter_map(|f| digest_file(&f.path()).ok()).map(|x| x.0));
    }
    for f in faces {
        let data = f.data.data();
        let sum = digest(data);
        if !known.insert(sum.clone()) {
            continue;
        }
        if data.len() > BIG_FONT {
            notes.push(format!("the film uses a font of this computer that is too large to pack ({} MB). A machine without it will say so. Put a smaller .ttf in a \"fonts\" folder beside the film", data.len() >> 20));
            continue;
        }
        let end = match data.get(..4) {
            Some(b"ttcf") => "ttc",
            Some(b"OTTO") => "otf",
            _ => "ttf",
        };
        add(format!("fonts/this-computer-{}.{end}", &sum[..16]), data.to_vec());
    }
    add(FILM.into(), text.into_bytes());
    if !facts.is_empty() {
        add(FACTS.into(), json!(facts).to_string().into_bytes());
    }
    let cache = home(file);
    let frames = (film.dur * film.fps as f64).round() as usize;
    if !film.cues.is_empty() && own.is_none() {
        fs::create_dir_all(&cache).map_err(|e| format!("can't use {}: {e}", cache.display()))?;
        let t = sound::track(&film.cues, film.loud, frames as f64 / film.fps as f64, film.back > 0.0, &cache)?;
        add(TRACK.into(), fs::read(&t).map_err(|e| format!("can't read the sound: {e}"))?);
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    let plan = render::plan(film, &cache, set, saved);
    let about = About {
        name: name.to_string(),
        kind: kind.to_string(),
        encoder: if own.is_some() { "openh264" } else { "ffmpeg" }.into(),
        blur: set.blur,
        draft: set.draft,
        fps: film.fps as usize,
        frames,
        loose: loose(film),
        from: machine(),
        keys: keys(film, &plan),
        faces: fonts(),
        asked: asked(dir, &film.lang),
        files: items.iter().map(|i| (i.name.clone(), i.bytes, i.sum.clone())).collect(),
    };
    let list = about.json().to_string();
    About::read(list.as_bytes())?;
    Ok(Packed { sum: digest(list.as_bytes()), list, items, about, notes, washed })
}

#[cfg(unix)]
fn worked() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 + t.tv_nsec as f64 * 1e-9
}

#[cfg(not(unix))]
fn worked() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

pub fn costs(film: &Film, about: &About, set: &Set) -> Vec<f64> {
    use rayon::prelude::*;
    let (pieces, plan, _) = render::plan(film, Path::new(""), set, about.saved());
    let mut at: Vec<f64> = [0.5, 0.85, 0.15].iter().flat_map(|k| film.scenes.iter().enumerate().map(move |(i, s)| s.start + k * (film.scenes.get(i + 1).map_or(film.dur, |n| n.start) - s.start))).collect();
    let step = at.len().div_ceil(48).max(1);
    at = at.into_iter().step_by(step).collect();
    let (start, budget) = (Instant::now(), Duration::from_secs(4));
    let seen: Vec<(f64, f64)> = at
        .par_iter()
        .map_init(
            || Canvas::new(film),
            |c, t| {
                if start.elapsed() > budget {
                    return None;
                }
                let one = worked();
                c.average(film, t.min(film.dur - 0.01), 1, 0.0);
                Some((*t, worked() - one))
            },
        )
        .flatten()
        .collect();
    let code = film.w as f64 * film.h as f64 * 2e-9;
    pieces
        .iter()
        .zip(&plan)
        .map(|((a, b), (frames, _))| {
            let mut sum = (b - a) as f64 * code;
            for (k, f) in frames.iter().enumerate().filter(|(k, f)| *k == 0 || frames[k - 1] != **f) {
                let t = (a + k) as f64 / film.fps as f64;
                let near = seen.iter().min_by(|x, y| (x.0 - t).abs().total_cmp(&(y.0 - t).abs())).map_or(0.02, |x| x.1);
                sum += near * f.1 as f64;
            }
            sum
        })
        .collect()
}

pub fn share(costs: &[f64], n: usize) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..costs.len()).collect();
    order.sort_by(|a, b| costs[*b].total_cmp(&costs[*a]).then(a.cmp(b)));
    let mut out: Vec<(f64, Vec<usize>)> = vec![(0.0, vec![]); n];
    for i in order {
        let least = (0..n).min_by(|a, b| out[*a].0.total_cmp(&out[*b].0).then(out[*a].1.len().cmp(&out[*b].1.len()))).unwrap_or(0);
        out[least].0 += costs[i];
        out[least].1.push(i);
    }
    out.into_iter()
        .map(|mut x| {
            x.1.sort();
            x.1
        })
        .collect()
}

pub fn load(dir: &Path) -> Result<Film, String> {
    let facts = match fs::read(dir.join(FACTS)) {
        Ok(b) => serde_json::from_slice(&b).map_err(|_| "what is known about the film's sound can't be read")?,
        Err(_) => vec![],
    };
    sound::TOLD.with_borrow_mut(|t| *t = Some(facts.into()));
    film::VALUES.write().map_err(|_| "values")?.clear();
    let made = film::load(&dir.join(FILM), None);
    sound::TOLD.with_borrow_mut(|t| *t = None);
    let (film, bad) = made?;
    match bad.first() {
        Some(p) => Err(format!("the film can't be read here: [{}] {}", p.place, p.text)),
        None => Ok(film),
    }
}

pub fn draw(dir: &Path, about: &About, only: &[usize], told: impl FnOnce(&[Made], bool)) -> Result<Vec<Made>, String> {
    if let Some(i) = only.iter().find(|i| **i >= about.keys.len()) {
        return Err(format!("there is no piece {i}. This film has the pieces 0-{}", about.keys.len() - 1));
    }
    film::ONLY.set(Some((about.faces.clone(), digest, about.asked.clone())));
    let film = load(dir);
    film::ONLY.set(None);
    let film = film?;
    if (film.dur * film.fps as f64).round() as usize != about.frames || film.fps as usize != about.fps {
        return Err("the film has another length than its pack says".into());
    }
    let (own, saved) = render::coder(&about.kind)?;
    if own.is_some() != (about.encoder == "openh264") {
        return Err(format!("this pack was made for {}, and this machine would use {}. {}", about.encoder, if own.is_some() { "openh264" } else { "ffmpeg" }, if own.is_some() { "Install ffmpeg here" } else { "Set PF_ENCODER=openh264 here" }));
    }
    if fonts() != about.faces {
        return Err("the film uses a font that this machine does not have, so nothing was drawn. Put the font's .ttf in a \"fonts\" folder beside the film, name it in font-family, and pack the film again. Words like sans-serif and system-ui mean another font on every computer".into());
    }
    let cache = dir.join(".postyframes");
    let plan = render::plan(&film, &cache, &about.set(None), saved);
    let here = keys(&film, &plan);
    let other: Vec<usize> = only.iter().copied().filter(|i| here[*i] != about.keys[*i]).collect();
    let same = other.is_empty() || about.loose;
    if !same && about.from == machine() {
        return Err(format!("this machine would draw piece{} {} differently from the machine that packed the film, so nothing was drawn. One of the two has a postyframes that was built from changed source. Install the same release on both", if other.len() == 1 { "" } else { "s" }, spans(&other)));
    }
    let first = |i: usize| plan.1.iter().position(|p| p.1 == plan.1[i].1).unwrap_or(i);
    let made: Vec<Made> = only.iter().map(|i| Made { piece: *i, path: plan.1[*i].1.clone() }).collect();
    told(&made, same);
    render::render(&film, Path::new(&format!("film.{}", about.kind)), &cache, &about.set(Some(only.iter().map(|i| first(*i)).collect())))?;
    Ok(made)
}

pub fn head(kind: &str, data: &[u8]) -> String {
    if kind != "mp4" {
        return String::new();
    }
    let at = data.windows(4).position(|w| w == b"avcC").filter(|i| *i >= 4);
    let part = at.and_then(|i| {
        let n = u32::from_be_bytes(data[i - 4..i].try_into().ok()?) as usize;
        data.get(i..i + n.saturating_sub(4))
    });
    part.map_or(String::new(), |p| digest(p)[..16].to_string())
}

pub fn write(p: &Packed, costs: &[f64], out: &Path) -> Result<u64, String> {
    let say = |e: String| format!("can't write {}: {e}", out.display());
    let tmp = out.with_extension(format!("{}.part", std::process::id()));
    let made = (|| -> Result<(), String> {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(fs::File::create(&tmp).map_err(|e| e.to_string())?));
        let small = zip::write::SimpleFileOptions::default().large_file(true);
        let whole = small.compression_method(zip::CompressionMethod::Stored);
        let side = json!({"name": p.about.name, "cost": costs.iter().map(|c| (c * 1000.0).round() / 1000.0).collect::<Vec<_>>()}).to_string();
        for (n, b) in [(LIST, p.list.as_bytes()), (SIDE, side.as_bytes())] {
            z.start_file(n, small).map_err(|e| e.to_string())?;
            z.write_all(b).map_err(|e| e.to_string())?;
        }
        for i in &p.items {
            let text = [".html", ".json", ".svg", ".gltf", ".bin", ".ttf", ".otf"].iter().any(|e| i.name.to_ascii_lowercase().ends_with(e));
            z.start_file(i.name.as_str(), if text { small } else { whole }).map_err(|e| e.to_string())?;
            match &i.from {
                From::Patched(f, p) => {
                    std::io::copy(&mut p.open(f).map_err(|e| e.to_string())?, &mut z).map_err(|e| e.to_string())?;
                }
                From::Bytes(b) => z.write_all(b).map_err(|e| e.to_string())?,
                From::Path(f) => {
                    std::io::copy(&mut fs::File::open(f).map_err(|e| e.to_string())?, &mut z).map_err(|e| e.to_string())?;
                }
            }
        }
        z.finish().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
    })();
    made.and_then(|_| fs::rename(&tmp, out).map_err(|e| e.to_string())).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        say(e)
    })?;
    fs::metadata(out).map(|m| m.len()).map_err(|e| say(e.to_string()))
}

pub struct Open {
    pub file: PathBuf,
    pub dir: PathBuf,
    pub sum: String,
    pub about: About,
    pub costs: Vec<f64>,
}

type Zip = zip::ZipArchive<std::io::BufReader<fs::File>>;

fn unzip(file: &Path) -> Result<Zip, String> {
    let f = fs::File::open(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
    zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|_| format!("{} is not complete or not a file of postyframes. Copy it again", file.display()))
}

fn entry(z: &mut Zip, name: &str, most: u64) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let f = z.by_name(name).map_err(|_| format!("{name} is missing"))?;
    f.take(most + 1).read_to_end(&mut out).map_err(|_| format!("{name} is damaged"))?;
    if out.len() as u64 > most { Err(format!("{name} is too large")) } else { Ok(out) }
}

pub fn open(file: &Path) -> Result<Open, String> {
    let say = |e: String| format!("{}: {e}", file.display());
    let mut z = unzip(file)?;
    let list = entry(&mut z, LIST, MOST_LIST).map_err(|_| format!("{} is not a pack. Make one with: postyframes pack film.html -o film.pack", file.display()))?;
    let mut about = About::read(&list).map_err(say)?;
    let sum = digest(&list);
    let home = file.parent().unwrap_or(Path::new("")).join(".postyframes").join("packs");
    let dir = home.join(&sum[..24]);
    if !dir.join(LIST).exists() {
        let new = home.join(format!("{}-{}", &sum[..24], std::process::id()));
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(&new).map_err(|e| say(e.to_string()))?;
        for (n, bytes, want) in &about.files {
            let b = entry(&mut z, n, *bytes).map_err(|e| say(format!("{e}. Copy the pack again")))?;
            if digest(&b) != *want {
                return Err(say(format!("{n} is damaged. Copy the pack again")));
            }
            let to = new.join(n);
            fs::create_dir_all(to.parent().unwrap_or(&new)).and_then(|_| fs::write(&to, b)).map_err(|e| say(e.to_string()))?;
        }
        fs::write(new.join(LIST), &list).map_err(|e| say(e.to_string()))?;
        if fs::rename(&new, &dir).is_err() {
            let _ = fs::remove_dir_all(&new);
            if !dir.join(LIST).exists() {
                return Err(say(format!("can't write {}", dir.display())));
            }
        }
    }
    let side: Value = entry(&mut z, SIDE, MOST_LIST).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let costs = side["cost"].as_array().map(|c| c.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).filter(|c| c.len() == about.keys.len()).unwrap_or(vec![1.0; about.keys.len()]);
    if let Some(n) = side["name"].as_str().filter(|n| safe(n) && !n.contains('/')) {
        about.name = n.to_string();
    }
    Ok(Open { file: file.to_path_buf(), dir, sum, about, costs })
}

pub struct Piece {
    pub film: String,
    pub index: usize,
    pub data: Vec<u8>,
    pub head: String,
}

pub fn write_part(out: &Path, made: &[(&Open, Vec<Made>)]) -> Result<u64, String> {
    let say = |e: String| format!("can't write {}: {e}", out.display());
    let tmp = out.with_extension(format!("{}.tmp", std::process::id()));
    let run = || -> Result<(), String> {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(fs::File::create(&tmp).map_err(|e| e.to_string())?));
        let whole = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
        let (mut list, mut n) = (vec![], 0);
        for (p, pieces) in made {
            for m in pieces {
                let b = fs::read(&m.path).map_err(|e| e.to_string())?;
                z.start_file(n.to_string(), whole).map_err(|e| e.to_string())?;
                z.write_all(&b).map_err(|e| e.to_string())?;
                list.push(json!({"film": p.sum, "name": p.about.name, "piece": m.piece, "sum": digest(&b), "bytes": b.len(), "head": head(p.about.saved(), &b)}));
                n += 1;
            }
        }
        z.start_file("part.json", whole).map_err(|e| e.to_string())?;
        z.write_all(json!({"part": 1, "postyframes": VERSION, "build": BUILD, "on": machine(), "ffmpeg": ffmpeg(), "made": list}).to_string().as_bytes()).map_err(|e| e.to_string())?;
        z.finish().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
    };
    run().and_then(|_| fs::rename(&tmp, out).map_err(|e| e.to_string())).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        say(e)
    })?;
    fs::metadata(out).map(|m| m.len()).map_err(|e| say(e.to_string()))
}

pub struct Part {
    pub on: String,
    pub ffmpeg: String,
    pub pieces: Vec<Piece>,
    pub damaged: Vec<(String, usize)>,
    pub films: Vec<(String, String)>,
}

pub fn read_part(file: &Path) -> Result<Part, String> {
    let mut z = unzip(file)?;
    let text = entry(&mut z, "part.json", 32 << 20).map_err(|_| format!("{} is not a part. Make one with: postyframes part film.pack --part 1/4 -o 1.part", file.display()))?;
    let v: Value = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let version = v["postyframes"].as_str().unwrap_or("?");
    if let Some(other) = differs(version, v["build"].as_str().unwrap_or("unknown")) {
        return Err(format!("{} was drawn by {other}. Draw it again with the same release as the others", file.display()));
    }
    let mut out = Part { on: v["on"].as_str().unwrap_or("?").into(), ffmpeg: v["ffmpeg"].as_str().unwrap_or("?").into(), pieces: vec![], damaged: vec![], films: vec![] };
    for (n, m) in v["made"].as_array().into_iter().flatten().enumerate() {
        let (film, index) = (m["film"].as_str().unwrap_or("").to_string(), m["piece"].as_u64().unwrap_or(0) as usize);
        let told = (film.clone(), m["name"].as_str().unwrap_or("?").to_string());
        if !out.films.contains(&told) {
            out.films.push(told);
        }
        match entry(&mut z, &n.to_string(), m["bytes"].as_u64().unwrap_or(0)) {
            Ok(data) if Some(digest(&data).as_str()) == m["sum"].as_str() => out.pieces.push(Piece { film, index, data, head: m["head"].as_str().unwrap_or("").into() }),
            _ => out.damaged.push((film, index)),
        }
    }
    Ok(out)
}

pub fn finish(p: &Open, pieces: &HashMap<usize, &[u8]>, out: &Path) -> Result<render::Done, String> {
    let film = load(&p.dir)?;
    let cache = p.dir.join(".postyframes");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    if p.about.encoder == "openh264" && render::coder(&p.about.kind)?.0.is_none() {
        return Err("this pack was made for the OpenH264 encoder. Set PF_ENCODER=openh264 to join it".into());
    }
    let plan = render::plan(&film, &cache, &p.about.set(None), p.about.saved()).1;
    for (i, place) in plan.iter().enumerate() {
        if let Some(b) = pieces.get(&p.about.first(i)) {
            crate::proof::forget(&place.1);
            fs::write(&place.1, b).map_err(|e| format!("can't write {}: {e}", place.1.display()))?;
        }
    }
    let track = p.dir.join(TRACK);
    if track.exists() {
        fs::copy(&track, sound::place(&film.cues, film.loud, p.about.frames as f64 / p.about.fps as f64, film.back > 0.0, &cache)).map_err(|e| e.to_string())?;
    }
    render::render(&film, out, &cache, &p.about.set(None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_leave_the_folder() {
        for n in ["a.png", "img/a b.png", "fonts/Größe.ttf"] {
            assert!(safe(n), "{n}");
        }
        for n in ["", "/etc/passwd", "../a", "a/../../b", "a//b", "./a", ".postyframes/x.mp4", "a/.hidden", "C:/x", "a\\b", "nul", "x/COM1.txt", "a\0b", "a/", "a."] {
            assert!(!safe(n), "{n}");
        }
    }

    #[test]
    fn work_is_shared_by_cost() {
        let all = share(&[9.0, 1.0, 1.0, 1.0, 1.0, 1.0, 4.0], 2);
        assert_eq!(all, [vec![0], vec![1, 2, 3, 4, 5, 6]]);
        assert_eq!(unspan("3,7-9").unwrap(), [3, 7, 8, 9]);
        assert_eq!(spans(&[9, 3, 7, 8]), "3,7-9");
        assert!(unspan("4-2").is_err() && unspan("x").is_err());
    }
}
