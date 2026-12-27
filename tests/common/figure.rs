type Piece = (String, Option<usize>, [f32; 3], [f32; 3], [f32; 3]);

pub fn person(whole: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![
        ("hips".into(), None, [0.0, 0.92, 0.0], [-0.15, 0.88, -0.1], [0.15, 1.0, 0.1]),
        ("chest".into(), Some(0), [0.0, 1.0, 0.0], [-0.18, 1.0, -0.1], [0.18, 1.45, 0.1]),
        ("head".into(), Some(1), [0.0, 1.5, 0.0], [-0.1, 1.5, -0.1], [0.1, 1.75, 0.13]),
    ];
    for (side, x) in [("left", 1.0), ("right", -1.0)] {
        let wide = |a: f32, b: f32| if x > 0.0 { (a, b) } else { (-b, -a) };
        let at = out.len();
        let (a, b) = wide(0.2, 0.47);
        if whole {
            let (a, b) = (if x > 0.0 { a } else { a - 0.3 }, if x > 0.0 { b + 0.3 } else { b });
            out.push((format!("arm-{side}"), Some(1), [0.2 * x, 1.4, 0.0], [a, 1.36, -0.04], [b, 1.44, 0.04]));
        } else {
            let (c, d) = wide(0.47, 0.72);
            let (e, f) = wide(0.72, 0.88);
            out.push((format!("arm-{side}"), Some(1), [0.2 * x, 1.4, 0.0], [a, 1.36, -0.04], [b, 1.44, 0.04]));
            out.push((format!("forearm-{side}"), Some(at), [0.47 * x, 1.4, 0.0], [c, 1.36, -0.04], [d, 1.44, 0.04]));
            out.push((format!("hand-{side}"), Some(at + 1), [0.72 * x, 1.4, 0.0], [e, 1.37, -0.05], [f, 1.43, 0.05]));
        }
    }
    for (side, x) in [("left", 1.0), ("right", -1.0)] {
        let wide = |a: f32, b: f32| if x > 0.0 { (a, b) } else { (-b, -a) };
        let at = out.len();
        let (a, b) = wide(0.04, 0.16);
        if whole {
            out.push((format!("leg-{side}"), Some(0), [0.1 * x, 0.88, 0.0], [a, 0.0, -0.07], [b, 0.88, 0.18]));
        } else {
            out.push((format!("thigh-{side}"), Some(0), [0.1 * x, 0.88, 0.0], [a, 0.48, -0.06], [b, 0.88, 0.06]));
            out.push((format!("shin-{side}"), Some(at), [0.1 * x, 0.48, 0.01], [a, 0.08, -0.05], [b, 0.48, 0.05]));
            out.push((format!("foot-{side}"), Some(at + 1), [0.1 * x, 0.08, 0.0], [a, 0.0, -0.07], [b, 0.08, 0.18]));
        }
    }
    out
}

pub fn dog() -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![
        ("body".into(), None, [0.0, 0.6, 0.0], [-0.14, 0.5, -0.45], [0.14, 0.75, 0.4]),
        ("head".into(), Some(0), [0.0, 0.78, 0.42], [-0.1, 0.72, 0.38], [0.1, 0.95, 0.72]),
    ];
    for (name, x, z) in [("front-left", 0.1f32, 0.3f32), ("front-right", -0.1, 0.3), ("back-left", 0.1, -0.35), ("back-right", -0.1, -0.35)] {
        let at = out.len();
        let bend = if z > 0.0 { -0.04 } else { 0.04 };
        let bone = |y: f32, z: f32, low: f32, name: &str, parent: usize| (format!("{name}"), Some(parent), [x, y, z], [x - 0.04, low, z - 0.04], [x + 0.04, y, z + 0.04]);
        out.push(bone(0.55, z, 0.3, &format!("{name}-upper"), 0));
        out.push(bone(0.3, z + bend, 0.06, &format!("{name}-lower"), at));
        out.push(bone(0.06, z, 0.0, &format!("{name}-paw"), at + 1));
    }
    out
}

