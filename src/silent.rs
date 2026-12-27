use crate::{
    film::Problem,
    known::steps,
    tags::{self as source, Tag},
};
use std::{collections::BTreeMap, path::Path};

const EVERY: &str = "id class style title lang role tabindex translate spellcheck contenteditable draggable slot part is nonce itemprop itemscope itemtype";
const HTML: &str = "over at dir until sound depth decorative join path time ease arc turn tip loop motion split stagger fit count-from count-duration count-delay count-ease mirror becomes tips falls lands push hang solid bounce mass grip made soft moves goal volume shutter";
const PLAIN: &str = "alt loading decoding fetchpriority crossorigin referrerpolicy srcset sizes href target rel download type start value reversed cite datetime for name";
pub const FLAT: &str = "at until join sound motion decorative tips falls lands push hang solid bounce mass grip made soft moves goal volume over-music stagger morph each hold level liquid level-time";
const SVG: &str = "accumulate additive alignment-baseline amplitude attributename attributetype azimuth basefrequency baseline-shift baseprofile begin bias by calcmode clip clip-path clip-rule clippathunits color color-interpolation color-interpolation-filters color-rendering cursor cx cy d diffuseconstant direction display divisor dominant-baseline dur dx dy edgemode elevation end enable-background exponent fill fill-opacity fill-rule filter filterunits flood-color flood-opacity font font-family font-feature-settings font-size font-size-adjust font-stretch font-style font-variant font-variant-numeric font-weight fr from fx fy glyph-orientation-vertical gradienttransform gradientunits height href image-rendering in in2 intercept isolation k1 k2 k3 k4 kernelmatrix kerning keypoints keysplines keytimes lengthadjust letter-spacing lighting-color limitingconeangle marker marker-end marker-mid marker-start markerheight markerunits markerwidth mask mask-type maskcontentunits maskunits max media method min mix-blend-mode mode numoctaves offset opacity operator order orient origin overflow paint-order path pathlength patterncontentunits patterntransform patternunits pointer-events points pointsatx pointsaty pointsatz preservealpha preserveaspectratio primitiveunits r radius refx refy repeatcount repeatdur result rotate rx ry scale seed shape-rendering side slope spacing specularconstant specularexponent spreadmethod startoffset stddeviation stitchtiles stop-color stop-opacity stroke stroke-dasharray stroke-dashoffset stroke-linecap stroke-linejoin stroke-miterlimit stroke-opacity stroke-width surfacescale systemlanguage tablevalues targetx targety text-anchor text-decoration text-rendering textlength to transform transform-box transform-origin type unicode-bidi values vector-effect version viewbox visibility white-space width word-spacing writing-mode x x1 x2 xchannelselector y y1 y2 ychannelselector z zoomandpan";
const SHAPES: [(&str, &str); 7] = [("circle", "cx cy r"), ("ellipse", "cx cy rx ry"), ("rect", "x y width height rx ry"), ("line", "x1 y1 x2 y2"), ("path", "d"), ("polyline", "points"), ("polygon", "points")];
const SIZES: &str = "cx cy r rx ry x y width height x1 y1 x2 y2 d points";
const CSS: &str = "align-content align-items align-self animation animation-delay animation-duration aspect-ratio backdrop-filter background background-clip background-color background-image border border-bottom border-color border-left border-radius border-right border-style border-top bottom box-shadow box-sizing clip-path color display draw filter flex flex-basis flex-direction flex-grow flex-shrink flex-wrap font-family font-size font-style font-variant-numeric font-weight gap grid-column grid-row grid-template-columns grid-template-rows height inset justify-content justify-items justify-self left letter-spacing line-height margin margin-bottom margin-left margin-right margin-top mask-image max-height max-width min-height min-width mix-blend-mode object-fit object-position opacity outline outline-offset overflow padding padding-bottom padding-left padding-right padding-top place-content place-items position right text-align text-decoration text-shadow text-transform text-wrap top transform transform-origin white-space width z-index word-break";
const SKIP: [&str; 14] = ["moves", "world", "mark", "let", "source", "expect", "camera", "set", "script", "style", "story", "note", "title", "mood"];
const STILL: [&str; 5] = ["row", "backdrop", "meter", "phone", "browser"];

