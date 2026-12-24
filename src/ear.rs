use std::f64::consts::{PI, TAU};

pub const RATE: f64 = 48000.0;
pub const FULL: f64 = 83.0;
const BANDS: usize = 28;
const CORES: usize = 20;
const LOW: usize = 13;
const WIDE: usize = 16;
const ROUGH: f64 = 1.0 / 1.06;
const FLUTTER: f64 = 1.0 / 4.71;
const GRAIN: usize = 4096;
const CLEAR: f64 = 1.09;
pub const STEPS: usize = 240;

const RAISE: [f64; 8] = [45.0, 55.0, 65.0, 71.0, 80.0, 90.0, 100.0, 120.0];
const BASS: [[f64; 11]; 8] = [
    [-32.0, -24.0, -16.0, -10.0, -5.0, 0.0, -7.0, -3.0, 0.0, -2.0, 0.0],
    [-29.0, -22.0, -15.0, -10.0, -4.0, 0.0, -7.0, -2.0, 0.0, -2.0, 0.0],
    [-27.0, -19.0, -14.0, -9.0, -4.0, 0.0, -6.0, -2.0, 0.0, -2.0, 0.0],
    [-25.0, -17.0, -12.0, -9.0, -3.0, 0.0, -5.0, -2.0, 0.0, -2.0, 0.0],
    [-23.0, -16.0, -11.0, -7.0, -3.0, 0.0, -4.0, -1.0, 0.0, -1.0, 0.0],
    [-20.0, -14.0, -10.0, -6.0, -3.0, 0.0, -4.0, -1.0, 0.0, -1.0, 0.0],
    [-18.0, -12.0, -9.0, -6.0, -2.0, 0.0, -3.0, -1.0, 0.0, -1.0, 0.0],
    [-15.0, -10.0, -8.0, -4.0, -2.0, 0.0, -3.0, -1.0, 0.0, -1.0, 0.0],
];
const QUIET: [f64; CORES] = [30.0, 18.0, 12.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0];
const PASS: [f64; CORES] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.5, -1.6, -3.2, -5.4, -5.6, -4.0, -1.5, 2.0, 5.0, 12.0];
const FIT: [f64; CORES] = [-0.25, -0.6, -0.8, -0.8, -0.5, 0.0, 0.5, 1.1, 1.5, 1.7, 1.8, 1.8, 1.7, 1.6, 1.4, 1.2, 0.8, 0.5, 0.0, -0.5];
const EDGES: [f64; 21] = [0.9, 1.8, 2.8, 3.5, 4.4, 5.4, 6.6, 7.9, 9.2, 10.6, 12.3, 13.8, 15.2, 16.7, 18.1, 19.3, 20.6, 21.8, 22.7, 23.6, 24.0];
const STAGES: [f64; 18] = [21.5, 18.0, 15.1, 11.5, 9.0, 6.1, 4.4, 3.1, 2.13, 1.36, 0.82, 0.42, 0.30, 0.22, 0.15, 0.10, 0.035, 0.0];
const SLOPES: [[f64; 8]; 18] = [
    [13.00, 8.20, 6.30, 5.50, 5.50, 5.50, 5.50, 5.50],
    [9.00, 7.50, 6.00, 5.10, 4.50, 4.50, 4.50, 4.50],
    [7.80, 6.70, 5.60, 4.90, 4.40, 3.90, 3.90, 3.90],
    [6.20, 5.40, 4.60, 4.00, 3.50, 3.20, 3.20, 3.20],
    [4.50, 3.80, 3.60, 3.20, 2.90, 2.70, 2.70, 2.70],
    [3.70, 3.00, 2.80, 2.35, 2.20, 2.20, 2.20, 2.20],
    [2.90, 2.30, 2.10, 1.90, 1.80, 1.70, 1.70, 1.70],
    [2.40, 1.70, 1.50, 1.35, 1.30, 1.30, 1.30, 1.30],
    [1.95, 1.45, 1.30, 1.15, 1.10, 1.10, 1.10, 1.10],
    [1.50, 1.20, 0.94, 0.86, 0.82, 0.82, 0.82, 0.82],
    [0.72, 0.67, 0.64, 0.63, 0.62, 0.62, 0.62, 0.62],
    [0.59, 0.53, 0.51, 0.50, 0.42, 0.42, 0.42, 0.42],
    [0.40, 0.33, 0.26, 0.24, 0.24, 0.22, 0.22, 0.22],
    [0.27, 0.21, 0.20, 0.18, 0.17, 0.17, 0.17, 0.17],
    [0.16, 0.15, 0.14, 0.12, 0.11, 0.11, 0.11, 0.11],
    [0.12, 0.11, 0.10, 0.08, 0.08, 0.08, 0.08, 0.08],
    [0.09, 0.08, 0.07, 0.06, 0.06, 0.06, 0.06, 0.05],
    [0.06, 0.05, 0.03, 0.02, 0.02, 0.02, 0.02, 0.02],
];

pub fn middle(band: usize) -> f64 {
    1000.0 * 10f64.powf((band as f64 - 16.0) / 10.0)
}

type Three = [[f64; 3]; 3];

