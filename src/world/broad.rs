use super::{V3, World, dot, turned};

fn hull(mut p: Vec<[f32; 2]>) -> f32 {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let side = |list: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut out: Vec<[f32; 2]> = vec![];
        for q in list {
            while let [.., a, b] = out[..] {
                if (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut ring = side(&mut p.iter().copied());
    ring.extend(side(&mut p.iter().rev().copied()));
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f32>().abs() / 2.0
}

impl World {
    pub fn shown(&self, id: &str, t: f64, w: usize, h: usize) -> Option<[f32; 4]> {
        let i = self.props.iter().position(|p| p.name.trim_start_matches('#') == id)?;
        self.spots(t, w, h).get(i).copied()
    }

    pub fn seen_from(&self, id: &str, times: &[f64]) -> Option<Vec<f32>> {
        let who = &self.props.iter().find(|p| p.name.trim_start_matches('#') == id)?.who;
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        Some(times.iter().map(|t| {
            let (low, high) = self.set_of(*t, true, Some(&pick)).iter().flat_map(|l| l.p).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (std::array::from_fn(|i| a[i].min(p[i])), std::array::from_fn(|i| b[i].max(p[i]))));
            let eye = self.view(*t, 1000, 1000).eye;
            (eye[0] - (low[0] + high[0]) / 2.0).atan2(eye[2] - (low[2] + high[2]) / 2.0).to_degrees()
        }).collect())
    }

    pub fn sides(&self, id: &str, times: &[f64], ways: usize, by: impl Fn(usize, f64) -> f32) -> Option<Vec<Vec<f32>>> {
        let who = &self.props.iter().find(|p| p.name.trim_start_matches('#') == id)?.who;
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        let seen = times.iter().map(|t| {
            let v = self.view(*t, 1000, 1000);
            let points: Vec<V3> = self.set_of(*t, true, Some(&pick)).iter().flat_map(|l| l.p).collect();
            (0..ways).map(|k| hull(points.iter().map(|p| turned(*p, [0.0, by(k, *t), 0.0])).map(|p| [dot(p, v.right), dot(p, v.up)]).collect())).collect()
        });
        Some(seen.collect())
    }
}
