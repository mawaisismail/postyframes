use crate::vector::Attrs;
use std::{cell::RefCell, collections::HashMap, f64::consts::PI, sync::{Arc, OnceLock}};

pub type Heard = Arc<OnceLock<Vec<[f32; 4]>>>;

thread_local! {
    pub static HEARD: RefCell<Option<(f64, Heard)>> = const { RefCell::new(None) };
}

thread_local! {
    pub static CLOCK: std::cell::Cell<(f64, f64)> = const { std::cell::Cell::new((30.0, 0.0)) };
}

pub fn local(frame: &str) -> Option<f64> {
    let (fps, start) = CLOCK.get();
    match frame.strip_prefix('+') {
        Some(f) => f.parse::<f64>().ok().map(|f| f / fps),
        None => frame.parse::<f64>().ok().map(|f| f / fps - start),
    }
}

pub fn step<T>(all: &[(f64, T)], t: f64) -> Option<&T> {
    all.get(all.partition_point(|s| s.0 <= t + 1e-6).max(1) - 1).map(|s| &s.1)
}

pub fn steps(v: &str) -> Vec<(f64, Option<String>)> {
    v.split('|').filter_map(|s| {
        let (f, v) = s.split_once(' ')?;
        Some((local(f)?, (v != "~").then(|| v.replace("\\p", "|").replace("\\\\", "\\"))))
    }).collect()
}

pub fn tracked(v: &str) -> Option<&str> {
    v.strip_prefix("{@")?.strip_suffix('}')
}

const BANDS: [&str; 4] = ["loud", "bass", "mid", "high"];

#[derive(Clone, Debug)]
pub enum Expr {
    Num(f64),
    Time,
    Along,
    Slot(usize),
    Neg(Box<Expr>),
    Two(char, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(&'static str, Vec<Expr>),
    Heard(usize, Box<Expr>, f64, Heard),
}

#[derive(Clone, Copy, Debug)]
pub enum Name {
    Fixed(f64),
    Slot(usize),
}

pub type Names = HashMap<String, Name>;

pub struct Now<'a> {
    pub t: f64,
    pub u: f64,
    pub slots: &'a [f64],
}

const CALLS: [(&str, usize, usize); 25] = [
    ("sin", 1, 1), ("cos", 1, 1), ("tan", 1, 1), ("atan2", 2, 2), ("sqrt", 1, 1), ("abs", 1, 1), ("exp", 1, 1), ("floor", 1, 1), ("ceil", 1, 1), ("round", 1, 1),
    ("sign", 1, 1), ("min", 2, 9), ("max", 2, 9), ("pow", 2, 2), ("clamp", 3, 3), ("mix", 3, 3), ("ramp", 3, 3), ("line", 3, 3), ("hit", 3, 3), ("random", 1, 1), ("noise", 1, 2), ("loud", 1, 1), ("bass", 1, 1), ("mid", 1, 1), ("high", 1, 1),
];

fn soft(p: f64) -> f64 {
    p * p * (3.0 - 2.0 * p)
}

impl Expr {
    pub fn at(&self, n: &Now) -> f64 {
        match self {
            Expr::Num(x) => *x,
            Expr::Time => n.t,
            Expr::Along => n.u,
            Expr::Slot(i) => n.slots.get(*i).copied().unwrap_or(0.0),
            Expr::Neg(a) => -a.at(n),
            Expr::If(c, a, b) => if c.at(n) != 0.0 { a.at(n) } else { b.at(n) },
            Expr::Two(o, a, b) => {
                let (a, b) = (a.at(n), b.at(n));
                let yes = |v: bool| if v { 1.0 } else { 0.0 };
                match o {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => if b == 0.0 { 0.0 } else { a / b },
                    '%' => if b == 0.0 { 0.0 } else { a.rem_euclid(b) },
                    '^' => crate::exact::pow(a, b),
                    '<' => yes(a < b),
                    '>' => yes(a > b),
                    'l' => yes(a <= b),
                    'g' => yes(a >= b),
                    '&' => yes(a != 0.0 && b != 0.0),
                    '|' => yes(a != 0.0 || b != 0.0),
                    _ => yes(a == b),
                }
            }
            Expr::Heard(band, x, start, all) => all.get().map_or(0.0, |v| {
                let i = ((x.at(n) + start) * 100.0).round();
                if i < 0.0 { 0.0 } else { v.get(i as usize).map_or(0.0, |s| s[*band] as f64) }
            }),
            Expr::Call(f, a) => {
                let v = |i: usize| a.get(i).map_or(0.0, |x| x.at(n));
                let part = || ((v(0) - v(1)) / (v(2) - v(1)).max(1e-6)).clamp(0.0, 1.0);
                match *f {
                    "sin" => crate::exact::sin(v(0)),
                    "cos" => crate::exact::cos(v(0)),
                    "tan" => crate::exact::tan(v(0)),
                    "atan2" => crate::exact::atan2(v(0), v(1)),
                    "sqrt" => v(0).max(0.0).sqrt(),
                    "abs" => v(0).abs(),
                    "exp" => crate::exact::exp(v(0)),
                    "floor" => v(0).floor(),
                    "ceil" => v(0).ceil(),
                    "round" => v(0).round(),
                    "sign" => if v(0) > 0.0 { 1.0 } else if v(0) < 0.0 { -1.0 } else { 0.0 },
                    "min" => a.iter().map(|x| x.at(n)).fold(f64::INFINITY, f64::min),
                    "max" => a.iter().map(|x| x.at(n)).fold(f64::NEG_INFINITY, f64::max),
                    "pow" => crate::exact::pow(v(0), v(1)),
                    "clamp" => v(0).max(v(1)).min(v(2)),
                    "mix" => v(0) + (v(1) - v(0)) * v(2),
                    "ramp" => soft(part()),
                    "line" => part(),
                    "noise" => {
                        let x = v(0) + v(1) * 57.31;
                        let at = |i: f64| {
                            let r = crate::exact::sin(i * 127.1 + 311.7) * 43758.5453;
                            (r - r.floor()) * 2.0 - 1.0
                        };
                        let (i, f) = (x.floor(), x - x.floor());
                        let k = f * f * (3.0 - 2.0 * f);
                        at(i) + (at(i + 1.0) - at(i)) * k
                    }
                    "hit" => {
                        let p = part();
                        if p <= 0.0 || p >= 1.0 { p } else { 1.0 - crate::exact::exp(-6.0 * p) * crate::exact::cos(p * 14.0) }
                    }
                    _ => {
                        let x = crate::exact::sin(v(0) * 127.1 + 311.7) * 43758.5453;
                        x - x.floor()
                    }
                }
            }
        }
    }

