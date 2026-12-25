use super::{Num, Prop, SHOT_RATE, V3, World, dot, sub};

pub struct Stray {
    pub name: String,
    pub at: f64,
    pub from: f64,
    pub to: f64,
    pub long: f64,
    pub least: f64,
}

impl World {
    pub fn clouds(&self, prop: usize, t: f64) -> Vec<Vec<[f64; 3]>> {
        let Some(p) = self.props.get(prop) else { return vec![] };
        let solid = |k: &usize| { let th = &self.things[*k]; th.emit.is_none() && th.flame.is_none() && th.sea.is_none() };
        let mut who: Vec<usize> = p.who.iter().copied().filter(solid).collect();
        if who.is_empty() {
            who = p.who.clone();
        }
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        let all = self.places_only(|| self.any_of(t, true, Some(&pick), true));
        let mut part = vec![usize::MAX; self.things.len()];
        who.iter().enumerate().rev().for_each(|(i, k)| part[*k] = i);
        let many = |p: &[V3; 3]| if p[0] == p[1] && p[1] == p[2] { 1 } else { 3 };
        let mut count = vec![0; who.len()];
        all.of(|_| true).filter(|l| part[l.who] < who.len()).for_each(|l| count[part[l.who]] += many(&l.p));
        let step: Vec<usize> = count.iter().map(|n| n / 1500 + 1).collect();
        let mut out: Vec<Vec<[f64; 3]>> = count.iter().zip(&step).map(|(n, s)| Vec::with_capacity(n.div_ceil(*s))).collect();
        let mut seen = vec![0; who.len()];
        for l in all.of(|_| true).filter(|l| part[l.who] < who.len()) {
            let i = part[l.who];
            for p in &l.p[..many(&l.p)] {
                if seen[i] % step[i] == 0 {
                    out[i].push(p.map(f64::from));
                }
                seen[i] += 1;
            }
        }
        out.retain(|c| !c.is_empty());
        out
    }

    pub(super) fn places_only<T>(&self, make: impl FnOnce() -> T) -> T {
        super::PLAIN.set(true);
        let out = make();
        super::PLAIN.set(false);
        out
    }

    pub fn strays(&self, w: usize, h: usize) -> Vec<Stray> {
        const RATE: f64 = 15.0;
        let fell = |k: &usize| self.things[*k].inside.iter().any(|g| matches!(self.groups[*g].pos[0], Num::Path(..)));
        let mut out = vec![];
        for (n, s) in self.shots.iter().enumerate().filter(|(_, s)| s.lead.is_some() && !super::way::follows(s)) {
            let aimed = |p: &&Prop| p.named && !p.who.is_empty() && p.who.iter().all(|k| s.keys.iter().any(|o| o.contains(k))) && p.who.iter().any(fell);
            let all: Vec<&Prop> = self.props.iter().filter(aimed).collect();
            let end = self.shots.get(n + 1).map_or(s.end, |x| x.at);
            for p in all.iter().filter(|p| !all.iter().any(|o| o.who.len() > p.who.len() && p.who.iter().all(|k| o.who.contains(k)))) {
                let pick: Vec<bool> = (0..self.things.len()).map(|k| p.who.contains(&k)).collect();
                let mut lost: Option<Stray> = None;
                let down = self.landing(&p.who).unwrap_or(0.0);
                for i in 0..((end - s.at).max(0.0) * RATE) as usize {
                    let t = s.at + i as f64 / RATE;
                    if t < down {
                        continue;
                    }
                    let v = self.view(t, w, h);
                    let shown = |points: &mut dyn Iterator<Item = V3>| {
                        let (mut b, mut behind) = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], false);
                        for p in points {
                            let d = sub(p, v.eye);
                            let z = dot(d, v.fwd);
                            behind |= z <= 0.05;
                            let (x, y) = (dot(d, v.right) * v.f / v.aspect / z.max(0.05), dot(d, v.up) * v.f / z.max(0.05));
                            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                        }
                        if b[2] <= b[0] || b[3] <= b[1] {
                            return None;
                        }
                        let side = |a: f32, b: f32| (b.min(1.0) - a.max(-1.0)).max(0.0) / (b - a);
                        Some(if behind { 0.0 } else { side(b[0], b[2]) * side(b[1], b[3]) })
                    };
                    let k = ((t - s.at) * SHOT_RATE).round() as usize;
                    let planned = s.sets.iter().filter_map(|x| x.get(k.min(x.len().saturating_sub(1)))).flatten().copied();
                    if shown(&mut { planned }).is_none_or(|v| v < 0.95) {
                        continue;
                    }
                    let fades = self.fades(t);
                    let now = self.set_of(t, true, Some(&pick));
                    let Some(part) = shown(&mut now.iter().filter(|l| fades[l.who] > 0.05).flat_map(|l| l.p)).filter(|v| *v < 0.75) else { continue };
                    let l = lost.get_or_insert(Stray { name: p.name.clone(), at: s.at, from: t, to: t, long: 0.0, least: 1.0 });
                    (l.to, l.long, l.least) = (t + 1.0 / RATE, l.long + 1.0 / RATE, l.least.min(part as f64));
                }
                out.extend(lost.filter(|l| l.long >= 0.5));
            }
        }
        out
    }

    pub fn angle(&self, t: f64) -> f64 {
        self.fov.at(t) as f64
    }

    pub fn own(&self, prop: usize) -> Option<f32> {
        self.props.get(prop).and_then(|p| p.own)
    }

    pub fn alive(&self, prop: usize) -> bool {
        self.props.get(prop).is_some_and(|p| p.who.iter().all(|k| { let th = &self.things[*k]; th.emit.is_some() || th.flame.is_some() || th.sea.is_some() }))
    }

    pub fn faded(&self, prop: usize, t: f64) -> f64 {
        let all = self.fades(t);
        self.props.get(prop).map_or(0.0, |p| p.who.iter().map(|k| all[*k]).fold(0.0, f32::max) as f64)
    }
}
