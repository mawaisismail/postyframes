use crate::voice::{piece, store};
use std::{fs, path::Path};

const SEEN: &str = "read on 23 December 2026";

struct Tune {
    name: &'static str,
    title: &'static str,
    author: &'static str,
    page: &'static str,
    file: &'static str,
    size: u64,
    sum: &'static str,
    feel: &'static str,
    facts: Vec<&'static str>,
    skip: &'static str,
    credit: &'static str,
}

impl Tune {
    fn lasts(&self) -> f64 {
        let whole = self.facts.iter().find_map(|f| f.split(" s, ").next().and_then(|n| n.parse::<f64>().ok())).unwrap_or(0.0);
        whole - self.skip.trim_end_matches('s').parse::<f64>().unwrap_or(0.0)
    }

    fn proven(&self) -> bool {
        self.credit.is_empty()
    }

    fn owed(&self) -> Option<String> {
        match self.credit.split_once(": ")? {
            ("asks", line) => Some(format!("FreePD listed it as CC0, but the composer's own page asks for a credit: {line}")),
            (_, line) => Some(format!("FreePD listed it as CC0; we found no such word by the composer. Give this credit to be safe: {line}")),
        }
    }

    fn proof(&self) -> String {
        let (terms, stated) = self.owed().map_or(("CC0 1.0, public domain dedication: creativecommons.org/publicdomain/zero/1.0".to_string(), "Licence and author"), |o| (o, "Listed with this author and CC0"));
        format!("\"{}\" by {}\n{terms}\n{stated} as stated on {}, {SEEN}\nFile: {}\nsha256 {}\n", self.title, self.author, self.page, self.file, self.sum)
    }
}

