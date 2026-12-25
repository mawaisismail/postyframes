use crate::css::{Rule, Sheet, decls};
use ego_tree::NodeId;
use scraper::{ElementRef, Html};

pub const MARK: &str = "data-pf-side";
const WHOLE: [&str; 6] = ["split", "count-from", "level", "morph", "fit", "stagger"];
const FLAT: [&str; 9] = ["img", "svg", "video", "lottie", "world", "br", "canvas", "style", "captions"];

pub fn cut(sel: &str) -> Option<(String, bool)> {
    let (base, first) = [("::before", true), (":before", true), ("::after", false), (":after", false)].iter().find_map(|(end, first)| Some((sel.trim_end().strip_suffix(end)?, *first)))?;
    let open = base.is_empty() || base.ends_with(|c: char| c.is_whitespace() || ">+~".contains(c));
    Some((if open { format!("{base}*") } else { base.to_string() }, first))
}

pub fn said(v: &str) -> Result<Option<String>, String> {
    if matches!(v, "none" | "normal") {
        return Ok(None);
    }
    let way = |what: &str| Err(format!("content: {v} is not supported{what}. Write the text itself in quotes: content: \"1\""));
    let plain = crate::css::bare(v);
    if plain.contains("counter") {
        return way(": counters are not counted here");
    }
    if plain.contains("attr(") {
        return way(": attr() is not read here");
    }
    if plain.contains("url(") {
        return Err("content: url() is not supported. Write content: \"\" with a size and background: url(a.png) center / cover".into());
    }
    let (mut out, mut rest) = (String::new(), v.trim());
    while let Some(q) = rest.chars().next() {
        if q != '"' && q != '\'' {
            return way("");
        }
        let mut chars = rest[1..].char_indices().peekable();
        let mut end = None;
        while let Some((i, c)) = chars.next() {
            if c == q {
                end = Some(i + 2);
                break;
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let mut hex = String::new();
            while let Some((_, h)) = chars.peek().filter(|x| x.1.is_ascii_hexdigit() && hex.len() < 6) {
                hex.push(*h);
                chars.next();
            }
            if hex.is_empty() {
                out.extend(chars.next().map(|x| x.1));
            } else {
                out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                if chars.peek().is_some_and(|x| x.1 == ' ') {
                    chars.next();
                }
            }
        }
        let Some(end) = end else { return way("") };
        rest = rest[end..].trim_start();
    }
    Ok(Some(out))
}

fn won(e: ElementRef, sheet: &Sheet, side: Option<bool>, name: &str) -> Option<(String, usize)> {
    let hits = sheet.rules.iter().enumerate().filter(|(_, r)| r.side == side && r.selector.matches(&e));
    let ruled = hits.flat_map(|(i, r)| r.decls.iter().map(move |d| ((d.strong, r.weight, i), d))).filter(|x| x.1.name == name).max_by(|a, b| a.0.cmp(&b.0)).map(|x| x.1.clone());
    let own = e.value().attr("style").filter(|_| side.is_none()).and_then(|s| decls(s, 0).ok()).and_then(|l| l.into_iter().rfind(|d| d.name == name));
    let best = match (ruled, own) {
        (Some(r), Some(o)) => if r.strong && !o.strong { r } else { o },
        (r, o) => o.or(r)?,
    };
    Some((best.value, best.line))
}

fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn graft(d: &mut Html, html: &str) -> Option<NodeId> {
    let part = Html::parse_fragment(html).tree;
    let root = d.tree.extend_tree(part).id();
    let made = d.tree.get(root)?.descendants().find(|n| n.value().as_element().is_some_and(|e| e.attr(MARK).is_some()))?.id();
    d.tree.get_mut(made)?.detach();
    Some(made)
}

pub fn any(rules: &[Rule]) -> bool {
    rules.iter().any(|r| r.side.is_some())
}

pub fn write(d: &mut Html, sheet: &Sheet) -> Vec<(usize, String)> {
    let mut wrong: Vec<(usize, String)> = vec![];
    let hosts: Vec<NodeId> = d.tree.nodes().filter_map(ElementRef::wrap).filter(|e| e.value().name() == "scene" || e.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == "scene")).filter(|e| !FLAT.contains(&e.value().name()) && !e.ancestors().filter_map(ElementRef::wrap).any(|a| FLAT.contains(&a.value().name()))).map(|e| e.id()).collect();
    for host in hosts {
        let mut made = vec![];
        for first in [true, false] {
            let Some(e) = d.tree.get(host).and_then(ElementRef::wrap) else { continue };
            let Some((v, line)) = won(e, sheet, Some(first), "content") else { continue };
            let text = match said(&v) {
                Ok(Some(t)) => t,
                Ok(None) => continue,
                Err(m) => {
                    if !wrong.iter().any(|w| w.0 == line) {
                        wrong.push((line, m));
                    }
                    continue;
                }
            };
            let of = |name: &str, side: Option<bool>| won(e, sheet, side, name).map_or(String::new(), |x| x.0);
            let shown = of("display", None);
            let row = e.value().name() == "scene" && shown.is_empty() || ["flex", "grid"].iter().any(|k| shown.contains(k));
            let side = of("display", Some(first));
            let apart = of("position", Some(first)) == "absolute" || matches!(side.as_str(), "block" | "flex" | "grid" | "table");
            let kids: Vec<_> = e.children().collect();
            let words = kids.iter().any(|k| k.value().as_text().is_some_and(|t| !t.trim().is_empty()) || k.value().as_element().is_some_and(|x| crate::film::inline(x.name()) && x.name() != "br"));
            let boxes = kids.iter().any(|k| k.value().as_element().is_some_and(|x| !crate::film::inline(x.name()) && crate::film::known(x.name())));
            let wrap = apart && !row && words && !boxes;
            if wrap && let Some(k) = WHOLE.iter().find(|k| e.value().attr(k).is_some()) {
                wrong.push((line, format!("a {} that is a box of its own does not work on an element with {k}. Put the {k} on a <span> or a <div> inside, or draw the box as a <div> beside the words", if first { "::before" } else { "::after" })));
                continue;
            }
            if wrap && of("background-clip", None).contains("text") | of("-webkit-background-clip", None).contains("text") {
                wrong.push((line, "a ::before or ::after that is a box of its own does not work on words with background-clip: text. Put those words into a <div> inside".into()));
                continue;
            }
            made.push((first, text, apart || row, wrap));
        }
        if made.iter().any(|m| m.3) {
            let kids: Vec<NodeId> = d.tree.get(host).map(|n| n.children().filter(|k| !k.value().as_element().is_some_and(|x| crate::film::silent(x.name()))).map(|k| k.id()).collect()).unwrap_or_default();
            if let Some(w) = graft(d, &format!("<div {MARK}=\"words\"></div>")) {
                for k in kids {
                    if let Some(mut n) = d.tree.get_mut(w) {
                        n.append_id(k);
                    }
                }
                if let Some(mut h) = d.tree.get_mut(host) {
                    h.append_id(w);
                }
            }
        }
        for (first, text, apart, _) in made {
            let name = if first { "before" } else { "after" };
            let own = if apart { " data-pf-apart=\"1\"" } else { "" };
            let Some(new) = graft(d, &format!("<span {MARK}=\"{name}\"{own}>{}</span>", safe(&text))) else { continue };
            if let Some(mut h) = d.tree.get_mut(host) {
                if first { h.prepend_id(new) } else { h.append_id(new) };
            }
        }
    }
    wrong
}
