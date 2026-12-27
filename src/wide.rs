use super::{Nook, Rig, ShadowMap, Skin, Soft, Sub, Surface, V3, World, chip::Job};
use fearless_simd::{Level, Simd, dispatch, f32x4, f32x8, i32x4, i32x8, mask32x8, prelude::*, u32x8};

const N: usize = 8;

macro_rules! three {
    ($c:ident, $e:expr) => {
        [{ let $c = 0usize; $e }, { let $c = 1usize; $e }, { let $c = 2usize; $e }]
    };
}

macro_rules! eight {
    ($c:ident, $e:expr) => {
        [{ let $c = 0usize; $e }, { let $c = 1usize; $e }, { let $c = 2usize; $e }, { let $c = 3usize; $e }, { let $c = 4usize; $e }, { let $c = 5usize; $e }, { let $c = 6usize; $e }, { let $c = 7usize; $e }]
    };
}

type F<S> = f32x8<S>;
type V<S> = [f32x8<S>; 3];

#[derive(Clone, Copy)]
pub(super) struct Want {
    pub id: u32,
    pub k: V3,
    pub soft: Soft,
}

pub(super) struct Queue {
    who: (u32, u16),
    pub wants: Vec<Want>,
    pub to: Vec<(usize, u16)>,
}

impl Queue {
    pub fn of<'a>(all: &'a mut Vec<Queue>, sb: &Sub) -> &'a mut Queue {
        let who = (sb.who, sb.mat);
        let at = all.iter().position(|q| q.who == who).unwrap_or_else(|| {
            all.push(Queue { who, wants: Vec::with_capacity(N), to: Vec::with_capacity(N) });
            all.len() - 1
        });
        &mut all[at]
    }
}

pub(super) struct Desk<'a> {
    pub world: &'a World,
    pub job: &'a Job<'a>,
    pub tall: usize,
    pub near: f32,
    pub flat: Option<V3>,
    pub back: &'a (dyn Fn(V3) -> Option<V3> + 'a),
    pub level: Option<Level>,
}

pub(super) fn level() -> Option<Level> {
    static LEVEL: std::sync::LazyLock<Option<Level>> = std::sync::LazyLock::new(|| std::env::var("PF_DRAW").map_or(true, |v| v != "plain").then(Level::new));
    *LEVEL
}

impl Desk<'_> {
    pub fn takes(&self, sb: &Sub) -> bool {
        let th = &self.world.things[sb.who as usize];
        let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
        self.level.is_some() && (th.live.is_none() || sb.mat > 0) && th.sea.is_none() && th.flame.is_none() && th.emit.is_none() && !mat.glow && !mat.blend && self.job.lamps.len() <= 4
    }

    pub fn shade(&self, wants: &[Want], out: &mut Vec<V3>) {
        out.clear();
        let Some(level) = self.level else { return };
        for part in wants.chunks(N) {
            let got = dispatch!(level, s => eight(s, self, part));
            out.extend_from_slice(&got[..part.len()]);
        }
    }
}

#[inline(always)]
fn tie<T>(f: T) -> T {
    f
}

#[inline(always)]
fn all<S: Simd>(s: S, v: f32) -> F<S> {
    F::splat(s, v)
}

#[inline(always)]
fn put<S: Simd>(s: S, v: V3) -> V<S> {
    [all(s, v[0]), all(s, v[1]), all(s, v[2])]
}

#[inline(always)]
fn add<S: Simd>(a: V<S>, b: V<S>) -> V<S> {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline(always)]
fn sub<S: Simd>(a: V<S>, b: V<S>) -> V<S> {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn mul<S: Simd>(a: V<S>, k: F<S>) -> V<S> {
    [a[0] * k, a[1] * k, a[2] * k]
}

#[inline(always)]
fn dot<S: Simd>(a: V<S>, b: V<S>) -> F<S> {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn cross<S: Simd>(a: V<S>, b: V<S>) -> V<S> {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline(always)]
fn pick<S: Simd>(m: mask32x8<S>, a: V<S>, b: V<S>) -> V<S> {
    [m.select(a[0], b[0]), m.select(a[1], b[1]), m.select(a[2], b[2])]
}

#[inline(always)]
fn norm<S: Simd>(s: S, a: V<S>) -> V<S> {
    let l = dot(a, a).sqrt();
    let real = l.simd_gt(1e-9);
    let k = 1.0 / real.select(l, all(s, 1.0));
    pick(real, mul(a, k), put(s, [0.0, 1.0, 0.0]))
}

#[inline(always)]
fn hold<S: Simd>(v: F<S>, a: f32, b: f32) -> F<S> {
    v.max(a).min(b)
}

#[inline(always)]
fn smooth<S: Simd>(a: F<S>, b: F<S>, x: F<S>) -> F<S> {
    let k = hold((x - a) / (b - a), 0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[inline(always)]
fn ramp<S: Simd>(s: S, a: f32, b: f32, x: F<S>) -> F<S> {
    smooth(all(s, a), all(s, b), x)
}

#[inline(always)]
fn two_to<S: Simd>(s: S, x: F<S>) -> F<S> {
    let x = hold(x, -120.0, 120.0);
    let whole: i32x8<S> = (x + 120.5).to_int::<i32x8<S>>() - i32x8::splat(s, 120);
    let f = x - whole.to_float::<F<S>>();
    let v = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_13 + f * (0.001_333_36 + f * 0.000_154_0)))));
    let bits: i32x8<S> = (whole + i32x8::splat(s, 127)) << 23;
    v * bits.bitcast::<F<S>>()
}

#[inline(always)]
fn grown<S: Simd>(s: S, x: F<S>) -> F<S> {
    x.simd_lt(-80.0).select(all(s, 0.0), two_to(s, x * std::f32::consts::LOG2_E))
}

#[inline(always)]
fn power<S: Simd>(s: S, x: F<S>, k: f32) -> F<S> {
    let low = x.simd_le(1e-30);
    let bits: i32x8<S> = x.bitcast();
    let whole = (bits - i32x8::splat(s, 0x3F35_04F3)) >> 23;
    let m: F<S> = (bits - (whole << 23)).bitcast();
    let t = (m - 1.0) / (m + 1.0);
    let q = t * t;
    let high = whole.to_float::<F<S>>() + t * (2.885_390_8 + q * (0.961_796_7 + q * (0.577_078 + q * 0.412_198_6)));
    let y = high * k;
    let v = y.simd_lt(-119.0).select(all(s, 0.0), two_to(s, y));
    low.select(all(s, if k == 0.0 { 1.0 } else { 0.0 }), v)
}

#[inline(always)]
fn wave<S: Simd>(s: S, x: F<S>) -> F<S> {
    let k = (x * std::f32::consts::FRAC_1_PI).round_ties_even();
    let r = ((x - k * 3.140_625) - k * 9.675_026e-4) - k * 1.509_958e-7;
    let q = r * r;
    let v = r + r * q * (-1.666_665_7e-1 + q * (8.333_02e-3 + q * (-1.980_741e-4 + q * 2.601_903e-6)));
    let odd = (k.to_int::<i32x8<S>>() & i32x8::splat(s, 1)) << 31;
    (v.bitcast::<i32x8<S>>() ^ odd).bitcast()
}

#[inline(always)]
fn turn<S: Simd>(s: S, y: F<S>, x: F<S>) -> F<S> {
    let (a, b) = (y.abs(), x.abs());
    let (low, high) = (a.min(b), a.max(b).max(1e-30));
    let q = low / high;
    let far = q.simd_gt(0.414_213_57);
    let r = far.select((q - 1.0) / (q + 1.0), q);
    let z = r * r;
    let v = (((8.053_745e-2 * z - 1.387_768_6e-1) * z + 1.997_771e-1) * z - 3.333_295e-1) * z * r + r + far.select(all(s, std::f32::consts::FRAC_PI_4), all(s, 0.0));
    let v = a.simd_gt(b).select(std::f32::consts::FRAC_PI_2 - v, v);
    let v = x.simd_lt(0.0).select(std::f32::consts::PI - v, v);
    v.copysign(y)
}

