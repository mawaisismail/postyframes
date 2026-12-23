use crate::{draw::{self, Canvas}, film::Film, note, past::{self, Log, Text}, render, same::{self, Sort, Story, Track, area, meet}, tree::{self, bare}};
use image::{RgbaImage, imageops};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use vello_cpu::kurbo::Rect;

type Size = Option<(u32, u32)>;

pub struct Thing {
    pub who: String,
    pub meant: Option<String>,
    pub t: f64,
    pub r: Rect,
    pub share: f64,
    pub long: f64,
    pub sign: String,
}

pub const PLAIN: &str = " stage main bg back ground world scene wrap box card group art draw drawing picture left right top bottom close open hook hero thing object shape shapes line lines dot dots word words title name text logo mark part parts row col grid item one two three all it body whole product inner outer front start end intro outro first last big small layer frame view content things panel figure base set light dark shadow glow pf caps el svg icon image img move mover swing spin turn rig cam camera path route rest hand side bar bars fill rise drop note notes label labels total count number ending beat step steps swap in out up down mid center centre ";

pub fn noun(id: &str) -> Option<String> {
    let id = bare(id).trim_start_matches(['#', '.']);
    let mut words: Vec<String> = vec![String::new()];
    let mut small = false;
    for c in id.chars() {
        if !c.is_alphabetic() || c.is_uppercase() && small {
            words.push(String::new());
        }
        small = c.is_lowercase();
        if let Some(w) = words.last_mut().filter(|_| c.is_alphabetic()) {
            w.extend(c.to_lowercase());
        }
    }
    words.retain(|w| !w.is_empty());
    let good = !words.is_empty() && words.iter().all(|w| w.chars().count() > 2 && !PLAIN.contains(&format!(" {w} ")));
    good.then(|| words.join(" "))
}

fn meaning(src: &str, who: &str) -> Option<String> {
    note::all(src).iter().filter(|n| n.about == bare(who)).find_map(|n| {
        let at = n.text.to_lowercase().find("meant as")?;
        let said = n.text.get(at + 8..)?.trim_start_matches([':', ' ']).split(['.', ',', ';']).next()?.trim();
        (!said.is_empty()).then(|| said.to_string())
    }).or_else(|| noun(who))
}

fn best<'a>(d: &'a Track, frame: Rect) -> Option<&'a same::Spot> {
    let top = d.spots.iter().map(|p| p.o).fold(0.0, f64::max);
    let clear = |p: &same::Spot| meet(p.r, frame).min(area(frame) * 0.6) * if meet(p.r, frame) > area(p.r) * 0.97 { 1.0 } else { 0.3 } * if p.o > top * 0.95 { 1.0 } else { 0.2 };
    d.spots.iter().max_by(|a, b| clear(a).total_cmp(&clear(b)))
}

pub fn things(s: &Story, src: &str) -> Vec<Thing> {
    let frame = Rect::new(0.0, 0.0, s.film.w as f64, s.film.h as f64);
    let ready = |who: &str| s.tree.find(who).iter().any(|i| s.tree.tags[*i].name == "thing" || s.tree.inside(*i).iter().chain(&s.tree.above(*i)).any(|k| matches!(s.tree.tags[*k].name.as_str(), "thing" | "model")));
    let mut out: Vec<Thing> = vec![];
    let mut loose: Vec<(usize, Thing)> = vec![];
    let mut inner: Vec<String> = vec![];
    for d in s.tracks.iter().filter(|d| matches!(d.sort, Sort::Drawn | Sort::Solid) && !d.calm && !d.many && d.shapes >= 3 && !ready(&d.who)) {
        let Some(p) = best(d, frame) else { continue };
        let share = meet(p.r, frame) / area(frame);
        if share < 0.03 {
            continue;
        }
        let inside = s.tree.find(&d.who).first().map_or(0, |i| crate::film::hash(format!("{:?}", s.tree.inside(*i).iter().chain([i]).map(|k| s.tree.own(*k)).collect::<Vec<_>>()).as_bytes()));
        let one = Thing { who: bare(&d.who).to_string(), meant: meaning(src, &d.who), t: s.time(p.f), r: p.r, share, long: d.spots.len() as f64 * s.step, sign: format!("{:x} {inside:x}", d.made) };
        if one.meant.is_some() {
            if !out.iter().any(|o| o.who == one.who) {
                inner.extend(d.up.iter().cloned());
                out.push(one);
            }
        } else if share > 0.1 {
            loose.push((d.scene, one));
        }
    }
    let roots: Vec<&str> = s.tracks.iter().filter(|d| d.sort == Sort::Drawn && d.who == s.film.scenes[d.scene].nodes[d.node].label).map(|d| bare(&d.who)).collect();
    out.retain(|o| !(roots.contains(&o.who.as_str()) && inner.contains(&o.who)));
    loose.sort_by(|a, b| b.1.share.total_cmp(&a.1.share));
    let mut full: Vec<usize> = s.tracks.iter().filter(|d| out.iter().any(|o| o.who == bare(&d.who))).map(|d| d.scene).collect();
    for (scene, one) in loose {
        if !full.contains(&scene) {
            full.push(scene);
            out.push(one);
        }
    }
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    out
}

