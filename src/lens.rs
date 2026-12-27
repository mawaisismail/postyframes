use crate::film::{Film, Kind, Problem};

pub struct Lens {
    pub scene: usize,
    pub main: Option<String>,
    pub size: Vec<(f64, f64)>,
    pub seen: Vec<Option<f64>>,
    pub still: Vec<(f64, f64)>,
    pub stir: f64,
    pub fps: f64,
}

const FIRST: f64 = 0.3;

pub fn read(film: &Film) -> Vec<Lens> {
    let (w, h) = (film.w as f64, film.h as f64);
    let mut out = vec![];
    for (scene, s) in film.scenes.iter().enumerate() {
        let worlds: Vec<_> = s.nodes.iter().filter_map(|n| match &n.kind {
            Kind::Clip(c) => c.spots.as_ref().filter(|_| c.size == (film.w as u16, film.h as u16)),
            _ => None,
        }).collect();
        let [spots] = worlds[..] else { continue };
        let fps = film.fps as f64;
        let part = |n: &str| spots.names.iter().any(|(o, named)| *named && n.len() > o.len() + 1 && n.starts_with(o.as_str()) && n[o.len()..].starts_with('-'));
        let boxes = |i: usize| spots.at.iter().map(move |f| f[i]);
        let vast = |i: usize| {
            let (sum, n) = boxes(i).filter(|b| b[2] > b[0]).fold((0.0, 0.0), |(s, n), b| (s + ((b[2] - b[0]) * (b[3] - b[1])) as f64, n + 1.0));
            n == 0.0 || sum / n > w * h * 0.8
        };
        let there = |i: usize| boxes(i).filter(|b| b[2] > b[0] && b[2] > 0.0 && b[3] > 0.0 && (b[0] as f64) < w && (b[1] as f64) < h).count() as f64 > spots.at.len() as f64 * 0.85;
        let held = |i: usize| (0..spots.names.len()).any(|o| o != i && spots.names[o].1 && !vast(o) && {
            let (mut inside, mut all, mut own, mut around) = (0, 0, 0.0f64, 0.0f64);
            for (a, b) in boxes(i).zip(boxes(o)).filter(|(a, b)| a[2] > a[0] && b[2] > b[0]).step_by(5) {
                all += 1;
                inside += (a[0] >= b[0] - 1.0 && a[1] >= b[1] - 1.0 && a[2] <= b[2] + 1.0 && a[3] <= b[3] + 1.0) as usize;
                own += ((a[2] - a[0]) * (a[3] - a[1])) as f64;
                around += ((b[2] - b[0]) * (b[3] - b[1])) as f64;
            }
            all > 0 && inside * 100 > all * 95 && own < around * 0.9
        });
        let main = spots.lead.or_else(|| (0..spots.names.len()).filter(|i| spots.names[*i].1 && !part(&spots.names[*i].0) && !vast(*i) && spots.effort[*i] > 0.25 && there(*i) && !held(*i)).max_by(|a, b| spots.effort[*a].total_cmp(&spots.effort[*b])));
        let mut size = vec![];
        let mut seen = vec![];
        if let Some(i) = main {
            for b in boxes(i) {
                let b = b.map(|v| v as f64);
                let (x, y) = ((b[2] - b[0]).max(0.0), (b[3] - b[1]).max(0.0));
                size.push((x / w, y / h));
                let (vx, vy) = ((b[2].min(w) - b[0].max(0.0)).max(0.0), (b[3].min(h) - b[1].max(0.0)).max(0.0));
                seen.push((x > 1.0 && y > 1.0).then(|| vx * vy / (x * y)));
            }
        }
        let mut still: Vec<(f64, f64)> = vec![];
        let gap = (fps * 0.5).round().max(1.0) as usize;
        let calm = |k: usize| {
            let (a, b) = (spots.eye[k], spots.eye[(k + gap).min(spots.eye.len() - 1)]);
            let far = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
            let turn = (3..6).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
            far < 0.008 && turn < 0.0015
        };
        for k in 0..spots.eye.len().saturating_sub(gap) {
            let (a, b) = (k as f64 / fps, (k + gap) as f64 / fps);
            if calm(k) {
                match still.last_mut() {
                    Some(r) if a <= r.1 => r.1 = b,
                    _ => still.push((a, b)),
                }
            }
        }
        out.push(Lens { scene, main: main.map(|i| spots.names[i].0.clone()), size, seen, still, stir: spots.stir as f64 / w.min(h), fps });
    }
    out
}