fn all() -> Vec<Tune> {
    include_str!("../assets/music.txt")
        .split("\n= ")
        .filter_map(|block| {
            let mut lines = block.trim_start_matches("= ").lines();
            let head: Vec<&str> = lines.next()?.split(" |").map(str::trim).collect();
            let [name, title, author, page, file, size, sum, credit] = head[..] else { return None };
            let feel = lines.next()?;
            let facts: Vec<&str> = lines.filter(|l| !l.trim().is_empty()).collect();
            let skip = facts.iter().find_map(|f| f.split("Best 10 s: skip=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("0s");
            Some(Tune { name, title, author, page, file, size: size.parse().ok()?, sum, feel, facts, skip, credit })
        })
        .collect()
}

fn show(t: &Tune) -> String {
    let lines: Vec<String> = t.facts.iter().map(|f| f.to_string()).chain([format!("{} \"{}\" by {}, {} ({SEEN})", t.owed().map_or("CC0: free in any film, no credit needed.".to_string(), |o| o + "."), t.title, t.author, t.page)]).collect();
    format!("{:<22} {}\n{}", t.name, t.feel, lines.iter().map(|l| format!("{:<22} {l}\n", "")).collect::<String>())
}

fn alike(word: &str) -> &'static [&'static str] {
    const SAME: [&[&str]; 10] = [
        &["calm", "quiet", "soft", "gentle", "peaceful", "relaxed", "relaxing", "chill"],
        &["happy", "cheerful", "joyful", "fun", "positive", "upbeat"],
        &["modern", "tech", "technology", "electronic", "digital", "software", "app", "synth"],
        &["warm", "cosy", "cozy", "food", "home", "bakery", "coffee"],
        &["elegant", "luxury", "beauty", "fashion", "classy"],
        &["energetic", "energy", "fast", "driving", "sport", "power"],
        &["epic", "big", "cinematic", "trailer", "dramatic"],
        &["playful", "kids", "children", "toys", "pets", "cute"],
        &["dreamy", "night", "sleep", "space", "ambient"],
        &["jazz", "jazzy", "funk", "funky", "groovy", "cool"],
    ];
    SAME.iter().find(|s| s.contains(&word)).copied().unwrap_or(&[])
}

pub fn music(words: &[String], out: Option<&str>) -> Result<String, String> {
    let shelf = all();
    if words.first().is_some_and(|w| w == "get") {
        let name = words.get(1).ok_or("which piece? `postyframes music get inspiration`")?;
        let t = shelf.iter().find(|t| t.name == name).ok_or(format!("there is no piece called \"{name}\". See them all: `postyframes music`"))?;
        let to = out.map_or(format!("{name}.mp3"), str::to_string);
        fs::copy(keep(t)?, &to).map_err(|e| format!("can't write {to}: {e}"))?;
        let proof = Path::new(&to).with_extension("licence.txt");
        fs::write(&proof, t.proof()).map_err(|e| e.to_string())?;
        let src = Path::new(&to).file_name().map_or(to.clone(), |n| n.to_string_lossy().to_string());
        return Ok(format!("{to}, with its licence in {}\n{}Use it: <audio src=\"{src}\" skip=\"{}\" volume=\"0.35\" fade-out=\"1.5s\"/>\nThen `postyframes hear film.html` tells how far the voice stands above it.\n", proof.display(), show(t), t.skip));
    }
    if words.is_empty() {
        let list: String = shelf.iter().map(|t| format!("  {:<22} {}{}\n", t.name, t.feel, if t.proven() { "" } else { " (give a credit)" })).collect();
        return Ok(format!("{} pieces of free music, {} of them CC0 without a credit, each with its licence. Ask by feeling, use or instrument: `postyframes music calm piano`. Then: `postyframes music get <name>`\n\n{list}", shelf.len(), shelf.iter().filter(|t| t.proven()).count()));
    }
    if let [one] = words
        && let Some(t) = shelf.iter().find(|t| t.name == one)
    {
        return Ok(show(t));
    }
    let asked: Vec<String> = words.iter().flat_map(|w| w.split_whitespace()).map(str::to_lowercase).collect();
    let mut found: Vec<((usize, usize), &Tune)> = shelf
        .iter()
        .map(|t| {
            let has = |w: &str| t.feel.split([',', ' ']).chain(t.name.split('-')).any(|f| f == w);
            let worth: Vec<usize> = asked.iter().map(|w| if has(w) { 3 } else { usize::from(alike(w).iter().any(|a| has(a))) * 2 }).collect();
            ((worth.iter().filter(|v| **v > 0).count(), worth.iter().sum()), t)
        })
        .filter(|x| x.0.1 > 0)
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse((x.0, x.1.proven())));
    if found.is_empty() {
        let mut feels: Vec<&str> = shelf.iter().flat_map(|t| t.feel.split(", ")).collect();
        feels.sort();
        feels.dedup();
        return Ok(format!("no piece for \"{}\". Words that find something: {}\n", words.join(" "), feels.join(", ")));
    }
    let fits = |w: &str, t: &Tune| t.feel.split([',', ' ']).chain(t.name.split('-')).any(|f| f == w || alike(w).contains(&f));
    let mut lead = String::new();
    if asked.len() > 1 && found[0].0.0 < asked.len() {
        let mut first: Vec<usize> = vec![];
        for w in &asked {
            if let Some(k) = (0..found.len()).find(|k| fits(w, found[*k].1)).filter(|k| !first.contains(k)) {
                first.push(k);
            }
        }
        let said: Vec<String> = first.iter().take(3).map(|k| format!("{} is {}", found[*k].1.name, asked.iter().filter(|w| fits(w, found[*k].1)).map(String::as_str).collect::<Vec<_>>().join(" and "))).collect();
        lead = format!("No piece is all of this: {}. Nearest: {}.\n\n", asked.join(", "), said.join(", "));
        let mut order = first;
        order.extend((0..found.len()).filter(|k| !order.contains(k)).collect::<Vec<_>>());
        found = order.into_iter().map(|k| found[k]).collect();
    }
    let more = found.len().saturating_sub(3);
    Ok(format!("{lead}{}{}Take one: `postyframes music get {}`\n", found.iter().take(3).map(|x| show(x.1) + "\n").collect::<String>(), if more > 0 { format!("{more} more fit less well; add a word to choose among them.\n") } else { String::new() }, found[0].1.name))
}

