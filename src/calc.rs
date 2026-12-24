use crate::style::Units;
use taffy::{
    prelude::{Dimension, LengthPercentage, LengthPercentageAuto, auto, length},
    style::{CalcHandle, CompactLength, Style as Layout},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Sum {
    Flat(f64, f64),
    Least(Vec<Sum>),
    Most(Vec<Sum>),
    Plus(Box<Sum>, Box<Sum>),
    Times(Box<Sum>, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Number,
    Size,
    Turn,
    Time,
}

const NAMES: [&str; 4] = ["calc", "min", "max", "clamp"];

impl Sum {
    pub fn of(&self, full: f64) -> f64 {
        match self {
            Sum::Flat(p, v) => p * full + v,
            Sum::Least(l) => l.iter().map(|x| x.of(full)).fold(f64::INFINITY, f64::min),
            Sum::Most(l) => l.iter().map(|x| x.of(full)).fold(f64::NEG_INFINITY, f64::max),
            Sum::Plus(a, b) => a.of(full) + b.of(full),
            Sum::Times(a, k) => a.of(full) * k,
        }
    }

    fn plus(self, o: Sum) -> Sum {
        match (self, o) {
            (Sum::Flat(a, b), Sum::Flat(c, d)) => Sum::Flat(a + c, b + d),
            (a, b) => Sum::Plus(Box::new(a), Box::new(b)),
        }
    }

    fn times(self, k: f64) -> Sum {
        match self {
            Sum::Flat(a, b) => Sum::Flat(a * k, b * k),
            a => Sum::Times(Box::new(a), k),
        }
    }

    fn pick(list: Vec<Sum>, most: bool) -> Sum {
        let flat: Vec<(f64, f64)> = list.iter().filter_map(|x| if let Sum::Flat(a, b) = x { Some((*a, *b)) } else { None }).collect();
        let best = |v: Vec<f64>| v.into_iter().fold(if most { f64::NEG_INFINITY } else { f64::INFINITY }, |a, b| if most { a.max(b) } else { a.min(b) });
        if flat.len() == list.len() && flat.iter().all(|x| x.0 == 0.0) {
            return Sum::Flat(0.0, best(flat.iter().map(|x| x.1).collect()));
        }
        if flat.len() == list.len() && flat.iter().all(|x| x.1 == 0.0) {
            return Sum::Flat(best(flat.iter().map(|x| x.0).collect()), 0.0);
        }
        if most { Sum::Most(list) } else { Sum::Least(list) }
    }
}

struct Reader<'a> {
    text: &'a str,
    units: &'a Units,
}

impl Reader<'_> {
    fn gap(&mut self) -> bool {
        let t = self.text.trim_start();
        let any = t.len() < self.text.len();
        self.text = t;
        any
    }

    fn eat(&mut self, s: &str) -> bool {
        self.text.strip_prefix(s).map(|r| self.text = r).is_some()
    }

    fn sum(&mut self) -> Result<(Kind, Sum), String> {
        let mut a = self.product()?;
        loop {
            let room = self.gap();
            let Some(sign) = self.text.chars().next().filter(|c| "+-".contains(*c)) else { return Ok(a) };
            self.text = &self.text[1..];
            if !room || !self.gap() {
                return Err(format!("leave a space on both sides of the {sign}"));
            }
            let b = self.product()?;
            if a.0 != b.0 {
                return Err("only equal kinds can be added: sizes with sizes, numbers with numbers".into());
            }
            a = (a.0, a.1.plus(b.1.times(if sign == '-' { -1.0 } else { 1.0 })));
        }
    }

    fn product(&mut self) -> Result<(Kind, Sum), String> {
        let mut a = self.one()?;
        loop {
            let kept = self.text;
            self.gap();
            let by = self.eat("/");
            if !by && !self.eat("*") {
                self.text = kept;
                return Ok(a);
            }
            let b = self.one()?;
            a = match (a, b) {
                ((k, x), (Kind::Number, Sum::Flat(_, n))) if !by => (k, x.times(n)),
                ((Kind::Number, Sum::Flat(_, n)), (k, x)) if !by => (k, x.times(n)),
                (_, (Kind::Number, Sum::Flat(_, 0.0))) => return Err("it divides by 0".into()),
                ((k, x), (Kind::Number, Sum::Flat(_, n))) => (k, x.times(1.0 / n)),
                _ => return Err("one side of a * and the right side of a / must be a plain number".into()),
            };
        }
    }

    fn list(&mut self) -> Result<Vec<(Kind, Sum)>, String> {
        let mut out = vec![self.sum()?];
        loop {
            self.gap();
            if self.eat(")") {
                break;
            }
            if !self.eat(",") {
                return Err(if self.text.is_empty() { "a bracket is missing".into() } else { format!("\"{}\" is not expected there", self.text.split_whitespace().next().unwrap_or("")) });
            }
            out.push(self.sum()?);
        }
        if out.iter().any(|x| x.0 != out[0].0) { Err("all its parts must be of one kind".into()) } else { Ok(out) }
    }

    fn one(&mut self) -> Result<(Kind, Sum), String> {
        self.gap();
        let name = self.text.find(|c: char| !c.is_alphabetic() && c != '-').map_or("", |i| &self.text[..i]);
        if self.text[name.len()..].starts_with('(') {
            if !name.is_empty() && !NAMES.contains(&name) {
                return Err(format!("{name}() is not supported in it. Use + - * / and min(), max(), clamp()"));
            }
            self.text = &self.text[name.len() + 1..];
            let all = self.list()?;
            let kind = all[0].0;
            let n = all.len();
            let mut parts = all.into_iter().map(|x| x.1);
            return Ok((kind, match (name, n) {
                ("" | "calc", 1) => parts.next().unwrap_or(Sum::Flat(0.0, 0.0)),
                ("min" | "max", _) => Sum::pick(parts.collect(), name == "max"),
                ("clamp", 3) => {
                    let (low, mid, high) = (parts.next(), parts.next(), parts.next());
                    let inner = Sum::pick([mid, high].into_iter().flatten().collect(), false);
                    Sum::pick(low.into_iter().chain([inner]).collect(), true)
                }
                ("clamp", _) => return Err("clamp() needs the smallest, the wished and the largest: clamp(20px, 5vw, 60px)".into()),
                _ => return Err("it takes one sum only".into()),
            }));
        }
        let bytes = self.text.as_bytes();
        let mut end = usize::from(bytes.first().is_some_and(|c| b"+-".contains(c)));
        while bytes.get(end).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
            end += 1;
        }
        let digits = end;
        while bytes.get(end).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'%') {
            end += 1;
        }
        let (word, unit) = (&self.text[..end], &self.text[digits..end]);
        let bad = || format!("\"{}\" is not a number or a size", if word.is_empty() { self.text.split([' ', ',', ')']).next().unwrap_or("") } else { word });
        let n: f64 = self.text[..digits].parse().map_err(|_| bad())?;
        let made = match unit {
            "" => (Kind::Number, Sum::Flat(0.0, n)),
            "%" => (Kind::Size, Sum::Flat(n / 100.0, 0.0)),
            "deg" => (Kind::Turn, Sum::Flat(0.0, n)),
            "turn" => (Kind::Turn, Sum::Flat(0.0, n * 360.0)),
            "s" => (Kind::Time, Sum::Flat(0.0, n)),
            "ms" => (Kind::Time, Sum::Flat(0.0, n / 1000.0)),
            _ => match self.units.len(word) {
                Ok(crate::style::Len::Px(v)) => (Kind::Size, Sum::Flat(0.0, v)),
                _ => return Err(bad()),
            },
        };
        self.text = &self.text[end..];
        Ok(made)
    }
}

