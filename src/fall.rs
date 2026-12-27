use super::{Group, Mesh, Num, Thing, V3, World, turned};
use crate::bodies::{back, level, Body, Hull, Part, Plane, RATE, V, add as plus, cross, dot, len, mul as by, rot, sin_cos, sub as less, unit};
use crate::physics::{self, Ask, Item, Path, Stage, WORDS, even};
use super::{Weave, Woven};
use crate::kinds::{self, Form, Kind};
use crate::physics::Strand;
use crate::rules::{Hold, Spun};
use std::sync::Arc;

pub fn along(p: &Path, k: usize, t: f64) -> f32 {
    if k == 6 {
        return if t + 1e-9 < p.here { 0.0 } else { 1.0 };
    }
    let (at, q) = p.at(t);
    if k < 3 {
        return less(at, rot(q, p.com))[k] as f32;
    }
    if k < 6 {
        return physics::euler(q)[k - 3] as f32;
    }
    let g = p.give(t);
    let way = if g.way[1] < 0.0 { by(g.way, -1.0) } else { g.way };
    let up = [0.0, 1.0, 0.0];
    let side = cross(up, way);
    let q = if g.tall == 1.0 { [0.0, 0.0, 0.0, 1.0] } else { level([side[0], side[1], side[2], 1.0 + dot(up, way)]) };
    (match k {
        7..10 => -rot(back(q), at)[k - 7],
        10..13 => physics::euler(back(q))[k - 10],
        14 => g.tall,
        13 | 15 => 1.0 / g.tall.sqrt(),
        16..19 => physics::euler(q)[k - 16],
        _ => at[k - 19] + g.off[k - 19],
    }) as f32
}

pub fn ask(c: scraper::ElementRef) -> Result<Option<Ask>, String> {
    let v = c.value();
    if WORDS.iter().all(|k| v.attr(k).is_none()) {
        return Ok(None);
    }
    let ids: Vec<String> = std::iter::once(c).chain(c.ancestors().filter_map(scraper::ElementRef::wrap).take_while(|a| a.value().name() == "group")).filter_map(|x| x.value().id()).map(|i| format!("#{i}")).collect();
    let label = format!("<{}>", v.name());
    let place = ids.first().filter(|_| v.id().is_some()).cloned().unwrap_or(label.clone());
    if ["lands", "falls", "push", "hang", "tips", "moves"].iter().any(|k| v.attr(k).is_some()) {
        if v.attr("path").is_some() && !matches!(v.attr("shape"), Some("pipe" | "rope" | "chain")) {
            return Err(format!("{place} has a path, and it also falls: only one can move it. Leave one out"));
        }
        if let Some(k) = ["pos", "turn", "scale", "size"].iter().find(|k| v.attr(k).is_some_and(|x| x.contains('{'))) {
            return Err(format!("{place} {k} has a formula, and it also falls: only one can move it. Give {k} plain numbers"));
        }
    }
    let look = |e: scraper::ElementRef| {
        let v = e.value();
        v.attr("data-made").and_then(crate::stuff::find).map(|s| s.name).or(crate::stuff::of_look(v.attr("surface"), v.attr("metal").and_then(|m| m.parse().ok()), v.attr("glass").is_some()))
    };
    let made = look(c).or_else(|| c.descendants().skip(1).filter_map(scraper::ElementRef::wrap).find_map(look));
    let get = |k: &str| if k == "data-made" { made.map(str::to_string) } else { v.attr(k).map(str::to_string) };
    Ask::read(&get, ids, label).map_err(|m| format!("{place} {m}"))
}

pub fn letter(ask: Option<Ask>, c: scraper::ElementRef, which: Option<(usize, &str)>) -> Result<Option<Ask>, String> {
    let (Some(mut a), Some((k, word))) = (ask.clone(), which) else { return Ok(ask) };
    let gap = c.value().attr("stagger").map(|v| v.trim().trim_end_matches('s').parse::<f64>().map_err(|_| format!("<text> stagger=\"{v}\" is the time between two letters, like stagger=\"0.1s\""))).transpose()?.unwrap_or(0.08) * k as f64;
    a.label = format!("{} \"{word}\"", a.ids.first().cloned().unwrap_or("<text>".into()));
    if let Some((Some(t), _)) = &mut a.lands {
        *t += gap;
    }
    if let Some(Some(t)) = &mut a.falls {
        *t += gap;
    }
    Ok(Some(a))
}

fn wide(p: V3) -> V {
    p.map(|v| v as f64)
}

pub(super) type Seat = ([V; 3], V);

fn set(s: &Seat, p: V3) -> V {
    let p = wide(p);
    plus(s.1, plus(by(s.0[0], p[0]), plus(by(s.0[1], p[1]), by(s.0[2], p[2])))).map(even)
}

impl World {
    pub(super) fn seat(&self, who: usize, t: f64) -> Seat {
        let th = &self.things[who];
        let all = |v: &Vec<Num>| [0, 1, 2].map(|i| v[i].at(t));
        let (pos, turn, sc) = (all(&th.pos), all(&th.turn), all(&th.scale));
        let size = th.size.as_ref().map_or([1.0; 3], all);
        let chain: Vec<(V3, super::Spin, V3)> = th.inside.iter().map(|g| { let [pos, turn, sc] = self.group(*g, t); (pos, super::Spin::new(turn), sc) }).collect();
        let turn = super::Spin::new(turn);
        let go = |p: V3| {
            let mut v = turn.turn([0, 1, 2].map(|i| p[i] * sc[i] * size[i]));
            v = [0, 1, 2].map(|i| v[i] + pos[i]);
            for (pos, turn, sc) in &chain {
                v = turn.turn([0, 1, 2].map(|i| v[i] * sc[i]));
                v = [0, 1, 2].map(|i| v[i] + pos[i]);
            }
            wide(v)
        };
        let o = go([0.0; 3]);
        ([less(go([1.0, 0.0, 0.0]), o), less(go([0.0, 1.0, 0.0]), o), less(go([0.0, 0.0, 1.0]), o)], o)
    }
}

