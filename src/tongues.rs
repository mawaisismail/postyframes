use crate::{
    check,
    film::{self, Film, Kind, Problem},
    lang::{HEARD, PACKED, SEEN, base, close_script, right_to_left},
    stale::{self, Spot, Way},
    truth,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};

type Pairs = Vec<(String, String)>;

pub struct Words {
    pub file: String,
    pub languages: Vec<String>,
    pub rows: Vec<(String, Vec<String>)>,
}

pub fn open(file: &str) -> Result<Words, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
    let all = truth::cells(&text);
    let shape = "The first line names the languages, then one line for each text:\nkey,en,de,ar\noffer,Order now,Jetzt bestellen,اطلب الآن";
    let head: Vec<String> = all.first().ok_or(format!("{file} is empty. {shape}"))?.iter().map(|c| c.trim().to_string()).collect();
    let languages: Vec<String> = head.iter().skip(1).filter(|h| !h.is_empty()).cloned().collect();
    if languages.is_empty() {
        return Err(format!("{file} names no language. {shape}"));
    }
    for (i, l) in languages.iter().enumerate() {
        if !(2..=12).contains(&l.len()) || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || parley::Language::parse(&l.replace('_', "-")).is_err() {
            return Err(format!("\"{l}\" in {file} is not a language code. Write en, de, ar, ja, pt-BR"));
        }
        if languages[..i].contains(l) {
            return Err(format!("{file} has two columns called {l}"));
        }
    }
    let mut rows: Vec<(String, Vec<String>)> = vec![];
    for (n, r) in all[1..].iter().enumerate() {
        let key = r.first().map_or("", |k| k.trim()).to_string();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || key.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!("{file}, line {}: \"{key}\" is not a key. A key has letters, digits, - and _, and the film writes it as {{{{offer}}}}", n + 2));
        }
        if rows.iter().any(|x| x.0.eq_ignore_ascii_case(&key)) {
            return Err(format!("{file} has two rows called {key}"));
        }
        if r.len() > head.len() {
            return Err(format!("{file}, row {key}: {} cells, the first line has {}. Put a text with a comma in quotes: \"One, two\"", r.len(), head.len()));
        }
        rows.push((key, head.iter().enumerate().skip(1).filter(|(_, h)| !h.is_empty()).map(|(i, _)| r.get(i).map_or(String::new(), |c| c.trim().to_string())).collect()));
    }
    if rows.is_empty() {
        return Err(format!("{file} has no text under its first line. {shape}"));
    }
    Ok(Words { file: file.to_string(), languages, rows })
}

impl Words {
    fn at(&self, lang: &str) -> Result<usize, String> {
        self.languages.iter().position(|l| l.eq_ignore_ascii_case(lang)).ok_or(format!("{} has no language \"{lang}\". It has: {}", self.file, self.languages.join(", ")))
    }

    pub fn column(&self, lang: &str) -> Result<Pairs, String> {
        let i = self.at(lang)?;
        Ok(self.rows.iter().map(|r| (r.0.clone(), r.1[i].clone())).chain([("lang".to_string(), lang.to_string())]).collect())
    }
}

pub fn column(file: &str, lang: &str) -> Result<Pairs, String> {
    open(file)?.column(lang)
}

pub fn count(text: &str) -> usize {
    text.replace("<br>", " ").chars().filter(|c| !matches!(*c as u32, 0x0300..=0x036f | 0x0591..=0x05c7 | 0x064b..=0x065f | 0x0e31 | 0x0e34..=0x0e3a | 0x0e47..=0x0e4e | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x2069 | 0xfe00..=0xfe0f)).count()
}

pub fn time(lang: &str, text: &str) -> f64 {
    let text = text.replace("<br>", " ");
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    let words = text.split_whitespace().count() as f64;
    0.35 + match base(lang).as_str() {
        "zh" => letters * 0.12,
        "ja" => letters * 0.13,
        "ko" => letters * 0.09,
        "th" | "lo" | "km" | "my" => letters * 0.055,
        _ => (words * 0.21).max(letters * 0.045),
    }
}