    fn fixed(&self) -> bool {
        match self {
            Expr::Num(_) => true,
            Expr::Time | Expr::Along | Expr::Slot(_) => false,
            Expr::Neg(a) => a.fixed(),
            Expr::Two(_, a, b) => a.fixed() && b.fixed(),
            Expr::If(a, b, c) => a.fixed() && b.fixed() && c.fixed(),
            Expr::Call(_, a) => a.iter().all(Expr::fixed),
            Expr::Heard(..) => false,
        }
    }
}

struct Reader<'a> {
    s: Vec<char>,
    i: usize,
    deep: usize,
    names: &'a Names,
    u: bool,
}

pub fn read(s: &str, names: &Names, u: bool) -> Result<Expr, String> {
    let mut r = Reader { s: s.chars().collect(), i: 0, deep: 0, names, u };
    if r.s.len() > 2000 {
        return Err("the formula is too long".into());
    }
    let e = r.pick()?;
    r.space();
    if r.i < r.s.len() {
        return Err(format!("the formula \"{s}\" can't be read at \"{}\"", r.s[r.i..].iter().collect::<String>()));
    }
    Ok(e)
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn take(&mut self, w: &str) -> bool {
        self.space();
        let n = w.chars().count();
        let hit = self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(w.chars());
        if hit {
            self.i += n;
        }
        hit
    }

    fn word(&mut self, w: &str) -> bool {
        self.space();
        let n = w.len();
        let hit = self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(w.chars()) && !self.s.get(self.i + n).is_some_and(|c| c.is_alphanumeric() || *c == '_');
        if hit {
            self.i += n;
        }
        hit
    }

    fn off(a: Expr) -> Expr {
        Expr::Two('=', Box::new(a), Box::new(Expr::Num(0.0)))
    }

    fn pick(&mut self) -> Result<Expr, String> {
        self.deep += 1;
        if self.deep > 60 {
            return Err("the formula has too many brackets".into());
        }
        let c = self.rank(0)?;
        let out = if self.take("?") {
            let a = self.pick()?;
            if !self.take(":") {
                return Err("\"a ? b : c\" needs the \":\" part".into());
            }
            Expr::If(Box::new(c), Box::new(a), Box::new(self.pick()?))
        } else {
            c
        };
        self.deep -= 1;
        Ok(out)
    }

    fn rank(&mut self, k: usize) -> Result<Expr, String> {
        const RANKS: [&[(&str, char)]; 5] = [&[("||", '|'), ("or", '|')], &[("&&", '&'), ("and", '&')], &[("!=", '!'), ("<=", 'l'), (">=", 'g'), ("==", '='), ("<", '<'), (">", '>')], &[("+", '+'), ("-", '-')], &[("*", '*'), ("/", '/'), ("%", '%')]];
        if k == RANKS.len() {
            return self.minus();
        }
        if k == 2 && !self.names.contains_key("not") && self.word("not") {
            self.deep += 1;
            if self.deep > 60 {
                return Err("the formula has too many signs".into());
            }
            let e = Self::off(self.rank(2)?);
            self.deep -= 1;
            return Ok(e);
        }
        let mut a = self.rank(k + 1)?;
        while let Some((_, o)) = RANKS[k].iter().find(|(w, _)| if w.starts_with(char::is_alphabetic) { self.word(w) } else { self.take(w) }) {
            let b = self.rank(k + 1)?;
            a = if *o == '!' { Self::off(Expr::Two('=', Box::new(a), Box::new(b))) } else { Expr::Two(*o, Box::new(a), Box::new(b)) };
        }
        Ok(a)
    }

    fn minus(&mut self) -> Result<Expr, String> {
        let flips = self.take("!");
        if flips || self.take("-") {
            self.deep += 1;
            if self.deep > 60 {
                return Err("the formula has too many signs".into());
            }
            let e = self.minus()?;
            let e = if flips { Self::off(e) } else { Expr::Neg(Box::new(e)) };
            self.deep -= 1;
            return Ok(e);
        }
        let a = self.one()?;
        if self.take("^") { Ok(Expr::Two('^', Box::new(a), Box::new(self.minus()?))) } else { Ok(a) }
    }

    fn one(&mut self) -> Result<Expr, String> {
        if self.take("(") {
            let e = self.pick()?;
            return if self.take(")") { Ok(e) } else { Err("a \")\" is missing in a formula".into()) };
        }
        self.space();
        let from = self.i;
        let word = |r: &mut Self, f: fn(&char) -> bool| {
            while r.s.get(r.i).is_some_and(f) {
                r.i += 1;
            }
            r.s[from..r.i].iter().collect::<String>()
        };
        let n = word(self, |c| c.is_ascii_digit() || *c == '.');
        if !n.is_empty() {
            return n.parse().map(Expr::Num).map_err(|_| format!("\"{n}\" is not a number"));
        }
        let w = word(self, |c| c.is_ascii_alphanumeric() || *c == '_').to_ascii_lowercase();
        if w.is_empty() {
            return Err("a number or a name is missing in a formula".into());
        }
        if self.take("(") {
            let (f, least, most) = CALLS.iter().find(|c| c.0 == w).ok_or(format!("{w}() is not known. Use {}", CALLS.map(|c| c.0).join(", ")))?;
            let mut a = vec![self.pick()?];
            while self.take(",") {
                a.push(self.pick()?);
            }
            if !self.take(")") {
                return Err(format!("{w}( has no \")\""));
            }
            if a.len() < *least || a.len() > *most {
                return Err(format!("{w}() needs {least} values and has {}", a.len()));
            }
            if let Some(band) = BANDS.iter().position(|b| b == f) {
                let (start, all) = HEARD.with_borrow(|h| h.clone()).ok_or(format!("{w}() follows the sound of a film, and there is no film here"))?;
                return Ok(Expr::Heard(band, Box::new(a.remove(0)), start, all));
            }
            return Ok(Expr::Call(f, a));
        }
        match (w.as_str(), self.names.get(&w)) {
            (_, Some(Name::Fixed(x))) => Ok(Expr::Num(*x)),
            (_, Some(Name::Slot(i))) => Ok(Expr::Slot(*i)),
            ("t", _) => Ok(Expr::Time),
            ("pi", _) => Ok(Expr::Num(PI)),
            ("u", _) if self.u => Ok(Expr::Along),
            ("u", _) => Err("\"u\" is the place along a <curve> and works only in its x, y and thick. To show a growing part of a line, give it style=\"animation: draw 1s\" (with a delay: draw 1s 2.5s both); to change one value over time use t".into()),
            _ => Err(format!("\"{w}\" is not known in this formula. There is t (seconds in the scene), pi, the names of <let> and the counter of <repeat>")),
        }
    }
}

