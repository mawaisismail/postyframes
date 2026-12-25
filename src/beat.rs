use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub const MARK: &str = "Still working: ";
const EVERY: f64 = 15.0;

static DOING: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static DONE: AtomicUsize = AtomicUsize::new(0);
static HAD: AtomicUsize = AtomicUsize::new(0);
static ALL: AtomicUsize = AtomicUsize::new(0);

pub fn now(what: impl Into<String>) {
    count(what, 0, 0);
}

pub fn count(what: impl Into<String>, had: usize, all: usize) {
    if let Ok(mut d) = DOING.lock() {
        DONE.store(had, Ordering::Relaxed);
        HAD.store(had, Ordering::Relaxed);
        ALL.store(all, Ordering::Relaxed);
        *d = Some((what.into(), Instant::now()));
    }
}

pub fn more(n: usize) {
    DONE.fetch_add(n, Ordering::Relaxed);
}

static ASIDE: Mutex<Option<&str>> = Mutex::new(None);

pub struct Aside;

pub fn aside(what: &'static str) -> Aside {
    if let Ok(mut a) = ASIDE.lock() {
        *a = Some(what);
    }
    Aside
}

impl Drop for Aside {
    fn drop(&mut self) {
        if let Ok(mut a) = ASIDE.lock() {
            *a = None;
        }
    }
}

struct Coming {
    file: std::path::PathBuf,
    size: u64,
    from: String,
    since: Instant,
    had: u64,
}

static COMING: Mutex<Option<Coming>> = Mutex::new(None);

pub fn coming(file: &std::path::Path, size: u64, url: &str) -> Arriving {
    if let Ok(mut c) = COMING.lock() {
        let from = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("the network").to_string();
        *c = Some(Coming { file: file.to_path_buf(), size, from, since: Instant::now(), had: std::fs::metadata(file).map_or(0, |m| m.len()) });
    }
    Arriving
}

pub struct Arriving;

impl Drop for Arriving {
    fn drop(&mut self) {
        if let Ok(mut c) = COMING.lock() {
            *c = None;
        }
    }
}

fn arrived(got: u64, had: u64, size: u64, spent: f64, from: &str) -> String {
    if got <= had {
        return if had == 0 { format!(". Nothing has arrived from {from} yet") } else { format!(". {:.1} of {:.1} MB were here already, nothing new has arrived from {from} yet", had as f64 / 1e6, size as f64 / 1e6) };
    }
    let pace = (got - had) as f64 / spent.max(0.1);
    format!(". {:.1} of {:.1} MB have arrived from {from}, {:.0} KB a second, about {:.0} s left", got as f64 / 1e6, size as f64 / 1e6, pace / 1e3, (size.saturating_sub(got) as f64 / pace).ceil())
}

const STILL: f64 = 180.0;

#[cfg(unix)]
fn spent() -> Option<f64> {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    let whole = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    (unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) } == 0).then(|| whole(u.ru_utime) + whole(u.ru_stime))
}

#[cfg(not(unix))]
fn spent() -> Option<f64> {
    None
}

struct Quiet {
    done: usize,
    since: Instant,
    work: Option<f64>,
}

impl Quiet {
    fn new(done: usize) -> Quiet {
        Quiet { done, since: Instant::now(), work: spent() }
    }
}

fn quiet(long: f64, work: Option<f64>) -> Option<String> {
    if long < STILL {
        return None;
    }
    let text = format!(", but no frame has been finished for {:.0} min", (long / 60.0).floor());
    Some(match work {
        Some(w) if w < long * 0.02 => text + " and the processor is idle, so this seems to be stuck. Stop it and run the same command again: the finished seconds are kept",
        _ => text,
    })
}

fn line(last: &mut Quiet) -> String {
    if let Some(a) = ASIDE.lock().ok().and_then(|a| *a) {
        return a.into();
    }
    let Some((what, since)) = DOING.lock().ok().and_then(|d| d.clone()) else { return "starting".into() };
    let (done, had, all) = (DONE.load(Ordering::Relaxed), HAD.load(Ordering::Relaxed), ALL.load(Ordering::Relaxed));
    if all == 0 {
        *last = Quiet::new(0);
        let more = COMING.lock().ok().and_then(|c| c.as_ref().map(|c| arrived(std::fs::metadata(&c.file).map_or(0, |m| m.len()), c.had, c.size, c.since.elapsed().as_secs_f64(), &c.from)));
        return what + &more.unwrap_or_default();
    }
    if done != last.done || done >= all {
        *last = Quiet::new(done);
    }
    if let Some(q) = quiet(last.since.elapsed().as_secs_f64(), spent().zip(last.work).map(|(a, b)| a - b)) {
        return format!("{what}, {done} of {all} frames{q}");
    }
    let left = if done > had && done < all { format!(", about {:.0} s left", (since.elapsed().as_secs_f64() / (done - had) as f64 * (all - done) as f64).ceil()) } else { String::new() };
    format!("{what}, {done} of {all} frames{left}")
}

static HUSHED: AtomicBool = AtomicBool::new(false);

pub fn hush() {
    HUSHED.store(true, Ordering::Relaxed);
}

pub fn speak() {
    HUSHED.store(false, Ordering::Relaxed);
}

pub fn start() {
    let every = std::env::var("PF_BEAT").ok().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v >= 0.1).unwrap_or(EVERY);
    let begun = Instant::now();
    std::thread::spawn(move || {
        let mut last = Quiet::new(0);
        loop {
            std::thread::sleep(Duration::from_secs_f64(every));
            if !HUSHED.load(Ordering::Relaxed) {
                eprintln!("{MARK}{} ({:.0} s so far)", line(&mut last), begun.elapsed().as_secs_f64());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_render_that_stands_still_says_so() {
        assert_eq!(super::quiet(170.0, Some(0.0)), None);
        assert_eq!(super::quiet(400.0, Some(300.0)).unwrap(), ", but no frame has been finished for 6 min");
        assert_eq!(super::quiet(400.0, None).unwrap(), ", but no frame has been finished for 6 min");
        assert!(super::quiet(400.0, Some(1.0)).unwrap().ends_with("the finished seconds are kept"));
    }

    #[test]
    fn a_download_tells_how_far_it_is() {
        assert_eq!(super::arrived(2_000_000, 0, 6_600_000, 40.0, "archive.org"), ". 2.0 of 6.6 MB have arrived from archive.org, 50 KB a second, about 92 s left");
        assert_eq!(super::arrived(0, 0, 6_600_000, 15.0, "archive.org"), ". Nothing has arrived from archive.org yet");
        assert_eq!(super::arrived(3_000_000, 2_000_000, 6_600_000, 10.0, "archive.org"), ". 3.0 of 6.6 MB have arrived from archive.org, 100 KB a second, about 36 s left");
    }
}
