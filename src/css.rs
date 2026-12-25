use scraper::Selector;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Decl {
    pub name: String,
    pub value: String,
    pub line: usize,
    pub strong: bool,
}

pub struct Rule {
    pub selector: Selector,
    pub weight: (usize, usize, usize),
    pub decls: Vec<Decl>,
    pub side: Option<bool>,
}

#[derive(Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    pub keyframes: HashMap<String, Vec<(f64, Vec<Decl>)>>,
    pub ready: bool,
}

impl Sheet {
    pub fn own_moves(&self, v: &str) -> String {
        let mut out = String::with_capacity(v.len());
        for part in v.split_inclusive([' ', ',', '\t', '\n']) {
            let word = part.trim_end_matches([' ', ',', '\t', '\n']);
            let mine = Some(own(word)).filter(|k| self.keyframes.contains_key(k));
            out += mine.as_deref().unwrap_or(word);
            out += &part[word.len()..];
        }
        out
    }
}

fn own(name: &str) -> String {
    format!("own:{name}")
}

fn words(s: &str) -> Option<usize> {
    let q = s.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let mut skip = false;
    for (i, c) in s.char_indices().skip(1) {
        match c {
            '\n' => return None,
            _ if skip => skip = false,
            '\\' => skip = true,
            c if c == q => return Some(i + 1),
            _ => {}
        }
    }
    None
}

fn blank_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(a) = rest.find(['/', '"', '\'']) {
        out.push_str(&rest[..a]);
        rest = &rest[a..];
        let end = if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |b| b + 2);
            out.extend(rest[..end].chars().map(|c| if c == '\n' { '\n' } else { ' ' }));
            end
        } else {
            let end = words(rest).unwrap_or(1);
            out.push_str(&rest[..end]);
            end
        };
        rest = &rest[end..];
    }
    out + rest
}

pub fn bare(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(a) = rest.find(['"', '\'']) {
        out.push_str(&rest[..a]);
        let end = words(&rest[a..]);
        out.push_str(&"_".repeat(end.unwrap_or(1)));
        rest = &rest[a + end.unwrap_or(1)..];
    }
    out + rest
}

fn lines(s: &str) -> usize {
    s.matches('\n').count()
}

