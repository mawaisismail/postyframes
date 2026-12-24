use crate::{
    clip::Pic,
    css::split_top,
    draw::{Op, Paint, Shape2},
    style::{Color, Fill, Len, Style, Units, args, fill, lead},
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};
use vello_cpu::{
    kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2},
    peniko::{ColorStop, Extend, Gradient},
};

pub type Spots = Vec<(Option<Len>, Color)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    Set,
    Side(bool),
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Own(Option<Len>, Option<Len>),
    Cover,
    Contain,
}

#[derive(Clone)]
pub struct Shot(pub Arc<Pic>, pub u64);

impl std::fmt::Debug for Shot {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Shot({})", self.1)
    }
}

impl PartialEq for Shot {
    fn eq(&self, o: &Shot) -> bool {
        self.1 == o.1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub base: Fill,
    pub spots: Spots,
    pub reach: Reach,
    pub file: Option<String>,
    pub pic: Option<Shot>,
    pub size: Size,
    pub at: (Len, Len),
    pub tile: (bool, bool),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Back {
    images: Vec<Fill>,
    color: Option<Color>,
    sizes: Vec<Size>,
    ats: Vec<(Len, Len)>,
    tiles: Vec<(bool, bool)>,
}

impl Sheet {
    pub fn new(base: Fill) -> Sheet {
        Sheet { base, spots: vec![], reach: Reach::Set, file: None, pic: None, size: Size::Own(None, None), at: (Len::Pct(0.0), Len::Pct(0.0)), tile: (true, true) }
    }

    pub fn tones(&self) -> Vec<Color> {
        if self.file.is_some() { vec![] } else if self.spots.is_empty() { self.base.tones() } else { self.spots.iter().map(|x| x.1).collect() }
    }

    fn whole(&self) -> bool {
        let wide = |l: Option<Len>| matches!(l, None | Some(Len::Pct(1.0..)));
        let near = |l: Len| matches!(l, Len::Pct(0.0..=1.0) | Len::Px(0.0));
        match self.size {
            Size::Own(a, b) => self.file.is_none() && wide(a) && wide(b) && near(self.at.0) && near(self.at.1),
            Size::Cover => near(self.at.0) && near(self.at.1),
            Size::Contain => self.file.is_none(),
        }
    }

    pub fn solid(&self) -> bool {
        let full = self.whole() || self.tile == (true, true);
        full && match &self.pic {
            Some(p) => !p.0.get().may_have_transparency(),
            None => self.file.is_none() && self.tones().iter().all(|c| c.components[3] > 0.9),
        }
    }

    pub fn many(&self) -> Result<(), String> {
        let small = |l: Option<Len>| matches!(l, Some(Len::Px(v)) if v < 8.0);
        let level = matches!(self.base, Fill::Linear(a, _) if a.rem_euclid(90.0) == 0.0);
        match self.size {
            Size::Own(a, b) if small(a) && (b.is_none() || small(b)) && self.tile != (false, false) && !level => Err("tiles under 8px are drawn many thousand times in every frame, and in a video they flicker. Use background-size: 16px 16px or more".into()),
            _ => Ok(()),
        }
    }

    pub fn ink(&self) -> Result<(), String> {
        if self.file.is_some() {
            return Err("a picture inside letters (background-clip: text with url()) is not supported. Use a gradient, or mask the picture with a cut out file".into());
        }
        if self.whole() { Ok(()) } else { Err("background-clip: text needs a gradient that covers the words: background-size 100% or more, and no background-position in px".into()) }
    }

    fn first(&self, area: Rect) -> Rect {
        let (w, h) = (area.width(), area.height());
        let own = self.pic.as_ref().map(|p| (p.0.width() as f64, p.0.height() as f64));
        let ratio = own.map(|(a, b)| b / a.max(1.0));
        let (mut x, mut y) = match (self.size, own) {
            (Size::Own(None, None), Some(o)) => o,
            (Size::Own(a, b), _) => match (a.map(|l| l.of(w)), b.map(|l| l.of(h))) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) => (a, ratio.map_or(h, |k| a * k)),
                (None, Some(b)) => (ratio.map_or(w, |k| b / k), b),
                (None, None) => (w, h),
            },
            (_, None) => (w, h),
            (s, Some((a, b))) => {
                let (p, q) = (w / a.max(1.0), h / b.max(1.0));
                let k = if s == Size::Cover { p.max(q) } else { p.min(q) };
                (a * k, b * k)
            }
        };
        let snap = |v: f64, full: f64, on: bool| if on && v < full && v >= 1.0 { v.round() } else { v };
        (x, y) = (snap(x, w, self.tile.0).max(0.01), snap(y, h, self.tile.1).max(0.01));
        Rect::from_origin_size((area.x0 + self.at.0.of(w - x), area.y0 + self.at.1.of(h - y)), (x, y))
    }

