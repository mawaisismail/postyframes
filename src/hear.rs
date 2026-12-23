use crate::{
    film::{self, Film, Problem},
    sound::{self, Cue, RATE, Source},
    tell::{self, Event},
};
use std::{f64::consts::PI, path::Path, process::Command};

const BLOCK: usize = 480;
const CEILING: f64 = 0.80;
const TARGET: f64 = -14.0;
const HARD: f64 = 4.0;
const EFFORT: f64 = 10.0;

type Pair = [f32; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Voice,
    Music,
    Effect,
    File,
    Onset,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub sort: Sort,
    pub name: String,
    pub from: f64,
    pub to: f64,
    pub onset: f64,
    pub top: f64,
    pub peak: f64,
    pub level: f64,
    pub over: Option<f64>,
    pub cut: Option<f64>,
    pub flat: f64,
    pub volume: f64,
    pub tone: String,
    pub under: bool,
    first: usize,
    energy: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct Spell {
    pub at: f64,
    pub to: f64,
    pub over: f64,
}

pub struct Ears {
    pub name: String,
    pub seconds: f64,
    pub film: bool,
    pub parts: Vec<Part>,
    pub words: Vec<(String, f64, f64)>,
    pub loud: f64,
    pub peak: (f64, f64),
    pub top: (f64, f64),
    pub silent: Vec<(f64, f64)>,
    pub voice: Vec<Spell>,
    pub hard: Vec<Spell>,
    pub pressed: Vec<(f64, f64, usize)>,
    pub flat: f64,
    pub sides: f64,
    pub events: Vec<Event>,
    pub scenes: Vec<(f64, String)>,
    pub ending: Option<f64>,
    pub picture: bool,
    pub mono: bool,
    data: Vec<Pair>,
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
}

fn lufs(energy: f64) -> f64 {
    if energy <= 1e-12 { f64::NEG_INFINITY } else { -0.691 + 10.0 * energy.log10() }
}

fn show(v: f64) -> String {
    if v.is_finite() { format!("{v:.1}") } else { "-inf".into() }
}

fn weighted(data: &[Pair], mono: bool) -> Vec<f32> {
    let shelf = ([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]);
    let pass = ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]);
    let mut kept = [[[0.0f64; 2]; 2]; 2];
    data.chunks(BLOCK)
        .map(|part| {
            let mut sum = 0.0;
            for s in part {
                for side in 0..if mono { 1 } else { 2 } {
                    let mut x = s[side] as f64;
                    for (k, (b, a)) in [&shelf, &pass].into_iter().enumerate() {
                        let z = &mut kept[side][k];
                        let y = b[0] * x + z[0];
                        z[0] = b[1] * x - a[0] * y + z[1];
                        z[1] = b[2] * x - a[1] * y;
                        x = y;
                    }
                    sum += x * x;
                }
            }
            (sum / part.len() as f64) as f32
        })
        .collect()
}

fn mean(e: &[f32]) -> f64 {
    e.iter().map(|v| *v as f64).sum::<f64>() / e.len().max(1) as f64
}

pub fn loudness(energy: &[f32]) -> f64 {
    let blocks: Vec<f64> = if energy.len() < 40 { vec![mean(energy)] } else { (0..=energy.len() - 40).step_by(10).map(|i| mean(&energy[i..i + 40])).collect() };
    let gated = |over: f64| {
        let live: Vec<f64> = blocks.iter().copied().filter(|b| lufs(*b) > over).collect();
        live.iter().sum::<f64>() / live.len().max(1) as f64
    };
    let first = gated(-70.0);
    lufs(gated((lufs(first) - 10.0).max(-70.0)))
}

fn between() -> &'static [[f32; 24]; 3] {
    static TAPS: std::sync::OnceLock<[[f32; 24]; 3]> = std::sync::OnceLock::new();
    TAPS.get_or_init(|| {
        std::array::from_fn(|p| {
            let shift = (p + 1) as f64 / 4.0;
            let raw: [f64; 24] = std::array::from_fn(|i| {
                let x = i as f64 - 11.0 - shift;
                (PI * x).sin() / (PI * x) * (0.5 + 0.5 * (PI * x / 12.5).cos())
            });
            let sum: f64 = raw.iter().sum();
            raw.map(|v| (v / sum) as f32)
        })
    })
}

fn tall(data: &[Pair], i: usize, side: usize, floor: f32) -> f32 {
    let own = data[i][side].abs();
    let next = data.get(i + 1).map_or(0.0, |s| s[side].abs());
    if own.max(next) < floor {
        return own;
    }
    between().iter().fold(own, |best, taps| {
        let v: f32 = taps.iter().enumerate().map(|(k, t)| (i + k).checked_sub(11).and_then(|j| data.get(j)).map_or(0.0, |s| s[side] * t)).sum();
        best.max(v.abs())
    })
}

pub fn true_peak(data: &[Pair]) -> (f64, f64) {
    let plain = data.iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
    let mut best = (plain, 0);
    for i in 0..data.len() {
        for side in 0..2 {
            let v = tall(data, i, side, plain * 0.6);
            if v > best.0 || (best.1 == 0 && v >= plain) {
                best = (v, i);
            }
        }
    }
    (db(best.0 as f64), best.1 as f64 / RATE)
}

fn press(data: &[Pair], gain: f64) -> (Vec<Pair>, Vec<f32>) {
    let g = 10f64.powf(gain / 20.0) as f32;
    let need: Vec<f32> = (0..data.len()).map(|i| (CEILING as f32 / (tall(data, i, 0, 0.6 / g).max(tall(data, i, 1, 0.6 / g)) * g).max(1e-9)).min(1.0)).collect();
    let mut turn = need.clone();
    for (back, time) in [(true, 0.002), (false, 0.06)] {
        let (mut held, mut slope) = (1f32, 0f32);
        for k in 0..turn.len() {
            let i = if back { turn.len() - 1 - k } else { k };
            held = (held + slope).min(1.0);
            if turn[i] <= held {
                held = turn[i];
                slope = (1.0 - held) / (time * RATE) as f32;
            }
            turn[i] = held;
        }
    }
    let long = data.len() as f64 / RATE;
    let out = data
        .iter()
        .zip(&turn)
        .enumerate()
        .map(|(i, (s, t))| {
            let at = i as f64 / RATE;
            let k = g * t * (at / 0.01).min(((long - at) / 0.05).min(1.0)) as f32;
            [s[0] * k, s[1] * k]
        })
        .collect();
    (out, need)
}

