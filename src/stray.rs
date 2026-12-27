use crate::{film::Problem, tree::{self, Tag, Tree}};

const SOLID: [&str; 6] = ["mesh", "model", "particles", "flame", "group", "skin"];
const FLAT: [&str; 11] = ["g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "curve", "use", "tspan"];

pub fn above<'a>(tree: &'a Tree, mut i: usize) -> impl Iterator<Item = &'a Tag> {
    std::iter::from_fn(move || {
        i = tree.tags[i].up?;
        Some(&tree.tags[i])
    })
}

pub fn line(src: &str, t: &Tag) -> usize {
    src[..t.open.start].matches('\n').count() + 1
}

pub fn called(t: &Tag) -> String {
    t.get("id").map(|i| format!("#{i}")).or_else(|| t.get("class").and_then(|c| c.split_whitespace().next()).map(|c| format!(".{c}"))).unwrap_or_else(|| t.name.clone())
}

pub fn explain(mut all: Vec<Problem>, src: &str) -> Vec<Problem> {
    const END: &str = "is not a known element";
    if !all.iter().any(|p| p.code == "element" && p.text.ends_with(END)) {
        return all;
    }
    let tree = tree::read(src);
    let mut out: Vec<Problem> = vec![];
    let mut told: Vec<String> = vec![];
    for (i, t) in tree.tags.iter().enumerate() {
        let within = |k: &[&str]| above(&tree, i).any(|u| k.contains(&u.name.as_str()));
        if within(&["svg", "world", "script", "style"]) {
            continue;
        }
        let n = t.name.as_str();
        let text = if n == "thing" {
            let name = t.get("name").unwrap_or("bag");
            format!("<thing> draws only inside an <svg> or a <world>. Write <svg viewBox=\"0 0 100 100\"><thing name=\"{name}\" x=\"50\" y=\"50\" size=\"100\"/></svg>")
        } else if SOLID.contains(&n) {
            format!("<{n}> belongs inside a <world>: <world light=\"soft\">{}</world>", if n == "mesh" { "<mesh shape=\"box\"/>".to_string() } else { format!("<{n}>") })
        } else if FLAT.contains(&n) {
            format!("<{n}> draws only inside an <svg>: <svg viewBox=\"0 0 1080 1080\"><{n} .../></svg>")
        } else if n == "let" {
            "<let> names a value only inside an <svg> or a <world>: write it as the first line in there".into()
        } else {
            continue;
        };
        if out.len() < 6 {
            out.push(Problem { error: true, code: "element", text: format!("(line {}): {text}", line(src, t)), place: n.to_string(), time: None });
        }
        told.push(if n == "thing" { "g".into() } else { n.to_string() });
    }
    all.retain(|p| !(p.code == "element" && p.text.ends_with(END) && told.iter().any(|t| p.text.starts_with(&format!("<{t}> ")))));
    for p in all.iter_mut().filter(|p| p.code == "element" && p.text.ends_with(END)) {
        let name = p.text.trim_start_matches('<').split('>').next().unwrap_or("").to_string();
        if let Some(t) = tree.tags.iter().find(|t| t.name == name) {
            let near = crate::known::closest(&name, &crate::parts::NAMES).map_or(String::new(), |k| format!(". Did you mean <{k}>?"));
            p.text = format!("(line {}): <{name}> {END}{near}", line(src, t));
        }
    }
    out.extend(all);
    out
}
