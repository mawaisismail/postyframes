use crate::{
    clip::Small,
    draw::{self, Canvas},
    film::Film,
    render,
};
use rayon::prelude::*;
use std::collections::BTreeMap;

const STEP: f64 = 0.1;
const NEAR: usize = 3;
const SIDE: usize = 96;
const SEEN: i32 = 24;
const LEAST: f64 = 0.8;
const CALM: f64 = 0.02;

type Tiny = Vec<[u8; 3]>;

pub struct Line {
    pub said: String,
    pub from: f64,
    pub held: f64,
}

struct Rest {
    comes: f64,
    stands: f64,
}

fn tiny(px: &[u8], (w, h): (usize, usize)) -> Tiny {
    let k = (w.min(h) as f64 / SIDE as f64).max(1.0);
    let (tw, th) = ((w as f64 / k).round().max(1.0) as usize, (h as f64 / k).round().max(1.0) as usize);
    let edge = |i: usize, n: usize, all: usize| (i * all / n, ((i + 1) * all / n).max(i * all / n + 1));
    (0..tw * th)
        .map(|i| {
            let ((x0, x1), (y0, y1)) = (edge(i % tw, tw, w), edge(i / tw, th, h));
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                px[(y * w + x0) * 4..(y * w + x1) * 4].as_chunks::<4>().0.iter().for_each(|p| (0..3).for_each(|c| sum[c] += p[c] as u32));
            }
            sum.map(|s| (s / ((x1 - x0) * (y1 - y0)) as u32) as u8)
        })
        .collect()
}

fn apart(a: &Tiny, b: &Tiny) -> f64 {
    a.iter().zip(b).filter(|(a, b)| (0..3).any(|c| (a[c] as i32 - b[c] as i32).abs() > SEEN)).count() as f64 / a.len().max(1) as f64
}

fn window(l: &Line, last: usize) -> (usize, usize, usize) {
    let at = |t: f64| (t / STEP).round() as usize;
    let c = (at(l.from) + NEAR).min(last);
    (at(l.from).saturating_sub(NEAR).min(last), c, at(l.from + l.held).saturating_sub(NEAR).clamp(c, last))
}

fn measure(film: &Film, lines: &[&Line]) -> Vec<Rest> {
    let last = ((film.end() - 0.5 / film.fps as f64) / STEP).max(0.0) as usize;
    let spans: Vec<_> = lines.iter().map(|l| window(l, last)).collect();
    let mut need: Vec<usize> = spans.iter().flat_map(|(a, c, e)| [*a].into_iter().chain(*c..=*e)).collect();
    need.sort_unstable();
    need.dedup();
    let _small = Small::on();
    let all: BTreeMap<usize, Tiny> = need
        .par_iter()
        .map_init(|| Canvas::new(film), |canvas, k| (*k, tiny(&render::over_grey(canvas.draw(&draw::shot(film, *k as f64 * STEP).plain(), false).to_vec()), (film.w as usize, film.h as usize))))
        .collect();
    spans
        .iter()
        .map(|(a, c, e)| Rest {
            comes: apart(&all[a], &all[c]),
            stands: (*c..=e.saturating_sub(NEAR).max(*c)).map(|k| apart(&all[&k], &all[&(k + NEAR).min(*e)])).fold(apart(&all[c], &all[e]), f64::max),
        })
        .collect()
}

pub fn tell(film: &Film, lines: &[Line]) -> String {
    let asked: Vec<&Line> = lines.iter().filter(|l| l.held >= LEAST && l.said.chars().filter(|c| c.is_alphanumeric()).count() > 1).collect();
    let seen = measure(film, &asked);
    let all = std::env::var("PF_IDLE").is_ok();
    let mut out = String::new();
    let mut quiet = 0;
    for (l, r) in asked.iter().zip(&seen) {
        let calm = r.comes.max(r.stands) < CALM;
        quiet += calm as usize;
        if calm || all {
            out += &format!("{}{:.1} s  \"{}\"  comes {:.1}%  stands {:.1}%\n", if calm { "QUIET " } else { "      " }, l.from, l.said, r.comes * 100.0, r.stands * 100.0);
        }
    }
    out + &format!("{quiet} of {} lines\n", asked.len())
}
