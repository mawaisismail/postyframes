mod artwork;
mod bodies;
mod brief;
mod check;
mod clear;
mod clip;
mod css;
mod draw;
mod film;
mod formula;
mod h264;
mod hear;
mod icons;
mod lens;
mod lottie;
mod moves;
mod mcp;
mod named;
mod parts;
mod physics;
mod preview;
mod render;
mod reuse;
mod scenery;
mod script;
mod see;
mod sets;
mod sound;
mod stage;
mod steps;
mod style;
mod tell;
mod things;
mod vector;
mod model;
mod known;
mod world;

use film::{Film, Kind, Problem};
use serde_json::json;
use std::{path::{Path, PathBuf}, process::ExitCode, time::Instant};

const HELP: &str = "postyframes <command> <film.html>

Start with `postyframes guide`. With a written brief: `postyframes start brief.md` next. Then write, check, look, render.

Begin
  guide                             how to write a film. guide 3d, guide falls, guide sound, guide data: a chapter more, when the film needs it
  start   brief.md                  a first film for each film of a written brief (film1.html, film2.html …): size,
                                    colours, every word large and timed. One film: --film 2 -o name.html
  style   [name]                    finished films in three styles, to learn from

Find
  things  [word]                    drawn objects for an <svg>. things 3d [word]: ready 3D objects for a <world>
  sets    [name]                    ready places for a <world>
  parts                             ready-made parts: charts, steps, phones, endings
  scene   [name]                    ready-made scenes to start from
  icons   <word> [word ...]         find one of the built-in icons
  schema                            the film format as JSON: every tag, attribute and allowed word
                                    schema 3d: the same for what goes inside <world>
  palette #hex #hex #hex            which of the brief's colours can carry words on which ground
  measure 'words' --font-size 90    how wide words come out, before you place them: --font 'Instrument Serif', --weight 800,
                                    and --width 920 gives the size that fills that width
  brand   harbor.brand              what a brand file holds (colours, font, feel, name, notes). A film that names it starts on-brand
  hear    talk.mp4 -o talk.json     write down the spoken words and when each is said

Ask, in words and numbers
  check   film.html                 find mistakes in every frame, without rendering
  brief   brief.md film.html        is every word of the brief on screen, in order, and does each movement happen
  motion  film.html                 what moves, when and how, in words: read it before looking at pictures
  facts   film.html                 the film in numbers at the moments that matter: place, size, speed, contrast, what lies on what,
                                    what changed, and the value that would fix it. Read it before any picture. --at 2.5: one moment
  read    film.html                 every line of words: when it shows, how long, how large, and whether that is enough to read it
  glance  film.html --at 2.5        the layout of a moment as a small text map: no picture to open
  hear    film.html -o sound.png    hear the film without rendering it: what sounds when, how loud, what is on screen at that
                                    moment, voice against music, silence, mistakes. -o adds a picture of the sound.
                                    Also for a finished film.mp4 or music.wav
  diff    old.html new.html         what an edit changed, and what it left alone

See
  look    a.html b.html -o look.png     check films and show them all in one picture
  sheet   film.html -o sheet.png    the 12 moments that matter in one picture, each with its time and a fact
                                    --around 3.2 --over 1: 8 pictures of one movement and the path of what moves (--on '#cup' follows it)
  still   film.html --at 2.5 -o a.png   one picture. Several: --at 1,2.5,4 (960 px on the long side; --big for every pixel)
                                    --on '#cup' or --on 'Order by 11': only that, at full size. --marks: what check found, as numbered boxes
  preview film.html                 watch it in the browser while you edit

Finish
  render  film.html -o film.mp4     make the video. Only changed seconds are drawn again
  embed   film.html -o folder       the video with a small web player, ready to put on a website
                                    --live: no video file, the browser draws the film itself

Set up
  mcp                               let an AI agent use all of this over MCP
  codec [get|on|off|remove|license] render a silent .mp4 with no ffmpeg: get downloads Cisco's OpenH264 encoder once
  version                           which version this is

Options: --json for check, facts and diff. --draft and --no-blur for render. --light renders with under 300 MB of memory, about half as fast. --big for a larger sheet.
A film with background: transparent becomes a see-through video with -o film.webm (web) or film.mov (editors).
--format webm does that for several films. --part 1/4 draws a quarter of a film, to share it between machines.
--size 1080x1080 makes the same film in another shape.
look, check and render take several films. Then render's -o is a folder.
{{name}} in a film is a value: --set name=Ada fills it, --data rows.csv renders one video for each row (-o out/{name}.mp4), --row 2 picks one.
check exits with 1 when it finds errors.";

const SCENES: [(&str, &str, &str); 10] = [
    ("hook", "the opening: a few huge words that rise one by one", include_str!("../scenes/hook.html")),
    ("number", "one big number that counts up, with a ring", include_str!("../scenes/number.html")),
    ("steps", "three steps that arrive one after another", include_str!("../scenes/steps.html")),
    ("compare", "the old way and the new way, split across the frame", include_str!("../scenes/compare.html")),
    ("chat", "a message and its answer, typed like a chat", include_str!("../scenes/chat.html")),
    ("product", "a screen of your product in a phone", include_str!("../scenes/product.html")),
    ("quote", "a sentence from a person, word by word", include_str!("../scenes/quote.html")),
    ("list", "a checklist whose ticks draw themselves", include_str!("../scenes/list.html")),
    ("chart", "a line that draws itself over time", include_str!("../scenes/chart.html")),
    ("close", "the ending: a logo, one line and where to go", include_str!("../scenes/close.html")),
];

const STYLES: [(&str, &str, &str); 3] = [
    ("bright", "white and one strong colour, for apps and services", include_str!("../styles/bright.html")),
    ("paper", "warm paper, one drawn object that stays and changes, for food, craft and how-to", include_str!("../styles/paper.html")),
    ("poster", "huge words on loud colours, for events, sales and openings", include_str!("../styles/poster.html")),
];

fn gallery() -> String {
    let all: Vec<String> = SCENES.iter().enumerate().map(|(i, s)| if i == 0 { s.2.to_string() } else { s.2.replacen("<scene ", &format!("<scene enter=\"{}\" ", ["fade 0.4s", "push 0.5s", "lift 0.6s", "wipe 0.6s", "zoom 0.6s"][i % 5]), 1) }).collect();
    include_str!("../scenes/film.html").replace("<!-- scenes -->", all.join("\n").trim_end())
}

struct Args {
    files: Vec<String>,
    json: bool,
    big: bool,
    draft: bool,
    light: bool,
    blur: bool,
    at: Vec<f64>,
    out: Option<String>,
    size: Option<(u32, u32)>,
    format: String,
    part: Option<(usize, usize)>,
    set: Vec<(String, String)>,
    data: Option<String>,
    row: Option<usize>,
    live: bool,
    film: Option<usize>,
    on: Option<String>,
    around: Option<f64>,
    over: f64,
    marks: bool,
}

fn args() -> Result<Args, String> {
    let mut a = Args { files: vec![], json: false, big: false, draft: false, light: false, blur: true, at: vec![], out: None, size: None, format: "mp4".into(), part: None, set: vec![], data: None, row: None, live: false, film: None, on: None, around: None, over: 1.0, marks: false };
    let mut it = std::env::args().skip(2);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--json" => a.json = true,
            "--big" => a.big = true,
            "--live" => a.live = true,
            "--film" => a.film = Some(it.next().and_then(|v| v.parse().ok()).ok_or("--film needs a number, like --film 2")?),
            "--on" => a.on = Some(it.next().ok_or("--on needs an id or words, like --on '#cup' or --on 'Order by 11'")?),
            "--around" => a.around = Some(it.next().and_then(|v| v.trim_end_matches('s').parse().ok()).ok_or("--around needs a time in seconds, like --around 3.2")?),
            "--over" => a.over = it.next().and_then(|v| v.trim_end_matches('s').parse().ok()).filter(|v| *v > 0.0).ok_or("--over needs a length in seconds, like --over 0.5")?,
            "--marks" => a.marks = true,
            "--draft" => a.draft = true,
            "--light" => a.light = true,
            "--no-blur" => a.blur = false,
            "--at" => {
                let v = it.next().ok_or("--at needs a time in seconds")?;
                a.at = v.split(',').map(|t| t.trim().trim_end_matches('s').parse().map_err(|_| format!("\"{t}\" is not a time"))).collect::<Result<_, _>>()?;
            }
            "--size" => {
                let v = it.next().ok_or("--size needs a size, like --size 1080x1080")?;
                a.size = Some(v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or(format!("\"{v}\" is not a size. Use 1080x1080"))?);
            }
            "--format" => {
                a.format = it.next().ok_or("--format needs mp4, webm or mov")?;
                if !["mp4", "webm", "mov"].contains(&a.format.as_str()) {
                    return Err(format!("\"{}\" is not a video format here. Use mp4, webm or mov", a.format));
                }
            }
            "--part" => {
                let v = it.next().ok_or("--part needs a share of the work, like --part 1/4")?;
                a.part = Some(v.split_once('/').and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?))).filter(|(k, n): &(usize, usize)| *k >= 1 && k <= n).ok_or(format!("\"{v}\" is not a share. Use --part 1/4"))?);
            }
            "--set" => {
                let v = it.next().ok_or("--set needs name=value, like --set city=Lahore")?;
                let (k, v) = v.split_once('=').ok_or(format!("\"{v}\" has no =. Use --set city=Lahore"))?;
                a.set.push((k.trim().to_string(), v.to_string()));
            }
            "--data" => a.data = Some(it.next().ok_or("--data needs a .csv or .json file with one row for each film")?),
            "--row" => a.row = Some(it.next().and_then(|v| v.parse().ok()).filter(|n| *n >= 1).ok_or("--row needs the number of a row, from 1")?),
            "-o" | "--out" => a.out = Some(it.next().ok_or("-o needs a file name")?),
            x if x.starts_with('-') => return Err(steps::no_option(x)),
            _ => a.files.push(x),
        }
    }
    Ok(a)
}

