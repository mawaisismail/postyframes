use crate::film::inside;
use crate::voice;
use crate::film::hash;
use serde_json::{Value, json};
use std::{
    f64::consts::TAU,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const RATE: f64 = 48000.0;
pub const EFFECTS: [&str; 7] = ["pop", "tick", "click", "whoosh", "swell", "hit", "ding"];

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Source {
    File(PathBuf, u64),
    Effect(String),
    Made(Box<crate::matter::Recipe>),
}

#[derive(Clone, Debug)]
pub struct Cue {
    pub source: Source,
    pub start: f64,
    pub end: f64,
    pub skip: f64,
    pub volume: f64,
    pub fade: (f64, f64),
    pub speech: bool,
    pub repeat: bool,
    pub from: Written,
    pub round: Option<f64>,
    pub cuts: Vec<[f64; 3]>,
    pub pace: Option<crate::ramp::Ramp>,
    pub under: Option<f64>,
}

#[derive(Clone)]
pub struct Written {
    pub before: String,
    pub text: String,
    pub gain: f64,
}

impl Cue {
    pub fn absent(&self) -> bool {
        matches!(&self.source, Source::File(p, _) if p.as_os_str().is_empty())
    }
}

fn present(cues: &[Cue]) -> Vec<Cue> {
    cues.iter().filter(|c| !c.absent()).cloned().collect()
}

impl Default for Written {
    fn default() -> Written {
        Written { before: String::new(), text: String::new(), gain: 1.0 }
    }
}

impl std::fmt::Debug for Written {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.over() {
            f.write_str(OVER)?;
        }
        Ok(())
    }
}

pub const OVER: &str = "over-music";

pub fn over(v: Option<&str>) -> Result<bool, String> {
    match v {
        None | Some("no" | "off") => Ok(false),
        Some("" | "yes" | "on") => Ok(true),
        Some(v) => Err(format!("{OVER}=\"{v}\": it is yes or no. With yes the music steps back for a moment while this sounds. Write only: {OVER}")),
    }
}

pub fn tail(over: bool) -> &'static str {
    if over { " over-music" } else { "" }
}

impl Written {
    pub fn over(&self) -> bool {
        let quoted = |k: usize| self.text.split('"').nth(k);
        self.text.split('"').enumerate().step_by(2).any(|(k, bare)| bare.split([' ', '\n', '/', '>']).any(|w| w == OVER || w.strip_suffix('=') == Some(OVER) && !matches!(quoted(k + 1), Some("no" | "off"))))
    }

    pub fn ahead(&self) -> String {
        let t = self.with(&[(OVER, "")]);
        let end = if t.ends_with("/>") { t.len() - 2 } else { t.len() };
        format!("{} {OVER}{}", t[..end].trim_end(), &t[end..])
    }

    pub fn with(&self, all: &[(&str, &str)]) -> String {
        let mut t = self.text.clone();
        for (name, value) in all {
            let key = format!("{name}=\"");
            let at = t.match_indices(&key).map(|m| m.0).find(|i| *i == 0 || t[..*i].ends_with(' '));
            if let Some((i, end)) = at.and_then(|i| Some((i, i + key.len() + t[i + key.len()..].find('"')? + 1))) {
                if !value.is_empty() {
                    t.replace_range(i..end, &format!("{key}{value}\""));
                    continue;
                }
                t.replace_range(i..end, "");
                t = t.trim_end().replace("  ", " ").replace(" />", "/>").replace(" >", ">");
            }
            if value.is_empty() {
                continue;
            }
            let new = format!("{key}{value}\"");
            let end = if t.ends_with("/>") { t.len() - 2 } else if t.ends_with('>') { t.len() - 1 } else { t.len() };
            t.insert_str(end, &if end == 0 { new } else { format!(" {new}") });
        }
        format!("{}{t}", self.before)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Speech {
    pub wav: PathBuf,
    pub words: Vec<(String, f64, f64)>,
    pub length: f64,
    pub doubt: Option<(String, String)>,
}

fn doubt(v: &Value) -> Option<(String, String)> {
    Some((v["doubt"][0].as_str()?.into(), v["doubt"][1].as_str()?.into()))
}

fn read(json: &Path, wav: PathBuf) -> Result<Speech, String> {
    let bad = || format!("{} is not a word list. It needs {{\"words\": [[\"word\", start, end]], \"length\": seconds}}", json.display());
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(json).map_err(|e| format!("can't read {}: {e}", json.display()))?).map_err(|_| bad())?;
    let words: Option<Vec<_>> = v["words"].as_array().ok_or_else(bad)?.iter().map(|w| Some((w[0].as_str()?.to_string(), w[1].as_f64()?, w[2].as_f64()?))).collect();
    let words = words.ok_or_else(bad)?;
    let length = v["length"].as_f64().unwrap_or_else(|| words.last().map_or(0.0, |w| w.2));
    Ok(Speech { wav, words, length, doubt: doubt(&v) })
}

pub fn list(json: &Path) -> Result<Vec<(String, f64, f64)>, String> {
    read(json, PathBuf::new()).map(|s| s.words)
}

thread_local! {
    pub static TOLD: std::cell::RefCell<Option<std::collections::VecDeque<Value>>> = const { std::cell::RefCell::new(None) };
    pub static KEPT: std::cell::RefCell<Vec<Value>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    pub static DRY: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

pub fn guess(cache: &Path, line: &voice::Line) -> Speech {
    let (wav, json) = voice::kept(&cache.join("voice"), line);
    let made = read(&json, wav.clone()).ok();
    if let Some(s) = made.as_ref().filter(|s| !s.words.is_empty()) {
        return s.clone();
    }
    if made.is_none() {
        DRY.set(DRY.get().map(|n| n + 1));
    }
    let mut at = 0.2;
    let mut one = |w: &str| {
        let from = at;
        at += (w.chars().count() as f64 + 1.0) / 15.0 / line.speed;
        (w.to_string(), from, at)
    };
    let mut words: Vec<(String, f64, f64)> = line.text.split_whitespace().map(&mut one).collect();
    let mut length = at + 0.2;
    if let Some(s) = made.filter(|s| s.length > 0.0) {
        let by = s.length / length;
        words.iter_mut().for_each(|w| (w.1, w.2) = (w.1 * by, w.2 * by));
        length = s.length;
    }
    Speech { wav, words, length, doubt: None }
}

fn known<T>(make: impl FnOnce() -> Result<T, String>, out: impl Fn(&T) -> Value, back: impl Fn(&Value) -> Option<T>) -> Result<T, String> {
    if let Some(next) = TOLD.with_borrow_mut(|t| t.as_mut().map(|t| t.pop_front())) {
        let v = next.ok_or("this film has sound, and what is known about its sound did not come along")?;
        return match v["error"].as_str() {
            Some(m) => Err(m.into()),
            None => back(&v["ok"]).ok_or("what is known about this film's sound can't be read".into()),
        };
    }
    let made = make();
    KEPT.with_borrow_mut(|k| k.push(match &made {
        Ok(x) => json!({ "ok": out(x) }),
        Err(m) => json!({ "error": m }),
    }));
    made
}

fn said(s: &Speech) -> Value {
    json!({ "words": s.words, "length": s.length, "doubt": s.doubt })
}

fn told(v: &Value) -> Option<Speech> {
    let words: Option<Vec<_>> = v["words"].as_array()?.iter().map(|w| Some((w[0].as_str()?.to_string(), w[1].as_f64()?, w[2].as_f64()?))).collect();
    Some(Speech { wav: PathBuf::new(), words: words?, length: v["length"].as_f64()?, doubt: doubt(v) })
}

pub fn length(path: &Path) -> Result<f64, String> {
    known(|| measure(path), |x| json!(x), Value::as_f64)
}

pub fn file(dir: &Path, src: &str) -> Result<(PathBuf, u64, f64), String> {
    let found = known(
        || {
            let path = inside(dir, src).map_err(|m| format!("the sound {m}"))?;
            let bytes = fs::read(&path).map_err(|_| format!("the sound \"{src}\" can't be read"))?;
            Ok((path.clone(), hash(&bytes), measure(&path).unwrap_or(0.0)))
        },
        |x| json!([x.1.to_string(), x.2]),
        |v| Some((dir.join(src), v[0].as_str()?.parse().ok()?, v[1].as_f64()?)),
    )?;
    Ok(found)
}

pub fn pulse(song: &crate::pulse::Song) -> Result<crate::pulse::Pulse, String> {
    known(|| song.pulse(), |p| json!([p.period, p.first, p.loose]), |v| Some(crate::pulse::Pulse { period: v[0].as_f64()?, first: v[1].as_f64()?, loose: v[2].as_f64()? }))
}

pub fn own(dir: &Path, src: &str, words: Option<&str>) -> Result<Speech, String> {
    known(|| own_now(dir, src, words), said, told)
}

pub fn speak(cache: &Path, lines: &[voice::Line]) -> Result<Vec<Speech>, String> {
    if DRY.get().is_some() {
        return Ok(lines.iter().map(|l| guess(cache, l)).collect());
    }
    known(|| speak_now(cache, lines), |x| json!(x.iter().map(said).collect::<Vec<_>>()), |v| v.as_array()?.iter().map(told).collect())
}

pub fn lacking(cache: &Path, lines: &[voice::Line]) -> Option<String> {
    if DRY.get().is_some() || TOLD.with_borrow(Option::is_some) { None } else { voice::lacking(cache, lines) }
}

pub fn unheard(dir: &Path, cache: &Path, src: &str) -> Option<String> {
    if TOLD.with_borrow(Option::is_some) || heard_at(cache, &inside(dir, src).ok()?).ok()?.exists() { None } else { voice::deaf() }
}

pub fn heard(dir: &Path, cache: &Path, src: &str) -> Result<Speech, String> {
    known(|| heard_now(dir, cache, src), said, told)
}

pub fn words(dir: &Path, file: &str) -> Result<Speech, String> {
    known(|| words_now(dir, file), said, told)
}

pub fn bands(cues: &[Cue], seconds: f64, cache: &Path) -> Result<Vec<[f32; 4]>, String> {
    known(
        || bands_now(&present(cues), seconds, cache),
        |x| json!(x),
        |v| v.as_array()?.iter().map(|b| Some(std::array::from_fn(|i| b[i].as_f64().unwrap_or(0.0) as f32))).collect(),
    )
}

pub fn moving(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, e)| ["mp4", "m4v", "mov", "webm", "mkv", "gif"].contains(&e.trim().to_ascii_lowercase().as_str()))
}

