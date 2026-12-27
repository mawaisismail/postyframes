use crate::page::{beside, every, price, shown, words};
use crate::thoughts::{self, act, cut, defines, names, secs, sentences, size, tight, whole};
use scraper::{ElementRef, Html};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const FILM: &str = include_str!("../assets/site.html");
type Pair = (&'static str, &'static str);

const CALM: [(&[&str], [Pair; 2]); 5] = [
    (&["health", "nature", "community"], [("#2f5d62", "#e9b872"), ("#3f6134", "#f0cf7a")]),
    (&["food", "craft", "fashion and beauty", "jazz and wine"], [("#7a3b2e", "#f2c56b"), ("#6b4423", "#f1d3a1")]),
    (&["software", "business", "conference"], [("#4a3f8c", "#f2b45c"), ("#1f4e79", "#f0b94d")]),
    (&["concert", "festival", "books and arts", "children and pets"], [("#7d2f3a", "#ecc9a0"), ("#5b2a6e", "#f3b562")]),
    (&["sport", "travel", "trades", "learning"], [("#2b4c7e", "#f0c25e"), ("#1f5f5b", "#f5b971")]),
];

fn calm(subject: Option<&str>, page: &str) -> Pair {
    let seed = page.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let seed = (seed ^ seed >> 32) as usize;
    let row = CALM.iter().position(|c| subject.is_some_and(|s| c.0.contains(&s))).unwrap_or(seed / 2 % CALM.len());
    CALM[row].1[seed % 2]
}

fn own_host(all: &Html) -> Option<(String, &'static str)> {
    let host = |u: &str| u.split_once("://").map(|x| x.1.split(['/', '?', '#', ':']).next().unwrap_or("").trim_start_matches("www.").to_lowercase()).filter(|h| h.contains('.') && !h.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let other = every(all, "link[hreflang]").iter().filter(|l| l.value().attr("rel") == Some("alternate")).filter_map(|l| l.value().attr("href")).find_map(host);
    if let Some(h) = other {
        return Some((h, "its links to other languages"));
    }
    let kept = all.tree.nodes().find_map(|n| match n.value() {
        scraper::Node::Comment(c) => c.split_once("saved from url=").and_then(|x| x.1.split_once(')')).and_then(|x| host(x.1.trim())),
        _ => None,
    });
    if let Some(h) = kept {
        return Some((h, "the note of the browser that saved it"));
    }
    let links: Vec<String> = every(all, "a[href]").iter().filter_map(|a| a.value().attr("href")).filter_map(host).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    links.iter().for_each(|h| *counts.entry(h).or_default() += 1);
    let hosts_others = |h: &str| ["github.com", "gitlab.com", "codeberg.org", "wikipedia.org", "google.com", "youtube.com", "facebook.com", "instagram.com", "amazon.com", "medium.com", "linkedin.com", "x.com", "twitter.com", "tiktok.com", "pinterest.com", "eventbrite.com", "etsy.com"].iter().any(|k| h == *k || h.ends_with(&format!(".{k}")));
    let (h, n) = counts.into_iter().max_by_key(|c| (c.1, c.0))?;
    (n >= 8 && n * 2 > links.len() && !hosts_others(h)).then(|| (h.to_string(), "most of its links"))
}

pub struct Site {
    pub film: String,
    pub said: String,
    pub mood: crate::music::Told,
    pub loud: bool,
    pub secs: f64,
}

#[derive(Clone, Debug)]
struct Picture {
    link: String,
    path: PathBuf,
    size: (u32, u32),
    near: Option<ego_tree::NodeId>,
}

pub type Links = HashMap<String, String>;

#[derive(Default)]
pub struct Wants {
    pub base: Option<String>,
    pub styles: Vec<String>,
    pub marks: Vec<String>,
    pub pictures: Vec<String>,
}

fn long(s: &str) -> usize {
    s.split_whitespace().count()
}

fn same(a: &str, b: &str) -> bool {
    let set = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(str::to_string).collect::<std::collections::HashSet<_>>();
    let (a, b) = (set(a), set(b));
    !a.is_empty() && !b.is_empty() && a.intersection(&b).count() * 10 >= a.len().min(b.len()) * 6
}

fn akin(a: &str, b: &str) -> bool {
    let set = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(|w| w.chars().take(4).collect::<String>()).collect::<std::collections::HashSet<_>>();
    let (a, b) = (set(a), set(b));
    let least = a.len().min(b.len());
    least > 2 && a.intersection(&b).count() == least
}

fn alone(s: &str) -> bool {
    let low = s.to_lowercase().replace('’', "'");
    let first = low.split(|c: char| !c.is_alphanumeric() && c != '\'').next().unwrap_or("");
    let hangs = ["so", "and", "but", "it", "it's", "this", "that", "these", "those", "they", "then", "also", "or", "because", "he", "she", "there", "here", "which", "click", "read", "learn", "more", "how", "what", "why", "where", "when", "who", "about", "latest", "related", "contact", "follow", "sign", "subscribe", "pricing", "frequently", "source", "sources", "table", "copyright", "all", "please"];
    let asks = first == "see" && (long(s) < 5 || ["see all", "see more", "see our", "see the full"].iter().any(|p| low.starts_with(p)));
    let part = [" so does", " so do ", " so is ", " so are ", "the same goes", "as above", "see below"];
    let it = low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "it") && sentences(s).len() < 2 && long(s) < 6;
    (2.2..=thoughts::SCENE).contains(&size(s)) && !s.ends_with(['?', ':']) && !hangs.contains(&first) && !asks && !part.iter().any(|p| low.contains(p)) && !it && !s.contains(['{', '<', '=', '|', '©', '@'])
}

fn command(all: &Html) -> Option<(String, Vec<String>)> {
    let tools = ["brew", "npm", "npx", "pnpm", "yarn", "bun", "bunx", "pip", "pipx", "uv", "uvx", "cargo", "curl", "go", "docker", "apt", "gem", "winget", "scoop", "composer", "deno", "git"];
    every(all, "pre, code").iter().filter(|e| !e.ancestors().filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "footer" | "nav" | "template"))).find_map(|e| {
        let text = e.text().collect::<String>();
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let told = lines.next()?.trim_start_matches(['$', '>', '%']).trim().to_string();
        let own = tools.contains(&told.split_whitespace().next()?) && long(&told) > 1 && told.chars().count() <= 46;
        let answer: Vec<String> = lines.take_while(|l| !l.starts_with(['$', '#', '>'])).filter(|l| l.chars().count() <= 40 && !tools.contains(&l.split_whitespace().next().unwrap_or(""))).take(3).map(str::to_string).collect();
        own.then_some((told, answer))
    })
}

fn filed(s: &str) -> bool {
    let low = s.to_lowercase();
    let bits: Vec<&str> = low.split(|c: char| !(c.is_alphanumeric() || c == '.')).map(|w| w.trim_matches('.')).filter(|w| !w.is_empty()).collect();
    let digits = |w: &str| w.starts_with(|c: char| c.is_ascii_digit());
    let units = ["kb", "mb", "gb", "px", "fps", "kbit", "mbit", "dpi", "bytes", "lines"];
    let ends = [".html", ".js", ".css", ".md", ".json", ".csv", ".mp4", ".zip", ".pdf", ".png", ".exe", ".dmg"];
    bits.windows(2).any(|w| digits(w[0]) && units.contains(&w[1])) || bits.windows(3).any(|w| digits(w[0]) && matches!(w[1], "x" | "×") && digits(w[2])) || bits.iter().any(|w| ends.iter().any(|e| w.ends_with(e)) || digits(w) && units.iter().any(|u| w.ends_with(u)))
}

fn coded(s: &str) -> bool {
    s.split(|c: char| !c.is_alphanumeric()).any(|w| ["HTML", "CSS", "CSV", "JSON", "XML", "SVG", "MP4", "WebM", "ProRes", "PDF", "YAML", "SQL", "CLI", "SDK", "changelog"].contains(&w) || (2..=3).contains(&w.len()) && w.starts_with(|c: char| c.is_ascii_uppercase()) && w.ends_with(|c: char| c.is_ascii_digit()))
}

fn gives(s: &str) -> bool {
    let low = s.to_lowercase().replace('’', "'");
    low.split(|c: char| !c.is_alphanumeric() && c != '\'').any(|w| matches!(w, "you" | "your" | "yours" | "you'll" | "you're" | "free" | "never" | "without" | "save" | "saves" | "faster" | "less"))
}

fn hangs(s: &str) -> bool {
    let low = s.to_lowercase();
    ["you bring ", "you get ", "you give ", "you need ", "you start with ", "you receive "].iter().any(|k| low.starts_with(k))
}

fn small_print(s: &str) -> bool {
    let low = s.to_lowercase();
    let bits: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let sure = ["source", "sources", "credit", "credits", "licence", "licences", "license", "licenses", "legal", "imprint", "impressum", "attribution", "attributions", "disclaimer", "colophon", "acknowledgements", "terms", "privacy", "bildnachweis", "quellen"];
    let also = ["and", "the", "of", "for", "notice", "notices", "policy", "conditions", "use", "image", "images", "photo", "photos", "picture", "pictures", "music", "font", "fonts"];
    bits.iter().any(|w| sure.contains(w)) && bits.iter().all(|w| sure.contains(w) || also.contains(w))
}

fn restates(says: &str, promise: &str, name: &str) -> bool {
    let small = ["and", "with", "your", "you", "from", "for", "the", "that", "this", "are", "our", "has", "have", "one", "all", "not", "into"];
    let set = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2 && !small.contains(w)).map(str::to_string).collect::<std::collections::HashSet<_>>();
    let (a, b) = (set(says), set(promise));
    let both = a.intersection(&b).count();
    both >= 2 && both * 10 >= a.len() * 4 || !name.is_empty() && [" is a ", " is an ", " is the "].iter().any(|k| says.to_lowercase().starts_with(&format!("{}{k}", name.to_lowercase())))
}

fn drawn(says: &str) -> Option<&'static str> {
    let sure = [("coffee", "cup"), ("espresso", "cup"), ("teapot", "teapot"), ("book", "book"), ("books", "book"), ("lesson", "book"), ("lessons", "book"), ("classes", "book"), ("bread", "loaf"), ("sourdough", "loaf"), ("cake", "cake"), ("cakes", "cake"), ("cupcakes", "cupcake"), ("pizza", "pizza"), ("burger", "burger"), ("burgers", "burger"), ("noodles", "noodles"), ("bicycle", "bike"), ("bicycles", "bike"), ("bike", "bike"), ("bikes", "bike"), ("dog", "dog"), ("dogs", "dog"), ("cats", "cat"), ("flowers", "flower"), ("chair", "chair"), ("chairs", "chair"), ("sofa", "sofa"), ("sofas", "sofa"), ("lamp", "lamp"), ("lamps", "lamp"), ("candles", "candle"), ("camera", "camera"), ("laptop", "laptop"), ("headphones", "headphones"), ("umbrella", "umbrella"), ("toothbrush", "toothbrush"), ("glasses", "glasses"), ("scissors", "scissors"), ("calendar", "calendar"), ("phone", "phone")];
    let low = says.to_lowercase();
    if ["by phone", "phone call", "phone number", "book a", "book your", "book now", "book the", "book online", "hot dog", "a class of its"].iter().any(|k| low.contains(k)) {
        return None;
    }
    let bits: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if bits.windows(2).any(|w| matches!(w[0], "a" | "your" | "every" | "each") && w[1] == "class") {
        return Some("book");
    }
    let mut hits: Vec<&str> = bits.iter().filter_map(|w| sure.iter().find(|s| s.0 == *w).map(|s| s.1)).collect();
    hits.dedup();
    if hits.len() == 1 { Some(hits[0]) } else { None }
}

fn every_in(e: &ElementRef, what: &str) -> usize {
    scraper::Selector::parse(what).map_or(0, |s| e.select(&s).count())
}

fn schema(all: &Html) -> Vec<Value> {
    fn open(v: Value, out: &mut Vec<Value>) {
        match v {
            Value::Array(a) => a.into_iter().for_each(|x| open(x, out)),
            Value::Object(mut o) => {
                if let Some(g) = o.remove("@graph") {
                    open(g, out);
                }
                out.push(Value::Object(o));
            }
            _ => {}
        }
    }
    let mut out = vec![];
    every(all, "script[type=\"application/ld+json\"]").iter().filter_map(|s| serde_json::from_str(&s.text().collect::<String>()).ok()).for_each(|v| open(v, &mut out));
    out
}

