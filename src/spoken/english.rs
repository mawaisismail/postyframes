use super::{Found, MONEY, cut};

const SMALL: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const UNITS: [(&str, &str, &str); 20] = [
    ("km/h", "kilometre an hour", "kilometres an hour"),
    ("mph", "mile an hour", "miles an hour"),
    ("km", "kilometre", "kilometres"),
    ("cm", "centimetre", "centimetres"),
    ("mm", "millimetre", "millimetres"),
    ("m", "metre", "metres"),
    ("kg", "kilo", "kilos"),
    ("g", "gram", "grams"),
    ("ml", "millilitre", "millilitres"),
    ("l", "litre", "litres"),
    ("lb", "pound", "pounds"),
    ("kWh", "kilowatt hour", "kilowatt hours"),
    ("kW", "kilowatt", "kilowatts"),
    ("GB", "gigabyte", "gigabytes"),
    ("MB", "megabyte", "megabytes"),
    ("TB", "terabyte", "terabytes"),
    ("°C", "degree Celsius", "degrees Celsius"),
    ("°F", "degree Fahrenheit", "degrees Fahrenheit"),
    ("°", "degree", "degrees"),
    ("min", "minute", "minutes"),
];
const SHORT: [(&str, &str); 12] = [("Mr.", "Mister"), ("Mrs.", "Missus"), ("Dr.", "Doctor"), ("e.g.", "for example"), ("i.e.", "that is"), ("etc.", "and so on"), ("vs.", "versus"), ("approx.", "about"), ("&", "and"), ("+", "plus"), ("w/", "with"), ("No.", "number")];

fn count(n: u64) -> String {
    let join = |head: String, rest: u64, link: &str| if rest == 0 { head } else { format!("{head}{link}{}", count(rest)) };
    match n {
        0..=19 => SMALL[n as usize].into(),
        20..=99 => join(TENS[(n / 10) as usize].into(), n % 10, "-"),
        100..=999 => join(format!("{} hundred", SMALL[(n / 100) as usize]), n % 100, " and "),
        1000..=999_999 => join(format!("{} thousand", count(n / 1000)), n % 1000, if n % 1000 < 100 { " and " } else { " " }),
        1_000_000..=999_999_999 => join(format!("{} million", count(n / 1_000_000)), n % 1_000_000, " "),
        _ => join(format!("{} billion", count(n / 1_000_000_000)), n % 1_000_000_000, " "),
    }
}

fn year(n: u64) -> String {
    let (h, r) = (n / 100, n % 100);
    match (n, r) {
        (2000..=2009, _) => count(n),
        (_, 0) => format!("{} hundred", count(h)),
        (_, 1..=9) => format!("{} oh {}", count(h), count(r)),
        _ => format!("{} {}", count(h), count(r)),
    }
}

fn ordinal(n: u64) -> String {
    let said = count(n);
    let at = said.rfind(['-', ' ']).map_or(0, |i| i + 1);
    let last = match &said[at..] {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        w => w.strip_suffix('y').map_or(format!("{w}th"), |s| format!("{s}ieth")),
    };
    format!("{}{last}", &said[..at])
}

fn digits(s: &str) -> String {
    s.bytes().map(|b| SMALL[(b - b'0') as usize]).collect::<Vec<_>>().join(" ")
}

struct Number {
    whole: u64,
    part: String,
    raw: String,
    grouped: bool,
    size: usize,
}

