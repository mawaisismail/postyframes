use crate::bodies::{V, add, cross, dot, len, mul, sub, unit};
use crate::exact;
use crate::kinds::facts;

pub type M = [[f64; 4]; 3];

pub fn put(m: &M, p: V) -> V {
    [0, 1, 2].map(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}

pub fn joined(a: &M, b: &M) -> M {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum::<f64>() + if c == 3 { a[r][3] } else { 0.0 }))
}

pub fn back(m: &M) -> M {
    let col = |c: usize| [m[0][c], m[1][c], m[2][c]];
    let (x, y, z) = (col(0), col(1), col(2));
    let whole = dot(x, cross(y, z));
    let rows = [cross(y, z), cross(z, x), cross(x, y)].map(|v| mul(v, if whole.abs() > 1e-30 { 1.0 / whole } else { 0.0 }));
    let t = col(3);
    std::array::from_fn(|r| [rows[r][0], rows[r][1], rows[r][2], -dot(rows[r], t)])
}

pub fn shift(v: V) -> M {
    [[1.0, 0.0, 0.0, v[0]], [0.0, 1.0, 0.0, v[1]], [0.0, 0.0, 1.0, v[2]]]
}

pub fn about(at: V, q: [f64; 4]) -> M {
    let [x, y, z, w] = q;
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    std::array::from_fn(|i| [r[i][0], r[i][1], r[i][2], at[i] - dot(r[i], at)])
}

pub fn round(at: V, axis: V, angle: f64) -> M {
    let (s, c) = exact::sin_cos(angle / 2.0);
    let a = unit(axis);
    about(at, [a[0] * s, a[1] * s, a[2] * s, c])
}

pub fn onto(at: V, from: V, to: V) -> M {
    let (a, b) = (unit(from), unit(to));
    let c = cross(a, b);
    let w = 1.0 + dot(a, b);
    if w < 1e-9 {
        let side = if a[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        return round(at, cross(a, side), std::f64::consts::PI);
    }
    let n = (dot(c, c) + w * w).sqrt();
    about(at, [c[0] / n, c[1] / n, c[2] / n, w / n])
}

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub at: M,
    pub skin: Vec<V>,
}