#[derive(Clone, Debug)]
enum Bit {
    Text(String),
    Sum(Expr),
    Steps(Arc<Vec<(f64, Option<String>)>>),
}

#[derive(Clone, Debug)]
pub struct Live {
    attrs: Vec<(String, Vec<Bit>)>,
}

pub fn says(x: f64) -> String {
    let x = if x.is_finite() { x.clamp(-1e6, 1e6) } else { 0.0 };
    format!("{}", (x * 1000.0).round() / 1000.0 + 0.0)
}

fn cut(v: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut out = vec![];
    let mut rest = v;
    while let Some(a) = rest.find('{') {
        let b = rest[a..].find('}').ok_or(format!("\"{v}\" has a {{ without its }}"))? + a;
        out.push((rest[..a].to_string(), Some(rest[a + 1..b].to_string())));
        rest = &rest[b + 1..];
    }
    out.push((rest.to_string(), None));
    Ok(out)
}

impl Live {
    pub fn read(attrs: &Attrs, keys: &[&str], names: &Names) -> Result<Option<Live>, String> {
        let mut out = vec![];
        let mut moves = false;
        for k in keys {
            let Some(v) = attrs.get(*k) else { continue };
            if let Some(s) = tracked(v) {
                out.push((k.to_string(), vec![Bit::Steps(Arc::new(steps(s)))]));
                moves = true;
                continue;
            }
            let mut bits = vec![];
            for (text, sum) in cut(v)? {
                bits.push(Bit::Text(text));
                if let Some(s) = sum {
                    bits.push(Bit::Sum(read(&s, names, false)?));
                    moves = true;
                }
            }
            out.push((k.to_string(), bits));
        }
        Ok(moves.then_some(Live { attrs: out }))
    }

