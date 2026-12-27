use crate::{
    draw::{Canvas, fingerprint, samples, shot},
    film::{Film, Kind},
    room::{self, Gate, MB},
    world::chip,
};
use image::RgbaImage;
use rayon::prelude::*;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    time::{Instant, SystemTime},
};

pub struct Set {
    pub blur: bool,
    pub draft: bool,
    pub small: bool,
    pub light: bool,
    pub part: Option<(usize, usize)>,
    pub only: Option<Vec<usize>>,
    pub plain: bool,
}

pub struct Done {
    pub pieces: usize,
    pub made: usize,
    pub frames: usize,
    pub drawn: usize,
    pub chip: Option<bool>,
    pub times: String,
    pub tested: String,
    pub looks: Vec<(f64, Look)>,
}

pub enum Look {
    Drawn(RgbaImage),
    Kept(PathBuf, usize),
}

thread_local! {
    static CANVAS: std::cell::RefCell<Option<Canvas>> = const { std::cell::RefCell::new(None) };
}

pub fn passing(line: &str) -> bool {
    let line = line.trim_end();
    line.ends_with(" seconds drawn") || line.ends_with("Going on with the rest") || line.contains(" pieces drawn, about ")
}

pub const TRIAL: &str = include_str!("../assets/chip.html");
const LOOK: u32 = 25;

pub fn try_chip() {
    chip::suit(true);
    if !chip::able() {
        if chip::fault().is_some() {
            println!("not ready: {}", chip::why());
        }
        return;
    }
    if chip::unsure() {
        chip_wins();
        return;
    }
    let Ok((film, _)) = crate::film::read(TRIAL, Path::new("chip.html")) else { return };
    let (mut canvas, mut out) = (Canvas::new(&film), vec![]);
    chip::choose(true);
    [0.5, 2.5, 4.5].iter().for_each(|t| canvas.average_into(&film, *t, 1, 0.0, &mut out));
}

fn chip_wins() -> bool {
    if let Some(quick) = chip::settled() {
        return quick;
    }
    let Ok((film, _)) = crate::film::read(TRIAL, Path::new("chip.html")) else { return true };
    let mut canvas = Canvas::new(&film);
    let mut out = vec![];
    let mut round = |chip: bool, k: f64| {
        chip::choose(chip);
        let begun = Instant::now();
        [0.5, 2.5, 4.5].iter().for_each(|t| canvas.average_into(&film, t + k / film.fps as f64, 1, 0.0, &mut out));
        begun.elapsed().as_secs_f64()
    };
    round(true, 0.0);
    let (chip, processor) = (round(true, 1.0), round(false, 1.0));
    chip::choose(true);
    if chip::on() {
        chip::settle(chip < processor);
    }
    chip < processor && chip::on()
}

#[cfg(test)]
pub fn yuv(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![];
    yuv_into(px, w, h, &mut out);
    out
}

fn yuv_into(px: &[u8], w: usize, h: usize, out: &mut Vec<u8>) {
    crate::even::slopes(px, w, |off| planes(px, off, w, h, out));
}

fn luma_of(p: &[u8; 4]) -> i32 {
    11966 * p[0] as i32 + 40254 * p[1] as i32 + 4064 * p[2] as i32 + (16 << 16)
}

fn light(px: &[u8], out: &mut [u8]) {
    out.iter_mut().zip(px.as_chunks::<4>().0).for_each(|(y, p)| *y = ((luma_of(p) + 32768) >> 16) as u8);
}

fn tones(a: &[u8], b: &[u8], u: &mut [u8], v: &mut [u8]) {
    for (((a, b), u), v) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0).zip(u).zip(v) {
        let s = |k: usize| a[k] as i32 + a[k + 4] as i32 + b[k] as i32 + b[k + 4] as i32;
        let (r, g, b) = (s(0), s(1), s(2));
        *u = ((-6596 * r - 22189 * g + 28785 * b + (128 << 18) + 131072) >> 18) as u8;
        *v = ((28785 * r - 26145 * g - 2640 * b + (128 << 18) + 131072) >> 18) as u8;
    }
}

fn planes(px: &[u8], off: &crate::even::Slopes, w: usize, h: usize, out: &mut Vec<u8>) {
    use crate::even::{BLOCK, STEPS};
    out.clear();
    out.resize(w * h * 3 / 2, 0);
    let (luma, chroma) = out.split_at_mut(w * h);
    for (n, (line, row)) in luma.chunks_exact_mut(w).zip(px.chunks_exact(w * 4)).enumerate() {
        let Some(line_off) = off.row(n) else {
            light(row, line);
            continue;
        };
        for (((line, row), d), spot) in line.chunks_mut(BLOCK / 4).zip(row.chunks(BLOCK)).zip(line_off.chunks(BLOCK)).zip(off.spots(n)) {
            if *spot {
                bent(row, d, STEPS[n & 1], line);
            } else {
                light(row, line);
            }
        }
    }
    let (u, v) = chroma.split_at_mut(w * h / 4);
    let (none, calm) = (vec![0i8; w * 4], vec![false; (w * 4).div_ceil(BLOCK)]);
    for (n, ((pair, u), v)) in px.chunks_exact(w * 8).zip(u.chunks_exact_mut(w / 2)).zip(v.chunks_exact_mut(w / 2)).enumerate() {
        let (a, b) = pair.split_at(w * 4);
        let (c, d) = (off.row(n * 2), off.row(n * 2 + 1));
        if c.is_none() && d.is_none() {
            tones(a, b, u, v);
            continue;
        }
        let spots = [n * 2, n * 2 + 1].map(|y| off.row(y).map_or(&calm[..], |_| off.spots(y)));
        let [c, d] = [c, d].map(|x| x.unwrap_or(&none));
        let blocks = a.chunks(BLOCK).zip(b.chunks(BLOCK)).zip(c.chunks(BLOCK).zip(d.chunks(BLOCK)));
        for ((((a, b), (c, d)), (u, v)), (up, low)) in blocks.zip(u.chunks_mut(BLOCK / 8).zip(v.chunks_mut(BLOCK / 8))).zip(spots[0].iter().zip(spots[1])) {
            if *up || *low {
                bent_tones([a, b], [c, d], STEPS[n & 1], u, v);
            } else {
                tones(a, b, u, v);
            }
        }
    }
}

fn bent(px: &[u8], off: &[i8], step: [i32; 2], out: &mut [u8]) {
    for ((y, p), d) in out.chunks_mut(2).zip(px.chunks(8)).zip(off.chunks(8)) {
        for (((y, p), d), step) in y.iter_mut().zip(p.as_chunks::<4>().0).zip(d.as_chunks::<4>().0).zip(step) {
            let more = ((11966 * d[0] as i32 + 40254 * d[1] as i32 + 4064 * d[2] as i32) >> 8) + step * 256;
            let none = (u32::from_ne_bytes(d.map(|v| v as u8)) == 0) as i32;
            *y = ((luma_of(p) + more + (32768 - more) * none) >> 16) as u8;
        }
    }
}