pub const MEDIA: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,wav,mp3,ogg,flac,aac,aiff";

fn own_now(dir: &Path, src: &str, words: Option<&str>) -> Result<Speech, String> {
    let wav = inside(dir, src).map_err(|m| format!("the recording {m}"))?;
    match words {
        Some(w) => read(&inside(dir, w).map_err(|m| format!("the word list {m}"))?, wav),
        None => Ok(Speech { length: measure(&wav)?, wav, ..Speech::default() }),
    }
}

pub fn seconds(path: &Path) -> Option<f64> {
    measure(path).ok()
}

pub fn no_probe() -> &'static str {
    if Command::new("ffmpeg").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok() {
        "ffprobe was not found on this machine, only ffmpeg. It is the part that reads how long a file is. Install the whole ffmpeg, ffprobe comes with it"
    } else {
        "ffmpeg was not found on this machine. Install ffmpeg (ffprobe comes with it)"
    }
}

pub fn no_film(path: &Path) -> String {
    let file = path.display();
    let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let Ok(o) = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-show_entries", "format=duration:stream=codec_type,width,height,sample_aspect_ratio:stream_tags=rotate:stream_side_data=rotation:stream_disposition=attached_pic", "-of", "json"]).arg(path).output() else {
        return format!("{file} is not a film: a film is an HTML file. {}", no_probe());
    };
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    let all = v["streams"].as_array().cloned().unwrap_or_default();
    let long = v["format"]["duration"].as_str().and_then(|d| d.parse::<f64>().ok()).map_or(0.0, |d| (d * 100.0).floor() / 100.0);
    let picture = all.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    if long <= 0.0 || picture.is_none() && !all.iter().any(|s| s["codec_type"] == "audio") {
        return format!("{file} is not a film: a film is an HTML file, and this one holds no text{}", if ["png", "jpg", "jpeg", "webp", "gif", "avif", "heic"].contains(&kind.as_str()) { ". A picture goes into a film as <img src>" } else { "" });
    }
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok());
    let size = picture.map_or((1080.0, 1080.0), |s| {
        let turned = s["side_data_list"].as_array().and_then(|l| l.iter().find_map(|d| number(&d["rotation"]))).or_else(|| number(&s["tags"]["rotate"])).unwrap_or(0.0);
        let dots = s["sample_aspect_ratio"].as_str().and_then(|r| r.split_once(':')).and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?)).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0);
        let (w, h) = (number(&s["width"]).unwrap_or(1920.0) * dots, number(&s["height"]).unwrap_or(1080.0));
        if (turned / 90.0).round() as i64 % 2 == 0 { (w, h) } else { (h, w) }
    });
    let (w, h) = (((size.0 / 2.0).round() * 2.0).max(2.0), ((size.1 / 2.0).round() * 2.0).max(2.0));
    let name = path.file_name().map(|n| n.to_string_lossy().replace('&', "&amp;").replace('"', "&quot;")).unwrap_or_default();
    let shown = if picture.is_some() { format!("<video src=\"{name}\" volume=\"1\" style=\"position: absolute; inset: 0px; object-fit: cover\"/>") } else { format!("<audio src=\"{name}\"/>") };
    let heard = all.iter().any(|s| s["codec_type"] == "audio");
    let words = if heard { format!("\n    <captions src=\"{name}\"/>") } else { String::new() };
    let base = path.with_extension("");
    let free = ["", "-film", "-film-2", "-film-3"].iter().map(|e| format!("{}{e}", base.display())).find(|b| [".html", ".srt", "-new.mp4"].iter().all(|e| !Path::new(&format!("{b}{e}")).exists())).unwrap_or(format!("{}-film-4", base.display()));
    let typed = |f: String| if f.chars().all(|c| c.is_alphanumeric() || "/\\:._-".contains(c)) { f } else { format!("\"{f}\"") };
    let (film, srt, new) = (typed(format!("{free}.html")), typed(format!("{free}.srt")), typed(format!("{free}-new.mp4")));
    let what = if picture.is_some() { "a video" } else { "a sound" };
    let then = if heard {
        format!("postyframes captions {film} -o {srt}   what is said, as a subtitle file\n  postyframes render {film} -o {new}   a video with the words in the picture")
    } else {
        format!("postyframes render {film} -o {new}\nThis video has no sound, so there is nothing to write down as captions.")
    };
    format!("{file} is {what}. captions, check, look and render read a film: an HTML file that {} it. Save this as {film}, beside {name}:\n\n<film width=\"{w}\" height=\"{h}\">\n  <scene duration=\"{long}s\">\n    {shown}{words}\n  </scene>\n</film>\n\nThen:\n  {then}", if picture.is_some() { "shows" } else { "plays" })
}

pub fn measure(path: &Path) -> Result<f64, String> {
    if !path.exists() {
        return Err(format!("there is no file {}", path.display()));
    }
    let out = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path).output().map_err(|_| no_probe())?;
    String::from_utf8_lossy(&out.stdout).trim().parse().map_err(|_| format!("{} is not a sound file", path.display()))
}

fn speak_now(cache: &Path, lines: &[voice::Line]) -> Result<Vec<Speech>, String> {
    voice::make(cache, lines)?.into_iter().map(|(wav, json)| read(&json, wav)).collect()
}

fn later(path: &Path) -> Option<f64> {
    let o = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-select_streams", "a:0", "-show_entries", "stream=start_time:format=start_time", "-of", "json"]).arg(path).output().ok()?;
    let v: Value = serde_json::from_slice(&o.stdout).ok()?;
    let at = |v: &Value| v["start_time"].as_str()?.parse::<f64>().ok();
    Some(at(&v["streams"][0])? - at(&v["format"])?).filter(|d| *d > 0.02)
}

pub fn hear(sound: &Path, json: &Path, tools: &Path, model: Option<&str>) -> Result<Speech, String> {
    if !json.exists() {
        if let Some(m) = voice::deaf() {
            return Err(format!("the words in {} could not be heard: {m}", sound.display()));
        }
        let what = format!("Listening to {}", sound.display());
        eprintln!("{what}");
        crate::beat::now(what);
        let late = later(sound).map(|_| json.with_extension("wav"));
        if let Some(wav) = &late {
            let _ = json.parent().map(fs::create_dir_all);
            let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-ss", "0", "-i"]).arg(sound).args(["-vn", "-af", "aresample=async=1:first_pts=0", "-ac", "1", "-ar", "16000"]).arg(wav).status().map_err(|_| "ffmpeg was not found")?;
            if !made.success() {
                return Err(format!("the sound of {} can't be read", sound.display()));
            }
        }
        let heard = voice::listen(json!({"sound": late.as_deref().unwrap_or(sound), "json": json, "model": model, "media": MEDIA}), tools);
        if let Some(wav) = &late {
            let _ = fs::remove_file(wav);
        }
        heard.map_err(|m| format!("the words in {} could not be heard: {m}", sound.display()))?;
    }
    read(json, sound.to_path_buf())
}

fn heard_at(cache: &Path, file: &Path) -> Result<PathBuf, String> {
    Ok(cache.join("voice").join(format!("heard-{:016x}.json", hash(&fs::read(file).map_err(|e| e.to_string())?))))
}

fn heard_now(dir: &Path, cache: &Path, src: &str) -> Result<Speech, String> {
    let file = inside(dir, src).map_err(|m| format!("the recording {m}"))?;
    measure(&file)?;
    hear(&file, &heard_at(cache, &file)?, &cache.join("voice"), None)
}

fn words_now(dir: &Path, file: &str) -> Result<Speech, String> {
    read(&inside(dir, file).map_err(|m| format!("the word list {m}"))?, PathBuf::new())
}

pub fn as_written(words: &mut [(String, f64, f64)], text: &str) {
    let mut at = 0;
    let script: Vec<&str> = text.split_whitespace().collect();
    for w in words {
        let key = plain(&w.0).concat();
        if let Some(i) = (at..script.len().min(at + 4)).find(|i| !key.is_empty() && plain(script[*i]).concat() == key) {
            (w.0, at) = (script[i].to_string(), i + 1);
        }
    }
}

pub fn corrected(words: Vec<(String, f64, f64)>, pairs: &[(String, String)]) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = vec![];
    let mut i = 0;
    'all: while i < words.len() {
        for (wrong, right) in pairs {
            let want = plain(wrong).concat();
            let mut got = String::new();
            for j in i..words.len() {
                got += &plain(&words[j].0).concat();
                if got.len() >= want.len() {
                    if got == want && !want.is_empty() {
                        let tail: String = words[j].0.chars().rev().take_while(|c| ".,!?;:".contains(*c)).collect();
                        out.push((format!("{right}{}", tail.chars().rev().collect::<String>()), words[i].1, words[j].2));
                        i = j + 1;
                        continue 'all;
                    }
                    break;
                }
            }
        }
        out.push(words[i].clone());
        i += 1;
    }
    out
}

pub fn plain(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()).filter(|w| !w.is_empty()).collect()
}

pub fn find(words: &[(String, f64, f64)], phrase: &str) -> Option<f64> {
    span(words, phrase).map(|s| s.0)
}

