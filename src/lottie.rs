use crate::draw::{Op, Paint, Shape2};
use serde_json::Value;
use std::{collections::HashMap, path::Path, sync::Arc};
use velato::{Composition, RenderSink, Renderer, model::ImageAsset, model::fixed};
use vello_cpu::{
    color::{AlphaColor, Srgb},
    kurbo::{Affine, Rect, Shape},
    Pixmap,
    peniko::{BlendMode, Brush},
};

pub type Pics = Arc<HashMap<String, (Arc<Pixmap>, u64)>>;

pub struct Lottie {
    pub made: Arc<Composition>,
    pub pics: Pics,
    pub speed: f64,
    pub start: f64,
    pub repeat: bool,
}

struct Sink<'a>(&'a mut Vec<Op>, &'a Pics, Vec<bool>);

impl RenderSink for Sink<'_> {
    fn push_layer(&mut self, blend: impl Into<BlendMode>, alpha: f32, transform: Affine, shape: &impl Shape) {
        self.0.push(Op::Blend(blend.into(), alpha, shape.to_path(0.1), transform));
    }
    fn push_clip_layer(&mut self, transform: Affine, shape: &impl Shape) {
        self.0.push(Op::Clip(shape.to_path(0.1), transform));
    }
    fn pop_layer(&mut self) {
        self.0.push(Op::Pop);
    }
    fn push_filter(&mut self, transform: Affine, effect: &velato::FilterEffect) -> velato::FilterLayerResult {
        match effect {
            velato::FilterEffect::GaussianBlur { std_deviation, .. } if std_deviation.x + std_deviation.y > 0.02 => self.0.push(Op::Blur(((std_deviation.x + std_deviation.y) / 2.0) as f32, transform)),
            velato::FilterEffect::DropShadow { color, offset, std_deviation } => self.0.push(Op::Glow([offset.x, offset.y, *std_deviation], *color, transform)),
            _ => return velato::FilterLayerResult::Unsupported,
        }
        velato::FilterLayerResult::Pushed
    }
    fn begin_layer_group(&mut self, name: &str, _: usize) {
        use vello_cpu::peniko::Mix;
        let mix = name.rsplit_once('\u{1}').and_then(|(_, n)| n.parse::<usize>().ok()).and_then(|n| {
            [Mix::Multiply, Mix::Screen, Mix::Overlay, Mix::Darken, Mix::Lighten, Mix::ColorDodge, Mix::ColorBurn, Mix::HardLight, Mix::SoftLight, Mix::Difference, Mix::Exclusion, Mix::Hue, Mix::Saturation, Mix::Color, Mix::Luminosity].get(n.wrapping_sub(1)).copied()
        });
        if let Some(mix) = mix {
            self.0.push(Op::Blend(mix.into(), 1.0, Rect::new(-1.0e5, -1.0e5, 1.0e5, 1.0e5).to_path(0.1), Affine::IDENTITY));
        }
        self.2.push(mix.is_some());
    }
    fn end_layer_group(&mut self) {
        if self.2.pop() == Some(true) {
            self.0.push(Op::Pop);
        }
    }
    fn draw(&mut self, stroke: Option<&fixed::Stroke>, transform: Affine, brush: &fixed::Brush, shape: &impl Shape) {
        let paint = match brush {
            Brush::Solid(c) => Paint::Solid(*c),
            Brush::Gradient(g) => Paint::Shade(g.clone(), Affine::IDENTITY),
            _ => Paint::Solid(AlphaColor::<Srgb>::TRANSPARENT),
        };
        let path = shape.to_path(0.1);
        self.0.push(Op::Draw(stroke.map_or(Shape2::Path(path.clone()), |s| Shape2::Pen(path, s.clone())), paint, transform, 1.0));
    }
    fn draw_image(&mut self, image: &ImageAsset, transform: Affine, alpha: f64) {
        let Some((p, tag)) = self.1.get(&image.id) else { return };
        let (w, h) = (image.width.unwrap_or(p.width() as f64), image.height.unwrap_or(p.height() as f64));
        let place = Affine::scale_non_uniform(w / p.width() as f64, h / p.height() as f64);
        self.0.push(Op::Draw(Shape2::Image(p.clone(), *tag, Rect::new(0.0, 0.0, w, h).to_path(0.1), place), Paint::Solid(AlphaColor::WHITE), transform, alpha as f32));
    }
}

