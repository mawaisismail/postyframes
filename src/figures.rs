use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Point,
    Comma,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Form {
    Plain,
    Sure(Side),
    Open(Side),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Figure {
    pub from: usize,
    pub to: usize,
    pub value: f64,
    pub digits: usize,
    pub group: Option<char>,
    pub side: Side,
    form: Form,
}

thread_local! {
    pub static UNCLEAR: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static HOME: RefCell<Option<Home>> = const { RefCell::new(None) };
}

struct Home {
    side: Option<Side>,
    own: Option<String>,
    version: String,
    given: Vec<String>,
}

pub fn home(src: &str, given: &[(String, String)]) {
    let own = tongue(src);
    HOME.set(crate::lang::NOW.with_borrow(Clone::clone).map(|version| Home { side: own.as_deref().and_then(speaks), own, version, given: given.iter().map(|g| g.1.clone()).collect() }));
}

pub fn speaks(lang: &str) -> Option<Side> {
    let lang = lang.trim().to_lowercase().replace('_', "-");
    if ["de-ch", "de-li", "it-ch"].contains(&lang.as_str()) {
        return Some(Side::Point);
    }
    match lang.split('-').next().unwrap_or("") {
        "es" if !["", "es", "ar", "cl", "co", "uy", "py", "ec", "bo", "ve"].contains(&lang.split('-').nth(1).unwrap_or("")) => Some(Side::Point),
        "de" | "es" | "it" | "pt" | "nl" | "da" | "id" | "tr" | "el" | "ro" | "vi" => Some(Side::Comma),
        "en" | "zh" | "ja" | "ko" | "he" | "hi" | "th" => Some(Side::Point),
        _ => None,
    }
}

fn tongue(src: &str) -> Option<String> {
    let i = src.find("<film")?;
    let end = crate::parts::tag_end(&src[i + 1..])?;
    crate::parts::attrs(&src[i + 5..i + 1 + end]).get("lang").map(|l| l.to_string())
}

pub fn of_film(src: &str) -> Option<Side> {
    tongue(src).and_then(|l| speaks(&l))
}

impl Side {
    pub fn named(name: &str) -> Option<Side> {
        match name {
            "point" => Some(Side::Point),
            "comma" => Some(Side::Comma),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        if self == Side::Comma { "comma" } else { "point" }
    }

    fn sign(self) -> char {
        if self == Side::Comma { ',' } else { '.' }
    }
}

fn joins(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\'' | '\u{2019}')
}

fn body(s: &str) -> Option<(usize, usize, Option<char>)> {
    let from = s.find(|c: char| c.is_ascii_digit())?;
    let run = |i: usize| s[i..].bytes().take_while(u8::is_ascii_digit).count();
    let (first, mut to, mut group, mut signed) = (run(from), from + run(from), None, false);
    while let Some(c) = s[to..].chars().next() {
        let next = run(to + c.len_utf8());
        let spaced = joins(c) && next == 3 && first < 4 && !s[from..].starts_with('0') && group.is_none_or(|g| g == c) && !signed;
        if spaced {
            group = Some(c);
        } else if matches!(c, '.' | ',') && next > 0 {
            signed = true;
        } else {
            break;
        }
        to += c.len_utf8() + next;
    }
    Some((from, to, group))
}

fn form(body: &str) -> Option<Form> {
    let (points, commas) = (body.matches('.').count(), body.matches(',').count());
    let threes = |sign: char| body.split(sign).skip(1).all(|g| g.len() == 3) && body.split(sign).next().is_some_and(|g| (1..=3).contains(&g.len()));
    Some(match (points, commas) {
        (0, 0) => Form::Plain,
        (_, _) if points > 0 && commas > 0 => {
            let last = if body.rfind(',') > body.rfind('.') { Side::Comma } else { Side::Point };
            if (if last == Side::Comma { commas } else { points }) > 1 {
                return None;
            }
            let whole = body.rsplit_once(last.sign())?.0;
            if last == Side::Comma && (whole.split('.').skip(1).any(|g| g.len() != 3) || whole.split('.').next().is_some_and(|g| g.len() > 3)) {
                return None;
            }
            Form::Sure(last)
        }
        (0, 2..) => Form::Sure(Side::Point),
        (2.., 0) => return threes('.').then_some(Form::Sure(Side::Comma)),
        _ => {
            let side = if commas > 0 { Side::Comma } else { Side::Point };
            if threes(side.sign()) && !body.starts_with('0') { Form::Open(side) } else { Form::Sure(side) }
        }
    })
}

fn sense(s: &str) -> Option<(usize, usize, Option<char>, String, Form)> {
    let (from, to, group) = body(s)?;
    let digits: String = s[from..to].chars().filter(|c| !joins(*c)).collect();
    let form = form(&digits)?;
    Some((from, to, group, digits, form))
}

pub fn read(s: &str, told: Option<Side>) -> Option<Figure> {
    let (from, to, group, digits, form) = sense(s)?;
    let side = match form {
        Form::Sure(side) => side,
        Form::Open(Side::Point) => told.unwrap_or(Side::Point),
        Form::Open(Side::Comma) => Side::Point,
        Form::Plain => told.unwrap_or(Side::Point),
    };
    let (thousands, sign) = if side == Side::Comma { ('.', ',') } else { (',', '.') };
    let plain = digits.replace(thousands, "").replace(sign, ".");
    Some(Figure {
        from,
        to,
        value: plain.parse().ok()?,
        digits: plain.split_once('.').map_or(0, |p| p.1.len()),
        group: group.or(digits.contains(thousands).then_some(thousands)),
        side,
        form,
    })
}

pub fn amount(s: &str, told: Option<Side>) -> Option<f64> {
    let from = s.find(|c: char| c.is_ascii_digit())?;
    let run: String = s[from..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ':')).collect();
    if run.contains(':') {
        return run.replace([',', ':'], "").trim_end_matches('.').parse().ok();
    }
    read(s, told).map(|f| f.value)
}

