alias P3 = array<f32, 3>;
alias P2 = array<f32, 2>;

struct Tri { scr: array<P3, 3>, p: array<P3, 3>, n: array<P3, 3>, rest: array<P3, 3>, uv: array<P2, 3>, area: f32, who: u32, mat_id: u32 }
struct Thing { flags: u32, shine: f32, fade: f32, loud: f32, tint: P3, keep: u32, skin: u32, along: u32, grain: f32, snow: f32, top: f32, amp: f32, wave: f32, speed: f32, deep: f32, shore: u32, wet: f32, air: f32 }
struct Mat { color: vec3f, metal: f32, rough: f32, alpha: f32, cut: f32, flags: u32, tex: u32, holes: u32, w: u32, h: u32, ink: u32 }
struct Air { sun: vec3f, has: u32, sky: vec3f, x1: f32, sunlight: vec3f, x2: f32, ground: vec3f, x3: f32, back: vec3f, x4: f32, zenith: vec3f, x5: f32, horizon: vec3f, x6: f32 }
struct Lamp { p: P3, reach: f32, c: P3, flags: u32, aim: P3, out: f32, full: f32, beam: f32, right: P3, up: P3, dir: P3, k: f32, size: u32, at: u32 }
struct Scene {
    eye: vec3f, f: f32,
    look: vec3f, aspect: f32,
    fwd: vec3f, t: f32,
    right: vec3f, faint: f32,
    up: vec3f, cell: f32,
    key: vec3f, home: f32,
    side: vec3f, bands: f32,
    lamp: vec3f, ground_y: f32,
    floor_color: vec3f, nook_floor: f32,
    soil: vec3f, reach: f32,
    low: vec3f, soft: f32,
    s_right: vec3f, bright: f32,
    s_up: vec3f, haze: f32,
    s_dir: vec3f, spot: f32,
    s_centre: vec3f, dim: f32,
    n: vec3u, stars: f32,
    airs: array<Air, 3>,
    floor_half: vec2f, floor_mid: vec2f,
    w: u32, h: u32, ss: u32, bw: u32,
    bh: u32, first: u32, tall: u32, flags: u32,
    size: u32, lamps: u32, halo: u32, blend: f32,
    least_at: u32, near_at: u32, cones_at: u32, rough_at: u32,
    mid_at: u32, far_at: u32, mats_at: u32, kept_at: u32,
    halo_at: u32, nodes_at: u32, room: u32, kinds_at: u32,
    sides_at: u32, boxes_at: u32, busy: u32, x1: u32,
    tiny: f32, small: f32, x2: f32, x3: f32,
    fill: vec3f, x4: f32,
    pond_at: u32, pond_w: u32, pond_h: u32, top: u32,
    rows: u32, span: u32, deep_at: u32, live_at: u32,
    panes: array<vec4f, 6>,
}

const LEAFY = 1u; const GROUND = 2u; const ENDLESS = 4u; const EMIT = 8u; const SOFT = 16u; const MIRROR = 32u; const FLAME = 64u; const SKIN = 128u; const SEA = 256u; const TINT = 512u; const SHINE = 1024u; const SNOW = 2048u; const POOL = 4096u; const BLOCK = 8192u; const BEVEL = 16384u; const NIGHT = 32768u; const LIQUID = 65536u; const THIN = 131072u; const WOOD = 262144u;
const BLEND = 1u; const GLOW = 2u; const CUT = 4u; const TEX = 8u; const HOLES = 16u; const SMALL = 32u; const WORN = 64u; const SCREEN = 128u;
const BACK = 1u; const ZENITH = 2u;
const FLOOR = 1u; const NOOK = 2u; const SHADE = 4u; const HAZE = 8u; const SPOT = 16u; const SIDES = 32u; const GLOWING = 64u; const BEAMS = 128u; const LENSES = 256u; const SHADOWS = 512u; const NOOK_FLOOR = 1024u; const CLEAR = 2048u; const SOIL = 4096u; const DEEP = 8192u; const WINDOW = 16384u;
const AIMED = 1u; const SHADED = 2u;
const NONE = 0xFFFFFFFFu;
const TURN = 6.28318530718;

@group(0) @binding(0) var<uniform> s: Scene;
@group(0) @binding(1) var<storage, read> tris: array<Tri>;
@group(0) @binding(2) var<storage, read> things: array<Thing>;
@group(0) @binding(3) var<storage, read> lamps: array<Lamp>;
@group(0) @binding(4) var<storage, read> fixed: array<u32>;
@group(0) @binding(5) var<storage, read> singles: array<f32>;
@group(0) @binding(6) var<storage, read> quads: array<vec4u>;

fn quad(i: u32) -> vec4f { return bitcast<vec4f>(quads[i]); }
fn has(v: u32, bit: u32) -> bool { return (v & bit) != 0u; }
fn v3(a: P3) -> vec3f { return vec3f(a[0], a[1], a[2]); }
fn v2(a: P2) -> vec2f { return vec2f(a[0], a[1]); }
fn mat_from(a: vec4u, b: vec4u, c: vec4u, ink: u32) -> Mat {
    let x = bitcast<vec4f>(a);
    let y = bitcast<vec3f>(b.xyz);
    return Mat(x.xyz, x.w, y.x, y.y, y.z, b.w, c.x, c.y, c.z, c.w, ink);
}
fn fixed4(o: u32) -> vec4u { return vec4u(fixed[o], fixed[o + 1u], fixed[o + 2u], fixed[o + 3u]); }
fn mat_of(i: u32) -> Mat {
    if ((i & 0x800000u) != 0u) {
        let o = s.live_at + (i & 0x7FFFFFu) * 4u;
        return mat_from(quads[o], quads[o + 1u], quads[o + 2u], quads[o + 3u].x);
    }
    let o = s.mats_at + i * 16u;
    return mat_from(fixed4(o), fixed4(o + 4u), fixed4(o + 8u), fixed[o + 12u]);
}
fn mat_flags(id: u32) -> u32 {
    let i = tris[id].mat_id & 0xFFFFFFu;
    if ((i & 0x800000u) != 0u) { return quads[s.live_at + (i & 0x7FFFFFu) * 4u + 1u].w; }
    return fixed[s.mats_at + i * 16u + 7u];
}
fn byte_at(i: u32) -> u32 { return (fixed[i >> 2u] >> ((i & 3u) * 8u)) & 255u; }

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let k = clamp((x - a) / (b - a), 0.0, 1.0);
    return k * k * (3.0 - 2.0 * k);
}
fn sq(x: f32) -> f32 { return x * x; }
fn power(x: f32, k: f32) -> f32 {
    if (x <= 1e-30) { return 0.0; }
    return pow(x, k);
}
fn unit(a: vec3f) -> vec3f {
    let l = sqrt(dot(a, a));
    if (l > 1e-9) { return a * (1.0 / l); }
    return vec3f(0.0, 1.0, 0.0);
}
fn unroll(c: f32) -> f32 {
    if (c <= 0.75) { return c; }
    return 0.75 - 0.25 * log(1.0 - min((c - 0.75) / 0.25, 0.999));
}
fn unroll3(c: vec3f) -> vec3f { return vec3f(unroll(c.x), unroll(c.y), unroll(c.z)); }
fn rich(had: vec3f) -> vec3f {
    let light = 0.2126 * had.x + 0.7152 * had.y + 0.0722 * had.z;
    let c = max(light + (had - light) * 1.14, vec3f(0.0));
    let top = max(max(c.x, c.y), c.z);
    let low = min(min(c.x, c.y), c.z);
    if (top <= 0.55) { return c; }
    let held = 0.55 + 0.33 * (1.0 - exp(-(top - 0.55) / 0.33));
    return c * (1.0 + (held / top - 1.0) * ((top - low) / top));
}
fn dice(x: i32, y: i32, z: i32) -> f32 {
    var v = (u32(x) * 0x9E3779B1u) ^ (u32(y) * 0x85EBCA77u) ^ (u32(z) * 0xC2B2AE3Du);
    v = (v ^ (v >> 15u)) * 0x2C1B3C6Du;
    v ^= v >> 13u;
    return f32(v & 0xFFFFFFu) * (2.0 / 16777215.0) - 1.0;
}
fn stir(had: vec4u) -> vec4f {
    var a = (had ^ (had >> vec4u(15u))) * 0x2C1B3C6Du;
    a ^= a >> vec4u(13u);
    return vec4f(a & vec4u(0xFFFFFFu)) * (2.0 / 16777215.0) - 1.0;
}
fn noise(p: vec3f) -> f32 {
    let b = floor(p);
    var f = p - b;
    f = f * f * (3.0 - 2.0 * f);
    let i = vec3i(b);
    let many = vec3u(0x9E3779B1u, 0x85EBCA77u, 0xC2B2AE3Du);
    let h0 = vec3u(i) * many;
    let h1 = vec3u(i + 1) * many;
    let low = vec4u(h0.x ^ h0.y, h1.x ^ h0.y, h0.x ^ h1.y, h1.x ^ h1.y);
    let u = stir(low ^ vec4u(h0.z));
    let v = stir(low ^ vec4u(h1.z));
    let r = u.xz + (u.yw - u.xz) * f.x;
    let q = v.xz + (v.yw - v.xz) * f.x;
    let m = r.x + (r.y - r.x) * f.y;
    let n = q.x + (q.y - q.x) * f.y;
    return m + (n - m) * f.z;
}
fn cloud(p: vec3f, octaves: i32, blur: f32) -> f32 {
    var sum = 0.0;
    var k = 0.5;
    var f = 1.0;
    for (var i = 0; i < octaves; i++) {
        let seen = clamp(1.0 - blur * f * 1.2, 0.0, 1.0);
        if (seen <= 0.0) { break; }
        sum += k * seen * noise(p * f + 7.3 * f);
        k *= 0.5;
        f *= 2.03;
    }
    return sum;
}
fn plank(q: vec3f, b: f32) -> vec3f {
    let row = floor(q.x * 3.2);
    let shift = dice(i32(row), 7, 5) * 0.5 + 0.5;
    let z = q.z * 0.42 + shift;
    let col = floor(z);
    let tone = dice(i32(row), i32(col), 11);
    let side = min(q.x * 3.2 - row, 1.0 - q.x * 3.2 + row) / 3.2;
    let end = min(z - col, 1.0 - z + col) / 0.42;
    let gap = 0.005 + b * 0.5;
    let seen = min(0.012 / gap, 1.0);
    return vec3f(1.0 - (1.0 - ease(gap * 0.4, gap * 1.6, min(side, end))) * seen, tone, dice(i32(row), i32(col), 23) * 4.0);
}
fn bricks(q: vec3f, n: vec3f) -> vec2f {
    let m = abs(n);
    if (m.y > m.x && m.y > m.z) { return q.xz; }
    if (m.x > m.z) { return q.zy; }
    return q.xy;
}
fn odd(row: f32) -> f32 {
    if (i32(row) % 2 == 0) { return 0.0; }
    return 0.5;
}
fn fine(b: f32, f: f32) -> f32 { return clamp(1.0 - b * f * 1.2, 0.0, 1.0); }
fn hair(p: vec3f, b: f32, f: f32) -> f32 {
    let k = fine(b, f);
    if (k > 0.0) { return noise(p) * k; }
    return 0.0;
}
fn weave(q: vec3f, n: vec3f) -> vec2f {
    if (abs(n.y) > 0.7) { return q.xz; }
    return vec2f(q.x + q.z, q.y);
}

fn pore(q: vec3f, b: f32) -> f32 {
    let k = clamp(1.0 - b * 180.0, 0.0, 1.0);
    if (k > 0.0) { return ease(0.1, 0.55, noise(q * vec3f(5.0, 150.0, 150.0))) * k * k; }
    return 0.0;
}
fn close(q: vec3f, b: f32) -> f32 {
    let k = clamp(1.0 - b * 456.0, 0.0, 1.0);
    var fibre = 0.0;
    if (k > 0.0) { fibre = noise(q * vec3f(12.0, 380.0, 380.0)) * k * k; }
    return fibre * 0.05 - pore(q, b) * 0.19;
}

