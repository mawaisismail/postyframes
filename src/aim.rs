use crate::cues::{self, Knock, Later};
use crate::ear::{self, Ear};
use crate::film::{self, Film};
use crate::matter::{self, Recipe};
use crate::{foley, heard};
use rayon::prelude::*;
use serde_json::json;
use std::path::Path;

pub struct Aim {
    pub at: f64,
    pub what: String,
    pub recipe: Option<Recipe>,
    pub free: f64,
    pub voice: bool,
    pub frame: f64,
    pub near: Vec<(f64, String)>,
    pub pace: String,
}

fn when(film: &Film, spot: &str) -> Result<(f64, Option<Knock>), String> {
    if let Some(t) = spot.trim().trim_end_matches('s').trim().parse::<f64>().ok().filter(|t| (0.0..=film.dur).contains(t)) {
        let all = film.falls.iter().flat_map(|(k, told)| told.knocks.iter().filter(|n| n.way.is_empty()).map(|n| (film.scenes[*k].start + n.at, n)));
        let near = all.filter(|x| (x.0 - t).abs() < 0.1).min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()));
        return Ok(near.map_or((t, None), |n| (n.0, Some(n.1.clone()))));
    }
    let x = Later { cue: None, scene: None, want: vec![], at: spot.trim().to_string(), words: String::new(), plus: 0.0, fixed: None, volume: 0.5, place: String::new(), from: Default::default() };
    cues::when(film, &x)
}

pub fn aim(film: &Film, spot: &str) -> Result<Aim, String> {
    let (at, knock) = when(film, spot)?;
    let recipe = knock.as_ref().and_then(|k| {
        let all = film.falls.iter().find(|(s, told)| film.scenes[*s].start <= at && told.knocks.iter().any(|n| n.label == k.label)).map_or(&[][..], |f| &f.1.knocks);
        cues::fitted(k, all).ok()
    });
    let scene = film.scenes.iter().find(|s| at >= s.start - 1e-6 && at < s.start + film.reads(s)).map_or(film.end(), |s| s.start + film.reads(s));
    let mut next: Vec<f64> = film.falls.iter().flat_map(|(k, told)| told.events.iter().filter(|e| matches!(e.what, "lands" | "meets")).map(|e| film.scenes[*k].start + e.at)).chain(film.cues.iter().filter(|c| !c.speech && !c.repeat && c.end - c.start < 4.0).map(|c| c.start)).filter(|t| *t > at + 0.12).collect();
    next.sort_by(f64::total_cmp);
    let voice = film.cues.iter().any(|c| c.speech && c.start < at + 0.5 && c.end > at - 0.1);
    let near = film.cues.iter().filter(|c| !c.speech && !c.repeat && (c.start - at).abs() < 3.0 && (c.start - at).abs() > 0.05).map(|c| (c.start, match &c.source { crate::sound::Source::File(p, _) => p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string()), crate::sound::Source::Effect(e) => e.clone(), crate::sound::Source::Made(r) => r.title() })).collect();
    let what = knock.map_or(spot.trim().to_string(), |k| if k.label.is_empty() { spot.trim().to_string() } else { k.label.clone() });
    Ok(Aim { at, what, recipe, free: next.first().copied().unwrap_or(scene).min(scene) - at, voice, frame: 1.0 / film.fps as f64, near, pace: pace(film) })
}

fn pace(film: &Film) -> String {
    let n = film.scenes.len();
    let sounds = film.cues.iter().filter(|c| !c.speech && !c.repeat).count();
    let cut = if n > 1 { format!("{n} scenes in {:.1} s, a new one every {:.1} s", film.dur, film.dur / n as f64) } else { format!("one scene of {:.1} s", film.dur) };
    format!("{cut}; {}", match sounds { 0 => "no other sound yet".to_string(), 1 => "1 sound".to_string(), n => format!("{n} sounds, one every {:.1} s", film.dur / n as f64) })
}

