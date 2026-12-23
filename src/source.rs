use crate::{css, film::Film};
use scraper::{ElementRef, Html, Selector};
use std::{collections::HashMap, ops::Range, path::Path};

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
    ways: Vec<(Selector, (usize, usize, usize))>,
}

pub struct Source {
    pub files: Files,
    pub tags: Vec<Tag>,
    pub rules: Vec<Rule>,
    pub frames: Vec<Rule>,
    dom: Html,
    ids: HashMap<usize, ego_tree::NodeId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Inline,
    Rule(usize),
    Attribute,
}

#[derive(Clone, Debug)]
pub struct Origin {
    pub tag: usize,
    pub file: usize,
    pub kind: Kind,
    pub name: String,
    pub value: Range<usize>,
    pub from: String,
    pub handed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub file: usize,
    pub at: Range<usize>,
    pub text: String,
}

const FREE: [&str; 4] = ["script", "style", "skin", "title"];
const HANDED: [&str; 11] = ["color", "font-size", "font-family", "font-weight", "font-style", "line-height", "letter-spacing", "text-align", "text-transform", "white-space", "text-wrap"];
const INSIDE: [&str; 9] = ["mesh", "thing", "group", "model", "light", "shot", "mood", "particles", "text"];

fn tag_end(src: &str, from: usize) -> Option<usize> {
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

fn attrs(src: &str, from: usize, to: usize) -> Vec<Attr> {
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

fn rules(src: &str, file: usize, at: Range<usize>, out: &mut Vec<Rule>, frames: &mut Vec<Rule>) {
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

fn scan(src: &str, file: usize, tags: &mut Vec<Tag>, styles: &mut Vec<Rule>, frames: &mut Vec<Rule>) {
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

pub fn line(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count() + 1
}

pub fn gather(path: &Path) -> Result<Files, String> {
    let main = std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut out = vec![(String::new(), main.clone())];
    for (i, _) in main.match_indices("<scene src=\"") {
        let Some((name, _)) = main[i + 12..].split_once('"') else { continue };
        if out.iter().all(|f| f.0 != name)
            && let Some(text) = crate::film::inside(dir, name).ok().and_then(|p| std::fs::read_to_string(p).ok()) {
            out.push((name.to_string(), text));
        }
    }
    Ok(out)
}

impl Source {
    pub fn read(files: Files) -> Source {
        let (mut tags, mut styles, mut frames) = (vec![], vec![], vec![]);
        files.iter().enumerate().for_each(|(i, f)| scan(&f.1, i, &mut tags, &mut styles, &mut frames));
        let mut out = Source { files, tags, rules: styles, frames, dom: Html::new_document(), ids: HashMap::new() };
        let mut whole = out.marked(false, false);
        let main = whole.remove(0).1;
        let mut text = String::new();
        let mut rest = main.as_str();
        while let Some(i) = rest.find("<scene ").filter(|_| !whole.is_empty()) {
            let end = rest[i..].find('>').map_or(rest.len(), |e| i + e + 1);
            text += &rest[..i];
            match rest[i..end].split_once(" src=\"").and_then(|x| x.1.split_once('"')).and_then(|x| whole.iter().find(|f| f.0 == x.0)) {
                Some(f) => {
                    text += &f.1;
                    let tail = &rest[end..];
                    rest = tail.trim_start().strip_prefix("</scene>").unwrap_or(tail);
                }
                None => {
                    text += &rest[i..end];
                    rest = &rest[end..];
                }
            }
        }
        text += rest;
        out.dom = Html::parse_document(&crate::film::close_tags(&text));
        out.ids = out.dom.tree.nodes().filter_map(ElementRef::wrap).filter_map(|e| Some((e.value().attr("data-src")?.parse().ok()?, e.id()))).collect();
        out
    }

    pub fn marked(&self, light: bool, plain: bool) -> Files {
        let mut out = self.files.clone();
        for i in (0..self.tags.len()).rev() {
            let t = &self.tags[i];
            if light && t.name == "world" && t.end > t.open.end && t.end - t.open.end > 8 {
                let text = &mut out[t.file].1;
                text.replace_range(t.open.end..t.end - 8, "<mesh shape=\"box\"/>");
                let head = format!("<world data-src=\"{i}\"{}>", t.attrs.iter().filter(|a| ["id", "class", "style", "at", "until", "time", "join", "depth", "decorative"].contains(&a.name.as_str())).map(|a| format!(" {}", &self.files[t.file].1[a.all.clone()])).collect::<String>());
                text.replace_range(t.open.clone(), &head);
                continue;
            }
            let hidden = self.within(i, "world");
            if (light && hidden) || matches!(t.name.as_str(), "film" | "repeat" | "let" | "curve" | "style" | "script" | "head" | "meta" | "html" | "body" | "voice" | "source" | "audio" | "camera" | "sound" | "music") || plain && !PLAIN.contains(&t.name.as_str()) {
                continue;
            }
            let at = t.open.start + 1 + t.name.len();
            out[t.file].1.insert_str(at, &format!(" data-src=\"{i}\""));
        }
        out
    }

    pub fn within(&self, i: usize, name: &str) -> bool {
        self.above(i).any(|k| self.tags[k].name == name)
    }

    pub fn above(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.tags[i].up, |k| self.tags[*k].up)
    }

    pub fn text(&self, file: usize, at: Range<usize>) -> &str {
        &self.files[file].1[at]
    }

    pub fn attr(&self, i: usize, name: &str) -> Option<&str> {
        self.tags[i].attrs.iter().find(|a| a.name == name).map(|a| self.text(self.tags[i].file, a.value.clone()))
    }

    pub fn place(&self, file: usize, at: usize) -> String {
        let n = line(&self.files[file].1, at);
        if file == 0 { format!("line {n}") } else { format!("line {n} of {}", self.files[file].0) }
    }

    pub fn spot(&self, i: usize) -> String {
        self.place(self.tags[i].file, self.tags[i].open.start)
    }

    fn element(&self, i: usize) -> Option<ElementRef<'_>> {
        self.ids.get(&i).and_then(|n| self.dom.tree.get(*n)).and_then(ElementRef::wrap)
    }

    pub fn hits(&self, rule: usize) -> Vec<usize> {
        (0..self.tags.len()).filter(|i| self.element(*i).is_some_and(|e| self.rules[rule].ways.iter().any(|w| w.0.matches(&e)))).collect()
    }

    pub fn inline(&self, i: usize) -> Vec<Decl> {
        let t = &self.tags[i];
        t.attrs.iter().find(|a| a.name == "style").map_or(vec![], |a| decls(&self.files[t.file].1, a.value.clone()))
    }

    fn own(&self, i: usize, names: &[&str]) -> Option<Origin> {
        let t = &self.tags[i];
        if let Some(d) = self.inline(i).into_iter().rfind(|d| names.contains(&d.name.as_str())) {
            return Some(Origin { tag: i, file: t.file, kind: Kind::Inline, name: d.name, value: d.value, from: "style of the element".into(), handed: false });
        }
        let e = self.element(i)?;
        let mut best: Option<((usize, usize, usize), usize, &Decl)> = None;
        for (k, r) in self.rules.iter().enumerate() {
            let Some(w) = r.ways.iter().filter(|w| w.0.matches(&e)).map(|w| w.1).max() else { continue };
            let Some(d) = r.decls.iter().rfind(|d| names.contains(&d.name.as_str())) else { continue };
            if best.is_none_or(|b| w >= b.0) {
                best = Some((w, k, d));
            }
        }
        best.map(|(_, k, d)| Origin { tag: i, file: self.rules[k].file, kind: Kind::Rule(k), name: d.name.clone(), value: d.value.clone(), from: self.rules[k].head.split_whitespace().collect::<Vec<_>>().join(" "), handed: false })
    }

    pub fn origin(&self, i: usize, name: &str) -> Option<Origin> {
        let names: Vec<&str> = match name {
            "background" | "background-color" | "background-image" => vec!["background", "background-color", "background-image"],
            "left" | "right" | "top" | "bottom" => vec![name, "inset"],
            "padding-left" | "padding-right" | "padding-top" | "padding-bottom" => vec![name, "padding"],
            _ => vec![name],
        };
        let mine = |i: usize| {
            let css = self.own(i, &names);
            let t = &self.tags[i];
            css.or_else(|| t.attrs.iter().find(|a| a.name == name).map(|a| Origin { tag: i, file: t.file, kind: Kind::Attribute, name: name.into(), value: a.value.clone(), from: "attribute".into(), handed: false }))
        };
        if let Some(o) = mine(i) {
            return Some(o);
        }
        if !HANDED.contains(&name) && !(matches!(name, "fill" | "stroke") && self.within(i, "svg")) {
            return None;
        }
        self.above(i).find_map(mine).map(|o| Origin { handed: true, ..o })
    }

    pub fn value(&self, o: &Origin) -> &str {
        self.text(o.file, o.value.clone())
    }

    pub fn title(&self, i: usize) -> String {
        let t = &self.tags[i];
        self.attr(i, "id").map(|v| format!("#{v}")).or_else(|| self.attr(i, "class").and_then(|c| c.split_whitespace().next()).map(|c| format!(".{c}"))).unwrap_or_else(|| format!("<{}>", t.name))
    }

    pub fn words(&self, i: usize) -> String {
        let t = &self.tags[i];
        let mut inside = false;
        let raw: String = self.text(t.file, t.open.end..t.end.max(t.open.end)).chars().filter_map(|c| {
            inside = c == '<' || inside && c != '>';
            (!inside).then_some(if c == '>' { ' ' } else { c })
        }).collect();
        plain(&raw.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    pub fn handle(&self, i: usize) -> String {
        let t = &self.tags[i];
        if let Some(id) = self.attr(i, "id").filter(|v| self.tags.iter().enumerate().filter(|(k, _)| self.attr(*k, "id") == Some(v)).count() == 1) {
            return format!("#{id}");
        }
        let words = self.words(i);
        let alone = |w: &str| self.speaking(w).as_slice() == [i];
        if !words.is_empty() && !words.contains('"') && words.chars().count() <= 60 && alone(&words) {
            return format!("\"{words}\"");
        }
        if let Some(c) = self.attr(i, "class").and_then(|c| c.split_whitespace().next()) {
            let all = self.find(&format!(".{c}"));
            if all.len() == 1 {
                return format!(".{c}");
            }
            if let Some(k) = all.iter().position(|x| *x == i).filter(|_| all.len() < 40) {
                return format!(".{c}[{}]", k + 1);
            }
        }
        let same: Vec<usize> = (0..self.tags.len()).filter(|k| self.tags[*k].name == t.name).collect();
        match same.iter().position(|k| *k == i) {
            Some(_) if same.len() == 1 => t.name.clone(),
            Some(k) => format!("{}[{}]", t.name, k + 1),
            None => t.name.clone(),
        }
    }

    fn speaking(&self, said: &str) -> Vec<usize> {
        let flat = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let want = flat(said);
        let bare = |i: &usize| !FREE.contains(&self.tags[*i].name.as_str()) && !matches!(self.tags[*i].name.as_str(), "film" | "scene" | "world" | "svg" | "repeat");
        let all: Vec<usize> = (0..self.tags.len()).filter(bare).filter(|i| self.tags[*i].end > self.tags[*i].open.end).collect();
        for full in [true, false] {
            let hit: Vec<usize> = all.iter().copied().filter(|i| { let w = flat(&self.words(*i)); if full { w == want } else { w.contains(&want) } }).collect();
            let inner: Vec<usize> = hit.iter().copied().filter(|i| !hit.iter().any(|k| self.above(*k).any(|u| u == *i))).collect();
            let outer: Vec<usize> = inner.iter().map(|i| self.above(*i).take_while(|u| hit.contains(u) && full).last().unwrap_or(*i)).collect();
            if !outer.is_empty() {
                return outer;
            }
        }
        vec![]
    }

    pub fn find(&self, who: &str) -> Vec<usize> {
        let who = who.trim();
        if let Some(said) = who.strip_prefix(['"', '\'']) {
            return self.speaking(said.trim_end_matches(['"', '\'']));
        }
        if let Some(n) = who.strip_prefix("line ").and_then(|n| n.trim().parse::<usize>().ok()) {
            let on: Vec<usize> = (0..self.tags.len()).filter(|i| self.tags[*i].file == 0 && line(&self.files[0].1, self.tags[*i].open.start) == n && !FREE.contains(&self.tags[*i].name.as_str())).collect();
            return on.into_iter().take(1).collect();
        }
        let (name, nth) = who.strip_suffix(']').and_then(|w| w.rsplit_once('[')).and_then(|(w, n)| Some((w, n.parse::<usize>().ok()?))).map_or((who, None), |(w, n)| (w, Some(n)));
        let mut all: Vec<usize> = match Selector::parse(&css::icons(name)) {
            Ok(s) => (0..self.tags.len()).filter(|i| self.element(*i).is_some_and(|e| s.matches(&e)) || (self.tags[*i].name == name && name == "film")).collect(),
            Err(_) => vec![],
        };
        if all.is_empty() {
            let bare = name.trim_start_matches('#');
            all = (0..self.tags.len()).filter(|i| self.tags[*i].name == "scene" && self.attr(*i, "id") == Some(bare)).collect();
            if let Some(n) = bare.strip_prefix("scene").and_then(|n| n.parse::<usize>().ok()).filter(|_| all.is_empty()) {
                all = (0..self.tags.len()).filter(|i| self.tags[*i].name == "scene").skip(n.saturating_sub(1)).take(1).collect();
            }
        }
        match nth {
            Some(n) => all.into_iter().skip(n.max(1) - 1).take(1).collect(),
            None => all,
        }
    }

    pub fn known(&self) -> String {
        let mut out: Vec<String> = vec![];
        for i in 0..self.tags.len() {
            if let Some(id) = self.attr(i, "id") {
                out.push(format!("#{id}"));
            }
        }
        for i in 0..self.tags.len() {
            if let Some(c) = self.attr(i, "class").and_then(|c| c.split_whitespace().next()) {
                let c = format!(".{c}");
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        out.truncate(24);
        if out.is_empty() { "nothing has an id: give the words in quotes, or line 12".into() } else { out.join(", ") }
    }

    pub fn solid(&self, i: usize) -> bool {
        INSIDE.contains(&self.tags[i].name.as_str()) && self.within(i, "world") || self.tags[i].name == "world"
    }

    pub fn put_attr(&self, i: usize, name: &str, value: Option<&str>) -> Patch {
        let t = &self.tags[i];
        let text = &self.files[t.file].1;
        let safe = |v: &str| v.replace('"', "&quot;");
        match (t.attrs.iter().find(|a| a.name == name), value) {
            (Some(a), Some(v)) if a.value.start > a.all.start + a.name.len() => {
                let bare = !matches!(text.as_bytes().get(a.value.start - 1), Some(b'"' | b'\''));
                Patch { file: t.file, at: a.value.clone(), text: if bare { format!("\"{}\"", safe(v)) } else if text.as_bytes()[a.value.start - 1] == b'\'' { v.replace('\'', "&#39;") } else { safe(v) } }
            }
            (Some(a), Some(v)) => Patch { file: t.file, at: a.all.clone(), text: format!("{name}=\"{}\"", safe(v)) },
            (Some(a), None) => {
                let from = text[..a.all.start].trim_end().len();
                Patch { file: t.file, at: from..a.all.end, text: String::new() }
            }
            (None, v) => {
                let mut at = t.open.end - 1;
                if text[..at].ends_with('/') {
                    at -= 1;
                }
                at = text[..at].trim_end().len();
                Patch { file: t.file, at: at..at, text: v.map_or(String::new(), |v| format!(" {name}=\"{}\"", safe(v))) }
            }
        }
    }

    fn append(&self, file: usize, body: Range<usize>, add: &str) -> Patch {
        let text = &self.files[file].1;
        let end = body.start + text[body.clone()].trim_end().len();
        let gap = if end == body.start { "" } else if text[..end].ends_with(';') { " " } else { "; " };
        let lead = if end == body.start && text[body.clone()].starts_with(char::is_whitespace) { " " } else { "" };
        Patch { file, at: end..end, text: format!("{gap}{lead}{add}") }
    }

    pub fn put_inline(&self, i: usize, name: &str, value: &str) -> Patch {
        let t = &self.tags[i];
        let value = value.replace('"', "'");
        if let Some(d) = self.inline(i).into_iter().rfind(|d| d.name == name) {
            return Patch { file: t.file, at: d.value, text: value };
        }
        match t.attrs.iter().find(|a| a.name == "style" && a.value.start > a.all.start + 5) {
            Some(a) => self.append(t.file, a.value.clone(), &format!("{name}: {value}")),
            None => self.put_attr(i, "style", Some(&format!("{name}: {value}"))),
        }
    }

    pub fn stops(&self, frames: &str, name: &str) -> Vec<(usize, Range<usize>, f64)> {
        let Some(r) = self.frames.iter().rfind(|r| r.head.split_whitespace().nth(1) == Some(frames)) else { return vec![] };
        let text = self.text(r.file, r.body.clone());
        let mut out = vec![];
        for (open, _) in text.match_indices('{') {
            let end = text[open..].find('}').map_or(text.len(), |k| open + k);
            for d in decls(text, open + 1..end).into_iter().filter(|d| d.name == name) {
                if let Ok(v) = text[d.value.clone()].trim().parse::<f64>() {
                    out.push((r.file, r.body.start + d.value.start..r.body.start + d.value.end, v));
                }
            }
        }
        out
    }

    pub fn put_rule(&self, rule: usize, name: &str, value: &str) -> Patch {
        let r = &self.rules[rule];
        match r.decls.iter().rfind(|d| d.name == name) {
            Some(d) => Patch { file: r.file, at: d.value.clone(), text: value.into() },
            None => self.append(r.file, r.body.clone(), &format!("{name}: {value}")),
        }
    }

    pub fn put(&self, i: usize, name: &str, value: &str) -> Patch {
        match self.own(i, &[name]).map(|o| o.kind) {
            Some(Kind::Rule(k)) if self.hits(k).len() == 1 => self.put_rule(k, name, value),
            _ => self.put_inline(i, name, value),
        }
    }

    pub fn with(&self, patches: &[Patch]) -> Files {
        let mut out = self.files.clone();
        let mut all: Vec<&Patch> = patches.iter().collect();
        all.sort_by(|a, b| (b.file, b.at.start, b.at.end).cmp(&(a.file, a.at.start, a.at.end)));
        for p in all {
            out[p.file].1.replace_range(p.at.clone(), &p.text);
        }
        out
    }

    pub fn trace(&self, film: &Film, path: &Path, size: Option<(u32, u32)>) -> Trace {
        let _ = film;
        let make = |light: bool| crate::clear::quick(|| crate::attempt::build(&self.marked(true, light), path, size));
        let mut made = make(false);
        if made.is_err() {
            crate::film::ORIGINS.with_borrow_mut(HashMap::clear);
            made = make(true);
        }
        let all = crate::film::ORIGINS.with_borrow_mut(std::mem::take);
        Trace(if made.is_ok() { all } else { HashMap::new() })
    }
}

pub struct Trace(HashMap<(usize, usize, usize), usize>);

const PLAIN: [&str; 28] = ["scene", "svg", "g", "text", "rect", "circle", "ellipse", "line", "path", "polyline", "polygon", "image", "h1", "h2", "h3", "h4", "p", "span", "div", "b", "strong", "em", "i", "li", "ul", "img", "small", "world"];

impl Trace {
    pub fn of(&self, film: &Film, (s, n): (usize, usize), piece: Option<usize>) -> Option<usize> {
        if let Some(t) = piece.and_then(|p| self.0.get(&(s, n, p))) {
            return Some(*t);
        }
        let node = film.scenes.get(s)?.nodes.get(n)?;
        std::iter::once(n).chain(node.parents.iter().rev().copied()).find_map(|k| self.0.get(&(s, k, usize::MAX - 1)).copied())
    }

    pub fn node(&self, tag: usize) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = self.0.iter().filter(|x| *x.1 == tag && x.0.2 == usize::MAX - 1).map(|x| (x.0.0, x.0.1)).collect();
        out.sort();
        out
    }
}

pub fn plain(v: &str) -> String {
    v.replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
