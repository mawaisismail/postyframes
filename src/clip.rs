use crate::{film::hash, ramp::Ramp};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering},
    },
};
use vello_cpu::{Pixmap, color::PremulRgba8};

pub type Steps = dyn Fn() -> Vec<Vec<(f32, [f32; 3], bool)>> + Send + Sync;
pub type Draw = dyn Fn(usize) -> Vec<u8> + Send + Sync;

static LIVE: Mutex<Vec<(u64, Weak<Draw>, u16, u16)>> = Mutex::new(Vec::new());

pub fn live(tag: u64, w: u16, h: u16, draw: &Arc<Draw>) {
    if let Ok(mut l) = LIVE.lock() {
        l.retain(|x| x.1.strong_count() > 0);
        l.push((tag, Arc::downgrade(draw), w, h));
    }
}

static SMALL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub static LOOK: std::sync::RwLock<()> = std::sync::RwLock::new(());

pub struct Small;

impl Small {
    pub fn on() -> Small {
        if SMALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 {
            crate::draw::forget();
        }
        Small
    }
}

impl Drop for Small {
    fn drop(&mut self) {
        if SMALL.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) == 1 {
            crate::draw::forget();
        }
    }
}

pub fn rough() -> bool {
    SMALL.load(std::sync::atomic::Ordering::Relaxed) > 0
}

pub fn small(w: usize, h: usize) -> f64 {
    if rough() { (w.max(h) as f64 / 640.0).max(1.0) } else { 1.0 }
}

fn grown(px: Vec<u8>, (w, h): (usize, usize), k: f64) -> Vec<u8> {
    let (sw, sh) = ((w as f64 / k).round() as usize, (h as f64 / k).round() as usize);
    if (sw, sh) == (w, h) || px.len() != sw * sh * 4 {
        return px;
    }
    let steps = |n: usize, s: usize| -> Vec<(usize, usize, u32)> {
        (0..n).map(|i| {
            let x = ((i as f32 + 0.5) * s as f32 / n as f32 - 0.5).clamp(0.0, s as f32 - 1.0);
            (x as usize, (x as usize + 1).min(s - 1), (x.fract() * 256.0) as u32)
        }).collect()
    };
    let (across, down) = (steps(w, sw), steps(h, sh));
    let mut out = vec![0u8; w * h * 4];
    let mut lines: [(usize, Vec<u32>); 2] = [(usize::MAX, vec![]), (usize::MAX, vec![])];
    let line = |y: usize| -> Vec<u32> { across.iter().flat_map(|(a, b, u)| (0..4).map({ let px = &px; move |c| px[(y * sw + a) * 4 + c] as u32 * (256 - u) + px[(y * sw + b) * 4 + c] as u32 * u })).collect() };
    for (row, (a, b, u)) in out.chunks_exact_mut(w * 4).zip(&down) {
        if lines[0].0 != *a {
            lines[0] = if lines[1].0 == *a { std::mem::take(&mut lines[1]) } else { (*a, line(*a)) };
        }
        if lines[1].0 != *b || lines[1].1.is_empty() {
            lines[1] = (*b, line(*b));
        }
        row.iter_mut().zip(lines[0].1.iter().zip(&lines[1].1)).for_each(|(o, (p, q))| *o = ((p * (256 - u) + q * u + 32768) >> 16) as u8);
    }
    out
}

pub struct Spots {
    pub names: Vec<(String, bool)>,
    pub at: Vec<Vec<[f32; 4]>>,
    pub eye: Vec<[f32; 7]>,
    pub lead: Option<usize>,
    pub effort: Vec<f32>,
    pub stir: f32,
    pub draw: Arc<Draw>,
    pub world: Arc<crate::world::Lend>,
    pub steps: Arc<Steps>,
}

pub struct Clip {
    pub dir: PathBuf,
    pub tag: u64,
    pub frames: usize,
    pub size: (u16, u16),
    pub fps: f64,
    pub start: f64,
    pub speed: Ramp,
    pub repeat: bool,
    pub clear: bool,
    pub spots: Option<Arc<Spots>>,
    pub shot: Option<Arc<Shot>>,
    pub cuts: Vec<Cut>,
}

#[derive(Clone, Debug)]
pub struct Cut {
    pub first: usize,
    pub frames: usize,
    pub dir: PathBuf,
    pub tag: u64,
    pub grown: f64,
}