fn next(v: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(open) = v[from..].find('(').map(|i| i + from) {
        let start = v[..open].rfind(|c: char| !c.is_alphanumeric() && c != '-' && c != '_').map_or(0, |i| i + v[i..].chars().next().map_or(1, char::len_utf8));
        if NAMES.contains(&&v[start..open]) {
            let mut deep = 0;
            let end = v[open..].char_indices().find(|(_, c)| {
                deep += (*c == '(') as i32 - (*c == ')') as i32;
                deep == 0
            });
            return Some((start, end.map_or(v.len(), |e| open + e.0 + 1)));
        }
        from = open + 1;
    }
    None
}

pub fn has(v: &str) -> bool {
    !v.contains('{') && next(v).is_some()
}

pub fn read(v: &str, units: &Units) -> Result<Sum, String> {
    let mut r = Reader { text: v, units };
    let made = r.one().and_then(|x| if r.text.trim().is_empty() { Ok(x) } else { Err("something follows its last bracket".into()) });
    match made {
        Ok((Kind::Size, s)) => Ok(s),
        Ok(_) => Err(format!("\"{v}\" is a number, and a size is needed. Write a unit, like calc(2 * 40px)")),
        Err(m) => Err(format!("\"{v}\" is not understood: {m}")),
    }
}