fn trouble(v: &Value) -> Option<&'static str> {
    match v {
        Value::Object(m) => {
            if m.get("ddd").and_then(Value::as_f64) == Some(1.0) && ["rx", "ry"].iter().any(|k| m.get("ks").and_then(|s| s.get(*k)).is_some_and(|v| v["k"].as_f64() != Some(0.0))) {
                return Some("it turns things in 3D. Only flat movement works inside a Lottie file");
            }
            if let Some(Value::Array(masks)) = m.get("masksProperties") {
                if masks.iter().any(|k| !matches!(k["mode"].as_str(), Some("a" | "n" | "s" | "i") | None)) {
                    return Some("it uses a mask mode that is not known here. Masks that add, cut out or meet work");
                }
            }
            if m.get("x").is_some_and(Value::is_string) && m.contains_key("k") {
                return Some("it uses expressions. Bake them into keyframes in After Effects");
            }
            if m.get("ty").and_then(Value::as_str) == Some("rp") && m.get("c").is_some_and(|c| c["k"].as_f64().is_none_or(|n| n > 200.0)) {
                return Some("it repeats a shape too many times");
            }
            m.values().find_map(trouble)
        }
        Value::Array(a) => a.iter().find_map(trouble),
        _ => None,
    }
}

fn ring(m: &serde_json::Map<String, Value>) -> Option<Value> {
    let pair = |k: &str| {
        let v = &m.get(k)?["k"];
        Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?))
    };
    if m.get("ty").and_then(Value::as_str) != Some("el") {
        return None;
    }
    let ((x, y), (w, h)) = (pair("p")?, pair("s")?);
    let (w, h) = (w / 2.0, h / 2.0);
    let (a, b) = (w * 0.5519, h * 0.5519);
    let mut points = [([x, y - h], [-a, 0.0], [a, 0.0]), ([x + w, y], [0.0, -b], [0.0, b]), ([x, y + h], [a, 0.0], [-a, 0.0]), ([x - w, y], [0.0, b], [0.0, -b])];
    if m.get("d").and_then(Value::as_f64) == Some(3.0) {
        points[1..].reverse();
        points.iter_mut().for_each(|p| std::mem::swap(&mut p.1, &mut p.2));
    }
    let side = |f: fn(&([f64; 2], [f64; 2], [f64; 2])) -> [f64; 2]| points.iter().map(f).collect::<Vec<_>>();
    Some(serde_json::json!({"ty": "sh", "nm": "ring", "ks": {"a": 0, "k": {"c": true, "v": side(|p| p.0), "i": side(|p| p.1), "o": side(|p| p.2)}}}))
}

fn plain(m: &mut serde_json::Map<String, Value>) {
    let (w, h) = (m.get("sw").and_then(Value::as_f64).unwrap_or(0.0), m.get("sh").and_then(Value::as_f64).unwrap_or(0.0));
    let hex = m.get("sc").and_then(Value::as_str).and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok()).unwrap_or(0);
    let c = [16, 8, 0].map(|n| (hex >> n & 255) as f64 / 255.0);
    m.insert("ty".into(), 4.into());
    m.insert("shapes".into(), serde_json::json!([{"ty": "gr", "nm": "plain", "it": [
        {"ty": "sh", "nm": "area", "ks": {"a": 0, "k": {"c": true, "v": [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], "i": [[0, 0], [0, 0], [0, 0], [0, 0]], "o": [[0, 0], [0, 0], [0, 0], [0, 0]]}}},
        {"ty": "fl", "nm": "colour", "c": {"a": 0, "k": [c[0], c[1], c[2], 1.0]}, "o": {"a": 0, "k": 100}},
        {"ty": "tr", "p": {"a": 0, "k": [0, 0]}, "a": {"a": 0, "k": [0, 0]}, "s": {"a": 0, "k": [100, 100]}, "r": {"a": 0, "k": 0}, "o": {"a": 0, "k": 100}}
    ]}]));
}

fn hole(shape: &mut Value) {
    let pairs = |k: &str| -> Vec<[f64; 2]> { shape[k].as_array().into_iter().flatten().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect() };
    let (v, i, o) = (pairs("v"), pairs("i"), pairs("o"));
    if v.len() < 2 || i.len() != v.len() || o.len() != v.len() {
        return;
    }
    let turn: f64 = (0..v.len()).map(|k| v[k][0] * v[(k + 1) % v.len()][1] - v[(k + 1) % v.len()][0] * v[k][1]).sum();
    let far = 1.0e5;
    let mut frame = vec![[-far, -far], [far, -far], [far, far], [-far, far]];
    if turn > 0.0 {
        frame.reverse();
    }
    frame.push(frame[0]);
    let none = [0.0, 0.0];
    let mut points: Vec<([f64; 2], [f64; 2], [f64; 2])> = frame.iter().map(|p| (*p, none, none)).collect();
    points.push((v[0], none, o[0]));
    points.extend((1..v.len()).map(|k| (v[k], i[k], o[k])));
    points.push((v[0], i[0], none));
    *shape = serde_json::json!({"c": true, "v": points.iter().map(|p| p.0).collect::<Vec<_>>(), "i": points.iter().map(|p| p.1).collect::<Vec<_>>(), "o": points.iter().map(|p| p.2).collect::<Vec<_>>()});
}

