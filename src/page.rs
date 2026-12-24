use scraper::{ElementRef, Html, Selector};
use std::path::Path;

pub fn is(file: &str, text: &str) -> bool {
    let name = file.to_lowercase();
    let low: String = text.trim_start_matches('\u{feff}').trim_start().chars().take(600).collect::<String>().to_lowercase();
    name.ends_with(".html") || name.ends_with(".htm") || low.starts_with("<!doctype html") || low.starts_with("<html") || low.starts_with("<head")
}

pub fn address(file: &str) -> Option<String> {
    let low = file.to_lowercase();
    if low.starts_with("www.") { Some(format!("https://{file}")) } else { low.contains("://").then(|| file.to_string()) }
}

pub fn every<'a>(all: &'a Html, what: &str) -> Vec<ElementRef<'a>> {
    Selector::parse(what).map(|s| all.select(&s).collect()).unwrap_or_default()
}

pub fn shown(e: &ElementRef) -> bool {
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

pub fn words(e: &ElementRef) -> String {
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

pub fn price(text: &str) -> bool {
    let marks = ["$", "€", "£", "₹", "¥", "USD", "EUR", "GBP", "AED", "PKR"];
    let nothing = text.chars().filter(char::is_ascii_digit).all(|c| c == '0');
    let small = text.split_whitespace().count() < 5 || text.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["per", "month", "mo", "year", "from", "only", "once", "each"].contains(&w));
    let many = marks[..5].iter().map(|m| text.matches(m).count()).sum::<usize>() > 1;
    small && !many && text.chars().count() <= 32 && !nothing && !text.contains(['<', '=', '{']) && text.chars().any(|c| c.is_ascii_digit()) && marks.iter().any(|m| text.match_indices(m).any(|(i, _)| text[i + m.len()..].trim_start().starts_with(|c: char| c.is_ascii_digit()) || text[..i].trim_end().ends_with(|c: char| c.is_ascii_digit())))
}

pub fn beside(dir: &Path, link: &str) -> Option<String> {
    let link = link.split(['?', '#']).next()?.trim().replace("%20", " ");
    if link.is_empty() || link.contains(':') || link.starts_with("//") || link.starts_with('\\') || link.split(['/', '\\']).any(|p| p == "..") {
        return None;
    }
    let link = link.trim_start_matches("./").trim_start_matches('/').to_string();
    dir.join(&link).is_file().then_some(link)
}

pub fn calls(w: &str) -> bool {
    let low = w.to_lowercase();
    let first = low.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    !["copy", "copied", "close", "search", "skip", "next", "previous", "back", "menu", "toggle", "accept", "reject", "login", "play", "pause", "open", "github"].contains(&first) && !["log in", "sign in", "show all", "show more", "show less", "load more"].iter().any(|k| low.starts_with(k)) && !low.contains("github")
}