fn bent_tones([a, b]: [&[u8]; 2], [c, d]: [&[i8]; 2], step: [i32; 2], u: &mut [u8], v: &mut [u8]) {
    let ([a, b], [c, d]) = ([a, b].map(|x| x.as_chunks::<8>().0), [c, d].map(|x| x.as_chunks::<8>().0));
    for (x, ((((a, b), (c, d)), u), v)) in a.iter().zip(b).zip(c.iter().zip(d)).zip(u).zip(v).enumerate() {
        let s = |k: usize| a[k] as i32 + a[k + 4] as i32 + b[k] as i32 + b[k + 4] as i32;
        let m = |k: usize| c[k] as i32 + c[k + 4] as i32 + d[k] as i32 + d[k + 4] as i32;
        let half = if u64::from_ne_bytes(c.map(|v| v as u8)) | u64::from_ne_bytes(d.map(|v| v as u8)) == 0 { 128 } else { step[x & 1] };
        let mix = |i: i32, j: i32, k: i32| ((i * s(0) + j * s(1) + k * s(2) + (128 << 18) + ((i * m(0) + j * m(1) + k * m(2) + (half << 18)) >> 8)) >> 18) as u8;
        *u = mix(-6596, -22189, 28785);
        *v = mix(28785, -26145, -2640);
    }
}

pub fn straight(mut px: Vec<u8>) -> Vec<u8> {
    unmix(&mut px);
    px
}

fn unmix(px: &mut [u8]) {
    for p in px.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] > 0 && p[3] < 255) {
        let a = p[3] as u32;
        p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8);
    }
}

pub fn over_grey(mut px: Vec<u8>) -> Vec<u8> {
    for p in px.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] < 255) {
        let rest = (255 - p[3] as u32) * 150 / 255;
        p[..3].iter_mut().for_each(|c| *c = (*c as u32 + rest).min(255) as u8);
        p[3] = 255;
    }
    px
}

pub const LOOKS: usize = 12;
pub const MIDS: usize = 4;

pub fn moments(film: &Film) -> Vec<f64> {
    let mut all: Vec<f64> = (0..LOOKS).map(|i| if i == 0 { 0.0 } else { film.end() * (i as f64 + 0.4) / LOOKS as f64 }).collect();
    let mids = crate::midway::all(film, MIDS);
    let mut turns = events(film);
    turns.retain(|t| !mids.iter().any(|m| (m.t - t).abs() < 0.3));
    let mut now = mids;
    now.extend(turns.into_iter().take(LOOKS - 2 - MIDS).map(|t| crate::midway::Mid { t, why: String::new() }));
    crate::midway::into(&mut all, &now);
    all
}

fn events(film: &Film) -> Vec<f64> {
    let mut clicks: Vec<f64> = vec![];
    let mut lands: Vec<f64> = vec![];
    for s in &film.scenes {
        let flights = s.nodes.iter().filter(|n| !n.quiet || n.flight.as_ref().is_some_and(|f| f.tip)).filter_map(|n| n.flight.as_ref()).filter(|f| !f.repeat);
        flights.for_each(|f| if f.tip { &mut clicks } else { &mut lands }.push(s.start + f.at + f.time + 0.1));
        clicks.extend(s.story.iter().filter(|e| e.line.starts_with("click") || e.line.starts_with("tap")).map(|e| s.start + (e.from + e.to) / 2.0));
    }
    let mut seen: Vec<&str> = vec![];
    for m in film.moments.iter().filter(|m| m.what == crate::cause::What::Lands) {
        if let Some(s) = film.scenes.get(m.scene).filter(|_| !seen.contains(&m.id.as_str())) {
            seen.push(&m.id);
            lands.push(s.start + m.at);
        }
    }
    let mut out: Vec<f64> = vec![];
    for t in clicks.into_iter().chain(lands).filter(|t| *t < film.end() - 0.05) {
        if !out.iter().any(|o| (o - t).abs() < 0.3) {
            out.push(t);
        }
    }
    out
}

pub fn columns(film: &Film, n: usize) -> usize {
    if film.w > film.h { 3 } else { 6 }.min(n)
}

pub fn tile(film: &Film, n: usize) -> (u32, u32) {
    let wide = (920 / columns(film, n)) as u32;
    (wide, (wide as f64 * film.h as f64 / film.w as f64).round() as u32)
}

pub fn sheet(film: &Film) -> (usize, (u32, u32)) {
    let shape = film.h as f64 / film.w as f64;
    let gap = 8.0;
    let wide = |c: usize| {
        let (c, r) = (c as f64, LOOKS.div_ceil(c) as f64);
        let edge = ((1560.0 - gap) / c - gap).min(((1560.0 - gap) / r - gap) / shape);
        let all = (1_140_000.0 / (c * r * shape)).sqrt() - gap;
        edge.min(all).min(film.w as f64)
    };
    let columns = [2, 3, 4, 6].into_iter().max_by(|a, b| wide(*a).total_cmp(&wide(*b))).unwrap_or(4);
    let w = wide(columns).max(16.0).floor();
    (columns, (w as u32, (w * shape).round().max(1.0) as u32))
}

fn small(px: Vec<u8>, film: &Film, (w, h): (u32, u32)) -> Option<RgbaImage> {
    let full = RgbaImage::from_raw(film.w as u32, film.h as u32, over_grey(px))?;
    Some(image::imageops::resize(&full, w, h, image::imageops::FilterType::Triangle))
}

fn decoded(film: &Film, piece: &Path, frames: &[usize], size: (u32, u32)) -> Option<Vec<RgbaImage>> {
    let name = piece.to_string_lossy().to_string();
    let pick = frames.iter().map(|k| format!("eq(n\\,{k})")).collect::<Vec<_>>().join("+");
    let way = format!("select={pick},setpts=N/FRAME_RATE/TB,scale=in_color_matrix=bt709:in_range=tv:flags=bilinear+accurate_rnd+full_chroma_int");
    let coder: &[&str] = if film.clear && name.ends_with(".webm") { &["-c:v", "libvpx-vp9"] } else { &[] };
    let mut run = ffmpeg(&["-threads", "1", "-filter_threads", "1"])
        .args(coder)
        .args(["-i", &name, "-vf", &way, "-frames:v", &frames.len().to_string(), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut pipe = run.stdout.take()?;
    let made = frames
        .iter()
        .map(|_| {
            let mut px = vec![0; film.w as usize * film.h as usize * 4];
            pipe.read_exact(&mut px).ok()?;
            px.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] < 255).for_each(|p| {
                let a = p[3] as u32;
                p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
            });
            small(px, film, size)
        })
        .collect();
    drop(pipe);
    let _ = run.wait();
    made
}

pub fn stills(film: &Film, looks: Vec<(f64, Look)>, size: (u32, u32)) -> Result<Vec<RgbaImage>, String> {
    let mut wanted: BTreeMap<&Path, BTreeSet<usize>> = BTreeMap::new();
    for (_, look) in &looks {
        match look {
            Look::Kept(piece, k) => _ = wanted.entry(piece).or_default().insert(*k),
            Look::Drawn(_) => crate::beat::more(1),
        }
    }
    let read: HashMap<(PathBuf, usize), RgbaImage> = wanted
        .into_par_iter()
        .filter_map(|(piece, frames)| {
            let frames: Vec<usize> = frames.into_iter().collect();
            let made = decoded(film, piece, &frames, size)?;
            crate::beat::more(made.len());
            Some(frames.into_iter().zip(made).map(|(k, x)| ((piece.to_path_buf(), k), x)).collect::<Vec<_>>())
        })
        .flatten()
        .collect();
    let mut canvas = None;
    looks
        .into_iter()
        .map(|(t, look)| match look {
            Look::Drawn(x) => Ok(x),
            Look::Kept(piece, k) => match read.get(&(piece, k)) {
                Some(x) => Ok(x.clone()),
                None => {
                    let drawn = small(canvas.get_or_insert_with(|| Canvas::new(film)).average(film, t, 1, 0.0), film, size);
                    crate::beat::more(1);
                    drawn.ok_or("the picture could not be made".into())
                }
            },
        })
        .collect()
}

