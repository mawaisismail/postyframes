use super::way::reach;
use super::{Prop, V3, World, cross, dot, sub};
use crate::travel::{Lie, Ride};
use std::collections::HashMap;
use std::sync::Arc;

type Tread = ([V3; 3], bool, usize);

#[derive(Debug)]
pub struct Field {
    cell: f32,
    from: [f32; 2],
    tris: Vec<Tread>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    floor: Option<f32>,
}

impl Field {
    fn new(tris: Vec<Tread>, lo: V3, hi: V3, floor: Option<f32>) -> Field {
        let cell = ((hi[0] - lo[0]).max(hi[2] - lo[2]) / 96.0).max(0.05);
        let from = [lo[0], lo[2]];
        let place = |v: f32, i: usize| ((v - from[i]) / cell).floor() as i32;
        let most = [place(hi[0], 0), place(hi[2], 1)];
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (k, t) in tris.iter().enumerate() {
            let (l, h) = reach(&t.0);
            for i in place(l[0], 0).max(0)..=place(h[0], 0).min(most[0]) {
                for j in place(l[2], 1).max(0)..=place(h[2], 1).min(most[1]) {
                    cells.entry((i, j)).or_default().push(k as u32);
                }
            }
        }
        Field { cell, from, tris, cells, floor }
    }

    fn levels(&self, x: f32, z: f32) -> impl Iterator<Item = (f32, bool, usize)> + '_ {
        let at = (((x - self.from[0]) / self.cell).floor() as i32, ((z - self.from[1]) / self.cell).floor() as i32);
        self.cells.get(&at).into_iter().flatten().filter_map(move |k| {
            let ([a, b, c], wild, who) = &self.tris[*k as usize];
            let all = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
            let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / all;
            let v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / all;
            (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001).then(|| (a[1] + (b[1] - a[1]) * u + (c[1] - a[1]) * v, *wild, *who))
        }).chain(self.floor.map(|y| (y, false, usize::MAX)))
    }

    pub fn under(&self, x: f32, z: f32, top: f32) -> Option<(f32, usize)> {
        self.levels(x, z).filter(|l| l.1 || l.0 <= top).map(|l| (l.0, l.2)).max_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn first(&self, x: f32, z: f32, near: f32) -> Option<(f32, usize)> {
        let wild = self.levels(x, z).filter(|l| l.1).map(|l| (l.0, l.2)).max_by(|a, b| a.0.total_cmp(&b.0));
        wild.or_else(|| self.levels(x, z).map(|l| (l.0, l.2)).min_by(|a, b| (a.0 - near).abs().total_cmp(&(b.0 - near).abs())))
    }
}

pub fn flights(ground: &[f64], dt: f64, pull: f64) -> (Vec<f64>, Vec<(usize, usize)>) {
    let mut out = ground.to_vec();
    let mut air: Vec<(usize, usize)> = vec![];
    if pull <= 0.0 {
        return (out, air);
    }
    let back = ((0.06 / dt).round() as usize).max(1);
    let (mut speed, mut since) = (0.0, 0);
    for k in 1..out.len() {
        let free = out[k - 1] + speed * dt - pull * dt * dt / 2.0;
        if free > ground[k] + 1e-5 {
            out[k] = free;
            speed -= pull * dt;
            match air.last_mut().filter(|a| a.1 + 1 == k) {
                Some(a) => a.1 = k,
                None => air.push((k, k)),
            }
        } else {
            if air.last().is_some_and(|a| a.1 + 1 == k) {
                since = k;
            }
            let m = back.min(k - since);
            speed = if m == 0 { 0.0 } else { (out[k] - out[k - m]) / (m as f64 * dt) };
        }
    }
    (out, air)
}