fn sample(lang: &str, own: &str) -> Vec<String> {
    let split = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    match base(lang).as_str() {
        "ja" => "今日の新しい仕事を簡単に始めて毎日の時間を大切に使いましょう".chars().map(String::from).collect(),
        "zh" => "今天开始使用新的工具让每天的工作更加简单并且节省时间".chars().map(String::from).collect(),
        "th" => ["เริ่ม", "งาน", "ใหม่", "วัน", "นี้", "ให้", "ง่าย", "และ", "เร็ว", "ขึ้น"].map(String::from).to_vec(),
        "ko" => split("오늘 새로운 일을 쉽게 시작하고 매일 시간을 아껴 보세요"),
        "ar" | "ur" | "fa" => split("ابدأ العمل الجديد اليوم بكل سهولة ووفر وقتك كل يوم"),
        "he" => split("מתחילים היום עבודה חדשה בקלות וחוסכים זמן בכל יום"),
        "hi" | "mr" | "ne" => split("आज नया काम आसानी से शुरू करें और हर दिन समय बचाएं"),
        "ru" | "uk" | "bg" | "sr" => split("Начните новую работу сегодня легко и берегите время каждый день"),
        "el" => split("Ξεκινήστε σήμερα τη νέα δουλειά εύκολα και κερδίστε χρόνο"),
        _ => split(own).iter().flat_map(|w| {
            let all: Vec<char> = w.chars().collect();
            let part = if all.len() > 10 { all.len().div_ceil(all.len().div_ceil(9)) } else { 10 };
            all.chunks(part).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>()
        }).collect(),
    }
}

fn filler(words: &[String], tight: bool, letters: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while count(&out) < letters && !words.is_empty() {
        let left = letters - count(&out);
        let gap = usize::from(!tight && !out.is_empty());
        let w = &words[i % words.len()];
        let w: String = if count(w) + gap <= left { w.clone() } else { w.chars().take(left.saturating_sub(gap)).collect() };
        if w.is_empty() {
            break;
        }
        if gap > 0 {
            out.push(' ');
        }
        out += &w;
        i += 1;
    }
    out
}

struct Seen {
    lines: usize,
    size: f64,
    held: f64,
    from: f64,
    scene: String,
    label: String,
    left: f64,
    right: f64,
    drawn: bool,
}

fn see(film: &Film, spots: &[Spot]) -> Option<Seen> {
    let mut best: Option<Seen> = None;
    for s in spots {
        let node = &film.scenes.get(s.0)?.nodes.get(s.1)?;
        let spans = stale::spans(film, &[*s]);
        let (from, to) = spans.iter().copied().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).unwrap_or((0.0, 0.0));
        let shot = crate::draw::shot(film, from + (to - from) * 0.7);
        let Some(f) = shot.facts.iter().find(|f| (f.scene, f.node) == (s.0, s.1)) else { continue };
        let (size, ink, drawn) = match (&node.kind, s.2) {
            (Kind::Text(t), _) => (t.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale, f.ink.iter().copied().reduce(|a, b| a.union(b)), false),
            (Kind::Drawing(_), Some(p)) => {
                let w = f.words.iter().find(|w| w.0 == p);
                (w.map_or(0.0, |w| w.2), w.map(|w| w.1), true)
            }
            _ => continue,
        };
        let ink = ink.unwrap_or(f.rect);
        let one = Seen { lines: if let Kind::Text(t) = &node.kind { t.lines.len().max(1) } else { 1 }, size, held: to - from, from, scene: film.scenes[s.0].id.clone(), label: node.label.split(" \"").next().unwrap_or("").to_string(), left: ink.x0, right: ink.x1, drawn };
        if best.as_ref().is_none_or(|b| one.size > b.size) {
            best = Some(one);
        }
    }
    best
}

fn breaks(film: &Film, spots: &[Spot]) -> Vec<String> {
    let found = spots.iter().find_map(|s| if let Kind::Text(t) = &film.scenes[s.0].nodes[s.1].kind { Some(t) } else { None });
    found.filter(|t| t.lines.len() > 1).map_or(vec![], |t| t.lines.iter().map(|r| t.words.get(r.clone()).unwrap_or("").trim().to_string()).collect())
}