fn ffmpeg(args: &[&str]) -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-loglevel", "error", "-y"]).args(args);
    c
}

struct Plan {
    cores: usize,
    lanes: usize,
    room: usize,
    guess: usize,
    store: usize,
    shelf: usize,
    reuse: usize,
    rest: usize,
    limit: usize,
}

const BATCH: usize = 4;
const THREADS: &str = "3";

enum Turn {
    Start,
    Write(Option<Vec<u8>>),
}

#[derive(Default)]
struct Lane {
    alive: usize,
    asks: bool,
    done: HashMap<usize, Option<Vec<u8>>>,
}

struct Row {
    most: usize,
    lanes: std::sync::Mutex<Vec<Lane>>,
    bell: std::sync::Condvar,
}

impl Row {
    fn new(lanes: usize) -> Row {
        Row { most: lanes * BATCH, lanes: std::sync::Mutex::new((0..lanes).map(|_| Lane::default()).collect()), bell: std::sync::Condvar::new() }
    }

    fn open(&self) -> std::sync::MutexGuard<'_, Vec<Lane>> {
        self.lanes.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn next(&self, lane: usize, head: usize, more: bool) -> Turn {
        let mut all = self.open();
        all[lane].asks = more;
        self.bell.notify_all();
        loop {
            let (sum, own) = (all.iter().map(|l| l.alive).sum::<usize>(), all[lane].alive);
            if more && sum < self.most && all.iter().all(|l| !l.asks || l.alive >= own) {
                all[lane].alive += 1;
                return Turn::Start;
            }
            if let Some(image) = all[lane].done.remove(&head) {
                all[lane].asks = false;
                self.bell.notify_all();
                return Turn::Write(image);
            }
            all = self.bell.wait(all).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn wrote(&self, lane: usize) {
        self.open()[lane].alive -= 1;
        self.bell.notify_all();
    }
}

struct Place<'a>(&'a Row, usize);
impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.open()[self.1] = Lane::default();
        self.0.bell.notify_all();
    }
}

struct Back<'a> {
    row: &'a Row,
    lane: usize,
    at: usize,
    image: Option<Vec<u8>>,
}
impl Drop for Back<'_> {
    fn drop(&mut self) {
        let image = self.image.take();
        self.row.open()[self.lane].done.insert(self.at, image);
        self.row.bell.notify_all();
    }
}
pub static HOLD: AtomicBool = AtomicBool::new(false);

pub fn worlds(film: &Film) -> impl Iterator<Item = &crate::world::Lend> {
    film.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| match &n.kind {
        Kind::Clip(c) => c.spots.as_ref().map(|s| &*s.world),
        _ => None,
    })
}

pub fn suit(film: &Film) {
    chip::suit(worlds(film).any(|w| w.glass || w.live));
}

const LONG: f64 = 60.0 * 1920.0 * 1080.0;

pub fn measure(film: &Film) {
    let everyday: Vec<_> = film.scenes.iter().flat_map(|s| s.nodes.iter().map(move |n| (s.dur, n))).filter_map(|(dur, n)| if let Kind::Clip(c) = &n.kind { c.spots.as_ref().map(|x| (dur, x)) } else { None }).filter(|x| x.1.world.everyday).collect();
    let size = everyday.iter().map(|x| x.0).sum::<f64>() * film.fps as f64 * film.w as f64 * film.h as f64;
    let own = !everyday.is_empty() && std::env::var("PF_FIX").map_or(size >= LONG, |v| v == "1");
    everyday.iter().for_each(|x| x.1.world.own.store(own, Ordering::Relaxed));
    if own && !glass(film) {
        chip::prepare();
    }
}

pub fn glass(film: &Film) -> bool {
    worlds(film).any(|w| !chip::draws(w.glass, w.live))
}

fn fit(px: usize, solid: bool, light: bool, all: usize, used: usize, limit: usize) -> Plan {
    let cores = room::cores(if light { (all / 3).clamp(2, 4) } else { all.saturating_sub(1).max(2) });
    let mut lanes = std::env::var("PF_LANES").ok().and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(if light { 1 } else { (all / 3).clamp(1, 2) });
    let (store, shelf) = ((limit / 8).clamp(16 * MB, 144 * MB), (limit / 16).clamp(8 * MB, if solid { 16 * MB } else { 64 * MB }));
    let flat = px * 30 + 6 * MB;
    let guess = if solid { flat + 100 * MB } else { flat };
    let lane = 60 * MB + px * (30 + BATCH * 3 / 2);
    let rest = used + 45 * MB + shelf;
    let left = |lanes: usize| limit.saturating_sub(rest + store + lanes * lane);
    while lanes > 1 && left(lanes) < guess.max(2 * flat) {
        lanes -= 1;
    }
    let room = left(lanes);
    Plan { cores: cores.min(room / flat).max(1), lanes, room, guess, store, shelf, reuse: (limit / 16).clamp(4 * MB, 48 * MB), rest: rest + lanes * lane, limit }
}

fn amount(bytes: usize) -> String {
    if bytes >= 1000 * MB { format!("{:.1} GB", bytes as f64 / 1024.0 / MB as f64) } else { format!("{} MB", bytes / MB) }
}

pub fn using(film: &Film, plan: &[(Vec<(u64, usize)>, PathBuf)], cache: &Path) -> crate::using::Using {
    let total = (film.dur * film.fps as f64).round();
    let clips = film.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| if let Kind::Clip(c) = &n.kind { Some(c) } else { None });
    let clips = clips.flat_map(|c| c.cuts.iter().map(|x| x.dir.clone()).chain([c.dir.clone()]));
    let all = plan.iter().flat_map(|p| [p.1.clone(), crate::proof::beside(&p.1)]).chain([crate::sound::place(&film.cues, film.loud, total / film.fps as f64, film.back > 0.0, cache)]).chain(clips);
    let names: HashSet<String> = all.filter_map(|p| Some(p.file_name()?.to_string_lossy().to_string())).collect();
    let mark = crate::using::mark(cache, names.iter().cloned());
    crate::tidy::note(cache, &names);
    mark
}

pub fn disk() -> u64 {
    std::env::var("PF_DISK").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(1000).saturating_mul(MB as u64)
}

pub fn there(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.len() > 0)
}

pub type Seconds = (Vec<(usize, usize)>, Vec<(Vec<(u64, usize)>, std::path::PathBuf)>, bool);

pub fn coder(kind: &str) -> Result<(Option<std::path::PathBuf>, &str), String> {
    let asked = std::env::var("PF_ENCODER").is_ok_and(|v| v == "openh264");
    let own = kind == "mp4" && (asked || Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err());
    let own = match (own, crate::h264::ready()) {
        (false, _) => None,
        (true, Some(lib)) => Some(lib),
        (true, None) if asked => return Err("the OpenH264 encoder is not installed or is switched off. `postyframes codec` shows its state and `postyframes codec get` downloads it".into()),
        (true, None) if crate::h264::status().contains("switched off") => return Err("ffmpeg was not found and the OpenH264 encoder is switched off. `postyframes codec on` switches it on".into()),
        (true, None) => return Err("ffmpeg was not found. Install it, or run `postyframes codec get` once: it downloads Cisco's OpenH264 encoder (about 0.5 MB) and `render` then writes a silent .mp4 without ffmpeg".into()),
    };
    let saved = if own.is_some() { "264" } else { kind };
    Ok((own, saved))
}

