use crate::model::MAKER;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BinaryHeap, HashMap};

type V3 = [f32; 3];
type M4 = [[f32; 4]; 4];

const ONE: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

pub struct Wish<'a> {
    pub credit: &'a str,
    pub most: usize,
    pub turn: f32,
}

pub struct Made {
    pub glb: Vec<u8>,
    pub triangles: usize,
}

struct File<'a> {
    doc: Value,
    bin: &'a [u8],
}

fn whole(v: &Value) -> Option<usize> {
    v.as_u64().map(|n| n as usize)
}

fn floats<const N: usize>(v: &Value, usual: [f32; N]) -> [f32; N] {
    let mut out = usual;
    if let Some(a) = v.as_array() {
        for (o, x) in out.iter_mut().zip(a) {
            *o = x.as_f64().unwrap_or(0.0) as f32;
        }
    }
    out
}

fn varint(data: &[u8], at: &mut usize) -> Option<u32> {
    let (mut v, mut shift) = (0u32, 0);
    loop {
        let b = *data.get(*at)?;
        *at += 1;
        v |= ((b & 127) as u32).checked_shl(shift)?;
        shift += 7;
        if b < 128 {
            return Some(v);
        }
    }
}

fn signed(v: u32) -> u32 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

fn vertices(data: &[u8], count: usize, stride: usize) -> Option<Vec<u8>> {
    if *data.first()? != 0xa0 || stride == 0 || stride > 256 {
        return None;
    }
    let mut last = data.get(data.len().checked_sub(stride)?..)?.to_vec();
    let mut out = vec![0u8; count * stride];
    let block = ((8192 / stride) & !15).min(256);
    let (mut at, mut from) = (1, 0);
    while from < count {
        let n = block.min(count - from);
        let groups = n.div_ceil(16);
        for k in 0..stride {
            let heads = data.get(at..at + groups.div_ceil(4))?;
            at += heads.len();
            let mut prev = last[k];
            for g in 0..groups {
                let mut deltas = [0u8; 16];
                let bits = (heads[g / 4] >> ((g % 4) * 2)) & 3;
                match bits {
                    0 => {}
                    3 => {
                        deltas.copy_from_slice(data.get(at..at + 16)?);
                        at += 16;
                    }
                    _ => {
                        let wide = if bits == 1 { 2 } else { 4 };
                        let each = 8 / wide;
                        let full = (1u8 << wide) - 1;
                        let packed = data.get(at..at + 16 / each)?;
                        at += packed.len();
                        for (i, d) in deltas.iter_mut().enumerate() {
                            let v = (packed[i / each] >> (8 - wide * (i % each + 1))) & full;
                            *d = if v == full {
                                at += 1;
                                *data.get(at - 1)?
                            } else {
                                v
                            };
                        }
                    }
                }
                for (i, d) in deltas.iter().enumerate().take(n - g * 16) {
                    prev = prev.wrapping_add((d >> 1) ^ (d & 1).wrapping_neg());
                    out[(from + g * 16 + i) * stride + k] = prev;
                }
            }
            last[k] = prev;
        }
        from += n;
    }
    Some(out)
}

#[derive(Default)]
struct Recent {
    edges: [[u32; 2]; 16],
    points: [u32; 16],
    e: usize,
    p: usize,
}

impl Recent {
    fn edge(&mut self, a: u32, b: u32) {
        self.edges[self.e & 15] = [a, b];
        self.e = self.e.wrapping_add(1);
    }
    fn point(&mut self, v: u32, new: bool) {
        self.points[self.p & 15] = v;
        self.p = self.p.wrapping_add(new as usize);
    }
    fn back(&self, k: usize) -> u32 {
        self.points[self.p.wrapping_sub(k) & 15]
    }
}

fn triangles(data: &[u8], count: usize) -> Option<Vec<u32>> {
    let version = match *data.first()? {
        0xe0 => 0,
        0xe1 => 1,
        _ => return None,
    };
    let near = if version == 1 { 13 } else { 15 };
    let codes = data.get(1..1 + count / 3)?;
    let table = data.get(data.len().checked_sub(16)?..)?;
    let mut at = 1 + codes.len();
    let (mut r, mut next, mut last) = (Recent::default(), 0u32, 0u32);
    let mut out = Vec::with_capacity(count);
    let fresh = |next: &mut u32| {
        *next = next.wrapping_add(1);
        next.wrapping_sub(1)
    };
    for &code in codes {
        if code < 0xf0 {
            let [a, b] = r.edges[r.e.wrapping_sub(1 + (code >> 4) as usize) & 15];
            let k = (code & 15) as usize;
            let c = if k == 0 {
                let c = fresh(&mut next);
                r.point(c, true);
                c
            } else if k < near {
                r.back(k + 1)
            } else {
                last = match k {
                    13 => last.wrapping_sub(1),
                    14 => last.wrapping_add(1),
                    _ => last.wrapping_add(signed(varint(data, &mut at)?)),
                };
                r.point(last, true);
                last
            };
            out.extend([a, b, c]);
            r.edge(c, b);
            r.edge(a, c);
            continue;
        }
        let packed = code < 0xfe;
        let aux = if packed {
            table[(code & 15) as usize]
        } else {
            at += 1;
            *data.get(at - 1)?
        };
        let ks = [if code == 0xff { 15 } else { 0 }, (aux >> 4) as usize, (aux & 15) as usize];
        if !packed && aux == 0 {
            next = 0;
        }
        let mut t = [0u32; 3];
        for (v, k) in t.iter_mut().zip(ks) {
            if k == 0 {
                *v = fresh(&mut next);
            } else if packed || k < 15 {
                *v = r.back(k);
            }
        }
        if !packed {
            for (v, k) in t.iter_mut().zip(ks) {
                if k == 15 {
                    last = last.wrapping_add(signed(varint(data, &mut at)?));
                    *v = last;
                }
            }
        }
        for (v, k) in t.iter().zip(ks) {
            r.point(*v, k == 0 || (!packed && k == 15));
        }
        let [a, b, c] = t;
        out.extend(t);
        r.edge(b, a);
        r.edge(c, b);
        r.edge(a, c);
    }
    Some(out)
}