fn joined(list: &mut Vec<Value>) {
    type Side = Vec<[f64; 2]>;
    let read = |m: &Value| -> Option<(Side, Side, Side)> {
        if m["mode"].as_str().is_some_and(|x| x != "a") || m["inv"].as_bool() == Some(true) || m["o"]["k"].as_f64().is_some_and(|o| o < 100.0) {
            return None;
        }
        let k = &m["pt"]["k"];
        let pairs = |n: &str| -> Option<Side> { k[n].as_array()?.iter().map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect() };
        let (v, i, o) = (pairs("v")?, pairs("i")?, pairs("o")?);
        (v.len() > 1 && i.len() == v.len() && o.len() == v.len()).then_some((v, i, o))
    };
    let found: Vec<(usize, (Side, Side, Side))> = list.iter().enumerate().filter_map(|(n, m)| Some((n, read(m)?))).collect();
    if found.len() < 2 {
        return;
    }
    let turn = |v: &Side| (0..v.len()).map(|k| v[k][0] * v[(k + 1) % v.len()][1] - v[(k + 1) % v.len()][0] * v[k][1]).sum::<f64>();
    let way = turn(&found[0].1.0).signum();
    let (mut v, mut i, mut o): (Side, Side, Side) = (vec![], vec![], vec![]);
    let none = [0.0, 0.0];
    for (_, (sv, si, so)) in &found {
        let (mut sv, mut si, mut so) = (sv.clone(), si.clone(), so.clone());
        if turn(&sv).signum() != way {
            sv.reverse();
            si.reverse();
            so.reverse();
            std::mem::swap(&mut si, &mut so);
        }
        v.push(sv[0]);
        i.push(none);
        o.push(so[0]);
        for k in 1..sv.len() {
            v.push(sv[k]);
            i.push(si[k]);
            o.push(so[k]);
        }
        v.push(sv[0]);
        i.push(si[0]);
        o.push(none);
    }
    for (_, (sv, _, _)) in found.iter().rev().skip(1) {
        v.push(sv[0]);
        i.push(none);
        o.push(none);
    }
    let keep = found[0].0;
    list[keep]["pt"]["k"] = serde_json::json!({"c": true, "v": v, "i": i, "o": o});
    let gone: Vec<usize> = found.iter().skip(1).map(|f| f.0).collect();
    let mut n = 0;
    list.retain(|_| {
        n += 1;
        !gone.contains(&(n - 1))
    });
}

fn masks(list: &mut [Value]) {
    for m in list.iter_mut().filter_map(Value::as_object_mut) {
        let cut = (m.get("mode").and_then(Value::as_str) == Some("s")) != (m.get("inv").and_then(Value::as_bool) == Some(true));
        if m.get("mode").and_then(Value::as_str) != Some("n") {
            m.insert("mode".into(), "a".into());
        }
        m.insert("inv".into(), false.into());
        if !cut {
            continue;
        }
        let Some(k) = m.get_mut("pt").and_then(|p| p.get_mut("k")) else { continue };
        match k {
            Value::Array(keys) => keys.iter_mut().for_each(|key| ["s", "e"].iter().for_each(|side| {
                if let Some(Value::Array(shapes)) = key.get_mut(*side) {
                    shapes.iter_mut().for_each(hole);
                }
            })),
            shape => hole(shape),
        }
    }
}

pub type Ink<'a> = &'a mut dyn FnMut(&str, bool, f64) -> (vello_cpu::kurbo::BezPath, f64);

fn outline(path: &vello_cpu::kurbo::BezPath) -> Vec<Value> {
    use vello_cpu::kurbo::{PathEl, Point};
    let mut all: Vec<Vec<(Point, Point, Point)>> = vec![];
    for el in path.elements() {
        let last = all.last().and_then(|c| c.last()).map(|p| p.0);
        match (*el, last) {
            (PathEl::MoveTo(p), _) => all.push(vec![(p, p, p)]),
            (PathEl::LineTo(p), Some(_)) => all.last_mut().unwrap().push((p, p, p)),
            (PathEl::QuadTo(c, p), Some(from)) => {
                let now = all.last_mut().unwrap();
                now.last_mut().unwrap().2 = from + (c - from) * (2.0 / 3.0);
                now.push((p, p + (c - p) * (2.0 / 3.0), p));
            }
            (PathEl::CurveTo(a, b, p), Some(_)) => {
                let now = all.last_mut().unwrap();
                now.last_mut().unwrap().2 = a;
                now.push((p, b, p));
            }
            _ => {}
        }
    }
    all.into_iter()
        .filter(|c| c.len() > 2)
        .map(|mut c| {
            let (first, last) = (c[0], c[c.len() - 1]);
            if (first.0 - last.0).hypot() < 1e-6 {
                c[0].1 = last.1;
                c.pop();
            }
            let side = |f: fn(&(Point, Point, Point)) -> [f64; 2]| c.iter().map(f).collect::<Vec<_>>();
            serde_json::json!({"ty": "sh", "ks": {"a": 0, "k": {"c": true, "v": side(|p| [p.0.x, p.0.y]), "i": side(|p| [p.1.x - p.0.x, p.1.y - p.0.y]), "o": side(|p| [p.2.x - p.0.x, p.2.y - p.0.y])}}})
        })
        .collect()
}

