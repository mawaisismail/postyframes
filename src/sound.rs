use crate::film::inside;
use crate::film::hash;
use serde_json::{Value, json};
use std::{
    f64::consts::TAU,
    fs,
    io::Write,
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
}

#[derive(Clone, Debug, Default)]
pub struct Speech {
    pub wav: PathBuf,
    pub words: Vec<(String, f64, f64)>,
    pub length: f64,
}

fn read(json: &Path, wav: PathBuf) -> Result<Speech, String> {
    let bad = || format!("{} is not a word list. It needs {{\"words\": [[\"word\", start, end]], \"length\": seconds}}", json.display());
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(json).map_err(|e| format!("can't read {}: {e}", json.display()))?).map_err(|_| bad())?;
    let words: Option<Vec<_>> = v["words"].as_array().ok_or_else(bad)?.iter().map(|w| Some((w[0].as_str()?.to_string(), w[1].as_f64()?, w[2].as_f64()?))).collect();
    let words = words.ok_or_else(bad)?;
    let length = v["length"].as_f64().unwrap_or_else(|| words.last().map_or(0.0, |w| w.2));
    Ok(Speech { wav, words, length })
}

pub fn list(json: &Path) -> Result<Vec<(String, f64, f64)>, String> {
    read(json, PathBuf::new()).map(|s| s.words)
}

thread_local! {
    pub static TOLD: std::cell::RefCell<Option<std::collections::VecDeque<Value>>> = const { std::cell::RefCell::new(None) };
    pub static KEPT: std::cell::RefCell<Vec<Value>> = const { std::cell::RefCell::new(Vec::new()) };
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
    json!({ "words": s.words, "length": s.length })
}

fn told(v: &Value) -> Option<Speech> {
    let words: Option<Vec<_>> = v["words"].as_array()?.iter().map(|w| Some((w[0].as_str()?.to_string(), w[1].as_f64()?, w[2].as_f64()?))).collect();
    Some(Speech { wav: PathBuf::new(), words: words?, length: v["length"].as_f64()? })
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

pub fn own(dir: &Path, src: &str, words: Option<&str>) -> Result<Speech, String> {
    known(|| own_now(dir, src, words), said, told)
}

pub fn speak(cache: &Path, jobs: &[(String, String, f64)]) -> Result<Vec<Speech>, String> {
    known(|| speak_now(cache, jobs), |x| json!(x.iter().map(said).collect::<Vec<_>>()), |v| v.as_array()?.iter().map(told).collect())
}

pub fn heard(dir: &Path, cache: &Path, src: &str) -> Result<Speech, String> {
    known(|| heard_now(dir, cache, src), said, told)
}

pub fn words(dir: &Path, file: &str) -> Result<Speech, String> {
    known(|| words_now(dir, file), said, told)
}

pub fn bands(cues: &[Cue], seconds: f64, cache: &Path) -> Result<Vec<[f32; 4]>, String> {
    known(
        || bands_now(cues, seconds, cache),
        |x| json!(x),
        |v| v.as_array()?.iter().map(|b| Some(std::array::from_fn(|i| b[i].as_f64().unwrap_or(0.0) as f32))).collect(),
    )
}

pub const MEDIA: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,wav,mp3,ogg,flac,aac,aiff";

fn own_now(dir: &Path, src: &str, words: Option<&str>) -> Result<Speech, String> {
    let wav = inside(dir, src).map_err(|m| format!("the recording {m}"))?;
    match words {
        Some(w) => read(&inside(dir, w).map_err(|m| format!("the word list {m}"))?, wav),
        None => Ok(Speech { length: measure(&wav)?, wav, words: vec![] }),
    }
}

fn measure(path: &Path) -> Result<f64, String> {
    let out = Command::new("ffprobe").args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", MEDIA, "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path).output().map_err(|_| "ffprobe was not found. It comes with ffmpeg")?;
    String::from_utf8_lossy(&out.stdout).trim().parse().map_err(|_| format!("{} is not a sound file", path.display()))
}