fn sequence(data: &[u8], count: usize) -> Option<Vec<u32>> {
    if data.first()? & 0xf0 != 0xd0 {
        return None;
    }
    let (mut at, mut last) = (1, [0u32; 2]);
    (0..count)
        .map(|_| {
            let v = varint(data, &mut at)?;
            let k = (v & 1) as usize;
            last[k] = last[k].wrapping_add(signed(v >> 1));
            Some(last[k])
        })
        .collect()
}

fn unfilter(data: &mut [u8], stride: usize, how: &str) -> Option<()> {
    match how {
        "NONE" => {}
        "OCTAHEDRAL" => {
            for e in data.chunks_exact_mut(stride) {
                let wide = stride == 8;
                let get = |e: &[u8], i: usize| if wide { i16::from_le_bytes([e[i * 2], e[i * 2 + 1]]) as f32 } else { e[i] as i8 as f32 };
                let (mut x, mut y, one) = (get(e, 0), get(e, 1), get(e, 2));
                let z = one - x.abs() - y.abs();
                let t = z.min(0.0);
                x += if x >= 0.0 { t } else { -t };
                y += if y >= 0.0 { t } else { -t };
                let s = if wide { 32767.0 } else { 127.0 } / (x * x + y * y + z * z).sqrt().max(1e-9);
                for (i, v) in [x, y, z].into_iter().enumerate() {
                    let v = (v * s).round();
                    if wide {
                        e[i * 2..i * 2 + 2].copy_from_slice(&(v as i16).to_le_bytes());
                    } else {
                        e[i] = v as i8 as u8;
                    }
                }
            }
        }
        "EXPONENTIAL" => {
            for c in data.chunks_exact_mut(4) {
                let v = i32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                c.copy_from_slice(&(((v << 8) >> 8) as f32 * 2f32.powi(v >> 24)).to_le_bytes());
            }
        }
        _ => return None,
    }
    Some(())
}

impl<'a> File<'a> {
    fn open(b: &'a [u8]) -> Result<File<'a>, String> {
        let word = |i: usize| b.get(i..i + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize);
        if b.get(..4) != Some(b"glTF") {
            return Err("it is not a .glb file".into());
        }
        let n = word(12).ok_or("it is cut off")?;
        let doc = serde_json::from_slice(b.get(20..20 + n).ok_or("it is cut off")?).map_err(|e| e.to_string())?;
        let bin = word(20 + n).and_then(|m| b.get(28 + n..28 + n + m)).unwrap_or(&[]);
        Ok(File { doc, bin })
    }

    fn view(&self, i: usize) -> Option<(Cow<'a, [u8]>, usize)> {
        let v = &self.doc["bufferViews"][i];
        let packed = ["EXT_meshopt_compression", "KHR_meshopt_compression"].iter().map(|k| &v["extensions"][k]).find(|e| e.is_object());
        let Some(p) = packed else {
            let from = whole(&v["byteOffset"]).unwrap_or(0);
            return Some((Cow::Borrowed(self.bin.get(from..from + whole(&v["byteLength"])?)?), whole(&v["byteStride"]).unwrap_or(0)));
        };
        let from = whole(&p["byteOffset"]).unwrap_or(0);
        let data = self.bin.get(from..from + whole(&p["byteLength"])?)?;
        let (count, stride) = (whole(&p["count"])?, whole(&p["byteStride"])?);
        if count.checked_mul(stride)? > 1 << 30 {
            return None;
        }
        let wide = |ix: Vec<u32>| ix.iter().flat_map(|v| v.to_le_bytes()[..stride.min(4)].to_vec()).collect::<Vec<u8>>();
        let out = match p["mode"].as_str()? {
            "ATTRIBUTES" => {
                let mut o = vertices(data, count, stride)?;
                unfilter(&mut o, stride, p["filter"].as_str().unwrap_or("NONE"))?;
                o
            }
            "TRIANGLES" => wide(triangles(data, count)?),
            _ => wide(sequence(data, count)?),
        };
        Some((Cow::Owned(out), stride))
    }

    fn read(&self, i: usize) -> Option<(Vec<f32>, usize)> {
        let a = &self.doc["accessors"][i];
        let n = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => return None,
        };
        let count = whole(&a["count"])?;
        let kind = whole(&a["componentType"])?;
        let each = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let Some(vi) = whole(&a["bufferView"]) else { return Some((vec![0.0; count * n], n)) };
        let (data, stride) = self.view(vi)?;
        let stride = if stride == 0 { each * n } else { stride };
        let from = whole(&a["byteOffset"]).unwrap_or(0);
        let unit = a["normalized"].as_bool().unwrap_or(false);
        let mut out = Vec::with_capacity(count.min(1 << 26) * n);
        for k in 0..count {
            for c in 0..n {
                let o = from + k * stride + c * each;
                let b = data.get(o..o + each)?;
                out.push(match kind {
                    5120 if unit => (b[0] as i8 as f32 / 127.0).max(-1.0),
                    5120 => b[0] as i8 as f32,
                    5121 if unit => b[0] as f32 / 255.0,
                    5121 => b[0] as f32,
                    5122 if unit => (i16::from_le_bytes([b[0], b[1]]) as f32 / 32767.0).max(-1.0),
                    5122 => i16::from_le_bytes([b[0], b[1]]) as f32,
                    5123 if unit => u16::from_le_bytes([b[0], b[1]]) as f32 / 65535.0,
                    5123 => u16::from_le_bytes([b[0], b[1]]) as f32,
                    5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                    _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                });
            }
        }
        Some((out, n))
    }

