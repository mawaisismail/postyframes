use crate::{film::{self, Film, Problem}, same, truth};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

const MOST: usize = 30;
const WEIGHT: usize = 4_000_000;

type Size = Option<(u32, u32)>;

#[derive(Clone, PartialEq)]
pub struct Text {
    pub film: String,
    pub parts: BTreeMap<String, String>,
}

#[derive(Clone)]
pub struct Look {
    pub at: Vec<f64>,
    pub whole: bool,
}

#[derive(Clone)]
pub struct Kept {
    pub n: usize,
    pub by: String,
    pub when: u64,
    pub hash: String,
    pub errors: Option<usize>,
    pub warnings: usize,
    pub looks: Vec<Look>,
    pub out: Option<String>,
}

pub struct Found {
    pub seal: String,
    pub list: Vec<Problem>,
}

#[derive(Default)]
pub struct Log {
    pub all: Vec<Kept>,
    pub checked: Option<usize>,
    pub answered: BTreeMap<String, String>,
    pub found: Option<Found>,
    pub retell: Value,
    pub made: Option<String>,
}

fn seal(file: &Path, size: Size) -> String {
    let home = file.parent().unwrap_or(Path::new(""));
    let mut all: Vec<PathBuf> = film::TAKEN.with_borrow(|t| t.iter().map(|f| home.join(f)).collect());
    all.extend(truth::files().iter().map(|f| home.join(&f.from)));
    all.extend([home.join("brief.md"), file.to_path_buf()]);
    all.sort();
    all.dedup();
    let each: Vec<String> = all.iter().map(|p| std::fs::metadata(p).map_or(String::new(), |m| format!("{} {:?}", m.len(), m.modified().ok()))).collect();
    format!("{:016x}", film::hash(format!("{} {size:?} {each:?} {:?}", crate::memo::seal(), film::VALUES.read().map(|v| format!("{v:?}")).unwrap_or_default()).as_bytes()))
}

pub fn findings(file: &Path, size: Size) -> Option<Vec<Problem>> {
    let now = seal(file, size);
    Log::open(file).found.filter(|f| f.seal == now).map(|f| f.list)
}

fn mark(t: &Text) -> String {
    format!("{:016x}", film::hash(json!([t.film, t.parts]).to_string().as_bytes()))
}

pub fn text(file: &Path) -> Result<Text, String> {
    let main = crate::film::film_text(file)?;
    let home = file.parent().unwrap_or(Path::new(""));
    let mut names: std::collections::BTreeSet<String> = film::TAKEN.with_borrow(|t| t.iter().filter(|f| [".html", ".brand", ".js", ".json", ".svg", ".csv"].iter().any(|e| f.to_ascii_lowercase().ends_with(e))).cloned().collect());
    names.extend(truth::files().iter().map(|f| plain(&f.from)));
    let parts = names.into_iter().filter_map(|n| std::fs::read_to_string(home.join(&n)).ok().filter(|t| t.len() < 500_000).map(|t| (n, t))).collect();
    Ok(Text { film: main, parts })
}

fn plain(name: &str) -> String {
    name.trim_start_matches("./").replace('\\', "/")
}

pub fn data(t: &Text) -> std::collections::BTreeSet<String> {
    let html = t.parts.iter().filter(|p| p.0.ends_with(".html")).map(|p| p.1);
    let mut all = std::collections::BTreeSet::new();
    for a in std::iter::once(&t.film).chain(html).flat_map(|s| truth::split(s).1).flatten().filter(|a| !a.from.is_empty()) {
        if a.from.contains("{{") {
            all.extend(t.parts.keys().filter(|p| [".csv", ".json"].iter().any(|e| p.to_ascii_lowercase().ends_with(e))).cloned());
        } else {
            all.insert(plain(&a.from));
        }
    }
    all
}

fn home(file: &Path) -> PathBuf {
    file.parent().unwrap_or(Path::new("")).join(".postyframes/versions").join(file.file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string()))
}

fn put(to: &Path, text: &str) -> std::io::Result<()> {
    let part = to.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, text)?;
    std::fs::rename(&part, to)
}

