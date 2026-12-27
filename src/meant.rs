use std::{cell::RefCell, collections::{HashMap, HashSet}, sync::OnceLock};

const NOUNS: &str = include_str!("../assets/nouns.txt");
const MARK: &str = "data-stand-in";
const COUNTS: [&str; 24] = ["a", "an", "the", "one", "two", "three", "four", "five", "six", "ten", "many", "several", "some", "each", "every", "its", "their", "his", "her", "this", "another", "more", "our", "your"];
const ENDS: [&str; 70] = ["with", "on", "in", "of", "at", "to", "from", "by", "for", "into", "onto", "over", "under", "through", "across", "behind", "beside", "before", "after", "between", "against", "above", "below", "around", "along", "near", "next", "inside", "outside", "that", "which", "who", "where", "while", "when", "as", "is", "are", "was", "has", "have", "can", "will", "already", "slowly", "gently", "stand", "sit", "lie", "hang", "float", "roll", "fall", "drop", "slide", "rise", "turn", "spin", "swing", "fly", "move", "run", "drive", "hop", "appear", "grow", "land", "open", "and", "or"];
const PLAIN: [&str; 82] = ["small", "big", "large", "huge", "tiny", "little", "tall", "short", "long", "wide", "narrow", "thick", "thin", "round", "square", "flat", "old", "new", "red", "white", "black", "blue", "green", "yellow", "orange", "pink", "purple", "brown", "grey", "gray", "gold", "golden", "silver", "cream", "mint", "coral", "teal", "wooden", "iron", "brass", "metal", "steel", "copper", "glass", "paper", "clay", "stone", "leather", "plastic", "empty", "open", "closed", "full", "shiny", "bright", "dark", "light", "warm", "single", "simple", "plain", "heavy", "electric", "jointed", "folded", "striped", "clear", "soft", "low", "high", "young", "friendly", "cute", "classic", "modern", "vintage", "fresh", "hot", "cold", "wet", "good", "beautiful"];
const PART_OF: [&str; 19] = ["pair", "set", "row", "stack", "pile", "group", "line", "piece", "kind", "part", "half", "number", "couple", "handful", "queue", "lot", "field", "string", "bit"];
const AIR: [&str; 173] = ["camera", "light", "rain", "snow", "wind", "sun", "moon", "wave", "water", "sea", "sky", "sunlight", "sunrise", "sunset", "morning", "night", "evening", "day", "dawn", "dusk", "clearing", "hill", "street", "road", "room", "beach", "floor", "wall", "fog", "mist", "steam", "smoke", "shadow", "word", "text", "title", "headline", "label", "background", "frame", "scene", "particle", "gust", "crumb", "leaf", "leave", "petal", "star", "bubble", "spark", "confetti", "dust", "hand", "finger", "beam", "ripple", "burst", "pool", "glow", "silhouette", "view", "world", "city", "town", "village", "landscape", "valley", "garden", "park", "forest", "lawn", "counter", "desk", "surface", "ground", "stage", "studio", "kitchen", "spotlight", "ray", "colour", "color", "name", "logo", "brand", "close", "end", "ending", "number", "counter-top", "thing", "object", "product", "item", "shape", "form", "dot", "circle", "tile", "panel", "screen-shot", "soil", "sand", "stream", "drop", "sound", "music", "step", "piece", "side", "top", "bottom", "front", "back", "edge", "corner", "space", "place", "area", "crowd", "people", "customer", "breeze", "storm", "cloud", "horizon", "season", "summer", "winter", "spring", "autumn", "film", "clip", "shot", "movement", "reflection", "atmosphere", "outline", "band", "strand", "mound", "grid", "sheet", "thread", "bar", "marker", "path", "line", "badge", "mark", "tick", "arrow", "curve", "stripe", "swirl", "question", "price", "figure", "blob", "lump", "spot", "ice", "stretch", "rope", "gridline", "tape", "flag", "chart", "graph", "arc", "trail", "queue", "burst"];
const OWN_WAY: [&str; 20] = ["can", "speaker", "mountain", "peak", "summit", "bread", "glass", "bottle", "ring", "block", "cube", "box", "stack", "sphere", "tower", "shape", "chess", "piece", "fox", "bakery"];
const PAINT: [(&str, &str); 28] = [("ferry", "mk-s"), ("printing-press", "----"), ("bird-feeder", "m--"), ("bird", "---"), ("lighthouse", "---"), ("umbrella", "md-"), ("marble-run", "----"), ("boot", "----"), ("pottery-wheel", "---"), ("ice-lolly", "m--"), ("beanie", "m--"), ("yarn", "m--"), ("barber-pole", "---"), ("scissors", "m-"), ("bouquet", "----"), ("calendar", "md-"), ("t-shirt", "m--"), ("price-tag", "m---"), ("wrench", "m-"), ("menu-board", "---"), ("brick-oven", "---"), ("tooth", "--"), ("tap", "----"), ("paint-tin", "m--"), ("tyre", "--m"), ("diamond-ring", "--"), ("sewing-machine", "---m"), ("food-truck", "ms-")];
const DRIVES: [(&str, &str, &str, &str); 41] = [
    ("printing-press", "roller inks", "ink", "ramp(t, A, B)"),
    ("printing-press", "slides slide", "slide", "ramp(t, A, C)"),
    ("printing-press", "down presses pressed", "press", "ramp(t, A, C) - ramp(t, B - 0.4, B + 0.3)"),
    ("bird-feeder", "swings swing sways", "swing", "4*sin(t*1.7)"),
    ("bird-feeder", "dips tips lands land", "tip", "5*sin((t - A)*3.4)*max(0, 1 - max(0, t - A)/2.2)*(t > A)"),
    ("bird", "pecks peck eats", "peck", "max(0, sin((t - A)*8))*(t > A)*(t < A + 1.6)"),
    ("bird", "flies fly flaps", "flap", "0.5 + 0.5*sin(t*34)"),
    ("lighthouse", "shine shines beam lit glows", "light", "ramp(t, A, A + 0.8)"),
    ("lighthouse", "sweep sweeps sweeping turns", "sweep", "-60 + 34*t"),
    ("umbrella", "opens open", "open", "ramp(t, A, A + 0.3)"),
    ("umbrella", "closes folds", "open", "1 - ramp(t, A, A + 0.5)"),
    ("marble-run", "marble rolls drops roll", "roll", "line(t, max(0, A) - 0.2, max(4.4, B))"),
    ("pottery-wheel", "wheel spins turns spinning turning", "spin", "-240*t"),
    ("pottery-wheel", "rises grows shapes shaped", "shape", "ramp(t, A, B)"),
    ("ice-lolly", "drips drip melts", "drop", "line(t, A, A + 0.7)"),
    ("beanie", "pompom pom bobs wobbles", "bob", "7*sin(t*6)"),
    ("barber-pole", "spins turns stripes turning", "spin", "-120*t"),
    ("scissors", "snip snips cut cuts open", "open", "22 + 22*sin(t*7)"),
    ("calendar", "page pages flips flip turns", "flip", "ramp(t, A, C)"),
    ("price-tag", "swings swing sways", "swing", "9*sin(t*2.2)"),
    ("price-tag", "turns spins flips", "spin", "180*ramp(t, A, C)"),
    ("menu-board", "opens unfolds", "open", "ramp(t, A, C)"),
    ("brick-oven", "lights fire flames flame burns", "fire", "ramp(t, A - 0.6, A + 0.5)"),
    ("tooth", "sparkles sparkle shines glints", "sparkle", "max(0, sin((t - A)*4))*(t > A)"),
    ("tap", "runs water pours flows opens", "flow", "ramp(t, A, A + 0.6)"),
    ("tap", "drips drop drip", "drop", "t - floor(t)"),
    ("paint-tin", "handle lifts", "handle", "ramp(t, A, C)"),
    ("tyre", "rolls spins turns rolling", "spin", "-80*t"),
    ("diamond-ring", "sparkles glints shines sparkle", "sparkle", "max(0, sin((t - A)*4))*(t > A)"),
    ("sewing-machine", "stitches sews needle stitch runs", "stitch", "4*t"),
    ("food-truck", "awning opens open shutter", "open", "ramp(t, A, C)"),
    ("food-truck", "drives rolls arrives", "wheel", "-110*t"),
    ("espresso-machine", "pours run runs pour streams fill coffee", "pour", "ramp(t, A, B)"),
    ("washing-machine", "spins turns tumbles", "spin", "360*t"),
    ("washing-machine", "door opens", "open", "ramp(t, A, C)"),
    ("drone", "flies hovers rises takes", "spin", "1400*t"),
    ("watering-can", "pours waters tilts", "tilt", "ramp(t, A, C)"),
    ("blender", "blends spins mixes", "blend", "ramp(t, A, A + 0.4)"),
    ("globe", "turns spins", "spin", "30*t"),
    ("dog", "wags tail", "wag", "32*sin(t*13)"),
    ("piggy-bank", "coin coins", "coin", "ramp(t, A, C)"),
];