#[derive(Clone, Debug)]
pub struct Leg {
    pub root: usize,
    pub joints: Vec<usize>,
    pub foot: Option<usize>,
    pub toes: Option<usize>,
    pub end: V,
    pub sole: V,
    pub heel: V,
    pub ball: V,
    pub long: f64,
    ways: Vec<f64>,
    bends: Vec<f64>,
    pub left: bool,
    pub hind: bool,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub joints: Vec<usize>,
    pub end: V,
    pub long: f64,
    pub left: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub bone: usize,
    neck: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Build {
    pub bones: Vec<Bone>,
    kids: Vec<Vec<usize>>,
    pub legs: Vec<Leg>,
    pub arms: Vec<Arm>,
    pub head: Option<Head>,
    pub eye: V,
    pub front: Option<V>,
    pub ahead: V,
    pub side: V,
    pub floor: f64,
    pub tall: f64,
}

const UP: V = [0.0, 1.0, 0.0];
const EXTRA: [&str; 5] = ["clavicle", "shoulder", "scapula", "collar", "pelvis"];

fn origin(m: &M) -> V {
    [m[0][3], m[1][3], m[2][3]]
}

fn middle(p: &[V]) -> V {
    mul(p.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / p.len().max(1) as f64)
}

impl Build {
    pub fn of(bones: Vec<Bone>, going: Option<V>) -> Result<Build, String> {
        let n = bones.len();
        let mut kids = vec![vec![]; n];
        (0..n).for_each(|i| if let Some(p) = bones[i].parent { kids[p].push(i) });
        let under = |i: usize| {
            let mut all = vec![i];
            let mut k = 0;
            while k < all.len() {
                all.extend(&kids[all[k]]);
                k += 1;
            }
            all
        };
        let order: Vec<usize> = (0..n).filter(|i| bones[*i].parent.is_none()).flat_map(under).collect();
        let every: Vec<V> = bones.iter().flat_map(|b| b.skin.iter().copied()).collect();
        let names = || {
            let list: Vec<&str> = bones.iter().map(|b| b.name.as_str()).filter(|b| !b.is_empty()).take(14).collect();
            if list.is_empty() { "It has no named bones".to_string() } else { format!("Its bones: {}", list.join(", ")) }
        };
        let (floor, top) = every.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
        let tall = top - floor;
        if every.is_empty() || tall <= 0.0 {
            return Err(format!("no body was found to move. {}", names()));
        }
        let below = |i: usize| bones[i].skin.iter().map(|p| p[1]).fold(f64::MAX, f64::min) < floor + 0.06 * tall;
        let mut found: Option<(usize, Vec<Vec<(usize, usize)>>)> = None;
        for across in [0, 2] {
            let side = |i: usize| middle(&bones[i].skin)[across];
            let centre = {
                let (lo, hi) = every.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[across]), a.1.max(p[across])));
                (lo + hi) / 2.0
            };
            let low: Vec<usize> = (0..n).filter(|i| !bones[*i].skin.is_empty() && below(*i) && (side(*i) - centre).abs() > 0.012 * tall).collect();
            let mut roots: Vec<(usize, usize)> = vec![];
            for i in &low {
                let mine = side(*i) > centre;
                let mut r = *i;
                while let Some(p) = bones[r].parent.filter(|p| under(*p).iter().all(|k| !low.contains(k) || (side(*k) > centre) == mine)) {
                    r = p;
                }
                match roots.iter_mut().find(|x| x.0 == r) {
                    Some(x) => {
                        if under(x.1).contains(i) {
                            x.1 = *i;
                        }
                    }
                    None => roots.push((r, *i)),
                }
            }
            let hip = |r: &(usize, usize)| origin(&bones[r.0].at);
            roots.retain(|r| hip(r)[1] > floor + 0.08 * tall);
            let along = 2 - across;
            let (mut left, mut right): (Vec<_>, Vec<_>) = roots.into_iter().partition(|r| side(r.1) > centre);
            if left.len() != right.len() || left.is_empty() || left.len() > 2 {
                continue;
            }
            for l in [&mut left, &mut right] {
                l.sort_by(|a, b| hip(a)[along].total_cmp(&hip(b)[along]));
            }
            found = Some((across, left.into_iter().zip(right).map(|(a, b)| vec![a, b]).collect()));
            break;
        }
        let Some((across, pairs)) = found else {
            return Err(format!("its legs can't be told from its bones: does needs two or four legs that reach the floor, each with a bone of its own. {}", names()));
        };
        let four = pairs.len() == 2;
        let mut side = [0.0; 3];
        side[across] = 1.0;
        let way = cross(side, UP);
        let named = |i: usize, w: &str| bones[i].name.to_lowercase().contains(w);
        let leg_bones: Vec<usize> = pairs.iter().flatten().flat_map(|r| under(r.0)).collect();
        let skull = |w: &str, i: usize| named(i, w) && !leg_bones.contains(&i) && under(i).iter().any(|k| !bones[*k].skin.is_empty());
        let head = order.iter().copied().find(|i| skull("head", *i)).or_else(|| order.iter().copied().rfind(|i| skull("neck", *i)));
        let feet: f64 = pairs.iter().flatten().map(|r| {
            let own: Vec<V> = under(r.0).iter().flat_map(|k| bones[*k].skin.iter().copied()).filter(|p| p[1] < floor + 0.05 * tall).collect();
            let chain = path(&bones, r.0, r.1);
            let ankle = chain.iter().map(|k| origin(&bones[*k].at)).find(|p| p[1] < floor + 0.17 * (origin(&bones[r.0].at)[1] - floor)).unwrap_or(origin(&bones[*chain.last().unwrap()].at));
            dot(sub(middle(&own), ankle), way)
        }).sum::<f64>() / (pairs.len() * 2) as f64;
        let nose = head.map(|h| {
            let hips: Vec<V> = pairs.iter().flatten().map(|r| origin(&bones[r.0].at)).collect();
            let own: Vec<V> = under(h).iter().flat_map(|k| bones[*k].skin.iter().copied()).collect();
            dot(sub(middle(&own), middle(&hips)), way)
        });
        let toward = if four { nose.filter(|v| v.abs() > 0.1 * tall).unwrap_or(feet) } else { feet };
        let front = (toward.abs() > 0.012 * tall).then(|| mul(way, toward.signum()));
        let ahead = front.unwrap_or_else(|| mul(way, if going.is_some_and(|g| dot(g, way) < 0.0) || going.is_none() && way[0] + way[2] < 0.0 { -1.0 } else { 1.0 }));
        let right = cross(ahead, UP);
        let mut out = Build { bones, kids: kids.clone(), legs: vec![], arms: vec![], head: None, eye: middle(&every), front, ahead, side: right, floor, tall };
        for roots in &pairs {
            for r in roots {
                let along = pairs[0][0].0;
                let other = pairs[pairs.len() - 1][0].0;
                let mine = dot(origin(&out.bones[r.0].at), ahead);
                let hind = !four || mine < (dot(origin(&out.bones[along].at), ahead) + dot(origin(&out.bones[other].at), ahead)) / 2.0;
                let left = dot(middle(&out.bones[r.1].skin), right) < 0.0;
                let leg = out.leg(r.0, r.1, hind, left, four);
                out.legs.push(leg);
            }
        }
        if !four {
            out.arms = out.reaches(&leg_bones, head);
        }
        if let Some(h) = head {
            let skull: Vec<V> = under(h).iter().flat_map(|k| out.bones[*k].skin.iter().copied()).collect();
            out.eye = middle(&skull);
            out.head = Some(Head { bone: h, neck: out.bones[h].parent.filter(|p| named_neck(&out.bones[*p].name)) });
        }
        Ok(out)
    }

    pub fn under(&self, i: usize) -> Vec<usize> {
        let mut all = vec![i];
        let mut k = 0;
        while k < all.len() {
            all.extend(&self.kids[all[k]]);
            k += 1;
        }
        all
    }

    fn leg(&self, root: usize, tip: usize, hind: bool, left: bool, four: bool) -> Leg {
        let b = &self.bones;
        let mut chain = path(b, root, tip);
        while chain.len() > 3 && EXTRA.iter().any(|w| b[chain[0]].name.to_lowercase().contains(w)) {
            chain.remove(0);
        }
        let place = |i: usize| origin(&b[i].at);
        let high = place(chain[0])[1] - self.floor;
        let foot = (2..chain.len()).find(|k| place(chain[*k])[1] - self.floor < 0.17 * high).or((chain.len() > 2).then(|| chain.len() - 1));
        let below: Vec<V> = self.under(foot.map_or(root, |k| chain[k])).iter().flat_map(|k| b[*k].skin.iter().copied()).filter(|p| p[1] < self.floor + 0.05 * self.tall).collect();
        let mid = if below.is_empty() { place(*chain.last().unwrap()) } else { middle(&below) };
        let reach = |far: bool| {
            let all = below.iter().map(|p| dot(sub(*p, mid), self.ahead));
            let v = if far { all.fold(0.0, f64::max) } else { all.fold(0.0, f64::min) };
            let p = add(mid, mul(self.ahead, v));
            [p[0], self.floor, p[2]]
        };
        let (heel, tiptoe) = (reach(false), reach(true));
        let sole = [mid[0], self.floor, mid[2]];
        let joints: Vec<usize> = foot.map_or(chain.clone(), |k| chain[..k].to_vec());
        let end = foot.map_or(sole, |k| place(chain[k]));
        let toes = foot.and_then(|k| chain.get(k + 1).copied()).filter(|t| dot(sub(place(*t), end), self.ahead) > 0.3 * dot(sub(tiptoe, end), self.ahead));
        let ball = toes.map_or(tiptoe, |t| { let p = place(t); [p[0], self.floor, p[2]] });
        let line: Vec<V> = joints.iter().map(|k| place(*k)).chain([end]).collect();
        let lean = |v: V| exact::atan2(dot(v, self.ahead), -v[1]);
        let angles: Vec<f64> = line.windows(2).map(|w| lean(sub(w[1], w[0]))).collect();
        let bends: Vec<f64> = angles.windows(2).map(|a| a[1] - a[0]).collect();
        let ways = bends.iter().enumerate().map(|(k, v)| {
            let usual = if (k % 2 == 0) == (hind || !four) { -1.0 } else { 1.0 };
            if v.abs() > if four { 0.09 } else { 0.35 } { v.signum() } else { usual }
        }).collect();
        let long = line.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        Leg { root, joints, foot: foot.map(|k| chain[k]), toes, end, sole, heel, ball, long, ways, bends, left, hind }
    }

    fn reaches(&self, legs: &[usize], head: Option<usize>) -> Vec<Arm> {
        let b = &self.bones;
        let hip = self.legs.iter().map(|l| origin(&b[l.joints[0]].at)[1]).fold(f64::MIN, f64::max);
        let mid = dot(middle(&self.legs.iter().map(|l| l.end).collect::<Vec<_>>()), self.side);
        let off = |p: V| dot(p, self.side) - mid;
        let skull: Vec<usize> = head.map_or(vec![], |h| self.under(h));
        let free: Vec<usize> = (0..b.len()).filter(|i| !b[*i].skin.is_empty() && !legs.contains(i) && !skull.contains(i)).collect();
        let sideways: Vec<usize> = free.iter().copied().filter(|i| off(middle(&b[*i].skin)).abs() > 0.05 * self.tall && middle(&b[*i].skin)[1] > hip - 0.25 * self.tall).collect();
        let mut out: Vec<Arm> = vec![];
        for left in [true, false] {
            let own: Vec<usize> = sideways.iter().copied().filter(|i| (off(middle(&b[*i].skin)) < 0.0) == left).collect();
            let mut best: Option<Arm> = None;
            for i in &own {
                let mut r = *i;
                while let Some(p) = b[r].parent.filter(|p| self.under(*p).iter().all(|k| own.contains(k) || b[*k].skin.is_empty())) {
                    r = p;
                }
                let all = self.under(r);
                let from = origin(&b[r].at);
                let named = all.iter().any(|k| ["arm", "hand", "elbow", "shoulder"].iter().any(|w| b[*k].name.to_lowercase().contains(w)));
                let skin: Vec<V> = all.iter().flat_map(|k| b[*k].skin.iter().copied()).collect();
                let far = skin.iter().map(|p| len(sub(*p, from))).fold(0.0, f64::max);
                if from[1] < hip || far < 0.12 * self.tall || !named && far < 0.25 * self.tall {
                    continue;
                }
                let deep = |k: usize| path(b, r, k).len();
                let tip = all.iter().copied().max_by(|x, y| deep(*x).cmp(&deep(*y)).then(y.cmp(x))).unwrap_or(r);
                let mut chain = path(b, r, tip);
                while chain.len() > 3 && EXTRA.iter().any(|w| b[chain[0]].name.to_lowercase().contains(w)) {
                    chain.remove(0);
                }
                let hand = chain.get(2).copied();
                let start = origin(&b[chain[0]].at);
                let end = match hand {
                    Some(h) if !b[h].skin.is_empty() => middle(&b[h].skin),
                    Some(h) => origin(&b[h].at),
                    None => {
                        let mut skin = skin.clone();
                        skin.sort_by(|x, y| len(sub(*y, start)).total_cmp(&len(sub(*x, start))));
                        middle(&skin[..skin.len().div_ceil(5)])
                    }
                };
                let joints: Vec<usize> = chain[..chain.len().min(2)].to_vec();
                let line: Vec<V> = joints.iter().map(|k| origin(&b[*k].at)).chain([end]).collect();
                let long = line.windows(2).map(|w| len(sub(w[1], w[0]))).sum::<f64>();
                if best.as_ref().is_none_or(|b| long > b.long) {
                    best = Some(Arm { joints, end, long, left });
                }
            }
            out.extend(best);
        }
        if out.len() == 2 { out } else { vec![] }
    }

    pub fn hips(&self) -> V {
        middle(&self.legs.iter().map(|l| origin(&self.bones[l.joints[0]].at)).collect::<Vec<_>>())
    }

    pub fn origin(&self, i: usize) -> V {
        origin(&self.bones[i].at)
    }

    pub fn stands(&self) -> Vec<M> {
        self.bones.iter().map(|b| b.at).collect()
    }
}

