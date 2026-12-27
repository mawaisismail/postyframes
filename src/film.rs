mod table;

use crate::{
    figures,
    formula::{self, Live, Names, Now},
    sound::{self, Cue, EFFECTS, Source, Speech},
    voice,
    css::{self, Decl, Sheet},
    clip::{self, Clip, Wish},
    ramp::Ramp,
    vector::{self, Attrs, Drawing, Group, Ink, Pen, Piece},
    style::{self, ANIMATED, Align, Anim, Color, Cut, Ease, Style, Tf, Units, apply, base_layout, seconds, transform},
};
use parley::{BaseDirection, OverflowWrap, WordBreak,
    AlignmentOptions, FontContext, FontFamily, FontFeatures, FontStyle, FontWeight, LayoutContext, LineHeight, PositionedLayoutItem, StyleProperty, TextWrapMode,
    fontique::{Blob, FamilyId},
};
use scraper::{ElementRef, Html, Selector, node::Node as Dom};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};
use taffy::{AvailableSpace, TaffyTree};
use vello_cpu::{Pixmap, color::PremulRgba8, kurbo::{Affine, Point, Rect, Shape}, peniko::FontData};

#[path = "story.rs"]
pub mod story;

#[derive(Clone, Debug)]
pub struct Problem {
    pub error: bool,
    pub code: &'static str,
    pub text: String,
    pub place: String,
    pub time: Option<(f64, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub at: f64,
    pub opacity: Option<f64>,
    pub tf: Option<Vec<Tf>>,
    pub own: [Option<Tf>; 3],
    pub color: Option<Color>,
    pub ground: Option<Color>,
    pub blur: Option<f64>,
    pub cut: Option<Cut>,
    pub draw: Option<f64>,
    pub size: [Option<style::Side>; 2],
}

#[derive(Clone, Debug)]
pub struct Frames(pub Vec<Frame>);

#[derive(Clone, Debug)]
pub struct Move {
    pub anim: Anim,
    pub frames: Arc<Frames>,
}

pub const WITHIN: usize = usize::MAX;

fn tints(moves: &[Move], from: usize) -> Vec<(usize, Move)> {
    let only = |m: &Move| (from, Move { anim: m.anim.clone(), frames: Arc::new(Frames(m.frames.0.iter().map(|f| Frame { at: f.at, color: f.color, ..Default::default() }).collect())) });
    moves.iter().filter(|m| m.frames.0.iter().any(|f| f.color.is_some())).map(only).collect()
}

#[derive(Clone)]
pub struct Glyphs {
    pub fade: f32,
    pub line: f64,
    pub ink: Rect,
    pub font: FontData,
    pub tag: u64,
    pub size: f32,
    pub coords: Vec<i16>,
    pub skew: bool,
    pub bold: bool,
    pub glyphs: Vec<vello_cpu::Glyph>,
    pub rect: Rect,
    pub span: usize,
    pub part: usize,
    pub underline: Option<Rect>,
    pub struck: Option<Rect>,
    pub row: usize,
    pub at: Arc<[(u32, u32)]>,
    pub long: u32,
    pub said: u32,
}

pub struct Span {
    pub style: Style,
    pub moves: Vec<Move>,
    pub looks: Vec<(f64, Style)>,
}

#[derive(Default)]
pub struct Acts {
    pub from: f64,
    pub to: f64,
    pub beat: f64,
    pub looks: Vec<(f64, Style)>,
    pub spots: Vec<(f64, Rect)>,
    pub texts: Vec<(f64, Text)>,
}

fn between<T>(all: &[(f64, T)], t: f64, beat: f64, far: impl Fn(&T, &T) -> f64) -> Option<(usize, f64)> {
    let i = all.partition_point(|s| s.0 <= t + 1e-6).max(1) - 1;
    let k = (t - all.get(i)?.0) / beat;
    let near = |i: usize| all.get(i + 1).is_some_and(|n| n.0 - all[i].0 < beat * 1.5);
    if !(0.001..1.0).contains(&k) || !near(i) {
        return Some((i, 0.0));
    }
    let long = far(&all[i].1, &all[i + 1].1);
    let steady = i > 0 && near(i - 1) && far(&all[i - 1].1, &all[i].1) * 3.0 + 1.0 >= long || near(i + 1) && far(&all[i + 1].1, &all[i + 2].1) * 3.0 + 1.0 >= long;
    Some((i, if steady { k } else { 0.0 }))
}

fn apart(a: &Style, b: &Style) -> f64 {
    if a.tf.len() != b.tf.len() || a.own != b.own || a.hidden != b.hidden {
        return f64::INFINITY;
    }
    a.tf.iter().zip(&b.tf).map(|(a, b)| match (*a, *b) {
        (Tf::Move(style::Len::Px(a), style::Len::Px(b)), Tf::Move(style::Len::Px(c), style::Len::Px(d))) => (a - c).hypot(b - d),
        (Tf::Scale(a, b), Tf::Scale(c, d)) => 100.0 * (a - c).abs().max((b - d).abs()),
        (Tf::Rotate(a), Tf::Rotate(b)) => (a - b).abs(),
        (Tf::Skew(a, b), Tf::Skew(c, d)) => (a - c).abs().max((b - d).abs()),
        _ => f64::INFINITY,
    }).fold(100.0 * (a.opacity - b.opacity).abs(), f64::max)
}

impl Node {
    pub fn here(&self, t: f64) -> bool {
        self.acts.as_ref().is_none_or(|k| t >= k.from - 1e-6 && t < k.to - 1e-6)
    }

    pub fn look(&self, t: f64) -> std::borrow::Cow<'_, Style> {
        use std::borrow::Cow;
        let Some((k, (i, p))) = self.acts.as_ref().and_then(|k| between(&k.looks, t, k.beat, apart).map(|x| (k, x))) else { return Cow::Borrowed(&self.style) };
        let now = &k.looks[i].1;
        if p <= 0.0 {
            return Cow::Borrowed(now);
        }
        let next = &k.looks[i + 1].1;
        let mix = |a: f64, b: f64| a + (b - a) * p;
        let px = |a: style::Len, b: style::Len| match (a, b) {
            (style::Len::Px(a), style::Len::Px(b)) => style::Len::Px(mix(a, b)),
            _ => a,
        };
        let mut out = now.clone();
        out.opacity = mix(now.opacity, next.opacity);
        out.tf = now.tf.iter().zip(&next.tf).map(|(a, b)| match (*a, *b) {
            (Tf::Move(a, b), Tf::Move(c, d)) => Tf::Move(px(a, c), px(b, d)),
            (Tf::Scale(a, b), Tf::Scale(c, d)) => Tf::Scale(mix(a, c), mix(b, d)),
            (Tf::Rotate(a), Tf::Rotate(b)) => Tf::Rotate(mix(a, b)),
            (Tf::Skew(a, b), Tf::Skew(c, d)) => Tf::Skew(mix(a, c), mix(b, d)),
            (a, _) => a,
        }).collect();
        Cow::Owned(out)
    }

    pub fn spot(&self, t: f64) -> Rect {
        let far = |a: &Rect, b: &Rect| (a.x0 - b.x0).abs().max((a.y0 - b.y0).abs()).max((a.x1 - b.x1).abs()).max((a.y1 - b.y1).abs());
        let Some((k, (i, p))) = self.acts.as_ref().and_then(|k| between(&k.spots, t, k.beat, far).map(|x| (k, x))) else { return self.rect };
        let a = k.spots[i].1;
        if p <= 0.0 || !k.texts.is_empty() {
            return a;
        }
        let b = k.spots[i + 1].1;
        let mix = |a: f64, b: f64| a + (b - a) * p;
        Rect::new(mix(a.x0, b.x0), mix(a.y0, b.y0), mix(a.x1, b.x1), mix(a.y1, b.y1))
    }

    pub fn title(&self, t: f64) -> std::borrow::Cow<'_, str> {
        let many = self.acts.as_ref().is_some_and(|k| !k.texts.is_empty());
        match (self.text(t).filter(|_| many), self.label.find(" \"")) {
            (Some(x), Some(i)) => format!("{} \"{}\"", &self.label[..i], short(&x.words)).into(),
            _ => self.label.as_str().into(),
        }
    }

    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let first = if let Kind::Text(x) = &self.kind { Some(x) } else { None };
        first.into_iter().chain(self.acts.iter().flat_map(|k| k.texts.iter().map(|x| &x.1)))
    }

    pub fn text(&self, t: f64) -> Option<&Text> {
        let Kind::Text(x) = &self.kind else { return None };
        Some(self.acts.as_ref().and_then(|k| formula::step(&k.texts, t)).unwrap_or(x))
    }
}

enum Change {
    Lay(taffy::Style),
    Words(Draft, Style),
}

struct Life {
    id: String,
    born: Option<f64>,
    gone: Option<f64>,
    was: Option<String>,
}

fn life(e: ElementRef) -> Option<Life> {
    let v: Vec<&str> = e.value().attr("data-pf")?.split(' ').collect();
    let [id, born, gone, was] = v[..] else { return None };
    Some(Life { id: id.into(), born: formula::local(born), gone: formula::local(gone), was: (was != "-").then(|| was.into()) })
}

pub struct Count {
    pub delay: f64,
    pub steps: Vec<Vec<Glyphs>>,
}

pub struct Text {
    pub words: String,
    pub lines: Vec<std::ops::Range<usize>>,
    pub glyphs: Vec<Glyphs>,
    pub spans: Vec<Span>,
    pub stagger: Vec<f64>,
    pub split: bool,
    pub count: Option<Count>,
    pub fit: bool,
    pub caret: Option<(f64, f64, f64)>,
}

pub enum Kind {
    Lottie(crate::lottie::Lottie),
    Box,
    Text(Text),
    Image(Arc<clip::Pic>, u64),
    Drawing(Drawing),
    Clip(Clip),
}

pub struct Node {
    pub key: String,
    pub label: String,
    pub style: Style,
    pub moves: Vec<Move>,
    pub rect: Rect,
    pub kids: Vec<usize>,
    pub parents: Vec<usize>,
    pub kind: Kind,
    pub quiet: bool,
    pub face: bool,
    pub head: bool,
    pub join: Option<String>,
    pub depth: Option<f64>,
    pub shutter: Option<f64>,
    pub flight: Option<Flight>,
    pub dom: Option<(ego_tree::NodeId, u8)>,
    pub track: Option<Box<story::Track>>,
    pub hand: Vec<story::Leg>,
    pub since: f64,
    pub board: bool,
    pub called: bool,
    pub acts: Option<Box<Acts>>,
    pub page: u32,
}

#[derive(Clone, Debug)]
pub struct Flight {
    pub line: Vec<(f64, f64, f64, f64)>,
    pub at: f64,
    pub time: f64,
    pub ease: Ease,
    pub turn: bool,
    pub repeat: bool,
    pub tip: bool,
}