#[derive(Clone, Default)]
pub struct Shot {
    pub name: String,
    pub file: PathBuf,
    pub long: f64,
    pub rate: Option<f64>,
    pub turned: i64,
    pub uneven: bool,
    pub light: Option<String>,
    pub loud: Option<f64>,
    pub lacks: Option<String>,
    pub skip: f64,
    pub shown: (f64, f64),
    pub volume: Option<f64>,
    pub cut: Option<(Arc<crate::trim::Plan>, Arc<crate::trim::Loud>)>,
}

impl Shot {
    pub fn sounds(&self) -> bool {
        self.loud.is_some_and(|l| l > -50.0)
    }
}

const LARGER: [&str; 14] = ["<camera", "<world", "perspective", "matrix", "zoom", "translatez", "scalez", "scale3d", "rotate3d", "preserve-3d", " join=", " path=", "<physics", "<iframe"];
const CALM: [&str; 11] = ["cut", "fade", "push", "lift", "wipe", "slide", "clock", "blinds", "dissolve", "blur", "split"];

fn inner<'a>(text: &'a str, open: char, close: char) -> Option<&'a str> {
    let mut deep = 0;
    for (i, c) in text.char_indices() {
        if c == open {
            deep += 1;
        } else if c == close {
            deep -= 1;
            if deep == 0 {
                return Some(&text[open.len_utf8()..i]);
            }
        }
    }
    None
}

pub fn grows(film: &str) -> Option<f64> {
    let s = film.to_lowercase();
    if LARGER.iter().any(|w| s.contains(w)) {
        return None;
    }
    let calm = |v: &str| v.split_whitespace().next().is_none_or(|w| CALM.contains(&w)) && !v.contains('#');
    let quoted = |rest: &str| rest.chars().next().filter(|c| ['"', '\''].contains(c)).and_then(|q| rest[1..].split(q).next().map(str::to_string));
    if !s.split("enter=").skip(1).all(|r| quoted(r).is_some_and(|v| calm(&v))) {
        return None;
    }
    for block in s.split("@keyframes").skip(1) {
        let b = inner(&block[block.find('{')?..], '{', '}')?;
        if b.contains("width") || b.contains("height") {
            return None;
        }
    }
    let mut most: f64 = 1.0;
    for (i, _) in s.match_indices("scale") {
        if s[..i].ends_with(|c: char| c.is_alphanumeric()) {
            continue;
        }
        let rest = s[i + 5..].trim_start_matches(['x', 'y']).trim_start();
        let said = match rest.chars().next() {
            Some('(') => inner(rest, '(', ')')?,
            Some(':') => rest[1..].split([';', '"', '\'', '}']).next()?,
            _ => continue,
        };
        for n in said.split([',', ' ']).filter(|n| !n.trim().is_empty()) {
            let n = n.trim();
            let v = n.strip_suffix('%').map_or_else(|| n.parse::<f64>().ok(), |p| p.parse::<f64>().ok().map(|p| p / 100.0))?;
            most = most.max(v.abs());
        }
    }
    Some((most * most * 1.25).max(1.5))
}

pub fn room(frame: (f64, f64), size: Option<(f64, f64)>, grows: Option<f64>) -> (u32, u32) {
    let whole = (frame.0 as u32, frame.1 as u32);
    let Some(((w, h), k)) = size.zip(grows).filter(|((w, h), _)| *w >= 1.0 && *h >= 1.0) else { return whole };
    let need = |v: f64| ((v * k / 64.0).ceil() * 64.0) as u32;
    if need(w) < whole.0 && need(h) < whole.1 { (need(w), need(h)) } else { whole }
}

pub struct Wish {
    pub skip: f64,
    pub start: f64,
    pub length: f64,
    pub speed: Ramp,
    pub repeat: bool,
    pub most: (u32, u32),
    pub fps: u32,
}

pub struct Pic {
    size: (u16, u16),
    tag: u64,
    from: Result<Arc<Pixmap>, (PathBuf, String)>,
}

static CHANGED: Mutex<Option<String>> = Mutex::new(None);

pub fn told(why: &str) {
    if let Ok(mut c) = CHANGED.lock() {
        c.get_or_insert(why.to_string());
    }
}

pub fn anew() {
    if let Ok(mut c) = CHANGED.lock() {
        *c = None;
    }
}

pub fn changed() -> Option<String> {
    CHANGED.lock().ok()?.clone()
}

impl Pic {
    pub fn held(p: Arc<Pixmap>, tag: u64) -> Arc<Pic> {
        Arc::new(Pic { size: (p.width(), p.height()), tag, from: Ok(p) })
    }

