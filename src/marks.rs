use crate::{
    draw::{self, Op, Paint, Shape2, Shot},
    film::{Film, Glyphs, Kind, Loader, Problem, attr_seconds},
    sound,
    spot::{self, Line, Spot, Want, find, through, unit},
    style::{Color, Ease, Fill, seconds},
    vector::trim,
};
use scraper::ElementRef;
use vello_cpu::{
    color::AlphaColor,
    kurbo::{Affine, BezPath, Cap, Circle, Join, Point, Rect, RoundedRect, Shape, Stroke, Vec2},
};

pub const TAG: &str = "pf-mark";
pub const WRAP: &str = "data-mark";
pub const LOOKS: [&str; 11] = ["ring", "box", "underline", "highlight", "arrow", "bracket", "label", "spotlight", "magnifier", "pointer", "tap"];
const KEYS: [&str; 17] = ["on", "look", "at", "until", "time", "hand", "label", "room", "color", "side", "zoom", "dim", "size", "width", "id", "class", WRAP];
const LINE: f64 = 7.0;
const LEAVE: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Ring,
    Box,
    Underline,
    Highlight,
    Arrow,
    Bracket,
    Label,
    Spotlight,
    Magnifier,
    Pointer,
    Tap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Time(f64),
    Arrive,
    Thing(String, Vec<Want>, bool),
}

#[derive(Clone)]
pub struct Tag {
    pub words: String,
    glyphs: Vec<Glyphs>,
    size: (f64, f64),
}

#[derive(Clone)]
pub struct Mark {
    pub on: String,
    pub name: String,
    pub look: Look,
    pub wants: Vec<Want>,
    among: Vec<Want>,
    pub when: When,
    pub at: f64,
    pub until: f64,
    pub time: f64,
    pub hand: bool,
    pub label: Option<Tag>,
    room: Option<f64>,
    given: Option<Color>,
    accent: Option<Color>,
    text: Color,
    pub color: Color,
    ink: Color,
    pub side: Option<(i8, i8)>,
    zoom: Option<f64>,
    dim: f64,
    pen: Option<f64>,
    wide: f64,
    gaps: Vec<[f64; 4]>,
    scale: f64,
    em: f64,
    way: (f64, f64),
    slide: f64,
    far: f64,
    case: bool,
    seed: u64,
    fixed: bool,
}

#[derive(Clone)]
pub struct Drawn {
    pub mark: usize,
    pub alpha: f64,
    pub done: f64,
    pub target: Rect,
    pub inner: Rect,
    pub lines: Vec<(BezPath, f64)>,
    pub tag: Option<Rect>,
    pub tip: Option<Point>,
}

pub fn expand(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    let mut n = 0;
    while let Some(i) = rest.find("<mark") {
        let next = rest[i + 5..].chars().next().unwrap_or('>');
        let Some(end) = crate::parts::tag_end(&rest[i..]).map(|e| i + e).filter(|_| next.is_whitespace() || next == '>') else {
            out += &rest[..i + 5];
            rest = &rest[i + 5..];
            continue;
        };
        let attrs = &rest[i + 5..end];
        let own = crate::parts::attrs(attrs);
        let close = rest[end..].find("</mark>").map(|c| end + c);
        let (Some(close), true) = (close, own.contains_key("on") || own.contains_key("look")) else {
            out += &rest[..=end];
            rest = &rest[end + 1..];
            continue;
        };
        let inner = &rest[end + 1..close];
        out += &rest[..i];
        if own.contains_key("on") {
            out += &format!("<{TAG}{attrs}>{inner}</{TAG}>");
        } else {
            n += 1;
            out += &format!("<{TAG}{attrs} {WRAP}=\"{n}\"></{TAG}><span {WRAP}=\"{n}\">{}</span>", expand(inner));
        }
        rest = &rest[close + 7..];
    }
    out + rest
}

fn ids(l: &Loader) -> String {
    let mut all: Vec<String> = l.named.iter().filter(|n| n.1 > 0 && n.0.starts_with('#')).map(|n| n.0.clone()).collect();
    for n in &l.nodes {
        match &n.kind {
            Kind::Drawing(d) => all.extend(d.parts.iter().filter(|p| p.0.starts_with('#')).map(|p| p.0.clone())),
            Kind::Clip(c) => all.extend(c.spots.iter().flat_map(|s| s.names.iter().filter(|n| n.1).map(|n| n.0.clone()))),
            _ => {}
        }
    }
    all.dedup();
    all.truncate(12);
    if all.is_empty() { String::new() } else { format!(". Known here: {}", all.join(", ")) }
}

fn texts(l: &Loader) -> String {
    let mut all: Vec<String> = vec![];
    for n in &l.nodes {
        match &n.kind {
            Kind::Text(x) => all.push(format!("\"{}\"", crate::film::short(&x.words))),
            Kind::Drawing(d) => all.extend(d.pieces.iter().filter_map(|p| p.word.as_ref()).map(|w| format!("\"{}\"", crate::film::short(&w.0)))),
            _ => {}
        }
    }
    all.truncate(8);
    if all.is_empty() { "This scene has no words".into() } else { format!("Its lines are {}", all.join(", ")) }
}

fn below(l: &Loader, top: usize) -> Vec<usize> {
    (0..l.nodes.len()).filter(|i| *i == top || l.nodes[*i].parents.contains(&top)).collect()
}

fn rows(l: &Loader, top: usize, down: bool) -> Vec<Vec<usize>> {
    let mut at = top;
    while l.nodes[at].kids.len() == 1 && !l.nodes[l.nodes[at].kids[0]].kids.is_empty() {
        at = l.nodes[at].kids[0];
    }
    let mut kids: Vec<usize> = l.nodes[at].kids.iter().copied().filter(|k| l.nodes[*k].rect.area() > 1.0).collect();
    let span = |k: usize| { let r = l.nodes[k].rect; if down { (r.y0, r.y1) } else { (r.x0, r.x1) } };
    kids.sort_by(|a, b| span(*a).0.total_cmp(&span(*b).0));
    let mut out: Vec<(f64, f64, Vec<usize>)> = vec![];
    for k in kids {
        let (a, b) = span(k);
        match out.last_mut() {
            Some(r) if a < r.1 - (b - a).min(r.1 - r.0) * 0.5 => {
                r.1 = r.1.max(b);
                r.2.push(k);
            }
            _ => out.push((a, b, vec![k])),
        }
    }
    out.into_iter().map(|r| r.2).collect()
}

fn count(s: &str) -> Option<(&str, usize)> {
    let mut p = s.split_whitespace();
    let (word, n) = (p.next()?, p.next());
    match n {
        None => Some((word, 1)),
        Some(n) if p.next().is_none() => n.parse().ok().filter(|n| *n > 0).map(|n| (word, n)),
        _ => None,
    }
}

fn holder(l: &Loader, name: &str, used: &[(usize, usize)]) -> Option<(usize, (spot::End, spot::End), usize)> {
    let own = || l.wrapped.iter().filter(|w| w.0 == name && w.2.len() > w.1);
    let inside = |i: usize, w: &(String, usize, String, usize)| match &l.nodes.get(i)?.kind {
        Kind::Text(x) if x.words.starts_with(&w.2) && !used.contains(&(i, w.1)) => Some((i, spot::ends(x, (w.1, w.2.len())), w.1)),
        _ => None,
    };
    own().find_map(|w| inside(w.3, w)).or_else(|| own().next().and_then(|w| (0..l.nodes.len()).find_map(|i| inside(i, w))))
}

fn namesakes(l: &Loader, spec: &str) -> Vec<Want> {
    let spec = spec.trim();
    let quoted = spec.ends_with(['\'', '"', '\u{2019}', '\u{201d}']);
    if !quoted && spec.starts_with(['#', '.']) {
        return vec![];
    }
    let words = if quoted { spec.to_string() } else { format!("'{spec}'") };
    (1..=40).map_while(|n| target(l, &format!("{words} {n}")).ok()).flatten().collect()
}

pub fn target(l: &Loader, spec: &str) -> Result<Vec<Want>, String> {
    let spec = spec.trim();
    let mut rest = spec;
    let mut tops: Vec<Want> = vec![];
    let world = l.nodes.iter().position(|n| matches!(&n.kind, Kind::Clip(c) if c.spots.is_some() || crate::clear::waits(c.tag)));
    let mut chosen = false;
    while rest.starts_with(['#', '.']) && !rest.starts_with(". ") {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let name = &rest[..end];
        rest = rest[end..].trim_start();
        chosen = true;
        let mut found: Vec<Want> = l.named.iter().filter(|n| n.0 == name).map(|n| Want::Node(n.1)).collect();
        if found.len() > 1 {
            found.retain(|w| w.node() != 0);
        }
        for (i, n) in l.nodes.iter().enumerate() {
            if let Kind::Drawing(d) = &n.kind {
                found.extend(d.parts.iter().filter(|p| p.0 == name).map(|p| Want::Pieces(i, p.1, p.2)));
            }
        }
        if found.is_empty() {
            found.extend(holder(l, name, &[]).map(|(i, (a, b), _)| Want::Words(i, a, b)));
        }
        if found.is_empty() {
            match world {
                Some(w) if name.starts_with('#') => found.push(Want::Prop(w, name.to_string())),
                _ => return Err(format!("nothing in this scene is called {name}{}", ids(l))),
            }
        }
        tops.extend(found);
    }
    if rest.is_empty() {
        return if chosen { Ok(tops) } else { Err("it needs a target, like on=\"#price\", on=\"'10 minutes'\" or on=\"#photo 60% 30% 12% 8%\"".into()) };
    }
    let first = rest.chars().next().unwrap_or(' ');
    let quote = matches!(first, '\'' | '"' | '\u{2018}' | '\u{201c}');
    if chosen && !quote {
        let shares: Vec<f64> = rest.split_whitespace().filter_map(|v| v.strip_suffix('%').and_then(|v| v.parse::<f64>().ok())).map(|v| v / 100.0).collect();
        let whole = shares.len() == rest.split_whitespace().count();
        if whole && (shares.len() == 2 || shares.len() == 4) {
            let [Want::Node(n)] = tops[..] else { return Err("a place in % needs one picture or video, like on=\"#photo 60% 30% 12% 8%\"".into()) };
            if spot::size(&l.nodes[n]).is_none() {
                return Err(format!("a place in % works on an <img> or a <video>. {} is none", l.nodes[n].label));
            }
            let (x, y) = (shares[0], shares[1]);
            let (w, h) = if shares.len() == 4 { (shares[2], shares[3]) } else { (0.0, 0.0) };
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) || x + w > 1.001 || y + h > 1.001 || w < 0.0 || h < 0.0 {
                return Err("the four numbers are left, top, width and height in % of the picture, and must stay inside it".into());
            }
            let (x, y, w, h) = if shares.len() == 4 { (x, y, w, h) } else { ((x - 0.02).max(0.0), (y - 0.02).max(0.0), 0.04, 0.04) };
            return Ok(vec![Want::Share(n, [x, y, w, h])]);
        }
        let Some((word, n)) = count(rest) else { return Err(format!("\"{rest}\" after the name is not understood. Use 'words', row 2, column 2, line 2, number, or 60% 30% 12% 8%")) };
        let node = |w: &Want| if let Want::Node(n) = w { Some(*n) } else { None };
        match word {
            "row" | "column" => {
                let Some(top) = tops.first().and_then(node) else { return Err(format!("{word} needs an element with parts below it")) };
                let all = rows(l, top, word == "row");
                return all.get(n - 1).map(|r| r.iter().map(|k| Want::Node(*k)).collect()).ok_or(format!("{} has {} {word}s, so {word} {n} is not there", l.nodes[top].label, all.len()));
            }
            "line" | "number" => {
                let mut all = vec![];
                for i in tops.iter().filter_map(node).flat_map(|t| below(l, t)) {
                    let Kind::Text(x) = &l.nodes[i].kind else {
                        if let (Kind::Drawing(d), "number") = (&l.nodes[i].kind, word) {
                            for (k, w) in d.pieces.iter().enumerate().filter_map(|(k, p)| p.word.as_ref().map(|w| (k, w))) {
                                all.extend(spot::numbers(&w.0).into_iter().map(|p| Want::Letters(i, k, (p.0 as u32, p.1 as u32))));
                            }
                        }
                        continue;
                    };
                    if word == "line" {
                        all.extend((0..x.glyphs.iter().map(|g| g.row + 1).max().unwrap_or(0)).map(|r| Want::Row(i, r)));
                    } else {
                        all.extend(spot::numbers(&x.words).into_iter().map(|p| spot::ends(x, p)).map(|(a, b)| Want::Words(i, a, b)));
                    }
                }
                return all.get(n - 1).cloned().map(|w| vec![w]).ok_or(format!("there {} {} {word}{} in it, so {word} {n} is not there", if all.len() == 1 { "is" } else { "are" }, all.len(), if all.len() == 1 { "" } else { "s" }));
            }
            _ => return Err(format!("\"{rest}\" after the name is not understood. Use 'words', row 2, column 2, line 2, number, or 60% 30% 12% 8%")),
        }
    }
    let (phrase, nth) = if quote {
        let last = rest.rfind(['\'', '"', '\u{2019}', '\u{201d}']).filter(|e| *e > 0).ok_or("the words need a quote at both ends, like on=\"'10 minutes'\"")?;
        let tail = rest[last..].trim_start_matches(['\'', '"', '\u{2019}', '\u{201d}']).trim();
        let nth = if tail.is_empty() { 1 } else { tail.parse::<usize>().ok().filter(|n| *n > 0).ok_or(format!("\"{tail}\" after the words is not understood. A number picks one of several: on=\"'free' 2\""))? };
        (&rest[first.len_utf8()..last], nth)
    } else {
        (rest, 1)
    };
    let mut all = vec![];
    if chosen {
        for t in &tops {
            match t {
                Want::Node(n) => below(l, *n).into_iter().for_each(|i| all.extend(spot::said(&l.nodes[i], i, phrase))),
                Want::Pieces(n, a, b) => all.extend(spot::said(&l.nodes[*n], *n, phrase).into_iter().filter(|w| matches!(w, Want::Letters(_, p, _) if (*a..*b).contains(p)))),
                _ => {}
            }
        }
    } else {
        l.nodes.iter().enumerate().for_each(|(i, n)| all.extend(spot::said(n, i, phrase)));
    }
    if all.is_empty() {
        return Err(format!("the words \"{phrase}\" are not in {}. {}", if chosen { "it" } else { "one line of text here" }, texts(l)));
    }
    all.get(nth - 1).cloned().map(|w| vec![w]).ok_or(format!("the words \"{phrase}\" are there {} time{}, so number {nth} is missing", all.len(), if all.len() == 1 { "" } else { "s" }))
}