fn tinted(who: u32, p: vec3f, n: vec3f, blur: f32) -> vec3f {
    let grain = things[who].grain;
    let along = things[who].along;
    let q = p / grain;
    let b = blur / grain;
    let l = q[along];
    let a = q[(along + 1u) % 3u];
    let c = q[(along + 2u) % 3u];
    switch (things[who].skin) {
        case 0u: {
            let warp = cloud(vec3f(l * 0.7, a * 2.2, c * 2.2), 3, b * 2.2);
            let ring = sin((a * 1.7 + c * 2.3 + warp * 1.6) * 9.0) * fine(b, 4.0);
            let v = 0.9 + ring * 0.11 + warp * 0.22 + hair(vec3f(l * 3.0, a * 55.0, c * 55.0), b, 55.0) * 0.09 + close(vec3f(l, a, c), b);
            return vec3f(v, v * (0.985 + ring * 0.02), v * (0.96 + ring * 0.03));
        }
        case 1u: {
            let e = plank(q, b);
            let way = q.z * 0.9 + e.z * 17.0;
            let warp = cloud(vec3f(q.x * 5.0 + e.z * 9.0, e.z * 3.0, way), 3, b * 5.0);
            let ring = sin((q.x * 6.0 + warp * 1.3) * 7.0) * fine(b, 7.0);
            let v = (0.95 + e.y * 0.13 + ring * 0.045 + warp * 0.1 + hair(vec3f(q.x * 70.0, e.z, way * 3.0), b, 70.0) * 0.06 + close(vec3f(way, q.x, e.z), b)) * (0.62 + 0.38 * e.x);
            return vec3f(v, v * (0.985 + ring * 0.01), v * (0.96 + e.y * 0.03));
        }
        case 2u: {
            let big = cloud(q * 2.5, 5, b * 2.5);
            let turn = vec3f(q.x * 0.8 + q.z * 0.6, q.y * 0.8 - q.x * 0.36 + q.z * 0.48, q.z * 0.64 - q.y * 0.6 - q.x * 0.48);
            return vec3f(0.95 + big * 0.3 + cloud(turn * 24.0, 3, b * 24.0) * 0.16);
        }
        case 3u: {
            let w = cloud(q * 1.6, 5, b * 1.6);
            let vein = 1.0 - abs(sin((q.x * 1.3 + q.y * 2.1 + q.z * 0.9 + w * 3.4) * 2.4));
            let v = sq(vein * sq(vein)) * vein;
            return vec3f(1.0 - v * 0.42, 1.0 - v * 0.4, 1.0 - v * 0.36) + w * 0.06;
        }
        case 4u: {
            return vec3f(0.97 + (hair(vec3f(l * 1.4, a * 90.0, c * 90.0), b, 90.0) + 0.6 * hair(vec3f(l * 0.8, a * 28.0, c * 28.0), b, 28.0)) * 0.09);
        }
        case 5u: {
            let big = cloud(q * 3.0, 4, b * 3.0);
            let pore = cloud(q * 19.0, 3, b * 19.0);
            let bake = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
            let v = 1.12 - bake * 0.3 + big * 0.5 + pore * 0.16;
            return vec3f(v, v * (0.99 - bake * 0.08), v * (0.98 - bake * 0.16));
        }
        case 6u: {
            let u = bricks(q, n);
            let row = floor(u.y * 7.0);
            let x = u.x * 3.0 + odd(row);
            let fx = x - floor(x);
            let fy = u.y * 7.0 - row;
            let soft = max(b * 7.0, 0.03);
            let edge = min(min(fx, 1.0 - fx) * 2.33, min(fy, 1.0 - fy));
            let k = ease(0.07 - soft * 0.5, 0.07 + soft, edge);
            let tone = 1.0 + dice(i32(floor(x)), i32(row), 3) * 0.2 + cloud(q * 12.0, 3, b * 12.0) * 0.25;
            let dry = vec3f(0.78, 0.84, 0.9);
            return dry + (tone - dry) * k;
        }
        case 7u: {
            let big = cloud(q * 0.8, 4, b * 0.8);
            let blade = hair(vec3f(q.x * 38.0, q.y * 8.0, q.z * 38.0), b, 38.0) + hair(vec3f(q.x * 14.0, q.y * 4.0, q.z * 14.0), b, 14.0) * 0.6;
            let v = 0.95 + big * 0.4 + blade * 0.17;
            return vec3f(v * (1.0 + big * 0.25), v, v * 0.92);
        }
        case 8u: {
            let u = weave(q, n);
            let w = sin(u.x * 180.0) * sin(u.y * 180.0) * fine(b, 75.0);
            return vec3f(0.96 + w * 0.09 + cloud(q * 3.0, 3, b * 3.0) * 0.1);
        }
        default: {
            let big = cloud(q * 2.2, 5, b * 2.2);
            let v = 0.92 + big * 0.5 + sin(q.y * 9.0 + big * 4.0) * fine(b, 3.0) * 0.06;
            return vec3f(v, v * 0.985, v * 0.97);
        }
    }
}

fn high(who: u32, p: vec3f, n: vec3f, blur: f32) -> f32 {
    let grain = things[who].grain;
    let along = things[who].along;
    let q = p / grain;
    let b = blur / grain;
    let l = q[along];
    let a = q[(along + 1u) % 3u];
    let c = q[(along + 2u) % 3u];
    switch (things[who].skin) {
        case 0u: { return hair(vec3f(l * 3.0, a * 55.0, c * 55.0), b, 55.0) * 0.0014 - pore(vec3f(l, a, c), b) * 0.0005; }
        case 1u: {
            let e = plank(q, b);
            return e.x * 0.008 - pore(vec3f(q.z * 0.9 + e.z * 17.0, q.x, e.z), b) * 0.0005;
        }
        case 2u: { return cloud(q * 24.0, 2, b * 24.0) * 0.004; }
        case 4u: { return hair(vec3f(l * 1.4, a * 90.0, c * 90.0), b, 90.0) * 0.0012; }
        case 5u: { return cloud(q * 3.0, 3, b * 3.0) * 0.03 + cloud(q * 19.0, 2, b * 19.0) * 0.014; }
        case 6u: {
            let u = bricks(q, n);
            let row = floor(u.y * 7.0);
            let x = u.x * 3.0 + odd(row);
            let fx = x - floor(x);
            let fy = u.y * 7.0 - row;
            let soft = max(b * 7.0, 0.03);
            return ease(0.07 - soft * 0.5, 0.07 + soft, min(min(fx, 1.0 - fx) * 2.33, min(fy, 1.0 - fy))) * 0.015;
        }
        case 7u: { return hair(vec3f(q.x * 38.0, q.y * 8.0, q.z * 38.0), b, 38.0) * 0.012; }
        case 8u: {
            let u = weave(q, n);
            return sin(u.x * 180.0) * sin(u.y * 180.0) * fine(b, 75.0) * 0.002;
        }
        case 9u: { return cloud(q * 2.2, 4, b * 2.2) * 0.07; }
        default: { return 0.0; }
    }
}

fn rise(who: u32, x: f32, z: f32, t: f32) -> f32 {
    let amp = things[who].amp;
    if (amp <= 0.0) { return 0.0; }
    let wave = things[who].wave;
    let deep = things[who].deep;
    let k = TURN / wave;
    let w = t * sqrt(9.8 * TURN / wave) * 0.5 * things[who].speed;
    let bend = noise(vec3f(x * 0.9 / wave, z * 0.25 / wave, t * 0.12)) * 1.5;
    let group = 0.8 + 0.35 * noise(vec3f(x * 0.45 / wave, (z * k - w) * 0.16, 4.0));
    let v = vec3f(k * z - w + bend, 1.9 * k * (0.9 * z + 0.44 * x) - 1.38 * w, 3.1 * k * (0.85 * z - 0.53 * x) - 1.76 * w);
    let peak = 2.0 * exp(sin(v) - 1.0) - 0.73;
    let h = 0.72 * group * peak.x + 0.2 * peak.y + 0.11 * peak.z;
    var calm = 1.0;
    if (things[who].shore != 0u) { calm = ease(0.0, wave * 1.1, deep - z); }
    let far = ease(deep * 1.6, deep, -z);
    return amp * (h * far + 0.5) * calm;
}
fn sea_look(who: u32, x: f32, z: f32, t: f32, base: vec3f, blur: f32) -> vec4f {
    let amp = things[who].amp;
    let wave = things[who].wave;
    var h = 0.0;
    if (amp > 0.0) { h = rise(who, x, z, t) / amp - 0.5; }
    var shore = 9.0;
    if (things[who].shore != 0u) { shore = (things[who].deep - z) / wave; }
    let lift = ease(-0.4, 1.1, h) * 0.55 + ease(1.5, 0.0, shore) * 0.75;
    let light = base * 1.25 + vec3f(0.05, 0.13, 0.12);
    let body = base * 0.62 + (light - base * 0.62) * min(lift, 1.0);
    let q = vec3f(x * 5.0 / wave, z * 5.0 / wave, t * 0.35);
    let lace = cloud(q, 4, blur * 5.0 / wave);
    let thin = 1.0 - abs(cloud(vec3f(q.x * 1.7, q.y * 1.7, q.z + 9.0), 3, blur * 8.0 / wave) * 3.2);
    var crest = 0.0;
    if (amp > 0.0) { crest = ease(0.72, 1.02, h + lace * 0.55) + ease(0.25, 0.8, h) * ease(0.72, 0.98, thin) * 0.55; }
    let edge = ease(0.17, 0.05, shore + lace * 0.16) + ease(0.75, 0.1, shore) * ease(0.6, 0.95, thin) * 0.75;
    let foam = clamp(crest + edge, 0.0, 1.0);
    return vec4f(body + (vec3f(0.93, 0.96, 0.96) - body) * foam, foam);
}
fn swell(x: f32, z: f32, t: f32, a: f32, b: f32) -> f32 {
    let one = noise(vec3f(x * 2.1, z * 3.0 - t * 1.1, t * 0.7)) * 0.05 * a;
    if (b > 0.0) { return one + noise(vec3f(x * 6.3 + 4.0, z * 8.0 - t * 2.0, t * 1.1)) * 0.014 * b; }
    return one;
}
fn ripple(x: f32, z: f32, t: f32, blur: f32) -> vec2f {
    let a = clamp(1.0 - blur * 3.0, 0.0, 1.0);
    let b = clamp(1.0 - blur * 9.0, 0.0, 1.0);
    let e = max(blur, 0.01);
    let h = swell(x, z, t, a, b);
    return vec2f(swell(x + e, z, t, a, b) - h, swell(x, z + e, t, a, b) - h) / e;
}

fn toward(a: u32, way: vec3f) -> vec4f {
    let bits = s.airs[a].has;
    if (!has(bits, ZENITH)) { return vec4f(s.airs[a].back, select(0.0, 1.0, has(bits, BACK))); }
    let d = unit(way);
    let up = d.y;
    let horizon = s.airs[a].horizon;
    if (up >= 0.0) {
        let k = ease(0.0, 0.55, up);
        let near = max(dot(d, s.airs[a].sun), 0.0);
        let halo = power(near, 24.0) * 0.35 + power(near, 220.0) * 0.5 + ease(0.9988, 0.9992, near) * 1.6;
        return vec4f(horizon + (s.airs[a].zenith - horizon) * k + s.airs[a].sunlight * halo, 1.0);
    }
    return vec4f(horizon + (s.airs[a].ground * 0.7 - horizon) * ease(0.0, -0.12, up), 1.0);
}
fn plain_back() -> vec4f { return vec4f(unroll3(s.airs[0].back), select(0.0, 1.0, has(s.airs[0].has, BACK))); }
fn back_dir(d: vec3f) -> vec4f {
    if (!has(s.airs[0].has, ZENITH)) { return plain_back(); }
    if (!has(s.flags, SIDES)) { return toward(0u, d); }
    var a = toward(1u, d);
    var b = toward(2u, d);
    if (!has(s.airs[1].has, ZENITH)) { a = vec4f(unroll3(a.xyz), a.w); }
    if (!has(s.airs[2].has, ZENITH)) { b = vec4f(unroll3(b.xyz), b.w); }
    if (a.w > 0.0 && b.w > 0.0) { return vec4f(a.xyz + (b.xyz - a.xyz) * s.blend, 1.0); }
    if (a.w > 0.0) { return a; }
    return b;
}
fn next(seed: ptr<function, u32>) -> f32 {
    var h = *seed;
    h ^= h >> 15u; h *= 0x2C1B3C6Du; h ^= h >> 12u; h *= 0x297A2D39u; h ^= h >> 15u;
    *seed = h;
    return f32(h) / 4294967296.0;
}
fn star(way: vec3f, many: f32, t: f32) -> f32 {
    let d = unit(way);
    let m = abs(d);
    var axis = 0u;
    if (m.z >= m.x && m.z >= m.y) { axis = 2u; } else if (m.y >= m.x) { axis = 1u; }
    let far = max(m[axis], 1e-6);
    let size = 0.05;
    let u = d[(axis + 1u) % 3u] / far;
    let v = d[(axis + 2u) % 3u] / far;
    let i = floor(u / size);
    let j = floor(v / size);
    var h = (u32(i32(i)) * 0x9E3779B1u) ^ (u32(i32(j)) * 0x85EBCA77u) ^ ((axis * 2u + select(0u, 1u, d[axis] < 0.0)) * 0xC2B2AE3Du);
    if (next(&h) > 0.28 * many) { return 0.0; }
    let x = (i + 0.15 + 0.7 * next(&h)) * size;
    let y = (j + 0.15 + 0.7 * next(&h)) * size;
    let big = sq(sq(next(&h)));
    let phase = next(&h) * TURN;
    let away = sqrt(sq(u - x) + sq(v - y)) / max(1.0 / far, 1.0);
    let broad = 0.0009 + 0.0016 * big;
    let blink = 0.86 + 0.14 * sin(t * (1.2 + 2.0 * big) + phase);
    return ease(broad * 1.6, broad * 0.4, away) * (0.3 + 0.7 * big) * blink * ease(0.0, 0.18, d.y);
}
fn far_stars(way: vec3f, at: vec2f) -> vec3f {
    let d = unit(way);
    let m = abs(d);
    var axis = 0u;
    if (m.z >= m.x && m.z >= m.y) { axis = 2u; } else if (m.y >= m.x) { axis = 1u; }
    let far = max(m[axis], 1e-6);
    let u = d[(axis + 1u) % 3u] / far;
    let v = d[(axis + 2u) % 3u] / far;
    let side = axis * 2u + select(0u, 1u, d[axis] < 0.0);
    var sum = vec3f(0.0);
    for (var layer = 0u; layer < 2u; layer++) {
        let near = layer == 1u;
        let size = select(0.024, 0.09, near);
        let chance = select(0.085, 0.05, near);
        let i = floor(u / size);
        let j = floor(v / size);
        var h = (bitcast<u32>(i32(i)) * 0x9E3779B1u) ^ (bitcast<u32>(i32(j)) * 0x85EBCA77u) ^ ((side + layer * 6u + 7u) * 0xC2B2AE3Du);
        let luck = next(&h);
        let x = (i + 0.12 + 0.76 * next(&h)) * size;
        let y = (j + 0.12 + 0.76 * next(&h)) * size;
        let big = next(&h);
        let warm = next(&h) * 2.0;
        var p = vec3f(0.0);
        p[axis] = select(1.0, -1.0, d[axis] < 0.0);
        p[(axis + 1u) % 3u] = x;
        p[(axis + 2u) % 3u] = y;
        let crowd = 1.0 + 1.1 * noise(unit(p) * 2.6);
        let deep = dot(p, s.fwd);
        if (luck > chance * s.stars * crowd || deep <= 0.0) { continue; }
        let away = length(vec2f(dot(p, s.right), dot(p, s.up)) * (s.f / deep) - at);
        let wide = max(select(0.0013 + 0.0006 * big, 0.0019 + 0.0021 * big * big, near), 1.6 / f32(s.bh));
        let light = select(0.05 + 0.3 * big * big * big, 0.35 + 0.65 * big, near);
        sum += vec3f(0.72 + 0.28 * min(warm, 1.0), 0.84 + 0.12 * (1.0 - abs(warm - 1.0)), 1.0 - 0.34 * max(warm - 1.0, 0.0)) * ease(wide * 1.5, wide * 0.3, away) * light;
    }
    return sum;
}
fn back_at(g: vec2f) -> vec4f {
    let near = has(s.airs[0].has, ZENITH);
    if (!near && s.stars <= 0.0) { return plain_back(); }
    let nx = g.x / f32(s.bw) * 2.0 - 1.0;
    let ny = 1.0 - g.y / f32(s.bh) * 2.0;
    let d = s.fwd + s.right * (nx * s.aspect / s.f) + s.up * (ny / s.f);
    let sky = back_dir(d);
    if (s.stars <= 0.0 || sky.w <= 0.0) { return sky; }
    if (!near) { return vec4f(sky.xyz + max(1.0 - sky.xyz, vec3f(0.0)) * min(far_stars(d, vec2f(nx * s.aspect, ny)), vec3f(1.0)), sky.w); }
    let shown = star(d, max(s.stars, 1.0), s.t) * min(s.stars, 1.0);
    return vec4f(sky.xyz + max(1.0 - sky.xyz, vec3f(0.0)) * shown, sky.w);
}

