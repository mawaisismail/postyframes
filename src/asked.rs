use crate::brief::{labelled, name, plain, quoted, seconds_in};

type Size = (f64, f64);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Shape,
    Length,
    Words,
    Last,
    Colours,
    Mood,
    Seen,
    Name,
    Purpose,
    Aside,
    Prose,
}

const FILM: [&str; 7] = ["film", "video", "clip", "spot", "ad", "reel", "short"];
const NOUNS: [&str; 17] = ["film", "films", "video", "videos", "clip", "clips", "spot", "ad", "ads", "advert", "reel", "reels", "story", "format", "teaser", "promo", "explainer"];
const SCENES: [&str; 20] = ["hook", "intro", "introduction", "opening", "open", "scene", "shot", "beat", "close", "closing", "ending", "end", "outro", "problem", "solution", "cta", "words", "look", "visuals", "act"];
const RATIOS: [(&str, Size); 10] = [("1:1", (1080.0, 1080.0)), ("9:16", (1080.0, 1920.0)), ("16:9", (1920.0, 1080.0)), ("4:5", (1080.0, 1350.0)), ("5:4", (1350.0, 1080.0)), ("4:3", (1440.0, 1080.0)), ("3:4", (1080.0, 1440.0)), ("2:3", (1080.0, 1620.0)), ("3:2", (1620.0, 1080.0)), ("21:9", (2520.0, 1080.0))];
const TALL: [&str; 9] = ["tall", "vertical", "portrait", "upright", "tiktok", "reels", "reel", "shorts", "stories"];
const WIDE: [&str; 6] = ["wide", "widescreen", "landscape", "horizontal", "youtube", "16x9"];
const FILLER: [&str; 34] = ["format", "video", "film", "shape", "aspect", "ratio", "for", "instagram", "linkedin", "facebook", "post", "story", "feed", "a", "an", "the", "in", "and", "or", "px", "pixels", "hd", "full", "size", "mobile", "phone", "phones", "screen", "please", "about", "max", "at", "it", "is"];
const NUMBERS: [(&str, f64); 12] = [("three", 3.0), ("four", 4.0), ("five", 5.0), ("six", 6.0), ("seven", 7.0), ("eight", 8.0), ("nine", 9.0), ("ten", 10.0), ("twelve", 12.0), ("fifteen", 15.0), ("twenty", 20.0), ("thirty", 30.0)];
const PLACES: [&str; 18] = ["instagram", "tiktok", "youtube", "linkedin", "facebook", "twitter", "threads", "pinterest", "snapchat", "reels", "shorts", "stories", "english", "german", "french", "spanish", "christmas", "friday"];
const GENERIC: [&str; 42] = ["launch", "video", "film", "ad", "spot", "teaser", "promo", "brief", "commercial", "clip", "reel", "explainer", "trailer", "intro", "product", "the", "a", "an", "our", "my", "new", "square", "vertical", "wide", "tall", "portrait", "landscape", "for", "of", "and", "one", "3d", "short", "social", "story", "post", "campaign", "make", "create", "with", "about", "announcement"];
const HUES: [(&str, &str); 32] = [("navy", "14213d"), ("black", "111111"), ("white", "ffffff"), ("cream", "fff4dc"), ("beige", "efe3cf"), ("orange", "f77f00"), ("red", "d62828"), ("blue", "1d4ed8"), ("green", "2a7d4f"), ("yellow", "ffcb2e"), ("purple", "6d28d9"), ("pink", "f472a6"), ("teal", "0f766e"), ("brown", "5c3a21"), ("grey", "6b7280"), ("gray", "6b7280"), ("gold", "c9a15a"), ("silver", "c7cdd3"), ("mint", "a7e8c8"), ("coral", "ff6f59"), ("charcoal", "26282c"), ("turquoise", "2ec4b6"), ("lavender", "c4b5fd"), ("burgundy", "7a1f35"), ("maroon", "6b1d1d"), ("olive", "6b7a2a"), ("mustard", "e0a526"), ("indigo", "3730a3"), ("violet", "7c3aed"), ("lime", "a3e635"), ("peach", "ffcba4"), ("sand", "e6d3b1")];
const SHADES: [&str; 14] = ["dark", "light", "pale", "deep", "bright", "soft", "warm", "neon", "off", "pastel", "sky", "royal", "forest", "hot"];

pub const SECONDS: [&str; 15] = ["s", "sec", "secs", "second", "seconds", "sek", "sekunde", "sekunden", "seconde", "secondes", "segundo", "segundos", "secondo", "secondi", "sekündiger"];
const MINUTES: [&str; 9] = ["min", "mins", "minute", "minutes", "minuten", "minuto", "minutos", "minuti", "minütiger"];

struct Part {
    number: Option<usize>,
    text: String,
}

struct Whole {
    common: String,
    parts: Vec<Part>,
}

#[derive(Default)]
struct Notes {
    title: Option<String>,
    brand: Option<String>,
    size: Option<(Size, String)>,
    also: Vec<Size>,
    long: Option<(f64, String)>,
    words: Vec<String>,
    labelled: bool,
    last: Vec<String>,
    lost: Vec<String>,
    colours: Vec<String>,
    mood: Vec<String>,
    seen: Vec<String>,
    purpose: Vec<String>,
    aside: Vec<String>,
    prose: Vec<String>,
}

pub struct Asked {
    pub text: String,
    pub size: Option<Size>,
    pub long: Option<f64>,
    pub words: Vec<String>,
    facts: Vec<String>,
    lines: Vec<String>,
    said: String,
    guessed: Vec<String>,
    unused: Vec<String>,
}

fn clean(s: &str) -> String {
    s.replace("**", "").replace("__", "").trim().trim_start_matches("* ").trim().to_string()
}

fn numbered(text: &str, plain: bool) -> Option<(usize, String, bool)> {
    let t = text.trim();
    let word = FILM.iter().find(|w| t.get(..w.len()).is_some_and(|s| s.eq_ignore_ascii_case(w)) && t[w.len()..].starts_with(|c: char| c == ' ' || c == '#' || c.is_ascii_digit()));
    let rest = word.map_or(t, |w| t[w.len()..].trim_start_matches([' ', '#']));
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = rest[..digits].parse::<usize>().ok().filter(|n| (1..=99).contains(n))?;
    let after = &rest[digits..];
    let mark = after.trim_start().starts_with(['.', ':', ')', '-', '–', '—', '|']) && !after.starts_with(['.', ':']) || after.starts_with(". ") || after.starts_with(": ") || matches!(after, "." | ":");
    let free = word.is_some() && !plain && after.starts_with([' ', '(']);
    (mark || free || word.is_some() && after.is_empty()).then(|| (n, after.trim_start_matches([' ', '.', ':', ')', '-', '–', '—', '|']).trim().to_string(), word.is_some()))
}