pub fn solve(v: &str, units: &Units) -> Result<String, String> {
    let (mut out, mut rest) = (String::new(), v);
    while let Some((a, b)) = next(rest) {
        let word = &rest[a..b];
        let mut r = Reader { text: word, units };
        let (kind, sum) = r.one().map_err(|m| format!("\"{word}\" is not understood: {m}"))?;
        out += &rest[..a];
        out += &match (kind, &sum) {
            (Kind::Number, Sum::Flat(_, n)) => format!("{n}"),
            (Kind::Turn, Sum::Flat(_, n)) => format!("{n}deg"),
            (Kind::Time, Sum::Flat(_, n)) => format!("{n}s"),
            (Kind::Size, Sum::Flat(0.0, n)) => format!("{n}px"),
            (Kind::Size, Sum::Flat(p, 0.0)) => format!("{}%", p * 100.0),
            _ => word.to_string(),
        };
        rest = &rest[b..];
    }
    Ok(out + rest)
}

static KEPT: std::sync::Mutex<Vec<Sum>> = std::sync::Mutex::new(vec![]);

pub trait Held {
    fn held(h: CalcHandle) -> Self;
}

impl Held for Dimension {
    fn held(h: CalcHandle) -> Self {
        Dimension::calc(h)
    }
}

impl Held for LengthPercentage {
    fn held(h: CalcHandle) -> Self {
        LengthPercentage::calc(h)
    }
}

impl Held for LengthPercentageAuto {
    fn held(h: CalcHandle) -> Self {
        LengthPercentageAuto::calc(h)
    }
}

pub fn keep<T: Held>(s: Sum) -> T {
    let Ok(mut all) = KEPT.lock() else { return T::held(CalcHandle::from_bits(256)) };
    let i = all.iter().position(|x| *x == s).unwrap_or_else(|| {
        all.push(s);
        all.len() - 1
    });
    T::held(CalcHandle::from_bits((i as u64 + 1) * 256))
}

fn kept(l: CompactLength) -> Option<Sum> {
    if l.tag() != CompactLength::CALC_TAG {
        return None;
    }
    KEPT.lock().ok()?.get((l.calc_value().to_bits() / 256) as usize - 1).cloned()
}

