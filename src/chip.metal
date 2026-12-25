#include <metal_stdlib>
using namespace metal;

typedef packed_float3 P3;

struct Tri { P3 scr[3]; P3 p[3]; P3 n[3]; P3 rest[3]; packed_float2 uv[3]; float area; uint who; uint mat; };
struct Thing { uint flags; float shine; float fade; float loud; P3 tint; uint keep; uint skin; uint along; float grain; float snow; float top; float amp; float wave; float speed; float deep; uint shore; float wet; float air; };
struct Mat { P3 color; float metal; float rough; float alpha; float cut; uint flags; uint tex; uint holes; uint w; uint h; uint ink; };
struct Air { P3 sun; P3 sky; P3 sunlight; P3 ground; P3 back; P3 zenith; P3 horizon; uint has; };
struct Lamp { P3 p; float reach; P3 c; uint flags; P3 aim; float out; float full; float beam; P3 right; P3 up; P3 dir; float k; uint size; uint at; };
struct Scene {
    P3 eye; P3 look; P3 fwd; P3 right; P3 up; float f; float aspect;
    uint w; uint h; uint ss; uint bw; uint bh; uint from; uint tall; uint top; uint span; uint flags;
    float t; float faint; float cell; float bands; float bright; float haze; float spot; float dim; float stars; float blend;
    Air air; Air was; Air next;
    P3 key; P3 side; float home; P3 lamp;
    float floor; P3 floor_color; packed_float2 floor_half; packed_float2 floor_mid; P3 soil;
    P3 low; packed_uint3 n; float nook_floor;
    P3 s_right; P3 s_up; P3 s_dir; P3 s_centre; float reach; float soft; uint size;
    uint lamps; uint halo;
    P3 fill; uint pond_w; uint pond_h;
    packed_float4 panes[6];
};

constant bool EVERYDAY [[function_constant(0)]];
constant uint LEAFY = 1, GROUND = 2, ENDLESS = 4, EMIT = 8, SOFT = (EVERYDAY ? 0 : 16), MIRROR = (EVERYDAY ? 0 : 32), FLAME = (EVERYDAY ? 0 : 64), SKIN = 128, SEA = (EVERYDAY ? 0 : 256), TINT = (EVERYDAY ? 0 : 512), SHINE = 1024, SNOW = (EVERYDAY ? 0 : 2048), POOL = (EVERYDAY ? 0 : 4096), BLOCK = 8192, BEVEL = 16384, NIGHT = (EVERYDAY ? 0 : 32768), LIQUID = 65536, THIN = 131072, WOOD = 262144;
constant uint BLEND = 1, GLOW = 2, CUT = 4, TEX = 8, HOLES = 16, SMALL = 32, SCREEN = 128;
constant uint BACK = 1, ZENITH = (EVERYDAY ? 0 : 2);
constant uint FLOOR = 1, NOOK = 2, SHADE = 4, HAZE = 8, SPOT = 16, SIDES = 32, GLOWING = 64, BEAMS = 128, LENSES = 256, SHADOWS = 512, NOOK_FLOOR = 1024, CLEAR = 2048, DEEP = 4096, WINDOW = 16384;
constant uint AIMED = (EVERYDAY ? 0 : 1), SHADED = (EVERYDAY ? 0 : 2);
constant uint NONE = 0xFFFFFFFF;

struct Kit {
    constant Scene &s;
    const device Tri *tris;
    const device Thing *things;
    const device Mat *mats;
    const device float *tex;
    const device uchar *holes;
    const device float *near_grid;
    const device float4 *mid_grid;
    const device float4 *far_grid;
    const device float *depth;
    const device float4 *fine;
    const device float4 *rough;
    const device float *least;
    const device Lamp *lamps;
    const device float *cones;
    const device uchar4 *pond;
};

static float smooth(float a, float b, float x) {
    float k = clamp((x - a) / (b - a), 0.0f, 1.0f);
    return k * k * (3.0f - 2.0f * k);
}
static float sq(float x) { return x * x; }
static float power(float x, float k) { return x <= 1e-30f ? 0.0f : pow(x, k); }
static float3 unit(float3 a) {
    float l = sqrt(dot(a, a));
    return l > 1e-9f ? a * (1.0f / l) : float3(0, 1, 0);
}
static float unroll(float c) { return c <= 0.75f ? c : 0.75f - 0.25f * log(1.0f - min((c - 0.75f) / 0.25f, 0.999f)); }
static float3 unroll3(float3 c) { return float3(unroll(c.x), unroll(c.y), unroll(c.z)); }
static float3 rich(float3 c) {
    float light = 0.2126f * c.x + 0.7152f * c.y + 0.0722f * c.z;
    c = max(light + (c - light) * 1.14f, 0.0f);
    float top = max(max(c.x, c.y), c.z), low = min(min(c.x, c.y), c.z);
    if (top <= 0.55f) return c;
    float held = 0.55f + 0.33f * (1.0f - exp(-(top - 0.55f) / 0.33f));
    return c * (1.0f + (held / top - 1.0f) * ((top - low) / top));
}
static float dice(int x, int y, int z) {
    uint v = uint(x) * 0x9E3779B1u ^ uint(y) * 0x85EBCA77u ^ uint(z) * 0xC2B2AE3Du;
    v = (v ^ (v >> 15)) * 0x2C1B3C6Du;
    v ^= v >> 13;
    return float(v & 0xFFFFFFu) * (2.0f / 16777215.0f) - 1.0f;
}
static float noise(float3 p) {
    float3 b = floor(p), f = p - b;
    f = f * f * (3.0f - 2.0f * f);
    int3 i = int3(b);
    uint3 h0 = uint3(i) * uint3(0x9E3779B1u, 0x85EBCA77u, 0xC2B2AE3Du);
    uint3 h1 = uint3(i + 1) * uint3(0x9E3779B1u, 0x85EBCA77u, 0xC2B2AE3Du);
    uint4 low = uint4(h0.x ^ h0.y, h1.x ^ h0.y, h0.x ^ h1.y, h1.x ^ h1.y);
    uint4 a = low ^ h0.z, c = low ^ h1.z;
    a = (a ^ (a >> 15)) * 0x2C1B3C6Du; a ^= a >> 13;
    c = (c ^ (c >> 15)) * 0x2C1B3C6Du; c ^= c >> 13;
    float4 u = float4(a & 0xFFFFFFu) * (2.0f / 16777215.0f) - 1.0f, v = float4(c & 0xFFFFFFu) * (2.0f / 16777215.0f) - 1.0f;
    float2 r = u.xz + (u.yw - u.xz) * f.x, q = v.xz + (v.yw - v.xz) * f.x;
    float m = r.x + (r.y - r.x) * f.y, n = q.x + (q.y - q.x) * f.y;
    return m + (n - m) * f.z;
}
static float cloud(float3 p, int octaves, float blur) {
    float sum = 0.0f, k = 0.5f, f = 1.0f;
    for (int i = 0; i < octaves; i++) {
        float seen = clamp(1.0f - blur * f * 1.2f, 0.0f, 1.0f);
        if (seen <= 0.0f) break;
        sum += k * seen * noise(p * f + 7.3f * f);
        k *= 0.5f;
        f *= 2.03f;
    }
    return sum;
}
static float3 plank(float3 q, float b) {
    float row = floor(q.x * 3.2f);
    float shift = dice(int(row), 7, 5) * 0.5f + 0.5f;
    float z = q.z * 0.42f + shift, col = floor(z);
    float tone = dice(int(row), int(col), 11);
    float side = min(q.x * 3.2f - row, 1.0f - q.x * 3.2f + row) / 3.2f;
    float end = min(z - col, 1.0f - z + col) / 0.42f;
    float gap = 0.005f + b * 0.5f, seen = min(0.012f / gap, 1.0f);
    return float3(1.0f - (1.0f - smooth(gap * 0.4f, gap * 1.6f, min(side, end))) * seen, tone, dice(int(row), int(col), 23) * 4.0f);
}
static float2 bricks(float3 q, float3 n) {
    float3 m = abs(n);
    return m.y > m.x && m.y > m.z ? q.xz : m.x > m.z ? q.zy : q.xy;
}
static float fine(float b, float f) { return clamp(1.0f - b * f * 1.2f, 0.0f, 1.0f); }
static float hair(float3 p, float b, float f) { float k = fine(b, f); return k > 0.0f ? noise(p) * k : 0.0f; }

static float pore(float3 q, float b) {
    float k = clamp(1.0f - b * 180.0f, 0.0f, 1.0f);
    return k > 0.0f ? smooth(0.1f, 0.55f, noise(q * float3(5.0f, 150.0f, 150.0f))) * k * k : 0.0f;
}
static float close(float3 q, float b) {
    float k = clamp(1.0f - b * 456.0f, 0.0f, 1.0f);
    float fibre = k > 0.0f ? noise(q * float3(12.0f, 380.0f, 380.0f)) * k * k : 0.0f;
    return fibre * 0.05f - pore(q, b) * 0.19f;
}

