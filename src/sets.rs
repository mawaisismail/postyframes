use crate::things::value;

const ALL: &str = include_str!("../assets/sets.txt");
const KEYS: [&str; 6] = ["$a", "$b", "$c", "$d", "$e", "$f"];

pub struct Set {
    pub name: &'static str,
    pub also: &'static str,
    pub place: Vec<&'static str>,
    pub colors: Vec<&'static str>,
    pub joints: Vec<(&'static str, &'static str)>,
    pub note: &'static str,
    pub free: &'static str,
    pub shot: &'static str,
    pub light: &'static str,
    pub body: &'static str,
}

pub fn all() -> Vec<Set> {
    crate::things::list(ALL)
        .into_iter()
        .map(|(name, also, body)| {
            let mut s = Set { name, also, place: vec![], colors: vec![], joints: vec![], note: "", free: "", shot: "", light: "day", body: "" };
            let mut rest = body;
            while let Some(line) = rest.lines().next() {
                match line.split_once(": ").filter(|_| !line.starts_with('<')) {
                    Some(("colors", v)) => s.colors = v.split_whitespace().collect(),
                    Some(("joints", v)) => s.joints = v.split_whitespace().filter_map(|j| j.split_once('=')).collect(),
                    Some(("place", v)) => s.place = v.split_whitespace().collect(),
                    Some(("note", v)) => s.note = v,
                    Some(("free", v)) => s.free = v,
                    Some(("shot", v)) => s.shot = v,
                    Some(("light", v)) => s.light = v,
                    _ => break,
                }
                rest = rest[line.len()..].trim_start_matches(['\r', '\n']);
            }
            s.body = rest;
            s
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_string).collect()
}

pub fn find(text: &str) -> Vec<Set> {
    let asked = words(text);
    all().into_iter().filter(|s| asked.iter().any(|w| s.name.split('-').any(|n| n == w) || s.also.split(' ').any(|a| a == w))).collect()
}

pub fn seen(text: &str) -> Option<Set> {
    let asked = words(text);
    let at = |w: &str| asked.iter().position(|x| x == w || x.strip_suffix('s') == Some(w) || x.strip_suffix("es") == Some(w));
    all()
        .into_iter()
        .filter_map(|s| {
            let found: Vec<usize> = s.place.iter().filter_map(|w| at(w)).collect();
            Some(((found.len(), std::cmp::Reverse(*found.iter().min()?)), s))
        })
        .max_by_key(|f| f.0)
        .map(|f| f.1)
}

fn piece<'a>(body: &'a str, from: usize) -> (&'a str, usize, Vec<&'a str>) {
    let end = crate::parts::tag_end(&body[from..]).map_or(body.len(), |e| from + e + 1);
    let tag = &body[from..end];
    let kinds = value(tag, "kind").map(|k| k.split(' ').collect()).or_else(|| value(tag, "name").filter(|_| tag.starts_with("<thing ")).map(|n| vec![n])).unwrap_or_default();
    (tag, end, kinds)
}

fn bare(body: &str, gone: &[&str]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    while let Some(i) = body[at..].find('<').map(|i| at + i) {
        out.push_str(&body[at..i]);
        let (tag, end, kinds) = piece(body, i);
        at = end;
        if !kinds.iter().any(|k| gone.contains(k)) {
            match value(tag, "kind") {
                Some(k) => {
                    let first = k.split(' ').next().unwrap_or("");
                    let mark = if tag.starts_with("<group ") || tag.starts_with("<mesh ") { format!(" data-piece=\"{first}\"") } else { String::new() };
                    out += &tag.replacen(&format!(" kind=\"{k}\""), &mark, 1);
                }
                None => out += tag,
            }
            continue;
        }
        let name = tag[1..].split([' ', '>', '/']).next().unwrap_or("");
        let mut deep = i32::from(!tag.ends_with("/>"));
        while deep > 0 {
            let Some(j) = body[at..].find('<').map(|j| at + j) else { break };
            let (tag, end, _) = piece(body, j);
            at = end;
            if tag.starts_with(&format!("</{name}>")) {
                deep -= 1;
            } else if tag[1..].split([' ', '>', '/']).next() == Some(name) && !tag.ends_with("/>") {
                deep += 1;
            }
        }
    }
    out + &body[at..]
}

impl Set {
    fn kinds(&self) -> Vec<Vec<&'static str>> {
        self.body.match_indices('<').map(|(i, _)| piece(self.body, i).2).filter(|k| !k.is_empty()).collect()
    }

    pub fn pieces(&self) -> Vec<&'static str> {
        let mut out: Vec<&str> = vec![];
        for k in self.kinds() {
            if !out.contains(&k[0]) {
                out.push(k[0]);
            }
        }
        out
    }

    pub fn deep(&self) -> Option<f64> {
        let words: Vec<&str> = self.free.split_whitespace().collect();
        let at = words.iter().position(|w| w.trim_end_matches(['.', ',']) == "deep")?;
        words[at.checked_sub(1)?].parse().ok()
    }

    pub fn holds(&self, word: &str) -> bool {
        self.kinds().iter().any(|k| k.contains(&word))
    }

    pub fn tag(&self) -> String {
        format!("<set name=\"{}\" colors=\"{}\"{}/>", self.name, self.colors.join(" "), self.joints.iter().map(|j| format!(" {}=\"{}\"", j.0, j.1)).collect::<String>())
    }

    pub fn about(&self) -> String {
        let own = self.pieces();
        let less = if own.is_empty() { String::new() } else { format!("\n  Can be left out, so your own does not stand there twice: without=\"{}\"{}", own[0], if own.len() > 1 { format!(" (also: {})", own[1..].join(", ")) } else { String::new() }) };
        format!("{}\n  {}\n  Free for the product: {}{less}\n  Camera that fits: {}\n  Looks best with light=\"{}\"; every light and <mood> works.", self.tag(), self.note, self.free, self.shot, self.light)
    }
}

