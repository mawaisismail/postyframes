use serde_json::{Map, Value};
use crate::figures::{self, Side};
use std::{cell::{Cell, RefCell}, collections::HashMap, path::Path};

#[derive(Clone, Debug)]
pub struct Fact {
    pub name: String,
    pub from: String,
    pub at: String,
    pub said: String,
    pub used: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub name: String,
    pub from: String,
    pub at: String,
    form: Option<String>,
    times: f64,
    round: Option<usize>,
    join: Option<String>,
    value: Option<String>,
}

thread_local! {
    pub static USED: RefCell<Vec<Fact>> = const { RefCell::new(Vec::new()) };
    static CELLS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static MADE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SIDE: Cell<Option<Side>> = const { Cell::new(None) };
    pub static SAID: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    pub static OLD: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

const KNOWN: &str = "name and value, or name, from, at, as, times, round and join";

pub fn files() -> Vec<Fact> {
    USED.with_borrow(|u| u.iter().filter(|f| !f.from.is_empty()).cloned().collect())
}

pub fn value(name: &str) -> Option<String> {
    USED.with_borrow_mut(|u| u.iter_mut().find(|f| f.name.eq_ignore_ascii_case(name)).map(|f| {
        f.used = true;
        f.said.clone()
    }))
}

pub fn asks(text: &str, name: &str) -> bool {
    text.split("{{").skip(1).any(|x| x.split(['|', '}']).next().is_some_and(|n| n.trim().eq_ignore_ascii_case(name)))
}

pub fn single(text: &str, name: &str) -> bool {
    let b = text.as_bytes();
    let want = name.as_bytes();
    (0..b.len()).filter(|i| b[*i] == b'{' && (*i == 0 || !matches!(b[i - 1], b'{' | b'$' | b'\\'))).any(|i| {
        let Some(j) = b[i + 1..].iter().position(|c| *c == b'}').map(|j| i + 1 + j) else { return false };
        b.get(j + 1) != Some(&b'}') && b[i + 1..j].trim_ascii().eq_ignore_ascii_case(want)
    })
}

pub fn wrong(root: scraper::ElementRef, given: &[(String, String)]) -> Vec<(String, String, bool)> {
    use scraper::ElementRef;
    let all: Vec<(String, bool, bool)> = USED.with_borrow(|u| u.iter().map(|f| (f.name.clone(), f.used, true)).collect::<Vec<_>>()).into_iter().chain(given.iter().map(|g| (g.0.clone(), true, false))).collect();
    if all.is_empty() {
        return vec![];
    }
    let code = |e: ElementRef| {
        let v = e.value();
        let sign = |s: &str| s.split(|c: char| !c.is_alphanumeric()).any(|w| ["code", "mono", "monospace", "terminal", "editor"].contains(&w.to_lowercase().as_str()));
        ["code", "pre", "kbd", "samp", "style", "script", "note", "title"].contains(&v.name()) || v.id().is_some_and(sign) || v.classes().any(sign) || v.attr("style").is_some_and(|s| s.to_lowercase().contains("mono"))
    };
    let mut out = vec![];
    for (name, used, source) in all {
        let own = root.descendants().filter_map(ElementRef::wrap).any(|e| e.value().name() == "let" && e.value().attr(&name.to_lowercase()).is_some());
        let mut hit = None;
        for n in root.descendants().filter(|_| !own) {
            let said = match (n.value().as_text(), ElementRef::wrap(n)) {
                (Some(t), _) => single(t, &name),
                (_, Some(e)) => ["label", "line"].iter().any(|k| e.value().attr(k).is_some_and(|v| single(v, &name))) || e.value().name() == "ending" && e.value().attr("name").is_some_and(|v| single(v, &name)),
                _ => false,
            };
            if said && !n.ancestors().filter_map(ElementRef::wrap).any(code) {
                hit = ElementRef::wrap(n).or_else(|| n.parent().and_then(ElementRef::wrap)).map(crate::film::bare);
                break;
            }
        }
        match hit {
            Some(place) => out.push((format!("{{{name}}} is shown as text, not as its value. Write it with two braces: {{{{{name}}}}}"), place, true)),
            None if source && !used => out.push((format!("<source name=\"{name}\"> is not used in this film. Write {{{{{name}}}}} where its value belongs, or take the source out"), "film".into(), false)),
            None => {}
        }
    }
    out
}

pub fn names() -> String {
    USED.with_borrow(|u| u.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", "))
}

