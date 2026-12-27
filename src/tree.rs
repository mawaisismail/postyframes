use std::{collections::BTreeMap, ops::Range};

pub struct Tag {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub open: Range<usize>,
    pub all: Range<usize>,
    pub up: Option<usize>,
    pub said: String,
}

pub struct Rule {
    pub selector: String,
    pub body: String,
    pub all: Range<usize>,
}

pub struct Tree {
    pub tags: Vec<Tag>,
    pub rules: Vec<Rule>,
}

pub type Facts = BTreeMap<String, String>;

const PLACED: [&str; 45] = [
    "top", "left", "right", "bottom", "inset", "width", "height", "min-width", "max-width", "min-height", "max-height", "margin", "padding", "gap", "font-size", "fit", "line-height", "text-align", "at", "until", "animation", "motion", "pos", "turn", "scale", "size", "x", "y", "cx", "cy", "r", "rx", "ry", "x1", "y1", "x2", "y2", "d", "points", "transform", "translate", "rotate", "path", "time", "opacity",
];

pub fn placed(name: &str) -> bool {
    PLACED.contains(&name) || name.starts_with("margin-") || name.starts_with("padding-")
}

pub fn bare(name: &str) -> &str {
    let name = name.split(" \"").next().unwrap_or(name);
    name.split(" (line ").next().unwrap_or(name)
}

pub fn unlined(name: &str) -> String {
    match name.split_once(" (line ").and_then(|(a, b)| b.split_once(')').map(|(_, c)| (a, c))) {
        Some((a, c)) => format!("{a}{c}"),
        None => name.to_string(),
    }
}

pub fn plain(v: &str) -> String {
    v.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn neat(v: &str) -> String {
    let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
    v.split(' ').map(|w| w.parse::<f64>().map_or(w.to_lowercase(), |n| format!("{n}"))).collect::<Vec<_>>().join(" ")
}

pub fn attrs(s: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = s;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let end = rest.find(|c: char| c.is_whitespace() || c == '=' || c == '/').unwrap_or(rest.len());
        if end == 0 {
            match rest.chars().next() {
                Some(c) => rest = &rest[c.len_utf8()..],
                None => return out,
            }
            continue;
        }
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let Some(after) = rest.strip_prefix('=').map(str::trim_start) else {
            out.push((name, String::new()));
            continue;
        };
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (value, used) = match quote {
            Some(q) => after[1..].find(q).map_or((&after[1..], after.len()), |e| (&after[1..=e], e + 2)),
            None => {
                let e = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..e], e)
            }
        };
        out.push((name, plain(value)));
        rest = &after[used..];
    }
}

fn rules(css: &str, base: usize, out: &mut Vec<Rule>) {
    let mut at = 0;
    while let Some(i) = css[at..].find('{').map(|i| at + i) {
        let mut deep = 0;
        let Some(end) = css[i..].char_indices().find(|(_, c)| {
            deep += i32::from(*c == '{') - i32::from(*c == '}');
            deep == 0
        }).map(|e| i + e.0) else { return };
        let mut head = &css[at..i];
        while let Some(c) = head.find("*/") {
            head = &head[c + 2..];
        }
        let head = head.trim_start();
        let from = i - head.len();
        if head.starts_with("@media") {
            rules(&css[i + 1..end], base + i + 1, out);
        }
        out.push(Rule { selector: head.trim().to_string(), body: css[i + 1..end].to_string(), all: base + from..base + end + 1 });
        at = end + 1;
    }
}

