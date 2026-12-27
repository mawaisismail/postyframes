use super::*;
use crate::parts::{attrs, tag_end};
use ego_tree::NodeId;
use std::collections::HashSet;
use vello_cpu::kurbo::{Point, Vec2};

const VERBS: &str = "add #x, remove #x, #x becomes #y, #x becomes the next scene, click #x, tap #x, type #x, mark #x name, unmark #x name, move #x before #y (after, first, last), count #x, look #x, read #x, wait 0.5s, drop #x (it falls in and comes to rest at its place), let #x fall, push #x to #y (it hits #y)";
const GLIDE: Ease = Ease::Bezier(0.3, 0.0, 0.0, 1.0);
const SETTLE: Ease = Ease::Bezier(0.16, 1.0, 0.3, 1.0);
const CURSOR: &str = "<svg id=\"pf-cursor\" decorative viewBox=\"0 0 40 44\" style=\"position: absolute; left: 0px; top: 0px; width: 7.6vmin; z-index: 9999; filter: drop-shadow(0px 0.5vmin 0.9vmin #00000055)\"><path d=\"M5.2 3.6C4 3 2.8 4 3.2 5.3L13.2 37.4C13.7 39 15.8 39.1 16.5 37.6L22 25.8L34.2 21.2C35.8 20.6 35.9 18.5 34.4 17.8Z\" fill=\"#111214\" stroke=\"#ffffff\" stroke-width=\"2.6\" stroke-linejoin=\"round\"/></svg>";
const RING: &str = "<div class=\"pf-ring\" decorative style=\"position: absolute; left: 0px; top: 0px; width: 15vmin; height: 15vmin; border-radius: 50%; border: 0.7vmin solid currentColor; z-index: 9998\"></div>";
const FINGER: &str = "<div class=\"pf-ring\" decorative style=\"position: absolute; left: 0px; top: 0px; width: 11vmin; height: 11vmin; border-radius: 50%; background: #11121466; border: 0.6vmin solid #ffffffcc; z-index: 9998\"></div>";

#[derive(Clone)]
pub struct Snap {
    pub rect: Rect,
    pub style: Style,
    pub glyphs: Option<Vec<Glyphs>>,
    pub steps: Option<Vec<Vec<Glyphs>>>,
}

#[derive(Clone)]
pub struct Shift {
    pub at: f64,
    pub time: f64,
    pub ease: Ease,
    pub to: Snap,
}

#[derive(Clone)]
pub struct Track {
    pub first: Snap,
    pub then: Vec<Shift>,
    pub start: f64,
    pub seen: Vec<(f64, f64, f64)>,
}

#[derive(Clone)]
pub struct Leg {
    pub at: f64,
    pub time: f64,
    pub from: Point,
    pub to: Point,
}

pub struct Told {
    pub from: f64,
    pub to: f64,
    pub line: String,
    pub did: String,
}

fn mix(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

fn tint(a: Color, b: Color, p: f64) -> Color {
    a.lerp_rect(b, p.clamp(0.0, 1.0) as f32)
}

fn clear(c: Color) -> Color {
    c.with_alpha(0.0)
}

fn blend(a: &Style, b: &Style, p: f64, (ra, rb): (Rect, Rect)) -> Style {
    use crate::style::{Fill, Len};
    if p <= 0.0 {
        return a.clone();
    }
    if p >= 1.0 {
        return b.clone();
    }
    let mut s = b.clone();
    s.color = tint(a.color, b.color, p);
    s.fills = match (a.fills.as_slice(), b.fills.as_slice()) {
        ([Fill::Solid(x)], [Fill::Solid(y)]) => vec![Fill::Solid(tint(*x, *y, p))],
        ([], [Fill::Solid(y)]) => vec![Fill::Solid(tint(clear(*y), *y, p))],
        ([Fill::Solid(x)], []) => vec![Fill::Solid(tint(*x, clear(*x), p))],
        (x, y) if x == y => y.to_vec(),
        (x, y) => if p < 0.5 { x.to_vec() } else { y.to_vec() },
    };
    let short = |r: Rect| r.width().min(r.height()) / 2.0;
    s.radius = std::array::from_fn(|i| Len::Px(mix(a.radius[i].of(ra.width()).min(short(ra)), b.radius[i].of(rb.width()).min(short(rb)), p)));
    if a.oval.is_some() || b.oval.is_some() {
        let down = |s: &Style, r: Rect| s.oval.unwrap_or(s.radius).map(|v| v.of(if s.oval.is_some() { r.height() } else { r.width() }).min(short(r)));
        let (x, y) = (down(a, ra), down(b, rb));
        s.oval = Some(std::array::from_fn(|i| Len::Px(mix(x[i], y[i], p))));
    }
    type Shades = [([f64; 4], Color)];
    let cast = |a: &Shades, b: &Shades| (0..a.len().max(b.len())).map(|i| match (a.get(i), b.get(i)) {
        (Some(x), Some(y)) => (std::array::from_fn(|k| mix(x.0[k], y.0[k], p)), tint(x.1, y.1, p)),
        (Some(x), None) => (x.0, tint(x.1, clear(x.1), p)),
        (None, Some(y)) => (y.0, tint(clear(y.1), y.1, p)),
        _ => ([0.0; 4], Color::TRANSPARENT),
    }).collect();
    (s.shadows, s.wells) = (cast(&a.shadows, &b.shadows), cast(&a.wells, &b.wells));
    let edge = |x: (f64, Color), y: (f64, Color)| (mix(x.0, y.0, p), if x.0 <= 0.0 { y.1 } else if y.0 <= 0.0 { x.1 } else { tint(x.1, y.1, p) });
    s.border = edge(a.border, b.border);
    s.edges = std::array::from_fn(|i| edge(a.edges[i], b.edges[i]));
    (s.opacity, s.blur, s.size) = (mix(a.opacity, b.opacity, p), mix(a.blur, b.blur, p), mix(a.size, b.size, p));
    s.clip = a.clip || b.clip;
    s
}

struct Letter {
    at: Point,
    size: f64,
    coords: Vec<i16>,
    fade: f64,
    row: usize,
    said: (u32, u32),
    ink: Rect,
}

struct Word {
    letters: std::ops::Range<usize>,
    from: Rect,
    to: Rect,
    turns: bool,
}

struct Swap {
    fades: Vec<bool>,
    out: f64,
    back: f64,
}

fn letters(g: &[Glyphs]) -> Vec<Letter> {
    g.iter().flat_map(|r| r.glyphs.iter().enumerate().map(|(i, x)| Letter {
        at: Point::new(x.x as f64, x.y as f64),
        size: r.size as f64,
        coords: r.coords.clone(),
        fade: r.fade as f64,
        row: r.row,
        said: r.at.get(i).copied().unwrap_or((0, 0)),
        ink: crate::spot::letter_box(r, i, Affine::IDENTITY).unwrap_or(Rect::ZERO),
    })).collect()
}

fn between(a: Rect, b: Rect, p: f64) -> Rect {
    Rect::new(mix(a.x0, b.x0, p), mix(a.y0, b.y0, p), mix(a.x1, b.x1, p), mix(a.y1, b.y1, p))
}

fn over(a: Rect, b: Rect) -> f64 {
    let (w, h) = (a.x1.min(b.x1) - a.x0.max(b.x0), a.y1.min(b.y1) - a.y0.max(b.y0));
    if w > 0.5 && h > 0.5 { w * h } else { 0.0 }
}

fn said_words(x: &[Letter], y: &[Letter]) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut open = false;
    for i in 0..y.len() {
        if y[i].ink.area() <= 0.0 || x[i].ink.area() <= 0.0 {
            open = false;
            continue;
        }
        let next = i > 0 && x[i].row == x[i - 1].row && y[i].row == y[i - 1].row && (y[i].said.0 <= y[i - 1].said.1 && y[i].said.1 >= y[i - 1].said.0);
        match out.last_mut().filter(|_| open && next) {
            Some(w) => (w.letters.end, w.from, w.to) = (i + 1, w.from.union(x[i].ink), w.to.union(y[i].ink)),
            None => out.push(Word { letters: i..i + 1, from: x[i].ink, to: y[i].ink, turns: x[i].row != y[i].row }),
        }
        open = true;
    }
    out
}

fn ride(r: Rect, home: &Letter, now: Point, size: f64) -> Rect {
    (Affine::translate(now.to_vec2()) * Affine::scale(size / home.size.max(0.01)) * Affine::translate(-home.at.to_vec2())).transform_rect_bbox(r)
}