    fn indices(&self, i: usize) -> Option<Vec<u32>> {
        let a = &self.doc["accessors"][i];
        let (data, _) = self.view(whole(&a["bufferView"])?)?;
        let each = match whole(&a["componentType"])? {
            5121 => 1,
            5123 => 2,
            _ => 4,
        };
        let from = whole(&a["byteOffset"]).unwrap_or(0);
        Some(data.get(from..from + whole(&a["count"])? * each)?.chunks_exact(each).map(|b| b.iter().rev().fold(0, |v, x| v << 8 | *x as u32)).collect())
    }

    fn picture(&self, t: &Value) -> Option<image::RgbaImage> {
        let tex = &self.doc["textures"][whole(&t["index"])?];
        let img = &self.doc["images"][whole(&tex["extensions"]["EXT_texture_webp"]["source"]).or(whole(&tex["source"]))?];
        let (b, _) = self.view(whole(&img["bufferView"])?)?;
        Some(image::load_from_memory(&b).ok()?.to_rgba8())
    }
}

fn mm(a: &M4, b: &M4) -> M4 {
    let mut o = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            o[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    o
}

fn local(n: &Value) -> M4 {
    if n["matrix"].is_array() {
        let m = floats::<16>(&n["matrix"], [0.0; 16]);
        return [0, 1, 2, 3].map(|c| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2], m[c * 4 + 3]]);
    }
    let (t, [x, y, z, w], s) = (floats(&n["translation"], [0.0; 3]), floats(&n["rotation"], [0.0, 0.0, 0.0, 1.0]), floats(&n["scale"], [1.0; 3]));
    [
        [(1.0 - 2.0 * (y * y + z * z)) * s[0], 2.0 * (x * y + z * w) * s[0], 2.0 * (x * z - y * w) * s[0], 0.0],
        [2.0 * (x * y - z * w) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], 2.0 * (y * z + x * w) * s[1], 0.0],
        [2.0 * (x * z + y * w) * s[2], 2.0 * (y * z - x * w) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 { a.map(|v| v / l) } else { [0.0, 1.0, 0.0] }
}

fn normal_matrix(m: &M4) -> [V3; 3] {
    let c = [0, 1, 2].map(|i| [m[i][0], m[i][1], m[i][2]]);
    let turned = dot(cross(c[0], c[1]), c[2]) < 0.0;
    [cross(c[1], c[2]), cross(c[2], c[0]), cross(c[0], c[1])].map(|v| if turned { v.map(|x| -x) } else { v })
}

struct Paint {
    color: [f32; 4],
    metal: f32,
    rough: f32,
    glow: bool,
    mask: Option<f32>,
    blend: bool,
    picture: Option<image::RgbaImage>,
    shift: [f32; 5],
    set: usize,
}

