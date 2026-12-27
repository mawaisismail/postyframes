use super::*;
use crate::scenery::Dice;
use std::sync::{Arc, Mutex, OnceLock, Weak};

const MOST: f32 = 60_000.0;
const ALL: f32 = 200_000.0;
const LEAST: f32 = 2.0;
const FULL: f32 = 5.0;
const ALIKE: f32 = 1.5;
const FAINT: f32 = 0.25;
const SHADES: [f32; 4] = [0.72, 0.84, 0.95, 1.06];
const SHAPES: [&str; 11] = ["sphere", "box", "cylinder", "capsule", "cone", "torus", "wedge", "pyramid", "body", "lathe", "pipe"];

pub(super) struct Coat {
    pub mesh: Mesh,
    pub skin: usize,
    pub points: usize,
}

pub(super) struct Fur {
    long: f32,
    tones: Vec<V3>,
    lie: V3,
    top: V3,
    side: bool,
    bare: Vec<[f32; 4]>,
    thick: f32,
    seed: u32,
    first: usize,
    gap: f32,
    wide: f32,
    tell: f32,
    pub small: Option<(f32, f64)>,
    pub thin: bool,
    made: OnceLock<Arc<Coat>>,
}

#[derive(Clone, Copy)]
pub(super) struct Seat {
    p: [V3; 3],
    n: [V3; 3],
    at: V3,
}

fn sum(m: &[V3; 3], v: V3) -> V3 {
    [0, 1, 2].map(|c| m[0][c] * v[0] + m[1][c] * v[1] + m[2][c] * v[2])
}

impl Seat {
    pub fn place(&self, p: V3) -> V3 {
        add(sum(&self.p, p), self.at)
    }

    pub fn way(&self, n: V3) -> V3 {
        norm(sum(&self.n, n))
    }
}

static COATS: Mutex<Vec<(u64, Weak<Coat>)>> = Mutex::new(Vec::new());

fn area(m: &Mesh, t: &[u32; 3]) -> f32 {
    let [a, b, c] = t.map(|k| m.pos[k as usize]);
    let x = cross(sub(b, a), sub(c, a));
    dot(x, x).sqrt() / 2.0
}

fn beside(lie: V3, up: V3) -> (V3, bool) {
    let up = up.map(|v| (v * 8.0).round() / 8.0);
    let flat = |v: V3| sub(v, mul(lie, dot(v, lie)));
    let top = flat(up);
    let side = dot(top, top) > 0.3;
    (norm(if side { top } else { flat(if lie[2].abs() < 0.7 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }) }), side)
}

fn hidden(bare: &[[f32; 4]], p: V3) -> f32 {
    bare.iter().map(|b| { let d = sub(p, [b[0], b[1], b[2]]); dot(d, d).sqrt() - b[3] }).fold(f32::MAX, f32::min)
}

