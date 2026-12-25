use crate::{film::{Film, Kind, Move, Problem}, stray::{above, called, line}, tree};

const STAYS: [&str; 9] = ["shake", "wobble", "pulse", "float", "drift", "swing", "spin", "leave", "bounce"];
const APART: [&str; 14] = ["sound", "audio", "voice", "camera", "shot", "captions", "story", "mark", "expect", "clock", "source", "video", "repeat", "draw"];
fn stays(m: &Move) -> bool {
    let f = &m.frames.0;
    let same = |a: &crate::film::Frame, b: &crate::film::Frame| format!("{:?}{:?}{:?}{:?}{:?}", a.opacity, a.tf, a.own, a.cut, a.draw) == format!("{:?}{:?}{:?}{:?}{:?}", b.opacity, b.tf, b.own, b.cut, b.draw);
    STAYS.contains(&m.anim.name.as_str()) || m.anim.alternate || m.anim.count > 1.0 || f.first().zip(f.last()).is_none_or(|(a, b)| same(a, b))
}

fn hides(m: &Move) -> bool {
    let f = if m.anim.reverse { m.frames.0.last() } else { m.frames.0.first() };
    f.is_some_and(|f| f.opacity.is_some_and(|o| o < 0.05) || f.cut.is_some() || f.draw.is_some())
}

pub fn problems(film: &Film, src: &str) -> Vec<Problem> {
    let tree = tree::read(src);
    let scenes: Vec<usize> = (0..tree.tags.len()).filter(|i| tree.tags[*i].name == "scene").collect();
    let mut out: Vec<Problem> = vec![];
    for (i, t) in tree.tags.iter().enumerate() {
        let Some(at) = t.get("at") else { continue };
        if APART.contains(&t.name.as_str()) || crate::parts::NAMES.contains(&t.name.as_str()) || ["split", "count-from", "morph", "path", "motion", "level"].iter().any(|k| t.get(k).is_some()) || above(&tree, i).any(|u| ["world", "repeat", "story"].contains(&u.name.as_str())) {
            continue;
        }
        let Some(k) = scenes.iter().position(|s| tree.under(i, *s)).filter(|k| *k < film.scenes.len()) else { continue };
        let (s, name) = (&film.scenes[k], called(t));
        let given = at.strip_suffix('s').and_then(|v| v.trim().parse::<f64>().ok());
        let own = |moves: &[Move]| -> Option<f64> {
            let all: Vec<&Move> = moves.iter().filter(|m| m.anim.name != "leave").collect();
            let from = all.iter().map(|m| m.anim.delay).reduce(f64::min)?;
            (all.iter().all(|m| m.anim.before) && !all.iter().all(|m| stays(m)) && !all.iter().any(|m| hides(m)) && from > 0.2 && given.is_none_or(|g| from >= g - 0.02 && from < g + 3.0)).then_some(from)
        };
        let mut found: Vec<(usize, Option<usize>, f64)> = vec![];
        for (n, node) in s.nodes.iter().enumerate() {
            if tree::bare(&node.label) == name {
                found.extend(own(&node.moves).map(|f| (n, None, f)));
            }
            if let Kind::Drawing(d) = &node.kind {
                found.extend(d.groups.iter().enumerate().filter(|g| g.1.name == name).filter_map(|(g, x)| own(&x.moves).map(|f| (n, Some(g), f))));
            }
        }
        let twins = tree.tags.iter().enumerate().filter(|(j, x)| called(x) == name && tree.under(*j, scenes[k])).count();
        if found.len() != 1 || twins != 1 && given.is_none() {
            continue;
        }
        let (n, g, from) = found[0];
        let here = |t: f64| crate::see::standing(film, k, n, g, s.start + t);
        if from >= film.reads(s) || !here(from - 0.05) {
            continue;
        }
        let first = (0..).map(|i| i as f64 * 0.1).take_while(|t| *t < from).find(|t| here(*t)).unwrap_or(0.0);
        if from - first < 0.2 {
            continue;
        }
        let style = t.get("style").and_then(|s| s.split(';').find_map(|p| p.trim().strip_prefix("animation:"))).map(str::trim).filter(|a| !a.is_empty());
        let value = style.map_or("animation: fade 0.2s both, and then your own".to_string(), |a| format!("style=\"animation: fade 0.2s both, {a}\""));
        out.push(Problem {
            error: false,
            code: "at-shows-early",
            text: format!("(line {}): at=\"{at}\" only starts its animation at {:.1} s, the element is on screen from {:.1} s. To bring it in at {:.1} s: {value}. If it should stand there before, leave out at and write the time as the delay of the animation", line(src, t), s.start + from, s.start + first, s.start + from),
            place: name,
            time: None,
        });
    }
    out
}
