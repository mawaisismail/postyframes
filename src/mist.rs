use crate::style::{Color, color};
use scraper::ElementRef;
use std::collections::HashMap;
use vello_cpu::kurbo::{Affine, BezPath, Rect, Shape, Vec2};

pub struct Mist {
    pub region: Option<BezPath>,
    pub blur: f64,
    pub glow: Vec<([f64; 3], Color)>,
}

#[derive(Clone)]
struct Layer {
    ink: Option<Color>,
    off: Vec2,
    dev: f64,
}

#[derive(Clone)]
enum Got {
    Layers(Vec<Layer>),
    Flood(Color),
}

pub struct Read {
    pub blur: f64,
    pub glow: Vec<([f64; 3], Color)>,
    pub under: bool,
}

fn see(c: Color, k: f64) -> Color {
    let mut c = c;
    c.components[3] = (c.components[3] as f64 * k).clamp(0.0, 1.0) as f32;
    c
}

fn bright(v: f64) -> f32 {
    let v = v.clamp(0.0, 1.0);
    (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) as f32
}

fn tag(e: ElementRef) -> String {
    let n = e.value().name();
    n.strip_prefix("svg:").unwrap_or(n).to_ascii_lowercase()
}

fn value(e: ElementRef, k: &str) -> Option<String> {
    let styled = e.value().attr("style").and_then(|s| s.split(';').filter_map(|d| d.split_once(':')).find(|d| d.0.trim() == k).map(|d| d.1.trim().to_string()));
    styled.or_else(|| e.value().attrs().find(|a| a.0.eq_ignore_ascii_case(k)).map(|a| a.1.trim().to_string())).filter(|v| !v.is_empty())
}

fn nums(e: ElementRef, k: &str) -> Vec<f64> {
    value(e, k).map_or(vec![], |v| v.split([' ', ',', '\n', '\t', '\r']).filter_map(|x| x.parse().ok()).collect())
}

fn flood(e: ElementRef) -> Result<Color, String> {
    let c = value(e, "flood-color").map_or(Ok(Color::BLACK), |v| color(&v))?;
    Ok(see(c, nums(e, "flood-opacity").first().copied().unwrap_or(1.0)))
}