pub fn cells(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let (mut q, mut has_comma, mut has_semi, mut has_tab) = (false, false, false, false);
    for c in first.chars() {
        match c {
            '"' => q = !q,
            ',' if !q => has_comma = true,
            ';' if !q => has_semi = true,
            '\t' if !q => has_tab = true,
            _ => {}
        }
    }
    let sep = if has_semi && !has_comma {
        ';'
    } else if has_tab && !has_comma && !has_semi {
        '\t'
    } else {
        ','
    };
    let mut lines: Vec<Vec<String>> = vec![];
    let (mut cell, mut line, mut quoted) = (String::new(), vec![], false);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => line.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                line.push(std::mem::take(&mut cell));
                lines.push(std::mem::take(&mut line));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !line.is_empty() {
        line.push(cell);
        lines.push(line);
    }
    lines.retain(|l| l.iter().any(|c| !c.trim().is_empty()));
    lines
}

fn list(all: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = all.collect();
    let more = all.len().saturating_sub(16);
    format!("{}{}", all[..all.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() })
}

fn open(dir: &Path, from: &str) -> Result<(Value, Option<Vec<String>>), String> {
    if from.contains("://") {
        return Err(format!("\"{from}\" is on the web. A film reads only files beside it, so it always says the same. Save the data as a file and name that"));
    }
    let end = from.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !["json", "csv"].contains(&end.as_str()) {
        return Err(format!("\"{from}\" must be a .json or a .csv file"));
    }
    let text = String::from_utf8(crate::film::fetch(dir, from).map_err(|m| {
        let mut near: Vec<String> = std::fs::read_dir(dir.join(from).parent().unwrap_or(dir)).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().to_string()).filter(|n| !n.ends_with(".said.json") && (n.ends_with(".json") || n.ends_with(".csv"))).collect();
        near.sort();
        if near.is_empty() || !m.contains("not found") { m } else { format!("{m}. In that folder: {}", list(near.into_iter())) }
    })?).map_err(|_| format!("\"{from}\" is not UTF-8 text"))?;
    if end == "json" {
        return Ok((serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{from} is not valid JSON: {e}"))?, None));
    }
    let all = cells(&text);
    let head: Vec<String> = all.first().ok_or(format!("{from} is empty. The first line names the columns"))?.iter().map(|c| c.trim().to_string()).collect();
    if let Some(twice) = head.iter().enumerate().find(|(i, h)| !h.is_empty() && head[..*i].contains(h)) {
        return Err(format!("{from} has two columns called \"{}\"", twice.1));
    }
    let rows = all[1..].iter().map(|r| Value::Object(head.iter().zip(r).map(|(k, v)| (k.clone(), Value::String(v.trim().to_string()))).collect::<Map<_, _>>())).collect();
    Ok((Value::Array(rows), Some(head)))
}

fn steps(at: &str) -> Vec<String> {
    let (mut out, mut now, mut deep) = (vec![], String::new(), false);
    for c in at.trim().chars() {
        match c {
            '[' => {
                if !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                }
                deep = true;
                now.push(c);
            }
            ']' => {
                now.push(c);
                out.push(std::mem::take(&mut now));
                deep = false;
            }
            '.' if !deep => {
                if !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                }
            }
            _ => now.push(c),
        }
    }
    if !now.is_empty() {
        out.push(now);
    }
    out
}

fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

struct Walk<'a> {
    from: &'a str,
    head: Option<&'a [String]>,
}

