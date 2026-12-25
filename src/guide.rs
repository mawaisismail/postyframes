const TEXT: &str = include_str!("../GUIDE.md");
pub const PAGE: usize = 17_500;
const FIRST: [&str; 7] = ["# How to write a PostyFrames film", "## The way to work", "## The words you need", "## Sizes", "## Parts", "## CSS that works", "## Good films"];
const SOLID: [&str; 11] = [
    "- A real 3D scene",
    "- `postyframes start brief.md --film N",
    "- **Let `<shot>` place the camera.**",
    "- **Give every shot a `move`.**",
    "- **Ready places:",
    "- **Ready 3D objects:",
    "- **Details of middle size make a thing look real.**",
    "- **Something that travels gets a `path`",
    "- **Give every object the brief names an `id`**",
    "- Start every world from a light mood:",
    "- **Words stay clear.**",
];
const APART: [(&str, &[&str]); 10] = [
    ("3d", &["## 3D worlds"]),
    ("falls", &["## Things that fall"]),
    ("causes", &["## Causes and promises"]),
    ("marks", &["## Marks: point at a word, a row or a thing"]),
    ("js", &["## JavaScript", "## JavaScript libraries"]),
    ("sound", &["## Sound"]),
    ("sounds", &["## Any sound you can say"]),
    ("data", &["## Films that stay true", "## Many languages"]),
    ("work", &["## Every question you can ask"]),
    ("machines", &["## Several machines"]),
];
const MANY: &str = "One film, many versions:";

fn sections() -> Vec<&'static str> {
    let mut cuts: Vec<usize> = TEXT.match_indices("\n## ").map(|m| m.0 + 1).collect();
    cuts.insert(0, 0);
    cuts.push(TEXT.len());
    cuts.windows(2).map(|w| &TEXT[w[0]..w[1]]).collect()
}

fn head(section: &str) -> &str {
    section.lines().next().unwrap_or("")
}

fn solid(text: &str) -> Vec<String> {
    let mut cuts: Vec<usize> = text.match_indices("\n- ").map(|m| m.0 + 1).collect();
    let top = cuts.first().copied().unwrap_or(text.len());
    cuts.push(text.len());
    let all: Vec<String> = cuts.windows(2).map(|w| format!("{}\n", text[w[0]..w[1]].trim_end())).collect();
    let first = SOLID.iter().filter_map(|k| all.iter().find(|b| b.starts_with(k))).cloned().collect::<String>();
    let rest = all.iter().filter(|b| !SOLID.iter().any(|k| b.starts_with(k))).cloned().collect::<String>();
    vec![format!("{}{first}\n", &text[..top]), format!("## More about 3D worlds\n\n{rest}\n")]
}

fn chapter(name: &str) -> Option<Vec<String>> {
    let all = sections();
    let many = TEXT.lines().find(|l| l.starts_with(MANY)).unwrap_or("");
    if let Some((_, titles)) = APART.iter().find(|a| a.0 == name) {
        let text: String = titles.iter().filter_map(|t| all.iter().find(|s| head(s) == *t)).copied().collect();
        return Some(match name {
            "data" => vec![format!("{many}\n\n{text}")],
            "3d" => solid(&text),
            _ => vec![text],
        });
    }
    if !name.is_empty() {
        return None;
    }
    let core: Vec<&str> = all.into_iter().filter(|s| APART.iter().all(|a| !a.1.contains(&head(s)))).collect();
    let first = FIRST.iter().filter_map(|f| core.iter().find(|s| head(s) == *f)).map(|s| if head(s) == "## Parts" { short() } else { s.to_string() }).collect::<String>();
    let rest = core.iter().filter(|s| !FIRST.contains(&head(s))).copied().collect::<String>();
    Some(vec![first.replace(&format!("{many}\n\n"), ""), rest])
}

fn pages(name: &str) -> Option<Vec<String>> {
    chapter(name).map(|c| c.iter().flat_map(|t| split(t, PAGE).into_iter().map(str::to_string).collect::<Vec<_>>()).collect())
}

fn short() -> String {
    format!("## Parts\n\nReady-made, already drawn and moving, one line of code each: {}. `postyframes parts` shows each with its line of code. All take `at=\"1.2s\"` and `style`. Use a part for a plain fact, and draw the one thing the film is about yourself. `<ending name=\"Harbor\" line=\"Update today.\"> your drawing </ending>` is a finished close.\n\n", crate::parts::NAMES.join(", "))
}