fn lin(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn even(p: &image::RgbaImage) -> Option<[f32; 4]> {
    let (mut lo, mut hi, mut sum) = ([255u8; 4], [0u8; 4], [0f64; 4]);
    for q in p.pixels() {
        for c in 0..4 {
            lo[c] = lo[c].min(q[c]);
            hi[c] = hi[c].max(q[c]);
            sum[c] += if c < 3 { lin(q[c] as f32 / 255.0) } else { q[c] as f32 / 255.0 } as f64;
        }
    }
    let n = (p.width() * p.height()) as f64;
    (0..4).all(|c| hi[c] - lo[c] <= 6).then(|| sum.map(|s| (s / n) as f32))
}

impl Paint {
    fn plain() -> Paint {
        Paint { color: [0.6, 0.6, 0.6, 1.0], metal: 0.0, rough: 0.6, glow: false, mask: None, blend: false, picture: None, shift: [0.0, 0.0, 0.0, 1.0, 1.0], set: 0 }
    }

    fn read(f: &File, m: &Value) -> Paint {
        let p = &m["pbrMetallicRoughness"];
        let num = |v: &Value, usual: f32| v.as_f64().map_or(usual, |x| x as f32);
        let mut out = Paint { color: floats(&p["baseColorFactor"], [1.0; 4]), metal: num(&p["metallicFactor"], 1.0), rough: num(&p["roughnessFactor"], 1.0), ..Paint::plain() };
        let base = &p["baseColorTexture"];
        if base.is_object() {
            let e = &base["extensions"]["KHR_texture_transform"];
            let (o, s) = (floats(&e["offset"], [0.0; 2]), floats(&e["scale"], [1.0; 2]));
            out.shift = [o[0], o[1], num(&e["rotation"], 0.0), s[0], s[1]];
            out.set = whole(&e["texCoord"]).or(whole(&base["texCoord"])).unwrap_or(0);
            out.picture = f.picture(base);
        }
        if let Some(t) = f.picture(&p["metallicRoughnessTexture"]) {
            let n = (t.width() * t.height()) as f64 * 255.0;
            let (g, b) = t.pixels().fold((0.0, 0.0), |s, q| (s.0 + q[1] as f64, s.1 + q[2] as f64));
            out.rough *= (g / n) as f32;
            out.metal *= (b / n) as f32;
        }
        if m["extensions"]["KHR_materials_unlit"].is_object() {
            (out.metal, out.rough) = (0.0, 0.7);
        }
        let glow = floats(&m["emissiveFactor"], [0.0; 3]);
        if m["emissiveTexture"].is_null() && glow.iter().cloned().fold(0.0, f32::max) > 0.5 {
            out.glow = true;
            out.color = [glow[0], glow[1], glow[2], 1.0];
            out.picture = None;
        }
        match m["alphaMode"].as_str() {
            Some("MASK") => out.mask = Some(num(&m["alphaCutoff"], 0.5)),
            Some("BLEND") => out.blend = true,
            _ => out.color[3] = 1.0,
        }
        let clear = num(&m["extensions"]["KHR_materials_transmission"]["transmissionFactor"], 0.0);
        if clear > 0.3 {
            out.blend = true;
            out.mask = None;
            out.color[3] = out.color[3].min(1.0 - 0.75 * clear);
            out.metal = 0.0;
        }
        if out.mask.is_none() && !out.blend
            && let Some(p) = &mut out.picture
        {
            p.pixels_mut().for_each(|q| q[3] = 255);
        }
        if let Some(c) = out.picture.as_ref().and_then(even) {
            (0..4).for_each(|i| out.color[i] *= c[i]);
            out.picture = None;
        }
        if out.blend && out.color[3] > 0.97 && out.picture.as_ref().is_none_or(|p| p.pixels().all(|q| q[3] > 247)) {
            out.blend = false;
            out.color[3] = 1.0;
            if let Some(p) = &mut out.picture {
                p.pixels_mut().for_each(|q| q[3] = 255);
            }
        }
        out
    }

    fn place(&self, uv: [f32; 2]) -> [f32; 2] {
        let [ox, oy, r, sx, sy] = self.shift;
        let (s, c) = r.sin_cos();
        let (x, y) = (uv[0] * sx, uv[1] * sy);
        [c * x + s * y + ox, c * y - s * x + oy]
    }

    fn json(&self, texture: Option<usize>) -> Value {
        let mut p = json!({"baseColorFactor": self.color, "metallicFactor": self.metal.clamp(0.0, 1.0), "roughnessFactor": self.rough.clamp(0.05, 1.0)});
        if let Some(t) = texture {
            p["baseColorTexture"] = json!({"index": t});
        }
        let mut m = json!({"pbrMetallicRoughness": p, "doubleSided": true});
        if let Some(c) = self.mask {
            m["alphaMode"] = json!("MASK");
            m["alphaCutoff"] = json!(c);
        } else if self.blend {
            m["alphaMode"] = json!("BLEND");
        }
        if self.glow {
            m["emissiveFactor"] = json!([self.color[0].min(1.0), self.color[1].min(1.0), self.color[2].min(1.0)]);
        }
        m
    }
}

fn bytes_of(p: &image::RgbaImage, large: u32) -> Result<(Vec<u8>, &'static str), String> {
    let big = p.width().max(p.height());
    let small = if big > large {
        let k = |v: u32| (v * large / big).max(1);
        image::imageops::resize(p, k(p.width()), k(p.height()), image::imageops::FilterType::Triangle)
    } else {
        p.clone()
    };
    let mut out = std::io::Cursor::new(vec![]);
    if small.pixels().any(|q| q[3] < 250) {
        small.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok((out.into_inner(), "image/png"))
    } else {
        let rgb = image::DynamicImage::ImageRgba8(small).to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&rgb).map_err(|e| e.to_string())?;
        Ok((out.into_inner(), "image/jpeg"))
    }
}

#[derive(Default)]
struct Soup {
    pos: Vec<V3>,
    nor: Vec<V3>,
    uv: Vec<[f32; 2]>,
    mat: Vec<u16>,
    tri: Vec<[u32; 3]>,
}

struct Out {
    bin: Vec<u8>,
    views: Vec<Value>,
}

impl Out {
    fn view(&mut self, b: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.views.push(json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": b.len()}));
        self.bin.extend_from_slice(b);
        self.views.len() - 1
    }
}

fn pack(mut doc: Value, out: Out, credit: &str) -> Vec<u8> {
    let mut bin = out.bin;
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    doc["asset"] = json!({"version": "2.0", "generator": MAKER, "copyright": credit});
    doc["bufferViews"] = Value::Array(out.views);
    doc["buffers"] = json!([{"byteLength": bin.len()}]);
    let mut text = doc.to_string().into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let mut glb = Vec::with_capacity(28 + text.len() + bin.len());
    glb.extend(b"glTF");
    for v in [2, (28 + text.len() + bin.len()) as u32, text.len() as u32, 0x4e4f534a] {
        glb.extend(v.to_le_bytes());
    }
    glb.extend(&text);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&bin);
    glb
}

fn pictures(paints: &[Paint], out: &mut Out, doc: &mut Value, used: &dyn Fn(usize) -> bool) -> Result<Vec<Option<usize>>, String> {
    let many = paints.iter().enumerate().filter(|(i, p)| used(*i) && p.picture.is_some()).count();
    let large = if many > 12 { 256 } else if many > 4 { 512 } else { 1024 };
    let (mut images, mut textures, mut at) = (vec![], vec![], vec![]);
    for (i, p) in paints.iter().enumerate() {
        at.push(match &p.picture {
            Some(q) if used(i) => {
                let (b, kind) = bytes_of(q, large)?;
                images.push(json!({"bufferView": out.view(&b), "mimeType": kind}));
                textures.push(json!({"source": images.len() - 1}));
                Some(textures.len() - 1)
            }
            _ => None,
        });
    }
    if !images.is_empty() {
        doc["images"] = Value::Array(images);
        doc["textures"] = Value::Array(textures);
    }
    Ok(at)
}

