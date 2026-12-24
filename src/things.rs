const ALL: &str = include_str!("../assets/things.txt");
const SOLID: &str = include_str!("../assets/solids.txt");
const PAIRED: [&str; 15] = ["traffic-light", "diamond-ring", "printing-press", "marble-run", "food-truck", "paint-tin", "brick-oven", "price-tag", "barber-pole", "menu-board", "pottery-wheel", "bird-feeder", "ice-lolly", "sewing-machine", "t-shirt"];
const USUAL: [&str; 4] = ["#e4572e", "#f5b841", "#fff4e0", "#2a1c14"];

pub fn all() -> Vec<(&'static str, &'static str, &'static str)> {
    list(ALL)
}

pub fn solids() -> Vec<Solid> {
    list(SOLID)
        .into_iter()
        .map(|(name, also, body)| {
            let mut s = Solid { name, also, colors: vec![], joints: vec![], note: "", body: "" };
            let mut rest = body;
            while let Some(line) = rest.lines().next() {
                if let Some(v) = line.strip_prefix("colors: ") {
                    s.colors = v.split_whitespace().collect();
                } else if let Some(v) = line.strip_prefix("joints: ") {
                    s.joints = v.split_whitespace().filter_map(|j| j.split_once('=')).collect();
                } else if let Some(v) = line.strip_prefix("note: ") {
                    s.note = v;
                } else {
                    break;
                }
                rest = rest[line.len()..].trim_start_matches(['\r', '\n']);
            }
            s.body = rest;
            s
        })
        .collect()
}

pub struct Solid {
    pub name: &'static str,
    pub also: &'static str,
    pub colors: Vec<&'static str>,
    pub joints: Vec<(&'static str, &'static str)>,
    pub note: &'static str,
    pub body: &'static str,
}

pub fn find_solids(words: &str) -> Vec<Solid> {
    let words: Vec<String> = words.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_string).collect();
    solids().into_iter().filter(|s| words.iter().any(|w| s.name.split('-').any(|n| n == w) || s.also.split(' ').any(|a| a == w))).collect()
}

