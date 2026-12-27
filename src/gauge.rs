use crate::sound::{MEDIA, RATE, Reel, Weigher};
use std::{f64::consts::PI, path::Path, process::Command};

pub type Pair = [f32; 2];

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
}

pub fn lufs(energy: f64) -> f64 {
    if energy <= 1e-12 { f64::NEG_INFINITY } else { -0.691 + 10.0 * energy.log10() }
}

pub fn show(v: f64) -> String {
    if v.is_finite() { format!("{v:.1}") } else { "-inf".into() }
}

pub struct Crest {
    step: usize,
    now: f32,
    count: usize,
    out: Vec<f32>,
}

impl Crest {
    pub fn new(step: usize) -> Crest {
        Crest { step, now: 0.0, count: 0, out: vec![] }
    }

    pub fn feed(&mut self, data: &[Pair]) {
        for s in data {
            self.now = self.now.max(s[0].abs()).max(s[1].abs());
            self.count += 1;
            if self.count == self.step {
                self.out.push(self.now);
                (self.now, self.count) = (0.0, 0);
            }
        }
    }

    pub fn done(mut self) -> Vec<f32> {
        if self.count > 0 {
            self.out.push(self.now);
        }
        self.out
    }
}

pub fn mean(e: &[f32]) -> f64 {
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

pub fn tall(data: &[Pair], i: usize, side: usize, floor: f32) -> f32 {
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

pub struct Peak {
    held: Vec<Pair>,
    from: usize,
    next: usize,
    plain: f32,
    best: Vec<(f32, f32, usize)>,
}

pub const BEFORE: usize = 11;
pub const AFTER: usize = 12;

impl Peak {
    pub fn new() -> Peak {
        Peak { held: vec![], from: 0, next: 0, plain: 0.0, best: vec![] }
    }

    pub fn feed(&mut self, data: &[Pair], last: bool) {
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

    pub fn done(mut self) -> (f64, f64) {
        self.feed(&[], true);
        let live = self.best.iter().filter(|b| b.0 >= self.plain * 0.6);
        let best = live.fold((self.plain, usize::MAX), |a, b| if b.1 > a.0 || b.1 == a.0 && b.2 < a.1 { (b.1, b.2) } else { a });
        (db(best.0 as f64), if best.1 == usize::MAX { 0.0 } else { best.1 as f64 / RATE })
    }
}

pub struct Gauge {
    weigh: Weigher,
    peak: Peak,
    rest: Vec<u8>,
}

impl Gauge {
    pub fn new(mono: bool) -> Gauge {
        Gauge { weigh: Weigher::new(mono), peak: Peak::new(), rest: vec![] }
    }

    pub fn feed(&mut self, data: &[Pair]) {
        self.weigh.feed(data);
        self.peak.feed(data, false);
    }

    pub fn done(self) -> (f64, f64) {
        (loudness(&self.weigh.done()), self.peak.done().0)
    }
}

impl std::io::Write for Gauge {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.rest.extend(bytes);
        let data: Vec<Pair> = self.rest.as_chunks::<8>().0.iter().map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]).collect();
        self.rest.drain(..data.len() * 8);
        self.feed(&data);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn gauged(path: &Path) -> Result<(f64, f64), String> {
    let mono = probe(path, "a:0", "stream=channels").as_deref() == Some("1");
    let mut meter = Gauge::new(mono);
    Reel::new(path, mono).play(|data| meter.feed(data))?;
    Ok(meter.done())
}

pub fn probe(path: &Path, stream: &str, what: &str) -> Option<String> {
    let o = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-select_streams", stream, "-show_entries", what, "-of", "csv=p=0"]).arg(path).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.trim().trim_end_matches(',').to_string()).filter(|l| !l.is_empty())
}
