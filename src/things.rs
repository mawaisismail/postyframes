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
            let mut s = Solid { name, also, colors: vec![], joints: vec![], front: "+x", nose: false, rolls: None, steam: None, screen: None, note: "", body: "" };
            let mut rest = body;
            while let Some(line) = rest.lines().next() {
                if let Some(v) = line.strip_prefix("colors: ") {
                    s.colors = v.split_whitespace().collect();
                } else if let Some(v) = line.strip_prefix("joints: ") {
                    s.joints = v.split_whitespace().filter_map(|j| j.split_once('=')).collect();
                } else if let Some(v) = line.strip_prefix("front: ") {
                    (s.front, s.nose) = (v.trim(), v.trim() == "+x");
                } else if let Some((j, r)) = line.strip_prefix("rolls: ").and_then(|v| v.split_once(' ')) {
                    s.rolls = r.trim().parse().ok().map(|r| (j, r));
                } else if let Some(v) = line.strip_prefix("steam: ") {
                    s.steam = Some(v.trim());
                } else if let Some(v) = line.strip_prefix("screen: ") {
                    s.screen = Screen::read(v);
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
    pub front: &'static str,
    pub nose: bool,
    pub rolls: Option<(&'static str, f64)>,
    pub steam: Option<&'static str>,
    pub screen: Option<Screen>,
    pub note: &'static str,
    pub body: &'static str,
}

#[derive(Clone, Copy)]
pub struct Screen {
    pub from: usize,
    pub to: usize,
    pub wide: u32,
    pub face: &'static str,
}

impl Screen {
    fn read(v: &'static str) -> Option<Screen> {
        let (lines, rest) = v.split_once(' ')?;
        let (wide, face) = rest.split_once(' ')?;
        let (from, to) = lines.split_once('-')?;
        Some(Screen { from: from.parse().ok()?, to: to.parse().ok()?, wide: wide.parse().ok()?, face })
    }

    fn put(&self, body: &str, mesh: &str) -> String {
        let mut out = String::with_capacity(body.len() + mesh.len());
        for (i, line) in body.lines().enumerate().filter(|(i, _)| *i + 1 <= self.from || *i + 1 > self.to) {
            out += if i + 1 == self.from { mesh } else { line };
            out.push('\n');
        }
        out
    }
}

const SHOWS: [&str; 7] = ["screen", "screen-start", "screen-skip", "screen-loop", "screen-volume", "screen-fit", "screen-glare"];

pub const APP: &str = include_str!("../assets/screen.html");

pub fn with_screens() -> String {
    solids().iter().filter(|s| s.screen.is_some()).map(|s| s.name).collect::<Vec<_>>().join(" and ")
}

fn shown(name: &str, screen: Option<Screen>, attrs: &str, skin: Option<&str>) -> Result<Option<String>, String> {
    let has = |k: &str| value(attrs, k).is_some() || bare(attrs, k);
    let file = value(attrs, "screen");
    let place = format!("<thing name=\"{name}\">");
    let Some(asked) = SHOWS.iter().find(|k| has(k)).copied().or(skin.map(|_| "<skin>")) else { return Ok(None) };
    let Some(s) = screen else {
        if file.is_none() && skin.is_none() {
            return Ok(None);
        }
        let asked = if file.is_some() { "screen" } else { "<skin>" };
        return Err(format!("{place} has no screen, so {asked} does nothing on it. These have one: {}", with_screens()));
    };
    if file.is_some() && skin.is_some() {
        return Err(format!("{place} has screen=\"{}\" and a <skin>: a screen shows one of them", file.unwrap_or("")));
    }
    if file.is_none_or(|f| f.trim().is_empty()) && skin.is_none() {
        return Err(format!("{place} {asked} needs something to show: screen=\"app.mp4\", screen=\"app.png\" or a <skin> with HTML inside the <thing>"));
    }
    let film = file.is_some_and(crate::sound::moving);
    if let Some(k) = [("screen-start", "=\"1s\""), ("screen-skip", "=\"1s\""), ("screen-loop", ""), ("screen-volume", "=\"0.6\"")].into_iter().find(|k| has(k.0) && !film) {
        return Err(format!("{place} {} belongs to a video in screen, like screen=\"app.mp4\" {}{}", k.0, k.0, k.1));
    }
    let fit = value(attrs, "screen-fit").unwrap_or("cover");
    if !["cover", "contain"].contains(&fit) {
        return Err(format!("{place} screen-fit=\"{fit}\" is cover (fills the screen, cut from the middle) or contain (keeps all of it, with black beside it)"));
    }
    if let Some(v) = value(attrs, "screen-volume").filter(|v| !v.trim().parse::<f64>().is_ok_and(|v| (0.0..=4.0).contains(&v))) {
        return Err(format!("{place} screen-volume=\"{v}\" is how loud the video is, a number from 0 to 4, like screen-volume=\"0.6\""));
    }
    let glare = value(attrs, "screen-glare").map(|v| v.trim().parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or_else(|| format!("{place} screen-glare=\"{v}\" is how much light the glass throws back, 0 to 1, like screen-glare=\"0.3\""))).transpose()?.unwrap_or(0.0);
    let mut mesh = format!("{} color=\"#000000\" glow=\"1\" light=\"off\" data-screen=\"{}\" data-wide=\"{}\" data-fit=\"{fit}\" data-glare=\"{glare}\"", s.face, file.unwrap_or(""), s.wide);
    for k in ["start", "skip"] {
        mesh += &value(attrs, &format!("screen-{k}")).map_or(String::new(), |v| format!(" data-{k}=\"{v}\""));
    }
    if has("screen-loop") {
        mesh += " data-loop=\"1\"";
    }
    Ok(Some(format!("{mesh}>{}</mesh>", skin.unwrap_or(""))))
}

fn heard(attrs: &str) -> Option<String> {
    let (file, volume) = (value(attrs, "screen")?, value(attrs, "screen-volume")?);
    if !crate::sound::moving(file) || volume.trim().parse() == Ok(0.0) {
        return None;
    }
    let more: String = ["start", "skip"].iter().filter_map(|k| value(attrs, &format!("screen-{k}")).map(|v| format!(" {k}=\"{v}\""))).collect();
    let turns = if value(attrs, "screen-loop").is_some() || bare(attrs, "screen-loop") { " loop" } else { "" };
    Some(format!("<audio src=\"{file}\" volume=\"{volume}\" fade-out=\"0.2s\"{more}{turns} data-heard></audio>"))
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
    pub fn faces(&self) -> &'static str {
        match (self.front, self.nose) {
            ("+z", _) => "Front +z: it faces the camera at turn 0, and this side leads on a path with turn.",
            (_, true) => "Front +x: its nose points to the right at turn 0, and leads on a path with turn. turn=\"0 -90 0\" points it at the camera.",
            _ => "Front +z: it faces the camera at turn 0. On a path with turn its right side (+x) leads.",
        }
    }

    pub fn tag(&self, id: &str) -> String {
        format!("<thing name=\"{}\" id=\"{id}\" pos=\"0 0 0\" colors=\"{}\"{}/>", self.name, self.colors.join(" "), self.joints.iter().map(|j| format!(" {}=\"{}\"", j.0, j.1)).collect::<String>())
    }
}

const FREE: [&str; 21] = ["arm", "elbow", "head", "hour", "minute", "wheel", "steer", "propeller", "spin", "face", "brush", "pan", "wag", "look", "nod", "drum", "bob", "day", "sweep", "stitch", "swing"];

pub fn zero_to_one(thing: &str, joint: &str) -> bool {
    match joint {
        "tilt" => thing == "watering-can",
        "open" => thing != "scissors",
        "tip" => thing != "bird-feeder",
        _ => !FREE.contains(&joint),
    }
}

fn only_light(body: &str, joint: &str) -> bool {
    let mark = format!("@{joint}");
    let moved: Vec<&str> = body.match_indices(&mark)
        .filter(|(i, _)| !body[i + mark.len()..].starts_with(|c: char| c.is_alphanumeric()))
        .filter_map(|(i, _)| body[..i].rsplit_once("=\"")?.0.rsplit(char::is_whitespace).next())
        .collect();
    moved.iter().any(|a| ["power", "beam"].contains(a)) && moved.iter().all(|a| ["power", "beam", "opacity", "glow", "color", "reach", "cone"].contains(a))
}

fn solid(name: &str, attrs: &str, skin: Option<&str>, bad: &mut Vec<(String, String)>) -> Result<String, String> {
    let found = solids().into_iter().find(|s| s.name == name);
    let screen = shown(name, found.as_ref().and_then(|s| s.screen), attrs, skin)?;
    let Some(s) = found else {
        if let Some(tag) = crate::objects::thing(name, attrs) {
            return Ok(tag);
        }
        let near: Vec<&str> = find_solids(name).iter().map(|s| s.name).collect();
        return Err(format!("\"{name}\" is not a 3D object of the library. {}`postyframes things 3d` lists all of them", if near.is_empty() { String::new() } else { format!("Close: {}. ", near.join(", ")) }));
    };
    let joints: Vec<&str> = s.joints.iter().map(|j| j.0).collect();
    bad.extend(crate::known::ready("thing", name, &crate::known::THING[if s.screen.is_some() { 0 } else { SHOWS.len() }..], &joints, attrs).into_iter().map(|m| ("<thing>".to_string(), m)));
    let given: Vec<&str> = value(attrs, "colors").unwrap_or("").split_whitespace().collect();
    let mut body = match s.screen.zip(screen.as_ref()) {
        Some((at, _)) => at.put(s.body, "<screen>"),
        None => s.body.to_string(),
    };
    for (i, key) in ["$a", "$b", "$c", "$d"].iter().enumerate() {
        body = body.replace(key, given.get(i).or(s.colors.get(i)).copied().unwrap_or("#888888"));
    }
    let mut steam = s.steam.map_or(String::new(), |p| format!(" data-steam=\"{p}\""));
    let mut joints = s.joints.clone();
    joints.sort_by_key(|j| std::cmp::Reverse(j.0.len()));
    let rolled = s.rolls.filter(|_| value(attrs, "path").is_some()).map(|(j, r)| {
        let size = value(attrs, "scale").and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0).unwrap_or(1.0);
        (j, format!("travelled*{:.4}", 57.29577951308232 / r / size))
    });
    for (joint, usual) in joints {
        let usual = rolled.as_ref().filter(|r| r.0 == joint).map_or(usual, |r| r.1.as_str());
        let v = value(attrs, joint).unwrap_or(usual).trim().trim_start_matches('{').trim_end_matches('}');
        body = body.replace(&format!("@{joint}"), &format!("({v})"));
        steam = steam.replace(&format!("@{joint}"), &format!("({v})"));
    }
    let far: String = s.joints.iter().filter(|j| zero_to_one(name, j.0) && !only_light(s.body, j.0)).filter_map(|j| Some((j.0, value(attrs, j.0).or(OPENS.contains(&j.0).then_some(j.1))?))).filter(|j| OPENS.contains(&j.0) || !j.1.trim().parse::<f64>().is_ok_and(|v| (-0.25..=1.25).contains(&v))).map(|j| format!(" data-joint-{}=\"{}\"", j.0, j.1)).collect();
    if let Some(id) = value(attrs, "id") {
        body = body.replace("id=\"", &format!("id=\"{id}-"));
    } else {
        body = body.replace(" id=\"", " data-part=\"");
    }
    let kept = kept(attrs, crate::known::THING[SHOWS.len()..].iter().copied().filter(|k| !["name", "colors"].contains(k)));
    let shows = value(attrs, "screen").filter(|f| screen.is_some() && crate::sound::moving(f)).map_or("", |_| " data-shows=\"video\"");
    let body = crate::formula::repeat(&body, &crate::formula::Names::new(), &mut 200_000)?;
    let body = screen.map_or(body.clone(), |m| body.replacen("<screen>", &m, 1));
    let made = crate::stuff::of_thing(name).map_or(String::new(), |m| format!(" data-made=\"{m}\""));
    let front = if value(attrs, "path").is_some() && s.front != "+x" { format!(" data-front=\"{}\"", s.front) } else { String::new() };
    Ok(format!("<group data-ready=\"{name}\"{kept}{made}{front}{shows}{steam}{far}>{body}</group>"))
}