impl Walk<'_> {
    fn rows(&self, all: &[Value]) -> String {
        let key = |v: &Value| match self.head {
            Some(h) => h.first().and_then(|k| v.get(k)).map(plain),
            None => v.as_object().and_then(|o| o.get("name").or_else(|| o.get("id"))).map(plain),
        };
        let named: Vec<String> = all.iter().filter_map(key).collect();
        if named.is_empty() { format!("0 to {}", all.len().saturating_sub(1)) } else { list(named.into_iter()) }
    }

    fn go(&self, v: &Value, way: &[String], been: &str) -> Result<Vec<Value>, String> {
        let from = self.from;
        let spot = if been.is_empty() { from.to_string() } else { format!("{from} at {been}") };
        let Some(step) = way.first() else { return Ok(vec![v.clone()]) };
        let next = |v: &Value, used: usize| self.go(v, &way[used..], &format!("{been}{}{}", if been.is_empty() || step.starts_with('[') { "" } else { "." }, way[..used].join(".")));
        match v {
            Value::Object(o) => {
                for n in (1..=way.len()).rev() {
                    if let Some(v) = o.get(&way[..n].join(".")) {
                        return next(v, n);
                    }
                }
                if step == "*" {
                    return Ok(o.values().map(|v| next(v, 1)).collect::<Result<Vec<_>, _>>()?.concat());
                }
                Err(format!("{spot} has no \"{step}\". It has: {}", match self.head {
                    Some(h) => list(h.iter().cloned()),
                    None => list(o.keys().cloned()),
                }))
            }
            Value::Array(all) => {
                let one = |found: Vec<&Value>, what: String| match found.len() {
                    1 => next(found[0], 1),
                    0 => Err(format!("{spot} has no {what}. It has: {}", self.rows(all))),
                    n => Err(format!("{spot} has {n} rows for {what}. Say which one with one more column, like at=\"[plan=Pro,region=EU].price\"")),
                };
                if let Some(asked) = step.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    if let Ok(n) = asked.trim().parse::<usize>() {
                        return all.get(n).map_or_else(|| Err(format!("{spot} has {} entries, 0 to {}, so there is no [{n}]", all.len(), all.len().saturating_sub(1))), |v| next(v, 1));
                    }
                    let mut want = vec![];
                    for w in asked.split(',') {
                        let (k, x) = w.split_once('=').ok_or(format!("[{asked}] is not understood. Write at=\"[name=Pro].price\" or [0]"))?;
                        let (k, x) = (k.trim(), x.trim().trim_matches(['\'', '"']));
                        if !all.iter().any(|v| v.get(k).is_some()) {
                            let has = self.head.map_or_else(|| all.first().and_then(Value::as_object).map_or(String::new(), |o| list(o.keys().cloned())), |h| list(h.iter().cloned()));
                            return Err(format!("{spot} has no \"{k}\". It has: {has}"));
                        }
                        want.push((k, x));
                    }
                    let found = all.iter().filter(|v| want.iter().all(|(k, x)| v.get(*k).is_some_and(|v| plain(v) == *x))).collect();
                    return one(found, format!("row with {}", asked.trim()));
                }
                match step.as_str() {
                    "*" => return Ok(all.iter().map(|v| next(v, 1)).collect::<Result<Vec<_>, _>>()?.concat()),
                    "first" | "last" => {
                        let v = if step == "first" { all.first() } else { all.last() };
                        return next(v.ok_or(format!("{spot} is an empty list"))?, 1);
                    }
                    _ => {}
                }
                if let Some(v) = step.parse::<usize>().ok().filter(|_| self.head.is_none()).and_then(|n| all.get(n)) {
                    return next(v, 1);
                }
                if let Some(h) = self.head {
                    if h.contains(step) && all.len() == 1 {
                        return self.go(&all[0], way, been);
                    }
                    let found: Vec<&Value> = all.iter().filter(|v| h.first().and_then(|k| v.get(k)).is_some_and(|v| plain(v) == *step)).collect();
                    if found.is_empty() && h.contains(step) {
                        return Err(format!("{from} has {} rows, so \"{step}\" alone does not say which. Name the row by its first column: at=\"{}.{step}\", or *.{step} for all, or last.{step}", all.len(), all.first().and_then(|v| v.get(&h[0])).map_or("Pro".into(), plain)));
                    }
                    return one(found, format!("row \"{step}\""));
                }
                Err(format!("{spot} is a list, so \"{step}\" does not say which entry. It has: {}. Write [name=Pro], a number from 0, first, last, or * for all", self.rows(all)))
            }
            _ => Err(format!("{spot} is {v}, there is no \"{step}\" inside it")),
        }
    }
}