impl Fur {
    pub fn read<'a>(g: &impl Fn(&str) -> Option<&'a str>, kind: &str, still: bool, mesh: &mut Mesh) -> Result<Option<Fur>, String> {
        let Some(v) = g("fur") else { return Ok(None) };
        if !SHAPES.contains(&kind) {
            return Err(format!("fur grows on a closed body: {}. shape=\"{kind}\" is none", SHAPES.join(", ")));
        }
        if let Some(k) = ["glass", "texture", "surface", "glow", "metal", "opacity", "sway", "flat", "oneside", "thin", "night", "air", "soft", "mirror"].into_iter().find(|k| g(k).is_some_and(|v| !(*k == "opacity" && v.contains('{')))) {
            return Err(format!("{k} and fur do not go together yet. Leave one out, or put the part with {k} beside it in the same <group>"));
        }
        if !still {
            return Err("fur needs a size of plain numbers. To let it grow use scale=\"{…}\"".into());
        }
        if g("color").is_some_and(|c| c.contains('{')) {
            return Err("fur needs a color that stays, and tones for the hairs".into());
        }
        if kind == "torus" && g("arc").is_some() {
            return Err("fur needs a closed ring. Leave arc out".into());
        }
        if kind == "lathe" {
            let ends: Vec<f32> = g("profile").unwrap_or("").split(',').filter_map(|x| x.split_whitespace().next()?.parse().ok()).collect();
            if [ends.first(), ends.last()].iter().any(|r| r.is_some_and(|r| *r > 1e-4)) {
                return Err("fur needs a lathe that is closed at both ends: begin and end its profile with radius 0, like profile=\"0 0, 0.4 0.2, 0 1\"".into());
            }
        }
        let (lo, hi) = mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let most = [0, 1, 2].map(|i| hi[i] - lo[i]).into_iter().fold(0.0, f32::max);
        let long = v.trim().parse::<f32>().ok().filter(|v| *v > 0.0 && *v <= most * 0.5).ok_or(format!("fur=\"{v}\" is how long the hairs are, in units: more than 0 and at most half of the shape, here {:.3}, like fur=\"{:.3}\"", most * 0.5, most * 0.05))?;
        let numbers = |v: &str| -> Option<Vec<f32>> { v.split_whitespace().map(|x| x.parse::<f32>().ok().filter(|x| x.is_finite())).collect() };
        let lie = g("lie").map_or(Ok([0.0, -1.0, 0.0]), |v| numbers(v).and_then(|x| <[f32; 3]>::try_from(x).ok()).filter(|x| dot(*x, *x) > 1e-9).ok_or(format!("lie=\"{v}\" is where the hairs are combed to, three numbers like lie=\"0 -1 -0.2\"")))?;
        let bare = g("bare").map_or(Ok(vec![]), |v| v.split(',').map(|b| {
            let ball = numbers(b).and_then(|x| <[f32; 4]>::try_from(x).ok()).filter(|x| x[3] > 0.0).ok_or(format!("bare=\"{}\" is a place without hair: x y z in the shape's own units, then how far it reaches, like bare=\"0.09 0.07 0.165 0.05\"", b.trim()))?;
            let touched = mesh.tri.iter().any(|t| gap(t.map(|k| mesh.pos[k as usize]), [ball[0], ball[1], ball[2]]) < ball[3]);
            if touched { Ok(ball) } else { Err(format!("bare=\"{}\" touches no skin. The shape goes from {:.2} {:.2} {:.2} to {:.2} {:.2} {:.2}, and the numbers are in its own units, before pos and turn", b.trim(), lo[0], lo[1], lo[2], hi[0], hi[1], hi[2])) }
        }).collect::<Result<Vec<_>, _>>())?;
        let one = |k: &str, lo: f32, hi: f32, how: &str| g(k).map_or(Ok(1.0), |v| v.trim().parse::<f32>().ok().filter(|x| (lo..=hi).contains(x)).ok_or(format!("{k}=\"{v}\" is {how}")));
        let thick = one("thick", 0.3, 3.0, "how close the hairs stand, from 0.3 to 3, and 1 is usual")?;
        let seed = one("seed", -1e6, 1e6, "a number, and another one spreads the hairs another way")?;
        let skin = mesh.mats[0].clone();
        let (top, side) = beside(norm(lie), [0.0; 3]);
        let tones = g("tones").map_or(Ok(vec![skin.color]), |v| v.split_whitespace().map(|c| colour(c).map_err(|m| format!("tones: {m}"))).collect::<Result<Vec<_>, _>>())?;
        if tones.is_empty() {
            return Err("tones is a list of colours, like tones=\"#dcc19a #cfae84\"".into());
        }
        let first = mesh.mats.len();
        mesh.mats.extend((0..=tones.len() * SHADES.len()).map(|_| skin.clone()));
        Ok(Some(Fur { long, tones, lie: norm(lie), top, side, bare, thick, seed: (seed * 7919.0) as i64 as u32, first, gap: 0.0, wide: 0.0, tell: 1.0, small: None, thin: false, made: OnceLock::new() }))
    }

    fn spec(&self, skin: &Mesh) -> u64 {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash, Hasher};
        let mut h = BuildHasherDefault::<DefaultHasher>::default().build_hasher();
        let bits = |v: &[f32], h: &mut DefaultHasher| v.iter().for_each(|x| x.to_bits().hash(h));
        skin.pos.iter().chain(&skin.nor).for_each(|p| bits(p, &mut h));
        (&skin.tri, &skin.tri_mat).hash(&mut h);
        self.bare.iter().for_each(|b| bits(b, &mut h));
        bits(&[self.long, self.thick, self.lie[0], self.lie[1], self.lie[2], self.top[0], self.top[1], self.top[2]], &mut h);
        (self.tones.len(), self.seed, self.first, self.side).hash(&mut h);
        h.finish()
    }

    pub fn coat(&self, skin: &Mesh) -> &Coat {
        self.made.get_or_init(|| {
            let key = crate::film::hash(&[self.spec(skin).to_le_bytes(), ((self.gap.to_bits() as u64) << 32 | self.wide.to_bits() as u64).to_le_bytes(), (self.tell.to_bits() as u64).to_le_bytes()].concat());
            let find = |all: &Vec<(u64, Weak<Coat>)>| all.iter().find(|c| c.0 == key).and_then(|c| c.1.upgrade());
            if let Some(c) = COATS.lock().ok().and_then(|all| find(&all)) {
                return c;
            }
            let made = Arc::new(self.grow(skin));
            let Ok(mut all) = COATS.lock() else { return made };
            if let Some(c) = find(&all) {
                return c;
            }
            all.retain(|c| c.1.strong_count() > 0);
            all.push((key, Arc::downgrade(&made)));
            made
        })
    }

    pub fn weight(&self, skin: &Mesh) -> usize {
        let hairs = self.count(skin) as usize;
        hairs * (4 * 32 + 2 * 14) + skin.pos.len() * 32 + skin.tri.len() * 14
    }

    fn count(&self, skin: &Mesh) -> f32 {
        skin.tri.iter().map(|t| area(skin, t)).sum::<f32>() / (self.gap * self.gap).max(1e-12)
    }

    fn colours(&self, mats: &mut [Mat]) {
        let k = |v: f32| 0.92 + (v - 0.92) * self.tell;
        let mean = mul(self.tones.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / self.tones.len() as f32);
        let tones = self.tones.iter().flat_map(|t| SHADES.map(|s| mul(add(mean, mul(sub(*t, mean), 0.5 + 0.5 * self.tell)), k(s))));
        for (m, c) in mats[self.first..].iter_mut().zip(std::iter::once(mul(mean, k(0.74))).chain(tones)) {
            m.color = c.map(|v| v.min(1.0));
        }
    }

    fn set(&mut self, wide: f32) {
        self.wide = wide;
        self.gap = (wide * self.long * 0.27 / self.thick).sqrt();
    }

    fn usual(&self, skin: &Mesh) -> f32 {
        let all = skin.tri.iter().map(|t| area(skin, t)).sum::<f32>();
        (self.long * 0.14).min(all.sqrt() * 0.01)
    }

    fn flow(&self, n: V3) -> (V3, f32) {
        let k = dot(n, self.lie);
        let plain = norm(sub(self.lie, mul(n, k)));
        let round = sub(self.lie, mul(add(n, self.top), k / (1.0 + dot(n, self.top)).max(1e-4)));
        let steep = if self.side { smooth(0.12, 0.56, k.abs()) } else { smooth(0.5, 0.9, k.abs()) };
        let way = add(mul(plain, 1.0 - steep), mul(round, steep));
        (norm(way), dot(way, way).sqrt())
    }

    fn grow(&self, from: &Mesh) -> Coat {
        let mut m = Mesh { mats: vec![], uv: vec![], tri: vec![], tri_mat: vec![], pos: from.pos.clone(), nor: from.nor.clone() };
        let under = self.first as u16;
        let mut open: Vec<([u32; 3], u16, u8)> = from.tri.iter().enumerate().rev().map(|(i, t)| (*t, from.tri_mat.get(i).copied().unwrap_or(0), 0)).collect();
        while let Some((t, mat, deep)) = open.pop() {
            let p = t.map(|k| m.pos[k as usize]);
            let far = p.map(|p| hidden(&self.bare, p));
            let edge = (0..3).map(|i| { let d = sub(p[i], p[(i + 1) % 3]); dot(d, d).sqrt() }).fold(0.0, f32::max);
            let least = self.bare.iter().map(|b| b[3]).fold(f32::MAX, f32::min);
            if deep < 5 && edge > least * 0.2 && !self.bare.is_empty() && self.bare.iter().any(|b| gap(p, [b[0], b[1], b[2]]) < b[3]) && far.iter().any(|f| *f > 0.0) {
                let q = [0, 1, 2].map(|i| {
                    let (a, b) = (t[i] as usize, t[(i + 1) % 3] as usize);
                    m.pos.push(mul(add(m.pos[a], m.pos[b]), 0.5));
                    m.nor.push(norm(add(m.nor[a], m.nor[b])));
                    m.pos.len() as u32 - 1
                });
                open.extend([[t[0], q[0], q[2]], [q[0], t[1], q[1]], [q[2], q[1], t[2]], q].map(|t| (t, mat, deep + 1)));
                continue;
            }
            m.tri.push(t);
            m.tri_mat.push(if far.iter().sum::<f32>() > 0.0 { under } else { mat });
        }
        let (skin, points) = (m.tri.len(), m.pos.len());
        let mut dice = Dice(self.seed ^ 0x5bd1_e995);
        let (mut due, mut k) = (dice.next(), 0u32);
        let patch = 1.0 / (self.long * 5.0);
        for i in 0..skin {
            let t = m.tri[i].map(|k| k as usize);
            due += area(&m, &m.tri[i]) / (self.gap * self.gap);
            while due >= 1.0 {
                due -= 1.0;
                k += 1;
                let [mut u, mut v] = [0.754_877_666_246_693, 0.569_840_290_998_053].map(|step| ((k as f64 * step).fract() as f32 + dice.next() * 0.12).min(1.0));
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                let mix = |a: V3, b: V3, c: V3| add(add(mul(a, 1.0 - u - v), mul(b, u)), mul(c, v));
                let root = mix(m.pos[t[0]], m.pos[t[1]], m.pos[t[2]]);
                let n = norm(mix(m.nor[t[0]], m.nor[t[1]], m.nor[t[2]]));
                let [r0, r1, r2, r3, r4] = [0; 5].map(|_| dice.side());
                let free = hidden(&self.bare, root);
                if free <= 0.0 {
                    continue;
                }
                let (comb, calm) = self.flow(n);
                let long = self.long * (0.82 + 0.26 * r0) * (0.6 + 0.4 * smooth(0.0, 0.8, calm)) * if self.bare.is_empty() { 1.0 } else { 0.35 + 0.65 * smooth(0.0, self.long * 1.5, free) };
                let across = cross(n, comb);
                let q = root.map(|v| v * patch);
                let bend = noise([q[0], q[1] + 7.0, q[2]]) * 0.55 + r1 * 0.3;
                let way = norm(add(comb, mul(across, bend)));
                let up = 0.55 + 0.2 * r2;
                let (low, high) = (norm(add(way, mul(n, up * 1.5))), norm(add(way, mul(n, up * 0.55))));
                let mid = add(root, mul(low, long * 0.45));
                let tip = add(mid, mul(high, long * 0.6));
                let side = norm(add(cross(n, way), mul(n, r3 * 0.35)));
                let half = self.wide * (0.5 + 0.12 * r4);
                let tone = noise([q[0] * 0.5 + 30.0, q[1] * 0.5, q[2] * 0.5 + self.seed as f32 % 97.0]) * 0.8 + 0.5 + dice.side() * 0.14 * (0.4 + 0.6 * self.tell);
                let tone = (tone.clamp(0.0, 0.999) * self.tones.len() as f32) as usize;
                let light = 1 + (dice.next() * 1.999) as usize;
                let from = m.pos.len() as u32;
                let lean = norm(add(n, mul(way, 0.25)));
                for (p, n) in [(sub(root, mul(n, self.gap * 0.3)), n), (add(mid, mul(side, half)), n), (sub(mid, mul(side, half)), n), (tip, lean)] {
                    m.pos.push(p);
                    m.nor.push(n);
                }
                m.tri.extend([[from, from + 1, from + 2], [from + 1, from + 3, from + 2]]);
                let mat = self.first + 1 + tone * SHADES.len();
                m.tri_mat.extend([(mat + light) as u16, (mat + light + 1) as u16]);
            }
        }
        m.pos.shrink_to_fit();
        m.nor.shrink_to_fit();
        m.tri.shrink_to_fit();
        m.tri_mat.shrink_to_fit();
        Coat { mesh: m, skin, points }
    }
}