fn eased(v: &[f64], near: usize) -> Vec<f64> {
    let mut sum = vec![0.0];
    v.iter().for_each(|x| sum.push(sum[sum.len() - 1] + x));
    (0..v.len()).map(|k| {
        let side = near.min(k).min(v.len() - 1 - k);
        (sum[k + side + 1] - sum[k - side]) / (2 * side + 1) as f64
    }).collect()
}

impl World {
    fn treads(&self, k: usize) -> bool {
        let th = &self.things[k];
        let soft = th.leafy || th.sway.is_some() || th.emit.is_some() || th.flame.is_some() || th.sea.is_some() || th.wave.is_some() || th.weave.is_some() || th.live.is_some();
        let away = |a: &Option<crate::physics::Ask>| a.as_ref().is_some_and(|a| a.solid == Some(false) || a.moves());
        !soft && self.stays(th) && !away(&th.ask) && !th.inside.iter().any(|g| away(&self.groups[*g].ask))
    }

    pub(super) fn settle_rides(&self) {
        for r in self.rides.iter().filter(|r| r.ground) {
            if let Some(lie) = self.lie(r) {
                let _ = r.lie.set(lie);
            }
        }
    }

    pub(super) fn trodden(&self) -> Vec<(Vec<String>, Arc<Field>)> {
        self.rides.iter().filter_map(|r| {
            let lie = r.lie.get()?;
            let who = self.bearers(r).0;
            let names = |p: &&Prop| p.named && p.who.iter().any(|k| who.contains(k));
            Some((self.props.iter().filter(names).map(|p| p.name.clone()).collect(), lie.field.clone()))
        }).collect()
    }