pub fn amount(raw: &str) -> Option<f64> {
    let t = raw.trim();
    let plain: String = t.chars().filter(|c| *c != ',').collect();
    if let Some(f) = figures::read(t.trim_start_matches('-'), None).filter(|f| f.side == Side::Comma && f.group == Some('.') && f.from == 0 && f.to == t.trim_start_matches('-').len()) {
        return Some(if t.starts_with('-') { -f.value } else { f.value });
    }
    if t.contains(',') {
        let whole = t.trim_start_matches('-').split('.').next().unwrap_or("");
        if whole.split(',').enumerate().any(|(i, g)| if i == 0 { g.is_empty() || g.len() > 3 } else { g.len() != 3 }) {
            return None;
        }
    }
    plain.parse::<f64>().ok().filter(|v| v.is_finite() && plain.chars().any(|c| c.is_ascii_digit()))
}

fn exact(v: f64) -> String {
    let s = format!("{v:.9}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn written(raw: &str, form: &str, times: f64, round: Option<usize>) -> Result<String, String> {
    let a = form.find('0').ok_or(format!("as=\"{form}\" needs a 0 where the number goes, like as=\"$0\", as=\"$0,000.00\" or as=\"0%\""))?;
    let body: String = form[a..].chars().take_while(|c| matches!(c, '0' | ',' | '.')).collect();
    let body = body.trim_end_matches(['.', ',']);
    if body == "0.000" || body.split_once(',').is_some_and(|b| b.0.contains('.') && !b.1.contains(['.', ','])) {
        let v = amount(raw).unwrap_or(0.0) * times;
        let large = v.fract() == 0.0 && v.abs() >= 1000.0;
        if body != "0.000" || large && SIDE.get() == Some(Side::Comma) {
            let swap = |s: &str| s.chars().map(|c| match c { '.' => ',', ',' => '.', c => c }).collect::<String>();
            let shown = written(raw, &swap(body), times, round)?;
            MADE.with_borrow_mut(|m| m.push(swap(shown.trim_start_matches('-'))));
            return Ok(format!("{}{}{}{}", if shown.starts_with('-') { "-" } else { "" }, &form[..a], swap(shown.trim_start_matches('-')), &form[a + body.len()..]));
        }
        if large {
            let whole = crate::film::number(v, 0, true);
            SAID.with_borrow_mut(|s| s.push(("source".into(), format!("as=\"{form}\" writes three digits after the point, so {raw} is written {v:.3}. For {whole} write as=\"{}\". For {} put lang=\"de\" on <film>, or the language of the film", form.replacen("0.000", "0,000", 1), whole.replace(',', ".")))));
        }
    }
    let v = amount(raw).ok_or(format!("is \"{raw}\", which is not a number, so as=\"{form}\" can't write it"))? * times;
    let digits = body.split_once('.').map(|b| b.1.len()).or(round);
    let shown = digits.map_or_else(|| exact(v), |d| format!("{v:.d$}"));
    let minus = shown.starts_with('-') && shown.chars().any(|c| c.is_ascii_digit() && c != '0');
    let shown = shown.trim_start_matches('-');
    let (whole, rest) = shown.split_once('.').map_or((shown, String::new()), |(w, r)| (w, format!(".{r}")));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if body.contains(',') && i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    Ok(format!("{}{}{out}{rest}{}", if minus { "-" } else { "" }, &form[..a], &form[a + body.len()..]))
}

pub fn made(text: &str) -> bool {
    MADE.with_borrow(|m| m.iter().any(|x| x == text))
}

pub fn whence(text: &str) -> Option<String> {
    CELLS.with_borrow(|c| c.iter().find(|c| c.0 == text).map(|c| c.1.clone()))
}

impl Asked {
    fn cells(&self, key: &str, all: &[&Value], shaped: bool) {
        let texts: Vec<&str> = all.iter().filter_map(|v| v.as_str()).collect();
        let name = format!("\"{key}\" in {}", self.from);
        if !(shaped || self.times != 1.0 || self.round.is_some()) {
            return CELLS.with_borrow_mut(|c| c.extend(texts.iter().map(|t| (t.trim().to_string(), name.clone()))));
        }
        if let Some(m) = figures::unclear(&texts, figures::told(&texts, None)).filter(|_| SIDE.get() != Some(Side::Point)) {
            SAID.with_borrow_mut(|s| s.push(("source".into(), format!("{name}: {}", m.split(", or lang=").next().unwrap_or(&m)))));
        }
    }

    fn field(&self, v: &Value, spot: &str, form: Option<&str>) -> Result<String, String> {
        match v {
            Value::Null => Err(format!("{spot} is empty (null)")),
            Value::Object(o) => Err(format!("{spot} is a group, not one value. It has: {}", list(o.keys().cloned()))),
            Value::Array(_) => Err(format!("{spot} is a list, not one value. Write {}.* for all of them", self.at)),
            v => {
                let raw = plain(v);
                if raw.trim().is_empty() {
                    return Err(format!("{spot} is empty"));
                }
                match form {
                    Some(f) => written(&raw, f, self.times, self.round).map_err(|m| if m.starts_with("is ") { format!("{spot} {m}") } else { m }),
                    None if self.times != 1.0 || self.round.is_some() => written(&raw, "0", self.times, self.round).map_err(|m| format!("{spot} {m}")),
                    None => Ok(raw),
                }
            }
        }
    }

    pub fn read(&self, dir: &Path) -> Result<String, String> {
        if let Some(v) = &self.value {
            return Ok(v.clone());
        }
        let (data, head) = open(dir, &self.from)?;
        let walk = Walk { from: &self.from, head: head.as_deref() };
        let mut found = walk.go(&data, &steps(&self.at), "")?;
        let spot = format!("{} at {}", self.from, self.at);
        if let [Value::Array(all)] = &found[..]
            && !all.is_empty() && self.at.trim_end().ends_with(|c: char| c != '*')
            && all.iter().all(|v| !v.is_array())
            && (self.form.as_ref().is_some_and(|f| f.contains('{')) || all.iter().all(|v| !v.is_object()))
        {
            found = all.clone();
        }
        if found.is_empty() {
            return Err(format!("{spot} is an empty list"));
        }
        let Some(form) = self.form.as_deref().filter(|f| f.contains('{')) else {
            self.cells(self.at.rsplit('.').next().unwrap_or(&self.at), &found.iter().collect::<Vec<_>>(), self.form.is_some());
            let all: Vec<String> = found.iter().map(|v| self.field(v, &spot, self.form.as_deref())).collect::<Result<_, _>>()?;
            return Ok(all.join(self.join.as_deref().unwrap_or(", ")));
        };
        let mut out = vec![];
        let mut columns: Vec<(&str, bool, Vec<Value>)> = vec![];
        for v in &found {
            let (mut said, mut rest) = (String::new(), form);
            while let Some(i) = rest.find('{') {
                let j = rest[i..].find('}').map(|j| i + j).ok_or(format!("as=\"{form}\" has a {{ without its }}"))?;
                let (key, shape) = rest[i + 1..j].split_once(':').map_or((rest[i + 1..j].trim(), None), |(k, f)| (k.trim(), Some(f)));
                let here = Walk { from: &self.from, head: head.as_deref() }.go(v, &steps(key), &self.at)?;
                match columns.iter_mut().find(|c| c.0 == key && c.1 == shape.is_some()) {
                    Some(c) => c.2.extend(here.first().cloned()),
                    None => columns.push((key, shape.is_some(), here.first().cloned().into_iter().collect())),
                }
                said += &rest[..i];
                said += &self.field(here.first().unwrap_or(&Value::Null), &format!("{spot}, {key}"), shape)?;
                rest = &rest[j + 1..];
            }
            out.push(said + rest);
        }
        columns.iter().for_each(|(key, shaped, all)| self.cells(key, &all.iter().collect::<Vec<_>>(), *shaped));
        Ok(out.join(self.join.as_deref().unwrap_or(" | ")))
    }
}

fn unsafe_free(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn asked(tag: &str) -> Result<Asked, String> {
    let a = crate::parts::attrs(tag);
    let show = format!("<source{}>", tag.trim_end().trim_end_matches('/').trim_end());
    if let Some(k) = a.keys().find(|k| !["name", "value", "from", "at", "as", "times", "round", "join", "/"].contains(k)) {
        return Err(format!("{show}: \"{k}\" is not known. <source> takes {KNOWN}"));
    }
    let get = |k: &str| a.get(k).map(|v| unsafe_free(v)).filter(|v| !v.is_empty());
    let need = |k: &str| get(k).ok_or(format!("{show} needs {k}. Like: <source name=\"price\" from=\"prices.json\" at=\"pro.monthly\" as=\"$0\"/>"));
    let name = need("name")?;
    if name.len() > 40 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("{show}: a name has letters, digits, - and _, and starts with a letter"));
    }
    if let Some(v) = a.get("value") {
        if let Some(k) = ["from", "at", "as", "times", "round", "join"].iter().find(|k| a.contains_key(**k)) {
            return Err(format!("{show} has value and {k}. A value stands as it is written; {k} belongs to a value from a file. Take one of them out"));
        }
        return Ok(Asked { name, value: Some(unsafe_free(v)), ..Default::default() });
    }
    if a.get("from").is_none() && a.get("at").is_none() {
        return Err(format!("{show} needs a value: <source name=\"{name}\" value=\"…\"/>, or from and at when it stands in a file: <source name=\"{name}\" from=\"prices.json\" at=\"pro.monthly\"/>"));
    }
    let times = get("times").map_or(Ok(1.0), |v| v.parse::<f64>().map_err(|_| format!("{name}: times=\"{v}\" is not a number")))?;
    let round = get("round").map(|v| v.parse::<usize>().ok().filter(|n| *n <= 6).ok_or(format!("{name}: round=\"{v}\" must be how many digits stay after the point, 0 to 6"))).transpose()?;
    Ok(Asked { from: need("from")?, at: need("at")?, name, form: get("as"), times, round, join: a.get("join").map(|v| unsafe_free(v)), value: None })
}