fn gap(t: [V3; 3], p: V3) -> f32 {
    let (a, b, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let (aa, ab, bb, da, db) = (dot(a, a), dot(a, b), dot(b, b), dot(d, a), dot(d, b));
    let whole = aa * bb - ab * ab;
    let (u, v) = if whole > 1e-20 { ((bb * da - ab * db) / whole, (aa * db - ab * da) / whole) } else { (-1.0, -1.0) };
    let off = |q: V3| { let d = sub(p, q); dot(d, d).sqrt() };
    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
        return off(add(t[0], add(mul(a, u), mul(b, v))));
    }
    (0..3).map(|i| {
        let (s, e) = (t[i], sub(t[(i + 1) % 3], t[i]));
        off(add(s, mul(e, (dot(sub(p, s), e) / dot(e, e).max(1e-20)).clamp(0.0, 1.0))))
    }).fold(f32::MAX, f32::min)
}

impl World {
    pub(super) fn seated(&self, who: usize, t: f64, at: &[([V3; 3], Spin)]) -> Seat {
        let th = &self.things[who];
        let [pos, turn, sc] = [&th.pos, &th.turn, &th.scale].map(|v| [0, 1, 2].map(|i| v[i].at(t)));
        let unit = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let times = |a: V3, b: V3| [a[0] * b[0], a[1] * b[1], a[2] * b[2]];
        let spin = Spin::new(turn);
        let mut s = Seat { p: unit.map(|v| spin.turn(times(v, sc))), n: unit.map(|v| spin.turn(times(v, sc.map(over)))), at: pos };
        let placed = th.inside.iter().any(|k| self.groups[*k].scenery);
        for g in &th.inside {
            let ([pos, _, sc], spin) = at[*g];
            let inv = sc.map(|v| over(if placed { v.abs() } else { v }));
            s.p = s.p.map(|v| spin.turn(times(v, sc)));
            s.n = s.n.map(|v| spin.turn(times(v, inv)));
            s.at = add(spin.turn(times(s.at, sc)), pos);
        }
        s
    }

