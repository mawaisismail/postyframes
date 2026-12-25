use crate::parts::{attrs, tag_end};

const TEXT: [&str; 10] = ["h1", "h2", "h3", "h4", "h5", "h6", "p", "span", "b", "strong"];
const WORDS: &str = "crumble, fall, stamp, settle, unfold, hinge, roll, gather, scatter";

fn seconds(args: &[&str], d: f64) -> f64 {
    args.iter().find_map(|a| a.strip_suffix('s').and_then(|v| v.parse::<f64>().ok())).filter(|v| *v > 0.0 && *v <= 20.0).unwrap_or(d)
}

fn sized(v: &str) -> Option<(f64, &str)> {
    let cut = v.find(|c: char| c.is_ascii_alphabetic() || c == '%')?;
    Some((v[..cut].parse().ok()?, &v[cut..]))
}

fn chance(n: usize, i: usize, k: usize) -> f64 {
    (crate::film::hash(format!("{n}|{i}|{k}").as_bytes()) % 10_000) as f64 / 10_000.0
}

fn styled(head: &str, add: &str, more: &str) -> String {
    let mut head = head.to_string();
    for q in ['"', '\''] {
        if let Some(i) = head.find(&format!("motion={q}")) {
            let end = head[i + 8..].find(q).map_or(head.len(), |k| i + 8 + k + 1);
            head.replace_range(i..end, "");
        }
    }
    let slash = head.trim_end().ends_with('/');
    let mut head = head.trim_end().trim_end_matches('/').trim_end().to_string();
    if !add.is_empty() {
        match head.find("style=\"") {
            Some(i) => {
                let end = head[i + 7..].find('"').map_or(head.len(), |k| i + 7 + k);
                head.insert_str(end, &format!("; {add}"));
            }
            None => head += &format!(" style=\"{add}\""),
        }
    }
    head + more + if slash { "/" } else { "" }
}

