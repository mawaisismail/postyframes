const LUCIDE: &str = include_str!("../assets/icons/lucide.tsv");

pub fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    LUCIDE.lines().filter_map(|l| {
        let mut p = l.split('\t');
        Some((p.next()?, p.next()?, p.next().unwrap_or("")))
    })
}

fn find(name: &str) -> Option<&'static str> {
    all().find(|x| x.0 == name).or_else(|| all().find(|x| x.2.split(' ').any(|a| a == name && !a.is_empty()))).map(|x| x.1)
}

pub fn search(words: &str, most: usize) -> Vec<&'static str> {
    let words: Vec<String> = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_string).collect();
    let mut hits: Vec<(usize, usize, &str)> = all()
        .filter_map(|(n, _, also)| {
            let score: usize = words.iter().map(|w| if n.split('-').any(|p| p == w) { 3 } else if n.contains(w.as_str()) || also.contains(w.as_str()) { 1 } else { 0 }).sum();
            (score > 0).then_some((usize::MAX - score, n.len(), n))
        })
        .collect();
    hits.sort();
    hits.into_iter().take(most).map(|x| x.2).collect()
}

pub fn expand(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 1024);
    let mut rest = src;
    while let Some(i) = rest.find("<icon") {
        let Some(end) = rest[i..].find('>').map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let attrs = rest[i + 5..end].trim_end_matches('/');
        let name = attrs.split("name=").nth(1).and_then(|x| x.split(['"', '\'']).nth(1)).unwrap_or("");
        out.push_str("<svg data-icon");
        for (k, v) in [("viewBox", "0 0 24 24"), ("fill", "none"), ("stroke", "currentColor"), ("stroke-width", "2"), ("stroke-linecap", "round"), ("stroke-linejoin", "round")] {
            if !attrs.contains(&format!(" {k}=")) {
                out += &format!(" {k}=\"{v}\"");
            }
        }
        out.push_str(attrs);
        match find(name) {
            Some(body) => out += &format!(">{body}"),
            None => out += " data-missing>",
        }
        rest = &rest[end + 1..];
        if attrs.len() + i + 5 != end {
            out.push_str("</svg>");
        } else if let Some(c) = rest.find("</icon>") {
            out.push_str(&rest[..c]);
            out.push_str("</svg>");
            rest = &rest[c + 7..];
        } else {
            out.push_str("</svg>");
        }
    }
    out + rest
}
