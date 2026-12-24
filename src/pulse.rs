use std::{
    cell::RefCell,
    collections::HashMap,
    f64::consts::PI,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    pub period: f64,
    pub first: f64,
    pub loose: f64,
}

impl Pulse {
    pub fn tempo(&self) -> f64 {
        60.0 / self.period
    }
}

#[derive(Clone, Debug, Default)]
pub struct Song {
    pub src: String,
    pub file: PathBuf,
    pub tag: u64,
    pub start: f64,
    pub end: f64,
    pub skip: f64,
    pub turn: Option<f64>,
    pub tempo: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub times: Vec<f64>,
    pub period: f64,
}

thread_local! {
    pub static GRID: RefCell<Option<Grid>> = const { RefCell::new(None) };
}

type Seen = Result<Pulse, String>;

static KNOWN: Mutex<Option<HashMap<(u64, u64, u64), Seen>>> = Mutex::new(None);

const RATE: f64 = 11025.0;
const HOP: usize = 55;
const STEP: f64 = HOP as f64 / RATE;
const LISTEN: f64 = 90.0;

pub enum Said {
    Beat(f64),
    Beats(f64),
}

pub fn said(v: &str) -> Option<Said> {
    let low = v.trim().to_lowercase();
    let mut it = low.split_whitespace();
    let (a, b, more) = (it.next()?, it.next()?, it.next());
    if more.is_some() {
        return None;
    }
    let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0 && *n < 10000.0);
    match (a, b) {
        ("beat", n) => number(n).filter(|n| *n >= 1.0).map(Said::Beat),
        (n, "beat" | "beats") => number(n).map(Said::Beats),
        (n, "bar" | "bars") => number(n).map(|n| Said::Beats(n * 4.0)),
        _ => None,
    }
}

pub fn seconds(v: &str) -> Option<Result<f64, String>> {
    let want = said(v)?;
    Some(GRID.with_borrow(|g| {
        let Some(g) = g else { return Err(format!("\"{v}\" does not work here. Beats are for at, until, start and duration in a scene with music")) };
        Ok(match want {
            Said::Beats(n) => n * g.period,
            Said::Beat(n) => g.beat(n - 1.0),
        })
    }))
}

impl Grid {
    pub fn beat(&self, n: f64) -> f64 {
        let k = n.floor() as usize;
        let own = |k: usize| self.times.get(k).copied().unwrap_or_else(|| self.times.last().map_or(k as f64 * self.period, |l| l + (k + 1 - self.times.len()) as f64 * self.period));
        own(k) + (n - n.floor()) * (own(k + 1) - own(k))
    }
}

impl Song {
    pub fn pulse(&self) -> Seen {
        let key = (self.tag, (self.skip * 1000.0) as u64, (self.tempo.unwrap_or(0.0) * 100.0) as u64);
        if let Some(p) = KNOWN.lock().ok().and_then(|k| k.as_ref()?.get(&key).cloned()) {
            return p;
        }
        let made = raw(&self.file, self.skip).and_then(|x| find(&x, self.tempo));
        if let Ok(mut k) = KNOWN.lock() {
            k.get_or_insert_default().insert(key, made.clone());
        }
        made
    }

    pub fn beats(&self, p: &Pulse, end: f64) -> Vec<f64> {
        let end = self.end.min(end);
        let mut out = vec![];
        let mut from = self.start;
        loop {
            let to = self.turn.map_or(end, |t| (from + t).min(end));
            let mut k = 0.0;
            while from + p.first + k * p.period < to - 0.02 {
                out.push(from + p.first + k * p.period);
                k += 1.0;
            }
            match self.turn {
                Some(t) if t > 0.5 && from + t < end => from += t,
                _ => return out,
            }
        }
    }
}

