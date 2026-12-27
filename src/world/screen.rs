use super::{Ink, Live, Mat, Mesh, Tex, V3, World, add, cross, dot, levels, mul, norm, sub};
use crate::film::{Film, Kind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use vello_cpu::kurbo::Affine;

const LONG: f64 = 2600.0;
const HTML: f64 = 1800.0;
const KEEP: usize = 3;
const PACE: f64 = 0.25;
const LIVE: [&str; 15] = ["{", "animation", "motion", "at=", "split", "count-", "<video", "<world", "<story", "path=", "morph", "until", "<parts", "<script", "becomes"];

pub struct Sheet {
    at: Affine,
    size: (u16, u16),
    from: f64,
}

#[derive(Default)]
pub struct Kept(std::sync::Mutex<Vec<(u64, Arc<Tex>)>>);

static ASKED: AtomicUsize = AtomicUsize::new(0);
static PAINTED: AtomicUsize = AtomicUsize::new(0);
pub static SENT: AtomicUsize = AtomicUsize::new(0);

pub fn times() -> Option<String> {
    let [asked, painted, sent] = [&ASKED, &PAINTED, &SENT].map(|n| n.load(Ordering::Relaxed));
    (asked > 0).then(|| format!("Pictures on 3D things that move: asked for {asked} times, painted {painted} times, sent to the chip {sent} times"))
}

impl Live {
    pub(super) fn seen(&self, t: f64) -> Arc<Tex> {
        ASKED.fetch_add(1, Ordering::Relaxed);
        let (shot, size) = match &self.sheet {
            Some(s) => (s.shot(&self.film, t), s.size),
            None => (crate::draw::shot(&self.film, t.clamp(0.0, (self.film.dur - 0.001).max(0.0))), (self.film.w, self.film.h)),
        };
        let key = crate::draw::same_in_sight(&shot.ops, size);
        if let Ok(mut all) = self.kept.0.lock()
            && let Some(i) = all.iter().position(|k| k.0 == key) {
            let had = all.remove(i);
            all.push(had.clone());
            return had.1;
        }
        PAINTED.fetch_add(1, Ordering::Relaxed);
        let tex = Arc::new(match &self.sheet {
            Some(s) => s.drawn(&shot),
            None => super::drawn(&self.film, &shot),
        });
        if let Ok(mut all) = self.kept.0.lock() {
            if all.len() >= KEEP {
                all.remove(0);
            }
            all.push((key, tex.clone()));
        }
        tex
    }
}

pub struct Shows {
    source: Option<(u32, u32)>,
    each: f64,
    size: (u16, u16),
    cropped: f64,
    ends: Option<f64>,
    words: Vec<(f64, String, f64)>,
}

pub struct Seen {
    pub name: String,
    pub text: String,
    pub words: Option<(f64, f64, String)>,
    pub slant: Option<(f64, f64, f64)>,
}

impl Sheet {
    fn new(source: (f64, f64), aspect: f64, contain: bool, most: f64, from: f64) -> (Sheet, f64) {
        let (w, h) = source;
        let wide = if contain { w.max(h * aspect) } else { w.min(h * aspect) };
        let high = wide / aspect;
        let k = most.max(72.0 / wide.min(high));
        let size = ((wide * k).round().clamp(16.0, 8192.0), (high * k).round().clamp(16.0, 8192.0));
        let at = Affine::translate((size.0 / 2.0, size.1 / 2.0)) * Affine::scale(k) * Affine::translate((-w / 2.0, -h / 2.0));
        let cropped = if contain { 0.0 } else { 1.0 - (wide * high) / (w * h) };
        (Sheet { at, size: (size.0 as u16, size.1 as u16), from }, cropped.max(0.0))
    }

    fn shot(&self, film: &Film, t: f64) -> crate::draw::Shot {
        let t = (t - self.from).clamp(0.0, (film.dur - 0.001).max(0.0));
        crate::draw::placed(film, t, self.at, (self.size.0 as f64, self.size.1 as f64))
    }

    fn painted(&self, film: &Film, t: f64) -> Tex {
        self.drawn(&self.shot(film, t))
    }

    fn drawn(&self, shot: &crate::draw::Shot) -> Tex {
        let (w, h) = self.size;
        let mut cv = crate::draw::Canvas::window(w, h);
        let raw = cv.draw(&shot.ops, true);
        let px = levels(w as u32, h as u32, raw.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect());
        Tex { w: w as u32, h: h as u32, px: Ink::small(Arc::new(px), [1.0; 3]), a: None }
    }

    fn words(&self, film: &Film, long: f64) -> Vec<(f64, String, f64)> {
        let mut out = vec![];
        for i in 0..=(long / 0.5) as usize {
            let t = i as f64 * 0.5;
            for f in &self.shot(film, t).facts {
                let Kind::Text(x) = &film.scenes[f.scene].nodes[f.node].kind else { continue };
                let whole = vello_cpu::kurbo::Rect::new(0.0, 0.0, self.size.0 as f64, self.size.1 as f64);
                if f.opacity < 0.5 || f.rect.intersect(whole).area() < f.rect.area() * 0.5 || x.words.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
                    continue;
                }
                if let Some(l) = f.letters.first() {
                    out.push((t, x.words.split_whitespace().take(5).collect::<Vec<_>>().join(" "), l.1 / self.size.1 as f64));
                }
            }
        }
        out
    }
}