pub fn told(all: &[&str], film: Option<Side>) -> Option<Side> {
    let has = |side: Side| all.iter().any(|s| sense(s).is_some_and(|x| x.4 == Form::Sure(side)));
    match (has(Side::Comma), has(Side::Point)) {
        (true, false) => Some(Side::Comma),
        (false, true) => Some(Side::Point),
        _ => film,
    }
}

pub fn unclear(all: &[&str], told: Option<Side>) -> Option<String> {
    let forms: Vec<(&str, Form, f64)> = all.iter().filter_map(|s| sense(s).and_then(|x| Some((&s[x.0..x.1], x.4, read(s, told)?.value)))).collect();
    let (text, side) = forms.iter().find_map(|(text, f, _)| match f {
        Form::Open(side) if if *side == Side::Point { told.is_none() } else { told == Some(Side::Comma) } => Some((*text, *side)),
        _ => None,
    })?;
    if forms.iter().all(|(_, f, v)| *f == Form::Open(side) || *v == 0.0) {
        return None;
    }
    let (whole, short, plain) = both(text, side)?;
    let (a, b) = text.split_once(side.sign())?;
    Some(if side == Side::Point {
        format!("{text} is read as {short}, but it can also mean {whole}. For {whole} write {whole} or {a},{b}, or lang=\"de\" on <film> when the film writes numbers the German way. For {short} write {plain}")
    } else {
        format!("{text} is read as {whole}, but the other numbers or the language of the film use the comma for decimals. For {whole} write {whole} or {a}.{b}. For {short} write {plain}")
    })
}

fn both(text: &str, side: Side) -> Option<(String, String, String)> {
    let (a, b) = text.split_once(side.sign())?;
    let b = b.trim_end_matches('0');
    let short = format!("{a}{}{}", side.sign(), if b.is_empty() { "0" } else { b });
    let plain = if b.len() == 3 { format!("{short}0") } else { short.clone() };
    Some((text.replace(side.sign(), ""), short, plain))
}

pub fn turned(all: &[&str], side: Option<Side>, alone: bool) -> Option<String> {
    HOME.with_borrow(|h| {
        let h = h.as_ref()?;
        let values = |film: Option<Side>| {
            let told = told(all, film);
            all.iter().map(|s| amount(s, told).unwrap_or(0.0)).collect::<Vec<_>>()
        };
        let (here, own) = (values(side), values(h.side));
        let (i, text) = all.iter().enumerate().filter(|(i, _)| here[*i] != own[*i]).find_map(|(i, s)| {
            let (from, to, ..) = sense(s)?;
            let text = &s[from..to];
            (!h.given.iter().any(|g| g.contains(text)) && !crate::truth::made(text)).then_some((i, text))
        })?;
        let scale = here[i] / own[i];
        if !alone && here.iter().zip(&own).all(|(a, b)| (a - b * scale).abs() <= 1e-9 * a.abs()) {
            return None;
        }
        let (whole, short, plain) = both(text, Side::Point)?;
        let (now, then) = if here[i] > own[i] { (&whole, &short) } else { (&short, &whole) };
        let film = h.own.as_ref().map_or("the film, which names no language".into(), |l| format!("the film, lang=\"{l}\""));
        Some(format!("{text} is read as {now} in the version \"{}\", but as {then} in {film}. For {whole} write {whole}, for {short} write {plain}, or give the text a row of its own in the words file", h.version))
    })
}

