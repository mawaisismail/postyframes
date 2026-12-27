use crate::exact;
use crate::film::{Film, Kind};
use crate::style::Ease;

type V = [f64; 3];

pub const RATE: f64 = 120.0;
const FINE: usize = 1600;
const MOST: usize = 1500;

#[derive(Clone, Debug)]
pub struct Stop {
    pub at: V,
    pub when: Option<f64>,
    pub said: usize,
}

#[derive(Debug)]
pub struct Ask {
    pub stops: Vec<Stop>,
    pub at: f64,
    pub time: Option<f64>,
    pub ease: Option<Ease>,
    pub again: bool,
}

#[derive(Debug)]
pub struct Ride {
    pub name: String,
    pub at: f64,
    pub time: f64,
    again: bool,
    track: Vec<(V, f64, f64)>,
    pub far: f64,
    pub top: (f64, f64),
    pub tight: Option<(f64, f64)>,
    pub rests: Vec<(f64, f64)>,
    pub unsure: bool,
    pub pull: f64,
    side: Vec<f64>,
    pub hard: (f64, f64, f64, f64),
    pub stops: Vec<Mark>,
    pub timed: bool,
    pub ground: bool,
    pub lean: f64,
    pub lie: std::sync::OnceLock<Lie>,
}

#[derive(Debug)]
pub struct Lie {
    pub lift: Vec<f64>,
    pub pitch: Vec<f64>,
    pub roll: Vec<f64>,
    pub airs: Vec<(f64, f64, f64)>,
    pub bare: Option<(f64, f64)>,
    pub rise: (f64, f64),
    pub field: std::sync::Arc<crate::world::Field>,
    pub trod: Vec<usize>,
}

#[derive(Debug)]
pub struct Mark {
    pub said: usize,
    pub at: V,
    pub far: f64,
}

pub const GRIP: f64 = 0.8;

