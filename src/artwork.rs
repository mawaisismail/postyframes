use crate::{
    css::{self, Sheet},
    style::{Color, Style, color},
    vector::{self, Attrs, Drawing, Group, Ink, Piece, Shade},
};
use scraper::{ElementRef, Html, Node};
use std::collections::HashMap;
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Point, Rect, Shape, Stroke, StrokeOpts, dash, stroke};

const MOST_BYTES: usize = 8_000_000;
const MOST_PIECES: usize = 20_000;
const MOST_DEEP: usize = 60;
const HELP: &str = "Export it again as plain shapes (\"outline text\", \"flatten\", no effects), or use a PNG of it";

type Line<'a> = &'a mut dyn FnMut(&str, &Style) -> (BezPath, f64);

#[derive(Clone)]
enum Dye {
    None,
    Current,
    Own(Color),
    Url(String),
}

#[derive(Clone)]
struct Look {
    fill: Dye,
    stroke: Dye,
    color: Option<Color>,
    width: f64,
    cap: Cap,
    join: Join,
    miter: f64,
    dash: Vec<f64>,
    offset: f64,
    see: (f64, f64),
    even: bool,
    clip_even: bool,
    under: bool,
    size: f64,
    family: Option<String>,
    weight: f32,
    italic: bool,
    spacing: f64,
    anchor: f64,
    drop: bool,
    hidden: bool,
    opacity: f64,
}

impl Look {
    fn first() -> Look {
        Look { fill: Dye::Own(Color::BLACK), stroke: Dye::None, color: None, width: 1.0, cap: Cap::Butt, join: Join::Miter, miter: 4.0, dash: vec![], offset: 0.0, see: (1.0, 1.0), even: false, clip_even: false, under: false, size: 16.0, family: None, weight: 400.0, italic: false, spacing: 0.0, anchor: 0.0, drop: false, hidden: false, opacity: 1.0 }
    }
}

struct Reader<'a> {
    sheet: Sheet,
    ids: HashMap<String, ElementRef<'a>>,
    view: Rect,
    base: Style,
    line: Line<'a>,
    out: Drawing,
    fonts: Vec<(String, String)>,
    notes: Vec<(String, String)>,
    count: usize,
}

pub struct Artwork {
    pub drawing: Drawing,
    pub fonts: Vec<(String, String)>,
    pub notes: Vec<String>,
}

fn tag<'a>(e: ElementRef<'a>) -> &'a str {
    let n = e.value().name();
    n.strip_prefix("svg:").unwrap_or(n)
}

fn four(v: Option<&String>) -> Option<Rect> {
    let n: Vec<f64> = v?.split(|c: char| c == ',' || c.is_whitespace()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    match n[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 && n.iter().all(|v| v.is_finite()) => Some(Rect::new(x, y, x + w, y + h)),
        _ => None,
    }
}

fn length(v: &str, whole: f64, em: f64) -> Result<f64, String> {
    let v = v.trim();
    let units = [("px", 1.0), ("pt", 4.0 / 3.0), ("pc", 16.0), ("mm", 96.0 / 25.4), ("cm", 96.0 / 2.54), ("in", 96.0), ("rem", 16.0), ("em", em), ("%", whole / 100.0)];
    let (n, k) = units.iter().find_map(|(u, k)| v.strip_suffix(u).map(|n| (n, *k))).unwrap_or((v, 1.0));
    n.trim().parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| x * k).ok_or(format!("\"{v}\" is not a number"))
}

fn share(v: &str) -> Result<f64, String> {
    length(v, 1.0, 1.0).map(|x| x.clamp(0.0, 1.0))
}

fn target(v: &str) -> Option<String> {
    let inner = v.trim().strip_prefix("url(")?.split(')').next()?;
    Some(inner.trim_matches(['"', '\'', ' ']).trim_start_matches('#').to_string())
}

fn holes(p: &BezPath) -> bool {
    p.elements().iter().filter(|e| matches!(e, vello_cpu::kurbo::PathEl::MoveTo(_))).count() > 1
}

pub fn plain(data: &[u8]) -> bool {
    open(data, &Style::root(1080.0), &mut |_, _| (BezPath::new(), 0.0)).is_ok()
}