fn small(l: &Lens) -> Option<(f64, f64, f64)> {
    let mut best: Option<(usize, usize)> = None;
    let mut from = None;
    for k in 0..=l.size.len() {
        let tiny = l.size.get(k).is_some_and(|(x, y)| x.max(*y) < 0.3 && x * y < 0.055) && l.seen[k].is_some_and(|s| s > 0.05);
        match (tiny, from) {
            (true, None) => from = Some(k),
            (false, Some(a)) => {
                if best.is_none_or(|b| k - a > b.1 - b.0) {
                    best = Some((a, k));
                }
                from = None;
            }
            _ => {}
        }
    }
    let (a, b) = best?;
    let share = l.size[a..b].iter().map(|(x, y)| x * y).sum::<f64>() / (b - a) as f64;
    ((b - a) as f64 / l.fps >= 3.0).then_some((a as f64 / l.fps, b as f64 / l.fps, share))
}

fn show(v: f64) -> String {
    if v > 0.0 && v < 0.01 {
        return "under 1%".into();
    }
    format!("{:.0}%", v * 100.0)
}

fn lost(film: &Film) -> Vec<Problem> {
    let (w, h) = (film.w as f64, film.h as f64);
    let mut out: Vec<Problem> = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let Kind::Clip(crate::clip::Clip { spots: Some(x), .. }) = &n.kind else { continue };
            let held = x.world.get();
            let Some(world) = held.as_ref().as_ref() else { continue };
            for (i, (name, _)) in x.names.iter().enumerate() {
                let Some(own) = world.own(i) else { continue };
                let mut most = 0.0f64;
                for b in x.at.iter().filter_map(|f| f.get(i)).filter(|b| b[2] > b[0]).map(|b| b.map(f64::from)) {
                    most = most.max(((b[2] - b[0]) / w).max((b[3] - b[1]) / h));
                }
                let all = world.clouds(i, 0.0).concat();
                let big = (0..3).map(|k| all.iter().fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p[k]), r.1.max(p[k])))).map(|r| r.1 - r.0).fold(0.0, f64::max);
                let step = (x.eye.len() / 12).max(1);
                let inside = x.eye.iter().enumerate().step_by(step).any(|(k, e)| {
                    let e = e.map(f64::from);
                    let long = (e[3] * e[3] + e[4] * e[4] + e[5] * e[5]).sqrt().max(1e-9);
                    let wide = (world.angle(k as f64 / film.fps as f64).to_radians() / 2.0).tan() * (w / h).max(h / w).hypot(1.0);
                    world.clouds(i, k as f64 / film.fps as f64).iter().flatten().any(|p| {
                        let d = [0, 1, 2].map(|a| p[a] - e[a]);
                        let along = (0..3).map(|a| d[a] * e[a + 3]).sum::<f64>() / long;
                        along > 0.0 && (d.iter().map(|v| v * v).sum::<f64>() - along * along).max(0.0).sqrt() < along * wide
                    })
                });
                let what = if inside && most < 0.01 {
                    format!("covers {:.1}% of the picture at most, so it can't be seen", most * 100.0)
                } else if !inside && big > 100.0 {
                    "is far too large for this camera: none of its corners is ever in the picture".to_string()
                } else {
                    continue;
                };
                if out.iter().any(|p| p.place == s.id && p.text.contains(&format!("{name} "))) {
                    continue;
                }
                let k = 1.0 / own as f64;
                let k = if k >= 100.0 { format!("{k:.0}") } else if k >= 0.01 { format!("{k:.3}") } else { format!("{k:.6}") };
                out.push(Problem { error: true, code: "model-size", text: format!("{name} keeps the size of its file with fit=\"none\", {} units, and {what}. scale=\"{k}\" makes it 1 unit large; without fit it is that by itself", (own as f64 * 1000.0).round() / 1000.0), place: s.id.clone(), time: Some((s.start, s.start + s.dur)) });
            }
        }
    }
    out
}

