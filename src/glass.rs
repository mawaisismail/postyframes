use super::{V3, add, cross, dot, mul, norm, sub};
use std::collections::HashMap;

const DEEP: usize = 9;

pub struct Side {
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub who: u32,
}

struct Node {
    lo: V3,
    hi: V3,
    from: u32,
    count: u32,
}

pub struct Panes {
    sides: Vec<Side>,
    nodes: Vec<Node>,
    tiny: f32,
}

#[derive(Clone, Copy)]
pub struct Way {
    pub o: V3,
    pub d: V3,
    pub left: V3,
    pub kind: u32,
}

impl Way {
    pub fn between(w: &[Way; 4], x: f32, y: f32) -> Way {
        let mix = |k: fn(&Way) -> V3| [0, 1, 2].map(|c| (k(&w[0])[c] * (1.0 - x) + k(&w[1])[c] * x) * (1.0 - y) + (k(&w[2])[c] * (1.0 - x) + k(&w[3])[c] * x) * y);
        Way { o: mix(|w| w.o), d: norm(mix(|w| w.d)), left: mix(|w| w.left), kind: w[0].kind }
    }

    pub fn close(w: &[Way; 4]) -> bool {
        w[1..].iter().all(|v| v.kind == w[0].kind && dot(v.d, w[0].d) > 0.985)
    }
}

#[derive(Clone, Copy)]
pub struct Seen {
    pub way: Way,
    pub spot: Option<(f32, f32)>,
    pub shine: V3,
    pub pass: f32,
}

impl Seen {
    pub fn between(s: &[Seen; 4], x: f32, y: f32) -> Option<(f32, f32, V3, V3)> {
        let [Some(a), Some(b), Some(c), Some(d)] = s.map(|v| v.spot) else { return None };
        let far = |p: (f32, f32)| (p.0 - a.0).abs() + (p.1 - a.1).abs();
        if far(b).max(far(c)).max(far(d)) > 30.0 || (a.0 + d.0 - b.0 - c.0).abs() + (a.1 + d.1 - b.1 - c.1).abs() > 5.0 {
            return None;
        }
        let w = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
        let sum = |k: &dyn Fn(usize) -> f32| (0..4).map(|i| w[i] * k(i)).sum::<f32>();
        let spots = [a, b, c, d];
        Some((sum(&|i| spots[i].0), sum(&|i| spots[i].1), [0, 1, 2].map(|c| sum(&|i| s[i].way.left[c] * s[i].pass)), [0, 1, 2].map(|c| sum(&|i| s[i].shine[c]))))
    }
}

pub struct Kind {
    pub bend: f32,
    pub tint: V3,
    pub thick: f32,
}

