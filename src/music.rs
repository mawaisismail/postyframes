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
}

fn all() -> Vec<Tune> {
    include_str!("../assets/music.txt")
        .split("\n= ")
        .filter_map(|block| {
            let mut lines = block.trim_start_matches("= ").lines();
            let head: Vec<&str> = lines.next()?.split(" | ").collect();
            let [name, title, author, page, file, size, sum] = head[..] else { return None };
            let feel = lines.next()?;
            let facts: Vec<&str> = lines.filter(|l| !l.trim().is_empty()).collect();
            let skip = facts.iter().find_map(|f| f.split("Best 10 s: skip=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("0s");
            Some(Tune { name, title, author, page, file, size: size.parse().ok()?, sum, feel, facts, skip })
        })
        .collect()
}

fn show(t: &Tune) -> String {
    let lines: Vec<String> = t.facts.iter().map(|f| f.to_string()).chain([format!("CC0: free in any film, no credit needed. \"{}\" by {}, {} ({SEEN})", t.title, t.author, t.page)]).collect();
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
        fs::write(&proof, format!("\"{}\" by {}\nCC0 1.0, public domain dedication: creativecommons.org/publicdomain/zero/1.0\nLicence and author as stated on {}, {SEEN}\nFile: {}\nsha256 {}\n", t.title, t.author, t.page, t.file, t.sum)).map_err(|e| e.to_string())?;
        let src = Path::new(&to).file_name().map_or(to.clone(), |n| n.to_string_lossy().to_string());
        return Ok(format!("{to}, with its licence in {}\n{}Use it: <audio src=\"{src}\" skip=\"{}\" volume=\"0.35\" fade-out=\"1.5s\"/>\nThen `postyframes hear film.html` tells how far the voice stands above it.\n", proof.display(), show(t), t.skip));
    }
    if words.is_empty() {
        let list: String = shelf.iter().map(|t| format!("  {:<22} {}\n", t.name, t.feel)).collect();
        return Ok(format!("{} pieces of music, free in any film (CC0). Ask by feeling, use or instrument: `postyframes music calm piano`. Then: `postyframes music get <name>`\n\n{list}", shelf.len()));
    }
    if let [one] = words
        && let Some(t) = shelf.iter().find(|t| t.name == one)
    {
        return Ok(show(t));
    }
    let asked: Vec<String> = words.iter().flat_map(|w| w.split_whitespace()).map(str::to_lowercase).collect();
    let mut found: Vec<(usize, &Tune)> = shelf
        .iter()
        .map(|t| {
            let has = |w: &str| t.feel.split([',', ' ']).chain(t.name.split('-')).any(|f| f == w);
            (asked.iter().map(|w| if has(w) { 3 } else { usize::from(alike(w).iter().any(|a| has(a))) * 2 }).sum(), t)
        })
        .filter(|x| x.0 > 0)
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.0));
    if found.is_empty() {
        let mut feels: Vec<&str> = shelf.iter().flat_map(|t| t.feel.split(", ")).collect();
        feels.sort();
        feels.dedup();
        return Ok(format!("no piece for \"{}\". Words that find something: {}\n", words.join(" "), feels.join(", ")));
    }
    let more = found.len().saturating_sub(3);
    Ok(format!("{}{}Take one: `postyframes music get {}`\n", found.iter().take(3).map(|x| show(x.1) + "\n").collect::<String>(), if more > 0 { format!("{more} more fit less well; add a word to choose among them.\n") } else { String::new() }, found[0].1.name))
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
}