pub fn split(src: &str) -> (String, Vec<Result<Asked, String>>) {
    let (mut out, mut rest, mut found) = (String::with_capacity(src.len()), src, vec![]);
    loop {
        let (note, tag) = (rest.find("<!--"), rest.find("<source"));
        let Some(i) = tag else { break };
        if let Some(n) = note.filter(|n| *n < i) {
            let end = rest[n..].find("-->").map_or(rest.len(), |e| n + e + 3);
            out += &rest[..end];
            rest = &rest[end..];
            continue;
        }
        let mut quote = None;
        let end = rest[i..].char_indices().find(|(_, c)| {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(*c),
                (Some(q), c) if q == *c => quote = None,
                _ => {}
            }
            *c == '>' && quote.is_none()
        });
        let Some(end) = end.map(|e| i + e.0) else {
            found.push(Err("a <source …> is not closed. Write <source name=\"price\" from=\"prices.json\" at=\"pro.monthly\"/>".into()));
            break;
        };
        let tag = &rest[i + 7..end];
        if tag.contains("src=") && !tag.contains("from=") && !tag.contains("name=") {
            out += &rest[..end + 1];
            rest = &rest[end + 1..];
            continue;
        }
        let one = asked(tag);
        if let Ok(a) = &one
            && found.iter().any(|f: &Result<Asked, String>| f.as_ref().is_ok_and(|b| b.name.eq_ignore_ascii_case(&a.name)))
        {
            found.push(Err(format!("two <source> are called \"{}\"", a.name)));
        }
        found.push(one);
        out += &rest[..i];
        out.extend(rest[i..=end].chars().filter(|c| *c == '\n'));
        rest = &rest[end + 1..];
        rest = rest.strip_prefix("</source>").unwrap_or(rest);
    }
    (out + rest, found)
}

