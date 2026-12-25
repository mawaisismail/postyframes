use super::{World, lin};

const STEP: f64 = 0.1;
const WIDE: usize = 320;
pub const LEAST: f32 = 0.01;
const CLEARLY: f32 = 1.25;

thread_local! {
    pub static OFF: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub struct Lit {
    pub name: String,
    pub at: f64,
    pub part: f32,
    pub times: f32,
    pub place: &'static str,
    pub power: f32,
}

impl Lit {
    pub fn tell(&self, from: f64) -> String {
        if self.part < LEAST {
            return format!("{} at {:.1} s: hardly seen, only {:.1}% of the picture gets clearly brighter. If it is meant to be seen: about three times as strong (it gives {:.1} now), the place around it darker (<world light=\"night\"/>, or sunlight=\"#7d92c8\" sky=\"#3a4a78\"), or what it falls on brought into the picture", self.name, from + self.at, self.part * 100.0, self.power);
        }
        format!("{} at {:.1} s: {:.0}% of the picture gets clearly brighter ({}), there {:.1} times as bright as without it", self.name, from + self.at, (self.part * 100.0).max(1.0), self.place, self.times)
    }
}

impl World {
    fn burns(&self, k: usize, t: f64) -> f32 {
        let l = &self.lamps[k];
        if l.show.is_some_and(|(a, b)| t < a || t >= b) {
            return 0.0;
        }
        l.inside.iter().fold(l.power.at(t).max(0.0) * l.grow.at(t).clamp(0.0, 1.5), |v, g| {
            let g = &self.groups[*g];
            v * if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }
        })
    }

    fn goes_on(&self, k: usize, long: f64) -> Option<f64> {
        let v: Vec<f32> = (0..(long / STEP) as usize).map(|i| self.burns(k, i as f64 * STEP)).collect();
        let most = v.iter().copied().fold(0.0, f32::max);
        let dark = v.iter().position(|x| *x <= most * 0.05).filter(|_| most > 0.0)?;
        (dark..v.len()).find(|i| v[*i] >= most * 0.85).map(|i| i as f64 * STEP)
    }

    pub fn lit(&self, long: f64, w: f64, h: f64) -> Vec<Lit> {
        let mut sets: Vec<(String, f64, Vec<usize>)> = vec![];
        for k in 0..self.lamps.len() {
            let Some(at) = self.goes_on(k, long) else { continue };
            let name = self.lamps[k].inside.iter().find_map(|g| self.groups[*g].id.clone()).map_or("a <light>".to_string(), |n| format!("#{n}"));
            match sets.iter_mut().find(|s| (s.1 - at).abs() < 0.35) {
                Some(s) => {
                    s.1 = s.1.max(at);
                    s.2.push(k);
                    if !s.0.starts_with('#') || name.starts_with('#') && s.0.starts_with(name.as_str()) {
                        s.0 = name;
                    }
                }
                None => sets.push((name, at, vec![k])),
            }
        }
        let (w, h) = (WIDE, ((WIDE as f64 * h / w.max(1.0)) as usize).clamp(80, 640));
        sets.into_iter().take(6).filter_map(|(name, at, all)| [0.1, 1.0, 2.0].iter().filter(|d| at + **d < long).map(|d| self.pool_of(&name, at, at + d, &all, w, h)).scan(false, |done, l| {
            if *done {
                return None;
            }
            *done = l.part >= LEAST;
            Some(l)
        }).max_by(|a, b| a.part.total_cmp(&b.part))).collect()
    }

    fn pool_of(&self, name: &str, at: f64, t: f64, all: &[usize], w: usize, h: usize) -> Lit {
        let light = |px: &[u8]| -> Vec<f32> { px.chunks_exact(4).map(|p| 0.2126 * lin(p[0] as f32 / 255.0) + 0.7152 * lin(p[1] as f32 / 255.0) + 0.0722 * lin(p[2] as f32 / 255.0)).collect() };
        let power = all.iter().map(|k| self.burns(*k, t)).fold(0.0, f32::max);
        let on = light(&self.frame(t, w, h));
        OFF.set(all.to_vec());
        let off = light(&self.frame(t, w, h));
        OFF.set(vec![]);
        let mut more: Vec<(usize, f32)> = on.iter().zip(&off).enumerate().filter(|(_, (a, b))| **a - **b > 0.01).map(|(i, (a, b))| (i, (a + 0.005) / (b + 0.005))).filter(|x| x.1 > CLEARLY).collect();
        let n = more.len().max(1) as f32;
        let (x, y) = more.iter().fold((0.0, 0.0), |s, (i, _)| (s.0 + (i % w) as f32 / w as f32 / n, s.1 + (i / w) as f32 / h as f32 / n));
        more.sort_by(|a, b| a.1.total_cmp(&b.1));
        let place = match (x, y) {
            (x, y) if y < 0.38 => if x < 0.38 { "top left" } else if x > 0.62 { "top right" } else { "top" },
            (x, y) if y > 0.62 => if x < 0.38 { "bottom left" } else if x > 0.62 { "bottom right" } else { "bottom" },
            (x, _) => if x < 0.38 { "left" } else if x > 0.62 { "right" } else { "middle" },
        };
        Lit { name: name.to_string(), at, part: more.len() as f32 / (w * h) as f32, times: more.get(more.len() / 2).map_or(1.0, |m| m.1), place, power }
    }
}