pub fn plan(film: &Film, cache: &Path, set: &Set, saved: &str) -> Seconds {
    let fps = film.fps as usize;
    let total = (film.dur * film.fps as f64).round() as usize;
    let open = film.widest() / film.fps as f64;
    let pieces: Vec<(usize, usize)> = (0..total).step_by(fps).map(|a| (a, (a + fps).min(total))).collect();
    let solid = film.scenes.iter().flat_map(|s| &s.nodes).any(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some()));
    let keys: Vec<Vec<(u64, usize)>> = pieces
        .par_iter()
        .map(|&(a, b)| {
            (a..b)
                .map(|f| {
                    let t = film.turned(f as f64 / fps as f64);
                    let x = shot(film, t);
                    let y = crate::draw::closing(film, t, open);
                    let n = if set.blur { samples(&x, &y) } else { 1 };
                    (if n > 1 { fingerprint(&x.ops) ^ fingerprint(&y.ops).rotate_left(17) } else { fingerprint(&x.ops) }, n)
                })
                .collect()
        })
        .collect();
    let names = |chip: bool| -> Vec<PathBuf> {
        keys.iter()
            .map(|frames| {
                let mut h = DefaultHasher::new();
                (crate::memo::seal(), film.w, film.h, film.fps, set.blur, set.draft, film.grain.to_bits(), LOOK, saved, THREADS).hash(&mut h);
                if solid && std::env::var("PF_DRAW").is_ok_and(|v| v == "plain") {
                    "plain".hash(&mut h);
                }
                if chip {
                    chip::tag().hash(&mut h);
                }
                frames.iter().for_each(|x| x.hash(&mut h));
                cache.join(format!("{:016x}.{saved}", h.finish()))
            })
            .collect()
    };
    let (ours, other) = (names(false), if solid { names(true) } else { vec![] });
    let some = |p: &[PathBuf]| p.iter().any(|p| there(p));
    let shared = set.plain || set.only.is_some();
    let able = solid && !shared && !glass(film) && !(set.light && !chip::asked()) && !(room::asked().is_some_and(|m| m < 600 * MB) && !chip::asked()) && chip::able();
    let able = able && (chip::asked() || some(&other) || some(&ours) || !chip::unsure() || chip_wins()) && chip::able();
    let chip = solid && !shared
        && if set.part.is_some() || chip::asked() {
            able && chip::asked()
        } else {
            crate::guard::fell().is_none() && other.iter().all(|p| there(p)) || able && (some(&other) || !some(&ours))
        };
    let plan = keys.into_iter().zip(if chip { other } else { ours }).collect();
    (pieces, plan, chip)
}

pub fn render(film: &Film, out: &Path, cache: &Path, set: &Set) -> Result<Done, String> {
    again(film, out, cache, set, 3, &mut BTreeMap::new())
}

