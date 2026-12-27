use crate::things::value;

pub struct Tag {
    pub label: String,
    pub solid: bool,
    pub part: bool,
    pub open: String,
    pub own: String,
    pub around: Vec<String>,
    words: Vec<String>,
}

pub enum Found {
    None(Vec<String>),
    Camera,
    Words(String),
    Things(String, Vec<usize>),
}

const FRAME: [&str; 29] = ["moves", "morph", "coat", "film", "style", "script", "scene", "audio", "sound", "voice", "let", "mood", "shot", "camera", "world", "set", "defs", "lineargradient", "radialgradient", "clippath", "stop", "filter", "captions", "repeat", "draw", "skin", "next", "expect", "story"];
const PLAIN: [&str; 36] = ["div", "p", "span", "g", "svg", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "section", "header", "footer", "nav", "main", "article", "address", "img", "image", "thing", "icon", "model", "mesh", "group", "path", "rect", "circle", "ellipse", "line", "polygon", "polyline", "curve"];
const SPLIT: [&str; 14] = [", ", "; ", ": ", " and ", " while ", " then ", " as ", " until ", " when ", " before ", " after ", " but ", " so ", " which "];
const PLACE: [&str; 25] = ["round", "of", "on", "in", "into", "with", "from", "at", "by", "under", "over", "inside", "beside", "near", "behind", "above", "below", "to", "onto", "across", "through", "off", "around", "along", "between"];
const EMPTY: [&str; 64] = ["and", "then", "while", "as", "but", "so", "when", "until", "a", "an", "the", "its", "their", "his", "her", "this", "that", "these", "those", "it", "they", "he", "she", "one", "two", "three", "four", "five", "six", "each", "every", "both", "all", "another", "other", "first", "second", "last", "is", "are", "be", "has", "have", "just", "next", "now", "once", "again", "also", "slowly", "up", "down", "out", "away", "in", "big", "small", "large", "new", "whole", "left", "right", "top", "bottom"];
const LOOSE: [&str; 25] = ["seconds", "two", "three", "four", "five", "six", "first", "second", "last", "once", "again", "slowly", "big", "small", "large", "whole", "left", "right", "top", "bottom", "behind", "above", "below", "under", "over"];
const POINTS: [&str; 7] = ["a", "an", "the", "its", "their", "two", "three"];
const TEXT: [&str; 8] = ["word", "words", "headline", "title", "text", "letter", "letters", "sentence"];

fn same(a: &str, b: &str) -> bool {
    let one = |x: &str| [x.strip_suffix("ies").map(|s| format!("{s}y")), x.strip_suffix("ves").map(|s| format!("{s}f")), x.strip_suffix("es").map(str::to_string), x.strip_suffix('s').map(str::to_string), Some(x.to_string())];
    let b = one(b);
    one(a).iter().flatten().any(|x| x.len() > 1 && b.iter().flatten().any(|y| x == y))
}

fn split(v: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut low = false;
    for c in v.chars() {
        if !c.is_alphabetic() || (c.is_uppercase() && low) {
            out.push(String::new());
        }
        low = c.is_lowercase();
        if c.is_alphabetic() {
            let end = out.len() - 1;
            out[end].extend(c.to_lowercase());
        }
    }
    out.retain(|w| w.len() > 1);
    out
}

fn rules(src: &str, label: &str) -> String {
    let mut out = String::new();
    for sheet in src.split("<style").skip(1).filter_map(|s| s.split("</style>").next()) {
        for (i, _) in sheet.match_indices(label) {
            let rest = &sheet[i + label.len()..];
            if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            if let (Some(a), Some(b)) = (rest.find('{'), rest.find('}')) {
                if a < b {
                    out += &rest[a..b];
                }
            }
        }
    }
    out
}