static float3 tinted(const device Thing &th, float3 p, float3 n, float blur) {
    float3 q = p / th.grain;
    float b = blur / th.grain;
    float l = q[th.along], a = q[(th.along + 1) % 3], c = q[(th.along + 2) % 3];
    switch (th.skin) {
        case 0: {
            float warp = cloud(float3(l * 0.7f, a * 2.2f, c * 2.2f), 3, b * 2.2f);
            float ring = sin((a * 1.7f + c * 2.3f + warp * 1.6f) * 9.0f) * fine(b, 4.0f);
            float v = 0.9f + ring * 0.11f + warp * 0.22f + hair(float3(l * 3.0f, a * 55.0f, c * 55.0f), b, 55.0f) * 0.09f + close(float3(l, a, c), b);
            return float3(v, v * (0.985f + ring * 0.02f), v * (0.96f + ring * 0.03f));
        }
        case 1: {
            float3 e = plank(q, b);
            float along = q.z * 0.9f + e.z * 17.0f;
            float warp = cloud(float3(q.x * 5.0f + e.z * 9.0f, e.z * 3.0f, along), 3, b * 5.0f);
            float ring = sin((q.x * 6.0f + warp * 1.3f) * 7.0f) * fine(b, 7.0f);
            float v = (0.95f + e.y * 0.13f + ring * 0.045f + warp * 0.1f + hair(float3(q.x * 70.0f, e.z, along * 3.0f), b, 70.0f) * 0.06f + close(float3(along, q.x, e.z), b)) * (0.62f + 0.38f * e.x);
            return float3(v, v * (0.985f + ring * 0.01f), v * (0.96f + e.y * 0.03f));
        }
        case 2: {
            float big = cloud(q * 2.5f, 5, b * 2.5f);
            float3 turn = float3(q.x * 0.8f + q.z * 0.6f, q.y * 0.8f - q.x * 0.36f + q.z * 0.48f, q.z * 0.64f - q.y * 0.6f - q.x * 0.48f);
            return float3(0.95f + big * 0.3f + cloud(turn * 24.0f, 3, b * 24.0f) * 0.16f);
        }
        case 3: {
            float w = cloud(q * 1.6f, 5, b * 1.6f);
            float vein = 1.0f - abs(sin((q.x * 1.3f + q.y * 2.1f + q.z * 0.9f + w * 3.4f) * 2.4f));
            float v = sq(vein * sq(vein)) * vein;
            return float3(1.0f - v * 0.42f, 1.0f - v * 0.4f, 1.0f - v * 0.36f) + w * 0.06f;
        }
        case 4:
            return float3(0.97f + (hair(float3(l * 1.4f, a * 90.0f, c * 90.0f), b, 90.0f) + 0.6f * hair(float3(l * 0.8f, a * 28.0f, c * 28.0f), b, 28.0f)) * 0.09f);
        case 5: {
            float big = cloud(q * 3.0f, 4, b * 3.0f), pore = cloud(q * 19.0f, 3, b * 19.0f);
            float bake = clamp(n.y * 0.5f + 0.5f, 0.0f, 1.0f);
            float v = 1.12f - bake * 0.3f + big * 0.5f + pore * 0.16f;
            return float3(v, v * (0.99f - bake * 0.08f), v * (0.98f - bake * 0.16f));
        }
        case 6: {
            float2 u = bricks(q, n);
            float row = floor(u.y * 7.0f);
            float x = u.x * 3.0f + (int(row) % 2 == 0 ? 0.0f : 0.5f);
            float fx = x - floor(x), fy = u.y * 7.0f - row, soft = max(b * 7.0f, 0.03f);
            float edge = min(min(fx, 1.0f - fx) * 2.33f, min(fy, 1.0f - fy));
            float k = smooth(0.07f - soft * 0.5f, 0.07f + soft, edge);
            float tone = 1.0f + dice(int(floor(x)), int(row), 3) * 0.2f + cloud(q * 12.0f, 3, b * 12.0f) * 0.25f;
            float3 dry = float3(0.78f, 0.84f, 0.9f);
            return dry + (tone - dry) * k;
        }
        case 7: {
            float big = cloud(q * 0.8f, 4, b * 0.8f);
            float blade = hair(float3(q.x * 38.0f, q.y * 8.0f, q.z * 38.0f), b, 38.0f) + hair(float3(q.x * 14.0f, q.y * 4.0f, q.z * 14.0f), b, 14.0f) * 0.6f;
            float v = 0.95f + big * 0.4f + blade * 0.17f;
            return float3(v * (1.0f + big * 0.25f), v, v * 0.92f);
        }
        case 8: {
            float2 u = abs(n.y) > 0.7f ? q.xz : float2(q.x + q.z, q.y);
            float w = sin(u.x * 180.0f) * sin(u.y * 180.0f) * fine(b, 75.0f);
            return float3(0.96f + w * 0.09f + cloud(q * 3.0f, 3, b * 3.0f) * 0.1f);
        }
        default: {
            float big = cloud(q * 2.2f, 5, b * 2.2f);
            float v = 0.92f + big * 0.5f + sin(q.y * 9.0f + big * 4.0f) * fine(b, 3.0f) * 0.06f;
            return float3(v, v * 0.985f, v * 0.97f);
        }
    }
}

static float high(const device Thing &th, float3 p, float3 n, float blur) {
    float3 q = p / th.grain;
    float b = blur / th.grain;
    float l = q[th.along], a = q[(th.along + 1) % 3], c = q[(th.along + 2) % 3];
    switch (th.skin) {
        case 0: return hair(float3(l * 3.0f, a * 55.0f, c * 55.0f), b, 55.0f) * 0.0014f - pore(float3(l, a, c), b) * 0.0005f;
        case 1: {
            float3 e = plank(q, b);
            return e.x * 0.008f - pore(float3(q.z * 0.9f + e.z * 17.0f, q.x, e.z), b) * 0.0005f;
        }
        case 2: return cloud(q * 24.0f, 2, b * 24.0f) * 0.004f;
        case 4: return hair(float3(l * 1.4f, a * 90.0f, c * 90.0f), b, 90.0f) * 0.0012f;
        case 5: return cloud(q * 3.0f, 3, b * 3.0f) * 0.03f + cloud(q * 19.0f, 2, b * 19.0f) * 0.014f;
        case 6: {
            float2 u = bricks(q, n);
            float row = floor(u.y * 7.0f);
            float x = u.x * 3.0f + (int(row) % 2 == 0 ? 0.0f : 0.5f);
            float fx = x - floor(x), fy = u.y * 7.0f - row, soft = max(b * 7.0f, 0.03f);
            return smooth(0.07f - soft * 0.5f, 0.07f + soft, min(min(fx, 1.0f - fx) * 2.33f, min(fy, 1.0f - fy))) * 0.015f;
        }
        case 7: return hair(float3(q.x * 38.0f, q.y * 8.0f, q.z * 38.0f), b, 38.0f) * 0.012f;
        case 8: {
            float2 u = abs(n.y) > 0.7f ? q.xz : float2(q.x + q.z, q.y);
            return sin(u.x * 180.0f) * sin(u.y * 180.0f) * fine(b, 75.0f) * 0.002f;
        }
        case 9: return cloud(q * 2.2f, 4, b * 2.2f) * 0.07f;
        default: return 0.0f;
    }
}

static float rise(const device Thing &s, float x, float z, float t) {
    if (s.amp <= 0.0f) return 0.0f;
    float k = 6.28318530718f / s.wave;
    float w = t * sqrt(9.8f * 6.28318530718f / s.wave) * 0.5f * s.speed;
    float bend = noise(float3(x * 0.9f / s.wave, z * 0.25f / s.wave, t * 0.12f)) * 1.5f;
    float set = 0.8f + 0.35f * noise(float3(x * 0.45f / s.wave, (z * k - w) * 0.16f, 4.0f));
    float3 v = float3(k * z - w + bend, 1.9f * k * (0.9f * z + 0.44f * x) - 1.38f * w, 3.1f * k * (0.85f * z - 0.53f * x) - 1.76f * w);
    float3 peak = 2.0f * exp(sin(v) - 1.0f) - 0.73f;
    float h = 0.72f * set * peak.x + 0.2f * peak.y + 0.11f * peak.z;
    float calm = s.shore ? smooth(0.0f, s.wave * 1.1f, s.deep - z) : 1.0f;
    float far = smooth(s.deep * 1.6f, s.deep, -z);
    return s.amp * (h * far + 0.5f) * calm;
}
static float4 sea_look(const device Thing &s, float x, float z, float t, float3 base, float blur) {
    float h = s.amp > 0.0f ? rise(s, x, z, t) / s.amp - 0.5f : 0.0f;
    float shore = s.shore ? (s.deep - z) / s.wave : 9.0f;
    float lift = smooth(-0.4f, 1.1f, h) * 0.55f + smooth(1.5f, 0.0f, shore) * 0.75f;
    float3 light = base * 1.25f + float3(0.05f, 0.13f, 0.12f);
    float3 body = base * 0.62f + (light - base * 0.62f) * min(lift, 1.0f);
    float3 q = float3(x * 5.0f / s.wave, z * 5.0f / s.wave, t * 0.35f);
    float lace = cloud(q, 4, blur * 5.0f / s.wave);
    float thin = 1.0f - abs(cloud(float3(q.x * 1.7f, q.y * 1.7f, q.z + 9.0f), 3, blur * 8.0f / s.wave) * 3.2f);
    float crest = s.amp > 0.0f ? smooth(0.72f, 1.02f, h + lace * 0.55f) + smooth(0.25f, 0.8f, h) * smooth(0.72f, 0.98f, thin) * 0.55f : 0.0f;
    float edge = smooth(0.17f, 0.05f, shore + lace * 0.16f) + smooth(0.75f, 0.1f, shore) * smooth(0.6f, 0.95f, thin) * 0.75f;
    float foam = clamp(crest + edge, 0.0f, 1.0f);
    return float4(body + (float3(0.93f, 0.96f, 0.96f) - body) * foam, foam);
}
static float swell(float x, float z, float t, float a, float b) {
    return noise(float3(x * 2.1f, z * 3.0f - t * 1.1f, t * 0.7f)) * 0.05f * a + (b > 0.0f ? noise(float3(x * 6.3f + 4.0f, z * 8.0f - t * 2.0f, t * 1.1f)) * 0.014f * b : 0.0f);
}
static float2 ripple(float x, float z, float t, float blur) {
    float a = clamp(1.0f - blur * 3.0f, 0.0f, 1.0f), b = clamp(1.0f - blur * 9.0f, 0.0f, 1.0f), e = max(blur, 0.01f);
    float h = swell(x, z, t, a, b);
    return float2(swell(x + e, z, t, a, b) - h, swell(x, z + e, t, a, b) - h) / e;
}

