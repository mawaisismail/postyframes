use super::{V3, World};
use std::collections::{BTreeMap, BTreeSet};

const CELLS: usize = 48;
const PACE: f64 = 0.25;
const FOOT: f32 = 0.6;
const SLAB: f32 = 8.0;

pub struct Loose {
    pub from: f64,
    pub to: f64,
    pub who: String,
    pub gap: Option<(f32, String)>,
    pub seen: f32,
    pub kind: String,
    pub free: f64,
}

pub struct Inside {
    pub from: f64,
    pub to: f64,
    pub a: String,
    pub b: String,
    pub part: f32,
    pub way: V3,
}

pub struct Edge {
    pub from: f64,
    pub to: f64,
    pub who: String,
    pub on: String,
    pub part: f32,
}

struct Unit {
    who: Vec<usize>,
    solid: bool,
    ready: bool,
    told: bool,
    name: String,
}

type Bounds = (V3, V3);
#[derive(Clone, Default)]
struct Found {
    ties: Vec<usize>,
    under: Option<(f32, usize)>,
    inside: Vec<(usize, f32, V3)>,
    foot: Option<(f32, usize)>,
}

type Side = Vec<BTreeMap<usize, Vec<f32>>>;

fn grid(all: &[(usize, [V3; 3])], area: &Bounds, axis: usize) -> Side {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let n = CELLS as f32;
    let step = [u, v].map(|c| ((area.1[c] - area.0[c]) / n).max(1e-6));
    let mut out: Side = vec![BTreeMap::new(); CELLS * CELLS];
    for (who, p) in all {
        let q = p.map(|p| [(p[u] - area.0[u]) / step[0] - 0.5013, (p[v] - area.0[v]) / step[1] - 0.4987]);
        let full = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if full.abs() < 1e-9 {
            continue;
        }
        let range = |c: usize| {
            let (a, b) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[c]), b.max(p[c])));
            (a.ceil().max(0.0) as usize, b.floor().min(n - 1.0))
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        if x1 < 0.0 || y1 < 0.0 {
            continue;
        }
        for y in y0..=y1 as usize {
            for x in x0..=x1 as usize {
                let d = [x as f32, y as f32];
                let b = ((d[0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (d[1] - q[0][1])) / full;
                let c = ((q[1][0] - q[0][0]) * (d[1] - q[0][1]) - (d[0] - q[0][0]) * (q[1][1] - q[0][1])) / full;
                if b >= 0.0 && c >= 0.0 && b + c <= 1.0 {
                    out[y * CELLS + x].entry(*who).or_default().push(p[0][axis] * (1.0 - b - c) + p[1][axis] * b + p[2][axis] * c);
                }
            }
        }
    }
    out.iter_mut().flat_map(|c| c.values_mut()).for_each(|z| z.sort_by(f32::total_cmp));
    out
}

fn filled(z: &[f32]) -> impl Iterator<Item = (f32, f32)> + '_ {
    let whole = z.len() % 2 == 0;
    z.chunks_exact(2).filter(move |_| whole).map(|p| (p[0], p[1]))
}

fn near(a: &Bounds, b: &Bounds, by: f32) -> bool {
    (0..3).all(|c| a.0[c] <= b.1[c] + by && b.0[c] <= a.1[c] + by)
}

fn size(b: &Bounds) -> f32 {
    (0..3).map(|c| b.1[c] - b.0[c]).fold(0.0, f32::max)
}