    pub fn shade(&self, area: Rect) -> Paint {
        self.tint(self.first(area), false)
    }

    fn places(&self, long: f64) -> Vec<(f32, Color)> {
        let mut at: Vec<Option<f64>> = self.spots.iter().map(|x| x.0.map(|l| l.of(long) / long.max(0.01))).collect();
        let last = at.len() - 1;
        at[0].get_or_insert(0.0);
        at[last].get_or_insert(1.0);
        let mut top = f64::MIN;
        for v in at.iter_mut().flatten() {
            top = top.max(*v);
            *v = top;
        }
        let mut i = 0;
        while i < last {
            let j = (i + 1..=last).find(|&j| at[j].is_some()).unwrap_or(last);
            let (a, b) = (at[i].unwrap_or(0.0), at[j].unwrap_or(1.0));
            for k in i + 1..j {
                at[k] = Some(a + (b - a) * (k - i) as f64 / (j - i) as f64);
            }
            i = j;
        }
        at.iter().zip(&self.spots).map(|(p, x)| (p.unwrap_or(0.0) as f32, x.1)).collect()
    }

    fn tint(&self, r: Rect, again: bool) -> Paint {
        let list = |s: &[(f32, Color)]| s.iter().map(|x| ColorStop::from(*x)).collect::<Vec<_>>();
        let fit = |mut s: Vec<(f32, Color)>| {
            let (lo, hi) = (s[0].0.min(0.0), s[s.len() - 1].0.max(1.0));
            s.iter_mut().for_each(|x| x.0 = (x.0 - lo) / (hi - lo));
            (lo as f64, hi as f64, s)
        };
        match &self.base {
            Fill::Linear(a, s) => {
                let (dx, dy) = (a.to_radians().sin(), -a.to_radians().cos());
                let l = (r.width() * dx).abs() + (r.height() * dy).abs();
                let way = Vec2::new(dx, dy) * l;
                let from = r.center() - way / 2.0;
                let (lo, hi, mut s) = fit(if self.spots.is_empty() { s.clone() } else { self.places(l) });
                if again {
                    s.insert(0, (0.0, s[0].1));
                    s.push((1.0, s[s.len() - 1].1));
                }
                let g = Gradient::new_linear(from + way * lo, from + way * hi).with_stops(list(&s).as_slice());
                Paint::Shade(if again { g.with_extend(Extend::Repeat) } else { g }, Affine::IDENTITY)
            }
            Fill::Radial(circle, at, size, s) => {
                let c = Point::new(r.x0 + at.0.of(r.width()), r.y0 + at.1.of(r.height()));
                let (l, t, rr, b) = ((c.x - r.x0).abs(), (c.y - r.y0).abs(), (r.x1 - c.x).abs(), (r.y1 - c.y).abs());
                let (rx, ry) = match (self.reach, circle) {
                    (Reach::Side(false), true) => [l.min(t).min(rr).min(b); 2].into(),
                    (Reach::Side(true), true) => [l.max(t).max(rr).max(b); 2].into(),
                    (Reach::Side(false), false) => (l.min(rr), t.min(b)),
                    (Reach::Side(true), false) => (l.max(rr), t.max(b)),
                    (Reach::Corner, true) => [l.min(rr).hypot(t.min(b)); 2].into(),
                    (Reach::Corner, false) => (l.min(rr) * 2f64.sqrt(), t.min(b) * 2f64.sqrt()),
                    (Reach::Set, circle) => match size {
                        Some((a, b)) => (a.of(r.width()), b.of(r.height())),
                        None if *circle => [l.max(rr).hypot(t.max(b)); 2].into(),
                        None => (l.max(rr) * 2f64.sqrt(), t.max(b) * 2f64.sqrt()),
                    },
                };
                let (rx, ry) = (rx.max(0.01), ry.max(0.01));
                let (_, hi, s) = fit(if self.spots.is_empty() { s.clone() } else { self.places(rx) });
                let squash = Affine::translate(c.to_vec2()) * Affine::scale_non_uniform(1.0, ry / rx) * Affine::translate(-c.to_vec2());
                Paint::Shade(Gradient::new_radial(c, (rx * hi) as f32).with_stops(list(&s).as_slice()), squash)
            }
            f => crate::draw::paint(f, r),
        }
    }