pub fn span(words: &[(String, f64, f64)], phrase: &str) -> Option<(f64, f64)> {
    let want = plain(phrase).concat();
    let said: Vec<(String, f64, f64)> = words.iter().map(|w| (plain(&w.0).concat(), w.1, w.2)).filter(|w| !w.0.is_empty()).collect();
    if want.is_empty() {
        return None;
    }
    (0..said.len()).find_map(|i| {
        let mut got = String::new();
        for w in &said[i..] {
            got += &w.0;
            if got.len() >= want.len() {
                return (got == want).then_some((said[i].1, w.2));
            }
        }
        None
    })
}

struct Stream(std::process::Child, std::process::ChildStdout);

impl Stream {
    fn open(path: &Path, skip: f64, sides: bool) -> Result<Stream, String> {
        let mut run = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", MEDIA, "-ss", &skip.to_string(), "-i"]).arg(path).args(["-vn", "-af", &format!("aresample=async=1:first_pts=0{}", if sides { "" } else { ",pan=stereo|c0=c0|c1=c0" })]).args(sides.then_some(["-ac", "2"]).into_iter().flatten()).args(["-f", "f32le", "-ar", "48000", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "ffmpeg was not found")?;
        let out = run.stdout.take().ok_or("ffmpeg did not start")?;
        Ok(Stream(run, out))
    }

    fn next(&mut self, n: usize) -> Vec<[f32; 2]> {
        let mut raw = Vec::with_capacity(n * 8);
        let _ = (&mut self.1).take(n as u64 * 8).read_to_end(&mut raw);
        raw.as_chunks::<8>().0.iter().map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]).collect()
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}


pub fn some(path: &Path, most: f64) -> Result<Vec<[f32; 2]>, String> {
    let got = Stream::open(path, 0.0, true)?.next((RATE * most) as usize);
    if got.is_empty() { Err(format!("{} has no sound that can be read", path.display())) } else { Ok(got) }
}

pub struct Reel {
    path: PathBuf,
    one: bool,
    whole: Option<Vec<[f32; 2]>>,
}

impl Reel {
    pub fn new(path: &Path, one: bool) -> Reel {
        Reel { path: path.to_path_buf(), one, whole: None }
    }

    pub fn play(&mut self, mut give: impl FnMut(&[[f32; 2]])) -> Result<(), String> {
        if let Some(w) = &self.whole {
            w.chunks(TURN).for_each(give);
            return Ok(());
        }
        let mut run = Stream::open(&self.path, 0.0, !self.one)?;
        let (mut held, mut len) = (vec![], 0);
        loop {
            let got = run.next(TURN);
            if got.is_empty() {
                break;
            }
            give(&got);
            len += got.len();
            if len <= SHORT {
                held.extend(got);
            } else {
                held = vec![];
            }
        }
        if len == 0 {
            return Err(format!("{} has no sound that can be read", self.path.display()));
        }
        self.whole = (len <= SHORT).then_some(held);
        Ok(())
    }
}

pub struct Flat {
    run: [usize; 2],
    last: Option<[f32; 2]>,
    lost: usize,
    count: usize,
}

impl Flat {
    pub fn new() -> Flat {
        Flat { run: [1; 2], last: None, lost: 0, count: 0 }
    }

    pub fn feed(&mut self, data: &[[f32; 2]]) {
        for s in data {
            if let Some(l) = self.last {
                for side in 0..2 {
                    let one = l[0] == l[1] && (l[0].abs() - 0.7071).abs() < 0.003;
                    let same = (l[side].abs() > 0.97 || one) && (l[side] - s[side]).abs() < 1e-4;
                    self.run[side] = if same { self.run[side] + 1 } else { 1 };
                    self.lost += match self.run[side] {
                        4 => 4,
                        r if r > 4 => 1,
                        _ => 0,
                    };
                }
            }
            self.last = Some(*s);
        }
        self.count += data.len();
    }

    pub fn share(&self) -> f64 {
        self.lost as f64 / (self.count * 2).max(1) as f64
    }
}

struct Long {
    path: PathBuf,
    skip: f64,
    gain: f32,
    open: Option<Stream>,
    from: usize,
    held: Vec<[f32; 2]>,
}

struct Data {
    len: usize,
    flat: f64,
    whole: Vec<[f32; 2]>,
    long: Option<Long>,
    paced: Option<Box<Paced>>,
}

struct Paced {
    of: Data,
    turn: Option<usize>,
    run: crate::ramp::Paced,
    from: usize,
    held: Vec<[f32; 2]>,
}

impl Paced {
    fn at(&mut self, k: usize) -> Option<[f32; 2]> {
        if k < self.from {
            self.rest();
        }
        while k >= self.from + self.held.len() {
            self.from += self.held.len();
            let (of, turn) = (&mut self.of, self.turn);
            self.held = self.run.next(&mut |k| of.at(turn.map_or(k, |t| k % t)).unwrap_or([0.0; 2]));
            if self.held.is_empty() {
                return None;
            }
        }
        self.held.get(k - self.from).copied()
    }

    fn rest(&mut self) {
        self.of.rest();
        self.run.rest();
        (self.from, self.held) = (0, vec![]);
    }
}

const SHORT: usize = 20 * 48000;
const TURN: usize = 2400 * 20;

impl Data {
    fn made(whole: Vec<[f32; 2]>) -> Data {
        Data { len: whole.len(), flat: 0.0, whole, long: None, paced: None }
    }

    fn file(path: &Path, skip: f64, target: f64) -> Result<Data, String> {
        let mut run = Stream::open(path, skip, true)?;
        let (mut whole, mut parts, mut len, mut flat) = (vec![], vec![], 0, Flat::new());
        loop {
            let got = run.next(TURN);
            if got.is_empty() {
                break;
            }
            len += got.len();
            flat.feed(&got);
            parts.extend(loud_parts(&got));
            if len <= SHORT {
                whole.extend(got);
            } else {
                whole = vec![];
            }
        }
        if len == 0 {
            return Err(format!("{} has no sound that can be read", path.display()));
        }
        let gain = gain(parts, target).unwrap_or(1.0);
        whole.iter_mut().flatten().for_each(|s| *s *= gain);
        let long = (len > SHORT).then(|| Long { path: path.to_path_buf(), skip, gain, open: None, from: 0, held: vec![] });
        Ok(Data { len, flat: flat.share(), whole, long, paced: None })
    }

    fn paced(self, c: &Cue, long: usize) -> Data {
        let Some(ramp) = &c.pace else { return self };
        let turn = c.repeat.then(|| c.round.map_or(self.len, |r| (r * RATE).round() as usize).max(1));
        let flat = self.flat;
        let mut paced = Paced { of: self, turn, run: crate::ramp::Paced::new(ramp, long), from: 0, held: vec![] };
        if long <= SHORT {
            return Data { flat, ..Data::made((0..long).map_while(|k| paced.at(k)).collect()) };
        }
        Data { len: long, flat, whole: vec![], long: None, paced: Some(Box::new(paced)) }
    }

    fn rest(&mut self) {
        if let Some(l) = &mut self.long {
            (l.open, l.from, l.held) = (None, 0, vec![]);
        }
        if let Some(p) = &mut self.paced {
            p.rest();
        }
    }

    fn weight(&self) -> usize {
        self.whole.len() + self.paced.as_ref().map_or(0, |p| p.of.whole.len())
    }

    fn at(&mut self, k: usize) -> Option<[f32; 2]> {
        if let Some(p) = &mut self.paced {
            return p.at(k);
        }
        let Some(l) = &mut self.long else { return self.whole.get(k).copied() };
        while k < self.len && !(l.from..l.from + l.held.len()).contains(&k) {
            if l.open.is_none() || k < l.from {
                (l.open, l.from, l.held) = (Some(Stream::open(&l.path, l.skip, true).ok()?), 0, vec![]);
            }
            l.from += l.held.len();
            l.held = l.open.as_mut()?.next(TURN);
            if l.held.is_empty() {
                return None;
            }
            l.held.iter_mut().flatten().for_each(|s| *s *= l.gain);
        }
        l.held.get(k - l.from).copied()
    }
}

pub fn both(v: &str, volume: Option<&str>) -> (String, Option<String>) {
    let Some(g) = volume else { return (v.into(), None) };
    match g.trim().parse::<f64>() {
        Ok(g) if (0.0..=4.0).contains(&g) => {
            let own = v.trim().rsplit_once(char::is_whitespace).filter(|x| x.1.parse::<f64>().is_ok());
            match own {
                Some((words, n)) if n.parse() != Ok(g) => (v.into(), Some(format!("sound=\"{v}\" says {n} and volume=\"{g}\" says something else; {n} is used. Write: sound=\"{words}\" volume=\"{g}\""))),
                Some(_) => (v.into(), None),
                None => (format!("{} {g}", v.trim()), None),
            }
        }
        _ => (v.into(), Some(format!("volume=\"{g}\" is not a number from 0 to 4, so 0.5 is used. Write: sound=\"{}\" volume=\"0.5\"", v.trim()))),
    }
}

pub fn asked(v: &str) -> (String, f64) {
    let v = v.trim();
    let first = v.split_whitespace().next().unwrap_or("");
    if EFFECTS.contains(&first) || !v.contains(char::is_whitespace) {
        let rest = v[first.len()..].trim();
        if rest.is_empty() || rest.parse::<f64>().is_ok() || !EFFECTS.contains(&first) {
            return (first.into(), rest.parse().unwrap_or(0.5));
        }
    }
    match v.rsplit_once(char::is_whitespace) {
        Some((words, g)) if g.parse::<f64>().is_ok_and(|g| (0.0..=4.0).contains(&g)) => (words.trim().into(), g.parse().unwrap_or(0.5)),
        _ => (v.into(), 0.5),
    }
}

pub fn made(r: crate::matter::Recipe, start: f64, volume: f64) -> Cue {
    let long = if crate::matter::bed(r.act) { r.long.unwrap_or(crate::matter::usual(&r)) } else { 60.0 };
    Cue { source: Source::Made(Box::new(r)), start, end: start + long, skip: 0.0, volume, fade: (0.0, 0.0), speech: false, repeat: false, round: None, cuts: vec![], pace: None, under: None, from: Written::default() }
}