    pub(super) fn furred(&mut self) {
        let who: Vec<usize> = (0..self.things.len()).filter(|k| self.things[*k].fur.is_some()).collect();
        if who.is_empty() {
            return;
        }
        let at = self.poses(0.0);
        for k in &who {
            let seat = self.seated(*k, 0.0, &at);
            if let Some(fur) = &mut self.things[*k].fur {
                (fur.top, fur.side) = beside(fur.lie, seat.p.map(|v| v[1] / dot(v, v).sqrt().max(1e-9)));
            }
        }
        let near = self.reel.map(|reel| self.sized(&who, &reel)).unwrap_or(vec![None; who.len()]);
        let specs: Vec<u64> = who.iter().map(|k| { let th = &self.things[*k]; th.fur.as_ref().map_or(0, |f| f.spec(&th.mesh)) }).collect();
        let mut order: Vec<usize> = (0..who.len()).filter(|i| near[*i].is_some()).collect();
        order.sort_by(|a, b| specs[*a].cmp(&specs[*b]).then(near[*a].map_or(0.0, |n| n.0).total_cmp(&near[*b].map_or(0.0, |n| n.0))));
        let mut near = near;
        let mut first: Option<(u64, f32)> = None;
        for i in order {
            let Some(n) = &mut near[i] else { continue };
            match first {
                Some((spec, px)) if spec == specs[i] && n.0 <= px * ALIKE => n.0 = px,
                _ => first = Some((specs[i], n.0)),
            }
        }
        let mut want = vec![];
        for (k, near) in who.iter().zip(&near) {
            let th = &mut self.things[*k];
            let (Some(fur), skin) = (&mut th.fur, &th.mesh) else { continue };
            fur.made = OnceLock::new();
            let usual = fur.usual(skin);
            let least = near.map_or(0.0, |n| LEAST / n.0);
            fur.set(usual.max(least));
            let many = fur.count(skin);
            fur.thin = many > MOST;
            fur.set(fur.wide * (many / MOST).max(1.0));
            want.push(fur.count(skin));
        }
        let over = want.iter().sum::<f32>() / ALL;
        for k in who.iter().filter(|_| over > 1.0) {
            if let Some(fur) = &mut self.things[*k].fur {
                fur.set(fur.wide * over);
                fur.thin = true;
            }
        }
        for (k, near) in who.iter().zip(&near) {
            let th = &mut self.things[*k];
            if let Some(fur) = &mut th.fur {
                fur.small = near.filter(|n| fur.wide * n.1 < LEAST * 0.6 || fur.wide > fur.long * 0.5).map(|n| (fur.long * n.1, n.2));
                fur.tell = near.map_or(1.0, |n| (fur.wide * n.0 / FULL).clamp(FAINT, 1.0));
                fur.colours(&mut th.mesh.mats);
            }
        }
    }