fn put(text: &str, all: &[(String, String, bool)], deep: u8) -> Result<String, String> {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find("{{") {
        let Some(j) = rest[i..].find("}}").map(|j| i + j) else { break };
        let (name, or) = rest[i + 2..j].split_once('|').map_or((rest[i + 2..j].trim(), None), |(n, d)| (n.trim(), Some(d.trim())));
        let found = all.iter().find(|a| a.0.eq_ignore_ascii_case(name));
        if found.is_some_and(|a| a.2) {
            return Err(format!("{{{{{name}}}}} stands in a file itself. A source takes only a name whose value is written in the film: <source name=\"{name}\" value=\"…\"/>"));
        }
        let said = found.map(|a| a.1.as_str()).or(or).ok_or(format!("there is no value for {{{{{name}}}}}. Write it once: <source name=\"{name}\" value=\"…\"/>, or give `--set {name}=value`"))?;
        out += &rest[..i];
        out += &if deep < 3 && said.contains("{{") { put(said, all, deep + 1)? } else { said.to_string() };
        rest = &rest[j + 2..];
    }
    Ok(out + rest)
}

pub fn named(found: Vec<Result<Asked, String>>, given: &[(String, String)]) -> Vec<Result<Asked, String>> {
    let own = found.iter().flatten().map(|a| (a.name.clone(), a.value.clone().unwrap_or_default(), a.value.is_none()));
    let all: Vec<(String, String, bool)> = given.iter().rev().filter(|g| !g.1.trim().is_empty()).map(|g| (g.0.clone(), g.1.clone(), false)).chain(own).collect();
    let fill = |mut a: Asked| -> Result<Asked, String> {
        if a.value.is_some() {
            return Ok(a);
        }
        let put = |v: &str| put(v, &all, 0).map_err(|m| format!("source {}: {m}", a.name));
        let (from, at, form) = (put(&a.from)?, put(&a.at)?, a.form.as_deref().map(put).transpose()?);
        (a.from, a.at, a.form) = (from, at, form);
        Ok(a)
    };
    found.into_iter().map(|f| f.and_then(fill)).collect()
}

