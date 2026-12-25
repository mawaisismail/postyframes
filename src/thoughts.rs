use crate::lang::close_script;
use crate::page::shown;
use scraper::{ElementRef, Html, Node};

pub const OPENING: f64 = 14.0;
pub const SCENE: f64 = 10.0;
pub const SOLE: f64 = 18.0;

const BLOCKS: [&str; 37] = [
    "address", "article", "aside", "blockquote", "body", "button", "center", "dd", "details", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "p",
    "pre", "section", "summary", "table", "td", "th", "ul",
];
const MONTHS: [&[&str]; 12] = [
    &["january", "jan", "januar", "jänner", "janvier", "janv", "enero", "ene", "gennaio", "gen", "janeiro", "januari"],
    &["february", "feb", "februar", "février", "févr", "febrero", "febbraio", "fevereiro", "fev", "februari"],
    &["march", "mar", "märz", "mars", "marzo", "março", "maart", "mrt"],
    &["april", "apr", "avril", "avr", "abril", "abr", "aprile"],
    &["may", "mai", "mayo", "maggio", "mag", "maio", "mei"],
    &["june", "jun", "juni", "juin", "junio", "giugno", "giu", "junho"],
    &["july", "jul", "juli", "juillet", "juil", "julio", "luglio", "lug", "julho"],
    &["august", "aug", "août", "agosto", "ago", "augustus"],
    &["september", "sept", "sep", "septembre", "septiembre", "settembre", "set", "setembro"],
    &["october", "oct", "oktober", "okt", "octobre", "octubre", "ottobre", "ott", "outubro", "out"],
    &["november", "nov", "novembre", "noviembre", "novembro"],
    &["december", "dec", "dezember", "dez", "décembre", "déc", "diciembre", "dic", "dicembre", "dezembro"],
];

#[derive(Clone, Debug)]
pub struct Said {
    pub text: String,
    pub level: u8,
    pub node: ego_tree::NodeId,
    pub date: String,
    pub at: usize,
    pub answers: bool,
}

pub struct Page {
    pub list: Vec<Said>,
    pub heads: Vec<(usize, u8, String)>,
    pub when: Option<String>,
    pub phrase: Option<String>,
    pub text: String,
    pub blocks: usize,
    pub words: usize,
    pub links: usize,
}

struct Block<'a> {
    on: ElementRef<'a>,
    text: String,
    level: u8,
    linked: bool,
}

pub fn size(text: &str) -> f64 {
    let close = text.chars().filter(|c| close_script(*c) && c.is_alphanumeric()).count() as f64;
    let open: String = text.chars().map(|c| if close_script(c) { ' ' } else { c }).collect();
    let words = open.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as f64;
    let letters = open.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    close * 0.6 + words.max(letters / 7.0)
}

fn ends(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '۔' | '؟' | '।')
}

pub fn sentences(text: &str) -> Vec<String> {
    let short = ["dr", "mr", "mrs", "ms", "st", "no", "nr", "vs", "inc", "ltd", "etc", "e.g", "i.e", "z.b", "d.h", "u.a", "bzw", "ca", "prof", "approx", "sr", "sra", "p.ej", "vol", "ed", "av", "ave", "str", "rd", "blvd", "tel", "bd", "jr"];
    let mut out: Vec<String> = vec![];
    let mut from = 0;
    for (i, c) in text.char_indices().filter(|x| ends(x.1)) {
        let end = i + c.len_utf8();
        let rest = &text[end..];
        if rest.starts_with(|c: char| ends(c) || matches!(c, '\'' | ')' | '’' | '」' | '』')) {
            continue;
        }
        if c.is_ascii() && !rest.is_empty() && !rest.starts_with(' ') {
            continue;
        }
        let before = text[from..i].rsplit([' ', '(']).next().unwrap_or("").to_lowercase();
        let next = rest.trim_start().chars().next();
        if c == '.' && !rest.is_empty() && (short.contains(&before.as_str()) || before.chars().count() == 1 && before.chars().all(char::is_alphabetic) || before.chars().all(|c| c.is_ascii_digit()) && !before.is_empty() && next.is_some_and(char::is_alphabetic) && size(&text[from..end]) < 2.0 || next.is_some_and(char::is_lowercase)) {
            continue;
        }
        if c == '!' && next.is_some_and(|n| n.is_lowercase() || n.is_ascii_digit()) {
            continue;
        }
        out.push(text[from..end].trim().to_string());
        from = end;
    }
    out.push(text[from..].trim().to_string());
    out.retain(|s| s.chars().any(char::is_alphanumeric));
    out
}

