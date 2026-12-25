use crate::sound::RATE;
use crate::matter::{self, Act, Build, Part, Recipe, Sign, bed, stuffs};
use std::f64::consts::{PI, TAU};

type Pair = [f32; 2];
const AIR: f64 = 343.0;

#[derive(Clone)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        let mut d = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5851_f42d_4c95_7f2d);
        (0..3).for_each(|_| { d.next(); });
        d
    }

    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn split(&mut self) -> Dice {
        Dice::new(self.next().to_bits())
    }

    fn sway(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }

    fn wait(&mut self, rate: f64) -> f64 {
        -(1.0 - self.next()).max(1e-12).ln() / rate.max(1e-6)
    }

    fn pick(&mut self, lo: f64, hi: f64) -> f64 {
        lo * (hi / lo).powf(self.next())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub hz: f64,
    pub fall: f64,
    pub gain: f64,
}

fn span(seconds: f64) -> usize {
    (seconds * RATE).ceil().max(1.0) as usize
}

fn frees(m: usize) -> (f64, f64, f64) {
    match m {
        0 => (0.0, 0.0, 0.0),
        1 => (0.0, 0.0, 1.216),
        2 => (1.506, 1.248, 5.017),
        _ => {
            let g = m as f64 - 0.5;
            (g, g * g * (1.0 - 2.0 / (g * PI)), g * g * (1.0 + 6.0 / (g * PI)))
        }
    }
}

fn plate(s: &matter::Stuff, a: f64, b: f64, h: f64, held: bool, most: f64) -> Vec<f64> {
    let grain = if ["wood", "bamboo"].contains(&s.name) { 0.27 } else { 1.0 };
    let c = PI / 2.0 * h * (s.stiff / (12.0 * s.dense * 0.91)).sqrt();
    let (x, y) = (1.0 / (a * a), grain / (b * b));
    let mut out = vec![];
    for m in 0..26 {
        for n in 0..26 {
            let l = if held {
                let (p, q) = (m as f64 + 1.35, n as f64 + 1.35);
                p * p * x + q * q * y
            } else {
                let (p, q) = (frees(m), frees(n));
                (p.0.powi(4) * x * x + q.0.powi(4) * y * y + 2.0 * x * y * (0.3 * p.1 * q.1 + 0.7 * p.2 * q.2)).sqrt()
            };
            let f = c * l;
            if l > 0.0 && f < most {
                out.push(f);
            }
        }
    }
    out
}

pub fn modes(p: &Part, held: f64, dice: &mut Dice) -> Vec<Mode> {
    let s = &stuffs()[p.stuff];
    let (l, h) = (p.size, p.thick);
    let most = 17000.0;
    let c = (s.stiff / s.dense).sqrt();
    let mut loss = s.loss;
    let mut out: Vec<(f64, f64)> = match p.build {
        Build::Plate => plate(s, l, l * 0.71, h, false, most).into_iter().map(|f| (f, 1.0)).collect(),
        Build::Table => {
            loss += 0.03;
            plate(s, l, l * 0.55, h, false, 9000.0).into_iter().map(|f| (f, 1.0)).collect()
        }
        Build::Floor => {
            loss += 0.05;
            let joist = if s.stiff > 1.2e10 { 2.4 } else { 0.62 };
            plate(s, joist, joist * 1.7, h, true, 6000.0).into_iter().map(|f| (f, 1.0)).collect()
        }
        Build::Bar | Build::Links => {
            let k = PI / 2.0 * (s.stiff / (12.0 * s.dense)).sqrt() / (l * l);
            let mut v = vec![];
            for n in 2..24 {
                let g = frees(n).0;
                v.push((k * h * g * g, 1.0));
                v.push((k * h * 1.6 * g * g, 0.6));
            }
            (1..7).for_each(|n| v.push((n as f64 * c * 0.6 / (2.0 * l), 0.25)));
            v
        }
        Build::Box => {
            loss += 0.022;
            let mut v: Vec<(f64, f64)> = vec![];
            for (a, b, g) in [(l, l * 0.72, 1.0), (l * 0.94, l * 0.6, 0.8)] {
                v.extend(plate(s, a, b, h, true, 9000.0).into_iter().map(|f| (f, g)));
            }
            for (i, j) in [(1, 0), (0, 1), (1, 1), (2, 0), (2, 1)] {
                let f = AIR / 2.0 * ((i as f64 / l).powi(2) + (j as f64 / (l * 0.72)).powi(2)).sqrt();
                v.push((f, -0.7));
            }
            v
        }
        Build::Shell => {
            let r = l / 2.0;
            let k = h / (r * r) * (s.stiff / (12.0 * s.dense)).sqrt() / TAU;
            let mut v = vec![];
            for n in 2..16 {
                let n2 = (n * n) as f64;
                let f = k * n as f64 * (n2 - 1.0) / (n2 + 1.0).sqrt();
                let two = f * (1.0 + 0.004 + 0.012 * dice.next());
                v.extend([(f, 1.0), (two, 0.7), (f * 1.52 + 0.06 * c / l, 0.55), (f * 2.4 + 0.12 * c / l, 0.35)]);
            }
            v
        }
        Build::Solid => (0..16).map(|n| (c / (2.0 * l) * (0.62 + 0.37 * n as f64 + 0.11 * dice.next()), 1.0)).collect(),
        Build::Frame => {
            loss += 0.03;
            let k = PI / 2.0 * h * (s.stiff / (12.0 * s.dense)).sqrt();
            let mut v = vec![];
            for part in [l * 0.5, l * 0.47, l * 0.42, l * 0.9] {
                (2..12).for_each(|n| v.push((k * frees(n).0.powi(2) / (part * part), 1.0)));
            }
            v
        }
        Build::Ball => {
            let r = l / 2.0;
            let mut v: Vec<(f64, f64)> = [2.082, 3.342, 4.493, 5.94, 7.29].iter().enumerate().map(|(k, x)| (x * AIR / (TAU * r), -0.8 / (k + 1) as f64)).collect();
            v.push((1.0 / TAU * (3.0 * 1.4 * 1.6e5 / (s.dense * h * r)).sqrt(), 1.0));
            loss = 0.09;
            v
        }
        Build::Bag | Build::Sheet => vec![],
    };
    out.retain(|m| m.0 > 28.0 && m.0 < most);
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = 64;
    if out.len() > count {
        let head = count / 2;
        out = (0..count).map(|k| if k < head { k } else { head + ((k - head) as f64 * (out.len() - head) as f64 / (count - head) as f64) as usize }).map(|k| out[k]).collect();
    }
    let body = AIR / (PI * l);
    let soft_loss = if s.loss > 0.008 { 1.0 } else { 0.02 };
    out.into_iter()
        .map(|(f, g)| {
            let air = g < 0.0;
            let own = if air { PI * f * 0.035 + 12.0 } else { PI * f * loss + held + 9e-3 * f * (f / 1000.0).min(6.0) * soft_loss };
            let wide = (f / body).powi(2) / (1.0 + (f / body).powi(2));
            let spot = (0.25 + 0.75 * (dice.next() * PI).sin()) * if dice.next() < 0.5 { -1.0 } else { 1.0 };
            let meet = AIR * AIR / (1.8 * h * c);
            let flat = matches!(p.build, Build::Plate | Build::Table | Build::Floor | Build::Box);
            let wide = wide * if flat && !air { (f / meet).min(1.0) } else { 1.0 };
            Mode { hz: f * (1.0 + 0.006 * dice.sway()), fall: own, gain: g.abs() * spot * wide.sqrt() }
        })
        .collect()
}

fn ring(force: &[f64], list: &[Mode], out: &mut Vec<f64>, at: usize, gain: f64) {
    for m in list {
        let long = force.len() + span((7.6 / m.fall).min(6.0));
        if out.len() < at + long {
            out.resize(at + long, 0.0);
        }
        let r = (-m.fall / RATE).exp();
        let (s, c) = (TAU * m.hz / RATE).sin_cos();
        let (a, b, k) = (2.0 * r * c, -r * r, m.gain * gain * s);
        let (mut y, mut z) = (0.0, 0.0);
        for (i, o) in out[at..at + long].iter_mut().enumerate() {
            let v = a * y + b * z + force.get(i).copied().unwrap_or(0.0) * k;
            (z, y) = (y, v);
            *o += v;
        }
    }
}

pub fn touch(a: &Part, b: &Part, m: f64, v: f64) -> f64 {
    let (p, q) = (&stuffs()[a.stuff], &stuffs()[b.stuff]);
    let e = 1.0 / (0.9 / p.press + 0.9 / q.press);
    let r = match a.build {
        Build::Ball => a.size / 2.0,
        Build::Bag => a.size * 0.4,
        Build::Solid | Build::Shell => (a.size * 0.12).max(0.002),
        _ => (a.thick * 0.6).clamp(0.0012, 0.03),
    };
    let e = if a.build == Build::Ball { e.min(2.0e6) } else { e };
    let m = match a.build {
        Build::Ball | Build::Bag | Build::Solid => m,
        _ => m * 0.14 / (1.0 + m * 0.6),
    };
    let t = 2.87 * (m * m / (r * e * e * v.max(0.01))).powf(0.2);
    t.clamp(0.00004, 0.05)
}

fn pulse(t: f64, push: f64, rough: f64, dice: &mut Dice) -> Vec<f64> {
    let n = ((t * RATE) as usize).max(2);
    let mut sum = 0.0;
    let mut v: Vec<f64> = (0..n).map(|i| (PI * (i as f64 + 0.5) / n as f64).sin().powf(1.4) * (1.0 + rough * dice.sway())).collect();
    v.iter().for_each(|x| sum += x);
    v.iter_mut().for_each(|x| *x *= push / sum.max(1e-9));
    v
}

struct Tilt {
    a: f64,
    b: f64,
}

impl Tilt {
    fn new() -> Tilt {
        Tilt { a: 0.0, b: 0.0 }
    }

    fn pass(&mut self, x: f64, hz: f64, q: f64) -> f64 {
        let g = (PI * hz.clamp(15.0, 18000.0) / RATE).tan();
        let k = 1.0 / q;
        let v = (self.a + g * (x - self.b)) / (1.0 + g * (g + k));
        let w = self.b + g * v;
        (self.a, self.b) = (2.0 * v - self.a, 2.0 * w - self.b);
        v * k.min(1.0).sqrt() * 1.4
    }
}

struct Pole(f64);

impl Pole {
    fn low(&mut self, x: f64, hz: f64) -> f64 {
        self.0 += (x - self.0) * (1.0 - (-TAU * hz / RATE).exp());
        self.0
    }

    fn high(&mut self, x: f64, hz: f64) -> f64 {
        x - self.low(x, hz)
    }
}

fn grains(out: &mut Vec<f64>, from: f64, to: f64, g: [f64; 4], gain: &dyn Fn(f64) -> f64, dice: &mut Dice) {
    drops(&mut |_, _| 0, out, from, to, g, gain, dice);
}