const LAYOUT: [&str; 12] = ["off-screen", "overflow", "overlap", "edge", "spills", "covered", "cut-text", "crowded", "too-small", "never-seen", "voice-digits", "voice-language"];

struct Job<'a> {
    file: &'a Path,
    size: Option<(u32, u32)>,
    set: Pairs,
    words: &'a Words,
}

impl Job<'_> {
    fn load(&self, lang: &str, values: &Pairs) -> Result<(Film, Vec<Problem>), String> {
        let way = Way { size: self.size, set: self.set.clone(), language: Some(lang.to_string()), blur: true, ..Default::default() };
        crate::sound::DRY.set((base(lang) != "en").then_some(0));
        let made = stale::load(self.file, &way, values, &HashMap::new());
        crate::sound::DRY.set(None);
        made
    }

    fn problems(&self, film: &Film, first: Vec<Problem>) -> Vec<Problem> {
        if first.iter().any(|p| p.error && p.code != "voice") {
            return first;
        }
        let mut all = first;
        all.extend(check::check(film).into_iter().filter(|p| p.code != "too-fast"));
        all
    }
}

fn tight(lang: &str) -> bool {
    matches!(base(lang).as_str(), "ja" | "zh" | "th")
}

struct Room {
    lines: usize,
    letters: usize,
    each: usize,
}

fn room(job: &Job, lang: &str, values: &Pairs, name: &str, spots: &[Spot], own: &str, least: f64, most: usize) -> Option<Room> {
    let words = sample(lang, own);
    let tight = tight(lang);
    let with = |text: &str| -> Option<(Film, Vec<Problem>)> {
        let mut v = values.clone();
        v.iter_mut().filter(|x| x.0 == name).for_each(|x| x.1 = text.into());
        let (film, bad) = job.load(lang, &v).ok()?;
        let all = job.problems(&film, bad).into_iter().filter(|p| LAYOUT.contains(&p.code)).collect();
        Some((film, all))
    };
    let clear = with(&filler(&words, tight, 2))?.1;
    let test = |n: usize| -> Option<Room> {
        let text = filler(&words, tight, n);
        let (film, bad) = with(&text)?;
        let seen = see(&film, spots)?;
        if seen.size < least || !stale::fresh(&clear, bad).is_empty() {
            return None;
        }
        let rows = seen.lines;
        let long = breaks(&film, spots).iter().map(|l| count(l)).max().unwrap_or(n);
        Some(Room { lines: rows, letters: n, each: long })
    };
    let (mut lo, mut hi) = (1, most.clamp(8, 160) + 1);
    let mut best = None;
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        match test(m) {
            Some(r) => (best, lo) = (Some(r), m),
            None => hi = m,
        }
    }
    best
}

const ARROWS: [&str; 5] = ["arrow", "chevron", "caret", "next", "pointer"];

fn arrows(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        let Some(end) = rest[i..].find('>').map(|e| i + e) else { break };
        let tag = &rest[i + 1..end];
        rest = &rest[end + 1..];
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if name.is_empty() || ["style", "film", "scene", "source", "camera", "sound", "audio", "voice"].contains(&name) || tag.contains("mirror=") {
            continue;
        }
        let a = crate::parts::attrs(&tag[name.len()..]);
        let id = a.get("id").map(|v| format!("#{v}"));
        let class = a.get("class").and_then(|v| v.split_whitespace().next()).map(|v| format!(".{v}"));
        let icon = a.get("name").filter(|_| name == "icon").map(|v| v.to_string());
        let hit = |s: &Option<String>| s.as_ref().is_some_and(|s| ARROWS.iter().any(|a| s.to_lowercase().contains(a)) && !["up", "down"].iter().any(|d| s.to_lowercase().ends_with(d)));
        if hit(&icon) || hit(&id) || hit(&class) {
            let said = id.or(class).unwrap_or(format!("<icon name=\"{}\">", icon.unwrap_or_default()));
            if !out.contains(&said) {
                out.push(said);
            }
        }
    }
    out
}

