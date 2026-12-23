use crate::film::hash;
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, Weak},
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

pub struct Small;

impl Small {
    pub fn on() -> Small {
        SMALL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Small
    }
}

impl Drop for Small {
    fn drop(&mut self) {
        SMALL.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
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
    pub world: Arc<crate::world::World>,
    pub steps: Arc<Steps>,
}

pub struct Clip {
    pub dir: PathBuf,
    pub tag: u64,
    pub frames: usize,
    pub size: (u16, u16),
    pub fps: f64,
    pub start: f64,
    pub speed: f64,
    pub repeat: bool,
    pub spots: Option<Arc<Spots>>,
}

pub struct Wish {
    pub skip: f64,
    pub start: f64,
    pub length: f64,
    pub speed: f64,
    pub repeat: bool,
    pub most: (u32, u32),
    pub fps: u32,
}

type Seen = VecDeque<((u64, usize), Arc<Pixmap>)>;
static RECENT: Mutex<Seen> = Mutex::new(VecDeque::new());

pub fn open(cache: &Path, file: &Path, w: &Wish) -> Result<Clip, String> {
    let meta = fs::metadata(file).map_err(|_| format!("the video \"{}\" was not found", file.display()))?;
    let age = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let take = w.length * w.speed + 0.1;
    let tag = hash(format!("{}|{}|{age}|{}|{take:.3}|{:?}|{}", file.display(), meta.len(), w.skip, w.most, w.fps).as_bytes());
    let dir = cache.join("clips").join(format!("{tag:016x}"));
    let done = dir.join("done");
    if !done.exists() {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let clear = file.extension().and_then(|e| e.to_str()).is_some_and(|e| ["gif", "apng", "png"].contains(&e.to_ascii_lowercase().as_str()));
        let (kind, look, allowed) = if clear { ("png", "rgba", format!("{},gif,apng", crate::sound::MEDIA)) } else { ("jpg", "yuvj444p", crate::sound::MEDIA.to_string()) };
        let shape = format!("fps={},scale=w='min(iw,{})':h='min(ih,{})':force_original_aspect_ratio=increase:flags=lanczos,format={look}", w.fps, w.most.0, w.most.1);
        let o = Command::new("ffmpeg").args(["-v", "error", "-y", "-protocol_whitelist", "file", "-format_whitelist", &allowed, "-ss", &w.skip.to_string(), "-i"]).arg(file).args(["-t", &take.to_string(), "-an", "-vf", &shape, "-q:v", "2"]).arg(dir.join(format!("%06d.{kind}"))).output().map_err(|_| "ffmpeg was not found")?;
        if !o.status.success() || !dir.join(format!("000001.{kind}")).exists() {
            return Err(format!("the video \"{}\" can't be read, or has nothing after {} s", file.display(), w.skip));
        }
        fs::write(&done, "").map_err(|e| e.to_string())?;
    }
    let frames = fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg" || e == "png")).count();
    let first = ["jpg", "png"].map(|k| dir.join(format!("000001.{k}"))).into_iter().find(|p| p.exists()).ok_or("the video has no pictures")?;
    let size = image::image_dimensions(first).map_err(|e| e.to_string())?;
    Ok(Clip { dir, tag, frames, size: (size.0 as u16, size.1 as u16), fps: w.fps as f64, start: w.start, speed: w.speed, repeat: w.repeat, spots: None })
}

impl Clip {
    pub fn index(&self, t: f64) -> usize {
        let i = ((t - self.start).max(0.0) * self.speed * self.fps + 1e-6) as usize;
        if self.repeat { i % self.frames } else { i.min(self.frames - 1) }
    }

    pub fn runs_out(&self, dur: f64) -> Option<f64> {
        let end = self.start + self.frames as f64 / self.fps / self.speed;
        (!self.repeat && end < dur - 0.15).then_some(end)
    }
}

pub fn frame(dir: &Path, tag: u64, i: usize) -> Arc<Pixmap> {
    let key = (tag ^ (rough() as u64) << 48, i);
    if let Some(x) = RECENT.lock().ok().and_then(|r| r.iter().find(|x| x.0 == key).map(|x| x.1.clone())) {
        return x;
    }
    let made = match image::open(dir.join(format!("{:06}.jpg", i + 1))).or_else(|_| image::open(dir.join(format!("{:06}.png", i + 1)))) {
        Ok(p) => {
            let p = p.to_rgba8();
            let mut map = Pixmap::new(p.width() as u16, p.height() as u16);
            let pre = |v: u8, a: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
            map.data_mut().iter_mut().zip(p.pixels()).for_each(|(a, b)| *a = PremulRgba8 { r: pre(b[0], b[3]), g: pre(b[1], b[3]), b: pre(b[2], b[3]), a: b[3] });
            map.recompute_may_have_transparency();
            Arc::new(map)
        }
        Err(_) => match LIVE.lock().ok().and_then(|l| l.iter().filter(|x| x.0 == tag).find_map(|x| Some((x.1.upgrade()?, x.2, x.3)))) {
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
        if r.len() > 24 {
            r.pop_front();
        }
    }
    made
}