pub const EASE: f64 = 0.25;

pub fn ease(cues: &mut [Cue], long: f64) {
    for c in cues.iter_mut().filter(|c| matches!(c.source, Source::Made(_)) && c.fade.1 > 0.0) {
        c.fade.1 = if c.end < long { 0.0 } else { EASE.min((long - c.start) * 0.5).max(0.0) };
    }
}

pub fn tune(cues: &mut [Cue], cache: &Path) {
    use crate::matter::Act;
    let tonal = |c: &Cue| matches!(&c.source, Source::Made(r) if matches!(r.act, Act::Ui | Act::Chime | Act::Rise));
    let song = cues.iter().filter(|c| !c.speech && (c.repeat || c.end - c.start > 4.0)).find_map(|c| if let Source::File(p, tag) = &c.source { Some((p.clone(), *tag, c.skip)) } else { None });
    let key = song.filter(|_| cues.iter().any(tonal)).and_then(|(p, tag, skip)| {
        known(
            || {
                let kept = cache.join(format!("key-{tag:016x}-{skip}-{:016x}.txt", crate::memo::seal()));
                let old = fs::read_to_string(&kept).ok().and_then(|t| Some((t.split(' ').next()?.parse().ok()?, t.ends_with("minor"))));
                if let Some(k) = old {
                    return Ok(k);
                }
                let found: (f64, bool) = crate::foley::key(&Stream::open(&p, skip, true)?.next(RATE as usize * 60));
                let _ = fs::create_dir_all(cache).and_then(|_| fs::write(&kept, format!("{} {}", found.0, if found.1 { "minor" } else { "major" })));
                Ok(found)
            },
            |k| json!([k.0, k.1]),
            |v| Some((v[0].as_f64()?, v[1].as_bool()?)),
        ).ok()
    });
    let voice = cues.iter().find_map(|c| if let Source::Made(r) = &c.source { r.voice.filter(|_| r.act == Act::Ui) } else { None });
    let mut seen: Vec<String> = vec![];
    for c in cues.iter_mut() {
        let start = c.start;
        let Source::Made(r) = &mut c.source else { continue };
        let name = r.title();
        let times = seen.iter().filter(|s| **s == name).count() as u64;
        r.seed = r.made as u64 ^ hash(name.as_bytes()) ^ (times + 1).wrapping_mul(0x9e37_79b9) ^ ((start * 1000.0) as u64).wrapping_mul(0x1000_0001);
        if let Some(t) = &mut r.tread {
            t.tone = r.made as u64 ^ hash(name.as_bytes());
            r.seed = t.tone ^ (2 * t.nth as u64 + t.left as u64 + 1).wrapping_mul(0x9e37_79b9);
        }
        seen.push(name);
        if let Some((root, minor)) = key.filter(|_| r.pitch != 1.0) {
            (r.root, r.minor) = (root, minor || r.minor);
        }
        if r.act == Act::Ui {
            r.voice = r.voice.or(voice);
        }
    }
}

struct Noise(u32, f64);

impl Noise {
    fn next(&mut self, cut: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        let white = self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0;
        self.1 += (white - self.1) * (1.0 - (-TAU * cut / RATE).exp());
        self.1
    }
}

type Struck = (&'static str, &'static [(f64, f64, f64)], (f64, f64, f64));

const STRUCK: [Struck; 12] = [
    ("wood", &[(240.0, 0.8, 0.05), (610.0, 0.5, 0.035), (1080.0, 0.25, 0.02)], (2500.0, 0.5, 0.012)),
    ("metal", &[(620.0, 0.4, 0.5), (1470.0, 0.32, 0.38), (2590.0, 0.22, 0.28), (4010.0, 0.12, 0.2), (5800.0, 0.06, 0.12)], (6000.0, 0.3, 0.006)),
    ("stone", &[(330.0, 0.5, 0.03), (890.0, 0.45, 0.02), (1900.0, 0.25, 0.012)], (3500.0, 0.7, 0.02)),
    ("glass", &[(1900.0, 0.4, 0.22), (3350.0, 0.3, 0.16), (5200.0, 0.18, 0.1), (7600.0, 0.08, 0.07)], (7000.0, 0.2, 0.004)),
    ("ceramic", &[(1150.0, 0.55, 0.09), (2480.0, 0.35, 0.06), (4200.0, 0.18, 0.04)], (5000.0, 0.4, 0.008)),
    ("plastic", &[(420.0, 0.6, 0.03), (980.0, 0.45, 0.022), (1800.0, 0.2, 0.015)], (3000.0, 0.5, 0.01)),
    ("rubber", &[(95.0, 0.9, 0.07), (190.0, 0.35, 0.04), (520.0, 0.12, 0.02)], (700.0, 0.5, 0.015)),
    ("paper", &[(150.0, 0.5, 0.03), (320.0, 0.3, 0.02)], (1800.0, 0.9, 0.035)),
    ("cloth", &[(80.0, 0.7, 0.05)], (500.0, 1.0, 0.05)),
    ("food", &[(110.0, 0.7, 0.04)], (900.0, 0.8, 0.03)),
    ("leather", &[(130.0, 0.8, 0.055), (300.0, 0.35, 0.035)], (1400.0, 0.5, 0.012)),
    ("air", &[(170.0, 0.7, 0.06), (340.0, 0.3, 0.04)], (1200.0, 0.3, 0.02)),
];

pub fn struck(name: &str) -> bool {
    let mut p = name.split_whitespace();
    let first = p.next();
    STRUCK.iter().any(|s| Some(s.0) == first) && p.all(|w| w.parse::<f64>().is_ok())
}

fn strike(name: &str) -> Option<Vec<[f32; 2]>> {
    let mut p = name.split(' ');
    let first = p.next()?;
    let (_, tones, noise) = STRUCK.iter().find(|s| s.0 == first)?;
    let pitch: f64 = p.next().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let force: f64 = p.next().and_then(|v| v.parse().ok()).unwrap_or(0.6);
    let long = tones.iter().map(|t| t.2).fold(noise.2, f64::max) * 7.0 / pitch.sqrt();
    let n = (long * RATE) as usize;
    let mut hiss = Noise(0x2545_f491, 0.0);
    Some((0..n).map(|i| {
        let t = i as f64 / RATE;
        let on = 1.0 - (-t * (1200.0 + 2400.0 * force)).exp();
        let ring: f64 = tones.iter().enumerate().map(|(k, (f, g, d))| {
            let bright = force.powf(k as f64 * 0.45);
            (TAU * f * pitch * t).sin() * g * bright * (-t * pitch.sqrt() / d).exp()
        }).sum();
        let v = (ring + hiss.next(noise.0 * (0.5 + force)) * noise.1 * (-t / noise.2).exp()) * on * ((1.0 - i as f64 / n as f64) * 12.0).min(1.0) * 0.8;
        [v as f32, v as f32]
    }).collect())
}

fn effect(name: &str) -> Vec<[f32; 2]> {
    if let Some(v) = strike(name) {
        return v;
    }
    let len = match name {
        "whoosh" => 0.6,
        "swell" => 1.2,
        "hit" => 0.9,
        "ding" => 1.4,
        _ => 0.25,
    };
    let n = (len * RATE) as usize;
    let (mut a, mut b) = (Noise(0x9e37_79b9, 0.0), Noise(0x1234_5678, 0.0));
    let mut turn = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE;
            let x = t / len;
            let decay = |k: f64| (1.0 - (-t * 900.0).exp()) * (-t / k).exp();
            let (l, r) = match name {
                "pop" => {
                    turn += TAU * (210.0 + 420.0 * (-t * 30.0).exp()) / RATE;
                    let v = turn.sin() * decay(0.045) * 0.7;
                    (v, v)
                }
                "tick" => {
                    let v = ((TAU * 1900.0 * t).sin() * 0.6 + (TAU * 3300.0 * t).sin() * 0.25) * decay(0.012) * 0.45;
                    (v, v)
                }
                "click" => {
                    let v = (a.next(5200.0) * 1.1 + (TAU * 900.0 * t).sin() * 0.3) * decay(0.007) * 0.8;
                    (v, v)
                }
                "whoosh" => {
                    let e = (std::f64::consts::PI * x.powf(0.75)).sin().powi(2);
                    let cut = 350.0 + 2600.0 * e;
                    (a.next(cut) * e * (1.3 - x) * 1.1, b.next(cut) * e * (0.3 + x) * 1.1)
                }
                "swell" => {
                    let e = x.powi(2) * (1.0 - ((x - 0.94) / 0.06).clamp(0.0, 1.0));
                    let cut = 300.0 + 4200.0 * x * x;
                    (a.next(cut) * e, b.next(cut) * e)
                }
                "hit" => {
                    turn += TAU * (48.0 + 90.0 * (-t * 22.0).exp()) / RATE;
                    let v = turn.sin() * decay(0.22) * 0.8 + a.next(1800.0) * decay(0.03) * 0.4;
                    (v, v)
                }
                _ => {
                    let v = [(1.0, 0.42, 0.5), (2.0, 0.2, 0.3), (3.01, 0.1, 0.16), (5.4, 0.05, 0.07)].iter().map(|(m, g, d)| (TAU * 880.0 * m * t).sin() * g * decay(*d)).sum::<f64>();
                    (v * 0.8, v * 0.8)
                }
            };
            let tail = ((1.0 - x) * 12.0).min(1.0);
            [(l * tail) as f32, (r * tail) as f32]
        })
        .collect()
}

