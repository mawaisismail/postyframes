use crate::{cause, expect, film, track};
use std::path::Path;

pub use crate::silent::times;

#[derive(Default)]
pub struct Plot {
    pub causes: Vec<(String, String)>,
    pub links: Vec<(String, String)>,
    pub moved: Vec<String>,
    pub falls: Vec<(String, String)>,
    pub deeds: Vec<(String, String)>,
    pub hero: String,
    pub title: String,
    pub under: bool,
}

pub struct Flat {
    pub style: String,
    pub things: String,
    pub hero: String,
    pub plot: Plot,
    pub stays: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Deed {
    Fall,
    Slide,
    Rise,
    Rock,
    Turn,
    Light,
    Steam,
}

struct Beat {
    who: String,
    deed: Deed,
    caused: bool,
    into: Option<String>,
    away: bool,
}

const DEEDS: [(Deed, &[&str]); 6] = [
    (Deed::Fall, &["drops", "drop", "falls", "fall", "lands", "land", "plops", "tumbles"]),
    (Deed::Slide, &["slides", "slide", "rolls", "roll", "arrives", "comes", "drives", "rides", "enters", "glides", "joins"]),
    (Deed::Rise, &["rises", "rise", "grows", "grow", "springs", "pops", "appears", "sprouts", "stands"]),
    (Deed::Rock, &["wobbles", "rings", "ring", "shakes", "jolts", "rocks", "nods", "jumps", "hops", "opens", "bounces"]),
    (Deed::Light, &["lights", "glows", "glow", "switches", "shines", "blinks"]),
    (Deed::Turn, &["spins", "spin", "turns", "turn", "rotates"]),
];

pub fn deed(word: &str) -> bool {
    DEEDS.iter().any(|d| d.1.contains(&word))
}

pub fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

pub fn caused(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    ["when ", "once ", "as soon", "after ", "then ", "that ", "so "].iter().any(|k| s.starts_with(k)) || s.contains(" then ")
}

pub fn shift(v: &str, base: f64, name: &str) -> String {
    let mut out = String::new();
    let mut rest = v;
    while let Some(i) = rest.find("(t, ") {
        out += &rest[..i];
        rest = &rest[i..];
        let Some(end) = rest.find(')') else { break };
        let nums: Vec<Option<f64>> = rest[4..end].split(", ").map(|n| n.parse().ok()).collect();
        if let [Some(a), Some(b)] = nums[..] {
            let at = |x: f64| if (x - base).abs() < 0.005 { name.to_string() } else if x > base { format!("{name} + {}", num(x - base)) } else { format!("{name} - {}", num(base - x)) };
            out += &format!("(t, {}, {})", at(a), at(b));
        } else {
            out += &rest[..=end];
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

fn extent(name: &str) -> (f64, f64, f64, f64) {
    let film = format!("<film width=\"1000\" height=\"1000\" fps=\"10\"><style>film {{ background: #ffffff }}</style><scene duration=\"1s\" style=\"padding: 0px\"><svg viewBox=\"0 0 100 100\" style=\"position: absolute; inset: 0px\"><thing name=\"{name}\" id=\"it\" x=\"50\" y=\"50\" size=\"100\" colors=\"#111111 #222222 #333333 #444444\"/></svg></scene></film>");
    film::read(&film, Path::new("")).ok().and_then(|(f, _)| track::find(&f, "#it", 0).and_then(|w| track::screen(&f, w, 0.5))).map_or((0.0, 10.0, 100.0, 90.0), |r| (r.x0 / 10.0, r.y0 / 10.0, r.x1 / 10.0, r.y1 / 10.0))
}

pub const VIEW: &str = "viewpoint";
pub const REAL: &str = "photocam";

pub fn viewed(seen: &str, head: &str) -> String {
    marked(seen, head, false)
}

pub fn shown(seen: &str, head: &str) -> String {
    marked(seen, head, true)
}

fn marked(seen: &str, head: &str, things: bool) -> String {
    let words = |t: &str| -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = vec![];
        let mut open = false;
        for (i, c) in t.char_indices() {
            if !c.is_alphanumeric() {
                open = false;
                if matches!(c, '.' | ';' | ',' | ':') {
                    out.push((i, ".".into()));
                }
            } else if let (true, Some(w)) = (open, out.last_mut()) {
                w.1.extend(c.to_lowercase());
            } else {
                out.push((i, c.to_lowercase().collect()));
                open = true;
            }
        }
        out
    };
    let all = words(seen);
    let word = |i: usize| all.get(i).map_or("", |w| w.1.as_str());
    let one = |w: &str, list: &[&str]| list.contains(&w);
    let about = words(head).iter().any(|w| one(&w.1, &["camera", "cameras"])) || all.iter().any(|w| one(&w.1, &["shutter", "viewfinder", "dslr", "mirrorless", "polaroid"]));
    if about && !things {
        return seen.to_string();
    }
    let films = |i: usize| {
        let next = (i + 1..all.len()).map(word).find(|w| !w.ends_with("ly") && !one(w, &["that", "which", "then"])).unwrap_or("");
        one(next, &["circles", "circling", "orbits", "flies", "flying", "moves", "moving", "move", "movement", "follows", "following", "travels", "pans", "zooms", "tracks", "glides", "dollies", "pushes", "push", "pulls", "pull", "sweeps", "looks", "holds", "stays", "comes", "goes", "angle", "path", "shot", "view", "rises", "rise", "sinks", "lowers", "tilts", "tilt", "drifts", "hovers", "descends", "climbs", "spirals", "starts", "stops", "flight", "ride", "pan", "zoom", "orbit", "sweep", "feel"])
    };
    let thing = |i: usize| {
        let before: Vec<&str> = (0..i).rev().take(4).map(word).take_while(|w| *w != ".").collect();
        let first = before.iter().position(|w| one(w, &["a", "an", "one", "two", "three", "his", "her", "their", "my", "your", "our"]));
        let apart = before.iter().position(|w| one(w, &["the", "to", "towards", "toward", "at", "of", "past", "with", "and", "as"]));
        let counted = first.is_some_and(|f| apart.is_none_or(|a| f < a));
        let kind = before.first().is_some_and(|w| one(w, &["photo", "digital", "instant", "vintage", "retro", "old", "antique", "analog", "analogue", "toy", "pocket", "compact"]));
        word(i) == "cameras" || kind || one(word(i + 1), &["lens", "strap", "body", "flash", "bag", "shop"]) || counted && !films(i)
    };
    let at: Vec<usize> = (0..all.len()).filter(|i| one(word(*i), &["camera", "cameras"])).collect();
    let real = about || at.iter().any(|i| thing(*i));
    let mut out = seen.to_string();
    for i in at.into_iter().rev().filter(|i| (thing(*i) || real && !films(*i)) == things) {
        out.replace_range(all[i].0..all[i].0 + "camera".len(), if things { REAL } else { VIEW });
    }
    out
}

fn told(seen: &str, find: &dyn Fn(&str) -> Option<String>) -> Vec<Beat> {
    let mut out: Vec<Beat> = vec![];
    let mut last: Option<String> = None;
    for sentence in seen.to_lowercase().split(['.', ';']) {
        let mut due = caused(sentence);
        for clause in sentence.replace(" and ", ", ").replace(" then ", ", then ").split(',') {
            let all: Vec<&str> = clause.split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).collect();
            due |= caused(clause);
            let cue = matches!(all.first(), Some(&("when" | "once" | "after" | "as")));
            let verb = all.iter().position(|w| DEEDS.iter().any(|d| d.1.contains(w)));
            let who = all.iter().take(verb.unwrap_or(all.len())).find_map(|w| find(w));
            if clause.contains("steam") || clause.contains("smoke") {
                if !out.iter().any(|b| b.deed == Deed::Steam) {
                    out.push(Beat { who: "steam".into(), deed: Deed::Steam, caused: due, into: None, away: false });
                }
                continue;
            }
            if let Some(w) = who.clone().or(all.iter().find_map(|w| find(w)).filter(|_| last.is_none())) {
                last = Some(w);
            }
            let (Some(v), false) = (verb, cue) else { continue };
            let Some(who) = who.or(last.clone()).filter(|w| !out.iter().any(|b| b.who == *w)) else { continue };
            let deed = DEEDS.iter().find(|d| d.1.contains(&all[v])).map_or(Deed::Rise, |d| d.0);
            let deed = if deed == Deed::Turn && (clause.contains("turns on") || clause.contains("turn on")) { Deed::Light } else { deed };
            let into = all.iter().skip(v).skip_while(|w| !matches!(**w, "into" | "in" | "inside")).skip(1).filter_map(|w| find(w)).last().filter(|w| deed == Deed::Fall && *w != who);
            let away = all[v..].iter().any(|w| matches!(*w, "off" | "away" | "leaves" | "out"));
            out.push(Beat { who, deed, caused: due, into, away });
            due = false;
        }
    }
    out
}

pub fn flat(seen: &str, (w, h): (f64, f64), long: f64, colors: &str, dark: &str, light: &str, words_over: Option<f64>) -> Option<Flat> {
    let text = seen.split_once(":**").map_or(seen, |b| b.1);
    let all = crate::things::all();
    let low = text.to_lowercase();
    let exact = low.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| all.iter().any(|t| [Some(w), w.strip_suffix("es"), w.strip_suffix('s')].contains(&Some(t.0))));
    let naming = crate::meant::naming(text);
    let find = |word: &str| {
        let bare: Vec<&str> = [Some(word), word.strip_suffix("es"), word.strip_suffix('s')].into_iter().flatten().collect();
        all.iter().find(|t| bare.contains(&t.0)).or_else(|| all.iter().filter(|_| !exact && naming.contains(word)).find(|t| t.1.split_whitespace().any(|k| k.len() > 3 && bare.contains(&k)))).map(|t| t.0.to_string())
    };
    let mut beats = told(text, &|w| if w == VIEW { Some(VIEW.into()) } else { find(w) });
    let mut cast: Vec<String> = vec![];
    for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-') {
        if DEEDS.iter().any(|d| d.1.contains(&word)) {
            continue;
        }
        if let Some(n) = find(word).filter(|n| !cast.contains(n)) {
            cast.push(n);
        }
    }
    let order = cast.clone();
    cast.sort_by_key(|c| !beats.iter().any(|b| b.who == *c));
    cast.truncate(3);
    cast.sort_by_key(|c| order.iter().position(|o| o == c));
    beats.retain(|b| b.deed == Deed::Steam || cast.contains(&b.who));
    let pair = beats.iter().find_map(|b| b.into.clone().filter(|t| cast.contains(t) && cast.contains(&b.who)).map(|t| (b.who.clone(), t)));
    let mut stays = None;
    if let Some((_, home)) = &pair {
        stays = beats.iter().any(|b| b.who == *home && b.away).then(|| home.clone());
        beats.retain(|b| b.who != *home || !matches!(b.deed, Deed::Slide | Deed::Rise | Deed::Fall));
        cast.sort_by_key(|c| c != home);
    }
    let fallen = pair.as_ref().map(|p| p.0.clone());
    cast.retain(|c| Some(c) != fallen.as_ref());
    let hero = cast.first()?.clone();
    if !beats.iter().any(|b| b.deed != Deed::Steam) {
        return None;
    }
    let share: &[f64] = match cast.len() { 1 => &[0.8], 2 => &[0.54, 0.34], _ => &[0.42, 0.26, 0.22] };
    let floor = (h * 0.87).round();
    let boxes: Vec<(f64, (f64, f64, f64, f64))> = cast.iter().zip(share).map(|(n, s)| {
        let e = extent(n);
        ((w * s / (e.2 - e.0)).min(floor * if *s > 0.4 { 0.86 } else { 0.6 } / (e.3 - e.1)) * 100.0, e)
    }).collect();
    let used: f64 = boxes.iter().map(|(k, e)| k * (e.2 - e.0) / 100.0).sum();
    let gap = ((w - used) / (cast.len() + 1) as f64).min(w * 0.08);
    let mut x = (w - used - gap * (cast.len() - 1) as f64) / 2.0;
    let mut cast = cast;
    let mut boxes = boxes;
    if let Some(f) = &fallen {
        let e = extent(f);
        let (size, own) = boxes[0];
        let most = (size * (own.2 - own.0) * 0.62 / (e.2 - e.0)).min(size * (own.3 - own.1) * 0.8 / (e.3 - e.1));
        cast.insert(0, f.clone());
        boxes.insert(0, (most, e));
    }
    let mut out = Flat { style: String::new(), things: format!("      <g style=\"animation: float 3s ease-in-out infinite alternate\">\n      <rect id=\"floor\" x=\"-400\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#{dark}\" opacity=\"0.16\"/>\n", floor, w + 800.0, h * 1.2), hero: hero.clone(), stays, plot: Plot { hero: format!("#{hero}"), ..Default::default() } };
    let spread = (long * 0.62 / beats.len() as f64).clamp(0.5, 2.0);
    let mut at: Vec<(String, String)> = vec![];
    let mut clock: Vec<f64> = vec![];
    let mut free = 0.2;
    for (i, b) in beats.iter().enumerate() {
        let before = i.checked_sub(1).map(|k| &beats[k]);
        let words = before.map_or("0.2s".to_string(), |p| {
            let event = if p.deed == Deed::Fall { "lands" } else { "ends" };
            let wait = if b.caused { 0.0 } else { (spread - 0.8).max(0.2) };
            free += wait;
            let cause = format!("#{} {event}", p.who);
            out.plot.links.push((cause.clone(), format!("#{}", b.who)));
            if wait > 0.0 { format!("{cause} + {}s", num(wait)) } else { cause }
        });
        if i > 0 {
            out.plot.causes.push((words.clone(), format!("{}s", num(0.2 + i as f64 * spread))));
        }
        if b.deed == Deed::Fall {
            out.plot.falls.push((format!("#{}", b.who), "#floor".into()));
        } else if b.deed != Deed::Steam {
            out.plot.moved.push(format!("#{}", b.who));
        }
        at.push((b.who.clone(), words));
        clock.push(free);
        free += match b.deed {
            Deed::Fall => 0.6,
            Deed::Rise => 0.8,
            Deed::Turn | Deed::Steam => 1.2,
            Deed::Light => 1.0,
            _ => 0.9,
        };
    }
    let mut steam = String::new();
    for (n, (name, (size, e))) in cast.iter().zip(&boxes).enumerate() {
        let inside = fallen.as_ref() == Some(name);
        let n = if fallen.is_some() { n.saturating_sub(1) } else { n };
        let wide = size * (e.2 - e.0) / 100.0;
        let first_x = x;
        if inside {
            x += (boxes[1].0 * (boxes[1].1.2 - boxes[1].1.0) / 100.0 - wide) / 2.0;
        }
        let (cx, cy) = (x + wide / 2.0 - ((e.0 + e.2) / 2.0 - 50.0) * size / 100.0, floor - (e.3 - 50.0) * size / 100.0 + 1.0);
        let beat = beats.iter().position(|b| b.who == *name);
        let when = beat.map_or(String::new(), |k| if beats[k].deed == Deed::Fall {
            let words = &at[k].1;
            let (base, wait) = words.rsplit_once(" + ").map_or(if words.starts_with('#') { (words.as_str(), 0.0) } else { ("", words.trim_end_matches('s').parse().unwrap_or(0.0)) }, |(a, b)| (a, b.trim_end_matches('s').parse::<f64>().unwrap_or(0.0)));
            let wait = num(wait + 0.6);
            let said = if base.is_empty() { format!("{wait}s") } else { format!("{base} + {wait}s") };
            if !base.is_empty() {
                out.plot.causes.push((said.clone(), format!("{}s", num(0.8 + k as f64 * spread))));
            }
            let high = words_over.map(|gap| (cy - (50.0 - e.1) * size / 100.0 + gap).max(h * 0.04));
            high.map_or(format!(" lands=\"{said}\""), |d| format!(" lands=\"{}s {}\"", num(clock[k] + 0.6), num(d.round())))
        } else {
            format!(" at=\"{}\"", at[k].1)
        });
        let opens = n == 0 && beat == Some(0) && matches!(beats[0].deed, Deed::Rise | Deed::Slide);
        let when = if opens { String::new() } else { when };
        let base = format!("transform-origin: {}px {}px", num(x + wide / 2.0), floor);
        let how = match beat.map(|k| beats[k].deed) {
            Some(Deed::Fall) => String::new(),
            Some(Deed::Slide) if opens => {
                let from = -(x + wide * 0.55);
                out.style += &format!("    @keyframes come {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", num(from));
                " style=\"animation: come 1.1s soft both\"".to_string()
            }
            Some(Deed::Rise) if opens => {
                out.style += "    @keyframes up { from { transform: scaleY(0.45) } to { transform: scaleY(1) } }\n";
                format!(" style=\"animation: up 0.9s 0.2s soft both; {base}\"")
            }
            Some(Deed::Slide) => {
                let left = n == 0 && cast.len() > 1;
                let name = if left { "in-left" } else { "in-right" };
                if !out.style.contains(name) {
                    out.style += &format!("    @keyframes {name} {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", if left { -w } else { w });
                }
                format!(" style=\"animation: {name} 0.9s soft both\"")
            }
            Some(Deed::Rise) => format!(" style=\"animation: grow 0.8s soft both; {base}\""),
            Some(Deed::Rock) => format!(" style=\"animation: wobble 0.9s both; {base}\""),
            Some(Deed::Turn) => " style=\"animation: spin 1.2s soft both\"".to_string(),
            Some(Deed::Light) => " style=\"animation: pulse 0.5s 2 both\"".to_string(),
            _ => String::new(),
        };
        let thing = format!("<thing name=\"{name}\" id=\"{name}\" x=\"{}\" y=\"{}\" size=\"{}\" colors=\"{colors}\"{when}{how}/>", num(cx), num(cy), num(*size));
        let beside = beat.filter(|k| words_over.is_some() && beats[*k].deed == Deed::Fall).map(|k| {
            let left = x + wide / 2.0 <= w / 2.0;
            let out_by = if k == 0 { 0.0 } else { wide * 0.3 };
            let from = if left { -(x + wide + out_by) } else { w - x + out_by };
            let (time, wait) = if k == 0 { (clock[0] + 0.6, 0.0) } else { (0.6, clock[k]) };
            out.style += &format!("    @keyframes beside-{name} {{ from {{ transform: translateX({}px) }} to {{ transform: translateX(0px) }} }}\n", num(from.round()));
            format!("<g style=\"animation: beside-{name} {}s {}s ease-out both\">", num(time), num(wait))
        });
        out.things += &beside.map_or(format!("      {thing}\n"), |g| format!("      {g}{thing}</g>\n"));
        if n == 0 && !inside {
            if let Some(k) = beats.iter().position(|b| b.deed == Deed::Steam) {
                let (top, mid) = (floor - size * (e.3 - e.1) / 100.0, x + wide / 2.0);
                let tall = (top * 0.7).clamp(h * 0.06, h * 0.22);
                let line = |dx: f64| format!("M{} {}c{k} -{a} -{k} -{b} 0 -{c}", num(mid + dx), num(top - h * 0.02), k = num(wide * 0.09), a = num(tall * 0.35), b = num(tall * 0.65), c = num(tall));
                steam = format!("      <path id=\"steam\" d=\"{}{}{}\" fill=\"none\" stroke=\"#{light}\" stroke-width=\"{}\" stroke-linecap=\"round\" at=\"{}\" style=\"animation: draw 1.2s both\"/>\n", line(-wide * 0.14), line(0.0), line(wide * 0.14), num(w * 0.013), at[k].1);
            }
        }
        x = if inside { first_x } else { x + wide + gap };
    }
    out.things += &steam;
    out.things += "      </g>\n";
    Some(out)
}