fn band_filter(mid: f64, rate: f64) -> Three {
    let edge = |f: f64| 2.0 * rate * (PI * f / rate).tan();
    let half = 10f64.powf(0.05);
    let (lo, hi) = (edge(mid / half), edge(mid * half));
    let (wide, centre) = (hi - lo, lo * hi);
    let root = |re: f64, im: f64| {
        let r = re.hypot(im).sqrt();
        let a = im.atan2(re) / 2.0;
        (r * a.cos(), r * a.sin())
    };
    let pole = |re: f64, im: f64| {
        let (dr, di) = (2.0 * rate - re, -im);
        let (nr, ni) = (2.0 * rate + re, im);
        let d = dr * dr + di * di;
        ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d)
    };
    let mut out = [[0.0; 3]; 3];
    let mut k = 0;
    for (pr, pi) in [(-1.0, 0.0), (-0.5, 0.75f64.sqrt())] {
        let (br, bi) = (pr * wide / 2.0, pi * wide / 2.0);
        let (sr, si) = root(br * br - bi * bi - centre, 2.0 * br * bi);
        for sign in if pi == 0.0 { &[1.0][..] } else { &[1.0, -1.0][..] } {
            let (zr, zi) = pole(br + sign * sr, bi + sign * si);
            out[k] = [1.0, -2.0 * zr, zr * zr + zi * zi];
            k += 1;
        }
    }
    let w = TAU * mid / rate;
    for f in &mut out {
        let (nr, ni) = (1.0 - (2.0 * w).cos(), (2.0 * w).sin());
        let (dr, di) = (1.0 + f[1] * w.cos() + f[2] * (2.0 * w).cos(), -f[1] * w.sin() - f[2] * (2.0 * w).sin());
        f[0] = (dr.hypot(di) / nr.hypot(ni)).max(1e-30);
    }
    out
}

struct Bank<const N: usize> {
    g: [[f32; N]; 3],
    a: [[f32; N]; 3],
    b: [[f32; N]; 3],
    s: [[[f32; N]; 2]; 3],
    keep: [f32; N],
    held: [[f32; N]; 3],
}

impl<const N: usize> Bank<N> {
    fn new(from: usize, count: usize, rate: f64) -> Bank<N> {
        let mut x = Bank { g: [[0.0; N]; 3], a: [[0.0; N]; 3], b: [[0.0; N]; 3], s: [[[0.0; N]; 2]; 3], keep: [0.0; N], held: [[0.0; N]; 3] };
        for i in 0..count {
            let mid = middle(from + i);
            for (k, f) in band_filter(mid, rate).iter().enumerate() {
                (x.g[k][i], x.a[k][i], x.b[k][i]) = (f[0] as f32, f[1] as f32, f[2] as f32);
            }
            x.keep[i] = (1.0 - (-1.0 / rate / (2.0 / (3.0 * mid.min(1000.0)))).exp()) as f32;
        }
        x
    }

    #[inline(always)]
    fn feed(&mut self, data: &[f32]) {
        for &v in data {
            let mut x = [v; N];
            for k in 0..3 {
                let [s0, s1] = &mut self.s[k];
                for i in 0..N {
                    let y = self.g[k][i] * x[i] + s0[i];
                    s0[i] = s1[i] - self.a[k][i] * y;
                    s1[i] = -self.g[k][i] * x[i] - self.b[k][i] * y;
                    x[i] = y;
                }
            }
            for i in 0..N {
                let mut y = x[i] * x[i];
                for h in &mut self.held {
                    h[i] += (y - h[i]) * self.keep[i];
                    y = h[i];
                }
            }
        }
        self.s.as_flattened_mut().as_flattened_mut().iter_mut().chain(self.held.as_flattened_mut()).for_each(|v| if v.abs() < 1e-18 { *v = 0.0 });
    }
}

struct Thin {
    c: [[f64; 5]; 3],
    s: [[f64; 2]; 3],
}

impl Thin {
    fn new() -> Thin {
        let k = (PI * 900.0 / RATE).tan();
        let c = [0, 1, 2].map(|i| {
            let q = 2.0 * (PI * (2 * i + 1) as f64 / 12.0).cos();
            let n = 1.0 / (1.0 + q * k + k * k);
            [k * k * n, 2.0 * k * k * n, k * k * n, 2.0 * (k * k - 1.0) * n, (1.0 - q * k + k * k) * n]
        });
        Thin { c, s: [[0.0; 2]; 3] }
    }

    fn step(&mut self, v: f32) -> f32 {
        let mut x = v as f64;
        for (c, s) in self.c.iter().zip(&mut self.s) {
            let y = c[0] * x + s[0];
            s[0] = c[1] * x - c[3] * y + s[1];
            s[1] = c[2] * x - c[4] * y;
            x = y;
        }
        x as f32
    }
}

pub fn powers(mono: &[f32]) -> Vec<[f32; BANDS]> {
    let mut low: Bank<WIDE> = Bank::new(0, LOW, RATE / 8.0);
    let mut high: Bank<WIDE> = Bank::new(LOW, BANDS - LOW, RATE);
    let mut thin = Thin::new();
    let mut out = Vec::with_capacity(mono.len() / 48 + 1);
    for part in mono.chunks(48) {
        high.feed(part);
        let mut few = [0f32; 6];
        for (i, v) in part.iter().enumerate() {
            let y = thin.step(*v);
            if i % 8 == 7 {
                few[i / 8] = y;
            }
        }
        low.feed(&few[..part.len() / 8]);
        let mut row = [0f32; BANDS];
        row[..LOW].copy_from_slice(&low.held[2][..LOW]);
        row[LOW..].copy_from_slice(&high.held[2][..BANDS - LOW]);
        out.push(row);
    }
    out
}

fn level(power: f64, full: f64) -> f64 {
    10.0 * power.max(1e-14).log10() + full
}