struct Laid<'a> {
    to: &'a mut Vec<f64>,
    gain: f64,
    from: usize,
}

impl Laid<'_> {
    fn over(&mut self, held: &mut Vec<f64>, until: usize) {
        let n = until.saturating_sub(self.from).min(held.len());
        add(self.to, &held[..n], self.from, self.gain);
        held.drain(..n);
        self.from = until;
    }
}

fn drops(done: &mut dyn FnMut(&mut Vec<f64>, usize) -> usize, out: &mut Vec<f64>, from: f64, to: f64, g: [f64; 4], gain: &dyn Fn(f64) -> f64, dice: &mut Dice) {
    let [rate, lo, hi, ms] = g;
    let mut t = from + dice.wait(rate);
    while t < to {
        let k = gain((t - from) / (to - from));
        let loud = k * (1.0 - dice.next()).max(0.004).powf(-0.42) * 0.3;
        let f = dice.pick(lo, hi);
        let fall = 1.0 / (ms * 1e-3 * dice.between(0.35, 1.3));
        if k > 1e-4 {
            let at = (t * RATE) as usize;
            let from = done(out, at);
            ring(&[dice.sway().signum()], &[Mode { hz: f, fall, gain: loud }], out, at - from, 1.0);
        }
        t += dice.wait(rate);
    }
}

fn add(out: &mut Vec<f64>, more: &[f64], at: usize, gain: f64) {
    if out.len() < at + more.len() {
        out.resize(at + more.len(), 0.0);
    }
    out[at..].iter_mut().zip(more).for_each(|(o, m)| *o += m * gain);
}

struct Blow<'a> {
    a: &'a Part,
    b: &'a Part,
    mass: f64,
    speed: f64,
    tone: Option<u64>,
}

fn strike(x: &Blow, out: &mut Vec<f64>, at: f64, dice: &mut Dice) {
    let (p, q) = (&stuffs()[x.a.stuff], &stuffs()[x.b.stuff]);
    let [mut start, mut bits_of, mut tones, mut puffs, mut crumbs] = std::array::from_fn(|_| dice.split());
    let t = touch(x.a, x.b, x.mass, x.speed) * start.between(0.93, 1.08);
    let push = x.mass * x.speed * 1.4;
    let first = (at * RATE) as usize;
    let soft = 1.0 / (1.0 + p.press.min(q.press) / 2.0e7);
    let mut force = pulse(t, 0.6 + 0.4 * soft, (p.rough + q.rough).min(0.004) * 90.0, &mut start);
    for _ in 0..5 {
        let mut own = bits_of.split();
        let (long, much, from) = (own.pick(0.05, 0.3), own.between(0.5, 1.5), own.next());
        let bit = pulse(t * long, 0.11 * (1.0 - soft) * much, 0.0, &mut own);
        let from = (from * force.len() as f64 * 0.7) as usize;
        add(&mut force, &bit, from, 1.0);
    }
    let held = 5.0 + 55.0 * soft + if x.a.build == Build::Plate { if p.loss > 0.008 { 14.0 } else { 3.0 } } else { 0.0 };
    let spot = x.tone.map(|t| std::mem::replace(&mut tones, Dice::new(t)));
    let mut own = modes(x.a, held, &mut tones);
    let mut under = if q.press < 5e6 { vec![] } else { modes(x.b, 9.0, &mut tones) };
    if let Some(mut spot) = spot {
        let shift = spot.between(0.98, 1.02);
        own.iter_mut().chain(&mut under).for_each(|m| (m.hz, m.gain) = (m.hz * shift, m.gain * spot.between(0.45, 1.55)));
    }
    let share = |list: &[Mode]| 1.0 / list.iter().map(|m| m.gain * m.gain).sum::<f64>().sqrt().max(1e-6);
    let own_mass = matter::mass(x.a).max(1e-4);
    let floor = matter::mass(x.b).max(0.05);
    let ringing = push / own_mass.max(x.mass * 0.3);
    let solid = x.a.build == Build::Solid;
    let even = |list: &[Mode]| -> Vec<Mode> {
        let part = |f: f64, long: f64| 1.0 / (1.0 + (f * long / 0.9).powf(2.4));
        list.iter().map(|m| Mode { gain: m.gain * ((0.6 + 0.4 * soft) * part(m.hz, t)).hypot(0.25 * (1.0 - soft) * part(m.hz, t * 0.13)), ..*m }).collect()
    };
    if solid {
        ring(&[1.0], &even(&own), out, first, share(&own) * ringing);
    } else if !own.is_empty() {
        ring(&force, &own, out, first, share(&own) * ringing);
    }
    let light = (x.mass / (x.mass + floor * 0.05)).sqrt();
    if !under.is_empty() {
        let gain = share(&under) * ringing * 0.55 * light;
        if solid { ring(&[1.0], &even(&under), out, first, gain) } else { ring(&force, &under, out, first, gain) }
    }
    let slow = (0.5 / t).clamp(42.0, 420.0);
    let deep = (x.mass / 1.5).powf(0.3).clamp(0.12, 1.6) * (0.07 + 0.43 * soft);
    let wave = pulse(t.clamp(0.0012, 0.012), 1.0, 0.0, &mut start);
    ring(&wave, &[Mode { hz: slow, fall: 26.0 + slow * 0.16, gain: 1.0 }, Mode { hz: slow * 1.72, fall: 45.0 + slow * 0.3, gain: 0.45 }], out, first, ringing * 0.5 * deep);
    let mut air = (Pole(0.0), Pole(0.0));
    let n = span(t * 2.5 + 0.006);
    let top = (0.7 / t).clamp(500.0, 15000.0);
    let mut puff: Vec<f64> = (0..n).map(|i| {
        let u = i as f64 / n as f64;
        let e = (u * 9.0).min(1.0) * (1.0 - u).powi(3);
        let v = air.0.low(puffs.sway(), top);
        air.1.high(v, 160.0 + 340.0 * (1.0 - soft)) * e
    }).collect();
    let bag = matches!(x.a.build, Build::Bag | Build::Sheet) || soft > 0.5;
    puff.iter_mut().for_each(|v| *v *= ringing * if bag { 0.9 } else { 0.5 });
    add(out, &puff, first, 1.0);
    for s in [q, p] {
        if let Some(g) = s.grain {
            let long = 0.05 + 0.05 * (x.mass * x.speed).powf(0.3).min(3.0);
            let mut bits = vec![];
            grains(&mut bits, 0.0, long, [g[0] * (1.0 + x.mass.powf(0.4)).min(5.0), g[1], g[2], g[3]], &|u| (1.0 - u).powi(2), &mut crumbs);
            add(out, &bits, first, ringing * 0.7);
        }
    }
}

fn hit(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let b = r.under();
    let (m, v) = (r.weight(), r.pace());
    let mut out = vec![];
    let hard = stuffs()[b.stuff].press.min(stuffs()[r.a.stuff].press) > 2e7;
    let rigid = !matches!(r.a.build, Build::Bag | Build::Sheet | Build::Ball) && hard;
    let blow = |k: f64| Blow { a: &r.a, b: &b, mass: m, speed: v * k, tone: None };
    if r.a.build == Build::Links {
        for k in 0..14 {
            strike(&Blow { mass: m / 9.0, ..blow(dice.between(0.3, 1.0) * (1.0 - k as f64 / 20.0)) }, &mut out, dice.between(0.0, 0.16), dice);
        }
        return out;
    }
    strike(&blow(1.0), &mut out, 0.0, dice);
    if rigid && r.curve.is_empty() {
        let mut t = dice.between(0.012, 0.03) * (r.a.size / 0.3).powf(0.5).clamp(0.35, 1.8);
        let mut at = t;
        let mut k = dice.between(0.2, 0.42);
        let light = r.a.size < 0.05 && r.speed.is_none();
        if light {
            (t, at, k) = (t * 9.0, t * 9.0, 0.6);
        }
        for _ in 0..if light { 9 } else if r.speed.is_some() { 2 } else { 4 } {
            strike(&blow(k), &mut out, at, dice);
            t *= if light { dice.between(0.68, 0.82) } else { dice.between(0.55, 0.85) };
            at += t;
            k *= if light { dice.between(0.62, 0.85) } else { dice.between(0.35, 0.6) };
        }
    }
    out
}

fn course(r: &Recipe, long: f64, turns: f64) -> Vec<[f64; 3]> {
    if !r.curve.is_empty() {
        return r.curve.clone();
    }
    let v = r.pace();
    let side = r.side.unwrap_or(0.0);
    (0..=40).map(|k| {
        let u = k as f64 / 40.0;
        let e = match r.act {
            Act::Whoosh => (PI * u.powf(0.85)).sin().max(0.0).powf(1.3),
            Act::Slide => (u * 8.0).min(1.0) * (1.0 - u).powf(0.5),
            Act::Roll => (u * 12.0).min(1.0) * (1.0 - 0.75 * u),
            _ => (u * 10.0).min(1.0) * ((1.0 - u) * 6.0).min(1.0),
        };
        [u * long, v * e, (side + turns * (u - 0.5)).clamp(-1.0, 1.0)]
    }).collect()
}

fn at(curve: &[[f64; 3]], t: f64, k: usize, hint: &mut usize) -> f64 {
    while *hint + 2 < curve.len() && curve[*hint + 1][0] <= t {
        *hint += 1;
    }
    let (a, b) = (curve[*hint], curve[(*hint + 1).min(curve.len() - 1)]);
    let u = ((t - a[0]) / (b[0] - a[0]).max(1e-9)).clamp(0.0, 1.0);
    a[k] + (b[k] - a[k]) * u
}

fn whoosh(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let curve = course(r, r.long.unwrap_or(matter::usual(r)), 1.1);
    let long = curve[curve.len() - 1][0];
    let top = curve.iter().map(|c| c[1]).fold(0.1, f64::max);
    let depth = (r.a.thick.max(r.a.size * 0.05)).clamp(0.006, 0.3);
    let soft = r.a.build == Build::Bag || stuffs()[r.a.stuff].name == "fabric";
    let mut f = [Tilt::new(), Tilt::new(), Tilt::new()];
    let mut low = Pole(0.0);
    let mut hint = 0;
    let (mut wob, mut goal, mut now) = (0.0, 0.0, 0.0);
    (0..span(long)).map(|i| {
        let t = i as f64 / RATE;
        if i % 32 == 0 {
            now = at(&curve, t, 1, &mut hint).max(0.0);
            if i % 1024 == 0 { goal = dice.sway() }
            wob += (goal - wob) * 0.05;
        }
        let x = dice.sway();
        let hz = (0.2 * now / depth * 2.2).max(120.0 + 38.0 * now) * (1.0 + 0.18 * wob);
        let e = (now / top).powf(2.4) * (1.0 + 0.25 * wob);
        let v = f[0].pass(x, hz, 1.7) + 0.55 * f[1].pass(x, hz * 2.3, 1.1) + if soft { 0.1 } else { 0.3 } * f[2].pass(x, hz * 5.2, 0.8);
        low.high(v, 90.0) * e
    }).collect()
}