    fn sized(&self, who: &[usize], reel: &grain::Reel) -> Vec<Option<(f32, f32, f64)>> {
        let frames = ((reel.long * reel.fps).round() as usize).max(1);
        let few = frames.min(48);
        let mut out: Vec<Option<(f32, f32, f64)>> = vec![None; who.len()];
        for t in (0..few).map(|i| (i * frames / few) as f64 / reel.fps) {
            let v = self.view(t, (reel.tall * self.wide).round() as usize, reel.tall as usize);
            let (fades, at) = (self.fades(t), self.poses(t));
            for (k, out) in who.iter().zip(&mut out).filter(|x| fades[*x.0] > 0.02) {
                let seat = self.seated(*k, t, &at);
                let (lo, hi) = self.bulk[*k];
                let c = seat.place(mul(add(lo, hi), 0.5));
                let axes = [0, 1, 2].map(|i| mul(seat.p[i], (hi[i] - lo[i]) / 2.0));
                let bound = axes.iter().map(|a| dot(*a, *a)).sum::<f32>().sqrt();
                let size = seat.p.iter().map(|a| dot(*a, *a).sqrt()).sum::<f32>() / 3.0;
                let px = grain::seen(&v, reel.tall, c, size, bound);
                if px > 0.0 && px.is_finite() {
                    *out = Some(out.map_or((px, px, t), |o| (o.0.max(px), o.1.min(px), if px < o.1 { t } else { o.2 })));
                }
            }
        }
        out
    }

