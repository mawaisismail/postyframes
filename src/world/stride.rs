use super::World;
use super::fall::{Seat, turn_of};
use crate::bodies::{Body, Part, Q, RATE, V, add, dot, len, mul, rot, sub};
use crate::figure::{self, Build, Deed, M, Reach, Stance, Steps, Tread, back, deeds, joined, put, shift};
use crate::kinds::{Gait, Site, facts, stride};
use crate::model::Rig;
use crate::rules::EARTH;

struct Look {
    who: Option<String>,
    from: f64,
    points: Vec<V>,
}

struct Holds {
    who: String,
    from: f64,
    arm: usize,
    got: bool,
    points: Vec<V>,
}

pub struct Figure {
    build: Build,
    holds: Vec<Holds>,
    looks: Vec<Look>,
    still: bool,
    walks: bool,
    arms: bool,
    unsure: bool,
    settle: f64,
    steps: Option<Steps>,
    told: String,
    wrong: Vec<(String, f64, f64)>,
}

pub fn figure(c: scraper::ElementRef, rig: Option<&mut Rig>) -> Result<Option<Figure>, String> {
    let Some(text) = c.value().attr("does") else { return Ok(None) };
    let deeds = deeds(text)?;
    let rig = rig.ok_or("has no bones to move")?;
    let g = |k: &str| c.value().attr(k);
    let known = match g("data-front") {
        Some("+z") => Some([0.0, 0.0, 1.0]),
        Some("-z") => Some([0.0, 0.0, -1.0]),
        Some("+x") => Some([1.0, 0.0, 0.0]),
        Some("-x") => Some([-1.0, 0.0, 0.0]),
        _ => None,
    };
    let mut build = Build::of(rig.bones(), known).map_err(|m| format!("does=\"{text}\": {m}"))?;
    build.front = build.front.or(known);
    let walks = deeds.contains(&Deed::Walk);
    let arms = walks && g("play").is_none();
    let looks: Vec<Look> = deeds.iter().filter_map(|d| if let Deed::Look(who, from) = d { Some(Look { who: who.clone(), from: *from, points: vec![] }) } else { None }).collect();
    let holds: Vec<Holds> = deeds.iter().filter_map(|d| if let Deed::Hold(who, from) = d { Some(Holds { who: who.clone(), from: *from, arm: 0, got: false, points: vec![] }) } else { None }).collect();
    if !holds.is_empty() && build.arms.len() < holds.len() {
        return Err(if build.legs.len() > 2 { format!("does=\"{text}\": hold needs an arm, and this figure stands on four legs") } else if build.arms.is_empty() { format!("does=\"{text}\": hold needs an arm, and no pair of arms was found in its bones") } else { format!("does=\"{text}\": a figure holds one thing in each hand, so two at most") });
    }
    let still = arms || build.head.is_none() && !looks.is_empty() && g("play").is_none();
    let settle = if walks || still { rig.fit().0[1] as f64 - build.floor } else { 0.0 };
    if still {
        rig.stop();
    }
    let unsure = build.front.is_none() && (!looks.is_empty() || !holds.is_empty() || g("path").is_some() && g("turn").is_some_and(|t| t.trim().is_empty()));
    Ok(Some(Figure { build, holds, looks, still, walks, arms, unsure, settle, steps: None, told: String::new(), wrong: vec![] }))
}

impl Figure {
    pub fn front(&self) -> Option<String> {
        self.build.front.map(|f| if f[0].abs() > f[2].abs() { if f[0] > 0.0 { "+x" } else { "-x" } } else if f[2] > 0.0 { "+z" } else { "-z" }.to_string())
    }

    pub fn bend(&self, t: f64, now: &mut [M]) {
        let look: Vec<(Option<V>, f64)> = self.looks.iter().filter(|l| l.from <= t).filter_map(|l| {
            let u = if l.from > 0.0 { figure::eased((t - l.from) / TURNS) } else { 1.0 };
            if l.who.is_none() {
                return Some((None, u));
            }
            let x = (t * RATE).clamp(0.0, l.points.len().checked_sub(1)? as f64);
            let i = x.floor() as usize;
            let (a, b) = (l.points[i], l.points[(i + 1).min(l.points.len() - 1)]);
            Some((Some(add(a, mul(sub(b, a), x - i as f64))), u))
        }).collect();
        let hands: Vec<Reach> = self.holds.iter().filter_map(|h| {
            let end = if h.got { 0.0 } else { figure::eased((t - h.from - RESTS) / REACHES) };
            let much = if h.from > 0.0 { figure::eased((t - h.from) / REACHES + 1.0) } else { 1.0 } - end;
            let x = (t * RATE).clamp(0.0, h.points.len().checked_sub(1)? as f64);
            let i = x.floor() as usize;
            let (a, b) = (h.points[i], h.points[(i + 1).min(h.points.len() - 1)]);
            (much > 0.0).then(|| Reach { arm: h.arm, to: add(a, mul(sub(b, a), x - i as f64)), much })
        }).collect();
        let Some(s) = &self.steps else {
            if !look.is_empty() || !hands.is_empty() {
                let feet = vec![shift([0.0; 3]); if self.still { self.build.legs.len() } else { 0 }];
                self.build.pose(now, &Stance { look: &look, hands: &hands, tilt: self.still, feet: &feet, gone: &vec![0.0; feet.len()], dip: 0.0, swing: 0.0, bend: 0.0, arms: false });
            }
            let up = shift([0.0, self.settle, 0.0]);
            now.iter_mut().for_each(|m| *m = joined(&up, m));
            return;
        };
        let x = (t * RATE).clamp(0.0, (s.dip.len() - 1) as f64);
        let (i, j) = (x.floor() as usize, (x.floor() as usize + 1).min(s.dip.len() - 1));
        let u = x - i as f64;
        let mix = |a: f64, b: f64| a + (b - a) * u;
        let feet: Vec<M> = s.feet.iter().map(|f| std::array::from_fn(|r| std::array::from_fn(|c| mix(f[i].foot[r][c], f[j].foot[r][c])))).collect();
        let gone: Vec<f64> = s.feet.iter().map(|f| mix(f[i].gone, f[j].gone)).collect();
        self.build.pose(now, &Stance { look: &look, hands: &hands, tilt: true, feet: &feet, gone: &gone, dip: mix(s.dip[i], s.dip[j]), swing: s.swing, bend: 0.12 + s.bend * mix(s.busy[i], s.busy[j]).min(1.0), arms: self.arms });
        let up = shift([0.0, self.settle, 0.0]);
        now.iter_mut().for_each(|m| *m = joined(&up, m));
    }
}