fn written(layer: &mut serde_json::Map<String, Value>, bold: &HashMap<String, bool>, ink: Ink) -> Result<(), &'static str> {
    let t = layer.remove("t").unwrap_or(Value::Null);
    if t["a"].as_array().is_some_and(|a| !a.is_empty()) || t["p"].as_object().is_some_and(|p| !p.is_empty()) {
        return Err("it moves text letter by letter or along a path. Turn that text into shapes in After Effects, or write it in the film");
    }
    let keys = t["d"]["k"].as_array().cloned().unwrap_or_default();
    if keys.len() != 1 {
        return Err("its text changes while it plays. Turn the text into shapes in After Effects, or write it in the film");
    }
    let d = &keys[0]["s"];
    let size = d["s"].as_f64().unwrap_or(40.0).clamp(1.0, 4000.0);
    let lead = d["lh"].as_f64().filter(|v| *v > 0.0).unwrap_or(size * 1.2);
    let heavy = d["f"].as_str().is_some_and(|f| bold.get(f).copied().unwrap_or_else(|| word(f)));
    let track = d["tr"].as_f64().unwrap_or(0.0) / 1000.0;
    let side = match d["j"].as_u64() {
        Some(1) => 1.0,
        Some(2) => 0.5,
        _ => 0.0,
    };
    let pair = |v: &Value| Some((v.get(0)?.as_f64()?, v.get(1)?.as_f64()?));
    let room = pair(&d["sz"]).zip(pair(&d["ps"]));
    let text = d["t"].as_str().unwrap_or("").replace("\r\n", "\n").replace(['\r', '\u{3}'], "\n");
    if text.len() > 2000 {
        return Err("it has too much text");
    }
    let k = size / 100.0;
    let mut lines: Vec<String> = vec![];
    for line in text.split('\n') {
        let Some(((w, _), _)) = room else {
            lines.push(line.into());
            continue;
        };
        let mut now = String::new();
        for part in line.split(' ') {
            let longer = if now.is_empty() { part.to_string() } else { format!("{now} {part}") };
            if !now.is_empty() && ink(&longer, heavy, track).1 * k > w {
                lines.push(std::mem::replace(&mut now, part.into()));
            } else {
                now = longer;
            }
        }
        lines.push(now);
    }
    let mut shapes = vec![];
    for (n, line) in lines.iter().enumerate() {
        let (path, width) = ink(line, heavy, track);
        let x = match room {
            Some(((w, _), (x, _))) => x + (w - width * k) * side,
            None => -width * k * side,
        };
        let y = n as f64 * lead + d["ls"].as_f64().map_or(0.0, |v| -v) + room.map_or(0.0, |(_, (_, y))| y + size * 0.74 + (lead - size * 1.2).max(0.0) / 2.0);
        shapes.extend(outline(&(vello_cpu::kurbo::Affine::translate((x, y)) * vello_cpu::kurbo::Affine::scale(k) * path)));
    }
    let tone = |v: &Value| -> Option<Value> {
        let c: Vec<f64> = v.as_array()?.iter().filter_map(Value::as_f64).collect();
        (c.len() >= 3).then(|| serde_json::json!([c[0], c[1], c[2], 1.0]))
    };
    if let (Some(c), Some(w)) = (tone(&d["sc"]), d["sw"].as_f64().filter(|w| *w > 0.0)) {
        let pen = serde_json::json!({"ty": "st", "c": {"a": 0, "k": c}, "o": {"a": 0, "k": 100}, "w": {"a": 0, "k": w}, "lc": 2, "lj": 2});
        shapes.push(pen);
    }
    if let Some(c) = tone(&d["fc"]) {
        let at = if d["of"].as_bool() == Some(false) && shapes.last().is_some_and(|l| l["ty"] == "st") { shapes.len() - 1 } else { shapes.len() };
        shapes.insert(at, serde_json::json!({"ty": "fl", "c": {"a": 0, "k": c}, "o": {"a": 0, "k": 100}, "r": 1}));
    }
    shapes.push(serde_json::json!({"ty": "tr", "p": {"a": 0, "k": [0, 0]}, "a": {"a": 0, "k": [0, 0]}, "s": {"a": 0, "k": [100, 100]}, "r": {"a": 0, "k": 0}, "o": {"a": 0, "k": 100}}));
    layer.insert("ty".into(), 4.into());
    layer.insert("shapes".into(), serde_json::json!([{"ty": "gr", "it": shapes}]));
    Ok(())
}

