use scraper::{ElementRef, Html, Selector};
use std::path::Path;

pub struct Page {
    pub brief: String,
    pub said: String,
}

pub fn is(file: &str, text: &str) -> bool {
    let name = file.to_lowercase();
    let low: String = text.trim_start_matches('\u{feff}').trim_start().chars().take(600).collect::<String>().to_lowercase();
    name.ends_with(".html") || name.ends_with(".htm") || low.starts_with("<!doctype html") || low.starts_with("<html") || low.starts_with("<head")
}

pub fn address(file: &str) -> Option<String> {
    let low = file.to_lowercase();
    (low.starts_with("http://") || low.starts_with("https://") || low.starts_with("www.")).then(|| format!("start reads files and fetches nothing from the net. Save the page and its pictures beside the film first (curl -L \"{file}\" -o page.html), then: postyframes start page.html. Or write its name, words and colours into brief.md"))
}

fn every<'a>(all: &'a Html, what: &str) -> Vec<ElementRef<'a>> {
    Selector::parse(what).map(|s| all.select(&s).collect()).unwrap_or_default()
}

fn shown(e: &ElementRef) -> bool {
    let hides = |x: &ElementRef| {
        let style = x.value().attr("style").unwrap_or("").replace(' ', "").to_lowercase();
        let named = [x.value().attr("class"), x.value().attr("id")].into_iter().flatten().collect::<Vec<_>>().join(" ").to_lowercase();
        let root = matches!(x.value().name(), "html" | "body" | "main" | "article");
        let bar = named.split_whitespace().any(|w| matches!(w, "menu" | "nav" | "navbar" | "navigation" | "main-menu" | "mobile-menu" | "breadcrumb" | "breadcrumbs" | "skip-link" | "skip-to-content" | "cc-window") || w.contains("cookie") && ["banner", "consent", "notice", "bar", "popup", "modal", "dialog", "overlay", "law"].iter().any(|k| w.contains(k)) || w.contains("onetrust") || w.contains("consent") || w.contains("gdpr"));
        let role = matches!(x.value().attr("role"), Some("navigation" | "dialog" | "alertdialog" | "menu" | "menubar" | "contentinfo"));
        !root && (bar || role) || matches!(x.value().name(), "script" | "style" | "noscript" | "template" | "nav" | "footer" | "dialog" | "head" | "iframe" | "svg" | "pre" | "code") || x.value().attr("hidden").is_some() || x.value().attr("aria-hidden") == Some("true") || style.contains("display:none") || style.contains("visibility:hidden")
    };
    !hides(e) && !e.ancestors().filter_map(ElementRef::wrap).any(|x| hides(&x))
}

fn words(e: &ElementRef) -> String {
    let mut out = String::new();
    for n in e.descendants() {
        let quiet = n.ancestors().filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "script" | "style" | "noscript" | "template" | "svg"));
        if let Some(t) = n.value().as_text().filter(|_| !quiet) {
            if out.ends_with(|c: char| c.is_ascii_digit()) && t.starts_with(char::is_alphabetic) && t.trim().chars().count() > 2 {
                out.push(' ');
            }
            out += t;
        } else if n.value().as_element().is_some_and(|x| matches!(x.name(), "br" | "p" | "div" | "li")) {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").replace(['"', '“', '”'], "'")
}

fn line(text: &str, most: usize) -> Option<String> {
    let fits = |s: &str| (2..=most).contains(&s.chars().count()) && s.chars().any(char::is_alphanumeric);
    if fits(text) {
        return Some(text.to_string());
    }
    let end = text.char_indices().find(|(i, c)| matches!(c, '.' | '!' | '?' | ':' | '–' | '—') && text[i + c.len_utf8()..].starts_with(' ')).map(|(i, c)| if matches!(c, '.' | '!' | '?') { i + c.len_utf8() } else { i })?;
    Some(text[..end].trim().to_string()).filter(|s| fits(s))
}