fn inside<'a>(name: &str, body: &'a str) -> Option<(&'a str, &'a str)> {
    let (open, shut) = (format!("<{name}"), format!("</{name}>"));
    let (mut depth, mut at) = (1, 0);
    loop {
        let close = body[at..].find(&shut)? + at;
        let again = body[at..close].find(&open).map(|k| k + at).filter(|k| body[k + open.len()..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/'));
        match again {
            Some(k) => {
                let end = tag_end(&body[k..])? + k;
                if !body[..end].ends_with('/') {
                    depth += 1;
                }
                at = end + 1;
            }
            None => {
                depth -= 1;
                if depth == 0 {
                    return Some((&body[..close], &body[close + shut.len()..]));
                }
                at = close + shut.len();
            }
        }
    }
}

fn children(inner: &str, mut each: impl FnMut(usize, &str) -> String) -> String {
    let (mut out, mut rest, mut depth, mut i) = (String::with_capacity(inner.len() + 256), inner, 0usize, 0usize);
    while let Some(k) = rest.find('<') {
        let tail = &rest[k + 1..];
        let Some(end) = tag_end(tail) else { break };
        let tag = &tail[..end];
        out.push_str(&rest[..=k]);
        if tag.starts_with('/') {
            depth = depth.saturating_sub(1);
            out.push_str(tag);
        } else if tag.starts_with('!') {
            out.push_str(tag);
        } else {
            let name = &tag[..tag.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(tag.len())];
            let closed = tag.trim_end().ends_with('/') || ["img", "br", "let", "input", "hr"].contains(&name);
            if depth == 0 && !["style", "let", "defs", "title"].contains(&name) {
                out.push_str(name);
                out.push_str(&each(i, &tag[name.len()..]));
                i += 1;
            } else {
                out.push_str(tag);
            }
            if !closed {
                depth += 1;
            }
        }
        out.push('>');
        rest = &tail[end + 1..];
    }
    out + rest
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let (mut frames, mut n) = (String::new(), 0);
    let made = walk(src, bad, &mut frames, &mut n);
    if frames.is_empty() {
        return made;
    }
    match made.find("<film").and_then(|i| tag_end(&made[i..]).map(|e| i + e + 1)) {
        Some(i) => format!("{}<style>{frames}</style>{}", &made[..i], &made[i..]),
        None => made,
    }
}

fn walk(src: &str, bad: &mut Vec<(String, String)>, frames: &mut String, n: &mut usize) -> String {
    let mut out = String::with_capacity(src.len() + 512);
    let mut rest = src;
    while let Some(i) = rest.find('<') {
        let tail = &rest[i + 1..];
        let skip = if tail.starts_with("style") { tail.find("</style>") } else if tail.starts_with("!--") { tail.find("-->") } else { None };
        if let Some(k) = skip {
            out.push_str(&rest[..i + 1 + k]);
            rest = &tail[k..];
            continue;
        }
        let name = &tail[..tail.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(tail.len())];
        let Some(end) = tag_end(tail).filter(|e| !name.is_empty() && (tail[..*e].contains(" motion=\"") || tail[..*e].contains(" motion='"))) else {
            out.push_str(&rest[..=i]);
            rest = tail;
            continue;
        };
        out.push_str(&rest[..=i]);
        out.push_str(name);
        let head = &tail[name.len()..end];
        let a = attrs(head.trim_end().trim_end_matches('/'));
        let said = a.get("motion").copied().unwrap_or("");
        let mut parts = said.split_whitespace();
        let word = parts.next().unwrap_or("");
        let args: Vec<&str> = parts.collect();
        *n += 1;
        let k = *n;
        let plain = |anim: &str, d: f64, ease: &str, origin: &str| format!("animation: {anim} {}s {ease} both{}", seconds(&args, d), if origin.is_empty() { String::new() } else { format!("; transform-origin: {origin}") });
        let split = if TEXT.contains(&name) && !a.contains_key("split") { " split=\"letters\" stagger=\"0.05s\"" } else { "" };
        let mut kids: Option<bool> = None;
        let fresh = match word {
            "crumble" => Ok(styled(head, &plain("crumble", 0.7, "ease-in", ""), split)),
            "fall" => Ok(styled(head, &plain("fall", 0.8, "linear", ""), "")),
            "stamp" => Ok(styled(head, &plain("stamp", 0.45, "ease-out", ""), "")),
            "settle" => Ok(styled(head, &plain("settle", 1.3, "ease-out", "50% 0%"), "")),
            "unfold" => match args.iter().find(|x| !x.ends_with('s')).copied().unwrap_or("down") {
                "down" => Ok(styled(head, &plain("unfold", 0.6, "ease-out", "50% 0%"), "")),
                "up" => Ok(styled(head, &plain("unfold", 0.6, "ease-out", "50% 100%"), "")),
                "right" => Ok(styled(head, &plain("unfold-side", 0.6, "ease-out", "0% 50%"), "")),
                "left" => Ok(styled(head, &plain("unfold-side", 0.6, "ease-out", "100% 50%"), "")),
                x => Err(format!("motion=\"unfold {x}\" is not known. Use unfold down, up, left or right")),
            },
            "hinge" => {
                let side = args.iter().find(|x| ["left", "right"].contains(x)).copied().unwrap_or("left");
                let turn = args.iter().find_map(|x| x.trim_end_matches("deg").parse::<f64>().ok()).unwrap_or(110.0).abs();
                let (origin, turn) = if side == "left" { ("0% 100%", -turn) } else { ("100% 100%", turn) };
                *frames += &format!("@keyframes pf-m{k} {{ from {{ transform: rotate(0deg) }} to {{ transform: rotate({turn}deg) }} }}\n");
                Ok(styled(head, &plain(&format!("pf-m{k}"), 0.7, "overshoot", origin), ""))
            }
            "roll" => match args.iter().filter(|x| !x.ends_with('s') || x.ends_with("px")).filter_map(|x| sized(x)).collect::<Vec<_>>().as_slice() {
                [] => Err("motion=\"roll\" needs how far: motion=\"roll 760px\", and the wheel's width after it for an exact turn: motion=\"roll 760px 92px\"".to_string()),
                far => {
                    let turn = far.get(1).filter(|w| w.1 == far[0].1 && w.0 > 0.0).map_or(360.0 * far[0].0.signum(), |w| 360.0 * far[0].0 / (std::f64::consts::PI * w.0));
                    *frames += &format!("@keyframes pf-m{k} {{ from {{ transform: translateX(0{u}) rotate(0deg) }} to {{ transform: translateX({}{u}) rotate({turn:.1}deg) }} }}\n", far[0].0, u = far[0].1);
                    Ok(styled(head, &plain(&format!("pf-m{k}"), 1.2, "ease-out", ""), ""))
                }
            },
            "gather" | "scatter" => {
                kids = Some(word == "gather");
                Ok(styled(head, "", ""))
            }
            "" => Err("motion=\"\" is empty".to_string()),
            x => Err(format!("motion=\"{x}\" is not known. Use {WORDS}")),
        };
        let fresh = fresh.unwrap_or_else(|m| {
            bad.push((format!("<{name}>"), m));
            styled(head, "", "")
        });
        out.push_str(&fresh);
        out.push('>');
        rest = &tail[end + 1..];
        let Some(coming) = kids else { continue };
        let Some((inner, after)) = inside(name, rest) else { continue };
        let (d, at) = (seconds(&args, 0.9), a.get("at").copied());
        let moved = children(inner, |i, child| {
            let (x, y, r) = (120.0 * chance(k, i, 0) - 60.0, 110.0 * chance(k, i, 1) - 55.0, 240.0 * chance(k, i, 2) - 120.0);
            let far = format!("opacity: 0; transform: translate({x:.0}vw, {y:.0}vh) rotate({r:.0}deg) scale(0.6)");
            let near = "opacity: 1; transform: translate(0vw, 0vh) rotate(0deg) scale(1)";
            *frames += &if coming { format!("@keyframes pf-m{k}-{i} {{ from {{ {far} }} 30% {{ opacity: 1 }} to {{ {near} }} }}\n") } else { format!("@keyframes pf-m{k}-{i} {{ from {{ {near} }} 70% {{ opacity: 1 }} to {{ {far} }} }}\n") };
            let wait = i as f64 * 0.05;
            let more = match at.filter(|_| !child.contains(" at=")) {
                Some(t) => format!(" at=\"{t}\""),
                None => String::new(),
            };
            styled(child, &format!("animation: pf-m{k}-{i} {d}s {} {wait:.2}s both", if coming { "ease-out" } else { "ease-in" }), &more)
        });
        out.push_str(&walk(&moved, bad, frames, n));
        out.push_str(&format!("</{name}>"));
        rest = after;
    }
    out + rest
}