struct Line {
    at: Vec<V>,
    way: Vec<V>,
    bend: Vec<f64>,
    long: f64,
    knots: Vec<usize>,
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: V, k: f64) -> V {
    a.map(|v| v * k)
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn slope(a: V, b: V, c: V) -> V {
    let (d, e) = (len(sub(b, a)).sqrt(), len(sub(c, b)).sqrt());
    if d < 1e-6 || e < 1e-6 {
        return [0.0; 3];
    }
    let (p, q) = (sub(b, a), sub(c, b));
    let half = ((1.0 + dot(p, q) / (len(p) * len(q))) / 2.0).max(0.0).sqrt();
    mul(add(sub(mul(p, 1.0 / d), mul(sub(c, a), 1.0 / (d + e))), mul(q, 1.0 / e)), 1.0 / half.max(0.3))
}

fn legs(p: &[V], before: Option<V>, after: Option<V>) -> Vec<[V; 4]> {
    let last = p.len() - 1;
    let inner = |i: usize| -> Option<V> {
        let a = if i == 0 { before } else { Some(p[i - 1]) };
        let c = if i == last { after } else { Some(p[i + 1]) };
        Some(slope(a?, p[i], c?))
    };
    (0..last).map(|i| {
        let (a, b) = (p[i], p[i + 1]);
        let d = len(sub(b, a)).sqrt().max(1e-9);
        let whole = mul(sub(b, a), 1.0 / d);
        let (m, n) = (inner(i), inner(i + 1));
        let free = |other: V| sub(mul(whole, 1.5), mul(other, 0.5));
        let (m, n) = match (m, n) {
            (Some(m), Some(n)) => (m, n),
            (None, Some(n)) => (free(n), n),
            (Some(m), None) => (m, free(m)),
            _ => (whole, whole),
        };
        let turn = (dot(m, n) / (len(m) * len(n)).max(1e-12)).clamp(-1.0, 1.0);
        let reach = d / 3.0 * 2.0 / (1.0 + ((1.0 + turn) / 2.0).sqrt());
        [a, add(a, mul(m, reach)), sub(b, mul(n, reach)), b]
    }).collect()
}

fn line(legs: &[[V; 4]]) -> Line {
    let part = (6000 / legs.len()).clamp(16, 240);
    let mut raw: Vec<(f64, V, V, f64)> = vec![];
    let mut ends = vec![0.0];
    let mut far = 0.0;
    for [a, b, c, d] in legs {
        for k in 0..=part {
            let u = k as f64 / part as f64;
            let v = 1.0 - u;
            let at = add(add(mul(*a, v * v * v), mul(*b, 3.0 * v * v * u)), add(mul(*c, 3.0 * v * u * u), mul(*d, u * u * u)));
            let one = add(add(mul(sub(*b, *a), 3.0 * v * v), mul(sub(*c, *b), 6.0 * v * u)), mul(sub(*d, *c), 3.0 * u * u));
            let two = add(mul(add(sub(*c, mul(*b, 2.0)), *a), 6.0 * v), mul(add(sub(*d, mul(*c, 2.0)), *b), 6.0 * u));
            let fast = len(one);
            if let Some(l) = raw.last() {
                far += len(sub(at, l.1));
            }
            let way = if fast > 1e-9 { mul(one, 1.0 / fast) } else { raw.last().map_or([0.0; 3], |l| l.2) };
            let bend = if fast > 1e-9 { len(cross(one, two)) / (fast * fast * fast) } else { 0.0 };
            raw.push((far, at, way, bend));
        }
        ends.push(far);
    }
    let mut out = Line { at: vec![], way: vec![], bend: vec![], long: far, knots: vec![] };
    for i in 0..=FINE {
        let s = far * i as f64 / FINE as f64;
        let k = raw.partition_point(|r| r.0 < s).clamp(1, raw.len() - 1);
        let (a, b) = (&raw[k - 1], &raw[k]);
        let u = if b.0 > a.0 { ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
        let mix = |p: V, q: V| add(p, mul(sub(q, p), u));
        out.at.push(mix(a.1, b.1));
        out.way.push(if dot(a.2, b.2) > 0.0 { mix(a.2, b.2) } else { b.2 });
        out.bend.push(a.3 + (b.3 - a.3) * u);
    }
    let cell = far / FINE as f64;
    for i in 0..FINE {
        let turn = len(cross(out.way[i], out.way[i + 1])) / (len(out.way[i]) * len(out.way[i + 1])).max(1e-9);
        let back = dot(out.way[i], out.way[i + 1]) < 0.0;
        let sharp = if back { 2.0 } else { turn } / cell.max(1e-12);
        if sharp > out.bend[i].max(out.bend[i + 1]) * 1.5 {
            out.bend[i] = out.bend[i].max(sharp);
            out.bend[i + 1] = out.bend[i + 1].max(sharp);
        }
    }
    out.knots = ends.iter().map(|e| ((e / far * FINE as f64).round() as usize).min(FINE)).collect();
    out
}

fn paced(l: &Line, tops: &[f64], cells: &[usize], ramp: f64, round: bool) -> Vec<f64> {
    let cell = l.long / FINE as f64;
    let top = |i: usize| tops[cells[i.min(FINE - 1)]];
    let mut v: Vec<f64> = (0..=FINE).map(|i| {
        let t = top(i).min(top(i.saturating_sub(1)));
        t.min((1.4 * t / ramp / l.bend[i].max(1e-9)).sqrt()).max(t * 0.02)
    }).collect();
    let turns = if round { 2 } else { 1 };
    if !round {
        (v[0], v[FINE]) = (0.0, 0.0);
    }
    for _ in 0..turns {
        if round {
            v[0] = v[0].min(v[FINE]);
        }
        for i in 0..FINE {
            v[i + 1] = v[i + 1].min((v[i] * v[i] + 2.0 * top(i) / ramp * cell).sqrt());
        }
    }
    for _ in 0..turns {
        if round {
            v[FINE] = v[FINE].min(v[0]);
        }
        for i in (0..FINE).rev() {
            v[i] = v[i].min((v[i + 1] * v[i + 1] + 2.0 * top(i) / ramp * cell).sqrt());
        }
    }
    v
}

fn clock(l: &Line, times: &[(usize, f64)], round: bool) -> Vec<f64> {
    let cell = l.long / FINE as f64;
    let whole = times.last().map_or(1.0, |t| t.1);
    let ramp = (whole * 0.25).min(1.2);
    let mut cells = vec![0; FINE];
    for (j, w) in times.windows(2).enumerate() {
        cells[w[0].0..w[1].0].fill(j);
    }
    let took = |v: &[f64], j: usize| (times[j].0..times[j + 1].0).map(|i| 2.0 * cell / (v[i] + v[i + 1]).max(1e-9)).sum::<f64>();
    let mut tops: Vec<f64> = times.windows(2).map(|w| (w[1].0 - w[0].0) as f64 * cell / (w[1].1 - w[0].1)).collect();
    let rounds = if tops.len() > 1 { 8 } else { 1 };
    for _ in 0..rounds {
        for j in 0..tops.len() {
            let want = times[j + 1].1 - times[j].1;
            let (mut lo, mut hi) = (tops[j] * 1e-3, tops[j] * 1e3);
            for _ in 0..36 {
                tops[j] = (lo * hi).sqrt();
                if took(&paced(l, &tops, &cells, ramp, round), j) > want { lo = tops[j] } else { hi = tops[j] }
            }
        }
    }
    let v = paced(l, &tops, &cells, ramp, round);
    let mut out = vec![0.0];
    for j in 0..tops.len() {
        let k = (times[j + 1].1 - times[j].1) / took(&v, j);
        for i in times[j].0..times[j + 1].0 {
            out.push(out[i] + k * 2.0 * cell / (v[i] + v[i + 1]).max(1e-9));
        }
    }
    out
}

struct Run {
    line: Line,
    clock: Vec<f64>,
    from: f64,
    long: f64,
    soft: f64,
    round: bool,
    ease: Option<Ease>,
}

impl Run {
    fn raw(&self, t: f64) -> f64 {
        let all = self.clock[FINE];
        let (laps, t) = if self.round { ((t / all).floor(), t.rem_euclid(all)) } else { (0.0, t.clamp(0.0, all)) };
        let k = self.clock.partition_point(|c| *c < t).clamp(1, FINE);
        let (a, b) = (self.clock[k - 1], self.clock[k]);
        let u = if b > a { (t - a) / (b - a) } else { 0.0 };
        laps * self.line.long + (k as f64 - 1.0 + u.clamp(0.0, 1.0)) * self.line.long / FINE as f64
    }

    fn far(&self, t: f64) -> f64 {
        let t = t - self.from;
        if let Some(e) = self.ease {
            return e.at((t / self.long).min(1.0)).clamp(0.0, 1.0) * self.line.long;
        }
        if !self.round && t <= 0.0 {
            return 0.0;
        }
        if !self.round && t >= self.long {
            return self.line.long;
        }
        let shift = if self.round { 0.0 } else { self.soft / 2.0 };
        const N: usize = 12;
        let part = |k: usize| ((k as f64 + 0.5) / N as f64 - 0.5) * self.soft / 2.0;
        (0..N).flat_map(|a| (0..N).map(move |b| (a, b))).map(|(a, b)| self.raw(t - shift + part(a) + part(b))).sum::<f64>() / (N * N) as f64
    }

    fn at(&self, far: f64) -> (V, V, f64) {
        let x = (far / self.line.long).clamp(0.0, 1.0) * FINE as f64;
        let i = (x.floor() as usize).min(FINE - 1);
        let k = x - i as f64;
        let mix = |a: V, b: V| add(a, mul(sub(b, a), k));
        let (w, z) = (self.line.way[i], self.line.way[i + 1]);
        (mix(self.line.at[i], self.line.at[i + 1]), if dot(w, z) > 0.0 { mix(w, z) } else if k < 0.5 { w } else { z }, self.line.bend[i].max(self.line.bend[i + 1]))
    }
}

fn yaw(way: V, was: f64) -> f64 {
    if way[0].hypot(way[2]) < 0.02 * len(way).max(1e-9) {
        return was;
    }
    let y = exact::atan2(-way[2], way[0]).to_degrees();
    was + (y - was + 540.0).rem_euclid(360.0) - 180.0
}

fn neat(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn spot(v: V) -> String {
    v.map(neat).join(" ")
}

pub fn ride(ask: Ask, name: String, long: f64) -> Result<Ride, String> {
    let Ask { stops, at, time, ease, again } = ask;
    if stops.len() < 2 {
        return Err("a path needs two points or more, like path=\"0 0 0, 3 0 1, 5 0 1\"".into());
    }
    let last = stops.len() - 1;
    if let Some(t) = stops[0].when.filter(|t| *t != 0.0) {
        return Err(format!("path: point 1 has {}s, but the way starts there at 0 s. Give the wait to at=\"{}s\", or write point 1 twice, the second time with {0}s", neat(t), neat(at + t)));
    }
    let time = match (time, stops[last].when) {
        (Some(a), Some(b)) if (a - b).abs() > 1e-6 => return Err(format!("path: the last point is reached at {}s, but time=\"{}s\". Leave one of the two out", neat(b), neat(a))),
        (a, b) => a.or(b).unwrap_or((long - at).max(0.1)),
    };
    let mut times: Vec<Option<f64>> = stops.iter().map(|s| s.when).collect();
    (times[0], times[last]) = (Some(0.0), Some(time));
    let same = |a: &Stop, b: &Stop| len(sub(a.at, b.at)) < 1e-6;
    let mut was = (0, 0.0);
    for (i, t) in times.iter().enumerate().skip(1) {
        let Some(t) = t else { continue };
        if *t <= was.1 + 1e-6 {
            return Err(format!("path: point {} is reached at {}s, but point {} before it at {}s. The seconds count from the start of the way and must grow{}", stops[i].said, neat(*t), stops[was.0].said, neat(was.1), if i == last { ", also up to time" } else { "" }));
        }
        was = (i, *t);
    }
    if ease.is_some() && times[1..last].iter().any(Option::is_some) {
        return Err("path: seconds at a point and ease can't both set the speed. Leave ease out: the way starts and stops softly and slows in corners by itself".into());
    }
    let mut parts: Vec<(usize, usize)> = vec![];
    let mut from = 0;
    for i in 0..last {
        if !same(&stops[i], &stops[i + 1]) {
            continue;
        }
        if times[i].is_none() || times[i + 1].is_none() {
            let place = spot(stops[i].at);
            return Err(format!("path: points {} and {} are the same place, so it waits there. Give both their seconds, like \"{place} {}s, {place} {}s\"", stops[i].said, stops[i + 1].said, neat(time * 0.4), neat(time * 0.5)));
        }
        if i > from {
            parts.push((from, i));
        }
        from = i + 1;
    }
    if last > from {
        parts.push((from, last));
    }
    if parts.is_empty() {
        return Err("the path has no length: its points are all in the same place".into());
    }
    let closed = again && same(&stops[0], &stops[last]);
    let round = closed && ease.is_none() && parts.len() == 1 && parts[0] == (0, last) && last > 2;
    let near = |a: V, b: V, c: V| {
        let (p, q) = (sub(b, a), sub(c, b));
        dot(p, q) > 0.5 * len(p) * len(q)
    };
    let mut runs: Vec<Run> = vec![];
    for (n, (a, z)) in parts.iter().enumerate() {
        let p: Vec<V> = stops[*a..=*z].iter().map(|s| s.at).collect();
        let k = p.len() - 1;
        let before = if round { Some(p[k - 1]) } else { n.checked_sub(1).map(|m| stops[parts[m].1 - 1].at).filter(|q| near(*q, p[0], p[1])) };
        let after = if round { Some(p[1]) } else { parts.get(n + 1).map(|m| stops[m.0 + 1].at).filter(|q| near(p[k - 1], p[k], *q)) };
        let line = line(&legs(&p, before, after));
        let start = times[*a].unwrap_or(0.0);
        let whole = times[*z].unwrap_or(time) - start;
        let soft = if ease.is_some() { 0.0 } else { (whole * 0.15).min(0.35) };
        let cut = if round { 0.0 } else { soft };
        let mut set: Vec<(usize, f64)> = vec![(0, 0.0)];
        for j in a + 1..*z {
            if let Some(t) = times[j] {
                let (k, t) = (line.knots[j - a], (t - start - cut / 2.0).clamp(0.0, whole - cut));
                if k > set[set.len() - 1].0 && k < FINE && t > set[set.len() - 1].1 && t < whole - cut {
                    set.push((k, t));
                }
            }
        }
        set.push((FINE, whole - cut));
        let clock = if ease.is_some() { vec![] } else { clock(&line, &set, round) };
        runs.push(Run { line, clock, from: start, long: whole, soft, round, ease });
    }
    let rests: Vec<(f64, f64)> = runs.windows(2).map(|w| (w[0].from + w[0].long, w[1].from)).chain((parts[0].0 > 0).then(|| (0.0, runs[0].from))).collect();
    let steps = (time * RATE).ceil().max(1.0) as usize;
    let mut track: Vec<(V, f64, f64)> = Vec::with_capacity(steps + 1);
    let (mut gone, mut n) = (0.0, 0);
    let mut facing = yaw(runs[0].at(0.0).1, 0.0);
    let mut bends = vec![];
    for k in 0..=steps {
        let t = time * k as f64 / steps as f64;
        while n + 1 < runs.len() && t >= runs[n + 1].from {
            gone += runs[n].line.long;
            n += 1;
        }
        let r = &runs[n];
        let far = r.far(t);
        let (spot, way, bend) = r.at(if r.round { far.rem_euclid(r.line.long) } else { far });
        let spot = if r.round && k == steps { r.line.at[0] } else { spot };
        facing = yaw(way, facing);
        let end = r.from + r.long;
        let shown = match runs.get(n + 1).filter(|_| t > end) {
            Some(next) => {
                let u = ((t - end) / (next.from - end)).clamp(0.0, 1.0);
                facing + (yaw(next.at(0.0).1, facing) - facing) * u * u * (3.0 - 2.0 * u)
            }
            None => facing,
        };
        track.push((spot, shown, gone + far));
        bends.push(bend);
    }
    let spins: Vec<f64> = (0..steps).filter(|k| (track[k + 1].1 - track[*k].1).abs() > 60.0).map(|k| k as f64 * time / steps as f64).collect();
    let reach = (0.12 * RATE) as usize;
    if !spins.is_empty() {
        let old: Vec<f64> = track.iter().map(|x| x.1).collect();
        for (k, x) in track.iter_mut().enumerate() {
            let (a, b) = (k.saturating_sub(reach), (k + reach).min(steps));
            let side = (k - a).min(b - k);
            let part = &old[k - side..=k + side];
            x.1 = part.iter().sum::<f64>() / part.len() as f64;
        }
    }
    let dt = time / steps as f64;
    let top = (0..steps).map(|k| ((track[k + 1].2 - track[k].2) / dt, k as f64 * dt)).fold((0.0, 0.0), |a, b| if b.0 > a.0 + 1e-6 { b } else { a });
    let sharp = bends.iter().enumerate().fold((0.0, 0), |a, b| if *b.1 > a.0 { (*b.1, b.0) } else { a });
    let far = runs.iter().map(|r| r.line.long).sum::<f64>();
    let tight = (sharp.0 * far > 0.2).then(|| (1.0 / sharp.0, sharp.1 as f64 * dt));
    let (side, hard) = sideways(&track, dt, again && same(&stops[0], &stops[last]));
    let mut marks = vec![];
    let mut gone = 0.0;
    for ((a, z), r) in parts.iter().zip(&runs) {
        marks.extend((*a..=*z).map(|j| Mark { said: stops[j].said, at: stops[j].at, far: gone + r.line.long * r.line.knots[j - a] as f64 / FINE as f64 }));
        gone += r.line.long;
    }
    let timed = times[1..last].iter().any(Option::is_some);
    Ok(Ride { name, at, time, again, track, far, top, tight, rests, unsure: false, pull: 9.81, side, hard, stops: marks, timed, ground: false, lean: 0.0, lie: Default::default() })
}

fn sideways(track: &[(V, f64, f64)], dt: f64, round: bool) -> (Vec<f64>, (f64, f64, f64, f64)) {
    let last = track.len() - 1;
    let gap = 6.min(last / 2).max(1);
    let at = |k: isize| {
        let n = last as isize;
        track[if round { k.rem_euclid(n) } else { k.clamp(0, n) } as usize].0
    };
    let mut hard = (0.0, 0.0, 0.0, 0.0);
    let raw: Vec<f64> = (0..=last).map(|k| {
        let (a, b, c) = (at(k as isize - gap as isize), at(k as isize), at((k + gap) as isize));
        let h = gap as f64 * dt;
        let v = mul(sub(c, a), 0.5 / h);
        let bent = mul(sub(add(a, c), mul(b, 2.0)), 1.0 / (h * h));
        let fast = v[0].hypot(v[2]);
        if fast < 1e-6 {
            return 0.0;
        }
        let side = (bent[0] * v[2] - bent[2] * v[0]) / fast;
        if side.abs() > hard.0 {
            hard = (side.abs(), fast * fast / side.abs(), fast, k as f64 * dt);
        }
        side
    }).collect();
    let wide = (0.2 / dt) as isize;
    let soft = (0..=last as isize).map(|k| {
        let (mut sum, mut all) = (0.0, 0.0);
        for d in -wide..=wide {
            let n = last as isize;
            let i = if round { (k + d).rem_euclid(n) } else { k + d };
            let w = 1.0 - d.abs() as f64 / (wide + 1) as f64;
            all += w;
            if (0..=n).contains(&i) {
                sum += raw[i as usize] * w;
            }
        }
        sum / all
    }).collect();
    (soft, hard)
}

impl Ride {
    fn when(&self, t: f64) -> (f64, f64) {
        let x = (t - self.at) / self.time;
        if self.again && x > 0.0 { (x.floor(), x.fract()) } else { (0.0, x.clamp(0.0, 1.0)) }
    }

    pub fn along(&self, k: usize, t: f64) -> f64 {
        let (laps, x) = self.when(t);
        let x = x * (self.track.len() - 1) as f64;
        let i = (x.floor() as usize).min(self.track.len() - 2);
        let u = x - i as f64;
        let (a, b) = (&self.track[i], &self.track[i + 1]);
        let mix = |a: f64, b: f64| a + (b - a) * u;
        match k {
            1 => mix(a.0[1], b.0[1]) + self.lie.get().map_or(0.0, |l| mix(l.lift[i], l.lift[i + 1])),
            0 | 2 => mix(a.0[k], b.0[k]),
            3 => mix(a.1, b.1),
            5 => {
                let own = if self.lean == 0.0 { 0.0 } else { exact::atan2(mix(self.side[i], self.side[i + 1]), self.pull.max(0.1)).to_degrees() * self.lean };
                own + self.lie.get().map_or(0.0, |l| mix(l.roll[i], l.roll[i + 1]))
            }
            6 => self.lie.get().map_or(0.0, |l| mix(l.pitch[i], l.pitch[i + 1])),
            _ => laps * self.far + mix(a.2, b.2),
        }
    }

    pub fn beats(&self) -> (usize, f64) {
        let count = self.track.len() - 1;
        (count, self.time / count as f64)
    }

    pub fn level(&self) -> bool {
        let y = self.track.iter().map(|p| p.0[1]).fold((f64::MAX, f64::MIN), |a, y| (a.0.min(y), a.1.max(y)));
        y.1 - y.0 < 0.02 * self.far
    }

    fn slips(&self) -> Option<String> {
        let (side, radius, fast, t) = self.hard;
        let most = GRIP * self.pull;
        if self.pull <= 0.0 || side <= most * 1.05 {
            return None;
        }
        let slower = (side / most).sqrt();
        let time = if self.timed { format!("make its seconds {slower:.1} times as long") } else { format!("give it time=\"{:.1}s\"", (self.time * slower * 10.0).ceil() / 10.0) };
        Some(format!("{} turns too sharply for its speed at {} s: {} a second in a curve of radius {}. On dry ground it would slide away, {:.1} times the hold tyres and shoes have. Set the points for a radius of {:.1}, or {time}", self.name, neat(self.at + t), neat(fast), neat(radius), side / most, fast * fast / most))
    }

    pub fn told(&self) -> String {
        let mut out = format!("  {}  travels {} units in {} s{}, fastest {} a second at {} s", self.name, neat(self.far), neat(self.time), if self.again { ", again and again" } else { "" }, neat(self.top.0), neat(self.at + self.top.1));
        if let Some((r, t)) = self.tight {
            out += &if r < 0.05 { format!(", turns on the spot at {} s", neat(self.at + t)) } else { format!(", tightest corner radius {} at {} s", neat(r), neat(self.at + t)) };
        }
        for (a, b) in self.rests.iter().take(6) {
            out += &format!(", waits from {} to {} s", neat(self.at + a), neat(self.at + b));
        }
        if let Some(l) = self.lie.get() {
            out += &format!(", follows the ground from {} to {} high", neat(l.rise.0), neat(l.rise.1));
            for (a, b, gap) in l.airs.iter().take(4) {
                out += &format!(", flies from {} to {} s, {} over the ground at most", neat(*a), neat(*b), neat(*gap));
            }
        }
        if self.unsure {
            out += ". Its front is not known, so +x is taken: look at it. If it goes sideways, give path and turn to a <group> and turn the thing inside it";
        }
        out
    }
}

pub fn problems(film: &Film) -> Vec<crate::film::Problem> {
    use crate::world::Cure;
    let (mut out, mut sudden) = (vec![], vec![]);
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            let held = spots.world.get();
            let Some(w) = held.as_ref() else { continue };
            let mut say = |text: String, a: f64, b: f64| out.push(crate::film::Problem { error: false, code: "path", text, place: s.id.clone(), time: Some((s.start + a, s.start + b)) });
            w.figures().flat_map(|f| f.wrong()).for_each(|(text, a, b)| say(text.clone(), *a, *b));
            for r in w.rides() {
                if r.ground {
                    match r.lie.get() {
                        None => say(format!("{} has ground, but there is nothing under its path that stands still. Put a mesh or a set there, or leave ground out", r.name), r.at, r.at + r.time),
                        Some(l) => if let Some((a, b)) = l.bare.filter(|x| x.1 - x.0 > 0.1) {
                            say(format!("{} has no ground under it between {} and {} s: it keeps the last height. Make the ground larger, or end the path before", r.name, neat(a), neat(b)), a, b);
                        },
                    }
                }
                if let Some(text) = r.slips().filter(|_| w.grounded(r)) {
                    let t = r.at + r.hard.3;
                    say(text, t, t);
                }
            }
            for p in w.pierced(&spots.eye, film.fps as f64) {
                let when = if p.to - p.from < 0.05 { format!("at {} s", neat(p.from)) } else { format!("between {} and {} s", neat(p.from), neat(p.to)) };
                say(format!("the camera goes through {} {when}. Lead it past, or stop before it. To show the other side, cut there: a <shot> with time=\"0\"", p.name), p.from, p.to);
            }
            for (name, t, wall) in w.sudden(&spots.at, &spots.eye, film.fps as f64, (film.w as f32, film.h as f32)) {
                if let Some(wall) = wall {
                    sudden.push(crate::film::Problem { error: false, code: "sudden-3d", text: format!("{name} is suddenly there at {} s: it starts hidden and comes out through a closed surface of {wall}. Let it start in the opening, in front of that surface, and earlier, so that one sees it come", neat(t)), place: s.id.clone(), time: Some((s.start + t, s.start + t)) });
                    continue;
                }
                let id = name.trim_start_matches('#');
                if let Some((at, high)) = w.enough(&name, t, film.w as usize, film.h as usize) {
                    sudden.push(crate::film::Problem { error: false, code: "sudden-3d", text: format!("{name} is suddenly there at {} s, in full view: it falls from too low. From {high:.1} up it comes from outside the picture and lands at the same time: a second number in lands, like lands=\"{}s {high:.1}\"", neat(t), neat(at)), place: s.id.clone(), time: Some((s.start + t, s.start + t)) });
                    continue;
                }
                if let Some((now, high)) = w.too_low(&name, t, film.w as usize, film.h as usize) {
                    sudden.push(crate::film::Problem { error: false, code: "sudden-3d", text: format!("{name} is suddenly there at {} s, in full view: it falls from only {now:.1} above its place, and that is inside the picture. Start it {high:.1} above its place, then it comes from outside: write {high:.1} where its pos has {now:.1}", neat(t)), place: s.id.clone(), time: Some((s.start + t, s.start + t)) });
                    continue;
                }
                sudden.push(crate::film::Problem { error: false, code: "sudden-3d", text: format!("{name} is suddenly there at {} s, in full view. Let it come from outside the picture or from behind something, let it grow with scale=\"{{ramp(t, {0}, {})}}\", or cut at that moment: <shot at=\"{0}s\" time=\"0\" on=\"{id}\">", neat(t), neat(t + 0.3)), place: s.id.clone(), time: Some((s.start + t, s.start + t)) });
            }
            for c in w.crashes() {
                let cure = match c.cure {
                    Cure::Move { said, was, new } => format!("Move point {said} of its path from {} to {}", spot(was), spot(new)),
                    Cure::Put { after, new } => format!("Put one more point into its path after point {after}: {}", spot(new)),
                    Cure::Aside(by) => format!("Move its path there {} to the side", neat(by)),
                    Cure::None => "There is no free place beside it: lead the path another way, or end it before".into(),
                };
                say(format!("{} goes through {} from {} to {} s. {cure}. If it may pass through, write solid=\"off\" on {1}", c.name, c.other, neat(c.from), neat(c.to)), c.from, c.to);
            }
        }
    }
    out.extend(sudden);
    out
}

pub fn tell(film: &Film) -> String {
    let mut out = String::new();
    for s in &film.scenes {
        let mut lines: Vec<String> = vec![];
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(spots), .. }) = &n.kind else { continue };
            if let Some(w) = spots.world.get().as_ref() {
                lines.extend(w.rides().iter().map(|r| r.told()));
                lines.extend(w.figures().map(|f| f.told().to_string()).filter(|l| !l.is_empty()));
            }
        }
        if !lines.is_empty() {
            let more = lines.len().saturating_sub(16);
            lines.truncate(16);
            out += &format!("\nPaths in scene {} (seconds of the scene, units of the world):\n{}\n", s.id, lines.join("\n"));
            if more > 0 {
                out += &format!("  and {more} more\n");
            }
        }
    }
    out
}