fn hump(x: f32) -> f32 {
    let u = abs(x);
    if (u < 1.0) { return (4.0 - 6.0 * u * u + 3.0 * u * u * u) / 6.0; }
    if (u < 2.0) { return sq(2.0 - u) * (2.0 - u) / 6.0; }
    return 0.0;
}
fn close_by(p: vec3f) -> f32 {
    let q = (p - s.low) / s.cell - 0.5;
    let n = s.n;
    if (!(all(q >= vec3f(0.0)) && all(q < vec3f(n) - 1.0))) { return 0.0; }
    let b = vec3u(q);
    let f = q - vec3f(b);
    let i = s.near_at + (b.z * n.y + b.y) * n.x + b.x;
    let up = n.x;
    let back = n.y * n.x;
    var l = vec4f(singles[i], singles[i + up], singles[i + back], singles[i + back + up]);
    let r = vec4f(singles[i + 1u], singles[i + up + 1u], singles[i + back + 1u], singles[i + back + up + 1u]);
    l += (r - l) * f.x;
    let a = l.x + (l.y - l.x) * f.y;
    let c = l.z + (l.w - l.z) * f.y;
    return a + (c - a) * f.z;
}
fn wide(p: vec3f, far: bool) -> vec4f {
    let step = select(2u, 4u, far);
    let n = s.n / step;
    let q = (p - s.low) / (s.cell * f32(step)) - 0.5;
    if (!(all(q >= vec3f(0.0)) && all(q < vec3f(n) - 1.0))) { return vec4f(0.0); }
    let b = vec3u(q);
    let f = q - vec3f(b);
    var i = select(s.mid_at, s.far_at, far) + (b.z * n.y + b.y) * n.x + b.x;
    let up = n.x;
    let v = (quad(i) * (1.0 - f.x) + quad(i + 1u) * f.x) * (1.0 - f.y) + (quad(i + up) * (1.0 - f.x) + quad(i + up + 1u) * f.x) * f.y;
    i += n.y * n.x;
    let w = (quad(i) * (1.0 - f.x) + quad(i + 1u) * f.x) * (1.0 - f.y) + (quad(i + up) * (1.0 - f.x) + quad(i + up + 1u) * f.x) * f.y;
    return v * (1.0 - f.z) + w * f.z;
}
fn around(p: vec3f, n: vec3f) -> vec4f {
    if (!has(s.flags, NOOK)) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let up = max(n.y, 0.0);
    let step = s.cell * 1.7;
    let a = p + n * step;
    let b = p + n * (step * 2.0);
    let c = p + n * (step * 4.0);
    let m = wide(b, false);
    var f = vec4f(0.0);
    if (up > 0.05) { f = wide(c, true); }
    var d = vec3f(close_by(a), m.w, f.w);
    let y = s.nook_floor;
    if (has(s.flags, NOOK_FLOOR) && p.y >= y - 1e-4) {
        d += vec3f(hump((a.y - y) / s.cell), hump((b.y - y) / s.cell / 2.0), hump((c.y - y) / s.cell / 4.0));
    }
    let shut = d.x * 0.75 + d.y * (0.2 + 0.5 * up) + d.z * 0.55 * ease(0.05, 1.0, up);
    let sum = m.w + f.w;
    var tone = vec3f(0.0);
    if (sum > 1e-5) { tone = (m.xyz + f.xyz) / sum; }
    return vec4f(tone, exp(-shut));
}
fn between(p: vec3f, lamp: vec3f) -> f32 {
    let d = lamp - p;
    let cell = s.cell;
    let span = sqrt(dot(d, d));
    let end = span - cell * 9.0;
    if (end <= cell * 2.0) { return 1.0; }
    let step = end / 6.0;
    let far = ease(3.5, 6.5, step / cell);
    let dir = d * (1.0 / span);
    var shut = 0.0;
    for (var i = 0; i < 6; i++) {
        let q = p + dir * ((f32(i) + 0.5) * step);
        if (far < 1.0) { shut += wide(q, false).w * step / cell / 2.0 * (1.0 - far); }
        if (far > 0.0) { shut += wide(q, true).w * step / cell / 4.0 * far; }
    }
    return exp(-shut * 2.2 * ease(2.0, 6.0, end / cell));
}
fn mirror(p: vec3f, r: vec3f) -> vec4f {
    var out = vec3f(0.0);
    var left = 1.0;
    var steps = vec4f(4.0, 7.5, 13.0, 21.0);
    for (var i = 0; i < 4; i++) {
        let v = wide(p + r * (s.cell * steps[i]), i > 1);
        if (v.w > 1e-4) {
            let a = left * (1.0 - exp(-v.w * 1.6));
            out += v.xyz / v.w * a;
            left -= a;
        }
    }
    return vec4f(out, 1.0 - left);
}

fn settled(list: u32, many: i32, side: f32, reach: f32, q: vec3f, lean: vec2f, bias: f32, slim_by: f32) -> f32 {
    let lo = vec2i(max((q.xy - reach) / side, vec2f(0.0)));
    let hi = min(vec2i(max((q.xy + reach) / side, vec2f(0.0))) + 1, vec2i(many));
    let end = f32(many) * side;
    var open = true;
    var shut = all(q.xy >= vec2f(reach)) && all(q.xy + reach < vec2f(end));
    let room = (abs(lean.x) + abs(lean.y)) * side * 0.5;
    let slim = min(room, slim_by);
    for (var j = lo.y; j < hi.y; j++) {
        let first = q.z - bias + ((f32(j) + 0.5) * side - q.y) * lean.y - q.x * lean.x;
        for (var i = lo.x; i < hi.x; i++) {
            let e = quad(list + u32(j * many + i));
            let level = first + (f32(i) + 0.5) * side * lean.x;
            open = open && e.x >= level - slim;
            shut = shut && e.w >= 0.999 && e.y < level - room;
        }
        if (!open && !shut) { return -1.0; }
    }
    return select(0.0, 1.0, open);
}
fn above(uv: vec2f, level: f32, slack: f32) -> f32 {
    let n = i32(s.size / 4u);
    let x = uv / 4.0 - 0.5;
    let x0 = floor(x);
    let f = x - x0;
    var out = 0.0;
    for (var c = 0; c < 4; c++) {
        let d = vec2i(c & 1, c >> 1u);
        let i = vec2i(x0) + d;
        if (any(i < vec2i(0)) || any(i >= vec2i(n))) { continue; }
        let e = quad(u32(i.y * n + i.x));
        if (level - e.x <= slack) { continue; }
        let full = clamp((level - e.y) / slack - 1.0, 0.0, 1.0);
        let some = clamp((level - e.x) / slack - 1.0, 0.0, 1.0);
        let part = clamp((e.y - e.z) / max(e.y - e.x, 1e-6), 0.0, 1.0);
        out += select(1.0 - f.x, f.x, d.x == 1) * select(1.0 - f.y, f.y, d.y == 1) * e.w * (some * part + (1.0 - some * part) * full);
    }
    return out;
}
fn bell(x: f32) -> f32 {
    let d = abs(x);
    if (d < 0.5) { return 0.75 - d * d; }
    return 0.5 * sq(max(1.5 - d, 0.0));
}
fn sunny(p: vec3f, n: vec3f) -> f32 {
    let size = f32(s.size);
    let px = 2.0 * s.reach / size;
    let face = -dot(n, s.s_dir);
    if (face <= 0.0) { return 0.0; }
    let lean = clamp(vec2f(dot(n, s.s_right), dot(n, s.s_up)) / max(face, 0.05), vec2f(-6.0), vec2f(6.0)) * px;
    let bias = px * 2.0;
    let scale = size / (2.0 * s.reach);
    let d = p + n * (px * 1.5) - s.s_centre;
    let q = vec3f((dot(d, s.s_right) + s.reach) * scale, (dot(d, s.s_up) + s.reach) * scale, dot(d, s.s_dir));
    let tilt = abs(lean.x) + abs(lean.y);
    let slack = tilt * 8.0 + px * 2.0;
    let slim = 12.0 * s.reach / size;
    let many = i32(s.size / 16u);
    let at = min(vec2i(max(q.xy / 16.0, vec2f(0.0))), vec2i(many - 1));
    let lowest = singles[s.least_at + u32(at.y * many + at.x)];
    if (lowest > 1e38) { return 1.0; }
    var apart = q.z - bias - lowest;
    if (apart <= -tilt * 48.0) { return 1.0; }
    var v = settled(s.rough_at, many, 16.0, clamp((apart + tilt * 24.0) * s.soft / px, 2.2, 18.0) + 2.0, q, lean, bias, slim);
    if (v >= 0.0) { return v; }
    var hit = vec2f(0.0);
    let u = q.xy / 16.0 - 0.5;
    let mid = floor(u + 0.5);
    for (var dj = -1; dj <= 1; dj++) {
        for (var di = -1; di <= 1; di++) {
            let i = mid.x + f32(di);
            let j = mid.y + f32(dj);
            if (i < 0.0 || j < 0.0 || i >= f32(many) || j >= f32(many)) { continue; }
            let e = quad(s.rough_at + u32(i32(j) * many + i32(i)));
            let level = q.z - bias + (i - u.x) * 16.0 * lean.x + (j - u.y) * 16.0 * lean.y;
            if (level - e.x <= slack) { continue; }
            let full = clamp((level - e.y) / slack - 1.0, 0.0, 1.0);
            let some = clamp((level - e.x) / slack - 1.0, 0.0, 1.0);
            let part = clamp((e.y - e.z) / max(e.y - e.x, 1e-6), 0.0, 1.0);
            let w = bell(i - u.x) * bell(j - u.y) * e.w * (some * part + (1.0 - some * part) * full);
            hit += vec2f(w, w * (e.x + (e.z - e.x) * full));
        }
    }
    apart = 0.0;
    if (hit.x > 1e-5) { apart = max(q.z - hit.y / hit.x, 0.0); }
    let broad_by = clamp(apart * s.soft / px, 2.4, 18.0);
    v = settled(0u, i32(s.size / 4u), 4.0, broad_by + 1.0, q, lean, bias, slim);
    if (v >= 0.0) { return v; }
    let broad = ease(4.5, 7.0, broad_by);
    var lit = 0.0;
    var spots = array<vec2f, 4>(vec2f(-0.75, 0.55), vec2f(-0.25, 1.0), vec2f(0.25, 1.0), vec2f(0.75, 0.55));
    if (broad < 1.0) {
        let wide_by = i32(s.size);
        let last = wide_by - 1;
        var sum = 0.0;
        for (var y = 0; y < 4; y++) {
            for (var x = 0; x < 4; x++) {
                let g = q.xy - 0.5 + vec2f(spots[x].x, spots[y].x) * broad_by;
                let g0 = floor(g);
                let a = g - g0;
                let i = vec2i(g0);
                let w = spots[x].y * spots[y].y;
                sum += w;
                if (any(i < vec2i(0)) || any(i >= vec2i(last))) { lit += w; continue; }
                let o = u32(i.y * wide_by + i.x);
                let level = q.z - bias + (g0.x + 0.5 - q.x) * lean.x + (g0.y + 0.5 - q.y) * lean.y;
                let z = vec4f(singles[o], singles[o + 1u], singles[o + s.size], singles[o + s.size + 1u]);
                let t = select(vec4f(0.0), vec4f(1.0), vec4f(level, level + lean.x, level + lean.y, level + lean.x + lean.y) <= z);
                let top = t.x * (1.0 - a.x) + t.y * a.x;
                let bottom = t.z * (1.0 - a.x) + t.w * a.x;
                lit += w * (top * (1.0 - a.y) + bottom * a.y);
            }
        }
        lit /= sum;
    }
    if (broad > 0.0) {
        var shut = 0.0;
        var sum = 0.0;
        for (var y = 0; y < 4; y++) {
            for (var x = 0; x < 4; x++) {
                let o = vec2f(spots[x].x, spots[y].x) * broad_by;
                let w = spots[x].y * spots[y].y;
                shut += w * above(q.xy + o, q.z + o.x * lean.x + o.y * lean.y - bias, tilt * 3.0 + px * 2.0);
                sum += w;
            }
        }
        lit += (1.0 - clamp(shut / sum, 0.0, 1.0) - lit) * broad;
    }
    return lit;
}