fn dials(r: &Recipe) -> Option<String> {
    let base = if r.said.trim().is_empty() { r.title() } else { r.said.clone() };
    let of = |words: &str| Some(ear::listen(&foley::render(&matter::read(words).ok()?.0), ear::FULL));
    let b = of(&base)?;
    let said: Vec<String> = ["soft", "hard", "dry", "room"].iter().filter_map(|w| {
        let e = of(&format!("{base}, {w}"))?;
        let k = e.loud.most / b.loud.most.max(1e-6);
        let mut v = vec![];
        if !(0.9..1.12).contains(&k) {
            v.push(format!("{:.0}% {}", (k - 1.0).abs() * 100.0, if k > 1.0 { "louder" } else { "quieter" }));
        }
        if (e.loud.sharp - b.loud.sharp).abs() > 0.08 {
            v.push(format!("{} ({:.1} to {:.1} acum)", if e.loud.sharp > b.loud.sharp { "brighter" } else { "duller" }, b.loud.sharp, e.loud.sharp));
        }
        if !(0.85..1.18).contains(&(e.long / b.long.max(1e-3))) {
            v.push(format!("{} ({:.2} to {:.2} s)", if e.long > b.long { "longer" } else { "shorter" }, b.long, e.long));
        }
        (!v.is_empty()).then(|| format!("\"{w}\" makes it {}", v.join(", ")))
    }).collect();
    (!said.is_empty()).then(|| said.join("; "))
}

fn hz(v: f64) -> String {
    if v < 1000.0 { format!("{:.0} Hz", v) } else { format!("{:.1} kHz", v / 1000.0) }
}

pub fn target(a: &Aim, all: bool) -> (String, Option<Ear>) {
    let mut t = format!("{} at {:.2} s. What a good sound for it is like:\n", a.what, a.at);
    t += &format!("  When     its attack falls on {:.2} to {:.2} s. Up to one frame late is not noticed, early is noticed sooner\n", a.at, a.at + a.frame);
    let mut more = String::new();
    let made = a.recipe.as_ref().map(|r| ear::listen(&foley::render(r), ear::FULL));
    if let Some(e) = &made {
        t += &heard::first(e);
    }
    match (&a.recipe, &made) {
        (Some(r), Some(e)) => {
            t += &format!("  What     {}: {}\n", r.title(), heard::facts(r));
            let touch = foley::touch(&r.a, &r.under(), r.weight(), r.pace());
            more += &format!("  Attack   {}: they touch for {} ms, so tones above about {} stay weak\n", if touch < 0.002 { "hard and quick" } else if touch < 0.006 { "firm" } else { "soft" }, heard::short(touch * 1000.0), hz(1.4 / touch));
            more += &format!("  Tone     sharpness about {:.1} acum ({}), middle of the spectrum about {}\n", e.loud.sharp, heard::edge(e.loud.sharp), hz(e.middle));
            let ring: Vec<String> = e.falls.iter().filter(|f| [250.0, 1000.0, 4000.0].iter().any(|h| (f.hz / h - 1.0).abs() < 0.1)).filter_map(|f| f.time.map(|t| format!("{} {:.2} s", hz(f.hz), t))).collect();
            let loss = matter::stuffs()[r.a.stuff].loss;
            more += &format!("  Ring     {}; dies away by 60 dB in about {}\n", if loss < 0.004 { "it rings, the high tones die first" } else { "it does not ring" }, ring.join(", "));
            more += &format!("  Low end  {:.0}% of the loudness lies below 200 Hz ({})\n", e.loud.low * 100.0, heard::heft(e.loud.low));
            let far = r.far.unwrap_or(2.0);
            more += &format!("  Room     {:.1} m away: {}\n", far, if far < 1.5 { "close and dry" } else if far < 6.0 { "a little room around it" } else { "more room than thing, quieter and duller" });
        }
        _ => t += "  What     the film does not say what touches what here. Give the thing a material (surface=\"wood\", or an id like wooden-lid) for size, weight and speed\n",
    }
    t += &format!("  Length   {:.2} s are free until the next hit or the end of the scene\n", a.free);
    t += if a.voice { "  Level    somebody speaks here: 10 dB under the voice. `hear` measures it in the film\n" } else { "  Level    nobody speaks here. `hear` measures it in the film\n" };
    if !a.near.is_empty() {
        t += &format!("  Beside   {}. Take a different one from these\n", a.near.iter().take(4).map(|n| format!("{} at {:.2} s", n.1, n.0)).collect::<Vec<_>>().join(", "));
    }
    if let Some(d) = a.recipe.as_ref().filter(|_| all).and_then(dials) {
        more += &format!("  Words    added to it: {d}\n");
    }
    let feel = crate::style::FEEL.get();
    more += &format!("  Film     {}{}\n", if feel > 0 { format!("feel=\"{}\"; ", crate::style::FEELS[feel as usize - 1]) } else { String::new() }, a.pace);
    if all {
        t += &more;
    }
    if made.is_some() {
        t += if all { "In short and Attack to Words are calculated from size, weight, speed and distance, not measured on this thing.\n" } else { "In short is calculated from size, weight, speed and distance, not measured on this thing. --all says more\n" };
    }
    (t, made)
}

