use vello_cpu::kurbo::{BezPath, PathEl, flatten};

pub type P = [f64; 2];

pub fn area(r: &[P]) -> f64 {
    (0..r.len()).map(|i| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        a[0] * b[1] - b[0] * a[1]
    }).sum::<f64>() / 2.0
}

pub fn holds(r: &[P], p: P) -> bool {
    let mut inside = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn winds(rings: &[Vec<P>], p: P) -> i32 {
    let mut n = 0;
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                n += if b[1] > a[1] { 1 } else { -1 };
            }
        }
    }
    n
}

fn crossing(a: P, b: P, c: P, d: P) -> Option<P> {
    if a[0].max(b[0]) < c[0].min(d[0]) || c[0].max(d[0]) < a[0].min(b[0]) || a[1].max(b[1]) < c[1].min(d[1]) || c[1].max(d[1]) < a[1].min(b[1]) {
        return None;
    }
    let side = |a: P, b: P, p: P| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let (c1, d1, a1, b1) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    if c1 * d1 >= 0.0 || a1 * b1 >= 0.0 {
        return None;
    }
    let k = a1 / (a1 - b1);
    Some([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k])
}

fn sides(rings: &[Vec<P>]) -> Vec<(P, P)> {
    rings.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()]))).collect()
}

fn meets(a: &[P], b: &[P]) -> bool {
    let b = sides(&[b.to_vec()]);
    sides(&[a.to_vec()]).iter().any(|x| b.iter().any(|y| crossing(x.0, x.1, y.0, y.1).is_some()))
}

fn apart(a: &[P], b: &[P]) -> bool {
    let span = |r: &[P], k: usize| r.iter().fold((f64::MAX, f64::MIN), |s, p| (s.0.min(p[k]), s.1.max(p[k])));
    (0..2).any(|k| span(a, k).1 + 1e-6 < span(b, k).0 || span(b, k).1 + 1e-6 < span(a, k).0)
}

fn on(p: P, a: P, b: P) -> bool {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let far = x.hypot(y);
    let k = ((p[0] - a[0]) * x + (p[1] - a[1]) * y) / far;
    k > -1e-6 && k < far + 1e-6 && ((p[0] - a[0]) * y - (p[1] - a[1]) * x).abs() / far < 1e-6
}

fn touches(a: &[P], b: &[P]) -> bool {
    a.iter().any(|p| (0..b.len()).any(|i| on(*p, b[i], b[(i + 1) % b.len()]))) || b.iter().any(|p| (0..a.len()).any(|i| on(*p, a[i], a[(i + 1) % a.len()])))
}

fn cured(rings: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let outer = outer(&rings);
    let mut group: Vec<usize> = (0..rings.len()).collect();
    let mut bad: Vec<usize> = (0..rings.len()).filter(|i| meets(&rings[*i], &rings[*i])).collect();
    for i in 0..rings.len() {
        for j in i + 1..rings.len() {
            if apart(&rings[i], &rings[j]) {
                continue;
            }
            let cross = meets(&rings[i], &rings[j]);
            if cross || touches(&rings[i], &rings[j]) {
                let (from, to) = (group[j], group[i]);
                group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
                if cross && (!outer[i] || !outer[j]) {
                    bad.push(i);
                }
            }
        }
    }
    let bad: Vec<usize> = bad.into_iter().map(|i| group[i]).collect();
    let mut out = vec![];
    for i in 0..rings.len() {
        if !bad.contains(&group[i]) {
            out.push(rings[i].clone());
        } else if group.iter().position(|g| *g == group[i]) == Some(i) {
            out.extend(untangled(&(i..rings.len()).filter(|k| group[*k] == group[i]).map(|k| rings[k].clone()).collect::<Vec<_>>(), &rings));
        }
    }
    out
}