impl Flight {
    pub fn spot(&self, t: f64) -> (f64, f64, f64) {
        let x = (t - self.at) / self.time.max(1e-6);
        let x = if self.repeat && x > 0.0 { x.fract() } else { x.min(1.0) };
        let p = self.ease.at(x).clamp(0.0, 1.0);
        let i = self.line.partition_point(|s| s.0 < p).clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let k = if b.0 > a.0 { (p - a.0) / (b.0 - a.0) } else { 0.0 };
        let turn = (b.3 - a.3 + 540.0).rem_euclid(360.0) - 180.0;
        (a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k, a.3 + turn * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Spot(f64, f64),
    Node(usize),
    Part(usize, usize, usize),
}

#[derive(Clone, Debug)]
pub struct Look {
    pub at: f64,
    pub time: f64,
    pub zoom: Option<f64>,
    pub aim: Option<Aim>,
    pub ease: Ease,
    pub shake: f64,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Enter {
    Cut,
    Fade,
    Push,
    Lift,
    Zoom,
    Wipe,
    Open,
    Slide,
    Close,
    Flip,
    Clock,
    Blinds,
    Flash,
    Blur,
    Glitch,
    Split,
    Ripple,
    Whip,
    Dissolve,
    Grow,
    Into,
    Cells,
}

pub const CHANGES: &str = "cut, fade, push, slide, lift, wipe, zoom, open, close, flip, clock, blinds, flash, blur, glitch, split, ripple, whip, dissolve, grow, into or cells";

pub struct Scene {
    pub id: String,
    pub start: f64,
    pub dur: f64,
    pub enter: Enter,
    pub over: f64,
    pub nodes: Vec<Node>,
    pub drift: f64,
    pub looks: Vec<Look>,
    pub way: (f64, f64),
    pub spot: Option<(f64, f64)>,
    pub tint: Option<Color>,
    pub marks: Vec<crate::marks::Mark>,
    pub steam: Vec<crate::vapor::Steam>,
    pub named: Vec<(String, usize)>,
    pub canvas: Option<Rect>,
    pub story: Vec<story::Told>,
    pub leaves: Option<usize>,
    pub out_of: Option<String>,
    pub rush: (f64, f64),
    pub turns: Vec<(usize, usize, f64, f64)>,
    pub frame: Option<(Rect, f64, Option<Color>)>,
}

pub struct Film {
    pub w: u16,
    pub h: u16,
    pub fps: u32,
    pub dur: f64,
    pub back: f64,
    pub scenes: Vec<Scene>,
    pub cues: Vec<Cue>,
    pub songs: Vec<crate::pulse::Song>,
    pub said: Vec<(String, f64, f64)>,
    pub captioned: Vec<(String, f64, f64)>,
    pub grain: f64,
    pub shutter: Option<f64>,
    pub clear: bool,
    pub notes: Vec<Problem>,
    pub moments: Vec<crate::cause::Moment>,
    pub causes: Vec<crate::cause::Cause>,
    pub pledges: Vec<crate::expect::Pledge>,
    pub falls: Vec<(usize, crate::physics::Told)>,
    pub credits: Vec<String>,
    pub retired: Option<String>,
    pub lang: String,
    pub name: Option<String>,
    pub posts: Vec<&'static str>,
    pub loud: bool,
}

pub const PACKED: [&[u8]; 5] = [
    include_bytes!("../assets/fonts/Inter.ttf"),
    include_bytes!("../assets/fonts/BricolageGrotesque.ttf"),
    include_bytes!("../assets/fonts/InstrumentSerif-Regular.ttf"),
    include_bytes!("../assets/fonts/InstrumentSerif-Italic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono.ttf"),
];

const SILENT: [&str; 9] = ["steam", "moves", "style", "voice", "audio", "sound", "camera", "story", crate::marks::TAG];
const INLINE: [&str; 20] = ["s", "del", "span", "b", "strong", "em", "i", "a", "br", "u", "mark", "small", "code", "kbd", "q", "time", "cite", "abbr", "sub", "sup"];
const BLOCK: [&str; 43] = ["world", "lottie", "captions", "div", "section", "header", "footer", "nav", "main", "article", "aside", "address", "h1", "h2", "h3", "h4", "h5", "h6", "p", "ul", "ol", "li", "img", "figure", "figcaption", "blockquote", "scene", "label", "svg", "video", "pre", "hr", "button", "dl", "dt", "dd", "table", "thead", "tbody", "tfoot", "tr", "td", "th"];

const SIZES: [&str; 15] = ["cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "d", "points"];

pub fn inline(tag: &str) -> bool {
    INLINE.contains(&tag)
}

pub fn silent(tag: &str) -> bool {
    SILENT.contains(&tag)
}

pub fn known(tag: &str) -> bool {
    BLOCK.contains(&tag) || INLINE.contains(&tag)
}

fn defaults(tag: &str) -> &'static str {
    match tag {
        "scene" => "position:absolute; inset:0; display:flex; flex-direction:column; justify-content:center; gap:0.8em; padding:9vw; overflow:hidden",
        "h1" => "font-size:2.5em; font-weight:800; line-height:1.04; letter-spacing:-0.025em; text-wrap:balance",
        "h2" => "font-size:1.7em; font-weight:700; line-height:1.1; letter-spacing:-0.02em; text-wrap:balance",
        "h3" => "font-size:1.25em; font-weight:700; line-height:1.2; letter-spacing:-0.01em; text-wrap:balance",
        "h5" => "font-size:0.85em; font-weight:700; line-height:1.25; text-wrap:balance",
        "h6" => "font-size:0.75em; font-weight:700; line-height:1.25; text-wrap:balance",
        "b" | "strong" | "dt" => "font-weight:700",
        "td" => "padding:0.3em 0.6em",
        "th" => "padding:0.3em 0.6em; font-weight:700",
        "hr" => "width:100%; height:0.06em; flex-shrink:0; background:currentColor",
        "button" => "display:flex; align-items:center; justify-content:center; padding:0.5em 1em; border-radius:0.4em; background:rgba(128, 128, 128, 0.25)",
        "em" | "i" | "cite" | "address" => "font-style:italic",
        "u" => "text-decoration:underline",
        "s" | "del" => "text-decoration:line-through",
        "small" | "figcaption" => "font-size:0.75em",
        "sub" | "sup" => "font-size:0.65em",
        "code" | "pre" | "kbd" => "font-family: monospace",
        _ => "",
    }
}

pub struct Fonts {
    cx: FontContext,
    lx: LayoutContext<[u32; 2]>,
    tags: HashMap<u64, u64>,
    known: HashMap<String, bool>,
    rows: Vec<std::ops::Range<usize>>,
    lost: Vec<(char, String)>,
    signs: HashMap<char, Option<String>>,
    needs: std::collections::HashSet<(u64, char)>,
    rtl: bool,
    lang: Option<parley::Language>,
}

pub struct Loader<'a> {
    dir: &'a Path,
    pub w: f64,
    pub h: f64,
    fps: u32,
    sheet: Sheet,
    fonts: Fonts,
    problems: Vec<Problem>,
    boxes: Vec<(char, String, String, String)>,
    credits: Vec<String>,
    tree: TaffyTree<usize>,
    pub nodes: Vec<Node>,
    ids: Vec<taffy::NodeId>,
    seats: HashMap<ego_tree::NodeId, table::Seat>,
    seated: Vec<(usize, table::Seat)>,
    texts: HashMap<usize, Draft>,
    images: HashMap<PathBuf, Option<(Arc<clip::Pic>, u64)>>,
    total: f64,
    waits: Vec<crate::cues::Later>,
    sounding: Option<Vec<crate::spot::Want>>,
    wrote: sound::Written,
    circle: bool,
    called: String,
    here: usize,
    pub said: Vec<(String, f64, f64)>,
    deaf: bool,
    captioned: Vec<(String, f64, f64)>,
    names: Names,
    scene: (f64, f64),
    cues: Vec<Cue>,
    pub named: Vec<(String, usize)>,
    pub wrapped: Vec<(String, usize, String, usize)>,
    pub later: Vec<(String, usize, crate::marks::When)>,
    letters: Vec<((u32, u32), Rect)>,
    before: Vec<(String, Rect)>,
    flights: Vec<(usize, String, f64, [Option<String>; 4], bool, bool)>,
    auto: (bool, f64),
    wishes: Vec<crate::physics::Wish>,
    falls: Vec<(usize, crate::physics::Told)>,
    count: usize,
    worn: Option<String>,
    changes: Vec<(f64, usize, Change)>,
    past: HashMap<String, (usize, f64, String)>,
    gone: std::collections::HashSet<ego_tree::NodeId>,
    sizes: HashMap<ego_tree::NodeId, (f32, f32)>,
    ghost: bool,
    strange: bool,
    plain: Option<Html>,
    trims: Vec<Trim>,
    raw: &'a str,
    ol_at: usize,
    apart: HashMap<ego_tree::NodeId, String>,
    posts: Vec<&'static str>,
    frames: HashMap<ego_tree::NodeId, HashMap<String, Vec<ego_tree::NodeId>>>,
}

struct Draft {
    text: String,
    runs: Vec<(std::ops::Range<usize>, usize, usize)>,
    spans: Vec<Span>,
    stagger: Vec<f64>,
    split: bool,
    count: Option<(f64, f64, f64, f64, String, String, usize, (Option<char>, figures::Side), Ease)>,
    fit: usize,
}

impl Draft {
    fn sign(&mut self, sign: char, span: usize) {
        let at = self.text.len();
        self.text.push(sign);
        self.runs.push((at..self.text.len(), span, 0));
    }

    fn copy(&self) -> Draft {
        Draft { text: self.text.clone(), runs: self.runs.clone(), spans: self.spans.iter().map(Span::copy).collect(), stagger: self.stagger.clone(), split: self.split, count: self.count.clone(), fit: self.fit }
    }
}

impl Span {
    fn copy(&self) -> Span {
        Span { style: self.style.clone(), moves: self.moves.clone(), looks: self.looks.clone() }
    }
}

impl Text {
    fn copy(&self) -> Text {
        Text { words: self.words.clone(), glyphs: self.glyphs.clone(), spans: self.spans.iter().map(Span::copy).collect(), stagger: self.stagger.clone(), split: self.split, count: None, caret: None, lines: self.lines.clone(), fit: self.fit }
    }
}

type Kin = (String, [f64; 5], [bool; 6], u8, Option<style::Sit>, Option<parley::WordBreak>, Option<bool>);

fn kin(s: &Style) -> Kin {
    (s.family.clone(), [s.size, s.weight as f64, s.line as f64, s.spacing as f64, s.lift], [s.italic, s.nowrap, s.balance, s.tabular, s.underline, s.struck], s.case * 4 + s.align as u8, s.sits, s.breaks, s.rtl)
}

pub fn attr_seconds(e: ElementRef, name: &str) -> Result<Option<f64>, String> {
    e.value().attr(name).map(|v| v.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).map_or_else(|| seconds(v), Ok).map_err(|m| format!("{name}: {m}"))).transpose()
}

fn open(e: ElementRef) -> Result<Option<f64>, String> {
    e.value().attr("shutter").map(|v| v.trim().parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or(format!("shutter=\"{v}\" is the share of a frame in which movement blurs, from 0 to 1: 0 is sharp, 0.5 is like a film camera, 1 is the whole frame"))).transpose()
}

fn tidy(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

const POINTERS: [(&str, &str); 4] = [("mouse-pointer", ""), ("mouse-pointer-2", ""), ("mouse-pointer-click", "38% 38%"), ("pointer", "")];

fn named(e: ElementRef) -> String {
    let v = e.value();
    let said = short(&e.text().collect::<String>());
    match (v.id(), v.classes().next()) {
        (Some(i), _) => format!("<{} id=\"{i}\">", v.name()),
        (_, Some(c)) => format!("<{} class=\"{c}\">{}", v.name(), if said.is_empty() { said } else { format!(" ({said})") }),
        _ => format!("<{}>{}", v.name(), if said.is_empty() { said } else { format!(" ({said})") }),
    }
}

fn traced(cues: &mut [Cue], raw: &str) {
    let all: Vec<(usize, String, HashMap<String, String>)> = raw.match_indices("<sound").filter_map(|(at, _)| {
        let end = crate::tags::tag_end(raw, at)?;
        let own = crate::tags::attrs(raw, at, end).into_iter().map(|a| (a.name.to_lowercase(), raw[a.value].to_string())).collect();
        let text = raw[at..end].trim_end_matches('>').trim_end_matches('/').trim_end();
        Some((crate::tags::line(raw, at), format!("{text}/>"), own))
    }).collect();
    for c in cues.iter_mut().filter(|c| c.from.before == "Write: " && c.from.text.starts_with("<sound ")) {
        let text = c.from.text.clone();
        let Some(end) = crate::tags::tag_end(&text, 0) else { continue };
        let own: Vec<(String, String)> = crate::tags::attrs(&text, 0, end).into_iter().map(|a| (a.name, text[a.value].to_string())).collect();
        let holds = |all: &HashMap<String, String>, free: bool| own.len() == all.len() && own.iter().all(|(k, v)| all.get(k).is_some_and(|w| w == v || free && w.contains('{') && !matches!(k.as_str(), "volume" | sound::OVER)));
        if all.iter().any(|a| holds(&a.2, false)) {
            continue;
        }
        let mut near = all.iter().filter(|a| holds(&a.2, true));
        if let (Some(one), None) = (near.next(), near.next()) {
            c.from.before = format!("In line {}, which makes this sound, write: ", one.0);
            c.from.text.clone_from(&one.1);
        }
    }
}

fn written(e: ElementRef) -> String {
    let first = |k: &str| ["src", "name", "make", "voice"].iter().position(|w| *w == k).unwrap_or(9);
    let mut own: Vec<(&str, &str)> = e.value().attrs().collect();
    own.sort_by_key(|a| first(a.0));
    let all: String = own.into_iter().filter(|a| !a.0.starts_with("data-pf")).map(|(k, v)| (k, if k == "at" { e.value().attr("data-pf-at").unwrap_or(v) } else { v })).map(|(k, v)| if v.is_empty() { format!(" {k}") } else { format!(" {k}=\"{v}\"") }).collect();
    format!("<{}{all}/>", e.value().name())
}

pub fn bare(e: ElementRef) -> String {
    let v = e.value();
    if let (Some(side), Some(up)) = (v.attr(crate::sides::MARK), e.parent().and_then(ElementRef::wrap)) {
        return if side == "words" { bare(up) } else { format!("{}::{side}", bare(up)) };
    }
    if v.id().is_none() && v.classes().any(|c| c == "pf-cap") {
        return "captions".into();
    }
    v.id().map(|i| format!("#{i}")).or_else(|| v.classes().next().map(|c| format!(".{c}"))).unwrap_or_else(|| v.name().to_string())
}

fn lines<K: Copy + Eq + std::hash::Hash>(shapes: &[Option<K>], tags: &[(Option<K>, usize)]) -> Vec<Option<usize>> {
    let mut there: HashMap<K, Vec<usize>> = HashMap::new();
    tags.iter().for_each(|(k, line)| if let Some(k) = k { there.entry(*k).or_default().push(*line) });
    let mut many: HashMap<K, usize> = HashMap::new();
    let place: Vec<Option<(K, usize)>> = shapes.iter().map(|k| k.map(|k| {
        let n = many.entry(k).or_default();
        *n += 1;
        (k, *n - 1)
    })).collect();
    place.into_iter().map(|p| p.and_then(|(k, n)| there.get(&k).filter(|l| l.len() == many[&k]).map(|l| l[n]))).collect()
}

fn names(root: ElementRef, raw: &str) -> HashMap<ego_tree::NodeId, String> {
    let all: Vec<ElementRef> = root.descendants().filter_map(ElementRef::wrap).filter(|e| !SILENT.contains(&e.value().name())).collect();
    let mut many: HashMap<&str, usize> = HashMap::new();
    let mut alike: HashMap<(&str, &str), usize> = HashMap::new();
    let kinds: Vec<Option<(&str, &str)>> = all.iter().map(|e| e.value().id().is_none().then(|| (e.value().name(), e.value().attr("class").unwrap_or("")))).collect();
    all.iter().for_each(|e| e.value().classes().for_each(|c| *many.entry(c).or_default() += 1));
    kinds.iter().flatten().for_each(|k| *alike.entry(*k).or_default() += 1);
    let tree = crate::tree::read(raw);
    let breaks = crate::tags::Lines::of(raw);
    let tags: Vec<(Option<(&str, &str)>, usize)> = tree.tags.iter().map(|t| (t.get("id").is_none().then(|| (t.name.as_str(), t.get("class").unwrap_or(""))), breaks.at(t.open.start))).collect();
    let mut out = HashMap::new();
    for ((e, kind), line) in all.iter().zip(&kinds).zip(lines(&kinds, &tags)) {
        let v = e.value();
        if v.id().is_some() || v.attr(crate::sides::MARK).is_some() || v.name() == "scene" || v.classes().any(|c| c.starts_with("pf-")) {
            continue;
        }
        if let Some(c) = v.classes().find(|c| many[c] == 1) {
            out.insert(e.id(), format!(".{c}"));
            continue;
        }
        let says = e.children().any(|c| c.value().as_text().is_some_and(|t| !t.trim().is_empty()));
        if says || kind.is_some_and(|k| alike[&k] < 2) && v.classes().next().is_none() {
            continue;
        }
        if let Some(line) = line {
            out.insert(e.id(), format!("{} (line {line})", bare(*e)));
        }
    }
    out
}

pub fn short(s: &str) -> String {
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 32 { t.chars().take(30).collect::<String>().trim_end().to_string() + "…" } else { t }
}

fn weight_key(d: &Decl) -> u8 {
    match d.name.as_str() {
        "font-size" | "color" => 0,
        _ => 1,
    }
}

pub fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

impl Loader<'_> {
    fn ol_line(&mut self) -> Option<usize> {
        let lower = self.raw[self.ol_at..].to_ascii_lowercase();
        let mut off = 0;
        while let Some(i) = lower[off..].find("<ol") {
            let pos = off + i;
            let next = lower.as_bytes().get(pos + 3).copied();
            if next.is_some_and(|b| b == b'>' || b.is_ascii_whitespace()) {
                let abs = self.ol_at + pos;
                self.ol_at = abs + 3;
                return Some(self.raw[..abs].matches('\n').count() + 1);
            }
            off = pos + 3;
        }
        None
    }

    pub fn fail(&mut self, code: &'static str, place: impl Into<String>, text: impl Into<String>) {
        let mut text: String = text.into();
        if self.deaf && ["voice in this scene", "<voice> in this scene"].iter().any(|w| text.contains(w)) {
            return;
        }
        if let Some(line) = text.split_once("the formula \"").and_then(|(_, r)| r.split_once('"')).and_then(|(f, _)| {
            let mut at = self.raw.match_indices(f).map(|m| m.0);
            at.next().filter(|_| !f.is_empty() && at.next().is_none())
        }) {
            text += &format!(" (line {})", self.raw[..line].matches('\n').count() + 1);
        }
        let p = Problem { error: true, code, text, place: place.into(), time: None };
        if !self.problems.iter().any(|q| q.text == p.text && q.place == p.place) {
            self.problems.push(p);
        }
    }

    fn vars(&self, v: &str, vars: &HashMap<String, String>, depth: u8) -> Result<String, String> {
        let Some(a) = css::bare(v).find("var(") else { return Ok(v.into()) };
        let mut level = 0;
        let end = v[a..].char_indices().find(|(_, c)| {
            level += (*c == '(') as i32 - (*c == ')') as i32;
            *c == ')' && level == 0
        });
        let b = a + end.ok_or(format!("\"{v}\" is missing a bracket"))?.0;
        let (name, fallback) = v[a + 4..b].split_once(',').map_or((&v[a + 4..b], None), |(n, f)| (n, Some(f)));
        let value = vars.get(name.trim()).map(String::as_str).or(fallback).ok_or(format!("{} is not defined", name.trim()))?;
        if depth > 20 {
            return Err(format!("{} refers to itself", name.trim()));
        }
        self.vars(&format!("{}{}{}", &v[..a], value.trim(), &v[b + 1..]), vars, depth + 1)
    }

    fn meets(&self, r: &css::Rule, e: ElementRef) -> bool {
        let plain = |e: ElementRef| self.plain.as_ref().filter(|_| !self.strange).and_then(|d| d.tree.get(e.id())).and_then(ElementRef::wrap).map_or_else(|| r.selector.matches(&e), |p| r.selector.matches(&p));
        match (e.value().attr(crate::sides::MARK), r.side) {
            (None, None) => plain(e),
            (Some("before"), Some(true)) | (Some("after"), Some(false)) => e.parent().and_then(ElementRef::wrap).is_some_and(plain),
            _ => false,
        }
    }

    fn lifted(&self, e: ElementRef) -> bool {
        if !INLINE.contains(&e.value().name()) {
            return false;
        }
        if e.value().attr("data-pf-apart").is_some() {
            return true;
        }
        let said = |name: &str| self.sheet.rules.iter().enumerate().filter(|r| self.meets(r.1, e)).flat_map(|(i, r)| r.decls.iter().map(move |d| ((d.strong, r.weight, i), d))).filter(|x| x.1.name == name).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)).map(|x| x.1.value.trim());
        said("position") == Some("absolute") || e.children().next().is_none() && matches!(said("display"), Some("block" | "flex" | "grid"))
    }

    fn snug(&self, up: Option<usize>, lay: &mut taffy::Style) {
        lay.item_is_table = true;
        let around = up.and_then(|u| self.tree.style(self.ids[u]).ok());
        let stretched = around.is_some_and(|a| matches!(a.flex_direction, taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse) && [taffy::AlignItems::NORMAL, taffy::AlignItems::STRETCH].contains(&a.align_items));
        if lay.align_self.is_none() && stretched {
            lay.align_self = Some(taffy::AlignItems::FLEX_START);
        }
    }

    fn style(&mut self, e: ElementRef, parent: &Style, place: &str) -> (Style, taffy::Style) {
        let mut lay = base_layout();
        let mut s = parent.child();
        let tag = e.value().name();
        if e.value().attr("text-anchor").is_some() {
            s.anchor = None;
        }
        match e.value().attr("dir").filter(|_| tag != "film") {
            None => {}
            Some("rtl") => s.rtl = Some(true),
            Some("ltr") => s.rtl = Some(false),
            Some("auto") => {}
            Some(v) => self.idle(place, format!("dir=\"{v}\" must be ltr or rtl")),
        }
        let rtl = s.rtl.unwrap_or(self.fonts.rtl);
        let mut hits: Vec<(_, usize, &[Decl])> = vec![];
        for (i, r) in self.sheet.rules.iter().enumerate() {
            if self.meets(r, e) {
                hits.push((r.weight, i, &r.decls));
            }
        }
        hits.sort_by_key(|x| (x.0, x.1));
        let mut all: Vec<(Decl, u8)> = css::decls(defaults(tag), 0).unwrap_or_default().into_iter().map(|d| (d, 0)).collect();
        if matches!(tag, "h1" | "h2" | "h3")
            && let Some(line) = crate::lang::leading(&e.text().collect::<String>(), self.fonts.lang.as_ref().is_some_and(|l| l.language() == "ur")) {
            for (d, _) in &mut all {
                match d.name.as_str() {
                    "line-height" => d.value = line.to_string(),
                    "letter-spacing" => d.value = "0em".into(),
                    _ => {}
                }
            }
        }
        let first = all.len();
        all.extend(hits.iter().flat_map(|x| x.2.iter().cloned().map(|d| (d, 1))));
        if let Some(v) = e.value().attr("animation") {
            match css::decls(&format!("animation: {v}"), 0) {
                Ok(d) => drop(all.splice(first..first, d.into_iter().map(|d| (d, 2)))),
                Err((_, m)) => self.fail("style", place, m),
            }
        }
        let worn = self.worn.take();
        match css::decls(worn.as_deref().or(e.value().attr("style")).unwrap_or(""), 0) {
            Ok(d) => all.extend(d.into_iter().map(|d| (d, 2))),
            Err((_, m)) => self.fail("style", place, m),
        }
        all.sort_by_key(|(d, _)| d.strong);
        if all.iter().any(|(d, _)| d.name.starts_with("--")) {
            let mut v = (*s.vars).clone();
            v.extend(all.iter().filter(|(d, _)| d.name.starts_with("--")).map(|(d, _)| (d.name.clone(), d.value.clone())));
            s.vars = Arc::new(v);
        }
        if all.iter().any(|(d, _)| crate::short::known(&d.name)) {
            let mut wide = vec![];
            for (d, from) in all {
                let made = if !crate::short::known(&d.name) || d.value == "inherit" { Ok(vec![d.clone()]) } else { self.vars(&d.value, &s.vars, 0).and_then(|v| crate::short::long(&d, &v, rtl)) };
                match made {
                    Ok(l) => wide.extend(l.into_iter().filter(|x| !crate::short::known(&x.name)).map(|x| (x, from))),
                    Err(m) => self.fail("style", if from == 1 { format!("line {}", d.line) } else { place.to_string() }, format!("{}: {m}", d.name)),
                }
            }
            all = wide;
        }
        all.sort_by_key(|(d, _)| weight_key(d));
        let side = e.value().attr(crate::sides::MARK).is_some();
        for (d, from) in all.iter().filter(|(d, _)| !d.name.starts_with("--") && !(side && d.name == "content")) {
            if d.name.starts_with("transition") {
                if !matches!(d.value.as_str(), "none" | "0s") {
                    let place = if *from == 1 { format!("line {}", d.line) } else { place.to_string() };
                    self.idle(&place, format!("{}: {} does nothing: it waits for a hover or a click, and a film has none, so this movement never comes. Write the movement itself: animation: rise 0.6s soft, or your own @keyframes", d.name, d.value));
                }
                continue;
            }
            let em = if d.name == "font-size" { parent.size } else { s.size };
            let u = Units { em, w: self.w, h: self.h };
            let vars = s.vars.clone();
            let done = self.vars(&d.value, &vars, 0).map(|v| if d.name == "animation" { self.sheet.own_moves(&v) } else { v }).and_then(|v| if v == "inherit" { Ok(()) } else { apply(&mut s, &mut lay, &d.name, &v, &u) });
            if let Err(m) = done {
                let place = if *from == 1 { format!("line {}", d.line) } else { place.to_string() };
                self.fail("style", place, format!("{}: {m}", d.name));
            }
        }
        self.backs(&mut s, place);
        if parent.hidden && !s.hidden {
            self.fail("style", place, "visibility: visible inside a hidden element is not supported. Take it out of the hidden element, or hide the others one by one");
        }
        self.family(&s.family.clone(), place);
        self.seat(e, parent, &mut s, &mut lay, place);
        if rtl {
            lay.direction = taffy::Direction::Rtl;
        }
        match e.value().attr("mirror") {
            None => {}
            Some("rtl") if rtl => {
                std::mem::swap(&mut lay.inset.left, &mut lay.inset.right);
                std::mem::swap(&mut lay.margin.left, &mut lay.margin.right);
                s.flip = !BLOCK.contains(&tag) && !INLINE.contains(&tag) || matches!(tag, "svg" | "img" | "lottie");
            }
            Some("rtl") => {}
            Some(v) => self.fail("attribute", place, format!("mirror=\"{v}\" must be mirror=\"rtl\": in a right to left language the thing changes sides, and a drawing is flipped")),
        }
        (s, lay)
    }

    fn backs(&mut self, s: &mut Style, place: &str) {
        for f in &mut s.fills {
            let style::Fill::Sheet(x) = f else { continue };
            if let Err(m) = if s.clip_text { x.ink() } else { x.many() } {
                self.fail("style", place, m);
            }
            if let Some(src) = &x.file {
                let pic = self.image(src, place).map(|(p, tag)| crate::sheet::Shot(p, tag));
                *f = style::Fill::Sheet(Arc::new(crate::sheet::Sheet { pic, ..(**x).clone() }));
            }
        }
    }

    fn has(&mut self, name: &str) -> bool {
        ["system-ui", "sans-serif", "serif", "monospace", "ui-monospace", "-apple-system", "inherit"].contains(&name) || *self.fonts.known.entry(name.to_string()).or_insert_with(|| self.fonts.cx.collection.family_id(name).is_some())
    }

    fn unheard(&mut self, src: &str, cache: &Path) -> bool {
        let Some(m) = sound::unheard(self.dir, cache, src) else { return false };
        self.deaf = true;
        let text = format!("the words in {src} are not known: {m}. Until then captions from it are left out, and what waits for a spoken word or a cut in it was not checked");
        if !self.problems.iter().any(|p| p.text == text) {
            voice::note(&text);
            self.problems.push(Problem { error: false, code: "voice-away", text, place: "voice".into(), time: None });
        }
        true
    }

    fn family(&mut self, list: &str, place: &str) {
        let first = list.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string();
        if !self.has(&first) && !self.problems.iter().any(|p| p.code == "font" && p.text.contains(&format!("\"{first}\""))) {
            self.fail("font", place, format!("the font \"{first}\" was not found. {}ut its .ttf or .otf file in a \"fonts\" folder beside the film", crate::fonts::named(&first).map_or("P".into(), |c| format!("{c}, or p"))));
        }
    }

    fn joins(&self, e: ElementRef, mine: &str, other: &str) -> bool {
        let time = |x: ElementRef, k: &str| x.value().attr(k).and_then(|v| seconds(v).ok());
        let Some(t) = time(e, mine).filter(|_| e.value().name() == "video") else { return false };
        e.prev_siblings().chain(e.next_siblings()).filter_map(ElementRef::wrap).any(|x| x.value().name() == "video" && time(x, other).is_some_and(|o| (o - t).abs() < 0.5 / self.fps as f64))
    }

    fn when_said(&mut self, words: &str, place: &str) -> Option<f64> {
        self.heard("at", words, words, 0.1, place)
    }

    fn heard(&mut self, key: &str, written: &str, words: &str, early: f64, place: &str) -> Option<f64> {
        let found = style::timed(words).or_else(|| sound::find(&self.said, words).map(|t| (t - early).max(0.0)));
        match found {
            Some(_) => {}
            None if self.problems.iter().any(|p| p.error && p.code == "voice") => {}
            None if self.said.is_empty() => self.fail("timing", place, format!("{key}=\"{written}\" needs a <voice> in this scene, or a time like {key}=\"1.2{}\"", if written == words { "s" } else { "" })),
            None => self.fail("timing", place, format!("{key}=\"{written}\": the voice in this scene never says that")),
        }
        found
    }

    fn timing(&mut self, e: ElementRef, s: &mut Style, place: &str) -> f64 {
        let mut at = 0.0;
        if let Some(words) = e.value().attr("at") {
            at = self.when_said(words, place).unwrap_or(at);
            if s.anims.iter().all(|a| a.name == "leave") && e.value().attr("count-from").is_none() && e.value().attr("level").is_none() && e.value().attr("morph").is_none() && e.value().attr("path").is_none() {
                let u = Units { em: s.size, w: self.w, h: self.h };
                let leaves = std::mem::take(&mut s.anims);
                let _ = apply(s, &mut base_layout(), "animation", if self.joins(e, "at", "until") { "pf-in 0.001s -0.002s" } else { "rise 0.6s" }, &u);
                s.anims.extend(leaves);
            }
            s.anims.iter_mut().filter(|a| a.name != "leave").for_each(|a| (a.delay, a.before) = (a.delay + at, true));
        }
        if let Some(l) = life(e) {
            let own = s.anims.iter().map(|a| format!("{} {} {} {}", a.name, a.dur, a.delay, a.count)).collect::<Vec<_>>().join(",");
            let birth = l.was.as_ref().and_then(|w| self.past.get(w)).filter(|p| p.2 == own).map_or(l.born.unwrap_or(0.0).max(0.0), |p| p.1);
            s.anims.iter_mut().for_each(|a| a.delay += birth);
            self.past.insert(l.id, (usize::MAX, birth, own));
        }
        let by_voice = e.value().attr("split") == Some("voice");
        if by_voice && e.value().attr("at").is_some() {
            self.fail("timing", place, "split=\"voice\" already starts each word when it is said, so leave out at");
        }
        if let Some(words) = e.value().attr("until") {
            match style::timed(words).or_else(|| sound::find(&self.said, words)) {
                Some(t) => {
                    let u = Units { em: s.size, w: self.w, h: self.h };
                    let before = std::mem::take(&mut s.anims);
                    let leave = if self.joins(e, "until", "at") { format!("pf-out 0.001s {t:.3}s forwards") } else { format!("leave 0.22s ease-in {:.3}s", (t - 0.22).max(0.0)) };
                    let _ = apply(s, &mut base_layout(), "animation", &leave, &u);
                    s.anims = before.into_iter().chain(std::mem::take(&mut s.anims)).collect();
                }
                None => self.fail("timing", place, format!("until=\"{words}\" is not a time like until=\"2.4s\", and the voice in this scene never says it")),
            }
        }
        if by_voice {
            if s.anims.iter().all(|a| a.name == "leave") {
                let u = Units { em: s.size, w: self.w, h: self.h };
                let leaves = std::mem::take(&mut s.anims);
                let _ = apply(s, &mut base_layout(), "animation", "rise 0.42s", &u);
                s.anims.extend(leaves);
            }
            s.anims.iter_mut().filter(|a| a.name != "leave").for_each(|a| a.before = true);
        }
        if crate::physics::WORDS.iter().any(|k| e.value().attr(k).is_some()) {
            return at;
        }
        if let Some(v) = e.value().attr("sound") {
            let start = self.scene.0 + s.anims.first().map_or(at, |a| a.delay);
            let clip = matches!(e.value().name(), "video" | "img");
            let (v, bad) = sound::both(v, e.value().attr("volume").filter(|_| !clip));
            if let Some(m) = bad {
                self.heed(place, m);
            }
            let over = sound::over(e.value().attr(sound::OVER)).unwrap_or_else(|m| { self.fail("attribute", place, m); false });
            let (name, volume) = sound::asked(&v);
            self.wrote = if clip { sound::Written { before: format!("In {} add: ", self.around()), text: format!("<sound name=\"{name}\" start=\"{}s\"{}/>", tidy(start - self.scene.0), sound::tail(over)), gain: volume } } else { sound::Written { before: format!("On {} write: ", named(e)), text: format!("sound=\"{name}\"{}", sound::tail(over)), gain: volume } };
            self.sounding = (!self.strange && !self.ghost).then(|| vec![crate::spot::Want::Node(self.nodes.len())]);
            self.effect(&name, start, volume, place);
            self.sounding = None;
        } else if self.auto.0 {
            if let Some(a) = s.anims.first().filter(|a| a.name != "leave" && a.count <= 1.0 && !a.reverse) {
                let start = self.scene.0 + a.delay.max(0.0);
                let n = a.name.as_str();
                let pick = if ["slam", "stamp", "drop", "shatter", "crumble"].iter().any(|w| n.contains(w)) {
                    Some(("hit", 0.4, a.dur * 0.6))
                } else if ["pop", "bounce", "spring", "assemble", "gather"].iter().any(|w| n.contains(w)) {
                    Some(("pop", 0.35, 0.0))
                } else if ["slide", "fly", "sweep", "wipe", "swing", "roll", "unfold", "hinge", "pour", "from", "enter", "move"].iter().any(|w| n.contains(w)) {
                    Some(("whoosh", 0.25, 0.0))
                } else if ["rise", "settle", "fade", "reveal", "grow"].iter().any(|w| n.contains(w)) {
                    Some(("tick", 0.2, 0.0))
                } else {
                    None
                };
                if let Some((name, volume, late)) = pick.filter(|_| start + 0.05 >= self.auto.1 + 0.3) {
                    self.auto.1 = start;
                    self.wrote = self.added(name, start + late, volume);
                    if !self.placed(name, start + late) {
                        self.effect(name, start + late, volume, place);
                    }
                }
            }
        }
        at
    }

    fn points(&self, e: ElementRef) -> Option<String> {
        let ready = |e: ElementRef| e.value().attr("data-icon").and(e.value().attr("name")).and_then(|n| POINTERS.iter().find(|p| p.0 == n)).map(|p| p.1.to_string());
        let only = || {
            let mut kids = e.children().filter_map(ElementRef::wrap);
            kids.next().filter(|_| kids.next().is_none() && e.text().all(|t| t.trim().is_empty())).and_then(ready)
        };
        (e.value().attr("turn").is_none()).then(|| ready(e).or_else(|| only().filter(|v| v.is_empty()))).flatten()
    }

    fn tip(&self, i: usize, v: &str) -> Option<Option<Point>> {
        let r = self.nodes[i].rect;
        if !v.trim().is_empty() {
            let at: Vec<f64> = v.split([' ', ',']).filter(|w| !w.is_empty()).enumerate().map(|(k, w)| {
                let all = if k == 0 { r.width() } else { r.height() };
                w.strip_suffix('%').map(|n| (n, all / 100.0)).or(w.strip_suffix("px").map(|n| (n, 1.0))).and_then(|(n, k)| n.parse::<f64>().ok().map(|v| v * k))
            }).collect::<Option<_>>()?;
            return matches!(at[..], [x, y] if x.is_finite() && y.is_finite()).then(|| Some(Point::new(r.x0 + at[0], r.y0 + at[1])));
        }
        let mut best: Option<Point> = None;
        for n in self.nodes.iter().enumerate().filter(|(k, n)| *k == i || n.parents.contains(&i)).map(|x| x.1) {
            let Kind::Drawing(d) = &n.kind else { continue };
            for p in d.pieces.iter().filter(|p| p.word.is_none()) {
                let m = p.groups.iter().fold(vector::fit(d.view, n.rect), |m, g| m * d.groups[*g].place);
                vello_cpu::kurbo::flatten((m * p.path.clone()).iter(), 0.3, |e| {
                    if let vello_cpu::kurbo::PathEl::MoveTo(q) | vello_cpu::kurbo::PathEl::LineTo(q) = e
                        && best.is_none_or(|b| q.x + q.y < b.x + b.y) {
                        best = Some(q);
                    }
                });
            }
        }
        Some(Some(best.unwrap_or(r.origin())))
    }

    fn fly(&mut self) {
        use vello_cpu::kurbo::{BezPath, ParamCurve, ParamCurveDeriv, Vec2};
        for (i, spec, at, [time, ease, arc, tip], turn, repeat) in std::mem::take(&mut self.flights) {
            let label = self.nodes[i].label.clone();
            let tip = tip.and_then(|v| self.tip(i, &v).unwrap_or_else(|| {
                self.fail("path", &label, format!("tip=\"{v}\" is not a point. tip alone takes the upper left end of the drawing; another point is across and down in its box: tip=\"12% 8%\""));
                None
            }));
            if turn && tip.is_some() {
                self.fail("path", &label, "tip and turn do not go together: turn swings the thing around its middle. Leave one out");
            }
            let own = tip.unwrap_or(self.nodes[i].rect.center());
            let side = self.w.min(self.h);
            let time = match time.as_deref().map(seconds) {
                None => 1.0,
                Some(Ok(t)) if t > 0.0 => t,
                Some(_) => {
                    self.fail("path", &label, "time is how long the way takes, like time=\"1.5s\"");
                    1.0
                }
            };
            let ease = match ease.as_deref() {
                None => Ease::Bezier(0.45, 0.0, 0.2, 1.0),
                Some(v) => crate::style::ease(v).unwrap_or_else(|| {
                    self.fail("path", &label, format!("ease=\"{v}\" is not an easing. Use soft, snap, spring, bounce, linear or a CSS one"));
                    Ease::Linear
                }),
            };
            let arc = match arc.as_deref().map(str::parse::<f64>) {
                None => 0.2,
                Some(Ok(v)) if (-1.0..=1.0).contains(&v) => v,
                Some(_) => {
                    self.fail("path", &label, "arc is how much the way bends, from -1 to 1. 0 is a straight line");
                    0.2
                }
            };
            let drawn = self.nodes.iter().find_map(|n| {
                let Kind::Drawing(d) = &n.kind else { return None };
                let p = &d.pieces[d.ids.iter().find(|x| x.0 == spec.trim())?.1];
                Some(p.groups.iter().fold(vector::fit(d.view, n.rect), |m, g| m * d.groups[*g].place) * p.path.clone())
            });
            let path = if let Some(p) = drawn.filter(|p| p.segments().count() > 0) {
                p
            } else if spec.trim_start().starts_with(['M', 'm']) {
                match BezPath::from_svg(&spec) {
                    Ok(p) if p.segments().count() > 0 => p,
                    _ => {
                        self.fail("path", &label, format!("path=\"{spec}\" is not a path. Write it like an SVG path in px of the film, \"M 100 900 C 300 400 700 400 900 900\", or name the stops: path=\"#from #to\""));
                        continue;
                    }
                }
            } else {
                let mut stops: Vec<Point> = vec![];
                let mut bad = None;
                let far = |w: &str, all: f64| w.strip_suffix('%').map(|n| (n, all / 100.0)).or(w.strip_suffix("px").map(|n| (n, 1.0))).and_then(|(n, k)| n.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v * k));
                let mut words = spec.split([' ', ',', '\t', '\n', '\r']).filter(|w| !w.is_empty()).peekable();
                while let Some(w) = words.next() {
                    match (w, self.named.iter().find(|n| n.0 == w)) {
                        ("here", _) => stops.push(own),
                        (_, Some(n)) => stops.push(if tip.is_some() { story::press(self.nodes[n.1].rect, side) } else { self.nodes[n.1].rect.center() }),
                        _ => match (far(w, self.w), words.peek().and_then(|y| far(y, self.h))) {
                            (Some(x), Some(y)) => {
                                stops.push(Point::new(x, y));
                                words.next();
                            }
                            (Some(_), None) => bad = bad.or(Some(format!("\"{w}\" has no second number: a place is two, across and down"))),
                            _ => bad = bad.or(Some(format!("\"{w}\" is not a stop"))),
                        },
                    }
                }
                if let Some(w) = bad {
                    let known: Vec<&str> = self.named.iter().filter(|n| n.1 > 0 && n.0.starts_with('#')).map(|n| n.0.as_str()).take(8).collect();
                    self.fail("path", &label, format!("path: {w}. Use the #id of an element in this scene, here (its own place), or a place like 50%,30% or 540px,900px{}", if known.is_empty() { String::new() } else { format!(". Known: {}", known.join(", ")) }));
                    continue;
                }
                if stops.len() < 2 {
                    self.fail("path", &label, "a path needs two stops or more, like path=\"#from #to\" or path=\"here 80%,20%\"");
                    continue;
                }
                let mut p = BezPath::new();
                p.move_to(stops[0]);
                if stops.len() == 2 {
                    let d = stops[1] - stops[0];
                    let mut side = Vec2::new(d.y, -d.x) * arc;
                    if side.y > 0.0 {
                        side = -side;
                    }
                    p.quad_to(stops[0] + d / 2.0 + side, stops[1]);
                } else {
                    for k in 0..stops.len() - 1 {
                        let at = |j: isize| stops[(k as isize + j).clamp(0, stops.len() as isize - 1) as usize];
                        p.curve_to(at(0) + (at(1) - at(-1)) / 6.0, at(1) - (at(2) - at(0)) / 6.0, at(1));
                    }
                }
                p
            };
            let path = tip.map_or(path.clone(), |q| Affine::translate(self.nodes[i].rect.center() - q) * path);
            let mut line: Vec<(f64, f64, f64, f64)> = vec![];
            let mut far = 0.0;
            for s in path.segments() {
                for k in 0..=24 {
                    let u = k as f64 / 24.0;
                    let (p, d) = (s.eval(u), match s {
                        vello_cpu::kurbo::PathSeg::Line(l) => l.p1 - l.p0,
                        vello_cpu::kurbo::PathSeg::Quad(q) => q.deriv().eval(u).to_vec2(),
                        vello_cpu::kurbo::PathSeg::Cubic(c) => c.deriv().eval(u).to_vec2(),
                    });
                    if let Some(l) = line.last() {
                        far += (p - Point::new(l.1, l.2)).hypot();
                    }
                    let turn = if d.hypot() > 1e-6 { d.y.atan2(d.x).to_degrees() } else { line.last().map_or(0.0, |l| l.3) };
                    line.push((far, p.x, p.y, turn));
                }
            }
            if far < 1.0 {
                self.fail("path", &label, "the path has no length: its stops are in the same place");
                continue;
            }
            line.iter_mut().for_each(|l| l.0 /= far);
            self.nodes[i].flight = Some(Flight { line, at, time, ease, turn, repeat, tip: tip.is_some() });
        }
    }

    fn camera(&mut self, e: ElementRef, place: &str, dur: f64) -> (f64, Vec<Look>) {
        let drift = match e.value().attr("camera").map(str::parse::<f64>) {
            None => 1.0,
            Some(Ok(k)) if (1.0..=2.0).contains(&k) => k,
            Some(_) => {
                self.fail("camera", place, "camera on a scene is how far it slowly pushes in, from 1 to 2, like camera=\"1.1\". For moves, put <camera to=\"#id\" at=\"2s\"/> inside the scene");
                1.0
            }
        };
        let mut looks = vec![];
        for c in e.descendants().filter_map(ElementRef::wrap).filter(|c| c.value().name() == "camera") {
            let label = bare(c);
            let bad = |l: &mut Self, m: String| l.fail("camera", format!("{place} {label}"), m);
            for k in c.value().attrs().map(|a| a.0).filter(|k| !["to", "follow", "zoom", "at", "time", "ease", "shake"].contains(k)) {
                bad(self, format!("{k} is not known on <camera>. Use to, follow, zoom, at, time, ease and shake"));
            }
            let at = match c.value().attr("at") {
                None => 0.0,
                Some(v) => match style::timed(v).or_else(|| sound::find(&self.said, v).map(|t| (t - 0.1).max(0.0))) {
                    Some(t) => t,
                    None => {
                        bad(self, format!("at=\"{v}\" is not a time like at=\"2s\", and the voice in this scene never says it"));
                        continue;
                    }
                },
            };
            if at >= dur {
                bad(self, format!("it starts at {at:.1} s but the scene ends at {dur:.1} s"));
                continue;
            }
            let time = match attr_seconds(c, "time") {
                Ok(t) => t.unwrap_or(0.8),
                Err(m) => {
                    bad(self, m);
                    0.8
                }
            };
            let ease = match c.value().attr("ease") {
                None => Ease::Bezier(0.6, 0.0, 0.1, 1.0),
                Some(v) => crate::style::ease(v).unwrap_or_else(|| {
                    bad(self, format!("ease=\"{v}\" is not an easing. Use soft, snap, spring, linear or a CSS one"));
                    Ease::Linear
                }),
            };
            let shake = match c.value().attr("shake").map(str::parse::<f64>) {
                None => 0.0,
                Some(Ok(v)) if (0.0..=80.0).contains(&v) => v,
                Some(_) => {
                    bad(self, "shake is how many px the picture shakes, from 0 to 80".into());
                    0.0
                }
            };
            let mut zoom = match c.value().attr("zoom").map(str::parse::<f64>) {
                None => None,
                Some(Ok(v)) if (1.0..=8.0).contains(&v) => Some(v),
                Some(_) => {
                    bad(self, "zoom must be a number from 1 to 8. 1 shows the whole scene".into());
                    None
                }
            };
            let (to, follow) = (c.value().attr("to"), c.value().attr("follow"));
            if to.is_some() && follow.is_some() {
                bad(self, "use to or follow, not both".into());
            }
            let mut aim = None;
            if let Some(v) = to.or(follow) {
                let spot: Vec<f64> = v.split_whitespace().filter_map(|x| x.strip_suffix('%').and_then(|n| n.parse::<f64>().ok())).collect();
                let shape = self.nodes.iter().enumerate().find_map(|(i, n)| {
                    let Kind::Drawing(d) = &n.kind else { return None };
                    d.parts.iter().find(|p| p.0 == v).map(|&(_, a, b)| (i, a, b))
                });
                if v == "all" {
                    (aim, zoom) = (Some(Aim::Spot(self.w / 2.0, self.h / 2.0)), Some(zoom.unwrap_or(1.0)));
                } else if spot.len() == 2 && v.split_whitespace().count() == 2 && follow.is_none() {
                    (aim, zoom) = (Some(Aim::Spot(self.w * spot[0] / 100.0, self.h * spot[1] / 100.0)), Some(zoom.unwrap_or(1.5)));
                } else if let Some((r, found_aim)) = self.named.iter().find(|n| n.0 == v).map(|n| {
                    let r = self.nodes[n.1].rect;
                    (r, if follow.is_some() { Aim::Node(n.1) } else { Aim::Spot(r.center().x, r.center().y) })
                }).or_else(|| {
                    let (i, a, b) = shape?;
                    let r = crate::draw::part_rect(&self.nodes, i, a, b, (at + time).min(dur))?;
                    Some((r, if follow.is_some() { Aim::Part(i, a, b) } else { Aim::Spot(r.center().x, r.center().y) }))
                }) {
                    let most = (self.w / r.width().max(1.0)).min(self.h / r.height().max(1.0));
                    match zoom {
                        Some(z) if z > most * 1.02 => bad(self, format!("{v} is {:.0}×{:.0} px, so at zoom {z} it does not fit in the frame. Use zoom up to {:.1}, or leave zoom out", r.width(), r.height(), (most * 10.0).floor() / 10.0)),
                        None => zoom = Some((most * 0.8).clamp(1.0, 4.0)),
                        _ => {}
                    }
                    aim = Some(found_aim);
                } else if let Some((i, ..)) = shape {
                    bad(self, format!("{v} in {} has no size when the camera arrives at {:.1} s. Go there later, or name another shape", self.nodes[i].label, at + time));
                    continue;
                } else {
                    let known: Vec<&str> = self.named.iter().filter(|n| n.1 > 0 && n.0.starts_with('#')).map(|n| n.0.as_str()).chain(self.nodes.iter().filter_map(|n| if let Kind::Drawing(d) = &n.kind { Some(d.parts.iter().filter(|p| p.0.starts_with('#')).map(|p| p.0.as_str())) } else { None }).flatten()).take(8).collect();
                    bad(self, format!("\"{v}\" is not in this scene. Use all, a place like \"50% 30%\", or the #id or .class of an element{}", if known.is_empty() { String::new() } else { format!(": {}", known.join(", ")) }));
                    continue;
                }
            }
            if aim.is_none() && zoom.is_none() && shake == 0.0 {
                bad(self, "it does nothing. Give it to, follow, zoom or shake".into());
                continue;
            }
            looks.push(Look { at, time, zoom, aim, ease, shake, name: to.or(follow).unwrap_or("").to_string() });
        }
        looks.sort_by(|a, b| a.at.total_cmp(&b.at));
        (drift, looks)
    }

    fn around(&self) -> String {
        format!("scene {}", self.called)
    }

    fn placed(&self, name: &str, at: f64) -> bool {
        self.cues.iter().any(|c| (c.start - at).abs() < 0.006 && c.from.text.starts_with("<sound ") && matches!(&c.source, Source::Effect(e) if e == name))
    }

    fn added(&self, name: &str, at: f64, volume: f64) -> sound::Written {
        sound::Written { before: format!("In {} add: ", self.around()), text: format!("<sound name=\"{name}\" start=\"{}s\"/>", tidy(at - self.scene.0)), gain: volume }
    }

    fn effect(&mut self, name: &str, start: f64, volume: f64, place: &str) {
        if !EFFECTS.contains(&name) && !crate::sound::struck(name) {
            match crate::matter::read(name) {
                Ok((r, lost)) => {
                    if !lost.is_empty() {
                        self.heed(place, crate::cues::lost_text(name, &lost));
                    }
                    let bare = r.act;
                    self.cues.push(Cue { from: self.wrote.clone(), ..sound::made(r, start, volume) });
                    if let Some(want) = self.sounding.take().filter(|_| !crate::matter::bed(bare)) {
                        self.waits.push(crate::cues::Later { cue: Some(self.cues.len() - 1), scene: Some(self.count), want, at: String::new(), words: String::new(), plus: 0.0, fixed: None, volume, place: place.to_string(), from: self.wrote.clone() });
                    }
                }
                Err(_) => self.fail("sound", place, format!("there is no sound called \"{name}\". Use {}, or say what is heard: \"glass bottle on stone\". `postyframes sounds` lists what can be made", EFFECTS.join(", "))),
            }
            return;
        }
        self.cues.push(Cue { source: Source::Effect(name.into()), start, end: start + 2.0, skip: 0.0, volume, fade: (0.0, 0.0), speech: false, repeat: false, round: None, cuts: vec![], pace: None, under: None, from: self.wrote.clone() });
    }

    fn idle(&mut self, place: &str, text: String) {
        if !self.ghost && !self.problems.iter().any(|p| p.text == text && p.place == place) {
            self.problems.push(Problem { error: false, code: "no-effect", text, place: place.to_string(), time: None });
        }
    }

    fn lost(&mut self, place: &str, src: &str, c: &Clip) {
        let Some(d) = c.shot.as_ref().and_then(|s| s.lacks.as_ref()) else { return };
        let text = format!("the video \"{src}\" has a clear background, and this ffmpeg can't read that: it lacks {d}. The clip is drawn with a full background and covers what is behind it. Install a full build of ffmpeg");
        if !self.problems.iter().any(|p| p.text == text && p.place == place) {
            self.problems.push(Problem { error: false, code: "clear-lost", text, place: place.to_string(), time: None });
        }
    }

    fn heed(&mut self, place: &str, text: String) {
        if !self.problems.iter().any(|p| p.text == text && p.place == place) {
            self.problems.push(Problem { error: false, code: "sound-words", text, place: place.to_string(), time: None });
        }
    }

    fn hear(&mut self, e: ElementRef, start: f64, end: f64) {
        let place = bare(e);
        let time = |l: &mut Self, n: &str, d: f64| match attr_seconds(e, n) {
            Ok(v) => v.unwrap_or(d),
            Err(m) => {
                l.fail("attribute", &place, m);
                d
            }
        };
        let gain = |l: &mut Self, d: f64| match e.value().attr("volume").map(str::parse::<f64>) {
            None => d,
            Some(Ok(v)) if (0.0..=4.0).contains(&v) => v,
            _ => {
                l.fail("attribute", &place, "volume must be a number from 0 to 4");
                d
            }
        };
        if let Err(m) = sound::over(e.value().attr(sound::OVER)) {
            self.fail("attribute", &place, m);
        }
        self.wrote = sound::Written { before: "Write: ".into(), text: written(e), gain: gain(self, if e.value().name() == "sound" { 0.5 } else { 0.35 }) };
        if e.value().name() == "sound" {
            if let Some(w) = e.value().attr("start").filter(|w| seconds(w).is_err() && sound::find(&self.said, w).is_some()) {
                return self.fail("attribute", &place, format!("start=\"{w}\": spoken words go in at: <sound name=\"{}\" at=\"{w}\"/>", e.value().attr("name").unwrap_or("ding")));
            }
            let mut at = time(self, "start", 0.0);
            let words = e.value().attr("make").or(e.value().attr("name")).unwrap_or("").trim().to_string();
            let event = e.value().attr("data-pf-at");
            if let Some(w) = event {
                at += time(self, "at", 0.0);
                if !EFFECTS.contains(&words.as_str()) {
                    let volume = gain(self, 0.5);
                    let scene = (e.parent().and_then(ElementRef::wrap).is_some_and(|p| p.value().name() == "scene")).then_some(self.here);
                    self.waits.push(crate::cues::Later { cue: None, scene, want: vec![], at: w.to_string(), words, plus: 0.0, fixed: Some(start + at), volume, place, from: self.wrote.clone() });
                    return;
                }
            }
            if let Some(w) = e.value().attr("at").filter(|_| event.is_none()) {
                match style::timed(w).or_else(|| sound::find(&self.said, w)) {
                    Some(t) => at = t,
                    None => self.fail("timing", &place, format!("at=\"{w}\": the voice in this scene never says that")),
                }
            }
            let g = gain(self, 0.5);
            let first = self.cues.len();
            self.effect(&words, start + at, g, &place);
            if let Some(c) = self.cues.get_mut(first).filter(|c| matches!(&c.source, Source::Made(r) if crate::matter::bed(r.act) && r.long.is_none())) {
                if let Source::Made(r) = &mut c.source {
                    r.long = Some((end - c.start).clamp(0.2, 600.0));
                }
                c.end = end.max(c.start + 0.2);
            }
            return;
        }
        let src = e.value().attr("src").unwrap_or("");
        let (path, tag, long) = match sound::file(self.dir, src) {
            Ok(f) => f,
            Err(m) => return self.fail("sound", &place, m),
        };
        let (at, skip) = (time(self, "start", 0.0), time(self, "skip", 0.0));
        let fade = (time(self, "fade-in", 0.0), time(self, "fade-out", if self.circle { sound::OPEN } else { 1.0 }));
        let repeat = e.value().attr("loop").is_some();
        let long = long - skip;
        if long <= 0.0 {
            let why = match sound::measure(&path) {
                Err(m) if m == sound::no_probe() => format!("can't be read, because {m}; the file itself may be fine"),
                _ => "has no sound to play".into(),
            };
            return self.fail("sound", &place, format!("\"{src}\" {why}"));
        }
        let end = if repeat { end } else { end.min(start + at + long) };
        let volume = gain(self, 0.35);
        let under = match e.value().attr("under").map(|v| (v, v.trim().trim_end_matches("dB").trim().parse::<f64>())) {
            None => Some(sound::UNDER.max(-2.0 - 20.0 * volume.max(1e-6).log10())),
            Some(("louder", _)) => Some(8.0),
            Some(("quieter", _)) => Some(20.0),
            Some((_, Ok(d))) if (0.0..=60.0).contains(&d) => Some(d),
            Some((v, _)) => {
                self.fail("attribute", &place, format!("under=\"{v}\": how many dB the music lies under the voice, like under=\"14\", or louder or quieter"));
                None
            }
        }.filter(|_| volume > 0.0);
        self.cues.push(Cue { source: Source::File(path, tag), start: start + at, end, skip, volume, fade, speech: false, repeat, round: None, cuts: vec![], pace: None, under, from: self.wrote.clone() });
    }

    fn moves(&mut self, s: &Style, place: &str) -> Vec<Move> {
        self.moved(s, place, false)
    }

    fn moved(&mut self, s: &Style, place: &str, boxed: bool) -> Vec<Move> {
        let u = Units { em: s.size, w: self.w, h: self.h };
        let mut out = vec![];
        for a in &s.anims {
            let Some(raw) = self.sheet.keyframes.get(&a.name).cloned() else {
                if ["bounce", "spring", "elastic", "overshoot", "anticipate", "snap", "soft", "linear"].contains(&a.name.as_str()) {
                    self.fail("animation", place, format!("\"{}\" is an easing, not a movement. Give it a movement first: animation: drop 0.7s {} both (or rise, pop, zoom …)", a.name, a.name));
                    continue;
                }
                self.fail("animation", place, format!("there are no @keyframes named \"{}\". Built in: {}", a.name, css::BUILT_IN_NAMES.join(", ")));
                continue;
            };
            let mut frames = vec![];
            for (p, ds) in raw {
                let mut f = Frame { at: p, ..Default::default() };
                for d in ds {
                    let v = match self.vars(&d.value, &s.vars, 0) {
                        Ok(v) if v.to_ascii_lowercase().contains("currentcolor") => {
                            let [r, g, b, a] = s.color.to_rgba8().to_u8_array();
                            let now = format!("rgba({r}, {g}, {b}, {:.3})", a as f64 / 255.0);
                            v.replace("currentColor", &now).replace("currentcolor", &now)
                        }
                        Ok(v) => v,
                        Err(m) => {
                            self.fail("animation", format!("line {}", d.line), m);
                            continue;
                        }
                    };
                    let r = match d.name.as_str() {
                        "opacity" => v.parse().map(|x: f64| f.opacity = Some(x.clamp(0.0, 1.0))).map_err(|_| format!("\"{v}\" is not an opacity")),
                        "transform" => transform(&v, &u).map(|x| f.tf = Some(x)),
                        "translate" | "rotate" | "scale" => style::own(&d.name, &v, &u).map(|(i, x)| f.own[i] = x.or(Some([Tf::Move(style::Len::Px(0.0), style::Len::Px(0.0)), Tf::Rotate(0.0), Tf::Scale(1.0, 1.0)][i]))),
                        n if crate::short::quiet(n) => Ok(()),
                        n @ ("width" | "height") if boxed => style::Side::read(&v, &u).map(|x| f.size[usize::from(n == "height")] = Some(x)),
                        n @ ("width" | "height") => Err(format!("\"{n}\" can't be animated by @keyframes here, only on an element with a box of its own. In a drawing write a formula: {n}=\"{{200*ramp(t, 1, 2)}}\"; or use scaleX or scaleY with transform-origin")),
                        "color" => style::color(&v).map(|x| f.color = Some(x)),
                        "background-color" | "background" => style::color(&v).map(|x| f.ground = Some(x)),
                        "filter" => style::filter(&v, &u).map(|x| f.blur = Some(x.0)),
                        "clip-path" => style::cut(&v, &u).map(|x| f.cut = x),
                        "draw" => v.parse().map(|x: f64| f.draw = Some(x.clamp(0.0, 1.0))).map_err(|_| format!("\"{v}\" is not a number from 0 to 1")),
                        "fill" | "stroke" => Err(format!("\"{}\" can't be animated. To change a shape's colour, give it {}=\"currentColor\" and style=\"color: #first; animation: …\", and animate color in the @keyframes", d.name, d.name)),
                        n => Err(format!("\"{n}\" can't be animated. Use {}. To grow a bar, use scaleX or scaleY with transform-origin", ANIMATED)),
                    };
                    if let Err(m) = r {
                        self.fail("animation", format!("line {}", d.line), m);
                    }
                }
                frames.push(f);
            }
            let hidden = frames.first().is_some_and(|f| f.opacity == Some(0.0) || f.draw == Some(0.0));
            out.push(Move { anim: Anim { before: a.before || hidden && !a.reverse, ..a.clone() }, frames: Arc::new(Frames(frames)) });
        }
        out
    }

    fn sizes_over(&mut self, me: usize, moves: &[Move], full: &taffy::Style, life: (f64, f64), place: &str) -> Option<taffy::Size<taffy::Dimension>> {
        let of = |t: f64| -> Result<taffy::Size<taffy::Dimension>, String> {
            let mut now = full.size;
            for m in moves {
                let Some(p) = crate::draw::phase(&m.anim, t) else { continue };
                for (k, name) in ["width", "height"].into_iter().enumerate() {
                    let base = style::Side::of(if k == 0 { full.size.width } else { full.size.height });
                    let Some((a, b, q)) = crate::draw::around(&m.frames, p, |f| f.size[k].map(Some), base) else { continue };
                    let made = a.zip(b).and_then(|(a, b)| a.amid(b, crate::draw::eased(&m.anim, t, p, q))).map(style::Side::made).ok_or_else(|| {
                        let word = |d: Option<style::Side>| d.map_or("no size of its own (auto)".to_string(), |d| d.to_string());
                        format!("@keyframes {}: {name} goes from {} to {}, and there is no way between them. Write the start and the end in the same unit, like from {{ {name}: 0px }} to {{ {name}: 300px }}", m.anim.name.trim_start_matches("own:"), word(a), word(b))
                    })?;
                    if k == 0 { now.width = made } else { now.height = made }
                }
            }
            Ok(now)
        };
        let sized = |m: &&Move| m.frames.0.iter().any(|f| f.size != [None; 2]);
        let from = moves.iter().filter(sized).map(|m| m.anim.delay).fold(f64::INFINITY, f64::min).max(0.0);
        let to = moves.iter().filter(sized).map(|m| m.anim.delay + m.anim.dur * m.anim.count).fold(0.0, f64::max).min(self.scene.1);
        let beat = 1.0 / self.fps as f64;
        let first = ((self.scene.0 + from) / beat).floor() * beat - self.scene.0;
        let made = (|| {
            let start = of(-1.0)?;
            let mut last = start;
            let n = ((to - first) / beat).ceil().max(0.0) as usize + 1;
            for k in 0..=n {
                let t = first + k as f64 * beat;
                let now = of(t)?;
                if now != last && t >= life.0 && t < life.1 {
                    self.changes.push((t, me, Change::Lay(taffy::Style { size: now, ..full.clone() })));
                }
                last = now;
            }
            Ok(start)
        })();
        made.map_err(|m: String| self.fail("animation", place, m)).ok()
    }

    fn looks(&mut self, e: ElementRef, up: &Style, place: &str) -> Vec<(f64, Style, taffy::Style)> {
        let Some(v) = e.value().attr("data-pf-style") else { return vec![] };
        formula::steps(v).into_iter().map(|(t, css)| {
            self.worn = Some(css.unwrap_or_default());
            let (s, l) = self.style(e, up, place);
            (t, s, l)
        }).collect()
    }

    fn arrange(&mut self, holder: taffy::NodeId, held: &HashMap<usize, bool>, less: f32) -> Result<(), String> {
        let mixed: Vec<(usize, taffy::Style)> = (0..self.ids.len()).filter_map(|i| self.tree.style(self.ids[i]).ok().filter(|s| crate::calc::fill(&mut (*s).clone(), None, None)).map(|s| (i, s.clone()))).collect();
        if mixed.is_empty() {
            return self.measure(holder, held, less);
        }
        let bad = |e: taffy::TaffyError| e.to_string();
        let mut open = vec![];
        for turn in 0..40 {
            open.clear();
            for (i, first) in &mixed {
                let id = self.ids[*i];
                let mut s = first.clone();
                let up = self.tree.parent(id);
                let room = |id: taffy::NodeId, free: bool| {
                    let l = self.tree.layout(id).ok()?;
                    let pad = |v: f32| if free { 0.0 } else { v };
                    let (w, h) = (l.size.width - l.border.left - l.border.right - pad(l.padding.left + l.padding.right), l.size.height - l.border.top - l.border.bottom - pad(l.padding.top + l.padding.bottom));
                    Some((w as f64, h as f64))
                };
                let free = first.position == taffy::Position::Absolute;
                let around = up.filter(|_| turn > 0).and_then(|p| {
                    let down = self.tree.style(p).is_ok_and(|s| s.display == taffy::Display::Flex && matches!(s.flex_direction, taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse));
                    room(p, free).map(|(w, h)| (w, h, down))
                });
                crate::calc::fill(&mut s, around, room(id, false).filter(|_| turn > 0));
                let old = self.tree.style(id).map_err(bad)?;
                if !crate::calc::near(old, &s) {
                    open.push(*i);
                    self.tree.set_style(id, s).map_err(bad)?;
                }
            }
            if open.is_empty() {
                break;
            }
            self.measure(holder, held, less)?;
        }
        if open.is_empty() {
            open = self.circles(holder, held, less, &mixed)?;
        }
        for (i, first) in &mixed {
            let cell = first.position != taffy::Position::Absolute && self.tree.parent(self.ids[*i]).and_then(|p| self.tree.style(p).ok()).is_some_and(|s| s.display == taffy::Display::Grid);
            if cell || open.contains(i) {
                let place = self.nodes.get(*i).map_or(String::new(), |n| n.label.clone());
                self.fail("style", place, if cell { "a calc() with % and px does not work on a child of a grid, because the % would mean its cell. Put a <div> into the cell and the calc() on a child of that" } else { "a calc() with % and px goes round in circles: its % is a share of the parent, and the parent takes its size from this child. Give the parent a fixed width or height, or write px" });
            }
        }
        for (i, first) in mixed {
            self.tree.set_style(self.ids[i], first).map_err(bad)?;
        }
        Ok(())
    }

    fn firm(&self, id: taffy::NodeId, wide: bool) -> bool {
        use taffy::{AlignItems, Display, FlexDirection, FlexWrap};
        let (Ok(s), Some(up)) = (self.tree.style(id), self.tree.parent(id)) else { return true };
        let Ok(p) = self.tree.style(up) else { return true };
        let pick = |x: taffy::Size<taffy::Dimension>| if wide { x.width } else { x.height };
        let along = match p.flex_direction {
            FlexDirection::Row | FlexDirection::RowReverse => wide,
            _ => !wide,
        };
        let free = s.position == taffy::Position::Absolute;
        let own = pick(s.size);
        if !own.is_auto() {
            let squeezed = wide && !free && p.display == Display::Flex && along && s.flex_shrink > 0.0;
            return !squeezed && (free || !crate::calc::share(own.into_raw()) || self.firm(up, wide));
        }
        if free {
            let (a, b) = if wide { (s.inset.left, s.inset.right) } else { (s.inset.top, s.inset.bottom) };
            return !a.is_auto() && !b.is_auto();
        }
        let laid = |x: AlignItems| matches!(x, AlignItems::STRETCH | AlignItems::NORMAL);
        match p.display {
            Display::Flex if along => !wide && s.flex_grow > 0.0 && self.firm(up, wide),
            Display::Flex => p.flex_wrap == FlexWrap::NoWrap && laid(s.align_self.unwrap_or(p.align_items)) && self.firm(up, wide),
            Display::Grid => !wide && laid(s.align_self.unwrap_or(p.align_items)) && self.firm(up, wide),
            _ => wide && self.firm(up, wide),
        }
    }

    fn circles(&mut self, holder: taffy::NodeId, held: &HashMap<usize, bool>, less: f32, mixed: &[(usize, taffy::Style)]) -> Result<Vec<usize>, String> {
        let bad = |e: taffy::TaffyError| e.to_string();
        let mut last = vec![];
        for (i, first) in mixed {
            last.push(self.tree.style(self.ids[*i]).map_err(bad)?.clone());
            self.tree.set_style(self.ids[*i], first.clone()).map_err(bad)?;
        }
        let (mut out, mut soft) = (vec![], vec![]);
        for (k, (i, first)) in mixed.iter().enumerate() {
            let id = self.ids[*i];
            let Some(up) = self.tree.parent(id) else { continue };
            let down = self.tree.style(up).is_ok_and(|s| s.display == taffy::Display::Flex && matches!(s.flex_direction, taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse));
            let (mut wide, mut tall) = crate::calc::sides(first);
            if crate::calc::share(first.flex_basis.into_raw()) {
                (wide, tall) = (wide || !down, tall || down);
            }
            let free = first.position == taffy::Position::Absolute;
            let gap = (crate::calc::share(first.gap.width.into_raw()), crate::calc::share(first.gap.height.into_raw()));
            if tall && !free && !self.firm(up, false) || gap.1 && !self.firm(id, false) {
                out.push(*i);
            }
            if wide && !free && !self.firm(up, true) {
                soft.push((k, up, self.tree.layout(up).map_err(bad)?.size.width));
            }
            if gap.0 && !self.firm(id, true) {
                soft.push((k, id, self.tree.layout(id).map_err(bad)?.size.width));
            }
        }
        for (k, (i, first)) in mixed.iter().enumerate() {
            let mut s = last[k].clone();
            if soft.iter().any(|x| x.0 == k) {
                s = first.clone();
                crate::calc::fill(&mut s, None, None);
            }
            self.tree.set_style(self.ids[*i], s).map_err(bad)?;
        }
        if soft.is_empty() {
            return Ok(out);
        }
        self.measure(holder, held, less)?;
        for (k, id, was) in &soft {
            if (self.tree.layout(*id).map_err(bad)?.size.width - was).abs() > 0.5 {
                out.push(mixed[*k].0);
            }
        }
        for (k, (i, _)) in mixed.iter().enumerate() {
            self.tree.set_style(self.ids[*i], last[k].clone()).map_err(bad)?;
        }
        self.measure(holder, held, less)?;
        Ok(out)
    }

    fn measure(&mut self, holder: taffy::NodeId, held: &HashMap<usize, bool>, less: f32) -> Result<(), String> {
        let (w, h) = (self.w, self.h);
        let area = taffy::Size { width: AvailableSpace::Definite(w as f32), height: AvailableSpace::Definite(h as f32) };
        let (texts, nodes, fonts) = (&self.texts, &self.nodes, &mut self.fonts);
        let mut shaped: HashMap<usize, parley::Layout<[u32; 2]>> = HashMap::new();
        self.tree
            .compute_layout_with_measure(holder, area, |input, _, ctx, style| {
                taffy::compute_leaf_layout(input, style, |_, _| 0.0, |known, free| {
                    let zero = taffy::Size { width: 0.0, height: 0.0 };
                    let Some(&mut i) = ctx else { return zero };
                    let own = match &nodes[i].kind {
                        Kind::Image(p, _) => Some((p.width() as f32, p.height() as f32)),
                        Kind::Clip(c) => Some((c.size.0 as f32, c.size.1 as f32)),
                        Kind::Drawing(d) => Some((d.view.width() as f32, d.view.height() as f32)),
                        Kind::Lottie(l) => Some((l.made.width as f32, l.made.height as f32)),
                        _ => None,
                    };
                    if let Some((iw, ih)) = own {
                        return match (known.width, known.height) {
                            (Some(w), Some(h)) => taffy::Size { width: w, height: h },
                            (Some(w), None) => taffy::Size { width: w, height: w * ih / iw },
                            (None, Some(h)) => taffy::Size { width: h * iw / ih, height: h },
                            _ => taffy::Size { width: iw, height: ih },
                        };
                    }
                    let Some(d) = texts.get(&i) else { return zero };
                    if d.fit > 0 {
                        let space = match free.width {
                            AvailableSpace::Definite(v) => v as f64,
                            AvailableSpace::MinContent => 8.0,
                            AvailableSpace::MaxContent => known.width.map_or(w, |v| v as f64),
                        };
                        let tall = match (held.get(&i), known.height, free.height) {
                            (Some(true), Some(v), _) | (Some(false), _, AvailableSpace::Definite(v)) => Some(v as f64),
                            _ => None,
                        };
                        let k = fonts.fit(d, &nodes[i].style, (space, tall), (w, h)) * less;
                        let mut t = fonts.shape(&d.text, d, &nodes[i].style, k);
                        t.break_all_lines(Some(space as f32 + 0.5));
                        return taffy::Size { width: known.width.unwrap_or(t.width().ceil()), height: known.height.unwrap_or(t.height()) };
                    }
                    let t = shaped.entry(i).or_insert_with(|| fonts.shape(&d.text, d, &nodes[i].style, 1.0));
                    let width = match free.width {
                        AvailableSpace::Definite(w) => Some(w),
                        _ if known.width.is_some() => known.width,
                        AvailableSpace::MinContent => Some(0.0),
                        AvailableSpace::MaxContent => None,
                    };
                    t.break_all_lines(width.map(|w| w + 0.5));
                    taffy::Size { width: known.width.unwrap_or(t.width().ceil()), height: known.height.unwrap_or(t.height()) }
                })
            })
            .map_err(|e| e.to_string())
    }

    fn spot(&self, i: usize, up: (f64, f64)) -> Result<(Rect, Rect), String> {
        let lay = *self.tree.layout(self.ids[i]).map_err(|e| e.to_string())?;
        let (x, y) = (up.0 + lay.location.x as f64, up.1 + lay.location.y as f64);
        let (b, p) = (lay.border, lay.padding);
        let inner = Rect::new(x + (b.left + p.left) as f64, y + (b.top + p.top) as f64, x + (lay.size.width - b.right - p.right) as f64, y + (lay.size.height - b.bottom - p.bottom) as f64);
        Ok((Rect::new(x, y, x + lay.size.width as f64, y + lay.size.height as f64), inner))
    }

    fn missed(&mut self, who: Option<String>) {
        for (c, said) in std::mem::take(&mut self.fonts.lost) {
            let who = who.clone().unwrap_or_else(|| format!("the words \"{said}\""));
            if !self.boxes.iter().any(|b| b.0 == c && b.2 == self.called && (b.1 == who || b.3.contains(&said))) {
                self.boxes.push((c, who, self.called.clone(), said));
            }
        }
    }

    fn set(&mut self, i: usize, d: Draft, inner: Rect, held: Option<&bool>, less: f32) -> Text {
        let style = self.nodes[i].style.clone();
        let k = self.fonts.fit(&d, &style, (inner.width(), held.map(|whole| if *whole { inner.height() } else { inner.height() / less as f64 })), (self.w, self.h)) * if d.fit > 0 { less } else { 1.0 };
        let glyphs = self.fonts.bake(&d.text, &d, &style, inner, k);
        let lines = std::mem::take(&mut self.fonts.rows);
        let count = d.count.clone().map(|(from, to, dur, delay, pre, post, dec, group, pace)| {
            let n = (dur * COUNT_RATE).ceil() as usize;
            let steps = (0..n)
                .map(|q| {
                    let v = from + (to - from) * pace.at(q as f64 / n as f64);
                    let t = format!("{pre}{}{post}", figures::write(v, dec, group.0, group.1));
                    let one = Draft { runs: vec![(0..t.len(), 0, 0)], text: t.clone(), spans: vec![Span { style: style.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
                    self.fonts.bake(&t, &one, &Style { nowrap: true, ..style.clone() }, inner, k)
                })
                .collect();
            Count { delay, steps }
        });
        self.missed(Some(self.nodes[i].label.clone()));
        Text { words: d.text, lines, glyphs, spans: d.spans, stagger: d.stagger, split: d.split, count, caret: None, fit: d.fit > 0 }
    }

    fn relive(&mut self, holder: taffy::NodeId, held: &HashMap<usize, bool>, less: f32) -> Result<(), String> {
        let mut changes = std::mem::take(&mut self.changes);
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut left = changes.into_iter().peekable();
        let first: Vec<Style> = self.nodes.iter().map(|n| n.style.clone()).collect();
        let mut last: Vec<Option<(Rect, Rect)>> = vec![None; self.nodes.len()];
        for (i, l) in last.iter_mut().enumerate() {
            *l = Some((self.nodes[i].rect, self.nodes[i].rect));
        }
        while let Some(t) = left.peek().map(|c| c.0) {
            let mut fresh: HashMap<usize, Draft> = HashMap::new();
            while let Some((_, i, change)) = left.next_if(|c| (c.0 - t).abs() < 1e-6) {
                match change {
                    Change::Lay(lay) => self.tree.set_style(self.ids[i], lay).map_err(|e| e.to_string())?,
                    Change::Words(d, s) => {
                        self.nodes[i].style = s;
                        fresh.insert(i, d.copy());
                        self.texts.insert(i, d);
                        let _ = self.tree.mark_dirty(self.ids[i]);
                    }
                }
            }
            self.arrange(holder, held, less)?;
            let mut hidden = vec![false; self.nodes.len()];
            for i in 0..self.nodes.len() {
                let up = self.nodes[i].parents.last().copied();
                hidden[i] = up.is_some_and(|p| hidden[p]) || self.tree.style(self.ids[i]).is_ok_and(|s| s.display == taffy::Display::None);
                let at = self.frame(i).and_then(|p| last[p]).map_or((0.0, 0.0), |r| (r.0.x0, r.0.y0));
                let now = self.spot(i, at)?;
                if hidden[i] {
                    continue;
                }
                let same = last[i].is_some_and(|b| [b.0.x0 - now.0.x0, b.0.y0 - now.0.y0, b.0.x1 - now.0.x1, b.0.y1 - now.0.y1].iter().all(|d| d.abs() < 0.01));
                let draft = fresh.remove(&i).or_else(|| (!same).then(|| self.texts.get(&i).map(Draft::copy)).flatten());
                let made = draft.map(|d| self.set(i, d, now.1, held.get(&i), less));
                if same && made.is_none() {
                    continue;
                }
                last[i] = Some(now);
                let beat = 1.0 / self.fps as f64;
                let n = &mut self.nodes[i];
                let k = n.acts.get_or_insert_with(|| Box::new(Acts { from: f64::NEG_INFINITY, to: f64::INFINITY, beat, ..Default::default() }));
                if !same {
                    if k.spots.is_empty() && k.from < t - 1e-6 {
                        k.spots.push((f64::NEG_INFINITY, n.rect));
                    }
                    k.spots.push((t, now.0));
                }
                if let Some(x) = made {
                    if k.texts.is_empty() && k.from < t - 1e-6 {
                        if let Kind::Text(old) = std::mem::replace(&mut n.kind, Kind::Box) {
                            k.texts.push((f64::NEG_INFINITY, old));
                        }
                    }
                    k.texts.push((t, x));
                }
            }
        }
        for (n, s) in self.nodes.iter_mut().zip(first) {
            n.style = s;
            let Some(k) = &mut n.acts else { continue };
            if let Some(r) = k.spots.first() {
                n.rect = r.1;
            }
            if let Some(x) = k.texts.iter().max_by_key(|x| x.1.glyphs.iter().map(|g| g.glyphs.len()).sum::<usize>()) {
                if let Some(i) = n.label.find(" \"") {
                    n.label = format!("{} \"{}\"", &n.label[..i], short(&x.1.words));
                }
                n.kind = Kind::Text(x.1.copy());
            }
        }
        Ok(())
    }

    fn image(&mut self, src: &str, place: &str) -> Option<(Arc<clip::Pic>, u64)> {
        if src.contains("://") {
            self.fail("image", place, "pictures must be local files, so the film always renders the same");
            return None;
        }
        let path = self.dir.join(src);
        if let Some(x) = self.images.get(&path) {
            return x.clone();
        }
        let made = fetch(self.dir, src).map_err(|m| format!("the picture {m}")).and_then(|b| {
            pixels(&b).ok_or_else(|| format!("the picture {}", unread(&b, src)))
        });
        let made = made.map_err(|m| self.fail("image", place, m)).ok().map(|(p, tag)| (clip::Pic::file(p, tag, self.dir, src), tag));
        self.images.insert(path, made.clone());
        made
    }

    fn artwork(&mut self, src: &str, place: &str, style: &Style) -> Option<Drawing> {
        if src.contains("://") {
            self.fail("image", place, "pictures must be local files, so the film always renders the same");
            return None;
        }
        let made = fetch(self.dir, src).map_err(|m| format!("the picture {m}")).and_then(|b| crate::artwork::open(&b, style, &mut |text, st| self.line(text, st)).map_err(|m| format!("the picture \"{src}\" {m}")));
        match made {
            Ok(a) => {
                let mut notes: Vec<String> = a.notes.iter().map(|n| format!("the picture \"{src}\", {n}")).collect();
                for (list, said) in &a.fonts {
                    let all: Vec<&str> = list.split(',').map(|f| f.trim().trim_matches(['"', '\''])).filter(|f| !f.is_empty()).collect();
                    let found = all.iter().position(|f| self.has(f));
                    if let Some(first) = all.first().filter(|_| found != Some(0)) {
                        notes.push(format!("the picture \"{src}\", {said} is set in the font \"{first}\", which was not found. It is drawn in {}, so it does not look like the original. Put the .ttf or .otf file of {first} in a \"fonts\" folder beside the film, or export the logo with its text as outlines", found.map_or("Inter", |k| all[k])));
                    }
                }
                for text in notes {
                    if !self.problems.iter().any(|p| p.text == text) {
                        self.problems.push(Problem { error: false, code: "logo", text, place: place.to_string(), time: None });
                    }
                }
                Some(a.drawing)
            }
            Err(m) => {
                self.fail("image", place, m);
                None
            }
        }
    }

    fn wish(&mut self, e: ElementRef, node: usize, group: Option<usize>, place: &str) {
        if self.ghost {
            return;
        }
        let ids = std::iter::once(e).chain(e.ancestors().filter_map(ElementRef::wrap).take_while(|x| x.value().name() != "scene")).filter_map(|x| x.value().id()).map(|i| format!("#{i}")).collect();
        let mut lost = vec![];
        if let Some(v) = e.value().attr("moves").filter(|v| !self.raw.contains("<moves") && !crate::kinds::known(v)) {
            lost.push("moves");
            self.idle(place, crate::kinds::read(v, &[]).err().map_or(format!("moves=\"{v}\" does nothing"), |m| format!("{m}. It does nothing here")));
        }
        if let Some(m) = e.value().attr("goal").and_then(crate::physics::unclear) {
            lost.push("goal");
            self.idle(place, format!("{m}. It does nothing here"));
        }
        match crate::physics::Ask::read(&|k| e.value().attr(k).filter(|_| !lost.contains(&k)).map(str::to_string), ids, bare(e)) {
            Ok(Some(ask)) => self.wishes.push(crate::physics::Wish { node, group, ask }),
            Ok(None) => {}
            Err(m) => self.fail("physics", place, m),
        }
    }

    fn told(&mut self, scene: usize, place: &str, told: crate::physics::Told) {
        for m in &told.notes {
            self.problems.push(Problem { error: false, code: "physics", text: m.clone(), place: place.to_string(), time: None });
        }
        for (name, at, volume, from) in &told.sounds {
            self.wrote = from.clone();
            self.effect(name, self.scene.0 + at, *volume, place);
        }
        let (made, said) = crate::cues::build(&told.knocks);
        for (bad, who, text) in said {
            if bad { self.fail("sound", &format!("{place} {who}"), text) } else { self.heed(&format!("{place} {who}"), text) }
        }
        for m in made {
            self.cues.push(Cue { from: m.from, fade: (0.0, sound::EASE), ..sound::made(m.recipe, self.scene.0 + m.at, m.volume) });
        }
        if self.auto.0 && !self.ghost {
            for (name, at, volume, from) in &told.quiet {
                self.wrote = from.clone();
                self.effect(name, self.scene.0 + at, *volume, place);
            }
        }
        match self.falls.iter_mut().find(|f| f.0 == scene) {
            Some(f) => {
                f.1.knocks.extend(told.knocks);
                f.1.events.extend(told.events);
                f.1.lines.extend(told.lines);
                f.1.limbs.extend(told.limbs);
            }
            None => self.falls.push((scene, told)),
        }
    }

    fn world(&mut self, e: ElementRef, place: &str, style: &Style) -> Option<Clip> {
        let texts: Vec<crate::world::Lettered> = e
            .descendants()
            .filter_map(ElementRef::wrap)
            .filter(|c| c.value().name() == "text" && !c.ancestors().filter_map(ElementRef::wrap).any(|x| x.value().name() == "skin"))
            .map(|c| {
                let mut st = style.clone();
                st.size = 100.0;
                if let Some(f) = c.value().attr("font") {
                    st.family = f.to_string();
                }
                if let Some(w) = c.value().attr("weight").and_then(|v| v.parse::<f32>().ok()) {
                    st.weight = w;
                }
                let words = c.text().collect::<String>();
                let words = words.trim();
                let whole = self.line(words, &st).0;
                let by = c.value().attr("split").map(str::trim);
                if !matches!(by, Some("letters" | "words")) {
                    return (whole, vec![]);
                }
                let mut each: Vec<(String, vello_cpu::kurbo::BezPath)> = vec![];
                let ends: Vec<usize> = words.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
                let mut from = 0;
                for (k, end) in ends.iter().enumerate() {
                    let c = &words[from..*end];
                    let last = k + 1 == ends.len() || words[*end..].starts_with(char::is_whitespace);
                    if c.trim().is_empty() {
                        from = *end;
                        continue;
                    }
                    if by == Some("words") && !last {
                        continue;
                    }
                    let (mut path, own) = self.line(c, &st);
                    let x = self.line(&words[..*end], &st).1 - own;
                    path.apply_affine(Affine::translate((x as f64, 0.0)));
                    each.push((c.to_string(), path));
                    from = *end;
                }
                (whole, each)
            })
            .collect();
        let (html, lost) = self.on_words(e, place);
        let page = (html != e.html()).then(|| Html::parse_fragment(&html));
        let e = page.as_ref().and_then(|p| p.root_element().descendants().filter_map(ElementRef::wrap).find(|x| x.value().name() == "world")).unwrap_or(e);
        let said = crate::known::world(e);
        let wrong = lost || said.iter().any(|s| s.error);
        for s in said {
            if s.error {
                self.fail("world", place, s.text);
            } else if !self.problems.iter().any(|p| p.text == s.text && p.place == place) {
                self.problems.push(Problem { error: false, code: "no-effect", text: s.text, place: place.to_string(), time: None });
            }
        }
        if wrong {
            return None;
        }
        let (w, h) = (self.w as usize, self.h as usize);
        let fps = self.fps as f64;
        let frames = ((self.scene.1 * fps).round() as usize).max(1);
        let cache = self.dir.join(".postyframes");
        let tag = crate::world::tag(&format!("{}|{:x}", crate::tags::unlined(&html), used(self.dir, &html)), w, h, fps, frames);
        let dir = crate::world::folder(&cache, tag);
        match crate::world::read(e, self.dir, self.scene.1, (w, h, fps), &texts) {
            Ok(mut world) => {
                let mut told = std::mem::take(&mut world.told);
                told.knocks.extend(world.sounding(self.scene.1));
                crate::cues::round(&mut told.knocks, &|t| world.eye(t));
                told.knocks.iter_mut().filter(|k| k.words.as_deref().is_some_and(crate::foley::tyre)).for_each(|k| k.joint = world.joint(&k.way));
                let listens = world.listens();
                self.told(self.count, place, told);
                crate::clear::wait(tag, crate::world::lend(world, tag, &html, self.dir, self.scene.1, texts), listens);
                Some(Clip { dir, tag, frames, size: (w as u16, h as u16), fps, start: 0.0, speed: Ramp::plain(1.0), repeat: false, clear: false, spots: None, shot: None, cuts: vec![] })
            }
            Err(m) => {
                self.fail("world", place, m);
                None
            }
        }
    }

    fn on_words(&mut self, e: ElementRef, place: &str) -> (String, bool) {
        const THINGS: [&str; 7] = ["mesh", "model", "text", "flame", "particles", "group", "thing"];
        let mut html = e.html();
        let mut tags = vec![];
        crate::tags::scan(&html, 0, &mut tags, &mut vec![], &mut vec![]);
        let mut times = vec![];
        for t in &tags {
            let name = t.name.as_str();
            for a in &t.attrs {
                let key = a.name.as_str();
                let words = crate::tree::plain(&html[a.value.clone()]);
                let on = format!("{place} <{name}>");
                if name == "let" {
                    if let Some(phrase) = formula::moment(&words) {
                        times.push((a.value.clone(), self.heard(key, &words, phrase, 0.0, &on).map(|t| format!("{t:.3}"))));
                    }
                    continue;
                }
                let takes = match key {
                    "at" => ["shot", "mood", "morph", "coat"].contains(&name),
                    "from" => name == "light" || THINGS.contains(&name),
                    "to" => THINGS.contains(&name),
                    _ => false,
                };
                let plain = words.trim().trim_end_matches('s').parse::<f64>().is_ok();
                if !takes || plain || key != "at" && (words.trim().is_empty() || words.contains('{') || words.trim().starts_with('#')) {
                    continue;
                }
                let early = if key == "to" { 0.0 } else { 0.1 };
                times.push((a.value.clone(), self.heard(key, &words, &words, early, &on).map(|t| format!("{t:.3}s"))));
            }
        }
        times.sort_by_key(|x| x.0.start);
        let lost = times.iter().any(|x| x.1.is_none());
        for (at, from) in times.into_iter().rev() {
            html.replace_range(at, from.as_deref().unwrap_or("0"));
        }
        (html, lost)
    }

    fn songs(&self, up: ElementRef, start: f64, end: f64) -> Vec<crate::pulse::Song> {
        up.child_elements().filter(|e| e.value().name() == "audio" && e.value().attr("data-heard").is_none()).filter_map(|e| {
            let src = e.value().attr("src")?;
            let (file, tag, long) = sound::file(self.dir, src).ok()?;
            let time = |k: &str| e.value().attr(k).and_then(|v| v.trim().parse().ok().or_else(|| seconds(v).ok())).unwrap_or(0.0);
            let (at, skip) = (start + time("start"), time("skip"));
            let long = long - skip;
            let turn = e.value().attr("loop").map(|_| long);
            let tempo = e.value().attr("tempo").and_then(|v| v.trim().parse::<f64>().ok()).filter(|t| (30.0..=240.0).contains(t));
            (long > 0.0).then(|| crate::pulse::Song { src: src.into(), file, tag, start: at, end: if turn.is_some() { end } else { end.min(at + long) }, skip, turn, tempo })
        }).collect()
    }

    fn count(&mut self, e: ElementRef, name: &str, root: ElementRef) {
        crate::pulse::GRID.set(None);
        let at = self.total;
        let uses: Vec<(String, String, String)> = e.descendants().filter_map(ElementRef::wrap).flat_map(|x| x.value().attrs().filter(|(k, v)| (x.value().name() != "voice" && ["at", "until", "start", "falls", "lands", "count-duration", "count-delay", "hold", "each", "time", "level-time"].contains(k) || *k == "duration" && x.value().name() == "scene") && crate::pulse::said(v).is_some()).map(|(k, v)| (bare(x), k.to_string(), v.to_string())).collect::<Vec<_>>()).collect();
        let Some(first) = uses.first() else { return };
        let own = self.songs(e, at, 36000.0);
        let song = own.into_iter().chain(self.songs(root, 0.0, 36000.0)).find(|s| s.end > at + 0.5);
        let what = format!("{}=\"{}\"", first.1, first.2);
        let made = song.ok_or(format!("{what} needs music that plays here: <audio src=\"music.mp3\"/> in the film or in this scene")).and_then(|s| {
            let p = sound::pulse(&s).map_err(|m| format!("{what} can't be placed on \"{}\": {m}. Write the time in seconds, or take other music", s.src))?;
            let times: Vec<f64> = s.beats(&p, at + 600.0).into_iter().filter(|t| *t > at - 0.03).map(|t| (t - at).max(0.0)).collect();
            Ok((s.src, crate::pulse::Grid { times, period: p.period }))
        });
        let grid = match made {
            Ok((src, g)) => {
                for (who, k, v) in &uses {
                    let far = match crate::pulse::said(v) {
                        Some(crate::pulse::Said::Beat(n)) => n,
                        Some(crate::pulse::Said::Beats(n)) if k == "duration" => n,
                        _ => 0.0,
                    };
                    if far > g.times.len() as f64 {
                        self.fail("beat", who, format!("{k}=\"{v}\": \"{src}\" has only {} beats left from the start of scene {name}. Use loop on the <audio>, or a smaller number", g.times.len()));
                    }
                }
                g
            }
            Err(m) => {
                self.fail("beat", &first.0, m);
                crate::pulse::Grid { times: (0..64).map(|k| k as f64 * 0.5).collect(), period: 0.5 }
            }
        };
        crate::pulse::GRID.set(Some(grid));
    }

    fn trim(&mut self, e: ElementRef) -> Option<Trim> {
        let own = |k: &str| e.value().attr(k);
        let place = bare(e);
        let src = own("src").unwrap_or("");
        for k in ["skip", "speed", "loop", "until"] {
            if own(k).is_some() {
                self.fail("cut", &place, format!("{k} does not work together with keep, drop or pauses: they already say which parts of \"{src}\" play, one after the other. Take {k} out"));
                return None;
            }
        }
        if let Some(v) = own("pauses") {
            self.unclear_pauses(&place, v);
        }
        let pauses = own("pauses").and_then(longest_pause);
        let start = attr_seconds(e, "start").ok().flatten().unwrap_or(0.0);
        let made = inside(self.dir, src).map_err(|m| format!("the video {m}")).and_then(|file| {
            let cache = self.dir.join(".postyframes");
            let exact = pauses.is_none() && own("pauses").is_none() && [own("keep"), own("drop")].into_iter().flatten().all(crate::trim::timed);
            let away = own("words").is_none() && if exact { sound::unheard(self.dir, &cache, src).is_some() } else { self.unheard(src, &cache) };
            let needs = !away && [own("keep"), own("drop")].into_iter().flatten().any(|v| !crate::trim::timed(v));
            let drop = own("drop").and_then(|d| if away { crate::trim::seconds(d) } else { Some(d.to_string()) });
            let words = match own("words") {
                None if away => vec![],
                Some(w) => sound::words(self.dir, w)?.words,
                None => match sound::heard(self.dir, &self.dir.join(".postyframes"), src) {
                    Ok(s) => s.words,
                    Err(m) if needs => return Err(m),
                    Err(_) => vec![],
                },
            };
            let loud = crate::trim::loud(&file, &words)?;
            crate::trim::plan(&words, &loud, &crate::trim::Ask { name: src, keep: own("keep").filter(|k| !away || crate::trim::timed(k)), drop: drop.as_deref(), pauses, fps: self.fps as f64 }).map(|p| (p, loud))
        });
        match made {
            Ok((plan, loud)) => Some(Trim { node: e.id(), src: src.to_string(), start, plan: Arc::new(plan), loud }),
            Err(m) => {
                self.fail("cut", &place, m);
                None
            }
        }
    }

    fn unclear_pauses(&mut self, place: &str, v: &str) {
        if longest_pause(v).is_none() {
            self.idle(place, format!("pauses=\"{v}\" does nothing: write pauses=\"out\", or the longest pause that may stay, like pauses=\"0.4s\""));
        }
    }

    fn trimmed(&mut self, e: ElementRef, place: &str, x: &Trim) -> Option<Clip> {
        let file = inside(self.dir, &x.src).ok()?;
        took(x.src.clone());
        let (punch, aim) = match e.value().attr("punch").map(crate::trim::punch) {
            None => (1.0, crate::trim::Aim::Middle),
            Some(Some(p)) => p,
            Some(None) => {
                self.fail("attribute", place, "punch is how much larger the picture is after a cut, from 1 to 2, like punch=\"1.08\". What it comes closer to may follow: punch=\"1.3 face\", or a place in the picture, punch=\"1.3 40% 30%\"");
                (1.0, crate::trim::Aim::Middle)
            }
        };
        let mut all: Vec<Clip> = vec![];
        for p in &x.plan.pieces {
            let wish = Wish { skip: p.from, start: 0.0, length: p.long, speed: Ramp::plain(1.0), repeat: false, most: (self.w as u32, self.h as u32), fps: self.fps };
            match clip::open(&self.dir.join(".postyframes"), &file, &wish) {
                Ok(c) => {
                    self.lost(place, &x.src, &c);
                    all.push(c);
                }
                Err(m) => {
                    self.fail("video", place, m);
                    return None;
                }
            }
        }
        let tag = hash(all.iter().map(|c| format!("{:x}|", c.tag)).collect::<String>().as_bytes());
        let mut first = 0;
        let (mut turned, mut large) = (0.0, false);
        let cuts: Vec<clip::Cut> = all.iter().zip(&x.plan.pieces).enumerate().map(|(i, (c, p))| {
            let long = (p.long * self.fps as f64).round() as usize;
            if i > 0 && p.at - turned >= PUNCH - 1e-6 {
                (turned, large) = (p.at, !large);
            }
            let (grown, aim) = match aim {
                _ if !large => (1.0, None),
                crate::trim::Aim::Middle => (punch, None),
                crate::trim::Aim::At(x, y) => (punch, Some((x, y))),
                crate::trim::Aim::Face => match crate::face::main(&file, p.from, p.from + p.long) {
                    Some(f) => (punch.min(0.45 / f.h.max(0.01)).max(1.0), Some((f.x + f.w / 2.0, f.y + f.h * 0.4))),
                    None => (punch, None),
                },
            };
            let cut = clip::Cut { first, frames: c.frames.min(long).max(1), dir: c.dir.clone(), tag: c.tag, grown, aim };
            first += long;
            cut
        }).collect();
        let volume = match e.value().attr("volume").map(str::parse::<f64>) {
            None => 1.0,
            Some(Ok(v)) if (0.0..=4.0).contains(&v) => v,
            Some(_) => {
                self.fail("attribute", place, "volume must be a number from 0 to 4");
                1.0
            }
        };
        let end = (x.start + x.plan.long).min(self.scene.1);
        if x.start + x.plan.long < self.scene.1 - 0.15 {
            self.fail("video", place, format!("the kept parts of \"{}\" last {:.2} s but the scene lasts {:.2} s. Use duration=\"video\" on the scene, or keep more", x.src, x.start + x.plan.long, self.scene.1));
        } else if x.start + x.plan.long > self.scene.1 + 0.05 && !self.deaf {
            self.problems.push(Problem { error: false, code: "cut-short", text: format!("{place}: the kept parts of \"{}\" last {:.2} s, but the scene ends at {:.2} s, so the end is lost. Use duration=\"video\" on the scene, or keep less", x.src, x.start + x.plan.long, self.scene.1), place: place.to_string(), time: Some((self.scene.0 + self.scene.1, self.scene.0 + self.scene.1)) });
        }
        if volume > 0.0 {
            let from = self.scene.0 + x.start;
            self.cues.push(Cue { source: Source::File(file, tag), start: from, end: self.scene.0 + end, skip: 0.0, volume, fade: (0.0, 0.0), speech: true, repeat: false, round: None, cuts: x.plan.pieces.iter().map(|p| [p.at, p.from, p.long]).collect(), pace: None, under: None, from: sound::Written { before: format!("On {} write: ", named(e)), text: String::new(), gain: volume } });
        }
        for (t, text) in &x.plan.notes {
            let at = x.plan.pieces.iter().find(|p| (p.from - t).abs() < 0.1 || (p.from + p.long - t).abs() < 0.1).map_or(0.0, |p| if (p.from - t).abs() < 0.1 { p.at } else { p.at + p.long }) + self.scene.0 + x.start;
            self.problems.push(Problem { error: false, code: "loud-cut", text: format!("{place}: {text}"), place: place.to_string(), time: Some((at, at)) });
        }
        let mut c = all.into_iter().next()?;
        (c.tag, c.start, c.frames, c.cuts) = (tag, x.start, first, cuts);
        if let Some(s) = c.shot.as_mut().map(Arc::make_mut) {
            (s.name, s.shown, s.volume, s.cut) = (x.src.clone(), (x.start, end), Some(volume), Some((x.plan.clone(), x.loud.clone())));
        }
        Some(c)
    }

    fn clip(&mut self, e: ElementRef, place: &str, moving: bool, style: &Style, at: f64) -> Option<Clip> {
        let src = e.value().attr("src").unwrap_or("");
        if src.is_empty() || src.contains("://") {
            self.fail("video", place, "the <video> needs src with a local file");
            return None;
        }
        if let Some(x) = self.trims.iter().find(|x| x.node == e.id()).cloned() {
            return self.trimmed(e, place, &x);
        }
        if is_cut(e) {
            return None;
        }
        if let Some(v) = e.value().attr("pauses") {
            self.unclear_pauses(place, v);
        }
        let mut time = |n: &str| attr_seconds(e, n).unwrap_or_else(|m| {
            self.fail("attribute", place, m);
            None
        });
        let (skip, start) = (time("skip").unwrap_or(0.0), time("start").unwrap_or(0.0));
        let talks = e.ancestors().filter_map(ElementRef::wrap).find(|a| a.value().name() == "scene").is_some_and(|s| s.descendants().filter_map(ElementRef::wrap).any(|c| c.value().name() == "captions" && c.value().attr("src") == Some(src)));
        let gone = e.value().attr("until").and_then(|_| style.anims.iter().filter(|a| ["leave", "pf-out"].contains(&a.name.as_str())).map(|a| if a.name == "leave" { a.delay + a.dur } else { a.delay }).reduce(f64::min)).map_or(self.scene.1, |t| t.min(self.scene.1));
        let length = (gone - start).max(0.1);
        let speed = e.value().attr("speed").map_or(Ok(Ramp::plain(1.0)), Ramp::read).unwrap_or_else(|m| {
            self.fail("attribute", place, m);
            Ramp::plain(1.0)
        });
        let repeat = moving || e.value().attr("loop").is_some();
        let file = match inside(self.dir, src) {
            Ok(p) => {
                took(src.to_string());
                p
            }
            Err(m) => {
                self.fail("video", place, format!("the video {m}"));
                return None;
            }
        };
        if let Some((t, v)) = speed.marks().find(|m| m.0 > length + 1e-6).filter(|_| speed.changes()) {
            self.idle(place, format!("the speed {v} at {t} s does nothing: the video is shown for only {length:.2} s, and the seconds count from its start"));
        }
        let rate = speed.changes().then(|| clip::rate(&file)).flatten();
        let fine = rate.map_or(1, |r| ((r.min(self.fps as f64 / speed.slowest().max(0.1)) / self.fps as f64 - 0.01).ceil() as u32).clamp(1, 8));
        let wish = Wish { skip, start, length, speed, repeat, most: (self.w as u32, self.h as u32), fps: self.fps * fine };
        match clip::open(&self.dir.join(".postyframes"), &file, &wish) {
            Ok(mut c) => {
                self.lost(place, src, &c);
                let late = at > 0.05 && !repeat && e.value().attr("start").is_none() && self.scene.1 > at;
                let begin = (at * 100.0).round() / 100.0;
                let cured = late && c.runs_out(gone).is_some_and(|end| end + at >= gone - 0.15);
                if let Some(end) = c.runs_out(gone).filter(|_| cured) {
                    self.fail("video", place, format!("the video ends after {end:.1} s but is shown until {gone:.1} s, because it runs from the start of the scene and not from its at. Add start=\"{begin}s\": then it begins at {skip:.2} s of the file when it appears"));
                } else if let Some(end) = c.runs_out(gone) {
                    let (what, less) = if gone < self.scene.1 { ("it is shown until", format!("until=\"{end:.1}s\"")) } else { ("the scene lasts", "make the scene shorter".to_string()) };
                    self.fail("video", place, format!("the video ends after {end:.0$} s but {what} {gone:.1} s. Add loop, or {less}", if wish.speed.changes() { 2 } else { 1 }));
                }
                let volume = match e.value().attr("volume").map(str::parse::<f64>) {
                    None => None,
                    Some(Ok(v)) if (0.0..=4.0).contains(&v) => Some(v),
                    Some(_) => {
                        self.fail("attribute", place, "volume must be a number from 0 to 4");
                        None
                    }
                };
                let loud = volume.filter(|v| *v > 0.0);
                if let Some(v) = loud {
                    let has = |n: &str| style.anims.iter().any(|a| a.name == n);
                    let round = repeat.then(|| c.frames as f64 / c.fps);
                    self.cues.push(Cue { source: Source::File(file, c.tag), start: self.scene.0 + start, end: self.scene.0 + gone, skip, volume: v, fade: (if has("pf-in") { 0.008 } else { 0.05 }, if has("pf-out") { 0.008 } else { 0.2 }), speech: talks, repeat, round, cuts: vec![], pace: (!wish.speed.even()).then(|| wish.speed.clone()), under: None, from: sound::Written { before: format!("On {} write: ", named(e)), text: String::new(), gain: v } });
                }
                if let Some(s) = c.shot.as_mut().and_then(Arc::get_mut) {
                    (s.name, s.shown, s.volume, s.rate) = (src.to_string(), (at.max(0.0), gone), volume, rate);
                }
                if late && !cured {
                    let text = format!("{place} appears at {at:.2} s, but \"{src}\" already runs from the start of the scene: the first picture seen is {:.2} s into the file, not {skip:.2} s. To begin at {skip:.2} s add start=\"{}s\". If it is meant, start=\"0s\" says so", skip + wish.speed.place(at), begin);
                    self.problems.push(Problem { error: false, code: "late-start", text, place: place.to_string(), time: Some((self.scene.0 + at, self.scene.0 + at)) });
                }
                Some(c)
            }
            Err(m) => {
                self.fail("video", place, m);
                None
            }
        }
    }

    fn drawing(&mut self, e: ElementRef, style: &Style, place: &str) -> Drawing {
        let n: Vec<f64> = e.value().attr("viewbox").or(e.value().attr("viewBox")).unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect();
        let view = match n[..] {
            [x, y, w, h] if w > 0.0 && h > 0.0 => Rect::new(x, y, x + w, y + h),
            _ => {
                self.fail("svg", place, "the <svg> needs a viewBox, like viewBox=\"0 0 24 24\"");
                Rect::new(0.0, 0.0, 24.0, 24.0)
            }
        };
        let stagger = attr_seconds(e, "stagger").unwrap_or_else(|m| {
            self.fail("attribute", place, m);
            None
        });
        let mut out = Drawing { view, pieces: vec![], groups: vec![], shades: vec![], stagger: stagger.unwrap_or(0.0), lets: vec![], ids: vec![], named: vec![], parts: vec![], letters: vec![], photo: false, lives: vec![] };
        self.names.clear();
        let mut root = style.clone();
        root.pen = style.pen;
        self.pieces(e, &root, &Attrs::new(), &[], &mut out, place);
        out
    }

    fn pointed<'e>(&mut self, e: ElementRef<'e>, id: &str, kind: &str) -> Option<ElementRef<'e>> {
        let fits = |x: &ElementRef| kind.is_empty() || x.value().name().eq_ignore_ascii_case(kind);
        for frame in e.ancestors().filter_map(ElementRef::wrap).filter(|a| !self.strange && a.value().attr("data-pf").is_some()) {
            let ids = self.frames.entry(frame.id()).or_insert_with(|| {
                let mut ids: HashMap<String, Vec<ego_tree::NodeId>> = HashMap::new();
                for x in frame.descendants().filter_map(ElementRef::wrap) {
                    if let Some(id) = x.value().id() {
                        ids.entry(id.to_string()).or_default().push(x.id());
                    }
                }
                ids
            });
            let found = ids.get(id).into_iter().flatten().filter_map(|n| e.tree().get(*n)).filter_map(ElementRef::wrap).find(fits);
            if found.is_some() {
                return found;
            }
        }
        e.tree().nodes().filter_map(ElementRef::wrap).find(|x| x.value().id() == Some(id) && fits(x))
    }

    fn used(&mut self, e: ElementRef, own: &Attrs, place: &str) -> Affine {
        let mut n = |k: &str| own.get(k).and_then(|v| match v.trim_end_matches("px").parse::<f64>() {
            Ok(x) => Some(x),
            Err(_) => {
                self.fail("svg", place, format!("{k}=\"{v}\" is not a number"));
                None
            }
        });
        let (x, y, w, h) = (n("x").unwrap_or(0.0), n("y").unwrap_or(0.0), n("width"), n("height"));
        let id = own.get("href").or(own.get("xlink:href")).map_or("", |v| v.trim_start_matches('#'));
        let target = self.pointed(e, id, "symbol");
        let view: Vec<f64> = target.and_then(|t| t.value().attr("viewbox").or(t.value().attr("viewBox"))).unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter_map(|v| v.parse().ok()).collect();
        let Some(v) = (view.len() == 4 && view[2] > 0.0 && view[3] > 0.0).then_some(view) else { return Affine::translate((x, y)) };
        let k = match (w, h) {
            (Some(w), Some(h)) => (w / v[2]).min(h / v[3]),
            (Some(w), None) => w / v[2],
            (None, Some(h)) => h / v[3],
            _ => 1.0,
        };
        Affine::translate((x, y)) * Affine::scale(k) * Affine::translate((-v[0], -v[1]))
    }

    fn shade(&mut self, e: ElementRef, v: &str, out: &mut Drawing) -> Result<Ink, String> {
        let id = v.trim_start_matches("url(").trim_end_matches(')').trim_matches(['"', '\'', ' ']).trim_start_matches('#');
        let g = self.pointed(e, id, "").ok_or(format!("no gradient has id=\"{id}\""))?;
        let round = match g.value().name().to_ascii_lowercase().as_str() {
            "lineargradient" => false,
            "radialgradient" => true,
            t => return Err(format!("<{t}> can't be used as a colour. Use linearGradient or radialGradient")),
        };
        let attrs = |x: ElementRef| -> Attrs { x.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        let stops: Vec<Attrs> = g.child_elements().filter(|x| x.value().name() == "stop").map(attrs).collect();
        out.shades.push(vector::shade(round, &attrs(g), &stops)?);
        Ok(Ink::Shade(out.shades.len() - 1))
    }

    fn pieces(&mut self, e: ElementRef, up: &Style, above: &Attrs, chain: &[usize], out: &mut Drawing, place: &str) {
        let tag = e.value().name();
        let own: Attrs = e.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut a = above.clone();
        for k in ["fill", "stroke", "stroke-width", "stroke-linecap", "stroke-dasharray", "fill-opacity", "stroke-opacity"] {
            if let Some(v) = own.get(k) {
                a.insert(k.into(), v.clone());
            }
        }
        let mut style = up.clone();
        let mut chain = chain.to_vec();
        let first = out.pieces.len();
        let mut group = None;
        if tag != "svg" {
            let name = format!("{place} {}", bare(e));
            style = self.style(e, up, &name).0;
            let p = style.pen;
            style.pen = Pen { fill: p.fill.or(up.pen.fill.filter(|_| !own.contains_key("fill"))), stroke: p.stroke.or(up.pen.stroke.filter(|_| !own.contains_key("stroke"))), width: p.width.or(up.pen.width.filter(|_| !own.contains_key("stroke-width"))), round: p.round.or(up.pen.round) };
            if let Some(v) = own.get("opacity").filter(|v| !v.contains('{')) {
                match v.parse::<f64>() {
                    Ok(x) if style.opacity == 1.0 => style.opacity = x,
                    Ok(_) => {}
                    Err(_) => self.fail("svg", &name, format!("opacity=\"{v}\" is not a number")),
                }
            }
            self.timing(e, &mut style, &name);
            let moves = self.moves(&style, &name);
            style.tints = tints(&moves, WITHIN);
            let own_life = life(e);
            let looks: Vec<(f64, Style)> = self.looks(e, up, &name).into_iter().map(|l| (l.0, l.1)).collect();
            let leans = |t: &[Tf]| t.iter().any(|t| matches!(t, Tf::Tilt(..)));
            if leans(&style.tf) || moves.iter().any(|m| m.frames.0.iter().any(|f| f.tf.as_ref().is_some_and(|t| leans(t)))) {
                self.fail("svg", &name, "rotateX and rotateY work on the whole <svg>, not on a part inside it");
            }
            let live = Live::read(&own, &["transform", "opacity"], &self.names).unwrap_or_else(|m| {
                self.fail("formula", &name, m);
                None
            });
            let first_look = live.as_ref().map(|l| l.at(&Now { t: 0.0, u: 0.0, slots: &out.slots(0.0) }));
            let spot = first_look.as_ref().and_then(|a| a.get("transform")).or(own.get("transform"));
            let at = spot.map_or(Ok(Affine::IDENTITY), |v| vector::transform(v)).unwrap_or_else(|m| {
                self.fail("svg", &name, m);
                Affine::IDENTITY
            });
            let at = if tag == "use" { at * self.used(e, &own, &name) } else { at };
            let mut cuts = vec![];
            let clip = own.get("clip-path").or(own.get("mask")).and_then(|v| {
                let id = v.trim().trim_start_matches("url(").trim_end_matches(')').trim_matches(['\'', '"', ' ']).trim_start_matches('#').to_string();
                let found = self.pointed(e, &id, "clippath");
                let Some(c) = found else {
                    self.fail("svg", &name, format!("clip-path=\"{v}\" needs a <clipPath id=\"{id}\"> with shapes in this film. Masks are not supported: use a clipPath"));
                    return None;
                };
                let mut all = vello_cpu::kurbo::BezPath::new();
                for k in c.child_elements() {
                    let attrs: Attrs = k.value().attrs().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                    let turn = attrs.get("transform").map_or(Ok(Affine::IDENTITY), |t| vector::transform(t)).unwrap_or(Affine::IDENTITY);
                    match Live::read(&attrs, &["cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "d", "points"], &self.names) {
                        Ok(Some(l)) => {
                            cuts.push((k.value().name().to_string(), l, turn));
                            continue;
                        }
                        Err(m) => {
                            self.fail("svg", &name, format!("in <clipPath id=\"{id}\">: {m}"));
                            continue;
                        }
                        Ok(None) => {}
                    }
                    match vector::shape(k.value().name(), &attrs) {
                        Ok(p) => all.extend((turn * p).iter()),
                        Err(m) => self.fail("svg", &name, format!("in <clipPath id=\"{id}\">: {m}")),
                    }
                }
                Some(all)
            });
            if clip.is_some() || !moves.is_empty() || !style.tf.is_empty() || style.own.iter().any(Option::is_some) || style.hidden != up.hidden || style.opacity < 1.0 || at != Affine::IDENTITY || tag == "use" || live.is_some() || own_life.is_some() || e.value().attr("join").is_some() || e.value().attr("data-thing").is_some() || e.value().attr("data-draw").is_some() || crate::alive::carried(e) || crate::physics::WORDS.iter().any(|k| own.contains_key(*k)) {
                group = Some(out.groups.len());
                self.wish(e, self.nodes.len(), group, &name);
                chain.push(out.groups.len());
                let twin = own_life.as_ref().and_then(|l| l.was.as_ref()).and_then(|w| self.past.get(w)).map(|p| p.0).filter(|i| *i < out.groups.len()).map(|i| out.groups[i].twin.unwrap_or(i));
                if let Some(l) = &own_life {
                    let p = self.past.entry(l.id.clone()).or_insert((0, 0.0, String::new()));
                    p.0 = out.groups.len();
                }
                let on = own_life.map(|l| (l.born.unwrap_or(f64::NEG_INFINITY), l.gone.unwrap_or(f64::INFINITY)));
                out.groups.push(Group { style: style.clone(), moves, place: at, area: Rect::ZERO, live, name: bare(e), clip, cuts, on, twin, looks, join: e.value().attr("join").map(str::to_string), mist: None });
            }
        }
        if tag == "use" {
            let id = own.get("href").or(own.get("xlink:href")).map_or("", |v| v.trim_start_matches('#'));
            let found = self.pointed(e, id, "");
            match found {
                _ if chain.len() > 12 => self.fail("svg", place, format!("<use href=\"#{id}\"> repeats itself")),
                Some(t) if t.value().name() == "symbol" => {
                    for c in t.child_elements() {
                        self.pieces(c, &style, &a, &chain, out, place);
                    }
                }
                Some(t) => self.pieces(t, &style, &a, &chain, out, place),
                None => self.fail("svg", place, format!("<use> needs href=\"#id\" of a drawing in this film. \"{id}\" was not found")),
            }
        } else if tag == "svg" || tag == "g" {
            let outer = self.names.clone();
            for c in e.child_elements().filter(|c| !matches!(c.value().name(), "title" | "desc" | "style" | "defs" | "symbol" | "clippath" | "clipPath" | "moves") && c.value().name() != crate::marks::TAG) {
                if c.value().name() == "let" {
                    if c.child_elements().next().is_some() {
                        self.fail("formula", place, "<let> holds only values, so what is inside it would not be drawn. Close it at once, <let a=\"1\"/>, and write the shapes after it");
                    }
                    self.known(c, out, place);
                    continue;
                }
                self.pieces(c, &style, &a, &chain, out, place);
            }
            self.names = outer;
        } else {
            let hard = own.get("data-pf-css").map_or("", String::as_str);
            let over = |l: &mut Self, k: &str| -> Vec<(f64, Ink)> {
                a.get(k).and_then(|v| formula::tracked(v)).map(formula::steps).unwrap_or_default().into_iter().map(|(t, v)| (t, match v.as_deref() {
                    None => if k == "fill" { Ink::Own(Color::BLACK) } else { Ink::None },
                    Some("none" | "transparent") => Ink::None,
                    Some(v) if v.eq_ignore_ascii_case("currentcolor") => Ink::Current,
                    Some(v) => style::color(v).map(Ink::Own).unwrap_or_else(|m| {
                        l.fail("svg", place, format!("{k}: {m}"));
                        Ink::None
                    }),
                })).collect()
            };
            let mut inks = [over(self, "fill"), over(self, "stroke")];
            for (i, k) in ["fill", "stroke"].into_iter().enumerate() {
                let css = if i == 0 { &mut style.pen.fill } else { &mut style.pen.stroke };
                if hard.split(' ').any(|h| h == k) {
                    *css = None;
                } else if css.is_some() {
                    inks[i].clear();
                }
                if !inks[i].is_empty() {
                    a.remove(k);
                }
            }
            let mut ink = |l: &mut Self, k: &str, css: Option<Ink>, d: Ink| css.unwrap_or_else(|| match a.get(k).map(|v| v.to_ascii_lowercase()).as_deref() {
                None => d,
                Some("none") => Ink::None,
                Some("currentcolor") => Ink::Current,
                Some(v) => if v.starts_with("url(") { l.shade(e, a.get(k).map_or("", String::as_str), out) } else { style::color(v).map(Ink::Own) }.unwrap_or_else(|m| {
                    l.fail("svg", place, format!("{k}: {m}"));
                    d
                }),
            });
            let (fill, stroke) = (ink(self, "fill", style.pen.fill, Ink::Own(Color::BLACK)), ink(self, "stroke", style.pen.stroke, Ink::None));
            let pen = Live::read(&a, &["stroke-width", "fill-opacity", "stroke-opacity"], &self.names).unwrap_or_else(|m| {
                self.fail("formula", place, m);
                None
            });
            let width = style.pen.width.filter(|_| !hard.split(' ').any(|h| h == "stroke-width")).or_else(|| a.get("stroke-width").and_then(|v| v.trim_end_matches("px").parse().ok())).unwrap_or(1.0);
            let round = style.pen.round.unwrap_or_else(|| a.get("stroke-linecap").is_some_and(|v| v == "round"));
            let see = |k: &str| a.get(k).and_then(|v| v.parse::<f64>().ok()).map_or(1.0, |v| v.clamp(0.0, 1.0));
            let level = own.get("level").and_then(|v| self.level(e, v, place));
            let alive = if tag == "text" { self.written(e, &style, &own, out).map(Some) } else { self.alive(e, tag, &own, place) };
            let made = match &alive {
                Err(m) => Err(m.clone()),
                Ok(Some(l)) => {
                    let slots = out.slots(0.0);
                    l.path(0.0, &slots, &crate::formula::Now { t: 0.0, u: 0.0, slots: &slots })
                }
                Ok(None) => vector::shape(tag, &own),
            };
            let live = alive.ok().flatten().filter(|l| !matches!(l, vector::Alive::Text { words: None, at: None, .. })).map(Box::new);
            match made {
                Ok(path) => {
                    if let Some(id) = own.get("id") {
                        out.ids.push((format!("#{id}"), out.pieces.len()));
                    }
                    let word = (tag == "text").then(|| (e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "), 100.0 / Self::letters(&style, &own).1));
                    let (fill, stroke) = (inks[0].first().map_or(fill, |i| i.1), inks[1].first().map_or(stroke, |i| i.1));
                    let inks = inks.iter().any(|i| !i.is_empty()).then(|| Box::new(inks));
                    let dash = own.get("data-pf-dash").cloned();
                    let slide = (dash.is_some() || own.contains_key("data-pf-slide")).then(|| Attrs::from([("dash".to_string(), dash.unwrap_or_default()), ("slide".to_string(), own.get("data-pf-slide").cloned().unwrap_or("0".into()))])).map(|m| Live::still(&m, &["dash", "slide"]));
                    let even = own.contains_key("data-pf-rule");
                    out.pieces.push(Piece { path, fill, stroke, width, round, opacity: (see("fill-opacity"), see("stroke-opacity")), groups: chain.clone(), level, live, pen, word, dash: a.get("stroke-dasharray").map(|v| v.split([' ', ',']).filter_map(|x| x.trim_end_matches("px").parse::<f64>().ok()).filter(|x| *x >= 0.0).collect()).filter(|d: &Vec<f64>| d.iter().sum::<f64>() > 0.0).unwrap_or_default(), even, inks, slide, under: own.contains_key("data-pf-under") })
                }
                Err(m) => self.fail("svg", place, m),
            }
        }
        origin(e, self.nodes.len(), first..out.pieces.len());
        if let Some(id) = own.get("id").filter(|_| out.pieces.len() > first) {
            out.named.push((format!("#{id}"), first..out.pieces.len()));
        }
        if tag != "svg" && out.pieces.len() > first {
            let names = e.value().id().map(|i| format!("#{i}")).into_iter().chain(e.value().classes().map(|c| format!(".{c}")));
            out.parts.extend(names.map(|n| (n, first, out.pieces.len())));
        }
        if let Some(g) = group {
            let area = out.pieces[first..].iter().map(|p| p.groups.iter().skip_while(|k| **k != g).skip(1).fold(Affine::IDENTITY, |m, k| m * out.groups[*k].place).transform_rect_bbox(p.path.bounding_box())).reduce(|a, b| a.union(b));
            let area = area.unwrap_or(Rect::ZERO);
            out.groups[g].area = area;
            let view = out.view;
            let s = &mut out.groups[g].style;
            if s.hinge > 0 && !s.hinged {
                s.origin = (style::Len::Px(0.0), style::Len::Px(0.0));
            }
            let o = &mut s.origin;
            if s.hinge == 2 {
                *o = (style::Len::Px(view.x0 + o.0.of(view.width())), style::Len::Px(view.y0 + o.1.of(view.height())));
            }
            if let style::Len::Px(x) = o.0
                && s.hinge != 1
            {
                o.0 = style::Len::Px(x - area.x0);
            }
            if let style::Len::Px(y) = o.1
                && s.hinge != 1
            {
                o.1 = style::Len::Px(y - area.y0);
            }
        }
    }

    fn known(&mut self, e: ElementRef, out: &mut Drawing, place: &str) {
        let mut left: Vec<(String, String)> = vec![];
        for (k, v) in e.value().attrs() {
            left.push((k.to_string(), match formula::moment(v) {
                Some(phrase) => match self.heard(k, v, phrase, 0.0, &format!("{place} <let>")) {
                    Some(t) => format!("{t:.3}"),
                    None => return,
                },
                None => v.trim().trim_start_matches('{').trim_end_matches('}').to_string(),
            }));
        }
        while !left.is_empty() {
            let names: Vec<String> = left.iter().map(|x| x.0.clone()).collect();
            let word = |v: &str, n: &str| v.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == n);
            let Some(i) = left.iter().position(|(_, v)| !names.iter().any(|n| word(v, n))) else {
                self.fail("formula", place, format!("<let> {} depend on each other", names.join(", ")));
                return;
            };
            let (name, v) = left.remove(i);
            match formula::read(&v, &self.names, false) {
                Ok(x) => {
                    self.names.insert(name, formula::Name::Slot(out.lets.len()));
                    out.lets.push(x);
                }
                Err(m) => {
                    self.fail("formula", place, format!("<let {name}>: {m}"));
                    return;
                }
            }
        }
    }

    fn alive(&mut self, e: ElementRef, tag: &str, own: &Attrs, place: &str) -> Result<Option<vector::Alive>, String> {
        const SHAPE: [&str; 16] = ["cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "d", "points", "morph"];
        if let Some((k, _)) = own.iter().find(|(k, v)| v.contains('{') && !v.starts_with("{@") && !SHAPE.contains(&k.as_str()) && !matches!(k.as_str(), "thick" | "transform" | "opacity" | "stroke-width" | "fill-opacity" | "stroke-opacity")) {
            if matches!(k.as_str(), "fill" | "stroke" | "color") {
                return Err(format!("{k} can't hold a formula. To change a colour over time, write {k}=\"currentColor\" and style=\"color: #first; animation: turn 1s 2s both\" with @keyframes turn {{ to {{ color: #next }} }}"));
            }
            return Err(format!("{k} can't hold a formula with t. Formulas work in the numbers of a shape, in transform, opacity and stroke-width, and in the words of <text>"));
        }
        if tag == "curve" {
            let take = |k: &str| own.get(k).map(|v| v.trim().trim_start_matches('{').trim_end_matches('}')).ok_or(format!("<curve> needs {k}. Write <curve u=\"0 1\" x=\"100 * u\" y=\"50 + 10 * sin(u * 9 + t)\"/>"));
            let u: Vec<f64> = own.get("u").map_or("0 1", String::as_str).split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let [from, to] = u[..] else { return Err("<curve u> needs two numbers, like u=\"0 1\"".into()) };
            let steps = own.get("steps").map_or(Ok(80), |v| v.parse::<usize>()).ok().filter(|n| (2..=1000).contains(n)).ok_or("<curve steps> must be from 2 to 1000")?;
            return Ok(Some(vector::Alive::Curve { x: formula::read(take("x")?, &self.names, true)?, y: formula::read(take("y")?, &self.names, true)?, from, to, steps, close: own.contains_key("close"), thick: own.get("thick").map(|v| formula::read(v.trim().trim_start_matches('{').trim_end_matches('}'), &self.names, true)).transpose()? }));
        }
        if let Some(v) = own.get("morph") {
            let start = match own.get("at") {
                None => 0.0,
                Some(w) => seconds(w).ok().or_else(|| sound::find(&self.said, w)).ok_or(format!("at=\"{w}\" is not a time"))?,
            };
            let each = attr_seconds(e, "each")?.unwrap_or(1.5).max(0.01);
            let first = own.get("d").map_or(String::new(), |d| format!("{d} | "));
            let hold = attr_seconds(e, "hold")?.unwrap_or(0.0).max(0.0);
            return vector::morph(&(first + v), start, each, hold).map(Some);
        }
        let _ = place;
        Ok(Live::read(own, &SHAPE, &self.names)?.map(|l| vector::Alive::Shape(tag.into(), l)))
    }

    fn level(&mut self, e: ElementRef, v: &str, place: &str) -> Option<vector::Level> {
        let part = |x: &str| x.trim().strip_suffix('%').and_then(|n| n.parse::<f64>().ok()).filter(|n| (0.0..=100.0).contains(n)).map(|n| n / 100.0);
        let (a, b) = v.trim().split_once(' ').unwrap_or(("0%", v));
        let color = style::color(e.value().attr("liquid").unwrap_or("#3b82f6"));
        let time = attr_seconds(e, "level-time").map(|t| t.unwrap_or(2.0).max(0.01));
        let start = e.value().attr("at").map_or(Some(0.0), |w| seconds(w).ok().or_else(|| sound::find(&self.said, w)));
        match (part(a), part(b), color, time, start) {
            (Some(from), Some(to), Ok(color), Ok(time), Some(start)) => Some(vector::Level { from, to, start, time, color }),
            _ => {
                self.fail("svg", place, format!("level=\"{v}\" can't be read. Write level=\"0% 70%\" liquid=\"#5a3a22\" at=\"1s\" level-time=\"2s\""));
                None
            }
        }
    }

    fn written(&mut self, e: ElementRef, style: &Style, own: &Attrs, out: &mut Drawing) -> Result<vector::Alive, String> {
        if let Some((k, _)) = own.iter().find(|(k, v)| v.contains('{') && !v.starts_with("{@") && !matches!(k.as_str(), "x" | "y" | "transform" | "opacity" | "stroke-width" | "fill-opacity" | "stroke-opacity")) {
            return Err(format!("{k} of <text> can't hold a formula with t. Use transform=\"scale({{...}})\" to change its size"));
        }
        let at = Live::read(&own.iter().filter(|(k, v)| matches!(k.as_str(), "x" | "y") && v.contains('{')).map(|(k, v)| (k.clone(), v.clone())).collect(), &["x", "y"], &self.names)?;
        let mut calm = own.clone();
        for k in ["x", "y"] {
            if calm.get(k).is_some_and(|v| v.contains('{')) {
                calm.insert(k.into(), "0".into());
                if e.child_elements().any(|c| c.value().attr(k).is_some()) {
                    return Err(format!("<tspan {k}> does not follow a <text {k}> with a formula. Move the whole text with transform=\"translate({{...}} 0)\""));
                }
            }
        }
        let text = e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.contains('{') {
            return Ok(vector::Alive::Text { still: self.lettering(e, style, &calm, out), words: None, at });
        }
        if e.child_elements().next().is_some() {
            return Err("a <text> with a formula in its words can't hold <tspan>. Write two <text>".into());
        }
        let (base, zoom, anchor, (x, y), drop) = Self::letters(style, &calm);
        let mut words = vector::Words { parts: vec![], signs: Default::default(), anchor, place: Affine::translate((x, y)) * Affine::scale(1.0 / zoom) * Affine::translate((0.0, drop)) };
        let one = self.line("0", &base).1;
        let gap = self.line("0 0", &base).1 - 2.0 * one;
        for (text, sum) in formula::sentence(&text, &self.names)? {
            if !text.is_empty() {
                let (path, wide) = self.line(text.trim(), &base);
                let (before, after) = (text.starts_with(' ') as u8 as f64 * gap, (text.ends_with(' ') && text != " ") as u8 as f64 * gap);
                words.parts.push(vector::Word::Still(Affine::translate((before, 0.0)) * path, before + wide + after));
            }
            if let Some((e, dec)) = sum {
                words.parts.push(vector::Word::Sum(e, dec));
            }
        }
        for c in "0123456789-.,".chars() {
            words.signs.insert(c, self.line(&c.to_string(), &base));
        }
        Ok(vector::Alive::Text { still: Default::default(), words: Some(words), at })
    }

    pub fn colour(&self, v: &str) -> Result<Color, String> {
        let vars = self.nodes.first().map(|n| n.style.vars.clone()).unwrap_or_default();
        style::color(&self.vars(v, &vars, 0)?)
    }

    pub fn lettered(&mut self, text: &str, size: f64, wide: f64) -> (Vec<Glyphs>, Rect) {
        let mut st = self.nodes[0].style.child();
        (st.size, st.weight, st.line, st.spacing, st.align, st.balance, st.italic, st.nowrap) = (size, 650.0, 1.12, -0.005, Align::Center, true, false, false);
        let d = Draft { runs: vec![(0..text.len(), 0, 0)], text: text.into(), spans: vec![Span { style: st.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
        let made = self.fonts.bake(text, &d, &st, Rect::new(0.0, 0.0, wide, 1e3), 1.0);
        let r = made.iter().map(|g| g.rect).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        self.missed(None);
        (made, r)
    }

    fn line(&mut self, text: &str, base: &Style) -> (vello_cpu::kurbo::BezPath, f64) {
        let mut path = vello_cpu::kurbo::BezPath::new();
        let d = Draft { runs: vec![(0..text.len(), 0, 0)], text: text.into(), spans: vec![Span { style: base.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
        let made = self.fonts.bake(text, &d, base, Rect::new(0.0, 0.0, 1e5, 1e3), 1.0);
        self.missed(None);
        let Some(all) = made.iter().map(|g| g.rect).reduce(|a, b| a.union(b)) else { return (path, 0.0) };
        let home = Affine::translate((-all.x0, -all.y0 - 74.0));
        made.iter().for_each(|g| path.extend(outlines(g).into_iter().map(|el| home * el)));
        self.letters = made.iter().flat_map(|g| (0..g.glyphs.len()).map(move |i| (g.at[i], home.transform_rect_bbox(outlines(&Glyphs { glyphs: vec![g.glyphs[i]], ..g.clone() }).bounding_box())))).filter(|l| l.1.area() > 0.0).collect();
        (path, all.width())
    }

    fn letters(style: &Style, own: &Attrs) -> (Style, f64, f64, (f64, f64), f64) {
        let num = |a: &Attrs, k: &str| a.get(k).and_then(|v| v.split_whitespace().next()).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok());
        let mut base = style.clone();
        (base.nowrap, base.align) = (true, Align::Start);
        if let Some(v) = num(own, "font-size") {
            base.size = v;
        } else if !own.contains_key("style") && own.get("class").is_none() {
            base.size = 16.0;
        }
        if let Some(v) = own.get("font-family") {
            base.family = v.clone();
        }
        match own.get("font-weight").map(String::as_str) {
            Some("bold") => base.weight = 700.0,
            Some(v) => base.weight = v.parse().unwrap_or(base.weight),
            None => {}
        }
        let anchor = match own.get("text-anchor").map(String::as_str).filter(|_| style.anchor.is_none()) {
            Some("middle") => 0.5,
            Some("end") => 1.0,
            _ => style.anchor.unwrap_or(0.0),
        };
        let drop = if own.get("dominant-baseline").is_some_and(|v| v == "middle" || v == "central") { 35.0 } else { 0.0 };
        let at = (num(own, "x").unwrap_or(0.0) + num(own, "dx").unwrap_or(0.0), num(own, "y").unwrap_or(0.0) + num(own, "dy").unwrap_or(0.0));
        let zoom = 100.0 / base.size.max(0.01);
        base.size = 100.0;
        (base, zoom, anchor, at, drop)
    }

    fn lettering(&mut self, e: ElementRef, style: &Style, own: &Attrs, out: &mut Drawing) -> vello_cpu::kurbo::BezPath {
        let num = |a: &Attrs, k: &str| a.get(k).and_then(|v| v.split_whitespace().next()).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok());
        let (base, zoom, anchor, (x, mut y), drop) = Self::letters(style, own);
        let clean = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut lines: Vec<(String, f64, f64)> = vec![];
        let mut path = vello_cpu::kurbo::BezPath::new();
        for c in e.children() {
            let (text, at) = match c.value() {
                Dom::Text(t) => (clean(t.to_string()), None),
                Dom::Element(_) => {
                    let Some(k) = ElementRef::wrap(c) else { continue };
                    if k.value().name().eq_ignore_ascii_case("textpath") {
                        match self.along(k, &base, (zoom, anchor, num(own, "x").unwrap_or(0.0) + num(own, "dx").unwrap_or(0.0), num(own, "dy").unwrap_or(0.0) + drop / zoom), out) {
                            Ok((made, note)) => {
                                path.extend(made);
                                if let Some(m) = note.filter(|m| !self.ghost && !self.problems.iter().any(|p| p.text == *m)) {
                                    self.problems.push(Problem { error: false, code: "text-path", text: m, place: bare(e), time: None });
                                }
                                continue;
                            }
                            Err(m) => self.idle(&bare(e), format!("<textPath> {m}. Its words stand in a straight line")),
                        }
                    }
                    let a: Attrs = k.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
                    let em = |v: &str| v.strip_suffix("em").and_then(|n| n.parse::<f64>().ok()).map(|n| n * 100.0 / zoom);
                    let down = a.get("dy").and_then(|v| em(v)).or(num(&a, "dy"));
                    (clean(k.text().collect()), (a.contains_key("x") || a.contains_key("y") || down.is_some()).then(|| (num(&a, "x").unwrap_or(x), num(&a, "y"), down.unwrap_or(0.0))))
                }
                _ => continue,
            };
            if text.is_empty() {
                continue;
            }
            match (at, lines.last_mut()) {
                (None, Some(l)) => l.0 += &format!(" {text}"),
                (None, None) => lines.push((text, x, y)),
                (Some((nx, ny, down)), _) => {
                    y = ny.unwrap_or(y) + down;
                    lines.push((text, nx, y));
                }
            }
        }
        let whole = e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let mut from = 0;
        for (text, x, y) in lines {
            let (made, wide) = self.line(&text, &base);
            let place = Affine::translate((x, y)) * Affine::scale(1.0 / zoom) * Affine::translate((-wide * anchor, drop));
            path.extend(made.iter().map(|el| place * el));
            if let Some(i) = whole[from..].find(&text).map(|i| i + from) {
                out.letters.extend(self.letters.iter().map(|l| (out.pieces.len(), (l.0.0 + i as u32, l.0.1 + i as u32), place.transform_rect_bbox(l.1))));
                from = i + text.len();
            }
        }
        path
    }

    fn along(&mut self, e: ElementRef, base: &Style, (zoom, anchor, x, down): (f64, f64, f64, f64), out: &mut Drawing) -> Result<(vello_cpu::kurbo::BezPath, Option<String>), String> {
        use vello_cpu::kurbo::{BezPath, ParamCurve, ParamCurveArclen, ParamCurveDeriv, PathSeg, Point};
        let a: Attrs = e.value().attrs().map(|(k, v)| (k.to_ascii_lowercase(), v.to_string())).collect();
        let text = e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let id = a.get("href").or(a.get("xlink:href")).map_or("", |v| v.trim()).trim_start_matches('#');
        let way = match a.get("path") {
            Some(d) => BezPath::from_svg(d).map_err(|m| format!("path=\"{d}\" can't be read: {m}"))?,
            None => {
                let found = self.pointed(e, id, "").filter(|_| !id.is_empty()).ok_or(format!("needs href=\"#id\" of a <path> in this film. \"{id}\" was not found"))?;
                let its: Attrs = found.value().attrs().map(|(k, v)| (k.to_string(), v.to_string())).collect();
                if let Some((k, _)) = its.iter().find(|(k, v)| v.contains('{') && SIZES.contains(&k.as_str())) {
                    return Err(format!("can't follow #{id} while its {k} is a formula. Give the words a path of plain numbers, and move the whole <text> with transform=\"translate({{…}} 0)\""));
                }
                let turn = its.get("transform").map_or(Ok(Affine::IDENTITY), |t| vector::transform(t))?;
                turn * vector::shape(found.value().name(), &its)?
            }
        };
        let way = if a.get("side").is_some_and(|v| v == "right") { way.reverse_subpaths() } else { way };
        let segs: Vec<(PathSeg, f64)> = way.segments().map(|s| (s, s.arclen(1e-3))).filter(|s| s.1 > 1e-9).collect();
        let long: f64 = segs.iter().map(|s| s.1).sum();
        if long <= 0.0 {
            return Err(format!("#{id} has no length"));
        }
        let from = match a.get("startoffset").map(|v| v.trim()) {
            None | Some("") => 0.0,
            Some(v) => match v.strip_suffix('%') {
                Some(p) => p.parse::<f64>().map(|p| p / 100.0 * long),
                None => v.trim_end_matches("px").parse::<f64>(),
            }.map_err(|_| format!("startOffset=\"{v}\" is a number or a percentage, like startOffset=\"50%\""))?,
        };
        let anchor = match a.get("text-anchor").map(String::as_str) {
            Some("middle") => 0.5,
            Some("end") => 1.0,
            Some(_) => 0.0,
            None => anchor,
        };
        let d = Draft { runs: vec![(0..text.len(), 0, 0)], text: text.clone(), spans: vec![Span { style: base.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
        let made = self.fonts.bake(&text, &d, base, Rect::new(0.0, 0.0, 1e5, 1e3), 1.0);
        self.missed(None);
        let Some(all) = made.iter().map(|g| g.rect).reduce(|a, b| a.union(b)) else { return Ok((BezPath::new(), None)) };
        let wide = all.width() / zoom;
        let start = from + x - wide * anchor;
        let spot = |want: f64| -> Option<(Point, f64)> {
            let mut left = want;
            for (i, (s, n)) in segs.iter().enumerate() {
                if left > *n && i + 1 < segs.len() {
                    left -= n;
                    continue;
                }
                let u = s.inv_arclen(left.clamp(0.0, *n), 1e-3);
                let slope = |u: f64| match s {
                    PathSeg::Line(l) => l.p1 - l.p0,
                    PathSeg::Quad(q) => q.deriv().eval(u).to_vec2(),
                    PathSeg::Cubic(c) => c.deriv().eval(u).to_vec2(),
                };
                let d = Some(slope(u)).filter(|d| d.hypot() > 1e-6).unwrap_or_else(|| slope(if u < 0.5 { u + 1e-3 } else { u - 1e-3 }));
                return Some((s.eval(u), d.y.atan2(d.x)));
            }
            None
        };
        let (mut path, mut lost) = (BezPath::new(), String::new());
        for g in &made {
            for i in 0..g.glyphs.len() {
                let x0 = g.glyphs[i].x as f64;
                let x1 = g.glyphs.get(i + 1).map_or(g.rect.x1, |n| n.x as f64);
                let mid = start + ((x0 + x1) / 2.0 - all.x0) / zoom;
                if !(0.0..=long).contains(&mid) {
                    lost += text.get(g.at[i].0 as usize..g.at[i].1 as usize).unwrap_or("");
                    continue;
                }
                let Some((p, turn)) = spot(mid) else { continue };
                let place = Affine::translate(p.to_vec2()) * Affine::rotate(turn) * Affine::translate((0.0, down)) * Affine::scale(1.0 / zoom) * Affine::translate((-(x0 + x1) / 2.0, -all.y0 - 74.0));
                let one = place * outlines(&Glyphs { glyphs: vec![g.glyphs[i]], ..g.clone() });
                let area = one.bounding_box();
                if area.area() > 0.0 {
                    out.letters.push((out.pieces.len(), g.at[i], area));
                }
                path.extend(one.iter());
            }
        }
        let size = 100.0 / zoom;
        let room = if anchor == 0.5 { 2.0 * (from + x).min(long - from - x) } else if anchor == 1.0 { from + x } else { long - from - x };
        let note = (!lost.trim().is_empty()).then(|| {
            let cure = if room > size { format!(". font-size=\"{:.0}\" fits, or make the path longer", (size * room / wide - 0.5).floor().max(1.0)) } else { ". Change startOffset or make the path longer".into() };
            format!("<textPath> \"{text}\" is {wide:.0} long and its path has room for {:.0}, so \"{lost}\" is not drawn{cure}", room.max(0.0))
        });
        Ok((path, note))
    }

    fn gather(&mut self, e: ElementRef, span: usize, d: &mut Draft, place: &str, keep: bool) {
        let keep = keep || e.value().name() == "pre";
        let quotes = (e.value().name() == "q").then(|| if e.ancestors().filter_map(ElementRef::wrap).filter(|a| a.value().name() == "q").count() % 2 == 0 { ['\u{201c}', '\u{201d}'] } else { ['\u{2018}', '\u{2019}'] });
        if let Some([open, _]) = quotes {
            d.sign(open, span);
        }
        for c in e.children() {
            match c.value() {
                Dom::Text(t) => {
                    let case = d.spans[span].style.case;
                    for ch in t.chars() {
                        if keep && ch == '\r' {
                            continue;
                        }
                        let ch = if !keep && ch.is_whitespace() { ' ' } else if keep && ch == '\t' { ' ' } else { ch };
                        if !keep && ch == ' ' && (d.text.is_empty() || d.text.ends_with([' ', '\n'])) {
                            continue;
                        }
                        let at = d.text.len();
                        let start_of_word = capitalize_next(&d.text);
                        match case {
                            1 => d.text.extend(ch.to_uppercase()),
                            2 => d.text.extend(ch.to_lowercase()),
                            3 if start_of_word => d.text.extend(ch.to_uppercase()),
                            _ => d.text.push(ch),
                        }
                        match d.runs.last_mut() {
                            Some((r, s, _)) if *s == span && r.end == at => r.end = d.text.len(),
                            _ => d.runs.push((at..d.text.len(), span, 0)),
                        }
                    }
                }
                Dom::Element(x) if x.name() == "br" => {
                    if !keep {
                        while d.text.ends_with(' ') {
                            d.text.pop();
                        }
                    }
                    d.text.push('\n');
                }
                Dom::Element(_) => {
                    let Some(k) = ElementRef::wrap(c) else { continue };
                    let name = k.value().name();
                    if name == crate::marks::TAG {
                        continue;
                    }
                    if !INLINE.contains(&name) {
                        self.fail("element", place, format!("<{name}> can't sit inside a line of text. Put the text in its own element"));
                        continue;
                    }
                    let place = format!("{place} {}", bare(k));
                    let parent = d.spans[span].style.clone();
                    let (mut style, lay) = self.style(k, &parent, &place);
                    style.lift += match name {
                        _ if style.sits.is_some() => 0.0,
                        "sup" => parent.size * 0.35,
                        "sub" => parent.size * -0.16,
                        _ => 0.0,
                    };
                    style.holder = span;
                    if let Some(side) = k.value().attr(crate::sides::MARK) {
                        let px = |l: taffy::style::CompactLength| if l.tag() == taffy::style::CompactLength::LENGTH_TAG { l.value() } else { 0.0 };
                        let (m, p) = (&lay.margin, &lay.padding);
                        style.room = (px(m.left.into_raw()) + px(p.left.into_raw()), px(m.right.into_raw()) + px(p.right.into_raw()));
                        let sized = !lay.size.width.is_auto() || !lay.size.height.is_auto();
                        let boxed = !style.fills.is_empty() && px(p.left.into_raw()) + px(p.right.into_raw()) + px(p.top.into_raw()) + px(p.bottom.into_raw()) > 0.0;
                        if sized || boxed || side == "before" && style.room.0 != 0.0 {
                            self.fail("style", &place, "inside a line of words it can only be words with a margin beside them. For a box with a size, a padding or a background write display: flex; align-items: center; gap: 8px on the element itself, then it stands beside the words");
                        }
                    }
                    if let Some(n) = ["count-from", "split", "fit", "path", "depth", "join"].into_iter().find(|n| k.value().attr(n).is_some()) {
                        let text = format!("{n}= does nothing on words inside a line. Give them an element of their own, or put {n} on the element around the line");
                        if !self.problems.iter().any(|p| p.text == text && p.place == place) {
                            self.problems.push(Problem { error: false, code: "no-effect", text, place: place.clone(), time: None });
                        }
                    }
                    self.timing(k, &mut style, &place);
                    let moves = self.moves(&style, &place);
                    style.tints = tints(&moves, WITHIN);
                    if style.tf.iter().any(|t| matches!(t, Tf::Tilt(..))) {
                        self.fail("style", &place, "rotateX and rotateY work on a whole block, not on words inside a line");
                    }
                    let looks = self.looks(k, &parent, &place).into_iter().map(|l| (l.0, l.1)).collect();
                    d.spans.push(Span { style, moves, looks });
                    let from = d.text.len();
                    self.gather(k, d.spans.len() - 1, d, &place, keep);
                    if let Some(n) = k.value().attr(crate::marks::WRAP) {
                        self.wrapped.push((n.to_string(), from, d.text.clone(), usize::MAX));
                    }
                    if let Some(n) = k.value().attr("id") {
                        self.wrapped.push((format!("#{n}"), from, d.text.clone(), usize::MAX));
                    }
                }
                _ => {}
            }
        }
        if let Some([_, close]) = quotes {
            d.sign(close, span);
        }
    }

    fn spoken(&mut self, text: &str, place: &str) -> Vec<f64> {
        let same = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let close = text.chars().any(crate::lang::close_script);
        let want: Vec<String> = crate::lang::words(text).into_iter().map(same).collect();
        let said: Vec<(String, f64)> = self.said.iter().map(|w| (same(&w.0), w.1, w.2)).filter(|w| !w.0.is_empty()).flat_map(|(w, a, b)| {
            let n = w.chars().count() as f64;
            if close { w.chars().enumerate().map(|(i, c)| (c.to_string(), a + (b - a) * i as f64 / n)).collect() } else { vec![(w, a)] }
        }).collect();
        let follow = |from: usize| {
            let mut next = from;
            want.iter().map(|w| {
                let long = if close { w.chars().count().max(1) } else { 1 };
                let hit = (next..said.len().min(next + 5 * long)).find(|i| said[*i..said.len().min(i + long)].iter().map(|s| s.0.as_str()).collect::<String>() == *w)?;
                next = hit + long;
                Some((said[hit].1 - 0.08).max(0.0))
            }).collect::<Vec<_>>()
        };
        let count = |v: &[Option<f64>]| v.iter().flatten().count();
        let best = (0..said.len()).map(follow).fold(vec![None; want.len()], |a, b| if count(&b) > count(&a) { b } else { a });
        if count(&best) * 2 < want.len().max(1) {
            self.fail("timing", place, if self.said.is_empty() { "split=\"voice\" needs a <voice> in this scene".to_string() } else { format!("split=\"voice\": the voice in this scene does not say \"{text}\"") });
        }
        let first = best.iter().flatten().next().copied().unwrap_or(0.0);
        let mut last = first - 0.12;
        best.into_iter().map(|t| {
            last = t.unwrap_or(last + 0.12).max(last);
            last
        }).collect()
    }

    fn draft(&mut self, e: ElementRef, style: &Style, moves: Vec<Move>, place: &str, at: f64) -> Draft {
        let (mut split, mut count) = (false, None);
        let mode = e.value().attr("split");
        let mut d = Draft { text: String::new(), runs: vec![], spans: vec![], stagger: vec![], split: false, count: None, fit: 0 };
        let inner = style.clone();
        d.spans.push(Span { style: inner, moves: if mode.is_some() { moves.into_iter().filter(|m| m.anim.name != "leave").collect() } else { vec![] }, looks: vec![] });
        self.gather(e, 0, &mut d, place, false);
        while d.text.ends_with([' ', '\n']) {
            d.text.pop();
        }
        let len = d.text.len();
        d.runs.retain_mut(|r| {
            r.0.end = r.0.end.min(len);
            r.0.start < r.0.end
        });
        if let Some(mode) = mode {
            split = true;
            let stagger = match attr_seconds(e, "stagger") {
                Ok(v) => v.unwrap_or(if mode == "letters" { 0.03 } else { 0.08 }),
                Err(m) => {
                    self.fail("attribute", place, m);
                    0.0
                }
            };
            if !matches!(mode, "words" | "letters" | "voice") {
                self.fail("attribute", place, format!("split=\"{mode}\" is not supported. Use words, letters or voice"));
            }
            let (mut part, mut out) = (0, vec![]);
            let starts = if mode == "letters" { crate::lang::letters(&d.text) } else { crate::lang::starts(&d.text) };
            for (r, s, _) in std::mem::take(&mut d.runs) {
                let mut at = r.start;
                let text = &d.text[r.clone()];
                for (i, _) in text.char_indices() {
                    let p = r.start + i;
                    if p > 0 && starts.binary_search(&p).is_ok() {
                        if p > at {
                            out.push((at..p, s, part));
                        }
                        (at, part) = (p, part + 1);
                    }
                }
                out.push((at..r.end, s, part));
            }
            d.runs = out;
            d.stagger = if mode == "voice" { self.spoken(&d.text, place) } else { (0..=part).map(|i| i as f64 * stagger).collect() };
        }
        if let Some(from) = e.value().attr("count-from") {
            let t = d.text.clone();
            let way = e.value().attr("data-number").and_then(figures::Side::named);
            let told = way.or_else(|| figures::speaks(e.ancestors().filter_map(ElementRef::wrap).find(|x| x.value().name() == "film")?.value().attr("lang")?));
            if way.is_none() && let Some(m) = figures::turned(&[t.as_str()], told, true) {
                self.problems.push(Problem { error: false, code: "number", text: m, place: named(e), time: None });
            }
            let parsed = figures::read(&t, told).filter(|f| !t[f.to..].contains(|c: char| c.is_ascii_digit())).and_then(|f| {
                let first = from.trim().parse().ok().filter(|_| way.is_some()).or_else(|| {
                    let (sign, rest) = from.trim().strip_prefix('-').map_or((1.0, from.trim()), |r| (-1.0, r));
                    figures::read(rest, told).filter(|x| x.from == 0 && x.to == rest.len()).map(|x| x.value * sign).or(rest.parse::<f64>().ok().map(|v| v * sign))
                })?;
                Some((first, f.value, t[..f.from].to_string(), t[f.to..].to_string(), f.digits, (f.group, f.side)))
            });
            let times = attr_seconds(e, "count-duration").and_then(|a| attr_seconds(e, "count-delay").map(|b| (a.unwrap_or(1.2), b.map_or_else(|| style.anims.iter().filter(|a| a.name != "leave").map(|a| a.delay).reduce(f64::min).unwrap_or(at), |b| at + b))));
            let pace = e.value().attr("count-ease").map_or(Some(Ease::Bezier(0.16, 1.0, 0.3, 1.0)), |v| style::ease(v.trim()));
            if pace.is_none() {
                self.fail("attribute", place, "count-ease takes an easing, like \"linear\", \"soft\" or \"ease-in-out\"");
            }
            match (parsed, times) {
                (Some((a, b, pre, post, dec, group)), Ok((dur, delay))) if d.spans.len() == 1 && !split => count = Some((a, b, dur, delay, pre, post, dec, group, pace.unwrap_or(Ease::Linear))),
                (_, Err(m)) => self.fail("attribute", place, m),
                _ => self.fail("attribute", place, "count-from needs plain text with one number in it, like \"$48,250\""),
            }
        }
        if let Some(v) = e.value().attr("fit") {
            match v.trim().parse::<usize>() {
                Ok(n) if (1..=8).contains(&n) => d.fit = n,
                _ => self.fail("attribute", place, format!("fit=\"{v}\" must be the most lines the text may take, like fit=\"2\"")),
            }
        }
        (d.split, d.count) = (split, count);
        d
    }

    fn pace(&mut self, e: ElementRef, place: &str, start: f64, skip: f64) -> Option<Ramp> {
        let scene = e.ancestors().filter_map(ElementRef::wrap).find(|a| a.value().name() == "scene")?;
        let src = e.value().attr("src");
        let time = |v: ElementRef, k: &str| attr_seconds(v, k).ok().flatten().unwrap_or(0.0);
        let all: Vec<(ElementRef, Ramp)> = scene.descendants().filter_map(ElementRef::wrap).filter(|v| v.value().name() == "video" && (src.is_none() || v.value().attr("src") == src)).filter_map(|v| {
            let r = Ramp::read(v.value().attr("speed")?).ok()?;
            let heard = v.value().attr("volume").and_then(|v| v.parse::<f64>().ok()).is_some_and(|v| v > 0.0);
            (r.changes() || heard && !r.even()).then_some((v, r))
        }).collect();
        let own = all.iter().find(|(v, _)| (time(*v, "start") - start).abs() < 1e-3 && (time(*v, "skip") - skip).abs() < 1e-3);
        if let (None, Some((v, _)), Some(_)) = (own, all.first(), src) {
            let same = ["start", "skip"].iter().filter_map(|k| v.value().attr(k).map(|x| format!("{k}=\"{x}\""))).collect::<Vec<_>>().join(" ");
            let text = format!("{place}: the speed of {} changes, but these words do not follow it, because start and skip are not the same. Write on <captions>: {}", bare(*v), if same.is_empty() { "no start and no skip".into() } else { same });
            self.problems.push(Problem { error: false, code: "caption-speed", text, place: place.to_string(), time: Some((self.scene.0, self.scene.0 + self.scene.1)) });
        }
        own.map(|(_, r)| r.clone())
    }

    fn captions(&mut self, e: ElementRef, place: &str) -> Option<String> {
        let look = e.value().attr("look").unwrap_or("box");
        if !["box", "plain", "karaoke", "word"].contains(&look) {
            self.fail("captions", place, format!("look=\"{look}\" is not a caption style. Use box, plain, karaoke or word"));
            return None;
        }
        let start = attr_seconds(e, "start").ok().flatten().unwrap_or(0.0);
        let when = |l: &mut Self, n: &str, d: f64| match e.value().attr(n) {
            None => d,
            Some(v) => style::timed(v).or_else(|| sound::find(&l.said, v)).unwrap_or_else(|| {
                l.fail("timing", place, format!("{n}=\"{v}\" is not a time like {n}=\"2.4s\", and the voice in this scene never says it"));
                d
            }),
        };
        let (born, gone) = (when(self, "at", 0.0), when(self, "until", self.scene.1).min(self.scene.1));
        let skip = attr_seconds(e, "skip").ok().flatten().unwrap_or(0.0);
        let cut = e.value().attr("src").filter(|_| e.value().attr("words").is_none() && skip == 0.0).and_then(|s| self.trims.iter().find(|x| x.src == s)).map(|x| Speech { words: x.plan.words.iter().map(|w| (w.0.clone(), w.1 + x.start - start, w.2 + x.start - start)).collect(), ..Speech::default() });
        let cut_words = cut.is_some();
        let told = match (e.value().attr("words"), e.value().attr("src")) {
            _ if cut.is_some() => cut.map(Ok),
            (Some(w), _) => Some(sound::words(self.dir, w)),
            (_, Some(s)) if self.unheard(s, &self.dir.join(".postyframes")) => return None,
            (_, Some(s)) => Some(sound::heard(self.dir, &self.dir.join(".postyframes"), s)),
            _ => None,
        };
        let words: Vec<(String, f64, f64)> = match told {
            Some(Ok(s)) => {
                let pace = if cut_words { None } else { self.pace(e, place, start, skip) };
                let kept = s.words.into_iter().filter(|w| w.1 >= skip);
                match pace {
                    Some(r) => kept.filter_map(|w| {
                        let from = r.when(w.1 - skip)?;
                        Some((w.0, from + start, r.when(w.2 - skip).unwrap_or(from + 0.5) + start))
                    }).collect(),
                    None => kept.map(|w| (w.0, w.1 - skip + start, w.2 - skip + start)).collect(),
                }
            }
            Some(Err(m)) => {
                self.fail("captions", place, m);
                return None;
            }
            None => self.said.clone(),
        };
        if born > 0.05 && skip > 0.0 && e.value().attr("start").is_none() && e.value().attr("src").or(e.value().attr("words")).is_some() {
            let text = format!("{place} appear at {born:.2} s, but their words already run from the start of the scene: the first word shown is said {:.2} s into the recording, not {skip:.2} s. To begin at {skip:.2} s add start=\"{}s\". If it is meant, start=\"0s\" says so", skip + born, (born * 100.0).round() / 100.0);
            self.problems.push(Problem { error: false, code: "late-start", text, place: place.to_string(), time: Some((self.scene.0 + born, self.scene.0 + born)) });
        }
        let pairs: Vec<(String, String)> = e.value().attr("fix").unwrap_or("").split('|').filter_map(|p| p.split_once(':')).map(|(a, b)| (a.trim().into(), b.trim().into())).collect();
        let words: Vec<_> = crate::lang::parted(sound::corrected(words, &pairs)).into_iter().filter(|w| w.1 < gone && w.2 > born).collect();
        if words.is_empty() && self.problems.iter().any(|p| p.error && p.code == "cut") {
            return None;
        }
        if words.is_empty() {
            if self.problems.iter().any(|p| p.error && p.code == "voice") {
                return None;
            }
            self.fail("captions", place, "there are no words to show. Put a <voice> in this scene, or use <captions src=\"clip.mp4\"/> or <captions words=\"me.json\"/>");
            return None;
        }
        for w in &words {
            let (a, b) = (w.1 + self.scene.0, w.2 + self.scene.0);
            if !self.captioned.iter().any(|x| x.1 < (b - 0.02).max(a + 0.001) && x.2 > a + 0.02) {
                self.captioned.push((w.0.clone(), a, b));
            }
        }
        let most = match (look, self.w > self.h) {
            ("word", _) => 1,
            (_, true) => 42,
            _ => 24,
        };
        let room = |w: &str| w.chars().map(crate::lang::wide).sum::<usize>() + usize::from(!w.chars().any(crate::lang::close_script));
        let mut groups: Vec<Vec<(String, f64, f64)>> = vec![];
        for w in words {
            let fresh = groups.last().is_none_or(|g: &Vec<(String, f64, f64)>| {
                let long: usize = g.iter().map(|x| room(&x.0)).sum::<usize>() + room(&w.0);
                long > most || g.last().is_some_and(|x| crate::lang::stops(&x.0) && (long > most / 2 || !x.0.ends_with([',', '，', '、'])) || w.1 - x.2 > 0.6)
            });
            if fresh { groups.push(vec![w]) } else if let Some(g) = groups.last_mut() { g.push(w) }
        }
        let wide = |g: &[(String, f64, f64)]| g.iter().map(|x| room(&x.0)).sum::<usize>();
        for i in 1..groups.len() {
            let near = groups[i - 1].last().is_some_and(|x| !crate::lang::stops(&x.0) && groups[i][0].1 - x.2 <= 0.6);
            while near && most > 1 && groups[i - 1].len() > 1 {
                let size = groups[i - 1].last().map_or(0, |x| room(&x.0));
                if wide(&groups[i]) + size > wide(&groups[i - 1]) - size {
                    break;
                }
                if let Some(w) = groups[i - 1].pop() {
                    groups[i].insert(0, w);
                }
            }
        }
        let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let style = e.value().attr("style").map_or(String::new(), |s| format!(" style=\"{}\"", s.replace('"', "&quot;")));
        let mut out = match crate::zones::talk(self.w, self.h, &self.posts) {
            Some(r) => format!("<div class=\"pf-caps pf-tall\"{}>", format!(" style=\"--free-left: {:.1}px; --free-right: {:.1}px; --free-bottom: {:.1}px; {}\"", r.x0, self.w - r.x1, self.h - r.y1, e.value().attr("style").unwrap_or("").replace('"', "&quot;"))),
            None => format!("<div class=\"pf-caps\"{style}>"),
        };
        for (i, g) in groups.iter().enumerate() {
            let from = g[0].1.max(born);
            let last = g[g.len() - 1].2;
            let until = groups.get(i + 1).map_or((last + 0.5).min(gone), |n| if n[0].1 - last < 0.6 { n[0].1 } else { last + 0.4 });
            let until = until.min(gone);
            out += &format!("<div class=\"pf-cap pf-{look}\" style=\"animation: pf-in 0.001s {from:.3}s both, pf-out 0.001s {until:.3}s forwards\"><p>");
            for w in g {
                let t = safe(&w.0);
                let gap = if w.0.chars().any(crate::lang::close_script) { "" } else { " " };
                out += &match look {
                    "word" => format!("<span style=\"animation: pop 0.16s {:.3}s both\">{t}</span>{gap}", w.1.max(0.0)),
                    "karaoke" => format!("<span style=\"animation: pf-say 0.08s {:.3}s forwards\">{t}</span>{gap}", w.1.max(0.0)),
                    _ => format!("<span style=\"animation: pf-say 0.06s {:.3}s forwards, pf-hush 0.1s {:.3}s forwards\">{t}</span>{gap}", w.1.max(0.0), w.2.max(w.1 + 0.08)),
                };
            }
            out += "</p></div>";
        }
        Some(out + "</div>")
    }

    fn loose(&mut self, words: &str, up: &Style, me: usize, key: &str, quiet: bool) -> Option<taffy::NodeId> {
        let style = up.child();
        let text = match style.case {
            1 => words.to_uppercase(),
            2 => words.to_lowercase(),
            3 => {
                let mut out = String::with_capacity(words.len());
                for ch in words.chars() {
                    if capitalize_next(&out) {
                        out.extend(ch.to_uppercase());
                    } else {
                        out.push(ch);
                    }
                }
                out
            }
            _ => words.to_string(),
        };
        let mut parents = self.nodes[me].parents.clone();
        parents.push(me);
        let kid = self.nodes.len();
        let label = format!("{} \"{}\"", crate::tree::bare(&self.nodes[me].label), short(&text));
        self.nodes.push(Node { key: format!("{key} > text[{kid}]"), label, style: style.clone(), moves: vec![], rect: Rect::ZERO, kids: vec![], parents, kind: Kind::Box, quiet, face: false, head: false, join: None, depth: None, shutter: None, flight: None, dom: None, track: None, hand: vec![], since: 0.0, acts: None, page: 0, board: false, called: false });
        self.texts.insert(kid, Draft { runs: vec![(0..text.len(), 0, 0)], text, spans: vec![Span { style, moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 });
        let leaf = self.tree.new_leaf_with_context(base_layout(), kid).ok()?;
        self.ids.push(leaf);
        self.nodes[me].kids.push(kid);
        Some(leaf)
    }

    fn dress(&mut self, i: usize, t: f64, s: Style) {
        let beat = 1.0 / self.fps as f64;
        let n = &mut self.nodes[i];
        let first = n.style.clone();
        let k = n.acts.get_or_insert_with(|| Box::new(Acts { from: f64::NEG_INFINITY, to: f64::INFINITY, beat, ..Default::default() }));
        if k.looks.is_empty() {
            k.looks.push((f64::NEG_INFINITY, first));
        }
        k.looks.push((t, s));
    }

    #[allow(clippy::too_many_arguments)]
    fn wear(&mut self, e: ElementRef, i: usize, j: usize, t: f64, s: Style, l: taffy::Style, flex: bool, label: &str) {
        let own = if flex { s.child() } else { s.clone() };
        let d = self.draft(e, &own, vec![], label, 0.0);
        self.wrapped.iter_mut().filter(|w| w.3 == usize::MAX).for_each(|w| w.3 = j);
        if i != j {
            self.dress(j, t, own.clone());
        }
        self.dress(i, t, s);
        self.changes.push((t, i, Change::Lay(l)));
        self.changes.push((t, j, Change::Words(d, own)));
    }

    fn add(&mut self, e: ElementRef, parent: &Style, up: Option<usize>, key: String) -> Option<usize> {
        let tag = e.value().name();
        let label = self.apart.get(&e.id()).filter(|_| !self.strange).cloned().unwrap_or_else(|| bare(e));
        if tag == "moves" {
            return None;
        }
        if tag == "captions" {
            let made = self.captions(e, &label)?;
            let dom = Html::parse_fragment(&made);
            let top = dom.root_element().descendants().filter_map(ElementRef::wrap).find(|x| x.value().name() == "div")?;
            let before = std::mem::replace(&mut self.strange, true);
            let made = self.add(top, parent, up, key);
            self.strange = before;
            return made;
        }
        if tag == "ol" && !self.ghost {
            let line = self.ol_line();
            let missing = e.child_elements().filter(|c| c.value().name() == "li").any(|li| !li.text().collect::<String>().trim_start().starts_with(|c: char| c.is_ascii_digit()));
            if missing {
                let place = line.map_or_else(|| label.clone(), |n| format!("line {n}"));
                let p = Problem { error: false, code: "element", text: "<ol> does not add numbers automatically. Write them in the items, like <li>1. Open the box</li>".into(), place, time: None };
                if !self.problems.iter().any(|q| q.text == p.text && q.place == p.place) {
                    self.problems.push(p);
                }
            }
        }
        if !BLOCK.contains(&tag) && !INLINE.contains(&tag) {
            let why = match tag {
                "script" | "canvas" => "is not supported. Use elements, CSS and @keyframes",
                "caption" => "is not supported. Write the words above the table, as a <p>",
                "col" | "colgroup" => "is not supported. Give a cell of that column a width, like <th style=\"width: 40%\">",
                _ => "is not a known element",
            };
            self.fail("element", &label, format!("<{tag}> {why}"));
            return None;
        }
        let (mut style, mut lay) = self.style(e, parent, &label);
        if style.sits.is_some_and(|v| v != style::Sit::Line) && !matches!(tag, "img" | "svg" | "video" | "lottie" | "world") {
            self.idle(&label, "vertical-align does nothing on a box of its own: it raises words inside a line, like <span style=\"vertical-align: super\">. To centre this beside others write align-items: center on the row around it, or align-self: center here".into());
        }
        if matches!(tag, "button" | "table") {
            self.snug(up, &mut lay);
        }
        let at = self.timing(e, &mut style, &label);
        let gone = self.gone.contains(&e.id()) && !self.strange;
        if lay.display == taffy::Display::None {
            return None;
        }
        let moves = self.moved(&style, &label, tag != "scene");
        style.tints = tints(&moves, self.nodes.len());
        let card = up.is_some_and(|u| self.nodes[u].style.solid);
        if !card && !style.solid && steep(&style, &moves) > 80.0 {
            self.fail("style", &label, "rotateX and rotateY go up to 80deg on a box of its own. For a card that turns over write transform-style: preserve-3d on the card, backface-visibility: hidden on its two faces, and rotateY(180deg) on the back");
        }
        if style.solid {
            let flat = [("overflow: hidden", style.clip), ("filter", style.blur > 0.0 || !style.glow.is_empty()), ("mask-image", !style.mask.is_empty()), ("clip-path", style.cut.is_some()), ("mix-blend-mode", style.blend.is_some()), ("backdrop-filter", style.frost > 0.0)];
            let look = !style.fills.is_empty() || style.border.0 > 0.0 || style.edges.iter().any(|e| e.0 > 0.0) || !style.shadows.is_empty() || !style.wells.is_empty() || style.ring.0 > 0.0;
            if card {
                self.fail("style", &label, "a card with transform-style: preserve-3d can't stand inside another one. For things with real depth use <world>");
            } else if let Some((name, _)) = flat.iter().find(|x| x.1) {
                self.fail("style", &label, format!("{name} makes a card with transform-style: preserve-3d flat, so it can't turn over. Put {name} on the two faces inside it"));
            } else if look {
                self.fail("style", &label, "a card with transform-style: preserve-3d only turns. Put its background, border and shadow on the two faces inside it");
            } else if style.far.is_some() {
                self.fail("style", &label, "perspective belongs on the parent of the card, not on the card that turns");
            }
        }
        if let Some(u) = up && let Ok(parent_lay) = self.tree.style(self.ids[u]) && parent_lay.display == taffy::Display::Grid {
            for p in [&lay.grid_row.start, &lay.grid_row.end, &lay.grid_column.start, &lay.grid_column.end] {
                if let taffy::GridPlacement::NamedLine(name, _) = p {
                    let missing = match &parent_lay.grid_template_areas {
                        None => Some(format!("grid-area: \"{name}\" is not in grid-template-areas (the grid has none)")),
                        Some(areas) if !areas.areas.iter().any(|a| name.strip_prefix(a.name.as_str()).is_some_and(|edge| matches!(edge, "" | "-start" | "-end"))) => Some(format!("grid-area: \"{name}\" is not in grid-template-areas (there are: {})", areas.areas.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "))),
                        _ => None,
                    };
                    if let Some(msg) = missing {
                        self.idle(&label, msg);
                        break;
                    }
                }
            }
        }
        let flex = lay.display != taffy::Display::Block;
        let blocky = |c: ElementRef| self.lifted(c) || BLOCK.contains(&c.value().name()) || c.value().attr("style").is_some_and(|s| s.contains("position") || s.contains("display:"));
        let has_text = e.children().any(|c| c.value().as_text().is_some_and(|t| !t.trim().is_empty()));
        let has_blocks = e.child_elements().any(blocky);
        let is_text = !["img", "svg", "video", "lottie"].contains(&tag) && !has_blocks && (has_text || (!flex && e.child_elements().any(|c| c.value().name() != "br" && !SILENT.contains(&c.value().name()))));
        let flex = flex || table::cell(tag);
        let me = self.nodes.len();
        let mut parents = up.map_or(vec![], |u| self.nodes[u].parents.clone());
        parents.extend(up);
        let mut kind = Kind::Box;
        let moving = tag == "img" && e.value().attr("src").is_some_and(|s| s.to_ascii_lowercase().ends_with(".gif"));
        if tag == "img" && !moving {
            let src = e.value().attr("src").unwrap_or("");
            kind = if src.to_ascii_lowercase().ends_with(".svg") || src.to_ascii_lowercase().ends_with(".svgz") {
                let mut d = self.artwork(src, &label, &style)?;
                d.sort();
                Kind::Drawing(d)
            } else {
                let (p, t) = self.image(src, &label)?;
                Kind::Image(p, t)
            };
        }
        if (tag == "video" || moving) && !self.ghost {
            kind = Kind::Clip(self.clip(e, &label, moving, &style, at)?);
        }
        let ghost = self.ghost.then(|| self.sizes.get(&e.id()).copied()).flatten();
        if let Some(size) = ghost {
            lay.aspect_ratio = lay.aspect_ratio.or(Some(size.0 / size.1));
        }
        if tag == "world" && ghost.is_none() {
            kind = Kind::Clip(self.world(e, &label, &style)?);
        }
        if tag == "lottie" && !self.ghost {
            let src = e.value().attr("src").unwrap_or("");
            let file = fetch(self.dir, src);
            let mut look = style.clone();
            (look.size, look.nowrap, look.align) = (100.0, true, Align::Start);
            let mut ink = |text: &str, bold: bool, track: f64| {
                (look.weight, look.spacing) = (if bold { 700.0 } else { 400.0 }, track as f32);
                self.line(text, &look)
            };
            let made = file.and_then(|f| crate::lottie::open(f, &mut ink).map_err(|m| format!("\"{src}\" can't be used: {m}")));
            let speed = e.value().attr("speed").map_or(Some(1.0), |v| v.parse::<f64>().ok()).filter(|v| (0.1..=10.0).contains(v));
            let start = attr_seconds(e, "start").ok().flatten().unwrap_or(0.0) + at;
            match (made, speed) {
                (Ok((made, pics)), Some(speed)) => kind = Kind::Lottie(crate::lottie::Lottie { made, pics, speed, start, repeat: e.value().attr("loop").is_some() }),
                (Err(m), _) => {
                    self.fail("lottie", &label, m);
                    return None;
                }
                _ => {
                    self.fail("lottie", &label, "speed must be a number from 0.1 to 10");
                    return None;
                }
            }
        }
        if e.value().attr("data-missing").is_some() {
            let name = e.value().attr("name").unwrap_or("");
            let near = crate::icons::search(name, 6);
            let help = if near.is_empty() { "Search with: postyframes icons <word>".to_string() } else { format!("Close ones: {}", near.join(", ")) };
            self.fail("icon", &label, format!("there is no icon called \"{name}\". {help}"));
        }
        if tag == "svg" {
            let mut d = self.drawing(e, &style, &label);
            d.sort();
            kind = Kind::Drawing(d);
        }
        let natural = match &kind {
            Kind::Image(p, _) => Some((p.width() as f32, p.height() as f32)),
            Kind::Clip(c) => Some((c.size.0 as f32, c.size.1 as f32)),
            Kind::Drawing(d) => Some((d.view.width() as f32, d.view.height() as f32)),
            Kind::Lottie(l) => Some((l.made.width as f32, l.made.height as f32)),
            _ => None,
        };
        if let Some((w, h)) = natural.filter(|_| lay.aspect_ratio.is_none()) {
            lay.aspect_ratio = Some(w / h);
        }
        if let (Some(n), false) = (natural, self.ghost) {
            self.sizes.insert(e.id(), n);
        }
        if style.still || lay.position == taffy::Position::Static {
            let i = &lay.inset;
            if let Some((side, _)) = [("top", i.top), ("left", i.left), ("bottom", i.bottom), ("right", i.right)].into_iter().find(|s| !s.1.is_auto()).filter(|_| !self.strange) {
                self.idle(&label, format!("{side} does nothing without a position. Write position: absolute to place it in the frame, or position: relative to move it from where it stands"));
            }
            lay.inset = base_layout().inset;
        }
        if tag == "scene" {
            let fill = base_layout();
            lay.position = taffy::Position::Absolute;
            lay.inset = taffy::Rect { left: taffy::prelude::zero(), right: taffy::prelude::zero(), top: taffy::prelude::zero(), bottom: taffy::prelude::zero() };
            (lay.size, lay.min_size, lay.max_size, lay.margin) = (fill.size, fill.min_size, fill.max_size, fill.margin);
        }
        let face = match e.value().attr("over") {
            None => false,
            Some("face") => true,
            Some(v) => {
                self.fail("attribute", &label, format!("over=\"{v}\": only over=\"face\" is known. It says that this may cover a face in a clip or photo"));
                false
            }
        };
        let quiet = e.value().attr("decorative").is_some() || up.is_some_and(|u| self.nodes[u].quiet);
        let depth = match e.value().attr("depth").map(str::parse::<f64>) {
            None => (label == ".pf-caps").then_some(0.0),
            Some(Ok(d)) if (0.0..=3.0).contains(&d) => Some(d),
            Some(_) => {
                self.fail("attribute", &label, "depth must be a number from 0 to 3. 0 stays fixed on the screen, 1 moves with the camera, less is far away, more is near");
                None
            }
        };
        let shutter = open(e).unwrap_or_else(|m| {
            self.fail("attribute", &label, m);
            None
        });
        let mine = life(e);
        let mut looks = self.looks(e, parent, &label);
        if matches!(tag, "button" | "table") {
            looks.iter_mut().for_each(|l| self.snug(up, &mut l.2));
        }
        let split = e.value().attr("split").is_some();
        let soft = is_text && !split && e.value().attr("count-from").is_none();
        if let Some(l) = mine.as_ref().filter(|_| soft && up.is_some()) {
            let old = l.was.as_ref().and_then(|w| self.past.get(w)).filter(|p| p.0 != usize::MAX).map(|p| (p.0, p.2.clone()));
            let own = self.past.get(&l.id).map(|p| p.2.clone());
            let fits = |s: &Self, i: usize| s.nodes[i].parents.last() == up.as_ref() && s.nodes[i].acts.as_ref().is_some_and(|k| Some(k.to) == l.born);
            if let Some((i, _)) = old.filter(|o| Some(&o.1) == own.as_ref() && fits(self, o.0)) {
                let holds = if flex { self.nodes[i].kids.first().copied() } else { Some(i) };
                if let Some(j) = holds.filter(|j| self.texts.contains_key(j)) {
                    let t = l.born.unwrap_or(0.0);
                    if let Some(k) = &mut self.nodes[i].acts {
                        k.to = l.gone.unwrap_or(f64::INFINITY);
                    }
                    let steps = if looks.is_empty() { vec![(t, style.clone(), lay.clone())] } else { looks };
                    let flows = lay.position != taffy::Position::Absolute;
                    for (t, s, l) in steps {
                        self.wear(e, i, j, t, s, l, flex, &label);
                    }
                    if let (Some(g), true) = (l.gone, flows) {
                        self.changes.push((g, i, Change::Lay(taffy::Style { display: taffy::Display::None, ..lay.clone() })));
                    }
                    self.past.insert(l.id.clone(), (i, 0.0, own.unwrap_or_default()));
                    return None;
                }
            }
        }
        let full = lay.clone();
        let acts = mine.as_ref().map(|l| Box::new(Acts { from: l.born.unwrap_or(f64::NEG_INFINITY), to: l.gone.unwrap_or(f64::INFINITY), beat: 1.0 / self.fps as f64, looks: looks.first().map(|_| (f64::NEG_INFINITY, style.clone())).into_iter().collect(), ..Default::default() }));
        if let Some(l) = &mine {
            if let Some(p) = self.past.get_mut(&l.id) {
                p.0 = me;
            }
            if lay.position != taffy::Position::Absolute {
                let off = taffy::Style { display: taffy::Display::None, ..lay.clone() };
                if let Some(t) = l.born.filter(|t| *t > 1e-6) {
                    self.changes.push((t, me, Change::Lay(lay.clone())));
                    lay = off.clone();
                }
                if let Some(t) = l.gone {
                    self.changes.push((t, me, Change::Lay(off)));
                }
            }
        }
        if moves.iter().any(|m| m.frames.0.iter().any(|f| f.size != [None; 2])) {
            let life = mine.as_ref().map_or((f64::NEG_INFINITY, f64::INFINITY), |l| (l.born.unwrap_or(f64::NEG_INFINITY), l.gone.unwrap_or(f64::INFINITY)));
            if looks.len() > 1 {
                self.fail("animation", &label, "a script changes the style of this element and its @keyframes change its size: let one of them do both");
            } else if let Some(first) = self.sizes_over(me, &moves, &full, life, &label) {
                lay.size = first;
            }
        }
        self.nodes.push(Node { key: key.clone(), label: label.clone(), style: style.clone(), moves: vec![], rect: Rect::ZERO, kids: vec![], parents, kind, quiet, face, head: matches!(tag, "h1" | "h2"), join: e.value().attr("join").map(str::to_string), depth, shutter, flight: None, dom: (!self.strange).then_some((e.id(), 0)), track: None, hand: vec![], since: 0.0, acts, page: e.value().attr("data-pf-id").and_then(|v| v.parse().ok()).unwrap_or(0), board: e.value().attr("data-board").is_some(), called: e.value().attr("data-called").is_some() });
        if tag != "scene" {
            self.wish(e, me, None, &label);
        }
        if let Some(p) = e.value().attr("path") {
            let own = |k: &str| e.value().attr(k).map(str::to_string);
            self.flights.push((me, p.to_string(), at, [own("time"), own("ease"), own("arc"), own("tip").or(self.points(e))], e.value().attr("turn").is_some(), e.value().attr("loop").is_some()));
        }
        origin(e, me, usize::MAX - 1..usize::MAX);
        if let Some(id) = e.value().id() {
            self.named.push((format!("#{id}"), me));
        }
        e.value().classes().for_each(|c| self.named.push((format!(".{c}"), me)));
        if gone {
            lay.display = taffy::Display::None;
        }
        let id = self.tree.new_leaf_with_context(lay, me).ok()?;
        self.ids.push(id);
        if let Some(seat) = self.seats.get(&e.id()).copied().filter(|_| table::part(tag) || table::cell(tag)) {
            self.seated.push((me, seat));
        }
        if is_text && flex {
            let inner = style.child();
            let mut parents = self.nodes[me].parents.clone();
            parents.push(me);
            let kid = self.nodes.len();
            let d = self.draft(e, &inner, moves.clone(), &label, at);
            self.wrapped.iter_mut().filter(|w| w.3 == usize::MAX).for_each(|w| w.3 = kid);
            let label = format!("{label} \"{}\"", short(&d.text));
            self.nodes.push(Node { key: format!("{key} > text"), label, style: inner, moves: vec![], rect: Rect::ZERO, kids: vec![], parents, kind: Kind::Box, quiet, face: false, head: false, join: None, depth: None, shutter: None, flight: None, dom: None, track: None, hand: vec![], since: 0.0, acts: None, page: 0, board: false, called: false });
            self.nodes[kid].dom = (!self.strange).then_some((e.id(), 1));
            self.texts.insert(kid, d);
            let leaf = self.tree.new_leaf_with_context(base_layout(), kid).ok()?;
            self.ids.push(leaf);
            self.nodes[me].kids.push(kid);
            let _ = self.tree.set_children(id, &[leaf]);
        } else if matches!(tag, "svg" | "video" | "lottie" | "world") {
        } else if is_text {
            let d = self.draft(e, &style, moves.clone(), &label, at);
            self.wrapped.iter_mut().filter(|w| w.3 == usize::MAX).for_each(|w| w.3 = me);
            self.nodes[me].label = format!("{} \"{}\"", crate::tree::bare(&label), short(&d.text));
            self.texts.insert(me, d);
        } else {
            let mut seen: HashMap<String, usize> = HashMap::new();
            let mut ids = vec![];
            let around = (tag == "table").then(|| std::mem::take(&mut self.seated));
            for c in e.children() {
                if let Dom::Text(t) = c.value() {
                    let words = t.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !words.is_empty() {
                        ids.push(self.loose(&words, &style, me, &key, quiet)?);
                        if let Some(n) = self.nodes.last_mut().filter(|_| !self.strange) {
                            n.dom = Some((c.id(), 2));
                        }
                    }
                    continue;
                }
                let Some(c) = ElementRef::wrap(c).filter(|c| !SILENT.contains(&c.value().name())) else { continue };
                let n = bare(c);
                let i = seen.entry(n.clone()).and_modify(|x| *x += 1).or_insert(0);
                let k = format!("{key} > {n}{}", if *i > 0 { format!("[{i}]") } else { String::new() });
                if let Some(kid) = self.add(c, &style, Some(me), k) {
                    ids.push(self.ids[kid]);
                    self.nodes[me].kids.push(kid);
                }
            }
            let mut kids = std::mem::take(&mut self.nodes[me].kids);
            if flex && kids.iter().any(|k| self.nodes[*k].style.order != 0) {
                kids.sort_by_key(|k| self.nodes[*k].style.order);
                ids = kids.iter().map(|k| self.ids[*k]).collect();
            }
            if let Some(around) = around {
                let all = std::mem::replace(&mut self.seated, around);
                let _ = self.tree.set_children(id, &all.iter().map(|c| self.ids[c.0]).collect::<Vec<_>>());
                self.ruled(me, &all).ok()?;
            } else if !table::part(tag) {
                let _ = self.tree.set_children(id, &ids);
            }
            kids.sort_by_key(|k| self.nodes[*k].style.z);
            self.nodes[me].kids = kids;
        }
        let mut before = (style.clone(), full);
        for (t, s, l) in looks.into_iter().skip(1) {
            let kid = if is_text && flex { self.nodes[me].kids.first().copied().unwrap_or(me) } else { me };
            if is_text && (soft || !flex) && kin(&before.0) != kin(&s) || l != before.1 {
                let (s, l) = (s.clone(), l.clone());
                if is_text && soft {
                    self.wear(e, me, kid, t, s, l, flex, &label);
                } else {
                    self.changes.push((t, me, Change::Lay(l)));
                    self.dress(me, t, s);
                }
            } else {
                self.dress(me, t, s.clone());
                if kid != me {
                    self.dress(kid, t, s.child());
                }
            }
            before = (s, l);
        }
        self.nodes[me].moves = if is_text && split { moves.into_iter().filter(|m| m.anim.name == "leave").collect() } else { moves };
        Some(me)
    }
}

fn letters<B: parley::Brush>(run: &parley::Run<B>) -> Vec<(u32, u32)> {
    let mut all: Vec<((u32, u32), usize)> = vec![];
    for c in run.clusters() {
        let (r, n) = (c.text_range(), c.glyphs().count());
        match all.last_mut() {
            Some(last) if n == 0 || c.is_ligature_continuation() => {
                last.0.1 = last.0.1.max(r.end as u32);
                last.1 += n;
            }
            _ => all.push(((r.start as u32, r.end as u32), n)),
        }
    }
    if run.is_rtl() {
        all.reverse();
    }
    all.into_iter().flat_map(|(r, n)| std::iter::repeat_n(r, n)).collect()
}

impl Loader<'_> {
    fn settle(&mut self, top: usize) -> Result<(), String> {
        let l = self;
        let (w, h) = (l.w, l.h);
        let root_style = taffy::Style { size: taffy::Size { width: taffy::prelude::length(w as f32), height: taffy::prelude::length(h as f32) }, ..Default::default() };
        let holder = l.tree.new_with_children(root_style, &[l.ids[top]]).map_err(|e| e.to_string())?;
        let mut less = 1.0f32;
        let held: HashMap<usize, bool> = l.texts.keys().filter_map(|i| {
            let s = l.tree.style(l.ids[*i]).ok()?;
            (!s.size.height.is_auto() || !s.max_size.height.is_auto()).then(|| (*i, !s.size.height.is_auto()))
        }).collect();
        loop {
            l.arrange(holder, &held, less)?;
            let fits: Vec<usize> = l.texts.iter().filter(|x| x.1.fit > 0).map(|x| *x.0).collect();
            let lay = *l.tree.layout(l.ids[top]).map_err(|e| e.to_string())?;
            let room = lay.size.height - lay.padding.top - lay.padding.bottom;
            let (a, b) = l.nodes[top].kids.iter().filter(|k| l.tree.style(l.ids[**k]).is_ok_and(|s| s.position != taffy::Position::Absolute)).filter_map(|k| l.tree.layout(l.ids[*k]).ok()).fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x.location.y), a.1.max(x.location.y + x.size.height)));
            if fits.is_empty() || b - a <= room + 1.0 || less < 0.35 {
                break;
            }
            less *= 0.92;
            fits.iter().for_each(|i| {
                let _ = l.tree.mark_dirty(l.ids[*i]);
            });
        }
        for i in 0..l.nodes.len() {
            let up = l.frame(i).map_or((0.0, 0.0), |p| (l.nodes[p].rect.x0, l.nodes[p].rect.y0));
            let (all, inner) = l.spot(i, up)?;
            l.nodes[i].rect = all;
            let Some(d) = (if l.changes.is_empty() { l.texts.remove(&i) } else { l.texts.get(&i).map(Draft::copy) }) else { continue };
            l.nodes[i].kind = Kind::Text(l.set(i, d, inner, held.get(&i), less));
        }
        if !l.changes.is_empty() {
            l.relive(holder, &held, less)?;
            l.texts.clear();
        }
        Ok(())
    }
}

struct Trace(vello_cpu::kurbo::BezPath, f64, f64, f64);

impl skrifa::outline::OutlinePen for Trace {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(self.at(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(self.at(x, y));
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(self.at(a, b), self.at(x, y));
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.curve_to(self.at(a, b), self.at(c, d), self.at(x, y));
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

impl Trace {
    fn at(&self, x: f32, y: f32) -> (f64, f64) {
        (self.1 + x as f64 + y as f64 * self.3, self.2 - y as f64)
    }
}

fn blank(g: &Glyphs) -> bool {
    use skrifa::MetadataProvider;
    let space = skrifa::FontRef::from_index(g.font.data.data(), g.font.index).ok().and_then(|f| f.charmap().map(' '));
    space.is_some_and(|s| g.glyphs.iter().all(|x| x.id == s.to_u32()))
}

pub fn outlines(g: &Glyphs) -> vello_cpu::kurbo::BezPath {
    use skrifa::MetadataProvider;
    let mut pen = Trace(Default::default(), 0.0, 0.0, if g.skew { 0.25 } else { 0.0 });
    let Ok(font) = skrifa::FontRef::from_index(g.font.data.data(), g.font.index) else { return pen.0 };
    let coords: Vec<_> = g.coords.iter().map(|c| skrifa::instance::NormalizedCoord::from_bits(*c)).collect();
    let all = font.outline_glyphs();
    for x in &g.glyphs {
        (pen.1, pen.2) = (x.x as f64, x.y as f64);
        if let Some(o) = all.get(skrifa::GlyphId::new(x.id)) {
            let _ = o.draw(skrifa::outline::DrawSettings::unhinted(skrifa::instance::Size::new(g.size), skrifa::instance::LocationRef::new(&coords)), &mut pen);
        }
    }
    pen.0
}

impl Fonts {
    fn fit(&mut self, d: &Draft, base: &Style, (width, tall): (f64, Option<f64>), film: (f64, f64)) -> f32 {
        if d.fit == 0 || width < 8.0 {
            return 1.0;
        }
        let cap = (film.0.max(film.1) * 0.16).max(film.1 * 0.2) / base.size;
        let (mut lo, mut hi) = (0.0, cap);
        for _ in 0..11 {
            let m = (lo + hi) / 2.0;
            let mut l = self.shape(&d.text, d, base, m as f32);
            l.break_all_lines(Some(width as f32));
            if l.len() <= d.fit && l.width() as f64 <= width && tall.is_none_or(|t| l.height() as f64 <= t + 0.5) { lo = m } else { hi = m }
        }
        lo as f32
    }

    fn shape(&mut self, text: &str, d: &Draft, base: &Style, k: f32) -> parley::Layout<[u32; 2]> {
        let family = |i: usize| &d.runs.iter().rev().find(|r| r.0.contains(&i) && r.1 > 0).map_or(base, |r| &d.spans[r.1].style).family;
        let more = if self.needs.is_empty() || text.is_ascii() { vec![] } else { self.other(text, &family) };
        let mut l = self.build(text, d, base, k, &more);
        if text.is_ascii() {
            return l;
        }
        l.break_all_lines(None);
        let mut fresh = false;
        for c in l.lines().flat_map(|x| x.runs().flat_map(|r| { let last = crate::lang::last(r.font()); r.clusters().filter(move |c| last || c.glyphs().any(|g| g.id == 0)).map(|c| c.text_range()).collect::<Vec<_>>() }).collect::<Vec<_>>()).collect::<Vec<_>>() {
            let from = c.start;
            for sign in text.get(c).unwrap_or("").chars().filter(|c| !crate::lang::unseen(*c)) {
                if self.needs.insert((hash(family(from).as_bytes()), sign)) {
                    fresh |= self.holder(sign).is_some();
                }
            }
        }
        if !fresh {
            return l;
        }
        let more = self.other(text, &family);
        self.build(text, d, base, k, &more)
    }

    fn other<'s>(&self, text: &str, family: &dyn Fn(usize) -> &'s String) -> Vec<(std::ops::Range<usize>, String)> {
        let mut out: Vec<(std::ops::Range<usize>, String)> = vec![];
        for (i, c) in text.char_indices().filter(|x| !x.1.is_ascii()) {
            let end = i + c.len_utf8();
            if let Some(l) = out.last_mut().filter(|l| l.0.end == i && crate::lang::unseen(c)) {
                l.0.end = end;
                continue;
            }
            if text[end..].starts_with(['\u{fe0f}', '\u{200d}', '\u{20e3}']) || text[..i].ends_with('\u{200d}') {
                continue;
            }
            let own = family(i);
            let Some(Some(name)) = self.needs.contains(&(hash(own.as_bytes()), c)).then(|| self.signs.get(&c).cloned().flatten()) else { continue };
            let all = format!("{own}, \"{name}\"");
            match out.last_mut() {
                Some(l) if l.0.end == i && l.1 == all => l.0.end = end,
                _ => out.push((i..end, all)),
            }
        }
        out
    }

    fn holder(&mut self, sign: char) -> Option<String> {
        if let Some(known) = self.signs.get(&sign) {
            return known.clone();
        }
        let first = ["Inter", "Helvetica Neue", "Arial", "Segoe UI", "Noto Sans", "DejaVu Sans", "Zapf Dingbats", "Segoe UI Symbol", "Noto Sans Symbols", "Noto Sans Symbols 2", "Noto Sans Symbols2", "Apple Symbols", "Menlo", "Arial Unicode MS"];
        let mut rest: Vec<String> = self.cx.collection.family_names().filter(|n| !first.contains(n)).map(str::to_string).collect();
        rest.sort_by(|a, b| (a.starts_with('.'), a).cmp(&(b.starts_with('.'), b)));
        let found = first.iter().map(|n| n.to_string()).chain(rest).find(|n| {
            let low = n.to_lowercase().replace(' ', "");
            !["lastresort", "blank", "notdef", "emoji"].iter().any(|k| low.contains(k)) && !n.contains('"') && self.draws(n, sign)
        });
        self.signs.insert(sign, found.clone());
        found
    }

    fn draws(&mut self, name: &str, sign: char) -> bool {
        use skrifa::MetadataProvider;
        let Some(info) = self.cx.collection.family_by_name(name) else { return false };
        info.default_font().is_some_and(|f| {
            f.load(Some(&mut self.cx.source_cache)).is_some_and(|data| {
                skrifa::FontRef::from_index(data.data(), f.index()).is_ok_and(|r| r.charmap().map(sign).is_some_and(|g| g.to_u32() != 0 && r.outline_glyphs().get(g).is_some())) && ONLY.with_borrow(|o| o.as_ref().is_none_or(|(names, sum, _)| names.contains(&sum(data.data()))))
            })
        })
    }

    fn build(&mut self, text: &str, d: &Draft, base: &Style, k: f32, more: &[(std::ops::Range<usize>, String)]) -> parley::Layout<[u32; 2]> {
        let put = |s: &Style| {
            vec![
                StyleProperty::FontFamily(FontFamily::Source(s.family.clone().into())),
                StyleProperty::FontSize(s.size as f32 * k),
                StyleProperty::FontWeight(FontWeight::new(s.weight)),
                StyleProperty::FontStyle(if s.italic { FontStyle::Italic } else { FontStyle::Normal }),
                StyleProperty::LineHeight(LineHeight::FontSizeRelative(s.line)),
                StyleProperty::LetterSpacing(s.spacing * s.size as f32 * k),
                StyleProperty::Underline(s.underline),
                StyleProperty::FontFeatures(FontFeatures::Source(if s.tabular { "\"tnum\" 1" } else { "" }.into())),
            ]
        };
        let way = match base.rtl {
            Some(false) => BaseDirection::Ltr,
            None if !self.rtl => BaseDirection::Auto,
            _ => BaseDirection::Rtl,
        };
        let whole = base.breaks.is_none() && base.balance && crate::lang::korean(text);
        let breaks = if whole { WordBreak::KeepAll } else { base.breaks.unwrap_or_default() };
        let burst = if whole { OverflowWrap::BreakWord } else { OverflowWrap::Normal };
        let mut wider = vec![];
        for (i, x) in d.spans.iter().enumerate().filter(|x| x.1.style.room != (0.0, 0.0)) {
            let mine = || d.runs.iter().filter(|r| r.1 == i).map(|r| r.0.clone());
            let (Some(from), Some(to)) = (mine().map(|r| r.start).min(), mine().map(|r| r.end.min(text.len())).max()) else { continue };
            for (end, more) in [(from, x.style.room.0), (to, x.style.room.1)] {
                let Some(c) = text[..end].chars().next_back().filter(|_| more != 0.0) else { continue };
                let at = end - c.len_utf8();
                let own = d.runs.iter().find(|r| r.0.contains(&at)).map_or(base, |r| &d.spans[r.1].style);
                wider.push((at..end, (own.spacing * own.size as f32 + more) * k));
            }
        }
        if !text.is_empty() && d.spans.iter().skip(1).any(|s| s.style.sits.is_some()) {
            let mut b = self.lx.style_run_builder(&mut self.cx, 1.0, false);
            b.set_base_direction(way);
            b.push_style(
                parley::TextStyle {
                    font_family: FontFamily::Source(base.family.clone().into()),
                    font_size: base.size as f32 * k,
                    font_weight: FontWeight::new(base.weight),
                    font_style: if base.italic { FontStyle::Italic } else { FontStyle::Normal },
                    line_height: LineHeight::FontSizeRelative(base.line),
                    letter_spacing: base.spacing * base.size as f32 * k,
                    has_underline: base.underline,
                    font_features: FontFeatures::Source(if base.tabular { "\"tnum\" 1" } else { "" }.into()),
                    text_wrap_mode: if base.nowrap { TextWrapMode::NoWrap } else { TextWrapMode::Wrap },
                    locale: self.lang,
                    word_break: breaks,
                    overflow_wrap: burst,
                    ..Default::default()
                },
                None,
            );
            let mut made = vec![0u16];
            for (i, x) in d.spans.iter().enumerate().skip(1) {
                let up = made[x.style.holder.min(i - 1)];
                let sits = StyleProperty::VerticalAlign(x.style.sits.unwrap_or(style::Sit::Line).align(&x.style, k));
                made.push(b.push_modified_style(0, Some(up), put(&x.style).into_iter().chain([sits])));
            }
            let ends = |r: &std::ops::Range<usize>| [r.start.min(text.len()), r.end.min(text.len())];
            let mut cuts: Vec<usize> = d.runs.iter().flat_map(|r| ends(&r.0)).chain(wider.iter().flat_map(|r| ends(&r.0))).chain(more.iter().flat_map(|r| ends(&r.0))).chain([0, text.len()]).collect();
            cuts.sort_unstable();
            cuts.dedup();
            for (from, to) in cuts.iter().copied().zip(cuts.iter().copied().skip(1)) {
                let (span, part) = d.runs.iter().rfind(|r| r.0.contains(&from)).map_or((0, 0), |r| (r.1, r.2));
                let up = if span == 0 { 0 } else { made[d.spans[span].style.holder.min(span - 1)] };
                let mut own = vec![StyleProperty::Brush([span as u32, part as u32])];
                own.extend(wider.iter().rfind(|r| r.0.contains(&from)).map(|r| StyleProperty::LetterSpacing(r.1)));
                own.extend(more.iter().rfind(|r| r.0.contains(&from)).map(|r| StyleProperty::FontFamily(FontFamily::Source(r.1.clone().into()))));
                let look = b.push_modified_style(made[span], Some(up), own);
                b.push_style_run(look, from..to);
            }
            return b.build(text);
        }
        let mut b = self.lx.ranged_builder(&mut self.cx, text, 1.0, false);
        b.set_base_direction(way);
        put(base).into_iter().for_each(|p| b.push_default(p));
        b.push_default(StyleProperty::WordBreak(breaks));
        b.push_default(StyleProperty::OverflowWrap(burst));
        if base.nowrap {
            b.push_default(StyleProperty::TextWrapMode(TextWrapMode::NoWrap));
        }
        if self.lang.is_some() {
            b.push_default(StyleProperty::Locale(self.lang));
        }
        for (r, s, part) in &d.runs {
            let r = r.start.min(text.len())..r.end.min(text.len());
            if r.is_empty() {
                continue;
            }
            if *s > 0 {
                put(&d.spans[*s].style).into_iter().for_each(|p| b.push(p, r.clone()));
            }
            b.push(StyleProperty::Brush([*s as u32, *part as u32]), r);
        }
        for (r, more) in wider {
            b.push(StyleProperty::LetterSpacing(more), r);
        }
        for (r, family) in more {
            b.push(StyleProperty::FontFamily(FontFamily::Source(family.clone().into())), r.clone());
        }
        b.build(text)
    }

    fn wrap(l: &mut parley::Layout<[u32; 2]>, width: Option<f32>, balance: bool) -> f32 {
        l.break_all_lines(width);
        let (n, Some(w)) = (l.len(), width) else { return l.width() };
        if !balance || !(2..=6).contains(&n) {
            return w;
        }
        let (mut lo, mut hi) = (w * 0.4, w);
        for _ in 0..12 {
            let m = (lo + hi) / 2.0;
            l.break_all_lines(Some(m));
            if l.len() > n || l.width() > m + 0.5 { lo = m } else { hi = m }
        }
        l.break_all_lines(Some(hi));
        hi
    }

    fn bake(&mut self, text: &str, d: &Draft, base: &Style, area: Rect, k: f32) -> Vec<Glyphs> {
        let mut l = self.shape(text, d, base, k);
        let full = area.width() as f32 + 0.5;
        let rtl = base.rtl.unwrap_or(self.rtl);
        let turned = rtl && !l.is_rtl();
        let align = match base.align {
            Align::Start if turned => parley::Alignment::End,
            Align::Start => parley::Alignment::Start,
            Align::Center => parley::Alignment::Center,
            Align::End => parley::Alignment::End,
        };
        l.set_alignment(align, AlignmentOptions { align_when_overflowing: true, ..Default::default() });
        let used = Self::wrap(&mut l, Some(full), base.balance);
        let shift = match base.align {
            Align::Start if !l.is_rtl() && !rtl => 0.0,
            Align::Center => (full - used) / 2.0,
            _ => full - used,
        };
        self.rows = l.lines().map(|x| x.text_range()).collect();
        let (dx, dy) = (area.x0 + shift as f64, area.y0);
        let mut out = vec![];
        let said = hash(text.as_bytes()) as u32;
        for (row, line) in l.lines().enumerate() {
            let mut taken = (usize::MAX, 0);
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(g) = item else { continue };
                let run = g.run();
                if taken.0 != run.index() {
                    taken = (run.index(), 0);
                }
                let count = g.glyphs().count();
                let at: Arc<[(u32, u32)]> = letters(run).into_iter().skip(taken.1).take(count).collect();
                taken.1 += count;
                let font = run.font();
                let tag = *self.tags.entry(font.data.id()).or_insert_with(|| {
                    FACES.with_borrow_mut(|f| f.push(font.clone()));
                    hash(font.data.data())
                });
                let [span, part] = g.style().brush;
                let size = run.font_size() as f64;
                let lift = d.spans[span as usize].style.lift * k as f64;
                let base_y = dy + g.baseline() as f64 - lift;
                let x = dx + g.offset() as f64;
                let glyphs: Vec<_> = g.positioned_glyphs().map(|p| vello_cpu::Glyph { id: p.id, x: p.x + dx as f32, y: p.y + (dy - lift) as f32 }).collect();
                let range = line.text_range();
                let ends = g.positioned_glyphs().last().map_or(0.0, |p| p.advance as f64);
                let close = line.metrics().offset + line.metrics().advance;
                let space = text[range].ends_with(' ') && g.offset() + g.advance() >= close - 0.5;
                let wide = g.advance() as f64 - if space { ends } else { 0.0 };
                for c in crate::lang::note(text, run.text_range(), font, &glyphs) {
                    self.lost.push((c, short(text)));
                }
                if glyphs.is_empty() || wide <= 0.0 {
                    continue;
                }
                let mut made = Glyphs {
                    line: 0.0,
                    fade: 1.0,
                    row,
                    at,
                    long: text.len() as u32,
                    said,
                    ink: Rect::ZERO,
                    font: font.clone(),
                    tag,
                    size: run.font_size(),
                    coords: run.normalized_coords().iter().map(|c| c.to_bits()).collect(),
                    skew: run.synthesis().skew().is_some(),
                    bold: run.synthesis().embolden(),
                    glyphs,
                    rect: Rect::new(x, base_y - size * 0.74, x + wide, base_y + size * 0.2),
                    span: span as usize,
                    part: part as usize,
                    struck: d.spans[span as usize].style.struck.then(|| {
                        let Some(most) = d.spans[span as usize].style.rule.thick.map(|l| l.of(size)) else {
                            return Rect::new(x - size * 0.04, base_y - size * 0.31, x + wide + size * 0.04, base_y - size * 0.23);
                        };
                        let mid = base_y - run.font_metrics().ascent as f64 / 3.0;
                        Rect::new(x, mid - most / 2.0, x + wide, mid + most / 2.0)
                    }),
                    underline: d.spans[span as usize].style.underline.then(|| {
                        let rule = d.spans[span as usize].style.rule;
                        let top = base_y + rule.off.map_or(size * 0.1, |l| l.of(size));
                        Rect::new(x, top, x + wide, top + rule.thick.map_or(size * 0.06, |l| l.of(size)))
                    }),
                };
                if made.underline.is_some() || made.struck.is_some() || !blank(&made) {
                    made.ink = crate::spot::run_box(&made).unwrap_or(made.rect);
                    out.push(made);
                }
            }
        }
        out
    }
}

pub fn number(v: f64, dec: usize, group: bool) -> String {
    let s = format!("{v:.dec$}");
    if !group {
        return s;
    }
    let (a, b) = s.split_once('.').map_or((s.as_str(), None), |(a, b)| (a, Some(b)));
    let (sign, a) = a.strip_prefix('-').map_or(("", a), |x| ("-", x));
    let mut out = String::new();
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}{}", b.map_or(String::new(), |b| format!(".{b}")))
}

pub const COUNT_RATE: f64 = 60.0;

const PUNCH: f64 = 4.0;

fn longest_pause(v: &str) -> Option<f64> {
    if v == "out" { Some(0.3) } else { seconds(v).ok().filter(|t| (0.05..=5.0).contains(t)) }
}

fn is_cut(e: ElementRef) -> bool {
    let own = |k: &str| e.value().attr(k);
    own("keep").is_some() || own("drop").is_some() || own("pauses").and_then(longest_pause).is_some()
}

#[derive(Clone)]
struct Trim {
    node: ego_tree::NodeId,
    src: String,
    start: f64,
    plan: Arc<crate::trim::Plan>,
    loud: Arc<crate::trim::Loud>,
}

type Voice = (ego_tree::NodeId, f64, Speech);

fn voices(l: &mut Loader, root: ElementRef, cache: &Path) -> Result<Vec<Voice>, String> {
    let pick = Selector::parse("scene voice").map_err(|_| "internal selector".to_string())?;
    let (base, tongue) = (root.value().attr("voice"), root.value().attr("lang"));
    let listen = root.descendants().filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "captions" | "story") || ["at", "until"].iter().any(|k| x.value().attr(k).is_some_and(|v| seconds(v).is_err())) || x.value().attr("split") == Some("voice"));
    let (mut out, mut jobs, mut slots) = (vec![], vec![], vec![]);
    for (i, e) in root.select(&pick).enumerate() {
        let text = e.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let wait = match attr_seconds(e, "start") {
            Ok(v) => v.unwrap_or(0.15),
            Err(m) => {
                l.fail("voice", "voice", m);
                0.0
            }
        };
        let mut speech = Speech::default();
        if let Some(src) = e.value().attr("src").filter(|s| !s.trim().is_empty()) {
            let told = e.value().attr("words");
            let made = if told.is_none() && listen && !l.unheard(src, cache) { sound::heard(l.dir, cache, src) } else { sound::own(l.dir, src, told) };
            match made {
                Ok(s) => speech = s,
                Err(m) => {
                    l.fail("voice", "voice", m);
                    l.deaf = true;
                }
            }
            if let (Some(file), Some(w), Some(long)) = (told, speech.words.last(), told.and_then(|_| sound::length(&speech.wav).ok())) {
                let gap = long - w.2;
                if gap.abs() > (long * 0.2).max(1.0) {
                    let how = if gap > 0.0 { "so its end has no words" } else { "so the last words are never heard" };
                    l.problems.push(Problem { error: false, code: "voice-short", text: format!("{file}: the last word ends at {:.1} s, but {src} lasts {:.1} s, {how}. `postyframes hear {src} -o {file}` writes the words again", w.2, long), place: "voice".into(), time: None });
                }
            }
        } else if text.is_empty() {
            l.fail("voice", "voice", "a <voice> needs words to say, or src=\"recording.wav\"");
        } else {
            let speed = e.value().attr("speed").map_or(Ok(1.0), str::parse::<f64>).ok().filter(|v| (0.5..=2.0).contains(v));
            if speed.is_none() {
                l.fail("voice", "voice", "speed must be a number from 0.5 to 2");
            }
            let (name, own) = (e.value().attr("speaker"), e.value().attr("lang"));
            let turned = crate::lang::NOW.with_borrow(Option::is_some);
            let base = base.map(|n| voice::gone(n, own.or(tongue)).map_or(n, |new| {
                if name.is_none() && (own.is_none() || own == tongue) {
                    l.problems.push(moved(n, new));
                }
                new
            }));
            let name = name.map(|n| voice::gone(n, own.or(tongue)).map_or(n, |new| {
                l.problems.push(moved(n, new));
                new
            }));
            let name = name.or(base.filter(|_| own.is_none() || own == tongue)).filter(|n| !turned || !voice::choose(own.or(tongue), Some(n)).is_ok_and(|c| own.or(tongue).is_some_and(|w| crate::lang::base(w) != c.0)));
            let (lang, speaker) = match voice::choose(own.or(tongue), name) {
                Ok(c) => c,
                Err(m) => {
                    let mute = own.or(tongue).filter(|_| turned && name.is_none());
                    if mute.is_some() {
                        speech = sound::guess(cache, &voice::Line { lang: String::new(), speaker: String::new(), text, speed: speed.unwrap_or(1.0) });
                    }
                    l.fail("voice", "voice", mute.map_or(m, crate::lang::mute));
                    out.push((e.id(), wait, speech));
                    continue;
                }
            };
            if let Some(w) = own.or(tongue).filter(|w| !w.to_lowercase().starts_with(&lang)) {
                l.problems.push(Problem { error: false, code: "voice-language", text: format!("lang=\"{w}\" but the voice \"{speaker}\" speaks {}. Leave the name out to get the voice of that language", voice::language(&lang)), place: "voice".into(), time: None });
            }
            if let Some(m) = voice::foreign(&text, &lang) {
                l.problems.push(Problem { error: false, code: "voice-language", text: format!("\"{}\": {m}", text.chars().take(40).collect::<String>()), place: "voice".into(), time: None });
            }
            for c in voice::credits(&speaker) {
                if !l.credits.iter().any(|x| x == c) {
                    l.credits.push(c.into());
                }
            }
            jobs.push(voice::Line { lang, speaker, text, speed: speed.unwrap_or(1.0) });
            slots.push(i);
        }
        out.push((e.id(), wait, speech));
    }
    if !jobs.is_empty() {
        let away = sound::lacking(cache, &jobs);
        let made = match away {
            Some(text) => {
                voice::note(&text);
                l.problems.push(Problem { error: false, code: "voice-away", text, place: "voice".into(), time: None });
                Ok(jobs.iter().map(|j| sound::guess(cache, j)).map(|s| if s.wav.exists() { s } else { Speech { wav: PathBuf::new(), ..s } }).collect())
            }
            None => sound::speak(cache, &jobs),
        };
        match made {
            Ok(made) => made.into_iter().zip(slots).zip(&jobs).for_each(|((mut s, i), job)| {
                crate::spoken::written(&mut s.words, &job.text, job.words());
                sound::as_written(&mut s.words, &job.text);
                if let Some((missing, extra)) = &s.doubt {
                    let what = if missing.is_empty() { format!("says \"{extra}\" twice or adds it") } else { format!("leaves out \"{missing}\"") };
                    l.problems.push(Problem { error: false, code: "voice-words", text: format!("after three tries the voice still {what}. Write this line in shorter sentences, or take another speaker"), place: "voice".into(), time: None });
                }
                out[i].2 = s;
            }),
            Err(m) => {
                l.fail("voice", "voice", m);
                l.deaf = true;
            }
        }
    }
    Ok(out)
}

fn moved(old: &str, new: &str) -> Problem {
    Problem { error: false, code: "voice-gone", text: format!("the voice \"{old}\" is no longer in PostyFrames, so \"{new}\" speaks here now and sounds different. Listen again, and write speaker=\"{new}\". `postyframes voices` lists the others"), place: "voice".into(), time: None }
}

pub fn close_tags(src: &str) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 64);
    let mut done = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if src[i..].starts_with("<!--") {
            i = src[i..].find("-->").map_or(b.len(), |e| i + e + 3);
            continue;
        }
        if !b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            i += 1;
            continue;
        }
        let name_end = (i + 1..b.len()).find(|&k| !(b[k].is_ascii_alphanumeric() || b[k] == b'-' || b[k] == b'_' || b[k] == b':')).unwrap_or(b.len());
        let name = &src[i + 1..name_end];
        let mut k = name_end;
        let mut quote = 0u8;
        while k < b.len() {
            let c = b[k];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            k += 1;
        }
        if k >= b.len() {
            break;
        }
        let selfclosed = k > name_end && b[k - 1] == b'/';
        if selfclosed && !matches!(name, "img" | "br") {
            out.push_str(&src[done..k - 1]);
            out.push_str(&format!("></{name}>"));
            done = k + 1;
        }
        i = k + 1;
        if matches!(name.to_ascii_lowercase().as_str(), "script" | "style") && !selfclosed {
            let close = format!("</{name}");
            i = src[i..].find(&close).map_or(b.len(), |e| i + e);
        }
    }
    out.push_str(&src[done..]);
    out
}

fn reshape(src: &str, size: Option<(u32, u32)>) -> String {
    let Some(a) = src.find("<film") else { return src.into() };
    let Some(b) = src[a..].find('>').map(|b| a + b) else { return src.into() };
    let mut tag = src[a..b].to_string();
    let read = |t: &str, n: &str, d: u32| t.split(&format!("{n}=\"")).nth(1).and_then(|x| x.split('"').next()).and_then(|x| x.parse().ok()).unwrap_or(d);
    let was = (read(&tag, " width", 1080), read(&tag, " height", 1920));
    let (w, h) = size.unwrap_or(was);
    if size.is_some() {
        for (n, v) in [(" width", was.0), (" height", was.1)] {
            tag = tag.replace(&format!("{n}=\"{v}\""), "");
        }
        tag += &format!(" width=\"{w}\" height=\"{h}\"");
    }
    let shape = if w as f64 > h as f64 * 1.2 { "wide" } else if h as f64 > w as f64 * 1.3 { "tall" } else { "square" };
    format!("{}{tag} data-shape=\"{shape}\"{}", &src[..a], &src[b..])
}

pub fn unread(b: &[u8], src: &str) -> String {
    let phone = b.get(4..8) == Some(b"ftyp") && b.get(8..32).is_some_and(|k| k.chunks(4).any(|k| matches!(k, b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"mif1" | b"msf1" | b"avif")));
    if !phone {
        return format!("\"{src}\" can't be read. Use PNG, JPEG, WebP or SVG, up to 12000 pixels a side");
    }
    let able = || {
        let said = std::process::Command::new("ffmpeg").arg("-version").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        said.split_whitespace().nth(2).and_then(|v| v.trim_start_matches('n').split('.').next()?.parse::<u32>().ok()).is_some_and(|v| v >= 8)
    };
    let to = format!("{}.jpg", src.rsplit_once('.').map_or(src, |s| s.0));
    let how = if cfg!(target_os = "macos") {
        format!("sips -s format jpeg \"{src}\" --out \"{to}\"")
    } else if able() {
        format!("ffmpeg -i \"{src}\" -frames:v 1 -q:v 2 \"{to}\"")
    } else if cfg!(windows) {
        format!("magick \"{src}\" \"{to}\" (ImageMagick; if it is missing: winget install ImageMagick.ImageMagick)")
    } else {
        format!("heif-convert \"{src}\" \"{to}\" (if it is missing: sudo apt install libheif-examples)")
    };
    format!("\"{src}\" is a HEIC or AVIF photo, the kind phones make, and can't be read here. Make a JPEG of it in the film's folder and write src=\"{to}\": {how}")
}

pub fn upright(b: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut open = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height) = (Some(12000), Some(12000));
    open.limits(most);
    let mut from = open.into_decoder().ok()?;
    if from.dimensions().0.max(from.dimensions().1) > 12000 {
        return None;
    }
    let turn = from.orientation().ok();
    let mut made = image::DynamicImage::from_decoder(from).ok()?;
    if let Some(t) = turn {
        made.apply_orientation(t);
    }
    Some(made)
}

pub fn pixels(b: &[u8]) -> Option<(Arc<Pixmap>, u64)> {
    let i = upright(b)?.to_rgba8();
    let (w, h) = (u16::try_from(i.width()).ok()?, u16::try_from(i.height()).ok()?);
    let px = i.pixels().map(|p| {
        let a = p[3] as u16;
        let m = |c: u8| ((c as u16 * a + 127) / 255) as u8;
        PremulRgba8 { r: m(p[0]), g: m(p[1]), b: m(p[2]), a: p[3] }
    });
    let mut map = Pixmap::new(w, h);
    map.data_mut().iter_mut().zip(px).for_each(|(a, b)| *a = b);
    map.recompute_may_have_transparency();
    Some((Arc::new(map), crate::bare::tag(b)))
}

fn used(dir: &Path, text: &str) -> u64 {
    let mut names: Vec<String> = text.split(['"', '\'', '(', ')']).map(|n| n.trim().replace("&amp;", "&")).filter(|n| n.len() < 400 && n.contains('.') && !n.contains(['<', '>', '\n'])).collect();
    names.sort();
    names.dedup();
    let mut h = DefaultHasher::new();
    for n in names {
        let Some(bytes) = inside(dir, &n).ok().and_then(|p| std::fs::read(p).ok()) else { continue };
        (&n, hash(&bytes)).hash(&mut h);
        if n.to_ascii_lowercase().ends_with(".gltf")
            && let (Ok(more), Some(at)) = (std::str::from_utf8(&bytes), dir.join(&n).parent())
        {
            used(at, more).hash(&mut h);
        }
    }
    h.finish()
}

pub fn inside(dir: &Path, src: &str) -> Result<PathBuf, String> {
    let home = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    let file = home.join(src);
    let real = file.canonicalize().map_err(|_| format!("\"{src}\" was not found"))?;
    let home = home.canonicalize().map_err(|e| format!("can't open the film's folder: {e}"))?;
    if !real.starts_with(&home) {
        return Err(format!("\"{src}\" is outside the film's folder. Copy it next to the film"));
    }
    if !real.is_file() {
        return Err(format!("\"{src}\" is not a file"));
    }
    if real.to_string_lossy().strip_suffix(".review.json").is_some_and(|f| Path::new(&format!("{f}.html")).is_file()) {
        return Err(format!("\"{src}\" holds what people wrote while they watched. It stays on this computer, so a film can't use it"));
    }
    if let Ok(mut all) = OURS.lock() {
        all.insert(real);
    }
    Ok(file)
}

static OURS: std::sync::Mutex<std::collections::BTreeSet<PathBuf>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

pub fn ours(file: &Path) {
    if let (Ok(p), Ok(mut all)) = (file.canonicalize(), OURS.lock()) {
        all.insert(p);
    }
}

pub fn room_for(out: &Path) -> Result<(), String> {
    let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty() && !d.is_dir()) else { return Ok(()) };
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make the folder {}: {e}", dir.display()))
}

pub fn picture(out: impl AsRef<Path>) -> Result<(), String> {
    let out = out.as_ref();
    taken(out)?;
    let end = out.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if matches!(end.as_deref(), Some("png" | "jpg" | "jpeg" | "webp")) {
        return Ok(());
    }
    Err(format!("{} must end in .png, .jpg, .jpeg or .webp", out.display()))
}

pub fn free(out: impl AsRef<Path>) -> Result<(), String> {
    taken(out.as_ref())?;
    room_for(out.as_ref())
}

fn taken(out: &Path) -> Result<(), String> {
    if !out.canonicalize().is_ok_and(|p| p.is_file() && OURS.lock().is_ok_and(|a| a.contains(&p))) {
        return Ok(());
    }
    let kind = out.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
    Err(format!("{} is a file this film uses, so nothing was written over it. Give another name with -o, like -o out{kind}", out.display()))
}

pub static VALUES: std::sync::RwLock<Vec<(String, String)>> = std::sync::RwLock::new(vec![]);
static WANTED: std::sync::Mutex<Option<std::collections::BTreeSet<String>>> = std::sync::Mutex::new(None);

fn a_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !name.starts_with(|c: char| c.is_ascii_digit())
}

fn wanted(src: &str) {
    if let Ok(mut all) = WANTED.lock() {
        all.get_or_insert_default().extend(src.split("{{").skip(1).filter_map(|p| p.split_once("}}")).map(|p| p.0.split('|').next().unwrap_or("").trim().to_string()).filter(|n| a_name(n)));
    }
}

pub fn unused(set: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let Some(all) = WANTED.lock().ok().and_then(|w| w.clone()) else { return Default::default() };
    let gone: std::collections::BTreeSet<&String> = set.iter().map(|s| &s.0).filter(|n| !all.iter().any(|k| k.eq_ignore_ascii_case(n))).collect();
    (gone.into_iter().cloned().collect(), all.iter().cloned().collect())
}

fn filled(src: &str, deep: u8) -> Result<String, String> {
    wanted(src);
    let given = VALUES.read().map_err(|_| "values")?.clone();
    let (mut out, mut rest) = (String::with_capacity(src.len()), src);
    while let Some(i) = rest.find("{{") {
        let Some(j) = rest[i..].find("}}").map(|j| i + j) else { break };
        let inner = &rest[i + 2..j];
        let (name, default) = inner.split_once('|').map_or((inner.trim(), None), |(n, d)| (n.trim(), Some(d.trim())));
        if !a_name(name) {
            out += &rest[..i + 2];
            rest = &rest[i + 2..];
            continue;
        }
        let known = crate::truth::names();
        let known = if known.is_empty() { String::new() } else { format!(" This film has a <source> for: {known}.") };
        let value = given.iter().rev().find(|v| v.0.eq_ignore_ascii_case(name)).map(|v| v.1.clone()).filter(|v| !v.trim().is_empty()).or_else(|| crate::truth::value(name)).or(default.map(str::to_string)).ok_or(format!("this film needs a value for {{{{{name}}}}}.{known} Give `--set {name}=value`, or `--data people.csv` with a column called {name}, or write its value once at the top: <source name=\"{name}\" value=\"…\"/>, or a fallback here: {{{{{name} | fallback}}}}"))?;
        let safe = value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        let safe = if crate::lang::NOW.with_borrow(Option::is_some) { safe.replace("&lt;br&gt;", "<br>") } else { safe };
        out += &rest[..i];
        out += &if deep < 3 && safe.contains("{{") { filled(&safe, deep + 1)? } else { safe };
        rest = &rest[j + 2..];
    }
    Ok(out + rest)
}

thread_local! {
    pub static GIVEN: std::cell::RefCell<Option<HashMap<String, Vec<u8>>>> = const { std::cell::RefCell::new(None) };
    pub static OLD: std::cell::RefCell<std::collections::BTreeMap<String, String>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
    pub static TAKEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    pub static READS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    pub static FACES: std::cell::RefCell<Vec<FontData>> = const { std::cell::RefCell::new(Vec::new()) };
    pub static ONLY: std::cell::RefCell<Option<Named>> = const { std::cell::RefCell::new(None) };
}

pub type Named = (Vec<String>, fn(&[u8]) -> String, Vec<Asked>);

pub type Asked = (String, String, Vec<(String, String)>);

pub fn script_of(a: &Asked) -> Option<parley::fontique::FallbackKey> {
    let script = a.0.strip_prefix('#').filter(|s| s.len() == 4).and_then(|s| parley::fontique::Script::parse(s).ok())?;
    Some(parley::fontique::FallbackKey::new(script, parley::Language::parse(&a.1).ok().as_ref()))
}

pub fn took(name: String) {
    TAKEN.with_borrow_mut(|t| {
        if !t.contains(&name) {
            t.push(name);
        }
    });
}

thread_local! {
    pub static ORIGINS: std::cell::RefCell<HashMap<(usize, usize, usize), usize>> = std::cell::RefCell::new(HashMap::new());
    static HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn origin(e: ElementRef, node: usize, pieces: std::ops::Range<usize>) {
    if let Some(tag) = e.value().attr("data-src").and_then(|v| v.parse().ok()) {
        ORIGINS.with_borrow_mut(|o| pieces.for_each(|p| {
            o.entry((HERE.get(), node, p)).or_insert(tag);
        }));
    }
}

pub fn fetch(dir: &Path, src: &str) -> Result<Vec<u8>, String> {
    let name = src.trim_start_matches("./").replace('\\', "/");
    if let Some(found) = GIVEN.with_borrow(|g| g.as_ref().map(|g| g.get(&name).cloned())) {
        return found.ok_or(format!("\"{src}\" was not found"));
    }
    if let Some(kept) = OLD.with_borrow(|o| o.get(&name).cloned()) {
        return Ok(kept.into_bytes());
    }
    let data = std::fs::read(inside(dir, src)?).map_err(|_| format!("\"{src}\" can't be read"))?;
    took(name);
    Ok(data)
}

pub fn film_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| if e.kind() == std::io::ErrorKind::InvalidData { crate::sound::no_film(path) } else { format!("can't read {}: {e}", path.display()) })
}

pub fn source(path: &Path, shape: Option<(u32, u32)>) -> Result<String, String> {
    let src = film_text(path)?;
    ours(path);
    shaped(&src, path, shape)
}

pub fn shaped(src: &str, path: &Path, shape: Option<(u32, u32)>) -> Result<String, String> {
    let given = VALUES.read().map_err(|_| "values")?.clone();
    let src = crate::truth::begin(&src.replace("\r\n", "\n"), path, &given)?;
    figures::home(&src, &given);
    Ok(reshape(&filled(&crate::lang::mark(&src), 0)?, shape))
}

pub fn load(path: &Path, shape: Option<(u32, u32)>) -> Result<(Film, Vec<Problem>), String> {
    TAKEN.with_borrow_mut(|t| t.clear());
    READS.with_borrow_mut(|t| t.clear());
    read(&source(path, shape)?, path)
}

const WHEN: [&str; 9] = ["dead-time", "never-seen", "drawing-still", "flash", "never-plays", "blank", "overlap", "covered", "broken"];

pub fn guessed(list: &mut [Problem]) {
    let late = |p: &Problem| ["scene ends at", "but the scene only", "is never on screen"].iter().any(|w| p.text.contains(w));
    for p in list.iter_mut().filter(|p| p.error && (WHEN.contains(&p.code) || late(p))) {
        p.error = false;
        p.text += ". This time is estimated, because the words of the voice are not here";
    }
}

pub fn brand(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = vec![];
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (k, v) = l.split_once(':').ok_or(format!("a brand file has lines like \"accent: #ffd65a\". This line has no colon: {l}"))?;
        let k = k.trim().to_lowercase();
        if !["name", "line", "ground", "ink", "accent", "font", "feel", "note"].contains(&k.as_str()) {
            return Err(format!("a brand file knows name, line, ground, ink, accent, font, feel and note. Not: {k}"));
        }
        out.push((k, v.trim().to_string()));
    }
    Ok(out)
}