pub fn open(data: &[u8], base: &Style, line: Line) -> Result<Artwork, String> {
    if data.starts_with(&[0x1f, 0x8b]) {
        return Err("is a packed SVG (.svgz). Unpack it and save it as plain .svg".into());
    }
    if data.len() > MOST_BYTES {
        return Err(format!("is {} MB of SVG. Use one under {} MB, or a PNG of it", data.len() / 1_000_000, MOST_BYTES / 1_000_000));
    }
    let text = std::str::from_utf8(data).map_err(|_| "is not UTF-8 text. Save the SVG again as UTF-8")?;
    let dom = Html::parse_document(text.trim_start_matches('\u{feff}'));
    let all = || dom.root_element().descendants().filter_map(ElementRef::wrap);
    let root = all().find(|e| e.value().name() == "svg").ok_or("holds no <svg>")?;
    let mut sheet = Sheet::default();
    for s in all().filter(|e| tag(*e) == "style") {
        css::parse(&s.text().collect::<String>().replace("<![CDATA[", "").replace("]]>", ""), 1, &mut sheet).map_err(|(_, m)| format!("has a <style> that can't be used: {m}"))?;
    }
    if !sheet.keyframes.is_empty() || all().any(|e| tag(e).to_ascii_lowercase().starts_with("animate")) {
        return Err("moves by itself (SVG animation), which can't be drawn from a file. Take the animation out and animate the <img> with CSS, or paste the shapes as inline <svg>".into());
    }
    let mut ids = HashMap::new();
    for e in all() {
        if let Some(id) = e.value().id() {
            ids.entry(id.to_string()).or_insert(e);
        }
    }
    let own: Attrs = root.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let side = |k: &str| own.get(k).filter(|v| !v.contains('%')).and_then(|v| length(v, 1.0, 16.0).ok()).filter(|v| *v > 0.0);
    let (w, h) = (side("width"), side("height"));
    let view = match (four(own.get("viewBox").or(own.get("viewbox"))), w, h) {
        (Some(v), ..) => v,
        (None, Some(w), Some(h)) => Rect::new(0.0, 0.0, w, h),
        _ => return Err("has no size. Give its <svg> a viewBox, like viewBox=\"0 0 200 60\"".into()),
    };
    let (w, h) = match (w, h) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w * view.height() / view.width()),
        (None, Some(h)) => (h * view.width() / view.height(), h),
        _ => (view.width(), view.height()),
    };
    let page = Rect::new(0.0, 0.0, w, h);
    let mut base = base.child();
    base.pen = Default::default();
    let mut r = Reader { sheet, ids, view, base, line, out: Drawing { view: page, pieces: vec![], groups: vec![], shades: vec![], stagger: 0.0, labels: vec![], lets: vec![], ids: vec![], named: vec![], parts: vec![], letters: vec![], photo: true, lives: vec![] }, fonts: vec![], notes: vec![], count: 0 };
    r.walk(root, vector::fit(view, page), &Look::first(), &[], 0, true)?;
    if r.out.pieces.is_empty() {
        return Err("shows nothing: it has no filled or stroked shapes".into());
    }
    let line = |mark: &str| text.find(mark).map_or(String::new(), |i| format!("line {}: ", text[..i].matches('\n').count() + 1));
    let notes = r.notes.iter().map(|(mark, m)| line(mark) + m).collect();
    let fonts = r.fonts.iter().map(|(f, said)| (f.clone(), format!("{}\"{said}\"", line(said)))).collect();
    Ok(Artwork { drawing: r.out, fonts, notes })
}

impl<'a> Reader<'a> {
    fn props(&self, e: ElementRef) -> Result<Attrs, String> {
        let mut out: Attrs = e.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut hits: Vec<_> = self.sheet.rules.iter().enumerate().filter(|(_, r)| r.side.is_none() && r.selector.matches(&e)).collect();
        hits.sort_by_key(|(i, r)| (r.weight, *i));
        let inline = css::decls(e.value().attr("style").unwrap_or(""), 0).map_err(|(_, m)| m)?;
        let mut all: Vec<_> = hits.iter().flat_map(|(_, r)| r.decls.iter()).chain(&inline).collect();
        all.sort_by_key(|d| d.strong);
        for d in all {
            out.insert(d.name.clone(), d.value.clone());
        }
        out.retain(|k, v| v.trim() != "inherit" || k == "id");
        Ok(out)
    }

    fn refuse(&self, a: &Attrs) -> Result<(), String> {
        let on = |k: &str| a.get(k).map(|v| v.trim()).filter(|v| !v.is_empty() && *v != "none" && *v != "normal");
        let what = if on("mix-blend-mode").is_some() {
            "mix-blend-mode"
        } else if ["marker", "marker-start", "marker-mid", "marker-end"].iter().any(|k| on(k).is_some()) {
            "markers (arrow heads on a line)"
        } else if on("vector-effect").is_some() {
            "vector-effect"
        } else if on("transform-origin").is_some_and(|v| v.split_whitespace().any(|x| !matches!(x, "0" | "0px" | "0%"))) && a.contains_key("transform") {
            "transform-origin"
        } else {
            return Ok(());
        };
        Err(format!("uses {what}, which can't be drawn. {HELP}"))
    }