pub fn cores(row: &[f32; BANDS], full: f64) -> [f64; CORES] {
    let mut deep = [0.0; 3];
    for i in 0..11 {
        let l = level(row[i] as f64, full);
        let k = (0..7).find(|k| l <= RAISE[*k] - BASS[*k][i]).unwrap_or(7);
        deep[if i < 6 { 0 } else if i < 9 { 1 } else { 2 }] += 10f64.powf((l + BASS[k][i]) / 10.0);
    }
    let mut out = [0.0; CORES];
    for i in 0..CORES {
        let l = if i < 3 { 10.0 * deep[i].max(1e-14).log10() } else { level(row[i + 8] as f64, full) } - PASS[i];
        if l > QUIET[i] {
            let l = l - FIT[i];
            let base = 0.0635 * 10f64.powf(0.025 * QUIET[i]);
            out[i] = (base * ((0.75 + 0.25 * 10f64.powf((l - QUIET[i]) / 10.0)).sqrt().sqrt() - 1.0)).max(0.0);
        }
    }
    out[0] *= (0.4 + 0.32 * out[0].powf(0.2)).min(1.0);
    out
}

pub fn spread(core: &[f64; CORES], shape: &mut [f64; STEPS]) -> f64 {
    let (mut z, mut n, mut sum, mut k) = (0.0f64, 0.0f64, 0.0, 0usize);
    let mut put = |from: f64, to: f64, start: f64, slope: f64| {
        while k < STEPS && (k as f64 + 1.0) * 0.1 <= to + 1e-9 {
            shape[k] = (start - ((k as f64 + 1.0) * 0.1 - from) * slope).max(0.0);
            k += 1;
        }
    };
    for (i, edge) in EDGES.iter().enumerate() {
        let c = core.get(i).copied().unwrap_or(0.0);
        let side = i.saturating_sub(1).min(7);
        if n < c {
            n = c;
        }
        while z < *edge - 1e-12 {
            if n <= c {
                sum += c * (edge - z);
                put(z, *edge, c, 0.0);
                (z, n) = (*edge, c);
                break;
            }
            let stage = STAGES.iter().position(|s| n > *s).unwrap_or(17);
            let slope = SLOPES[stage][side];
            let floor = STAGES[stage].max(c);
            let long = (n - floor) / slope;
            let (to, end) = if z + long > *edge { (*edge, n - (edge - z) * slope) } else { (z + long, floor) };
            sum += (to - z) * (n + end) / 2.0;
            put(z, to, n, slope);
            (z, n) = (to, end);
        }
    }
    sum
}

pub fn bright(shape: &[f64; STEPS], sum: f64) -> f64 {
    let part: f64 = shape.iter().enumerate().map(|(i, n)| {
        let z = (i as f64 + 1.0) * 0.1;
        n * z * 0.1 * if z <= 15.8 { 1.0 } else { 0.15 * (0.42 * (z - 15.8)).exp() + 0.85 }
    }).sum();
    if sum > 0.0 { 0.11 * part / sum } else { 0.0 }
}

struct Fade {
    k: [f64; 6],
    up: [f64; CORES],
    side: [f64; CORES],
}

impl Fade {
    fn new(dt: f64) -> Fade {
        let (short, long, var) = (0.005f64, 0.015f64, 0.075f64);
        let (p, q) = ((var + long) / (var * short), 1.0 / (short * var));
        let d = (p * p / 4.0 - q).sqrt();
        let (a, b) = (-p / 2.0 + d, -p / 2.0 - d);
        let den = var * (a - b);
        let (ea, eb) = ((a * dt).exp(), (b * dt).exp());
        let (va, vb) = (var * a + 1.0, var * b + 1.0);
        Fade { k: [(ea - eb) / den, (vb * ea - va * eb) / den, (va * ea - vb * eb) / den, va * vb * (ea - eb) / den, (-dt / long).exp(), (-dt / var).exp()], up: [0.0; CORES], side: [0.0; CORES] }
    }

    fn step(&mut self, core: &mut [f64; CORES]) {
        for i in 0..CORES {
            let (x, u, s) = (core[i], self.up[i], self.side[i]);
            let (nu, ns) = if x < u {
                if u > s {
                    let y = (u * self.k[2] - s * self.k[3]).max(x);
                    (y, (u * self.k[0] - s * self.k[1]).min(y))
                } else {
                    let y = (u * self.k[4]).max(x);
                    (y, y)
                }
            } else {
                (x, ((s - x) * self.k[5] + x).min(x))
            };
            (self.up[i], self.side[i], core[i]) = (nu, ns, nu);
        }
    }
}

#[derive(Clone, Copy)]
struct Held([f64; 2]);

impl Held {
    fn step(&mut self, n: f64) -> f64 {
        self.0[0] += (n - self.0[0]) * (1.0 - (-0.002f64 / 0.0035).exp());
        self.0[1] += (n - self.0[1]) * (1.0 - (-0.002f64 / 0.070).exp());
        0.47 * self.0[0] + 0.53 * self.0[1]
    }
}

pub struct Loud {
    pub curve: Vec<f32>,
    pub most: f64,
    pub five: f64,
    pub sharp: f64,
    pub low: f64,
}

pub fn loud(rows: &[[f32; BANDS]], full: f64) -> Loud {
    let mut fade = Fade::new(0.001);
    let mut held = Held([0.0; 2]);
    let (mut curve, mut total, mut whole, mut edge) = (vec![], vec![0.0; STEPS], 0.0, 0.0);
    let mut shape = [0.0; STEPS];
    let mut last: Option<([f64; CORES], f64, f64)> = None;
    for (i, row) in rows.iter().enumerate() {
        let mut core = cores(row, full);
        fade.step(&mut core);
        if i % 2 == 1 {
            let same = last.filter(|l| l.0.iter().zip(&core).all(|(a, b)| (a - b).abs() <= 1e-4 * b));
            let (n, s) = match same {
                Some(l) => (l.1, l.2),
                None => {
                    let n = spread(&core, &mut shape);
                    let s = bright(&shape, n);
                    last = Some((core, n, s));
                    (n, s)
                }
            };
            total.iter_mut().zip(&shape).for_each(|(t, s)| *t += s);
            (whole, edge) = (whole + n, edge + n * s);
            curve.push(held.step(n) as f32);
        }
    }
    let mut order = curve.clone();
    order.sort_by(|a, b| b.total_cmp(a));
    let all: f64 = total.iter().sum::<f64>().max(1e-12);
    Loud { most: order.first().map_or(0.0, |v| *v as f64), five: order.get(order.len() / 20).map_or(0.0, |v| *v as f64), sharp: if whole > 0.0 { edge / whole } else { 0.0 }, low: total[..20].iter().sum::<f64>() / all, curve }
}