pub fn whole(s: &str) -> bool {
    let last = s.trim_end_matches(['.', '!', '。', '！', '۔', '।', '\'', '’', ')', ' ']);
    let word = last.rsplit(' ').next().unwrap_or("").to_lowercase();
    let first = s.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').find(|w| !w.is_empty()).unwrap_or("").to_lowercase().replace('’', "'");
    let joins = [
        "and", "or", "with", "for", "of", "to", "the", "a", "an", "in", "by", "from", "your", "our", "und", "oder", "mit", "für", "von", "der", "die", "das", "ein", "eine", "et", "ou", "avec", "pour", "de", "du", "des", "le", "la", "les", "y", "con", "para", "por", "el", "los", "las", "e", "per", "di", "il", "com", "en", "voor", "met", "van", "het", "اور", "کے", "کی", "کا",
    ];
    let hangs = [
        "so", "and", "but", "it", "it's", "its", "this", "that", "these", "those", "they", "then", "also", "or", "because", "he", "she", "there", "here", "which", "however", "dies", "diese", "dieser", "dieses", "es", "sie", "er", "aber", "und", "auch", "hier", "mehr", "ce", "cette", "ces", "elle", "mais", "ici", "este", "esta", "esto", "pero", "aquí", "questo", "questa", "deze", "dit", "یہ", "وہ", "اس",
    ];
    let open = |a: char, b: char| s.matches(a).count() != s.matches(b).count();
    !last.is_empty()
        && !s.ends_with([',', ':', ';', '-', '–', '—', '…', '、', '，', '：', '?', '？', '؟', '/', '&', '+', '|'])
        && !s.ends_with("...")
        && (s.trim_end_matches(['\'', '’', ')', ' ']).ends_with(ends) || !joins.contains(&word.as_str()))
        && !hangs.contains(&first.as_str())
        && !["il est ", "il a ", "il y ", "il faut ", "il s'", "il n'", "il peut "].iter().any(|k| s.to_lowercase().replace('’', "'").starts_with(k))
        && !["all this", "tout ça", "tout cela", "all das", "all dies", "todo esto", "tutto questo", "tudo isso"].iter().any(|k| s.to_lowercase().replace('’', "'").contains(k))
        && !open('(', ')')
        && !open('「', '」')
        && !s.contains(['{', '<', '=', '|', '©', '@', '\\'])
        && !s.contains("://")
        && s.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '\'' | '‘' | '「' | '『' | '【' | '¿' | '¡' | '#'))
}

fn hidden(e: &ElementRef) -> bool {
    let v = e.value();
    let style = v.attr("style").unwrap_or("").replace(' ', "").to_lowercase();
    matches!(v.name(), "script" | "style" | "noscript" | "template" | "svg" | "button" | "select" | "option" | "iframe" | "object" | "video" | "audio" | "canvas" | "math")
        || v.attr("hidden").is_some()
        || v.attr("aria-hidden") == Some("true")
        || style.contains("display:none")
        || style.contains("visibility:hidden")
        || v.classes().any(|c| matches!(c, "sr-only" | "screen-reader-text" | "hidden" | "headerlink" | "anchor") || c.to_lowercase().replace('-', "").contains("visuallyhidden") && !c.contains(':'))
}

fn holds(e: &ElementRef) -> bool {
    BLOCKS.contains(&e.value().name()) || e.descendants().skip(1).filter_map(ElementRef::wrap).any(|x| BLOCKS.contains(&x.value().name()) && x.value().name() != "button")
}

fn gather(e: ElementRef, link: bool, out: &mut String, linked: &mut usize) {
    if hidden(&e) {
        return;
    }
    let link = link || e.value().name() == "a";
    for c in e.children() {
        match c.value() {
            Node::Text(t) => {
                out.push_str(t);
                if link {
                    *linked += t.chars().filter(|c| c.is_alphanumeric()).count();
                }
            }
            Node::Element(x) if matches!(x.name(), "br" | "wbr") => out.push(' '),
            _ => {
                if let Some(x) = ElementRef::wrap(c) {
                    let block = BLOCKS.contains(&x.value().name());
                    if block { out.push(' ') }
                    gather(x, link, out, linked);
                    if block { out.push(' ') }
                }
            }
        }
    }
}

fn head(name: &str) -> u8 {
    name.strip_prefix('h').and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn spaced(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, c) in all.iter().enumerate() {
        out.push(*c);
        let next = |k: usize| all.get(i + k).copied().unwrap_or(' ');
        if matches!(c, '.' | '!' | '?') && i > 0 && all[i - 1].is_lowercase() && next(1).is_uppercase() && next(2).is_lowercase() {
            out.push(' ');
        }
    }
    out
}

fn walk<'a>(e: ElementRef<'a>, out: &mut Vec<(ElementRef<'a>, String, usize)>) {
    if hidden(&e) || !shown(&e) || matches!(e.value().name(), "blockquote" | "aside" | "form" | "figure" | "del" | "footer" | "nav") {
        return;
    }
    let mut run = (String::new(), 0);
    if head(e.value().name()) > 0 {
        gather(e, false, &mut run.0, &mut run.1);
        out.push((e, run.0, run.1));
        return;
    }
    let mut joined = false;
    for c in e.children() {
        if let Some(t) = c.value().as_text() {
            run.0.push_str(t);
            joined = false;
            continue;
        }
        let Some(x) = ElementRef::wrap(c) else { continue };
        if x.value().name() == "br" {
            run.0.push(' ');
            joined = false;
            continue;
        }
        let kids: Vec<ElementRef> = x.children().filter_map(ElementRef::wrap).filter(|k| !hidden(k)).collect();
        let bare = x.children().all(|c| c.value().as_text().is_none_or(|t| t.trim().is_empty()));
        let block = holds(&x);
        let told: Vec<String> = kids.iter().filter(|_| !block && bare && x.value().name() == "a").map(|k| { let mut t = String::new(); gather(*k, false, &mut t, &mut 0); t }).filter(|t| !t.trim().is_empty()).collect();
        let tile = told.len() > 1 && told.iter().any(|t| t.trim().ends_with(ends) && size(t) >= 3.0);
        if block || tile {
            let (t, n) = std::mem::take(&mut run);
            out.push((e, t, n));
            joined = false;
            if tile { out.extend(told.into_iter().map(|t| (e, t, 0))) } else { walk(x, out) }
            continue;
        }
        let (mut t, mut n) = (String::new(), 0);
        gather(x, e.value().name() == "a", &mut t, &mut n);
        let span = matches!(x.value().name(), "span" | "a" | "strong" | "time" | "small");
        if span && joined && size(&t) >= 2.0 && size(&run.0) >= 2.0 && run.0.ends_with(|c: char| !c.is_whitespace() && !ends(c)) {
            let (t, n) = std::mem::take(&mut run);
            out.push((e, t, n));
        }
        run.0.push_str(&t);
        run.1 += n;
        joined = span;
    }
    out.push((e, run.0, run.1));
}