fn even(v: f64) -> f64 {
    ((v / 2.0).round() * 2.0).clamp(64.0, 4096.0)
}

fn faced(mesh: &mut Mesh, tex: Tex, glare: f32) {
    let top = mesh.pos.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
    let front: Vec<u32> = mesh.tri.iter().map(|t| !t.iter().all(|k| mesh.pos[*k as usize][2] > top - 1e-5 && mesh.nor[*k as usize][2] > 0.9) as u32).collect();
    mesh.tri_mat.iter_mut().zip(front).for_each(|(m, f)| *m = f as _);
    mesh.mats = vec![Mat { texture: Some(Arc::new(tex)), screen: Some(glare), ..Mat::plain([1.0; 3]) }, Mat::plain([0.0; 3])];
}

pub(super) fn put(mesh: &mut Mesh, c: scraper::ElementRef, dir: &Path, long: f64) -> Result<(Option<Live>, Shows), String> {
    let get = |k: &str| c.value().attr(k);
    let place = "<thing> screen";
    let span = |c: usize| mesh.pos.iter().map(|p| p[c]).fold(f32::MIN, f32::max) - mesh.pos.iter().map(|p| p[c]).fold(f32::MAX, f32::min);
    let aspect = (span(0) / span(1).max(1e-6)) as f64;
    let contain = get("data-fit") == Some("contain");
    let glare = get("data-glare").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let time = |k: &str| get(&format!("data-{k}")).map_or(Ok(0.0), |v| v.trim().parse::<f64>().or_else(|_| crate::style::seconds(v)).map_err(|_| format!("{place} {k}=\"{v}\" is a time, like {k}=\"1.5s\"")));
    let (from, skip) = (time("start")?, time("skip")?);
    let file = get("data-screen").unwrap_or("");
    let moving = crate::sound::moving(file);
    let filled = |tag: &str, more: &str, w: f64, h: f64| format!("<{tag} src=\"{file}\"{more} style=\"position:absolute; left:0; top:0; width:{w}px; height:{h}px; object-fit:fill\">{}", if tag == "video" { "</video>" } else { "" });
    let (html, size, source, dur, ends) = if moving {
        let path = crate::film::inside(dir, file).map_err(|m| format!("{place} {m}"))?;
        let wish = crate::clip::Wish { skip: 0.0, start: 0.0, length: 0.1, speed: crate::ramp::Ramp::plain(1.0), repeat: false, most: (4096, 4096), fps: 30 };
        let clip = crate::clip::open(&dir.join(".postyframes"), &path, &wish).map_err(|m| format!("{place} {m}"))?;
        let (w, h) = (clip.size.0 as f64, clip.size.1 as f64);
        let k = (LONG / w.max(h)).min(1.0).max(64.0 / w.min(h));
        let (sw, sh) = (even(w * k), even(h * k));
        let turns = get("data-loop").is_some();
        let run = clip.shot.as_ref().map(|s| s.long).filter(|l| *l > 0.0).unwrap_or(long) - skip;
        if run <= 0.05 {
            return Err(format!("{place} skip: \"{file}\" is only {:.1} s long", run + skip));
        }
        let left = (long - from).max(0.1);
        let ends = (!turns && run < left - 0.15).then_some(from + run);
        (filled("video", &format!(" skip=\"{skip}s\"{}", if turns { " loop" } else { "" }), sw, sh), (sw, sh), Some((w as u32, h as u32)), if turns { left } else { left.min(run) }, ends)
    } else if file.to_ascii_lowercase().ends_with(".svg") {
        let (w, h) = (1200.0, even(1200.0 / aspect));
        (filled("img", "", w, h).replace("object-fit:fill", if contain { "object-fit:contain" } else { "object-fit:cover" }), (w, h), None, long, None)
    } else if !file.is_empty() {
        let bytes = crate::film::fetch(dir, file).map_err(|m| format!("{place}: {m}"))?;
        let img = crate::film::upright(&bytes).ok_or_else(|| format!("{place} {}", crate::film::unread(&bytes, file)))?;
        let (w, h) = (img.width() as f64, img.height() as f64);
        let k = (LONG / w.max(h)).min(1.0).max(64.0 / w.min(h));
        let (sw, sh) = (even(w * k), even(h * k));
        (filled("img", "", sw, sh), (sw, sh), Some((w as u32, h as u32)), 1.0, None)
    } else {
        let skin = c.children().filter_map(scraper::ElementRef::wrap).find(|k| k.value().name() == "skin").ok_or_else(|| format!("{place} has nothing to show"))?;
        let num = |n: &str| skin.value().attr(n).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).map(|v| v.clamp(16.0, 4096.0));
        let usual = get("data-wide").and_then(|v| v.parse().ok()).unwrap_or(390.0);
        let (w, h) = match (num("width"), num("height")) {
            (Some(w), Some(h)) => (w, h),
            (None, Some(h)) => ((h * aspect).round(), h),
            (w, None) => (w.unwrap_or(usual), (w.unwrap_or(usual) / aspect).round()),
        };
        (skin.inner_html(), (even(w), even(h)), None, long, None)
    };
    let html_own = file.is_empty();
    let most = if html_own { ((HTML / size.0.max(size.1)) * 2.0).round().clamp(2.0, 8.0) / 2.0 } else { 1.0 };
    let src = format!("<film width=\"{}\" height=\"{}\" fps=\"30\"><scene duration=\"{dur}s\">{html}</scene></film>", size.0, size.1);
    let (film, said) = crate::film::inner(&src, &dir.join("skin.html")).map_err(|m| format!("{place}: {m}"))?;
    if let Some(p) = said.iter().find(|p| p.error && p.code != "dead-time") {
        return Err(format!("{place}: {}", p.text));
    }
    let (sheet, cropped) = Sheet::new(size, aspect, contain, most, from);
    let shows = Shows {
        source,
        each: source.map_or(1.0, |s| s.0 as f64 / size.0) / sheet.at.as_coeffs()[0],
        size: sheet.size,
        cropped,
        ends,
        words: if html_own { sheet.words(&film, long) } else { vec![] },
    };
    faced(mesh, sheet.painted(&film, 0.0), glare);
    let lives = moving || html_own && LIVE.iter().any(|w| html.contains(w));
    let live = lives.then(|| {
        let mut l = Live::new(film, dur);
        l.runs.iter_mut().for_each(|r| *r = (r.0 + from, (r.1 + from).min(long)));
        l.sheet = Some(sheet);
        l
    });
    Ok((live.filter(|l| !l.runs.is_empty()), shows))
}

