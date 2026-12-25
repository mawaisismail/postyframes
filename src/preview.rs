use crate::{
    check,
    draw::Canvas,
    film,
    net::{Ask, answer, answer_with},
    review,
    serve::equal,
    sound,
};
use serde_json::{Value, json};
use std::{
    io::{BufReader, Read},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

const MOST: u64 = 8192;

struct State {
    path: PathBuf,
    size: Option<(u32, u32)>,
    seen: Mutex<Option<([SystemTime; 2], Arc<Loaded>)>>,
    told: Mutex<Option<(u64, Arc<String>)>>,
    token: String,
    nonce: String,
}

struct Loaded {
    film: Option<film::Film>,
    info: String,
}

fn load(s: &State) -> Arc<Loaded> {
    let when = [std::fs::metadata(&s.path).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), crate::fonts::when()];
    let mut seen = s.seen.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, l)) = seen.as_ref()
        && *t == when {
            return l.clone();
        }
    let version: u64 = when.iter().map(|w| w.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)).sum();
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

const JSON: &str = "application/json";

fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let key = std::thread::spawn(std::collections::hash_map::RandomState::new).join().unwrap_or_default();
    (0u64..4).map(|i| {
        let mut h = key.build_hasher();
        h.write_u64(i);
        format!("{:016x}", h.finish())
    }).collect()
}

fn no(s: &TcpStream, code: u16, text: &str) -> std::io::Result<()> {
    answer(s, code, JSON, json!({"error": text}).to_string().as_bytes())
}

fn note(state: &State, s: &TcpStream, a: &Ask, r: &mut BufReader<&TcpStream>, host: &str) -> std::io::Result<()> {
    let one = |k: &str| (a.heads.iter().filter(|h| h.0 == k).count() == 1).then(|| a.head(k)).flatten();
    if a.method != "POST" {
        return no(s, 405, "a note is sent with POST");
    }
    if one("origin") != Some(&format!("http://{host}")) {
        return no(s, 403, "only the preview page itself can write a note");
    }
    if !one("x-postyframes-token").is_some_and(|t| equal(t, &state.token)) {
        return no(s, 403, "this page is from an earlier preview. Copy your text, then load the page again");
    }
    if !one("content-type").is_some_and(|k| k == JSON) {
        return no(s, 415, "a note is sent as application/json");
    }
    if a.size > MOST {
        return no(s, 413, &format!("a note is at most {} letters", review::LONG));
    }
    let mut body = vec![0; a.size as usize];
    if r.read_exact(&mut body).is_err() {
        return no(s, 400, "the note is not complete");
    }
    let Ok(v) = serde_json::from_slice::<Value>(&body) else { return no(s, 400, "the note is not JSON") };
    let made = match (v["reopen"].as_u64(), v["remove"].as_u64()) {
        (Some(n), None) => review::reopen(&state.path, n),
        (None, Some(n)) => review::remove(&state.path, n),
        _ => review::add(&state.path, load(state).film.as_ref(), &v),
    };
    match made {
        Ok(n) => answer(s, 200, JSON, json!({"n": n}).to_string().as_bytes()),
        Err((c, m)) => no(s, c, &m),
    }
}

fn notes(state: &State) -> Arc<String> {
    let l = load(state);
    let file = std::fs::read(review::file_of(&state.path)).unwrap_or_default();
    let key = film::hash(&[l.info.as_bytes(), &file].concat());
    let mut told = state.told.lock().unwrap_or_else(|e| e.into_inner());
    if told.as_ref().is_none_or(|t| t.0 != key) {
        *told = Some((key, Arc::new(review::shown(&state.path, l.film.as_ref()).to_string())));
    }
    told.as_ref().map(|t| t.1.clone()).unwrap_or_default()
}

fn things(f: &film::Film, a: &Ask) -> String {
    let n = |k: &str| a.value(k).parse::<f64>().ok().filter(|v| v.is_finite());
    let all = review::spots(f, n("t").unwrap_or(0.0).clamp(0.0, f.dur - 0.001));
    let all = match (n("x"), n("y")) {
        (Some(x), Some(y)) => review::under(f, all, x, y),
        _ => all,
    };
    json!(all.iter().map(|s| json!({"key": s.key, "name": s.human, "box": [s.rect.x0, s.rect.y0, s.rect.width(), s.rect.height()]})).collect::<Vec<_>>()).to_string()
}