const OWN: [(&str, &str); 40] = [
    ("film", "width height fps feel grain shutter alive loop brand dir voice sound for"),
    ("scene", "duration enter camera gravity src"),
    ("img", "src"),
    ("video", "src skip start speed loop volume keep drop pauses punch words autoplay muted playsinline controls preload poster"),
    ("lottie", "src speed start loop"),
    ("captions", "look start words src skip fix"),
    ("voice", "start src words speaker speed"),
    ("audio", "src start skip fade-in fade-out loop volume under tempo autoplay controls preload"),
    ("sound", "name make at start volume over-music"),
    ("repeat", "n as"),
    ("draw", "js for opacity transform"),
    ("icon", "name"),
    ("thing", "name x y size colors opacity transform"),
    ("curve", "u x y steps close thick"),
    ("bars", "data each look"),
    ("levels", "data each"),
    ("ring", "value of label"),
    ("trend", "data"),
    ("crowd", "icon n lit columns"),
    ("steps", "items each"),
    ("ticks", "items each"),
    ("reorder", "items sort"),
    ("chat", "items each"),
    ("price", "from to"),
    ("stars", "n of"),
    ("week", "on"),
    ("funnel", "data each"),
    ("dial", "value unit label names time"),
    ("share", "value n names"),
    ("goal", "from to label time"),
    ("solid", "shape size sides colors spin tilt turn"),
    ("burst", "n hole colors"),
    ("meter", "n of look"),
    ("swarm", "n bad out hole icon"),
    ("phone", ""),
    ("browser", "title"),
    ("backdrop", "look"),
    ("ending", "name line icon font"),
    ("td", "colspan rowspan headers"),
    ("th", "colspan rowspan headers scope abbr"),
];

const MEANT: [(&str, &str); 26] = [
    ("start", "at"),
    ("begin", "at"),
    ("delay", "at"),
    ("when", "at"),
    ("appear", "at"),
    ("in", "at"),
    ("at", "start"),
    ("end", "until"),
    ("stop", "until"),
    ("out", "until"),
    ("hide", "until"),
    ("leave", "until"),
    ("gain", "volume"),
    ("vol", "volume"),
    ("rate", "speed"),
    ("playback-rate", "speed"),
    ("trim", "skip"),
    ("fadein", "fade-in"),
    ("fadeout", "fade-out"),
    ("transition", "enter"),
    ("length", "duration"),
    ("time", "duration"),
    ("effect", "motion"),
    ("animate", "motion"),
    ("count", "count-from"),
    ("autofit", "fit"),
];

const WISHES: [(&str, &str); 13] = [
    ("matte", "PostyFrames cannot cut a person or a thing out of a picture. Use a picture or a clip that is already cut out"),
    ("cutout", "PostyFrames cannot cut a person or a thing out of a picture. Use a picture or a clip that is already cut out"),
    ("chroma-key", "PostyFrames has no green screen. Use a clip that is already cut out"),
    ("chromakey", "PostyFrames has no green screen. Use a clip that is already cut out"),
    ("lut", "PostyFrames has no colour tables. Grade the clip before you use it"),
    ("grade", "PostyFrames has no colour grading. Grade the clip before you use it"),
    ("hidden", "the element is shown. Write style=\"display: none\", or take it out"),
    ("onclick", "nobody can click in a film"),
    ("keyframes", "write @keyframes in <style> and name them in style=\"animation: name 1s both\""),
    ("fill", "it works only inside an <svg>. Write style=\"background: …\" for a box or style=\"color: …\" for words"),
    ("stroke", "it works only inside an <svg>. Write style=\"border: 4px solid …\" for a box"),
    ("align", "write style=\"text-align: center\""),
    ("bgcolor", "write style=\"background: …\""),
];

fn has(list: &str, name: &str) -> bool {
    list.split(' ').any(|k| k == name)
}

fn own(tag: &str) -> Option<&'static str> {
    OWN.iter().find(|o| o.0 == tag).map(|o| o.1)
}

fn part(tag: &str) -> bool {
    crate::parts::NAMES.contains(&tag)
}

fn table(tag: &str, flat: bool) -> Vec<&'static str> {
    let lists: Vec<&str> = match tag {
        "film" | "captions" | "voice" | "audio" | "sound" | "repeat" | "draw" => vec![],
        t if part(t) && STILL.contains(&t) => vec!["decorative motion becomes"],
        t if part(t) => vec!["at decorative motion becomes"],
        "svg" | "icon" => vec![HTML, SVG],
        "thing" => vec![FLAT],
        _ if flat => vec![FLAT, SVG],
        _ => vec![HTML],
    };
    lists.into_iter().chain(own(tag)).flat_map(|l| l.split(' ')).filter(|k| !k.is_empty()).collect()
}