fn kind(v: &Value, names: &[&str]) -> bool {
    let is = |t: &Value| t.as_str().is_some_and(|t| names.iter().any(|n| t.ends_with(n)));
    is(&v["@type"]) || v["@type"].as_array().is_some_and(|a| a.iter().any(is))
}

pub fn css(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("/*") {
        clean += &rest[..i];
        rest = rest[i + 2..].find("*/").map_or("", |j| &rest[i + 2 + j + 2..]);
    }
    clean += rest;
    let mut out = vec![];
    let mut name = String::new();
    let mut from = 0;
    for (i, c) in clean.char_indices().filter(|(_, c)| matches!(c, '{' | '}')) {
        let part = clean[from..i].trim();
        if c == '{' {
            name = part.rsplit(['}', ';']).next().unwrap_or("").trim().to_string();
        } else if !name.is_empty() {
            let mut held = vec![];
            let mut deep = 0;
            let mut start = 0;
            for (k, c) in part.char_indices().chain([(part.len(), ';')]) {
                match c {
                    '(' => deep += 1,
                    ')' => deep -= 1,
                    ';' if deep <= 0 => {
                        if let Some((a, b)) = part[start..k].split_once(':') {
                            held.push((a.trim().to_lowercase(), b.replace("!important", "").trim().to_string()));
                        }
                        start = k + 1;
                    }
                    _ => {}
                }
            }
            out.push((std::mem::take(&mut name), held));
        }
        from = i + 1;
    }
    out
}

fn solved(v: &str, vars: &HashMap<String, String>, deep: usize) -> Option<String> {
    let Some(i) = v.find("var(").filter(|_| deep < 6) else { return Some(v.trim().to_string()) };
    let end = v[i..].char_indices().scan(0, |n, (k, c)| { *n += (c == '(') as i32 - (c == ')') as i32; Some((k, c, *n)) }).find(|x| x.1 == ')' && x.2 == 0)?.0 + i;
    let (name, other) = v[i + 4..end].split_once(',').map_or((v[i + 4..end].trim(), None), |(a, b)| (a.trim(), Some(b.trim())));
    let new = vars.get(name).map(String::as_str).or(other)?;
    solved(&format!("{}{new}{}", &v[..i], &v[end + 1..]), vars, deep + 1)
}

fn colour(v: &str, vars: &HashMap<String, String>) -> Option<[f64; 3]> {
    let v = solved(v, vars, 0)?;
    let v = v.trim();
    let end = if v.contains('(') { v.find(')')? + 1 } else { v.find(' ').unwrap_or(v.len()) };
    let c = crate::style::color(&v[..end]).ok()?;
    (c.components[3] > 0.9).then(|| std::array::from_fn(|i| c.components[i].clamp(0.0, 1.0) as f64))
}

fn strong(c: [f64; 3]) -> bool {
    let (a, b) = (c.iter().copied().fold(0.0, f64::max), c.iter().copied().fold(1.0, f64::min));
    a - b >= 0.18 && a + b < 1.86 && a > 0.16
}

fn hex(c: [f64; 3]) -> String {
    format!("#{}", c.map(|v| format!("{:02x}", (v * 255.0).round() as u8)).join(""))
}

fn light(c: [f64; 3]) -> f64 {
    let v = c.map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]
}

fn hue(c: [f64; 3]) -> f64 {
    let (a, b) = (c.iter().copied().fold(0.0, f64::max), c.iter().copied().fold(1.0, f64::min));
    let d = (a - b).max(1e-9);
    let h = if a == c[0] { (c[1] - c[2]) / d } else if a == c[1] { 2.0 + (c[2] - c[0]) / d } else { 4.0 + (c[0] - c[1]) / d };
    (h * 60.0).rem_euclid(360.0)
}

fn turned(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = (hue(a) - hue(b)).abs();
    d.min(360.0 - d)
}

fn main_colour(file: &Path) -> Option<(Option<[f64; 3]>, bool)> {
    let i = image::open(file).ok()?.thumbnail(64, 64).to_rgba8();
    let mut bins: HashMap<u8, (f64, [f64; 3])> = HashMap::new();
    let (mut lit, mut all) = (0.0, 0.0);
    for p in i.pixels().filter(|p| p[3] > 160) {
        let c = [p[0], p[1], p[2]].map(|v| v as f64 / 255.0);
        (lit, all) = (lit + light(c), all + 1.0);
        if strong(c) {
            let e = bins.entry((hue(c) / 24.0) as u8).or_default();
            e.0 += 1.0;
            (0..3).for_each(|k| e.1[k] += c[k]);
        }
    }
    let clear = i.pixels().filter(|p| p[3] < 40).count() * 4 > i.pixels().len();
    let white = i.pixels().filter(|p| p[3] > 160 && p.0[..3].iter().all(|v| *v > 236)).count() as f64;
    let soft = i.pixels().filter(|p| p[3] > 160 && p.0[..3].iter().all(|v| *v > 190)).count() as f64;
    let pale = all > 0.0 && (lit / all > 0.6 || clear && (white > all * 0.45 || soft > all * 0.7));
    let best = bins.into_values().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|b| b.0 > all * 0.06).map(|b| b.1.map(|v| v / b.0));
    Some((best, pale && (best.is_some() || clear)))
}

fn look(file: &Path) -> Option<Vec<f64>> {
    let i = image::open(file).ok()?;
    let (w, h) = (i.width(), i.height());
    let s = w.min(h);
    let i = i.crop_imm((w - s) / 2, (h - s) / 2, s, s).thumbnail_exact(12, 12).to_rgb8();
    let v: Vec<f64> = i.pixels().flat_map(|p| p.0.map(f64::from)).collect();
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let size = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>().sqrt();
    (size > 1.0).then(|| v.iter().map(|x| (x - mean) / size).collect())
}

type Grid = (usize, usize, Vec<f64>);

fn grid(i: &image::DynamicImage, wide: u32) -> Grid {
    let high = ((i.height() * wide) as f64 / i.width() as f64).round().max(4.0) as u32;
    let i = i.thumbnail_exact(wide, high).to_rgb8();
    (wide as usize, high as usize, i.pixels().flat_map(|p| p.0.map(f64::from)).collect())
}

fn patch(g: &Grid, x: usize, y: usize, w: usize, h: usize) -> (Vec<f64>, f64) {
    let v: Vec<f64> = (y..y + h).flat_map(|r| g.2[(r * g.0 + x) * 3..(r * g.0 + x + w) * 3].iter().copied()).collect();
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let v: Vec<f64> = v.iter().map(|a| a - mean).collect();
    let size = v.iter().map(|a| a * a).sum::<f64>().sqrt();
    (v, size)
}

fn cut_from(whole: &[Grid], part: &Grid) -> bool {
    let (w, h) = (22, part.1.min(14));
    let (mid, size) = patch(part, (part.0 - w) / 2, (part.1 - h) / 2, w, h);
    size > 200.0
        && whole.iter().filter(|g| g.0 >= w && g.1 >= h).any(|g| {
            (0..=g.1 - h).any(|y| {
                (0..=g.0 - w).any(|x| {
                    let (v, s) = patch(g, x, y, w, h);
                    v.iter().zip(&mid).map(|(a, b)| a * b).sum::<f64>() > 0.94 * size * s.max(200.0)
                })
            })
        })
}

fn same_photos(shots: &mut [Picture]) {
    let looks: Vec<_> = shots.iter().map(|p| look(&p.path)).collect();
    let grids: Vec<Vec<Grid>> = shots
        .iter()
        .map(|p| image::open(&p.path).map_or(vec![], |i| {
            let i = i.thumbnail(180, 400);
            [40, 28, 32, 36, 45, 50, 56, 63, 70].map(|w| grid(&i, w)).to_vec()
        }))
        .collect();
    let shape = |p: &Picture| p.size.0 as f64 / p.size.1 as f64;
    let cut = |i: usize, j: usize| {
        let (a, b) = (shape(&shots[i]), shape(&shots[j]));
        a.max(b) > a.min(b) * 1.04 && !grids[i].is_empty() && !grids[j].is_empty() && (cut_from(&grids[i], &grids[j][0]) || cut_from(&grids[j], &grids[i][0]))
    };
    let mut kin: Vec<usize> = (0..shots.len()).collect();
    for i in 0..shots.len() {
        for j in 0..i {
            let like = looks[i].as_ref().zip(looks[j].as_ref()).is_some_and(|(a, b)| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>() > 0.98);
            if kin[i] != kin[j] && (like || cut(i, j)) {
                let (a, b) = (kin[i], kin[j]);
                kin.iter_mut().filter(|k| **k == a).for_each(|k| *k = b);
            }
        }
    }
    let area = |p: &Picture| p.size.0 as u64 * p.size.1 as u64;
    let best: Vec<usize> = (0..shots.len())
        .map(|i| {
            (0..shots.len()).filter(|j| kin[*j] == kin[i]).max_by_key(|j| (area(&shots[*j]), std::cmp::Reverse(*j))).unwrap_or(i)
        })
        .collect();
    let all = shots.to_vec();
    for (i, b) in best.into_iter().enumerate().filter(|(i, b)| i != b) {
        shots[i] = Picture { near: all[i].near, ..all[b].clone() };
    }
}

fn tones(file: &Path) -> (f64, f64) {
    let Ok(i) = image::open(file) else { return (1.0, 1.0) };
    let i = i.to_rgb8();
    let mut tones: HashMap<[u8; 3], usize> = HashMap::new();
    let mut all = 0;
    for y in (0..i.height()).step_by(7) {
        for x in (0..i.width()).step_by(5) {
            *tones.entry(i.get_pixel(x, y).0.map(|v| v >> 2)).or_default() += 1;
            all += 1;
        }
    }
    let mut most: Vec<usize> = tones.into_values().collect();
    most.sort_unstable_by(|a, b| b.cmp(a));
    let share = |n: usize| most.iter().take(n).sum::<usize>() as f64 / f64::max(all as f64, 1.0);
    (share(1), share(6))
}

