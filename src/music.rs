use crate::voice::{piece, store};
use std::{fs, path::Path};

const SITE: &str = "This music is all licensed CC0 1.0 Universal Public Domain Dedication.";
const FRONT: &str = "web.archive.org/web/20241202211023/https://freepd.com/";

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
    read: &'static str,
    says: Option<&'static str>,
    also: Option<&'static str>,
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
        let word = match self.says {
            _ if !self.proven() => String::new(),
            Some(w) => format!("It says there: \"{w}\"\n"),
            None => format!("The site says of all its music: \"{SITE}\" ({FRONT})\n"),
        };
        let also = self.also.map_or(String::new(), |at| format!("The composer offers this title on {at} too, there under CC BY 4.0, which asks for a credit. Should anyone ask for one, show the page above\n"));
        format!("\"{}\" by {}\n{terms}\n{stated} as stated on {}, read on {}\n{word}{also}File: {}\nsha256 {}\n", self.title, self.author, self.page, self.read, self.file, self.sum)
    }
}

fn all() -> Vec<Tune> {
    include_str!("../assets/music.txt")
        .split("\n= ")
        .filter_map(|block| {
            let mut lines = block.trim_start_matches("= ").lines();
            let head: Vec<&str> = lines.next()?.split(" |").map(str::trim).collect();
            let [name, title, author, page, file, size, sum, credit, read] = head[..] else { return None };
            let feel = lines.next()?;
            let (told, facts): (Vec<&str>, Vec<&str>) = lines.filter(|l| !l.trim().is_empty()).partition(|l| l.starts_with("Says: ") || l.starts_with("Also: "));
            let of = |key: &str| told.iter().find_map(|l| l.strip_prefix(key));
            let skip = facts.iter().find_map(|f| f.split("Best 10 s: skip=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("0s");
            Some(Tune { name, title, author, page, file, size: size.parse().ok()?, sum, feel, skip, credit, read, says: of("Says: "), also: of("Also: "), facts })
        })
        .collect()
}

fn show(t: &Tune) -> String {
    let lines: Vec<String> = t.facts.iter().map(|f| f.to_string()).chain([format!("{} \"{}\" by {}, {} (read on {})", t.owed().map_or("CC0: free in any film, no credit needed.".to_string(), |o| o + "."), t.title, t.author, t.page, t.read)]).collect();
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
        let name = words.get(1).ok_or("which piece? `postyframes music get energizing`")?;
        let t = shelf.iter().find(|t| t.name == name).ok_or(format!("there is no piece called \"{name}\". See them all: `postyframes music`"))?;
        let to = out.map_or(format!("{name}.mp3"), str::to_string);
        fs::copy(keep(t)?, &to).map_err(|e| format!("can't write {to}: {e}"))?;
        let proof = Path::new(&to).with_extension("licence.txt");
        fs::write(&proof, t.proof()).map_err(|e| e.to_string())?;
        let src = Path::new(&to).file_name().map_or(to.clone(), |n| n.to_string_lossy().to_string());
        return Ok(format!("{to}, with its licence in {}\n{}Use it: <audio src=\"{src}\" skip=\"{}\" volume=\"0.35\" fade-out=\"1.5s\"/>\nThen `postyframes hear film.html` tells how far the voice stands above it.\n", proof.display(), show(t), t.skip));
    }
    let row = |t: &Tune| format!("  {:<26} {}\n", t.name, t.feel);
    let (free, older): (Vec<&Tune>, Vec<&Tune>) = shelf.iter().partition(|t| t.proven());
    if words.is_empty() {
        return Ok(format!("{} pieces of free music (CC0, no credit needed), each with its licence. Ask by feeling, use or instrument: `postyframes music calm piano`. Then: `postyframes music get <name>`\n\n{}\n{} older pieces with a credit to give stay for the films that have them: `postyframes music older`\n", free.len(), free.iter().map(|t| row(t)).collect::<String>(), older.len()));
    }
    if words == ["older"] {
        return Ok(format!("{} older pieces. Each works as before, and each asks for its credit. For a new film take one from `postyframes music`\n\n{}", older.len(), older.iter().map(|t| row(t) + &format!("  {:<26} credit: {}\n", "", t.credit.split_once(": ").map_or("", |c| c.1))).collect::<String>()));
    }
    if let [one] = words
        && let Some(t) = shelf.iter().find(|t| t.name == one)
    {
        return Ok(show(t));
    }
    let asked: Vec<String> = words.iter().flat_map(|w| w.split_whitespace()).map(str::to_lowercase).collect();
    let mut found: Vec<((usize, usize), &Tune)> = free
        .iter()
        .map(|&t| {
            let has = |w: &str| t.feel.split([',', ' ']).chain(t.name.split('-')).any(|f| f == w);
            let worth: Vec<usize> = asked.iter().map(|w| if has(w) { 3 } else { usize::from(alike(w).iter().any(|a| has(a))) * 2 }).collect();
            ((worth.iter().filter(|v| **v > 0).count(), worth.iter().sum()), t)
        })
        .filter(|x| x.0.1 > 0)
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    if found.is_empty() {
        let mut feels: Vec<&str> = free.iter().flat_map(|t| t.feel.split(", ")).collect();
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

pub fn owed(dir: &Path, src: &str) -> Vec<String> {
    let shelf = all();
    let mut out: Vec<String> = vec![];
    for tag in src.split("<audio ").skip(1) {
        let Some(song) = tag.split('>').next().and_then(|t| t.split("src=\"").nth(1)).and_then(|t| t.split('"').next()) else { continue };
        let stem = dir.join(song).with_extension("");
        let stem = stem.to_string_lossy();
        let Some(proof) = [&stem, stem.trim_end_matches("-cut")].iter().find_map(|s| fs::read_to_string(format!("{s}.licence.txt")).ok()) else { continue };
        let line = shelf.iter().filter(|t| proof.contains(t.sum)).find_map(|t| t.credit.split_once(": ")).map(|c| format!("Music: {}", c.1));
        out.extend(line.filter(|l| !out.contains(l)));
    }
    out
}

pub fn fetch(names: &[String]) -> Result<String, String> {
    let shelf = all();
    if let Some(n) = names.iter().find(|n| !shelf.iter().any(|t| t.name == *n)) {
        return Err(format!("there is no piece called \"{n}\". See them all: `postyframes music`"));
    }
    let want: Vec<&Tune> = shelf.iter().filter(|t| (names.is_empty() && t.proven()) || names.iter().any(|n| n == t.name)).collect();
    eprintln!("Fetching {} pieces of music ({} MB)", want.len(), want.iter().map(|t| t.size).sum::<u64>() / 1_000_000);
    for t in &want {
        keep(t)?;
    }
    Ok(format!("{} pieces of music are in {}. `postyframes music get <name>` now works without network", want.len(), store()?.join("music").display()))
}

const SUBJECTS: [(&str, &[&str], &[&str]); 18] = [
    ("health", &["doctor", "clinic", "patient", "dentist", "dental", "therapy", "therapist", "hospital", "health", "physiotherapy", "massage", "yoga", "meditation", "spa", "care"], &["connecting-rainbows", "painting-room", "la-citadelle", "goldberg-aria", "wisdom-in-the-sun"]),
    ("food", &["coffee", "bread", "bakery", "menu", "restaurant", "kitchen", "pastry", "pizza", "baked", "oven", "cafe", "café", "food", "recipe", "cheese", "chocolate", "tea", "lunch", "breakfast", "cake"], &["la-citadelle", "bass-meant-jazz", "funshine", "wisdom-in-the-sun", "compy-jazz"]),
    ("software", &["app", "software", "api", "code", "developer", "terminal", "install", "ai", "cloud", "email", "analytics", "newsletter", "dashboard", "browser", "plugin", "automation", "database", "hosting"], &["arpent", "city-sunshine", "infinite-wonder", "limit-70", "energizing"]),
    ("concert", &["concert", "band", "dj", "club", "gig", "album"], &["funkeriffic", "funky-energy-loop", "driving-concern", "limit-70"]),
    ("sport", &["bike", "bicycle", "cycling", "scooter", "sport", "gym", "fitness", "training", "race", "running", "football", "climbing"], &["driving-concern", "funky-energy-loop", "still-pickin", "limit-70"]),
    ("travel", &["hotel", "beach", "island", "travel", "holiday", "trip", "tour", "camping", "hiking", "hostel"], &["still-pickin", "la-citadelle", "wisdom-in-the-sun", "bass-meant-jazz"]),
    ("craft", &["handmade", "handcrafted", "oak", "workshop", "wood", "wooden", "chair", "pottery", "ceramic", "craft", "carved", "sewing", "fabric", "knitting", "yarn", "leather", "repair", "furniture", "tailor"], &["la-citadelle", "wisdom-in-the-sun", "bass-meant-jazz", "compy-jazz"]),
    ("learning", &["school", "learn", "learning", "course", "language", "teacher", "lesson", "classes", "student", "university", "college", "tutor"], &["icicles-melting", "energizing", "wisdom-in-the-sun", "city-sunshine"]),
    ("children and pets", &["kid", "children", "toy", "kindergarten", "nursery", "playground", "puppy", "puppies", "dog", "cat", "pet"], &["pickled-pink", "funshine", "still-pickin", "wisdom-in-the-sun"]),
    ("fashion and beauty", &["fashion", "jewellery", "jewelry", "perfume", "beauty", "wedding", "skin", "hair", "salon", "dress", "cosmetics", "bridal"], &["goldberg-aria", "compy-jazz", "painting-room", "night-in-venice"]),
    ("business", &["consulting", "insurance", "finance", "investment", "legal", "law", "lawyer", "business", "accounting", "accountant", "bank", "agency", "property", "properties"], &["city-sunshine", "energizing", "limit-70", "compy-jazz"]),
    ("trades", &["plumber", "plumbing", "electrician", "roof", "roofing", "builder", "garage", "heating", "cleaning", "carpenter", "painter", "car", "moving"], &["city-sunshine", "energizing", "la-citadelle", "still-pickin"]),
    ("festival", &["festival", "fair", "carnival", "ticket", "parade"], &["energizing", "still-pickin", "arpent", "funky-energy-loop"]),
    ("conference", &["conference", "talk", "speaker", "summit", "meetup", "congress"], &["infinite-wonder", "city-sunshine", "arpent", "energizing"]),
    ("books and arts", &["books", "author", "writer", "reader", "literature", "poetry", "reading", "museum", "gallery", "exhibition", "arts", "documentary", "theatre", "theater", "history", "heritage", "library", "opera", "stories"], &["icicles-melting", "compy-jazz", "infinite-wonder", "painting-room"]),
    ("jazz and wine", &["wine", "winery", "vineyard", "cocktail", "jazz", "lounge", "whisky", "gin"], &["bass-meant-jazz", "night-in-venice", "compy-jazz"]),
    ("nature", &["garden", "gardening", "plant", "flower", "nature", "forest", "farm", "wildlife", "bird", "tree"], &["connecting-rainbows", "la-citadelle", "wisdom-in-the-sun", "painting-room"]),
    ("community", &["charity", "volunteer", "community", "donate", "donation", "neighbour", "neighbor", "church", "foundation"], &["icicles-melting", "wisdom-in-the-sun", "la-citadelle", "energizing"]),
];

const EVERYDAY: [&str; 44] = ["app", "code", "install", "email", "cloud", "care", "patient", "hair", "skin", "dress", "tea", "menu", "ticket", "fair", "tree", "bird", "plant", "farm", "wood", "sport", "race", "running", "training", "tour", "trip", "car", "moving", "talk", "speaker", "summit", "club", "band", "album", "reading", "stories", "history", "learn", "course", "language", "legal", "property", "business", "bank", "foundation"];

const CALM: [&str; 6] = ["painting-room", "goldberg-aria", "connecting-rainbows", "la-citadelle", "wisdom-in-the-sun", "icicles-melting"];

const AGAINST: [(&[&str], &[&str]); 4] = [
    (&["winter", "snow", "christmas", "advent", "autumn", "frost", "ski"], &["summer", "sun", "sunshine", "funshine"]),
    (&["night", "nights", "evening", "midnight", "moon", "stars", "bedtime"], &["summer", "sun", "sunshine", "funshine"]),
    (&["summer", "beach", "sunny", "spring"], &["icicles", "night"]),
    (&["morning", "breakfast", "sunrise"], &["night"]),
];

#[derive(Default)]
pub struct Told {
    pub lines: String,
    pub about: String,
    pub rest: String,
}

pub struct Laid {
    pub src: String,
    pub skip: String,
    pub said: String,
}

fn split(text: &str) -> std::collections::BTreeSet<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn says(words: &std::collections::BTreeSet<String>, w: &str) -> bool {
    words.contains(w) || words.contains(&format!("{w}s"))
}

type Weighed = (usize, bool, &'static str, &'static [&'static str], Option<&'static str>);

fn weighed(told: &Told) -> Vec<Weighed> {
    let (lines, about, rest) = (split(&told.lines), split(&told.about), split(&told.rest));
    let mut marks: Vec<Weighed> = SUBJECTS.iter().map(|(name, words, fit)| {
        let told: Vec<&&str> = words.iter().filter(|w| says(&lines, w) || says(&about, w)).collect();
        let small = words.iter().filter(|w| says(&rest, w) && !told.contains(w)).count();
        let lone = match told[..] { [one] if EVERYDAY.contains(one) => Some(*one), _ => None };
        let own = if lone.is_some() { 0 } else { told.len() };
        (if own > 0 { own * 4 + small.min(3) } else if lone.is_some() { small + 1 } else if small > 2 { small } else { 0 }, own > 0, *name, *fit, lone)
    }).collect();
    if marks.iter().any(|m| m.1) {
        marks.iter_mut().filter(|m| !m.1).for_each(|m| m.0 = m.0.min(3));
    }
    marks
}

pub fn subject(told: &Told) -> Option<&'static str> {
    weighed(told).into_iter().filter(|m| m.1).max_by_key(|m| m.0).map(|m| m.2)
}

fn chosen<'a>(shelf: &'a [Tune], told: &Told, secs: f64, page: &str) -> Option<(&'a Tune, String)> {
    let (marks, lines) = (weighed(told), split(&told.lines));
    let most = marks.iter().map(|m| m.0).max().unwrap_or(0);
    let against: Vec<&str> = AGAINST.iter().filter(|a| a.0.iter().any(|w| lines.contains(*w))).flat_map(|a| a.1).copied().collect();
    let able: Vec<&Tune> = shelf.iter().filter(|t| t.proven() && t.lasts() >= secs + 2.0 && !t.feel.split(", ").chain(t.name.split('-')).any(|f| against.contains(&f))).collect();
    let mut near: Vec<(usize, &Tune)> = able.iter().map(|t| (marks.iter().filter(|m| m.0 * 2 > most && m.3.contains(&t.name)).map(|m| m.0).max().unwrap_or(0), *t)).filter(|m| m.0 > 0).collect();
    let top = near.iter().map(|m| m.0).max().unwrap_or(0);
    near.retain(|m| m.0 * 3 >= top * 2);
    let sure = marks.iter().any(|m| m.0 == most && m.1);
    let known = sure && !near.is_empty();
    if !known {
        near = able.iter().filter(|t| CALM.contains(&t.name)).map(|t| (1, *t)).collect();
    }
    let own = page.split_once("://").map_or(page, |p| p.1).trim_start_matches("www.").trim_end_matches('/').to_lowercase();
    let seed = own.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let t = near.get(((seed ^ seed >> 32) % near.len().max(1) as u64) as usize)?.1;
    let doubt = match marks.iter().find(|m| m.0 == most && most > 0) {
        _ if known => String::new(),
        Some(m) if sure => format!("no piece for {} is long enough and suits the season", m.2),
        Some((_, _, name, _, Some(word))) => format!("only the everyday word \"{word}\" speaks of {name}"),
        Some(m) => format!("only small print of the page speaks of {}", m.2),
        None => "its words name no subject this list knows".to_string(),
    };
    Some((t, if doubt.is_empty() { doubt } else { format!("weak match: {doubt}, so it is a calm piece; try postyframes music \"happy\" or another feeling") }))
}

fn laid(t: &Tune, store: &Path, shelf: &Path, link: &str, kinds: &str) -> Result<Laid, String> {
    let kept = store.join("music").join(format!("{}.mp3", t.name));
    if !crate::voice::summed(&kept).is_ok_and(|s| s == t.sum) {
        crate::voice::pull(&kept, t.file, t.size, t.sum, kinds, 90, 20)?;
    }
    fs::create_dir_all(shelf).map_err(|e| e.to_string())?;
    fs::copy(&kept, shelf.join(format!("{}.mp3", t.name))).map_err(|e| e.to_string())?;
    fs::write(shelf.join(format!("{}.licence.txt", t.name)), t.proof()).map_err(|e| e.to_string())?;
    Ok(Laid { src: format!("{link}/{}.mp3", t.name), skip: t.skip.to_string(), said: format!("  music \"{}\" by {}, CC0 (free in any film, no credit needed), from {}\n    another: postyframes music, postyframes music get NAME, then its name in music at the top of the film. None: music: null, or start with --no-music\n", t.title, t.author, t.page) })
}

pub fn under(page: &str, told: &Told, secs: f64, shelf: &Path, link: &str) -> Result<Laid, String> {
    let all = all();
    let (t, weak) = chosen(&all, told, secs, page).ok_or("no piece is long enough")?;
    let mut laid = laid(t, &store()?, shelf, link, "=https")?;
    if !weak.is_empty() {
        laid.said = laid.said.replacen('\n', &format!(". {}\n", capital(&weak)), 1);
    }
    Ok(laid)
}

fn capital(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}

pub fn offer(from: &str, told: &Told, secs: f64, out: &Path, page: bool, why: &str) -> String {
    let all = all();
    let Some((t, weak)) = chosen(&all, told, secs, from) else { return String::new() };
    let file = format!("{}.mp3", t.name);
    let to = out.with_file_name(&file);
    let (still, line, place) = if page {
        ("The film is silent between its sounds", format!("music: {{\"src\":\"{file}\",\"skip\":\"{}\"}},", t.skip), "in place of music: null at its top")
    } else {
        ("The film has no sound", format!("<audio src=\"{file}\" skip=\"{}\" volume=\"0.35\" fade-out=\"1.5s\"/>", t.skip), "right after its </style>")
    };
    let lead = if why.is_empty() { format!("{still} without music. {}", if weak.is_empty() { "One that fits" } else { "One to try" }) } else { format!("no music in it: {}. This fetches it", why.trim_end_matches('.')) };
    format!("  {lead}: \"{}\" ({}, CC0): postyframes music get {} -o {}, then write {line} {place}{}\n", t.title, t.feel, t.name, to.display(), if weak.is_empty() { weak } else { format!(". {}", capital(&weak)) })
}

pub fn quiet(film: &str) -> bool {
    !["<sound", "<audio", "<voice", "<video", "sound=\"", "voice=\""].iter().any(|w| film.contains(w))
}

pub fn into_film(film: &str, music: Result<Laid, String>) -> (String, String) {
    match music {
        Ok(m) => (film.replacen("\n    music: null", &format!("\n    music: {{\"src\":\"{}\",\"skip\":\"{}\"}}", m.src, m.skip), 1), m.said),
        Err(why) => (film.to_string(), format!("  no music in it: {}\n", why.trim_end_matches('.'))),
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

    const ODD: [&str; 5] = ["a-good-bass-for-gambling", "burning-trapezoid-of-fire", "goodnightmare", "night-vigil", "royal-coupling"];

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
        Tune { name: "a", title: "A Song", author: "Ada", page: "example.org/songs", file: file.leak(), size: size as u64, sum, feel: "positive", facts: vec![], skip: "3s", credit: "", read: "1 May 2026", says: None, also: None }
    }

    fn told(lines: &str) -> Told {
        Told { lines: lines.into(), ..Default::default() }
    }

    #[test]
    fn a_page_keeps_its_piece_and_other_pages_get_others() {
        let all = all();
        for (name, words, fit) in &SUBJECTS {
            assert!(fit.iter().all(|f| all.iter().any(|t| t.name == *f && t.proven() && !ODD.contains(f))), "{name}");
            for secs in [5.0, 14.0, 60.0] {
                for w in words.iter().filter(|w| EVERYDAY.contains(w)) {
                    let (t, weak) = chosen(&all, &told(w), secs, "https://www.example.com/").unwrap();
                    assert!(CALM.contains(&t.name) && weak.starts_with("weak match: only the everyday word \""), "{w}: {} {weak}", t.name);
                }
                for w in words.iter().filter(|w| !EVERYDAY.contains(w)) {
                    let (t, weak) = chosen(&all, &told(w), secs, "https://www.example.com/").unwrap();
                    assert!(weak.is_empty() && SUBJECTS.iter().any(|s| s.1.contains(w) && s.2.contains(&t.name)), "{w}: {} {weak}", t.name);
                    assert_eq!(chosen(&all, &told(w), secs, "http://example.com").unwrap().0.name, t.name);
                }
                let others: std::collections::HashSet<&str> = (0..40).map(|n| chosen(&all, &told(words.iter().find(|w| !EVERYDAY.contains(w)).unwrap()), secs, &format!("https://shop{n}.com/")).unwrap().0.name).collect();
                assert!(others.len() > if secs > 30.0 { 1 } else { 2 }, "{name} {secs}: {others:?}");
            }
        }
        assert!(all.iter().all(|t| t.lasts() > 10.0) && chosen(&all, &told("x"), 100_000.0, "x").is_none());
    }

    #[test]
    fn small_print_counts_least_and_the_season_and_a_weak_match_are_told() {
        let all = all();
        for n in 0..40 {
            let page = format!("https://shop{n}.com/");
            let sewing = Told { lines: "An ode to winter layering".into(), about: "Sewing patterns and fabrics".into(), rest: "island ".repeat(12) + "beach travel hotel" };
            let (t, weak) = chosen(&all, &sewing, 12.0, &page).unwrap();
            assert!(["la-citadelle", "bass-meant-jazz", "compy-jazz"].contains(&t.name) && weak.is_empty(), "{} {weak}", t.name);
            let (_, weak) = chosen(&all, &Told { lines: "Busy? Let us handle it.".into(), rest: "a garden full of flowers and birds".into(), ..Default::default() }, 12.0, &page).unwrap();
            assert!(weak.starts_with("weak match: only small print of the page speaks of nature, so it is a calm piece; try postyframes music "), "{weak}");
            let lamp = Told { lines: "Lumo. Light that follows the day".into(), about: "A lamp for people who read.".into(), rest: "No app needed. Order yours".into() };
            let (t, weak) = chosen(&all, &lamp, 12.0, &page).unwrap();
            assert!(weak.starts_with("weak match: its words name no subject") && CALM.contains(&t.name), "{} {weak}", t.name);
            let server = Told { lines: "Harbor. A powerful web server".into(), rest: "an api for the developer, install it in the cloud, a plugin for every database; sport, training and running".into(), ..Default::default() };
            let (t, weak) = chosen(&all, &server, 12.0, &page).unwrap();
            assert!(CALM.contains(&t.name) && weak.contains("speaks of software, so it is a calm piece;"), "{} {weak}", t.name);
            let fringe = Told { lines: "The Fringe".into(), about: "The official website of the festival, a platform for the arts".into(), ..Default::default() };
            let (t, weak) = chosen(&all, &fringe, 12.0, &page).unwrap();
            assert!(!["city-sunshine", "limit-70"].contains(&t.name) && weak.is_empty(), "{} {weak}", t.name);
            let (t, weak) = chosen(&all, &told("Snow. x"), 12.0, &page).unwrap();
            assert!(weak.starts_with("weak match: its words name no subject") && CALM.contains(&t.name) && t.name != "wisdom-in-the-sun", "{} {weak}", t.name);
            let paper = Told { lines: "Storm brings down a tree in the high street".into(), ..Default::default() };
            let (t, weak) = chosen(&all, &paper, 12.0, &page).unwrap();
            assert!(CALM.contains(&t.name) && weak.starts_with("weak match: only the everyday word \"tree\" speaks of nature, so it is a calm piece;"), "{} {weak}", t.name);
            let (_, weak) = chosen(&all, &Told { lines: "Plant a tree with us".into(), ..Default::default() }, 12.0, &page).unwrap();
            assert!(weak.is_empty(), "{weak}");
            let said = offer(&page, &told("x"), 12.0, Path::new("films/a.html"), true, "");
            assert!(said.contains("One to try: ") && said.contains(". Weak match: ") && said.lines().count() == 1, "{said}");
        }
    }

    #[test]
    fn an_automatic_choice_never_takes_a_piece_with_a_credit_line() {
        let all = all();
        assert_eq!((all.iter().filter(|t| t.proven()).count(), all.iter().filter(|t| t.credit.starts_with("asks: ")).count(), all.iter().filter(|t| t.credit.starts_with("safe: ")).count()), (27, 4, 13));
        for words in SUBJECTS.iter().flat_map(|m| m.1).chain(&["", "x"]) {
            for secs in [5.0, 14.0, 60.0] {
                let t = chosen(&all, &told(words), secs, "https://www.example.com/").unwrap().0;
                assert!(t.proven() && !ODD.contains(&t.name), "{}", t.name);
                for page in [true, false] {
                    let said = offer("https://www.example.com/", &told(words), secs, Path::new("films/a.html"), page, "");
                    assert!(said.lines().count() == 1 && said.replace('\\', "/").contains(&format!("music get {} -o films/{}.mp3", t.name, t.name)) && said.contains(if page { "silent between its sounds" } else { "no sound" }), "{said}");
                    let late = offer("https://www.example.com/", &told(words), secs, Path::new("films/a.html"), page, "the network was slow.");
                    assert!(late.starts_with("  no music in it: the network was slow. This fetches it: \"") && late.lines().count() == 1, "{late}");
                }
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