fn fit(m: &Ear, e: &Ear) -> Vec<(bool, String)> {
    let mut v = vec![];
    let mut test = |ok: bool, yes: String, no: String| v.push((ok, if ok { yes } else { no }));
    let s = e.loud.sharp / m.loud.sharp.max(0.05);
    test((0.7..1.45).contains(&s), format!("sharpness {:.1} fits", e.loud.sharp), format!("{} than it should be: {:.1} acum against {:.1}", if s > 1.0 { "sharper" } else { "duller" }, e.loud.sharp, m.loud.sharp));
    if let Some(y) = heard::ring(m) {
        match heard::ring(e) {
            Some(x) => {
                let k = x / y;
                test((0.5..2.0).contains(&k), format!("rings {x:.2} s, as it should"), format!("rings {} ({x:.2} s against {y:.2} s)", if k > 1.0 { format!("{k:.1} times too long") } else { format!("{:.1} times too short", 1.0 / k) }));
            }
            None => test(false, String::new(), "its ringing cannot be measured, the background or other sounds are too loud".into()),
        }
    }
    test(e.loud.low > m.loud.low * 0.5 - 0.02 && e.loud.low < m.loud.low * 2.0 + 0.04, "low end fits".into(), format!("{}: {:.0}% against {:.0}%", if e.loud.low < m.loud.low { "too little low end" } else { "too much low end" }, e.loud.low * 100.0, m.loud.low * 100.0));
    test(e.attack < m.attack + 0.012, "attack is quick enough".into(), format!("rises too slowly: {} ms", heard::short(e.attack * 1000.0)));
    v
}

fn closer(m: &Ear, e: &Ear, data: &[[f32; 2]]) -> Option<(String, Vec<[f32; 2]>)> {
    let now = fit(m, e);
    if now.iter().all(|x| x.0) {
        return None;
    }
    let (name, d, after) = heard::cures(data, e).into_iter().map(|(n, d, x)| (n, d, fit(m, &x))).filter(|(_, _, f)| f.len() == now.len() && f.iter().zip(&now).all(|(a, b)| a.0 || !b.0) && f.iter().filter(|x| x.0).count() > now.iter().filter(|x| x.0).count()).max_by_key(|(_, _, f)| f.iter().filter(|x| x.0).count())?;
    let gained: Vec<String> = after.iter().zip(&now).filter(|(a, b)| a.0 && !b.0).map(|(a, _)| a.1.clone()).collect();
    let left = after.iter().filter(|x| !x.0).count();
    Some((format!("{name}. Then {}{}", gained.join("; "), if left > 0 { format!("; {left} still against it") } else { String::new() }), d))
}

pub fn against(a: &Aim, made: Option<&Ear>, name: &str, e: &Ear, file: bool) -> String {
    let start = a.at - e.top;
    let (good, bad): (Vec<_>, Vec<_>) = made.map_or(vec![], |m| fit(m, e)).into_iter().partition(|x| x.0);
    let good: Vec<String> = good.into_iter().map(|x| x.1).collect();
    let mut bad: Vec<String> = bad.into_iter().map(|x| x.1).collect();
    if e.again.as_ref().is_some_and(|a| a.same) {
        bad.push("the same bit comes back exactly, no real sound does that".into());
    }
    let past = e.long - e.top - a.free;
    if past > 0.1 {
        bad.push(format!("{past:.1} s longer than there is room"));
    }
    if e.hits > 1 && !e.steady {
        bad.push(format!("{} separate hits in it, the moment has one", e.hits));
    }
    if start < 0.0 {
        bad.push(format!("needs {:.2} s before its attack, more than the film has: skip=\"{:.2}s\"", e.top, e.top - a.at));
    }
    let line = |v: &[String]| if v.is_empty() { "nothing measured".to_string() } else { v.join("; ") };
    let own = if file { format!("\n  Place    <audio src=\"{name}\" start=\"{:.3}s\"/> puts its attack on the moment (directly in <film>, times of the whole film)", start.max(0.0)) } else { String::new() };
    format!("{name}\n  For      {}\n  Against  {}{own}\n", line(&good), line(&bad))
}