pub fn split_top(s: &str, sep: char) -> Vec<String> {
    let (mut depth, mut quote, mut out, mut cur) = (0i32, None, Vec::new(), String::new());
    for c in s.chars() {
        match (c, quote) {
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => quote = Some(c),
            ('(', None) => depth += 1,
            (')', None) => depth -= 1,
            _ => {}
        }
        let hit = depth == 0 && quote.is_none() && if sep == ' ' { c.is_whitespace() } else { c == sep };
        if hit {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

pub fn decls(body: &str, first: usize) -> Result<Vec<Decl>, (usize, String)> {
    let (mut out, mut line) = (Vec::new(), first);
    let (mut depth, mut start) = (0, 0);
    let plain = bare(body);
    let bytes = plain.as_bytes();
    for i in 0..=bytes.len() {
        let c = bytes.get(i).copied().unwrap_or(b';');
        match c {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b';' if depth <= 0 || i == bytes.len() => {
                let raw = &body[start..i];
                let lead = raw.len() - raw.trim_start().len();
                let at = line + lines(&raw[..lead]);
                line += lines(raw);
                start = (i + 1).min(bytes.len());
                let part = raw.trim();
                if part.is_empty() {
                    continue;
                }
                let (n, v) = part.split_once(':').ok_or((at, format!("expected \"property: value\" but found \"{part}\"")))?;
                let name = n.trim();
                let name = if name.starts_with("--") { name.to_string() } else { name.to_lowercase() };
                let strong = v.trim_end().ends_with("!important");
                out.push(Decl { name, value: v.trim_end().trim_end_matches("!important").trim().to_string(), line: at, strong });
            }
            _ => {}
        }
    }
    Ok(out)
}

pub fn icons(sel: &str) -> String {
    let mut out = String::new();
    let mut rest = sel;
    while let Some(i) = rest.find("icon") {
        let (a, b) = (rest[..i].chars().next_back().or(out.chars().next_back()), rest[i + 4..].chars().next());
        let part = |c: char| c.is_alphanumeric() || "-_.#[=\"'".contains(c);
        out += &rest[..i];
        out += if a.is_some_and(part) || b.is_some_and(|c| c.is_alphanumeric() || "-_]=\"'".contains(c)) { "icon" } else { "svg[data-icon]" };
        rest = &rest[i + 4..];
    }
    out + rest
}

pub fn weight(sel: &str) -> (usize, usize, usize) {
    let ids = sel.matches('#').count();
    let classes = sel.matches(['.', '[']).count() + sel.matches(':').count();
    let tags = sel.split([' ', '>', '+', '~']).filter(|p| p.starts_with(|c: char| c.is_alphabetic())).count();
    (ids, classes, tags)
}

fn unsupported_at(head: &str) -> String {
    let name = head.split(|c: char| c.is_whitespace() || matches!(c, '(' | ';' | '{')).next().unwrap_or(head);
    match name {
        "@font-face" => format!("{name} is not supported. Put font files in a \"fonts\" folder beside the film"),
        "@media" | "@supports" => format!("{name} is not supported. The film has one fixed size, so write the rule without the wrapper"),
        "@import" => format!("{name} is not supported. Put the CSS into the film's <style>"),
        _ => format!("{name} is not supported"),
    }
}

pub fn parse(src: &str, first: usize, sheet: &mut Sheet) -> Result<(), (usize, String)> {
    let src = blank_comments(src);
    let plain = bare(&src);
    let (mut rest, mut line) = (src.as_str(), first);
    while let Some(open) = plain[src.len() - rest.len()..].find('{') {
        let raw = &rest[..open];
        let head = raw.trim();
        let at = line + lines(&raw[..raw.len() - raw.trim_start().len()]);
        let body_line = line + lines(raw);
        let (mut depth, mut close) = (0, None);
        for (i, c) in plain[src.len() - rest.len() + open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                close = Some(open + i);
                break;
            }
        }
        let close = close.ok_or((at, format!("\"{head}\" is missing its closing brace")))?;
        let body = &rest[open + 1..close];
        if let Some(name) = head.strip_prefix("@keyframes") {
            let (mut frames, mut r, mut l) = (Vec::new(), body, body_line);
            let held = &plain[src.len() - rest.len() + open + 1..][..body.len()];
            while let Some(a) = held[body.len() - r.len()..].find('{') {
                let b = held[body.len() - r.len() + a..].find('}').ok_or((l, "keyframe is missing its closing brace".to_string()))? + a;
                let d = decls(&r[a + 1..b], l + lines(&r[..a]))?;
                for stop in r[..a].split(',') {
                    let p = match stop.trim() {
                        "from" => 0.0,
                        "to" => 1.0,
                        s => s.strip_suffix('%').and_then(|x| x.parse::<f64>().ok()).ok_or((l, format!("\"{s}\" is not a keyframe position")))? / 100.0,
                    };
                    frames.push((p, d.clone()));
                }
                l += lines(&r[..=b]);
                r = &r[b + 1..];
            }
            frames.sort_by(|a, b| a.0.total_cmp(&b.0));
            let name = name.trim();
            sheet.keyframes.insert(if sheet.ready && BUILT_IN_NAMES.contains(&name) { own(name) } else { name.to_string() }, frames);
        } else if head.starts_with('@') {
            return Err((at, unsupported_at(head)));
        } else {
            let d = decls(body, body_line)?;
            for sel in split_top(head, ',') {
                let cut = crate::sides::cut(&sel);
                let base = cut.as_ref().map_or(sel.as_str(), |c| c.0.as_str());
                let selector = Selector::parse(&icons(base)).map_err(|_| (at, format!("the selector \"{sel}\" is not supported")))?;
                let (a, b, c) = if sel == "svg[data-icon]" { (0, 0, 0) } else { weight(base) };
                sheet.rules.push(Rule { selector, weight: (a, b, c + cut.is_some() as usize), decls: d.clone(), side: cut.map(|c| c.1) });
            }
        }
        line += lines(&rest[..=close]);
        rest = &rest[close + 1..];
    }
    let tail = rest.trim();
    if tail.is_empty() {
        Ok(())
    } else if tail.starts_with('@') {
        let at = line + lines(&rest[..rest.len() - rest.trim_start().len()]);
        Err((at, unsupported_at(tail)))
    } else {
        Err((line, format!("unexpected \"{tail}\"")))
    }
}

pub const BUILT_IN: &str = "
svg[data-icon] { width: 1.2em; flex-shrink: 0 }
.pf-row { width: 100%; display: flex; flex-direction: column; gap: 0.8em }
[data-shape='wide'] .pf-row { flex-direction: row; align-items: center; gap: 11fu }
[data-shape='wide'] .pf-side { flex: 1; min-width: 0px }
.pf-side { width: 100%; display: flex; flex-direction: column; gap: 0.8em }
captions { display: none }
.pf-caps { position: absolute; left: 8vw; right: 8vw; bottom: 20vh; height: 0px; z-index: 50; --say: var(--accent, #ffd60a) }
[data-shape='wide'] .pf-caps { bottom: 12vh }
.pf-tall { left: var(--free-left); right: var(--free-right); bottom: var(--free-bottom) }
.pf-cap { position: absolute; left: 0px; right: 0px; bottom: 0px; display: flex; justify-content: center; text-align: center }
.pf-cap p { margin: 0px; font-size: 7fu; font-weight: 800; line-height: 1.15; letter-spacing: -0.01em; text-wrap: balance }
.pf-box p { background: rgba(12,12,16,0.88); color: #fff; padding: 0.35em 0.6em; border-radius: 0.4em }
.pf-plain p { filter: drop-shadow(0px 0.04em 0.14em rgba(0,0,0,0.55)) }
.pf-karaoke p { background: rgba(12,12,16,0.88); color: #85858f; padding: 0.35em 0.6em; border-radius: 0.4em; --say: #fff }
.pf-word p { font-size: 15fu; line-height: 1; letter-spacing: -0.03em }
.pf-tall .pf-word p { font-size: 13fu }
@keyframes pf-in { from { opacity: 0 } to { opacity: 1 } }
@keyframes pf-out { from { opacity: 1 } to { opacity: 0 } }
@keyframes pf-say { to { color: var(--say) } }
@keyframes pf-hush { from { color: var(--say) } }
@keyframes fade { from { opacity: 0 } to { opacity: 1 } }
@keyframes rise { 0% { opacity: 0; transform: translateY(0.9em) } 45% { opacity: 1 } 100% { opacity: 1; transform: translateY(0px) } }
@keyframes drop { 0% { opacity: 0; transform: translateY(-0.9em) } 45% { opacity: 1 } 100% { opacity: 1; transform: translateY(0px) } }
@keyframes pop { 0% { opacity: 0; transform: scale(0.82) } 35% { opacity: 1 } 100% { opacity: 1; transform: scale(1) } }
@keyframes from-left { 0% { opacity: 0; transform: translateX(-2em) } 40% { opacity: 1 } 100% { opacity: 1; transform: translateX(0px) } }
@keyframes from-right { 0% { opacity: 0; transform: translateX(2em) } 40% { opacity: 1 } 100% { opacity: 1; transform: translateX(0px) } }
@keyframes grow { from { transform: scaleY(0) } to { transform: scaleY(1) } }
@keyframes stretch { from { transform: scaleX(0) } to { transform: scaleX(1) } }
@keyframes zoom { from { transform: scale(1) } to { transform: scale(1.08) } }
@keyframes focus { from { opacity: 0; filter: blur(0.5em); transform: scale(1.04) } to { opacity: 1; filter: blur(0px); transform: scale(1) } }
@keyframes reveal { from { transform: translateY(1.25em) } to { transform: translateY(0px) } }
@keyframes wipe { from { clip-path: inset(0% 100% 0% 0%) } to { clip-path: inset(0% 0% 0% 0%) } }
@keyframes wipe-up { from { clip-path: inset(100% 0% 0% 0%) } to { clip-path: inset(0% 0% 0% 0%) } }
@keyframes open { from { clip-path: circle(0% at center) } to { clip-path: circle(100% at center) } }
@keyframes draw { from { draw: 0 } to { draw: 1 } }
@keyframes float { from { transform: translateY(0.25em) } to { transform: translateY(-0.25em) } }
@keyframes pulse { 0% { transform: scale(1) } 50% { transform: scale(1.05) } 100% { transform: scale(1) } }
@keyframes shake { 0% { transform: translateX(0em) } 14% { transform: translateX(-0.32em) } 28% { transform: translateX(0.26em) } 42% { transform: translateX(-0.2em) } 57% { transform: translateX(0.13em) } 71% { transform: translateX(-0.08em) } 85% { transform: translateX(0.04em) } 100% { transform: translateX(0em) } }
@keyframes wobble { 0% { transform: rotate(0deg) } 18% { transform: rotate(-8deg) } 36% { transform: rotate(6deg) } 54% { transform: rotate(-4deg) } 72% { transform: rotate(2deg) } 100% { transform: rotate(0deg) } }
@keyframes swing { from { transform: rotate(-6deg) } to { transform: rotate(6deg) } }
@keyframes spin { from { transform: rotate(0deg) } to { transform: rotate(360deg) } }
@keyframes slam { 0% { opacity: 0; transform: scale(2.4) } 55% { opacity: 1; transform: scale(0.95) } 78% { transform: scale(1.03) } 100% { opacity: 1; transform: scale(1) } }
@keyframes drift { 0% { transform: translate(0em, 0em) } 22% { transform: translate(0.22em, -0.16em) } 47% { transform: translate(-0.1em, 0.2em) } 74% { transform: translate(-0.24em, -0.08em) } 100% { transform: translate(0em, 0em) } }
@keyframes type { from { opacity: 0 } to { opacity: 1 } }
@keyframes crumble { from { opacity: 1; transform: translateY(0vh) rotate(0deg) } to { opacity: 0; transform: translateY(42vh) rotate(55deg) } }
@keyframes fall { 0% { transform: translateY(-115vh) } 52% { transform: translateY(0vh) } 66% { transform: translateY(-3.5vh) } 80% { transform: translateY(0vh) } 90% { transform: translateY(-0.9vh) } 100% { transform: translateY(0vh) } }
@keyframes stamp { 0% { opacity: 0; transform: scale(2.8) rotate(-12deg) } 45% { opacity: 1; transform: scale(0.9) rotate(-4deg) } 70% { transform: scale(1.05) rotate(-4deg) } 100% { opacity: 1; transform: scale(1) rotate(-4deg) } }
@keyframes settle { 0% { opacity: 0; transform: rotate(-30deg) } 8% { opacity: 1 } 28% { transform: rotate(17deg) } 50% { transform: rotate(-10deg) } 70% { transform: rotate(5deg) } 87% { transform: rotate(-2deg) } 100% { opacity: 1; transform: rotate(0deg) } }
@keyframes unfold { 0% { transform: scaleY(0) } 70% { transform: scaleY(1.07) } 100% { transform: scaleY(1) } }
@keyframes unfold-side { 0% { transform: scaleX(0) } 70% { transform: scaleX(1.07) } 100% { transform: scaleX(1) } }
@keyframes leave { from { opacity: 1; transform: translateY(0px) } to { opacity: 0; transform: translateY(-0.7em) } }
@keyframes pf-off { from { opacity: 1 } to { opacity: 0 } }
";
pub const BUILT_IN_NAMES: [&str; 31] = ["fade", "rise", "drop", "pop", "from-left", "from-right", "grow", "stretch", "zoom", "focus", "reveal", "wipe", "wipe-up", "open", "draw", "float", "pulse", "leave", "shake", "wobble", "swing", "spin", "slam", "drift", "type", "crumble", "fall", "stamp", "settle", "unfold", "unfold-side"];