    fn lie(&self, r: &Arc<Ride>) -> Option<Lie> {
        let (who, outer) = self.bearers(r);
        let start = self.pose_of(r, &outer, r.at);
        let own: Vec<V3> = self.triangles(&who, r.at).iter().flat_map(|w| w.1).map(|p| start.own(p)).collect();
        if own.is_empty() {
            return None;
        }
        let (lo, hi) = reach(&own);
        let (long, tall, wide) = (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
        let upright = tall > 1.5 * long;
        let (count, dt) = r.beats();
        let frames: Vec<_> = (0..=count).map(|k| self.pose_of(r, &outer, r.at + (k as f64 * dt).min(r.time * (1.0 - 1e-9)))).collect();
        let far = long.max(wide) + 0.1;
        let (a, b) = reach(&frames.iter().map(|f| f.at).collect::<Vec<_>>());
        let (a, b) = (a.map(|v| v - far), b.map(|v| v + far));
        let own: std::collections::HashSet<usize> = who.iter().copied().collect();
        let base: Vec<usize> = (0..self.things.len()).filter(|k| !own.contains(k) && self.treads(*k)).collect();
        let wild = |k: usize| ["shape=\"hills\"", "shape=\"mountain\""].iter().any(|s| self.things[k].head.contains(s));
        let tris = self.triangles(&base, 0.0).into_iter().filter(|w| {
            let (l, h) = reach(&w.1);
            let n = cross(sub(w.1[1], w.1[0]), sub(w.1[2], w.1[0]));
            l[0] <= b[0] && h[0] >= a[0] && l[2] <= b[2] && h[2] >= a[2] && n[1].abs() > 0.05 * dot(n, n).sqrt() && n[1].abs() > 1e-9
        }).map(|w| (w.1, wild(w.0), w.0)).collect();
        let field = Arc::new(Field::new(tris, a, b, self.floor.filter(|_| self.groups.iter().any(|g| g.scenery))));
        let walks = who.iter().any(|k| self.things[*k].figure.is_some());
        let step = if walks {
            0.25 * tall.max(long)
        } else if upright { 0.25 * tall } else { 0.1 * long };
        let near = if upright { 0.15 * tall } else { 0.11 * long };
        let spots: Vec<[f32; 2]> = if upright {
            vec![[0.0, 0.0]]
        } else {
            let (x, z) = ((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0);
            [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0), (0.0, 0.0)].map(|(i, j)| [x + i * 0.32 * long, z + j * 0.38 * wide]).to_vec()
        };
        let mut bare = vec![];
        let mut trod = std::collections::BTreeSet::new();
        let mut was: Vec<Option<f32>> = vec![None; spots.len()];
        let mut lines: Vec<Vec<f64>> = vec![vec![]; spots.len()];
        for (k, f) in frames.iter().enumerate() {
            for (n, s) in spots.iter().enumerate() {
                let old = was[n];
                let look = |d: f32| {
                    let p = [0, 1, 2].map(|i| f.at[i] + f.x[i] * (s[0] + d) + f.z[i] * s[1]);
                    match old {
                        Some(y) => field.under(p[0], p[2], y + step),
                        None => field.first(p[0], p[2], f.at[1]),
                    }
                };
                let mid = look(0.0);
                trod.extend(mid.map(|m| m.1).filter(|k| *k != usize::MAX));
                let mid = mid.map(|m| m.0);
                let look = |d: f32| look(d).map(|m| m.0);
                let part = |i: i32| i as f32 / 4.0;
                let found = if upright {
                    let all: Vec<f32> = (-4..=4).filter_map(|i| look(near * part(i))).collect();
                    (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32)
                } else {
                    (-4..=4).filter_map(|i| look(near * part(i)).map(|y| y - near * (1.0 - (1.0 - part(i) * part(i)).max(0.0).sqrt()))).reduce(f32::max)
                };
                if mid.is_none() && n == spots.len() - 1 {
                    bare.push(k);
                }
                was[n] = mid.or(old);
                lines[n].push(found.or(old).unwrap_or(f.at[1]) as f64);
            }
        }
        if bare.len() == frames.len() {
            return None;
        }
        let raw = lines.clone();
        let mut wheels = vec![];
        let (ground, mut pitch, mut roll) = if upright {
            (lines.remove(0), vec![0.0; count + 1], vec![0.0; count + 1])
        } else {
            let (l, w) = (0.64 * long as f64, 0.76 * wide as f64);
            let x = (lo[0] + hi[0]) as f64 / 2.0;
            let mut out = (vec![], vec![], vec![]);
            lines[..4].iter_mut().for_each(|l| *l = flights(l, dt, r.pull).0);
            wheels = lines[..4].to_vec();
            for k in 0..=count {
                let [a, b, c, d, m] = [0, 1, 2, 3, 4].map(|n| lines[n][k]);
                let (up, side) = ((a + b - c - d) / 2.0 / l.max(1e-6), (a + c - b - d) / 2.0 / w.max(1e-6));
                out.0.push(((a + b + c + d) / 4.0).max(m) - up * x);
                out.1.push(crate::exact::atan2(up, 1.0).to_degrees());
                out.2.push(crate::exact::atan2(side, 1.0).to_degrees());
            }
            out
        };
        let (height, air) = flights(&ground, dt, r.pull);
        for v in [&mut pitch, &mut roll] {
            for (a, b) in &air {
                let (from, to) = (v[a - 1], v[(b + 1).min(count)]);
                for k in *a..=*b {
                    let u = (k + 1 - a) as f64 / (b + 2 - a) as f64;
                    v[k] = from + (to - from) * u * u * (3.0 - 2.0 * u);
                }
            }
            *v = eased(v, (0.05 / dt) as usize);
        }
        let over: Vec<f64> = (0..=count).map(|k| {
            let own = height[k] - ground[k];
            own + wheels.iter().zip(&raw).map(|(w, g)| w[k] - g[k]).reduce(f64::min).unwrap_or(0.0)
        }).collect();
        let mut airs: Vec<(f64, f64, f64)> = vec![];
        let mut from = None;
        for k in 0..=count {
            match (over[k] > 1e-3 && k < count, from) {
                (true, None) => from = Some(k),
                (false, Some(a)) => {
                    let gap = over[a..k].iter().copied().fold(0.0, f64::max);
                    if let Some(l) = airs.last_mut().filter(|l| r.at + a as f64 * dt - l.1 < 0.05) {
                        (l.1, l.2) = (r.at + k as f64 * dt, l.2.max(gap));
                    } else if gap > (0.02 * long.max(tall) as f64).max(0.01) {
                        airs.push((r.at + a as f64 * dt, r.at + k as f64 * dt, gap));
                    }
                    from = None;
                }
                _ => {}
            }
        }
        let rise = height.iter().fold((f64::MAX, f64::MIN), |a, y| (a.0.min(*y), a.1.max(*y)));
        let lift = height.iter().zip(&frames).enumerate().map(|(k, (y, _))| {
            let t = r.at + (k as f64 * dt).min(r.time * (1.0 - 1e-9));
            let p = [r.along(0, t) as f32, 0.0, r.along(2, t) as f32];
            let zero = self.borne_by(&outer, t, p)[1] as f64;
            let one = self.borne_by(&outer, t, [p[0], 1.0, p[2]])[1] as f64;
            (y - zero) / if (one - zero).abs() < 1e-6 { 1.0 } else { one - zero }
        }).collect();
        let bare = bare.first().map(|a| (r.at + *a as f64 * dt, r.at + bare[bare.len() - 1] as f64 * dt));
        Some(Lie { lift, pitch, roll, airs, bare, rise, field, trod: trod.into_iter().collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_throws_it_as_far_as_gravity_says_and_a_kerb_does_not() {
        let dt = 1.0 / 120.0;
        let ground: Vec<f64> = (0..600).map(|k| { let x = k as f64 * dt * 8.0; if (4.0..8.0).contains(&x) { (x - 4.0) * 0.25 } else { 0.0 } }).collect();
        let (y, air) = flights(&ground, dt, 9.81);
        let top = y.iter().copied().fold(0.0, f64::max);
        assert!((top - (1.0 + 2.0 * 2.0 / 2.0 / 9.81)).abs() < 0.03, "{top}");
        let long = air.iter().map(|a| (a.1 + 1 - a.0) as f64 * dt).fold(0.0, f64::max);
        let want = (2.0 + (4.0f64 + 2.0 * 9.81).sqrt()) / 9.81;
        assert!((long - want).abs() < 0.03, "{long} not {want}");
        let hill: Vec<f64> = (0..600).map(|k| 0.3 * (1.0 - crate::exact::cos(k as f64 * dt))).collect();
        let (y, _) = flights(&hill, dt, 9.81);
        assert!(y.iter().zip(&hill).all(|(a, b)| (a - b).abs() < 1e-3));
    }

    #[test]
    fn a_field_gives_the_surface_under_a_thing_and_not_the_roof() {
        let flat = |y: f32| [[[-5.0, y, -5.0], [5.0, y, -5.0], [5.0, y, 5.0]], [[-5.0, y, -5.0], [5.0, y, 5.0], [-5.0, y, 5.0]]];
        let tris: Vec<Tread> = flat(0.0).into_iter().chain(flat(3.0)).map(|t| (t, false, 1)).collect();
        let f = Field::new(tris, [-5.0; 3], [5.0; 3], None);
        assert_eq!((f.first(1.0, 1.0, 0.2), f.first(1.0, 1.0, 2.0), f.under(1.0, 1.0, 0.5), f.under(9.0, 0.0, 0.5)), (Some((0.0, 1)), Some((3.0, 1)), Some((0.0, 1)), None));
        let hill = Field::new(flat(0.0).into_iter().map(|t| (t, false, 1)).chain(flat(3.0).map(|t| (t, true, 2))).collect(), [-5.0; 3], [5.0; 3], None);
        assert_eq!((hill.first(1.0, 1.0, 0.0), hill.under(1.0, 1.0, 0.5)), (Some((3.0, 2)), Some((3.0, 2))));
    }
}