pub fn tyre(words: &str) -> bool {
    words.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["tyre", "tyres", "tire", "tires"].contains(&w))
}

pub fn stones(r: &Recipe) -> Option<f64> {
    if r.act != Act::Roll || !tyre(&r.said) || stuffs()[r.a.stuff].name != "rubber" { return None }
    match stuffs()[r.under().stuff].name {
        "concrete" => Some(0.0),
        "stone" => Some(r.joint.unwrap_or(0.12)),
        "brick" => Some(r.joint.unwrap_or(0.2)),
        _ => None,
    }
}

fn turning(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    match stones(r) {
        Some(s) => road(r, s, dice),
        None => rub(r, true, dice),
    }
}

fn road(r: &Recipe, stone: f64, dice: &mut Dice) -> Vec<f64> {
    let curve = course(r, r.long.unwrap_or(matter::usual(r)), 0.3);
    let paved = stone > 0.0;
    let mut f: [Tilt; 7] = std::array::from_fn(|_| Tilt::new());
    let mut left: [f64; 2] = std::array::from_fn(|_| dice.next() * stone);
    let (mut hint, mut now, mut goal, mut wob) = (0, 0.0, 0.0, 0.0);
    let (mut slap, mut push) = (0.0, 0.0);
    let mut low = [Pole(0.0), Pole(0.0)];
    (0..span(curve[curve.len() - 1][0])).map(|i| {
        if i % 32 == 0 {
            now = at(&curve, i as f64 / RATE, 1, &mut hint).max(0.0) / r.hard.max(0.05);
            if i % 960 == 0 { goal = dice.sway() }
            wob += (goal - wob) * 0.05;
        }
        let v = now / 5.0;
        let mut blow = 0.0;
        if paved {
            for l in &mut left {
                *l -= now / RATE;
                if *l <= 0.0 {
                    *l += stone * dice.between(0.65, 1.35);
                    blow += 2f64.powf(1.3 * dice.sway());
                }
            }
        }
        slap = slap * (1.0 - (90.0 + 40.0 * now) / RATE) + blow;
        push = push * (1.0 - 160.0 / RATE) + blow;
        let x = dice.sway();
        let air = f[0].pass(x, 950.0, 0.75) + 0.45 * f[1].pass(x, 480.0, 0.8) + 0.16 * f[2].pass(x, 2300.0, 0.7);
        let hit = f[3].pass(x * slap, 800.0, 0.7) + 0.6 * f[4].pass(x * slap, 380.0, 0.8);
        let y = if paved { x * push } else { x };
        let body = f[5].pass(y, 105.0, 1.1) + 0.7 * f[6].pass(y, 170.0, 1.0);
        let (a, b, c) = if paved { (0.5, 0.75, 0.6) } else { (1.0, 0.0, 0.45) };
        let bare = low[0].low(a * air + b * hit, 1500.0);
        0.1 * v.powf(1.5) * (1.0 + 0.25 * wob) * (low[1].low(bare, 1500.0) + c * body)
    }).collect()
}

fn drag(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    if r.slip.len() != r.curve.len() || r.slip.is_empty() {
        return if r.act == Act::Roll { turning(r, dice) } else { rub(r, false, dice) };
    }
    let (mut a, mut b) = (turning(r, dice), rub(r, false, dice));
    let n = a.len().max(b.len());
    a.resize(n, 0.0);
    b.resize(n, 0.0);
    let share: Vec<[f64; 3]> = r.curve.iter().zip(&r.slip).map(|(c, s)| [c[0], *s, 0.0]).collect();
    let mut hint = 0;
    let slip: Vec<f64> = (0..n).map(|i| at(&share, i as f64 / RATE, 1, &mut hint)).collect();
    let heard = |x: &[f64]| {
        let (mut p, mut q) = (Pole(0.0), Pole(0.0));
        x.iter().zip(&slip).map(|(v, s)| { let y = p.high(*v, 95.0); (y + 0.6 * q.high(y, 1500.0)).powi(2) * (s * (1.0 - s) + 1e-3) }).sum::<f64>().sqrt().max(1e-9)
    };
    let even = heard(&a) / heard(&b);
    (0..n).map(|i| a[i] * (1.0 - slip[i]).sqrt() + b[i] * even * slip[i].sqrt()).collect()
}

fn rub(r: &Recipe, roll: bool, dice: &mut Dice) -> Vec<f64> {
    let b = r.under();
    let curve = course(r, r.long.unwrap_or(matter::usual(r)), 0.3);
    let long = curve[curve.len() - 1][0];
    let (p, q) = (stuffs()[r.a.stuff], stuffs()[b.stuff]);
    let rough = (p.rough + q.rough) * 0.5;
    let n = span(long);
    let mut force = vec![0.0; n];
    let (mut a, mut c) = (Pole(0.0), Pole(0.0));
    let (mut hint, mut now, mut phase, mut wob, mut goal) = (0, 0.0, 0.0, 0.0, 0.0);
    let radius = (r.a.size / 2.0).max(0.004);
    let (mut bump, mut long_bump) = (0.0, 0.0);
    let (mut d, mut e) = (Pole(0.0), Pole(0.0));
    let ball = matches!(r.a.build, Build::Ball | Build::Solid) || r.a.name.is_some_and(|n| n.contains("ball"));
    let small = (if ball { 0.07 } else { 0.022 } / radius).clamp(0.3, 5.0);
    let marks: [f64; 7] = if roll { std::array::from_fn(|_| dice.sway()) } else { [0.0; 7] };
    for (i, f) in force.iter_mut().enumerate() {
        if i % 32 == 0 {
            now = at(&curve, i as f64 / RATE, 1, &mut hint).max(0.0);
            if i % 640 == 0 { goal = dice.sway() }
            wob += (goal - wob) * 0.09;
        }
        let x = dice.sway();
        if roll {
            phase += now / radius / RATE;
            let hz = (now * small.powf(0.8) / (rough * 14.0)).clamp(60.0, 3200.0);
            if dice.next() < (3.0 + now / 0.08).min(28.0) / RATE {
                bump = (dice.next().max(1e-3).powf(-0.5) - 1.0).min(4.5);
                long_bump = bump;
            }
            bump *= 0.985;
            long_bump *= 0.997;
            let turn = 1.0 + 0.16 * (phase + marks[0] * PI).sin() + marks[1] * 0.14 * (2.0 * phase + marks[2] * PI).sin() + marks[3] * 0.14 * (3.0 * phase + marks[4] * PI).sin() + marks[5] * 0.1 * (5.0 * phase + marks[6] * PI).sin() + 0.5 * wob;
            let v = a.low(x, hz) * (1.8 * turn.max(0.15) + 2.0 * long_bump) + bump * x * 0.5;
            let edge = 110.0 * small.powf(0.6);
            *f = e.high(d.high(v, edge), edge) * now.powf(0.8);
        } else {
            let hz = (now / rough).clamp(120.0, 11000.0);
            let v = c.high(a.low(x, hz), 90.0);
            *f = v * now.powf(0.6) * (1.0 + 0.55 * wob);
        }
    }
    let mut out = force.iter().map(|v| v * if roll { 0.05 } else { 0.22 }).collect::<Vec<f64>>();
    let soft = 1.0 / (1.0 + p.press.min(q.press) / 2.0e7);
    for (part, gain) in [(&r.a, 0.05), (&b, 0.035)] {
        if stuffs()[part.stuff].press < 5e6 { continue }
        let mut list = modes(part, 60.0 + 140.0 * soft, dice);
        if roll { list.iter_mut().for_each(|m| m.gain /= 1.0 + m.hz / 1500.0) }
        ring(&force, &list, &mut out, 0, gain / (1.0 + soft));
    }
    if let Some(g) = q.grain.or(p.grain) {
        let mut bits = vec![];
        let most = curve.iter().map(|c| c[1]).fold(0.05, f64::max);
        let long = long.max(0.05);
        grains(&mut bits, 0.0, long, [g[0] * 1.6, g[1], g[2], g[3]], &|u| at(&curve, u * long, 1, &mut 0) / most, dice);
        add(&mut out, &bits, 0, 0.35);
    }
    out
}

fn cloth(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let curve = course(r, r.long.unwrap_or(matter::usual(r)), 0.2);
    let long = curve[curve.len() - 1][0];
    let top = curve.iter().map(|c| c[1]).fold(0.1, f64::max);
    let big = (r.a.size / 1.0).clamp(0.2, 3.0);
    let mut f = [Tilt::new(), Tilt::new()];
    let (mut hint, mut now, mut wob, mut goal, mut left) = (0, 0.0, 0.0, 0.3, 0.0);
    let mut out: Vec<f64> = (0..span(long)).map(|i| {
        if i % 32 == 0 {
            now = at(&curve, i as f64 / RATE, 1, &mut hint).max(0.0) / top;
            left -= 32.0 / RATE;
            if left <= 0.0 {
                goal = dice.next().powf(1.8) * 1.6;
                left = dice.wait(16.0 / big.sqrt());
            }
            wob += (goal - wob) * 0.06;
        }
        let x = dice.sway();
        let hz = 700.0 / big.powf(0.3) + 1700.0 * wob * now;
        (f[0].pass(x, hz, 0.8) + 0.6 * f[1].pass(x, hz * 2.6, 0.7)) * wob * now
    }).collect();
    let mut bits = vec![];
    grains(&mut bits, 0.0, long, [260.0, 900.0, 5200.0, 2.0], &|u| at(&curve, u * long, 1, &mut 0) / top, dice);
    add(&mut out, &bits, 0, 0.12);
    out
}