    pub fn still(attrs: &Attrs, keys: &[&str]) -> Live {
        Live { attrs: keys.iter().filter_map(|k| attrs.get(*k).map(|v| (k.to_string(), vec![tracked(v).map_or_else(|| Bit::Text(v.clone()), |s| Bit::Steps(Arc::new(steps(s))))]))).collect() }
    }

    pub fn only(&self, key: &str) -> bool {
        self.attrs.iter().all(|(k, b)| k == key || b.iter().all(|b| matches!(b, Bit::Text(_))))
    }

    pub fn at(&self, n: &Now) -> Attrs {
        self.attrs.iter().map(|(k, b)| (k.clone(), b.iter().map(|b| match b {
            Bit::Text(t) => t.clone(),
            Bit::Sum(e) => says(e.at(n)),
            Bit::Steps(s) => step(s, n.t).cloned().flatten().unwrap_or_else(|| if matches!(k.as_str(), "stroke-width" | "fill-opacity" | "stroke-opacity" | "opacity") { "1".into() } else { String::new() }),
        }).collect())).collect()
    }
}

pub fn styled(inner: &str) -> (&str, Option<usize>) {
    match inner.rsplit_once(":,") {
        Some((sum, "")) => (sum, Some(0)),
        Some((sum, dec)) => dec.strip_prefix('.').and_then(|d| d.parse().ok()).filter(|d| *d < 7).map_or((inner, None), |d| (sum, Some(d))),
        None => (inner, None),
    }
}

pub fn spoken(x: f64, dec: Option<usize>) -> String {
    dec.map_or_else(|| says(x), |d| crate::film::number(if x.is_finite() { x } else { 0.0 }, d, true))
}

pub fn sentence(v: &str, names: &Names) -> Result<Vec<(String, Option<(Expr, Option<usize>)>)>, String> {
    cut(v)?
        .into_iter()
        .map(|(text, sum)| {
            let Some(sum) = sum else { return Ok((text, None)) };
            let (sum, dec) = styled(&sum);
            Ok((text, Some((read(sum, names, false)?, dec))))
        })
        .collect()
}