fn named_neck(name: &str) -> bool {
    name.to_lowercase().contains("neck")
}

fn path(bones: &[Bone], root: usize, tip: usize) -> Vec<usize> {
    let mut out = vec![tip];
    while out[out.len() - 1] != root {
        match bones[out[out.len() - 1]].parent {
            Some(p) => out.push(p),
            None => break,
        }
    }
    out.reverse();
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Tread {
    pub foot: M,
    pub gone: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Steps {
    pub feet: Vec<Vec<Tread>>,
    pub dip: Vec<f64>,
    pub busy: Vec<f64>,
    pub swing: f64,
    pub bend: f64,
}

pub const LOWER: f64 = 0.99;
const TIGHT: f64 = 35.0;

impl Leg {
    pub fn single(&self) -> bool {
        self.joints.len() == 1
    }

    pub fn reach(&self) -> f64 {
        if self.single() { self.long } else { LOWER * self.long }
    }

    pub fn planted(&self, b: &Build, foot: &M, gone: f64) -> M {
        let sole = len(sub(self.ball, self.heel));
        if self.foot.is_none() || sole < 0.08 * self.long {
            return *foot;
        }
        let much = if b.legs.len() > 2 { 0.5 } else { 1.0 };
        let (at, angle) = if gone < 0.0 { (self.ball, -36.0 * smooth((-gone - 0.06) / 0.4)) } else { (self.heel, 16.0 * smooth((gone - 0.1) / 0.3)) };
        joined(foot, &round(at, b.side, (much * angle).to_radians()))
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn swung(now: &mut [M], who: &[usize], by: &M) {
    for i in who {
        now[*i] = joined(by, &now[*i]);
    }
}

fn mix(a: (f64, f64), b: (f64, f64), u: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u)
}

#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub arm: usize,
    pub to: V,
    pub much: f64,
}

pub type Gaze = [(Option<V>, f64)];

pub struct Stance<'a> {
    pub look: &'a Gaze,
    pub hands: &'a [Reach],
    pub tilt: bool,
    pub feet: &'a [M],
    pub gone: &'a [f64],
    pub dip: f64,
    pub swing: f64,
    pub bend: f64,
    pub arms: bool,
}

impl Build {
    pub fn pose(&self, now: &mut [M], s: &Stance) -> Vec<f64> {
        let lower = shift([0.0, -s.dip, 0.0]);
        now.iter_mut().for_each(|m| *m = joined(&lower, m));
        if self.head.is_none() && !s.look.is_empty() {
            self.lean(now, s.look, s.tilt);
        }
        let slip = self.legs.iter().take(s.feet.len()).enumerate().map(|(k, leg)| self.step(now, leg, &s.feet[k], s.gone[k])).collect();
        if s.arms {
            for arm in &self.arms {
                if let Some(k) = self.legs.iter().position(|l| l.left == arm.left) {
                    self.hang(now, arm, -s.gone[k] * s.swing, s.bend);
                }
            }
        }
        s.hands.iter().for_each(|h| self.grasp(now, h));
        if let Some(h) = self.head.filter(|_| !s.look.is_empty()) {
            self.gaze(now, h, s.look);
        }
        slip
    }

    pub fn span(&self, arm: usize) -> (f64, f64) {
        let a = &self.arms[arm];
        if a.joints.len() == 1 {
            return (0.5 * a.long, 1.12 * a.long);
        }
        let (at, elbow) = (self.origin(a.joints[0]), self.origin(a.joints[1]));
        let (up, fore) = (len(sub(elbow, at)), len(sub(a.end, elbow)));
        ((up * up + fore * fore - 2.0 * up * fore * exact::sin_cos(TIGHT.to_radians()).1).sqrt(), 0.995 * (up + fore))
    }

    pub fn shoulder(&self, arm: usize) -> V {
        self.origin(self.arms[arm].joints[0])
    }

    pub fn carries(&self, arm: usize, seen: bool) -> V {
        let a = &self.arms[arm];
        let inward = if a.left { self.side } else { mul(self.side, -1.0) };
        let (ahead, down, across) = if a.joints.len() == 1 { (0.88, 0.45, 0.1) } else { (0.56, 0.42, 0.12) };
        let down = if seen { 0.4 * down } else { down };
        add(self.shoulder(arm), mul(add(add(mul(self.ahead, ahead), mul(UP, -down)), mul(inward, across)), a.long))
    }

    fn grasp(&self, now: &mut [M], h: &Reach) {
        let arm = &self.arms[h.arm];
        let last = arm.joints[arm.joints.len() - 1];
        let hand = put(&joined(&now[last], &back(&self.bones[last].at)), arm.end);
        let at = origin(&now[arm.joints[0]]);
        let over = arm.long * h.much * (1.0 - h.much);
        let goal = add(add(hand, mul(sub(h.to, hand), h.much)), mul(UP, over));
        let (near, far) = self.span(h.arm);
        let own = self.under(arm.joints[0]);
        let Some(low) = arm.joints.get(1).copied() else {
            let far = far.max(len(sub(hand, at)));
            swung(now, &own, &onto(at, sub(hand, at), sub(goal, at)));
            let held = len(sub(goal, at)).clamp(near.min(len(sub(hand, at))), far);
            swung(now, &own, &shift(mul(unit(sub(goal, at)), held - len(sub(hand, at)))));
            return;
        };
        let elbow = origin(&now[low]);
        let (up, fore) = (len(sub(elbow, at)), len(sub(hand, elbow)));
        let away = len(sub(goal, at)).clamp(near.min(len(sub(hand, at))), far.max(len(sub(hand, at))));
        let line = unit(sub(goal, at));
        let out = if arm.left { mul(self.side, -1.0) } else { self.side };
        let off = |v: V| sub(v, mul(line, dot(v, line)));
        let was = off(sub(elbow, at));
        let wish = unit(off(add(add(mul(UP, -1.0), mul(self.ahead, -0.5)), mul(out, 0.35))));
        let was = if len(was) > 1e-6 * arm.long { unit(was) } else { wish };
        let pole = unit(off(add(mul(was, 1.0 - h.much), mul(wish, h.much))));
        let along = (up * up - fore * fore + away * away) / (2.0 * away);
        let bent = add(at, add(mul(line, along), mul(pole, (up * up - along * along).max(0.0).sqrt())));
        swung(now, &own, &onto(at, sub(elbow, at), sub(bent, at)));
        let hand = put(&joined(&now[low], &back(&self.bones[low].at)), arm.end);
        let elbow = origin(&now[low]);
        swung(now, &self.under(low), &onto(elbow, sub(hand, elbow), sub(add(at, mul(line, away)), elbow)));
    }

    pub fn limits(&self) -> (f64, f64, f64) {
        match (self.head.is_some(), self.legs.len() > 2) {
            (false, _) => (25.0, -12.0, 18.0),
            (_, true) => (80.0, -60.0, 50.0),
            _ => (75.0, -50.0, 45.0),
        }
    }

    pub fn seen(&self, d: V) -> (f64, f64) {
        let (a, s) = (dot(d, self.ahead), dot(d, self.side));
        (exact::atan2(s, a).to_degrees(), exact::atan2(d[1], (a * a + s * s).sqrt()).to_degrees())
    }

    fn able(&self, (yaw, pitch): (f64, f64)) -> (f64, f64) {
        let (wide, low, high) = self.limits();
        let there = 1.0 - smooth((yaw.abs() - 110.0) / 50.0);
        (yaw.clamp(-wide, wide) * there, pitch.clamp(low, high) * there)
    }

    fn facing(&self, (yaw, pitch): (f64, f64)) -> M {
        joined(&round([0.0; 3], UP, -yaw.to_radians()), &round([0.0; 3], self.side, pitch.to_radians()))
    }

    fn lean(&self, now: &mut [M], look: &Gaze, tilt: bool) {
        let hips = self.hips();
        let mut to = (0.0, 0.0);
        for (at, u) in look {
            to = mix(to, at.map_or((0.0, 0.0), |p| self.able(self.seen(sub(p, self.eye)))), *u);
        }
        let turn = self.facing((to.0, if tilt { to.1 } else { 0.0 }));
        let by = joined(&shift(hips), &joined(&turn, &shift(mul(hips, -1.0))));
        now.iter_mut().for_each(|m| *m = joined(&by, m));
    }

    fn gaze(&self, now: &mut [M], h: Head, look: &Gaze) {
        let rest = |i: usize| joined(&now[i], &back(&self.bones[i].at));
        let bare = |m: M| m.map(|r| [r[0], r[1], r[2], 0.0]);
        let holder = self.bones[h.neck.unwrap_or(h.bone)].parent;
        let body = holder.map_or(shift([0.0; 3]), |p| bare(rest(p)));
        let undo = back(&body);
        let skull = rest(h.bone);
        let own = self.seen(put(&undo, put(&bare(skull), self.ahead)));
        let from = joined(&back(&self.facing(own)), &undo);
        let turned = |to: (f64, f64)| joined(&joined(&body, &self.facing(to)), &from);
        let (pivot, eye) = (origin(&now[h.bone]), put(&skull, self.eye));
        let neck = |to: (f64, f64)| h.neck.map(|n| {
            let at = origin(&now[n]);
            joined(&shift(at), &joined(&turned(mix(own, to, 0.4)), &shift(mul(at, -1.0))))
        });
        let seat = |to: (f64, f64)| neck(to).map_or(pivot, |m| put(&m, pivot));
        let mut to = own;
        for (at, u) in look {
            let goal = at.map_or(own, |p| {
                let mut best = own;
                for _ in 0..6 {
                    let eye = add(seat(best), put(&turned(best), sub(eye, pivot)));
                    best = self.able(self.seen(put(&undo, sub(p, eye))));
                }
                best
            });
            to = mix(to, goal, *u);
        }
        let head = joined(&shift(seat(to)), &joined(&turned(to), &shift(mul(pivot, -1.0))));
        let bent = neck(to);
        let skull = self.under(h.bone);
        if let (Some(n), Some(m)) = (h.neck, bent) {
            let rest: Vec<usize> = self.under(n).into_iter().filter(|i| !skull.contains(i)).collect();
            swung(now, &rest, &m);
        }
        swung(now, &skull, &head);
    }

    fn step(&self, now: &mut [M], leg: &Leg, foot: &M, gone: f64) -> f64 {
        let own = self.under(leg.root);
        if let Some(p) = self.bones[leg.root].parent {
            let carried = joined(&now[p], &back(&self.bones[p].at));
            own.iter().for_each(|i| now[*i] = joined(&carried, &self.bones[*i].at));
        }
        let planted = leg.planted(self, foot, gone);
        let goal = put(&planted, leg.end);
        let hip = origin(&now[leg.joints[0]]);
        let limb = self.under(leg.joints[0]);
        let mut end = put(&joined(&now[leg.joints[0]], &back(&self.bones[leg.joints[0]].at)), leg.end);
        let want = len(sub(goal, hip));
        if leg.single() {
            swung(now, &limb, &onto(hip, sub(end, hip), sub(goal, hip)));
            let off = mul(unit(sub(goal, hip)), want - len(sub(end, hip)));
            let most = if want > leg.long { 0.12 * leg.long } else { 0.6 * leg.long };
            let slide = if len(off) > most { mul(unit(off), most) } else { off };
            swung(now, &limb, &shift(slide));
            let by = joined(&now[leg.joints[0]], &back(&self.bones[leg.joints[0]].at));
            let ground = put(foot, leg.sole);
            let up = unit(sub(put(foot, add(leg.sole, UP)), ground));
            let deep = [leg.heel, leg.ball].map(|p| -dot(sub(put(&by, p), ground), up)).into_iter().fold(0.0, f64::max);
            swung(now, &limb, &shift(mul(up, deep)));
            return len(sub(off, slide));
        }
        let line: Vec<V> = leg.joints.iter().map(|k| origin(&now[*k])).chain([end]).collect();
        let turns = |fold: f64| -> Vec<f64> { leg.bends.iter().zip(&leg.ways).map(|(b, w)| { let now = (b * w + fold).clamp(0.02, 2.5); (now - b * w) * w }).collect() };
        let folded = |fold: f64| -> Vec<V> {
            let mut p = line.clone();
            for (j, a) in turns(fold).iter().enumerate() {
                let m = round(p[j + 1], self.side, *a);
                p[j + 2..].iter_mut().for_each(|v| *v = put(&m, *v));
            }
            p
        };
        let far = |fold: f64| len(sub(folded(fold)[line.len() - 1], hip));
        let (mut lo, mut hi) = (-2.0, 2.4);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if far(mid) > want { lo = mid } else { hi = mid }
        }
        let fold = (lo + hi) / 2.0;
        for (j, a) in turns(fold).iter().enumerate() {
            let at = origin(&now[leg.joints[j + 1]]);
            let m = round(at, self.side, *a);
            swung(now, &self.under(leg.joints[j + 1]), &m);
            end = put(&m, end);
        }
        let aim = onto(hip, sub(end, hip), sub(goal, hip));
        swung(now, &limb, &aim);
        end = put(&aim, end);
        let short = sub(goal, end);
        if let Some(f) = leg.foot {
            let sits = joined(&shift(mul(short, -1.0)), &planted);
            self.under(f).iter().for_each(|i| now[*i] = joined(&sits, &self.bones[*i].at));
            if let Some(t) = leg.toes.filter(|_| gone < 0.0) {
                let flat = joined(&shift(mul(short, -1.0)), foot);
                self.under(t).iter().for_each(|i| now[*i] = joined(&flat, &self.bones[*i].at));
            }
        }
        len(short)
    }

    fn hang(&self, now: &mut [M], arm: &Arm, swing: f64, bend: f64) {
        let first = arm.joints[0];
        let own = self.under(first);
        if let Some(p) = self.bones[first].parent {
            let carried = joined(&now[p], &back(&self.bones[p].at));
            own.iter().for_each(|i| now[*i] = joined(&carried, &self.bones[*i].at));
        }
        let out = if arm.left { mul(self.side, -1.0) } else { self.side };
        let at = origin(&now[first]);
        let carry = joined(&now[first], &back(&self.bones[first].at));
        let mut end = put(&carry, arm.end);
        let next = arm.joints.get(1).map(|k| origin(&now[*k]));
        let wide: f64 = if arm.joints.len() == 1 { 0.8 } else { 0.13 };
        let (s, c) = exact::sin_cos(swing);
        let way = |s: f64, c: f64, wide: f64| add(add(mul(self.ahead, s), mul(UP, -c)), mul(out, wide));
        let aim = onto(at, sub(next.unwrap_or(end), at), way(s, c, wide));
        swung(now, &own, &aim);
        end = put(&aim, end);
        if let Some(k) = arm.joints.get(1) {
            let elbow = origin(&now[*k]);
            let (s, c) = exact::sin_cos(swing.max(-0.3) + bend * (1.0 + 0.8 * swing.clamp(-0.6, 0.6)));
            swung(now, &self.under(*k), &onto(elbow, sub(end, elbow), way(s, c, 0.04)));
        }
    }
}