fn drop_line(film: &str, n: usize) -> String {
    film.lines().enumerate().filter(|l| l.0 + 1 != n).map(|l| format!("{}\n", l.1)).collect()
}

pub fn faulty(text: &str, plot: &Plot, codes: &[&str]) -> bool {
    let text = settle(text.to_string(), plot, Path::new(""));
    let Ok((film, _)) = film::read(&text, Path::new("")) else { return true };
    let main = film.scenes[0].id.clone();
    crate::check::check(&film).iter().any(|p| p.place == main && codes.contains(&p.code))
}

pub fn settle(text: String, plot: &Plot, out: &Path) -> String {
    let mut text = text;
    let mut film = None;
    for turn in 0..=plot.causes.len() {
        let Ok((f, bad)) = film::read(&text, out) else { return text };
        let wrong: Vec<_> = bad.iter().filter(|p| p.code == "cause").collect();
        if wrong.is_empty() {
            film = Some(f);
            break;
        }
        let mut any = false;
        for (words, plain) in &plot.causes {
            let quoted = format!("\"{words}\"");
            if text.contains(&quoted) && (turn == plot.causes.len() || wrong.iter().any(|p| p.text.contains(words.as_str()))) {
                text = text.replace(&quoted, &format!("\"{plain}\""));
                any = true;
            }
        }
        if !any {
            return text;
        }
    }
    let Some(film) = film else { return text };
    let mut lines: Vec<String> = vec![];
    let who = |id: &str| track::find(&film, id, 0);
    let live = |words: &str| film.causes.iter().any(|c| c.words.starts_with(words));
    for (thing, ground) in &plot.falls {
        if ground.is_empty() {
            let begun = film.causes.iter().find(|c| c.words == format!("{thing} lands")).map(|c| c.film).or_else(|| crate::loft::at(&text, thing)).is_some_and(|t| t < 0.5);
            lines.push(format!("<expect what=\"{thing}\" moves=\"down {}\" to=\"{thing} lands\"/>", if begun { "1" } else { "3" }));
        } else {
            lines.push(format!("<expect what=\"{thing}\" touches=\"{ground}\" at=\"{thing} lands\"/>"));
        }
    }
    for id in plot.moved.iter().filter(|m| !plot.falls.iter().any(|f| f.0 == **m)) {
        let Some(w) = who(id) else { continue };
        let Some(g) = track::life(&film, w).goes.first().copied().filter(|g| !g.open) else { continue };
        let place = |t: f64| if w.solid() { let c = track::clouds(&film, w, t).concat(); (!c.is_empty()).then(|| track::mid(&c)).map(|m| (m[0], -m[1])) } else { track::screen(&film, w, t).map(|r| (r.center().x, r.center().y)) };
        let (Some(a), Some(b)) = (place(g.from.max(0.0)), place(g.to)) else { continue };
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let far = x.abs().max(y.abs());
        if far >= if w.solid() { 0.3 } else { film.w.min(film.h) as f64 * 0.12 } {
            let way = if x.abs() >= y.abs() { if x > 0.0 { "right" } else { "left" } } else if y > 0.0 { "down" } else { "up" };
            let much = if w.solid() { num((far * 9.0).floor() / 10.0) } else { format!("{}px", (far * 0.09).floor() * 10.0) };
            lines.push(format!("<expect what=\"{id}\" moves=\"{way} {much}\" from=\"{id} starts\" to=\"{id} ends\"/>"));
        }
    }
    for (a, b) in plot.links.iter().filter(|l| live(&l.0)) {
        lines.push(format!("<expect what=\"{a}\" before=\"{b}\"/>"));
    }
    if let Some(w) = who(&plot.hero) {
        let at = film.scenes[w.scene()].dur * 0.5;
        let frame = vello_cpu::kurbo::Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
        if let Some(r) = track::screen(&film, w, at).map(|r| r.intersect(frame)).filter(|r| r.width() > 0.0 && r.height() > 0.0) {
            let share = (r.area() / frame.area() * 90.0).floor();
            if share >= 3.0 {
                lines.push(format!("<expect what=\"{}\" fills=\"{share}%\" at=\"{}s\"/>", plot.hero, num(at)));
            }
        }
        lines.push(format!("<expect what=\"{}\" stays=\"in frame\"/>", plot.hero));
    }
    let close = (!plot.title.is_empty()).then(|| format!("<expect what=\"{}\" still=\"1s\"/>", plot.title));
    let mark = "  </scene>";
    let put = |text: &str, at: usize, list: &[String]| format!("{}{}{}", &text[..at], list.iter().map(|l| format!("    {l}\n")).collect::<String>(), &text[at..]);
    if let (Some(i), Some(c)) = (text.rfind(mark), close) {
        text = put(&text, i, &[c]);
    }
    if let Some(i) = text.find(mark) {
        text = put(&text, i, &lines);
    }
    text
}