impl Log {
    pub fn open(file: &Path) -> Log {
        let Some(v) = std::fs::read_to_string(home(file).join("log.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Log::default() };
        let look = |l: &Value| Look { at: l["at"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect(), whole: l["whole"] == true };
        let word = |x: &Value| x.as_str().map(str::to_string);
        Log {
            all: v["versions"].as_array().into_iter().flatten().filter_map(|k| Some(Kept { n: k["n"].as_u64()? as usize, by: word(&k["by"])?, when: k["when"].as_u64()?, hash: word(&k["hash"])?, errors: k["errors"].as_u64().map(|e| e as usize), warnings: k["warnings"].as_u64().unwrap_or(0) as usize, looks: k["looks"].as_array().into_iter().flatten().map(look).collect(), out: word(&k["out"]) })).collect(),
            retell: v["retell"].clone(),
            made: word(&v["made"]),
            found: v["seal"].as_str().map(|s| Found { seal: s.to_string(), list: v["found"].as_array().into_iter().flatten().filter_map(|p| Some(Problem { error: p[0] == true, code: Box::leak(word(&p[1])?.into_boxed_str()), text: word(&p[2])?, place: word(&p[3])?, time: p[4].as_f64().zip(p[5].as_f64()) })).collect() }),
            checked: v["checked"].as_u64().map(|n| n as usize),
            answered: v["answered"].as_object().into_iter().flatten().filter_map(|(k, s)| Some((k.clone(), word(s)?))).collect(),
        }
    }

    pub fn close(&self, file: &Path) {
        let all: Vec<Value> = self.all.iter().map(|k| json!({"n": k.n, "by": k.by, "when": k.when, "hash": k.hash, "errors": k.errors, "warnings": k.warnings, "looks": k.looks.iter().map(|l| json!({"at": l.at, "whole": l.whole})).collect::<Vec<_>>(), "out": k.out})).collect();
        let found: Vec<Value> = self.found.iter().flat_map(|f| &f.list).map(|p| json!([p.error, p.code, p.text, p.place, p.time.map(|t| t.0), p.time.map(|t| t.1)])).collect();
        let _ = std::fs::create_dir_all(home(file));
        let _ = put(&home(file).join("log.json"), &json!({"seal": self.found.as_ref().map(|f| &f.seal), "found": found, "versions": all, "retell": self.retell, "made": self.made, "checked": self.checked, "answered": self.answered}).to_string());
    }

    pub fn keep(&mut self, file: &Path, now: &Text, by: &str) -> usize {
        let hash = mark(now);
        if let Some(k) = self.all.last().filter(|k| k.hash == hash) {
            return k.n;
        }
        let n = self.all.last().map_or(1, |k| k.n + 1);
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let dir = home(file);
        if std::fs::create_dir_all(&dir).is_err() || put(&dir.join(format!("{n}.json")), &json!({"film": now.film, "parts": now.parts}).to_string()).is_err() {
            return 0;
        }
        self.all.push(Kept { n, by: by.into(), when, hash, errors: None, warnings: 0, looks: vec![], out: None });
        let needed = [self.checked, self.seen().map(|k| k.n), self.all.first().map(|k| k.n), Some(n)];
        let weight = |k: &Kept| std::fs::metadata(dir.join(format!("{}.json", k.n))).map_or(0, |m| m.len() as usize);
        let mut total: usize = self.all.iter().map(weight).sum();
        while self.all.len() > MOST || total > WEIGHT {
            let Some(i) = self.all.iter().position(|k| !needed.contains(&Some(k.n))) else { break };
            total -= weight(&self.all[i]).min(total);
            let _ = std::fs::remove_file(dir.join(format!("{}.json", self.all[i].n)));
            self.all.remove(i);
        }
        n
    }

    pub fn seen(&self) -> Option<&Kept> {
        self.all.iter().rfind(|k| k.looks.iter().any(|l| l.whole))
    }

    pub fn get(&self, n: usize) -> Option<&Kept> {
        self.all.iter().find(|k| k.n == n)
    }

    pub fn edit(&mut self, n: usize) -> Option<&mut Kept> {
        self.all.iter_mut().find(|k| k.n == n)
    }
}

pub fn fetch(file: &Path, n: usize) -> Result<Text, String> {
    let kept = Log::open(file);
    let have = || kept.all.iter().map(|k| k.n.to_string()).collect::<Vec<_>>().join(", ");
    let v: Value = std::fs::read_to_string(home(file).join(format!("{n}.json"))).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| format!("version {n} of {} is not kept. {}", file.display(), if kept.all.is_empty() { "Nothing is kept yet: every check and render keeps one".to_string() } else { format!("Kept: {}", have()) }))?;
    Ok(Text { film: v["film"].as_str().unwrap_or("").to_string(), parts: v["parts"].as_object().into_iter().flatten().filter_map(|(k, t)| Some((k.clone(), t.as_str()?.to_string()))).collect() })
}

pub fn film(file: &Path, text: &Text, size: Size) -> Result<(Film, String), String> {
    let taken = film::TAKEN.with_borrow(|t| t.clone());
    let said = truth::USED.with_borrow(|u| u.clone());
    film::OLD.set(text.parts.clone());
    let done = film::shaped(&text.film, file, size).and_then(|src| film::read(&src, file));
    film::OLD.take();
    film::TAKEN.set(taken);
    truth::USED.set(said);
    let (film, bad) = done?;
    match bad.first() {
        Some(p) => Err(format!("that version can't be read: {}", p.text)),
        None => Ok((film, whole(file, text))),
    }
}

pub fn drawn(file: &Path, t: &Text) -> String {
    if !t.film.contains("<script") && !t.film.contains("<draw") {
        return t.film.clone();
    }
    let taken = film::TAKEN.with_borrow(|t| t.clone());
    film::OLD.set(t.parts.clone());
    let notes: String = crate::note::all(&t.film).iter().map(|n| &t.film[n.all.clone()]).collect();
    let out = crate::script::expand(&crate::note::strip(&t.film), file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), &mut vec![]);
    film::OLD.take();
    film::TAKEN.set(taken);
    out + &notes
}

pub fn whole(file: &Path, t: &Text) -> String {
    t.parts.iter().filter(|p| p.0.ends_with(".html")).fold(drawn(file, t), |all, (_, p)| all + "\n" + p)
}

pub fn start(file: &Path, brief: &Path) {
    let mut log = Log::open(file);
    log.made = std::fs::canonicalize(brief).ok().map(|p| p.to_string_lossy().to_string());
    if let Ok(t) = text(file) {
        let n = log.keep(file, &t, "start");
        log.checked = Some(n).filter(|n| *n > 0);
        log.close(file);
    }
}

pub fn looked(film: &Film, file: &Path, at: &[f64], whole: bool) {
    let Some(t) = text(file).ok().filter(|_| whole || !at.is_empty()) else { return };
    let mut log = Log::open(file);
    let n = log.keep(file, &t, "look");
    if let Some(k) = log.edit(n) {
        k.looks.retain(|l| !(whole && l.whole));
        k.looks.push(Look { at: at.iter().map(|t| (t.clamp(0.0, film.dur) * 100.0).round() / 100.0).collect(), whole });
        let extra = k.looks.len().saturating_sub(8);
        k.looks.drain(..extra);
        log.close(file);
    }
}

pub struct After {
    pub notes: Vec<String>,
}

pub fn checked(film: &Film, file: &Path, size: Size, by: &str, list: Option<&[Problem]>, out: Option<&str>) -> After {
    let mut after = After { notes: vec![] };
    let Ok(now) = text(file) else { return after };
    let mut log = Log::open(file);
    let before = log.checked;
    let n = log.keep(file, &now, by);
    if let Some(old) = before.filter(|b| *b != n) {
        if let Ok(old) = fetch(file, old) {
            after.notes = same::notes(film, &whole(file, &now), || self::film(file, &old, size).ok(), &whole(file, &old));
        }
    }
    log.checked = Some(n).filter(|n| *n > 0);
    if let Some(l) = list {
        log.found = Some(Found { seal: seal(file, size), list: l.to_vec() });
    }
    if let Some(k) = log.edit(n) {
        if let Some(l) = list {
            k.errors = Some(l.iter().filter(|p| p.error).count());
            k.warnings = l.iter().filter(|p| !p.error).count();
        }
        if let Some(o) = out {
            k.out = Some(o.to_string());
        }
    }
    log.close(file);
    after
}

pub fn number(file: &Path) -> Option<usize> {
    file.file_stem().and_then(|s| s.to_string_lossy().chars().filter(char::is_ascii_digit).collect::<String>().parse().ok())
}

fn beside(file: &Path) -> PathBuf {
    file.parent().unwrap_or(Path::new("")).join("brief.md")
}

fn started(file: &Path) -> bool {
    let log = Log::open(file);
    match &log.made {
        Some(from) => std::fs::canonicalize(beside(file)).is_ok_and(|p| p.to_string_lossy() == *from),
        None => log.all.first().is_some_and(|k| k.by == "start"),
    }
}

pub fn follows(film: &Film, file: &Path, part: &str) -> bool {
    !crate::brief::reworded(film, part) || started(file)
}

pub fn brief(film: &Film, file: &Path) -> (String, Option<String>) {
    let path = beside(file);
    let Some(part) = std::fs::read_to_string(&path).ok().and_then(|t| crate::brief::section(&t, number(file)).ok()) else { return Default::default() };
    match crate::brief::stranger(film, &part).filter(|_| !started(file)) {
        Some(name) => (String::new(), Some(format!("{} was left out: \"{name}\" and most of its words are not in this film. If it is the brief of this film: `postyframes brief {} {}`", path.display(), path.display(), file.display()))),
        None => (part, None),
    }
}

pub fn apps(file: &Path) -> Vec<&'static str> {
    std::fs::read_to_string(beside(file)).map_or(vec![], |t| crate::asked::apps(&t, number(file)))
}

pub fn ago(when: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match now.saturating_sub(when) {
        s if s < 90 => "just now".into(),
        s if s < 5400 => format!("{} min ago", s.div_ceil(60)),
        s if s < 129_600 => format!("{} h ago", (s + 1800) / 3600),
        s => format!("{} days ago", (s + 43200) / 86400),
    }
}