fn attached(l: &Loader, w: Want) -> Want {
    if let Want::Said(n, all) = w {
        let longer = |(id, a, b): (u32, u32, u32)| (id, a, l.nodes[n].texts().find(|x| crate::film::hash(x.words.as_bytes()) as u32 == id).map_or(b, |x| b + tail(&x.words, b as usize)));
        return Want::Said(n, all.into_iter().map(longer).collect());
    }
    let Want::Words(n, a, spot::End::Front(b)) = w else { return w };
    let Kind::Text(x) = &l.nodes[n].kind else { return w };
    Want::Words(n, a, spot::End::Front(b + tail(&x.words, b as usize)))
}

fn tail(words: &str, b: usize) -> u32 {
    let more: usize = words[b..].chars().take_while(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '\u{2026}' | ')' | '\u{201d}' | '\u{2019}' | '"' | '%' | '\u{060c}' | '\u{061f}' | '。' | '，' | '、' | '！' | '？' | '」' | '』' | '）')).map(char::len_utf8).sum();
    let free = more > 0 && words[b + more..].chars().next().is_none_or(|c| c.is_whitespace() || crate::lang::close_script(c));
    if free { more as u32 } else { 0 }
}

pub fn read(l: &mut Loader, e: ElementRef, scene: &str, dur: f64) -> Vec<Mark> {
    let mut out: Vec<Mark> = vec![];
    let mut used: Vec<(usize, usize)> = vec![];
    let side = l.w.min(l.h);
    for c in e.descendants().filter_map(ElementRef::wrap).filter(|c| c.value().name() == TAG) {
        let v = c.value();
        let get = |k: &str| v.attr(k).map(str::trim);
        let place = format!("{scene} mark on=\"{}\"", get("on").unwrap_or("its words"));
        let look = get("look").unwrap_or("ring");
        let bad = |l: &mut Loader, m: String| l.fail("mark", &place, m);
        for (k, _) in v.attrs().filter(|a| !KEYS.contains(&a.0) && !a.0.starts_with("data-")) {
            bad(l, format!("{k} is not known on <mark>. Use on, look, at, until, time, hand, label, room, color, side, zoom, dim, size and width"));
        }
        let Some(kind) = LOOKS.iter().position(|x| *x == look) else {
            bad(l, format!("look=\"{look}\" is not known. Use {}", LOOKS.join(", ")));
            continue;
        };
        let look = [Look::Ring, Look::Box, Look::Underline, Look::Highlight, Look::Arrow, Look::Bracket, Look::Label, Look::Spotlight, Look::Magnifier, Look::Pointer, Look::Tap][kind];
        let (on, wants) = if let Some(n) = get(WRAP) {
            let Some((_, from, said, _)) = l.wrapped.iter().find(|w| w.0 == n).cloned() else { continue };
            let Some((i, (a, b), from)) = holder(l, n, &used).filter(|_| said.len() > from) else {
                bad(l, "a <mark look> around words must sit inside a line of text. For an element write <mark on=\"#id\"/>".into());
                continue;
            };
            used.push((i, from));
            (format!("'{}'", said[from..].trim()), vec![Want::Words(i, a, b)])
        } else {
            let spec = get("on").unwrap_or("");
            match target(l, spec) {
                Ok(w) => (spec.to_string(), w),
                Err(m) => {
                    let spoken = crate::lang::NOW.with_borrow(Option::is_some) && spec.contains(['\'', '\u{2018}']);
                    bad(l, if spoken { format!("{m}. The words differ in each language: write on=\"#id\" or on=\"#id number\", or give the words a row of their own, on=\"'{{{{key|words}}}}'\"") } else { m });
                    continue;
                }
            }
        };
        let moment = |l: &Loader, k: &str| -> Result<Option<When>, String> {
            let Some(v) = get(k) else { return Ok(None) };
            if let Ok(t) = v.parse::<f64>().map_err(|_| ()).or_else(|_| seconds(v).map_err(|_| ())) {
                return Ok(Some(When::Time(t)));
            }
            if v.starts_with(['#', '.']) {
                let (who, starts) = v.strip_suffix(" starts").map_or((v.strip_suffix(" stops").unwrap_or(v), false), |x| (x, true));
                return Ok(Some(When::Thing(who.into(), target(l, who)?, starts)));
            }
            sound::find(&l.said, v).map(|t| Some(When::Time((t - 0.1).max(0.0)))).ok_or(format!("{k}=\"{v}\" is not a time like {k}=\"2s\", not a movement like {k}=\"#card stops\", and the voice in this scene never says it"))
        };
        let (when, until) = match (moment(l, "at"), moment(l, "until")) {
            (Ok(a), Ok(b)) => (a.unwrap_or(When::Arrive), b),
            (Err(m), _) | (_, Err(m)) => {
                bad(l, m);
                continue;
            }
        };
        let number = |l: &mut Loader, k: &str, (low, high): (f64, f64), say: &str| -> Option<f64> {
            let v = get(k)?;
            let n = v.trim_end_matches("px").parse::<f64>().ok().filter(|n| (low..=high).contains(n));
            if n.is_none() {
                l.fail("mark", &place, format!("{k}=\"{v}\" is not right. {say}"));
            }
            n
        };
        let time = match attr_seconds(c, "time") {
            Ok(t) => t,
            Err(m) => {
                bad(l, m);
                None
            }
        };
        let room = number(l, "room", (-20.0, 400.0), "It is the space between target and mark in px, like room=\"14px\"");
        let zoom = number(l, "zoom", (1.05, 6.0), "It is how much larger the magnifier shows it, from 1.05 to 6");
        let dim = number(l, "dim", (0.05, 0.95), "It is how dark the rest gets, from 0.05 to 0.95").unwrap_or(0.62);
        let pen = number(l, "width", (1.0, 60.0), "It is how thick the line is in px");
        let size = number(l, "size", (10.0, 200.0), "It is the size of the letters of the label in px").unwrap_or((side * 0.036).round());
        let given = get("color").and_then(|v| l.colour(v).map_err(|m| l.fail("mark", &place, format!("color: {m}"))).ok());
        let side = match get("side") {
            None => None,
            Some(s) => {
                let one = |w: &str| match w { "left" => Some((-1, 0)), "right" => Some((1, 0)), "top" | "above" | "up" => Some((0, -1)), "bottom" | "below" | "down" => Some((0, 1)), _ => None };
                let all: Option<Vec<(i8, i8)>> = s.split(['-', ' ']).map(one).collect();
                let sum = all.map(|a| a.iter().fold((0, 0), |p, q| (p.0 + q.0, p.1 + q.1))).filter(|s| *s != (0, 0) && s.0.abs() < 2 && s.1.abs() < 2);
                if sum.is_none() {
                    bad(l, format!("side=\"{s}\" is not a side. Use left, right, top, bottom, or two of them like top-left. Left out, the free side is found"));
                }
                sum
            }
        };
        let own = c.text().collect::<String>();
        let words = get("label").map(str::to_string).or(Some(own)).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty());
        if look == Look::Label && words.is_none() {
            bad(l, "a label needs words: <mark on=\"#price\" look=\"label\" label=\"with tax\"/>".into());
            continue;
        }
        let label = words.map(|w| {
            let (glyphs, r) = l.lettered(&w, size, l.w * if l.w > l.h { 0.26 } else { 0.42 });
            Tag { words: w, glyphs, size: (r.width(), r.height()) }
        });
        let accent = l.colour("var(--accent)").ok();
        let text = l.nodes.first().map_or(Color::BLACK, |n| n.style.color);
        let name = format!("{} on {on}", LOOKS[kind]);
        let usual = match look { Look::Highlight | Look::Underline => 0.45, Look::Pointer => 0.7, Look::Tap => 0.4, Look::Spotlight | Look::Magnifier => 0.5, _ => 0.6 };
        let stop = match &until { Some(When::Time(t)) => *t, _ => dur + 9.0 };
        let seed = crate::film::hash(name.as_bytes()) ^ out.len() as u64;
        let wants = if matches!(look, Look::Ring | Look::Box | Look::Spotlight | Look::Magnifier) { wants.into_iter().map(|w| attached(l, w)).collect() } else { wants };
        let among = if get(WRAP).is_some() || when == When::Arrive { vec![] } else { namesakes(l, &on) };
        let among = if among.len() < 2 { vec![] } else if matches!(look, Look::Ring | Look::Box | Look::Spotlight | Look::Magnifier) { among.into_iter().map(|w| attached(l, w)).collect() } else { among };
        out.push(Mark { on, name, look, wants, among, when, at: 0.0, until: stop, time: time.unwrap_or(usual), hand: v.attr("hand").is_some_and(|h| h != "off" && h != "no"), label, room, given, accent, text, color: Color::BLACK, ink: Color::WHITE, side, zoom, dim, pen, wide: LINE, gaps: vec![], scale: 1.0, em: 0.0, way: (0.0, -1.0), slide: 0.0, far: 0.0, case: false, seed, fixed: false });
        if let (Some(m), Some(w)) = (out.last_mut(), until) {
            if !matches!(w, When::Time(_)) {
                m.until = -1.0;
                m.fixed = true;
                l.later.push((scene.to_string(), out.len() - 1, w));
            }
        }
    }
    out
}