fn tone(data: &[Pair], at: usize) -> String {
    const N: usize = 4096;
    let from = at.saturating_sub(N / 8).min(data.len().saturating_sub(N));
    let mut re: Vec<f64> = (0..N).map(|i| data.get(from + i).map_or(0.0, |s| (s[0] + s[1]) as f64 / 2.0) * (0.5 - 0.5 * (2.0 * PI * i as f64 / N as f64).cos())).collect();
    let mut im = vec![0.0; N];
    for i in 0..N {
        let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
        if i < j {
            re.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= N {
        for start in (0..N).step_by(size) {
            for k in 0..size / 2 {
                let (s, c) = (-2.0 * PI * k as f64 / size as f64).sin_cos();
                let (a, b) = (start + k, start + k + size / 2);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        size *= 2;
    }
    let hz = RATE / N as f64;
    let power: Vec<f64> = (0..N / 2).map(|k| if k < 3 { 0.0 } else { re[k] * re[k] + im[k] * im[k] }).collect();
    let all: f64 = power.iter().sum();
    if all < 1e-9 {
        return String::new();
    }
    let most = (3..N / 2).max_by(|a, b| power[*a].total_cmp(&power[*b])).unwrap_or(3);
    let near: f64 = power[most.saturating_sub(3)..(most + 4).min(N / 2)].iter().sum();
    let middle = (power.iter().enumerate().map(|(k, p)| (k.max(1) as f64).ln() * p).sum::<f64>() / all).exp() * hz;
    if near > all * 0.35 { format!("tone {:.0} Hz", most as f64 * hz) } else { format!("spread around {middle:.0} Hz") }
}

fn finished(mix: &[Pair]) -> (Vec<Pair>, Vec<f32>, f64) {
    let first = loudness(&weighted(mix, false));
    let mut gain = if first.is_finite() { (TARGET - first).clamp(-30.0, 24.0) } else { 0.0 };
    let mut made = press(mix, gain);
    let miss = TARGET - loudness(&weighted(&made.0, false));
    if miss.is_finite() && miss.abs() >= 0.3 {
        gain += miss.clamp(-4.0, 4.0);
        made = press(mix, gain);
    }
    (made.0, made.1, gain)
}

fn quiet(energy: &[f32], seconds: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = vec![];
    let mut from = None;
    for k in 0..=energy.len() {
        let low = energy.get(k).is_some_and(|e| lufs(*e as f64) < -60.0);
        match (low, from) {
            (true, None) => from = Some(k),
            (false, Some(f)) => {
                if k - f >= 30 {
                    out.push((f as f64 / 100.0, (k as f64 / 100.0).min(seconds)));
                }
                from = None;
            }
            _ => {}
        }
    }
    out
}

fn highest(energy: &[f32]) -> (f64, f64) {
    (0..energy.len().saturating_sub(39).max(1)).step_by(5).map(|i| (lufs(mean(&energy[i..(i + 40).min(energy.len())])), i as f64 / 100.0 + 0.2)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f64::NEG_INFINITY, 0.0))
}

fn spells(voice: &[f32], rest: &[f32], from: usize, to: usize) -> Option<f64> {
    let to = to.min(voice.len());
    let (mut a, mut b, mut n) = (0.0, 0.0, 0);
    let most = voice.iter().copied().fold(0.0, f32::max);
    for k in from..to {
        if voice[k] > most * 0.003 {
            (a, b, n) = (a + voice[k] as f64, b + rest[k] as f64, n + 1);
        }
    }
    (n >= 4).then(|| (10.0 * (a / b.max(1e-12)).log10()).min(60.0))
}

fn part(cue: &Cue, name: String, layer: &sound::Layer, gain: f64, seconds: f64) -> Part {
    let scale = 10f64.powf(gain / 20.0);
    let pad = layer.first % BLOCK;
    let mut data = vec![[0f32; 2]; pad];
    data.extend(layer.data.iter().map(|s| s.map(|v| v * scale as f32)));
    let first = layer.first / BLOCK;
    let energy = weighted(&data, false);
    let sort = match (&cue.source, cue.speech) {
        (_, true) => Sort::Voice,
        (Source::Effect(_), _) => Sort::Effect,
        _ if cue.repeat || cue.end.min(seconds) - cue.start >= (seconds * 0.5).min(5.0) => Sort::Music,
        _ => Sort::File,
    };
    let fine: Vec<f32> = data.chunks(96).map(|c| c.iter().flatten().fold(0f32, |a, b| a.max(b.abs()))).collect();
    let high = fine.iter().copied().fold(0f32, f32::max);
    let start = (layer.first - pad) as f64 / RATE;
    let onset = fine.iter().position(|v| *v > high * 0.1).unwrap_or(0) as f64 * 0.002 + start;
    let top = fine.iter().position(|v| *v >= high).unwrap_or(0) as f64 * 0.002 + start;
    let last = fine.iter().rposition(|v| *v > high * 0.02).map_or(start, |i| (i + 1) as f64 * 0.002 + start);
    let live: Vec<f32> = energy.iter().copied().filter(|e| *e > energy.iter().copied().fold(0.0, f32::max) * 0.003).collect();
    let end = (layer.first + layer.data.len()) as f64 / RATE;
    let tail = data[data.len().saturating_sub(2400)..].iter().flatten().fold(0f32, |a, b| a.max(b.abs())) as f64;
    let cut = (end >= seconds - 0.02 && layer.more > 2400 && !data.is_empty() && cue.fade.1 <= 0.0 && db(tail) > -35.0 && tail > high as f64 * 0.1).then(|| db(tail));
    Part { sort, name, from: cue.start, to: if sort == Sort::Effect { last } else { end }, onset: onset.max(cue.start), top, peak: db(high as f64), level: lufs(mean(&live)), over: None, cut, flat: layer.flat, volume: cue.volume, tone: tone(&data, ((top - start) * RATE) as usize), under: false, first, energy }
}

fn lay(parts: &[Part], n: usize, pick: impl Fn(usize) -> bool) -> Vec<f32> {
    let mut out = vec![0f32; n];
    for p in parts.iter().enumerate().filter(|p| pick(p.0)).map(|p| p.1) {
        for (o, e) in out[p.first.min(n)..].iter_mut().zip(&p.energy) {
            *o += e;
        }
    }
    out
}

fn called(cue: &Cue, words: &[(String, f64, f64)]) -> String {
    if cue.speech {
        let said: Vec<&str> = words.iter().filter(|w| w.1 >= cue.start - 0.01 && w.1 < cue.end).map(|w| w.0.as_str()).collect();
        return if said.is_empty() { "voice".into() } else { format!("voice \"{}{}\"", said[..said.len().min(7)].join(" "), if said.len() > 7 { " …" } else { "" }) };
    }
    match &cue.source {
        Source::Effect(e) => e.clone(),
        Source::File(p, _) => p.file_name().map_or("sound".into(), |n| n.to_string_lossy().to_string()),
    }
}

pub fn film(film: &Film, name: &str, events: bool) -> Result<Ears, String> {
    let seconds = film.dur;
    let n = (seconds * RATE).round() as usize;
    let talk = sound::talking(&film.cues, seconds);
    let mut layers = vec![];
    let mut mix = vec![[0f32; 2]; n];
    for c in &film.cues {
        let l = sound::layer(c, seconds, &talk)?;
        for (o, s) in mix[l.first.min(n)..].iter_mut().zip(&l.data) {
            *o = [o[0] + s[0], o[1] + s[1]];
        }
        layers.push(l);
    }
    let (data, need, gain) = finished(&mix);
    let mut parts: Vec<Part> = film.cues.iter().zip(&layers).map(|(c, l)| part(c, called(c, &film.said), l, gain, seconds)).collect();
    drop((layers, mix));
    let energy = weighted(&data, false);
    let blocks = energy.len();
    for i in 0..parts.len() {
        let p = &parts[i];
        if parts.len() < 2 || p.sort == Sort::Music || p.energy.is_empty() {
            continue;
        }
        let rest = lay(&parts, blocks, |k| k != i);
        let talk = lay(&parts, blocks, |k| k != i && parts[k].sort == Sort::Voice);
        let most = p.energy.iter().copied().fold(0.0, f32::max);
        let (mut a, mut b, mut v) = (0.0, 0.0, 0.0);
        for (k, e) in p.energy.iter().enumerate().filter(|x| *x.1 > most * 0.05) {
            a += *e as f64;
            b += rest.get(p.first + k).copied().unwrap_or(0.0) as f64;
            v += talk.get(p.first + k).copied().unwrap_or(0.0) as f64;
        }
        parts[i].under = v > b * 0.5;
        parts[i].over = Some(10.0 * (a / b.max(a * 1e-6)).log10()).filter(|v| v.is_finite());
    }
    let speaks = parts.iter().any(|p| p.sort == Sort::Voice);
    let (mut voice, mut hard): (Vec<Spell>, Vec<Spell>) = (vec![], vec![]);
    if speaks && parts.iter().any(|p| p.sort != Sort::Voice) {
        let v = lay(&parts, blocks, |k| parts[k].sort == Sort::Voice);
        let r = lay(&parts, blocks, |k| parts[k].sort != Sort::Voice);
        for s in 0..seconds.ceil() as usize {
            if let Some(over) = spells(&v, &r, s * 100, s * 100 + 100) {
                voice.push(Spell { at: s as f64, to: (s as f64 + 1.0).min(seconds), over });
            }
        }
        let spans: Vec<(f64, f64)> = if film.said.is_empty() { (0..(seconds * 4.0) as usize).map(|k| (k as f64 / 4.0, k as f64 / 4.0 + 0.25)).collect() } else { film.said.iter().map(|w| (w.1, w.2)).collect() };
        for (a, b) in spans {
            if let Some(over) = spells(&v, &r, (a * 100.0) as usize, (b * 100.0).ceil() as usize).filter(|o| *o < HARD) {
                match hard.last_mut() {
                    Some(h) if a - h.to < 0.3 => (h.to, h.over) = (b, h.over.min(over)),
                    _ => hard.push(Spell { at: a, to: b, over }),
                }
            }
        }
    }
    let mut pressed: Vec<(f64, f64, usize)> = vec![];
    for (k, c) in need.chunks(BLOCK).enumerate() {
        let over = -db(c.iter().copied().fold(1f32, f32::min) as f64);
        let who = |parts: &[Part]| (0..parts.len()).max_by(|a, b| { let e = |i: &usize| k.checked_sub(parts[*i].first).and_then(|j| parts[*i].energy.get(j)).copied().unwrap_or(0.0); e(a).total_cmp(&e(b)) }).unwrap_or(0);
        if over > 3.0 {
            let (t, w) = (k as f64 / 100.0, who(&parts));
            match pressed.iter_mut().find(|p| p.2 == w) {
                Some(p) if p.1 >= over => {}
                Some(p) => (p.0, p.1) = (t, over),
                None => pressed.push((t, over, w)),
            }
        }
    }
    let scenes = film.scenes.iter().skip(1).map(|s| (s.start, s.id.clone())).collect();
    let events = if events { tell::events(film) } else { vec![] };
    let mut ears = Ears { name: name.into(), seconds, film: true, parts, words: film.said.clone(), loud: loudness(&energy), peak: true_peak(&data), top: highest(&energy), silent: quiet(&energy, seconds), voice, hard, pressed, flat: 0.0, sides: 0.0, events, scenes, ending: None, picture: true, mono: false, data };
    ears.parts.sort_by(|a, b| a.from.total_cmp(&b.from));
    ears.pressed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(ears)
}

fn probe(path: &Path, stream: &str, what: &str) -> Option<String> {
    let o = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-select_streams", stream, "-show_entries", what, "-of", "csv=p=0"]).arg(path).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().trim_end_matches(',').to_string()).filter(|l| !l.is_empty())
}

fn watched(path: &Path) -> Vec<Event> {
    const SIDE: usize = 64;
    const FPS: f64 = 30.0;
    let Ok(o) = Command::new("ffmpeg").args(["-v", "error", "-protocol_whitelist", "file,pipe", "-format_whitelist", sound::MEDIA, "-i"]).arg(path).args(["-an", "-vf", "fps=30,scale=64:64:flags=area,format=gray", "-f", "rawvideo", "-"]).output() else { return vec![] };
    let frames: Vec<&[u8]> = o.stdout.chunks_exact(SIDE * SIDE).collect();
    let far: Vec<f64> = std::iter::once(0.0).chain(frames.windows(2).map(|w| w[0].iter().zip(w[1]).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / (SIDE * SIDE) as f64)).collect();
    let near = |a: usize, b: usize| { let s = &far[a.min(far.len())..b.min(far.len())]; s.iter().sum::<f64>() / s.len().max(1) as f64 };
    let mut out: Vec<Event> = vec![];
    let mut say = |k: usize, what: &str, weight: f64| {
        let t = k as f64 / FPS;
        if out.last().is_none_or(|e| t - e.from > 0.2 || weight < e.weight) {
            out.push(Event { from: t, rest: t, to: t, who: "the picture".into(), what: what.into(), weight });
        }
    };
    for k in 1..far.len() {
        let (before, after) = (near(k.saturating_sub(5), k), near(k + 1, k + 5));
        if far[k] > 6.0 && far[k] > before.max(after) * 4.0 {
            say(k, "cuts", 0.0);
        } else if near(k, k + 4) > before * 3.0 + 0.25 && far[k] > before * 2.0 + 0.1 {
            say(k, "starts to move", 0.02);
        } else if k > 5 && k + 5 < far.len() && before > near(k, k + 5) * 3.0 + 0.25 {
            say(k, "comes to rest", 0.05);
        }
    }
    out
}

fn onsets(energy: &[f32]) -> Vec<(usize, f64)> {
    let level: Vec<f64> = energy.iter().map(|e| lufs(*e as f64).max(-80.0)).collect();
    let most = level.iter().copied().fold(-80.0, f64::max);
    let mut out: Vec<(usize, f64)> = vec![];
    for k in 0..level.len() {
        let before = level[k.saturating_sub(8)..k].iter().copied().fold(-80.0, f64::max);
        let after = level[k..(k + 4).min(level.len())].iter().copied().fold(-80.0, f64::max);
        let rise = after - before;
        if rise > 7.0 && level[k] > before + 3.0 && after > most - 32.0 && after > -55.0 && out.last().is_none_or(|o| k - o.0 > 11) {
            out.push((k, rise));
        }
    }
    out
}

pub fn file(path: &Path, words: Vec<(String, f64, f64)>) -> Result<Ears, String> {
    let sides: usize = probe(path, "a:0", "stream=channels").and_then(|c| c.parse().ok()).ok_or(format!("{} has no sound that can be read", path.display()))?;
    let mono = sides == 1;
    let data = if mono { sound::decode_one(path)? } else { sound::decode_two(path)? };
    let energy = weighted(&data, mono);
    let seconds = data.len() as f64 / RATE;
    let most = energy.iter().copied().fold(0.0, f32::max);
    let mut found = onsets(&energy);
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(24);
    found.sort_by_key(|f| f.0);
    let parts = found
        .iter()
        .map(|(k, rise)| {
            let at = *k as f64 / 100.0;
            let end = (*k..energy.len()).find(|j| energy[*j] < energy[*k..(*k + 5).min(energy.len())].iter().copied().fold(0.0, f32::max) * 0.01).unwrap_or(energy.len());
            let bit = &data[(k * BLOCK).min(data.len())..((k + 12) * BLOCK).min(data.len())];
            Part { sort: Sort::Onset, name: "sound begins".into(), from: at, to: end as f64 / 100.0, onset: at, top: at, peak: db(bit.iter().flatten().fold(0f32, |a, b| a.max(b.abs())) as f64), level: lufs(mean(&energy[*k..end.max(k + 1)])), over: Some(*rise), cut: None, flat: 0.0, volume: 1.0, tone: tone(&data, k * BLOCK), under: false, first: *k, energy: vec![] }
        })
        .collect();
    let mut voice = vec![];
    if words.len() > 3 {
        let inside = |k: usize| words.iter().any(|w| k as f64 / 100.0 >= w.1 - 0.02 && k as f64 / 100.0 <= w.2 + 0.05);
        let (first, last) = ((words[0].1 * 100.0) as usize, (words[words.len() - 1].2 * 100.0) as usize);
        let (mut a, mut b) = (vec![], vec![]);
        (first..last.min(energy.len())).for_each(|k| if inside(k) { a.push(energy[k]) } else { b.push(energy[k]) });
        b.sort_by(f32::total_cmp);
        if b.len() > 20 {
            voice.push(Spell { at: lufs(mean(&a)), to: lufs(mean(&b[..b.len() / 2])), over: 0.0 });
        }
    }
    let power = |s: usize| data.iter().map(|x| (x[s] as f64).powi(2)).sum::<f64>() / data.len().max(1) as f64;
    let picture = probe(path, "v:0", "stream=width").is_some();
    let back = |from: usize, to: usize| lufs(mean(&energy[energy.len().saturating_sub(from)..energy.len().saturating_sub(to)]));
    let (tail, before) = (back(9, 6), back(45, 30));
    let ending = (energy.len() > 60 && tail > lufs(most as f64) - 22.0 && tail > -40.0 && tail > before - 7.0).then_some(tail);
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
    Ok(Ears { name, seconds, film: false, parts, words, loud: loudness(&energy), peak: true_peak(&data), top: highest(&energy), silent: quiet(&energy, seconds), voice, hard: vec![], pressed: vec![], flat: sound::flattened(&data), sides: if mono { 0.0 } else { 10.0 * (power(0).max(1e-12) / power(1).max(1e-12)).log10() }, events: if picture { watched(path) } else { vec![] }, scenes: vec![], ending, picture, mono, data })
}

fn short(s: &str) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() > 46 { s.chars().take(45).collect::<String>() + "…" } else { s }
}

fn does(e: &Event, arrives: bool) -> String {
    let who = short(&e.who);
    let word = e.what.split([':', ',']).next().unwrap_or("");
    if e.who.starts_with("scene ") {
        return if arrives { format!("{who} is fully there") } else { format!("{who} begins") };
    }
    if matches!(word, "appears" | "lands" | "appear" | "land" | "cuts" | "starts to move" | "comes to rest") {
        return format!("{who} {word}");
    }
    if e.what.starts_with("appears") {
        return format!("{who} appears");
    }
    if e.what.starts_with("is gone") {
        return format!("{who} is gone");
    }
    match (word, arrives) {
        ("enters", false) => format!("{who} starts to enter"),
        ("enters", true) => format!("{who} arrives"),
        ("leaves", false) => format!("{who} starts to leave"),
        ("leaves", true) => format!("{who} has left"),
        ("comes down", false) => format!("{who} starts to come down"),
        ("goes up", false) => format!("{who} starts to rise"),
        (_, false) => format!("{who} starts to move"),
        _ => format!("{who} comes to rest"),
    }
}

fn instant(p: &Part) -> f64 {
    if p.name == "swell" { p.top } else { p.onset }
}

fn nearest<'a>(p: &Part, events: &'a [Event], reach: f64, side: f64) -> Option<(f64, &'a Event, bool)> {
    let at = instant(p);
    let mut best: Option<(f64, f64, &Event, bool)> = None;
    for e in events {
        for (t, arrives) in [(e.from, false), (e.rest, true)] {
            if arrives && e.rest - e.from < 0.1 || t < 0.01 && at > 0.1 {
                continue;
            }
            let sudden = e.rest - e.from < 0.1;
            let cost = (at - t).abs() + e.weight + if arrives { 0.02 } else if p.name == "hit" && !sudden { 0.5 } else { 0.0 };
            if (at - t).abs() <= reach && (t - at) * side >= 0.0 && best.is_none_or(|b| cost < b.0) {
                best = Some((cost, at - t, e, arrives));
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}

fn stands(over: f64) -> String {
    if over.round() < 0.0 { format!("{:.0} dB under", -over) } else { format!("only {over:.0} dB over") }
}

fn apart(d: f64) -> String {
    let ms = (d * 1000.0).round();
    if ms == 0.0 { "at the same moment".into() } else { format!("{:.0} ms {}", ms.abs(), if ms < 0.0 { "before" } else { "after" }) }
}

fn meets(p: &Part, events: &[Event]) -> String {
    if instant(p) < 0.05 {
        return "as it begins".into();
    }
    match nearest(p, events, if p.sort == Sort::Onset { 0.25 } else { 0.5 }, 0.0) {
        Some((d, e, arrives)) => {
            let turn = |d: f64| format!("{:.2} s {}", d.abs(), if d < 0.0 { "later" } else { "earlier" });
            let near = format!("{} {}", apart(d), does(e, arrives));
            if p.sort == Sort::Onset || (-0.045..=0.085).contains(&d) {
                return near;
            }
            let other = nearest(p, events, 0.8, d.signum()).map_or(String::new(), |(d, e, arrives)| format!(" (or {}: {})", turn(d), does(e, arrives)));
            format!("{near}, start it {} to meet it{other}", turn(d))
        }
        None if p.sort == Sort::Onset => "no cut or start of movement seen within 0.25 s".into(),
        None => {
            let at = instant(p);
            let during = events.iter().find(|e| e.weight < 0.06 && e.from < at && e.to > at).map_or(String::new(), |e| format!(" ({} is on its way, {:.1}-{:.1} s)", short(&e.who), e.from, e.to));
            let next = nearest(p, events, 2.0, 0.0).map_or(String::new(), |(d, e, arrives)| format!(". Nearest: {}, start it {:.2} s {} to meet it", does(e, arrives), d.abs(), if d < 0.0 { "later" } else { "earlier" }));
            format!("NOTHING ON SCREEN starts, arrives or appears within 0.5 s{during}{next}")
        }
    }
}

fn lower(ears: &Ears, a: f64, b: f64, over: f64, aim: f64, but: Option<&Part>) -> String {
    let loud = |p: &&Part| {
        let at = |t: f64| ((t * 100.0) as usize).saturating_sub(p.first).min(p.energy.len());
        mean(&p.energy[at(a)..at(b).max(at(a))])
    };
    ears.parts.iter().filter(|p| p.sort != Sort::Voice && !p.energy.is_empty() && but.is_none_or(|b| !std::ptr::eq(b, *p))).max_by(|p, q| loud(p).total_cmp(&loud(q))).map_or(String::new(), |p| format!("{}: volume {} to {:.2}", p.name, p.volume, p.volume * 10f64.powf(-(aim - over) / 20.0)))
}

fn unheard(ears: &Ears) -> Vec<(f64, String)> {
    let mut out: Vec<(&Event, usize)> = vec![];
    for e in ears.events.iter().filter(|e| e.weight < 0.03 && e.from > 0.05 && e.from < ears.seconds - 0.1) {
        let near = |t: f64| ears.parts.iter().any(|p| !matches!(p.sort, Sort::Voice | Sort::Music) && ((p.onset - t).abs() < 0.3 || (p.top - t).abs() < 0.3));
        if near(e.from) || near(e.rest) {
            continue;
        }
        match out.last_mut() {
            Some(o) if e.from - o.0.from < 0.3 => *o = (if e.weight < o.0.weight { e } else { o.0 }, o.1 + 1),
            _ => out.push((e, 0)),
        }
    }
    out.sort_by(|a, b| a.0.weight.total_cmp(&b.0.weight));
    let more = out.len().saturating_sub(10);
    out.truncate(10);
    out.sort_by(|a, b| a.0.from.total_cmp(&b.0.from));
    let mut said: Vec<(f64, String)> = out.into_iter().map(|(e, n)| (e.from, format!("{}{}{}", does(e, false), if ears.film && e.rest - e.from > 0.1 { format!(", arrives {:.2} s", e.rest) } else { String::new() }, if n > 0 { format!(" (+{n} at about that time)") } else { String::new() }))).collect();
    if let Some(last) = said.last_mut().filter(|_| more > 0) {
        last.1 += &format!("; and {more} smaller ones");
    }
    said
}

fn spoken(words: &[(String, f64, f64)], a: f64, b: f64) -> String {
    let said: Vec<&str> = words.iter().filter(|w| w.2 > a + 0.01 && w.1 < b - 0.01).map(|w| w.0.as_str()).collect();
    if said.is_empty() { String::new() } else { format!(" \"{}{}\"", said[..said.len().min(10)].join(" "), if said.len() > 10 { " …" } else { "" }) }
}

pub fn text(ears: &Ears) -> String {
    let mut out = String::new();
    if ears.film && ears.parts.is_empty() {
        out += &format!("{}  {:.1} s, no sound. A film without sound is fine.\n", ears.name, ears.seconds);
        let marks = unheard(ears);
        if !marks.is_empty() {
            out += &format!("Moments a sound could mark: {}.\nAdd one with sound=\"pop\" on an element, <sound name=\"hit\" start=\"1.2s\"/> in a scene, or sound=\"auto\" on <film>.\n", marks.iter().take(12).map(|m| format!("{:.2} s {}", m.0, m.1)).collect::<Vec<_>>().join("; "));
        }
        return out;
    }
    let head = if ears.film { format!("{} sound{}, as the finished video will sound (worked out, nothing rendered)", ears.parts.len(), if ears.parts.len() == 1 { "" } else { "s" }) } else { "a finished file".into() };
    out += &format!("{}  {:.1} s, {head}\n", ears.name, ears.seconds);
    out += &format!("Loudness {} LUFS, true peak {} dBTP at {:.2} s. Loudest around {:.1} s ({} LUFS).", show(ears.loud), show(ears.peak.0), ears.peak.1, ears.top.1, show(ears.top.0));
    out += if ears.film { " Render raises or lowers every film to about -14 LUFS (a few short effects alone stay a little below), so volume only changes how loud sounds are against each other.\n" } else { if ears.mono { " It is mono: on two speakers it plays 3 dB louder. Social platforms play at about -14 LUFS.\n" } else { " Social platforms play at about -14 LUFS.\n" } };
    let long: f64 = ears.silent.iter().map(|s| s.1 - s.0).sum();
    if long > 0.0 {
        out += &format!("Silent {:.0}% of the time: {}{}.\n", long / ears.seconds * 100.0, ears.silent.iter().take(10).map(|s| format!("{:.1}-{:.1} s", s.0, s.1)).collect::<Vec<_>>().join(", "), if ears.silent.len() > 10 { ", …" } else { "" });
    } else {
        out += "Never silent for 0.3 s or more.\n";
    }
    if ears.film {
        out += "\nWhat sounds when (peak or loudness in the finished film; \"over the rest\" is how far it stands above everything else at that moment):\n";
        for p in ears.parts.iter().take(60) {
            let mut said = vec![];
            let raise = |o: f64| {
                let need = p.volume * 10f64.powf((6.0 - o) / 20.0);
                match p.sort {
                    Sort::Voice => String::new(),
                    _ if need > 1.0 && need > p.volume => format!(", to stand 6 dB over: {}", lower(ears, p.onset, p.to, o, 6.0, Some(p))),
                    _ => format!(", volume {} to {need:.2} puts it 6 dB over", p.volume),
                }
            };
            match p.sort {
                Sort::Voice | Sort::Music => said.push(format!("{} LUFS", show(p.level))),
                _ if p.peak > db(CEILING) + 1.0 => said.push(format!("peak {:.0} dB, pressed down to -2 by render", p.peak)),
                _ => said.push(format!("peak {:.0} dB", p.peak)),
            }
            if !p.tone.is_empty() && p.sort != Sort::Voice {
                said.push(p.tone.clone());
            }
            if p.energy.is_empty() {
                said = vec!["starts after the film has ended: NEVER HEARD".into()];
            } else if let Some(o) = p.over {
                said.push(if o >= 40.0 { "alone".into() } else if o < 4.0 && p.under { format!("{:.0} dB {} the voice, so the words stay clear", o.abs(), if o < 0.0 { "under" } else { "over" }) } else if o < 0.0 { format!("{:.0} dB UNDER the rest: covered{}", -o, raise(o)) } else { format!("{o:.0} dB over the rest{}", if o < 4.0 && p.sort != Sort::Voice { format!(": half covered{}", raise(o)) } else { String::new() }) });
            }
            if p.sort == Sort::Music && ears.parts.iter().any(|v| v.sort == Sort::Voice) {
                said.push("goes down 9 dB by itself while the voice speaks".into());
            }
            if p.onset - p.from > 0.06 && p.sort != Sort::Voice && p.sort != Sort::Effect {
                said.push(format!("its first {:.2} s are silent", p.onset - p.from));
            }
            if p.name == "swell" || p.name == "whoosh" {
                said.push(format!("strongest at {:.2} s", p.top));
            }
            if matches!(p.sort, Sort::Effect | Sort::File) && !p.energy.is_empty() {
                said.push(meets(p, &ears.events));
            }
            if let Some(c) = p.cut {
                said.push(format!("CUT OFF by the end of the film, still at {c:.0} dB"));
            }
            out += &format!("{:6.2}-{:.2}  {}  {}\n", p.from, p.to.max(p.from), p.name, said.join("; "));
        }
        if ears.parts.len() > 60 {
            out += &format!("… and {} more\n", ears.parts.len() - 60);
        }
    } else if !ears.parts.is_empty() {
        out += &format!("\nWhere something starts to sound{}{}:\n", if ears.picture { ", against the picture (cuts and movement of the whole frame; small things are missed)" } else { "" }, if ears.parts.len() == 24 { " (the 24 clearest)" } else { "" });
        for p in &ears.parts {
            let near = if ears.picture { format!("; {}", meets(p, &ears.events)) } else { String::new() };
            out += &format!("{:6.2}  peak {:.0} dB, {}, {:.0} dB louder than just before{}{near}\n", p.from, p.peak, p.tone, p.over.unwrap_or(0.0), spoken(&ears.words, p.from, p.from + 0.1));
        }
    }
    let marks = if ears.picture { unheard(ears) } else { vec![] };
    if !marks.is_empty() {
        out += &format!("\nHappens on screen with no sound of its own: {}.\n", marks.iter().map(|m| format!("{:.2} s {}", m.0, m.1)).collect::<Vec<_>>().join("; "));
    }
    if ears.film && !ears.voice.is_empty() {
        let state = |o: f64| if o.round() < HARD { " HARD TO HEAR" } else if o.round() < EFFORT { " takes effort" } else { "" };
        out += &format!("\nVoice over everything else, second by second (10 dB or more is clear, under 4 is hard to hear): {}.\n", ears.voice.iter().take(90).map(|s| format!("{:.0} s {}{}", s.at, if s.over >= 40.0 { "alone".into() } else { format!("{:+.0}", s.over) }, state(s.over))).collect::<Vec<_>>().join(", "));
        if ears.hard.is_empty() {
            let least = ears.voice.iter().min_by(|a, b| a.over.total_cmp(&b.over)).filter(|s| s.over.round() < EFFORT);
            out += &least.map_or("Every word is clear.\n".to_string(), |s| format!("No word is lost. For 10 dB everywhere: {}.\n", lower(ears, s.at, s.to, s.over, EFFORT + 1.0, None)));
        }
        for h in ears.hard.iter().take(12) {
            out += &format!("Hard to hear at {:.2}-{:.2} s:{}, {} the rest. Fix: {}.\n", h.at, h.to, spoken(&ears.words, h.at, h.to), stands(h.over), lower(ears, h.at, h.to, h.over, EFFORT + 1.0, None));
        }
    }
    if let Some(v) = ears.voice.first().filter(|_| !ears.film) {
        let gap = v.at - v.to;
        out += &format!("\nWhile words are spoken it is {} LUFS, in the gaps between them {}: the words stand {gap:.0} dB over what is behind them{}.\n", show(v.at), show(v.to), if gap < HARD { ", which is hard to hear" } else if gap < EFFORT { ", which takes effort" } else { ", which is clear" });
    }
    let beats: Vec<f64> = ears.parts.iter().filter(|p| p.sort == Sort::Music).flat_map(|p| onsets(&p.energy).into_iter().map(|o| (o.0 + p.first) as f64 / 100.0)).collect();
    if beats.len() >= 4 && !ears.scenes.is_empty() {
        let near: Vec<String> = ears.scenes.iter().take(12).filter_map(|(t, id)| beats.iter().map(|b| b - t).min_by(|a, b| a.abs().total_cmp(&b.abs())).map(|d| format!("{id} at {t:.2} s: {:+.0} ms", d * 1000.0))).collect();
        out += &format!("Nearest beat of the music to each scene change: {}.\n", near.join(", "));
    }
    let wrong = mistakes(ears);
    if !wrong.is_empty() {
        out += "\nCertain mistakes:\n";
        for w in wrong {
            out += &format!("- {}\n", w.1);
        }
    }
    out
}

pub fn mistakes(ears: &Ears) -> Vec<(&'static str, String, Option<(f64, f64)>)> {
    let mut out: Vec<(&'static str, String, Option<(f64, f64)>)> = vec![];
    if ears.film && ears.parts.is_empty() {
        return out;
    }
    let steady = ears.parts.iter().any(|p| matches!(p.sort, Sort::Voice | Sort::Music));
    let mut told: Vec<&str> = vec![];
    for p in ears.parts.iter().filter(|p| p.flat > 0.005) {
        if !told.contains(&p.name.as_str()) {
            told.push(&p.name);
            out.push(("sound-clip", format!("{} is clipped in the file itself: {:.1}% of its samples sit flat at the top, which crackles. A lower volume does not repair it. Use another recording or export it again, quieter", p.name, p.flat * 100.0), Some((p.from, p.to))));
        }
    }
    for (t, over, _) in ears.pressed.iter().filter(|p| steady && p.1 > 9.0) {
        let near = |p: &&Part| t + 0.02 >= p.from && *t <= p.to;
        if let Some(p) = ears.parts.iter().filter(near).max_by(|a, b| a.peak.total_cmp(&b.peak)) {
            out.push(("sound-clip", format!("{} at {t:.2} s goes {over:.0} dB over the top of what a film can carry. Its peak is pressed flat and it drowns the rest. Lower it: volume=\"{:.2}\" instead of {}", p.name, p.volume * 10f64.powf(-(over - 2.0) / 20.0), p.volume), Some((*t, *t))));
        }
    }
    let bad: Vec<&Spell> = ears.hard.iter().filter(|h| h.over < 3.0).collect();
    let long: f64 = bad.iter().map(|h| h.to - h.at).sum();
    if long >= 0.6 {
        let least = bad.iter().map(|h| h.over).fold(f64::MAX, f64::min);
        let (a, b) = (bad[0].at, bad[bad.len() - 1].to);
        let worst = bad.iter().min_by(|a, b| a.over.total_cmp(&b.over)).map_or(String::new(), |h| lower(ears, h.at, h.to, h.over, EFFORT + 1.0, None));
        let fix = format!(". Lower {worst}");
        out.push(("voice-under", format!("the voice can't be heard well for {long:.1} s: {}{}. At its worst it is {} the other sound, and clear speech needs about 10{fix}", bad.iter().take(3).map(|h| format!("{:.1}-{:.1} s{}", h.at, h.to, spoken(&ears.words, h.at, h.to))).collect::<Vec<_>>().join(", "), if bad.len() > 3 { ", …" } else { "" }, stands(least)), Some((a, b))));
    }
    for p in &ears.parts {
        if ears.film && p.energy.is_empty() {
            out.push(("sound-cut", format!("{} starts at {:.2} s, but the film ends at {:.2} s, so it is never heard", p.name, p.from, ears.seconds), Some((ears.seconds, ears.seconds))));
        } else if let Some(c) = p.cut {
            let how = if p.sort == Sort::Effect { format!("Start it {:.1} s earlier, or make the film that much longer", (p.from + match p.name.as_str() { "ding" => 1.4, "swell" => 1.2, "hit" => 0.9, "whoosh" => 0.6, _ => 0.25 } - ears.seconds).max(0.1)) } else { "Give it fade-out=\"1s\"".into() };
            out.push(("sound-cut", format!("{} is still at {c:.0} dB when the film ends, so it is cut off. {how}", p.name), Some((p.from, ears.seconds))));
        }
    }
    if ears.film {
        let faint = if steady { ears.loud < -24.0 } else { ears.peak.0 < -30.0 };
        if faint {
            out.push(("quiet-film", format!("the whole film is very quiet: {} LUFS, where other videos play at about -14. Render already raises it as far as it can. Give the main sound more volume", show(ears.loud)), None));
        }
        return out;
    }
    if ears.flat > 0.001 {
        out.push(("sound-clip", format!("the sound is clipped: {:.1}% of its samples sit flat at the top, which crackles", ears.flat * 100.0), None));
    } else if ears.peak.0 > 0.5 {
        out.push(("sound-clip", format!("its true peak is {:.1} dBTP, over the top (0). Many players will clip it at {:.2} s", ears.peak.0, ears.peak.1), None));
    }
    if ears.loud < -70.0 || !ears.loud.is_finite() {
        out.push(("quiet-film", "the sound track is there, but it is silent".into(), None));
    } else if ears.loud < -24.0 && ears.picture {
        out.push(("quiet-film", format!("very quiet: {} LUFS, where other videos play at about -14", show(ears.loud)), None));
    } else if ears.loud > -8.0 {
        out.push(("loud-film", format!("very loud: {} LUFS. Platforms turn it down to about -14, and only the squashing stays", show(ears.loud)), None));
    }
    if ears.sides.abs() > 20.0 {
        out.push(("one-side", format!("only the {} side has sound", if ears.sides > 0.0 { "left" } else { "right" }), None));
    }
    if let Some(e) = ears.ending.filter(|_| ears.picture) {
        out.push(("sound-cut", format!("the sound stops dead at the end, still at {e:.0} LUFS. If it is not meant to loop, let it fade out"), Some((ears.seconds, ears.seconds))));
    }
    out
}

pub fn problems(film: &Film) -> (Vec<Problem>, String) {
    if film.cues.is_empty() {
        return (vec![], String::new());
    }
    let place = |t: Option<(f64, f64)>| film.scenes.iter().rfind(|s| s.start <= t.map_or(0.0, |t| t.0) + 1e-6).map_or("film".to_string(), |s| s.id.clone());
    match self::film(film, "", false) {
        Err(m) => (vec![Problem { error: false, code: "sound", text: format!("the sound could not be checked: {m}"), place: "film".into(), time: None }], String::new()),
        Ok(e) => {
            let line = format!("Sound: {} LUFS, peak {} dBTP, {} sounds. When each one sounds, and what is on screen then: postyframes hear", show(e.loud), show(e.peak.0), e.parts.len());
            (mistakes(&e).into_iter().map(|(code, text, time)| Problem { error: false, code, text, place: place(time), time }).collect(), line)
        }
    }
}

fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace(['{', '}'], "|")
}

struct Labels(Vec<Vec<(f64, f64)>>);

impl Labels {
    fn put(&mut self, x: f64, wide: f64) -> Option<usize> {
        let row = self.0.iter().position(|r| r.iter().all(|s| x > s.1 + 6.0 || x + wide < s.0 - 6.0))?;
        self.0[row].push((x, x + wide));
        Some(row)
    }
}

pub fn picture(ears: &Ears) -> Result<image::RgbImage, String> {
    const WIDE: f64 = 1500.0;
    const LEFT: f64 = 64.0;
    const HIGH: f64 = 336.0;
    let rows = ((ears.seconds / 12.0).ceil() as usize).clamp(1, 4);
    let span = ears.seconds / rows as f64;
    let room = WIDE - LEFT - 16.0;
    let mut svg = String::new();
    let write = |x: f64, y: f64, size: f64, color: &str, s: &str| format!("<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" fill=\"{color}\">{}</text>", safe(s));
    let rect = |x: f64, y: f64, w: f64, h: f64, color: &str, more: &str| format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{h:.1}\" fill=\"{color}\" {more}/>", w.max(0.5));
    svg += &write(LEFT, 30.0, 22.0, "#14171c", &format!("{}   {:.1} s   {} LUFS   true peak {} dBTP", ears.name, ears.seconds, show(ears.loud), show(ears.peak.0)));
    let mut x = LEFT;
    let keys: &[(&str, &str)] = if ears.film { &[("#8b95a3", "all sound"), ("#2f6fed", "voice level"), ("#2a9d6f", "music level"), ("#d9700a", "effect"), ("#8a3ffc", "scene change"), ("#4b5563", "starts on screen"), ("#d92d20", "voice hard to hear")] } else { &[("#8b95a3", "all sound"), ("#2f6fed", "level and words"), ("#d9700a", "something starts to sound"), ("#8a3ffc", "the picture changes")] };
    for (color, name) in keys {
        svg += &rect(x, 45.0, 14.0, 14.0, color, "");
        svg += &write(x + 20.0, 58.0, 16.0, "#14171c", name);
        x += 44.0 + name.len() as f64 * 8.6;
    }
    let all = weighted(&ears.data, false);
    let lane = |sort: Sort| if ears.film { lay(&ears.parts, all.len(), |k| ears.parts[k].sort == sort) } else { vec![] };
    let (voice, music) = (if ears.film { lane(Sort::Voice) } else { all.clone() }, lane(Sort::Music));
    let loud = ears.data.iter().flatten().fold(0.05f32, |a, b| a.max(b.abs())) as f64;
    for row in 0..rows {
        let (from, to) = (row as f64 * span, (row + 1) as f64 * span);
        let top = 80.0 + row as f64 * HIGH;
        let at = |t: f64| LEFT + (t - from) / span * room;
        let here = |t: f64| t >= from - 1e-9 && (t < to || row + 1 == rows && t <= to + 1e-9);
        let (wave, half) = (top + 104.0, 46.0);
        let (floor, tall) = (top + 238.0, 76.0);
        for s in &ears.silent {
            let (a, b) = (s.0.max(from), s.1.min(to));
            if b > a {
                svg += &rect(at(a), wave - half, at(b) - at(a), half * 2.0, "#eef0f3", "");
                if at(b) - at(a) > 60.0 {
                    svg += &write((at(a) + at(b)) / 2.0 - 18.0, wave + 26.0, 14.0, "#8b95a3", "silent");
                }
            }
        }
        for h in ears.hard.iter().filter(|h| h.to > from && h.at < to) {
            svg += &rect(at(h.at.max(from)), floor - tall, at(h.to.min(to)) - at(h.at.max(from)), tall, "#d92d20", "fill-opacity=\"0.28\"");
        }
        let columns = room as usize;
        let mut path = String::new();
        for c in 0..columns {
            let slice = |k: usize| ((from + span * k as f64 / room) * RATE) as usize;
            let (a, b) = (slice(c).min(ears.data.len()), slice(c + 1).min(ears.data.len()));
            let v = ears.data[a..b].iter().flatten().fold(0f32, |m, s| m.max(s.abs())) as f64 / loud * half;
            path += &format!("M{:.1} {:.1}V{:.1}", LEFT + c as f64 + 0.5, wave - v - 0.4, wave + v + 0.4);
        }
        svg += &format!("<path d=\"{path}\" stroke=\"#8b95a3\" stroke-width=\"1\" fill=\"none\"/>");
        svg += &write(6.0, wave + 5.0, 14.0, "#4b5563", "sound");
        for (d, label) in [(-10.0, "-10"), (-30.0, "-30"), (-50.0, "-50")] {
            let y = floor - (60.0 + d) / 60.0 * tall;
            svg += &rect(LEFT, y, room, 1.0, "#e2e5ea", "");
            svg += &write(26.0, y + 5.0, 13.0, "#8b95a3", label);
        }
        for (energy, color, fill) in [(&music, "#2a9d6f", true), (&voice, "#2f6fed", false)] {
            if energy.iter().all(|e| *e <= 0.0) {
                continue;
            }
            let steps = 480.min((span * 50.0) as usize).max(8);
            let mut line = String::new();
            for k in 0..=steps {
                let t = from + span * k as f64 / steps as f64;
                let i = (t * 100.0) as usize;
                let v = lufs(mean(&energy[i.saturating_sub(4).min(energy.len())..(i + 5).min(energy.len())])).max(-60.0).min(0.0);
                line += &format!("{}{:.1} {:.1}", if k == 0 { "M" } else { "L" }, at(t), floor - (60.0 + v) / 60.0 * tall);
            }
            if fill {
                svg += &format!("<path d=\"{line}L{:.1} {floor:.1}L{LEFT:.1} {floor:.1}Z\" fill=\"{color}\" fill-opacity=\"0.3\"/>", LEFT + room);
            }
            svg += &format!("<path d=\"{line}\" stroke=\"{color}\" stroke-width=\"2\" fill=\"none\"/>");
        }
        let every = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0].into_iter().find(|s| s / span * room > 70.0).unwrap_or(600.0);
        svg += &rect(LEFT, floor, room, 1.5, "#14171c", "");
        let mut t = (from / every).ceil() * every;
        while t <= to + 1e-6 {
            svg += &rect(at(t).min(LEFT + room - 1.5), floor, 1.5, 7.0, "#14171c", "");
            svg += &write(at(t).min(LEFT + room - 26.0) - 6.0, floor + 22.0, 15.0, "#14171c", &format!("{}s", (t * 10.0).round() / 10.0));
            t += every;
        }
        let mut names = Labels(vec![vec![]; 2]);
        for p in ears.parts.iter().filter(|p| matches!(p.sort, Sort::Effect | Sort::File | Sort::Onset) && here(p.onset)) {
            let x = at(instant(p).min(to));
            svg += &rect(x - 1.0, top + 44.0, 2.0, 106.0, "#d9700a", "");
            if p.sort != Sort::Onset {
                let label = short(&p.name);
                let wide = label.chars().count() as f64 * 8.4;
                if let Some(r) = names.put(x.min(LEFT + room - wide), wide) {
                    svg += &write(x.min(LEFT + room - wide), top + 40.0 - r as f64 * 17.0, 15.0, "#b45309", &label);
                }
            }
        }
        for (t, id) in ears.scenes.iter().filter(|s| here(s.0)) {
            svg += &rect(at(*t) - 1.0, top + 2.0, 2.0, floor - top - 2.0, "#8a3ffc", "fill-opacity=\"0.7\"");
            svg += &write(at(*t) + 5.0, top + 14.0, 14.0, "#8a3ffc", &short(id));
        }
        let mut said = Labels(vec![vec![]; 1]);
        for w in ears.words.iter().filter(|w| here(w.1)) {
            let wide = w.0.chars().count() as f64 * 7.6;
            if said.put(at(w.1), wide).is_some() {
                svg += &write(at(w.1), floor + 41.0, 14.0, "#2f6fed", &w.0);
            }
        }
        let mut marks = Labels(vec![vec![]; 2]);
        for e in ears.events.iter().filter(|e| here(e.from) && e.weight < 0.05 && e.from > 0.02 && !e.who.starts_with("scene ")) {
            let (x, color) = (at(e.from), if ears.film { "#4b5563" } else { "#8a3ffc" });
            svg += &format!("<path d=\"M{x:.1} {:.1}l-5 9h10z\" fill=\"{color}\"/>", floor + 47.0);
            let who = e.who.split(" › ").last().unwrap_or("").to_string();
            let label: String = if ears.film { who.chars().take(22).collect() } else { e.what.clone() };
            let wide = label.chars().count() as f64 * 7.0;
            if let Some(r) = marks.put((x - 4.0).min(LEFT + room - wide), wide) {
                svg += &write((x - 4.0).min(LEFT + room - wide), floor + 70.0 + r as f64 * 15.0, 13.0, color, &label);
            }
        }
    }
    let high = ((80.0 + rows as f64 * HIGH) / 2.0).ceil() * 2.0;
    let src = format!("<film width=\"{WIDE}\" height=\"{high}\" fps=\"30\"><style>film {{ background: #ffffff; color: #14171c; font-family: \"Inter\" }}</style><scene duration=\"1s\" style=\"padding: 0px\"><svg viewBox=\"0 0 {WIDE} {high}\" style=\"position: absolute; left: 0px; top: 0px; width: {WIDE}px; height: {high}px\">{svg}</svg></scene></film>");
    let (made, wrong) = film::read(&src, Path::new("hear.html"))?;
    if let Some(p) = wrong.iter().find(|p| p.error) {
        return Err(format!("the picture of the sound could not be made: {}", p.text));
    }
    let px = crate::draw::Canvas::new(&made).average(&made, 0.5, 1, 0.0);
    let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    image::RgbImage::from_raw(made.w as u32, made.h as u32, rgb).ok_or("the picture could not be made".into())
}
