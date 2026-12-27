use crate::film::{Film, Kind};

#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    marks: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq)]
struct Mark {
    t: f64,
    speed: f64,
    far: f64,
}

pub const MOST: f64 = 8.0;
const LIKE: &str = "speed=\"1 0s, 3 1s\": the speed, then the second at which it is reached, counted from the start of the clip";

impl Ramp {
    pub fn plain(speed: f64) -> Ramp {
        Ramp { marks: vec![Mark { t: 0.0, speed, far: 0.0 }] }
    }

    pub fn read(v: &str) -> Result<Ramp, String> {
        let bad = |why: String| format!("speed=\"{v}\": {why}. Write {LIKE}");
        if let Ok(n) = v.trim().parse::<f64>() {
            return if (0.1..=MOST).contains(&n) { Ok(Ramp::plain(n)) } else { Err(format!("speed must be a number from 0.1 to {MOST}, or change over time, like {LIKE}")) };
        }
        let mut said: Vec<(f64, f64)> = vec![];
        for (k, one) in v.split(',').enumerate() {
            let words: Vec<&str> = one.split_whitespace().collect();
            let (speed, when) = match words[..] {
                [speed] if k == 0 => (speed, None),
                [speed, when] => (speed, Some(when)),
                [speed] => return Err(bad(format!("\"{speed}\" has no second"))),
                [] => return Err(bad("a part between the commas is empty".into())),
                _ => return Err(bad(format!("\"{}\" holds more than one speed and one second, put a comma between the points", one.trim()))),
            };
            let speed = speed.parse::<f64>().ok().filter(|n| (0.0..=MOST).contains(n)).ok_or_else(|| bad(format!("\"{speed}\" is not a speed from 0 (the picture stands still) to {MOST}")))?;
            let t = match when {
                None => 0.0,
                Some(w) => second(w).ok_or_else(|| bad(format!("\"{w}\" is not a time in seconds")))?,
            };
            if let Some(l) = said.last().filter(|l| t < l.0) {
                return Err(bad(format!("{t} s comes after {} s, the points go forward in time", l.0)));
            }
            said.push((t, speed));
        }
        if said[0].0 > 0.0 {
            said.insert(0, (0.0, said[0].1));
        }
        let mut marks: Vec<Mark> = vec![];
        for (t, speed) in said {
            let far = marks.last().map_or(0.0, |l| l.far + (t - l.t) * (l.speed + speed) / 2.0);
            marks.push(Mark { t, speed, far });
        }
        Ok(Ramp { marks })
    }

    pub fn changes(&self) -> bool {
        self.marks.iter().any(|m| m.speed != self.marks[0].speed)
    }

    pub fn even(&self) -> bool {
        !self.changes() && self.marks[0].speed == 1.0
    }

    pub fn slowest(&self) -> f64 {
        self.marks.iter().map(|m| m.speed).fold(f64::MAX, f64::min)
    }

    pub fn told(&self, from: f64) -> String {
        self.marks.iter().map(|m| format!("{} at {:.2} s", m.speed, from + m.t)).collect::<Vec<_>>().join(", ")
    }

    pub fn marks(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.marks.iter().map(|m| (m.t, m.speed))
    }

    fn part(&self, t: f64) -> (&Mark, Option<&Mark>) {
        let k = self.marks.partition_point(|m| m.t <= t).max(1);
        (&self.marks[k - 1], self.marks.get(k))
    }

    pub fn at(&self, t: f64) -> f64 {
        let (a, b) = self.part(t);
        let Some(b) = b else { return a.speed };
        let u = ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
        a.speed + (b.speed - a.speed) * u * u * (3.0 - 2.0 * u)
    }

    pub fn place(&self, t: f64) -> f64 {
        let (a, b) = self.part(t);
        let Some(b) = b else { return if a.t == 0.0 { a.far + t * a.speed } else { a.far + (t - a.t) * a.speed } };
        let long = b.t - a.t;
        let u = ((t - a.t) / long).clamp(0.0, 1.0);
        (a.far + long * (a.speed * u + (b.speed - a.speed) * u * u * u * (1.0 - u / 2.0))).clamp(a.far, b.far)
    }

    pub fn when(&self, place: f64) -> Option<f64> {
        let k = self.marks.partition_point(|m| m.far < place).max(1);
        let a = &self.marks[k - 1];
        let Some(b) = self.marks.get(k) else {
            return if place <= a.far { Some(a.t) } else { (a.speed > 0.0).then(|| a.t + (place - a.far) / a.speed) };
        };
        let (mut low, mut high) = (a.t, b.t);
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            if self.place(mid) < place { low = mid } else { high = mid }
        }
        Some(high)
    }
}

