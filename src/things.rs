const ALL: &str = include_str!("../assets/things.txt");
const USUAL: [&str; 4] = ["#e4572e", "#f5b841", "#fff4e0", "#2a1c14"];

pub fn all() -> Vec<(&'static str, &'static str, &'static str)> {
    ALL.split("\n= ")
        .filter_map(|block| {
            let block = block.strip_prefix("= ").unwrap_or(block);
            let (head, body) = block.split_once('\n')?;
            let (name, also) = head.split_once('|').unwrap_or((head, ""));
            Some((name.trim(), also.trim(), body.trim_end()))
        })
        .filter(|t| !t.0.is_empty())
        .collect()
}

pub fn search(words: &str) -> Vec<&'static str> {
    let words: Vec<String> = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_string).collect();
    all().into_iter().filter(|(n, also, _)| words.is_empty() || words.iter().any(|w| n.contains(w.as_str()) || also.split(' ').any(|a| a == w))).map(|t| t.0).collect()
}

fn value<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let at = attrs.match_indices(&format!("{key}=")).find(|(i, _)| *i == 0 || attrs[..*i].ends_with(char::is_whitespace))?.0 + key.len() + 1;
    let quote = attrs[at..].chars().next().filter(|c| *c == '"' || *c == '\'')?;
    attrs[at + 1..].split(quote).next()
}

pub fn coloured(body: &str, colors: &str) -> String {
    let given: Vec<&str> = colors.split_whitespace().collect();
    let mut out = body.to_string();
    for (i, key) in ["$a", "$b", "$c", "$d"].iter().enumerate() {
        out = out.replace(key, given.get(i).copied().unwrap_or(USUAL[i]));
    }
    out
}

pub fn parts(body: &str) -> Vec<&str> {
    body.lines().filter_map(|l| l.trim().strip_prefix("- ")).map(str::trim).collect()
}

fn parted(body: &str, id: Option<&str>) -> String {
    let mut out = String::new();
    let mut open = false;
    for line in body.lines() {
        match line.trim().strip_prefix("- ") {
            Some(part) => {
                if open {
                    out += "</g>";
                }
                let part = part.trim();
                out += &format!("<g data-part=\"{part}\"{}>", id.map_or(String::new(), |i| format!(" id=\"{i}-{part}\"")));
                open = true;
            }
            None => out += line,
        }
    }
    if open {
        out += "</g>";
    }
    out
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len() + 1024);
    let mut rest = src;
    while let Some(i) = rest.find("<thing") {
        let Some(end) = rest[i..].find('>').map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let attrs = rest[i + 6..end].trim_end_matches('/');
        let name = value(attrs, "name").unwrap_or("");
        let size = value(attrs, "size").and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(300.0);
        let (x, y) = (value(attrs, "x").unwrap_or("0"), value(attrs, "y").unwrap_or("0"));
        let kept: String = ["id", "class", "style", "at", "until", "opacity", "transform", "motion"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\""))).collect();
        match all().into_iter().find(|t| t.0 == name) {
            Some((_, _, body)) => out += &format!("<g data-thing=\"{name}\"{kept}><g transform=\"translate({x} {y}) scale({}) translate(-50 -50)\">{}</g></g>", size / 100.0, coloured(&parted(body, value(attrs, "id")), value(attrs, "colors").unwrap_or(""))),
            None => {
                let near = search(name);
                bad.push(("<thing>".to_string(), format!("\"{name}\" is not in the library. {}`postyframes things` lists all of them", if near.is_empty() { String::new() } else { format!("Close: {}. ", near.join(", ")) })));
            }
        }
        rest = &rest[end + 1..];
        if let Some(c) = rest.find("</thing>").filter(|c| rest[..*c].trim().is_empty()) {
            rest = &rest[c + 8..];
        }
    }
    out + rest
}