fn typed(film: &Film, spots: &BTreeMap<String, Vec<Spot>>, text: &str) -> Vec<String> {
    let mine: Vec<&Spot> = spots.values().flatten().collect();
    let mut out: Vec<String> = vec![];
    for (said, spot) in stale::words(film) {
        let short: String = said.split_whitespace().collect::<Vec<_>>().join(" ");
        if mine.contains(&&spot) || out.contains(&short) || short.contains('{') || short.chars().filter(|c| c.is_alphabetic()).count() < 2 || !text.contains(said.split_whitespace().max_by_key(|w| w.len()).unwrap_or("")) {
            continue;
        }
        out.push(short);
    }
    out
}

fn list(all: &[String], most: usize) -> String {
    let more = all.len().saturating_sub(most);
    all[..all.len() - more].join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() }
}

pub fn check_all(file: &str, words_file: &str, only: Option<&str>, size: Option<(u32, u32)>, set: &[(String, String)], as_json: bool) -> Result<bool, String> {
    let words = open(words_file)?;
    let path = Path::new(file);
    let raw = std::fs::read_to_string(path).map_err(|e| format!("can't read {file}: {e}"))?;
    let text = truth::split(&film::joined(&raw.replace("\r\n", "\n"), path)?).0;
    let used: BTreeSet<String> = text.split("{{").skip(1).filter_map(|p| p.split_once("}}")).map(|p| p.0.split('|').next().unwrap_or("").trim().to_lowercase()).collect();
    let keys: Vec<&(String, Vec<String>)> = words.rows.iter().filter(|r| used.contains(&r.0.to_lowercase())).collect();
    if keys.is_empty() {
        return Err(format!("{file} uses none of the keys in {words_file}. Write {{{{{}}}}} in the film where that text belongs", words.rows[0].0));
    }
    let job = Job { file: path, size, set: set.to_vec(), words: &words };
    let first = words.languages[0].clone();
    let home = words.column(&first)?;
    let known: BTreeSet<&str> = keys.iter().map(|k| k.0.as_str()).collect();
    let (main, bad) = job.load(&first, &home)?;
    if let Some(p) = bad.iter().find(|p| p.error && p.code != "voice") {
        return Err(format!("the film can't be read in {first}, the first language: {}", crate::show(p)));
    }
    let mut spots: BTreeMap<String, Vec<Spot>> = BTreeMap::new();
    for k in &keys {
        let mut v = home.clone();
        v.iter_mut().filter(|x| x.0 == k.0).for_each(|x| x.1 += " x");
        if let Ok((other, _)) = job.load(&first, &v) {
            let found = stale::differs(&main, &other).into_iter().filter(|s| matches!((&main.scenes[s.0].nodes[s.1].kind, s.2), (Kind::Text(_), _) | (Kind::Drawing(_), Some(_)))).collect::<Vec<_>>();
            spots.insert(k.0.clone(), found);
        }
    }
    let start = job.problems(&main, bad);
    let mains: BTreeMap<&str, Seen> = spots.iter().filter_map(|(k, s)| Some((k.as_str(), see(&main, s)?))).collect();
    let mut fine = true;
    let mut shown = vec![];
    let (mut mute, mut fonts) = (vec![], BTreeMap::<String, Vec<String>>::new());
    let which: Vec<String> = match only {
        Some(o) => vec![words.languages[words.at(o)?].clone()],
        None => words.languages.clone(),
    };
    for lang in &which {
        let turned = right_to_left(lang);
        let i = words.at(lang)?;
        let mut values = words.column(lang)?;
        let empty: Vec<&str> = keys.iter().filter(|k| k.1[i].is_empty() && spots.get(&k.0).is_some_and(|s| !s.is_empty())).map(|k| k.0.as_str()).collect();
        let silent: Vec<&str> = keys.iter().filter(|k| k.1[i].is_empty() && !empty.contains(&k.0.as_str()) && !text.replace(' ', "").contains(&format!("{{{{{}|", k.0))).map(|k| k.0.as_str()).collect();
        for k in &empty {
            let own = home.iter().find(|h| h.0 == **k).map_or("Word", |h| h.1.as_str());
            let fill = filler(&sample(lang, own), tight(lang), 3);
            values.iter_mut().filter(|v| v.0 == **k).for_each(|v| v.1 = fill.clone());
        }
        for k in &silent {
            let own = home.iter().find(|h| h.0 == **k).map_or(String::new(), |h| h.1.clone());
            values.iter_mut().filter(|v| v.0 == **k).for_each(|v| v.1 = own.clone());
        }
        SEEN.with_borrow_mut(BTreeMap::clear);
        HEARD.set(true);
        let loaded = job.load(lang, &values);
        HEARD.set(false);
        let (film, bad) = match loaded {
            Ok(f) => f,
            Err(m) => {
                fine = false;
                shown.push((lang.clone(), vec![format!("can't be read: {m}")], vec![]));
                continue;
            }
        };
        if bad.iter().any(|p| p.code == "voice" && p.text.starts_with(crate::lang::MUTE)) {
            mute.push(lang.clone());
        }
        let bad: Vec<Problem> = bad.into_iter().filter(|p| !(p.code == "voice" && p.text.starts_with(crate::lang::MUTE))).collect();
        let all = job.problems(&film, bad);
        let mut wrong: Vec<Problem> = if *lang == first { all } else { stale::fresh(&start, all) }.into_iter().filter(|p| p.error || LAYOUT.contains(&p.code)).collect();
        let (mut lines, mut notes) = (vec![], vec![]);
        SEEN.with_borrow(|s| {
            for (font, letters) in s {
                if font.is_empty() {
                    lines.push(format!("no font here has {}: they show as empty boxes. Put a font with them in fonts/ beside the film and name it: font-family: Inter, \"Noto Sans …\"", letters.iter().take(12).map(|c| c.to_string()).collect::<Vec<_>>().join(" ")));
                } else if !PACKED.iter().any(|p| font.starts_with(p)) && !letters.is_empty() {
                    fonts.entry(font.clone()).or_default().push(lang.clone());
                }
            }
        });
        for (name, places) in &spots {
            let said = values.iter().find(|v| v.0 == *name).map_or("", |v| v.1.as_str());
            let Some(now) = see(&film, places) else { continue };
            let main = mains.get(name.as_str());
            let blank = empty.contains(&name.as_str());
            let short: String = said.split_whitespace().collect::<Vec<_>>().join(" ");
            let start: String = short.chars().take(12).collect();
            let mine: Vec<Problem> = wrong.extract_if(.., |p| !blank && !start.is_empty() && (p.text.contains(&format!("\"{start}")) || p.text.contains(&format!("{} \"", now.label)) && now.label.starts_with('#'))).collect();
            let shrunk = main.is_some_and(|m| now.size < m.size * 0.75);
            let least = main.map_or(0.0, |m| m.size * 0.75);
            if !mine.is_empty() || shrunk || blank {
                let long_word = if tight(lang) { 0 } else { short.split_whitespace().map(count).max().unwrap_or(0) };
                let own = if said.is_empty() || blank { home.iter().find(|h| h.0 == *name).map_or("", |h| h.1.as_str()) } else { said };
                let most = count(own).max(count(&short)) * if blank { 3 } else { 1 };
                let fit = room(&job, lang, &values, name, places, own, least, most);
                let fit = fit.map_or("no text fits here: give it a larger box or a smaller size".to_string(), |r| {
                    let most = if !blank && long_word <= r.each && r.letters >= count(&short) { count(&short).max(2) - 1 } else { r.letters };
                    let tail = if r.lines > 1 || long_word > r.each { format!(", no word longer than {}", r.each) } else { String::new() };
                    format!("room for {most} letters{}{tail} at {:.0} px, tested", if r.lines > 1 { format!(" on {} lines", r.lines) } else { " on 1 line".into() }, main.map_or(now.size, |m| if shrunk { least } else { m.size }))
                });
                if blank {
                    lines.push(format!("{name}  empty. {fit}. {first} says \"{}\" ({} letters)", own, count(own)));
                } else {
                    let what: Vec<String> = mine.iter().map(|p| format!("{}: {}", p.code, p.text.trim_end_matches('.'))).take(2).collect();
                    let small = if shrunk { vec![format!("shrinks to {:.0} px, {first} has {:.0}", now.size, main.map_or(0.0, |m| m.size))] } else { vec![] };
                    let long = short.split_whitespace().max_by_key(|w| count(w)).filter(|w| count(w) >= 14).map_or(String::new(), |w| format!(", longest word {} letters", count(w)));
                    lines.push(format!("{name}  {} letters{} at {:.0} px{long}. {fit}\n      {}", count(&short), if now.lines > 1 { format!(" on {} lines", now.lines) } else { String::new() }, now.size, small.into_iter().chain(what).collect::<Vec<_>>().join("\n      ")));
                }
            }
            if blank {
                continue;
            }
            let need = time(lang, said);
            if now.held + 0.05 < need && now.held > 0.0 {
                lines.push(format!("{name}  needs about {need:.1} s to be read, it is there {:.1} s from {:.1} s. Make scene \"{}\" {:.1} s longer, bring it in earlier, or use fewer words", now.held, now.from, now.scene, (need - now.held).max(0.1)));
            }
            let rows = breaks(&film, places);
            if rows.len() > 1 && said.chars().any(close_script) {
                let last = rows.last().map_or(0, |r| count(r));
                notes.push(format!("{name} breaks as {}{}", rows.join(" | "), if last == 1 { ". One letter stands alone in the last line. <br> in the text sets the break" } else { "" }));
            } else if !now.drawn && main.is_some_and(|m| m.lines != now.lines) && mine.is_empty() {
                notes.push(format!("{name} takes {} line{}, {first} {}", now.lines, if now.lines == 1 { "" } else { "s" }, main.map_or(0, |m| m.lines)));
            }
            if turned && !now.drawn && now.left < film.w as f64 * 0.2 && now.right < film.w as f64 * 0.7 && !now.label.is_empty() {
                notes.push(format!("{} starts at the left, x {:.0} to {:.0}. Readers of {lang} start at the right: add mirror=\"rtl\" to the box that has left: …", now.label, now.left, now.right));
            }
            if turned {
                for a in said.chars().filter(|c| "→➜➔➝›»▶⟶".contains(*c)) {
                    notes.push(format!("{name} has \"{a}\", which points right. In {lang} forward is left: write ←"));
                }
            }
        }
        for p in &wrong {
            lines.push(crate::show(p));
        }
        if !silent.is_empty() {
            lines.push(format!("no value for {}", silent.join(", ")));
        }
        if turned {
            let marks = arrows(&text);
            if !marks.is_empty() {
                notes.push(format!("{} may point along the reading. In {lang} that is to the left: add mirror=\"rtl\" to it, and it is flipped only there", list(&marks, 4)));
            }
        }
        fine &= lines.is_empty() && !mute.contains(lang);
        shown.push((lang.clone(), lines, notes));
    }
    let extra: Vec<String> = words.rows.iter().filter(|r| !known.contains(r.0.as_str())).map(|r| r.0.clone()).collect();
    let fixed = typed(&main, &spots, &text);
    if as_json {
        let all: Vec<_> = shown.iter().map(|(l, a, b)| serde_json::json!({"language": l, "ok": a.is_empty() && !mute.contains(l), "problems": a, "notes": b, "voice": !mute.contains(l)})).collect();
        println!("{}", serde_json::json!({"ok": fine, "languages": all, "fonts_of_this_machine": fonts, "keys_not_used": extra, "typed_into_the_film": fixed, "translation_checked": false}));
        return Ok(fine);
    }
    for (lang, lines, notes) in &shown {
        println!("{lang}  {}{}", if lines.is_empty() { "fits".to_string() } else { format!("{} to fix", lines.len()) }, if right_to_left(lang) { ", runs from the right" } else { "" });
        lines.iter().for_each(|l| println!("    {l}"));
        notes.iter().for_each(|l| println!("    note: {l}"));
    }
    if !mute.is_empty() {
        println!("voice  no built-in voice speaks {}: {} a recording: add a row voice,…,{}.wav to {words_file} and write <voice src=\"{{{{voice|}}}}\">", mute.join(", "), if mute.len() == 1 { "it needs" } else { "they need" }, mute[0]);
    }
    if !fonts.is_empty() {
        let all: Vec<String> = fonts.iter().map(|(f, l)| format!("{} {f}", l.join(" and "))).collect();
        println!("font  not from the film: {}. Another machine may lack them. To be sure, put a font in fonts/ beside the film and name it after your own: font-family: Inter, \"Noto Sans JP\"", all.join(", "));
    }
    if !extra.is_empty() {
        println!("not used by the film: {}", list(&extra, 8));
    }
    if !fixed.is_empty() {
        println!("the same in every language, typed into the film: {}", list(&fixed.iter().map(|f| format!("\"{}\"", f.chars().take(40).collect::<String>())).collect::<Vec<_>>(), 6));
    }
    println!("Letters and reading times are measured or estimated for this layout. Whether a translation is right or sounds natural was not checked: ask someone who speaks the language");
    Ok(fine)
}

