use crate::bodies::{RATE, V, back, len, spun, sub};
use crate::physics::Path;
use crate::film::{Film, Kind};
use crate::sound::{EFFECTS, Source};
use crate::spot::Want;
use crate::matter::{self, Act, Recipe};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    pub nth: usize,
    pub left: bool,
    pub load: f64,
    pub down: f64,
    pub along: f64,
    pub turn: f64,
    pub flat: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Knock {
    pub ids: Vec<String>,
    pub label: String,
    pub words: Option<String>,
    pub volume: f64,
    pub mine: String,
    pub on: String,
    pub on_ids: Vec<String>,
    pub on_words: Option<String>,
    pub at: f64,
    pub speed: f64,
    pub mass: f64,
    pub size: f64,
    pub spot: V,
    pub way: Vec<(f64, f64, V)>,
    pub sides: Vec<f64>,
    pub slip: Vec<f64>,
    pub hollow: Option<bool>,
    pub rolls: bool,
    pub step: Option<Step>,
    pub free: bool,
    pub far: Option<f64>,
    pub side: f64,
    pub joint: Option<f64>,
    pub over: bool,
}

pub fn hint(get: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out: Vec<String> = ["made", "surface", "data-thing", "kind", "data-made"].iter().filter_map(|k| get(k)).collect();
    if get("glass").is_some() {
        out.push("glass".into());
    }
    if get("metal").is_some_and(|v| v.trim() != "0") {
        out.push("steel".into());
    }
    out.extend(["id", "name", "class", "shape", "label", "aria-label"].iter().filter_map(|k| get(k)));
    out.join(" ")
}

pub fn heads(head: &str) -> String {
    hint(&|k| crate::things::value(head, k).map(str::to_string))
}

pub fn runs(p: &Path, size: f64, gravity: f64, from: f64) -> Vec<(bool, Vec<(f64, f64, V)>)> {
    let n = p.steps.len();
    let w = 5;
    if n < 4 * w {
        return vec![];
    }
    let v = |k: usize, i: usize| (p.steps[(k + w).min(n - 1)].0[i] - p.steps[k.saturating_sub(w)].0[i]) * RATE / ((k + w).min(n - 1) - k.saturating_sub(w)) as f64;
    let mut out: Vec<(bool, Vec<(f64, f64, V)>)> = vec![];
    let mut now: Vec<(f64, f64, V)> = vec![];
    let (mut spins, mut count) = (0.0, 0.0);
    let start = if from > 0.0 { (from * RATE) as usize + w } else { 1 };
    for k in start..n {
        let speed = (v(k, 0).powi(2) + v(k, 1).powi(2) + v(k, 2).powi(2)).sqrt();
        let old = k.saturating_sub(w);
        let span = (k + w) as f64 - (old + w + old.saturating_sub(w)) as f64 / 2.0;
        let pull = (v((k + w).min(n - 1), 1) - v(old, 1)) * RATE / span;
        let on = speed > 0.06 && pull.abs() < gravity * 0.55 && v(k, 1).abs() < speed * 0.8;
        if on {
            let turn = spun(p.steps[k].1, back(p.steps[k - 1].1));
            spins += 2.0 * len([turn[0], turn[1], turn[2]]) * RATE * size * 0.5 / speed;
            count += 1.0;
            if now.is_empty() || k % 3 == 0 {
                now.push((k as f64 / RATE, speed, p.steps[k].0));
            }
        }
        if !on || k + 1 == n {
            let far: f64 = now.windows(2).map(|w| w[0].1 * (w[1].0 - w[0].0)).sum();
            if now.len() > 5 && now[now.len() - 1].0 - now[0].0 > 0.12 && far > size * 0.3 {
                out.push((spins / f64::max(count, 1.0) > 0.55, std::mem::take(&mut now)));
            }
            now.clear();
            (spins, count) = (0.0, 0.0);
        }
    }
    out
}