pub fn make(glb: &[u8], wish: &Wish) -> Result<Made, String> {
    let f = File::open(glb)?;
    let mut paints: Vec<Paint> = f.doc["materials"].as_array().map_or(vec![], |a| a.iter().map(|m| Paint::read(&f, m)).collect());
    let some = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty());
    if some(&f.doc["animations"]) || some(&f.doc["skins"]) {
        return living(&f, paints, wish);
    }
    let plain = paints.len();
    paints.push(Paint::plain());
    let mut soup = Soup::default();
    let scene = whole(&f.doc["scene"]).unwrap_or(0);
    let turn = wish.turn.to_radians();
    let first = [[turn.cos(), 0.0, -turn.sin(), 0.0], ONE[1], [turn.sin(), 0.0, turn.cos(), 0.0], ONE[3]];
    let mut stack: Vec<(usize, M4, u32)> = f.doc["scenes"][scene]["nodes"].as_array().ok_or("it has no scene")?.iter().filter_map(whole).map(|n| (n, first, 0)).collect();
    let mut tints: HashMap<(usize, [u8; 4]), usize> = HashMap::new();
    while let Some((n, up, deep)) = stack.pop() {
        let node = &f.doc["nodes"][n];
        let m = mm(&up, &local(node));
        if deep < 64 {
            stack.extend(node["children"].as_array().into_iter().flatten().filter_map(whole).map(|k| (k, m, deep + 1)));
        }
        let Some(mesh) = whole(&node["mesh"]) else { continue };
        let normals = normal_matrix(&m);
        for p in f.doc["meshes"][mesh]["primitives"].as_array().into_iter().flatten() {
            if whole(&p["mode"]).unwrap_or(4) != 4 {
                continue;
            }
            let a = &p["attributes"];
            let Some((pos, 3)) = whole(&a["POSITION"]).and_then(|i| f.read(i)) else { return Err("its shape can't be read".into()) };
            let count = pos.len() / 3;
            let mut mat = whole(&p["material"]).filter(|i| *i < plain).unwrap_or(plain);
            if let Some((c, n)) = whole(&a["COLOR_0"]).and_then(|i| f.read(i)) {
                let mut mean = [0, 1, 2].map(|k| c.chunks_exact(n).map(|v| v[k]).sum::<f32>() / count.max(1) as f32);
                mean.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
                if mean.iter().any(|v| *v < 0.98) {
                    let key = mean.map(|v| (v * 255.0) as u8);
                    mat = *tints.entry((mat, [key[0], key[1], key[2], 0])).or_insert_with(|| {
                        let q = &paints[mat];
                        let color = [q.color[0] * mean[0], q.color[1] * mean[1], q.color[2] * mean[2], q.color[3]];
                        paints.push(Paint { color, picture: q.picture.clone(), ..*q });
                        paints.len() - 1
                    });
                }
            }
            let base = soup.pos.len() as u32;
            soup.pos.extend(pos.chunks_exact(3).map(|v| [0, 1, 2].map(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r])));
            let tri: Vec<[u32; 3]> = match whole(&p["indices"]) {
                Some(i) => f.indices(i).ok_or("its triangles can't be read")?.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
                None => (0..count as u32 / 3).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect(),
            };
            if tri.iter().flatten().any(|v| *v as usize >= count) {
                return Err("its triangles can't be read".into());
            }
            match whole(&a["NORMAL"]).and_then(|i| f.read(i)) {
                Some((n, w)) if w >= 3 => soup.nor.extend(n.chunks_exact(w).map(|v| unit([0, 1, 2].map(|r| normals[0][r] * v[0] + normals[1][r] * v[1] + normals[2][r] * v[2])))),
                _ => {
                    let mut acc = vec![[0.0f32; 3]; count];
                    for t in &tri {
                        let [a, b, c] = t.map(|k| soup.pos[base as usize + k as usize]);
                        let n = cross(sub(b, a), sub(c, a));
                        t.iter().for_each(|k| (0..3).for_each(|i| acc[*k as usize][i] += n[i]));
                    }
                    soup.nor.extend(acc.into_iter().map(unit));
                }
            }
            match whole(&a[format!("TEXCOORD_{}", paints[mat].set)]).and_then(|i| f.read(i)) {
                Some((t, 2)) if paints[mat].picture.is_some() => soup.uv.extend(t.chunks_exact(2).map(|v| paints[mat].place([v[0], v[1]]))),
                _ => soup.uv.extend(std::iter::repeat_n([0.0, 0.0], count)),
            }
            soup.mat.extend(std::iter::repeat_n(mat as u16, count));
            let turned = dot(cross([m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]]), [m[2][0], m[2][1], m[2][2]]) < 0.0;
            soup.tri.extend(tri.iter().map(|t| if turned { [base + t[0], base + t[2], base + t[1]] } else { t.map(|v| base + v) }));
        }
    }
    if soup.tri.is_empty() {
        return Err("it has no triangles".into());
    }
    if soup.pos.iter().flatten().any(|v| !v.is_finite()) {
        return Err("its shape can't be read".into());
    }
    let mut soup = lighter(soup, wish.most, &|m| paints[m as usize].picture.is_some());
    let (lo, hi) = soup.tri.iter().flatten().map(|i| soup.pos[*i as usize]).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let mid = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
    soup.pos.iter_mut().for_each(|p| *p = sub(*p, mid));
    let mut out = Out { bin: vec![], views: vec![] };
    let used: Vec<bool> = (0..paints.len()).map(|m| soup.tri.iter().any(|t| soup.mat[t[0] as usize] as usize == m)).collect();
    let mut doc = json!({"scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}]});
    let textures = pictures(&paints, &mut out, &mut doc, &|i| used[i])?;
    let (mut accessors, mut prims, mut materials) = (vec![], vec![], vec![]);
    for m in (0..paints.len()).filter(|m| used[*m]) {
        let mut new: HashMap<u32, u32> = HashMap::new();
        let (mut verts, mut tri) = (vec![], vec![]);
        for t in soup.tri.iter().filter(|t| soup.mat[t[0] as usize] as usize == m) {
            for v in t {
                tri.push(*new.entry(*v).or_insert_with(|| {
                    verts.push(*v as usize);
                    verts.len() as u32 - 1
                }));
            }
        }
        let raw = |x: &mut dyn Iterator<Item = f32>| x.flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
        let mut attributes = json!({});
        let (lo, hi) = verts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), v| ([0, 1, 2].map(|i| lo[i].min(soup.pos[*v][i])), [0, 1, 2].map(|i| hi[i].max(soup.pos[*v][i]))));
        let v = out.view(&raw(&mut verts.iter().flat_map(|v| soup.pos[*v])));
        accessors.push(json!({"bufferView": v, "componentType": 5126, "count": verts.len(), "type": "VEC3", "min": lo, "max": hi}));
        attributes["POSITION"] = json!(accessors.len() - 1);
        let v = out.view(&raw(&mut verts.iter().flat_map(|v| soup.nor[*v])));
        accessors.push(json!({"bufferView": v, "componentType": 5126, "count": verts.len(), "type": "VEC3"}));
        attributes["NORMAL"] = json!(accessors.len() - 1);
        if textures[m].is_some() {
            let v = out.view(&raw(&mut verts.iter().flat_map(|v| soup.uv[*v])));
            accessors.push(json!({"bufferView": v, "componentType": 5126, "count": verts.len(), "type": "VEC2"}));
            attributes["TEXCOORD_0"] = json!(accessors.len() - 1);
        }
        let short = verts.len() < 65536;
        let v = out.view(&tri.iter().flat_map(|v| if short { (*v as u16).to_le_bytes().to_vec() } else { v.to_le_bytes().to_vec() }).collect::<Vec<u8>>());
        accessors.push(json!({"bufferView": v, "componentType": if short { 5123 } else { 5125 }, "count": tri.len(), "type": "SCALAR"}));
        materials.push(paints[m].json(textures[m]));
        prims.push(json!({"attributes": attributes, "indices": accessors.len() - 1, "material": materials.len() - 1}));
    }
    doc["accessors"] = Value::Array(accessors);
    doc["materials"] = Value::Array(materials);
    doc["meshes"] = json!([{"primitives": prims}]);
    Ok(Made { glb: pack(doc, out, wish.credit), triangles: soup.tri.len() })
}