fn untangled(some: &[Vec<P>], rings: &[Vec<P>]) -> Vec<Vec<P>> {
    let all = sides(some);
    let n = all.len();
    let near = |a: P, b: P| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    let mut dots: Vec<P> = vec![];
    let mut stops: Vec<Vec<(f64, P)>> = vec![vec![]; n];
    for i in 0..n {
        let (a, b) = all[i];
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let far = x.hypot(y);
        for (j, (c, d)) in all.iter().enumerate() {
            let k = ((c[0] - a[0]) * x + (c[1] - a[1]) * y) / (far * far);
            if !near(*c, a) && !near(*c, b) && k > 0.0 && k < 1.0 && ((c[0] - a[0]) * y - (c[1] - a[1]) * x).abs() / far < 1e-6 {
                stops[i].push((k, *c));
            }
            if j > i && let Some(p) = crossing(a, b, *c, *d) {
                stops[i].push((((p[0] - a[0]) * x + (p[1] - a[1]) * y) / (far * far), p));
                let (x, y) = (d[0] - c[0], d[1] - c[1]);
                stops[j].push((((p[0] - c[0]) * x + (p[1] - c[1]) * y) / (x * x + y * y), p));
            }
        }
    }
    let mut name = |p: P| dots.iter().position(|d| near(*d, p)).unwrap_or_else(|| {
        dots.push(p);
        dots.len() - 1
    });
    let mut edges: Vec<(usize, usize)> = vec![];
    for (i, on) in stops.iter_mut().enumerate() {
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut last = name(all[i].0);
        for p in on.iter().map(|s| s.1).chain([all[i].1]) {
            let next = name(p);
            if next != last {
                edges.push((last, next));
            }
            last = next;
        }
    }
    let own = rings.iter().map(|r| area(r)).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0).signum();
    let mut rim: Vec<(usize, usize)> = vec![];
    for (a, b) in edges {
        let (p, q) = (dots[a], dots[b]);
        let (x, y) = (q[0] - p[0], q[1] - p[1]);
        let k = own * 1e-5 / x.hypot(y);
        let full = |k: f64| winds(rings, [(p[0] + q[0]) / 2.0 - y * k, (p[1] + q[1]) / 2.0 + x * k]) != 0;
        let e = match (full(k), full(-k)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => continue,
        };
        if !rim.contains(&e) {
            rim.push(e);
        }
    }
    let mut out = vec![];
    while let Some((first, mut at)) = rim.pop() {
        let (mut before, mut ring) = (first, vec![dots[first]]);
        while at != first {
            ring.push(dots[at]);
            let (p, q) = (dots[before], dots[at]);
            let turn = |e: &(usize, usize)| {
                let c = dots[e.1];
                let (u, v) = ([q[0] - p[0], q[1] - p[1]], [c[0] - q[0], c[1] - q[1]]);
                own * (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
            };
            let Some(k) = (0..rim.len()).filter(|k| rim[*k].0 == at).max_by(|a, b| turn(&rim[*a]).total_cmp(&turn(&rim[*b]))) else { break };
            (before, at) = rim.swap_remove(k);
        }
        if at == first && ring.len() >= 3 && area(&ring).abs() > 1e-3 {
            out.push(ring);
        }
    }
    out
}

pub fn rings(path: &BezPath) -> Vec<Vec<P>> {
    let mut rings: Vec<Vec<P>> = vec![];
    let mut cur: Vec<P> = vec![];
    flatten(path.iter(), 0.15, |el| match el {
        PathEl::MoveTo(p) => {
            if cur.len() > 2 {
                rings.push(std::mem::take(&mut cur));
            }
            cur = vec![[p.x, p.y]];
        }
        PathEl::LineTo(p) => cur.push([p.x, p.y]),
        PathEl::ClosePath => {
            if cur.len() > 2 {
                rings.push(std::mem::take(&mut cur));
            }
            cur.clear();
        }
        _ => {}
    });
    if cur.len() > 2 {
        rings.push(cur);
    }
    for r in &mut rings {
        r.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        while r.len() > 1 && (r[0][0] - r[r.len() - 1][0]).abs() < 1e-6 && (r[0][1] - r[r.len() - 1][1]).abs() < 1e-6 {
            r.pop();
        }
    }
    rings.retain(|r| r.len() >= 3 && area(r).abs() > 1e-3);
    cured(rings)
}

pub fn outer(rings: &[Vec<P>]) -> Vec<bool> {
    let areas: Vec<f64> = rings.iter().map(|r| area(r)).collect();
    let way = areas.iter().cloned().max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(1.0).signum();
    areas.iter().map(|a| a.signum() == way).collect()
}

