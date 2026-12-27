use crate::{
    net::{self, Body, Host},
    pack::{self, From, Packed},
    serve,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

pub const NO_FFMPEG: &str = "it has no ffmpeg, and this computer renders with it. Install ffmpeg there";

pub struct Work {
    pub packed: Packed,
    pub pieces: Vec<(usize, f64, PathBuf)>,
    pub head: Option<String>,
}

struct Unit {
    film: usize,
    piece: usize,
    cost: f64,
    path: PathBuf,
    done: bool,
    by: Vec<usize>,
}

#[derive(PartialEq, Clone)]
enum State {
    Asking,
    Ready,
    Lost(String),
    Out(String),
}

struct Seat {
    name: String,
    state: State,
    about: String,
    cores: f64,
    speed: f64,
    known: bool,
    start: f64,
    batch: Vec<usize>,
    moved: Instant,
    made: usize,
    busy: f64,
    films: HashSet<usize>,
    foreign: bool,
}

struct Board {
    units: Vec<Unit>,
    seats: Vec<Seat>,
    heads: Vec<Option<String>>,
    said: Vec<String>,
    end: Option<String>,
    moves: usize,
}

pub struct Told {
    pub machines: Vec<Value>,
    pub lines: Vec<String>,
}

enum Fail {
    Lost(String),
    Out(String),
    Busy,
}

fn text(b: &[u8]) -> String {
    serde_json::from_slice::<Value>(b).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or_else(|| "it did not answer like a postyframes server".into())
}

pub struct Card {
    pub version: String,
    pub build: String,
    pub on: String,
    pub cores: f64,
    pub ffmpeg: String,
    pub running: u64,
    pub waiting: u64,
    pub limits: Value,
}

pub fn ask(h: &Host) -> Result<Card, (bool, String)> {
    let (code, b) = h.call("GET", "/", Body::None, Duration::from_secs(8)).map_err(|e| (e.contains("open internet"), e))?;
    if code != 200 {
        return Err((code != 429 && code < 500, text(&b)));
    }
    let v: Value = serde_json::from_slice(&b).map_err(|_| (true, text(&b)))?;
    let s = |k: &str| v[k].as_str().unwrap_or("?").to_string();
    if v["postyframes"].as_str().is_none() {
        return Err((true, "it did not answer like a postyframes server".into()));
    }
    Ok(Card { version: s("postyframes"), build: v["build"].as_str().unwrap_or("unknown").to_string(), on: s("on"), cores: v["cores"].as_f64().unwrap_or(1.0).clamp(1.0, 1024.0), ffmpeg: s("ffmpeg"), running: v["running"].as_u64().unwrap_or(0), waiting: v["waiting"].as_u64().unwrap_or(0), limits: v["limits"].clone() })
}

impl Board {
    fn pace(&self, s: &Seat) -> f64 {
        let most = s.batch.iter().filter(|u| !self.units[**u].done).map(|u| self.units[*u].cost).fold(0.0, f64::max);
        let quiet = s.moved.elapsed().as_secs_f64() - s.start;
        if most > 0.0 && quiet * s.speed > most * 2.0 { most * 2.0 / quiet } else { s.speed }
    }

    fn alive(&self) -> f64 {
        self.seats.iter().filter(|s| s.state == State::Ready).map(|s| self.pace(s)).sum::<f64>().max(1e-6)
    }

    fn left(&self) -> f64 {
        self.units.iter().filter(|u| !u.done).map(|u| u.cost).sum::<f64>() / self.alive()
    }

    fn late(&self, m: usize) -> f64 {
        let s = &self.seats[m];
        let open: Vec<f64> = s.batch.iter().filter(|u| !self.units[**u].done).map(|u| self.units[*u].cost).collect();
        let quiet = s.moved.elapsed().as_secs_f64();
        let most = open.iter().copied().fold(0.0, f64::max) * 2.0 / s.speed + s.start;
        if quiet > most * 4.0 + 5.0 { f64::INFINITY } else { (open.iter().sum::<f64>() / s.speed).max(most - quiet).max(0.0) }
    }

    fn next(&mut self, m: usize) -> Option<(usize, Vec<usize>)> {
        let free: Vec<usize> = (0..self.units.len()).filter(|u| !self.units[*u].done && self.units[*u].by.is_empty()).collect();
        let speed = self.seats[m].speed;
        let mut take = vec![];
        if !free.is_empty() {
            let busy: HashSet<usize> = self.units.iter().filter(|u| !u.done && !u.by.is_empty()).map(|u| u.film).collect();
            let film = free.iter().map(|u| self.units[*u].film).find(|f| self.seats[m].films.contains(f) && !busy.contains(f)).or_else(|| free.iter().map(|u| self.units[*u].film).find(|f| !busy.contains(f))).unwrap_or(self.units[free[0]].film);
            let rest: f64 = free.iter().map(|u| self.units[*u].cost).sum();
            let goal = (rest * speed / self.alive() / 2.0).max(self.seats[m].start.min(2.0) * speed);
            let mut sum = 0.0;
            for u in free.into_iter().filter(|u| self.units[*u].film == film) {
                if !take.is_empty() && sum + self.units[u].cost / 2.0 > goal {
                    break;
                }
                sum += self.units[u].cost;
                take.push(u);
            }
        } else {
            let slow = (0..self.seats.len()).filter(|o| *o != m).max_by(|a, b| self.late(*a).total_cmp(&self.late(*b)))?;
            let late = self.late(slow);
            let open: Vec<usize> = self.seats[slow].batch.iter().copied().filter(|u| !self.units[*u].done && self.units[*u].by.len() < 2).collect();
            let start = self.seats[m].start;
            let (mut sum, film) = (0.0, self.units[*open.last()?].film);
            for u in open.into_iter().rev().filter(|u| self.units[*u].film == film) {
                let mine = start + (sum + self.units[u].cost) / speed;
                if mine > if late.is_finite() { late * 0.7 } else { f64::INFINITY } || !take.is_empty() && late.is_finite() && sum / speed > late / 2.0 {
                    break;
                }
                sum += self.units[u].cost;
                take.push(u);
            }
            if take.is_empty() {
                return None;
            }
            take.reverse();
            self.moves += take.len();
            let pieces: Vec<usize> = take.iter().map(|u| self.units[*u].piece).collect();
            self.said.push(format!("{} is slow, so {} also draws its piece{} {}", self.seats[slow].name, self.seats[m].name, if pieces.len() == 1 { "" } else { "s" }, pack::spans(&pieces)));
        }
        let film = self.units[*take.first()?].film;
        for u in &take {
            self.units[*u].by.push(m);
        }
        let s = &mut self.seats[m];
        (s.batch, s.moved) = (take.clone(), Instant::now());
        s.films.insert(film);
        Some((film, take))
    }

    fn give_back(&mut self, m: usize) -> Vec<usize> {
        let mut back = vec![];
        for u in std::mem::take(&mut self.seats[m].batch) {
            self.units[u].by.retain(|x| *x != m);
            if !self.units[u].done && self.units[u].by.is_empty() {
                back.push(self.units[u].piece);
            }
        }
        self.moves += back.len();
        back
    }

    fn drop_out(&mut self, m: usize, why: String, forever: bool) {
        let back = self.give_back(m);
        let go = if back.is_empty() { String::new() } else { format!(". Its piece{} {} go{} to another machine", if back.len() == 1 { "" } else { "s" }, pack::spans(&back), if back.len() == 1 { "es" } else { "" }) };
        let new = if forever { State::Out(why.clone()) } else { State::Lost(why.clone()) };
        if self.seats[m].state != new || !back.is_empty() {
            self.said.push(format!("{} {}: {why}{go}", self.seats[m].name, if forever { "is left out" } else { "does not answer" }));
        }
        self.seats[m].state = new;
        if self.seats.iter().all(|s| matches!(s.state, State::Out(_))) {
            self.end = Some("no machine can draw this film".into());
        }
    }

    fn all(&self) -> bool {
        self.units.iter().all(|u| u.done)
    }
}

struct Run {
    works: Vec<Work>,
    board: Mutex<Board>,
}

impl Run {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn over(&self) -> bool {
        let b = self.board();
        b.end.is_some() || b.all()
    }

    fn call(&self, h: &Host, method: &str, path: &str, body: impl Fn() -> Result<Vec<u8>, PathBuf>, wait: u64) -> Result<(u16, Vec<u8>), Fail> {
        let mut last = String::new();
        for pause in [0, 300, 900] {
            std::thread::sleep(Duration::from_millis(pause));
            let made = body();
            let b = match &made {
                Ok(b) if b.is_empty() => Body::None,
                Ok(b) => Body::Bytes(b),
                Err(p) => Body::File(p),
            };
            match h.call(method, path, b, Duration::from_secs(wait)) {
                Ok(a) => return Ok(a),
                Err(e) => last = e,
            }
            if self.over() {
                break;
            }
        }
        Err(Fail::Lost(last))
    }

    fn send(&self, h: &Host, film: usize) -> Result<(), Fail> {
        let p = &self.works[film].packed;
        for _ in 0..3 {
            let (code, b) = self.call(h, "PUT", &format!("/v1/films/{}", p.sum), || Ok(p.list.clone().into_bytes()), 60)?;
            if code == 200 {
                return Ok(());
            }
            if code != 202 {
                return Err(Fail::Out(text(&b)));
            }
            let v: Value = serde_json::from_slice(&b).map_err(|_| Fail::Out(text(&b)))?;
            for sum in v["missing"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let Some(i) = p.items.iter().find(|i| i.sum == sum) else { continue };
                let body = || match &i.from {
                    From::Bytes(b) => Ok(b.clone()),
                    From::Path(f) => Err(f.clone()),
                    From::Patched(f, p) => {
                        let mut all = vec![];
                        let read = p.open(f).and_then(|mut r| std::io::Read::read_to_end(&mut r, &mut all));
                        Ok(read.map(|_| all).unwrap_or_default())
                    }
                };
                let (code, b) = self.call(h, "PUT", &format!("/v1/files/{sum}"), body, 120)?;
                if code != 200 && code != 404 {
                    return Err(Fail::Out(format!("{}: {}", i.name, text(&b))));
                }
                self.board().seats.iter_mut().filter(|s| s.name == h.name).for_each(|s| s.moved = Instant::now());
            }
        }
        Err(Fail::Lost("it does not keep the film".into()))
    }

    fn keep(&self, m: usize, u: usize, data: &[u8]) -> Result<(), Fail> {
        let (film, path) = {
            let b = self.board();
            if b.units[u].done {
                return Ok(());
            }
            (b.units[u].film, b.units[u].path.clone())
        };
        let head = pack::head(self.works[film].packed.about.saved(), data);
        let tmp = path.with_extension(format!("{}-{m}.part.got", std::process::id()));
        fs::write(&tmp, data).map_err(|e| Fail::Out(format!("can't keep what it drew: {e}")))?;
        let mut b = self.board();
        if b.heads[film].as_ref().is_some_and(|h| *h != head) {
            let _ = fs::remove_file(&tmp);
            return Err(Fail::Out("its ffmpeg writes video that does not fit to the pieces of the others. Use the same ffmpeg version everywhere, for example the Docker image".into()));
        }
        fs::rename(&tmp, &path).map_err(|e| Fail::Out(format!("can't keep what it drew: {e}")))?;
        b.heads[film] = Some(head);
        b.units[u].done = true;
        b.seats[m].made += 1;
        b.seats[m].moved = Instant::now();
        Ok(())
    }

    fn batch(&self, m: usize, h: &Host, film: usize, units: &[usize]) -> Result<(), Fail> {
        self.send(h, film)?;
        let pieces: HashMap<usize, usize> = {
            let b = self.board();
            units.iter().map(|u| (b.units[*u].piece, *u)).collect()
        };
        let list = pack::spans(&pieces.keys().copied().collect::<Vec<_>>());
        let (code, b) = self.call(h, "POST", &format!("/v1/jobs?film={}&pieces={list}", self.works[film].packed.sum), || Ok(vec![]), 20)?;
        match code {
            202 => {}
            429 => return Err(Fail::Busy),
            404 | 507 => return Err(Fail::Lost(text(&b))),
            _ => return Err(Fail::Out(text(&b))),
        }
        let id = serde_json::from_slice::<Value>(&b).ok().and_then(|v| v["job"].as_u64()).ok_or(Fail::Out(text(&b)))?;
        let mut got: HashSet<usize> = HashSet::new();
        let (mut pause, mut before) = (60, 0);
        loop {
            let (code, b) = self.call(h, "GET", &format!("/v1/jobs/{id}"), || Ok(vec![]), 10)?;
            if code != 200 {
                return Err(Fail::Lost(text(&b)));
            }
            let v: Value = serde_json::from_slice(&b).map_err(|_| Fail::Lost(text(&b)))?;
            let state = v["state"].as_str().unwrap_or("").to_string();
            if state == "waiting" {
                self.board().seats[m].moved = Instant::now();
            }
            if v["same"] == false {
                self.board().seats[m].foreign = true;
            }
            for d in v["done"].as_array().into_iter().flatten() {
                let (Some(i), Some(sum)) = (d[0].as_u64().map(|i| i as usize), d[1].as_str()) else { continue };
                let Some(u) = pieces.get(&i).copied().filter(|_| !got.contains(&i)) else { continue };
                if !self.board().units[u].done {
                    let (code, data) = self.call(h, "GET", &format!("/v1/jobs/{id}/pieces/{i}"), || Ok(vec![]), 60)?;
                    if code != 200 || pack::digest(&data) != sum {
                        return Err(Fail::Lost(format!("piece {i} arrived damaged")));
                    }
                    self.keep(m, u, &data)?;
                    pause = 60;
                }
                got.insert(i);
            }
            let took = v["seconds"].as_f64().unwrap_or(0.0);
            if let Some(l) = v["loading"].as_f64().filter(|l| *l > 0.0) {
                self.board().seats[m].start = l;
            }
            let rest = {
                let mut b = self.board();
                let fresh = got.len() > before && got.len() < pieces.len() && !b.seats[m].known;
                before = got.len();
                let whole: f64 = got.iter().map(|i| b.units[pieces[i]].cost).sum();
                if got.len() == pieces.len() && took > 0.05 {
                    let s = &mut b.seats[m];
                    let now = whole / (took - s.start.min(took * 0.5)).max(0.02);
                    s.speed = if s.known { s.speed * 0.4 + now * 0.6 } else { now };
                    s.known = true;
                    s.busy += took;
                }
                if fresh && took > 0.05 {
                    let s = &mut b.seats[m];
                    s.speed = whole / (took - s.start.min(took * 0.5)).max(0.02);
                }
                b.end.is_some() || pieces.values().all(|u| b.units[*u].done)
            };
            if rest || got.len() == pieces.len() {
                if got.len() < pieces.len() {
                    let _ = h.call("DELETE", &format!("/v1/jobs/{id}"), Body::None, Duration::from_secs(4));
                    self.board().seats[m].busy += took;
                }
                self.board().give_back(m);
                return Ok(());
            }
            match state.as_str() {
                "failed" => return Err(Fail::Out(v["text"].as_str().unwrap_or("").to_string())),
                "stopped" => return Err(Fail::Lost(v["text"].as_str().unwrap_or("").to_string())),
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(pause));
            pause = (pause * 5 / 4).min(400);
        }
    }

    fn machine(&self, m: usize, h: &Host) {
        let mut wait = 0;
        while !self.over() {
            if self.board().seats[m].state != State::Ready {
                if wait > 0 {
                    wait -= 1;
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                match ask(h) {
                    Ok(c) if let Some(other) = pack::differs(&c.version, &c.build) => {
                        self.board().drop_out(m, format!("it runs {other}. Install the same release on both"), true);
                        return;
                    }
                    Ok(c) if c.ffmpeg == "none" && self.works.iter().all(|w| w.packed.about.encoder == "ffmpeg") => {
                        self.board().drop_out(m, NO_FFMPEG.into(), true);
                        return;
                    }
                    Ok(c) => {
                        let mut b = self.board();
                        let again = matches!(b.seats[m].state, State::Lost(_));
                        let s = &mut b.seats[m];
                        s.state = State::Ready;
                        s.about = format!("{}, {:.0} cores, ffmpeg {}", c.on, c.cores, c.ffmpeg);
                        if !s.known {
                            (s.cores, s.speed) = (c.cores, c.cores * 0.8);
                        }
                        let line = format!("{} {}: {}{}", s.name, if again { "is back" } else { "is ready" }, s.about, if c.running > 0 { ", busy with other work" } else { "" });
                        b.said.push(line);
                    }
                    Err((true, why)) => {
                        self.board().drop_out(m, why, true);
                        return;
                    }
                    Err((_, why)) => {
                        self.board().drop_out(m, why, false);
                        wait = 30;
                    }
                }
                continue;
            }
            let next = self.board().next(m);
            let Some((film, units)) = next else {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            };
            match self.batch(m, h, film, &units) {
                Ok(()) => {}
                Err(Fail::Busy) => {
                    self.board().give_back(m);
                    std::thread::sleep(Duration::from_secs(1));
                }
                Err(Fail::Lost(why)) if !self.over() => {
                    self.board().drop_out(m, why, false);
                    wait = 20;
                }
                Err(Fail::Out(why)) => {
                    self.board().drop_out(m, why, true);
                    return;
                }
                Err(_) => {}
            }
        }
    }
}

pub fn hosts(list: &str, token: &Option<String>, start: bool) -> Result<Vec<Host>, String> {
    let mut out: Vec<Host> = vec![];
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let h = if name == "here" {
            if !start {
                continue;
            }
            let key = net::secret();
            let limits = serve::Limits { mb: 20_000, disk: 40_000, minutes: 1e6, length: 1e9, jobs: 1, waiting: 64 };
            let at = std::env::temp_dir().join(format!("postyframes-here-{}", std::process::id()));
            let (real, _) = serve::start(([127, 0, 0, 1], 0).into(), crate::key::Key::Own(key.clone()), limits, Some(at))?;
            let mut h = Host::new(&real.to_string(), Some(key))?;
            h.name = "here".into();
            h
        } else {
            Host::new(name, token.clone())?
        };
        if out.iter().any(|o| o.name == h.name) {
            return Err(format!("{} is named twice in --on", h.name));
        }
        out.push(h);
    }
    if out.is_empty() && start { Err("--on needs machines, like --on render1,192.168.1.20 or --on here,render1".into()) } else { Ok(out) }
}

pub fn tidy() {
    let _ = fs::remove_dir_all(std::env::temp_dir().join(format!("postyframes-here-{}", std::process::id())));
}

pub fn run(works: Vec<Work>, hosts: &[Host], quiet: bool) -> Result<Told, String> {
    let begun = Instant::now();
    let seat = |h: &Host| Seat { name: h.name.clone(), state: State::Asking, about: String::new(), cores: 1.0, speed: 1.0, known: false, start: 0.4, batch: vec![], moved: begun, made: 0, busy: 0.0, films: HashSet::new(), foreign: false };
    let units: Vec<Unit> = works.iter().enumerate().flat_map(|(film, w)| w.pieces.iter().map(move |(piece, cost, path)| Unit { film, piece: *piece, cost: cost.max(1e-4), path: path.clone(), done: false, by: vec![] })).collect();
    let total = units.len();
    let heads = works.iter().map(|w| w.head.clone()).collect();
    let run = Arc::new(Run { works, board: Mutex::new(Board { units, seats: hosts.iter().map(seat).collect(), heads, said: vec![], end: None, moves: 0 }) });
    let say = |s: &str| {
        if !quiet {
            eprintln!("{:.1} s  {s}", begun.elapsed().as_secs_f64());
        }
    };
    let hands: Vec<_> = hosts
        .iter()
        .cloned()
        .enumerate()
        .map(|(m, h)| {
            let run = run.clone();
            std::thread::spawn(move || run.machine(m, &h))
        })
        .collect();
    let (mut told, mut at, mut dead, mut seen) = (0, Instant::now(), None::<Instant>, 0);
    crate::beat::now(format!("drawing on other machines, 0 of {total} pieces drawn"));
    loop {
        let over = run.over();
        let (lines, status) = {
            let mut b = run.board();
            let done = b.units.iter().filter(|u| u.done).count();
            if done > seen {
                seen = done;
                crate::beat::now(format!("drawing on other machines, {done} of {total} pieces drawn, about {:.0} s left", b.left().ceil()));
            }
            let status = if done > told && !over && (at.elapsed().as_secs() >= 5 || done - told >= total.div_ceil(10).max(2)) {
                told = done;
                at = Instant::now();
                let rates: Vec<String> = b.seats.iter().map(|s| match &s.state {
                    State::Ready => format!("{} drew {}, has {}", s.name, s.made, s.batch.iter().filter(|u| !b.units[**u].done).count()),
                    State::Asking => format!("{} not asked yet", s.name),
                    _ => format!("{} away", s.name),
                }).collect();
                Some(format!("{done} of {total} pieces drawn, about {:.0} s left. {}", b.left().ceil(), rates.join("; ")))
            } else {
                None
            };
            let none = b.seats.iter().all(|s| matches!(s.state, State::Lost(_) | State::Out(_)));
            dead = if none { dead.or(Some(Instant::now())) } else { None };
            let never = b.seats.iter().all(|s| s.about.is_empty());
            if dead.is_some_and(|d| never || d.elapsed().as_secs() >= 20) && b.end.is_none() && !b.all() {
                b.end = Some("no machine answers".into());
            }
            (std::mem::take(&mut b.said), status)
        };
        lines.iter().chain(&status).for_each(|l| say(l));
        if over {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let end = Instant::now();
    while end.elapsed().as_secs() < 2 && hands.iter().any(|h| !h.is_finished()) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let b = run.board();
    if let Some(why) = b.end.as_ref().filter(|_| !b.units.iter().all(|u| u.done)) {
        let missing: Vec<String> = run.works.iter().enumerate().filter_map(|(f, w)| {
            let left: Vec<usize> = b.units.iter().filter(|u| u.film == f && !u.done).map(|u| u.piece).collect();
            (!left.is_empty()).then(|| format!("{} pieces {}", w.packed.about.name, pack::spans(&left)))
        }).collect();
        let who: Vec<String> = b.seats.iter().filter_map(|s| match &s.state {
            State::Lost(w) | State::Out(w) => Some(format!("\n{}: {w}", s.name)),
            _ => None,
        }).collect();
        let done = b.units.iter().filter(|u| u.done).count();
        return Err(format!("stopped, {why}. {done} of {total} pieces are drawn and kept. Missing: {}{}\nRun the same command again to go on from there. Add `here` to --on to let this computer draw too, or leave --on away to draw the rest here", missing.join("; "), who.concat()));
    }
    let machines = b.seats.iter().map(|s| json!({"machine": s.name, "about": s.about, "pieces": s.made, "seconds_of_work": (s.busy * 10.0).round() / 10.0, "state": match &s.state { State::Ready => "ready".to_string(), State::Asking => "never answered".into(), State::Lost(w) | State::Out(w) => w.clone() }})).collect();
    let mut lines: Vec<String> = b.seats.iter().map(|s| format!("{}  {} piece{}{}", s.name, s.made, if s.made == 1 { "" } else { "s" }, match &s.state { State::Lost(w) | State::Out(w) => format!(", then: {w}"), _ => format!(" in {:.1} s of work", s.busy) })).collect();
    if b.moves > 0 {
        lines.push(format!("{} piece{} moved to another machine on the way", b.moves, if b.moves == 1 { " was" } else { "s were" }));
    }
    if b.seats.iter().any(|s| s.foreign && s.made > 0) {
        lines.push("Some machines have another kind of processor. Their pieces can differ slightly in colour from those of this computer".into());
    }
    Ok(Told { machines, lines })
}
