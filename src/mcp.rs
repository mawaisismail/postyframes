use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    process::Command,
};

fn tools() -> Value {
    let film = json!({"type": "string", "description": "Path of the film's .html file"});
    let size = json!({"type": "string", "description": "Another shape, like 1080x1080. Leave out for the film's own size"});
    let tool = |name: &str, text: &str, props: Value, need: Value, safe: bool| json!({"name": name, "description": text, "inputSchema": {"type": "object", "properties": props, "required": need}, "annotations": {"readOnlyHint": safe, "openWorldHint": false}});
    json!([
        tool("guide", "How to write a PostyFrames film. Read this before writing the first one.", json!({}), json!([]), true),
        tool("palette", "Which of a brief's colours can carry words on which ground: contrast of every pair, in words.", json!({"colours": {"type": "array", "items": {"type": "string"}, "description": "Hex colours, like #ff6a13"}}), json!(["colours"]), true),
        tool("brand", "What a brand file holds: name, line, colours, font, feel and notes to remember. A film that names it starts on-brand.", json!({"file": {"type": "string", "description": "Path of the .brand file"}}), json!(["file"]), true),
        tool("schema", "The film format as short JSON: every tag, attribute and allowed word. Far shorter than the guide. For a film with a <world>, ask again with part 3d.", json!({"part": {"type": "string", "enum": ["3d"], "description": "3d: every tag and attribute inside a 3D <world>. Leave out for the whole format"}}), json!([]), true),
        tool("scene", "Ready-made scenes to start from. Without a name, lists them.", json!({"name": {"type": "string"}}), json!([]), true),
        tool("style", "Finished films in three styles, to learn from: bright, paper, poster. Read the nearest one before writing.", json!({"name": {"type": "string"}}), json!([]), true),
        tool("check", "Find mistakes in every frame, without rendering. Takes milliseconds. Use it after every edit.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("facts", "The whole film in numbers, without a picture: for each moment that matters what is where, how large, how fast, contrast, what lies on what and what changed, then the values that would fix what is outside the usual range. Read this first. With at: everything on screen at one moment.", json!({"film": film, "at": {"type": "number", "description": "Seconds. Leave out for the whole film"}, "size": size}), json!(["film"]), true),
        tool("read", "Every line of words in a film: when it shows, for how long, how large, and whether that is long and large enough to be read on a phone.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("glance", "The layout of one moment as a small text map: where the picture and each line of words sit, how much of the frame is used, which third is empty. Costs far less than a picture.", json!({"film": film, "at": {"type": "number", "description": "Seconds"}, "size": size}), json!(["film", "at"]), true),
        tool("motion", "What moves, when, how far and how, in words, and when nothing moves.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("brief", "Compare a film with its written brief: is every word on screen, in order and long enough, and does each named movement happen.", json!({"brief": {"type": "string", "description": "Path of the brief, a .md or .txt file"}, "film": film, "number": {"type": "integer", "description": "Which film of a brief with several, from 1"}, "size": size}), json!(["brief", "film"]), true),
        tool("look", "Check films in every frame, then see the moments that matter as pictures, with the problems boxed and numbered like the list. For one film also: on shows one thing close up at full size, around shows 8 pictures of a movement and its path, marks boxes the problems at the moments in at. Write all films first, then give them all here.", json!({"on": {"type": "string", "description": "An id or words, like #cup or Order by 11"}, "around": {"type": "number", "description": "Seconds: the middle of the movement"}, "over": {"type": "number", "description": "Length of that movement in seconds, 1 if left out"}, "marks": {"type": "boolean"}, "films": {"type": "array", "items": film, "minItems": 1, "maxItems": 12}, "at": {"type": "array", "items": {"type": "number"}, "description": "Only for one film: up to 8 moments in seconds, shown large", "maxItems": 8}, "size": size}), json!(["films"]), true),
        tool("parts", "Ready-made parts in one line of code: charts, steps, phones, endings.", json!({}), json!([]), true),
        tool("icons", "Find names of built-in icons.", json!({"words": {"type": "array", "items": {"type": "string"}, "minItems": 1}}), json!(["words"]), true),
        tool("hear", "Write down the words spoken in a sound or video file, with their times, for captions.", json!({"recording": {"type": "string"}, "out": {"type": "string", "description": "Path of the .json to write"}}), json!(["recording", "out"]), false),
        tool("diff", "What an edit changed, and how much it left alone.", json!({"old": film, "new": film}), json!(["old", "new"]), true),
        tool("render", "Make the video file. Do this last. Only changed seconds are drawn again.", json!({"film": film, "out": {"type": "string", "description": "Path of the video to write: .mp4, or .webm and .mov for a see-through film"}, "size": size, "draft": {"type": "boolean", "description": "Faster, lower quality"}}), json!(["film", "out"]), false)
    ])
}

fn run(args: &[String]) -> (bool, String) {
    let done = std::env::current_exe().and_then(|me| Command::new(me).args(args).output());
    match done {
        Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string()),
        Err(e) => (false, e.to_string()),
    }
}

fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn together(films: &[String], size: &[String]) -> Value {
    let file = std::env::temp_dir().join(format!("postyframes-{}-look.png", std::process::id()));
    let base = file.to_string_lossy().to_string();
    let mut a = vec!["look".to_string()];
    a.extend(films.iter().cloned());
    a.extend(["-o".to_string(), base.clone()]);
    a.extend_from_slice(size);
    let (_, text) = run(&a);
    let mut out = vec![json!({"type": "text", "text": text.replace(&base, "picture").replace(base.trim_end_matches(".png"), "picture")})];
    for i in 1..=films.len() {
        let f = if i == 1 { base.clone() } else { format!("{}-{i}.png", base.trim_end_matches(".png")) };
        if let Ok(b) = std::fs::read(&f) {
            out.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
            let _ = std::fs::remove_file(&f);
        }
    }
    json!({"content": out, "isError": false})
}

fn look(film: &str, times: &[f64], size: &[String]) -> Result<Value, String> {
    let mut pictures = vec![];
    for (i, t) in times.iter().take(8).enumerate() {
        let file = std::env::temp_dir().join(format!("postyframes-{}-{i}.png", std::process::id()));
        let mut a = vec!["still".to_string(), film.into(), "--at".into(), t.to_string(), "-o".into(), file.to_string_lossy().into()];
        a.extend_from_slice(size);
        let (ok, text) = run(&a);
        if !ok {
            return Err(text);
        }
        let picture = image::open(&file).map_err(|e| e.to_string())?.thumbnail(760, 960);
        let _ = std::fs::remove_file(&file);
        let mut bytes = std::io::Cursor::new(vec![]);
        picture.write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        pictures.push(json!({"type": "text", "text": format!("{t}s")}));
        pictures.push(json!({"type": "image", "data": base64(bytes.get_ref()), "mimeType": "image/png"}));
    }
    Ok(json!(pictures))
}

fn close(film: &str, a: &Value, size: &[String]) -> Value {
    let dir = std::env::temp_dir().join(format!("postyframes-{}-close", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("a.png").to_string_lossy().to_string();
    let mut v = vec![if a["around"].is_number() { "sheet" } else { "still" }.to_string(), film.into(), "-o".into(), file];
    for k in ["around", "over"] {
        if let Some(t) = a[k].as_f64() {
            v.extend([format!("--{k}"), t.to_string()]);
        }
    }
    if let Some(on) = a["on"].as_str() {
        v.extend(["--on".into(), on.into()]);
    }
    if a["marks"] == true {
        v.push("--marks".into());
    }
    let times: Vec<String> = a["at"].as_array().into_iter().flatten().filter_map(Value::as_f64).take(4).map(|t| t.to_string()).collect();
    if !times.is_empty() {
        v.extend(["--at".into(), times.join(",")]);
    }
    v.extend_from_slice(size);
    let (ok, text) = run(&v);
    let place = format!("{}/", dir.to_string_lossy());
    let mut out = vec![json!({"type": "text", "text": text.replace(&place, "")})];
    let mut files: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    for b in files.iter().filter_map(|f| std::fs::read(f).ok()) {
        out.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
    }
    let _ = std::fs::remove_dir_all(&dir);
    json!({"content": out, "isError": !ok})
}

fn call(p: &Value) -> Value {
    let a = &p["arguments"];
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| a[k].as_array().map_or(vec![], |x| x.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>());
    let size: Vec<String> = a["size"].as_str().map_or(vec![], |v| vec!["--size".into(), v.into()]);
    let with = |mut v: Vec<String>| {
        v.extend(size.clone());
        v
    };
    let name = p["name"].as_str().unwrap_or("");
    let args = match name {
        "guide" => vec!["guide".into()],
        "schema" => ["schema".to_string(), s("part")].into_iter().filter(|x| !x.is_empty()).collect(),
        "palette" => std::iter::once("palette".to_string()).chain(a["colours"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from))).collect(),
        "brand" => vec!["brand".into(), s("file")],
        "scene" => ["scene".to_string(), s("name")].into_iter().filter(|x| !x.is_empty()).collect(),
        "check" => with(vec!["check".into(), s("film")]),
        "facts" => with(["facts".to_string(), s("film")].into_iter().chain(a["at"].as_f64().map(|t| ["--at".to_string(), t.to_string()]).into_iter().flatten()).collect()),
        "motion" => with(vec!["motion".into(), s("film")]),
        "brief" => with(["brief".to_string(), s("brief"), s("film")].into_iter().chain(a["number"].as_u64().map(|n| ["--film".to_string(), n.to_string()]).into_iter().flatten()).collect()),
        "read" => with(vec!["read".into(), s("film")]),
        "glance" => with(vec!["glance".into(), s("film"), "--at".into(), a["at"].to_string()]),
        "diff" => vec!["diff".into(), s("old"), s("new")],
        "render" => {
            let mut v = with(vec!["render".into(), s("film"), "-o".into(), s("out")]);
            if a["draft"] == true {
                v.push("--draft".into());
            }
            v
        }
        "parts" => vec!["parts".into()],
        "style" => with(vec!["style".into()]).into_iter().take(1).chain((!s("name").is_empty()).then(|| s("name"))).collect(),
        "icons" => std::iter::once("icons".to_string()).chain(list("words")).collect(),
        "hear" => vec!["hear".into(), s("recording"), "-o".into(), s("out")],
        "look" => {
            let films: Vec<String> = list("films").into_iter().chain((!s("film").is_empty()).then(|| s("film"))).collect();
            if films.is_empty() {
                return json!({"content": [{"type": "text", "text": "which films? Give films as a list of paths"}], "isError": true});
            }
            if a["on"].is_string() || a["around"].is_number() || a["marks"] == true {
                return close(&films[0], a, &size);
            }
            if films.len() > 1 || a["at"].as_array().is_none_or(|x| x.is_empty()) {
                return together(&films, &size);
            }
            let times: Vec<f64> = a["at"].as_array().map_or(vec![], |x| x.iter().filter_map(Value::as_f64).collect());
            return match look(&films[0], &times, &size) {
                Ok(c) => json!({"content": c, "isError": false}),
                Err(m) => json!({"content": [{"type": "text", "text": m}], "isError": true}),
            };
        }
        _ => return json!({"content": [{"type": "text", "text": format!("there is no tool called \"{name}\"")}], "isError": true}),
    };
    let (ok, text) = run(&args);
    json!({"content": [{"type": "text", "text": text}], "isError": !ok && !matches!(name, "check" | "brief")})
}

pub fn serve() -> Result<bool, String> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Err(_) => json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "not JSON"}}),
            Ok(m) => {
                let Some(id) = m.get("id").cloned() else { continue };
                let result = match m["method"].as_str().unwrap_or("") {
                    "initialize" => Ok(json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "postyframes", "version": env!("CARGO_PKG_VERSION")}, "instructions": "Make videos from HTML and CSS. Read guide first, write all film files, read facts and look at them together, fix everything in one edit, then render."})),
                    "ping" => Ok(json!({})),
                    "tools/list" => Ok(json!({"tools": tools()})),
                    "tools/call" => Ok(call(&m["params"])),
                    _ => Err(json!({"code": -32601, "message": "unknown method"})),
                };
                match result {
                    Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
                    Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
                }
            }
        };
        writeln!(out, "{answer}").and_then(|_| out.flush()).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::base64(a.as_bytes()), b);
        }
    }
}
