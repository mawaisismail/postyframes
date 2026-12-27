use super::{Num, V3, View, World, add, cross, dot, mul, nums, sub};
use crate::steam::{Air, Behind, Cover, Mouth, Plume, Seat, mouth, target};
use std::sync::{Mutex, OnceLock};

pub struct Steam {
    who: Vec<usize>,
    chain: Vec<usize>,
    at: Option<V3>,
    on: String,
    air: Air,
    seat: OnceLock<Option<Pin>>,
    ready: Option<Num>,
    narrow: f32,
    light: OnceLock<Behind>,
}

struct Pin {
    who: Option<usize>,
    mid: V3,
    sides: [V3; 2],
    scale: f32,
    tall: f32,
    from: &'static str,
}

struct Stand {
    seat: Seat,
    plume: Plume,
    far: f32,
}

impl Steam {
    pub(super) fn read(c: scraper::ElementRef, inside: &[usize], order: usize) -> Result<Steam, String> {
        let g = |k: &str| c.value().attr(k);
        let at = g("at").map(|v| -> Result<V3, String> {
            let n = nums(v, 3, 0.0).ok().filter(|n| v.split_whitespace().count() == 3 && n.iter().all(|n| matches!(n, Num::Still(_))));
            n.map(|n| [0, 1, 2].map(|i| n[i].at(0.0))).ok_or_else(|| format!("<steam> at=\"{v}\" is the point where it starts, three plain numbers like at=\"0.4 2.1 0\". With on they are counted on that thing"))
        }).transpose()?;
        let point = target(c).filter(|_| at.is_none()).and_then(|e| e.value().attr("data-steam")).and_then(|v| nums(v, 5, 1.0).ok());
        if at.is_none() && g("on").is_none() {
            return Err("<steam> needs on, the id of the thing it rises from, like <steam on=\"#cup\"/>, or a point, like <steam at=\"0 1 0\"/>".into());
        }
        Ok(Steam {
            who: vec![],
            chain: inside.to_vec(),
            at: at.or(point.as_ref().map(|n| [0, 1, 2].map(|i| n[i].at(0.0)))),
            narrow: point.as_ref().map_or(1.0, |n| n[4].at(0.0)),
            ready: point.and_then(|mut n| { n.truncate(4); n.pop() }),
            on: g("on").map_or("its point".to_string(), |v| format!("#{}", v.trim().trim_start_matches('#'))),
            air: Air::read(c, order)?,
            seat: OnceLock::new(),
            light: OnceLock::new(),
        })
    }
}

fn frame(c: &[V3; 8]) -> [V3; 4] {
    let axis = |k: usize| {
        let d = sub(c[k], c[0]);
        if dot(d, d) > 1e-10 { d } else { [0.0; 3] }
    };
    [c[0], axis(1), axis(2), axis(4)]
}

fn shares([o, x, y, z]: &[V3; 4], p: V3) -> V3 {
    let own = |a: &V3, b: &V3, c: &V3| if dot(*a, *a) > 0.0 { *a } else {
        let n = cross(*b, *c);
        let l = dot(n, n).sqrt();
        if l > 1e-9 { mul(n, 1.0 / l) } else { [0.0; 3] }
    };
    let (x, y, z) = (own(x, y, z), own(y, z, x), own(z, x, y));
    let d = sub(p, *o);
    let all = dot(x, cross(y, z));
    if all.abs() < 1e-12 {
        return [0.5; 3];
    }
    [dot(d, cross(y, z)) / all, dot(x, cross(d, z)) / all, dot(x, cross(y, d)) / all]
}

fn spread([_, x, y, z]: &[V3; 4]) -> f32 {
    [x, y, z].iter().map(|a| dot(**a, **a)).sum::<f32>().sqrt()
}

