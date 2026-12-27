use crate::{css, film::Film, note, past::{self, Log, Text}, same::{self, Story}, tree::{self, Tree, bare}};
use std::{ops::Range, path::Path};

type Size = Option<(u32, u32)>;

fn touched(a: &Tree, b: &Tree) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut say = |w: String| if !out.contains(&w) { out.push(w) };
    let ids = |t: &Tree| t.tags.iter().enumerate().filter_map(|(i, x)| x.get("id").map(|id| (i, format!("{}{id}", if x.name == "scene" { "scene " } else { "#" })))).collect::<Vec<_>>();
    let (x, y) = (ids(a), ids(b));
    for (j, id) in &y {
        match x.iter().find(|p| p.1 == *id) {
            Some((i, _)) if a.own(*i) != b.own(*j) => say(id.clone()),
            None => say(format!("new {id}")),
            _ => {}
        }
    }
    x.iter().filter(|p| !y.iter().any(|q| q.1 == p.1)).for_each(|p| say(format!("{} gone", p.1)));
    for r in b.rules.iter().filter(|r| !a.rules.iter().any(|q| q.selector == r.selector && q.body == r.body)) {
        if !r.selector.contains('#') {
            say(r.selector.clone());
        }
    }
    if out.is_empty() && a.tags.len() != b.tags.len() {
        out.push(format!("{} elements, was {}", b.tags.len(), a.tags.len()));
    }
    out
}

pub fn list(file: &Path) -> String {
    let log = Log::open(file);
    let name = file.display();
    if log.all.is_empty() {
        return format!("No version of {name} is kept yet. Every check and render keeps the film as it is then\n");
    }
    let mut out = String::new();
    let mut before: Option<Tree> = None;
    for k in &log.all {
        let tree = past::fetch(file, k.n).ok().map(|t| tree::read(&past::whole(file, &t)));
        let what = match (&before, &tree) {
            (Some(a), Some(b)) => {
                let all = touched(a, b);
                let more = all.len().saturating_sub(4);
                if all.is_empty() { "changed words or values between the tags".into() } else { format!("changed {}{}", all.iter().take(4).map(|w| tree::short(w, 30)).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }) }
            }
            _ => "the first one kept".into(),
        };
        let found = k.errors.map_or(String::new(), |e| format!(", {e} error{} {} warning{}", if e == 1 { "" } else { "s" }, k.warnings, if k.warnings == 1 { "" } else { "s" }));
        let seen = if k.looks.iter().any(|l| l.whole) { ", looked at" } else if k.looks.is_empty() { "" } else { ", looked at in part" };
        out += &format!("{:>3}  {}, {}{found}{seen}: {what}\n", k.n, past::ago(k.when), k.by);
        before = tree;
    }
    let n = log.all[log.all.len() / 2].n;
    out + &format!("`postyframes diff {name} {n}`: what changed since version {n}. `postyframes back {name} {n}`: the whole film as it was. `postyframes back {name} {n} '#id'`: only that element\n")
}

fn pick(file: &Path, log: &Log, n: Option<usize>) -> Result<usize, String> {
    let now = past::text(file)?;
    n.map_or_else(|| log.all.iter().rev().map(|k| k.n).find(|n| past::fetch(file, *n).is_ok_and(|t| t != now)).ok_or_else(|| format!("{} has no other version yet. Every check and render keeps one", file.display())), Ok)
}

pub fn told(a: &Film, src_a: &str, b: &Film, src_b: &str, most: usize) -> (String, usize, usize) {
    let step = same::pace(a.dur, b.dur);
    let (x, y) = (Story::new(a, src_a, step), Story::new(b, src_b, step));
    let list = same::changes(&x, &y, None);
    let whole = same::whole(&x, &y);
    let mut out: String = whole.iter().map(|l| format!("{l}\n")).collect();
    out += &same::lines(&list, most, true).iter().map(|l| format!("{l}\n")).collect::<String>();
    (out, list.len() + usize::from(list.is_empty() && !whole.is_empty()), y.tracks.len().saturating_sub(list.iter().filter(|c| !c.gone).count()))
}

pub fn diff(file: &Path, size: Size, from: Option<usize>, to: Option<usize>) -> Result<String, String> {
    let log = Log::open(file);
    let now = past::text(file)?;
    let from = pick(file, &log, from)?;
    let old = past::fetch(file, from)?;
    let new = to.map_or(Ok(now), |n| past::fetch(file, n))?;
    let ((a, src_a), (b, src_b)) = (past::film(file, &old, size)?, past::film(file, &new, size)?);
    let (said, n, same) = told(&a, &src_a, &b, &src_b, 24);
    let until = to.map_or("now".into(), |n| format!("version {n}"));
    Ok(format!("From version {from} to {until}:\n{said}{n} changed, {same} unchanged\n"))
}