impl World {
    pub fn joint(&self, way: &[(f64, f64, V)]) -> Option<f64> {
        let (first, last) = (way.first()?, way.last()?);
        let low = way.iter().map(|w| w.2[1]).fold(f64::MAX, f64::min);
        let mut best: Option<(f64, usize, Seat)> = None;
        for (i, th) in self.things.iter().enumerate() {
            let (s, then) = (self.seat(i, first.0), self.seat(i, last.0));
            if len(less(s.1, then.1)) > 1e-4 || (0..3).any(|k| len(less(s.0[k], then.0[k])) > 1e-4) {
                continue;
            }
            let (lo, hi) = th.mesh.pos.iter().map(|p| set(&s, *p)).fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), p| ([0, 1, 2].map(|k| l[k].min(p[k])), [0, 1, 2].map(|k| h[k].max(p[k]))));
            let over = way.iter().filter(|w| [0, 2].iter().all(|k| (lo[*k]..=hi[*k]).contains(&w.2[*k]))).count();
            if over * 2 > way.len() && hi[1] <= low + 0.01 && best.as_ref().is_none_or(|b| hi[1] > b.0) {
                best = Some((hi[1], i, s));
            }
        }
        let (_, i, ([x, _, z], _)) = best?;
        let (across, along) = self.things[i].surface.as_ref()?.joints()?;
        let whole = x[0] * z[2] - x[2] * z[0];
        if whole.abs() < 1e-6 {
            return None;
        }
        let (long, met) = way.windows(2).fold((0.0, 0.0), |(long, met), w| {
            let d = less(w[1].2, w[0].2);
            let (a, b) = ((d[0] * z[2] - d[2] * z[0]) / whole, (x[0] * d[2] - x[2] * d[0]) / whole);
            (long + d[0].hypot(d[2]), met + a.abs() / across + b.abs() / along)
        });
        (met > 0.0 && long > 0.05).then(|| long / met)
    }

    pub fn sounding(&self, long: f64) -> Vec<crate::cues::Knock> {
        let mut out = vec![];
        let mut add = |words: &str, over: bool, hint: String, label: String, who: &[usize]| {
            let Some(first) = who.first() else { return };
            let (words, volume) = crate::sound::asked(words);
            let reach = |i: &usize| {
                let s = self.seat(*i, 0.0);
                self.things[*i].mesh.pos.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), p| { let p = set(&s, *p); ([0, 1, 2].map(|k| l[k].min(p[k])), [0, 1, 2].map(|k| h[k].max(p[k]))) })
            };
            let (lo, hi) = who.iter().map(reach).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|k| a.0[k].min(b.0[k])), [0, 1, 2].map(|k| a.1[k].max(b.1[k]))));
            let s = less(hi, lo);
            let hint = if crate::matter::guess(&hint).0.is_some() { hint } else { format!("{hint} {}", who.iter().map(|i| crate::cues::heads(&self.things[*i].head)).find(|h| crate::matter::guess(h).0.is_some()).unwrap_or_default()) };
            let k = crate::cues::Knock { ids: vec![label.clone()], label, words: Some(words), volume, mine: hint, mass: 1.0, size: ((s[0] + s[1] + s[2]) / 3.0).max(1e-3), over, ..Default::default() };
            let base = self.seat(*first, 0.0);
            let mid = by(plus(lo, hi), 0.5);
            let local = less(mid, base.1);
            let steps = (long * 40.0).ceil() as usize;
            let way: Vec<(f64, V, f64)> = (0..=steps).map(|n| {
                let t = (n as f64 / 40.0).min(long);
                let s = self.seat(*first, t);
                let q = turn_of(&s, &base);
                (t, plus(s.1, rot(q, local)), 2.0 * len([q[0], q[1], q[2]]).min(1.0).asin())
            }).collect();
            out.extend(crate::cues::free(&k, &way));
        };
        for (g, x) in self.groups.iter().enumerate() {
            if let Some((words, hint, label, over)) = &x.loud {
                let who: Vec<usize> = (0..self.things.len()).filter(|i| self.things[*i].inside.contains(&g)).collect();
                add(words, *over, hint.clone(), label.clone(), &who);
            }
        }
        for (i, th) in self.things.iter().enumerate().filter(|t| crate::physics::WORDS.iter().all(|k| crate::things::value(&t.1.head, k).is_none_or(|v| *k == "solid" && v.trim() == "off") || t.1.ask.is_none())) {
            if let Some(words) = crate::things::value(&th.head, "sound") {
                let words = &crate::sound::both(words, crate::things::value(&th.head, "volume")).0;
                let label = crate::things::value(&th.head, "id").map_or("<mesh>".into(), |i| format!("#{i}"));
                add(words, crate::sound::Written { text: th.head.clone(), ..Default::default() }.over(), crate::cues::heads(&th.head), label, &[i]);
            }
        }
        out
    }
}

fn hull(pts: &[V]) -> Option<Hull> {
    if pts.len() <= 40 {
        return Hull::new(pts);
    }
    let mut keep: Vec<usize> = vec![];
    let n = 90;
    for i in 0..n + 14 {
        let d: V = if i < n {
            let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let (s, c) = sin_cos(i as f64 * 2.399963229728653);
            [r * c, y, r * s]
        } else if i < n + 6 {
            let k = i - n;
            let mut d = [0.0; 3];
            d[k / 2] = if k % 2 == 0 { 1.0 } else { -1.0 };
            d
        } else {
            let k = i - n - 6;
            [0, 1, 2].map(|b| if k >> b & 1 == 0 { 1.0 } else { -1.0 })
        };
        let best = (0..pts.len()).map(|k| (dot(pts[k], d), k)).fold((f64::MIN, 0), |a, b| if b.0 > a.0 + 1e-7 { b } else { a }).1;
        if !keep.contains(&best) {
            keep.push(best);
        }
    }
    let low = pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let high = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let foot: Vec<usize> = (0..pts.len()).filter(|k| pts[*k][1] < low + (high - low) * 0.005).collect();
    for i in 0..12 {
        let (s, c) = sin_cos(i as f64 * std::f64::consts::TAU / 12.0);
        let best = foot.iter().map(|k| (pts[*k][0] * c + pts[*k][2] * s, *k)).fold((f64::MIN, 0), |a, b| if b.0 > a.0 + 1e-7 { b } else { a }).1;
        if !foot.is_empty() && !keep.contains(&best) {
            keep.push(best);
        }
    }
    Hull::new(&keep.into_iter().map(|k| pts[k]).collect::<Vec<V>>())
}

