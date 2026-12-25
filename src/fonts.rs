use crate::voice::{piece, store};
use parley::{FontContext, fontique::{Collection, FallbackKey, FamilyId, Script}};
use std::{fs, path::Path, sync::Mutex, time::SystemTime};

const FROM: &str = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl";

struct Font {
    lang: &'static str,
    who: &'static str,
    family: &'static str,
    file: &'static str,
    url: &'static str,
    size: u64,
    sum: &'static str,
    terms: (&'static str, u64, &'static str),
    scripts: &'static [&'static str],
}

const CJK: (u64, &str) = (4388, "1c05c68c34f9708415aada51f17e1b0092d2cea709bf4a94cd38114f9e73d7d9");

const FONTS: [Font; 7] = [
    Font { lang: "ja", who: "Japanese", family: "Noto Sans JP", file: "NotoSansJP", url: "notosansjp/NotoSansJP%5Bwght%5D.ttf", size: 9589900, sum: "c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f", terms: ("notosansjp", CJK.0, CJK.1), scripts: &["Hira", "Kana", "Hani"] },
    Font { lang: "ko", who: "Korean", family: "Noto Sans KR", file: "NotoSansKR", url: "notosanskr/NotoSansKR%5Bwght%5D.ttf", size: 10414588, sum: "194018e6b2b293a7964f037b25c0249ce1418bc9ab3c971060a03aa57861e252", terms: ("notosanskr", CJK.0, CJK.1), scripts: &["Hang", "Hani"] },
    Font { lang: "zh", who: "Chinese, simplified", family: "Noto Sans SC", file: "NotoSansSC", url: "notosanssc/NotoSansSC%5Bwght%5D.ttf", size: 17772300, sum: "a3041811a78c361b1de50f953c805e0244951c21c5bd412f7232ef0d899af0da", terms: ("notosanssc", CJK.0, CJK.1), scripts: &["Hani"] },
    Font { lang: "zh-tw", who: "Chinese, traditional", family: "Noto Sans TC", file: "NotoSansTC", url: "notosanstc/NotoSansTC%5Bwght%5D.ttf", size: 11941968, sum: "864727d210d54f2537bbe23b3a839436c3992af72de9322af5270897246bd44f", terms: ("notosanstc", CJK.0, CJK.1), scripts: &["Hani", "Bopo"] },
    Font { lang: "ar", who: "Arabic", family: "Noto Sans Arabic", file: "NotoSansArabic", url: "notosansarabic/NotoSansArabic%5Bwdth%2Cwght%5D.ttf", size: 844676, sum: "63111b5b2e074dd48cc67692e0a2726d86ee94c1c37fe8598257b7b4e87e869e", terms: ("notosansarabic", 4382, "07fc70bfeb985cc1a87a8587d0a0c80bab11c86c9dc3fd95b6f0cb332f983e96"), scripts: &["Arab"] },
    Font { lang: "ur", who: "Urdu", family: "Noto Nastaliq Urdu", file: "NotoNastaliqUrdu", url: "notonastaliqurdu/NotoNastaliqUrdu%5Bwght%5D.ttf", size: 690304, sum: "98a4787f34eb6fde57fb9a1121a8f216301196ab0da98ea110cad581be8abbcd", terms: ("notonastaliqurdu", 4384, "e90279e3fb2003c4d54f8685e25274bd7838b1b21c891520d71dbdb1d4a98907"), scripts: &["Arab"] },
    Font { lang: "hi", who: "Hindi", family: "Noto Sans Devanagari", file: "NotoSansDevanagari", url: "notosansdevanagari/NotoSansDevanagari%5Bwdth%2Cwght%5D.ttf", size: 641944, sum: "14ec4af41f27482216d1c2229f417ff9b1425e1babb014e57d1d40d03229853e", terms: ("notosansdevanagari", 4386, "a216f6f8d85c7228093e0ee5e258d9d377e6671f68acb4db1930b29583d0f331"), scripts: &["Deva"] },
];