    fn look(&self, a: &Attrs, up: &Look) -> Result<Look, String> {
        let mut l = up.clone();
        l.opacity = 1.0;
        let say = |k: &str, m: String| format!("has {k}=\"{}\": {m}", a.get(k).map_or("", String::as_str));
        let get = |k: &str| a.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
        let dye = |k: &str, old: &Dye| -> Result<Dye, String> {
            Ok(match get(k) {
                None => old.clone(),
                Some("none" | "transparent") => Dye::None,
                Some(v) if v.eq_ignore_ascii_case("currentcolor") => Dye::Current,
                Some("context-fill" | "context-stroke") => return Err(format!("uses {k}=\"context-fill\", which can't be drawn. {HELP}")),
                Some(v) if v.starts_with("url(") => match target(v).filter(|id| self.ids.contains_key(id)) {
                    Some(id) => Dye::Url(id),
                    None => match v.split_once(')').map(|x| x.1.trim()).filter(|x| !x.is_empty()) {
                        Some("none") => Dye::None,
                        Some(c) => Dye::Own(color(c).map_err(|m| say(k, m))?),
                        None => return Err(say(k, "nothing in the file has that id".into())),
                    },
                },
                Some(v) => Dye::Own(color(v).map_err(|m| say(k, m))?),
            })
        };
        (l.fill, l.stroke) = (dye("fill", &up.fill)?, dye("stroke", &up.stroke)?);
        if let Some(v) = get("color").filter(|v| !v.eq_ignore_ascii_case("currentcolor")) {
            l.color = Some(color(v).map_err(|m| say("color", m))?);
        }
        if let Some(v) = get("font-size") {
            l.size = length(v, up.size, up.size).map_err(|m| say("font-size", m))?;
        }
        let across = (self.view.width().powi(2) + self.view.height().powi(2)).sqrt() / 2f64.sqrt();
        let num = |k: &str, to: &mut f64, whole: f64| -> Result<(), String> {
            if let Some(v) = get(k).filter(|v| *v != "normal") {
                *to = length(v, whole, l.size).map_err(|m| say(k, m))?;
            }
            Ok(())
        };
        num("stroke-width", &mut l.width, across)?;
        num("stroke-miterlimit", &mut l.miter, 1.0)?;
        num("stroke-dashoffset", &mut l.offset, across)?;
        num("letter-spacing", &mut l.spacing, l.size)?;
        for (k, to) in [("fill-opacity", &mut l.see.0), ("stroke-opacity", &mut l.see.1), ("opacity", &mut l.opacity)] {
            if let Some(v) = get(k) {
                *to = share(v).map_err(|m| say(k, m))?;
            }
        }
        match get("stroke-dasharray") {
            Some("none") => l.dash.clear(),
            Some(v) => {
                l.dash = v.split([' ', ',']).filter(|x| !x.is_empty()).map(|x| length(x, across, l.size)).collect::<Result<_, _>>().map_err(|m| say("stroke-dasharray", m))?;
                if l.dash.iter().any(|x| *x < 0.0) || l.dash.iter().sum::<f64>() <= 0.0 {
                    l.dash.clear();
                }
                if l.dash.len() % 2 == 1 {
                    l.dash.extend_from_within(..);
                }
            }
            None => {}
        }
        l.cap = match get("stroke-linecap") {
            Some("round") => Cap::Round,
            Some("square") => Cap::Square,
            Some(_) => Cap::Butt,
            None => l.cap,
        };
        l.join = match get("stroke-linejoin") {
            Some("round") => Join::Round,
            Some("bevel") => Join::Bevel,
            Some(_) => Join::Miter,
            None => l.join,
        };
        l.even = get("fill-rule").map_or(l.even, |v| v == "evenodd");
        l.clip_even = get("clip-rule").map_or(l.clip_even, |v| v == "evenodd");
        l.under = get("paint-order").map_or(l.under, |v| v.starts_with("stroke") || v.starts_with("markers stroke"));
        if let Some(v) = get("font-family") {
            l.family = Some(v.to_string());
        }
        l.weight = match get("font-weight") {
            Some("bold" | "bolder") => 700.0,
            Some("normal") => 400.0,
            Some(v) => v.parse().unwrap_or(l.weight),
            None => l.weight,
        };
        l.italic = get("font-style").map_or(l.italic, |v| v == "italic" || v.starts_with("oblique"));
        l.anchor = match get("text-anchor") {
            Some("middle") => 0.5,
            Some("end") => 1.0,
            Some(_) => 0.0,
            None => l.anchor,
        };
        l.drop = get("dominant-baseline").map_or(l.drop, |v| v == "middle" || v == "central");
        l.hidden = get("visibility").map_or(l.hidden, |v| v != "visible");
        Ok(l)
    }