fn round(m: &Mesh) -> Option<Vec<[f64; 2]>> {
    let mut rows: Vec<(f64, f64, f64, usize)> = vec![];
    for p in &m.pos {
        let p = wide(*p);
        let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
        match rows.iter_mut().find(|x| (x.0 - p[1]).abs() < 1e-5) {
            Some(x) => (x.1, x.2, x.3) = (x.1.max(r), if r > 1e-4 { x.2.min(r) } else { x.2 }, x.3 + (r > 1e-4) as usize),
            None => rows.push((p[1], r, if r > 1e-4 { r } else { f64::MAX }, (r > 1e-4) as usize)),
        }
        if rows.len() > 200 {
            return None;
        }
    }
    let most = rows.iter().map(|r| r.1).fold(0.0, f64::max);
    let spin = m.pos.iter().filter(|p| ((p[0] as f64).powi(2) + (p[2] as f64).powi(2)).sqrt() > most * 0.99).count();
    if rows.iter().map(|r| r.3).max()? < 12 || spin < 12 {
        return None;
    }
    let sides: Vec<(f64, f64)> = m.pos.iter().map(|p| wide(*p)).filter(|p| (p[0] * p[0] + p[2] * p[2]).sqrt() > most * 0.99).map(|p| (p[0], p[2])).collect();
    let span = |i: usize| sides.iter().map(|s| if i == 0 { s.0 } else { s.1 }).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    let (x, z) = (span(0), span(1));
    let diagonal = sides.iter().map(|s| (s.0 + s.1).abs()).fold(0.0, f64::max);
    if (x.0 + most).abs() > most * 0.03 || (x.1 - most).abs() > most * 0.03 || (z.0 + most).abs() > most * 0.03 || (z.1 - most).abs() > most * 0.03 || diagonal > most * 1.45 {
        return None;
    }
    let edge = m.pos.iter().map(|p| wide(*p)).map(|p| (p[0] * 0.7071 + p[2] * 0.7071).abs()).fold(0.0, f64::max);
    if (edge - most).abs() > most * 0.03 {
        return None;
    }
    let mut out: Vec<[f64; 2]> = rows.iter().map(|r| [r.1, even(r.0)]).collect();
    out.sort_by(|a, b| a[1].total_cmp(&b[1]));
    Some(out)
}

fn ring(profile: &[[f64; 2]]) -> Vec<V3> {
    let low = profile[0];
    let high = profile[profile.len() - 1];
    let mut all: Vec<[f64; 2]> = profile.to_vec();
    all.extend([[0.0, low[1]], [0.0, high[1]]]);
    let shape = Hull::flat(&all, 8).map_or(vec![low, high], |h| h.pts.iter().map(|p| [p[0], p[1]]).collect());
    let shape: Vec<[f64; 2]> = shape.into_iter().filter(|p| p[0] > 1e-4 || p[1] == low[1] || p[1] == high[1]).collect();
    let flat = shape.iter().filter(|p| p[0] > 1e-4).count() <= 2;
    let n = if flat { 24 } else { 14 };
    let mut out = vec![];
    for p in shape {
        if p[0] <= 1e-4 {
            if profile.iter().any(|q| q[1] == p[1] && q[0] <= 1e-4) && !profile.iter().any(|q| q[1] == p[1] && q[0] > 1e-4) {
                out.push([0.0, p[1] as f32, 0.0]);
            }
            continue;
        }
        for i in 0..n {
            let (s, c) = sin_cos(i as f64 * std::f64::consts::TAU / n as f64);
            out.push([(p[0] * c) as f32, p[1] as f32, (p[0] * s) as f32]);
        }
    }
    out
}

fn volume(m: &Mesh, s: &Seat) -> f64 {
    m.tri.iter().map(|t| {
        let p = t.map(|k| set(s, m.pos[k as usize]));
        dot(p[0], cross(p[1], p[2])) / 6.0
    }).sum::<f64>().abs()
}

fn empty(m: &Mesh) -> bool {
    let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| ([0, 1, 2].map(|i| l[i].min(p[i])), [0, 1, 2].map(|i| h[i].max(p[i]))));
    let mid = [0, 1, 2].map(|i| (lo[i] + hi[i]) as f64 / 2.0);
    let ways: [V; 5] = [[0.93, 0.11, 0.35], [-0.61, 0.23, 0.76], [-0.42, -0.17, -0.89], [0.57, 0.31, -0.76], [0.71, -0.29, 0.64]];
    ways.iter().filter(|d| {
        m.tri.iter().filter(|t| {
            let [a, b, c] = t.map(|k| wide(m.pos[k as usize]));
            let (u, v) = (less(b, a), less(c, a));
            let p = cross(**d, v);
            let det = dot(u, p);
            if det.abs() < 1e-14 {
                return false;
            }
            let s = less(mid, a);
            let (x, q) = (dot(s, p) / det, cross(s, u));
            let y = dot(**d, q) / det;
            x >= 0.0 && y >= 0.0 && x + y <= 1.0 && dot(v, q) / det > 0.0
        }).count() % 2 == 0
    }).count() > 3
}