pub fn near(a: &Layout, b: &Layout) -> bool {
    let flat = |l: &Layout| {
        [
            [l.size.width.into_raw(), l.size.height.into_raw(), l.min_size.width.into_raw(), l.min_size.height.into_raw()],
            [l.max_size.width.into_raw(), l.max_size.height.into_raw(), l.flex_basis.into_raw(), l.gap.width.into_raw()],
            [l.inset.left.into_raw(), l.inset.right.into_raw(), l.inset.top.into_raw(), l.inset.bottom.into_raw()],
            [l.margin.left.into_raw(), l.margin.right.into_raw(), l.margin.top.into_raw(), l.margin.bottom.into_raw()],
            [l.padding.left.into_raw(), l.padding.right.into_raw(), l.padding.top.into_raw(), l.padding.bottom.into_raw()],
            [l.gap.height.into_raw(); 4],
        ]
    };
    flat(a).iter().flatten().zip(flat(b).iter().flatten()).all(|(x, y)| x.tag() == y.tag() && (x.tag() != CompactLength::LENGTH_TAG || (x.value() - y.value()).abs() < 0.02))
}

pub fn fill(l: &mut Layout, around: Option<(f64, f64, bool)>, own: Option<(f64, f64)>) -> bool {
    let mut any = false;
    macro_rules! put {
        ($full:expr, $low:expr, $free:expr, $($f:ident).+) => {
            if let Some(s) = kept(l.$($f).+.into_raw()) {
                any = true;
                l.$($f).+ = match $full {
                    Some(v) => length(s.of(v).max($low) as f32),
                    None => $free(s),
                };
            }
        };
    }
    let (w, h, low) = (around.map(|x| x.0), around.map(|x| x.1), f64::NEG_INFINITY);
    put!(w, 0.0, |_| auto(), size.width);
    put!(h, 0.0, |_| auto(), size.height);
    put!(w, 0.0, |_| auto(), min_size.width);
    put!(h, 0.0, |_| auto(), min_size.height);
    put!(w, 0.0, |_| auto(), max_size.width);
    put!(h, 0.0, |_| auto(), max_size.height);
    put!(around.map(|x| if x.2 { x.1 } else { x.0 }), 0.0, |_| auto(), flex_basis);
    put!(w, low, |_| auto(), inset.left);
    put!(w, low, |_| auto(), inset.right);
    put!(h, low, |_| auto(), inset.top);
    put!(h, low, |_| auto(), inset.bottom);
    put!(w, low, |s: Sum| length(s.of(0.0) as f32), margin.left);
    put!(w, low, |s: Sum| length(s.of(0.0) as f32), margin.right);
    put!(w, low, |s: Sum| length(s.of(0.0) as f32), margin.top);
    put!(w, low, |s: Sum| length(s.of(0.0) as f32), margin.bottom);
    put!(w, 0.0, |s: Sum| length(s.of(0.0) as f32), padding.left);
    put!(w, 0.0, |s: Sum| length(s.of(0.0) as f32), padding.right);
    put!(w, 0.0, |s: Sum| length(s.of(0.0) as f32), padding.top);
    put!(w, 0.0, |s: Sum| length(s.of(0.0) as f32), padding.bottom);
    put!(own.map(|x| x.0), 0.0, |s: Sum| length(s.of(0.0) as f32), gap.width);
    put!(own.map(|x| x.1), 0.0, |s: Sum| length(s.of(0.0) as f32), gap.height);
    any
}

pub fn sides(l: &Layout) -> (bool, bool) {
    let on = |x: CompactLength| x.tag() == CompactLength::CALC_TAG;
    let wide = [l.size.width.into_raw(), l.min_size.width.into_raw(), l.max_size.width.into_raw()].into_iter().any(on) || [l.margin.left, l.margin.right, l.margin.top, l.margin.bottom].iter().any(|x| on(x.into_raw())) || [l.padding.left, l.padding.right, l.padding.top, l.padding.bottom].iter().any(|x| on(x.into_raw()));
    (wide, [l.size.height.into_raw(), l.min_size.height.into_raw(), l.max_size.height.into_raw()].into_iter().any(on))
}

pub fn share(x: CompactLength) -> bool {
    matches!(x.tag(), CompactLength::CALC_TAG | CompactLength::PERCENT_TAG)
}