fn heading(line: &str) -> Option<(usize, String)> {
    let l = line.trim();
    let n = l.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&n) && l[n..].starts_with(' ') {
        return Some((n, clean(&l[n..])));
    }
    let bold = l.trim_end_matches(':').strip_prefix("**").and_then(|x| x.strip_suffix("**")).filter(|x| !x.contains("**") && x.chars().count() < 80);
    if let Some(b) = bold.map(|b| b.trim_end_matches(':').trim()) {
        return Some((7, b.to_string()));
    }
    (l.chars().count() < 80 && !l.contains('"') && numbered(l, true).is_some_and(|f| f.2)).then(|| (8, l.to_string()))
}

fn split(text: &str) -> Whole {
    let mut heads: Vec<(usize, usize, String)> = vec![];
    let (mut at, mut fence) = (0, false);
    for l in text.split_inclusive('\n') {
        fence ^= l.trim_start().starts_with("```");
        if !fence {
            heads.extend(heading(l).map(|(level, t)| (at, level, t)));
        }
        at += l.len();
    }
    let films = |strong: bool| {
        let of: Vec<(usize, usize, usize)> = heads.iter().filter_map(|h| numbered(&h.2, h.1 > 6).filter(|f| f.2 == strong && (strong || h.1 < 7)).map(|f| (h.0, h.1, f.0))).collect();
        let level = of.iter().map(|f| f.1).min().unwrap_or(0);
        of.into_iter().filter(|f| f.1 == level).collect::<Vec<_>>()
    };
    let title = |at: usize| heads.iter().find(|h| h.0 == at).map_or("", |h| h.2.as_str());
    let mut found = films(true);
    if found.is_empty() {
        found = films(false);
        let scene = |t: &str| t.split(|c: char| !c.is_alphabetic()).find(|w| !w.is_empty()).is_some_and(|w| SCENES.contains(&w.to_lowercase().as_str()));
        if found.iter().any(|f| scene(title(f.0))) {
            found.clear();
        }
    }
    let ends = |i: usize, level: usize, next: Option<usize>| heads.iter().find(|h| h.0 > i && h.1 <= level && h.1 < 7).map(|h| h.0).into_iter().chain(next).min().unwrap_or(text.len());
    let mut films: Vec<(usize, usize, Option<usize>)> = found.iter().enumerate().map(|(i, f)| (f.0, ends(f.0, f.1, found.get(i + 1).map(|n| n.0)), Some(f.2))).collect();
    if films.is_empty() {
        films = (1..=3).map(|level| {
            let own: Vec<usize> = heads.iter().filter(|h| h.1 == level).map(|h| h.0).collect();
            own.iter().map(|i| (*i, ends(*i, level, None), None)).collect::<Vec<_>>()
        }).find(|all| all.len() > 1 && all.iter().all(|f| {
            let n = notes(&text[f.0..f.1]);
            !n.words.is_empty() && (n.size.is_some() || n.long.is_some() || !n.seen.is_empty()) && n.title.is_some_and(|t| kind(&t, false).is_none())
        })).unwrap_or_default();
    }
    if films.is_empty() {
        return Whole { common: String::new(), parts: vec![Part { number: None, text: text.to_string() }] };
    }
    let mut common = String::new();
    let mut from = 0;
    for f in &films {
        common += &text[from..f.0];
        from = f.1;
    }
    if from < text.len() {
        common = format!("{}\n{}", common.trim_end(), &text[from..]);
    }
    Whole { common, parts: films.iter().map(|f| Part { number: f.2, text: text[f.0..f.1].to_string() }).collect() }
}

fn kind(key: &str, strict: bool) -> Option<Kind> {
    let low = key.to_lowercase();
    let all: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if all.is_empty() || all.len() > if strict { 3 } else { 7 } || low.contains(['"', '“']) {
        return None;
    }
    let has = |k: &[&str]| all.iter().any(|w| k.contains(w));
    Some(if has(&["length", "duration", "runtime", "long", "länge", "dauer", "laufzeit", "durée", "duración", "durata"]) || low == "time" {
        Kind::Length
    } else if has(&["shape", "format", "size", "shapes", "formats", "sizes", "aspect", "ratio", "dimensions", "dimension", "resolution", "orientation", "platform"]) {
        Kind::Shape
    } else if has(&["words", "text", "texts", "copy", "captions", "headline", "headlines", "tagline", "slogan"]) || low.contains("on-screen") || low.contains("on screen") {
        Kind::Words
    } else if low == "cta" || low == "call to action" || low == "end line" {
        Kind::Last
    } else if has(&["colour", "colours", "color", "colors", "palette"]) {
        Kind::Colours
    } else if has(&["mood", "tone", "feel", "feeling", "style", "vibe"]) {
        Kind::Mood
    } else if has(&["seen", "moves", "move", "movement", "movements", "motion", "action", "visual", "visuals", "picture", "pictures", "happens", "story", "scene", "scenes", "idea", "show", "shows", "animation", "animations", "concept", "storyboard", "shots", "shot"]) {
        Kind::Seen
    } else if has(&["purpose"]) {
        Kind::Purpose
    } else if has(&["brand", "client", "company"]) || matches!(low.as_str(), "name" | "product" | "product name") {
        Kind::Name
    } else if has(&["audience", "goal", "objective", "deadline", "budget", "music", "sound", "sounds", "voice", "voiceover", "narration", "logo", "assets", "reference", "references", "font", "fonts", "typography", "language", "languages", "deliverables", "website", "url", "target"]) {
        Kind::Aside
    } else {
        return None;
    })
}

fn label(piece: &str, strict: bool) -> Option<(Kind, String, String)> {
    let (key, value) = piece.split_once(':')?;
    if key.chars().count() > 48 || value.starts_with("//") || key.ends_with(|c: char| c.is_ascii_digit()) && value.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let said = value.trim();
    let only = said.starts_with(['"', '“']) && said.trim_end_matches(['.', ',']).ends_with(['"', '”']) && said.split(['"', '“', '”']).step_by(2).all(|t| !t.chars().any(char::is_alphanumeric));
    let some = kind(key, strict).or(((only || matches!(key.trim().to_lowercase().as_str(), "hook" | "opener")) && !strict && key.split_whitespace().count() <= 4 && !key.contains(['"', '“'])).then_some(Kind::Words));
    some.map(|k| (k, key.trim().to_string(), value.trim().to_string()))
}

fn pieces(line: &str) -> Vec<String> {
    let mut cuts = vec![0];
    let mut open = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => open = !open,
            '“' => open = true,
            '”' => open = false,
            '.' | ';' if !open && line[i + 1..].starts_with(' ') && label(line[i + 1..].trim_start(), true).is_some() => cuts.push(i + 1),
            _ => {}
        }
    }
    cuts.push(line.len());
    cuts.windows(2).map(|w| line[w[0]..w[1]].trim().to_string()).filter(|p| !p.is_empty()).collect()
}