fn inside(l: u32, p: vec3f) -> f32 {
    if (!has(lamps[l].flags, AIMED)) { return 1.0; }
    let d = p - v3(lamps[l].p);
    return ease(lamps[l].out, lamps[l].full, dot(d, v3(lamps[l].aim)) / max(sqrt(dot(d, d)), 1e-5));
}
fn cone_light(l: u32, p: vec3f, n: vec3f) -> f32 {
    let o = v3(lamps[l].p);
    let dir = v3(lamps[l].dir);
    let k = lamps[l].k;
    let size = i32(lamps[l].size);
    let far = max(dot(p - o, dir), 0.0);
    let px = far / k;
    let bias = px * 3.0 + 0.004;
    let d = p + n * bias - o;
    let z = dot(d, dir);
    let by = k / max(z, 1e-4);
    let q = vec2f(dot(d, v3(lamps[l].right)), dot(d, v3(lamps[l].up))) * by + f32(size) / 2.0;
    let first = s.cones_at + lamps[l].at;
    var lit = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let i = vec2i(floor(q + vec2f(f32(x), f32(y)) * 1.7));
            if (any(i < vec2i(0)) || any(i >= vec2i(size))) { lit += 1.0; continue; }
            if (z - bias <= singles[first + u32(i.y * size + i.x)]) { lit += 1.0; }
        }
    }
    return lit / 25.0;
}
fn veiled(l: u32, p: vec3f, n: vec3f) -> f32 {
    let o = v3(lamps[l].p);
    let to = o - p;
    let reach = lamps[l].reach;
    if (has(s.flags, NOOK) && has(s.flags, SHADOWS) && !has(lamps[l].flags, AIMED) && dot(to, to) < reach * reach * 0.96) { return 0.12 + 0.88 * between(p + n * (s.cell * 3.0), o); }
    return 1.0;
}
fn beam(l: u32, eye: vec3f, way: vec3f, last: f32) -> f32 {
    if (!has(lamps[l].flags, AIMED) || lamps[l].beam <= 0.0) { return 0.0; }
    let o = v3(lamps[l].p);
    let a = v3(lamps[l].aim);
    let reach = lamps[l].reach;
    let span = sqrt(dot(way, way));
    let d = way * (1.0 / span);
    let end = last * span;
    let v = eye - o;
    let mid = -dot(v, d);
    let off = dot(v, v) - mid * mid;
    let r2 = reach * reach;
    if (off >= r2) { return 0.0; }
    let half_way = sqrt(r2 - off);
    let start = max(mid - half_way, 0.0);
    let to = min(mid + half_way, end);
    if (to <= start) { return 0.0; }
    let c2 = lamps[l].out * lamps[l].out;
    let da = dot(d, a);
    let va = dot(v, a);
    let qa = da * da - c2;
    let qb = 2.0 * (da * va - dot(d, v) * c2);
    let qc = va * va - dot(v, v) * c2;
    var cuts = array<f32, 4>(start, to, to, to);
    let root = qb * qb - 4.0 * qa * qc;
    if (root > 0.0 && abs(qa) > 1e-7) {
        let r = sqrt(root);
        let x = (-qb - r) / (2.0 * qa);
        let y = (-qb + r) / (2.0 * qa);
        cuts[1] = clamp(min(x, y), start, to);
        cuts[2] = clamp(max(x, y), start, to);
    }
    var sum = 0.0;
    for (var k = 0; k < 3; k++) {
        let x = cuts[k];
        let y = cuts[k + 1];
        let m = v + d * ((x + y) * 0.5);
        if (y - x < 1e-5 || (inside(l, o + m) <= 0.0 && dot(m, a) <= 0.0)) { continue; }
        for (var i = 0; i < 8; i++) {
            let q = eye + d * (x + (y - x) * (f32(i) + 0.5) / 8.0);
            let c = q - o;
            let far = sqrt(dot(c, c)) / reach;
            sum += inside(l, q) * sq(max(1.0 - far * far, 0.0)) / (0.25 + 5.0 * far) * (y - x) / 8.0;
        }
    }
    return sum / reach * lamps[l].beam * 1.6;
}

fn bar(angle: f32, w: f32, up: f32, tall: f32) -> f32 {
    var d = angle;
    if (d > TURN / 2.0) { d -= TURN; }
    if (d < -TURN / 2.0) { d += TURN; }
    if (d < -TURN / 2.0) { d += TURN; }
    let k = sq(d / w);
    if (k > 9.0 || (tall <= 0.0 && abs(up) > 0.95)) { return 0.0; }
    return exp(-k);
}
fn studio(r: vec3f, shine: f32) -> vec3f {
    let blur = clamp(1.0 - shine, 0.0, 1.0);
    let up = r.y;
    let soft = 0.04 + 0.25 * blur;
    let horizon = ease(-0.04 - 0.2 * blur, 0.1 + 0.2 * blur, up);
    let k1 = ease(0.9 - soft, 0.95, dot(r, s.key)) * 3.2;
    let k2 = ease(0.93 - soft, 0.97, dot(r, s.side)) * 1.6;
    let far = sq((up - 0.5) / (0.05 + 0.2 * blur));
    var strip = 0.0;
    if (far <= 12.0) { strip = exp(-far) * ease(0.75, 0.35, abs(r.x)) * 1.2; }
    let az = atan2(r.x, r.z) - s.home;
    let tall = ease(0.75, 0.45, abs(up));
    let w = 0.07 + 0.25 * blur;
    let light = min(s.bright, 1.0);
    let strips = (bar(az - 0.9, w, up, tall) * 2.4 + bar(az + 1.7, w, up, tall) * 1.4 + bar(az + 0.5, w + 0.42, up, tall) * 0.5) * tall;
    let lift = 0.2 + 0.5 * power(max(up, 0.0), 0.7) + 0.35 * light;
    let dark = 1.0 - (0.5 * light + 0.1) * max(bar(az - 0.3, 0.16 + 0.3 * blur, up, tall), bar(az + 2.4, 0.4 + 0.3 * blur, up, tall)) * ease(0.95, 0.6, abs(up));
    let low = s.airs[0].ground * (0.2 + 0.3 * light);
    var top = s.lamp * lift;
    if (has(s.airs[0].has, ZENITH)) {
        let seen = s.airs[0].horizon + (s.airs[0].zenith - s.airs[0].horizon) * ease(0.0, 0.6, up);
        top = seen * 0.75 + s.lamp * lift * 0.35;
    }
    return low + (top * dark - low) * horizon + s.lamp * (k1 + k2 + strip) * max(horizon, 0.15) + s.lamp * strips;
}

fn texel(w: u32, h: u32, at: vec2f) -> u32 {
    let uv = at - floor(at);
    return min(u32(uv.y * f32(h)), h - 1u) * w + min(u32(uv.x * f32(w)), w - 1u);
}
fn ink(m: Mat, i: u32) -> vec3f {
    if (has(m.flags, WORN)) {
        if (!has(m.flags, SMALL)) { return quad(m.tex + i).xyz; }
        let p = quads[m.tex + (i >> 2u)][i & 3u];
        let c = vec3u(p & 255u, ((p >> 8u) & 255u) + 256u, ((p >> 16u) & 255u) + 512u);
        return bitcast<vec3f>(vec3u(quads[m.ink + (c.x >> 2u)][c.x & 3u], quads[m.ink + (c.y >> 2u)][c.y & 3u], quads[m.ink + (c.z >> 2u)][c.z & 3u]));
    }
    if (has(m.flags, SMALL)) {
        let o = m.ink + i * 3u;
        return bitcast<vec3f>(vec3u(fixed[m.tex + byte_at(o)], fixed[m.tex + 256u + byte_at(o + 1u)], fixed[m.tex + 512u + byte_at(o + 2u)]));
    }
    let o = m.tex + i * 3u;
    return bitcast<vec3f>(vec3u(fixed[o], fixed[o + 1u], fixed[o + 2u]));
}
fn hole(m: Mat, uv: vec2f) -> f32 {
    let i = texel(m.w, m.h, uv);
    if (has(m.flags, WORN)) {
        if (has(m.flags, SMALL)) { return 1.0; }
        return quad(m.tex + i).w;
    }
    return f32(byte_at(m.holes + i)) / 255.0;
}
fn tex_level(m: Mat, uv: vec2f, level: u32) -> vec3f {
    var start = 0u;
    var x = m.w;
    var y = m.h;
    for (var i = 0u; i < level && (x > 1u || y > 1u); i++) {
        start += x * y;
        x = max(x / 2u, 1u);
        y = max(y / 2u, 1u);
    }
    let g = clamp((uv - floor(uv)) * vec2f(f32(x), f32(y)) - 0.5, vec2f(0.0), vec2f(f32(x - 1u), f32(y - 1u)));
    let i = vec2u(g);
    let j = min(i + 1u, vec2u(x - 1u, y - 1u));
    let f = g - vec2f(i);
    let a = ink(m, start + i.y * x + i.x);
    let b = ink(m, start + i.y * x + j.x);
    let c = ink(m, start + j.y * x + i.x);
    let d = ink(m, start + j.y * x + j.x);
    return (a * (1.0 - f.x) + b * f.x) * (1.0 - f.y) + (c * (1.0 - f.x) + d * f.x) * f.y;
}
fn tex_seen(m: Mat, uv: vec2f, wide: f32) -> vec3f {
    if (min(m.w, m.h) <= 64u) { return ink(m, texel(m.w, m.h, uv)); }
    let level = min(log2(max(wide, 1.0)), 12.0);
    let part = level - floor(level);
    let a = tex_level(m, uv, u32(level));
    if (part < 0.02) { return a; }
    return a + (tex_level(m, uv, u32(level) + 1u) - a) * part;
}
fn tex_sharp(m: Mat, id: u32, uv: vec2f, e1: vec3f, e2: vec3f, n: vec3f, view: vec3f, px: f32) -> vec3f {
    let g = cross(e1, e2);
    let area = max(dot(g, g), 1e-20);
    let facing = max(abs(dot(n, view)), 0.12);
    let lean = view - n * dot(n, view);
    let way = lean * (px * (1.0 / facing - 1.0) / max(sqrt(dot(lean, lean)), 1e-6));
    let a = v2(tris[id].uv[1]) - v2(tris[id].uv[0]);
    let b = v2(tris[id].uv[2]) - v2(tris[id].uv[0]);
    let along = a * (dot(cross(way, e2), g) / area) + b * (dot(cross(e1, way), g) / area);
    let many = clamp(ceil(1.0 / facing - 0.05), 1.0, 8.0);
    let wide = 0.75 * sqrt(abs(a.x * b.y - a.y * b.x) * f32(m.w * m.h) / max(sqrt(area), 1e-12)) * px;
    var sum = vec3f(0.0);
    for (var i = 0u; i < u32(many); i++) {
        let k = (f32(i) + 0.5) / many - 0.5;
        sum += tex_seen(m, clamp(uv + along * k, vec2f(0.0), vec2f(0.99999)), wide);
    }
    return unroll3(sum / many * 0.995);
}
fn un_srgb(c: f32) -> f32 {
    if (c <= 0.04045) { return unroll(c / 12.92); }
    return unroll(pow((c + 0.055) / 1.055, 2.4));
}
fn pond_px(x: u32, y: u32) -> vec4f {
    let i = y * s.pond_w + x;
    let v = unpack4x8unorm(quads[s.pond_at + (i >> 2u)][i & 3u]);
    return vec4f(un_srgb(v.x), un_srgb(v.y), un_srgb(v.z), v.w);
}
fn pond_seen(uv: vec2f) -> vec4f {
    let size = vec2f(f32(s.pond_w), f32(s.pond_h));
    let g = clamp(uv * size - 0.5, vec2f(0.0), size - 1.001);
    let i = vec2u(g);
    let j = min(i + 1u, vec2u(s.pond_w - 1u, s.pond_h - 1u));
    let f = g - vec2f(i);
    return (pond_px(i.x, i.y) * (1.0 - f.x) + pond_px(j.x, i.y) * f.x) * (1.0 - f.y) + (pond_px(i.x, j.y) * (1.0 - f.x) + pond_px(j.x, j.y) * f.x) * f.y;
}
fn share(id: u32, g: vec2f) -> vec3f {
    let inv = 1.0 / tris[id].area;
    let a = v3(tris[id].scr[0]);
    let b = v3(tris[id].scr[1]);
    let c = v3(tris[id].scr[2]);
    var w = vec3f((c.x - b.x) * (g.y - b.y) - (c.y - b.y) * (g.x - b.x), (a.x - c.x) * (g.y - c.y) - (a.y - c.y) * (g.x - c.x), (b.x - a.x) * (g.y - a.y) - (b.y - a.y) * (g.x - a.x)) * inv;
    w /= vec3f(a.z, b.z, c.z);
    return w / (w.x + w.y + w.z);
}
fn mixed(v: array<P3, 3>, k: vec3f) -> vec3f { return v3(v[0]) * k.x + v3(v[1]) * k.y + v3(v[2]) * k.z; }
fn mixed_uv(id: u32, k: vec3f) -> vec2f { return v2(tris[id].uv[0]) * k.x + v2(tris[id].uv[1]) * k.y + v2(tris[id].uv[2]) * k.z; }