static float4 toward(constant Air &a, float3 d) {
    if (!(a.has & ZENITH)) return float4(float3(a.back), a.has & BACK ? 1.0f : 0.0f);
    d = unit(d);
    float up = d.y;
    float3 horizon = a.horizon;
    if (up >= 0.0f) {
        float k = smooth(0.0f, 0.55f, up), near = max(dot(d, float3(a.sun)), 0.0f);
        float halo = power(near, 24.0f) * 0.35f + power(near, 220.0f) * 0.5f + smooth(0.9988f, 0.9992f, near) * 1.6f;
        return float4(horizon + (float3(a.zenith) - horizon) * k + float3(a.sunlight) * halo, 1.0f);
    }
    return float4(horizon + (float3(a.ground) * 0.7f - horizon) * smooth(0.0f, -0.12f, up), 1.0f);
}
static float4 back_dir(constant Scene &s, float3 d) {
    if (!(s.air.has & ZENITH)) return float4(unroll3(s.air.back), s.air.has & BACK ? 1.0f : 0.0f);
    if (!(s.flags & SIDES)) return toward(s.air, d);
    float4 a = toward(s.was, d), b = toward(s.next, d);
    if (!(s.was.has & ZENITH)) a.xyz = unroll3(a.xyz);
    if (!(s.next.has & ZENITH)) b.xyz = unroll3(b.xyz);
    return a.w > 0.0f && b.w > 0.0f ? float4(a.xyz + (b.xyz - a.xyz) * s.blend, 1.0f) : a.w > 0.0f ? a : b;
}
static float next(thread uint &h) {
    h ^= h >> 15; h *= 0x2C1B3C6Du; h ^= h >> 12; h *= 0x297A2D39u; h ^= h >> 15;
    return float(h) / 4294967296.0f;
}
static float star(float3 d, float many, float t) {
    d = unit(d);
    float3 m = abs(d);
    int axis = m.z >= m.x && m.z >= m.y ? 2 : m.y >= m.x ? 1 : 0;
    float far = max(m[axis], 1e-6f), size = 0.05f;
    float u = d[(axis + 1) % 3] / far, v = d[(axis + 2) % 3] / far, i = floor(u / size), j = floor(v / size);
    uint h = uint(int(i)) * 0x9E3779B1u ^ uint(int(j)) * 0x85EBCA77u ^ (uint(axis) * 2 + (d[axis] < 0.0f ? 1 : 0)) * 0xC2B2AE3Du;
    if (next(h) > 0.28f * many) return 0.0f;
    float x = (i + 0.15f + 0.7f * next(h)) * size, y = (j + 0.15f + 0.7f * next(h)) * size;
    float big = sq(sq(next(h))), phase = next(h) * 6.28318530718f;
    float away = sqrt(sq(u - x) + sq(v - y)) / max(1.0f / far, 1.0f), wide = 0.0009f + 0.0016f * big;
    float blink = 0.86f + 0.14f * sin(t * (1.2f + 2.0f * big) + phase);
    return smooth(wide * 1.6f, wide * 0.4f, away) * (0.3f + 0.7f * big) * blink * smooth(0.0f, 0.18f, d.y);
}
static float3 far_stars(constant Scene &s, float3 d, float2 at) {
    d = unit(d);
    float3 m = abs(d), sum = 0.0f;
    int axis = m.z >= m.x && m.z >= m.y ? 2 : m.y >= m.x ? 1 : 0;
    float far = max(m[axis], 1e-6f), u = d[(axis + 1) % 3] / far, v = d[(axis + 2) % 3] / far;
    uint side = uint(axis) * 2 + (d[axis] < 0.0f ? 1 : 0);
    for (uint layer = 0; layer < 2; layer++) {
        float size = layer == 0 ? 0.024f : 0.09f, chance = layer == 0 ? 0.085f : 0.05f, i = floor(u / size), j = floor(v / size);
        uint h = uint(int(i)) * 0x9E3779B1u ^ uint(int(j)) * 0x85EBCA77u ^ (side + layer * 6 + 7) * 0xC2B2AE3Du;
        float luck = next(h), x = (i + 0.12f + 0.76f * next(h)) * size, y = (j + 0.12f + 0.76f * next(h)) * size, big = next(h), warm = next(h) * 2.0f;
        float3 p = 0.0f;
        p[axis] = d[axis] < 0.0f ? -1.0f : 1.0f;
        p[(axis + 1) % 3] = x;
        p[(axis + 2) % 3] = y;
        float crowd = 1.0f + 1.1f * noise(unit(p) * 2.6f), deep = dot(p, float3(s.fwd));
        if (luck > chance * s.stars * crowd || deep <= 0.0f) continue;
        float k = s.f / deep, away = length(float2(dot(p, float3(s.right)), dot(p, float3(s.up))) * k - at);
        float wide = layer == 0 ? 0.0013f + 0.0006f * big : 0.0019f + 0.0021f * big * big, light = layer == 0 ? 0.05f + 0.3f * big * big * big : 0.35f + 0.65f * big;
        wide = max(wide, 1.6f / float(s.bh));
        sum += float3(0.72f + 0.28f * min(warm, 1.0f), 0.84f + 0.12f * (1.0f - abs(warm - 1.0f)), 1.0f - 0.34f * max(warm - 1.0f, 0.0f)) * smooth(wide * 1.5f, wide * 0.3f, away) * light;
    }
    return sum;
}
static float4 back_at(constant Scene &s, float2 g) {
    if (!(s.air.has & ZENITH) && s.stars <= 0.0f) return float4(unroll3(s.air.back), s.air.has & BACK ? 1.0f : 0.0f);
    float nx = g.x / float(s.bw) * 2.0f - 1.0f, ny = 1.0f - g.y / float(s.bh) * 2.0f;
    float3 d = float3(s.fwd) + float3(s.right) * (nx * s.aspect / s.f) + float3(s.up) * (ny / s.f);
    float4 sky = back_dir(s, d);
    if (s.stars <= 0.0f || sky.w <= 0.0f) return sky;
    if (!(s.air.has & ZENITH)) {
        sky.xyz += max(1.0f - sky.xyz, 0.0f) * min(far_stars(s, d, float2(nx * s.aspect, ny)), 1.0f);
        return sky;
    }
    float shown = star(d, max(s.stars, 1.0f), s.t) * min(s.stars, 1.0f);
    sky.xyz += max(1.0f - sky.xyz, 0.0f) * shown;
    return sky;
}

static float hump(float u) {
    u = abs(u);
    return u < 1.0f ? (4.0f - 6.0f * u * u + 3.0f * u * u * u) / 6.0f : u < 2.0f ? sq(2.0f - u) * (2.0f - u) / 6.0f : 0.0f;
}
static float close_by(thread const Kit &k, float3 p) {
    float3 q = (p - float3(k.s.low)) / k.s.cell - 0.5f;
    uint3 n = k.s.n;
    if (!(all(q >= 0.0f) && all(q < float3(n) - 1.0f))) return 0.0f;
    uint3 b = uint3(q);
    float3 f = q - float3(b);
    uint i = (b.z * n.y + b.y) * n.x + b.x, up = n.x, back = n.y * n.x;
    const device float *g = k.near_grid;
    float4 l = float4(g[i], g[i + up], g[i + back], g[i + back + up]), r = float4(g[i + 1], g[i + up + 1], g[i + back + 1], g[i + back + up + 1]);
    l += (r - l) * f.x;
    float a = l.x + (l.y - l.x) * f.y, c = l.z + (l.w - l.z) * f.y;
    return a + (c - a) * f.z;
}
static float4 wide(thread const Kit &k, float3 p, bool far) {
    uint step = far ? 4 : 2;
    const device float4 *g = far ? k.far_grid : k.mid_grid;
    uint3 n = uint3(k.s.n) / step;
    float3 q = (p - float3(k.s.low)) / (k.s.cell * float(step)) - 0.5f;
    if (!(all(q >= 0.0f) && all(q < float3(n) - 1.0f))) return float4(0.0f);
    uint3 b = uint3(q);
    float3 f = q - float3(b);
    uint i = (b.z * n.y + b.y) * n.x + b.x, up = n.x, back = n.y * n.x;
    float4 v = (g[i] * (1.0f - f.x) + g[i + 1] * f.x) * (1.0f - f.y) + (g[i + up] * (1.0f - f.x) + g[i + up + 1] * f.x) * f.y;
    i += back;
    float4 w = (g[i] * (1.0f - f.x) + g[i + 1] * f.x) * (1.0f - f.y) + (g[i + up] * (1.0f - f.x) + g[i + up + 1] * f.x) * f.y;
    return v * (1.0f - f.z) + w * f.z;
}
static float4 around(thread const Kit &k, float3 p, float3 n) {
    if (!(k.s.flags & NOOK)) return float4(0, 0, 0, 1);
    float up = max(n.y, 0.0f), step = k.s.cell * 1.7f;
    float3 a = p + n * step, b = p + n * (step * 2.0f), c = p + n * (step * 4.0f);
    float4 m = wide(k, b, false), f = up > 0.05f ? wide(k, c, true) : float4(0.0f);
    float3 d = float3(close_by(k, a), m.w, f.w);
    float y = k.s.nook_floor;
    if ((k.s.flags & NOOK_FLOOR) && p.y >= y - 1e-4f) {
        d += float3(hump((a.y - y) / k.s.cell), hump((b.y - y) / k.s.cell / 2.0f), hump((c.y - y) / k.s.cell / 4.0f));
    }
    float shut = d.x * 0.75f + d.y * (0.2f + 0.5f * up) + d.z * 0.55f * smooth(0.05f, 1.0f, up), sum = m.w + f.w;
    return float4(sum > 1e-5f ? (m.xyz + f.xyz) / sum : float3(0.0f), exp(-shut));
}
static float between(thread const Kit &k, float3 p, float3 lamp) {
    float3 d = lamp - p;
    float cell = k.s.cell, span = sqrt(dot(d, d)), end = span - cell * 9.0f;
    if (end <= cell * 2.0f) return 1.0f;
    float step = end / 6.0f, far = smooth(3.5f, 6.5f, step / cell);
    float3 dir = d * (1.0f / span);
    float shut = 0.0f;
    for (int i = 0; i < 6; i++) {
        float3 q = p + dir * ((float(i) + 0.5f) * step);
        if (far < 1.0f) shut += wide(k, q, false).w * step / cell / 2.0f * (1.0f - far);
        if (far > 0.0f) shut += wide(k, q, true).w * step / cell / 4.0f * far;
    }
    return exp(-shut * 2.2f * smooth(2.0f, 6.0f, end / cell));
}
static float4 mirror(thread const Kit &k, float3 p, float3 r) {
    float3 out = 0.0f;
    float left = 1.0f;
    float4 steps = float4(4.0f, 7.5f, 13.0f, 21.0f);
    for (int i = 0; i < 4; i++) {
        float4 v = wide(k, p + r * (k.s.cell * steps[i]), i > 1);
        if (v.w > 1e-4f) {
            float a = left * (1.0f - exp(-v.w * 1.6f));
            out += v.xyz / v.w * a;
            left -= a;
        }
    }
    return float4(out, 1.0f - left);
}