fn tokens(text: &str) -> Vec<String> {
    let low = text.to_lowercase().replace(['×', '*'], "x").replace(['–', '—'], "-");
    let all: Vec<String> = low.split(|c: char| c.is_whitespace() || ",;()[]/\"“”".contains(c)).map(|w| w.trim_matches(['.', '!', ':']).to_string()).filter(|w| !w.is_empty()).collect();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < all.len() {
        let digits = |w: &str| w.trim_end_matches("px").parse::<u32>().is_ok();
        if i + 2 < all.len() && matches!(all[i + 1].as_str(), "x" | "by") && digits(&all[i]) && digits(&all[i + 2]) {
            out.push(format!("{}x{}", all[i].trim_end_matches("px"), all[i + 2].trim_end_matches("px")));
            i += 3;
        } else {
            out.push(all[i].clone());
            i += 1;
        }
    }
    out
}

fn exact(w: &str) -> Option<Size> {
    let w = w.trim_end_matches("px");
    let side = |x: &str| x.trim_end_matches("px").parse::<f64>().ok().filter(|v| (200.0..=7680.0).contains(v)).map(|v| (v / 2.0).round() * 2.0);
    w.split_once('x').and_then(|(a, b)| Some((side(a)?, side(b)?))).or_else(|| RATIOS.iter().find(|r| r.0 == w || r.0.replace(':', "x") == w).map(|r| r.1))
}

fn shaped(w: &str) -> Option<Size> {
    if w == "square" { Some((1080.0, 1080.0)) } else if TALL.contains(&w) { Some((1080.0, 1920.0)) } else if WIDE.contains(&w) { Some((1920.0, 1080.0)) } else { None }
}

fn sizes(all: &[String], sure: bool) -> Vec<(Size, String)> {
    let mut out: Vec<(Size, String)> = vec![];
    for (i, w) in all.iter().enumerate() {
        let film = || all[i + 1..].iter().take(3).any(|n| NOUNS.contains(&n.as_str())) || i > 0 && all[i - 1] == "for" && ["tiktok", "reels", "shorts", "stories", "youtube"].contains(&w.as_str());
        let Some(s) = exact(w).filter(|_| sure || !["4:3", "3:4", "3:2", "2:3", "5:4"].contains(&w.as_str())).or_else(|| shaped(w).filter(|_| sure || film())) else { continue };
        out.push((s, w.clone()));
    }
    let hard: Vec<(Size, String)> = out.iter().filter(|s| exact(&s.1).is_some()).cloned().collect();
    let mut out = if hard.is_empty() { out } else { hard };
    let mut met: Vec<Size> = vec![];
    out.retain(|s| {
        let turn = |a: &Size| (a.0 / a.1 * 100.0).round();
        let new = met.iter().all(|m| turn(m) != turn(&s.0));
        met.push(s.0);
        new
    });
    out
}

fn amount(w: &str) -> Option<(f64, String)> {
    if let Some(n) = NUMBERS.iter().find(|n| w == n.0 || w.strip_prefix(n.0).is_some_and(|r| r.starts_with('-'))) {
        return Some((n.1, w[n.0.len()..].trim_start_matches('-').to_string()));
    }
    let digits = w.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
    let v = w[..digits].parse::<f64>().ok()?;
    let rest = w[digits..].trim_start_matches('-');
    if rest.starts_with(|c: char| c.is_ascii_digit()) { amount(rest) } else { Some((v, rest.to_string())) }
}

fn unit(w: &str) -> Option<f64> {
    if SECONDS.contains(&w) { Some(1.0) } else if MINUTES.contains(&w) { Some(60.0) } else { None }
}

fn lengths(all: &[String], bare: bool) -> Vec<(f64, String, usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < all.len() {
        let from = i;
        i += 1;
        if let Some((m, s)) = all[from].split_once(':').filter(|_| bare).and_then(|(m, s)| Some((m.parse::<f64>().ok()?, s.parse::<f64>().ok().filter(|_| s.len() == 2)?))) {
            out.push((m * 60.0 + s, all[from].clone(), from, i));
            continue;
        }
        let Some((mut v, mut rest)) = amount(&all[from]) else { continue };
        if rest.is_empty() && all.get(i).is_some_and(|w| w == "to" || w == "or" || w == "-") {
            if let Some(next) = all.get(i + 1).and_then(|w| amount(w)) {
                (v, rest) = next;
                i += 2;
            }
        }
        let by = if rest.is_empty() { all.get(i).and_then(|w| unit(w.split('-').next().unwrap_or(w))).inspect(|_| i += 1) } else { unit(rest.split('-').next().unwrap_or("")) };
        if let Some(by) = by {
            out.push((v * by, all[from..i].join(" "), from, i));
        }
    }
    if out.is_empty() && bare {
        out.extend(all.iter().enumerate().filter_map(|(i, w)| w.parse::<f64>().ok().map(|v| (v, w.clone(), i, i + 1))).take(1));
    }
    out
}

fn noun(w: &str) -> bool {
    NOUNS.contains(&w) || ["film", "video", "vidéo", "vídeo", "spot", "clip"].iter().any(|n| w.ends_with(n))
}

fn outside(text: &str) -> String {
    text.replace(['“', '”'], "\"").split('"').step_by(2).collect::<Vec<_>>().join(" \" ")
}

fn said_facts(prose: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for line in prose {
        let bare = outside(line);
        let all: Vec<&str> = bare.split_whitespace().collect();
        let edge = |c: char| ",;:!?()[]…".contains(c);
        let mut i = 0;
        while i < all.len() {
            let w = all[i].trim_matches(edge).trim_end_matches('.');
            i += 1;
            let low = w.to_lowercase();
            let site = low.split('/').next().is_some_and(|h| h.rsplit_once('.').is_some_and(|(a, b)| a.chars().any(char::is_alphabetic) && b.chars().count() > 1 && b.chars().all(char::is_alphabetic)));
            let file = low.rsplit('.').next().is_some_and(|e| ["csv", "json", "png", "jpg", "jpeg", "svg", "mp4", "mov", "webm", "mp3", "wav", "glb", "gltf", "pdf", "ttf", "otf", "html", "md", "txt"].contains(&e));
            if site && !file {
                out.push(w.to_string());
                continue;
            }
            if !w.trim_start_matches(['$', '€', '£', '¥', '+', '-', '−']).starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let ends = all[i - 1].ends_with([',', ';', ':', '.', '!', '?', ')']);
            let next = all.get(i).map(|n| n.trim_matches(edge).trim_end_matches('.')).filter(|n| !ends && !n.is_empty());
            let digits = low.trim_end_matches(|c: char| c.is_alphabetic() || "%°-".contains(c));
            let glued = low[digits.len()..].trim_start_matches('-');
            let by = if glued.is_empty() { next.map(|n| n.to_lowercase()).unwrap_or_default() } else { glued.split('-').next().unwrap_or("").to_string() };
            let place = exact(&low).is_some() || shaped(&low).is_some() || low.contains(':') || glued == "d" || unit(&by) == Some(1.0) || ["px", "fps", "x", "k"].contains(&by.as_str());
            let range = next.is_some_and(|n| ["-", "–", "—", "to", "bis", "x", "×"].contains(&n));
            if place || range || low.chars().any(|c| "-–—x×".contains(c)) && low.chars().filter(char::is_ascii_digit).count() > 1 && glued.is_empty() {
                continue;
            }
            let more = next.filter(|n| glued.is_empty() && (n.chars().any(char::is_alphabetic) || ["%", "€", "$", "£", "°"].contains(n)) && !["and", "und", "et", "y", "in", "on", "the", "is", "are", "for", "or", "as"].contains(&n.to_lowercase().as_str()));
            out.push(more.map_or(w.to_string(), |m| format!("{w} {m}")));
        }
    }
    let mut met: Vec<String> = vec![];
    out.retain(|w| !met.contains(w) && { met.push(w.clone()); true });
    out
}