fn word(name: &str) -> bool {
    let n = name.to_lowercase();
    ["bold", "black", "heavy", "semi", "extra"].iter().any(|w| n.contains(w)) && !n.contains("extralight") && !n.contains("extra light")
}

fn words(v: &mut Value, ink: Ink) -> Result<(), &'static str> {
    let bold: HashMap<String, bool> = v["fonts"]["list"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f["fName"].as_str()?.to_string(), word(f["fStyle"].as_str().unwrap_or("")) || f["fWeight"].as_str().and_then(|w| w.parse::<f64>().ok()).or(f["fWeight"].as_f64()).is_some_and(|w| w >= 600.0))))
        .collect();
    let mut sets: Vec<&mut Value> = vec![];
    let Some(top) = v.as_object_mut() else { return Ok(()) };
    for (name, part) in top.iter_mut() {
        match name.as_str() {
            "layers" => sets.push(part),
            "assets" => sets.extend(part.as_array_mut().into_iter().flatten().filter_map(|a| a.get_mut("layers"))),
            _ => {}
        }
    }
    for layer in sets.into_iter().filter_map(Value::as_array_mut).flatten().filter_map(Value::as_object_mut) {
        if layer.get("ty").and_then(Value::as_u64) == Some(5) {
            written(layer, &bold, ink)?;
        }
    }
    Ok(())
}

fn faded(m: &mut serde_json::Map<String, Value>) {
    let count = m.get("g").and_then(|g| g["p"].as_u64()).unwrap_or(0) as usize;
    let Some(colors) = m.get("g").and_then(|g| g["k"]["k"].as_array()).filter(|k| k.iter().all(Value::is_number) && k.len() >= count * 4 && count > 0).cloned() else { return };
    let with = |o: f64| -> Value {
        let o = (o / 100.0).clamp(0.0, 1.0);
        let mut all = colors.clone();
        if all.len() < count * 4 + 4 {
            all.truncate(count * 4);
            all.extend([0.0, 1.0, 1.0, 1.0].map(Value::from));
        }
        for a in all[count * 4..].iter_mut().skip(1).step_by(2) {
            *a = (a.as_f64().unwrap_or(1.0) * o).into();
        }
        all.into()
    };
    let o = m.get("o").map_or(Value::Null, |o| o["k"].clone());
    let made = match &o {
        Value::Number(n) if n.as_f64().is_some_and(|n| n < 100.0) => serde_json::json!({"a": 0, "k": with(n.as_f64().unwrap_or(100.0))}),
        Value::Array(keys) if keys.first().is_some_and(Value::is_object) => {
            let mut last = 100.0;
            let keys: Vec<Value> = keys
                .iter()
                .map(|k| {
                    let mut k = k.clone();
                    let first = |v: &Value| v.get(0).and_then(Value::as_f64).or(v.as_f64());
                    let now = first(&k["s"]).unwrap_or(last);
                    last = first(&k["e"]).unwrap_or(now);
                    if let Some(e) = first(&k["e"]) {
                        k["e"] = with(e);
                    }
                    k["s"] = with(now);
                    k
                })
                .collect();
            serde_json::json!({"a": 1, "k": keys})
        }
        _ => return,
    };
    if let Some(g) = m.get_mut("g").and_then(Value::as_object_mut) {
        g.insert("k".into(), made);
    }
    m.insert("o".into(), serde_json::json!({"a": 0, "k": 100}));
}

fn rounded(shape: &Value, by: f64) -> Option<Value> {
    let pairs = |k: &str| -> Option<Vec<[f64; 2]>> { shape[k].as_array()?.iter().map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect() };
    let (v, i, o) = (pairs("v")?, pairs("i")?, pairs("o")?);
    let (n, shut) = (v.len(), shape["c"].as_bool().unwrap_or(true));
    if n < 2 || i.len() != n || o.len() != n {
        return None;
    }
    let (mut nv, mut ni, mut no) = (vec![], vec![], vec![]);
    for k in 0..n {
        let sharp = i[k] == [0.0, 0.0] && o[k] == [0.0, 0.0];
        if !sharp || (!shut && (k == 0 || k == n - 1)) {
            nv.push(v[k]);
            ni.push(i[k]);
            no.push(o[k]);
            continue;
        }
        let toward = |other: [f64; 2]| {
            let d = (other[0] - v[k][0]).hypot(other[1] - v[k][1]);
            let f = if d > 0.0 { (d / 2.0).min(by) / d } else { 0.0 };
            [v[k][0] + (other[0] - v[k][0]) * f, v[k][1] + (other[1] - v[k][1]) * f]
        };
        let (a, b) = (toward(v[(k + n - 1) % n]), toward(v[(k + 1) % n]));
        let pull = |p: [f64; 2]| [(v[k][0] - p[0]) * 0.5519, (v[k][1] - p[1]) * 0.5519];
        nv.extend([a, b]);
        ni.extend([[0.0, 0.0], pull(b)]);
        no.extend([pull(a), [0.0, 0.0]]);
    }
    Some(serde_json::json!({"c": shut, "v": nv, "i": ni, "o": no}))
}

