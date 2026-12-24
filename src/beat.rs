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

fn line() -> String {
    if let Some(a) = ASIDE.lock().ok().and_then(|a| *a) {
        return a.into();
    }
    let Some((what, since)) = DOING.lock().ok().and_then(|d| d.clone()) else { return "starting".into() };
    let (done, had, all) = (DONE.load(Ordering::Relaxed), HAD.load(Ordering::Relaxed), ALL.load(Ordering::Relaxed));
    if all == 0 {
        return what;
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
        loop {
            std::thread::sleep(Duration::from_secs_f64(every));
            if !HUSHED.load(Ordering::Relaxed) {
                eprintln!("{MARK}{} ({:.0} s so far)", line(), begun.elapsed().as_secs_f64());
            }
        }
    });
}