pub const OPENS: [&str; 3] = ["door", "open", "lid"];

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

pub fn bare(attrs: &str, key: &str) -> bool {
    crate::parts::attrs(attrs).get(key).is_some_and(|v| v.is_empty())
}

fn kept<'a>(attrs: &str, names: impl Iterator<Item = &'a str>) -> String {
    names.filter_map(|k| value(attrs, k).map(|v| format!(" {k}=\"{v}\"")).or(bare(attrs, k).then(|| format!(" {k}")))).collect()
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

fn dressed(rest: &str, from: usize) -> (Option<&str>, usize) {
    let inner = &rest[from..];
    let start = inner.len() - inner.trim_start().len();
    if !inner[start..].starts_with("<skin") {
        return (None, from);
    }
    let Some(shut) = inner.find("</skin>").map(|i| i + 7) else { return (None, from) };
    let gap = inner[shut..].len() - inner[shut..].trim_start().len();
    if !inner[shut + gap..].starts_with("</thing>") {
        return (None, from);
    }
    (Some(&inner[start..shut]), from + shut + gap)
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
            let (skin, after) = if rest[..end].ends_with('/') { (None, end + 1) } else { dressed(rest, end + 1) };
            let skin = skin.map(|s| expand(s, bad));
            if let Some((tag, at)) = heard(attrs).zip(out.rfind("<scene").and_then(|i| crate::parts::tag_end(&out[i..]).map(|e| i + e + 1))) {
                out.insert_str(at, &tag);
            }
            match solid(name, attrs, skin.as_deref(), bad) {
                Ok(x) => match value(attrs, "data-line").zip(x.find(' ').min(x.find('>'))) {
                    Some((line, cut)) => out += &format!("{} data-line=\"{line}\" data-called=\"{name}\"{}", &x[..cut], &x[cut..]),
                    None => out += &x,
                },
                Err(m) => bad.push(("<thing>".to_string(), m)),
            }
            rest = rest[after..].trim_start_matches("</thing>");
            continue;
        }
        let size = value(attrs, "size").and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(300.0);
        let (x, y) = (value(attrs, "x").unwrap_or("0"), value(attrs, "y").unwrap_or("0"));
        let kept = kept(attrs, ["id", "class", "style", "opacity", "transform"].into_iter().chain(crate::silent::FLAT.split(' ')));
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

#[cfg(test)]
mod tests {
    use super::expand;

    fn lost(before: &str, thing: &str, after: &str, key: &str) -> bool {
        [format!("{key}=\"1\""), key.to_string()].iter().any(|said| {
            let mut bad = vec![];
            let out = expand(&format!("{before}<thing name=\"{thing}\" {said}/>{after}"), &mut bad);
            let head = out[before.len()..].split('>').next().unwrap();
            crate::parts::attrs(head.split_once(' ').unwrap().1).get(key).is_none() && !bad.iter().any(|b| b.1.contains(&format!(" {key}=")))
        })
    }

    #[test]
    fn the_note_of_every_object_says_which_joints_run_from_0_to_1() {
        for s in super::solids() {
            for (j, usual) in &s.joints {
                let clauses: Vec<&str> = s.note.split(['.', ';']).filter(|c| c.split(|c: char| !c.is_alphanumeric()).any(|w| w == *j)).collect();
                assert!(!clauses.is_empty(), "{} {j}", s.name);
                let usual: f64 = usual.parse().unwrap();
                if super::zero_to_one(s.name, j) {
                    assert!((0.0..=1.0).contains(&usual) && (s.note.contains("0 to 1") || s.note.contains("(1)")), "{} {j}", s.name);
                } else {
                    assert!(!s.note.contains(&format!("{j} 0 to 1")) && (s.note.contains("degrees") || s.note.contains("turns it") || ["day", "stitch"].contains(j)), "{} {j}", s.name);
                }
            }
        }
    }

    #[test]
    fn a_thing_loses_no_attribute_without_a_word() {
        let mut names: Vec<&str> = ["mesh", "group", "model", "text"].iter().flat_map(|t| crate::known::names(t)).chain(crate::physics::WORDS).collect();
        names.retain(|k| *k != "name" && *k != "colors");
        let object = "forklift-blue-a01";
        assert!(crate::objects::exact(object).is_some());
        for thing in ["cardboard-box", object] {
            let gone: Vec<&&str> = names.iter().filter(|k| lost("<world>", thing, "</world>", k)).collect();
            assert!(gone.is_empty(), "<thing name=\"{thing}\"> in a <world> drops {gone:?}: pass them on in known::THING, or let check say that they do nothing");
        }
        let gone: Vec<&str> = crate::silent::flat().into_iter().filter(|k| !crate::silent::told("thing", k) && !["name", "x", "y", "size", "colors"].contains(k) && lost("<svg>", "cup", "</svg>", k)).collect();
        assert!(!lost("<world>", object, "</world>", "colors"));
        assert!(gone.is_empty(), "a flat <thing> drops {gone:?}: pass them on in things::expand, or let check say that they do nothing");
    }

    #[test]
    fn a_word_inside_a_value_is_no_attribute() {
        let out = expand("<world><thing name=\"cardboard-box\" sound=\"ball falls hard, soft\" solid/></world>", &mut vec![]);
        let head = crate::parts::attrs(out.split("<group").nth(1).unwrap().split('>').next().unwrap());
        assert!(head.contains_key("solid") && !head.contains_key("falls") && !head.contains_key("soft"), "{head:?}");
    }
}