const RATE: f64 = 48000.0;
const HOP: usize = 960;
const SEEK: i64 = 480;
const QUIET: f64 = 0.1;

#[derive(Default)]
struct Tape {
    from: usize,
    held: Vec<[f32; 2]>,
}

impl Tape {
    fn reach(&mut self, from: i64, to: i64, read: &mut dyn FnMut(usize) -> [f32; 2]) {
        let from = from.max(0) as usize;
        while self.from + self.held.len() < to.max(0) as usize {
            let k = self.from + self.held.len();
            self.held.push(read(k));
        }
        if from > self.from + 48000 {
            self.held.drain(..(from - self.from).min(self.held.len()));
            self.from = from;
        }
    }

    fn at(&self, k: i64) -> [f32; 2] {
        usize::try_from(k).ok().and_then(|k| self.held.get(k.checked_sub(self.from)?)).copied().unwrap_or([0.0; 2])
    }

    fn alike(&self, a: i64, b: i64, step: usize) -> f64 {
        let (mut both, mut own) = (0.0, 1e-9);
        for i in (0..HOP as i64).step_by(step) {
            let (x, y) = (self.at(a + i), self.at(b + i));
            let (x, y) = ((x[0] + x[1]) as f64, (y[0] + y[1]) as f64);
            both += x * y;
            own += x * x;
        }
        both / own.sqrt()
    }
}

pub struct Paced {
    ramp: Ramp,
    long: usize,
    tape: Tape,
    grain: usize,
    over: Vec<[f32; 2]>,
    picks: Vec<i64>,
}

impl Paced {
    pub fn new(ramp: &Ramp, long: usize) -> Paced {
        Paced { ramp: ramp.clone(), long, tape: Tape::default(), grain: 0, over: vec![[0.0; 2]; HOP], picks: vec![] }
    }

    pub fn rest(&mut self) {
        (self.tape, self.grain, self.over) = (Tape::default(), 0, vec![[0.0; 2]; HOP]);
    }

    fn pick(&self, want: i64, next: Option<i64>) -> i64 {
        let Some(n) = next.filter(|n| *n != want) else { return want };
        let best = |all: &mut dyn Iterator<Item = i64>, step: usize| all.map(|c| (self.tape.alike(c, n, step), c)).max_by(|a, b| a.0.total_cmp(&b.0).then((b.1 - want).abs().cmp(&(a.1 - want).abs()))).map_or(want, |x| x.1);
        let near = best(&mut (want - SEEK..=want + SEEK).step_by(4), 4);
        best(&mut ((near - 4).max(want - SEEK)..=(near + 4).min(want + SEEK)).chain((n - want).abs().le(&SEEK).then_some(n)), 1)
    }

    pub fn next(&mut self, read: &mut dyn FnMut(usize) -> [f32; 2]) -> Vec<[f32; 2]> {
        let hop = HOP as i64;
        while self.grain <= self.long.div_ceil(HOP) {
            let m = self.grain;
            let want = (self.ramp.place((m * HOP) as f64 / RATE) * RATE).round() as i64 - hop;
            let next = m.checked_sub(1).map(|k| self.picks[k] + hop);
            self.tape.reach((want - SEEK).min(next.unwrap_or(want)), (want + SEEK).max(next.unwrap_or(want)) + 2 * hop, read);
            if self.picks.len() == m {
                self.picks.push(self.pick(want, next));
            }
            let from = self.picks[m];
            let mut out = std::mem::replace(&mut self.over, vec![[0.0; 2]; HOP]);
            for i in 0..2 * HOP {
                let o = if i < HOP { &mut out[i] } else { &mut self.over[i - HOP] };
                let k = 0.5 - 0.5 * (std::f64::consts::PI * (i as f64 + 0.5) / HOP as f64).cos();
                let s = self.tape.at(from + i as i64);
                (o[0], o[1]) = (o[0] + s[0] * k as f32, o[1] + s[1] * k as f32);
            }
            self.grain += 1;
            let Some(first) = m.checked_sub(1).map(|k| k * HOP) else { continue };
            out.truncate(self.long - first);
            for (k, s) in out.iter_mut().enumerate() {
                let g = (self.ramp.at((first + k) as f64 / RATE) / QUIET).min(1.0) as f32;
                if g < 1.0 {
                    (s[0], s[1]) = (s[0] * g, s[1] * g);
                }
            }
            return out;
        }
        vec![]
    }
}