fn holder(before: &str) -> String {
    let Some(tag) = before.rfind('<').map(|i| &before[i + 1..]).filter(|t| !t.contains('>')) else { return String::new() };
    let name = tag.split(char::is_whitespace).next().unwrap_or("");
    let key = tag.rfind("=\"").and_then(|i| tag[..i].split(char::is_whitespace).next_back()).unwrap_or("");
    format!("<{name}> {key}: ")
}

fn fill(body: &str, names: &Names) -> Result<String, String> {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}').map(|b| a + b) else { break };
        out.push_str(&rest[..a]);
        let (inner, dec) = styled(&rest[a + 1..b]);
        let mut known = names.clone();
        let mut word = String::new();
        for c in inner.chars().chain([' ']) {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
                continue;
            }
            let w = std::mem::take(&mut word).to_ascii_lowercase();
            if !w.is_empty() && !w.starts_with(|c: char| c.is_ascii_digit()) && !["pi", "and", "or", "not"].contains(&w.as_str()) && !CALLS.iter().any(|c| c.0 == w) {
                known.entry(w).or_insert(Name::Slot(0));
            }
        }
        let e = read(inner, &known, false).map_err(|m| format!("<repeat>: {m}, in {}{{{inner}}}", holder(&body[..body.len() - rest.len() + a])))?;
        if e.fixed() {
            out += &spoken(e.at(&Now { t: 0.0, u: 0.0, slots: &[] }), dec);
        } else {
            let mut text = String::new();
            let mut word = String::new();
            for c in inner.chars().chain(['\0']) {
                if c.is_ascii_alphanumeric() || c == '_' {
                    word.push(c);
                    continue;
                }
                text += &match names.get(&word.to_ascii_lowercase()) {
                    Some(Name::Fixed(x)) => format!("({})", says(*x)),
                    _ => word.clone(),
                };
                word.clear();
                if c != '\0' {
                    text.push(c);
                }
            }
            let tail = dec.map_or(String::new(), |d| format!(":,.{d}"));
            out += &format!("{{{text}{tail}}}");
        }
        rest = &rest[b + 1..];
    }
    Ok(out + rest)
}

pub fn moment(v: &str) -> Option<&str> {
    let words = v.trim().trim_start_matches('{').trim_end_matches('}').trim().strip_prefix("said")?;
    let phrase = words.trim_start();
    (phrase.len() < words.len() && phrase.starts_with(char::is_alphanumeric)).then_some(phrase)
}

pub fn tidy(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = ["<let", "<curve"].iter().filter_map(|t| rest.match_indices(t).find(|m| rest[m.0 + t.len()..].starts_with(|c: char| c.is_whitespace())).map(|m| m.0)).min() {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let all = rest.starts_with("<let");
        let (mut quote, mut name, mut value, mut end) = (None, String::new(), String::new(), rest.len());
        for (k, c) in rest.char_indices() {
            match quote {
                Some(q) if q == c => {
                    let word = name.trim_end_matches('=').split_whitespace().last().unwrap_or("").to_string();
                    let sum = value.trim().strip_prefix('{').and_then(|v| v.strip_suffix('}')).filter(|v| !v.contains('{')).unwrap_or(&value).replace('{', "(").replace('}', ")");
                    out += &if all && moment(&value).is_some() { value.clone() } else if all || word == "x" || word == "y" { format!("{{{sum}}}") } else { value.clone() };
                    out.push(c);
                    (quote, name, value) = (None, String::new(), String::new());
                }
                Some(_) => value.push(c),
                None => {
                    out.push(c);
                    name.push(c);
                    if c == '"' || c == '\'' {
                        (quote, name) = (Some(c), name.trim_end_matches(c).to_string());
                    } else if c == '>' {
                        end = k + 1;
                        break;
                    }
                }
            }
        }
        rest = &rest[end..];
    }
    out + rest
}