pub fn lum(c: Color) -> f64 {
    let f = |v: f32| { let v = v as f64; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(c.components[0]) + 0.7152 * f(c.components[1]) + 0.0722 * f(c.components[2])
}

fn apart(a: Color, b: Color) -> f64 {
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

struct Track {
    t: f64,
    seen: f64,
    r: Rect,
}

fn track(film: &Film, k: usize, shots: &[(f64, Shot)], wants: &[Want]) -> Vec<Track> {
    shots.iter().filter_map(|(t, s)| find(film, k, s, (0, 0), wants).map(|p| Track { t: *t, seen: p.seen(), r: p.shown() })).filter(|x| x.seen > 0.01).collect()
}

fn arrives(all: &[Track], side: f64) -> Option<f64> {
    let top = all.iter().map(|x| x.seen).fold(0.0, f64::max);
    let near = |a: &Track, b: &Track| (a.r.center() - b.r.center()).hypot() < side * 0.004 && (a.r.width() - b.r.width()).abs() < a.r.width().max(20.0) * 0.012;
    let full = |x: &Track| x.seen > top * 0.93;
    let calm = (0..all.len()).find(|i| full(&all[*i]) && (1..=3).all(|n| all.get(i + n).is_none_or(|x| near(&all[*i], x) && full(x))));
    calm.or_else(|| all.iter().position(full)).map(|i| all[i].t)
}

fn starts(all: &[Track], side: f64) -> Option<f64> {
    let first = all.first()?;
    if first.t > 0.12 {
        return Some(first.t);
    }
    all.windows(2).find(|w| (w[0].r.center() - w[1].r.center()).hypot() > side * 0.004 || (w[0].r.width() - w[1].r.width()).abs() > w[0].r.width().max(20.0) * 0.012).map(|w| w[0].t).or(Some(first.t))
}

fn words_near(shot: &Shot, s: &Spot) -> Vec<Rect> {
    let mut out = vec![];
    let mut tilts: Vec<Option<[f64; 9]>> = vec![];
    let turn = Affine::rotate(-s.turn);
    let own: Vec<Rect> = s.lines.iter().map(|l| l.ink.inflate(0.6, 0.6)).collect();
    let mut layers: Vec<f64> = vec![];
    for op in &shot.ops {
        match op {
            Op::Pop => {
                tilts.pop();
                layers.pop();
            }
            Op::Tilt(m) => {
                tilts.push(Some(*m));
                layers.push(1.0);
            }
            Op::Layer(o) => {
                tilts.push(None);
                layers.push(*o as f64);
            }
            Op::Frost(..) => {}
            Op::Draw(Shape2::Glyphs(g), _, m, a) if *a as f64 * layers.iter().product::<f64>() > 0.15 && tilts.iter().flatten().eq(s.tilts.iter()) => {
                let go = turn * *m;
                out.extend((0..g.glyphs.len()).filter_map(|i| spot::letter_box(g, i, go)).filter(|r| !own.iter().any(|o| o.contains(r.center()) && o.intersect(*r).area() > r.area() * 0.8)));
            }
            Op::Draw(..) => {}
            _ => {
                tilts.push(None);
                layers.push(1.0);
            }
        }
    }
    if s.tilts.is_empty() {
        out.extend(shot.facts.iter().flat_map(|f| f.words.iter().filter(|w| w.3 > 0.15).map(|w| (turn * w.1.to_path(0.1)).bounding_box())).filter(|r| !own.iter().any(|o| o.intersect(*r).area() > 0.0 && r.intersect(*o).area() > o.area() * 0.8)));
    }
    out
}

fn clear(r: Rect, others: &[Rect]) -> [f64; 4] {
    let mut out = [f64::MAX; 4];
    let (slack_x, slack_y) = (r.height() * 0.3, r.height() * 0.12);
    for o in others {
        if o.y1 > r.y0 - slack_y && o.y0 < r.y1 + slack_y {
            if o.center().x < r.x0 {
                out[0] = out[0].min(r.x0 - o.x1);
            } else if o.center().x > r.x1 {
                out[2] = out[2].min(o.x0 - r.x1);
            }
        }
        if o.x1 > r.x0 - slack_x && o.x0 < r.x1 + slack_x {
            if o.center().y < r.y0 {
                out[1] = out[1].min(r.y0 - o.y1);
            } else if o.center().y > r.y1 {
                out[3] = out[3].min(o.y0 - r.y1);
            }
        }
    }
    out.map(|v| v.max(0.0))
}

fn ground(film: &Film, k: usize, shot: &Shot, s: &Spot) -> (Option<Color>, bool) {
    let c = s.shown().center();
    let nodes = &film.scenes[k].nodes;
    let mut out = (None, false);
    for (i, f) in shot.facts.iter().enumerate().filter(|(i, f)| (*i < s.orders.0 || *i == s.orders.0) && f.opacity > 0.6 && f.rect.contains(c)) {
        let n = &nodes[f.node];
        if matches!(n.kind, Kind::Image(..) | Kind::Clip(_)) {
            out = (None, true);
        }
        match n.style.fills.first() {
            Some(Fill::Solid(c)) if c.components[3] > 0.7 && !n.style.clip_text => out = (Some(*c), false),
            Some(Fill::Linear(_, s) | Fill::Radial(_, _, _, s) | Fill::Conic(_, _, _, s)) if !n.style.clip_text && s.first().is_some_and(|x| x.1.components[3] > 0.7) => out = (s.first().map(|x| x.1), false),
            Some(Fill::Sheet(x)) if !n.style.clip_text && x.solid() => out = (x.tones().first().copied(), x.file.is_some()),
            _ => {}
        }
        let _ = i;
    }
    out
}

fn standing(film: &Film, k: usize, shots: &[(f64, Shot)], m: &Mark, dur: f64) -> Option<Want> {
    if m.among.is_empty() {
        return None;
    }
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let inside = |r: Rect| (r.x1.min(frame.x1) - r.x0.max(frame.x0)).max(0.0) * (r.y1.min(frame.y1) - r.y0.max(frame.y0)).max(0.0) > r.area() * 0.05;
    let seen = |w: &Want, s: &Shot| find(film, k, s, (0, 0), std::slice::from_ref(w)).filter(|p| inside(p.shown())).map_or(0.0, |p| p.seen());
    let last = if m.until > m.at { m.until } else { dur };
    let steady = (m.at + m.time).min(dur - 0.02).min(last);
    let near = |t: f64| shots.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()));
    let (here, first, soon) = (near(steady)?, near(m.at)?, near((m.at + 0.15).min(last))?);
    let there = |w: &Want| seen(w, &first.1) > 0.3 && seen(w, &soon.1) > 0.3;
    if there(&m.among[0]) || seen(&m.among[0], &here.1) > 0.02 {
        return None;
    }
    if let Some(w) = m.among.iter().find(|w| there(w)) {
        return Some(w.clone());
    }
    let now = |least: f64| m.among.iter().find(|w| seen(w, &here.1) > least);
    now(0.3).or_else(|| now(0.02)).or_else(|| shots.iter().filter(|s| s.0 > steady && s.0 < last).find_map(|s| m.among.iter().find(|w| seen(w, &s.1) > 0.3))).cloned()
}