fn meet(state: &State, s: &TcpStream, port: u16) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut r = BufReader::new(s);
    let done = match Ask::read(&mut r) {
        Ok(a) => route(state, s, &a, &mut r, port),
        Err((c, m)) => no(s, c, &m),
    };
    let _ = s.shutdown(std::net::Shutdown::Write);
    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = std::io::copy(&mut r.take(1 << 20), &mut std::io::sink());
    done
}

fn route(state: &State, s: &TcpStream, a: &Ask, r: &mut BufReader<&TcpStream>, port: u16) -> std::io::Result<()> {
    let host = a.head("host").unwrap_or("").to_ascii_lowercase();
    if a.heads.iter().filter(|h| h.0 == "host").count() != 1 || host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return answer(s, 403, "text/plain", b"only from this computer");
    }
    if a.path != "/" && a.head("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none") {
        return answer(s, 403, "text/plain", b"only the preview page itself can ask for this");
    }
    if a.path == "/note" {
        return note(state, s, a, r, &host);
    }
    if a.method != "GET" {
        return no(s, 405, "this is only read");
    }
    let q = |k: &str| a.value(k).parse::<f64>().ok().filter(|v| v.is_finite());
    match a.path.as_str() {
        "/" => {
            let page = include_str!("preview.html").replace("PAGE_TOKEN", &state.token);
            let rules = format!("Content-Security-Policy: default-src 'none'; img-src 'self' blob:; media-src 'self'; connect-src 'self'; style-src 'unsafe-inline'; script-src 'nonce-{}'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n", &state.nonce);
            answer_with(s, 200, "text/html; charset=utf-8", &rules, page.replace("PAGE_NONCE", &state.nonce).as_bytes())
        }
        "/info" => answer(s, 200, JSON, load(state).info.as_bytes()),
        "/notes" => answer(s, 200, JSON, notes(state).as_bytes()),
        "/at" => match &load(state).film {
            Some(f) => answer(s, 200, JSON, things(f, a).as_bytes()),
            None => answer(s, 200, JSON, b"[]"),
        },
        "/frame" => {
            let l = load(state);
            let Some(f) = &l.film else { return answer(s, 404, "text/plain", b"") };
            let t = q("t").unwrap_or(0.0).clamp(0.0, f.dur - 0.001);
            let px = Canvas::new(f).average(f, t, 1, 0.0);
            let small = (f.w.max(f.h) as usize).div_ceil(q("max").unwrap_or(960.0).clamp(200.0, 4096.0) as usize).max(1);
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
                return answer(s, 500, "text/plain", b"");
            }
            answer(s, 200, "image/jpeg", &out)
        }
        "/sound" => {
            let l = load(state);
            let home = state.path.parent().unwrap_or(Path::new("")).join(".postyframes");
            let made = l.film.as_ref().filter(|f| !f.cues.is_empty()).and_then(|f| std::fs::create_dir_all(&home).ok().and_then(|_| sound::track(&f.cues, f.loud, f.dur, &home).ok())).and_then(|p| std::fs::read(p).ok());
            match made {
                Some(b) => answer(s, 200, "audio/mp4", &b),
                None => answer(s, 404, "text/plain", b""),
            }
        }
        _ => answer(s, 404, "text/plain", b""),
    }
}

pub fn serve(path: &str, size: Option<(u32, u32)>) -> Result<bool, String> {
    let (listener, port) = (4700..4720).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p))).ok_or("no free port between 4700 and 4719")?;
    let state = Arc::new(State { path: path.into(), size, seen: Mutex::new(None), told: Mutex::new(None), token: token(), nonce: token() });
    println!("Open http://127.0.0.1:{port}  It updates when you save the film. What you type there for the film, `postyframes review {path}` tells. Stop with Ctrl+C");
    for s in listener.incoming().flatten() {
        let state = state.clone();
        std::thread::spawn(move || meet(&state, &s, port));
    }
    Ok(true)
}