fn weight(size: u64) -> String {
    format!("{:.1} MB", size as f64 / 1e6)
}

fn list() -> String {
    FONTS.iter().map(|f| format!("{} ({}, {})", f.lang, f.who, weight(f.size))).collect::<Vec<_>>().join(", ")
}

pub fn fetch(wanted: &[String]) -> Result<String, String> {
    let names: Vec<String> = wanted.iter().flat_map(|w| w.split(',')).map(|w| w.trim().to_lowercase().replace('_', "-")).filter(|w| !w.is_empty()).collect();
    if names.is_empty() {
        return Err(format!("fonts for which language? `postyframes fetch fonts ja`, or all. There is {}", list()));
    }
    let mut all: Vec<&Font> = vec![];
    for n in &names {
        let n = match n.as_str() {
            "zh-hant" | "zh-hk" => "zh-tw",
            "zh-hans" | "zh-cn" => "zh",
            n => n,
        };
        let found: Vec<&Font> = FONTS.iter().filter(|f| n == "all" || f.lang == n).collect();
        if found.is_empty() {
            return Err(format!("there is no font to fetch for \"{n}\". There is {}. Any other font works from fonts/ beside the film", list()));
        }
        all.extend(found);
    }
    let place = store()?.join("fonts");
    let mut out = String::new();
    for f in all {
        let failed = |m: String| format!("the {} font could not be fetched into {}: {m}", f.who, place.display());
        piece(&place.join(format!("{}.licence.txt", f.file)), &format!("{FROM}/{}/OFL.txt", f.terms.0), f.terms.1, f.terms.2).map_err(failed)?;
        piece(&place.join(format!("{}.ttf", f.file)), &format!("{FROM}/{}", f.url), f.size, f.sum).map_err(failed)?;
        out += &format!("{}  font-family: \"{}\"\n", f.lang, f.family);
    }
    Ok(format!("{out}In {}, each with its licence (SIL Open Font License 1.1: free in any film). Films use them by themselves where this computer has no font for a language, and by name everywhere.", place.display()))
}