pub fn steady(row: &[f32; BANDS], full: f64) -> (f64, f64) {
    let mut shape = [0.0; STEPS];
    let n = spread(&cores(row, full), &mut shape);
    (n, bright(&shape, n))
}

fn swing(rows: &[[f32; BANDS]], full: f64, every: usize, beat: f64, q: f64, span: usize, cuts: usize, weigh: fn(f64) -> f64) -> f64 {
    let rate = 1000.0 / every as f64;
    let few: Vec<[f32; BANDS]> = rows.chunks(every).map(|c| { let mut r = [0f32; BANDS]; c.iter().for_each(|x| (0..BANDS).for_each(|i| r[i] += x[i] / c.len() as f32)); r }).collect();
    if few.len() < span {
        return 0.0;
    }
    let w = TAU * beat / rate;
    let alpha = w.sin() / 2.0 / q;
    let (b, a1, a2) = (alpha / (1.0 + alpha), -2.0 * w.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha));
    let tones: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = (6..BANDS).map(|i| {
        let e: Vec<f32> = few.iter().map(|r| r[i].max(0.0).sqrt()).collect();
        let (mut s0, mut s1) = (0.0f64, 0.0f64);
        let first = e[0] as f64;
        let m = e.iter().map(|v| {
            let x = *v as f64 - first;
            let y = b * x + s0;
            s0 = s1 - a1 * y;
            s1 = -b * x - a2 * y;
            y as f32
        }).collect::<Vec<f32>>();
        let turn = (rate / w.sin() / rate) as f32;
        let side = (0..m.len()).map(|i| (m[(i + 1).min(m.len() - 1)] - m[i.saturating_sub(1)]) * 0.5 * turn).collect();
        (e, m, side)
    }).collect();
    let floor = 10f32.powf(((8.0 - full) / 20.0) as f32);
    let (mut sum, mut all) = (0.0, 1e-20);
    for from in (0..=few.len() - span).step_by(span / 2) {
        let bits: Vec<f32> = few[from..from + span].chunks(span / cuts).take(cuts).map(|c| c.iter().flatten().sum()).collect();
        if bits.iter().copied().fold(f32::MAX, f32::min) < bits.iter().copied().fold(0.0, f32::max) * 0.05 {
            all += 1e-6;
            continue;
        }
        let part: Vec<(f64, &[f32], f64)> = tones.iter().map(|(e, m, _)| {
            let (e, m) = (&e[from..from + span], &m[from..from + span]);
            let mean = e.iter().sum::<f32>() / span as f32;
            let power: f64 = m.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / span as f64;
            (if mean > floor { ((2.0 * power).sqrt() / mean as f64).min(1.0) } else { 0.0 }, m, power)
        }).collect();
        let most = tones.iter().map(|t| t.0[from..from + span].iter().sum::<f32>()).fold(0.0, f32::max);
        let alike = |i: usize, j: usize| {
            let dot = |b: &[f32]| part[i].1.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() as f64 / span as f64;
            (dot(part[j].1).hypot(dot(&tones[j].2[from..from + span])) / (part[i].2 * part[j].2).sqrt().max(1e-24)).clamp(0.0, 1.0)
        };
        let found: f64 = (0..part.len()).map(|i| {
            let near = tones[i].0[from..from + span].iter().sum::<f32>() > most * 0.01;
            if part[i].0 < 0.02 || !near {
                return 0.0;
            }
            let k = if i == 0 { alike(0, 1).powi(2) } else if i + 1 == part.len() { alike(i, i - 1).powi(2) } else { alike(i, i - 1) * alike(i, i + 1) };
            (part[i].0 * k).powi(2) * weigh(middle(i + 6))
        }).sum();
        let heft = (most as f64 / span as f64).sqrt();
        (sum, all) = (sum + found * heft, all + heft);
    }
    sum / all
}

pub fn rough(rows: &[[f32; BANDS]], full: f64) -> Option<f64> {
    (rows.len() >= 200).then(|| ROUGH * swing(rows, full, 1, 85.0, 0.6, 200, 4, |f| 1.0 / (1.0 + (f / 2500.0).powf(1.5) + (400.0 / f).powi(2))))
}

pub fn flutter(rows: &[[f32; BANDS]], full: f64) -> Option<f64> {
    (rows.len() >= 1500).then(|| FLUTTER * swing(rows, full, 10, 4.0, 0.8, 150, 3, |_| 1.0))
}