struct Hues {
    list: Vec<([f64; 3], f64, Vec<&'static str>)>,
}

impl Hues {
    fn add(&mut self, c: Option<[f64; 3]>, worth: f64, from: &'static str) {
        let Some(c) = c.filter(|c| strong(*c)) else { return };
        let near = |a: &[f64; 3]| (0..3).map(|i| (a[i] - c[i]).powi(2)).sum::<f64>().sqrt() < 0.16;
        match self.list.iter_mut().find(|h| near(&h.0)) {
            Some(h) if h.2.contains(&from) => h.1 += worth * 0.04,
            Some(h) => {
                h.1 += worth;
                h.2.push(from);
            }
            None => self.list.push((c, worth, vec![from])),
        }
    }
}

fn sources(e: &ElementRef) -> Vec<String> {
    let v = e.value();
    let widest = |list: &str| list.split(", ").filter_map(|p| { let mut b = p.split_whitespace(); Some((b.next()?.trim_end_matches(',').to_string(), b.next().and_then(|w| w.trim_end_matches(['w', 'x', ',']).parse::<f64>().ok()).unwrap_or(1.0))) }).max_by(|a, b| { let k = |w: f64| if w > 2600.0 { 1.0 / w } else { w }; k(a.1).total_cmp(&k(b.1)) }).map(|p| p.0);
    let style = v.attr("style").unwrap_or("");
    let drawn = style.find("url(").map(|i| style[i + 4..].split(')').next().unwrap_or("").trim_matches(['"', '\'', ' ']).to_string());
    let own = |k: &str| v.attr(k).map(str::to_string);
    if v.name() == "video" {
        return own("poster").into_iter().filter(|l| !l.is_empty()).collect();
    }
    [v.attr("srcset").and_then(widest), v.attr("data-srcset").and_then(widest), own("data-src"), own("data-lazy-src"), own("src"), drawn].into_iter().flatten().filter(|l| !l.is_empty()).collect()
}

fn large(all: &Html) -> Vec<(ElementRef<'_>, Vec<String>)> {
    let quiet = |x: &ElementRef| matches!(x.value().name(), "nav" | "footer" | "noscript" | "template") || x.value().attr("hidden").is_some();
    every(all, "img, video[poster], source[srcset], [style*=\"background-image\"], [style*=\"background:\"]").into_iter().filter(|e| !e.ancestors().filter_map(ElementRef::wrap).filter(|x| !matches!(x.value().name(), "body" | "html" | "main")).take(2).any(|x| thoughts::praise(&x) || x.children().filter_map(ElementRef::wrap).any(|c| thoughts::praise(&c) || c.children().filter_map(ElementRef::wrap).any(|k| thoughts::praise(&k))))).filter(|e| !quiet(e) && !e.ancestors().filter_map(ElementRef::wrap).any(|x| quiet(&x))).filter(|e| {
        let about = ["class", "id", "alt"].iter().filter_map(|k| e.value().attr(k)).collect::<Vec<_>>().join(" ").to_lowercase();
        !["logo", "avatar", "icon", "badge", "flag", "pixel", "tracking"].iter().any(|k| about.contains(k))
    }).map(|e| { let s = sources(&e); (e, s) }).filter(|e| !e.1.is_empty()).collect()
}

fn letters(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn of_the_site(e: &ElementRef, all: &Html, host: &str) -> bool {
    let up: Vec<ElementRef> = std::iter::once(*e).chain(e.ancestors().filter_map(ElementRef::wrap)).take_while(|x| !matches!(x.value().name(), "body" | "html")).collect();
    let called = |x: &ElementRef| ["class", "id"].iter().filter_map(|k| x.value().attr(k)).flat_map(str::split_whitespace).filter(|w| !w.contains(':')).map(|w| format!("{} ", w.to_lowercase())).collect::<String>();
    let others = |c: &str| ["footer", "sponsor", "partner", "payment"].iter().any(|o| c.contains(o)) || c.split(|c: char| !c.is_alphanumeric()).any(|w| ["delivery", "shipping", "social", "client", "customer", "press", "award", "certif", "trust"].iter().any(|o| w.starts_with(o)));
    if up.iter().any(|x| matches!(x.value().name(), "footer" | "noscript" | "template") || x.value().attr("role") == Some("contentinfo") || others(&called(x))) {
        return false;
    }
    if up.iter().take(3).any(|x| called(x).split(|c: char| !c.is_alphanumeric()).any(|w| ["flag", "flags", "lang", "language", "languages", "locale", "country", "region"].contains(&w))) {
        return false;
    }
    let link = up.iter().find(|x| x.value().name() == "a");
    let href = link.and_then(|a| a.value().attr("href")).unwrap_or("").trim();
    let bare = |h: &str| h.split(['/', '?', '#', ':']).next().unwrap_or("").trim_start_matches("www.").to_lowercase();
    let far = href.split_once("//").filter(|(a, _)| a.is_empty() || a.ends_with(':'));
    if far.is_some_and(|(_, h)| { let h = bare(h); host.is_empty() || h != host && !host.ends_with(&format!(".{h}")) }) {
        return false;
    }
    let path = far.map_or(href, |(_, h)| h.find('/').map_or("/", |i| &h[i..])).split(['?', '#']).next().unwrap_or("");
    let step = path.trim_start_matches('.').trim_matches('/');
    let first = !path.is_empty() && (step.is_empty() || step.starts_with("index.") && !step.contains('/') || step.split('-').all(|w| w.len() == 2));
    let file = e.value().attr("src").or(e.value().attr("data-src")).filter(|l| !l.starts_with("data:")).and_then(|l| l.split(['?', '#']).next()).and_then(|l| l.rsplit('/').next()).unwrap_or("");
    let inner = e.descendants().filter_map(ElementRef::wrap).find(|x| x.value().name() == "title").map(|x| words(&x)).unwrap_or_default();
    let near = up.iter().take(4).map(called).collect::<String>();
    let sign = near.contains("logo") || near.contains("brand") || file.to_lowercase().contains("logo");
    if !sign && !first {
        return false;
    }
    let title = every(all, "title").first().map(|t| letters(&words(t))).unwrap_or_default();
    let own: Vec<String> = every(all, "meta").iter().filter(|m| m.value().attr("property").or(m.value().attr("name")).is_some_and(|n| matches!(n, "og:site_name" | "application-name"))).filter_map(|m| m.value().attr("content")).chain(host.rsplit_once('.').and_then(|h| h.0.split('.').max_by_key(|l| l.len()))).map(letters).filter(|n| n.chars().count() > 1).collect();
    let says = [e.value().attr("alt"), e.value().attr("aria-label"), e.value().attr("title"), link.and_then(|a| a.value().attr("aria-label")), Some(inner.as_str()), Some(file)];
    let named = says.into_iter().flatten().any(|t| {
        let whole = letters(t);
        own.iter().any(|n| if n.chars().count() > 2 { whole.contains(n.as_str()) } else { t.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == n) }) || whole.chars().count() > 3 && title.contains(&whole)
    });
    let top = up.iter().any(|x| matches!(x.value().name(), "header" | "nav") || x.value().attr("role") == Some("banner") || { let c = called(x); ["header", "navbar", "masthead", "topbar"].iter().any(|k| c.contains(k)) });
    let house = [called(e), file.to_lowercase(), inner.to_lowercase()].iter().any(|t| t.contains("home") || t.contains("house"));
    let icon = e.value().name() == "svg" && matches!(e.value().attr("viewBox"), Some("0 0 24 24" | "0 0 20 20" | "0 0 16 16"));
    named && sign || first && !house && (named || top && (sign || !icon))
}

fn address(host: &str, url: &str) -> String {
    let path = url.split("//").nth(1).and_then(|u| u.split_once('/')).map_or("", |x| x.1).split(['?', '#']).next().unwrap_or("").trim_matches('/');
    let language = path.split(['-', '_']).all(|b| b.len() == 2 && b.chars().all(|c| c.is_ascii_alphabetic()));
    let index = path.rsplit('/').next().is_some_and(|f| f.starts_with("index.") || f.starts_with("default."));
    let path = if index { path.rsplit_once('/').map_or("", |x| x.0) } else { path };
    if path.is_empty() || matches!(path.to_lowercase().as_str(), "home" | "homepage" | "start" | "startseite" | "accueil" | "inicio") || language || path.contains('%') || host.len() + path.len() > 40 { host.to_string() } else { format!("{host}/{path}") }
}

fn marks(all: &Html, ld: &[Value], host: &str) -> Vec<String> {
    let mark = every(all, "img").into_iter().filter(|i| of_the_site(i, all, host)).find_map(|i| sources(&i).into_iter().next());
    let own = letters(host.rsplit_once('.').and_then(|h| h.0.split('.').max_by_key(|l| l.len())).unwrap_or(""));
    let title = every(all, "title").first().map(|t| letters(&words(t))).unwrap_or_default();
    let ours = |v: &&Value| v["name"].as_str().map(letters).is_none_or(|n| n.is_empty() || title.contains(&n) || !own.is_empty() && (n.contains(&own) || own.contains(&n))) || !host.is_empty() && v["url"].as_str().is_some_and(|u| u.contains(host));
    let from_ld = ld.iter().filter(ours).filter_map(|v| v["logo"].as_str().or(v["logo"]["url"].as_str())).map(str::to_string).next();
    let icon = |s: &str| every(all, s).iter().filter_map(|l| l.value().attr("href").map(str::to_string)).next();
    [mark, from_ld, icon("link[rel~=apple-touch-icon]"), icon("link[rel~=icon]")].into_iter().flatten().collect()
}

pub fn walled(html: &str) -> bool {
    let low = html.to_lowercase();
    if low.matches("<p>").count() + low.matches("<p ").count() > 9 {
        return false;
    }
    if ["id=\"anubis_challenge\"", "_cf_chl_opt", "captcha-delivery.com", "gokuprops", "id=\"px-captcha\""].iter().any(|k| low.contains(k)) || low.len() < 4000 && low.contains("_incapsula_resource") {
        return true;
    }
    let said = every(&Html::parse_document(html), "title, h1").iter().map(words).collect::<Vec<_>>().join(" \n ").to_lowercase().replace('\u{2019}', "'");
    ["you're not a bot", "you are not a bot", "you're not a robot", "you are not a robot", "checking your browser", "verify you are human", "verify that you are human", "verifying you are human", "sie kein roboter", "n'êtes pas un robot", "no eres un robot", "non sei un robot"].iter().any(|k| said.contains(k))
}

pub fn wants(html: &str, host: &str) -> Wants {
    let all = Html::parse_document(html);
    let card = every(&all, "meta").iter().filter(|m| m.value().attr("property").or(m.value().attr("name")).is_some_and(|n| matches!(n, "og:image" | "twitter:image"))).filter_map(|m| m.value().attr("content").map(str::to_string)).next();
    Wants {
        base: every(&all, "base[href]").first().and_then(|b| b.value().attr("href").map(str::to_string)),
        styles: every(&all, "link[href]").iter().filter(|l| l.value().attr("rel").is_some_and(|r| r.to_lowercase().contains("stylesheet"))).filter_map(|l| l.value().attr("href").map(str::to_string)).collect(),
        marks: card.into_iter().chain(marks(&all, &schema(&all), host.trim_start_matches("www."))).collect(),
        pictures: large(&all).into_iter().filter_map(|(_, s)| s.into_iter().find(|l| !l.starts_with("data:"))).collect(),
    }
}

fn beside_the_point(e: &ElementRef, link: &str) -> Option<&'static str> {
    let alt = e.value().attr("alt").unwrap_or("").to_lowercase();
    let file = e.value().attr("src").unwrap_or(link).to_lowercase();
    if ["video thumbnail", "play video", "video preview", "vorschaubild"].iter().any(|k| alt.contains(k)) || ["video-thumb", "video_thumb", "videothumb", "ytimg.com"].iter().any(|k| file.contains(k)) {
        return Some("the still of a video, with its play sign");
    }
    let pictured = |x: &ElementRef| x.descendants().filter_map(ElementRef::wrap).filter(|d| matches!(d.value().name(), "img" | "video")).count();
    let card = e.ancestors().filter_map(ElementRef::wrap).take(5).take_while(|x| !matches!(x.value().name(), "body" | "main" | "html") && pictured(x) < 2).last()?;
    let told: String = words(&card).chars().take(300).collect();
    if thoughts::sad(&told) {
        return Some("it stands beside a sad story, it may show a person of it");
    }
    thoughts::recap(&told).then_some("it looks back at something that is over")
}

fn no_thing(file: &Path) -> Option<&'static str> {
    let i = image::open(file).ok()?.thumbnail_exact(64, 64).to_rgba8();
    let all = i.pixels().len();
    if i.pixels().filter(|p| p[3] < 200).count() * 10 > all {
        return None;
    }
    let mut same: HashMap<[u8; 3], usize> = HashMap::new();
    let mut hues = [0usize; 36];
    let (mut lit, mut dark) = (0, 0);
    for p in i.pixels() {
        *same.entry([p[0] >> 3, p[1] >> 3, p[2] >> 3]).or_default() += 1;
        let c = [p[0], p[1], p[2]].map(|v| v as f64 / 255.0);
        let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        if most <= 0.2 {
            dark += 1;
        } else if most - least > most * 0.55 {
            hues[(hue(c) / 10.0) as usize % 36] += 1;
            lit += 1;
        }
    }
    let one = (0..36).map(|k| (0..4).map(|j| hues[(k + j) % 36]).sum::<usize>()).max().unwrap_or(0);
    (same.values().max().is_some_and(|n| n * 100 >= all * 97) || lit * 10 >= all * 3 && (one + dark) * 1000 >= all * 955).then_some("nearly one colour, it shows no thing")
}

fn pictures(all: &Html, find: &dyn Fn(&str) -> Option<(String, PathBuf)>, away: &mut usize, unfit: &mut Vec<(String, &str)>) -> Vec<Picture> {
    let mut out: Vec<Picture> = vec![];
    for (e, links) in large(all) {
        let Some((link, path)) = links.iter().find_map(|l| find(l)) else {
            *away += usize::from(links.iter().any(|l| !l.starts_with("data:")));
            continue;
        };
        let Ok(size) = image::image_dimensions(&path) else { continue };
        let shape = size.0 as f64 / size.1 as f64;
        if size.0 >= 480 && size.1 >= 270 && (0.42..=2.7).contains(&shape) && !out.iter().any(|p| p.path == path) && tones(&path).0 < 0.88 {
            match beside_the_point(&e, &link).or_else(|| no_thing(&path)).or_else(|| crate::shown::sign(&path).then_some("a logo or a flat sign, it may belong to somebody else")) {
                Some(why) => unfit.push((link, why)),
                None => out.push(Picture { link, path, size, near: Some(e.id()) }),
            }
        }
    }
    out
}

fn filed_as(e: &ElementRef) -> Option<String> {
    let link = ["src", "data-src"].iter().find_map(|k| e.value().attr(k).filter(|l| !l.starts_with("data:"))).or_else(|| e.value().attr("srcset").and_then(|l| l.split_whitespace().next()))?;
    let link = link.split(['?', '#']).next().unwrap_or("").to_string();
    [".jpg", ".jpeg", ".png", ".webp", ".avif"].iter().any(|k| link.to_lowercase().ends_with(k)).then_some(link)
}