pub fn problems(film: &Film) -> Vec<Problem> {
    let mut out = lost(film);
    if film.dur <= 3.0 {
        return out;
    }
    let all = read(film);
    let last = film.scenes.len() - 1;
    for l in &all {
        let s = &film.scenes[l.scene];
        let place = s.id.clone();
        let mut say = |code: &'static str, text: String, a: f64, b: f64| out.push(Problem { error: false, code, text, place: place.clone(), time: Some((s.start + a, s.start + b)) });
        if l.scene == 0 && l.stir < 0.006 {
            say("still-start", format!("nothing visible moves in the first {FIRST} s. Let the camera and the main object be on their way at 0 s: <shot move=\"approach\"/>, and start its movement before the film does, like ramp(t, -0.5, 1.2)"), 0.0, FIRST);
        }
        let end = if l.scene == last { film.reads(s) - 2.5 } else { film.reads(s) };
        if let Some((a, b)) = l.still.iter().map(|r| (r.0, r.1.min(end))).filter(|r| r.1 - r.0 > 3.0).max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))) {
            say("still-camera", format!("the camera stands still for {:.1} s. Give the shot a path, like <shot on=\"…\" move=\"orbit\"/> (or approach, rise, follow, reveal)", b - a), a, b);
        }
        let Some(main) = &l.main else { continue };
        let name = main.trim_start_matches('#');
        if let Some((a, b, share)) = small(l) {
            say("small-3d", format!("{main} takes only {} of the frame for {:.1} s. Bring the camera closer: <shot on=\"{name}\" move=\"follow\"/>", show(share), b - a), a, b);
        }
        let whole = |k: usize| l.seen[k].is_none_or(|v| v > 0.75) || l.size[k].0 > 1.1 || l.size[k].1 > 1.1 && l.seen[k].is_some_and(|v| v > 0.3);
        let state = |v: f64| if v < 0.02 { "is out of the picture".to_string() } else { format!("is cut off, only {} of it shows,", show(v)) };
        if l.scene == 0 && !l.seen.is_empty() && !whole(0) {
            say("cut-start", format!("{main} {} in the very first frame. That frame is the cover: show it whole and large, <shot on=\"{name}\" move=\"follow\"/> keeps it so while it comes in", state(l.seen[0].unwrap_or(0.0))), 0.0, 1.0 / l.fps);
        }
        if l.scene == last && !l.seen.is_empty() {
            let until = ((film.reads(s) * l.fps).round() as usize).clamp(1, l.seen.len());
            let from = until.saturating_sub((l.fps * 1.2) as usize);
            let bad = (from..until).filter(|k| !whole(*k)).count();
            if bad as f64 > (until - from) as f64 * 0.6 {
                let v = l.seen[until - 1].unwrap_or(0.0);
                say("cut-close", format!("{main} {} at the close. End on the product, whole, together with the brand name: <shot at=\"{:.1}s\" on=\"{name}\" move=\"lower\" clear=\"top 30%\"/>", state(v), (s.dur - 3.2).max(0.0)), from as f64 / l.fps, s.dur);
            }
        }
    }
    out
}

pub fn tell(film: &Film) -> String {
    let mut out = String::new();
    for l in read(film) {
        let s = &film.scenes[l.scene];
        out += &format!("\n3D camera{}: ", if film.scenes.len() > 1 { format!(" in scene {}", s.id) } else { String::new() });
        out += &if l.still.is_empty() { "moves the whole time".to_string() } else { format!("stands still {}", l.still.iter().take(6).map(|r| format!("{:.1}–{:.1} s", s.start + r.0, s.start + r.1)).collect::<Vec<_>>().join(", ")) };
        if l.scene == 0 {
            out += &format!("; in the first {FIRST} s the fastest part moves by {} of the picture", if l.stir > 0.5 { "over 50%".to_string() } else { format!("{:.1}%", l.stir * 100.0) });
        }
        out += ".";
        if let Some(m) = &l.main {
            let at = |k: usize| l.size.get(k).map_or("0%".into(), |(x, y)| show((x * y).min(1.0)));
            let n = l.size.len();
            out += &format!(" Main object {m}: {} of the frame at the start, {} halfway, {} at the end.", at(0), at(n / 2), at(n.saturating_sub(1)));
        }
        out.push('\n');
    }
    out
}
