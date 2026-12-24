use super::{Course, Group, Mesh, Num, Thing, V3, World, turned};
use crate::bodies::{back, level, Body, Hull, Part, Plane, RATE, V, add as plus, cross, dot, len, mul as by, rot, sin_cos, sub as less, unit};
use crate::physics::{self, Ask, Item, Path, Stage, WORDS, even};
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
    if ["lands", "falls", "push", "hang", "tips"].iter().any(|k| v.attr(k).is_some()) {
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
        let chain: Vec<[V3; 3]> = th.inside.iter().map(|g| self.group(*g, t)).collect();
        let go = |p: V3| {
            let mut v = turned([0, 1, 2].map(|i| p[i] * sc[i] * size[i]), turn);
            v = [0, 1, 2].map(|i| v[i] + pos[i]);
            for [pos, turn, sc] in &chain {
                v = turned([0, 1, 2].map(|i| v[i] * sc[i]), *turn);
                v = [0, 1, 2].map(|i| v[i] + pos[i]);
            }
            wide(v)
        };
        let o = go([0.0; 3]);
        ([less(go([1.0, 0.0, 0.0]), o), less(go([0.0, 1.0, 0.0]), o), less(go([0.0, 0.0, 1.0]), o)], o)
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
    if pts.len() > 60 && r.0 > r.1 * 0.985 {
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

fn turn_of(now: &Seat, then: &Seat) -> [f64; 4] {
    let (a, b) = (now.0.map(unit), then.0.map(unit));
    let col = |k: usize| [0, 1, 2].map(|r| (0..3).map(|i| a[i][r] * b[i][k]).sum::<f64>());
    quat([col(0), col(1), col(2)])
}

fn flat(th: &Thing) -> bool {
    th.ground && th.sea.is_none() && th.mesh.pos.iter().all(|p| (p[1] - th.mesh.pos[0][1]).abs() < 1e-5)
}

pub fn settle(w: &mut World, gravity: Option<&str>, long: f64) -> Result<(), String> {
    let falls = |a: &Option<Ask>| a.as_ref().is_some_and(Ask::moves);
    let groups: Vec<usize> = (0..w.groups.len()).filter(|g| falls(&w.groups[*g].ask)).collect();
    let singles: Vec<usize> = (0..w.things.len()).filter(|i| falls(&w.things[*i].ask)).collect();
    if groups.is_empty() && singles.is_empty() {
        return Ok(());
    }
    let gravity = physics::pull(gravity.map(str::to_string))?;
    let solid = |th: &Thing| th.emit.is_none() && th.flame.is_none() && th.sea.is_none() && !th.leafy && !th.soft && !th.mesh.tri.is_empty();
    let mut taken = vec![false; w.things.len()];
    let mut stage = Stage { items: vec![], planes: vec![], gravity, flat: false, placed: false, long, unit: 1.0 };
    let mut owners: Vec<Option<(bool, usize)>> = vec![];
    let list: Vec<(bool, usize)> = groups.iter().map(|g| (true, *g)).chain(singles.iter().map(|i| (false, *i))).collect();
    for (grouped, k) in list {
        let who: Vec<usize> = if grouped { (0..w.things.len()).filter(|i| w.things[*i].inside.contains(&k)).collect() } else { vec![k] };
        if who.iter().any(|i| taken[*i]) || !grouped && w.things[k].inside.iter().any(|g| groups.contains(g)) {
            let a = if grouped { &w.groups[k].ask } else { &w.things[k].ask };
            return Err(format!("{} falls inside a group that falls too. Give falls or lands to one of them", a.as_ref().map_or(String::new(), |a| a.ids.first().cloned().unwrap_or(a.label.clone()))));
        }
        who.iter().for_each(|i| taken[*i] = true);
        let Some(ask) = (if grouped { w.groups[k].ask.clone() } else { w.things[k].ask.clone() }) else { continue };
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
            stage.items.push(Item { ask: Ask { label: format!("the {} of the place", if th.kind.is_empty() { "furniture" } else { th.kind }), mass: 1.0, ..Default::default() }, body: wall, origin: [0.0; 3], drop: 1.0 });
            owners.push(None);
        }
    }
    let base = floor.or(w.floor.map(|f| f as f64).filter(|_| w.groups.iter().any(|g| g.scenery)));
    if let Some(y) = base {
        stage.planes.push((Plane { n: [0.0, 1.0, 0.0], d: even(y), only: None }, "the floor".into()));
    }
    let (paths, told) = stage.solve();
    w.told = told;
    for (path, owner) in paths.into_iter().zip(owners) {
        let (Some(path), Some((grouped, k))) = (path, owner) else { continue };
        let path = Arc::new(path);
        let new = w.groups.len();
        let part = |i: usize| Num::Path(path.clone(), i);
        let one = || Num::Still(1.0);
        let fall = Group { pos: vec![part(0), part(1), part(2)], turn: vec![part(3), part(4), part(5)], scale: vec![one(), one(), one()], fade: part(6), show: None, float: false, scenery: false, far: false, ask: None };
        w.groups.push(fall);
        if !path.give.is_empty() {
            for k in [7, 13] {
                let scale = if k == 7 { vec![one(), one(), one()] } else { (13..16).map(part).collect() };
                let (turn, pos) = if k == 7 { (10, 7) } else { (16, 19) };
                w.groups.push(Group { pos: (pos..pos + 3).map(part).collect(), turn: (turn..turn + 3).map(part).collect(), scale, fade: one(), show: None, float: false, scenery: false, far: false, ask: None });
            }
        }
        let made = w.groups.len();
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
    if w.shots.iter().any(|s| s.path == Some(Course::Follow)) {
        let first: Vec<_> = w.shots.iter_mut().map(|s| std::mem::take(&mut s.sets)).collect();
        w.plan(None);
        for (s, old) in w.shots.iter_mut().zip(first) {
            if s.path != Some(Course::Follow) {
                s.sets = old;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_wall(stage: &mut Stage, owners: &mut Vec<Option<(bool, usize)>>, parts: Vec<Part>, said: Option<Ask>, name: Vec<String>, w: &World, i: usize, long: f64) {
    let ask = Ask { ids: name, label: "a thing without an id".into(), mass: 1.0, ..said.unwrap_or_default() };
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