pub fn told(log: &Log, one: &Thing) -> bool {
    log.retell["told"][&one.who]["sign"] == one.sign.as_str()
}

pub fn wrong(log: &Log) -> Vec<String> {
    log.retell["told"].as_object().into_iter().flatten().filter_map(|(who, v)| {
        let (meant, seen) = (v["meant"].as_str()?, v["seen"].as_str()?);
        (!alike(meant, seen)).then(|| format!("{who}: meant as {meant}, seen as {seen}"))
    }).collect()
}

fn without_words(file: &Path, text: &Text) -> Text {
    let src = &past::drawn(file, text);
    let tree = tree::read(src);
    let mut cut: Vec<(std::ops::Range<usize>, bool)> = tree.tags.iter().filter(|t| t.name == "text").map(|t| (t.all.clone(), true)).chain(tree.tags.iter().filter(|t| t.name == "skin").map(|t| (t.open.end..t.all.end, false))).collect();
    cut.sort_by_key(|c| std::cmp::Reverse(c.0.start));
    let mut out = src.clone();
    for (r, whole) in cut {
        if whole {
            out.replace_range(r, "");
            continue;
        }
        let end = r.start + out[r.start..].find("</skin>").unwrap_or(0);
        let (mut tag, mut style) = (false, false);
        let mut kept = String::new();
        for (i, c) in out[r.start..end].char_indices() {
            if c == '<' {
                (tag, style) = (true, out[r.start + i..].starts_with("<style"));
            }
            kept.push(if tag || style || c.is_whitespace() { c } else { ' ' });
            tag &= c != '>';
        }
        out.replace_range(r.start..end, &kept);
    }
    Text { film: out, parts: text.parts.clone() }
}

fn cut(film: &Film, one: &Thing) -> Result<RgbaImage, String> {
    let mut canvas = Canvas::new(film);
    let shot = draw::shot(film, one.t);
    let px = render::over_grey(canvas.draw(&shot.ops, false).to_vec());
    let full = RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
    let (w, h) = (film.w as f64, film.h as f64);
    let room = one.r.width().max(one.r.height()) * 0.1;
    let r = one.r.inflate(room, room).intersect(Rect::new(0.0, 0.0, w, h));
    let part = imageops::crop_imm(&full, r.x0 as u32, r.y0 as u32, (r.width() as u32).max(2), (r.height() as u32).max(2)).to_image();
    let k = 640.0 / part.width().max(part.height()) as f64;
    Ok(imageops::resize(&part, ((part.width() as f64 * k) as u32).max(1), ((part.height() as f64 * k) as u32).max(1), imageops::FilterType::CatmullRom))
}

fn folder(file: &Path) -> PathBuf {
    let path = std::fs::canonicalize(file).unwrap_or(file.to_path_buf());
    std::env::temp_dir().join(format!("pictures-{:08x}", crate::film::hash(path.to_string_lossy().as_bytes()) as u32))
}