fn paper(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(matter::usual(r));
    let tear = r.act == Act::Tear;
    let soft = matches!(stuffs()[r.a.stuff].name, "fabric" | "leather");
    let mut out = vec![];
    if tear {
        let g = if soft { [900.0, 500.0, 5200.0, 1.6] } else { [1500.0, 1300.0, 9500.0, 1.0] };
        let v = r.hard.sqrt();
        grains(&mut out, 0.0, long, [g[0] * v, g[1], g[2], g[3]], &|u| (0.35 + 0.65 * u) * (u * 30.0).min(1.0) * ((1.0 - u) * 25.0).min(1.0), dice);
        let mut f = Tilt::new();
        let n = span(long);
        let noise: Vec<f64> = (0..n).map(|i| { let u = i as f64 / n as f64; f.pass(dice.sway(), 1500.0 + 2200.0 * u, 0.7) * (0.3 + 0.7 * u) * ((1.0 - u) * 25.0).min(1.0) * (u * 30.0).min(1.0) }).collect();
        add(&mut out, &noise, 0, 0.35);
        return out;
    }
    let mut t = 0.0;
    while t < long {
        let burst = dice.between(0.03, 0.13);
        let k = dice.next().powf(1.4) * if r.curve.is_empty() { (PI * (t / long).clamp(0.02, 0.98)).sin().sqrt() } else { 1.0 };
        let mut bits = vec![];
        grains(&mut bits, 0.0, burst, [1100.0, 1100.0, 8200.0, 0.9], &|u| (1.0 - u) * k, dice);
        let sheet: Vec<Mode> = (0..5).map(|_| Mode { hz: dice.pick(260.0, 1500.0), fall: 120.0, gain: 0.05 }).collect();
        let copy = bits.clone();
        ring(&copy, &sheet, &mut bits, 0, 0.5);
        add(&mut out, &bits, (t * RATE) as usize, 1.0);
        t += burst * dice.between(0.4, 1.2);
    }
    out.truncate(span(long + 0.05));
    out
}

fn creak(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(matter::usual(r));
    let metal = matches!(stuffs()[r.a.stuff].name, "steel" | "iron" | "brass" | "tin" | "aluminium");
    let part = if metal { Part { size: 0.12, thick: 0.004, build: Build::Plate, ..r.a } } else { Part { size: r.a.size.clamp(0.4, 1.2), thick: 0.02, build: Build::Plate, ..r.a } };
    let list = modes(&part, 45.0, dice);
    let n = span(long);
    let mut force = vec![0.0; n];
    let (lo, hi) = if metal { (180.0, 620.0) } else { (28.0, 150.0) };
    let (a, b, bend) = (dice.pick(lo, hi), dice.pick(lo, hi), dice.next());
    let mut t = 0.0;
    while t < long {
        let u = t / long;
        let rate = (a + (b - a) * u) * (1.0 + 0.5 * (PI * u).sin() * bend) * r.hard.powf(0.4);
        let i = (t * RATE) as usize;
        let e = (PI * u).sin().max(0.0).powf(0.6) * dice.between(0.6, 1.1);
        if i + 3 < n {
            force[i] += e;
            force[i + 1] -= e * 0.6;
        }
        t += 1.0 / rate * (1.0 + 0.1 * dice.sway());
    }
    let mut out = vec![];
    ring(&force, &list, &mut out, 0, 1.0);
    out
}

fn small(name: &str, size: f64, thick: f64, build: Build) -> Part {
    Part { stuff: matter::stuff(name).unwrap_or(0), build, size, thick, name: None }
}

fn click(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let own = if r.sure.0 { r.a.stuff } else { matter::stuff("plastic").unwrap_or(0) };
    let size = if r.sure.0 && r.a.name.is_some() { r.a.size.clamp(0.015, 0.3) } else { 0.028 };
    let cap = Part { stuff: own, build: Build::Plate, size, thick: (size * 0.09).max(0.0015), name: None };
    let case = small("plastic", 0.09, 0.0025, Build::Box);
    let mut out = vec![];
    let k = r.hard.powf(0.5);
    let one = |out: &mut Vec<f64>, at: f64, v: f64, dice: &mut Dice| {
        strike(&Blow { a: &cap, b: &case, mass: 0.004 * r.heavy, speed: 0.9 * v * k, tone: None }, out, at, dice);
        strike(&Blow { a: &small("steel", 0.012, 0.0006, Build::Plate), b: &case, mass: 0.0006, speed: 1.6 * v * k, tone: None }, out, at + 0.0011, dice);
    };
    one(&mut out, 0.0, 0.35, dice);
    one(&mut out, dice.between(0.0045, 0.009), 1.0, dice);
    if r.a.name.is_none() {
        one(&mut out, dice.between(0.075, 0.11) / k, 0.5, dice);
    }
    out
}

fn keys(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(matter::usual(r));
    let count = r.count.filter(|c| *c > 0).unwrap_or(((long / 0.13) as usize).max(1));
    let mut out = vec![];
    let mut t = 0.0;
    for k in 0..count {
        let key = Part { size: 0.017 * dice.between(0.9, 1.25), ..small("plastic", 0.017, 0.0016, Build::Plate) };
        let plate = small("plastic", 0.3, 0.003, Build::Box);
        let v = dice.between(0.7, 1.25);
        strike(&Blow { a: &key, b: &plate, mass: 0.0025, speed: 0.8 * v, tone: None }, &mut out, t, dice);
        strike(&Blow { a: &key, b: &plate, mass: 0.0018, speed: 0.3 * v, tone: None }, &mut out, t + dice.between(0.05, 0.085), dice);
        t += long / count as f64 * if k % 6 == 5 { dice.between(1.1, 1.6) } else { dice.between(0.6, 1.25) };
        if t > long { break }
    }
    out
}

fn foot(ground: &Part, r: &Recipe, k: usize, dice: &mut Dice) -> Vec<f64> {
    let mut out = vec![];
    let s = &stuffs()[ground.stuff];
    let fast = if r.quick { 1.5 } else { 1.0 };
    let sole = if r.a.name == Some("shoe") || !r.sure.0 { "rubber" } else { stuffs()[r.a.stuff].name };
    let v = 0.75 * r.hard.powf(0.5) * dice.between(0.88, 1.12);
    let roll = dice.between(0.075, 0.11) / fast;
    if let Some(g) = s.grain {
        for (at, long, gain) in [(0.0, 0.1 / fast, 1.0), (roll * 1.25, 0.15 / fast, 0.8)] {
            let mut bits = vec![];
            let peak = dice.between(0.15, 0.35);
            grains(&mut bits, 0.0, long, [g[0] * 2.6, g[1], g[2], g[3]], &|u| if u < peak { u / peak } else { ((1.0 - u) / (1.0 - peak)).powf(1.3) }, dice);
            add(&mut out, &bits, (at * RATE) as usize, gain * v);
        }
        let thump = [Mode { hz: dice.between(62.0, 88.0), fall: 48.0, gain: 1.4 * v }];
        ring(&pulse(0.012, 1.0, 0.0, dice), &thump, &mut out, 0, 1.0);
        return out;
    }
    let shoe = Part { size: 0.08, thick: 0.02, ..small(sole, 0.08, 0.02, Build::Solid) };
    strike(&Blow { a: &shoe, b: ground, mass: 3.2 * r.heavy.powf(0.5), speed: v, tone: None }, &mut out, 0.0, dice);
    strike(&Blow { a: &shoe, b: ground, mass: 1.3, speed: v * 0.45, tone: None }, &mut out, roll, dice);
    let mut f = Tilt::new();
    let n = span(0.07);
    let scuff: Vec<f64> = (0..n).map(|i| { let u = i as f64 / n as f64; f.pass(dice.sway(), 1900.0 - 700.0 * u, 0.7) * (PI * u).sin().powi(2) }).collect();
    let peak = out.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    add(&mut out, &scuff, span(roll + 0.02), peak * 0.07 * (1.0 + (k % 2) as f64 * 0.4));
    out
}

fn tinted(out: &mut [f64], much: f64, dice: &mut Dice) {
    let g: [f64; 5] = std::array::from_fn(|_| 10f64.powf(dice.between(-much, much) / 20.0));
    let mut p = [Pole(0.0), Pole(0.0), Pole(0.0), Pole(0.0)];
    for v in out {
        let (mut rest, mut sum) = (*v, 0.0);
        for ((p, hz), g) in p.iter_mut().zip([180.0, 500.0, 1400.0, 4000.0]).zip(g) {
            let low = p.low(rest, hz);
            sum += low * g;
            rest -= low;
        }
        *v = sum + rest * g[4];
    }
}

fn tread(ground: &Part, r: &Recipe, t: &matter::Tread, dice: &mut Dice) -> Vec<f64> {
    let mut out = vec![];
    let s = &stuffs()[ground.stuff];
    let v = 0.75 * r.hard.powf(0.5) * (t.down / 1.35).clamp(0.1, 6.0).powf(0.6) * dice.between(0.92, 1.08);
    let heavy = r.heavy.powf(0.5) * t.load.clamp(0.2, 1.0);
    let two = t.flat > 0.012;
    let (first, second) = if !two { (1.0, 0.0) } else if t.turn >= 0.0 { (1.0, dice.between(0.38, 0.52)) } else { (0.5, 0.9) };
    let slide = (t.along / 3.0).clamp(0.3, 1.8);
    if let Some(g) = s.grain {
        let parts = if two { vec![(0.0, 0.1, first), (t.flat, 0.15, second.max(0.6))] } else { vec![(0.0, 0.13, 1.15)] };
        for (at, long, gain) in parts {
            let mut bits = vec![];
            let peak = dice.between(0.15, 0.35);
            grains(&mut bits, 0.0, long * slide.powf(0.3), [g[0] * 2.6, g[1] * 0.4, g[2] * 0.7, g[3] * 1.6], &|u| if u < peak { u / peak } else { ((1.0 - u) / (1.0 - peak)).powf(1.3) }, dice);
            add(&mut out, &bits, span(at), gain * v);
        }
        let thump = [(72.0, 48.0, 2.2), (150.0, 60.0, 1.6), (290.0, 90.0, 0.9)].map(|(hz, fall, gain)| Mode { hz: hz * dice.between(0.9, 1.1), fall, gain: gain * v * heavy });
        ring(&pulse(0.007, 1.0, 0.0, dice), &thump, &mut out, 0, 1.0);
        tinted(&mut out, 6.0, dice);
        return out;
    }
    let sole = if r.a.name == Some("shoe") && stuffs()[r.a.stuff].press < 5e6 || !r.sure.0 { "rubber" } else { stuffs()[r.a.stuff].name };
    let long = if two { 0.08 } else { 0.2 };
    let shoe = Part { size: long, thick: 0.02, ..small(sole, long, 0.02, Build::Solid) };
    let tone = Some(t.tone);
    strike(&Blow { a: &shoe, b: ground, mass: 3.2 * heavy * first, speed: v, tone }, &mut out, 0.0, dice);
    if two {
        strike(&Blow { a: &shoe, b: ground, mass: 1.3 * heavy, speed: v * second, tone }, &mut out, t.flat, dice);
    }
    let mut f = Tilt::new();
    let n = span(0.07);
    let hz = dice.between(1700.0, 2100.0) * slide.powf(0.3);
    let scuff: Vec<f64> = (0..n).map(|i| { let u = i as f64 / n as f64; f.pass(dice.sway(), hz * (1.0 - 0.37 * u), 0.7) * (PI * u).sin().powi(2) }).collect();
    let peak = out.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    add(&mut out, &scuff, span(t.flat + 0.02), peak * 0.08 * slide * dice.between(0.7, 1.3));
    tinted(&mut out, 8.0, dice);
    out
}

