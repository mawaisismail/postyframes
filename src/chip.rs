use super::{Air, Bulb, Floor, Lit, Mat, Nook, Pond, Rig, ShadowMap, Sub, V3, View, World};
use std::cell::Cell;
use std::sync::{Arc, Condvar, Mutex, Once};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

#[cfg_attr(not(all(feature = "shared", not(target_arch = "wasm32"))), allow(dead_code))]
pub(super) struct Job<'a> {
    pub deep: bool,
    pub ss: usize,
    pub pond: Option<&'a Pond>,
    pub fill: V3,
    pub t: f64,
    pub w: usize,
    pub h: usize,
    pub view: &'a View,
    pub lits: &'a super::Lits<'a>,
    pub extra: &'a [Lit],
    pub subs: &'a [Sub],
    pub fades: &'a [f32],
    pub tints: &'a [Option<(V3, usize)>],
    pub loud: &'a [f32],
    pub air: &'a Air,
    pub sides: Option<&'a (Air, Air, f32)>,
    pub rig: &'a Rig,
    pub bright: f32,
    pub faint: f32,
    pub pane: Option<crate::world::window::Cast>,
    pub bands: f32,
    pub floor: Option<&'a Floor>,
    pub soil: Option<V3>,
    pub shadow: Option<&'a Arc<ShadowMap>>,
    pub nook: Option<&'a Arc<Nook>>,
    pub lamps: &'a [Bulb],
    pub glowing: bool,
    pub beams: bool,
    pub lenses: bool,
    pub worn: &'a [Option<Mat>],
    pub glass: Option<Bent>,
}

#[cfg_attr(not(all(feature = "shared", not(target_arch = "wasm32"))), allow(dead_code))]
pub(super) struct Bent {
    pub sides: Vec<[f32; 4]>,
    pub boxes: Vec<[f32; 4]>,
    pub kinds: Vec<[f32; 4]>,
    pub tiny: f32,
    pub small: f32,
    pub busy: bool,
}

