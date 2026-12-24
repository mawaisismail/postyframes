use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

pub const FAILS: usize = 8_800;
pub const FINE: usize = 17_500;
pub const TAIL: usize = 1_000;
const LINE: usize = 700;

struct Page {
    text: String,
    left: usize,
    parts: usize,
    whole: bool,
}

static PAGE: Mutex<Page> = Mutex::new(Page { text: String::new(), left: 0, parts: 0, whole: true });

pub fn begin(most: usize, parts: usize) {
    if let Ok(mut p) = PAGE.lock() {
        *p = Page { text: String::new(), left: most, parts: parts.max(1), whole: false };
    }
}

static SHUT: AtomicBool = AtomicBool::new(false);

fn put(text: &str) {
    let mut out = std::io::stdout().lock();
    if !SHUT.load(Ordering::Relaxed) && out.write_all(text.as_bytes()).and_then(|_| out.flush()).is_err() {
        SHUT.store(true, Ordering::Relaxed);
    }
}

pub fn warn(text: std::fmt::Arguments) {
    let _ = std::io::stderr().lock().write_all(format!("{text}\n").as_bytes());
}

pub fn say(text: &str) {
    let Ok(mut p) = PAGE.lock() else { return };
    if p.whole {
        drop(p);
        put(text);
    } else {
        p.text += text;
    }
}

pub fn last(text: &str) {
    put(&format!("{text}\n"));
}

pub fn end(keep: &Path) {
    let Ok(mut p) = PAGE.lock() else { return };
    let text = std::mem::take(&mut p.text);
    let most = if p.parts == 0 { p.left + TAIL } else { p.left / p.parts };
    p.parts = p.parts.saturating_sub(1);
    let shown = if text.len() <= most { text } else { cut(&text, most, &kept(&text, keep)) };
    p.left = p.left.saturating_sub(shown.len());
    drop(p);
    put(&shown);
}

fn kept(text: &str, keep: &Path) -> Result<PathBuf, String> {
    let spare = std::env::temp_dir().join(keep.file_name().unwrap_or_default());
    [keep.to_path_buf(), spare]
        .into_iter()
        .find(|f| f.parent().is_none_or(|d| d.as_os_str().is_empty() || std::fs::create_dir_all(d).is_ok()) && std::fs::write(f, text).is_ok())
        .ok_or(format!("{} could not be written", keep.display()))
}

fn code(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start();
    let (error, rest) = line.strip_prefix("error ").map(|r| (true, r)).or_else(|| line.strip_prefix("warning ").map(|r| (false, r)))?;
    rest.split_once('[').map(|r| (error, r.0.trim())).filter(|r| !r.1.is_empty() && !r.1.contains(' '))
}

fn short(line: &str) -> String {
    if line.len() <= LINE { line.to_string() } else { format!("{} …", line[..line.floor_char_boundary(LINE)].trim_end()) }
}

pub fn cut(text: &str, most: usize, file: &Result<PathBuf, String>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let place = match file {
        Ok(f) => format!("in {}", f.display()),
        Err(m) => format!("not kept: {m}. Ask for one film or one moment (--at) to see it"),
    };
    let mut met: HashMap<(bool, &str), usize> = HashMap::new();
    let n = lines.len();
    let outside = lines.iter().position(|l| l.starts_with("Outside"));
    let rank: Vec<usize> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| match code(l) {
            Some(c) => {
                let nth = met.entry(c).or_default();
                *nth += 1;
                if c.0 { 10 + *nth } else { 1000 + *nth * 20 }
            }
            None if i + 6 >= n || i == 0 => 0,
            None if outside.is_some_and(|o| i >= o) => 2000 + i,
            None => 10_000 + i,
        })
        .collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| rank[*i]);
    let mut room = most.saturating_sub(230 + place.len() + 14 * met.len());
    let mut take = vec![false; n];
    for i in order {
        let size = short(lines[i]).len() + 1;
        if size > room {
            if rank[i] >= 10_000 {
                break;
            }
            continue;
        }
        room -= size;
        take[i] = true;
    }
    let mut lost: Vec<((bool, &str), usize)> = vec![];
    for c in (0..n).filter(|i| !take[*i]).filter_map(|i| code(lines[i])) {
        match lost.iter_mut().find(|l| l.0 == c) {
            Some(l) => l.1 += 1,
            None => lost.push((c, 1)),
        }
    }
    let other = (0..n).filter(|i| !take[*i] && code(lines[*i]).is_none()).count();
    let many = |n: usize, what: &str| format!("{n} more {what}{}", if n == 1 { "" } else { "s" });
    let kinds = |error: bool, what: &str| {
        let some: Vec<_> = lost.iter().filter(|l| l.0.0 == error).collect();
        (!some.is_empty()).then(|| format!("{} ({})", many(some.iter().map(|l| l.1).sum(), what), some.iter().map(|l| format!("{} {}", l.0.1, l.1)).collect::<Vec<_>>().join(", ")))
    };
    let left = [kinds(true, "error"), kinds(false, "warning"), (other > 0).then(|| many(other, "line"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let left = if left.is_empty() { "The ends of long lines (…)".to_string() } else { left };
    let told = format!("Shortened to fit one answer. {left}: all of it is {place}");
    let mut out = String::new();
    let mut said = false;
    let first = (0..n).find(|i| !take[*i]).unwrap_or(n);
    for i in 0..n {
        if i == first {
            out += &format!("{told}\n");
            said = true;
        }
        if take[i] {
            out += &short(lines[i]);
            out.push('\n');
        }
    }
    if !said {
        out += &format!("{told}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn errors_stay_and_the_rest_is_named() {
        let mut text = String::from("film.html\n");
        for i in 0..80 {
            text += &format!("warning crowded [s{i} at 1.00s] {}\n", "too much ".repeat(8));
        }
        text += "warning small [s1] tiny words\n";
        for i in 0..12 {
            text += &format!("error   cut-off [s{i} at 1.00s] {}\n", "a word is cut ".repeat(8));
        }
        text += "film.html: 12 errors, 81 warnings\n";
        let out = super::cut(&text, 3000, &Ok("all.txt".into()));
        assert!(out.len() <= 3000 && out.matches("error   cut-off").count() == 12, "{}\n{out}", out.len());
        assert!(out.contains("warning small") && out.contains("more warnings (crowded ") && out.contains("all.txt") && out.ends_with("81 warnings\n"), "{out}");
    }
}