fn steps(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let ground = r.b.unwrap_or_else(|| if r.sure.0 && r.a.name != Some("shoe") { matter::ground(r.a, false) } else { small("wood", 3.0, 0.022, Build::Floor) });
    if let Some(t) = &r.tread {
        return tread(&ground, r, t, dice);
    }
    let gap = r.long.filter(|_| r.count.unwrap_or(0) > 1).map_or(if r.quick { 0.34 } else { 0.56 }, |l| l / r.count.unwrap_or(1) as f64);
    let many = match r.count { None => 1, Some(0) => r.long.map_or(4, |l| ((l / gap).round() as usize).max(1)), Some(n) => n };
    let mut out = vec![];
    for k in 0..many {
        let t = k as f64 * gap + if k > 0 { 0.018 * dice.sway() } else { 0.0 };
        let one = foot(&ground, r, k, dice);
        add(&mut out, &one, span(t), dice.between(0.82, 1.0));
    }
    out
}

fn shatter(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let s = stuffs()[r.a.stuff].name;
    let hard = matches!(s, "glass" | "ceramic" | "ice");
    let mut out = vec![];
    let floor = r.b.unwrap_or(small("concrete", 3.0, 0.12, Build::Floor));
    let v = r.pace();
    let mut f = (Pole(0.0), Pole(0.0));
    let n = span(if hard { 0.03 } else { 0.06 });
    let crack: Vec<f64> = (0..n).map(|i| { let u = i as f64 / n as f64; f.1.high(f.0.low(dice.sway(), if hard { 13000.0 } else { 5200.0 }), if hard { 900.0 } else { 220.0 }) * (1.0 - u).powi(3) * (u * 40.0).min(1.0) }).collect();
    strike(&Blow { a: &r.a, b: &floor, mass: r.weight(), speed: v, tone: None }, &mut out, 0.0, dice);
    let top = out.iter().fold(1e-6f64, |a, b| a.max(b.abs()));
    out.iter_mut().for_each(|x| *x /= top * 1.2);
    add(&mut out, &crack, 0, 1.6);
    let area = (r.a.size * 5.0).clamp(0.4, 4.0);
    let many = ((if hard { 46.0 } else { 16.0 }) * area.sqrt() * v.powf(0.3)) as usize;
    let mut t = 0.004;
    for k in 0..many.min(120) {
        let size = dice.pick(0.012, (r.a.size * 0.35).clamp(0.03, 0.16));
        let part = Part { size, thick: (r.a.thick * dice.between(0.8, 1.2)).clamp(0.0012, if hard { 0.006 } else { 0.02 }), build: if hard || s == "plastic" { Build::Plate } else { Build::Bar }, ..r.a };
        let list: Vec<Mode> = modes(&part, 26.0, dice).into_iter().take(9).collect();
        let sum = list.iter().map(|m| m.gain * m.gain).sum::<f64>().sqrt().max(1e-6);
        let weight = (size / 0.05).powf(0.6);
        ring(&pulse(0.00006 + 0.002 * (!hard) as u8 as f64, 1.0, 0.0, dice), &list, &mut out, span(t), dice.between(0.12, 0.5) * weight * (-t * 2.6).exp() / sum);
        t += dice.wait(many as f64 * 3.2 * (-(k as f64) / many as f64 * 2.6).exp());
        if t > 1.5 { break }
    }
    out
}

fn bubble(out: &mut Vec<f64>, at: f64, radius: f64, gain: f64) {
    let hz = 3.26 / radius;
    let fall = PI * hz * (0.0137 + 1.1e-5 * hz);
    if gain.abs() < 0.012 {
        return;
    }
    let n = span((gain.abs() / 0.004).ln().clamp(1.0, 6.0) / fall);
    let first = span(at);
    if out.len() < first + n {
        out.resize(first + n, 0.0);
    }
    let (mut x, mut y) = (0.0f64, gain);
    let mut turn = (1.0, 0.0);
    let fade = (-fall / RATE).exp();
    for i in 0..n {
        if i % 32 == 0 {
            let (s, c) = (TAU * hz * (1.0 + 0.1 * fall * i as f64 / RATE) / RATE).sin_cos();
            turn = (c * fade, s * fade);
        }
        (x, y) = (x * turn.0 + y * turn.1, y * turn.0 - x * turn.1);
        out[first + i] += x * (i as f64 / 12.0).min(1.0);
    }
}

fn water(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let mut out = vec![];
    match r.act {
        Act::Drip => {
            let many = match r.count { None => 1, Some(0) => 4, Some(n) => n };
            let gap = r.long.map_or(0.5, |l| l / many as f64);
            for k in 0..many {
                let t = k as f64 * gap * if k > 0 { dice.between(0.85, 1.12) } else { 1.0 } + 0.004;
                ring(&[1.0], &[Mode { hz: dice.between(2600.0, 4200.0), fall: 900.0, gain: 0.25 }], &mut out, span(t), 1.0);
                bubble(&mut out, t + dice.between(0.008, 0.02), dice.between(0.0019, 0.0034) * r.a.size.clamp(0.12, 0.5) / 0.25, 1.0);
                if dice.next() < 0.5 {
                    bubble(&mut out, t + dice.between(0.03, 0.06), dice.between(0.001, 0.002), 0.3);
                }
            }
        }
        Act::Splash => {
            let big = (r.weight() * r.pace()).powf(0.25).clamp(0.4, 3.5);
            let mut f = (Pole(0.0), Pole(0.0));
            let n = span(0.25 * big);
            let slap: Vec<f64> = (0..n).map(|i| { let t = i as f64 / RATE; f.1.high(f.0.low(dice.sway(), 6500.0 / big.sqrt()), 140.0) * (-t * 20.0 / big).exp() * (t * 900.0).min(1.0) }).collect();
            add(&mut out, &slap, 0, 1.0);
            bubble(&mut out, 0.05 * big, 0.016 * big, 0.9);
            let mut t = 0.03;
            while t < 0.75 * big {
                bubble(&mut out, t, dice.pick(0.0008, 0.007), dice.next().powi(2) * 0.55 * (-t * 3.4 / big).exp());
                t += dice.wait(170.0);
            }
        }
        _ => {
            let long = r.long.unwrap_or(matter::usual(r));
            let pour = r.act == Act::Pour;
            let flow = r.hard.sqrt() * if pour { 1.0 } else { 1.6 };
            let mut t = 0.0;
            while t < long {
                let u = t / long;
                let e = if pour { (u * 14.0).min(1.0) * ((1.0 - u) * 9.0).min(1.0) } else { 1.0 };
                let size = if pour { dice.pick(0.0011, 0.0062) } else { dice.pick(0.00055, 0.009) };
                bubble(&mut out, t, size, dice.next().powi(3) * (size / 0.003).powf(if pour { 0.2 } else { -0.3 }) * e);
                t += dice.wait(if pour { 300.0 } else { 420.0 } * flow);
            }
            let mut f = (Tilt::new(), Tilt::new());
            let n = span(long);
            let fluid = stuffs()[r.a.stuff].grain.is_some();
            let mut hiss: Vec<f64> = (0..n).map(|i| {
                let u = i as f64 / n as f64;
                let e = if pour { (u * 14.0).min(1.0) * ((1.0 - u) * 9.0).min(1.0) } else { 1.0 };
                let x = dice.sway();
                let up = if pour { 420.0 + 900.0 * u.powf(1.4) } else { 480.0 };
                (f.0.pass(x, up, if pour { 5.0 } else { 0.7 }) * 0.5 + f.1.pass(x, 3600.0, 0.5) * if pour { 0.4 } else { 0.9 }) * e
            }).collect();
            if fluid {
                out.clear();
                let g = stuffs()[r.a.stuff].grain.unwrap_or([900.0, 1000.0, 7000.0, 2.0]);
                grains(&mut out, 0.0, long, [g[0] * 1.5, g[1], g[2], g[3]], &|u| (u * 14.0).min(1.0) * ((1.0 - u) * 9.0).min(1.0), dice);
                hiss.iter_mut().for_each(|v| *v *= 0.5);
            }
            add(&mut out, &hiss, 0, 0.8);
        }
    }
    out
}

fn background(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(matter::usual(r));
    let n = span(long);
    let k = r.hard.powf(0.5);
    let mut f = [Tilt::new(), Tilt::new(), Tilt::new()];
    let mut p = [Pole(0.0), Pole(0.0), Pole(0.0)];
    let (mut a, mut b, mut c) = (0.5, 0.5, 0.0);
    let mut aim = [0.5, 0.5];
    let start = dice.next();
    let mut out: Vec<f64> = Vec::with_capacity(n + span(6.1));
    out.extend((0..n).map(|i| {
        let t = i as f64 / RATE;
        if i % 4096 == 0 && dice.next() < 0.22 { aim = [dice.next(), dice.next()] }
        if i % 32 == 0 {
            a += (aim[0] - a) * 0.0016;
            b += (aim[1] - b) * 0.0011;
        }
        let x = dice.sway();
        match r.act {
            Act::Wind => (f[0].pass(x, 190.0 + 420.0 * a * k, 1.6) * (0.25 + a) + f[1].pass(x, 480.0 + 900.0 * b * k, 2.4) * 0.4 * b * b + p[0].low(x, 110.0) * 0.8 * a) * (0.45 + 0.75 * a),
            Act::Rain => ({ let y = p[1].low(x, 9500.0); p[0].high(y, 900.0) }) * 0.13 * (0.85 + 0.3 * a) + p[2].low(x, 520.0) * 0.32 + f[0].pass(x, 1500.0, 0.6) * 0.07,
            Act::Sea => {
                c = (t / 7.4 + start).fract();
                let e = if c < 0.38 { (c / 0.38).powi(2) } else { ((1.0 - c) / 0.62).powf(1.7) };
                p[1].low(x, 500.0 + 5200.0 * e) * (0.14 + e) * 0.8 + p[0].low(x, 130.0) * 0.7
            }
            Act::Fire => p[0].low(x, 95.0 + 60.0 * a) * (0.5 + 0.9 * a) * 1.5 + f[0].pass(x, 420.0 + 380.0 * b, 0.6) * 0.045 * (0.4 + b) + p[1].high(x, 3800.0) * 0.03,
            Act::Air => p[0].low(x, 170.0) * 1.1 + p[1].low(x, 900.0) * 0.12 + f[0].pass(x, 60.0, 3.0) * 0.3 * a,
            Act::Crickets => ({ let y = p[1].low(x, 3000.0); p[0].high(y, 300.0) }) * 0.012,
            Act::Hum => (1..14).map(|h| (TAU * r.root.min(400.0) * if r.pitch == 0.0 { 0.1136 * 2.0 } else { 1.0 } * h as f64 * t).sin() / (h as f64).powf(1.3)).sum::<f64>() * 0.3 + p[0].low(x, 600.0) * 0.05,
            _ => 0.0,
        }
    }));
    if r.act == Act::Fire {
        let mut t = dice.wait(9.0);
        while t < long {
            let size = (1.0 - dice.next()).max(0.002).powf(-0.6) * 0.13;
            let list: Vec<Mode> = (0..4).map(|_| Mode { hz: dice.pick(700.0, 9500.0), fall: 1.0 / (dice.pick(0.4, 5.0) * 1e-3), gain: dice.sway() }).collect();
            ring(&[1.0, -0.4], &list, &mut out, span(t), size.min(1.6));
            t += if dice.next() < 0.35 { dice.wait(120.0) } else { dice.wait(9.0 * k) };
        }
    }
    if r.act == Act::Rain {
        let g = r.b.map_or([900.0, 700.0, 6500.0, 1.4], |b| if stuffs()[b.stuff].press > 5e6 { [700.0, 350.0, 5200.0, 5.0] } else { [800.0, 700.0, 5500.0, 1.4] });
        let mut bits = vec![];
        let mut laid = Laid { to: &mut out, gain: 0.13, from: 0 };
        let mut done = |held: &mut Vec<f64>, at: usize| {
            if at > laid.from + (1 << 16) {
                laid.over(held, at);
            }
            laid.from
        };
        drops(&mut done, &mut bits, 0.0, long, [g[0] * k, g[1], g[2], g[3]], &|_| 1.0, dice);
        add(laid.to, &bits, laid.from, 0.13);
    }
    if r.act == Act::Crickets {
        for who in 0..4 {
            let (hz, gap, beat, loud) = (dice.between(4100.0, 5200.0), dice.between(0.55, 1.3), dice.between(0.026, 0.034), dice.between(0.05, 0.3) / (1.0 + who as f64 * 0.4));
            let mut t = dice.between(0.0, gap);
            while t < long {
                for q in 0..3 {
                    let first = span(t + q as f64 * beat);
                    let wide = span(beat * 0.62);
                    for i in 0..wide {
                        if let Some(o) = out.get_mut(first + i) {
                            *o += (TAU * hz * i as f64 / RATE).sin() * (PI * i as f64 / wide as f64).sin().powi(2) * loud;
                        }
                    }
                }
                t += gap * dice.between(0.93, 1.1);
            }
        }
    }
    out.truncate(n);
    out
}