pub fn finish(film: &mut Film, problems: &mut Vec<Problem>, later: &[(String, usize, When)]) {
    let (w, h) = (film.w as f64, film.h as f64);
    let side = w.min(h);
    for k in 0..film.scenes.len() {
        if film.scenes[k].marks.is_empty() {
            continue;
        }
        let mut marks = std::mem::take(&mut film.scenes[k].marks);
        let dur = film.scenes[k].dur;
        let place = |m: &Mark| format!("{} mark on=\"{}\"", film.scenes[k].id, m.on);
        let mut say = |m: &Mark, text: String| problems.push(Problem { error: true, code: "mark", text, place: place(m), time: None });
        for m in &marks {
            let extra = if let When::Thing(_, w, _) = &m.when { w.as_slice() } else { &[] };
            for want in m.wants.iter().chain(extra) {
                let Want::Prop(n, name) = want else { continue };
                let Kind::Clip(c) = &film.scenes[k].nodes[*n].kind else { continue };
                let Some(s) = &c.spots else { continue };
                if !s.names.iter().any(|x| x.0 == *name) {
                    let mut known: Vec<&str> = s.names.iter().filter(|x| x.1).map(|x| x.0.as_str()).collect();
                    known.truncate(14);
                    say(m, format!("nothing in this scene is called {name}{}", if known.is_empty() { ". Give the object an id, like <group id=\"lamp\">".into() } else { format!(". Known in <world>: {}", known.join(", ")) }));
                }
            }
        }
        let step = (1.0 / 15.0f64).max(dur / 300.0);
        let shots: Vec<(f64, Shot)> = (0..=(dur / step).floor() as usize).map(|i| (i as f64 * step).min(dur - 0.001)).map(|t| (t, draw::alone(film, k, t))).collect();
        let near = |t: f64| shots.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()));
        let mut taken: Vec<(f64, f64, Rect)> = vec![];
        for (n, m) in marks.iter_mut().enumerate() {
            let own = track(film, k, &shots, &m.wants);
            let moment = |w: &When| match w {
                When::Time(t) => *t,
                When::Arrive => {
                    let t = arrives(&own, side).unwrap_or(0.0);
                    if t < 0.01 { (dur * 0.12).min(0.4) } else { t + 0.12 }
                }
                When::Thing(_, w, first) => {
                    let all = track(film, k, &shots, w);
                    if *first { starts(&all, side) } else { arrives(&all, side) }.unwrap_or(0.0)
                }
            };
            m.at = moment(&m.when);
            if let Some((.., w)) = later.iter().find(|x| x.0 == film.scenes[k].id && x.1 == n) {
                m.until = moment(w);
            }
            if matches!(m.look, Look::Pointer | Look::Tap) && m.until > dur + 1.0 {
                m.until = m.at + 1.3;
            }
            let own = match standing(film, k, &shots, m, dur) {
                Some(w) => {
                    m.wants = vec![w];
                    track(film, k, &shots, &m.wants)
                }
                None => own,
            };
            if m.when == When::Arrive {
                m.at = m.at.min((dur.min(m.until) - m.time - 0.4).max(0.0));
            }
            let steady = (m.at + m.time).min(dur - 0.02).min(m.until);
            let Some((_, shot)) = near(steady).filter(|x| find(film, k, &x.1, (0, 0), &m.wants).is_some()).or_else(|| own.iter().find(|x| x.t >= m.at).or(own.last()).and_then(|x| near(x.t))) else { continue };
            let Some(s) = find(film, k, shot, (0, 0), &m.wants) else { continue };
            m.scale = s.scale.max(1e-4);
            m.em = if s.lines.iter().all(|l| l.base.is_some()) { s.lines.iter().map(|l| l.em).fold(0.0, f64::max) } else { 0.0 };
            let others = words_near(shot, &s);
            m.gaps = shapes(m, &s).iter().map(|l| clear(l.ink, &others)).collect();
            if m.wants.iter().any(|w| film.scenes[k].nodes[w.node()].track.is_some()) {
                let end = m.until.min(dur);
                let mut before: Vec<[f64; 4]> = vec![];
                for (_, shot) in shots.iter().filter(|x| x.0 >= m.at && x.0 <= end).step_by(3) {
                    let Some(now) = find(film, k, shot, (0, 0), &m.wants).filter(|s| s.seen() > 0.3) else { continue };
                    let others = words_near(shot, &now);
                    let grown = m.scale / now.scale.max(1e-4);
                    let lines = shapes(m, &now);
                    let open: Vec<[f64; 4]> = lines.iter().map(|l| clear(l.ink, &others).map(|c| c * grown)).collect();
                    for ((g, c), b) in m.gaps.iter_mut().zip(&open).zip(&before) {
                        (0..4).filter(|i| c[*i] > 1.0 && (c[*i] - b[*i]).abs() < 1.0).for_each(|i| g[i] = g[i].min(c[i]));
                    }
                    before = open;
                }
            }
            let u = side / 1080.0;
            m.wide = m.pen.unwrap_or_else(|| {
                let words = |k: f64| (m.em * k).clamp(3.5 * u, 11.0 * u);
                match m.look {
                    Look::Underline if m.em > 0.0 => (m.em * 0.095).clamp(4.0 * u, 16.0 * u),
                    Look::Ring | Look::Box | Look::Bracket if m.em > 0.0 => words(0.07),
                    Look::Underline => 8.0 * u,
                    Look::Label => 3.5 * u,
                    _ => LINE * u,
                }
            }) * if m.hand && m.pen.is_none() { 1.15 } else { 1.0 };
            if m.pen.is_none() && matches!(m.look, Look::Ring | Look::Box) {
                let least = m.gaps.iter().flatten().copied().fold(f64::MAX, f64::min);
                m.wide = m.wide.min((least * 0.36).max(2.5 * u));
            }
            let (under, picture) = ground(film, k, shot, &s);
            m.case = picture;
            let back = under.or_else(|| film.scenes[k].nodes[0].style.fills.first().and_then(|f| if let Fill::Solid(c) = f { Some(*c) } else { None })).unwrap_or(Color::WHITE);
            let red = AlphaColor::from_rgb8(0xff, 0x45, 0x2e);
            let sun = AlphaColor::from_rgb8(0xff, 0xd4, 0x3b);
            m.color = m.given.unwrap_or_else(|| {
                if m.look == Look::Highlight {
                    let letters = shot.facts.iter().find(|f| m.wants.iter().any(|w| w.node() == f.node)).map_or(m.text, |f| f.color);
                    let base = if lum(letters) < 0.4 { m.accent.filter(|a| lum(*a) > 0.3).unwrap_or(sun) } else { m.accent.unwrap_or(red) };
                    let mut o = 0.95f32;
                    while o > 0.2 && apart(letters, back.lerp_rect(base.with_alpha(1.0), o)) < 4.6 {
                        o -= 0.05;
                    }
                    return base.multiply_alpha(o);
                }
                if matches!(m.look, Look::Pointer | Look::Tap) {
                    return Color::WHITE;
                }
                if picture {
                    return m.accent.filter(|a| lum(*a) > 0.12).unwrap_or(red);
                }
                [m.accent, Some(red), Some(sun), Some(m.text)].into_iter().flatten().find(|c| apart(*c, back) > 1.9).unwrap_or(m.text)
            });
            m.ink = if apart(m.color, Color::WHITE) > 3.2 { Color::WHITE } else { AlphaColor::from_rgb8(0x14, 0x12, 0x10) };
            if matches!(m.look, Look::Arrow | Look::Bracket | Look::Label | Look::Pointer | Look::Tap) || m.label.is_some() || m.look == Look::Magnifier && m.side.is_some() {
                let life = (m.at, m.until.min(dur));
                let (a, b) = (life.0, life.1.max(life.0 + 0.05));
                let mut seen: Vec<(Rect, &Shot)> = (0..9).filter_map(|i| near(a + (b - a) * i as f64 / 8.0)).filter_map(|x| find(film, k, &x.1, (0, 0), &m.wants).filter(|s| s.seen() > 0.2).map(|s| (outer(m, &s, u), &x.1))).collect();
                if seen.is_empty() {
                    seen.push((outer(m, &s, u), shot));
                }
                let busy: Vec<(f64, f64, Rect)> = taken.iter().filter(|t| t.0 < b && t.1 > a).copied().collect();
                let box_ = settle(film, k, m, &seen, &busy, (w, h));
                if let Some(r) = box_ {
                    taken.push((a, b, r));
                    if let (Some((b0, _)), false) = (seen.last(), matches!(m.look, Look::Pointer | Look::Tap)) {
                        let (p, q) = (r.center(), b0.center());
                        taken.extend((1..14).map(|i| p.lerp(q, i as f64 / 14.0)).filter(|p| !b0.contains(*p)).map(|p| (a, b, Rect::from_center_size(p, (10.0 * u, 10.0 * u)))));
                    }
                }
            }
            if matches!(m.look, Look::Ring | Look::Box | Look::Underline | Look::Bracket) {
                let (r, e) = (outer(m, &s, u), 8.0 * u);
                taken.extend([Rect::new(r.x0, r.y0, r.x1, r.y0 + e), Rect::new(r.x0, r.y1 - e, r.x1, r.y1), Rect::new(r.x0, r.y0, r.x0 + e, r.y1), Rect::new(r.x1 - e, r.y0, r.x1, r.y1)].map(|r| (m.at, m.until, r)));
            }
        }
        for m in marks.iter().filter(|m| m.until > m.at) {
            for w in &m.wants {
                if let Kind::Text(x) = &mut film.scenes[k].nodes[w.node()].kind {
                    if let Some(c) = &mut x.caret {
                        c.2 = c.2.min(m.at.max(c.1));
                    }
                }
            }
        }
        film.scenes[k].marks = marks;
    }
}

fn shapes(m: &Mark, s: &Spot) -> Vec<Line> {
    let split = m.wants.len() == 1 && matches!(m.wants[0], Want::Words(..)) && s.lines.len() > 1;
    if split || matches!(m.look, Look::Underline | Look::Highlight) && s.lines.iter().all(|l| l.base.is_some()) {
        return s.lines.clone();
    }
    vec![Line { ink: s.all(), ..s.lines[0] }]
}

fn rooms(m: &Mark, i: usize, s: &Spot) -> ([f64; 4], f64) {
    let k = s.scale / m.scale;
    let g = m.gaps.get(i).or(m.gaps.first()).copied().unwrap_or([f64::MAX; 4]);
    (g.map(|v| v * k), k)
}

fn usual(m: &Mark, u: f64) -> (f64, f64) {
    if let Some(r) = m.room {
        return (r / m.scale.max(1e-4), r / m.scale.max(1e-4));
    }
    let (x, y) = match (m.look, m.em > 0.0) {
        (Look::Ring, true) => (m.em * 0.24, m.em * 0.2),
        (Look::Box, true) => (m.em * 0.2, m.em * 0.17),
        (Look::Spotlight, true) => (m.em * 0.34, m.em * 0.28),
        (Look::Magnifier, true) => (m.em * 0.3, m.em * 0.22),
        (Look::Bracket, true) => (m.em * 0.24, m.em * 0.16),
        (Look::Highlight, _) => (m.em * 0.12, 0.0),
        (Look::Label | Look::Arrow, _) => (10.0 * u, 10.0 * u),
        (Look::Spotlight | Look::Magnifier, _) => (18.0 * u, 18.0 * u),
        _ => (14.0 * u, 14.0 * u),
    };
    (x / m.scale, y / m.scale)
}

fn padded(m: &Mark, i: usize, l: &Line, s: &Spot, u: f64, pen: f64) -> (Rect, (f64, f64)) {
    let (g, k) = rooms(m, i, s);
    let (x, y) = usual(m, u);
    let (x, y) = (x * m.scale * k, y * m.scale * k);
    let edge = pen / 2.0 + 1.0;
    let most = |a: f64, b: f64| if m.room.is_some() { f64::MAX } else { (a.min(b) / 2.0).max(edge * 0.8) };
    let (mx, my) = (most(g[0], g[2]), most(g[1], g[3]));
    (l.ink.inflate(x.min(mx).max(edge.min(x.max(1.0))), y.min(my).max(edge.min(y.max(1.0)))), (mx, my))
}

fn outer(m: &Mark, s: &Spot, u: f64) -> Rect {
    let pen = line(m, s);
    match m.look {
        Look::Ring | Look::Box | Look::Bracket | Look::Highlight | Look::Spotlight => shapes(m, s).iter().enumerate().map(|(i, l)| {
            let (r, most) = padded(m, i, l, s, u, pen);
            let r = if m.look == Look::Ring { ring(l.ink, r, most, false, l.base.is_none()).0 } else { r };
            s.frame(r.inflate(pen / 2.0, pen / 2.0))
        }).reduce(|a, b| a.union(b)).unwrap_or(s.shown()),
        Look::Label | Look::Arrow => {
            let (x, y) = usual(m, u);
            s.shown().inflate(x * m.scale, y * m.scale)
        }
        _ => s.shown(),
    }
}

fn line(m: &Mark, s: &Spot) -> f64 {
    m.wide * (s.scale / m.scale).clamp(0.05, 20.0).sqrt()
}

fn chip(m: &Mark, u: f64) -> Option<(f64, f64)> {
    m.label.as_ref().map(|l| (l.size.0 + 34.0 * u, l.size.1 + 22.0 * u))
}

fn seat(b: Rect, (cw, ch): (f64, f64), way: (f64, f64), slide: f64, far: f64, (w, h): (f64, f64)) -> Rect {
    let c = b.center();
    let x = c.x + way.0 * (b.width() / 2.0 + far + cw / 2.0) + if way.0 == 0.0 { slide * (b.width() / 2.0 + cw * 0.3) } else { 0.0 };
    let y = c.y + way.1 * (b.height() / 2.0 + far + ch / 2.0) + if way.1 == 0.0 { slide * (b.height() / 2.0 + ch * 0.6) } else { 0.0 };
    let edge = w.min(h) * 0.04;
    let x = x.clamp(edge + cw / 2.0, (w - edge - cw / 2.0).max(edge + cw / 2.0));
    let y = y.clamp(edge + ch / 2.0, (h - edge - ch / 2.0).max(edge + ch / 2.0));
    Rect::from_center_size((x, y), (cw, ch))
}