    fn lay(&self, own: Rect, s: &Style, outline: &BezPath, m: Affine, a: f32, out: &mut Vec<Op>) {
        let e = |i: usize| s.border.0.max(s.edges[i].0);
        let area = Rect::new(own.x0 + e(3), own.y0 + e(0), (own.x1 - e(1)).max(own.x0 + e(3) + 0.01), (own.y1 - e(2)).max(own.y0 + e(0) + 0.01));
        let t = self.first(area);
        let span = |on: bool, a: f64, b: f64, lo: f64, hi: f64| if on { (((lo - a) / (b - a) + 1e-6).floor() as i64, ((hi - a) / (b - a) - 1e-6).ceil() as i64) } else { (0, 1) };
        let (i0, i1) = span(self.tile.0, t.x0, t.x1, own.x0, own.x1);
        let (j0, j1) = span(self.tile.1, t.y0, t.y1, own.y0, own.y1);
        let make = |r: Rect, path: BezPath, again: bool| match &self.pic {
            Some(p) => {
                let k = Affine::translate((r.x0, r.y0)) * Affine::scale_non_uniform(r.width() / p.0.width().max(1) as f64, r.height() / p.0.height().max(1) as f64);
                Op::Draw(Shape2::Image(p.0.clone(), p.1, path, k), Paint::Solid(Color::WHITE), m, a)
            }
            None => Op::Draw(Shape2::Path(path), self.tint(r, again), m, a),
        };
        let covers = |r: Rect| r.x0 <= own.x0 + 1e-6 && r.y0 <= own.y0 + 1e-6 && r.x1 >= own.x1 - 1e-6 && r.y1 >= own.y1 - 1e-6;
        let step = |i: i64, j: i64| t + Vec2::new(i as f64 * t.width(), j as f64 * t.height());
        if self.file.is_some() && self.pic.is_none() || i1 <= i0 || j1 <= j0 {
            return;
        }
        let band = step(i0, j0).union(step(i1 - 1, j1 - 1));
        let one = (i1 - i0) * (j1 - j0) == 1;
        let turn = if let Fill::Linear(a, _) = self.base { a.rem_euclid(180.0) } else { 1.0 };
        let within = self.spots.is_empty() || self.places(if turn == 0.0 { t.height() } else { t.width() }).iter().all(|x| (0.0..=1.0).contains(&x.0));
        let level = !one && within && (turn == 0.0 || turn == 90.0);
        if (one || level) && covers(band) {
            out.push(make(step(i0, j0), outline.clone(), level));
            return;
        }
        let round = s.radius.iter().any(|r| r.of(1.0) != 0.0);
        if round {
            out.push(Op::Clip(outline.clone(), m));
        }
        if one || level {
            out.push(make(step(i0, j0), band.intersect(own).to_path(0.1), level));
        } else if self.pic.is_none() {
            let shown = band.intersect(own);
            if shown.width() > 0.0 && shown.height() > 0.0 {
                out.push(Op::Draw(Shape2::Path(shown.to_path(0.1)), Paint::Tiles(Arc::new(Tiles::new(self, t, own, [i0, i1, j0, j1]))), m, a));
            }
        } else {
            for (i, j) in (j0..j1).flat_map(|j| (i0..i1).map(move |i| (i, j))) {
                let r = step(i, j);
                let seen = r.intersect(own);
                if seen.width() > 0.0 && seen.height() > 0.0 {
                    out.push(make(r, seen.to_path(0.1), false));
                }
            }
        }
        if round {
            out.push(Op::Pop);
        }
    }
}

pub struct Tiles {
    sheet: Sheet,
    first: Rect,
    own: Rect,
    span: [i64; 4],
    pub key: u64,
}

impl Tiles {
    fn new(sheet: &Sheet, first: Rect, own: Rect, span: [i64; 4]) -> Tiles {
        let mut h = DefaultHasher::new();
        format!("{:?}{:?}{first:?}{own:?}{span:?}", sheet.base, sheet.spots).hash(&mut h);
        format!("{:?}", sheet.reach).hash(&mut h);
        Tiles { sheet: sheet.clone(), first, own, span, key: h.finish() }
    }