#[cfg(test)]
pub fn flat() -> Vec<&'static str> {
    [FLAT, SVG, HTML].iter().flat_map(|l| l.split(' ')).collect()
}

#[cfg(test)]
pub fn told(tag: &str, name: &str) -> bool {
    quiet(name) || say(tag, name, "1", true, &[]).is_some()
}

fn near<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let long = name.chars().count();
    let reach = match long {
        0..=2 => return None,
        3..=5 => 1,
        _ => 2,
    };
    let mut best = known.filter(|k| k.len() > 1 && (long > 3 || k.len() >= 3)).map(|k| (steps(name, k), k)).filter(|k| k.0 <= reach).collect::<Vec<_>>();
    best.sort_by_key(|k| k.0);
    best.first().map(|k| k.1)
}

fn quiet(name: &str) -> bool {
    name.starts_with("data-") || name.starts_with("aria-") || name.starts_with("xmlns") || name == "animation" || name.contains([':', '@', '{', '}', '$', '<']) || name.starts_with("on") && name.len() > 4 && name != "onclick" || has(EVERY, name)
}

fn asked(files: &source::Files, dir: &Path) -> (String, String) {
    let (mut code, mut css) = (String::new(), String::new());
    for (_, text) in files {
        for (name, out) in [("script", &mut code), ("style", &mut css)] {
            for (i, _) in text.match_indices(&format!("<{name}")) {
                let Some(open) = crate::note::end_of_tag(text, i) else { continue };
                let stop = text[open..].find(&format!("</{name}")).map_or(text.len(), |k| open + k);
                *out += &text[open..stop];
                out.push('\n');
                if let Some(file) = crate::parts::attrs(&text[i + name.len() + 1..open - 1]).get("src").filter(|f| name == "script" && !f.contains("//")) {
                    *out += &crate::film::fetch(dir, file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                    out.push('\n');
                }
            }
        }
    }
    (code, css)
}

fn used(name: &str, (code, css): &(String, String)) -> bool {
    let after = |text: &str, open: &str, ends: &[char]| text.match_indices(&format!("{open}{name}")).any(|(i, m)| text[i + m.len()..].starts_with(ends));
    after(css, "[", &[']', '=', '~', '^', '$', '*', '|', ' ']) || !code.is_empty() && (["\"", "'", "`"].iter().any(|q| after(code, q, &['"', '\'', '`'])) || after(code, "[", &[']', '=', '~', '^', '$', '*', '|']) || after(code, " ", &['=']))
}

fn idle(name: &str, value: &str) -> Option<String> {
    Some(match (name, value) {
        ("white-space", v) if v.starts_with("pre") || v == "break-spaces" => format!("white-space: {v} does nothing: spaces and line ends count as one space. Use <pre>, which keeps them, or write <br> where a line ends"),
        ("text-decoration" | "text-decoration-line", v) if !["none", "inherit"].contains(&v) && !v.contains("underline") && !v.contains("line-through") && !v.contains("var(") => format!("{name}: {v} does nothing. Lines are underline and line-through"),
        _ => return None,
    })
}

fn say(tag: &str, name: &str, value: &str, flat: bool, own_names: &[&str]) -> Option<String> {
    let known = table(tag, flat);
    let plain = !flat && own(tag).is_none() && !part(tag) || matches!(tag, "img" | "video");
    if known.contains(&name) || plain && has(PLAIN, name) || flat && name == "href" && tag != "thing" {
        return None;
    }
    let to = |text: String| Some(format!("{name}= on <{tag}> does nothing{text}"));
    if name.contains(['"', '\'']) {
        return to(". A quote before it is missing or one too many".into());
    }
    let elsewhere = !flat && tag != "film" && has(HTML, name);
    if elsewhere && (part(tag) || tag == "captions") && !matches!(name, "split" | "fit") && !name.starts_with("count-") {
        return to(format!(". Put it on a <div> around it: <div {name}=\"{value}\"><{tag} …/></div>"));
    }
    if !flat && has(CSS, name) && tag != "film" && !matches!(tag, "voice" | "audio" | "sound" | "repeat" | "draw") {
        let unit = if ["width", "height", "top", "left", "right", "bottom", "font-size"].contains(&name) && value.parse::<f64>().is_ok() { "px" } else { "" };
        return to(format!(". It belongs in style: style=\"{name}: {}{unit}\"", if value.is_empty() { "…" } else { value }));
    }
    if let Some(w) = WISHES.iter().find(|w| w.0 == name) {
        return to(format!(": {}", w.1));
    }
    let meant = |n: &str| MEANT.iter().filter(|m| m.0 == n).map(|m| m.1).find(|k| known.contains(k));
    if let Some(k) = near(name, known.iter().copied()) {
        return to(format!(". The nearest right name is {k}: {k}=\"{value}\""));
    }
    if !flat && ["in", "appear", "effect", "animate", "entrance"].contains(&name) && value.split_whitespace().next().is_some_and(|w| crate::css::BUILT_IN_NAMES.contains(&w)) {
        return to(format!(". Write style=\"animation: {} 0.5s both\"", value.split_whitespace().next().unwrap_or("")));
    }
    if let Some(k) = meant(name).or_else(|| near(name, MEANT.iter().map(|m| m.0)).and_then(meant)).filter(|k| !own_names.contains(k) && (!["at", "until", "duration"].contains(k) || value.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '#' | '{')))) {
        return to(format!(". The right name here is {k}: {k}=\"{value}\""));
    }
    if flat && has(HTML, name) {
        return to(". It works on a whole <svg> and on HTML elements, not on a shape inside".into());
    }
    let others: Vec<String> = OWN.iter().filter(|o| has(o.1, name)).map(|o| format!("<{}>", o.0)).collect();
    if !others.is_empty() {
        return to(format!(". It works on {}", others.join(", ")));
    }
    to(String::new())
}

