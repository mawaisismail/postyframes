use crate::css::{Decl, split_top};

const SIDES: [&str; 4] = ["margin", "padding", "inset", "border"];
const QUIET: [&str; 14] = [
    "will-change", "pointer-events", "cursor", "user-select", "-webkit-user-select", "touch-action", "-webkit-tap-highlight-color", "-webkit-font-smoothing", "-moz-osx-font-smoothing", "text-rendering", "-webkit-text-size-adjust", "text-size-adjust",
    "overscroll-behavior", "caret-color",
];

pub fn quiet(name: &str) -> bool {
    QUIET.contains(&name) || name.starts_with("scroll-") || name.starts_with("scrollbar-")
}

fn side(kind: &str, start: bool, rtl: bool) -> &'static str {
    match (kind, start) {
        ("block", true) => "top",
        ("block", false) => "bottom",
        (_, s) if s != rtl => "left",
        _ => "right",
    }
}

fn logical(name: &str) -> Option<(&str, &str, Option<bool>)> {
    let base = SIDES.into_iter().find(|b| name.strip_prefix(b).is_some_and(|r| r.starts_with('-')))?;
    match &name[base.len() + 1..] {
        "inline" => Some((base, "inline", None)),
        "block" => Some((base, "block", None)),
        "inline-start" => Some((base, "inline", Some(true))),
        "inline-end" => Some((base, "inline", Some(false))),
        "block-start" => Some((base, "block", Some(true))),
        "block-end" => Some((base, "block", Some(false))),
        _ => None,
    }
}

pub fn known(name: &str) -> bool {
    name == "font" || logical(name).is_some()
}

fn font(v: &str) -> Result<Vec<(String, String)>, String> {
    let bad = || format!("\"{v}\" is not understood. Write weight, size and family, like font: 700 24px/1.2 Inter");
    let v = v.replace(" /", "/").replace("/ ", "/");
    let parts = split_top(&v, ' ');
    let sized = |w: &String| w.starts_with(|c: char| c.is_ascii_digit() || c == '.') && w.split('/').next().is_some_and(|x| x.ends_with(|c: char| c.is_alphabetic() || c == '%')) || w.starts_with("calc(") || w.starts_with("clamp(") || w.starts_with("min(") || w.starts_with("max(");
    let k = parts.iter().position(sized).ok_or_else(bad)?;
    let (mut style, mut weight) = ("normal", "normal");
    for w in &parts[..k] {
        match w.as_str() {
            "normal" | "small-caps" => {}
            "italic" | "oblique" => style = w,
            "bold" => weight = w,
            w if w.parse::<f64>().is_ok() => weight = w,
            _ => return Err(bad()),
        }
    }
    if parts[..k].iter().any(|w| w == "small-caps") {
        return Err("small-caps is not supported. Use text-transform: uppercase and a smaller size".into());
    }
    let (size, line) = match split_top(&parts[k], '/')[..] {
        [ref s] => (s.clone(), "normal".to_string()),
        [ref s, ref l] => (s.clone(), l.clone()),
        _ => return Err(bad()),
    };
    let family = parts[k + 1..].join(" ");
    if family.is_empty() {
        return Err(bad());
    }
    Ok([("font-style", style.to_string()), ("font-weight", weight.to_string()), ("font-variant-numeric", "normal".into()), ("font-size", size), ("line-height", line), ("font-family", family)].map(|(k, v)| (k.to_string(), v)).to_vec())
}

pub fn long(d: &Decl, value: &str, rtl: bool) -> Result<Vec<Decl>, String> {
    let made = if d.name == "font" {
        font(value)?
    } else if let Some((base, kind, one)) = logical(&d.name) {
        let name = |start: bool| if base == "inset" { side(kind, start, rtl).to_string() } else { format!("{base}-{}", side(kind, start, rtl)) };
        match one {
            Some(start) => vec![(name(start), value.to_string())],
            None if base == "border" => vec![(name(true), value.to_string()), (name(false), value.to_string())],
            None => {
                let p = split_top(value, ' ');
                let (Some(a), true) = (p.first(), p.len() < 3) else { return Err(format!("\"{value}\" needs one or two sizes, like {}: 20px 40px", d.name)) };
                vec![(name(true), a.clone()), (name(false), p.get(1).unwrap_or(a).clone())]
            }
        }
    } else {
        return Ok(vec![d.clone()]);
    };
    Ok(made.into_iter().map(|(name, value)| Decl { name, value, ..d.clone() }).collect())
}