fn steep(s: &Style, moves: &[Move]) -> f64 {
    let turn = |t: &Tf| if let Tf::Tilt(x, y) = t { x.abs().max(y.abs()) } else { 0.0 };
    s.tf.iter().chain(moves.iter().flat_map(|m| m.frames.0.iter().filter_map(|f| f.tf.as_ref()).flatten())).map(turn).fold(0.0, f64::max)
}

fn mirrored(film: &Film) -> Option<Problem> {
    let mut all = film.scenes.iter().flat_map(|s| s.nodes.iter().map(move |n| (s, n))).filter(|(s, n)| !n.style.hide && !n.style.solid && n.parents.last().is_some_and(|p| s.nodes[*p].style.solid && steep(&s.nodes[*p].style, &s.nodes[*p].moves).max(steep(&n.style, &n.moves)) > 90.0));
    let (scene, face) = all.next()?;
    let more = match all.count() {
        0 => String::new(),
        n => format!(" (and {n} more in this film)"),
    };
    let text = format!("{}{more} is drawn mirrored while its back is to the viewer, as in a browser. Write backface-visibility: hidden on both faces of the card", face.label);
    Some(Problem { error: false, code: "mirrored", text, place: scene.id.clone(), time: None })
}

fn pills(film: &Film) -> Option<Problem> {
    let half = |s: &Style| s.oval.is_none() && s.radius.iter().all(|r| matches!(r, style::Len::Pct(p) if (p - 0.5).abs() < 1e-6));
    let seen = |n: &Node| !n.style.fills.is_empty() || n.style.border.0 > 0.0 || !n.style.shadows.is_empty() || !n.style.wells.is_empty() || n.style.clip || matches!(n.kind, Kind::Image(..) | Kind::Clip(_));
    let long = |r: Rect| (r.width() - r.height()).abs() > 0.05 * r.width().max(r.height());
    let mut all = film.scenes.iter().flat_map(|s| s.nodes.iter().map(move |n| (s, n))).filter(|(_, n)| half(&n.style) && seen(n) && long(n.rect));
    let (scene, first) = all.next()?;
    let more = match all.count() {
        0 => String::new(),
        n => format!(" (and {n} more in this film)"),
    };
    let text = format!("border-radius: 50% on a box of {:.0} by {:.0} px{more} is drawn as a pill, and a browser draws an ellipse. Write border-radius: 50% / 50% for the ellipse, or border-radius: 999px for the pill", first.rect.width(), first.rect.height());
    Some(Problem { error: false, code: "pill", text, place: format!("{} {}", scene.id, first.label), time: None })
}

