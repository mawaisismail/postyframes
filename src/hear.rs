use crate::{
    film::{self, Film, Problem},
    sound::{self, Cue, Deck, Flat, RATE, Reel, Source},
    tell::{self, Event},
};
use std::{f64::consts::PI, io::Read, path::Path, process::{Command, Stdio}};

const BLOCK: usize = 480;
use crate::sound::{CEILING, LOSS, raise, spares};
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Volume,
    Dip,
    Nothing,
}

#[derive(Clone, Debug)]
pub struct Advice {
    pub way: Way,
    pub line: String,
    pub volume: f64,
    pub dip: f64,
    pub how: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Nothing,
    Certain,
    All,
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
    pub behind: bool,
    pub needs: Option<f64>,
    pub lead: bool,
    pub advice: Option<Advice>,
    pub made: Option<crate::matter::Recipe>,
    pub late: Option<(String, String)>,
    pub written: sound::Written,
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
    pub last: (String, f64),
    pub ending: Option<f64>,
    pub seam: Option<(sound::Seam, f64)>,
    pub picture: bool,
    pub mono: bool,
    pub held: Option<Held>,
    pub dips: Vec<sound::Dip>,
    pub falls: Vec<(f64, f64, f64)>,
    pub offer: Option<String>,
    pub voiced: Option<String>,
    energy: Vec<f32>,
    wave: Vec<f32>,
}

pub struct Held {
    pub at: f64,
    pub full: (f64, f64),
    pub lost: f64,
    pub name: String,
    pub cure: String,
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

struct Crest {
    step: usize,
    now: f32,
    count: usize,
    out: Vec<f32>,
}

impl Crest {
    fn new(step: usize) -> Crest {
        Crest { step, now: 0.0, count: 0, out: vec![] }
    }

    fn feed(&mut self, data: &[Pair]) {
        for s in data {
            self.now = self.now.max(s[0].abs()).max(s[1].abs());
            self.count += 1;
            if self.count == self.step {
                self.out.push(self.now);
                (self.now, self.count) = (0.0, 0);
            }
        }
    }

    fn done(mut self) -> Vec<f32> {
        if self.count > 0 {
            self.out.push(self.now);
        }
        self.out
    }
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

struct Peak {
    held: Vec<Pair>,
    from: usize,
    next: usize,
    plain: f32,
    best: Vec<(f32, f32, usize)>,
}

const BEFORE: usize = 11;
const AFTER: usize = 12;

impl Peak {
    fn new() -> Peak {
        Peak { held: vec![], from: 0, next: 0, plain: 0.0, best: vec![] }
    }

    fn feed(&mut self, data: &[Pair], last: bool) {
        self.held.extend(data);
        self.plain = data.iter().flatten().fold(self.plain, |a, b| a.max(b.abs()));
        let end = self.from + self.held.len();
        let to = if last { end } else { end.saturating_sub(AFTER) };
        for i in self.next..to {
            for side in 0..2 {
                let k = i - self.from;
                let near = self.held[k][side].abs().max(self.held.get(k + 1).map_or(0.0, |s| s[side].abs()));
                if near < self.plain * 0.6 {
                    continue;
                }
                let v = tall(&self.held, k, side, 0.0);
                if self.best.iter().any(|b| b.0 >= near && b.1 >= v) {
                    continue;
                }
                self.best.retain(|b| b.0 > near || b.1 >= v);
                self.best.push((near, v, i));
            }
        }
        self.next = self.next.max(to);
        let keep = self.next.saturating_sub(BEFORE).max(self.from);
        self.held.drain(..keep - self.from);
        self.from = keep;
    }

    fn done(mut self) -> (f64, f64) {
        self.feed(&[], true);
        let live = self.best.iter().filter(|b| b.0 >= self.plain * 0.6);
        let best = live.fold((self.plain, usize::MAX), |a, b| if b.1 > a.0 || b.1 == a.0 && b.2 < a.1 { (b.1, b.2) } else { a });
        (db(best.0 as f64), if best.1 == usize::MAX { 0.0 } else { best.1 as f64 / RATE })
    }
}

struct Press {
    ends: (f64, f64),
    gain: f32,
    long: usize,
    held: Vec<Pair>,
    from: usize,
    need: Vec<f32>,
    next: usize,
    now: (f32, f32),
}

const AHEAD: usize = 4800;
const FALL: f64 = 6.0;

fn turned(turn: &mut dyn Iterator<Item = &mut f32>, (mut held, mut slope): (f32, f32), time: f64) -> (f32, f32) {
    for t in turn {
        held = (held + slope).min(1.0);
        if *t <= held {
            held = *t;
            slope = (1.0 - held) / (time * RATE) as f32;
        }
        *t = held;
    }
    (held, slope)
}

impl Press {
    fn new(gain: f64, long: usize, ends: (f64, f64)) -> Press {
        Press { ends, gain: 10f64.powf(gain / 20.0) as f32, long, held: vec![], from: 0, need: vec![], next: 0, now: (1.0, 0.0) }
    }

    fn feed(&mut self, data: &[Pair], last: bool, give: &mut dyn FnMut(&[Pair], &[f32])) {
        let g = self.gain;
        self.held.extend(data);
        let end = self.from + self.held.len();
        let ready = if last { end } else { end.saturating_sub(AFTER) };
        for i in self.next + self.need.len()..ready {
            let high = |side: usize| tall(&self.held, i - self.from, side, 0.6 / g);
            self.need.push((CEILING as f32 / (high(0).max(high(1)) * g).max(1e-9)).min(1.0));
        }
        let to = if last { end } else { ready.saturating_sub(AHEAD) / BLOCK * BLOCK };
        if to <= self.next {
            return;
        }
        let count = to - self.next;
        let mut turn = self.need.clone();
        turned(&mut turn.iter_mut().rev(), (1.0, 0.0), 0.002);
        turn.truncate(count);
        self.now = turned(&mut turn.iter_mut(), self.now, 0.06);
        let long = self.long as f64 / RATE;
        let out: Vec<Pair> = self.held[self.next - self.from..to - self.from].iter().zip(&turn).enumerate().map(|(i, (s, t))| {
            let at = (self.next + i) as f64 / RATE;
            let k = g * t * (at / self.ends.0).min(((long - at) / self.ends.1).min(1.0)) as f32;
            [s[0] * k, s[1] * k]
        }).collect();
        give(&out, &self.need[..count]);
        self.need.drain(..count);
        self.next = to;
        let keep = to.saturating_sub(BEFORE).max(self.from);
        self.held.drain(..keep - self.from);
        self.from = keep;
    }
}

const TONE: usize = 4096;

fn stretch(at: usize, long: usize) -> usize {
    at.saturating_sub(TONE / 8).min(long.saturating_sub(TONE))
}

fn copied(to: &mut Vec<Pair>, from: usize, at: usize, data: &[Pair]) {
    for (i, s) in data.iter().enumerate().skip((from + to.len()).saturating_sub(at)).take(TONE - to.len()) {
        if at + i >= from {
            to.push(*s);
        }
    }
}

const FAINT: f64 = 0.12;
const LOST: &str = ", LOST ON A PHONE: it lies under 110 Hz with next to nothing above, and a phone plays little under 200 Hz";
const BODY: &str = "wooden box on wood table, close";

fn tone(data: &[Pair]) -> String {
    const N: usize = TONE;
    let mut re: Vec<f64> = (0..N).map(|i| data.get(i).map_or(0.0, |s| (s[0] + s[1]) as f64 / 2.0) * (0.5 - 0.5 * (2.0 * PI * i as f64 / N as f64).cos())).collect();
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
    let above: f64 = power.iter().skip((180.0 / hz) as usize).sum();
    let lost = if (most as f64 * hz) < 110.0 && above < all * FAINT { LOST } else { "" };
    if near > all * 0.35 { format!("tone {:.0} Hz{lost}", most as f64 * hz) } else { format!("spread around {middle:.0} Hz{lost}") }
}

struct Mixed {
    energy: Vec<f32>,
    need: Vec<f32>,
    peak: (f64, f64),
    wave: Vec<f32>,
}

fn pressed(deck: &mut Deck, gain: f64, seconds: f64) -> Result<Mixed, String> {
    let n = (seconds * RATE).round() as usize;
    let (mut press, mut weigh, mut peak, mut wave, mut need) = (Press::new(gain, n, deck.ends), crate::sound::Weigher::new(false), Peak::new(), Wave::new(seconds), vec![]);
    let mut give = |data: &[Pair], low: &[f32]| {
        weigh.feed(data);
        peak.feed(data, false);
        wave.feed(data);
        need.extend(low.chunks(BLOCK).map(|c| c.iter().copied().fold(1f32, f32::min)));
    };
    deck.mixed(&mut |data| {
        press.feed(data, false, &mut give);
        Ok(())
    })?;
    press.feed(&[], true, &mut give);
    Ok(Mixed { energy: weigh.done(), need, peak: peak.done(), wave: wave.high })
}

fn finished(deck: &mut Deck, seconds: f64, spares: bool) -> Result<(Mixed, f64, Option<Held>), String> {
    let (mut plain, mut high) = (crate::sound::Weigher::new(false), Peak::new());
    deck.mixed(&mut |data| {
        plain.feed(data);
        if spares {
            high.feed(data, false);
        }
        Ok(())
    })?;
    let first = loudness(&plain.done());
    let mut gain = if first.is_finite() { (TARGET - first).clamp(-30.0, 24.0) } else { 0.0 };
    let mut made = pressed(deck, gain, seconds)?;
    let miss = TARGET - loudness(&made.energy);
    if miss.is_finite() && miss.abs() >= 0.3 {
        gain += miss.clamp(-4.0, 4.0);
        made = pressed(deck, gain, seconds)?;
    }
    let (high, at) = high.done();
    let loss = |gain: f64| high + gain - db(CEILING);
    if !spares || loss(gain) <= LOSS {
        return Ok((made, gain, None));
    }
    let full = (gain, loudness(&made.energy));
    gain -= loss(gain) - LOSS;
    made = pressed(deck, gain, seconds)?;
    for _ in 0..7 {
        let Some(more) = raise(gain, full.0, loudness(&made.energy)) else { break };
        gain = more;
        made = pressed(deck, gain, seconds)?;
    }
    Ok((made, gain, Some(Held { at, full: (loss(full.0), full.1), lost: loss(gain), name: String::new(), cure: String::new() })))
}

fn softer(film: &Film, p: &Part, lost: f64) -> Result<Option<f64>, String> {
    let mut down = lost - LOSS + 0.5;
    for _ in 0..5 {
        let k = 10f64.powf(-down / 20.0);
        let mut cues = film.cues.clone();
        cues.iter_mut().filter(|c| (&c.from.before, &c.from.text) == (&p.written.before, &p.written.text)).for_each(|c| c.volume *= k);
        let (made, _, held) = finished(&mut Deck::new(&cues, film.dur, 6_000_000), film.dur, true)?;
        if loudness(&made.energy) < crate::sound::FLOOR - 0.3 {
            return Ok(None);
        }
        let left = held.map_or(0.0, |h| h.lost);
        if left <= LOSS + 0.2 {
            return Ok(Some(down));
        }
        down += left - LOSS + 0.5;
        if down > 30.0 {
            break;
        }
    }
    Ok(None)
}

fn blamed(film: &Film, parts: &[Part], held: &mut Held) -> Result<(), String> {
    let near = |p: &&Part| p.from <= held.at + 0.02 && held.at <= p.to + 0.02 && !p.energy.is_empty();
    let Some(p) = parts.iter().filter(near).max_by(|a, b| a.peak.total_cmp(&b.peak)) else { return Ok(()) };
    held.name = p.name.clone();
    if held.lost > LOSS + 0.2 {
        held.cure = match softer(film, p, held.lost)? {
            Some(down) => format!(" Make it {down:.0} dB softer: {}", p.turned(p.volume * 10f64.powf(-down / 20.0))),
            None => " Softer alone does not cure it, the film is too quiet around it. Put a sound that lasts under it: <sound make=\"soft breeze\"/>".into(),
        };
    }
    Ok(())
}

fn why(ears: &Ears) -> Option<String> {
    let h = ears.held.as_ref()?;
    let name = if h.name.is_empty() { "the strongest hit" } else { &h.name };
    let still = if h.lost > LOSS + 0.2 { format!(". Here it still loses {:.0} dB.{}", h.lost, h.cure) } else { ". To raise it all the same: <film loud>".into() };
    Some(format!("Kept at {} LUFS: {name} at {:.1} s would lose {:.0} dB at {:.0}{still}", show(ears.loud), h.at, h.full.0, h.full.1))
}

pub fn kept(film: &Film) -> Option<String> {
    spares(&film.cues, film.loud).then(|| self::film(film, "", Ask::Nothing).ok().and_then(|e| why(&e)))?
}

fn rows(seconds: f64) -> usize {
    ((seconds / 12.0).ceil() as usize).clamp(1, 4)
}

struct Wave {
    edges: Vec<usize>,
    column: usize,
    at: usize,
    high: Vec<f32>,
}

impl Wave {
    fn new(seconds: f64) -> Wave {
        let span = seconds / rows(seconds) as f64;
        let edges = (0..rows(seconds)).flat_map(|row| (0..=ROOM as usize).map(move |k| ((row as f64 * span + span * k as f64 / ROOM) * RATE) as usize)).collect::<Vec<_>>();
        Wave { high: vec![0.0; edges.len()], edges, column: 0, at: 0 }
    }