    pub fn each(&self) -> impl Iterator<Item = (Rect, Paint)> + '_ {
        let [i0, i1, j0, j1] = self.span;
        let t = self.first;
        (j0..j1).flat_map(move |j| (i0..i1).map(move |i| t + Vec2::new(i as f64 * t.width(), j as f64 * t.height()))).filter_map(|r| {
            let seen = r.intersect(self.own);
            (seen.width() > 0.0 && seen.height() > 0.0).then(|| (seen, self.sheet.tint(r, false)))
        })
    }
}

pub fn lay(f: &Fill, own: Rect, s: &Style, outline: &BezPath, m: Affine, a: f32, out: &mut Vec<Op>) {
    match f {
        Fill::Sheet(x) => x.lay(own, s, outline, m, a, out),
        f => out.push(Op::Draw(Shape2::Path(outline.clone()), crate::draw::paint(f, own), m, a)),
    }
}

pub fn hint(p: &str) -> String {
    format!("the bare place \"{p}\" between two colours is not supported. Give the colours their places: #000 0%, #fff 60%")
}

pub fn spots(parts: &[String], u: &Units) -> Result<Spots, String> {
    let mut out: Spots = vec![];
    for p in parts {
        let bits = split_top(p, ' ');
        if bits.len() == 1 && u.len(p).is_ok() {
            return Err(hint(p));
        }
        let (c, own) = lead(&bits)?;
        if bits.len() == own {
            out.push((None, c));
        }
        for b in &bits[own..] {
            out.push((Some(u.len(b).map_err(|_| format!("gradient stop \"{b}\" must be a place in % or px"))?), c));
        }
    }
    if out.len() < 2 { Err("a gradient needs at least two colours".into()) } else { Ok(out) }
}

pub fn exact(parts: &[String]) -> bool {
    parts.iter().flat_map(|p| split_top(p, ' ').into_iter().skip(1)).any(|b| !b.ends_with('%') && b.trim_start_matches(['-', '.']).starts_with(|c: char| c.is_ascii_digit()) && b.ends_with(char::is_alphabetic))
}

fn side(w: &str) -> bool {
    matches!(w, "left" | "right")
}

fn level(w: &str) -> bool {
    matches!(w, "top" | "bottom")
}

fn spot(v: &str, u: &Units) -> Result<(Len, Len), String> {
    let wrong = || format!("the place \"{v}\" is not understood. Write how far across, then how far down: center, right 20px top 10px or 50% 30%");
    let w = split_top(v, ' ');
    let one = |s: &str| match s {
        "left" | "top" => Ok(Len::Pct(0.0)),
        "center" => Ok(Len::Pct(0.5)),
        "right" | "bottom" => Ok(Len::Pct(1.0)),
        s => u.len(s).map_err(|_| wrong()),
    };
    if w.len() <= 2 {
        let (a, b) = match &w[..] {
            [a] if level(a) => ("center", a.as_str()),
            [a] => (a.as_str(), "center"),
            [a, b] if level(a) || side(b) => (b.as_str(), a.as_str()),
            [a, b] => (a.as_str(), b.as_str()),
            _ => return Err(wrong()),
        };
        return if level(a) || side(b) { Err(wrong()) } else { Ok((one(a)?, one(b)?)) };
    }
    let (mut x, mut y, mut i) = (None, None, 0);
    while i < w.len() {
        let e = w[i].as_str();
        let off = w.get(i + 1).filter(|n| !side(n) && !level(n) && *n != "center").map(|n| u.len(n)).transpose().map_err(|_| wrong())?;
        i += 1 + off.is_some() as usize;
        let at = match (e, off) {
            ("center", None) => Len::Pct(0.5),
            ("left" | "top", o) => o.unwrap_or(Len::Pct(0.0)),
            ("right" | "bottom", None) => Len::Pct(1.0),
            ("right" | "bottom", Some(Len::Pct(p))) => Len::Pct(1.0 - p),
            ("right" | "bottom", Some(Len::Px(p))) => Len::Both(1.0, -p),
            ("right" | "bottom", Some(Len::Both(p, q))) => Len::Both(1.0 - p, -q),
            _ => return Err(wrong()),
        };
        let slot = if side(e) || e == "center" && x.is_none() && !w[i..].iter().any(|n| side(n)) { &mut x } else { &mut y };
        if slot.replace(at).is_some() {
            return Err(wrong());
        }
    }
    Ok((x.ok_or_else(wrong)?, y.ok_or_else(wrong)?))
}

