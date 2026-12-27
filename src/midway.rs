use crate::{
    film::{Enter, Film, Kind, Move, Problem},
    track::{Who, clouds},
    vector::{Alive, Ink, blend},
};
use vello_cpu::kurbo::{BezPath, PathEl, Point, flatten};

const SEEN: f64 = 0.02;

pub struct Mid {
    pub t: f64,
    pub why: String,
}

struct Step<'a> {
    scene: usize,
    from: f64,
    to: f64,
    who: String,
    filled: bool,
    piece: (usize, usize),
    shapes: [&'a BezPath; 2],
}

fn steps(film: &Film) -> Vec<Step<'_>> {
    let mut out = vec![];
    for (k, s) in film.scenes.iter().enumerate() {
        for (at, n) in s.nodes.iter().enumerate() {
            let Kind::Drawing(d) = &n.kind else { continue };
            for (j, p) in d.pieces.iter().enumerate() {
                let Some(Alive::Morph { shapes, start, each, hold }) = p.live.as_deref() else { continue };
                let own = d.ids.iter().find(|x| x.1 == j).map(|x| x.0.clone());
                let who = own.or_else(|| p.groups.iter().rev().map(|g| &d.groups[*g].name).find(|g| g.starts_with('#')).map(|g| format!("a shape in {g}"))).unwrap_or_else(|| "a shape".into());
                for (i, w) in shapes.windows(2).enumerate() {
                    let from = n.since + start + i as f64 * (each + hold) + hold;
                    if from + each * 0.5 < s.dur {
                        out.push(Step { scene: k, from: s.start + from, to: s.start + from + each, who: who.clone(), filled: !matches!(p.fill, Ink::None), piece: (at, j), shapes: [&w[0], &w[1]] });
                    }
                }
            }
        }
    }
    out
}

fn builds(film: &Film) -> Vec<Mid> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Drawing(d) = &n.kind else { continue };
            let span = |m: &[Move]| m.iter().filter(|m| m.anim.count.is_finite() && m.anim.name != "leave").map(|m| (m.anim.delay, m.anim.delay + m.anim.dur * m.anim.count)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            let mut all: Vec<(f64, f64)> = d.groups.iter().filter_map(|g| span(&g.moves)).filter(|x| x.1 - x.0 > 0.05).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut runs: Vec<(f64, f64, usize)> = vec![];
            for (a, b) in all {
                match runs.last_mut() {
                    Some(r) if a < r.1 => (r.1, r.2) = (r.1.max(b), r.2 + 1),
                    _ => runs.push((a, b, 1)),
                }
            }
            out.extend(runs.into_iter().filter(|r| r.2 >= 4 && r.0 < s.dur).map(|(a, b, c)| Mid { t: s.start + (a + b.min(s.dur)) / 2.0, why: format!("{c} pieces are on their way") }));
        }
    }
    out
}

pub fn all(film: &Film, most: usize) -> Vec<Mid> {
    let mut found: Vec<Mid> = vec![];
    for x in steps(film) {
        let t = (x.from + x.to) / 2.0;
        match found.iter_mut().find(|m| (m.t - t).abs() < 0.05) {
            Some(m) => m.why = "several shapes are halfway to the next".into(),
            None => found.push(Mid { t, why: format!("{} is halfway to its next shape", x.who) }),
        }
    }
    found.extend(crate::carry::changes(film));
    for s in film.scenes.iter().skip(1).filter(|s| matches!(s.enter, Enter::Grow | Enter::Into | Enter::Cells)) {
        found.push(Mid { t: s.start + s.over * 0.5, why: format!("scene {} is halfway in", s.id) });
    }
    found.extend(builds(film));
    let mut out: Vec<Mid> = vec![];
    for m in found {
        if out.len() < most && m.t > 0.1 && m.t < film.end() - 0.1 && out.iter().all(|o| (o.t - m.t).abs() > 0.25) {
            out.push(m);
        }
    }
    out.sort_by(|a, b| a.t.total_cmp(&b.t));
    out
}

pub fn into(times: &mut [f64], mids: &[Mid]) {
    let mut free: Vec<usize> = (1..times.len().saturating_sub(1)).collect();
    for m in mids {
        let Some(k) = (0..free.len()).min_by(|a, b| (times[free[*a]] - m.t).abs().total_cmp(&(times[free[*b]] - m.t).abs())) else { return };
        times[free.remove(k)] = m.t;
    }
    times.sort_by(f64::total_cmp);
}

fn outlines(p: &BezPath) -> Vec<Vec<Point>> {
    let mut all: Vec<Vec<Point>> = vec![];
    flatten(p, 0.5, |e| match e {
        PathEl::MoveTo(p) => all.push(vec![p]),
        PathEl::LineTo(p) => all.iter_mut().last().into_iter().for_each(|l| l.push(p)),
        _ => {}
    });
    all.retain(|l| l.len() > 3 && l.len() < 1200);
    all
}

fn area(l: &[Point]) -> f64 {
    (0..l.len()).map(|i| l[i].to_vec2().cross(l[(i + 1) % l.len()].to_vec2())).sum::<f64>() / 2.0
}