impl World {
    fn units(&self) -> Vec<Unit> {
        let mut out: BTreeMap<(u8, usize), Unit> = BTreeMap::new();
        for (k, th) in self.things.iter().enumerate() {
            let clear = th.glass.is_none() && !th.mesh.mats.is_empty() && th.mesh.mats.iter().all(|m| m.alpha < 0.1);
            if clear || th.emit.is_some() || th.flame.is_some() || th.soft || th.letters.is_some() || th.leafy && th.kind != "mountain" || matches!(th.kind, "hills" | "stones") {
                continue;
            }
            let ready = th.inside.iter().any(|g| self.groups[*g].scenery);
            let own = self.props.iter().enumerate().filter(|(_, p)| p.named && p.who.contains(&k)).max_by_key(|(_, p)| p.who.len());
            let key = match own {
                _ if ready => (0, self.piece(k)),
                Some((i, _)) => (1, i),
                None => (2, th.inside.first().map_or(self.groups.len() + k, |g| *g)),
            };
            let name = own.filter(|_| !ready).map_or(String::new(), |(_, p)| p.name.clone());
            let u = out.entry(key).or_insert(Unit { who: vec![], solid: false, ready, told: !name.is_empty(), name });
            u.who.push(k);
            u.solid |= th.ground || th.endless || th.sea.is_some();
        }
        let mut out: Vec<Unit> = out.into_values().collect();
        for u in out.iter_mut().filter(|u| !u.told) {
            u.name = self.told(&u.who[..1], false);
        }
        out
    }