pub fn seen(text: &str) -> Vec<(bool, Solid)> {
    let words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(str::to_string).collect();
    let at = |w: &str| words.iter().position(|x| x == w || x.strip_suffix('s') == Some(w) || x.strip_suffix("es") == Some(w));
    let game = ["chess", "queen", "bishop", "rook", "pawn"].iter().any(|w| at(w).is_some());
    let mut found: Vec<((usize, usize), Solid)> = solids()
        .into_iter()
        .filter_map(|s| {
            let parts: Vec<&str> = s.name.split('-').collect();
            let all: Vec<usize> = parts.iter().filter_map(|p| at(p)).collect();
            let place = if all.len() == parts.len() {
                (0, all.into_iter().min()?)
            } else {
                let last = parts.last().filter(|_| (parts[0] != "chess" || game) && s.name != "drinking-glass" && !PAIRED.contains(&s.name)).and_then(|p| at(p));
                match last {
                    Some(i) => (1, i),
                    None => (2, s.also.split_whitespace().filter(|w| w.len() > 3).filter_map(at).min()?),
                }
            };
            Some((place, s))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| (f.0.0 < 2, f.1)).collect()
}

impl Solid {
    pub fn tag(&self, id: &str) -> String {
        format!("<thing name=\"{}\" id=\"{id}\" pos=\"0 0 0\" colors=\"{}\"{}/>", self.name, self.colors.join(" "), self.joints.iter().map(|j| format!(" {}=\"{}\"", j.0, j.1)).collect::<String>())
    }
}

fn solid(name: &str, attrs: &str, bad: &mut Vec<(String, String)>) -> Result<String, String> {
    let Some(s) = solids().into_iter().find(|s| s.name == name) else {
        if let Some(tag) = crate::objects::thing(name, attrs) {
            return Ok(tag);
        }
        let near: Vec<&str> = find_solids(name).iter().map(|s| s.name).collect();
        return Err(format!("\"{name}\" is not a 3D object of the library. {}`postyframes things 3d` lists all of them", if near.is_empty() { String::new() } else { format!("Close: {}. ", near.join(", ")) }));
    };
    let joints: Vec<&str> = s.joints.iter().map(|j| j.0).collect();
    bad.extend(crate::known::ready("thing", name, &crate::known::THING, &joints, attrs).into_iter().map(|m| ("<thing>".to_string(), m)));
    let given: Vec<&str> = value(attrs, "colors").unwrap_or("").split_whitespace().collect();
    let mut body = s.body.to_string();
    for (i, key) in ["$a", "$b", "$c", "$d"].iter().enumerate() {
        body = body.replace(key, given.get(i).or(s.colors.get(i)).copied().unwrap_or("#888888"));
    }
    let mut joints = s.joints.clone();
    joints.sort_by_key(|j| std::cmp::Reverse(j.0.len()));
    for (joint, usual) in joints {
        let v = value(attrs, joint).unwrap_or(usual).trim().trim_start_matches('{').trim_end_matches('}');
        body = body.replace(&format!("@{joint}"), &format!("({v})"));
    }
    if let Some(id) = value(attrs, "id") {
        body = body.replace("id=\"", &format!("id=\"{id}-"));
    } else {
        body = body.replace(" id=\"", " data-part=\"");
    }
    let kept: String = ["id", "join", "pos", "turn", "scale", "opacity", "from", "to", "float", "falls", "lands", "push", "hang", "moves", "goal", "solid", "bounce", "mass", "grip", "made", "tips", "soft", "sound", "avoid"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\"")).or((["float", "falls", "lands"].contains(k) && attrs.split_whitespace().any(|w| w == *k)).then(|| format!(" {k}")))).collect();
    let body = crate::formula::repeat(&body, &crate::formula::Names::new(), &mut 200_000)?;
    let made = crate::stuff::of_thing(name).map_or(String::new(), |m| format!(" data-made=\"{m}\""));
    Ok(format!("<group{kept}{made}>{body}</group>"))
}

pub fn list(all: &'static str) -> Vec<(&'static str, &'static str, &'static str)> {
    all.split("\n= ")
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

pub fn value<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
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
        let Some(end) = crate::parts::tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let attrs = rest[i + 6..end].trim_end_matches('/');
        let name = value(attrs, "name").unwrap_or("");
        if out.matches("<world").count() > out.matches("</world").count() {
            match solid(name, attrs, bad) {
                Ok(x) => match value(attrs, "data-line").zip(x.find(' ').min(x.find('>'))) {
                    Some((line, cut)) => out += &format!("{} data-line=\"{line}\" data-called=\"{name}\"{}", &x[..cut], &x[cut..]),
                    None => out += &x,
                },
                Err(m) => bad.push(("<thing>".to_string(), m)),
            }
            rest = rest[end + 1..].trim_start_matches("</thing>");
            continue;
        }
        let size = value(attrs, "size").and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(300.0);
        let (x, y) = (value(attrs, "x").unwrap_or("0"), value(attrs, "y").unwrap_or("0"));
        let kept: String = ["id", "join", "class", "style", "at", "until", "opacity", "transform", "motion", "falls", "lands", "push", "hang", "moves", "goal", "solid", "bounce", "mass", "grip", "made", "tips", "soft", "sound"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\"")).or((["falls", "lands", "solid"].contains(k) && attrs.split_whitespace().any(|w| w == *k)).then(|| format!(" {k}")))).collect();
        match all().into_iter().find(|t| t.0 == name) {
            Some((_, _, body)) => out += &format!("<g data-thing=\"{name}\"{}{kept}><g transform=\"translate({x} {y}) scale({}) translate(-50 -50)\">{}</g></g>", crate::stuff::of_thing(name).map_or(String::new(), |m| format!(" data-made=\"{m}\"")), size / 100.0, coloured(&parted(body, value(attrs, "id")), value(attrs, "colors").unwrap_or(""))),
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
