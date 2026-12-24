use super::World;

impl World {
    pub fn clouds(&self, prop: usize, t: f64) -> Vec<Vec<[f64; 3]>> {
        let Some(p) = self.props.get(prop) else { return vec![] };
        let solid = |k: &usize| { let th = &self.things[*k]; th.emit.is_none() && th.flame.is_none() && th.sea.is_none() };
        let mut who: Vec<usize> = p.who.iter().copied().filter(solid).collect();
        if who.is_empty() {
            who = p.who.clone();
        }
        let mut out: Vec<Vec<[f64; 3]>> = vec![vec![]; who.len()];
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        for l in self.any_of(t, true, Some(&pick), true).iter() {
            let Some(i) = who.iter().position(|k| *k == l.who) else { continue };
            let one = l.p[0] == l.p[1] && l.p[1] == l.p[2];
            l.p.iter().take(if one { 1 } else { 3 }).for_each(|p| out[i].push(p.map(f64::from)));
        }
        out.into_iter().filter(|c| !c.is_empty()).map(|c| { let step = c.len() / 1500 + 1; c.into_iter().step_by(step).collect() }).collect()
    }

    pub fn angle(&self, t: f64) -> f64 {
        self.fov.at(t) as f64
    }

    pub fn own(&self, prop: usize) -> Option<f32> {
        self.props.get(prop).and_then(|p| p.own)
    }

    pub fn alive(&self, prop: usize) -> bool {
        self.props.get(prop).is_some_and(|p| p.who.iter().all(|k| { let th = &self.things[*k]; th.emit.is_some() || th.flame.is_some() || th.sea.is_some() }))
    }

    pub fn faded(&self, prop: usize, t: f64) -> f64 {
        let all = self.fades(t);
        self.props.get(prop).map_or(0.0, |p| p.who.iter().map(|k| all[*k]).fold(0.0, f32::max) as f64)
    }
}