fn strays(name: &str, over: &str, inside: &dyn Fn(&str) -> bool) -> Option<String> {
    let groups = ["thead", "tbody", "tfoot"];
    let (row, cell) = (name == "tr" || groups.contains(&name), matches!(name, "td" | "th"));
    if row && !inside("table") || cell && !(inside("table") && inside("tr")) {
        return Some(format!("<{name}> is lost here: it works only as <table><tr><td>…</td></tr></table>"));
    }
    let fits = row || cell || matches!(name, "caption" | "col" | "colgroup" | "script" | "style" | "template" | "repeat");
    (!fits && (matches!(over, "table" | "tr") || groups.contains(&over))).then(|| format!("<{name}> straight inside <{over}> is moved out, in front of the table. Put it into a <td>"))
}

fn bound(t: &Tag, name: &str, story: bool) -> Option<&'static str> {
    let own = |k: &str| t.attrs.iter().any(|a| a.name == k);
    match name {
        "time" if !own("path") && !own("becomes") => Some("path= or becomes="),
        "volume" | "over-music" if !own("sound") => Some("sound="),
        "ease" | "arc" | "turn" | "tip" | "loop" if !own("path") => Some("path="),
        "count-duration" | "count-delay" | "count-ease" if !own("count-from") && !story => Some("count-from=, like count-from=\"0\""),
        _ => None,
    }
}

pub fn times(v: &str) -> Vec<(f64, f64)> {
    v.match_indices("(t, ").filter_map(|(i, _)| {
        let inner = &v[i + 4..i + v[i..].find(')')?];
        let (a, b) = inner.split_once(", ")?;
        Some((a.parse().ok()?, b.parse().ok()?))
    }).collect()
}