fn full(h: &Hull) -> f64 {
    h.faces.iter().map(|f| (1..f.ring.len() - 1).map(|i| dot(h.pts[f.ring[0]], cross(h.pts[f.ring[i]], h.pts[f.ring[i + 1]])) / 6.0).sum::<f64>()).sum::<f64>().abs()
}

fn globe(pts: &[V]) -> Option<Part> {
    let (lo, hi) = pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let (mid, wide) = (by(plus(lo, hi), 0.5), less(hi, lo));
    let r = (wide[0] + wide[1] + wide[2]) / 6.0;
    if pts.len() < 60 || wide.iter().any(|w| (w / 2.0 - r).abs() > r * 0.03) {
        return None;
    }
    let ways = (0..27).map(|k| [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1].map(|v| v as f64)).filter(|d| len(*d) > 0.5).map(unit);
    let even_out = ways.into_iter().all(|d| {
        let far = pts.iter().map(|p| (0..3).map(|i| (p[i] - mid[i]) * d[i]).sum::<f64>()).fold(f64::MIN, f64::max);
        (far - r).abs() < r * 0.04
    });
    even_out.then(|| Part::Ball(mid, even(r)))
}

fn whole(m: &Mesh, s: &Seat) -> Option<Part> {
    let pts: Vec<V> = m.pos.iter().map(|p| set(s, *p)).collect();
    let (lo, hi) = pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let mid = by(plus(lo, hi), 0.5);
    let r = pts.iter().map(|p| len(less(*p, mid))).fold((f64::MAX, 0.0f64), |a, d| (a.0.min(d), a.1.max(d)));
    if pts.len() > 60 && r.0 > r.1 * 0.985 && (0..3).all(|i| (hi[i] - lo[i] - 2.0 * r.1).abs() < r.1 * 0.06) {
        return Some(Part::Ball(mid, even(r.1)));
    }
    let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let corners: Vec<V> = (0..8).map(|k| set(s, [0, 1, 2].map(|i| if k >> i & 1 == 0 { lo[i] } else { hi[i] }))).collect();
    if let Some(b) = Hull::new(&corners).filter(|b| pts.len() == 24 || volume(m, s) > full(b) * 0.94) {
        return Some(Part::from(b));
    }
    if let Some(p) = round(m) {
        let h = Hull::new(&ring(&p).into_iter().map(|p| set(s, p)).collect::<Vec<V>>());
        if h.is_some() {
            return h.map(Part::from);
        }
    }
    hull(&pts).map(Part::from)
}

fn shell(m: &Mesh, s: &Seat, out: &mut Vec<Part>) {
    let pts: Vec<V> = m.pos.iter().map(|p| set(s, *p)).collect();
    let (lo, hi) = pts.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let thick = len(less(hi, lo)) * 0.008;
    for t in &m.tri {
        let p = t.map(|k| pts[k as usize]);
        let n = cross(less(p[1], p[0]), less(p[2], p[0]));
        if len(n) < 1e-9 {
            continue;
        }
        let d = by(unit(n), -thick);
        out.extend(Hull::new(&[p[0], p[1], p[2], plus(p[0], d), plus(p[1], d), plus(p[2], d)]).map(Part::from));
    }
}

fn quat(m: [V; 3]) -> [f64; 4] {
    let (x, y, z) = (m[0], m[1], m[2]);
    let t = x[0] + y[1] + z[2];
    let q = if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4.0]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).max(1e-12).sqrt() * 2.0;
        [s / 4.0, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).max(1e-12).sqrt() * 2.0;
        [(y[0] + x[1]) / s, s / 4.0, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).max(1e-12).sqrt() * 2.0;
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4.0, (x[1] - y[0]) / s]
    };
    crate::bodies::level(q.map(|v| (v * 1e7).round() / 1e7))
}

pub(super) fn turn_of(now: &Seat, then: &Seat) -> [f64; 4] {
    let (a, b) = (now.0.map(unit), then.0.map(unit));
    let col = |k: usize| [0, 1, 2].map(|r| (0..3).map(|i| a[i][r] * b[i][k]).sum::<f64>());
    quat([col(0), col(1), col(2)])
}

fn flat(th: &Thing) -> bool {
    th.ground && th.sea.is_none() && th.mesh.pos.iter().all(|p| (p[1] - th.mesh.pos[0][1]).abs() < 1e-5)
}