pub fn read(src: &str) -> Tree {
    let mut out = Tree { tags: vec![], rules: vec![] };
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
            if let Some(p) = stack.iter().rposition(|t| out.tags[*t].name == name) {
                for t in stack.drain(p..) {
                    out.tags[t].all.end = if out.tags[t].name == name { end } else { k };
                }
            }
            i = end;
            continue;
        }
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            i = k + 1;
            continue;
        }
        let Some(end) = crate::note::end_of_tag(src, k) else { break };
        let named = src[k + 1..end].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).map_or(end - 1, |e| k + 1 + e);
        let name = src[k + 1..named].to_ascii_lowercase();
        let single = src[..end - 1].ends_with('/') || matches!(name.as_str(), "img" | "br");
        if name == "p" && stack.last().is_some_and(|t| out.tags[*t].name == "p") {
            if let Some(t) = stack.pop() {
                out.tags[t].all.end = k;
            }
        }
        let me = out.tags.len();
        out.tags.push(Tag { attrs: attrs(&src[named..end - 1]), open: k..end, all: k..end, up: stack.last().copied(), name: name.clone(), said: String::new() });
        i = end;
        if single {
            continue;
        }
        if matches!(name.as_str(), "style" | "script") {
            let stop = src[end..].find(&format!("</{name}")).map_or(src.len(), |e| end + e);
            if name == "style" {
                rules(&src[end..stop], end, &mut out.rules);
            }
            i = src[stop..].find('>').map_or(src.len(), |e| stop + e + 1);
            out.tags[me].all.end = i;
            continue;
        }
        stack.push(me);
    }
    for t in stack {
        out.tags[t].all.end = src.len();
    }
    for t in out.tags.iter_mut().filter(|t| t.name == "skin") {
        let mut inside = false;
        let text: String = src[t.open.end..t.all.end].chars().filter_map(|c| {
            inside = c == '<' || inside && c != '>';
            (!inside).then_some(if c == '>' { ' ' } else { c })
        }).collect();
        t.said = plain(&text.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    out
}

impl Tag {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str())
    }

    fn is(&self, one: &str) -> bool {
        let one = one.split([':', '[']).next().unwrap_or(one);
        let (tag, mut rest) = one.split_at(one.find(['#', '.']).unwrap_or(one.len()));
        if one.is_empty() || !(tag.is_empty() || tag == "*" || tag == self.name) {
            return false;
        }
        while let Some(kind) = rest.chars().next() {
            let end = rest[1..].find(['#', '.']).map_or(rest.len(), |e| e + 1);
            let word = &rest[1..end];
            let fits = if kind == '#' { self.get("id") == Some(word) } else { self.get("class").is_some_and(|c| c.split_whitespace().any(|c| c == word)) };
            if !fits {
                return false;
            }
            rest = &rest[end..];
        }
        true
    }
}

fn decls(body: &str) -> Vec<(String, String)> {
    crate::css::split_top(body, ';').iter().filter_map(|d| d.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), neat(v))).filter(|d| !d.0.is_empty()).collect()
}

impl Tree {
    pub fn find(&self, who: &str) -> Vec<usize> {
        let who = bare(who);
        (0..self.tags.len()).filter(|i| self.tags[*i].name != "note" && if who.starts_with(['#', '.']) { self.tags[*i].is(who) } else { self.tags[*i].name == "scene" && self.tags[*i].get("id") == Some(who) }).collect()
    }

    pub fn scene(&self, who: &str) -> Option<usize> {
        let who = who.trim_start_matches('#');
        self.tags.iter().position(|t| t.name == "scene" && t.get("id") == Some(who))
    }

    pub fn under(&self, i: usize, top: usize) -> bool {
        let mut at = self.tags[i].up;
        while let Some(k) = at {
            if k == top {
                return true;
            }
            at = self.tags[k].up;
        }
        false
    }

    pub fn above(&self, i: usize) -> Vec<usize> {
        let (mut out, mut at) = (vec![], self.tags[i].up);
        while let Some(k) = at {
            out.push(k);
            at = self.tags[k].up;
        }
        out
    }

    pub fn inside(&self, i: usize) -> Vec<usize> {
        (i + 1..self.tags.len()).take_while(|k| self.tags[*k].open.start < self.tags[i].all.end).filter(|k| self.under(*k, i)).collect()
    }

    pub fn own(&self, i: usize) -> Facts {
        let t = &self.tags[i];
        let mut out = Facts::new();
        for r in self.rules.iter().filter(|r| !r.selector.starts_with('@')) {
            if r.selector.split(',').any(|s| s.split([' ', '>', '+', '~']).rfind(|x| !x.is_empty()).is_some_and(|x| t.is(x))) {
                out.extend(decls(&r.body));
            }
        }
        for (k, v) in t.attrs.iter().filter(|a| a.0 != "style" && a.0 != "id" && !a.0.starts_with("data-pf")) {
            out.insert(k.clone(), neat(v));
        }
        out.extend(decls(t.get("style").unwrap_or("")));
        out
    }
}

pub fn apart(a: &Facts, b: &Facts) -> Vec<(String, String, String)> {
    let mut keys: Vec<&String> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let get = |m: &Facts, k: &String| m.get(k).cloned().unwrap_or("none".into());
    keys.into_iter().filter(|k| a.get(*k) != b.get(*k)).map(|k| (k.clone(), get(a, k), get(b, k))).collect()
}

pub fn short(v: &str, most: usize) -> String {
    if v.chars().count() <= most { v.to_string() } else { v.chars().take(most - 1).collect::<String>().trim_end().to_string() + "…" }
}