fn blocks(all: &Html) -> Vec<Block<'_>> {
    let mut found = vec![];
    if let Some(body) = crate::page::every(all, "body").first() {
        walk(*body, &mut found);
    }
    let own_part = !crate::page::every(all, "main").is_empty();
    let mut out = vec![];
    for (e, text, linked) in found {
        let text = spaced(&text.split_whitespace().collect::<Vec<_>>().join(" ")).replace('\u{ad}', "").replace("( )", "").replace("()", "").replace(" ,", ",").replace("  ", " ").replace(['"', '“', '”'], "'").trim_end_matches(['¶', '#', '→', '›', '»']).trim().to_string();
        let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
        if letters < 2 {
            continue;
        }
        let up: Vec<&str> = std::iter::once(e.value().name()).chain(e.ancestors().filter_map(ElementRef::wrap).map(|x| x.value().name())).collect();
        let level = up.iter().map(|n| head(n)).find(|n| *n > 0).unwrap_or(0);
        if up.contains(&"header") && !up.contains(&"main") && !up.contains(&"article") && level == 0 && (own_part || !text.ends_with(ends)) {
            continue;
        }
        out.push(Block { on: e, text, level, linked: linked * 10 >= letters * 6 });
    }
    out
}

fn month(word: &str) -> Option<i64> {
    MONTHS.iter().position(|m| m.contains(&word)).map(|i| i as i64 + 1)
}

pub fn date(text: &str) -> Option<(i64, std::ops::Range<usize>)> {
    let mut bits: Vec<(usize, usize, String)> = vec![];
    for (i, c) in text.char_indices() {
        let digit = c.is_ascii_digit();
        let end = i + c.len_utf8();
        if !c.is_alphanumeric() {
            continue;
        }
        match bits.last_mut() {
            Some(b) if b.1 == i && b.2.ends_with(|x: char| x.is_ascii_digit()) == digit => (b.1, _) = (end, b.2.extend(c.to_lowercase())),
            _ => bits.push((i, end, c.to_lowercase().collect())),
        }
    }
    bits.retain(|b| !matches!(b.2.as_str(), "st" | "nd" | "rd" | "th" | "er" | "de" | "of" | "del" | "di"));
    let number = |b: &(usize, usize, String)| b.2.parse::<i64>().ok();
    let year = |b: &(usize, usize, String)| number(b).filter(|y| (1990..=2099).contains(y));
    let day = |b: &(usize, usize, String)| number(b).filter(|d| (1..=31).contains(d) && b.2.len() <= 2);
    let count = |y: i64, m: i64, d: i64| y * 372 + (m - 1) * 31 + d;
    for i in 0..bits.len() {
        let near = |k: usize| bits.get(i + k).filter(|b| b.0 - bits[i + k - 1].1 <= 6);
        if let (Some(a), Some(b)) = (near(1), near(2)) {
            let z = &bits[i];
            if let (Some(m), Some(_), Some(d), Some(y)) = (month(&z.2), day(a), day(b), near(3).and_then(year)) {
                return Some((count(y, m, d), z.0..bits[i + 3].1));
            }
            let found = if let (Some(d), Some(m), Some(y)) = (day(z), month(&a.2), year(b)) {
                Some((y, m, d))
            } else if let (Some(m), Some(d), Some(y)) = (month(&z.2), day(a), year(b)) {
                Some((y, m, d))
            } else if let (Some(y), Some(m), Some(d)) = (year(z), day(a).filter(|m| *m <= 12), day(b)) {
                Some((y, m, d))
            } else if let (Some(d), Some(m), Some(y)) = (day(z), day(a).filter(|m| *m <= 12), year(b)) {
                Some((y, m, d))
            } else {
                None
            };
            if let Some((y, m, d)) = found {
                return Some((count(y, m, d), z.0..b.1));
            }
            if text[a.0..a.1].starts_with('年') && let (Some(y), Some(m), Some(c)) = (year(z), day(b), near(3)) && c.2 == "月" {
                let (d, end) = near(4).and_then(|x| day(x).map(|d| (d, near(5).filter(|s| s.2 == "日").map_or(x.1, |s| s.1)))).unwrap_or((1, c.1));
                return Some((count(y, m, d), z.0..end));
            }
        }
    }
    None
}

fn dated(text: &str) -> (String, String, Option<i64>) {
    let Some((day, at)) = date(text) else { return (text.to_string(), String::new(), None) };
    let mut from = at.start;
    while let Some((i, w)) = text[..from].trim_end().rsplit_once([' ', '(']).map(|(a, w)| (a.len(), w)).or_else(|| (from > 0).then(|| (0, text[..from].trim())))
        && !w.is_empty()
        && w.trim_end_matches([',', '.']).chars().all(|c| c.is_ascii_digit() || matches!(c, '&' | '-' | '–')) | (month(&w.to_lowercase()).is_some() && text[from..at.start].contains(|c: char| c.is_ascii_digit()))
    {
        from = i;
    }
    let edge = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '»' | '|' | '-' | '–' | '—' | '•' | '·' | ',' | '(' | ')' | '[' | ']' | '/' | ':')).to_string();
    let (before, after) = (edge(&text[..from]), edge(&text[at.end..]));
    let told = edge(&text[from..at.end]);
    if before.is_empty() {
        let sign = text[at.end..].trim_start().starts_with(['»', '|', '-', '–', '—', '•', '·', ':', ')', ']']);
        let place = after.contains(", ") && size(&after) < 4.5 && !after.ends_with(ends);
        if after.is_empty() || sign && !place || after.starts_with(char::is_uppercase) && !after.contains(',') {
            return (after, told, Some(day));
        }
    } else if after.is_empty() && text[..from].trim_end().ends_with(['|', '-', '–', '—', '•', '·', '(', '[']) {
        return (before, told, Some(day));
    }
    (text.to_string(), String::new(), Some(day))
}