fn seam(id: u32, k: vec3f, bevel: bool) -> f32 {
    if (bevel) {
        let a = v3(tris[id].n[0]);
        let b = v3(tris[id].n[1]);
        let c = v3(tris[id].n[2]);
        return select(0.0, 0.7, min(dot(a, b), min(dot(b, c), dot(c, a))) < 0.995);
    }
    let uv = mixed_uv(id, k);
    var near = min(uv, 1.0 - uv);
    if (min(near.x, near.y) >= 0.06) { return 0.0; }
    var size = vec2f(0.0);
    for (var i = 0u; i < 3u; i++) {
        let j = (i + 1u) % 3u;
        let d = abs(v2(tris[id].uv[j]) - v2(tris[id].uv[i]));
        let far = length(v3(tris[id].p[j]) - v3(tris[id].p[i]));
        if (d.x > 0.5 && d.y < 0.5) { size.x = far; }
        if (d.y > 0.5 && d.x < 0.5) { size.y = far; }
    }
    near *= size;
    return 1.0 - ease(0.0, 0.06, min(near.x, near.y) / max(min(size.x, size.y), 1e-6));
}

struct Shaded { col: vec3f, gloss: vec3f, facing: f32 }

fn past(x: vec2f, every: vec2f, open: vec2f) -> vec2f {
    let n = floor(x / every);
    return n * open + min(x - n * every, open);
}

fn paned(p: vec3f, away: f32, slant: f32) -> f32 {
    let d = p - s.panes[3].xyz;
    let t = dot(d, s.panes[2].xyz);
    if (t <= 0.0) { return 0.0; }
    let full = s.panes[4].xy;
    let every = vec2f(s.panes[0].w, s.panes[1].w);
    let wide = max(max(t * s.panes[5].xy, s.panes[2].w * away / max(slant, 0.2) * s.panes[5].zw), vec2f(1e-5));
    let x = vec2f(dot(d, s.panes[0].xyz), dot(d, s.panes[1].xyz)) + full * 0.5;
    let c = (past(clamp(x + wide * 0.5, vec2f(0.0), full), every, s.panes[4].zw) - past(clamp(x - wide * 0.5, vec2f(0.0), full), every, s.panes[4].zw)) / wide;
    return c.x * c.y;
}

fn aired(bits: u32, wp: vec3f, lit: vec3f, shiny: vec3f, facing: f32) -> Shaded {
    let air = 0u;
    let eye = s.eye;
    let look = s.look;
    let sky = s.airs[air].sky;
    var col = lit;
    var gloss = shiny;
    if (has(bits, GROUND) && has(bits, ENDLESS) && (!has(s.flags, HAZE) || !has(s.airs[air].has, ZENITH)) && has(s.airs[air].has, BACK)) {
        let span = max(length(eye - look), 0.5);
        let c = ease(0.7, 2.6, length(wp.xz - look.xz) / span);
        let to = back_dir(wp - eye);
        if (to.w > 0.0) { col += (to.xyz - col) * c; }
        gloss *= 1.0 - c;
    }
    if (has(s.flags, HAZE)) {
        let d = wp - eye;
        let c = 1.0 - exp(-dot(d, d) / (s.haze * s.haze));
        let fog = back_dir(d);
        var tone = sky;
        if (fog.w > 0.0) { tone = fog.xyz; }
        col += (tone - col) * c;
        gloss *= 1.0 - c;
    }
    return Shaded(col, gloss, facing);
}

