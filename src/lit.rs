use super::*;

const LAMPS: [&str; 5] = ["light", "power", "fire", "lit", "flame"];

fn strength(kind: &str) -> f64 {
    match kind {
        "desk-lamp" => 5.0,
        "scooter" | "car" => 1.5,
        "bus" => 1.6,
        "street-lamp" => 1.6,
        "house" => 3.0,
        "lantern" => 3.6,
        _ => 1.0,
    }
}

fn heads(kind: &str) -> bool {
    matches!(kind, "scooter" | "car" | "bus")
}

pub(super) fn insists(low: &str) -> bool {
    crate::stage::told(low, &["daylight", "sunny", "noon", "afternoon", "midday", "bright day", "by day", "in the sun"])
}

pub(super) fn pool(a: &Actor, attrs: &str) -> String {
    let Some(on) = a.joints.iter().find(|j| j.0 == "light" && j.1.contains("light_on")).map(|j| j.1.split('*').next_back().unwrap_or("light_on")) else { return String::new() };
    if !a.joints.iter().any(|j| j.0 == "beam" && j.1 == "0.3") {
        return String::new();
    }
    let (x, y) = if a.kind == "car" { (2.1, 0.72) } else { (0.75, 1.15) };
    let lamp = |cone: u32, power: &str| format!("<light pos=\"{x} {y} 0\" to=\"{} 0 0\" cone=\"{cone}\" beam=\"0\" color=\"#ffae52\" power=\"{{{power}*{on}}}\" reach=\"6.5\"/>", num(x + 2.35));
    format!("    <group{}>{}{}</group>\n", attrs.replacen(&format!(" id=\"{}", a.id), &format!(" id=\"{}-glow", a.id), 1), lamp(78, "6"), lamp(112, "3.5"))
}

pub(super) fn edge(a: &Actor, pos: &str, lamp: bool) -> String {
    let (back, front, cone, aim, less, s) = match a.kind.as_str() {
        "desk-lamp" if lamp => (0.0, 8.0, 20.0, 0.8, 0.8, 1.0),
        "street-lamp" if lamp => (6.0, 4.0, 50.0, 0.7, 0.3, 1.6),
        k => (if lamp && !heads(k) { 4.0 } else { 10.0 }, if lamp { 14.0 } else { 0.0 }, 40.0, 0.6, 0.0, (a.size[0].max(a.size[1]) * a.k / 1.85).clamp(0.7, 3.0)),
    };
    let side = if a.kind == "street-lamp" { 0.4 } else { 0.0 };
    let one = |x: f64, y: f64, z: f64, power: f64, cone: f64, color: &str| {
        if power == 0.0 {
            return String::new();
        }
        let power = if less > 0.0 { format!("{{{}*(1 - {less}*light_on)}}", num(power)) } else { num(power) };
        format!("<light pos=\"{} {} {}\" to=\"{} {} 0\" cone=\"{}\" beam=\"0\" color=\"#{color}\" power=\"{power}\" reach=\"{}\"/>", num((x + side) * s), num(y * s), num(z * s), num(side * s), num(aim * s), num(cone), num(8.0 * s))
    };
    format!("    <group id=\"{}-edge\" pos=\"{pos}\">{}{}{}</group>\n", a.id, one(-1.4, 2.7, -2.2, back, cone, "cfd6ff"), one(1.6, 2.7, -2.2, back, cone, "cfd6ff"), one(-1.4, 3.8, 3.0, front, cone * 0.8, "e8e6ff"))
}