fn rows(file: &str) -> Result<Vec<Vec<(String, String)>>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
    if file.to_ascii_lowercase().ends_with(".json") {
        let all: Vec<serde_json::Map<String, serde_json::Value>> = serde_json::from_str(&text).map_err(|e| format!("{file} must be a list of objects, like [{{\"name\": \"Ada\"}}]: {e}"))?;
        return Ok(all.into_iter().map(|o| o.into_iter().map(|(k, v)| (k, v.as_str().map_or(v.to_string(), str::to_string))).collect()).collect());
    }
    let mut lines: Vec<Vec<String>> = vec![];
    let (mut cell, mut line, mut quoted) = (String::new(), vec![], false);
    let mut it = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cell.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => line.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                line.push(std::mem::take(&mut cell));
                lines.push(std::mem::take(&mut line));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !line.is_empty() {
        line.push(cell);
        lines.push(line);
    }
    lines.retain(|l| l.iter().any(|c| !c.trim().is_empty()));
    let head = lines.first().cloned().ok_or(format!("{file} is empty. The first line names the columns"))?;
    Ok(lines[1..].iter().map(|l| head.iter().zip(l).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()).collect())
}

fn show(p: &Problem) -> String {
    let time = p.time.map_or(String::new(), |(a, b)| if b - a < 0.005 { format!(" at {a:.2}s") } else { format!(" {a:.2}s–{b:.2}s") });
    format!("{} {} [{}{}] {}", if p.error { "error  " } else { "warning" }, p.code, p.place, time, p.text)
}

fn report(list: &[Problem], json: bool, head: &str) {
    let errors = list.iter().filter(|p| p.error).count();
    if json {
        let items: Vec<_> = list.iter().map(|p| json!({"level": if p.error { "error" } else { "warning" }, "code": p.code, "where": p.place, "from": p.time.map(|t| (t.0 * 100.0).round() / 100.0), "to": p.time.map(|t| (t.1 * 100.0).round() / 100.0), "message": p.text})).collect();
        println!("{}", json!({"ok": errors == 0, "errors": errors, "warnings": list.len() - errors, "problems": items}));
        return;
    }
    list.iter().for_each(|p| println!("{}", show(p)));
    let n = list.len() - errors;
    println!("{head}: {errors} error{}, {n} warning{}", if errors == 1 { "" } else { "s" }, if n == 1 { "" } else { "s" });
    if n > 0 {
        println!("A viewer notices what a warning names. Fix each one, unless the brief asks for exactly that.");
    }
}

fn open(path: &str, json: bool, size: Option<(u32, u32)>) -> Result<Option<Film>, String> {
    let (film, problems) = film::load(Path::new(path), size)?;
    if problems.is_empty() {
        return Ok(Some(film));
    }
    report(&problems, json, "The film can't be read yet");
    if !json {
        chapter_3d(path, size);
    }
    Ok(None)
}

fn chapter_3d(path: &str, size: Option<(u32, u32)>) {
    if film::source(Path::new(path), size).is_ok_and(|s| s.contains("<world")) {
        println!("3D: `postyframes guide 3d` is the chapter about <world>, `postyframes schema 3d` lists its tags");
    }
}

fn moments(film: &Film) -> Vec<f64> {
    (0..12).map(|i| if i == 0 { 0.0 } else { film.dur * (i as f64 + 0.4) / 12.0 }).collect()
}

fn read(film: &Film) -> (String, bool, [Option<(String, f64, f64)>; 2]) {
    let frame = vello_cpu::kurbo::Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let short = film.w.min(film.h) as f64;
    let mut lines: Vec<((usize, usize, usize), String, f64, f64, f64, f64)> = vec![];
    let mut busy: Vec<(f64, usize)> = vec![];
    let step = 0.1;
    let mut t = 0.0;
    while t < film.dur {
        let shot = draw::shot(film, t);
        let mut now: Vec<((usize, usize, usize), String, f64, f64)> = vec![];
        for f in &shot.facts {
            let n = &film.scenes[f.scene].nodes[f.node];
            match &n.kind {
                Kind::Text(x) if f.opacity > 0.3 && !f.ink.is_empty() && f.rect.intersect(frame).area() > f.rect.area() * 0.5 => {
                    now.push(((f.scene, f.node, usize::MAX), x.words.clone(), x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale, f.ink.iter().copied().reduce(|a, b| a.union(b)).map_or(0.0, |r| r.area())));
                }
                Kind::Drawing(d) => {
                    for w in f.words.iter().filter(|w| w.3 > 0.3 && w.1.intersect(frame).area() > w.1.area() * 0.5) {
                        if let Some(said) = &d.pieces[w.0].word {
                            now.push(((f.scene, f.node, w.0), said.0.clone(), w.1.height() * 0.8, w.1.area()));
                        }
                    }
                }
                _ => {}
            }
        }
        busy.push((t, now.iter().map(|n| n.1.split_whitespace().filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 1).count()).sum()));
        for (key, said, size, area) in now {
            let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
            if said.is_empty() {
                continue;
            }
            match lines.iter_mut().find(|l| l.0 == key) {
                Some(l) => (l.3, l.4, l.5) = (l.3 + step, l.4.max(size), l.5.max(area)),
                None => lines.push((key, said, t, step, size, area)),
            }
        }
        t += step;
    }
    let mut out = String::new();
    let mut fine = true;
    for (_, said, at, held, size, _) in &lines {
        let count = said.split_whitespace().count() as f64;
        let need = (0.3 + 0.25 * count).max(0.8);
        let mut notes = vec![];
        if *held + 0.05 < need {
            notes.push(format!("needs {need:.1} s to be read"));
        }
        if *size < short * 0.028 {
            notes.push(format!("{:.0} px is too small on a phone, use {:.0} px or more", size, short * 0.035));
        }
        fine &= notes.is_empty();
        out += &format!("{}  \"{}\" from {at:.1} s, on screen {held:.1} s, {size:.0} px{}\n", if notes.is_empty() { "ok     " } else { "warning" }, said.chars().take(48).collect::<String>(), if notes.is_empty() { String::new() } else { format!(": {}", notes.join("; ")) });
    }
    if let Some((at, most)) = busy.iter().copied().max_by_key(|b| b.1).filter(|b| b.1 > 14) {
        fine = false;
        out += &format!("warning  {most} words are on screen together at {at:.1} s: a viewer reads about 4 words a second, show fewer at once\n");
    }
    if lines.is_empty() {
        out += "no words in this film\n";
    }
    let last = lines.iter().filter(|l| l.1.chars().filter(|c| c.is_alphabetic()).count() > 1 && l.2 + l.3 >= film.dur - 0.6).max_by(|a, b| a.4.total_cmp(&b.4)).filter(|l| lines.len() > 1 && l.5 < film.w as f64 * film.h as f64 * 0.08).map(|l| (l.1.clone(), l.2, l.4));
    let open = lines.iter().filter(|l| l.1.chars().filter(|c| c.is_alphabetic()).count() > 1 && l.2 <= 1.0).max_by(|a, b| a.4.total_cmp(&b.4)).map(|l| (l.1.clone(), l.2, l.4));
    (out, fine, [last, open])
}

fn glance(film: &Film, t: f64) -> Result<String, String> {
    let t = t.clamp(0.0, film.dur - 0.01);
    let (w, h) = (film.w as usize, film.h as usize);
    let px = render::over_grey(draw::Canvas::new(film).average(film, t, 1, 0.0));
    let at = |x: usize, y: usize| [px[(y * w + x) * 4], px[(y * w + x) * 4 + 1], px[(y * w + x) * 4 + 2]];
    let mut seen: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for y in (0..h).step_by(6) {
        for x in (0..w).step_by(6) {
            *seen.entry(at(x, y).map(|v| v / 16)).or_default() += 1;
        }
    }
    let ground = seen.iter().max_by_key(|x| x.1).map_or([8; 3], |x| x.0.map(|v| v * 16 + 8));
    let cols = if w > h { 32 } else if w == h { 22 } else { 14 };
    let cell = w as f64 / cols as f64;
    let rows = ((h as f64 / (cell * 2.0)).round() as usize).max(4);
    let tall = h as f64 / rows as f64;
    let mut map = vec![vec!['.'; cols]; rows];
    let mut full = 0;
    for (r, row) in map.iter_mut().enumerate() {
        for (c, spot) in row.iter_mut().enumerate() {
            let (mut n, mut hit) = (0, 0);
            for y in ((r as f64 * tall) as usize..(((r + 1) as f64 * tall) as usize).min(h)).step_by(4) {
                for x in ((c as f64 * cell) as usize..(((c + 1) as f64 * cell) as usize).min(w)).step_by(4) {
                    n += 1;
                    hit += usize::from((0..3).any(|i| (at(x, y)[i] as i32 - ground[i] as i32).abs() > 28));
                }
            }
            let share = hit as f64 / n.max(1) as f64;
            *spot = if share < 0.06 { '.' } else if share < 0.45 { ':' } else { '#' };
            full += usize::from(share >= 0.06);
        }
    }
    let shot = draw::shot(film, t);
    let mut legend = vec![];
    for f in &shot.facts {
        let n = &film.scenes[f.scene].nodes[f.node];
        let size = if let Kind::Text(x) = &n.kind { x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale } else { 0.0 };
        let Some(ink) = f.ink.iter().copied().reduce(|a, b| a.union(b)).filter(|_| size > 0.0 && f.opacity > 0.3) else { continue };
        if legend.len() >= 26 || ink.x1 < 0.0 || ink.y1 < 0.0 || ink.x0 > w as f64 || ink.y0 > h as f64 {
            continue;
        }
        let letter = (b'A' + legend.len() as u8) as char;
        for (r, row) in map.iter_mut().enumerate() {
            for (c, spot) in row.iter_mut().enumerate() {
                let (x, y) = ((c as f64 + 0.5) * cell, (r as f64 + 0.5) * tall);
                if x >= ink.x0 - cell * 0.5 && x <= ink.x1 + cell * 0.5 && y >= ink.y0 - tall * 0.5 && y <= ink.y1 + tall * 0.5 {
                    *spot = letter;
                }
            }
        }
        let edge = ink.x0.min(ink.y0).min(w as f64 - ink.x1).min(h as f64 - ink.y1);
        legend.push(format!("{letter} {} {:.0}px{}", n.label, size, if edge < w.min(h) as f64 * 0.03 { ", at the edge" } else { "" }));
    }
    let side = |from: usize, to: usize, across: bool| {
        let cells: Vec<char> = if across { map.iter().flat_map(|r| r[from..to].to_vec()).collect() } else { map[from..to].concat() };
        cells.iter().filter(|c| **c != '.').count() as f64 / cells.len().max(1) as f64
    };
    let mut empty = vec![];
    for (name, share) in [("left third", side(0, cols / 3, true)), ("right third", side(cols - cols / 3, cols, true)), ("top third", side(0, rows / 3, false)), ("bottom third", side(rows - rows / 3, rows, false))] {
        if share < 0.05 {
            empty.push(name);
        }
    }
    let body: String = map.iter().map(|r| r.iter().collect::<String>() + "\n").collect();
    Ok(format!("{t:.1} s  {:.0}% of the frame is used{}\n{body}{}\n", full as f64 / (rows * cols) as f64 * 100.0, if empty.is_empty() { String::new() } else { format!(", empty: {}", empty.join(", ")) }, if legend.is_empty() { "no words".to_string() } else { legend.join("  ") }))
}