pub struct Turn {
    n: usize,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Turn {
    pub fn new(n: usize) -> Turn {
        Turn { n, re: (0..n / 2).map(|k| (TAU * k as f64 / n as f64).cos() as f32).collect(), im: (0..n / 2).map(|k| -(TAU * k as f64 / n as f64).sin() as f32).collect() }
    }

    pub fn run(&self, re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / 2 / half;
            for start in (0..n).step_by(half * 2) {
                let (ra, rb) = re[start..start + half * 2].split_at_mut(half);
                let (ia, ib) = im[start..start + half * 2].split_at_mut(half);
                for k in 0..half {
                    let (c, s) = (self.re[k * step], self.im[k * step]);
                    let (x, y) = (rb[k] * c - ib[k] * s, rb[k] * s + ib[k] * c);
                    (rb[k], ib[k]) = (ra[k] - x, ia[k] - y);
                    (ra[k], ia[k]) = (ra[k] + x, ia[k] + y);
                }
            }
            half *= 2;
        }
    }
}

pub struct Tone {
    pub clear: f64,
    pub hz: f64,
}

fn thirds(p: &[f64]) -> [f32; BANDS] {
    let hz = RATE / GRAIN as f64;
    std::array::from_fn(|i| {
        let half = 10f64.powf(0.05);
        let (a, b) = (middle(i) / half / hz, middle(i) * half / hz);
        let mut sum = 0.0;
        for k in a.floor() as usize..=(b.ceil() as usize).min(p.len() - 1) {
            let part = (b.min(k as f64 + 0.5) - a.max(k as f64 - 0.5)).clamp(0.0, 1.0);
            sum += p[k] * part;
        }
        sum as f32
    })
}

pub fn tone(mono: &[f32], full: f64) -> Tone {
    let turn = Turn::new(GRAIN);
    let window: Vec<f32> = (0..GRAIN).map(|i| (0.5 - 0.5 * (TAU * i as f64 / GRAIN as f64).cos()) as f32).collect();
    let hz = RATE / GRAIN as f64;
    let top = mono.iter().enumerate().fold((0, 0f32), |b, (i, v)| if v.abs() > b.1 { (i, v.abs()) } else { b }).0 % (GRAIN / 2);
    let frames = mono.len().div_ceil(GRAIN / 2) + 2;
    let (mut sum, mut heft, mut best) = (0.0, 1e-12, (0.0, 0.0));
    for pair in (0..frames).collect::<Vec<_>>().chunks(2) {
        let get = |f: Option<&usize>, i: usize| f.and_then(|f| (f * GRAIN / 2 + i + top).checked_sub(GRAIN)).and_then(|at| mono.get(at)).copied().unwrap_or(0.0) * window[i];
        let mut re: Vec<f32> = (0..GRAIN).map(|i| get(pair.first(), i)).collect();
        let mut im: Vec<f32> = (0..GRAIN).map(|i| get(pair.get(1), i)).collect();
        turn.run(&mut re, &mut im);
        for side in 0..pair.len() {
            let scale = 2.0 / 0.375 / (GRAIN as f64).powi(2);
            let p: Vec<f64> = (0..GRAIN / 2).map(|k| {
                let j = (GRAIN - k) % GRAIN;
                let (a, b) = if side == 0 { ((re[k] + re[j]) / 2.0, (im[k] - im[j]) / 2.0) } else { ((im[k] + im[j]) / 2.0, (re[j] - re[k]) / 2.0) };
                (a as f64).powi(2) * scale + (b as f64).powi(2) * scale
            }).collect();
            let whole = steady(&thirds(&p), full).0;
            if whole < 0.05 {
                continue;
            }
            let mut rest = p.clone();
            let mut found = vec![];
            for k in 4..GRAIN / 2 - 4 {
                let v = p[k];
                if v <= p[k - 1] || v < p[k + 1] || [k - 3, k - 4, k + 3, k + 4].iter().any(|j| v < p[*j] * 5.0) {
                    continue;
                }
                let own: f64 = p[k - 2..=k + 2].iter().sum();
                let f = k as f64 * hz;
                let wide = 25.0 + 75.0 * (1.0 + 1.4 * (f / 1000.0).powi(2)).powf(0.69);
                let reach = ((wide / 2.0 / hz) as usize).max(6);
                let (a, b) = (k.saturating_sub(reach), (k + reach).min(p.len() - 1));
                let near = p[a..=b].iter().sum::<f64>() - own;
                let over = 10.0 * (own / near.max(1e-16)).log10().min(8.0);
                let heard = 10.0 * own.max(1e-16).log10() + full - 3.64 * (f / 1000.0).powf(-0.8) + 6.5 * (-0.6 * (f / 1000.0 - 3.3).powi(2)).exp() - 0.001 * (f / 1000.0).powi(4);
                let stands = over.min(heard);
                if stands > 0.0 {
                    let at = 1.0 / (1.0 + 0.2 * (f / 700.0 + 700.0 / f).powi(2)).sqrt();
                    found.push((f, at.powf(0.29) * (1.0 - (-stands / 15.0).exp()).powf(0.29), own));
                    rest[k - 2..=k + 2].iter_mut().for_each(|x| *x = 0.0);
                }
            }
            let part = (1.0 - steady(&thirds(&rest), full).0 / whole).max(0.0);
            let weight = found.iter().map(|f| f.1 * f.1).sum::<f64>().sqrt().min(1.3);
            sum += CLEAR * weight.powf(0.29) * part.powf(0.79) * whole;
            heft += whole;
            for f in found {
                if f.2 > best.0 {
                    best = (f.2, f.0);
                }
            }
        }
    }
    Tone { clear: sum / heft, hz: best.1 }
}

pub struct Fall {
    pub hz: f64,
    pub part: f64,
    pub time: Option<f64>,
}

const LEAST_FALL: f64 = 20.0;

fn ground(e: &[f64], top: usize) -> f64 {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let tail = &e[top + (e.len() - top) * 9 / 10..];
    let before = &e[..top.saturating_sub(30)];
    let before = &before[before.len().saturating_sub(200)..];
    mean(tail).max(if before.len() >= 20 { mean(before) } else { 0.0 })
}