pub fn with(base: &Mutex<FontContext>) -> Result<FontContext, String> {
    static JOINED: Mutex<Option<(Vec<&'static str>, FontContext)>> = Mutex::new(None);
    let bare = || base.lock().map(|b| b.clone()).map_err(|e| e.to_string());
    let Some(from) = kept() else { return bare() };
    let here: Vec<&'static str> = FONTS.iter().filter(|f| from.join(format!("{}.ttf", f.file)).is_file()).map(|f| f.file).collect();
    if here.is_empty() {
        return bare();
    }
    let mut last = JOINED.lock().map_err(|e| e.to_string())?;
    if let Some((_, cx)) = last.as_ref().filter(|l| l.0 == here) {
        return Ok(cx.clone());
    }
    let mut cx = bare()?;
    join(&mut cx.collection, &from);
    *last = Some((here, cx.clone()));
    Ok(cx)
}

fn join(all: &mut Collection, from: &Path) {
    let mut last: Vec<(&str, FamilyId)> = vec![];
    for f in &FONTS {
        let file = from.join(format!("{}.ttf", f.file));
        if !file.is_file() || all.family_id(f.family).is_some() {
            continue;
        }
        all.load_fonts_from_paths([&file]);
        if let Some(id) = all.family_id(f.family) {
            last.extend(f.scripts.iter().map(|s| (*s, id)));
            for script in f.scripts {
                after(all, script, Some(f.lang), id);
            }
        }
    }
    for (script, id) in last {
        after(all, script, None, id);
    }
}

fn after(all: &mut Collection, script: &str, lang: Option<&str>, id: FamilyId) {
    let Ok(script) = Script::parse(script) else { return };
    let lang = lang.and_then(|l| parley::Language::parse(l).ok());
    let key = FallbackKey::new(script, lang.as_ref());
    let before: Vec<FamilyId> = all.fallback_families(key).collect();
    if !before.contains(&id) {
        all.set_fallbacks(key, before.into_iter().chain([id]));
    }
}

pub fn when() -> SystemTime {
    kept().and_then(|d| fs::metadata(d).ok()?.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH)
}

fn kept() -> Option<std::path::PathBuf> {
    store().ok().map(|s| s.join("fonts")).filter(|d| fs::metadata(d).is_ok_and(|m| m.is_dir()))
}

pub fn named(family: &str) -> Option<String> {
    let f = FONTS.iter().find(|f| f.family.eq_ignore_ascii_case(family))?;
    Some(format!("Run `postyframes fetch fonts {}` ({}, once)", f.lang, weight(f.size)))
}

pub fn cure(signs: &[char]) -> Option<String> {
    let lang = signs.iter().find_map(|c| match *c as u32 {
        0x3040..=0x30FF | 0x31F0..=0x31FF => Some("ja"),
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => Some("ko"),
        0x0679 | 0x0688 | 0x0691 | 0x06BA | 0x06BE | 0x06C1 | 0x06D2 => Some("ur"),
        0x0900..=0x097F => Some("hi"),
        _ => None,
    }).or_else(|| signs.iter().find_map(|c| match *c as u32 {
        0x0600..=0x06FF | 0x0750..=0x077F => Some("ar"),
        0x3400..=0x4DBF | 0x4E00..=0x9FFF => Some("zh"),
        _ => None,
    }))?;
    let f = FONTS.iter().find(|f| f.lang == lang)?;
    if kept().is_some_and(|d| d.join(format!("{}.ttf", f.file)).is_file()) {
        return None;
    }
    let or = if lang == "zh" { ", or `ja` or `zh-tw` in its place" } else { "" };
    Some(format!("Run `postyframes fetch fonts {lang}`{or} ({}, once, free in any film), or put a font that has them in fonts/ beside the film and name it in font-family", weight(f.size)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use parley::fontique::CollectionOptions;

    #[test]
    fn a_fetched_font_stands_after_the_fonts_of_the_computer() {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/films/fonts");
        let key = || FallbackKey::new(Script::parse("Deva").unwrap(), None);
        let mut bare = Collection::new(CollectionOptions { shared: false, system_fonts: false });
        assert_eq!(bare.fallback_families(key()).count(), 0);
        join(&mut bare, &from);
        let id = bare.family_id("Noto Sans Devanagari").unwrap();
        assert_eq!(bare.fallback_families(key()).collect::<Vec<_>>(), [id]);
        let mut full = Collection::new(CollectionOptions { shared: false, system_fonts: true });
        let before: Vec<FamilyId> = full.fallback_families(key()).collect();
        let had = full.family_id("Noto Sans Devanagari").is_some();
        join(&mut full, &from);
        let now: Vec<FamilyId> = full.fallback_families(key()).collect();
        assert!(now.starts_with(&before) && now.len() == before.len() + !had as usize);
    }

    #[test]
    fn a_missing_sign_names_the_font_of_its_language() {
        for (sign, lang) in [('か', "ja"), ('한', "ko"), ('ہ', "ur"), ('ن', "ar"), ('न', "hi"), ('漢', "zh")] {
            if let Some(m) = cure(&[sign]) {
                assert!(m.starts_with(&format!("Run `postyframes fetch fonts {lang}`")), "{m}");
            }
        }
        assert!(cure(&['漢', 'か']).is_none_or(|m| m.contains("fonts ja`")));
        assert!(cure(&['★']).is_none());
        assert!(named("noto sans jp").unwrap().contains("fetch fonts ja") && named("Inter").is_none());
        assert!(fetch(&["fr".into()]).unwrap_err().contains("ja (Japanese, 9.6 MB)") && fetch(&[]).unwrap_err().contains("for which language"));
    }
}