fn used(full: &image::RgbaImage) -> f64 {
    let k = 540.0 / full.width().max(full.height()) as f64;
    let (w, h) = (((full.width() as f64 * k).round() as u32).max(24), ((full.height() as f64 * k).round() as u32).max(24));
    let grey = image::DynamicImage::ImageRgba8(image::imageops::resize(full, w, h, image::imageops::FilterType::Triangle)).to_luma8();
    let edge = |x: u32, y: u32| {
        let v = grey.get_pixel(x, y).0[0] as i32;
        (x + 1 < w && (grey.get_pixel(x + 1, y).0[0] as i32 - v).abs() > 12) || (y + 1 < h && (grey.get_pixel(x, y + 1).0[0] as i32 - v).abs() > 12) || (x > 0 && (grey.get_pixel(x - 1, y).0[0] as i32 - v).abs() > 12) || (y > 0 && (grey.get_pixel(x, y - 1).0[0] as i32 - v).abs() > 12)
    };
    let mut busy = 0;
    for r in 0..12 {
        for c in 0..12 {
            let (x0, x1, y0, y1) = (c * w / 12, (c + 1) * w / 12, r * h / 12, (r + 1) * h / 12);
            let edges = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|(x, y)| edge(*x, *y)).count();
            if edges as f64 >= 0.01 * ((x1 - x0) * (y1 - y0)) as f64 {
                busy += 1;
            }
        }
    }
    busy as f64 / 144.0
}

fn page(film: &Film, times: &[f64]) -> Result<(image::RgbaImage, f64), String> {
    let columns = if film.w > film.h { 3 } else { 6 }.min(times.len());
    let wide = (920 / columns) as u32;
    let high = (wide as f64 * film.h as f64 / film.w as f64).round() as u32;
    let rows = times.len().div_ceil(columns) as u32;
    let mut page = image::RgbaImage::from_pixel(columns as u32 * (wide + 8) + 8, rows * (high + 8) + 8, image::Rgba([128, 128, 128, 255]));
    let mut canvas = draw::Canvas::new(film);
    let mut fill = 0.0;
    for (i, t) in times.iter().enumerate() {
        let px = render::over_grey(canvas.average(film, t.min(film.dur - 0.01), 1, 0.0));
        let full = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
        fill += used(&full) / times.len().max(1) as f64;
        let small = image::imageops::resize(&full, wide, high, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut page, &small, (8 + (i % columns) as u32 * (wide + 8)) as i64, (8 + (i / columns) as u32 * (high + 8)) as i64);
    }
    Ok((page, fill))
}

fn numbered(list: &[Problem]) {
    list.iter().enumerate().for_each(|(i, p)| println!("{}  {}", i + 1, show(p)));
}

fn check_one(file: &str, json: bool, size: Option<(u32, u32)>, number: bool, quiet: bool) -> Result<Option<(Film, bool, Vec<Problem>)>, String> {
    let start = Instant::now();
    let Some(film) = open(file, json, size)? else { return Ok(None) };
    let _small = clip::Small::on();
    let mut list = check::check(&film);
    let [closing, opening] = read(&film).2;
    if let Some((said, at, size)) = opening.filter(|l| film.dur >= 4.0 && l.2 < film.w.min(film.h) as f64 * 0.12) {
        let place = film.scenes.first().map_or(String::new(), |s| s.id.clone());
        list.push(film::Problem { error: false, code: "small-open", text: format!("the opening words \"{}\" are {size:.0} px. Films whose first words are small are rated lower on the first second: about {:.0} px here, or as large as the width allows", said.chars().take(40).collect::<String>(), film.w.min(film.h) as f64 * 0.17), place, time: Some((at, at)) });
    }
    if let Some((said, at, size)) = closing.filter(|l| film.dur >= 4.0 && l.2 < film.w.min(film.h) as f64 * 0.16) {
        let place = film.scenes.iter().rfind(|s| s.start <= at).map_or(String::new(), |s| s.id.clone());
        list.push(film::Problem { error: false, code: "small-close", text: format!("the closing words \"{}\" are {size:.0} px. They are the largest words of the close. In well rated films the close is large: about {:.0} px here, or as large as the width allows, on two lines if the name is long", said.chars().take(40).collect::<String>(), film.w.min(film.h) as f64 * 0.2), place, time: Some((at, at)) });
    }
    let asked = Path::new(file).parent().unwrap_or(Path::new("")).join("brief.md");
    if let (Ok(text), Ok(src)) = (std::fs::read_to_string(&asked), film::source(Path::new(file), size)) {
        let pick = Path::new(file).file_stem().and_then(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok());
        list.extend(brief::problems(&film, &src, &text, pick));
    }
    let n = (film.dur * film.fps as f64).round();
    let took = start.elapsed().as_secs_f64() * 1000.0;
    let fine = !list.iter().any(|p| p.error);
    let times = moments(&film);
    let sheet = if fine && film.dur >= 3.0 { page(&film, &times).ok() } else { None };
    if let Some((_, fill)) = sheet.as_ref().filter(|s| s.1 < 0.4) {
        let text = format!("only {:.0}% of the frame has something in it, averaged over the film. Films that fill half of the frame or more are rated clearly better. Make the main thing bigger, and put something in the empty parts", fill * 100.0);
        list.push(Problem { error: false, code: "empty", text, place: film.scenes.first().map_or(String::new(), |s| s.id.clone()), time: None });
    }
    if film.dur >= 3.0 {
        use rayon::prelude::*;
        let at: Vec<f64> = (2..).map(|i| i as f64 * 0.25).take_while(|t| *t < film.dur - 0.2).collect();
        let fill: Vec<f64> = at
            .par_iter()
            .map_init(|| draw::Canvas::new(&film), |c, t| image::RgbaImage::from_raw(film.w as u32, film.h as u32, render::over_grey(c.average(&film, *t, 1, 0.0))).map_or(1.0, |i| used(&i)))
            .collect();
        let seams: Vec<(f64, &str)> = film.scenes.iter().skip(1).flat_map(|s| [-0.1, 0.0, 0.1, 0.2, 0.3].map(|d| (s.start + d, s.id.as_str()))).filter(|x| x.0 > 0.3 && x.0 < film.dur - 0.2).collect();
        let bare: Vec<f64> = seams
            .par_iter()
            .map_init(|| draw::Canvas::new(&film), |c, x| image::RgbaImage::from_raw(film.w as u32, film.h as u32, render::over_grey(c.average(&film, x.0, 1, 0.0))).map_or(1.0, |i| used(&i)))
            .collect();
        let mut told: Vec<&str> = vec![];
        for ((t, id), _) in seams.iter().zip(&bare).filter(|x| *x.1 < 0.02) {
            if !told.contains(id) {
                told.push(id);
                let text = format!("the frame is completely empty at {t:.1} s, where {id} begins. Have its main thing there from its first frame, or keep the picture before it until the next has arrived");
                list.push(Problem { error: true, code: "blank", text, place: id.to_string(), time: Some((*t, *t)) });
            }
        }
        let mut spans: Vec<(f64, f64, f64)> = vec![];
        for (t, f) in at.iter().zip(&fill).filter(|x| *x.1 < 0.2) {
            match spans.last_mut() {
                Some(s) if t - s.1 < 0.3 => (s.1, s.2) = (*t, s.2.min(*f)),
                _ => spans.push((*t, *t, *f)),
            }
        }
        if let Some(low) = spans.iter().map(|s| s.2).reduce(f64::min) {
            let when = spans.iter().take(4).map(|s| if s.1 > s.0 { format!("{:.1}–{:.1} s", s.0, s.1 + 0.25) } else { format!("{:.1} s", s.0) }).collect::<Vec<_>>().join(", ");
            let text = format!("the frame is almost empty at {when}: only {:.0}% of it has something in it. Keep the last thing on screen until the next has arrived, or bring the next in earlier and bigger", low * 100.0);
            list.push(Problem { error: false, code: "sparse", text, place: film.scenes.first().map_or(String::new(), |s| s.id.clone()), time: Some((spans[0].0, spans[spans.len() - 1].1)) });
        }
    }
    let (sounds, line) = hear::problems(&film);
    list.extend(sounds);
    if quiet {
        return Ok(Some((film, fine, list)));
    }
    let errors = list.iter().filter(|p| p.error).count();
    let head = format!("{file}: {n} frames checked in {took:.0} ms, film length {:.2} s", film.dur);
    if number {
        numbered(&list);
        println!("{head}: {errors} error{}, {} warning{}", if errors == 1 { "" } else { "s" }, list.len() - errors, if list.len() - errors == 1 { "" } else { "s" });
        return Ok(Some((film, fine, list)));
    }
    report(&list, json, &head);
    if !json {
        let told = tell::tell(&film);
        let end: Vec<&str> = told.lines().skip_while(|l| !l.is_empty()).filter(|l| !l.is_empty()).collect();
        println!("Movement: {}", end.join(" ").replace("Something moves during ", "moving ").replace(" of the film.", ";").replace(" things enter: ", " enter, ").replace(" only fade in, ", " fade only, ").replace(" appear with no movement.", " with no movement;").replace("Nothing moves: ", "still "));
        if !line.is_empty() {
            println!("{line} {file}");
        }
    }
    if !json {
        chapter_3d(file, size);
    }
    if let Some((p, _)) = sheet.filter(|_| !json) {
        let home = Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes");
        let to = home.join(format!("{}-sheet.png", Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy())));
        if std::fs::create_dir_all(&home).is_ok() && image::DynamicImage::ImageRgba8(p).to_rgb8().save(&to).is_ok() {
            println!("Sheet: {}  ({} s, left to right, then down)", to.display(), times.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(" "));
        }
    }
    Ok(Some((film, fine, list)))
}

