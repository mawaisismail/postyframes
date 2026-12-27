use crate::{draw, film::{Film, Kind}};
use vello_cpu::kurbo::Rect;

const MOVES: [(&str, &[&str], &[&str]); 13] = [
    ("falls or drops", &["fall", "drop", "rains", "raining", "crumbl", "tumbl", "sinks", "sinking", "lowers", "lowered"], &["px down", "move down"]),
    ("pours", &["pour"], &["turns", "swings", "turning", "px down", "move down"]),
    ("rises", &["rise", "rising", "float", "lift", "climb", "slides up", "slide up", "drift upward", "grows up"], &["px up", "move up"]),
    ("moves sideways", &["slide", "skid", "sweep", "flies across", "fly across", "glide", "swipe", "to the side", "from the left", "from the right", "races", "racing"], &["px left", "px right", "move left", "move right"]),
    ("rolls", &["roll"], &["turns", "turning"]),
    ("spins", &["spins in", "spins on", "spins once", "spinning", "rotat", "whirl", " spin "], &["turns", "turning"]),
    ("swings, hinges or flips", &["swing", "hinge", "hinging", "flip", "tilt", "wobbl", "sway", "rocks", "rocking"], &["turns", "swings", "turning"]),
    ("grows, shrinks or pops", &["grow", "shrink", "pop", "pulse", "squeez", "scale", "overshoot", "expand", "swell", "bobs", "bobbing"], &["grows", "shrinks", "opens up", "goes past and comes back", "bounces"]),
    ("bounces or shakes", &["bounc", "shake", "shaking", "jolt", "lands", "landing", "landed"], &["goes past and comes back", "bounces", "px down"]),
    ("builds from pieces", &["build", "assembl", "gather", "burst", "scatter", "break"], &["parts"]),
    ("draws itself", &["draws itself", "draw itself", "draws in", "traces", "writes itself"], &["animation: draw", "draw="]),
    ("becomes another shape", &["becomes", "turns into", "morph", "transform"], &["morph"]),
    ("counts", &["count", "ticks up", "climb to"], &["count"]),
];

const CUTS: &[&str] = &[", ", ": ", " and ", " then ", " while ", " as ", " until ", " before ", " after ", " when ", " but "];
const NOUN: &[&str] = &["the", "a", "an", "of", "its", "their", "his", "her", "our", "your", "with", "on", "in", "by", "from", "at", "into", "onto", "over", "under", "behind", "between", "these", "those", "some", "many", "both", "all", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "no"];
const STILL: &[&str] = &["is", "was", "has", "this", "its", "his", "as", "us", "yes", "plus", "less", "always", "across", "towards", "upwards", "downwards", "sideways", "backwards", "forwards", "besides", "perhaps", "stands", "sits", "stays", "shows", "holds", "rests", "waits", "lies", "looks", "remains", "keeps", "seconds", "nothing", "something", "everything", "during", "evening", "morning", "standing"];
const DEEDS: &[&str] = &["open", "close", "shut", "fold", "unfold", "settle", "stamp", "turn", "change", "tear", "split", "spin", "fill", "empty", "fly", "zoom", "blink", "flash", "glow", "fade", "appear", "vanish", "disappear", "melt", "burn", "crack", "stretch", "bend", "twist", "wave", "jump", "hop", "run", "walk", "push", "pull", "press", "type", "draw", "write", "peel", "wrap", "unwrap", "cut", "slice", "stack", "spread", "wipe", "reveal", "shine", "flicker", "explode", "dissolve", "blow", "hit", "crash", "meet", "leave", "enter", "arrive", "move", "shift", "orbit", "circle", "pan", "drip", "flow", "splash", "shatter", "snap", "click", "toss", "throw", "catch"];

const KINDS: &[&str] = &["large", "big", "small", "tiny", "huge", "tall", "short", "long", "wide", "thin", "thick", "bold", "warm", "cool", "cold", "hot", "bright", "dark", "pale", "deep", "soft", "hard", "flat", "round", "square", "clean", "clear", "simple", "plain", "strong", "calm", "quiet", "loud", "fresh", "new", "old", "real", "fine", "sharp", "smooth", "rough", "fast", "slow", "high", "low", "red", "blue", "green", "yellow", "orange", "pink", "purple", "black", "white", "grey", "gray", "brown", "navy", "gold", "silver", "pastel", "modern", "neon", "main", "other", "more", "few", "several", "different", "same"];

fn describes(w: &str, before: &str, known: bool) -> bool {
    let ends = |all: &[&str]| w.len() > 4 && !w.ends_with("ly") && all.iter().any(|e| w.ends_with(e));
    let first = !["the", "a", "an"].contains(&before);
    KINDS.contains(&w) && (first || !known) || first && !known && (w.contains('-') || ends(&["ed", "y", "ful", "ish", "ic", "ive", "ous", "al"]))
}

const WAYS: &[&str] = &["down", "up", "away", "off", "out", "over", "apart", "open", "shut", "back", "around", "round", "together", "along", "again", "once", "twice", "into", "onto", "through", "across", "towards", "toward", "past", "aside", "sideways", "backwards", "forwards", "upwards", "downwards", "left", "right", "the", "a", "an", "its", "his", "her", "their", "itself", "themselves"];

fn leads(words: &[&str]) -> bool {
    match words {
        [_] => true,
        [_, next, rest @ ..] => WAYS.contains(next) || next.len() > 3 && next.ends_with("ly") || rest.first().is_some_and(|w| !w.starts_with('@') && w.contains(|c: char| c.is_ascii_digit())),
        [] => false,
    }
}

fn deed(part: &str) -> bool {
    let words: Vec<&str> = part.split(|c: char| !c.is_alphanumeric() && !"'’@-".contains(c)).filter(|w| w.contains(char::is_alphanumeric)).collect();
    words.iter().enumerate().any(|(i, w)| {
        let back = |n: usize| i.checked_sub(n).map_or("", |k| words[k]);
        let before = back(1);
        let ends = |e: &str, most: usize| w.len() > most && w.ends_with(e);
        let known = DEEDS.contains(w) || w.strip_suffix('s').is_some_and(|w| DEEDS.contains(&w));
        let form = known || (i > 0 || leads(&words)) && ends("s", 3) && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("'s") && !w.ends_with("’s") || ends("ing", 5) || ends("ed", 3) && ["is", "are", "gets", "get", "be"].contains(&before);
        form && !w.starts_with('@') && !STILL.contains(w) && !NOUN.contains(&before) && (w.ends_with("ing") || w.ends_with("ed") || !describes(before, back(2), known))
    })
}

fn commission(s: &str) -> bool {
    let mut parts = s.split(',');
    let order: Vec<&str> = parts.next().unwrap_or("").split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).collect();
    let said = order.join(" ");
    let Some(rest) = ["make", "create", "please make", "please create", "i need", "we need", "i want", "we want"].iter().find_map(|h| said.strip_prefix(h)?.strip_prefix(' ')) else { return false };
    let rest: Vec<&str> = rest.split(' ').collect();
    let Some(at) = rest.iter().position(|w| ["video", "film", "advert", "ad", "animation", "clip", "reel"].contains(w)) else { return false };
    ["a", "an", "one"].contains(&rest[0])
        && !rest[..at].iter().any(|w| ["in", "on", "for", "the"].contains(w))
        && rest.get(at + 1).is_none_or(|w| ["for", "about"].contains(w))
        && !rest[at + 1..].iter().any(|w| ["where", "which", "that", "showing", "shows", "of", "with", "as", "and", "when"].contains(w))
        && parts.all(|p| p.split_whitespace().count() <= 2)
}

fn moving(part: &str) -> Vec<&str> {
    let keys = ["move", "seen", "motion", "action"];
    let has = |l: &str| { let l = l.to_lowercase(); keys.iter().any(|k| l.contains(k)) };
    let main = part.lines().filter(|l| has(l)).max_by_key(|l| l.len()).unwrap_or("");
    let label = |l: &str| l.split_once(':').is_some_and(|x| !l.starts_with('#') && !x.0.contains(['"', '“']) && has(x.0));
    part.lines().filter(|l| std::ptr::eq(*l, main) && !l.is_empty() || label(l)).collect()
}

fn moves(part: &str) -> String {
    let value = |l: &str| l.split_once(":**").map_or(l, |b| b.1).trim().to_string();
    moving(part).into_iter().map(value).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(". ")
}

fn draws_up(own: &str) -> bool {
    let drawn = ["animation: draw", "animation:draw", " draw=\""].iter().any(|m| own.contains(m)) && !own.contains("reverse");
    drawn && own.split(" d=\"").skip(1).filter_map(|d| vello_cpu::kurbo::BezPath::from_svg(d.split('"').next()?).ok()).any(|p| {
        let ends: Vec<f64> = p.elements().iter().filter_map(|e| e.end_point()).map(|p| p.y).collect();
        ends.len() > 1 && ends[0] - ends[ends.len() - 1] > 1.0
    })
}