fn soften(item: &mut Value, by: &Value) {
    let Some(m) = item.as_object_mut() else { return };
    match m.get("ty").and_then(Value::as_str) {
        Some("gr") => {
            if let Some(Value::Array(inner)) = m.get_mut("it") {
                inner.iter_mut().for_each(|x| soften(x, by));
            }
        }
        Some("rc") => {
            if m.get("r").is_none_or(|r| r["k"].as_f64() == Some(0.0)) {
                m.insert("r".into(), by.clone());
            }
        }
        Some("sr") | Some("sh") => {
            if let Some(made) = star(m, true) {
                *m = made;
            }
            let Some(r) = by["k"].as_f64() else { return };
            if let Some(made) = m.get("ks").map(|k| &k["k"]).filter(|k| k.is_object()).and_then(|k| rounded(k, r)) {
                m.insert("ks".into(), serde_json::json!({"a": 0, "k": made}));
            }
        }
        _ => {}
    }
}

fn star(m: &serde_json::Map<String, Value>, always: bool) -> Option<serde_json::Map<String, Value>> {
    if m.get("ty").and_then(Value::as_str) != Some("sr") {
        return None;
    }
    let one = |k: &str| m.get(k).map_or(Some(0.0), |v| v["k"].as_f64());
    let at = &m.get("p")?["k"];
    let (px, py) = (at.get(0)?.as_f64()?, at.get(1)?.as_f64()?);
    let (points, turn, far, round, near, soft) = (one("pt")?.floor(), one("r")?, one("or")?, one("os")? / 100.0, one("ir")?, one("is")? / 100.0);
    let pointed = m.get("sy").and_then(Value::as_u64) != Some(2);
    if !(3.0..=100.0).contains(&points) || (!always && round == 0.0 && (!pointed || soft == 0.0)) {
        return None;
    }
    let n = points as usize * if pointed { 2 } else { 1 };
    let dir = if m.get("d").and_then(Value::as_f64) == Some(3.0) { -1.0 } else { 1.0 };
    let step = std::f64::consts::TAU / n as f64;
    let (mut v, mut i, mut o) = (vec![], vec![], vec![]);
    for k in 0..n {
        let long = !pointed || k % 2 == 0;
        let (rad, round) = if long { (far, round) } else { (near, soft) };
        let reach = std::f64::consts::TAU * rad / (n as f64 * if pointed { 2.0 } else { 4.0 }) * round * dir;
        let a = -std::f64::consts::FRAC_PI_2 + turn.to_radians() + step * k as f64 * dir;
        let (x, y) = (rad * a.cos(), rad * a.sin());
        let len = x.hypot(y);
        let (ox, oy) = if len == 0.0 { (0.0, 0.0) } else { (y / len, -x / len) };
        v.push([x + px, y + py]);
        o.push([-ox * reach, -oy * reach]);
        i.push([ox * reach, oy * reach]);
    }
    serde_json::json!({"ty": "sh", "nm": "star", "ks": {"a": 0, "k": {"c": true, "v": v, "i": i, "o": o}}}).as_object().cloned()
}

fn whole(m: &mut serde_json::Map<String, Value>, flat: bool) {
    let rest = |n: f64| if flat { serde_json::json!({"a": 0, "k": [n, n]}) } else { serde_json::json!({"a": 0, "k": [n, n, n]}) };
    for (k, v) in [("o", serde_json::json!({"a": 0, "k": 100})), ("r", serde_json::json!({"a": 0, "k": 0})), ("p", rest(0.0)), ("a", rest(0.0)), ("s", rest(100.0))] {
        if !m.contains_key(k) && !(k == "r" && m.contains_key("rz")) {
            m.insert(k.into(), v);
        }
    }
}

fn family(v: &mut Value) {
    match v {
        Value::Object(m) => m.values_mut().for_each(family),
        Value::Array(a) => {
            let known: Vec<i64> = a.iter().filter(|l| l.get("ks").is_some()).filter_map(|l| l.get("ind")?.as_i64()).collect();
            for l in a.iter_mut().filter_map(Value::as_object_mut).filter(|l| l.contains_key("ks")) {
                if l.get("parent").is_some_and(|p| p.as_i64().is_none_or(|p| !known.contains(&p))) {
                    l.remove("parent");
                }
            }
            a.iter_mut().for_each(family);
        }
        _ => {}
    }
}