const TURNS: f64 = 0.5;
const REACHES: f64 = 0.7;
const RESTS: f64 = 0.4;
const LIFTS: f64 = 1.0;

fn whole(s: &Seat, fit: ([f32; 3], f32), settle: f64) -> M {
    let k = fit.1 as f64;
    let at = |p: V| add(s.1, add(mul(s.0[0], p[0]), add(mul(s.0[1], p[1]), mul(s.0[2], p[2]))));
    let zero = at([0, 1, 2].map(|i| (if i == 1 { settle } else { 0.0 } - fit.0[i] as f64) * k));
    std::array::from_fn(|r| [s.0[0][r] * k, s.0[1][r] * k, s.0[2][r] * k, zero[r]])
}

fn about(rest: V, at: V, q: Q) -> M {
    let col = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| rot(q, e));
    let to = sub(at, rot(q, rest));
    std::array::from_fn(|r| [col[0][r], col[1][r], col[2][r], to[r]])
}

fn neat(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl World {
    pub(super) fn strides(&mut self, long: f64) -> Result<(), String> {
        for who in 0..self.things.len() {
            let Some(mut f) = self.things[who].figure.take() else { continue };
            let done = if f.walks { self.walked(who, &mut f, long) } else { Ok(()) };
            let name = self.whose(who);
            self.things[who].figure = Some(f);
            done.map_err(|m| format!("{name} {m}"))?;
            if let Some(rig) = &self.things[who].rig {
                let (pos, nor) = rig.pose(0.0, &|_| 0.0, Some(&|now: &mut [M]| self.things[who].figure.iter().for_each(|f| f.bend(0.0, now))));
                (self.things[who].mesh.pos, self.things[who].mesh.nor) = (pos, nor);
            }
        }
        Ok(())
    }

    fn walked(&self, who: usize, f: &mut Figure, long: f64) -> Result<(), String> {
        let name = self.whose(who);
        let Some(rig) = &self.things[who].rig else { return Ok(()) };
        let count = (long * RATE).ceil() as usize + 2;
        let seats: Vec<Seat> = (0..count).map(|k| self.seat(who, k as f64 / RATE)).collect();
        let place: Vec<M> = seats.iter().map(|s| whole(s, rig.fit(), f.settle)).collect();
        let level = |v: V| len([v[0], 0.0, v[2]]);
        let wide = RATE as usize / 5;
        let hips = f.build.hips();
        let over: Vec<V> = place.iter().map(|m| put(m, hips)).collect();
        let (fast, when) = (0..count.saturating_sub(wide)).map(|k| (level(sub(over[k + wide], over[k])) * 5.0, k)).fold((0.0, 0), |a, b| if b.0 > a.0 + 1e-9 { b } else { a });
        if fast < 0.02 {
            return Err("does=\"walk\" lets its feet step under its way, but it stays where it is. Give it one: path=\"-3 0 0, 1 0 0\" time=\"4s\" turn".into());
        }
        if f.build.front.is_none() {
            let way = sub(put(&back(&place[when]), over[when + wide]), hips);
            f.build = Build::of(rig.bones(), Some(way))?;
        }
        let b = &f.build;
        let unit = len([place[0][0][1], place[0][1][1], place[0][2][1]]);
        let leg = b.legs.iter().map(|l| l.reach()).fold(f64::MAX, f64::min) * unit;
        let most = 4.4 * (0.85f64 / leg).sqrt();
        let usual = 2.0 * fast / (1.9 * leg * crate::exact::pow(fast * fast / (EARTH * leg), 0.3));
        let beat = usual.max(facts::DOWN * fast / (0.4 * leg)).clamp(0.3, most.min(12.0));
        let trot = b.legs.len() > 2 && fast * fast / (EARTH * leg) > 0.5;
        let fixed: Vec<f64> = place.iter().map(|m| m[1][3]).collect();
        let way = self.rides.iter().find(|r| self.bearers(r).0.contains(&who));
        let field = way.and_then(|r| r.lie.get()).map(|l| l.field.clone());
        let ground = |_: &str, p: V| field.as_ref().and_then(|f| f.under(p[0] as f32, p[2] as f32, p[1] as f32)).map(|y| y.0 as f64);
        let dot3 = |at: V| Body::wall(vec![Part::Ball(add(at, [0.0, 1e-4, 0.0]), 1e-4)], 0.5, 0.0);
        let mut body = dot3(over[0]);
        body.drive = Some(seats.iter().map(|s| { let q = turn_of(s, &seats[0]); (sub(s.1, rot(q, seats[0].1)), q, true) }).collect());
        let mut steps = Steps::default();
        (steps.swing, steps.bend) = figure::swing(fast / (EARTH * leg).sqrt() * (EARTH * facts::LEG).sqrt());
        let undo: Vec<M> = place.iter().map(back).collect();
        let (mut taken, mut longest) = (0, 0.0f64);
        let mut down: Vec<Vec<bool>> = vec![];
        for l in &b.legs {
            let rest = put(&place[0], l.sole);
            let mut foot = dot3([0.0; 3]);
            foot.rest = rest;
            foot.fixed = false;
            let bodies = [body.clone(), foot];
            let site = Site { flat: false, unit: 1.0, find: &|_| Some(0), bodies: &bodies, long };
            let phase = match (b.legs.len() > 2, trot, l.left, l.hind) {
                (false, _, left, _) => if left { 0.0 } else { 0.5 },
                (_, true, left, hind) => if left == hind { 0.0 } else { 0.5 },
                (_, _, left, hind) => (if left { 0.0 } else { 0.5 }) + if hind { 0.0 } else { 0.25 },
            };
            let w = stride("walk", &name, 0, Gait { phase, beat: Some(beat), lift: None, weight: 0.0, roll: 0.0 }, 1, &site, &[], EARTH, &ground)?;
            let far: Vec<f64> = w.steps.windows(2).map(|s| len(sub(s[1].2, s[0].2))).collect();
            longest = far.iter().copied().fold(longest, f64::max);
            taken += far.iter().filter(|x| **x > 0.05 * leg).count();
            down.push((0..count).map(|k| w.steps.iter().any(|s| (s.0 * RATE - 0.5..s.1 * RATE + 0.5).contains(&(k as f64)))).collect());
            steps.feet.push((0..count).map(|k| {
                let (at, q, _) = w.drive[k.min(w.drive.len() - 1)];
                let foot = joined(&undo[k], &joined(&about(rest, at, q), &place[0]));
                Tread { foot, gone: dot(sub(put(&foot, l.sole), l.sole), b.ahead) / l.long }
            }).collect());
        }
        let near = (0.05 * 2.0 / beat * RATE) as usize;
        let raised = |k: usize| b.legs.iter().zip(&steps.feet).map(|(l, f)| put(&f[k].foot, l.sole)[1] - l.sole[1]).fold(f64::MAX, f64::min);
        let need: Vec<f64> = (0..count).map(|k| b.legs.iter().zip(&steps.feet).map(|(l, f)| {
            let goal = put(&l.planted(b, &f[k].foot, f[k].gone), l.end);
            let hip = b.origin(l.joints[0]);
            let reach = l.reach().max(len(sub(l.end, hip)));
            let away = level(sub(goal, hip)).min(0.9 * reach);
            hip[1] - goal[1] - (reach * reach - away * away).sqrt()
        }).fold(-raised(k).max(0.0), f64::max)).collect();
        steps.dip = figure::held(&need, near);
        steps.busy = figure::even(&(0..count).map(|k| level(sub(over[(k + 6).min(count - 1)], over[k.saturating_sub(6)])) * 10.0 / fast).collect::<Vec<_>>(), 24);
        let mut slip = (0.0f64, 0);
        for k in (0..count).step_by(2) {
            let mut now = b.stands();
            let feet: Vec<M> = steps.feet.iter().map(|f| f[k].foot).collect();
            let gone: Vec<f64> = steps.feet.iter().map(|f| f[k].gone).collect();
            let off = b.pose(&mut now, &Stance { look: &[], hands: &[], tilt: true, feet: &feet, gone: &gone, dip: steps.dip[k], swing: 0.0, bend: 0.0, arms: false });
            let worst = off.iter().zip(&down).filter(|x| x.1[k]).map(|x| x.0 * unit).fold(0.0, f64::max);
            if worst > slip.0 {
                slip = (worst, k);
            }
        }
        let slides = slip.0 > 0.02 * leg;
        f.told = format!("  {name}  walks on {} legs: {taken} steps, {} long at most, {} a second; {}", b.legs.len(), neat(longest), neat(beat * b.legs.len() as f64 / 2.0), if slides { format!("a foot slides by up to {} while it is down, at {} s", neat(slip.0), neat(slip.1 as f64 / RATE)) } else { "no foot slides while it is down".to_string() });
        let stretch = facts::DOWN * fast / beat / leg;
        let at = when as f64 / RATE;
        if stretch > 0.52 {
            let able = 0.5 * beat * leg / facts::DOWN;
            let longer = way.map_or("Slow its way down".to_string(), |r| format!("Give its path time=\"{}s\" or more", (r.time * fast / able * 10.0).ceil() / 10.0));
            f.wrong.push((format!("{name} goes {} a second at {} s, faster than legs {} long can walk ({} a second){}. {longer}, or make the figure larger", neat(fast), neat(at), neat(leg), neat(able), if slides { ", so its feet slide" } else { "" }), at, at + 0.2));
        } else if slides {
            let t = slip.1 as f64 / RATE;
            f.wrong.push((format!("a foot of {name} slides by {} at {} s: its leg is too short for that step. Make the steps of the ground lower, or the way slower, or end it before a foot is past the edge", neat(slip.0), neat(t)), t, t));
        }
        let (lo, hi) = fixed.iter().fold((f64::MAX, f64::MIN), |a, y| (a.0.min(*y), a.1.max(*y)));
        if field.is_none() && hi - lo > 0.1 * leg {
            f.wrong.push((format!("{name} walks up or down by {}, but its feet do not know the ground. Add ground to its path: y in the points is then the height over it", neat(hi - lo)), 0.0, long));
        }
        if f.unsure && f.looks.is_empty() {
            f.wrong.push((format!("which side of {name} is its front can't be told from its bones, so +x is taken: look at it. If it goes sideways, give path and turn to a <group> and turn the model inside it: <group path=\"…\" turn><model … turn=\"0 90 0\" does=\"walk\"/></group>"), 0.0, long));
        }
        f.steps = Some(steps);
        Ok(())
    }

    fn extent(&self, who: &[usize], t: f64) -> (V, V) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for k in who {
            let s = self.seat(*k, t);
            let (a, b) = self.things[*k].mesh.pos.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(a, b), p| ([0, 1, 2].map(|i| a[i].min(p[i] as f64)), [0, 1, 2].map(|i| b[i].max(p[i] as f64))));
            for c in 0..8 {
                let p = [0, 1, 2].map(|i| if c >> i & 1 == 0 { a[i] } else { b[i] });
                let p = add(s.1, add(mul(s.0[0], p[0]), add(mul(s.0[1], p[1]), mul(s.0[2], p[2]))));
                (0..3).for_each(|i| (lo[i], hi[i]) = (lo[i].min(p[i]), hi[i].max(p[i])));
            }
        }
        (lo, hi)
    }

    pub(super) fn takes(&mut self, long: f64) -> Result<(), String> {
        for who in 0..self.things.len() {
            for n in 0..self.things[who].figure.as_ref().map_or(0, |f| f.holds.len()) {
                let name = self.whose(who);
                let (arm, got, points, told, wrong, path) = self.held(who, n, long)?;
                if let Some((things, path)) = path {
                    let path = std::sync::Arc::new(path);
                    let part = |i: usize| super::Num::Path(path.clone(), i);
                    let one = || super::Num::Still(1.0);
                    let new = self.groups.len();
                    self.groups.push(super::Group { loud: None, id: None, pos: (0..3).map(part).collect(), turn: (3..6).map(part).collect(), scale: vec![one(), one(), one()], fade: one(), show: None, float: false, scenery: false, far: false, thing: None, ask: None, joints: vec![] });
                    things.into_iter().for_each(|i| self.things[i].inside.push(new));
                }
                let Some(f) = &mut self.things[who].figure else { continue };
                (f.holds[n].arm, f.holds[n].got, f.holds[n].points) = (arm, got, points);
                f.told = std::iter::once(std::mem::take(&mut f.told)).filter(|t| !t.is_empty()).chain(got.then(|| format!("  {name}  {told}"))).collect::<Vec<_>>().join("\n");
                f.wrong.extend(wrong);
            }
        }
        Ok(())
    }

    #[allow(clippy::type_complexity)]
    fn held(&self, who: usize, n: usize, long: f64) -> Result<(usize, bool, Vec<V>, String, Option<(String, f64, f64)>, Option<(Vec<usize>, crate::physics::Path)>), String> {
        let name = self.whose(who);
        let (Some(f), Some(rig)) = (&self.things[who].figure, &self.things[who].rig) else { return Err(format!("{name} has no bones to move")) };
        let (id, from) = (f.holds[n].who.clone(), f.holds[n].from);
        let say = |m: String| format!("{name} does=\"hold {id}\", but {m}");
        let known = || self.props.iter().filter(|p| p.named && !p.who.contains(&who)).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
        let things = self.props.iter().find(|p| p.named && p.name == id).ok_or_else(|| say(format!("{id} is not in this world. It has {}", known())))?.who.clone();
        if things.contains(&who) {
            return Err(say(format!("that is the figure itself. Name another thing: {}", known())));
        }
        let twice = self.things.iter().enumerate().any(|(k, t)| t.figure.as_ref().is_some_and(|f| f.holds.iter().enumerate().any(|(m, h)| (k, m) != (who, n) && h.who == id)));
        if twice {
            return Err(say(format!("another hold takes {id} too. A thing is in one hand")));
        }
        let asks = |a: &Option<crate::physics::Ask>| a.as_ref().is_some_and(crate::physics::Ask::moves);
        if things.iter().any(|k| asks(&self.things[*k].ask) || self.things[*k].inside.iter().any(|g| asks(&self.groups[*g].ask))) {
            return Err(say(format!("{id} is moved by weight as well (falls, lands, push, hang or moves). Take that away from {id}: the hand moves it")));
        }
        let count = (long * RATE).ceil() as usize + 2;
        let first = ((from * RATE).round() as usize).min(count - 1);
        let (lo, hi) = self.extent(&things, from);
        let size = sub(hi, lo);
        let same = (first..count).step_by(12).all(|k| { let (a, b) = self.extent(&things, k as f64 / RATE); len(sub(a, lo)) + len(sub(b, hi)) < 0.02 * len(size) });
        if !same {
            return Err(say(format!("{id} still moves by itself after {} s. Let its own movement end before the hand takes it", neat(from))));
        }
        let b = &f.build;
        let seats: Vec<Seat> = (0..count).map(|k| self.seat(who, k as f64 / RATE)).collect();
        let place: Vec<M> = seats.iter().map(|s| whole(s, rig.fit(), f.settle)).collect();
        let unit = len([place[first][0][1], place[first][1][1], place[first][2][1]]);
        let dip = |k: usize| f.steps.as_ref().map_or([0.0; 3], |s| [0.0, -s.dip[k.min(s.dip.len() - 1)], 0.0]);
        let centre = mul(add(lo, hi), 0.5);
        let taken: Vec<usize> = f.holds[..n].iter().map(|h| h.arm).collect();
        let beside = |arm: usize| {
            let shoulder = put(&place[first], add(b.shoulder(arm), dip(first)));
            let to = if from > 0.0 { sub(shoulder, centre) } else { mul(sub(put(&place[first], b.ahead), put(&place[first], [0.0; 3])), -1.0) };
            let flat = crate::bodies::unit([to[0], 0.0, to[2]]);
            let off = (0.5 * size[0].min(size[2])) + 0.07 * b.arms[arm].long * unit;
            (shoulder, add(centre, mul(flat, off)))
        };
        let far = |arm: usize| { let (s, g) = beside(arm); len(sub(g, s)) };
        let arm = (0..b.arms.len()).filter(|a| !taken.contains(a)).min_by(|x, y| far(*x).total_cmp(&far(*y))).ok_or_else(|| say("both hands are full".into()))?;
        let (_, grip) = beside(arm);
        let undo = |k: usize| back(&place[k]);
        let start = put(&undo(first), grip);
        let rest = b.carries(arm, f.looks.iter().any(|l| l.who.as_deref() == Some(id.as_str())));
        let shoulder = b.shoulder(arm);
        let rest = if from > 0.0 {
            let off = sub(rest, shoulder);
            let high = off[1].max(start[1] - shoulder[1] - dip(first)[1]);
            let far = 0.98 * b.span(arm).1;
            let (flat, free) = (len([off[0], 0.0, off[2]]), (far * far - high * high).max(0.0).sqrt());
            let u = (free / flat.max(1e-9)).min(1.0);
            add(shoulder, [off[0] * u, high, off[2] * u])
        } else {
            rest
        };
        let reach = b.span(arm).1 * unit;
        let short = far(arm) - reach;
        let got = from <= 0.0 || short <= 0.0;
        let points: Vec<V> = (0..count).map(|k| {
            if from > 0.0 && (k <= first || !got) {
                return put(&undo(k), grip);
            }
            let to = add(rest, dip(k));
            if from <= 0.0 {
                return to;
            }
            let u = (k - first) as f64 / RATE / LIFTS;
            let (up, level) = (figure::eased(1.5 * u), figure::eased((u - 0.25) / 0.75));
            let gone = sub(to, start);
            [start[0] + gone[0] * level, start[1] + gone[1] * up, start[2] + gone[2] * level]
        }).collect();
        if !got {
            let wrong = format!("{name} can't reach {id} at {} s: its hand ends {} short of it, as its arm is {} long. So {id} stays where it is. Let the way of {name} end {} nearer to {id}, or put {id} nearer to it", neat(from), neat(short), neat(b.arms[arm].long * unit), neat(short + 0.05 * reach));
            return Ok((arm, false, points, String::new(), Some((wrong, from, from + 0.1)), None));
        }
        let steps = (0..count).map(|k| {
            if k < first {
                return ([0.0; 3], [0.0, 0.0, 0.0, 1.0]);
            }
            let q = turn_of(&seats[k], &seats[first]);
            (sub(put(&place[k], points[k]), rot(q, grip)), q)
        }).collect();
        let told = format!("holds {id} from {} s in its {} hand", neat(from), if b.arms[arm].left { "left" } else { "right" });
        Ok((arm, true, points, told, None, Some((things, crate::physics::Path { here: 0.0, com: [0.0; 3], steps, give: vec![] }))))
    }

    fn sight(&self, who: &[usize], t: f64) -> V {
        let face = who.iter().find_map(|k| {
            let th = &self.things[*k];
            let (f, rig) = (th.figure.as_ref()?, th.rig.as_ref()?);
            let dip = f.steps.as_ref().map_or(0.0, |s| s.dip[((t * RATE).round() as usize).min(s.dip.len() - 1)]);
            Some(put(&whole(&self.seat(*k, t), rig.fit(), f.settle), sub(f.build.eye, [0.0, dip, 0.0])))
        });
        face.unwrap_or_else(|| {
            let (lo, hi) = self.extent(who, t);
            mul(add(lo, hi), 0.5)
        })
    }

    pub(super) fn looks(&mut self, long: f64) -> Result<(), String> {
        for who in 0..self.things.len() {
            if self.things[who].figure.as_ref().is_none_or(|f| f.looks.is_empty()) {
                continue;
            }
            let name = self.whose(who);
            let count = (long * RATE).ceil() as usize + 2;
            let (Some(f), Some(rig)) = (&self.things[who].figure, &self.things[who].rig) else { continue };
            let place: Vec<M> = (0..count).map(|k| whole(&self.seat(who, k as f64 / RATE), rig.fit(), f.settle)).collect();
            let undo: Vec<M> = place.iter().map(back).collect();
            let (mut points, mut told, mut wrong) = (vec![], vec![], vec![]);
            for (n, l) in f.looks.iter().enumerate() {
                let Some(id) = &l.who else {
                    points.push(vec![]);
                    continue;
                };
                let known = || self.props.iter().filter(|p| p.named && !p.who.contains(&who)).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
                let to = self.props.iter().find(|p| p.named && p.name == *id).ok_or_else(|| format!("{name} does=\"look {id}\", but {id} is not in this world. It has {}", known()))?;
                if to.who.contains(&who) {
                    return Err(format!("{name} does=\"look {id}\", but that is the figure itself. Name another thing: {}", known()));
                }
                let list: Vec<V> = (0..count).map(|k| put(&undo[k], self.sight(&to.who, k as f64 / RATE))).collect();
                let end = f.looks.get(n + 1).map_or(long, |l| l.from);
                let (wide, low, high) = f.build.limits();
                let (mut most, mut off): (f64, Option<(f64, f64, f64, f64)>) = (0.0, None);
                for k in (((l.from + TURNS) * RATE) as usize..((end * RATE) as usize).min(count)).step_by(12) {
                    let (yaw, pitch) = f.build.seen(sub(list[k], f.build.eye));
                    let t = k as f64 / RATE;
                    let over = if f.build.head.is_some() { (yaw.abs() - wide).max(pitch - high).max(low - pitch) - 5.0 } else { yaw.abs() - 90.0 };
                    if over > 0.0 {
                        let had = off.unwrap_or((t, t, 0.0, 0.0));
                        off = Some((had.0, t, if yaw.abs() > had.2.abs() { yaw } else { had.2 }, if pitch.abs() > had.3.abs() { pitch } else { had.3 }));
                    }
                    most = most.max(yaw.abs().min(wide)).max(pitch.clamp(low, high).abs());
                }
                told.push(format!("  {name}  looks at {id} from {} s, its {} turned by up to {most:.0}°", neat(l.from), if f.build.head.is_some() { "head" } else { "body, as it has no head of its own," }));
                if let Some((a, b, yaw, pitch)) = off {
                    let where_to = if yaw.abs() > wide { format!("{:.0}° to its {}, and it can turn by {wide:.0}°", yaw.abs(), if yaw < 0.0 { "left" } else { "right" }) } else { format!("{:.0}° {}, and it can tilt by {:.0}°", pitch.abs(), if pitch < 0.0 { "down" } else { "up" }, if pitch < 0.0 { -low } else { high }) };
                    wrong.push((format!("{name} can't look at {id} from {} to {} s: it is up to {where_to}. Turn the figure with turn, or let it look at another time", neat(a), neat(b)), a, b.max(a + 0.1)));
                }
                points.push(list);
            }
            let Some(f) = &mut self.things[who].figure else { continue };
            f.looks.iter_mut().zip(points).for_each(|(l, p)| l.points = p);
            f.told = std::iter::once(std::mem::take(&mut f.told)).filter(|t| !t.is_empty()).chain(told).collect::<Vec<_>>().join("\n");
            f.wrong.extend(wrong);
        }
        Ok(())
    }

    pub fn figures(&self) -> impl Iterator<Item = &Figure> {
        self.things.iter().filter_map(|t| t.figure.as_ref())
    }
}