fn speech_curve(cues: &[Cue], n: usize) -> Vec<f32> {
    let step = (RATE / 100.0) as usize;
    let on: Vec<bool> = (0..=n / step).map(|i| i as f64 / 100.0).map(|t| cues.iter().any(|c| c.speech && t > c.start - 0.25 && t < c.end + 0.15)).collect();
    let mut v: f32 = 0.0;
    on.iter()
        .map(|&o| {
            v += (o as u8 as f32 - v) * if o { 0.12 } else { 0.035 };
            v
        })
        .collect()
}

fn loud_parts(data: &[[f32; 2]]) -> impl Iterator<Item = f64> + '_ {
    data.chunks(2400).map(|c| c.iter().map(|s| (s[0] as f64).powi(2).max((s[1] as f64).powi(2))).sum::<f64>() / c.len() as f64)
}

fn gain(parts: Vec<f64>, target: f64) -> Option<f32> {
    let top = parts.iter().copied().fold(0.0, f64::max);
    let live: Vec<f64> = parts.into_iter().filter(|p| *p > top * 0.003).collect();
    let rms = (live.iter().sum::<f64>() / live.len().max(1) as f64).sqrt();
    (rms > 1e-5).then(|| (10f64.powf(target / 20.0) / rms).min(30.0) as f32)
}

pub struct Weigher {
    sides: usize,
    kept: [[[f64; 2]; 2]; 2],
    sum: f64,
    count: usize,
    out: Vec<f32>,
}

impl Weigher {
    pub fn new(mono: bool) -> Weigher {
        Weigher { sides: if mono { 1 } else { 2 }, kept: [[[0.0; 2]; 2]; 2], sum: 0.0, count: 0, out: vec![] }
    }

    pub fn feed(&mut self, data: &[[f32; 2]]) {
        let shelf = ([1.53512485958697, -2.69169618940638, 1.19839281085285], [-1.69065929318241, 0.73248077421585]);
        let pass = ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]);
        for s in data {
            for (side, kept) in self.kept.iter_mut().enumerate().take(self.sides) {
                let mut x = s[side] as f64;
                for ((b, a), z) in [&shelf, &pass].into_iter().zip(kept) {
                    let y = b[0] * x + z[0];
                    z[0] = b[1] * x - a[0] * y + z[1];
                    z[1] = b[2] * x - a[1] * y;
                    x = y;
                }
                self.sum += x * x;
            }
            self.count += 1;
            if self.count == BLOCK {
                self.out.push((self.sum / BLOCK as f64) as f32);
                (self.sum, self.count) = (0.0, 0);
            }
        }
    }

    pub fn done(mut self) -> Vec<f32> {
        if self.count > 0 {
            self.out.push((self.sum / self.count as f64) as f32);
        }
        self.out
    }
}

pub struct Piece {
    pub cue: usize,
    pub at: usize,
    pub data: Vec<[f32; 2]>,
}

pub struct Deck<'a> {
    cues: &'a [Cue],
    seconds: f64,
    talk: Vec<f32>,
    open: Vec<Option<Data>>,
    voice: Option<f64>,
    low: Vec<Option<f64>>,
    pub known: Vec<Option<(usize, f64)>>,
    most: usize,
    dips: Option<Vec<Dip>>,
    pub ends: (f64, f64),
}

#[derive(Clone, Debug)]
pub struct Dip {
    pub on: f64,
    pub off: f64,
    pub deep: f64,
    pub asks: Vec<(usize, f64)>,
}

impl Dip {
    pub fn at(&self, t: f64) -> f64 {
        let part = if t < self.on { (t - self.on) / DOWN + 1.0 } else if t > self.off { 1.0 - (t - self.off) / BACK } else { 1.0 };
        self.deep * (0.5 - 0.5 * (part.clamp(0.0, 1.0) * std::f64::consts::PI).cos())
    }
}

type Give<'a> = dyn FnMut(usize, usize, &[Piece]) -> Result<(), String> + 'a;

const SOFT: f64 = 0.005;
pub const UNDER: f64 = 14.0;
pub const DOWN: f64 = 0.15;
pub const BACK: f64 = 0.3;
pub const AHEAD: f64 = 6.0;
pub const DEEPEST: f64 = 12.0;
const HELD: f64 = 1.5;
const APART: f64 = 1.0;
const BLOCK: usize = 480;
pub const TAKE: usize = 480_000;