fn branded(src: &str, path: &Path) -> Result<String, String> {
    let Some(open) = src.find("<film") else { return Ok(src.to_string()) };
    let Some(end) = src[open..].find('>').map(|i| open + i) else { return Ok(src.to_string()) };
    let tag = &src[open..end];
    let Some(file) = tag.split_once(" brand=\"").and_then(|x| x.1.split_once('"')).map(|x| x.0) else { return Ok(src.to_string()) };
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let text = String::from_utf8(fetch(dir, file)?).map_err(|_| format!("{file} is not text"))?;
    let facts = brand(&text)?;
    let get = |k: &str| facts.iter().find(|f| f.0 == k).map(|f| f.1.replace(['<', '>', '"', '{', '}', ';'], ""));
    let mut css = String::new();
    for (k, prop) in [("ground", "background"), ("ink", "color"), ("accent", "--accent"), ("font", "font-family")] {
        if let Some(v) = get(k) {
            css += &format!("{prop}: {v}; ");
        }
    }
    let feel = get("feel").filter(|_| !tag.contains(" feel=\"")).map_or(String::new(), |f| format!(" feel=\"{f}\""));
    let mut rest = src[end + 1..].to_string();
    if let Some(name) = get("name") {
        let line = get("line").map_or(String::new(), |l| format!(" line=\"{l}\""));
        let mut done = String::new();
        while let Some(i) = rest.find("<ending") {
            let stop = rest[i..].find('>').map_or(rest.len(), |j| i + j);
            let has = rest[i..stop].contains(" name=\"");
            done += &rest[..i + 7];
            if !has {
                done += &format!(" name=\"{name}\"{}", if rest[i..stop].contains(" line=\"") { "" } else { line.as_str() });
            }
            rest = rest[i + 7..].to_string();
        }
        rest = done + &rest;
    }
    Ok(format!("{}{tag}{feel}><style>film {{ {css}}}</style>{rest}", &src[..open]))
}