fn render_one(film: &Film, file: &str, out: &str, a: &Args) -> Result<(), String> {
    let start = Instant::now();
    let home = Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes");
    let errors = {
        let _small = clip::Small::on();
        check::check(film).into_iter().filter(|p| p.error).count()
    };
    let d = render::render(film, Path::new(out), &home, &render::Set { blur: a.blur, draft: a.draft, light: a.light, part: a.part })?;
    if let Some((k, n)) = a.part {
        println!("part {k} of {n} is in {}: made {} pieces. When all parts are there, run the same command without --part", home.display(), d.made);
        return Ok(());
    }
    println!("{out}  {:.1}s of film in {:.2}s. Made {} of {} pieces, drew {} of {} frames", film.dur, start.elapsed().as_secs_f64(), d.made, d.pieces, d.drawn, d.frames);
    if errors > 0 {
        println!("This film has {errors} error{}. Run: postyframes check {file}", if errors == 1 { "" } else { "s" });
    }
    let sheet = home.join(format!("{}-sheet.png", Path::new(out).file_stem().map_or("film".into(), |s| s.to_string_lossy())));
    let (whole, _) = page(film, &moments(film))?;
    std::fs::create_dir_all(&home).map_err(|e| format!("can't make {}: {e}", home.display()))?;
    image::DynamicImage::ImageRgba8(whole).to_rgb8().save(&sheet).map_err(|e| format!("can't write {}: {e}", sheet.display()))?;
    println!("Look at the whole film before you hand it over: {}", sheet.display());
    Ok(())
}