pub fn tags(src: &str) -> Vec<Tag> {
    let mut out: Vec<Tag> = vec![];
    let mut open: Vec<(String, String, usize)> = vec![];
    let mut at = 0;
    while let Some(i) = src[at..].find('<').map(|i| at + i) {
        let rest = &src[i + 1..];
        if let Some(name) = rest.strip_prefix('/').map(|r| r.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase()) {
            if let Some(k) = open.iter().rposition(|o| o.0 == name) {
                for (_, _, start) in open.drain(k..) {
                    if let Some(t) = out.iter_mut().find(|t| t.own.is_empty() && t.around.first().is_some_and(|a| *a == format!("@{start}"))) {
                        t.own = src[start..i].to_string();
                    }
                }
            }
            at = i + 2;
            continue;
        }
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            at = i + 1;
            continue;
        }
        let Some(end) = crate::parts::tag_end(&src[i..]).map(|e| i + e + 1) else { break };
        let head = &src[i..end];
        let name = rest.split(|c: char| !c.is_alphanumeric() && c != '-').next().unwrap_or("").to_lowercase();
        at = end;
        if name == "script" || name == "style" {
            at = src[end..].find(&format!("</{name}")).map_or(src.len(), |e| end + e);
        }
        let shut = head.ends_with("/>");
        if !FRAME.contains(&name.as_str()) {
            let attrs = head[1 + name.len()..].trim_end_matches('>').trim_end_matches('/');
            let mut words: Vec<String> = ["id", "class", "join", "alt"].iter().filter_map(|k| value(attrs, k)).flat_map(split).collect();
            if matches!(name.as_str(), "thing" | "icon") {
                words.extend(value(attrs, "name").into_iter().flat_map(split));
            }
            if let Some(file) = value(attrs, "src") {
                words.extend(split(file.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("")));
            }
            if !PLAIN.contains(&name.as_str()) {
                words.push(name.clone());
            }
            let label = value(attrs, "id").map(|v| format!("#{v}")).or_else(|| value(attrs, "class").and_then(|c| c.split_whitespace().next()).map(|c| format!(".{c}"))).unwrap_or_else(|| name.clone());
            let around = std::iter::once(format!("@{i}")).chain(open.iter().map(|o| o.1.clone())).collect();
            out.push(Tag { solid: open.iter().any(|o| o.0 == "world"), part: crate::parts::NAMES.contains(&name.as_str()), open: head.to_string(), own: if shut { head.to_string() } else { String::new() }, around, words, label });
        }
        if !shut {
            open.push((name, head.to_string(), i));
        }
    }
    for t in &mut out {
        if t.own.is_empty() {
            t.own = t.open.clone();
        }
        if t.label.starts_with(['#', '.']) {
            t.own += &rules(src, &t.label);
        }
        t.around.remove(0);
    }
    out
}

fn drop_of(before: Option<&str>, word: Option<&str>, of: Option<&str>, what: Option<&str>) -> bool {
    before.is_some_and(|w| POINTS.contains(&w)) && matches!(word, Some("drop" | "drops")) && of == Some("of") && !what.is_some_and(|w| w.contains(|c: char| c.is_ascii_digit()))
}

fn clause(before: &str, verb: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut cuts: Vec<usize> = SPLIT.iter().flat_map(|s| before.match_indices(s).map(|(i, _)| i + s.len()).collect::<Vec<_>>()).collect();
    cuts.push(0);
    cuts.sort_unstable();
    for from in cuts.into_iter().rev() {
        let all: Vec<&str> = before[from..].split(|c: char| !(c.is_alphanumeric() || "@'’-".contains(c))).filter(|w| !w.is_empty()).collect();
        let part = |i: usize| drop_of(i.checked_sub(1).map(|k| all[k]), Some(all[i]), all.get(i + 1).copied(), all.get(i + 2).copied());
        let good = |i: usize| { let w = all[i]; w.starts_with('@') || part(i) || (w.len() > 1 && !EMPTY.contains(&w) && !PLACE.contains(&w) && !w.ends_with("ly") && !w.ends_with("'s") && !w.ends_with("’s") && !verb(w)) };
        let stop = (0..all.len()).position(|i| PLACE.contains(&all[i]) && (0..i).any(good) && !(i > 0 && part(i - 1))).unwrap_or(all.len());
        let mut at: Vec<usize> = (0..stop).rev().filter(|i| good(*i)).collect();
        at.sort_by_key(|i| !part(*i));
        let found: Vec<String> = at.iter().map(|i| all[*i].to_string()).collect();
        let deed = from > 0 && found.len() == 1 && found[0].ends_with(['s', 'd', 'g']) && !all.iter().any(|w| POINTS.contains(w) || w.starts_with('@'));
        if !found.is_empty() && !deed {
            return found;
        }
    }
    vec![]
}

fn object(after: &str, verb: &dyn Fn(&str) -> bool) -> Vec<String> {
    let all: Vec<&str> = after.trim_start().split(|c: char| c.is_whitespace() || ",.;:".contains(c)).skip(1).collect();
    if !all.first().is_some_and(|w| POINTS.contains(w) || w.starts_with('@')) {
        return vec![];
    }
    all.iter().take_while(|w| !w.is_empty() && !PLACE.contains(w) && !["and", "while", "then", "as", "until"].contains(w)).filter(|w| w.starts_with('@') || !EMPTY.contains(w) && !verb(w)).map(|w| w.to_string()).collect::<Vec<_>>().into_iter().rev().collect()
}