fn akin(a: &ElementRef, b: &ElementRef) -> bool {
    let up = |e: &ElementRef| e.ancestors().filter_map(ElementRef::wrap).filter(|x| !matches!(x.value().name(), "body" | "main" | "html")).take(3).map(|x| x.id()).collect::<Vec<_>>();
    let (x, y) = (up(a), up(b));
    a.id() == b.id() || x.iter().any(|i| y.contains(i) || *i == b.id()) || y.contains(&a.id())
}

pub fn page(all: &Html) -> Page {
    let found = blocks(all);
    let words = found.iter().map(|b| size(&b.text)).sum::<f64>() as usize;
    let links = found.iter().filter(|b| b.linked).count();
    let count = found.len();
    let parts: Vec<(String, String, Option<i64>)> = found.iter().map(|b| dated(&b.text)).collect();
    let newest = parts.iter().filter_map(|p| p.2).max();
    let mut days: Vec<(String, Option<i64>)> = parts.iter().map(|p| (p.1.clone(), p.2)).collect();
    let old = |day: Option<i64>| newest.zip(day).is_some_and(|(n, d)| n - d > 372);
    let mut when = None;
    for (i, p) in parts.iter().enumerate().filter(|(_, p)| p.0.is_empty() && p.2.is_some()) {
        let near = [i + 1, i.wrapping_sub(1)].into_iter().find(|k| parts.get(*k).is_some_and(|q| q.2.is_none() && !q.0.is_empty()) && akin(&found[i].on, &found[*k].on));
        if let Some(k) = near.filter(|k| found[*k].level > 1 || found[*k].level == 0 && (found[*k].linked || i >= 12 || found[*k].text.ends_with(ends))) {
            days[k] = (p.1.clone(), p.2);
        } else if when.is_none() && i < 12 && !old(p.2) {
            when = Some(p.1.clone());
        }
    }
    let mut list: Vec<Said> = vec![];
    let mut asks: Option<u8> = None;
    for (i, b) in found.iter().enumerate() {
        if b.level > 0 {
            let open = b.text.trim_end().ends_with(['?', '？', '؟', '…', ':']) || b.text.trim_end().ends_with("...");
            asks = if open { Some(asks.map_or(b.level, |l| l.min(b.level))) } else { asks.filter(|l| *l < b.level) };
        }
        let (text, (told, day)) = (&parts[i].0, &days[i]);
        if text.is_empty() || old(*day) {
            continue;
        }
        let numbers = text.split(' ').filter(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).chars().all(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_ascii_digit())).count();
        let fact = numbers > 1 && day.is_none() && text.split(' ').next().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit())) && size(text) >= 5.0;
        let news = !told.is_empty() && size(text) >= 3.5;
        if b.linked && b.level == 0 && !fact && !news {
            continue;
        }
        let low = text.to_lowercase();
        let kept = ["updated", "posted", "published", "modified", "since", "aktualisiert", "veröffentlicht", "stand", "mis à jour", "publié", "actualizado", "publicado", "aggiornato", "atualizado", "bijgewerkt", "更新"].iter().any(|k| low.contains(k));
        let place = !kept && b.level != 1 && when.is_none() && day.is_some() && told.is_empty() && i < 12 && size(text) <= 9.0 && !text.ends_with(ends) && sentences(text).len() == 1;
        if place {
            when = Some(text.clone());
            continue;
        }
        let mut all = sentences(text);
        if all.len() > 1 {
            all.retain(|s| !["see ", "read ", "click ", "siehe ", "voir "].iter().any(|k| s.to_lowercase().starts_with(k)));
        }
        let text = &if all.len() == 1 || b.level == 0 && all.len() > 1 { all.join(" ") } else { text.clone() };
        let short = all.len() > 1 && size(text) <= SCENE && all.iter().any(|s| size(s) <= 3.0) && all.iter().all(|s| s.ends_with(ends));
        let after = i > 0 && found[i - 1].level == 1 && !b.linked && size(text) >= 5.0 && !text.contains([':', '|', '/']);
        let tail = b.level > 0 && all.len() > 1 && all.last().is_some_and(|s| !s.ends_with(ends) && size(s) < 2.5);
        let bits = if tail { vec![all[..all.len() - 1].join(" ")] } else if b.level > 0 && size(text) <= SOLE || short { vec![text.clone()] } else { all };
        for s in bits {
            let own = b.level > 0 || short || fact || news || after || s.ends_with(ends);
            let year = s.trim_end_matches(['.', ')', '!']).rsplit([' ', '(']).next().and_then(|w| w.parse::<i64>().ok()).filter(|y| (2000..2100).contains(y));
            let past = year.zip(newest).is_some_and(|(y, n)| (n - 1) / 372 - y > 1);
            if own && !past && whole(&s) && size(&s) >= if b.level > 0 { 2.2 } else { 3.0 } && !list.iter().any(|l| l.text == s) {
                list.push(Said { text: s, level: b.level, node: b.on.id(), date: told.clone(), at: i, answers: asks.is_some() && b.level == 0 });
            }
        }
    }
    let heads = found.iter().enumerate().filter(|(_, b)| b.level > 0).map(|(i, b)| (i, b.level, b.text.clone())).collect();
    let phrase = found.iter().take(4).find(|b| b.level == 0 && !b.linked && b.on.value().name() == "p" && (4.0..=OPENING).contains(&size(&b.text)) && !b.text.ends_with(ends) && whole(&b.text) && date(&b.text).is_none() && !b.text.contains([':', '|']) && (b.text.starts_with(char::is_lowercase) || ["A ", "An ", "Ein ", "Eine ", "Un ", "Une ", "Una ", "Een "].iter().any(|a| b.text.starts_with(a)))).map(|b| b.text.clone());
    Page { list, heads, when, phrase, text: found.iter().map(|b| b.text.as_str()).collect::<Vec<_>>().join(" "), blocks: count, words, links }
}