impl Figure {
    pub fn told(&self) -> &str {
        &self.told
    }

    pub fn wrong(&self) -> &[(String, f64, f64)] {
        &self.wrong
    }
}

#[cfg(test)]
#[path = "../../tests/common/figure.rs"]
mod made;

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::made;
    use crate::bodies::len as far;

    const STAIRS: &str = "<mesh shape=\"box\" size=\"0.5 0.17 3\" pos=\"0.55 0.085 0\"></mesh><mesh shape=\"box\" size=\"0.5 0.34 3\" pos=\"1.05 0.17 0\"></mesh><mesh shape=\"box\" size=\"3 0.51 3\" pos=\"2.8 0.255 0\"></mesh>";

    fn world(who: &str, glb: &[u8], inside: &str) -> Result<World, String> {
        let d = std::env::temp_dir().join(format!("pf-figure-{who}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("it.glb"), glb).unwrap();
        let page = scraper::Html::parse_fragment(&format!("<world camera=\"0 2 8\" look=\"0 1 0\"><mesh shape=\"plane\" size=\"30 1 30\"></mesh>{inside}</world>"));
        let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
        let w = read(e, &d, 5.0, (1620, 1080, 30.0), &[]);
        let _ = std::fs::remove_dir_all(&d);
        w
    }

    fn walker(more: &str) -> String {
        format!("<model src=\"it.glb\" id=\"it\" fit=\"none\" time=\"4s\" turn {more}></model>")
    }

    fn corners(w: &World, piece: usize, t: f64) -> Vec<[f64; 3]> {
        let who = w.things.iter().position(|t| t.figure.is_some() || t.rig.is_some()).unwrap();
        let s = w.seat(who, t);
        let th = &w.things[who];
        let rig = th.rig.as_ref().unwrap();
        let (p, _) = rig.pose(t, &|t| t, Some(&|now: &mut [crate::figure::M]| th.figure.iter().for_each(|f| f.bend(t, now))));
        p[piece * 8..piece * 8 + 8].iter().map(|p| [0, 1, 2].map(|r| s.1[r] + (0..3).map(|i| s.0[i][r] * p[i] as f64).sum::<f64>())).collect()
    }

    fn slides(w: &World, foot: usize, floor: &dyn Fn(f64) -> f64) -> (f64, f64, usize) {
        let (mut most, mut deep, mut stood) = (0.0f64, 0.0f64, 0);
        for k in 0..(5 * 60 - 1) {
            let (a, b) = (corners(w, foot, k as f64 / 60.0), corners(w, foot, (k + 1) as f64 / 60.0));
            for (p, q) in a.iter().zip(&b) {
                deep = deep.max(floor(p[0]) - p[1]);
                if p[1] < floor(p[0]) + 0.002 && q[1] < floor(q[0]) + 0.002 {
                    most = most.max(far([q[0] - p[0], 0.0, q[2] - p[2]]));
                    stood += 1;
                }
            }
        }
        (most, deep, stood)
    }

    #[test]
    fn a_figure_with_bones_steps_under_its_path_and_its_feet_stay() {
        let flat = |_: f64| 0.0;
        let up = |x: f64| if x < 0.3 { 0.0 } else if x < 0.8 { 0.17 } else if x < 1.3 { 0.34 } else { 0.51 };
        for (name, glb, feet) in [("person", made::glb(&made::person(false), false), vec![11, 14]), ("sideways", made::glb(&made::person(false), true), vec![11, 14]), ("toy", made::glb(&made::person(true), false), vec![5, 6]), ("dog", made::glb(&made::dog(), false), vec![4, 7, 10, 13])] {
            for (way, inside, floor) in [("flat", walker("path=\"-2 0 0, 2 0 0\" does=\"walk\""), &flat as &dyn Fn(f64) -> f64), ("stairs", format!("{STAIRS}{}", walker("path=\"-2 0 0, 2 0 0\" ground does=\"walk\"")), &up)] {
                if way == "stairs" && name != "person" {
                    continue;
                }
                let w = world(name, &glb, &inside).unwrap();
                for foot in &feet {
                    let (most, deep, stood) = slides(&w, *foot, floor);
                    assert!(stood > 100 && most < 0.009 && deep < 0.03, "{name} {way} foot {foot}: slides {most}, {deep} in the floor, stood {stood}");
                }
                assert!(w.figures().all(|f| f.wrong().is_empty() && f.told().contains("no foot slides")), "{:?}", w.figures().map(|f| (f.told().to_string(), f.wrong().to_vec())).collect::<Vec<_>>());
                let far = |t: f64| corners(&w, 0, t).iter().map(|p| p[0]).sum::<f64>() / 8.0;
                assert!(far(4.9) - far(0.0) > 3.9);
            }
        }
        let glb = made::glb(&made::person(false), false);
        let w = world("bare", &glb, &walker("path=\"-2 0 0, 2 0 0\"").replace("fit=\"none\"", "fit=\"none\" play=\"none\""));
        assert!(w.unwrap().figures().next().is_none());
    }

    #[test]
    fn knees_bend_one_way_and_a_clip_beside_does_keeps_the_rest() {
        let glb = made::glb(&made::person(false), false);
        let way = "path=\"-2 0 0, 2 0 0\" ";
        let w = |who: &str, more: &str| world(who, &glb, &walker(&format!("{way}{more}"))).unwrap();
        let (alone, both, clip) = (w("alone", "does=\"walk\""), w("both", "does=\"walk\" play=\"Nod\""), w("clip", "play=\"Nod\""));
        let nod = |w: &World, t: f64| crate::bodies::sub(corners(w, 2, t)[7], corners(w, 2, t)[2]);
        let apart = |a: [f64; 3], b: [f64; 3]| far(crate::bodies::sub(a, b));
        let mut bent = 0.0f64;
        for k in 0..280 {
            let t = k as f64 / 60.0;
            for (w, thigh) in [(&alone, 9), (&alone, 12), (&both, 9), (&both, 12)] {
                let bone = |piece: usize| {
                    let p = corners(w, piece, t);
                    let end = |k: [usize; 4]| k.iter().fold([0.0; 3], |a, k| crate::bodies::add(a, p[*k]));
                    crate::bodies::sub(end([0, 1, 4, 5]), end([2, 3, 6, 7]))
                };
                let (a, b) = (bone(thigh), bone(thigh + 1));
                let angle = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]).to_degrees();
                assert!((-100.0..2.0).contains(&angle), "a knee bends by {angle} at {t}");
                bent = bent.min(angle);
            }
            assert!(apart(nod(&alone, t), nod(&alone, 0.0)) < 1e-3, "the head moves at {t}");
            let (a, b) = (nod(&both, t), nod(&clip, t));
            assert!((a[1] - b[1]).abs() + (a[0].hypot(a[2]) - b[0].hypot(b[2])).abs() < 1e-3, "the clip is lost at {t}: {a:?} {b:?}");
        }
        assert!(bent < -25.0, "{bent}");
        assert!(apart(nod(&both, 0.5), nod(&both, 0.0)) > 0.05);
        for foot in [11, 14] {
            let (most, _, stood) = slides(&both, foot, &|_| 0.0);
            assert!(stood > 100 && most < 0.009, "{most} {stood}");
        }
    }

    #[test]
    fn a_head_points_at_what_it_looks_at() {
        let at = |x: f64, y: f64, z: f64| format!("<mesh id=\"ball\" shape=\"sphere\" size=\"0.1\" pos=\"{x} {y} {z}\"></mesh>");
        let aim = |w: &World, t: f64, to: [f64; 3]| {
            let p = corners(w, if w.things.iter().any(|t| t.rig.as_ref().is_some_and(|r| r.bones().len() == 14)) { 1 } else { 2 }, t);
            let mean = |k: [usize; 4]| crate::bodies::mul(k.iter().fold([0.0; 3], |a, k| crate::bodies::add(a, p[*k])), 0.25);
            let (rear, face) = (mean([0, 1, 2, 3]), mean([4, 5, 6, 7]));
            let eye = crate::bodies::mul(crate::bodies::add(rear, face), 0.5);
            let (a, b) = (crate::bodies::unit(crate::bodies::sub(face, rear)), crate::bodies::unit(crate::bodies::sub(to, eye)));
            crate::bodies::dot(a, b).clamp(-1.0, 1.0).acos().to_degrees()
        };
        for (name, glb) in [("person", made::glb(&made::person(false), false)), ("toy", made::glb(&made::person(true), false)), ("dog", made::glb(&made::dog(), false))] {
            for (how, to) in [("does=\"look #ball 1s, look none 3s\" play=\"none\"", [1.2, 1.9, 1.5]), ("does=\"look #ball 1s, look none 3s\" play=\"Nod\"", [-1.0, 0.4, 1.6]), ("does=\"walk, look #ball 1s, look none 3s\" path=\"0 0 -2, 0 0 0\"", [1.4, 1.6, 2.0])] {
                let seat = if how.contains("path") { "" } else { "pos=\"0 0 0\"" };
                let page = format!("{}{}", at(to[0], to[1], to[2]), walker(&format!("{seat} {how}")).replace(if seat.is_empty() { "" } else { " time=\"4s\" turn" }, ""));
                let w = world(&format!("look-{name}"), &glb, &page).unwrap();
                for t in [1.6, 2.2, 2.9] {
                    assert!(aim(&w, t, to) < 2.0, "{name} {how} at {t}: off by {}", aim(&w, t, to));
                }
                assert!(aim(&w, 0.0, to) > 15.0 && aim(&w, 4.0, to) > 15.0, "{name} {how}");
            }
            let behind = world("behind", &glb, &format!("{}{}", at(0.3, 1.4, -2.0), walker("pos=\"0 0 0\" does=\"look #ball\"").replace(" time=\"4s\" turn", ""))).unwrap();
            assert!(behind.figures().any(|f| f.wrong().iter().any(|w| w.0.contains("can't look at #ball"))), "{name}");
        }
        let glb = made::glb(&made::person(false), false);
        let err = |does: &str| world("lost", &glb, &walker(&format!("pos=\"0 0 0\" does=\"{does}\"")).replace(" time=\"4s\" turn", "")).err().unwrap_or_default();
        assert!(err("look #cup").contains("#cup is not in this world") && err("look #it").contains("the figure itself"));
        assert!(err("look #it 3s, look none 2s").contains("a later time") && err("look #it soon").contains("not a time"));
    }

    #[test]
    fn a_held_thing_stays_in_the_hand() {
        let cup = |x: f64, more: &str| format!("<mesh id=\"cup\" shape=\"cylinder\" size=\"0.08 0.1 0.08\" pos=\"{x} 1.05 0.2\" {more}></mesh>");
        let mean = |p: Vec<[f64; 3]>| crate::bodies::mul(p.iter().fold([0.0; 3], |a, p| crate::bodies::add(a, *p)), 1.0 / p.len() as f64);
        let apart = |a: [f64; 3], b: [f64; 3]| far(crate::bodies::sub(a, b));
        let thing = |w: &World, t: f64| {
            let k = w.things.iter().position(|t| t.head.contains("cup")).unwrap();
            let (lo, hi) = w.extent(&[k], t);
            crate::bodies::mul(crate::bodies::add(lo, hi), 0.5)
        };
        let glb = made::glb(&made::person(false), false);
        let doing = "path=\"-2 0 0, 0 0 0 3s, 0 0 0 3.9s, 0 0 1\" does=\"walk, hold #cup 3.4s\"";
        let w = world("hold", &glb, &format!("{}{}", cup(0.42, ""), walker(doing).replace("\"4s\"", "\"5s\""))).unwrap();
        let told: String = w.figures().map(|f| f.told().to_string()).collect();
        assert!(told.contains("holds #cup from 3.4 s") && w.figures().all(|f| f.wrong().is_empty()), "{told} {:?}", w.figures().flat_map(|f| f.wrong().to_vec()).collect::<Vec<_>>());
        let hand = if told.contains("left hand") { 5 } else { 8 };
        assert!(apart(thing(&w, 0.0), thing(&w, 3.39)) < 1e-3);
        let first = apart(mean(corners(&w, hand, 3.4)), thing(&w, 3.4));
        assert!(first < 0.12, "{first}");
        for k in 0..95 {
            let t = 3.4 + k as f64 / 60.0;
            let now = apart(mean(corners(&w, hand, t)), thing(&w, t));
            assert!(thing(&w, t)[1] > 1.05 - 1e-3, "the cup goes down into its table at {t}");
            assert!((now - first).abs() < 0.004, "{now} and {first} at {t}");
            let (upper, fore) = (corners(&w, hand - 2, t), corners(&w, hand - 1, t));
            let (a, b) = (mean(upper), mean(fore));
            assert!(apart(a, b) > 0.1 && apart(a, b) < 0.27, "the elbow is out of its limits at {t}: {}", apart(a, b));
        }
        let steps: Vec<f64> = (0..280).map(|k| apart(mean(corners(&w, hand, k as f64 / 60.0)), mean(corners(&w, hand, (k + 1) as f64 / 60.0)))).collect();
        assert!(steps.iter().all(|s| *s < 0.08), "the hand jumps: {:?}", steps.iter().copied().fold(0.0, f64::max));
        assert!(apart(thing(&w, 3.4), thing(&w, 4.5)) > 0.1);
        let w = world("short", &glb, &format!("{}{}", cup(1.4, ""), walker(doing).replace("\"4s\"", "\"5s\""))).unwrap();
        assert!(w.figures().any(|f| f.wrong().iter().any(|x| x.0.contains("can't reach #cup") && x.0.contains("short of it"))));
        assert!(apart(thing(&w, 0.0), thing(&w, 4.8)) < 1e-3, "the cup floats");
        let w = world("toy-hold", &made::glb(&made::person(true), false), &format!("{}{}", cup(0.42, ""), walker("pos=\"0 0 0\" does=\"hold #cup\"").replace(" time=\"4s\" turn", ""))).unwrap();
        assert!(w.figures().any(|f| f.told().contains("holds #cup")) && apart(thing(&w, 0.0), thing(&w, 4.0)) < 1e-3 && thing(&w, 0.0)[1] > 0.9);
        let err = |glb: &[u8], more: &str, does: &str| world("no-hold", glb, &format!("{}{}", cup(0.4, more), walker(&format!("pos=\"0 0 0\" does=\"{does}\"")).replace(" time=\"4s\" turn", ""))).err().unwrap_or_default();
        assert!(err(&glb, "falls", "hold #cup 1s").contains("moved by weight"));
        assert!(err(&glb, "", "hold #pot 1s").contains("#pot is not in this world"));
        assert!(err(&made::glb(&made::dog(), false), "", "hold #cup 1s").contains("four legs"));
    }

    #[test]
    fn a_way_too_fast_for_the_legs_is_named_with_the_time_that_fits() {
        let glb = made::glb(&made::person(true), false);
        let said = |time: &str| world("fast", &glb, &walker("path=\"-6 0 0, 6 0 0\" does=\"walk\"").replace("4s", time)).unwrap().figures().flat_map(|f| f.wrong().to_vec()).map(|x| x.0).collect::<Vec<_>>().join("\n");
        let text = said("2s");
        let time = text.split("time=\"").nth(1).and_then(|s| s.split('s').next()).unwrap_or_else(|| panic!("{text}")).to_string();
        assert!(text.contains("faster than legs"), "{text}");
        assert!(time.parse::<f64>().unwrap() > 4.0, "{text}");
        let err = |more: &str| world("still", &glb, &walker(more)).err().unwrap_or_default();
        assert!(err("does=\"walk\" pos=\"0 0 0\"").contains("path=\"-3 0 0, 1 0 0\""));
        assert!(err("does=\"dance\" path=\"-2 0 0, 2 0 0\"").contains("\"dance\" is not known"));
        let block = made::glb(&made::person(false)[..3], false);
        let e = world("block", &block, &walker("does=\"walk\" path=\"-2 0 0, 2 0 0\"")).err().unwrap();
        assert!(e.contains("two or four legs") && e.contains("hips, chest, head"), "{e}");
    }
}