static float settled(const device float4 *list, int many, float side, float reach, float3 q, float2 lean, float bias, float slim_by) {
    int2 lo = int2(max((q.xy - reach) / side, 0.0f)), hi = min(int2(max((q.xy + reach) / side, 0.0f)) + 1, many);
    float end = float(many) * side;
    bool open = true, shut = all(q.xy >= reach) && all(q.xy + reach < end);
    float room = (abs(lean.x) + abs(lean.y)) * side * 0.5f, slim = min(room, slim_by);
    for (int j = lo.y; j < hi.y; j++) {
        float first = q.z - bias + ((float(j) + 0.5f) * side - q.y) * lean.y - q.x * lean.x;
        for (int i = lo.x; i < hi.x; i++) {
            float4 e = list[j * many + i];
            float level = first + (float(i) + 0.5f) * side * lean.x;
            open = open && e.x >= level - slim;
            shut = shut && e.w >= 0.999f && e.y < level - room;
        }
        if (!open && !shut) return -1.0f;
    }
    return open ? 1.0f : 0.0f;
}
static float above(thread const Kit &k, float2 uv, float level, float slack) {
    int n = int(k.s.size / 4);
    float2 x = uv / 4.0f - 0.5f, x0 = floor(x), f = x - x0;
    float out = 0.0f;
    for (int c = 0; c < 4; c++) {
        int2 d = int2(c & 1, c >> 1), i = int2(x0) + d;
        if (any(i < 0) || any(i >= n)) continue;
        float4 e = k.fine[i.y * n + i.x];
        if (level - e.x <= slack) continue;
        float all = clamp((level - e.y) / slack - 1.0f, 0.0f, 1.0f), some = clamp((level - e.x) / slack - 1.0f, 0.0f, 1.0f);
        float part = clamp((e.y - e.z) / max(e.y - e.x, 1e-6f), 0.0f, 1.0f);
        out += (d.x ? f.x : 1.0f - f.x) * (d.y ? f.y : 1.0f - f.y) * e.w * (some * part + (1.0f - some * part) * all);
    }
    return out;
}
static float bell(float d) { d = abs(d); return d < 0.5f ? 0.75f - d * d : 0.5f * sq(max(1.5f - d, 0.0f)); }
static float sunny(thread const Kit &k, float3 p, float3 n) {
    constant Scene &s = k.s;
    float px = 2.0f * s.reach / float(s.size), face = -dot(n, float3(s.s_dir));
    if (face <= 0.0f) return 0.0f;
    float2 lean = clamp(float2(dot(n, float3(s.s_right)), dot(n, float3(s.s_up))) / max(face, 0.05f), -6.0f, 6.0f) * px;
    float bias = px * 2.0f, scale = float(s.size) / (2.0f * s.reach);
    float3 d = p + n * (px * 1.5f) - float3(s.s_centre);
    float3 q = float3((dot(d, float3(s.s_right)) + s.reach) * scale, (dot(d, float3(s.s_up)) + s.reach) * scale, dot(d, float3(s.s_dir)));
    float tilt = abs(lean.x) + abs(lean.y), slack = tilt * 8.0f + px * 2.0f, slim = 12.0f * s.reach / float(s.size);
    int many = int(s.size / 16);
    int2 at = min(int2(max(q.xy / 16.0f, 0.0f)), many - 1);
    float lowest = k.least[at.y * many + at.x];
    if (lowest > 1e38f) return 1.0f;
    float apart = q.z - bias - lowest;
    if (apart <= -tilt * 48.0f) return 1.0f;
    float v = settled(k.rough, many, 16.0f, clamp((apart + tilt * 24.0f) * s.soft / px, 2.2f, 18.0f) + 2.0f, q, lean, bias, slim);
    if (v >= 0.0f) return v;
    float2 hit = 0.0f, u = q.xy / 16.0f - 0.5f, mid = round(u);
    for (float j = mid.y - 1.0f; j <= mid.y + 1.0f; j += 1.0f) {
        for (float i = mid.x - 1.0f; i <= mid.x + 1.0f; i += 1.0f) {
            if (i < 0.0f || j < 0.0f || i >= float(many) || j >= float(many)) continue;
            float4 e = k.rough[int(j) * many + int(i)];
            float level = q.z - bias + (i - u.x) * 16.0f * lean.x + (j - u.y) * 16.0f * lean.y;
            if (level - e.x <= slack) continue;
            float all = clamp((level - e.y) / slack - 1.0f, 0.0f, 1.0f), some = clamp((level - e.x) / slack - 1.0f, 0.0f, 1.0f);
            float part = clamp((e.y - e.z) / max(e.y - e.x, 1e-6f), 0.0f, 1.0f);
            float w = bell(i - u.x) * bell(j - u.y) * e.w * (some * part + (1.0f - some * part) * all);
            hit += float2(w, w * (e.x + (e.z - e.x) * all));
        }
    }
    apart = hit.x > 1e-5f ? max(q.z - hit.y / hit.x, 0.0f) : 0.0f;
    float wide = clamp(apart * s.soft / px, 2.4f, 18.0f);
    v = settled(k.fine, int(s.size / 4), 4.0f, wide + 1.0f, q, lean, bias, slim);
    if (v >= 0.0f) return v;
    float broad = smooth(4.5f, 7.0f, wide), lit = 0.0f;
    float2 spots[4] = {float2(-0.75f, 0.55f), float2(-0.25f, 1.0f), float2(0.25f, 1.0f), float2(0.75f, 0.55f)};
    if (broad < 1.0f) {
        int size = int(s.size), last = size - 1;
        float sum = 0.0f;
        for (int y = 0; y < 4; y++) {
            for (int x = 0; x < 4; x++) {
                float2 g = q.xy - 0.5f + float2(spots[x].x, spots[y].x) * wide, g0 = floor(g), a = g - g0;
                int2 i = int2(g0);
                float w = spots[x].y * spots[y].y;
                sum += w;
                if (any(i < 0) || any(i >= last)) { lit += w; continue; }
                int o = i.y * size + i.x;
                float level = q.z - bias + (g0.x + 0.5f - q.x) * lean.x + (g0.y + 0.5f - q.y) * lean.y;
                float4 z = float4(k.depth[o], k.depth[o + 1], k.depth[o + size], k.depth[o + size + 1]);
                float4 t = select(float4(0.0f), float4(1.0f), float4(level, level + lean.x, level + lean.y, level + lean.x + lean.y) <= z);
                float top = t.x * (1.0f - a.x) + t.y * a.x, bottom = t.z * (1.0f - a.x) + t.w * a.x;
                lit += w * (top * (1.0f - a.y) + bottom * a.y);
            }
        }
        lit /= sum;
    }
    if (broad > 0.0f) {
        float shut = 0.0f, sum = 0.0f;
        for (int y = 0; y < 4; y++) {
            for (int x = 0; x < 4; x++) {
                float2 o = float2(spots[x].x, spots[y].x) * wide;
                float w = spots[x].y * spots[y].y;
                shut += w * above(k, q.xy + o, q.z + o.x * lean.x + o.y * lean.y - bias, tilt * 3.0f + px * 2.0f);
                sum += w;
            }
        }
        lit += (1.0f - clamp(shut / sum, 0.0f, 1.0f) - lit) * broad;
    }
    return lit;
}

static float inside(const device Lamp &l, float3 p) {
    if (!(l.flags & AIMED)) return 1.0f;
    float3 d = p - float3(l.p);
    return smooth(l.out, l.full, dot(d, float3(l.aim)) / max(sqrt(dot(d, d)), 1e-5f));
}
static float cone_light(thread const Kit &k, const device Lamp &l, float3 p, float3 n) {
    float far = max(dot(p - float3(l.p), float3(l.dir)), 0.0f), px = far / l.k, bias = px * 3.0f + 0.004f;
    float3 d = p + n * bias - float3(l.p);
    float z = dot(d, float3(l.dir)), s = l.k / max(z, 1e-4f), h = float(l.size) / 2.0f;
    float2 q = float2(dot(d, float3(l.right)), dot(d, float3(l.up))) * s + h;
    float lit = 0.0f;
    int size = int(l.size);
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            int2 i = int2(floor(q + float2(x, y) * 1.7f));
            lit += any(i < 0) || any(i >= size) || z - bias <= k.cones[l.at + uint(i.y * size + i.x)] ? 1.0f : 0.0f;
        }
    }
    return lit / 25.0f;
}
static float veiled(thread const Kit &k, const device Lamp &l, float3 p, float3 n) {
    float3 to = float3(l.p) - p;
    if ((k.s.flags & NOOK) && (k.s.flags & SHADOWS) && !(l.flags & AIMED) && dot(to, to) < l.reach * l.reach * 0.96f) return 0.12f + 0.88f * between(k, p + n * (k.s.cell * 3.0f), l.p);
    return 1.0f;
}
static float beam(const device Lamp &l, float3 eye, float3 d, float end) {
    if (!(l.flags & AIMED) || l.beam <= 0.0f) return 0.0f;
    float span = sqrt(dot(d, d));
    d *= 1.0f / span;
    end *= span;
    float3 v = eye - float3(l.p), a = l.aim;
    float mid = -dot(v, d), off = dot(v, v) - mid * mid, r2 = l.reach * l.reach;
    if (off >= r2) return 0.0f;
    float half_way = sqrt(r2 - off), from = max(mid - half_way, 0.0f), to = min(mid + half_way, end);
    if (to <= from) return 0.0f;
    float c2 = l.out * l.out, da = dot(d, a), va = dot(v, a);
    float qa = da * da - c2, qb = 2.0f * (da * va - dot(d, v) * c2), qc = va * va - dot(v, v) * c2;
    float cuts[4] = {from, to, to, to};
    float root = qb * qb - 4.0f * qa * qc;
    if (root > 0.0f && abs(qa) > 1e-7f) {
        float r = sqrt(root), x = (-qb - r) / (2.0f * qa), y = (-qb + r) / (2.0f * qa);
        cuts[1] = clamp(min(x, y), from, to);
        cuts[2] = clamp(max(x, y), from, to);
    }
    float sum = 0.0f;
    for (int k = 0; k < 3; k++) {
        float x = cuts[k], y = cuts[k + 1];
        float3 m = v + d * ((x + y) * 0.5f);
        if (y - x < 1e-5f || (inside(l, float3(l.p) + m) <= 0.0f && dot(m, a) <= 0.0f)) continue;
        for (int i = 0; i < 8; i++) {
            float3 q = eye + d * (x + (y - x) * (float(i) + 0.5f) / 8.0f), o = q - float3(l.p);
            float far = sqrt(dot(o, o)) / l.reach;
            sum += inside(l, q) * sq(max(1.0f - far * far, 0.0f)) / (0.25f + 5.0f * far) * (y - x) / 8.0f;
        }
    }
    return sum / l.reach * l.beam * 1.6f;
}

static float bar(float d, float w, float up, float tall) {
    float turn = 6.28318530718f;
    d = d > turn / 2.0f ? d - turn : d;
    d = d < -turn / 2.0f ? d + turn : d;
    d = d < -turn / 2.0f ? d + turn : d;
    float k = sq(d / w);
    return k > 9.0f || (tall <= 0.0f && abs(up) > 0.95f) ? 0.0f : exp(-k);
}
static float3 studio(constant Scene &s, float3 r, float shine) {
    float blur = clamp(1.0f - shine, 0.0f, 1.0f), up = r.y, soft = 0.04f + 0.25f * blur;
    float horizon = smooth(-0.04f - 0.2f * blur, 0.1f + 0.2f * blur, up);
    float k1 = smooth(0.9f - soft, 0.95f, dot(r, float3(s.key))) * 3.2f, k2 = smooth(0.93f - soft, 0.97f, dot(r, float3(s.side))) * 1.6f;
    float far = sq((up - 0.5f) / (0.05f + 0.2f * blur));
    float strip = far > 12.0f ? 0.0f : exp(-far) * smooth(0.75f, 0.35f, abs(r.x)) * 1.2f;
    float az = atan2(r.x, r.z) - s.home, tall = smooth(0.75f, 0.45f, abs(up)), w = 0.07f + 0.25f * blur, light = min(s.bright, 1.0f);
    float strips = (bar(az - 0.9f, w, up, tall) * 2.4f + bar(az + 1.7f, w, up, tall) * 1.4f + bar(az + 0.5f, w + 0.42f, up, tall) * 0.5f) * tall;
    float lift = 0.2f + 0.5f * power(max(up, 0.0f), 0.7f) + 0.35f * light;
    float flag = 1.0f - (0.5f * light + 0.1f) * max(bar(az - 0.3f, 0.16f + 0.3f * blur, up, tall), bar(az + 2.4f, 0.4f + 0.3f * blur, up, tall)) * smooth(0.95f, 0.6f, abs(up));
    float3 lamp = s.lamp, low = float3(s.air.ground) * (0.2f + 0.3f * light), high = lamp * lift;
    if (s.air.has & ZENITH) {
        float3 seen = float3(s.air.horizon) + (float3(s.air.zenith) - float3(s.air.horizon)) * smooth(0.0f, 0.6f, up);
        high = seen * 0.75f + lamp * lift * 0.35f;
    }
    return low + (high * flag - low) * horizon + lamp * (k1 + k2 + strip) * max(horizon, 0.15f) + lamp * strips;
}