    pub fn file(p: Arc<Pixmap>, tag: u64, dir: &Path, src: &str) -> Arc<Pic> {
        if cfg!(target_arch = "wasm32") || crate::film::GIVEN.with_borrow(|g| g.is_some()) {
            return Pic::held(p, tag);
        }
        let pic = Pic { size: (p.width(), p.height()), tag, from: Err((dir.to_path_buf(), src.to_string())) };
        crate::room::put(pic.key(), p.clone(), p.data_as_u8_slice().len());
        Arc::new(pic)
    }

    fn key(&self) -> u64 {
        hash(format!("picture|{}", self.tag).as_bytes())
    }

    pub fn width(&self) -> u16 {
        self.size.0
    }

    pub fn height(&self) -> u16 {
        self.size.1
    }

    pub fn get(&self) -> Arc<Pixmap> {
        let (dir, src) = match &self.from {
            Ok(p) => return p.clone(),
            Err(f) => f,
        };
        crate::room::keep(self.key(), || {
            let found = crate::film::inside(dir, src).ok().and_then(|p| fs::read(p).ok()).filter(|b| crate::bare::tag(b) == self.tag).and_then(|b| crate::film::pixels(&b));
            let map = found.map(|f| f.0).unwrap_or_else(|| {
                told(&format!("the picture \"{src}\" changed or went away while the film was drawn. Render again"));
                Arc::new(Pixmap::new(self.size.0, self.size.1))
            });
            let size = map.data_as_u8_slice().len();
            (map, size)
        })
    }
}

pub static RECALL: AtomicUsize = AtomicUsize::new(24);
pub static EACH: AtomicUsize = AtomicUsize::new(24);

type Seen = VecDeque<((u64, usize), Arc<Pixmap>)>;
static RECENT: Mutex<Seen> = Mutex::new(VecDeque::new());

pub fn open(cache: &Path, file: &Path, w: &Wish) -> Result<Clip, String> {
    let meta = fs::metadata(file).map_err(|_| format!("the video \"{}\" was not found", file.display()))?;
    let age = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let take = w.speed.place(w.length) + 0.1;
    let kind = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let maybe = if ["webm", "mkv"].contains(&kind.as_str()) { format!("|clear{}", decoders().join("|")) } else { String::new() };
    let tag = hash(format!("3|{}|{}|{age}|{}|{take:.3}|{:?}|{}{maybe}", file.display(), meta.len(), w.skip, w.most, w.fps).as_bytes());
    let dir = cache.join("clips").join(format!("{:016x}", hash(format!("{tag}|{}", crate::memo::seal()).as_bytes())));
    let about = dir.join("about.json");
    crate::using::opened(cache, &dir);
    let made = match recipe(&dir) {
        Some(r) => r,
        None => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let r = made(&dir, file, w, take, ["gif", "apng", "png"].contains(&kind.as_str()))?;
            let text = serde_json::json!({"file": r.file, "skip": r.skip, "take": r.take, "fps": r.fps, "most": [r.most.0, r.most.1], "clear": r.clear, "through": r.through, "part": r.part, "frames": r.frames, "size": [r.size.0, r.size.1], "seen": r.seen.json()}).to_string();
            let fresh = dir.join(format!("about.{}", std::process::id()));
            fs::write(&fresh, text).and_then(|_| fs::rename(&fresh, &about)).map_err(|e| e.to_string())?;
            r
        }
    };
    if let Ok(mut all) = RECIPES.lock() {
        all.retain(|r| r.0 != dir);
        all.push((dir.clone(), Arc::new(made.clone())));
    }
    let now = std::time::SystemTime::now();
    let _ = fs::File::open(&dir).and_then(|f| f.set_modified(now));
    let _ = fs::File::options().append(true).open(&about).and_then(|f| f.set_modified(now));
    Ok(Clip { dir, tag, frames: made.frames, size: made.size, fps: w.fps as f64, start: w.start, speed: w.speed.clone(), repeat: w.repeat, clear: made.through, spots: None, shot: Some(Arc::new(Shot { file: file.to_path_buf(), long: made.seen.long, turned: made.seen.turned, uneven: made.seen.uneven, light: made.seen.light.clone(), loud: made.seen.loud, lacks: made.seen.lacks.clone(), skip: w.skip, ..Shot::default() })), cuts: vec![] })
}

const PART: usize = 10;

#[derive(Clone)]
struct Recipe {
    file: PathBuf,
    skip: f64,
    take: f64,
    fps: u32,
    most: (u32, u32),
    clear: bool,
    through: bool,
    part: usize,
    frames: usize,
    size: (u16, u16),
    seen: Known,
}

