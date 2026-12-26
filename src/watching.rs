use crate::{
    film::{self, Film, Problem},
    review::{self, Fail},
    source::{self, Source},
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    ops::Range,
    path::Path,
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

pub const PORTS: Range<u16> = 4700..4720;
pub const ASKS: &str = "x-postyframes-ask";
const PAGES: usize = 8;
const KEY: usize = 1000;
const RATE: usize = 40;
const FORGET: Duration = Duration::from_secs(120);
const FRESH: f64 = 6.0;
const QUIET: f64 = 60.0;
const PATIENCE: Duration = Duration::from_secs(4);

struct Page {
    id: String,
    t: f64,
    plays: bool,
    key: Option<String>,
    touched: Instant,
    heard: Instant,
}

#[derive(Default)]
struct Seen {
    pages: Vec<Page>,
    second: Option<(Instant, usize)>,
}

#[derive(Default)]
pub struct Pages(Mutex<Seen>);

impl Pages {
    pub fn hear(&self, v: &Value, now: Instant) -> Result<(), Fail> {
        let bad = |m: &str| (400, m.to_string());
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (began, count) = seen.second.filter(|s| now.duration_since(s.0) < Duration::from_secs(1)).unwrap_or((now, 0));
        seen.second = Some((began, count + 1));
        if count >= RATE {
            return Err((429, format!("at most {RATE} messages a second")));
        }
        let id = v["page"].as_str().filter(|p| p.len() == 32 && p.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| bad("the page has no number"))?;
        if v["gone"] == true {
            seen.pages.retain(|p| p.id != id);
            return Ok(());
        }
        let t = v["t"].as_f64().filter(|t| (0.0..1e6).contains(t)).ok_or_else(|| bad("the page has no time"))?;
        let plays = v["plays"].as_bool().ok_or_else(|| bad("the page does not say whether it plays"))?;
        let key = match &v["key"] {
            Value::Null => None,
            Value::String(k) if k.len() <= KEY => Some(k.clone()),
            _ => return Err(bad("the chosen thing can't be read")),
        };
        let old = seen.pages.iter().position(|p| p.id == id).map(|i| seen.pages.remove(i));
        let same = old.filter(|p| p.plays == plays && p.key == key && (plays || p.t == t));
        seen.pages.push(Page { id: id.to_string(), t, plays, key, touched: same.map_or(now, |p| p.touched), heard: now });
        let over = seen.pages.len().saturating_sub(PAGES);
        seen.pages.drain(..over);
        Ok(())
    }

    pub fn told(&self, now: Instant) -> Value {
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        seen.pages.retain(|p| now.duration_since(p.heard) < FORGET);
        let ago = |t: Instant| now.duration_since(t).as_secs_f64();
        json!(seen.pages.iter().map(|p| json!({"t": p.t, "plays": p.plays, "key": p.key, "touched": ago(p.touched), "heard": ago(p.heard)})).collect::<Vec<_>>())
    }
}

pub fn mark(film: &Path) -> String {
    let full = std::fs::canonicalize(film).unwrap_or_else(|_| film.to_path_buf());
    format!("{:016x}", film::hash(full.as_os_str().as_encoded_bytes()))
}

fn ask(port: u16, film: &str) -> Option<Value> {
    let at = SocketAddr::from(([127, 0, 0, 1], port));
    if TcpListener::bind(at).is_ok() {
        return None;
    }
    let mut s = TcpStream::connect_timeout(&at, PATIENCE).ok()?;
    s.set_read_timeout(Some(PATIENCE)).ok()?;
    s.set_write_timeout(Some(PATIENCE)).ok()?;
    s.write_all(format!("GET /here?film={film} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{ASKS}: 1\r\nConnection: close\r\n\r\n").as_bytes()).ok()?;
    let mut out = vec![];
    s.take(1 << 16).read_to_end(&mut out).ok()?;
    let text = String::from_utf8(out).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let v: Value = head.starts_with("HTTP/1.1 200 ").then(|| serde_json::from_str(body).ok())??;
    v["pages"].is_array().then_some(v)
}

struct Found {
    port: u16,
    size: Option<(u32, u32)>,
    pages: Vec<Value>,
}

fn find(film: &Path) -> Option<Found> {
    let film = mark(film);
    let (tell, hear) = mpsc::channel();
    for port in PORTS {
        let (tell, film) = (tell.clone(), film.clone());
        std::thread::spawn(move || ask(port, &film).map(|v| tell.send((port, v))));
    }
    drop(tell);
    let end = Instant::now() + PATIENCE;
    let mut all: Vec<Found> = vec![];
    while let Ok((port, v)) = hear.recv_timeout(end.saturating_duration_since(Instant::now())) {
        let side = |i: usize| v["size"][i].as_u64().and_then(|n| u32::try_from(n).ok());
        all.push(Found { port, size: side(0).zip(side(1)), pages: v["pages"].as_array().cloned().unwrap_or_default() });
    }
    let last = |f: &Found| f.pages.iter().filter_map(|p| p["touched"].as_f64()).fold(f64::INFINITY, f64::min);
    all.sort_by(|a, b| last(a).total_cmp(&last(b)).then(a.port.cmp(&b.port)));
    let mut all = all.into_iter();
    let mut first = all.next()?;
    first.pages.extend(all.flat_map(|f| f.pages));
    first.pages.sort_by(|a, b| a["touched"].as_f64().unwrap_or(0.0).total_cmp(&b["touched"].as_f64().unwrap_or(0.0)));
    Some(first)
}

fn long(s: f64) -> String {
    match s {
        s if s < 9.95 => format!("{s:.1} s"),
        s if s < 90.0 => format!("{s:.0} s"),
        s => format!("{:.0} min", s / 60.0),
    }
}

fn old(plays: bool, touched: f64, heard: f64) -> Option<String> {
    if heard > FRESH {
        return Some(format!("The page was last heard {} ago", long(heard)));
    }
    (!plays && touched > QUIET).then(|| format!("Nothing was touched for {}", long(touched)))
}

fn facts(path: &Path, found: &Found) -> Vec<Value> {
    let film: Option<Film> = film::load(path, found.size).ok().filter(|f: &(Film, Vec<Problem>)| f.1.iter().all(|p| !p.error) && !f.0.scenes.is_empty()).map(|f| f.0);
    let lines = film.as_ref().filter(|_| found.pages.iter().any(|p| p["key"].is_string())).and_then(|f| {
        let src = Source::read(source::gather(path).ok()?);
        let trace = src.trace(f, path, found.size);
        Some((src, trace))
    });
    found.pages.iter().map(|p| {
        let n = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let plays = p["plays"] == true;
        let old = old(plays, n("touched"), n("heard"));
        let mut v = json!({"at": (n("t") * 100.0).round() / 100.0, "plays": plays, "touched_ago": (n("touched") * 10.0).round() / 10.0, "heard_ago": (n("heard") * 10.0).round() / 10.0, "now": old.is_none(), "chosen": null});
        if let Some(m) = old {
            v["old"] = json!(m);
        }
        if let Some(f) = &film {
            v["scene"] = json!(f.scenes[review::scene_at(f, n("t"))].id);
        }
        if let Some(key) = p["key"].as_str() {
            v["chosen"] = match &film {
                None => json!({"error": "The film can't be read now, so the chosen thing has no name"}),
                Some(f) => match review::spots(f, n("t").clamp(0.0, f.dur - 0.001)).iter().find(|s| s.key == key) {
                    None => json!({"error": "The chosen thing is not in the film at this second any more"}),
                    Some(s) => {
                        let mut v = json!({"thing": review::thing(s), "values": review::values(f, s)});
                        let (at, piece) = s.origin();
                        if let Some(l) = lines.as_ref().and_then(|(src, trace)| trace.of(f, at, piece).map(|t| src.spot(t))) {
                            v["place"] = json!(l);
                        }
                        v
                    }
                },
            };
        }
        v
    }).collect()
}

fn stands(p: &Value) -> String {
    let scene = p["scene"].as_str().map_or(String::new(), |s| format!(", scene {}", review::line(s, 40)));
    let at = p["at"].as_f64().unwrap_or(0.0);
    if p["plays"] == true { format!("plays, at {at:.2} s{scene}") } else { format!("stands at {at:.2} s{scene}, paused, last touched {} ago", long(p["touched_ago"].as_f64().unwrap_or(0.0))) }
}

fn chosen(p: &Value) -> String {
    let c = &p["chosen"];
    if let Some(m) = c["error"].as_str() {
        return m.to_string();
    }
    if !c.is_object() {
        return "Nothing is chosen".into();
    }
    let place = c["place"].as_str().map(str::to_string);
    format!("Chosen: {}", std::iter::once(review::called(&c["thing"])).chain(review::told(&c["values"])).chain(place).collect::<Vec<_>>().join(", "))
}

fn lines(found: &Found, all: &[Value], file: &str) -> Vec<String> {
    let Some(p) = all.first() else {
        return vec![format!("The preview of {file} runs, but no page shows it. A person opens http://127.0.0.1:{}, or loads the page again", found.port)];
    };
    let mut out = vec![];
    if let Some(m) = p["old"].as_str() {
        out.push(format!("OLD: {m}. This is where the person was, do not take it as now: ask them"));
    }
    out.push(format!("In the preview the film {}", stands(p)));
    if p["plays"] != true {
        out.push(chosen(p));
    }
    if all.len() > 1 {
        out.push(format!("{} pages are open, this is the one touched last. The others:", all.len()));
        out.extend(all[1..].iter().map(|p| format!("  {}{}{}", stands(p), if p["plays"] == true { String::new() } else { format!(". {}", chosen(p)) }, p["old"].as_str().map_or(String::new(), |m| format!(". OLD: {m}")))));
    }
    out
}

fn whole(all: &[Value]) -> Value {
    json!({"open": true, "pages": all})
}

pub fn beside(path: &Path) -> (Value, Vec<String>) {
    let Some(found) = find(path) else { return (json!({"open": false}), vec![]) };
    let all = facts(path, &found);
    let text = if all.is_empty() { vec![] } else { lines(&found, &all, &path.display().to_string()) };
    (whole(&all), text)
}

pub fn run(file: &str, as_json: bool) -> Result<bool, String> {
    let path = Path::new(file);
    if !path.is_file() {
        return Err(format!("can't read {file}"));
    }
    let Some(found) = find(path) else {
        println!("{}", if as_json { json!({"open": false}).to_string() } else { format!("No preview of {file} is open. A person opens it with: postyframes preview {file}") });
        return Ok(true);
    };
    let all = facts(path, &found);
    println!("{}", if as_json { whole(&all).to_string() } else { lines(&found, &all, file).join("\n") });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(p: &Pages, id: usize, t: f64, now: Instant) -> Result<(), Fail> {
        p.hear(&json!({"page": format!("{id:032x}"), "t": t, "plays": false, "key": null}), now)
    }

    #[test]
    fn a_preview_keeps_few_pages_for_a_short_time() {
        let (p, start) = (Pages::default(), Instant::now());
        let after = |s: f64| start + Duration::from_secs_f64(s);
        for i in 0..12 {
            say(&p, i, i as f64, start).unwrap();
        }
        let times = |v: Value| v.as_array().unwrap().iter().map(|p| p["t"].as_f64().unwrap()).collect::<Vec<_>>();
        assert_eq!(times(p.told(start)), [4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0]);
        say(&p, 5, 5.0, after(50.0)).unwrap();
        say(&p, 6, 1.0, after(50.0)).unwrap();
        let now = p.told(after(60.0));
        assert_eq!((now[6]["touched"].as_f64(), now[6]["heard"].as_f64()), (Some(60.0), Some(10.0)), "a sign of life is no touch: {now}");
        assert_eq!((now[7]["touched"].as_f64(), now[7]["heard"].as_f64()), (Some(10.0), Some(10.0)), "{now}");
        assert_eq!(times(p.told(after(130.0))), [5.0, 1.0]);
        assert_eq!(p.told(after(200.0)), json!([]));
    }

    #[test]
    fn two_pages_touched_shortly_one_after_the_other_keep_their_order() {
        let (p, start) = (Pages::default(), Instant::now());
        say(&p, 1, 1.0, start).unwrap();
        say(&p, 2, 2.0, start + Duration::from_millis(20)).unwrap();
        let now = p.told(start + Duration::from_millis(40));
        assert!(now[0]["touched"].as_f64() > now[1]["touched"].as_f64(), "{now}");
    }

    #[test]
    fn a_preview_that_answers_late_is_found() {
        let film = std::env::temp_dir().join(format!("pf-late-{}.html", std::process::id()));
        std::fs::write(&film, "<film></film>").unwrap();
        let (door, port) = PORTS.into_iter().find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p))).unwrap();
        let asked = format!("film={} ", mark(&film));
        std::thread::spawn(move || {
            for mut s in door.incoming().flatten() {
                let mut got = [0; 1024];
                let n = s.read(&mut got).unwrap_or(0);
                if String::from_utf8_lossy(&got[..n]).contains(&asked) {
                    std::thread::sleep(Duration::from_millis(1500));
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\n\r\n{\"size\": null, \"pages\": []}");
                }
            }
        });
        assert_eq!(find(&film).map(|f| f.port), Some(port));
        let _ = std::fs::remove_file(film);
    }

    #[test]
    fn a_flood_of_messages_is_stopped() {
        let (p, start) = (Pages::default(), Instant::now());
        for i in 0..RATE {
            say(&p, 1, i as f64, start).unwrap();
        }
        assert_eq!(say(&p, 1, 99.0, start).unwrap_err().0, 429);
        assert_eq!(p.told(start)[0]["t"], (RATE - 1) as f64);
        say(&p, 1, 99.0, start + Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn what_a_page_says_is_checked() {
        let (p, now) = (Pages::default(), Instant::now());
        let id = "0123456789abcdef0123456789abcdef";
        for v in [
            json!({"t": 1.0, "plays": false}),
            json!({"page": "x", "t": 1.0, "plays": false}),
            json!({"page": id, "plays": false}),
            json!({"page": id, "t": -1.0, "plays": false}),
            json!({"page": id, "t": 1.0}),
            json!({"page": id, "t": 1.0, "plays": false, "key": 3}),
            json!({"page": id, "t": 1.0, "plays": false, "key": "x".repeat(KEY + 1)}),
            json!([]),
        ] {
            assert_eq!(p.hear(&v, now).unwrap_err().0, 400, "{v}");
        }
        assert_eq!(p.told(now), json!([]));
    }

    #[test]
    fn an_old_answer_says_so() {
        assert_eq!(old(false, 4.0, 1.0), None);
        assert_eq!(old(true, 300.0, 0.3), None);
        assert!(old(true, 300.0, 40.0).unwrap().contains("last heard 40 s ago"));
        assert!(old(false, 300.0, 1.0).unwrap().contains("Nothing was touched for 5 min"));
    }
}
