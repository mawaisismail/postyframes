use crate::{
    draw::{Op, Paint, Shape2, Shot},
    film::{Film, Kind, Loader},
    spot::{Want, find},
    steam::{Air, Behind},
    world::World,
};
use scraper::ElementRef;
use std::sync::{Arc, OnceLock};
use vello_cpu::{
    Pixmap,
    kurbo::{Affine, Point, Rect, Shape},
    peniko::{Color, color::PremulRgba8},
};

pub struct Steam {
    pub on: String,
    pub wants: Vec<Want>,
    at: Option<(f64, f64)>,
    air: Air,
    tag: u64,
    light: OnceLock<Behind>,
}

struct Patch {
    corner: Point,
    step: f64,
    size: (usize, usize),
    a: Vec<f32>,
}

const KEYS: [&str; 11] = ["on", "at", "from", "to", "strength", "size", "wind", "kind", "seed", "id", "class"];

pub fn read(l: &mut Loader, e: ElementRef, scene: &str) -> Vec<Steam> {
    let mut out: Vec<Steam> = vec![];
    for c in e.descendants().filter_map(ElementRef::wrap).filter(|c| c.value().name() == "steam" && !c.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == "world")) {
        let on = c.value().attr("on").map_or("", str::trim).to_string();
        let place = format!("{scene} steam on=\"{on}\"");
        let made = c.value().attrs().find(|(k, _)| !KEYS.contains(k) && !k.starts_with("data-")).map_or(Ok(()), |(k, _)| Err(format!("{k} is not known on <steam>. Use {}", KEYS[..9].join(", ")))).and_then(|()| {
            if on.is_empty() {
                return Err("<steam> needs on, the id of what it rises from, like <steam on=\"#cup\"/>".to_string());
            }
            let at = c.value().attr("at").map(|v| {
                let n: Vec<f64> = v.split_whitespace().filter_map(|p| p.strip_suffix('%')?.parse().ok()).collect();
                if n.len() == 2 && v.split_whitespace().count() == 2 { Ok((n[0] / 100.0, n[1] / 100.0)) } else { Err(format!("at=\"{v}\" is the point on {on} where it starts, from the left and from the top in %, like at=\"50% 10%\"")) }
            }).transpose()?;
            Ok((at, Air::read(c, out.len())?, crate::marks::target(l, &on)?))
        });
        match made {
            Ok((at, air, wants)) => out.push(Steam { tag: crate::film::hash(format!("steam {scene} {}", c.html()).as_bytes()), on, wants, at, air, light: OnceLock::new() }),
            Err(m) => l.fail("steam", &place, m),
        }
    }
    out
}

impl Steam {
    fn patch(&self, r: Rect, t: f64, side: f64, whole: bool) -> Option<Patch> {
        if r.width() < 2.0 || r.height() < 1.0 {
            return None;
        }
        let (x, y) = self.at.unwrap_or((0.5, 0.0));
        let mid = Point::new(r.x0 + r.width() * x, r.y0 + r.height() * y);
        let half = r.width() as f32 * if self.at.is_some() { 0.2 } else { 0.42 };
        let (mut p, eddy) = self.air.plume(half, 0.12 * half, half.min(0.65 * r.height() as f32), if self.at.is_some() { r.height() as f32 } else { 0.0 }, 1.0);
        if whole {
            p = p.whole();
        }
        let out = p.half + 0.42 * p.tall + 2.7;
        let lean = p.wind * p.tall * p.tall.sqrt() * 0.42;
        let (left, right) = (lean.min(0.0) - out, lean.max(0.0) + out);
        let high = p.tall + p.deep;
        let step = (side / 360.0).round().max(1.0).max(((right - left).max(high) * eddy) as f64 / 640.0);
        let k = step as f32 / eddy;
        let (w, h) = (((right - left) / k).ceil() as usize + 1, (high / k).ceil() as usize + 1);
        let mut a = vec![0.0; w * h];
        for (y, row) in a.chunks_exact_mut(w).enumerate() {
            p.row(p.tall - (y as f32 + 0.5) * k, left + 0.5 * k, k, t as f32, row);
        }
        Some(Patch { corner: mid + ((left * eddy) as f64, (-p.tall * eddy) as f64), step, size: (w, h), a })
    }