struct Spot {
    t: f64,
    wide: f64,
    high: f64,
    angle: f64,
}

impl World {
    fn face_at(&self, who: usize, t: f64, w: f64, h: f64) -> Option<Spot> {
        if self.fades(t)[who] < 0.5 {
            return None;
        }
        let pick: Vec<bool> = (0..self.things.len()).map(|k| k == who).collect();
        let lits = self.set_of(t, false, Some(&pick));
        let area = |p: &[V3; 3]| { let c = cross(sub(p[1], p[0]), sub(p[2], p[0])); dot(c, c) };
        let l = lits.iter().filter(|l| l.who == who && l.mat == 0).max_by(|a, b| area(&a.p).total_cmp(&area(&b.p)))?;
        let (a, b) = ([0, 1].map(|c| l.uv[1][c] - l.uv[0][c]), [0, 1].map(|c| l.uv[2][c] - l.uv[0][c]));
        let det = a[0] * b[1] - a[1] * b[0];
        if det.abs() < 1e-12 {
            return None;
        }
        let (e1, e2) = (sub(l.p[1], l.p[0]), sub(l.p[2], l.p[0]));
        let at = |u: f32, v: f32| {
            let (x, y) = (u - l.uv[0][0], v - l.uv[0][1]);
            add(l.p[0], add(mul(e1, (x * b[1] - y * b[0]) / det), mul(e2, (y * a[0] - x * a[1]) / det)))
        };
        let v = self.view(t, w as usize, h as usize);
        let away = norm(sub(v.eye, at(0.5, 0.5)));
        let facing = dot(norm(l.n[0]), away);
        if facing <= 0.02 {
            return None;
        }
        let px = |p: V3| {
            let d = sub(p, v.eye);
            let z = dot(d, v.fwd).max(0.05);
            [((dot(d, v.right) * v.f / v.aspect / z + 1.0) * 0.5) as f64 * w, ((1.0 - dot(d, v.up) * v.f / z) * 0.5) as f64 * h]
        };
        let [p, q, r, s] = [px(at(0.0, 0.0)), px(at(1.0, 0.0)), px(at(1.0, 1.0)), px(at(0.0, 1.0))];
        let m = [(p[0] + q[0] + r[0] + s[0]) / 4.0, (p[1] + q[1] + r[1] + s[1]) / 4.0];
        if m[0] < 0.0 || m[1] < 0.0 || m[0] > w || m[1] > h {
            return None;
        }
        let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        Some(Spot { t, wide: (far(p, q) + far(s, r)) / 2.0, high: (far(p, s) + far(q, r)) / 2.0, angle: (facing.min(1.0) as f64).acos().to_degrees() })
    }