fn living(f: &File, paints: Vec<Paint>, wish: &Wish) -> Result<Made, String> {
    let mut out = Out { bin: vec![], views: vec![] };
    let mut doc = json!({"scene": 0, "nodes": f.doc["nodes"], "meshes": f.doc["meshes"], "accessors": f.doc["accessors"]});
    for k in ["skins", "animations"] {
        if f.doc[k].is_array() {
            doc[k] = f.doc[k].clone();
        }
    }
    let kept: Vec<Option<usize>> = (0..f.doc["bufferViews"].as_array().map_or(0, Vec::len)).map(|i| {
        let wanted = f.doc["accessors"].as_array().into_iter().flatten().any(|a| whole(&a["bufferView"]) == Some(i) || whole(&a["sparse"]["indices"]["bufferView"]) == Some(i) || whole(&a["sparse"]["values"]["bufferView"]) == Some(i));
        if !wanted {
            return Some(usize::MAX);
        }
        let (b, stride) = f.view(i)?;
        let v = out.view(&b);
        if stride > 0 {
            out.views[v]["byteStride"] = json!(stride);
        }
        Some(v)
    }).collect();
    let moved = |v: &mut Value| -> Result<(), String> {
        if let Some(i) = whole(v) {
            *v = json!(kept.get(i).copied().flatten().ok_or("a part of it can't be read")?);
        }
        Ok(())
    };
    for a in doc["accessors"].as_array_mut().into_iter().flatten() {
        if a["bufferView"].is_u64() {
            moved(&mut a["bufferView"])?;
        }
        if a["sparse"].is_object() {
            moved(&mut a["sparse"]["indices"]["bufferView"])?;
            moved(&mut a["sparse"]["values"]["bufferView"])?;
        }
    }
    let mut triangles = 0;
    let mut extra: Vec<Value> = vec![];
    let known = f.doc["accessors"].as_array().map_or(0, Vec::len);
    let mut parts = [doc["nodes"].take(), doc["meshes"].take()];
    for n in parts.iter_mut().filter_map(Value::as_array_mut).flatten() {
        if let Some(o) = n.as_object_mut() {
            o.remove("extensions");
            o.remove("extras");
            o.remove("camera");
        }
        for p in n["primitives"].as_array_mut().into_iter().flatten() {
            if let Some(o) = p.as_object_mut() {
                o.remove("extensions");
            }
            triangles += whole(&p["indices"]).or(whole(&p["attributes"]["POSITION"])).and_then(|i| whole(&f.doc["accessors"][i]["count"])).unwrap_or(0) / 3;
            let Some(q) = whole(&p["material"]).and_then(|m| paints.get(m)) else { continue };
            if q.picture.is_some() && (q.shift != [0.0, 0.0, 0.0, 1.0, 1.0] || q.set > 0) && let Some((t, 2)) = whole(&p["attributes"][format!("TEXCOORD_{}", q.set)]).and_then(|i| f.read(i)) {
                let v = out.view(&t.chunks_exact(2).flat_map(|v| q.place([v[0], v[1]])).flat_map(f32::to_le_bytes).collect::<Vec<u8>>());
                extra.push(json!({"bufferView": v, "componentType": 5126, "count": t.len() / 2, "type": "VEC2"}));
                p["attributes"]["TEXCOORD_0"] = json!(known + extra.len() - 1);
            }
        }
    }
    [doc["nodes"], doc["meshes"]] = parts;
    if let Some(a) = doc["accessors"].as_array_mut() {
        a.extend(extra);
    }
    let textures = pictures(&paints, &mut out, &mut doc, &|_| true)?;
    if !paints.is_empty() {
        doc["materials"] = paints.iter().zip(&textures).map(|(p, t)| p.json(*t)).collect();
    }
    let roots = f.doc["scenes"][whole(&f.doc["scene"]).unwrap_or(0)]["nodes"].clone();
    let half = wish.turn.to_radians() / 2.0;
    let nodes = doc["nodes"].as_array_mut().ok_or("it has no scene")?;
    nodes.push(json!({"children": roots, "rotation": [0.0, half.sin(), 0.0, half.cos()]}));
    doc["scenes"] = json!([{"nodes": [nodes.len() - 1]}]);
    Ok(Made { glb: pack(doc, out, wish.credit), triangles })
}