fn number(s: &str) -> Option<Number> {
    let b = s.as_bytes();
    let run = |from: usize| b[from.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = run(0);
    if i == 0 {
        return None;
    }
    let mut raw = s[..i].to_string();
    let mut grouped = false;
    while raw.len() < 13 && b.get(i) == Some(&b',') && run(i + 1) == 3 {
        raw += &s[i + 1..i + 4];
        (i, grouped) = (i + 4, true);
    }
    let mut part = String::new();
    if b.get(i) == Some(&b'.') && run(i + 1) > 0 {
        part = s[i + 1..i + 1 + run(i + 1)].into();
        i += 1 + part.len();
    }
    Some(Number { whole: raw.parse().ok()?, part, raw, grouped, size: i })
}

fn plain(n: &Number) -> String {
    match n {
        n if !n.part.is_empty() => format!("{} point {}", count(n.whole), digits(&n.part)),
        n if n.raw.len() > 1 && n.raw.starts_with('0') || !n.grouped && n.raw.len() > 9 => digits(&n.raw),
        n if !n.grouped && n.raw.len() == 4 && (1100..2100).contains(&n.whole) => year(n.whole),
        n => count(n.whole),
    }
}

fn price(n: &Number, sign: &str) -> String {
    let (one, many, small) = match sign {
        "£" | "GBP" => ("pound", "pounds", "pence"),
        "$" | "US$" | "USD" => ("dollar", "dollars", "cents"),
        "R$" | "BRL" => ("real", "reais", "centavos"),
        _ => ("euro", "euros", "cents"),
    };
    let name = if n.whole == 1 { one } else { many };
    match (n.whole, n.part.len() == 2, n.part.parse::<u64>().unwrap_or(0)) {
        (_, _, 0) => format!("{} {name}", count(n.whole)),
        (0, true, c) => format!("{} {small}", count(c)),
        (w, true, c) => format!("{} {name} {}", count(w), count(c)),
        _ => format!("{} {many}", plain(&Number { whole: n.whole, part: n.part.clone(), raw: n.raw.clone(), grouped: true, size: 0 })),
    }
}

fn half(s: &str) -> Option<&'static str> {
    match s.trim_end_matches('.').to_lowercase().as_str() {
        "am" | "a.m" => Some("A M"),
        "pm" | "p.m" => Some("P M"),
        _ => None,
    }
}

fn closed<'a>(half: &str, tail: &'a str, next: Option<&&str>) -> &'a str {
    if half.contains('.') && next.is_some_and(|w| !w.starts_with(char::is_uppercase)) { tail.trim_start_matches('.') } else { tail }
}

