use skrifa::{MetadataProvider, string::StringId};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};

thread_local! {
    pub static NOW: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST: RefCell<std::collections::HashMap<u64, bool>> = RefCell::new(Default::default());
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

pub fn of_letters(text: &str) -> Option<&'static str> {
    let (mut all, mut ours, mut urdu, mut persian, mut joined, mut arabic, mut others) = (0, 0, 0, 0, 0, 0, 0);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        all += 1;
        if !matches!(c, '\u{0600}'..='\u{06ff}' | '\u{0750}'..='\u{077f}') {
            continue;
        }
        ours += 1;
        match c {
            'ٹ' | 'ڈ' | 'ڑ' | 'ں' | 'ہ' | 'ۂ' | 'ے' | 'ۓ' => urdu += 1,
            'پ' | 'چ' | 'ژ' | 'گ' => persian += 1,
            'ک' | 'ی' => joined += 1,
            'ة' | 'ك' | 'ي' => arabic += 1,
            '\u{0621}'..='\u{065f}' | '\u{0670}' | '\u{0671}' | 'ھ' | 'ۃ' | 'ۀ' => {}
            _ => others += 1,
        }
    }
    if ours * 2 <= all || others * 100 > ours {
        None
    } else if urdu * 50 >= ours {
        Some("ur")
    } else if urdu == 0 && persian * 100 >= ours {
        Some("fa")
    } else {
        (urdu == 0 && persian == 0 && joined * 100 < ours && arabic * 50 >= ours).then_some("ar")
    }
}