    fn walk(&mut self, e: ElementRef<'a>, at: Affine, up: &Look, clips: &[usize], deep: usize, top: bool) -> Result<(), String> {
        let name = tag(e);
        self.count += 1;
        if deep > MOST_DEEP || self.count > MOST_PIECES || self.out.pieces.len() > MOST_PIECES {
            return Err(format!("is too heavy: more than {MOST_PIECES} shapes, or groups more than {MOST_DEEP} deep. Simplify it, or use a PNG of it"));
        }
        let low = name.to_ascii_lowercase();
        if name.contains(':') || matches!(low.as_str(), "defs" | "metadata" | "title" | "desc" | "style" | "script" | "symbol" | "clippath" | "mask" | "lineargradient" | "radialgradient" | "pattern" | "filter" | "marker" | "view") && !(deep > 0 && low == "symbol" && top) {
            return Ok(());
        }
        let a = self.props(e)?;
        if a.get("display").is_some_and(|v| v.trim() == "none") {
            return Ok(());
        }
        self.refuse(&a)?;
        let own = self.look(&a, up)?;
        let turn = a.get("transform").filter(|v| v.trim() != "none").map_or(Ok(Affine::IDENTITY), |v| vector::transform(v)).map_err(|m| format!("has a transform that can't be read: {m}"))?;
        let mut at = if top && low == "svg" { at } else { at * turn };
        let mut clips = clips.to_vec();
        for k in ["clip-path", "mask"] {
            if let Some(v) = a.get(k).filter(|v| v.trim() != "none" && !v.trim().is_empty()) {
                let path = self.window(v, k, at)?;
                clips.push(self.out.groups.len());
                let area = path.bounding_box();
                self.out.groups.push(Group { style: self.base.clone(), moves: vec![], place: Affine::IDENTITY, area, live: None, name: "clip".into(), clip: Some(path), cuts: vec![], on: None, twin: None, looks: vec![], join: None, mist: None });
            }
        }
        let first = self.out.pieces.len();
        let soft = a.get("filter").map(|v| v.trim()).filter(|v| !v.is_empty() && *v != "none").and_then(|v| self.soften(v, at, own.size));
        let mist = soft.as_ref().map(|_| self.out.groups.len());
        if let Some(k) = mist {
            clips.push(k);
            self.out.groups.push(Group { style: self.base.clone(), moves: vec![], place: Affine::IDENTITY, area: Rect::ZERO, live: None, name: "filter".into(), clip: None, cuts: vec![], on: None, twin: None, looks: vec![], join: None, mist: None });
        }
        let faded = own.opacity * up.opacity;
        let own = Look { opacity: faded, ..own };
        match low.as_str() {
            "svg" | "g" | "a" | "symbol" => {
                if low == "svg" && !top {
                    let n = |k: &str, d: f64, whole: f64| a.get(k).map_or(Ok(d), |v| length(v, whole, own.size));
                    let (x, y) = (n("x", 0.0, self.view.width())?, n("y", 0.0, self.view.height())?);
                    let (w, h) = (n("width", self.view.width(), self.view.width())?, n("height", self.view.height(), self.view.height())?);
                    at *= four(a.get("viewBox")).map_or(Affine::translate((x, y)), |v| vector::fit(v, Rect::new(x, y, x + w, y + h)));
                }
                for c in e.child_elements() {
                    self.walk(c, at, &own, &clips, deep + 1, false)?;
                }
            }
            "switch" => {
                if let Some(c) = e.child_elements().find(|c| !tag(*c).eq_ignore_ascii_case("foreignobject") && c.value().attr("requiredExtensions").is_none()) {
                    self.walk(c, at, &own, &clips, deep + 1, false)?;
                }
            }
            "use" => {
                let id = a.get("href").map_or("", |v| v.trim());
                let t = id.strip_prefix('#').and_then(|id| self.ids.get(id)).copied().ok_or(format!("uses <use href=\"{id}\">, and nothing in the file has that id"))?;
                let n = |k: &str, whole: f64| a.get(k).map(|v| length(v, whole, own.size)).transpose();
                let (x, y) = (n("x", self.view.width())?.unwrap_or(0.0), n("y", self.view.height())?.unwrap_or(0.0));
                let sign = tag(t).eq_ignore_ascii_case("symbol");
                let place = match four(t.value().attr("viewBox").map(str::to_string).as_ref()).filter(|_| sign) {
                    Some(v) => {
                        let (w, h) = (n("width", self.view.width())?.unwrap_or(self.view.width()), n("height", self.view.height())?.unwrap_or(self.view.height()));
                        vector::fit(v, Rect::new(x, y, x + w, y + h))
                    }
                    None => Affine::translate((x, y)),
                };
                self.walk(t, at * place, &own, &clips, deep + 1, sign)?;
            }
            "text" => {
                if !own.hidden {
                    self.words(e, &a, at, &own, &clips)?;
                }
            }
            "image" | "foreignobject" | "textpath" => {
                let what = match low.as_str() {
                    "image" => "a picture inside the SVG (<image>)",
                    "foreignobject" => "<foreignObject> (web page content)",
                    _ => "words along a path (<textPath>)",
                };
                return Err(format!("uses {what}, which can't be drawn. {HELP}"));
            }
            _ => {
                let path = self.shape(&low, &a, own.size)?;
                if !own.hidden && path.elements().len() > 1 {
                    self.put(path, at, &own, &clips, None)?;
                }
            }
        }
        if let (Some(k), Some((read, from, name))) = (mist, soft) {
            let mut made = crate::mist::placed(&read, at);
            let own = self.out.pieces[first..].iter().map(|p| (at.inverse() * p.path.clone()).bounding_box()).reduce(|a, b| a.union(b));
            if let (Some(f), Some(own)) = (from, own) {
                made.region = crate::mist::region(f, self.view, own).map(|p| at * p);
            }
            let clear = self.out.pieces[first..].iter().any(|p| p.opacity.0 < 0.99 || matches!(p.fill, Ink::Own(c) if c.components[3] < 0.99));
            if made.glow.len() > 1 {
                self.note(&name, format!("the {} shadows of {name} are drawn one over the other, so they look a little darker than in the original", made.glow.len()));
            } else if read.under && clear {
                self.note(&name, format!("the shadow of {name} shows through its clear parts, which it does not in the original"));
            }
            self.out.groups[k].mist = Some(made);
        }
        Ok(())
    }

