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

struct Sink<'a>(&'a mut Vec<Op>, &'a Pics);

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
            if m.contains_key("ks") && m.get("ty").and_then(Value::as_u64) == Some(5) {
                return Some("it has text layers. Turn the text into shapes in After Effects, or write the text in the film");
            }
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

fn modern(v: &mut Value) {
    if let Some(made) = v.as_object().and_then(ring) {
        *v = made;
    }
    match v {
        Value::Object(m) => {
            if m.contains_key("ks") && m.get("ty").and_then(Value::as_u64) == Some(1) && m.contains_key("sw") {
                plain(m);
            }
            if let Some(Value::Array(list)) = m.get_mut("masksProperties") {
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
        Value::Array(a) => a.iter_mut().for_each(modern),
        _ => {}
    }
}

pub fn open(file: &Path) -> Result<(Arc<Composition>, Pics), String> {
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
    let c = Composition::from_json(v).map_err(|e| format!("it can't be read: {e}"))?;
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
        let _ = Renderer::new().try_append(c, c.frames.start + at, place, 1.0, &mut Sink(out, &self.pics));
        if alpha < 0.999 {
            out.push(Op::Pop);
        }
        out.push(Op::Pop);
    }
}