impl Panes {
    pub fn new(mut sides: Vec<Side>) -> Panes {
        let mut nodes = vec![];
        let (lo, hi) = bounds(&sides);
        let size = sub(hi, lo);
        let tiny = size.iter().cloned().fold(0.0, f32::max) * 2e-5;
        apart(&mut sides, tiny);
        let (lo, hi) = bounds(&sides);
        let n = sides.len();
        nodes.push(Node { lo, hi, from: 0, count: n as u32 });
        let mut open = vec![0usize];
        while let Some(k) = open.pop() {
            let (from, count) = (nodes[k].from as usize, nodes[k].count as usize);
            if count <= 4 {
                continue;
            }
            let part = &mut sides[from..from + count];
            let mid = |s: &Side, c: usize| s.p[0][c] + s.p[1][c] + s.p[2][c];
            let spread = [0, 1, 2].map(|c| part.iter().map(|s| mid(s, c)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)))).map(|r| r.1 - r.0);
            let axis = if spread[0] >= spread[1] && spread[0] >= spread[2] { 0 } else if spread[1] >= spread[2] { 1 } else { 2 };
            let half = count / 2;
            part.select_nth_unstable_by(half, |a, b| mid(a, axis).total_cmp(&mid(b, axis)));
            let (a, b) = (bounds(&part[..half]), bounds(&part[half..]));
            let at = nodes.len();
            nodes.push(Node { lo: a.0, hi: a.1, from: from as u32, count: half as u32 });
            nodes.push(Node { lo: b.0, hi: b.1, from: (from + half) as u32, count: (count - half) as u32 });
            (nodes[k].from, nodes[k].count) = (at as u32, 0);
            open.extend([at, at + 1]);
        }
        Panes { sides, nodes, tiny }
    }

    pub fn flat(&self) -> (Vec<[f32; 4]>, Vec<[f32; 4]>, f32) {
        let four = |v: V3, k: u32| [v[0], v[1], v[2], f32::from_bits(k)];
        let sides = self.sides.iter().flat_map(|s| [four(s.p[0], s.who), four(s.p[1], 0), four(s.p[2], 0), four(s.n[0], 0), four(s.n[1], 0), four(s.n[2], 0)]).collect();
        let boxes = self.nodes.iter().flat_map(|n| [four(n.lo, n.from), four(n.hi, n.count)]).collect();
        (sides, boxes, self.tiny)
    }

    #[inline]
    fn meet(&self, o: V3, d: V3) -> Option<(f32, usize, f32, f32)> {
        let inv = d.map(|v| 1.0 / if v.abs() < 1e-12 { 1e-12 } else { v });
        let enter = |n: &Node| {
            let (mut a, mut b) = (0.0f32, f32::MAX);
            for c in 0..3 {
                let (x, y) = ((n.lo[c] - o[c]) * inv[c], (n.hi[c] - o[c]) * inv[c]);
                a = a.max(x.min(y));
                b = b.min(x.max(y));
            }
            if a <= b { a } else { f32::MAX }
        };
        let mut best: Option<(f32, usize, f32, f32)> = None;
        let mut far = f32::MAX;
        let mut stack = [0u32; 48];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let n = &self.nodes[stack[top] as usize];
            if n.count == 0 {
                let (a, b) = (enter(&self.nodes[n.from as usize]), enter(&self.nodes[n.from as usize + 1]));
                let (near, late) = if a <= b { ((a, n.from), (b, n.from + 1)) } else { ((b, n.from + 1), (a, n.from)) };
                for (t, k) in [late, near] {
                    if t < far && top < 48 {
                        stack[top] = k;
                        top += 1;
                    }
                }
                continue;
            }
            for k in n.from as usize..(n.from + n.count) as usize {
                let p = &self.sides[k].p;
                let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
                let q = cross(d, e2);
                let det = dot(e1, q);
                if det.abs() < 1e-14 {
                    continue;
                }
                let s = sub(o, p[0]);
                let u = dot(s, q) / det;
                if !(-1e-5..=1.00001).contains(&u) {
                    continue;
                }
                let r = cross(s, e1);
                let v = dot(d, r) / det;
                if v < -1e-5 || u + v > 1.00001 {
                    continue;
                }
                let t = dot(e2, r) / det;
                if t > self.tiny && t < far {
                    far = t;
                    best = Some((t, k, u, v));
                }
            }
        }
        best
    }

    pub fn through(&self, eye: V3, d: V3, kinds: &dyn Fn(u32) -> Kind, stop: &dyn Fn(V3, V3, f32) -> Option<f32>) -> Option<(Way, V3, V3, u32)> {
        let (mut o, mut d) = (eye, d);
        let mut inside: [(u32, f32, V3, f32); 6] = [(u32::MAX, 1.0, [1.0; 3], 1.0); 6];
        let mut depth = 0usize;
        let mut left = [1.0f32; 3];
        let mut first = None;
        let mut kind = 17u32;
        for turn in 0..DEEP {
            let Some((t, k, u, v)) = self.meet(o, d) else { break };
            if let Some(t) = if turn > 0 { stop(o, d, t) } else { None } {
                let (_, _, tint, thick) = inside[depth.max(1) - 1];
                if depth > 0 {
                    left = [0, 1, 2].map(|c| left[c] * tint[c].max(0.004).powf(t / thick));
                }
                o = add(o, mul(d, t * 0.98 - self.tiny));
                kind = kind.wrapping_mul(31).wrapping_add(3);
                break;
            }
            let s = &self.sides[k];
            let at = add(o, mul(d, t));
            if depth > 0 {
                let (_, _, tint, thick) = inside[depth - 1];
                left = [0, 1, 2].map(|c| left[c] * tint[c].max(0.004).powf(t / thick));
            }
            let w = 1.0 - u - v;
            let mut n = norm([0, 1, 2].map(|c| s.n[0][c] * w + s.n[1][c] * u + s.n[2][c] * v));
            let mut face = norm(cross(sub(s.p[1], s.p[0]), sub(s.p[2], s.p[0])));
            if dot(face, n) < 0.0 {
                face = mul(face, -1.0);
            }
            let entering = dot(face, d) < 0.0;
            if first.is_none() {
                first = Some((at, if entering { n } else { mul(n, -1.0) }, s.who));
            }
            if entering != (dot(n, d) < 0.0) {
                n = norm(sub(n, mul(d, dot(n, d) * 1.02)));
            }
            let now = if depth > 0 { inside[depth - 1].1 } else { 1.0 };
            let place = (0..depth).rposition(|i| inside[i].0 == s.who);
            let mut after = (inside, depth);
            if entering {
                if depth < 6 {
                    let g = kinds(s.who);
                    after.0[depth] = (s.who, g.bend, g.tint, g.thick);
                    after.1 += 1;
                }
            } else if let Some(i) = place {
                (i..depth - 1).for_each(|j| after.0[j] = after.0[j + 1]);
                after.1 -= 1;
            }
            let next = if after.1 > 0 { after.0[after.1 - 1].1 } else { 1.0 };
            let n = if entering { n } else { mul(n, -1.0) };
            let e = now / next;
            let c = -dot(n, d);
            let k2 = 1.0 - e * e * (1.0 - c * c);
            if k2 < 0.0 {
                d = norm(add(d, mul(n, 2.0 * c)));
                left = left.map(|v| v * 0.96);
                kind = kind.wrapping_mul(31).wrapping_add(7 + s.who * 4);
            } else {
                d = norm(add(mul(d, e), mul(n, e * c - k2.sqrt())));
                (inside, depth) = after;
                kind = kind.wrapping_mul(31).wrapping_add(s.who * 4 + entering as u32);
                if turn > 0 && (now - next).abs() > 1e-4 {
                    let r = ((now - next) / (now + next)).powi(2);
                    let r = r + (1.0 - r) * (1.0 - c.min(1.0)).powi(5);
                    left = left.map(|v| v * (1.0 - r * 0.6));
                }
            }
            o = add(at, mul(d, self.tiny * 2.0));
        }
        first.map(|(at, n, who)| (Way { o, d, left, kind }, at, n, who))
    }
}