fn holds(e: &ElementRef, p: &Picture) -> bool {
    let Some(near) = p.near else { return false };
    let own = e.tree().get(near).and_then(ElementRef::wrap).and_then(|x| filed_as(&x));
    e.descendants().any(|d| d.id() == near || own.is_some() && ElementRef::wrap(d).is_some_and(|x| x.value().name() == "img" && filed_as(&x) == own))
}

fn shows_another(h: &ElementRef, all: &[Picture]) -> bool {
    let mut held = h.parent().and_then(ElementRef::wrap);
    for _ in 0..3 {
        let Some(e) = held.filter(|e| !matches!(e.value().name(), "body" | "main" | "html")) else { return false };
        let inside: Vec<ElementRef> = e.descendants().filter_map(ElementRef::wrap).collect();
        let small = |x: &ElementRef| x.value().attr("width").and_then(|w| w.trim_end_matches("px").parse::<f64>().ok()).is_some_and(|w| w <= 200.0) || x.value().attr("src").is_some_and(|s| s.split(['?', '#']).next().unwrap_or("").ends_with(".svg") || s.starts_with("data:"));
        let own: Vec<&ElementRef> = inside.iter().filter(|x| x.value().name() == "img" && !small(x)).collect();
        if !own.is_empty() {
            let heads = inside.iter().filter(|x| matches!(x.value().name(), "h1" | "h2" | "h3")).count();
            return heads <= 1 && own.len() <= 2 && !all.iter().any(|p| holds(&e, p));
        }
        held = e.parent().and_then(ElementRef::wrap);
    }
    false
}

fn beside_it<'a>(h: &ElementRef, all: &'a [Picture]) -> Option<&'a Picture> {
    let mut held = if h.value().name() == "li" { Some(*h) } else { h.parent().and_then(ElementRef::wrap) };
    for _ in 0..4 {
        let e = held?;
        if matches!(e.value().name(), "body" | "main" | "html") {
            return None;
        }
        let mut inside: Vec<_> = all.iter().filter(|p| p.near.is_some_and(|n| e.descendants().any(|d| d.id() == n))).collect();
        if inside.is_empty() {
            inside = all.iter().filter(|p| holds(&e, p)).collect();
        }
        if !inside.is_empty() {
            let heads = e.descendants().filter_map(ElementRef::wrap).filter(|x| matches!(x.value().name(), "h1" | "h2" | "h3")).count();
            return inside.first().copied().filter(|_| heads <= 2 && inside.len() <= 2);
        }
        if h.value().name() == "li" {
            return None;
        }
        held = e.parent().and_then(ElementRef::wrap);
    }
    None
}

fn drawn_logo(all: &Html, vars: &HashMap<String, String>, host: &str) -> Option<(String, (f64, f64))> {
    let e = every(all, "svg").into_iter().find(|e| of_the_site(e, all, host))?;
    let text = e.html();
    let view: Vec<f64> = e.value().attr("viewBox").or(e.value().attr("viewbox"))?.split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
    if text.contains("<use") || text.contains("<image") || text.len() > 60_000 || view.len() != 4 || !(0.4..=2.4).contains(&(view[2] / view[3].max(0.01))) {
        return None;
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("var(") {
        let end = rest[i..].find(')')? + i + 1;
        out += &rest[..i];
        out += &solved(&rest[i..end], vars, 0).unwrap_or("#16161a".into());
        rest = &rest[end..];
    }
    out += rest;
    let out = out.replace("currentColor", "#16161a").replace("currentcolor", "#16161a");
    let out = if out.contains("xmlns=") { out } else { out.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1) };
    Some((out, (view[2], view[3])))
}

fn empty(file: &Path) -> bool {
    let Ok(i) = image::open(file) else { return true };
    let i = i.to_rgba8();
    let seen = i.pixels().filter(|p| p.0[3] > 40).count();
    let clear = seen < i.pixels().len();
    seen * 200 < i.pixels().len() || !clear && i.pixels().all(|p| p.0[..3].iter().all(|v| *v > 236))
}

fn relative(from: &Path, to: &Path) -> String {
    fn here(p: &Path) -> &Path {
        if p.as_os_str().is_empty() { Path::new(".") } else { p }
    }
    let real = |p: &Path| here(p).canonicalize().ok();
    let full = |p: &Path| std::path::absolute(here(p)).unwrap_or(p.to_path_buf());
    let (a, b) = match (real(from), to.parent().and_then(real), to.file_name()) {
        (Some(a), Some(b), Some(name)) => (a, b.join(name)),
        _ => (full(from), full(to)),
    };
    let (a, b): (Vec<_>, Vec<_>) = (a.components().collect(), b.components().collect());
    let n = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if n == 0 {
        return to.to_string_lossy().replace('\\', "/");
    }
    let up = std::iter::repeat_n("..".to_string(), a.len() - n);
    up.chain(b[n..].iter().map(|c| c.as_os_str().to_string_lossy().to_string())).collect::<Vec<_>>().join("/")
}