fn facts(n: &mut Notes, text: &str, sure: bool) -> bool {
    let all = tokens(text);
    if all.iter().any(|w| w == "assumed") {
        return true;
    }
    let sized = sizes(&all, sure);
    let long = lengths(&all, sure && sized.is_empty());
    let own = |f: &(f64, String, usize, usize)| sure || all.get(f.3).is_some_and(|w| w == "long") || all[f.3..].iter().take(3).any(|w| noun(w)) || f.2 > 1 && ["of", "von", "de", "di"].contains(&all[f.2 - 1].as_str()) && noun(&all[f.2 - 2]);
    let long = long.into_iter().find(own);
    let some = !sized.is_empty() || long.is_some();
    if n.size.is_none() && !sized.is_empty() {
        n.also = sized[1..].iter().map(|s| s.0).collect();
        n.size = sized.into_iter().next();
    }
    if n.long.is_none() {
        n.long = long.map(|l| (l.0, l.1));
    }
    some
}

fn only_facts(phrase: &str) -> bool {
    let all = tokens(phrase);
    let long = lengths(&all, all.len() == 1 && all[0].contains(':') && exact(&all[0]).is_none());
    let covered = |i: usize| long.iter().any(|l| (l.2..l.3).contains(&i));
    let known = |i: usize, w: &str| covered(i) || exact(w).is_some() || shaped(w).is_some() || FILLER.contains(&w) || matches!(w, "same" | "colours" | "colors" | "palette" | "around" | "roughly" | "long" | "length" | "duration" | "total" | "exactly" | "most" | "loop" | "silent");
    !all.is_empty() && all.iter().enumerate().all(|(i, w)| known(i, w)) && all.iter().enumerate().any(|(i, w)| covered(i) || exact(w).is_some() || shaped(w).is_some())
}

fn bullet(line: &str) -> (bool, String) {
    let l = line.trim();
    if let Some(r) = ["- ", "* ", "• ", "+ ", "> "].iter().find_map(|b| l.strip_prefix(b)) {
        return (true, clean(r));
    }
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    if (1..=2).contains(&digits) && (l[digits..].starts_with(". ") || l[digits..].starts_with(") ")) {
        return (true, clean(&l[digits + 2..]));
    }
    (false, clean(l))
}

fn texts(n: &mut Notes, value: &str) {
    let long = |s: &str| s.chars().count() > 70;
    let said = quoted(value);
    let marks = value.matches(['"', '“']).count();
    if marks > 0 {
        let mut rest = value;
        while let Some(i) = rest.find(['"', '“']) {
            let tail = &rest[i + rest[i..].chars().next().map_or(1, char::len_utf8)..];
            let Some(j) = tail.find(['"', '”']) else { break };
            n.lost.extend(Some(tail[..j].trim().to_string()).filter(|s| long(s)));
            rest = &tail[j + tail[j..].chars().next().map_or(1, char::len_utf8)..];
        }
        n.words.extend(said);
        return;
    }
    let value = value.split_once(": ").filter(|(k, _)| k.chars().all(|c| c.is_ascii_digit() || " -–:.s".contains(c))).map_or(value, |v| v.1);
    for t in value.split(" / ").flat_map(|v| v.split(" | ")).map(str::trim).filter(|t| !t.is_empty()) {
        if long(t) { n.lost.push(t.to_string()) } else { n.words.push(t.to_string()) }
    }
}

fn put(n: &mut Notes, kind: Kind, key: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    match kind {
        Kind::Shape | Kind::Length => {
            if !facts(n, value, true) {
                n.aside.push(format!("{key}: {value}"));
            }
        }
        Kind::Words => {
            n.labelled = true;
            texts(n, value);
        }
        Kind::Last => {
            let had = std::mem::take(&mut n.words);
            texts(n, value);
            let new = std::mem::replace(&mut n.words, had);
            n.last.extend(new);
        }
        Kind::Colours => n.colours.push(value.to_string()),
        Kind::Mood => n.mood.push(value.to_string()),
        Kind::Seen => n.seen.push(value.to_string()),
        Kind::Purpose => n.purpose.push(value.to_string()),
        Kind::Name => n.brand = Some(value.trim_matches(['"', '“', '”', '.', ' ']).to_string()),
        Kind::Aside => n.aside.push(if key.is_empty() { value.to_string() } else { format!("{key}: {value}") }),
        Kind::Prose => {
            let mut whole = true;
            for p in value.split([',', ';', '(', ')']).flat_map(|p| p.split(". ")).map(str::trim).filter(|p| p.chars().any(char::is_alphanumeric)) {
                if only_facts(p) { facts(n, p, true); } else { whole = false; }
            }
            if !whole {
                facts(n, value, false);
            }
            let mut quote = false;
            let rest = value.chars().any(|c| {
                quote = match c { '"' => !quote, '“' => true, '”' => false, _ => quote };
                !quote && c.is_alphanumeric()
            });
            if !whole && rest {
                n.prose.push(value.to_string());
            }
        }
    }
}