pub fn read(filter: ElementRef) -> Result<Read, String> {
    let plain = || vec![Layer { ink: None, off: Vec2::ZERO, dev: 0.0 }];
    let deaf = |e: ElementRef| format!("<{}>", e.value().name());
    if value(filter, "primitiveUnits").is_some_and(|v| v == "objectBoundingBox") {
        return Err("primitiveUnits=\"objectBoundingBox\"".into());
    }
    let mut named: HashMap<String, Got> = HashMap::new();
    let mut last = Got::Layers(plain());
    let mut under = false;
    for e in filter.child_elements() {
        let name = tag(e);
        let get = |k: &str| match value(e, k).as_deref() {
            None => Ok(last.clone()),
            Some("SourceGraphic") => Ok(Got::Layers(plain())),
            Some("SourceAlpha") => Ok(Got::Layers(vec![Layer { ink: Some(Color::BLACK), off: Vec2::ZERO, dev: 0.0 }])),
            Some(n) => named.get(n).cloned().ok_or(format!("in=\"{n}\"")),
        };
        let layers = |g: Got| match g {
            Got::Layers(l) => Ok(l),
            Got::Flood(c) if c.components[3] <= 0.0 => Ok(vec![]),
            Got::Flood(_) => Err(deaf(e)),
        };
        let one = |g: Got| layers(g).and_then(|mut l| if l.len() == 1 { Ok(l.remove(0)) } else { Err(deaf(e)) });
        let spread = || match nums(e, "stdDeviation")[..] {
            [] => Ok(0.0),
            [a] if a >= 0.0 => Ok(a),
            [a, b] if a == b && a >= 0.0 => Ok(a),
            _ => Err("a blur that differs across and down".to_string()),
        };
        let shift = |k: &str, d: f64| nums(e, k).first().copied().unwrap_or(d);
        let made = match name.as_str() {
            "title" | "desc" => continue,
            "feflood" => Got::Flood(flood(e)?),
            "feoffset" => {
                let by = Vec2::new(shift("dx", 0.0), shift("dy", 0.0));
                Got::Layers(layers(get("in")?)?.into_iter().map(|l| Layer { off: l.off + by, ..l }).collect())
            }
            "fegaussianblur" => {
                let k = spread()?;
                Got::Layers(vec![one(get("in")?)?].into_iter().map(|l| Layer { dev: l.dev.hypot(k), ..l }).collect())
            }
            "fedropshadow" => {
                let l = one(get("in")?)?;
                let (by, k) = (Vec2::new(shift("dx", 2.0), shift("dy", 2.0)), if value(e, "stdDeviation").is_some() { spread()? } else { 2.0 });
                let c = flood(e)?;
                let c = see(c, l.ink.map_or(1.0, |i| i.components[3] as f64));
                Got::Layers(vec![Layer { ink: Some(c), off: l.off + by, dev: l.dev.hypot(k) }, l])
            }
            "fecolormatrix" => {
                let v = nums(e, "values");
                let from = one(get("in")?)?;
                if value(e, "type").is_some_and(|t| t != "matrix") || v.len() != 20 || (0..4).any(|r| v[r * 5..r * 5 + 3].iter().any(|x| *x != 0.0)) || [3, 8, 13, 19].iter().any(|i| v[*i] != 0.0) {
                    return Err("a colour effect".into());
                }
                let flat = value(e, "color-interpolation-filters").or(value(filter, "color-interpolation-filters")).is_some_and(|v| v == "sRGB");
                let part = |x: f64| if flat { x.clamp(0.0, 1.0) as f32 } else { bright(x) };
                let had = from.ink.map_or(1.0, |i| i.components[3] as f64);
                if v[18] > 1.0 && from.dev > 0.0 {
                    return Err("a colour effect".into());
                }
                Got::Layers(vec![Layer { ink: Some(Color::new([part(v[4]), part(v[9]), part(v[14]), (had * v[18]).clamp(0.0, 1.0) as f32])), ..from }])
            }
            "fecomponenttransfer" => {
                let from = one(get("in")?)?;
                let mut k = 1.0;
                for f in e.child_elements() {
                    let plain = tag(f) == "fefunca" && value(f, "type").as_deref() == Some("linear") && nums(f, "intercept").first().copied().unwrap_or(0.0) == 0.0;
                    if !plain {
                        return Err("a colour effect".into());
                    }
                    k = nums(f, "slope").first().copied().unwrap_or(1.0);
                }
                Got::Layers(vec![Layer { ink: Some(see(from.ink.ok_or("a colour effect")?, k)), ..from }])
            }
            "fecomposite" => match value(e, "operator").as_deref().unwrap_or("over") {
                "over" => Got::Layers([layers(get("in2")?)?, layers(get("in")?)?].concat()),
                "in" => {
                    let (Got::Flood(c), shape) = (get("in")?, one(get("in2")?)?) else { return Err(deaf(e)) };
                    Got::Layers(vec![Layer { ink: Some(see(c, shape.ink.map_or(1.0, |i| i.components[3] as f64))), ..shape }])
                }
                "out" => {
                    let hole = one(get("in2")?)?;
                    if hole.off != Vec2::ZERO || hole.dev > 0.0 {
                        return Err("a shadow inside the shape".into());
                    }
                    under = true;
                    get("in")?
                }
                _ => return Err("a shadow inside the shape".into()),
            },
            "feblend" if value(e, "mode").is_none_or(|m| m == "normal") => Got::Layers([layers(get("in2")?)?, layers(get("in")?)?].concat()),
            "femerge" => {
                let mut all = vec![];
                for n in e.child_elements() {
                    all.extend(match value(n, "in").as_deref() {
                        Some("SourceGraphic") => plain(),
                        Some(k) => layers(named.get(k).cloned().ok_or(format!("in=\"{k}\""))?)?,
                        None => layers(last.clone())?,
                    });
                }
                Got::Layers(all)
            }
            _ => return Err(deaf(e)),
        };
        if let Some(n) = value(e, "result") {
            named.insert(n, made.clone());
        }
        last = made;
    }
    let Got::Layers(mut all) = last else { return Err("<feFlood>".into()) };
    let top = all.pop().filter(|l| l.ink.is_none() && l.off == Vec2::ZERO).ok_or("an effect that hides the shape itself")?;
    if top.dev > 0.0 && !all.is_empty() {
        return Err("a blur and a shadow together".into());
    }
    let glow = all.iter().map(|l| l.ink.map(|c| ([l.off.x, l.off.y, l.dev], c))).collect::<Option<Vec<_>>>().ok_or("a glow in the colours of the shape")?;
    Ok(Read { blur: top.dev, glow: glow.into_iter().filter(|g| g.1.components[3] > 0.0).collect(), under })
}

pub fn placed(r: &Read, at: Affine) -> Mist {
    let c = at.as_coeffs();
    let k = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
    Mist { region: None, blur: r.blur * k, glow: r.glow.iter().map(|(n, ink)| ([c[0] * n[0] + c[2] * n[1], c[1] * n[0] + c[3] * n[1], n[2] * k], *ink)).collect() }
}

pub fn region(filter: ElementRef, page: Rect, own: Rect) -> Option<BezPath> {
    let free = value(filter, "filterUnits").is_some_and(|v| v == "userSpaceOnUse");
    let base = if free { page } else { own };
    let side = |k: &str, d: f64, from: f64, whole: f64| {
        let v = value(filter, k);
        let share = v.as_deref().and_then(|v| v.strip_suffix('%')).and_then(|v| v.parse::<f64>().ok()).map(|v| v / 100.0);
        match (share, v.as_deref().and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())) {
            (Some(s), _) => from + s * whole,
            (None, Some(n)) if free => n,
            (None, n) => from + n.unwrap_or(d) * whole,
        }
    };
    let (x, y) = (side("x", -0.1, base.x0, base.width()), side("y", -0.1, base.y0, base.height()));
    let (w, h) = (side("width", 1.2, 0.0, base.width()), side("height", 1.2, 0.0, base.height()));
    (w > 0.0 && h > 0.0).then(|| Rect::new(x, y, x + w, y + h).to_path(0.1))
}