pub fn even(v: &[f64], near: usize) -> Vec<f64> {
    let mut sum = vec![0.0];
    v.iter().for_each(|x| sum.push(sum[sum.len() - 1] + x));
    (0..v.len()).map(|k| {
        let (a, b) = (k.saturating_sub(near), (k + near + 1).min(v.len()));
        (sum[b] - sum[a]) / (b - a) as f64
    }).collect()
}

pub fn held(v: &[f64], near: usize) -> Vec<f64> {
    let top: Vec<f64> = (0..v.len()).map(|k| v[k.saturating_sub(near)..(k + near + 1).min(v.len())].iter().copied().fold(f64::MIN, f64::max)).collect();
    even(&top, near)
}

pub fn swing(pace: f64) -> (f64, f64) {
    (facts::at(pace, facts::SHOULDER).to_radians() / 2.0 / 0.3, 0.5 * facts::at(pace, facts::BEND).to_radians().max(0.0))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Walk,
    Look(Option<String>, f64),
    Hold(String, f64),
}

pub fn eased(x: f64) -> f64 {
    smooth(x)
}

pub fn deeds(text: &str) -> Result<Vec<Deed>, String> {
    let how = "does is what the figure does by itself: walk lets its feet step under its path, look #cup 2s turns its head to that thing from 2 s on, look none 4s ends it, hold #cup 3s takes it in the nearer hand at 3 s, like does=\"walk, look #cup 2s, hold #cup 3s\"";
    let when = |t: &str| t.strip_suffix('s').unwrap_or(t).parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(|| format!("does=\"{text}\": \"{t}\" is not a time like 2s. {how}"));
    let mut out = vec![];
    for part in text.split(',').map(str::trim) {
        let words: Vec<&str> = part.split_whitespace().collect();
        match words[..] {
            ["walk"] => out.push(Deed::Walk),
            ["look", who, ref rest @ ..] if rest.len() < 2 && (who == "none" || who.len() > 1 && who.starts_with('#')) => {
                out.push(Deed::Look((who != "none").then(|| who.to_string()), rest.first().map_or(Ok(0.0), |t| when(t))?));
            }
            ["hold", who, ref rest @ ..] if rest.len() < 2 && who.len() > 1 && who.starts_with('#') => {
                out.push(Deed::Hold(who.to_string(), rest.first().map_or(Ok(0.0), |t| when(t))?));
            }
            [] => return Err(format!("does=\"{text}\" has nothing in it. {how}")),
            _ => return Err(format!("does=\"{text}\": \"{part}\" is not known. {how}")),
        }
    }
    let looks: Vec<f64> = out.iter().filter_map(|d| if let Deed::Look(_, at) = d { Some(*at) } else { None }).collect();
    if looks.windows(2).any(|w| w[1] <= w[0]) {
        return Err(format!("does=\"{text}\": each look needs a later time than the one before it. {how}"));
    }
    Ok(out)
}