fn keep(t: &Tune) -> Result<std::path::PathBuf, String> {
    let file = store()?.join("music").join(format!("{}.mp3", t.name));
    piece(&file, t.file, t.size, t.sum).map_err(|why| format!("\"{}\" is not on this computer yet and could not be fetched ({why}). Run this once where the network is open, for example during setup: `postyframes fetch music {}`. It fills {}; set PF_STORE to use another folder, then and now. Or use your own: <audio src=\"music.mp3\"/>", t.name, t.name, file.parent().unwrap_or(&file).display()))?;
    Ok(file)
}

pub fn fetch(names: &[String]) -> Result<String, String> {
    let shelf = all();
    if let Some(n) = names.iter().find(|n| !shelf.iter().any(|t| t.name == *n)) {
        return Err(format!("there is no piece called \"{n}\". See them all: `postyframes music`"));
    }
    let want: Vec<&Tune> = shelf.iter().filter(|t| names.is_empty() || names.iter().any(|n| n == t.name)).collect();
    eprintln!("Fetching {} pieces of music ({} MB)", want.len(), want.iter().map(|t| t.size).sum::<u64>() / 1_000_000);
    for t in &want {
        keep(t)?;
    }
    Ok(format!("{} pieces of music are in {}. `postyframes music get <name>` now works without network", want.len(), store()?.join("music").display()))
}

const MOODS: [(&[&str], &[(&str, i32)]); 12] = [
    (&["doctor", "clinic", "patients", "practice", "dentist", "therapy", "hospital", "health"], &[("calm", 3), ("warm", 3), ("relaxed", 2), ("elegant", 1)]),
    (&["coffee", "bread", "bakery", "menu", "restaurant", "kitchen", "pastry", "pizza", "baked", "oven"], &[("food", 3), ("warm", 3), ("happy", 1), ("relaxed", 1)]),
    (&["app", "software", "api", "code", "developers", "terminal", "install", "ai", "data", "cloud", "engine"], &[("technology", 3), ("modern", 3), ("software", 2), ("uplifting", 1)]),
    (&["concert", "festival", "bands", "band", "dj", "party", "stage", "music"], &[("energetic", 3), ("driving", 2), ("groove", 2), ("groovy", 2)]),
    (&["bike", "bikes", "scooter", "sport", "gym", "training", "run", "race"], &[("energetic", 2), ("joyful", 3), ("groove", 2), ("sport", 1)]),
    (&["hotel", "beach", "island", "travel", "holiday", "trip", "tours"], &[("travel", 3), ("summer", 3), ("joyful", 1)]),
    (&["handmade", "oak", "workshop", "wood", "chairs", "pottery", "craft", "carved"], &[("warm", 3), ("guitar", 2), ("story", 2), ("home", 2)]),
    (&["school", "learn", "course", "courses", "language", "teachers", "lessons", "classes"], &[("hopeful", 3), ("positive", 2), ("inspiring", 2), ("light", 1)]),
    (&["kids", "toys", "kindergarten", "playground", "puppies", "pets"], &[("playful", 3), ("kids", 3), ("happy", 1)]),
    (&["fashion", "jewellery", "jewelry", "perfume", "beauty", "wedding", "skin"], &[("elegant", 3), ("romantic", 2), ("calm", 1)]),
    (&["consulting", "insurance", "finance", "investment", "legal", "business", "team", "teams"], &[("corporate", 3), ("confident", 2), ("positive", 1)]),
    (&["wine", "cocktails", "bar", "jazz", "hotel", "lounge"], &[("jazz", 3), ("relaxed", 2), ("cool", 1)]),
];

pub struct Laid {
    pub src: String,
    pub skip: String,
    pub said: String,
}