    pub fn furs(&self) -> Vec<(String, Option<(f32, f64)>, bool)> {
        self.things.iter().enumerate().filter_map(|(k, th)| th.fur.as_ref().map(|f| (self.called(k), f.small, f.thin))).collect()
    }

    pub(super) fn plainly(&self) -> Result<(), String> {
        let furry = |k: &usize| self.things[*k].fur.is_some();
        if self.redone(&furry) {
            return Err("<morph> and <coat> do not work on a mesh with fur yet. Leave fur out, or change another part of the group".into());
        }
        if self.joins.iter().any(|j| j.who.iter().any(furry)) {
            return Err("join does not work on a mesh with fur yet: leave join or fur out".into());
        }
        Ok(())
    }

    pub(super) fn combed(&self, v: &Moved, eye: V3, mut draw: impl FnMut([usize; 2], [[u32; 3]; 2], [V3; 4])) {
        let (Some(seat), Some(fur)) = (&v.seat, &self.things[v.who].fur) else { return };
        let coat = fur.coat(&self.things[v.who].mesh);
        let m = &coat.mesh;
        for (k, p) in m.pos[coat.points..].chunks_exact(4).enumerate() {
            let from = coat.points + k * 4;
            let root = seat.place(p[0]);
            let to = sub(eye, root);
            if dot(seat.way(m.nor[from]), to) < -0.55 * dot(to, to).sqrt() {
                continue;
            }
            let at = coat.skin + k * 2;
            draw([at, at + 1], [m.tri[at], m.tri[at + 1]], [root, seat.place(p[1]), seat.place(p[2]), seat.place(p[3])]);
        }
    }

