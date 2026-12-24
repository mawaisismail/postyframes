use super::{V3, World, add, cross, dot, mul, norm, sub};

#[derive(Clone)]
pub(super) struct Asked {
    kind: Kind,
    on: Option<String>,
    size: Option<[f32; 2]>,
    soft: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Panes(u32, u32),
    Blinds,
    Door,
}

#[derive(Clone, Copy)]
pub(super) struct Window {
    centre: V3,
    n: V3,
    a: V3,
    b: V3,
    full: [f32; 2],
    every: [f32; 2],
    open: [f32; 2],
    soft: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Cast {
    pub centre: V3,
    pub a: V3,
    pub b: V3,
    pub t: V3,
    pub full: [f32; 2],
    pub every: [f32; 2],
    pub open: [f32; 2],
    pub soft: [f32; 2],
    pub long: [f32; 2],
    pub least: f32,
}

pub(super) fn asked(a: &dyn Fn(&str) -> Option<String>) -> Result<Option<Asked>, String> {
    let Some(kind) = a("window") else {
        return match ["window-on", "window-size", "window-soft"].iter().find(|k| a(k).is_some()) {
            Some(k) => Err(format!("<world> {k} needs window too, like window=\"3x3\"")),
            None => Ok(None),
        };
    };
    let bad = || format!("window=\"{kind}\" is the window the sun shines through: window (3 panes across, 3 high), window=\"2x3\", window=\"blinds\" or window=\"door\"");
    let kind = match kind.trim() {
        "" => Kind::Panes(3, 3),
        "blinds" => Kind::Blinds,
        "door" => Kind::Door,
        v => {
            let n: Vec<u32> = v.split('x').filter_map(|v| v.trim().parse().ok()).filter(|n| (1..=12).contains(n)).collect();
            let [x, y] = n[..] else { return Err(bad()) };
            Kind::Panes(x, y)
        }
    };
    let size = a("window-size").map(|v| {
        let n: Vec<f32> = v.split_whitespace().filter_map(|v| v.parse().ok()).filter(|v: &f32| *v > 0.0).collect();
        if let [w, h] = n[..] { Ok([w, h]) } else { Err(format!("window-size=\"{v}\" is how wide and how high the window is, in units, like window-size=\"3 4\"")) }
    }).transpose()?;
    let soft = a("window-soft").map(|v| v.parse::<f32>().ok().filter(|v| (0.0..=30.0).contains(v)).ok_or(format!("window-soft=\"{v}\" is how soft the edges of the light are, in degrees from 0 to 30, like window-soft=\"2\""))).transpose()?.unwrap_or(2.0);
    Ok(Some(Asked { kind, on: a("window-on").map(|v| format!("#{}", v.trim().trim_start_matches('#'))), size, soft }))
}

fn axes(sun: V3) -> (V3, V3, V3) {
    let flat = (sun[0] * sun[0] + sun[2] * sun[2]).sqrt();
    let n = if flat > 0.3 { norm([sun[0], 0.0, sun[2]]) } else { sun };
    let a = if n[0].abs() + n[2].abs() > 0.05 { norm(cross([0.0, 1.0, 0.0], n)) } else { [1.0, 0.0, 0.0] };
    (n, a, cross(n, a))
}

impl World {
    pub(super) fn windowed(&mut self, asked: &Asked, long: f64) -> Result<(), String> {
        let who: Vec<usize> = match &asked.on {
            Some(id) => {
                let p = self.props.iter().find(|p| p.named && p.name == *id);
                p.ok_or_else(|| format!("window-on=\"{id}\" is not in this world. It is the id of the thing the light falls on, like window-on=\"#cup\""))?.who.clone()
            }
            None => self.shots.first().and_then(|s| s.keys.last()).cloned().unwrap_or_default(),
        };
        let t = long * 0.5;
        let at = self.at_all(t);
        let main: Vec<usize> = match (&asked.on, self.shots.first().and_then(|s| s.lead.as_ref())) {
            (None, Some(lead)) => self.props.iter().find(|p| p.named && p.name.trim_start_matches('#') == lead.trim_start_matches('#')).map(|p| p.who.clone()).unwrap_or(who.clone()),
            _ => who.clone(),
        };
        let span = |who: &[usize]| who.iter().filter(|k| !self.things[**k].ground && !self.things[**k].endless).flat_map(|k| self.corners(*k, t, &at)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi): (V3, V3), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let ((lo, hi), (all_lo, all_hi)) = (span(&main), span(&who));
        let (mid, wide, high) = if lo[0] > hi[0] {
            ([0, 1, 2].map(|i| self.look[i].at(0.0)), 1.0, 1.0)
        } else {
            (mul(add(lo, hi), 0.5), (hi[0] - lo[0]).max(hi[2] - lo[2]).max((all_hi[0] - all_lo[0]).max(all_hi[2] - all_lo[2]) * 0.4).max(0.05), (hi[1] - lo[1]).max(0.05))
        };
        let sun = self.air.at(0.0).sun;
        let (n, a, b) = axes(sun);
        let steep = (sun[1] / dot(sun, n).max(0.05)).abs().min(3.0);
        let around = [wide * 1.15, (high + wide * steep).max(wide * 0.6)];
        let (count, bars) = match asked.kind {
            Kind::Panes(x, y) => ([x, y], [0.1, 0.07]),
            Kind::Blinds => ([1, 14], [0.0, 0.42]),
            Kind::Door => ([1, 1], [0.0, 0.0]),
        };
        let usual = match asked.kind {
            Kind::Blinds => [around[0] * 2.4, around[1] * 2.4],
            _ => [0, 1].map(|i| around[i] * (count[i] as f32 + (count[i] - 1) as f32 * bars[i])),
        };
        let full = asked.size.unwrap_or(usual);
        let every = [0, 1].map(|i| { let c = count[i] as f32; full[i] / (c - if asked.kind == Kind::Blinds { bars[i] } else { bars[i] / (1.0 + bars[i]) }) });
        let open = [0, 1].map(|i| (full[i] - every[i] * (count[i] - 1) as f32).max(1e-4));
        let aim = [0, 1].map(|i| ((count[i] - 1) / 2) as f32 * every[i] + open[i] * 0.5 - full[i] * 0.5);
        let near = if asked.kind == Kind::Blinds { full[0].min(full[1]) * 0.8 } else { open[0].min(open[1]) * 2.2 };
        let away = near.max(wide * 2.0 / dot(sun, n).max(0.2));
        let centre = sub(add(mid, mul(sun, away)), add(mul(a, aim[0]), mul(b, aim[1])));
        self.window = Some(Window { centre, n, a, b, full, every, open, soft: asked.soft.to_radians() });
        Ok(())
    }
}

impl Window {
    pub(super) fn cast(&self, sun: V3, least: f32) -> Cast {
        let into = dot(sun, self.n);
        let clear = into > 0.03;
        let k = 1.0 / into.max(0.03);
        let lean = [dot(sun, self.a) * k, dot(sun, self.b) * k];
        let [a, b] = [0, 1].map(|i| sub([self.a, self.b][i], mul(self.n, lean[i])));
        Cast {
            centre: self.centre,
            a,
            b,
            t: mul(self.n, -k),
            full: if clear { self.full } else { [0.0; 2] },
            every: self.every,
            open: self.open,
            soft: lean.map(|l| self.soft * (1.0 + l * l).sqrt()),
            long: [dot(a, a).sqrt(), dot(b, b).sqrt()],
            least,
        }
    }
}

fn past(x: f32, every: f32, open: f32) -> f32 {
    let n = (x / every).floor();
    n * open + (x - n * every).min(open)
}

impl Cast {
    pub fn light(&self, p: V3, away: f32, slant: f32) -> f32 {
        let d = sub(p, self.centre);
        let t = dot(d, self.t);
        if t <= 0.0 {
            return 0.0;
        }
        let least = self.least * away / slant.max(0.2);
        let side = |x: f32, i: usize| {
            let wide = (t * self.soft[i]).max(least * self.long[i]).max(1e-5);
            let x = x + self.full[i] * 0.5;
            let at = |x: f32| past(x.clamp(0.0, self.full[i]), self.every[i], self.open[i]);
            (at(x + wide * 0.5) - at(x - wide * 0.5)) / wide
        };
        side(dot(d, self.a), 0) * side(dot(d, self.b), 1)
    }

    pub fn packed(&self) -> [[f32; 4]; 6] {
        let four = |v: V3, k: f32| [v[0], v[1], v[2], k];
        [
            four(self.a, self.every[0]),
            four(self.b, self.every[1]),
            four(self.t, self.least),
            four(self.centre, 0.0),
            [self.full[0], self.full[1], self.open[0], self.open[1]],
            [self.soft[0], self.soft[1], self.long[0], self.long[1]],
        ]
    }
}
