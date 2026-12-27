use super::*;

pub(super) const OFF: f32 = 0.25;

#[derive(Clone)]
pub(super) struct Grain {
    kind: String,
    size: [f32; 3],
    full: usize,
    tube: f32,
    arc: f32,
    now: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Reel {
    pub tall: f32,
    pub fps: f64,
    pub long: f64,
}

impl Grain {
    pub fn of(kind: &str, size: [f32; 3], full: usize, tube: f32, arc: f32) -> Option<Grain> {
        let round = matches!(kind, "sphere" | "capsule" | "torus" | "cylinder" | "cone");
        round.then(|| Grain { kind: kind.to_string(), size, full, tube, arc, now: full })
    }

    fn mesh(&self, n: usize) -> Option<Mesh> {
        if self.kind == "capsule" && n < self.full { Some(pill(self.size, n)) } else { shape(&self.kind, self.size, n, self.tube, 0.0, self.arc).ok() }
    }

    pub fn same(&self, m: &Mesh) -> bool {
        self.mesh(self.full).is_some_and(|x| x.pos == m.pos && x.nor == m.nor && x.uv == m.uv && x.tri == m.tri && x.tri_mat == m.tri_mat)
    }
}

pub(super) fn sides(radius: f32, full: usize) -> usize {
    let off = OFF / 2.0;
    if !radius.is_finite() {
        return full;
    }
    let n = if radius <= off { 8.0 } else { std::f32::consts::PI / (1.0 - off / radius).clamp(-1.0, 1.0).acos() };
    ((n / 4.0).ceil().min(1e6) as usize * 4).max(8).min(full)
}

pub(super) fn pill(size: [f32; 3], n: usize) -> Mesh {
    let [w, h, d] = size.map(|v| v / 2.0);
    let r = w.min(h);
    let straight = 2.0 * (h - r);
    let bow = std::f32::consts::FRAC_PI_2;
    let whole = straight + 2.0 * bow * r;
    let steps = n.div_ceil(4).max(2);
    let rows: Vec<(f32, f32)> = (0..=steps).map(|i| (i as f32 / steps as f32 * bow, h - r)).chain((0..=steps).map(|i| (bow + i as f32 / steps as f32 * bow, r - h))).collect();
    let mut m = Mesh { pos: vec![], nor: vec![], uv: vec![], tri: vec![], mats: vec![Mat::plain([0.8, 0.8, 0.8])], tri_mat: vec![] };
    for (i, (b, y)) in rows.iter().enumerate() {
        let v = (b * r + if i > steps { straight } else { 0.0 }) / whole;
        for j in 0..=n {
            let u = j as f32 / n as f32;
            let (s, c) = (u * std::f32::consts::TAU).sin_cos();
            let (wide, up) = b.sin_cos();
            m.pos.push([-s * wide * w, y + r * up, -c * wide * d]);
            m.nor.push(norm([-s * wide, up, -c * wide]));
            m.uv.push([u, v]);
        }
    }
    let k = n as u32 + 1;
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..n as u32 {
            let a = i * k + j;
            m.tri.push([a, a + k, a + 1]);
            m.tri.push([a + 1, a + k, a + k + 1]);
        }
    }
    m.tri_mat = vec![0; m.tri.len()];
    m
}

fn lean(half: [V3; 3], v: &View, way: V3) -> f32 {
    let far = norm(way);
    let right = norm(cross(far, v.up));
    let up = cross(right, far);
    let (mut xx, mut yy, mut xy) = (0.0f32, 0.0f32, 0.0f32);
    for h in half {
        let (x, y) = (dot(h, right), dot(h, up));
        (xx, yy, xy) = (xx + x * x, yy + y * y, xy + x * y);
    }
    let (mid, off) = ((xx + yy) / 2.0, (((xx - yy) / 2.0).powi(2) + xy * xy).sqrt());
    let (a, b) = ((mid + off).sqrt(), (mid - off).max(0.0).sqrt());
    let round = 3.0 * (a + b) - ((3.0 * a + b) * (a + 3.0 * b)).sqrt();
    let most = half.iter().map(|h| dot(*h, *h).sqrt()).fold(0.0, f32::max);
    if round > 0.0 && most > 0.0 { (2.0 * a * b / round / most).clamp(0.001, 1.0) } else { 1.0 }
}

pub(super) fn seen(v: &View, tall: f32, c: V3, r: f32, bound: f32) -> f32 {
    let d = sub(c, v.eye);
    let z = dot(d, v.fwd);
    let open = [(v.right, v.aspect / v.f), (v.up, 1.0 / v.f)];
    if z < -bound || open.iter().any(|(way, k)| dot(d, *way).abs() - bound * (1.0 + k * k).sqrt() > z.max(0.0) * k) {
        return 0.0;
    }
    let near = z - bound;
    if near <= 0.05 {
        return f32::INFINITY;
    }
    r * v.f * tall / 2.0 / near * (dot(d, d).sqrt() / z).max(1.0)
}