fn notes(part: &str) -> Notes {
    let mut n = Notes::default();
    let mut now: Option<(Kind, String)> = None;
    let mut open = false;
    let mut listing = false;
    let lines: Vec<&str> = part.lines().filter(|l| !l.trim().is_empty()).collect();
    let marked = lines.iter().any(|l| heading(l).is_some_and(|h| h.0 < 7));
    let mut gap = false;
    let mut first = true;
    for line in part.lines() {
        if line.trim().is_empty() {
            gap = true;
            continue;
        }
        let rest = std::mem::replace(&mut gap, false);
        let start = std::mem::replace(&mut first, false);
        if line.trim().chars().all(|c| "-*_=`".contains(c)) {
            continue;
        }
        if let Some((level, text)) = heading(line) {
            let numbered = numbered(&text, level > 6);
            if n.title.is_none() && (level < 7 || numbered.is_some() || start) && kind(&text, false).is_none_or(|_| start) {
                n.title = Some(numbered.map_or(text, |f| f.1));
                now = None;
                continue;
            }
            let k = kind(&text, false).unwrap_or(Kind::Prose);
            now = Some((k, if k == Kind::Aside { text } else { String::new() }));
            open = true;
            continue;
        }
        let (item, text) = bullet(line);
        if start && !marked && !item && lines.len() > 1 && text.chars().count() < 60 && !text.ends_with(['.', '!', '?', ':']) && !text.contains(['"', '“', ':']) && !only_facts(&text) && text.split([',', '.']).all(|p| !only_facts(p)) {
            n.title = Some(text);
            continue;
        }
        for p in pieces(&text) {
            if let Some((k, key, value)) = label(&p, false).filter(|l| !(now.as_ref().is_some_and(|n| n.0 == Kind::Words) && item && open && l.1.contains(' '))) {
                put(&mut n, k, &key, &value);
                open = value.is_empty() || k == Kind::Words && !value.contains(['"', '“']) && value.ends_with(':');
                now = Some((k, key));
                continue;
            }
            let past = rest && !item && listing && now.as_ref().is_some_and(|n| n.0 == Kind::Words);
            listing = item;
            let into = now.clone().filter(|_| open && !past && (item || !rest || part.trim_start().starts_with('#')));
            match into {
                Some((k, key)) => put(&mut n, k, &key, &p),
                None => put(&mut n, Kind::Prose, "", &p),
            }
        }
    }
    let all = quoted(part);
    if !n.labelled {
        n.words = all;
    }
    let last = std::mem::take(&mut n.last);
    n.words.retain(|w| !last.contains(w));
    n.words.extend(last);
    let mut met: Vec<String> = vec![];
    n.words.retain(|w| !met.contains(w) && { met.push(w.clone()); true });
    n
}

fn hexes(text: &str) -> Vec<String> {
    let mut out = vec![];
    for (i, _) in text.match_indices('#') {
        let hex: String = text[i + 1..].chars().take_while(|c| c.is_alphanumeric()).collect();
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) && !text[..i].ends_with(char::is_alphanumeric) {
            out.push(hex.to_lowercase());
        }
    }
    out
}

fn named_hues(line: &str, names: bool) -> (String, Vec<String>, Vec<String>) {
    let (mut out, mut read, mut vague) = (vec![], vec![], vec![]);
    let words: Vec<&str> = line.split_whitespace().collect();
    for (i, w) in words.iter().enumerate() {
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        let tail = &w[w.trim_end_matches([',', '.', ';', ')']).len()..];
        let short = w.trim_start_matches('(').strip_prefix('#').map(|h| h.trim_end_matches([',', '.', ';', ')'])).filter(|h| h.len() == 3 && h.chars().all(|c| c.is_ascii_hexdigit()));
        if let Some(h) = short {
            let full: String = h.chars().flat_map(|c| [c, c]).collect();
            out.push(format!("#{full}{tail}"));
            continue;
        }
        let hex = words.get(i + 1).is_some_and(|n| n.contains('#'));
        match HUES.iter().find(|h| h.0 == bare).filter(|_| names && !hex) {
            Some((name, value)) => {
                if i > 0 && SHADES.contains(&words[i - 1].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().as_str()) {
                    vague.push(format!("{} {name}", words[i - 1].to_lowercase()));
                }
                read.push(format!("{name} #{value}"));
                out.push(format!("{} (#{value}){tail}", w.trim_end_matches([',', '.', ';', ')'])));
            }
            None => out.push(w.to_string()),
        }
    }
    (if out.iter().zip(&words).all(|(a, b)| a == b) { line.to_string() } else { out.join(" ") }, read, vague)
}

fn listed(text: &str) -> Vec<String> {
    let words: Vec<String> = text.split_whitespace().map(|w| w.to_lowercase()).collect();
    let hue = |w: &str| HUES.iter().any(|h| h.0 == w.trim_matches(|c: char| !c.is_alphanumeric()));
    for i in 0..words.len() {
        let mut j = i;
        let mut n = 0;
        while j < words.len() && (hue(&words[j]) || n > 0 && matches!(words[j].as_str(), "and" | "&" | "+" | "with")) {
            n += usize::from(hue(&words[j]));
            j += 1;
            if n > 0 && words[j - 1].ends_with(['.', ';']) {
                break;
            }
        }
        if n >= 2 {
            return words[i..j].iter().filter(|w| hue(w)).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).collect();
        }
    }
    vec![]
}

fn capital(w: &str) -> bool {
    w.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
}

fn spoken(prose: &str) -> Option<String> {
    let mut met: Vec<(String, usize)> = vec![];
    for sentence in prose.split(['.', '!', '?', ':', '\n']) {
        let all: Vec<&str> = sentence.split_whitespace().collect();
        for (i, w) in all.iter().enumerate().skip(1) {
            let name = w.trim_matches(|c: char| !c.is_alphanumeric());
            let low = name.to_lowercase();
            if name.chars().count() < 3 || !name.starts_with(char::is_uppercase) || GENERIC.contains(&low.as_str()) || PLACES.contains(&low.as_str()) || TALL.contains(&low.as_str()) || WIDE.contains(&low.as_str()) {
                continue;
            }
            let before = all[i - 1].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            let sure = ["app", "brand", "company", "shop", "store", "product", "tool", "service", "startup", "cafe", "café", "bakery", "restaurant", "studio", "called", "named", "platform", "website", "site", "business"].contains(&before.as_str());
            match met.iter_mut().find(|m| m.0 == name) {
                Some(m) => m.1 += 1 + usize::from(sure),
                None => met.push((name.to_string(), 1 + usize::from(sure))),
            }
        }
    }
    met.into_iter().filter(|m| m.1 > 1).max_by_key(|m| m.1).map(|m| m.0)
}

fn wished(s: &str) -> bool {
    let words = tokens(s);
    let about = words.iter().any(|w| NOUNS.contains(&w.as_str())) && words.iter().any(|w| ["need", "want", "make", "create", "for", "like", "please"].contains(&w.as_str()));
    let no = words.first().is_some_and(|w| matches!(w.as_str(), "no" | "not" | "don't" | "don’t" | "never" | "avoid" | "without"));
    about || no || words.len() < 2 || s.contains(['"', '“']) || s.split(',').any(|p| only_facts(p.trim().trim_end_matches('.'))) || words.iter().any(|w| ["feel", "feeling", "mood", "vibe", "style"].contains(&w.as_str()))
}

const GIVES: &[&str] = &["sale", "discount", "discounts", "kostenlos", "kostenlose", "kostenloser", "kostenlosen", "gratis", "rabatt", "angebot", "gratuit", "gratuite", "gratuits", "gratuites", "offert", "offerte", "offerts", "offertes", "remise", "descuento", "oferta"];
const CALLS: &[&str] = &["come", "visit", "book", "order", "join", "try", "call", "buy", "save", "komm", "kommt", "kommen", "besuche", "besucht", "besuchen", "bestelle", "bestellt", "bestellen", "buche", "bucht", "buchen", "probiere", "probiert", "probieren", "venez", "visitez", "réservez", "commandez", "essayez", "profitez", "ven", "visita", "visítanos", "reserva", "prueba"];
const DAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "tonight", "montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonnabend", "sonntag", "heute", "morgen", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "aujourd'hui", "demain", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo", "hoy", "mañana"];
const OURS: &[&str] = &["we", "our", "wir", "unser", "unsere", "unseren", "nous", "notre", "nos", "nuestro", "nuestra", "nuestros", "nuestras"];
const SHOWN: &[&str] = &["see", "look", "watch", "follow", "camera", "scene", "shot", "sehen", "schauen", "blicken", "folgen", "kamera", "szene", "voyons", "suivons", "regardons", "caméra", "scène", "vemos", "cámara", "escena", "film", "video", "clip", "spot", "animation"];