fn over(a: Rect, b: Rect) -> f64 {
    ((a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0)) * ((a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0))
}

fn settle(film: &Film, k: usize, m: &mut Mark, seen: &[(Rect, &Shot)], busy: &[(f64, f64, Rect)], (w, h): (f64, f64)) -> Option<Rect> {
    let side = w.min(h);
    let u = side / 1080.0;
    let label = chip(m, u);
    let size = label.unwrap_or(if m.look == Look::Magnifier { (seen[0].0.width() * 1.8, seen[0].0.height() * 1.8) } else { (30.0 * u, 30.0 * u) });
    let fars: &[f64] = match m.look {
        Look::Arrow => &[0.13, 0.17, 0.1, 0.22, 0.3],
        Look::Pointer | Look::Tap => &[0.25],
        Look::Bracket => &[0.02, 0.05],
        _ => &[0.045, 0.08, 0.13, 0.2, 0.3],
    };
    let mut ways: Vec<(f64, f64)> = vec![(0.0, -1.0), (0.0, 1.0), (1.0, 0.0), (-1.0, 0.0)];
    let first = seen[0].0;
    if m.look == Look::Bracket {
        if first.height() > first.width() * 0.45 {
            ways.rotate_left(2);
        }
    } else {
        ways.extend([(1.0, -1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]);
    }
    if let Some(s) = m.side {
        ways = vec![(s.0 as f64, s.1 as f64)];
    }
    let nodes = &film.scenes[k].nodes;
    let walls: Vec<(Vec<Rect>, Vec<Rect>)> = seen.iter().map(|(b, shot)| {
        let words = shot.facts.iter().filter(|f| f.opacity > 0.1 && !nodes[f.node].quiet).flat_map(|f| f.ink.iter().copied().chain(f.words.iter().filter(|w| w.3 > 0.1).map(|w| w.1))).collect();
        let things = shot.facts.iter().filter(|f| f.opacity > 0.3 && !nodes[f.node].quiet).flat_map(|f| {
            let n = &nodes[f.node];
            let props = f.props.iter().filter(|p| matches!(&n.kind, Kind::Clip(c) if c.spots.as_ref().is_some_and(|s| s.names[p.0].1))).map(|p| p.2);
            let own = matches!(n.kind, Kind::Image(..) | Kind::Drawing(_) | Kind::Clip(_)).then(|| f.drawn.iter().copied()).into_iter().flatten();
            props.chain(own).filter(|r| r.area() > 4.0 && r.area() < w * h * 0.3 && over(*r, *b) < r.area() * 0.5).collect::<Vec<_>>()
        }).take(400).collect();
        (words, things)
    }).collect();
    let mut best: Option<(f64, (f64, f64), f64, f64, Rect)> = None;
    for (wi, way) in ways.iter().enumerate() {
        let slides: &[f64] = if way.0 * way.1 != 0.0 || m.look == Look::Bracket || m.look == Look::Magnifier { &[0.0] } else { &[0.0, -0.6, 0.6] };
        for (fi, far) in fars.iter().enumerate() {
            for slide in slides {
                let mut cost = wi as f64 * 0.012 + fi as f64 * 0.05 + slide.abs() * 0.04;
                if m.look == Look::Arrow {
                    cost += if way.0 * way.1 == 0.0 { 0.1 } else { 0.0 };
                    cost += 0.12 * (0.13 - far).abs() / 0.1;
                }
                let mut spot = Rect::ZERO;
                for ((b, _), (words, things)) in seen.iter().zip(&walls) {
                    let r = seat(*b, size, *way, *slide, far * side, (w, h));
                    spot = r;
                    let n = seen.len() as f64;
                    let area = r.area().max(1.0);
                    let pad = r.inflate(8.0 * u, 8.0 * u);
                    cost += 14.0 * words.iter().map(|o| over(pad, *o)).sum::<f64>().min(area) / area / n;
                    cost += 2.0 * things.iter().map(|o| over(pad, *o)).sum::<f64>().min(area) / area / n;
                    cost += 16.0 * over(r, *b) / area / n;
                    cost += 30.0 * (busy.iter().map(|o| over(pad, o.2)).sum::<f64>() / area).min(0.5) / n;
                    cost += 0.8 * (1..12).map(|i| r.center().lerp(b.center(), i as f64 / 12.0)).filter(|p| !r.contains(*p) && !b.contains(*p) && busy.iter().any(|o| o.2.contains(*p))).count().min(3) as f64 / n;
                    let free = seat(*b, size, *way, *slide, far * side, (1e6, 1e6));
                    let free = if free.x0 > 0.0 { free } else { r };
                    cost += 2.5 * ((free.center() - r.center()).hypot() / side).min(1.0) / n;
                    let (p, q) = (r.center(), b.center());
                    let hits = (1..12).map(|i| p.lerp(q, i as f64 / 12.0)).filter(|p| !r.contains(*p) && !b.contains(*p)).filter(|p| words.iter().any(|o| o.inflate(3.0, 3.0).contains(*p))).count();
                    cost += 1.6 * hits as f64 / 12.0 / n;
                }
                if best.as_ref().is_none_or(|x| cost < x.0) {
                    best = Some((cost, *way, *slide, *far * side, spot));
                }
            }
        }
    }
    let (_, way, slide, far, spot) = best?;
    (m.way, m.slide, m.far) = (way, slide, far);
    Some(spot)
}

fn ring(ink: Rect, pad: Rect, most: (f64, f64), hand: bool, solid: bool) -> (Rect, f64) {
    let (w, h) = (ink.width().max(1.0), ink.height().max(1.0));
    let (px, py) = ((pad.width() - w) / 2.0, (pad.height() - h) / 2.0);
    if !hand && w / h < 1.5 && h / w < 1.5 && most.0.min(most.1) > w.max(h) * 0.3 {
        let r = (w.hypot(h) / 2.0 + px.min(py) * if solid { 0.8 } else { 0.35 }).max(w.max(h) / 2.0 + px.min(py));
        return (Rect::from_center_size(ink.center(), (r * 2.0, r * 2.0)), 0.0);
    }
    if !hand {
        let r = pad.height().min(pad.width()) / 2.0;
        let (long, short) = if w >= h { (px, h) } else { (py, w) };
        let clear = if solid { px.min(py) * 0.6 } else { 0.0 };
        let need = r - ((r - clear).powi(2) - short * short / 4.0).max(0.0).sqrt();
        let limit = if w >= h { most.0 } else { most.1 };
        let more = long.max(need + long * 0.35).min(limit.max(long));
        let (cx, cy) = if w >= h { (more, py) } else { (px, more) };
        let clear = |r: f64| if r > cx && r > cy { r - (r - cx).hypot(r - cy) } else { cx.min(cy) };
        let round = if limit < need + long * 0.35 { (0..20).map(|n| r * (1.0 - n as f64 * 0.05)).find(|r| clear(*r) >= cx.min(cy) * 0.6).unwrap_or(r * 0.1) } else { 0.0 };
        return (if w >= h { pad.inflate(more - px, 0.0) } else { pad.inflate(0.0, more - py) }, round);
    }
    for n in [2.3, 2.7, 3.2, 4.0, 5.5, 8.0] {
        let (a, b) = (w / 2.0 + px, h / 2.0 + py);
        let k = ((w / 2.0 / a).powf(n) + (h / 2.0 / b).powf(n)).powf(1.0 / n).max(1.0) * if solid { 1.09 } else { 1.03 };
        if n > 7.0 || (a * k - w / 2.0) <= most.0 && (b * k - h / 2.0) <= most.1 {
            let (a, b) = ((a * k).min(w / 2.0 + most.0.max(px)), (b * k).min(h / 2.0 + most.1.max(py)));
            return (Rect::from_center_size(ink.center(), (a * 2.0, b * 2.0)), n);
        }
    }
    (pad, 4.0)
}

struct Shake(u64);

impl Shake {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0
    }
}

fn wave(seed: u64) -> impl Fn(f64) -> f64 {
    let mut r = Shake(seed);
    let p: Vec<(f64, f64, f64)> = (0..4).map(|i| ((i + 1) as f64 * (1.0 + 0.3 * r.next()), r.next() * 3.14, 1.0 / (1.0 + i as f64 * 0.8))).collect();
    move |u| p.iter().map(|(f, o, a)| (u * f * 6.283 + o).sin() * a).sum::<f64>() / 2.2
}

fn length(p: &[Point]) -> f64 {
    p.windows(2).map(|w| w[0].distance(w[1])).sum()
}

fn even(p: &[Point], step: f64) -> Vec<Point> {
    let long = length(p);
    let n = ((long / step).ceil() as usize).clamp(8, 900);
    let (mut out, mut i, mut gone) = (Vec::with_capacity(n + 1), 0, 0.0);
    for k in 0..=n {
        let want = long * k as f64 / n as f64;
        while i + 2 < p.len() && gone + p[i].distance(p[i + 1]) < want {
            gone += p[i].distance(p[i + 1]);
            i += 1;
        }
        let d = p[i].distance(p[i + 1]);
        out.push(p[i].lerp(p[i + 1], if d > 0.0 { ((want - gone) / d).clamp(0.0, 1.0) } else { 0.0 }));
    }
    out
}

fn brush(p: &[Point], wide: f64, seed: u64, done: f64, soft: f64) -> BezPath {
    let all = even(p, (wide * 0.35).max(1.5));
    let n = ((all.len() - 1) as f64 * done).max(1.0);
    let mut dots: Vec<Point> = all.iter().take(n.floor() as usize + 1).copied().collect();
    if let (Some(a), Some(b)) = (all.get(n.floor() as usize), all.get(n.floor() as usize + 1)) {
        dots.push(a.lerp(*b, n.fract()));
    }
    let f = wave(seed ^ 0x51ed);
    let long = (all.len() - 1) as f64;
    let half = |i: usize| {
        let u = i as f64 / long;
        let thin = 1.0 - soft * (0.45 * (1.0 - (u / 0.10).min(1.0)).powi(2) + 0.6 * (1.0 - ((1.0 - u) / 0.16).min(1.0)).powi(2));
        wide / 2.0 * (1.0 + 0.16 * f(u)) * thin
    };
    let dir = |i: usize| unit(dots[(i + 1).min(dots.len() - 1)] - dots[i.saturating_sub(1)]);
    let mut out = BezPath::new();
    let m = dots.len();
    let mut edge: Vec<Point> = vec![];
    let cap = |edge: &mut Vec<Point>, c: Point, from: Vec2, r: f64| (1..8).for_each(|k| { let a = std::f64::consts::PI * k as f64 / 8.0; edge.push(c + Vec2::new(from.x * a.cos() - from.y * a.sin(), from.x * a.sin() + from.y * a.cos()) * r) });
    for i in 0..m {
        let d = dir(i);
        edge.push(dots[i] + Vec2::new(d.y, -d.x) * half(i));
    }
    let d = dir(m - 1);
    cap(&mut edge, dots[m - 1], Vec2::new(d.y, -d.x), half(m - 1));
    for i in (0..m).rev() {
        let d = dir(i);
        edge.push(dots[i] - Vec2::new(d.y, -d.x) * half(i));
    }
    let d = dir(0);
    cap(&mut edge, dots[0], Vec2::new(-d.y, d.x), half(0));
    edge.iter().enumerate().for_each(|(i, p)| if i == 0 { out.move_to(*p) } else { out.line_to(*p) });
    out.close_path();
    out
}