static uint texel(const device Mat &m, float2 uv) {
    uv -= floor(uv);
    return min(uint(uv.y * float(m.h)), m.h - 1) * m.w + min(uint(uv.x * float(m.w)), m.w - 1);
}
static float3 ink(thread const Kit &kit, const device Mat &m, uint i) {
    if (m.flags & SMALL) {
        uint o = m.ink + i * 3;
        return float3(kit.tex[m.tex + kit.holes[o]], kit.tex[m.tex + 256 + kit.holes[o + 1]], kit.tex[m.tex + 512 + kit.holes[o + 2]]);
    }
    uint o = m.tex + i * 3;
    return float3(kit.tex[o], kit.tex[o + 1], kit.tex[o + 2]);
}
static float3 tex_level(thread const Kit &kit, const device Mat &m, float2 uv, uint level) {
    uint from = 0, x = m.w, y = m.h;
    for (uint i = 0; i < level && (x > 1 || y > 1); i++) {
        from += x * y;
        x = max(x / 2, 1u);
        y = max(y / 2, 1u);
    }
    float2 g = clamp((uv - floor(uv)) * float2(x, y) - 0.5f, float2(0.0f), float2(x - 1, y - 1));
    uint2 i = uint2(g), j = min(i + 1, uint2(x - 1, y - 1));
    float2 f = g - float2(i);
    uint o[4] = {from + i.y * x + i.x, from + i.y * x + j.x, from + j.y * x + i.x, from + j.y * x + j.x};
    float3 c[4];
    for (uint k = 0; k < 4; k++) c[k] = ink(kit, m, o[k]);
    return (c[0] * (1.0f - f.x) + c[1] * f.x) * (1.0f - f.y) + (c[2] * (1.0f - f.x) + c[3] * f.x) * f.y;
}
static float3 tex_seen(thread const Kit &kit, const device Mat &m, float2 uv, float wide) {
    if (min(m.w, m.h) <= 64) return ink(kit, m, texel(m, uv));
    float level = min(log2(max(wide, 1.0f)), 12.0f), part = level - floor(level);
    float3 a = tex_level(kit, m, uv, uint(level));
    return part < 0.02f ? a : a + (tex_level(kit, m, uv, uint(level) + 1) - a) * part;
}
static float3 tex_sharp(thread const Kit &kit, const device Mat &m, const device Tri &fl, float2 uv, float3 e1, float3 e2, float3 n, float3 view, float px) {
    float3 g = cross(e1, e2);
    float area = max(dot(g, g), 1e-20f), facing = max(abs(dot(n, view)), 0.12f);
    float3 lean = view - n * dot(n, view), way = lean * (px * (1.0f / facing - 1.0f) / max(sqrt(dot(lean, lean)), 1e-6f));
    float2 a = float2(fl.uv[1]) - float2(fl.uv[0]), b = float2(fl.uv[2]) - float2(fl.uv[0]);
    float2 step = a * (dot(cross(way, e2), g) / area) + b * (dot(cross(e1, way), g) / area);
    float many = clamp(ceil(1.0f / facing - 0.05f), 1.0f, 8.0f);
    float wide = 0.75f * sqrt(abs(a.x * b.y - a.y * b.x) * float(m.w * m.h) / max(sqrt(area), 1e-12f)) * px;
    float3 sum = 0.0f;
    for (uint i = 0; i < uint(many); i++) {
        float k = (float(i) + 0.5f) / many - 0.5f;
        sum += tex_seen(kit, m, clamp(uv + step * k, float2(0.0f), float2(0.99999f)), wide);
    }
    sum = sum / many * 0.995f;
    return float3(unroll(sum.x), unroll(sum.y), unroll(sum.z));
}
static float un_srgb(float c) { return unroll(c <= 0.04045f ? c / 12.92f : pow((c + 0.055f) / 1.055f, 2.4f)); }
static float4 pond_at(thread const Kit &kit, float2 uv) {
    float2 size = float2(kit.s.pond_w, kit.s.pond_h), g = clamp(uv * size - 0.5f, float2(0.0f), size - 1.001f);
    uint2 i = uint2(g), j = min(i + 1, uint2(kit.s.pond_w - 1, kit.s.pond_h - 1));
    float2 f = g - float2(i);
    uint o[4] = {i.y * kit.s.pond_w + i.x, i.y * kit.s.pond_w + j.x, j.y * kit.s.pond_w + i.x, j.y * kit.s.pond_w + j.x};
    float4 c[4];
    for (uint k = 0; k < 4; k++) {
        float4 v = float4(kit.pond[o[k]]) / 255.0f;
        c[k] = float4(un_srgb(v.x), un_srgb(v.y), un_srgb(v.z), v.w);
    }
    return (c[0] * (1.0f - f.x) + c[1] * f.x) * (1.0f - f.y) + (c[2] * (1.0f - f.x) + c[3] * f.x) * f.y;
}
static float3 share(const device Tri &t, float2 g) {
    float inv = 1.0f / t.area;
    float2 a = float3(t.scr[0]).xy, b = float3(t.scr[1]).xy, c = float3(t.scr[2]).xy;
    float3 w = float3((c.x - b.x) * (g.y - b.y) - (c.y - b.y) * (g.x - b.x), (a.x - c.x) * (g.y - c.y) - (a.y - c.y) * (g.x - c.x), (b.x - a.x) * (g.y - a.y) - (b.y - a.y) * (g.x - a.x)) * inv;
    w /= float3(t.scr[0].z, t.scr[1].z, t.scr[2].z);
    return w / (w.x + w.y + w.z);
}
static float3 mixed(const device P3 *v, float3 k) { return float3(v[0]) * k.x + float3(v[1]) * k.y + float3(v[2]) * k.z; }
static float2 mixed2(const device packed_float2 *v, float3 k) { return float2(v[0]) * k.x + float2(v[1]) * k.y + float2(v[2]) * k.z; }

struct Shaded { float3 col; float3 gloss; float facing; };

static float seam(const device Tri &fl, float3 k, bool bevel) {
    if (bevel) return min(dot(float3(fl.n[0]), float3(fl.n[1])), min(dot(float3(fl.n[1]), float3(fl.n[2])), dot(float3(fl.n[2]), float3(fl.n[0])))) < 0.995f ? 0.7f : 0.0f;
    float2 uv = float2(fl.uv[0]) * k.x + float2(fl.uv[1]) * k.y + float2(fl.uv[2]) * k.z, size = 0.0f, near = min(uv, 1.0f - uv);
    if (min(near.x, near.y) >= 0.06f) return 0.0f;
    for (uint i = 0; i < 3; i++) {
        uint j = (i + 1) % 3;
        float2 d = abs(float2(fl.uv[j]) - float2(fl.uv[i]));
        float far = length(float3(fl.p[j]) - float3(fl.p[i]));
        if (d.x > 0.5f && d.y < 0.5f) size.x = far;
        if (d.y > 0.5f && d.x < 0.5f) size.y = far;
    }
    near *= size;
    return 1.0f - smooth(0.0f, 0.06f, min(near.x, near.y) / max(min(size.x, size.y), 1e-6f));
}

static float2 past(float2 x, float2 every, float2 open) {
    float2 n = floor(x / every);
    return n * open + min(x - n * every, open);
}

static float paned(constant Scene &s, float3 p, float away, float slant) {
    float4 a = s.panes[0], b = s.panes[1], c = s.panes[2], e = s.panes[3], g = s.panes[4], q = s.panes[5];
    float3 d = p - e.xyz;
    float t = dot(d, c.xyz);
    if (t <= 0.0f) return 0.0f;
    float2 every = float2(a.w, b.w), wide = max(max(t * q.xy, c.w * away / max(slant, 0.2f) * q.zw), 1e-5f);
    float2 x = float2(dot(d, a.xyz), dot(d, b.xyz)) + g.xy * 0.5f;
    float2 k = (past(clamp(x + wide * 0.5f, 0.0f, g.xy), every, g.zw) - past(clamp(x - wide * 0.5f, 0.0f, g.xy), every, g.zw)) / wide;
    return k.x * k.y;
}

static Shaded aired(constant Scene &s, const device Thing &th, float3 wp, float3 col, float3 gloss, float facing) {
    float3 eye = s.eye, look = s.look, sky = s.air.sky;
    if ((th.flags & GROUND) && (th.flags & ENDLESS) && (!(s.flags & HAZE) || !(s.air.has & ZENITH)) && (s.air.has & BACK)) {
        float span = max(length(eye - look), 0.5f), c = smooth(0.7f, 2.6f, length(wp.xz - look.xz) / span);
        float4 to = back_dir(s, wp - eye);
        if (to.w > 0.0f) col += (to.xyz - col) * c;
        gloss *= 1.0f - c;
    }
    if (s.flags & HAZE) {
        float3 d = wp - eye;
        float c = 1.0f - exp(-dot(d, d) / (s.haze * s.haze));
        float4 fog = back_dir(s, d);
        col += ((fog.w > 0.0f ? fog.xyz : sky) - col) * c;
        gloss *= 1.0f - c;
    }
    return {col, gloss, facing};
}