    fn ground(&self, film: &Film, k: usize, side: f64) -> Behind {
        let dur = film.scenes[k].dur;
        let t = (self.air.show.0.max(0.0) as f64 + 0.7).min(dur - 0.01).max(0.0);
        let shot = crate::draw::alone(film, k, t);
        let patch = find(film, k, &shot, (0, 0), &self.wants).and_then(|s| self.patch(s.shown(), t, side, true));
        let mut out = Behind::new();
        if let Some(p) = patch {
            let px = crate::draw::Canvas::new(film).draw(&shot.ops, true).to_vec();
            let (w, h) = (film.w as usize, film.h as usize);
            for (i, a) in p.a.iter().enumerate().filter(|x| *x.1 > 0.0) {
                let at = p.corner + (((i % p.size.0) as f64 + 0.5) * p.step, ((i / p.size.0) as f64 + 0.5) * p.step);
                if at.x < 0.0 || at.y < 0.0 || at.x as usize >= w || at.y as usize >= h {
                    continue;
                }
                out.add(&px[(at.y as usize * w + at.x as usize) * 4..][..4], *a);
            }
        }
        out
    }
}

pub fn draw(film: &Film, k: usize, t: f64, out: &mut Shot, first: usize, start: usize) {
    let side = film.w.min(film.h) as f64;
    for s in &film.scenes[k].steam {
        let Some(spot) = find(film, k, out, (first, start), &s.wants).filter(|p| p.seen() > 0.01) else { continue };
        let Some(p) = s.patch(spot.shown(), t, side, false).filter(|p| p.a.iter().any(|a| *a > 0.002)) else { continue };
        let tone = s.air.tone(s.light.get_or_init(|| s.ground(film, k, side)).light(), [1.0; 3]);
        let mut map = Pixmap::new(p.size.0 as u16, p.size.1 as u16);
        for (to, a) in map.data_mut().iter_mut().zip(&p.a).filter(|x| *x.1 > 0.0) {
            let (tone, a) = (tone.at(*a), (a * tone.thick).min(0.95));
            let [r, g, b] = tone.map(|c| (c * a + 0.5) as u8);
            *to = PremulRgba8 { r, g, b, a: (a * 255.0 + 0.5) as u8 };
        }
        let tag = crate::film::hash(format!("{:x} {} {:?} {:?}", s.tag, t.to_bits(), p.size, p.corner).as_bytes());
        let place = Affine::translate(p.corner.to_vec2()) * Affine::scale(p.step);
        let path = place.transform_rect_bbox(Rect::new(0.0, 0.0, p.size.0 as f64, p.size.1 as f64)).to_path(0.1);
        out.ops.push(Op::Draw(Shape2::Image(crate::clip::Pic::held(Arc::new(map), tag), tag, path, place), Paint::Solid(Color::WHITE), Affine::IDENTITY, spot.seen() as f32));
    }
}

impl Patch {
    fn dense(&self, r: &Rect) -> bool {
        let (w, h) = self.size;
        let cell = |v: f64, n: usize| (v / self.step).clamp(0.0, n as f64) as usize;
        let (x0, x1, y0, y1) = (cell(r.x0 - self.corner.x, w), cell(r.x1 - self.corner.x, w), cell(r.y0 - self.corner.y, h), cell(r.y1 - self.corner.y, h));
        (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).any(|(x, y)| self.a[y * w + x] > 0.15)
    }
}

fn stages(film: &Film, k: usize) -> impl Iterator<Item = (usize, Arc<Option<World>>)> {
    film.scenes[k].nodes.iter().enumerate().filter_map(|(j, n)| match &n.kind {
        Kind::Clip(c) => c.spots.as_ref().map(|s| (j, s.world.get())),
        _ => None,
    })
}

fn met(film: &Film, k: usize, t: f64) -> Vec<(String, String)> {
    let (scene, size) = (&film.scenes[k], (film.w as f64, film.h as f64));
    let shot = crate::draw::alone(film, k, t);
    let mut all: Vec<(String, usize, Patch)> = vec![];
    for (j, w) in stages(film, k) {
        let Some(f) = shot.facts.iter().find(|f| f.node == j && f.opacity > 0.3) else { continue };
        let place = crate::style::seat(f.rect, size, &scene.nodes[j].style);
        for (name, c) in w.as_ref().as_ref().map_or(vec![], |w| w.steam_seen(t, film.w as usize, film.h as usize)) {
            all.push((name, f.order + 1, Patch { corner: place * Point::ZERO, step: c.step as f64 * place.determinant().abs().sqrt(), size: (c.w, c.h), a: c.a }));
        }
    }
    for s in &scene.steam {
        let patch = find(film, k, &shot, (0, 0), &s.wants).and_then(|p| s.patch(p.shown(), t, size.0.min(size.1), false));
        all.extend(patch.map(|p| (format!("the {} on {}", s.air.name(), s.on), 0, p)));
    }
    all.into_iter().filter_map(|(name, from, p)| {
        let f = shot.facts.iter().find(|f| f.order >= from && f.opacity > 0.3 && !scene.nodes[f.node].quiet && f.ink.iter().any(|r| p.dense(r)))?;
        Some((name, scene.nodes[f.node].label.clone()))
    }).collect()
}