fn inside(w: f64, h: f64, at: [f64; 3], shelves: bool) -> String {
    let (pw, ph) = (512.0, (256.0 * h / w).round() * 2.0);
    let mut s = String::new();
    for (k, y) in [ph * 0.44, ph * 0.78].iter().enumerate().filter(|_| shelves) {
        s += &format!("<div style=\"position:absolute; left:26px; top:{}px; width:460px; height:9px; background:#7a431f\"></div>", num(*y));
        let n = 6 - k;
        for i in 0..n {
            let (a, b) = ([52, 38, 60, 44, 56, 40][(i + k * 2) % 6], [34, 58, 30, 46, 38, 52][(i + k * 2) % 6]);
            let r = a.min(b) / 2;
            s += &format!("<div style=\"position:absolute; left:{}px; top:{}px; width:{a}px; height:{b}px; border-radius:{r}px {r}px 6px 6px; background:#{}\"></div>", 44 + i * if n == 6 { 74 } else { 88 }, num(y - b as f64), ["a65a28", "8a4a24", "b86d30"][(i + k) % 3]);
        }
    }
    format!("<mesh shape=\"plane\" size=\"{w} 1 {h}\" pos=\"{} {} {}\" turn=\"90 0 0\" color=\"#ffffff\" glow light=\"off\" shadow=\"off\" opacity=\"{{0.96*light_on}}\"><skin width=\"{pw}\" height=\"{ph}\"><div style=\"position:absolute; inset:0; background:radial-gradient(circle at 50% 12%, #ffe9b0 0%, #ffca70 38%, #d98a3c 78%, #a8602a 100%)\"></div>{s}</skin></mesh>", at[0], at[1], at[2])
}