pub fn read(k: &Knock, words: &str) -> Result<(Recipe, Vec<String>), String> {
    let known = |s: &str| { let g = matter::guess(s); g.0.is_some() || g.1.is_some() };
    let bare = matches!(words.trim(), "" | "real");
    if bare && !known(&k.mine) {
        return Err(format!("sound=\"{words}\" takes the material from the thing itself, and nothing about {} tells it. Say it: sound=\"wooden crate\"", if k.label.is_empty() { "this" } else { &k.label }));
    }
    let (mut r, lost) = if bare { (matter::plain(Act::Hit), vec![]) } else { matter::read(words)? };
    if !r.sure.0 && known(&k.mine) {
        let got = matter::guess(&k.mine);
        let act = r.act;
        let named = [got.0.map(|s| matter::stuffs()[s].name), got.1.map(|t| t.name)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        if let Ok((x, _)) = matter::read(&named) {
            (r.a, r.sure.0) = (x.a, true);
        }
        r.act = act;
    }
    Ok((r, lost))
}

fn ground(k: &Knock, r: &mut Recipe) {
    let other = k.on_words.as_ref().filter(|w| !EFFECTS.contains(&w.as_str())).and_then(|w| matter::read(w).ok()).filter(|x| x.0.sure.0).map(|x| x.0.a);
    if let Some(o) = other {
        r.b = Some(o);
    } else if !r.sure.1 {
        let got = matter::guess(&k.on);
        let named = [got.0.map(|s| matter::stuffs()[s].name), got.1.map(|t| t.name)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        r.b = Some(match matter::read(&format!("hit on {named}")).ok().and_then(|x| x.0.b).filter(|_| !named.is_empty()) {
            Some(b) => b,
            None => matter::read("hit on wooden floor").ok().and_then(|x| x.0.b).unwrap_or(r.a),
        });
    }
}

pub fn scale(all: &[(&Knock, &Recipe)]) -> f64 {
    let logs: Vec<f64> = all.iter().filter(|(k, r)| k.size > 0.0 && r.a.name.is_some()).map(|(k, r)| (r.a.size / k.size).ln()).collect();
    if logs.is_empty() { 1.0 } else { (logs.iter().sum::<f64>() / logs.len() as f64).exp().clamp(0.01, 5.0) }
}

pub fn place(k: &Knock, r: &mut Recipe, scale: f64) {
    if k.size > 0.0 {
        let drawn = k.size * scale;
        let real = if r.sized { r.a.size } else if r.a.name.is_some() { (drawn * r.a.size).sqrt() } else { drawn };
        let grow = (real / r.a.size).clamp(0.05, 20.0);
        (r.a.size, r.a.thick) = (r.a.size * grow, r.a.thick * grow.powf(0.6));
        r.heavy *= k.mass.max(0.01);
        if r.speed.is_none() && k.speed > 0.0 {
            r.speed = Some((k.speed * scale.sqrt() * r.hard).clamp(0.05, 60.0));
        }
        if r.far.is_none() {
            r.far = k.far.map(|f| (f * scale).clamp(0.5, 200.0));
        }
    }
    if r.side.is_none() {
        r.side = Some(k.side.clamp(-1.0, 1.0));
    }
}

pub struct Made {
    pub from: crate::sound::Written,
    pub recipe: Recipe,
    pub at: f64,
    pub volume: f64,
}

pub fn build(all: &[Knock]) -> (Vec<Made>, Vec<(bool, String, String)>) {
    let mut said: Vec<(bool, String, String)> = vec![];
    let mut ready: Vec<(&Knock, Recipe)> = vec![];
    for k in all {
        let Some(words) = &k.words else { continue };
        match read(k, words) {
            Ok((r, lost)) => {
                if !lost.is_empty() {
                    said.push((false, k.label.clone(), lost_text(words, &lost)));
                }
                ready.push((k, r));
            }
            Err(m) => said.push((true, k.label.clone(), m)),
        }
    }
    said.dedup();
    let mut seen: Vec<(bool, String, String)> = vec![];
    said.retain(|s| if seen.contains(s) { false } else { seen.push(s.clone()); true });
    let pairs: Vec<(&Knock, &Recipe)> = ready.iter().map(|(k, r)| (*k, r)).collect();
    let size = scale(&pairs);
    let mut out: Vec<Made> = vec![];
    let mut once: Vec<&str> = vec![];
    ready.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
    for (k, mut r) in ready {
        let drag = !k.way.is_empty();
        if let Some(s) = k.step.filter(|_| !drag && !k.free && matches!(r.act, Act::Hit | Act::Step)) {
            let real = size.sqrt();
            (r.act, r.count, r.long) = (Act::Step, None, None);
            r.tread = Some(matter::Tread { nth: s.nth, left: s.left, load: s.load, down: s.down * real, along: s.along * real, turn: s.turn, flat: s.flat.clamp(0.0, 0.25), tone: 0 });
        }
        let touching = matches!(r.act, Act::Hit | Act::Slide | Act::Roll) || r.tread.is_some();
        if drag && !touching && !k.free || !drag && !k.free && matches!(r.act, Act::Slide | Act::Roll) {
            continue;
        }
        if !k.free && !touching && (once.contains(&k.label.as_str()) || k.speed < 0.7) {
            continue;
        }
        if !drag && out.iter().filter(|m| m.recipe.curve.is_empty() && (m.at - k.at).abs() < 0.02).count() >= 5 {
            continue;
        }
        ground(k, &mut r);
        if drag {
            let by_itself = r.act == Act::Hit && !k.free;
            if by_itself {
                r.act = if k.rolls { Act::Roll } else { Act::Slide };
            }
            let from = k.way[0].0;
            r.curve = k.way.iter().zip(&k.sides).map(|(w, s)| [w.0 - from, w.1 * size.sqrt() * r.hard, r.side.unwrap_or(*s)]).collect();
            r.joint = k.joint.map(|j| j * size.sqrt());
            r.long = None;
            if by_itself {
                let slip: Vec<f64> = k.slip.iter().map(|s| ((s - 0.12) / 0.76).clamp(0.0, 1.0)).collect();
                if slip.len() == r.curve.len() && slip.iter().any(|s| *s > 0.0) && slip.iter().any(|s| *s < 1.0) {
                    r.slip = slip;
                }
            }
        } else if !touching {
            once.push(&k.label);
        }
        place(k, &mut r, size);
        out.push(Made { from: crate::sound::Written { before: format!("On {} write: ", k.label), text: format!("sound=\"{}\"{}", k.words.as_deref().unwrap_or(""), crate::sound::tail(k.over)), gain: k.volume }, at: (k.at - r.tread.map_or(0.0, |t| t.flat)).max(0.0), recipe: r, volume: k.volume });
    }
    (out, said)
}

pub fn lost_text(words: &str, lost: &[String]) -> String {
    let kept = words.split_whitespace().filter(|w| !lost.iter().any(|l| l.eq_ignore_ascii_case(w.trim_matches(|c: char| ",;:!?().\"'".contains(c))))).collect::<Vec<_>>().join(" ");
    let write = if matter::read(&kept).is_ok() && !kept.is_empty() { format!(". The same without: \"{}\"", kept.trim_end_matches(',')) } else { String::new() };
    format!("sound \"{words}\": {} not understood and left out. `postyframes sounds` lists the words{write}", match lost { [one] => format!("\"{one}\" is"), _ => format!("{} are", lost.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ")) })
}

pub fn flat(all: &mut [Knock], wide: f64) {
    let side = |p: &V| ((p[0] / wide) * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.8;
    for k in all {
        k.side = side(&k.spot);
        k.sides = k.way.iter().map(|w| side(&w.2)).collect();
    }
}

pub fn round(all: &mut [Knock], eye: &dyn Fn(f64) -> [f32; 7]) {
    let hear = |p: &V, t: f64| {
        let e = eye(t).map(f64::from);
        let d = sub(*p, [e[0], e[1], e[2]]);
        let far = len(d).max(0.05);
        let right = [-e[5], 0.0, e[3]];
        let k = (right[0] * right[0] + right[2] * right[2]).sqrt().max(1e-6);
        (far, ((d[0] * right[0] + d[2] * right[2]) / k / far * 2.2).clamp(-1.0, 1.0))
    };
    for k in all {
        let (far, side) = hear(&k.spot, k.at);
        (k.far, k.side) = (Some(far), side);
        k.sides = k.way.iter().map(|w| hear(&w.2, w.0).1).collect();
    }
}

#[derive(Clone)]
pub struct Later {
    pub cue: Option<usize>,
    pub scene: Option<usize>,
    pub want: Vec<Want>,
    pub at: String,
    pub words: String,
    pub plus: f64,
    pub fixed: Option<f64>,
    pub volume: f64,
    pub place: String,
    pub from: crate::sound::Written,
}

struct Seen {
    t: f64,
    at: (f64, f64),
    wide: f64,
    seen: f64,
}

fn trace(film: &Film, k: usize, want: &[Want], from: f64, to: f64) -> Vec<Seen> {
    let dur = film.scenes[k].dur;
    let (from, to) = (from.max(0.0), to.min(dur - 0.001));
    let step = (1.0 / 40.0f64).max((to - from) / 240.0);
    (0..=((to - from).max(0.0) / step) as usize).filter_map(|i| {
        let t = from + i as f64 * step;
        let shot = crate::draw::alone(film, k, t);
        let s = crate::spot::find(film, k, &shot, (0, 0), want)?;
        let c = s.all().center();
        Some(Seen { t, at: (c.x, c.y), wide: s.all().width(), seen: s.seen() })
    }).collect()
}

fn speeds(all: &[Seen], unit: f64) -> Vec<f64> {
    (0..all.len()).map(|i| {
        let (a, b) = (&all[i.saturating_sub(1)], &all[(i + 1).min(all.len() - 1)]);
        let dt = (b.t - a.t).max(1e-6);
        if a.seen < 0.02 || b.seen < 0.02 { 0.0 } else { ((b.at.0 - a.at.0).hypot(b.at.1 - a.at.1) + (b.wide - a.wide).abs() * 0.5) / dt / unit }
    }).collect()
}

fn stretch(v: &[f64], least: f64) -> Option<(usize, usize)> {
    let (top, most) = v.iter().enumerate().fold((0, 0.0), |a, (i, x)| if *x > a.1 { (i, *x) } else { a });
    if most < least {
        return None;
    }
    let low = |x: f64| x < most * 0.04;
    let a = (0..top).rev().find(|i| low(v[*i])).unwrap_or(0);
    let b = (top..v.len()).find(|i| low(v[*i])).unwrap_or(v.len() - 1);
    Some((a, b)).filter(|(a, b)| b > a)
}

pub fn moving(all: &mut [Later], film: &mut Film) {
    let (w, h) = (film.w as f64, film.h as f64);
    let unit = w.max(h) / 3.1;
    for x in all.iter().filter(|x| x.at.is_empty()) {
        let (Some(c), Some(k)) = (x.cue, x.scene) else { continue };
        let Source::Made(r) = &film.cues[c].source else { continue };
        let mut r = (**r).clone();
        let begin = film.cues[c].start - film.scenes[k].start;
        let long = if matter::moving(r.act) { 4.0 } else { 0.03 };
        let seen = trace(film, k, &x.want, begin - 0.05, begin + long);
        let side = |s: &Seen| ((s.at.0 / w) * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.8;
        if r.side.is_none() && !matter::bed(r.act) {
            r.side = seen.last().map(side);
        }
        if matter::moving(r.act) && r.act != Act::Rise {
            let v = speeds(&seen, unit);
            if let Some((a, b)) = stretch(&v, 0.15) {
                let lead = if v[a] > v[b].max(0.3) { (seen[a].t - begin.max(0.0)).clamp(0.0, 0.16) } else { 0.0 };
                r.curve = (lead > 0.02).then(|| [0.0, 0.0, side(&seen[a])]).into_iter().chain((a..=b).map(|i| [seen[i].t - seen[a].t + lead, v[i] * r.hard, side(&seen[i])])).collect();
                r.long = None;
                film.cues[c].start = film.scenes[k].start + seen[a].t - lead;
            }
        }
        film.cues[c].fade.1 = crate::sound::EASE;
        film.cues[c].source = Source::Made(Box::new(r));
    }
}

pub fn wants(scene: &crate::film::Scene, name: &str) -> Vec<Want> {
    let mut out: Vec<Want> = scene.named.iter().filter(|n| n.0 == name).map(|n| Want::Node(n.1)).collect();
    for (i, n) in scene.nodes.iter().enumerate() {
        match &n.kind {
            Kind::Drawing(d) => out.extend(d.parts.iter().filter(|p| p.0 == name).map(|p| Want::Pieces(i, p.1, p.2))),
            Kind::Clip(c) if c.spots.as_ref().is_some_and(|s| s.names.iter().any(|x| x.0 == name)) => out.push(Want::Prop(i, name.into())),
            _ => {}
        }
    }
    out
}

const VERBS: &str = "lands, meets #other, starts, stops";

fn moment(film: &Film, x: &Later) -> Result<(f64, Option<Knock>, Option<(usize, Vec<Want>, bool)>), String> {
    let mut parts = x.at.split_whitespace();
    let id = parts.next().unwrap_or("");
    let verb = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    let other = rest.iter().find(|p| p.starts_with('#')).copied();
    let nth = rest.iter().find_map(|p| p.parse::<usize>().ok()).unwrap_or(1).max(1);
    let what = match verb {
        "lands" | "falls-down" => "lands",
        "meets" | "hits" | "touches" => "meets",
        "starts" | "moves" => "starts",
        "stops" | "ends" | "rests" | "arrives" => "ends",
        _ => return Err(format!("at=\"{}\": after {id} say what it does: {VERBS}", x.at)),
    };
    let scenes: Vec<usize> = x.scene.map_or_else(|| (0..film.scenes.len()).collect(), |k| vec![k]);
    let mut known = vec![];
    for k in scenes {
        let begin = film.scenes[k].start;
        if let Some((_, told)) = film.falls.iter().find(|f| f.0 == k) {
            let all: Vec<_> = told.events.iter().filter(|e| e.id == id && e.what == what && other.is_none_or(|o| e.other.as_deref() == Some(o))).collect();
            if let Some(e) = all.get(nth - 1) {
                let knock = told.knocks.iter().filter(|n| n.way.is_empty() && (n.at - e.at).abs() < 0.02 && (n.ids.iter().any(|i| i == id) || n.on_ids.iter().any(|i| i == id))).min_by(|a, b| b.speed.total_cmp(&a.speed)).cloned();
                return Ok((begin + e.at, knock, None));
            }
            if told.events.iter().any(|e| e.id == id) && !all.is_empty() {
                return Err(format!("at=\"{}\": {id} {verb} only {} time{}", x.at, all.len(), if all.len() == 1 { "" } else { "s" }));
            }
            known.extend(told.events.iter().filter(|e| e.id == id).map(|e| format!("{}{}", e.what, e.other.as_ref().map_or(String::new(), |o| format!(" {o}")))));
        }
        let want = wants(&film.scenes[k], id);
        if !want.is_empty() && matches!(what, "starts" | "ends") {
            let seen = trace(film, k, &want, 0.0, film.scenes[k].dur);
            let v = speeds(&seen, film.w.max(film.h) as f64 / 3.1);
            let run = stretch(&v, 0.05);
            let t = match (run, what) {
                (Some((a, _)), "starts") => seen[a].t,
                (Some((a, b)), _) => { let most = v[a..=b].iter().copied().fold(0.0, f64::max); (a..=b).rev().find(|i| v[*i] > most * 0.12).map_or(seen[b].t, |i| seen[i].t) }
                (None, _) => seen.iter().find(|s| s.seen > 0.5).map_or(0.0, |s| s.t),
            };
            return Ok((begin + t, None, Some((k, want, what == "starts"))));
        }
        if !want.is_empty() {
            known.push("(it does not fall)".into());
        }
    }
    known.sort();
    known.dedup();
    Err(if known.is_empty() { format!("at=\"{}\": nothing here is called {id}. Give the thing id=\"{}\"", x.at, id.trim_start_matches('#')) } else { format!("at=\"{}\": {id} never does that. It: {}", x.at, known.join(", ")) })
}

pub fn when(film: &Film, x: &Later) -> Result<(f64, Option<Knock>), String> {
    moment(film, x).map(|m| (m.0, m.1))
}

pub fn fitted(k: &Knock, all: &[Knock]) -> Result<Recipe, String> {
    let words = |k: &Knock| read(k, k.words.as_deref().filter(|w| !EFFECTS.contains(w)).unwrap_or("")).map(|r| r.0);
    let mut r = words(k)?;
    ground(k, &mut r);
    let others: Vec<(&Knock, Recipe)> = all.iter().filter(|o| o.words.is_some()).filter_map(|o| Some((o, words(o).ok()?))).collect();
    let size = scale(&others.iter().map(|(k, r)| (*k, r)).chain((k.words.is_none()).then_some((k, &r))).collect::<Vec<_>>());
    place(k, &mut r, size);
    Ok(r)
}

pub fn finish(film: &mut Film, mut all: Vec<Later>) -> Vec<(bool, String, String)> {
    let mut out = vec![];
    moving(&mut all, film);
    for x in all.iter().filter(|x| !x.at.is_empty()) {
        let (at, knock, seen) = match moment(film, x) {
            Ok(m) => (x.fixed.unwrap_or(m.0), m.1, m.2),
            Err(_) if x.fixed.is_some() => (x.fixed.unwrap_or(0.0), None, None),
            Err(m) => {
                out.push((true, x.place.clone(), m));
                continue;
            }
        };
        let at = (at + x.plus).max(0.0);
        if EFFECTS.contains(&x.words.as_str()) {
            film.cues.push(crate::sound::Cue { source: Source::Effect(x.words.clone()), start: at, end: at + 2.0, skip: 0.0, volume: x.volume, fade: (0.0, 0.0), speech: false, repeat: false, round: None, pace: None, cuts: vec![], under: None, from: x.from.clone() });
            continue;
        }
        let k = knock.unwrap_or_default();
        match read(&k, &x.words) {
            Ok((mut r, lost)) => {
                if !lost.is_empty() {
                    out.push((false, x.place.clone(), lost_text(&x.words, &lost)));
                }
                if k.size > 0.0 {
                    if matches!(r.act, Act::Hit | Act::Slide | Act::Roll | Act::Break) {
                        ground(&k, &mut r);
                    }
                    let size = scale(&[(&k, &r)]);
                    place(&k, &mut r, size);
                }
                film.cues.push(crate::sound::Cue { from: x.from.clone(), ..crate::sound::made(r, at, x.volume) });
                if let Some((scene, want, _)) = seen {
                    let one = Later { cue: Some(film.cues.len() - 1), scene: Some(scene), want, at: String::new(), ..x.clone() };
                    moving(&mut [one], film);
                }
            }
            Err(m) => out.push((true, x.place.clone(), m)),
        }
    }
    out
}

pub fn free(k: &Knock, all: &[(f64, V, f64)]) -> Option<Knock> {
    let v: Vec<f64> = (0..all.len()).map(|i| {
        let (a, b) = (&all[i.saturating_sub(1)], &all[(i + 1).min(all.len() - 1)]);
        (len(sub(b.1, a.1)) + (b.2 - a.2).abs() * k.size * 0.5) / (b.0 - a.0).max(1e-6)
    }).collect();
    let words = k.words.as_deref().unwrap_or("");
    let act = matter::read(words).map_or(Act::Hit, |r| r.0.act);
    let run = stretch(&v, 0.05);
    let mut k = Knock { free: true, ..k.clone() };
    match run {
        Some((a, b)) if matter::moving(act) => {
            k.way = (a..=b).map(|i| (all[i].0, v[i], all[i].1)).collect();
            (k.at, k.spot) = (all[a].0, all[a].1);
            k.speed = v[a..=b].iter().copied().fold(0.0, f64::max);
        }
        Some((_, b)) => {
            (k.at, k.spot) = (all[b].0, all[b].1);
            k.speed = 0.0;
        }
        None => {
            let first = all.first()?;
            (k.at, k.spot) = (first.0, first.1);
        }
    }
    Some(k)
}

#[cfg(test)]
mod tests {
    use crate::bodies::{Body, Hull, Part, RATE};
    use crate::physics::{Path, slip};
    use crate::rules::EARTH;

    #[test]
    fn a_ball_that_rolls_does_not_slide_and_a_box_does() {
        let ball = Body::new(vec![Part::Ball([0.0; 3], 0.4)], false, 1.0);
        let cube = Body::new(vec![Part::from(Hull::new(&(0..8).map(|k| [0, 1, 2].map(|i| if k >> i & 1 == 0 { -0.4 } else { 0.4 })).collect::<Vec<_>>()).unwrap())], false, 1.0);
        let path = |v: f64, w: f64, down: f64| {
            let steps = (0..240).map(|k| {
                let t = k as f64 / RATE;
                let (s, c) = (-w * t / 2.0).sin_cos();
                ([v * t, -down * t, 0.0], [0.0, 0.0, s, c])
            }).collect();
            Path { here: 0.0, com: [0.0; 3], steps, give: vec![] }
        };
        let is = |b: &Body, p: Path, want: f64| { let s = slip(b, &p, 1.0); assert!((s - want).abs() < 0.01, "{s}, not {want}") };
        is(&ball, path(2.0, 5.0, 0.0), 0.0);
        is(&ball, path(2.0, 0.0, 0.0), 1.0);
        is(&ball, path(0.0, 5.0, 0.0), 1.0);
        is(&ball, path(2.0, 2.5, 0.0), 1.0 / 3.0);
        is(&ball, path(1.2, 5.0, 1.6), 0.0);
        is(&cube, path(2.0, 0.0, 0.0), 1.0);
        is(&ball, path(0.0, 0.0, 0.0), 0.0);
    }
    #[test]
    fn what_slides_first_and_then_rolls_changes_its_sound_without_a_jump() {
        let run = |slip: &dyn Fn(f64) -> f64, words: &str| {
            let way: Vec<_> = (0..=60).map(|i| (1.0 + i as f64 * 0.05, 2.0, [0.0; 3])).collect();
            let k = super::Knock { words: Some(words.into()), volume: 1.0, mine: "rubber ball".into(), on: "wood".into(), at: 1.0, speed: 2.0, mass: 1.0, size: 0.2, slip: way.iter().map(|w| slip((w.0 - 1.0) / 3.0)).collect(), sides: vec![0.0; way.len()], way, rolls: true, ..Default::default() };
            super::build(&[k]).0.remove(0).recipe
        };
        assert!(run(&|_| 0.03, "real").slip.is_empty() && run(&|_| 0.95, "real").slip.is_empty());
        assert!(run(&|u| 1.0 - u, "rubber ball rolling").slip.is_empty());
        let mut r = run(&|u| 1.0 - ((u - 0.35) / 0.3).clamp(0.0, 1.0), "real");
        assert!(r.slip[0] == 1.0 && *r.slip.last().unwrap() == 0.0);
        let (mut loud, mut turns) = (vec![0.0; 11], vec![0usize; 11]);
        for seed in 1..=6 {
            r.seed = seed;
            let mono: Vec<f32> = crate::foley::render(&r).iter().map(|s| s[0] + s[1]).collect();
            for (i, c) in mono.chunks_exact(12000).take(11).enumerate() {
                loud[i] += c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                turns[i] += c.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
            }
        }
        let jump = loud.windows(2).skip(1).map(|w| (10.0 * (w[1] / w[0]).log10()).abs()).fold(0.0, f64::max);
        assert!(jump < 4.0, "{jump}: {loud:?}");
        assert!(turns[1] + turns[2] > (turns[8] + turns[9]) * 5 / 4, "{turns:?}");
    }
    #[test]
    fn a_ball_rolls_down_a_slope_and_slides_down_ice() {
        let run = |more: &str, shape: &str| {
            let src = format!(r##"<film width="320" height="180" fps="10"><scene id="a" duration="2.2s"><world light="soft" style="position:absolute; inset:0px"><mesh shape="plane" size="40 1 40" color="#e7d3ad"/><mesh id="slope" shape="box" size="12 0.4 3" pos="0 3 0" turn="0 0 -20" {more}/><mesh id="it" shape="{shape}" size="0.5" pos="-3 4.62 0" turn="0 0 -20" falls="0.1s" sound="rubber ball" mass="2" {more}/></world></scene></film>"##);
            let (film, _) = crate::film::read(&src, std::path::Path::new("")).unwrap();
            let k = film.falls[0].1.knocks.iter().find(|k| !k.way.is_empty()).expect("it has a run").clone();
            assert!(k.mass == 2.0 && k.slip.len() == k.way.len() && k.way.windows(2).all(|w| w[1].2[0] >= w[0].2[0]), "{k:?}");
            let mid = k.slip[k.slip.len() / 2];
            (k.rolls, mid)
        };
        let (rolls, slip) = run("", "sphere");
        assert!(rolls && slip < 0.05, "{slip}");
        let (rolls, slip) = run("grip=\"0.02\"", "sphere");
        assert!(!rolls && slip > 0.6, "{slip}");
        let (rolls, slip) = run("grip=\"0.02\"", "box");
        assert!(!rolls && slip > 0.9, "{slip}");
    }
    #[test]
    fn steps_differ_a_little_from_their_foot_and_number_and_are_the_same_each_time() {
        let foot = |n: &str, z: f64, side: &str| format!("<mesh id=\"foot{n}\" shape=\"box\" size=\"0.36 0.12 0.2\" pos=\"-3.93 0.06 {z}\" sound=\"leather shoe\" moves=\"foot on=#hero side={side}\"/>");
        let src = format!("<film width=\"320\" height=\"180\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><world light=\"soft\" style=\"position:absolute; inset:0px\"><mesh shape=\"plane\" size=\"40 1 40\" color=\"#e7d3ad\"/><group id=\"hero\" pos=\"{{-4 + 4*ramp(t,0.1,3)}} 0 0\"><mesh id=\"body\" shape=\"box\" size=\"0.6 1 0.6\" pos=\"0 1.55 0\"/></group>{}{}</world></scene></film>", foot("L", -0.18, "1"), foot("R", 0.18, "-1"));
        let read = || {
            let knocks = crate::film::read(&src, std::path::Path::new("")).unwrap().0.falls[0].1.knocks.clone();
            let made = super::build(&knocks).0;
            knocks.iter().filter(|k| k.step.is_some()).for_each(|k| assert!(made.iter().any(|m| (m.at - (k.at - k.step.unwrap().flat)).abs() < 1e-9), "{k:?}"));
            made.into_iter().filter(|m| m.recipe.tread.is_some()).map(|mut m| { let t = m.recipe.tread.as_mut().unwrap(); t.tone = 7; m.recipe.seed = 2 * t.nth as u64 + t.left as u64 + 1; m.recipe }).collect::<Vec<_>>()
        };
        let all = read();
        assert!(all.len() > 4 && all.iter().all(|r| r.act == super::Act::Step), "{}", all.len());
        let sound = |r: &super::Recipe| crate::foley::render(r);
        let ears = |r: &super::Recipe| {
            let (mut held, mut high, mut whole) = (0.0, 0.0, 0.0);
            for s in sound(r) {
                held += (s[0] as f64 - held) * 0.0634;
                (high, whole) = (high + (s[0] as f64 - held).powi(2), whole + (s[0] as f64).powi(2));
            }
            (10.0 * (high / whole).log10(), 10.0 * whole.log10())
        };
        let spread = |v: Vec<f64>| v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min);
        let (tones, loud) = (spread(all.iter().map(|r| ears(r).0).collect()), spread(all.iter().map(|r| ears(r).1).collect()));
        assert!((3.0..20.0).contains(&tones) && (2.0..20.0).contains(&loud), "tone {tones} dB, level {loud} dB");
        assert!(sound(&all[0]) != sound(&all[2]) && sound(&all[1]) == sound(&read()[1]));
        let mut soft = all[2].clone();
        soft.tread.as_mut().unwrap().down *= 0.3;
        let power = |r: &super::Recipe| sound(r).iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>();
        assert!(power(&all[2]) > 2.0 * power(&soft));
    }
    #[test]
    fn tyres_meet_the_stones_that_are_drawn() {
        let met = |set: &str, on: &str, way: &str| {
            let src = format!(r##"<film width="320" height="180" fps="24"><scene id="a" duration="3s"><world camera="0 3 6" look="0 0 0" style="position:absolute; inset:0px">{set}<group id="cart" pos="{way}" sound="tyres rolling on {on}"><mesh shape="box" size="0.6 0.4 0.6" pos="0 0.4 0" color="#c98f55"/></group></world></scene></film>"##);
            let film = crate::film::read(&src, std::path::Path::new("")).unwrap().0;
            let r = film.cues.iter().find_map(|c| match &c.source { crate::sound::Source::Made(r) if crate::foley::tyre(&r.said) => Some(r.clone()), _ => None }).expect("a rolling sound");
            (r.joint, crate::foley::stones(&r))
        };
        let near = |got: Option<f64>, want: f64| got.is_some_and(|g| (g / want - 1.0).abs() < 0.03);
        let street = r##"<set name="street"/>"##;
        let (joint, used) = met(street, "paving stones", "0 0 {-9 + 3*t}");
        assert!(near(joint, 2.6 / 7.0) && used == joint, "{joint:?} {used:?}");
        assert!(near(met(street, "paving stones", "{-2 + 1.3*t} 0 -3").0, 2.6 / 3.0));
        let plain = |more: &str| format!(r##"<mesh shape="plane" size="40 1 40" color="#a9a49b" {more}/>"##);
        assert!(near(met(&plain(r#"surface="brick" turn="0 90 0""#), "paving stones", "0 0 {-9 + 3*t}").0, 1.0 / 3.0));
        assert_eq!(met(&plain(""), "paving stones", "0 0 {-9 + 3*t}"), (None, Some(0.12)));
        assert_eq!(met(street, "asphalt", "0 0 {-9 + 3*t}").1, Some(0.0));
    }

    #[test]
    fn a_step_tells_its_foot_its_load_and_how_it_comes_down() {
        let foot = |n: &str, z: f64, more: &str| format!("<mesh id=\"foot{n}\" shape=\"box\" size=\"0.36 0.12 0.2\" pos=\"-3.93 0.06 {z}\" sound=\"leather shoe\" moves=\"foot on=#hero {more}\"/>");
        let src = format!("<film width=\"320\" height=\"180\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><world light=\"soft\" style=\"position:absolute; inset:0px\"><mesh shape=\"plane\" size=\"40 1 40\" color=\"#e7d3ad\"/><group id=\"hero\" pos=\"{{-4 + 4*ramp(t,0.1,3)}} 0 0\"><mesh id=\"body\" shape=\"box\" size=\"0.6 1 0.6\" pos=\"0 1.55 0\"/></group>{}{}</world></scene></film>", foot("L", -0.18, "side=1 jump=3.8 0.3"), foot("R", 0.18, "side=-1"));
        let read = || crate::film::read(&src, std::path::Path::new("")).unwrap().0;
        let film = read();
        let of = |id: &str| film.falls[0].1.knocks.iter().filter(|k| k.ids[0] == id && k.way.is_empty()).map(|k| (k.at, k.step.expect("a step"))).collect::<Vec<_>>();
        let (left, right) = (of("#footL"), of("#footR"));
        assert!(left.len() > 2 && right.len() > 2);
        assert!(left.iter().all(|s| s.1.left) && right.iter().all(|s| !s.1.left));
        for side in [&left, &right] {
            assert!(side.iter().enumerate().all(|(k, s)| s.1.nth == k && (0.0..=1.0).contains(&s.1.load)), "{side:?}");
            let (land, walk) = side.split_last().unwrap();
            let speed = 2.0 * (EARTH * 0.3 / 2.0).sqrt();
            assert!((land.1.load - 0.5).abs() < 0.05 && land.1.flat < 0.01 && land.1.turn.abs() < 0.1 && (land.1.down - speed).abs() < 0.2, "{land:?}");
            let s = walk[1].1;
            assert!(s.turn > 1.0 && s.flat > 0.005 && s.flat < 0.15 && s.down > 0.05 && s.along > 0.05, "{s:?}");
        }
        assert_eq!(format!("{:?}", read().falls[0].1.knocks), format!("{:?}", film.falls[0].1.knocks));
    }
    #[test]
    fn what_lies_on_a_slope_is_heard_from_its_first_move() {
        let run = |falls: &str, high: f64| {
            let src = format!(r##"<film width="320" height="180" fps="10"><scene id="a" duration="6s"><world light="soft" style="position:absolute; inset:0px"><mesh id="floor" shape="plane" size="40 1 40" surface="wood"/><mesh id="ice" shape="box" size="6 0.4 3" pos="-4 1.6 0" turn="0 0 -12" grip="0.02"/><mesh id="it" shape="box" size="0.6 0.4 0.6" pos="{} {} 0" turn="0 0 -12" grip="0.02" sound="wooden box" {falls}/></world></scene></film>"##, -6.0 + high * 0.2079, 2.4343 + high * 0.9781);
            let (film, _) = crate::film::read(&src, std::path::Path::new("")).unwrap();
            film.falls[0].1.knocks.iter().find(|k| !k.way.is_empty()).expect("it slides").clone()
        };
        let now = run("falls=\"0s\"", 0.0);
        assert!(now.at < 0.1 && now.on_ids.iter().any(|i| i == "#ice") && !now.rolls && now.slip[..now.slip.len() / 2].iter().all(|s| *s > 0.9), "{now:?}");
        let later = run("falls=\"1s\"", 0.0);
        assert!((1.0..1.12).contains(&later.at) && later.on_ids.iter().any(|i| i == "#ice"), "{later:?}");
        let dropped = run("falls=\"0s\"", 0.6);
        assert!(dropped.at > (2.0 * 0.6 / EARTH).sqrt() - 0.05, "it is heard in the air: {dropped:?}");
    }
}