#[derive(Clone, Debug, Default)]
struct Known {
    long: f64,
    turned: i64,
    uneven: bool,
    light: Option<String>,
    matrix: String,
    wide: bool,
    loud: Option<f64>,
    layer: Option<String>,
    lacks: Option<String>,
}

impl Known {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({"long": self.long, "turned": self.turned, "uneven": self.uneven, "light": self.light, "matrix": self.matrix, "wide": self.wide, "loud": self.loud, "layer": self.layer, "lacks": self.lacks})
    }

    fn back(v: &serde_json::Value) -> Option<Known> {
        Some(Known { long: v["long"].as_f64()?, turned: v["turned"].as_i64()?, uneven: v["uneven"].as_bool()?, light: v["light"].as_str().map(str::to_string), matrix: v["matrix"].as_str()?.into(), wide: v["wide"].as_bool()?, loud: v["loud"].as_f64(), layer: v["layer"].as_str().map(str::to_string), lacks: v["lacks"].as_str().map(str::to_string) })
    }

    fn of(file: &Path, skip: f64, take: f64) -> Known {
        let ask = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", &format!("{},gif,apng", crate::sound::MEDIA), "-show_entries", "format=duration:stream=codec_type,codec_name,height,sample_aspect_ratio,r_frame_rate,avg_frame_rate,duration,color_space,color_transfer:stream_side_data=rotation:stream_tags=rotate,alpha_mode", "-of", "json"]).arg(file).output();
        let v: serde_json::Value = ask.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
        let none = vec![];
        let all = v["streams"].as_array().unwrap_or(&none);
        let kind = |k: &str| all.iter().find(|s| s["codec_type"] == k);
        let number = |v: &serde_json::Value| v.as_f64().or_else(|| v.as_str()?.parse().ok());
        let long = number(&v["format"]["duration"]).unwrap_or(0.0);
        let Some(s) = kind("video") else { return Known { long, matrix: "auto".into(), ..Known::default() } };
        let rate = |k: &str| s[k].as_str().and_then(|r| r.split_once('/')).and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|r| r.is_finite() && *r > 0.0);
        let turned = s["side_data_list"].as_array().and_then(|l| l.iter().find_map(|d| number(&d["rotation"]))).or_else(|| number(&s["tags"]["rotate"])).unwrap_or(0.0);
        let light = match s["color_transfer"].as_str() {
            Some("arib-std-b67") => Some("HLG"),
            Some("smpte2084") => Some("PQ"),
            _ => None,
        };
        let matrix = match s["color_space"].as_str() {
            Some(m) if m != "unknown" && m != "reserved" => "auto",
            _ if s["height"].as_i64().unwrap_or(0) >= 720 => "bt709",
            _ => "auto",
        };
        let wide = s["sample_aspect_ratio"].as_str().is_some_and(|r| r != "1:1" && r != "0:1" && r != "N/A");
        let loud = kind("audio").and_then(|_| {
            let o = Command::new("ffmpeg").args(["-hide_banner", "-nostats", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", crate::sound::MEDIA, "-ss", &skip.to_string(), "-t", &take.to_string(), "-i"]).arg(file).args(["-vn", "-af", "volumedetect", "-f", "null", "-"]).output().ok()?;
            let said = String::from_utf8_lossy(&o.stderr).to_string();
            said.split("max_volume:").nth(1)?.split_whitespace().next()?.parse().ok()
        });
        let layer = match s["codec_name"].as_str() {
            _ if !["alpha_mode", "ALPHA_MODE"].iter().any(|k| s["tags"][*k].as_str() == Some("1")) => None,
            Some("vp9") => Some("libvpx-vp9"),
            Some("vp8") => Some("libvpx"),
            _ => None,
        };
        let (layer, lacks) = layer.map(str::to_string).map_or((None, None), |d| if decoders().contains(&d) { (Some(d), None) } else { (None, Some(d)) });
        Known { long: number(&s["duration"]).unwrap_or(long), turned: turned.round() as i64, uneven: rate("r_frame_rate").zip(rate("avg_frame_rate")).is_some_and(|(a, b)| (a / b - 1.0).abs() > 0.01), light: light.map(str::to_string), matrix: matrix.into(), wide, loud, layer, lacks }
    }
}