fn swell(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(matter::usual(r));
    let n = span(long);
    let mut f = [Tilt::new(), Tilt::new()];
    let mut turn = [0.0; 3];
    (0..n).map(|i| {
        let u = i as f64 / n as f64;
        let e = u.powf(2.2) * ((1.0 - u) * 40.0).min(1.0);
        let x = dice.sway();
        let v = f[0].pass(x, 260.0 * 22f64.powf(u), 1.6) + 0.4 * f[1].pass(x, 900.0 + 5200.0 * u, 0.7);
        let tone: f64 = [0.5, 0.75, 1.0].iter().zip(&mut turn).map(|(k, p)| { *p += TAU * r.root * k * 2f64.powf(u - 1.0) / RATE; p.sin() }).sum();
        (v * 0.8 + tone * 0.1) * e
    }).collect()
}

fn boom(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let long = r.long.unwrap_or(1.8);
    let n = span(long);
    let mut p = (Pole(0.0), Pole(0.0));
    let mut turn = 0.0;
    let base = 41.0 * 2f64.powf(r.pitch);
    let mut out: Vec<f64> = (0..n).map(|i| {
        let t = i as f64 / RATE;
        turn += TAU * base * (1.0 + 1.6 * (-t * 16.0).exp()) / RATE;
        let x = dice.sway();
        turn.sin() * (-t * 4.4 / long).exp() * (t * 260.0).min(1.0) + p.0.low(x, 90.0 + 2600.0 * (-t * 13.0).exp()) * 1.2 * (-t * 6.4 / long).exp() + p.1.high(x, 1800.0) * 0.3 * (-t * 70.0).exp()
    }).collect();
    let hit = Part { size: 0.8, thick: 0.05, ..small("wood", 0.8, 0.05, Build::Box) };
    let mut body = vec![];
    strike(&Blow { a: &hit, b: &small("concrete", 3.0, 0.12, Build::Floor), mass: 40.0, speed: 4.0, tone: None }, &mut body, 0.0, dice);
    let top = body.iter().fold(1e-6f64, |a, b| a.max(b.abs()));
    add(&mut out, &body, 0, 0.35 / top);
    out
}

const VOICES: [(&[(f64, f64, f64)], f64, f64); 5] = [
    (&[(1.0, 1.0, 1.0), (2.76, 0.34, 0.6), (5.4, 0.16, 0.35), (8.9, 0.06, 0.2)], 0.34, 0.10),
    (&[(1.0, 1.0, 1.0), (3.98, 0.3, 0.3), (9.6, 0.1, 0.15)], 0.12, 0.22),
    (&[(1.0, 0.8, 1.0), (2.0, 0.35, 0.8), (3.01, 0.35, 0.7), (4.2, 0.2, 0.5), (5.43, 0.16, 0.4)], 0.55, 0.08),
    (&[(1.0, 1.0, 1.0), (2.0, 0.12, 0.6), (3.0, 0.04, 0.4)], 0.17, 0.03),
    (&[(1.0, 1.0, 1.0), (2.31, 0.4, 0.5), (3.9, 0.2, 0.3), (6.1, 0.12, 0.2)], 0.06, 0.3),
];

fn note(out: &mut Vec<f64>, at: f64, voice: usize, hz: f64, gain: f64, long: f64, dice: &mut Dice) {
    let (parts, fall, knock) = VOICES[voice.min(4)];
    let time = fall * long * (660.0 / hz).powf(0.35);
    let list: Vec<Mode> = parts.iter().filter(|p| p.0 * hz < 16000.0).map(|p| Mode { hz: p.0 * hz * (1.0 + 0.0012 * dice.sway()), fall: 1.0 / (time * p.2), gain: p.1 * dice.between(0.86, 1.08) }).collect();
    let force = pulse(if voice == 3 { 0.0032 } else { 0.0009 }, 1.0, 0.0, dice);
    ring(&force, &list, out, span(at), gain);
    let n = span(0.006);
    let mut f = Tilt::new();
    let tick: Vec<f64> = (0..n).map(|i| f.pass(dice.sway(), (hz * 3.4).min(6500.0), 0.9) * (1.0 - i as f64 / n as f64).powi(3)).collect();
    add(out, &tick, span(at), gain * knock * 1.6);
}

fn degree(root: f64, minor: bool, n: i32) -> f64 {
    let scale = if minor { [0, 3, 5, 7, 10] } else { [0, 2, 4, 7, 9] };
    root * 2f64.powf(n.div_euclid(5) as f64 + scale[n.rem_euclid(5) as usize] as f64 / 12.0)
}

fn sign(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let voice = r.voice.unwrap_or(3);
    let mut base = r.root;
    while base > 740.0 { base /= 2.0 }
    while base < 370.0 { base *= 2.0 }
    base *= 2f64.powf(if r.pitch == 1.0 { 0.0 } else { r.pitch });
    let list: &[(f64, i32, f64, f64)] = match r.sign {
        Sign::Tap => &[(0.0, 3, 0.8, 0.45)],
        Sign::Hover => &[(0.0, 5, 0.3, 0.3)],
        Sign::Type => &[(0.0, 2, 0.5, 0.2)],
        Sign::On => &[(0.0, 2, 0.7, 0.4), (0.07, 5, 0.9, 0.7)],
        Sign::Off => &[(0.0, 5, 0.8, 0.4), (0.07, 2, 0.7, 0.6)],
        Sign::Open => &[(0.0, 0, 0.5, 0.5), (0.045, 2, 0.6, 0.5), (0.09, 5, 0.8, 0.9)],
        Sign::Close => &[(0.0, 5, 0.7, 0.4), (0.045, 2, 0.6, 0.4), (0.09, 0, 0.6, 0.7)],
        Sign::Success => &[(0.0, 2, 0.7, 0.8), (0.1, 3, 0.8, 0.9), (0.2, 5, 1.0, 1.8)],
        Sign::Error => &[(0.0, -3, 1.0, 0.7), (0.13, -4, 1.0, 1.0)],
        Sign::Notify => &[(0.0, 5, 0.9, 1.2), (0.14, 3, 0.9, 1.8)],
        Sign::Send => &[(0.0, 0, 0.4, 0.4), (0.05, 3, 0.6, 0.5), (0.1, 7, 0.7, 0.7)],
        Sign::Receive => &[(0.0, 3, 0.9, 0.8), (0.09, 5, 0.8, 1.1)],
        Sign::Delete => &[(0.0, 1, 0.8, 0.4), (0.06, -2, 0.8, 0.5), (0.11, -5, 0.9, 0.7)],
        Sign::Select => &[(0.0, 5, 0.7, 0.55)],
    };
    let mut out = vec![];
    let jitter = if list.len() == 1 { dice.sway() * 0.012 } else { 0.0 };
    for (t, n, g, long) in list {
        let hz = if r.sign == Sign::Error && *n == -4 { degree(base, r.minor, -3) * 2f64.powf(-1.0 / 12.0) } else { degree(base, r.minor, *n) };
        note(&mut out, *t, voice, hz * 2f64.powf(jitter), *g, *long, dice);
    }
    if matches!(r.sign, Sign::Send | Sign::Open | Sign::Close) {
        let mut air = matter::plain(Act::Whoosh);
        (air.speed, air.long, air.a.thick) = (Some(9.0), Some(0.22), 0.006);
        let w = whoosh(&air, dice);
        let peak = w.iter().fold(1e-6f64, |a, b| a.max(b.abs()));
        let loud = out.iter().fold(0.0f64, |a, b| a.max(b.abs()));
        add(&mut out, &w, 0, 0.1 / peak * loud);
    }
    out
}

fn chime(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let voice = r.voice.unwrap_or(2);
    let mut base = r.root;
    if r.pitch != 1.0 {
        while base > 1000.0 { base /= 2.0 }
        while base < 500.0 { base *= 2.0 }
        base *= 2f64.powf(r.pitch);
    }
    let mut out = vec![];
    note(&mut out, 0.0, voice, base, 1.0, r.long.map_or(2.6, |l| l * 1.4), dice);
    out
}

