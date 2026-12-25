use crate::lang;

type Word = (String, f64, f64);

pub struct Cue {
    pub from: f64,
    pub to: f64,
    pub lines: Vec<String>,
}

const LINE: usize = 42;
const TIGHT: usize = 32;
const PAUSE: f64 = 0.8;
const LONE: f64 = 1.5;
const LONG: f64 = 7.0;
const SHORT: f64 = 1.0;
const PACE: f64 = 17.0;

fn joined(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        let close = |c: Option<char>| c.is_some_and(lang::close_script);
        if !out.is_empty() && !(close(out.chars().last()) && close(w.0.chars().next())) {
            out.push(' ');
        }
        out += w.0.trim();
    }
    out
}

fn width(text: &str) -> usize {
    text.chars().filter(|c| !lang::mark_of(*c)).map(lang::wide).sum()
}

fn most(words: &[Word]) -> usize {
    let (mut wide, mut all) = (0, 0);
    for c in words.iter().flat_map(|w| w.0.chars()) {
        all += 1;
        wide += usize::from(lang::wide(c) == 2);
    }
    if wide * 2 > all { TIGHT } else { LINE }
}

fn bare(word: &str) -> &str {
    word.trim_end_matches(['"', '\'', '”', '’', '»', ')', '」', '』', '）'])
}

fn ends(words: &[Word], i: usize) -> bool {
    let w = bare(&words[i].0);
    let short = ["mr.", "mrs.", "ms.", "dr.", "st.", "vs.", "no.", "nr.", "z.b.", "e.g.", "i.e.", "sr.", "sra."].contains(&w.to_lowercase().as_str());
    let goes_on = words.get(i + 1).is_some_and(|n| n.0.starts_with(char::is_lowercase));
    w.ends_with(['!', '?', '。', '！', '？', '؟', '۔', '।', '…']) || w.ends_with('.') && !short && !goes_on
}

fn halts(words: &[Word], i: usize) -> bool {
    bare(&words[i].0).ends_with([',', ';', ':', '，', '、', '；', '：', '،', '؛'])
}

fn little(word: &str) -> bool {
    word.chars().all(char::is_alphabetic) && word.chars().count() <= 3 && !word.chars().any(lang::close_script)
}