pub fn rate(file: &Path) -> Option<f64> {
    let o = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", &format!("{},gif,apng", crate::sound::MEDIA), "-select_streams", "v:0", "-show_entries", "stream=avg_frame_rate", "-of", "csv=p=0"]).arg(file).output().ok()?;
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    let (a, b) = said.trim().trim_end_matches(',').split_once('/')?;
    Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?).filter(|r| r.is_finite() && *r > 0.0)
}

fn dimmed(kind: &str) -> String {
    const N: usize = 33;
    let pq = |v: f64| {
        let p = v.powf(1.0 / 78.84375);
        ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125) * 10000.0
    };
    let hlg = |v: f64| if v <= 0.5 { v * v / 3.0 } else { (((v - 0.55991073) / 0.17883277).exp() + 0.28466892) / 12.0 };
    let mut out = format!("LUT_3D_SIZE {N}\n");
    for i in 0..N * N * N {
        let v = [i % N, i / N % N, i / N / N].map(|k| k as f64 / (N - 1) as f64);
        let nits = if kind == "PQ" {
            v.map(pq)
        } else {
            let s = v.map(hlg);
            let bright = (0.2627 * s[0] + 0.678 * s[1] + 0.0593 * s[2]).max(1e-9).powf(0.2);
            s.map(|x| x * bright * 1000.0)
        };
        let x = nits.map(|n| n / 203.0);
        let top = x[0].max(x[1]).max(x[2]);
        let k = if top > 0.8 { (0.8 + 0.2 * (1.0 - (-(top - 0.8) / 0.2).exp())) / top } else { 1.0 };
        let [r, g, b] = x.map(|v| v * k);
        let all = [1.6605 * r - 0.5876 * g - 0.0728 * b, -0.1246 * r + 1.1329 * g - 0.0083 * b, -0.0182 * r - 0.1006 * g + 1.1187 * b];
        let shown = all.map(|c| c.clamp(0.0, 1.0)).map(|c| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 });
        out += &format!("{:.5} {:.5} {:.5}\n", shown[0], shown[1], shown[2]);
    }
    out
}

fn recipe(dir: &Path) -> Option<Recipe> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(dir.join("about.json")).ok()?).ok()?;
    let n = |v: &serde_json::Value| v.as_u64();
    Some(Recipe {
        file: v["file"].as_str()?.into(),
        skip: v["skip"].as_f64()?,
        take: v["take"].as_f64()?,
        fps: n(&v["fps"])? as u32,
        most: (n(&v["most"][0])? as u32, n(&v["most"][1])? as u32),
        clear: v["clear"].as_bool()?,
        through: v["through"].as_bool()?,
        part: n(&v["part"])? as usize,
        frames: n(&v["frames"])? as usize,
        size: (n(&v["size"][0])? as u16, n(&v["size"][1])? as u16),
        seen: Known::back(&v["seen"])?,
    })
}

fn decoders() -> Vec<String> {
    static KNOWN: Mutex<Option<(std::time::Instant, Vec<String>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, all)) = known.as_ref().filter(|k| k.0.elapsed().as_secs() < 10) {
        return all.clone();
    }
    let said = Command::new("ffmpeg").args(["-v", "error", "-decoders"]).output().map_or(String::new(), |o| String::from_utf8_lossy(&o.stdout).to_string());
    let all: Vec<String> = ["libvpx-vp9", "libvpx"].into_iter().filter(|d| said.split_whitespace().any(|w| w == *d)).map(str::to_string).collect();
    *known = Some((std::time::Instant::now(), all.clone()));
    all
}

fn see_through(dir: &Path, frames: usize) -> bool {
    let steps = frames.clamp(1, 12);
    (0..steps).map(|k| 1 + k * (frames.max(1) - 1) / (steps - 1).max(1)).any(|n| image::open(dir.join(format!("{n:06}.png"))).is_ok_and(|p| p.to_rgba8().pixels().any(|p| p.0[3] < 250)))
}