pub fn settle(w: &mut World, gravity: Option<&str>, long: f64, kinds: &[Kind]) -> Result<(), String> {
    let falls = |a: &Option<Ask>| a.as_ref().is_some_and(Ask::moves);
    let groups: Vec<usize> = (0..w.groups.len()).filter(|g| falls(&w.groups[*g].ask)).collect();
    let singles: Vec<usize> = (0..w.things.len()).filter(|i| falls(&w.things[*i].ask)).collect();
    let woven: Vec<usize> = (0..w.things.len()).filter(|i| w.things[*i].weave.is_some()).collect();
    if groups.is_empty() && singles.is_empty() && woven.is_empty() {
        return Ok(());
    }
    let gravity = physics::pull(gravity.map(str::to_string))?;
    let solid = |th: &Thing| th.emit.is_none() && th.flame.is_none() && th.sea.is_none() && !th.leafy && !th.soft && th.weave.is_none() && !th.mesh.tri.is_empty();
    let mut taken = vec![false; w.things.len()];
    let mut stage = Stage { items: vec![], planes: vec![], under: vec![], gravity, flat: false, placed: false, long, unit: 1.0, strands: vec![], rules: vec![], apart: vec![], walks: vec![], dips: vec![], limbs: vec![] };
    let mut owners: Vec<Option<(bool, usize)>> = vec![];
    let list: Vec<(bool, usize)> = groups.iter().map(|g| (true, *g)).chain(singles.iter().map(|i| (false, *i))).collect();
    for (grouped, k) in list {
        let who: Vec<usize> = if grouped { (0..w.things.len()).filter(|i| w.things[*i].inside.contains(&k)).collect() } else { vec![k] };
        if who.iter().any(|i| taken[*i]) || !grouped && w.things[k].inside.iter().any(|g| groups.contains(g)) {
            let a = if grouped { &w.groups[k].ask } else { &w.things[k].ask };
            return Err(format!("{} falls inside a group that falls too. Give falls or lands to one of them", a.as_ref().map_or(String::new(), |a| a.ids.first().cloned().unwrap_or(a.label.clone()))));
        }
        who.iter().for_each(|i| taken[*i] = true);
        let Some(mut ask) = (if grouped { w.groups[k].ask.clone() } else { w.things[k].ask.clone() }) else { continue };
        if ask.sound.is_some() && crate::matter::guess(&ask.hint).0.is_none() {
            let made = who.iter().map(|i| crate::cues::heads(&w.things[*i].head)).find(|h| crate::matter::guess(h).0.is_some());
            ask.hint = format!("{} {}", ask.hint, made.unwrap_or_default());
        }
        let name = ask.ids.first().cloned().unwrap_or(ask.label.clone());
        let hard: Vec<usize> = who.iter().copied().filter(|i| solid(&w.things[*i]) && w.things[*i].ask.as_ref().is_none_or(|a| a.solid != Some(false))).collect();
        let text = !grouped && w.things[k].kind == "text" && ask.lands.is_some();
        let mut parts: Vec<Part> = hard.iter().filter_map(|i| {
            let (m, s) = (&w.things[*i].mesh, w.seat(*i, 0.0));
            if text {
                let (l, h) = w.bulk[*i];
                return Hull::new(&(0..8).map(|c| set(&s, [0, 1, 2].map(|a| if c >> a & 1 == 0 { l[a] } else { h[a] }))).collect::<Vec<V>>()).map(Part::from);
            }
            whole(m, &s)
        }).collect();
        let bulk = |p: &Part| {
            let (l, h) = p.reach();
            let s = less(h, l);
            s[0].max(s[1]).max(s[2])
        };
        let most = parts.iter().map(bulk).fold(0.0, f64::max);
        let ball = if parts.len() > 1 { globe(&hard.iter().flat_map(|i| {
            let s = w.seat(*i, 0.0);
            w.things[*i].mesh.pos.iter().map(move |p| set(&s, *p)).collect::<Vec<V>>()
        }).collect::<Vec<V>>()) } else { None };
        if let Some(b) = ball {
            parts = vec![b];
        } else if parts.len() > 14 {
            let cloud: Vec<V> = hard.iter().flat_map(|i| {
                let s = w.seat(*i, 0.0);
                w.things[*i].mesh.pos.iter().map(move |p| set(&s, *p)).collect::<Vec<V>>()
            }).collect();
            parts = hull(&cloud).map(Part::from).into_iter().collect();
        } else if parts.len() > 1 {
            parts.retain(|p| bulk(p) > most * 0.04);
            let inside: Vec<bool> = (0..parts.len()).map(|i| (0..parts.len()).any(|j| i != j && (bulk(&parts[j]) > bulk(&parts[i]) * 1.0001 || matches!((&parts[j], &parts[i]), (Part::Ball(..), Part::Hull(_)))) && parts[j].holds(&parts[i], most * 0.03))).collect();
            let mut k = 0;
            parts.retain(|_| {
                k += 1;
                !inside[k - 1]
            });
        }
        if parts.is_empty() {
            return Err(format!("{name} has nothing solid in it that could fall"));
        }
        ask.hollow = match hard[..] {
            [i] => empty(&w.things[i].mesh).then_some(true),
            _ => None,
        };
        let mut body = Body::new(parts, false, ask.mass);
        body.hang = ask.hang.as_ref().map(|h| [h[0], h[1], h.get(2).copied().unwrap_or(0.0)]);
        physics::finish(&mut body, &ask);
        if let Some(t) = w.things[who[0]].letters.filter(|_| text) {
            body.team = t;
        }
        let origin = if grouped {
            let chain = &w.things[who[0]].inside;
            let at = chain.iter().position(|g| *g == k).unwrap_or(0);
            let mut v: V3 = [0.0; 3];
            for g in &chain[at..] {
                let [pos, turn, sc] = w.group(*g, 0.0);
                v = turned([0, 1, 2].map(|i| v[i] * sc[i]), turn);
                v = [0, 1, 2].map(|i| v[i] + pos[i]);
            }
            wide(v)
        } else {
            w.seat(k, 0.0).1
        };
        let drop = ask.lands.and_then(|l| l.1).unwrap_or(physics::usual(gravity.max(0.1)));
        stage.items.push(Item { ask, body, origin, drop });
        owners.push(Some((grouped, k)));
    }
    let mut floor: Option<f64> = None;
    let mut props: Vec<usize> = vec![];
    for i in (0..w.things.len()).filter(|i| !taken[*i]) {
        let th = &w.things[i];
        let scenery = th.inside.iter().any(|g| w.groups[*g].scenery);
        let asks: Vec<&Ask> = th.ask.iter().chain(th.inside.iter().filter_map(|g| w.groups[*g].ask.as_ref())).collect();
        if asks.iter().any(|a| a.solid == Some(false)) {
            continue;
        }
        let said = asks.first().map(|a| (*a).clone());
        let low = w.seat(i, 0.0);
        if scenery {
            if solid(th) && !th.ground && th.sway.is_none() && th.wave.is_none() && th.show.is_none() {
                props.push(i);
            }
            continue;
        }
        if th.ground && !flat(th) {
            if th.sea.is_none() {
                floor = Some(floor.map_or(low.1[1], |f: f64| f.max(low.1[1])));
            }
            continue;
        }
        let name = w.props.iter().filter(|p| p.named && p.who.contains(&i)).map(|p| p.name.clone()).collect::<Vec<_>>();
        if flat(th) {
            let up = unit(cross(low.0[2], low.0[0]));
            let large = len(low.0[0]).min(len(low.0[2])) * th.mesh.pos.iter().map(|p| p[0].abs().min(p[2].abs())).fold(f32::MAX, f32::min) as f64 >= 2.5;
            if up[1].abs() > 0.9999 && large && said.as_ref().is_none_or(|s| s.bounce.is_none() && s.grip.is_none()) {
                stage.under.push(crate::cues::heads(&th.head));
                stage.planes.push((Plane { n: [0.0, 1.0, 0.0], d: even(low.1[1]), only: None }, name.first().cloned().unwrap_or("the floor".into())));
                continue;
            }
            let up = if up[1] < -1e-6 { by(up, -1.0) } else { up };
            let mut pts: Vec<V> = th.mesh.pos.iter().map(|p| set(&low, *p)).collect();
            let deep: Vec<V> = pts.iter().map(|p| plus(*p, by(up, -0.25))).collect();
            pts.extend(deep);
            if let Some(h) = hull(&pts) {
                add_wall(&mut stage, &mut owners, vec![Part::from(h)], said, name, w, i, long);
            }
            continue;
        }
        if !solid(th) {
            continue;
        }
        let one = whole(&th.mesh, &low);
        let hollow = th.rig.is_none() && th.mesh.tri.len() <= 9000 && matches!(&one, Some(Part::Hull(h)) if volume(&th.mesh, &low) < full(h) * 0.86);
        let mut parts = vec![];
        if hollow {
            shell(&th.mesh, &low, &mut parts);
        } else {
            parts.extend(one);
        }
        if !parts.is_empty() {
            add_wall(&mut stage, &mut owners, parts, said, name, w, i, long);
        }
    }
    let movers = owners.iter().filter(|o| o.is_some()).count();
    let mut near: Vec<(f64, usize)> = props.into_iter().filter_map(|i| {
        let s = w.seat(i, 0.0);
        let (l, h) = w.bulk[i];
        let mid = set(&s, [0, 1, 2].map(|k| (l[k] + h[k]) / 2.0));
        let wide = (0..3).map(|k| len(s.0[k]) * (h[k] - l[k]) as f64).fold(0.0, f64::max) / 2.0;
        let far = stage.items[..movers].iter().map(|m| ((m.body.rest[0] - mid[0]).powi(2) + (m.body.rest[2] - mid[2]).powi(2)).sqrt() - wide).fold(f64::MAX, f64::min);
        (far < 6.0).then_some((far, i))
    }).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, i) in near.into_iter().take(160) {
        let th = &w.things[i];
        let Some(part) = whole(&th.mesh, &w.seat(i, 0.0)) else { continue };
        let grip = crate::stuff::of_look(None, None, th.glass.is_some()).and_then(crate::stuff::find).map_or(0.55, |s| s.grip);
        let wall = Body::wall(vec![part], grip, 0.0);
        let deep = stage.items[..movers].iter().any(|m| crate::bodies::touching(&m.body, &wall, [0.0; 3], 0.0, false).is_some_and(|d| d < -0.02 * m.body.size));
        if !deep {
            stage.placed = true;
            stage.items.push(Item { ask: Ask { label: w.place_part(i), mass: 1.0, ..Default::default() }, body: wall, origin: [0.0; 3], drop: 1.0 });
            owners.push(None);
        }
    }
    let base = floor.or(w.floor.map(|f| f as f64).filter(|_| w.groups.iter().any(|g| g.scenery)));
    if let Some(y) = base {
        stage.planes.push((Plane { n: [0.0, 1.0, 0.0], d: even(y), only: None }, "the floor".into()));
    }
    let trodden = w.trodden();
    let ground = |id: &str, p: V| trodden.iter().find(|t| t.0.iter().any(|n| n == id)).and_then(|t| t.1.under(p[0] as f32, p[2] as f32, p[1] as f32)).map(|y| y.0 as f64);
    stage.tie(kinds, &ground)?;
    let mut seams = vec![];
    for i in woven {
        seams.push((i, weave_in(w, i, &mut stage, kinds, long)?));
    }
    let dips = std::mem::take(&mut stage.dips);
    let (paths, told) = stage.solve();
    for (id, dip) in dips {
        let path = Arc::new(Path { here: 0.0, com: [0.0; 3], steps: dip.iter().map(|d| (*d, [0.0, 0.0, 0.0, 1.0])).collect(), give: vec![] });
        let new = w.groups.len();
        let same = |v: f32| vec![Num::Still(v), Num::Still(v), Num::Still(v)];
        w.groups.push(Group { loud: None, id: None, pos: (0..3).map(|i| Num::Path(path.clone(), i)).collect(), turn: same(0.0), scale: same(1.0), fade: Num::Still(1.0), show: None, float: false, scenery: false, far: false, thing: None, ask: None, joints: vec![] });
        let who: Vec<usize> = w.props.iter().filter(|p| p.named && p.name == id).flat_map(|p| p.who.clone()).filter(|i| !taken[*i]).collect();
        who.into_iter().for_each(|i| w.things[i].inside.push(new));
    }
    let nets = told.nets.clone();
    w.told = told;
    for (path, owner) in paths.into_iter().zip(owners) {
        let (Some(path), Some((grouped, k))) = (path, owner) else { continue };
        let path = Arc::new(path);
        let new = w.groups.len();
        let part = |i: usize| Num::Path(path.clone(), i);
        let one = || Num::Still(1.0);
        let fall = Group { loud: None, id: None, pos: vec![part(0), part(1), part(2)], turn: vec![part(3), part(4), part(5)], scale: vec![one(), one(), one()], fade: part(6), show: None, float: false, scenery: false, far: false, thing: None, ask: None, joints: vec![] };
        w.groups.push(fall);
        if !path.give.is_empty() {
            for k in [7, 13] {
                let scale = if k == 7 { vec![one(), one(), one()] } else { (13..16).map(part).collect() };
                let (turn, pos) = if k == 7 { (10, 7) } else { (16, 19) };
                w.groups.push(Group { loud: None, id: None, pos: (pos..pos + 3).map(part).collect(), turn: (turn..turn + 3).map(part).collect(), scale, fade: one(), show: None, float: false, scenery: false, far: false, thing: None, ask: None, joints: vec![] });
            }
        }
        let joined = if grouped { &w.groups[k].ask } else { &w.things[k].ask }.as_ref().is_some_and(|a| a.kind.is_some());
        let made = w.groups.len();
        if joined {
            let who: Vec<usize> = if grouped { (0..w.things.len()).filter(|i| w.things[*i].inside.contains(&k)).collect() } else { vec![k] };
            let mut stood: Vec<(usize, usize)> = vec![];
            for i in who {
                let from = if grouped { w.things[i].inside.iter().position(|g| *g == k).map_or(0, |j| j + 1) } else { 0 };
                for j in from..w.things[i].inside.len() {
                    let g = w.things[i].inside[j];
                    let o = &w.groups[g];
                    if !o.float && o.pos.iter().chain(&o.turn).chain(&o.scale).all(|n| matches!(n, Num::Still(_))) {
                        continue;
                    }
                    w.things[i].inside[j] = stood.iter().find(|s| s.0 == g).map(|s| s.1).unwrap_or_else(|| {
                        let [pos, turn, scale] = w.group(g, 0.0).map(|v| v.map(Num::Still).into_iter().collect::<Vec<Num>>());
                        let o = &w.groups[g];
                        let new = Group { loud: None, id: None, pos, turn, scale, fade: o.fade.clone(), show: o.show, float: false, scenery: o.scenery, far: o.far, thing: None, ask: o.ask.clone(), joints: vec![] };
                        w.groups.push(new);
                        stood.push((g, w.groups.len() - 1));
                        w.groups.len() - 1
                    });
                }
            }
        }
        let last = |inside: &mut Vec<usize>| inside.extend(new..made);
        if grouped {
            w.things.iter_mut().filter(|t| t.inside.contains(&k)).for_each(|t| last(&mut t.inside));
            w.lamps.iter_mut().filter(|l| l.inside.contains(&k)).for_each(|l| last(&mut l.inside));
        } else {
            last(&mut w.things[k].inside);
            let (a, b) = w.things[k].lamps;
            w.lamps[a..b].iter_mut().for_each(|l| last(&mut l.inside));
        }
    }
    for ((i, scale), spun) in seams.into_iter().zip(nets) {
        wear(w, i, scale, spun);
    }
    let strung = w.things.iter().any(|t| t.weave.is_some());
    if strung || w.shots.iter().any(super::way::follows) {
        let first: Vec<_> = w.shots.iter_mut().map(|s| std::mem::take(&mut s.sets)).collect();
        w.plan(None);
        for (s, old) in w.shots.iter_mut().zip(first) {
            if !strung && !super::way::follows(s) {
                s.sets = old;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_wall(stage: &mut Stage, owners: &mut Vec<Option<(bool, usize)>>, parts: Vec<Part>, said: Option<Ask>, name: Vec<String>, w: &World, i: usize, long: f64) {
    let hint = crate::cues::heads(&w.things[i].head);
    let ask = Ask { hint, ids: name, label: "a thing without an id".into(), mass: 1.0, ..said.unwrap_or_default() };
    let mut body = Body::wall(parts, 0.55, 0.0);
    physics::finish(&mut body, &ask);
    let then = w.seat(i, 0.0);
    let moves = |s: &Seat| len(less(s.1, then.1)) > 1e-5 || (0..3).any(|k| len(less(s.0[k], then.0[k])) > 1e-5);
    let th = &w.things[i];
    let shows = |t: f64| w.fades(t)[i] > 0.02;
    let checks = (long * 12.0).ceil() as usize + 1;
    let timed = th.show.is_some() || !matches!(th.fade, Num::Still(_)) || th.inside.iter().any(|g| w.groups[*g].show.is_some() || !matches!(w.groups[*g].fade, Num::Still(_)));
    let fixed = |v: &Vec<Num>| v.iter().all(|n| matches!(n, Num::Still(_)));
    let bound = fixed(&th.pos) && fixed(&th.turn) && fixed(&th.scale) && th.size.as_ref().is_none_or(fixed) && th.inside.iter().all(|g| fixed(&w.groups[*g].pos) && fixed(&w.groups[*g].turn) && fixed(&w.groups[*g].scale) && !w.groups[*g].float);
    if timed || !bound && (0..checks).any(|k| moves(&w.seat(i, k as f64 / 12.0))) {
        let steps = (long * RATE).ceil() as usize + 2;
        body.drive = Some((0..steps).map(|k| {
            let t = k as f64 / RATE;
            let now = w.seat(i, t);
            let q = turn_of(&now, &then);
            (less(now.1, rot(q, then.1)).map(even), q, !timed || shows(t))
        }).collect());
    }
    let origin = [0.0; 3];
    stage.items.push(Item { ask, body, origin, drop: 1.0 });
    owners.push(None);
}

pub fn weave<'a>(kind: &str, size: V3, g: &impl Fn(&str) -> Option<&'a str>) -> Result<Weave, String> {
    if let Some(k) = ["lands", "push", "hang", "tips", "goal"].iter().find(|k| g(k).is_some()) {
        return Err(format!("{k} is for stiff things. A {kind} takes falls=\"1s\" (when it is let go) and moves=\"{kind} tied=…\""));
    }
    let falls = match g("falls") {
        None => None,
        Some(v) if v.trim().is_empty() => Some(0.0),
        Some(v) => Some(v.trim().trim_end_matches('s').parse::<f64>().map_err(|_| format!("falls=\"{v}\" is when it is let go, like falls=\"1s\""))?),
    };
    let number = |k: &str, usual: f64, lo: f64, hi: f64, how: &str| g(k).map_or(Ok(usual), |v| v.trim().parse::<f64>().ok().filter(|x| (lo..=hi).contains(x)).ok_or(format!("{k}=\"{v}\" is a number from {lo} to {hi}: {how}")));
    let spec = g("moves").map(str::trim).filter(|v| !v.is_empty()).unwrap_or(kind).to_string();
    let mass = number("mass", 1.0, 0.01, 100.0, "how heavy it is for its size, 1 is usual")?;
    let form = |kind: Woven, line: Vec<V3>, long: f64| Weave { kind, line, long, spec: spec.clone(), mass, falls, scale: 1.0, spun: None };
    if kind == "cloth" {
        let (wide, high) = (size[0].max(0.05), size[1].max(0.05));
        let part = wide.max(high) / 30.0;
        let (cols, rows) = ((wide / part).round().max(6.0) as usize + 1, (high / part).round().max(6.0) as usize + 1);
        let line = (0..rows * cols).map(|i| [((i % cols) as f32 / (cols - 1) as f32 - 0.5) * wide, (0.5 - (i / cols) as f32 / (rows - 1) as f32) * high, 0.0]).collect();
        return Ok(form(Woven::Sheet(cols), line, 0.0));
    }
    let path = g("path").unwrap_or("");
    let how = || format!("path is the points the {kind} runs through, x y z each, like path=\"-2 3 0, 2 3 0\"");
    let stops: Vec<V> = path.split(',').map(|p| p.split_whitespace().filter_map(|v| v.parse().ok()).collect::<Vec<f64>>()).map(|p| V::try_from(p).map_err(|_| how())).collect::<Result<_, _>>()?;
    let far: f64 = stops.windows(2).map(|p| len(less(p[1], p[0]))).sum();
    if stops.len() < 2 || far < 1e-3 {
        return Err(how());
    }
    let thick = number("tube", 0.05, 0.002, 1.0, "how thick it is, its radius in units")?;
    let pitch = if kind == "chain" { thick * 4.4 } else { (thick * 1.6).max(far / 50.0) };
    let count = ((far / pitch).round() as usize).clamp(6, if kind == "chain" { 110 } else { 60 }) + 1;
    let line = kinds::strung(&stops, count).into_iter().map(|p| p.map(|v| v as f32)).collect();
    Ok(form(if kind == "chain" { Woven::Chain(thick as f32) } else { Woven::Rope(thick as f32) }, line, far))
}

fn weave_in(w: &mut World, i: usize, stage: &mut Stage, own: &[Kind], long: f64) -> Result<f64, String> {
    let first = w.seat(i, 0.0);
    let Some(ask) = &w.things[i].weave else { return Ok(1.0) };
    let still = { let s = w.seat(i, long * 0.37); len(less(s.1, first.1)) < 1e-9 && (0..3).all(|k| len(less(s.0[k], first.0[k])) < 1e-9) };
    let scale = (len(first.0[0]) + len(first.0[1]) + len(first.0[2])) / 3.0;
    let word = match ask.kind { Woven::Rope(_) => "the rope", Woven::Chain(_) => "the chain", Woven::Sheet(_) => "the cloth" };
    let ids: Vec<String> = w.props.iter().filter(|p| p.named && p.who.contains(&i)).map(|p| p.name.clone()).collect();
    let name = w.props.iter().find(|p| p.named && p.who == [i]).map_or(word.to_string(), |p| p.name.clone());
    let at: Vec<V> = ask.line.iter().map(|p| set(&first, *p)).collect();
    let bodies: Vec<Body> = stage.items.iter().map(|i| i.body.clone()).collect();
    let find = |id: &str| stage.items.iter().position(|i| i.ask.ids.first().is_some_and(|x| x == id)).or_else(|| stage.items.iter().position(|i| i.ask.ids.iter().any(|x| x == id)));
    let site = kinds::Site { flat: false, unit: 1.0, find: &find, bodies: &bodies, long };
    let (_, lines) = kinds::read(&ask.spec, own).map_err(|m| format!("{name} {m}"))?;
    let form = match ask.kind {
        Woven::Sheet(cols) => Form::Grid { at, cols },
        Woven::Rope(r) => Form::Line { at, thick: r as f64 * scale, long: ask.long * scale },
        Woven::Chain(r) => Form::Line { at, thick: r as f64 * 1.8 * scale, long: ask.long * scale },
    };
    let (mut net, _) = kinds::net(&lines, form, &name, ask.mass, ask.falls, &site)?;
    if !still {
        let steps = (long * RATE).ceil() as usize + 3;
        let points: Vec<V3> = net.ties.iter().map(|t| ask.line[t.point]).collect();
        let fixed: Vec<bool> = net.ties.iter().map(|t| matches!(t.to, Hold::World(_))).collect();
        for k in 0..steps {
            let s = w.seat(i, k as f64 / RATE);
            for (j, t) in net.ties.iter_mut().enumerate().filter(|t| fixed[t.0]) {
                t.way.push(set(&s, points[j]));
            }
        }
    }
    stage.strands.push(Strand { net, name, ids });
    Ok(scale)
}

pub fn wear(w: &mut World, i: usize, scale: f64, spun: Arc<Spun>) {
    let shown = w.things[i].inside.iter().find_map(|g| w.groups[*g].show);
    let th = &mut w.things[i];
    let zero = || vec![Num::Still(0.0), Num::Still(0.0), Num::Still(0.0)];
    (th.pos, th.turn, th.scale, th.inside) = (zero(), zero(), vec![Num::Still(1.0), Num::Still(1.0), Num::Still(1.0)], vec![]);
    th.show = th.show.or(shown);
    let Some(mut done) = th.weave.take() else { return };
    if let Woven::Rope(r) | Woven::Chain(r) = &mut done.kind {
        *r *= scale as f32;
    }
    done.scale = scale;
    done.spun = Some(spun);
    th.mesh = Mesh { mats: std::mem::take(&mut th.mesh.mats), ..done.mesh(&done.at(0.0)) };
    th.weave = Some(done);
    w.bulk[i] = w.things[i].mesh.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
}