fn split(text: &str, most: usize) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = text;
    while rest.len() > most {
        let (mut fence, mut blank, mut at) = (false, true, 0);
        let (mut line, mut part) = (0, 0);
        for l in rest.split_inclusive('\n') {
            if at > most {
                break;
            }
            if !fence && at > 0 {
                if l.starts_with("## ") {
                    part = at;
                }
                if l.starts_with("- ") || blank && !l.starts_with(' ') && l.len() > 1 {
                    line = at;
                }
            }
            if l.trim_start().starts_with("```") {
                fence = !fence;
            }
            blank = l.trim().is_empty();
            at += l.len();
        }
        let cut = if part * 2 > most { part } else if line > 0 { line } else { rest.floor_char_boundary(most) };
        out.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    out.push(rest);
    out
}

fn topics(page: &str) -> String {
    page.lines().filter_map(|l| l.strip_prefix("## ")).map(str::to_lowercase).collect::<Vec<_>>().join(", ")
}

fn call(name: &str, page: usize) -> String {
    let number = if page > 1 { page.to_string() } else { String::new() };
    let name = if name.is_empty() && page > 1 { "part" } else { name };
    format!("`{}`", ["postyframes guide", name, &number].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" "))
}

pub fn names() -> Vec<String> {
    std::iter::once("")
        .chain(APART.iter().map(|a| a.0))
        .flat_map(|n| {
            let count = pages(n).map_or(0, |p| p.len());
            (1..=count).map(move |p| if p == 1 { n.to_string() } else { format!("{n} {p}").trim().to_string() })
        })
        .filter(|n| !n.is_empty())
        .collect()
}

pub fn guide(asked: &[String]) -> Result<String, String> {
    let words: Vec<String> = asked.iter().flat_map(|a| a.split_whitespace()).map(str::to_lowercase).collect();
    if words.first().is_some_and(|w| w == "all") {
        return Ok(TEXT.to_string());
    }
    let words: Vec<String> = if words.len() == 2 && words[0] == "part" { words[1..].to_vec() } else { words };
    let page = words.last().and_then(|w| w.parse::<usize>().ok());
    let name = words.first().filter(|w| w.parse::<usize>().is_err()).map_or("", |w| if w == "mark" { "marks" } else { w });
    let unknown = || format!("there is no guide called {}. There are: {}. `postyframes guide all` prints everything at once, longer than most agents can read in one answer", words.join(" "), std::iter::once(call("", 1)).chain(names().iter().map(|n| call(n, 1))).collect::<Vec<_>>().join(", "));
    let pages = pages(name).filter(|_| words.len() <= 2).ok_or_else(unknown)?;
    let at = page.unwrap_or(1);
    let body = at.checked_sub(1).and_then(|i| pages.get(i)).ok_or_else(unknown)?.trim_end();
    let end = match pages.get(at) {
        Some(_) if at == 1 && matches!(name, "" | "3d") => format!("Part 1 of {} ends here. Next: write the film, this part is enough to begin{}. More, when the film needs it: {}", pages.len(), if name.is_empty() { " and for a good flat film" } else { "" }, (2..=pages.len()).map(|k| format!("{} ({})", call(name, k), topics(&pages[k - 1]))).map(|t| t.replace(" ()", "")).collect::<Vec<_>>().join(", ")),
        Some(next) if topics(next).is_empty() => format!("Part {at} of {} ends here. Next: {}", pages.len(), call(name, at + 1)),
        Some(next) => format!("Part {at} of {} ends here. Next, before you write: {} ({})", pages.len(), call(name, at + 1), topics(next)),
        None if name.is_empty() => format!("The guide ends here. Only when the film needs it: {} (a <world>), {} (every question about a film), {} (things that fall, bounce, stack), {} (one thing sets off the next, promises), {} (rings, arrows, labels), {} (scripts, formulas that draw, libraries), {} (voice, music, captions), {} (any sound said in words), {} (many versions, languages, values from files), {} (several computers)", call("3d", 1), call("work", 1), call("falls", 1), call("causes", 1), call("marks", 1), call("js", 1), call("sound", 1), call("sounds", 1), call("data", 1), call("machines", 1)),
        None => format!("This chapter ends here. Next: write the film, then `postyframes look film.html`. The main text is {}", call("", 1)),
    };
    Ok(format!("{body}\n\n{end}\n"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_page_ends_between_paragraphs_and_loses_nothing() {
        let text = format!("## One\n\n{}\n\n```html\n{}```\n\n## Two\n\n{}", "word ".repeat(30), "<a>\n\n".repeat(30), "- item\n".repeat(80));
        let pages = super::split(&text, 300);
        assert_eq!(pages.concat(), text);
        assert!(pages.iter().all(|p| p.len() <= 300 && p.matches("```").count() % 2 == 0), "{pages:#?}");
    }
}