struct Edit {
    at: Range<usize>,
    put: String,
}

fn about(selector: &str, ids: &[String]) -> bool {
    selector.split(|c: char| !(c.is_alphanumeric() || "#-_".contains(c))).any(|w| w.find('#').is_some_and(|i| ids.iter().any(|id| *id == w[i..])))
}

fn frames(t: &Tree, i: usize) -> Vec<String> {
    let all: Vec<usize> = t.inside(i).into_iter().chain([i]).collect();
    let said: String = all.iter().filter_map(|k| t.own(*k).remove("animation")).collect::<Vec<_>>().join(" ");
    t.rules.iter().filter_map(|r| r.selector.strip_prefix("@keyframes ").map(str::trim)).filter(|n| said.split([' ', ',']).any(|w| w.eq_ignore_ascii_case(n))).map(str::to_string).collect()
}

fn element(now: &str, old: &str, who: &str) -> Result<String, String> {
    let (a, b) = (tree::read(old), tree::read(now));
    let find = |t: &Tree| t.find(who).first().copied().or(t.scene(who));
    let i = find(&a).ok_or_else(|| if !old.contains("<script") && !old.contains("<draw") { format!("{who} is not in that version") } else { format!("{who} is not written in the film itself: a script makes it. Take the whole film back") })?;
    let mut edits: Vec<Edit> = vec![];
    let piece = old[a.tags[i].all.clone()].to_string();
    if let Some(j) = find(&b) {
        edits.push(Edit { at: b.tags[j].all.clone(), put: piece });
    } else {
        let name = |t: &tree::Tag| t.get("id").map(|id| format!("#{id}")).or(t.get("class").and_then(|c| c.split_whitespace().next()).map(|c| format!(".{c}")));
        let mates: Vec<usize> = (0..a.tags.len()).filter(|k| a.tags[*k].up == a.tags[i].up && *k != i).collect();
        let there = |k: &usize| name(&a.tags[*k]).and_then(|n| if a.tags[*k].name == "scene" { b.scene(&n) } else { b.find(&n).first().copied() });
        let before = mates.iter().rev().filter(|k| **k < i).find_map(there).map(|k| b.tags[k].all.end);
        let after = mates.iter().filter(|k| **k > i).find_map(there).map(|k| b.tags[k].all.start);
        let home = || a.above(i).iter().find_map(|k| match a.tags[*k].name.as_str() {
            "scene" => a.tags[*k].get("id").and_then(|id| b.scene(id)),
            "film" | "svg" | "world" if name(&a.tags[*k]).is_none() => (0..b.tags.len()).find(|j| b.tags[*j].name == a.tags[*k].name),
            _ => there(k),
        }).map(|k| b.tags[k].all.end - (b.tags[k].name.len() + 3).min(b.tags[k].all.len()));
        let at = before.or(after).or_else(home).ok_or_else(|| format!("{who} is gone, and so is the place where it stood. Take its scene or the whole film back"))?;
        edits.push(Edit { at: at..at, put: format!("\n{piece}\n") });
    }
    let ids: Vec<String> = a.inside(i).into_iter().chain([i]).filter_map(|k| a.tags[k].get("id").map(|id| format!("#{id}"))).collect();
    let used = frames(&a, i);
    let mine = |r: &&tree::Rule| about(&r.selector, &ids);
    let mut add = String::new();
    for r in a.rules.iter().filter(mine) {
        match b.rules.iter().find(|q| q.selector == r.selector) {
            Some(q) if q.body == r.body => {}
            Some(q) => edits.push(Edit { at: q.all.clone(), put: old[r.all.clone()].to_string() }),
            None => add += &format!("    {}\n", &old[r.all.clone()]),
        }
    }
    for r in a.rules.iter().filter(|r| r.selector.strip_prefix("@keyframes ").is_some_and(|n| used.iter().any(|u| u == n.trim()))) {
        if !b.rules.iter().any(|q| q.selector == r.selector) {
            add += &format!("    {}\n", &old[r.all.clone()]);
        }
    }
    for q in b.rules.iter().filter(mine).filter(|q| !a.rules.iter().any(|r| r.selector == q.selector)) {
        edits.push(Edit { at: q.all.clone(), put: String::new() });
    }
    if !add.is_empty() {
        let at = b.tags.iter().find(|t| t.name == "style").map(|t| t.all.end - 8).ok_or("the film has no <style> to put the rules of that element back into")?;
        edits.push(Edit { at: at..at, put: add });
    }
    edits.sort_by_key(|e| std::cmp::Reverse((e.at.start, e.at.end)));
    let mut out = now.to_string();
    for e in edits {
        out.replace_range(e.at, &e.put);
    }
    Ok(out)
}