fn modern(v: &mut Value) {
    if let Some(made) = v.as_object().and_then(ring) {
        *v = made;
    }
    match v {
        Value::Object(m) => {
            if m.get("ty").is_some_and(Value::is_u64) && m.get("ks").is_some_and(Value::is_object) {
                for (k, n) in [("st", 0.0), ("ip", 0.0), ("op", 1.0e6)] {
                    if !m.contains_key(k) {
                        m.insert(k.into(), n.into());
                    }
                }
                let null = m.get("ty").and_then(Value::as_u64) == Some(3);
                if let Some(Value::Object(ks)) = m.get_mut("ks") {
                    if null {
                        ks.insert("o".into(), serde_json::json!({"a": 0, "k": 100}));
                    }
                    whole(ks, false);
                }
            }
            if m.contains_key("k") && !m.contains_key("a") && !m.contains_key("ty") && !m.contains_key("p") {
                let moves = m["k"].as_array().is_some_and(|k| k.first().is_some_and(|f| f.get("t").is_some()));
                m.insert("a".into(), (moves as u8).into());
            }
            if let (Some("sh"), Some(shut)) = (m.get("ty").and_then(Value::as_str), m.get("closed").and_then(Value::as_bool)) {
                let close = |v: &mut Value| {
                    if let Some(o) = v.as_object_mut().filter(|o| o.contains_key("v") && !o.contains_key("c")) {
                        o.insert("c".into(), shut.into());
                    }
                };
                match m.get_mut("ks").and_then(|k| k.get_mut("k")) {
                    Some(Value::Array(keys)) => keys.iter_mut().for_each(|k| {
                        for side in ["s", "e"] {
                            match k.get_mut(side) {
                                Some(Value::Array(l)) => l.iter_mut().for_each(close),
                                Some(one) => close(one),
                                None => {}
                            }
                        }
                    }),
                    Some(one) => close(one),
                    None => {}
                }
            }
            if m.get("ty").and_then(Value::as_str) == Some("tr") {
                whole(m, true);
            }
            if matches!(m.get("ty").and_then(Value::as_str), Some("fl" | "st")) {
                let tone = |v: &mut Value| {
                    let Some(list) = v.as_array_mut().filter(|l| l.len() >= 3 && l.iter().all(Value::is_number)) else { return };
                    let big = |n: &Value| n.as_f64().is_some_and(|n| n > 1.0);
                    if list[..3].iter().any(big) {
                        list.iter_mut().for_each(|n| *n = (n.as_f64().unwrap_or(0.0) / 255.0).into());
                    } else if list.get(3).is_some_and(big) {
                        list[3] = (list[3].as_f64().unwrap_or(255.0) / 255.0).min(1.0).into();
                    }
                };
                match m.get_mut("c").and_then(|c| c.get_mut("k")) {
                    Some(Value::Array(keys)) if keys.first().is_some_and(Value::is_object) => keys.iter_mut().for_each(|k| {
                        for side in ["s", "e"] {
                            if let Some(v) = k.get_mut(side) {
                                tone(v);
                            }
                        }
                    }),
                    Some(one) => tone(one),
                    None => {}
                }
            }
            if matches!(m.get("ty").and_then(Value::as_str), Some("fl" | "st" | "gf" | "gs")) && !m.contains_key("o") {
                m.insert("o".into(), serde_json::json!({"a": 0, "k": 100}));
            }
            match m.get("bm").and_then(Value::as_u64) {
                Some(16) => drop(m.insert("bm".into(), 2.into())),
                Some(17) => drop(m.insert("bm".into(), 8.into())),
                _ => {}
            }
            if m.get("ty").is_some_and(Value::is_u64) && m.contains_key("ks") {
                let name = m.get("nm").and_then(Value::as_str).unwrap_or("").replace('\u{1}', "");
                let mode = m.get("bm").and_then(Value::as_u64).filter(|b| (1..=15).contains(b));
                m.insert("nm".into(), mode.map_or(name.clone(), |b| format!("{name}\u{1}{b}")).into());
            }
            if matches!(m.get("ty").and_then(Value::as_str), Some("gf" | "gs")) {
                faded(m);
            }
            if let Some(made) = star(m, false) {
                *m = made;
            }
            if m.contains_key("ks") && m.get("ty").and_then(Value::as_u64) == Some(1) && m.contains_key("sw") {
                plain(m);
            }
            if let Some(Value::Array(list)) = m.get_mut("masksProperties") {
                list.retain(|k| k["mode"].as_str() != Some("n"));
                joined(list);
                masks(list);
            }
            if let Some(Value::Array(keys)) = m.get_mut("k") {
                if keys.first().is_some_and(|k| k.get("t").is_some() && k.get("s").is_some()) {
                    let mut last = Value::Null;
                    for k in keys.iter_mut().filter_map(Value::as_object_mut) {
                        if !k.contains_key("s") && !last.is_null() {
                            k.insert("s".into(), last.clone());
                        }
                        last = k.get("e").or(k.get("s")).cloned().unwrap_or(Value::Null);
                    }
                }
            }
            m.values_mut().for_each(modern);
        }
        Value::Array(a) => {
            a.retain(|x| x.get("hd").and_then(Value::as_bool) != Some(true) || x.get("td").is_some());
            if let Some(at) = a.iter().position(|x| x.get("ty").and_then(Value::as_str) == Some("rd")) {
                let by = a.remove(at)["r"].clone();
                if by["k"].as_f64().is_none_or(|r| r > 0.0) {
                    a.iter_mut().take(at).for_each(|x| soften(x, &by));
                }
            }
            a.iter_mut().for_each(modern)
        }
        _ => {}
    }
}