fn lower(line: &str, told: &str) -> Option<String> {
    let had = |key: &str| line.split(&format!("{key}=\"")).nth(1)?.split('"').next().map(str::to_string);
    if let Some(v) = had("fills") {
        let real: f64 = told.split("its box fills ").nth(1)?.split('%').next()?.parse().ok()?;
        let now = (real * 0.9).floor();
        return (now >= 3.0).then(|| line.replacen(&format!("fills=\"{v}\""), &format!("fills=\"{now}%\""), 1));
    }
    let v = had("moves")?;
    let (way, far) = v.split_once(' ')?;
    let part = told.split("it goes ").nth(1)?.split([',', ';']).next()?;
    let real: f64 = part.split(" and ").find(|p| p.contains(way))?.split(' ').next()?.parse().ok()?;
    let (now, least) = if far.ends_with("px") { (format!("{}px", (real * 0.09).floor() * 10.0), 20.0) } else { (num((real * 9.0).floor() / 10.0), 0.2) };
    (real >= least).then(|| line.replacen(&format!("moves=\"{v}\""), &format!("moves=\"{way} {now}\""), 1))
}

pub fn renew(text: String, out: &Path) -> (String, String) {
    let mut text = text;
    let mut last = None;
    for _ in 0..14 {
        let Ok((film, bad)) = film::read(&text, out) else { break };
        let wrong = expect::answers(&film).1;
        last = Some(film);
        let Some(p) = wrong.iter().find(|_| bad.iter().all(|b| !b.error)) else { break };
        let Some(n) = p.text.rsplit("(line ").next().and_then(|n| n.split(')').next()).and_then(|n| n.parse::<usize>().ok()) else { break };
        let line = text.lines().nth(n - 1).unwrap_or("").to_string();
        text = match lower(&line, &p.text) {
            Some(l) if l != line => text.replacen(&line, &l, 1),
            _ => drop_line(&text, n),
        };
    }
    let Some(film) = last else { return (text, String::new()) };
    let mut said = String::new();
    if !film.causes.is_empty() {
        said += "Times written as causes, so a change to the first one carries the rest along:\n";
        film.causes.iter().for_each(|c| said += &format!("  {:>5} s  {} {}  when {}\n", cause::neat(c.film), c.who, c.key, c.words));
    }
    if !film.pledges.is_empty() {
        said += &format!("{} promises (<expect>) say what must stay true. `check` answers each. Change one only when the film should change.\n", film.pledges.len());
    }
    (text, said)
}