pub fn read(src: &str, path: &Path) -> Vec<Problem> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut files = vec![(String::new(), src.to_string())];
    for (i, _) in src.match_indices("<scene src=\"") {
        let Some((name, _)) = src[i + 12..].split_once('"') else { continue };
        if files.iter().all(|f| f.0 != name)
            && let Some(text) = crate::film::fetch(dir, name).ok().and_then(|b| String::from_utf8(b).ok()) {
            files.push((name.to_string(), text));
        }
    }
    let asks = asked(&files, dir);
    let (tags, rules) = source::every(&files);
    let lines: Vec<source::Lines> = files.iter().map(|f| source::Lines::of(&f.1)).collect();
    let up = |i: usize| std::iter::successors(tags[i].up, |k| tags[*k].up);
    let story = tags.iter().any(|t| t.name == "story");
    let mut told: BTreeMap<(usize, String), Vec<(usize, usize)>> = BTreeMap::new();
    for (i, t) in tags.iter().enumerate() {
        let name = t.name.as_str();
        let inside = |k: &str| up(i).any(|u| tags[u].name == k);
        let near = lines[t.file].at(t.open.start);
        let words = |k: &str| t.attrs.iter().find(|a| a.name == k).map_or("", |a| &files[t.file].1[a.value.clone()]);
        if name == "link" && has(words("rel"), "stylesheet") {
            told.entry((t.file, format!("<link href=\"{}\"> loads nothing. Put its CSS into a <style> in the film", words("href")))).or_default().push((near, i));
        }
        if name == "let" {
            let mut seen: Vec<&str> = vec![];
            for a in &t.attrs {
                let same: Vec<&str> = t.attrs.iter().filter(|o| o.name == a.name).map(|o| &files[t.file].1[o.value.clone()]).collect();
                if same.len() < 2 || seen.contains(&a.name.as_str()) {
                    continue;
                }
                seen.push(&a.name);
                let span = |v: &str| times(v).into_iter().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).map_or(format!("\"{v}\""), |(a, b)| format!("{} to {} s", crate::cause::neat(a), crate::cause::neat(b)));
                let lost = same[1..].iter().map(|v| span(v)).collect::<Vec<_>>().join(" and ");
                told.entry((t.file, format!("<let> has the name {0} {1}. Only the first counts ({2}), the other is lost ({lost}). Give it a name of its own, like {0}2, or write one line with both moves: {0}=\"{3}\"", a.name, if same.len() == 2 { "twice".to_string() } else { format!("{} times", same.len()) }, span(same[0]), same.join(" + ")))).or_default().push((near, i));
            }
        }
        if SKIP.contains(&name) || inside("world") || inside("note") || t.file == 0 && name != "film" && !inside("film") {
            continue;
        }
        let flat = inside("svg") && !inside("foreignobject");
        if let Some(m) = strays(name, up(i).map(|u| tags[u].name.as_str()).find(|u| *u != "repeat").unwrap_or(""), &inside).filter(|_| !flat) {
            told.entry((t.file, m)).or_default().push((near, i));
        }
        let drawn = flat || name == "svg" || crate::film::known(name) || own(name).is_some();
        if !drawn {
            continue;
        }
        let mut tell = |text: String| told.entry((t.file, text)).or_default().push((near, i));
        if flat && ["animate", "animatetransform", "animatemotion", "set"].contains(&name) {
            tell(format!("<{name}> does nothing: SVG's own animation is not played. Write style=\"animation: …\" with @keyframes, or a formula like cx=\"{{100 + 50*t}}\""));
            continue;
        }
        if flat && matches!(name, "filter" | "marker") {
            tell(format!("<{name}> does nothing: it is not drawn. {}", if name == "filter" { "Put style=\"filter: blur(4px)\" or drop-shadow() on an <svg> of its own, or load the drawing as a file with <img>" } else { "Draw the arrow head as a <path> of its own" }));
        }
        if let Some(over) = t.up.map(|u| tags[u].name.as_str()).filter(|u| flat && (SHAPES.iter().any(|s| s.0 == *u) || matches!(*u, "use" | "curve")) && !matches!(name, "title" | "desc")) {
            tell(format!("<{name}> inside <{over}> is not drawn: a <{over}> holds nothing. Close the <{over}> first, or put both in a <g>"));
            continue;
        }
        for d in source::decls(&files[t.file].1, t.attrs.iter().find(|a| a.name == "style").map_or(0..0, |a| a.value.clone())) {
            if flat && d.name == "filter" && files[t.file].1[d.value.clone()].trim() != "none" {
                tell(format!("filter in the style of a <{name}> inside <svg> does nothing. Put it on the whole <svg>, or give this part an <svg> of its own"));
            }
            if let Some(m) = idle(&d.name, &files[t.file].1[d.value.clone()]).filter(|_| name != "pre" || d.name != "white-space") {
                tell(m);
            }
        }
        for a in &t.attrs {
            let value = &files[t.file].1[a.value.clone()];
            if quiet(&a.name) || used(&a.name, &asks) {
                continue;
            }
            let shape = SHAPES.iter().find(|s| flat && s.0 == name);
            if let Some(s) = shape.filter(|s| has(SIZES, &a.name) && !has(s.1, &a.name)) {
                tell(format!("{}= on <{name}> does nothing. The numbers of a <{name}> are {}", a.name, s.1.replace(' ', ", ")));
                continue;
            }
            if name == "svg" && !flat && ["width", "height"].contains(&a.name.as_str()) {
                let mine = |h: &str| h.contains("svg") || words("class").split_whitespace().any(|c| h.contains(&format!(".{c}"))) || !words("id").is_empty() && h.contains(&format!("#{}", words("id")));
                let sized = ["width", "height", "inset"].iter().any(|k| words("style").contains(k)) || rules.iter().any(|r| mine(&r.head) && r.decls.iter().any(|d| ["width", "height", "inset"].contains(&d.name.as_str())));
                if !sized && !value.ends_with('%') {
                    tell(format!("{0}= on <svg> does nothing. It belongs in style: style=\"{0}: {value}{1}\"", a.name, if value.parse::<f64>().is_ok() { "px" } else { "" }));
                }
                continue;
            }
            match say(name, &a.name, value, flat, &t.attrs.iter().map(|a| a.name.as_str()).collect::<Vec<_>>()) {
                Some(s) => tell(s),
                None if flat || own(name).is_some_and(|o| has(o, &a.name)) => {}
                None => if let Some(k) = bound(t, &a.name, story) {
                    tell(format!("{}= on <{name}> does nothing without {k}", a.name));
                },
            }
        }
    }
    for (i, r) in rules.iter().enumerate() {
        let text = &files[r.file].1;
        let mut tell = |m: String, at: usize| told.entry((r.file, m)).or_default().push((lines[r.file].at(at), tags.len() + i));
        for d in &r.decls {
            if let Some(m) = idle(&d.name, &text[d.value.clone()]) {
                tell(m, d.all.start);
            }
        }
    }
    let mut out: Vec<(usize, usize, Problem)> = told.into_iter().map(|((file, text), all)| {
        let more = if all.len() > 1 { format!(" ({} times)", all.len()) } else { String::new() };
        let place = if file == 0 { format!("line {}", all[0].0) } else { format!("line {} of {}", all[0].0, files[file].0) };
        (file, all[0].1, Problem { error: false, code: if text.starts_with("<let> has the name") { "let-twice" } else { "no-effect" }, text: text + &more, place, time: None })
    }).collect();
    out.sort_by_key(|o| (o.0, o.1));
    out.into_iter().map(|o| o.2).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_template_holds_only_words_that_do_something() {
        let mut seen = 0;
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/templates")).unwrap().flatten().map(|f| f.path().join("film.html")).filter(|f| f.exists()) {
            let told: Vec<String> = super::read(&std::fs::read_to_string(&f).unwrap(), &f).into_iter().map(|p| p.text).collect();
            assert!(told.is_empty(), "{}: {told:?}", f.display());
            seen += 1;
        }
        assert!(seen > 5);
    }

    #[test]
    fn ten_times_the_shapes_are_ten_times_the_text_to_read() {
        let walked = |n: usize| {
            let shapes = "<circle cx=\"5\" cy=\"5\" r=\"5\"/>\n".repeat(n);
            let film = format!("<film><scene duration=\"2s\"><svg>\n{shapes}<circle r=\"5\" wobble=\"2\"/></svg></scene></film>");
            crate::tags::WALKED.set(0);
            let told = super::read(&film, std::path::Path::new("film.html"));
            assert!(told.iter().any(|p| p.text.contains("wobble") && p.place == format!("line {}", n + 2)), "{:?}", told.iter().map(|p| (&p.place, &p.text)).collect::<Vec<_>>());
            crate::tags::WALKED.get()
        };
        let (few, many) = (walked(300), walked(3000));
        assert!(many <= few * 12, "{few} letters walked for 300 shapes, {many} for 3000");
    }

    #[test]
    fn a_line_from_the_table_is_the_line_counted_from_the_top() {
        let text = "one\n\ntwo ü\nthree\n";
        let table = crate::tags::Lines::of(text);
        assert!((0..=text.len()).filter(|i| text.is_char_boundary(*i)).all(|i| table.at(i) == crate::tags::line(text, i)));
    }
}