pub fn stills(file: &str, words_file: &str, only: Option<&str>, size: Option<(u32, u32)>, set: &[(String, String)], at: &[f64], out: &str) -> Result<bool, String> {
    let words = open(words_file)?;
    let which: Vec<String> = match only {
        Some(o) => vec![words.languages[words.at(o)?].clone()],
        None => words.languages.clone(),
    };
    let job = Job { file: Path::new(file), size, set: set.to_vec(), words: &words };
    let mut rows: Vec<Vec<image::RgbaImage>> = vec![];
    for l in &which {
        let (film, bad) = job.load(l, &job.words.column(l)?).map_err(|m| format!("{l}: {m}"))?;
        if let Some(p) = bad.iter().find(|p| p.error && p.code != "voice") {
            return Err(format!("{l}: {}", crate::show(p)));
        }
        let times = if at.is_empty() { vec![film.dur / 2.0] } else { at.to_vec() };
        let mut canvas = crate::draw::Canvas::new(&film);
        let wide = if which.len() * times.len() == 1 { film.w as u32 } else if film.w > film.h { 640 } else { 360 }.min(film.w as u32);
        let mut row = vec![];
        for t in times {
            let px = crate::render::over_grey(canvas.average(&film, t.clamp(0.0, film.dur - 0.01), 1, 0.0));
            let full = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
            row.push(image::imageops::resize(&full, wide, (film.h as f64 * wide as f64 / film.w as f64).round() as u32, image::imageops::FilterType::CatmullRom));
        }
        rows.push(row);
    }
    let (w, h, across) = (rows[0][0].width() + 8, rows[0][0].height() + 8, rows[0].len());
    let columns = if across > 1 { across } else { rows.len().min(if w > h { 2 } else { 5 }) };
    let all: Vec<&image::RgbaImage> = rows.iter().flatten().collect();
    let mut page = image::RgbaImage::from_pixel(columns as u32 * w + 8, all.len().div_ceil(columns) as u32 * h + 8, image::Rgba([128, 128, 128, 255]));
    for (i, p) in all.iter().enumerate() {
        image::imageops::replace(&mut page, *p, (8 + (i % columns) as u32 * w) as i64, (8 + (i / columns) as u32 * h) as i64);
    }
    image::DynamicImage::ImageRgba8(page).to_rgb8().save(out).map_err(|e| format!("can't write {out}: {e}"))?;
    println!("{out}  {}: {}", if across > 1 { "one language in each row" } else { "left to right, then down" }, which.join(", "));
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn letters_and_times_follow_the_script() {
        assert_eq!(super::count("สั่งซื้อ"), 4);
        assert_eq!(super::count("Jetzt"), 5);
        assert!(super::time("ja", "仕事に戻ろう") > super::time("en", "Back"));
        assert!(super::right_to_left("ar-AE") && super::right_to_left("ur") && !super::right_to_left("arn"));
    }
}