pub fn glb(pieces: &[Piece], turned: bool) -> Vec<u8> {
    let spun = |p: [f32; 3]| if turned { [p[2], p[1], -p[0]] } else { p };
    let (mut data, mut views, mut reads, mut meshes, mut nodes): (Vec<u8>, Vec<String>, Vec<String>, Vec<String>, Vec<String>) = Default::default();
    for (k, (name, parent, at, lo, hi)) in pieces.iter().enumerate() {
        let from = data.len();
        let points: Vec<[f32; 3]> = (0..8).map(|c| spun([0, 1, 2].map(|i| if c >> i & 1 == 0 { lo[i] - at[i] } else { hi[i] - at[i] }))).collect();
        points.iter().flatten().for_each(|v| data.extend(v.to_le_bytes()));
        let faces: [u16; 36] = [0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5];
        let ix = data.len();
        faces.iter().for_each(|v| data.extend(v.to_le_bytes()));
        views.push(format!("{{\"buffer\":0,\"byteOffset\":{from},\"byteLength\":96}},{{\"buffer\":0,\"byteOffset\":{ix},\"byteLength\":72}}"));
        let end = |f: fn(f32, f32) -> f32| [0, 1, 2].map(|i| points.iter().map(|p| p[i]).reduce(f).unwrap());
        reads.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":8,\"type\":\"VEC3\",\"min\":{:?},\"max\":{:?}}},{{\"bufferView\":{},\"componentType\":5123,\"count\":36,\"type\":\"SCALAR\"}}", 2 * k, end(f32::min), end(f32::max), 2 * k + 1));
        meshes.push(format!("{{\"primitives\":[{{\"attributes\":{{\"POSITION\":{}}},\"indices\":{}}}]}}", 2 * k, 2 * k + 1));
        let to = parent.map_or([0.0; 3], |p| pieces[p].2);
        let kids: Vec<usize> = (0..pieces.len()).filter(|i| pieces[*i].1 == Some(k)).collect();
        let kids = if kids.is_empty() { String::new() } else { format!(",\"children\":{kids:?}") };
        nodes.push(format!("{{\"name\":\"{name}\",\"mesh\":{k},\"translation\":{:?}{kids}}}", spun([0, 1, 2].map(|i| at[i] - to[i]))));
    }
    let from = data.len();
    let quarter = 0.258_819_f32;
    let clip = [0.0f32, 0.5, 1.0].into_iter().chain([[0.0, 0.0, 0.0, 1.0], [quarter, 0.0, 0.0, 0.965_925_8], [0.0, 0.0, 0.0, 1.0]].concat());
    clip.for_each(|v| data.extend(v.to_le_bytes()));
    views.push(format!("{{\"buffer\":0,\"byteOffset\":{from},\"byteLength\":12}},{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":48}}", from + 12));
    let n = 2 * pieces.len();
    reads.push(format!("{{\"bufferView\":{n},\"componentType\":5126,\"count\":3,\"type\":\"SCALAR\",\"min\":[0.0],\"max\":[1.0]}},{{\"bufferView\":{},\"componentType\":5126,\"count\":3,\"type\":\"VEC4\"}}", n + 1));
    let moved: Vec<String> = pieces.iter().enumerate().filter(|(k, p)| p.0 == "head" || *k == 3).map(|(k, _)| format!("{{\"sampler\":0,\"target\":{{\"node\":{k},\"path\":\"rotation\"}}}}")).collect();
    let nod = format!("[{{\"name\":\"Nod\",\"samplers\":[{{\"input\":{n},\"output\":{}}}],\"channels\":[{}]}}]", n + 1, moved.join(","));
    let mut json = format!("{{\"asset\":{{\"version\":\"2.0\"}},\"animations\":{nod},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{}],\"meshes\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}", nodes.join(","), meshes.join(","), reads.join(","), views.join(","), data.len()).into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    data.resize(data.len().next_multiple_of(4), 0);
    let mut out = b"glTF".to_vec();
    for v in [2, (28 + json.len() + data.len()) as u32, json.len() as u32] {
        out.extend(v.to_le_bytes());
    }
    out.extend(b"JSON");
    out.extend(json);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(data);
    out
}
