use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    path::Path,
    process::Command,
};

const KINDS: [&str; 7] = ["style", "scene", "parts", "things", "things 3d", "sets", "icons"];

fn tools() -> Value {
    let film = json!({"type": "string", "description": "Path of the film's .html file"});
    let size = json!({"type": "string", "description": "Another shape, like 1080x1080. Leave out for the film's own size"});
    let words = json!({"type": "string", "description": "Path of a .csv with the texts in every language: key,en,de,ar. Tells for each language what does not fit and the room in letters and lines, so you can write a text that fits"});
    let one = json!({"type": "string", "description": "Only this language of the words file, like de"});
    let folder = json!({"type": "string", "description": "Path of a folder with films, or of one film"});
    let set = json!({"type": "object", "description": "Values for {{name}} in the film, like {\"name\": \"Ada\"}"});
    let data = json!({"type": "string", "description": "A .csv or .json file with one row for each version of the film"});
    let row = json!({"type": "integer", "description": "Only this row of data, from 1"});
    let tool = |name: &str, text: &str, props: Value, need: Value, safe: bool| json!({"name": name, "description": text, "inputSchema": {"type": "object", "properties": props, "required": need}, "annotations": {"readOnlyHint": safe, "openWorldHint": false}});
    json!([
        tool("guide", "How to write a PostyFrames film. Read it before the first one, then only the chapter the film needs.", json!({"part": {"type": "string", "enum": ["3d", "falls", "marks", "sound", "data", "js", "all"], "description": "3d: the <world>. falls: things that fall, bounce, stack, push. marks: rings, arrows and labels on words and things. sound: voice, music, effects, captions. data: many versions from a list, values from files, many languages. js: JavaScript libraries, scripts that change elements. Leave out for the main text"}}), json!([]), true),
        tool("start", "Write a first film for each film of a written brief, beside the brief: size, colours, every word large and timed, the objects it names. Use it first when there is a brief.", json!({"brief": {"type": "string", "description": "Path of the brief, a .md or .txt file"}, "number": {"type": "integer", "description": "Only this film of a brief with several, from 1"}, "out": {"type": "string", "description": "Path of the .html to write, for one film"}}), json!(["brief"]), false),
        tool("palette", "Which of a brief's colours can carry words on which ground: contrast of every pair, in words.", json!({"colours": {"type": "array", "items": {"type": "string"}, "description": "Hex colours, like #ff6a13"}}), json!(["colours"]), true),
        tool("brand", "What a brand file holds: name, line, colours, font, feel and notes to remember. A film that names it starts on-brand.", json!({"file": {"type": "string", "description": "Path of the .brand file"}}), json!(["file"]), true),
        tool("schema", "The film format as short JSON: every tag, attribute and allowed word. Far shorter than the guide. For a film with a <world>, ask again with part 3d.", json!({"part": {"type": "string", "enum": ["3d", "mark"], "description": "3d: every tag and attribute inside a 3D <world>. mark: rings, arrows and labels on words and things. Leave out for the whole format"}}), json!([]), true),
        tool("library", "What is ready to use. style: finished films to learn from (bright, paper, poster). scene: scenes to start from. parts: charts, steps, phones, endings in one line. things: drawn objects for an <svg>. things 3d: objects for a <world>. sets: places for a <world>. icons. Without a name it lists them.", json!({"kind": {"type": "string", "enum": KINDS}, "name": {"type": "string", "description": "A name, or words to search for, like coffee cup"}}), json!(["kind"]), true),
        tool("measure", "How wide words come out, before you place them.", json!({"words": {"type": "string"}, "font_size": {"type": "number"}, "font": {"type": "string"}, "weight": {"type": "number"}, "width": {"type": "number", "description": "Also tells the size that fills this width"}}), json!(["words"]), true),
        tool("check", "Find mistakes in every frame, without rendering. Takes milliseconds. Use it after every edit.", json!({"film": film, "size": size, "set": set, "data": data, "row": row, "languages": words, "language": one}), json!(["film"]), true),
        tool("why", "Why check says what it says: for each finding the line of the film that causes it, and a change that was already tried and removes it with nothing new. Take it with apply. Use it instead of guessing.", json!({"film": film, "what": {"type": "string", "description": "Only this: a code like contrast, or an element like #note. Leave out for every finding"}, "at": {"type": "number", "description": "Only at this second"}, "size": size}), json!(["film"]), true),
        tool("try", "What changes would do, without writing them: which findings go, which come, what moves by how much, contrast before and after. The best comes first.", json!({"film": film, "changes": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "One text per candidate: '#title font-size 180px', '#lid at 2.1s', '#note move 0 -40', '#a at 1s; #b at 2s' for two at once, '#a top 200px..500px' for a range"}, "keep": {"type": "string", "description": "What must stay as it is, like '#jar, #logo'"}, "size": size}), json!(["film", "changes"]), true),
        tool("apply", "Write a tried change into the film, exactly as tried: its number from the last why or try, or the change itself. back takes the last one back.", json!({"film": film, "change": {"type": "string", "description": "A number like 1, or a change like '#title font-size 180px'"}, "back": {"type": "boolean"}, "size": size}), json!(["film"]), false),
        tool("facts", "The whole film in numbers, without a picture: for each moment that matters what is where, how large, how fast, contrast, what lies on what and what changed, then the values that would fix what is outside the usual range. Read this first. With at: everything on screen at one moment.", json!({"film": film, "at": {"type": "number", "description": "Seconds. Leave out for the whole film"}, "size": size}), json!(["film"]), true),
        tool("read", "Every line of words in a film: when it shows, for how long, how large, and whether that is long and large enough to be read on a phone.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("motion", "What moves, when, how far and how, in words, when nothing moves, and how much of the picture changes in a quarter second.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("brief", "Compare a film with its written brief: is every word on screen, in order and long enough, and does each thing the brief names move as it says.", json!({"brief": {"type": "string", "description": "Path of the brief, a .md or .txt file"}, "film": film, "number": {"type": "integer", "description": "Which film of a brief with several, from 1"}, "size": size}), json!(["brief", "film"]), true),
        tool("glance", "The layout of one moment as a small text map: where the picture and each line of words sit, how much of the frame is used, which third is empty. Costs far less than a picture.", json!({"film": film, "at": {"type": ["number", "array"], "items": {"type": "number"}, "description": "Seconds, one moment or several"}, "size": size}), json!(["film", "at"]), true),
        tool("look", "Check films in every frame, then see the moments that matter as pictures, with the problems boxed and numbered like the list. For one film also: on shows one thing close up at full size, around shows 8 pictures of a movement and its path, marks boxes the problems at the moments in at. Write all films first, then give them all here.", json!({"on": {"type": "string", "description": "An id or words, like #cup or Order by 11"}, "around": {"type": "number", "description": "Seconds: the middle of the movement"}, "over": {"type": "number", "description": "Length of that movement in seconds, 1 if left out"}, "marks": {"type": "boolean"}, "films": {"type": "array", "items": film, "minItems": 1, "maxItems": 12}, "big": {"type": "boolean", "description": "With at: every pixel"}, "at": {"type": "array", "items": {"type": "number"}, "description": "Only for one film: up to 8 moments in seconds, shown large", "maxItems": 8}, "size": size, "languages": words, "language": one}), json!(["films"]), true),
        tool("where", "Where things are inside a picture or video you did not make, in % of it, for marks: text-like areas, plain areas, long edges, and the picture with a labelled grid. Name the cells you see to get exact numbers.", json!({"picture": {"type": "string", "description": "Path of a PNG, JPEG, WebP or video"}, "at": {"type": "number", "description": "Second of a video"}, "cell": {"type": "string", "description": "Cells of the grid, like C4, C4-E6 or, finer, C4:b3-e6"}}), json!(["picture"]), true),
        tool("hear", "Hear a film without rendering it: what sounds when, its loudness, pitch and gap in milliseconds to what happens on screen, voice over music in dB, silence, mistakes, and the values that fix them. Also takes a finished video or sound file. With recording and out instead: write down the spoken words with their times, for captions.", json!({"film": {"type": "string", "description": "Path of a film's .html file, or of a finished video or sound file"}, "picture": {"type": "boolean", "description": "Also a picture of the sound. The text says more"}, "size": size, "recording": {"type": "string", "description": "A sound or video file with speech, to get its words"}, "out": {"type": "string", "description": "With recording: path of the .json to write"}}), json!([]), false),
        tool("voices", "The built-in voices by language, their licences and the credit a film owes. With fetch: download what they need, once, so that films can be made later without network.", json!({"fetch": {"type": "array", "items": {"type": "string"}, "description": "Languages, like fr or en. An empty list fetches all"}}), json!([]), false),
        tool("music", "Free music for a film (CC0), described in measured words: tempo, brightness, how full, where it rises, which 10 and 15 seconds to use, licence and author. With words: at most three that fit. With get: put that piece beside the film, with its licence.", json!({"words": {"type": "array", "items": {"type": "string"}, "description": "Feeling, use or instrument, like calm piano"}, "get": {"type": "string", "description": "Name of a piece"}, "out": {"type": "string", "description": "With get: path of the .mp3 to write, in the film's folder"}, "fetch": {"type": "boolean", "description": "Download the whole shelf once, for films made later without network"}}), json!([]), false),
        tool("state", "Where a film stands, under 1,500 characters: scenes, what is large, what moves when, open findings, notes, and what changed but was not looked at. Call it first when you take over a film or lost your memory of it.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("doubts", "The few places in this film that numbers do not answer, each with its question, in one picture.", json!({"film": film, "size": size}), json!(["film"]), true),
        tool("back", "The versions of a film kept at each check and render. Without version it lists them. With version the film goes back to it, with element only that element does.", json!({"film": film, "version": {"type": "integer"}, "element": {"type": "string", "description": "An id like #lid, or a scene's id"}}), json!(["film"]), false),
        tool("retell", "Do the large things you drew by hand read as what they are meant to be? Without answers: pictures without names or words, and the question to give a fresh copy of you that knows nothing of the film. With its answers: what each is meant as, and what it was seen as. A hint, not a mark.", json!({"film": film, "answers": {"type": "object", "description": "Like {\"1\": \"tea kettle\"}", "additionalProperties": {"type": "string"}}, "size": size}), json!(["film"]), true),
        tool("diff", "What changed in numbers: moved, larger, later, other colour, contrast. With new: two files. With film alone: since the version before; from and to are version numbers.", json!({"film": film, "from": {"type": "integer"}, "to": {"type": "integer"}, "old": film, "new": film}), json!([]), true),
        tool("stale", "Which videos no longer say what their data files say (<source> in the film, or the rows and languages they were made from): the old and the new value, the seconds where it is on screen or spoken, whether the film still fits after the change and how much has to be drawn. Also names numbers without a source, once.", json!({"folder": folder, "all": {"type": "boolean", "description": "Name the numbers without a source again"}}), json!(["folder"]), true),
        tool("refresh", "Make every video that stale names again, in a new folder beside the old ones. Draws only the changed seconds. Replaces and publishes nothing.", json!({"folder": folder, "out": {"type": "string", "description": "Folder for the new videos"}}), json!(["folder", "out"]), false),
        tool("render", "Make the video file. Do this last. Only changed seconds are drawn again.", json!({"film": film, "out": {"type": "string", "description": "Path of the video to write: .mp4, or .webm and .mov for a see-through film"}, "size": size, "draft": {"type": "boolean", "description": "Faster, lower quality"}, "set": set, "data": data, "row": row, "languages": words, "language": one}), json!(["film", "out"]), false),
        tool("embed", "The finished film as a folder with a small web player, ready for a website.", json!({"film": film, "out": {"type": "string", "description": "Folder to write"}, "live": {"type": "boolean", "description": "No video file: the browser draws the film itself"}, "size": size}), json!(["film", "out"]), false)
    ])
}

fn run(args: &[String]) -> (bool, String) {
    run_in(args, None)
}

fn run_in(args: &[String], place: Option<&Path>) -> (bool, String) {
    let done = std::env::current_exe().and_then(|me| {
        let mut c = Command::new(me);
        place.iter().for_each(|p| {
            c.current_dir(p);
        });
        c.args(args).output()
    });
    match done {
        Ok(o) => (o.status.success(), told(args, format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim())),
        Err(e) => (false, e.to_string()),
    }
}

fn told(args: &[String], text: &str) -> String {
    let spaced: Vec<&String> = args.iter().filter(|a| a.contains(' ') && text.contains(a.as_str())).collect();
    let mark = |i: usize| format!("\u{1}{i}\u{1}");
    let text = spaced.iter().enumerate().fold(text.to_string(), |t, (i, a)| t.replace(a.as_str(), &mark(i)));
    let code = args.first().is_some_and(|a| matches!(a.as_str(), "guide" | "schema" | "style" | "scene" | "parts" | "things" | "sets"));
    let text = crate::steps::spoken(&text, code);
    spaced.iter().enumerate().fold(text, |t, (i, a)| t.replace(&mark(i), a))
}

fn start(brief: &str, a: &Value) -> Value {
    let full = |p: &str| std::path::absolute(p).unwrap_or_else(|_| p.into());
    let file = full(brief);
    let place = file.parent().unwrap_or(Path::new("/")).to_path_buf();
    let mut v = vec!["start".to_string(), file.to_string_lossy().to_string()];
    if let Some(n) = a["number"].as_u64() {
        v.extend(["--film".into(), n.to_string()]);
    }
    if let Some(o) = a["out"].as_str().filter(|o| !o.is_empty()) {
        v.extend(["-o".into(), full(o).to_string_lossy().to_string()]);
    }
    let (ok, text) = run_in(&v, Some(&place).filter(|p| p.is_dir()).map(|p| p.as_path()));
    let text = if ok && a["out"].is_null() { format!("Written in {}\n{text}", place.display()) } else { text };
    json!({"content": [{"type": "text", "text": text}], "isError": !ok})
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

fn look(film: &str, times: &[f64], big: bool, size: &[String]) -> Result<Value, String> {
    let mut pictures = vec![];
    for (i, t) in times.iter().take(8).enumerate() {
        let file = std::env::temp_dir().join(format!("postyframes-{}-{i}.png", std::process::id()));
        let mut a = vec!["still".to_string(), film.into(), "--at".into(), t.to_string(), "-o".into(), file.to_string_lossy().into()];
        a.extend_from_slice(size);
        a.extend(big.then(|| "--big".to_string()));
        let (ok, text) = run(&a);
        if !ok {
            return Err(text);
        }
        let picture = image::open(&file).map_err(|e| e.to_string())?;
        let picture = if big { picture } else { picture.thumbnail(760, 960) };
        let _ = std::fs::remove_file(&file);
        let mut bytes = std::io::Cursor::new(vec![]);
        picture.write_to(&mut bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        pictures.push(json!({"type": "text", "text": format!("{t}s")}));
        pictures.push(json!({"type": "image", "data": base64(bytes.get_ref()), "mimeType": "image/png"}));
    }
    Ok(json!(pictures))
}

fn retell(film: &str, answers: &Value, size: &[String]) -> Value {
    let dir = std::env::temp_dir().join(format!("pictures-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let given = dir.join("a.json");
    let mut a = vec!["retell".to_string(), film.into()];
    if answers.is_object() {
        let _ = std::fs::write(&given, answers.to_string());
        a.extend(["--answers".to_string(), given.to_string_lossy().to_string()]);
    } else {
        a.extend(["-o".to_string(), dir.to_string_lossy().to_string()]);
    }
    a.extend_from_slice(size);
    let (ok, text) = run(&a);
    let mut out = vec![json!({"type": "text", "text": text})];
    if answers.is_object() {
        let _ = std::fs::remove_file(&given);
    } else {
        out.extend((1..=6).filter_map(|n| std::fs::read(dir.join(format!("{n}.png"))).ok()).map(|b| json!({"type": "image", "data": base64(&b), "mimeType": "image/png"})));
    }
    json!({"content": out, "isError": !ok})
}

fn doubts(film: &str, size: &[String]) -> Value {
    let file = std::env::temp_dir().join(format!("postyframes-{}-doubts.png", std::process::id()));
    let name = file.to_string_lossy().to_string();
    let mut a = vec!["doubts".to_string(), film.into(), "-o".into(), name.clone()];
    a.extend_from_slice(size);
    let (ok, text) = run(&a);
    let mut out = vec![json!({"type": "text", "text": text.replace(&name, "picture")})];
    if let Ok(b) = std::fs::read(&file) {
        out.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
        let _ = std::fs::remove_file(&file);
    }
    json!({"content": out, "isError": !ok})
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
    for k in ["on", "languages", "language"] {
        if let Some(x) = a[k].as_str() {
            v.extend([format!("--{k}"), x.into()]);
        }
    }
    if a["marks"] == true {
        v.push("--marks".into());
    }
    let times: Vec<String> = a["at"].as_array().map_or_else(|| vec![&a["at"]], |x| x.iter().collect()).into_iter().filter_map(Value::as_f64).take(4).map(|t| t.to_string()).collect();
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

fn place(a: &Value) -> Value {
    let file = std::env::temp_dir().join(format!("postyframes-{}-where.png", std::process::id()));
    let base = file.to_string_lossy().to_string();
    let mut v = vec!["where".to_string(), a["picture"].as_str().unwrap_or("").into(), "-o".into(), base.clone()];
    a["at"].as_f64().iter().for_each(|t| v.extend(["--at".to_string(), t.to_string()]));
    a["cell"].as_str().iter().for_each(|c| v.extend(["--cell".to_string(), c.to_string()]));
    let (ok, text) = run(&v);
    let mut out = vec![json!({"type": "text", "text": text.replace(&base, "picture")})];
    if let Ok(b) = std::fs::read(&file) {
        out.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
        let _ = std::fs::remove_file(&file);
    }
    json!({"content": out, "isError": !ok})
}

fn listen(film: &str, picture: bool, size: &[String]) -> Value {
    let file = std::env::temp_dir().join(format!("postyframes-{}-hear.png", std::process::id()));
    let base = file.to_string_lossy().to_string();
    let mut a = vec!["hear".to_string(), film.into(), "-o".into(), base.clone()];
    a.extend_from_slice(size);
    let (ok, text) = run(&a);
    let said: Vec<&str> = text.lines().filter(|l| !l.starts_with(&base)).collect();
    let mut out = vec![json!({"type": "text", "text": said.join("\n").trim_end()})];
    if let Some(b) = std::fs::read(&file).ok().filter(|_| picture) {
        out.push(json!({"type": "image", "data": base64(&b), "mimeType": "image/png"}));
    }
    let _ = std::fs::remove_file(&file);
    json!({"content": out, "isError": !ok})
}

fn call(p: &Value) -> Value {
    let a = &p["arguments"];
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| a[k].as_array().map_or_else(|| a[k].as_str().map(String::from).into_iter().collect(), |x| x.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>());
    let size: Vec<String> = a["size"].as_str().map_or(vec![], |v| vec!["--size".into(), v.into()]);
    let with = |mut v: Vec<String>| {
        v.extend(size.clone());
        for (k, x) in a["set"].as_object().into_iter().flatten() {
            v.extend(["--set".into(), format!("{k}={}", x.as_str().map_or(x.to_string(), str::to_string))]);
        }
        for k in ["data", "row"] {
            if !a[k].is_null() {
                v.extend([format!("--{k}"), a[k].as_str().map_or(a[k].to_string(), str::to_string)]);
            }
        }
        v
    };
    let more: Vec<String> = ["languages", "language"].iter().filter_map(|k| a[*k].as_str().map(|v| [format!("--{k}"), v.to_string()])).flatten().collect();
    let name = p["name"].as_str().unwrap_or("");
    let wrong = |text: String| json!({"content": [{"type": "text", "text": text}], "isError": true});
    let known = tools();
    if let Some(tool) = known.as_array().into_iter().flatten().find(|t| t["name"] == name) {
        let missing: Vec<&str> = tool["inputSchema"]["required"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|k| a[*k].is_null() && !(name == "look" && !a["film"].is_null())).collect();
        if !missing.is_empty() {
            return wrong(format!("{name} needs {}: {}", missing.join(" and "), missing.iter().filter_map(|k| tool["inputSchema"]["properties"][*k]["description"].as_str()).collect::<Vec<_>>().join(". ")));
        }
    }
    let args = match name {
        "guide" => ["guide".to_string(), s("part")].into_iter().filter(|x| !x.is_empty()).collect(),
        "start" => return start(&s("brief"), a),
        "library" => {
            let kind = s("kind");
            if !KINDS.contains(&kind.as_str()) {
                return wrong(format!("library has no kind \"{kind}\". There are: {}", KINDS.join(", ")));
            }
            let words = s("name").split_whitespace().map(String::from).collect::<Vec<_>>();
            kind.split(' ').map(String::from).chain(words).collect()
        }
        "things" | "sets" => std::iter::once(name.to_string()).chain(s("part").split_whitespace().map(String::from)).chain(s("name").split_whitespace().map(String::from)).collect(),
        "measure" => {
            let mut v = vec!["measure".to_string(), s("words")];
            for k in ["font_size", "font", "weight", "width"] {
                if !a[k].is_null() {
                    v.extend([format!("--{}", k.replace('_', "-")), a[k].as_str().map_or(a[k].to_string(), str::to_string)]);
                }
            }
            v
        }
        "embed" => with(["embed".to_string(), s("film"), "-o".into(), s("out")].into_iter().chain((a["live"] == true).then(|| "--live".to_string())).collect()),
        "schema" => ["schema".to_string(), s("part")].into_iter().filter(|x| !x.is_empty()).collect(),
        "palette" => std::iter::once("palette".to_string()).chain(a["colours"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(String::from))).collect(),
        "brand" => vec!["brand".into(), s("file")],
        "scene" => ["scene".to_string(), s("name")].into_iter().filter(|x| !x.is_empty()).collect(),
        "check" => with(["check".to_string(), s("film")].into_iter().chain(more).collect()),
        "stale" => ["stale".to_string(), s("folder")].into_iter().chain((a["all"] == true).then(|| "--all".to_string())).collect(),
        "refresh" => vec!["refresh".into(), s("folder"), "-o".into(), s("out")],
        "why" => {
            let mut v = vec!["why".into(), s("film")];
            v.extend(a["what"].as_str().map(String::from));
            v.extend(a["at"].as_f64().map(|t| ["--at".to_string(), t.to_string()]).into_iter().flatten());
            with(v)
        }
        "try" => {
            let mut v = vec!["try".into(), s("film")];
            v.extend(a["changes"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(String::from));
            v.extend(a["keep"].as_str().map(|k| ["--keep".to_string(), k.to_string()]).into_iter().flatten());
            with(v)
        }
        "apply" => {
            let mut v = vec!["apply".into(), s("film")];
            if a["back"].as_bool() == Some(true) {
                v.push("--back".into());
            } else {
                v.push(a["change"].as_str().map(String::from).or(a["change"].as_u64().map(|n| n.to_string())).unwrap_or_default());
            }
            with(v)
        }
        "facts" => with(["facts".to_string(), s("film")].into_iter().chain(a["at"].as_f64().map(|t| ["--at".to_string(), t.to_string()]).into_iter().flatten()).collect()),
        "motion" => with(vec!["motion".into(), s("film")]),
        "brief" => with(["brief".to_string(), s("brief"), s("film")].into_iter().chain(a["number"].as_u64().map(|n| ["--film".to_string(), n.to_string()]).into_iter().flatten()).collect()),
        "read" => with(vec!["read".into(), s("film")]),
        "glance" => with(vec!["glance".into(), s("film"), "--at".into(), a["at"].to_string().replace(['[', ']'], "")]),
        "state" => with(vec!["state".into(), s("film")]),
        "retell" => return retell(&s("film"), &a["answers"], &size),
        "doubts" => return doubts(&s("film"), &size),
        "diff" if !s("new").is_empty() => vec!["diff".into(), s("old"), s("new")],
        "diff" => ["diff".to_string(), s("film")].into_iter().chain(["from", "to"].iter().filter_map(|k| a[*k].as_u64()).map(|n| n.to_string())).collect(),
        "back" => ["back".to_string(), s("film")].into_iter().chain(a["version"].as_u64().map(|n| n.to_string())).chain((!s("element").is_empty()).then(|| s("element"))).collect(),
        "render" => {
            let mut v = with(vec!["render".into(), s("film"), "-o".into(), s("out")]);
            v.extend(more);
            if a["draft"] == true {
                v.push("--draft".into());
            }
            v
        }
        "parts" => vec!["parts".into()],
        "style" => with(vec!["style".into()]).into_iter().take(1).chain((!s("name").is_empty()).then(|| s("name"))).collect(),
        "voices" => a["fetch"].as_array().map_or(vec!["voices".into()], |l| ["fetch".to_string(), "voice".into()].into_iter().chain(l.iter().filter_map(|v| v.as_str().map(String::from))).collect()),
        "music" if a["fetch"] == true => vec!["fetch".into(), "music".into()],
        "music" if !s("get").is_empty() => {
            let mut v = vec!["music".into(), "get".into(), s("get")];
            if !s("out").is_empty() {
                v.extend(["-o".into(), s("out")]);
            }
            v
        }
        "music" => std::iter::once("music".to_string()).chain(list("words")).collect(),
        "icons" => std::iter::once("icons".to_string()).chain(list("words")).collect(),
        "hear" if !s("film").is_empty() => return listen(&s("film"), a["picture"] == true, &size),
        "hear" if s("recording").is_empty() || s("out").is_empty() => return json!({"content": [{"type": "text", "text": "give film, to hear a film or a file, or recording and out, to write down its words"}], "isError": true}),
        "hear" => vec!["hear".into(), s("recording"), "-o".into(), s("out")],
        "where" => return place(a),
        "look" => {
            let films: Vec<String> = list("films").into_iter().chain((!s("film").is_empty()).then(|| s("film"))).collect();
            if films.is_empty() {
                return json!({"content": [{"type": "text", "text": "which films? Give films as a list of paths"}], "isError": true});
            }
            if a["on"].is_string() || a["languages"].is_string() || a["around"].is_number() || a["marks"] == true {
                return close(&films[0], a, &size);
            }
            let times: Vec<f64> = a["at"].as_array().map_or_else(|| a["at"].as_f64().into_iter().collect(), |x| x.iter().filter_map(Value::as_f64).collect());
            if films.len() > 1 || times.is_empty() {
                return together(&films, &size);
            }
            return match look(&films[0], &times, a["big"] == true, &size) {
                Ok(c) => json!({"content": c, "isError": false}),
                Err(m) => json!({"content": [{"type": "text", "text": m}], "isError": true}),
            };
        }
        _ => {
            let names: Vec<&str> = known.as_array().into_iter().flatten().filter_map(|t| t["name"].as_str()).collect();
            return wrong(format!("there is no tool called \"{name}\". {}", crate::steps::nearest(name, &names).map_or_else(|| format!("There are: {}", names.join(", ")), |k| format!("Did you mean {k}?"))));
        }
    };
    let (ok, text) = run(&args);
    json!({"content": [{"type": "text", "text": text}], "isError": !ok && !matches!(name, "check" | "brief" | "stale")})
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
                    "initialize" => Ok(json!({"protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": {"tools": {}}, "serverInfo": {"name": "postyframes", "version": env!("CARGO_PKG_VERSION")}, "instructions": "Make videos from HTML and CSS. Read guide first; with a written brief, call start next. Write all film files, read facts and look at them together, fix everything in one edit, then render. In every answer, check(film: a.html) means: call the tool check with film set to a.html."})),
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
