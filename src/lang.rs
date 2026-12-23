use skrifa::{MetadataProvider, string::StringId};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};

thread_local! {
    pub static NOW: RefCell<Option<String>> = const { RefCell::new(None) };
    pub static HEARD: Cell<bool> = const { Cell::new(false) };
    pub static SEEN: RefCell<BTreeMap<String, BTreeSet<char>>> = const { RefCell::new(BTreeMap::new()) };
}

pub const PACKED: [&str; 4] = ["Inter", "Bricolage Grotesque", "Instrument Serif", "JetBrains Mono"];
const TURNED: [&str; 11] = ["ar", "he", "fa", "ur", "ps", "sd", "ug", "yi", "dv", "ckb", "ku-arab"];

pub fn right_to_left(lang: &str) -> bool {
    let l = lang.to_lowercase().replace('_', "-");
    TURNED.iter().any(|t| l == *t || l.starts_with(&format!("{t}-")))
}

pub fn base(lang: &str) -> String {
    lang.split(['-', '_']).next().unwrap_or("").to_lowercase()
}

pub const MUTE: &str = "there is no built-in voice for";

pub fn mute(lang: &str) -> String {
    format!("{MUTE} lang=\"{lang}\". Use a recording: add the row \"voice,{lang}.wav\" to the words file and write <voice src=\"{{{{voice|}}}}\">…</voice>")
}

fn faces(font: &parley::FontData) -> (String, bool) {
    let Ok(f) = skrifa::FontRef::from_index(font.data.data(), font.index) else { return ("a font".into(), false) };
    let name = f.localized_strings(StringId::TYPOGRAPHIC_FAMILY_NAME).english_or_first().or_else(|| f.localized_strings(StringId::FAMILY_NAME).english_or_first()).map_or("a font".into(), |n| n.to_string());
    let last = name.trim_start_matches('.').replace(' ', "").to_lowercase().contains("lastresort");
    (name, last)
}

pub fn note(text: &str, range: std::ops::Range<usize>, font: &parley::FontData, glyphs: &[vello_cpu::Glyph]) {
    if !HEARD.get() {
        return;
    }
    let (name, last) = faces(font);
    let said = text.get(range).unwrap_or("");
    let lost: Vec<char> = if last {
        said.chars().filter(|c| !c.is_whitespace()).collect()
    } else if glyphs.iter().any(|g| g.id == 0) {
        let map = skrifa::FontRef::from_index(font.data.data(), font.index).ok();
        said.chars().filter(|c| !c.is_whitespace() && !c.is_control() && map.as_ref().is_none_or(|m| m.charmap().map(*c).is_none())).collect()
    } else {
        vec![]
    };
    SEEN.with_borrow_mut(|s| {
        s.entry(if lost.is_empty() { name } else { String::new() }).or_default().extend(if lost.is_empty() { said.chars().filter(|c| c.is_alphabetic()).take(4).collect() } else { lost });
    });
}

pub fn mark(src: &str) -> String {
    let Some(lang) = NOW.with_borrow(|n| n.clone()) else { return src.to_string() };
    let Some((a, b)) = src.find("<film").and_then(|a| src[a..].find('>').map(|b| (a, a + b))) else { return src.to_string() };
    let mut tag = src[a..b].to_string();
    for (k, v) in [("lang", lang.as_str()), ("dir", if right_to_left(&lang) { "rtl" } else { "ltr" })] {
        if let Some((x, y)) = tag.split_once(&format!(" {k}=\"")).map(|(x, y)| (x.to_string(), y.to_string())) {
            tag = x + y.split_once('"').map_or("", |y| y.1);
        }
        tag += &format!(" {k}=\"{v}\"");
    }
    format!("{}{tag}{}", &src[..a], &src[b..])
}

pub fn close_script(c: char) -> bool {
    matches!(c as u32, 0x0e00..=0x0eff | 0x1000..=0x109f | 0x1780..=0x17ff | 0x3001..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x3ffff)
}

pub fn wide(c: char) -> usize {
    if matches!(c as u32, 0x3001..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60 | 0x20000..=0x3ffff) { 2 } else { 1 }
}

pub fn parted(words: Vec<(String, f64, f64)>) -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    for (w, a, b) in words {
        let all: Vec<char> = w.chars().collect();
        if all.len() <= 8 || !all.iter().any(|c| close_script(*c)) {
            out.push((w, a, b));
            continue;
        }
        let kana = |c: char| matches!(c as u32, 0x3041..=0x309f);
        let stop = |c: char| "、。！？，．,.!?".contains(c);
        let ends = |c: char| matches!(c as u32, 0x0e31 | 0x0e33..=0x0e3a | 0x0e45..=0x0e4e) || stop(c) || "ーっゃゅょャュョッ」）".contains(c);
        let (mut from, mut now) = (0, 0);
        while now < all.len() {
            now += 1;
            let good = now < all.len() && !ends(all[now]) && (stop(all[now - 1]) || now - from >= 3 && kana(all[now - 1]) && !kana(all[now]));
            if now == all.len() || good || now - from >= 8 && !ends(all[now]) && !matches!(all[now - 1] as u32, 0x0e40..=0x0e44) {
                let at = |i: usize| a + (b - a) * i as f64 / all.len() as f64;
                out.push((all[from..now].iter().collect(), at(from), at(now)));
                from = now;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_long_line_without_spaces_is_cut_into_pages() {
        let made = super::parted(vec![("今日のうちに注文すると、明日の朝には玄関先まで届きます。".into(), 1.0, 4.0), ("Hello".into(), 4.0, 5.0)]);
        assert!(made.len() > 4 && made.iter().all(|w| w.0.chars().count() <= 9), "{made:?}");
        assert_eq!(made.iter().map(|w| w.0.as_str()).collect::<String>(), "今日のうちに注文すると、明日の朝には玄関先まで届きます。Hello");
        assert!((made[made.len() - 2].2 - 4.0).abs() < 1e-9 && made[0].1 == 1.0);
    }
}