pub fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() || "$%€£".contains(c) {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') && !",.'’".contains(c) {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

pub fn quoted(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(i) = rest.find(['"', '“']) {
        let tail = &rest[i + rest[i..].chars().next().map_or(1, char::len_utf8)..];
        let Some(j) = tail.find(['"', '”']) else { break };
        let said = tail[..j].trim();
        if !said.is_empty() && said.chars().count() <= 70 && !out.iter().any(|o| o == said) {
            out.push(said.to_string());
        }
        rest = &tail[j + tail[j..].chars().next().map_or(1, char::len_utf8)..];
    }
    out
}

fn in_order(at: &[Option<f64>]) -> Vec<usize> {
    let mut best: Vec<(usize, usize)> = vec![(0, usize::MAX); at.len()];
    for i in 0..at.len() {
        let Some(t) = at[i] else { continue };
        let up = (0..i).filter(|k| at[*k].is_some_and(|b| b <= t + 0.35)).max_by_key(|k| (best[*k].0, std::cmp::Reverse(*k)));
        best[i] = up.map_or((1, usize::MAX), |k| (best[k].0 + 1, k));
    }
    let mut out = vec![];
    let mut k = (0..at.len()).filter(|k| best[*k].0 > 0).max_by_key(|k| best[*k].0);
    while let Some(i) = k {
        out.push(i);
        k = Some(best[i].1).filter(|u| *u != usize::MAX);
    }
    out.reverse();
    out
}

pub fn section(brief: &str, pick: Option<usize>) -> Result<String, String> {
    crate::asked::one(brief, pick).map(|a| a.text)
}

const MOST: usize = 8;
const HIDES: &str = "a box with overflow: hidden hides it";

#[derive(Default)]
pub struct Passing {
    pub text: String,
    pub words: Vec<(usize, usize, Option<(f64, f64)>)>,
}

impl Passing {
    pub fn add(&mut self, text: &str, t: f64, all: &[(usize, usize, f64)]) {
        if self.text != text {
            (self.text, self.words) = (text.to_string(), all.iter().map(|w| (w.0, w.1, None)).collect());
        }
        for (own, _) in self.words.iter_mut().zip(all).filter(|(_, n)| n.2 > 0.97) {
            own.2 = Some((own.2.map_or(t, |o| o.0), t));
        }
    }

    pub fn said(&self) -> String {
        crate::spot::kept(&self.text, self.words.iter().map(|w| (w.0, w.1, w.2.is_some())))
    }

    pub fn phrase(&self, key: &str) -> Option<(f64, f64)> {
        let words: Vec<(String, Option<(f64, f64)>)> = self.words.iter().flat_map(|w| plain(&self.text[w.0..w.1]).split_whitespace().map(|p| (p.to_string(), w.2)).collect::<Vec<_>>()).collect();
        let want: Vec<&str> = key.split_whitespace().collect();
        if want.is_empty() {
            return None;
        }
        words.windows(want.len()).filter(|w| w.iter().zip(&want).all(|(a, b)| a.0 == *b)).find_map(|w| {
            let times: Vec<(f64, f64)> = w.iter().map(|x| x.1).collect::<Option<_>>()?;
            times.windows(2).all(|p| p[0].0 <= p[1].0).then(|| (times[0].0, times[times.len() - 1].1))
        })
    }
}

pub fn brief(film: &Film, src: &str, text: &str, pick: Option<usize>) -> Result<(String, bool), String> {
    let asked = crate::asked::one(text, pick)?;
    let part = asked.text;
    let (mut out, mut fine) = (String::new(), true);
    out += &format!("{}\n", part.lines().next().unwrap_or("").trim_start_matches('#').trim());
    if let Some(size) = asked.size.filter(|s| crate::asked::shape(*s) != crate::asked::shape((film.w as f64, film.h as f64))) {
        fine = false;
        out += &format!("error  the brief asks for a {} film, this one is {}×{}\n", crate::asked::shape(size), film.w, film.h);
    }
    if let Some(l) = asked.long.filter(|l| (film.dur - l).abs() > l * 0.2 + 0.5) {
        fine = false;
        out += &format!("error  the brief asks for about {l} s, this film is {:.1} s\n", film.dur);
    }
    let words = asked.words;
    let step = 0.1;
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let mut seen: Vec<(Option<f64>, f64)> = vec![(None, 0.0); words.len()];
    let keys: Vec<String> = words.iter().map(|w| plain(w)).collect();
    let mut passing: std::collections::BTreeMap<(usize, usize), Passing> = Default::default();
    let mut behind = vec![false; words.len()];
    let mut t = 0.0;
    while t < film.end() {
        let shot = draw::shot(film, t);
        let mut all: Vec<(f64, f64, String, String, bool)> = vec![];
        for (i, f) in shot.facts.iter().enumerate() {
            let n = &film.scenes[f.scene].nodes[f.node];
            match &n.kind {
                Kind::Text(x) if f.opacity > 0.3 && !f.ink.is_empty() => {
                    let x = n.text(t - film.scenes[f.scene].start).unwrap_or(x);
                    if f.rect.intersect(frame).area() > f.rect.area() * 0.5 {
                        all.push((f.rect.y0, f.rect.x0, plain(&x.words), plain(&x.words), false));
                    }
                    if !crate::spot::stands(film, &shot, i) {
                        continue;
                    }
                    let part = crate::spot::shares(film, &shot, i, x);
                    if let Some(part) = &part {
                        passing.entry((f.scene, f.node)).or_default().add(&x.words, t, part);
                    }
                    let said = plain(&part.map_or(x.words.clone(), |p| crate::spot::kept(&x.words, p.into_iter().map(|w| (w.0, w.1, w.2 > 0.5)))));
                    all.push((f.rect.y0, f.rect.x0, said.clone(), said, true));
                }
                Kind::Drawing(d) => {
                    for w in f.words.iter().filter(|w| w.3 > 0.3 && w.1.intersect(frame).area() > w.1.area() * 0.5) {
                        if let Some(said) = &d.pieces[w.0].word {
                            let (shown, ends) = match d.pieces[w.0].live.as_deref() {
                                Some(crate::vector::Alive::Text { words: Some(live), .. }) => {
                                    let local = t - film.scenes[f.scene].start;
                                    let slots = d.slots(local);
                                    let end = film.reads(&film.scenes[f.scene]);
                                    let last = d.slots(end);
                                    (live.said(&said.0, &crate::formula::Now { t: local, u: 0.0, slots: &slots }), live.said(&said.0, &crate::formula::Now { t: end, u: 0.0, slots: &last }))
                                }
                                _ => (said.0.clone(), said.0.clone()),
                            };
                            all.push((w.1.y0, w.1.x0, plain(&shown), plain(&ends), false));
                            if crate::spot::open(film, &shot, i, w.1) > 0.5 {
                                all.push((w.1.y0, w.1.x0, plain(&shown), plain(&ends), true));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        all.sort_by(|a, b| (a.0 / 20.0).round().total_cmp(&(b.0 / 20.0).round()).then(a.1.total_cmp(&b.1)));
        let both = |seen: bool| {
            let own = || all.iter().filter(move |a| a.4 == seen);
            [own().map(|a| a.2.as_str()).collect::<Vec<_>>(), own().map(|a| a.3.as_str()).collect()].map(|w| format!(" {} ", w.join(" ")))
        };
        let (open, whole) = (both(true), both(false));
        for (i, k) in keys.iter().enumerate() {
            let holds = |lines: &[String]| lines.iter().any(|joined| {
                let mut joined = joined.clone();
                for o in keys.iter().filter(|o| o.len() > k.len() && format!(" {o} ").contains(&format!(" {k} "))) {
                    joined = joined.replace(&format!(" {o} "), "  ");
                }
                joined.contains(&format!(" {k} ")) || (k.len() >= 3 && joined.replace(' ', "").contains(&k.replace(' ', "")))
            });
            behind[i] |= holds(&whole);
            if holds(&open) {
                seen[i].0.get_or_insert(t);
                seen[i].1 += step;
            }
        }
        t += step;
    }
    let singly: Vec<bool> = keys.iter().zip(seen.iter_mut()).map(|(k, s)| {
        let found = passing.values().filter(|_| s.0.is_none()).find_map(|p| p.phrase(k));
        if let Some((from, to)) = found {
            *s = (Some(from), to + step - from);
        }
        found.is_some()
    }).collect();
    let mut hidden = false;
    let kept = in_order(&seen.iter().map(|s| s.0).collect::<Vec<_>>());
    for (i, w) in words.iter().enumerate() {
        match seen[i].0 {
            None if behind[i] => {
                hidden = true;
                out += &format!("warning  \"{w}\" is never on screen: {HIDES}. The brief asks for these exact words\n");
            }
            None => {
                fine = false;
                out += &format!("error  \"{w}\" is never on screen. The brief asks for these exact words\n");
            }
            Some(at) => {
                let need = if crate::lang::foreign("", w) { crate::lang::time(&film.lang, w) } else { 0.25 * w.split_whitespace().count() as f64 }.max(0.7);
                let after = kept.iter().rev().find(|k| **k < i).filter(|k| seen[**k].0.is_some_and(|b| at + 0.35 < b));
                let ahead = kept.iter().find(|k| **k > i).filter(|k| seen[**k].0.is_some_and(|b| b + 0.35 < at));
                let note = if let Some(k) = ahead.filter(|_| !kept.contains(&i)) {
                    format!("  warning: the brief puts it before \"{}\", which comes {:.1} s before it here", words[*k], at - seen[*k].0.unwrap_or(at))
                } else if let Some(k) = after.filter(|_| !kept.contains(&i)) {
                    format!("  warning: the brief puts it after \"{}\", which comes {:.1} s after it here", words[*k], seen[*k].0.unwrap_or(at) - at)
                } else if i + 1 == words.len() && words.len() > 1 && seen[i].1 < 1.5 {
                    format!("  warning: these are the closing words and they are on screen for only {:.1} s. Hold the close at least 1.5 s, large and still", seen[i].1)
                } else if seen[i].1 < need { format!("  warning: on screen for only {:.1} s, too short to read", seen[i].1) } else { String::new() };
                out += &format!("ok     \"{w}\" from {at:.1} s, on screen {:.1} s{}{note}\n", seen[i].1, if singly[i] { ", shown word by word in a moving box, never whole" } else { "" });
            }
        }
    }
    for hex in part.split('#').skip(1).filter_map(|h| h.get(..6)).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()) && text.to_lowercase().contains(&h.to_lowercase())) {
        if !src.to_lowercase().contains(&format!("#{}", hex.to_lowercase())) {
            out += &format!("warning  the brief's colour #{hex} is not used in the film\n");
        }
    }
    crate::tell::note(film);
    let moved = crate::tell::MOVED.take();
    let tags = crate::named::tags(src);
    let body = moves(&part);
    let (mut missing, mut unnamed, mut open, mut unknown) = (0, 0, 0, 0);
    let mut judged = 0;
    let mut from = 0.0;
    let mut used: Vec<usize> = vec![];
    let mut spare: Vec<String> = vec![];
    let mut pieces: Vec<String> = vec![];
    let mut sizes: Vec<String> = vec![];
    let mut told: Vec<String> = vec![];
    let on = shown(film);
    let mut before: Vec<String> = vec![];
    if !body.is_empty() {
        out += "\nMovements the brief names, in its order, and what the thing it names does in the film:\n";
    }
    for sentence in body.split(". ").flat_map(|s| s.split("; ")).map(str::trim).filter(|s| s.len() > 2) {
        let quotes = quoted(sentence);
        let s = quotes.iter().enumerate().fold(sentence.to_string(), |s, (i, q)| s.replace(q.as_str(), &format!("@{i}"))).to_lowercase().replace(['"', '“', '”'], "");
        let starts = |v: &str| crate::named::verb_at(&s, v);
        let verb = |w: &str| MOVES.iter().any(|m| m.1.iter().any(|v| w.starts_with(v.trim())));
        let mut read = vec![];
        let mut order: Vec<_> = MOVES.iter().filter_map(|m| m.1.iter().filter_map(|v| starts(v)).min().map(|at| (at, m))).collect();
        order.sort_by_key(|o| o.0);
        if order.is_empty() && commission(&s) {
            continue;
        }
        for (at, (name, _, marks)) in order {
            if at == 0 && s.starts_with("drops ") && MOVES.iter().flat_map(|m| m.1.iter()).filter_map(|v| starts(v)).any(|i| i > 0) {
                continue;
            }
            read.push(at);
            let [who, what] = crate::named::subjects(&s, at, &verb);
            let who = if who.is_empty() && what.is_empty() { before.clone() } else { who };
            if !who.is_empty() {
                before = who.clone();
            }
            let fits = |m: &crate::tell::Moved| {
                let low = m.what.to_lowercase();
                let big = *name != "rolls" && *name != "spins" || m.what.split("turns ").nth(1).and_then(|d| d.split('°').next()).and_then(|d| d.parse::<f64>().ok()).is_some_and(|d| d.abs() >= 170.0) || low.contains("turning");
                marks.iter().any(|m| low.contains(m)) && big
            };
            let pick = |of: &dyn Fn(&crate::tell::Moved) -> bool| {
                let all: Vec<usize> = (0..moved.len()).filter(|i| of(&moved[*i])).collect();
                all.iter().find(|i| moved[**i].from >= from - 0.6 && !used.contains(i)).or(all.first()).copied()
            };
            let found = [crate::named::find(&who, &quotes, &tags), crate::named::find(&what, &quotes, &tags)];
            if let [crate::named::Found::None(_), crate::named::Found::Things(..) | crate::named::Found::Words(_)] = &found {
                before = what.clone();
            }
            let (mut done, mut line, mut near, mut called) = (false, None, String::new(), String::new());
            let mut seen: Option<(String, String)> = None;
            let mut lost: Vec<String> = vec![];
            for f in found {
                if done || (called.starts_with("the camera") && matches!(f, crate::named::Found::None(_))) {
                    break;
                }
                let is: Box<dyn Fn(&crate::tell::Moved) -> bool> = match f {
                    crate::named::Found::None(l) => {
                        lost.extend(l.into_iter().filter(|_| lost.is_empty() && called.is_empty()).collect::<Vec<_>>());
                        continue;
                    }
                    crate::named::Found::Camera => {
                        called = "the camera".into();
                        near = src.match_indices("<shot ").chain(src.match_indices("<camera ")).take(4).filter_map(|(i, _)| Some(src[i..i + src[i..].find('>')? + 1].to_string())).collect::<Vec<_>>().join(" ");
                        continue;
                    }
                    crate::named::Found::Words(q) => {
                        let key = format!("\"{}", q.to_lowercase().split_whitespace().next().unwrap_or(""));
                        let first = q.split_whitespace().next().unwrap_or("").to_string();
                        if !first.is_empty() && ["draws itself", "becomes another shape", "counts"].contains(name) && tags.iter().any(|t| t.own.len() < 600 && t.own.contains(&first) && marks.iter().any(|m| t.own.contains(m))) {
                            (done, near) = (true, format!("\"{q}\" is made to do it"));
                            continue;
                        }
                        called = if q.is_empty() { "the words".into() } else { format!("\"{q}\"") };
                        Box::new(move |m| m.who.to_lowercase().contains(&key))
                    }
                    crate::named::Found::Things(word, hit) => {
                        let mine: Vec<&crate::named::Tag> = hit.iter().map(|i| &tags[*i]).collect();
                        let row = src.find(&mine[0].open).map_or(String::new(), |i| format!(" (line {})", src[..i].matches('\n').count() + 1));
                        seen.get_or_insert((format!("{}{row}", crate::tree::short(&mine[0].open, 90)), word.clone()));
                        called = if mine[0].label.starts_with(['#', '.']) { mine[0].label.clone() } else { format!("<{}>", mine[0].label) };
                        let code = marks.iter().any(|m| mine.iter().any(|t| t.own.contains(m))) && ["draws itself", "becomes another shape", "counts"].contains(name) || *name == "rises" && mine.iter().any(|t| draws_up(&t.own)) || *name == "pours" && mine.iter().any(|t| ["pour=\"{", "tilt=\"{", "flow=\"{", "draw=", "animation: draw"].iter().any(|m| t.own.contains(m))) || *name == "builds from pieces" && mine.iter().any(|t| t.own.contains("gather") || t.own.contains("scatter"));
                        if code || mine.iter().any(|t| t.part) {
                            (done, near) = (true, format!("{called} is made to do it"));
                            continue;
                        }
                        if mine.iter().all(|t| t.solid) {
                            let wanted: &[&str] = match *name {
                                "falls or drops" | "rises" | "moves sideways" | "bounces or shakes" => &["pos"],
                                "rolls" | "spins" | "swings, hinges or flips" => &["turn"],
                                "pours" => &["pos", "turn"],
                                "grows, shrinks or pops" => &["scale", "size"],
                                _ => &[],
                            };
                            let all: Vec<_> = mine.iter().map(|t| (t, crate::named::drives(t, wanted))).collect();
                            if let Some((t, d)) = all.iter().find(|a| !a.1.0.is_empty()) {
                                (done, near) = (true, format!("{} moves by {}", t.label, d.0.join(" ")));
                            } else if let Some((t, d)) = all.iter().find(|a| !a.1.1.is_empty()) {
                                near = format!("{} has only {}", t.label, d.1.join(" "));
                            }
                            continue;
                        }
                        let keys: Vec<String> = mine.iter().filter(|t| t.label.starts_with(['#', '.'])).map(|t| format!(" {} ", t.label)).collect();
                        if keys.is_empty() {
                            lost.push(word);
                            continue;
                        }
                        Box::new(move |m| keys.iter().any(|k| m.path.contains(k.as_str())))
                    }
                };
                line = pick(&|m| is(m) && fits(m));
                done = line.is_some();
                if !done {
                    near = pick(&|m| is(m)).map_or(String::new(), |i| moved[i].line());
                }
            }
            let short = short(sentence);
            let close = pick(&fits).map_or(String::new(), |i| format!(". Something else does it: {}", moved[i].line()));
            if let Some(i) = line {
                used.push(i);
                from = f64::max(from, moved[i].from);
                near = moved[i].line();
            }
            out += &if done {
                format!("ok     {name}: \"{short}\"\n         film: {near}\n")
            } else if called == "the camera" {
                open += 1;
                format!("look   {name}: \"{short}\"\n         {}\n", if near.is_empty() { "the film has no <camera> and no <shot>".to_string() } else { format!("the camera of the film: {near}") })
            } else if called.is_empty() {
                unnamed += 1;
                told.extend(lost.iter().cloned());
                let id = lost.iter().find(|w| crate::things::all().iter().any(|t| t.0 == w.as_str())).or(lost.iter().find(|w| !w.ends_with('s'))).or(lost.first()).cloned().unwrap_or("lid".into());
                format!("look   {name}: \"{short}\"\n         {}, so this is not counted. Name the thing as the brief does, like id=\"{id}\"{close}\n", if lost.is_empty() { "the sentence names no thing".to_string() } else { format!("nothing in the film is called {}", lost.join(" or ")) })
            } else {
                missing += 1;
                let cure = match &seen {
                    Some((tag, word)) if called != format!("#{word}") => format!("Looked at {tag}. If another thing does it, give that one id=\"{word}\", else give this one a motion word or an animation that really moves it"),
                    Some((tag, _)) => format!("Looked at {tag}. Use a motion word or an animation that really moves it"),
                    None => "Use a motion word or an animation that really moves it".to_string(),
                };
                format!("warning  {name}: \"{short}\"\n         {called} does not do this{}. {cure}\n", if near.is_empty() { ", it never moves".to_string() } else { format!(". What it does: {near}") })
            };
        }
        judged += read.len();
        let mut cuts: Vec<usize> = CUTS.iter().flat_map(|c| s.match_indices(*c).map(|(i, _)| i + c.len())).chain([0, s.len()]).collect();
        cuts.sort_unstable();
        for w in cuts.windows(2) {
            let bit = &s[w[0]..w[1]];
            let bit = CUTS.iter().fold(bit, |b, c| b.strip_suffix(*c).unwrap_or(b)).trim_end_matches(['.', ' ', ',']);
            let known = |x: &str| verb(x) || x.contains(|c: char| c.is_ascii_digit()) && on(x);
            let [names, rest, loose] = crate::named::sorted(bit, &tags, &known);
            let (how, rest): (Vec<String>, Vec<String>) = rest.into_iter().partition(|r| KINDS.contains(&r.as_str()) || WAYS.contains(&r.as_str()));
            let loose: Vec<String> = loose.into_iter().chain(how).collect();
            let camera = bit.split(|c: char| !c.is_alphanumeric()).any(|w| w == "camera");
            let done = read.iter().any(|at| (w[0]..w[1]).contains(at));
            if done {
                rest.into_iter().for_each(|r| if !spare.contains(&r) { spare.push(r) });
                loose.into_iter().for_each(|r| if !sizes.contains(&r) { sizes.push(r) });
                continue;
            }
            let moves = deed(bit);
            let bit = quotes.iter().enumerate().fold(bit.to_string(), |b, (i, q)| b.replace(&format!("@{i}"), q));
            if !moves {
                let title = s[..w[1]].ends_with(": ") && ["move", "seen", "motion", "action"].iter().any(|k| bit.contains(k));
                pieces.extend((!(rest.is_empty() && loose.is_empty()) && !title).then(|| short(&bit)));
                continue;
            }
            unknown += 1;
            out += &format!("not checked  \"{}\"\n", short(&bit));
            out += &if camera {
                "         this is about the camera: look at its path in the film\n".to_string()
            } else if names.is_empty() { "         nothing in the film is called by one of these words. It may be there under another name\n".to_string() } else { format!("         in the film by name: {}{}\n", names.join(", "), if rest.is_empty() { String::new() } else { format!(". No name for: {}", rest.join(", ")) }) };
        }
    }
    if judged + unknown == 0 && !body.is_empty() {
        unknown = 1;
        pieces.clear();
        out += &format!("not checked  \"{}\"\n", short(&body));
    }
    spare.retain(|w| !told.contains(w));
    pieces.extend(crate::asked::apart(text, pick, &moving(&part))?);
    if !spare.is_empty() || !pieces.is_empty() || !sizes.is_empty() {
        out += "\nIn the brief, but not compared with the film. Look yourself:\n";
        if !spare.is_empty() {
            out += &format!("  no thing in the film is called: {}. It may be there under another name\n", spare.join(", "));
        }
        if !sizes.is_empty() {
            out += &format!("  of the movements above, how, where or how many: {}\n", sizes.join(", "));
        }
        pieces.iter().take(MOST).for_each(|a| out += &format!("  \"{}\"\n", short(&a.replace('"', "'"))));
        if let Some(n) = pieces.len().checked_sub(MOST).filter(|n| *n > 0) {
            out += &format!("  and {n} more sentence{} not compared\n", if n == 1 { " was" } else { "s were" });
        }
    }
    let more = [(missing, "of the brief not found"), (unnamed, "not counted, because nothing in the film has that name"), (open, "of the camera to look at yourself"), (unknown, "not checked, because this program does not understand the words: look yourself")].iter().filter(|m| m.0 > 0).map(|(n, w)| format!(", {n} movement{} {w}", if *n == 1 { "" } else { "s" })).collect::<String>();
    let clear = fine && missing == 0 && !hidden;
    let end = if !clear {
        "Fix these before rendering."
    } else if words.is_empty() {
        "Not checked: the brief gives no words in quotes."
    } else if body.is_empty() {
        "Every word is there. Not checked: movements, the brief names none."
    } else if unnamed + open + unknown == 0 && !(spare.is_empty() && pieces.is_empty() && sizes.is_empty()) {
        "Every word and every movement this program understood is there. The rest of the brief was not compared: see the list above."
    } else if unnamed + open + unknown == 0 {
        "The film does what the brief names."
    } else {
        "Every word is there."
    };
    out += &format!("\n{} of {} words found{more}. {end}\n", seen.iter().filter(|s| s.0.is_some()).count(), words.len());
    Ok((out, fine))
}

fn short(s: &str) -> String {
    if s.chars().count() > 110 { s.chars().take(108).collect::<String>() + "…" } else { s.to_string() }
}

pub fn problems(film: &Film, src: &str, text: &str, pick: Option<usize>) -> Vec<crate::film::Problem> {
    let Ok((said, _)) = brief(film, src, text, pick) else { return vec![] };
    let place = film.scenes.first().map_or(String::new(), |s| s.id.clone());
    let mut out = vec![];
    for l in said.lines().take_while(|l| !l.starts_with("Movements")) {
        let (error, text) = if let Some(t) = l.strip_prefix("error  ") {
            (true, t.to_string())
        } else if let Some(t) = l.strip_prefix("warning  ").filter(|t| t.contains(HIDES)) {
            (false, t.to_string())
        } else if let Some((word, t)) = l.strip_prefix("ok     ").and_then(|l| l.split_once("  warning: ")) {
            (false, format!("{}: {t}", word.split(" from ").next().unwrap_or(word)))
        } else {
            continue;
        };
        out.push(crate::film::Problem { error, code: "brief", text, place: place.clone(), time: None });
    }
    let unread: Vec<&str> = said.lines().filter_map(|l| l.strip_prefix("not checked  ")).collect();
    if !unread.is_empty() {
        out.push(crate::film::Problem { error: false, code: "brief", text: format!("not checked, because this program does not understand the words, so look yourself: {}", unread.join("; ")), place: place.clone(), time: None });
    }
    let lost: Vec<&str> = said.lines().skip_while(|l| !l.starts_with("Movements")).filter_map(|l| l.strip_prefix("warning  ")).filter_map(|l| l.split(':').next()).collect();
    if !lost.is_empty() {
        let mut names: Vec<&str> = vec![];
        lost.iter().for_each(|n| if !names.contains(n) { names.push(n) });
        out.push(crate::film::Problem { error: false, code: "brief", text: format!("{} of the brief {} not found in the film: {}. Films that leave out what the brief describes are rated lower on it. `postyframes brief` shows each with its sentence and what the thing does instead", if lost.len() == 1 { "1 movement".to_string() } else { format!("{} movements", lost.len()) }, if lost.len() == 1 { "was" } else { "were" }, names.join("; ")), place, time: None });
    }
    out
}

pub fn name(part: &str) -> String {
    let head = part.lines().find(|l| l.starts_with("## ")).or(part.lines().next()).unwrap_or("").trim_start_matches(['#', ' ']).trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    head.split('(').next().unwrap_or(head).trim().to_string()
}

fn lines(film: &Film) -> Vec<String> {
    let mut all = vec![];
    for n in film.scenes.iter().flat_map(|s| &s.nodes) {
        match &n.kind {
            Kind::Text(x) => all.push(plain(&x.words)),
            Kind::Drawing(d) => all.extend(d.pieces.iter().filter_map(|p| p.word.as_ref()).map(|w| plain(&w.0))),
            _ => {}
        }
    }
    all
}

fn shown(film: &Film) -> impl Fn(&str) -> bool {
    let shown = format!(" {} ", lines(film).join(" "));
    move |s| {
        let k = plain(s);
        !k.is_empty() && (shown.contains(&format!(" {k} ")) || k.chars().count() >= 6 && shown.replace(' ', "").contains(&k.replace(' ', "")))
    }
}

pub fn exact(film: &Film, part: &str) -> (usize, usize) {
    let has = shown(film);
    let words = crate::asked::one(part, None).map(|a| a.words).unwrap_or_default();
    (words.iter().filter(|w| has(w)).count(), words.len())
}

pub fn reworded(film: &Film, part: &str) -> bool {
    let (has, lines) = (shown(film), lines(film));
    let words = crate::asked::one(part, None).map(|a| a.words).unwrap_or_default();
    let lost: Vec<String> = words.iter().filter(|w| !has(w)).map(|w| plain(w)).collect();
    let near = lost.iter().filter(|w| {
        let own: Vec<&str> = w.split(' ').collect();
        let most = lines.iter().map(|l| own.iter().filter(|x| l.split(' ').any(|y| y == **x)).count()).max().unwrap_or(0);
        most >= 2 && most * 2 >= own.len()
    }).count();
    lost.len() * 2 > words.len() && near * 2 > lost.len()
}

pub fn stranger(film: &Film, part: &str) -> Option<String> {
    let own = name(part);
    let (there, all) = exact(film, part);
    (!shown(film)(&own) && (there == 0 || there * 2 < all)).then_some(own)
}

pub const NEXT: &str = "The words that start read as text for the screen are placed large and timed in their order, and the last of them is the close. What the brief only tells is not on screen. What is missing is the picture: draw it in <svg id=\"stage\"> (the space under the words), edge to edge, there at 0 s and moving the whole time, and put the same drawing inside <ending> so the close is the largest picture of the film. Move, retime or restyle the words where the brief needs it: labels go beside their thing, numbers that stay keep no `until`.";

pub const NEXT_3D: &str = "This is a draft of the whole film: the objects, their movements, the light and the camera follow the brief. Look at it (postyframes sheet), then make it yours: check each beat against the brief, give plain things a surface, put more of the brief's world around the main object, and keep the main object large, whole and moving from the first frame. Camera moves: approach, orbit, rise, lower, fly-over, follow, reveal, handover. The chapter about <world>, read it before you edit: postyframes guide 3d";

pub fn labelled(part: &str, key: &str) -> String {
    let named = |l: &&str| !l.starts_with('#') && { let low = l.to_lowercase(); low.match_indices(key).any(|(i, _)| low[i..].chars().take(30).take_while(|c| *c != '.' && *c != '"').any(|c| c == ':')) };
    part.lines().find(named).or_else(|| part.lines().find(|l| l.to_lowercase().contains(key))).unwrap_or("").to_string()
}

fn says(text: &str, words: &[&str]) -> bool {
    let low = text.to_lowercase();
    low.split(|c: char| !c.is_alphanumeric()).any(|w| words.iter().any(|k| w.strip_prefix(k).is_some_and(|end| k.len() > 4 || ["", "s", "er", "ly", "ness", "th"].contains(&end))) || words.iter().any(|k| k.contains(' ') && low.contains(k)))
}

pub fn seconds_in(line: &str) -> Option<f64> {
    let low = line.to_lowercase();
    let fits = |x: &f64| *x >= 3.0 && *x <= 120.0;
    let mut all = vec![];
    for (i, w) in low.split(|c: char| !(c.is_ascii_digit() || c == '.')).filter(|w| !w.is_empty()).map(|w| (w.as_ptr() as usize - low.as_ptr() as usize, w)) {
        let Some(v) = w.trim_matches('.').parse::<f64>().ok().filter(fits) else { continue };
        let unit: String = low[i + w.len()..].trim_start_matches([' ', '-']).chars().take_while(|c| c.is_alphabetic()).collect();
        all.push((crate::asked::SECONDS.contains(&unit.as_str()), v));
    }
    all.iter().find(|x| x.0).or(all.first()).map(|x| x.1)
}

fn solid(text: &str) -> bool {
    let low = text.to_lowercase();
    let no = ["no ", "not ", "without ", "avoid ", "never "];
    low.split_whitespace().filter(|w| !w.contains(['#', '/', '`', '_', '.']) || w.ends_with('.') && !w.starts_with(['#', '/', '`'])).any(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        w == "3d" || w.starts_with("3d-") && !w.starts_with("3d-print")
    }) && !low.match_indices("3d").all(|(i, _)| no.iter().any(|n| low[..i].ends_with(n)))
}

pub fn start(text: &str, pick: Option<usize>) -> Result<(String, String, crate::plot::Plot), String> {
    let first = draft(text, pick, false)?;
    if !first.2.under || !crate::plot::faulty(&first.0, &first.2, &["covered", "overlap"]) {
        return Ok(first);
    }
    Ok(draft(text, pick, true).ok().filter(|d| !crate::plot::faulty(&d.0, &d.2, &["covered", "overlap", "physics", "cause", "expect", "broken"])).unwrap_or(first))
}

fn draft(text: &str, pick: Option<usize>, beside: bool) -> Result<(String, String, crate::plot::Plot), String> {
    let part = section(text, pick)?;
    let line = |k: &str| labelled(&part, k);
    let brand = name(&part);
    let shape = line("shape").to_lowercase();
    let sized = shape.split(|c: char| !(c.is_ascii_digit() || c == 'x' || c == '×')).find_map(|w| w.split_once(['x', '×']).and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))));
    let (w, h) = sized.filter(|(a, b)| *a >= 200.0 && *b >= 200.0).unwrap_or(if shape.contains("wide") { (1920.0, 1080.0) } else if shape.contains("square") { (1080.0, 1080.0) } else { (1080.0, 1920.0) });
    let mood = line("mood").to_lowercase();
    let has = |words: &[&str]| says(&mood, words);
    let feel = if has(&["calm", "cosy", "cozy", "gentle", "quiet", "soft", "warm", "reassur", "trust", "tidy"]) {
        " feel=\"calm\""
    } else if has(&["premium", "elegant", "refined", "luxur", "minimal", "bookish", "crafted"]) {
        " feel=\"premium\""
    } else if has(&["playful", "fun", "cheer", "bouncy", "friendly", "lively"]) {
        " feel=\"playful\""
    } else if has(&["bold", "energetic", "punchy", "fast", "snappy", "confident", "direct"]) {
        " feel=\"snappy\""
    } else if has(&["urgent", "last chance", "hurry"]) {
        " feel=\"urgent\""
    } else {
        ""
    };
    let long = line("length");
    let dur = seconds_in(&long).unwrap_or(10.0);
    let mut words = quoted(&line("words"));
    if words.is_empty() {
        words = quoted(&part);
    }
    let mut hues: Vec<String> = vec![];
    for (i, _) in part.match_indices('#') {
        let hex: String = part[i + 1..].chars().take_while(|c| c.is_alphanumeric()).collect();
        if part[..i].ends_with(char::is_alphanumeric) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        if hex.len() == 6 && !hues.contains(&hex.to_lowercase()) {
            hues.push(hex.to_lowercase());
        }
    }
    if hues.is_empty() {
        hues = vec!["f6ead8".into(), "2a1c14".into(), "c8421f".into()];
    }
    let light = |x: &str| {
        let v = |i: usize| {
            let c = u8::from_str_radix(&x[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * v(0) + 0.7152 * v(2) + 0.0722 * v(4)
    };
    let apart = |a: &str, b: &str| (light(a).max(light(b)) + 0.05) / (light(a).min(light(b)) + 0.05);
    let ground = hues[0].clone();
    let best = |from: &[String]| from.iter().cloned().max_by(|a, b| apart(a, &ground).total_cmp(&apart(b, &ground)));
    let ink = best(&hues[1..]).filter(|x| apart(x, &ground) >= 4.5).or(best(&["ffffff".to_string(), "16161a".to_string()])).unwrap_or("16161a".into());
    let accent = hues[1..].iter().find(|x| **x != ink).cloned().unwrap_or(ink.clone());
    let brand = if brand.is_empty() && words.is_empty() { "Your name".to_string() } else { brand };
    let has = |x: &String| plain(x).contains(&plain(&brand));
    let told = words.last().and_then(|l| l.split_once(['.', ':', '!'])).filter(|(a, b)| words.len() > 1 && plain(a) == plain(&brand) && b.trim().chars().count() > 2).map(|(a, b)| (a.trim().to_string(), b.trim().to_string()));
    let n = words.len();
    let (title, tag, body): (String, Option<String>, Vec<String>) = match n {
        0 => (brand.clone(), None, vec![]),
        1 => (words[0].clone(), None, vec![]),
        _ if told.is_some() => { let (a, b) = told.unwrap_or_default(); (a, Some(b), words[..n - 1].to_vec()) }
        _ if plain(&words[n - 1]) == plain(&brand) => (words[n - 1].clone(), None, words[..n - 1].to_vec()),
        _ if has(&words[n - 1]) => (words[n - 1].clone(), None, words[..n - 1].to_vec()),
        _ if has(&words[n - 2]) => (words[n - 2].clone(), Some(words[n - 1].clone()), words[..n - 2].to_vec()),
        _ => (brand.clone(), Some(words[n - 1].clone()), words[..n - 1].to_vec()),
    };
    let close = (dur * 0.24).clamp(2.4, 3.4);
    let main = dur - close;
    let apps = crate::asked::apps(text, pick);
    let free = crate::zones::talk(w, h, &apps).filter(|_| !apps.is_empty());
    let goes = free.map_or(String::new(), |_| format!(" for=\"{}\"", apps.join(" ")));
    let head = part.lines().filter(|l| l.starts_with('#') || l.to_lowercase().contains("purpose")).collect::<Vec<_>>().join(" ");
    if solid(&crate::asked::around(text, pick)?) {
        let named = |s: String| s.replace(crate::plot::REAL, "camera");
        let meant = crate::meant::main(&part, &line("seen")).owned();
        let (film, said, plot) = world_start(&part, &brand, (w, h), dur, close, &hues, &mood, &crate::plot::shown(&line("seen"), &head), &title, tag.as_deref(), &body, free.map(|b| (b, goes.as_str())), light);
        let (film, said) = meant.note(named(film), named(said), false);
        let more = meant.others(&line("seen"), &film);
        return Ok((film, said + &more, plot));
    }
    let tall = h > w * 1.2;
    let edge = (w.min(h) * 0.074).round();
    let (top, high) = if tall { ((h * 0.085).round(), (h * 0.2).round()) } else { ((h * 0.07).round(), (h * 0.26).round()) };
    let (left, top, wide, high) = free.map_or((edge, top, w - 2.0 * edge, high), |b| (b.x0.round(), b.y0.round(), b.width().round(), high));
    let (stage_top, stage_high) = ((top + high + h * 0.03).round(), (h - (top + high + h * 0.03) - edge).round());
    let safe = |x: &str| x.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let shown = crate::plot::viewed(&line("seen"), &head);
    let seen = shown.to_lowercase();
    let at_word = |name: &str| {
        [format!("{name}es"), format!("{name}s"), name.to_string()].iter().filter_map(|n| seen.match_indices(n.as_str()).find(|(i, _)| !seen[..*i].ends_with(char::is_alphabetic) && !seen[i + n.len()..].starts_with(char::is_alphabetic)).map(|x| x.0)).min()
    };
    let all = crate::things::all();
    let naming = crate::meant::naming(&line("seen"));
    let related = |k: &str| at_word(k).filter(|_| [String::new(), "s".into(), "es".into()].iter().any(|e| naming.contains(&format!("{k}{e}"))));
    let found = all.iter().filter_map(|t| at_word(t.0).map(|i| (i, t.0))).min().or_else(|| all.iter().filter_map(|t| t.1.split_whitespace().filter(|w| w.len() > 3).filter_map(|w| related(w)).min().map(|i| (i, t.0))).min());
    let (meant, boxless) = crate::meant::main(&part, &line("seen")).flatten().speaker(&line("seen"));
    let named = found.filter(|f| at_word(f.1).is_some()).map(|f| f.1);
    let gone = meant.not_drawn(found.map(|f| f.1));
    let blank = gone && named.is_none();
    let found = found.filter(|_| !blank);
    let other = hues[1..].iter().find(|x| **x != accent && **x != ink).cloned().unwrap_or(if light(&accent) > 0.4 { "2a1c14".into() } else { "f5b841".into() });
    let dark = if light(&ink) < 0.2 { ink.clone() } else { "1c1c24".to_string() };
    let size = (w * 0.86).min(stage_high * 0.94).round();
    let main_hue = if light(&accent) < 0.06 || accent == dark { other.clone() } else { accent.clone() };
    let other = if main_hue == other { accent.clone() } else { other };
    let object = found.map_or_else(|| if blank { meant.flat(w, stage_high, &main_hue) } else { String::new() }, |(_, name)| format!("      <thing name=\"{name}\" id=\"{name}\" x=\"{}\" y=\"{}\" size=\"{size}\" colors=\"#{main_hue} #{other} #fff8ee #{dark}\" style=\"animation: zoom 0.9s overshoot both, float 3s ease-in-out 0.9s infinite alternate\"/>\n", (w / 2.0).round(), (stage_high / 2.0).round()));
    let above = seen.replace("from above", "").contains(" above ");
    let build = |high: f64| if blank { None } else { crate::plot::flat(&shown, (w, high), main, &format!("#{main_hue} #{other} #fff8ee #{dark}"), &dark, if light(&ground) > 0.6 { &dark } else { "ffffff" }, beside.then_some(h * 0.02)) };
    let sinks = |p: &crate::plot::Plot| !(p.falls.is_empty() || body.is_empty() || above);
    let flat = build(stage_high);
    let (flat, stage_high) = match free.filter(|_| flat.as_ref().is_some_and(|f| sinks(&f.plot))) {
        Some(b) => {
            let below = (b.y1 - high - h * 0.045 - edge).round();
            let mut flat = build(below);
            flat.iter_mut().for_each(|f| f.things = f.things.replacen(&format!("height=\"{}\"", below * 1.2), &format!("height=\"{}\"", h * 1.2), 1));
            (flat, below)
        }
        None => (flat, stage_high),
    };
    let stays = flat.as_ref().and_then(|f| f.stays.clone()).map_or(String::new(), |s| format!("  The brief lets the {s} leave. In this draft it stays, so that no picture is empty: move it off (`path`, or `leave`) when you have drawn the picture that follows\n"));
    let (style, object, found, mut plot) = match flat {
        Some(f) => (f.style, f.things, all.iter().find(|t| t.0 == f.hero).map(|t| (0, t.0)), f.plot),
        None => (String::new(), object, found, crate::plot::Plot { hero: found.map_or(String::new(), |f| format!("#{}", f.1)), ..Default::default() }),
    };
    plot.under = above && !body.is_empty() && !plot.falls.is_empty();
    let (top, stage_top) = if !sinks(&plot) { (top, stage_top) } else { (free.map_or(h - top - high, |b| b.y1 - high - h * 0.015).round(), edge.min(top)) };
    let mut film = format!("<film width=\"{w}\" height=\"{h}\" fps=\"30\"{feel}{goes}>\n  <style>\n    film {{ background: #{ground}; color: #{ink}; --accent: #{accent} }}\n    .word {{ position: absolute; left: {left}px; top: {top}px; width: {wide}px; height: {high}px; font-weight: 800; line-height: 1; letter-spacing: -0.02em }}\n    #stage {{ position: absolute; left: 0px; top: {stage_top}px; width: {w}px; height: {stage_high}px }}\n{style}  </style>\n  <scene id=\"main\" duration=\"{main:.1}s\" style=\"padding: 0px\">\n    <svg id=\"stage\" viewBox=\"0 0 {w} {stage_high}\">\n{object}    </svg>\n");
    let room = free.map_or(w * if w > h { 0.44 } else { 0.82 }, |b| b.width());
    let most = w.min(h) * if free.is_some() { 0.16 } else { 0.2 };
    let across = |t: &str| room / (t.chars().count().max(1) as f64 * 0.5);
    let halves = title.match_indices(' ').map(|(i, _)| across(&title[..i]).min(across(&title[i + 1..]))).fold(0.0, f64::max).min(if w == h { w * 0.17 } else { most });
    let named_size = across(&title).max(halves).min(most).max(48.0).round();
    let inside = free.map_or(String::new(), |b| format!(" style=\"padding: {:.0}px {:.0}px {:.0}px {:.0}px\"", b.y0, w - b.x1, h - b.y1, b.x0));
    let mark = free.map_or("100%".to_string(), |b| format!("{:.0}px", {
        let lines = if title.trim().contains(' ') && title.chars().count() as f64 * named_size * 0.5 > w * 0.82 { 2.0 } else { 1.0 };
        (b.height() - h * 0.115 - named_size * (1.05 * lines + if tag.is_some() { 0.5 } else { 0.0 })).min(b.width() * 0.9)
    }));
    let mut plan = String::new();
    let slot = if body.is_empty() { main } else { main / body.len() as f64 };
    for (i, word) in body.iter().enumerate() {
        let (from, to) = (i as f64 * slot, (i + 1) as f64 * slot);
        let when = if i == 0 { String::new() } else { format!(" at=\"#words{i} leaves\" style=\"animation: rise 0.28s soft both\"") };
        let id = format!(" id=\"words{}\"", i + 1);
        plot.causes.extend((i > 0).then(|| (format!("#words{i} leaves"), format!("{from:.1}s"))));
        let gone = if i + 1 == body.len() { String::new() } else { format!(" until=\"{to:.1}s\"") };
        film += &format!("    <h1{id} class=\"word\" fit=\"{}\"{when}{gone}>{}</h1>\n", if free.is_some() { 3 } else { 2 }, safe(word));
        plan += &format!("  {from:>4.1}–{to:.1} s  \"{word}\"\n");
    }
    film += &format!("  </scene>\n  <scene id=\"close\" duration=\"{close:.1}s\" enter=\"{}\"{inside}>\n    <ending name=\"{}\"{} font=\"film\" style=\"font-size: {named_size}px\">\n{}    </ending>\n  </scene>\n</film>\n", if found.is_some() { "open #stage 0.6s" } else { "wipe 0.6s" }, safe(&title), tag.as_ref().map_or(String::new(), |t| format!(" line=\"{}\"", safe(t))), found.map_or(String::new(), |(_, name)| format!("      <svg viewBox=\"0 0 100 100\" style=\"width: {mark}\"><thing name=\"{name}\" x=\"50\" y=\"50\" size=\"100\" colors=\"#{main_hue} #{other} #fff8ee #{dark}\"/></svg>\n")));
    plan += &format!("  {main:>4.1}–{dur:.1} s  the close: \"{title}\"{}\n", tag.as_ref().map_or(String::new(), |t| format!(" with \"{t}\" under it")));
    let drawn = found.map_or(String::new(), |(_, name)| format!(" It holds a drawn {name} from the library (postyframes things): keep it, change it or use another"));
    let said = format!("{brand}: {w}×{h}, {dur} s, ground #{ground}, words #{ink}, accent #{accent}. Stage: <svg id=\"stage\"> viewBox 0 0 {w} {stage_high}.{drawn}\n{plan}");
    Ok(if blank {
        let (film, said) = meant.note(film, said, true);
        (film, said, plot)
    } else {
        let shown = film.contains(&format!("<thing name=\"{}\"", meant.id));
        (film, said + &stays + &meant.swapped(named.filter(|_| gone && !shown)) + &boxless, plot)
    })
}

#[allow(clippy::too_many_arguments)]
fn world_start(part: &str, brand: &str, (w, h): (f64, f64), dur: f64, close: f64, hues: &[String], mood: &str, seen: &str, title: &str, tag: Option<&str>, body: &[String], free: Option<(vello_cpu::kurbo::Rect, &str)>, light: impl Fn(&str) -> f64) -> (String, String, crate::plot::Plot) {
    let seen_l = seen.to_lowercase();
    let has = |t: &str, k: &[&str]| says(t, k);
    let seen_words: Vec<&str> = seen_l.split(|c: char| !c.is_alphanumeric()).collect();
    let sees = |k: &[&str]| k.iter().any(|x| seen_words.iter().any(|w| w == x || w.strip_suffix('s') == Some(x) || w.strip_suffix("es") == Some(x)));
    let outdoor = sees(&["road", "street", "forest", "trail", "park", "field", "garden", "beach", "house", "trees", "woods", "grass", "mountain", "valley", "sunrise"]);
    let night = sees(&["night", "tonight"]) && !has(mood, &["bright", "fresh"]);
    let dark_mood = sees(&["candle", "flame", "lantern"]) || has(mood, &["premium", "luxur", "elegant", "refined", "cool", "tech", "technical", "technology", "bold"]) && !has(mood, &["bright", "fresh", "playful", "friendly"]);
    let place = crate::sets::seen(seen).filter(|p| p.name != "lake" || sees(&["lake"]));
    let mood_word = if let Some(p) = &place {
        if night { "night" } else if sees(&["evening", "sunset", "dusk"]) { "golden" } else if p.light == "night" && sees(&["sunny", "sun", "morning", "daylight", "noon"]) { "day" } else if p.name == "stage" && dark_mood { "studio" } else { p.light }
    } else if outdoor { "day" } else if night { "night" } else if dark_mood { "studio" } else { "soft" };
    let by_light = |dark: bool| hues.iter().cloned().max_by(|a, b| if dark { light(b).total_cmp(&light(a)) } else { light(a).total_cmp(&light(b)) }).unwrap_or_default();
    let (ground, ink) = match mood_word {
        "studio" | "night" => (by_light(true), by_light(false)),
        _ => (by_light(false), by_light(true)),
    };
    let (ground, ink) = if (light(&ground) > 0.5) == (light(&ink) > 0.5) { if light(&ground) > 0.5 { (ground, "16161a".to_string()) } else { (ground, "f7f4ee".to_string()) } } else { (ground, ink) };
    let accent = hues.iter().find(|x| **x != ground && **x != ink).cloned().unwrap_or_else(|| ink.clone());
    let second = hues.iter().find(|x| **x != ground && **x != ink && **x != accent).cloned().unwrap_or_else(|| accent.clone());
    let model = part.split('`').find(|x| x.ends_with(".glb") || x.ends_with(".gltf")).map(str::to_string);
    let floor = if sees(&["road", "street"]) {
        format!("#{}", by_light(true))
    } else if sees(&["forest", "park", "field", "garden", "trees", "woods", "grass", "trail", "mountain", "valley"]) {
        "#7fae6b".to_string()
    } else {
        format!("#{ground}")
    };
    let label_size = |word: &str| ((290.0 / (0.58 * word.chars().count().max(1) as f64)) as i32).clamp(24, 110);
    let skin_label = |base: &str, word: &str| format!("<skin width=\"1024\" height=\"512\"><div style=\"position:absolute; inset:0; background:#{base}\"></div><div style=\"position:absolute; left:0; right:0; top:{}px; text-align:center; font-size:{fs}px; line-height:1; font-weight:800; color:#{ink2}\">{word}</div></skin>", 256 - label_size(word) / 2, fs = label_size(word), ink2 = if light(base) > 0.4 { "16161a" } else { "f7f4ee" });
    let safe = |x: &str| x.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let ready: Vec<(bool, crate::things::Solid)> = crate::things::seen(&seen.replace(crate::plot::REAL, "camera")).into_iter().filter(|(_, s)| (s.name != "camera" || seen.contains(crate::plot::REAL)) && !(s.name == "loudspeaker" && sees(&["speaker"])) && !(s.name == "diamond-ring" && sees(&["ring"])) && !(["tree", "pine"].contains(&s.name) && sees(&["mountain", "peak", "summit"])) && !(s.name == "drinking-glass" && seen.to_lowercase().contains("bubble")) && !(s.name == "cardboard-box" && sees(&["block", "cube", "stack"]))).collect();
    let ready = crate::meant::first(ready);
    let (hero, what) = if let Some(m) = &model {
        (format!("    <model src=\"{m}\" pos=\"0 0 0\" scale=\"2\" turn=\"0 {{-20 + t*6}} 0\"/>\n"), format!("the model {m}"))
    } else if let Some((raw, what)) = crate::meant::raw(&accent) {
        (raw, what)
    } else if crate::meant::a_can(seen) {
        (format!("    <mesh shape=\"cylinder\" size=\"0.9 1.7 0.9\" pos=\"0 0.85 0\" color=\"#c9ccd1\" metal=\"0.3\" shine=\"0.85\" turn=\"0 {{18*sin(t*0.6)}} 0\">{}</mesh>\n", skin_label(&accent, &safe(brand))), "a labelled can".into())
    } else if let Some((_, s)) = ready.first().filter(|r| r.0 || !sees(&["speaker", "mountain", "peak", "summit", "glass", "ring", "block", "cube", "stack"])) {
        (format!("    {}\n", s.tag("it")), format!("a ready 3D {} from the library", s.name))
    } else if sees(&["candle"]) {
        ("    <mesh shape=\"box\" size=\"14 0.3 8\" pos=\"0 -0.15 0\" color=\"#8a5230\" surface=\"wood\" shine=\"0.4\"/>\n    <mesh shape=\"cylinder\" size=\"1.2 1 1.2\" pos=\"0 0.5 0\" color=\"#f4eadb\"/>\n    <mesh shape=\"cylinder\" size=\"0.03 0.14 0.03\" pos=\"0 1.05 0\" color=\"#2a1610\"/>\n    <flame pos=\"0 1.08 0\" size=\"0.42\" scale=\"{0.3 + 0.7*min(1, t*2)}\"/>\n".to_string(), "a burning candle on a wooden table".into())
    } else if sees(&["watch", "clock"]) {
        (format!("    <group pos=\"0 0.95 0\" turn=\"{{-8 + t}} {{-24 + t*3}} 0\">\n      <mesh shape=\"cylinder\" size=\"1.6 0.26 1.6\" turn=\"90 0 0\" color=\"#c7cdd3\" metal=\"1\" shine=\"0.85\" surface=\"brushed\"/>\n      <mesh shape=\"torus\" size=\"1.62\" tube=\"0.05\" turn=\"90 0 0\" pos=\"0 0 0.13\" color=\"#e3e7ea\" metal=\"1\" shine=\"0.95\"/>\n      <mesh shape=\"cylinder\" size=\"1.42 0.02 1.42\" turn=\"90 0 0\" pos=\"0 0 0.135\" color=\"#16181b\"/>\n{}      <group turn=\"0 0 -52\"><mesh shape=\"box\" size=\"0.06 0.4 0.02\" pos=\"0 0.17 0.16\" color=\"#f4f4f2\"/></group>\n      <group turn=\"0 0 {{52 - t/10}}\"><mesh shape=\"box\" size=\"0.045 0.58 0.02\" pos=\"0 0.25 0.175\" color=\"#f4f4f2\"/></group>\n      <group turn=\"0 0 {{-6*floor(t)}}\"><mesh shape=\"box\" size=\"0.018 0.74 0.02\" pos=\"0 0.25 0.19\" color=\"#{accent}\"/></group>\n    </group>\n", (0..12).map(|i| format!("      <group turn=\"0 0 {}\"><mesh shape=\"box\" size=\"0.035 0.12 0.02\" pos=\"0 0.6 0.15\" color=\"#c7cdd3\"/></group>\n", i * 30)).collect::<String>()), "a watch with ticking hands".into())
    } else if sees(&["speaker"]) {
        (format!("    <group pos=\"0 0.8 0\" turn=\"0 {{-25 + t*4}} 0\">\n      <mesh shape=\"sphere\" size=\"1.6\" color=\"#{accent}\" shine=\"0.7\"/>\n      <mesh shape=\"sphere\" size=\"1.24 1.24 0.52\" pos=\"0 0 0.6\" color=\"#1b1c20\" surface=\"fabric\"/>\n      <mesh shape=\"torus\" size=\"1.3\" tube=\"0.05\" turn=\"90 0 0\" pos=\"0 0 0.6\" color=\"#e3e7ea\" metal=\"1\" shine=\"0.9\"/>\n    </group>\n"), "a round speaker with a fabric grille".into())
    } else if sees(&["mountain", "peak", "summit"]) {
        ("    <mesh shape=\"mountain\" size=\"5 1.9 5\" pos=\"0 0 -1.5\" snow=\"0.6\"/>\n    <mesh shape=\"mountain\" seed=\"4\" size=\"8 1.9 6\" pos=\"-5 0 -7\" snow=\"0.7\"/>\n    <mesh shape=\"mountain\" seed=\"7\" size=\"8 2.1 6\" pos=\"5 0 -7\" snow=\"0.7\"/>\n".to_string(), "a mountain with two more behind it".into())
    } else if sees(&["glass", "bottle"]) {
        (format!("    <mesh shape=\"cylinder\" size=\"0.9 1.7 0.9\" pos=\"0 0.85 0\" color=\"#eef7ff\" opacity=\"0.2\" shine=\"1\"/>\n    <mesh shape=\"cylinder\" size=\"0.8 1.1 0.8\" pos=\"0 0.57 0\" color=\"#{accent}\" opacity=\"0.55\" shine=\"1\"/>\n    <particles avoid=\"words\" pos=\"0 0.1 0\" rate=\"25\" life=\"1.2\" speed=\"0 0.95 0\" spread=\"0.12\" size=\"0.04\" color=\"#ffffff\" opacity=\"0.8\" shine=\"1\"/>\n"), "a glass with bubbles".into())
    } else if sees(&["ring"]) && ["gold", "silver", "jewel", "diamond"].iter().any(|k| part.to_lowercase().contains(k)) {
        (["-1.1", "0", "1.1"].iter().enumerate().map(|(i, x)| format!("    <mesh shape=\"torus\" size=\"1\" tube=\"0.09\" color=\"#d4a64a\" metal=\"1\" shine=\"0.95\" pos=\"{x} 0.9 0\" turn=\"90 {} {{t*{}}}\"/>\n", i * 40, 20 + i * 8)).collect(), "three gold rings".into())
    } else if sees(&["block", "cube", "box", "stack"]) {
        ([(&accent, 0.3), (&second, 0.9), (&ink, 1.5)].iter().enumerate().map(|(i, (c, y))| format!("    <mesh id=\"block{}\" shape=\"box\" size=\"{} 0.6 0.9\" round=\"0.1\" color=\"#{c}\" shine=\"0.7\" pos=\"0 {y} 0\" turn=\"0 {} 0\" lands=\"{:.1}s\"/>\n", i + 1, [1.2, 1.1, 1.0][i], i as i32 * 12 - 12, 0.3 + i as f64 * 0.6)).collect(), "a stack of rounded blocks falling into place".into())
    } else {
        (format!("    <mesh shape=\"box\" size=\"1.2\" round=\"0.12\" color=\"#{accent}\" shine=\"0.7\" pos=\"0 0.6 0\" turn=\"0 {{t*15}} 0\"/>\n"), "a rounded block (swap in the brief's object)".into())
    };
    let named: Vec<(String, String)> = part
        .match_indices('#')
        .filter_map(|(i, _)| {
            let hex: String = part[i + 1..].chars().take_while(char::is_ascii_hexdigit).collect::<String>().to_lowercase();
            let name = part[..i].trim_end_matches(['(', ' ']).rsplit([',', ':', '*', ')', '\n']).next().unwrap_or("").trim().to_lowercase();
            (hex.len() == 6 && hues.contains(&hex)).then_some((name, hex))
        })
        .collect();
    let named = if named.is_empty() { hues.iter().map(|h| (String::new(), h.clone())).collect() } else { named };
    let library = ready.first().is_some_and(|(_, s)| hero.contains(&format!("name=\"{}\"", s.name)));
    let main = dur - close;
    let head = part.lines().take(4).filter(|l| l.starts_with("## ") || l.to_lowercase().contains("purpose")).collect::<Vec<_>>().join(" ");
    let made = crate::stage::build(&crate::stage::Ask { seen, head: &head, size: (w, h), main, hues: &named, body, fresh: has(mood, &["bright", "fresh"]), raw: (!library).then_some((hero, what.clone())), light: mood_word, floor, back: ground.clone() });
    let (ink, second) = (made.ink, made.second);
    let mut plot = made.plot;
    plot.title = "#name".into();
    let tall = h > w * 1.2;
    let edge = (w.min(h) * 0.074).round();
    let rim = if made.left { 0.12 } else if tall { 0.07 } else { 0.05 };
    let top = (h * if made.foot { 1.02 - made.clear / 100.0 } else { rim }).round();
    let (wide, high) = if made.left { ((w * (made.clear - 1.5) / 100.0 - edge).round(), (h * 0.5).round()) } else { (w - 2.0 * edge, (h * (made.clear / 100.0 - rim - 0.02)).round()) };
    let (edge, top, wide, high) = match free {
        Some((b, _)) if made.foot => (b.x0.round(), (b.y1 - h * 0.14).round(), b.width().round(), (h * 0.14).round()),
        Some((b, _)) => (b.x0.round(), b.y0.round(), b.width().round(), (h * made.clear / 100.0 - b.y0).round()),
        None => (edge, top, wide, high),
    };
    let world = match free {
        Some(_) if made.foot => made.world.replace(&format!("clear=\"bottom {}%\"", made.clear), &format!("clear=\"bottom {:.0}%\"", (1.0 - top / h) * 100.0)),
        _ => made.world,
    };
    let goes = free.map_or("", |f| f.1);
    let align = if made.left { "left" } else { "center" };
    let lines = |x: &str| if made.left { x.split_whitespace().count().clamp(1, 3) } else if tall && x.chars().count() > 11 || !tall && w < h * 1.2 && x.chars().count() > 16 { 2 } else { 1 };
    let mut film = format!("<film width=\"{w}\" height=\"{h}\" fps=\"30\"{goes}>\n  <style>\n    film {{ background: #{ground}; color: #{ink} }}\n    .word {{ position: absolute; left: {edge}px; top: {top}px; width: {wide}px; height: {high}px; margin: 0px; font-weight: 800; line-height: 1; letter-spacing: -0.02em; text-align: {align} }}\n  </style>\n  <scene id=\"main\" duration=\"{dur:.1}s\" style=\"padding: 0px\">\n{world}");
    let mut plan = String::new();
    let slot = if body.is_empty() { main } else { main / body.len() as f64 };
    for (i, word) in body.iter().enumerate() {
        let (from, to) = (i as f64 * slot, (i + 1) as f64 * slot);
        let when = if i == 0 { String::new() } else { format!(" at=\"#words{i} leaves\" style=\"animation: rise 0.28s soft both\"") };
        let id = format!(" id=\"words{}\"", i + 1);
        plot.causes.extend((i > 0).then(|| (format!("#words{i} leaves"), format!("{from:.1}s"))));
        film += &format!("    <h1{id} class=\"word\" fit=\"{}\"{when} until=\"{to:.1}s\">{}</h1>\n", lines(word), safe(word));
        plan += &format!("  {from:>4.1}–{to:.1} s  \"{word}\"\n");
    }
    let broad = if made.left { format!("; width: {}px", (wide + w * 0.025).round()) } else { String::new() };
    let room = if tag.is_some() { format!("; height: {}px", (high * 0.68).round()) } else { String::new() };
    film += &format!("    <h1 id=\"name\" class=\"word\" fit=\"{}\" at=\"{}\" style=\"animation: rise 0.4s soft both{room}{broad}\">{}</h1>\n", if tag.is_none() && title.contains(' ') && title.chars().count() > if tall { 11 } else if broad.is_empty() { usize::MAX } else { 8 } { 2 } else { 1 }, if body.is_empty() { format!("{main:.1}s") } else { format!("#words{} leaves", body.len()) }, safe(title));
    if !body.is_empty() {
        plot.causes.push((format!("#words{} leaves", body.len()), format!("{main:.1}s")));
    }
    if let Some(t) = tag {
        film += &format!("    <p class=\"word\" fit=\"1\" at=\"#name starts + 0.3s\" style=\"animation: rise 0.4s soft both; top: {}px; height: {}px; font-weight: 600\">{}</p>\n", (top + high * 0.74).round(), (high * 0.26).round(), safe(t));
        plot.causes.push(("#name starts + 0.3s".into(), format!("{:.1}s", main + 0.3)));
    }
    film += "  </scene>\n</film>\n";
    plan += &format!("  {main:>4.1}–{dur:.1} s  the close: \"{title}\"{}\n", tag.map_or(String::new(), |t| format!(" with \"{t}\" under it")));
    let said = format!("{brand}: {w}×{h}, {dur} s, 3D world, light=\"{}\", words #{ink}, second colour #{second}. {}. Every beat is a named value in <let>: change its two times to move it. Every <shot> has a move and the ids it holds.\n{plan}", made.light, made.said);
    (film, said, plot)
}