impl World {
    pub(super) fn steams(&mut self, list: Vec<(Steam, Option<String>)>) -> Result<(), String> {
        for (mut s, on) in list {
            if let Some(on) = on {
                let name = format!("#{}", on.trim().trim_start_matches('#'));
                let Some(p) = self.props.iter().find(|p| p.named && p.name == name) else {
                    let known: Vec<&str> = self.props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect();
                    return Err(format!("<steam> on=\"{on}\" is not in this world. {}", if known.is_empty() { "Give the thing an id, like <thing name=\"cup\" id=\"cup\"/>".to_string() } else { format!("It has {}", known.join(", ")) }));
                };
                s.who = p.who.clone();
                let chain = |k: usize| {
                    let inside = &self.things[k].inside;
                    inside.iter().position(|g| self.groups[*g].id.as_deref() == Some(&name[1..])).map(|i| inside[i..].to_vec())
                };
                s.chain = p.who.first().and_then(|k| chain(*k)).unwrap_or_default();
            }
            self.steam.push(s);
        }
        Ok(())
    }

    fn pinned(&self, s: &Steam) -> Option<Pin> {
        let solid = |k: &usize| { let th = &self.things[*k]; th.emit.is_none() && th.flame.is_none() && th.sea.is_none() };
        let who: Vec<usize> = s.who.iter().copied().filter(solid).collect();
        let begin = s.air.show.0.max(0.0) as f64;
        let times = [begin, begin + 0.5, begin + 1.0, begin + 2.0, begin + 4.0].map(|t| (t, self.at_all(t)));
        let largest = |k: usize| times.iter().map(|(t, at)| spread(&frame(&self.corners(k, *t, at)))).filter(|v| v.is_finite()).fold(0.0, f32::max);
        let Some((anchor, _)) = who.iter().map(|k| (*k, largest(*k))).max_by(|a, b| a.1.total_cmp(&b.1)) else {
            let r = 0.25 * s.air.size;
            return Some(Pin { who: None, mid: s.at?, sides: [[r, 0.0, 0.0], [0.0, 0.0, r]], scale: 1.0, tall: 0.0, from: "the point given" });
        };
        let poses = times.each_ref().map(|(t, at)| { let f = frame(&self.corners(anchor, *t, at)); (*t, spread(&f), f[2][1] / dot(f[2], f[2]).sqrt().max(1e-6)) });
        let most = poses.iter().map(|p| p.1).fold(0.0, f32::max);
        let t = poses.iter().filter(|p| p.1 >= most * 0.95).fold((begin, 0.0f32, f32::MIN), |a, p| if p.2 > a.2 + 1e-3 { *p } else { a }).0;
        let mut pick = vec![false; self.things.len()];
        who.iter().for_each(|k| pick[*k] = true);
        let tris: Vec<[V3; 3]> = self.any_of(t, false, Some(&pick), true).iter().map(|l| l.p).collect();
        let groups = self.at_all(t);
        let at = s.at.map(|p| if s.chain.is_empty() {
            let th = &self.things[anchor];
            let of = |v: &[Num]| -> V3 { [0, 1, 2].map(|i| v[i].at(t)) };
            let k = of(&th.scale);
            self.outward(anchor, add(super::turned([0, 1, 2].map(|i| p[i] * k[i]), of(&th.turn)), of(&th.pos)), &groups)
        } else {
            self.raised(&s.chain, p, &groups)
        });
        let Mouth { mid, sides, tall, from } = mouth(&tris, at)?;
        let from = if s.ready.is_some() { "the place its own data names" } else if at.is_some() { "the point given" } else { from };
        let f = frame(&self.corners(anchor, t, &groups));
        Some(Pin { who: Some(anchor), mid: shares(&f, mid), sides: sides.map(|d| shares(&f, add(mid, d))), scale: spread(&f), tall, from })
    }

    fn raised(&self, chain: &[usize], p: V3, at: &[[V3; 3]]) -> V3 {
        chain.iter().fold(p, |v, g| {
            let [pos, turn, k] = at[*g];
            add(super::turned([v[0] * k[0], v[1] * k[1], v[2] * k[2]], turn), pos)
        })
    }