fn shade(id: u32, k: vec3f) -> Shaded {
    let who = tris[id].who;
    let bits = things[who].flags;
    let which = tris[id].mat_id;
    let m = mat_of(which & 0xFFFFFFu);
    let air = 0u;
    let eye = s.eye;
    let look = s.look;
    let uv = mixed_uv(id, k);
    let p0 = v3(tris[id].p[0]);
    let e1 = v3(tris[id].p[1]) - p0;
    let e2 = v3(tris[id].p[2]) - p0;
    let wp = mixed(tris[id].p, k);
    var n = unit(mixed(tris[id].n, k));
    let view = unit(eye - wp);
    var geo = cross(e1, e2);
    if (dot(geo, n) < 0.0) { geo = -geo; }
    if (dot(geo, view) < 0.0 && !has(bits, LEAFY)) { n = -n; }
    var base = m.color;
    if (has(bits, TINT) && (which >> 24u) != things[who].keep) { base = v3(things[who].tint); }
    if (has(m.flags, SCREEN)) {
        base = tex_sharp(m, id, uv, e1, e2, n, view, 2.0 * max(dot(wp - eye, s.fwd), 0.05) / (s.f * f32(s.h)));
    } else if (has(m.flags, TEX)) {
        let a = v2(tris[id].uv[1]) - v2(tris[id].uv[0]);
        let b = v2(tris[id].uv[2]) - v2(tris[id].uv[0]);
        let area = cross(e1, e2);
        let many = abs(a.x * b.y - a.y * b.x) * f32(m.w * m.h) / max(sqrt(dot(area, area)), 1e-12);
        let away = max(dot(wp - eye, s.fwd), 0.05);
        base = tex_seen(m, uv, 0.75 * sqrt(many) * 2.0 * away / (s.f * f32(s.h)) / sqrt(max(abs(dot(n, view)), 0.12)));
    }
    let smooth_n = n;
    var across = vec3f(0.0);
    if (has(bits, SKIN)) {
        let q = mixed(tris[id].rest, k);
        let r0 = v3(tris[id].rest[0]);
        let r1 = v3(tris[id].rest[1]) - r0;
        let r2 = v3(tris[id].rest[2]) - r0;
        let away = max(dot(wp - eye, s.fwd), 0.05);
        let rl = max(sqrt(dot(r1, r1)), 1e-9);
        let wl = max(sqrt(dot(e1, e1)), 1e-9);
        let grain = things[who].grain;
        let blur = 2.0 * away / (s.f * f32(s.h)) * (rl / wl) / max(dot(n, view), 0.25);
        let rn = unit(cross(r1, r2));
        let tint = tinted(who, q, rn, blur);
        let up_here = high(who, q, rn, blur);
        base = clamp(base * vec3f(power(tint.x, 1.7), power(tint.y, 1.7), power(tint.z, 1.7)), vec3f(0.0), vec3f(1.0));
        let o1 = r1 * (1.0 / rl);
        let t1 = e1 * (1.0 / wl);
        let o2 = cross(rn, o1);
        let t2 = cross(unit(cross(e1, e2)), t1);
        let step = max(blur, 0.002 * grain);
        let s1 = clamp((high(who, q + o1 * step, rn, blur) - up_here) * grain / step, -1.0, 1.0);
        let s2 = clamp((high(who, q + o2 * step, rn, blur) - up_here) * grain / step, -1.0, 1.0);
        if (has(bits, SNOW)) {
            let top = max(things[who].top, 1e-6);
            let y = q.y / top + cloud(q * 5.0 / top, 4, 0.0) * 0.22;
            let c = ease(things[who].snow - 0.03, things[who].snow + 0.05, y) * ease(0.25, 0.5, n.y);
            base += (vec3f(0.9, 0.93, 0.97) - base) * c;
        }
        n = unit(n - (t1 * s1 + t2 * s2));
        if (has(bits, WOOD)) {
            let i = select(2u, things[who].along, things[who].skin == 0u);
            across = cross(n, t1 * o1[i] + t2 * o2[i]);
        }
    }
    let mist = has(bits, EMIT) && uv.x > 0.5;
    let pooled = has(bits, POOL) && smooth_n.y > 0.7;
    let amp = things[who].amp;
    var wet = 0.0;
    var still = 0.0;
    if (pooled && things[who].wet > 0.0) {
        wet = things[who].wet;
        still = ease(-0.04, 0.2, cloud(vec3f(wp.x * 0.42, 3.0, wp.z * 0.42), 3, 0.0) + (wet - 0.6) * 0.5) * ease(0.0, 0.3, wet);
        base *= 1.0 - wet * (0.38 + 0.22 * still);
        n = unit(n * (1.0 - still) + smooth_n * still);
    }
    var foam = -1.0;
    if (has(bits, SEA)) {
        let q = select(wp, mixed(tris[id].rest, k), amp > 0.0);
        let away = max(dot(wp - eye, s.fwd), 0.05);
        let blur = 2.0 * away / (s.f * f32(s.h)) / max(dot(n, view), 0.12);
        let c = sea_look(who, q.x, q.z, s.t, base, blur);
        let g = ripple(q.x, q.z, s.t, blur);
        base = c.xyz;
        foam = c.w;
        n = unit(n - vec3f(g.x, 0.0, g.y) * (1.0 - 0.5 * foam));
    }
    let facing = max(dot(n, view), 0.0);
    if (has(m.flags, GLOW)) {
        var col = base * select(1.15, 1.0, has(m.flags, SCREEN));
        if (has(bits, FLAME)) {
            let y = 1.0 - uv.y;
            let core = facing * facing * ease(0.95, 0.15, y);
            let blue = ease(0.2, 0.0, y);
            col = (col + (vec3f(1.5, 1.1, 0.55) - col) * core) * (1.0 - blue * 0.6) + vec3f(0.02, 0.06, 0.25) * blue;
        }
        var glare = vec3f(0.0);
        if (has(m.flags, SCREEN) && m.metal > 0.0) { glare = studio(n * (2.0 * dot(n, view)) - view, 0.97) * (m.metal * (0.3 + 0.7 * (0.05 + 0.95 * pow(1.0 - facing, 4.0)))); }
        return aired(bits, wp, col, glare, facing);
    }
    var shine = (1.0 - m.rough) * 0.9;
    if (has(bits, SHINE)) { shine = things[who].shine; }
    let metal = m.metal;
    shine = max(shine, wet * 0.54);
    var seen = vec4f(0.0);
    if (pooled) {
        let d = wp - eye;
        let c = max(dot(d, s.fwd), 0.05);
        var c2 = 0.0;
        if (foam >= 0.0) { c2 = select(0.3, 0.09, amp > 0.0); }
        let u = (dot(d, s.right) * s.f / s.aspect / c + 1.0) * 0.5 + dot(n, s.right) * c2;
        let v = (1.0 - dot(d, s.up) * s.f / c) * 0.5 + dot(n, unit(vec3f(s.fwd.x, 0.0, s.fwd.z))) * c2;
        seen = pond_seen(vec2f(u, 1.0 - v));
    }
    var around_here = vec4f(0.0, 0.0, 0.0, 1.0);
    if (!mist) { around_here = around(wp, smooth_n); }
    let open = around_here.w;
    var lit = 1.0;
    if (has(s.flags, SHADE) && !mist) {
        lit = sunny(wp, select(smooth_n, -smooth_n, has(bits, THIN) && dot(smooth_n, s.airs[air].sun) < 0.0));
        lit += (1.0 - lit) * s.faint;
    }
    let near_tone = around_here.xyz;
    let sun = s.airs[air].sun;
    let sl = s.airs[air].sunlight;
    let sky = s.airs[air].sky;
    var under = s.airs[air].ground;
    let hemi = select(n.y * 0.5 + 0.5, 0.8, mist);
    if (has(s.flags, FLOOR) && !has(bits, GROUND) && wp.y > s.ground_y - 0.01) {
        let off = abs((wp.xz - s.floor_mid) / max(s.floor_half, vec2f(1e-3)));
        let c = 0.6 * exp(-(wp.y - s.ground_y) / (s.bands * 0.5)) * ease(1.2, 1.0, max(off.x, off.y));
        under += (s.soil * 1.25 - under) * c;
    }
    let sunned = max(dot(n, sun), 0.0);
    var beam = lit;
    if (has(s.flags, WINDOW) && !mist) { beam *= paned(wp, max(dot(wp - eye, s.fwd), 0.05), abs(dot(smooth_n, view))); }
    let raw = select(sunned, 0.42 + 0.2 * sunned, mist) * beam;
    let to_fill = select(max(dot(n, s.fill), 0.0), abs(dot(n, s.fill)), has(bits, LEAFY));
    var amb = (under + (sky - under) * hemi) * (open + (1.0 - open) * near_tone * 0.45) + sky * (0.72 * to_fill * (1.0 - 0.75 * raw) * open * (1.0 - 0.5 * s.dim));
    var diff = raw * (0.55 + 0.45 * open);
    let gleam = 8.0 + 120.0 * shine;
    var spec = 0.0;
    if (beam * shine > 0.0) {
        let mid = unit(sun + view);
        if (has(bits, WOOD)) {
            spec = power(max(dot(n, unit(mid - across * (dot(mid, across) * 0.8))), 0.0), gleam) * shine * 0.6 * beam * (1.0 - 0.3 * dot(across, across));
        } else { spec = power(max(dot(n, mid), 0.0), gleam) * shine * 0.6 * beam; }
    }
    let away = 1.0 - facing;
    let rim = away * away * away * 0.12;
    var pool = 1.0;
    let edge5 = sq(sq(away)) * away;
    if (has(s.flags, SPOT)) {
        let d = length(wp.xz - look.xz);
        let c = clamp((d - s.spot) / (0.8 * s.spot), 0.0, 1.0);
        pool = 1.0 - c * c * (3.0 - 2.0 * c) * s.dim;
    }
    diff *= pool;
    amb *= (0.1 + 0.9 * pool) * (1.0 - 0.65 * s.dim * (1.0 - lit) * ease(0.0, 0.4, abs(dot(n, sun))));
    var col = vec3f(0.0);
    let bounce = n * (2.0 * dot(n, view)) - view;
    if (metal > 0.0 || shine > 0.55) {
        var env = studio(bounce, shine);
        if (bounce.y < 0.15 && has(s.flags, FLOOR)) {
            let c = ease(0.06 + 0.2 * (1.0 - shine), -0.05 - 0.2 * (1.0 - shine), bounce.y);
            let far = min(max(wp.y - s.ground_y, 0.0) / max(-bounce.y, 0.02) / s.bands, 6.0);
            env += (s.soil - env) * (c * exp(-far * 0.35) * pool);
        }
        if (has(s.flags, NOOK) && (metal > 0.0 || shine > 0.75)) {
            let v = mirror(wp + smooth_n * (s.cell * 1.5), bounce);
            env = env * (1.0 - v.w) + v.xyz * (0.42 + 0.4 * max(sun.y, 0.0)) * (sky * 0.5 + sl * 0.5);
        }
        if (pooled) { env += (seen.xyz - env) * seen.w; }
        env *= 0.35 + 0.65 * open;
        var coat = 0.0;
        if (metal <= 0.0) { coat = (0.04 + 0.96 * edge5) * (shine - 0.55) * 2.0; }
        let plain = base * (amb * 0.42 + diff * 0.95 * sl);
        let tone = base + (1.0 - base) * (edge5 * 0.7);
        let shiny = tone * (env * 1.1 * (0.35 + 0.65 * pool) + diff * 0.1);
        var own = vec3f(1.0);
        if (has(bits, LIQUID)) { own += ((0.1 + 0.9 * base / max(max(base.x, max(base.y, base.z)), 1e-4)) * 0.7 - 1.0) * ease(0.9, 0.99, smooth_n.y); }
        col = plain + (shiny - plain) * metal + (env * coat + rim * amb) * own;
    } else {
        col = base * (amb * 0.42 + diff * 0.95 * sl) + rim * amb;
    }
    if (has(bits, THIN)) {
        let leaf = base + vec3f(max(base.y - max(base.x, base.z), 0.0) * 0.3, 0.0, 0.0);
        col += leaf * (0.42 + 0.4 * leaf / max(max(base.x, max(base.y, base.z)), 1e-4)) * (max(-dot(n, sun), 0.0) * beam * (0.55 + 0.45 * open) * pool) * sl;
    }
    var gloss = spec * sl * (1.0 + (base - 1.0) * metal);
    if (foam >= 0.0) {
        let up = vec3f(bounce.x, max(abs(bounce.y), 0.02), bounce.z);
        var env = sky;
        if (has(s.airs[air].has, ZENITH)) {
            let b = back_dir(up);
            if (b.w > 0.0) { env = b.xyz; }
        } else if (has(s.airs[air].has, BACK)) {
            env = sky * 0.6 + s.airs[air].back * 0.4;
        }
        env += (seen.xyz - env) * seen.w;
        var least = 0.03;
        if (pooled) { least = select(0.34, 0.2, amp > 0.0); }
        col += (min(env, vec3f(1.2)) - col) * ((least + (0.78 - least) * select(sq(sq(away)), away * away * away, least > 0.3)) * (1.0 - foam));
        gloss *= 1.0 - foam;
    }
    if (pooled && foam < 0.0 && metal <= 0.0) {
        let low = away * away * away;
        let tone = seen.xyz * (1.0 - wet * 0.5) + dot(seen.xyz, vec3f(0.2126, 0.7152, 0.0722)) * wet * 0.5;
        col += (tone - col) * (max(max(max(shine - 0.55, 0.0) * 1.6 * (0.3 + 0.7 * low), wet * (0.1 + 0.4 * low)), still * (0.36 + 0.45 * low)) * seen.w);
    }
    for (var i = 0u; i < s.lamps; i++) {
        let cone = inside(i, wp);
        if (cone <= 0.0) { continue; }
        let to = v3(lamps[i].p) - wp;
        let d = sqrt(dot(to, to));
        let q = d / lamps[i].reach;
        if (q >= 1.0) { continue; }
        let dir = to * (1.0 / max(d, 1e-4));
        let c = v3(lamps[i].c);
        let aimed = has(lamps[i].flags, AIMED);
        var fall = sq(1.0 - q * q) * cone;
        if (aimed) { fall *= 1.0 / (1.0 + 6.0 * q * q); } else { fall *= 1.35 / (0.8 + 5.0 * q * q); }
        if (has(lamps[i].flags, SHADED)) { fall *= cone_light(i, wp, smooth_n); } else { fall *= veiled(i, wp, smooth_n); }
        let face = max((dot(n, dir) + 0.15) / 1.15, 0.0);
        let h = max(dot(n, unit(dir + view)), 0.0);
        let gl = power(h, gleam) * shine * 0.8;
        var soft = 0.0;
        if (metal > 0.0) { soft = power(h, 9.0) * 1.5; }
        col += base * c * (fall * (face * (0.7 + 0.3 * open) + 0.16 * open) * (1.0 - 0.6 * metal) * select(1.0, 0.7, aimed));
        gloss += c * (fall * gl) * (1.0 + (base - 1.0) * metal) + metal * base * c * (fall * soft);
    }
    if (has(m.flags, BLEND) && shine > 0.6) {
        let env = studio(bounce, 0.97);
        gloss += (max(env - 0.95, vec3f(0.0)) * 1.6 + env * 0.09) * (0.35 + 0.65 * (0.05 + 0.95 * sq(sq(away))));
    }
    if (!has(bits, EMIT)) { col = rich(col); }
    return aired(bits, wp, col, gloss, facing);
}

fn alpha_at(id: u32, k: vec3f) -> f32 {
    let m = mat_of(tris[id].mat_id & 0xFFFFFFu);
    var a = m.alpha;
    if (has(m.flags, HOLES)) { a *= hole(m, mixed_uv(id, k)); }
    if (has(m.flags, CUT)) { return select(1.0, -1.0, a < m.cut); }
    return a;
}

struct Corner { @builtin(position) at: vec4f, @location(0) @interpolate(flat, first) id: u32 }

@vertex fn corner(@builtin(vertex_index) v: u32) -> Corner {
    let id = v / 3u;
    let p = v3(tris[id].scr[v % 3u]);
    let pull = select(1.0, 1.0 / 1.0003, has(things[tris[id].who].flags, GROUND));
    return Corner(vec4f(p.x / f32(s.bw) * 2.0 - 1.0, 1.0 - (p.y - f32(s.top * s.ss)) / f32(s.span * s.ss) * 2.0, 0.05 * pull / p.z, 1.0), id);
}

@fragment fn solid(c: Corner) -> @location(0) u32 { return c.id; }

@fragment fn holed(c: Corner) -> @location(0) u32 {
    let g = c.at.xy + vec2f(0.0, f32(s.first * s.ss));
    if (alpha_at(c.id, share(c.id, g)) < 0.0) { discard; }
    return c.id;
}

@group(1) @binding(0) var<storage, read_write> lists: array<atomic<u32>>;
@group(1) @binding(1) var<storage, read_write> made: array<u32>;
@group(2) @binding(0) var vis: texture_2d<u32>;
@group(2) @binding(1) var deep: texture_depth_2d;
@group(2) @binding(2) var px: texture_2d<f32>;
@group(2) @binding(3) var glow: texture_2d<f32>;
@group(2) @binding(4) var solids: texture_2d<f32>;
@group(3) @binding(0) var px_to: texture_storage_2d<rgba16float, write>;
@group(3) @binding(1) var glow_to: texture_storage_2d<rgba16float, write>;
@group(3) @binding(2) var back_to: texture_storage_2d<rgba32float, write>;

@fragment fn layer(c: Corner) {
    let id = c.id;
    let at = vec2u(c.at.xy);
    if (c.at.z <= textureLoad(deep, at, 0)) { discard; }
    let g = c.at.xy + vec2f(0.0, f32(s.first * s.ss));
    let k = share(id, g);
    if (alpha_at(id, k) < 0.0) { discard; }
    let who = tris[id].who;
    if (!has(mat_flags(id), BLEND) && things[who].fade < 1.0 && !has(things[who].flags, EMIT) && dot(mixed(tris[id].n, k), s.eye - mixed(tris[id].p, k)) < 0.0) { discard; }
    let n = atomicAdd(&lists[0], 1u);
    if (n < s.room) {
        let had = atomicExchange(&lists[1u + at.y * s.bw + at.x], n + 1u);
        atomicStore(&lists[s.nodes_at + n * 2u], id);
        atomicStore(&lists[s.nodes_at + n * 2u + 1u], had);
    }
}

fn spot(a: u32) -> vec2u { return vec2u(a % s.ss, a / s.ss); }
fn rows() -> u32 { return s.rows; }

var<private> ids: array<u32, 16>;

fn look_up(at: vec2u) {
    for (var a = 0u; a < s.ss * s.ss; a++) { ids[a] = textureLoad(vis, at * s.ss + spot(a), 0).x; }
}

fn taken(a: u32) -> u32 {
    var them = 0u;
    for (var b = a; b < s.ss * s.ss; b++) { if (ids[b] == ids[a]) { them |= 1u << b; } }
    return them;
}

fn coat(a: u32, at: vec2u) {
    let many = s.ss * s.ss;
    let id = ids[a];
    let them = taken(a);
    let corner_at = vec2f(at * s.ss) + vec2f(0.5, 0.5 + f32(s.first * s.ss));
    var sum = vec2f(0.0);
    var n = 0.0;
    for (var b = a; b < many; b++) {
        if (((them >> b) & 1u) != 0u) {
            sum += corner_at + vec2f(spot(b));
            n += 1.0;
        }
    }
    let v = shade(id, share(id, sum / n));
    let c = vec4f(v.col + v.gloss, 1.0);
    for (var b = a; b < many; b++) {
        if (((them >> b) & 1u) != 0u) { textureStore(px_to, at * s.ss + spot(b), c); }
    }
}

@compute @workgroup_size(8, 4) fn paint(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.w || at.y >= rows()) { return; }
    var done = 0u;
    var first = NONE;
    look_up(at);
    for (var a = 0u; a < s.ss * s.ss; a++) {
        if (((done >> a) & 1u) != 0u) { continue; }
        if (ids[a] == NONE) {
            textureStore(px_to, at * s.ss + spot(a), vec4f(0.0));
            continue;
        }
        done |= taken(a);
        if (first == NONE) {
            first = a;
            continue;
        }
        let k = atomicAdd(&lists[1], 1u);
        if (k % 32u == 0u) { atomicAdd(&lists[0], 1u); }
        atomicStore(&lists[2u + k], at.x | (at.y << 14u) | (a << 28u));
    }
    if (first != NONE) { coat(first, at); }
}

