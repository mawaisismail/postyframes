use crate::film::hash;
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};
use vello_cpu::{Pixmap, color::PremulRgba8};

pub struct Clip {
    pub dir: PathBuf,
    pub tag: u64,
    pub frames: usize,
    pub size: (u16, u16),
    pub fps: f64,
    pub start: f64,
    pub speed: f64,
    pub repeat: bool,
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
        let shape = format!("fps={},scale=w='min(iw,{})':h='min(ih,{})':force_original_aspect_ratio=increase:flags=lanczos,format=yuvj444p", w.fps, w.most.0, w.most.1);
        let o = Command::new("ffmpeg").args(["-v", "error", "-y", "-protocol_whitelist", "file", "-format_whitelist", crate::sound::MEDIA, "-ss", &w.skip.to_string(), "-i"]).arg(file).args(["-t", &take.to_string(), "-an", "-vf", &shape, "-q:v", "2"]).arg(dir.join("%06d.jpg")).output().map_err(|_| "ffmpeg was not found")?;
        if !o.status.success() || !dir.join("000001.jpg").exists() {
            return Err(format!("the video \"{}\" can't be read, or has nothing after {} s", file.display(), w.skip));
        }
        fs::write(&done, "").map_err(|e| e.to_string())?;
    }
    let frames = fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg")).count();
    let size = image::image_dimensions(dir.join("000001.jpg")).map_err(|e| e.to_string())?;
    Ok(Clip { dir, tag, frames, size: (size.0 as u16, size.1 as u16), fps: w.fps as f64, start: w.start, speed: w.speed, repeat: w.repeat })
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
    let key = (tag, i);
    if let Some(x) = RECENT.lock().ok().and_then(|r| r.iter().find(|x| x.0 == key).map(|x| x.1.clone())) {
        return x;
    }
    let made = match image::open(dir.join(format!("{:06}.jpg", i + 1))) {
        Ok(p) => {
            let p = p.to_rgb8();
            let mut map = Pixmap::new(p.width() as u16, p.height() as u16);
            map.data_mut().iter_mut().zip(p.pixels()).for_each(|(a, b)| *a = PremulRgba8 { r: b[0], g: b[1], b: b[2], a: 255 });
            map.recompute_may_have_transparency();
            Arc::new(map)
        }
        Err(_) => Arc::new(Pixmap::new(1, 1)),
    };
    if let Ok(mut r) = RECENT.lock() {
        r.push_back((key, made.clone()));
        if r.len() > 24 {
            r.pop_front();
        }
    }
    made
}