static Shaded shade(thread const Kit &kit, uint id, float3 k) {
    constant Scene &s = kit.s;
    const device Tri &fl = kit.tris[id];
    const device Thing &th = kit.things[fl.who];
    const device Mat &mat = kit.mats[fl.mat & 0xFFFFFF];
    uint own = fl.mat >> 24;
    float3 eye = s.eye, look = s.look;
    float2 uv = mixed2(fl.uv, k);
    float3 wp = mixed(fl.p, k), n = unit(mixed(fl.n, k)), view = unit(eye - wp);
    float3 e1 = float3(fl.p[1]) - float3(fl.p[0]), e2 = float3(fl.p[2]) - float3(fl.p[0]), geo = cross(e1, e2);
    if (dot(geo, n) < 0.0f) geo = -geo;
    if (dot(geo, view) < 0.0f && !(th.flags & LEAFY)) n = -n;
    float3 base = (th.flags & TINT) && own != th.keep ? float3(th.tint) : float3(mat.color);
    if (mat.flags & SCREEN) {
        base = tex_sharp(kit, mat, fl, uv, e1, e2, n, view, 2.0f * max(dot(wp - eye, float3(s.fwd)), 0.05f) / (s.f * float(s.h)));
    } else if (mat.flags & TEX) {
        float2 a = float2(fl.uv[1]) - float2(fl.uv[0]), b = float2(fl.uv[2]) - float2(fl.uv[0]);
        float3 area = cross(e1, e2);
        float many = abs(a.x * b.y - a.y * b.x) * float(mat.w * mat.h) / max(sqrt(dot(area, area)), 1e-12f);
        float away = max(dot(wp - eye, float3(s.fwd)), 0.05f);
        base = tex_seen(kit, mat, uv, 0.75f * sqrt(many) * 2.0f * away / (s.f * float(s.h)) / sqrt(max(abs(dot(n, view)), 0.12f)));
    }
    float3 smooth_n = n, across = 0.0f;
    if (th.flags & SKIN) {
        float3 q = mixed(fl.rest, k), r1 = float3(fl.rest[1]) - float3(fl.rest[0]), r2 = float3(fl.rest[2]) - float3(fl.rest[0]);
        float away = max(dot(wp - eye, float3(s.fwd)), 0.05f);
        float rl = max(sqrt(dot(r1, r1)), 1e-9f), wl = max(sqrt(dot(e1, e1)), 1e-9f);
        float blur = 2.0f * away / (s.f * float(s.h)) * (rl / wl) / max(dot(n, view), 0.25f);
        float3 rn = unit(cross(r1, r2)), tint = tinted(th, q, rn, blur);
        float up_here = high(th, q, rn, blur);
        base = clamp(base * float3(power(tint.x, 1.7f), power(tint.y, 1.7f), power(tint.z, 1.7f)), 0.0f, 1.0f);
        float3 o1 = r1 * (1.0f / rl), t1 = e1 * (1.0f / wl), o2 = cross(rn, o1), t2 = cross(unit(cross(e1, e2)), t1);
        float step = max(blur, 0.002f * th.grain);
        float s1 = clamp((high(th, q + o1 * step, rn, blur) - up_here) * th.grain / step, -1.0f, 1.0f);
        float s2 = clamp((high(th, q + o2 * step, rn, blur) - up_here) * th.grain / step, -1.0f, 1.0f);
        if (th.flags & SNOW) {
            float top = max(th.top, 1e-6f);
            float y = q.y / top + cloud(q * 5.0f / top, 4, 0.0f) * 0.22f;
            float c = smooth(th.snow - 0.03f, th.snow + 0.05f, y) * smooth(0.25f, 0.5f, n.y);
            base += (float3(0.9f, 0.93f, 0.97f) - base) * c;
        }
        n = unit(n - (t1 * s1 + t2 * s2));
        if (th.flags & WOOD) {
            uint i = th.skin == 0 ? th.along : 2;
            across = cross(n, t1 * o1[i] + t2 * o2[i]);
        }
    }
    bool mist = (th.flags & EMIT) && uv.x > 0.5f, pooled = (th.flags & POOL) && smooth_n.y > 0.7f;
    float wet = 0.0f, still = 0.0f;
    if (pooled && th.wet > 0.0f) {
        wet = th.wet;
        still = smooth(-0.04f, 0.2f, cloud(float3(wp.x * 0.42f, 3.0f, wp.z * 0.42f), 3, 0.0f) + (wet - 0.6f) * 0.5f) * smooth(0.0f, 0.3f, wet);
        base *= 1.0f - wet * (0.38f + 0.22f * still);
        n = unit(n * (1.0f - still) + smooth_n * still);
    }
    float foam = -1.0f;
    if (th.flags & SEA) {
        float3 q = th.amp > 0.0f ? mixed(fl.rest, k) : wp;
        float away = max(dot(wp - eye, float3(s.fwd)), 0.05f), blur = 2.0f * away / (s.f * float(s.h)) / max(dot(n, view), 0.12f);
        float4 c = sea_look(th, q.x, q.z, s.t, base, blur);
        float2 g = ripple(q.x, q.z, s.t, blur);
        base = c.xyz;
        foam = c.w;
        n = unit(n - float3(g.x, 0.0f, g.y) * (1.0f - 0.5f * foam));
    }
    float facing = max(dot(n, view), 0.0f);
    if (mat.flags & GLOW) {
        float3 col = mat.flags & SCREEN ? base : base * 1.15f;
        if (th.flags & FLAME) {
            float y = 1.0f - uv.y, core = facing * facing * smooth(0.95f, 0.15f, y), blue = smooth(0.2f, 0.0f, y);
            col = (col + (float3(1.5f, 1.1f, 0.55f) - col) * core) * (1.0f - blue * 0.6f) + float3(0.02f, 0.06f, 0.25f) * blue;
        }
        float3 glare = 0.0f;
        if ((mat.flags & SCREEN) && mat.metal > 0.0f) glare = studio(s, n * (2.0f * dot(n, view)) - view, 0.97f) * (mat.metal * (0.3f + 0.7f * (0.05f + 0.95f * pow(1.0f - facing, 4.0f))));
        return aired(s, th, wp, col, glare, facing);
    }
    float shine = th.flags & SHINE ? th.shine : (1.0f - mat.rough) * 0.9f, metal = mat.metal;
    shine = max(shine, wet * 0.54f);
    float4 seen = 0.0f;
    if (pooled) {
        float3 d = wp - eye;
        float c = max(dot(d, float3(s.fwd)), 0.05f), c2 = foam < 0.0f ? 0.0f : th.amp > 0.0f ? 0.09f : 0.3f;
        float u = (dot(d, float3(s.right)) * s.f / s.aspect / c + 1.0f) * 0.5f + dot(n, float3(s.right)) * c2;
        float v = (1.0f - dot(d, float3(s.up)) * s.f / c) * 0.5f + dot(n, unit(float3(s.fwd.x, 0.0f, s.fwd.z))) * c2;
        seen = pond_at(kit, float2(u, 1.0f - v));
    }
    float4 around_here = mist ? float4(0, 0, 0, 1) : around(kit, wp, smooth_n);
    float open = around_here.w, lit = 1.0f;
    if ((s.flags & SHADE) && !mist) {
        lit = sunny(kit, wp, (th.flags & THIN) && dot(smooth_n, float3(s.air.sun)) < 0.0f ? -smooth_n : smooth_n);
        lit += (1.0f - lit) * s.faint;
    }
    float3 near_tone = around_here.xyz, sun = s.air.sun, sl = s.air.sunlight, sky = s.air.sky, under = s.air.ground;
    float hemi = mist ? 0.8f : n.y * 0.5f + 0.5f;
    if ((s.flags & FLOOR) && !(th.flags & GROUND) && wp.y > s.floor - 0.01f) {
        float2 off = abs((wp.xz - float2(s.floor_mid)) / max(float2(s.floor_half), 1e-3f));
        float c = 0.6f * exp(-(wp.y - s.floor) / (s.bands * 0.5f)) * smooth(1.2f, 1.0f, max(off.x, off.y));
        under += (float3(s.soil) * 1.25f - under) * c;
    }
    float beam = lit;
    if ((s.flags & WINDOW) && !mist) beam *= paned(s, wp, max(dot(wp - eye, float3(s.fwd)), 0.05f), abs(dot(smooth_n, view)));
    float raw = (mist ? 0.42f + 0.2f * max(dot(n, sun), 0.0f) : max(dot(n, sun), 0.0f)) * beam;
    float to_fill = th.flags & LEAFY ? abs(dot(n, float3(s.fill))) : max(dot(n, float3(s.fill)), 0.0f);
    float3 amb = (under + (sky - under) * hemi) * (open + (1.0f - open) * near_tone * 0.45f) + sky * (0.72f * to_fill * (1.0f - 0.75f * raw) * open * (1.0f - 0.5f * s.dim));
    float diff = raw * (0.55f + 0.45f * open);
    float gleam = 8.0f + 120.0f * shine;
    float3 mid = unit(sun + view);
    float slim = 1.0f;
    if (th.flags & WOOD) {
        mid = unit(mid - across * (dot(mid, across) * 0.8f));
        slim = 1.0f - 0.3f * dot(across, across);
    }
    float spec = beam * shine > 0.0f ? power(max(dot(n, mid), 0.0f), gleam) * shine * 0.6f * beam * slim : 0.0f;
    float away = 1.0f - facing, rim = away * away * away * 0.12f, pool = 1.0f;
    float edge5 = sq(sq(away)) * away;
    if (s.flags & SPOT) {
        float d = length(wp.xz - look.xz), c = clamp((d - s.spot) / (0.8f * s.spot), 0.0f, 1.0f);
        pool = 1.0f - c * c * (3.0f - 2.0f * c) * s.dim;
    }
    diff *= pool;
    amb *= (0.1f + 0.9f * pool) * (1.0f - 0.65f * s.dim * (1.0f - lit) * smooth(0.0f, 0.4f, abs(dot(n, sun))));
    float3 col, bounce = n * (2.0f * dot(n, view)) - view;
    if (metal > 0.0f || shine > 0.55f) {
        float3 env = studio(s, bounce, shine);
        if (bounce.y < 0.15f && (s.flags & FLOOR)) {
            float c = smooth(0.06f + 0.2f * (1.0f - shine), -0.05f - 0.2f * (1.0f - shine), bounce.y);
            float far = min(max(wp.y - s.floor, 0.0f) / max(-bounce.y, 0.02f) / s.bands, 6.0f);
            env += (float3(s.soil) - env) * (c * exp(-far * 0.35f) * pool);
        }
        if ((s.flags & NOOK) && (metal > 0.0f || shine > 0.75f)) {
            float4 v = mirror(kit, wp + smooth_n * (s.cell * 1.5f), bounce);
            env = env * (1.0f - v.w) + v.xyz * (0.42f + 0.4f * max(sun.y, 0.0f)) * (sky * 0.5f + sl * 0.5f);
        }
        if (pooled) env += (seen.xyz - env) * seen.w;
        env *= 0.35f + 0.65f * open;
        float coat = metal > 0.0f ? 0.0f : (0.04f + 0.96f * edge5) * (shine - 0.55f) * 2.0f;
        float3 plain = base * (amb * 0.42f + diff * 0.95f * sl), tone = base + (1.0f - base) * (edge5 * 0.7f);
        float3 shiny = tone * (env * 1.1f * (0.35f + 0.65f * pool) + diff * 0.1f);
        float3 tinge = 1.0f;
        if (th.flags & LIQUID) tinge += ((0.1f + 0.9f * base / max(max(base.x, max(base.y, base.z)), 1e-4f)) * 0.7f - 1.0f) * smooth(0.9f, 0.99f, smooth_n.y);
        col = plain + (shiny - plain) * metal + (env * coat + rim * amb) * tinge;
    } else {
        col = base * (amb * 0.42f + diff * 0.95f * sl) + rim * amb;
    }
    if (th.flags & THIN) {
        float3 leaf = base + float3(max(base.y - max(base.x, base.z), 0.0f) * 0.3f, 0.0f, 0.0f);
        col += leaf * (0.42f + 0.4f * leaf / max(max(base.x, max(base.y, base.z)), 1e-4f)) * (max(-dot(n, sun), 0.0f) * beam * (0.55f + 0.45f * open) * pool) * sl;
    }
    float3 gloss = spec * sl * (1.0f + (base - 1.0f) * metal);
    if (foam >= 0.0f) {
        float3 up = float3(bounce.x, max(abs(bounce.y), 0.02f), bounce.z), env;
        if (s.air.has & ZENITH) {
            float4 b = back_dir(s, up);
            env = b.w > 0.0f ? b.xyz : sky;
        } else {
            env = sky * 0.6f + (s.air.has & BACK ? float3(s.air.back) : sky) * 0.4f;
        }
        env += (seen.xyz - env) * seen.w;
        float least = !pooled ? 0.03f : th.amp > 0.0f ? 0.2f : 0.34f;
        col += (min(env, 1.2f) - col) * ((least + (0.78f - least) * (least > 0.3f ? away * away * away : sq(sq(away)))) * (1.0f - foam));
        gloss *= 1.0f - foam;
    }
    if (pooled && foam < 0.0f && metal <= 0.0f) {
        float low = away * away * away;
        float3 tone = seen.xyz * (1.0f - wet * 0.5f) + dot(seen.xyz, float3(0.2126f, 0.7152f, 0.0722f)) * wet * 0.5f;
        col += (tone - col) * (max(max(max(shine - 0.55f, 0.0f) * 1.6f * (0.3f + 0.7f * low), wet * (0.1f + 0.4f * low)), still * (0.36f + 0.45f * low)) * seen.w);
    }
    for (uint i = 0; i < s.lamps; i++) {
        const device Lamp &lamp = kit.lamps[i];
        float cone = inside(lamp, wp);
        if (cone <= 0.0f) continue;
        float3 to = float3(lamp.p) - wp;
        float d = sqrt(dot(to, to)), q = d / lamp.reach;
        if (q >= 1.0f) continue;
        float3 dir = to * (1.0f / max(d, 1e-4f)), c = lamp.c;
        bool aimed = lamp.flags & AIMED;
        float fall = sq(1.0f - q * q) * (aimed ? 1.0f / (1.0f + 6.0f * q * q) : 1.35f / (0.8f + 5.0f * q * q)) * cone;
        fall *= lamp.flags & SHADED ? cone_light(kit, lamp, wp, smooth_n) : veiled(kit, lamp, wp, smooth_n);
        float face = max((dot(n, dir) + 0.15f) / 1.15f, 0.0f), h = max(dot(n, unit(dir + view)), 0.0f);
        float gl = power(h, gleam) * shine * 0.8f, soft = metal > 0.0f ? power(h, 9.0f) * 1.5f : 0.0f;
        col += base * c * (fall * (face * (0.7f + 0.3f * open) + 0.16f * open) * (1.0f - 0.6f * metal) * (aimed ? 0.7f : 1.0f));
        gloss += c * (fall * gl) * (1.0f + (base - 1.0f) * metal) + metal * base * c * (fall * soft);
    }
    if ((mat.flags & BLEND) && shine > 0.6f) {
        float3 env = studio(s, bounce, 0.97f);
        gloss += (max(env - 0.95f, 0.0f) * 1.6f + env * 0.09f) * (0.35f + 0.65f * (0.05f + 0.95f * sq(sq(away))));
    }
    if (!(th.flags & EMIT)) col = rich(col);
    return aired(s, th, wp, col, gloss, facing);
}