@compute @workgroup_size(32) fn rest(@builtin(global_invocation_id) here: vec3u) {
    if (here.x >= atomicLoad(&lists[1])) { return; }
    let one = atomicLoad(&lists[2u + here.x]);
    let at = vec2u(one & 16383u, (one >> 14u) & 16383u);
    look_up(at);
    coat(one >> 28u, at);
}

fn behind(x: u32, y: u32) -> vec3f {
    let v = textureLoad(solids, vec2u(x, y), 0);
    if (v.w == 0.0) {
        let b = back_at(vec2f(f32(x) + 0.5, f32(y + s.first * s.ss) + 0.5));
        if (b.w > 0.0) { return b.xyz; }
    }
    return v.xyz;
}

struct Pile { px: vec4f, seen: vec4f, glow: vec4f }

fn veil(facing: f32, deep: f32) -> f32 {
    let rim = 1.0 + deep;
    let off = max(1.0 - facing * facing, 0.0) * rim * rim;
    if (off >= 1.0) {
        let k = (sqrt(off) - 1.0) / deep;
        return exp(-3.5 * k) * ease(1.0, 0.6, k);
    }
    return power((sqrt(rim * rim - off) - sqrt(1.0 - off)) / sqrt(rim * rim - 1.0), 1.6);
}

fn pile_on(had: Pile, id: u32, at: vec2u) -> Pile {
    var to = had;
    let g = vec2f(at) + vec2f(0.5, 0.5 + f32(s.first * s.ss));
    let who = tris[id].who;
    let bits = things[who].flags;
    let m = mat_of(tris[id].mat_id & 0xFFFFFFu);
    let k = share(id, g);
    var alpha = alpha_at(id, k);
    let fade = things[who].fade;
    if (has(bits, NIGHT) || things[who].air > 0.0) {
        let n = unit(mixed(tris[id].n, k));
        let day = dot(n, s.airs[0].sun);
        if (has(bits, NIGHT)) { alpha *= ease(0.1, -0.15, day); }
        if (things[who].air > 0.0) {
            let lit = has(m.flags, GLOW);
            let own = select(m.color, v3(things[who].tint), has(bits, TINT));
            let col = own * select(s.airs[0].sunlight, vec3f(1.15), lit);
            let a = alpha * fade * veil(max(dot(n, unit(s.eye - mixed(tris[id].p, k))), 0.0), things[who].air) * select(ease(-0.35, 0.45, day), 1.0, lit);
            var d = to.px;
            if (d.w == 0.0) {
                let b = back_at(g);
                if (b.w > 0.0) { d = vec4f(b.xyz, 1.0); }
            }
            let oa = a + d.w * (1.0 - a);
            to.px = vec4f((col * a + d.xyz * d.w * (1.0 - a)) / max(oa, 1e-6), oa);
            return to;
        }
    }
    let whole = !has(m.flags, BLEND);
    let v = shade(id, k);
    var col = v.col;
    let gloss = v.gloss * fade;
    var d = to.px;
    if (d.w == 0.0) {
        let b = back_at(g);
        if (b.w > 0.0) { d = vec4f(b.xyz, 1.0); } else if (has(m.flags, GLOW)) { d = vec4f(0.0); }
    }
    if (has(m.flags, GLOW)) {
        let full = alpha * fade;
        let cover = select(1.0 - sq(1.0 - ease(0.95, 0.99, full)), 0.0, has(bits, EMIT | FLAME));
        var a = full * power(v.facing, 0.8);
        a += (full - a) * cover;
        let under = d.w * (1.0 - cover);
        let na = min(under + a, 1.0);
        to.px = vec4f((d.xyz * under + col * a) / max(na, 1e-6), na);
        to.glow += vec4f(col * a * things[who].loud, cover);
        return to;
    }
    let puff = has(bits, EMIT | SOFT) && all(gloss < vec3f(0.05));
    let edge = power(1.0 - v.facing, 1.6);
    var a = alpha;
    if (puff && has(bits, EMIT) && tris[id].uv[0][0] > 0.5) {
        let q = mixed(tris[id].rest, k);
        a = alpha * power(v.facing, 2.6) * clamp(0.75 + 0.9 * noise(q) + 0.35 * noise(q * 2.3), 0.0, 1.4);
    } else if (puff) {
        a = alpha * power(v.facing, 1.8);
    } else if (!whole && !has(bits, MIRROR) && !has(m.flags, HOLES)) {
        a = alpha + (1.0 - alpha) * edge * 0.85;
        col *= 1.0 - 0.7 * edge;
    }
    a *= fade;
    if (alpha < 0.45 && !puff && !whole && m.alpha < 0.8 && !has(bits, EMIT) && has(bits, SHINE) && things[who].shine >= 0.9 && all(m.color > vec3f(0.6))) { a *= 0.3; }
    let lens = !puff && !whole && alpha < 0.8 && m.alpha < 0.8 && !has(bits, EMIT) && has(bits, SHINE) && things[who].shine > 0.6;
    if (lens && has(bits, BLOCK | BEVEL)) {
        let line = seam(id, k, has(bits, BEVEL));
        let body = select(alpha, alpha * 0.35, alpha < 0.45);
        var w = body + (1.0 - body) * edge * 0.7;
        w += (1.0 - w) * line * 0.6;
        let full = w + (1.0 - w) * 0.1;
        col = (v.col * (1.0 + 0.6 * line) + 0.12 * line) * w / full;
        a = full * fade;
    }
    if (has(s.flags, LENSES) && d.w >= 0.999) {
        if (to.seen.w < 0.0) { to.seen = vec4f(behind(at.x, at.y), 1.0); }
        if (lens) {
            let n = unit(mixed(tris[id].n, k));
            let gx = clamp(f32(at.x) - dot(n, s.right) * f32(s.bw) * 0.035, 0.0, f32(s.bw) - 1.001);
            let g0 = u32(gx);
            let l = behind(g0, at.y);
            let r = behind(g0 + 1u, at.y);
            let bent = l + (r - l) * (gx - f32(g0));
            d = vec4f(max(d.xyz + (bent - to.seen.xyz) * to.seen.w, vec3f(0.0)), d.w);
            to.seen = vec4f(bent, to.seen.w);
        }
        to.seen.w *= 1.0 - a;
    }
    let oa = a + d.w * (1.0 - a);
    let na = oa + (1.0 - oa) * clamp(max(gloss.x, max(gloss.y, gloss.z)), 0.0, 1.0);
    to.px = vec4f((col * a + d.xyz * d.w * (1.0 - a) + gloss) / max(na, 1e-6), na);
    return to;
}

@compute @workgroup_size(8, 4) fn stack(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.bw || at.y >= rows() * s.ss) { return; }
    var pile = Pile(textureLoad(px, at, 0), vec4f(0.0, 0.0, 0.0, -1.0), vec4f(0.0));
    let head = atomicLoad(&lists[1u + at.y * s.bw + at.x]);
    var after = 0u;
    loop {
        var best = NONE;
        var i = head;
        loop {
            if (i == 0u) { break; }
            let o = s.nodes_at + (i - 1u) * 2u;
            let id = atomicLoad(&lists[o]);
            if (id >= after && id < best) { best = id; }
            i = atomicLoad(&lists[o + 1u]);
        }
        if (best == NONE) { break; }
        pile = pile_on(pile, best, at);
        after = best + 1u;
    }
    textureStore(px_to, at, pile.px);
    textureStore(glow_to, at, pile.glow);
}

@compute @workgroup_size(8, 4) fn finish(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.w || at.y >= rows()) { return; }
    let many = s.ss * s.ss;
    let first = at * s.ss;
    let corner_at = vec2f(first) + vec2f(0.0, f32(s.first * s.ss));
    let n = f32(many);
    var acc = vec4f(0.0);
    var bare = s.stars <= 0.0;
    for (var k = 0u; k < many && bare; k++) { bare = textureLoad(px, first + spot(k), 0).w == 0.0; }
    if (bare) {
        let b = back_at(corner_at + f32(s.ss) / 2.0);
        if (b.w > 0.0) { acc = vec4f(b.xyz, 1.0) * n; }
    } else {
        for (var k = 0u; k < many; k++) {
            let o = spot(k);
            var p = textureLoad(px, first + o, 0);
            if (p.w == 0.0) {
                let b = back_at(corner_at + vec2f(o) + 0.5);
                p = vec4f(0.0);
                if (b.w > 0.0) { p = vec4f(b.xyz, 1.0); }
            }
            acc += vec4f(p.xyz * p.w, p.w);
        }
    }
    let row = at.y + s.first;
    if (has(s.flags, DEEP)) {
        var close = 0.0;
        for (var k = 0u; k < many; k++) { close = max(close, textureLoad(deep, first + spot(k), 0)); }
        made[s.deep_at + row * s.w + at.x] = bitcast<u32>(close * 20.0);
    }
    if (has(s.flags, BEAMS)) {
        let nx = (f32(at.x) + 0.5) / f32(s.w) * 2.0 - 1.0;
        let ny = 1.0 - (f32(row) + 0.5) / f32(s.h) * 2.0;
        let d = s.fwd + s.right * (nx * s.aspect / s.f) + s.up * (ny / s.f);
        var light = vec3f(0.0);
        let ends = min(0.05 / max(vec2f(textureLoad(deep, first, 0), textureLoad(deep, first + (s.ss - 1u), 0)), vec2f(1e-9)), vec2f(1e4));
        for (var i = 0u; i < s.lamps; i++) {
            var k = beam(i, s.eye, d, ends.x);
            if (abs(ends.x - ends.y) >= ends.x * 0.05) { k = (k + beam(i, s.eye, d, ends.y)) * 0.5; }
            light += v3(lamps[i].c) * k;
        }
        let top = max(max(light.x, light.y), light.z);
        if (top > 0.0) {
            let a = acc.w / n;
            acc = vec4f(acc.xyz + light * n, (a + (1.0 - a) * min(top, 1.0)) * n);
        }
    }
    let a = acc.w / n;
    var o = 0u;
    if (a > 0.0) {
        let i = vec3u(sqrt(clamp(acc.xyz / n / a * 0.25, vec3f(0.0), vec3f(1.0))) * 16384.0 + 0.5);
        o = byte_at(i.x) | (byte_at(i.y) << 8u) | (byte_at(i.z) << 16u) | (u32(a * 255.0 + 0.5) << 24u);
    }
    made[row * s.w + at.x] = o;
}

@compute @workgroup_size(4, 4) fn shine_out(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.halo || at.y * 8u >= rows()) { return; }
    let many = s.ss * s.ss;
    let each = 1.0 / f32(many) / 64.0;
    var sum = vec3f(0.0);
    let end = vec2u(s.w, rows());
    for (var y = 0u; y < 8u; y++) {
        var words = vec2u(0u);
        for (var x = 0u; x < 8u; x++) {
            let p = at * 8u + vec2u(x, y);
            if (any(p >= end)) { continue; }
            var own = 0.0;
            var shut = 0.0;
            for (var k = 0u; k < many; k++) {
                let o = p * s.ss + spot(k);
                if (has(s.flags, CLEAR)) {
                    let g = textureLoad(glow, o, 0);
                    sum += g.xyz * each;
                    shut += g.w / f32(many);
                }
                let id = textureLoad(vis, o, 0).x;
                if (id == NONE) { continue; }
                let bits = mat_flags(id);
                if (!has(bits, GLOW)) {
                    own += 0.36 / f32(many);
                    continue;
                }
                own += 1.0 / f32(many);
                sum += textureLoad(px, p * s.ss, 0).xyz * (things[tris[id].who].loud * select(select(1.0, 0.3, has(bits, TEX)), 0.2, has(bits, SCREEN)) * each);
            }
            words[x / 4u] |= u32(max(own, min(shut, 1.0)) * 255.0) << ((x & 3u) * 8u);
        }
        if (at.y * 8u + y < end.y) {
            let o = s.kept_at + ((at.y * 8u + y + s.first) * s.halo + at.x) * 2u;
            made[o] = words.x;
            made[o + 1u] = words.y;
        }
    }
    let o = s.halo_at + ((at.y + s.first / 8u) * s.halo + at.x) * 3u;
    made[o] = bitcast<u32>(sum.x);
    made[o + 1u] = bitcast<u32>(sum.y);
    made[o + 2u] = bitcast<u32>(sum.z);
}

@compute @workgroup_size(8, 4) fn backdrop(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.w || at.y >= rows()) { return; }
    let many = s.ss * s.ss;
    let first = at * s.ss;
    let corner_at = vec2f(first) + vec2f(0.5, 0.5 + f32(s.first * s.ss));
    var sum = vec3f(0.0);
    var n = 0.0;
    var far = 0.0;
    for (var k = 0u; k < many; k++) {
        let o = spot(k);
        var p = textureLoad(px, first + o, 0);
        if (p.w == 0.0) {
            let b = back_at(corner_at + vec2f(o));
            p = vec4f(0.0);
            if (b.w > 0.0) { p = vec4f(b.xyz, 1.0); }
        }
        sum += p.xyz * p.w;
        n += p.w;
        far = max(far, textureLoad(deep, first + o, 0) / 0.05);
    }
    textureStore(back_to, vec2u(at.x, at.y + s.first), vec4f(sum / max(n, 1e-6), far));
}