fn called(src: &str, path: &Path) -> Option<String> {
    let tag = src[src.find("<film")?..].split('>').next()?;
    let inner = |s: &str, k: &str| s.split_once(&format!(" {k}=\"")).and_then(|x| x.1.split_once('"')).map(|x| x.0.trim().to_string()).filter(|v| !v.is_empty());
    let own = || {
        let file = inner(tag, "brand")?;
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let text = String::from_utf8(fetch(dir, &file).ok()?).ok()?;
        brand(&text).ok()?.into_iter().find(|f| f.0 == "name").map(|f| f.1)
    };
    src.split("<ending").skip(1).filter_map(|e| inner(e.split('>').next()?, "name")).last().or_else(own)
}

pub fn joined(src: &str, path: &Path) -> Result<String, String> {
    pieced(src, path, &|text, _| text.to_string())
}

fn pieced(src: &str, path: &Path, each: &dyn Fn(&str, &str) -> String) -> Result<String, String> {
    let whole = each(src, "");
    let src = whole.as_str();
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut out = String::new();
    let mut rest = src;
    let mut n = 0;
    while let Some(i) = rest.find("<scene src=\"") {
        let after = &rest[i + 12..];
        let Some((file, tail)) = after.split_once('"') else { break };
        let close = tail.find('>').ok_or(format!("<scene src=\"{file}\" is not closed"))?;
        let text = String::from_utf8(fetch(dir, file)?).map_err(|_| format!("{file} is not text"))?.replace("\r\n", "\n");
        let from = text.find("<scene").ok_or(format!("{file} has no <scene>. A scene file holds its own <style> and one or more <scene> elements"))?;
        if text.contains("<film") || text[from..].contains("<scene src=") {
            return Err(format!("{file} must hold only <style> and <scene> elements, not a <film> and not another scene file"));
        }
        n += 1;
        if n > 60 {
            return Err("a film joins at most 60 scene files".to_string());
        }
        out += &rest[..i];
        out += &each(&text, file);
        let tail = &tail[close + 1..];
        rest = tail.trim_start().strip_prefix("</scene>").unwrap_or(tail);
    }
    Ok(out + rest)
}