fn dusk(name: Option<&str>) -> f64 {
    match name.map(str::trim) {
        Some("night") => 1.0,
        Some("golden") => 0.6,
        Some("studio") => 0.8,
        _ => 0.0,
    }
}

fn lamps(world: &str) -> String {
    let head = &world[..world.find('>').unwrap_or(world.len())];
    let mut now = dusk(value(head, "light"));
    let mut said = format!("{now}");
    let secs = |v: Option<&str>| v.and_then(|v| v.trim().trim_end_matches('s').parse::<f64>().ok());
    let mut moods: Vec<(f64, f64, f64)> = world
        .match_indices("<mood")
        .filter_map(|(i, _)| {
            let tag = &world[i + 5..i + world[i..].find('>')?];
            let tag = tag.trim_end_matches('/');
            Some((secs(value(tag, "at"))?, secs(value(tag, "over")).unwrap_or(2.0).max(0.01), dusk(Some(value(tag, "light")?))))
        })
        .collect();
    moods.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (at, over, to) in moods {
        if to != now {
            said += &format!(" + ({})*ramp(t, {at}, {})", to - now, at + over);
        }
        now = to;
    }
    said
}

fn picked(body: &str) -> String {
    let mut parts = body.split("\"@@");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let (list, rest) = part.split_once('"').unwrap_or((part, ""));
        let (at, list) = list.split_once(' ').unwrap_or(("0", list));
        let all: Vec<&str> = list.split_whitespace().collect();
        let at = at.parse::<f64>().unwrap_or(0.0) as usize;
        out += &format!("\"{}\"{rest}", all.get(at % all.len().max(1)).unwrap_or(&"#888888"));
    }
    out
}

fn made(attrs: &str, world: &str) -> Result<String, String> {
    let name = value(attrs, "name").unwrap_or("");
    let Some(s) = all().into_iter().find(|s| s.name == name) else {
        return Err(format!("\"{name}\" is not a ready place. Use one of: {}. `postyframes sets` tells what each shows", all().iter().map(|s| s.name).collect::<Vec<_>>().join(", ")));
    };
    let known = ["name", "id", "pos", "turn", "scale", "opacity", "from", "to", "colors", "seed", "avoid", "without"];
    let joints: Vec<&str> = s.joints.iter().map(|j| j.0).collect();
    let wrong = crate::known::ready("set", name, &known, &joints, attrs);
    if !wrong.is_empty() {
        return Err(wrong.join(". "));
    }
    let seed = value(attrs, "seed").unwrap_or("1").trim();
    let seed: u32 = seed.parse().map_err(|_| format!("<set> seed=\"{seed}\" is a whole number, like seed=\"3\": another number lays the place out differently"))?;
    let given: Vec<&str> = value(attrs, "colors").unwrap_or("").split_whitespace().collect();
    let gone: Vec<&str> = value(attrs, "without").unwrap_or("").split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    if let Some(w) = gone.iter().find(|w| !s.holds(w)) {
        return Err(format!("<set name=\"{name}\"> has no {w} to leave out. without= takes: {}", s.pieces().join(", ")));
    }
    let mut body = bare(s.body, &gone).replace("$seed", &seed.to_string());
    for (i, key) in KEYS.iter().enumerate() {
        body = body.replace(key, given.get(i).or(s.colors.get(i)).copied().unwrap_or("#888888"));
    }
    let auto = lamps(world);
    let mut joints = s.joints.clone();
    joints.sort_by_key(|j| std::cmp::Reverse(j.0.len()));
    for (joint, usual) in joints {
        let v = value(attrs, joint).unwrap_or(usual).trim().trim_start_matches('{').trim_end_matches('}');
        let v = if v == "auto" { &auto } else { v };
        body = body.replace(&format!("@{joint}"), &format!("({v})"));
    }
    let kept: String = ["pos", "turn", "scale", "opacity", "from", "to", "avoid"].iter().filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\""))).collect();
    let body = crate::formula::repeat(&crate::formula::tidy(&body), &crate::formula::Names::new(), &mut 2_000_000)?;
    let body = picked(&body);
    Ok(format!("<group scenery=\"\"{kept}>{body}</group>"))
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len() + 1024);
    let mut rest = src;
    while let Some(i) = rest.find("<set ") {
        let Some(end) = crate::parts::tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let attrs = rest[i + 4..end].trim_end_matches('/').to_string();
        rest = &rest[end + 1..];
        rest = rest.trim_start().strip_prefix("</set>").unwrap_or(rest);
        let open = out.rfind("<world").filter(|w| !out[*w..].contains("</world"));
        let Some(open) = open else {
            if value(&attrs, "attributename").or(value(&attrs, "attributeName")).is_none() {
                bad.push(("<set>".to_string(), "<set> is a ready place for inside a <world>: <world light=\"day\"><set name=\"meadow\"/> … </world>".to_string()));
            }
            continue;
        };
        let world = format!("{}{}", &out[open..], &rest[..rest.find("</world").unwrap_or(rest.len())]);
        match made(&attrs, &world) {
            Ok(x) => out += &x,
            Err(m) => bad.push(("<set>".to_string(), m)),
        }
    }
    out + rest
}