fn speak_now(cache: &Path, jobs: &[(String, String, f64)]) -> Result<Vec<Speech>, String> {
    let dir = cache.join("voice");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let files: Vec<(PathBuf, PathBuf)> = jobs
        .iter()
        .map(|(speaker, text, speed)| {
            let k = format!("{:016x}", hash(format!("1|{speaker}|{speed}|{text}").as_bytes()));
            (dir.join(format!("{k}.wav")), dir.join(format!("{k}.json")))
        })
        .collect();
    let mut speakers: Vec<&String> = jobs.iter().map(|j| &j.0).collect();
    speakers.sort();
    speakers.dedup();
    for s in speakers {
        let lines: Vec<_> = jobs.iter().zip(&files).filter(|(j, f)| j.0 == *s && !f.1.exists()).map(|(j, f)| serde_json::json!({"text": j.1, "speed": j.2, "wav": f.0, "json": f.1})).collect();
        if lines.is_empty() {
            continue;
        }
        eprintln!("Making the voice for {} line{}. The first time also downloads the voice", lines.len(), if lines.len() == 1 { "" } else { "s" });
        let tool = dir.join("voice.py");
        fs::write(&tool, include_str!("../tools/voice.py")).map_err(|e| e.to_string())?;
        let mut run = Command::new("uv").args(["run", "-q"]).arg(&tool).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|_| "the voice needs \"uv\" (astral.sh/uv). Or use your own recording: <voice src=\"me.wav\" words=\"me.json\">")?;
        let job = serde_json::json!({"speaker": s, "lines": lines}).to_string();
        run.stdin.take().ok_or("the voice did not start")?.write_all(job.as_bytes()).map_err(|e| e.to_string())?;
        let done = run.wait_with_output().map_err(|e| e.to_string())?;
        if !done.status.success() {
            let why = String::from_utf8_lossy(&done.stderr).to_string();
            let tail: Vec<&str> = why.trim().lines().rev().take(3).collect();
            return Err(format!("the voice \"{s}\" could not be made: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" ")));
        }
    }
    files.into_iter().map(|(wav, json)| read(&json, wav)).collect()
}

pub fn hear(sound: &Path, json: &Path, tools: &Path, model: Option<&str>) -> Result<Speech, String> {
    if !json.exists() {
        fs::create_dir_all(tools).map_err(|e| e.to_string())?;
        eprintln!("Listening to {}. The first time also downloads the speech model", sound.display());
        let tool = tools.join("hear.py");
        fs::write(&tool, include_str!("../tools/hear.py")).map_err(|e| e.to_string())?;
        let mut run = Command::new("uv").args(["run", "-q"]).arg(&tool).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|_| "hearing words needs \"uv\" (astral.sh/uv). Or give the words yourself: words=\"me.json\"")?;
        let job = serde_json::json!({"sound": sound, "json": json, "model": model, "media": MEDIA}).to_string();
        run.stdin.take().ok_or("listening did not start")?.write_all(job.as_bytes()).map_err(|e| e.to_string())?;
        let done = run.wait_with_output().map_err(|e| e.to_string())?;
        if !done.status.success() {
            let why = String::from_utf8_lossy(&done.stderr).to_string();
            return Err(format!("the words in {} could not be heard: {}", sound.display(), why.trim().lines().last().unwrap_or("")));
        }
    }
    read(json, sound.to_path_buf())
}

fn heard_now(dir: &Path, cache: &Path, src: &str) -> Result<Speech, String> {
    let file = inside(dir, src).map_err(|m| format!("the recording {m}"))?;
    measure(&file)?;
    let tag = hash(&fs::read(&file).map_err(|e| e.to_string())?);
    let home = cache.join("voice");
    hear(&file, &home.join(format!("heard-{tag:016x}.json")), &home, None)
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

fn plain(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()).filter(|w| !w.is_empty()).collect()
}

pub fn find(words: &[(String, f64, f64)], phrase: &str) -> Option<f64> {
    let want = plain(phrase).concat();
    let said: Vec<(String, f64)> = words.iter().map(|w| (plain(&w.0).concat(), w.1)).filter(|w| !w.0.is_empty()).collect();
    if want.is_empty() {
        return None;
    }
    (0..said.len()).find(|&i| {
        let mut got = String::new();
        for w in &said[i..] {
            got += &w.0;
            if got.len() >= want.len() {
                break;
            }
        }
        got == want
    }).map(|i| said[i].1)
}

fn decode(path: &Path, skip: f64) -> Result<Vec<[f32; 2]>, String> {
    unpack(path, skip, &["-ac", "2"])
}

pub fn decode_one(path: &Path) -> Result<Vec<[f32; 2]>, String> {
    unpack(path, 0.0, &["-af", "pan=stereo|c0=c0|c1=c0"])
}