fn dry(r: &Recipe, dice: &mut Dice) -> Vec<f64> {
    let many = r.count.filter(|n| *n > 1 && !matches!(r.act, Act::Step | Act::Keys | Act::Drip)).unwrap_or(1);
    let one = |dice: &mut Dice| match r.act {
        Act::Hit => hit(r, dice),
        Act::Slide | Act::Roll => drag(r, dice),
        Act::Whoosh => whoosh(r, dice),
        Act::Cloth => cloth(r, dice),
        Act::Paper | Act::Tear => paper(r, dice),
        Act::Creak => creak(r, dice),
        Act::Click => click(r, dice),
        Act::Keys => keys(r, dice),
        Act::Step => steps(r, dice),
        Act::Break => shatter(r, dice),
        Act::Drip | Act::Splash | Act::Pour | Act::Stream => water(r, dice),
        Act::Rise => swell(r, dice),
        Act::Boom => boom(r, dice),
        Act::Ui => sign(r, dice),
        Act::Chime => chime(r, dice),
        _ => background(r, dice),
    };
    let mut out = one(dice);
    let gap = r.long.map_or(0.42, |l| l / many as f64);
    for k in 1..many {
        let next = one(dice);
        add(&mut out, &next, span(k as f64 * gap * dice.between(0.97, 1.03)), dice.between(0.8, 1.0));
    }
    out
}

fn echo(mono: &[f64], size: f64, wet: f64, dice: &mut Dice) -> Vec<[f64; 2]> {
    let long = 0.16 + 2.3 * size * size + 0.35 * size;
    let base = [1031, 1163, 1327, 1489, 1621, 1789, 1951, 2111];
    let tap: Vec<usize> = base.iter().map(|b| (*b as f64 * (0.35 + 1.2 * size)) as usize).collect();
    let mut line: Vec<Vec<f64>> = tap.iter().map(|n| vec![0.0; *n]).collect();
    let fade: Vec<f64> = tap.iter().map(|n| 10f64.powf(-3.0 * *n as f64 / RATE / long)).collect();
    let mut damp = [0.0; 8];
    let n = mono.len() + span(long * 0.9);
    let early: Vec<(usize, f64, f64)> = (0..7).map(|k| (span((0.0035 + 0.022 * size) * (1.0 + k as f64 * dice.between(0.6, 1.1))), 0.55 * 0.78f64.powi(k), dice.sway() * 0.8)).collect();
    let mut at = [0usize; 8];
    let mut lo = [Pole(0.0), Pole(0.0)];
    (0..n).map(|i| {
        let x = mono.get(i).copied().unwrap_or(0.0);
        let mut s = [0.0; 8];
        for k in 0..8 {
            damp[k] += (line[k][at[k]] - damp[k]) * 0.52;
            s[k] = damp[k] * fade[k];
        }
        let sum = s.iter().sum::<f64>() * 0.25;
        for k in 0..8 {
            line[k][at[k]] = x * 0.3 + sum - s[(k + 3) % 8];
            at[k] = (at[k] + 1) % tap[k];
        }
        let (mut l, mut r) = (s[0] - s[2] + s[4] - s[6], s[1] - s[3] + s[5] - s[7]);
        for (d, g, p) in &early {
            if let Some(v) = i.checked_sub(*d).and_then(|j| mono.get(j)) {
                (l, r) = (l + v * g * (1.0 - p) * 0.5, r + v * g * (1.0 + p) * 0.5);
            }
        }
        [lo[0].high(l, 130.0) * wet, lo[1].high(r, 130.0) * wet]
    }).collect()
}

fn weigh(left: &[f64], right: &[f64]) -> f64 {
    let mut p = [Pole(0.0), Pole(0.0), Pole(0.0)];
    let step = 960;
    let mut best = 0.0f64;
    let mut held = [0.0f64; 3];
    for (a, b) in left.chunks(step).zip(right.chunks(step)) {
        let e = a.iter().zip(b).map(|(a, b)| {
            let x = (a + b) * 0.5;
            let low = p[0].high(x, 95.0);
            let body = p[1].high(low, 60.0);
            (body + 0.6 * p[2].high(body, 1500.0)).powi(2)
        }).sum::<f64>() / step as f64;
        held = [held[1], held[2], e];
        best = best.max((held[0] + held[1] + held[2]) / 3.0);
    }
    best.sqrt()
}

pub fn level(r: &Recipe) -> f64 {
    let away = r.far.unwrap_or(2.0).max(0.25);
    let mut db = -20.0 * 0.62 * (away / 2.0).log10();
    if r.act == Act::Hit || r.act == Act::Break {
        let e = 0.5 * r.weight() * r.pace().powi(2);
        db += (4.2 * (e / 2.0).log10()).clamp(-16.0, 6.0);
    } else if let Some(t) = &r.tread {
        let e = (t.down / 1.35).max(0.05).powi(2) * t.load.clamp(0.2, 1.0) * r.heavy;
        db += (4.2 * e.log10()).clamp(-9.0, 6.0) - 2.0 + Dice::new(r.seed ^ 0x57e9).between(-3.0, 3.0);
    } else if stones(r).is_some() && r.slip.is_empty() {
        let v = r.curve.iter().map(|c| c[1]).fold(0.0, f64::max).max(if r.curve.is_empty() { r.pace() } else { 0.0 });
        db += (20.0 * (v / 3.0).max(1e-3).log10()).clamp(-8.0, 3.0) - 18.0;
    } else if matter::moving(r.act) {
        let v = r.curve.iter().map(|c| c[1]).fold(0.0, f64::max).max(if r.curve.is_empty() { r.pace() } else { 0.0 });
        let usual = if r.act == Act::Whoosh { 9.0 } else { 1.0 };
        let (most, less) = match r.act { Act::Slide | Act::Roll if !r.slip.is_empty() => (6.0 - 7.0 * r.slip.iter().sum::<f64>() / r.slip.len() as f64, 6.0), Act::Slide => (-1.0, 6.0), Act::Roll => (6.0, 6.0), _ => (6.0, 2.0) };
        db += (14.0 * (v / usual).max(1e-3).log10()).clamp(-14.0, most) - less;
    } else if bed(r.act) {
        db -= 9.0;
    } else if r.act == Act::Ui {
        db -= match r.sign { Sign::Hover => 11.0, Sign::Type => 7.0, Sign::Tap | Sign::Select => 4.0, _ => 1.0 };
    }
    (db + r.loud).clamp(-34.0, 9.0)
}

pub fn wet(r: &Recipe) -> (f64, f64) {
    let quiet = matches!(r.act, Act::Ui | Act::Whoosh | Act::Rise) || bed(r.act);
    let size = r.room.unwrap_or(if quiet { 0.0 } else { 0.16 });
    let away = r.far.unwrap_or(2.0);
    (size, if size <= 0.03 { 0.0 } else { (0.16 + 0.5 * size) * (away / 2.0).powf(0.45).clamp(0.4, 2.2) })
}

pub fn render(r: &Recipe) -> Vec<Pair> {
    let mut dice = Dice::new(r.seed);
    let mut mono = dry(r, &mut dice);
    let away = r.far.unwrap_or(2.0).max(0.25);
    let air = 21000.0 / (1.0 + (away / 14.0).powf(0.9)) * 2f64.powf(if r.bright < 0.0 { r.bright * 3.2 } else { 0.0 });
    let (mut p, mut q, mut s) = (Pole(0.0), Pole(0.0), Pole(0.0));
    let shine = r.bright.max(0.0) * 1.3;
    let bend = if r.pitch != 1.0 && !matches!(r.act, Act::Ui | Act::Chime | Act::Boom | Act::Hum) { r.pitch } else { 0.0 };
    if bend != 0.0 {
        let k = 2f64.powf(bend);
        mono = (0..(mono.len() as f64 / k) as usize).map(|i| { let x = i as f64 * k; let j = x as usize; let u = x - j as f64; mono[j] * (1.0 - u) + mono.get(j + 1).copied().unwrap_or(0.0) * u }).collect();
    }
    for v in &mut mono {
        let x = if air < 16000.0 { let y = p.low(*v, air); q.low(y, air) } else { *v };
        *v = x + shine * s.high(x, 2400.0);
    }
    let curve = &r.curve;
    let fixed = r.side.unwrap_or(0.0).clamp(-1.0, 1.0);
    let swings = r.act == Act::Whoosh && curve.is_empty() && r.side.is_none();
    let long = mono.len() as f64 / RATE;
    let spread = bed(r.act) || r.act == Act::Rise;
    let other = if spread { let mut d = Dice::new(r.seed ^ 0xabcdef); let mut o = dry(r, &mut d); o.resize(mono.len(), 0.0); o } else { vec![] };
    let (size, wet) = wet(r);
    let late = (fixed.abs() * 0.00027 * RATE) as usize;
    let room = if wet > 0.0 { echo(&mono, size, wet, &mut Dice::new(r.seed ^ 0x5ec0)) } else { vec![] };
    let [mut left, mut right] = if spread {
        let mut other = other;
        for (a, b) in mono.iter_mut().zip(&mut other) {
            (*a, *b) = (*a * 0.85 + *b * 0.3, *b * 0.85 + *a * 0.3);
        }
        [mono, other]
    } else {
        let mut hint = 0;
        let mut sides = [vec![0.0; mono.len()], vec![0.0; mono.len()]];
        for i in 0..mono.len() {
            let t = i as f64 / RATE;
            let side = if curve.len() > 1 { at(curve, t, 2, &mut hint) } else if swings { (t / long - 0.5) * 1.2 } else { fixed };
            let turn = (side.clamp(-1.0, 1.0) * 0.82 + 1.0) * PI / 4.0;
            let far = |on: bool| if on { i.checked_sub(late).map_or(0.0, |j| mono[j]) } else { mono[i] };
            (sides[0][i], sides[1][i]) = (far(fixed > 0.0) * turn.cos() * 1.414, far(fixed < 0.0) * turn.sin() * 1.414);
        }
        sides
    };
    if wet > 0.0 {
        for (side, k) in [(&mut left, 0), (&mut right, 1)] {
            side.resize(room.len(), 0.0);
            side.iter_mut().zip(&room).for_each(|(o, e)| *o += e[k]);
        }
        drop(room);
    }
    let top = left.iter().chain(&right).fold(1e-9f64, |a, b| a.max(b.abs()));
    let heard = weigh(&left, &right).max(1e-9);
    let aim = 10f64.powf(level(r) / 20.0);
    let gain = (0.2 / heard).min(1.05 / top) * aim;
    let gain = gain.min(1.0 / top);
    let last = left.iter().zip(&right).rposition(|s| s.0.abs().max(s.1.abs()) > top * 0.0012).map_or(1, |i| i + 1);
    let n = (last + 480).min(left.len());
    let (lead, tail) = if bed(r.act) { (span(0.4).min(n / 4), span(0.6).min(n / 4)) } else { (0, 240.min(n / 4)) };
    left.iter().zip(&right).take(n).enumerate().map(|(i, (a, b))| {
        let e = if i < lead { i as f64 / lead as f64 } else { 1.0 } * if n - i <= tail { (n - i - 1) as f64 / tail as f64 } else { 1.0 };
        [*a, *b].map(|v| (v * gain * e) as f32)
    }).collect()
}