fn swap(x: &[Letter], y: &[Letter], words: &[Word]) -> Option<Swap> {
    if !words.iter().any(|w| w.turns) {
        return None;
    }
    let cross = |a: &Word, b: &Word| {
        let rest = over(a.from, b.from).max(over(a.to, b.to)) + a.to.area().min(b.to.area()) * 0.01;
        (1..20).any(|n| { let p = n as f64 / 20.0; over(between(a.from, a.to, p), between(b.from, b.to, p)) > rest })
    };
    let n = words.len();
    let mut pairs = vec![];
    for i in (0..n).filter(|i| words[*i].turns) {
        pairs.extend((0..n).filter(|j| *j != i && !(words[*j].turns && *j < i) && cross(&words[i], &words[*j])).map(|j| (i, j)));
    }
    let mut fades = vec![false; n];
    while let Some(w) = (0..n).filter(|i| words[*i].turns && !fades[*i]).map(|i| (i, pairs.iter().filter(|p| (p.0 == i || p.1 == i) && !fades[p.0] && !fades[p.1]).count())).filter(|c| c.1 > 0).max_by_key(|c| c.1) {
        fades[w.0] = true;
    }
    if !fades.contains(&true) {
        return None;
    }
    loop {
        let (mut out, mut back, mut more) = (0.4f64, 0.6f64, None);
        for i in (0..n).filter(|i| fades[*i]) {
            for j in (0..n).filter(|j| !fades[*j]) {
                for k in 1..20 {
                    let p = k as f64 / 20.0;
                    let (now, size) = (x[0].at.lerp(y[0].at, p), mix(x[0].size, y[0].size, p));
                    let other = between(words[j].from, words[j].to, p);
                    let least = words[i].to.area().min(words[j].to.area()) * 0.01;
                    let early = p < out && over(ride(words[i].from, &x[0], now, size), other) > over(words[i].from, words[j].from) + least;
                    let late = p > back && over(ride(words[i].to, &y[0], now, size), other) > over(words[i].to, words[j].to) + least;
                    if (early && p < 0.13 || late && p > 0.87) && words[j].turns {
                        more = Some(j);
                    }
                    if early {
                        out = p;
                    }
                    if late {
                        back = p;
                    }
                }
            }
        }
        match more {
            Some(j) => fades[j] = true,
            None => return Some(Swap { fades, out: out.max(0.1), back: back.min(0.9) }),
        }
    }
}

fn flow(a: &[Glyphs], b: &[Glyphs], p: f64) -> Vec<Glyphs> {
    let count = |g: &[Glyphs]| g.iter().map(|r| r.glyphs.len()).sum::<usize>();
    if p >= 1.0 || count(a) != count(b) || !a.iter().flat_map(|r| &r.glyphs).zip(b.iter().flat_map(|r| &r.glyphs)).all(|(q, r)| q.id == r.id) {
        return b.to_vec();
    }
    let (x, y) = (letters(a), letters(b));
    let mut gone = vec![false; y.len()];
    let plan = if x.iter().zip(&y).any(|(q, r)| q.row != r.row) {
        let words = said_words(&x, &y);
        let plan = swap(&x, &y, &words);
        if let Some(s) = &plan {
            words.iter().zip(&s.fades).filter(|w| *w.1).for_each(|w| gone[w.0.letters.clone()].fill(true));
        }
        plan
    } else {
        None
    };
    let (mut out, mut first) = (vec![], 0);
    for run in b {
        let n = run.glyphs.len();
        let mut from = 0;
        while from < n {
            let fades = gone[first + from];
            let to = (from + 1..n).find(|i| gone[first + i] != fades).unwrap_or(n);
            let mut part = run.clone();
            let mut was = run.rect;
            if to - from < n {
                part.glyphs = run.glyphs[from..to].to_vec();
                part.at = run.at.get(from..to).unwrap_or(&[]).into();
                let ends = (if from == 0 { was.x0 } else { run.glyphs[from].x as f64 }, if to == n { was.x1 } else { run.glyphs[to].x as f64 });
                (was.x0, was.x1) = (ends.0.min(ends.1), ends.0.max(ends.1));
                let cut = |r: Rect| Rect::new(if from == 0 { r.x0 } else { was.x0 }, r.y0, if to == n { r.x1 } else { was.x1 }, r.y1);
                (part.underline, part.struck) = (run.underline.map(cut), run.struck.map(cut));
            }
            let (mut dx, mut dy, mut size) = (0.0, 0.0, run.size as f64);
            let still = plan.as_ref().filter(|_| fades).map(|s| (p < (s.out + s.back) / 2.0, s));
            for (i, g) in part.glyphs.iter_mut().enumerate() {
                let (q, r) = (&x[first + from + i], &y[first + from + i]);
                let at = match still {
                    Some((early, _)) => {
                        let (home, own) = if early { (&x[0], q) } else { (&y[0], r) };
                        let k = mix(x[0].size, y[0].size, p) / home.size.max(0.01);
                        size = own.size * k;
                        x[0].at.lerp(y[0].at, p) + (own.at - home.at) * k
                    }
                    None => {
                        size = mix(q.size, r.size, p);
                        q.at.lerp(r.at, p)
                    }
                };
                (g.x, g.y) = (at.x as f32, at.y as f32);
                (dx, dy) = (dx + at.x - r.at.x, dy + at.y - r.at.y);
                if q.coords.len() == part.coords.len() {
                    part.coords = q.coords.iter().zip(&r.coords).map(|(q, r)| mix(*q as f64, *r as f64, p).round() as i16).collect();
                }
            }
            let old = x[first + from].fade;
            part.fade = match still {
                Some((true, s)) => old * (1.0 - p / s.out).clamp(0.0, 1.0),
                Some((_, s)) => ((p - s.back) / (1.0 - s.back)).clamp(0.0, 1.0),
                None => mix(old, 1.0, p),
            } as f32;
            let k = size / (run.size as f64).max(0.01);
            part.size = size as f32;
            let many = (to - from) as f64;
            part.rect = Rect::from_center_size(was.center() + Vec2::new(dx / many, dy / many), (was.width() * k, was.height() * k));
            let home = part.rect.origin();
            let place = |r: Rect| Rect::new(home.x + (r.x0 - was.x0) * k, home.y + (r.y0 - was.y0) * k, home.x + (r.x1 - was.x0) * k, home.y + (r.y1 - was.y0) * k);
            (part.underline, part.struck, part.ink) = (part.underline.map(place), part.struck.map(place), crate::spot::run_box(&part).unwrap_or(place(part.ink)));
            out.push(part);
            from = to;
        }
        first += n;
    }
    out
}

impl Track {
    pub fn alpha(&self, t: f64) -> f64 {
        let mut v = self.start;
        for (at, time, to) in self.seen.iter().take_while(|s| t >= s.0) {
            v = mix(v, *to, ((t - at) / time.max(1e-6)).clamp(0.0, 1.0));
        }
        v
    }

    pub fn at(&self, t: f64) -> Snap {
        let mut now = self.first.clone();
        for s in self.then.iter().take_while(|s| t >= s.at) {
            let x = ((t - s.at) / s.time.max(1e-6)).clamp(0.0, 1.0);
            let p = s.ease.at(x);
            let (a, b) = (now.rect, s.to.rect);
            let rect = if x >= 1.0 { b } else { Rect::new(mix(a.x0, b.x0, p), mix(a.y0, b.y0, p), mix(a.x1, b.x1, p), mix(a.y1, b.y1, p)) };
            let glyphs = match (&now.glyphs, &s.to.glyphs) {
                (Some(a), Some(b)) => Some(flow(a, b, if x >= 1.0 { 1.0 } else { p })),
                (_, b) => b.clone(),
            };
            now = Snap { rect, style: blend(&now.style, &s.to.style, if x >= 1.0 { 1.0 } else { p }, (a, b)), glyphs, steps: s.to.steps.clone() };
        }
        now
    }
}

pub fn hand(legs: &[Leg], t: f64) -> Point {
    let Some(first) = legs.first() else { return Point::ZERO };
    let mut at = first.from;
    for l in legs.iter().take_while(|l| t >= l.at) {
        let x = ((t - l.at) / l.time.max(1e-6)).clamp(0.0, 1.0);
        let p = x * x * x * (10.0 - 15.0 * x + 6.0 * x * x);
        let d = l.to - l.from;
        let side = Vec2::new(d.y, -d.x) * 0.09 * if d.x < 0.0 { 1.0 } else { -1.0 };
        at = l.from + d * p + side * (std::f64::consts::PI * p).sin();
    }
    at
}

fn block<'a>(src: &'a str, from: usize, tag: &str) -> Option<(usize, usize, &'a str)> {
    let open = src[from..].find(&format!("<{tag}")).map(|i| i + from).filter(|i| src[i + tag.len() + 1..].starts_with(|c: char| c.is_whitespace() || c == '>'))?;
    let body = open + 1 + tag_end(&src[open + 1..])? + 1;
    let close = src[body..].find(&format!("</{tag}>"))? + body;
    Some((open, close + tag.len() + 3, &src[body..close]))
}

fn told(scene: &str) -> Option<(usize, usize, &str)> {
    let mut at = 0;
    loop {
        let own = block(scene, at, "story")?;
        if scene[..own.0].matches("<skin").count() <= scene[..own.0].matches("</skin>").count() {
            return Some(own);
        }
        at = own.1;
    }
}