fn subject<'a>(says: &'a str, name: &str) -> Option<&'a str> {
    let first = name.split(' ').next().filter(|w| w.chars().count() > 2 && !matches!(w.to_lowercase().as_str(), "the" | "der" | "die" | "das" | "les" | "los" | "las")).unwrap_or(name);
    let from = ["", "the ", "der ", "die ", "das ", "la ", "le ", "el ", "il ", "l'", "l’"].into_iter().filter(|a| says.get(..a.len()).is_some_and(|s| s.to_lowercase() == *a));
    from.flat_map(|a| [name, first].into_iter().map(move |n| (a.len(), n))).filter(|(_, n)| !n.is_empty()).find_map(|(a, n)| {
        let end = a + n.len();
        let rest = says.get(end..).filter(|_| says[a..end].to_lowercase() == n.to_lowercase())?;
        (!rest.starts_with(|c: char| c.is_alphanumeric() && !close_script(c))).then_some(rest)
    })
}

pub fn names(says: &str, name: &str) -> bool {
    subject(says, name).is_some_and(|rest| size(rest) >= 3.0 && says.ends_with(ends))
}

pub fn defines(says: &str, name: &str) -> bool {
    let Some(rest) = subject(says, name) else { return false };
    let low = rest.trim_start_matches([',', ' ']).to_lowercase().replace('’', "'");
    let verbs = [
        "is a ", "is an ", "is the ", "is like ", "are a ", "are the ", "makes ", "helps ", "lets ", "ist ein", "ist der ", "ist die ", "ist das ", "hilft ", "est un", "est la ", "est le ", "est l'", "c'est un", "aide ", "es un", "es el ", "es la ", "ayuda ", "é um", "é o ", "é a ", "ajuda ", "è un", "è il ", "è la ", "aiuta ", "is een ", "is de ", "is het ", "helpt ", "は",
    ];
    size(rest) >= 2.5 && (verbs.iter().any(|v| low.starts_with(v)) || low.contains("ایک") && low.trim_end_matches(ends).ends_with("ہے"))
}

pub fn shorter(says: &str, name: &str) -> Option<String> {
    let last = name.rsplit(' ').next().unwrap_or("").to_lowercase();
    let parts: Vec<&str> = says.split(", ").collect();
    if parts.len() > 2 && last.chars().count() > 2 && size(parts[0]) <= 4.0 && parts[0].starts_with(char::is_uppercase) && parts[0].to_lowercase().split(' ').any(|w| w == last) && parts[2].starts_with(char::is_lowercase) && size(parts[1]) >= 2.0 && ["a ", "an ", "the "].iter().any(|a| parts[1].starts_with(a)) | parts[1].starts_with(char::is_uppercase) {
        let who = format!("{}, {}", parts[0], parts[1]);
        return Some(who).filter(|w| size(w) <= OPENING && whole(w));
    }
    let rest = subject(says, name).filter(|_| defines(says, name) && whole(says) && says.ends_with(ends))?;
    let low = rest.trim_start_matches([',', ' ']).to_lowercase().replace('’', "'");
    if !["is a ", "is an ", "are a ", "ist ein", "est un", "c'est un", "es un", "é um", "è un", "is een "].iter().any(|v| low.starts_with(v)) {
        return None;
    }
    let opens = [
        "designed", "built", "made", "created", "developed", "used", "intended", "that", "which", "where", "for", "with", "qui", "que", "pour", "avec", "conçu", "conçue", "destiné", "destinée", "zum", "zur", "für", "mit", "para", "con", "diseñado", "diseñada", "che", "per", "progettato", "progettata", "com", "voor", "met", "ontworpen",
    ];
    let joined = ["un", "une", "a", "an", "die", "der", "das", "den", "dem", "which", "who", "whose", "où", "qui"];
    let begin = says.len() - rest.len();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let mut best = None;
    for (i, _) in says.match_indices(' ').filter(|x| x.0 > begin) {
        let (before, after) = (&says[..i], &says[i + 1..]);
        let (word, back) = (bare(after.split(' ').next().unwrap_or("")), before.rsplit(' ').next().unwrap_or(""));
        let comma = before.ends_with(',');
        if comma && !joined.contains(&word.as_str()) && !opens.contains(&word.as_str()) || !comma && !opens.contains(&word.as_str()) || opens.contains(&bare(back).as_str()) || ["people", "those", "anyone", "everyone", "someone", "personnes", "ceux", "menschen", "alle", "personas", "persone", "pessoas", "mensen"].contains(&bare(back).as_str()) {
            continue;
        }
        let cut = before.trim_end_matches(',');
        if size(cut) <= OPENING && size(&cut[begin..]) >= 5.0 && whole(cut) { best = Some(cut.to_string()) }
    }
    best
}