fn price(text: &str) -> bool {
    let marks = ["$", "€", "£", "₹", "¥", "USD", "EUR", "GBP", "AED", "PKR"];
    let nothing = text.chars().filter(char::is_ascii_digit).all(|c| c == '0');
    let small = text.split_whitespace().count() < 5 || text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["per", "month", "mo", "year", "from", "only", "once", "each"].contains(&w));
    let many = marks[..5].iter().map(|m| text.matches(m).count()).sum::<usize>() > 1;
    small && !many && text.chars().count() <= 32 && !nothing && !text.contains(['<', '=', '{']) && text.chars().any(|c| c.is_ascii_digit()) && marks.iter().any(|m| text.match_indices(m).any(|(i, _)| text[i + m.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) || text[..i].trim_end().ends_with(|c: char| c.is_ascii_digit())))
}

fn hexes(css: &str) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for (i, _) in css.match_indices('#') {
        let hex: String = css[i + 1..].chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
        let after = css[i + 1 + hex.len()..].trim_start();
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) || !matches!(hex.len(), 3 | 6) || !(after.is_empty() || after.starts_with([';', '}', ',', ')', '!', '"', '\'', ' '])) || after.starts_with('{') {
            continue;
        }
        let full = if hex.len() == 3 { hex.chars().flat_map(|c| [c, c]).collect() } else { hex };
        let key = css[..i].rsplit([';', '{', '}']).next().unwrap_or("").to_lowercase();
        let worth = if ["brand", "primary", "accent"].iter().any(|k| key.contains(k)) { 20 } else if key.contains("background") { 3 } else { 1 };
        match out.iter_mut().find(|h| h.0 == full) {
            Some(h) => h.1 += worth,
            None => out.push((full, worth)),
        }
    }
    out.sort_by_key(|h| std::cmp::Reverse(h.1));
    out
}

fn beside(dir: &Path, link: &str) -> Option<String> {
    let link = link.split(['?', '#']).next()?.trim().replace("%20", " ");
    if link.is_empty() || link.contains(':') || link.starts_with("//") || link.starts_with('\\') || link.split(['/', '\\']).any(|p| p == "..") {
        return None;
    }
    let link = link.trim_start_matches("./").trim_start_matches('/').to_string();
    dir.join(&link).is_file().then_some(link)
}

