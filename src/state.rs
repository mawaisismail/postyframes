use crate::{film::{Enter, Film, Kind, Problem}, note, past::{self, Log}, same::{self, Change, Sort, Story, Track, area, meet}, tree::{self, bare}};
use std::path::Path;
use vello_cpu::kurbo::Rect;

const MOST: usize = 1480;

type Size = Option<(u32, u32)>;

fn moves(s: &Story, t: &Track) -> Vec<(f64, f64, String)> {
    if t.many {
        return vec![];
    }
    let side = s.side();
    let go = |i: usize| {
        let (a, b) = (&t.spots[i], &t.spots[i + 1]);
        if b.f != a.f + 1 { return 0.0 }
        (b.r.center() - a.r.center()).hypot() + ((b.r.width() - a.r.width()).abs() + (b.r.height() - a.r.height()).abs()) * 0.5 + (b.turn - a.turn).abs().min(20.0) * side * 0.002
    };
    let mut runs: Vec<(usize, usize)> = vec![];
    for i in 0..t.spots.len().saturating_sub(1) {
        if go(i) > side * 0.05 * s.step {
            match runs.last_mut() {
                Some(r) if i - r.1 <= 5 => r.1 = i + 1,
                _ => runs.push((i, i + 1)),
            }
        }
    }
    runs.into_iter().filter(|r| r.1 > r.0 + 1).filter_map(|(a, b)| {
        let (p, q) = (&t.spots[a], &t.spots[b]);
        let v = q.r.center() - p.r.center();
        let grow = (area(q.r).max(1.0) / area(p.r).max(1.0)).sqrt();
        let turned: f64 = (a..b).map(|i| (t.spots[i + 1].turn - t.spots[i].turn + 540.0).rem_euclid(360.0) - 180.0).sum();
        let what = if v.hypot() > side * 0.05 {
            let word = if v.y.abs() > v.x.abs() { if v.y > 0.0 { "down" } else { "up" } } else if v.x > 0.0 { "right" } else { "left" };
            format!("{word} {:.0} px", v.x.abs().max(v.y.abs()))
        } else if !(0.88..1.13).contains(&grow) {
            format!("{} ×{grow:.1}", if grow > 1.0 { "grows" } else { "shrinks" })
        } else if turned.abs() > 12.0 {
            format!("turns {turned:.0}°")
        } else if (b - a) as f64 * s.step > 0.5 {
            "stirs in place".into()
        } else {
            return None;
        };
        let (from, to) = (s.time(p.f), s.time(q.f));
        Some((from, to, format!("{what} {from:.1}–{to:.1}")))
    }).collect()
}

fn spot(s: &Story, r: Rect) -> String {
    let (w, h) = (s.film.w as f64, s.film.h as f64);
    let c = r.center();
    let x = if c.x < w * 0.36 { "left" } else if c.x > w * 0.64 { "right" } else { "" };
    let y = if c.y < h * 0.36 { "top" } else if c.y > h * 0.64 { "bottom" } else { "" };
    match (y, x) {
        ("", "") => "middle".into(),
        (y, x) => format!("{y} {x}").trim().to_string(),
    }
}