pub fn write(v: f64, digits: usize, group: Option<char>, side: Side) -> String {
    let plain = crate::film::number(v, digits, group.is_some());
    if side == Side::Point && group.is_none_or(|g| g == ',') {
        return plain;
    }
    plain.chars().map(|c| match c { ',' => group.unwrap_or(','), '.' => side.sign(), c => c }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_they_are_written() {
        for (text, told, want) in [
            ("63,5 °C", None, 63.5), ("7,25", None, 7.25), ("0,125", None, 0.125), ("0.840", Some(Side::Comma), 0.84), ("1840,500", None, 1840.5),
            ("1.234,5 kg", None, 1234.5), ("1,234.5", Some(Side::Comma), 1234.5), ("1.234.567", None, 1_234_567.0), ("1,234,567", None, 1_234_567.0), ("1,00,000", None, 100_000.0),
            ("1.840", None, 1.84), ("1.840", Some(Side::Comma), 1840.0), ("1.840", Some(Side::Point), 1.84), ("5,900", None, 5900.0), ("5,900", Some(Side::Comma), 5900.0),
            ("1 840 €", None, 1840.0), ("1\u{a0}840", None, 1840.0), ("1\u{202f}840,50 €", None, 1840.5), ("CHF 1'840.50", None, 1840.5), ("1’840", None, 1840.0), ("12 345 678", None, 12_345_678.0),
            ("3 2024", None, 3.0), ("12 5", None, 12.0), ("2024 500", None, 2024.0), ("0 500", None, 0.0), ("−1.840 €", Some(Side::Comma), 1840.0), ("€1.840,-", Some(Side::Comma), 1840.0), ("$1,250.50 a year", None, 1250.5), ("9:30", None, 930.0), ("5.", None, 5.0),
        ] {
            assert_eq!(amount(text, told), Some(want), "{text} {told:?}");
        }
        assert_eq!(amount("12.07.2024", None), None);
        assert_eq!(amount("none", None), None);
    }

    #[test]
    fn a_neighbour_or_the_language_decides_and_the_rest_is_said() {
        assert_eq!(told(&["63,5", "1.840"], Some(Side::Point)), Some(Side::Comma));
        assert_eq!(told(&["2.5", "1.840"], Some(Side::Comma)), Some(Side::Point));
        assert_eq!(told(&["2.5", "63,5", "1.840"], None), None);
        assert_eq!((speaks("de-DE"), speaks("de-CH"), speaks("es-MX"), speaks("en"), speaks("fr"), speaks("")), (Some(Side::Comma), Some(Side::Point), Some(Side::Point), Some(Side::Point), None, None));
        assert!(unclear(&["1.720", "1.840", "980"], None).is_some_and(|m| m.contains("1.720 is read as 1.72") && m.contains("1720 or 1,720")));
        assert!(unclear(&["5,900", "63,5"], Some(Side::Comma)).is_some_and(|m| m.contains("5,900 is read as 5900")));
        for quiet in [vec!["1.720", "1.840", "1.910"], vec!["1.720", "0"], vec!["5,900", "3,100", "980"], vec!["2.5", "980"], vec!["1 840", "980"]] {
            assert_eq!(unclear(&quiet, None), None, "{quiet:?}");
        }
        assert_eq!(unclear(&["1.840", "980"], Some(Side::Comma)), None);
    }

    #[test]
    fn a_count_keeps_the_way_its_number_is_written() {
        for (text, told, half) in [("63,5", None, "31,8"), ("1.234,6", None, "617,3"), ("3.840", Some(Side::Comma), "1.920"), ("3 840", None, "1 920"), ("3'840.50", None, "1'920.25"), ("3,840", None, "1,920"), ("1.840", None, "0.920")] {
            let f = read(text, told).unwrap();
            assert_eq!(write(f.value / 2.0, f.digits, f.group, f.side), half, "{text}");
            assert_eq!(write(f.value, f.digits, f.group, f.side), text);
        }
    }
}