fn again(film: &Film, out: &Path, cache: &Path, set: &Set, left: usize, twice: &mut BTreeMap<usize, &'static str>) -> Result<Done, String> {
    fs::create_dir_all(cache).map_err(|e| format!("can't use {}: {e}. The finished seconds are kept beside the film: copy the film's folder to a place you can write to and render there", cache.display()))?;
    let title = out.display().to_string();
    crate::beat::now(format!("finding what has to be drawn for {title}"));
    let kind = out.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    let gif = kind == "gif";
    let kind = match kind.as_str() {
        "mp4" | "webm" | "mov" => kind.as_str(),
        "gif" => "mp4",
        _ => return Err(format!("{} must end in .mp4, .gif, or in .webm or .mov for a see-through video", out.display())),
    };
    crate::film::free(out)?;
    if film.clear && gif {
        return Err("this film has a see-through background, and .gif here can't hold that. Use -o film.webm for the web, or -o film.mov for video editors".into());
    }
    if film.clear && kind == "mp4" {
        return Err("this film has a see-through background, and .mp4 can't hold that. Use -o film.webm for the web, or -o film.mov for video editors".into());
    }
    if gif && Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_err() {
        return Err("ffmpeg was not found. Making a .gif needs ffmpeg".into());
    }
    let (own, saved) = coder(kind)?;
    if set.small && out.extension().is_none_or(|e| !e.eq_ignore_ascii_case("mp4")) {
        return Err("--small is for an .mp4: name the video like -o film.mp4".into());
    }
    if set.small && own.is_some() {
        return Err("--small needs ffmpeg. Install it, or leave --small out".into());
    }
    let fps = film.fps as usize;
    let total = (film.dur * film.fps as f64).round() as usize;
    let open = film.widest() / film.fps as f64;
    let (pieces, plan, chip) = plan(film, cache, set, saved);
    let _using = using(film, &plan, cache);
    let solid = film.scenes.iter().flat_map(|s| &s.nodes).any(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some()));
    if solid {
        chip::choose(chip);
        measure(film);
    }
    let able = chip && chip::able();
    let (made, drawn) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let spent: [AtomicU64; 6] = Default::default();
    let farthest: std::sync::Mutex<[f32; 3]> = Default::default();
    let form = crate::proof::Form::kept(saved);
    let sides = (film.w as usize, film.h as usize);
    let add = |k: usize, since: Instant| {
        spent[k].fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
    };
    let times = || {
        let [frames, colours, encoder, end, notes, back] = [0, 1, 2, 3, 4, 5].map(|k| spent[k].load(Ordering::Relaxed) as f64 / 1e6);
        let [ready, chip, read] = chip::spent();
        let [held, lists] = chip::stored().map(|b| b as f64 / 1048576.0);
        format!("{frames:.2} s making frames (added over all threads; of it {ready:.2} handing over to the chip, {chip:.2} waiting for the chip, {read:.2} reading back), {colours:.2} s changing colours, {encoder:.2} s waiting for the encoder to take frames, {end:.2} s for it to finish; memory held on the chip {held:.0} MB, {lists:.0} of it for see-through things; the chip was started {} times; notes for the test {notes:.2} s, reading the finished seconds {back:.2} s, farthest field {:.2?} of 255", chip::starts(), farthest.lock().map_or([0.0; 3], |f| *f))
    };
    let spare: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(vec![]);
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let free = room::free();
    let limit = room::asked().unwrap_or(free.unwrap_or((4096 * MB as u64).min(usize::MAX as u64) as usize) / 10 * 7);
    let limit = if set.light { limit.min(300 * MB) } else { limit };
    let px = film.w as usize * film.h as usize;
    let chips = if able { chip::room(px, worlds(film).map(|w| w.aa).max().unwrap_or(2), worlds(film).map(|w| w.size).max().unwrap_or(0), limit / 4) } else { 0 };
    let plan_room = fit(px, solid, set.light, all, room::used().saturating_sub(room::stored()) + chips, limit);
    let Plan { cores, lanes, .. } = plan_room;
    let least = plan_room.rest + px * 30;
    let whole = room::asked().or(free).unwrap_or(usize::MAX);
    if least > whole {
        return Err(format!("this film needs about {} of memory and {}. Close other programs, make the film smaller (--size 720x1280), or set PF_MEMORY to the megabytes it may use", amount(least), match room::asked() { Some(m) => format!("PF_MEMORY allows {}", amount(m)), None => format!("only {} is free", amount(whole)) }));
    }
    room::shrink(plan_room.store, plan_room.shelf);
    crate::reuse::shrink(plan_room.reuse);
    crate::clip::RECALL.store((cores * 3 + 2).min(24), Ordering::Relaxed);
    crate::clip::EACH.store(cores + 2, Ordering::Relaxed);
    let wanted = fit(px, solid, set.light, all, 0, usize::MAX / 2).cores;
    if cores < wanted && !set.light {
        eprintln!("Memory: {} may be used, so {cores} of {wanted} frames are drawn at a time", amount(limit));
    }
    chip::turns(if able { chip::at_once(cores, room::whole()) } else { usize::MAX });
    let gate = Gate::new(plan_room.room, plan_room.guess);
    let heavy = AtomicBool::new(false);
    let mut first: HashMap<&Path, usize> = HashMap::new();
    plan.iter().enumerate().for_each(|(i, p)| {
        first.entry(&p.1).or_insert(i);
    });
    let ready = plan.iter().filter(|p| there(&p.1)).count();
    let far = pieces.len() >= 60;
    if far && ready > 0 && ready < pieces.len() {
        eprintln!("{ready} of {} seconds are already drawn. Going on with the rest", pieces.len());
    }
    let mine = |i: usize| set.only.as_ref().is_none_or(|o| o.contains(&i)) && set.part.is_none_or(|(k, n)| i % n == k - 1);
    let frames = |ready: bool| plan.iter().enumerate().filter(|(i, p)| mine(*i) && !(ready && !there(&p.1) && first.get(p.1.as_path()) == Some(i))).map(|(_, p)| p.0.len()).sum();
    room::relieve();
    crate::beat::count(format!("drawing {title}"), frames(true), frames(false));
    let told = AtomicUsize::new(0);
    let row = Row::new(lanes.min(pieces.len()).max(1));
    let hands = rayon::ThreadPoolBuilder::new().num_threads(cores).build().map_err(|e| e.to_string())?;
    let size = format!("{}x{}", film.w, film.h);
    let rate = fps.to_string();
    let quality: &[&str] = if set.draft { &["-preset", "ultrafast", "-crf", "20"] } else { &["-preset", "veryfast", "-crf", "16"] };
    let (input, coding): (&str, Vec<&str>) = match kind {
        "webm" => ("rgba", vec!["-vf", "scale=out_color_matrix=bt709:out_range=tv,setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-auto-alt-ref", "0", "-b:v", "0", "-crf", if set.draft { "34" } else { "20" }, "-deadline", "good", "-cpu-used", if set.draft { "8" } else { "4" }]),
        "mov" => ("rgba", vec!["-vf", "scale=out_color_matrix=bt709:out_range=tv,setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-vendor", "apl0"]),
        _ => ("yuv420p", [&["-vf", "setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "libx264"], quality, &["-x264-params", "rc-lookahead=3:sync-lookahead=0:sliced-threads=1:chroma-qp-offset=-4", "-video_track_timescale", "90000"]].concat()),
    };
    let size_of_look = sheet(film).1;
    let start = |i: usize, k: usize| plan[i].0[..k].iter().rposition(|x| *x != plan[i].0[k]).map_or(0, |j| j + 1);
    let spots: Vec<(usize, usize)> = if set.part.is_some() || set.only.is_some() || total == 0 {
        vec![]
    } else {
        moments(film).into_iter().map(|t| ((t * fps as f64).round() as usize).min(total - 1)).map(|f| (f / fps, f % fps)).collect()
    };
    let source = |i: usize, k: usize| (first.get(plan[i].1.as_path()).copied().unwrap_or(i), start(i, k));
    let wanted: HashSet<(usize, usize)> = spots.iter().map(|&(i, k)| source(i, k)).collect();
    let caught: std::sync::Mutex<HashMap<(usize, usize), RgbaImage>> = std::sync::Mutex::new(HashMap::new());
    let next = AtomicUsize::new(0);
    let failed: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    let wrong = std::sync::Mutex::new(std::mem::take(twice));
    let one = |lane: usize, i: usize| -> Result<bool, String> {
        {
            {
                let ((a, _), (frames, path)) = (pieces[i], &plan[i]);
                if there(path) || first.get(path.as_path()) != Some(&i) || set.part.is_some_and(|(k, n)| i % n != k - 1) {
                    return Ok(true);
                }
                let part = path.with_extension(format!("{}-{i}.part.{saved}", std::process::id()));
                crate::guard::file(&part);
                let name = part.to_string_lossy().to_string();
                let mut cisco = match &own {
                    Some(lib) => Some(crate::h264::Part::new(lib, film.w as usize, film.h as usize, film.fps as f32, set.draft)?),
                    None => None,
                };
                let mut enc = match cisco {
                    Some(_) => None,
                    None => Some(
                        ffmpeg(&["-filter_threads", "1", "-f", "rawvideo", "-pix_fmt", input, "-s", &size, "-r", &rate, "-i", "-"])
                            .args(&coding)
                            .args(["-threads", THREADS, "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", &name])
                            .stdin(Stdio::piped())
                            .spawn()
                            .map_err(|_| "ffmpeg was not found. Install it to make video files".to_string())?,
                    ),
                };
                let mut pipe = match &mut enc {
                    Some(e) => Some(e.stdin.take().ok_or("ffmpeg did not start")?),
                    None => None,
                };
                let given = if input == "rgba" { crate::proof::Form::Rgba } else { crate::proof::Form::Yuv420 };
                let notes: std::sync::Mutex<BTreeMap<usize, crate::proof::Note>> = Default::default();
                let jobs: Vec<(usize, usize)> = frames.iter().enumerate().filter(|(k, key)| *k == 0 || frames[k - 1] != **key).map(|(k, key)| (k, key.1)).collect();
                let picture = |k: usize, n: usize| -> Vec<u8> {
                    let t = (a + k) as f64 / fps as f64;
                    let scene = film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0);
                    let _pass = gate.enter(scene);
                    CANVAS.with_borrow_mut(|c| {
                        let c = c.get_or_insert_with(|| Canvas::new(film));
                        let mut rgba = std::mem::take(&mut c.hold);
                        let begun = Instant::now();
                        let (seen, peak) = room::peak(|| c.picture(film, t, n, open, &mut rgba));
                        add(0, begun);
                        gate.learn(scene, peak + px * 8);
                        if peak > plan_room.room + plan_room.limit / 8 && !heavy.swap(true, Ordering::Relaxed) {
                            eprintln!("warning: one frame of scene \"{}\" needs about {} of memory, more than the {} this render may use. It is drawn alone. Fewer or smaller things in that <world> need less", film.scenes[scene].id, amount(plan_room.rest + peak), amount(limit));
                        }
                        if wanted.contains(&(i, k))
                            && let Some(x) = small(seen.to_vec(), film, size_of_look)
                            && let Ok(mut all) = caught.lock()
                        {
                            all.insert((i, k), x);
                        }
                        let begun = Instant::now();
                        let mut image = spare.lock().map_or(vec![], |mut s| s.pop().unwrap_or_default());
                        if input == "rgba" {
                            image.clear();
                            image.extend_from_slice(seen);
                            crate::even::even(&mut image, film.w as usize);
                            unmix(&mut image);
                        } else {
                            yuv_into(seen, film.w as usize, film.h as usize, &mut image);
                        }
                        add(1, begun);
                        if own.is_none() {
                            let begun = Instant::now();
                            let note = crate::proof::note(&image, given, sides.0, sides.1);
                            add(4, begun);
                            if let Ok(mut all) = notes.lock() {
                                all.insert(k, note);
                            }
                        }
                        c.hold = rgba;
                        image
                    })
                };
                let (stop, _place) = (AtomicBool::new(false), Place(&row, lane));
                hands.in_place_scope(|s| {
                    let mut write = || -> Result<(), String> {
                        let (mut started, mut written) = (0, 0);
                        while written < jobs.len() {
                            let image = match row.next(lane, written, started < jobs.len()) {
                                Turn::Start => {
                                    let (at, (k, n), row, stop, picture) = (started, jobs[started], &row, &stop, &picture);
                                    s.spawn(move |_| {
                                        let mut back = Back { row, lane, at, image: None };
                                        if !stop.load(Ordering::Relaxed) {
                                            back.image = Some(picture(k, n));
                                        }
                                    });
                                    started += 1;
                                    continue;
                                }
                                Turn::Write(image) => image.ok_or("a frame could not be drawn")?,
                            };
                            let begun = Instant::now();
                            let k = jobs[written].0;
                            let same = frames[k..].iter().take_while(|x| **x == frames[k]).count();
                            for _ in 0..same {
                                if let Some(c) = &mut cisco {
                                    c.frame(&image)?;
                                }
                                if let Some(pipe) = &mut pipe {
                                    image.chunks(32768).try_for_each(|part| pipe.write_all(part)).map_err(|_| "ffmpeg stopped early. Is the disk full, or did the machine run out of memory? The finished seconds are kept: run the same command again and it goes on from there".to_string())?;
                                }
                            }
                            drawn.fetch_add(1, Ordering::Relaxed);
                            crate::beat::more(same);
                            add(2, begun);
                            if let Ok(mut s) = spare.lock() {
                                s.push(image);
                            }
                            written += 1;
                            row.wrote(lane);
                        }
                        Ok(())
                    };
                    let end = write();
                    stop.store(end.is_err(), Ordering::Relaxed);
                    end
                })?;
                drop(pipe);
                if let Some(c) = cisco {
                    c.finish(&part)?;
                }
                if let Some(mut e) = enc
                    && !e.wait().map_err(|e| e.to_string())?.success()
                {
                    return Err(format!("ffmpeg could not write the video. Is the disk full, or did the machine run out of memory? {} was free at the start. The finished seconds are kept: run the same command again and it goes on from there", free.map_or("An unknown amount".into(), amount)));
                }
                if let Some(why) = crate::clip::changed() {
                    let _ = fs::remove_file(&part);
                    return Err(why);
                }
                if able && !chip::able() {
                    let _ = fs::remove_file(&part);
                    return Err(String::new());
                }
                if own.is_none() {
                    let begun = Instant::now();
                    let notes = notes.into_inner().unwrap_or_default();
                    let each: Vec<&crate::proof::Note> = (0..frames.len()).filter_map(|k| notes.range(..=k).next_back().map(|x| x.1)).collect();
                    let read = crate::proof::read(&part, form, sides, &each)?;
                    add(5, begun);
                    if let Ok(mut f) = farthest.lock() {
                        *f = std::array::from_fn(|k| f[k].max(read.far[k]));
                    }
                    if read.wrong.is_some() || read.count != frames.len() || read.packets.len() != frames.len() {
                        let _ = fs::remove_file(&part);
                        return Ok(false);
                    }
                    crate::proof::keep(path, &crate::proof::Sums { compared: true, packets: read.packets })?;
                }
                fs::rename(&part, path).map_err(|e| e.to_string())?;
                made.fetch_add(1, Ordering::Relaxed);
                let done = told.fetch_add(1, Ordering::Relaxed) + 1;
                let (todo, tenth) = (pieces.len() - ready, (pieces.len() - ready).div_ceil(10));
                if far && set.part.is_none() && done % tenth == 0 && done < todo {
                    eprintln!("{} of {} seconds drawn", ready + done, pieces.len());
                }
                Ok(true)
            }
        }
    };
    std::thread::scope(|s| {
        for lane in 0..lanes.min(pieces.len()).max(1) {
            let (one, next, pieces, failed, wrong) = (&one, &next, &pieces, &failed, &wrong);
            s.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= pieces.len() || failed.lock().is_ok_and(|f| f.is_some()) {
                    break;
                }
                if set.only.as_ref().is_some_and(|o| !o.contains(&i)) {
                    continue;
                }
                let mut good = one(lane, i);
                if let Ok(false) = good {
                    if let Ok(mut all) = wrong.lock() {
                        all.insert(i, "came out of the encoder wrong");
                    }
                    good = one(lane, i);
                }
                let why = match good {
                    Ok(true) => continue,
                    Ok(false) => format!("FAULT at {i}.0 s: this second of {title} came out of the encoder twice with other pictures than the film draws, so no video was written. The seconds before it are kept. Is another ffmpeg installed, or is the memory of this machine faulty?", title = out.display()),
                    Err(e) => e,
                };
                if let Ok(mut f) = failed.lock() {
                    f.get_or_insert(why);
                }
            });
        }
    });
    *twice = wrong.into_inner().unwrap_or_default();
    if able && !chip::able() {
        CANVAS.take();
        drop(hands);
        return again(film, out, cache, set, left, twice);
    }
    if let Some(e) = failed.into_inner().ok().flatten() {
        return Err(e);
    }
    if set.part.is_some() || set.only.is_some() {
        return Ok(Done { pieces: pieces.len(), made: made.into_inner(), frames: total, drawn: drawn.into_inner(), chip: solid.then_some(chip), times: times(), tested: String::new(), looks: vec![] });
    }
    crate::beat::now(format!("putting {title} together"));
    CANVAS.take();
    drop(hands);
    room::shrink(0, 8 * MB);
    crate::reuse::shrink(0);
    let caught = caught.into_inner().unwrap_or_default();
    let looks = spots.iter().map(|&(i, k)| ((i * fps + k) as f64 / fps as f64, caught.get(&source(i, k)).map_or_else(|| Look::Kept(plan[i].1.clone(), k), |x| Look::Drawn(x.clone())))).collect();
    let mut done = Done { pieces: pieces.len(), made: made.into_inner(), frames: total, drawn: drawn.into_inner(), chip: solid.then_some(chip), times: times(), tested: String::new(), looks };
    let ending = if gif { "gif".into() } else { out.extension().map_or("mp4".into(), |e| e.to_string_lossy().to_string()) };
    let fresh = out.with_file_name(format!(".{}-{}.{ending}", out.file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string()), std::process::id()));
    let mp4 = gif.then(|| cache.join(format!("gif-{}.mp4", std::process::id())));
    [Some(&fresh), mp4.as_ref()].into_iter().flatten().for_each(|p| crate::guard::file(p));
    let failed = |e: String| {
        let _ = fs::remove_file(&fresh);
        if let Some(m) = &mp4 {
            let _ = fs::remove_file(m);
        }
        format!("could not write {}: {e}", out.display())
    };
    let mut used: HashSet<PathBuf> = plan.iter().flat_map(|p| [p.1.clone(), crate::proof::beside(&p.1)]).collect();
    let end = |used: &HashSet<PathBuf>| -> Result<(), String> {
        fs::rename(&fresh, out).map_err(|e| failed(e.to_string()))?;
        let now = SystemTime::now();
        used.iter().for_each(|p| {
            let _ = fs::File::options().append(true).open(p).and_then(|f| f.set_modified(now));
        });
        if !HOLD.load(Ordering::Relaxed) {
            crate::tidy::limit(cache, used, disk(), crate::tidy::CALM);
        }
        Ok(())
    };
    let finish_gif = |src: &Path| -> Result<(), String> {
        let ok = ffmpeg(&["-y", "-i"]).arg(src).args(["-vf", "fps=15,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse", "-loop", "0"]).arg(&fresh).status().map_err(|e| e.to_string())?.success();
        let _ = fs::remove_file(src);
        if !ok {
            return Err(failed("could not make the .gif with ffmpeg".into()));
        }
        Ok(())
    };
    let lost = |sound: Option<&PathBuf>| left > 0 && plan.iter().map(|p| &p.1).chain(sound).any(|p| !there(p));
    if own.is_some() {
        if lost(None) {
            return again(film, out, cache, set, left - 1, twice);
        }
        let target = mp4.as_deref().unwrap_or(&fresh);
        let mut file = std::io::BufWriter::new(fs::File::create(target).map_err(|e| failed(e.to_string()))?);
        crate::h264::mp4(plan.len(), &|i| fs::read(&plan[i].1).map_err(|e| e.to_string()), (film.w as u32, film.h as u32, film.fps), &mut file).map_err(&failed)?;
        drop(file);
        if let Some(m) = &mp4 {
            finish_gif(m)?;
        }
        end(&used)?;
        if !film.cues.is_empty() && !gif {
            eprintln!("warning: the film's sound was left out. Mixing sound needs ffmpeg; the picture was written with Cisco's OpenH264 encoder");
        }
        done.tested = "Not tested: a video of the OpenH264 encoder can't be compared with the film yet. Look at it before you hand it over".into();
        return Ok(done);
    }
    let list = cache.join(format!("list-{}.txt", std::process::id()));
    crate::guard::file(&list);
    let names: String = plan.iter().filter_map(|p| p.1.file_name()).map(|n| format!("file '{}'\n", n.to_string_lossy())).collect();
    fs::write(&list, names).map_err(|e| e.to_string())?;
    let sound = if gif || film.cues.is_empty() { None } else { Some(crate::sound::track(&film.cues, film.loud, total as f64 / film.fps as f64, film.back > 0.0, cache)?) };
    used.extend(sound.clone());
    let (list_name, sound_name) = (list.to_string_lossy().to_string(), sound.as_ref().map(|s| s.to_string_lossy().to_string()));
    crate::beat::now(if set.small { format!("putting {title} together in a small file") } else { format!("putting {title} together") });
    let mut join = vec!["-f", "concat", "-safe", "0", "-i", &list_name];
    if let Some(s) = &sound_name {
        join.extend(["-i", s, "-map", "0:v", "-map", "1:a"]);
    }
    let target = mp4.as_deref().unwrap_or(&fresh);
    let video: &[&str] = if set.small { &["-c:v", "libx264", "-preset", "slow", "-crf", "24", "-pix_fmt", "yuv420p", "-video_track_timescale", "90000"] } else { &["-c:v", "copy"] };
    let mut ok = false;
    let mut down = 0.0;
    for _ in 0..4 {
        let lower = format!("volume={down:.2}dB");
        let mut run = ffmpeg(&join);
        run.args(video).args(["-c:a", if kind == "webm" { "libopus" } else { "copy" }]).args(if kind == "webm" { &["-b:a", "160k"][..] } else { &["-movflags", "+faststart"][..] });
        if down < 0.0 {
            run.args(["-af", &lower]);
        }
        ok = run.arg(target).status().map_err(|e| e.to_string())?.success();
        let peak = if ok && kind == "webm" && sound_name.is_some() { crate::sound::written(target)?.1 } else { f64::NEG_INFINITY };
        if peak <= crate::sound::TOP - 0.1 {
            break;
        }
        down -= peak - crate::sound::TOP + 0.3;
    }
    let _ = fs::remove_file(&list);
    if lost(sound.as_ref()) {
        let _ = fs::remove_file(target);
        return again(film, out, cache, set, left - 1, twice);
    }
    crate::beat::now(format!("testing {title} against the film"));
    let drawn_once: Vec<usize> = (0..plan.len()).filter(|i| first.get(plan[*i].1.as_path()) == Some(i)).collect();
    let unread: Vec<usize> = drawn_once
        .par_iter()
        .copied()
        .filter(|i| crate::proof::known(&plan[*i].1).is_none())
        .filter(|i| match crate::proof::read(&plan[*i].1, form, sides, &[]) {
            Ok(r) => r.count != plan[*i].0.len() || r.packets.len() != r.count || crate::proof::keep(&plan[*i].1, &crate::proof::Sums { compared: false, packets: r.packets }).is_err(),
            Err(_) => true,
        })
        .collect();
    let known: Vec<Option<crate::proof::Sums>> = plan.iter().map(|p| crate::proof::known(&p.1)).collect();
    let copied = !set.small;
    let same_sound = kind != "webm";
    let found = if !unread.is_empty() || !ok {
        Err(None)
    } else {
        let packets = copied.then(|| known.iter().flatten().flat_map(|s| s.packets.iter().cloned()).collect());
        crate::proof::whole(target, &crate::proof::Film { form, size: sides, fps, frames: total, packets, sound: sound.as_deref(), same_sound }).map_err(Some)
    };
    if let Err(fault) = found {
        let harmed: Vec<usize> = drawn_once.par_iter().copied().filter(|i| unread.contains(i) || crate::proof::harmed(&plan[*i].1, form)).collect();
        if left > 0 && !harmed.is_empty() {
            let _ = fs::remove_file(target);
            for i in harmed {
                let _ = fs::remove_file(&plan[i].1);
                crate::proof::forget(&plan[i].1);
                twice.insert(i, "was damaged on the disk");
            }
            return again(film, out, cache, set, left - 1, twice);
        }
        let Some(fault) = fault else { return Err(failed("is the disk full?".into())) };
        let place = fault.at.map_or(String::new(), |t| format!(" at {t:.1} s"));
        if let Some(m) = &mp4 {
            let _ = fs::remove_file(m);
        } else {
            end(&used)?;
        }
        return Err(format!("FAULT{place} in {title}: {}. The finished seconds are kept: run the same command again, and if it says the same, tell us", fault.what));
    }
    let foreign = drawn_once.iter().filter(|i| known[**i].as_ref().is_some_and(|s| !s.compared)).count();
    let mut tested = match (copied, sound.is_some()) {
        (true, true) => format!("Tested: the {total} pictures are the ones the film drew, and its sound is there"),
        (true, false) => format!("Tested: the {total} pictures are the ones the film drew"),
        (false, _) => "Tested: size, length and number of pictures. Not tested: how the pictures look after --small packed them again".into(),
    };
    if sound.is_some() && !same_sound {
        tested += ". Of the sound only its length was tested";
    }
    if gif {
        tested += ". The .gif made from them is not tested";
    }
    if foreign > 0 {
        tested += &format!(". Not compared with the film: {foreign} second{} drawn by another machine, only that {} can be read", if foreign == 1 { "" } else { "s" }, if foreign == 1 { "it" } else { "they" });
    }
    for (i, why) in twice.iter() {
        tested += &format!(". The second at {i}.0 s {why} and was drawn again");
    }
    done.tested = tested;
    if let Some(m) = &mp4 {
        finish_gif(m)?;
    }
    end(&used)?;
    Ok(done)
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours_match_the_video_standard() {
        for (rgb, want) in [([255, 255, 255], [235, 128, 128]), ([0, 0, 0], [16, 128, 128]), ([255, 0, 0], [63, 102, 240]), ([0, 0, 255], [32, 240, 118])] {
            let px: Vec<u8> = (0..4).flat_map(|_| [rgb[0], rgb[1], rgb[2], 255]).collect();
            let y = super::yuv(&px, 2, 2);
            assert!([y[0], y[4], y[5]].iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1), "{rgb:?} {y:?}");
        }
    }

    #[test]
    fn every_colour_goes_into_the_video_as_the_plain_formula_says() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        };
        let mut sloped = 0;
        for (w, h) in [(320usize, 180usize), (66, 50), (180, 320), (32, 32), (130, 90), (320, 180)].into_iter().cycle().take(18) {
            let (turned, long, base) = (dice(2) == 0, 6 + dice(20), dice(60) as u8);
            let px: Vec<u8> = (0..w * h).flat_map(|i| {
                let (x, y) = ((i % w) as u64, (i / w) as u64);
                let k = if turned { y } else { x };
                let noise = if (x / 24 + y / 24) % 3 == 0 { dice(3) as u8 } else { 0 };
                [base + (k / long % 40) as u8, base + noise, base.saturating_sub((k / (long + 3) % 20) as u8), 255]
            }).collect();
            let plain = crate::even::slopes(&px, w, |off| {
                let at = |x: usize, y: usize| off.row(y).map_or([0i32; 4], |r| [0, 1, 2, 3].map(|c| r[x * 4 + c] as i32));
                let rgb = |x: usize, y: usize| [0, 1, 2].map(|c| px[(y * w + x) * 4 + c] as i32);
                let step = |x: usize, y: usize| crate::even::STEPS[y & 1][x & 1];
                sloped += (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| at(*x, *y) != [0; 4]).count();
                let mut out: Vec<u8> = (0..w * h).map(|i| {
                    let (x, y) = (i % w, i / w);
                    let ([r, g, b], d) = (rgb(x, y), at(x, y));
                    let more = if d == [0; 4] { 32768 } else { ((11966 * d[0] + 40254 * d[1] + 4064 * d[2]) >> 8) + step(x, y) * 256 };
                    ((11966 * r + 40254 * g + 4064 * b + (16 << 16) + more) >> 16) as u8
                }).collect();
                for [i, j, k] in [[-6596, -22189, 28785], [28785, -26145, -2640]] {
                    out.extend((0..w * h / 4).map(|n| {
                        let (x, y) = (n % (w / 2), n / (w / 2));
                        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| (x * 2 + a, y * 2 + b));
                        let sum = |c: usize| four.iter().map(|(x, y)| rgb(*x, *y)[c]).sum::<i32>();
                        let off = |c: usize| four.iter().map(|(x, y)| at(*x, *y)[c]).sum::<i32>();
                        let half = if four.iter().all(|(x, y)| at(*x, *y) == [0; 4]) { 128 } else { step(x, y) };
                        ((i * sum(0) + j * sum(1) + k * sum(2) + (128 << 18) + ((i * off(0) + j * off(1) + k * off(2) + (half << 18)) >> 8)) >> 18) as u8
                    }));
                }
                out
            });
            assert!(super::yuv(&px, w, h) == plain, "{w}x{h}");
        }
        assert!(sloped > 10_000, "only {sloped} points had a slope");
    }

    #[test]
    fn a_piece_made_with_other_encoder_settings_has_another_name() {
        use super::*;
        let film = crate::film::read("<film width=\"64\" height=\"64\" fps=\"30\"><scene duration=\"1s\"><h1>Hi</h1></scene></film>", Path::new("f.html")).unwrap().0;
        let set = Set { blur: true, draft: false, small: false, light: false, part: None, only: None, plain: false };
        let (_, made, _) = plan(&film, Path::new(""), &set, "mp4");
        let name = |threads: Option<&str>| {
            let mut h = DefaultHasher::new();
            let old = (crate::memo::seal(), film.w, film.h, film.fps, set.blur, set.draft, film.grain.to_bits(), LOOK, "mp4");
            old.hash(&mut h);
            threads.iter().for_each(|t| t.hash(&mut h));
            made[0].0.iter().for_each(|k| k.hash(&mut h));
            PathBuf::from(format!("{:016x}.mp4", h.finish()))
        };
        assert_eq!(made[0].1, name(Some(THREADS)));
        assert!(made[0].1 != name(None) && made[0].1 != name(Some("2")));
    }

    #[test]
    fn pictures_are_written_in_order_and_never_more_than_eight_are_alive() {
        use super::*;
        let (row, alive, most) = (Row::new(2), AtomicUsize::new(0), AtomicUsize::new(0));
        let hands = rayon::ThreadPoolBuilder::new().num_threads(9).build().unwrap();
        std::thread::scope(|s| {
            for lane in 0..2 {
                let (row, alive, most, hands) = (&row, &alive, &most, &hands);
                s.spawn(move || {
                    for piece in 0..4 {
                        let _place = Place(row, lane);
                        hands.in_place_scope(|s| {
                            let (mut started, mut written) = (0, 0);
                            while written < 30 {
                                match row.next(lane, written, started < 30) {
                                    Turn::Start => {
                                        let at = started;
                                        most.fetch_max(alive.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                                        s.spawn(move |_| {
                                            let mut back = Back { row, lane, at, image: None };
                                            std::thread::sleep(std::time::Duration::from_millis(if at == 15 && piece == 1 { 80 } else { (at * 7 % 5) as u64 }));
                                            back.image = Some(vec![at as u8, piece, lane as u8]);
                                        });
                                        started += 1;
                                    }
                                    Turn::Write(image) => {
                                        assert_eq!(image, Some(vec![written as u8, piece, lane as u8]));
                                        written += 1;
                                        alive.fetch_sub(1, Ordering::SeqCst);
                                        row.wrote(lane);
                                    }
                                }
                            }
                        });
                    }
                });
            }
        });
        assert_eq!((alive.into_inner(), most.into_inner()), (0, 8));
    }

    #[test]
    fn a_picture_that_breaks_off_ends_the_film_and_leaves_its_place() {
        use super::*;
        let row = Row::new(1);
        let hands = rayon::ThreadPoolBuilder::new().num_threads(2).build().unwrap();
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _place = Place(&row, 0);
            hands.in_place_scope(|s| {
                let (mut started, mut written) = (0, 0);
                loop {
                    match row.next(0, written, started < 9) {
                        Turn::Start => {
                            let (at, row) = (started, &row);
                            s.spawn(move |_| {
                                let mut back = Back { row, lane: 0, at, image: None };
                                assert!(at != 3, "broken on purpose");
                                back.image = Some(vec![at as u8]);
                            });
                            started += 1;
                        }
                        Turn::Write(Some(_)) => {
                            written += 1;
                            row.wrote(0);
                        }
                        Turn::Write(None) => return assert_eq!(written, 3),
                    }
                }
            })
        }));
        assert!(end.is_err() && row.open()[0].alive == 0 && row.open()[0].done.is_empty());
    }

    #[test]
    fn the_chip_holds_no_more_memory_than_was_set_aside() {
        use super::*;
        let film = crate::film::read(r##"<film width="720" height="720"><scene duration="1s" style="padding: 0px"><world light="day" camera="0 1.6 6" look="0 0.6 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="30 1 30" color="#b98a5a" surface="planks"/><mesh shape="sphere" size="1.2" pos="0 0.6 {t}" color="#cfe8ff" opacity="0.25" shine="0.95"/></world></scene></film>"##, Path::new("held.html")).unwrap().0;
        if !chip::able() {
            return;
        }
        let world = worlds(&film).next().unwrap();
        let most = chip::room(720 * 720, world.aa, world.size, usize::MAX);
        (0..12).into_par_iter().for_each(|i| {
            Canvas::new(&film).average(&film, i as f64 / 12.0, 1, 0.0);
        });
        let held = chip::held();
        assert!(held > 0 && held <= most, "{held} of {most}");
    }
}