pub fn falls(rows: &[[f32; BANDS]], inside: usize) -> Vec<Fall> {
    let whole: f64 = rows.iter().flatten().map(|v| *v as f64).sum::<f64>().max(1e-20);
    (0..8).map(|o| {
        let bands = 1 + o * 3 + 2..(1 + o * 3 + 5).min(BANDS);
        let e: Vec<f64> = rows.iter().map(|r| r[bands.clone()].iter().map(|v| *v as f64).sum()).collect();
        let part = e.iter().sum::<f64>() / whole;
        let hz = 1000.0 * 2f64.powi(o as i32 - 4);
        let top = e[..inside.min(e.len())].iter().enumerate().fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a }).0;
        let floor = ground(&e[..inside.min(e.len())], top);
        let time = (part > 1e-5).then(|| {
            let end = (top + 10..e.len().saturating_sub(10)).step_by(5).find(|i| e[i - 10..i + 10].iter().sum::<f64>() / 20.0 < floor * 2.0).unwrap_or(e.len());
            let depth = 10.0 * (e[top] / floor.max(e[top] * 1e-9)).log10();
            if depth < LEAST_FALL + 5.0 {
                return None;
            }
            let mut left = 0.0;
            let mut back = vec![0.0; end - top];
            for i in (top..end).rev() {
                left += (e[i] - floor).max(-floor);
                back[i - top] = left;
            }
            let cross = |d: f64| back.iter().position(|v| *v < left * 10f64.powf(-d / 10.0));
            let (a, b) = (cross(5.0)?, cross(5.0 + 15.0)?);
            (b > a).then(|| ((b - a) as f64 * 0.001 * 4.0).max(9.0 / hz))
        }).flatten();
        Fall { hz, part, time }
    }).filter(|f| f.part > 0.0).collect()
}

pub struct Again {
    pub every: f64,
    pub same: bool,
}

pub fn again(mono: &[f32], curve: &[f32]) -> Option<Again> {
    let few: Vec<f32> = mono.chunks(8).map(|c| c.iter().sum::<f32>() / c.len() as f32).take(1 << 17).collect();
    let rate = RATE / 8.0;
    let n = few.len();
    if n < (0.2 * rate) as usize {
        return None;
    }
    let match_up = |x: &[f32], least: usize| -> Vec<f64> {
        let size = (x.len() * 2).next_power_of_two();
        let turn = Turn::new(size);
        let (mut re, mut im) = (x.to_vec(), vec![0.0; size]);
        re.resize(size, 0.0);
        turn.run(&mut re, &mut im);
        for i in 0..size {
            (re[i], im[i]) = (re[i] * re[i] + im[i] * im[i], 0.0);
        }
        turn.run(&mut re, &mut im);
        let mut run = vec![0.0f64; x.len() + 1];
        for i in 0..x.len() {
            run[i + 1] = run[i] + (x[i] as f64).powi(2);
        }
        let all = run[x.len()].max(1e-20);
        (0..=x.len() * 2 / 3).map(|l| {
            let (a, b) = (run[x.len() - l], all - run[l]);
            if l < least || a.min(b) < all * 0.15 { 0.0 } else { re[l] as f64 / size as f64 / (a * b).sqrt() }
        }).collect()
    };
    let r = match_up(&few, (0.05 * rate) as usize);
    let (lag, top) = r.iter().enumerate().fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
    if top > 0.9 {
        let near = (0.03 * rate) as usize;
        let around = (lag.saturating_sub(near)..lag.saturating_sub(near / 6)).chain(lag + near / 6..(lag + near).min(r.len())).map(|i| r[i].abs()).fold(0.0, f64::max);
        if around < top - 0.25 {
            return Some(Again { every: lag as f64 / rate, same: true });
        }
    }
    let mean = curve.iter().sum::<f32>() / curve.len().max(1) as f32;
    let beat: Vec<f32> = curve.iter().take(1 << 14).map(|v| v - mean).collect();
    let most = curve.iter().copied().fold(0.0, f32::max);
    if most < mean * 1.5 || beat.len() < 200 {
        return None;
    }
    let r = match_up(&beat, 40);
    let mut low = false;
    let mut best: Option<(usize, f64)> = None;
    for (i, v) in r.iter().enumerate().skip(40) {
        low |= *v < 0.2;
        if low && *v > 0.6 && best.is_none_or(|b| *v > b.1 + 0.03) {
            best = Some((i, *v));
        }
    }
    best.map(|b| Again { every: b.0 as f64 * 0.002, same: false })
}

pub struct Ear {
    pub long: f64,
    pub loud: Loud,
    pub rough: Option<f64>,
    pub flutter: Option<f64>,
    pub tone: Tone,
    pub attack: f64,
    pub falls: Vec<Fall>,
    pub again: Option<Again>,
    pub early: Option<f64>,
    pub peak: f64,
    pub start: f64,
    pub top: f64,
    pub middle: f64,
    pub hits: usize,
    pub steady: bool,
    pub law: Option<(f64, f64)>,
}

fn level_share(curve: &[f32]) -> f64 {
    let mut c = curve.to_vec();
    c.sort_by(f32::total_cmp);
    if c.is_empty() { 0.0 } else { c[c.len() / 5] as f64 / (c[c.len() * 9 / 10] as f64).max(1e-6) }
}