impl<'a> Deck<'a> {
    pub fn new(cues: &'a [Cue], seconds: f64, most: usize) -> Deck<'a> {
        Deck { cues, seconds, talk: speech_curve(cues, (seconds * RATE).round() as usize), open: cues.iter().map(|_| None).collect(), known: vec![None; cues.len()], voice: None, low: vec![None; cues.len()], most, dips: None, ends: (0.01, 0.05) }
    }

    fn lasts(&self, n: usize) -> bool {
        let c = &self.cues[n];
        match &c.source {
            _ if c.speech || c.from.over() => false,
            Source::File(..) => c.repeat || c.end.min(self.seconds) - c.start >= (self.seconds * 0.5).min(5.0),
            Source::Made(r) => crate::matter::bed(r.act),
            Source::Effect(_) => false,
        }
    }

    pub fn dips(&mut self) -> Result<Vec<Dip>, String> {
        if let Some(d) = &self.dips {
            return Ok(d.clone());
        }
        let ahead: Vec<usize> = (0..self.cues.len()).filter(|n| self.cues[*n].from.over() && !self.cues[*n].speech).collect();
        let back: Vec<usize> = (0..self.cues.len()).filter(|n| self.lasts(*n)).collect();
        let mut out: Vec<Dip> = vec![];
        if !ahead.is_empty() && !back.is_empty() {
            let near = |from: usize, to: usize| ahead.iter().any(|n| self.first(*n) < to as i64 && self.first(*n) + self.long(*n) > from as i64);
            let mut plain = Deck::new(self.cues, self.seconds, self.most);
            plain.dips = Some(vec![]);
            plain.talk.fill(0.0);
            let blocks = (self.seconds * RATE).round() as usize / BLOCK + 1;
            let mut under = vec![0f64; blocks];
            let mut own: Vec<Vec<f64>> = ahead.iter().map(|_| vec![0.0; blocks]).collect();
            plain.play(&|n, from, to| near(from, to) && (ahead.contains(&n) || back.contains(&n)), &mut |_, _, all| {
                for p in all {
                    let mut w = Weigher::new(false);
                    let mut data = vec![[0f32; 2]; p.at % BLOCK];
                    data.extend(&p.data);
                    w.feed(&data);
                    let into = match ahead.iter().position(|n| *n == p.cue) { Some(k) => &mut own[k], None => &mut under };
                    into[p.at / BLOCK..].iter_mut().zip(w.done()).for_each(|(o, e)| *o += e as f64);
                }
                Ok(())
            })?;
            let tops: Vec<f64> = own.iter().map(|e| e.iter().copied().fold(0.0, f64::max)).collect();
            let same = |a: usize, b: usize| { let (a, b) = (&self.cues[a].from, &self.cues[b].from); a.before == b.before && a.text == b.text };
            for (k, e) in own.iter().enumerate() {
                let loudest = (0..own.len()).filter(|j| same(ahead[*j], ahead[k])).map(|j| tops[j]).fold(0.0, f64::max);
                if tops[k] <= 1e-10 || tops[k] < loudest * 0.1 {
                    continue;
                }
                let heard = |b: &usize| e[*b] > tops[k] * 0.05;
                let Some(first) = (0..blocks).find(heard) else { continue };
                let most = first + (HELD * RATE) as usize / BLOCK;
                let live: Vec<usize> = (first..blocks.min(most)).filter(|b| e[*b] > tops[k] * 0.1).collect();
                let (a, b) = live.iter().fold((0.0, 0.0), |(a, b), i| (a + e[*i], b + under[*i]));
                let need = if b <= 1e-12 { 0.0 } else { AHEAD - 10.0 * (a / b).log10() };
                let deep = need.clamp(0.0, DEEPEST);
                let step = BLOCK as f64 / RATE;
                if deep > 0.5 {
                    out.push(Dip { on: first as f64 * step, off: (live[live.len() - 1] + 1) as f64 * step, deep, asks: vec![(ahead[k], need)] });
                }
            }
            out.sort_by(|a, b| a.on.total_cmp(&b.on));
            out.dedup_by(|b, a| {
                let one = b.on - a.off < APART;
                if one {
                    (a.off, a.deep) = (a.off.max(b.off), a.deep.max(b.deep));
                    a.asks.append(&mut b.asks);
                }
                one
            });
        }
        self.dips = Some(out.clone());
        Ok(out)
    }

    pub fn given(&self, n: usize, t: f64) -> f64 {
        let deep = self.dips.iter().flatten().find(|d| t > d.on - DOWN && t < d.off + BACK).map_or(0.0, |d| d.at(t));
        if deep <= 0.0 || !self.lasts(n) {
            return 1.0;
        }
        let talk = 1.0 + (self.low[n].unwrap_or(0.34) as f64 - 1.0) * self.talk.get((t * 100.0) as usize).copied().unwrap_or(0.0) as f64;
        (talk / talk.min(10f64.powf(-deep / 20.0))).powi(2)
    }

    pub fn first(&self, cue: usize) -> i64 {
        (self.cues[cue].start * RATE).round() as i64
    }

    pub fn long(&self, cue: usize) -> i64 {
        ((self.cues[cue].end.min(self.seconds) - self.cues[cue].start) * RATE).round() as i64
    }

    fn weight(&self, n: usize, data: &mut Data, during: bool) -> Vec<f32> {
        let c = &self.cues[n];
        let (first, long) = (self.first(n), self.long(n).max(0) as usize);
        let turn = c.round.map_or(data.len, |r| (r * RATE).round() as usize).max(1);
        let mut w = Weigher::new(false);
        let mut held = Vec::with_capacity(TURN);
        for i in 0..long {
            let k = match c.cuts.iter().rfind(|x| x[0] <= i as f64 / RATE + 1e-7) {
                Some([at, from, _]) => ((from + i as f64 / RATE - at).max(0.0) * RATE).round() as usize,
                None => if c.repeat && c.pace.is_none() { i % turn } else { i },
            };
            held.push(data.at(k).unwrap_or([0.0; 2]));
            if held.len() == TURN {
                w.feed(&held);
                held.clear();
            }
        }
        w.feed(&held);
        data.rest();
        let step = (RATE / 100.0) as usize;
        w.done().into_iter().enumerate().filter(|(k, _)| !during || self.talk.get(first.max(0) as usize / step + k).is_some_and(|t| *t > 0.5)).map(|x| x.1).collect()
    }

    fn lowered(&mut self, n: usize, data: &mut Data, under: f64) -> Result<f64, String> {
        if let Some(l) = self.low[n] {
            return Ok(l);
        }
        let voice = match self.voice {
            Some(v) => v,
            None => {
                let (mut sum, mut count) = (0.0, 0usize);
                for (i, c) in self.cues.iter().enumerate().filter(|(_, c)| c.speech) {
                    let Source::File(p, _) = &c.source else { continue };
                    let all = self.weight(i, &mut Data::file(p, c.skip, -18.0)?.paced(c, self.long(i).max(0) as usize), false);
                    let top = all.iter().copied().fold(0.0, f32::max);
                    for e in all.into_iter().filter(|e| *e > top * 0.03) {
                        sum += e as f64 * c.volume * c.volume;
                        count += 1;
                    }
                }
                let v = sum / count.max(1) as f64;
                self.voice = Some(v);
                v
            }
        };
        let song = self.weight(n, data, true);
        let mean = song.iter().map(|e| *e as f64).sum::<f64>() / song.len().max(1) as f64;
        let low = if voice > 0.0 && mean > 1e-10 { (10f64.powf(-under / 20.0) * (voice / mean).sqrt() / self.cues[n].volume.max(1e-6)).min(30.0) } else { 1.0 };
        self.low[n] = Some(low);
        Ok(low)
    }

    fn piece(&mut self, n: usize, from: usize, to: usize) -> Result<Option<Piece>, String> {
        let c = &self.cues[n];
        let (first, long) = (self.first(n), self.long(n));
        let song = matches!(c.source, Source::File(..)) && !c.speech || matches!(&c.source, Source::Made(r) if crate::matter::bed(r.act));
        let (a, b) = ((from as i64 - first).max(0), (to as i64 - first).min(long));
        if a >= b {
            return Ok(None);
        }
        if self.open[n].is_none() {
            let made = match &c.source {
                Source::File(p, _) => Data::file(p, c.skip, if c.speech { -18.0 } else { -16.0 })?.paced(c, long.max(0) as usize),
                Source::Effect(e) => Data::made(effect(e)),
                Source::Made(r) => Data::made(crate::foley::render(r)),
            };
            self.known[n] = Some((made.len, made.flat));
            self.open[n] = Some(made);
        }
        let low = match c.under.filter(|_| song) {
            Some(u) => {
                let Some(mut data) = self.open[n].take() else { return Ok(None) };
                let low = self.lowered(n, &mut data, u);
                self.open[n] = Some(data);
                low?
            }
            None => 0.34,
        };
        let dips = if self.lasts(n) { self.dips()? } else { vec![] };
        let turn = c.round.map_or(usize::MAX, |r| (r * RATE).round() as usize);
        let mut out = Vec::with_capacity((b - a) as usize);
        let Some(data) = &mut self.open[n] else { return Ok(None) };
        let turn = if turn == usize::MAX { data.len } else { turn.max(1) };
        let mut cut = 0;
        for i in a..b {
            let k = if c.repeat && c.pace.is_none() { i as usize % turn } else { i as usize };
            let (mut k, mut g) = (k, c.volume);
            if !c.cuts.is_empty() {
                let t = i as f64 / RATE;
                while c.cuts.get(cut + 1).is_some_and(|x| x[0] <= t + 1e-7) {
                    cut += 1;
                }
                let [at, from, size] = c.cuts[cut];
                k = ((from + t - at).max(0.0) * RATE).round() as usize;
                g *= ((t - at) / SOFT).min((at + size - t) / SOFT).clamp(0.0, 1.0);
            }
            let Some(s) = data.at(k).or_else(|| (c.round.is_some() || !c.cuts.is_empty()).then_some([0.0; 2])) else { break };
            let t = i as f64 / RATE;
            let left = (long - i) as f64 / RATE;
            if c.fade.0 > 0.0 {
                g *= (t / c.fade.0).min(1.0);
            }
            if c.fade.1 > 0.0 {
                g *= (left / c.fade.1).min(1.0);
            }
            if song {
                let talk = 1.0 + (low - 1.0) * self.talk[(first + i) as usize / (RATE / 100.0) as usize] as f64;
                let now = (first + i) as f64 / RATE;
                let deep = dips.iter().find(|d| now > d.on - DOWN && now < d.off + BACK).map_or(0.0, |d| d.at(now));
                g *= if deep > 0.0 { talk.min(10f64.powf(-deep / 20.0)) } else { talk };
            }
            out.push([s[0] * g as f32, s[1] * g as f32]);
        }
        if b == long {
            data.rest();
            if data.weight() > 0 && self.open.iter().flatten().map(Data::weight).sum::<usize>() > self.most {
                self.open[n] = None;
            }
        }
        Ok(Some(Piece { cue: n, at: (first + a) as usize, data: out }))
    }

    pub fn play(&mut self, pick: &dyn Fn(usize, usize, usize) -> bool, give: &mut Give) -> Result<(), String> {
        let n = (self.seconds * RATE).round() as usize;
        for from in (0..n).step_by(TAKE) {
            let to = (from + TAKE).min(n);
            let mut all = vec![];
            for c in 0..self.cues.len() {
                if pick(c, from, to) {
                    all.extend(self.piece(c, from, to)?);
                }
            }
            give(from, to, &all)?;
        }
        Ok(())
    }

    pub fn mixed(&mut self, give: &mut dyn FnMut(&[[f32; 2]]) -> Result<(), String>) -> Result<(), String> {
        self.play(&|_, _, _| true, &mut |from, to, all| {
            let mut out = vec![[0f32; 2]; to - from];
            for p in all {
                for (o, s) in out[p.at - from..].iter_mut().zip(&p.data) {
                    o[0] += s[0];
                    o[1] += s[1];
                }
            }
            give(&out)
        })
    }
}

pub fn mix(cues: &[Cue], seconds: f64, mut give: impl FnMut(&[[f32; 2]]) -> Result<(), String>) -> Result<(), String> {
    Deck::new(cues, seconds, 0).mixed(&mut give)
}

pub const OPEN: f64 = -1.0;
const RAMP: f64 = 0.004;
const LATE: usize = 96;

pub fn join(cues: &mut [Cue], long: f64) {
    cues.iter_mut().filter(|c| c.fade.1 < 0.0).for_each(|c| c.fade.1 = if c.end >= long - 0.02 { 0.0 } else { 1.0 });
}

#[derive(Clone, Copy, Debug)]
pub struct Seam {
    pub open: f64,
    pub close: f64,
    pub all: f64,
    pub jump: f64,
    pub most: f64,
}

impl Seam {
    pub fn ramp(&self) -> f64 {
        if self.jump <= self.most.max(1e-4) { 0.0 } else { RAMP }
    }
}

pub fn seam(cues: &[Cue], seconds: f64) -> Option<Seam> {
    let cues = &present(cues)[..];
    let key = hash(format!("seam|{}|{seconds}|{cues:?}", crate::memo::seal()).as_bytes());
    let found = crate::memo::numbers(key, || {
        let n = (seconds * RATE).round() as usize;
        let wide = ((0.5 * RATE) as usize).min(n / 2);
        let parts = [(0, wide), (n.saturating_sub(wide), n), (0, n)];
        let (mut at, mut sum) = (0, [(0.0f64, 0usize); 3]);
        let (mut first, mut last, mut most) = (None, [0.0f32; 2], 0.0f64);
        let gap = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) as f64;
        let done = mix(cues, seconds, |data| {
            for (s, (from, to)) in sum.iter_mut().zip(parts) {
                let (a, b) = (from.clamp(at, at + data.len()) - at, to.clamp(at, at + data.len()) - at);
                s.0 += data[a..b].iter().map(|v| (v[0] as f64).powi(2) + (v[1] as f64).powi(2)).sum::<f64>();
                s.1 += b - a;
            }
            for v in data {
                most = if first.is_some() { most.max(gap(last, *v)) } else { most };
                first.get_or_insert(*v);
                last = *v;
            }
            at += data.len();
            Ok(())
        });
        if done.is_err() {
            return vec![];
        }
        let mut out = sum.map(|s| (10.0 * (s.0 / s.1.max(1) as f64).max(1e-9).log10()).max(-90.0)).to_vec();
        out.extend([gap(last, first.unwrap_or_default()), most]);
        out
    });
    let [open, close, all, jump, most] = found.try_into().ok()?;
    Some(Seam { open, close, all, jump, most })
}