fn clock(h: u64, m: u64, half: Option<&str>) -> String {
    let min = match m {
        0 if half.is_some() => String::new(),
        0 if h == 0 || h > 12 => "hundred".into(),
        0 => "o'clock".into(),
        1..=9 => format!("oh {}", count(m)),
        _ => count(m),
    };
    [count(h).as_str(), &min, half.unwrap_or("")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

fn larger(rest: &str) -> Option<&'static str> {
    match rest {
        "k" | "K" => Some(" thousand"),
        "M" | "m" => Some(" million"),
        "B" | "bn" => Some(" billion"),
        _ => None,
    }
}

pub fn at(tokens: &[&str], i: usize) -> Option<Found> {
    let found = |used: usize, said: String, tail: &str| Some(Found { used, said, tail: tail.to_string() });
    if let Some((_, long)) = SHORT.iter().find(|s| s.0 == tokens[i]) {
        return if tokens[i] == "No." && !tokens.get(i + 1).is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit())) { None } else { found(1, long.to_string(), "") };
    }
    let (body, tail) = cut(tokens[i]);
    let (after, after_tail) = tokens.get(i + 1).filter(|_| tail.is_empty()).map_or(("", ""), |w| cut(w));
    let before = if i > 0 { cut(tokens[i - 1]).0 } else { "" };
    if let Some(sign) = MONEY.iter().find(|m| body.strip_prefix(**m).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))) {
        let n = number(&body[sign.len()..])?;
        let rest = &body[sign.len() + n.size..];
        if let Some(big) = larger(rest) {
            let unit = price(&Number { whole: 2, part: String::new(), raw: "2".into(), grouped: true, size: 0 }, sign);
            return found(1, format!("{}{big} {}", plain(&n), unit.trim_start_matches("two ")), tail);
        }
        if ["million", "billion", "thousand"].contains(&after) && rest.is_empty() {
            let unit = price(&Number { whole: 2, part: String::new(), raw: "2".into(), grouped: true, size: 0 }, sign);
            return found(2, format!("{} {after} {}", plain(&n), unit.trim_start_matches("two ")), after_tail);
        }
        return match rest.strip_prefix('/') {
            Some(what) if !what.is_empty() => found(1, format!("{} a {}", price(&n, sign), if what == "mo" { "month" } else if what == "yr" { "year" } else { what }), tail),
            _ if rest.is_empty() => found(1, price(&n, sign), tail),
            _ => None,
        };
    }
    if body == "24/7" {
        return found(1, "twenty-four seven".into(), tail);
    }
    let n = number(body)?;
    let rest = &body[n.size..];
    let dotted = n.part.len() == 2 && n.part.as_str() < "60" && n.whole < 25 && (half(rest).is_some() || rest.is_empty() && half(after).is_some());
    if let Some((h, m)) = body.split_once(if dotted { '.' } else { ':' }) {
        let (m, own) = m.split_at_checked(2)?;
        let (h, m) = (h.parse::<u64>().ok().filter(|h| *h < 25)?, m.parse::<u64>().ok().filter(|m| *m < 60)?);
        let (used, word, end) = if own.is_empty() && half(after).is_some() { (2, half(after), after_tail) } else { (1, half(own), tail) };
        return if own.is_empty() || word.is_some() { found(used, clock(h, m, word), if used == 2 { closed(after, end, tokens.get(i + 2)) } else { end }) } else { None };
    }
    if n.part.is_empty() && n.whole < 25 && !n.grouped {
        if let Some(w) = half(rest) {
            return found(1, clock(n.whole, 0, Some(w)), tail);
        }
        if rest.is_empty() && half(after).is_some() && after != "am" {
            return found(2, clock(n.whole, 0, half(after)), closed(after, after_tail, tokens.get(i + 2)));
        }
    }
    if rest == "%" {
        return found(1, format!("{} percent", plain(&Number { grouped: true, ..n })), tail);
    }
    if matches!(rest, "x" | "×") {
        return found(1, format!("{} times", plain(&Number { grouped: true, ..n })), tail);
    }
    if ["st", "nd", "rd", "th"].contains(&rest) && n.part.is_empty() {
        return found(1, ordinal(n.whole), tail);
    }
    if let Some(big) = larger(rest).filter(|_| rest != "m") {
        return found(1, plain(&n) + big, tail);
    }
    if rest == "+" {
        return found(1, format!("more than {}", plain(&n)), tail);
    }
    let unit = |w: &str| UNITS.iter().find(|u| u.0 == w).map(|u| if n.whole == 1 && n.part.is_empty() { u.1 } else { u.2 });
    if let Some(u) = unit(rest) {
        return found(1, format!("{} {u}", plain(&Number { whole: n.whole, part: n.part.clone(), raw: n.raw.clone(), grouped: true, size: 0 })), tail);
    }
    if rest.is_empty() {
        if let Some(u) = unit(after) {
            return found(2, format!("{} {u}", plain(&Number { whole: n.whole, part: n.part.clone(), raw: n.raw.clone(), grouped: true, size: 0 })), after_tail);
        }
        if n.part.is_empty() && (1..=31).contains(&n.whole) && MONTHS.contains(&before) {
            return found(1, ordinal(n.whole), tail);
        }
        if n.part.is_empty() && (1..=31).contains(&n.whole) && MONTHS.contains(&after) {
            return found(2, format!("the {} of {after}", ordinal(n.whole)), after_tail);
        }
        return found(1, plain(&n), tail);
    }
    if let Some(to) = rest.strip_prefix(['-', '–']) {
        if let Some(m) = number(to).filter(|m| m.size == to.len()) {
            return found(1, format!("{} to {}", plain(&n), plain(&m)), tail);
        }
        if to.starts_with(char::is_alphabetic) {
            return found(1, format!("{}-{to}", plain(&n)), tail);
        }
    }
    None
}