pub fn waves(mono: &[f64], from: usize, n: usize) -> Vec<f64> {
    let mut re: Vec<f64> = (0..n).map(|i| mono.get(from + i).copied().unwrap_or(0.0) * (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos())).collect();
    let mut im = vec![0.0; n];
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
        if i < j {
            re.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        for start in (0..n).step_by(size) {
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
    (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

pub fn key(data: &[[f32; 2]]) -> (f64, bool) {
    const N: usize = 8192;
    let thin: Vec<f64> = data.iter().take((RATE * 60.0) as usize).collect::<Vec<_>>().chunks(4).map(|c| c.iter().map(|s| (s[0] + s[1]) as f64).sum::<f64>() / 8.0).collect();
    let hz = RATE / 4.0 / N as f64;
    let mut tones = [0.0f64; 12];
    for from in (0..thin.len().saturating_sub(N / 2).max(1)).step_by(N) {
        let p = waves(&thin, from, N);
        let sum: f64 = p.iter().sum::<f64>().max(1e-12);
        for (i, v) in p.iter().enumerate().filter(|(i, _)| (70.0..1800.0).contains(&(*i as f64 * hz))) {
            let n = 12.0 * (i as f64 * hz / 440.0).log2();
            if (n - n.round()).abs() < 0.3 {
                tones[n.round().rem_euclid(12.0) as usize] += (v / sum).sqrt();
            }
        }
    }
    let major = [3.0, 0.0, 1.0, 0.0, 1.6, 1.0, 0.0, 2.2, 0.0, 1.0, 0.0, 0.8];
    let minor = [3.0, 0.0, 1.0, 1.7, 0.0, 1.0, 0.0, 2.2, 0.9, 0.0, 1.0, 0.2];
    let mid = tones.iter().sum::<f64>() / 12.0;
    let fit = |form: &[f64; 12], k: usize| {
        let m = form.iter().sum::<f64>() / 12.0;
        let (mut a, mut b) = (0.0, 0.0);
        for i in 0..12 {
            a += (form[i] - m) * (tones[(i + k) % 12] - mid);
            b += (form[i] - m).powi(2);
        }
        a / b.sqrt()
    };
    let best = (0..24).max_by(|a, b| { let v = |n: &usize| fit(if *n < 12 { &major } else { &minor }, n % 12); v(a).total_cmp(&v(b)) }).unwrap_or(0);
    let step = (best % 12) as f64;
    (440.0 * 2f64.powf(if step > 6.0 { step - 12.0 } else { step } / 12.0), best > 11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_background_is_made_with_three_numbers_a_sample() {
        for words in ["rain on a tin roof, far", "campfire", "sea waves"] {
            let mut r = matter::read(words).unwrap().0;
            r.long = Some(60.0);
            let (made, most) = crate::room::peak(|| render(&r));
            assert!(made.len() > 59 * 48000 && most < made.len() * 28, "{words}: {} bytes a sample", most / made.len());
        }
    }

    fn numbers(words: &str) -> Vec<f64> {
        const N: usize = 16384;
        let mut r = matter::read(words).unwrap().0;
        r.seed = 7;
        let x: Vec<f64> = render(&r).iter().map(|s| (s[0] + s[1]) as f64 / 2.0).collect();
        let hz = RATE / N as f64;
        let mut p = vec![0.0; N / 2];
        for from in (0..x.len()).step_by(N / 2) {
            waves(&x, from, N).iter().zip(&mut p).for_each(|(v, p)| *p += v);
        }
        let mut out = vec![x.len() as f64 / RATE];
        for (a, b) in [(40.0, 200.0), (200.0, 800.0), (800.0, 2500.0), (2500.0, 6000.0), (6000.0, 14000.0)] {
            out.push(10.0 * p[(a / hz) as usize..(b / hz) as usize].iter().sum::<f64>().max(1e-12).log10());
        }
        let mut tones: Vec<f64> = vec![];
        let mut left = p.clone();
        while tones.len() < 3 {
            let k = (8..left.len() - 8).max_by(|a, b| left[*a].total_cmp(&left[*b])).unwrap();
            let (a, b, c) = (p[k - 1].ln(), p[k].ln(), p[k + 1].ln());
            tones.push((k as f64 + 0.5 * (a - c) / (a - 2.0 * b + c)) * hz);
            let wide = (k / 12).max(8);
            left[k.saturating_sub(wide)..(k + wide).min(N / 2)].fill(0.0);
        }
        tones.sort_by(f64::total_cmp);
        for f in tones {
            let most = |i: usize| {
                let (mut a, mut b) = (0.0, 0.0);
                for (j, v) in x[i..(i + 960).min(x.len())].iter().enumerate() {
                    let w = TAU * f * j as f64 / RATE;
                    (a, b) = (a + v * w.cos(), b + v * w.sin());
                }
                a * a + b * b
            };
            let at: Vec<f64> = (0..x.len()).step_by(240).map(most).collect();
            let all = at.iter().sum::<f64>();
            out.extend([f, at.iter().enumerate().map(|(i, v)| i as f64 * 0.005 * v).sum::<f64>() / all]);
        }
        out
    }

    fn heard(words: &str, curve: Vec<[f64; 3]>) -> (Recipe, Vec<f64>) {
        let mut r = matter::read(words).unwrap().0;
        r.curve = curve;
        let x = render(&r).iter().map(|s| (s[0] + s[1]) as f64 / 2.0).collect();
        (r, x)
    }

    #[test]
    fn tyres_on_stones_are_tread_and_slaps_and_no_thunder() {
        const N: usize = 16384;
        let (_, x) = heard("tyres rolling on paving stones", vec![[0.0, 1.5, 0.0], [6.0, 1.5, 0.0], [6.5, 6.0, 0.0], [12.5, 6.0, 0.0]]);
        let hz = RATE / N as f64;
        let mut p = vec![0.0; N / 2];
        for from in (0..x.len() - N).step_by(N / 2) {
            waves(&x, from, N).iter().zip(&mut p).for_each(|(v, p)| *p += v);
        }
        let ear = |f: f64| (12194f64.powi(2) * f.powi(4) / ((f * f + 20.6f64.powi(2)) * ((f * f + 107.7f64.powi(2)) * (f * f + 737.9f64.powi(2))).sqrt() * (f * f + 12194f64.powi(2)))).powi(2);
        let (a, b) = p.iter().enumerate().skip((25.0 / hz) as usize).fold((0.0, 0.0), |(a, b), (k, v)| { let f = k as f64 * hz; (a + f.log2() * v * ear(f), b + v * ear(f)) });
        let middle = 2f64.powf(a / b);
        assert!((750.0..1000.0).contains(&middle), "the middle by ear is {middle:.0} Hz");
        let tone = (60..4000).map(|k| p[k] / (p[k - 40..k + 41].iter().sum::<f64>() / 81.0)).fold(0.0, f64::max);
        assert!(tone < 4.0, "a tone stands {:.1} dB above what is around it", 10.0 * tone.log10());
        let beat = |from: f64| {
            let e: Vec<f64> = x[span(from)..span(from + 5.0)].chunks(96).map(|c| c.iter().map(|v| v.abs()).sum::<f64>()).collect();
            let mean = e.iter().sum::<f64>() / e.len() as f64;
            let e: Vec<f64> = e.iter().map(|v| v / mean - 1.0).collect();
            let q = waves(&e, 0, 2048);
            let step = RATE / 96.0 / 2048.0;
            let share = |a: f64, b: f64| q[(a / step) as usize..(b / step) as usize].iter().sum::<f64>() / (b - a);
            share(8.0, 18.0) / share(36.0, 64.0)
        };
        let (slow, fast) = (beat(0.5), beat(7.0));
        assert!(slow > 2.0 * fast && slow > 1.0 && fast < 1.0, "slaps do not follow the speed: {slow:.2} and {fast:.2}");
    }

    #[test]
    fn tyres_lie_under_a_hit_at_any_speed() {
        let loud = |x: &[f64]| weigh(x, x);
        let (_, hit) = heard("cardboard box on stone", vec![]);
        for v in [1.0, 3.0, 6.0, 15.0, 30.0] {
            for on in ["asphalt", "paving stones"] {
                let (_, x) = heard(&format!("tyres rolling on {on}"), vec![[0.0, v, 0.0], [3.0, v, 0.0]]);
                let under = 20.0 * (loud(&hit) / loud(&x)).log10();
                assert!(under > 10.0, "{on} at {v} m/s: only {under:.1} dB under the hit");
            }
            for joint in [0.37, 0.87] {
                let mut r = matter::read("tyres rolling on paving stones").unwrap().0;
                (r.curve, r.joint) = (vec![[0.0, v, 0.0], [3.0, v, 0.0]], Some(joint));
                let x: Vec<f64> = render(&r).iter().map(|s| (s[0] + s[1]) as f64 / 2.0).collect();
                let under = 20.0 * (loud(&hit) / loud(&x)).log10();
                assert!(under > 10.0, "stones of {joint} m at {v} m/s: only {under:.1} dB under the hit");
            }
        }
    }

    #[test]
    fn only_tyres_on_a_hard_ground_are_a_road() {
        let road = |w: &str| stones(&matter::read(w).unwrap().0);
        assert_eq!([road("tyres rolling on asphalt"), road("tire rolling on cobbles"), road("tyres rolling on brick")], [Some(0.0), Some(0.12), Some(0.2)]);
        for w in ["rubber ball rolling on stone", "tyres rolling on grass", "tyres rolling on wood", "tyres sliding on asphalt", "tyre on concrete", "steel ball rolling on asphalt"] {
            assert_eq!(road(w), None, "{w}");
        }
    }

    #[test]
    fn struck_sounds_stay_as_they_are() {
        let kept: [(&str, [f64; 12]); 3] = [
            ("steel spoon on stone", [0.8139, -19.8230, 41.3705, 37.0183, 28.8555, 16.6451, 431.2867, 0.0822, 686.3841, 0.0609, 1191.8984, 0.0568]),
            ("wooden crate on wood", [0.1795, 3.2052, 24.0873, 14.9044, -0.0234, -12.7207, 261.2468, 0.0142, 319.0964, 0.0066, 434.9220, 0.0079]),
            ("glass on wood", [0.5465, -10.9330, 39.7045, 35.3440, 28.5623, 12.2715, 649.9356, 0.0339, 1816.4688, 0.0264, 3484.4024, 0.0136]),
        ];
        for (words, want) in kept {
            let now = numbers(words);
            for (i, (a, b)) in now.iter().zip(want).enumerate() {
                let (what, least) = match i { 0 => ("length in s", 0.001), 1..=5 => ("level of a band in dB", 0.02), i if i % 2 == 0 => ("pitch of a tone in Hz", b * 0.0005), _ => ("time of a tone in s", 0.0005) };
                assert!((a - b).abs() <= least, "{words}: {what} is {a:.4}, it was {b:.4}. A film that is made again would sound different. If that is wanted, say so and put the new numbers here: {now:.4?}");
            }
        }
    }
}