fn size(v: &str, u: &Units) -> Result<Size, String> {
    let one = |s: &String| match s.as_str() {
        "auto" => Ok(None),
        s => u.len(s).map(Some),
    };
    let bad = || format!("\"{v}\" is not a size. Use cover, contain, or how wide and how high, like 40px 40px");
    let w = split_top(v, ' ');
    let made = match &w[..] {
        [a] if a == "cover" => Size::Cover,
        [a] if a == "contain" => Size::Contain,
        [a] => Size::Own(one(a).map_err(|_| bad())?, None),
        [a, b] => Size::Own(one(a).map_err(|_| bad())?, one(b).map_err(|_| bad())?),
        _ => return Err(bad()),
    };
    let tiny = |l: Option<Len>| matches!(l, Some(Len::Px(v)) if v < 4.0) || matches!(l, Some(Len::Pct(p)) if p <= 0.0);
    match made {
        Size::Own(a, b) if tiny(a) && (b.is_none() || tiny(b)) => Err(format!("a tile of {v} is too small to see in a video. Use 4px or more")),
        s => Ok(s),
    }
}

fn tile(v: &str) -> Result<(bool, bool), String> {
    let one = |s: &str| match s {
        "repeat" => Ok(true),
        "no-repeat" => Ok(false),
        _ => Err(format!("\"{v}\" is not supported. Use repeat, no-repeat, repeat-x or repeat-y")),
    };
    let w: Vec<&str> = v.split_whitespace().collect();
    match w[..] {
        ["repeat-x"] => Ok((true, false)),
        ["repeat-y"] => Ok((false, true)),
        [a] => one(a).map(|a| (a, a)),
        [a, b] => Ok((one(a)?, one(b)?)),
        _ => one("").map(|a| (a, a)),
    }
}

fn picture(s: &str) -> Result<Option<Fill>, String> {
    let Some(a) = args(s, "url") else { return Ok(None) };
    let f = a.trim().trim_matches(['"', '\'']);
    let low = f.to_ascii_lowercase();
    if f.is_empty() || low.ends_with(".svg") || low.starts_with("data:image/svg") {
        return Err("a background picture is a .png, .jpg or .webp file. For an .svg use <img src=\"drawing.svg\" style=\"position: absolute; inset: 0px\">".into());
    }
    Ok(Some(Fill::Sheet(Arc::new(Sheet { file: Some(f.to_string()), ..Sheet::new(Fill::Solid(Color::TRANSPARENT)) }))))
}

fn image(s: &str, u: &Units) -> Result<Fill, String> {
    picture(s)?.map_or_else(|| fill(s, u), Ok)
}

type Layer = (Option<Fill>, Option<Color>, Option<Size>, Option<(Len, Len)>, Option<(bool, bool)>);

fn layer(v: &str, u: &Units) -> Result<Layer, String> {
    let mut out: Layer = Default::default();
    let (mut spot_words, mut size_words, mut tile_words, mut after) = (vec![], vec![], vec![], false);
    let mut deep = 0;
    let open: String = v.chars().map(|c| {
        deep += (c == '(') as i32 - (c == ')') as i32;
        if c == '/' && deep == 0 { " / ".to_string() } else { c.to_string() }
    }).collect();
    let bits = split_top(&open, ' ');
    for b in &bits {
        let b = b.as_str();
        match b {
            "/" => after = true,
            "none" | "scroll" | "local" | "border-box" | "padding-box" => {}
            "fixed" => return Err("a fixed background is not supported: a film does not scroll. Leave the word out".into()),
            "repeat" | "no-repeat" | "repeat-x" | "repeat-y" | "round" | "space" => tile_words.push(b),
            b if b.contains("gradient(") || b.starts_with("url(") => out.0 = Some(image(b, u)?),
            b if after && (matches!(b, "cover" | "contain" | "auto") || u.len(b).is_ok()) => size_words.push(b),
            b if side(b) || level(b) || b == "center" || u.len(b).is_ok() => spot_words.push(b),
            b => out.1 = Some(crate::style::color(b)?),
        }
    }
    if after && size_words.is_empty() {
        return Err(format!("\"{v}\" has a / and no size after it. Write center / cover"));
    }
    out.2 = (!size_words.is_empty()).then(|| size(&size_words.join(" "), u)).transpose()?;
    out.3 = (!spot_words.is_empty()).then(|| spot(&spot_words.join(" "), u)).transpose()?;
    out.4 = (!tile_words.is_empty()).then(|| tile(&tile_words.join(" "))).transpose()?;
    Ok(out)
}