    fn note(&mut self, mark: &str, text: String) {
        if !self.notes.iter().any(|n| n.1 == text) {
            self.notes.push((mark.to_string(), text));
        }
    }

    fn soften(&mut self, v: &str, at: Affine, em: f64) -> Option<(crate::mist::Read, Option<ElementRef<'a>>, String)> {
        let made = match target(v) {
            Some(id) => match self.ids.get(&id).copied().filter(|f| tag(*f).eq_ignore_ascii_case("filter")) {
                Some(f) => crate::mist::read(f).map(|r| (r, Some(f), v.to_string())),
                None => Err("nothing in the file has that id".to_string()),
            },
            None => crate::style::filter(v, &crate::style::Units { em, w: self.view.width(), h: self.view.height() }).map(|(blur, glow)| (crate::mist::Read { blur, glow, under: false }, None, v.to_string())),
        };
        let flat = at.determinant().abs() < 1e-12;
        match made {
            Ok(m) if !flat && (m.0.blur > 0.0 || !m.0.glow.is_empty()) => Some(m),
            Ok(_) => None,
            Err(why) => {
                self.note(v, format!("filter=\"{v}\" can't be drawn ({why}), so this part is shown without it and does not look like the original. For the exact look use a PNG of it"));
                None
            }
        }
    }

    fn shape(&self, name: &str, a: &Attrs, em: f64) -> Result<BezPath, String> {
        let (w, h) = (self.view.width(), self.view.height());
        let mut own = Attrs::new();
        for (keys, whole) in [(&["x", "width", "cx", "rx", "x1", "x2"][..], w), (&["y", "height", "cy", "ry", "y1", "y2"][..], h), (&["r"][..], (w * w + h * h).sqrt() / 2f64.sqrt())] {
            for k in keys {
                if let Some(v) = a.get(*k).filter(|v| v.trim() != "auto" && !v.trim().is_empty()) {
                    own.insert(k.to_string(), length(v, whole, em).map_err(|m| format!("has <{name} {k}>: {m}"))?.to_string());
                }
            }
        }
        if name == "ellipse" {
            for (k, o) in [("rx", "ry"), ("ry", "rx")] {
                if let (None, Some(v)) = (own.get(k), own.get(o).cloned()) {
                    own.insert(k.into(), v);
                }
            }
        }
        match name {
            "path" => BezPath::from_svg(a.get("d").map_or("", |v| v.trim())).map_err(|e| format!("has a path that can't be read: {e}")),
            "polygon" | "polyline" => {
                let v = a.get("points").map_or("", |v| v.trim());
                if v.is_empty() {
                    return Ok(BezPath::new());
                }
                BezPath::from_svg(&format!("M{v}{}", if name == "polygon" { "Z" } else { "" })).map_err(|e| format!("has <{name}> points that can't be read: {e}"))
            }
            "circle" | "ellipse" | "rect" | "line" => {
                let zero = |k: &str| own.get(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) <= 0.0;
                let none = match name {
                    "circle" => zero("r"),
                    "ellipse" => zero("rx") || zero("ry"),
                    "rect" => zero("width") || zero("height"),
                    _ => false,
                };
                if none { Ok(BezPath::new()) } else { vector::shape(name, &own) }
            }
            _ => Err(format!("uses <{name}>, which can't be drawn. {HELP}")),
        }
    }