fn crossed(l: &[Point]) -> f64 {
    let n = l.len();
    let mut worst = 0.0f64;
    for i in 0..n {
        let (a, b) = (l[i], l[(i + 1) % n]);
        for j in i + 2..n {
            let (c, d) = (l[j], l[(j + 1) % n]);
            if (j + 1) % n == i || a.x.max(b.x) < c.x.min(d.x) || c.x.max(d.x) < a.x.min(b.x) || a.y.max(b.y) < c.y.min(d.y) || c.y.max(d.y) < a.y.min(b.y) {
                continue;
            }
            let (u, v) = (b - a, d - c);
            let k = u.cross(v);
            if k.abs() < 1e-9 {
                continue;
            }
            let (s, t) = ((c - a).cross(v) / k, (c - a).cross(u) / k);
            if !(0.001..0.999).contains(&s) || !(0.001..0.999).contains(&t) {
                continue;
            }
            let at = a + u * s;
            let one = area(&[&[at], &l[i + 1..=j]].concat()).abs();
            let two = area(&[&[at], &l[j + 1..], &l[..=i]].concat()).abs();
            worst = worst.max(one.min(two) / (one + two).max(1e-9));
        }
    }
    worst
}

fn tangle(p: &BezPath) -> f64 {
    let all = outlines(p);
    let size = |l: &[Point]| { let r = l.iter().fold(vello_cpu::kurbo::Rect::from_points(l[0], l[0]), |r, p| r.union_pt(*p)); r.area() };
    let most = all.iter().map(|l| size(l)).fold(0.0, f64::max);
    all.iter().filter(|l| size(l) > most * 0.2).map(|l| crossed(l)).fold(0.0, f64::max)
}

fn share(film: &Film, x: &Step) -> f64 {
    let (w, h) = (film.w as f64, film.h as f64);
    let scene = &film.scenes[x.scene];
    let who = Who::Piece(x.scene, x.piece.0, x.piece.1);
    [x.from, x.to].map(|t| {
        let all = clouds(film, who, (t - scene.start).clamp(0.0, scene.dur - 1e-3)).concat();
        let span = |k: usize, most: f64| all.iter().fold((most, 0.0f64), |s, p| (s.0.min(p[k].clamp(0.0, most)), s.1.max(p[k].clamp(0.0, most))));
        let (a, b) = (span(0, w), span(1, h));
        (a.1 - a.0).max(0.0) * (b.1 - b.0).max(0.0) / (w * h)
    }).into_iter().fold(0.0, f64::max)
}

pub fn judge(film: &Film, problems: &mut Vec<Problem>) {
    for x in steps(film).into_iter().filter(|x| x.filled) {
        let calm = x.shapes.iter().map(|s| tangle(s)).fold(0.0, f64::max);
        let Some((u, worst)) = [0.5, 0.35, 0.65].iter().map(|u| (*u, tangle(&blend(x.shapes[0], x.shapes[1], *u)))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.total_cmp(&a.0))) else { continue };
        let size = |p: &BezPath| outlines(p).iter().map(|l| area(l).abs()).sum::<f64>();
        let least = x.shapes.iter().map(|s| size(s)).fold(f64::MAX, f64::min);
        let (thin, left) = [0.5, 0.4, 0.6].iter().map(|u| (*u, size(&blend(x.shapes[0], x.shapes[1], *u)) / least.max(1e-9))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.5, 1.0));
        let flat = least > 1.0 && left < 0.2;
        if !flat && (worst < 0.04 || worst < calm * 2.0) {
            continue;
        }
        if share(film, &x) < SEEN {
            continue;
        }
        let t = x.from + (x.to - x.from) * if flat { thin } else { u };
        let what = if flat { format!("shrinks to {:.0}% of its size at {} s", left * 100.0, crate::cause::neat(t)) } else { format!("crosses itself at {} s", crate::cause::neat(t)) };
        let same = x.shapes[0].elements().len() == x.shapes[1].elements().len();
        let fix = if same { "Start both paths at the same corner and draw both the same way round" } else { "Put a simple shape between them: morph=\"M… Z | M… Z\", first a round one, then the last one" };
        problems.push(Problem { error: false, code: "change", text: format!("{} {what}, halfway to its next shape, so it looks broken there. {fix}", x.who), place: film.scenes[x.scene].id.clone(), time: Some((x.from, x.to)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_that_crosses_itself_is_found() {
        let of = |d: &str| BezPath::from_svg(d).unwrap();
        let (a, b, c) = (of("M0 0H100V100H0Z"), of("M100 0H0V100H100Z"), of("M50 0L100 50L50 100L0 50Z"));
        assert!(tangle(&a) < 0.01 && tangle(&c) < 0.01);
        assert!(tangle(&of("M0 0L100 100L100 0L0 100Z")) > 0.4);
        assert!(tangle(&blend(&a, &c, 0.5)) < 0.01);
        assert!(tangle(&blend(&a, &b, 0.4)) < 0.01);
    }

    #[test]
    fn the_middles_take_the_place_of_the_nearest_moments() {
        let mut t: Vec<f64> = (0..6).map(f64::from).collect();
        into(&mut t, &[Mid { t: 2.2, why: String::new() }, Mid { t: 4.9, why: String::new() }]);
        assert_eq!(t, [0.0, 1.0, 2.2, 3.0, 4.9, 5.0]);
    }
}
