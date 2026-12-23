use crate::{
    draw::{Canvas, fingerprint, samples, shot},
    film::Film,
};
use rayon::prelude::*;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

pub struct Set {
    pub blur: bool,
    pub draft: bool,
    pub light: bool,
    pub part: Option<(usize, usize)>,
}

pub struct Done {
    pub pieces: usize,
    pub made: usize,
    pub frames: usize,
    pub drawn: usize,
}

thread_local! {
    static CANVAS: std::cell::RefCell<Option<Canvas>> = const { std::cell::RefCell::new(None) };
}

const LOOK: u32 = 21;
const SHUTTER: f64 = 0.3;

#[cfg(test)]
pub fn yuv(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![];
    yuv_into(px, w, h, &mut out);
    out
}

fn yuv_into(px: &[u8], w: usize, h: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(w * h * 3 / 2, 0);
    let (luma, chroma) = out.split_at_mut(w * h);
    for (line, row) in luma.chunks_exact_mut(w).zip(px.chunks_exact(w * 4)) {
        for (y, p) in line.iter_mut().zip(row.as_chunks::<4>().0) {
            *y = ((11966 * p[0] as i32 + 40254 * p[1] as i32 + 4064 * p[2] as i32 + (16 << 16) + 32768) >> 16) as u8;
        }
    }
    let (u, v) = chroma.split_at_mut(w * h / 4);
    for ((pair, u), v) in px.chunks_exact(w * 8).zip(u.chunks_exact_mut(w / 2)).zip(v.chunks_exact_mut(w / 2)) {
        let (a, b) = pair.split_at(w * 4);
        for (((a, b), u), v) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0).zip(u).zip(v) {
            let s = |k: usize| a[k] as i32 + a[k + 4] as i32 + b[k] as i32 + b[k + 4] as i32;
            let (r, g, b) = (s(0), s(1), s(2));
            *u = ((-6596 * r - 22189 * g + 28785 * b + (128 << 18) + 131072) >> 18) as u8;
            *v = ((28785 * r - 26145 * g - 2640 * b + (128 << 18) + 131072) >> 18) as u8;
        }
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

fn ffmpeg(args: &[&str]) -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-loglevel", "error", "-y"]).args(args);
    c
}

pub type Seconds = (Vec<(usize, usize)>, Vec<(Vec<(u64, usize)>, std::path::PathBuf)>);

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
    let open = SHUTTER / film.fps as f64;
    let pieces: Vec<(usize, usize)> = (0..total).step_by(fps).map(|a| (a, (a + fps).min(total))).collect();
    let plan = pieces
        .par_iter()
        .map(|&(a, b)| {
            let mut h = DefaultHasher::new();
            (env!("CARGO_PKG_VERSION"), film.w, film.h, film.fps, set.blur, set.draft, film.grain.to_bits(), LOOK, saved).hash(&mut h);
            let frames = (a..b)
                .map(|f| {
                    let t = f as f64 / fps as f64;
                    let x = shot(film, t);
                    let y = shot(film, t + open);
                    let n = if set.blur { samples(&x, &y) } else { 1 };
                    let key = if n > 1 { fingerprint(&x.ops) ^ fingerprint(&y.ops).rotate_left(17) } else { fingerprint(&x.ops) };
                    (key, n).hash(&mut h);
                    (key, n)
                })
                .collect();
            (frames, cache.join(format!("{:016x}.{saved}", h.finish())))
        })
        .collect();
    (pieces, plan)
}