fn law(falls: &[Fall]) -> Option<(f64, f64)> {
    let p: Vec<(f64, f64)> = falls.iter().filter(|f| f.hz >= 400.0 && f.part > 1e-3).filter_map(|f| f.time.map(|t| (f.hz.ln(), t.max(1e-3).ln()))).collect();
    let n = p.len() as f64;
    if p.len() < 3 {
        return None;
    }
    let (mx, my) = (p.iter().map(|x| x.0).sum::<f64>() / n, p.iter().map(|x| x.1).sum::<f64>() / n);
    let slope = p.iter().map(|x| (x.0 - mx) * (x.1 - my)).sum::<f64>() / p.iter().map(|x| (x.0 - mx).powi(2)).sum::<f64>();
    Some((slope, (my + slope * (1000f64.ln() - mx)).exp()))
}

pub fn middle_of(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    (!v.is_empty()).then(|| v[v.len() / 2])
}

pub fn listen(data: &[[f32; 2]], full: f64) -> Ear {
    let both: f64 = data.iter().map(|s| (s[0] as f64).powi(2) + (s[1] as f64).powi(2)).sum::<f64>() / 2.0;
    let mut mono: Vec<f32> = data.iter().map(|s| (s[0] + s[1]) / 2.0).collect();
    let one: f64 = mono.iter().map(|v| (*v as f64).powi(2)).sum();
    if one < both * 0.01 {
        mono = data.iter().map(|s| s[0]).collect();
    }
    let own: f64 = mono.iter().map(|v| (*v as f64).powi(2)).sum();
    let scale = (both / own.max(1e-20)).sqrt() as f32;
    mono.iter_mut().for_each(|v| *v *= scale);
    let peak = data.iter().flatten().fold(0f32, |a, b| a.max(b.abs())) as f64;
    let mut hold = 0f32;
    let fine: Vec<f32> = mono.chunks(24).map(|c| { hold = c.iter().fold(hold * 0.97, |a, b| a.max(b.abs())); hold }).collect();
    let high = fine.iter().copied().fold(1e-9, f32::max);
    let up = fine.iter().position(|v| *v > high * 0.9).unwrap_or(0);
    let first = fine[..=up.min(fine.len().saturating_sub(1))].iter().rposition(|v| *v < high * 0.1).map_or(0, |i| i + 1);
    let begin = fine.iter().position(|v| *v > high * 0.03).unwrap_or(0);
    let last = fine.iter().rposition(|v| *v > high * 0.03).unwrap_or(0);
    let mut padded = mono.clone();
    padded.resize(mono.len() + 9600, 0.0);
    let rows = powers(&padded);
    let own = &rows[..(mono.len() / 48).max(1).min(rows.len())];
    let loud = loud(&rows, full);
    let (mut a, mut b) = (0.0, 1e-20);
    for r in own {
        for (i, v) in r.iter().enumerate() {
            a += middle(i).ln() * *v as f64;
            b += *v as f64;
        }
    }
    let energy: Vec<f64> = own.iter().map(|r| r.iter().map(|v| *v as f64).sum()).collect();
    let cut = ((up as f64 * 0.5) as usize + 80).min(energy.len());
    let inside = data.iter().rposition(|s| s[0].abs().max(s[1].abs()) > 1e-5).map_or(1, |i| i / 48 + 1);
    let sounding = &energy[..inside.min(energy.len())];
    let floor = if sounding.is_empty() { 0.0 } else { ground(sounding, (up / 2).min(sounding.len() - 1)) };
    let late = (energy[cut..].iter().sum::<f64>() - floor * sounding.len().saturating_sub(cut) as f64).max(0.0);
    let soon: f64 = energy[..cut].iter().sum();
    let mut hits = 0;
    let (mut slow, mut quiet) = (0.0f64, 40);
    let ceiling = energy.iter().copied().fold(0.0, f64::max);
    for e in &energy {
        quiet += 1;
        if *e > slow * 4.0 && *e > ceiling * 0.003 && quiet > 40 {
            (hits, quiet) = (hits + 1, 0);
        }
        slow = (slow * 0.97).max(*e);
    }
    let falls = falls(&rows, inside);
    let law = law(&falls);
    Ear {
        steady: energy.len() > 400 && level_share(&loud.curve[..(own.len() / 2).min(loud.curve.len())]) > 0.6,
        law,
        long: (last + 1 - begin.min(last)) as f64 * 0.0005,
        rough: rough(own, full),
        flutter: flutter(own, full),
        tone: tone(&mono, full),
        attack: (up - first.min(up)) as f64 * 0.0005,
        falls,
        again: again(&mono, &loud.curve[..(own.len() / 2).min(loud.curve.len())]),
        early: (late > soon * 1e-6).then(|| 10.0 * (soon / late).log10()),
        peak: 20.0 * peak.max(1e-9).log10(),
        start: begin as f64 * 0.0005,
        top: up as f64 * 0.0005,
        middle: (a / b).exp(),
        hits,
        loud,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone_of(hz: f64, db: f64, long: f64, beat: f64) -> Vec<f32> {
        let loud = 10f64.powf((db - FULL) / 20.0) * 2f64.sqrt();
        (0..(long * RATE) as usize).map(|i| i as f64 / RATE).map(|t| (loud * (1.0 + if beat > 0.0 { (TAU * beat * t).sin() } else { 0.0 }) * (TAU * hz * t).sin()) as f32).collect()
    }

    fn noise(db: f64, long: f64) -> Vec<f32> {
        let mut x = 0x1234_5678_9abcu64;
        let loud = 10f64.powf((db - FULL) / 20.0) * 3f64.sqrt();
        (0..(long * RATE) as usize).map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (((x >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * loud) as f32
        }).collect()
    }

    fn near(got: f64, want: f64, share: f64, least: f64) {
        assert!((got - want).abs() <= (want * share).max(least), "{got} is not {want}");
    }

    #[test]
    fn loudness_meets_the_published_values() {
        let thirds = [-60.0, -60.0, 78.0, 79.0, 89.0, 72.0, 80.0, 89.0, 75.0, 87.0, 85.0, 79.0, 86.0, 80.0, 71.0, 70.0, 72.0, 71.0, 72.0, 74.0, 69.0, 65.0, 67.0, 77.0, 68.0, 58.0, 45.0, 30.0f64];
        near(steady(&std::array::from_fn(|i| 10f64.powf((thirds[i] - FULL) / 10.0) as f32), FULL).0, 83.296, 0.01, 0.0);
        for (hz, db, want) in [(250.0, 80.0, 14.655), (1000.0, 60.0, 4.0192), (4000.0, 40.0, 1.5494)] {
            near(loud(&powers(&tone_of(hz, db, 1.5, 0.0)), FULL).five, want, 0.05, 0.1);
        }
        for (ms, want) in [(10.0, 4.2998), (50.0, 5.975), (500.0, 8.077)] {
            let mut bit = tone_of(1000.0, 70.0, ms / 1000.0, 0.0);
            let n = bit.len();
            for i in 0..96 {
                let g = (0.5 - 0.5 * (PI * i as f64 / 96.0).cos()) as f32;
                bit[i] *= g;
                bit[n - 1 - i] *= g;
            }
            let mut all = vec![0f32; 4800];
            all.extend(bit);
            all.resize(40_000, 0.0);
            near(loud(&powers(&all), FULL).most, want, 0.05, 0.1);
        }
    }

    #[test]
    fn sharpness_roughness_wavering_and_pitch_have_their_units() {
        let one = powers(&tone_of(1000.0, 60.0, 1.0, 0.0));
        near(loud(&one, FULL).sharp, 1.0, 0.05, 0.0);
        near(rough(&powers(&tone_of(1000.0, 60.0, 1.0, 70.0)), FULL).unwrap(), 1.0, 0.05, 0.0);
        near(flutter(&powers(&tone_of(1000.0, 60.0, 6.0, 4.0)), FULL).unwrap(), 1.0, 0.05, 0.0);
        assert!(rough(&one, FULL).unwrap() < 0.1 && rough(&powers(&noise(60.0, 1.0)), FULL).unwrap() < 0.1);
        assert!(tone(&tone_of(1000.0, 60.0, 1.0, 0.0), FULL).clear > 0.9 && tone(&noise(60.0, 1.0), FULL).clear < 0.1);
        near(tone(&tone_of(1000.0, 60.0, 1.0, 0.0), FULL).hz, 1000.0, 0.02, 0.0);
    }

    #[test]
    fn decay_and_exact_repeats_are_found() {
        let ring: Vec<[f32; 2]> = tone_of(1000.0, 70.0, 1.2, 0.0).iter().enumerate().map(|(i, v)| [v * (-6.9078 * i as f32 / 48000.0 / 0.5).exp(); 2]).collect();
        let e = listen(&ring, FULL);
        near(e.falls.iter().find(|f| f.hz == 1000.0).unwrap().time.unwrap(), 0.5, 0.05, 0.0);
        assert!(e.again.is_none());
        let bit = noise(60.0, 0.42);
        let looped: Vec<[f32; 2]> = (0..4).flat_map(|_| bit.iter().map(|v| [*v; 2])).collect();
        let a = listen(&looped, FULL).again.unwrap();
        assert!(a.same, "not found as exact");
        near(a.every, 0.42, 0.01, 0.0);
        assert!(listen(&noise(60.0, 2.0).iter().map(|v| [*v; 2]).collect::<Vec<_>>(), FULL).again.is_none());
    }

    #[test]
    fn a_sound_is_the_same_wherever_it_lies_in_the_file() {
        let ding = |hz: f64, before: usize| -> Vec<[f32; 2]> {
            let mut d = vec![[0f32; 2]; before];
            d.extend((0..9600).map(|i| { let t = i as f64 / RATE; [(0.3 * (-t * 60.0).exp() * (TAU * hz * t).sin()) as f32; 2] }));
            d.resize(before + 24000, [0.0; 2]);
            d
        };
        for hz in [700.0, 1900.0] {
            let all: Vec<Ear> = (0..12).map(|k| listen(&ding(hz, 2400 + k * 701), FULL)).collect();
            for e in &all {
                near(e.tone.clear, all[0].tone.clear, 0.0, 0.12);
                near(e.loud.sharp, all[0].loud.sharp, 0.05, 0.0);
                near(e.loud.most, all[0].loud.most, 0.05, 0.0);
            }
        }
    }

    #[test]
    fn a_decay_is_only_told_when_it_was_heard_above_the_background() {
        let hiss = noise(30.0, 1.5);
        let make = |t60: f64, loud: f64| -> Vec<[f32; 2]> {
            let burst = noise(loud, 1.5);
            (0..hiss.len()).map(|i| { let t = i as f64 / RATE - 0.2; let g = if t < 0.0 { 0.0 } else { 10f64.powf(-3.0 * t / t60) as f32 }; [hiss[i] + burst[i] * g; 2] }).collect()
        };
        let at = |e: &Ear, hz: f64| e.falls.iter().find(|f| (f.hz / hz - 1.0).abs() < 0.1).unwrap().time;
        for t60 in [0.2, 0.5, 1.0] {
            let e = listen(&make(t60, 80.0), FULL);
            for hz in [1000.0, 2000.0, 4000.0] {
                near(at(&e, hz).unwrap(), t60, 0.25, 0.0);
            }
        }
        let e = listen(&make(0.05, 45.0), FULL);
        assert!([500.0, 1000.0, 2000.0, 4000.0].iter().all(|hz| at(&e, *hz).is_none()));
    }
}