fn raw(file: &Path, skip: f64) -> Result<Vec<f64>, String> {
    let o = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", crate::sound::MEDIA, "-i"]).arg(file).args(["-vn", "-af", &format!("aresample=async=1:first_pts=0,atrim=start={skip:.4},asetpts=PTS-STARTPTS"), "-t", &format!("{LISTEN}"), "-ac", "1", "-ar", "11025", "-f", "f32le", "-"]).output().map_err(|_| "ffmpeg was not found")?;
    let x: Vec<f64> = o.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
    if x.is_empty() { Err("it has no sound that can be read".into()) } else { Ok(x) }
}

fn pass(x: &mut [f64], at: f64, high: bool) {
    let w = 2.0 * PI * at / RATE;
    let (c, a) = (w.cos(), w.sin() / 2f64.sqrt());
    let k = if high { (1.0 + c) / 2.0 } else { (1.0 - c) / 2.0 } / (1.0 + a);
    let b = [k, if high { -2.0 * k } else { 2.0 * k }, k];
    let (a1, a2) = (-2.0 * c / (1.0 + a), (1.0 - a) / (1.0 + a));
    for back in [false, true] {
        let (mut p, mut q) = (0.0, 0.0);
        let n = x.len();
        for i in 0..n {
            let s = &mut x[if back { n - 1 - i } else { i }];
            let y = b[0] * *s + p;
            p = b[1] * *s - a1 * y + q;
            q = b[2] * *s - a2 * y;
            *s = y;
        }
    }
}

fn soft(x: &[f64]) -> Vec<f64> {
    const SHAPE: [f64; 11] = [0.067, 0.25, 0.5, 0.75, 0.933, 1.0, 0.933, 0.75, 0.5, 0.25, 0.067];
    (0..x.len()).map(|i| SHAPE.iter().enumerate().map(|(k, w)| (i + k).checked_sub(5).and_then(|j| x.get(j)).map_or(0.0, |v| v * w)).sum()).collect()
}

fn rises(x: &[f64]) -> (Vec<f64>, Vec<f64>, f64) {
    let n = x.len() / HOP;
    let bands: Vec<Vec<f64>> = [(30.0, 150.0), (150.0, 500.0), (500.0, 1800.0), (1800.0, 5000.0)].iter().map(|(lo, hi)| {
        let mut y = x.to_vec();
        pass(&mut y, *lo, true);
        pass(&mut y, *hi, false);
        let e: Vec<f64> = (0..n).map(|k| y[k * HOP..(k + 1) * HOP].iter().map(|v| v * v).sum::<f64>() / HOP as f64).collect();
        (0..n).map(|k| (e[k.saturating_sub(1)] + e[k] + e[(k + 1).min(n - 1)]) / 3.0).collect()
    }).collect();
    let most = bands.iter().flatten().copied().fold(1e-12, f64::max);
    let each: Vec<Vec<f64>> = bands.iter().map(|e| {
        let top = e.iter().copied().fold(1e-12, f64::max);
        if top < most * 1e-3 {
            return vec![0.0; n];
        }
        let l: Vec<f64> = e.iter().map(|v| (v / most + 1e-4).log10()).collect();
        (0..n).map(|k| if k < 2 || k + 1 >= n { 0.0 } else { (l[k + 1] - l[k - 2]).max(0.0) * (e[k] / top).sqrt().max(0.2) }).collect()
    }).collect();
    let mut all: Vec<f64> = (0..n).map(|k| each[0][k] * 2.0 + each[1][k] + each[2][k] + each[3][k]).collect();
    let mut sorted = all.clone();
    sorted.sort_by(f64::total_cmp);
    let cap = sorted.get(n * 995 / 1000).copied().unwrap_or(1.0) + 1e-9;
    all.iter_mut().for_each(|v| *v = v.min(cap));
    (soft(&all), soft(&each[0]), cap)
}

fn value(o: &[f64], t: f64) -> f64 {
    let i = t.max(0.0) as usize;
    match (o.get(i), o.get(i + 1)) {
        (Some(a), Some(b)) => a + (b - a) * (t - i as f64),
        (Some(a), _) => *a,
        _ => 0.0,
    }
}