pub fn read(file: &str, text: &str, out: &Path, shelf: &Path, links: &Links) -> Result<Site, String> {
    let dir = Path::new(file).parent().unwrap_or(Path::new("")).to_path_buf();
    let home = out.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut all = Html::parse_document(text);
    for n in all.tree.values_mut() {
        match n {
            scraper::Node::Text(t) if !t.text.is_ascii() => t.text = thoughts::mended(&t.text).into(),
            scraper::Node::Element(e) if e.name() == "meta" => e.attrs.iter_mut().filter(|a| &*a.0.local == "content" && !a.1.is_ascii() && !a.1.contains("://")).for_each(|a| a.1 = thoughts::mended(&a.1).into()),
            _ => {}
        }
    }
    let shown_text: String = all.root_element().text().collect::<String>() + &every(&all, "meta[content]").iter().filter_map(|m| m.value().attr("content")).collect::<String>();
    let lacks = crate::film::Ruler::new(&home).lacks(&shown_text);
    let clean = |s: &str| s.replace(|c| lacks.contains(&c) && !matches!(c, '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ff65}'), " ");
    if !lacks.is_empty() {
        for n in all.tree.values_mut() {
            if let scraper::Node::Text(t) = n {
                t.text = clean(&t.text).into();
            }
        }
    }
    let all = all;
    let decoded = |s: String| s.replace("&amp;", "&").replace("&#039;", "'").replace("&#39;", "'").replace("&quot;", "'").replace("&nbsp;", " ");
    let meta = |key: &str| every(&all, "meta").iter().find(|m| m.value().attr("name").or(m.value().attr("property")).is_some_and(|n| n.eq_ignore_ascii_case(key))).and_then(|m| m.value().attr("content")).map(|v| decoded(clean(v)).split_whitespace().collect::<Vec<_>>().join(" ")).filter(|v| !v.is_empty());
    let full_title = decoded(every(&all, "title").first().map(words).unwrap_or_default());
    let title = thoughts::title(&full_title);
    let ld = schema(&all);
    let parts: Vec<ElementRef> = every(&all, "h1, h2, h3, p, li, time, figcaption").into_iter().filter(shown).filter(|e| !e.ancestors().filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "blockquote" | "aside" | "form"))).collect();
    let told = |e: &ElementRef| words(e);
    let is = |e: &ElementRef, tags: &[&str]| tags.contains(&e.value().name());
    let about = meta("description").or(meta("og:description"));
    let from = every(&all, "link[rel=canonical]").first().and_then(|l| l.value().attr("href").map(str::to_string)).or(meta("og:url")).or(links.get("").cloned());
    let host = from.as_ref().and_then(|u| u.split("//").nth(1).map(|h| h.split(['/', '?', ':']).next().unwrap_or("").trim_start_matches("www.").to_string())).filter(|h| h.contains('.') && !h.ends_with(".local") && !h.chars().all(|c| c.is_ascii_digit() || c == '.'));
    let address_of = host.as_ref().map(|h| address(h, from.as_deref().unwrap_or("")));
    let head = parts.iter().find(|e| is(e, &["h1"])).map(told).unwrap_or_default();
    let top = format!("{title} {head}").to_lowercase();
    let gate = ["no existe", "no encontrada", "nicht gefunden", "introuvable", "non trovata", "não encontrada", "niet gevonden", "見つかりません", "نہیں ملا", "غير موجودة"].iter().any(|k| top.contains(k));
    let wrong = gate || ["404", "500", "502", "503", "not found", "page couldn", "couldn’t load", "access denied", "forbidden", "just a moment", "attention required", "are you a robot", "are you human", "enable javascript", "error"].iter().any(|k| top.split(|c: char| !c.is_alphanumeric() && !" '’".contains(c)).any(|b| b.trim() == *k || k.contains(' ') && b.contains(k)) || k.len() == 3 && top.starts_with(k));
    let texts = parts.iter().filter(|e| is(e, &["p"]) && told(e).chars().count() > 20).count();
    let instead = "Save the page in your browser (Save as, web page complete) and start that file, or give screenshots and your words in a brief.md";
    if walled(text) {
        return Err(format!("{file} is not the page itself but a check for bots. {instead}"));
    }
    if texts < 3 && !every(&all, "input[type=password]").is_empty() {
        return Err(format!("{file} is a login page, and start does not sign in anywhere. {instead}"));
    }
    if wrong && texts < 4 {
        return Err(format!("{file} is not the page itself but an error or a gate (\"{}\"). {instead}", if title.is_empty() { head.as_str() } else { title.as_str() }));
    }
    let bits: Vec<&str> = [" | ", "｜", " – ", " — ", " -- ", " - ", " · ", ": "].iter().fold(vec![title.as_str()], |b, s| b.into_iter().flat_map(|x| x.split(*s)).collect()).into_iter().map(str::trim).filter(|b| !b.is_empty()).collect();
    let company = ld.iter().find(|v| kind(v, &["Organization", "LocalBusiness", "Restaurant", "Store", "SoftwareApplication", "WebSite", "Person", "Event", "School", "Dentist", "Physician", "MedicalClinic", "CafeOrCoffeeShop", "MobileApplication", "Brand"]));
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let told_name = |key: &str| every(&all, "meta").into_iter().filter(|m| m.value().attr("name").or(m.value().attr("property")).is_some_and(|n| n.eq_ignore_ascii_case(key))).filter_map(|m| m.value().attr("content")).map(|v| decoded(clean(v)).split_whitespace().collect::<Vec<_>>().join(" ")).find(|n| thoughts::named(n));
    let bits: Vec<&str> = if bits.iter().any(|b| thoughts::named(b)) { bits.into_iter().filter(|b| thoughts::named(b) || long(b) > 4).collect() } else { bits };
    let (name, name_from) = told_name("og:site_name").map(|n| (n, "og:site_name")).or(told_name("application-name").map(|n| (n, "application-name"))).or(company.and_then(|v| v["name"].as_str()).filter(|n| long(n) <= 5 && thoughts::named(n)).map(|n| (n.to_string(), "its schema.org data")))
        .or(bits.first().filter(|b| {
            let own = host.as_deref().map(plain).unwrap_or_default();
            let words: Vec<String> = b.split(' ').map(plain).filter(|w| w.chars().count() > 3).collect();
            bits.len() == 1 && title != full_title && long(b) <= 6 && thoughts::named(b) && !words.is_empty() && words.iter().filter(|w| own.contains(w.as_str())).count() * 2 > words.len()
        }).map(|b| (b.to_string(), "the title")))
        .or(bits.iter().filter(|b| long(b) <= 3 && (bits.len() > 1 || long(b) <= 2 || title != full_title)).min_by_key(|b| long(b)).map(|b| (b.to_string(), "the title")))
        .or(host.as_ref().and_then(|h| { let own = plain(h); bits.iter().filter_map(|b| b.split(',').next()).find(|b| long(b) <= 4 && plain(b).len() > 3 && own.contains(&plain(b))).map(|b| (b.trim().to_string(), "the title")) }))
        .or(host.as_ref().map(|h| (h.rsplit_once('.').map_or(h.as_str(), |x| x.0).split('.').max_by_key(|l| l.len()).unwrap_or(h).to_string(), "the address")))
        .or((!head.is_empty() && long(&head) <= 4 && thoughts::named(&head) && plain(&title).contains(&plain(&head))).then(|| (head.clone(), "the main heading")))
        .or(bits.iter().filter(|b| long(b) <= 5 && thoughts::named(b)).min_by_key(|b| long(b)).map(|b| (b.to_string(), "the title"))).unwrap_or_default();
    let folded = |s: &str| plain(s).replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss").replace(['é', 'è', 'ê'], "e").replace('à', "a").replace('ç', "c");
    let stem = host.as_deref().and_then(|h| h.rsplit_once('.')).map(|x| plain(x.0)).unwrap_or_default();
    let address = host.as_deref().is_some_and(|h| plain(h) == plain(&name));
    let (name, name_from) = if name.contains(" | ") || address {
        let own = name.split(" | ").chain(bits.iter().copied()).map(str::trim).filter(|b| !stem.is_empty() && folded(b) == stem && !b.contains('.')).map(str::to_string).next();
        own.map_or((name.clone(), name_from), |n| (n, "the title"))
    } else {
        (name, name_from)
    };
    let spoken = every(&all, "h1, h2, h3, p, li").iter().map(words).collect::<Vec<_>>().join(" ");
    let heads: Vec<String> = every(&all, "h1").iter().map(words).collect();
    let titles: Vec<&str> = bits.iter().copied().chain(heads.iter().map(String::as_str)).collect();
    let (name, name_from) = thoughts::proper(&name, &titles, &spoken).map_or((name, name_from), |n| (n, "the title or the text"));
    let signs: Vec<String> = every(&all, "svg, img").iter().filter(|e| of_the_site(e, &all, host.as_deref().unwrap_or(""))).filter_map(|e| e.value().attr("alt").or(e.value().attr("aria-label")).map(str::to_string)).collect();
    let written = [(vec![full_title.clone()], "the title"), (every(&all, "h1, h2, h3").iter().map(words).collect(), "a heading"), (signs, "the text of its logo")];
    let respelled = if name_from == "the address" { written.iter().find_map(|(all, from)| all.iter().find_map(|t| thoughts::spelled(&name, t)).map(|n| (n, *from))) } else { None };
    let (name, name_from) = respelled.unwrap_or((name, name_from));
    let now = thoughts::this_year();
    let known = thoughts::known(&spoken, now);
    let thin = |s: &str| plain(s) == plain(&name) || size(s) < 2.2 || s.to_lowercase().starts_with("welcome");
    let mut page = thoughts::page(&all);
    let caption = |s: &thoughts::Said| thoughts::leftover(&s.text, &name, &known, now) == Some("a caption");
    let captions: Vec<_> = page.list.iter().filter(|s| caption(s)).map(|s| s.node).collect();
    page.list.retain(|s| !captions.contains(&s.node) || caption(s));
    if let Some(d) = about.as_ref().filter(|d| size(d) <= 9.0 && thoughts::date(d).is_some() && page.when.as_ref().is_none_or(|w| thoughts::date(w).map(|x| x.0) == thoughts::date(d).map(|x| x.0) && size(w) < size(d))) {
        page.when = Some(d.clone());
    }
    if page.when.is_none() {
        let last = |t: &str| t.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4).filter_map(|w| w.parse::<i64>().ok()).filter(|y| (2000..2100).contains(y)).max().unwrap_or(0);
        page.when = about.as_deref().and_then(thoughts::term).filter(|t| last(t) >= last(&page.text));
    }
    let mut on_logo = false;
    if page.when.is_none() {
        let says = |e: &ElementRef| [e.value().attr("alt"), e.value().attr("aria-label"), e.value().attr("title")].into_iter().flatten().map(str::to_string).chain(e.descendants().filter_map(ElementRef::wrap).filter(|x| x.value().name() == "title").map(|x| x.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
        page.when = every(&all, "svg, img").iter().filter(|e| of_the_site(e, &all, host.as_deref().unwrap_or(""))).flat_map(says).find_map(|s| thoughts::logo_date(&s, &full_title, &page.text, thoughts::today()));
        on_logo = page.when.is_some();
    }
    let mut voices = page.lines.clone();
    voices.extend(about.as_deref().map(sentences).unwrap_or_default());
    voices.push(full_title.clone());
    let unsure = |s: &str| thoughts::doubtful(s, &voices, now);
    let low = |s: &str| s.starts_with(char::is_lowercase) && !names(&format!("{s}."), &name) && !plain(s).starts_with(&plain(&name));
    let fair = |s: &str| !thin(s) && !unsure(s) && thoughts::leftover(s, &name, &known, now).is_none() && !thoughts::stance(s) && !thoughts::contact(s) && !thoughts::greets(s, &name) && !thoughts::official(s) && !thoughts::invites(s) && !filed(s) && !price(s) && !small_print(s) && !low(s) && !s.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "here" | "aqui" | "aquí" | "ici")) && (s.ends_with(['.', '!', '。', '۔']) || s.matches([',', '،', '、']).count() < 5);
    let main = page.list.iter().find(|s| s.level == 1 && size(&s.text) >= 3.5).map_or(0, |s| s.at);
    let hinted: Option<String> = about.as_ref().and_then(|a| sentences(a).into_iter().next()).filter(|s| whole(s) && fair(s) && page.when.as_ref() != Some(s));
    let phrase: Option<String> = about.as_ref().and_then(|a| sentences(a).into_iter().next()).filter(|s| low(s) && whole(s) && (4.0..=thoughts::OPENING).contains(&size(s))).or(page.phrase.clone()).filter(|s| !thoughts::invites(s) && !small_print(s) && !price(s)).map(|s| if s.starts_with(char::is_lowercase) { format!("{name}: {s}") } else { s });
    let theirs = |s: &str| s.chars().filter(|c| c.is_alphabetic()).filter(|c| c.is_ascii()).count() * 2 > s.chars().filter(|c| c.is_alphabetic()).count();
    let body = page.list.iter().map(|s| s.text.as_str()).collect::<String>();
    let same_script = |s: &str| body.is_empty() || theirs(s) == theirs(&body);
    let says = [" | ", "｜", " – ", " — ", " -- ", " - ", " · "].iter().fold(vec![title.as_str()], |b, s| b.into_iter().flat_map(|x| x.split(*s)).collect()).into_iter().map(str::trim).filter(|s| size(s) >= 3.5 && whole(s) && fair(s)).max_by(|a, b| size(a).total_cmp(&size(b))).map(str::to_string);
    let short = [" | ", "｜", " – ", " — ", " -- ", " - ", " · "].iter().fold(vec![title.as_str()], |b, s| b.into_iter().flat_map(|x| x.split(*s)).collect()).into_iter().map(str::trim).filter(|s| size(s) >= 2.8 && s.split(' ').count() > 2 && !names(s, &name) && whole(s) && fair(s)).max_by(|a, b| size(a).total_cmp(&size(b))).map(str::to_string);
    let second: Option<String> = about.as_ref().and_then(|a| sentences(a).into_iter().nth(1)).filter(|s| whole(s) && fair(s) && alone(s) && size(s) <= thoughts::OPENING);
    let silent = every(&all, "h1").iter().map(words).map(|h| [" - ", " | ", " – "].iter().fold(h, |h, s| h.split(*s).next().unwrap_or("").to_string())).find(|h| size(h) >= 3.5 && whole(h) && fair(h));
    let seen = |most: f64, pick: &dyn Fn(&thoughts::Said) -> bool| page.list.iter().find(|s| size(&s.text) <= most && fair(&s.text) && pick(s)).map(|s| s.text.clone());
    let both = |pick: &dyn Fn(f64) -> Option<String>| pick(thoughts::OPENING).or_else(|| pick(thoughts::SOLE));
    let hint = |most: f64, pick: &dyn Fn(&str) -> bool| hinted.clone().filter(|s| size(s) <= most && pick(s));
    let told_by = |s: Option<String>, from: &'static str| s.filter(|s| !unsure(s)).map(|s| (s, from));
    let own_name = |s: &str| !plain(&name).is_empty() && plain(s).contains(&plain(&name)) && size(s) >= 2.2;
    let many = page.heads.iter().filter(|h| h.1 == 1).count() > 2;
    let named_event = about.as_ref().and_then(|a| sentences(a).into_iter().next()).and_then(|s| thoughts::event(&s, &name));
    let inside = about.as_ref().and_then(|a| sentences(a).into_iter().next()).and_then(|s| thoughts::behind(&s));
    let picked = told_by(named_event, "the description, ended at a whole phrase").or_else(|| told_by(both(&|m| hint(m, &|s| defines(s, &name))), "the description"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| defines(&s.text, &name))), "the sentence that says what it is"))
        .or_else(|| told_by(about.as_ref().and_then(|a| sentences(a).into_iter().next()).and_then(|s| thoughts::shorter(&s, &name)), "the description, ended at a whole phrase"))
        .or_else(|| told_by(page.list.iter().filter(|s| s.level == 0).find_map(|s| thoughts::shorter(&s.text, &name)), "the sentence that says what it is, ended at a whole phrase"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level == 1 && !many && (size(&s.text) >= 3.5 || own_name(&s.text)))), "the main heading"))
        .or_else(|| told_by(silent.clone().filter(|s| size(s) <= thoughts::OPENING && own_name(s)), "a heading for screen readers"))
        .or_else(|| told_by(hint(thoughts::OPENING, &same_script), "the description"))
        .or_else(|| told_by(inside, "the description, without its first words"))
        .or_else(|| told_by(says.clone().filter(|s| size(s) <= thoughts::OPENING && same_script(s)), "the title"))
        .or_else(|| told_by(hint(thoughts::SOLE, &same_script), "the description"))
        .or_else(|| told_by(phrase.clone(), "the first line that says what it is"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level > 1 && alone(&s.text) && size(&s.text) >= 3.5)).filter(|_| about.as_deref().is_some_and(thoughts::official)), "the first heading"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level == 0 && !s.answers && names(&s.text, &name))), "the first sentence with the name"))
        .or_else(|| told_by(short.clone(), "the title"))
        .or_else(|| told_by(second.clone(), "the description"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level == 0 && !s.answers && s.date.is_empty() && s.at > main && !coded(&s.text) && s.text.ends_with(['.', '!', '。', '！', '۔', '।'])).or_else(|| seen(m, &|s| s.level == 0 && !s.answers && s.date.is_empty()))), "the first sentence"))
        .or_else(|| told_by(silent.clone().filter(|s| size(s) <= thoughts::SOLE), "a heading for screen readers"))
        .or_else(|| told_by(both(&|m| hint(m, &|_| true)), "the description"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level == 1)), "the main heading"))
        .or_else(|| told_by(both(&|m| seen(m, &|s| s.level > 1 && alone(&s.text))), "the first heading"))
        .or_else(|| told_by(about.as_ref().and_then(|a| sentences(a).into_iter().next()).filter(|s| whole(s) && thoughts::official(s) && size(s) <= thoughts::OPENING), "the description"));
    let scripts = !every(&all, "script").is_empty();
    let Some((promise, promise_from)) = picked else {
        let own = "write in a brief.md what it is in one sentence of up to 14 words, and start that file";
        let (why, next) = if page.words < 25 && scripts {
            ("its scripts would write the words in a browser, and start runs no scripts", format!("{instead}"))
        } else if page.blocks == 0 {
            ("it is empty", format!("Is it the right page? If yes: {own}"))
        } else if page.links * 2 >= page.blocks {
            ("most of it is links, and a list of links does not say what the page is about", format!("Start one of the pages it leads to, or {own}"))
        } else if page.list.is_empty() {
            ("it has only names, labels and pieces of sentences", format!("Start the page that says what it is about, often called About, or {own}"))
        } else {
            ("its sentences are too long for one picture, and start never cuts a sentence", format!("Say it shorter: {own}"))
        };
        return Err(format!("No film from {file}: it shows no whole sentence or heading a film can open with, because {why}. Found: title \"{full_title}\", {} blocks of text ({} of them links), about {} words, {} bytes. {next}", page.blocks, page.links, page.words, text.len()));
    };
    let hollow = page.words < 25 && scripts;
    let first_word = |s: &str| s.split(' ').next().unwrap_or("").to_string();
    let promise = match (first_word(&promise), first_word(&name)) {
        (a, b) if a != b && a.to_lowercase() == b.to_lowercase() && promise.starts_with(char::is_lowercase) => format!("{b}{}", &promise[a.len()..]),
        _ => promise,
    };
    let veiled = page.when.as_ref().is_some_and(|w| !plain(&page.text).contains(&plain(w)));
    if let Some(w) = page.when.take().filter(|w| !plain(&promise).contains(&plain(w))) {
        let known = |s: &str| plain(s).contains(&plain(&name)) || name.split(' ').filter(|n| n.chars().count() > 3).any(|n| s.to_lowercase().contains(&n.to_lowercase()));
        page.when = Some(if known(&promise) || known(&w) { w } else { format!("{name}, {w}") });
    }

    let mut sheet: String = every(&all, "style").iter().map(|s| s.text().collect::<String>() + "\n").collect();
    let mut far = 0;
    let find_file = |link: &str| links.get(link).cloned().or_else(|| beside(&dir, link));
    for l in every(&all, "link[href]").iter().filter(|l| l.value().attr("rel").is_some_and(|r| r.to_lowercase().contains("stylesheet"))) {
        match find_file(l.value().attr("href").unwrap_or("")).and_then(|f| std::fs::read_to_string(dir.join(f)).ok()) {
            Some(t) => sheet += &(t + "\n"),
            None => far += 1,
        }
    }
    let rules = css(&sheet);
    let mut vars: HashMap<String, String> = HashMap::new();
    for (s, held) in rules.iter().filter(|r| !r.0.contains("dark")) {
        for (k, v) in held.iter().filter(|h| h.0.starts_with("--")) {
            if s.contains(":root") || s.contains("html") || s.contains("body") || !vars.contains_key(k) {
                vars.insert(k.clone(), v.clone());
            }
        }
    }
    let find = |link: &str| -> Option<(String, PathBuf)> {
        if let Some(d) = link.strip_prefix("data:image/") {
            let (what, code) = d.split_once(";base64,")?;
            let kind = match what { "png" => "png", "jpeg" | "jpg" => "jpg", "webp" => "webp", _ => return None };
            let bytes = crate::lottie::base64(code).filter(|b| b.len() > 6000)?;
            let to = shelf.join(format!("picture-{:x}.{kind}", crate::film::hash(&bytes)));
            std::fs::create_dir_all(&shelf).ok()?;
            std::fs::write(&to, bytes).ok()?;
            return Some((relative(&home, &to), to));
        }
        let path = dir.join(find_file(link)?);
        Some((relative(&home, &path), path))
    };
    let mut away = 0;
    let mut unfit = vec![];
    let mut shots = pictures(&all, &find, &mut away, &mut unfit);
    same_photos(&mut shots);
    let mut carded = false;
    if shots.is_empty() && let Some((link, path)) = meta("og:image").or(meta("twitter:image")).and_then(|l| find(&l)) && let Ok(size) = image::image_dimensions(&path) && size.0 >= 480 {
        carded = true;
        shots.push(Picture { link, path, size, near: None });
    }

    let own = drawn_logo(&all, &vars, host.as_deref().unwrap_or("")).filter(|l| crate::artwork::plain(l.0.as_bytes()));
    let square = |l: String| find(&l).and_then(|(link, path)| {
        let size = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
            let t = std::fs::read_to_string(&path).ok().filter(|t| crate::artwork::plain(t.as_bytes()) && ["<path", "<circle", "<rect", "<polygon", "<ellipse", "<line", "<polyline", "<image", "<text"].iter().any(|k| t.contains(k)))?;
            let v: Vec<f64> = t.split("viewBox=\"").nth(1)?.split('"').next()?.split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
            (*v.get(2)?, *v.get(3)?)
        } else {
            image::image_dimensions(&path).ok().map(|s| (s.0 as f64, s.1 as f64)).filter(|s| s.0.min(s.1) >= 90.0 && !empty(&path))?
        };
        (0.4..=2.4).contains(&(size.0 / size.1.max(0.01))).then_some((link, path, size))
    });
    let logo = if let Some((svg, size)) = own.clone() {
        let to = shelf.join("logo.svg");
        std::fs::create_dir_all(&shelf).and_then(|_| std::fs::write(&to, svg)).ok().map(|_| (relative(&home, &to), to, size))
    } else {
        marks(&all, &ld, host.as_deref().unwrap_or("")).into_iter().find_map(square)
    };

    let mut hues = Hues { list: vec![] };
    let calls = every(&all, "button, a[class*=btn], a[class*=button], a[class*=cta], a[role=button], input[type=submit]");
    let classes: Vec<String> = calls.iter().filter(|e| shown(e)).flat_map(|e| e.value().classes().map(|c| format!(".{}", c.to_lowercase())).collect::<Vec<_>>()).collect();
    for (s, held) in &rules {
        let low = s.to_lowercase();
        let main = !low.contains(":disabled") && low.split(',').any(|x| { let x = x.trim(); let end = x.rsplit([' ', '>']).next().unwrap_or(x); (end.starts_with("button") || classes.iter().any(|c| end == c || end.starts_with(&format!("{c}:")) || end.ends_with(c.as_str()))) || (end.contains("btn") || end.contains("button")) && end.contains("primary") });
        for (k, v) in held {
            let c = colour(v, &vars);
            match k.as_str() {
                "background" | "background-color" if main => hues.add(c, 5.0, "the button"),
                "background" | "background-color" => hues.add(c, 1.2, "its grounds"),
                "color" if low == "a" || low.ends_with(" a") => hues.add(c, 1.5, "its links"),
                "color" => hues.add(c, 0.8, "its words"),
                _ if k.starts_with("--") && !k.starts_with("--wp--preset") && ["brand", "primary", "accent", "main", "theme", "mark"].iter().any(|w| k.contains(w)) && !["soft", "light", "dark", "hover", "foreground", "contrast", "text", "-on", "warn", "error", "success"].iter().any(|w| k.contains(w)) => hues.add(c, 4.0, "a colour the page calls its own"),
                _ => {}
            }
        }
    }
    for e in calls.iter().filter(|e| shown(e)) {
        for (k, v) in e.value().attr("style").unwrap_or("").split(';').filter_map(|d| d.split_once(':')) {
            if k.trim().starts_with("background") {
                hues.add(colour(v, &vars), 5.0, "the button");
            }
        }
    }
    hues.add(meta("theme-color").and_then(|t| colour(&t, &vars)), 3.0, "theme-color");
    if hues.list.iter().all(|h| h.1 < 1.2) {
        hues.add(meta("msapplication-TileColor").and_then(|t| colour(&t, &vars)), 2.0, "the colour of its tile");
        hues.add(every(&all, "link[rel=mask-icon]").first().and_then(|l| l.value().attr("color")).and_then(|c| colour(c, &vars)), 2.0, "the colour of its icon");
    }
    let mut logo_pale = false;
    let inks = |t: &str| t.split(['"', ';', ':', '}']).map(str::trim).filter(|v| v.starts_with('#') || v.starts_with("rgb") || *v == "white").filter_map(|c| colour(c, &vars)).collect::<Vec<_>>();
    let white = |t: &str, inks: &[_]| !inks.is_empty() && inks.iter().all(|c| light(*c) > 0.6) && (t.split("<svg").nth(1).and_then(|h| h.split('>').next()).is_some_and(|h| h.contains("fill=") && !h.contains("\"none\"")) || t.contains("<style") || t.contains("<g fill") || t.matches("fill").count() + t.matches("stroke=").count() >= ["<path", "<circle", "<rect", "<polygon", "<ellipse"].iter().map(|k| t.matches(k).count()).sum());
    match (&own, &logo) {
        (Some((svg, _)), _) => {
            let inks = inks(svg);
            logo_pale = white(svg, &inks);
            inks.into_iter().for_each(|c| hues.add(Some(c), 4.0, "the logo"));
        }
        (_, Some((_, path, _))) => {
            if let Some((c, pale)) = main_colour(path) {
                hues.add(c, 4.0, "the logo");
                logo_pale = pale;
            } else if let Ok(t) = std::fs::read_to_string(path) {
                let inks = inks(&t);
                logo_pale = white(&t, &inks);
                inks.into_iter().for_each(|c| hues.add(Some(c), 4.0, "the logo"));
            }
        }
        _ => {}
    }
    hues.list.sort_by(|a, b| b.1.total_cmp(&a.1));
    let own_colour = hues.list.first().filter(|h| h.1 >= 1.2).cloned();
    let (brand, colour_from) = match &own_colour {
        Some(h) => (h.0, h.2.join(" and ")),
        None => match shots.first().and_then(|p| main_colour(&p.path)) {
            Some((Some(c), _)) => (c, "its first picture".to_string()),
            _ => (colour(CALM[0].1[0].0, &vars).unwrap_or([0.2, 0.4, 0.4]), String::new()),
        },
    };
    let second = hues.list.iter().skip(1).find(|h| h.1 >= 3.0 && turned(h.0, brand) > 35.0).map(|h| hex(h.0));
    let ground = rules.iter().filter(|r| r.0.split(',').any(|s| matches!(s.trim(), "body" | "html" | ":root"))).flat_map(|r| &r.1).filter(|d| d.0.starts_with("background")).filter_map(|d| colour(&d.1, &vars)).next_back();
    let pale = ground.filter(|c| light(*c) > 0.72 && light(*c) < 0.985).map(hex);
    let dark = ground.filter(|c| light(*c) < 0.03).map(hex);
    let face = |pick: &dyn Fn(&str) -> bool| rules.iter().filter(|r| r.0.split(',').any(|s| pick(s.trim()))).flat_map(|r| &r.1).filter(|d| d.0 == "font-family" || d.0 == "font").filter_map(|d| solved(&d.1, &vars, 0)).next_back();
    let family = face(&|s| s == "h1" || s.ends_with(" h1")).or_else(|| face(&|s| matches!(s, "body" | "html" | ":root"))).unwrap_or_default().to_lowercase();
    let serif = ["georgia", "times", "playfair", "garamond", "lora", "merriweather", "serif", "didot", "bodoni", "fraunces", "cormorant", "baskerville"].iter().any(|f| family.replace("sans-serif", "").contains(f));
    let (font, weight) = if serif { ("Instrument Serif", 400) } else if ["inter", "helvetica", "arial", "roboto", "system-ui", "-apple-system", "segoe", "geist"].iter().any(|f| family.contains(f)) { ("Inter", 800) } else { ("Bricolage Grotesque", 800) };

    let struck = |e: &ElementRef| e.ancestors().chain([**e]).filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "figure" | "del" | "s" | "strike"));
    let mut costs: Vec<(String, ElementRef)> = vec![];
    for e in every(&all, "body *").into_iter().filter(|e| shown(e) && !struck(e)) {
        let w = words(&e);
        if price(&w) && !costs.iter().any(|c| w.contains(&c.0) || c.0.contains(&w)) {
            costs.push((w, e));
        }
    }
    let token = |s: &str| {
        let bits: Vec<&str> = s.split_whitespace().collect();
        let i = bits.iter().position(|b| b.chars().any(|c| c.is_ascii_digit()))?;
        let (from, to) = if bits[i].chars().all(|c| c.is_ascii_digit() || ",.".contains(c)) { if i > 0 && price(&format!("{} {}", bits[i - 1], bits[i])) { (i - 1, i) } else { (i, (i + 1).min(bits.len() - 1)) } } else { (i, i) };
        Some((bits[from..=to].join(" "), [&bits[..from], &bits[to + 1..]].concat().join(" ")))
    };
    let span = |s: &str| long(s) < 4 && ["a ", "per ", "/", "each ", "every "].iter().any(|k| s.to_lowercase().starts_with(k));
    let pressed = |e: &ElementRef| {
        let button = |x: &ElementRef| x.value().name() == "button" || x.value().attr("role") == Some("button");
        e.ancestors().chain([**e]).filter_map(ElementRef::wrap).any(|x| button(&x)) || e.descendants().filter_map(ElementRef::wrap).any(|x| button(&x) && price(&words(&x)))
    };
    let single = if costs.len() == 1 { costs.first().filter(|c| !pressed(&c.1)).and_then(|(w, e)| {
        let (n, mut about) = token(w)?;
        let sum = n.to_lowercase();
        if ["bn", "m", "mn", "k", "million", "billion", "mio", "mrd"].iter().any(|k| sum.trim_end_matches('.').strip_suffix(k).is_some_and(|b| b.trim_end().ends_with(|c: char| c.is_ascii_digit()))) || ["of ", "million", "billion", "bn "].iter().any(|k| about.to_lowercase().starts_with(k)) { return None }
        let mut held = e.parent().and_then(ElementRef::wrap);
        for _ in 0..3 {
            if long(&about) >= 2 && !span(&about) { break }
            let Some(x) = held.filter(|x| !matches!(x.value().name(), "body" | "main" | "html" | "article")) else { break };
            if every_in(&x, "h2, h3, h4") > 1 { break }
            let near = words(&x).replace(&n, " ");
            let near = near.split_whitespace().collect::<Vec<_>>().join(" ");
            if (2..=9).contains(&long(&near)) && !span(&near) && !span(&about) { about = near; break }
            if let Some(h) = x.descendants().filter_map(ElementRef::wrap).find(|h| matches!(h.value().name(), "h2" | "h3" | "h4") && (2..=8).contains(&long(&words(h)))) { about = if span(&about) { format!("{about}. {}", words(&h)) } else { words(&h) }; break }
            held = x.parent().and_then(ElementRef::wrap);
        }
        (!about.is_empty()).then_some((n, about.trim_matches(['.', ',', ':', ' ', '–', '-', '/']).to_string()))
    }) } else { None };

    let most = std::cell::Cell::new(thoughts::SCENE);
    let fits = |says: &str, news: bool, found: &[(f64, usize, String, Option<Picture>)]| {
        let ended = says.ends_with(['.', '!', '。', '！', '۔', '।']);
        let close = says.chars().filter(|c| crate::lang::close_script(*c)).count() * 2 > says.chars().count();
        let points = says.split(' ').map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).any(|w| w.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && matches!(b, "com" | "org" | "net" | "io" | "de" | "fr" | "eu")) && !name.to_lowercase().contains(&w));
        let article = says.split_once([' ', '\'', '’']).filter(|(a, _)| ["the", "der", "die", "das", "la", "le", "les", "l", "el", "il", "o", "de", "het"].contains(&a.to_lowercase().as_str())).map(|x| x.1);
        !(low(says) || unsure(says) || thoughts::leftover(says, &name, &known, now).is_some() || thoughts::stance(says) || thoughts::contact(says) || thoughts::grave(says, &name) || thoughts::calls(says) || thoughts::greets(says, &name) || thoughts::official(says) || thoughts::outrun(says, &page.text, page.newest.as_ref().map(|n| n.2.as_str()), &name) || article.is_some_and(|t| plain(t) == plain(&name)) || points || thoughts::invites(says) || close && !ended && size(says) < 7.0 || !news && !alone(says) || size(says) > most.get() || filed(says) || hangs(says) || restates(says, &promise, &name) || coded(says) && size(says) < 5.0 || price(says) || same(says, &promise) || says == promise || single.as_ref().is_some_and(|p| says.contains(&p.0) || p.1.contains(says)) || plain(says) == plain(&name) || size(says) < 3.5 && !ended || found.iter().any(|f| same(&f.2, says) || akin(&f.2, says)))
    };
    let mut found: Vec<(f64, usize, String, Option<Picture>)> = vec![];
    let (mut later, mut large) = (vec![], vec![]);
    let mut under = 0;
    let mut quiet: u8 = 0;
    let mut left: Vec<(String, &str)> = page.list.iter().filter_map(|s| thoughts::leftover(&s.text, &name, &known, now).map(|w| (s.text.clone(), w))).collect();
    left.extend(page.list.iter().filter(|s| unsure(&s.text)).map(|s| (s.text.clone(), "the page gives another number for the same thing")));
    left.extend(page.loose.iter().map(|d| (d.clone(), "a date that belongs to nothing on the page")));
    let mut heads = page.heads.iter().peekable();
    let (mut before, mut taken) = (usize::MAX, usize::MAX);
    for (i, s) in page.list.iter().enumerate() {
        while let Some((_, level, head)) = heads.next_if(|h| h.0 <= s.at) {
            if *level <= 2 || quiet != 2 { quiet = if small_print(head) || thoughts::invites(head) { (*level).max(2) } else { 0 } }
            under = 0;
        }
        let Some(e) = all.tree.get(s.node).and_then(ElementRef::wrap) else { continue };
        let item = matches!(e.value().name(), "li" | "dd" | "td");
        if s.level == 0 && s.at != before { under += 1 }
        before = s.at;
        if quiet > 0 || taken == s.at { continue }
        if s.level == 0 && size(&s.text) > thoughts::SCENE { large.push(i) }
        if s.level == 0 && !item && s.date.is_empty() && under > 1 && i > 3 {
            later.push(i);
            continue;
        }
        let says = s.text.clone();
        let ended = says.ends_with(['.', '!', '。', '！', '۔', '।']);
        let old = s.date.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4).filter_map(|w| w.parse::<i64>().ok()).max().is_some_and(|y| y < now) && thoughts::versions(&says).is_empty();
        if old {
            left.push((says.clone(), "an item of an earlier year"));
            continue;
        }
        if !fits(&says, !s.date.is_empty(), &found) {
            continue;
        }
        let worth = match s.level { 1 | 2 => 3.0, 3 => 2.4, 4..=6 => 1.8, _ if item => 0.9, _ => 1.4 };
        let near = beside_it(&e, &shots).cloned();
        let bonus = if near.is_some() && !item { 2.0 } else if near.is_some() { 0.4 } else { 0.0 } + if says.chars().any(|c| c.is_ascii_digit()) { 0.6 } else { 0.0 } + if (4.0..=8.0).contains(&size(&says)) { 0.8 } else { 0.0 };
        let label = if size(&says) < 5.0 && !ended || says.contains(": ") { 1.8 } else { 0.0 };
        taken = s.at;
        found.push((worth + bonus + if s.date.is_empty() { 0.0 } else { 1.0 } + if gives(&says) { 1.2 } else { 0.0 } - if coded(&says) { 2.5 } else { 0.0 } - label - i as f64 * 0.03, i, says, near));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(if single.is_some() { 2 } else { 3 });
    while found.len() > 2 && found.last().is_some_and(|f| f.0 + f.1 as f64 * 0.03 < 1.2) { found.pop(); }
    found.sort_by_key(|f| f.1);
    let code = command(&all);
    let free = found.len() + usize::from(code.is_some()) + usize::from(single.is_some()) < 3;
    let bare = found.iter().rposition(|f| f.3.is_none() && page.list[f.1].date.is_empty());
    let known_list = found.iter().any(|f| thoughts::kind(&f.2, "", false)["kind"] == "list");
    let sound = |s: &str| !unsure(s) && thoughts::leftover(s, &name, &known, now).is_none() && !thoughts::grave(s, &name) && !thoughts::official(s) && !small_print(s) && !price(s) && !filed(s);
    let row = page.rows.iter().find(|r| !known_list && (free || bare.is_some()) && plain(&r.lead) != plain(&name) && !same(&r.lead, &promise) && sound(&r.lead) && r.items.iter().all(|i| sound(i)));
    if row.is_some() && !free && let Some(i) = bare { found.remove(i); }
    let mut lines: Vec<(usize, String, Option<Picture>, String)> = found.iter().map(|f| (page.list[f.1].at, f.2.clone(), f.3.clone(), page.list[f.1].date.clone())).collect();
    lines.extend(row.map(|r| (r.at, r.says(), None, String::new())));
    let room = 3usize.saturating_sub(found.len() + usize::from(row.is_some()) + usize::from(code.is_some()) + usize::from(single.is_some()));
    let whole = later.iter().map(|i| (&page.list[*i], Some(page.list[*i].text.clone())));
    let open = |s: &&thoughts::Said| page.heads.iter().rfind(|h| h.0 <= s.at).is_none_or(|h| !small_print(&h.2));
    let halves = large.iter().map(|i| &page.list[*i]).chain(page.tied.iter().filter(open)).map(|s| (s, thoughts::half(&s.text)));
    let mut more: Vec<(usize, String, Option<Picture>, String)> = vec![];
    for s in &page.facts {
        if more.len() < room && fits(&s.text, false, &found) {
            found.push((0.0, 0, s.text.clone(), None));
            more.push((s.at, s.text.clone(), None, String::new()));
        }
    }
    for (s, says) in whole.chain(halves) {
        let Some(says) = says.filter(|t| more.len() < room && !s.answers && thoughts::told_by(t, &name) && fits(t, false, &found)) else { continue };
        if lines.iter().chain(&more).any(|l| l.0 == s.at) { continue }
        let near = all.tree.get(s.node).and_then(ElementRef::wrap).and_then(|e| beside_it(&e, &shots).cloned());
        found.push((0.0, 0, says.clone(), None));
        more.push((s.at, says, near, String::new()));
    }
    if found.is_empty() && row.is_none() && more.is_empty() && code.is_none() && single.is_none() {
        most.set(thoughts::OPENING);
        for i in later.iter().chain(&large) {
            let s = &page.list[*i];
            if !s.answers && s.text.ends_with(['.', '!']) && size(&s.text) >= 5.0 && fits(&s.text, false, &found) {
                found.push((0.0, 0, s.text.clone(), None));
                more.push((s.at, s.text.clone(), None, String::new()));
                break;
            }
        }
    }
    let mut fresh = None;
    if let Some((at, node, says, day)) = page.newest.clone().filter(|n| more.len() < room && !found.iter().any(|f| same(&f.2, &n.2))) {
        let near = all.tree.get(node).and_then(ElementRef::wrap).and_then(|e| beside_it(&e, &shots).cloned());
        fresh = Some(says.clone());
        more.push((at, says, near, day));
    }
    lines.extend(more);
    lines.retain(|l| !unsure(&l.1));
    lines.sort_by_key(|l| l.0);
    let first = shots.first().cloned();
    let owned: Vec<PathBuf> = parts.iter().filter(|e| is(e, &["h2", "h3", "li"])).filter_map(|e| beside_it(e, &shots).map(|p| p.path.clone())).collect();
    let mut used: Vec<PathBuf> = first.iter().map(|p| p.path.clone()).collect();
    let mut reasons = vec![];
    let mut days = vec![];
    let foreign: Vec<usize> = page.list.iter().filter(|s| all.tree.get(s.node).and_then(ElementRef::wrap).is_some_and(|e| shows_another(&e, &shots))).map(|s| s.at).collect();
    for (at, says, near, day) in &lines {
        days.push(day.clone());
        let pick = near.clone().filter(|p| !used.contains(&p.path)).or_else(|| if near.is_some() || foreign.contains(at) || fresh.as_ref() == Some(says) || thoughts::model(says) { None } else { shots.iter().find(|p| !used.contains(&p.path) && !owned.contains(&p.path)).cloned() });
        pick.iter().for_each(|p| used.push(p.path.clone()));
        reasons.push((says.clone(), pick));
    }
    let earlier = used.get(1).filter(|_| used.len() > 2).and_then(|u| shots.iter().find(|p| p.path == *u));
    let last = shots.iter().find(|p| !used.contains(&p.path)).or(earlier).or(shots.iter().rev().find(|p| used.contains(&p.path) && first.as_ref().is_none_or(|f| f.path != p.path))).or(first.as_ref()).cloned();
    let last = if shots.len() == 1 { meta("og:image").or(meta("twitter:image")).and_then(|l| find(&l)).filter(|c| shots[0].path != c.1 && !crate::shown::sign(&c.1)).and_then(|(link, path)| image::image_dimensions(&path).ok().filter(|s| s.0 >= 480 && tones(&path).0 < 0.88).map(|size| Picture { link, path, size, near: None })).or(last) } else { last };
    let links_too = every(&all, "main a, article a, body a");
    let bar = |e: &ElementRef| { let up: Vec<_> = e.ancestors().filter_map(ElementRef::wrap).map(|x| x.value().name().to_string()).collect(); up.iter().any(|n| matches!(n.as_str(), "header" | "aside")) && !up.iter().any(|n| matches!(n.as_str(), "main" | "article")) };
    let call = calls.iter().map(|e| (e, true)).chain(links_too.iter().map(|e| (e, false))).filter(|(e, _)| shown(e)).map(|(e, own)| (e.value().attr("value").map_or_else(|| words(e), str::to_string), own, bar(e)))
        .filter(|(w, own, _)| (1..=4).contains(&long(w)) && w.chars().count() <= 24 && !filed(w) && w.chars().any(char::is_alphabetic) && crate::page::calls(w) && act(w) && !thoughts::bare(w) && !thoughts::desk(w) && (*own || size(w) >= 1.5 && !w.starts_with(char::is_lowercase) || w.to_lowercase() == "download"))
        .min_by_key(|(w, own, bar)| (*bar, !own, size(w) < 1.5)).map(|(w, _, _)| w.trim_end_matches(['→', '›', '»', '>', ' ', '.']).to_string());
    let shot = |p: &Option<Picture>| p.as_ref().map_or(Value::Null, |p| { let mut v = json!({"src": p.link, "w": p.size.0, "h": p.size.1, "flat": tones(&p.path).1 > 0.5}); if let (Some(v), Value::Object(more)) = (v.as_object_mut(), crate::shown::of(&p.path)) { v.extend(more); } v });
    let subject = crate::music::subject(&crate::music::Told { lines: format!("{name} {promise} {}", reasons.iter().map(|r| r.0.as_str()).collect::<Vec<_>>().join(" ")), about: about.clone().unwrap_or_default(), rest: String::new() });
    let quiet = colour_from.is_empty().then(|| calm(subject, host.as_deref().unwrap_or(&name)));
    let colours: Vec<String> = quiet.map_or_else(|| [Some(hex(brand)), second.clone()].into_iter().flatten().collect(), |c| vec![c.0.to_string(), c.1.to_string()]);
    let (address_of, address_from) = match address_of {
        Some(a) => (Some(a), ""),
        None => own_host(&all).map_or((None, ""), |(h, from)| (Some(h), from)),
    };
    let thing = reasons.iter().filter(|_| shots.is_empty()).find_map(|(s, _)| drawn(s).map(|t| (s.clone(), t)));
    let set = |s: &str| cut(&tight(s));
    let broken = |s: &str| if s.chars().any(crate::lang::close_script) { cut(s) } else { s.to_string() };
    let stated = every(&all, "html[lang]").first().and_then(|h| h.value().attr("lang")).map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
    let spoken_in = stated.or_else(|| crate::lang::of_letters(&format!("{full_title} {}", page.text)).map(str::to_string)).unwrap_or_default();
    let part = |shown: usize, of: usize| (of > shown).then(|| crate::lang::part(&spoken_in, shown, of));
    let kinds: Vec<Value> = reasons.iter().zip(&days).map(|((s, p), day)| row.filter(|r| r.says() == *s).map_or_else(|| thoughts::kind(s, day, p.is_some()), |r| json!({"kind": "list", "items": r.items, "lead": format!("{}:", r.lead), "part": part(r.items.len(), r.of)}))).collect();
    let told_again = |s: &str| {
        let close = s.chars().filter(|c| crate::lang::close_script(*c)).count() * 2 > s.chars().count();
        let short = if close { (6..=20).contains(&s.chars().count()) } else { (2..=8).contains(&s.split(' ').count()) && s.chars().count() <= 64 };
        short && sound(s) && !page.rows.iter().any(|r| plain(&r.lead) == plain(s)) && !thoughts::heads_a_list(s) && !thoughts::passing(s) && !thoughts::calls(s) && !thoughts::invites(s) && !thoughts::contact(s) && !act(s) && !s.ends_with('?') && plain(s) != plain(&name)
    };
    let own_line = || {
        let bare = |s: &str| thoughts::nameless(s, &name).filter(|t| told_again(t) && same_script(t));
        let spoken_of = |s: &str| bare(s).filter(|t| *t != s);
        bare(&promise).map(|t| (t, "the line it opens with"))
            .or_else(|| bits.iter().filter(|b| b.split(' ').count() > 1 && b.ends_with(['.', '!', '。', '！'])).find_map(|b| bare(b)).map(|t| (t, "the title")))
            .or_else(|| spoken_of(&full_title).map(|t| (t, "the title")))
            .or_else(|| about.as_deref().map(sentences).unwrap_or_default().iter().filter(|s| plain(&page.text).contains(&plain(s))).find_map(|s| bare(s)).map(|t| (t, "the description")))
    };
    let of = |k: &str| kinds.iter().find(|v| v["kind"] == k);
    let again: Option<(Value, &str)> = if !shots.is_empty() || logo.is_some() {
        None
    } else if let Some(t) = &thing {
        Some((json!({"thing": t.1}), "its drawing"))
    } else if let Some(f) = of("figure").filter(|f| f["before"].is_null()) {
        Some((json!({"figure": f["figure"], "label": set(&[f["unit"].as_str().unwrap_or(""), f["label"].as_str().unwrap_or("")].join(" ").trim().to_string())}), "its number"))
    } else if let Some(r) = page.rows.iter().find(|r| same(&r.lead, &promise) && r.items.iter().all(|i| sound(i))) {
        let some: Vec<String> = r.items.iter().take(4).map(|i| set(i)).collect();
        Some((json!({"items": some, "part": part(r.items.len().min(4), r.of)}), "the list its first line speaks of"))
    } else if let Some((line, from)) = own_line() {
        Some((json!({"line": set(&line)}), from))
    } else if let Some(l) = of("list").filter(|l| l["items"].as_array().is_some_and(|a| a.len() > 2)) {
        let items: Vec<String> = l["items"].as_array().into_iter().flatten().filter_map(Value::as_str).map(set).collect();
        let whole = row.filter(|_| l["part"].is_string()).map_or(items.len(), |r| r.of);
        Some((json!({"items": items.iter().take(4).collect::<Vec<_>>(), "part": part(items.len().min(4), whole)}), "its list"))
    } else {
        reasons.iter().zip(&kinds).filter(|(_, k)| k["kind"] == "claim").map(|(r, _)| r.0.as_str()).find(|s| plain(s) != plain(&promise) && told_again(s) && !plain(s).contains(&plain(&name))).map(|s| (json!({"line": set(s)}), "one of its lines"))
    };
    let brief = json!({
        "name": broken(&name), "address_only": name_from == "the address" && host.is_some(), "promise": set(&promise), "when": page.when.as_deref().map(set), "picture": shot(&first),
        "reasons": reasons.iter().zip(&days).zip(&kinds).map(|(((s, p), day), kind)| {
            let mut r = kind.clone();
            for k in ["label", "before", "lead"] {
                if let Some(t) = r[k].as_str().map(set) { r[k] = json!(t) }
            }
            if let Some(a) = r["items"].as_array().cloned() { r["items"] = a.iter().filter_map(Value::as_str).map(|i| json!(set(i))).collect() }
            r["words"] = json!(set(s));
            if p.is_some() { r["picture"] = shot(p) }
            if let Some(t) = thing.as_ref().filter(|t| t.0 == *s) { r["thing"] = json!(t.1) }
            if !day.is_empty() { r["date"] = json!(tight(day)) }
            r
        }).collect::<Vec<_>>(),
        "command": code.as_ref().map(|c| &c.0), "answer": code.as_ref().map(|c| c.1.clone()).unwrap_or_default(),
        "price": single.as_ref().map(|p| &p.0), "price_words": single.as_ref().map(|p| &p.1),
        "button": call, "host": address_of, "close_picture": shot(&last), "again": again.as_ref().map(|a| &a.0),
        "logo": logo.as_ref().map(|(l, _, s)| json!({"src": l, "w": s.0, "h": s.1, "pale": logo_pale})),
        "music": null, "colours": colours, "dark": dark, "pale": pale, "font": font, "weight": weight,
    });
    let order = ["name", "address_only", "promise", "when", "picture", "reasons", "command", "answer", "price", "price_words", "button", "host", "close_picture", "again", "logo", "music", "colours", "dark", "pale", "font", "weight"];
    let mut rows: Vec<String> = vec![];
    for k in order {
        if k == "reasons" {
            rows.push(format!("    reasons: [\n{}\n    ]", brief[k].as_array().map_or(vec![], |a| a.iter().map(|r| format!("      {r}")).collect::<Vec<_>>()).join(",\n")));
        } else {
            rows.push(format!("    {k}: {}", brief[k]));
        }
    }
    let tongue = Some(spoken_in.as_str()).filter(|l| !l.to_lowercase().starts_with("en") && l.starts_with(|c: char| c.is_ascii_alphabetic()) && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).map_or(String::new(), |l| format!("<film lang=\"{l}\""));
    let film = if tongue.is_empty() { FILM.to_string() } else { FILM.replacen("<film", &tongue, 1) }.replace("__PAGE__", &format!("{{\n{}\n  }}", rows.join(",\n").replace("</", "<\\/")));
    let list = |v: &[String]| v.join(", ");
    let unseen = !plain(&page.text).contains(&plain(promise.strip_prefix(&format!("{name}: ")).unwrap_or(&promise)));
    let mut said = format!("{file} is a web page. No script of it was run. Every word of the film stands {}:\n  name \"{name}\" ({name_from}); promise \"{promise}\" ({promise_from})\n", if unseen || veiled && page.when.is_some() { "in its file" } else { "on the page" });
    if unseen {
        said += &format!("  Check the promise: it comes from {promise_from} and is not visible on the page\n");
    }
    if !reasons.is_empty() {
        said += &format!("  reasons: {}\n", list(&reasons.iter().map(|r| format!("\"{}\"{}", r.0, r.1.as_ref().map_or(String::new(), |p| format!(" with {}", p.link)))).collect::<Vec<_>>()));
    }
    let mut missing: Vec<String> = vec![];
    for (what, why) in left.iter().chain(&unfit) {
        let short = if what.chars().count() > 60 { what.chars().take(57).collect::<String>() + "..." } else { what.clone() };
        let line = format!("\"{short}\" ({why})");
        if !missing.contains(&line) {
            missing.push(line);
        }
    }
    if !missing.is_empty() {
        let more = missing.len().saturating_sub(6);
        missing.truncate(6);
        said += &format!("  left out: {}{}. Write one into the film if it belongs there\n", list(&missing), if more > 0 { format!(", and {more} more") } else { String::new() });
    }
    if let Some(w) = &page.when {
        said += &format!("  when: {w}\n");
        if veiled && page.when.is_some() {
            said += &format!("  Check the dates: they come from {} and are not visible on the page\n", if on_logo { "the title of the logo" } else { "the description" });
        }
    }
    if let Some((s, t)) = &thing {
        said += &format!("  a drawn {t} stands beside \"{s}\": it is from the library, not from the page. Take thing out if it does not fit\n");
    }
    if let Some((c, _)) = &code {
        said += &format!("  command: {c}\n");
    }
    match (&single, costs.len()) {
        (Some((p, w)), _) => said += &format!("  price: \"{p}\", \"{w}\"\n"),
        (None, 0) => {}
        (None, 1) => said += &format!("  the price \"{}\" is left out: the page does not say beside it what it buys\n", costs[0].0),
        (None, n) => said += &format!("  no price in the film: the page has {n} ({}). Write the right one into price and price_words\n", list(&costs.iter().take(4).map(|c| format!("\"{}\"", c.0)).collect::<Vec<_>>())),
    }
    let mut shown: Vec<String> = vec![];
    for p in first.iter().chain(reasons.iter().filter_map(|r| r.1.as_ref())).chain(last.iter()) {
        if !shown.contains(&p.link) {
            shown.push(p.link.clone());
        }
    }
    said += &if colour_from.is_empty() { format!("  no colour of its own was found{}: {} is used, a calm one{}. Write yours into colours\n", if far > 0 { " (its style files are not here)" } else { "" }, colours[0], subject.map_or(String::new(), |s| format!(" for {s}"))) } else { format!("  colour {} from {colour_from}\n", hex(brand)) };
    if let Some(a) = address_of.as_ref().filter(|_| !address_from.is_empty()) {
        said += &format!("  address {a} from {address_from}\n");
    }
    if let Some((_, from)) = &again {
        said += &format!("  the close shows again: {from}. To leave it out write again: null\n");
    }
    if let Some((l, _, _)) = &logo {
        said += &format!("  logo {l}\n");
    }
    if shots.is_empty() {
        said += &format!("  No picture of the page is here{}, so the film shows only words. {} or: postyframes start https://...\n", if away > 0 { format!(" ({away} are named)") } else { String::new() }, "Save the page in your browser (Save as, web page complete)");
    } else {
        said += &format!("  {} picture{} used: {}{}. Use pictures only if the page is yours or you may use them.\n", shown.len(), if shown.len() == 1 { "" } else { "s" }, list(&shown), if carded { ", the page's card for social media: it may have words in it" } else { "" });
    }
    if hollow {
        said += "  The page is written by its scripts in a browser, and start runs none: only its title, description and card were read. For more give screenshots.\n";
    }
    let loud = !every(&all, "audio").is_empty();
    let secs = 3.4 + reasons.iter().map(|r| secs(&r.0)).sum::<f64>() + secs(&promise) + 0.4 + if code.is_some() { 3.5 } else { 0.0 } + if single.is_some() { 2.9 } else { 0.0 };
    let main = !every(&all, "main").is_empty();
    let body = parts.iter().filter(|e| {
        let up: Vec<_> = e.ancestors().filter_map(ElementRef::wrap).map(|x| x.value().name().to_string()).collect();
        !up.iter().any(|n| n == "header" || n == "select") && (!main || up.iter().any(|n| n == "main")) && (!is(e, &["li"]) || told(e).split_whitespace().count() > 4)
    });
    let mood = crate::music::Told {
        lines: [name.clone(), promise.clone()].into_iter().chain(reasons.iter().map(|r| r.0.clone())).collect::<Vec<_>>().join(" "),
        about: about.clone().unwrap_or_default(),
        rest: body.map(told).collect::<Vec<_>>().join(" "),
    };
    Ok(Site { film, said, mood, loud, secs })
}