fn points(p: &BezPath) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    vello_cpu::kurbo::flatten(p.iter(), 0.15, |e| match e {
        vello_cpu::kurbo::PathEl::MoveTo(a) | vello_cpu::kurbo::PathEl::LineTo(a) => out.push(a),
        vello_cpu::kurbo::PathEl::ClosePath => if let Some(a) = out.first().copied() { out.push(a) },
        _ => {}
    });
    out
}

struct Pen<'a> {
    m: &'a Mark,
    wide: f64,
    alpha: f32,
    place: Affine,
    tilts: Vec<[f64; 9]>,
    ops: Vec<Op>,
    kept: Vec<(BezPath, f64)>,
    turn: f64,
    u: f64,
}

impl Pen<'_> {
    fn fill(&mut self, p: BezPath, c: Color, a: f32) {
        self.ops.push(Op::Draw(Shape2::Path(p), Paint::Solid(c), self.place, self.alpha * a));
    }

    fn keep(&mut self, p: &BezPath, wide: f64) {
        let mut out = BezPath::new();
        points(p).iter().enumerate().for_each(|(i, q)| {
            let q = through(&self.tilts, self.place * *q);
            if i == 0 { out.move_to(q) } else { out.line_to(q) }
        });
        self.kept.push((out, wide));
    }

    fn stroke(&mut self, p: BezPath, done: f64, seed: u64) {
        if done <= 0.001 || p.elements().len() < 2 {
            return;
        }
        self.keep(&p, self.wide);
        if self.m.hand {
            let dots = points(&p);
            let f = wave(self.m.seed ^ seed);
            let long = length(&dots);
            let sway = (self.wide * 0.35).min(long * 0.012);
            let all = even(&dots, (self.wide * 0.5).max(2.0));
            let n = all.len();
            let bent: Vec<Point> = (0..n).map(|i| {
                let d = unit(all[(i + 1).min(n - 1)] - all[i.saturating_sub(1)]);
                all[i] + Vec2::new(-d.y, d.x) * f(i as f64 / n as f64 * (long / 500.0).clamp(0.6, 2.5)) * sway
            }).collect();
            if self.m.case {
                let edge = brush(&bent, self.wide + 4.0 * self.u, self.m.seed ^ seed, done, 1.0);
                self.fill(edge, Color::BLACK, 0.35);
            }
            let made = brush(&bent, self.wide, self.m.seed ^ seed, done, 1.0);
            self.fill(made, self.m.color, 1.0);
            return;
        }
        let part = trim(&p, done);
        let pen = |w: f64| Stroke::new(w).with_caps(Cap::Round).with_join(Join::Round);
        if self.m.case {
            self.ops.push(Op::Draw(Shape2::Pen(part.clone(), pen(self.wide + 4.0 * self.u)), Paint::Solid(Color::BLACK), self.place, self.alpha * 0.3));
        }
        self.ops.push(Op::Draw(Shape2::Pen(part, pen(self.wide)), Paint::Solid(self.m.color), self.place, self.alpha));
    }

    fn wrapped(self) -> Vec<Op> {
        let n = self.tilts.len();
        self.tilts.iter().map(|t| Op::Tilt(*t)).chain(self.ops).chain((0..n).map(|_| Op::Pop)).collect()
    }
}

fn oval(r: Rect, n: f64, seed: u64) -> BezPath {
    let mut s = Shake(seed ^ 0x77);
    let (start, turn, drift) = (-2.25 + 0.25 * s.next(), 6.283 + 0.42 + 0.12 * s.next(), 0.02 + 0.012 * s.next());
    let tilt = 0.012 * s.next();
    let c = r.center();
    let mut p = BezPath::new();
    let at = |v: f64| v.signum() * v.abs().powf(2.0 / n);
    for i in 0..=150 {
        let f = i as f64 / 150.0;
        let a = start + turn * f;
        let grow = 1.0 + drift * ((f - 0.86) / 0.14).max(0.0) * 1.6;
        let q = c + (Affine::rotate(tilt) * Point::new(at(a.cos()) * r.width() / 2.0 * grow, at(a.sin()) * r.height() / 2.0 * grow)).to_vec2();
        if i == 0 { p.move_to(q) } else { p.line_to(q) }
    }
    p
}

fn soft(x: f64) -> f64 {
    Ease::Bezier(0.65, 0.0, 0.2, 1.0).at(x.clamp(0.0, 1.0))
}

fn landing(x: f64) -> f64 {
    Ease::Bezier(0.2, 0.9, 0.25, 1.0).at(x.clamp(0.0, 1.0))
}