fn boards(scene: &str) -> String {
    let n = scene.matches("<board").count();
    if n == 0 {
        return scene.to_string();
    }
    let cols = (n as f64).sqrt().ceil() as usize;
    let (mut out, mut rest, mut k) = (String::new(), scene, 0usize);
    while let Some(i) = rest.find("<board") {
        let tail = &rest[i + 6..];
        let Some(end) = tag_end(tail) else { break };
        let given = attrs(tail[..end].trim_end_matches('/'));
        let row = k / cols;
        let col = if row % 2 == 0 { k % cols } else { cols - 1 - k % cols };
        let mut more: Vec<(&&str, &&str)> = given.iter().filter(|a| *a.0 != "style").collect();
        more.sort_unstable();
        let more: String = more.iter().map(|(a, b)| format!(" {a}=\"{b}\"")).collect();
        out += &format!("{}<div data-board{more} style=\"position: absolute; left: {}vw; top: {}vh; width: 100vw; height: 100vh; display: flex; flex-direction: column; justify-content: center; gap: 0.8em; padding: 9vmin; {}\">", &rest[..i], col * 108, row * 108, given.get("style").unwrap_or(&""));
        rest = &tail[end + 1..];
        k += 1;
    }
    (out + rest).replace("</board>", "</div>")
}

pub fn expand(src: &str) -> String {
    if !src.contains("<story") && !src.contains("<board") && !src.contains(" becomes=") {
        return src.to_string();
    }
    let mut count = 0;
    let (mut out, mut at) = (String::with_capacity(src.len() + 1024), 0);
    while let Some((from, to, _)) = block(src, at, "scene") {
        out += &src[at..from];
        let mut scene = boards(&written(&src[from..to], &mut count));
        if let Some((a, _, said)) = told(&scene) {
            let words: Vec<&str> = said.split_whitespace().collect();
            let clicks = words.iter().filter(|w| **w == "click").count();
            let taps = words.iter().filter(|w| **w == "tap").count();
            let more = format!("{}{}{}", RING.repeat(clicks), FINGER.replace("pf-ring", "pf-finger").repeat(taps), if clicks > 0 { CURSOR } else { "" });
            scene.insert_str(a, &more);
        }
        out += &scene;
        at = to;
    }
    out + &src[at..]
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Add(Vec<String>),
    Remove(Vec<String>),
    Become(String, String),
    Leave(String),
    Click(String, bool),
    Type(String),
    Mark(String, String, bool),
    Move(String, String),
    Count(String),
    Look(String),
    Read(String),
    Wait(f64),
    Drop(Vec<String>),
    Fall(Vec<String>),
    Push(String, String),
}

struct Step {
    line: String,
    at: Option<String>,
    long: Option<f64>,
    acts: Vec<Act>,
}

fn steps(text: &str) -> Result<Vec<Step>, String> {
    let mut out = vec![];
    for line in text.split(['\n', ';']).map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()) {
        let (at, rest) = match line.strip_prefix("at ").and_then(|r| r.split_once(": ")) {
            Some((when, rest)) => (Some(when.trim_matches(['"', '\'']).to_string()), rest),
            None => (None, line.as_str()),
        };
        let (rest, long) = match rest.rsplit_once(" for ") {
            Some((a, b)) if seconds(b).is_ok() => (a, seconds(b).ok()),
            _ => (rest, None),
        };
        let mut acts = vec![];
        for part in rest.split(" & ") {
            let w: Vec<&str> = part.split_whitespace().collect();
            let own = |i: usize| w.get(i).map(|s| s.to_string()).unwrap_or_default();
            let named = |s: &str| s.starts_with(['#', '.']);
            acts.push(match w.as_slice() {
                ["add", x @ ..] if !x.is_empty() && x.iter().all(|s| named(s)) => Act::Add(x.iter().map(|s| s.to_string()).collect()),
                ["remove", x @ ..] if !x.is_empty() && x.iter().all(|s| named(s)) => Act::Remove(x.iter().map(|s| s.to_string()).collect()),
                [a, "becomes", "the", "next", "scene"] if named(a) => Act::Leave(own(0)),
                [a, "becomes", b] if named(a) && named(b) => Act::Become(own(0), own(2)),
                [v @ ("click" | "tap"), a] if named(a) => Act::Click(own(1), *v == "tap"),
                ["drop", a, "on", b] if named(a) && named(b) => Act::Drop(vec![own(1)]),
                ["drop", x @ ..] if !x.is_empty() && x.iter().all(|s| named(s)) => Act::Drop(x.iter().map(|s| s.to_string()).collect()),
                ["let", x @ .., "fall"] if !x.is_empty() && x.iter().all(|s| named(s)) => Act::Fall(x.iter().map(|s| s.to_string()).collect()),
                ["push", a, "to", b] if named(a) && named(b) => Act::Push(own(1), own(3)),
                ["type", a] if named(a) => Act::Type(own(1)),
                [v @ ("mark" | "unmark"), a, c] if named(a) => Act::Mark(own(1), c.trim_start_matches('.').to_string(), *v == "mark"),
                ["move", a, "first" | "last"] if named(a) => Act::Move(own(1), own(2)),
                ["move", a, "before" | "after", b] if named(a) && named(b) => Act::Move(own(1), format!("{} {}", w[2], b)),
                ["count", a] if named(a) => Act::Count(own(1)),
                ["look", a] if named(a) || *a == "all" => Act::Look(own(1)),
                ["read", a] if named(a) => Act::Read(own(1)),
                ["wait", s] if seconds(s).is_ok() => Act::Wait(seconds(s).unwrap_or(0.5)),
                _ => return Err(format!("\"{part}\" is not understood. One line is one thing that happens: {VERBS}. Join two that happen together with &")),
            });
        }
        out.push(Step { line, at, long, acts });
    }
    if out.is_empty() { Err(format!("<story> is empty. Write one line for each thing that happens: {VERBS}")) } else { Ok(out) }
}

fn put(d: &mut Html, id: NodeId, name: &str, value: &str) {
    let Some(mut n) = d.tree.get_mut(id) else { return };
    let Dom::Element(e) = n.value() else { return };
    let mut q = e.name.clone();
    (q.prefix, q.ns, q.local) = (None, "".into(), name.into());
    match e.attrs.iter_mut().find(|a| *a.0.local == *name) {
        Some(a) => a.1 = value.into(),
        None => {
            let i = e.attrs.partition_point(|a| a.0 < q);
            e.attrs.insert(i, (q, value.into()));
        }
    }
}

fn anew(d: &mut Html, id: NodeId) {
    let Some(mut n) = d.tree.get_mut(id) else { return };
    let Dom::Element(e) = n.value() else { return };
    let mut fresh = scraper::node::Element::new(e.name.clone(), vec![]);
    fresh.attrs = std::mem::take(&mut e.attrs);
    *e = fresh;
}

fn other(a: &Snap, b: &Snap) -> bool {
    let d = [a.rect.x0 - b.rect.x0, a.rect.y0 - b.rect.y0, a.rect.x1 - b.rect.x1, a.rect.y1 - b.rect.y1];
    d.iter().any(|v| v.abs() > 0.05) || format!("{:?}", a.style) != format!("{:?}", b.style)
}

fn mark(d: &mut Html, id: NodeId, class: &str, on: bool) {
    let has = d.tree.get(id).and_then(ElementRef::wrap).map_or(String::new(), |e| e.value().attr("class").unwrap_or("").to_string());
    let mut all: Vec<&str> = has.split_whitespace().filter(|c| *c != class).collect();
    if on {
        all.push(class);
    }
    put(d, id, "class", &all.join(" "));
    anew(d, id);
}

fn find(d: &Html, scene: NodeId, name: &str) -> Vec<NodeId> {
    let Some(e) = d.tree.get(scene).and_then(ElementRef::wrap) else { return vec![] };
    e.descendants().filter_map(ElementRef::wrap).filter(|x| match name.split_at(1) {
        ("#", id) => x.value().attr("id") == Some(id),
        (_, class) => x.value().attr("class").is_some_and(|c| c.split_whitespace().any(|c| c == class)),
    }).map(|x| x.id()).collect()
}

fn said(scene: ElementRef) -> Option<String> {
    scene.child_elements().find(|c| c.value().name() == "story").map(|s| s.text().collect())
}

pub fn press(r: Rect, side: f64) -> Point {
    if r.width() > r.height() * 1.8 && r.width() > side * 0.2 { Point::new(r.x0 + r.width() * 0.74, r.y0 + r.height() * 0.6) } else { r.center() + Vec2::new(r.width() * 0.06, r.height() * 0.08) }
}