pub fn back(file: &Path, size: Size, n: usize, who: Option<&str>) -> Result<String, String> {
    let name = file.display();
    let mut log = Log::open(file);
    let now = past::text(file)?;
    let old = past::fetch(file, n)?;
    let mut new = now.clone();
    match who {
        None => {
            new = old.clone();
            for f in past::data(&old) {
                let here = || std::fs::read_to_string(file.parent().unwrap_or(Path::new("")).join(&f)).ok();
                match now.parts.get(&f).cloned().or_else(here) {
                    Some(t) => drop(new.parts.insert(f, t)),
                    None => drop(new.parts.remove(&f)),
                }
            }
        }
        Some(w) => {
            let inside = |t: &str| {
                let t = tree::read(t);
                !t.find(w).is_empty() || t.scene(w).is_some()
            };
            if inside(&old.film) || old.parts.is_empty() {
                new.film = element(&now.film, &old.film, w)?;
            } else {
                let (part, text) = old.parts.iter().find(|p| inside(p.1)).ok_or_else(|| format!("{w} is not in version {n}"))?;
                let was = now.parts.get(part).ok_or_else(|| format!("{part} is no longer part of the film. Take the whole film back"))?;
                new.parts.insert(part.clone(), element(was, text, w)?);
            }
        }
    }
    let what = who.unwrap_or("the film");
    if new == now {
        return Ok(format!("{what} is already as in version {n}\n"));
    }
    let (film, src) = past::film(file, &new, size).map_err(|e| format!("nothing was written: with {what} from version {n} the film can't be read. {e}"))?;
    let (first, src_a) = past::film(file, &old, size)?;
    let kept = log.keep(file, &now, "before going back");
    let write = |t: &Text| -> Result<(), String> {
        let home = file.parent().unwrap_or(Path::new(""));
        for (p, text) in t.parts.iter().filter(|(p, text)| now.parts.get(*p) != Some(text)) {
            std::fs::write(home.join(p), text).map_err(|e| format!("can't write {p}: {e}"))?;
        }
        std::fs::write(file, &t.film).map_err(|e| format!("can't write {name}: {e}"))
    };
    write(&new)?;
    let next = log.keep(file, &new, "back");
    log.close(file);
    let undo = format!("To undo: `postyframes back {name} {kept}`\n");
    let Some(w) = who else {
        let stays: Vec<String> = past::data(&old).into_iter().filter(|f| old.parts.get(f) != new.parts.get(f)).collect();
        let stays = if stays.is_empty() { String::new() } else { format!("{} changed since then and was not taken back: a data file says what is true now\n", stays.join(", ")) };
        return Ok(format!("{name} is as in version {n} again, kept as version {next}. {undo}{stays}"));
    };
    let step = same::pace(first.dur, film.dur);
    let (a, b) = (Story::new(&first, &src_a, step), Story::new(&film, &src, step));
    let (mine, was) = (same::belongs(&b.tree, w), same::belongs(&a.tree, w));
    let left = same::changes(&a, &b, Some(&|t| mine(t) || was(t)));
    let shared: Vec<String> = b.tree.find(w).first().map_or(vec![], |i| {
        let t = &b.tree.tags[*i];
        t.get("class").into_iter().flat_map(str::split_whitespace).map(|c| format!(".{c}")).filter(|c| {
            let body = |t: &Tree| t.rules.iter().find(|r| r.selector == *c).map(|r| css::split_top(&r.body, ';'));
            body(&a.tree) != body(&b.tree)
        }).collect()
    });
    let still = if left.is_empty() { String::new() } else { format!("Still different from version {n}: {}{}\n", same::lines(&left, 3, false).join("; "), if shared.is_empty() { ". The cause is outside it: its scene, what it stands in, a <let> or the camera".into() } else { format!(". {} is shared with others and was not taken back", shared.join(", ")) }) };
    let lost: Vec<String> = note::all(&now.film).iter().filter(|m| !note::all(&new.film).iter().any(|k| k.about == m.about)).map(|m| m.about.clone()).collect();
    let lost = if lost.is_empty() { String::new() } else { format!("The note for {} stood inside it and is gone too\n", lost.join(", ")) };
    Ok(format!("{} is as in version {n} again, the rest is untouched, kept as version {next}. {undo}{still}{lost}", bare(w)))
}
