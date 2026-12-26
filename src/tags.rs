use crate::css;
use scraper::Selector;
use std::ops::Range;

pub type Files = Vec<(String, String)>;

#[derive(Clone, Debug)]
pub struct Attr {
    pub name: String,
    pub all: Range<usize>,
    pub value: Range<usize>,
}

#[derive(Clone, Debug)]
pub struct Tag {
    pub name: String,
    pub file: usize,
    pub open: Range<usize>,
    pub end: usize,
    pub up: Option<usize>,
    pub attrs: Vec<Attr>,
}

#[derive(Clone, Debug)]
pub struct Decl {
    pub name: String,
    pub value: Range<usize>,
    pub all: Range<usize>,
}

pub struct Rule {
    pub file: usize,
    pub head: String,
    pub body: Range<usize>,
    pub decls: Vec<Decl>,
    pub ways: Vec<(Selector, (usize, usize, usize))>,
}

pub const FREE: [&str; 4] = ["script", "style", "skin", "title"];

pub fn tag_end(src: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    src[from..].char_indices().find(|(_, c)| {
        match quote {
            Some(q) if q == *c => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(*c),
            _ => {}
        }
        *c == '>' && quote.is_none()
    }).map(|x| from + x.0)
}

pub fn attrs(src: &str, from: usize, to: usize) -> Vec<Attr> {
    let mut out = vec![];
    let b = src.as_bytes();
    let mut i = from;
    while i < to {
        if b[i].is_ascii_whitespace() || b[i] == b'/' {
            i += 1;
            continue;
        }
        let start = i;
        while i < to && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let name = src[start..i].to_ascii_lowercase();
        let mut k = i;
        while k < to && b[k].is_ascii_whitespace() {
            k += 1;
        }
        if k >= to || b[k] != b'=' {
            out.push(Attr { name, all: start..i, value: i..i });
            continue;
        }
        k += 1;
        while k < to && b[k].is_ascii_whitespace() {
            k += 1;
        }
        let (value, end) = match b.get(k).copied().filter(|_| k < to) {
            Some(q @ (b'"' | b'\'')) => {
                let e = (k + 1..to).find(|e| b[*e] == q).unwrap_or(to);
                (k + 1..e, (e + 1).min(to))
            }
            _ => {
                let e = (k..to).find(|e| b[*e].is_ascii_whitespace()).unwrap_or(to);
                (k..e, e)
            }
        };
        out.push(Attr { name, all: start..end, value });
        i = end;
    }
    out
}

pub fn decls(src: &str, at: Range<usize>) -> Vec<Decl> {
    let mut out = vec![];
    let b = src.as_bytes();
    let (mut deep, mut from, mut quote, mut note) = (0i32, at.start, 0u8, false);
    for i in at.start..=at.end {
        let c = if i == at.end { b';' } else { b[i] };
        if note {
            if c == b'/' && b[i - 1] == b'*' {
                note = false;
                from = i + 1;
            }
            if i < at.end {
                continue;
            }
        }
        if c == b'/' && i + 1 < at.end && b[i + 1] == b'*' {
            note = true;
            continue;
        }
        if quote != 0 && i < at.end {
            quote = if c == quote { 0 } else { quote };
            continue;
        }
        match c {
            b'"' | b'\'' => quote = c,
            b'(' => deep += 1,
            b')' => deep -= 1,
            b';' if deep <= 0 || i == at.end => {
                let raw = &src[from.min(i)..i];
                let start = from.min(i) + raw.len() - raw.trim_start().len();
                if let Some((n, v)) = src[start..i].split_once(':').filter(|x| !x.0.trim().is_empty() && !x.0.contains('&')) {
                    let a = start + n.len() + 1 + v.len() - v.trim_start().len();
                    let value = v.trim().trim_end_matches("!important").trim_end();
                    out.push(Decl { name: n.trim().to_ascii_lowercase(), value: a..a + value.len(), all: start..start + src[start..i].trim_end().len() });
                }
                from = i + 1;
            }
            _ => {}
        }
    }
    out
}