fn scenes(s: &Story, room: usize) -> String {
    let film = s.film;
    let frame = Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let count = film.scenes.len();
    let mut out = String::new();
    for (k, scene) in film.scenes.iter().enumerate() {
        let left = room.saturating_sub(out.chars().count()) / (count - k);
        if left < 48 && k > 0 {
            out += &format!("… and {} more scenes to {:.1} s\n", count - k, film.dur);
            break;
        }
        let mut line = format!("{:.1}–{:.1} {}{}", scene.start, scene.start + scene.dur, scene.id, if scene.enter == Enter::Cut { String::new() } else { format!(" ({} in)", format!("{:?}", scene.enter).to_lowercase()) });
        let mut items: Vec<(f64, f64, String)> = vec![];
        for t in s.tracks.iter().filter(|t| t.scene == k && t.sort != Sort::Ground && !t.calm && !t.spots.is_empty()) {
            let Some(b) = t.calm_at() else { continue };
            let share = meet(b.r, frame) / area(frame);
            let (from, to) = (s.time(t.from()), t.to() as f64 * s.step);
            let whole = from < scene.start + 0.15 && to > scene.start + s.film.reads(scene) - 0.15;
            let when = if whole { String::new() } else { format!(" {from:.1}–{to:.1}") };
            let go = moves(s, t);
            if t.sort == Sort::Words {
                if t.words.chars().filter(|c| c.is_alphanumeric()).count() == 0 {
                    continue;
                }
                let name = if t.who.starts_with('#') { format!("{} ", bare(&t.who)) } else { String::new() };
                items.push((1.2 + b.size / s.side(), from, format!("{name}\"{}\" {:.0} px{when}", tree::short(&t.words, 26), b.size)));
                continue;
            }
            let id = t.who.starts_with('#');
            if !id && (t.sort == Sort::Solid || share < 0.03) || !id && t.sort == Sort::Box && t.tints.is_empty() || !id && items.iter().any(|i| i.2.starts_with(bare(&t.who))) || t.who.starts_with(".pf-") || share > 0.97 && go.is_empty() || share < 0.004 {
                continue;
            }
            let mut said = format!("{} {:.0}% {}{when}", bare(&t.who), (share * 100.0).max(1.0), spot(s, b.r));
            let node = &s.film.scenes[t.scene].nodes[t.node];
            let loose = matches!(&node.kind, Kind::Drawing(d) if d.pieces.len() > 1) && t.who == node.label && node.moves.is_empty();
            if loose && !go.is_empty() {
                said += ", parts of it move";
            }
            for m in go.iter().take(if loose { 0 } else { 2 }) {
                said += &format!(", {}", m.2);
            }
            items.push((if id { 0.75 } else { 0.3 } + share.min(0.6) + if go.is_empty() { 0.0 } else { 0.2 }, from, said));
        }
        for t in s.tree.scene(&scene.id).map_or(vec![], |i| s.tree.inside(i)).into_iter().map(|i| &s.tree.tags[i]).filter(|t| matches!(t.name.as_str(), "shot" | "camera")) {
            let get = |k: &str| t.get(k).map_or(String::new(), |v| format!(" {}", tree::short(v, 24)));
            let at = t.get("at").map_or(String::new(), |v| format!(" from {}", tree::short(v, 16)));
            items.push((1.05, scene.start, format!("camera{}{}{}{at}", get("move"), t.get("on").or(t.get("to")).or(t.get("follow")).map_or(String::new(), |v| format!(" on {}", tree::short(v, 20))), get("zoom"))));
        }
        for w in s.tree.scene(&scene.id).map_or(vec![], |i| s.tree.inside(i)).into_iter().map(|i| &s.tree.tags[i]).filter(|t| t.name == "world") {
            if w.get("camera").is_some_and(|c| c.contains('{')) {
                items.push((1.05, scene.start, "the camera moves by a formula, so all 3D things move in the picture".into()));
            }
            if !s.tracks.iter().any(|t| t.scene == k && t.sort == Sort::Solid && t.who.starts_with('#')) {
                items.push((1.0, scene.start, "3D objects without an id, so not told here".into()));
            }
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut kept: Vec<&(f64, f64, String)> = vec![];
        let mut used = line.chars().count() + 14;
        for i in &items {
            let long = i.2.chars().count() + 3;
            if used + long <= left {
                used += long;
                kept.push(i);
            }
        }
        let rest = items.len() - kept.len();
        kept.sort_by(|a, b| a.1.total_cmp(&b.1));
        if !kept.is_empty() {
            line += &format!(": {}", kept.iter().map(|k| k.2.as_str()).collect::<Vec<_>>().join(" · "));
        }
        if rest > 0 {
            line += &format!(" · +{rest} more");
        }
        out += &line;
        out.push('\n');
    }
    out
}

fn covers(t: &Track, times: &[f64], step: f64) -> bool {
    times.iter().any(|at| t.spots.iter().any(|s| s.o > 0.3 && (s.f as f64 * step - at).abs() < step))
}

fn unseen(s: &Story, file: &Path, size: Size, log: &Log, src: &str) -> String {
    let now = past::text(file).ok();
    let same = |n: usize| past::fetch(file, n).ok() == now;
    let looks: Vec<usize> = log.all.iter().filter(|k| !k.looks.is_empty()).map(|k| k.n).collect();
    let Some(base) = log.seen() else {
        let some: Vec<f64> = looks.iter().rev().take(1).filter(|n| same(**n)).filter_map(|n| log.get(*n)).flat_map(|k| k.looks.iter().flat_map(|l| l.at.clone())).collect();
        return if some.is_empty() {
            let sheet = file.with_file_name(format!(".postyframes/{}-sheet.png", file.file_stem().map_or("film".into(), |s| s.to_string_lossy())));
            let drawn = log.checked.is_some_and(same) && sheet.is_file();
            format!("No `look` at it yet{}\n", if drawn { format!(", the last check drew {}", sheet.display()) } else { String::new() })
        } else {
            let mut some = some;
            some.sort_by(f64::total_cmp);
            format!("Looked at only at {} s, never as a whole\n", some.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(", ")) };
    };
    if same(base.n) {
        return format!("Looked at as a whole {}, nothing changed since\n", past::ago(base.when.max(1)));
    }
    let load = |n: usize| past::fetch(file, n).and_then(|t| past::film(file, &t, size));
    let Ok((old, was)) = load(base.n) else { return format!("Changed since the last look (version {}), and that version can't be read any more\n", base.n) };
    let step = same::pace(old.dur, s.film.dur);
    let fresh;
    let b = if (step - s.step).abs() > 1e-9 { fresh = Story::new(s.film, src, step); &fresh } else { s };
    let a = Story::new(&old, &was, step);
    let mut list: Vec<Change> = same::changes(&a, b, None);
    for n in looks.iter().rev().filter(|n| **n > base.n).take(3) {
        let Some(k) = log.get(*n) else { continue };
        let at: Vec<f64> = k.looks.iter().flat_map(|l| l.at.clone()).collect();
        let Ok((film, text)) = load(*n) else { continue };
        let then = Story::new(&film, &text, step);
        let moved = same::changes(&then, b, None);
        list.retain(|c| c.gone || moved.iter().any(|m| m.who == c.who && m.scene == c.scene) || !then.tracks.iter().any(|t| t.who == c.who && covers(t, &at, step)));
    }
    let mut said = same::whole(&a, b);
    said.truncate(3);
    let shown = 5usize.saturating_sub(said.len());
    said.extend(same::lines(&list, shown, true));
    if said.is_empty() {
        return format!("Changed since the last look (version {}), but nothing that shows\n", base.n);
    }
    format!("Changed since the last look (version {}), not looked at:\n{}", base.n, said.iter().map(|l| format!("  {}\n", tree::short(l, 150))).collect::<String>())
}

pub fn notes(src: &str, room: usize) -> String {
    let all: Vec<note::Note> = note::all(src).into_iter().filter(|n| !n.text.is_empty()).collect();
    if all.is_empty() {
        return String::new();
    }
    let each = (room / all.len()).clamp(60, 200);
    let mut out = "Notes:\n".to_string();
    for (i, n) in all.iter().enumerate() {
        if out.chars().count() + 60 > room {
            out += &format!("  +{} more <note> in the file\n", all.len() - i);
            break;
        }
        out += &format!("  {}: {}\n", if n.about.is_empty() { "film" } else { &n.about }, tree::short(&n.text, each));
    }
    out
}

pub fn tell(film: &Film, file: &Path, size: Size, list: &[Problem]) -> Result<String, String> {
    let text = past::text(file)?;
    let src = past::whole(file, &text);
    let s = Story::new(film, &src, same::pace(film.dur, film.dur));
    let log = Log::open(file);
    let errors = list.iter().filter(|p| p.error).count();
    let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let head = format!("{}: {:.1} s, {}×{}, {} fps, {}{}\n", file.file_name().map_or("film".into(), |n| n.to_string_lossy().to_string()), film.dur, film.w, film.h, film.fps, plural(film.scenes.len(), "scene"), if s.tree.tags.iter().any(|t| t.name == "world") { ", 3D" } else { "" });
    let mut tail = String::new();
    let mut hues: Vec<(usize, String)> = vec![];
    for t in s.tracks.iter().filter(|t| matches!(t.sort, Sort::Ground | Sort::Words)) {
        for c in &t.tints {
            match hues.iter_mut().find(|h| h.1 == *c) {
                Some(h) => h.0 += 1,
                None => hues.push((1, c.clone())),
            }
        }
    }
    let mut fonts: Vec<String> = s.tree.rules.iter().map(|r| r.body.as_str()).chain(s.tree.tags.iter().filter_map(|t| t.get("style"))).filter_map(|b| b.split("font-family:").nth(1)).map(|f| f.split([';', ',']).next().unwrap_or("").trim().trim_matches(['"', '\'']).to_string()).filter(|f| !f.is_empty()).collect();
    fonts.sort();
    fonts.dedup();
    tail += &format!("Grounds and words {}{}\n", hues.iter().take(6).map(|h| h.1.as_str()).collect::<Vec<_>>().join(" "), if fonts.is_empty() { String::new() } else { format!(" · {}", fonts.iter().take(3).cloned().collect::<Vec<_>>().join(", ")) });
    tail += &if film.cues.is_empty() { "Sound: none\n".to_string() } else { format!("Sound: {}{}\n", film.cues.iter().take(3).map(|c| format!("{} {:.1}–{:.1}", same::sound(c), c.start, c.end)).collect::<Vec<_>>().join(", "), if film.cues.len() > 3 { format!(" and {} more", film.cues.len() - 3) } else { String::new() }) };
    let home = file.parent().unwrap_or(Path::new(""));
    let mut files: Vec<String> = text.parts.keys().take(4).cloned().collect();
    let (brief, aside) = past::brief(film, file);
    if aside.is_none() && home.join("brief.md").is_file() {
        let name = brief.lines().find(|l| l.starts_with("## ")).map_or(String::new(), |l| format!(" (\"{}\")", tree::short(l.trim_start_matches(['#', ' ']), 40)));
        files.insert(0, format!("brief.md{name}"));
    }
    if !files.is_empty() {
        tail += &format!("Belongs to it: {}\n", files.join(", "));
    }
    tail += &format!("Findings: {}, {}\n", plural(errors, "error"), plural(list.len() - errors, "warning"));
    let mut open: Vec<&Problem> = list.iter().collect();
    open.sort_by_key(|p| !p.error);
    for p in open.iter().take(3) {
        tail += &format!("  {}{} [{}{}] {}\n", if p.error { "error " } else { "" }, p.code, p.place, p.time.map_or(String::new(), |t| format!(" {:.1} s", t.0)), tree::short(&p.text, 150));
    }
    if open.len() > 3 {
        tail += &format!("  +{} more: `postyframes check {}`\n", open.len() - 3, file.display());
    }
    let wrong = crate::retell::wrong(&log);
    if !wrong.is_empty() {
        tail += &format!("Named otherwise by a fresh reader (a hint): {}\n", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; "));
    }
    tail += &unseen(&s, file, size, &log, &src);
    if let Some(k) = log.all.iter().rfind(|k| k.out.is_some()) {
        let fresh = past::fetch(file, k.n).is_ok_and(|t| t == text);
        tail += &format!("Video: {}{}\n", k.out.as_deref().unwrap_or(""), if fresh { ", from this version".to_string() } else { format!(", from version {}, older than the film", k.n) });
    }
    if !log.all.is_empty() {
        tail += &format!("{} kept, the last is {}, {}\n", plural(log.all.len(), "version"), log.all[log.all.len() - 1].n, past::ago(log.all[log.all.len() - 1].when));
    }
    let used = head.chars().count() + tail.chars().count();
    let wishes = notes(&src, (MOST.saturating_sub(used) / 2).clamp(160, 480));
    let room = MOST.saturating_sub(used + wishes.chars().count());
    let all = format!("{head}{}{wishes}{tail}", scenes(&s, room));
    Ok(if all.chars().count() < 1500 { all } else { all.chars().take(1490).collect::<String>() + "…\n" })
}