const UNDER: [&str; 8] = ["table", "desk", "shelf", "shelve", "sideboard", "floor", "counter", "wall"];

fn stands(all: &[String]) -> bool {
    let at = all.iter().position(|w| crate::stage::one(w) == "speaker");
    at.is_some_and(|i| crate::stage::known("speaker", all, i, false) == Some("loudspeaker"))
}

pub fn naming(text: &str) -> HashSet<String> {
    let low = text.to_lowercase();
    let boxed = stands(&split(&low));
    let mut out = HashSet::new();
    for clause in low.split(['.', ',', ';', ':', '!', '?', '(', ')', '"']) {
        let all = split(clause);
        for (i, w) in all.iter().enumerate() {
            let one = crate::stage::one(w);
            let tells = PLAIN.contains(&w.as_str()) && all.get(i + 1).is_some_and(|n| !ENDS.contains(&n.as_str()) && !ENDS.contains(&crate::stage::one(n).as_str()) && !crate::plot::deed(n) && !n.ends_with("ly"));
            if tells || UNDER.contains(&one.as_str()) || boxed && one == "speaker" {
                continue;
            }
            out.extend(w.split('-').map(str::to_string));
            out.insert(w.clone());
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Means {
    Same(&'static str),
    Like(&'static str, &'static str),
    Form(&'static str),
}

#[derive(Clone, Default)]
pub struct Main {
    pub word: String,
    pub id: String,
    pub ready: Option<&'static str>,
    like: Option<&'static str>,
    form: Option<&'static str>,
    listed: bool,
    solid: Option<&'static str>,
    said: Vec<String>,
    own: Option<(&'static crate::objects::Object, f32)>,
}

thread_local! {
    static BRIEF: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
    static MAIN: RefCell<Main> = RefCell::new(Main::default());
}

fn table() -> &'static HashMap<String, Means> {
    static ALL: OnceLock<HashMap<String, Means>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: HashMap<String, Means> = crate::things::solids().iter().map(|s| (s.name.to_string(), Means::Same(s.name))).collect();
        for l in NOUNS.lines() {
            let Some((head, rest)) = l.split_once(": ") else { continue };
            let (words, tells) = rest.split_once(" | ").unwrap_or((rest, ""));
            let what = match head.split_at(2) {
                ("= ", o) => Means::Same(o),
                ("~ ", o) => Means::Like(o, tells),
                ("# ", _) => Means::Form(l),
                _ => continue,
            };
            for w in words.split_whitespace() {
                out.entry(w.to_string()).or_insert(what);
            }
        }
        out
    })
}

fn find(phrase: &str) -> Option<Means> {
    let all = table();
    let less = |s: &str| phrase.strip_suffix(s).and_then(|p| all.get(p)).copied();
    all.get(phrase).copied().or_else(|| less("s")).or_else(|| less("es")).or_else(|| phrase.strip_suffix("ves").and_then(|p| all.get(&format!("{p}f")).or(all.get(&format!("{p}fe")))).copied()).or_else(|| phrase.strip_suffix("ies").and_then(|p| all.get(&format!("{p}y"))).copied())
}

fn sense(word: &str) -> Option<Means> {
    let word = crate::stage::one(word);
    BRIEF.with_borrow(|brief| {
        if word == "board" && brief.iter().any(|b| b == "chess") {
            return None;
        }
        NOUNS.lines().filter_map(|l| l.strip_prefix("? ")).find_map(|l| {
            let (w, rest) = l.split_once(": ")?;
            let (when, then) = rest.split_once(" = ")?;
            (w == word && when.split(' ').any(|c| brief.iter().any(|b| b == c))).then(|| match then.strip_prefix('#') {
                Some(form) => NOUNS.lines().find(|l| l.strip_prefix("# ").is_some_and(|l| l.split(' ').next() == Some(form))).map(Means::Form),
                None => table().get(then).copied(),
            })?
        })
    })
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }
}

fn silent(word: &str) -> bool {
    let word = crate::stage::one(word);
    BRIEF.with_borrow(|brief| NOUNS.lines().filter_map(|l| l.strip_prefix("- ")?.split_once(": ")).any(|(w, when)| w == word && when.split(' ').any(|c| c == "*" || brief.iter().any(|b| b == c))))
}

fn last(words: &[String]) -> Option<Means> {
    let long = (2..=4.min(words.len())).rev().find_map(|n| find(&words[words.len() - n..].join("-")));
    let one = words.last()?;
    long.or_else(|| sense(one)).or_else(|| find(one).filter(|_| !silent(one)))
}

fn split(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

pub fn known(w: &str, all: &[String], i: usize) -> Option<Option<&'static str>> {
    if all.get(i + 1).is_some_and(|n| find(&format!("{}-{n}", all[i])).is_some()) {
        return Some(None);
    }
    let long = (2..=4.min(i + 1)).rev().find_map(|n| find(&all[i + 1 - n..=i].join("-")));
    let whose = |m: Means| match m {
        Means::Same(k) => Some(k),
        Means::Like(k, _) => MAIN.with_borrow(|m| m.ready == Some(k) && m.like.is_some()).then_some(k),
        Means::Form(_) => None,
    };
    if let Some(m) = long.or_else(|| sense(w)) {
        return Some(whose(m));
    }
    silent(w).then(|| find(w).and_then(whose).filter(|k| is(k)))
}

pub fn alone(w: &str, all: &[String], i: usize) -> Option<&'static str> {
    if all.get(i + 1).is_some_and(|n| find(n).is_some()) {
        return None;
    }
    match find(w)? {
        Means::Same(k) => Some(k),
        Means::Like(k, _) => MAIN.with_borrow(|m| m.ready == Some(k) && m.like.is_some()).then_some(k),
        Means::Form(_) => None,
    }
}

pub fn a_can(text: &str) -> bool {
    let all = split(text);
    all.iter().enumerate().any(|(i, w)| (w == "can" || w == "cans") && i > 0 && (COUNTS.contains(&all[i - 1].as_str()) || PLAIN.contains(&all[i - 1].as_str()) || ["drinks", "drink", "soda", "beer", "cola", "aluminium", "aluminum", "tin"].contains(&all[i - 1].as_str())))
}

fn phrase(sentence: &str) -> Option<Vec<String>> {
    let text: String = sentence.to_lowercase().chars().map(|c| if ",;:()".contains(c) { " | ".to_string() } else if c.is_alphanumeric() || c == '-' { c.to_string() } else { " ".into() }).collect();
    let mut all: Vec<&str> = text.split_whitespace().collect();
    if ["it", "they", "he", "she", "you", "we", "then", "as"].contains(all.first()?) {
        return None;
    }
    if ["on", "in", "at", "under", "inside", "outside", "from", "behind", "over", "when", "as", "above"].contains(all.first()?) {
        let cut = all.iter().position(|w| *w == "|")?;
        all.drain(..=cut);
        if ["its", "their", "his", "her", "which", "while", "where", "with", "and"].contains(all.first()?) {
            return None;
        }
    }
    let first = *all.first()?;
    let counted = COUNTS.contains(&first);
    let single = ["a", "an", "one", "the", "every", "each", "its", "this", "another"].contains(&first);
    let mut out: Vec<String> = vec![];
    let real = |out: &[String]| out.last().is_some_and(|w| !PLAIN.contains(&w.as_str()) && (find(w).is_some() || !w.ends_with("ed") && !w.contains('-')));
    let mut it = all.iter().skip(counted as usize).peekable();
    while let Some(w) = it.next() {
        if *w == "of" && out.last().is_some_and(|l| PART_OF.contains(&crate::stage::one(l).as_str())) {
            out.clear();
            if it.peek().is_some_and(|n| COUNTS.contains(n)) {
                it.next();
            }
            continue;
        }
        if *w == "and" && !out.is_empty() && !real(&out) {
            continue;
        }
        if *w == "|" && !out.is_empty() && !real(&out) && out.last().is_none_or(|l| l != "glass") {
            continue;
        }
        let verb = single && real(&out) && w.ends_with('s') && !w.ends_with("ss") && w.len() > 2 && find(&format!("{}-{w}", out.last().map_or("", |l| l))).is_none() && *w != "s";
        let doing = real(&out) && w.ends_with("ing") && find(w).is_none();
        if *w == "|" || (ENDS.contains(w) && (!out.is_empty() && real(&out) || !PLAIN.contains(w))) || verb || doing || (w.ends_with("ly") || w.ends_with("ed") || *w == "drawn") && real(&out) && find(w).is_none() && find(&format!("{}-{w}", out.last().map_or("", |l| l))).is_none() {
            break;
        }
        out.push(w.to_string());
        if out.len() > 7 {
            break;
        }
    }
    (counted || !out.is_empty()).then_some(out).filter(|o| !o.is_empty())
}

fn hold(word: &[String], m: Means) -> Main {
    let n = (2..=4.min(word.len())).rev().find(|n| find(&word[word.len() - n..].join("-")).is_some()).unwrap_or(1);
    let name = word[word.len() - n..].join(" ");
    let mut out = Main { id: name.replace(' ', "-"), word: name.replace(" s ", "'s "), listed: true, said: word[..word.len() - n].to_vec(), ..Main::default() };
    match m {
        Means::Same(k) => out.ready = Some(k),
        Means::Like(k, tells) => (out.ready, out.like) = (Some(k), Some(tells)),
        Means::Form(l) => out.form = Some(l),
    }
    out
}

pub fn main(part: &str, seen: &str) -> Main {
    let all = split(part);
    BRIEF.set(all);
    MAIN.set(Main::default());
    let out = choose(part, seen);
    MAIN.set(out.clone());
    out
}

fn choose(part: &str, seen: &str) -> Main {
    let none = Main::default();
    if [".glb", ".gltf"].iter().any(|m| part.contains(m)) {
        return none;
    }
    let text = seen.trim_start_matches(['-', ' ']);
    let text = text.split_once(":**").map_or(text, |b| b.1).trim();
    let heading = part.lines().find(|l| l.starts_with("## ")).unwrap_or("");
    let purpose = part.lines().find(|l| l.to_lowercase().contains("purpose")).unwrap_or("");
    let purpose = purpose.split_once(":**").map_or("", |p| p.1).trim();
    let titles: Vec<Vec<String>> = [heading.split_once('(').and_then(|h| h.1.split_once(')')).map(|h| h.0), Some(purpose)].into_iter().flatten().filter_map(phrase).collect();
    let all = split(text);
    let shown = |w: &str| all.iter().any(|a| crate::stage::one(a) == crate::stage::one(w));
    let ours = |w: &[String]| w.last().is_some_and(|w| OWN_WAY.contains(&crate::stage::one(w).as_str())) && (w.len() < 2 || find(&w[w.len() - 2..].join("-")).is_none());
    for t in &titles {
        if ours(t) {
            return none;
        }
        if let Some(m) = last(t).filter(|m| t.last().is_some_and(|w| shown(w)) && !matches!(m, Means::Form(l) if l.starts_with("# person"))) {
            return hold(t, m);
        }
    }
    for (at, s) in text.split(". ").enumerate() {
        let Some(p) = phrase(s) else { continue };
        let whole = p.len() > 1 && ["face", "head", "shape", "outline", "icon"].contains(&p[p.len() - 1].as_str());
        let p = if whole { p[..p.len() - 1].to_vec() } else { p };
        let word = crate::stage::one(&p[p.len() - 1]);
        if word == "camera" || AIR.contains(&word.as_str()) && last(&p).is_none_or(|m| !matches!(m, Means::Same(_))) {
            continue;
        }
        if ours(&p) {
            return none;
        }
        if let Some(m) = last(&p).or_else(|| find(&word).filter(|_| silent(&word))) {
            return hold(&p, m);
        }
        let counted = split(s).first().is_some_and(|w| COUNTS.contains(&w.as_str()));
        if counted && crate::stage::known(&word, &p, p.len() - 1, all.iter().any(|w| ["chess", "queen", "bishop", "rook", "pawn"].contains(&w.as_str()))).is_some() {
            return none;
        }
        if !counted || PLAIN.contains(&word.as_str()) || p.len() > 5 || word.chars().any(|c| c.is_ascii_digit()) || p[p.len() - 1] != word || at > 1 {
            continue;
        }
        let body = &p[p.iter().rposition(|w| PLAIN.contains(&w.as_str()) || COUNTS.contains(&w.as_str())).map_or(0, |i| i + 1).max(p.len().saturating_sub(2))..];
        return Main { word: body.join(" "), id: body.join("-"), said: p.clone(), ..Main::default() };
    }
    none
}

fn shade(a: &str, b: &str, k: f64) -> String {
    let v = |h: &str, i: usize| h.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(128) as f64;
    [0, 2, 4].map(|i| format!("{:02x}", (v(a, i) + (v(b, i) - v(a, i)) * k).round() as u8)).concat()
}

struct Piece(&'static str, &'static str, [f64; 3], [f64; 3], [f64; 3], u8);

fn pieces(form: &str) -> Vec<Piece> {
    let o = [0.0; 3];
    let lie = [0.0, 0.0, 90.0];
    let four = |name: &'static str, shape: &'static str, s: [f64; 3], x: f64, y: f64, z: f64, t: [f64; 3], tone: u8| [(x, z), (x, -z), (-x, z), (-x, -z)].map(|(x, z)| Piece(name, shape, s, [x, y, z], t, tone)).into_iter().collect::<Vec<_>>();
    let mut out = match form {
        "wheels" => [vec![Piece("body", "box", [0.94, 0.36, 0.8], [0.0, 0.46, 0.0], o, 0), Piece("cab", "box", [0.42, 0.38, 0.7], [-0.12, 0.81, 0.0], o, 0)], four("wheel", "wheel", [0.42, 0.42, 0.14], 0.3, 0.21, 0.43, [90.0, 0.0, 0.0], 1)].concat_all(),
        "hull" => vec![Piece("hull", "lying", [1.0, 0.72, 1.0], [0.0, 0.36, 0.0], lie, 0), Piece("seat", "box", [0.34, 0.12, 0.5], [0.0, 0.7, 0.0], o, 1)],
        "wings" => vec![Piece("body", "lying", [1.0, 0.5, 0.18], [0.0, 0.4, 0.0], lie, 0), Piece("wings", "box", [0.26, 0.05, 1.0], [0.04, 0.6, 0.0], o, 1), Piece("tail", "box", [0.14, 0.5, 0.03], [-0.42, 0.75, 0.0], o, 1)],
        "cross" => vec![Piece("deck", "box", [1.0, 0.08, 0.9], [0.0, 0.42, 0.0], o, 0), Piece("pier", "box", [0.07, 1.0, 0.8], [-0.24, 0.5, 0.0], o, 1), Piece("pier", "box", [0.07, 1.0, 0.8], [0.24, 0.5, 0.0], o, 1)],
        "tall" => vec![Piece("foot", "box", [0.8, 0.06, 0.8], [0.0, 0.03, 0.0], o, 1), Piece("mast", "box", [0.3, 0.86, 0.3], [0.0, 0.46, 0.0], o, 0), Piece("head", "box", [1.0, 0.12, 0.4], [0.0, 0.94, 0.0], o, 1)],
        "house" => vec![Piece("walls", "box", [0.86, 0.6, 0.86], [0.0, 0.3, 0.0], o, 0), Piece("roof", "wedge", [1.0, 0.4, 1.0], [0.0, 0.8, 0.0], o, 1), Piece("door", "box", [0.2, 0.3, 0.02], [0.0, 0.15, 0.435], o, 1)],
        "layers" => vec![Piece("foot", "box", [0.9, 0.06, 0.9], [0.0, 0.03, 0.0], o, 1), Piece("layer", "box", [0.9, 0.27, 0.9], [0.0, 0.2, 0.0], o, 0), Piece("layer", "box", [0.86, 0.27, 0.86], [0.0, 0.48, 0.0], o, 0), Piece("layer", "box", [0.82, 0.27, 0.82], [0.0, 0.76, 0.0], o, 0), Piece("lid", "box", [1.0, 0.09, 1.0], [0.0, 0.95, 0.0], o, 1), Piece("opening", "box", [0.4, 0.05, 0.02], [0.0, 0.1, 0.45], o, 1)],
        "machine" => vec![Piece("case", "box", [1.0, 0.96, 0.92], [0.0, 0.52, 0.0], o, 0), Piece("front", "box", [0.7, 0.5, 0.03], [0.0, 0.4, 0.47], o, 1), Piece("knob", "wheel", [0.12, 0.12, 0.06], [0.3, 0.84, 0.48], [90.0, 0.0, 0.0], 1)],
        "round" => vec![Piece("body", "cylinder", [0.94, 0.94, 0.94], [0.0, 0.47, 0.0], o, 0), Piece("rim", "cylinder", [1.0, 0.08, 1.0], [0.0, 0.96, 0.0], o, 1)],
        "ball" => vec![Piece("body", "sphere", [1.0; 3], [0.0, 0.5, 0.0], o, 0)],
        "long" => vec![Piece("body", "lying", [1.0; 3], [0.0, 0.5, 0.0], lie, 0)],
        "tool" => vec![Piece("handle", "capsule", [0.24, 0.8, 0.5], [0.0, 0.4, 0.0], o, 1), Piece("head", "box", [1.0, 0.26, 1.0], [0.0, 0.87, 0.0], o, 0)],
        "four" => [vec![Piece("body", "lying", [0.74, 0.4, 0.8], [-0.04, 0.56, 0.0], lie, 0), Piece("head", "sphere", [0.26, 0.36, 0.6], [0.37, 0.82, 0.0], o, 0), Piece("tail", "capsule", [0.06, 0.4, 0.12], [-0.44, 0.62, 0.0], [0.0, 0.0, 30.0], 1)], four("leg", "capsule", [0.1, 0.48, 0.24], 0.24, 0.24, 0.24, o, 1)].concat_all(),
        "swim" => vec![Piece("body", "sphere", [0.8, 0.8, 1.0], [0.08, 0.5, 0.0], o, 0), Piece("tail", "box", [0.2, 0.8, 0.08], [-0.4, 0.5, 0.0], o, 1), Piece("fin", "box", [0.2, 0.3, 0.08], [0.05, 0.9, 0.0], [0.0, 0.0, 20.0], 1)],
        "wings-small" => vec![Piece("body", "sphere", [0.7, 0.6, 0.4], [-0.05, 0.42, 0.0], o, 0), Piece("head", "sphere", [0.32, 0.4, 0.34], [0.32, 0.66, 0.0], o, 0), Piece("wing", "sphere", [0.4, 0.06, 0.6], [-0.08, 0.72, 0.32], [-28.0, 0.0, 0.0], 1), Piece("wing", "sphere", [0.4, 0.06, 0.6], [-0.08, 0.72, -0.32], [28.0, 0.0, 0.0], 1)],
        "person" => vec![Piece("head", "sphere", [0.4, 0.17, 0.6], [0.0, 0.9, 0.0], o, 0), Piece("chest", "capsule", [0.56, 0.42, 0.7], [0.0, 0.6, 0.0], o, 1), Piece("arm", "capsule", [0.16, 0.4, 0.26], [-0.38, 0.6, 0.0], [0.0, 0.0, -10.0], 1), Piece("arm", "capsule", [0.16, 0.4, 0.26], [0.38, 0.6, 0.0], [0.0, 0.0, 10.0], 1), Piece("leg", "capsule", [0.22, 0.46, 0.36], [-0.14, 0.23, 0.0], o, 0), Piece("leg", "capsule", [0.22, 0.46, 0.36], [0.14, 0.23, 0.0], o, 0)],
        "cloth" => vec![Piece("cloth", "box", [0.62, 1.0, 0.6], [0.0, 0.5, 0.0], o, 0), Piece("side", "box", [0.24, 0.46, 0.5], [-0.38, 0.74, 0.0], [0.0, 0.0, -24.0], 1), Piece("side", "box", [0.24, 0.46, 0.5], [0.38, 0.74, 0.0], [0.0, 0.0, 24.0], 1)],
        "sheet" => vec![Piece("face", "box", [1.0, 0.94, 0.5], [0.0, 0.53, 0.0], o, 0), Piece("foot", "box", [0.5, 0.06, 3.0], [0.0, 0.03, 0.0], o, 1)],
        "seat" => [vec![Piece("seat", "box", [0.8, 0.12, 0.8], [0.0, 0.45, 0.0], o, 0), Piece("back", "box", [0.8, 0.5, 0.1], [0.0, 0.75, -0.36], o, 0)], four("leg", "box", [0.08, 0.42, 0.08], 0.34, 0.21, 0.32, o, 1)].concat_all(),
        "table" => [vec![Piece("top", "box", [1.0, 0.12, 1.0], [0.0, 0.94, 0.0], o, 0)], four("leg", "box", [0.07, 0.9, 0.1], 0.42, 0.45, 0.4, o, 1)].concat_all(),
        "bottle" => vec![Piece("body", "cylinder", [1.0, 0.68, 1.0], [0.0, 0.34, 0.0], o, 0), Piece("neck", "cylinder", [0.5, 0.2, 0.5], [0.0, 0.78, 0.0], o, 0), Piece("cap", "cylinder", [0.6, 0.12, 0.6], [0.0, 0.94, 0.0], o, 1)],
        "ring" => vec![Piece("ring", "hoop", [1.0, 1.0, 1.0], [0.0, 0.5, 0.0], [90.0, 0.0, 0.0], 0)],
        "food" => vec![Piece("plate", "cylinder", [1.0, 0.12, 1.0], [0.0, 0.06, 0.0], o, 1), Piece("food", "sphere", [0.74, 0.9, 0.74], [0.0, 0.45, 0.0], o, 0)],
        _ => vec![Piece("body", "box", [1.0, 0.8, 1.0], [0.0, 0.4, 0.0], o, 0), Piece("lid", "box", [1.0, 0.2, 1.0], [0.0, 0.9, 0.0], o, 1)],
    };
    for i in 0..out.len() {
        out[i].5 &= 1;
    }
    out
}

trait Joined {
    fn concat_all(self) -> Vec<Piece>;
}

impl Joined for [Vec<Piece>; 2] {
    fn concat_all(self) -> Vec<Piece> {
        self.into_iter().flatten().collect()
    }
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

pub fn opened(said: &str, line: &str) -> String {
    let at = said.find('\n').map_or(said.len(), |i| i + 1);
    format!("{}  {line}\n{}", &said[..at], &said[at..])
}

impl Main {
    fn shape(&self) -> (&'static str, [f64; 3], Vec<&'static str>, &'static str) {
        let Some(l) = self.form else { return ("box", [1.4, 1.4, 1.2], vec![], "") };
        let (head, rest) = l[2..].split_once(": ").unwrap_or(("box", ""));
        let mut h = head.split(' ');
        let form = h.next().unwrap_or("box");
        let mut size = [1.4; 3];
        h.enumerate().take(3).for_each(|(i, v)| size[i] = v.parse().unwrap_or(1.4));
        let mut parts = rest.split(" | ").skip(1);
        (form, size, parts.next().unwrap_or("").split(' ').filter(|w| !w.is_empty()).collect(), parts.next().unwrap_or(""))
    }

    fn long(&self) -> f32 {
        let size = self.ready.and_then(|k| crate::things::solids().into_iter().find(|s| s.name == k)).map_or(self.shape().1, |s| crate::stage::measured(&s));
        size.iter().fold(0.0, |a: f64, b| a.max(*b)) as f32
    }

    pub fn owned(mut self) -> Main {
        if self.like.is_none() && self.form.is_none() {
            return self;
        }
        if let Some(o) = crate::objects::ready(&self.word) {
            self.own = Some((o, self.long()));
            (self.ready, self.like) = (None, None);
            MAIN.set(self.clone());
        }
        self
    }

    fn offer(&self) -> String {
        let Some(o) = crate::objects::closer(&self.word) else { return String::new() };
        format!(" A closer one is free, a real one by NVIDIA: `postyframes fetch object {}`, then {} in its place", o.name, o.sized(self.long()))
    }

    pub fn speaker(self, seen: &str) -> (Main, String) {
        if !stands(&split(seen)) || self.word == "speaker" {
            return (self, String::new());
        }
        if !self.word.is_empty() {
            return (self, "  Also in the brief and not in the draft, because the library has no such drawing: speaker\n".into());
        }
        let out = Main { word: "speaker".into(), id: "speaker".into(), listed: true, solid: Some("loudspeaker"), ..Main::default() };
        MAIN.set(out.clone());
        (out, String::new())
    }

    pub fn lacks(&self) -> bool {
        self.ready.is_none() && !self.word.is_empty()
    }

    pub fn flatten(mut self) -> Main {
        if self.like.is_none() {
            self.solid = self.ready.take();
        }
        self
    }

    pub fn stand(&self, hue: &str) -> Option<(String, String, [f64; 3])> {
        if !self.lacks() {
            return None;
        }
        if let Some((o, long)) = self.own {
            return Some((self.id.clone(), o.sized(long), o.size.map(|v| (v * long / o.long()) as f64)));
        }
        let (form, [w, h, d], ..) = self.shape();
        let tones = [shade(hue, "cfcac2", 0.55), shade(hue, "6d6a66", 0.6)];
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut s = format!("<group {MARK}=\"{}\">", self.id);
        for Piece(name, shape, k, p, t, tone) in pieces(form) {
            let n = seen.entry(name).or_insert(0);
            *n += 1;
            let part = format!("{}-{name}{}", self.id, if *n == 1 { String::new() } else { n.to_string() });
            let (shape, size, more) = match shape {
                "wheel" => ("cylinder", [k[0] * h, k[2] * d, k[0] * h], ""),
                "lying" => ("capsule", [k[1] * h, k[0] * w, k[2] * d], ""),
                "hoop" => ("torus", [w; 3], " tube=\"0.14\""),
                "box" => ("box", [k[0] * w, k[1] * h, k[2] * d], " round=\"0.04\""),
                other => (other, [k[0] * w, k[1] * h, k[2] * d], ""),
            };
            let turn = if t == [0.0; 3] { String::new() } else { format!(" turn=\"{}\"", t.map(num).join(" ")) };
            s += &format!("\n      <mesh id=\"{part}\" shape=\"{shape}\" size=\"{}\" pos=\"{}\"{turn} color=\"#{}\"{more}/>", size.map(|v| num(v.max(0.02))).join(" "), [p[0] * w, p[1] * h, p[2] * d].map(num).join(" "), tones[tone as usize]);
        }
        Some((self.id.clone(), s + "\n    </group>", [w, h, d]))
    }

    pub fn flat(&self, w: f64, h: f64, hue: &str) -> String {
        let (form, [a, b, d], ..) = self.shape();
        let k = (w * 0.7 / a).min(h * 0.7 / b);
        let (cx, floor) = (w / 2.0, h / 2.0 + b * k / 2.0);
        let tones = [shade(hue, "cfcac2", 0.45), shade(hue, "6d6a66", 0.5)];
        let mut s = format!("      <g id=\"{}\" {MARK}=\"{0}\" style=\"animation: zoom 0.9s overshoot both, float 3s ease-in-out 0.9s infinite alternate\">\n", self.id);
        for Piece(_, shape, z, p, _, tone) in pieces(form).into_iter().filter(|p| p.3[2] >= -0.1) {
            let (x, y) = (cx + p[0] * a * k, floor - p[1] * b * k);
            let (pw, ph) = (z[0] * a * k, z[1] * b * k);
            let _ = d;
            s += &match shape {
                "wheel" | "sphere" => format!("        <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"#{}\"/>\n", num(x), num(y), num(if shape == "wheel" { ph } else { pw } / 2.0), num(ph / 2.0), tones[tone as usize]),
                "hoop" => format!("        <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"#{}\" stroke-width=\"{}\"/>\n", num(x), num(y), num(pw * 0.43), tones[tone as usize], num(pw * 0.14)),
                "wedge" => format!("        <path d=\"M{} {}h{}L{} {}Z\" fill=\"#{}\"/>\n", num(x - pw / 2.0), num(y + ph / 2.0), num(pw), num(x), num(y - ph / 2.0), tones[tone as usize]),
                _ => format!("        <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"#{}\"/>\n", num(x - pw / 2.0), num(y - ph / 2.0), num(pw), num(ph), num(pw.min(ph) * if shape == "box" { 0.08 } else { 0.5 }), tones[tone as usize]),
            };
        }
        s + "      </g>\n"
    }

    pub fn not_drawn(&self, found: Option<&str>) -> bool {
        let names = |t: &(&str, &str, &str)| {
            let w = crate::stage::one(self.word.split(' ').next_back().unwrap_or(""));
            [Some(self.id.as_str()), Some(w.as_str()), self.ready.filter(|_| self.like.is_none())].into_iter().flatten().any(|n| t.0 == n || t.1.split(' ').any(|a| a == n))
        };
        self.listed && crate::things::all().iter().filter(|t| Some(t.0) == found).all(|t| !names(t))
    }

    pub fn swapped(&self, flat: Option<&str>) -> String {
        let word = &self.word;
        flat.map_or(String::new(), |f| format!("  MISSING: the library has no drawn {word}, and the brief is about it. The draft shows the {f}, which the brief also names. Draw the {word} in <svg id=\"stage\"> and make it the main picture\n"))
    }

    fn told(&self, more: &str) -> Option<(String, String)> {
        let more = if more.is_empty() { String::new() } else { format!("{more}.") };
        let a = article(&self.word);
        let word = &self.word;
        if let (Some(k), Some(tells)) = (self.ready, self.like) {
            return Some((
                format!("STAND-IN: the library has no {word}. #{} is its nearest relative, the {k}, not {a} {word}.{more} A viewer will name it {k} until you change it: {tells}", self.id),
                format!("Stand-in. Meant as: {word}. The library has no {word}, so a {k} stands here. Add what makes it {a} {word}: {tells}. Put it and the <thing> in one <group id=\"{}\">. When a stranger would say {word}, delete this note.{more}", self.id),
            ));
        }
        if !self.lacks() {
            return None;
        }
        let (_, size, near, tells) = self.shape();
        let what = if self.id == "main-thing" { "object for the main thing of this brief" } else { word };
        let near = if let Some(k) = self.solid { format!("the 3D {k} (<thing name=\"{k}\"/> inside <world>), if the film may be 3D") } else if near.is_empty() { "none is close; search with `postyframes things 3d <word>`".to_string() } else { format!("{} (they are other things: learn from their parts, do not put one in its place)", near.join(", ")) };
        let by = if tells.is_empty() { "the three parts a stranger names it by".to_string() } else { tells.to_string() };
        let size = if self.form.is_some() { format!("about {} wide, {} high, {} deep", num(size[0]), num(size[1]), num(size[2])) } else { "size unknown: set its real proportions first".into() };
        Some((
            format!("STAND-IN: the library has no {what}. #{} is plain blocks ({size}), not a finished {word}.{more} Closest objects: {near}. Build it from <mesh> and <group>: first {by}, then surfaces. The <note> in the film has the recipe, and check reminds you until it is built", self.id),
            format!("Stand-in. Meant as: {word}. The library has no {what}; these are plain blocks, {size}. Closest objects: {near}. Recipe: 1. Correct the big blocks until the outline alone says {word}. 2. Add {by}. 3. Give what moves its own <group id=\"{}-lid\" pos=\"its hinge\" turn=\"0 0 {{40*ramp(t, 1, 2)}}\"> with its <mesh> parts inside. 4. Bent tubes are shape=\"pipe\", turned bodies \"lathe\", flat outlines \"cut\"; add surface=\"wood\" or metal=\"1\". 5. Ask `postyframes retell` what a stranger sees. Then delete {MARK} and this note.{more}", self.id),
        ))
    }

    pub fn note(&self, film: String, said: String, flat: bool) -> (String, String) {
        let now = MAIN.with_borrow(|m| m.clone());
        let now = if self.word.is_empty() { &now } else { self };
        if let Some((o, _)) = now.own {
            let paint = if o.colors.is_empty() || o.colors == "none" { String::new() } else { format!(" Its own colours: {}.", o.colors.replace(' ', " and ")) };
            let whole = if o.whole() { " It is one piece: nothing in it opens or turns by itself." } else { "" };
            return (film, opened(&said, &format!("#{} is {}, a real {} by NVIDIA that is already on this computer. The library itself has none.{paint}{whole}", now.id, o.name, now.word)));
        }
        let more = if flat { String::new() } else { now.offer() };
        let Some((line, note)) = now.told(&more) else { return (film, said) };
        let (line, note) = if flat { [line, note].map(|s| s.replace("<mesh> and <group>", "<path> and <g>").replace("things 3d", "things")).into() } else { (line, note) };
        let note = if flat { note.split(" 3. ").next().unwrap_or("").to_string() + " 3. Put what moves in its own <g id>. Then delete data-stand-in and this note." } else { note };
        let safe = note.replace('&', "&amp;").replace('<', "&lt;");
        let Some(at) = film.find("</style>").map(|i| i + 8) else { return (film, said) };
        (format!("{}\n  <note for=\"#{}\">{safe}</note>{}", &film[..at], now.id, &film[at..]), opened(&said, &line))
    }

    pub fn others(&self, seen: &str, film: &str) -> String {
        let all = split(seen);
        let mut out: Vec<String> = vec![];
        for i in 0..all.len() {
            let before = &all[i.saturating_sub(3)..i];
            let near = before.iter().any(|w| COUNTS.contains(&w.as_str())) && !before.iter().any(|w| ["its", "their", "his", "her"].contains(&w.as_str()));
            let half = all.get(i + 1).is_some_and(|n| find(&format!("{}-{n}", all[i])).is_some() || find(n).is_some());
            if !near || half || AIR.contains(&crate::stage::one(&all[i]).as_str()) || ENDS.contains(&all[i].as_str()) || ["ring", "swing", "sink", "well", "crown", "plate", "card", "screen", "stamp", "berry", "tart", "wheel"].contains(&crate::stage::one(&all[i]).as_str()) {
                continue;
            }
            let n = (1..=3.min(i + 1)).rev().find(|n| find(&all[i + 1 - n..=i].join("-")).is_some());
            let Some(n) = n.filter(|n| matches!(find(&all[i + 1 - n..=i].join("-")), Some(Means::Form(_) | Means::Like(..)))) else { continue };
            let word = all[i + 1 - n..=i].join(" ");
            if crate::stage::one(&word) != self.word && word != self.word && sense(&all[i]).is_none() && !out.contains(&word) && !film.contains(&format!("id=\"{word}\"")) {
                out.push(word);
            }
        }
        let more = if out.is_empty() { String::new() } else { format!("  Also in the brief and not in the draft, because the library has no such object: {}\n", out.join(", ")) };
        more + &rain(&all, film)
    }
}

fn rain(all: &[String], film: &str) -> String {
    let falls = (0..all.len()).any(|i| {
        ["rain", "rains", "raining", "rainy", "raindrops"].contains(&all[i].as_str())
            && !all[i.saturating_sub(3)..i].iter().any(|w| ["no", "not", "without", "after", "before", "stops", "stopped", "until"].contains(&w.as_str()))
            && !all.get(i + 1).is_some_and(|n| ["stops", "stopped", "ends", "boot", "boots", "coat", "jacket", "barrel", "forest"].contains(&n.as_str()))
    });
    if !falls || film.contains("id=\"rain\"") {
        return String::new();
    }
    let on = film.split("<shot ").nth(1).and_then(|s| s.split("on=\"").nth(1)?.split(['"', ' ']).next()).unwrap_or("");
    let at = film.split(&format!(" id=\"{on}\"")).nth(1).and_then(|t| t.split('>').next()?.split(" pos=\"").nth(1)?.split('"').next()).filter(|p| p.contains('{')).unwrap_or("0 0 0");
    let wet = if film.contains(" wet=\"") { " (the ground is wet, that is all)" } else { "" };
    format!("  Also in the brief and not in the draft: falling rain{wet}. One way, inside <world>, going along with what the camera follows: <group id=\"rain\" pos=\"{at}\"><repeat n=\"200\" as=\"i\"><mesh shape=\"cylinder\" size=\"0.014 0.55 0.014\" pos=\"{{9*random(i) - 4.5}} {{6 - (t*9 + 6*random(i + 200)) % 6}} {{6*random(i + 400) - 3.5}}\" color=\"#cfdcf2\" glow light=\"off\" shadow=\"off\" opacity=\"0.45\"/></repeat></group>\n")
}

pub fn problems(film: &crate::film::Film, src: &str) -> Vec<crate::film::Problem> {
    let place = film.scenes.first().map_or(String::new(), |s| s.id.clone());
    let mut ids: Vec<&str> = vec![];
    let mut out: Vec<String> = vec![];
    for (i, _) in src.match_indices(MARK) {
        let Some(id) = src[i + MARK.len()..].strip_prefix("=\"").and_then(|r| r.split('"').next()) else { continue };
        if src[..i].rfind('<').is_some_and(|a| !src[a..i].contains('>')) && !ids.contains(&id) {
            ids.push(id);
            let word = id.replace('-', " ");
            out.push(format!("#{id} is still a stand-in: plain blocks where the brief wants {} {word}. A viewer sees blocks. Build it from <mesh> and <group> (its <note> has the recipe), then delete {MARK} and the note", article(&word)));
        }
    }
    for n in crate::note::all(src).iter().filter(|n| n.text.starts_with("Stand-in") && !ids.contains(&n.about.trim_start_matches('#'))) {
        let word = n.text.split("Meant as: ").nth(1).and_then(|t| t.split('.').next()).unwrap_or("thing");
        out.push(format!("the note for {} says something else stands in for the {word}. Give it what makes it {} {word}, then delete the note", n.about, article(word)));
    }
    out.into_iter().map(|text| crate::film::Problem { error: false, code: "stand-in", text, place: place.clone(), time: None }).collect()
}

pub fn paint(name: &str, colors: &[&str], [main, dark, third]: &[String; 3], hue: impl Fn(&str) -> Option<String>) -> Option<Vec<String>> {
    let plan = PAINT.iter().find(|p| p.0 == name)?.1;
    let said: Vec<String> = MAIN.with_borrow(|m| if m.ready == Some(name) { m.said.iter().filter_map(|w| hue(w)).collect() } else { vec![] });
    let main = said.first().unwrap_or(main);
    let second = said.get(1).unwrap_or(if said.is_empty() { third } else { main });
    Some(colors.iter().zip(plan.chars()).map(|(c, p)| match p {
        'm' => main.clone(),
        'k' => shade(main, "101418", 0.5),
        's' => if name == "ferry" && said.len() > 1 { main.clone() } else { second.clone() },
        'd' => dark.clone(),
        _ => c.trim_start_matches('#').to_string(),
    }).collect())
}

pub fn stays(kind: &str) -> bool {
    ["printing-press", "bird-feeder", "lighthouse", "pottery-wheel", "marble-run", "sewing-machine", "brick-oven", "espresso-machine", "washing-machine", "tap", "menu-board"].contains(&kind)
}

pub fn place() -> Option<&'static str> {
    MAIN.with_borrow(|m| {
        let garden = BRIEF.with_borrow(|b| b.iter().any(|w| ["garden", "branch", "tree", "trees", "leaves", "lawn", "outdoors"].contains(&w.as_str())));
        (garden && matches!(m.ready, Some("bird-feeder" | "bird"))).then_some("meadow")
    })
}

pub fn afloat() -> bool {
    let wet = BRIEF.with_borrow(|b| b.iter().any(|w| ["water", "sea", "harbour", "harbor", "river", "bay", "ocean", "waves", "coast", "lake", "crossing"].contains(&w.as_str())));
    wet && MAIN.with_borrow(|m| matches!(m.ready, Some("ferry" | "lighthouse")) || m.lacks() && m.shape().0 == "hull")
}

pub fn sea(hue: Option<String>) -> String {
    format!("<mesh id=\"sea\" shape=\"sea\" size=\"130 0.3 100\" length=\"4.5\" pos=\"0 0 -26\" color=\"#{}\"/>", hue.unwrap_or("1c7fa0".into()))
}

type Spot = (usize, [f64; 3], f64, f64);

pub fn spots(kinds: &[String], hero: usize, at: [f64; 3]) -> Vec<Spot> {
    let mut out = vec![];
    if kinds[hero] == "bird-feeder" {
        for (n, i) in (0..kinds.len()).filter(|i| kinds[*i] == "bird").enumerate() {
            let [x, z, face] = [[-0.34, 0.5, 24.0], [0.36, 0.5, 156.0], [0.7, 0.0, 200.0], [-0.7, 0.1, -20.0], [0.0, 0.44, 90.0]][n.min(4)];
            out.push((i, [at[0] + x, at[1] + 0.19, at[2] + z], 0.3, face));
        }
    }
    if kinds[hero] == "espresso-machine" {
        for (n, i) in (0..kinds.len()).filter(|i| kinds[*i] == "cup").enumerate() {
            let [x, z] = [[-0.42, 0.98], [0.34, 1.04], [-0.04, 1.3], [-0.8, 1.3], [0.76, 1.36]][n.min(4)];
            out.push((i, [at[0] + x, at[1], at[2] + z], 0.5, 20.0));
        }
    }
    if afloat() {
        for i in 0..kinds.len() {
            if kinds[i] == "ferry" {
                out.push((i, [if i == hero { 0.0 } else { -3.0 }, -0.2, if i == hero { 0.0 } else { -4.0 }], 1.0, 0.0));
            } else if kinds[i] == "lighthouse" && i != hero {
                out.push((i, [3.6, -0.2, -4.6], 1.15, 0.0));
            }
        }
    }
    out
}

pub fn drives(kinds: &[(String, Vec<String>)], sentences: &[String], starts: &[f64], main: f64) -> Vec<(usize, &'static str, String)> {
    let mut out: Vec<(usize, &'static str, String)> = vec![];
    for (j, s) in sentences.iter().enumerate() {
        let all = split(s);
        if all.iter().any(|w| w == "camera") && !all.iter().any(|w| kinds.iter().any(|k| k.0.split('-').next_back() == Some(w))) {
            continue;
        }
        let (a, b) = (starts[j], starts.get(j + 1).copied().unwrap_or(main).max(starts[j] + 0.8));
        for (kind, on, joint, how) in DRIVES {
            let Some(i) = kinds.iter().position(|k| k.0 == kind && k.1.iter().any(|x| x == joint)) else { continue };
            if !on.split(' ').any(|v| all.iter().any(|w| w == v)) || out.iter().any(|o| o.0 == i && o.1 == joint) {
                continue;
            }
            let v = how.split(' ').map(|w| w.to_string()).collect::<Vec<_>>().join(" ");
            let v = v.replace('A', &num(a)).replace('B', &num(b)).replace('C', &num((a + 1.2).min(b)));
            for (n, _) in kinds.iter().enumerate().filter(|k| k.1.0 == kind) {
                out.push((n, joint, v.clone()));
            }
        }
        for (i, k) in kinds.iter().enumerate() {
            let goes = ["crosses", "sails", "passes", "travels", "comes", "glides", "moves"].iter().any(|v| all.iter().any(|w| w == v));
            if k.0 == "ferry" && goes && !out.iter().any(|o| o.0 == i && o.1 == "x") {
                out.push((i, "x", "-2.4 + 0.5*t".into()));
            }
        }
    }
    out
}

pub fn finish(world: String) -> String {
    if !afloat() {
        return world;
    }
    let id = MAIN.with_borrow(|m| if m.lacks() { m.id.clone() } else { "ferry".into() });
    world.replacen(&format!(" id=\"{id}\" pos="), &format!(" id=\"{id}\" float pos="), 1)
}

pub fn stands() -> Option<(String, [f64; 3])> {
    MAIN.with_borrow(|m| m.stand("888888").map(|s| (s.0, s.2)))
}

pub fn raw(hue: &str) -> Option<(String, String)> {
    MAIN.with_borrow(|m| m.stand(hue).map(|s| (s.1, format!("a stand-in for the {}", m.word))))
}

pub fn is(kind: &str) -> bool {
    MAIN.with_borrow(|m| m.ready == Some(kind))
}

pub fn first(mut ready: Vec<(bool, crate::things::Solid)>) -> Vec<(bool, crate::things::Solid)> {
    let Some(k) = MAIN.with_borrow(|m| m.ready) else { return ready };
    ready.retain(|r| r.1.name != k);
    ready.splice(0..0, crate::things::solids().into_iter().find(|s| s.name == k).map(|s| (true, s)));
    ready
}

pub fn kin() -> Option<(&'static str, String)> {
    MAIN.with_borrow(|m| m.ready.filter(|_| m.like.is_some()).map(|k| (k, m.id.clone())))
}

pub fn nothing() -> (String, String) {
    MAIN.with_borrow_mut(|m| {
        *m = Main { word: "main thing".into(), id: "main-thing".into(), ..Main::default() };
        (m.id.clone(), m.stand("888888").map_or(String::new(), |s| s.1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(head: &str, seen: &str) -> (String, Option<&'static str>, bool) {
        let m = main(&format!("## 1. Brand ({head})\n- **Purpose:** x\n"), seen);
        (m.word.clone(), m.ready, m.lacks())
    }

    #[test]
    fn the_main_thing_of_a_brief_is_found_and_never_swapped() {
        for (head, seen, word, ready, lacks) in [
            ("harbour ferry", "A small red and white ferry crosses the water.", "harbour ferry", Some("ferry"), false),
            ("letterpress studio", "An iron hand press stands on a heavy table. It prints.", "hand press", Some("printing-press"), false),
            ("bird feeder", "A small wooden bird feeder with a roof hangs from a branch.", "bird feeder", Some("bird-feeder"), false),
            ("farm days", "A red tractor drives over a field.", "tractor", None, true),
            ("city rides", "A yellow taxi rolls in.", "taxi", Some("car"), false),
            ("gym", "A leg press stands in a room.", "leg press", None, true),
            ("rain wear", "Rain falls on the street. A closed yellow umbrella stands in the middle.", "umbrella", Some("umbrella"), false),
            ("beach club", "An umbrella opens on the beach.", "umbrella", Some("parasol"), false),
            ("clock repair", "A pair of scissors cuts a ribbon.", "scissors", Some("scissors"), false),
            ("odd", "A flumphing gizmotron rises slowly.", "flumphing gizmotron", None, true),
            ("barber", "A barber's pole turns.", "barber's pole", Some("barber-pole"), false),
            ("crane hire", "A tall crane lifts a beam.", "crane", None, true),
            ("hats", "A big round-topped knitted beanie fills the centre.", "beanie", Some("beanie"), false),
            ("ice", "A big ice lolly slides in.", "ice lolly", Some("ice-lolly"), false),
        ] {
            assert_eq!(of(head, seen), (word.to_string(), ready, lacks), "{seen}");
        }
        for seen in ["A shiny metal can turns.", "Three gold rings float.", "Coloured blocks fall from above.", "A tall clear glass (see-through) stands in the middle.", "The camera circles.", "A low camera flies through mountains."] {
            assert_eq!(of("x", seen).0, "", "{seen}");
        }
    }

    #[test]
    fn a_fetchable_object_is_offered_by_its_name() {
        assert!(crate::objects::closer("forklift").is_some_and(|o| o.name.starts_with("forklift-")));
        assert!(crate::objects::closer("loom").is_none());
    }

    #[test]
    fn a_can_is_not_the_verb() {
        assert!(!a_can("You can open it. It can fly."));
        assert!(a_can("A single shiny metal can stands on a pedestal."));
    }

    #[test]
    fn every_word_of_the_table_leads_to_a_real_object() {
        let names: Vec<&str> = crate::things::solids().iter().map(|s| s.name).collect();
        for m in table().values() {
            match m {
                Means::Same(k) | Means::Like(k, _) => assert!(names.contains(k), "{k}"),
                Means::Form(l) => {
                    let m = Main { form: Some(l), word: "x".into(), id: "x".into(), ..Main::default() };
                    let (form, size, near, tells) = m.shape();
                    assert!(!pieces(form).is_empty() && size.iter().all(|v| *v > 0.0) && near.iter().all(|n| names.contains(n)) && tells.len() > 12, "{l}");
                }
            }
        }
    }
}