impl World {
    pub(super) fn grained(&mut self) {
        let Some(reel) = self.reel else { return };
        let glass = if self.things.iter().any(|th| th.glass.is_some() || th.live.is_some()) { 2.0 } else { 1.0 };
        let frames = ((reel.long * reel.fps).round() as usize).max(1);
        let mut most = vec![0.0f32; self.things.len()];
        let mut open: Vec<usize> = (0..self.things.len()).filter(|i| self.things[*i].grain.is_some() && self.things[*i].glass.is_none()).collect();
        if open.is_empty() {
            return;
        }
        let few = frames.min(12);
        let first: Vec<usize> = (0..few).map(|i| i * frames / few).collect();
        let room = first.iter().map(|i| self.span(*i as f64 / reel.fps)).fold((f32::MAX, 0.0f32), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        for list in [first, (0..frames).collect()] {
            let found = list.into_par_iter().map(|i| self.largest(i as f64 / reel.fps, &reel, &open, room)).reduce(|| vec![0.0; open.len()], |mut a, b| {
                a.iter_mut().zip(b).for_each(|(a, b)| *a = a.max(b));
                a
            });
            open.iter().zip(found).for_each(|(i, v)| most[*i] = v * glass);
            open.retain(|i| self.things[*i].grain.as_ref().is_some_and(|g| sides(most[*i], g.full) < g.full));
            if open.is_empty() {
                break;
            }
        }
        for (th, most) in self.things.iter_mut().zip(most) {
            let Some(g) = th.grain.as_mut().filter(|_| th.glass.is_none()) else { continue };
            let n = sides(most, g.full);
            if n == g.now {
                continue;
            }
            g.now = n;
            if let Some((kind, detail, _)) = th.remake.as_mut() {
                (*kind, *detail) = (if n < g.full { "pill" } else { "capsule" }.to_string(), n);
            } else if let Some(m) = g.mesh(n) {
                th.mesh = Mesh { mats: std::mem::take(&mut th.mesh.mats), ..m };
            }
        }
    }

    fn stood(&self, who: usize, t: f64) -> ([V3; 3], V3) {
        let (a, o) = self.seat(who, t);
        (a.map(|a| a.map(|x| x as f32)), o.map(|x| x as f32))
    }

    fn span(&self, t: f64) -> (f32, f32) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for i in (0..self.things.len()).filter(|i| !self.things[*i].ground && self.things[*i].emit.is_none()) {
            let (a, o) = self.stood(i, t);
            for k in 0..8 {
                let p = (0..3).fold(o, |p, c| add(p, mul(a[c], if k >> c & 1 == 0 { self.bulk[i].0[c] } else { self.bulk[i].1[c] })));
                (lo, hi) = ([0, 1, 2].map(|c| lo[c].min(p[c])), [0, 1, 2].map(|c| hi[c].max(p[c])));
            }
        }
        let wide = sub(hi, lo);
        (lo[1], dot(wide, wide).sqrt())
    }

    fn largest(&self, t: f64, reel: &Reel, open: &[usize], (low, span): (f32, f32)) -> Vec<f32> {
        let v = self.view(t, (reel.tall * self.wide).round() as usize, reel.tall as usize);
        let fades = self.fades(t);
        let sun = self.air(t).0.sun;
        let grounds: Vec<f32> = (0..self.things.len()).filter(|i| self.things[*i].ground).map(|i| self.stood(i, t).1[1]).chain(self.floor).collect();
        let low = grounds.iter().copied().fold(low, f32::min);
        let lamps: Vec<(V3, f32)> = self.lamps.iter().filter(|l| l.cone.is_some() && l.show.is_none_or(|(a, b)| t >= a && t < b)).map(|l| {
            let p = l.inside.iter().fold([0, 1, 2].map(|i| l.pos[i].at(t)), |p, g| {
                let [pos, turn, sc] = self.group(*g, t);
                add(turned([p[0] * sc[0], p[1] * sc[1], p[2] * sc[2]], turn), pos)
            });
            (p, l.reach.at(t).max(0.01))
        }).collect();
        open.iter().map(|i| {
            let i = *i;
            let th = &self.things[i];
            let Some(g) = th.grain.as_ref().filter(|_| fades[i] > 0.0) else { return 0.0 };
            let (a, o) = &self.stood(i, t);
            let (from, to) = &self.bulk[i];
            let half = [0, 1, 2].map(|c| (to[c] - from[c]) / 2.0 * dot(a[c], a[c]).sqrt());
            let c = (0..3).fold(*o, |p, k| add(p, mul(a[k], (from[k] + to[k]) / 2.0)));
            let r = if g.kind == "sphere" { half[0].max(half[1]).max(half[2]) } else { half[0].max(half[2]) };
            let bound = dot(half, half).sqrt();
            let faint = g.kind == "sphere" && fades[i] < 1.0;
            let shown = |c: V3, up: f32| {
                let wide = seen(&v, reel.tall, c, r, bound);
                if !faint || wide == 0.0 || wide.is_infinite() {
                    return wide;
                }
                let axes = [0, 1, 2].map(|k| mul([a[k][0], a[k][1] * up, a[k][2]], (to[k] - from[k]) / 2.0));
                wide * fades[i] * lean(axes, &v, sub(c, v.eye))
            };
            let mut most = shown(c, 1.0);
            for y in &grounds {
                most = most.max(shown([c[0], 2.0 * y - c[1], c[2]], -1.0));
            }
            if faint || !self.shadows || !th.shadow {
                return most;
            }
            let mut thrown = |way: V3, long: f32, grow: &dyn Fn(f32) -> f32| {
                let long = if way[1] < -1e-3 { long.min(((c[1] - low).max(0.0) + bound) / -way[1]) } else { long };
                let slant = 1.0 / way[1].abs().max(0.2);
                for k in 0..=16 {
                    let s = long * k as f32 / 16.0;
                    let big = grow(s);
                    most = most.max(seen(&v, reel.tall, add(c, mul(way, s)), r * big * slant, bound * big + long / 32.0));
                }
            };
            thrown(mul(sun, -1.0), span + bound, &|_| 1.0);
            for (p, reach) in &lamps {
                let d = sub(c, *p);
                let far = dot(d, d).sqrt();
                if far - bound < *reach {
                    thrown(mul(d, 1.0 / far.max(1e-4)), (reach - far).max(0.0), &|s| (far + s) / (far - bound).max(1e-3));
                }
            }
            most
        }).collect()
    }
}