    pub fn screens(&self, long: f64, w: f64, h: f64) -> Vec<Seen> {
        (0..self.things.len()).filter_map(|k| {
            let s = self.things[k].shows.as_ref()?;
            let name = self.told(&[k], false).split(" (its ").next().unwrap_or("").to_string();
            let spots: Vec<Spot> = (0..(long / PACE).ceil() as usize).filter_map(|i| self.face_at(k, i as f64 * PACE, w, h)).collect();
            let Some(big) = spots.iter().max_by(|a, b| (a.wide * a.high).total_cmp(&(b.wide * b.high))) else {
                return Some(Seen { text: format!("{name}: the screen is never seen from the front"), name, words: None, slant: None });
            };
            let (least, most) = spots.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.angle), a.1.max(p.angle)));
            let mut text = format!("{name}: {:.0} x {:.0} px on the frame at {:.1} s, its largest; turned {least:.0} to {most:.0} degrees from the camera", big.wide, big.high, big.t);
            if let Some((a, b)) = s.source {
                text += &format!("; shows {a} x {b}, {:.2} pixels of it for one of the frame", s.size.0 as f64 * s.each / big.wide.max(1.0));
            }
            if s.cropped > 0.005 {
                text += &format!("; {:.0}% of it is cut off (screen-fit=\"contain\" keeps all)", s.cropped * 100.0);
            }
            if let Some(t) = s.ends {
                text += &format!("; the video is over at {t:.1} s and its last picture stays (loop repeats it)");
            }
            let tall = |t: f64, share: f64| spots.iter().filter(|p| (p.t - t).abs() < 0.3).map(|p| p.high * share).reduce(f64::max);
            let words: Vec<(f64, f64, &str)> = s.words.iter().filter_map(|(t, words, share)| Some((*t, tall(*t, *share)?, words.as_str()))).collect();
            let (low, top) = (words.iter().min_by(|a, b| a.1.total_cmp(&b.1)), words.iter().max_by(|a, b| a.1.total_cmp(&b.1)));
            if let Some((a, b)) = low.zip(top) {
                text += &format!("; its words are {:.0} px (\"{}\") to {:.0} px (\"{}\") tall", a.1, a.2, b.1, b.2);
            }
            let (mut run, mut worst): (Option<(f64, f64, f64)>, Option<(f64, f64, f64)>) = (None, None);
            for p in &spots {
                run = (p.angle > 35.0).then(|| run.filter(|r| p.t - r.1 < PACE * 1.5).map_or((p.t, p.t, p.angle), |r| (r.0, p.t, r.2.max(p.angle))));
                if run.is_some_and(|r| worst.is_none_or(|x| r.1 - r.0 > x.1 - x.0)) {
                    worst = run;
                }
            }
            Some(Seen { name, text, words: top.map(|b| (b.0, b.1, b.2.to_string())), slant: worst.filter(|r| r.1 - r.0 > 1.0) })
        }).collect()
    }
}