#[inline(always)]
fn hash<S: Simd>(s: S, v: u32x8<S>) -> F<S> {
    let v = (v ^ (v >> 15)) * u32x8::splat(s, 0x2C1B3C6D);
    let v = (v ^ (v >> 13)) & u32x8::splat(s, 0xFFFFFF);
    v.bitcast::<i32x8<S>>().to_float::<F<S>>() * (2.0 / 16777215.0) - 1.0
}

#[inline(always)]
fn cell<S: Simd>(s: S, x: F<S>, y: Result<F<S>, i32>, z: i32) -> F<S> {
    let key = tie(#[inline(always)] |v: F<S>, k: u32| v.to_int::<i32x8<S>>().bitcast::<u32x8<S>>() * u32x8::splat(s, k));
    let y = match y {
        Ok(v) => key(v, 0x85EBCA77),
        Err(v) => u32x8::splat(s, (v as u32).wrapping_mul(0x85EBCA77)),
    };
    hash(s, key(x, 0x9E3779B1) ^ y ^ u32x8::splat(s, (z as u32).wrapping_mul(0xC2B2AE3D)))
}

#[derive(Clone, Copy)]
struct Cube<S: Simd> {
    at: V<S>,
    ends: [F<S>; 8],
}

type Cubes<S> = [Option<Cube<S>>; 5];

#[inline(always)]
fn cube<S: Simd>(s: S, b: V<S>) -> Cube<S> {
    let first = [b[0][0], b[1][0], b[2][0]];
    let alike = b[0].simd_eq(first[0]) & b[1].simd_eq(first[1]) & b[2].simd_eq(first[2]);
    if alike.all_true() {
        return Cube { at: b, ends: {
            let v = super::cells([first[0] as i32, first[1] as i32, first[2] as i32]);
            eight!(i, all(s, v[i]))
        } };
    }
    let key = tie(#[inline(always)] |v: F<S>, k: u32| {
        let a = v.to_int::<i32x8<S>>().bitcast::<u32x8<S>>() * u32x8::splat(s, k);
        [a, a + u32x8::splat(s, k)]
    });
    let (x, y, z) = (key(b[0], 0x9E3779B1), key(b[1], 0x85EBCA77), key(b[2], 0xC2B2AE3D));
    let one = tie(#[inline(always)] |i: usize| hash(s, x[i & 1] ^ y[i >> 1 & 1] ^ z[i >> 2]));
    Cube { at: b, ends: [one(0), one(1), one(2), one(3), one(4), one(5), one(6), one(7)] }
}

#[inline(always)]
fn noise<S: Simd>(s: S, p: V<S>, held: &mut Option<Cube<S>>) -> F<S> {
    let b = [p[0].floor(), p[1].floor(), p[2].floor()];
    let ease = tie(#[inline(always)] |v: F<S>| v * v * (3.0 - 2.0 * v));
    let f = [ease(p[0] - b[0]), ease(p[1] - b[1]), ease(p[2] - b[2])];
    let v = match held {
        Some(c) if (c.at[0].simd_eq(b[0]) & c.at[1].simd_eq(b[1]) & c.at[2].simd_eq(b[2])).all_true() => c.ends,
        _ => held.insert(s.vectorize(#[inline(always)] || cube(s, b))).ends,
    };
    let mix = tie(#[inline(always)] |a: F<S>, b: F<S>, k: F<S>| a + (b - a) * k);
    let row = tie(#[inline(always)] |i: usize| mix(v[i], v[i + 1], f[0]));
    mix(mix(row(0), row(2), f[1]), mix(row(4), row(6), f[1]), f[2])
}

#[inline(always)]
fn cloud<S: Simd>(s: S, p: V<S>, octaves: usize, blur: F<S>, held: &mut [Option<Cube<S>>]) -> F<S> {
    let (mut sum, mut k, mut f) = (all(s, 0.0), 0.5f32, 1.0f32);
    for held in held.iter_mut().take(octaves) {
        let seen = hold(1.0 - blur * f * 1.2, 0.0, 1.0);
        if seen.simd_le(0.0).all_true() {
            break;
        }
        let at = [p[0] * f + 7.3 * f, p[1] * f + 7.3 * f, p[2] * f + 7.3 * f];
        sum += k * seen * noise(s, at, held);
        k *= 0.5;
        f *= 2.03;
    }
    sum
}

#[inline(always)]
fn times<S: Simd>(q: V<S>, k: [f32; 3]) -> V<S> {
    [q[0] * k[0], q[1] * k[1], q[2] * k[2]]
}

#[inline(always)]
fn even<S: Simd>(s: S, v: F<S>) -> mask32x8<S> {
    (v.to_int::<i32x8<S>>() & i32x8::splat(s, 1)).simd_eq(i32x8::splat(s, 0))
}

#[inline(always)]
fn plank<S: Simd>(s: S, q: V<S>, b: F<S>) -> [F<S>; 3] {
    let row = (q[0] * 3.2).floor();
    let shift = cell(s, row, Err(7), 5) * 0.5 + 0.5;
    let z = q[2] * 0.42 + shift;
    let col = z.floor();
    let tone = cell(s, row, Ok(col), 11);
    let side = (q[0] * 3.2 - row).min(1.0 - q[0] * 3.2 + row) / 3.2;
    let end = (z - col).min(1.0 - z + col) / 0.42;
    let gap = 0.005 + b * 0.5;
    let seen = (0.012 / gap).min(1.0);
    [1.0 - (1.0 - smooth(gap * 0.4, gap * 1.6, side.min(end))) * seen, tone, cell(s, row, Ok(col), 23) * 4.0]
}

#[inline(always)]
fn brick<S: Simd>(s: S, q: V<S>, n: V<S>, b: F<S>) -> [F<S>; 3] {
    let m = [n[0].abs(), n[1].abs(), n[2].abs()];
    let (top, side) = (m[1].simd_gt(m[0]) & m[1].simd_gt(m[2]), m[0].simd_gt(m[2]));
    let u = top.select(q[0], side.select(q[2], q[0]));
    let v = top.select(q[2], q[1]);
    let row = (v * 7.0).floor();
    let x = u * 3.0 + even(s, row).select(all(s, 0.0), all(s, 0.5));
    let (fx, fy) = (x - x.floor(), v * 7.0 - row);
    let soft = (b * 7.0).max(0.03);
    let edge = (fx.min(1.0 - fx) * 2.33).min(fy.min(1.0 - fy));
    [smooth(0.07 - soft * 0.5, 0.07 + soft, edge), x.floor(), row]
}

#[inline(always)]
fn cloth<S: Simd>(q: V<S>, n: V<S>) -> (F<S>, F<S>) {
    let flat = n[1].abs().simd_gt(0.7);
    (flat.select(q[0], q[0] + q[2]), flat.select(q[2], q[1]))
}

#[inline(always)]
fn tint<S: Simd>(s: S, sf: &Surface, p: V<S>, n: V<S>, blur: F<S>) -> V<S> {
    let q = [p[0] / sf.grain, p[1] / sf.grain, p[2] / sf.grain];
    let b = blur / sf.grain;
    let fine = tie(#[inline(always)] |f: f32| hold(1.0 - b * f * 1.2, 0.0, 1.0));
    let (l, a, c) = (q[sf.long], q[(sf.long + 1) % 3], q[(sf.long + 2) % 3]);
    let hair = tie(#[inline(always)] |p: V<S>, f: f32| {
        let k = fine(f);
        if k.simd_le(0.0).all_true() { all(s, 0.0) } else { noise(s, p, &mut None) * k }
    });
    let fog = tie(#[inline(always)] |p: V<S>, octaves: usize, blur: F<S>| cloud(s, p, octaves, blur, &mut [None; 5]));
    match sf.skin {
        Skin::Wood => {
            let warp = fog([l * 0.7, a * 2.2, c * 2.2], 3, b * 2.2);
            let ring = wave(s, (a * 1.7 + c * 2.3 + warp * 1.6) * 9.0) * fine(4.0);
            let hair = hair([l * 3.0, a * 55.0, c * 55.0], 55.0);
            let v = 0.9 + ring * 0.11 + warp * 0.22 + hair * 0.09 + close(s, [l, a, c], b);
            [v, v * (0.985 + ring * 0.02), v * (0.96 + ring * 0.03)]
        }
        Skin::Planks => {
            let [edge, tone, id] = plank(s, q, b);
            let along = q[2] * 0.9 + id * 17.0;
            let warp = fog([q[0] * 5.0 + id * 9.0, id * 3.0, along], 3, b * 5.0);
            let ring = wave(s, (q[0] * 6.0 + warp * 1.3) * 7.0) * fine(7.0);
            let hair = hair([q[0] * 70.0, id, along * 3.0], 70.0);
            let v = (0.95 + tone * 0.13 + ring * 0.045 + warp * 0.1 + hair * 0.06 + close(s, [along, q[0], id], b)) * (0.62 + 0.38 * edge);
            [v, v * (0.985 + ring * 0.01), v * (0.96 + tone * 0.03)]
        }
        Skin::Stone => {
            let big = fog(times(q, [2.5; 3]), 5, b * 2.5);
            let turn = [q[0] * 0.8 + q[2] * 0.6, q[1] * 0.8 - q[0] * 0.36 + q[2] * 0.48, q[2] * 0.64 - q[1] * 0.6 - q[0] * 0.48];
            let speck = fog(times(turn, [24.0; 3]), 3, b * 24.0);
            [0.95 + big * 0.3 + speck * 0.16; 3]
        }
        Skin::Marble => {
            let w = fog(times(q, [1.6; 3]), 5, b * 1.6);
            let vein = 1.0 - wave(s, (q[0] * 1.3 + q[1] * 2.1 + q[2] * 0.9 + w * 3.4) * 2.4).abs();
            let v2 = vein * vein;
            let v = vein * v2 * (v2 * v2);
            [1.0 - v * 0.42 + w * 0.06, 1.0 - v * 0.4 + w * 0.06, 1.0 - v * 0.36 + w * 0.06]
        }
        Skin::Brushed => {
            let h = hair([l * 1.4, a * 90.0, c * 90.0], 90.0) + 0.6 * hair([l * 0.8, a * 28.0, c * 28.0], 28.0);
            [0.97 + h * 0.09; 3]
        }
        Skin::Crust => {
            let big = fog(times(q, [3.0; 3]), 4, b * 3.0);
            let pore = fog(times(q, [19.0; 3]), 3, b * 19.0);
            let bake = hold(n[1] * 0.5 + 0.5, 0.0, 1.0);
            let v = 1.12 - bake * 0.3 + big * 0.5 + pore * 0.16;
            [v, v * (0.99 - bake * 0.08), v * (0.98 - bake * 0.16)]
        }
        Skin::Brick => {
            let [k, col, row] = brick(s, q, n, b);
            let tone = 1.0 + cell(s, col, Ok(row), 3) * 0.2 + fog(times(q, [12.0; 3]), 3, b * 12.0) * 0.25;
            [0.78 + (tone - 0.78) * k, 0.84 + (tone - 0.84) * k, 0.9 + (tone - 0.9) * k]
        }
        Skin::Grass => {
            let big = fog(times(q, [0.8; 3]), 4, b * 0.8);
            let blade = hair(times(q, [38.0, 8.0, 38.0]), 38.0) + hair(times(q, [14.0, 4.0, 14.0]), 14.0) * 0.6;
            let v = 0.95 + big * 0.4 + blade * 0.17;
            [v * (1.0 + big * 0.25), v, v * 0.92]
        }
        Skin::Fabric => {
            let (x, y) = cloth(q, n);
            let w = wave(s, x * 180.0) * wave(s, y * 180.0) * fine(75.0);
            [0.96 + w * 0.09 + fog(times(q, [3.0; 3]), 3, b * 3.0) * 0.1; 3]
        }
        Skin::Rock => {
            let big = fog(times(q, [2.2; 3]), 5, b * 2.2);
            let layer = wave(s, q[1] * 9.0 + big * 4.0) * fine(3.0);
            let v = 0.92 + big * 0.5 + layer * 0.06;
            [v, v * 0.985, v * 0.97]
        }
    }
}

#[inline(always)]
fn pore<S: Simd>(s: S, q: V<S>, b: F<S>, held: &mut Option<Cube<S>>) -> F<S> {
    let k = hold(1.0 - b * 180.0, 0.0, 1.0);
    if k.simd_le(0.0).all_true() { all(s, 0.0) } else { ramp(s, 0.1, 0.55, noise(s, [q[0] * 5.0, q[1] * 150.0, q[2] * 150.0], held)) * k * k }
}

fn close<S: Simd>(s: S, q: V<S>, b: F<S>) -> F<S> {
    let k = hold(1.0 - b * 456.0, 0.0, 1.0);
    let fibre = if k.simd_le(0.0).all_true() { all(s, 0.0) } else { noise(s, [q[0] * 12.0, q[1] * 380.0, q[2] * 380.0], &mut None) * k * k };
    fibre * 0.05 - pore(s, q, b, &mut None) * 0.19
}

fn high<S: Simd>(s: S, sf: &Surface, p: V<S>, n: V<S>, blur: F<S>, held: &mut Cubes<S>) -> F<S> {
    let q = [p[0] / sf.grain, p[1] / sf.grain, p[2] / sf.grain];
    let b = blur / sf.grain;
    let fine = tie(#[inline(always)] |f: f32| hold(1.0 - b * f * 1.2, 0.0, 1.0));
    let (l, a, c) = (q[sf.long], q[(sf.long + 1) % 3], q[(sf.long + 2) % 3]);
    let mut hair = tie(#[inline(always)] |p: V<S>, f: f32, k: f32| {
        let fine = fine(f);
        if fine.simd_le(0.0).all_true() { all(s, 0.0) } else { noise(s, p, &mut held[0]) * fine * k }
    });
    match sf.skin {
        Skin::Wood => hair([l * 3.0, a * 55.0, c * 55.0], 55.0, 0.0014) - pore(s, [l, a, c], b, &mut held[1]) * 0.0005,
        Skin::Planks => {
            let [edge, _, id] = plank(s, q, b);
            edge * 0.008 - pore(s, [q[2] * 0.9 + id * 17.0, q[0], id], b, &mut held[1]) * 0.0005
        }
        Skin::Marble => all(s, 0.0),
        Skin::Stone => cloud(s, times(q, [24.0; 3]), 2, b * 24.0, held) * 0.004,
        Skin::Brushed => hair([l * 1.4, a * 90.0, c * 90.0], 90.0, 0.0012),
        Skin::Crust => cloud(s, times(q, [3.0; 3]), 3, b * 3.0, held) * 0.03 + cloud(s, times(q, [19.0; 3]), 2, b * 19.0, &mut held[3..]) * 0.014,
        Skin::Brick => brick(s, q, n, b)[0] * 0.015,
        Skin::Grass => hair(times(q, [38.0, 8.0, 38.0]), 38.0, 0.012),
        Skin::Fabric => {
            let (x, y) = cloth(q, n);
            wave(s, x * 180.0) * wave(s, y * 180.0) * fine(75.0) * 0.002
        }
        Skin::Rock => cloud(s, times(q, [2.2; 3]), 4, b * 2.2, held) * 0.07,
    }
}

#[inline(always)]
fn lane<S: Simd>(s: S, f: impl Fn(usize) -> f32) -> F<S> {
    [f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7)].simd_into(s)
}

#[inline(always)]
fn lanes<S: Simd>(s: S, f: impl Fn(usize) -> V3) -> V<S> {
    let v: [V3; N] = [f(0), f(1), f(2), f(3), f(4), f(5), f(6), f(7)];
    [lane(s, #[inline(always)] |i| v[i][0]), lane(s, #[inline(always)] |i| v[i][1]), lane(s, #[inline(always)] |i| v[i][2])]
}

pub(super) struct Finish<'a> {
    pub table: &'a [u8],
    pub blank: Option<[u8; 4]>,
    pub glows: Vec<bool>,
    pub shares: [u8; 5],
}

pub(super) struct Line<'a> {
    pub px: [&'a [[f32; 4]]; 2],
    pub vis: [&'a [u32]; 2],
    pub from: usize,
}

pub(super) fn bury(level: Level, z: &mut [f32], vis: &mut [u32], from: f32, step: f32, id: u32) {
    dispatch!(level, s => buried(s, z, vis, from, step, id))
}

#[inline(always)]
fn buried<S: Simd>(s: S, z: &mut [f32], vis: &mut [u32], from: f32, step: f32, id: u32) {
    let most = z.len() / N * N;
    let ids = u32x8::splat(s, id);
    let steps = F::simd_from(s, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    for (i, (z, v)) in z.chunks_exact_mut(N).zip(vis.chunks_exact_mut(N)).enumerate() {
        let depth = from + step * (steps + (i * N) as f32);
        let old = F::from_slice(s, z);
        let on = depth.simd_gt(old);
        if on.any_true() {
            on.select(depth, old).store_slice(z);
            on.select(ids, u32x8::from_slice(s, v)).store_slice(v);
        }
    }
    for i in most..z.len() {
        let depth = from + step * i as f32;
        if depth > z[i] {
            (z[i], vis[i]) = (depth, id);
        }
    }
}

impl Finish<'_> {
    pub fn line(&self, level: Level, line: &Line, out: &mut [u8], kept: &mut [u8], rest: &mut Vec<usize>) {
        dispatch!(level, s => self.four(s, line, out, kept, rest))
    }

    #[inline(always)]
    fn four<S: Simd>(&self, s: S, line: &Line, out: &mut [u8], kept: &mut [u8], rest: &mut Vec<usize>) {
        let from = line.from;
        let (top, low) = (line.px[0].chunks_exact(2), line.px[1].chunks_exact(2));
        for (x, ((a, b), o)) in top.zip(low).zip(out.chunks_exact_mut(4)).enumerate() {
            if !kept.is_empty() {
                let (mut on, mut glow) = (0, false);
                for id in [line.vis[0][x * 2], line.vis[0][x * 2 + 1], line.vis[1][x * 2], line.vis[1][x * 2 + 1]] {
                    if id != u32::MAX {
                        on += 1;
                        glow |= self.glows[id as usize];
                    }
                }
                if glow {
                    rest.push(from + x);
                    continue;
                }
                kept[x] = self.shares[on];
            }
            let full = [a[0][3], a[1][3], b[0][3], b[1][3]];
            if full != [1.0; 4] {
                match self.blank {
                    Some(v) if full == [0.0; 4] => o.copy_from_slice(&v),
                    _ => rest.push(from + x),
                }
                continue;
            }
            let (p, q, u, v) = (f32x4::simd_from(s, a[0]), f32x4::simd_from(s, a[1]), f32x4::simd_from(s, b[0]), f32x4::simd_from(s, b[1]));
            let alike = p.simd_eq(q) & p.simd_eq(u) & p.simd_eq(v);
            let sum = if alike.all_true() { p * 4.0 } else { p + q + u + v };
            let at = ((sum * 0.25 * 0.25).max(0.0).min(1.0).sqrt() * 16384.0 + 0.5).to_int::<i32x4<S>>();
            for c in 0..3 {
                o[c] = self.table[at[c] as usize];
            }
            o[3] = 255;
        }
    }
}

const SPOTS: [f32; 4] = [-0.75, -0.25, 0.25, 0.75];
const SHARES: [f32; 4] = [0.55, 1.0, 1.0, 0.55];

impl ShadowMap {
    pub(super) fn near_taps(&self, level: Level, q: &[f32; 3], lean: [f32; 2], bias: f32, wide: f32) -> Option<f32> {
        dispatch!(level, s => self.sixteen(s, q, lean, bias, wide))
    }

    pub(super) fn far_taps(&self, level: Level, q: &[f32; 3], lean: [f32; 2], bias: f32, wide: f32, slack: f32) -> f32 {
        dispatch!(level, s => self.spread(s, q, lean, bias, wide, slack))
    }

    pub(super) fn quiet(&self, level: Level, list: &[[f32; 4]], span: [usize; 4], k: usize, q: &[f32; 3], lean: [f32; 2], base: f32, room: [f32; 2], inside: bool) -> Option<f32> {
        dispatch!(level, s => self.blocks(s, list, span, k, q, lean, base, room, inside))
    }

    #[inline(always)]
    fn blocks<S: Simd>(&self, s: S, list: &[[f32; 4]], [i0, i1, j0, j1]: [usize; 4], k: usize, q: &[f32; 3], lean: [f32; 2], base: f32, [room, slim]: [f32; 2], inside: bool) -> Option<f32> {
        let (many, side) = (self.size / k, k as f32);
        let (mut open, mut shut) = (true, inside);
        let steps = f32x4::simd_from(s, [0.5, 1.5, 2.5, 3.5]);
        for j in j0..j1 {
            let first = base + ((j as f32 + 0.5) * side - q[1]) * lean[1] - q[0] * lean[0];
            let row = &list[j * many..(j + 1) * many];
            let mut i = i0;
            while i < i1 {
                let from = i.min(many - 4);
                let four = f32x4::load_four_interleaved(s, row[from..from + 4].as_flattened());
                let level = first + (from as f32 + steps) * side * lean[0];
                let on = ((1u64 << (i1 - from).min(4)) - 1) & !((1u64 << (i - from)) - 1);
                if open {
                    open = four[0].simd_ge(level - slim).to_bitmask() & on == on;
                }
                if shut {
                    shut = (four[3].simd_ge(0.999) & four[1].simd_lt(level - room)).to_bitmask() & on == on;
                }
                i = from + 4;
            }
            if !open && !shut {
                return None;
            }
        }
        Some(open as u8 as f32)
    }

    pub(super) fn search(&self, level: Level, q: &[f32; 3], lean: [f32; 2], bias: f32, slack: f32) -> Option<[f32; 2]> {
        dispatch!(level, s => self.nine(s, q, lean, bias, slack))
    }

    #[inline(always)]
    fn nine<S: Simd>(&self, s: S, q: &[f32; 3], lean: [f32; 2], bias: f32, slack: f32) -> Option<[f32; 2]> {
        let many = self.size / 16;
        let (u, v) = (q[0] / 16.0 - 0.5, q[1] / 16.0 - 0.5);
        let (iu, iv) = (u.round(), v.round());
        if iu < 1.0 || iv < 1.0 || iu + 2.0 >= many as f32 || iv + 1.0 >= many as f32 {
            return None;
        }
        let half = |d: f32| 0.5 * (1.5 - d.abs()).max(0.0) * (1.5 - d.abs()).max(0.0);
        let bell = |d: f32| if d.abs() < 0.5 { 0.75 - d * d } else { half(d) };
        let across = [bell(iu - 1.0 - u), bell(iu - u), bell(iu + 1.0 - u), 0.0];
        let slip = f32x4::simd_from(s, [(iu - 1.0 - u) * 16.0 * lean[0], (iu - u) * 16.0 * lean[0], (iu + 1.0 - u) * 16.0 * lean[0], 0.0]);
        let mut hit = [0.0f32; 2];
        for j in [iv - 1.0, iv, iv + 1.0] {
            let at = j as usize * many + iu as usize - 1;
            let [low, high, mean, full] = f32x4::load_four_interleaved(s, self.rough[at..at + 4].as_flattened());
            let level = q[2] - bias + slip + (j - v) * 16.0 * lean[1];
            if (level - low).simd_le(slack).all_true() {
                continue;
            }
            let all = ((level - high) / slack - 1.0).max(0.0).min(1.0);
            let some = ((level - low) / slack - 1.0).max(0.0).min(1.0);
            let part = ((high - mean) / (high - low).max(1e-6)).max(0.0).min(1.0);
            let w = f32x4::simd_from(s, across) * bell(j - v) * full * (some * part + (1.0 - some * part) * all);
            let deep = w * (low + (mean - low) * all);
            hit[0] += w[0] + w[1] + w[2];
            hit[1] += deep[0] + deep[1] + deep[2];
        }
        Some(hit)
    }

    #[inline(always)]
    fn sixteen<S: Simd>(&self, s: S, q: &[f32; 3], lean: [f32; 2], bias: f32, wide: f32) -> Option<f32> {
        let last = self.size as f32 - 1.0;
        let (x, y) = (q[0] - 0.5, q[1] - 0.5);
        let reach = 0.75 * wide;
        if (x - reach).floor() < 0.0 || (y - reach).floor() < 0.0 || (x + reach).floor() >= last || (y + reach).floor() >= last {
            return None;
        }
        let one = tie(#[inline(always)] |v: f32| f32x4::splat(s, v));
        let fx = one(x) + f32x4::simd_from(s, SPOTS) * wide;
        let x0 = fx.floor();
        let (ax, columns) = (fx - x0, [0, 1].map(|d| [x0[0], x0[1], x0[2], x0[3]].map(|x| self.column(x as usize + d))));
        let across = one(q[2] - bias) + (x0 + 0.5 - q[0]) * lean[0];
        let (mut lit, mut sum) = (0.0f32, 0.0f32);
        for (y1, wy) in SPOTS.into_iter().zip(SHARES) {
            let fy = y + y1 * wide;
            let y0 = fy.floor();
            let ay = fy - y0;
            let level = across + (y0 + 0.5 - q[1]) * lean[1];
            let lines = [self.row(y0 as usize), self.row(y0 as usize + 1)];
            let read = tie(#[inline(always)] |line: &[f32], d: usize| f32x4::simd_from(s, columns[d].map(|c| line[c])));
            let open = tie(#[inline(always)] |line: &[f32], d: usize, level: f32x4<S>| level.simd_le(read(line, d)).select(one(1.0), one(0.0)));
            let top = open(lines[0], 0, level) * (1.0 - ax) + open(lines[0], 1, level + lean[0]) * ax;
            let bottom = open(lines[1], 0, level + lean[1]) * (1.0 - ax) + open(lines[1], 1, level + (lean[0]) + lean[1]) * ax;
            let part = (top * (1.0 - ay) + bottom * ay) * (f32x4::simd_from(s, SHARES) * wy);
            for i in 0..4 {
                lit += part[i];
                sum += SHARES[i] * wy;
            }
        }
        Some(lit / sum)
    }

    #[inline(always)]
    fn spread<S: Simd>(&self, s: S, q: &[f32; 3], lean: [f32; 2], bias: f32, wide: f32, slack: f32) -> f32 {
        let n = self.size / 4;
        let (mut shut, mut sum) = (0.0f32, 0.0f32);
        for (y, wy) in SPOTS.into_iter().zip(SHARES) {
            for (x, wx) in SPOTS.into_iter().zip(SHARES) {
                let (ox, oy, w) = (x * wide, y * wide, wx * wy);
                sum += w;
                let level = q[2] + ox * lean[0] + oy * lean[1] - bias;
                let (u, v) = ((q[0] + ox) / 4.0 - 0.5, (q[1] + oy) / 4.0 - 0.5);
                let (x0, y0) = (u.floor(), v.floor());
                if x0 < 0.0 || y0 < 0.0 || x0 >= n as f32 - 1.0 || y0 >= n as f32 - 1.0 {
                    shut += w * self.above(q[0] + ox, q[1] + oy, level, slack)[0];
                    continue;
                }
                let (fx, fy) = (u - x0, v - y0);
                let at = y0 as usize * n + x0 as usize;
                let (a, b) = (&self.fine[at..at + 2], &self.fine[at + n..at + n + 2]);
                let least = a[0][0].min(a[1][0]).min(b[0][0]).min(b[1][0]);
                if level - least <= slack {
                    continue;
                }
                let line = tie(#[inline(always)] |k: usize| f32x4::simd_from(s, [a[0][k], a[1][k], b[0][k], b[1][k]]));
                let (low, high, mean, many) = (line(0), line(1), line(2), line(3));
                let gate = tie(#[inline(always)] |d: f32x4<S>| ((level - d) / slack - 1.0).max(0.0).min(1.0));
                let (all, some) = (gate(high), gate(low));
                let part = ((high - mean) / (high - low).max(1e-6)).max(0.0).min(1.0);
                let near = f32x4::simd_from(s, [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy]);
                let got = near * many * (some * part + (1.0 - some * part) * all);
                shut += w * (got[0] + got[1] + got[2] + got[3]);
            }
        }
        shut / sum
    }
}

impl Nook {
    pub(super) fn seen(&self, level: Level, p: V3, far: bool) -> [f32; 4] {
        dispatch!(level, s => self.four(s, p, far).into())
    }

    #[inline(always)]
    fn four<S: Simd>(&self, s: S, p: V3, far: bool) -> f32x4<S> {
        let (grid, k) = if far { (&self.far, 4) } else { (&self.mid, 2) };
        let n = three!(i, self.n[i] / k);
        let q = three!(i, (p[i] - self.low[i]) / (self.cell * k as f32) - 0.5);
        if !(q[0] >= 0.0 && q[0] < n[0] as f32 - 1.0 && q[1] >= 0.0 && q[1] < n[1] as f32 - 1.0 && q[2] >= 0.0 && q[2] < n[2] as f32 - 1.0) {
            return f32x4::splat(s, 0.0);
        }
        let b = [q[0] as usize, q[1] as usize, q[2] as usize];
        let f = [q[0] - b[0] as f32, q[1] - b[1] as f32, q[2] - b[2] as f32];
        let row = tie(#[inline(always)] |dy: usize, dz: usize| {
            let i = ((b[2] + dz) * n[1] + b[1] + dy) * n[0] + b[0];
            let two = &grid[i..i + 2];
            f32x4::simd_from(s, two[0]) * (1.0 - f[0]) + f32x4::simd_from(s, two[1]) * f[0]
        });
        let (y0, z0) = (1.0 - f[1], 1.0 - f[2]);
        row(0, 0) * (z0 * y0) + row(1, 0) * (z0 * f[1]) + row(0, 1) * (f[2] * y0) + row(1, 1) * (f[2] * f[1])
    }
}

#[inline(always)]
fn mirror<S: Simd>(s: S, g: &Nook, p: V<S>, r: V<S>) -> [F<S>; 4] {
    let (mut out, mut left) = ([all(s, 0.0); 3], all(s, 1.0));
    for (k, far) in [(4.0, false), (7.5, false), (13.0, true), (21.0, true)] {
        let at = add(p, mul(r, all(s, g.cell * k)));
        let v: [[f32; 4]; N] = eight!(i, g.four(s, [at[0][i], at[1][i], at[2][i]], far).into());
        let thick = lane(s, #[inline(always)] |i| v[i][3]);
        let on = thick.simd_gt(1e-4);
        if !on.any_true() {
            continue;
        }
        let a = on.select(left * (1.0 - grown(s, thick * -1.6)), all(s, 0.0));
        let per = a / on.select(thick, all(s, 1.0));
        for (c, o) in out.iter_mut().enumerate() {
            *o += lane(s, #[inline(always)] |i| v[i][c]) * per;
        }
        left -= a;
    }
    [out[0], out[1], out[2], left]
}

#[inline(always)]
fn studio<S: Simd>(s: S, d: &Desk, rig: &Rig, r: V<S>, shine: f32) -> V<S> {
    let (air, bright) = (d.job.air, d.job.bright);
    let blur = (1.0 - shine).clamp(0.0, 1.0);
    let up = r[1];
    let horizon = ramp(s, -0.04 - 0.2 * blur, 0.1 + 0.2 * blur, up);
    let soft = 0.04 + 0.25 * blur;
    let k1 = ramp(s, 0.9 - soft, 0.95, dot(r, put(s, rig.key))) * 3.2;
    let k2 = ramp(s, 0.93 - soft, 0.97, dot(r, put(s, rig.side))) * 1.6;
    let far = (up - 0.5) / (0.05 + 0.2 * blur);
    let far = far * far;
    let strip = far.simd_gt(12.0).select(all(s, 0.0), grown(s, -far) * ramp(s, 0.75, 0.35, r[0].abs()) * 1.2);
    let az = turn(s, r[0], r[2]);
    let whole = std::f32::consts::TAU;
    let wrap = tie(#[inline(always)] |d: F<S>| {
        let d = d.simd_gt(whole / 2.0).select(d - whole, d);
        let d = d.simd_lt(-whole / 2.0).select(d + whole, d);
        d.simd_lt(-whole / 2.0).select(d + whole, d)
    });
    let steep = up.abs();
    let tall = ramp(s, 0.75, 0.45, steep);
    let none = tall.simd_le(0.0) & steep.simd_gt(0.95);
    let w = 0.07 + 0.25 * blur;
    let bar = tie(#[inline(always)] |at: f32, w: f32| {
        let k = wrap(az - rig.home - at) / w;
        let k = k * k;
        let off = k.simd_gt(9.0) | none;
        if off.all_true() { all(s, 0.0) } else { off.select(all(s, 0.0), grown(s, -k)) }
    });
    let strips = (bar(0.9, w) * 2.4 + bar(-1.7, w) * 1.4 + bar(-0.5, w + 0.42) * 0.5) * tall;
    let lift = 0.2 + 0.5 * power(s, up.max(0.0), 0.7) + 0.35 * bright.min(1.0);
    let flag = 1.0 - (0.5 * bright.min(1.0) + 0.1) * bar(0.3, 0.16 + 0.3 * blur).max(bar(-2.4, 0.4 + 0.3 * blur)) * ramp(s, 0.95, 0.6, steep);
    let sky = ramp(s, 0.0, 0.6, up);
    let one = tie(#[inline(always)] |c: usize| {
        let lamp = rig.lamp[c];
        let low = air.ground[c] * (0.2 + 0.3 * bright.min(1.0));
        let high = match air.zenith {
            Some(z) => (air.horizon[c] + (z[c] - air.horizon[c]) * sky) * 0.75 + lamp * lift * 0.35,
            None => lamp * lift,
        };
        low + (high * flag - low) * horizon + lamp * (k1 + k2 + strip) * horizon.max(0.15) + lamp * strips
    });
    [one(0), one(1), one(2)]
}

#[inline(always)]
fn rich<S: Simd>(s: S, c: V<S>) -> V<S> {
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let c = three!(i, (light + (c[i] - light) * 1.14).max(0.0));
    let top = c[0].max(c[1]).max(c[2]);
    let loud = top.simd_gt(0.55);
    if !loud.any_true() {
        return c;
    }
    let low = c[0].min(c[1]).min(c[2]);
    let held = 0.55 + 0.33 * (1.0 - grown(s, -(top - 0.55) / 0.33));
    let top = loud.select(top, all(s, 1.0));
    let k = loud.select(1.0 + (held / top - 1.0) * ((top - low) / top), all(s, 1.0));
    mul(c, k)
}

#[inline(always)]
fn beyond<S: Simd>(s: S, d: &Desk, to: V<S>, miss: V<S>) -> V<S> {
    if d.job.air.zenith.is_none() {
        return d.flat.map_or(miss, |c| put(s, c));
    }
    lanes(s, #[inline(always)] |i| (d.back)([to[0][i], to[1][i], to[2][i]]).unwrap_or([miss[0][i], miss[1][i], miss[2][i]]))
}

#[inline(always)]
fn eight<S: Simd>(s: S, d: &Desk, wants: &[Want]) -> [V3; N] {
    let Job { view, lits, extra, subs, tints, air, rig, bands, floor, soil, nook, lamps, .. } = *d.job;
    let w: [&Want; N] = eight!(i, &wants[i.min(wants.len() - 1)]);
    let whole = tie(#[inline(always)] |i: usize| {
        let q = &subs[w[i].id as usize];
        if q.from == super::Place::Extra { &extra[q.full as usize] } else { &lits.fixed[q.full as usize] }
    });
    let lits: [&super::Lit; N] = eight!(i, whole(i));
    let same = w.iter().all(|x| x.id == w[0].id);
    let sb = &subs[w[0].id as usize];
    let th = &d.world.things[sb.who as usize];
    let mat = &th.mesh.mats[(sb.mat as usize).min(th.mesh.mats.len() - 1)];
    let k = lanes(s, #[inline(always)] |i| w[i].k);
    let corner = tie(#[inline(always)] |f: fn(&super::Lit) -> &[V3; 3], v: usize| -> V<S> { if same { put(s, f(lits[0])[v]) } else { lanes(s, #[inline(always)] |i| f(lits[i])[v]) } });
    let blend = tie(#[inline(always)] |a: &[V<S>; 3]| -> V<S> { three!(c, a[0][c] * k[0] + a[1][c] * k[1] + a[2][c] * k[2]) });
    let points = [corner(#[inline(always)] |l| &l.p, 0), corner(#[inline(always)] |l| &l.p, 1), corner(#[inline(always)] |l| &l.p, 2)];
    let bows = [corner(#[inline(always)] |l| &l.n, 0), corner(#[inline(always)] |l| &l.n, 1), corner(#[inline(always)] |l| &l.n, 2)];
    let wp = blend(&points);
    let n = norm(s, blend(&bows));
    let (eye, look, fwd) = (put(s, view.eye), view.focus, put(s, view.fwd));
    let toward = norm(s, sub(eye, wp));
    let (w1, w2) = (sub(points[1], points[0]), sub(points[2], points[0]));
    let geo = cross(w1, w2);
    let n = if th.unturned() {
        n
    } else {
        let front = dot(geo, n).simd_lt(0.0).select(-dot(geo, toward), dot(geo, toward));
        pick(front.simd_lt(0.0), mul(n, all(s, -1.0)), n)
    };
    let color = match &tints[sb.who as usize] {
        Some((c, keep)) if sb.mat as usize != *keep => *c,
        _ => mat.color,
    };
    let mut base = match &mat.texture {
        Some(x) => {
            let away = dot(sub(wp, eye), fwd).max(d.near) * 2.0 / (view.f * d.tall as f32) / dot(n, toward).abs().max(0.12).sqrt();
            let first = x.wide(lits[0]);
            lanes(s, #[inline(always)] |i| x.seen([0, 1].map(|c| lits[i].uv[0][c] * w[i].k[0] + lits[i].uv[1][c] * w[i].k[1] + lits[i].uv[2][c] * w[i].k[2]), if same { first } else { x.wide(lits[i]) } * away[i]))
        }
        None => put(s, color),
    };
    let smooth_n = n;
    let mut n = n;
    let mut across = None;
    if let Some(sf) = &th.surface {
        let rest = [corner(#[inline(always)] |l| &l.rest, 0), corner(#[inline(always)] |l| &l.rest, 1), corner(#[inline(always)] |l| &l.rest, 2)];
        let q = blend(&rest);
        let away = dot(sub(wp, eye), fwd).max(d.near);
        let (r1, r2) = (sub(rest[1], rest[0]), sub(rest[2], rest[0]));
        let (rl, wl) = (dot(r1, r1).sqrt().max(1e-9), dot(w1, w1).sqrt().max(1e-9));
        let blur = 2.0 * away / (view.f * d.tall as f32) * (rl / wl) / dot(n, toward).max(0.25);
        let rn = norm(s, cross(r1, r2));
        let shown = s.vectorize(#[inline(always)] || tint(s, sf, q, rn, blur));
        let mut held: Cubes<S> = [None; 5];
        let mut rise = tie(#[inline(always)] |p: V<S>| s.vectorize(#[inline(always)] || high(s, sf, p, rn, blur, &mut held)));
        let level = rise(q);
        base = three!(c, hold(base[c] * power(s, shown[c].max(0.0), 1.7), 0.0, 1.0));
        if let Some(level) = sf.snow {
            let top = sf.top.max(1e-6);
            let k = 5.0 / top;
            let y = q[1] / top + cloud(s, times(q, [k; 3]), 4, all(s, 0.0), &mut [None; 5]) * 0.22;
            let k = ramp(s, level - 0.03, level + 0.05, y) * ramp(s, 0.25, 0.5, n[1]);
            base = three!(c, base[c] + ([0.9, 0.93, 0.97][c] - base[c]) * k);
        }
        if !matches!(sf.skin, Skin::Marble) {
            let (o1, t1) = (mul(r1, 1.0 / rl), mul(w1, 1.0 / wl));
            let o2 = cross(rn, o1);
            let t2 = cross(norm(s, geo), t1);
            let step = blur.max(0.002 * sf.grain);
            let mut slope = tie(#[inline(always)] |o: V<S>| hold((rise(add(q, mul(o, step))) - level) * sf.grain / step, -1.0, 1.0));
            let (s1, s2) = (slope(o1), slope(o2));
            let bent = norm(s, sub(n, add(mul(t1, s1), mul(t2, s2))));
            n = bent;
            across = sf.along().map(|i| cross(n, add(mul(t1, o1[i]), mul(t2, o2[i]))));
        }
    }
    let pooled = d.job.pond.filter(|p| p.on[sb.who as usize]).map(|p| (p, smooth_n[1].simd_gt(0.7))).filter(|p| p.1.any_true());
    let (mut wet, mut still) = (all(s, 0.0), all(s, 0.0));
    if let Some((_, on)) = pooled.filter(|_| th.wet > 0.0) {
        wet = on.select(all(s, th.wet), all(s, 0.0));
        let deep = cloud(s, [wp[0] * 0.42, all(s, 3.0), wp[2] * 0.42], 3, all(s, 0.0), &mut [None; 5]) + (th.wet - 0.6) * 0.5;
        still = on.select(ramp(s, -0.04, 0.2, deep) * super::smooth(0.0, 0.3, th.wet), all(s, 0.0));
        base = mul(base, 1.0 - wet * (0.38 + 0.22 * still));
        let calm = norm(s, add(mul(n, 1.0 - still), mul(smooth_n, still)));
        n = pick(on, calm, n);
    }
    let shine = th.shine.unwrap_or((1.0 - mat.rough) * 0.9).max(if pooled.is_some() { th.wet * 0.54 } else { 0.0 });
    let seen = pooled.map(|(p, on)| {
        let v = sub(wp, eye);
        let c = dot(v, fwd).max(d.near);
        let x = (dot(v, put(s, view.right)) * view.f / view.aspect / c + 1.0) * 0.5;
        let y = 1.0 - (1.0 - dot(v, put(s, view.up)) * view.f / c) * 0.5;
        let got: [[f32; 4]; N] = eight!(i, if on.test(i) { p.at(x[i], y[i]) } else { [0.0; 4] });
        [lane(s, #[inline(always)] |i| got[i][0]), lane(s, #[inline(always)] |i| got[i][1]), lane(s, #[inline(always)] |i| got[i][2]), lane(s, #[inline(always)] |i| got[i][3])]
    });
    let metal = mat.metal;
    let lit = lane(s, #[inline(always)] |i| w[i].soft.lit);
    let open = lane(s, #[inline(always)] |i| w[i].soft.open);
    let near_tone = lanes(s, #[inline(always)] |i| w[i].soft.tone);
    let sun = put(s, air.sun);
    let sl = air.sunlight;
    let beam = match &d.job.pane {
        Some(p) => {
            let v = sub(wp, put(s, p.centre));
            let t = dot(v, put(s, p.t));
            let least = dot(sub(wp, eye), fwd).max(d.near) * p.least / dot(smooth_n, toward).abs().max(0.2);
            let side = tie(#[inline(always)] |i: usize| {
                let x = dot(v, put(s, if i == 0 { p.a } else { p.b })) + p.full[i] * 0.5;
                let wide = (t * p.soft[i]).max(least * p.long[i]).max(1e-5);
                let past = tie(#[inline(always)] |x: F<S>| {
                    let x = hold(x, 0.0, p.full[i]);
                    let n = (x / p.every[i]).floor();
                    n * p.open[i] + (x - n * p.every[i]).min(p.open[i])
                });
                (past(x + wide * 0.5) - past(x - wide * 0.5)) / wide
            });
            t.simd_gt(0.0).select(lit * side(0) * side(1), all(s, 0.0))
        }
        None => lit,
    };
    let diff = dot(n, sun).max(0.0) * beam;
    let hemi = n[1] * 0.5 + 0.5;
    let under = match (floor, soil) {
        (Some(f), Some(c)) if !th.ground => {
            let high = wp[1] - f.y;
            let side = ((wp[0] - f.mid[0]) / f.half[0].max(1e-3)).abs().max(((wp[2] - f.mid[1]) / f.half[1].max(1e-3)).abs());
            let k = 0.6 * grown(s, -high / (bands * 0.5)) * ramp(s, 1.2, 1.0, side);
            let k = wp[1].simd_gt(f.y - 0.01).select(k, all(s, 0.0));
            three!(i, air.ground[i] + (c[i] * 1.25 - air.ground[i]) * k)
        }
        _ => put(s, air.ground),
    };
    let side = dot(n, put(s, d.job.fill));
    let lifted = if th.unturned() { side.abs() } else { side.max(0.0) } * 0.72 * (1.0 - 0.75 * diff) * open * (1.0 - 0.5 * air.dim);
    let amb = three!(c, (under[c] + (air.sky[c] - under[c]) * hemi) * (open + (1.0 - open) * near_tone[c] * 0.45) + air.sky[c] * lifted);
    let diff = diff * (0.55 + 0.45 * open);
    let spec = if shine > 0.0 {
        let half = norm(s, add(sun, toward));
        let (half, thin) = across.map_or((half, all(s, 1.0)), |c| (norm(s, sub(half, mul(c, dot(half, c) * 0.8))), 1.0 - 0.3 * dot(c, c)));
        power(s, dot(n, half).max(0.0), 8.0 + 120.0 * shine) * shine * 0.6 * beam * thin
    } else {
        all(s, 0.0)
    };
    let facing = dot(n, toward).max(0.0);
    let off = 1.0 - facing;
    let off2 = off * off;
    let rim = off * off2 * 0.12;
    let pool = match air.spot {
        Some(r) => {
            let (dx, dz) = (wp[0] - look[0], wp[2] - look[2]);
            let k = hold(((dx * dx + dz * dz).sqrt() - r) / (0.8 * r), 0.0, 1.0);
            1.0 - k * k * (3.0 - 2.0 * k) * air.dim
        }
        None => all(s, 1.0),
    };
    let diff = diff * pool;
    let calm = (0.1 + 0.9 * pool) * (1.0 - 0.65 * air.dim * (1.0 - lit) * smooth(all(s, 0.0), all(s, 0.4), dot(n, sun).abs()));
    let amb = mul(amb, calm);
    let mut col = if metal > 0.0 || shine > 0.55 {
        let bounce = sub(mul(n, 2.0 * dot(n, toward)), toward);
        let mut env = s.vectorize(#[inline(always)] || studio(s, d, rig, bounce, shine));
        if let (Some(f), Some(c)) = (floor, soil) {
            let low = bounce[1].simd_lt(0.15);
            if low.any_true() {
                let k = ramp(s, 0.06 + 0.2 * (1.0 - shine), -0.05 - 0.2 * (1.0 - shine), bounce[1]);
                let far = ((wp[1] - f.y).max(0.0) / (-bounce[1]).max(0.02) / bands).min(6.0);
                let k = low.select(k * grown(s, far * -0.35) * pool, all(s, 0.0));
                env = three!(i, env[i] + (c[i] - env[i]) * k);
            }
        }
        if let Some(g) = nook.filter(|_| metal > 0.0 || shine > 0.75) {
            let v = s.vectorize(#[inline(always)] || mirror(s, g, add(wp, mul(smooth_n, all(s, g.cell * 1.5))), bounce));
            let sun = 0.42 + 0.4 * air.sun[1].max(0.0);
            env = three!(i, env[i] * v[3] + v[i] * sun * (air.sky[i] * 0.5 + sl[i] * 0.5));
        }
        if let Some(p) = seen {
            env = three!(i, env[i] + (p[i] - env[i]) * p[3]);
        }
        let env = mul(env, 0.35 + 0.65 * open);
        let off5 = off * (off2 * off2);
        let coat = if metal > 0.0 { all(s, 0.0) } else { (0.04 + 0.96 * off5) * (shine - 0.55) * 2.0 };
        let edge = off5 * 0.7;
        let own = if th.liquid {
            let top = base[0].max(base[1]).max(base[2]).max(1e-4);
            let k = ramp(s, 0.9, 0.99, smooth_n[1]);
            three!(c, 1.0 + ((0.1 + 0.9 * base[c] / top) * 0.7 - 1.0) * k)
        } else {
            put(s, [1.0; 3])
        };
        three!(c, {
            let plain = base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]);
            let tone = base[c] + (1.0 - base[c]) * edge;
            let shiny = tone * (env[c] * 1.1 * (0.35 + 0.65 * pool) + diff * 0.1);
            plain + (shiny - plain) * metal + (env[c] * coat + rim * amb[c]) * own[c]
        })
    } else {
        three!(c, base[c] * (amb[c] * 0.42 + diff * 0.95 * sl[c]) + rim * amb[c])
    };
    if let Some(p) = seen.filter(|_| metal <= 0.0) {
        let low = off * off2;
        let k = (all(s, (shine - 0.55).max(0.0) * 1.6) * (0.3 + 0.7 * low)).max(wet * (0.1 + 0.4 * low)).max(still * (0.36 + 0.45 * low)) * p[3];
        let grey = (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]) * wet * 0.5;
        col = three!(c, col[c] + (p[c] * (1.0 - wet * 0.5) + grey - col[c]) * k);
    }
    if th.thin {
        let top = base[0].max(base[1]).max(base[2]).max(1e-4);
        let back = (-dot(n, sun)).max(0.0) * beam * (0.55 + 0.45 * open) * pool;
        let warm = (base[1] - base[0].max(base[2])).max(0.0) * 0.3;
        let leaf = [base[0] + warm, base[1], base[2]];
        col = three!(c, col[c] + leaf[c] * (0.42 + 0.4 * leaf[c] / top) * back * sl[c]);
    }
    let mut gloss = three!(c, spec * sl[c] * (1.0 + (base[c] - 1.0) * metal));
    for (at, lamp) in lamps.iter().enumerate() {
        let to = sub(put(s, lamp.p), wp);
        let far2 = dot(to, to);
        let far = far2.sqrt();
        let q = far / lamp.reach;
        let cone = match lamp.aim {
            Some((dir, out, full, _)) => ramp(s, out, full, -dot(to, put(s, dir)) / far.max(1e-5)),
            None => all(s, 1.0),
        };
        let on = cone.simd_gt(0.0) & q.simd_lt(1.0);
        if !on.any_true() {
            continue;
        }
        let dir = mul(to, 1.0 / far.max(1e-4));
        let room = 1.0 - q * q;
        let fall = room * room * if lamp.aim.is_some() { 1.0 / (1.0 + 6.0 * q * q) } else { 1.35 / (0.8 + 5.0 * q * q) } * cone;
        let seen = match &lamp.shade {
            Some(x) => lane(s, #[inline(always)] |i| if on.test(i) { x.light([wp[0][i], wp[1][i], wp[2][i]], [smooth_n[0][i], smooth_n[1][i], smooth_n[2][i]]) } else { 0.0 }),
            None => lane(s, #[inline(always)] |i| w[i].soft.lamps[at]),
        };
        let fall = on.select(fall * seen, all(s, 0.0));
        let face = ((dot(n, dir) + 0.15) / 1.15).max(0.0);
        let side = dot(n, norm(s, add(dir, toward))).max(0.0);
        let gl = if shine > 0.0 { power(s, side, 8.0 + 120.0 * shine) * shine * 0.8 } else { all(s, 0.0) };
        let part = fall * (face * (0.7 + 0.3 * open) + 0.16 * open) * ((1.0 - 0.6 * metal) * if lamp.aim.is_some() { 0.7 } else { 1.0 });
        for c in 0..3 {
            col[c] += base[c] * lamp.c[c] * part;
            gloss[c] += lamp.c[c] * fall * gl * (1.0 + (base[c] - 1.0) * metal);
        }
        if metal > 0.0 {
            let two = side * side;
            let four = two * two;
            let soft = side * (four * four) * 1.5;
            for c in 0..3 {
                gloss[c] += metal * base[c] * lamp.c[c] * fall * soft;
            }
        }
    }
    let mut col = rich(s, col);
    if th.ground && th.endless && (air.haze.is_none() || air.zenith.is_none()) && air.back.is_some() {
        let (dx, dz) = (wp[0] - look[0], wp[2] - look[2]);
        let from = super::sub(view.eye, look);
        let span = super::dot(from, from).sqrt().max(0.5);
        let k = ramp(s, 0.7, 2.6, (dx * dx + dz * dz).sqrt() / span);
        let to = beyond(s, d, sub(wp, eye), col);
        col = three!(c, col[c] + (to[c] - col[c]) * k);
        gloss = mul(gloss, 1.0 - k);
    }
    if let Some(hz) = air.haze {
        let away = sub(wp, eye);
        let far = dot(away, away).sqrt() / hz;
        let k = 1.0 - grown(s, -(far * far));
        let fog = beyond(s, d, away, put(s, air.sky));
        col = three!(c, col[c] + (fog[c] - col[c]) * k);
        gloss = mul(gloss, 1.0 - k);
    }
    let out = add(col, gloss);
    eight!(i, [out[0][i], out[1][i], out[2][i]])
}