pub fn decode_two(path: &Path) -> Result<Vec<[f32; 2]>, String> {
    decode(path, 0.0)
}

fn unpack(path: &Path, skip: f64, sides: &[&str]) -> Result<Vec<[f32; 2]>, String> {
    let out = Command::new("ffmpeg").args(["-v", "error", "-protocol_whitelist", "file,pipe", "-format_whitelist", MEDIA, "-ss", &skip.to_string(), "-i"]).arg(path).arg("-vn").args(sides).args(["-f", "f32le", "-ar", "48000", "-"]).output().map_err(|_| "ffmpeg was not found")?;
    if out.stdout.is_empty() {
        return Err(format!("{} has no sound that can be read", path.display()));
    }
    Ok(out.stdout.as_chunks::<8>().0.iter().map(|b| [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]).collect())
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

fn effect(name: &str) -> Vec<[f32; 2]> {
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

fn level(data: &mut [[f32; 2]], target: f64) {
    let parts: Vec<f64> = data.chunks(2400).map(|c| c.iter().map(|s| (s[0] as f64).powi(2).max((s[1] as f64).powi(2))).sum::<f64>() / c.len() as f64).collect();
    let top = parts.iter().copied().fold(0.0, f64::max);
    let live: Vec<f64> = parts.into_iter().filter(|p| *p > top * 0.003).collect();
    let rms = (live.iter().sum::<f64>() / live.len().max(1) as f64).sqrt();
    if rms > 1e-5 {
        let g = (10f64.powf(target / 20.0) / rms).min(30.0) as f32;
        data.iter_mut().flatten().for_each(|s| *s *= g);
    }
}

pub struct Layer {
    pub first: usize,
    pub data: Vec<[f32; 2]>,
    pub more: usize,
    pub flat: f64,
}

pub fn flattened(data: &[[f32; 2]]) -> f64 {
    let mut lost = 0;
    for side in 0..2 {
        let mut run = 1;
        for w in data.windows(2) {
            let same = w[0][side].abs() > 0.97 && (w[0][side] - w[1][side]).abs() < 1e-4;
            run = if same { run + 1 } else { 1 };
            lost += match run {
                4 => 4,
                r if r > 4 => 1,
                _ => 0,
            };
        }
    }
    lost as f64 / (data.len() * 2).max(1) as f64
}

pub fn talking(cues: &[Cue], seconds: f64) -> Vec<f32> {
    speech_curve(cues, (seconds * RATE).round() as usize)
}

pub fn layer(c: &Cue, seconds: f64, talk: &[f32]) -> Result<Layer, String> {
    let n = (seconds * RATE).round() as usize;
    let mut flat = 0.0;
    let data = match &c.source {
        Source::File(p, _) => {
            let mut d = decode(p, c.skip)?;
            flat = flattened(&d);
            level(&mut d, if c.speech { -18.0 } else { -16.0 });
            d
        }
        Source::Effect(e) => effect(e),
    };
    let first = (c.start * RATE).round() as i64;
    let long = ((c.end.min(seconds) - c.start) * RATE).round() as i64;
    let song = matches!(c.source, Source::File(..)) && !c.speech;
    let mut out = vec![];
    for i in 0..long.max(0) {
        let at = first + i;
        if at < 0 || at >= n as i64 {
            continue;
        }
        let k = if c.repeat { i as usize % data.len() } else { i as usize };
        let Some(s) = data.get(k) else { break };
        let t = i as f64 / RATE;
        let left = (long - i) as f64 / RATE;
        let mut g = c.volume;
        if c.fade.0 > 0.0 {
            g *= (t / c.fade.0).min(1.0);
        }
        if c.fade.1 > 0.0 {
            g *= (left / c.fade.1).min(1.0);
        }
        if song {
            g *= 1.0 - 0.66 * talk[at as usize / (RATE / 100.0) as usize] as f64;
        }
        out.push([s[0] * g as f32, s[1] * g as f32]);
    }
    let more = if c.repeat { usize::MAX } else { data.len().saturating_sub(long.max(0) as usize) };
    Ok(Layer { first: first.max(0) as usize, data: out, more, flat })
}

pub fn mix(cues: &[Cue], seconds: f64) -> Result<Vec<[f32; 2]>, String> {
    let mut out = vec![[0f32; 2]; (seconds * RATE).round() as usize];
    let talk = talking(cues, seconds);
    for c in cues {
        let l = layer(c, seconds, &talk)?;
        for (o, s) in out[l.first.min((seconds * RATE).round() as usize)..].iter_mut().zip(&l.data) {
            o[0] += s[0];
            o[1] += s[1];
        }
    }
    Ok(out)
}

fn bands_now(cues: &[Cue], seconds: f64, cache: &Path) -> Result<Vec<[f32; 4]>, String> {
    let file = cache.join(format!("heard-{:016x}.bin", hash(format!("1|{seconds}|{cues:?}").as_bytes())));
    if let Ok(b) = fs::read(&file) {
        return Ok(b.as_chunks::<16>().0.iter().map(|c| std::array::from_fn(|i| f32::from_le_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]))).collect());
    }
    let data = mix(cues, seconds)?;
    let step = (RATE / 100.0) as usize;
    let pole = |hz: f64| (1.0 - (-std::f64::consts::TAU * hz / RATE).exp()) as f32;
    let (a, b) = (pole(160.0), pole(2200.0));
    let (mut low, mut wide) = (0f32, 0f32);
    let mut out: Vec<[f32; 4]> = data
        .chunks(step)
        .map(|part| {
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
        })
        .collect();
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

fn loudness(format: &[&str], file: &Path) -> Result<f64, String> {
    let o = Command::new("ffmpeg").arg("-hide_banner").args(format).arg("-i").arg(file).args(["-af", "loudnorm=print_format=json", "-f", "null", "-"]).output().map_err(|_| "ffmpeg was not found")?;
    let text = String::from_utf8_lossy(&o.stderr).to_string();
    let part = text.rfind('{').zip(text.rfind('}')).map(|(a, b)| &text[a..=b]).ok_or("the loudness could not be measured")?;
    let v: serde_json::Value = serde_json::from_str(part).map_err(|e| e.to_string())?;
    Ok(v["input_i"].as_str().and_then(|s| s.parse().ok()).unwrap_or(f64::NEG_INFINITY))
}

pub fn track(cues: &[Cue], seconds: f64, cache: &Path) -> Result<PathBuf, String> {
    let out = cache.join(format!("sound-{:016x}.m4a", hash(format!("3|{seconds}|{cues:?}").as_bytes())));
    if out.exists() {
        return Ok(out);
    }
    let data = mix(cues, seconds)?;
    let raw = out.with_extension(format!("{}.raw", std::process::id()));
    fs::write(&raw, data.iter().flat_map(|s| [s[0].to_le_bytes(), s[1].to_le_bytes()].concat()).collect::<Vec<u8>>()).map_err(|e| e.to_string())?;
    let part = out.with_extension(format!("{}.part.m4a", std::process::id()));
    let mut gain = match loudness(&["-f", "f32le", "-ac", "2", "-ar", "48000"], &raw)? {
        l if l.is_finite() => (-14.0 - l).clamp(-30.0, 24.0),
        _ => 0.0,
    };
    let mut ok = true;
    for last in [false, true] {
        let af = format!("volume={gain:.2}dB,aresample=192000,alimiter=limit=0.80:attack=2:release=60:level=disabled,aresample=48000,afade=t=in:d=0.01,afade=t=out:st={:.3}:d=0.05", (seconds - 0.05).max(0.0));
        ok &= Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "f32le", "-ac", "2", "-ar", "48000", "-i"]).arg(&raw).args(["-af", &af, "-c:a", "aac", "-b:a", "192k"]).arg(&part).status().map_err(|e| e.to_string())?.success();
        if last || !ok {
            break;
        }
        let miss = -14.0 - loudness(&[], &part)?;
        if !miss.is_finite() || miss.abs() < 0.3 {
            break;
        }
        gain += miss.clamp(-4.0, 4.0);
    }
    let _ = fs::remove_file(&raw);
    if !ok {
        return Err("the sound could not be written".into());
    }
    fs::rename(&part, &out).map_err(|e| e.to_string())?;
    Ok(out)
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

    #[test]
    fn effects_are_audible_and_never_clip() {
        for e in EFFECTS {
            let top = effect(e).iter().flatten().fold(0f32, |a, b| a.max(b.abs()));
            assert!(top > 0.05 && top <= 1.0, "{e} {top}");
        }
    }
}