static float alpha_at(thread const Kit &kit, uint id, float3 k) {
    const device Tri &fl = kit.tris[id];
    const device Mat &mat = kit.mats[fl.mat & 0xFFFFFF];
    float a = mat.alpha;
    if (mat.flags & HOLES) a *= float(kit.holes[mat.holes + texel(mat, mixed2(fl.uv, k))]) / 255.0f;
    if (mat.flags & CUT) return a < mat.cut ? -1.0f : 1.0f;
    return a;
}

#define ALL_BUFFERS \
    constant Scene &scene [[buffer(0)]], \
    const device Tri *tris [[buffer(1)]], \
    const device Thing *things [[buffer(2)]], \
    const device Mat *mats [[buffer(3)]], \
    const device float *tex [[buffer(4)]], \
    const device uchar *holes [[buffer(5)]], \
    const device float *near_grid [[buffer(6)]], \
    const device float4 *mid_grid [[buffer(7)]], \
    const device float4 *far_grid [[buffer(8)]], \
    const device float *depth_map [[buffer(9)]], \
    const device float4 *fine_map [[buffer(10)]], \
    const device float4 *rough_map [[buffer(11)]], \
    const device float *least_map [[buffer(12)]], \
    const device Lamp *lamps [[buffer(13)]], \
    const device float *cones [[buffer(14)]], \
    const device uchar4 *pond [[buffer(18)]]
#define KIT Kit kit = {scene, tris, things, mats, tex, holes, near_grid, mid_grid, far_grid, depth_map, fine_map, rough_map, least_map, lamps, cones, pond}

struct Corner { float4 at [[position]]; uint id [[flat]]; };

vertex Corner corner(uint v [[vertex_id]], constant Scene &s [[buffer(0)]], const device Tri *tris [[buffer(1)]], const device Thing *things [[buffer(2)]]) {
    uint id = v / 3;
    const device Tri &t = tris[id];
    float3 p = t.scr[v % 3];
    float pull = things[t.who].flags & GROUND ? 1.0f / 1.0003f : 1.0f;
    return {float4(p.x / float(s.bw) * 2.0f - 1.0f, 1.0f - (p.y - float(s.top * s.ss)) / float(s.span * s.ss) * 2.0f, 0.05f * pull / p.z, 1.0f), id};
}

fragment uint solid(Corner c [[stage_in]]) { return c.id; }

fragment uint holed(Corner c [[stage_in]], ALL_BUFFERS) {
    KIT;
    float2 g = c.at.xy + float2(0.0f, float(scene.from * scene.ss));
    if (alpha_at(kit, c.id, share(tris[c.id], g)) < 0.0f) discard_fragment();
    return c.id;
}

static uint taken(thread const uint *ids, uint a, uint all) {
    uint is = 0;
    for (uint b = a; b < all; b++) is |= uint(ids[b] == ids[a]) << b;
    return is;
}

static void coat(thread const Kit &kit, thread const uint *ids, uint a, uint2 at, texture2d<float, access::write> px) {
    uint ss = kit.s.ss, all = ss * ss, id = ids[a], is = taken(ids, a, all);
    float2 from = float2(at * ss) + float2(0.5f, 0.5f + float(kit.s.from * ss)), sum = 0.0f;
    float n = 0.0f;
    for (uint b = a; b < all; b++) {
        if (is >> b & 1) {
            sum += from + float2(b % ss, b / ss);
            n += 1.0f;
        }
    }
    Shaded v = shade(kit, id, share(kit.tris[id], sum / n));
    float4 c = float4(v.col + v.gloss, 1.0f);
    for (uint b = a; b < all; b++) {
        if (is >> b & 1) px.write(c, at * ss + uint2(b % ss, b / ss));
    }
}

kernel void paint(ALL_BUFFERS, texture2d<uint, access::read> vis [[texture(0)]], texture2d<float, access::write> px [[texture(1)]], device atomic_uint *left [[buffer(20)]], uint2 at [[thread_position_in_grid]]) {
    KIT;
    uint ss = scene.ss, all = ss * ss, ids[16], done = 0, first = NONE;
    for (uint a = 0; a < all; a++) ids[a] = vis.read(at * ss + uint2(a % ss, a / ss)).x;
    for (uint a = 0; a < all; a++) {
        if (done >> a & 1) continue;
        if (ids[a] == NONE) {
            px.write(float4(0.0f), at * ss + uint2(a % ss, a / ss));
            continue;
        }
        done |= taken(ids, a, all);
        if (first == NONE) {
            first = a;
            continue;
        }
        uint k = atomic_fetch_add_explicit(&left[3], 1, memory_order_relaxed);
        if (k % 32 == 0) atomic_fetch_add_explicit(&left[0], 1, memory_order_relaxed);
        atomic_store_explicit(&left[4 + k], at.x | at.y << 14 | a << 28, memory_order_relaxed);
    }
    if (first != NONE) coat(kit, ids, first, at, px);
}

kernel void rest(ALL_BUFFERS, texture2d<uint, access::read> vis [[texture(0)]], texture2d<float, access::write> px [[texture(1)]], const device uint *left [[buffer(20)]], uint k [[thread_position_in_grid]]) {
    if (k >= left[3]) return;
    KIT;
    uint ss = scene.ss, all = ss * ss, ids[16], one = left[4 + k];
    uint2 at = uint2(one & 16383, one >> 14 & 16383);
    for (uint a = 0; a < all; a++) ids[a] = vis.read(at * ss + uint2(a % ss, a / ss)).x;
    coat(kit, ids, one >> 28, at, px);
}

struct Layers { float4 px [[color(0)]]; float4 seen [[color(1)]]; float4 glow [[color(2)]]; };

static float3 behind(constant Scene &s, texture2d<float, access::read> solids, uint x, uint y) {
    float4 v = solids.read(uint2(x, y));
    if (v.w == 0.0f) {
        float4 b = back_at(s, float2(float(x) + 0.5f, float(y + s.from * s.ss) + 0.5f));
        if (b.w > 0.0f) return b.xyz;
    }
    return v.xyz;
}

static float veil(float facing, float deep) {
    float out = 1.0f + deep, off = max(1.0f - facing * facing, 0.0f) * out * out;
    if (off >= 1.0f) {
        float k = (sqrt(off) - 1.0f) / deep;
        return exp(-3.5f * k) * smooth(1.0f, 0.6f, k);
    }
    return power((sqrt(out * out - off) - sqrt(1.0f - off)) / sqrt(out * out - 1.0f), 1.6f);
}