pub fn draw(film: &Film, k: usize, t: f64, out: &mut Shot, first: usize, start: usize) {
    let (w, h) = (film.w as f64, film.h as f64);
    let u = w.min(h) / 1080.0;
    let mut under: Vec<(usize, Vec<Op>)> = vec![];
    let mut low: Vec<Op> = vec![];
    let mut top: Vec<Op> = vec![];
    let mut lenses: Vec<(usize, Rect, Point, f64, f64, f32)> = vec![];
    for (n, m) in film.scenes[k].marks.iter().enumerate() {
        let lead = match m.look { Look::Pointer | Look::Tap => m.time, _ => 0.0 };
        if t < m.at - lead || t >= m.until {
            continue;
        }
        let Some(s) = find(film, k, out, (first, start), &m.wants) else { continue };
        let fade = ((m.until - t) / LEAVE).clamp(0.0, 1.0);
        let alpha = (s.seen() * fade).min(1.0);
        if alpha < 0.01 {
            continue;
        }
        let x = (t - m.at) / m.time.max(1e-3);
        let done = soft(x);
        let pen = line(m, &s);
        let turned = Affine::rotate(s.turn);
        let mut p = Pen { m, wide: pen, alpha: alpha as f32, place: turned, tilts: s.tilts.clone(), ops: vec![], kept: vec![], turn: s.turn, u };
        let lines = shapes(m, &s);
        let mut inner = Rect::ZERO;
        let mut tag = None;
        let mut tip = None;
        let mut box_ = s.shown();
        let long: f64 = lines.iter().map(|l| l.ink.width()).sum::<f64>().max(1.0);
        let mut gone = 0.0;
        let marker = m.label.is_some() && !matches!(m.look, Look::Label | Look::Arrow | Look::Bracket);
        for (i, l) in lines.iter().enumerate() {
            let part = l.ink.width() / long;
            let each = if lines.len() == 1 { done } else { ((done - gone) / part).clamp(0.0, 1.0) };
            gone += part;
            let (pad, most) = padded(m, i, l, &s, u, pen);
            let seed = m.seed ^ (i as u64 * 7919);
            match m.look {
                Look::Ring => {
                    let (r, n) = ring(l.ink, pad, most, m.hand, l.base.is_none());
                    let path = if m.hand {
                        oval(r, n, seed)
                    } else {
                        let mut q = BezPath::new();
                        let shape = RoundedRect::from_rect(r, if n > 0.0 { n } else { r.width().min(r.height()) / 2.0 }).to_path(0.05);
                        let dots = points(&shape);
                        let from = (0..dots.len()).min_by(|a, b| (dots[*a].x + dots[*a].y * 1.4 - r.x0 - r.y0).abs().total_cmp(&(dots[*b].x + dots[*b].y * 1.4 - r.x0 - r.y0).abs())).unwrap_or(0);
                        if each >= 0.999 {
                            q = shape;
                        } else {
                            let dots = &dots[..dots.len() - 1];
                            let from = from % dots.len();
                            (0..=dots.len()).for_each(|i| { let d = dots[(i + from) % dots.len()]; if i == 0 { q.move_to(d) } else { q.line_to(d) } });
                        }
                        q
                    };
                    inner = if i == 0 { s.frame(r) } else { inner.union(s.frame(r)) };
                    p.stroke(path, each, i as u64);
                }
                Look::Box => {
                    let round = (pad.height().min(pad.width()) * 0.16).min(18.0 * u).max(pen);
                    let path = if m.hand {
                        let mut s = Shake(seed);
                        let mut j = |x: f64, y: f64| Point::new(x + s.next() * pen * 0.35, y + s.next() * pen * 0.35);
                        let over = pen * 1.3;
                        let c = [j(pad.x0 - over * 0.4, pad.y0), j(pad.x1, pad.y0), j(pad.x1, pad.y1), j(pad.x0, pad.y1), j(pad.x0, pad.y0 - over)];
                        let r = (round * 0.55).min(pad.height() / 4.0);
                        let mut q = BezPath::new();
                        q.move_to(c[0]);
                        for i in 1..4 {
                            let (a, b) = (unit(c[i - 1] - c[i]), unit(c[i + 1] - c[i]));
                            q.line_to(c[i] + a * r);
                            q.quad_to(c[i], c[i] + b * r);
                        }
                        q.line_to(c[4]);
                        q
                    } else {
                        RoundedRect::from_rect(pad, round).to_path(0.05)
                    };
                    inner = if i == 0 { s.frame(pad) } else { inner.union(s.frame(pad)) };
                    p.stroke(path, each, i as u64);
                }
                Look::Underline => {
                    let (g, k) = rooms(m, i, &s);
                    let em = if l.em > 0.0 { l.em } else { l.ink.height().min(90.0 * u) };
                    let want = m.room.map_or(em * 0.1, |r| r * k) + pen / 2.0;
                    let low = if m.room.is_none() && g[3] < want + pen / 2.0 + 1.0 { (g[3] / 2.0).max(pen * 0.55) } else { want };
                    let y = l.ink.y1 + low;
                    let more = em * 0.04;
                    let (a, b) = if l.back { (l.ink.x1 + more, l.ink.x0 - more) } else { (l.ink.x0 - more, l.ink.x1 + more) };
                    let mut q = BezPath::new();
                    q.move_to((a, y));
                    if m.hand {
                        let lift = (pen * 0.55).min(low * 0.3);
                        q.curve_to((a + (b - a) * 0.3, y - lift), (a + (b - a) * 0.7, y - lift * 1.2), (b, y - lift * 0.1));
                    } else {
                        q.line_to((b, y));
                    }
                    let r = Rect::new(l.ink.x0, l.ink.y0, l.ink.x1, y + pen / 2.0);
                    inner = if i == 0 { s.frame(r) } else { inner.union(s.frame(r)) };
                    p.stroke(q, each, i as u64);
                }
                Look::Highlight => {
                    let em = l.em;
                    let (g, _) = rooms(m, i, &s);
                    let r = match l.base {
                        Some(base) if em > 0.0 => Rect::new(l.ink.x0 - em * 0.1, l.ink.y0.min(base - em * 0.74) - em * 0.045, l.ink.x1 + em * 0.1, l.ink.y1.max(base + em * 0.16) + em * 0.04),
                        _ => l.ink.inflate(14.0 * u, 10.0 * u),
                    };
                    let r = Rect::new(r.x0.max(l.ink.x0 - g[0] * 0.5), r.y0, r.x1.min(l.ink.x1 + g[2] * 0.5), r.y1);
                    inner = if i == 0 { s.frame(r) } else { inner.union(s.frame(r)) };
                    let (a, b) = if l.back { (r.x1, r.x1 - r.width() * each) } else { (r.x0, r.x0 + r.width() * each) };
                    if (a - b).abs() > 0.5 {
                        let q = if m.hand {
                            let f = wave(seed);
                            let mut q = BezPath::new();
                            let e = r.height() * 0.05;
                            let lean = r.height() * 0.1 * if l.back { -1.0 } else { 1.0 };
                            let n = 26;
                            q.move_to((a + lean, r.y0 + e * f(0.0)));
                            (1..=n).for_each(|i| { let v = i as f64 / n as f64; q.line_to((a + lean + (b - a) * v, r.y0 + e * f(v * 0.9))) });
                            (1..6).for_each(|i| { let v = i as f64 / 6.0; q.line_to((b + lean * (1.0 - 2.0 * v) + e * 0.7 * f(v + 3.0), r.y0 + r.height() * v)) });
                            (0..=n).rev().for_each(|i| { let v = i as f64 / n as f64; q.line_to((a - lean + (b - a) * v, r.y1 + e * f(v * 0.9 + 7.0))) });
                            (1..6).for_each(|i| { let v = i as f64 / 6.0; q.line_to((a - lean * (1.0 - 2.0 * v) + e * 0.7 * f(v + 5.0), r.y1 - r.height() * v)) });
                            q.close_path();
                            q
                        } else {
                            RoundedRect::from_rect(Rect::from_points((a, r.y0), (b, r.y1)), (r.height() * 0.09).min((a - b).abs() / 2.0)).to_path(0.05)
                        };
                        let keep = q.clone();
                        p.keep(&keep, 0.0);
                        let own = (s.own * fade * ((s.share - 0.15) / 0.55).clamp(0.0, 1.0)) as f32;
                        p.ops.push(Op::Draw(Shape2::Path(q), Paint::Solid(m.color), turned, own));
                    }
                }
                _ => {}
            }
        }
        if m.look == Look::Highlight {
            under.push((s.under, std::mem::take(&mut p.ops)));
            p.tilts.clear();
        }
        let mut flat: Vec<Op> = vec![];
        let edge = outer(m, &s, u);
        if inner == Rect::ZERO {
            inner = edge;
        }
        let late = |a: f64, b: f64| ((x - a) / (b - a)).clamp(0.0, 1.0);
        let seat_at = |b: Rect| chip(m, u).map(|c| seat(b, c, m.way, m.slide, m.far, (w, h)));
        match m.look {
            Look::Spotlight => {
                let mut q = Pen { m, wide: 1.0, alpha: 1.0, place: Affine::IDENTITY, tilts: vec![], ops: vec![], kept: vec![], turn: 0.0, u };
                let soft = 9;
                let feather = lines.iter().enumerate().map(|(j, _)| rooms(m, j, &s).0.into_iter().fold(16.0 * u, |a, g| a.min(g * 0.55))).fold(16.0 * u, f64::min).max(2.0);
                let mut hole = BezPath::new();
                for i in 0..soft {
                    let grow = feather * (i as f64 / (soft - 1) as f64 - 0.2) + (1.0 - landing(x)) * w.min(h) * 0.25;
                    let mut all = Rect::new(-4.0, -4.0, w + 4.0, h + 4.0).to_path(0.1);
                    for (j, l) in lines.iter().enumerate() {
                        let (pad, _) = padded(m, j, l, &s, u, 0.0);
                        let near = rooms(m, j, &s).0;
                        let pad = if near.iter().all(|g| *g > 40.0 * u) { pad } else { Rect::new(pad.x0.max(l.ink.x0 - near[0] * 0.4), pad.y0.max(l.ink.y0 - near[1] * 0.4), pad.x1.min(l.ink.x1 + near[2] * 0.4), pad.y1.min(l.ink.y1 + near[3] * 0.4)) }.inflate(grow, grow);
                        let r = if l.em > 0.0 { pad.height().min(pad.width()) * 0.32 } else { (26.0 * u + grow.max(0.0)).min(pad.height() / 2.0) };
                        let shape = RoundedRect::from_rect(pad, r).to_path(0.1);
                        let mut done = BezPath::new();
                        let dots = points(&shape);
                        dots.iter().enumerate().for_each(|(i, d)| { let d = s.out(*d); if i == 0 { done.move_to(d) } else { done.line_to(d) } });
                        done.close_path();
                        if i == 1 {
                            hole.extend(done.iter());
                        }
                        all.extend(done.iter());
                    }
                    let each = 1.0 - (1.0 - m.dim * alpha * late(0.0, 0.8)).powf(1.0 / soft as f64);
                    q.ops.push(Op::Draw(Shape2::Even(all), Paint::Solid(AlphaColor::from_rgb8(8, 9, 14)), Affine::IDENTITY, each as f32));
                }
                inner = hole.bounding_box();
                p.kept.push((hole, 0.0));
                low.append(&mut q.ops);
            }
            Look::Magnifier => {
                let b = s.shown();
                let (px, py) = usual(m, u);
                let (px, py) = (px * s.scale, py * s.scale);
                let zoom = m.zoom.unwrap_or_else(|| ((w * 0.8) / (b.width() + 2.0 * px)).min(h * 0.6 / (b.height() + 2.0 * py)).clamp(1.25, 2.0));
                let go = landing(x);
                let z = 1.0 + (zoom - 1.0) * go;
                let (mut lw, mut lh) = ((b.width() + 2.0 * px) * z, (b.height() + 2.0 * py) * z);
                if lw / lh < 1.5 && lh / lw < 1.5 {
                    (lw, lh) = (b.width().hypot(b.height()) * z + px, b.width().hypot(b.height()) * z + px);
                }
                let c = if m.side.is_some() { b.center().lerp(seat(b, (lw, lh), m.way, 0.0, 20.0 * u, (w, h)).center(), go) } else { b.center() };
                let edge = 14.0 * u;
                let c = Point::new(if lw + 2.0 * edge < w { c.x.clamp(edge + lw / 2.0, w - edge - lw / 2.0) } else { w / 2.0 }, if lh + 2.0 * edge < h { c.y.clamp(edge + lh / 2.0, h - edge - lh / 2.0) } else { h / 2.0 });
                let r = Rect::from_center_size(c, (lw, lh));
                inner = r;
                p.kept.push((RoundedRect::from_rect(r, lw.min(lh) / 2.0).to_path(0.1), 6.0 * u));
                lenses.push((n, r, b.center(), z, alpha * late(0.0, 0.35), 0.0));
                box_ = b;
            }
            Look::Arrow => {
                let b = box_.inflate((edge.width() - box_.width()) / 2.0, (edge.height() - box_.height()) / 2.0);
                let size = chip(m, u).unwrap_or((2.0, 2.0));
                let from = seat(b, size, m.way, m.slide, m.far, (w, h));
                tag = m.label.is_some().then_some(from);
                let aim = Point::new(from.center().x.clamp(b.x0 + b.width() * 0.2, b.x1 - b.width() * 0.2), from.center().y.clamp(b.y0 + b.height() * 0.2, b.y1 - b.height() * 0.2));
                let to = brink(b, aim, from.center());
                let begin = if m.label.is_some() { brink(from.inflate(8.0 * u, 8.0 * u), from.center(), to) } else { from.center() };
                let d = to - begin;
                let bend = Vec2::new(-d.y, d.x) * 0.2 * if (d.x * d.y) >= 0.0 { 1.0 } else { -1.0 };
                let mut q = BezPath::new();
                q.move_to(begin);
                q.quad_to(begin + d * 0.5 + bend, to);
                let mut f = Pen { m, wide: pen * 1.1, alpha: alpha as f32, place: Affine::IDENTITY, tilts: vec![], ops: vec![], kept: vec![], turn: 0.0, u };
                f.stroke(q, soft(late(0.0, 0.75)), 1);
                let way = unit(to - (begin + d * 0.5 + bend));
                let head = (d.hypot() * 0.26).clamp(20.0 * u, 44.0 * u).max(pen * 3.4);
                let wing = |a: f64| to - (Affine::rotate(a) * way.to_point()).to_vec2() * head;
                if x > 0.62 {
                    let open = landing(late(0.62, 1.0));
                    let mut v = BezPath::new();
                    v.move_to(to.lerp(wing(0.5), open));
                    v.line_to(to);
                    v.line_to(to.lerp(wing(-0.5), open));
                    f.stroke(v, 1.0, 2);
                }
                tip = Some(to);
                p.kept.append(&mut f.kept);
                inner = Rect::from_points(begin, to);
                flat.append(&mut f.ops);
            }
            Look::Bracket => {
                let l = Line { ink: s.all(), ..s.lines[0] };
                let (pad, _) = padded(m, 0, &l, &s, u, pen);
                let way = Affine::rotate(-s.turn) * Point::new(m.way.0, m.way.1);
                let tick = (pad.width().min(pad.height()) * 0.16).clamp(12.0 * u, 34.0 * u);
                let r = tick * 0.6;
                let mut q = BezPath::new();
                if way.x.abs() > way.y.abs() {
                    let (x, i) = if way.x > 0.0 { (pad.x1, -1.0) } else { (pad.x0, 1.0) };
                    q.move_to((x + i * tick, pad.y0));
                    q.line_to((x + i * r, pad.y0));
                    q.quad_to((x, pad.y0), (x, pad.y0 + r));
                    q.line_to((x, pad.y1 - r));
                    q.quad_to((x, pad.y1), (x + i * r, pad.y1));
                    q.line_to((x + i * tick, pad.y1));
                } else {
                    let (y, i) = if way.y > 0.0 { (pad.y1, -1.0) } else { (pad.y0, 1.0) };
                    q.move_to((pad.x0, y + i * tick));
                    q.line_to((pad.x0, y + i * r));
                    q.quad_to((pad.x0, y), (pad.x0 + r, y));
                    q.line_to((pad.x1 - r, y));
                    q.quad_to((pad.x1, y), (pad.x1, y + i * r));
                    q.line_to((pad.x1, y + i * tick));
                }
                inner = s.frame(pad);
                p.stroke(q, done, 0);
                tag = seat_at(s.frame(pad));
            }
            Look::Pointer | Look::Tap => {
                let c = box_.center() + if m.look == Look::Pointer { Vec2::new((box_.width() * 0.2).min(70.0 * u), (box_.height() * 0.2).min(40.0 * u)) } else { Vec2::ZERO };
                let far = Vec2::new(if m.way.0 == 0.0 { 0.35 } else { m.way.0 }, if m.way.1 == 0.0 { 0.6 } else { m.way.1.abs() }) * 0.24 * w.min(h);
                let go = Ease::Bezier(0.3, 0.0, 0.12, 1.0).at(((t - (m.at - lead)) / lead.max(1e-3)).clamp(0.0, 1.0));
                let at = if m.look == Look::Pointer { c + far * (1.0 - go) + Vec2::new(0.0, -far.x * 0.18 * (go * std::f64::consts::PI).sin()) } else { c };
                let after = t - m.at;
                let press = if after < 0.0 { 0.0 } else { (1.0 - (after / 0.22 - 0.35).abs() / 0.65).clamp(0.0, 1.0) };
                let come = if m.look == Look::Tap { go } else { (go * 5.0).min(1.0) };
                let a = alpha * come;
                if (0.05..0.6).contains(&after) {
                    let v = (after - 0.05) / 0.55;
                    let r = (18.0 + 62.0 * landing(v)) * u;
                    let ripple = Paint::Solid(m.given.or(m.accent).unwrap_or(Color::WHITE));
                    flat.push(Op::Draw(Shape2::Pen(Circle::new(at, r).to_path(0.1), Stroke::new((5.0 * (1.0 - v) + 1.0) * u)), ripple, Affine::IDENTITY, (alpha * (1.0 - v)) as f32));
                }
                if m.look == Look::Tap {
                    let r = 31.0 * u * (1.0 + 0.5 * (1.0 - go) - 0.16 * press);
                    let disc = Rect::from_center_size(at + Vec2::new(0.0, 5.0 * u), (2.0 * r, 2.0 * r));
                    flat.push(Op::Draw(Shape2::Shadow(disc, r as f32, (9.0 * u) as f32, false), Paint::Solid(Color::BLACK), Affine::IDENTITY, (0.3 * a) as f32));
                    flat.push(Op::Draw(Shape2::Path(Circle::new(at, r).to_path(0.05)), Paint::Solid(m.color), Affine::IDENTITY, (0.62 * a) as f32));
                    flat.push(Op::Draw(Shape2::Pen(Circle::new(at, r).to_path(0.05), Stroke::new(3.0 * u)), Paint::Solid(m.color), Affine::IDENTITY, a as f32));
                    inner = Rect::from_center_size(at, (2.0 * r, 2.0 * r));
                } else {
                    let k = 3.0 * u * (1.0 - 0.1 * press);
                    let mut q = BezPath::new();
                    q.move_to((0.0, 0.0));
                    [(0.0, 17.2), (3.9, 13.6), (6.4, 19.4), (9.2, 18.2), (6.7, 12.5), (12.0, 12.1)].iter().for_each(|d| q.line_to(*d));
                    q.close_path();
                    let place = Affine::translate(at.to_vec2()) * Affine::scale(k);
                    let shade = place * Affine::translate((0.9, 1.5));
                    let pen = |w: f64| Stroke::new(w).with_join(Join::Round).with_caps(Cap::Round);
                    flat.push(Op::Draw(Shape2::Pen(q.clone(), pen(2.4)), Paint::Solid(Color::BLACK), shade, (0.16 * a) as f32));
                    let (body, rim) = if lum(m.color) > 0.5 { (m.color, AlphaColor::from_rgb8(0x12, 0x13, 0x18)) } else { (m.color, Color::WHITE) };
                    flat.push(Op::Draw(Shape2::Pen(q.clone(), pen(2.2)), Paint::Solid(rim), place, a as f32));
                    flat.push(Op::Draw(Shape2::Path(q.clone()), Paint::Solid(body), place, a as f32));
                    inner = (place * q).bounding_box();
                }
                tip = Some(at);
            }
            Look::Label => tag = seat_at(edge),
            _ if marker => tag = seat_at(inner.union(edge)),
            _ => {}
        }
        if let (Some(r), Some(l)) = (tag, &m.label) {
            let b = if matches!(m.look, Look::Label) { edge } else { inner };
            let q0 = brink(b, Point::new(r.center().x.clamp(b.x0, b.x1), r.center().y.clamp(b.y0, b.y1)), r.center());
            let q1 = brink(r, Point::new(q0.x.clamp(r.x0 + r.height() * 0.3, r.x1 - r.height() * 0.3), q0.y.clamp(r.y0, r.y1)), q0);
            let come = if m.look == Look::Label { landing(late(0.3, 1.0)) } else { landing(late(0.45, 1.25)) };
            if !matches!(m.look, Look::Arrow) && (q0 - q1).hypot() > 6.0 * u {
                let q0 = if m.look == Look::Label { q0 + unit(b.center() - q0) * 4.0 * u } else { q0 };
                let mut line = BezPath::new();
                line.move_to(q0);
                line.line_to(q1);
                let part = trim(&line, soft(late(0.0, 0.5)));
                let wide = 3.5 * u;
                if m.case {
                    flat.push(Op::Draw(Shape2::Pen(part.clone(), Stroke::new(wide + 3.0 * u)), Paint::Solid(Color::BLACK), Affine::IDENTITY, 0.28 * alpha as f32));
                }
                flat.push(Op::Draw(Shape2::Pen(part, Stroke::new(wide)), Paint::Solid(m.color), Affine::IDENTITY, alpha as f32));
                p.kept.push((line, wide));
                if m.look == Look::Label {
                    let dot = 7.5 * u * landing(late(0.0, 0.25));
                    flat.push(Op::Draw(Shape2::Path(Circle::new(q0, dot + 3.0 * u).to_path(0.05)), Paint::Solid(m.ink), Affine::IDENTITY, alpha as f32));
                    flat.push(Op::Draw(Shape2::Path(Circle::new(q0, dot).to_path(0.05)), Paint::Solid(m.color), Affine::IDENTITY, alpha as f32));
                    tip = Some(q0);
                }
            }
            let a = (alpha * come) as f32;
            let place = Affine::translate(r.center().to_vec2()) * Affine::scale(0.88 + 0.12 * come) * Affine::translate(-r.center().to_vec2());
            let round = (r.height() / 2.0).min(20.0 * u);
            flat.push(Op::Draw(Shape2::Shadow(r + Vec2::new(0.0, 6.0 * u), round as f32, (11.0 * u) as f32, false), Paint::Solid(Color::BLACK), place, a * 0.22));
            flat.push(Op::Draw(Shape2::Path(RoundedRect::from_rect(r, round).to_path(0.05)), Paint::Solid(m.color.with_alpha(1.0)), place, a));
            let ink = l.glyphs.iter().map(|g| g.rect).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
            let move_ = place * Affine::translate(r.center() - ink.center());
            flat.extend(l.glyphs.iter().map(|g| Op::Draw(Shape2::Glyphs(g.clone()), Paint::Solid(m.ink), move_, a)));
        }
        let kept = std::mem::take(&mut p.kept);
        let _ = p.turn;
        out.marks.push(Drawn { mark: n, alpha, done, target: s.shown(), inner, lines: kept, tag, tip });
        if !p.ops.is_empty() {
            top.extend(p.wrapped());
        }
        top.append(&mut flat);
    }
    under.sort_by_key(|u| std::cmp::Reverse(u.0));
    for (at, ops) in under {
        let n = ops.len();
        out.ops.splice(at..at, ops);
        let go = |v: &mut usize| if *v > at || *v == at && *v > start { *v += n };
        for f in &mut out.facts[first..] {
            go(&mut f.ops.0);
            go(&mut f.ops.1);
            go(&mut f.ops.2);
        }
        out.pieces.iter_mut().for_each(|p| {
            go(&mut p.0);
            go(&mut p.1);
        });
    }
    let from = out.ops.len();
    out.ops.append(&mut low);
    for (_, r, src, z, a, _) in lenses {
        let copy: Vec<Op> = out.ops[start..from].to_vec();
        let zoom = Affine::translate(r.center().to_vec2()) * Affine::scale(z) * Affine::translate(-src.to_vec2());
        let shape = RoundedRect::from_rect(r, r.width().min(r.height()) / 2.0).to_path(0.05);
        let a = a as f32;
        out.ops.push(Op::Draw(Shape2::Shadow(r + Vec2::new(0.0, 14.0 * u), (r.width().min(r.height()) / 2.0) as f32, (22.0 * u) as f32, false), Paint::Solid(Color::BLACK), Affine::IDENTITY, a * 0.38));
        out.ops.push(Op::Layer(a));
        out.ops.push(Op::Clip(shape.clone(), Affine::IDENTITY));
        zoomed(&copy, zoom, &mut out.ops);
        out.ops.extend([Op::Pop, Op::Pop]);
        out.ops.push(Op::Draw(Shape2::Pen(shape.clone(), Stroke::new(9.0 * u)), Paint::Solid(Color::WHITE), Affine::IDENTITY, a));
        out.ops.push(Op::Draw(Shape2::Pen(RoundedRect::from_rect(r.inflate(4.5 * u, 4.5 * u), (r.width().min(r.height())) / 2.0 + 4.5 * u).to_path(0.05), Stroke::new(1.5 * u)), Paint::Solid(Color::BLACK), Affine::IDENTITY, a * 0.25));
    }
    out.ops.append(&mut top);
    out.over.push((from, out.ops.len()));
}

