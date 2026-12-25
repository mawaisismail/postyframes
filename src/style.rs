use crate::{
    film::Move,
    sheet::{Reach, Sheet},
    css::{BUILT_IN_NAMES, split_top},
    vector::{Ink, Pen},
};
use std::{collections::HashMap, sync::Arc};
use taffy::prelude::*;
use vello_cpu::color::{AlphaColor, Srgb, parse_color};

pub type Color = AlphaColor<Srgb>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Px(f64),
    Pct(f64),
    Both(f64, f64),
}

impl Len {
    pub fn of(self, full: f64) -> f64 {
        match self {
            Len::Px(v) => v,
            Len::Pct(p) => p * full,
            Len::Both(p, v) => p * full + v,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    Linear(f64, Vec<(f32, Color)>),
    Stripes(f64, f64, Vec<(f32, Color)>),
    Radial(bool, (Len, Len), Option<(Len, Len)>, Vec<(f32, Color)>),
    Conic(f64, (Len, Len), f64, Vec<(f32, Color)>),
    Sheet(Arc<crate::sheet::Sheet>),
}

impl Fill {
    pub fn tones(&self) -> Vec<Color> {
        match self {
            Fill::Solid(c) => vec![*c],
            Fill::Linear(_, s) | Fill::Stripes(_, _, s) | Fill::Radial(_, _, _, s) | Fill::Conic(_, _, _, s) => s.iter().map(|x| x.1).collect(),
            Fill::Sheet(x) => x.tones(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rule {
    pub color: Option<Color>,
    pub thick: Option<Len>,
    pub off: Option<Len>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tf {
    Move(Len, Len),
    Scale(f64, f64),
    Rotate(f64),
    Tilt(f64, f64),
    Skew(f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ease {
    Linear,
    Bezier(f64, f64, f64, f64),
    Spring,
    Bounce,
    Elastic,
    Steps { count: f64, first: f64, jumps: f64 },
}

impl Ease {
    pub fn at(self, x: f64) -> f64 {
        if x < 0.0 {
            return 0.0;
        }
        let x = x.clamp(0.0, 1.0);
        match self {
            Ease::Steps { count, first, jumps } => ((x * count + 1e-9).floor() + first).min(jumps) / jumps,
            _ if x <= 0.0 => 0.0,
            Ease::Linear => x,
            Ease::Spring if x >= 1.0 => 1.0,
            Ease::Spring => 1.0 - (-7.5 * x).exp() * ((10.0 * x).cos() + 0.75 * (10.0 * x).sin()),
            Ease::Bounce | Ease::Elastic if x >= 1.0 => 1.0,
            Ease::Elastic => 1.0 + 2f64.powf(-10.0 * x) * ((x * 10.0 - 0.75) * std::f64::consts::TAU / 3.0).sin(),
            Ease::Bounce => {
                let (n, d) = (7.5625, 2.75);
                let part = |x: f64, add: f64| n * x * x + add;
                if x < 1.0 / d { part(x, 0.0) } else if x < 2.0 / d { part(x - 1.5 / d, 0.75) } else if x < 2.5 / d { part(x - 2.25 / d, 0.9375) } else { part(x - 2.625 / d, 0.984375) }
            }
            Ease::Bezier(a, b, c, d) => {
                let f = |p: f64, q: f64, t: f64| 3.0 * p * t * (1.0 - t).powi(2) + 3.0 * q * t * t * (1.0 - t) + t.powi(3);
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..40 {
                    let m = (lo + hi) / 2.0;
                    if f(a, c, m) < x { lo = m } else { hi = m }
                }
                f(b, d, (lo + hi) / 2.0)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Anim {
    pub name: String,
    pub dur: f64,
    pub delay: f64,
    pub ease: Ease,
    pub count: f64,
    pub alternate: bool,
    pub reverse: bool,
    pub before: bool,
    pub after: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cut {
    Inset([Len; 4], Len),
    Circle(Len, Len, Len),
    Ellipse(Len, Len, Len, Len),
    Shape(Arc<[(Len, Len)]>),
}

#[derive(Clone, Debug)]
pub struct Style {
    pub color: Color,
    pub hues: Vec<(usize, Move)>,
    pub tints: Vec<(usize, Move)>,
    pub fills: Vec<Fill>,
    pub clip_text: bool,
    pub radius: [Len; 4],
    pub oval: Option<[Len; 4]>,
    pub back: crate::sheet::Back,
    pub wells: Vec<([f64; 4], Color)>,
    pub rule: Rule,
    pub border: (f64, Color),
    pub dashes: u8,
    pub edges: [(f64, Color); 4],
    pub shadows: Vec<([f64; 4], Color)>,
    pub opacity: f64,
    pub blur: f64,
    pub glow: Vec<([f64; 3], Color)>,
    pub frost: f64,
    pub blend: Option<vello_cpu::peniko::Mix>,
    pub cut: Option<Cut>,
    pub mask: Vec<Fill>,
    pub ring: (f64, Color, f64),
    pub casts: Vec<([f64; 3], Color)>,
    pub rim: (f64, Option<Color>),
    pub under: bool,
    pub draw: f64,
    pub pen: Pen,
    pub clip: bool,
    pub z: i32,
    pub still: bool,
    pub family: String,
    pub size: f64,
    pub weight: f32,
    pub italic: bool,
    pub underline: bool,
    pub struck: bool,
    pub lift: f64,
    pub sits: Option<Sit>,
    pub holder: usize,
    pub line: f32,
    pub spacing: f32,
    pub align: Align,
    pub case: u8,
    pub nowrap: bool,
    pub balance: bool,
    pub breaks: Option<parley::WordBreak>,
    pub rtl: Option<bool>,
    pub tabular: bool,
    pub cover: bool,
    pub spot: (Len, Len),
    pub stretch: bool,
    pub tf: Vec<Tf>,
    pub own: [Option<Tf>; 3],
    pub hidden: bool,
    pub order: i32,
    pub room: (f32, f32),
    pub solid: bool,
    pub hide: bool,
    pub far: Option<f64>,
    pub eye: (Len, Len),
    pub anchor: Option<f64>,
    pub hinge: u8,
    pub hinged: bool,
    pub origin: (Len, Len),
    pub anims: Vec<Anim>,
    pub flip: bool,
    pub joined: bool,
    pub apart: (f64, f64),
    pub vars: Arc<HashMap<String, String>>,
}

impl Style {
    pub fn root(w: f64) -> Style {
        Style {
            color: Color::from_rgb8(17, 20, 24),
            hues: vec![],
            tints: vec![],
            fills: vec![],
            clip_text: false,
            radius: [Len::Px(0.0); 4],
            oval: None,
            back: Default::default(),
            wells: vec![],
            rule: Rule::default(),
            border: (0.0, Color::TRANSPARENT),
            dashes: 0,
            edges: [(0.0, Color::TRANSPARENT); 4],
            shadows: vec![],
            opacity: 1.0,
            blur: 0.0,
            glow: vec![],
            frost: 0.0,
            blend: None,
            cut: None,
            mask: vec![],
            ring: (0.0, Color::TRANSPARENT, 0.0),
            draw: 1.0,
            pen: Pen::default(),
            clip: false,
            z: 0,
            still: false,
            family: "Inter, system-ui, sans-serif".into(),
            size: (w * 0.04).round(),
            casts: vec![],
            rim: (0.0, None),
            under: false,
            weight: 400.0,
            italic: false,
            underline: false,
            struck: false,
            lift: 0.0,
            sits: None,
            holder: 0,
            line: 1.3,
            spacing: 0.0,
            align: Align::Start,
            case: 0,
            nowrap: false,
            balance: false,
            breaks: None,
            rtl: None,
            tabular: false,
            cover: true,
            spot: (Len::Pct(0.5), Len::Pct(0.5)),
            stretch: false,
            tf: vec![],
            own: [None; 3],
            order: 0,
            room: (0.0, 0.0),
            solid: false,
            hide: false,
            far: None,
            eye: (Len::Pct(0.5), Len::Pct(0.5)),
            hidden: false,
            anchor: None,
            hinge: 0,
            hinged: false,
            origin: (Len::Pct(0.5), Len::Pct(0.5)),
            anims: vec![],
            flip: false,
            joined: false,
            apart: (0.0, 0.0),
            vars: Arc::default(),
        }
    }
    pub fn child(&self) -> Style {
        Style {
            hues: self.hues.iter().chain(&self.tints).cloned().collect(),
            tints: vec![],
            fills: vec![],
            clip_text: false,
            radius: [Len::Px(0.0); 4],
            oval: None,
            back: Default::default(),
            wells: vec![],
            rule: Rule::default(),
            border: (0.0, Color::TRANSPARENT),
            dashes: 0,
            edges: [(0.0, Color::TRANSPARENT); 4],
            shadows: vec![],
            opacity: 1.0,
            blur: 0.0,
            glow: vec![],
            frost: 0.0,
            blend: None,
            cut: None,
            mask: vec![],
            ring: (0.0, Color::TRANSPARENT, 0.0),
            draw: 1.0,
            pen: Pen::default(),
            clip: false,
            still: false,
            z: 0,
            underline: false,
            struck: false,
            cover: true,
            spot: (Len::Pct(0.5), Len::Pct(0.5)),
            stretch: false,
            tf: vec![],
            own: [None; 3],
            order: 0,
            room: (0.0, 0.0),
            sits: None,
            solid: false,
            hide: false,
            far: None,
            eye: (Len::Pct(0.5), Len::Pct(0.5)),
            hinge: 0,
            hinged: false,
            origin: (Len::Pct(0.5), Len::Pct(0.5)),
            anims: vec![],
            flip: false,
            joined: false,
            apart: (0.0, 0.0),
            ..self.clone()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sit {
    Line,
    Sub,
    Super,
    Middle,
    Top,
    Bottom,
    TextTop,
    TextBottom,
    By(Len),
}

impl Sit {
    fn read(v: &str, u: &Units) -> Result<Sit, String> {
        Ok(match v {
            "baseline" => Sit::Line,
            "sub" => Sit::Sub,
            "super" => Sit::Super,
            "middle" => Sit::Middle,
            "top" => Sit::Top,
            "bottom" => Sit::Bottom,
            "text-top" => Sit::TextTop,
            "text-bottom" => Sit::TextBottom,
            _ => Sit::By(u.len(v).map_err(|_| format!("{v} is not supported. Use super, sub, middle, top, bottom, text-top, text-bottom, baseline or a length: 0.3em raises, -0.1em lowers"))?),
        })
    }

    pub fn rise(self) -> f64 {
        match self {
            Sit::Line => 0.0,
            Sit::Sub | Sit::Bottom | Sit::TextBottom => -1.0,
            Sit::Super | Sit::Middle | Sit::Top | Sit::TextTop => 1.0,
            Sit::By(l) => l.of(1.0),
        }
    }

    pub fn align(self, s: &Style, k: f32) -> parley::VerticalAlign {
        use parley::VerticalAlign as V;
        match self {
            Sit::Line => V::BASELINE,
            Sit::Sub => V::SUB,
            Sit::Super => V::SUPER,
            Sit::Middle => V::MIDDLE,
            Sit::Top => V::TOP,
            Sit::Bottom => V::BOTTOM,
            Sit::TextTop => V::TEXT_TOP,
            Sit::TextBottom => V::TEXT_BOTTOM,
            Sit::By(l) => V::length(l.of(s.line as f64 * s.size) as f32 * k),
        }
    }
}

pub fn base_layout() -> taffy::Style {
    taffy::Style { display: Display::Block, box_sizing: BoxSizing::BorderBox, ..Default::default() }
}

pub struct Units {
    pub em: f64,
    pub w: f64,
    pub h: f64,
}

fn number(s: &str) -> Result<f64, String> {
    s.parse().map_err(|_| format!("\"{s}\" is not a number"))
}

impl Units {
    pub fn len(&self, s: &str) -> Result<Len, String> {
        let s = s.trim();
        for (u, k) in [("rem", 16.0), ("em", self.em), ("px", 1.0), ("vw", self.w / 100.0), ("vh", self.h / 100.0), ("fu", (self.w / 100.0).min(self.h / 148.0)), ("vmin", self.w.min(self.h) / 100.0), ("vmax", self.w.max(self.h) / 100.0)] {
            if let Some(n) = s.strip_suffix(u) {
                return Ok(Len::Px(number(n)? * k));
            }
        }
        if let Some(n) = s.strip_suffix('%') {
            return Ok(Len::Pct(number(n)? / 100.0));
        }
        if s.starts_with("calc(") || s.starts_with("clamp(") || s.starts_with("min(") || s.starts_with("max(") {
            return match crate::calc::read(s, self)? {
                crate::calc::Sum::Flat(0.0, v) => Ok(Len::Px(v)),
                crate::calc::Sum::Flat(p, 0.0) => Ok(Len::Pct(p)),
                crate::calc::Sum::Flat(p, v) => Ok(Len::Both(p, v)),
                _ => Err(format!("\"{s}\" compares % with px, and that works only in width, height, margin, padding, gap and the places left, top, right, bottom. Write one size here")),
            };
        }
        match number(s) {
            Ok(0.0) => Ok(Len::Px(0.0)),
            _ => Err(format!("\"{s}\" is not a size. Use px, %, em, rem, vw or vh")),
        }
    }
    fn px(&self, s: &str) -> Result<f64, String> {
        match self.len(s)? {
            Len::Px(v) => Ok(v),
            _ => Err(format!("\"{s}\" can't be a percentage here")),
        }
    }
    fn normal(&self, value: &str) -> String {
        let (mut out, mut tok) = (String::new(), String::new());
        for c in value.chars().chain([' ']) {
            if c.is_alphanumeric() || ".-%_".contains(c) {
                tok.push(c);
            } else {
                match self.len(&tok) {
                    Ok(Len::Px(_)) if tok == "0" => out += "0px",
                    Ok(Len::Px(v)) if tok.ends_with(char::is_alphabetic) => out += &format!("{v}px"),
                    _ => out += &tok,
                }
                tok.clear();
                out.push(c);
            }
        }
        out.trim().to_string()
    }
}

pub fn timed(v: &str) -> Option<f64> {
    (v.trim().ends_with('s') || crate::pulse::said(v).is_some()).then(|| seconds(v).ok()).flatten()
}

pub fn seconds(s: &str) -> Result<f64, String> {
    if let Some(t) = crate::pulse::seconds(s) {
        return t;
    }
    if let Some(n) = s.strip_suffix("ms") {
        return Ok(number(n)? / 1000.0);
    }
    s.strip_suffix('s').ok_or(format!("\"{s}\" is not a time. Use s or ms")).and_then(number)
}

fn single(s: &str) -> Option<Color> {
    parse_color(s.trim()).ok().map(|c| c.to_alpha_color::<Srgb>()).or_else(|| mixed(s.trim())?.ok())
}

fn mixed(s: &str) -> Option<Result<Color, String>> {
    use vello_cpu::color::{ColorSpaceTag as Tag, DynamicColor, HueDirection};
    let p = split_top(args(s, "color-mix")?, ',');
    let way = || format!("\"{s}\" is not understood. Write the space, then two colours with their shares: color-mix(in srgb, #ff6a3d 30%, white)");
    let part = |x: &str| -> Option<(Color, Option<f32>)> {
        let b = split_top(x, ' ');
        let share = |b: &String| b.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()).filter(|n| (0.0..=100.0).contains(n)).map(|n| n / 100.0);
        match &b[..] {
            [c] => Some((single(c)?, None)),
            [c, k] if share(k).is_some() => Some((single(c)?, share(k))),
            [k, c] => Some((single(c)?, Some(share(k)?))),
            _ => None,
        }
    };
    Some((|| {
        let [space, a, b] = &p[..] else { return None };
        let tag = match space.strip_prefix("in ")?.trim() {
            "srgb" => Tag::Srgb,
            "srgb-linear" => Tag::LinearSrgb,
            "oklab" => Tag::Oklab,
            "oklch" => Tag::Oklch,
            "lab" => Tag::Lab,
            "lch" => Tag::Lch,
            "hsl" => Tag::Hsl,
            "hwb" => Tag::Hwb,
            "xyz" | "xyz-d65" => Tag::XyzD65,
            "xyz-d50" => Tag::XyzD50,
            _ => return None,
        };
        let ((a, j), (b, k)) = (part(a)?, part(b)?);
        let (j, k) = match (j, k) {
            (None, None) => (0.5, 0.5),
            (Some(j), None) => (j, 1.0 - j),
            (None, Some(k)) => (1.0 - k, k),
            (Some(j), Some(k)) => (j, k),
        };
        let sum = j + k;
        if sum <= 0.0 {
            return None;
        }
        let made = DynamicColor::from_alpha_color(a).interpolate(DynamicColor::from_alpha_color(b), tag, HueDirection::Shorter).eval(k / sum).to_alpha_color::<Srgb>();
        Some(made.multiply_alpha(sum.min(1.0)))
    })().ok_or_else(way))
}

fn pair(bits: &[String]) -> Option<(Color, Color, f32)> {
    let [a, b, k] = bits else { return None };
    let k: f32 = k.parse().ok().filter(|k: &f32| k.is_finite())?;
    Some((single(a)?, single(b)?, k.clamp(0.0, 1.0)))
}

pub fn between(s: &str) -> Option<(Color, Color, f32)> {
    pair(&split_top(s.trim(), ' '))
}

fn blend((a, b, k): (Color, Color, f32)) -> Color {
    AlphaColor::new(std::array::from_fn(|i| a.components[i] + (b.components[i] - a.components[i]) * k))
}

pub fn lead(bits: &[String]) -> Result<(Color, usize), String> {
    match bits.get(..3).and_then(pair) {
        Some(m) => Ok((blend(m), 3)),
        None => Ok((color(&bits[0])?, 1)),
    }
}

pub fn color(s: &str) -> Result<Color, String> {
    single(s).or_else(|| between(s).map(blend)).ok_or_else(|| mixed(s.trim()).and_then(Result::err).unwrap_or_else(|| format!("\"{s}\" is not a colour")))
}

pub fn args<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.strip_prefix(name)?.trim_start().strip_prefix('(')?.strip_suffix(')')
}

fn degrees(s: &str) -> Result<f64, String> {
    if let Some(n) = s.strip_suffix("deg") {
        return number(n);
    }
    if let Some(n) = s.strip_suffix("turn") {
        return Ok(number(n)? * 360.0);
    }
    if s == "0" { Ok(0.0) } else { Err(format!("\"{s}\" is not an angle. Use deg")) }
}

fn stops(parts: &[String]) -> Result<Vec<(f32, Color)>, String> {
    let mut out: Vec<(Option<f32>, Color)> = vec![];
    for p in parts {
        let bits = split_top(p, ' ');
        if bits.len() == 1 && bits[0].strip_suffix('%').is_some_and(|n| number(n).is_ok()) {
            return Err(crate::sheet::hint(&bits[0]));
        }
        let (c, own) = lead(&bits)?;
        if bits.len() == own {
            out.push((None, c));
        }
        for b in &bits[own..] {
            let n = if b == "0" { b } else { b.strip_suffix('%').ok_or(format!("gradient stop \"{b}\" must be a percentage"))? };
            out.push((Some(number(n)? as f32 / 100.0), c));
        }
    }
    if out.len() < 2 {
        return Err("a gradient needs at least two colours".into());
    }
    let last = out.len() - 1;
    out[0].0.get_or_insert(0.0);
    out[last].0.get_or_insert(1.0);
    let mut top = f32::MIN;
    for v in out.iter_mut().filter_map(|x| x.0.as_mut()) {
        top = top.max(*v);
        *v = top;
    }
    let mut i = 0;
    while i < last {
        let j = (i + 1..=last).find(|&j| out[j].0.is_some()).unwrap_or(last);
        let (a, b) = (out[i].0.unwrap_or(0.0), out[j].0.unwrap_or(1.0));
        for k in i + 1..j {
            out[k].0 = Some(a + (b - a) * (k - i) as f32 / (j - i) as f32);
        }
        i = j;
    }
    Ok(shown(out.into_iter().map(|(p, c)| (p.unwrap_or(0.0), c)).collect()))
}

fn shown(all: Vec<(f32, Color)>) -> Vec<(f32, Color)> {
    if all.iter().all(|x| (0.0..=1.0).contains(&x.0)) {
        return all;
    }
    let at = |p: f32| {
        let k = all.iter().rposition(|x| x.0 <= p);
        match (k, k.map_or(all.first(), |k| all.get(k + 1))) {
            (Some(k), Some(b)) => all[k].1.premultiply().lerp_rect(b.1.premultiply(), (p - all[k].0) / (b.0 - all[k].0)).un_premultiply(),
            (Some(k), None) => all[k].1,
            (None, _) => all[0].1,
        }
    };
    let mut out = vec![];
    if all[0].0 < 0.0 || all[0].0 > 1.0 {
        out.push((0.0, at(0.0)));
    }
    out.extend(all.iter().filter(|x| (0.0..=1.0).contains(&x.0)).copied());
    if all[all.len() - 1].0 > 1.0 || out.len() < 2 {
        out.push((1.0, at(1.0)));
    }
    out
}

pub fn seat(own: vello_cpu::kurbo::Rect, (w, h): (f64, f64), s: &Style) -> vello_cpu::kurbo::Affine {
    use vello_cpu::kurbo::Affine;
    let (x, y) = (own.width() / w.max(0.01), own.height() / h.max(0.01));
    if s.stretch {
        return Affine::translate((own.x0, own.y0)) * Affine::scale_non_uniform(x, y);
    }
    let k = if s.cover { x.max(y) } else { x.min(y) };
    Affine::translate((own.x0 + s.spot.0.of(own.width() - w * k), own.y0 + s.spot.1.of(own.height() - h * k))) * Affine::scale(k)
}

fn place(s: &str, u: &Units) -> Result<Len, String> {
    Ok(match s {
        "left" | "top" => Len::Pct(0.0),
        "center" => Len::Pct(0.5),
        "right" | "bottom" => Len::Pct(1.0),
        s => u.len(s)?,
    })
}

fn position(words: &[String], u: &Units) -> Result<(Len, Len), String> {
    let flip = matches!(words.first().map(String::as_str), Some("top" | "bottom"));
    let a = words.first().map_or(Ok(Len::Pct(0.5)), |s| place(s, u))?;
    let b = words.get(1).map_or(Ok(Len::Pct(0.5)), |s| place(s, u))?;
    Ok(if flip { (b, a) } else { (a, b) })
}

pub fn fill(s: &str, u: &Units) -> Result<Fill, String> {
    if let Some(a) = args(s, "repeating-linear-gradient") {
        let mut p = split_top(a, ',');
        let first = p.first().cloned().unwrap_or_default();
        let angle = if first.starts_with("to ") { fill(&format!("linear-gradient({first}, #000, #fff)"), u).ok().and_then(|f| if let Fill::Linear(a, _) = f { Some(a) } else { None }) } else { degrees(&first).ok() };
        if angle.is_some() {
            p.remove(0);
        }
        let mut out: Vec<(f64, Color)> = vec![];
        for part in &p {
            let bits = split_top(part, ' ');
            let (c, own) = lead(&bits)?;
            if bits.len() == own {
                return Err(format!("in a repeating gradient every colour needs its place in px: {} 0px 20px", bits[0]));
            }
            for b in &bits[own..] {
                let v = u.px(b).map_err(|_| format!("repeating gradient stop \"{b}\" must be in px"))?;
                out.push((out.last().map_or(v, |x| x.0.max(v)), c));
            }
        }
        let period = out.last().map_or(0.0, |x| x.0);
        if out.len() < 2 || period < 1.0 {
            return Err("a repeating gradient needs at least two places, the last one 1px or more: repeating-linear-gradient(45deg, #000 0px 20px, #fff 20px 40px)".into());
        }
        return Ok(Fill::Stripes(angle.unwrap_or(180.0), period, out.iter().map(|x| ((x.0 / period).clamp(0.0, 1.0) as f32, x.1)).collect()));
    }
    if let Some((a, again)) = args(s, "conic-gradient").map(|a| (a, false)).or(args(s, "repeating-conic-gradient").map(|a| (a, true))) {
        let mut p = split_top(a, ',');
        let first = p.first().cloned().unwrap_or_default();
        let (mut from, mut at) = (0.0, (Len::Pct(0.5), Len::Pct(0.5)));
        if first.starts_with("from ") || first.starts_with("at ") {
            let (turn, pos) = if let Some(pos) = first.strip_prefix("at ") { ("", pos) } else { first.split_once(" at ").unwrap_or((&first, "center")) };
            if let Some(d) = turn.strip_prefix("from ") {
                from = degrees(d.trim())?;
            }
            at = position(&split_top(pos, ' '), u)?;
            p.remove(0);
        }
        let share = |b: &String| degrees(b).map_or(b.clone(), |d| format!("{}%", d / 3.6));
        let p: Vec<String> = p.iter().map(|x| split_top(x, ' ').iter().enumerate().map(|(i, b)| if i == 0 { b.clone() } else { share(b) }).collect::<Vec<_>>().join(" ")).collect();
        let list = stops(&p)?;
        let round = if again { list.last().map_or(1.0, |x| x.0 as f64) } else { 1.0 };
        if round <= 0.0 {
            return Err("a repeating conic gradient needs a last place above 0: repeating-conic-gradient(#000 0deg 15deg, #fff 15deg 30deg)".into());
        }
        return Ok(Fill::Conic(from, at, round, list.into_iter().map(|(x, c)| ((x as f64 / round) as f32, c)).collect()));
    }
    if s.starts_with("repeating-") {
        return Err("repeating radial gradients are not supported. Use repeating-linear-gradient or repeating-conic-gradient, or draw the pattern with an <svg>".into());
    }
    if let Some(a) = args(s, "linear-gradient") {
        let mut p = split_top(a, ',');
        let first = p.first().cloned().unwrap_or_default();
        let angle = if let Some(d) = first.strip_prefix("to ") {
            let mut d: Vec<_> = d.split_whitespace().collect();
            d.sort();
            Some(match d.as_slice() {
                ["top"] => 0.0,
                ["right"] => 90.0,
                ["bottom"] => 180.0,
                ["left"] => 270.0,
                ["right", "top"] => 45.0,
                ["bottom", "right"] => 135.0,
                ["bottom", "left"] => 225.0,
                ["left", "top"] => 315.0,
                _ => return Err(format!("\"{first}\" is not a gradient direction")),
            })
        } else {
            degrees(&first).ok()
        };
        if angle.is_some() {
            p.remove(0);
        }
        let angle = angle.unwrap_or(180.0);
        if crate::sheet::exact(&p) {
            return Ok(Fill::Sheet(Arc::new(Sheet { spots: crate::sheet::spots(&p, u)?, ..Sheet::new(Fill::Linear(angle, vec![])) })));
        }
        return Ok(Fill::Linear(angle, stops(&p)?));
    }
    if let Some(a) = args(s, "radial-gradient") {
        let mut p = split_top(a, ',');
        let first = p.first().cloned().unwrap_or_default();
        let (mut circle, mut at) = (false, (Len::Pct(0.5), Len::Pct(0.5)));
        let (mut size, mut reach) = (None, Reach::Set);
        if first.starts_with(|c: char| c.is_ascii_digit() || c == '.') || ["circle", "ellipse", "at ", "closest-", "farthest-"].iter().any(|w| first.starts_with(w)) {
            let (shape, pos) = first.split_once("at ").unwrap_or((&first, "center"));
            let (kind, sizes): (Vec<&str>, Vec<&str>) = shape.split_whitespace().partition(|w| matches!(*w, "circle" | "ellipse"));
            circle = kind == ["circle"] || kind.is_empty() && sizes.len() == 1 && !sizes[0].contains("-");
            size = match sizes[..] {
                [] | ["farthest-corner"] => None,
                ["closest-side"] | ["farthest-side"] | ["closest-corner"] => {
                    reach = match sizes[0] {
                        "closest-side" => Reach::Side(false),
                        "farthest-side" => Reach::Side(true),
                        _ => Reach::Corner,
                    };
                    None
                }
                [r] if circle && !r.ends_with('%') && !r.contains("-") => Some((u.len(r)?, u.len(r)?)),
                [a, b] if !circle => Some((u.len(a)?, u.len(b)?)),
                _ => return Err(format!("\"{}\" is not a size here. Use circle 300px, or two sizes for an ellipse: 75% 60% at 50% 40%", shape.trim())),
            };
            at = position(&split_top(pos, ' '), u)?;
            p.remove(0);
        }
        let far = crate::sheet::exact(&p);
        if far || reach != Reach::Set {
            let spots = crate::sheet::spots(&p, u)?;
            if spots.iter().any(|x| matches!(x.0, Some(Len::Px(v) | Len::Pct(v)) if v < 0.0)) {
                return Err("a radial gradient starts at its middle, so no place can be below 0".into());
            }
            return Ok(Fill::Sheet(Arc::new(Sheet { spots, reach, ..Sheet::new(Fill::Radial(circle, at, size, vec![])) })));
        }
        return Ok(Fill::Radial(circle, at, size, stops(&p)?));
    }
    if s.contains("url(") {
        return Err("a picture is not supported here. Write background: url(a.png) center / cover on the element itself, or use an <img>".into());
    }
    Ok(Fill::Solid(color(s)?))
}

fn calls(v: &str) -> Vec<&str> {
    let (mut deep, mut from, mut out) = (0, 0, vec![]);
    for (i, c) in v.char_indices() {
        deep += (c == '(') as i32 - (c == ')') as i32;
        if c == ')' && deep <= 0 {
            out.push(&v[from..=i]);
            (from, deep) = (i + 1, 0);
        }
    }
    out.push(&v[from..]);
    out
}

fn slant(v: &str) -> Result<f64, String> {
    let d = degrees(v)?;
    if (d.rem_euclid(180.0) - 90.0).abs() < 1.0 { Err(format!("a skew of {v} draws nothing. Slant by less than 89deg")) } else { Ok(d) }
}

pub fn own(name: &str, v: &str, u: &Units) -> Result<(usize, Option<Tf>), String> {
    let p = split_top(v, ' ');
    let ratio = |s: &String| s.strip_suffix('%').map_or_else(|| number(s), |p| Ok(number(p)? / 100.0));
    let flat = |i: usize, x: Tf| if p.len() > i { Err(format!("{name}: {v} is not supported. Only flat values work here, like {}", match name { "rotate" => "rotate: 45deg", "scale" => "scale: 1.2", _ => "translate: 20px 10%" })) } else { Ok(Some(x)) };
    let none = v == "none" || p.is_empty();
    Ok(match name {
        "translate" => (0, if none { None } else { flat(2, Tf::Move(u.len(&p[0])?, p.get(1).map_or(Ok(Len::Px(0.0)), |s| u.len(s))?))? }),
        "rotate" => (1, if none { None } else { flat(1, Tf::Rotate(degrees(&p[0]).or_else(|m| flat(1, Tf::Rotate(0.0)).and(Err(m)))?))? }),
        _ => (2, if none { None } else { flat(2, Tf::Scale(ratio(&p[0])?, p.get(1).map_or_else(|| ratio(&p[0]), ratio)?))? }),
    })
}

pub fn transform(v: &str, u: &Units) -> Result<Vec<Tf>, String> {
    if v == "none" {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for f in calls(v).into_iter().map(str::trim).filter(|f| !f.is_empty()) {
        let (name, inner) = f.strip_suffix(')').and_then(|x| x.split_once('(')).ok_or(format!("\"{f}\" is not a transform"))?;
        let a = split_top(inner, ',');
        let first = a.first().ok_or(format!("{name}() is empty"))?;
        let zero = Len::Px(0.0);
        let ratio = |s: &String| s.strip_suffix('%').map_or_else(|| number(s), |p| Ok(number(p)? / 100.0));
        out.push(match name.trim() {
            "translate" => Tf::Move(u.len(first)?, a.get(1).map_or(Ok(zero), |s| u.len(s))?),
            "translateX" => Tf::Move(u.len(first)?, zero),
            "translateY" => Tf::Move(zero, u.len(first)?),
            "scale" => Tf::Scale(ratio(first)?, a.get(1).map_or_else(|| ratio(first), ratio)?),
            "scaleX" => Tf::Scale(ratio(first)?, 1.0),
            "scaleY" => Tf::Scale(1.0, ratio(first)?),
            "rotate" | "rotateZ" => Tf::Rotate(degrees(first)?),
            "rotateX" | "rotateY" => {
                let d = degrees(first)?;
                if name.trim() == "rotateX" { Tf::Tilt(d, 0.0) } else { Tf::Tilt(0.0, d) }
            }
            "skewX" => Tf::Skew(slant(first)?, 0.0),
            "skewY" => Tf::Skew(0.0, slant(first)?),
            "skew" => Tf::Skew(slant(first)?, a.get(1).map_or(Ok(0.0), |s| slant(s))?),
            "perspective" => continue,
            n @ ("translateZ" | "translate3d" | "rotate3d" | "scale3d" | "scaleZ" | "matrix3d") => return Err(format!("{n}() is not supported: boxes have no depth here. A card turns over with rotateY and transform-style: preserve-3d. For things with real depth use <world>")),
            n => return Err(format!("{n}() is not supported. Use translate, scale, rotate, skewX, skewY, rotateX or rotateY")),
        });
    }
    Ok(out)
}

thread_local! {
    pub static FEEL: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub const FEELS: [&str; 5] = ["calm", "premium", "snappy", "playful", "urgent"];

fn plain() -> Ease {
    match FEEL.get() {
        1 => Ease::Bezier(0.16, 1.0, 0.3, 1.0),
        2 => Ease::Bezier(0.2, 0.8, 0.2, 1.0),
        3 | 5 => Ease::Bezier(0.6, 0.0, 0.1, 1.0),
        4 => Ease::Bezier(0.34, 1.3, 0.64, 1.0),
        _ => Ease::Bezier(0.25, 0.1, 0.25, 1.0),
    }
}

fn stairs(s: &str) -> Option<Ease> {
    let words = split_top(args(s, "steps")?, ',');
    let (count, side) = match &words[..] {
        [n] => (n, "end"),
        [n, side] => (n, side.as_str()),
        _ => return None,
    };
    let count = f64::from(count.parse::<u32>().ok()?);
    let (first, jumps) = match side {
        "end" | "jump-end" => (0.0, count),
        "start" | "jump-start" => (1.0, count),
        "jump-none" => (0.0, count - 1.0),
        "jump-both" => (1.0, count + 1.0),
        _ => return None,
    };
    (count >= 1.0 && jumps >= 1.0).then_some(Ease::Steps { count, first, jumps })
}

pub fn ease(s: &str) -> Option<Ease> {
    let s = match (FEEL.get(), s) {
        (1 | 2, "spring" | "bounce" | "elastic" | "overshoot") => "soft",
        _ => s,
    };
    Some(match s {
        "linear" => Ease::Linear,
        "ease" => Ease::Bezier(0.25, 0.1, 0.25, 1.0),
        "ease-in" => Ease::Bezier(0.42, 0.0, 1.0, 1.0),
        "ease-out" => Ease::Bezier(0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => Ease::Bezier(0.42, 0.0, 0.58, 1.0),
        "soft" => Ease::Bezier(0.16, 1.0, 0.3, 1.0),
        "snap" => Ease::Bezier(0.6, 0.0, 0.1, 1.0),
        "spring" => Ease::Spring,
        "bounce" => Ease::Bounce,
        "elastic" => Ease::Elastic,
        "overshoot" => Ease::Bezier(0.34, 1.56, 0.64, 1.0),
        "anticipate" => Ease::Bezier(0.36, 0.0, 0.66, -0.56),
        "step-start" => stairs("steps(1, start)")?,
        "step-end" => stairs("steps(1, end)")?,
        s if s.starts_with("steps(") => stairs(s)?,
        s => {
            let v: Vec<f64> = split_top(args(s, "cubic-bezier")?, ',').iter().filter_map(|x| x.parse().ok()).collect();
            match v[..] {
                [a, b, c, d] if (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&c) => Ease::Bezier(a, b, c, d),
                _ => return None,
            }
        }
    })
}

fn animation(v: &str) -> Result<Vec<Anim>, String> {
    if v == "none" {
        return Ok(vec![]);
    }
    split_top(v, ',')
        .iter()
        .map(|one| {
            let mut a = Anim { name: String::new(), dur: 0.0, delay: 0.0, ease: plain(), count: 1.0, alternate: false, reverse: false, before: false, after: false };
            let (mut times, mut eased) = (0, false);
            for w in split_top(one, ' ') {
                match w.as_str() {
                    "both" => (a.before, a.after) = (true, true),
                    "forwards" => a.after = true,
                    "backwards" => a.before = true,
                    "alternate" => a.alternate = true,
                    "alternate-reverse" => (a.alternate, a.reverse) = (true, true),
                    "reverse" => a.reverse = true,
                    "infinite" => a.count = f64::INFINITY,
                    "normal" | "running" => {}
                    w if ease(w).is_some() => (a.ease, eased) = (ease(w).unwrap_or(a.ease), true),
                    w if seconds(w).is_ok() => {
                        if times == 0 { a.dur = seconds(w)? } else { a.delay = seconds(w)? }
                        times += 1;
                    }
                    w if w.starts_with("steps(") => return Err(format!("\"{w}\" is not understood in animation. steps() takes a whole number from 1, then start or end: steps(4) or steps(4, start)")),
                    w if w.parse::<f64>().is_ok() => a.count = number(w)?,
                    w if a.name.is_empty() && !w.contains('(') => a.name = w.to_string(),
                    w => return Err(format!("\"{w}\" is not understood in animation")),
                }
            }
            if a.name.is_empty() && eased && a.dur > 0.0 {
                return Err(format!("\"{one}\" has an easing but no movement. Name the movement first: \"drop {one}\" (or rise, pop, zoom …)"));
            }
            if a.name.is_empty() || a.dur <= 0.0 {
                return Err(format!("\"{one}\" needs a name and a duration, like \"rise 0.7s soft\""));
            }
            if BUILT_IN_NAMES.contains(&a.name.as_str()) {
                a.after = true;
                a.before = a.name != "leave";
                if !eased {
                    a.ease = match a.name.as_str() {
                        "spin" | "shake" | "wobble" | "drift" | "type" => Ease::Linear,
                        "swing" => Ease::Bezier(0.42, 0.0, 0.58, 1.0),
                        _ => Ease::Bezier(0.16, 1.0, 0.3, 1.0),
                    };
                }
            }
            Ok(a)
        })
        .collect()
}

fn sides<T: Clone>(v: &str, f: impl Fn(&str) -> Result<T, String>) -> Result<[T; 4], String> {
    let p = split_top(v, ' ').iter().map(|s| f(s)).collect::<Result<Vec<_>, _>>()?;
    let g = |i: usize| p[i].clone();
    Ok(match p.len() {
        1 => [g(0), g(0), g(0), g(0)],
        2 => [g(0), g(1), g(0), g(1)],
        3 => [g(0), g(1), g(2), g(1)],
        4 => [g(0), g(1), g(2), g(3)],
        _ => return Err(format!("\"{v}\" needs one to four sizes")),
    })
}

fn sized<T: std::str::FromStr + crate::calc::Held>(v: &str, u: &Units) -> Result<T, String> {
    if crate::calc::has(v) { Ok(crate::calc::keep(crate::calc::read(v, u)?)) } else { layout(v, u) }
}

fn both<T: std::str::FromStr>(v: &str, u: &Units) -> Result<(T, T), String> {
    let p = split_top(v, ' ');
    Ok((layout(p.first().map_or("", |x| x), u)?, layout(p.get(1).or(p.first()).map_or("", |x| x), u)?))
}

fn layout<T: std::str::FromStr>(v: &str, u: &Units) -> Result<T, String> {
    u.normal(v).parse().map_err(|_| match v.trim().parse::<f64>() {
        Ok(n) if n.is_finite() => format!("\"{v}\" has no unit. Write {}px", v.trim()),
        _ => u.len(v).err().filter(|_| crate::calc::has(v)).unwrap_or(format!("\"{v}\" is not a supported value")),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    v: f64,
    share: bool,
}

impl Side {
    pub fn read(v: &str, u: &Units) -> Result<Side, String> {
        if crate::calc::has(v) || v.trim() == "auto" {
            return Err(format!("\"{v}\" can't be reached step by step. Write a plain size, like 300px or 60%"));
        }
        layout::<Dimension>(v, u).map(|d| Side::of(d).unwrap_or(Side { v: 0.0, share: false }))
    }

    pub fn of(d: Dimension) -> Option<Side> {
        let raw = d.into_raw();
        (!d.is_auto() && raw.tag() != taffy::CompactLength::CALC_TAG).then(|| Side { v: raw.value() as f64, share: crate::calc::share(raw) })
    }

    pub fn amid(self, to: Side, k: f64) -> Option<Side> {
        let share = if self.v == 0.0 { to.share } else { self.share };
        (self.v == 0.0 || to.v == 0.0 || self.share == to.share).then(|| Side { v: (self.v + (to.v - self.v) * k).max(0.0), share })
    }

    pub fn made(self) -> Dimension {
        if self.share { Dimension::percent(self.v as f32) } else { Dimension::length(self.v as f32) }
    }
}

impl std::fmt::Display for Side {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.share { write!(f, "{:.0}%", self.v * 100.0) } else { write!(f, "{:.0}px", self.v) }
    }
}

pub const ANIMATED: &str = "opacity, transform, width, height, color, background-color, filter: blur(), clip-path and draw";

pub fn filter(v: &str, u: &Units) -> Result<(f64, Vec<([f64; 3], Color)>), String> {
    let (mut blur, mut glow) = (0.0, vec![]);
    for f in split_top(v, ' ').iter().filter(|f| *f != "none") {
        if let Some(a) = args(f, "blur") {
            blur = u.px(a)?;
        } else if let Some(a) = args(f, "drop-shadow") {
            let (mut n, mut c) = (vec![], Color::from_rgba8(0, 0, 0, 120));
            for p in split_top(a, ' ') {
                match u.px(&p) {
                    Ok(x) => n.push(x),
                    Err(_) => c = color(&p)?,
                }
            }
            n.resize(3, 0.0);
            glow.push(([n[0], n[1], n[2]], c));
        } else {
            return Err(format!("\"{f}\" is not supported. Use blur() or drop-shadow()"));
        }
    }
    Ok((blur, glow))
}

pub fn cut(v: &str, u: &Units) -> Result<Option<Cut>, String> {
    if v == "none" {
        return Ok(None);
    }
    if let Some(a) = args(v, "inset") {
        let (a, r) = a.split_once("round").unwrap_or((a, "0px"));
        return Ok(Some(Cut::Inset(sides(a.trim(), |x| u.len(x))?, u.len(r)?)));
    }
    if let Some(a) = args(v, "circle") {
        let (r, at) = a.split_once("at ").unwrap_or((a, "center"));
        let at = position(&split_top(at, ' '), u)?;
        return Ok(Some(Cut::Circle(u.len(r)?, at.0, at.1)));
    }
    if let Some(a) = args(v, "ellipse") {
        let (sizes, at) = a.split_once("at ").unwrap_or((a, "center"));
        let sizes = split_top(sizes, ' ');
        if sizes.len() != 2 || sizes.iter().any(|s| s.starts_with('-') || s.ends_with("-side")) {
            return Err(format!("\"{v}\" needs two sizes, half the width and half the height of the oval: ellipse(50% 40% at 50% 50%)"));
        }
        let at = position(&split_top(at, ' '), u)?;
        return Ok(Some(Cut::Ellipse(u.len(&sizes[0])?, u.len(&sizes[1])?, at.0, at.1)));
    }
    if let Some(a) = args(v, "polygon") {
        let mut p = split_top(a, ',');
        if p.first().is_some_and(|f| f == "nonzero") {
            p.remove(0);
        }
        let corner = |c: &String| {
            let xy = split_top(c, ' ');
            if xy.len() == 2 { Ok((u.len(&xy[0])?, u.len(&xy[1])?)) } else { Err(format!("polygon(): \"{c}\" is not a corner. Write x and y: polygon(50% 0%, 100% 100%, 0% 100%)")) }
        };
        let all: Vec<(Len, Len)> = p.iter().map(corner).collect::<Result<_, _>>()?;
        if all.len() < 3 {
            return Err("polygon() needs at least three corners: polygon(50% 0%, 100% 100%, 0% 100%)".into());
        }
        return Ok(Some(Cut::Shape(all.into())));
    }
    Err(format!("\"{v}\" is not supported. Use inset(), circle(), ellipse() or polygon()"))
}

pub fn apply(s: &mut Style, l: &mut taffy::Style, name: &str, v: &str, u: &Units) -> Result<(), String> {
    let now;
    let v = if v.to_ascii_lowercase().contains("currentcolor") {
        let [r, g, b, a] = s.color.to_rgba8().to_u8_array();
        let hex = format!("rgba({r}, {g}, {b}, {:.3})", a as f64 / 255.0);
        now = v.replace("currentColor", &hex).replace("currentcolor", &hex);
        now.as_str()
    } else {
        v
    };
    let solved;
    let v = if crate::calc::has(v) {
        solved = crate::calc::solve(v, u)?;
        solved.as_str()
    } else {
        v
    };
    match name {
        "display" => match v {
            "inline" | "inline-block" => {}
            "inline-flex" => l.display = Display::Flex,
            _ => l.display = layout(v, u)?,
        },
        "position" => match v {
            "static" | "relative" => (l.position, s.still) = (Position::Relative, v == "static"),
            "absolute" => (l.position, s.still) = (Position::Absolute, false),
            "fixed" => return Err("position: fixed is not supported: a film does not scroll. Use position: absolute".into()),
            _ => return Err(format!("position: {v} is not supported. Use relative or absolute")),
        },
        "box-sizing" => l.box_sizing = layout(v, u)?,
        "width" => l.size.width = sized(v, u)?,
        "height" => l.size.height = sized(v, u)?,
        "min-width" => l.min_size.width = sized(v, u)?,
        "min-height" => l.min_size.height = sized(v, u)?,
        "max-width" => l.max_size.width = if v == "none" { taffy::prelude::auto() } else { sized(v, u)? },
        "max-height" => l.max_size.height = if v == "none" { taffy::prelude::auto() } else { sized(v, u)? },
        "aspect-ratio" => {
            let p: Vec<f64> = v.split('/').map(|x| number(x.trim())).collect::<Result<_, _>>()?;
            l.aspect_ratio = Some((p[0] / p.get(1).copied().unwrap_or(1.0)) as f32);
        }
        "top" => l.inset.top = sized(v, u)?,
        "right" => l.inset.right = sized(v, u)?,
        "bottom" => l.inset.bottom = sized(v, u)?,
        "left" => l.inset.left = sized(v, u)?,
        "inset" => [l.inset.top, l.inset.right, l.inset.bottom, l.inset.left] = sides(v, |x| sized(x, u))?,
        "margin" => [l.margin.top, l.margin.right, l.margin.bottom, l.margin.left] = sides(v, |x| sized(x, u))?,
        "margin-top" => l.margin.top = sized(v, u)?,
        "margin-right" => l.margin.right = sized(v, u)?,
        "margin-bottom" => l.margin.bottom = sized(v, u)?,
        "margin-left" => l.margin.left = sized(v, u)?,
        "padding" => [l.padding.top, l.padding.right, l.padding.bottom, l.padding.left] = sides(v, |x| sized(x, u))?,
        "padding-top" => l.padding.top = sized(v, u)?,
        "padding-right" => l.padding.right = sized(v, u)?,
        "padding-bottom" => l.padding.bottom = sized(v, u)?,
        "padding-left" => l.padding.left = sized(v, u)?,
        "gap" => {
            let p = split_top(v, ' ');
            l.gap.height = sized(&p[0], u)?;
            l.gap.width = sized(p.get(1).unwrap_or(&p[0]), u)?;
        }
        "row-gap" => l.gap.height = sized(v, u)?,
        "column-gap" => l.gap.width = sized(v, u)?,
        "flex-direction" => l.flex_direction = layout(v, u)?,
        "flex-wrap" => l.flex_wrap = layout(v, u)?,
        "flex-grow" => l.flex_grow = number(v)? as f32,
        "flex-shrink" => l.flex_shrink = number(v)? as f32,
        "flex-basis" => l.flex_basis = sized(v, u)?,
        "flex" => {
            let p = split_top(v, ' ');
            if v == "none" {
                (l.flex_grow, l.flex_shrink) = (0.0, 0.0);
            } else {
                l.flex_grow = number(&p[0])? as f32;
                l.flex_shrink = p.get(1).map_or(Ok(1.0), |x| number(x))? as f32;
                l.flex_basis = p.get(2).map_or(Ok(taffy::prelude::length(0.0)), |x| sized(x, u))?;
            }
        }
        "align-items" => l.align_items = layout(v, u)?,
        "align-self" => l.align_self = if v == "auto" { None } else { Some(layout(v, u)?) },
        "align-content" => l.align_content = layout(v, u)?,
        "justify-content" => l.justify_content = layout(v, u)?,
        "justify-items" => l.justify_items = layout(v, u)?,
        "justify-self" => l.justify_self = if v == "auto" { None } else { Some(layout(v, u)?) },
        "place-items" => {
            (l.align_items, l.justify_items) = both(v, u)?;
        }
        "place-content" => {
            (l.align_content, l.justify_content) = both(v, u)?;
        }
        "place-self" => {
            let p = split_top(v, ' ');
            let one = |i: usize| p.get(i).or(p.first()).filter(|x| *x != "auto").map(|x| layout(x, u)).transpose();
            (l.align_self, l.justify_self) = (one(0)?, one(1)?);
        }
        "order" => s.order = v.parse().map_err(|_| format!("order: {v} is not a whole number. Write order: 2, or order: -1 to come first"))?,
        "grid-auto-rows" => l.grid_auto_rows = singles(v, u)?,
        "grid-auto-columns" => l.grid_auto_columns = singles(v, u)?,
        "grid-auto-flow" => l.grid_auto_flow = layout(v, u)?,
        "grid-template-areas" => l.grid_template_areas = areas(v)?,
        "grid-area" => {
            let p: Vec<&str> = v.split('/').map(str::trim).collect();
            let name = |i: usize, k: usize| p.get(i).copied().unwrap_or(if p.len() > k && p[k].starts_with(char::is_alphabetic) && !p[k].starts_with("span") { p[k] } else { "auto" });
            if p.is_empty() || p.len() > 4 {
                return Err(format!("grid-area: {v} is not understood. Write a name from grid-template-areas, or row / column / last row / last column: 1 / 2 / 3 / 4"));
            }
            let (row, column) = (name(0, 0), name(1, 0));
            let ends = (name(2, 0), if p.len() > 1 { name(3, 1) } else { name(3, 0) });
            l.grid_row = span(&format!("{row} / {}", ends.0))?;
            l.grid_column = span(&format!("{column} / {}", ends.1))?;
        }
        "zoom" => return Err("zoom is not supported. Use transform: scale(1.2), or a larger font-size".into()),
        "grid-template-columns" => {
            l.grid_template_columns = tracks(v, u)?;
        }
        "grid-template-rows" => {
            l.grid_template_rows = tracks(v, u)?;
        }
        "grid-column" => l.grid_column = span(v)?,
        "grid-row" => l.grid_row = span(v)?,
        "overflow" => {
            s.clip = match v {
                "hidden" | "clip" => true,
                "visible" => false,
                _ => return Err(format!("overflow: {v} is not supported. A film can't scroll")),
            }
        }
        "z-index" => s.z = v.parse().map_err(|_| format!("\"{v}\" is not a whole number"))?,
        "opacity" => {
            s.opacity = match v.strip_suffix('%') {
                Some(p) => number(p)? / 100.0,
                None => number(v).map_err(|m| if v.contains('{') { format!("{m}. A formula works in a drawing: <svg><g opacity=\"{v}\">…</g></svg>. For an element use @keyframes") } else { m })?,
            }
            .clamp(0.0, 1.0)
        }
        "color" | "-webkit-text-fill-color" => {
            s.color = color(v)?;
            s.hues.clear();
        }
        "background" | "background-color" | "background-image" | "background-size" | "background-position" | "background-repeat" => crate::sheet::apply(s, name, v, u)?,
        "background-clip" | "-webkit-background-clip" => s.clip_text = v == "text",
        "border-radius" => {
            let p = split_top(v, '/');
            if p.is_empty() || p.len() > 2 || v.trim().ends_with('/') || v.trim().starts_with('/') {
                return Err(format!("{v} is not understood. Write one to four corners, and after a / how far down they go: 50% / 60%"));
            }
            s.radius = sides(&p[0], |x| u.len(x))?;
            s.oval = p.get(1).map(|x| sides(x, |x| u.len(x))).transpose()?;
        }
        "border-top-left-radius" | "border-top-right-radius" | "border-bottom-right-radius" | "border-bottom-left-radius" => {
            let i = ["border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius"].iter().position(|n| *n == name).unwrap_or(0);
            let p = split_top(v, ' ').iter().map(|x| u.len(x)).collect::<Result<Vec<_>, _>>()?;
            let (Some(a), true) = (p.first(), p.len() <= 2) else { return Err(format!("{v} is not a corner. Write 20px, or 40px 20px: how far across and how far down")) };
            if p.len() == 2 || s.oval.is_some() {
                s.oval.get_or_insert(s.radius)[i] = p[p.len() - 1];
            }
            s.radius[i] = *a;
        }
        "border-collapse" => s.joined = match v {
            "collapse" => true,
            "separate" => false,
            _ => return Err(format!("{v} is not known. Use collapse or separate")),
        },
        "border-spacing" => {
            let p = split_top(v, ' ').iter().map(|x| u.px(x)).collect::<Result<Vec<_>, _>>()?;
            s.apart = match p[..] {
                [a] => (a, a),
                [a, b] => (a, b),
                _ => return Err(format!("{v} is not one or two sizes, like border-spacing: 12px 4px: between columns, then between rows")),
            };
        }
        "table-layout" if v == "auto" => {}
        "table-layout" => return Err(format!("{v} is not supported: columns fit their content. Give the cells of one row a width: th {{ width: 25% }}")),
        "border-color" => s.border.1 = if v.eq_ignore_ascii_case("currentcolor") { s.color } else { color(v)? },
        "border-style" => s.dashes = match v {
            "solid" | "none" => 0,
            "dashed" => 1,
            "dotted" => 2,
            _ => return Err(format!("border-style: {v} is not supported. Use solid, dashed or dotted")),
        },
        "border" => {
            if v == "none" {
                s.border.0 = 0.0;
            }
            for p in split_top(v, ' ') {
                match p.as_str() {
                    "solid" | "none" => s.dashes = 0,
                    "dashed" => s.dashes = 1,
                    "dotted" => s.dashes = 2,
                    "double" => return Err("border style double is not supported. Use solid, dashed or dotted".into()),
                    p => match u.px(p) {
                        Ok(w) => s.border.0 = w,
                        Err(_) if p.eq_ignore_ascii_case("currentcolor") => s.border.1 = s.color,
                        Err(_) => s.border.1 = color(p)?,
                    },
                }
            }
            let b = taffy::prelude::length(s.border.0 as f32);
            l.border = taffy::Rect { left: b, right: b, top: b, bottom: b };
        }
        "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let (mut w, mut c) = (0.0, s.color);
            for p in split_top(v, ' ') {
                match p.as_str() {
                    "solid" | "none" => {}
                    "dashed" | "dotted" | "double" => return Err(format!("border style {p} works on the whole border, not on one side. Use border: 4px {p} #000, or solid here")),
                    p => match u.px(p) {
                        Ok(x) => w = x,
                        Err(_) => c = color(p)?,
                    },
                }
            }
            let (i, side) = match name {
                "border-top" => (0, &mut l.border.top),
                "border-right" => (1, &mut l.border.right),
                "border-bottom" => (2, &mut l.border.bottom),
                _ => (3, &mut l.border.left),
            };
            *side = taffy::prelude::length(w as f32);
            s.edges[i] = (w, c);
        }
        "box-shadow" => {
            s.shadows.clear();
            s.wells.clear();
            for one in split_top(v, ',').iter().filter(|x| *x != "none") {
                let (mut n, mut c, mut within) = (vec![], Color::from_rgba8(0, 0, 0, 80), false);
                for p in split_top(one, ' ') {
                    match p.as_str() {
                        "inset" => within = true,
                        p => match u.px(p) {
                            Ok(x) => n.push(x),
                            Err(_) => c = color(p)?,
                        },
                    }
                }
                n.resize(4, 0.0);
                if within { &mut s.wells } else { &mut s.shadows }.push(([n[0], n[1], n[2], n[3]], c));
            }
        }
        "font-family" => s.family = v.into(),
        "font-size" => s.size = u.len(v)?.of(u.em),
        "font-weight" => {
            s.weight = match v {
                "normal" => 400.0,
                "bold" => 700.0,
                _ => number(v)? as f32,
            }
        }
        "font-style" => s.italic = v != "normal",
        "font-variant-numeric" => s.tabular = v.contains("tabular-nums"),
        "line-height" => {
            s.line = match number(v) {
                Ok(n) => n as f32,
                Err(_) if v == "normal" => 1.2,
                Err(_) => (u.len(v)?.of(s.size) / s.size) as f32,
            }
        }
        "vertical-align" => s.sits = Some(Sit::read(v, u)?),
        "letter-spacing" => s.spacing = if v == "normal" { 0.0 } else { (u.px(v)? / s.size) as f32 },
        "text-align" => {
            s.align = match v {
                "left" | "start" => Align::Start,
                "center" => Align::Center,
                "right" | "end" => Align::End,
                _ => return Err(format!("{v} is not supported")),
            }
        }
        "text-transform" => {
            s.case = match v {
                "none" => 0,
                "uppercase" => 1,
                "lowercase" => 2,
                "capitalize" => 3,
                _ => return Err(format!("{v} is not supported")),
            }
        }
        "text-decoration" | "text-decoration-line" => {
            s.underline = v.contains("underline");
            s.struck = v.contains("line-through");
            if name == "text-decoration" {
                (s.rule.color, s.rule.thick) = (None, None);
                for p in split_top(v, ' ') {
                    match p.as_str() {
                        "underline" | "line-through" | "overline" | "blink" | "none" | "solid" => {}
                        "wavy" | "dotted" | "dashed" | "double" => apply(s, l, "text-decoration-style", &p, u)?,
                        p if p == "auto" || p == "from-font" || u.len(p).is_ok() => s.rule.thick = crate::sheet::line(p, u)?,
                        p => s.rule.color = Some(color(p)?),
                    }
                }
            }
        }
        "text-decoration-color" => s.rule.color = Some(color(v)?),
        "text-decoration-thickness" => s.rule.thick = crate::sheet::line(v, u)?,
        "text-underline-offset" => s.rule.off = crate::sheet::line(v, u)?,
        "text-decoration-style" if v == "solid" => {}
        "text-decoration-style" => return Err(format!("a {v} line is not supported, only a solid one. Leave the word out, or draw the line with an <svg> under the words")),
        "text-decoration-skip-ink" | "background-attachment" if matches!(v, "none" | "auto" | "scroll" | "local") => {}
        "white-space" => s.nowrap = v == "nowrap",
        "word-break" => {
            s.breaks = Some(match v {
                "normal" => parley::WordBreak::Normal,
                "keep-all" => parley::WordBreak::KeepAll,
                "break-all" => parley::WordBreak::BreakAll,
                _ => return Err(format!("\"{v}\" is not supported. Use normal, keep-all (Korean breaks only between words) or break-all")),
            });
        }
        "text-wrap" => {
            s.balance = v == "balance";
            s.nowrap = v == "nowrap";
        }
        "object-fit" => {
            (s.cover, s.stretch) = match v {
                "cover" => (true, false),
                "contain" => (false, false),
                "fill" => (true, true),
                _ => return Err(format!("{v} is not supported. Use cover, contain or fill")),
            }
        }
        "object-position" => {
            let words = split_top(v, ' ');
            let wrong = || format!("object-position: {v} is not supported. Use one or two places, like object-position: right, 30% 50% or left 40px: how far across, then how far down");
            let level = |w: &String| matches!(w.as_str(), "top" | "bottom");
            let side = |w: &String| matches!(w.as_str(), "left" | "right");
            if words.is_empty() || words.len() > 2 || words.len() == 2 && (words.iter().all(level) || words.iter().all(side)) {
                return Err(wrong());
            }
            let turned = words.len() == 2 && side(&words[1]);
            let words = if turned { vec![words[1].clone(), words[0].clone()] } else { words };
            s.spot = position(&words, u).map_err(|_| wrong())?;
        }
        "transform" => s.tf = transform(v, u)?,
        "transform-style" => s.solid = match v {
            "preserve-3d" => true,
            "flat" => false,
            _ => return Err(format!("transform-style: {v} is not known. Use preserve-3d on a card that flips, or flat")),
        },
        "backface-visibility" | "-webkit-backface-visibility" => s.hide = match v {
            "hidden" => true,
            "visible" => false,
            _ => return Err(format!("backface-visibility: {v} is not known. Use hidden or visible")),
        },
        "perspective" => s.far = match v {
            "none" => None,
            _ => match u.len(v)? {
                Len::Px(d) if d >= 1.0 => Some(d),
                _ => return Err(format!("perspective: {v} is not a distance. Write one like perspective: 1200px")),
            },
        },
        "perspective-origin" => s.eye = position(&split_top(v, ' '), u)?,
        "transform-origin" => (s.origin, s.hinged) = (position(&split_top(v, ' '), u)?, true),
        "transform-box" => s.hinge = match v {
            "fill-box" | "content-box" => 1,
            "view-box" => 2,
            _ => return Err(format!("transform-box: {v} is not supported. Use fill-box, the box of the shape itself, or view-box, the whole drawing")),
        },
        "translate" | "rotate" | "scale" => {
            let (i, x) = own(name, v, u)?;
            s.own[i] = x;
        }
        "visibility" => s.hidden = match v {
            "visible" => false,
            "hidden" | "collapse" => true,
            _ => return Err(format!("visibility: {v} is not a value. Use hidden or visible")),
        },
        "text-anchor" => s.anchor = Some(match v {
            "start" => 0.0,
            "middle" => 0.5,
            "end" => 1.0,
            _ => return Err(format!("text-anchor: {v} is not a value. Use start, middle or end")),
        }),
        "animation" => s.anims = animation(v)?,
        "animation-delay" => {
            let d = seconds(v)?;
            s.anims.iter_mut().for_each(|a| a.delay = d);
        }
        "animation-duration" => {
            let d = seconds(v)?;
            s.anims.iter_mut().for_each(|a| a.dur = d);
        }
        "filter" => (s.blur, s.glow) = filter(v, u)?,
        "backdrop-filter" => {
            s.frost = match (v, args(v, "blur")) {
                ("none", _) => 0.0,
                (_, Some(a)) if v.trim_end().ends_with(')') && v.matches('(').count() == 1 => u.px(a)?.clamp(0.0, 200.0),
                _ => return Err(format!("backdrop-filter: {v} is not supported. Use blur(), like backdrop-filter: blur(24px)")),
            }
        }
        "mix-blend-mode" => {
            use vello_cpu::peniko::Mix;
            s.blend = Some(match v {
                "normal" => Mix::Normal,
                "multiply" => Mix::Multiply,
                "screen" => Mix::Screen,
                "overlay" => Mix::Overlay,
                "darken" => Mix::Darken,
                "lighten" => Mix::Lighten,
                "color-dodge" => Mix::ColorDodge,
                "color-burn" => Mix::ColorBurn,
                "hard-light" => Mix::HardLight,
                "soft-light" => Mix::SoftLight,
                "difference" => Mix::Difference,
                "exclusion" => Mix::Exclusion,
                "hue" => Mix::Hue,
                "saturation" => Mix::Saturation,
                "color" => Mix::Color,
                "luminosity" => Mix::Luminosity,
                _ => return Err(format!("mix-blend-mode: {v} is not supported. Use multiply, screen, overlay, darken, lighten, color-dodge, color-burn, hard-light, soft-light, difference, exclusion, hue, saturation, color or luminosity")),
            }).filter(|m| *m != Mix::Normal);
        }
        "clip-path" | "-webkit-clip-path" => s.cut = cut(v, u)?,
        "mask" | "mask-image" | "-webkit-mask" | "-webkit-mask-image" => {
            s.mask.clear();
            for one in split_top(v, ',').iter().filter(|x| *x != "none") {
                if !one.contains("gradient(") {
                    return Err(format!("{name}: {one} is not supported. A mask is a gradient, like mask-image: linear-gradient(to right, transparent, #000 20%). For a shape use clip-path: polygon(), or a picture that is already cut out"));
                }
                if !one.ends_with(')') {
                    return Err(format!("{name}: {one} is not supported. Write only the gradient, it covers the whole element"));
                }
                s.mask.push(fill(one, u)?);
            }
        }
        "text-shadow" => {
            s.casts.clear();
            for one in split_top(v, ',').iter().filter(|x| *x != "none") {
                let (mut n, mut c) = (vec![], s.color);
                for p in split_top(one, ' ') {
                    match u.px(&p) {
                        Ok(x) => n.push(x),
                        Err(_) => c = color(&p)?,
                    }
                }
                if !(2..=3).contains(&n.len()) {
                    return Err(format!("text-shadow: {one} needs right, down and blur: text-shadow: 0px 4px 12px rgba(0, 0, 0, 0.6)"));
                }
                s.casts.push(([n[0], n[1], n.get(2).copied().unwrap_or(0.0).max(0.0)], c));
            }
        }
        "-webkit-text-stroke" | "text-stroke" => {
            s.rim = (0.0, None);
            for p in split_top(v, ' ').iter().filter(|p| *p != "none") {
                match u.px(p) {
                    Ok(x) => s.rim.0 = x.max(0.0),
                    Err(_) => s.rim.1 = Some(color(p)?),
                }
            }
        }
        "-webkit-text-stroke-width" => s.rim.0 = u.px(v)?.max(0.0),
        "-webkit-text-stroke-color" => s.rim.1 = Some(color(v)?),
        "paint-order" => s.under = v.starts_with("stroke") || v.starts_with("markers stroke"),
        "outline" => {
            s.ring = (0.0, s.color, s.ring.2);
            for p in split_top(v, ' ').iter().filter(|p| !matches!(p.as_str(), "none" | "0" | "solid")) {
                if matches!(p.as_str(), "dashed" | "dotted" | "double" | "auto") {
                    return Err(format!("outline: {p} is not supported. Use solid, or a dashed border"));
                }
                match u.px(p) {
                    Ok(x) => s.ring.0 = x.max(0.0),
                    Err(_) => s.ring.1 = color(p)?,
                }
            }
        }
        "outline-offset" => s.ring.2 = u.px(v)?,
        "fill" | "stroke" => {
            let ink = match v {
                "none" => Ink::None,
                "currentcolor" | "currentColor" => Ink::Current,
                v => Ink::Own(color(v)?),
            };
            if name == "fill" { s.pen.fill = Some(ink) } else { s.pen.stroke = Some(ink) }
        }
        "stroke-width" => s.pen.width = Some(number(v.trim_end_matches("px"))?),
        "stroke-linecap" | "stroke-linejoin" => s.pen.round = Some(v == "round"),
        "draw" => s.draw = number(v)?.clamp(0.0, 1.0),
        "list-style" | "list-style-type" if v == "none" => {}
        "list-style" | "list-style-type" => return Err(format!("{v} is not supported. Lists have no signs of their own. Write the sign into the item, like <li>• Bread</li>")),
        n if crate::short::quiet(n) => {}
        _ => return Err(format!("\"{name}\" is not supported")),
    }
    Ok(())
}

fn span(v: &str) -> Result<taffy::Line<GridPlacement>, String> {
    let one = |p: &str| -> Result<GridPlacement, String> {
        let bad = |_| format!("\"{v}\" is not a grid position. Use numbers, like \"1 / 3\" or \"span 2\"");
        Ok(match p.trim() {
            "auto" => taffy::prelude::auto(),
            p => match p.strip_prefix("span ") {
                Some(n) => taffy::prelude::span(n.trim().parse().map_err(bad)?),
                None if p.starts_with(char::is_alphabetic) && !p.contains(' ') => GridPlacement::NamedLine(p.into(), 0),
                None => taffy::prelude::line(p.parse().map_err(bad)?),
            },
        })
    };
    let v = v.trim();
    let (a, b) = v.split_once('/').unwrap_or((v, if v.starts_with(char::is_alphabetic) && !v.starts_with("span") { v } else { "auto" }));
    Ok(taffy::Line { start: one(a)?, end: one(b)? })
}

fn tracks(v: &str, u: &Units) -> Result<Vec<GridTemplateComponent<String>>, String> {
    let mut out = vec![];
    for p in split_top(v, ' ') {
        if p.starts_with("minmax(") || p.starts_with("fit-content(") || matches!(p.as_str(), "min-content" | "max-content") || p.starts_with("repeat(auto") {
            if crate::calc::has(&p) {
                return Err(format!("\"{p}\" mixes % and px, which a grid track can't do here"));
            }
            out.push(u.normal(&p).parse().map_err(|_| format!("\"{p}\" is not a grid track. Write minmax(100px, 1fr) or repeat(auto-fill, minmax(200px, 1fr))"))?);
        } else if let Some(a) = args(&p, "repeat") {
            let a = split_top(a, ',');
            let n: usize = a[0].parse().map_err(|_| format!("\"{p}\": repeat needs a number"))?;
            let inner = tracks(a.get(1).ok_or(format!("\"{p}\" is missing a size"))?, u)?;
            for _ in 0..n {
                out.extend(inner.iter().cloned());
            }
        } else if let Some(n) = p.strip_suffix("fr") {
            out.push(taffy::prelude::fr(number(n)?));
        } else if p == "auto" {
            out.push(taffy::prelude::auto());
        } else {
            out.push(match u.len(&p)? {
                Len::Px(x) => taffy::prelude::length(x),
                Len::Pct(x) => taffy::prelude::percent(x),
                Len::Both(..) => return Err(format!("\"{p}\" mixes % and px, which a grid track can't do here")),
            });
        }
    }
    Ok(out)
}

fn singles(v: &str, u: &Units) -> Result<Vec<taffy::TrackSizingFunction>, String> {
    tracks(v, u)?.into_iter().map(|t| if let GridTemplateComponent::Single(x) = t { Ok(x) } else { Err(format!("\"{v}\" is not a size for new rows. Write one or more sizes: 120px or minmax(80px, auto)")) }).collect()
}

fn areas(v: &str) -> Result<Option<taffy::GridTemplateAreas<String>>, String> {
    if v == "none" {
        return Ok(None);
    }
    let rows: Vec<Vec<&str>> = v.split(['"', '\'']).skip(1).step_by(2).map(|r| r.split_whitespace().collect()).collect();
    let wide = rows.first().map_or(0, Vec::len);
    if wide == 0 || rows.iter().any(|r| r.len() != wide) {
        return Err(format!("{v} is not a grid of names. Write one quoted row after another, all with equally many names: \"head head\" \"side main\""));
    }
    let mut out: Vec<taffy::GridTemplateArea<String>> = vec![];
    for (y, x) in (0..rows.len()).flat_map(|y| (0..wide).map(move |x| (y, x))) {
        let name = rows[y][x];
        if name.chars().all(|c| c == '.') || out.iter().any(|a| a.name == name) {
            continue;
        }
        let right = (x..wide).take_while(|i| rows[y][*i] == name).count();
        let down = (y..rows.len()).take_while(|i| rows[*i][x] == name).count();
        let all = rows.iter().flatten().filter(|n| **n == name).count();
        if all != right * down || rows[y..y + down].iter().any(|r| r[x..x + right].iter().any(|n| *n != name)) {
            return Err(format!("the area {name} is not one rectangle"));
        }
        out.push(taffy::GridTemplateArea { name: name.into(), row_start: y as u16 + 1, row_end: (y + down) as u16 + 1, column_start: x as u16 + 1, column_end: (x + right) as u16 + 1 });
    }
    Ok(Some(taffy::GridTemplateAreas { areas: out, row_count: rows.len() as u16, column_count: wide as u16 }))
}

pub fn hex(c: Color) -> String {
    let v = |i: usize| (c.components[i] * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", v(0), v(1), v(2))
}