    fn window(&mut self, v: &str, kind: &str, at: Affine) -> Result<BezPath, String> {
        let soft = kind == "mask";
        let named = target(v).ok_or(format!("uses {kind}=\"{v}\", which can't be drawn. {HELP}"))?;
        let c = self.ids.get(&named).copied().filter(|c| tag(*c).eq_ignore_ascii_case(if soft { "mask" } else { "clippath" })).ok_or(format!("uses {kind}=\"{v}\", and the file has no such {kind}"))?;
        let a = self.props(c)?;
        let part = if soft { "maskContentUnits" } else { "clipPathUnits" };
        if a.get(part).is_some_and(|v| v == "objectBoundingBox") {
            return Err(format!("uses a {kind} with {part}=\"objectBoundingBox\", which can't be drawn. {HELP}"));
        }
        if ["clip-path", "mask"].iter().any(|k| a.get(*k).is_some_and(|v| v != "none")) {
            return Err(format!("uses a {kind} inside another one, which can't be drawn. {HELP}"));
        }
        let turn = a.get("transform").map_or(Ok(Affine::IDENTITY), |t| vector::transform(t)).map_err(|m| format!("has a {kind} transform that can't be read: {m}"))?;
        let any = a.get("mask-type").or(a.get("mask-mode")).is_some_and(|v| v == "alpha");
        let up = Look::first();
        let up = self.look(&a, &up)?;
        let mut out = BezPath::new();
        let mut left: Vec<(ElementRef, Affine, Look, usize)> = c.child_elements().map(|k| (k, at * turn, up.clone(), 0)).collect();
        left.reverse();
        while let Some((k, m, up, deep)) = left.pop() {
            self.count += 1;
            if self.count > MOST_PIECES || deep > MOST_DEEP {
                return Err(format!("is too heavy: more than {MOST_PIECES} shapes. Simplify it, or use a PNG of it"));
            }
            let low = tag(k).to_ascii_lowercase();
            if matches!(low.as_str(), "title" | "desc" | "metadata" | "defs" | "style") || low.contains(':') {
                continue;
            }
            let a = self.props(k)?;
            if a.get("display").is_some_and(|v| v == "none") {
                continue;
            }
            self.refuse(&a)?;
            let see = up.opacity;
            let mut own = self.look(&a, &up)?;
            own.opacity *= see;
            let m = m * a.get("transform").map_or(Ok(Affine::IDENTITY), |t| vector::transform(t)).map_err(|e| format!("has a {kind} transform that can't be read: {e}"))?;
            if ["clip-path", "mask"].iter().any(|k| a.get(*k).is_some_and(|v| v != "none")) {
                return Err(format!("uses a {kind} inside another one, which can't be drawn. {HELP}"));
            }
            if low == "g" {
                left.extend(k.child_elements().collect::<Vec<_>>().into_iter().rev().map(|c| (c, m, own.clone(), deep + 1)));
                continue;
            }
            if low == "use" {
                let id = a.get("href").map_or("", |v| v.trim_start_matches('#'));
                let t = self.ids.get(id).copied().ok_or(format!("uses <use href=\"#{id}\">, and nothing in the file has that id"))?;
                let n = |k: &str, whole: f64| a.get(k).map_or(Ok(0.0), |v| length(v, whole, own.size));
                left.push((t, m * Affine::translate((n("x", self.view.width())?, n("y", self.view.height())?)), own, deep + 1));
                continue;
            }
            if own.hidden {
                continue;
            }
            if soft {
                let full = match &own.fill {
                    Dye::Own(c) => c.components[3] > 0.98 && (any || c.components[..3].iter().all(|v| *v > 0.98)),
                    _ => false,
                };
                if !full || !matches!(own.stroke, Dye::None) || own.see.0 * own.opacity < 0.98 {
                    return Err(format!("uses a mask that fades or is not plain white, which can't be drawn. {HELP}"));
                }
            }
            let p = self.shape(&low, &a, own.size)?;
            if holes(&p) && if soft { own.even } else { own.clip_even } {
                return Err(format!("uses a {kind} with holes (the evenodd rule), which can't be drawn. {HELP}"));
            }
            out.extend((m * p).iter());
        }
        Ok(out)
    }

    fn put(&mut self, path: BezPath, at: Affine, l: &Look, clips: &[usize], word: Option<(String, f64)>) -> Result<(), String> {
        let c = at.as_coeffs();
        let scale = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
        if !(scale.is_finite() && scale > 1e-9) {
            return Ok(());
        }
        let same = (c[0] * c[0] + c[1] * c[1] - c[2] * c[2] - c[3] * c[3]).abs() < 1e-6 * scale * scale && (c[0] * c[2] + c[1] * c[3]).abs() < 1e-6 * scale * scale;
        let area = path.bounding_box();
        let ink = |r: &mut Self, d: &Dye| -> Result<Ink, String> {
            Ok(match d {
                Dye::None => Ink::None,
                Dye::Current => l.color.map_or(Ink::Current, Ink::Own),
                Dye::Own(c) => Ink::Own(*c),
                Dye::Url(id) => r.shade(id, l, area, at)?,
            })
        };
        let fill = ink(self, &l.fill)?;
        let line = if l.width > 0.0 { ink(self, &l.stroke)? } else { Ink::None };
        let blank = Piece { path: BezPath::new(), fill: Ink::None, stroke: Ink::None, width: 1.0, round: false, opacity: (l.see.0 * l.opacity, l.see.1 * l.opacity), groups: clips.to_vec(), level: None, live: None, pen: None, word: None, dash: vec![], even: false, inks: None, slide: None, under: false };
        let simple = same && l.offset == 0.0 && l.join == Join::Round && l.cap != Cap::Square;
        let body = (fill != Ink::None).then(|| Piece { path: at * path.clone(), fill, word, even: l.even, ..blank_like(&blank) });
        let edge = (line != Ink::None).then(|| {
            if simple {
                return Piece { path: at * path.clone(), stroke: line, width: l.width * scale, round: l.cap == Cap::Round, dash: l.dash.iter().map(|d| d * scale).collect(), ..blank_like(&blank) };
            }
            let pen = Stroke::new(l.width).with_caps(l.cap).with_join(l.join).with_miter_limit(l.miter.max(1.0));
            let fine = 0.02 / scale.max(1e-6);
            let made = if l.dash.is_empty() { stroke(path.iter(), &pen, &StrokeOpts::default(), fine) } else { stroke(dash(path.iter(), l.offset, &l.dash), &pen, &StrokeOpts::default(), fine) };
            Piece { path: at * made, fill: line, opacity: (blank.opacity.1, 1.0), ..blank_like(&blank) }
        });
        match (body, edge) {
            (Some(mut b), Some(e)) if simple && !l.under && b.word.is_none() => {
                (b.stroke, b.width, b.round, b.dash) = (e.stroke, e.width, e.round, e.dash);
                self.out.pieces.push(b);
            }
            (b, e) if l.under => self.out.pieces.extend(e.into_iter().chain(b)),
            (b, e) => self.out.pieces.extend(b.into_iter().chain(e)),
        }
        Ok(())
    }