pub fn typefaces(dir: &Path) -> Result<FontContext, String> {
    static BASE: std::sync::OnceLock<std::sync::Mutex<FontContext>> = std::sync::OnceLock::new();
    let base = BASE.get_or_init(|| {
        let mut cx = FontContext::new();
        for data in PACKED {
            cx.collection.register_fonts(Blob::new(Arc::new(data)), None);
        }
        if let Some(id) = cx.collection.family_id("JetBrains Mono") {
            cx.collection.set_generic_families(parley::fontique::GenericFamily::Monospace, std::iter::once(id));
        }
        std::sync::Mutex::new(cx)
    });
    let mut cx = crate::fonts::with(base)?;
    let only = ONLY.with_borrow(|o| o.clone());
    let mut brought: Vec<(String, FamilyId)> = vec![];
    if let Ok(files) = std::fs::read_dir(dir.join("fonts")) {
        let mut files: Vec<_> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "ttf" || e == "otf" || e == "ttc")).collect();
        files.sort();
        for f in files {
            let data = std::fs::read(&f).map_err(|e| format!("can't read {}: {e}", f.display()))?;
            ours(&f);
            f.file_name().into_iter().for_each(|n| took(format!("fonts/{}", n.to_string_lossy())));
            let sum = only.as_ref().map(|o| o.1(&data));
            let new: Vec<(FamilyId, _)> = cx.collection.register_fonts(Blob::new(Arc::new(data)), None);
            brought.extend(sum.into_iter().flat_map(|s| new.iter().map(move |f| (s.clone(), f.0))));
        }
    }
    for a in only.iter().flat_map(|o| &o.2) {
        let first: Vec<FamilyId> = a.2.iter().filter_map(|(sum, name)| {
            let of: Vec<FamilyId> = brought.iter().filter(|b| b.0 == *sum).map(|b| b.1).collect();
            of.iter().find(|f| cx.collection.family_name(**f) == Some(name.as_str())).or(of.first()).copied().or_else(|| cx.collection.family_id(name))
        }).collect();
        if let Some(key) = script_of(a) {
            let rest: Vec<FamilyId> = cx.collection.fallback_families(key).filter(|f| !first.contains(f)).collect();
            cx.collection.set_fallbacks(key, first.into_iter().chain(rest));
        } else if let Some(word) = parley::fontique::GenericFamily::parse(&a.0) {
            let rest: Vec<FamilyId> = cx.collection.generic_families(word).filter(|f| !first.contains(f)).collect();
            cx.collection.set_generic_families(word, first.into_iter().chain(rest));
        }
    }
    let mut own: Vec<(String, Vec<u8>)> = GIVEN.with_borrow(|g| g.iter().flatten().filter(|f| f.0.starts_with("fonts/")).map(|f| (f.0.clone(), f.1.clone())).collect());
    own.sort();
    for (_, data) in own {
        let _: Vec<(FamilyId, _)> = cx.collection.register_fonts(Blob::new(Arc::new(data)), None);
    }
    Ok(cx)
}