pub fn part(lang: &str, shown: usize, of: usize) -> String {
    let rest = of.saturating_sub(shown);
    let word = match base(lang).as_str() {
        "en" => "of",
        "de" => "von",
        "fr" => "sur",
        "es" | "pt" => "de",
        "it" => "di",
        "nl" => "van",
        "ar" => "من",
        "ur" => return format!("{of} میں سے {shown}"),
        "ja" => return format!("ほか{rest}件"),
        _ => return format!("+ {rest}"),
    };
    format!("{shown} {word} {of}")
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

pub fn unseen(c: char) -> bool {
    c.is_whitespace() || c.is_control() || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{e0000}'..='\u{e0fff}')
}

pub fn last(font: &parley::FontData) -> bool {
    LAST.with_borrow_mut(|l| *l.entry(font.data.id()).or_insert_with(|| faces(font).1))
}

pub fn note(text: &str, range: std::ops::Range<usize>, font: &parley::FontData, glyphs: &[vello_cpu::Glyph]) -> Vec<char> {
    let last = last(font);
    if !HEARD.get() && !last && glyphs.iter().all(|g| g.id != 0) {
        return vec![];
    }
    let said = text.get(range).unwrap_or("");
    let lost: Vec<char> = if last {
        said.chars().filter(|c| !unseen(*c)).collect()
    } else if glyphs.iter().any(|g| g.id == 0) {
        let map = skrifa::FontRef::from_index(font.data.data(), font.index).ok();
        said.chars().filter(|c| !unseen(*c) && map.as_ref().is_none_or(|m| m.charmap().map(*c).is_none_or(|g| g.to_u32() == 0))).collect()
    } else {
        vec![]
    };
    if !HEARD.get() {
        return lost;
    }
    let name = faces(font).0;
    SEEN.with_borrow_mut(|s| {
        s.entry(if lost.is_empty() { name } else { String::new() }).or_default().extend(if lost.is_empty() { said.chars().filter(|c| c.is_alphabetic()).take(4).collect() } else { lost.clone() });
    });
    lost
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

pub fn leading(text: &str, urdu: bool) -> Option<f32> {
    if text.chars().any(arabic) {
        return Some(if urdu { 2.1 } else { 1.35 });
    }
    text.chars().any(|c| matches!(c as u32, 0x0900..=0x097f)).then_some(1.3)
}

pub fn korean(text: &str) -> bool {
    text.chars().any(|c| matches!(c as u32, 0xac00..=0xd7af))
}

pub fn wide(c: char) -> usize {
    if matches!(c as u32, 0x3001..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0xff00..=0xff60 | 0x20000..=0x3ffff) { 2 } else { 1 }
}

pub fn mark_of(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036f | 0x0e31 | 0x0e33..=0x0e3a | 0x0e47..=0x0e4e | 0x0eb1 | 0x0eb3..=0x0ebc | 0x0ec8..=0x0ece)
}

fn cuts(text: &str) -> Vec<usize> {
    thread_local! {
        static CUT: icu_segmenter::WordSegmenterBorrowed<'static> = icu_segmenter::WordSegmenter::new_dictionary(Default::default());
    }
    if !text.chars().any(close_script) {
        return vec![];
    }
    CUT.with(|c| c.segment_str(text).collect())
}

fn arabic(c: char) -> bool {
    matches!(c as u32, 0x0620..=0x064a | 0x066e..=0x06d3 | 0x06d5 | 0x06ee | 0x06ef | 0x06fa..=0x06fc | 0x06ff | 0x0750..=0x077f | 0x08a0..=0x08c8) && !matches!(c as u32, 0x0621 | 0x0670 | 0x0674 | 0x08ad)
}

fn joins_next(c: char) -> bool {
    arabic(c) && !matches!(c as u32, 0x0622..=0x0625 | 0x0627 | 0x0629 | 0x062f..=0x0632 | 0x0648 | 0x0671..=0x0673 | 0x0675..=0x0677 | 0x0688..=0x0699 | 0x06c0 | 0x06c3..=0x06cb | 0x06cd | 0x06cf | 0x06d2 | 0x06d3 | 0x06d5 | 0x06ee | 0x06ef | 0x0759..=0x075b | 0x076b | 0x076c | 0x0771 | 0x0773 | 0x0774 | 0x0778 | 0x0779 | 0x08aa..=0x08ac | 0x08ae | 0x08b1 | 0x08b2 | 0x08b9)
}

pub fn letters(text: &str) -> Vec<usize> {
    let silent = |c: char| matches!(c as u32, 0x0610..=0x061a | 0x064b..=0x065f | 0x0670 | 0x06d6..=0x06dc | 0x06df..=0x06e4 | 0x06e7 | 0x06e8 | 0x06ea..=0x06ed | 0x08ca..=0x08ff);
    let mut out = vec![];
    let mut open = false;
    let whole: Vec<usize> = icu_segmenter::GraphemeClusterSegmenter::new().segment_str(text).collect();
    for (i, c) in text.char_indices() {
        if silent(c) && i > 0 {
            continue;
        }
        if !c.is_whitespace() && whole.binary_search(&i).is_ok() && !(i > 0 && close_script(c) && mark_of(c)) && !(open && arabic(c)) {
            out.push(i);
        }
        open = joins_next(c) || c == '\u{200d}';
    }
    out
}

pub fn starts(text: &str) -> Vec<usize> {
    let hard: Vec<usize> = cuts(text);
    let mut out = vec![];
    let mut before: Option<char> = None;
    for (i, c) in text.char_indices() {
        let opens = |c: char| "「『（［｛〈《【〔“‘([{\"'".contains(c);
        let first = !c.is_whitespace() && before.is_none_or(char::is_whitespace);
        let next = before.is_some_and(|b| !b.is_whitespace() && !opens(b)) && (c.is_alphanumeric() || opens(c)) && !mark_of(c) && hard.binary_search(&i).is_ok() && (close_script(c) || before.is_some_and(close_script));
        if first || next {
            out.push(i);
        }
        before = Some(c);
    }
    out
}

pub fn words(text: &str) -> Vec<&str> {
    let at = starts(text);
    at.iter().enumerate().map(|(i, a)| text[*a..at.get(i + 1).copied().unwrap_or(text.len())].trim_end()).collect()
}

pub fn script(lang: &str, text: &str) -> String {
    let has = |a: u32, b: u32| text.chars().any(|c| (a..=b).contains(&(c as u32)));
    let own = base(lang);
    let found = if has(0x3041, 0x30ff) { "ja" } else if has(0xac00, 0xd7af) { "ko" } else if has(0x3400, 0x9fff) || has(0x20000, 0x3ffff) { if own == "ja" { "ja" } else { "zh" } } else if has(0x0e00, 0x0e7f) { "th" } else if has(0x0e80, 0x0eff) { "lo" } else if has(0x1780, 0x17ff) { "km" } else if has(0x1000, 0x109f) { "my" } else { "" };
    if found.is_empty() { own } else { found.to_string() }
}

pub fn time(lang: &str, text: &str) -> f64 {
    let text = text.replace("<br>", " ");
    let own = |c: char| close_script(c) || matches!(c as u32, 0xac00..=0xd7af);
    let close = text.chars().filter(|c| own(*c) && c.is_alphanumeric()).count() as f64;
    let rest: String = text.chars().map(|c| if own(c) { ' ' } else { c }).collect();
    let letters = rest.chars().filter(|c| c.is_alphanumeric()).count() as f64;
    let words = rest.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count() as f64;
    let each = match script(lang, &text).as_str() {
        "zh" => 0.12,
        "ja" => 0.13,
        "ko" => 0.09,
        _ => 0.055,
    };
    let all = if close > 0.0 { words } else { text.split_whitespace().count() as f64 };
    0.35 + close * each + (all * 0.21).max(letters * 0.045)
}

pub fn foreign(lang: &str, text: &str) -> bool {
    !matches!(base(lang).as_str(), "" | "en") || text.chars().any(|c| close_script(c) && c.is_alphanumeric() || matches!(c as u32, 0xac00..=0xd7af))
}

pub fn size(text: &str) -> String {
    let close = text.chars().filter(|c| close_script(*c) && c.is_alphanumeric() && !mark_of(*c)).count();
    if close > 0 { format!("{} letters", text.chars().filter(|c| c.is_alphanumeric() && !mark_of(*c)).count()) } else { format!("{} words", text.split_whitespace().count()) }
}

pub fn stops(word: &str) -> bool {
    word.ends_with(['.', '!', '?', ',', ':', ';', '。', '！', '？', '，', '、', '：', '；'])
}

fn whole(words: Vec<(String, f64, f64)>) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = vec![];
    let mut i = 0;
    while i < words.len() {
        let close = |w: &str| w.chars().all(close_script);
        let mut j = i + 1;
        while j < words.len() && close(&words[i].0) && close(&words[j].0) && words[j].1 - words[j - 1].2 < 0.3 {
            j += 1;
        }
        let text: String = words[i..j].iter().map(|w| w.0.as_str()).collect();
        let at = if j - i > 1 { starts(&text) } else { vec![] };
        let mut p = 0;
        for w in &words[i..j] {
            match out.last_mut() {
                Some(o) if p > 0 && at.binary_search(&p).is_err() && o.0.chars().count() + w.0.chars().count() <= 8 => (o.0, o.2) = (format!("{}{}", o.0, w.0), w.2),
                _ => out.push(w.clone()),
            }
            p += w.0.len();
        }
        i = j;
    }
    out
}

