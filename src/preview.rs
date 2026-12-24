use crate::{check, draw::Canvas, film, sound};
use serde_json::json;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

struct State {
    path: PathBuf,
    size: Option<(u32, u32)>,
    seen: Mutex<Option<(SystemTime, Arc<Loaded>)>>,
}

struct Loaded {
    film: Option<film::Film>,
    info: String,
}

fn load(s: &State) -> Arc<Loaded> {
    let when = std::fs::metadata(&s.path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut seen = s.seen.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, l)) = seen.as_ref()
        && *t == when {
            return l.clone();
        }
    let version = when.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let list = |p: &[film::Problem]| p.iter().map(|p| json!({"error": p.error, "place": p.place, "text": p.text, "at": p.time.map(|t| t.0)})).collect::<Vec<_>>();
    let made = match film::load(&s.path, s.size) {
        Err(m) => Loaded { film: None, info: json!({"version": version, "problems": [{"error": true, "place": "film", "text": m}]}).to_string() },
        Ok((_, p)) if !p.is_empty() => Loaded { film: None, info: json!({"version": version, "problems": list(&p)}).to_string() },
        Ok((f, _)) => {
            let scenes: Vec<_> = f.scenes.iter().map(|s| json!({"id": s.id, "start": s.start})).collect();
            let info = json!({"version": version, "duration": f.dur, "fps": f.fps, "width": f.w, "height": f.h, "scenes": scenes, "sound": !f.cues.is_empty(), "problems": list(&check::check(&f))}).to_string();
            Loaded { film: Some(f), info }
        }
    };
    let made = Arc::new(made);
    *seen = Some((when, made.clone()));
    made
}

fn send(mut s: &TcpStream, code: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len())?;
    s.write_all(body)
}

fn answer(state: &State, s: TcpStream, port: u16) -> std::io::Result<()> {
    let mut head = BufReader::new(&s).lines();
    let first = head.next().transpose()?.unwrap_or_default();
    let host = head.map_while(Result::ok).take_while(|l| !l.is_empty()).find_map(|l| l.to_ascii_lowercase().strip_prefix("host:").map(|h| h.trim().to_string())).unwrap_or_default();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return send(&s, "403 Forbidden", "text/plain", b"only from this computer");
    }
    let target = first.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let q: HashMap<&str, f64> = query.split('&').filter_map(|p| p.split_once('=')).filter_map(|(k, v)| Some((k, v.parse().ok()?))).collect();
    match path {
        "/" => send(&s, "200 OK", "text/html; charset=utf-8", include_bytes!("preview.html")),
        "/info" => send(&s, "200 OK", "application/json", load(state).info.as_bytes()),
        "/frame" => {
            let l = load(state);
            let Some(f) = &l.film else { return send(&s, "404 Not Found", "text/plain", b"") };
            let t = q.get("t").copied().unwrap_or(0.0).clamp(0.0, f.dur - 0.001);
            let px = Canvas::new(f).average(f, t, 1, 0.0);
            let small = (f.w.max(f.h) as usize).div_ceil(q.get("max").copied().unwrap_or(960.0).clamp(200.0, 4096.0) as usize).max(1);
            let (w, h) = (f.w as usize / small, f.h as usize / small);
            let mut rgb = Vec::with_capacity(w * h * 3);
            for y in 0..h {
                for x in 0..w {
                    for c in 0..3 {
                        let sum: usize = (0..small * small).map(|k| px[((y * small + k / small) * f.w as usize + x * small + k % small) * 4 + c] as usize).sum();
                        rgb.push((sum / (small * small)) as u8);
                    }
                }
            }
            let mut out = vec![];
            let done = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8);
            if done.is_err() {
                return send(&s, "500 Error", "text/plain", b"");
            }
            send(&s, "200 OK", "image/jpeg", &out)
        }
        "/sound" => {
            let l = load(state);
            let home = state.path.parent().unwrap_or(Path::new("")).join(".postyframes");
            let made = l.film.as_ref().filter(|f| !f.cues.is_empty()).and_then(|f| std::fs::create_dir_all(&home).ok().and_then(|_| sound::track(&f.cues, f.loud, f.dur, &home).ok())).and_then(|p| std::fs::read(p).ok());
            match made {
                Some(b) => send(&s, "200 OK", "audio/mp4", &b),
                None => send(&s, "404 Not Found", "text/plain", b""),
            }
        }
        _ => send(&s, "404 Not Found", "text/plain", b""),
    }
}

pub fn serve(path: &str, size: Option<(u32, u32)>) -> Result<bool, String> {
    let (listener, port) = (4700..4720).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p))).ok_or("no free port between 4700 and 4719")?;
    let state = Arc::new(State { path: path.into(), size, seen: Mutex::new(None) });
    println!("Open http://127.0.0.1:{port}  It updates when you save the film. Stop with Ctrl+C");
    for s in listener.incoming().flatten() {
        let state = state.clone();
        std::thread::spawn(move || answer(&state, s, port));
    }
    Ok(true)
}
