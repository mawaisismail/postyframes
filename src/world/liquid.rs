use super::{V3, World};

const TIMES: [f64; 7] = [0.02, 0.5, 1.0, 2.0, 4.0, 6.0, 9.0];

pub(super) fn lid(profile: &str) -> bool {
    let p: Vec<(f32, f32)> = profile.split(',').filter_map(|p| p.split_whitespace().map(|v| v.parse().ok()).collect::<Option<Vec<f32>>>()).filter(|v| v.len() == 2).map(|v| (v[0], v[1])).collect();
    let [first, .., before, last] = p[..] else { return false };
    let high = p.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    first.0 <= 1e-4 && last.0 <= 1e-4 && before.0 > 0.0 && (last.1 - before.1).abs() < 1e-4 && last.1 >= high - 1e-4
}

impl World {
    pub(super) fn liquids(&mut self) {
        let want: Vec<usize> = (0..self.things.len()).filter(|k| self.things[*k].pourable).collect();
        self.things.iter_mut().for_each(|t| t.liquid = false);
        if want.is_empty() {
            return;
        }
        let walls: Vec<usize> = (0..self.things.len()).filter(|k| {
            let t = &self.things[*k];
            !(t.ground || t.endless || t.soft || t.air > 0.0 || t.night) && t.sea.is_none() && t.emit.is_none() && t.flame.is_none() && t.letters.is_none()
        }).collect();
        for t in TIMES {
            let at = self.at_all(t);
            let body = |k: usize| self.corners(k, t, &at).iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi): (V3, V3), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
            let round: Vec<(usize, (V3, V3))> = walls.iter().map(|k| (*k, body(*k))).collect();
            let found: Vec<usize> = want.iter().copied().filter(|k| !self.things[*k].liquid).filter(|k| {
                let (lo, hi) = body(*k);
                let wide = (hi[0] - lo[0]).max(hi[2] - lo[2]);
                wide > 1e-3 && round.iter().any(|(w, (a, b))| {
                    let around = [0, 2].iter().all(|c| a[*c] <= lo[*c] + 0.02 * wide && b[*c] >= hi[*c] - 0.02 * wide && b[*c] - a[*c] < 2.2 * wide);
                    w != k && around && a[1] <= lo[1] + 0.02 * wide && b[1] >= hi[1] + 0.03 * wide
                })
            }).collect();
            found.into_iter().for_each(|k| self.things[k].liquid = true);
        }
    }
}