pub struct Ruler(Fonts);

fn boxed(all: Vec<(char, String, String, String)>) -> Vec<Problem> {
    let mut each: Vec<(String, String, Vec<char>)> = vec![];
    for (c, who, place, _) in all {
        match each.iter_mut().find(|e| e.0 == who && e.1 == place) {
            Some(e) => e.2.push(c),
            None => each.push((who, place, vec![c])),
        }
    }
    each.into_iter()
        .map(|(who, place, signs)| {
            let more = if signs.len() > 6 { format!(" and {} more", signs.len() - 6) } else { String::new() };
            let named = signs.iter().take(6).map(|c| format!("{c} (U+{:04X})", *c as u32)).collect::<Vec<_>>().join(", ");
            let fetched = crate::fonts::cure(&signs);
            let cure = if let Some(c) = &fetched { c.as_str() } else if signs.iter().any(|c| c.is_alphabetic()) { "Put a font that has them in fonts/ beside the film and name it in font-family" } else { "Leave it out, draw it with <icon name=\"star\"/> (`postyframes icons star check arrow` finds names), or put a font that has it in fonts/ beside the film and name it in font-family" };
            Problem { error: true, code: "no-sign", text: format!("no font on this computer has {named}{more} in {who}: an empty box is drawn. {cure}"), place, time: None }
        })
        .collect()
}