pub fn rules(src: &str, file: usize, at: Range<usize>, out: &mut Vec<Rule>, frames: &mut Vec<Rule>) {
    let mut i = at.start;
    while let Some(open) = src[i..at.end].find('{').map(|k| i + k) {
        let mut deep = 0;
        let Some(close) = src[open..at.end].char_indices().find(|(_, c)| {
            deep += i32::from(*c == '{') - i32::from(*c == '}');
            deep == 0
        }).map(|x| open + x.0) else { return };
        let mut head = &src[i..open];
        while let Some(k) = head.find("*/") {
            head = &head[k + 2..];
        }
        let head = head.trim().to_string();
        let body = open + 1..close;
        if head.starts_with('@') {
            frames.push(Rule { file, head, body, decls: vec![], ways: vec![] });
        } else {
            let ways = css::split_top(&head, ',').iter().filter_map(|s| Some((Selector::parse(&css::icons(s)).ok()?, css::weight(s)))).collect();
            out.push(Rule { file, decls: decls(src, body.clone()), head, body, ways });
        }
        i = close + 1;
    }
}

pub fn scan(src: &str, file: usize, tags: &mut Vec<Tag>, styles: &mut Vec<Rule>, frames: &mut Vec<Rule>) {
    let mut stack: Vec<usize> = vec![];
    let mut i = 0;
    while let Some(k) = src[i..].find('<').map(|k| i + k) {
        let rest = &src[k..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(src.len(), |e| k + e + 3);
            continue;
        }
        if let Some(name) = rest.strip_prefix("</") {
            let name = name[..name.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(name.len())].to_ascii_lowercase();
            let end = rest.find('>').map_or(src.len(), |e| k + e + 1);
            if let Some(p) = stack.iter().rposition(|t| tags[*t].name == name) {
                stack.drain(p..).for_each(|t| tags[t].end = if tags[t].name == name { end } else { k });
            }
            i = end;
            continue;
        }
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            i = k + 1;
            continue;
        }
        let Some(close) = tag_end(src, k) else { return };
        let named = src[k + 1..close].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).map_or(close, |e| k + 1 + e);
        let name = src[k + 1..named].to_ascii_lowercase();
        let single = src[k..close].ends_with('/') || matches!(name.as_str(), "img" | "br");
        let me = tags.len();
        tags.push(Tag { attrs: attrs(src, named, close), open: k..close + 1, end: close + 1, up: stack.last().copied(), file, name: name.clone() });
        i = close + 1;
        if single {
            continue;
        }
        if FREE.contains(&name.as_str()) {
            let stop = src[i..].find(&format!("</{name}")).map_or(src.len(), |e| i + e);
            if name == "style" {
                rules(src, file, i..stop, styles, frames);
            }
            i = src[stop..].find('>').map_or(src.len(), |e| stop + e + 1);
            tags[me].end = i;
            continue;
        }
        stack.push(me);
    }
    stack.into_iter().for_each(|t| tags[t].end = src.len());
}

pub fn every(files: &Files) -> (Vec<Tag>, Vec<Rule>) {
    let (mut tags, mut styles, mut frames) = (vec![], vec![], vec![]);
    files.iter().enumerate().for_each(|(i, f)| scan(&f.1, i, &mut tags, &mut styles, &mut frames));
    (tags, styles)
}

#[cfg(test)]
thread_local!(pub static WALKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

pub struct Lines(Vec<usize>);

impl Lines {
    pub fn of(text: &str) -> Lines {
        Lines(text.match_indices('\n').map(|b| b.0).collect())
    }

    pub fn at(&self, at: usize) -> usize {
        self.0.partition_point(|b| *b < at) + 1
    }
}

pub fn line(text: &str, at: usize) -> usize {
    #[cfg(test)]
    WALKED.set(WALKED.get() + at.min(text.len()));
    text[..at.min(text.len())].matches('\n').count() + 1
}

pub fn lined(text: &str, file: &str) -> String {
    let (tags, _) = every(&vec![(file.to_string(), text.to_string())]);
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    for t in &tags {
        let solid = matches!(t.name.as_str(), "mesh" | "model" | "text" | "group" | "thing") && !t.attrs.iter().any(|a| a.name == "id");
        let stage = std::iter::successors(t.up, |k| tags[*k].up).any(|k| tags[k].name == "world");
        let at = t.open.start + 1 + t.name.len();
        if solid && stage && at >= from {
            let line = text[..t.open.start].matches('\n').count() + 1;
            out += &text[from..at];
            out += &format!(" data-line=\"{line}{}\"", if file.is_empty() { String::new() } else { format!(" of {file}") });
            from = at;
        }
    }
    out + &text[from..]
}

pub fn unlined(html: &str) -> String {
    let mut parts = html.split(" data-line=\"");
    let first = parts.next().unwrap_or("").to_string();
    parts.fold(first, |s, p| s + p.split_once('"').map_or("", |x| x.1))
}
