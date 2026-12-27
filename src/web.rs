#![allow(dead_code, unused_imports)]
mod alive;
mod artwork;
mod bare;
mod beat;
mod bodies;
mod bounce;
mod carry;
mod cause;
mod check;
mod clear;
mod clip;
mod css;
mod draw;
mod even;
mod expect;
mod face {
    #[derive(Clone, Copy)]
    pub struct Face {
        pub x: f64,
        pub y: f64,
        pub w: f64,
        pub h: f64,
    }
    pub fn main(_: &std::path::Path, _: f64, _: f64) -> Option<Face> {
        None
    }
}
mod figures;
mod film;
mod fonts;
mod formula;
mod gauge;
mod guard;
#[cfg(not(target_arch = "wasm32"))]
mod h264;
#[cfg(target_arch = "wasm32")]
mod h264 {
    use std::path::{Path, PathBuf};
    pub struct Part;
    impl Part {
        pub fn new(_: &Path, _: usize, _: usize, _: f32, _: bool) -> Result<Self, String> {
            Err(String::new())
        }
        pub fn frame(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        pub fn finish(self, _: &Path) -> Result<(), String> {
            Ok(())
        }
    }
    pub fn ready() -> Option<PathBuf> {
        None
    }
    pub fn status() -> String {
        String::new()
    }
    pub fn mp4(_: usize, _: &dyn Fn(usize) -> Result<Vec<u8>, String>, _: (u32, u32, u32), _: &mut dyn std::io::Write) -> Result<(), String> {
        Err(String::new())
    }
}
mod icons;
mod lang;
mod lottie;
mod memo;
mod midway;
mod music;
mod moves;
mod note;
mod parts;
mod outline;
mod over;
mod physics;
mod matter;
mod render;
mod room;
mod using;
mod tidy;
mod reuse;
mod sets;
mod spot;
mod marks;
mod judge;
mod sound;
mod mist;
mod steam;
mod vapor;
mod tags;
mod cues;
mod stuff;
mod foley;
mod spoken;
mod stray;
mod style;
mod lens;
mod light;
mod tell;
mod tree;
mod truth;
mod turn;
mod things;
mod track;
mod pulse;
mod ramp;
mod travel;
mod trim;
mod zones;
mod scenery;
mod script;
mod vector;
mod voice;
mod model;
mod objects;
mod known;
mod silent;
mod world;
mod rules;
mod kinds;
mod exact;
mod short;
mod calc;
mod sides;
mod sheet;

use std::cell::RefCell;

struct Open {
    film: film::Film,
    canvas: draw::Canvas,
    frame: Vec<u8>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn say(text: String) {
    TEXT.with_borrow_mut(|t| *t = text.into_bytes());
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_alloc(len: usize) -> *mut u8 {
    let mut room = Vec::<u8>::with_capacity(len.max(1));
    let at = room.as_mut_ptr();
    std::mem::forget(room);
    at
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_free(at: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(at, 0, len.max(1)) });
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_text() -> *const u8 {
    TEXT.with_borrow(|t| t.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_text_len() -> usize {
    TEXT.with_borrow(|t| t.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_load(at: *const u8, len: usize) -> i32 {
    let src = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(at, len) }).into_owned();
    film::GIVEN.with_borrow_mut(|g| {
        g.get_or_insert_default();
    });
    sound::TOLD.with_borrow_mut(|t| {
        t.get_or_insert_default();
    });
    match film::read(&src, std::path::Path::new("film.html")) {
        Err(m) => {
            say(m);
            0
        }
        Ok((_, bad)) if !bad.is_empty() => {
            say(bad.iter().map(|p| format!("{} [{}] {}", p.code, p.place, p.text)).collect::<Vec<_>>().join("\n"));
            0
        }
        Ok((film, _)) => {
            say(format!("{{\"width\":{},\"height\":{},\"fps\":{},\"duration\":{}}}", film.w, film.h, film.fps, film.dur));
            let canvas = draw::Canvas::new(&film);
            OPEN.with_borrow_mut(|o| *o = Some(Open { film, canvas, frame: vec![] }));
            1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_file(name: *const u8, name_len: usize, at: *const u8, len: usize) {
    let name = String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(name, name_len) }).into_owned();
    let data = unsafe { std::slice::from_raw_parts(at, len) }.to_vec();
    film::GIVEN.with_borrow_mut(|g| {
        g.get_or_insert_default().insert(name, data);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_facts(at: *const u8, len: usize) {
    let list: Vec<serde_json::Value> = serde_json::from_slice(unsafe { std::slice::from_raw_parts(at, len) }).unwrap_or_default();
    sound::TOLD.with_borrow_mut(|t| *t = Some(list.into()));
}

#[unsafe(no_mangle)]
pub extern "C" fn pf_frame(t: f64) -> *const u8 {
    OPEN.with_borrow_mut(|o| {
        let Some(o) = o.as_mut() else { return std::ptr::null() };
        let t = t.clamp(0.0, (o.film.dur - 0.001).max(0.0));
        o.frame = render::over_grey(o.canvas.average(&o.film, t, 1, 0.0));
        o.frame.as_ptr()
    })
}