impl Ruler {
    pub fn lacks(&mut self, text: &str) -> Vec<char> {
        let mut signs: Vec<char> = text.chars().filter(|c| !c.is_ascii() && !c.is_alphanumeric()).collect();
        signs.sort_unstable();
        signs.dedup();
        let text = signs.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        let s = Style { size: 100.0, nowrap: true, ..Style::root(1000.0) };
        let d = Draft { runs: vec![(0..text.len(), 0, 0)], text: text.clone(), spans: vec![Span { style: s.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
        self.0.bake(&text, &d, &s, Rect::new(0.0, 0.0, 1e6, 1e3), 1.0);
        std::mem::take(&mut self.0.lost).into_iter().map(|l| l.0).collect()
    }

    pub fn new(dir: &Path) -> Ruler {
        Ruler(Fonts { cx: typefaces(dir).unwrap_or_default(), lx: LayoutContext::new(), tags: HashMap::new(), known: HashMap::new(), rows: vec![], lost: vec![], signs: HashMap::new(), needs: Default::default(), rtl: false, lang: None })
    }

    pub fn wide(&mut self, text: &str, size: f64, family: &str, weight: &str, italic: bool, lang: &str) -> f64 {
        let (d, s) = self.one(text, family, weight, italic, lang);
        let mut t = self.0.shape(text, &d, &s, 1.0);
        t.break_all_lines(None);
        t.full_width() as f64 * size / 100.0
    }

    pub fn ink(&mut self, text: &str, family: &str, weight: &str, italic: bool, lang: &str) -> Option<Rect> {
        let (d, s) = self.one(text, family, weight, italic, lang);
        let mut t = self.0.shape(text, &d, &s, 1.0);
        t.break_all_lines(None);
        let all = self.0.bake(text, &d, &s, Rect::new(0.0, 0.0, t.full_width() as f64, 1e3), 1.0);
        let ink = all.iter().map(|g| g.ink).filter(|r| r.area() > 0.0).reduce(|a, b| a.union(b))?;
        Some(ink.scale_from_origin(0.01))
    }

    fn one(&mut self, text: &str, family: &str, weight: &str, italic: bool, lang: &str) -> (Draft, Style) {
        self.0.lang = Some(lang).filter(|l| !l.is_empty() && !l.starts_with("en")).and_then(|l| parley::Language::parse(l).ok());
        let weight = match weight {
            "bold" => 700.0,
            w => w.parse().unwrap_or(400.0),
        };
        let s = Style { size: 100.0, line: 1.0, family: family.into(), weight, italic, nowrap: true, ..Style::root(1000.0) };
        let d = Draft { runs: vec![(0..text.len(), 0, 0)], text: text.into(), spans: vec![Span { style: s.clone(), moves: vec![], looks: vec![] }], stagger: vec![], split: false, count: None, fit: 0 };
        (d, s)
    }
}

pub fn measure(src: &str, dir: &Path) -> Result<String, String> {
    let (film, _) = read(src, &dir.join("film.html"))?;
    Ok(film.scenes.iter().flat_map(|s| &s.nodes).filter(|n| n.page > 0).map(|n| format!("{} {:.3} {:.3} {:.3} {:.3} {:.3}", n.page, n.rect.x0, n.rect.y0, n.rect.width(), n.rect.height(), n.style.size)).collect::<Vec<_>>().join("\n"))
}

pub fn inner(src: &str, path: &Path) -> Result<(Film, Vec<Problem>), String> {
    let faces = FACES.take();
    let kept = sound::KEPT.take();
    let heard = formula::HEARD.take();
    let (clock, here, feel) = (formula::CLOCK.get(), HERE.get(), crate::style::FEEL.get());
    let made = read(src, path);
    FACES.with_borrow_mut(|f| f.splice(0..0, faces).for_each(drop));
    sound::KEPT.with_borrow_mut(|k| k.splice(0..0, kept).for_each(drop));
    formula::HEARD.set(heard);
    formula::CLOCK.set(clock);
    HERE.set(here);
    crate::style::FEEL.set(feel);
    made
}

const NO_SCENE: &str = "the film has no <scene>";

fn capitalize_next(prior: &str) -> bool {
    let word = |c: char| (c.is_alphanumeric() || c == '_' || crate::lang::mark_of(c)) && !crate::lang::close_script(c);
    let mut before = prior.chars().rev();
    match before.next() {
        Some('\'' | '\u{2019}') => !before.next().is_some_and(word),
        last => !last.is_some_and(word),
    }
}

impl Film {
    pub fn end(&self) -> f64 {
        self.dur - self.back
    }

    pub fn reads(&self, s: &Scene) -> f64 {
        if self.back > 0.0 { s.dur.min(self.end() - s.start).max(0.0) } else { s.dur }
    }

    pub fn last(&self) -> f64 {
        ((self.dur * self.fps as f64).round() - 1.0).max(0.0) / self.fps as f64
    }

    pub fn turned(&self, t: f64) -> f64 {
        if self.back > 0.0 && t >= self.last() - 1e-6 { 0.0 } else { t }
    }

    pub fn at(&self, t: f64) -> f64 {
        if t == f64::INFINITY { (self.end() - 1.0 / self.fps as f64).max(0.0) } else { t }
    }

    fn none() -> Film {
        Film { loud: false, w: 1080, h: 1920, fps: 30, dur: 0.0, back: 0.0, scenes: vec![], cues: vec![], songs: vec![], said: vec![], captioned: vec![], grain: 0.0, shutter: None, clear: false, notes: vec![], moments: vec![], falls: vec![], causes: vec![], pledges: vec![], credits: vec![], retired: None, lang: String::new(), name: None, posts: vec![] }
    }
}

pub fn read(src: &str, path: &Path) -> Result<(Film, Vec<Problem>), String> {
    let raw = src;
    FACES.with_borrow_mut(|f| f.clear());
    let src = &pieced(src, path, &crate::tags::lined)?;
    let name = called(src, path);
    let src = &branded(src, path)?;
    let mut bad = vec![];
    let src = &crate::note::strip(src);
    let had = TAKEN.with_borrow(Vec::len);
    let src = &crate::script::expand(src, path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), &mut bad);
    let new: Vec<String> = TAKEN.with_borrow(|t| t.get(had..).map_or(vec![], <[String]>::to_vec));
    READS.with_borrow_mut(|r| r.extend(new));
    let src = &crate::note::strip(src);
    bad.retain(|b| b.1 != NO_SCENE);
    if !bad.is_empty() && !src.contains("<scene") {
        return Ok((Film::none(), bad.into_iter().map(|(place, text)| Problem { error: true, code: "part", text, place, time: None }).collect()));
    }
    let wide = src.contains("data-shape=\"wide\"");
    formula::HEARD.set(Some((0.0, Default::default())));
    let (mut film, mut wrong) = crate::cause::solve(src, &mut |text| {
        let (mut film, wrong) = build(text, raw, path, wide, bad.clone())?;
        film.name.clone_from(&name);
        Ok((film, wrong))
    })?;
    traced(&mut film.cues, raw);
    if wrong.iter().any(|p| p.error && p.code == "world") {
        wrong.retain(|p| p.text.split_once("nothing in this film has id=\"").and_then(|x| x.1.split_once('"')).is_none_or(|x| !raw.contains(&format!("id=\"{}\"", x.0))));
    }
    wrong = crate::stray::explain(wrong, raw);
    let told = crate::silent::read(raw, path);
    if wrong.iter().chain(&told).any(|p| p.error) {
        wrong.append(&mut film.notes);
        wrong.extend(told);
    } else {
        film.notes.extend(told);
    }
    Ok((film, wrong))
}

fn build(src: &str, raw: &str, path: &Path, wide: bool, mut bad: Vec<(String, String)>) -> Result<(Film, Vec<Problem>), String> {
    sound::KEPT.with_borrow_mut(|k| k.clear());
    let heard: formula::Heard = Default::default();
    formula::HEARD.set(Some((0.0, heard.clone())));
    let draft = crate::cause::draft();
    let mut src = story::expand(src);
    src = crate::moves::expand(&src, &mut bad);
    let doubled = crate::parts::doubled(&src);
    src = crate::parts::expand(&src, &mut bad, &mut 0, wide);
    src = crate::alive::expand(&src);
    src = crate::sets::expand(&src, &mut bad);
    src = crate::things::expand(&src, &mut bad);
    src = crate::icons::expand(&src);
    src = crate::marks::expand(&close_tags(&src));
    let mut dom = Html::parse_document(&src);
    story::ready(&mut dom);
    let mut early = Sheet::default();
    if src.contains(":before") || src.contains(":after") {
        let all: Vec<String> = dom.select(&Selector::parse("style").map_err(|_| "internal selector")?).map(|s| s.text().collect()).collect();
        for text in all {
            let line = src.find(&text).map_or(1, |i| src[..i].matches('\n').count() + 1);
            let _ = css::parse(&text, line, &mut early);
        }
    }
    let mut lone = vec![];
    let plain = crate::sides::any(&early.rules).then(|| dom.clone());
    if plain.is_some() {
        lone = crate::sides::write(&mut dom, &early);
    }
    let clean = &dom;
    let pick = |s: &str| Selector::parse(s).map_err(|_| "internal selector".to_string());
    let root = dom.select(&pick("film")?).next().ok_or("there is no <film> element. Start with <film width=\"1080\" height=\"1920\" fps=\"30\">")?;
    let feel = match root.value().attr("feel") {
        None => 0,
        Some(f) => crate::style::FEELS.iter().position(|x| *x == f).ok_or(format!("<film feel=\"{f}\"> is not a feel. Use one of: {}", crate::style::FEELS.join(", ")))? as u8 + 1,
    };
    crate::style::FEEL.set(feel);
    for (k, v) in root.value().attrs() {
        if ["size", "resolution", "ratio", "aspect", "format"].contains(&k) {
            return Err(format!("<film {k}=\"{v}\"> does nothing. The size is two whole numbers: <film width=\"1080\" height=\"1920\" fps=\"30\">"));
        }
    }
    let alive = crate::alive::on(root.value().attr("alive"))?;
    let loud = match root.value().attr("loud") {
        None | Some("no" | "off") => false,
        Some("" | "yes" | "on") => true,
        Some(v) => return Err(format!("<film loud=\"{v}\">: loud is yes or no. With yes a film of effects alone is raised to -14 LUFS even where its hits are pressed flat")),
    };
    let back = match root.value().attr("loop").map(str::trim) {
        None | Some("no" | "off") => 0.0,
        Some("" | "yes" | "on") => 0.4,
        Some(v) => v.parse().ok().or_else(|| crate::style::seconds(v).ok()).filter(|s| (0.1..=3.0).contains(s)).ok_or(format!("<film loop=\"{v}\">: loop is the time in which the end goes back to the first picture, from 0.1s to 3s, like loop=\"0.4s\""))?,
    };
    let posts = root.value().attr("for").map_or(Ok(vec![]), crate::zones::named)?;
    let size = |n: &str, d: u32| root.value().attr(n).map_or(Ok(d), |v| v.parse().map_err(|_| format!("<film {n}=\"{v}\"> is not a whole number")));
    let (w, h, fps) = (size("width", 1080)?, size("height", 1920)?, size("fps", 30)?);
    if !(64..=4096).contains(&w) || !(64..=4096).contains(&h) || w % 2 + h % 2 > 0 || !(10..=120).contains(&fps) {
        return Err(format!("{w}×{h} at {fps} fps is not supported. Sizes must be even and up to 4096, fps from 10 to 120"));
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let grain = root.value().attr("grain").map_or(Ok(0.0), str::parse::<f64>).ok().filter(|g| (0.0..=20.0).contains(g)).ok_or("<film grain> must be a number from 0 to 20")?;
    let shutter = open(root).map_err(|m| format!("<film> {m}"))?;
    let cx = typefaces(dir)?;
    let rtl = match root.value().attr("dir") {
        None | Some("ltr") => false,
        Some("rtl") => true,
        Some(d) => return Err(format!("<film dir=\"{d}\"> must be ltr or rtl")),
    };
    let lang = root.value().attr("lang").filter(|l| !l.starts_with("en")).and_then(|l| parley::Language::parse(l).ok());
    let mut sheet = Sheet::default();
    css::parse(css::BUILT_IN, 0, &mut sheet).map_err(|e| e.1)?;
    sheet.ready = true;
    let mut l = Loader {
        dir,
        w: w as f64,
        h: h as f64,
        fps,
        sheet,
        fonts: Fonts { cx, lx: LayoutContext::new(), tags: HashMap::new(), known: HashMap::new(), rows: vec![], lost: vec![], signs: HashMap::new(), needs: Default::default(), rtl, lang },
        problems: vec![],
        boxes: vec![],
        credits: vec![],
        tree: TaffyTree::new(),
        nodes: vec![],
        frames: HashMap::new(),
        ids: vec![],
        seats: HashMap::new(),
        seated: vec![],
        texts: HashMap::new(),
        images: HashMap::new(),
        total: 0.0,
        said: vec![],
        deaf: false,
        captioned: vec![],
        waits: vec![],
        sounding: None,
        wrote: Default::default(),
        circle: back > 0.0,
        called: String::new(),
        here: 0,
        names: Names::new(),
        scene: (0.0, 0.0),
        cues: vec![],
        named: vec![],
        wrapped: vec![],
        later: vec![],
        letters: vec![],
        before: vec![],
        flights: vec![],
        auto: (root.value().attr("sound") == Some("auto"), -1.0),
        wishes: vec![],
        falls: vec![],
        count: 0,
        worn: None,
        changes: vec![],
        past: HashMap::new(),
        gone: Default::default(),
        sizes: HashMap::new(),
        ghost: false,
        strange: false,
        plain,
        trims: vec![],
        raw,
        ol_at: 0,
        apart: names(root, raw),
        posts: posts.clone(),
    };
    bad.into_iter().for_each(|(p, m)| l.fail("part", p, m));
    l.problems.extend(doubled.into_iter().map(|(place, text)| Problem { error: false, code: "part", text, place, time: None }));
    lone.into_iter().for_each(|(n, m)| l.fail("style", format!("line {n}"), m));
    l.problems.extend(figures::UNCLEAR.take().into_iter().chain(crate::truth::SAID.with_borrow(Vec::clone)).map(|(place, text)| Problem { error: false, code: "number", text, place, time: None }));
    for s in dom.select(&pick("style")?) {
        let text: String = s.text().collect();
        let line = src.find(&text).map_or(1, |i| src[..i].matches('\n').count() + 1);
        if let Err((n, m)) = css::parse(&text, line, &mut l.sheet) {
            l.fail("style", format!("line {n}"), m);
        }
    }
    let mut base = Style::root(w as f64);
    for e in [Some(dom.root_element()), root.parent().and_then(ElementRef::wrap), Some(root)].into_iter().flatten() {
        let s = l.style(e, &base, "film").0;
        base = Style { fills: if s.fills.is_empty() { base.fills.clone() } else { s.fills.clone() }, ..s };
    }
    let ground = if base.fills.is_empty() { vec![crate::style::Fill::Solid(vello_cpu::color::AlphaColor::WHITE)] } else { base.fills.clone() };
    let clear = ground.iter().all(|f| matches!(f, crate::style::Fill::Solid(c) if c.components[3] < 0.999));
    let cache = dir.join(".postyframes");
    let voices = voices(&mut l, root, &cache)?;
    let mut scenes: Vec<Scene> = vec![];
    let mut spoken: Vec<(String, f64, f64)> = vec![];
    for (i, e) in root.child_elements().filter(|e| !SILENT.contains(&e.value().name())).enumerate() {
        let name = e.value().id().map_or(format!("scene{}", i + 1), str::to_string);
        if e.value().name() != "scene" {
            l.fail("element", bare(e), "only <scene> and <style> can sit directly inside <film>");
            continue;
        }
        let talk: Vec<&(ego_tree::NodeId, f64, Speech)> = voices.iter().filter(|v| e.descendants().any(|d| d.id() == v.0)).collect();
        l.said.clear();
        let mut mouth: f64 = 0.0;
        let mut turns = vec![];
        for (_, wait, s) in talk {
            let from = mouth + wait;
            l.said.extend(s.words.iter().map(|w| (w.0.clone(), w.1 + from, w.2 + from)));
            turns.push((from, s));
            mouth = from + s.length;
        }
        l.count(e, &name, root);
        l.trims.clear();
        let mut shown: f64 = 0.0;
        for v in e.descendants().filter_map(ElementRef::wrap).filter(|v| v.value().name() == "video") {
            if is_cut(v) {
                if let Some(x) = l.trim(v) {
                    shown = shown.max(x.start + x.plan.long);
                    l.said.extend(x.plan.words.iter().map(|w| (w.0.clone(), w.1 + x.start, w.2 + x.start)));
                    l.trims.push(x);
                }
            } else if let Some(long) = v.value().attr("src").filter(|_| v.value().attr("loop").is_none()).and_then(|s| inside(l.dir, s).ok()).filter(|_| e.value().attr("duration") == Some("video")).and_then(|p| sound::seconds(&p)) {
                let time = |k: &str| attr_seconds(v, k).ok().flatten().unwrap_or(0.0);
                let speed = v.value().attr("speed").and_then(|s| Ramp::read(s).ok()).unwrap_or(Ramp::plain(1.0));
                match speed.when(long - time("skip")) {
                    Some(t) => shown = shown.max(time("start") + (t * l.fps as f64).floor() / l.fps as f64),
                    None => l.fail("attribute", &bare(v), "the clip stands still before its end, so duration=\"video\" has no end. Write the seconds of the scene, like duration=\"4s\""),
                }
            }
        }
        l.said.sort_by(|a, b| a.1.total_cmp(&b.1));
        let cut_said: Vec<_> = l.trims.iter().flat_map(|x| x.plan.words.iter().map(|w| (w.0.clone(), w.1 + x.start, w.2 + x.start))).collect();
        let by_video = e.value().attr("duration") == Some("video");
        if by_video && shown <= 0.0 && !l.problems.iter().any(|p| p.code == "cut") {
            l.fail("attribute", &name, "duration=\"video\" needs a <video> in this scene");
        }
        let by_story = e.value().attr("duration") == Some("story");
        let by_voice = e.value().attr("duration") == Some("voice");
        if by_voice && turns.is_empty() {
            l.fail("attribute", &name, "duration=\"voice\" needs a <voice> in this scene");
        }
        let told = e.child_elements().any(|c| c.value().name() == "story");
        if by_story && !told {
            l.fail("attribute", &name, "duration=\"story\" needs a <story> in this scene");
        }
        let by_beat = match e.value().attr("duration").and_then(crate::pulse::said) {
            Some(crate::pulse::Said::Beats(n)) => crate::pulse::GRID.with_borrow(|g| g.as_ref().map(|g| g.beat(n))),
            _ => None,
        };
        let mut dur = match if by_beat.is_some() { Ok(by_beat) } else if by_video { Ok(Some(shown.max(0.1))) } else if by_story { Ok(Some(600.0)) } else if by_voice { Ok(Some(mouth.max(0.5) + 0.6)) } else { attr_seconds(e, "duration") } {
            Ok(Some(d)) if d > 0.0 => d,
            Ok(_) => {
                l.fail("attribute", &name, "the scene needs a duration, like duration=\"4s\"");
                3.0
            }
            Err(m) => {
                l.fail("attribute", &name, m);
                3.0
            }
        };
        let (mut enter, mut over, mut way, mut tint, mut from, mut spot) = (Enter::Cut, 0.0, (-1.0, 0.0), None, None::<String>, None);
        if let Some(v) = e.value().attr("enter") {
            let mut p = v.split_whitespace();
            enter = match p.next() {
                Some("fade") => Enter::Fade,
                Some("push") => Enter::Push,
                Some("slide") => Enter::Slide,
                Some("lift") => Enter::Lift,
                Some("zoom") => Enter::Zoom,
                Some("wipe") => Enter::Wipe,
                Some("open") => Enter::Open,
                Some("close") => Enter::Close,
                Some("flip") => Enter::Flip,
                Some("clock") => Enter::Clock,
                Some("blinds") => Enter::Blinds,
                Some("flash") => Enter::Flash,
                Some("blur") => Enter::Blur,
                Some("glitch") => Enter::Glitch,
                Some("split") => Enter::Split,
                Some("ripple") => Enter::Ripple,
                Some("whip") => Enter::Whip,
                Some("dissolve") => Enter::Dissolve,
                Some("grow") => Enter::Grow,
                Some("into") => Enter::Into,
                Some("cells") => Enter::Cells,
                Some("cut") => Enter::Cut,
                _ => {
                    l.fail("attribute", &name, format!("enter=\"{v}\" is not supported. Use {CHANGES}"));
                    Enter::Cut
                }
            };
            over = if enter == Enter::Cells { 0.45 } else { 0.5 };
            let mut place = vec![];
            let percent = |x: &str| x.trim_matches(['"', '\'']).strip_suffix('%').and_then(|n| n.parse::<f64>().ok());
            for x in p {
                match x {
                    "left" => way = (-1.0, 0.0),
                    "right" => way = (1.0, 0.0),
                    "up" => way = (0.0, -1.0),
                    "down" => way = (0.0, 1.0),
                    x if x.ends_with('s') && seconds(x).is_ok() => over = seconds(x).unwrap_or(0.5),
                    x if percent(x).is_some() => place.extend(percent(x)),
                    x if enter != Enter::Flash && (x.starts_with('#') || x.starts_with('.')) => from = Some(x.to_string()),
                    x => match style::color(x) {
                        Ok(c) if enter == Enter::Flash => tint = Some(c),
                        _ => l.fail("attribute", &name, format!("enter=\"{v}\": \"{x}\" is not understood. After the name come a time like 0.5s, a direction (left, right, up, down), a place (#id, or 50% 30% as in open 50% 30% 0.5s) for open, close and zoom, or a colour for flash")),
                    },
                }
            }
            if place.len() == 2 {
                spot = Some((l.w * place[0] / 100.0, l.h * place[1] / 100.0));
            }
            if matches!(enter, Enter::Grow | Enter::Into | Enter::Cells) && from.is_none() {
                l.fail("attribute", &name, format!("enter=\"{v}\" needs the element it starts from or ends in: enter=\"grow #button\" lets this scene grow out of a button of the scene before, enter=\"into #card\" shrinks the scene before into a card of this one, enter=\"cells #ball\" lets this scene eat outwards from a ball of the scene before in blocks"));
            }
            let before = scenes.last().map_or(0.0, |s| s.dur);
            if enter == Enter::Cut || i == 0 {
                (enter, over) = (Enter::Cut, 0.0);
            } else if over > dur.min(before) / 2.0 {
                l.fail("attribute", &name, "the scene change is longer than half of a scene beside it");
                over = dur.min(before) / 2.0;
            }
        }
        let mut out_of = from.clone().filter(|_| matches!(enter, Enter::Grow | Enter::Into | Enter::Cells));
        if let Some(i) = scenes.last().and_then(|s: &Scene| s.leaves) {
            if e.value().attr("enter").is_none() {
                let before = scenes.last_mut().map_or(0.0, |s| s.dur);
                (enter, over) = (Enter::Grow, 0.7f64.min(before / 2.0).min(dur / 2.0));
                if let Some(s) = scenes.last_mut() {
                    s.dur += over;
                }
                l.total += over;
                out_of = Some(format!("{i}"));
            }
        }
        l.scene = (l.total - over, dur);
        l.called = name.clone();
        formula::HEARD.set(Some((l.scene.0, heard.clone())));
        spoken.extend(cut_said.into_iter().map(|w| (w.0, w.1 + l.scene.0, w.2 + l.scene.0)));
        for (from, s) in &turns {
            let start = l.scene.0 + from;
            spoken.extend(s.words.iter().map(|w| (w.0.clone(), w.1 + start, w.2 + start)));
            let tag = std::fs::read(&s.wav).map_or(0, |b| hash(&b));
            l.cues.push(Cue { source: Source::File(s.wav.clone(), tag), start, end: start + s.length, skip: 0.0, volume: 1.0, fade: (0.0, 0.0), speech: true, repeat: false, round: None, cuts: vec![], pace: None, under: None, from: Default::default() });
        }
        for c in e.child_elements().filter(|c| matches!(c.value().name(), "audio" | "sound")) {
            l.here = scenes.len();
            l.hear(c, l.scene.0, l.scene.0 + dur);
        }
        if mouth > dur + 0.05 {
            l.fail("voice", &name, format!("the voice lasts {mouth:.1} s but the scene only {dur:.1} s. Use duration=\"voice\", or say less"));
        }
        (l.nodes, l.ids, l.tree) = (vec![], vec![], TaffyTree::new());
        l.named.clear();
        l.wrapped.clear();
        l.flights.clear();
        l.wishes.clear();
        l.count = scenes.len();
        l.texts.clear();
        l.changes.clear();
        l.past.clear();
        formula::CLOCK.set((fps as f64, l.scene.0));
        l.tree.disable_rounding();
        HERE.set(scenes.len());
        l.gone = l.arrivals(clean, e);
        let Some(top) = l.add(e, &base, None, name.clone()) else { continue };
        if l.nodes[top].style.fills.is_empty() {
            l.nodes[top].style.fills = ground.clone();
        }
        if let Some(who) = l.changes.iter().map(|c| &l.nodes[c.1]).find(|n| told && n.moves.iter().any(|m| m.frames.0.iter().any(|f| f.size != [None; 2]))).map(|n| n.label.clone()) {
            l.fail("story", "<story>", format!("@keyframes change the width or height of {who} while the story of this scene runs, and a scene is laid out by one of them. Grow it with scaleX or scaleY and transform-origin, or give it its own scene"));
            l.changes.clear();
        }
        if let Some(who) = l.changes.first().filter(|_| told).map(|c| l.nodes[c.1].label.clone()) {
            l.fail("story", "<story>", format!("a script changes the words, the size or the place of {who} while the story of this scene runs, and a scene is laid out by one of them. Let the story do it (count #n, add #x, mark #x name), move it with transform or inside an <svg>, or give the script its own scene"));
            l.changes.clear();
        }
        l.settle(top)?;
        let given = dur;
        let (mut story, mut leaves, mut goes, mut turns) = (vec![], None, vec![], vec![]);
        l.fly();
        if told {
            let first = if i == 0 { 0.3 } else { over * 0.8 + 0.1 };
            if let Some(p) = l.play(clean, e, &base, first, (!by_story).then_some(dur)) {
                (story, leaves, goes, turns) = (p.told, p.next, p.looks, p.turns);
                if by_story {
                    dur = p.end;
                }
            } else if by_story {
                dur = 3.0;
            }
        }
        l.gone.clear();
        let start = l.total - over;
        l.total = start + dur;
        let wishes = std::mem::take(&mut l.wishes);
        let kinds = crate::kinds::all(e);
        match kinds.and_then(|k| crate::memo::beside(l.dir, || crate::physics::flat(&mut l.nodes, wishes, &|k| e.value().attr(k).map(str::to_string), (w as f64, h as f64), dur, &k))) {
            Ok(told) => l.told(scenes.len(), &name, told),
            Err(m) => l.fail("physics", &name, m),
        }
        let (drift, mut looks) = l.camera(e, &name, dur);
        looks.extend(goes);
        looks.sort_by(|a, b| a.at.total_cmp(&b.at));
        let boards = l.nodes.iter().filter(|n| n.board).map(|n| n.rect).reduce(|a, b| a.union(b));
        let canvas = boards.map(|r| r.union(Rect::new(0.0, 0.0, l.w, l.h)));
        if given != dur {
            l.cues.iter_mut().filter(|c| (c.end - start - given).abs() < 1e-6).for_each(|c| c.end = start + dur);
        }
        let marks = crate::marks::read(&mut l, e, &name, dur);
        let steam = crate::vapor::read(&mut l, e, &name);
        let here: Vec<(String, Rect)> = l.named.iter().map(|n| (n.0.clone(), l.nodes[n.1].rect)).collect();
        if let Some(f) = from {
            match l.before.iter().chain(&here).find(|n| n.0 == f) {
                Some(n) => spot = Some((n.1.center().x, n.1.center().y)),
                None if out_of.is_some() => {}
                None => l.fail("attribute", &name, format!("enter: \"{f}\" is not an element of this scene or the one before")),
            }
        }
        l.before = here;
        scenes.push(Scene { id: name, start, dur, enter, over, nodes: std::mem::take(&mut l.nodes), drift, looks, way, spot, tint, named: std::mem::take(&mut l.named), canvas, story, leaves, out_of, rush: (0.0, 0.0), turns, frame: None, marks, steam });
    }
    if scenes.is_empty() {
        return Err(NO_SCENE.into());
    }
    for e in root.child_elements() {
        match e.value().name() {
            "audio" | "sound" => l.hear(e, 0.0, l.total),
            "voice" => l.fail("voice", "film", "a <voice> must sit inside the <scene> where it is heard"),
            _ => {}
        }
    }
    if back > 0.0 {
        sound::join(&mut l.cues, l.total);
    }
    formula::HEARD.set(None);
    if !draft && std::sync::Arc::strong_count(&heard) > 1 {
        match sound::bands(&l.cues, l.total, &cache) {
            Ok(v) => drop(heard.set(v)),
            Err(m) => l.problems.push(Problem { error: true, code: "sound", text: format!("loud(), bass(), mid() and high() need the sound of the film: {m}"), place: "film".into(), time: None }),
        }
    }
    crate::pulse::GRID.set(None);
    let mut songs = l.songs(root, 0.0, l.total);
    let mut opens = 0.0;
    for (i, e) in root.child_elements().filter(|e| e.value().name() == "scene").enumerate() {
        if let Some(s) = scenes.get(i) {
            opens = s.start;
        }
        songs.extend(l.songs(e, opens, opens + scenes.get(i).map_or(0.0, |s| s.dur)));
    }
    let mut film = Film { loud, songs, w: w as u16, h: h as u16, fps, dur: l.total, back: 0.0, scenes, cues: l.cues, said: spoken, captioned: std::mem::take(&mut l.captioned), grain, shutter, clear, notes: vec![], moments: crate::cause::moments(&l.falls), falls: std::mem::take(&mut l.falls), causes: vec![], pledges: vec![], credits: std::mem::take(&mut l.credits), retired: None, lang: root.value().attr("lang").unwrap_or("").to_string(), name: None, posts };
    if !draft {
        let dir = path.parent().unwrap_or(Path::new(""));
        film.credits.extend(crate::objects::owed(dir, &src));
        film.credits.extend(crate::music::owed(dir, &src));
        film.retired = crate::objects::kept_on(&src);
    }
    if alive {
        crate::alive::push(&mut film);
    }
    for i in 0..film.scenes.len() {
        for (a, b, at, time) in film.scenes[i].turns.clone() {
            if let Some((off, speed)) = crate::carry::slip(&film, i, (a, b), at, time) {
                film.scenes[i].nodes[b].moves.push(story::slipped(at, time, off, speed));
            }
        }
    }
    let mut later = vec![];
    for i in 1..film.scenes.len() {
        let s = &film.scenes[i];
        let Some(name) = s.out_of.clone() else { continue };
        let grow = s.enter != Enter::Into;
        let (k, t) = if grow { (i - 1, s.start - 0.5 / fps as f64) } else { (i, s.start + s.over + 0.01) };
        let node = name.parse::<usize>().ok().or_else(|| film.scenes[k].named.iter().find(|n| n.0 == name).map(|n| n.1));
        let shot = crate::draw::shot(&film, t);
        let found = node.and_then(|n| shot.facts.iter().find(|f| (f.scene, f.node) == (k, n) && f.opacity > 0.05).map(|f| (n, f)));
        let Some((n, f)) = found else {
            later.push(i);
            continue;
        };
        let style = &film.scenes[k].nodes[n].style;
        let style = film.scenes[k].nodes[n].track.as_ref().map_or(style.clone(), |x| x.at(t - film.scenes[k].start).style);
        let color = style.fills.iter().find_map(|f| if let crate::style::Fill::Solid(c) = f { Some(*c) } else { None });
        let rect = if color.is_none() { f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect) } else { f.rect };
        let round = style.radius[0].of(f.rect.width() / f.scale.max(0.01)).min(f.rect.width().min(f.rect.height()) / f.scale.max(0.01) / 2.0) * f.scale;
        let round = if color.is_none() && round <= 0.0 { rect.width().min(rect.height()) * 0.16 } else { round };
        film.scenes[i].frame = Some((rect, round, color));
        film.scenes[i].rush = if grow { crate::carry::speed_of(&film, i, n) } else { (0.0, 0.0) };
    }
    crate::memo::beside(l.dir, || crate::clear::finish(&mut film, &cache, raw));
    crate::carry::join(&mut film, &cache, &mut l.problems);
    for i in later {
        let (name, grow) = (film.scenes[i].out_of.clone().unwrap_or_default(), film.scenes[i].enter != Enter::Into);
        match crate::carry::stage(&film, i, &name, grow) {
            Some((r, v)) => {
                film.scenes[i].frame = Some((r, r.width().min(r.height()) * 0.16, None));
                film.scenes[i].rush = if grow { v } else { (0.0, 0.0) };
            }
            None if !name.starts_with(char::is_numeric) && !film.scenes[i - grow as usize].named.iter().any(|n| n.0 == name) && crate::carry::stage_name(&film, i - grow as usize, &name).is_none() => l.problems.push(Problem { error: true, code: "attribute", text: format!("enter: \"{name}\" is not an element of this scene or the one before"), place: film.scenes[i].id.clone(), time: None }),
            None => l.problems.push(Problem { error: true, code: "attribute", text: format!("\"{name}\" is not on screen when this scene begins, so the picture can't grow out of it or shrink into it"), place: film.scenes[i].id.clone(), time: None }),
        }
    }
    if !draft {
        crate::carry::judge(&film, &mut l.problems);
        crate::midway::judge(&film, &mut l.problems);
    }
    if l.auto.0 && !draft {
        crate::tell::ENTERS.with_borrow_mut(|e| e.clear());
        crate::tell::note(&film);
        let mut found = crate::tell::ENTERS.with_borrow_mut(std::mem::take);
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut taken: Vec<f64> = film.cues.iter().filter(|c| matches!(c.source, Source::Effect(_))).map(|c| c.start).collect();
        for (from, to, kind) in found {
            let (name, volume, at) = match kind {
                1 if to - from >= 0.12 => ("whoosh", 0.22, from),
                1 => ("pop", 0.28, from),
                2 => ("pop", 0.3, from),
                3 => ("tick", 0.2, from),
                _ => continue,
            };
            if taken.iter().all(|t| (t - at).abs() >= 0.4) {
                taken.push(at);
                let k = film.scenes.iter().rposition(|s| s.start <= at + 1e-6).unwrap_or(0);
                film.cues.push(Cue { source: Source::Effect(name.into()), start: at, end: at + 2.0, skip: 0.0, volume, fade: (0.0, 0.0), speech: false, repeat: false, round: None, cuts: vec![], pace: None, under: None, from: sound::Written { before: format!("In scene {} add: ", film.scenes[k].id), text: format!("<sound name=\"{name}\" start=\"{}s\"/>", tidy(at - film.scenes[k].start)), gain: volume } });
            }
        }
    }
    let later = std::mem::take(&mut l.later);
    if !draft {
        let given = VALUES.read().map_err(|_| "values")?.clone();
        for (text, place, error) in crate::truth::wrong(root, &given) {
            l.problems.push(Problem { error, code: if error { "value" } else { "no-effect" }, text, place, time: None });
        }
        l.problems.extend(pills(&film));
        l.problems.extend(mirrored(&film));
        crate::marks::finish(&mut film, &mut l.problems, &later);
    }
    for (error, place, text) in crate::cues::finish(&mut film, std::mem::take(&mut l.waits)) {
        l.problems.push(Problem { error, code: if error { "sound" } else { "sound-words" }, text, place, time: None });
    }
    sound::ease(&mut film.cues, film.dur);
    if film.back > 0.0 {
        film.cues.iter_mut().filter(|c| matches!(c.source, Source::Made(_)) && c.end >= film.dur - 0.02).for_each(|c| c.fade.1 = 0.0);
    }
    sound::tune(&mut film.cues, &cache);
    film.back = if back > 0.0 { back.max(2.0 / fps as f64).min(film.dur / 2.0) } else { 0.0 };
    if l.problems.iter().any(|p| p.code == "voice-away") {
        guessed(&mut l.problems);
    }
    if l.problems.iter().all(|p| !p.error) {
        film.notes = std::mem::take(&mut l.problems);
        film.notes.extend(boxed(l.boxes));
    }
    Ok((film, l.problems))
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local!(static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    #[derive(Clone, Copy, Eq)]
    struct Counted(usize);

    impl PartialEq for Counted {
        fn eq(&self, other: &Self) -> bool {
            ASKED.set(ASKED.get() + 1);
            self.0 == other.0
        }
    }

    impl std::hash::Hash for Counted {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }

    fn searched(root: ElementRef, raw: &str) -> HashMap<ego_tree::NodeId, String> {
        let all: Vec<ElementRef> = root.descendants().filter_map(ElementRef::wrap).filter(|e| !SILENT.contains(&e.value().name())).collect();
        let mut many: HashMap<&str, usize> = HashMap::new();
        let mut alike: HashMap<(&str, &str), Vec<ego_tree::NodeId>> = HashMap::new();
        for e in &all {
            e.value().classes().for_each(|c| *many.entry(c).or_default() += 1);
            if e.value().id().is_none() {
                alike.entry((e.value().name(), e.value().attr("class").unwrap_or(""))).or_default().push(e.id());
            }
        }
        let tree = crate::tree::read(raw);
        let mut out = HashMap::new();
        for e in &all {
            let v = e.value();
            if v.id().is_some() || v.attr(crate::sides::MARK).is_some() || v.name() == "scene" || v.classes().any(|c| c.starts_with("pf-")) {
                continue;
            }
            if let Some(c) = v.classes().find(|c| many[c] == 1) {
                out.insert(e.id(), format!(".{c}"));
                continue;
            }
            let kind = (v.name(), v.attr("class").unwrap_or(""));
            let kin = &alike[&kind];
            let says = e.children().any(|c| c.value().as_text().is_some_and(|t| !t.trim().is_empty()));
            if says || kin.len() < 2 && v.classes().next().is_none() {
                continue;
            }
            let there: Vec<usize> = tree.tags.iter().filter(|t| t.name == kind.0 && t.get("id").is_none() && t.get("class").unwrap_or("") == kind.1).map(|t| t.open.start).collect();
            if let Some(k) = kin.iter().position(|i| *i == e.id()).filter(|_| there.len() == kin.len()) {
                out.insert(e.id(), format!("{} (line {})", bare(*e), raw[..there[k]].matches('\n').count() + 1));
            }
        }
        out
    }

    #[test]
    fn ten_times_the_shapes_are_ten_times_the_work_to_name() {
        let work = |n: usize| {
            let shapes: Vec<Option<Counted>> = (0..n).map(|i| Some(Counted(i % 3))).collect();
            let tags: Vec<(Option<Counted>, usize)> = (0..n).map(|i| (Some(Counted(i % 3)), i + 1)).collect();
            ASKED.set(0);
            assert!(lines(&shapes, &tags).iter().enumerate().all(|(i, l)| *l == Some(i + 1)));
            ASKED.get()
        };
        let (few, many) = (work(300), work(3000));
        assert!(many <= few * 12, "{few} comparisons for 300 shapes, {many} for 3000");
    }

    #[test]
    fn every_film_of_the_repository_keeps_the_names_of_its_shapes() {
        let mut films = vec![];
        let mut left = ["examples", "templates", "docs", "tests"].map(|d| Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).to_vec();
        while let Some(p) = left.pop() {
            if p.is_dir() {
                left.extend(std::fs::read_dir(p).unwrap().flatten().map(|f| f.path()));
            } else if p.extension().is_some_and(|e| e == "html") {
                films.push(p);
            }
        }
        let own = "<film><scene><svg><g class=\"a\"><circle/><circle/>\n<circle id=\"x\"/></g><g class=\"a\"><circle/></g><rect class=\"b c\"/><rect class=\"b c\"/>\n<rect class=\"d\"/><rect class=\"pf-e\"/><path/></svg><p>One</p><p>Two</p>\n<div></div><div></div></scene></film>".to_string();
        let texts = films.iter().filter_map(|f| Some((source(f, None).ok()?, f.parent()?.to_path_buf()))).chain([(own, PathBuf::from("."))]);
        let (mut seen, mut lined) = (0, 0);
        for (text, dir) in texts.filter(|t| t.0.contains("<film")) {
            let made = crate::script::expand(&text, &dir, &mut vec![]);
            for src in [text.as_str(), &made] {
                let dom = Html::parse_document(&close_tags(src));
                let Some(root) = dom.select(&Selector::parse("film").unwrap()).next() else { continue };
                let new = names(root, &text);
                assert!(new == searched(root, &text), "{}", text.chars().take(300).collect::<String>());
                seen += 1;
                lined += new.values().filter(|n| n.contains("(line ")).count();
            }
        }
        assert!(seen > 40 && lined > 100, "{seen} films, {lined} names with a line");
    }
}