pub fn open(file: &Path, ink: Ink) -> Result<(Arc<Composition>, Pics), String> {
    let data = std::fs::read(file).map_err(|e| e.to_string())?;
    if data.len() > 8_000_000 {
        return Err("it is bigger than 8 MB".into());
    }
    let mut held = HashMap::new();
    let data = if data.starts_with(b"PK") { packed(data, &mut held)? } else { data };
    let mut v: Value = serde_json::from_slice(&data).map_err(|_| "it is not a Lottie file. It takes a Lottie .json or a .lottie file")?;
    if let Some(m) = trouble(&v) {
        return Err(m.into());
    }
    words(&mut v, ink)?;
    let mut pics = HashMap::new();
    for a in v["assets"].as_array().into_iter().flatten() {
        let (Some(id), Some(p)) = (a["id"].as_str(), a["p"].as_str()) else { continue };
        let bytes = match p.strip_prefix("data:").and_then(|d| d.split_once(";base64,")) {
            Some((_, code)) => base64(code),
            None => held.remove(p),
        };
        let made = bytes.as_deref().and_then(crate::film::pixels).ok_or("it uses a picture that is not inside the file. Save the Lottie with its pictures embedded, or as a .lottie file")?;
        pics.insert(id.to_string(), made);
    }
    modern(&mut v);
    family(&mut v);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let read = std::panic::catch_unwind(move || Composition::from_json(v));
    std::panic::set_hook(hook);
    let c = read.map_err(|_| "it uses something that is not known here".to_string())?.map_err(|e| format!("it can't be read: {e}"))?;
    if c.width == 0 || c.height == 0 || c.frame_rate <= 0.0 || c.frames.end <= c.frames.start {
        return Err("it has no size or no length".into());
    }
    c.evaluate(c.frames.start).map_err(|_| "its layers depend on each other in a circle")?;
    Ok((Arc::new(c), Arc::new(pics)))
}

fn base64(code: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(code.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0);
    for c in code.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        held = held << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn packed(data: Vec<u8>, pics: &mut HashMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let bad = || "the .lottie file can't be opened".to_string();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|_| bad())?;
    let names: Vec<String> = (0..zip.len()).filter_map(|i| zip.by_index(i).ok().map(|f| f.name().to_string())).collect();
    let name = names.iter().filter(|n| (n.starts_with("animations/") || n.starts_with("a/")) && n.ends_with(".json")).min().ok_or("the .lottie file holds no animation")?;
    let mut read = |n: &str| -> Result<Vec<u8>, String> {
        let mut out = vec![];
        zip.by_name(n).map_err(|_| bad())?.take(8_000_001).read_to_end(&mut out).map_err(|_| bad())?;
        if out.len() > 8_000_000 {
            return Err("it is bigger than 8 MB".into());
        }
        Ok(out)
    };
    for n in names.iter().filter(|n| n.starts_with("images/") || n.starts_with("i/")) {
        if let Some(short) = n.rsplit('/').next().filter(|s| !s.is_empty()) {
            pics.insert(short.to_string(), read(n)?);
        }
    }
    read(name)
}

impl Lottie {
    pub fn ops(&self, t: f64, place: Affine, alpha: f32, out: &mut Vec<Op>) {
        let c = &self.made;
        let long = c.frames.end - c.frames.start;
        let at = (t - self.start).max(0.0) * self.speed * c.frame_rate;
        let at = if self.repeat { at % long } else { at.min(long - 0.01) };
        let area = Rect::new(0.0, 0.0, c.width as f64, c.height as f64);
        out.push(Op::Clip(area.to_path(0.1), place));
        if alpha < 0.999 {
            out.push(Op::Layer(alpha));
        }
        let _ = Renderer::new().try_append(c, c.frames.start + at, place, 1.0, &mut Sink(out, &self.pics, vec![]));
        if alpha < 0.999 {
            out.push(Op::Pop);
        }
        out.push(Op::Pop);
    }
}
