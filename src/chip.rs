use super::{Air, Bulb, Floor, Lit, Nook, Pond, Rig, ShadowMap, Sub, V3, View, World};
use std::cell::Cell;
use std::sync::{Arc, Condvar, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub(super) struct Job<'a> {
    pub deep: bool,
    pub ss: usize,
    pub pond: Option<&'a Pond>,
    pub fill: V3,
    pub t: f64,
    pub w: usize,
    pub h: usize,
    pub view: &'a View,
    pub tris: &'a [Lit],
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

pub(super) use metal::{Skins, draw};
#[cfg(test)]
pub use metal::held;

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

static WAY: AtomicU8 = AtomicU8::new(0);

pub fn asked() -> bool {
    std::env::var("PF_DRAW").is_ok_and(|v| v == "chip")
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
    let (sheets, one) = metal::size(px, aa);
    let slots = (most.saturating_sub(sheets) / one.max(1)).clamp(1, metal::SLOTS);
    metal::share(slots);
    skins + sheets + slots * one + 16 * MB
}

pub fn able() -> bool {
    if WAY.load(Ordering::Relaxed) == 0 {
        let on = std::env::var("PF_DRAW").map_or(true, |v| v != "processor" && v != "plain") && metal::ready();
        let _ = WAY.compare_exchange(0, 1 + on as u8, Ordering::Relaxed, Ordering::Relaxed);
    }
    WAY.load(Ordering::Relaxed) == 2
}

pub fn off() {
    WAY.store(1, Ordering::SeqCst);
    crate::draw::forget();
}