pub fn tell(film: &Film) -> String {
    let mut out = String::new();
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(c) = &n.kind else { continue };
            let Some(x) = c.shot.as_ref().filter(|_| c.speed.changes()) else { continue };
            let (from, to) = (x.shown.0.max(c.start), x.shown.1.min(s.dur));
            let into = |t: f64| x.skip + c.speed.place((t - c.start).max(0.0));
            let marks: Vec<(f64, f64)> = c.speed.marks().map(|m| (c.start + m.0, m.1)).chain([(f64::MAX, c.speed.at(f64::MAX))]).collect();
            for w in marks.windows(2) {
                let (a, b) = (w[0].0.max(from), w[1].0.min(to));
                if b - a < 1e-6 {
                    continue;
                }
                let v = |t: f64| (c.speed.at(t - c.start) * 100.0).round() / 100.0;
                let how = if w[0].1 == w[1].1 && w[0].1 == 0.0 {
                    format!("stands still at {:.2} s of the file", into(a))
                } else {
                    let pace = match w[1].1.total_cmp(&w[0].1) {
                        std::cmp::Ordering::Greater => format!("speeds up from {} to {}", v(a), v(b - 1e-9)),
                        std::cmp::Ordering::Less => format!("slows down from {} to {}", v(a), v(b - 1e-9)),
                        _ => format!("plays at speed {}", w[0].1),
                    };
                    format!("{pace}, {:.2} to {:.2} s of the file{}", into(a), into(b), if c.repeat { ", again from the start when it ends" } else { "" })
                };
                out += &format!("  {:.2} to {:.2} s  {} \"{}\" {how}\n", s.start + a, s.start + b, n.label, x.name);
            }
            let slow = c.speed.slowest().max(QUIET);
            if let Some(r) = x.rate.filter(|r| r * slow < 11.9) {
                out += &format!("  At its slowest each picture of \"{}\" stays for {:.2} s, seen as small jumps: the file has {r:.0} pictures a second. Stay at speed {:.1} or above, or film with more pictures a second\n", x.name, 1.0 / r / slow, (12.0 / r * 10.0).ceil() / 10.0);
            }
        }
    }
    if out.is_empty() { out } else { format!("\nClips that change their speed:\n{out}") }
}