fn bands_now(cues: &[Cue], seconds: f64, cache: &Path) -> Result<Vec<[f32; 4]>, String> {
    let file = cache.join(format!("heard-{:016x}.bin", hash(format!("1|{}|{seconds}|{cues:?}", crate::memo::seal()).as_bytes())));
    if let Ok(b) = fs::read(&file) {
        return Ok(b.as_chunks::<16>().0.iter().map(|c| std::array::from_fn(|i| f32::from_le_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]))).collect());
    }
    let step = (RATE / 100.0) as usize;
    let pole = |hz: f64| (1.0 - (-std::f64::consts::TAU * hz / RATE).exp()) as f32;
    let (a, b) = (pole(160.0), pole(2200.0));
    let (mut low, mut wide) = (0f32, 0f32);
    let mut out: Vec<[f32; 4]> = vec![];
    mix(cues, seconds, |data| {
        out.extend(data.chunks(step).map(|part| {
            let mut sum = [0f32; 4];
            for s in part {
                let x = (s[0] + s[1]) / 2.0;
                low += a * (x - low);
                wide += b * (x - wide);
                for (k, v) in [x, low, wide - low, x - wide].into_iter().enumerate() {
                    sum[k] += v * v;
                }
            }
            sum.map(|v| (v / part.len().max(1) as f32).sqrt())
        }));
        Ok(())
    })?;
    for k in 0..4 {
        let mut sorted: Vec<f32> = out.iter().map(|s| s[k]).collect();
        sorted.sort_by(f32::total_cmp);
        let top = sorted.get(sorted.len() * 97 / 100).copied().unwrap_or(0.0).max(1e-5);
        let mut held = 0f32;
        for s in &mut out {
            let v = (s[k] / top).min(1.0);
            held = if v > held { held + (v - held) * 0.7 } else { held + (v - held) * 0.16 };
            s[k] = held;
        }
    }
    fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    fs::write(&file, out.iter().flat_map(|s| s.iter().flat_map(|v| v.to_le_bytes())).collect::<Vec<u8>>()).map_err(|e| e.to_string())?;
    Ok(out)
}

type Feed<'a> = dyn Fn(&mut dyn Write) -> Result<(), String> + Sync + 'a;

fn fed(run: &mut Command, feed: Option<&Feed>) -> Result<std::process::Output, String> {
    let Some(feed) = feed else { return run.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|_| "ffmpeg was not found".to_string()) };
    let mut run = run.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|_| "ffmpeg was not found")?;
    let pipe = run.stdin.take().ok_or("ffmpeg did not start")?;
    std::thread::scope(|s| {
        let work = s.spawn(move || {
            let mut pipe = std::io::BufWriter::with_capacity(1 << 16, pipe);
            feed(&mut pipe)
        });
        let out = run.wait_with_output().map_err(|e| e.to_string())?;
        work.join().map_err(|_| "the sound could not be mixed")??;
        Ok(out)
    })
}

pub const TOP: f64 = -1.0;

pub fn written(file: &Path) -> Result<(f64, f64), String> {
    loudness(&[], file, None)
}

fn loudness(format: &[&str], file: &Path, feed: Option<&Feed>) -> Result<(f64, f64), String> {
    let o = fed(Command::new("ffmpeg").arg("-hide_banner").args(format).arg("-i").arg(file).args(["-af", "loudnorm=print_format=json", "-f", "null", "-"]), feed)?;
    let text = String::from_utf8_lossy(&o.stderr).to_string();
    let part = text.rfind('{').zip(text.rfind('}')).map(|(a, b)| &text[a..=b]).ok_or("the loudness could not be measured")?;
    let v: serde_json::Value = serde_json::from_str(part).map_err(|e| e.to_string())?;
    let read = |k: &str| v[k].as_str().and_then(|s| s.parse().ok()).unwrap_or(f64::NEG_INFINITY);
    Ok((read("input_i"), read("input_tp")))
}

pub const CEILING: f64 = 0.80;
pub const LOSS: f64 = 3.0;
pub const FLOOR: f64 = -20.0;

pub fn spares(cues: &[Cue], loud: bool) -> bool {
    !loud && !cues.is_empty() && cues.iter().all(|c| !c.speech && !matches!(c.source, Source::File(..)))
}

pub fn raise(gain: f64, full: f64, loud: f64) -> Option<f64> {
    (loud < FLOOR - 0.1 && gain < full - 0.01).then(|| (gain + (FLOOR - loud).clamp(0.2, 4.0)).min(full))
}

pub fn place(cues: &[Cue], loud: bool, seconds: f64, circle: bool, cache: &Path) -> PathBuf {
    let key = match (spares(cues, loud), circle) {
        (true, false) => "5",
        (false, false) => "4",
        (true, true) => "5 circle",
        (false, true) => "4 circle",
    };
    cache.join(format!("sound-{:016x}.m4a", hash(format!("{key}|{}|{seconds}|{cues:?}", crate::memo::seal()).as_bytes())))
}

const HELD_ON_DISK: f64 = 600.0;

fn ready(out: &Path) -> bool {
    fs::File::options().append(true).open(out).and_then(|f| f.set_modified(std::time::SystemTime::now())).is_ok() || out.exists()
}

pub fn track(cues: &[Cue], loud: bool, seconds: f64, circle: bool, cache: &Path) -> Result<PathBuf, String> {
    let brought = place(cues, loud, seconds, circle, cache);
    crate::using::opened(cache, &brought);
    if ready(&brought) {
        return Ok(brought);
    }
    let here = present(cues);
    if here.len() < cues.len() && voice::fetches() {
        return Err("a voice of this film has no sound, so the film would be silent there".into());
    }
    let cues = &here[..];
    let out = place(cues, loud, seconds, circle, cache);
    crate::using::opened(cache, &out);
    if ready(&out) {
        return Ok(out);
    }
    crate::beat::now("mixing the sound");
    let deck = std::sync::Mutex::new(Deck::new(cues, seconds, 0));
    let feed = |to: &mut dyn Write| -> Result<(), String> {
        deck.lock().map_err(|_| "the sound could not be mixed")?.mixed(&mut |data| {
            let raw: Vec<u8> = data.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            to.write_all(&raw).map_err(|e| format!("the mixed sound could not be written: {e}"))
        })?;
        to.flush().map_err(|e| format!("the mixed sound could not be written: {e}"))
    };
    let file = out.with_extension(format!("{}.raw", std::process::id()));
    crate::guard::file(&file);
    let small = seconds <= HELD_ON_DISK;
    if small {
        let made = fs::File::create(&file).map_err(|e| e.to_string()).and_then(|f| feed(&mut std::io::BufWriter::new(f)));
        if made.is_err() {
            let _ = fs::remove_file(&file);
        }
        made?;
    }
    let (raw, pour): (&Path, Option<&Feed>) = if small { (&file, None) } else { (Path::new("-"), Some(&feed)) };
    let part = out.with_extension(format!("{}.part.m4a", std::process::id()));
    crate::guard::file(&part);
    let done = level_and_write(raw, pour, &part, seconds, spares(cues, loud), circle.then(|| seam(cues, seconds).map_or(RAMP, |s| s.ramp())));
    let _ = fs::remove_file(&file);
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done?;
    fs::rename(&part, &out).map_err(|e| e.to_string())?;
    Ok(out)
}