pub fn parted(words: Vec<(String, f64, f64)>) -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    for (w, a, b) in whole(words) {
        let all: Vec<char> = w.chars().collect();
        if all.len() <= 8 || !all.iter().any(|c| close_script(*c)) {
            out.push((w, a, b));
            continue;
        }
        let kana = |c: char| matches!(c as u32, 0x3041..=0x309f);
        let stop = |c: char| "、。！？，．,.!?".contains(c);
        let ends = |c: char| matches!(c as u32, 0x0e31 | 0x0e33..=0x0e3a | 0x0e45..=0x0e4e) || stop(c) || "ーっゃゅょャュョッ」）".contains(c);
        let at: Vec<usize> = starts(&w).iter().map(|p| w[..*p].chars().count()).collect();
        let (mut from, mut now) = (0, 0);
        while now < all.len() {
            now += 1;
            let good = now < all.len() && !ends(all[now]) && (stop(all[now - 1]) || now - from >= 3 && kana(all[now - 1]) && !kana(all[now]));
            let full = now - from >= 8 && now < all.len();
            if let Some(k) = at.iter().rev().find(|k| full && !good && **k <= now && **k >= from + 3) {
                now = *k;
            }
            if now == all.len() || good || full && (at.contains(&now) || !ends(all[now]) && !matches!(all[now - 1] as u32, 0x0e40..=0x0e44)) {
                let at = |i: usize| a + (b - a) * i as f64 / all.len() as f64;
                out.push((all[from..now].iter().collect(), at(from), at(now)));
                from = now;
            }
        }
    }
    bound(out)
}