pub fn subjects(sentence: &str, at: usize, verb: &dyn Fn(&str) -> bool) -> [Vec<String>; 2] {
    [clause(&sentence[..at], verb), object(&sentence[at..], verb)]
}

pub fn verb_at(s: &str, verb: &str) -> Option<usize> {
    let all: Vec<usize> = s.match_indices(verb).map(|m| m.0).filter(|i| {
        let from = if verb.starts_with(' ') { *i + 1 } else { s[..*i].rfind(|c: char| !c.is_alphabetic()).map_or(0, |k| k + s[k..].chars().next().map_or(1, char::len_utf8)) };
        let word = s[from..].trim_start().split(|c: char| !c.is_alphabetic()).next().unwrap_or("").trim_end_matches('s');
        let noun = (word.ends_with("er") && !verb.trim_end_matches('s').ends_with("er")) || matches!(word, "building" | "country" | "popular" | "popcorn" | "rolling");
        let mut after = s[from..].split_whitespace();
        let water = drop_of(s[..from].split_whitespace().next_back(), after.next(), after.next(), after.next());
        (verb.starts_with(' ') || from == *i) && !noun && !water
    }).collect();
    all.iter().find(|i| **i > 0).or(all.first()).copied()
}

pub fn find(words: &[String], quotes: &[String], tags: &[Tag]) -> Found {
    for w in words {
        if let Some(q) = w.strip_prefix('@').and_then(|n| n.parse::<usize>().ok()).and_then(|n| quotes.get(n)) {
            return Found::Words(q.clone());
        }
        if ["camera", "view", "shot"].contains(&w.as_str()) {
            return Found::Camera;
        }
        let ends = |t: &String| w.len() > 2 && t.len() > w.len() && t.ends_with(w.as_str());
        let hit: Vec<usize> = tags.iter().enumerate().filter(|(_, t)| t.words.iter().any(|x| same(x, w) || ends(x))).map(|x| x.0).collect();
        if !hit.is_empty() {
            return Found::Things(w.clone(), hit);
        }
        if TEXT.contains(&w.as_str()) {
            return Found::Words(String::new());
        }
    }
    Found::None(words.iter().filter(|w| !w.starts_with('@')).take(3).cloned().collect())
}

pub fn sorted(bit: &str, tags: &[Tag], known: &dyn Fn(&str) -> bool) -> [Vec<String>; 3] {
    let [mut named, mut rest, mut loose]: [Vec<String>; 3] = Default::default();
    for w in bit.split(|c: char| !(c.is_alphanumeric() || "@'’-:.$€£%".contains(c))).map(|w| w.trim_matches([':', '.', '-', '\'', '’'])) {
        if LOOSE.contains(&w) || w.contains(|c: char| c.is_ascii_digit()) && !w.starts_with('@') && !known(w) {
            if !loose.iter().any(|l| l == w) { loose.push(w.to_string()) }
            continue;
        }
        if w.is_empty() || w.starts_with('@') || EMPTY.contains(&w) || PLACE.contains(&w) || known(w) {
            continue;
        }
        match find(&[w.to_string()], &[], tags) {
            Found::Things(_, hit) => {
                let label = &tags[hit[0]].label;
                let said = if label.starts_with(['#', '.']) { format!("{w} ({label})") } else { format!("{w} (<{label}>)") };
                if !named.contains(&said) { named.push(said) }
            }
            Found::None(_) if !rest.iter().any(|r| r == w) => rest.push(w.to_string()),
            _ => {}
        }
    }
    [named, rest, loose]
}

pub fn drives(tag: &Tag, wanted: &[&str]) -> (Vec<String>, Vec<String>) {
    let still = ["pos", "turn", "scale", "size", "opacity", "color", "power", "from", "to"];
    let mut hit = vec![];
    let mut other = vec![];
    for head in std::iter::once(&tag.open).chain(tag.around.iter().filter(|a| a.starts_with("<group"))) {
        let bare = head.split('"').step_by(2).flat_map(|x| x.split(|c: char| c.is_whitespace() || "=/>".contains(c)));
        hit.extend(bare.filter(|w| ["lands", "falls", "push"].contains(w) && wanted.iter().any(|x| ["pos", "turn"].contains(x))).map(|w| value(head, w).map_or(w.to_string(), |v| format!("{w}=\"{v}\""))));
        for (i, _) in head.match_indices("=\"") {
            let name = head[..i].rsplit(char::is_whitespace).next().unwrap_or("");
            let v = value(head, name).unwrap_or("");
            if v.contains('{') || name == "play" {
                let said = format!("{name}=\"{v}\"");
                if wanted.contains(&name) || !still.contains(&name) { hit.push(said) } else { other.push(said) }
            }
        }
    }
    (hit, other)
}