fn brink(b: Rect, from: Point, to: Point) -> Point {
    let d = to - from;
    let reach = |p: f64, v: f64, lo: f64, hi: f64| if v > 1e-9 { (hi - p) / v } else if v < -1e-9 { (lo - p) / v } else { f64::MAX };
    from + d * reach(from.x, d.x, b.x0, b.x1).min(reach(from.y, d.y, b.y0, b.y1)).clamp(0.0, 1.0)
}

fn zoomed(ops: &[Op], z: Affine, out: &mut Vec<Op>) {
    let c = z.as_coeffs();
    let mut deep = 0;
    let mut hold = 0;
    for op in ops {
        let op = op.clone();
        let next = match &op {
            Op::Pop => deep - 1,
            Op::Draw(..) | Op::Frost(..) => deep,
            _ => deep + 1,
        };
        out.push(if hold > 0 { op } else {
            match op {
                Op::Tilt(m) => {
                    hold = next;
                    Op::Tilt([
                        c[0] * m[0] + c[4] * m[6], c[0] * m[1] + c[4] * m[7], c[0] * m[2] + c[4] * m[8],
                        c[3] * m[3] + c[5] * m[6], c[3] * m[4] + c[5] * m[7], c[3] * m[5] + c[5] * m[8],
                        m[6], m[7], m[8],
                    ])
                }
                Op::Blur(k, t) => Op::Blur(k, z * t),
                Op::Glow(n, k, t) => Op::Glow(n, k, z * t),
                Op::Clip(p, t) => Op::Clip(p, z * t),
                Op::Blend(b, a, p, t) => Op::Blend(b, a, p, z * t),
                Op::Frost(p, k, t) => Op::Frost(p, k, z * t),
                Op::Draw(s, p, t, a) => Op::Draw(s, p, z * t, a),
                op => op,
            }
        });
        deep = next;
        if hold > 0 && deep < hold {
            hold = 0;
        }
    }
}

pub fn schema() -> serde_json::Value {
    serde_json::json!({
        "use": "<mark on=\"'10 minutes'\" look=\"ring\" hand/> anywhere in the scene. Or around words in a text: only <mark look=\"ring\">10 minutes</mark>. No numbers: place, size, line breaks and movement follow the target in every frame",
        "on": {"#id or .class": "an element, a part of an <svg>, a <thing> part (#lamp-head), an object or joint inside <world>; a class with several takes all together", "'a phrase'": "these words, in any text. 'a phrase' 2 is the second place they stand. #title 'a phrase' looks only in #title", "#list row 2": "also column 2, line 2 (of a text), number 2 (the second number in it)", "#photo 60% 30% 12% 8%": "left, top, width, height of a place in a picture or video, in % of the picture itself, also when it is cropped. postyframes where photo.jpg finds these numbers"},
        "look": LOOKS,
        "at": "seconds, spoken words, or #id stops / #id starts. Left out: when the target has arrived",
        "until": "seconds or spoken words. Left out: it leaves with its target",
        "time": "seconds it takes to draw itself",
        "hand": "drawn by hand instead of clean",
        "label": "words beside it; the free side is found by itself",
        "side": ["left", "right", "top", "bottom"],
        "room": "px between target and mark",
        "color": "a colour. Left out: --accent, or one that shows on this ground",
        "size": "px of the label", "width": "px of the line", "zoom": "of the magnifier, default 2", "dim": "0 to 1, of the spotlight",
        "check": "postyframes facts film.html --at 2.5 tells where each mark stands and what it touches"
    })
}