fn chosen<'a>(shelf: &'a [Tune], text: &str, secs: f64, scenes: usize) -> Option<&'a Tune> {
    let low = text.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut want: std::collections::BTreeMap<&str, i32> = Default::default();
    for (names, feels) in &MOODS {
        let n = words.iter().filter(|w| names.contains(w)).count().min(6) as i32;
        feels.iter().for_each(|(f, k)| *want.entry(f).or_default() += k * n);
    }
    if want.values().all(|v| *v == 0) {
        want.extend([("positive", 3), ("inspiring", 2), ("light", 1)]);
    }
    let most = want.values().copied().max().unwrap_or(1).max(1);
    let quick = secs / (scenes.max(1) as f64) < 2.6;
    let marked: Vec<(i32, &Tune)> = shelf.iter().filter(|t| t.proven() && t.lasts() >= secs + 2.0).map(|t| {
        let feels: Vec<&str> = t.feel.split(", ").collect();
        let mood: i32 = feels.iter().map(|f| want.get(f).copied().unwrap_or(0) * 100 / most).sum();
        let pace = if ["energetic", "driving"].iter().any(|f| feels.contains(f)) == quick { 20 } else { 0 };
        (mood + pace, t)
    }).collect();
    let best = marked.iter().map(|m| m.0).max()?;
    let near: Vec<&Tune> = marked.iter().filter(|m| m.0 * 100 >= best * 85).map(|m| m.1).collect();
    let seed = words.iter().flat_map(|w| w.bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    near.get((seed % near.len() as u64) as usize).copied()
}

fn laid(t: &Tune, store: &Path, shelf: &Path, link: &str, kinds: &str) -> Result<Laid, String> {
    let kept = store.join("music").join(format!("{}.mp3", t.name));
    if !crate::voice::summed(&kept).is_ok_and(|s| s == t.sum) {
        crate::voice::pull(&kept, t.file, t.size, t.sum, kinds, "60")?;
    }
    fs::create_dir_all(shelf).map_err(|e| e.to_string())?;
    fs::copy(&kept, shelf.join(format!("{}.mp3", t.name))).map_err(|e| e.to_string())?;
    fs::write(shelf.join(format!("{}.licence.txt", t.name)), t.proof()).map_err(|e| e.to_string())?;
    Ok(Laid { src: format!("{link}/{}.mp3", t.name), skip: t.skip.to_string(), said: format!("  music \"{}\" by {}, CC0 (free in any film, no credit needed), from {}\n    another: postyframes music, postyframes music get NAME, then its name in music at the top of the film. None: music: null, or start with --no-music\n", t.title, t.author, t.page) })
}

pub fn under(text: &str, secs: f64, scenes: usize, shelf: &Path, link: &str) -> Result<Laid, String> {
    let all = all();
    let t = chosen(&all, text, secs, scenes).ok_or("no piece is long enough")?;
    laid(t, &store()?, shelf, link, "=https")
}