pub fn read<'a>(g: &impl Fn(&str) -> Option<&'a str>, find: &dyn Fn(&str) -> Result<Vec<V>, String>) -> Result<Option<Ask>, String> {
    let Some(spec) = g("path") else { return Ok(None) };
    let secs = |k: &str| g(k).map(|v| v.trim().trim_end_matches('s').parse::<f64>().ok().filter(|t| t.is_finite() && (*t > 0.0 || k == "at" && *t >= 0.0)).ok_or_else(|| format!("{k}=\"{v}\" is a time in seconds, like {k}=\"4s\""))).transpose();
    let mut stops: Vec<Stop> = vec![];
    let said = spec.split(',').count();
    for (i, p) in spec.split(',').enumerate() {
        let n = i + 1;
        let bad = |why: String| format!("path: point {n} of {said}, \"{}\", {why}", p.trim());
        let how = "A point is x y z, #id of a thing, or here, and may end with its second: \"2 0 1 3.5s\"";
        let mut words: Vec<&str> = p.split_whitespace().collect();
        if words.is_empty() {
            return Err(format!("path: point {n} of {said} is empty: there is a comma too many. {how}"));
        }
        if p.contains(['{', '}']) {
            return Err(bad(format!("has a formula. {how}")));
        }
        let mut when = None;
        if let Some(t) = words.last().and_then(|w| w.strip_suffix('s')).filter(|_| words.len() > 1 && !words[words.len() - 1].starts_with('#')) {
            when = Some(t.parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(format!("ends with \"{t}s\", which is not a time. {how}")))?);
            words.pop();
        }
        if words.len() == 1 && (words[0].starts_with('#') || words[0] == "here") {
            let found = find(words[0]).map_err(&bad)?;
            let many = found.len();
            stops.extend(found.into_iter().enumerate().map(|(k, at)| Stop { at, when: when.filter(|_| k + 1 == many), said: n }));
            continue;
        }
        let v: Vec<f64> = words.iter().map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| bad(format!("has \"{w}\", which is not a number. {how}")))).collect::<Result<_, _>>()?;
        let at = V::try_from(v).map_err(|v| bad(format!("has {} number{}, not three. {how}", v.len(), if v.len() == 1 { "" } else { "s" })))?;
        stops.push(Stop { at, when, said: n });
    }
    if stops.len() > MOST {
        return Err(format!("path has {} points, {MOST} are the most", stops.len()));
    }
    let ease = g("ease").map(|v| crate::style::ease(v).ok_or_else(|| format!("ease=\"{v}\" is not an easing. Use soft, snap, spring, bounce, linear or a CSS one, or leave it out: then it starts and stops softly and slows in corners"))).transpose()?;
    Ok(Some(Ask { stops, at: secs("at")?.unwrap_or(0.0), time: secs("time")?, ease, again: g("loop").is_some() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone(path: &str, more: &[(&str, &str)]) -> Result<Ride, String> {
        let g = |k: &str| if k == "path" { Some(path) } else { more.iter().find(|m| m.0 == k).map(|m| m.1) };
        ride(read(&g, &|w| Err(format!("{w} is not known")))?.unwrap(), "#it".into(), 10.0)
    }

    fn speeds(r: &Ride) -> Vec<f64> {
        (0..(r.time * RATE) as usize).map(|k| (r.along(4, (k + 1) as f64 / RATE) - r.along(4, k as f64 / RATE)) * RATE).collect()
    }

    #[test]
    fn it_starts_and_stops_softly_and_the_time_is_exact() {
        let r = gone("0 0 0, 6 0 0", &[("time", "4s")]).unwrap();
        assert!((r.along(0, 4.0) - 6.0).abs() < 1e-9 && r.along(0, 3.9) < 6.0 && r.along(0, 0.0).abs() < 1e-9);
        let v = speeds(&r);
        assert!(v[0] < 0.05 && v[v.len() - 1] < 0.05, "{} {}", v[0], v[v.len() - 1]);
        let jump = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        assert!(jump < 0.04, "{jump}");
        assert!((r.top.0 - 2.0).abs() < 0.25, "{:?}", r.top);
    }

    #[test]
    fn it_slows_in_a_corner_and_passes_a_point_at_its_second() {
        let r = gone("-6 0 0, 0 0 0, 1 0 1, 1 0 7 6s", &[]).unwrap();
        let v = speeds(&r);
        let t = r.tight.unwrap();
        let there = v[(t.1 * RATE) as usize];
        assert!(there < r.top.0 * 0.75, "{there} of {:?} at {t:?}", r.top);
        let r = gone("0 0 0, 2 0 0 3s, 8 0 0", &[("time", "5s")]).unwrap();
        assert!((r.along(0, 3.0) - 2.0).abs() < 0.06, "{}", r.along(0, 3.0));
        assert!((r.along(0, 5.0) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_place_written_twice_is_a_pause_and_it_turns_there() {
        let r = gone("0 0 0, 4 0 0 2s, 4 0 0 3s, 0 0 0", &[("time", "5s")]).unwrap();
        for t in [2.0, 2.3, 2.9, 3.0] {
            assert!((r.along(0, t) - 4.0).abs() < 1e-6, "{t} {}", r.along(0, t));
        }
        assert!(r.along(3, 1.9).abs() < 0.01 && (r.along(3, 2.5).abs() - 90.0).abs() < 2.0 && (r.along(3, 3.1).abs() - 180.0).abs() < 0.01);
        assert!((r.along(4, 5.0) - 8.0).abs() < 1e-6 && r.rests == [(2.0, 3.0)]);
        let m = gone("0 0 0, 4 0 0, 4 0 0, 0 0 0", &[]).unwrap_err();
        assert!(m.contains("points 2 and 3 are the same place"), "{m}");
    }

    #[test]
    fn a_closed_way_that_repeats_keeps_its_speed_over_the_seam() {
        let r = gone("2 0 0, 0 0 -2, -2 0 0, 0 0 2, 2 0 0", &[("time", "8s"), ("loop", "")]).unwrap();
        let v: Vec<f64> = (0..240).map(|k| (r.along(4, 7.0 + (k + 1) as f64 / RATE) - r.along(4, 7.0 + k as f64 / RATE)) * RATE).collect();
        let (lo, hi) = v.iter().fold((f64::MAX, 0.0f64), |a, b| (a.0.min(*b), a.1.max(*b)));
        assert!(lo > hi * 0.98, "{lo} {hi}");
        assert!((r.far - 4.0 * std::f64::consts::PI).abs() < 0.02, "{}", r.far);
        assert!((r.along(0, 8.0) - 2.0).abs() < 0.01 && (r.along(3, 0.0) - 90.0).abs() < 2.0, "{}", r.along(3, 0.0));
    }

    #[test]
    fn a_bad_point_is_named_with_its_number_and_the_reason() {
        for (path, want) in [
            ("0 0 0, 1 0, 2 0 0", "point 2 of 3, \"1 0\", has 2 numbers, not three"),
            ("0 0 0, 1 0 0, 2 x 0", "point 3 of 3, \"2 x 0\", has \"x\", which is not a number"),
            ("0 0 0,, 2 0 0", "point 2 of 3 is empty"),
            ("0 0 0, #van", "point 2 of 2, \"#van\", #van is not known"),
            ("0 0 0, 1 0 0 3s, 2 0 0 2s, 3 0 0", "point 3 is reached at 2s, but point 2 before it at 3s"),
            ("0 0 0, {t} 0 0", "point 2 of 2, \"{t} 0 0\", has a formula"),
            ("0 0 0", "two points or more"),
        ] {
            let m = gone(path, &[]).unwrap_err();
            assert!(m.contains(want), "{path}: {m}");
        }
    }

    #[test]
    fn a_circle_leans_as_physics_says() {
        let p: Vec<String> = (0..=12).map(|k| { let a = std::f64::consts::TAU * k as f64 / 12.0; format!("{:.5} 0 {:.5}", 4.0 * a.cos(), 4.0 * a.sin()) }).collect();
        let mut r = gone(&p.join(", "), &[("time", "6s"), ("loop", "")]).unwrap();
        r.lean = 1.0;
        let fast = r.far / 6.0;
        let want = (fast * fast / 4.0 / 9.81).atan().to_degrees();
        for t in [0.0, 1.0, 2.7, 5.9, 8.0] {
            assert!((r.along(5, t) + want).abs() < 0.6, "{} at {t}, not {}", r.along(5, t), -want);
        }
        assert!((r.hard.0 - fast * fast / 4.0).abs() < 0.1 * fast * fast / 4.0, "{:?}", r.hard);
    }
}
