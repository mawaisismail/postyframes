use std::f64::consts::{FRAC_PI_2, LN_2, PI};

const HIGH: f64 = 1.5707963267341256;
const LOW: f64 = 6.077100506506192e-11;

pub fn sin_cos(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let k = (x / FRAC_PI_2).round();
    let r = (x - k * HIGH) - k * LOW;
    let z = r * r;
    let (mut s, mut c) = (1.0, 1.0);
    for n in (1..=9).rev() {
        let n = n as f64;
        s = 1.0 - z * s / ((2.0 * n) * (2.0 * n + 1.0));
        c = 1.0 - z * c / ((2.0 * n - 1.0) * (2.0 * n));
    }
    let s = r * s;
    match k.rem_euclid(4.0) as i32 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

pub fn sin(x: f64) -> f64 {
    sin_cos(x).0
}

pub fn cos(x: f64) -> f64 {
    sin_cos(x).1
}

pub fn tan(x: f64) -> f64 {
    let (s, c) = sin_cos(x);
    s / c
}

pub fn atan2(s: f64, c: f64) -> f64 {
    let r = (s * s + c * c).sqrt();
    if r == 0.0 || !r.is_finite() {
        return 0.0;
    }
    let (s, c) = (s / r, c / r);
    let (low, high) = (s.abs().min(c.abs()), s.abs().max(c.abs()));
    let k = low / high;
    let a = k * (0.9724 - 0.1919 * k * k);
    let a = if s.abs() > c.abs() { FRAC_PI_2 - a } else { a };
    let a = if c < 0.0 { PI - a } else { a };
    let mut a = if s < 0.0 { -a } else { a };
    for _ in 0..3 {
        let (sa, ca) = sin_cos(a);
        a += s * ca - c * sa;
    }
    a
}

pub fn asin(x: f64) -> f64 {
    let x = x.clamp(-1.0, 1.0);
    atan2(x, ((1.0 - x) * (1.0 + x)).sqrt())
}

pub fn exp(x: f64) -> f64 {
    if x.is_nan() || x > 709.0 {
        return if x.is_nan() { x } else { f64::INFINITY };
    }
    if x < -740.0 {
        return 0.0;
    }
    let k = (x / LN_2).round();
    let r = (x - k * 0.693147180369123816490) - k * 1.90821492927058770002e-10;
    let mut s = 1.0;
    for n in (1..=14).rev() {
        s = 1.0 + r * s / n as f64;
    }
    let half = (k / 2.0).floor();
    let two = |k: f64| f64::from_bits(((1023 + k as i64) as u64) << 52);
    s * two(half) * two(k - half)
}

pub fn ln(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return if x == 0.0 { f64::NEG_INFINITY } else if x > 0.0 { x } else { f64::NAN };
    }
    let (x, more) = if x < f64::MIN_POSITIVE { (x * 18014398509481984.0, -54.0) } else { (x, 0.0) };
    let bits = x.to_bits();
    let mut k = ((bits >> 52) as i64 - 1023) as f64 + more;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > std::f64::consts::SQRT_2 {
        (m, k) = (m / 2.0, k + 1.0);
    }
    let u = (m - 1.0) / (m + 1.0);
    let z = u * u;
    let mut s = 0.0;
    for n in (0..=11).rev() {
        s = s * z + 1.0 / (2 * n + 1) as f64;
    }
    2.0 * u * s + k * 1.90821492927058770002e-10 + k * 0.693147180369123816490
}

pub fn pow(a: f64, b: f64) -> f64 {
    if b == b.round() && b.abs() <= 64.0 {
        let (mut n, mut p, mut out) = (b.abs() as u32, a, 1.0);
        while n > 0 {
            if n & 1 == 1 {
                out *= p;
            }
            p *= p;
            n >>= 1;
        }
        return if b < 0.0 { 1.0 / out } else { out };
    }
    if b == 0.5 && a >= 0.0 {
        return a.sqrt();
    }
    if a < 0.0 {
        return if b == b.round() { exp(b * ln(-a)) * if b.rem_euclid(2.0) == 1.0 { -1.0 } else { 1.0 } } else { f64::NAN };
    }
    if a == 0.0 { if b > 0.0 { 0.0 } else { f64::INFINITY } } else { exp(b * ln(a)) }
}

pub fn hypot(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}