fn second(w: &str) -> Option<f64> {
    let n = match w.strip_suffix("ms") {
        Some(n) => n.parse::<f64>().ok()? / 1000.0,
        None => w.strip_suffix('s')?.parse().ok()?,
    };
    (n.is_finite() && n >= 0.0).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_speed_is_the_same_number_as_before() {
        for speed in [0.1, 0.7, 1.0, 1.4, 3.3, 8.0] {
            let r = Ramp::read(&speed.to_string()).unwrap();
            for k in 0..2000 {
                let t = k as f64 / 29.97;
                assert_eq!((r.place(t) * 30.0).to_bits(), (t * speed * 30.0).to_bits());
                assert_eq!((2.0 + r.when(t).unwrap()).to_bits(), (2.0 + t / speed).to_bits());
            }
        }
    }

    #[test]
    fn the_place_is_the_sum_of_the_speed_and_never_goes_back() {
        for v in ["1 0s, 3 1s", "1, 0.2 800ms, 0.2 2s, 4 2.5s", "2 0.5s, 0 1s, 0 2s, 1 2s, 8 4s", "0 0s, 1 1s"] {
            let r = Ramp::read(v).unwrap();
            let (step, mut sum, mut last) = (1e-4, 0.0, 0.0);
            for k in 0..50_000 {
                let t = k as f64 * step;
                let now = r.place(t);
                assert!(now >= last && (now - sum).abs() < 2e-3, "{v} at {t}: {now}, summed {sum}");
                (last, sum) = (now, sum + r.at(t + step / 2.0) * step);
            }
        }
        let r = Ramp::read("1 0s, 3 1s").unwrap();
        assert!((r.place(0.5) - 0.6875).abs() < 1e-12 && r.place(1.0) == 2.0 && r.place(2.0) == 5.0);
    }

    #[test]
    fn a_place_in_the_clip_is_found_again_on_the_screen() {
        let r = Ramp::read("1 0s, 0.2 1s, 0.2 2s, 3 3s").unwrap();
        for k in 0..100 {
            let p = k as f64 * 0.07;
            assert!((r.place(r.when(p).unwrap()) - p).abs() < 1e-9);
        }
        let still = Ramp::read("1 0s, 0 1s").unwrap();
        assert!(still.when(0.5).is_some() && still.when(0.6).is_none());
    }

    #[test]
    fn a_ramp_that_is_not_clear_says_how_to_write_it() {
        for (v, why) in [("fast", "\"fast\" is not a speed"), ("1 0s 3 1s", "put a comma"), ("1 0s, 3", "\"3\" has no second"), ("1 0s, 9 1s", "\"9\" is not a speed from 0"), ("1 0s, -1 1s", "\"-1\" is not a speed"), ("1 1s, 3 0.5s", "go forward"), ("0s 1, 1s 3", "\"0s\" is not a speed"), ("1 0s,", "is empty"), ("1 0s, 3 1", "\"1\" is not a time"), ("9", "from 0.1 to 8")] {
            let m = Ramp::read(v).unwrap_err();
            assert!(m.contains(why) && m.contains("speed=\"1 0s, 3 1s\""), "{v}: {m}");
        }
    }

    fn at_once(ramp: &Ramp, long: usize, mut read: impl FnMut(usize) -> [f32; 2]) -> Vec<[f32; 2]> {
        let mut tape = Tape::default();
        let mut out = vec![[0f32; 2]; long];
        let hop = HOP as i64;
        let mut last: Option<i64> = None;
        for m in 0..=long.div_ceil(HOP) {
            let want = (ramp.place((m * HOP) as f64 / RATE) * RATE).round() as i64 - hop;
            let next = last.map(|l| l + hop);
            tape.reach((want - SEEK).min(next.unwrap_or(want)), (want + SEEK).max(next.unwrap_or(want)) + 2 * hop, &mut read);
            let from = match next {
                None => want,
                Some(n) if n == want => want,
                Some(n) => {
                    let best = |all: &mut dyn Iterator<Item = i64>, step: usize| all.map(|c| (tape.alike(c, n, step), c)).max_by(|a, b| a.0.total_cmp(&b.0).then((b.1 - want).abs().cmp(&(a.1 - want).abs()))).map_or(want, |x| x.1);
                    let near = best(&mut (want - SEEK..=want + SEEK).step_by(4), 4);
                    best(&mut ((near - 4).max(want - SEEK)..=(near + 4).min(want + SEEK)).chain((n - want).abs().le(&SEEK).then_some(n)), 1)
                }
            };
            let start = (m * HOP) as i64 - hop;
            for i in 0..2 * hop {
                let Some(o) = usize::try_from(start + i).ok().and_then(|k| out.get_mut(k)) else { continue };
                let k = 0.5 - 0.5 * (std::f64::consts::PI * (i as f64 + 0.5) / HOP as f64).cos();
                let s = tape.at(from + i);
                (o[0], o[1]) = (o[0] + s[0] * k as f32, o[1] + s[1] * k as f32);
            }
            last = Some(from);
        }
        for (k, s) in out.iter_mut().enumerate() {
            let g = (ramp.at(k as f64 / RATE) / QUIET).min(1.0) as f32;
            if g < 1.0 {
                (s[0], s[1]) = (s[0] * g, s[1] * g);
            }
        }
        out
    }

    #[test]
    fn a_changed_speed_sounds_the_same_in_blocks_as_at_once() {
        let mut seed = 7u32;
        let source: Vec<[f32; 2]> = (0..9 * 48000)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let (t, n) = (i as f32 / 48000.0, seed as f32 / u32::MAX as f32 - 0.5);
                [(t * 1382.0 * (1.0 + t * 0.1)).sin() * 0.4 + n * 0.1, (t * 911.0).sin() * 0.3 - n * 0.2]
            })
            .collect();
        for (v, long) in [("1.7", 200_000), ("0.5", 200_000), ("1 0s, 3 1s", 199_681), ("2 0.5s, 0 1s, 0 2s, 1 3s, 8 4s", 240_000), ("0 0s, 1 1s", 96_960), ("3", 1), ("3", 0), ("1", 5000)] {
            let ramp = Ramp::read(v).unwrap();
            for round in [usize::MAX, 70_001] {
                let mut read = |k: usize| source.get(k % round).copied().unwrap_or([0.0; 2]);
                let want = at_once(&ramp, long, &mut read);
                let mut paced = Paced::new(&ramp, long);
                for turn in 0..2 {
                    let mut out: Vec<[f32; 2]> = vec![];
                    loop {
                        let got = paced.next(&mut read);
                        if got.is_empty() {
                            break;
                        }
                        assert!(got.len() <= HOP && paced.tape.held.len() < 5 * 48000);
                        out.extend(got);
                    }
                    let bits = |x: &[[f32; 2]]| x.iter().flatten().map(|v| v.to_bits()).collect::<Vec<_>>();
                    assert!(out.len() == long && bits(&out) == bits(&want), "{v}, {long} samples, turn {turn}");
                    paced.rest();
                }
            }
        }
    }
}