pub fn ask(film: &Film, file: &Path, size: Size, out: Option<String>) -> Result<String, String> {
    let text = past::text(file)?;
    let src = past::whole(file, &text);
    let s = Story::new(film, &src, same::pace(film.dur, film.dur));
    let mut list = things(&s, &src);
    if list.is_empty() {
        return Ok("Nothing to retell: this film has no large thing drawn by hand. Ready library objects need no question\n".into());
    }
    list.truncate(6);
    let clean = past::film(file, &without_words(file, &text), size).ok().map(|f| f.0);
    let clean = clean.filter(|c| (c.dur - film.dur).abs() < 0.01);
    let printed = clean.is_none();
    let base = clean.as_ref().unwrap_or(film);
    let dir = out.map_or_else(|| folder(file), PathBuf::from);
    std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let dir = std::fs::canonicalize(&dir).unwrap_or(dir);
    (1..=6).try_for_each(|n| crate::film::free(dir.join(format!("{n}.png"))))?;
    (1..=6).for_each(|n| drop(std::fs::remove_file(dir.join(format!("{n}.png")))));
    let pictures = list.par_iter().map(|o| cut(base, o)).collect::<Result<Vec<_>, String>>()?;
    let mut names = vec![];
    for (i, p) in pictures.into_iter().enumerate() {
        let to = dir.join(format!("{}.png", i + 1));
        image::DynamicImage::ImageRgba8(p).to_rgb8().save(&to).map_err(|e| format!("can't write {}: {e}", to.display()))?;
        names.push(to.display().to_string());
    }
    let mut log = Log::open(file);
    log.retell["asked"] = json!(list.iter().map(|o| json!({"who": o.who, "meant": o.meant, "sign": o.sign, "t": o.t})).collect::<Vec<_>>());
    log.close(file);
    let form = (1..=list.len()).map(|n| format!("\"{n}\": \"…\"")).collect::<Vec<_>>().join(", ");
    Ok(format!("Give a fresh copy of yourself only the text between the lines. It must not know the film, its brief or these names. You know them, so your own answer does not count.\n---\nLook at each picture. For each, name the main object in at most four words. If you can't tell, say what it looks like. Answer only with JSON: {{{form}}}\n{}\n---\nSave its answer as a.json, then: `postyframes retell {} --answers a.json`\n{}", names.join("\n"), file.display(), if printed { "The words printed on things could not be taken away, so they may give the answer\n" } else { "" }))
}

fn stems(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2 && !["the", "and", "with", "for"].contains(w)).map(|w| w.strip_suffix("es").filter(|_| w.ends_with("shes") || w.ends_with("ches") || w.ends_with("xes")).or(w.strip_suffix('s').filter(|_| !w.ends_with("ss"))).unwrap_or(w).to_string()).collect()
}

fn alike(meant: &str, seen: &str) -> bool {
    let (a, b) = (stems(meant), stems(seen));
    a.iter().any(|w| b.iter().any(|x| x == w || w.len() > 3 && x.contains(w.as_str()) || x.len() > 3 && w.contains(x.as_str())))
}

pub fn compare(file: &Path, answers: &str) -> Result<String, String> {
    let how = "It takes JSON like {\"1\": \"tea kettle\", \"2\": \"can't tell\"}";
    let text = std::fs::read_to_string(answers).map_err(|e| format!("can't read {answers}: {e}. {how}"))?;
    let body = text.find(['{', '[']).zip(text.rfind(['}', ']'])).and_then(|(a, b)| text.get(a..=b)).unwrap_or("");
    let v: Value = serde_json::from_str(body).map_err(|e| format!("{answers} is not JSON: {e}. {how}"))?;
    let mut log = Log::open(file);
    let asked: Vec<Value> = log.retell["asked"].as_array().cloned().unwrap_or_default();
    if asked.is_empty() {
        return Err(format!("nothing was asked about this film yet. First: `postyframes retell {}`", file.display()));
    }
    let (mut other, mut same, mut open, mut none) = (vec![], vec![], vec![], vec![]);
    for (i, a) in asked.iter().enumerate() {
        let who = a["who"].as_str().unwrap_or("").to_string();
        let seen = v.get(format!("{}", i + 1)).or(v.get(i)).and_then(Value::as_str).map(|s| tree::short(s.trim(), 60)).filter(|s| !s.is_empty());
        let Some(seen) = seen else {
            none.push((i + 1).to_string());
            continue;
        };
        log.retell["told"][&who] = json!({"sign": a["sign"], "meant": a["meant"], "seen": seen});
        match a["meant"].as_str() {
            Some(m) => if alike(m, &seen) { &mut same } else { &mut other }.push(format!("{who}: meant as {m}, seen as {seen}")),
            None => open.push(format!("{who} at {:.1} s: seen as {seen}. What it is meant to be is not written: <note for=\"{who}\">Meant as: …</note>", a["t"].as_f64().unwrap_or(0.0))),
        }
    }
    log.close(file);
    let mut out = String::new();
    for l in other.iter().chain(&open).chain(&same) {
        out += &format!("{l}\n");
    }
    if !none.is_empty() {
        out += &format!("No answer for picture {}\n", none.join(", "));
    }
    if !other.is_empty() {
        out += "Another word can mean the same thing: you decide. If it does not, change the outline first, it is what a viewer names a thing by\n";
    }
    Ok(out + "One reader's answers are a hint, not a mark\n")
}