fn bound(mut all: Vec<(String, f64, f64)>) -> Vec<(String, f64, f64)> {
    let shuts = |c: char| "、。，．・：；！？!?,.」』）］｝〉》】〕”’)]}ーぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ々ゝゞヽヾ…‥".contains(c);
    let opens = |c: char| "「『（［｛〈《【〔“‘([{".contains(c);
    let close = |w: &str| w.chars().any(close_script);
    let mut i = 1;
    while i < all.len() {
        let (a, b) = (all[i - 1].clone(), all[i].clone());
        if !(close(&a.0) || close(&b.0)) || b.1 - a.2 > 0.3 {
            i += 1;
            continue;
        }
        let whole = format!("{}{}", a.0, b.0);
        let ahead = b.0.chars().take_while(|c| shuts(*c)).map(char::len_utf8).sum::<usize>();
        let behind = a.0.chars().rev().take_while(|c| opens(*c)).map(char::len_utf8).sum::<usize>();
        let cut = if ahead > 0 { a.0.len() + ahead } else { a.0.len() - behind };
        if cut == 0 || cut == whole.len() {
            all[i - 1] = (whole, a.1, b.2);
            all.remove(i);
            continue;
        }
        if cut != a.0.len() {
            let (from, long) = if ahead > 0 { (b.1, b.2 - b.1) } else { (a.1, a.2 - a.1) };
            let (part, of) = if ahead > 0 { (ahead, b.0.len()) } else { (a.0.len() - behind, a.0.len()) };
            let at = from + long * part as f64 / of as f64;
            all[i - 1] = (whole[..cut].to_string(), a.1, at);
            all[i] = (whole[cut..].to_string(), at, b.2);
        }
        i += 1;
    }
    all
}

#[cfg(test)]
mod tests {
    #[test]
    fn letters_that_are_joined_stay_together() {
        let cut = |t: &str| { let at = super::letters(t); at.iter().enumerate().map(|(i, a)| t[*a..at.get(i + 1).copied().unwrap_or(t.len())].trim_end().to_string()).collect::<Vec<_>>().join("|") };
        for (text, want) in [("اطلب اليوم", "ا|طلب|ا|ليو|م"), ("مَدْرَسَة", "مَدْ|رَ|سَة"), ("سلام", "سلا|م"), ("می\u{200c}خواهم", "می\u{200c}|خو|ا|هم"), ("ماء 25", "ما|ء|2|5"), ("Sale é", "S|a|l|e|é"), ("e\u{301}a", "e\u{301}|a"), ("สวัสดี", "ส|วั|ส|ดี"), ("今日", "今|日"), ("שלום", "ש|ל|ו|ם")] {
            assert_eq!(cut(text), want);
        }
    }

    #[test]
    fn no_piece_begins_or_ends_with_a_sign_that_must_not_stand_there() {
        let mut bad = vec![];
        for long in ["彼は「明日の朝に必ず届きます」と言って、（少し笑いながら）サーバーを止めた。", "今天「下单」，明天（送到）您家。他说：“好的”，然后走了！", "新しいPostyFrames（2027年版）は「無料」です。ぜひチェックしてください。"] {
            let all: Vec<char> = long.chars().collect();
            for n in 1..=12 {
                let made = super::parted(all.chunks(n).enumerate().map(|(i, c)| (c.iter().collect(), i as f64, i as f64 + 1.0)).collect());
                assert_eq!(made.iter().map(|w| w.0.as_str()).collect::<String>(), long);
                assert!(made.iter().all(|w| w.1 < w.2) && made.windows(2).all(|w| w[0].2 <= w[1].1 + 1e-9), "{made:?}");
                bad.extend(made.iter().filter(|w| w.0.starts_with(['」', '）', '”', '、', '。', '，', '！', 'ー', 'ッ']) || w.0.ends_with(['「', '（', '“'])).map(|w| format!("{n}: {}", w.0)));
            }
        }
        assert!(bad.is_empty(), "{} pieces: {bad:?}", bad.len());
        let plain = vec![("Hello".to_string(), 0.0, 1.0), ("(world)".to_string(), 1.0, 2.0)];
        assert_eq!(super::parted(plain.clone()), plain);
    }

    #[test]
    fn a_long_line_without_spaces_is_cut_into_pages() {
        let made = super::parted(vec![("今日のうちに注文すると、明日の朝には玄関先まで届きます。".into(), 1.0, 4.0), ("Hello".into(), 4.0, 5.0)]);
        assert!(made.len() > 4 && made.iter().all(|w| w.0.chars().count() <= 9), "{made:?}");
        assert_eq!(made.iter().map(|w| w.0.as_str()).collect::<String>(), "今日のうちに注文すると、明日の朝には玄関先まで届きます。Hello");
        assert!((made[made.len() - 2].2 - 4.0).abs() < 1e-9 && made[0].1 == 1.0);
    }
}