fn sentences(prose: &str) -> Vec<&str> {
    let (mut out, mut from) = (vec![], 0);
    for (i, c) in prose.char_indices() {
        let end = i + c.len_utf8();
        if matches!(c, '.' | '!' | '?') && prose[end..].chars().next().is_none_or(char::is_whitespace) {
            out.push(prose[from..end].trim());
            from = end;
        }
    }
    out.push(prose[from..].trim());
    out.retain(|s| s.chars().any(char::is_alphabetic));
    out
}

fn weight(s: &str) -> usize {
    let low = s.to_lowercase().replace('’', "'");
    let all: Vec<&str> = low.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
    let has = |k: &[&str]| all.iter().any(|w| k.contains(w));
    if wished(s) || has(SHOWN) || all.iter().any(|w| noun(w)) {
        return 0;
    }
    let free = all.windows(2).any(|w| w[0] == "free" && w[1] != "fall") && !all.windows(2).any(|w| w[1] == "free" && ["breaks", "flies", "swings", "hangs", "comes", "runs", "rolls", "moves", "sets", "falls", "break", "fly", "swing"].contains(&w[0]));
    let price = low.contains(['€', '$', '£', '%']) && low.contains(|c: char| c.is_ascii_digit()) || all.windows(2).any(|w| w[0].starts_with(|c: char| c.is_ascii_digit()) && ["euro", "euros", "dollars", "pounds", "percent", "prozent"].contains(&w[1]));
    let first = |k: &[&str]| all.first().is_some_and(|w| k.contains(w));
    let sure = 4 * usize::from(free || has(GIVES)) + 3 * usize::from(price) + 3 * usize::from(has(DAYS)) + 2 * usize::from(first(CALLS)) + usize::from(first(OURS));
    if sure == 0 { 0 } else { sure + usize::from(low.contains(|c: char| c.is_ascii_digit())) }
}

fn untold(prose: &[String]) -> Vec<String> {
    let mut all: Vec<(usize, &str)> = prose.iter().flat_map(|p| sentences(p)).map(|s| (weight(s), s)).filter(|x| x.0 > 0).collect();
    all.sort_by_key(|x| std::cmp::Reverse(x.0));
    all.into_iter().take(3).map(|x| cut(x.1, 110)).collect()
}

fn moving(prose: &str) -> String {
    let all: Vec<&str> = prose.split_inclusive(['.', '!', '?']).map(str::trim).filter(|s| s.chars().any(char::is_alphabetic)).collect();
    let kept: Vec<&str> = all.iter().filter(|s| !wished(s)).copied().collect();
    if kept.is_empty() { prose.to_string() } else { kept.join(" ") }
}

fn brand(title: &str, words: &[String]) -> Option<String> {
    if let Some(last) = words.last().map(|w| w.trim_end_matches(['.', '!'])).filter(|w| w.split_whitespace().count() <= 3 && w.split_whitespace().all(capital) && format!(" {} ", plain(title)).contains(&format!(" {} ", plain(w)))) {
        return Some(last.to_string());
    }
    let title = title.split('(').next().unwrap_or(title);
    let piece = title.split([',', ':', '|']).next().and_then(|p| p.split(" - ").next()).and_then(|p| p.split(" – ").next()).and_then(|p| p.split(" — ").next()).unwrap_or(title).trim();
    let all: Vec<&str> = piece.split_whitespace().collect();
    let common = |w: &str| GENERIC.contains(&w.to_lowercase().as_str());
    let said: Vec<String> = words.iter().map(|w| format!(" {} ", plain(w))).collect();
    let spans = (1..=all.len()).rev().flat_map(|n| (0..=all.len() - n).map(move |i| (i, i + n)));
    for (a, b) in spans {
        let own = &all[a..b];
        let outside = all[..a].iter().chain(&all[b..]).all(|w| common(w) || !capital(w));
        let key = plain(&own.join(" "));
        if !outside || own.iter().any(|w| !capital(w)) || common(own[0]) || common(own[own.len() - 1]) || key.len() < 2 || !said.iter().any(|s| s.contains(&format!(" {key} "))) {
            continue;
        }
        let whole = words.iter().rev().filter_map(|w| w.split(['.', '!', '?', ',', ':']).next()).map(str::trim).find(|s| s.split_whitespace().count() <= 3 && s.split_whitespace().all(capital) && format!("{} ", plain(s)).starts_with(&format!("{key} ")));
        return Some(whole.map_or(own.join(" "), str::to_string));
    }
    None
}

fn trimmed(title: &str) -> Option<String> {
    let piece = title.split(['(', ',', '|']).next()?.split(" - ").next()?.split(" – ").next()?.split(" — ").next()?;
    let mut all: Vec<&str> = piece.split_whitespace().collect();
    let common = |w: &&str| GENERIC.contains(&w.trim_matches(':').to_lowercase().as_str());
    while all.last().is_some_and(common) {
        all.pop();
    }
    while all.first().is_some_and(common) {
        all.remove(0);
    }
    (!all.is_empty() && all.len() <= 5).then(|| all.join(" ").trim_end_matches([':', '.']).to_string())
}

fn old_size(part: &str) -> Size {
    let line = labelled(part, "shape").to_lowercase();
    let sized = line.split(|c: char| !(c.is_ascii_digit() || c == 'x' || c == '×')).find_map(|w| w.split_once(['x', '×']).and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))));
    sized.filter(|(a, b)| *a >= 200.0 && *b >= 200.0).unwrap_or(if line.contains("wide") { (1920.0, 1080.0) } else if line.contains("square") { (1080.0, 1080.0) } else { (1080.0, 1920.0) })
}

pub fn shape(s: Size) -> &'static str {
    if s.0 == s.1 { "square" } else if s.0 > s.1 { "wide" } else { "tall" }
}

fn px(s: Size) -> String {
    format!("{}x{}", s.0, s.1)
}

fn cut(s: &str, most: usize) -> String {
    if s.chars().count() > most { format!("{}…", s.chars().take(most - 1).collect::<String>().trim_end()) } else { s.to_string() }
}