pub fn begin(src: &str, path: &Path, given: &[(String, String)]) -> Result<String, String> {
    USED.with_borrow_mut(Vec::clear);
    SAID.with_borrow_mut(Vec::clear);
    CELLS.with_borrow_mut(Vec::clear);
    MADE.with_borrow_mut(Vec::clear);
    if !src.contains("<source") {
        return Ok(src.to_string());
    }
    let whole = crate::film::joined(src, path)?;
    SIDE.set(crate::lang::NOW.with_borrow(|l| l.as_deref().map(figures::speaks)).unwrap_or_else(|| figures::of_film(&whole)));
    let (text, found) = split(&whole);
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let (mut used, mut bad) = (vec![], vec![]);
    let asked: Vec<String> = found.iter().flatten().flat_map(|a| [a.from.clone(), a.at.clone(), a.form.clone().unwrap_or_default()]).filter(|t| t.contains("{{")).collect();
    for f in named(found, given) {
        let a = match f {
            Ok(a) => a,
            Err(m) => {
                bad.push(m);
                continue;
            }
        };
        if given.iter().any(|g| g.0.eq_ignore_ascii_case(&a.name) && !g.1.trim().is_empty()) {
            continue;
        }
        let old = OLD.with_borrow(|o| o.get(&a.name).cloned()).filter(|_| a.value.is_none());
        match old.map_or_else(|| a.read(dir), Ok) {
            Ok(said) => used.push(Fact { used: asked.iter().any(|t| asks(t, &a.name)), name: a.name, from: a.from, at: a.at, said }),
            Err(m) => bad.push(format!("source {}: {m}", a.name)),
        }
    }
    if !bad.is_empty() {
        return Err(bad.join("\n"));
    }
    USED.set(used);
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_asked() {
        for (raw, form, want) in [("12", "$0", "$12"), ("12.5", "$0", "$12.5"), ("12.5", "$0.00", "$12.50"), ("9100", "0,000 users", "9,100 users"), ("1234567.891", "0,000.0", "1,234,567.9"), ("-5", "$0", "-$5"), ("1,299", "€0", "€1299"), ("-0.001", "0.0", "0.0")] {
            assert_eq!(written(raw, form, 1.0, None).unwrap(), want);
        }
        assert_eq!(written("0.42", "0%", 100.0, None).unwrap(), "42%");
        assert_eq!(written("9.6", "0", 1.0, Some(0)).unwrap(), "10");
        assert!(written("soon", "$0", 1.0, None).is_err() && written("1,2", "0", 1.0, None).is_err());
    }

    #[test]
    fn a_source_in_a_note_is_left_alone() {
        let (text, found) = split("<film><!-- <source name=\"a\" from=\"a.json\" at=\"b\"/> --><source name=\"p\"\n from=\"x.json\" at=\"a\" as=\"0 > 1\"/><p>{{p}}</p>");
        assert_eq!((found.len(), found[0].as_ref().unwrap().name.as_str()), (1, "p"));
        assert!(text.contains("<!-- <source") && text.contains("-->\n<p>"), "{text}");
    }
}