fn apart(sides: &mut [Side], tiny: f32) {
    let mut bodies: Vec<(u32, V3, V3)> = vec![];
    for s in sides.iter() {
        let (lo, hi) = bounds(std::slice::from_ref(s));
        match bodies.iter_mut().rev().find(|b| b.0 == s.who) {
            Some(b) => (b.1, b.2) = ([0, 1, 2].map(|c| b.1[c].min(lo[c])), [0, 1, 2].map(|c| b.2[c].max(hi[c]))),
            None => bodies.push((s.who, lo, hi)),
        }
    }
    let near = |a: &(u32, V3, V3), b: &(u32, V3, V3)| (0..3).all(|c| a.1[c] <= b.2[c] + tiny * 4.0 && b.1[c] <= a.2[c] + tiny * 4.0);
    let wide: HashMap<u32, f32> = bodies.iter().enumerate().filter(|(i, a)| bodies.iter().enumerate().any(|(j, b)| j != *i && near(a, b))).map(|(i, a)| (a.0, tiny * (2.0 + 4.0 * (i % 8) as f32))).collect();
    if wide.is_empty() {
        return;
    }
    let key = |who: u32, p: V3| (who, p.map(|v| (v / tiny.max(1e-9)).round() as i64));
    let mut ways: HashMap<(u32, [i64; 3]), Vec<V3>> = HashMap::new();
    for s in sides.iter().filter(|s| wide.contains_key(&s.who)) {
        let face = cross(sub(s.p[1], s.p[0]), sub(s.p[2], s.p[0]));
        if dot(face, face) <= 0.0 {
            continue;
        }
        let face = norm(if dot(face, add(s.n[0], add(s.n[1], s.n[2]))) < 0.0 { mul(face, -1.0) } else { face });
        for p in s.p {
            let list = ways.entry(key(s.who, p)).or_default();
            if list.iter().all(|n| dot(*n, face) < 0.7) {
                list.push(face);
            }
        }
    }
    for s in sides.iter_mut() {
        let Some(far) = wide.get(&s.who) else { continue };
        for p in s.p.iter_mut() {
            let way = ways.get(&key(s.who, *p)).map_or([0.0; 3], |l| l.iter().fold([0.0; 3], |a, n| add(a, *n)));
            *p = add(*p, mul(way, *far));
        }
    }
}

fn bounds(s: &[Side]) -> (V3, V3) {
    s.iter().flat_map(|s| s.p).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|c| lo[c].min(p[c])), [0, 1, 2].map(|c| hi[c].max(p[c]))))
}