pub fn repeat(src: &str, names: &Names, left: &mut usize) -> Result<String, String> {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find("<repeat") {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let end = tail.find('>').ok_or("<repeat> is not closed")?;
        let (mut deep, mut at) = (1, end + 1);
        while deep > 0 {
            let (a, b) = (tail[at..].find("<repeat"), tail[at..].find("</repeat>").ok_or("<repeat> needs its </repeat>")?);
            match a {
                Some(a) if a < b => (deep, at) = (deep + 1, at + a + 7),
                _ => (deep, at) = (deep - 1, at + b + 9),
            }
        }
        let body = &tail[end + 1..at - 9];
        let attrs: HashMap<String, String> = crate::parts::attrs(&tail[7..end]).into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let n = attrs.get("n").ok_or("<repeat> needs n=\"12\", and as=\"i\" for the counter")?;
        let n = read(n.trim_matches(['{', '}']), names, false)?.at(&Now { t: 0.0, u: 0.0, slots: &[] });
        if !(1.0..=500.0).contains(&n) {
            return Err("<repeat n> must be from 1 to 500".into());
        }
        let counter = attrs.get("as").map_or("i", String::as_str).to_ascii_lowercase();
        for k in 0..n as usize {
            let mut own = names.clone();
            own.insert(counter.clone(), Name::Fixed(k as f64));
            let inner = repeat(body, &own, left)?;
            let made = fill(&inner, &own)?;
            *left = left.checked_sub(made.len() + 1).ok_or("<repeat> makes the film too big")?;
            out += &made;
        }
        out.push_str(&"\n".repeat(tail[..end].matches('\n').count()));
        rest = &tail[at..];
    }
    Ok(out + rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(s: &str) -> f64 {
        let names = Names::from([("i".into(), Name::Fixed(3.0))]);
        read(s, &names, false).unwrap().at(&Now { t: 2.0, u: 0.0, slots: &[] })
    }

    #[test]
    fn sums_follow_the_usual_order() {
        for (s, want) in [("1 + 2 * 3", 7.0), ("-2 ^ 2", -4.0), ("(1 + 2) * i", 9.0), ("t > 1 ? 5 : 6", 5.0), ("10 - 3 - 2", 5.0), ("ramp(t, 1, 3)", 0.5), ("mix(10, 20, line(t, 0, 4))", 15.0), ("min(4, i, 9) % 2", 1.0), ("t >= 2 && i < 3", 0.0), ("t > 0.7 and t < 2.5 ? 120 : 0", 120.0), ("t > 5 or i == 3", 1.0), ("not t > 5 and i != 4", 1.0), ("!(t > 5) && !0", 1.0), ("not (t > 1 or i > 1)", 0.0), ("(t>1)and(i>1)", 1.0)] {
            assert!((sum(s) - want).abs() < 1e-9, "{s} {}", sum(s));
        }
        for s in ["1 +", "foo(2)", "(1", "bar", "sin(1, 2)", "t andy 2", "and 2", "not"] {
            assert!(read(s, &Names::new(), false).is_err(), "{s}");
        }
        assert!(read(&"(".repeat(900), &Names::new(), false).is_err());
    }

    #[test]
    fn names_may_use_the_counter() {
        let made = repeat(&tidy(r#"<repeat n="2"><let y="400 + i*48" far="({10 * i} - s) > 2"/><curve u="0 1" x="{u*i}" y="u"/></repeat>"#), &Names::new(), &mut 9999).unwrap();
        assert!(made.ends_with(r#"<let y="448" far="{((10 * (1)) - s) > 2}"/><curve u="0 1" x="{u*(1)}" y="{u}"/>"#), "{made}");
        let made = repeat(&tidy(r#"<repeat n="1"><let a="said i am in" b="said * i"/></repeat>"#), &Names::new(), &mut 9999).unwrap();
        assert!(made.contains(r#"a="said i am in" b="{said * (0)}""#), "{made}");
        assert_eq!(tidy("<letter a=\"{\"><let"), "<letter a=\"{\"><let");
    }

    #[test]
    fn rows_are_written_out() {
        let made = repeat(r#"<repeat n="2" as="i"><b x="{i*10}" y="{i + sin(t)}"/></repeat>"#, &Names::new(), &mut 9999).unwrap();
        assert_eq!(made, r#"<b x="0" y="{(0) + sin(t)}"/><b x="10" y="{(1) + sin(t)}"/>"#);
        assert!(repeat(&format!("{}x{}", r#"<repeat n="500">"#.repeat(4), "</repeat>".repeat(4)), &Names::new(), &mut 100_000).is_err());
    }
}