pub fn render(film: &Film, out: &Path, cache: &Path, set: &Set) -> Result<Done, String> {
    fs::create_dir_all(cache).map_err(|e| format!("can't use {}: {e}", cache.display()))?;
    let kind = out.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    let kind = match kind.as_str() {
        "mp4" | "webm" | "mov" => kind.as_str(),
        _ => return Err(format!("{} must end in .mp4, or in .webm or .mov for a see-through video", out.display())),
    };
    if film.clear && kind == "mp4" {
        return Err("this film has a see-through background, and .mp4 can't hold that. Use -o film.webm for the web, or -o film.mov for video editors".into());
    }
    let (own, saved) = coder(kind)?;
    let fps = film.fps as usize;
    let total = (film.dur * film.fps as f64).round() as usize;
    let open = SHUTTER / film.fps as f64;
    let (pieces, plan) = plan(film, cache, set, saved);
    let (made, drawn) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let spare: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(vec![]);
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let cores = std::env::var("PF_CORES").ok().and_then(|v| v.parse().ok()).unwrap_or(if set.light { (all / 3).clamp(2, 4) } else { all.saturating_sub(1).max(2) });
    let lanes = std::env::var("PF_LANES").ok().and_then(|v| v.parse().ok()).unwrap_or(if set.light { 1 } else { (all / 3).clamp(1, 2) });
    let batch = 4;
    let hands = rayon::ThreadPoolBuilder::new().num_threads(cores).build().map_err(|e| e.to_string())?;
    let enc_threads = if all >= 6 { "3" } else { "2" };
    let size = format!("{}x{}", film.w, film.h);
    let rate = fps.to_string();
    let quality: &[&str] = if set.draft { &["-preset", "ultrafast", "-crf", "20"] } else { &["-preset", "veryfast", "-crf", "16"] };
    let (input, coding): (&str, Vec<&str>) = match kind {
        "webm" => ("rgba", vec!["-vf", "scale=out_color_matrix=bt709:out_range=tv,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-auto-alt-ref", "0", "-b:v", "0", "-crf", if set.draft { "34" } else { "20" }, "-deadline", "good", "-cpu-used", if set.draft { "8" } else { "4" }]),
        "mov" => ("rgba", vec!["-vf", "scale=out_color_matrix=bt709:out_range=tv,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-vendor", "apl0"]),
        _ => ("yuv420p", [&["-vf", "setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709", "-c:v", "libx264"], quality, &["-x264-params", "rc-lookahead=3:sync-lookahead=0:sliced-threads=1", "-video_track_timescale", "90000"]].concat()),
    };
    let next = AtomicUsize::new(0);
    let failed: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    let one = |i: usize| -> Result<(), String> {
        {
            {
                let ((a, _), (frames, path)) = (pieces[i], &plan[i]);
                if path.exists() || plan[..i].iter().any(|p| p.1 == *path) || set.part.is_some_and(|(k, n)| i % n != k - 1) {
                    return Ok(());
                }
                made.fetch_add(1, Ordering::Relaxed);
                let part = path.with_extension(format!("{i}.part.{saved}"));
                let name = part.to_string_lossy().to_string();
                let mut cisco = match &own {
                    Some(lib) => Some(crate::h264::Part::new(lib, film.w as usize, film.h as usize, film.fps as f32, set.draft)?),
                    None => None,
                };
                let mut enc = match cisco {
                    Some(_) => None,
                    None => Some(
                        ffmpeg(&["-f", "rawvideo", "-pix_fmt", input, "-s", &size, "-r", &rate, "-i", "-"])
                            .args(&coding)
                            .args(["-threads", enc_threads, "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", &name])
                            .stdin(Stdio::piped())
                            .spawn()
                            .map_err(|_| "ffmpeg was not found. Install it to make video files".to_string())?,
                    ),
                };
                let mut pipe = match &mut enc {
                    Some(e) => Some(e.stdin.take().ok_or("ffmpeg did not start")?),
                    None => None,
                };
                let jobs: Vec<(usize, usize)> = frames.iter().enumerate().filter(|(k, key)| *k == 0 || frames[k - 1] != **key).map(|(k, key)| (k, key.1)).collect();
                for group in jobs.chunks(batch) {
                    let images: Vec<Vec<u8>> = hands.install(|| {
                        group
                            .par_iter()
                            .with_max_len(1)
                            .map(|&(k, n)| {
                                CANVAS.with_borrow_mut(|c| {
                                    let c = c.get_or_insert_with(|| Canvas::new(film));
                                    let mut rgba = std::mem::take(&mut c.hold);
                                    c.average_into(film, (a + k) as f64 / fps as f64, n, open, &mut rgba);
                                    let mut image = spare.lock().map_or(vec![], |mut s| s.pop().unwrap_or_default());
                                    if input == "rgba" {
                                        image.clear();
                                        image.extend_from_slice(&rgba);
                                        unmix(&mut image);
                                    } else {
                                        yuv_into(&rgba, film.w as usize, film.h as usize, &mut image);
                                    }
                                    c.hold = rgba;
                                    image
                                })
                            })
                            .collect()
                    });
                    for (&(k, _), image) in group.iter().zip(&images) {
                        let same = frames[k..].iter().take_while(|x| **x == frames[k]).count();
                        for _ in 0..same {
                            if let Some(c) = &mut cisco {
                                c.frame(image)?;
                            }
                            if let Some(pipe) = &mut pipe {
                                image.chunks(32768).try_for_each(|part| pipe.write_all(part)).map_err(|_| "ffmpeg stopped early".to_string())?;
                            }
                        }
                        drawn.fetch_add(1, Ordering::Relaxed);
                    }
                    if let Ok(mut s) = spare.lock() {
                        s.extend(images);
                    }
                }
                drop(pipe);
                if let Some(c) = cisco {
                    c.finish(&part)?;
                }
                if let Some(mut e) = enc
                    && !e.wait().map_err(|e| e.to_string())?.success()
                {
                    return Err("ffmpeg could not write the video".into());
                }
                fs::rename(&part, path).map_err(|e| e.to_string())
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 0..lanes.min(pieces.len()).max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= pieces.len() || failed.lock().is_ok_and(|f| f.is_some()) {
                    break;
                }
                if let Err(e) = one(i) {
                    if let Ok(mut f) = failed.lock() {
                        f.get_or_insert(e);
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().ok().flatten() {
        return Err(e);
    }
    if set.part.is_some() {
        return Ok(Done { pieces: pieces.len(), made: made.into_inner(), frames: total, drawn: drawn.into_inner() });
    }
    if own.is_some() {
        let parts = plan.iter().map(|p| fs::read(&p.1).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        fs::write(out, crate::h264::mp4(&parts, film.w as u32, film.h as u32, film.fps)?).map_err(|e| format!("could not write {}: {e}", out.display()))?;
        if !film.cues.is_empty() {
            eprintln!("warning: the film's sound was left out. Mixing sound needs ffmpeg; the picture was written with Cisco's OpenH264 encoder");
        }
        return Ok(Done { pieces: pieces.len(), made: made.into_inner(), frames: total, drawn: drawn.into_inner() });
    }
    let list = cache.join(format!("list-{}.txt", std::process::id()));
    let names: String = plan.iter().filter_map(|p| p.1.file_name()).map(|n| format!("file '{}'\n", n.to_string_lossy())).collect();
    fs::write(&list, names).map_err(|e| e.to_string())?;
    let sound = if film.cues.is_empty() { None } else { Some(crate::sound::track(&film.cues, total as f64 / film.fps as f64, cache)?) };
    let (list_name, sound_name) = (list.to_string_lossy().to_string(), sound.map(|s| s.to_string_lossy().to_string()));
    let mut join = vec!["-f", "concat", "-safe", "0", "-i", &list_name];
    if let Some(s) = &sound_name {
        join.extend(["-i", s, "-map", "0:v", "-map", "1:a"]);
    }
    let ok = ffmpeg(&join).args(["-c:v", "copy", "-c:a", if kind == "webm" { "libopus" } else { "copy" }]).args(if kind == "webm" { &["-b:a", "160k"][..] } else { &["-movflags", "+faststart"][..] }).arg(out).status().map_err(|e| e.to_string())?.success();
    let _ = fs::remove_file(&list);
    if !ok {
        return Err(format!("could not write {}", out.display()));
    }
    Ok(Done { pieces: pieces.len(), made: made.into_inner(), frames: total, drawn: drawn.into_inner() })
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
}