pub(super) struct Drawn {
    pub out: Vec<u8>,
    pub kept: Vec<u8>,
    pub halo: Vec<[f32; 3]>,
    pub deep: Vec<f32>,
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
mod metal {
    use super::*;
    #[derive(Default)]
    pub struct Skins;
    pub fn ready() -> bool {
        false
    }
    #[cfg(test)]
    pub fn held() -> usize {
        0
    }
    pub const SLOTS: usize = 2;
    pub fn size(_: usize, _: usize) -> (usize, usize) {
        (0, 0)
    }
    pub fn share(_: usize) {}
    pub fn prepare() {}
    pub(in super::super) fn draw(_: &World, _: &Job) -> Option<Drawn> {
        None
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "metal.rs"]
mod metal;

#[cfg(all(feature = "shared", not(target_arch = "wasm32")))]
#[path = "chipdata.rs"]
mod chipdata;

#[cfg(all(feature = "shared", not(target_arch = "wasm32")))]
#[path = "shared.rs"]
mod shared;

#[cfg(not(all(feature = "shared", not(target_arch = "wasm32"))))]
mod shared {
    use super::*;
    #[derive(Default)]
    pub struct Skins;
    pub fn ready() -> bool {
        false
    }
    pub fn told() -> Result<String, String> {
        Err("this build holds no shared way to the graphics chip".into())
    }
    pub fn broken() -> bool {
        false
    }
    pub fn separate() -> bool {
        false
    }
    pub fn settled() -> Option<bool> {
        None
    }
    pub fn settle(_: bool) {}
    pub fn spent() -> [f64; 3] {
        [0.0; 3]
    }
    pub const SLOTS: usize = 2;
    pub fn size(_: usize, _: usize) -> (usize, usize) {
        (0, 0)
    }
    pub fn share(_: usize) {}
    pub fn held() -> [usize; 2] {
        [0; 2]
    }
    pub(in super::super) fn draw(_: &World, _: &Job) -> Option<Drawn> {
        None
    }
}

#[cfg_attr(not(all(feature = "shared", not(target_arch = "wasm32"))), allow(dead_code))]
#[derive(Default)]
pub(super) struct Skins {
    metal: metal::Skins,
    shared: shared::Skins,
}

pub(super) static STARTS: AtomicUsize = AtomicUsize::new(0);

pub fn starts() -> usize {
    STARTS.load(Ordering::SeqCst)
}

static SHARED: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];

fn by_shared() -> bool {
    SHARED[wants_shared() as usize].load(Ordering::SeqCst)
}

static BENDS: AtomicBool = AtomicBool::new(false);

fn wants_shared() -> bool {
    BENDS.load(Ordering::SeqCst) || std::env::var("PF_DRAW").is_ok_and(|v| v.starts_with("shared") || v == "race" || v == "race-fails" || v.starts_with("chip-hangs") || v.starts_with("chip-breaks"))
}

pub fn suit(bends: bool) {
    let bends = bends && cfg!(feature = "shared");
    if BENDS.swap(bends, Ordering::SeqCst) != bends {
        crate::draw::forget();
    }
}

fn ready() -> bool {
    if OURS.load(Ordering::SeqCst) {
        crate::guard::late();
    }
    crate::guard::write("chip");
    let _doing = crate::beat::aside("getting the graphics chip ready, only this once");
    let metal = cfg!(all(target_os = "macos", target_arch = "aarch64")) && !wants_shared();
    STARTS.fetch_add(metal as usize, Ordering::SeqCst);
    if metal && metal::ready() {
        SHARED[0].store(false, Ordering::SeqCst);
        return true;
    }
    let is = shared::ready();
    SHARED[wants_shared() as usize].store(is, Ordering::SeqCst);
    is
}

static WHY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

static FAULT: AtomicBool = AtomicBool::new(false);

fn because(why: String) {
    if let Ok(mut w) = WHY.lock()
        && w.is_empty()
    {
        *w = why;
    }
}

fn gave_up(why: String) {
    because(why);
    FAULT.store(true, Ordering::SeqCst);
}

pub fn fault() -> Option<String> {
    FAULT.load(Ordering::SeqCst).then(|| format!("The graphics chip stopped: {}. The processor drew the 3D instead: the pictures are right, it only takes longer", why()))
}

pub fn why() -> String {
    WHY.lock().map(|w| w.clone()).unwrap_or_default()
}

pub fn told() -> (&'static str, String) {
    if !on() {
        return ("", shared::told().err().unwrap_or("not used".into()));
    }
    if !by_shared() {
        return ("chip", "Apple chip (Metal, PostyFrames' own way)".into());
    }
    ("shared", shared::told().unwrap_or_else(|e| e))
}

pub fn spent() -> [f64; 3] {
    shared::spent()
}

pub fn stored() -> [usize; 2] {
    if by_shared() { shared::held() } else { [0; 2] }
}

pub(super) const DRAW: u64 = 60;

#[cfg_attr(not(all(feature = "shared", not(target_arch = "wasm32"))), allow(dead_code))]
pub(super) fn patience(usual: u64) -> Duration {
    Duration::from_secs(std::env::var("PF_CHIP_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(usual))
}

pub(super) fn home() -> Option<std::path::PathBuf> {
    if let Ok(d) = std::env::var("PF_CHIP_DIR") {
        return Some(d.into());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(std::path::PathBuf::from(home).join(".postyframes").join("chip"))
}

const DAY: u64 = 86_400;

fn shun_note() -> Option<std::path::PathBuf> {
    Some(home()?.join(format!("crashed-{}.txt", env!("CARGO_PKG_VERSION"))))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn crashes() -> Vec<(u64, String, String)> {
    let text = shun_note().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let read = |l: &str| {
        let mut w = l.splitn(3, ' ');
        Some((w.next()?.parse::<u64>().ok()?, w.next()?.to_string(), w.next()?.to_string()))
    };
    text.lines().filter_map(read).filter(|c| now().saturating_sub(c.0) < DAY).collect()
}

fn this_film() -> String {
    format!("{:016x}", crate::guard::film())
}

pub fn shun(why: &str) {
    let all = crashes().into_iter().filter(|c| c.1 != this_film()).chain([(now(), this_film(), why.replace('\n', " "))]);
    let text: String = all.map(|(at, film, why)| format!("{at} {film} {why}\n")).collect();
    if let Some(p) = shun_note() {
        let part = p.with_extension(format!("{}.part", std::process::id()));
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&part, text).and_then(|_| std::fs::rename(&part, &p));
    }
}

fn shunned() -> Option<String> {
    if asked() || !OURS.load(Ordering::SeqCst) {
        return None;
    }
    let all = crashes();
    let back = "The chip is used again a day later, or at once with PF_DRAW=chip";
    if let Some(c) = all.iter().find(|c| c.1 == this_film()) {
        return Some(format!("the graphics chip stopped in this film less than a day ago, {}. {back}", c.2));
    }
    all.get(1).map(|c| format!("the graphics chip stopped in two films within a day, {}. {back}", c.2))
}

pub fn fell(why: String) {
    gave_up(why);
}

static GOING: AtomicUsize = AtomicUsize::new(0);
static GIVEN: AtomicUsize = AtomicUsize::new(0);
static STILL: AtomicU64 = AtomicU64::new(0);
static OUT: AtomicU64 = AtomicU64::new(0);
static WATCH: Once = Once::new();
const TICK: u64 = 250;

pub(super) fn moved() {
    STILL.store(0, Ordering::SeqCst);
}

fn forced(end: &str) -> bool {
    std::env::var("PF_DRAW").is_ok_and(|v| (v.starts_with("chip-") || v.starts_with("shared-")) && v.ends_with(end))
}

fn watch() {
    let (given, going) = if forced("-freezes") { (5, 600) } else if forced("-slow") { (30, 600) } else { (patience(DRAW).as_secs() * 2, patience(DRAW).as_secs() * 10) };
    let over = |count: &AtomicUsize, still: &AtomicU64, most: u64| {
        if count.load(Ordering::SeqCst) == 0 {
            still.store(0, Ordering::SeqCst);
            return false;
        }
        still.fetch_add(TICK, Ordering::SeqCst) >= most * 1000
    };
    loop {
        std::thread::sleep(Duration::from_millis(TICK));
        if over(&GIVEN, &OUT, given) {
            crate::guard::froze(&format!("it did not finish a picture within {given} s"));
        }
        if over(&GOING, &STILL, going) {
            crate::guard::froze(&format!("its driver did not come back within {going} s"));
        }
    }
}

struct Going;

impl Going {
    fn new() -> Going {
        if crate::guard::watched() {
            WATCH.call_once(|| {
                std::thread::spawn(watch);
            });
        }
        GOING.fetch_add(1, Ordering::SeqCst);
        Going
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        moved();
        GOING.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(super) struct Given;

pub(super) fn given(t: f64) -> Given {
    GIVEN.fetch_add(1, Ordering::SeqCst);
    if t > 1.5 && forced("-crashes") {
        std::process::abort();
    }
    if t > 1.5 && forced("-freezes") {
        std::thread::sleep(Duration::from_secs(DAY));
    }
    if t > 1.5 && forced("-slow") {
        std::thread::sleep(Duration::from_millis(100));
    }
    Given
}

impl Drop for Given {
    fn drop(&mut self) {
        OUT.store(0, Ordering::SeqCst);
        GIVEN.fetch_sub(1, Ordering::SeqCst);
    }
}

fn linger(t: f64) {
    static ONCE: AtomicBool = AtomicBool::new(true);
    if t > 1.5 && forced("-slow") && ONCE.swap(false, Ordering::SeqCst) {
        std::thread::sleep(Duration::from_secs(33));
    }
}

pub(super) const RARE: [u32; 3] = [16 | 32 | 64 | 256 | 512 | 2048 | 4096 | 32768, 2, 1 | 2];

pub fn everyday(world: &World) -> bool {
    let thing = |th: &super::Thing| th.soft || th.mirror || th.flame.is_some() || th.sea.is_some() || th.tint.is_some() || th.surface.as_ref().is_some_and(|s| s.snow.is_some()) || th.pool > 0 || th.night;
    let sky = world.air.air.zenith.is_some() || world.moods.iter().any(|m| m.2.air.zenith.is_some());
    !sky && !world.things.iter().any(thing) && world.lamps.iter().all(|l| l.cone.is_none())
}

pub fn prepare() {
    if USED.load(Ordering::Relaxed) && tag() == "chip" && able() && !by_shared() {
        std::thread::spawn(metal::prepare);
    }
}

#[cfg(test)]
thread_local!(pub static BY: Cell<&'static str> = const { Cell::new("nobody") });

pub(super) fn draw(world: &World, job: &Job) -> Option<Drawn> {
    #[cfg(test)]
    BY.set("the shared way");
    let _going = Going::new();
    linger(job.t);
    let made = if by_shared() { shared::draw(world, job) } else { metal::draw(world, job) };
    if made.is_none() {
        gave_up("it gave no picture for this film".into());
    }
    made
}

pub fn tag() -> &'static str {
    if wants_shared() || !cfg!(all(target_os = "macos", target_arch = "aarch64")) { "shared" } else { "chip" }
}

pub fn draws(glass: bool, live: bool) -> bool {
    !glass && !live || tag() == "shared"
}

#[cfg(test)]
pub fn held() -> usize {
    if by_shared() { shared::held()[0] } else { metal::held() }
}

static TURNS: Mutex<usize> = Mutex::new(usize::MAX);
static LEFT: Condvar = Condvar::new();

thread_local! {
    static INSIDE: Cell<usize> = const { Cell::new(0) };
}

pub fn pass() {
    INSIDE.set(INSIDE.get() + 1);
}

pub fn turns(n: usize) {
    *TURNS.lock().unwrap_or_else(|e| e.into_inner()) = n;
}

pub fn at_once(cores: usize, memory: usize) -> usize {
    if memory / MB >= 16384 { cores.clamp(2, 10) } else { (cores * 2).div_ceil(3).clamp(2, 6) }
}

#[cfg(test)]
#[test]
fn more_is_drawn_at_once_where_there_is_memory() {
    assert_eq!([(9, 64), (16, 16), (1, 16), (9, 8), (16, 8), (1, 8)].map(|(c, g)| at_once(c, g * 1024 * MB)), [9, 10, 2, 6, 6, 2]);
}

pub(super) struct Turn(());

impl Turn {
    pub fn take() -> Turn {
        if INSIDE.get() == 0 {
            let mut left = TURNS.lock().unwrap_or_else(|e| e.into_inner());
            while *left == 0 {
                left = LEFT.wait(left).unwrap_or_else(|e| e.into_inner());
            }
            *left -= 1;
        }
        INSIDE.set(INSIDE.get() + 1);
        Turn(())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        INSIDE.set(INSIDE.get() - 1);
        if INSIDE.get() == 0 {
            let mut left = TURNS.lock().unwrap_or_else(|e| e.into_inner());
            *left = left.saturating_add(1);
            LEFT.notify_one();
        }
    }
}

static WAY: [AtomicU8; 2] = [const { AtomicU8::new(0) }; 2];

pub fn asked() -> bool {
    std::env::var("PF_DRAW").is_ok_and(|v| ["chip", "shared"].contains(&["-crashes", "-freezes", "-slow"].iter().fold(v.as_str(), |v, e| v.strip_suffix(e).unwrap_or(v))))
}

static USED: AtomicBool = AtomicBool::new(true);

pub fn on() -> bool {
    USED.load(Ordering::Relaxed) && able()
}

pub fn choose(yes: bool) {
    if USED.swap(yes, Ordering::SeqCst) != yes {
        crate::draw::forget();
    }
}

const MB: usize = 1 << 20;

pub fn room(px: usize, aa: usize, skins: usize, most: usize) -> usize {
    let shared = tag() == "shared";
    let (sheets, one) = if shared { shared::size(px, aa) } else { metal::size(px, aa) };
    let slots = (most.saturating_sub(sheets) / one.max(1)).clamp(1, if shared { shared::SLOTS } else { metal::SLOTS });
    if shared { shared::share(slots) } else { metal::share(slots) }
    skins + sheets + slots * one + 16 * MB
}

static NEVER: AtomicBool = AtomicBool::new(false);

pub fn never() {
    NEVER.store(true, Ordering::SeqCst);
}

pub fn able() -> bool {
    if NEVER.load(Ordering::Relaxed) {
        return false;
    }
    let way = &WAY[wants_shared() as usize];
    if way.load(Ordering::Relaxed) == 0 {
        let may = std::env::var("PF_DRAW").map_or(true, |v| v != "processor" && v != "plain");
        let shunned = may.then(shunned).flatten();
        let on = may && shunned.is_none() && ready();
        if let Some(why) = shunned {
            because(why);
        } else if may && !on {
            match shared::told() {
                Err(why) if shared::broken() => gave_up(why),
                Err(why) => because(format!("no graphics chip to use here, {why}")),
                Ok(_) => {}
            }
        }
        let _ = way.compare_exchange(0, 1 + on as u8, Ordering::Relaxed, Ordering::Relaxed);
    }
    way.load(Ordering::Relaxed) == 2
}

pub fn off() {
    WAY[wants_shared() as usize].store(1, Ordering::SeqCst);
    crate::draw::forget();
}

pub static OURS: AtomicBool = AtomicBool::new(false);

pub fn unsure() -> bool {
    by_shared() && !shared::separate() && (!cfg!(all(target_os = "macos", target_arch = "aarch64")) || std::env::var("PF_DRAW").is_ok_and(|v| v == "race" || v == "race-fails"))
}

pub fn settled() -> Option<bool> {
    let quick = shared::settled()?;
    if !quick {
        because("it is faster than the graphics chip of this machine".into());
    }
    Some(quick)
}

pub fn settle(quick: bool) {
    shared::settle(quick);
    settled();
}