pub fn invites(s: &str) -> bool {
    let low = s.to_lowercase().replace('’', "'");
    [
        "newsletter", "subscribe", "sign up for our", "sign up to", "mailing list", "stay informed", "stay up to date", "stay in the loop", "keep up to date", "follow us", "iscriviti", "iscrivetevi", "restare informat", "seguici", "abonnez", "inscrivez-vous", "suivez-nous", "restez informé", "suscríb", "suscrib", "síguenos", "abonnier", "melde dich", "melden sie sich", "folge uns", "folgen sie uns", "inscreva-se", "siga-nos", "schrijf je in", "meld je aan", "volg ons", "メルマガ", "ニュースレター", "نیوز لیٹر", "النشرة البريدية",
    ].iter().any(|k| low.contains(k))
}

pub fn title(text: &str) -> String {
    let sign = |c: char| matches!(c, '•' | '»' | '›' | '«' | '‹') || ('\u{2190}'..'\u{3000}').contains(&c) || c >= '\u{1f000}' && c < '\u{20000}' || c == '\u{fe0f}';
    let even: String = text.chars().map(|c| if sign(c) { " | ".to_string() } else { c.to_string() }).collect();
    let menu = |b: &str| matches!(b.to_lowercase().as_str(), "home" | "homepage" | "home page" | "start" | "startseite" | "start page" | "accueil" | "page d'accueil" | "inicio" | "início" | "página inicial" | "página de inicio" | "ホーム" | "トップページ" | "トップ" | "home pagina" | "صفحۂ اول" | "سرورق" | "الرئيسية" | "الصفحة الرئيسية");
    let mut bits = vec![];
    let mut rest = even.as_str();
    loop {
        let next = [" | ", "｜", " – ", " — ", " -- ", " - ", " · "].iter().filter_map(|s| rest.find(s).map(|i| (i, *s))).min_by_key(|x| x.0);
        bits.push((next.map_or(rest, |(i, _)| &rest[..i]).trim(), next.map_or("", |x| x.1)));
        let Some((i, s)) = next else { break };
        rest = &rest[i + s.len()..];
    }
    let clean = |b: &str| {
        let low = b.to_lowercase();
        let head = ["homepage ", "home page "].iter().find(|h| low.starts_with(**h) && low.len() == b.len()).map_or(b, |h| &b[h.len()..]);
        let low = head.to_lowercase();
        let tail = [" homepage", " home page"].iter().find(|h| low.ends_with(**h) && low.len() == head.len()).map(|h| &head[..head.len() - h.len()]);
        tail.map_or(head, |t| t.trim_end_matches("'s").trim_end_matches("’s")).trim().to_string()
    };
    let kept: Vec<(String, &str)> = bits.iter().filter(|b| !b.0.is_empty() && !menu(b.0)).map(|b| (clean(b.0), b.1)).collect();
    if kept.is_empty() {
        return text.to_string();
    }
    let n = kept.len();
    kept.into_iter().enumerate().map(|(i, (b, s))| if i + 1 < n { format!("{b}{s}") } else { b }).collect()
}

pub fn secs(text: &str) -> f64 {
    let close = text.chars().filter(|c| close_script(*c) && c.is_alphanumeric()).count() as f64;
    let open: String = text.chars().map(|c| if close_script(c) { ' ' } else { c }).collect();
    let letters = open.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    f64::max(2.3, 1.2 + close * 0.13 + (open.split_whitespace().count() as f64 * 0.25).max(letters * 0.045))
}

pub fn act(w: &str) -> bool {
    let low = w.to_lowercase().replace("don't", "never").replace("don’t", "never");
    let bits: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|b| !b.is_empty()).collect();
    let lose = ["never", "click", "contact", "prior", "previous", "older", "sponsor", "sponsors", "sponsoring", "learn", "newsletter", "notes", "touch", "involved", "help", "directions", "kontakt", "contacto", "contatto", "contato"];
    let first = ["get", "buy", "book", "order", "submit", "register", "download", "start", "try", "shop", "join", "donate", "install", "reserve", "apply", "give"];
    let any = [
        "kaufen", "buchen", "bestellen", "anmelden", "herunterladen", "spenden", "spende", "reservieren", "don", "donner", "soutenir", "doar", "donar", "dona", "acheter", "réserver", "commander", "télécharger", "inscrire", "comprar", "reservar", "descargar", "inscribirse", "baixar", "tickets", "billets", "billetterie", "biglietti", "entradas", "bilhetes", "acquista", "prenota", "scarica", "iscriviti", "kopen", "boeken", "downloaden", "aanmelden", "reserveren",
    ];
    let inside = ["購入", "予約", "申し込", "ダウンロード", "注文", "خرید", "ڈاؤن لوڈ", "رجسٹر", "اشتر", "احجز", "تحميل", "سجل", "تبرع"];
    let from = usize::from(bits.len() > 1 && matches!(bits[0], "now" | "please" | "free"));
    !bits.iter().any(|b| lose.contains(b)) && (bits.get(from).is_some_and(|b| first.contains(b)) || bits.iter().any(|b| any.contains(b)) || inside.iter().any(|k| low.contains(k)))
}

