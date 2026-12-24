use super::{Air, Bulb, Floor, Lit, Mat, Nook, Pond, Rig, ShadowMap, Sub, V3, View, World};
use std::cell::Cell;
use std::sync::{Arc, Condvar, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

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

static SHARED: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];

fn by_shared() -> bool {
    SHARED[wants_shared() as usize].load(Ordering::SeqCst)
}

static BENDS: AtomicBool = AtomicBool::new(false);

fn wants_shared() -> bool {
    BENDS.load(Ordering::SeqCst) || std::env::var("PF_DRAW").is_ok_and(|v| v == "shared" || v == "race" || v == "race-fails" || v == "chip-hangs" || v.starts_with("chip-breaks"))
}

pub fn suit(bends: bool) {
    let bends = bends && cfg!(feature = "shared");
    if BENDS.swap(bends, Ordering::SeqCst) != bends {
        crate::draw::forget();
    }
}

fn ready() -> bool {
    let _doing = crate::beat::aside("getting the graphics chip ready, only this once");
    if !wants_shared() && metal::ready() {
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

pub(super) fn draw(world: &World, job: &Job) -> Option<Drawn> {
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
    std::env::var("PF_DRAW").is_ok_and(|v| v == "chip" || v == "shared")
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

pub fn able() -> bool {
    let way = &WAY[wants_shared() as usize];
    if way.load(Ordering::Relaxed) == 0 {
        let may = std::env::var("PF_DRAW").map_or(true, |v| v != "processor" && v != "plain");
        let on = may && ready();
        if may && !on {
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