    fn standing(&self, s: &Steam, t: f64, view: &View) -> Option<Stand> {
        let pin = s.seat.get_or_init(|| self.pinned(s)).as_ref()?;
        let groups = self.at_all(t);
        let (mid, sides, tall) = match pin.who {
            None => {
                let mid = self.raised(&s.chain, pin.mid, &groups);
                (mid, pin.sides.map(|d| sub(self.raised(&s.chain, add(pin.mid, d), &groups), mid)), pin.tall)
            }
            Some(k) => {
                let f = frame(&self.corners(k, t, &groups));
                if spread(&f) < 0.02 * pin.scale {
                    return None;
                }
                let [o, x, y, z] = f;
                let place = |k: V3| add(o, add(mul(x, k[0]), add(mul(y, k[1]), mul(z, k[2]))));
                let mid = place(pin.mid);
                (mid, pin.sides.map(|d| sub(place(d), mid)), pin.tall * spread(&f) / pin.scale)
            }
        };
        let flat = view.fwd[0].hypot(view.fwd[2]);
        if flat < 0.05 {
            return None;
        }
        let along = [view.fwd[0] / flat, 0.0, view.fwd[2] / flat];
        let reach = |n: V3| dot(sides[0], n).hypot(dot(sides[1], n));
        let small = sides.iter().map(|d| dot(*d, *d).sqrt()).fold(f32::MAX, f32::min);
        let half = reach(view.right).max(1e-4);
        let deep = reach(along) * (-view.fwd[1] / flat).clamp(0.0, 1.5);
        let (plume, eddy) = s.air.plume(half, deep, small, tall, s.narrow);
        let far = dot(sub(mid, view.eye), view.fwd);
        (far > 0.05).then_some(Stand { seat: Seat { eye: view.eye, fwd: view.fwd, up: view.up, right: view.right, f: view.f, aspect: view.aspect, mid, eddy }, plume, far })
    }