struct Hit { t: f32, side: u32, u: f32, v: f32 }
struct Gone { o: vec3f, hit: bool, d: vec3f, left: vec3f, at: vec3f, n: vec3f }
struct Inside { who: u32, bend: f32, tint: vec3f, thick: f32 }

const NOWHERE = 2e30;
const OPEN = -1e9;

fn enter(k: u32, o: vec3f, inv: vec3f) -> f32 {
    let x = (quad(s.boxes_at + k * 2u).xyz - o) * inv;
    let y = (quad(s.boxes_at + k * 2u + 1u).xyz - o) * inv;
    let lo = min(x, y);
    let hi = max(x, y);
    let a = max(max(lo.x, lo.y), max(lo.z, 0.0));
    let b = min(hi.x, min(hi.y, hi.z));
    return select(NOWHERE, a, a <= b);
}
fn not_flat(v: f32) -> f32 {
    if (abs(v) < 1e-12) { return 1e12; }
    return 1.0 / v;
}
fn meet(o: vec3f, d: vec3f) -> Hit {
    let inv = vec3f(not_flat(d.x), not_flat(d.y), not_flat(d.z));
    var best = Hit(NOWHERE, NONE, 0.0, 0.0);
    var stack: array<u32, 48>;
    stack[0] = 0u;
    var top = 1u;
    while (top > 0u) {
        top -= 1u;
        let k = stack[top];
        let start = bitcast<u32>(quad(s.boxes_at + k * 2u).w);
        let many = bitcast<u32>(quad(s.boxes_at + k * 2u + 1u).w);
        if (many == 0u) {
            let a = enter(start, o, inv);
            let b = enter(start + 1u, o, inv);
            let first = a <= b;
            let late = select(a, b, first);
            let soon = select(b, a, first);
            if (late < best.t && top < 48u) {
                stack[top] = select(start, start + 1u, first);
                top += 1u;
            }
            if (soon < best.t && top < 48u) {
                stack[top] = select(start + 1u, start, first);
                top += 1u;
            }
            continue;
        }
        for (var j = start; j < start + many; j++) {
            let at = s.sides_at + j * 6u;
            let p = quad(at).xyz;
            let e1 = quad(at + 1u).xyz - p;
            let e2 = quad(at + 2u).xyz - p;
            let q = cross(d, e2);
            let det = dot(e1, q);
            if (abs(det) < 1e-14) { continue; }
            let c = o - p;
            let u = dot(c, q) / det;
            if (u < -1e-5 || u > 1.00001) { continue; }
            let r = cross(c, e1);
            let v = dot(d, r) / det;
            if (v < -1e-5 || u + v > 1.00001) { continue; }
            let t = dot(e2, r) / det;
            if (t > s.tiny && t < best.t) { best = Hit(t, j, u, v); }
        }
    }
    return best;
}

fn look_at(x: f32, y: f32) -> vec3f {
    return unit(s.fwd + s.right * ((x / f32(s.w) * 2.0 - 1.0) * s.aspect / s.f) + s.up * ((1.0 - y / f32(s.h) * 2.0) / s.f));
}
fn seen_at(p: vec3f) -> vec3f {
    let d = p - s.eye;
    let c = dot(d, s.fwd);
    if (c <= 0.05) { return vec3f(0.0, 0.0, -1.0); }
    let x = (dot(d, s.right) * s.f / s.aspect / c + 1.0) * 0.5 * f32(s.w);
    let y = (1.0 - dot(d, s.up) * s.f / c) * 0.5 * f32(s.h);
    if (!(x >= 0.0 && y >= 0.0 && x < f32(s.w) && y < f32(s.h))) { return vec3f(0.0, 0.0, -1.0); }
    return vec3f(x, y, c);
}
fn gap(p: vec3f) -> f32 {
    let q = seen_at(p);
    if (q.z < 0.0) { return NOWHERE; }
    let b = textureLoad(glow, vec2u(q.xy), 0).w;
    if (b > 0.0) { return q.z - 1.0 / b; }
    return OPEN;
}
fn ahead(o: vec3f, d: vec3f, start: f32, to: f32, steps: i32) -> f32 {
    let grow = pow(to / start, 1.0 / f32(steps));
    let g0 = gap(o);
    if (g0 >= NOWHERE) { return -1.0; }
    var front = g0 < start * 0.5;
    var t0 = 0.0;
    var t = start;
    for (var i = 0; i <= steps; i++) {
        let g = gap(o + d * t);
        if (g >= NOWHERE) { return -1.0; }
        if (g > 0.0 && front) {
            var a = t0;
            var b = t;
            for (var j = 0; j < 7; j++) {
                let m = (a + b) / 2.0;
                let h = gap(o + d * m);
                if (h >= NOWHERE) { return -1.0; }
                if (h > 0.0) { b = m; } else { a = m; }
            }
            let h = gap(o + d * b);
            if (h >= NOWHERE) { return -1.0; }
            if (h < 0.03 * b + start) { return b; }
        }
        front = g <= 0.0;
        t0 = t;
        t *= grow;
    }
    return -1.0;
}
fn tone_at(x: f32, y: f32) -> vec3f {
    let q = clamp(vec2f(x, y) - 0.5, vec2f(0.0), vec2f(f32(s.w), f32(s.h)) - 1.001);
    let i = vec2u(q);
    let f = q - vec2f(i);
    let end = vec2u(s.w - 1u, s.h - 1u);
    let a = textureLoad(glow, min(i, end), 0).xyz;
    let b = textureLoad(glow, min(i + vec2u(1u, 0u), end), 0).xyz;
    let c = textureLoad(glow, min(i + vec2u(0u, 1u), end), 0).xyz;
    let d = textureLoad(glow, min(i + vec2u(1u, 1u), end), 0).xyz;
    return (a * (1.0 - f.x) + b * f.x) * (1.0 - f.y) + (c * (1.0 - f.x) + d * f.x) * f.y;
}
fn beyond(o: vec3f, d: vec3f) -> vec3f {
    if (has(s.flags, SOIL) && has(s.flags, FLOOR)) {
        let t = (s.ground_y - o.y) / d.y;
        if (d.y < -0.01 && t > 0.0 && all(abs(o.xz + d.xz * t - s.floor_mid) < s.floor_half)) { return s.soil; }
    }
    let room = studio(d, 0.6);
    let b = back_dir(d);
    if (b.w > 0.0) { return b.xyz * 0.85 + room * 0.15; }
    return room;
}
fn found(o: vec3f, d: vec3f) -> vec3f {
    let t = ahead(o, d, s.small * 0.06, s.small * 300.0, 20);
    if (t >= 0.0) {
        let q = seen_at(o + d * t);
        if (q.z >= 0.0) { return tone_at(q.x, q.y); }
    }
    if (has(s.flags, FLOOR)) {
        let k = (s.ground_y - o.y) / d.y;
        if (d.y <= -0.01 && k > 0.0) {
            let q = seen_at(o + d * k);
            if (q.z >= 0.0) {
                let b = textureLoad(glow, vec2u(q.xy), 0).w;
                if (b > 0.0 && abs(1.0 / b - q.z) < q.z * 0.03) { return tone_at(q.x, q.y); }
            }
        }
    }
    return beyond(o, d);
}
fn drunk(left: vec3f, by: Inside, t: f32) -> vec3f { return left * pow(max(by.tint, vec3f(0.004)), vec3f(t / by.thick)); }

fn through(eye: vec3f, way: vec3f) -> Gone {
    var o = eye;
    var d = way;
    var inside_of: array<Inside, 6>;
    var depth = 0u;
    var left = vec3f(1.0);
    var gone = Gone(eye, false, way, left, vec3f(0.0), vec3f(0.0));
    for (var turn = 0; turn < 9; turn++) {
        let h = meet(o, d);
        if (h.side == NONE) { break; }
        if (turn > 0 && s.busy != 0u) {
            let t = ahead(o, d, max(h.t * 0.02, s.small * 0.02), h.t, 10);
            if (t >= 0.0) {
                if (depth > 0u) { left = drunk(left, inside_of[depth - 1u], t); }
                o += d * (t * 0.98 - s.tiny);
                break;
            }
        }
        let k = s.sides_at + h.side * 6u;
        let who = bitcast<u32>(quad(k).w);
        let at = o + d * h.t;
        if (depth > 0u) { left = drunk(left, inside_of[depth - 1u], h.t); }
        var n = unit(quad(k + 3u).xyz * (1.0 - h.u - h.v) + quad(k + 4u).xyz * h.u + quad(k + 5u).xyz * h.v);
        var face = unit(cross(quad(k + 1u).xyz - quad(k).xyz, quad(k + 2u).xyz - quad(k).xyz));
        if (dot(face, n) < 0.0) { face = -face; }
        let entering = dot(face, d) < 0.0;
        if (!gone.hit) {
            gone.hit = true;
            gone.at = at;
            gone.n = select(-n, n, entering);
        }
        if (entering != (dot(n, d) < 0.0)) { n = unit(n - d * (dot(n, d) * 1.02)); }
        var now = 1.0;
        if (depth > 0u) { now = inside_of[depth - 1u].bend; }
        var out_of = NONE;
        var after = depth;
        if (entering) {
            after = min(depth + 1u, 6u);
        } else {
            for (var i = 0u; i < depth; i++) {
                if (inside_of[i].who == who) { out_of = i; }
            }
            if (out_of != NONE) { after = depth - 1u; }
        }
        let own = quad(s.kinds_at + who * 2u);
        var after_bend = 1.0;
        if (entering && depth < 6u) {
            after_bend = own.w;
        } else if (after > 0u) {
            var i = after - 1u;
            if (out_of != NONE && i >= out_of) { i += 1u; }
            after_bend = inside_of[i].bend;
        }
        if (!entering) { n = -n; }
        let e = now / after_bend;
        let c = -dot(n, d);
        let k2 = 1.0 - e * e * (1.0 - c * c);
        if (k2 < 0.0) {
            d = unit(d + n * (2.0 * c));
            left *= 0.96;
        } else {
            d = unit(d * e + n * (e * c - sqrt(k2)));
            if (entering && depth < 6u) {
                inside_of[depth] = Inside(who, own.w, own.xyz, quad(s.kinds_at + who * 2u + 1u).x);
            } else if (out_of != NONE) {
                for (var i = out_of; i + 1u < depth; i++) { inside_of[i] = inside_of[i + 1u]; }
            }
            depth = after;
            if (turn > 0 && abs(now - after_bend) > 1e-4) {
                let r0 = sq((now - after_bend) / (now + after_bend));
                let m = max(1.0 - min(c, 1.0), 0.0);
                left *= 1.0 - (r0 + (1.0 - r0) * sq(sq(m)) * m) * 0.6;
            }
        }
        o = at + d * (s.tiny * 2.0);
    }
    gone.o = o;
    gone.d = d;
    gone.left = left;
    return gone;
}

@compute @workgroup_size(8, 4) fn bend(@builtin(global_invocation_id) here: vec3u) {
    let at = here.xy;
    if (at.x >= s.w || at.y >= rows()) { return; }
    let many = s.ss * s.ss;
    let first = at * s.ss;
    var sum = vec2f(0.0);
    var n = 0.0;
    var id = NONE;
    for (var k = 0u; k < many; k++) {
        let v = textureLoad(vis, first + spot(k), 0).x;
        if (v == NONE) { continue; }
        sum += vec2f(spot(k)) + 0.5;
        n += 1.0;
        if (id == NONE) { id = v; }
    }
    if (n == 0.0) {
        for (var k = 0u; k < many; k++) { textureStore(px_to, first + spot(k), textureLoad(px, first + spot(k), 0)); }
        return;
    }
    let g = vec2f(at) + vec2f(0.0, f32(s.first)) + sum / n / f32(s.ss);
    let gone = through(s.eye, look_at(g.x, g.y));
    var col = vec3f(0.0);
    if (gone.hit) {
        let view = unit(s.eye - gone.at);
        let facing = clamp(dot(gone.n, view), 0.0, 1.0);
        let env = studio(gone.n * (2.0 * dot(gone.n, view)) - view, 0.97);
        let spark = power(max(dot(gone.n, unit(s.airs[0].sun + view)), 0.0), 260.0) * 1.6;
        let m = 1.0 - facing;
        let fr = 0.04 + 0.96 * sq(sq(m)) * m;
        col = found(gone.o, gone.d) * gone.left * (1.0 - fr) + env * fr * 0.85 + max(env - 1.3, vec3f(0.0)) * 0.16 + spark * s.airs[0].sunlight;
    } else {
        col = tone_at(g.x, g.y);
    }
    let a = clamp(things[tris[id].who].fade, 0.0, 1.0);
    for (var k = 0u; k < many; k++) {
        let o = first + spot(k);
        var d = textureLoad(px, o, 0);
        if (textureLoad(vis, o, 0).x != NONE) {
            if (d.w == 0.0) {
                let b = back_at(vec2f(o) + vec2f(0.5, 0.5 + f32(s.first * s.ss)));
                if (b.w > 0.0) { d = vec4f(b.xyz, 1.0); }
            }
            let whole = a + d.w * (1.0 - a);
            d = vec4f((col * a + d.xyz * d.w * (1.0 - a)) / max(whole, 1e-6), whole);
        }
        textureStore(px_to, o, d);
    }
}