fn ask(common: &str, part: &Part, whole: &str) -> Asked {
    let text = if part.text.contains(['„', '«']) { part.text.replace('“', "”").replace(['„', '«'], "“").replace('»', "”") } else { part.text.clone() };
    let mut n = notes(&text);
    let all = notes(common);
    let size = n.size.clone().or(all.size.clone());
    let also = if n.size.is_some() { n.also.clone() } else { all.also.clone() };
    let long = n.long.clone().or(all.long.clone());
    let fits = long.clone().filter(|l| (3.0..=120.0).contains(&l.0));
    let free = n.seen.is_empty();
    let loose = said_facts(&n.prose);
    let lines = if free && n.words.is_empty() { untold(&n.prose) } else { vec![] };
    let seen = if free { std::mem::take(&mut n.prose) } else { std::mem::take(&mut n.seen) }.join(". ").replace("..", ".");
    let mut hues = if n.colours.is_empty() { all.colours.clone() } else { n.colours.clone() };
    if hues.is_empty() && hexes(&text).is_empty() {
        let all = listed(&text);
        hues.extend((!all.is_empty()).then(|| all.join(", ")));
    }
    let none = hexes(&text).is_empty() && hexes(&hues.join(" ")).is_empty();
    let (mut read, mut vague) = (vec![], vec![]);
    for h in &mut hues {
        let (line, r, v) = named_hues(h, none);
        *h = line;
        read.extend(r);
        vague.extend(v);
    }
    let count = { let mut all = hexes(&format!("{text}\n{}", hues.join("\n"))); all.sort(); all.dedup(); all.len() };
    let title = n.title.clone().unwrap_or_default();
    let old = name(&text);
    let ruled = part.number.is_some() && text.trim_start().starts_with("## ") && numbered(text.trim_start().lines().next().unwrap_or("").trim_start_matches(['#', ' ']), false).is_some_and(|f| !f.2);
    let own = n.brand.clone().or(all.brand.clone()).or_else(|| brand(&title, &n.words)).or_else(|| if ruled { Some(old.clone()) } else { trimmed(&title) }).or_else(|| {
        let outside: String = text.split(['"', '“', '”']).step_by(2).collect::<Vec<_>>().join(" ");
        n.words.iter().rev().map(|w| w.trim_end_matches('.')).find(|w| w.split_whitespace().count() <= 2 && w.split_whitespace().all(capital) && outside.contains(w)).map(str::to_string).or_else(|| spoken(&outside))
    }).unwrap_or_default();
    if !own.is_empty() && n.words.len() > 1 && n.words.iter().all(|w| !plain(w).contains(&plain(&own))) {
        let bits: Vec<&str> = text.split(['"', '“', '”']).collect();
        let last = n.words.len() - 1;
        if bits.iter().rposition(|b| b.trim() == n.words[last]).filter(|i| *i > 0).is_some_and(|i| bits[i - 1].contains(&own)) {
            n.words[last] = format!("{own}. {}", n.words[last]);
        }
    }
    let mood = if n.mood.is_empty() { all.mood.join(", ") } else { n.mood.join(", ") };
    let said_size = size.as_ref().map_or((1080.0, 1920.0), |s| s.0);
    let said_long = fits.as_ref().map_or(10.0, |l| l.0);
    let old_words = Some(quoted(&labelled(&text, "words"))).filter(|w| !w.is_empty()).unwrap_or_else(|| quoted(&text));
    let has = |k: &str| { let l = labelled(&text, k); l.contains(':') && l.to_lowercase().contains(k) };
    let same = old == own && old_size(&text) == said_size && seconds_in(&labelled(&text, "length")).unwrap_or(10.0) == said_long && old_words == n.words && (seen.is_empty() || has("seen")) && (mood.is_empty() || has("mood")) && hues.iter().all(|h| text.contains(h.as_str())) && text == part.text;
    let mut rest: Vec<String> = n.prose.iter().chain(&n.aside).chain(&n.lost).cloned().collect();
    let canonical = if same {
        if whole.is_empty() { text.clone() } else { whole.to_string() }
    } else {
        let number = part.number.map_or(String::new(), |n| format!("{n}. "));
        let more = if title.is_empty() || title == own { String::new() } else { format!(" ({})", title.replace(['(', ')'], "")) };
        let mut t = format!("## {number}{own}{more}\n");
        n.purpose.iter().for_each(|p| t += &format!("- **Purpose:** {p}\n"));
        let (a, b) = (if size.is_some() { "" } else { ", assumed" }, if fits.is_some() { "" } else { " (assumed)" });
        t += &format!("- **Shape:** {} ({}{a}).\n- **Length:** {said_long} seconds{b}.\n", shape(said_size), px(said_size));
        if !n.words.is_empty() {
            t += &format!("- **On-screen words, in order:** {}\n", n.words.iter().map(|w| format!("\"{}\"", w.replace('"', "'"))).collect::<Vec<_>>().join(" / "));
        }
        if !mood.is_empty() {
            t += &format!("- **Mood:** {mood}\n");
        }
        let loose: Vec<String> = hexes(&text).into_iter().filter(|h| !hues.iter().any(|l| l.to_lowercase().contains(h.as_str()))).map(|h| format!("#{h}")).collect();
        if !hues.is_empty() || !loose.is_empty() {
            t += &format!("- **Colours:** {}\n", hues.iter().cloned().chain(loose).collect::<Vec<_>>().join(", "));
        }
        if !seen.is_empty() {
            t += &format!("- **What is seen and moves:** {seen}\n");
        }
        rest.iter().for_each(|l| t += &format!("- {l}\n"));
        t
    };
    let mut guessed = vec![];
    if size.is_none() {
        guessed.push("tall 1080x1920, no shape is named (`Shape: square`, `wide`, `9:16` or `1080x1350`)".to_string());
    }
    match (&long, &fits) {
        (None, _) => guessed.push(match lengths(&tokens(&outside(&text)), false).into_iter().next() {
            Some(l) => format!("10 s, because \"{}\" is not clearly the length of the film (`Length: 15 s`)", l.1),
            None => "10 s, no length is named (`Length: 15 s`)".into(),
        }),
        (Some(l), None) => guessed.push(format!("10 s, because start drafts 3 to 120 s and the brief says \"{}\": change the duration of the scenes", l.1)),
        _ => {}
    }
    if n.words.is_empty() {
        guessed.push(format!("no words but {}, the brief has none in quotes (`Words: \"First line\" \"Second line\"`)", if own.is_empty() { "a stand-in name".to_string() } else { format!("\"{own}\"") }));
    }
    if own.is_empty() {
        guessed.push(if n.words.is_empty() { "the name \"Your name\", none is given (`Brand: Harbor`)".into() } else { "the last text as the close, no name is given (`Brand: Harbor`)".to_string() });
    }
    if count == 0 {
        guessed.push("cream, brown and red, no colour is named (`Colours: #101828 #ff6a3d`)".into());
    }
    if !read.is_empty() {
        guessed.push(format!("the colours as {}{}", read.join(", "), if vague.is_empty() { String::new() } else { format!(" ({} only by its base colour)", vague.join(", ")) }));
    }
    if seen.is_empty() {
        guessed.push("no movement, the brief names none (`Moves: a coin drops into a jar.`)".into());
    }
    if !also.is_empty() {
        guessed.push(format!("one shape first; for {} later: `postyframes render film.html --size {}`", also.iter().map(|s| px(*s)).collect::<Vec<_>>().join(" and "), px(also[0])));
    }
    rest.retain(|l| !crate::wish::asks(l) && hexes(l).is_empty() && !l.to_lowercase().contains("same colo"));
    let from = |s: &Option<(f64, String)>| s.as_ref().map_or(String::new(), |l| format!(" (\"{}\")", l.1));
    let said = format!(
        "{}{} {}{}, {said_long} s{}, {} text{}, {count} colour{}{}",
        if own.is_empty() { String::new() } else { format!("\"{own}\", ") },
        shape(said_size), px(said_size), size.as_ref().map_or(String::new(), |s| format!(" (\"{}\")", s.1)),
        from(&fits), n.words.len(), if n.words.len() == 1 { "" } else { "s" }, if count == 1 { "" } else { "s" },
        if seen.is_empty() { String::new() } else { format!(". Moves: \"{}\"", cut(&moving(&seen), 110)) }
    );
    Asked { text: canonical, size: size.map(|s| s.0), long: fits.map(|l| l.0), words: n.words, facts: loose, lines, said, guessed, unused: rest }
}