fn made(dir: &Path, file: &Path, w: &Wish, take: f64, moving: bool) -> Result<Recipe, String> {
    let bad = || format!("the video \"{}\" can't be read, or has nothing after {} s", file.display(), w.skip);
    let seen = Known::of(file, w.skip, take);
    let clear = moving || seen.layer.is_some();
    let long = !moving && take > PART as f64 * 3.0;
    let part = if long { PART * w.fps as usize } else { usize::MAX >> 12 };
    let mut r = Recipe { file: file.canonicalize().unwrap_or(file.to_path_buf()), skip: w.skip, take, fps: w.fps, most: w.most, clear, through: false, part, frames: 0, size: (1, 1), seen };
    let mut count = cut(dir, &r, 0)?;
    if count == 0 {
        return Err(bad());
    }
    let first = ["jpg", "png"].map(|k| dir.join("0").join(format!("000001.{k}"))).into_iter().find(|p| p.exists()).ok_or_else(bad)?;
    let size = image::image_dimensions(first).map_err(|e| e.to_string())?;
    r.size = (size.0 as u16, size.1 as u16);
    r.through = clear && see_through(&dir.join("0"), count);
    if long && count == part {
        let end = crate::sound::seconds(file).map_or(take, |l| take.min(l - w.skip + 0.5));
        let mut k = (end / PART as f64) as usize;
        while k > 0 {
            let last = cut(dir, &r, k)?;
            if last > 0 {
                count = k * part + last;
                break;
            }
            let _ = fs::remove_dir_all(dir.join(k.to_string()));
            k -= 1;
        }
    }
    r.frames = count;
    Ok(r)
}

static CUTTING: Mutex<()> = Mutex::new(());

