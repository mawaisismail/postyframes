use super::World;
use super::fall::{Seat, turn_of};
use crate::bodies::{Body, Part, Q, RATE, V, add, dot, len, mul, rot, sub};
use crate::figure::{self, Build, Deed, M, Stance, Steps, Tread, back, deeds, joined, put, shift};
use crate::kinds::{Gait, Site, facts, stride};
use crate::model::Rig;
use crate::rules::EARTH;

pub struct Figure {
    build: Build,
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
    let settle = rig.fit().0[1] as f64 - build.floor;
    if arms {
        rig.stop();
    }
    let unsure = build.front.is_none() && g("path").is_some() && g("turn").is_some_and(|t| t.trim().is_empty());
    Ok(Some(Figure { build, walks, arms, unsure, settle, steps: None, told: String::new(), wrong: vec![] }))
}

impl Figure {
    pub fn front(&self) -> Option<String> {
        self.build.front.map(|f| if f[0].abs() > f[2].abs() { if f[0] > 0.0 { "+x" } else { "-x" } } else if f[2] > 0.0 { "+z" } else { "-z" }.to_string())
    }

    pub fn bend(&self, t: f64, now: &mut [M]) {
        let Some(s) = &self.steps else { return };
        let x = (t * RATE).clamp(0.0, (s.dip.len() - 1) as f64);
        let (i, j) = (x.floor() as usize, (x.floor() as usize + 1).min(s.dip.len() - 1));
        let u = x - i as f64;
        let mix = |a: f64, b: f64| a + (b - a) * u;
        let feet: Vec<M> = s.feet.iter().map(|f| std::array::from_fn(|r| std::array::from_fn(|c| mix(f[i].foot[r][c], f[j].foot[r][c])))).collect();
        let gone: Vec<f64> = s.feet.iter().map(|f| mix(f[i].gone, f[j].gone)).collect();
        self.build.pose(now, &Stance { feet: &feet, gone: &gone, dip: mix(s.dip[i], s.dip[j]), swing: s.swing, bend: 0.12 + s.bend * mix(s.busy[i], s.busy[j]).min(1.0), arms: self.arms });
        let up = shift([0.0, self.settle, 0.0]);
        now.iter_mut().for_each(|m| *m = joined(&up, m));
    }
}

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
            let w = stride("walk", &name, 0, Gait { phase, beat: Some(beat), lift: None, weight: 0.0 }, 1, &site, &[], EARTH, &ground)?;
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
            let off = b.pose(&mut now, &Stance { feet: &feet, gone: &gone, dip: steps.dip[k], swing: 0.0, bend: 0.0, arms: false });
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
            f.wrong.push((format!("a foot of {name} slides by {} at {} s: its leg is too short for that step. Make the steps of the ground lower, or the way slower", neat(slip.0), neat(t)), t, t));
        }
        let (lo, hi) = fixed.iter().fold((f64::MAX, f64::MIN), |a, y| (a.0.min(*y), a.1.max(*y)));
        if field.is_none() && hi - lo > 0.1 * leg {
            f.wrong.push((format!("{name} walks up or down by {}, but its feet do not know the ground. Add ground to its path: y in the points is then the height over it", neat(hi - lo)), 0.0, long));
        }
        if f.unsure {
            f.wrong.push((format!("which side of {name} is its front can't be told from its bones, so +x is taken: look at it. If it goes sideways, give path and turn to a <group> and turn the model inside it: <group path=\"…\" turn><model … turn=\"0 90 0\" does=\"walk\"/></group>"), 0.0, long));
        }
        f.steps = Some(steps);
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
        for (name, glb, feet) in [("person", made::glb(&made::person(false), false), vec![5, 11]), ("sideways", made::glb(&made::person(false), true), vec![5, 11]), ("toy", made::glb(&made::person(true), false), vec![3, 5]), ("dog", made::glb(&made::dog(), false), vec![4, 7, 10, 13])] {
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
        let top = |p: Vec<[f64; 3]>| crate::bodies::mul([2, 3, 6, 7].iter().fold([0.0; 3], |a, k| crate::bodies::add(a, p[*k])), 0.25);
        let nod = |w: &World, t: f64| crate::bodies::sub(corners(w, 2, t)[7], corners(w, 2, t)[2]);
        let apart = |a: [f64; 3], b: [f64; 3]| far(crate::bodies::sub(a, b));
        let mut bent = 0.0f64;
        for k in 0..280 {
            let t = k as f64 / 60.0;
            for (w, thigh) in [(&alone, 3), (&alone, 9), (&both, 3), (&both, 9)] {
                let (hip, knee, foot) = (top(corners(w, thigh, t)), top(corners(w, thigh + 1, t)), top(corners(w, thigh + 2, t)));
                let (a, b) = (crate::bodies::sub(knee, hip), crate::bodies::sub(foot, knee));
                let angle = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]).to_degrees();
                assert!((-100.0..2.0).contains(&angle), "a knee bends by {angle} at {t}");
                bent = bent.min(angle);
            }
            assert!(apart(nod(&alone, t), nod(&alone, 0.0)) < 1e-3, "the head moves at {t}");
            assert!(apart(nod(&both, t), nod(&clip, t)) < 1e-3, "the clip is lost at {t}");
        }
        assert!(bent < -25.0, "{bent}");
        assert!(apart(nod(&both, 0.5), nod(&both, 0.0)) > 0.05);
        for foot in [5, 11] {
            let (most, _, stood) = slides(&both, foot, &|_| 0.0);
            assert!(stood > 100 && most < 0.009, "{most} {stood}");
        }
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