fn pick(w: &Whole, n: Option<usize>) -> Result<usize, String> {
    let many = w.parts.len();
    if many == 1 {
        return Ok(0);
    }
    let n = n.ok_or(format!("the brief has {many} films. Say which one: `--film 2`"))?;
    w.parts.iter().position(|p| p.number == Some(n)).or((1..=many).contains(&n).then(|| n - 1)).ok_or(format!("the brief has no film {n}, it has {many}"))
}

fn lent(w: &Whole, i: usize) -> String {
    let own = w.parts[i].text.to_lowercase();
    let wants = ["same colo", "same palette", "same look", "same style"].iter().any(|k| own.contains(k)) && hexes(&own).is_empty();
    let from = w.parts[..i].iter().rev().flat_map(|p| p.text.lines()).filter(|l| !hexes(l).is_empty()).map(|l| l.split_once(':').filter(|(k, _)| kind(k.trim_matches(['-', '*', ' ']), false) == Some(Kind::Colours)).map_or(l, |x| x.1).trim_matches(['-', '*', ' '])).next().filter(|_| wants);
    from.map_or(w.common.clone(), |l| format!("{}\nColours: {l}\n", w.common))
}

pub fn one(text: &str, n: Option<usize>) -> Result<Asked, String> {
    let w = split(text);
    let i = pick(&w, n)?;
    Ok(ask(&lent(&w, i), &w.parts[i], if w.parts.len() == 1 { text } else { "" }))
}

pub fn around(text: &str, n: Option<usize>) -> Result<String, String> {
    let w = split(text);
    let i = pick(&w, n)?;
    Ok(format!("{}\n{}", w.common, ask(&lent(&w, i), &w.parts[i], "").text))
}

pub fn apps(text: &str, n: Option<usize>) -> Vec<&'static str> {
    let w = split(text);
    let Ok(i) = pick(&w, n) else { return vec![] };
    let bare = |t: &str| t.replace(['“', '”'], "\"").lines().map(|l| l.split('"').step_by(2).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n");
    let own = crate::zones::meant(&bare(&w.parts[i].text));
    if own.is_empty() { crate::zones::meant(&bare(&w.common)) } else { own }
}

pub fn count(text: &str) -> usize {
    split(text).parts.len()
}

pub fn holds(text: &str, n: usize) -> bool {
    let w = split(text);
    w.parts.iter().any(|p| p.number == Some(n)) || (1..=w.parts.len()).contains(&n)
}

pub fn unsaid(text: &str, n: Option<usize>, film: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let seen = format!(" {} ", on_screen(film));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    let there = |f: &str| seen.match_indices(&f.to_lowercase()).any(|(i, m)| edge(seen[..i].chars().next_back()) && edge(seen[i + m.len()..].chars().next()));
    let a = one(text, n)?;
    let lines: Vec<String> = a.lines.into_iter().filter(|l| !there(l)).collect();
    let facts = a.facts.into_iter().filter(|f| !there(f) && !lines.iter().any(|l| l.contains(f.as_str()))).collect();
    Ok((facts, lines))
}

fn on_screen(film: &str) -> String {
    let (mut out, mut rest) = (String::new(), film);
    while let Some(i) = rest.find('<') {
        out += &rest[..i];
        let tail = &rest[i..];
        let shut = [("<!--", "-->"), ("<style", "</style>"), ("<note", "</note>"), ("<expect", "</expect>")].iter().find(|k| tail.starts_with(k.0)).map_or(">", |k| k.1);
        let end = tail.find(shut).map_or(tail.len(), |k| k + shut.len());
        if tail.starts_with("<ending") {
            out += &format!(" {} ", &tail[..end]);
        } else {
            out.push(' ');
        }
        rest = &tail[end..];
    }
    (out + rest).replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn told(file: &str, text: &str, jobs: &[(Option<usize>, String)]) -> Result<String, String> {
    let many = count(text);
    let mut out = format!("Read from {file}: {many} film{}{}.\n", if many == 1 { "" } else { "s" }, if jobs.len() < many { format!(", {} of them now", jobs.len()) } else { String::new() });
    let mut open = false;
    for (n, to) in jobs {
        let a = one(text, *n)?;
        out += &format!("{to}: {}\n", a.said);
        if !a.guessed.is_empty() {
            open = true;
            out += &format!("  Assumed: {}.\n", a.guessed.join("; "));
        }
        if !a.unused.is_empty() {
            let more = a.unused.len().saturating_sub(5);
            out += &format!("  Not used by start, so do it yourself: {}{}.\n", a.unused.iter().take(5).map(|l| format!("\"{}\"", cut(l, 90))).collect::<Vec<_>>().join("; "), if more > 0 { format!(" and {more} more") } else { String::new() });
        }
    }
    if open {
        out += "If something was read wrongly, write it into the brief as shown, remove the film and run start again.\n";
    }
    Ok(out + "\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_app_of_a_film_is_read_from_its_own_part_first() {
        let two = "# Two films\n\nBoth for TikTok.\n\n## 1. Alder\n- **Shape:** Tall, for Instagram Reels.\n\n## 2. Bun\n- **Shape:** Tall.\n";
        assert_eq!(super::apps(two, Some(1)), ["reels"]);
        assert_eq!(super::apps(two, Some(2)), ["tiktok"]);
        assert_eq!(super::apps("# Bun\n- **Shape:** Tall. For TikTok.\n- **Words:** \"Made for Reels\"\n", None), ["tiktok"]);
        assert!(super::apps("# Bun\n- **Shape:** Tall.\n- **Words:** \"Made for Reels\"\n", None).is_empty());
    }
}