pub fn into_film(film: &str, music: Result<Laid, String>) -> (String, String) {
    match music {
        Ok(m) => (film.replacen("\n    music: null", &format!("\n    music: {{\"src\":\"{}\",\"skip\":\"{}\"}}", m.src, m.skip), 1), m.said),
        Err(why) => (film.to_string(), format!("  no music in it: {}. Later: postyframes music, then music at the top of the film\n", why.trim_end_matches('.'))),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_piece_says_where_it_comes_from() {
        let all = super::all();
        assert_eq!(all.len(), include_str!("../assets/music.txt").matches("\n= ").count() + 1);
        for t in &all {
            assert!(t.sum.len() == 64 && t.size > 100_000 && t.file.starts_with("https://") && !t.author.is_empty() && t.page.contains('.') && t.facts.len() >= 3 && t.skip != "0s" || t.facts.iter().any(|f| f.contains("skip=\"0")), "{}", t.name);
        }
    }

    use super::*;
    use std::io::{Read, Write};

    fn served(body: Vec<u8>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/a.mp3", l.local_addr().unwrap());
        std::thread::spawn(move || while let Ok((mut s, _)) = l.accept() {
            let _ = s.read(&mut [0; 2048]);
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).and_then(|_| s.write_all(&body));
        });
        at
    }

    fn tune(file: String, size: usize, sum: &'static str) -> Tune {
        Tune { name: "a", title: "A Song", author: "Ada", page: "example.org/songs", file: file.leak(), size: size as u64, sum, feel: "positive", facts: vec![], skip: "3s", credit: "" }
    }

    #[test]
    fn a_page_keeps_its_piece_and_other_pages_get_others() {
        let all = all();
        let pick = |t: &str| chosen(&all, t, 14.0, 5).unwrap();
        let pages = ["Coffee and pastry from the oven next door. See the menu", "A family doctor who has time for you. Patients, clinic", "Two nights of live music, 14 bands, festival tickets", "Search ten million log lines. Install the terminal app for developers", "I make chairs from oak in my workshop", "Learn a language after work, our teachers and courses"];
        let names: Vec<&str> = pages.iter().map(|p| pick(p).name).collect();
        assert_eq!(names, pages.iter().map(|p| pick(p).name).collect::<Vec<_>>());
        assert!(names.iter().collect::<std::collections::HashSet<_>>().len() >= 5, "{names:?}");
        assert!(pick(pages[0]).feel.contains("food") || pick(pages[0]).feel.contains("warm"));
        assert!(!["energetic", "driving", "kids", "dark"].iter().any(|f| pick(pages[1]).feel.contains(f)), "{}", names[1]);
        assert!(all.iter().all(|t| t.lasts() > 10.0) && chosen(&all, "x", 100_000.0, 5).is_none());
    }

    #[test]
    fn an_automatic_choice_never_takes_a_piece_with_a_credit_line() {
        let all = all();
        assert_eq!((all.iter().filter(|t| t.proven()).count(), all.iter().filter(|t| t.credit.starts_with("asks: ")).count(), all.iter().filter(|t| t.credit.starts_with("safe: ")).count()), (12, 4, 13));
        for words in MOODS.iter().flat_map(|m| m.0).chain(&["", "x"]) {
            for (secs, scenes) in [(5.0, 1), (14.0, 5), (14.0, 9), (60.0, 9)] {
                assert!(chosen(&all, words, secs, scenes).unwrap().proven(), "{words}");
            }
        }
        for t in &all {
            assert_eq!(t.proof().contains("CC0 1.0, public domain dedication"), t.proven(), "{}", t.name);
            assert_eq!(show(t).contains("no credit needed"), t.proven(), "{}", t.name);
            assert!(t.owed().is_none_or(|o| o.ends_with(t.credit.split_once(": ").unwrap().1) && t.proof().contains(&o) && show(t).contains(&o) && t.credit.contains(t.author)), "{}", t.name);
        }
        for f in fs::read_dir("templates").unwrap().filter_map(|d| fs::read_dir(d.ok()?.path()).ok()).flatten().map(|f| f.unwrap().path()) {
            let Some(t) = f.file_name().and_then(|n| n.to_str()?.strip_suffix(".licence.txt")).and_then(|n| all.iter().find(|t| t.name == n)) else { continue };
            assert!(fs::read_to_string(&f).unwrap().starts_with(&t.proof()), "{}", f.display());
        }
    }

    #[test]
    fn music_is_fetched_once_with_its_licence_and_a_wrong_or_missing_file_leaves_the_film_whole() {
        let d = std::env::temp_dir().join(format!("pf-music-{}", std::process::id()));
        let (store, shelf) = (d.join("store"), d.join("site"));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("body"), b"a song").unwrap();
        let sum: &'static str = crate::voice::summed(&d.join("body")).unwrap().leak();
        let film = "const page = {\n    logo: null,\n    music: null,\n    font: 1 }";
        let (now, said) = into_film(film, laid(&tune(served(b"a song".to_vec()), 6, sum), &store, &shelf, "site", "=http"));
        assert!(now.contains("music: {\"src\":\"site/a.mp3\",\"skip\":\"3s\"},") && shelf.join("a.mp3").exists() && fs::read_to_string(shelf.join("a.licence.txt")).unwrap().contains(sum), "{now}");
        for w in ["\"A Song\" by Ada", "CC0", "example.org/songs", "--no-music", "music: null"] {
            assert!(said.contains(w), "{w}: {said}");
        }
        let gone = "http://127.0.0.1:9/a.mp3".to_string();
        assert!(laid(&tune(gone.clone(), 6, sum), &store, &shelf, "site", "=http").is_ok());
        fs::write(store.join("music/a.mp3"), b"b song").unwrap();
        for at in [gone, served(b"c song".to_vec())] {
            let (now, said) = into_film(film, laid(&tune(at, 6, sum), &store, &d.join("other"), "other", "=http"));
            assert!(now == film && said.starts_with("  no music in it: ") && said.lines().count() == 1 && !d.join("other").exists(), "{said}");
        }
        fs::remove_dir_all(d).unwrap();
    }
}