fn cut(dir: &Path, r: &Recipe, k: usize) -> Result<usize, String> {
    let _one = CUTTING.lock().unwrap_or_else(|e| e.into_inner());
    let to = dir.join(k.to_string());
    let count = |d: &Path| fs::read_dir(d).map_or(0, |all| all.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg" || e == "png")).count());
    if to.exists() {
        return Ok(count(&to));
    }
    let fresh = dir.join(format!("{k}.{}", std::process::id()));
    let _ = fs::remove_dir_all(&fresh);
    fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    let (kind, look, allowed) = if r.clear { ("png", "rgba", format!("{},gif,apng", crate::sound::MEDIA)) } else { ("jpg", "yuvj444p", crate::sound::MEDIA.to_string()) };
    let from = k as f64 * PART as f64;
    let ahead = if k > 0 { 1.0 } else { 0.0 };
    let late = if k > 0 { format!("trim=start={:.6},setpts=PTS-STARTPTS,", ahead - 0.25 / r.fps as f64) } else { String::new() };
    let square = if r.seen.wide { "scale=w='trunc(iw*sar/2)*2':h=ih:flags=lanczos,setsar=1," } else { "" };
    let size = format!("w='min(iw,{})':h='min(ih,{})':force_original_aspect_ratio=increase:flags=lanczos", r.most.0, r.most.1);
    let dim = r.seen.light.as_ref().map(|l| (format!("{}.cube", l.to_lowercase()), l));
    let colour = match &dim {
        _ if r.seen.layer.is_some() => format!("scale={size}:in_color_matrix={},format={look}", r.seen.matrix),
        _ if r.clear => format!("scale={size},format={look}"),
        Some((cube, _)) => format!("scale={size}:in_color_matrix=bt2020:out_range=pc,format=gbrp16le,lut3d=file={cube}:interp=tetrahedral,scale=out_color_matrix=bt601:out_range=pc,format={look}"),
        None => format!("scale={size}:in_color_matrix={}:out_color_matrix=bt601:out_range=pc,format={look}", r.seen.matrix),
    };
    if let Some((cube, l)) = &dim {
        fs::write(fresh.join(cube), dimmed(l)).map_err(|e| e.to_string())?;
    }
    let shape = format!("fps={}:start_time=0,{late}{square}{colour}", r.fps);
    let fresh_whole = std::path::absolute(&fresh).map_err(|e| e.to_string())?;
    let o = Command::new("ffmpeg").current_dir(&fresh_whole).args(["-v", "error", "-y", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", &allowed, "-ss", &(r.skip + from - ahead).to_string()]).args(r.seen.layer.iter().flat_map(|d| ["-c:v", d.as_str()])).arg("-i").arg(&r.file).args(["-t", &(r.take - from).to_string(), "-frames:v", &r.part.min(i32::MAX as usize).to_string(), "-an", "-vf", &shape, "-q:v", "2"]).arg(format!("%06d.{kind}")).output().map_err(|_| "ffmpeg was not found")?;
    if k == 0 && !o.status.success() {
        let _ = fs::remove_dir_all(&fresh);
        return Ok(0);
    }
    if let Some((cube, _)) = &dim {
        let _ = fs::remove_file(fresh.join(cube));
    }
    fs::rename(&fresh, &to).or_else(|e| if to.exists() { fs::remove_dir_all(&fresh) } else { Err(e) }).map_err(|e| e.to_string())?;
    room_for(&to);
    Ok(count(&to))
}

fn mend(dir: &Path, r: &Recipe, k: usize, want: &Path) -> Result<usize, String> {
    std::thread::sleep(std::time::Duration::from_millis(100));
    {
        let _one = CUTTING.lock().unwrap_or_else(|e| e.into_inner());
        if !want.exists() {
            let _ = fs::remove_dir_all(dir.join(k.to_string()));
        }
    }
    cut(dir, r, k)
}

static CUTS: Mutex<Vec<(PathBuf, u64)>> = Mutex::new(Vec::new());

fn room_for(fresh: &Path) {
    let size = fs::read_dir(fresh).map_or(0, |all| all.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>());
    let Ok(mut c) = CUTS.lock() else { return };
    c.push((fresh.to_path_buf(), size));
    let most = crate::render::disk().max(64 << 20);
    while c.len() > 4 && c.iter().map(|x| x.1).sum::<u64>() > most {
        let _ = fs::remove_dir_all(c.remove(0).0);
    }
}

static RECIPES: Mutex<Vec<(PathBuf, Arc<Recipe>)>> = Mutex::new(Vec::new());

fn picture(dir: &Path, i: usize) -> Option<image::DynamicImage> {
    let known = RECIPES.lock().ok()?.iter().find(|r| r.0 == dir).map(|r| r.1.clone());
    let r = match known {
        Some(r) => r,
        None => {
            let r = Arc::new(recipe(dir)?);
            RECIPES.lock().ok()?.push((dir.to_path_buf(), r.clone()));
            r
        }
    };
    let (k, n) = (i / r.part, i % r.part + 1);
    let to = dir.join(k.to_string());
    if let Ok(mut c) = CUTS.lock()
        && let Some(at) = c.iter().position(|x| x.0 == to)
    {
        let own = c.remove(at);
        c.push(own);
    }
    let want = to.join(format!("{n:06}.{}", if r.clear { "png" } else { "jpg" }));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let mut turn = 0;
    while turn < 3 {
        if let Ok(p) = image::open(&want) {
            return Some(p);
        }
        let made = match turn {
            0 => cut(dir, &r, k),
            1 => mend(dir, &r, k, &want),
            _ => Ok(0),
        };
        if made.is_err() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }
        turn += 1;
    }
    told("a video of this film changed or went away while the film was drawn. Render again");
    None
}

const BETWEEN: usize = 1 << 24;
pub const FINE: usize = 16;

pub fn between(i: usize, part: f64) -> usize {
    i % BETWEEN + ((part * FINE as f64 + 1e-6) as usize).min(FINE - 1) * BETWEEN
}

pub fn moment(i: usize) -> f64 {
    (i % BETWEEN) as f64 + (i / BETWEEN) as f64 / FINE as f64
}

impl Clip {
    pub fn index(&self, t: f64) -> usize {
        let i = (self.speed.place((t - self.start).max(0.0)) * self.fps + 1e-6) as usize;
        if self.repeat { i % self.frames } else { i.min(self.frames - 1) }
    }

    pub fn pick(&self, t: f64) -> (&Path, u64, usize, f64) {
        let i = self.index(t);
        match self.cuts.iter().rfind(|c| c.first <= i) {
            Some(c) => (&c.dir, c.tag, (i - c.first).min(c.frames - 1), c.grown),
            None => (&self.dir, self.tag, i, 1.0),
        }
    }

    pub fn runs_out(&self, dur: f64) -> Option<f64> {
        let end = self.start + self.speed.when(self.frames as f64 / self.fps)?;
        (!self.repeat && end < dur - 0.15).then_some(end)
    }
}

pub fn leave(gone: &[(u64, usize)]) {
    if let Ok(mut r) = RECENT.lock() {
        r.retain(|x| !gone.contains(&(x.0.0 ^ (rough() as u64) << 48, x.0.1)));
    }
}

pub fn forget() {
    if let Ok(mut r) = RECENT.lock() {
        r.clear();
    }
}

pub fn frame(dir: &Path, tag: u64, i: usize) -> Arc<Pixmap> {
    let key = (tag ^ (rough() as u64) << 48, i);
    if let Ok(mut r) = RECENT.lock()
        && let Some(x) = r.iter().position(|x| x.0 == key).and_then(|k| r.remove(k))
    {
        r.push_back(x.clone());
        return x.1;
    }
    let made = match picture(dir, i) {
        Some(p) => {
            let p = p.to_rgba8();
            let mut map = Pixmap::new(p.width() as u16, p.height() as u16);
            let pre = |v: u8, a: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
            map.data_mut().iter_mut().zip(p.pixels()).for_each(|(a, b)| *a = PremulRgba8 { r: pre(b[0], b[3]), g: pre(b[1], b[3]), b: pre(b[2], b[3]), a: b[3] });
            map.recompute_may_have_transparency();
            Arc::new(map)
        }
        None => match LIVE.lock().ok().and_then(|l| l.iter().filter(|x| x.0 == tag).find_map(|x| Some((x.1.upgrade()?, x.2, x.3)))) {
            Some((draw, w, h)) => {
                let rgba = grown(draw(i), (w as usize, h as usize), small(w as usize, h as usize));
                let mut map = Pixmap::new(w, h);
                let pre = |v: u8, a: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
                map.data_mut().iter_mut().zip(rgba.chunks_exact(4)).for_each(|(a, b)| *a = PremulRgba8 { r: pre(b[0], b[3]), g: pre(b[1], b[3]), b: pre(b[2], b[3]), a: b[3] });
                map.recompute_may_have_transparency();
                Arc::new(map)
            }
            None => Arc::new(Pixmap::new(1, 1)),
        },
    };
    if let Ok(mut r) = RECENT.lock() {
        r.push_back((key, made.clone()));
        if r.iter().filter(|x| x.0.0 == key.0).count() > EACH.load(Ordering::Relaxed)
            && let Some(old) = r.iter().position(|x| x.0.0 == key.0)
        {
            r.remove(old);
        }
        while r.len() > RECALL.load(Ordering::Relaxed) {
            r.pop_front();
        }
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_that_makes_nothing_larger_is_told_from_one_that_may() {
        for (film, want) in [
            ("<scene><video src=\"c.mp4\"/></scene>", Some(1.5)),
            ("<scene enter=\"fade 0.4s\"><h1>Scale your shop</h1></scene>", Some(1.5)),
            ("<p style=\"filter: grayscale(100%); transform: scale(0.8)\">", Some(1.5)),
            ("<p style=\"transform: scale(2)\">", Some(5.0)),
            ("<p style=\"transform: scaleX(1.2) scale(1.1, 2)\">", Some(5.0)),
            ("<p style=\"scale: 200%\">", Some(5.0)),
            ("@keyframes a { from { transform: scale(1) } to { transform: scale(2) } }", Some(5.0)),
            ("<p style=\"transform: scale({1 + t})\">", None),
            ("<p style=\"transform: scale(var(--k))\">", None),
            ("@keyframes a { to { width: 900px } }", None),
            ("<camera to=\"#v\">", None),
            ("<scene enter=\"grow 0.5s\">", None),
            ("<scene enter=\"open #v 0.6s\">", None),
            ("<div join=\"#v\">", None),
            ("<p style=\"animation: zoom 2s\">", None),
        ] {
            assert_eq!(grows(film), want, "{film}");
        }
    }

    #[test]
    fn a_clip_is_kept_as_large_as_its_box_needs_and_never_larger_than_the_film() {
        let frame = (1080.0, 1920.0);
        assert_eq!(room(frame, Some((320.0, 180.0)), Some(1.5)), (512, 320));
        assert_eq!(room(frame, Some((960.0, 540.0)), Some(1.5)), (1080, 1920));
        assert_eq!(room(frame, Some((320.0, 180.0)), None), (1080, 1920));
        assert_eq!(room(frame, None, Some(1.5)), (1080, 1920));
        assert_eq!(room(frame, Some((0.0, 0.0)), Some(1.5)), (1080, 1920));
    }

    #[test]
    fn a_picture_that_can_not_be_made_again_at_once_is_tried_again() {
        let d = std::env::temp_dir().join(format!("pf-clip-again-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let file = d.join("v.mp4");
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=64x64:r=10:d=1", "-pix_fmt", "yuv420p"]).arg(&file).status().unwrap().success());
        let c = open(&d, &file, &Wish { skip: 0.0, start: 0.0, length: 1.0, speed: Ramp::plain(1.0), repeat: false, most: (64, 64), fps: 10 }).unwrap();
        let before = picture(&c.dir, 4).unwrap().to_rgba8();
        fs::remove_dir_all(c.dir.join("0")).unwrap();
        let block = c.dir.join(format!("0.{}", std::process::id()));
        fs::write(&block, "in the way").unwrap();
        let away = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            fs::remove_file(block).unwrap();
        });
        let after = picture(&c.dir, 4);
        away.join().unwrap();
        assert!(after.is_some_and(|p| p.to_rgba8() == before));
        let _ = fs::remove_dir_all(d);
    }
}
