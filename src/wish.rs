use crate::{film::{Film, Problem}, note, tree::{self, Tree}};

const ASKS: [&str; 18] = ["must ", "never ", "do not ", "don't ", "don’t ", "always ", "exactly ", "has to ", "have to ", "should ", "needs to ", "at most ", "at least ", "no more than ", "make sure", "please ", "not allowed", "the client"];
const LABELS: [&str; 9] = ["purpose", "shape", "length", "on-screen", "words", "colours", "colors", "mood", "format"];

fn known(film: &Film, tree: &Tree, about: &str) -> bool {
    let id = about.trim_start_matches('#');
    about.is_empty() || about == "film" || film.scenes.iter().any(|s| s.id == id) || about.starts_with(['#', '.']) && (!tree.find(about).is_empty() || film.scenes.iter().flat_map(|s| &s.nodes).any(|n| tree::bare(&n.label) == about || matches!(&n.kind, crate::film::Kind::Drawing(d) if d.named.iter().any(|x| x.0 == about))))
}

pub fn problems(film: &Film, src: &str) -> Vec<Problem> {
    let tree = tree::read(src);
    let place = film.scenes.first().map_or(String::new(), |s| s.id.clone());
    note::all(src).iter().filter_map(|n| {
        let text = if !n.closed {
            format!("<note for=\"{}\"> is not closed. Write it as <note for=\"#lid\">The blue is the client's.</note>", n.about)
        } else if n.text.is_empty() {
            format!("<note for=\"{}\"> is empty. Write the wish or the decision in it", n.about)
        } else if !known(film, &tree, &n.about) {
            let ids: Vec<String> = tree.tags.iter().filter_map(|t| t.get("id").map(|i| if t.name == "scene" { i.to_string() } else { format!("#{i}") })).collect();
            let names: Vec<&str> = ids.iter().map(String::as_str).collect();
            format!("the note for {} names nothing in this film{}. Give it a scene's id, an element's #id or .class, or film. It says: {}", n.about, crate::known::closest(&n.about, &names).map_or(String::new(), |k| format!(", the closest is {k}")), tree::short(&n.text, 120))
        } else {
            return None;
        };
        Some(Problem { error: false, code: "note", text, place: place.clone(), time: None })
    }).collect()
}

fn about(tree: &Tree, sentence: &str) -> Option<String> {
    let words: Vec<String> = sentence.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(str::to_string).collect();
    let said = |id: &str| id.to_lowercase().split(['-', '_']).any(|p| p.len() > 2 && !crate::retell::PLAIN.contains(&format!(" {p} ")) && !["main", "stage", "name", "close", "word", "words", "scene", "the", "film"].contains(&p) && words.iter().any(|w| w == p || w.strip_suffix('s') == Some(p) || w.strip_suffix("es") == Some(p)));
    let ids = || tree.tags.iter().filter(|t| t.name != "scene").filter_map(|t| t.get("id"));
    ids().filter(|id| said(id)).min_by_key(|id| id.len()).map(|id| format!("#{id}")).or_else(|| {
        let has = |w: &[&str]| w.iter().any(|w| words.iter().any(|x| x == w));
        let id = |k: &str| tree.tags.iter().find(|t| t.get("id") == Some(k)).map(|t| if t.name == "scene" { k.to_string() } else { format!("#{k}") });
        if has(&["name", "logo"]) { id("name").or(id("close")) } else if has(&["close", "ending", "end", "last"]) { id("close") } else { None }
    })
}

pub fn asks(text: &str) -> bool {
    let low = format!("{} ", text.to_lowercase());
    ASKS.iter().any(|a| low.match_indices(a).any(|(i, _)| i == 0 || !low[..i].ends_with(char::is_alphabetic)))
}

pub fn first(film: &str, brief: &str, part: &str) -> (String, usize) {
    let tree = tree::read(film);
    let head = brief.split("\n## ").next().filter(|h| h.len() < brief.len()).unwrap_or("");
    let mut out: Vec<(String, String)> = vec![];
    for (own, text) in [(true, part), (false, head)] {
        for line in text.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' ']).replace("**", "")).filter(|l| !l.starts_with('#')) {
            let line = match line.split_once(':') {
                Some((k, _)) if LABELS.iter().any(|l| k.to_lowercase().starts_with(l)) => continue,
                Some((k, v)) if k.len() < 28 => v.trim().to_string(),
                _ => line,
            };
            for s in line.split_inclusive(['.', '!']).map(str::trim).filter(|s| s.len() > 8) {
                if !asks(s) || s.contains(['"', '“', '”']) && ["say", "read", "show"].iter().any(|w| s.to_lowercase().split(['"', '“']).next().is_some_and(|b| b.trim_end().trim_end_matches(':').ends_with(w))) {
                    continue;
                }
                let who = about(&tree, s);
                if own || who.is_some() || !out.iter().any(|n| n.0 == "film") {
                    out.push((who.unwrap_or("film".into()), tree::short(s, 200)));
                }
            }
        }
    }
    out.truncate(5);
    let Some(at) = film.find("</style>").map(|i| i + 8).filter(|_| !out.is_empty()) else { return (film.to_string(), 0) };
    let safe = |x: &str| x.replace('&', "&amp;").replace('<', "&lt;");
    let lines: String = out.iter().map(|(w, s)| format!("\n  <note for=\"{w}\">{}</note>", safe(s))).collect();
    (format!("{}{lines}{}", &film[..at], &film[at..]), out.len())
}