#[derive(Clone, Copy, Default)]
struct Quad([f64; 10]);

impl Quad {
    fn plane(n: [f64; 3], d: f64, w: f64) -> Quad {
        let [a, b, c] = n;
        Quad([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * w))
    }
    fn add(&mut self, o: &Quad) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a += b);
    }
    fn at(&self, p: [f64; 3]) -> f64 {
        let ([x, y, z], q) = (p, &self.0);
        (q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0)
    }
}

#[derive(PartialEq)]
struct Try {
    cost: f64,
    from: u32,
    to: u32,
    stamp: u32,
}

impl Eq for Try {}

impl Ord for Try {
    fn cmp(&self, o: &Try) -> std::cmp::Ordering {
        o.cost.total_cmp(&self.cost).then(o.from.cmp(&self.from)).then(o.to.cmp(&self.to)).then(o.stamp.cmp(&self.stamp))
    }
}

impl PartialOrd for Try {
    fn partial_cmp(&self, o: &Try) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

fn lighter(s: Soup, most: usize, painted: &dyn Fn(u16) -> bool) -> Soup {
    let (lo, hi) = s.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let size = (0..3).map(|i| hi[i] - lo[i]).fold(1e-9, f32::max);
    let heavy = s.tri.len() > most * 50;
    let mut steps = if heavy { 1600.0 } else { 2e5 };
    let (mut o, mut spot, at) = loop {
        let grid = |p: V3| [0, 1, 2].map(|i| ((p[i] - lo[i]) / size * steps).round() as i32);
        let mut welded: HashMap<([i32; 3], [i8; 3], [i32; 2], u16), u32> = HashMap::new();
        let mut spots: HashMap<[i32; 3], u32> = HashMap::new();
        let mut o = Soup::default();
        let (mut spot, mut wedge, mut at): (Vec<u32>, Vec<u32>, Vec<[f64; 3]>) = (vec![], Vec::with_capacity(s.pos.len()), vec![]);
        for v in 0..s.pos.len() {
            let g = grid(s.pos[v]);
            let key = (g, s.nor[v].map(|x| (x * if steps < 1e5 { 8.0 } else { 50.0 }).round() as i8), s.uv[v].map(|x| (x * if steps < 1e5 { 1024.0 } else { 8192.0 }).round() as i32), s.mat[v]);
            wedge.push(*welded.entry(key).or_insert_with(|| {
                let n = spots.len() as u32;
                let k = *spots.entry(g).or_insert_with(|| {
                    at.push(s.pos[v].map(f64::from));
                    n
                });
                spot.push(k);
                o.pos.push(if steps < 1e5 { at[k as usize].map(|x| x as f32) } else { s.pos[v] });
                o.nor.push(s.nor[v]);
                o.uv.push(s.uv[v]);
                o.mat.push(s.mat[v]);
                spot.len() as u32 - 1
            }));
        }
        let mut seen = std::collections::HashSet::new();
        o.tri = s.tri.iter().map(|t| t.map(|v| wedge[v as usize])).filter(|t| {
            let k = t.map(|v| spot[v as usize]);
            let mut key = k;
            key.sort();
            k[0] != k[1] && k[1] != k[2] && k[0] != k[2] && seen.insert((key, o.mat[t[0] as usize]))
        }).collect();
        if !heavy || o.tri.len() <= most * 6 || steps < 300.0 {
            break (o, spot, at);
        }
        steps *= 0.6;
    };
    if o.tri.len() <= most {
        return o;
    }
    let n = at.len();
    let mut quads = vec![Quad::default(); n];
    let mut round: Vec<Vec<u32>> = vec![vec![]; n];
    let mut sides: HashMap<(u32, u32), (u32, u32, u16)> = HashMap::with_capacity(o.tri.len() * 2);
    let sharp = |t: &[u32; 3], at: &[[f64; 3]], spot: &[u32]| {
        let [a, b, c] = t.map(|v| at[spot[v as usize] as usize]);
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        (n.map(|x| x / l.max(1e-30)), l / 2.0, a)
    };
    for (i, t) in o.tri.iter().enumerate() {
        let (nn, area, a) = sharp(t, &at, &spot);
        let q = Quad::plane(nn, -(nn[0] * a[0] + nn[1] * a[1] + nn[2] * a[2]), area);
        for k in 0..3 {
            let (x, y) = (spot[t[k] as usize], spot[t[(k + 1) % 3] as usize]);
            quads[x as usize].add(&q);
            round[x as usize].push(i as u32);
            let e = sides.entry((x.min(y), x.max(y))).or_insert((0, i as u32, o.mat[t[0] as usize]));
            e.0 += 1;
            if e.2 != o.mat[t[0] as usize] {
                e.0 = 1 << 20;
            }
        }
    }
    for ((x, y), (many, t, _)) in &sides {
        if *many != 2 {
            let (nn, ..) = sharp(&o.tri[*t as usize], &at, &spot);
            let (p, q) = (at[*x as usize], at[*y as usize]);
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let c = [e[1] * nn[2] - e[2] * nn[1], e[2] * nn[0] - e[0] * nn[2], e[0] * nn[1] - e[1] * nn[0]];
            let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt().max(1e-30);
            let c = c.map(|v| v / l);
            let k = Quad::plane(c, -(c[0] * p[0] + c[1] * p[1] + c[2] * p[2]), l * l * 4.0);
            quads[*x as usize].add(&k);
            quads[*y as usize].add(&k);
        }
    }
    let tiny = (size as f64 * 1e-6).powi(2);
    let mut stamp = vec![0u32; n];
    let mut heap = BinaryHeap::with_capacity(sides.len() * 2);
    let offer = |heap: &mut BinaryHeap<Try>, quads: &[Quad], at: &[[f64; 3]], stamp: &[u32], a: u32, b: u32| {
        let (p, q) = (at[a as usize], at[b as usize]);
        let long = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>();
        let cost = quads[a as usize].at(q) + long * tiny;
        heap.push(Try { cost, from: a, to: b, stamp: stamp[a as usize].wrapping_add(stamp[b as usize]) });
    };
    for (x, y) in sides.keys() {
        offer(&mut heap, &quads, &at, &stamp, *x, *y);
        offer(&mut heap, &quads, &at, &stamp, *y, *x);
    }
    drop(sides);
    let mut alive = vec![true; o.tri.len()];
    let mut left = o.tri.len();
    let mut tri = std::mem::take(&mut o.tri);
    while left > most {
        let Some(best) = heap.pop() else { break };
        let (a, b) = (best.from as usize, best.to as usize);
        if best.stamp != stamp[a].wrapping_add(stamp[b]) || a == b || round[a].is_empty() || round[b].is_empty() {
            continue;
        }
        let mut turn: Vec<(u32, u32)> = vec![];
        for t in round[a].iter().map(|t| tri[*t as usize]) {
            let (Some(x), Some(y)) = (t.iter().find(|v| spot[**v as usize] == best.from), t.iter().find(|v| spot[**v as usize] == best.to)) else { continue };
            if !turn.iter().any(|p| p.0 == *x) {
                turn.push((*x, *y));
            }
        }
        if turn.is_empty() {
            continue;
        }
        let mut fine = true;
        for &ti in &round[a] {
            let t = tri[ti as usize];
            if t.iter().any(|v| spot[*v as usize] == best.to) {
                continue;
            }
            let Some(x) = t.iter().find(|v| spot[**v as usize] == best.from) else { continue };
            if !turn.iter().any(|p| p.0 == *x) {
                let near = turn.iter().map(|p| p.1).filter(|w| o.mat[*w as usize] == o.mat[*x as usize]).max_by(|p, q| dot(o.nor[*p as usize], o.nor[*x as usize]).total_cmp(&dot(o.nor[*q as usize], o.nor[*x as usize])));
                match near {
                    Some(w) if !painted(o.mat[*x as usize]) => {
                        if dot(o.nor[w as usize], o.nor[*x as usize]) > 0.9 {
                            turn.push((*x, w));
                        } else {
                            let v = spot.len() as u32;
                            spot.push(best.to);
                            o.pos.push(o.pos[w as usize]);
                            o.nor.push(o.nor[*x as usize]);
                            o.uv.push(o.uv[w as usize]);
                            o.mat.push(o.mat[w as usize]);
                            turn.push((*x, v));
                        }
                    }
                    _ => {
                        fine = false;
                        break;
                    }
                }
            }
            let (before, ..) = sharp(&t, &at, &spot);
            let c = t.map(|v| if spot[v as usize] == best.from { at[b] } else { at[spot[v as usize] as usize] });
            let (u, v) = ([0, 1, 2].map(|i| c[1][i] - c[0][i]), [0, 1, 2].map(|i| c[2][i] - c[0][i]));
            let after = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let l = after.iter().map(|x| x * x).sum::<f64>().sqrt();
            if (0..3).map(|i| before[i] * after[i]).sum::<f64>() < 0.25 * l {
                fine = false;
                break;
            }
        }
        if !fine {
            continue;
        }
        let mine = std::mem::take(&mut round[a]);
        for ti in mine {
            let t = &mut tri[ti as usize];
            if t.iter().any(|v| spot[*v as usize] == best.to) {
                alive[ti as usize] = false;
                left -= 1;
                for v in *t {
                    round[spot[v as usize] as usize].retain(|x| *x != ti);
                }
            } else {
                for v in t.iter_mut() {
                    if let Some(p) = turn.iter().find(|p| p.0 == *v) {
                        *v = p.1;
                    }
                }
                round[b].push(ti);
            }
        }
        let q = quads[a];
        quads[b].add(&q);
        stamp[b] += 1;
        let mut near: Vec<u32> = round[b].iter().flat_map(|t| tri[*t as usize]).map(|v| spot[v as usize]).filter(|v| *v != best.to).collect();
        near.sort();
        near.dedup();
        for v in near {
            offer(&mut heap, &quads, &at, &stamp, best.to, v);
            offer(&mut heap, &quads, &at, &stamp, v, best.to);
        }
    }
    o.tri = tri.into_iter().zip(alive).filter(|t| t.1).map(|t| t.0).collect();
    o
}