fn laid(words: &[Word], most: usize) -> Option<(f64, Vec<String>)> {
    let whole = joined(words);
    if width(&whole) <= most {
        return Some((0.0, vec![whole]));
    }
    (1..words.len())
        .filter_map(|k| {
            let (a, b) = (joined(&words[..k]), joined(&words[k..]));
            let (x, y) = (width(&a), width(&b));
            if x > most || y > most {
                return None;
            }
            let alone = |n: usize| if n == 1 { 400.0 } else { 0.0 };
            let stop = if ends(words, k - 1) { -120.0 } else if halts(words, k - 1) { -60.0 } else if little(&words[k - 1].0) { 40.0 } else { 0.0 };
            Some(((x as f64 - y as f64).powi(2) / 4.0 + stop + alone(k) + alone(words.len() - k), vec![a, b]))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

fn split(words: &[Word]) -> Vec<(usize, usize, Vec<String>)> {
    let most = most(words);
    let n = words.len();
    let mut best: Vec<(f64, usize, Vec<String>)> = vec![(0.0, 0, vec![])];
    for end in 1..=n {
        let mut now = (f64::INFINITY, end - 1, vec![]);
        for from in (0..end).rev() {
            let part = &words[from..end];
            if end - from > 1 && (part[part.len() - 1].2 - part[0].1 > LONG || width(&joined(part)) > most * 2) {
                break;
            }
            let (rough, lines) = match laid(part, most) {
                Some(x) => x,
                None if end - from == 1 => (0.0, vec![joined(part)]),
                None => continue,
            };
            let inner = (from..end - 1).filter(|i| ends(words, *i)).count() as f64;
            let close = if end == n || ends(words, end - 1) { 0.0 } else if halts(words, end - 1) { 90.0 } else if little(&words[end - 1].0) { 320.0 } else { 240.0 };
            let alone = if end - from == 1 && n > 1 && most == LINE { 500.0 } else { 0.0 };
            let hung = if end < n && end - from > 1 && ends(words, end - 1) && ends(words, end - 2) { 60.0 } else { 0.0 };
            let cost = best[from].0 + 100.0 + hung + rough.max(0.0) / 8.0 + inner * 130.0 + close + alone;
            if cost < now.0 {
                now = (cost, from, lines);
            }
        }
        best.push(now);
    }
    let (mut out, mut end) = (vec![], n);
    while end > 0 {
        let (_, from, lines) = std::mem::take(&mut best[end]);
        out.push((from, end, lines));
        end = from;
    }
    out.reverse();
    out
}

pub fn beside(video: &std::path::Path, kind: &str) -> std::path::PathBuf {
    video.with_extension(kind)
}

pub fn write(film: &crate::film::Film, out: &str) -> Result<String, String> {
    let end = std::path::Path::new(out).extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    if end != "srt" && end != "vtt" {
        return Err(format!("{out} must end in .srt (YouTube, LinkedIn, Vimeo) or .vtt (websites, Vimeo)"));
    }
    let cues = cues(&words(film), film.dur);
    if cues.is_empty() {
        return Err("this film has no spoken words with their times. They come from a <voice>, from <captions src=\"talk.mp4\"/> or from a <video> cut by its words".into());
    }
    crate::film::free(out)?;
    std::fs::write(out, text(&cues, end == "vtt")).map_err(|e| format!("can't write {out}: {e}"))?;
    Ok(format!("{out}  {} subtitle{}, {:.1} to {:.1} s", cues.len(), if cues.len() == 1 { "" } else { "s" }, cues[0].from, cues[cues.len() - 1].to))
}

pub fn told(film: &crate::film::Film, video: &std::path::Path, kind: &str) -> String {
    write(film, &beside(video, kind).to_string_lossy()).unwrap_or_else(|m| format!("No subtitle file: {m}"))
}

pub fn words(film: &crate::film::Film) -> Vec<Word> {
    let shown = |w: &&Word| film.captioned.iter().any(|x| x.1 < (w.2 - 0.02).max(w.1 + 0.001) && x.2 > w.1 + 0.02);
    film.captioned.iter().chain(film.said.iter().filter(|w| !shown(w))).cloned().collect()
}

pub fn cues(words: &[Word], long: f64) -> Vec<Cue> {
    let mut words: Vec<Word> = lang::parted(words.to_vec()).into_iter().filter(|w| !w.0.trim().is_empty() && w.1 < long).collect();
    words.sort_by(|a, b| a.1.total_cmp(&b.1));
    words.dedup_by(|sign, word| {
        let shuts = sign.0.trim().chars().all(|c| "?!:;»…".contains(c)) && sign.1 - word.2 < PAUSE;
        if shuts {
            word.0 = format!("{} {}", word.0.trim(), sign.0.trim());
            word.2 = word.2.max(sign.2);
        }
        shuts
    });
    let mut out: Vec<Cue> = vec![];
    let mut from = 0;
    for i in 1..=words.len() {
        let gap = |i: usize| words.get(i).map_or(f64::INFINITY, |w| w.1 - words[i - 1].2);
        let lone = i - from == 1 || gap(i + 1) >= PAUSE || i - from > 1 && gap(i - 1) >= PAUSE;
        if gap(i) < if lone { LONE } else { PAUSE } {
            continue;
        }
        let run = &words[from..i];
        out.extend(split(run).into_iter().map(|(a, b, lines)| Cue { from: run[a].1.max(0.0), to: run[a..b].iter().map(|w| w.2).fold(0.0, f64::max), lines }));
        from = i;
    }
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(long, |c| c.from);
        let need = (out[i].lines.iter().map(|l| width(l)).sum::<usize>() as f64 / PACE).max(SHORT);
        let c = &mut out[i];
        c.to = if next - c.to < 0.25 { next } else { (c.to + 0.2).max(c.from + need).min(next) }.min(long);
    }
    out.retain(|c| c.to - c.from > 0.001);
    out
}

fn clock(t: f64, mark: char) -> String {
    let ms = (t * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{mark}{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

pub fn text(cues: &[Cue], vtt: bool) -> String {
    let mut out = String::from(if vtt { "WEBVTT\n\n" } else { "" });
    for (i, c) in cues.iter().enumerate() {
        let mark = if vtt { '.' } else { ',' };
        let said = c.lines.join("\n");
        let said = if vtt { said.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") } else { said };
        out += &format!("{}\n{} --> {}\n{said}\n\n", i + 1, clock(c.from, mark), clock(c.to, mark));
    }
    out.truncate(out.trim_end().len());
    out + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, pace: f64) -> Vec<Word> {
        let mut t = 0.5;
        text.split(' ')
            .map(|w| {
                let from = t;
                t += pace * w.chars().count().max(2) as f64;
                (w.to_string(), from, t - 0.02)
            })
            .collect()
    }

    fn fits(all: &[Cue], most: usize) {
        for (i, c) in all.iter().enumerate() {
            assert!(c.lines.len() <= 2 && c.lines.iter().all(|l| width(l) <= most && !l.is_empty()), "{:?}", c.lines);
            assert!(c.to > c.from && all.get(i + 1).is_none_or(|n| c.to <= n.from), "{} {}", c.from, c.to);
        }
    }

    #[test]
    fn lines_break_where_a_thought_ends() {
        let text = "Every morning the baker opens the small shop at the corner. She lights the oven, fills the shelves with bread, and waits for the first guests. Dr. Miller always comes at seven. He buys two rolls.";
        let words = said(text, 0.07);
        let all = cues(&words, 60.0);
        fits(&all, 42);
        assert_eq!(all.iter().flat_map(|c| &c.lines).cloned().collect::<Vec<_>>().join(" "), text);
        assert!(all.iter().all(|c| c.lines.iter().all(|l| l.contains(' '))), "{}", super::text(&all, false));
        let stops = all.iter().filter(|c| c.lines[c.lines.len() - 1].ends_with(['.', ','])).count();
        assert_eq!(stops, all.len(), "{}", super::text(&all, false));
        assert!(all.iter().all(|c| !c.lines.iter().any(|l| l.ends_with("Dr."))));
    }

    #[test]
    fn a_pause_ends_a_subtitle_and_nothing_flashes() {
        let words = vec![("Hello.".to_string(), 1.0, 1.3), ("Now".into(), 4.0, 4.2), ("we".into(), 4.2, 4.3), ("start.".into(), 4.3, 4.6)];
        let all = cues(&words, 6.0);
        assert_eq!(super::text(&all, false), "1\n00:00:01,000 --> 00:00:02,000\nHello.\n\n2\n00:00:04,000 --> 00:00:05,000\nNow we start.\n");
        assert_eq!(super::text(&cues(&[("a<b".into(), 0.0, 1.0)], 3700.0), true), "WEBVTT\n\n1\n00:00:00.000 --> 00:00:01.200\na&lt;b\n");
        let words = vec![("He".to_string(), 0.0, 0.2), ("left.".into(), 0.2, 0.6), ("Why?".into(), 1.5, 1.8), ("Nobody".into(), 2.7, 3.0), ("knows.".into(), 3.0, 3.4)];
        assert_eq!(cues(&words, 9.0).iter().map(|c| c.lines.join("|")).collect::<Vec<_>>(), ["He left.", "Why? Nobody knows."]);
        let words = vec![("Un".to_string(), 0.0, 0.2), ("mot.".into(), 0.2, 0.6), ("Pourquoi".into(), 1.5, 1.9), ("?".into(), 1.9, 2.0), ("Personne".into(), 2.9, 3.2), ("ne".into(), 3.2, 3.3), ("sait.".into(), 3.3, 3.7)];
        assert_eq!(cues(&words, 9.0).iter().map(|c| c.lines.join("|")).collect::<Vec<_>>(), ["Un mot.", "Pourquoi ? Personne ne sait."]);
        assert_eq!(clock(3661.5, ','), "01:01:01,500");
    }

    #[test]
    fn scripts_without_spaces_stay_whole_and_short() {
        let words = vec![("今天开始使用新的工具，让每天的工作更加简单，并且节省很多时间。".to_string(), 0.0, 6.0)];
        let all = cues(&words, 8.0);
        fits(&all, 32);
        assert_eq!(all.iter().flat_map(|c| &c.lines).cloned().collect::<String>(), words[0].0);
        let words = said("오늘 새로운 일을 쉽게 시작하고 매일 시간을 아껴 보세요. 우리는 함께 합니다.", 0.12);
        let all = cues(&words, 30.0);
        fits(&all, 32);
        assert!(all.iter().any(|c| c.lines.iter().any(|l| l.contains(' '))));
    }
}