impl Back {
    fn fills(&self) -> Vec<Fill> {
        let pick = |n: usize, i: usize| if n == 0 { None } else { Some(i % n) };
        let set = !self.sizes.is_empty() || !self.ats.is_empty() || !self.tiles.is_empty();
        let mut out: Vec<Fill> = self.images.iter().enumerate().map(|(i, f)| {
            if !set || matches!(f, Fill::Solid(_)) {
                return f.clone();
            }
            let mut s = if let Fill::Sheet(s) = f { (**s).clone() } else { Sheet::new(f.clone()) };
            if let Some(k) = pick(self.sizes.len(), i) {
                s.size = self.sizes[k];
            }
            if let Some(k) = pick(self.ats.len(), i) {
                s.at = self.ats[k];
            }
            if let Some(k) = pick(self.tiles.len(), i) {
                s.tile = self.tiles[k];
            }
            Fill::Sheet(Arc::new(s))
        }).collect();
        out.extend(self.color.map(Fill::Solid));
        out
    }
}

pub fn apply(s: &mut Style, name: &str, v: &str, u: &Units) -> Result<(), String> {
    let all = split_top(v, ',');
    let one = |x: &String| split_top(x, ' ').len() == 1 && !x.starts_with("url(") || !x.contains('(') && crate::style::color(x).is_ok();
    match name {
        "background" | "background-color" | "background-image" if v == "none" || all.iter().all(one) => {
            let list: Vec<Fill> = if v == "none" { vec![] } else { all.iter().map(|x| fill(x, u)).collect::<Result<_, _>>()? };
            let color = list.last().and_then(|f| if let Fill::Solid(c) = f { Some(*c) } else { None });
            let images = list[..list.len() - color.is_some() as usize].to_vec();
            match name {
                "background-color" if images.is_empty() => s.back.color = color,
                "background" | "background-color" => s.back = Back { images, color, ..Back::default() },
                _ => (s.back.images, s.back.color) = (images, color.or(s.back.color)),
            }
        }
        "background-color" => s.back.color = Some(crate::style::color(v)?),
        "background-image" => s.back.images = all.iter().map(|x| image(x, u)).collect::<Result<_, _>>()?,
        "background-size" => s.back.sizes = all.iter().map(|x| size(x, u)).collect::<Result<_, _>>()?,
        "background-position" => s.back.ats = all.iter().map(|x| spot(x, u)).collect::<Result<_, _>>()?,
        "background-repeat" => s.back.tiles = all.iter().map(|x| tile(x)).collect::<Result<_, _>>()?,
        _ => {
            let made = all.iter().map(|x| layer(x, u)).collect::<Result<Vec<_>, _>>()?;
            if made[..made.len() - 1].iter().any(|x| x.1.is_some()) {
                return Err("only the last layer can have a plain colour. Put the colour at the end: url(a.png) center / cover, #101216".into());
            }
            let shown: Vec<&Layer> = made.iter().filter(|x| x.0.is_some()).collect();
            let zero = (Len::Pct(0.0), Len::Pct(0.0));
            s.back = Back {
                images: shown.iter().filter_map(|x| x.0.clone()).collect(),
                color: made.last().and_then(|x| x.1),
                sizes: if shown.iter().any(|x| x.2.is_some()) { shown.iter().map(|x| x.2.unwrap_or(Size::Own(None, None))).collect() } else { vec![] },
                ats: if shown.iter().any(|x| x.3.is_some()) { shown.iter().map(|x| x.3.unwrap_or(zero)).collect() } else { vec![] },
                tiles: if shown.iter().any(|x| x.4.is_some()) { shown.iter().map(|x| x.4.unwrap_or((true, true))).collect() } else { vec![] },
            };
        }
    }
    s.fills = s.back.fills();
    Ok(())
}

pub fn line(v: &str, u: &Units) -> Result<Option<Len>, String> {
    if matches!(v, "auto" | "from-font") { Ok(None) } else { u.len(v).map(Some) }
}