    fn shone(&self, t: f64, p: V3) -> V3 {
        let air = self.air(t).0;
        let mut out = [0, 1, 2].map(|c| 0.42 * air.sky[c] + 0.62 * air.sunlight[c]);
        for l in self.lamps.iter().filter(|l| l.show.is_none_or(|(a, b)| t >= a && t < b)) {
            let mut at: V3 = [0, 1, 2].map(|i| l.pos[i].at(t));
            let mut to = l.cone.as_ref().map(|c| -> V3 { [0, 1, 2].map(|i| c.0[i].at(t)) });
            let mut power = l.power.at(t).max(0.0) * l.grow.at(t).clamp(0.0, 1.5);
            for g in &l.inside {
                let [pos, turn, k] = self.group(*g, t);
                let place = |p: V3| add(super::turned([p[0] * k[0], p[1] * k[1], p[2] * k[2]], turn), pos);
                (at, to) = (place(at), to.map(place));
                let g = &self.groups[*g];
                power *= if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) };
            }
            let way = sub(p, at);
            let far = dot(way, way).sqrt().max(1e-4);
            let q = far / l.reach.at(t).max(0.01);
            if q >= 1.0 {
                continue;
            }
            let fall = match l.cone.as_ref().zip(to) {
                Some(((_, cone, _), to)) => {
                    let d = sub(to, at);
                    let near = dot(way, d) / (far * dot(d, d).sqrt().max(1e-4));
                    let edge = (cone.at(t) / 2.0).clamp(1.0, 80.0).to_radians();
                    super::smooth(edge.cos(), (edge * 0.72).cos(), near) * 0.7 / (1.0 + 6.0 * q * q)
                }
                None => 1.35 / (0.8 + 5.0 * q * q),
            };
            let power = 0.7 * power * fall * (1.0 - q * q).powi(2);
            out = [0, 1, 2].map(|c| out[c] + l.color[c] * power);
        }
        out
    }

    fn ground(&self, s: &Steam) -> Behind {
        let (w, h) = if self.wide > 1.0 { (160, (160.0 / self.wide) as usize) } else { ((160.0 * self.wide) as usize, 160) };
        let begin = s.air.show.0.max(0.0) as f64;
        let mut out = Behind::new();
        for t in [begin + 0.7, begin + 2.0] {
            let view = self.view(t, w, h);
            let Some(st) = self.standing(s, t, &view) else { continue };
            out.lit = self.shone(t, add(st.seat.mid, [0.0, st.seat.eddy, 0.0]));
            let Some(c) = st.seat.cover(&st.plume.whole(), t as f32, w, h) else { continue };
            let px = self.paint(t, w, h, true, None, None);
            for (p, a) in px.chunks_exact(4).zip(&c.a) {
                out.add(p, a * p[3] as f32 / 255.0);
            }
        }
        out
    }

    pub(super) fn steamed(&self, t: f64, w: usize, h: usize, rough: bool) -> Vec<u8> {
        if self.steam.is_empty() {
            return self.paint(t, w, h, rough, None, None);
        }
        let far = Mutex::new(vec![]);
        let mut out = self.paint(t, w, h, rough, None, Some(&far));
        let near = far.into_inner().unwrap_or_default();
        let view = self.view(t, w, h);
        let (fades, groups): (Vec<f32>, Vec<f32>) = (self.fades(t), self.groups.iter().map(|g| if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }).collect());
        let mut all: Vec<(&Steam, Stand)> = self.steam.iter().filter_map(|s| Some((s, self.standing(s, t, &view)?))).collect();
        all.sort_by(|a, b| b.1.far.total_cmp(&a.1.far));
        let lens = self.focused(t, view.eye, view.focus, view.fwd, h);
        for (s, st) in all {
            let power = match s.seat.get().and_then(|p| p.as_ref()).and_then(|p| p.who) {
                Some(k) => fades[k],
                None => s.chain.iter().map(|g| groups[*g]).product(),
            } * s.ready.as_ref().map_or(1.0, |n| n.at(t).clamp(0.0, 1.0));
            if power <= 0.0 || s.air.strength <= 0.0 {
                continue;
            }
            let Some(mut c) = st.seat.cover(&st.plume, t as f32, w, h) else { continue };
            if let Some(l) = &lens {
                let r = ((1.0 - l.far / st.far).clamp(0.0, 1.0) * l.wide / c.step as f32).round() as usize;
                if r > 0 {
                    c.soften(r);
                }
            }
            let behind = s.light.get_or_init(|| self.ground(s));
            c.lay(&mut out, &near, w, h, &s.air.tone(behind.light(), behind.lit), power);
        }
        out
    }

    pub fn steam_facts(&self, long: f64, w: usize, h: usize) -> Vec<(String, f64, f64)> {
        let mut out = vec![];
        for s in &self.steam {
            let (from, to) = ((s.air.show.0.max(0.0) as f64), (s.air.show.1 as f64).min(long));
            let steep: Vec<(f64, f64)> = (0..).map(|i| from + i as f64 * 0.25).take_while(|t| *t < to).map(|t| (t, (-self.view(t, w, h).fwd[1]).clamp(-1.0, 1.0).asin().to_degrees() as f64)).filter(|x| x.1 > 50.0).collect();
            let name = s.air.name();
            if let (Some(a), Some(b)) = (steep.first(), steep.last()) {
                let most = steep.iter().map(|x| x.1).fold(0.0, f64::max);
                out.push((format!("the camera looks down on the {name} by up to {most:.0} degrees. It is drawn as an upright sheet that faces the camera, so from above 50 degrees it looks short and flat"), a.0, b.0 + 0.25));
            }
        }
        out
    }

    pub fn steams_here(&self) -> bool {
        !self.steam.is_empty()
    }

    pub fn steam_seen(&self, t: f64, w: usize, h: usize) -> Vec<(String, Cover)> {
        let view = self.view(t, w, h);
        let cover = |s: &Steam| Some((format!("the {} on {}", s.air.name(), s.on), self.standing(s, t, &view)?.seat.cover(&self.standing(s, t, &view)?.plume, t as f32, w, h)?));
        self.steam.iter().filter_map(cover).collect()
    }

    pub fn steam_shades(&self, w: usize, h: usize) -> Vec<(String, f32, &'static str)> {
        self.steam.iter().map(|s| {
            let begin = s.air.show.0.max(0.0) as f64;
            let most = [1.0, 2.0].iter().filter_map(|a| {
                let st = self.standing(s, begin + a, &self.view(begin + a, w, h))?;
                Some(st.seat.cover(&st.plume.whole(), (begin + a) as f32, w, h)?.a.into_iter().fold(0.0, f32::max))
            }).fold(0.0, f32::max);
            (format!("the {} on {}", s.air.name(), s.on), s.air.shade(s.light.get_or_init(|| self.ground(s)), most), s.seat.get().and_then(|p| p.as_ref()).map_or("its top", |p| p.from))
        }).collect()
    }
}