fragment Layers see_through(Corner c [[stage_in]], ALL_BUFFERS, texture2d<float, access::read> solids [[texture(0)]], Layers had) {
    KIT;
    uint id = c.id;
    float2 g = c.at.xy + float2(0.0f, float(scene.from * scene.ss));
    uint2 at = uint2(c.at.xy);
    const device Tri &fl = tris[id];
    const device Thing &th = things[fl.who];
    const device Mat &mat = mats[fl.mat & 0xFFFFFF];
    float3 k = share(fl, g);
    float alpha = alpha_at(kit, id, k);
    if (alpha < 0.0f) discard_fragment();
    float fade = th.fade;
    if ((th.flags & NIGHT) || th.air > 0.0f) {
        float3 n = unit(mixed(fl.n, k));
        float day = dot(n, float3(scene.air.sun));
        if (th.flags & NIGHT) alpha *= smooth(0.1f, -0.15f, day);
        if (th.air > 0.0f) {
            bool lit = mat.flags & GLOW;
            float3 col = (th.flags & TINT) ? float3(th.tint) : float3(mat.color);
            col = lit ? col * 1.15f : col * float3(scene.air.sunlight);
            float a = alpha * fade * veil(max(dot(n, unit(float3(scene.eye) - mixed(fl.p, k))), 0.0f), th.air) * (lit ? 1.0f : smooth(-0.35f, 0.45f, day));
            float4 d = had.px;
            if (d.w == 0.0f) {
                float4 b = back_at(scene, g);
                if (b.w > 0.0f) d = float4(b.xyz, 1.0f);
            }
            float oa = a + d.w * (1.0f - a);
            had.px = float4((col * a + d.xyz * d.w * (1.0f - a)) / max(oa, 1e-6f), oa);
            return had;
        }
    }
    bool solid = !(mat.flags & BLEND);
    if (solid && fade < 1.0f && !(th.flags & EMIT) && dot(mixed(fl.n, k), float3(scene.eye) - mixed(fl.p, k)) < 0.0f) discard_fragment();
    Shaded v = shade(kit, id, k);
    float3 col = v.col, gloss = v.gloss * fade;
    float4 d = had.px;
    if (d.w == 0.0f) {
        float4 b = back_at(scene, g);
        if (b.w > 0.0f) d = float4(b.xyz, 1.0f);
        else if (mat.flags & GLOW) d = 0.0f;
    }
    if (mat.flags & GLOW) {
        float full = alpha * fade, cover = (th.flags & (EMIT | FLAME)) ? 0.0f : 1.0f - sq(1.0f - smooth(0.95f, 0.99f, full)), a = full * power(v.facing, 0.8f);
        a += (full - a) * cover;
        float under = d.w * (1.0f - cover), na = min(under + a, 1.0f);
        had.px = float4((d.xyz * under + col * a) / max(na, 1e-6f), na);
        had.glow += float4(col * a * th.loud, cover);
        return had;
    }
    bool puff = (th.flags & (EMIT | SOFT)) && all(gloss < 0.05f);
    float edge = power(1.0f - v.facing, 1.6f), a = alpha;
    if (puff && (th.flags & EMIT) && fl.uv[0].x > 0.5f) {
        float3 q = mixed(fl.rest, k);
        a = alpha * power(v.facing, 2.6f) * clamp(0.75f + 0.9f * noise(q) + 0.35f * noise(q * 2.3f), 0.0f, 1.4f);
    } else if (puff) a = alpha * power(v.facing, 1.8f);
    else if (!solid && !(th.flags & MIRROR) && !(mat.flags & HOLES)) {
        a = alpha + (1.0f - alpha) * edge * 0.85f;
        col *= 1.0f - 0.7f * edge;
    }
    a *= fade;
    if (alpha < 0.45f && !puff && !solid && mat.alpha < 0.8f && !(th.flags & EMIT) && (th.flags & SHINE) && th.shine >= 0.9f && all(float3(mat.color) > 0.6f)) a *= 0.3f;
    bool lens = !puff && !solid && alpha < 0.8f && mat.alpha < 0.8f && !(th.flags & EMIT) && (th.flags & SHINE) && th.shine > 0.6f;
    if (lens && (th.flags & (BLOCK | BEVEL))) {
        float line = seam(fl, k, th.flags & BEVEL), body = alpha < 0.45f ? alpha * 0.35f : alpha;
        float w = body + (1.0f - body) * edge * 0.7f;
        w += (1.0f - w) * line * 0.6f;
        float full = w + (1.0f - w) * 0.1f;
        col = (v.col * (1.0f + 0.6f * line) + 0.12f * line) * w / full;
        a = full * fade;
    }
    if ((scene.flags & LENSES) && d.w >= 0.999f) {
        if (had.seen.w < 0.0f) had.seen = float4(behind(scene, solids, at.x, at.y), 1.0f);
        if (lens) {
            float3 n = unit(mixed(fl.n, k));
            float gx = clamp(float(at.x) - dot(n, float3(scene.right)) * float(scene.bw) * 0.035f, 0.0f, float(scene.bw) - 1.001f);
            uint g0 = uint(gx);
            float3 l = behind(scene, solids, g0, at.y), r = behind(scene, solids, g0 + 1, at.y), bent = l + (r - l) * (gx - float(g0));
            d.xyz = max(d.xyz + (bent - had.seen.xyz) * had.seen.w, 0.0f);
            had.seen.xyz = bent;
        }
        had.seen.w *= 1.0f - a;
    }
    float oa = a + d.w * (1.0f - a), na = oa + (1.0f - oa) * clamp(max3(gloss.x, gloss.y, gloss.z), 0.0f, 1.0f);
    had.px = float4((col * a + d.xyz * d.w * (1.0f - a) + gloss) / max(na, 1e-6f), na);
    return had;
}

kernel void finish(ALL_BUFFERS, texture2d<uint, access::read> vis [[texture(0)]], texture2d<float, access::read> px [[texture(1)]], depth2d<float, access::read> z [[texture(2)]], texture2d<float, access::read> glow [[texture(3)]], const device uchar *table [[buffer(15)]], device packed_uchar4 *out [[buffer(16)]], device uchar *kept [[buffer(17)]], device float *deep [[buffer(19)]], uint2 at [[thread_position_in_grid]]) {
    uint ss = scene.ss, all = ss * ss;
    uint2 first = at * ss;
    float2 from = float2(first) + float2(0.0f, float(scene.from * ss));
    float n = float(all);
    float4 acc = 0.0f, one = px.read(first);
    bool bare = scene.stars <= 0.0f;
    for (uint k = 0; k < all && bare; k++) bare = px.read(first + uint2(k % ss, k / ss)).w == 0.0f;
    if (bare) {
        float4 b = back_at(scene, from + float(ss) / 2.0f);
        if (b.w > 0.0f) acc = float4(b.xyz, 1.0f) * n;
    } else {
        for (uint k = 0; k < all; k++) {
            uint2 o = uint2(k % ss, k / ss);
            float4 p = px.read(first + o);
            if (p.w == 0.0f) {
                float4 b = back_at(scene, from + float2(o) + 0.5f);
                p = b.w > 0.0f ? float4(b.xyz, 1.0f) : float4(0.0f);
            }
            acc += float4(p.xyz * p.w, p.w);
        }
    }
    uint row = at.y + scene.from;
    if (scene.flags & DEEP) {
        float close = 0.0f;
        for (uint k = 0; k < all; k++) close = max(close, z.read(first + uint2(k % ss, k / ss)));
        deep[row * scene.w + at.x] = close * 20.0f;
    }
    if (scene.flags & GLOWING) {
        float own = 0.0f, shut = 0.0f;
        for (uint k = 0; k < all; k++) {
            uint id = vis.read(first + uint2(k % ss, k / ss)).x;
            if (id != NONE) own += (mats[tris[id].mat & 0xFFFFFF].flags & GLOW ? 1.0f : 0.36f) / n;
            if (scene.flags & CLEAR) shut += glow.read(first + uint2(k % ss, k / ss)).w / n;
        }
        own = max(own, min(shut, 1.0f));
        kept[row * scene.w + at.x] = uchar(own * 255.0f);
    }
    if (scene.flags & BEAMS) {
        float nx = (float(at.x) + 0.5f) / float(scene.w) * 2.0f - 1.0f, ny = 1.0f - (float(row) + 0.5f) / float(scene.h) * 2.0f;
        float3 eye = scene.eye, d = float3(scene.fwd) + float3(scene.right) * (nx * scene.aspect / scene.f) + float3(scene.up) * (ny / scene.f), glow = 0.0f;
        float2 ends = min(0.05f / max(float2(z.read(first), z.read(first + (ss - 1))), 1e-9f), 1e4f);
        for (uint i = 0; i < scene.lamps; i++) {
            float k = abs(ends.x - ends.y) < ends.x * 0.05f ? beam(lamps[i], eye, d, ends.x) : (beam(lamps[i], eye, d, ends.x) + beam(lamps[i], eye, d, ends.y)) * 0.5f;
            glow += float3(lamps[i].c) * k;
        }
        float top = max(max(glow.x, glow.y), glow.z);
        if (top > 0.0f) {
            float a = acc.w / n;
            acc.w = (a + (1.0f - a) * min(top, 1.0f)) * n;
            acc.xyz += glow * n;
        }
    }
    float a = acc.w / n;
    uchar4 o = 0;
    if (a > 0.0f) {
        uint3 i = uint3(sqrt(clamp(acc.xyz / n / a * 0.25f, 0.0f, 1.0f)) * 16384.0f + 0.5f);
        o = uchar4(table[i.x], table[i.y], table[i.z], uchar(a * 255.0f + 0.5f));
    }
    out[row * scene.w + at.x] = o;
}

kernel void shine_out(ALL_BUFFERS, texture2d<uint, access::read> vis [[texture(0)]], texture2d<float, access::read> px [[texture(1)]], texture2d<float, access::read> glow [[texture(2)]], device packed_float3 *halo [[buffer(16)]], uint2 at [[thread_position_in_grid]]) {
    uint ss = scene.ss, side = 8 * ss;
    float each = 1.0f / float(ss * ss) / 64.0f;
    float3 sum = 0.0f;
    uint2 end = uint2(scene.bw, scene.tall * ss);
    for (uint y = at.y * side; y < min((at.y + 1) * side, end.y); y++) {
        for (uint x = at.x * side; x < min((at.x + 1) * side, end.x); x++) {
            uint2 o = uint2(x, y);
            if (scene.flags & CLEAR) sum += glow.read(o).xyz * each;
            uint id = vis.read(o).x;
            if (id == NONE) continue;
            const device Mat &m = mats[tris[id].mat & 0xFFFFFF];
            if (m.flags & GLOW) sum += px.read(o / ss * ss).xyz * (things[tris[id].who].loud * (m.flags & SCREEN ? 0.2f : m.flags & TEX ? 0.3f : 1.0f) * each);
        }
    }
    halo[(at.y + scene.from / 8) * scene.halo + at.x] = sum;
}
