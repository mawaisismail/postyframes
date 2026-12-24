use crate::foley;
use crate::ear::{self, Ear};
use crate::sound::RATE;
use crate::matter::{self, Recipe};
use rayon::prelude::*;
use std::fs;
use std::path::Path;

pub fn wav(data: &[[f32; 2]]) -> Vec<u8> {
    let size = (data.len() * 4) as u32;
    let mut out = vec![];
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in data.iter().flatten() {
        out.extend(((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    out
}

pub fn facts(r: &Recipe) -> String {
    use matter::Act;
    let mut out = vec![];
    let weight = |m: f64| if m < 1.0 { format!("{:.0} g", (m * 1000.0).max(1.0)) } else { format!("{m:.1} kg") };
    match r.act {
        Act::Hit | Act::Break | Act::Slide | Act::Roll => {
            let v = r.curve.iter().map(|c| c[1]).fold(0.0, f64::max);
            out.push(weight(r.weight()));
            out.push(format!("{:.1} m/s", if v > 0.0 { v } else { r.pace() }));
            if !r.slip.is_empty() {
                let n = r.slip.len().div_ceil(4);
                let part = |s: &[f64]| s.iter().sum::<f64>() / s.len() as f64 * 100.0;
                out.push(format!("slides {:.0}% at first and {:.0}% at the end, the rest rolls", part(&r.slip[..n]), part(&r.slip[r.slip.len() - n..])));
            }
            if let Some(s) = foley::stones(r).filter(|s| *s > 0.0) {
                let v = r.curve.iter().map(|c| c[1]).fold(0.0, f64::max).max(if r.curve.is_empty() { r.pace() } else { 0.0 }) / r.hard.max(0.05);
                out.push(format!("each axle meets {:.0} stones a second", v / s));
            }
            if r.act == Act::Hit {
                out.push(format!("contact {:.1} ms", foley::touch(&r.a, &r.under(), r.weight(), r.pace()) * 1000.0));
            }
        }
        Act::Whoosh | Act::Cloth => out.push(format!("{:.1} m/s at most", r.curve.iter().map(|c| c[1]).fold(0.0, f64::max).max(if r.curve.is_empty() { r.pace() } else { 0.0 }))),
        Act::Ui | Act::Chime | Act::Rise => out.push(format!("root {:.0} Hz{}", r.root, if r.minor { ", minor" } else { "" })),
        _ => {}
    }
    out.push(format!("{:.1} m away", r.far.unwrap_or(2.0)));
    let ends = r.curve.first().zip(r.curve.last()).map(|(a, b)| (a[2], b[2])).filter(|(a, b)| (a - b).abs() > 0.15);
    if let Some((a, b)) = ends {
        out.push(format!("goes from {:.0}% {} to {:.0}% {}", a.abs() * 100.0, if a < 0.0 { "left" } else { "right" }, b.abs() * 100.0, if b < 0.0 { "left" } else { "right" }));
    } else if let Some(s) = r.side.filter(|s| s.abs() > 0.05) {
        out.push(format!("{:.0}% {}", s.abs() * 100.0, if s < 0.0 { "left" } else { "right" }));
    }
    out.join(", ")
}

pub fn short(v: f64) -> String {
    if v < 1.0 { format!("{v:.2}") } else if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") }
}

pub fn edge(s: f64) -> &'static str {
    if s < 1.0 { "dull" } else if s < 1.75 { "neither dull nor bright" } else if s < 2.6 { "bright" } else { "very bright, can be piercing when loud" }
}

pub fn heft(l: f64) -> &'static str {
    if l < 0.03 { "little low end" } else if l < 0.12 { "some low end" } else { "much low end" }
}

const SAID: &str = "Loudness and roughness assume playback at which a voice sounds as at a table (65 dB); compare sounds with each other rather than trust one value.\n";

pub fn open(path: &Path) -> Result<(Ear, Vec<[f32; 2]>), String> {
    let data = match crate::wave::read(path, 60.0) {
        Some(d) => d,
        None => crate::sound::some(path, 60.0)?,
    };
    let loud = data.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
    if loud < 1e-4 {
        return Err(format!("{} is silent", path.display()));
    }
    Ok((ear::listen(&data, ear::FULL), data))
}

pub fn ring(e: &Ear) -> Option<f64> {
    ear::middle_of(e.falls.iter().filter(|f| (450.0..4500.0).contains(&f.hz) && f.part > 1e-3).filter_map(|f| f.time).collect())
}

pub fn first(e: &Ear) -> String {
    let mut v = vec![if e.steady { "goes on evenly".to_string() } else { format!("{} attack", if e.attack < 0.004 { "hard" } else if e.attack < 0.02 { "quick" } else if e.attack < 0.08 { "soft" } else { "slow" }) }];
    v.push(edge(e.loud.sharp).split(',').next().unwrap_or("").into());
    v.push(heft(e.loud.low).into());
    v.push(if e.tone.clear > 0.6 { format!("a clear tone at {:.0} Hz", e.tone.hz) } else if e.tone.clear > 0.25 { format!("half tone, half noise around {:.0} Hz", e.tone.hz) } else { "noise without a pitch".into() });
    if !e.steady {
        v.push(ring(e).map_or("ringing cannot be measured".into(), |r| if r < 0.15 { "dead, it does not ring".into() } else if r < 0.4 { format!("gone at once ({r:.1} s)") } else { format!("rings {r:.1} s") }));
    }
    let mut t = format!("  In short {}; {:.2} s long, {:.0} sone\n", v.join(", "), e.long, e.loud.most);
    if let Some(a) = e.again.as_ref().filter(|a| a.same) {
        t += &format!("  COPIED   the same bit of sound comes back exactly every {:.2} s. No real sound does that: this one was made or looped\n", a.every);
    }
    t
}

pub fn numbers(e: &Ear) -> serde_json::Value {
    let r = |v: f64| (v * 1000.0).round() / 1000.0;
    serde_json::json!({"length": r(e.long), "silence_before": r(e.start), "strongest_at": r(e.top), "hits": e.hits, "goes_on": e.steady, "sone": r(e.loud.most), "peak_db": r(e.peak), "attack_ms": r(e.attack * 1000.0), "sharpness_acum": r(e.loud.sharp), "middle_hz": r(e.middle), "low_end": r(e.loud.low), "pitch_clearness": r(e.tone.clear), "tone_hz": r(e.tone.hz), "dies_60db": e.falls.iter().filter(|f| f.part > 1e-3 && f.hz > 100.0).map(|f| serde_json::json!({"hz": f.hz, "seconds": f.time.map(r)})).collect::<Vec<_>>(), "copied_every": e.again.as_ref().filter(|a| a.same).map(|a| r(a.every))})
}

fn told(e: &Ear, short: bool) -> String {
    if short { first(e) } else { tell(e) }
}

pub fn tell(e: &Ear) -> String {
    let mut t = first(e);
    t += &format!("  Length   {:.2} s", e.long);
    if e.start > 0.02 {
        t += &format!(", after {:.2} s of silence", e.start);
    }
    t += &if e.steady { ", goes on evenly\n".to_string() } else if e.hits > 1 { format!(", {} separate hits, the strongest at {:.2} s\n", e.hits, e.top) } else { format!(", strongest at {:.2} s\n", e.top) };
    t += &format!("  Loud     {:.0} sone at its loudest, {:.0} for most of its loud part, peak {:.0} dB\n", e.loud.most, e.loud.five, e.peak);
    if !e.steady {
        t += &format!("  Attack   {} ms: {}\n", short(e.attack * 1000.0), if e.attack < 0.004 { "hard" } else if e.attack < 0.02 { "quick" } else if e.attack < 0.08 { "soft" } else { "swells" });
    }
    t += &format!("  Tone     sharpness {:.1} acum ({}), middle of the spectrum {:.0} Hz\n", e.loud.sharp, edge(e.loud.sharp), e.middle);
    t += &format!("  Low end  {:.0}% of the loudness below 200 Hz ({})\n", e.loud.low * 100.0, heft(e.loud.low));
    t += &match e.tone.clear {
        k if k > 0.6 => format!("  Pitch    clear, strongest tone {:.0} Hz\n", e.tone.hz),
        k if k > 0.25 => format!("  Pitch    tone and noise mixed, strongest tone {:.0} Hz\n", e.tone.hz),
        _ => "  Pitch    none, it is noise\n".into(),
    };
    if let Some(r) = e.rough.filter(|_| e.long > 0.25) {
        t += if r < 0.25 { "  Surface  smooth\n" } else if r < 0.8 { "  Surface  roughly speaking a little rough\n" } else { "  Surface  roughly speaking rough, it rattles or buzzes\n" };
    }
    if let Some(f) = e.flutter.filter(|f| *f > 0.3) {
        t += &format!("  Wavers   {}, up and down a few times a second\n", if f > 1.0 { "strongly" } else { "a little" });
    }
    if !e.steady {
        let loud: Vec<&ear::Fall> = e.falls.iter().filter(|f| f.part > 1e-3 && f.hz > 100.0).collect();
        let falls: Vec<String> = loud.iter().filter_map(|f| f.time.map(|t| format!("{:.0} Hz {:.2} s", f.hz, t))).collect();
        let lost: Vec<String> = loud.iter().filter(|f| f.time.is_none()).map(|f| format!("{:.0}", f.hz)).collect();
        if falls.is_empty() {
            t += "  Dies     cannot be measured here: no band falls 25 dB clear of the background\n";
        } else {
            t += &format!("  Dies     by 60 dB (extrapolated from 15 dB) in: {}{}{}\n", falls.join(", "), if lost.is_empty() { String::new() } else { format!("; cannot be measured at {} Hz", lost.join(", ")) }, match e.law {
                Some((slope, _)) if slope < -0.35 => ". High tones die first, as in a real thing",
                Some((slope, at)) if slope.abs() < 0.12 && at > 0.25 && e.tone.clear > 0.4 => ". All tones die at one rate, real things lose the high ones first",
                _ => "",
            });
        }
        if let Some(c) = e.early {
            t += &format!("  Room     {:.0}% of it comes later than 80 ms: {}\n", 100.0 / (1.0 + 10f64.powf(c / 10.0)), if c > 12.0 { "dry" } else if e.tone.clear > 0.5 { "the thing itself rings on" } else if c > 4.0 { "a little room" } else { "a long tail, or several events" });
        }
    }
    if let Some(a) = e.again.as_ref().filter(|a| !a.same) {
        t += &format!("  Repeats  in a beat of {:.2} s\n", a.every);
    }
    t
}

pub fn brief(e: &Ear) -> String {
    let mut v = vec![];
    if !e.steady {
        v.push(if e.attack < 0.004 { "hard attack" } else if e.attack < 0.02 { "quick attack" } else { "soft attack" });
    }
    v.extend([edge(e.loud.sharp).split(',').next().unwrap_or(""), heft(e.loud.low), if e.tone.clear > 0.6 { "a clear tone" } else if e.tone.clear > 0.25 { "tone and noise" } else { "noise" }]);
    format!("heard as {}", v.join(", "))
}

fn sing(v: &mut [[f32; 2]], cure: Cure, top: usize) {
    let rate = crate::ear::RATE;
    match cure {
        Cure::Damp(time) => v.iter_mut().enumerate().skip(top).for_each(|(i, s)| { let g = (-6.9 * (i - top) as f64 / rate / time).exp() as f32; *s = [s[0] * g, s[1] * g]; }),
        Cure::Dull(cut) | Cure::Bright(cut) => {
            let k = 1.0 - (-std::f64::consts::TAU * cut / rate).exp() as f32;
            let mut low = [0f32; 2];
            let bright = matches!(cure, Cure::Bright(_));
            for s in v.iter_mut() {
                for c in 0..2 {
                    low[c] += (s[c] - low[c]) * k;
                    s[c] = if bright { (s[c] + 1.5 * (s[c] - low[c])) * 0.5 } else { low[c] };
                }
            }
        }
        Cure::Thin(cut) => {
            let k = 1.0 - (-std::f64::consts::TAU * cut / rate).exp() as f32;
            let mut low = [[0f32; 2]; 2];
            for s in v.iter_mut() {
                for c in 0..2 {
                    for l in &mut low {
                        l[c] += (s[c] - l[c]) * k;
                        s[c] -= l[c];
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Cure {
    Damp(f64),
    Dull(f64),
    Bright(f64),
    Thin(f64),
}

const CURES: [(Cure, &str); 12] = [
    (Cure::Damp(1.2), "let it die away faster, as if damped (60 dB more in 1.2 s)"),
    (Cure::Damp(0.6), "let it die away faster, as if damped (60 dB more in 0.6 s)"),
    (Cure::Damp(0.3), "let it die away much faster (60 dB more in 0.3 s)"),
    (Cure::Damp(0.15), "let it die away much faster (60 dB more in 0.15 s)"),
    (Cure::Dull(9000.0), "take the tones above 9 kHz down (6 dB per octave)"),
    (Cure::Dull(5000.0), "take the tones above 5 kHz down (6 dB per octave)"),
    (Cure::Dull(2500.0), "take the tones above 2.5 kHz down (6 dB per octave)"),
    (Cure::Bright(6000.0), "lift the tones above 6 kHz by 8 dB"),
    (Cure::Bright(3000.0), "lift the tones above 3 kHz by 8 dB"),
    (Cure::Bright(1500.0), "lift the tones above 1.5 kHz by 8 dB"),
    (Cure::Thin(120.0), "take the tones below 120 Hz out"),
    (Cure::Thin(250.0), "take the tones below 250 Hz out"),
];

fn one(words: &str, out: Option<&str>) -> Result<String, String> {
    let (r, lost) = matter::read(words)?;
    let data = foley::render(&r);
    let e = ear::listen(&data, ear::FULL);
    let mut text = format!("{}: {}\n", r.title(), facts(&r));
    if !lost.is_empty() {
        text += &format!("Not understood and left out: {}. The words that work: postyframes sounds\n", lost.join(", "));
    }
    text += &tell(&e);
    text += SAID;
    match out {
        Some(o) => {
            fs::write(o, wav(&data)).map_err(|e| format!("can't write {o}: {e}"))?;
            text += &format!("{o} written, for listening\n");
        }
        None => text += &format!("In a film: <sound start=\"1s\" make=\"{}\"/>, or sound=\"{}\" on the thing itself\n", r.said, r.said),
    }
    Ok(text)
}

fn some(file: &str, short: bool) -> Result<(String, Ear), String> {
    let (e, data) = open(Path::new(file))?;
    Ok((format!("{file}{}\n{}", if data.len() as f64 >= 59.9 * ear::RATE { ", its first minute" } else { "" }, told(&e, short)), e))
}

pub fn cures(data: &[[f32; 2]], e: &Ear) -> Vec<(&'static str, Vec<[f32; 2]>, Ear)> {
    let top = (e.top * ear::RATE) as usize;
    CURES.par_iter().map(|(c, name)| {
        let mut d = data.to_vec();
        sing(&mut d, *c, top);
        let e = ear::listen(&d, ear::FULL);
        (*name, d, e)
    }).collect()
}

fn beside(names: &[&String], all: &[Ear]) -> String {
    let times = |a: f64, b: f64, more: &str, less: &str| { let k = a / b.max(1e-6); (!(0.8..1.25).contains(&k)).then(|| if k > 1.0 { format!("{k:.1} times {more}") } else { format!("{:.1} times {less}", 1.0 / k.max(1e-6)) }) };
    let mut t = format!("Compared with {}:\n", names[0]);
    for (n, e) in names.iter().zip(all).skip(1) {
        let b = &all[0];
        let mut v = vec![times(e.loud.most, b.loud.most, "louder", "quieter"), times(e.loud.sharp, b.loud.sharp, "sharper", "duller"), times(e.long, b.long, "longer", "shorter")];
        if let (Some(x), Some(y)) = (ring(e), ring(b)) {
            v.push(times(x, y, "longer ringing", "shorter ringing"));
        }
        let d = (e.loud.low - b.loud.low) * 100.0;
        v.push((d.abs() > 4.0).then(|| format!("{:.0} points {} low end", d.abs(), if d > 0.0 { "more" } else { "less" })));
        let k = e.tone.clear - b.tone.clear;
        v.push((k.abs() > 0.25).then(|| if k > 0.0 { "more of a tone".into() } else { "more of a noise".into() }));
        if e.attack.max(b.attack) > 0.01 {
            v.push(times(e.attack.max(0.001), b.attack.max(0.001), "slower to rise", "quicker to rise"));
        }
        let v: Vec<String> = v.into_iter().flatten().collect();
        t += &format!("  {n}: {}\n", if v.is_empty() { "nearly the same in every number".into() } else { v.join(", ") });
    }
    t
}

pub fn sounds(words: &[String], out: Option<&str>, all: bool, json: bool) -> Result<String, String> {
    let own = words;
    if own.iter().all(|w| w.trim().is_empty()) {
        return Ok(matter::list());
    }
    if own[0].to_ascii_lowercase().ends_with(".html") {
        return crate::aim::film(Path::new(&own[0]), &own[1..], out, all, json);
    }
    let ends = |w: &String| [".wav", ".mp3", ".m4a", ".aac", ".ogg", ".opus", ".flac", ".mp4", ".mov", ".webm", ".aif", ".aiff"].iter().any(|e| w.to_ascii_lowercase().ends_with(e));
    if let Some(w) = own.iter().find(|w| ends(w) && !Path::new(w).is_file()) {
        return Err(format!("there is no file {w}"));
    }
    if json && !own.iter().any(ends) {
        let r = matter::read(&own.join(" "))?.0;
        let data = foley::render(&r);
        if let Some(o) = out {
            fs::write(o, wav(&data)).map_err(|e| format!("can't write {o}: {e}"))?;
        }
        return Ok(serde_json::json!([{"name": r.said, "made": r.title(), "numbers": numbers(&ear::listen(&data, ear::FULL))}]).to_string() + "\n");
    }
    if !own.iter().any(ends) {
        return one(&own.join(" "), out);
    }
    if out.is_some() {
        return Err("-o writes a sound made from words, or a file brought closer to a moment: postyframes sounds film.html \"#lid lands\" file.wav -o better.wav".into());
    }
    let (mut text, mut ears, mut names) = (String::new(), vec![], vec![]);
    let short = own.len() > 1 && !all;
    let each: Vec<Result<(String, Ear), String>> = own.par_iter().map(|w| Ok(if ends(w) { some(w, short)? } else { let r = matter::read(w)?.0; let e = ear::listen(&foley::render(&r), ear::FULL); (format!("{w}\n{}", told(&e, short)), e) })).collect();
    for (w, r) in own.iter().zip(each) {
        let (t, e) = r?;
        text += &t;
        ears.push(e);
        names.push(w);
    }
    if json {
        return Ok(serde_json::Value::Array(names.iter().zip(&ears).map(|(n, e)| serde_json::json!({"name": n, "numbers": numbers(e)})).collect()).to_string() + "\n");
    }
    if ears.len() > 1 {
        text += &beside(&names, &ears);
    }
    Ok(text + SAID)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_vessel_holds_does_not_turn_it_into_water() {
        let made = |w: &str| matter::read(w).unwrap().0.title();
        assert_eq!(made("wine glass on a wooden table"), "glass on wood table");
        assert_eq!(made("milk jug on stone"), "ceramic vase on stone");
        assert_eq!(made("wine poured into a glass"), "pour");
        assert_eq!(made("water on stone"), "stream");
    }

    #[test]
    fn a_harder_hit_touches_shorter_and_sounds_brighter() {
        let mut missed = vec![];
        for what in ["wood lid on ceramic vase", "wooden block on a table", "steel spoon on stone", "iron lid on stone", "glass bottle on stone", "wine glass on a wooden table", "stone on stone", "brick on concrete", "bone on wood"] {
            for seed in 1..=5 {
                let of = |how: &str| {
                    let mut r = matter::read(&format!("{what}, {how}")).unwrap().0;
                    r.seed = seed;
                    (foley::touch(&r.a, &r.under(), r.weight(), r.pace()), ear::listen(&foley::render(&r), ear::FULL).middle)
                };
                let (soft, hard) = (of("soft"), of("hard"));
                let least = if soft.0 > 1e-4 { soft.1 } else { soft.1 * 0.98 };
                if hard.0 >= soft.0 || hard.1 <= least {
                    missed.push(format!("{what}, {seed}: soft {soft:?}, hard {hard:?}"));
                }
            }
        }
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }
}