fn look(a: &Args) -> Result<bool, String> {
    if a.files.is_empty() {
        return Err("which films? Give one or more .html files".into());
    }
    let (mut strips, mut fine, mut broken) = (vec![], true, vec![]);
    for f in &a.files {
        let Some((film, good, list)) = check_one(f, false, a.size, true, false)? else {
            fine = false;
            broken.push(f.as_str());
            continue;
        };
        fine &= good;
        if !good {
            broken.push(f);
        }
        let many = a.files.len() > 1;
        let most = if !many { 12 } else if film.w == film.h { 6 } else { 8 };
        let own: Vec<f64> = a.at.iter().copied().filter(|t| *t < film.dur).collect();
        let seen = see::facts(&film, most, &own)?;
        if many {
            println!("  moments: {}. Exact numbers for each: postyframes facts {f}", seen.whys.join(" | "));
            seen.text.split_once("\nOutside").inspect(|t| print!("Outside{}", t.1));
        } else {
            print!("\n{}", seen.text);
        }
        let story = see::sheet(&film, &seen, a.big && !many, many)?;
        let marks = if a.at.is_empty() { see::marked(&film, &list, if film.w > film.h { 2 } else { 4 }, |p| !many || p.error || matches!(p.code, "busy" | "crowded" | "off-centre" | "overlap" | "covered" | "contrast" | "words-over-3d" | "cut-3d" | "cut-start" | "cut-close")) } else { vec![] };
        let far = if film.w > film.h { 744 } else { 368 };
        let boxes = marks.iter().map(|m| see::draw_marks(&film, &list, m, far)).collect::<Result<Vec<_>, _>>()?;
        let more = boxes.first().map_or(0, |b| b.height() + 8);
        let mut strip = image::RgbaImage::from_pixel(story.width(), story.height() + more, image::Rgba([44, 46, 50, 255]));
        image::imageops::replace(&mut strip, &story, 0, 0);
        for (i, b) in boxes.iter().enumerate() {
            image::imageops::replace(&mut strip, b, (8 + i as u32 * (far + 8)) as i64, story.height() as i64);
        }
        if !marks.is_empty() {
            println!("  last row of the picture: boxes with the numbers of the list above, {}", marks.iter().map(|m| format!("{:.2} s ({})", m.t, m.on.iter().map(|o| (o.0 + 1).to_string()).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(", "));
        }
        strips.push(strip);
    }
    let next = if broken.is_empty() {
        format!("No errors. If the pictures look right: postyframes render {} -o out", a.files.join(" "))
    } else {
        format!("Next: fix everything above in one edit, for all films at once. Then look only at what had errors: postyframes look {}", broken.join(" "))
    };
    if strips.is_empty() {
        println!("{next}");
        return Ok(false);
    }
    let gap = 16;
    let mut pages: Vec<Vec<&image::RgbaImage>> = vec![vec![]];
    for s in &strips {
        let used: u32 = pages[pages.len() - 1].iter().map(|x| x.height() + gap).sum();
        if used > 0 && used + s.height() > 1560 {
            pages.push(vec![]);
        }
        let last = pages.len() - 1;
        pages[last].push(s);
    }
    let base = a.out.clone().unwrap_or("look.png".into());
    let many = pages.len();
    for (i, list) in pages.iter().enumerate() {
        let mut page = image::RgbaImage::from_pixel(list.iter().map(|s| s.width()).max().unwrap_or(1520), list.iter().map(|s| s.height() + gap).sum::<u32>(), image::Rgba([44, 46, 50, 255]));
        let mut y = 8;
        for s in list {
            image::imageops::replace(&mut page, *s, 0, y as i64);
            y += s.height() + gap;
        }
        let file = if i == 0 { base.clone() } else { format!("{}-{}.png", base.trim_end_matches(".png"), i + 1) };
        image::DynamicImage::ImageRgba8(page).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
        println!("{file}  {} film{}, in this order{}", list.len(), if list.len() == 1 { "" } else { "s" }, if many > 1 { format!(". Picture {} of {many}", i + 1) } else { String::new() });
    }
    println!("{next}");
    if a.files.len() == 1 && a.at.is_empty() {
        println!("Making more films? Write them all first, then look at them together. That is much faster");
    }
    Ok(fine)
}

fn tell_sound(ears: &hear::Ears, out: Option<&str>) -> Result<bool, String> {
    print!("{}", hear::text(ears));
    match out {
        Some(_) if ears.film && ears.parts.is_empty() => println!("No picture was made: there is no sound to draw."),
        Some(out) => {
            hear::picture(ears)?.save(out).map_err(|e| format!("can't write {out}: {e}"))?;
            println!("\n{out}  a picture of the sound: its shape, the levels, and what starts when");
        }
        None => println!("\nA picture of the sound: add -o sound.png"),
    }
    Ok(true)
}

fn run() -> Result<bool, String> {
    let start = Instant::now();
    let command = std::env::args().nth(1).unwrap_or_default();
    if matches!(command.as_str(), "version" | "--version" | "-V") {
        println!("postyframes {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if matches!(command.as_str(), "" | "help") || std::env::args().skip(1).any(|a| matches!(a.as_str(), "--help" | "-h")) {
        println!("{HELP}");
        return Ok(true);
    }
    if !steps::COMMANDS.contains(&command.as_str()) {
        return Err(steps::no_command(&command));
    }
    let places = command == "things" && std::env::args().nth(2).is_some_and(|a| a.eq_ignore_ascii_case("sets"));
    if places || matches!(command.as_str(), "sets" | "set") {
        let asked: Vec<String> = std::env::args().skip(if places { 3 } else { 2 }).collect();
        if asked.is_empty() {
            println!("Ready places for a <world>. One line builds the ground, the background and the small things round an empty middle: <world light=\"day\"><set name=\"meadow\"/> your product, standing on y 0 <shot on=\"product\" fill=\"0.75\" clear=\"top 30%\"/></world>. Leave out your own floor and background.");
            for s in sets::all() {
                println!("{} (light=\"{}\"): {}", s.name, s.light, s.note.split_once(". ").map_or(s.note, |n| n.0));
            }
            println!("`postyframes sets meadow` shows one with its colours, joints, free space and camera; words like coffee or summer also work.");
            return Ok(true);
        }
        let exact = sets::all().into_iter().find(|s| asked.len() == 1 && s.name == asked[0].to_lowercase());
        let found = exact.map_or_else(|| sets::find(&asked.join(" ")), |s| vec![s]);
        if found.is_empty() {
            return Err(format!("no ready place matches \"{}\". There are: {}", asked.join(" "), sets::all().iter().map(|s| s.name).collect::<Vec<_>>().join(", ")));
        }
        println!("{}", found.iter().map(|s| s.about()).collect::<Vec<_>>().join("\n"));
        return Ok(true);
    }
    if command == "things" {
        let mut asked: Vec<String> = std::env::args().skip(2).collect();
        if asked.first().is_some_and(|a| a.eq_ignore_ascii_case("3d")) {
            asked.remove(0);
            let all = things::solids();
            let some = asked.first().map(|_| things::find_solids(&asked.join(" ")));
            if let Some(found) = some {
                if found.is_empty() {
                    return Err(format!("no 3D object matches \"{}\". `postyframes things 3d` lists all of them", asked.join(" ")));
                }
                for s in found {
                    println!("{}\n  {}", s.tag(s.name), s.note);
                }
                return Ok(true);
            }
            println!("Ready 3D objects for inside a <world>: <thing name=\"cup\" id=\"cup\" pos=\"1 0 0\" turn=\"0 30 0\" colors=\"#c8714a\"/>. They stand on y 0 and face the camera. Joints are attributes that take formulas, like steer=\"{{20*sin(t)}}\".");
            println!("{}\n`postyframes things 3d scooter` shows one with its size, colours and joints; words like coffee or travel also work. `postyframes sets` lists ready places to put them in.", all.iter().map(|s| if s.joints.is_empty() { s.name.to_string() } else { format!("{} ({})", s.name, s.joints.iter().map(|j| j.0).collect::<Vec<_>>().join(", ")) }).collect::<Vec<_>>().join(", "));
            return Ok(true);
        }
        if let Some((name, _, body)) = asked.first().and_then(|n| things::all().into_iter().find(|t| t.0 == n)) {
            println!("<thing name=\"{name}\" x=\"540\" y=\"900\" size=\"600\" colors=\"#main #second #light #dark\"/> inside an <svg>. x and y are its middle, size its width and height.\nIt takes id, style (animation), at, until, opacity, transform and motion.{}\nTo change its drawing, paste its shapes instead (a 100 by 100 box; a line \"- name\" starts a part):\n{}", { let p = things::parts(body); if p.is_empty() { String::new() } else { format!("\nParts you can move on their own (give the thing an id, then style #id-part in CSS; they move in the object's 100-unit box): {}. Example: #jar-lid {{ transform-origin: 20% 50%; animation: tip 0.6s 2s both }}", p.join(", ")) } }, things::coloured(body, "#main #second #light #dark"));
            return Ok(true);
        }
        let found = things::search(&asked.join(" "));
        if found.is_empty() {
            return Err(format!("no drawn object matches \"{}\". `postyframes things` lists all of them", asked.join(" ")));
        }
        println!("Drawn objects, flat shapes in the colours you give: <thing name=\"pot\" x=\"540\" y=\"900\" size=\"600\" colors=\"#e4572e #4f9d69 #f5ead4 #2a1c14\"/> inside an <svg> (colours: main, second, light, dark).\n{}\n`postyframes things pot` shows one with its shapes, to change or move a part. `postyframes things 3d` lists the 3D objects for a <world>.", found.join(" "));
        return Ok(true);
    }
    if command == "measure" {
        let raw: Vec<String> = std::env::args().skip(2).collect();
        let flag = |name: &str| raw.iter().position(|x| x == name).and_then(|i| raw.get(i + 1)).cloned();
        let named = ["--size", "--font-size", "--font", "--weight", "--width"];
        let words: Vec<&String> = raw.iter().enumerate().filter(|(i, x)| !named.contains(&x.as_str()) && (*i == 0 || !named.contains(&raw[i - 1].as_str()))).map(|(_, x)| x).collect();
        if words.is_empty() {
            return Err("measure needs the words, like: postyframes measure \"Lentil and lemon\" --font-size 90 --font \"Bricolage Grotesque\" --weight 800 --width 920".into());
        }
        let number = |name: &str, or: f64| flag(name).map_or(Ok(or), |v| v.trim_end_matches("px").parse::<f64>().map_err(|_| format!("{name} {v} is not a number")));
        let (size, weight, font) = (number("--font-size", number("--size", 100.0)?)?.max(1.0), number("--weight", 700.0)?, flag("--font").unwrap_or("Inter".into()));
        let room = flag("--width").map(|_| number("--width", 0.0)).transpose()?;
        for line in words {
            let safe = line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let src = format!("<film width=\"4096\" height=\"256\" fps=\"30\"><style>film {{ background: #000000; color: #ffffff; font-family: \"{font}\" }} h1 {{ position: absolute; left: 0px; top: 60px; font-size: 40px; font-weight: {weight}; white-space: nowrap; line-height: 1; margin: 0 }}</style><scene duration=\"1s\"><h1>{safe}</h1></scene></film>");
            let (film, found) = film::read(&src, Path::new("measure.html"))?;
            if let Some(p) = found.first() {
                return Err(p.text.clone());
            }
            let ink = draw::shot(&film, 0.5).facts.iter().flat_map(|f| f.ink.iter().copied()).reduce(|a, b| a.union(b)).ok_or(format!("\"{line}\" draws nothing"))?;
            let (wide, high) = (ink.width() / 40.0, ink.height() / 40.0);
            let fits = room.map_or(String::new(), |r| format!(" It fills {r:.0} px of width at {:.0} px.", r / wide));
            println!("\"{line}\" in {font} {weight:.0}: {:.0} px wide and {:.0} px high at {size:.0} px ({wide:.2} times its size).{fits}", wide * size, high * size);
        }
        return Ok(true);
    }
    let a = args()?;
    if command == "codec" {
        let said = match a.files.first().map(String::as_str) {
            None | Some("status") => h264::status(),
            Some("get") => h264::get()?,
            Some("on") => h264::switch(true)?,
            Some("off") => h264::switch(false)?,
            Some("remove") => h264::remove()?,
            Some("license" | "licence") => format!("{}\n{}\n", h264::CREDIT, h264::LICENSE),
            Some(other) => return Err(format!("codec does not know \"{other}\". Use: codec, codec get, codec on, codec off, codec remove, codec license")),
        };
        print!("{said}");
        return Ok(true);
    }
    if command == "brand" {
        let file = a.files.first().ok_or("which brand? Give its file, like: postyframes brand harbor.brand")?;
        let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
        let facts = film::brand(&text)?;
        for (k, v) in facts.iter().filter(|f| f.0 != "note") {
            println!("{k}: {v}");
        }
        for (_, v) in facts.iter().filter(|f| f.0 == "note") {
            println!("remember: {v}");
        }
        let name = std::path::Path::new(file).file_name().map_or(file.clone(), |n| n.to_string_lossy().to_string());
        println!("Use it with <film brand=\"{name}\">: the ground, the colour of words, var(--accent), the font and the feel are set, and <ending> takes the name and the line. The film's own style still wins.");
        return Ok(true);
    }
    if command == "palette" {
        let hues: Vec<(String, f64)> = a
            .files
            .iter()
            .map(|h| {
                let x = h.trim_start_matches('#');
                let v: Vec<f64> = (0..3).filter_map(|i| x.get(i * 2..i * 2 + 2).and_then(|p| u8::from_str_radix(p, 16).ok())).map(|c| c as f64 / 255.0).map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }).collect();
                if x.len() != 6 || v.len() != 3 {
                    return Err(format!("{h} is not a colour. Write six hex digits, like #1f6f5c"));
                }
                Ok((format!("#{}", x.to_lowercase()), 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]))
            })
            .collect::<Result<_, String>>()?;
        if hues.len() < 2 {
            return Err("palette needs the colours of the brief, like: postyframes palette #5bb8f5 #ffd65a #3b2a4f".into());
        }
        let ratio = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
        for (ground, g) in &hues {
            let mut on: Vec<(f64, String)> = hues.iter().filter(|h| h.0 != *ground).map(|h| (ratio(*g, h.1), h.0.clone())).collect();
            on.extend([(ratio(*g, 1.0), "#ffffff".to_string()), (ratio(*g, 0.008), "#16161a".to_string())].into_iter().filter(|x| hues.iter().all(|h| h.0 != x.1)));
            on.sort_by(|a, b| b.0.total_cmp(&a.0));
            let say = |r: f64| if r >= 4.5 { "any words" } else if r >= 3.0 { "large words only" } else { "shapes only, never words" };
            println!("on {ground}: {}", on.iter().map(|(r, h)| format!("{h} {r:.1} {}", say(*r))).collect::<Vec<_>>().join("; "));
        }
        return Ok(true);
    }
    if command == "schema" {
        if let Some(part) = a.files.first().map(|f| f.to_lowercase()) {
            if part != "3d" {
                return Err(format!("schema has no part \"{part}\". Use postyframes schema for the whole format, or postyframes schema 3d for what goes inside <world>"));
            }
            println!("{}", world::schema());
            return Ok(true);
        }
        let changes: Vec<&str> = film::CHANGES.split([',', ' ']).filter(|w| !w.is_empty() && *w != "or").collect();
        let schema = json!({
            "film": {"width": "even number, 64 to 4096", "height": "even number, 64 to 4096", "fps": "10 to 120, default 30", "feel": style::FEELS, "sound": "auto: an effect for each entrance", "contains": ["style", "scene"]},
            "scene": {"id": "name", "duration": "2.5s, voice or story", "enter": "<change> <seconds>, like fade 0.5s", "changes": changes, "camera": "1 to 2: push in", "contains": "HTML elements, svg, parts, camera, voice"},
            "element": {"at": "seconds like 1.2s, or spoken words: when it appears", "until": "seconds or spoken words: when it leaves", "motion": ["crumble", "fall", "stamp", "settle", "unfold", "hinge", "roll", "gather", "scatter"], "fit": "largest size in at most this many lines, 1 to 8", "split": ["words", "letters", "voice"], "stagger": "seconds between split pieces", "count-from": "number to count up from", "style": "CSS, with animation: <name> <seconds> <easing> <delay>"},
            "story": "in a scene, one event a line, the engine times it: <story>add #a; type #a; click #b; #b becomes #c; mark #c on; remove #a; count #n; look #c; read #c; #c becomes the next scene</story>",
            "animations": css::BUILT_IN_NAMES,
            "easings": ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "soft", "snap", "spring", "bounce", "elastic", "overshoot", "anticipate", "cubic-bezier(a, b, c, d)"],
            "animated": style::ANIMATED,
            "svg": {"shapes": ["path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "curve", "text", "g", "use"], "defs": ["linearGradient", "radialGradient", "clipPath"], "formulas": "computed every frame from t (seconds), like r=\"{40 + 10 * sin(t * 3)}\"", "morph": "d=\"…\" morph=\"… | …\" each=\"1.5s\" turns one path into the next"},
            "world": "a 3D scene: <world light=\"day\"><set name=\"meadow\"/><thing name=\"tent\" id=\"tent\"/><shot on=\"tent\" angle=\"{20 - t*4}\" clear=\"top 30%\"/></world>. First read postyframes schema 3d (schema tool: part 3d)", "script": "<script>emit(html)</script> runs once; <draw js=\"f\"/> in <svg> draws f(t, frame) every frame", "parts": parts::NAMES, "things": {"use": "<thing name=\"pot\" x=\"540\" y=\"900\" size=\"600\" colors=\"main second light dark\"/> in an <svg>; x, y: its middle", "count": things::all().len(), "find": "postyframes things <word>"},
            "more": {"parts": "postyframes parts", "scenes": "postyframes scene", "examples": "postyframes style", "sound": "postyframes hear film.html", "rules for a good film": "postyframes guide"}
        });
        println!("{schema}");
        return Ok(true);
    }
    if command == "guide" {
        let all = include_str!("../GUIDE.md");
        let chapter = |head: &str| {
            let from = all.find(&format!("\n## {head}\n")).map_or(all.len(), |i| i + 1);
            &all[from..all[from..].find("\n## ").map_or(all.len(), |i| from + i + 1)]
        };
        let (sound, solid, falls) = (chapter("Sound"), chapter("3D worlds"), chapter("Things that fall"));
        let data = all.lines().find(|l| l.starts_with("One film, many versions:")).unwrap_or("");
        match a.files.first().map(String::as_str) {
            Some("sound") => print!("{sound}"),
            Some("3d" | "3D") => print!("{solid}"),
            Some("falls") => print!("{falls}"),
            Some("data") => println!("{data}"),
            Some("all") => print!("{all}"),
            Some(x) => return Err(format!("there is no guide called {x}. Use: postyframes guide, postyframes guide 3d, postyframes guide falls, postyframes guide sound, postyframes guide data, postyframes guide all")),
            None => {
                let core = all.replace(sound, "").replace(solid, "").replace(falls, "").replace(&format!("{data}\n\n"), "");
                let p0 = core.find("\n## Parts\n").map_or(0, |i| i + 1);
                let p1 = core[p0..].find("\n## Scenes").map_or(p0, |i| p0 + i + 1);
                let core = format!("{}## Parts\n\nReady-made, already drawn and moving, one line of code each: {}. `postyframes parts` shows each with its line of code. All take `at=\"1.2s\"` and `style`. Use a part for a plain fact, and draw the one thing the film is about yourself. `<ending name=\"Harbor\" line=\"Update today.\"> your drawing </ending>` is a finished close.\n\n{}", &core[..p0], parts::NAMES.join(", "), &core[p1..]);
                print!("{core}");
            }
        }
        return Ok(true);
    }
    if command == "mcp" {
        return mcp::serve();
    }
    if command == "preview" {
        return preview::serve(a.files.first().ok_or("which film? Give the .html file")?, a.size);
    }
    if command == "icons" {
        let words = a.files.join(" ");
        if words.is_empty() {
            println!("{} icons. Find one: postyframes icons <word> [word ...]\nUse it: <icon name=\"mic\" style=\"width: 20fu; color: #5b4bff\"/>", icons::all().count());
        }
        for w in &a.files {
            println!("{w}: {}", icons::search(w, 14).join(" "));
        }
        return Ok(true);
    }
    if command == "start" {
        let file = a.files.first().ok_or("start needs the brief: postyframes start brief.md --film 2 -o film2.html")?;
        let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
        let many = brief::films(&text);
        let jobs: Vec<(Option<usize>, String)> = if a.film.is_none() && a.out.is_none() && many >= 2 {
            (1..=many).map(|n| (Some(n), format!("film{n}.html"))).collect()
        } else {
            let out = a.out.clone().unwrap_or(a.film.map_or("film.html".into(), |n| format!("film{n}.html")));
            let pick = a.film.or_else(|| Path::new(&out).file_stem().and_then(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()));
            vec![(pick, out)]
        };
        if let Some((_, out)) = jobs.iter().find(|j| Path::new(&j.1).exists()) {
            return Err(format!("{out} is already there. Give another name with -o, or remove it first"));
        }
        let mut solid = false;
        for (pick, out) in jobs {
            let (film, said) = brief::start(&text, pick)?;
            solid |= film.contains("<world");
            let film = clear::mend(film, Path::new(&out));
            std::fs::write(&out, film).map_err(|e| format!("can't write {out}: {e}"))?;
            print!("Wrote {out}. {said}");
        }
        println!("{}", if solid { brief::NEXT_3D } else { brief::NEXT });
        return Ok(true);
    }
    if command == "style" {
        for name in &a.files {
            let s = STYLES.iter().find(|s| s.0 == name).ok_or(format!("there is no style called {name}. Use bright, paper or poster"))?;
            println!("{}", s.2);
        }
        if a.files.is_empty() {
            println!("Finished films in three styles, to learn from. Print one with: postyframes style <name>\n");
            STYLES.iter().for_each(|s| println!("  {:<10} {}", s.0, s.1));
        }
        return Ok(true);
    }
    if command == "scene" {
        let Some(name) = a.files.first() else {
            println!("Ready-made scenes. Print one with: postyframes scene <name>\n");
            SCENES.iter().for_each(|s| println!("  {:<10} {}", s.0, s.1));
            println!("\nAll of them in one film: postyframes scene all");
            return Ok(true);
        };
        if name == "all" {
            println!("{}", gallery());
            return Ok(true);
        }
        let s = SCENES.iter().find(|s| s.0 == name).ok_or(format!("there is no scene called \"{name}\". See: postyframes scene"))?;
        print!("{}", s.2);
        return Ok(true);
    }
    if command == "hear" && !a.files.first().is_some_and(|f| f.to_ascii_lowercase().ends_with(".html")) {
        let src = a.files.first().ok_or("what should be heard? Give a film.html, or a sound or video file")?;
        let own = format!("{}.json", src.rsplit_once('.').map_or(src.as_str(), |x| x.0));
        let ends = |x: &str| a.out.as_ref().is_some_and(|o| o.to_ascii_lowercase().ends_with(x));
        sound::length(Path::new(src))?;
        let mut words = vec![];
        if ends(".png") {
            let age = |f: &str| std::fs::metadata(f).and_then(|m| m.modified()).ok();
            if age(&own).zip(age(src)).is_some_and(|(j, s)| j >= s) {
                words = sound::list(Path::new(&own)).unwrap_or_default();
            }
        } else {
            let out = a.out.clone().unwrap_or(own);
            let _ = std::fs::remove_file(&out);
            match sound::hear(Path::new(src), Path::new(&out), &Path::new(&out).parent().unwrap_or(Path::new("")).join(".postyframes/voice"), a.files.get(1).map(String::as_str)) {
                Ok(s) => {
                    println!("{}", s.words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" "));
                    println!("{out}  {} words in {:.1} s. Use it: <captions words=\"{out}\"/>", s.words.len(), s.length);
                    words = s.words;
                }
                Err(m) if a.out.is_some() => return Err(m),
                Err(m) => println!("No words: {m}"),
            }
            if a.out.is_some() {
                return Ok(true);
            }
            println!();
        }
        return tell_sound(&hear::file(Path::new(src), words)?, a.out.as_deref());
    }
    if command == "parts" {
        print!("{}", parts::LIST);
        return Ok(true);
    }
    if command == "look" {
        return look(&a);
    }
    if a.files.len() > 1 && command == "check" {
        let mut fine = true;
        for f in &a.files {
            fine &= check_one(f, a.json, a.size, false, false)?.is_some_and(|x| x.1);
        }
        return Ok(fine);
    }
    *film::VALUES.write().map_err(|_| "values")? = a.set.clone();
    if let Some(data) = &a.data {
        let all = rows(data)?;
        if all.is_empty() {
            return Err(format!("{data} has no rows under its first line"));
        }
        let pick = |n: usize| -> Result<(), String> {
            let row = all.get(n).ok_or(format!("{data} has {} rows, so there is no row {}", all.len(), n + 1))?;
            *film::VALUES.write().map_err(|_| "values")? = row.iter().cloned().chain(a.set.clone()).collect();
            Ok(())
        };
        if command == "render" && a.row.is_none() {
            let file = a.files.first().ok_or("which film? Give the .html file")?;
            let to = a.out.clone().unwrap_or(".".into());
            let stem = Path::new(file).file_stem().map_or("film".to_string(), |s| s.to_string_lossy().to_string());
            let mut fine = true;
            for (n, row) in all.iter().enumerate() {
                pick(n)?;
                let Some(film) = open(file, a.json, a.size)? else {
                    fine = false;
                    continue;
                };
                let out = if to.contains('{') {
                    row.iter().fold(to.clone(), |o, (k, v)| o.replace(&format!("{{{k}}}"), &v.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect::<String>()))
                } else {
                    if Path::new(&to).extension().is_some() {
                        return Err("with --data, -o is a folder, or a name with a column in it like -o out/{name}.mp4".into());
                    }
                    Path::new(&to).join(format!("{stem}-{}.{}", n + 1, a.format)).to_string_lossy().to_string()
                };
                if let Some(dir) = Path::new(&out).parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
                }
                render_one(&film, file, &out, &a)?;
            }
            return Ok(fine);
        }
        pick(a.row.unwrap_or(1) - 1)?;
    }
    if a.files.len() > 1 && command == "render" {
        let dir = std::path::PathBuf::from(a.out.as_deref().unwrap_or("."));
        if dir.extension().is_some() {
            return Err("with several films, -o is a folder. Each film keeps its own name".into());
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
        let mut fine = true;
        for f in &a.files {
            let Some(film) = open(f, a.json, a.size)? else {
                fine = false;
                continue;
            };
            let out = dir.join(Path::new(f).with_extension(&a.format).file_name().ok_or("which film?")?);
            render_one(&film, f, &out.to_string_lossy(), &a)?;
        }
        return Ok(fine);
    }
    let file = a.files.iter().find(|f| command != "brief" || f.ends_with(".html")).ok_or("which film? Give the .html file")?;
    let Some(film) = open(file, a.json, a.size)? else { return Ok(false) };
    let ms = || start.elapsed().as_secs_f64() * 1000.0;
    for t in &a.at {
        if !(0.0..=film.dur).contains(t) {
            return Err(format!("the film ends at {:.2}s, so there is nothing at {t}s", film.dur));
        }
    }
    if let Some(t) = a.around {
        if !matches!(command.as_str(), "sheet" | "still") {
            return Err("--around belongs to sheet: postyframes sheet film.html --around 3.2 -o move.png".into());
        }
        if !(0.0..=film.dur).contains(&t) {
            return Err(format!("the film ends at {:.2}s, so there is nothing at {t}s", film.dur));
        }
        let (page, text) = see::around(&film, t, a.over, a.on.as_deref())?;
        let out = a.out.unwrap_or("move.png".into());
        image::DynamicImage::ImageRgba8(page).to_rgb8().save(&out).map_err(|e| format!("can't write {out}: {e}"))?;
        println!("{text}{out}");
        return Ok(true);
    }
    match command.as_str() {
        "check" => Ok(check_one(file, a.json, a.size, false, false)?.is_some_and(|x| x.1)),
        "brief" => {
            let film_file = a.files.iter().find(|f| f.ends_with(".html")).ok_or("brief needs the brief and the film: postyframes brief brief.md film.html")?;
            let text_file = a.files.iter().find(|f| !f.ends_with(".html")).ok_or("brief needs the brief and the film: postyframes brief brief.md film.html")?;
            let text = std::fs::read_to_string(text_file).map_err(|e| format!("can't read {text_file}: {e}"))?;
            let pick = a.film.or_else(|| Path::new(film_file).file_stem().and_then(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()));
            let (said, fine) = brief::brief(&film, &film::source(Path::new(film_file), a.size)?, &text, pick)?;
            print!("{said}");
            Ok(fine)
        }
        "hear" => {
            if a.out.as_ref().is_some_and(|o| !o.to_ascii_lowercase().ends_with(".png")) {
                return Err("for a film, hear writes a picture of its sound: -o sound.png. The words themselves are printed".into());
            }
            tell_sound(&hear::film(&film, file, true)?, a.out.as_deref())
        }
        "motion" => {
            print!("{}", tell::tell(&film));
            Ok(true)
        }
        "embed" => {
            let dir = PathBuf::from(a.out.clone().unwrap_or("embed".into()));
            if dir.extension().is_some() {
                return Err("embed writes a folder: -o folder".into());
            }
            std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
            let title: String = Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect());
            let frame = format!("<iframe src=\"{}/index.html\" style=\"width: 100%; aspect-ratio: {} / {}; border: 0\" allow=\"fullscreen\" loading=\"lazy\" title=\"{title}\"></iframe>", dir.file_name().map_or("embed".into(), |n| n.to_string_lossy().to_string()), film.w, film.h);
            if a.live {
                let files = film::TAKEN.with_borrow(|t| t.clone());
                let src = film::source(Path::new(file), a.size)?;
                let home0 = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                let mut bad = vec![];
                let src = script::expand(&src, home0, &mut bad);
                if let Some((w, m)) = bad.first() {
                    return Err(format!("{w} {m}"));
                }
                if src.contains("<video") || film.clear {
                    return Err("a live player draws the film in the browser, and it has no video clips or see-through ground yet. Leave --live away for this film".into());
                }
                let facts = sound::KEPT.with_borrow(|k| k.clone());
                let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
                let engine = [exe.join("postyframes.wasm"), exe.join("../wasm32-unknown-unknown/release/postyframes_web.wasm")].into_iter().find(|p| p.is_file()).ok_or("postyframes.wasm was not found beside the postyframes program. It comes in the same download")?;
                let home = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                let mut names = vec![];
                for f in &files {
                    if names.contains(f) {
                        continue;
                    }
                    let to = dir.join(f);
                    std::fs::create_dir_all(to.parent().unwrap_or(&dir)).and_then(|_| std::fs::copy(home.join(f), &to)).map_err(|e| format!("can't copy {f}: {e}"))?;
                    names.push(f.clone());
                }
                std::fs::copy(&engine, dir.join("postyframes.wasm")).map_err(|e| format!("can't copy the engine: {e}"))?;
                std::fs::write(dir.join("film.html"), src).map_err(|e| format!("can't write the film: {e}"))?;
                if !facts.is_empty() {
                    std::fs::write(dir.join("sound.json"), json!(facts).to_string()).map_err(|e| format!("can't write the sound facts: {e}"))?;
                }
                if !film.cues.is_empty() {
                    let cache = home.join(".postyframes");
                    std::fs::create_dir_all(&cache).map_err(|e| format!("can't make {}: {e}", cache.display()))?;
                    let track = sound::track(&film.cues, film.dur, &cache)?;
                    std::fs::copy(&track, dir.join("sound.m4a")).map_err(|e| format!("can't copy the sound: {e}"))?;
                }
                let px = render::over_grey(draw::Canvas::new(&film).average(&film, (film.dur * 0.6).min(film.dur - 0.01), 1, 0.0));
                let poster = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
                image::DynamicImage::ImageRgba8(poster).to_rgb8().save(dir.join("poster.jpg")).map_err(|e| format!("can't write the poster: {e}"))?;
                let page = include_str!("live.html").replace("__TITLE__", &title).replace("__W__", &film.w.to_string()).replace("__H__", &film.h.to_string()).replace("__FPS__", &film.fps.to_string()).replace("__DUR__", &film.dur.to_string()).replace("__POSTER__", "poster.jpg").replace("__FILES__", &json!(names).to_string()).replace("__FACTS__", &(!facts.is_empty()).to_string()).replace("__SOUND__", &(!film.cues.is_empty()).to_string());
                std::fs::write(dir.join("index.html"), page).map_err(|e| format!("can't write the page: {e}"))?;
                let weight: u64 = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
                println!("{}  the live player: the film is drawn in the browser from film.html, with no video file ({:.1} MB in the folder, the engine is fetched on the first play). Put the folder on your site, then:", dir.join("index.html").display(), weight as f64 / 1e6);
                println!("{frame}");
                println!("Add ?autoplay to the address to start it. Space plays and pauses, the arrows step a second. It needs a web server: a page opened as a file can not fetch the film.");
                return Ok(true);
            }
            let kind = if film.clear { "webm" } else { "mp4" };
            render_one(&film, file, &dir.join(format!("film.{kind}")).to_string_lossy(), &a)?;
            let px = render::over_grey(draw::Canvas::new(&film).average(&film, (film.dur * 0.6).min(film.dur - 0.01), 1, 0.0));
            let poster = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
            image::DynamicImage::ImageRgba8(poster).to_rgb8().save(dir.join("poster.jpg")).map_err(|e| format!("can't write the poster: {e}"))?;
            let page = include_str!("player.html").replace("__TITLE__", &title).replace("__W__", &film.w.to_string()).replace("__H__", &film.h.to_string()).replace("__VIDEO__", &format!("film.{kind}")).replace("__POSTER__", "poster.jpg").replace("__SOUND__", if film.cues.is_empty() { "false" } else { "true" });
            std::fs::write(dir.join("index.html"), page).map_err(|e| format!("can't write the page: {e}"))?;
            println!("{}  the player page, with film.{kind} and poster.jpg beside it. Put the folder on your site, then:", dir.join("index.html").display());
            println!("{frame}");
            println!("Add ?autoplay to the address to start it muted. Space plays and pauses, the arrows step a second.");
            Ok(true)
        }
        "read" => {
            let (text, fine, _) = read(&film);
            print!("{text}");
            if fine {
                println!("Every line can be read in the time it is on screen.");
            }
            Ok(true)
        }
        "glance" => {
            let times = if a.at.is_empty() { (0..6).map(|i| film.dur * (i as f64 + 0.5) / 6.0).collect() } else { a.at.clone() };
            for t in times {
                print!("{}", glance(&film, t)?);
            }
            Ok(true)
        }
        "facts" => {
            let Some(&t) = a.at.first().filter(|_| a.at.len() == 1) else {
                let seen = see::facts(&film, if a.big { 24 } else { 12 }, &a.at)?;
                if a.json {
                    println!("{}", json!({"moments": seen.times, "facts": seen.text}));
                } else {
                    print!("{}", seen.text);
                }
                return Ok(true);
            };
            draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
            let now = draw::shot(&film, t);
            draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
            let soon = draw::shot(&film, t + 0.02);
            let mut items = vec![];
            let scene = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).unwrap_or(&film.scenes[0]);
            let on = scene.looks.iter().rev().find(|l| t - scene.start >= l.at && l.aim.is_some()).map_or("", |l| l.name.as_str());
            if let Some((z, c)) = now.lens.filter(|_| !a.json) {
                println!("camera  zoom {z:.2}  centre {:.0},{:.0}{}", c.x, c.y, if on.is_empty() { String::new() } else { format!("  on {on}") });
            }
            let told: Vec<&film::story::Told> = scene.story.iter().filter(|l| (l.from..=l.to).contains(&(t - scene.start))).collect();
            for l in told.iter().filter(|_| !a.json) {
                println!("story  {}  ({:.2}–{:.2} s)  {}", l.line, scene.start + l.from, scene.start + l.to, l.did);
            }
            for f in &now.facts {
                let n = &film.scenes[f.scene].nodes[f.node];
                let r = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect);
                let next = soon.facts.iter().find(|g| (g.scene, g.node) == (f.scene, f.node)).map_or(f.rect, |g| g.rect);
                let speed = (next.center() - f.rect.center()).hypot() / 0.02;
                let size = if let Kind::Text(t) = &n.kind { t.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale } else { 0.0 };
                if a.json {
                    items.push(json!({"element": n.label, "scene": film.scenes[f.scene].id, "x": r.x0.round(), "y": r.y0.round(), "width": r.width().round(), "height": r.height().round(), "opacity": (f.opacity * 100.0).round() / 100.0, "speed": speed.round(), "font_size": size.round()}));
                } else {
                    let text = if size > 0.0 { format!("  text {size:.0}px") } else { String::new() };
                    let moving = if speed > 1.0 { format!("  moving {speed:.0}px/s") } else { String::new() };
                    let fade = if f.opacity < 0.995 { format!("  opacity {:.2}", f.opacity) } else { String::new() };
                    println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}{text}{fade}{moving}", "  ".repeat(n.parents.len()), n.label, r.x0, r.y0, r.width(), r.height());
                    if let Kind::Clip(clip::Clip { spots: Some(s), .. }) = &n.kind {
                        let after = soon.facts.iter().find(|g| (g.scene, g.node) == (f.scene, f.node));
                        for (i, full, seen) in f.props.iter().filter(|p| s.names[p.0].1).take(40) {
                            let speed = after.and_then(|g| g.props.iter().find(|p| p.0 == *i)).map_or(0.0, |p| (p.1.center() - full.center()).hypot() / 0.02);
                            let share = seen.width().max(0.0) * seen.height().max(0.0) / full.area().max(1.0);
                            let cut = if share < 0.005 { "  out of the picture".into() } else if share < 0.98 { format!("  {:.0}% inside the frame", share * 100.0) } else { String::new() };
                            println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}  3D{cut}{}", "  ".repeat(n.parents.len() + 1), s.names[*i].0, full.x0, full.y0, full.width(), full.height(), if speed > 1.0 { format!("  moving {speed:.0}px/s") } else { String::new() });
                        }
                    }
                    if let Kind::Drawing(d) = &n.kind {
                        for (piece, r, size, seen, _) in f.words.iter().filter(|w| w.3 > 0.02) {
                            let said = d.pieces[*piece].word.as_ref().map_or("", |w| w.0.as_str());
                            let fade = if *seen < 0.995 { format!("  opacity {seen:.2}") } else { String::new() };
                            println!("{}\"{said}\"  x {:.0}  y {:.0}  {:.0}×{:.0}  text {size:.0}px{fade}", "  ".repeat(n.parents.len() + 1), r.x0, r.y0, r.width(), r.height());
                        }
                        let mut named: Vec<(usize, vello_cpu::kurbo::Rect, f64)> = vec![];
                        for (piece, r, seen, _) in &f.parts {
                            let Some(&g) = d.pieces[*piece].groups.iter().find(|g| d.groups[**g].name.starts_with(['#', '.'])) else { continue };
                            match named.iter_mut().find(|x| x.0 == g) {
                                Some(x) => (x.1, x.2) = (x.1.union(*r), x.2.max(*seen)),
                                None => named.push((g, *r, *seen)),
                            }
                        }
                        for (g, r, seen) in named.iter().take(24) {
                            let fade = if *seen < 0.995 { format!("  opacity {seen:.2}") } else { String::new() };
                            println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}  drawn{fade}", "  ".repeat(n.parents.len() + 1), d.groups[*g].name, r.x0, r.y0, r.width(), r.height());
                        }
                    }
                }
            }
            if a.json {
                let camera = now.lens.map(|(z, c)| json!({"zoom": (z * 100.0).round() / 100.0, "x": c.x.round(), "y": c.y.round(), "on": on}));
                println!("{}", json!({"time": t, "camera": camera, "story": told.iter().map(|l| json!({"line": l.line, "from": scene.start + l.from, "to": scene.start + l.to, "does": l.did})).collect::<Vec<_>>(), "elements": items}));
            }
            Ok(true)
        }
        "still" => {
            let times = if a.at.is_empty() { vec![film.dur / 2.0] } else { a.at.clone() };
            let name = a.out.unwrap_or("still.png".into());
            if a.on.is_some() || a.marks {
                let list = if a.marks { check_one(file, false, a.size, false, true)?.map_or(vec![], |x| x.2) } else { vec![] };
                let marks = if !a.marks { vec![] } else if a.at.is_empty() { see::marked(&film, &list, 4, |_| true) } else { a.at.iter().map(|t| see::marks_at(&film, &list, *t)).collect() };
                if a.marks {
                    numbered(&list);
                }
                let many = if a.marks { marks.len() } else { a.at.len().max(1) };
                if many == 0 {
                    println!("No picture: nothing in this list has a place in the frame.");
                }
                for i in 0..many {
                    let t = if a.marks { Some(marks[i].t) } else { a.at.get(i).copied() };
                    let file = if many == 1 { name.clone() } else { format!("{}-{}.png", name.trim_end_matches(".png"), t.map_or("best".into(), |t| format!("{t:.2}"))) };
                    let (page, text) = if let Some(who) = a.on.as_deref().filter(|_| !a.marks) {
                        see::close(&film, who, t)?
                    } else {
                        let wide = if film.w >= film.h { 960 } else { (960.0 * film.w as f64 / film.h as f64) as u32 };
                        (see::draw_marks(&film, &list, &marks[i], wide)?, format!("{:.2}s  boxes: {}", marks[i].t, if marks[i].on.is_empty() { "none at this moment".into() } else { marks[i].on.iter().map(|o| (o.0 + 1).to_string()).collect::<Vec<_>>().join(", ") }))
                    };
                    image::DynamicImage::ImageRgba8(page).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {text}");
                }
                return Ok(true);
            }
            let mut canvas = draw::Canvas::new(&film);
            for t in &times {
                let px = canvas.average(&film, *t, 1, 0.0);
                let file = if times.len() == 1 { name.clone() } else { format!("{}-{t}.png", name.trim_end_matches(".png")) };
                if film.clear {
                    image::save_buffer(&file, &render::straight(px), film.w as u32, film.h as u32, image::ExtendedColorType::Rgba8).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {t:.2}s  {:.0} ms, see-through", ms());
                    continue;
                }
                let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let long = film.w.max(film.h) as f64;
                if a.big || long <= 960.0 {
                    image::save_buffer(&file, &rgb, film.w as u32, film.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {t:.2}s  {:.0} ms", ms());
                    continue;
                }
                let (w, h) = ((film.w as f64 * 960.0 / long).round() as u32, (film.h as f64 * 960.0 / long).round() as u32);
                let full = image::RgbImage::from_raw(film.w as u32, film.h as u32, rgb).ok_or("the picture has the wrong size")?;
                image::imageops::resize(&full, w, h, image::imageops::FilterType::CatmullRom).save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
                println!("{file}  {t:.2}s  {:.0} ms  {w}×{h}, --big for all {}×{} pixels", ms(), film.w, film.h);
            }
            Ok(true)
        }
        "sheet" => {
            let seen = see::facts(&film, 12, &a.at)?;
            let file = a.out.unwrap_or("sheet.png".into());
            image::DynamicImage::ImageRgba8(see::sheet(&film, &seen, a.big, false)?).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
            println!("{file}  left to right, then down:");
            seen.notes.iter().for_each(|n| println!("  {n}"));
            Ok(true)
        }
        "diff" => {
            let other = a.files.get(1).ok_or("diff needs two films: the old one, then the new one")?;
            let Some(new) = open(other, a.json, a.size)? else { return Ok(false) };
            let (list, same) = check::diff(&film, &new);
            if a.json {
                let items: Vec<_> = list.iter().map(|(n, w, x, y)| json!({"element": n, "changed": w, "from": (x * 100.0).round() / 100.0, "to": (y * 100.0).round() / 100.0})).collect();
                println!("{}", json!({"changed": items, "unchanged": same, "old_length": film.dur, "new_length": new.dur}));
            } else {
                list.iter().for_each(|(n, w, x, y)| println!("changed  {n}  {w}  {x:.2}s–{y:.2}s"));
                println!("{} changed, {same} unchanged, compared in {:.0} ms", list.len(), ms());
            }
            Ok(true)
        }
        _ => {
            render_one(&film, file, &a.out.clone().unwrap_or(format!("film.{}", a.format)), &a)?;
            Ok(true)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