pub fn read(file: &str, text: &str) -> Result<Page, String> {
    let low = text.to_lowercase();
    if text.contains("<film") && !["<html", "<head", "<body"].iter().any(|t| low.contains(t)) {
        return Err(format!("{file} is a PostyFrames film, not a brief. Look at it with: postyframes check {file}"));
    }
    let dir = Path::new(file).parent().unwrap_or(Path::new("")).to_path_buf();
    let all = Html::parse_document(text);
    let meta = |key: &str| every(&all, "meta").iter().find(|m| m.value().attr("name").or(m.value().attr("property")).is_some_and(|n| n.eq_ignore_ascii_case(key))).and_then(|m| m.value().attr("content")).map(|v| v.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|v| !v.is_empty());
    let title = every(&all, "title").first().map(words).unwrap_or_default();
    let heads = |what: &str| -> Vec<String> { every(&all, what).iter().filter(|e| shown(e)).map(words).filter(|w| !w.is_empty()).collect() };
    let (first, second) = (heads("h1"), heads("h2, h3"));
    let paragraphs: Vec<String> = heads("p").into_iter().filter(|p| p.chars().count() > 20).collect();
    let by_hand = "Write brief.md yourself:\n# Film 1: Harbor\nSquare, 10 seconds. Colours: #102040 #ff6a3d\nWords in order: \"First line.\" \"Second line.\" \"Harbor\"\nMovement: what moves, and how.";
    let top = format!("{title} {}", first.first().or(second.first()).map_or("", |s| s)).to_lowercase();
    let wrong = ["404", "500", "502", "503", "not found", "page couldn", "couldn’t load", "access denied", "forbidden", "just a moment", "attention required", "are you a robot", "are you human", "enable javascript", "error"].iter().any(|k| top.split(|c: char| !c.is_alphanumeric() && !" '’".contains(c)).any(|b| b.trim() == *k || k.contains(' ') && b.contains(k)) || k.len() == 3 && top.starts_with(k));
    if wrong && paragraphs.len() < 4 {
        return Err(format!("{file} is not the page itself but an error or a gate (\"{}\"). Save the real page and start that. Or: {by_hand}", if title.is_empty() { top.trim() } else { title.as_str() }));
    }
    let seen: usize = every(&all, "h1, h2, h3, h4, p, li, blockquote, button, a, td, label, figcaption").iter().filter(|e| shown(e)).map(|e| words(e).split_whitespace().count()).sum();
    let scripts = every(&all, "script").len();
    if seen < 25 && scripts > 0 && first.len() + second.len() < 2 {
        return Err(format!("{file} holds only {seen} readable word{}: its {scripts} script{} would write the rest in a browser, and start runs none. {by_hand}", if seen == 1 { "" } else { "s" }, if scripts == 1 { "" } else { "s" }));
    }
    let mut texts: Vec<String> = vec![];
    let mut add = |t: Option<String>| if let Some(t) = t.filter(|t| !texts.contains(t)) { texts.push(t) };
    first.iter().take(1).for_each(|h| add(line(h, 60)));
    let short: Vec<String> = second.iter().filter_map(|h| line(h, 44)).collect();
    let told = |h: &&String| h.split_whitespace().count() > 2 && !h.ends_with('?');
    short.iter().filter(told).chain(short.iter().filter(|h| !told(h))).take(2).for_each(|h| add(Some(h.clone())));
    if first.is_empty() && second.is_empty() {
        paragraphs.iter().filter_map(|p| line(p, 60)).take(2).for_each(|p| add(Some(p)));
    }
    let cost = every(&all, "body *").iter().filter(|e| shown(e) && !e.ancestors().chain([***e]).filter_map(ElementRef::wrap).any(|x| matches!(x.value().name(), "figure" | "del" | "s" | "strike"))).map(words).filter(|w| price(w)).min_by_key(|w| usize::from(w.chars().count() < 2));
    add(cost.clone());
    if texts.is_empty() {
        return Err(format!("{file} is a web page without a heading or a paragraph that fits on screen. {by_hand}"));
    }
    let name = meta("og:site_name").or_else(|| {
        let bits: Vec<&str> = [" | ", " – ", " — ", " - ", " · ", ": "].iter().fold(vec![title.as_str()], |b, s| b.into_iter().flat_map(|x| x.split(*s)).collect()).into_iter().map(str::trim).filter(|b| !b.is_empty()).collect();
        bits.iter().filter(|b| b.split_whitespace().count() <= 3 && (bits.len() > 1 || b.split_whitespace().count() <= 2)).min_by_key(|b| b.split_whitespace().count()).map(|b| b.to_string())
    }).map(|n| n.replace('"', "'")).unwrap_or_default();
    let call = every(&all, "button, a[class*=btn], a[class*=button], a[class*=cta], a[role=button], input[type=submit]").iter().filter(|e| shown(e)).map(|e| e.value().attr("value").map_or_else(|| words(e), str::to_string)).filter(|w| {
        let low = w.to_lowercase();
        let first = low.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        !["copy", "copied", "close", "search", "skip", "next", "previous", "back", "menu", "toggle", "accept", "reject", "login"].contains(&first) && !["log in", "sign in", "show all", "show more", "show less", "load more"].iter().any(|k| low.starts_with(k))
    }).find_map(|w| line(&w, 28));
    match (&name, &call) {
        (n, Some(c)) if !n.is_empty() => texts.push(format!("{n}. {c}{}", if c.ends_with(['.', '!', '?']) { "" } else { "." })),
        (n, None) if !n.is_empty() => texts.push(n.clone()),
        (_, Some(c)) => texts.push(c.clone()),
        _ => {}
    }
    let mut css: String = every(&all, "style").iter().map(|s| s.text().collect::<String>() + "\n").collect();
    every(&all, "body[style], main[style], header[style], section[style], div[style], a[style], button[style], h1[style]").iter().filter(|e| shown(e)).for_each(|e| css += &format!("{};\n", e.value().attr("style").unwrap_or("")));
    let mut far = vec![];
    for l in every(&all, "link[href]").iter().filter(|l| l.value().attr("rel").is_some_and(|r| r.to_lowercase().contains("stylesheet"))) {
        let href = l.value().attr("href").unwrap_or("");
        match beside(&dir, href).and_then(|f| std::fs::read_to_string(dir.join(f)).ok()) {
            Some(t) => css += &t,
            None => far.push(href.to_string()),
        }
    }
    let theme = meta("theme-color").map(|t| hexes(&t)).unwrap_or_default();
    let mut hues: Vec<String> = vec![];
    theme.into_iter().chain(hexes(&css)).for_each(|h| if !hues.contains(&h.0) { hues.push(h.0) });
    hues.truncate(3);
    let mut pictures: Vec<String> = vec![];
    let mut away = 0;
    for i in every(&all, "img[src], link[rel~=icon]") {
        let link = i.value().attr("src").or(i.value().attr("href")).unwrap_or("");
        let logo = [Some(link), i.value().attr("alt"), i.value().attr("class"), i.value().attr("id")].into_iter().flatten().any(|v| v.to_lowercase().contains("logo"));
        match beside(&dir, link) {
            Some(f) if !pictures.iter().any(|p| p.split(" (").next() == Some(&f)) => {
                let alt = i.value().attr("alt").unwrap_or("").trim().replace('"', "'");
                let about = if logo { "logo".to_string() } else { alt.chars().take(50).collect() };
                pictures.push(if about.is_empty() { f } else { format!("{f} ({about})") });
            }
            Some(_) => {}
            None => away += usize::from(!link.starts_with("data:") && !link.is_empty()),
        }
    }
    pictures.sort_by_key(|p| !p.ends_with("(logo)"));
    let about = meta("description").or(meta("og:description")).or(paragraphs.first().cloned()).map(|a| a.replace(['"', '“', '”'], "'").chars().take(240).collect::<String>());
    let mut brief = format!("# {}\n\n", if name.is_empty() { "Film 1" } else { &name });
    if !name.is_empty() {
        brief += &format!("Brand: {name}\n");
    }
    brief += &format!("Words in order: {}\n", texts.iter().map(|t| format!("\"{t}\"")).collect::<Vec<_>>().join(" "));
    if !hues.is_empty() {
        brief += &format!("Colours: {}\n", hues.iter().map(|h| format!("#{h}")).collect::<Vec<_>>().join(" "));
    }
    about.iter().for_each(|a| brief += &format!("Purpose: {a}\n"));
    let list = |v: &[String]| v.iter().take(6).cloned().collect::<Vec<_>>().join(", ") + &if v.len() > 6 { format!(" and {} more", v.len() - 6) } else { String::new() };
    let mut said = format!("{file} is a web page. Read from it: {}{} heading{}, {} paragraph{}, {}, {}. No script was run and nothing was fetched.\n", if name.is_empty() { "no name, ".to_string() } else { format!("the name \"{name}\", ") }, first.len() + second.len(), if first.len() + second.len() == 1 { "" } else { "s" }, paragraphs.len(), if paragraphs.len() == 1 { "" } else { "s" }, cost.map_or("no price".to_string(), |c| format!("the price \"{c}\"")), if hues.is_empty() { "no colour".to_string() } else { format!("the colours {}", hues.iter().map(|h| format!("#{h}")).collect::<Vec<_>>().join(" ")) });
    if !pictures.is_empty() {
        said += &format!("  Pictures beside it, not placed yet: {}. Place one with <img src=\"{}\" style=\"width: 480px\">.\n", list(&pictures), pictures[0].split(" (").next().unwrap_or(""));
    }
    if away > 0 || !far.is_empty() {
        said += &format!("  Not here, so not read: {}.\n", [(away, "picture"), (far.len(), "style file")].iter().filter(|x| x.0 > 0).map(|x| format!("{} {}{}", x.0, x.1, if x.0 == 1 { "" } else { "s" })).collect::<Vec<_>>().join(" and "));
        if !far.is_empty() {
            said += "  The colours stand in the style file, so those above are a guess: ask for the real ones, or save the file beside the page.\n";
        }
    }
    Ok(Page { brief, said })
}