fn comb(o: &[f64], p: f64, first: f64, every: usize, from: usize) -> f64 {
    let n = ((o.len() as f64 - 1.0 - first) / p).max(0.0) as usize + 1;
    let (sum, count) = (from..n).step_by(every).fold((0.0, 0), |(s, c), k| (s + value(o, first + k as f64 * p), c + 1));
    sum / f64::from(count.max(1))
}

fn best(o: &[f64], p: f64, steps: usize) -> (f64, f64) {
    (0..steps).map(|k| k as f64 * p / steps as f64).map(|f| (comb(o, p, f, 1, 0), f)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0.0))
}

fn tuned(o: &[f64], near: f64, wide: f64) -> f64 {
    let (mut p, mut span) = (near, wide);
    for _ in 0..4 {
        p = (0..13).map(|k| p - span + span * k as f64 / 6.0).map(|q| (best(o, q, 32).0, q)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(p, |x| x.1);
        span /= 4.0;
    }
    p
}

pub fn find(x: &[f64], tempo: Option<f64>) -> Seen {
    let long = x.len() as f64 / RATE;
    if long < 6.0 {
        return Err(format!("only {long:.1} s of it can be heard, too little to be sure of a beat"));
    }
    let (o, low, top) = rises(x);
    let base = o.iter().sum::<f64>() / o.len() as f64;
    if base <= 1e-9 {
        return Err("it is silent".into());
    }
    if top < 0.15 {
        return Err("it is one steady sound: nothing in it begins anew".into());
    }
    let near = |p: f64, by: f64| (-0.5 * ((p * STEP / 0.5).log2() / by).powi(2)).exp();
    let mut p = match tempo {
        Some(t) => {
            let p = 60.0 / t / STEP;
            tuned(&o, p, p * 0.03)
        }
        None => {
            let a: Vec<f64> = o.iter().map(|v| v - base).collect();
            let lags: Vec<f64> = (0..=(1.12 / STEP) as usize).map(|l| a.iter().zip(&a[l..]).map(|(x, y)| x * y).sum::<f64>() / (a.len() - l) as f64).collect();
            let mut tops: Vec<usize> = ((0.3 / STEP) as usize..(1.1 / STEP) as usize).filter(|l| lags[*l] >= lags[*l - 1] && lags[*l] > lags[*l + 1] && lags[*l] > 0.0).collect();
            tops.sort_by(|a, b| (lags[*b] * near(*b as f64, 1.0)).total_cmp(&(lags[*a] * near(*a as f64, 1.0))));
            tops.truncate(8);
            tops.into_iter().map(|l| tuned(&o, l as f64, 1.5)).map(|p| ((best(&o, p, 96).0 - base) * near(p, 0.9), p)).max_by(|a, b| a.0.total_cmp(&b.0)).ok_or("nothing in it comes back in even steps")?.1
        }
    };
    let (mut score, mut first) = best(&o, p, 96);
    let parts = |p: f64, first: f64| (comb(&o, p, first, 2, 0), comb(&o, p, first, 2, 1));
    if tempo.is_none() && 60.0 / (p * STEP) > 140.0 {
        let (a, b) = parts(p, first);
        let even = a.min(b) / a.max(b);
        if even < 0.66 {
            first += if b > a { p } else { 0.0 };
            p *= 2.0;
            score = a.max(b);
        } else if even < 0.85 {
            let t = 60.0 / (p * STEP);
            return Err(format!("it can be counted at {t:.0} or at {:.0} beats a minute. Say which: tempo=\"{t:.0}\" or tempo=\"{:.0}\" on the <audio>", t / 2.0, t / 2.0));
        }
    }
    let t = 60.0 / (p * STEP);
    if score < base * 2.5 {
        return Err(format!("no beat stands out (the best guess, {t:.0} beats a minute, is only {:.1} times as strong as the rest)", score / base));
    }
    let mid = comb(&o, p, first + p / 2.0, 1, 0) / score;
    if tempo.is_none() && t < 80.0 && mid > 0.6 {
        return Err(format!("it can be counted at {t:.0} or at {:.0} beats a minute. Say which: tempo=\"{t:.0}\" or tempo=\"{:.0}\" on the <audio>", t * 2.0, t * 2.0));
    }
    if mid > 0.7 {
        let (here, there) = (comb(&low, p, first, 1, 0), comb(&low, p, first + p / 2.0, 1, 0));
        if there > here * 1.5 {
            first = (first + p / 2.0) % p;
        } else if mid > 0.85 && here < there * 1.5 {
            if tempo.is_some() || t > 95.0 {
                return Err(format!("the tempo is {t:.0} beats a minute, but the notes between the beats are as strong as the beats, so which of them is the beat is not certain"));
            }
            p /= 2.0;
            first %= p;
        }
    }
    let t = 60.0 / (p * STEP);
    let n = ((o.len() as f64 - 1.0 - first) / p) as usize + 1;
    let most = ((8.0 / (p * STEP)).round() as usize).max(6);
    let reach = (p / 4.0) as i64;
    let mut lost = 0;
    let mut off: Vec<f64> = (0..n.saturating_sub(most).max(1)).step_by((most / 2).max(1)).map(|i| {
        let sum = |k: i64| (i..(i + most).min(n)).map(|b| value(&o, first + b as f64 * p + k as f64)).sum::<f64>();
        let close = (-5..=5).map(sum).fold(0.0, f64::max);
        lost += usize::from(close / ((i + most).min(n) - i) as f64 <= score * 0.45);
        let top = (-reach..=reach).map(|k| (sum(k), k)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.abs().cmp(&a.1.abs())));
        top.filter(|x| x.1.abs() <= 5 || x.0 > close * 1.3).map_or(0.0, |x| x.1 as f64 * STEP)
    }).collect();
    if lost * 3 > off.len() {
        return Err(format!("near {t:.0} beats a minute, but {:.0}% of it does not keep to that", lost as f64 / off.len() as f64 * 100.0));
    }
    off.sort_by(f64::total_cmp);
    let middle = off[off.len() / 2];
    let mut away: Vec<f64> = off.iter().map(|v| (v - middle).abs()).collect();
    away.sort_by(f64::total_cmp);
    let loose = away[(away.len() - 1) * 9 / 10];
    if loose > 0.022 {
        return Err(format!("its tempo changes: near {t:.0} beats a minute, but parts of it lie {:.0} ms off", loose * 1000.0));
    }
    let hit = (0..n).filter(|k| { let c = first + *k as f64 * p; (-10..=10).map(|d| value(&o, c + f64::from(d))).fold(0.0, f64::max) > base * 2.0 }).count() as f64 / n as f64;
    if hit < 0.6 {
        return Err(format!("near {t:.0} beats a minute, but something is heard on only {:.0}% of the beats", hit * 100.0));
    }
    let shift = 0.006;
    let first = (first * STEP + shift).rem_euclid(p * STEP);
    Ok(Pulse { period: p * STEP, first: if p * STEP - first < 0.015 { 0.0 } else { first }, loose })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(tempo: f64, long: f64, first: f64, bend: f64, hits: impl Fn(usize) -> Vec<(f64, f64, f64)>) -> Vec<f64> {
        let mut x = vec![0.0; (long * RATE) as usize];
        let (mut t, mut i) = (first, 0);
        while t < long {
            for (at, tone, loud) in hits(i) {
                let from = ((t + at * 60.0 / tempo) * RATE) as usize;
                for k in 0..(0.12 * RATE) as usize {
                    if let Some(s) = x.get_mut(from + k) {
                        let s0 = k as f64 / RATE;
                        *s += loud * (2.0 * PI * tone * s0).sin() * (-s0 * 30.0).exp();
                    }
                }
            }
            t += 60.0 / tempo * (1.0 + bend * (t / 5.0).sin());
            i += 1;
        }
        x
    }

    fn right(p: &Pulse, tempo: f64, first: f64) -> bool {
        (p.tempo() - tempo).abs() < 0.15 && ((p.first - first + p.period / 2.0).rem_euclid(p.period) - p.period / 2.0).abs() < 0.015
    }

    #[test]
    fn a_click_is_found_at_every_tempo() {
        for tempo in [62.0, 75.0, 90.0, 100.0, 120.0, 128.0, 140.0, 174.0] {
            let p = find(&play(tempo, 30.0, 0.3, 0.0, |_| vec![(0.0, 1000.0, 0.8)]), None).unwrap();
            assert!(right(&p, tempo, 0.3), "{tempo}: {p:?}");
        }
    }

    #[test]
    fn drums_are_counted_on_the_beat_and_not_between() {
        let house = |_| vec![(0.0, 60.0, 0.9), (0.5, 3000.0, 0.5)];
        let rock = |i: usize| vec![(0.0, if i.is_multiple_of(2) { 60.0 } else { 400.0 }, 0.9), (0.0, 3500.0, 0.2), (0.5, 3500.0, 0.2)];
        for tempo in [96.0, 110.0, 125.0] {
            for (name, x) in [("house", play(tempo, 40.0, 0.3, 0.0, house)), ("rock", play(tempo, 40.0, 0.3, 0.0, rock))] {
                let p = find(&x, None).unwrap_or_else(|m| panic!("{name} {tempo}: {m}"));
                assert!(right(&p, tempo, 0.3), "{name} {tempo}: {p:?}");
            }
        }
    }

    #[test]
    fn what_is_not_certain_is_refused() {
        let noise: Vec<f64> = (0..(30.0 * RATE) as u64).map(|i| (crate::film::hash(&i.to_le_bytes()) % 2000) as f64 / 10000.0 - 0.1).collect();
        assert!(find(&noise, None).is_err());
        assert!(find(&vec![0.0; 200000], None).unwrap_err().contains("silent"));
        let tone: Vec<f64> = (0..220000).map(|i| 0.1 * (i as f64 * 0.513).sin()).collect();
        assert!(find(&tone, None).unwrap_err().contains("steady sound"));
        assert!(find(&noise[..20000], None).unwrap_err().contains("too little"));
        let bent = find(&play(110.0, 60.0, 0.3, 0.06, |_| vec![(0.0, 800.0, 0.8)]), None);
        assert!(bent.is_err(), "{bent:?}");
        let both = play(150.0, 40.0, 0.3, 0.0, |i| vec![(0.0, 500.0, if i.is_multiple_of(2) { 0.8 } else { 0.3 }), (0.5, 3500.0, 0.05)]);
        let slow = find(&both, Some(75.0)).unwrap();
        let fast = find(&both, Some(150.0)).unwrap();
        assert!(right(&slow, 75.0, 0.3) && right(&fast, 150.0, 0.3), "{slow:?} {fast:?}");
    }

    #[test]
    fn beats_are_read_and_counted() {
        assert!(said("beat the clock").is_none() && said("2s").is_none() && said("beats 3").is_none());
        GRID.set(Some(Grid { times: vec![0.2, 0.7, 1.2], period: 0.5 }));
        assert_eq!(seconds("beat 1"), Some(Ok(0.2)));
        assert!((seconds("beat 2.5").unwrap().unwrap() - 0.95).abs() < 1e-9 && (seconds("beat 5").unwrap().unwrap() - 2.2).abs() < 1e-9);
        assert_eq!(seconds("2 bars"), Some(Ok(4.0)));
        GRID.set(None);
        assert!(seconds("beat 1").unwrap().is_err());
        let s = Song { start: 1.0, end: 4.0, turn: Some(1.6), ..Song::default() };
        let all = s.beats(&Pulse { period: 0.5, first: 0.1, loose: 0.0 }, 9.0);
        assert!(all.iter().zip([1.1, 1.6, 2.1, 2.7, 3.2, 3.7]).all(|(a, b)| (a - b).abs() < 1e-9) && all.len() == 6, "{all:?}");
    }
}