fn shown(film: &Film) -> Vec<(String, f32, String)> {
    let mut out = vec![];
    let side = film.w.min(film.h) as f64;
    for (k, s) in film.scenes.iter().enumerate() {
        let mut all: Vec<(String, f32, &str)> = stages(film, k).flat_map(|(_, w)| w.as_ref().as_ref().map_or(vec![], |w| w.steam_shades(film.w as usize, film.h as usize))).collect();
        for x in &s.steam {
            let begin = x.air.show.0.max(0.0) as f64;
            let most = [1.0, 2.0].iter().filter_map(|a| {
                let t = (begin + a).min(s.dur - 0.01).max(0.0);
                let shot = crate::draw::alone(film, k, t);
                Some(x.patch(find(film, k, &shot, (0, 0), &x.wants)?.shown(), t, side, true)?.a.into_iter().fold(0.0, f32::max))
            }).fold(0.0, f32::max);
            all.push((format!("the {} on {}", x.air.name(), x.on), x.air.shade(x.light.get_or_init(|| x.ground(film, k, side)), most), if x.at.is_some() { "the point given" } else { "its top" }));
        }
        out.extend(all.into_iter().map(|(name, far, from)| (format!("{}: {name}", s.id), far, from.to_string())));
    }
    out
}

pub fn shades(film: &Film) -> Vec<String> {
    shown(film).into_iter().map(|(name, far, from)| format!("{name} starts at {from} and differs from its ground by {far:.0} of 255 steps at its thickest")).collect()
}

const FAINT: f32 = 20.0;

fn faint(film: &Film) -> Vec<String> {
    shown(film).into_iter().filter(|s| s.1 < FAINT).map(|(name, far, _)| format!("{name} hardly shows on this ground: {far:.0} of 255 steps at its thickest. It shows on a darker ground")).collect()
}

pub fn clear(text: String, path: &std::path::Path) -> (String, String) {
    let read = |s: &str| crate::film::read(s, path).ok().map(|r| r.0);
    let over = |f: &Film| -> Vec<String> { (0..f.scenes.len()).flat_map(|k| (0..(f.scenes[k].dur * 4.0) as usize).flat_map(move |i| met(f, k, i as f64 * 0.25)).map(|m| m.0).collect::<Vec<_>>()).collect() };
    if !text.contains("<steam ") {
        return (text, String::new());
    }
    let mut out = text;
    for size in ["0.8", "0.65", "0.5", "0.4"] {
        let Some(film) = read(&out) else { break };
        let bad = over(&film);
        if bad.is_empty() {
            break;
        }
        out = out.lines().map(|l| {
            let tag = l.trim_start();
            let on = crate::things::value(tag.trim_start_matches("<steam "), "on").unwrap_or("");
            if !tag.starts_with("<steam ") || !bad.iter().any(|b| b.ends_with(&format!(" on {on}"))) {
                return format!("{l}\n");
            }
            let had = crate::things::value(tag.trim_start_matches("<steam "), "size").map(|v| format!(" size=\"{v}\""));
            let l = had.map_or(l.to_string(), |h| l.replacen(&h, "", 1));
            format!("{}\n", l.replacen("/>", &format!(" size=\"{size}\"/>"), 1))
        }).collect();
    }
    let said = read(&out).map_or(vec![], |f| faint(&f)).join("\n");
    (out, if said.is_empty() { said } else { format!("{said}\n") })
}

pub fn notes(film: &Film, src: Option<&str>) -> Vec<String> {
    let mut out = vec![];
    for (k, s) in film.scenes.iter().enumerate() {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(c), .. }) = &n.kind else { continue };
            for (text, from, to) in c.world.get().as_ref().as_ref().map_or(vec![], |w| w.steam_facts(s.dur, film.w as usize, film.h as usize)) {
                out.push(format!("{}, {:.1} to {:.1} s: {text}", s.id, s.start + from, s.start + to.min(s.dur)));
            }
        }
        let steams = !s.steam.is_empty() || stages(film, k).any(|(_, w)| w.as_ref().as_ref().is_some_and(|w| w.steams_here()));
        let mut told: Vec<String> = vec![];
        for t in (0..if steams { (s.dur * 2.0) as usize } else { 0 }).map(|i| i as f64 * 0.5) {
            for (name, who) in met(film, k, t) {
                if !told.contains(&name) {
                    out.push(format!("{}: {name} and the words {who} share a place at {:.1} s", s.id, s.start + t));
                    told.push(name);
                }
            }
        }
    }
    out.extend(faint(film));
    let text = src.unwrap_or("").to_lowercase();
    let speaks = text.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "steam" | "steams" | "steaming" | "steamy"));
    if speaks && text.contains("<particles") && !text.contains("<steam") {
        out.push("this film speaks of steam and has <particles>. If they are the steam: <steam on=\"#cup\"/> draws it as one body that rises from the thing itself".into());
    }
    out
}