    fn feed(&mut self, data: &[Pair]) {
        let (mut i, end) = (0, self.at + data.len());
        while i < data.len() && self.column + 1 < self.edges.len() {
            let (a, b) = (self.edges[self.column], self.edges[self.column + 1]);
            let (a, b) = (a.max(self.at + i), b.min(end));
            if a < b {
                self.high[self.column] = data[a - self.at..b - self.at].iter().flatten().fold(self.high[self.column], |m, s| m.max(s.abs()));
                i = b - self.at;
            }
            if self.edges[self.column + 1] > end {
                break;
            }
            self.column += 1;
        }
        self.at = end;
    }
}

const WIDE: f64 = 1500.0;
const SIDE: f64 = 64.0;
const ROOM: f64 = WIDE - SIDE - 16.0;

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

struct Meter {
    first: usize,
    pad: usize,
    count: usize,
    weigh: crate::sound::Weigher,
    fine: Crest,
    tail: Vec<Pair>,
}

impl Meter {
    fn new(first: usize) -> Meter {
        let pad = first % BLOCK;
        let mut m = Meter { first, pad, count: 0, weigh: crate::sound::Weigher::new(false), fine: Crest::new(96), tail: vec![] };
        m.take(&vec![[0f32; 2]; pad]);
        m
    }