    fn shade(&mut self, id: &str, l: &Look, area: Rect, at: Affine) -> Result<Ink, String> {
        let mut own = Attrs::new();
        let mut stops: Vec<Attrs> = vec![];
        let (mut round, mut next) = (None, Some(id.to_string()));
        for _ in 0..12 {
            let Some(g) = next.take().and_then(|id| self.ids.get(&id).copied()) else { break };
            let kind = match tag(g).to_ascii_lowercase().as_str() {
                "lineargradient" => false,
                "radialgradient" => true,
                "pattern" => return Err(format!("is filled with a <pattern>, which can't be drawn. {HELP}")),
                t => return Err(format!("uses <{t}> as a colour, which can't be drawn. {HELP}")),
            };
            round.get_or_insert(kind);
            for (k, v) in g.value().attrs() {
                if k != "id" && k != "href" {
                    own.entry(k.to_string()).or_insert(v.to_string());
                }
            }
            if stops.is_empty() {
                for s in g.child_elements().filter(|s| tag(*s) == "stop") {
                    let mut a = self.props(s)?;
                    a.remove("style");
                    if a.get("stop-color").is_some_and(|v| v.trim().eq_ignore_ascii_case("currentcolor")) {
                        let c = l.color.unwrap_or(self.base.color).to_rgba8();
                        a.insert("stop-color".into(), format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, c.a as f64 / 255.0));
                    }
                    stops.push(a);
                }
            }
            next = g.value().attrs().find(|a| a.0 == "href").map(|(_, v)| v.trim().trim_start_matches('#').to_string());
        }
        if stops.is_empty() {
            return Ok(Ink::None);
        }
        let free = own.get("gradientUnits").is_some_and(|v| v == "userSpaceOnUse");
        if !free && (area.width() < 1e-9 || area.height() < 1e-9) {
            return Ok(Ink::None);
        }
        let (w, h) = (self.view.width(), self.view.height());
        for (k, whole) in [("x1", w), ("x2", w), ("cx", w), ("fx", w), ("y1", h), ("y2", h), ("cy", h), ("fy", h), ("r", (w * w + h * h).sqrt() / 2f64.sqrt()), ("fr", 1.0)] {
            if let Some(v) = own.get(k).cloned() {
                let v = length(&v, if free { whole } else { 1.0 }, 16.0).map_err(|m| format!("has a gradient with {k}: {m}"))?;
                own.insert(k.into(), v.to_string());
            }
        }
        if free {
            for (k, v) in [("x2", w), ("cx", w / 2.0), ("cy", h / 2.0), ("r", (w * w + h * h).sqrt() / 8f64.sqrt())] {
                own.entry(k.into()).or_insert(v.to_string());
            }
        }
        let made = vector::shade(round == Some(true), &own, &stops).map_err(|m| format!("has a gradient that can't be used: {m}"))?;
        let mut gradient = made.gradient;
        let n = |k: &str| own.get(k).and_then(|v| v.parse::<f64>().ok());
        if round == Some(true) && (n("fx").is_some() || n("fy").is_some() || n("fr").is_some()) {
            let (cx, cy, r) = (n("cx").unwrap_or(0.5), n("cy").unwrap_or(0.5), n("r").unwrap_or(0.5).max(0.001));
            let mut f = Point::new(n("fx").unwrap_or(cx), n("fy").unwrap_or(cy)) - Point::new(cx, cy);
            if f.hypot() > r * 0.99 {
                f = f * (r * 0.99 / f.hypot());
            }
            gradient.kind = vello_cpu::peniko::Gradient::new_two_point_radial((cx + f.x, cy + f.y), n("fr").unwrap_or(0.0).max(0.0) as f32, (cx, cy), r as f32).kind;
        }
        gradient.extend = match own.get("spreadMethod").map(|v| v.trim()) {
            Some("reflect") => vello_cpu::peniko::Extend::Reflect,
            Some("repeat") => vello_cpu::peniko::Extend::Repeat,
            _ => vello_cpu::peniko::Extend::Pad,
        };
        let place = at * Shade { gradient: gradient.clone(), place: made.place, fits: !free }.over(area);
        self.out.shades.push(Shade { gradient, place, fits: false });
        Ok(Ink::Shade(self.out.shades.len() - 1))
    }

    fn words(&mut self, e: ElementRef<'a>, a: &Attrs, at: Affine, l: &Look, clips: &[usize]) -> Result<(), String> {
        let (w, h) = (self.view.width(), self.view.height());
        let mut pen = Point::ZERO;
        let mut lines: Vec<(Vec<(String, Look)>, Point)> = vec![];
        let mut left: Vec<(ego_tree::NodeRef<'a, Node>, Look)> = e.children().rev().map(|c| (c, l.clone())).collect();
        let jump = |a: &Attrs, l: &Look, pen: &mut Point| -> Result<bool, String> {
            let mut moved = false;
            for (k, whole, add) in [("x", w, false), ("y", h, false), ("dx", w, true), ("dy", h, true)] {
                let Some(v) = a.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) else { continue };
                if v.split([' ', ',']).filter(|x| !x.is_empty()).count() > 1 {
                    return Err(format!("places the letters of a <text> one by one ({k}=\"{v}\"), which can't be drawn. {HELP}"));
                }
                let n = length(v, whole, l.size).map_err(|m| format!("has <text {k}>: {m}"))?;
                let to = if k.ends_with('x') { &mut pen.x } else { &mut pen.y };
                *to = if add { *to + n } else { n };
                moved |= n != 0.0 || !add;
            }
            Ok(moved)
        };
        jump(a, l, &mut pen)?;
        lines.push((vec![], pen));
        let mut start = pen;
        while let Some((c, up)) = left.pop() {
            self.count += 1;
            if self.count > MOST_PIECES {
                return Err("has too many words. Use a PNG of it".into());
            }
            if let Node::Text(t) = c.value() {
                if let Some(l) = lines.last_mut() {
                    l.0.push((t.to_string(), up));
                }
                continue;
            }
            let Some(k) = ElementRef::wrap(c) else { continue };
            match tag(k).to_ascii_lowercase().as_str() {
                "tspan" | "a" => {
                    let a = self.props(k)?;
                    self.refuse(&a)?;
                    if a.get("display").is_some_and(|v| v == "none") {
                        continue;
                    }
                    let mut own = self.look(&a, &up)?;
                    own.opacity *= up.opacity;
                    if jump(&a, &own, &mut start)? {
                        lines.push((vec![], start));
                    }
                    left.extend(k.children().rev().map(|c| (c, own.clone())));
                }
                "title" | "desc" => {}
                "textpath" => return Err(format!("uses words along a path (<textPath>), which can't be drawn. {HELP}")),
                t => return Err(format!("uses <{t}> inside <text>, which can't be drawn. {HELP}")),
            }
        }
        for (runs, from) in lines {
            let mut made: Vec<(BezPath, Look, String, f64)> = vec![];
            let (mut x, mut gap) = (0.0, false);
            let anchor = runs.first().map_or(l.anchor, |r| r.1.anchor);
            for (text, look) in runs {
                let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if words.is_empty() {
                    gap |= !text.is_empty();
                    continue;
                }
                let mut st = self.base.clone();
                (st.size, st.weight, st.italic, st.spacing) = (100.0, look.weight, look.italic, (look.spacing / look.size.max(1e-6) * 100.0) as f32);
                (st.nowrap, st.align, st.case) = (true, crate::style::Align::Start, 0);
                if let Some(f) = &look.family {
                    st.family = format!("{f}, Inter");
                    if !self.fonts.iter().any(|x| x.0 == *f) {
                        self.fonts.push((f.clone(), words.clone()));
                    }
                }
                let k = look.size / 100.0;
                if (gap || text.starts_with(char::is_whitespace)) && !made.is_empty() {
                    x += ((self.line)("0 0", &st).1 - 2.0 * (self.line)("0", &st).1) * k;
                }
                let (path, wide) = (self.line)(&words, &st);
                let down = if look.drop { 35.0 * k } else { 0.0 };
                made.push((Affine::translate((x, down)) * Affine::scale(k) * path, look, words, k));
                x += wide * k;
                gap = text.ends_with(char::is_whitespace);
            }
            let c = at.as_coeffs();
            let scale = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
            for (path, look, words, _) in made {
                let said = Some((words, look.size * scale));
                if !look.hidden {
                    self.put(Affine::translate((from.x - x * anchor, from.y)) * path, at, &look, clips, said)?;
                }
            }
        }
        Ok(())
    }
}

fn blank_like(p: &Piece) -> Piece {
    Piece { path: BezPath::new(), fill: Ink::None, stroke: Ink::None, width: p.width, round: false, opacity: p.opacity, groups: p.groups.clone(), level: None, live: None, pen: None, word: None, dash: vec![], even: false, inks: None, slide: None, under: false }
}