    pub(super) fn coated_points(&self, who: usize) -> usize {
        let th = &self.things[who];
        th.fur.as_ref().map_or(0, |f| f.coat(&th.mesh).points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(inside: &str) -> Result<World, String> {
        let closed: String = inside.split_inclusive("/>").map(|x| x.strip_suffix("/>").map_or(x.to_string(), |y| format!("{y}></{}>", y.rsplit('<').next().and_then(|z| z.split_whitespace().next()).unwrap_or("")))).collect();
        let page = scraper::Html::parse_fragment(&format!(r##"<world camera="0 1 4" look="0 0.5 0" light="day">{closed}</world>"##));
        let w = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        read(w, Path::new("."), 2.0, (320, 320, 10.0), &[])
    }

    const BALL: &str = r##"<mesh shape="sphere" size="1 0.9 0.8" pos="0 0.5 0" color="#f8e6c6" fur="0.05" tones="#dcc19a #cfae84" lie="0 -1 -0.1" bare="0.2 0.1 0.35 0.12"/>"##;

    fn coat(w: &World, who: usize) -> &Coat {
        w.things[who].fur.as_ref().unwrap().coat(&w.things[who].mesh)
    }

    #[test]
    fn hairs_stand_all_over_and_leave_the_bare_place_free() {
        let w = world(BALL).unwrap();
        let c = coat(&w, 0);
        let hairs: Vec<&[u32; 3]> = c.mesh.tri[c.skin..].iter().step_by(2).collect();
        assert!(hairs.len() > 3000, "{}", hairs.len());
        let roots: Vec<V3> = hairs.iter().map(|t| c.mesh.pos[t[0] as usize]).collect();
        assert!(roots.iter().all(|p| { let d = sub(*p, [0.2, 0.1, 0.35]); dot(d, d).sqrt() > 0.11 }));
        for way in around(60) {
            let near = roots.iter().filter(|p| dot(norm(**p), way) > 0.97).count();
            assert!(near > 15 || dot(way, norm([0.2, 0.1, 0.35])) > 0.8, "{way:?} {near}");
        }
        let bare = c.mesh.tri[..c.skin].iter().zip(&c.mesh.tri_mat).filter(|(_, m)| **m == 0).map(|(t, _)| area(&c.mesh, t)).sum::<f32>();
        assert!((0.03..0.06).contains(&bare), "{bare}");
    }

    #[test]
    fn hairs_never_stand_straight_up() {
        let w = world(&BALL.replace("0 -1 -0.1", "0 -1 0")).unwrap();
        let c = coat(&w, 0);
        for t in c.mesh.tri[c.skin..].iter().step_by(2) {
            let (root, tip) = (t[0] as usize, t[0] as usize + 3);
            let way = norm(sub(c.mesh.pos[tip], c.mesh.pos[root]));
            assert!(dot(way, c.mesh.nor[root]) < 0.8, "{way:?}");
        }
    }

    #[test]
    fn two_equal_animals_hold_one_coat_and_let_it_go() {
        let w = world(&format!("{BALL}<group pos=\"2 0 0\">{BALL}</group>{}", BALL.replace("fur=\"0.05\"", "fur=\"0.06\""))).unwrap();
        let [a, b, c] = [0, 1, 2].map(|k| { coat(&w, k); w.things[k].fur.as_ref().unwrap().made.get().unwrap().clone() });
        assert!(Arc::ptr_eq(&a, &b) && !Arc::ptr_eq(&a, &c));
        let mut other = w.things[0].mesh.clone();
        let fur = w.things[0].fur.as_ref().unwrap();
        other.tri_mat[0] += 1;
        assert!(fur.spec(&other) != fur.spec(&w.things[0].mesh));
        let weak = Arc::downgrade(&a);
        drop((a, b, c, w));
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn hairs_part_only_on_the_underside() {
        for turn in ["0 0 0", "0 70 0", "0 0 180", "90 0 0"] {
            let w = world(&BALL.replace("0 -1 -0.1", "-1 -0.2 0").replace("color=", &format!("turn=\"{turn}\" color="))).unwrap();
            let seat = w.seated(0, 0.0, &w.poses(0.0));
            let fur = w.things[0].fur.as_ref().unwrap();
            let mut least: f32 = 1.0;
            for i in 0..4000 {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 4000.0;
                let a = i as f32 * 2.399_963_2;
                let n = [(1.0 - y * y).sqrt() * a.cos(), y, (1.0 - y * y).sqrt() * a.sin()];
                let (way, calm) = fur.flow(n);
                assert!(dot(way, n).abs() < 1e-3 && (dot(way, way) - 1.0).abs() < 1e-3, "{n:?}");
                assert!(calm > 0.5 || seat.way(n)[1] < -0.5, "{turn}: the hairs part at {:?}, {calm}", seat.way(n));
                least = least.min(calm);
            }
            assert!(least < 0.3, "{turn}: {least}");
        }
    }

    #[test]
    fn a_crowd_with_too_many_hairs_is_coloured_by_the_width_it_is_drawn_with() {
        let many: String = (0..6).map(|i| BALL.replace("0 0.5 0", &format!("{} 0.5 0", i as f32 * 1.2 - 3.0)).replace("fur=\"0.05\"", &format!("fur=\"0.01{i}\" thick=\"3\""))).collect();
        let w = world(&many).unwrap();
        let sized = w.sized(&[0, 1, 2, 3, 4, 5], &w.reel.unwrap());
        let all: f32 = w.things.iter().map(|t| t.fur.as_ref().unwrap().count(&t.mesh)).sum();
        assert!(all < ALL * 1.01, "{all}");
        for (t, n) in w.things.iter().zip(sized) {
            let f = t.fur.as_ref().unwrap();
            assert!(f.thin && (f.tell - (f.wide * n.unwrap().0 / FULL).clamp(FAINT, 1.0)).abs() < 1e-4, "{} {}", f.tell, f.wide);
        }
    }

    #[test]
    fn large_seeds_spread_the_hairs_in_different_ways() {
        let seeds = [300_000, 900_000, -900_000].map(|k| world(&BALL.replace("fur=", &format!("seed=\"{k}\" fur="))).unwrap().things[0].fur.as_ref().unwrap().seed);
        assert!(seeds[0] != seeds[1] && seeds[1] != seeds[2] && seeds[0] != seeds[2], "{seeds:?}");
    }

    #[test]
    fn hairs_of_a_small_animal_are_two_pixels_wide_and_it_is_said() {
        for (scale, small) in [("1", false), ("0.1", true)] {
            let w = world(&BALL.replace("fur=", &format!("scale=\"{scale}\" fur="))).unwrap();
            let (px, _, _) = w.sized(&[0], &w.reel.unwrap())[0].unwrap();
            let f = w.things[0].fur.as_ref().unwrap();
            assert!(f.wide * px > LEAST - 0.01 && w.furs()[0].1.is_some() == small, "{scale}: {} px, {:?}", f.wide * px, w.furs());
        }
    }

    #[test]
    fn hairs_go_where_the_skin_goes() {
        let plain = r##"<group pos="{t} 0.2 0" turn="0 {t*50} 10" scale="{1 + t*0.3} 1 1.2"><group turn="{t*30} 0 0" scale="-1 1 1"><mesh shape="box" size="0.6 1 0.4" pos="0.1 {t*0.2} 0" turn="{t*20} 5 0" scale="1 {1 + t} 1" FUR/></group></group><mesh shape="box" size="0.6" pos="0 {2.5 + t*0.1} 0"/>"##;
        let [with, without] = [r#"fur="0.05""#, ""].map(|f| world(&plain.replace("FUR", f)).unwrap());
        for t in [0.0, 0.7, 1.9] {
            let seat = with.seated(0, t, &with.poses(t));
            let set = without.placed(t, &without.fades(t));
            let m = &without.things[0].mesh;
            for (l, tri) in set.of(|k| k == 0).zip(&m.tri) {
                for ((p, n), k) in l.p.iter().zip(l.n()).zip(tri) {
                    let (q, o) = (seat.place(m.pos[*k as usize]), seat.way(m.nor[*k as usize]));
                    assert!((0..3).all(|c| (p[c] - q[c]).abs() < 1e-4 && (n[c] - o[c]).abs() < 1e-3), "{t} {p:?} {q:?} {n:?} {o:?}");
                }
            }
            let all = with.placed(t, &with.fades(t));
            assert!(all.moved.iter().filter(|m| m.seat.is_some()).all(|m| m.p.is_empty() && m.n.is_empty()));
        }
    }

    #[test]
    fn hairs_stay_when_another_thing_is_coated_and_go_when_theirs_fades() {
        let hairs = |w: &World, t: f64| w.placed(t, &w.fades(t)).moved.iter().filter(|m| m.seat.is_some()).count();
        let w = world(&format!(r##"{BALL}<mesh id="pot" shape="box" pos="2 0 0"/><coat on="pot" color="#e8a33c" at="0.5s"/>"##)).unwrap();
        assert_eq!([0.1, 1.5].map(|t| hairs(&w, t)), [1, 1]);
        let w = world(&BALL.replace("fur=", r#"to="1s" fur="#)).unwrap();
        assert_eq!([0.1, 1.5].map(|t| hairs(&w, t)), [1, 0]);
    }

    #[test]
    fn hairs_at_the_outline_are_as_light_as_the_skin_there() {
        let film = |fur: &str| format!(r##"<mesh shape="sphere" size="2" pos="0 0.5 0" color="#c9a070" shine="0" {fur}/>"##);
        let ring = |inside: &str, from: f32, to: f32| {
            let px = world(inside).unwrap().frame(0.0, 320, 320);
            let all: Vec<f32> = (0..320 * 320).filter(|i| {
                let (x, y) = ((i % 320) as f32 - 159.5, (i / 320) as f32 - 159.5);
                (from..to).contains(&x.hypot(y)) && y < 0.0
            }).map(|i| px[i * 4] as f32).collect();
            let dark = all.iter().filter(|v| **v < 70.0).count() as f32 / all.len() as f32;
            (all.iter().sum::<f32>() / all.len() as f32, dark)
        };
        let [skin, hair] = [film(""), film(r#"fur="0.06""#)].map(|f| ring(&f, 118.0, 128.0));
        assert!(hair.0 > skin.0 * 0.75 && hair.1 < 0.03, "{skin:?} {hair:?}");
    }

    #[test]
    fn what_fur_cannot_do_is_said() {
        for (from, to, said) in [("shape=\"sphere\"", "shape=\"plane\"", "closed body"), ("color=", "glass color=", "glass and fur"), ("size=\"1 0.9 0.8\"", "size=\"{1+t}\"", "plain numbers"), ("0.2 0.1 0.35 0.12", "2 2 2 0.1", "touches no skin"), ("fur=\"0.05\"", "fur=\"3\"", "at most half"), ("fur=", "thick=\"9\" fur=", "from 0.3 to 3")] {
            let m = world(&BALL.replace(from, to)).err().unwrap_or_default();
            assert!(m.contains(said), "{to}: {m}");
        }
        let m = world(&format!(r##"{}<coat on="cat" color="#e8a33c" at="0.5s"/>"##, BALL.replace("fur=", "id=\"cat\" fur="))).err().unwrap_or_default();
        assert!(m.contains("do not work on a mesh with fur"), "{m}");
    }
}
