use std::ops::Range;

pub struct Note {
    pub about: String,
    pub text: String,
    pub all: Range<usize>,
    pub closed: bool,
}

pub fn end_of_tag(src: &str, from: usize) -> Option<usize> {
    let mut quote = 0u8;
    src.as_bytes()[from..].iter().position(|c| {
        if quote != 0 {
            quote = if *c == quote { 0 } else { quote };
            return false;
        }
        if matches!(c, b'"' | b'\'') {
            quote = *c;
        }
        *c == b'>'
    }).map(|i| from + i + 1)
}

pub fn all(src: &str) -> Vec<Note> {
    let mut out = vec![];
    let mut i = 0;
    while let Some(k) = src[i..].find('<').map(|k| i + k) {
        let rest = &src[k..];
        i = k + 1;
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(src.len(), |e| k + e + 3);
        } else if let Some(name) = ["style", "script"].iter().find(|n| rest[1..].starts_with(**n)) {
            i = rest.find(&format!("</{name}")).map_or(src.len(), |e| k + e + 3);
        } else if rest[1..].starts_with("note") && rest[5..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
            let Some(end) = end_of_tag(src, k) else { return out };
            let tag = &src[k + 5..end - 1];
            let about = ["\"", "'"].iter().find_map(|q| tag.split_once(&format!("for={q}")).and_then(|t| t.1.split_once(*q))).map_or("", |t| t.0.trim()).to_string();
            let stop = (!tag.ends_with('/')).then(|| src[end..].find("</note>").map(|e| end + e)).flatten().filter(|e| !src[end..*e].contains("<note"));
            let said = stop.map_or("", |e| &src[end..e]).replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
            i = stop.map_or(end, |e| e + 7);
            out.push(Note { about, text: said.split_whitespace().collect::<Vec<_>>().join(" "), all: k..i, closed: stop.is_some() });
        }
    }
    out
}

pub fn strip(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for n in all(src) {
        out += &src[at..n.all.start];
        out.extend(src[n.all.clone()].chars().filter(|c| *c == '\n'));
        at = n.all.end;
    }
    out + &src[at..]
}