pub fn film(path: &Path, rest: &[String], out: Option<&str>, all: bool, json: bool) -> Result<String, String> {
    let files = rest.iter().skip(1).filter(|x| Path::new(x).is_file()).count();
    if out.is_some() && files != 1 {
        return Err("-o writes one file brought closer to the moment: name one sound file after it".into());
    }
    let (film, problems) = film::load(path, None)?;
    let spot = rest.first().ok_or("which moment? postyframes sounds film.html \"#lid lands\", or a second: \"2.4s\"")?;
    if let Some(p) = problems.iter().find(|p| p.error) {
        return Err(format!("the film has a mistake that must be put right first: {}", p.text));
    }
    if film.scenes.is_empty() {
        return Err("the film has no scene".into());
    }
    let a = aim(&film, spot)?;
    let (mut text, made) = target(&a, all || json);
    let mut list = vec![];
    if rest.len() > 1 {
        text.push('\n');
    }
    let opened: Vec<_> = rest[1..].par_iter().map(|x| Path::new(x).is_file().then(|| heard::open(Path::new(x)))).collect();
    for (x, open) in rest[1..].iter().zip(opened) {
        let file = open.is_some();
        let mut cure = None;
        let e = if let Some(open) = open {
            let (e, data) = open?;
            cure = made.as_ref().and_then(|m| closer(m, &e, &data));
            e
        } else {
            let (mut r, lost) = matter::read(x)?;
            if !lost.is_empty() {
                text += &format!("Not understood in \"{x}\": {}\n", lost.join(", "));
            }
            if let Some(own) = &a.recipe {
                (r.far, r.side) = (r.far.or(own.far), r.side.or(own.side));
                r.speed = r.speed.or(own.speed);
                r.b = if r.sure.1 { r.b } else { own.b.clone().or(r.b) };
            }
            ear::listen(&foley::render(&r), ear::FULL)
        };
        text += &against(&a, made.as_ref(), x, &e, file);
        let (good, bad): (Vec<_>, Vec<_>) = made.as_ref().map_or(vec![], |m| fit(m, &e)).into_iter().partition(|x| x.0);
        let said = |v: Vec<(bool, String)>| v.into_iter().map(|x| x.1).collect::<Vec<_>>();
        list.push(json!({"name": x, "numbers": heard::numbers(&e), "for": said(good), "against": said(bad), "start": a.at - e.top, "tried": cure.as_ref().map(|c| &c.0)}));
        if let Some((said, data)) = &cure {
            text += &format!("  Tried    {said}\n");
            match out {
                Some(o) => {
                    std::fs::write(o, heard::wav(data)).map_err(|e| format!("can't write {o}: {e}"))?;
                    text += &format!("           {o} written\n");
                }
                None => text += "           -o better.wav writes it\n",
            }
        } else if file && out.is_some() {
            return Err("nothing was written: either nothing speaks against this file here, or no simple change (dying away faster, duller, brighter, less low end) helped".into());
        }
    }
    if json {
        let lines: Vec<&str> = text.split("\n\n").next().unwrap_or("").lines().collect();
        return Ok(json!({"moment": a.what, "at": a.at, "until": a.at + a.frame, "free": a.free, "voice": a.voice, "beside": a.near.iter().map(|n| json!({"at": n.0, "what": n.1})).collect::<Vec<_>>(), "calculated": made.as_ref().map(heard::numbers), "said": lines, "sounds": list}).to_string() + "\n");
    }
    Ok(text)
}