    fn take(&mut self, data: &[Pair]) {
        self.weigh.feed(data);
        self.fine.feed(data);
        self.count += data.len();
        self.tail.extend(&data[data.len().saturating_sub(2400)..]);
        self.tail.drain(..self.tail.len().saturating_sub(2400));
    }
}

fn part(cue: &Cue, name: String, m: Meter, more: usize, flat: f64, seconds: f64) -> (Part, usize, usize) {
    let (energy, fine) = (m.weigh.done(), m.fine.done());
    let sort = match (&cue.source, cue.speech) {
        (_, true) => Sort::Voice,
        (Source::Effect(_), _) => Sort::Effect,
        (Source::Made(r), _) if !crate::matter::bed(r.act) => Sort::Effect,
        _ if cue.repeat || cue.end.min(seconds) - cue.start >= (seconds * 0.5).min(5.0) => Sort::Music,
        _ => Sort::File,
    };
    let high = fine.iter().copied().fold(0f32, f32::max);
    let start = (m.first - m.pad) as f64 / RATE;
    let onset = fine.iter().position(|v| *v > high * 0.1).unwrap_or(0) as f64 * 0.002 + start;
    let top = fine.iter().position(|v| *v >= high).unwrap_or(0) as f64 * 0.002 + start;
    let last = fine.iter().rposition(|v| *v > high * 0.02).map_or(start, |i| (i + 1) as f64 * 0.002 + start);
    let most = energy.iter().copied().fold(0.0, f32::max);
    let live: Vec<f32> = energy.iter().copied().filter(|e| *e > most * 0.003).collect();
    let end = (m.first + m.count - m.pad) as f64 / RATE;
    let tail = m.tail.iter().flatten().fold(0f32, |a, b| a.max(b.abs())) as f64;
    let cut = (end >= seconds - 0.02 && more > 2400 && m.count > 0 && cue.fade.1 <= 0.0 && db(tail) > -35.0 && tail > high as f64 * 0.1).then(|| db(tail));
    let from = stretch(((top - start) * RATE) as usize, m.count);
    let part = Part { sort, name, from: cue.start, to: if sort == Sort::Effect { last } else { end }, onset: onset.max(cue.start), top, peak: db(high as f64), level: lufs(mean(&live)), over: None, cut, flat, volume: cue.volume, tone: String::new(), under: false, behind: false, needs: None, lead: true, advice: None, made: if let Source::Made(r) = &cue.source { Some((**r).clone()) } else { None }, late: None, written: cue.from.clone(), first: m.first / BLOCK, energy };
    (part, from, m.pad)
}

fn measured(film: &Film, cues: &[Cue], deck: &mut Deck, gain: f64) -> Result<Vec<Part>, String> {
    let scale = 10f64.powf(gain / 20.0) as f32;
    let mut meters: Vec<Meter> = (0..cues.len()).map(|c| Meter::new(deck.first(c).max(0) as usize)).collect();
    let scaled = |data: &[Pair]| data.iter().map(|s| s.map(|v| v * scale)).collect::<Vec<Pair>>();
    deck.play(&|_, _, _| true, &mut |_, _, all| {
        all.iter().for_each(|p| meters[p.cue].take(&scaled(&p.data)));
        Ok(())
    })?;
    let mut tones: Vec<(usize, usize, Vec<Pair>)> = vec![];
    let mut parts = vec![];
    for (c, m) in meters.into_iter().enumerate() {
        let (len, flat) = deck.known[c].unwrap_or((0, 0.0));
        let more = if !cues[c].cuts.is_empty() || cues[c].pace.is_some() { 0 } else if cues[c].repeat { usize::MAX } else { len.saturating_sub(deck.long(c).max(0) as usize) };
        let (first, count) = (m.first - m.pad, m.count);
        let (p, from, pad) = part(&cues[c], called(&cues[c], &film.said), m, more, flat, film.dur);
        parts.push(p);
        tones.push((first + from, (first + count).min(first + from + TONE), vec![[0f32; 2]; pad.saturating_sub(from)]));
    }
    let spans: Vec<(usize, usize)> = tones.iter().map(|t| (t.0, t.1)).collect();
    deck.play(&|c, from, to| spans[c].0 < to && spans[c].1 > from, &mut |_, _, all| {
        for p in all {
            let (from, _, held) = &mut tones[p.cue];
            copied(held, *from, p.at, &scaled(&p.data));
        }
        Ok(())
    })?;
    parts.iter_mut().zip(&tones).for_each(|(p, t)| p.tone = tone(&t.2));
    Ok(parts)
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
        Source::Effect(e) => e.split(' ').next().unwrap_or(e).to_string(),
        Source::Made(r) => r.name(),
        Source::File(p, _) => p.file_name().map_or("sound".into(), |n| n.to_string_lossy().to_string()),
    }
}

fn late(p: &Part, film: &Film) -> Option<(String, String)> {
    use crate::matter::Act;
    let r = p.made.as_ref().filter(|r| matches!(r.act, Act::Hit | Act::Break | Act::Click))?;
    let all = film.falls.iter().flat_map(|(k, told)| told.events.iter().filter(|e| matches!(e.what, "lands" | "meets")).map(move |e| (film.scenes[*k].start + e.at, e)));
    let (t, e) = all.min_by(|a, b| (a.0 - p.onset).abs().total_cmp(&(b.0 - p.onset).abs()))?;
    let far = p.onset - t;
    (r.speed.is_none() && (0.05..0.4).contains(&far.abs())).then(|| (format!("is heard {:.2} s {} {} {} at {t:.2} s", far.abs(), if far > 0.0 { "after" } else { "before" }, e.id, e.what), format!("{} {}{}", e.id, e.what, e.other.as_ref().map_or(String::new(), |o| format!(" {o}")))))
}

struct Core {
    seam: Option<(sound::Seam, f64)>,
    mixed: Mixed,
    held: Option<Held>,
    parts: Vec<Part>,
    dips: Vec<sound::Dip>,
    falls: Vec<(f64, f64, f64)>,
    pressed: Vec<(f64, f64, usize)>,
}

fn weighed(film: &Film, cues: &[Cue]) -> Result<Core, String> {
    let seconds = film.dur;
    let mut deck = Deck::new(cues, seconds, 6_000_000);
    let seam = (film.back > 0.0).then(|| sound::seam(cues, seconds)).flatten();
    if let Some(s) = &seam {
        deck.ends = (s.ramp().max(1e-9), s.ramp().max(1e-9));
    }
    let (mixed, gain, held) = finished(&mut deck, seconds, spares(cues, film.loud))?;
    let mut parts = measured(film, cues, &mut deck, gain)?;
    if film.back > 0.0 {
        parts.iter_mut().filter(|p| matches!(p.sort, Sort::Music | Sort::File)).for_each(|p| p.cut = None);
    }
    let seam = seam.map(|s| (s, gain));
    let dips = deck.dips()?;
    dips.iter().flat_map(|d| &d.asks).for_each(|(n, need)| parts[*n].needs = Some(*need));
    let falls = if dips.is_empty() { vec![] } else { fallen(&parts, &deck, &dips) };
    drop(deck);
    let blocks = mixed.energy.len();
    for i in 0..parts.len() {
        let p = &parts[i];
        if parts.len() < 2 || p.sort == Sort::Music || p.energy.is_empty() {
            continue;
        }
        let rest = lay(&parts, blocks, |k| k != i && !own(&parts[k], p));
        let talk = lay(&parts, blocks, |k| k != i && parts[k].sort == Sort::Voice);
        let song = lay(&parts, blocks, |k| k != i && lasts(&parts[k]));
        let most = p.energy.iter().copied().fold(0.0, f32::max);
        let (mut a, mut b, mut v, mut m) = (0.0, 0.0, 0.0, 0.0);
        for (k, e) in p.energy.iter().enumerate().filter(|x| *x.1 > most * 0.05) {
            a += *e as f64;
            b += rest.get(p.first + k).copied().unwrap_or(0.0) as f64;
            v += talk.get(p.first + k).copied().unwrap_or(0.0) as f64;
            m += song.get(p.first + k).copied().unwrap_or(0.0) as f64;
        }
        parts[i].under = v > b * 0.5;
        parts[i].behind = m > b * 0.5 && !lasts(&parts[i]) && !parts[i].written.over() && !parts[i].written.text.is_empty();
        parts[i].over = Some(10.0 * (a / b.max(a * 1e-6)).log10()).filter(|v| v.is_finite());
    }
    let mut pressed: Vec<(f64, f64, usize)> = vec![];
    for (k, c) in mixed.need.iter().enumerate() {
        let over = -db(*c as f64);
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
    lead(&mut parts);
    Ok(Core { seam, mixed, held, parts, dips, falls, pressed })
}

pub fn film(film: &Film, name: &str, ask: Ask) -> Result<Ears, String> {
    let seconds = film.dur;
    let mut core = weighed(film, &film.cues)?;
    if let Some(h) = &mut core.held {
        blamed(film, &core.parts, h)?;
    }
    let (offer, voiced) = if ask == Ask::Nothing { (None, None) } else { advised(film, &mut core, ask)? };
    let Core { mixed: Mixed { energy, peak, wave, .. }, held, mut parts, dips, falls, pressed, seam } = core;
    parts.iter_mut().for_each(|p| p.late = late(p, film));
    let blocks = energy.len();
    let (voice, hard) = clear(&parts, &film.said, seconds, blocks, &|_| 1.0);
    let scenes = film.scenes.iter().skip(1).map(|s| (s.start, s.id.clone())).collect();
    let events = if ask != Ask::Nothing { tell::events(film) } else { vec![] };
    let mut ears = Ears { seam, name: name.into(), seconds, film: true, parts, words: film.said.clone(), loud: loudness(&energy), peak, top: highest(&energy), silent: quiet(&energy, seconds), voice, hard, pressed, flat: 0.0, sides: 0.0, events, scenes, last: film.scenes.last().map_or((String::new(), 0.0), |s| (s.id.clone(), s.dur)), ending: None, picture: true, mono: false, held, dips, falls, offer, voiced, energy, wave };
    ears.parts.sort_by(|a, b| a.from.total_cmp(&b.from));
    ears.pressed.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(ears)
}

pub fn silent(path: &Path) -> bool {
    probe(path, "a:0", "stream=channels").is_none() && probe(path, "v:0", "stream=width").is_some()
}

fn probe(path: &Path, stream: &str, what: &str) -> Option<String> {
    let o = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-select_streams", stream, "-show_entries", what, "-of", "csv=p=0"]).arg(path).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().trim_end_matches(',').to_string()).filter(|l| !l.is_empty())
}

#[derive(Default)]
struct Sink {
    down: f64,
    low: bool,
    at: Vec<[usize; 3]>,
}

const TILE: usize = 16;

fn differ(a: &[u8], b: &[u8], side: usize, from: [usize; 2], to: [usize; 2]) -> u32 {
    (0..TILE).map(|r| {
        let (p, q) = ((from[0] + r) * side + from[1], (to[0] + r) * side + to[1]);
        a[p..p + TILE].iter().zip(&b[q..q + TILE]).map(|(x, y)| x.abs_diff(*y) as u32).sum::<u32>()
    }).sum()
}

fn sinking(old: &[u8], new: &[u8], side: usize) -> Sink {
    const REACH: isize = 14;
    let last = side - TILE;
    let shifted = |v: usize, d: isize| v.checked_add_signed(-d).filter(|v| *v <= last);
    let (mut downs, mut ups, mut seen): (Vec<[usize; 3]>, usize, usize) = (vec![], 0, 0);
    for y in (0..=last).step_by(TILE / 2) {
        for x in (0..=last).step_by(TILE / 2) {
            let (sum, square) = (0..TILE).flat_map(|r| &new[(y + r) * side + x..(y + r) * side + x + TILE]).fold((0u32, 0u32), |s, v| (s.0 + *v as u32, s.1 + *v as u32 * *v as u32));
            let n = (TILE * TILE) as f64;
            if square as f64 / n - (sum as f64 / n).powi(2) < 36.0 {
                continue;
            }
            seen += 1;
            let still = differ(new, old, side, [y, x], [y, x]);
            if still < 512 {
                continue;
            }
            let mut best = (still, 0);
            for dy in (-REACH..=REACH).filter(|d| *d != 0) {
                for dx in -2..=2 {
                    if let (Some(b), Some(a)) = (shifted(y, dy), shifted(x, dx)) {
                        let far = differ(new, old, side, [y, x], [b, a]) + 13 * dy.unsigned_abs() as u32;
                        if far < best.0 {
                            best = (far, dy);
                        }
                    }
                }
            }
            if best.0 as f64 <= still as f64 * 0.6 {
                match best.1 {
                    2.. => downs.push([y, x, best.1 as usize]),
                    ..=-2 => ups += 1,
                    _ => {}
                }
            }
        }
    }
    let low = downs.iter().any(|d| d[0] + TILE + d[2] > side);
    let all = downs.len();
    let mut runs: Vec<usize> = downs.iter().map(|d| d[2]).collect();
    runs.sort_unstable_by(|a, b| b.cmp(a));
    let mid = if all < 3 { 0 } else { runs[all / 2] };
    downs.retain(|d| all > 2 && d[2].abs_diff(mid) as f64 <= (mid as f64 * 0.35).max(1.0));
    let whole = seen > 112 && (all + ups) * 10 > seen * 6;
    let wild = whole || ups * 10 > seen * 4 || all > 2 && downs.len() * 10 < all * 6;
    Sink { down: if wild { -1.0 } else if downs.len() > 2 && ups <= all { mid as f64 } else { 0.0 }, low, at: downs }
}

fn lands(sinks: &[Sink], kept: &std::collections::VecDeque<Vec<u8>>, side: usize) -> bool {
    let Some(k) = sinks.len().checked_sub(3).filter(|k| *k > 3) else { return false };
    let back: Vec<usize> = (k.saturating_sub(6)..k).filter(|i| sinks[*i].down >= 3.0).collect();
    let Some(l) = back.last().copied().filter(|l| back.len() > 2 && l + 2 >= k) else { return false };
    let most = back.iter().map(|i| sinks[*i].down).fold(0.0, f64::max);
    let last = &sinks[l];
    if last.down < most * 0.6 || last.low || sinks[k].down > last.down * 0.6 || sinks[k + 1..].iter().any(|s| !(0.0..=1.0).contains(&s.down)) {
        return false;
    }
    let frame = |i: usize| &kept[(i + kept.len()).saturating_sub(sinks.len())];
    let (then, before, now) = (frame(l), frame(l.saturating_sub(3)), frame(k + 2));
    let stay = last.at.iter().filter(|[y, x, dy]| {
        let best = (0..=(*dy).max(2)).filter(|s| y + s + TILE <= side).map(|s| (differ(then, now, side, [*y, *x], [y + s, *x]), s)).min().unwrap_or((u32::MAX, 0));
        let came = differ(before, now, side, [y + best.1, *x], [y + best.1, *x]);
        came >= 512 && best.0 as f64 <= came as f64 * 0.6
    }).count();
    stay > 2 && stay * 2 >= last.at.len()
}

fn watched(path: &Path) -> Vec<Event> {
    const SIDE: usize = 64;
    const WIDE: usize = SIDE * 2;
    const FPS: f64 = 30.0;
    let Ok(mut run) = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", sound::MEDIA, "-i"]).arg(path).args(["-an", "-vf", "fps=30,scale=128:128:flags=area,format=gray", "-f", "rawvideo", "-"]).stdout(Stdio::piped()).spawn() else { return vec![] };
    let mut far: Vec<f64> = vec![0.0];
    let mut last: Option<Vec<u8>> = None;
    let mut kept: std::collections::VecDeque<Vec<u8>> = Default::default();
    let (mut sinks, mut landed) = (vec![Sink::default()], vec![]);
    if let Some(mut pipe) = run.stdout.take() {
        let mut full = vec![0u8; WIDE * WIDE];
        while pipe.read_exact(&mut full).is_ok() {
            let now: Vec<u8> = (0..SIDE * SIDE).map(|i| {
                let at = i / SIDE * 2 * WIDE + i % SIDE * 2;
                (([at, at + 1, at + WIDE, at + WIDE + 1].iter().map(|k| full[*k] as u32).sum::<u32>() + 2) / 4) as u8
            }).collect();
            if let Some(old) = kept.back() {
                sinks.push(sinking(old, &full, WIDE));
            }
            kept.push_back(full.clone());
            if kept.len() > 10 {
                kept.pop_front();
            }
            if lands(&sinks, &kept, WIDE) && landed.last().is_none_or(|k| sinks.len() > k + 10) {
                landed.push(sinks.len() - 4);
            }
            if let Some(l) = &last {
                far.push(l.iter().zip(&now).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / (SIDE * SIDE) as f64);
            }
            last = Some(now);
        }
    }
    let _ = run.wait();
    let near = |a: usize, b: usize| { let s = &far[a.min(far.len())..b.min(far.len())]; s.iter().sum::<f64>() / s.len().max(1) as f64 };
    let mut out: Vec<Event> = vec![];
    let mut say = |k: usize, what: &str, weight: f64| {
        let t = k as f64 / FPS;
        if out.last().is_none_or(|e| t - e.from > 0.2 || weight < e.weight) {
            out.push(Event { from: t, rest: t, to: t, who: if what == "lands" { "something in the picture" } else { "the picture" }.into(), what: what.into(), weight });
        }
    };
    for k in 1..far.len() {
        let (before, after) = (near(k.saturating_sub(5), k), near(k + 1, k + 5));
        if far[k] > 6.0 && far[k] > before.max(after) * 4.0 {
            say(k, "cuts", 0.0);
        } else if landed.contains(&k) {
            say(k, "lands", 0.01);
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

fn below(ears: &Ears, music: &Part) -> Option<f64> {
    let (mut talk, mut song) = (0.0, 0.0);
    for v in ears.parts.iter().filter(|p| p.sort == Sort::Voice) {
        let top = v.energy.iter().copied().fold(0.0, f32::max);
        for (k, e) in v.energy.iter().enumerate().filter(|x| *x.1 > top * 0.03) {
            if let Some(m) = (k + v.first).checked_sub(music.first).and_then(|i| music.energy.get(i)) {
                talk += *e as f64;
                song += *m as f64;
            }
        }
    }
    (talk > 0.0 && song > 0.0).then(|| 10.0 * (talk / song).log10())
}

pub fn file(path: &Path, words: Vec<(String, f64, f64)>) -> Result<Ears, String> {
    let sides: usize = probe(path, "a:0", "stream=channels").and_then(|c| c.parse().ok()).ok_or(format!("{} has no sound that can be read", path.display()))?;
    let mono = sides == 1;
    let mut reel = Reel::new(path, mono);
    let (mut weigh, mut crest, mut peak, mut flat, mut power, mut count) = (crate::sound::Weigher::new(mono), Crest::new(BLOCK), Peak::new(), Flat::new(), [0f64; 2], 0);
    reel.play(|data| {
        weigh.feed(data);
        crest.feed(data);
        peak.feed(data, false);
        flat.feed(data);
        data.iter().for_each(|x| (0..2).for_each(|s| power[s] += (x[s] as f64).powi(2)));
        count += data.len();
    })?;
    let (energy, crest) = (weigh.done(), crest.done());
    let seconds = count as f64 / RATE;
    let most = energy.iter().copied().fold(0.0, f32::max);
    let mut found = onsets(&energy);
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(24);
    found.sort_by_key(|f| f.0);
    let mut tones: Vec<(usize, Vec<Pair>)> = found.iter().map(|f| (stretch(f.0 * BLOCK, count), vec![])).collect();
    let (mut wave, mut at) = (Wave::new(seconds), 0);
    reel.play(|data| {
        wave.feed(data);
        tones.iter_mut().for_each(|(from, held)| copied(held, *from, at, data));
        at += data.len();
    })?;
    let parts = found
        .iter()
        .zip(&tones)
        .map(|((k, rise), (_, held))| {
            let at = *k as f64 / 100.0;
            let end = (*k..energy.len()).find(|j| energy[*j] < energy[*k..(*k + 5).min(energy.len())].iter().copied().fold(0.0, f32::max) * 0.01).unwrap_or(energy.len());
            let bit = &crest[(*k).min(crest.len())..(k + 12).min(crest.len())];
            Part { sort: Sort::Onset, name: "sound begins".into(), from: at, to: end as f64 / 100.0, onset: at, top: at, peak: db(bit.iter().copied().fold(0f32, f32::max) as f64), level: lufs(mean(&energy[*k..end.max(k + 1)])), over: Some(*rise), cut: None, flat: 0.0, volume: 1.0, tone: tone(held), under: false, behind: false, needs: None, lead: true, advice: None, made: None, late: None, written: Default::default(), first: *k, energy: vec![] }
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
    let power = |s: usize| power[s] / count.max(1) as f64;
    let picture = probe(path, "v:0", "stream=width").is_some();
    let back = |from: usize, to: usize| lufs(mean(&energy[energy.len().saturating_sub(from)..energy.len().saturating_sub(to)]));
    let (tail, before) = (back(9, 6), back(45, 30));
    let ending = (energy.len() > 60 && tail > lufs(most as f64) - 22.0 && tail > -40.0 && tail > before - 7.0).then_some(tail);
    let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
    Ok(Ears { seam: None, name, seconds, film: false, last: Default::default(), parts, words, loud: loudness(&energy), peak: peak.done(), top: highest(&energy), silent: quiet(&energy, seconds), voice, hard: vec![], pressed: vec![], flat: flat.share(), sides: if mono { 0.0 } else { 10.0 * (power(0).max(1e-12) / power(1).max(1e-12)).log10() }, events: if picture { watched(path) } else { vec![] }, scenes: vec![], ending, picture, mono, held: None, dips: vec![], falls: vec![], offer: None, voiced: None, energy: if mono { energy.iter().map(|e| e * 2.0).collect() } else { energy }, wave: wave.high })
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
    if p.name == "swell" || p.made.as_ref().is_some_and(|r| matches!(r.act, crate::matter::Act::Whoosh | crate::matter::Act::Rise)) { p.top } else { p.onset }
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

impl Part {
    fn turned(&self, volume: f64) -> String {
        let v = (volume / self.volume.max(1e-6) * self.written.gain).clamp(0.01, 4.0);
        self.written.with(&[("volume", &if v < 0.095 { format!("{v:.3}") } else { format!("{v:.2}") })])
    }
}

fn clear(parts: &[Part], said: &[(String, f64, f64)], seconds: f64, blocks: usize, times: &dyn Fn(usize) -> f64) -> (Vec<Spell>, Vec<Spell>) {
    let speaks = parts.iter().any(|p| p.sort == Sort::Voice);
    let (mut voice, mut hard): (Vec<Spell>, Vec<Spell>) = (vec![], vec![]);
    if speaks && parts.iter().any(|p| p.sort != Sort::Voice) {
        let v = lay(parts, blocks, |k| parts[k].sort == Sort::Voice);
        let mut r = vec![0f32; blocks];
        for (i, p) in parts.iter().enumerate().filter(|p| p.1.sort != Sort::Voice) {
            let t = times(i) as f32;
            r[p.first.min(blocks)..].iter_mut().zip(&p.energy).for_each(|(o, e)| *o += e * t);
        }
        for s in 0..seconds.ceil() as usize {
            if let Some(over) = spells(&v, &r, s * 100, s * 100 + 100) {
                voice.push(Spell { at: s as f64, to: (s as f64 + 1.0).min(seconds), over });
            }
        }
        let spans: Vec<(f64, f64)> = if said.is_empty() { (0..(seconds * 4.0) as usize).map(|k| (k as f64 / 4.0, k as f64 / 4.0 + 0.25)).collect() } else { said.iter().map(|w| (w.1, w.2)).collect() };
        for (a, b) in spans {
            if let Some(over) = spells(&v, &r, (a * 100.0) as usize, (b * 100.0).ceil() as usize).filter(|o| *o < HARD) {
                match hard.last_mut() {
                    Some(h) if a - h.to < 0.3 => (h.to, h.over) = (b, h.over.min(over)),
                    _ => hard.push(Spell { at: a, to: b, over }),
                }
            }
        }
    }
    (voice, hard)
}

struct Cut {
    part: usize,
    by: f64,
    under: Option<f64>,
}

impl Cut {
    fn line(&self, p: &Part) -> String {
        match self.under {
            Some(u) => p.written.with(&[("under", &format!("{:.0}", u + self.by))]),
            None => p.turned(p.volume * round(p.written.gain * 10f64.powf(-self.by / 20.0)) / p.written.gain.max(1e-6)),
        }
    }
}

fn cut(film: &Film, core: &Core, cuts: &mut Vec<Cut>, parts: &[Part], done: bool) -> bool {
    let n = core.mixed.energy.len();
    for turn in 0..30 {
        let times = |i: usize| if done { 1.0 } else { cuts.iter().find(|c| same(&core.parts[c.part], &parts[i])).map_or(1.0, |c| 10f64.powf(-c.by / 10.0)) };
        let (voice, hard) = clear(parts, &film.said, film.dur, n, &times);
        let least = if done { EFFORT - 0.5 } else { EFFORT };
        let Some(worst) = voice.iter().chain(&hard).filter(|s| s.over < least).min_by(|a, b| a.over.total_cmp(&b.over)).cloned() else { return turn == 0 };
        let loud = |i: usize| {
            let p = &parts[i];
            let at = |t: f64| ((t * 100.0) as usize).saturating_sub(p.first).min(p.energy.len());
            mean(&p.energy[at(worst.at)..at(worst.to).max(at(worst.at))]) * times(i)
        };
        let all: Vec<(usize, f64)> = (0..parts.len()).filter(|i| parts[*i].sort != Sort::Voice && !parts[*i].energy.is_empty() && !parts[*i].written.text.is_empty()).map(|i| (i, loud(i))).collect();
        let most = all.iter().map(|a| a.1).fold(0.0, f64::max);
        let sum: f64 = all.iter().map(|a| a.1).sum();
        let guilty: Vec<(usize, f64)> = all.into_iter().filter(|a| a.1 >= most * 0.15 && a.1 > 0.0).collect();
        if guilty.is_empty() {
            cuts.clear();
            return false;
        }
        let share = 10.0 * (guilty.len() as f64).log10();
        let needs: Vec<f64> = guilty.iter().map(|g| EFFORT + 0.8 + share - worst.over - 10.0 * (sum / g.1).log10()).collect();
        let none = needs.iter().all(|n| *n < 0.1);
        let mut told: Vec<usize> = vec![];
        for ((i, loud), need) in guilty.into_iter().zip(needs) {
            let need = if none && loud >= most { 1.0 } else { need };
            let first = (0..core.parts.len()).find(|j| same(&core.parts[*j], &core.parts[i])).unwrap_or(i);
            if need < 0.1 || told.contains(&first) {
                continue;
            }
            told.push(first);
            match cuts.iter_mut().find(|c| c.part == first) {
                Some(c) => c.by += need,
                None => cuts.push(Cut { part: first, by: need, under: film.cues[first].under.filter(|_| core.parts[first].sort == Sort::Music && core.parts[first].written.text.contains(" src=")) }),
            }
        }
        cuts.iter_mut().filter(|c| c.under.is_some()).for_each(|c| c.by = c.by.ceil());
        if cuts.iter().any(|c| c.by > 40.0) {
            cuts.clear();
            return false;
        }
        if done {
            return false;
        }
    }
    false
}

const MOST: f64 = 3.0;
const SLACK: f64 = 0.3;

fn bed(p: &Part) -> bool {
    p.made.as_ref().is_some_and(|r| crate::matter::bed(r.act))
}

fn same(a: &Part, b: &Part) -> bool {
    (&a.written.before, &a.written.text) == (&b.written.before, &b.written.text)
}

fn knocks(p: &Part) -> bool {
    p.made.as_ref().is_some_and(|r| matches!(r.act, crate::matter::Act::Hit | crate::matter::Act::Boom))
}

fn carried(p: &Part, parts: &[Part]) -> bool {
    parts.iter().any(|q| knocks(p) && knocks(q) && (p.onset - q.onset).abs() < 0.03 && !q.tone.contains(LOST) && q.peak > p.peak - 8.0)
}

fn own(a: &Part, b: &Part) -> bool {
    if knocks(a) && knocks(b) && (a.onset - b.onset).abs() < 0.03 {
        return true;
    }
    a.made.is_some() && !a.written.before.starts_with("In line") && !a.written.text.is_empty() && same(a, b)
}

fn lead(parts: &mut [Part]) {
    let first: Vec<bool> = (0..parts.len()).map(|i| {
        let p = &parts[i];
        let rank = |p: &Part| if p.made.is_some() && !p.written.before.starts_with("In line") { p.peak } else { -p.over.unwrap_or(40.0) };
        p.written.text.is_empty() || !parts.iter().enumerate().any(|(j, q)| j != i && same(p, q) && (rank(q) > rank(p) || rank(q) == rank(p) && j < i))
    }).collect();
    parts.iter_mut().zip(first).for_each(|(p, l)| p.lead = l);
}

struct Plan {
    lead: usize,
    way: Way,
    by: f64,
    dip: f64,
    done: bool,
}

struct State {
    over: f64,
    top: f64,
    need: Option<f64>,
}

fn state(core: &Core, i: usize) -> State {
    let p = &core.parts[i];
    let high = core.parts.iter().filter(|q| same(p, q) && !q.energy.is_empty()).map(|q| q.peak).fold(p.peak, f64::max);
    let loud = p.level - loudness(&core.mixed.energy) - 11.0;
    let top = high - db(CEILING) - MOST;
    State { over: p.over.unwrap_or(40.0), top: if core.parts.len() > 1 { top.max(loud) } else { top }, need: p.needs }
}

fn least(p: &Part) -> f64 {
    if lasts(p) { -99.0 } else if p.under || bed(p) { -13.5 } else { 4.0 }
}

fn gapped(p: &Part, need: f64, falls: &[(f64, f64, f64)]) -> bool {
    need > sound::DEEPEST + 0.5 || need > FALL + 0.5 && falls.iter().any(|f| p.onset < f.1 && p.to + sound::BACK > f.0)
}

fn round(v: f64) -> f64 {
    let v = v.clamp(0.01, 4.0);
    let k = if v < 0.095 { 1000.0 } else { 100.0 };
    (v * k).round() / k
}

impl Plan {
    fn new(core: &Core, i: usize, dip: bool) -> Plan {
        let (p, s) = (&core.parts[i], state(core, i));
        let room = -s.top;
        let aim = match () {
            _ if p.under && s.over > 3.0 => 0.0,
            _ if p.under && s.over < -14.0 => -11.5,
            _ if bed(p) && s.over < -14.0 => -10.0,
            _ if lasts(p) || p.under || bed(p) || s.over >= 4.0 => s.over,
            _ => 6.0,
        };
        let mut plan = Plan { lead: i, way: Way::Volume, by: (aim - s.over).min(room), dip: 0.0, done: false };
        if dip || !p.under && (p.written.over() && s.over < 4.0 || s.need.is_some_and(|n| gapped(p, n, &core.falls))) || s.over + plan.by < least(p) {
            plan.next(core, room);
        }
        plan
    }

    fn next(&mut self, core: &Core, room: f64) {
        let (p, s) = (&core.parts[self.lead], state(core, self.lead));
        let need = s.need.unwrap_or_else(|| need(&core.parts, self.lead));
        self.by = (need - FALL).min(room);
        let can = !bed(p) && !p.under && !lasts(p) && p.to - p.onset < 2.0 && (p.behind || p.written.over()) && need - self.by <= sound::DEEPEST;
        self.way = if self.way == Way::Volume && can { Way::Dip } else { Way::Nothing };
    }

    fn line(&self, p: &Part) -> String {
        let v = p.turned(p.volume * self.volume(p) / p.written.gain.max(1e-6));
        if self.way == Way::Dip && !p.written.over() { sound::Written { before: String::new(), text: v, gain: 1.0 }.ahead() } else { v }
    }

    fn volume(&self, p: &Part) -> f64 {
        round(p.written.gain * 10f64.powf(self.by / 20.0))
    }
}

fn step(core: &Core, plans: &mut [Plan], states: &[State]) -> bool {
    let mut still = true;
    for (k, plan) in plans.iter_mut().enumerate().filter(|p| p.1.way != Way::Nothing) {
        let (p, s) = (&core.parts[plan.lead], &states[k]);
        let up = match plan.way {
            Way::Dip => s.need.map_or(0.0, |n| n - sound::DEEPEST),
            _ if p.under && s.over > 3.0 => 3.0 - s.over,
            _ => (least(p) - s.over).max(0.0),
        };
        let by = if s.top > 0.3 { -s.top - 0.2 } else if up > 0.05 { up + 0.4 } else if up < -0.05 && plan.way == Way::Volume { up - 0.4 } else { 0.0 };
        plan.dip = s.need.unwrap_or(0.0).clamp(0.0, sound::DEEPEST);
        plan.done = by == 0.0;
        if plan.done {
            continue;
        }
        still = false;
        let lost = if plan.way == Way::Dip { up - by > 0.0 } else { s.over + by < least(p) };
        if by < 0.0 && lost || by > 0.0 && s.top + by > 0.3 {
            plan.next(core, plan.by - s.top - 0.2);
        } else {
            plan.by += by;
        }
    }
    still
}

fn need(parts: &[Part], i: usize) -> f64 {
    let p = &parts[i];
    let most = p.energy.iter().copied().fold(0.0, f32::max);
    let first = p.energy.iter().position(|e| *e > most * 0.05).unwrap_or(0);
    let (mut a, mut b) = (0.0, 0.0);
    for (k, e) in p.energy.iter().enumerate().skip(first).take(150).filter(|x| *x.1 > most * 0.1) {
        a += *e as f64;
        b += parts.iter().enumerate().filter(|(j, q)| *j != i && lasts(q)).filter_map(|(_, q)| q.energy.get((p.first + k).checked_sub(q.first)?)).map(|e| *e as f64).sum::<f64>();
    }
    if b > 0.0 { sound::AHEAD - 10.0 * (a / b).log10() } else { 0.0 }
}

fn guessed(core: &Core, plans: &[Plan], spares: bool) -> Vec<State> {
    let by = |p: &Part| plans.iter().find(|l| l.way != Way::Nothing && same(&core.parts[l.lead], p)).map_or(1.0, |l| 10f64.powf(l.by / 10.0));
    let times: Vec<f64> = core.parts.iter().map(by).collect();
    let n = core.mixed.energy.len();
    let sum = |times: &dyn Fn(usize) -> f64| {
        let mut all = vec![0f32; n];
        for (i, p) in core.parts.iter().enumerate() {
            let t = times(i) as f32;
            all[p.first.min(n)..].iter_mut().zip(&p.energy).for_each(|(o, e)| *o += e * t);
        }
        loudness(&all)
    };
    let shift = if spares { 0.0 } else { sum(&|_| 1.0) - sum(&|i| times[i]) };
    plans.iter().map(|l| {
        let (p, was) = (&core.parts[l.lead], state(core, l.lead));
        let most = p.energy.iter().copied().fold(0.0, f32::max);
        let (mut a, mut b) = (0.0, 0.0);
        for (k, e) in p.energy.iter().enumerate().filter(|x| *x.1 > most * 0.05) {
            a += *e as f64 * times[l.lead];
            b += core.parts.iter().enumerate().filter(|x| x.0 != l.lead && !own(x.1, p)).filter_map(|(j, q)| Some(*q.energy.get((p.first + k).checked_sub(q.first)?)? as f64 * times[j])).sum::<f64>();
        }
        let over = if was.over >= 40.0 { was.over } else { 10.0 * (a / b.max(a * 1e-6)).log10() };
        State { over: if over > 3.0 && p.under { over + SLACK } else { over - SLACK }, top: was.top + l.by + SLACK + if shift.is_finite() { shift } else { 0.0 }, need: (l.way == Way::Dip).then(|| was.need.unwrap_or_else(|| need(&core.parts, l.lead)) - l.by + SLACK) }
    }).collect()
}

fn freed(film: &Film, core: &Core, cuts: &[Cut]) -> Vec<Cue> {
    let mut cues = film.cues.clone();
    for cut in cuts {
        let p = &core.parts[cut.part];
        for c in cues.iter_mut().filter(|c| c.from.before == p.written.before && c.from.text == p.written.text) {
            match cut.under {
                Some(u) => c.under = Some((u + cut.by).round()),
                None => c.volume *= round(p.written.gain * 10f64.powf(-cut.by / 20.0)) / p.written.gain.max(1e-6),
            }
        }
    }
    cues
}

fn changed(cues: &[Cue], core: &Core, plans: &[Plan]) -> Vec<Cue> {
    let mut cues = cues.to_vec();
    for plan in plans.iter().filter(|p| p.way != Way::Nothing) {
        let p = &core.parts[plan.lead];
        let k = plan.volume(p) / p.written.gain.max(1e-6);
        for c in cues.iter_mut().filter(|c| c.from.before == p.written.before && c.from.text == p.written.text) {
            c.volume *= k;
            if plan.way == Way::Dip && !p.written.over() {
                c.from.text += sound::tail(true);
            }
        }
    }
    cues
}

fn planned(film: &Film, core: &Core, plans: &mut [Plan]) {
    let spares = spares(&film.cues, film.loud);
    for _ in 0..20 {
        let states = guessed(core, plans, spares);
        if step(core, plans, &states) {
            return;
        }
    }
    plans.iter_mut().filter(|p| !p.done).for_each(|p| p.way = Way::Nothing);
}

fn tried(film: &Film, cues: &[Cue], core: &Core, plans: &mut [Plan]) -> Result<(), String> {
    planned(film, core, plans);
    for _ in 0..2 {
        if plans.iter().all(|p| p.way == Way::Nothing) {
            return Ok(());
        }
        let now = weighed(film, &changed(cues, core, plans))?;
        let states: Vec<State> = plans.iter().map(|p| state(&now, p.lead)).collect();
        if step(core, plans, &states) {
            return Ok(());
        }
        if std::env::var_os("PF_TOLD").is_some() {
            eprintln!("whole film differs: {:?}", plans.iter().filter(|p| !p.done).map(|p| (&core.parts[p.lead].name, p.way, p.by)).collect::<Vec<_>>());
        }
    }
    plans.iter_mut().filter(|p| !p.done).for_each(|p| p.way = Way::Nothing);
    Ok(())
}

fn advised(film: &Film, first: &mut Core, ask: Ask) -> Result<(Option<String>, Option<String>), String> {
    let core: &Core = first;
    let (voice, hard) = clear(&core.parts, &film.said, film.dur, core.mixed.energy.len(), &|_| 1.0);
    let deaf = hard.iter().filter(|h| h.over < 3.0).map(|h| h.to - h.at).sum::<f64>() >= 0.6;
    let mut cuts: Vec<Cut> = vec![];
    if deaf || ask == Ask::All && (!hard.is_empty() || voice.iter().any(|v| v.over.round() < EFFORT)) {
        cut(film, core, &mut cuts, &core.parts, false);
    }
    let guess = deaf && ask == Ask::Certain;
    let how = if guess { "Calculated (hear tests this)" } else { "Tested" };
    let mut cues = film.cues.clone();
    let mut now = None;
    for turn in 0..3 {
        if cuts.is_empty() || guess {
            break;
        }
        cues = freed(film, core, &cuts);
        let new = weighed(film, &cues)?;
        if cut(film, core, &mut cuts, &new.parts, true) {
            now = Some(new);
            break;
        }
        if turn == 2 {
            cuts.clear();
        }
        if std::env::var_os("PF_TOLD").is_some() {
            eprintln!("whole film differs: voice {:?}", cuts.iter().map(|c| c.line(&core.parts[c.part])).collect::<Vec<_>>());
        }
    }
    if now.is_none() {
        cues = film.cues.clone();
    }
    let core = now.as_ref().unwrap_or(core);
    let steady = core.parts.iter().any(|p| matches!(p.sort, Sort::Voice | Sort::Music));
    let loud = loudness(&core.mixed.energy);
    let wants = |p: &Part| {
        let over = p.over.unwrap_or(40.0);
        let clips = steady && core.pressed.iter().any(|x| x.1 > 9.0 && same(&core.parts[x.2], p));
        let certain = p.made.is_some() && (over < -14.0 || p.under && over > 3.0 || p.level > loud + 12.0 && core.parts.len() > 1);
        let soft = ask == Ask::All && !p.under && (!bed(p) && over < 4.0 || p.needs.is_some_and(|n| gapped(p, n, &core.falls)));
        clips || !lasts(p) && (certain || soft)
    };
    let fit = |p: &Part| p.sort != Sort::Voice && p.lead && !p.energy.is_empty() && !p.written.text.is_empty();
    let fine = |i: usize| { let (p, s) = (&core.parts[i], state(core, i)); core.parts.len() < 200 && ask == Ask::All && !lasts(p) && s.top < 0.0 && s.over > least(p) + SLACK && !p.under && !p.written.over() };
    let asked: Vec<usize> = (0..core.parts.len()).filter(|i| fit(&core.parts[*i]) && wants(&core.parts[*i])).collect();
    let mut plans: Vec<Plan> = (0..core.parts.len()).filter(|i| (asked.contains(i) || !asked.is_empty() && fit(&core.parts[*i]) && fine(*i)) && !cuts.iter().any(|c| same(&core.parts[c.part], &core.parts[*i]))).map(|i| Plan::new(core, i, false)).collect();
    if guess { planned(film, core, &mut plans) } else { tried(film, &cues, core, &mut plans)? }
    let covered = |i: &usize| { let p = &core.parts[*i]; fit(p) && p.behind && !p.under && !bed(p) && p.over.is_some_and(|o| o < 0.0) };
    let most = (0..core.parts.len()).filter(covered).min_by(|a, b| core.parts[*a].over.unwrap_or(0.0).total_cmp(&core.parts[*b].over.unwrap_or(0.0)));
    let mut offer = None;
    if let Some(i) = most.filter(|i| !plans.iter().any(|p| p.lead == *i && p.way == Way::Dip)) {
        let mut one = [Plan::new(core, i, true)];
        planned(film, core, &mut one);
        let cues = changed(&cues, core, &one);
        let asks = if one[0].way == Way::Dip && ask == Ask::All { Deck::new(&cues, film.dur, 6_000_000).dips()? } else { vec![] };
        if one[0].way == Way::Dip && (ask == Ask::Certain || asks.iter().flat_map(|d| &d.asks).any(|a| a.0 == i && a.1 <= sound::DEEPEST + 0.4)) {
            let p = &core.parts[i];
            offer = Some(format!("If {} at {:.1} s is seen and matters, the music can step back for it{}: {}", p.name, p.onset, if ask == Ask::All { "" } else { " (calculated, hear tests this)" }, one[0].line(p)));
        }
    }
    let mut gifts: Vec<(usize, Advice)> = vec![];
    for plan in plans.into_iter().filter(|p| asked.contains(&p.lead) || p.way != Way::Nothing && p.by.abs() > 0.3) {
        let p = &core.parts[plan.lead];
        let line = if plan.way == Way::Nothing { String::new() } else { plan.line(p) };
        let volume = plan.volume(p);
        gifts.push((plan.lead, Advice { way: plan.way, line, volume, dip: plan.dip, how }));
    }
    let voiced = (!cuts.is_empty()).then(|| format!("{how}, every word is clear with: {}", cuts.iter().map(|c| c.line(&core.parts[c.part])).collect::<Vec<_>>().join(" and ")));
    for c in cuts.iter().filter(|c| c.under.is_none()) {
        let line = c.line(&core.parts[c.part]);
        let volume = round(core.parts[c.part].written.gain * 10f64.powf(-c.by / 20.0));
        let lead = (0..core.parts.len()).find(|i| core.parts[*i].lead && same(&core.parts[*i], &core.parts[c.part])).unwrap_or(c.part);
        gifts.push((lead, Advice { way: Way::Volume, line, volume, dip: 0.0, how }));
    }
    gifts.into_iter().for_each(|(i, a)| first.parts[i].advice = Some(a));
    Ok((offer, voiced))
}

fn fallen(parts: &[Part], deck: &Deck, dips: &[sound::Dip]) -> Vec<(f64, f64, f64)> {
    let n = parts.iter().map(|p| p.first + p.energy.len()).max().unwrap_or(0);
    let now = lay(parts, n, |_| true);
    let mut was = now.clone();
    for (i, p) in parts.iter().enumerate() {
        for (k, e) in p.energy.iter().enumerate() {
            was[p.first + k] += e * (deck.given(i, (p.first + k) as f64 / 100.0) - 1.0) as f32;
        }
    }
    let near = |v: &[f32], k: usize| v[k.saturating_sub(5)..(k + 5).min(n)].iter().map(|e| *e as f64).sum::<f64>();
    let mut out: Vec<(f64, f64, f64)> = vec![];
    let mut from = None;
    for k in 0..=n {
        let deep = if k < n { 10.0 * (near(&was, k) / near(&now, k).max(1e-12)).max(1.0).log10() } else { 0.0 };
        match from {
            None if deep > FALL => from = Some((k, deep)),
            Some((f, most)) if deep > FALL => from = Some((f, deep.max(most))),
            Some((f, most)) => {
                let row = dips.iter().any(|d| d.asks.len() > 1 && d.on * 100.0 < k as f64 && (d.off + sound::BACK) * 100.0 > f as f64);
                if k - f > if row { 50 } else { 30 } {
                    out.push((f as f64 / 100.0, k as f64 / 100.0, most));
                }
                from = None;
            }
            None => {}
        }
    }
    out
}

fn moved(p: &Part) -> bool {
    p.advice.as_ref().is_some_and(|a| a.way != Way::Nothing && (20.0 * (a.volume / p.written.gain.max(1e-6)).log10()).abs() > 0.5)
}

fn cure(p: &Part) -> String {
    let stay = "Louder, its peak is pressed flat";
    match &p.advice {
        Some(a) if a.way == Way::Volume && moved(p) => format!("{}, heard and not pressed flat: {}", a.how, a.line),
        Some(a) if a.way == Way::Dip && !p.written.over() => format!("{stay}. {}, the music steps back for it: {}", a.how, a.line),
        Some(a) if a.way == Way::Dip && moved(p) => format!("{}, a dip of {:.0} dB is then enough: {}", a.how, a.dip, a.line),
        Some(a) if bed(p) || a.way == Way::Nothing && p.over.is_some_and(|o| o > -14.0) => format!("{stay}, so it stays in the background here"),
        Some(a) if a.way == Way::Nothing => format!("{stay}. No volume makes it heard here: put it where the rest is quieter, or take a sound that is longer or higher"),
        Some(_) => stay.into(),
        None => String::new(),
    }
}

fn louder(ears: &Ears) -> Vec<String> {
    let mut all: Vec<(&Part, f64)> = ears.parts.iter().filter(|p| p.lead && p.advice.is_some()).filter_map(|p| Some((p, p.needs?))).filter(|(p, n)| !p.under && gapped(p, *n, &ears.falls)).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.iter().take(6).map(|(p, need)| format!("{} at {:.1} s is quiet: to stand {:.0} dB over the music it needs a dip of {need:.0} dB{}. {}", p.name, p.onset, sound::AHEAD, if *need > sound::DEEPEST + 0.5 { format!(", and {:.0} is the most", sound::DEEPEST) } else { String::new() }, cure(p))).collect()
}

fn lasts(p: &Part) -> bool {
    p.sort == Sort::Music
}

fn lower(ears: &Ears) -> String {
    ears.voiced.as_ref().map_or("Softer other sound does not free it: let the voice and that sound have different moments".into(), String::clone)
}

fn source(p: &Part) -> &str {
    p.written.text.split(" src=\"").nth(1).and_then(|v| v.split('"').next()).unwrap_or(&p.name)
}

fn fixed(p: &Part) -> String {
    let src = source(p);
    let (a, b) = src.rsplit_once('.').unwrap_or((src, "wav"));
    format!("{a}-fixed.{b}")
}

fn rest(p: &Part) -> f64 {
    match p.name.as_str() {
        _ if p.sort != Sort::Effect => 1.0,
        "ding" => 1.4,
        "swell" => 1.2,
        "hit" => 0.9,
        "whoosh" => 0.6,
        _ if p.made.is_some() => 1.0,
        _ => 0.25,
    }
}

fn longer(ears: &Ears, by: f64) -> String {
    format!("On scene {} write: duration=\"{:.1}s\"", ears.last.0, ((ears.last.1 + by) * 10.0).ceil() / 10.0)
}

fn repair(flat: f64) -> (&'static str, &'static str) {
    if flat > 0.1 { (" So much is lost that no repair brings it back, only a new export does. Until then this takes the sharpest crackle off.", "volume=-6dB,lowpass=f=5000") } else { ("", "volume=-6dB,adeclip=w=10:o=50:a=1") }
}

fn mended(name: &str, how: &str) -> String {
    let (a, b) = name.rsplit_once('.').unwrap_or((name, "wav"));
    format!("Run: ffmpeg -i \"{name}\" -c:v copy -af \"{how}\" -ar 48000 \"{a}-fixed.{b}\"")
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
    let head = if ears.film { format!("{} sound{}, as the finished video will sound", ears.parts.len(), if ears.parts.len() == 1 { "" } else { "s" }) } else { "a finished file, measured".into() };
    out += &format!("{}  {:.1} s, {head}\n", ears.name, ears.seconds);
    out += &format!("Loudness {} LUFS, true peak {} dBTP at {:.2} s{}. Loudest around {:.1} s ({} LUFS).", show(ears.loud), show(ears.peak.0), ears.peak.1, if ears.film { " (calculated; the written file is measured at the end of render)" } else { "" }, ears.top.1, show(ears.top.0));
    if let Some(w) = why(ears) {
        out += &format!(" {w}\n");
    }
    out += if ears.film { " Render raises or lowers every film to about -14 LUFS (effects alone stay lower, down to -20, where a hit would lose more than 3 dB), so volume only changes how loud sounds are against each other. Render keeps the true peak of the file under -1 dBTP; postyframes hear film.mp4 shows what is in it.\n" } else { if ears.mono { " It is mono: on two speakers it plays 3 dB louder. Social platforms play at about -14 LUFS.\n" } else { " Social platforms play at about -14 LUFS.\n" } };
    let long: f64 = ears.silent.iter().map(|s| s.1 - s.0).sum();
    if long > 0.0 {
        out += &format!("Silent {:.0}% of the time: {}{}.\n", long / ears.seconds * 100.0, ears.silent.iter().take(10).map(|s| format!("{:.1}-{:.1} s", s.0, s.1)).collect::<Vec<_>>().join(", "), if ears.silent.len() > 10 { ", …" } else { "" });
    } else {
        out += "Never silent for 0.3 s or more.\n";
    }
    if let Some((s, gain)) = &ears.seam {
        let ramp = if s.ramp() > 0.0 { format!("so a ramp of {:.0} ms on both sides takes the click away", s.ramp() * 1000.0) } else { "so it goes over without a click".into() };
        out += &format!("Where the film starts again: {} dB in its last 0.5 s, {} dB in its first 0.5 s. From the last sample to the first is a step of {:.3}, the largest step elsewhere is {:.3}, {ramp}.\n", show(s.close + gain), show(s.open + gain), s.jump, s.most);
    }
    if ears.film {
        out += "\nWhat sounds when (peak or loudness in the finished film; \"over the rest\" is how far it stands above everything else at that moment):\n";
        for p in ears.parts.iter().take(60) {
            let mut said = vec![];
            let raise = match () {
                _ if !p.lead && p.made.is_some() => ". A smaller hit of the same thing, it may be quiet".to_string(),
                _ if !p.lead => ". The same line stands more than once, one volume serves them all".to_string(),
                _ if p.advice.is_some() => format!(". {}", cure(p)),
                _ => String::new(),
            };
            match p.sort {
                Sort::Voice | Sort::Music => said.push(format!("{} LUFS", show(p.level))),
                _ if p.peak > db(CEILING) + 1.0 => said.push(format!("peak {:.0} dB, pressed down to -2 by render", p.peak)),
                _ => said.push(format!("peak {:.0} dB", p.peak)),
            }
            if !p.tone.is_empty() && p.sort != Sort::Voice {
                said.push(match p.tone.contains(LOST) {
                    true if p.sort != Sort::Effect || carried(p, &ears.parts) => p.tone.replace(LOST, ""),
                    true if knocks(p) && p.lead => format!("{}. If it matters, lay <sound make=\"{BODY}\"/> on the same moment, with the same volume", p.tone),
                    _ => p.tone.clone(),
                });
            }
            if p.energy.is_empty() {
                said = vec!["starts after the film has ended: NEVER HEARD".into()];
            } else if let Some(o) = p.over {
                said.push(if o >= 40.0 { "alone".into() } else if o < 4.0 && p.under { format!("{:.0} dB {} the voice, so the words stay clear", o.abs(), if o < 0.0 { "under" } else { "over" }) } else if o < 0.0 { format!("{:.0} dB UNDER the rest: covered{raise}", -o) } else { format!("{o:.0} dB over the rest{}", if o < 4.0 && p.sort != Sort::Voice { format!(": half covered{raise}") } else { String::new() }) });
            }
            if p.sort == Sort::Music && ears.parts.iter().any(|v| v.sort == Sort::Voice) {
                match below(ears, p) {
                    Some(d) => said.push(format!("{d:.0} dB under the voice while it speaks (under=\"{:.0}\" makes it louder, under=\"{:.0}\" quieter)", (d - 5.0).max(0.0), d + 5.0)),
                    None => said.push("does not play while the voice speaks".into()),
                }
            }
            if p.onset - p.from > 0.06 && p.sort != Sort::Voice && p.sort != Sort::Effect {
                said.push(format!("its first {:.2} s are silent", p.onset - p.from));
            }
            if let Some(r) = &p.made {
                let brief = (!crate::matter::bed(r.act)).then(|| crate::heard::brief(&crate::ear::listen(&crate::foley::render(r), crate::ear::FULL)));
                said.insert(0, format!("made: {}, {}{}", r.title(), crate::heard::facts(r), brief.map_or(String::new(), |b| format!(", {b}"))));
            }
            if p.name == "swell" || p.name == "whoosh" || p.made.as_ref().is_some_and(|r| crate::matter::moving(r.act)) {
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
    if let Some(w) = &ears.offer {
        out += &format!("\n{w}\n");
    }
    if !ears.dips.is_empty() {
        out += &format!("\nThe music steps back: {}.\n", ears.dips.iter().map(|d| format!("{:.0} dB at {:.2}-{:.2} s", d.deep, d.on, d.off)).collect::<Vec<_>>().join(", "));
        for (from, to, deep) in &ears.falls {
            out += &format!("The whole sound drops by up to {deep:.0} dB at {from:.2}-{to:.2} s because the music steps back: that can be heard as a gap.\n");
        }
        louder(ears).iter().for_each(|l| out += &format!("{l}\n"));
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
            out += &least.map_or("Every word is clear.\n".to_string(), |_| format!("No word is lost. {}\n", lower(ears)));
        }
        for h in ears.hard.iter().take(12) {
            out += &format!("Hard to hear at {:.2}-{:.2} s:{}, {} the rest. {}\n", h.at, h.to, spoken(&ears.words, h.at, h.to), stands(h.over), lower(ears));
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
            out.push(("sound-clip", format!("{} is clipped in the file itself: {:.1}% of its samples sit flat at the top, which crackles. A lower volume does not repair it. Best is a new export, quieter.{} {}{}", p.name, p.flat * 100.0, repair(p.flat).0, mended(source(p), repair(p.flat).1), if p.written.text.contains(" src=") { format!(" and {}", p.written.with(&[("src", &fixed(p))])) } else { String::new() }), Some((p.from, p.to))));
        }
    }
    let mut clipped: Vec<&Part> = vec![];
    for (t, over, _) in ears.pressed.iter().filter(|p| steady && p.1 > 9.0) {
        let near = |p: &&Part| t + 0.02 >= p.from && *t <= p.to;
        let Some(p) = ears.parts.iter().filter(near).max_by(|a, b| a.peak.total_cmp(&b.peak)) else { continue };
        let lead = ears.parts.iter().find(|q| q.lead && same(p, q) && !p.written.text.is_empty()).unwrap_or(p);
        if lead.made.is_some() && lead.under && lead.over.is_some_and(|o| o > 3.0) {
            continue;
        }
        if clipped.iter().any(|q: &&Part| std::ptr::eq(*q, lead)) {
            continue;
        }
        clipped.push(lead);
        let cure = match &lead.advice {
            Some(a) if a.way == Way::Volume => format!("{}, nothing is pressed flat with: {}", a.how, a.line),
            Some(a) if a.way == Way::Dip => format!("Softer alone, the music covers it. {}, with both it is heard: {}", a.how, a.line),
            _ => "Softer, it is covered by the rest: put it where the rest is quieter, or take another sound".into(),
        };
        out.push(("sound-clip", format!("{} at {t:.2} s goes {over:.0} dB over the top of what a film can carry. Its peak is pressed flat and it drowns the rest. {cure}", p.name), Some((*t, *t))));
    }
    let bad: Vec<&Spell> = ears.hard.iter().filter(|h| h.over < 3.0).collect();
    let long: f64 = bad.iter().map(|h| h.to - h.at).sum();
    if long >= 0.6 {
        let least = bad.iter().map(|h| h.over).fold(f64::MAX, f64::min);
        let (a, b) = (bad[0].at, bad[bad.len() - 1].to);
        let worst = bad.iter().min_by(|a, b| a.over.total_cmp(&b.over)).map_or(String::new(), |_| lower(ears));
        let fix = format!(". {worst}");
        out.push(("voice-under", format!("the voice can't be heard well for {long:.1} s: {}{}. At its worst it is {} the other sound, and clear speech needs about 10{fix}", bad.iter().take(3).map(|h| format!("{:.1}-{:.1} s{}", h.at, h.to, spoken(&ears.words, h.at, h.to))).collect::<Vec<_>>().join(", "), if bad.len() > 3 { ", …" } else { "" }, stands(least)), Some((a, b))));
    }
    for p in &ears.parts {
        if ears.film && p.energy.is_empty() {
            out.push(("sound-cut", format!("{} starts at {:.2} s, but the film ends at {:.2} s, so it is never heard. {}", p.name, p.from, ears.seconds, longer(ears, p.from - ears.seconds + rest(p))), Some((ears.seconds, ears.seconds))));
        } else if let Some(c) = p.cut {
            let how = if matches!(p.sort, Sort::Music | Sort::File) && !p.written.text.is_empty() { p.written.with(&[("fade-out", "1s")]) } else { longer(ears, (p.from + rest(p) - ears.seconds).max(0.1)) };
            out.push(("sound-cut", format!("{} is still at {c:.0} dB when the film ends, so it is cut off. {how}", p.name), Some((p.from, ears.seconds))));
        }
    }
    let ahead: Vec<&Part> = ears.parts.iter().filter(|p| p.written.over()).collect();
    let mut asked: Vec<String> = ahead.iter().map(|p| p.written.with(&[])).collect();
    asked.dedup();
    let away: f64 = ears.dips.iter().map(|d| (d.off + sound::BACK).min(ears.seconds) - (d.on - sound::DOWN).max(0.0)).sum();
    if let Some(p) = ahead.first().filter(|_| !ears.parts.iter().any(|p| lasts(p) && !p.written.over())) {
        out.push(("over-music", format!("over-music on {} does nothing: there is no music and no lasting sound that could step back. Take it out", p.name), None));
    } else if asked.len() >= 3 && away > ears.seconds / 3.0 {
        let deep = ears.dips.iter().map(|d| d.deep).sum::<f64>() / ears.dips.len().max(1) as f64;
        let turn = ears.parts.iter().filter(|p| lasts(p) && !p.written.text.is_empty()).max_by(|a, b| a.level.total_cmp(&b.level)).map_or(String::new(), |p| format!(" {}", p.turned(p.volume * 10f64.powf(-deep / 20.0))));
        out.push(("over-music", format!("the music steps back for {:.0}% of the film: it is too loud. Turn it down instead and keep over-music for the one or two sounds that matter.{turn}", away / ears.seconds * 100.0), None));
    }
    if ears.film {
        for p in ears.parts.iter().filter(|p| !p.energy.is_empty()) {
            let Some(r) = &p.made else { continue };
            let span = Some((p.from, p.to));
            if !p.lead || clipped.iter().any(|q| std::ptr::eq(*q, p)) {
                continue;
            }
            if let Some(l) = &p.late {
                let tie = if p.written.text.starts_with("<sound") { p.written.with(&[("start", ""), ("at", &l.1)]) } else { format!("Take sound= away there and add: <sound make=\"{}\" at=\"{}\"/>", r.said, l.1) };
                out.push(("sound-late", format!("{} {}. {tie}", p.name, l.0), span));
            }
            if let Some(o) = p.over.filter(|o| *o < -14.0 && !bed(p)) {
                out.push(("sound-masked", format!("{} at {:.2} s is {:.0} dB under {}, so nobody hears it. {}", p.name, p.from, -o, if p.under { "the voice" } else { "the other sound" }, cure(p)), span));
            }
            if p.under && p.over.is_some_and(|o| o > 3.0) {
                out.push(("sound-loud", format!("{} at {:.2} s is {:.0} dB over the voice and covers a word. {}", p.name, p.from, p.over.unwrap_or(0.0), cure(p)), span));
            } else if p.level > ears.loud + 12.0 && ears.parts.len() > 1 {
                out.push(("sound-loud", format!("{} at {:.2} s stands {:.0} dB over the usual level of the film. {}", p.name, p.from, p.level - ears.loud, cure(p)), span));
            }
        }
        let faint = if steady { ears.loud < -24.0 } else { ears.peak.0 < -30.0 };
        if faint {
            out.push(("quiet-film", format!("the whole film is very quiet: {} LUFS, where other videos play at about -14. Render already raises it as far as it can. {}", show(ears.loud), ears.parts.iter().filter(|p| !p.written.before.is_empty() && !p.energy.is_empty()).max_by(|a, b| (mean(&a.energy) * a.energy.len() as f64).total_cmp(&(mean(&b.energy) * b.energy.len() as f64))).map_or(String::new(), |p| p.turned(p.volume * 10f64.powf((-16.0 - ears.loud) / 20.0)))), None));
        }
        return out;
    }
    if ears.flat > 0.001 {
        out.push(("sound-clip", format!("the sound is clipped: {:.1}% of its samples sit flat at the top, which crackles. A new render with less volume is best.{} {}", ears.flat * 100.0, repair(ears.flat).0, mended(&ears.name, repair(ears.flat).1)), None));
    } else if ears.peak.0 > 0.5 {
        out.push(("sound-clip", format!("its true peak is {:.1} dBTP, over the top (0). Many players will clip it at {:.2} s. {}", ears.peak.0, ears.peak.1, mended(&ears.name, &format!("volume=-{:.1}dB", ears.peak.0 + 1.5))), None));
    }
    if ears.loud < -70.0 || !ears.loud.is_finite() {
        out.push(("quiet-film", "the sound track is there, but it is silent. Give the film a sound, then look here: postyframes hear film.html".into(), None));
    } else if ears.loud < -24.0 && ears.picture {
        out.push(("quiet-film", format!("very quiet: {} LUFS, where other videos play at about -14. {}", show(ears.loud), mended(&ears.name, "loudnorm=I=-14:TP=-1.5")), None));
    } else if ears.loud > -8.0 {
        out.push(("loud-film", format!("very loud: {} LUFS. Platforms turn it down to about -14, and only the squashing stays. {}", show(ears.loud), mended(&ears.name, &format!("volume=-{:.1}dB", ears.loud + 14.0))), None));
    }
    if ears.sides.abs() > 20.0 {
        out.push(("one-side", { let (side, c) = if ears.sides > 0.0 { ("left", "c0") } else { ("right", "c1") }; format!("only the {side} side has sound. {}", mended(&ears.name, &format!("pan=stereo|c0={c}|c1={c}"))) }, None));
    }
    if let Some(e) = ears.ending.filter(|_| ears.picture) {
        out.push(("sound-cut", format!("the sound stops dead at the end, still at {e:.0} LUFS. If it is not meant to loop, let it fade out. {}", mended(&ears.name, &format!("afade=t=out:st={:.2}:d=0.6", (ears.seconds - 0.6).max(0.0)))), Some((ears.seconds, ears.seconds))));
    }
    out
}

fn verdict(ears: &Ears, name: &str) -> String {
    let at = |a: f64, b: f64| format!("{a:.1}-{b:.1} s");
    let list = |v: &[String], n: usize| format!("{}{}", v[..v.len().min(n)].join(", "), if v.len() > n { format!(" and {} more", v.len() - n) } else { String::new() });
    let n = ears.parts.len();
    let mut out = vec![format!("Sound, calculated: {} LUFS, peak {} dBTP, {n} sound{}", show(ears.loud), show(ears.peak.0), if n == 1 { "" } else { "s" })];
    out.extend(why(ears));
    let long: f64 = ears.silent.iter().map(|s| s.1 - s.0).sum();
    if long > 0.0 {
        let most = ears.silent.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).map_or(String::new(), |s| format!(", longest {}", at(s.0, s.1)));
        out.push(format!("Silent {:.0}% of the film{most}", long / ears.seconds * 100.0));
    } else {
        out.push("Never silent".into());
    }
    if ears.parts.iter().any(|p| p.sort == Sort::Voice) {
        let over = |a: f64, b: f64| {
            let loud = |p: &&Part| { let at = |t: f64| ((t * 100.0) as usize).saturating_sub(p.first).min(p.energy.len()); mean(&p.energy[at(a)..at(b).max(at(a))]) };
            ears.parts.iter().filter(|p| p.sort != Sort::Voice && !p.energy.is_empty()).max_by(|p, q| loud(p).total_cmp(&loud(q))).map_or("other sound", |p| p.name.as_str())
        };
        let bad: Vec<String> = ears.hard.iter().map(|h| format!("{}{} by {}", at(h.at, h.to), spoken(&ears.words, h.at, h.to), over(h.at, h.to))).collect();
        out.push(if bad.is_empty() { "Every word is clear".into() } else { format!("The voice is covered at {}", list(&bad, 3)) });
    }
    let effect = |p: &&Part| matches!(p.sort, Sort::Effect | Sort::File) && !p.energy.is_empty();
    let hidden: Vec<String> = ears.parts.iter().filter(effect).filter(|p| !p.under && p.over.is_some_and(|o| o < 0.0)).map(|p| format!("{} at {:.1} s", p.name, p.onset)).collect();
    if !hidden.is_empty() {
        let lead = ears.offer.as_ref().map_or(String::new(), |w| format!(". {w}"));
        out.push(format!("Covered by other sound: {}{lead}", list(&hidden, 3)));
    }
    let mute = unheard(ears);
    if let Some(first) = mute.first() {
        let mute: Vec<String> = mute.iter().map(|m| format!("{:.1} s {}", m.0, m.1)).collect();
        out.push(format!("Moves without a sound: {}. What a good one is like there: postyframes sounds {name} {:.2}", list(&mute, 3), first.0));
    }
    let free: Vec<String> = ears.parts.iter().filter(effect).filter(|p| !p.made.as_ref().is_some_and(|r| crate::matter::bed(r.act)) && instant(p) >= 0.05 && nearest(p, &ears.events, 0.5, 0.0).is_none() && !ears.scenes.iter().any(|s| (s.0 - instant(p)).abs() < 0.5)).map(|p| format!("{} at {:.1} s", p.name, instant(p))).collect();
    if !free.is_empty() {
        out.push(format!("Sounds with nothing on screen: {}", list(&free, 3)));
    }
    format!("{}. All of it: postyframes hear", out.join(". "))
}

pub fn problems(film: &Film, name: &str) -> (Vec<Problem>, String) {
    if film.cues.is_empty() || film.cues.iter().any(crate::sound::Cue::absent) {
        return (vec![], String::new());
    }
    let place = |t: Option<(f64, f64)>| film.scenes.iter().rfind(|s| s.start <= t.map_or(0.0, |t| t.0) + 1e-6).map_or("film".to_string(), |s| s.id.clone());
    match self::film(film, "", Ask::Certain) {
        Err(m) => (vec![Problem { error: false, code: "sound", text: format!("the sound could not be checked: {m}"), place: "film".into(), time: None }], String::new()),
        Ok(e) => {
            let line = verdict(&e, name);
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
    const LEFT: f64 = SIDE;
    const HIGH: f64 = 336.0;
    let rows = rows(ears.seconds);
    let span = ears.seconds / rows as f64;
    let room = ROOM;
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
    let all = &ears.energy;
    let lane = |sort: Sort| if ears.film { lay(&ears.parts, all.len(), |k| ears.parts[k].sort == sort) } else { vec![] };
    let (voice, music) = (if ears.film { lane(Sort::Voice) } else { all.clone() }, lane(Sort::Music));
    let loud = ears.wave.iter().copied().fold(0.05f32, f32::max) as f64;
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
            let v = ears.wave[row * (columns + 1) + c] as f64 / loud * half;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_measured_in_blocks_is_the_sound_measured_whole() {
        let n = 30_137;
        let data: Vec<Pair> = (0..n).map(|i| {
            let t = i as f32;
            let loud = if i % 9000 < 1500 { 1.1 } else { 0.2 };
            [(t * 0.9).sin() * loud, (t * 0.31).sin() * loud * 0.8]
        }).collect();
        let run = |size: usize| {
            let (mut press, mut weigh, mut peak, mut low, mut out) = (Press::new(3.0, n, (0.01, 0.05)), crate::sound::Weigher::new(false), Peak::new(), vec![], vec![]);
            let mut give = |d: &[Pair], need: &[f32]| {
                weigh.feed(d);
                peak.feed(d, false);
                out.extend_from_slice(d);
                low.extend_from_slice(need);
            };
            data.chunks(size).for_each(|d| press.feed(d, false, &mut give));
            press.feed(&[], true, &mut give);
            (out, low, weigh.done(), peak.done())
        };
        let whole = run(n);
        assert_eq!(whole.0.len(), n);
        assert!(whole.0.iter().flatten().all(|v| v.abs() <= CEILING as f32 + 1e-4));
        assert!(run(4800) == whole && run(777) == whole);
    }
}