impl Stage<'_> {
    pub(super) fn lamp(&self) -> Option<usize> {
        self.cast.iter().position(|a| a.joints.iter().any(|j| LAMPS.contains(&j.0.as_str()) && j.1.contains("light_on"))).or_else(|| self.lets.iter().any(|l| l.0 == "light_on").then(|| self.cast.iter().position(|a| a.kind == "shop"))?)
    }

    pub(super) fn flame(&self) -> bool {
        matches!(self.cast[self.hero].kind.as_str(), "candle" | "lantern")
    }

    fn shown(&self, low: &str, lamp: usize) -> Vec<usize> {
        let mut v: Vec<(usize, usize)> = (0..self.cast.len()).filter(|i| *i != lamp && self.cast[*i].raw.is_none() && !matches!(self.cast[*i].kind.as_str(), "table" | "bus" | "car")).map(|i| (low.find(self.cast[i].id.trim_end_matches(|c: char| c.is_ascii_digit())).unwrap_or(usize::MAX), i)).collect();
        v.sort();
        v.into_iter().map(|p| p.1).collect()
    }

    pub(super) fn light_up(&mut self, low: &str, lamp: usize, day: bool) {
        let kind = self.cast[lamp].kind.clone();
        let k = if day && heads(&kind) { 1.0 } else { strength(&kind) };
        let haze = if day && heads(&kind) { Some("0") } else if kind == "desk-lamp" { Some("0") } else if heads(&kind) { Some("0.3") } else { None };
        for j in self.cast.iter_mut().filter(|a| a.kind == kind).flat_map(|a| a.joints.iter_mut()).filter(|j| j.0 == "beam") {
            j.1 = haze.unwrap_or("1").into();
        }
        for j in self.cast.iter_mut().flat_map(|a| a.joints.iter_mut()).filter(|j| LAMPS.contains(&j.0.as_str()) && j.1.starts_with("light_on")) {
            if (k - 1.0).abs() > 0.01 {
                j.1 = format!("{}*{}", num(k), j.1);
            }
        }
        let near = self.shown(low, lamp);
        match kind.as_str() {
            "desk-lamp" => self.aim(lamp, &near),
            "street-lamp" => self.stop(lamp, &near),
            "campfire" if self.place == Place::Room => self.hearth(lamp),
            "shop" => self.window(lamp, &near),
            _ => {}
        }
    }

    fn aim(&mut self, lamp: usize, near: &[usize]) {
        let (at, k) = (self.cast[lamp].at, self.cast[lamp].k);
        let has = |n: &str| self.lets.iter().any(|l| l.0 == n);
        let (unfold, bend) = (has("unfold"), has("bend"));
        let look = |i: usize, elbow: f64| {
            let q = &self.cast[i];
            let (x, z) = ((q.at[0] - at[0]) / k, (q.at[2] - at[2]) / k);
            let up = (elbow - 25.0f64).to_radians();
            let (hx, hy) = (0.66 * up.sin() - 0.317, 0.89 + 0.66 * up.cos());
            (-z.atan2(x).to_degrees(), (x.hypot(z) - hx).atan2(hy - 0.12).to_degrees().clamp(0.0, 48.0))
        };
        let Some(first) = near.first() else { return };
        let (turn, head) = look(*first, 100.0);
        let second = near.get(1).filter(|_| bend).map(|i| look(*i, 86.0));
        let to = second.unwrap_or((turn, head));
        if self.ready.is_some() {
            self.props += &format!("    <light pos=\"{} 3.4 {}\" to=\"{} 2.3 {}\" cone=\"120\" beam=\"0\" color=\"#6f8fd8\" power=\"2.4\" reach=\"8\"/>\n", num(at[0] + 0.9), num(at[2] + 0.6), num(at[0] + 0.7), num(at[2] - 3.0));
        }
        let a = &mut self.cast[lamp];
        a.face = turn;
        a.go = Default::default();
        if (to.0 - turn).abs() > 1.0 {
            a.go[4].push(format!("{}*bend", num(to.0 - turn)));
        }
        let mut set = |name: &str, shut: f64, open: f64, then: f64| {
            let mut v = if unfold { format!("{} + {}*unfold", num(shut), num(open - shut)) } else { num(open) };
            if bend && then.abs() > 0.5 {
                v += &format!(" + {}*bend", num(then));
            }
            if let Some(j) = a.joints.iter_mut().find(|j| j.0 == name) {
                j.1 = v;
            }
        };
        set("arm", -14.0, 25.0, 0.0);
        set("elbow", 125.0, 100.0, -14.0);
        set("head", -10.0, head, to.1 - head);
    }

    fn stop(&mut self, lamp: usize, near: &[usize]) {
        let k = self.cast[lamp].k;
        let side = if self.place == Place::Street { 1.9 } else { 0.4 };
        (self.cast[lamp].at, self.cast[lamp].face) = ([-0.9, 0.0, side - 0.3], 0.0);
        self.cast[lamp].go = Default::default();
        if let Some(i) = near.first() {
            let a = &mut self.cast[*i];
            (a.at, a.face) = ([-0.9 + 0.9 * k, 0.0, side], 0.0);
        }
    }

    fn hearth(&mut self, fire: usize) {
        let (x, z) = (2.0, -1.5);
        let was = self.cast[fire].at;
        self.props = self.props.replacen(&format!("pos=\"{} 0.5 {}\"", num(was[0]), num(was[2])), &format!("pos=\"{} 0.5 {}\"", num(x), num(z + 0.2)), 1);
        (self.cast[fire].at, self.cast[fire].k) = ([x, 0.02, z], 0.95);
        self.cast[fire].go = Default::default();
        let brick = self.hue("slate").map_or("7a6d64".into(), |c| blend(&c, "a8998c", 0.6));
        let put = |size: &str, p: [f64; 3], color: &str, skin: &str| format!("<mesh shape=\"box\" size=\"{size}\" pos=\"{} {} {}\" round=\"0.02\" color=\"#{color}\" surface=\"{skin}\"/>", num(p[0]), num(p[1]), num(p[2]));
        self.props += &format!("    <group id=\"fireplace\" pos=\"{} 0 {}\">{}{}{}{}{}</group>\n", num(x), num(z), put("0.5 1.75 1.2", [-1.05, 0.875, -0.1], &brick, "brick"), put("0.5 1.75 1.2", [1.05, 0.875, -0.1], &brick, "brick"), put("1.7 1.75 0.12", [0.0, 0.875, -0.68], "2a211d", "brick"), put("2.9 0.2 1.4", [0.0, 1.84, -0.06], "6b4429", "wood"), put("2.1 4 0.9", [0.0, 3.92, -0.2], &brick, "brick"));
        self.props += &format!("    <light pos=\"{} 0.9 {}\" color=\"#ff8a3c\" power=\"{{3*light_on}}\" reach=\"7\"/>\n", num(x), num(z + 0.8));
        let mut table = None;
        for a in self.cast.iter_mut() {
            match a.kind.as_str() {
                "armchair" | "chair" => (a.at, a.face, a.go) = ([-0.9, 0.0, -0.5], 32.0, Default::default()),
                "table" => {
                    (a.at, a.face, a.k) = ([0.05, 0.0, 0.6], 0.0, 0.5);
                    table = Some([0.05, 0.6, 0.6]);
                }
                _ => {}
            }
        }
        if let (Some(p), Some(a)) = (table, self.cast.iter_mut().find(|a| a.kind == "cup")) {
            (a.at, a.k) = (p, 0.45);
        }
    }

    fn window(&mut self, shop: usize, near: &[usize]) {
        let a = &mut self.cast[shop];
        (a.face, a.go, a.fall) = (-8.0, Default::default(), None);
        let (at, k) = (a.at, a.k);
        self.props += &format!("    <group id=\"window\" pos=\"{} {} {}\" turn=\"0 -8 0\"{}>{}{}<light pos=\"-0.52 1.6 1\" to=\"0.3 0 3\" cone=\"104\" beam=\"0\" color=\"#ffb45c\" power=\"{{11*light_on}}\" reach=\"6\"/></group>\n", num(at[0]), num(at[1]), num(at[2]), if (k - 1.0).abs() > 0.01 { format!(" scale=\"{}\"", num(k)) } else { String::new() }, inside(1.7, 1.14, [-0.52, 0.95, 0.952], true), inside(0.48, 0.96, [0.95, 1.18, 1.008], false));
        if let Some(i) = near.first() {
            let a = &mut self.cast[*i];
            (a.at, a.face, a.go, a.fall) = ([at[0] + 0.9 * k, 0.0, at[2] + 2.3 * k], -14.0, Default::default(), None);
        }
    }

    pub(super) fn lift(&mut self, hero: usize, lamp: Option<usize>, outside: bool) {
        let kind = lamp.map(|i| self.cast[i].kind.clone()).unwrap_or_default();
        let on = match kind.as_str() {
            "desk-lamp" | "street-lamp" => lamp.unwrap_or(hero),
            _ => hero,
        };
        if self.place != Place::Board && !matches!(kind.as_str(), "shop" | "campfire") && (kind == "desk-lamp" || outside && lamp.is_some() || self.hour == Hour::Night && matches!(self.place, Place::Street | Place::Forest)) {
            self.edge = Some((on, lamp.is_some()));
        }
        let main = self.cast[on].colors.first().cloned();
        for a in self.cast.iter_mut().enumerate().filter(|(i, a)| *i != on && (a.kind == "bus" || a.kind == "car" && *i != hero)).map(|x| x.1) {
            let Some(c) = a.colors.first_mut() else { continue };
            if a.kind == "car" {
                *c = blend(c, "4a4862", if c == "f0c95a" { 0.85 } else { 0.5 });
            } else if Some(&*c) == main.as_ref() {
                *c = "41609a".into();
            }
        }
    }

    pub(super) fn gloom(&self, hour: Hour, outside: bool) -> Option<&'static str> {
        Some(match (hour, outside) {
            (Hour::Dusk, true) => " sunlight=\"#9a8fd0\" sky=\"#4f4c88\" ground=\"#2e2b48\" stars=\"0.6\"",
            (Hour::Night, true) => " sun=\"-1 1.2 1.5\" sunlight=\"#8a92d0\" sky=\"#454a7e\" ground=\"#23233e\" stars=\"2\"",
            (Hour::Dim, true) => " sunlight=\"#9a8fd0\" sky=\"#4f4c88\" ground=\"#2e2b48\"",
            (Hour::Dim | Hour::Night | Hour::Dusk, false) => " sun=\"-1 1.6 0.6\" sunlight=\"#7d92c8\" sky=\"#3a4a78\" ground=\"#141a2a\" spot=\"8\"",
            _ => return None,
        })
    }
}