pub fn fill(rings: &[Vec<P>]) -> Result<Vec<(Vec<P>, Vec<usize>)>, String> {
    let outer = outer(rings);
    let areas: Vec<f64> = rings.iter().map(|r| area(r)).collect();
    let within = |o: usize, h: usize| rings[h].iter().filter(|p| holds(&rings[o], **p)).count() * 2 > rings[h].len();
    let home: Vec<Option<usize>> = (0..rings.len()).map(|h| {
        let around = (0..rings.len()).filter(|o| !outer[h] && outer[*o] && areas[h].abs() < areas[*o].abs() && within(*o, h));
        around.min_by(|a, b| areas[*a].abs().total_cmp(&areas[*b].abs()))
    }).collect();
    let mut out = vec![];
    for o in (0..rings.len()).filter(|i| outer[*i]) {
        let holes = (0..rings.len()).filter(|h| home[*h] == Some(o));
        let (mut flat, mut starts, mut pts) = (vec![], vec![], vec![]);
        for (n, r) in std::iter::once(o).chain(holes).enumerate() {
            if n > 0 {
                starts.push(pts.len());
            }
            for p in &rings[r] {
                flat.extend([p[0], p[1]]);
                pts.push(*p);
            }
        }
        let tris = earcutr::earcut(&flat, &starts, 2).map_err(|e| format!("can't fill the letters: {e:?}"))?;
        out.push((pts, tris));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use skrifa::MetadataProvider;
    use skrifa::outline::{DrawSettings, OutlinePen};

    struct Pen(BezPath);

    impl OutlinePen for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to((x as f64, -y as f64));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to((x as f64, -y as f64));
        }
        fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
            self.0.quad_to((a as f64, -b as f64), (x as f64, -y as f64));
        }
        fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
            self.0.curve_to((a as f64, -b as f64), (c as f64, -d as f64), (x as f64, -y as f64));
        }
        fn close(&mut self) {
            self.0.close_path();
        }
    }

    fn spans(rings: &[Vec<P>], y: f64) -> Vec<(f64, f64)> {
        let mut x: Vec<(f64, i32)> = sides(rings).into_iter().filter(|(a, b)| (a[1] > y) != (b[1] > y)).map(|(a, b)| ((b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0], if b[1] > a[1] { 1 } else { -1 })).collect();
        x.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut out, mut n, mut from) = (vec![], 0, 0.0);
        for (p, way) in x {
            if n == 0 {
                from = p;
            }
            n += way;
            if n == 0 {
                out.push((from, p));
            }
        }
        out
    }

    #[test]
    fn letters_are_filled_like_their_outline() {
        let signs: Vec<char> = (33u8..127).map(char::from).chain("ÄÅÑÖÜßàçéñøŋųþĐŁŴΛΣΩγθμνσАМИѦђѣ£¥€©®→↕".chars()).collect();
        let mut wrong = vec![];
        for (name, data) in [
            ("Inter", &include_bytes!("../assets/fonts/Inter.ttf")[..]),
            ("Bricolage Grotesque", include_bytes!("../assets/fonts/BricolageGrotesque.ttf")),
            ("Instrument Serif", include_bytes!("../assets/fonts/InstrumentSerif-Regular.ttf")),
            ("Instrument Serif italic", include_bytes!("../assets/fonts/InstrumentSerif-Italic.ttf")),
            ("JetBrains Mono", include_bytes!("../assets/fonts/JetBrainsMono.ttf")),
        ] {
            let font = skrifa::FontRef::new(data).unwrap();
            let weights = font.axes().iter().find(|a| a.tag() == skrifa::Tag::new(b"wght")).map_or(vec![400.0], |a| vec![a.min_value(), (a.min_value() + a.max_value()) / 2.0, a.max_value()]);
            for weight in weights {
                let at = font.axes().location([("wght", weight)]);
                for c in &signs {
                    let Some(glyph) = font.charmap().map(*c).and_then(|g| font.outline_glyphs().get(g)) else { continue };
                    let mut pen = Pen(BezPath::new());
                    glyph.draw(DrawSettings::unhinted(skrifa::instance::Size::new(100.0), &at), &mut pen).unwrap();
                    let mut raw: Vec<Vec<P>> = vec![];
                    flatten(pen.0.iter(), 0.15, |e| match e {
                        PathEl::MoveTo(p) => raw.push(vec![[p.x, p.y]]),
                        PathEl::LineTo(p) => raw.last_mut().unwrap().push([p.x, p.y]),
                        _ => {}
                    });
                    let tris: Vec<Vec<P>> = fill(&rings(&pen.0)).unwrap().iter().flat_map(|(p, t)| t.chunks(3).map(|t| {
                        let mut v = t.iter().map(|k| p[*k]).collect::<Vec<P>>();
                        if area(&v) < 0.0 {
                            v.reverse();
                        }
                        v
                    }).collect::<Vec<_>>()).collect();
                    let (lo, hi) = raw.iter().flatten().fold((f64::MAX, f64::MIN), |s, p| (s.0.min(p[1]), s.1.max(p[1])));
                    let (mut whole, mut off) = (0.0, 0.0);
                    for i in 0..200 {
                        let y = lo + (hi - lo) * (i as f64 + 0.4937) / 200.0;
                        let (a, b) = (spans(&raw, y), spans(&tris, y));
                        let long = |s: &[(f64, f64)]| s.iter().map(|s| s.1 - s.0).sum::<f64>();
                        let both: f64 = a.iter().flat_map(|s| b.iter().map(|t| (s.1.min(t.1) - s.0.max(t.0)).max(0.0))).sum();
                        whole += long(&a);
                        off += long(&a) + long(&b) - 2.0 * both;
                    }
                    if off > whole * 0.01 {
                        wrong.push(format!("{c} in {name} {weight}: {:.0}%", off / whole * 100.0));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "filled in the wrong places: {wrong:?}");
    }
}