pub fn ready(d: &mut Html) {
    let scenes: Vec<NodeId> = d.tree.nodes().filter_map(ElementRef::wrap).filter(|e| e.value().name() == "scene").map(|e| e.id()).collect();
    for s in scenes {
        let Some(Ok(all)) = d.tree.get(s).and_then(ElementRef::wrap).and_then(said).map(|t| steps(&t)) else { continue };
        for act in all.iter().flat_map(|x| &x.acts) {
            let has = |d: &Html, id: NodeId, k: &str| d.tree.get(id).and_then(ElementRef::wrap).is_some_and(|e| e.value().attr(k).is_some());
            match act {
                Act::Type(a) => find(d, s, a).into_iter().for_each(|i| put(d, i, "split", "letters")),
                Act::Count(a) => {
                    for i in find(d, s, a) {
                        if !has(d, i, "count-from") {
                            put(d, i, "count-from", "0");
                        }
                    }
                }
                Act::Add(names) => {
                    for i in names.iter().flat_map(|n| find(d, s, n)).collect::<Vec<_>>() {
                        let head = d.tree.get(i).and_then(ElementRef::wrap).is_some_and(|e| matches!(e.value().name(), "h1" | "h2") && !e.value().attr("style").unwrap_or("").contains("animation") && e.value().attr("motion").is_none() && !all.iter().flat_map(|x| &x.acts).any(|a| matches!(a, Act::Count(n) if find(d, s, n).contains(&i))));
                        if head && !has(d, i, "split") && !has(d, i, "count-from") {
                            put(d, i, "split", "words");
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn written(scene: &str, count: &mut usize) -> String {
    let (mut out, mut rest) = (String::with_capacity(scene.len()), scene);
    let mut lines: Vec<(f64, String)> = vec![];
    while let Some(i) = rest.find('<') {
        let tail = &rest[i + 1..];
        let Some(end) = tag_end(tail) else { break };
        let head = &tail[..end];
        out.push_str(&rest[..=i]);
        rest = &tail[end + 1..];
        let given = attrs(head.trim_end_matches('/'));
        let Some(from) = given.get("becomes").filter(|f| f.starts_with(['#', '.'])) else {
            out.push_str(head);
            out.push('>');
            continue;
        };
        *count += 1;
        let id = given.get("id").map_or(format!("pf-b{count}"), |v| v.to_string());
        let when = given.get("at").copied().unwrap_or("0.5s");
        let long = given.get("time").map_or(String::new(), |t| format!(" for {t}"));
        lines.push((seconds(when).unwrap_or(f64::MAX), format!("at {when}: {from} becomes #{id}{long}")));
        let mut head = head.to_string();
        for k in ["becomes", "at", "time", "id"] {
            if let Some(v) = given.get(k) {
                for q in ['"', '\''] {
                    head = head.replacen(&format!(" {k}={q}{v}{q}"), "", 1);
                }
            }
        }
        let name = head.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(head.len());
        head.insert_str(name, &format!(" id=\"{id}\""));
        out.push_str(&head);
        out.push('>');
    }
    out.push_str(rest);
    if lines.is_empty() {
        return out;
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lines: String = lines.into_iter().map(|l| l.1 + "\n").collect();
    let end = out.find("</story>").or_else(|| out.rfind("</scene>")).unwrap_or(out.len());
    let own = out.contains("</story>");
    out.insert_str(end, &if own { format!("\n{lines}") } else { format!("<story>{lines}</story>") });
    out
}

fn chance(i: usize) -> f64 {
    (hash(format!("key{i}").as_bytes()) % 1000) as f64 / 1000.0
}

fn px(r: Rect) -> String {
    format!("{:.0}×{:.0} at {:.0},{:.0}", r.width(), r.height(), r.x0, r.y0)
}

fn moved(dur: f64, delay: f64, ease: Ease, frames: Vec<Frame>) -> Move {
    let anim = Anim { name: "fade".into(), dur, delay, ease, count: 1.0, alternate: false, reverse: false, before: true, after: true };
    Move { anim, frames: Arc::new(Frames(frames)) }
}

fn pushed(at: f64, x: f64, y: f64, k: f64) -> Frame {
    use crate::style::Len;
    Frame { at, tf: Some(vec![Tf::Move(Len::Px(x), Len::Px(y)), Tf::Scale(k, k)]), ..Default::default() }
}

pub fn slipped(at: f64, time: f64, off: (f64, f64), speed: (f64, f64)) -> Move {
    let n = 20;
    let frames = (0..=n).map(|k| {
        let u = k as f64 / n as f64;
        let (e, l) = (crate::carry::early(u), crate::carry::late(u) * time);
        pushed(u, off.0 * e + speed.0 * l, off.1 * e + speed.1 * l, 1.0)
    }).collect();
    let mut m = moved(time, at, Ease::Linear, frames);
    m.anim.before = false;
    m
}

type Key = (NodeId, u8);

pub struct Played {
    pub end: f64,
    pub looks: Vec<Look>,
    pub told: Vec<Told>,
    pub next: Option<usize>,
    pub turns: Vec<(usize, usize, f64, f64)>,
}

impl Loader<'_> {
    fn snaps(&self) -> HashMap<Key, Snap> {
        self.nodes.iter().filter_map(|n| {
            let (glyphs, steps) = match &n.kind {
                Kind::Text(t) => (Some(t.glyphs.clone()), t.count.as_ref().map(|c| c.steps.clone())),
                _ => (None, None),
            };
            Some((n.dom?, Snap { rect: n.rect, style: n.style.clone(), glyphs, steps }))
        }).collect()
    }

    fn twin(&mut self, d: &Html, scene: NodeId, base: &Style, gone: &HashSet<NodeId>) -> Result<HashMap<Key, Snap>, String> {
        let kept = (std::mem::take(&mut self.nodes), std::mem::take(&mut self.ids), std::mem::take(&mut self.named), std::mem::take(&mut self.flights), std::mem::replace(&mut self.tree, TaffyTree::new()));
        self.past.clear();
        let (problems, cues, auto) = (self.problems.len(), self.cues.len(), self.auto);
        self.tree.disable_rounding();
        self.gone = gone.clone();
        self.ghost = true;
        self.auto.0 = false;
        let made = match d.tree.get(scene).and_then(ElementRef::wrap).and_then(|e| self.add(e, base, None, "twin".into())) {
            Some(top) => self.settle(top).map(|()| self.snaps()),
            None => Err("the story could not lay out this scene again".to_string()),
        };
        self.ghost = false;
        self.auto = auto;
        self.problems.truncate(problems);
        self.cues.truncate(cues);
        self.texts.clear();
        (self.nodes, self.ids, self.named, self.flights, self.tree) = kept;
        made
    }

    pub fn arrivals(&mut self, clean: &Html, scene: ElementRef) -> HashSet<NodeId> {
        let Some(Ok(all)) = said(scene).map(|t| steps(&t)) else { return HashSet::new() };
        let (mut gone, mut here) = (HashSet::new(), HashSet::new());
        for a in all.iter().flat_map(|s| &s.acts) {
            let (comes, stays): (Vec<&String>, Vec<&String>) = match a {
                Act::Add(n) | Act::Drop(n) => (n.iter().collect(), vec![]),
                Act::Become(a, b) => (vec![b], vec![a]),
                Act::Remove(n) => (vec![], n.iter().collect()),
                Act::Leave(a) => (vec![], vec![a]),
                _ => (vec![], vec![]),
            };
            stays.iter().flat_map(|n| find(clean, scene.id(), n)).filter(|i| !gone.contains(i)).collect::<Vec<_>>().into_iter().for_each(|i| {
                here.insert(i);
            });
            comes.iter().flat_map(|n| find(clean, scene.id(), n)).filter(|i| !here.contains(i)).collect::<Vec<_>>().into_iter().for_each(|i| {
                gone.insert(i);
            });
        }
        gone
    }

    fn ask(&mut self, clean: &Html, id: NodeId, node: usize, change: impl FnOnce(&mut crate::physics::Ask)) {
        if let Some(w) = self.wishes.iter_mut().find(|w| w.node == node && w.group.is_none()) {
            change(&mut w.ask);
            return;
        }
        let Some(e) = clean.tree.get(id).and_then(ElementRef::wrap) else { return };
        let mut ask = crate::physics::Ask { ids: e.value().id().map(|i| format!("#{i}")).into_iter().collect(), label: format!("<{}>", e.value().name()), mass: 1.0, ..Default::default() };
        change(&mut ask);
        self.wishes.push(crate::physics::Wish { node, group: None, ask });
    }

    pub fn play(&mut self, clean: &Html, scene: ElementRef, base: &Style, first: f64, dur: Option<f64>) -> Option<Played> {
        let text = said(scene)?;
        let all = match steps(&text) {
            Ok(s) => s,
            Err(m) => {
                self.fail("story", "<story>", m);
                return None;
            }
        };
        let id = scene.id();
        let (w, h) = (self.w, self.h);
        let side = w.min(h);
        let pace = [1.0, 1.25, 1.15, 0.85, 0.95, 0.75][crate::style::FEEL.get().min(5) as usize];
        let mut index: HashMap<Key, usize> = HashMap::new();
        self.nodes.iter().enumerate().for_each(|(i, n)| {
            if let Some(k) = n.dom {
                index.insert(k, i);
            }
        });
        let mut known: Vec<String> = clean.tree.get(id).and_then(ElementRef::wrap)?.descendants().filter_map(ElementRef::wrap).filter_map(|x| x.value().attr("id")).filter(|x| !x.starts_with("pf-")).map(|x| format!("#{x}")).collect();
        known.dedup();
        let mut gone = self.arrivals(clean, scene);
        let mut dom = clean.clone();
        let mut now = self.snaps();
        let mut tracks: HashMap<Key, Track> = HashMap::new();
        let owner = |s: &Self, i: usize| -> Vec<usize> { s.nodes[i].parents.iter().copied().chain([i]).collect() };
        let hidden = |s: &Self, i: usize, gone: &HashSet<NodeId>| owner(s, i).iter().any(|p| s.nodes[*p].dom.is_some_and(|k| k.1 == 0 && gone.contains(&k.0)));
        for (k, snap) in &now {
            let i = index[k];
            let off = self.nodes[i].dom.is_some_and(|k| k.1 == 0 && gone.contains(&k.0));
            tracks.insert(*k, Track { first: snap.clone(), then: vec![], start: if off { 0.0 } else { 1.0 }, seen: vec![] });
        }
        let mut fresh: HashSet<Key> = index.iter().filter(|(_, i)| hidden(self, **i, &gone)).map(|(k, _)| *k).collect();
        let props: HashSet<Key> = self.named.iter().filter(|n| ["#pf-cursor", ".pf-ring", ".pf-finger"].contains(&n.0.as_str())).filter_map(|n| self.nodes[n.1].dom).collect();
        let mut clock = first;
        let mut played = Played { end: 0.0, looks: vec![], told: vec![], next: None, turns: vec![] };
        let mut legs: Vec<Leg> = vec![];
        let (mut rings, mut fingers) = (0, 0);
        let mut view = Rect::new(0.0, 0.0, w, h);
        let mut carets: Vec<(usize, f64, f64)> = vec![];
        let mut last = first;
        for step in &all {
            let place = format!("<story> \"{}\"", step.line);
            let start = match &step.at {
                None => clock,
                Some(v) if crate::style::timed(v).is_some() => crate::style::timed(v).unwrap_or(clock),
                Some(v) => match sound::find(&self.said, v) {
                    Some(t) => (t - 0.1).max(0.0),
                    None => {
                        self.fail("story", &place, format!("\"{v}\" is not a time like \"at 2.4s: add #x\", and the voice in this scene never says it"));
                        clock
                    }
                },
            };
            let mut want: Vec<(&String, bool)> = vec![];
            for a in &step.acts {
                match a {
                    Act::Add(n) | Act::Drop(n) => want.extend(n.iter().map(|x| (x, false))),
                    Act::Fall(n) => want.extend(n.iter().map(|x| (x, true))),
                    Act::Push(a, b) => want.extend([(a, true), (b, true)]),
                    Act::Remove(n) => want.extend(n.iter().map(|x| (x, true))),
                    Act::Become(a, b) => want.extend([(a, true), (b, false)]),
                    Act::Look(a) if a == "all" => {}
                    Act::Move(a, b) => {
                        want.push((a, true));
                        if let Some((_, b)) = b.split_once(' ') {
                            let at = step.acts.iter().find_map(|x| if let Act::Move(_, y) = x { y.split_once(' ').filter(|y| y.1 == b).map(|_| y) } else { None });
                            if at.is_some_and(|b| find(clean, id, &b[b.find(['#', '.']).unwrap_or(0)..]).is_empty()) {
                                self.fail("story", &place, format!("there is no {b} in this scene"));
                                return None;
                            }
                        }
                    }
                    Act::Leave(a) | Act::Click(a, _) | Act::Type(a) | Act::Mark(a, ..) | Act::Count(a) | Act::Look(a) | Act::Read(a) => want.push((a, true)),
                    Act::Wait(_) => {}
                }
            }
            let mut soon = gone.clone();
            for a in &step.acts {
                match a {
                    Act::Add(n) | Act::Drop(n) => n.iter().flat_map(|n| find(clean, id, n)).for_each(|i| {
                        soon.remove(&i);
                    }),
                    Act::Become(_, b) => find(clean, id, b).iter().for_each(|i| {
                        soon.remove(i);
                    }),
                    _ => {}
                }
            }
            for (name, there) in want {
                let found = find(clean, id, name);
                let Some(f) = found.first() else {
                    self.fail("story", &place, format!("there is no {name} in this scene{}", if known.is_empty() { ". Give the element an id".into() } else { format!(". Known: {}", known.iter().take(12).cloned().collect::<Vec<_>>().join(", ")) }));
                    return None;
                };
                let Some(i) = index.get(&(*f, 0)) else {
                    self.fail("story", &place, format!("{name} is inside a drawing, a part of text or a 3D world. A story moves whole elements: give the element around it an id"));
                    return None;
                };
                let off = hidden(self, *i, &gone);
                if there && hidden(self, *i, &soon) {
                    self.fail("story", &place, format!("{name} is not on screen at that moment. Write \"add {name}\" before this line"));
                    return None;
                }
                if !there && !off {
                    self.fail("story", &place, format!("{name} is already on screen at that moment"));
                    return None;
                }
            }
            let mut relaid = false;
            let was = now.clone();
            for a in &step.acts {
                match a {
                    Act::Add(n) | Act::Drop(n) => n.iter().flat_map(|n| find(clean, id, n)).for_each(|i| {
                        relaid = true;
                        gone.remove(&i);
                    }),
                    Act::Remove(n) => n.iter().flat_map(|n| find(clean, id, n)).for_each(|i| {
                        relaid = true;
                        gone.insert(i);
                    }),
                    Act::Become(a, b) => {
                        relaid = true;
                        gone.insert(find(clean, id, a)[0]);
                        gone.remove(&find(clean, id, b)[0]);
                    }
                    Act::Mark(a, class, on) => {
                        relaid = true;
                        find(clean, id, a).into_iter().for_each(|i| mark(&mut dom, i, class, *on));
                    }
                    Act::Move(a, to) => {
                        relaid = true;
                        let i = find(clean, id, a)[0];
                        let up = dom.tree.get(i).and_then(|n| n.parent()).map(|p| p.id());
                        let kids: Vec<NodeId> = up.and_then(|u| dom.tree.get(u)).map_or(vec![], |u| u.children().filter(|c| c.value().is_element() && c.id() != i).map(|c| c.id()).collect());
                        let beside = to.split_once(' ').map(|(how, n)| (how == "before", find(clean, id, n)[0]));
                        let (before, goal) = match (beside, to.as_str()) {
                            (Some(b), _) if kids.contains(&b.1) => b,
                            (None, "first") if !kids.is_empty() => (true, kids[0]),
                            (None, _) if !kids.is_empty() => (false, kids[kids.len() - 1]),
                            _ => {
                                self.fail("story", &place, "move puts a thing at another place among its neighbours, so both must sit in the same parent. To carry it elsewhere, put a second one there and write \"#one becomes #two\"");
                                return None;
                            }
                        };
                        if let Some(mut g) = dom.tree.get_mut(goal) {
                            if before { g.insert_id_before(i); } else { g.insert_id_after(i); }
                        }
                    }
                    _ => {}
                }
            }
            if relaid {
                now = match self.twin(&dom.clone(), id, base, &gone) {
                    Ok(n) => n,
                    Err(m) => {
                        self.fail("story", &place, m);
                        return None;
                    }
                };
            }
            let box_of = |n: &HashMap<Key, Snap>, name: &str| find(clean, id, name).iter().filter_map(|i| n.get(&(*i, 0))).map(|s| s.rect).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            let glide = step.long.unwrap_or(0.62 * pace);
            let mut turn = start;
            let mut did: Vec<String> = vec![];
            let mut next = start;
            let mut stop = start;
            for a in &step.acts {
                match a {
                    Act::Click(name, tap) => {
                        let r = Some(box_of(&was, name)).filter(|r| r.area() > 1.0).unwrap_or_else(|| box_of(&now, name));
                        let to = press(r, side);
                        let press = if *tap {
                            start + 0.22
                        } else {
                            let from = legs.last().map_or_else(|| Point::new((to.x + w * 0.3).min(view.x0 + w * 0.94), (to.y + h * 0.42).min(view.y0 + h * 1.02)), |l| l.to);
                            let far = (to - from).hypot();
                            let time = step.long.unwrap_or((0.24 + 0.15 * (far / r.width().min(r.height()).max(20.0) + 1.0).log2()).clamp(0.35, 1.05) * pace);
                            legs.push(Leg { at: start, time, from, to });
                            did.push(format!("the cursor travels {far:.0} px in {time:.2} s to {:.0},{:.0} on {name} and presses at {:.2} s", to.x, to.y, self.scene.0 + start + time + 0.1));
                            start + time + 0.1
                        };
                        if *tap {
                            did.push(format!("a finger taps {name} at {:.0},{:.0}, {:.2} s", to.x, to.y, self.scene.0 + press));
                        }
                        let (class, k) = if *tap { fingers += 1; (".pf-finger", fingers - 1) } else { rings += 1; (".pf-ring", rings - 1) };
                        if let Some(i) = self.named.iter().filter(|n| n.0 == class).nth(k).map(|n| n.1) {
                            let r = self.nodes[i].rect;
                            self.nodes[i].rect = Rect::from_center_size(to, (r.width(), r.height()));
                            let key = self.nodes[i].dom;
                            let (from, gate) = if *tap { (press - 0.2, vec![(press - 0.2, 0.16, 1.0), (press + 0.12, 0.3, 0.0)]) } else { (press, vec![(press, 0.02, 0.5), (press + 0.04, 0.42, 0.0)]) };
                            if let Some(t) = key.and_then(|k| tracks.get_mut(&k)) {
                                (t.first.rect, t.start, t.seen) = (self.nodes[i].rect, 0.0, gate);
                            }
                            let frames = if *tap { vec![pushed(0.0, 0.0, 0.0, 1.5), pushed(0.4, 0.0, 0.0, 0.85), pushed(1.0, 0.0, 0.0, 1.7)] } else { vec![pushed(0.0, 0.0, 0.0, 0.25), pushed(1.0, 0.0, 0.0, 1.0)] };
                            self.nodes[i].moves.push(moved(0.5, from, SETTLE, frames));
                        }
                        for i in find(clean, id, name).iter().filter_map(|i| index.get(&(*i, 0)).copied()) {
                            let deep = if r.width().max(r.height()) > side * 0.6 { 0.985 } else { 0.93 };
                            self.nodes[i].moves.push(moved(0.3, press - 0.05, Ease::Bezier(0.4, 0.0, 0.2, 1.0), vec![pushed(0.0, 0.0, 0.0, 1.0), pushed(0.35, 0.0, 0.0, deep), pushed(1.0, 0.0, 0.0, 1.0)]));
                        }
                        if self.auto.0 {
                            self.effect("click", self.scene.0 + press, 0.5, &place);
                        }
                        turn = press + 0.05;
                        next = next.max(press + 0.05);
                        stop = stop.max(press + 0.25);
                    }
                    Act::Type(name) => {
                        let i = find(clean, id, name).iter().flat_map(|i| [(*i, 0), (*i, 1)]).filter_map(|k| index.get(&k).copied()).find(|i| matches!(&self.nodes[*i].kind, Kind::Text(_)));
                        let Some(i) = i else {
                            self.fail("story", &place, format!("{name} holds no words of its own to type. Name the element with the words"));
                            continue;
                        };
                        let from = turn + 0.12;
                        let Kind::Text(x) = &mut self.nodes[i].kind else { continue };
                        let marks: Vec<char> = x.words.chars().filter(|c| !c.is_whitespace()).collect();
                        let n = marks.len().max(1);
                        let gap = step.long.map_or_else(|| (0.052 * pace).min(1.9 / n as f64), |l| l / n as f64);
                        let mut at = 0.0;
                        let mut stagger = vec![];
                        let mut letters = x.words.chars().peekable();
                        let mut k = 0;
                        while let Some(c) = letters.next() {
                            if c.is_whitespace() {
                                at += gap * 0.5;
                                continue;
                            }
                            stagger.push(at);
                            k += 1;
                            at += gap * (0.55 + 0.7 * chance(k)) * if matches!(c, ',' | '.' | ':' | '?') { 2.0 } else { 1.0 };
                        }
                        stagger.push(at);
                        x.stagger = stagger;
                        let quick = moved(0.01, from, Ease::Linear, vec![Frame { at: 0.0, opacity: Some(0.0), ..Default::default() }, Frame { at: 1.0, opacity: Some(1.0), ..Default::default() }]);
                        x.spans[0].moves = vec![quick];
                        x.caret = Some((from - 0.12, from + at, f64::INFINITY));
                        carets.push((i, from, from + at));
                        did.push(format!("{n} letters of {name} are typed in {at:.2} s"));
                        next = next.max(from + at + 0.22 * pace);
                        stop = stop.max(from + at);
                    }
                    Act::Add(names) => {
                        let ids: Vec<NodeId> = names.iter().flat_map(|n| find(clean, id, n)).collect();
                        let words: usize = ids.iter().filter_map(|i| clean.tree.get(*i).and_then(ElementRef::wrap)).map(|e| e.text().collect::<String>().split_whitespace().count()).sum();
                        let pushes = was.iter().any(|(k, s)| {
                            let far = |a: Rect, b: Rect| (a.x0 - b.x0).abs().max((a.y0 - b.y0).abs()).max((a.x1 - b.x1).abs()).max((a.y1 - b.y1).abs());
                            index.get(k).is_some_and(|i| *i > 0 && !hidden(self, *i, &gone)) && !fresh.contains(k) && !props.contains(k) && now.get(k).is_some_and(|n| far(n.rect, s.rect) > side * 0.01)
                        });
                        let turn = if pushes { turn + glide * 0.36 } else { turn };
                        for (k, i) in ids.iter().enumerate() {
                            self.arrive((*i, 0), turn + k as f64 * 0.09 * pace, pace, &index, &mut tracks, &mut fresh, &now, true);
                        }
                        let r = box_of(&now, &names[0]);
                        did.push(format!("{} {} its room, {}", names.join(" "), if ids.len() > 1 { "take" } else { "takes" }, px(r)));
                        let wait = (0.24 + 0.055 * words as f64 + 0.09 * (ids.len() - 1) as f64).min(1.3) * pace;
                        next = next.max(turn + step.long.unwrap_or(wait));
                        stop = stop.max(turn + 0.6 * pace + ids.len() as f64 * 0.09);
                    }
                    Act::Remove(names) => {
                        for i in names.iter().flat_map(|n| find(clean, id, n)) {
                            if let Some(t) = tracks.get_mut(&(i, 0)) {
                                t.seen.push((turn, 0.2, 0.0));
                            }
                            if let Some(i) = index.get(&(i, 0)) {
                                self.nodes[*i].moves.push(moved(0.22, turn, Ease::Bezier(0.4, 0.0, 1.0, 1.0), vec![pushed(0.0, 0.0, 0.0, 1.0), pushed(1.0, 0.0, 0.0, 0.94)]));
                            }
                        }
                        did.push(format!("{} leaves and its room closes", names.join(" ")));
                        next = next.max(turn + 0.3 * pace);
                        stop = stop.max(turn + glide);
                    }
                    Act::Become(a, b) => {
                        let (ka, kb) = ((find(clean, id, a)[0], 0), (find(clean, id, b)[0], 0));
                        let (Some(&ia), Some(&ib)) = (index.get(&ka), index.get(&kb)) else { continue };
                        let turn = turn + 0.06;
                        let from = tracks[&ka].at(turn);
                        let ink = |s: &Snap| s.glyphs.as_ref().and_then(|g| g.iter().map(|g| g.ink).reduce(|a, b| a.union(b)));
                        let solid = !from.style.fills.is_empty() || from.style.border.0 > 0.0;
                        self.arrive(kb, turn, pace, &index, &mut tracks, &mut fresh, &now, false);
                        let goal = now.get(&kb).cloned().unwrap_or_else(|| from.clone());
                        let words = |s: &Self, i: usize| [i].into_iter().chain(s.nodes[i].kids.iter().copied()).find(|i| matches!(&s.nodes[*i].kind, Kind::Text(_)));
                        let (ta, tb) = (words(self, ia), words(self, ib));
                        let text = |s: &Self, i: Option<usize>| i.and_then(|i| if let Kind::Text(x) = &s.nodes[i].kind { Some(x.words.clone()) } else { None });
                        let same = text(self, ta).is_some() && text(self, ta) == text(self, tb);
                        let mut start = goal.clone();
                        start.rect = if solid { from.rect } else { ink(&from).map_or(from.rect, |r| r.inflate(r.height() * 0.2, r.height() * 0.16)) };
                        (start.style.fills, start.style.radius, start.style.shadows, start.style.border, start.style.opacity) = (from.style.fills.clone(), from.style.radius, from.style.shadows.clone(), from.style.border, from.style.opacity);
                        start.style.clip = !goal.style.fills.is_empty();
                        if !solid {
                            start.style.fills = goal.style.fills.clone();
                        }
                        if same && ta == Some(ia) && tb == Some(ib) {
                            (start.glyphs, start.style.color) = (from.glyphs.clone(), from.style.color);
                        }
                        let t = tracks.get_mut(&kb);
                        if let Some(t) = t {
                            t.first = start;
                            t.then = vec![Shift { at: turn, time: glide, ease: GLIDE, to: goal.clone() }];
                            let quick = if solid || same { 0.001 } else { 0.1 };
                            t.seen = vec![(turn, quick, 1.0)];
                        }
                        if same && (ta != Some(ia) || tb != Some(ib)) {
                            if let (Some(x), Some(y)) = (ta.and_then(|i| self.nodes[i].dom), tb.and_then(|i| self.nodes[i].dom)) {
                                let from = tracks[&x].at(turn);
                                let to = now.get(&y).cloned();
                                if let (Some(t), Some(to)) = (tracks.get_mut(&y), to) {
                                    let mut start = to.clone();
                                    (start.rect, start.glyphs, start.style.color) = (from.rect, from.glyphs, from.style.color);
                                    (t.first, t.then) = (start, vec![Shift { at: turn, time: glide, ease: GLIDE, to }]);
                                }
                            }
                        } else if !same {
                            let kids = self.nodes[ib].kids.clone();
                            for (k, c) in kids.iter().enumerate() {
                                let Some(key) = self.nodes[*c].dom else { continue };
                                if gone.contains(&key.0) && key.1 == 0 {
                                    continue;
                                }
                                if let Some(t) = tracks.get_mut(&key) {
                                    t.start = 0.0;
                                    t.seen.push((turn + glide * 0.2 + k as f64 * 0.05 * pace, 0.22 * pace, 1.0));
                                }
                                if self.nodes[*c].moves.is_empty() && !matches!(self.nodes[*c].kind, Kind::Text(_)) || self.nodes[*c].moves.is_empty() {
                                    self.nodes[*c].moves.push(moved(0.5 * pace, turn + glide * 0.2 + k as f64 * 0.05 * pace, SETTLE, vec![pushed(0.0, 0.0, side * 0.022, 1.0), pushed(1.0, 0.0, 0.0, 1.0)]));
                                }
                            }
                            for c in self.nodes[ia].kids.clone() {
                                if let Some(t) = self.nodes[c].dom.and_then(|k| tracks.get_mut(&k)) {
                                    t.seen.push((turn, 0.12, 0.0));
                                }
                            }
                        }
                        if let Some(t) = tracks.get_mut(&ka) {
                            t.seen.push((turn, if same { 0.001 } else { 0.13 }, 0.0));
                            if solid && !same {
                                let mut bare = t.at(turn);
                                (bare.style.fills, bare.style.shadows, bare.style.border.0) = (vec![], vec![], 0.0);
                                t.then.push(Shift { at: turn, time: 0.001, ease: Ease::Linear, to: bare });
                            }
                        }
                        if !solid && !same {
                            let (a, b) = (from.rect.center(), goal.rect.center());
                            self.nodes[ia].moves.push(moved(glide, turn, GLIDE, vec![pushed(0.0, 0.0, 0.0, 1.0), pushed(1.0, (b.x - a.x) * 0.6, (b.y - a.y) * 0.6, 0.6)]));
                        }
                        if let Some(up) = self.nodes[ia].parents.last().copied().filter(|u| self.nodes[ib].parents.last() == Some(u)) {
                            let kids = &mut self.nodes[up].kids;
                            kids.retain(|k| *k != ia);
                            let at = kids.iter().position(|k| *k == ib).map_or(kids.len(), |k| k + 1);
                            kids.insert(at, ia);
                        }
                        played.turns.push((ia, ib, turn, glide));
                        did.push(format!("{a} turns into {b} in {glide:.2} s: {} to {}", px(from.rect), px(goal.rect)));
                        next = next.max(turn + glide * 0.8);
                        stop = stop.max(turn + glide);
                    }
                    Act::Mark(name, class, on) => {
                        let word = if *on { "becomes" } else { "is no longer" };
                        let own = find(clean, id, name).contains(&id);
                        if now.iter().any(|(k, n)| (own || k.0 != id) && was.get(k).is_none_or(|w| other(w, n))) {
                            did.push(format!("{name} {word} \"{class}\" and changes in {glide:.2} s"));
                        } else {
                            did.push(format!("{name} {word} \"{class}\" and nothing changes"));
                            let text = format!("\"{}\" changes nothing: no style of .{class} makes {name} look different", step.line.trim());
                            if !self.problems.iter().any(|p| p.text == text) {
                                self.problems.push(Problem { error: false, code: "story", text, place: place.clone(), time: Some((self.scene.0 + start, self.scene.0 + start)) });
                            }
                        }
                        next = next.max(turn + glide * 0.6);
                        stop = stop.max(turn + glide);
                    }
                    Act::Move(name, _) => {
                        did.push(format!("{name} moves from {} to {}", px(box_of(&was, name)), px(box_of(&now, name))));
                        next = next.max(turn + glide * 0.8);
                        stop = stop.max(turn + glide);
                    }
                    Act::Count(name) => {
                        let i = find(clean, id, name).iter().flat_map(|i| [(*i, 0), (*i, 1)]).filter_map(|k| index.get(&k).copied()).find(|i| matches!(&self.nodes[*i].kind, Kind::Text(x) if x.count.is_some()));
                        let Some(i) = i else { continue };
                        if let Kind::Text(x) = &mut self.nodes[i].kind {
                            let said = x.words.clone();
                            if let Some(c) = &mut x.count {
                                c.delay = turn;
                                let long = c.steps.len() as f64 / COUNT_RATE;
                                did.push(format!("{name} counts to {said} in {long:.1} s"));
                                next = next.max(turn + long * 0.7);
                                stop = stop.max(turn + long);
                            }
                        }
                    }
                    Act::Look(name) => {
                        let whole = self.nodes.iter().filter(|n| n.board).map(|n| n.rect).reduce(|a, b| a.union(b)).unwrap_or(Rect::new(0.0, 0.0, w, h));
                        let r = if name == "all" { whole } else { box_of(&now, name) };
                        let board = find(clean, id, name).first().and_then(|i| index.get(&(*i, 0))).is_some_and(|i| self.nodes[*i].board);
                        let most = (w / r.width().max(1.0)).min(h / r.height().max(1.0));
                        let zoom = if name == "all" { most.min(1.0) * if whole.width() > w * 1.01 || whole.height() > h * 1.01 { 0.94 } else { 1.0 } } else if board { 1.0 } else { (most * 0.8).clamp(1.0, 4.0) };
                        let from = played.looks.last().and_then(|l: &Look| l.zoom).unwrap_or(1.0);
                        let far = (r.center() - view.center()).hypot() / side + (zoom / from).ln().abs();
                        let time = step.long.unwrap_or((0.5 + 0.28 * far).clamp(0.5, 1.4) * pace);
                        played.looks.push(Look { at: turn.max(0.001), time, zoom: Some(zoom), aim: Some(Aim::Spot(r.center().x, r.center().y)), ease: Ease::Bezier(0.6, 0.0, 0.1, 1.0), shake: 0.0, name: name.clone() });
                        did.push(format!("the camera goes to {name} in {time:.2} s, zoom {zoom:.2}"));
                        view = Rect::from_center_size(r.center(), (w / zoom, h / zoom));
                        next = next.max(turn + time * 0.85);
                        stop = stop.max(turn + time);
                    }
                    Act::Read(name) => {
                        let n: usize = find(clean, id, name).iter().filter_map(|i| clean.tree.get(*i).and_then(ElementRef::wrap)).map(|e| e.text().collect::<String>().split_whitespace().count()).sum();
                        let time = step.long.unwrap_or(0.35 + 0.2 * n as f64);
                        did.push(format!("holds {time:.2} s: {n} words to read"));
                        next = next.max(start + time);
                        stop = stop.max(start + time);
                    }
                    Act::Drop(names) => {
                        let list: Vec<NodeId> = names.iter().flat_map(|n| find(clean, id, n)).collect();
                        let gap = step.long.map_or(0.18 * pace, |l| l / list.len().max(1) as f64);
                        let first = turn + 0.55;
                        for (k, i) in list.iter().enumerate() {
                            let at = first + gap * k as f64;
                            self.arrive((*i, 0), turn, pace, &index, &mut tracks, &mut fresh, &now, false);
                            if let Some(t) = tracks.get_mut(&(*i, 0)) {
                                t.seen = vec![(turn, 0.001, 1.0)];
                            }
                            if let Some(n) = index.get(&(*i, 0)) {
                                self.ask(clean, *i, *n, |a| a.lands = Some((Some(at), a.lands.and_then(|l| l.1))));
                            }
                        }
                        let end = first + gap * list.len().saturating_sub(1) as f64;
                        did.push(format!("{} falls in and touches down at {:.2} s", names.join(" "), self.scene.0 + end));
                        next = next.max(end + 0.25);
                        stop = stop.max(end + 0.6);
                    }
                    Act::Fall(names) => {
                        for i in names.iter().flat_map(|n| find(clean, id, n)) {
                            if let Some(n) = index.get(&(i, 0)) {
                                self.ask(clean, i, *n, |a| a.falls = Some(Some(turn)));
                            }
                        }
                        did.push(format!("{} is let go", names.join(" ")));
                        next = next.max(turn + 0.9);
                        stop = stop.max(turn + 1.4);
                    }
                    Act::Push(a, b) => {
                        let hit = turn + step.long.unwrap_or(0.5);
                        for (name, runs) in [(b, false), (a, true)] {
                            for i in find(clean, id, name) {
                                if let Some(n) = index.get(&(i, 0)) {
                                    self.ask(clean, i, *n, |x| {
                                        if runs {
                                            (x.falls, x.push) = (Some(Some(turn)), Some(crate::physics::Push::At(b.clone(), hit)));
                                        } else if !x.moves() {
                                            x.falls = Some(None);
                                        }
                                    });
                                }
                            }
                        }
                        did.push(format!("{a} is pushed and hits {b} at {:.2} s", self.scene.0 + hit));
                        next = next.max(hit + 0.3);
                        stop = stop.max(hit + 1.0);
                    }
                    Act::Wait(s) => {
                        did.push(format!("holds {s:.2} s"));
                        next = next.max(start + s);
                        stop = stop.max(start + s);
                    }
                    Act::Leave(name) => {
                        let i = index[&(find(clean, id, name)[0], 0)];
                        played.next = Some(i);
                        did.push(format!("the next scene grows out of {name}, {}", px(box_of(&now, name))));
                        next = start;
                        stop = start;
                    }
                }
            }
            if relaid {
                let turned: HashSet<Key> = step.acts.iter().filter_map(|a| if let Act::Become(_, b) = a { Some((find(clean, id, b)[0], 0)) } else { None }).collect();
                let by = step.acts.iter().any(|a| matches!(a, Act::Click(..)));
                let at = if by { turn } else { start } + if turned.is_empty() { 0.0 } else { 0.06 };
                for (k, snap) in &now {
                    let Some(i) = index.get(k).copied().filter(|i| *i > 0) else { continue };
                    if props.contains(k) || fresh.contains(k) || hidden(self, i, &gone) || turned.contains(k) {
                        continue;
                    }
                    let Some(t) = tracks.get_mut(k) else { continue };
                    let before = t.then.last().map_or(&t.first, |s| &s.to);
                    let differs = other(before, snap);
                    if differs && t.then.last().is_none_or(|s| s.at < at - 1e-6) {
                        t.then.push(Shift { at, time: glide, ease: GLIDE, to: snap.clone() });
                    }
                }
            }
            if step.acts.iter().any(|a| matches!(a, Act::Click(..) | Act::Become(..) | Act::Type(_))) {
                let mine: Vec<usize> = step.acts.iter().filter_map(|a| if let Act::Type(n) = a { Some(n) } else { None }).flat_map(|n| find(clean, id, n)).flat_map(|i| [(i, 0), (i, 1)]).filter_map(|k| index.get(&k).copied()).collect();
                for (i, _, end) in carets.iter().filter(|c| !mine.contains(&c.0)) {
                    if let Kind::Text(x) = &mut self.nodes[*i].kind {
                        if let Some(c) = &mut x.caret {
                            c.2 = c.2.min(turn.max(*end));
                        }
                    }
                }
            }
            played.told.push(Told { from: start, to: stop, line: step.line.clone(), did: did.join("; ") });
            clock = next;
            last = last.max(stop);
        }
        for (key, mut track) in tracks {
            let i = index[&key];
            let hues = &self.nodes[i].style.hues;
            std::iter::once(&mut track.first).chain(track.then.iter_mut().map(|s| &mut s.to)).filter(|s| !s.style.hues.is_empty()).for_each(|s| s.style.hues.clone_from(hues));
            let quiet = track.then.is_empty() && track.seen.is_empty() && track.start == 1.0;
            let n = &mut self.nodes[i];
            n.rect = track.first.rect;
            if let (Kind::Text(x), Some(g)) = (&mut n.kind, &track.first.glyphs) {
                x.glyphs = g.clone();
                if let (Some(c), Some(s)) = (&mut x.count, &track.first.steps) {
                    c.steps = s.clone();
                }
            }
            if !quiet {
                n.track = Some(Box::new(track));
            }
        }
        if let Some(i) = self.named.iter().find(|n| n.0 == "#pf-cursor").map(|n| n.1) {
            let mut seen = vec![];
            if let Some(l) = legs.first() {
                seen.push((l.at, 0.18, 1.0));
            }
            for (k, l) in legs.iter().enumerate() {
                let press = l.at + l.time + 0.1;
                self.nodes[i].moves.push(moved(0.26, press - 0.05, Ease::Bezier(0.4, 0.0, 0.2, 1.0), vec![pushed(0.0, 0.0, 0.0, 1.0), pushed(0.35, 0.0, 0.0, 0.84), pushed(1.0, 0.0, 0.0, 1.0)]));
                if legs.get(k + 1).is_none_or(|n| n.at > press + 2.4) {
                    seen.push((press + 0.55, 0.25, 0.0));
                    if let Some(n) = legs.get(k + 1) {
                        seen.push((n.at, 0.18, 1.0));
                    }
                }
            }
            let n = &mut self.nodes[i];
            n.style.origin = (crate::style::Len::Pct(0.1), crate::style::Len::Pct(0.1));
            let first = Snap { rect: n.rect, style: n.style.clone(), glyphs: None, steps: None };
            n.track = Some(Box::new(Track { first, then: vec![], start: 0.0, seen }));
            n.hand = legs;
        }
        played.end = if played.next.is_some() { last.max(clock) } else { last.max(clock) + 0.7 * pace };
        if let Some(d) = dur.filter(|d| *d < last - 0.05) {
            self.fail("story", "<story>", format!("the story needs {:.1} s but the scene lasts {d:.1} s. Write duration=\"story\", or duration=\"{:.1}s\"", played.end, played.end));
        }
        Some(played)
    }

    fn tinged(&mut self, mine: &HashSet<usize>, at: f64) {
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let shift = |s: &mut Style| {
                for (_, m) in s.hues.iter_mut().filter(|h| mine.contains(if h.0 == crate::film::WITHIN { &i } else { &h.0 })) {
                    (m.anim.delay, m.anim.before) = (m.anim.delay + at, true);
                }
            };
            shift(&mut n.style);
            match &mut n.kind {
                Kind::Text(x) => x.spans.iter_mut().flat_map(|s| std::iter::once(&mut s.style).chain(s.looks.iter_mut().map(|l| &mut l.1))).for_each(shift),
                Kind::Drawing(d) => d.groups.iter_mut().flat_map(|g| std::iter::once(&mut g.style).chain(g.looks.iter_mut().map(|l| &mut l.1))).for_each(shift),
                _ => {}
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn arrive(&mut self, key: Key, at: f64, pace: f64, index: &HashMap<Key, usize>, tracks: &mut HashMap<Key, Track>, fresh: &mut HashSet<Key>, now: &HashMap<Key, Snap>, enters: bool) {
        let Some(&top) = index.get(&key) else { return };
        let mine: Vec<Key> = fresh.iter().copied().filter(|k| {
            let i = index[k];
            i == top || self.nodes[i].parents.contains(&top) && !self.nodes[i].parents.iter().chain([&i]).any(|p| *p != top && self.nodes[*p].parents.contains(&top) && self.nodes[*p].dom.is_some_and(|d| d.1 == 0 && self.gone.contains(&d.0)))
        }).collect();
        let again = !fresh.contains(&key);
        self.tinged(&mine.iter().map(|k| index[k]).collect(), at);
        for k in &mine {
            let i = index[k];
            if let (Some(t), Some(s)) = (tracks.get_mut(k), now.get(k)) {
                t.first = s.clone();
            }
            let n = &mut self.nodes[i];
            n.since = at;
            let late = |m: &mut Move| (m.anim.delay, m.anim.before) = (m.anim.delay + at, true);
            n.moves.iter_mut().for_each(late);
            if let Some(f) = &mut n.flight {
                f.at += at;
            }
            match &mut n.kind {
                Kind::Text(x) => {
                    x.spans.iter_mut().flat_map(|s| s.moves.iter_mut()).for_each(late);
                    if let Some(c) = &mut x.count {
                        c.delay += at;
                    }
                }
                Kind::Drawing(d) => d.groups.iter_mut().flat_map(|g| g.moves.iter_mut()).for_each(late),
                Kind::Lottie(l) => l.start += at,
                _ => {}
            }
            fresh.remove(k);
        }
        let Some(t) = tracks.get_mut(&key) else { return };
        if again {
            if let Some(s) = now.get(&key) {
                t.then.push(Shift { at, time: 0.001, ease: Ease::Linear, to: s.clone() });
            }
        }
        if !enters {
            return;
        }
        let side = self.w.min(self.h);
        let n = &self.nodes[top];
        let split = matches!(&n.kind, Kind::Text(x) if x.split);
        let leaf = n.kids.iter().copied().find(|k| self.nodes[*k].dom.is_some_and(|d| d == (key.0, 1)));
        let words = [Some(top), leaf].into_iter().flatten().find(|i| matches!(&self.nodes[*i].kind, Kind::Text(x) if x.split));
        if let Some(i) = words {
            let reveal = self.sheet.keyframes.contains_key("reveal").then(|| {
                let mut s = self.nodes[i].style.clone();
                s.anims = vec![Anim { name: "reveal".into(), dur: 0.62 * pace, delay: at, ease: SETTLE, count: 1.0, alternate: false, reverse: false, before: true, after: true }];
                self.moves(&s, "story")
            });
            if let (Kind::Text(x), Some(m)) = (&mut self.nodes[i].kind, reveal) {
                if x.spans[0].moves.is_empty() {
                    x.spans[0].moves = m;
                }
            }
            t.seen.push((at, 0.001, 1.0));
            if split || self.nodes[top].style.fills.is_empty() {
                return;
            }
        }
        let own = self.nodes[top].moves.iter().any(|m| m.anim.delay >= at - 1e-6 && m.anim.name != "leave") && !again;
        t.seen.push((at, if own { 0.001 } else { 0.2 * pace }, 1.0));
        if !own {
            self.nodes[top].moves.push(moved(0.55 * pace, at, SETTLE, vec![pushed(0.0, 0.0, side * 0.045, 0.94), pushed(1.0, 0.0, 0.0, 1.0)]));
        }
    }
}