pub fn tight(text: &str) -> String {
    let bits: Vec<&str> = text.split(' ').collect();
    let digit = |w: &str| w.chars().any(|c| c.is_ascii_digit());
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let unit = |w: &str| month(&bare(w)).is_some() || matches!(w.trim_end_matches(['.', ',', '!']), "€" | "$" | "£" | "¥" | "%" | "EUR" | "USD" | "GBP" | "CHF" | "AED" | "PKR" | "km" | "kg" | "am" | "pm" | "Uhr" | "&" | "–" | "-");
    let mut out = String::new();
    for (i, w) in bits.iter().enumerate() {
        out += w;
        let Some(next) = bits.get(i + 1) else { break };
        let name = w.starts_with(char::is_uppercase) && w.chars().all(|c| c.is_alphanumeric()) && digit(next) && next.starts_with(|c: char| c.is_ascii_digit());
        let version = next.split_once('.').is_some_and(|(a, b)| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.starts_with(|c: char| c.is_ascii_digit()));
        let glue = version || digit(w) && unit(next) || unit(w) && digit(next) || name;
        out.push(if glue { '\u{a0}' } else { ' ' });
    }
    out
}

pub fn cut(text: &str) -> String {
    let at = crate::lang::starts(text);
    let mut out = String::new();
    for (k, i) in at.iter().enumerate() {
        let bit = &text[*i..at.get(k + 1).copied().unwrap_or(text.len())];
        out += bit;
        if k + 1 < at.len() && !bit.ends_with(char::is_whitespace) {
            out.push('\u{200b}');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(body: &str) -> Page {
        page(&Html::parse_document(&format!("<html><body>{body}</body></html>")))
    }

    fn all(body: &str) -> Vec<String> {
        read(body).list.into_iter().map(|s| s.text).collect()
    }

    #[test]
    fn a_line_is_a_whole_thought_or_is_not_there() {
        assert_eq!(all("<p>SQLite is small, fast, self-contained, high-reliability, full-featured and</p>"), Vec::<String>::new());
        assert_eq!(all("<div>Small. Fast. Reliable.<br>Choose any three.</div>"), ["Small. Fast. Reliable. Choose any three."]);
        assert_eq!(all("<div>SQLite is <a href=\"/m\">the most used</a> database engine <b>in the world</b>.</div>"), ["SQLite is the most used database engine in the world."]);
        assert_eq!(all("<h6>Descubra como Python está presente em seu dia-a-dia.</h6>"), ["Descubra como Python está presente em seu dia-a-dia."]);
    }

    #[test]
    fn a_menu_is_no_message() {
        let page = read("<ul><li><a href=\"/a\">Prior releases of the engine.</a></li><li><a href=\"/b\">About the people who work here.</a></li></ul><nav><p>Everything for your garden is here.</p></nav>");
        assert!(page.list.is_empty() && page.links == 2);
    }

    #[test]
    fn other_languages_are_read_the_same_way() {
        assert_eq!(all("<p>奈良で創業し、麻織物を中心にものづくりをしております。</p>"), ["奈良で創業し、麻織物を中心にものづくりをしております。"]);
        assert_eq!(all("<p>ہم ہر روز تازہ روٹی بناتے ہیں۔ یہ سب کے لیے ہے۔</p>"), ["ہم ہر روز تازہ روٹی بناتے ہیں۔"]);
        assert_eq!(all("<p>Wir backen z. B. Brot und Kuchen.</p>"), ["Wir backen z. B. Brot und Kuchen."]);
        assert!(size("日本の工芸を元気にする！") < SCENE);
    }

    #[test]
    fn a_date_belongs_to_its_news_and_old_news_goes() {
        let page = read("<div><p>07 Feb 2026 » Why I joined the team</p><h3>jq 1.8 is out now</h3><span>1 June 2025</span></div><div><h3>jq 1.5 is out now</h3><p>27 July 2015</p></div>");
        let got: Vec<(&str, &str)> = page.list.iter().map(|s| (s.text.as_str(), s.date.as_str())).collect();
        assert_eq!(got, [("Why I joined the team", "07 Feb 2026"), ("jq 1.8 is out now", "1 June 2025")]);
        for (text, told) in [("30 & 31 January 2027", "30 & 31 January 2027"), ("2026年10月15日", "2026年10月15日"), ("15.10.2025", "15.10.2025"), ("October 15, 2025", "October 15, 2025")] {
            assert_eq!(dated(text).1, told);
        }
        assert_eq!(tight("Out on 30 January 2027 with Python 3.14"), "Out on 30\u{a0}January\u{a0}2027 with Python\u{a0}3.14");
    }

    #[test]
    fn a_tile_that_is_one_link_keeps_its_sentence() {
        assert_eq!(all("<ul><li><a href=\"/a\"><strong>Logo sting</strong> <span>Your flat logo becomes solid metal.</span></a></li></ul>"), ["Your flat logo becomes solid metal."]);
    }

    #[test]
    fn the_button_is_the_main_act() {
        assert!(["Get tickets", "Buy now", "Submit a talk", "Jetzt kaufen", "今すぐ購入", "Free download"].iter().all(|w| act(w)));
        assert!(!["Contact us", "Prior releases", "Become a sponsor", "Read the book", "Get in touch"].iter().any(|w| act(w)));
    }

    #[test]
    fn a_long_definition_ends_at_its_last_whole_phrase() {
        let cut = |s: &str, n: &str| shorter(s, n).unwrap_or_default();
        assert_eq!(cut("Git is a free and open source distributed version control system designed to handle everything from small to very large projects with speed and efficiency.", "Git"), "Git is a free and open source distributed version control system");
        assert_eq!(cut("Donald E. Knuth, Professor Emeritus of The Art of Computer Programming at Stanford University, welcomes you to his home page.", "Don Knuth"), "Donald E. Knuth, Professor Emeritus of The Art of Computer Programming at Stanford University");
        assert_eq!(cut("Lumo is the only lamp that follows the day and never needs a switch in any room of the house at all.", "Lumo"), "");
        assert_eq!(cut("Lumo is a tool that makes the light follow you through the day and never needs a switch in any room.", "Lumo"), "");
        assert_eq!(cut("Lumo is a lamp for people who read at night and never want to get up again to switch off the light in the room.", "Lumo"), "");
        assert_eq!(cut("Lumo is a small and quiet reading lamp for people who read at night and", "Lumo"), "");
        assert_eq!(cut("Bread, butter and jam, all made here by hand.", "Lumo"), "");
    }

    #[test]
    fn a_title_loses_its_menu_words() {
        for (a, b) in [("Home ⚡ Zig Programming Language", "Zig Programming Language"), ("Don Knuth's Home Page", "Don Knuth"), ("Homepage Sito Ufficiale | Gallerie degli Uffizi", "Sito Ufficiale | Gallerie degli Uffizi"), ("Startseite - Lumo", "Lumo"), ("Home", "Home"), ("The Home Depot", "The Home Depot"), ("Lumo: lamps | Shop", "Lumo: lamps | Shop")] {
            assert_eq!(title(a), b);
        }
        assert!(invites("Iscriviti per restare informato!") && !invites("Sign up for a class.") && !act("(don't click here)") && act("Tickets") && act("Start Here") && act("Faire un don"));
        assert!(whole("Il sito ufficiale delle Gallerie degli Uffizi.") && !whole("Il est très grand."));
        assert_eq!(read("<p>May 12–18, 2027</p><p>We meet at the sea.</p>").when.as_deref(), Some("May 12–18, 2027"));
        assert_eq!(read("<p>May 12 - May 18, 2027</p><p>We meet at the sea.</p>").when.as_deref(), Some("May 12 - May 18, 2027"));
        assert_eq!(read("<p>September 7-10, 2027 | Vancouver, Canada + Online</p><p>We meet at the sea.</p>").when.as_deref(), Some("September 7-10, 2027 | Vancouver, Canada + Online"));
        assert_eq!(read("<p>22 Nov 2025 » Intel is listening, don't waste your shot.</p>").list[0].date, "22 Nov 2025");
        assert_eq!(read("<p><b>command line tool and library</b> for transferring data with URLs</p>").phrase.as_deref(), Some("command line tool and library for transferring data with URLs"));
    }

    #[test]
    fn a_note_that_ends_in_an_old_year_is_old_news() {
        assert_eq!(all("<p>5 May 2026</p><p>A post on moving from Solaris to Linux 2017.</p><p>We have made lamps since 1950.</p><p>« We must be neutral » : no !</p>"), ["We have made lamps since 1950."]);
    }

    #[test]
    fn an_event_has_its_date_and_a_page_has_no_updated_date_in_the_opening() {
        assert_eq!(read("<h1>A meeting for free software</h1><p>Brussels / 30 &amp; 31 January 2027</p>").when.as_deref(), Some("Brussels / 30 & 31 January 2027"));
        assert_eq!(read("<h1>A meeting for free software</h1><p>Last updated 3 March 2026</p>").when, None);
    }

    #[test]
    fn an_answer_needs_its_question_and_the_bar_of_a_site_is_no_message() {
        let page = read("<header><p>We can do much thanks to you.</p></header><main><h3>For whom?</h3><p>People who want to free their work.</p><h4>In schools</h4><p>Teachers who want to share their lessons.</p><h3>Our work</h3><p>All this is free.</p><p>We host free tools for schools.</p></main>");
        assert_eq!(page.list.iter().map(|s| (s.text.as_str(), s.answers)).collect::<Vec<_>>(), [("People who want to free their work.", true), ("Teachers who want to share their lessons.", true), ("We host free tools for schools.", false)]);
    }

    #[test]
    fn a_heading_in_pieces_and_glued_words_are_joined() {
        assert_eq!(all("<h1><div><div>The</div> Ultimate Server</div><div>makes your sites <b>secure</b>.</div></h1>"), ["The Ultimate Server makes your sites secure."]);
        assert_eq!(all("<p><span>Carry smart.</span><span>Move free.</span><span>Go far.</span></p>"), ["Carry smart. Move free. Go far."]);
        assert_eq!(all("<h2>Das klingt nach einer guten Gelegenheit. <a>Sonderangebote</a></h2>"), ["Das klingt nach einer guten Gelegenheit."]);
        assert_eq!(all("<p>→ via pdflatex, latexmk or prince.</p>"), Vec::<String>::new());
    }

    #[test]
    fn the_sentence_with_the_name_says_what_it_is() {
        assert!(defines("Caddy is a server that serves your sites over HTTPS.", "Caddy Web Server") && defines("Der Chaos Computer Club ist eine Gemeinschaft von Lebewesen.", "Chaos Computer Club") && defines("کڈی ایک تیز سرور ہے۔", "کڈی") && defines("Rubyは、書きやすい言語です。", "Ruby"));
        assert!(!defines("jq is written in portable C.", "jq") && names("jq is written in portable C.", "jq"));
        assert!(!names("Caddyshack is a very good film.", "Caddy") && !names("Join the Caddy community.", "Caddy"));
    }
}