    fn bodies(&self, units: &[Unit], t: f64) -> Vec<Option<Bounds>> {
        let (at, fades) = (self.at_all(t), self.fades(t));
        units.iter().map(|u| {
            u.who.iter().filter(|k| fades[**k] > 0.5).flat_map(|k| self.corners(*k, t, &at)).fold(None, |b: Option<Bounds>, p| {
                Some(b.map_or((p, p), |(lo, hi)| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i])))))
            })
        }).collect()
    }

    fn walls(&self, t: f64, units: &[Unit], want: &[usize]) -> BTreeMap<usize, Vec<(usize, [V3; 3])>> {
        let mut of = vec![usize::MAX; self.things.len()];
        want.iter().for_each(|u| units[*u].who.iter().for_each(|k| of[*k] = *u));
        let fades = self.fades(t);
        let pick: Vec<bool> = (0..of.len()).map(|k| of[k] != usize::MAX && fades[k] > 0.5).collect();
        let mut out: BTreeMap<usize, Vec<(usize, [V3; 3])>> = BTreeMap::new();
        for l in self.set_of(t, false, Some(&pick)).iter() {
            out.entry(of[l.who]).or_default().push((l.who, l.p));
        }
        out
    }

    pub fn has_floor(&self) -> bool {
        self.units().iter().any(|u| u.solid || u.ready)
    }

    pub fn holds(&self, names: &[&str]) -> bool {
        self.groups.iter().filter_map(|g| g.thing.as_deref()).any(|t| names.contains(&t))
    }

    fn kind_of(&self, who: &[usize]) -> String {
        let all: Vec<&super::Group> = who.iter().flat_map(|k| &self.things[*k].inside).map(|g| &self.groups[*g]).collect();
        if all.iter().any(|g| g.float) { String::new() } else { all.iter().find_map(|g| g.thing.clone()).unwrap_or_default() }
    }

    pub fn twice(&self) -> Vec<String> {
        let of = |head: &str, k: &str| head.split_once(&format!(" {k}=\"")).and_then(|v| v.1.split_once('"')).map(|v| v.0.to_string());
        (0..self.things.len()).filter_map(|k| {
            let head = &self.things[k].head;
            if of(head, "shape").as_deref() != Some("lathe") {
                return None;
            }
            let (size, profile) = (of(head, "size")?, of(head, "profile")?);
            let given: f32 = size.split_whitespace().next()?.parse().ok()?;
            let own = 2.0 * profile.split(',').filter_map(|p| p.split_whitespace().next()?.parse::<f32>().ok()).fold(0.0, f32::max);
            let same = own > 0.0 && (given - own).abs() <= 0.07 * own && (given - 1.0).abs() > 0.02;
            same.then(|| format!("{}: profile is {own:.2} wide already, and size=\"{size}\" multiplies that, so it is drawn {:.2} wide. Leave size out to get {own:.2}", self.told(&[k], false), own * given))
        }).collect()
    }

    pub fn resting(&self, long: f64) -> (Vec<Loose>, Vec<Inside>, Vec<Edge>) {
        let mut units = self.units();
        let times: Vec<f64> = (0..(long / PACE).ceil() as usize).map(|k| k as f64 * PACE + 0.02).filter(|t| *t < long).collect();
        if times.is_empty() {
            return (vec![], vec![], vec![]);
        }
        let all: Vec<Vec<Option<Bounds>>> = times.iter().map(|t| self.bodies(&units, *t)).collect();
        if !units.iter().any(|u| u.solid || u.ready) {
            let flat = |b: &Bounds| (b.1[0] - b.0[0]).min(b.1[2] - b.0[2]) > (b.1[1] - b.0[1]) * SLAB;
            let slab: Vec<bool> = (0..units.len()).map(|u| { let mut own = all.iter().filter_map(|a| a[u]).peekable(); own.peek().is_some() && own.all(|b| flat(&b)) }).collect();
            let most = all.iter().flat_map(|a| a.iter().enumerate()).filter(|(u, _)| units[*u].told && !slab[*u]).filter_map(|(_, b)| b.as_ref().map(size)).fold(0.0, f32::max);
            for (u, unit) in units.iter_mut().enumerate() {
                unit.solid = slab[u] && all.iter().filter_map(|a| a[u]).all(|b| (b.1[0] - b.0[0]).min(b.1[2] - b.0[2]) > most * 1.5);
            }
        }
        if !units.iter().any(|u| u.solid || u.ready) {
            return (vec![], vec![], vec![]);
        }
        let still = |u: usize, i: usize| {
            let Some(a) = all[i][u] else { return false };
            [i.wrapping_sub(1), i + 1].iter().filter_map(|k| all.get(*k)).all(|o| o[u].is_some_and(|b| {
                let by = (0..3).map(|c| ((a.0[c] + a.1[c] - b.0[c] - b.1[c]) / 2.0).abs()).fold(0.0, f32::max);
                by < size(&a) * 0.003 + 0.0005
            }))
        };
        let mut loose: BTreeMap<usize, Vec<(usize, Option<(f32, usize)>, f32)>> = BTreeMap::new();
        let mut inside: BTreeMap<(usize, usize), Vec<(usize, f32, V3)>> = BTreeMap::new();
        let mut edges: BTreeMap<(usize, usize), Vec<(usize, f32)>> = BTreeMap::new();
        let mut memo: BTreeMap<usize, (Vec<(usize, Bounds)>, Found)> = BTreeMap::new();
        for (i, t) in times.iter().enumerate() {
            let body = &all[i];
            let own: Vec<usize> = (0..units.len()).filter(|u| body[*u].is_some()).collect();
            let free: Vec<usize> = own.iter().copied().filter(|u| units[*u].told && !units[*u].solid).collect();
            let smaller = |u: usize, v: usize| body[u].zip(body[v]).is_some_and(|(a, b)| (size(&a), u) < (size(&b), v));
            let mut todo: Vec<(usize, Vec<(usize, Bounds)>)> = vec![];
            for u in &free {
                let Some(a) = body[*u] else { continue };
                let deep = ([a.0[0], a.0[1] - size(&a) * 8.0, a.0[2]], a.1);
                let round: Vec<(usize, Bounds)> = own.iter().filter_map(|v| body[*v].filter(|b| v == u || near(&a, b, size(&a) * 0.05) || near(&deep, b, 0.0)).map(|b| (*v, b))).collect();
                let same = memo.get(u).is_some_and(|m: &(Vec<(usize, Bounds)>, Found)| m.0.len() == round.len() && m.0.iter().zip(&round).all(|(x, y)| x.0 == y.0 && (0..3).all(|c| (x.1.0[c] - y.1.0[c]).abs() < 1e-4 && (x.1.1[c] - y.1.1[c]).abs() < 1e-4)));
                if !same {
                    todo.push((*u, round));
                }
            }
            let want: BTreeSet<usize> = todo.iter().flat_map(|t| t.1.iter().map(|r| r.0)).collect();
            let want: Vec<usize> = want.into_iter().collect();
            let walls = if want.is_empty() { BTreeMap::new() } else { self.walls(*t, &units, &want) };
            for (u, round) in todo {
                let u = &u;
                let mut now = Found::default();
                if let (Some(a), Some(own)) = (body[*u], walls.get(u)) {
                    let eps = size(&a) * 0.012 + 0.004;
                    let area = ([0, 1, 2].map(|c| a.0[c] - eps), [0, 1, 2].map(|c| a.1[c] + eps));
                    let mine: Vec<Side> = (0..3).map(|axis| grid(own, &area, axis)).collect();
                    let low = |m: &BTreeMap<usize, Vec<f32>>| m.values().flatten().fold(f32::MAX, |a, z| a.min(*z));
                    let foot: Vec<usize> = (0..CELLS * CELLS).filter(|c| low(&mine[1][*c]) < a.0[1] + eps).collect();
                    let mut borne = vec![false; foot.len()];
                    let mut most = (0, usize::MAX);
                    for (v, _) in round.iter().filter(|r| r.0 != *u) {
                        let Some(wall) = walls.get(v) else { continue };
                        let theirs: Vec<Side> = (0..3).map(|axis| grid(wall, &area, axis)).collect();
                        let mut held = false;
                        let mut bears = 0;
                        for (c, b) in foot.iter().zip(&mut borne) {
                            let (lo, hi) = mine[1][*c].values().flatten().fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
                            if theirs[1][*c].values().flatten().any(|z| *z > lo - eps * 2.0 && *z < hi + eps) {
                                *b = true;
                                bears += 1;
                            }
                        }
                        if bears > most.0 {
                            most = (bears, *v);
                        }
                        for axis in 0..3 {
                            for (m, o) in mine[axis].iter().zip(&theirs[axis]).filter(|(m, o)| !m.is_empty() && !o.is_empty()) {
                                let (lo, hi) = m.values().flatten().fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
                                for z in o.values().flatten() {
                                    held |= *z > lo - eps && *z < hi + eps;
                                    if axis == 1 && *z < lo && now.under.is_none_or(|g| lo - z < g.0) {
                                        now.under = Some((lo - z, *v));
                                    }
                                }
                            }
                        }
                        if held {
                            now.ties.push(*v);
                        }
                        if !held || units[*v].solid || !(units[*v].told || units[*v].ready) || (free.contains(v) && !smaller(*u, *v)) {
                            continue;
                        }
                        let (mut both, mut full) = (0.0f32, 0.0f32);
                        let mut way = [[0.0f32; 2]; 3];
                        for axis in 0..3 {
                            for (m, o) in mine[axis].iter().zip(&theirs[axis]) {
                                let mut lap = 0.0;
                                for (p, q) in m.values().flat_map(|z| filled(z)) {
                                    full += (axis == 1) as u8 as f32 * (q - p);
                                    for (r, s) in o.values().flat_map(|z| filled(z)) {
                                        let much = q.min(s) - p.max(r);
                                        if much > 0.0 {
                                            lap += much;
                                            way[axis][0] = way[axis][0].max(q - r);
                                            way[axis][1] = way[axis][1].max(s - p);
                                        }
                                    }
                                }
                                both += (axis == 1) as u8 as f32 * lap;
                            }
                        }
                        let (axis, side) = (0..3).flat_map(|a| [(a, 0), (a, 1)]).filter(|(a, s)| way[*a][*s] > 0.0).min_by(|x, y| way[x.0][x.1].total_cmp(&way[y.0][y.1])).unwrap_or((0, 0));
                        let deep = way[axis][side];
                        let least = (0..3).map(|c| a.1[c] - a.0[c]).fold(f32::MAX, f32::min);
                        if full > 0.0 && both / full > 0.02 && deep > least * 0.06 {
                            let mut by = [0.0; 3];
                            by[axis] = if side == 0 { -deep } else { deep };
                            now.inside.push((*v, both / full, by));
                        }
                    }
                    if most.0 > 0 && foot.len() > 12 {
                        now.foot = Some((borne.iter().filter(|b| **b).count() as f32 / foot.len() as f32, most.1));
                    }
                }
                memo.insert(*u, (round, now));
            }
            let (view, at) = (self.view_by(*t, 1000, (1000.0 / self.wide).round() as usize, &Default::default()), self.at_all(*t));
            let shown = |u: usize| units[u].who.iter().any(|k| World::frame_of(&view, &self.corners(*k, *t, &at)).is_some_and(|b| super::keep::meets(&b.0, &[0.0, 0.0, 1.0, 1.0]) && (b.0[2] - b.0[0]).max(b.0[3] - b.0[1]) > 0.02));
            let large = |u: usize| {
                let all = units[u].who.iter().filter_map(|k| World::frame_of(&view, &self.corners(*k, *t, &at))).map(|b| b.0).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
                all.map_or(0.0, |b| (b[2].min(1.0) - b[0].max(0.0)).max(0.0) * (b[3].min(1.0) - b[1].max(0.0)).max(0.0))
            };
            let mut ties: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
            for u in &free {
                let Some((_, f)) = memo.get(u) else { continue };
                for v in &f.ties {
                    ties.entry(*u).or_default().insert(*v);
                    ties.entry(*v).or_default().insert(*u);
                }
                f.inside.iter().filter(|(v, ..)| shown(*u) && shown(*v)).for_each(|(v, part, by)| inside.entry((*u, *v)).or_default().push((i, *part, *by)));
            }
            for u in free.iter().filter(|u| still(**u, i) && shown(**u)) {
                if let Some((part, v)) = memo.get(u).and_then(|m| m.1.foot).filter(|f| f.0 < FOOT) {
                    edges.entry((*u, v)).or_default().push((i, part));
                }
            }
            let mut firm: BTreeSet<usize> = own.iter().copied().filter(|u| units[*u].solid || !units[*u].told || !still(*u, i)).collect();
            let mut next: Vec<usize> = firm.iter().copied().collect();
            while let Some(u) = next.pop() {
                next.extend(ties.get(&u).into_iter().flatten().filter(|v| firm.insert(**v)));
            }
            free.iter().filter(|u| !firm.contains(u) && shown(**u)).for_each(|u| loose.entry(*u).or_default().push((i, memo.get(u).and_then(|m| m.1.under), large(*u))));
        }
        let runs = |at: &[usize]| {
            let mut out: Vec<(usize, usize)> = vec![];
            for i in at {
                match out.last_mut().filter(|r| r.1 + 1 == *i) {
                    Some(r) => r.1 = *i,
                    None => out.push((*i, *i)),
                }
            }
            out
        };
        let end = |i: usize| (times[i] - 0.02 + PACE).min(long);
        let mut a = vec![];
        for (u, found) in loose {
            for (x, y) in runs(&found.iter().map(|f| f.0).collect::<Vec<_>>()).into_iter().filter(|r| r.1 - r.0 >= 2) {
                let gap = found.iter().find(|f| f.0 == (x + y) / 2).and_then(|f| f.1).map(|(g, v)| (g, units[v].name.clone()));
                a.push(Loose { from: times[x] - 0.02, to: end(y), who: units[u].name.clone(), gap, seen: found.iter().filter(|f| (x..=y).contains(&f.0)).map(|f| f.2).fold(0.0, f32::max), kind: self.kind_of(&units[u].who), free: self.changed(&units[u].who) });
            }
        }
        let mut b = vec![];
        for ((u, v), found) in inside {
            let worst = runs(&found.iter().map(|f| f.0).collect::<Vec<_>>()).into_iter().filter_map(|(x, y)| found.iter().filter(|f| (x..=y).contains(&f.0)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|f| (x, y, f))).max_by(|a, b| a.2.1.total_cmp(&b.2.1));
            if let Some((x, y, f)) = worst {
                b.push(Inside { from: times[x] - 0.02, to: end(y), a: units[u].name.clone(), b: units[v].name.clone(), part: f.1, way: f.2 });
            }
        }
        let mut c: Vec<Edge> = edges.into_iter().filter_map(|((u, v), found)| {
            let (x, y) = runs(&found.iter().map(|f| f.0).collect::<Vec<_>>()).into_iter().filter(|r| r.1 - r.0 >= 2).max_by_key(|r| r.1 - r.0)?;
            let part = found.iter().find(|f| f.0 == (x + y) / 2)?.1;
            Some(Edge { from: times[x] - 0.02, to: end(y), who: units[u].name.clone(), on: units[v].name.clone(), part })
        }).collect();
        c.sort_by(|x, y| x.from.total_cmp(&y.from));
        a.sort_by(|x, y| x.from.total_cmp(&y.from));
        b.sort_by(|x, y| y.part.total_cmp(&x.part));
        (a, b, c)
    }
}