fn level_and_write(raw: &Path, pour: Option<&Feed>, part: &Path, seconds: f64, spares: bool, ramp: Option<f64>) -> Result<(), String> {
    let n = (seconds * RATE).round() as usize;
    let (room, whole) = if ramp.is_some() { (format!("apad=pad_len={},", LATE * 10), format!(",atrim=start_sample={LATE}:end_sample={},asetpts=PTS-STARTPTS", n + LATE)) } else { Default::default() };
    let ends = match ramp {
        None => format!(",afade=t=in:d=0.01,afade=t=out:st={:.3}:d=0.05", (seconds - 0.05).max(0.0)),
        Some(d) if d > 0.0 => format!(",afade=t=in:d={d},afade=t=out:st={:.4}:d={d}", (seconds - d).max(0.0)),
        Some(_) => String::new(),
    };
    let (first, high) = loudness(&["-f", "f32le", "-ac", "2", "-ar", "48000"], raw, pour)?;
    let mut gain = match first {
        l if l.is_finite() => (-14.0 - l).clamp(-30.0, 24.0),
        _ => 0.0,
    };
    let mut tries = 0;
    let mut write = |gain: f64, limit: f64| -> Result<(f64, f64), String> {
        tries += 1;
        crate::beat::now(format!("writing the sound at the right loudness, try {tries}"));
        let af = format!("{room}volume={gain:.2}dB,aresample=192000,alimiter=limit={limit:.4}:attack=2:release=60:level=disabled,aresample=48000{whole}{ends}");
        let made = fed(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", "48000", "-i"]).arg(raw).args(["-af", &af, "-c:a", "aac", "-b:a", "192k"]).arg(part), pour)?;
        if !made.status.success() {
            return Err("the sound could not be written".into());
        }
        written(part)
    };
    let mut limit = CEILING;
    for turn in 0..6 {
        let (loud, peak) = write(gain, limit)?;
        let miss = -14.0 - loud;
        let off = turn == 0 && miss.is_finite() && miss.abs() >= 0.3;
        let over = peak > TOP - 0.1;
        if !off && !over {
            break;
        }
        if off {
            gain += miss.clamp(-4.0, 4.0);
        }
        if over {
            limit = (limit * 10f64.powf(-(peak - TOP + 0.3) / 20.0)).max(0.0625);
        }
    }
    let (full, most) = (gain, 20.0 * CEILING.log10() + LOSS - high);
    if !spares || !high.is_finite() || full <= most {
        return Ok(());
    }
    (gain, limit) = (most, CEILING);
    for _ in 0..8 {
        let (loud, peak) = write(gain, limit)?;
        let more = raise(gain, full, loud);
        let over = peak > TOP - 0.1;
        if more.is_none() && !over {
            break;
        }
        gain = more.unwrap_or(gain);
        if over {
            limit = (limit * 10f64.powf(-(peak - TOP + 0.3) / 20.0)).max(0.0625);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_are_found_whatever_the_marks() {
        let w: Vec<_> = [("It's", 0.1), ("only", 0.4), ("nine", 0.7), ("dollars", 1.0), (",", 1.3), ("nine", 1.5)].iter().map(|(a, b)| (a.to_string(), *b, *b + 0.2)).collect();
        assert_eq!(find(&w, "Nine dollars!"), Some(0.7));
        assert_eq!(find(&w, "its only"), Some(0.1));
        assert_eq!(find(&w, "ten"), None);
    }

    fn wav(name: &str, tone: &[[i16; 2]]) -> PathBuf {
        let file = std::env::temp_dir().join(format!("postyframes-{}-{name}.wav", std::process::id()));
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
        [48000u32, 192000].iter().for_each(|v| wav.extend(v.to_le_bytes()));
        wav.extend([4, 0, 16, 0]);
        wav.extend(b"data");
        wav.extend((tone.len() as u32 * 4).to_le_bytes());
        tone.iter().flatten().for_each(|v| wav.extend(v.to_le_bytes()));
        let size = wav.len() as u32 - 8;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        fs::write(&file, wav).unwrap();
        file
    }

    fn over(name: &str, at: f64, volume: f64, word: bool) -> Cue {
        Cue { source: Source::Effect(name.into()), start: at, end: at + 2.0, from: Written { before: "Write: ".into(), text: format!("<sound name=\"{name}\" at=\"{at}s\"{}/>", tail(word)), gain: volume }, ..made(crate::matter::read("wind").unwrap().0, at, volume) }
    }

    #[test]
    fn music_steps_back_for_a_sound_that_asks_and_for_nothing_else() {
        let n = 12 * 48000;
        let tone: Vec<[i16; 2]> = (0..n).map(|i| [((i as f64 * 0.05).cos() * 9000.0) as i16, ((i as f64 * 0.05).sin() * 9000.0) as i16]).collect();
        let file = wav("steps", &tone);
        let song = Cue { source: Source::File(file.clone(), 1), start: 0.0, end: 12.0, skip: 0.0, volume: 0.5, fade: (0.0, 0.0), speech: false, repeat: false, round: None, cuts: vec![], pace: None, under: Some(14.0), from: Written::default() };
        let voice = |at: f64| Cue { start: at, end: at + 1.0, speech: true, under: None, volume: 1.0, ..song.clone() };
        let run = |more: Vec<Cue>| {
            let cues: Vec<Cue> = std::iter::once(song.clone()).chain(more).collect();
            let mut deck = Deck::new(&cues, 12.0, 0);
            let mut out: Vec<f64> = vec![];
            deck.play(&|c, _, _| c == 0, &mut |_, _, all| { out.extend(all.iter().flat_map(|p| &p.data).map(|s| (s[0] as f64).hypot(s[1] as f64))); Ok(()) }).unwrap();
            (deck.dips().unwrap(), out)
        };
        let (none, flat) = run(vec![over("tick", 5.0, 0.05, false)]);
        assert!(none.is_empty() && flat.iter().all(|v| (v / flat[0] - 1.0).abs() < 1e-3));
        let shape = |v: &[f64]| -> Vec<f64> { v.iter().map(|v| 20.0 * (v / flat[0]).log10()).collect() };
        let smooth = |v: &[f64]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        let (one, down) = run(vec![over("tick", 5.0, 0.05, true)]);
        let db = shape(&down);
        assert!(one.len() == 1 && (one[0].on - 5.0).abs() < 0.02 && one[0].deep == 12.0, "{one:?}");
        assert!((db[(5.01 * RATE) as usize] + 12.0).abs() < 0.05 && db[(4.84 * RATE) as usize].abs() < 0.01 && db[((one[0].off + 0.31) * RATE) as usize].abs() < 0.01);
        assert!(smooth(&db) < 0.01, "a step of {} dB", smooth(&db));
        let row = |gap: f64| run((0..4).map(|k| over("tick", 5.0 + gap * k as f64, 0.05, true)).collect());
        assert!(row(0.3).0.len() == 1 && row(1.3).0.len() == 4, "{:?} {:?}", row(0.3).0, row(1.3).0);
        let (four, held) = row(0.7);
        let db = shape(&held);
        assert!(four.len() == 1 && db[(5.02 * RATE) as usize..(7.1 * RATE) as usize].iter().all(|v| (v + 12.0).abs() < 0.05), "{four:?}");
        assert_eq!(run(vec![over("tick", 3.0, 0.05, true), over("tick", 6.0, 0.05, true)]).0.len(), 2);
        assert!(run(vec![over("hit", 5.0, 4.0, true)]).0.is_empty(), "what is loud enough needs nothing");
        let talk = shape(&run(vec![voice(5.0)]).1);
        let (dip, both) = run(vec![voice(5.0), over("tick", 5.5, 0.05, true)]);
        let both = shape(&both);
        for (i, v) in both.iter().enumerate() {
            let own = dip.iter().map(|d| if i as f64 / RATE > d.on - DOWN && (i as f64 / RATE) < d.off + BACK { d.at(i as f64 / RATE) } else { 0.0 }).fold(0.0, f64::max);
            assert!((v - talk[i].min(-own)).abs() < 0.02, "{} s: {v} beside voice {} and sound {own}", i as f64 / RATE, talk[i]);
        }
        let _ = fs::remove_file(&file);
    }

    #[test]
    fn the_word_is_read_only_where_it_is_written() {
        let has = |t: &str| Written { before: String::new(), text: t.into(), gain: 1.0 }.over();
        assert!(has("<sound name=\"hit\" over-music/>") && has("<sound over-music=\"\" name=\"hit\"/>") && has("sound=\"wood\" over-music") && has("over-music=\"yes\""));
        assert!(!has("<sound make=\"over-music hum\"/>") && !has("<sound over-music=\"no\" name=\"hit\"/>") && !has("<audio src=\"a over-music b.mp3\"/>"));
        let w = Written { before: "Write: ".into(), text: "<sound name=\"hit\"/>".into(), gain: 1.0 };
        assert_eq!(w.ahead(), "Write: <sound name=\"hit\" over-music/>");
        assert_eq!(Written { before: "On #a write: ".into(), text: "sound=\"wood\"".into(), gain: 1.0 }.ahead(), "On #a write: sound=\"wood\" over-music");
        assert_eq!(format!("{w:?}"), "");
    }

    #[test]
    fn a_long_sound_is_mixed_in_blocks_like_a_whole_one() {
        let n = 25 * 48000 + 777;
        let tone: Vec<[i16; 2]> = (0..n).map(|i| [((i as f64 * 0.03).sin() * 9000.0) as i16, ((i as f64 * 0.007).sin() * 5000.0) as i16]).collect();
        let file = wav("long", &tone);
        let cue = Cue { source: Source::File(file.clone(), 1), start: 1.5, end: 60.0, skip: 0.0, volume: 0.5, fade: (0.0, 0.0), speech: true, repeat: true, round: None, cuts: vec![], pace: None, under: None, from: Written::default() };
        let mut out = vec![];
        mix(&[cue], 61.0, |b| {
            out.extend_from_slice(b);
            Ok(())
        })
        .unwrap();
        let _ = fs::remove_file(&file);
        let whole: Vec<[f32; 2]> = tone.iter().map(|s| s.map(|v| v as f32 / 32768.0)).collect();
        let g = gain(loud_parts(&whole).collect(), -18.0).unwrap();
        assert_eq!(out.len(), 61 * 48000);
        for i in [0, 72000, 72001, 480000, 1_199_999, n + 72000, n + 72001, 2 * n + 72005, 2_879_999, 2_880_001] {
            let want = if (72000..2_880_000).contains(&i) { whole[(i - 72000) % n].map(|v| v * g * 0.5) } else { [0.0; 2] };
            assert!((0..2).all(|c| (out[i][c] - want[c]).abs() < 1e-5), "{i} {:?} {want:?}", out[i]);
        }
    }

    #[test]
    fn a_long_sound_with_a_changed_speed_is_not_held_whole() {
        let tone: Vec<[i16; 2]> = (0..48000).map(|i| [((i as f64 * 0.05).sin() * 9000.0) as i16; 2]).collect();
        let file = wav("paced", &tone);
        let cue = Cue { source: Source::File(file.clone(), 1), start: 0.5, end: 60.0, skip: 0.0, volume: 1.0, fade: (0.0, 0.0), speech: true, repeat: true, round: None, cuts: vec![], pace: Some(crate::ramp::Ramp::read("1 0s, 2 1s").unwrap()), under: None, from: Written::default() };
        let cues = [cue];
        let ((first, again), most) = crate::room::peak(|| {
            let mut deck = Deck::new(&cues, 61.0, 0);
            let mut turn = || {
                let (mut count, mut sum) = (0, 0u64);
                deck.play(&|_, _, _| true, &mut |_, _, all| {
                    for s in all.iter().flat_map(|p| &p.data) {
                        count += 1;
                        sum = sum.rotate_left(5) ^ s[0].to_bits() as u64 ^ (s[1].to_bits() as u64) << 32;
                    }
                    Ok(())
                })
                .unwrap();
                (count, sum)
            };
            (turn(), turn())
        });
        let _ = fs::remove_file(&file);
        assert!(first.0 == 59 * 48000 + 24000 && first == again, "{first:?} {again:?}");
        assert!(most < 10_000_000, "{most} bytes for a sound of {} bytes", first.0 * 8);
    }

    #[test]
    fn a_voice_that_is_not_here_leaves_the_seam_of_a_loop_known() {
        let tone: Vec<[i16; 2]> = (0..4 * 48000).map(|i| [((i as f64 * 0.05).sin() * 9000.0) as i16; 2]).collect();
        let file = wav("away", &tone);
        let song = Cue { source: Source::File(file.clone(), 1), end: 4.0, ..super::made(crate::matter::read("wood tap").unwrap().0, 0.0, 0.5) };
        let away = Cue { source: Source::File(PathBuf::new(), 0), start: 1.0, end: 2.0, speech: true, ..song.clone() };
        let alone = super::seam(&[song.clone()], 4.0);
        let both = super::seam(&[song, away], 4.0);
        std::fs::remove_file(&file).ok();
        assert!(alone.is_some());
        assert_eq!(format!("{both:?}"), format!("{alone:?}"));
    }

    #[test]
    fn effects_are_audible_and_never_clip() {
        for e in EFFECTS {
            let top = effect(e).iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
            assert!(top > 0.05 && top <= 1.0, "{e} {top}");
        }
    }
}
