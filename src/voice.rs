use crate::{
    sound,
    spoken::{doubt, spoken},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
};

pub struct Line {
    pub lang: String,
    pub speaker: String,
    pub text: String,
    pub speed: f64,
}

impl Line {
    pub fn words(&self) -> &str {
        if self.lang == "en" && !kokoro(self) { crate::spoken::ENGLISH } else { &self.lang }
    }
}

fn kokoro(l: &Line) -> bool {
    l.lang == "en" && !VOICES.iter().any(|v| v.name == l.speaker)
}

pub struct Voice {
    pub lang: &'static str,
    pub name: &'static str,
    who: &'static str,
    from: &'static str,
    licence: &'static str,
    credit: &'static str,
    sound: &'static [u8],
}

const MODEL: &str = "Speech made with Pokka (Apache 2.0) on the Mimi codec by Kyutai (CC BY 4.0), huggingface.co/bgub/pokka";
pub const ENGLISH: [&str; 6] = ["af_heart", "af_bella", "am_michael", "am_fenrir", "bf_emma", "bm_george"];

macro_rules! invented {
    ($lang:literal, $kind:literal, $who:literal, $with:literal) => {
        invented!($lang, $lang, $kind, $who, $with)
    };
    ($lang:literal, $from:literal, $kind:literal, $who:literal, $with:literal) => {
        Voice { lang: $lang, name: concat!($from, "-", $kind), who: $who, from: concat!("nobody's voice, made from a written description with ", $with), licence: "Apache 2.0", credit: "", sound: include_bytes!(concat!("../assets/voices/", $from, "-", $kind, ".bin")) }
    };
}

pub const VOICES: [Voice; 18] = [
    invented!("en", "woman", "a woman, US", "Qwen3-TTS VoiceDesign"),
    invented!("en", "man", "a man, US", "VoxCPM2"),
    invented!("en", "gb", "woman", "a woman, UK", "Qwen3-TTS VoiceDesign"),
    invented!("en", "gb", "man", "a man, UK", "Qwen3-TTS VoiceDesign"),
    invented!("fr", "man", "a man", "Qwen3-TTS VoiceDesign"),
    invented!("fr", "woman", "a woman", "Qwen3-TTS VoiceDesign"),
    invented!("de", "woman", "a woman", "Qwen3-TTS VoiceDesign"),
    invented!("de", "man", "a man", "VoxCPM2"),
    invented!("es", "woman", "a woman, Spain", "Qwen3-TTS VoiceDesign"),
    invented!("es", "man", "a man, Spain", "Qwen3-TTS VoiceDesign"),
    invented!("it", "woman", "a woman", "Qwen3-TTS VoiceDesign"),
    invented!("it", "man", "a man", "VoxCPM2"),
    invented!("pt", "woman", "a woman, Brazil", "Qwen3-TTS VoiceDesign"),
    invented!("pt", "man", "a man, Brazil", "VoxCPM2"),
    invented!("nl", "woman", "a woman", "VoxCPM2"),
    invented!("nl", "man", "a man", "VoxCPM2"),
    invented!("ar", "woman", "a woman", "VoxCPM2"),
    invented!("ar", "man", "a man", "VoxCPM2"),
];

const GONE: [(&str, &str); 8] = [("lola", "es-woman"), ("lola", "pt-woman"), ("giovanni", "it-man"), ("giovanni", "pt-man"), ("daan", "nl-man"), ("bill_boerst", "de-man"), ("estelle", "fr-woman"), ("estelle", "de-woman")];

struct Tongue {
    code: &'static str,
    name: &'static str,
    common: &'static str,
}

const TONGUES: [Tongue; 8] = [
    Tongue {
        code: "en",
        name: "English",
        common: "the and of to a in is it you your that for on with this are be at by from or an we our not have has can will all one no more get now every when what how who it's don't before after their they but was so just only out up if than its into over never new",
    },
    Tongue {
        code: "fr",
        name: "French",
        common: "le la les un une des du de et est vous votre vos nous notre nos que qui dans pour sur avec pas plus ne ce cette ces son sa ses il elle on au aux en par chaque sans mais ou où tout toute tous toutes être avez avant après chez pendant jour jours je tu c'est aujourd'hui deux trois",
    },
    Tongue {
        code: "de",
        name: "German",
        common: "der die das und ist ein eine einen einem einer den dem des sie ihr ihre ihren wir unser unsere nicht mit für auf von zu zum zur im am bei aus nach vor noch alle jede jeden jeder jedes nur oder aber wird werden sich es ich du dein deine wie was ohne heute mehr kein keine über unter durch während drei",
    },
    Tongue {
        code: "es",
        name: "Spanish",
        common: "el la los las un una unos unas de del y es en que tu tus su sus con para por no se lo al más este esta estos estas cada sin pero o todo toda todos todas nuestro nuestra nuestros antes después hoy día muy ya te mi está son como donde cuando nosotros sólo solo mientras dos tres",
    },
    Tongue {
        code: "it",
        name: "Italian",
        common: "il lo la i gli le un uno una di del della dei delle dal dalla e è in che tuo tua tuoi tue suo sua con per non si al alla più questo questa questi ogni senza ma o tutto tutta tutti tutte nostro nostra nostri prima dopo oggi giorno ti mi sono come dove quando su sul sulla nel nella davanti mentre due tre",
    },
    Tongue {
        code: "pt",
        name: "Portuguese",
        common: "o a os as um uma uns de do da dos das e é em no na nos nas que seu sua seus suas com para por não se ao à mais este esta cada sem mas ou todo toda todos todas nosso nossa nossos antes depois hoje dia você te são como onde quando pelo pela muito já enquanto dois duas três",
    },
    Tongue {
        code: "nl",
        name: "Dutch",
        common: "de het een en is van je jouw jij uw we wij onze ons niet met voor op te zijn dat die dit deze in aan bij uit naar om nog al alle elk elke geen maar of wordt worden zich ik als wat hoe zonder vandaag meer over onder door tijdens terwijl eigen per drie hij zij ze er",
    },
    Tongue { code: "ar", name: "Arabic", common: "" },
];

const RECORDING: &str = "your own recording: <voice src=\"me.wav\" words=\"me.json\">";

pub fn store() -> Result<PathBuf, String> {
    if let Some(d) = std::env::var_os("PF_STORE").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).ok_or("no home folder found: set PF_STORE to a folder for voices and music")?;
    Ok(PathBuf::from(home).join(".postyframes"))
}

pub fn piece(file: &Path, url: &str, size: u64, sum: &str) -> Result<(), String> {
    if fs::metadata(file).is_ok_and(|m| m.len() == size) {
        return Ok(());
    }
    pull(file, url, size, sum, "=https", 1800, 90).map_err(|why| if why.ends_with(" are kept") { why + ": the same command carries on from there" } else { why })
}

pub fn summed(file: &Path) -> Result<String, String> {
    let (mut hash, mut from, mut block) = (Sha256::new(), fs::File::open(file).map_err(|e| e.to_string())?, vec![0; 1 << 20]);
    loop {
        match from.read(&mut block).map_err(|e| e.to_string())? {
            0 => break,
            n => hash.update(&block[..n]),
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn begun(file: &Path, sum: &str, size: u64) -> Option<(PathBuf, String)> {
    let name = format!("{}.{}", file.file_name()?.to_string_lossy(), &sum[..8]);
    let own = file.with_file_name(format!("{name}.{}.part", std::process::id()));
    let left = |p: &Path| p.extension().is_some_and(|e| e == "part") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&name));
    let idle = |p: &Path| p.ends_with(format!("{name}.part")) || fs::metadata(p).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 60));
    let found = fs::read_dir(file.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| *p != own && left(p) && idle(p));
    if let Some(p) = found.filter(|p| fs::metadata(p).is_ok_and(|m| m.len() <= size)).max_by_key(|p| fs::metadata(p).map_or(0, |m| m.len())) {
        let _ = fs::rename(p, &own);
    }
    Some((own, name))
}

pub fn pull(file: &Path, url: &str, size: u64, sum: &str, kinds: &str, most: u64, idle: u64) -> Result<(), String> {
    const TRIES: u64 = 3;
    let dir = file.parent().ok_or("no folder")?;
    fs::create_dir_all(dir).map_err(|e| format!("can't write to {}: {e}", dir.display()))?;
    let (part, name) = begun(file, sum, size).ok_or("no file name")?;
    let here = || fs::metadata(&part).map_or(0, |m| m.len());
    let had = here();
    let much = |b: u64| if size < 1_000_000 { format!("{} KB", b.div_ceil(1000)) } else { format!("{:.1} MB", b as f64 / 1e6) };
    let more = if had > 0 { format!(", {} of it are here from before", much(had)) } else { String::new() };
    let what = format!("Downloading {} ({}{more}) into {}", file.file_name().unwrap_or_default().to_string_lossy(), much(size), dir.display());
    eprintln!("{what}");
    crate::beat::now(what);
    let _here = crate::beat::coming(&part, size, url);
    let since = std::time::Instant::now();
    let still = idle.min(20).to_string();
    let (mut why, mut last, mut dry, mut slow) = (String::new(), since, 0, false);
    while dry < TRIES {
        if !why.is_empty() {
            std::thread::sleep(std::time::Duration::from_secs(1 + dry));
        }
        let time = most.saturating_sub(since.elapsed().as_secs());
        if time == 0 || last.elapsed().as_secs() >= idle {
            break;
        }
        let old = here();
        dry += 1;
        if old < size {
            let mut c = Command::new("curl");
            c.args(["-fsSL", "--connect-timeout", &still, "--speed-limit", "1000", "--speed-time", &still, "--max-time", &time.to_string(), "--proto", kinds]);
            if old > 0 {
                c.args(["-C", "-"]);
            }
            let Ok(o) = c.arg("-o").arg(&part).arg(url).stderr(Stdio::piped()).output() else { return Err("curl was not found".into()) };
            if here() > old {
                (dry, last) = (0, std::time::Instant::now());
            }
            if !o.status.success() {
                why = String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("the download failed").to_string();
                let code = o.status.code().unwrap_or(0);
                slow = code == 28;
                let later = ["429", "408", "500", "502", "503", "504"].iter().any(|c| why.contains(&format!("error: {c}")));
                if old > 0 && (code == 33 || why.contains("error: 416")) {
                    let _ = fs::remove_file(&part);
                } else if !matches!(code, 18 | 28 | 52 | 55 | 56 | 92) && !(code == 22 && later) {
                    break;
                }
                continue;
            }
        }
        let got = summed(&part)?;
        if got == sum {
            return fs::rename(&part, file).map_err(|e| e.to_string());
        }
        let _ = fs::remove_file(&part);
        why = format!("{url} is not the file that was tried (checksum {}… instead of {}…), so it was thrown away", &got[..12], &sum[..12]);
        if old == 0 {
            break;
        }
    }
    let kept = here();
    if kept == 0 {
        let _ = fs::remove_file(&part);
        let from = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("the network");
        return Err(if slow { format!("nothing arrived from {from} in {} s", since.elapsed().as_secs()) } else { why });
    }
    let _ = fs::rename(&part, file.with_file_name(format!("{name}.part")));
    let why = if slow { format!("the network was slow: after {} s,", since.elapsed().as_secs()) } else { why + "." };
    Err(format!("{why} {} of {} are kept", much(kept), much(size)))
}

fn tongue(code: &str) -> Option<&'static Tongue> {
    TONGUES.iter().find(|t| t.code == code)
}

pub fn language(code: &str) -> &'static str {
    tongue(code).map_or("another language", |t| t.name)
}

fn absent(what: &str, words: &str, why: &str) -> String {
    let place = store().map_or("PF_STORE".into(), |s| s.display().to_string());
    format!("{what} is not on this computer yet and could not be fetched ({why}). Run this once where the network is open, for example during setup: `postyframes fetch {words}`. It fills {place}; set PF_STORE to use another folder, then and now. Or use {RECORDING}")
}

fn languages() -> Vec<&'static str> {
    let mut all: Vec<&str> = VOICES.iter().map(|v| v.lang).collect();
    all.dedup();
    all
}

pub fn gone(name: &str, lang: Option<&str>) -> Option<&'static str> {
    let code = lang.map(|l| l.trim().to_lowercase().chars().take(2).collect::<String>());
    let all = || GONE.iter().filter(|g| g.0 == name).map(|g| g.1);
    all().find(|n| code.as_deref().is_some_and(|c| n.starts_with(c))).or_else(|| all().next())
}

pub fn choose(lang: Option<&str>, speaker: Option<&str>) -> Result<(String, String), String> {
    let offered = || VOICES.iter().map(|v| format!("{} ({})", v.name, v.lang)).collect::<Vec<_>>().join(", ");
    let code = lang.map(|l| l.trim().to_lowercase().split(['-', '_']).next().unwrap_or("").to_string()).filter(|l| !l.is_empty());
    let known = speaker.and_then(|s| VOICES.iter().find(|v| v.name == s && code.as_deref().is_none_or(|c| c == v.lang)).or_else(|| VOICES.iter().find(|v| v.name == s)));
    let english = |s: &str| s.len() > 3 && s.as_bytes()[2] == b'_';
    match (code.as_deref(), speaker) {
        (None, None) => Ok(("en".into(), ENGLISH[0].into())),
        (_, Some(_)) if known.is_some() => known.map(|v| (v.lang.to_string(), v.name.to_string())).ok_or(String::new()),
        (_, Some(s)) if english(s) => Ok(("en".into(), s.into())),
        (_, Some(s)) => Err(format!("there is no voice called \"{s}\". There are: {}, {}", ENGLISH.join(", "), offered())),
        (Some("en"), None) => Ok(("en".into(), ENGLISH[0].into())),
        (Some(c), None) => match VOICES.iter().find(|v| v.lang == c) {
            Some(v) => Ok((v.lang.into(), v.name.into())),
            None => Err(format!("there is no built-in voice for lang=\"{c}\". Built in: {}. Use {RECORDING}, and `postyframes hear me.wav -o me.json` writes down its words", languages().join(", "))),
        },
    }
}

pub fn credits(speaker: &str) -> Vec<&'static str> {
    VOICES.iter().find(|v| v.name == speaker).map_or(vec![], |v| [MODEL, v.credit].into_iter().filter(|c| !c.is_empty()).collect())
}

pub fn foreign(text: &str, lang: &str) -> Option<String> {
    let own = tongue(lang)?;
    let words: Vec<String> = text.to_lowercase().replace('’', "'").split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| w.chars().any(char::is_alphabetic)).map(str::to_string).collect();
    let far = words.iter().filter(|w| w.chars().any(|c| c.is_alphabetic() && c as u32 > 0x24f && !('\u{1e00}'..='\u{1eff}').contains(&c))).count();
    let arabic = text.chars().filter(|c| c.is_alphabetic()).filter(|c| ('\u{0600}'..='\u{06ff}').contains(c)).count() * 2 > text.chars().filter(|c| c.is_alphabetic()).count();
    let near = crate::lang::of_letters(text).filter(|l| *l != "ar");
    if arabic && near.is_none() {
        return (lang != "ar").then(|| format!("{far} of its {} words are in Arabic letters, but the voice speaks {}. If they are Arabic, write lang=\"ar\" on <film> or on this <voice>", words.len(), own.name));
    }
    if far * 2 > words.len() {
        return Some(format!("{far} of its {} words are in letters that no built-in voice can read. Use {RECORDING}", words.len()));
    }
    let hits = |t: &Tongue| words.iter().filter(|w| t.common.split(' ').any(|c| c == *w)).count();
    let mine = hits(own);
    let (best, n) = TONGUES.iter().filter(|t| t.code != lang && !t.common.is_empty()).map(|t| (t, hits(t))).max_by_key(|x| x.1)?;
    if n < mine + 2 || n < mine * 2 || n * 5 < words.len() {
        return None;
    }
    Some(format!("{n} of its {} words are common {} words and {mine} are {}, but the voice speaks {}. Write lang=\"{}\" on <film> or on this <voice>", words.len(), best.name, own.name, own.name, best.code))
}

pub fn unread(text: &str, lang: &str) -> Option<String> {
    let first = text.split_whitespace().find(|w| w.chars().any(|c| c.is_numeric() || "%٪€$£".contains(c))).filter(|_| lang == "ar")?;
    Some(format!("the Arabic voice has not learned to say \"{first}\" the way people do. Write numbers, prices and times in words, as they should be heard"))
}

fn variety(lang: &str, speaker: &str) -> Option<&'static str> {
    match lang {
        "pt" => Some("pt-BR"),
        "ar" => Some("ar-MSA"),
        _ => speaker.starts_with("gb-").then_some("en-GB"),
    }
}

struct Worker {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    said: Arc<Mutex<String>>,
}

static BRINGS: AtomicBool = AtomicBool::new(false);

pub fn may_fetch() {
    BRINGS.store(true, Ordering::Relaxed);
}

pub fn fetches() -> bool {
    BRINGS.load(Ordering::Relaxed)
}

fn stands(tool: &Tool) -> bool {
    store().is_ok_and(|s| {
        let home = s.join("voice").join(tool.name);
        home.join("tried").exists() && python(&home).exists()
    })
}

fn command(words: &[&str]) -> String {
    let tools: &[&Tool] = if words.contains(&"en") { &[&SPEAKER, &TALKER, &LISTENER] } else if *words == ["hearing"] { &[&LISTENER] } else { &[&TALKER, &LISTENER] };
    let size: u64 = tools.iter().filter(|t| !stands(t)).map(|t| t.size).sum();
    let uv = if Command::new("uv").arg("--version").output().is_ok() { "" } else { ". It needs \"uv\" first (astral.sh/uv)" };
    format!("`postyframes fetch voice {}` brings {}, once, about {size} MB{uv}", words.join(" "), if *words == ["hearing"] { "it" } else { "every voice of the language, for work without network" })
}

pub fn lacking(cache: &Path, lines: &[Line]) -> Option<String> {
    if fetches() {
        return None;
    }
    let dir = cache.join("voice");
    let open: Vec<&Line> = lines.iter().filter(|l| {
        let f = kept(&dir, l);
        let here = if kokoro(l) { stands(&SPEAKER) } else { stands(&TALKER) && stands(&LISTENER) };
        !here && !(f.0.exists() && f.1.exists())
    }).collect();
    let mut langs: Vec<&str> = vec![];
    open.iter().for_each(|l| if !langs.contains(&l.lang.as_str()) { langs.push(&l.lang) });
    if langs.is_empty() {
        return None;
    }
    let names: Vec<&str> = langs.iter().map(|l| language(l)).collect();
    let (one, more) = (open.iter().any(|l| kokoro(l)), open.iter().any(|l| !kokoro(l)));
    let need: u64 = [(&SPEAKER, one), (&TALKER, more), (&LISTENER, more)].iter().filter(|t| t.1 && !stands(t.0)).map(|t| t.0.size).sum();
    Some(format!("the {} voice is not on this computer yet, and only commands that make the film download it. So {} of {} spoken lines {} not heard: word times and scene lengths are estimated from the text and can shift, and the sound was not measured. Rendering this film fetches what it needs by itself, once, about {need} MB. {}", names.join(" and "), open.len(), lines.len(), if open.len() == 1 { "was" } else { "were" }, command(&langs)) + ". Without a download: your own recording, <voice src=\"me.wav\" words=\"me.json\">")
}

pub fn note(text: &str) {
    static TOLD: Mutex<Vec<String>> = Mutex::new(vec![]);
    if std::env::args().nth(1).as_deref() == Some("check") {
        return;
    }
    if let Ok(mut told) = TOLD.lock()
        && !told.iter().any(|t| t == text)
    {
        eprintln!("warning voice-away: {text}");
        told.push(text.into());
    }
}

pub fn deaf() -> Option<String> {
    (!fetches() && !stands(&LISTENER)).then(|| format!("the speech model that hears words is not on this computer yet. {}", command(&["hearing"])))
}

static WORKERS: Mutex<Vec<(&'static str, Worker)>> = Mutex::new(vec![]);

struct Tool {
    name: &'static str,
    file: &'static str,
    code: &'static str,
    title: &'static str,
    size: u64,
    without: &'static str,
    also: &'static [&'static str],
}

const ENGLISH_MODEL: &str = "en-core-web-sm @ https://github.com/explosion/spacy-models/releases/download/en_core_web_sm-3.8.0/en_core_web_sm-3.8.0-py3-none-any.whl#sha256=1932429db727d4bff3deed6b34cfc05df17794f4a52eeb26cf8928f7c1a0fb85";
const PIP: (&str, &str) = ("PIP_NO_CACHE_DIR", "1");
const SPEAKER: Tool = Tool { name: "english", file: "voice.py", code: include_str!("../tools/voice.py"), title: "Kokoro, the English voices", size: 1300, without: "", also: &[ENGLISH_MODEL] };
const TALKER: Tool = Tool { name: "voices", file: "speak.py", code: include_str!("../tools/speak.py"), title: "the invented voices of all languages", size: 700, without: "", also: &[] };
const LISTENER: Tool = Tool { name: "hearing", file: "hear.py", code: include_str!("../tools/hear.py"), title: "the speech model that finds the time of each word", size: 400, without: ". Without it: postyframes hear FILE -o sound.png tells loudness, peaks and silence of a file, only no words", also: &[] };

fn python(home: &Path) -> PathBuf {
    if cfg!(windows) { home.join("env").join("Scripts").join("python.exe") } else { home.join("env").join("bin").join("python") }
}

fn short_place() -> Option<PathBuf> {
    [std::env::temp_dir(), PathBuf::from("/tmp")].into_iter().find(|d| d.as_os_str().len() < 90 && d.is_dir() && writable(d))
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!("pf{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
    let fine = fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = fs::remove_file(&probe);
    fine
}

fn cramped(tool: &Tool) -> Result<(), String> {
    let folder = store()?;
    let long = folder.as_os_str().len();
    if tool.name != "english" || long < 60 || short_place().is_some() {
        return Ok(());
    }
    Err(format!("the English voices by Kokoro can't work from a folder path this long ({long} characters: {}), and no short folder for temporary files can be written. Set PF_STORE or TMPDIR to a short folder, like /tmp/pf, or take speaker=\"en-woman\"", folder.display()))
}

fn begin(tool: &Tool, dir: &Path) -> Result<Worker, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let script = dir.join(tool.file);
    if fs::read(&script).ok().as_deref() != Some(tool.code.as_bytes()) {
        fs::write(&script, tool.code).map_err(|e| e.to_string())?;
    }
    let store = store()?;
    let ready = python(&store.join("voice").join(tool.name));
    let mut run = if ready.exists() {
        let mut c = Command::new(ready);
        c.envs([("HF_HUB_OFFLINE", "1"), ("PYTHONDONTWRITEBYTECODE", "1")]).env("HF_HOME", store.join("models")).env_remove("HF_HUB_CACHE");
        c
    } else {
        let mut c = Command::new("uv");
        c.args(["run", "-q", "--offline"]).env("HF_HUB_OFFLINE", "1");
        if std::env::var_os("PF_STORE").is_some() {
            for (key, folder) in [("UV_CACHE_DIR", "uv"), ("UV_PYTHON_INSTALL_DIR", "python"), ("HF_HOME", "models")] {
                if std::env::var_os(key).is_none() {
                    c.env(key, store.join(folder));
                }
            }
        }
        c
    };
    if let Some(d) = short_place() {
        run.env("PF_SHORT", d);
    }
    let mut child = run.env(PIP.0, PIP.1).arg(&script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| format!("this needs \"uv\" (astral.sh/uv). Or use {RECORDING}"))?;
    let (input, output, mut noise) = (child.stdin.take().ok_or("no input")?, child.stdout.take().ok_or("no output")?, child.stderr.take().ok_or("no messages")?);
    let said = Arc::new(Mutex::new(String::new()));
    let keep = said.clone();
    std::thread::spawn(move || {
        let mut block = [0; 4096];
        while let Ok(n @ 1..) = noise.read(&mut block) {
            if let Ok(mut s) = keep.lock() {
                s.push_str(&String::from_utf8_lossy(&block[..n]));
                if s.len() > 20_000 {
                    let from = s.char_indices().map(|c| c.0).find(|i| *i >= s.len() - 10_000).unwrap_or(0);
                    *s = s[from..].to_string();
                }
            }
        }
    });
    Ok(Worker { child, input, output: BufReader::new(output), said })
}

fn ask(tool: &Tool, dir: &Path, jobs: &[Value]) -> Result<(), String> {
    let mut all = WORKERS.lock().map_err(|_| "the voice stopped")?;
    let at = match all.iter().position(|w| w.0 == tool.name) {
        Some(i) => i,
        None => {
            all.push((tool.name, begin(tool, dir)?));
            all.len() - 1
        }
    };
    for job in jobs {
        let w = &mut all[at].1;
        let mut line = String::new();
        let sent = writeln!(w.input, "{job}").and_then(|_| w.input.flush()).and_then(|_| w.output.read_line(&mut line));
        let Ok(1..) = sent else {
            let _ = w.child.wait();
            std::thread::sleep(std::time::Duration::from_millis(50));
            let why = w.said.lock().map(|s| s.trim().lines().filter(|l| !l.contains("Warning") && !l.starts_with(' ')).rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ")).unwrap_or_default();
            all.remove(at);
            return Err(if why.is_empty() { "it stopped without a word".into() } else { why });
        };
        if let Some(m) = serde_json::from_str::<Value>(&line).ok().as_ref().and_then(|v| v["error"].as_str()) {
            return Err(m.to_string());
        }
    }
    Ok(())
}

fn reachable(why: &str) -> bool {
    !["nterpreter", "onnect", "resolve", "etwork", "ffline", "dns error", "cannot find", "LocalEntry", "ermission", "ead-only", "not permitted", "timed out", "ailed to fetch", "offline mode", "ailed to download"].iter().any(|w| why.contains(w))
}

fn use_python(tool: &Tool, dir: &Path, jobs: &[Value], what: &str, words: &str) -> Result<(), String> {
    cramped(tool)?;
    let lost = |why: String| if reachable(&why) { why } else { absent(what, words, why.lines().last().unwrap_or("").chars().take(200).collect::<String>().trim()) };
    let there = python(&store()?.join("voice").join(tool.name)).exists();
    match ask(tool, dir, jobs) {
        Err(why) if fetches() && !there && !reachable(&why) => {
            if let Ok(mut all) = WORKERS.lock() {
                all.retain(|w| w.0 != tool.name);
            }
            install(tool).map_err(|why| absent(what, words, why.lines().last().unwrap_or("").chars().take(200).collect::<String>().trim()))?;
            let _ = fs::remove_dir_all(store()?.join("voice").join("uv"));
            ask(tool, dir, jobs).map_err(lost)
        }
        done => done.map_err(lost),
    }
}

fn weight(dir: &Path) -> u64 {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|f| match f.metadata() {
        Ok(m) if m.is_dir() => weight(&f.path()),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }).sum()
}

fn told<T>(tool: &Tool, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let store = store()?;
    let minutes = (tool.size as f64 * 8.0 / 50.0 / 60.0).ceil();
    eprintln!("First use: fetching {}, about {} MB, into {}, once. About {minutes} min on a 50 Mbit/s line, longer on a slower one. Later films need no network for it{}", tool.title, tool.size, store.display(), tool.without);
    let places = [store.join("voice").join("uv"), store.join("models")];
    let all = || places.iter().map(|p| weight(p)).sum::<u64>();
    let had = all();
    let say = |mb: u64| crate::beat::now(format!("fetching {}, {mb} of about {} MB are here", tool.title, tool.size));
    say(0);
    let over = std::sync::atomic::AtomicBool::new(false);
    let done = std::thread::scope(|s| {
        s.spawn(|| {
            for k in 1.. {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if over.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                if k % 20 == 0 {
                    say(all().saturating_sub(had) / 1_000_000);
                }
            }
        });
        let done = work();
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        done
    });
    crate::beat::now("making the voice");
    done
}

pub fn kept(dir: &Path, l: &Line) -> (PathBuf, PathBuf) {
    let key = if kokoro(l) { format!("1|{}|{}|{}", l.speaker, l.speed, l.text) } else { format!("pokka 1.0.0 a|{}|{}|{}", l.speaker, l.speed, spoken(&l.text, l.words())) };
    let k = format!("{:016x}", crate::film::hash(key.as_bytes()));
    (dir.join(format!("{k}.wav")), dir.join(format!("{k}.json")))
}

pub fn make(dir: &Path, lines: &[Line]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let dir = dir.join("voice");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let files: Vec<(PathBuf, PathBuf)> = lines
        .iter()
        .map(|l| kept(&dir, l))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let new: Vec<(&Line, &(PathBuf, PathBuf))> = lines.iter().zip(&files).filter(|(_, f)| !(f.0.exists() && f.1.exists()) && seen.insert(f.1.clone())).collect();
    let (english, others): (Vec<_>, Vec<_>) = new.into_iter().partition(|x| kokoro(x.0));
    let many = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
    if !english.is_empty() {
        eprintln!("Making the English voice for {}", many(english.len()));
        let jobs: Vec<Value> = english.iter().map(|(l, f)| json!({"speaker": l.speaker, "text": l.text, "speed": l.speed, "wav": f.0, "json": f.1})).collect();
        use_python(&SPEAKER, &dir, &jobs, "the English voice", "voice en").map_err(|m| format!("the voice could not be made: {m}"))?;
    }
    if !others.is_empty() {
        eprintln!("Making the voice for {}", many(others.len()));
        say(&dir, &others)?;
    }
    Ok(files)
}

fn say(dir: &Path, lines: &[(&Line, &(PathBuf, PathBuf))]) -> Result<(), String> {
    let mine = std::process::id();
    let trial = |f: &Path, take: usize| f.with_extension(format!("{mine}-{take}.{}", f.extension().and_then(|e| e.to_str()).unwrap_or("wav")));
    let mut best: Vec<Option<(usize, usize, Value)>> = lines.iter().map(|_| None).collect();
    for take in 0..3 {
        let open: Vec<usize> = (0..lines.len()).filter(|i| best[*i].as_ref().is_none_or(|b| b.0 > 0)).collect();
        if open.is_empty() {
            break;
        }
        if take > 0 {
            eprintln!("Saying {} again: words were missing or came twice", if open.len() == 1 { "one line".to_string() } else { format!("{} lines", open.len()) });
        }
        let (mut speech, mut hearing) = (vec![], vec![]);
        for i in &open {
            let (l, f) = lines[*i];
            let v = VOICES.iter().find(|v| v.name == l.speaker).ok_or("no such voice")?;
            let shape: Vec<f32> = v.sound.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
            let text = spoken(&l.text, l.words());
            if text.is_empty() {
                return Err(format!("\"{}\" has no words that can be said", l.text));
            }
            let (wav, json) = (trial(&f.0, take), trial(&f.1, take));
            speech.push(json!({"voice": shape, "lang": l.lang, "variety": variety(&l.lang, &l.speaker), "text": text, "take": take, "pace": l.speed, "wav": wav}));
            hearing.push(json!({"sound": wav, "json": json, "media": sound::MEDIA, "text": text, "language": l.lang, "check": true}));
        }
        let lang = lines[open[0]].0.lang.as_str();
        use_python(&TALKER, dir, &speech, &format!("the {} voice", language(lang)), &format!("voice {lang}")).map_err(|m| format!("the voice could not be made: {m}"))?;
        use_python(&LISTENER, dir, &hearing, "the speech model that finds the time of each word", &format!("voice {lang}"))?;
        for i in open {
            let (l, f) = lines[i];
            let json = trial(&f.1, take);
            let mut found: Value = serde_json::from_str(&fs::read_to_string(&json).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let heard = found["heard"].as_str().unwrap_or("").to_string();
            let doubt = doubt(&l.text, &heard, l.words());
            let letters = doubt.as_ref().map_or(0, |d| d.letters);
            if let Some(o) = found.as_object_mut() {
                o.remove("heard");
                if let Some(d) = doubt {
                    o.insert("doubt".into(), json!([d.missing, d.extra]));
                }
            }
            let _ = fs::remove_file(json);
            let wav = trial(&f.0, take);
            if best[i].as_ref().is_none_or(|b| letters < b.0) {
                if let Some(old) = &best[i] {
                    let _ = fs::remove_file(trial(&f.0, old.1));
                }
                best[i] = Some((letters, take, found));
            } else {
                let _ = fs::remove_file(wav);
            }
        }
    }
    for (b, (_, f)) in best.into_iter().zip(lines) {
        let (_, take, found) = b.ok_or("the voice said nothing")?;
        fs::rename(trial(&f.0, take), &f.0).map_err(|e| e.to_string())?;
        fs::write(&f.1, found.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn listen(job: Value, dir: &Path) -> Result<(), String> {
    use_python(&LISTENER, dir, &[job], "the speech model that hears words", "voice hearing")
}

fn install(tool: &Tool) -> Result<(), String> {
    let store = store()?;
    let home = store.join("voice").join(tool.name);
    let ready = python(&home);
    let mut needs = vec![];
    let mut until = "";
    for line in tool.code.lines().take_while(|l| !l.starts_with("import")) {
        if let Some(list) = line.strip_prefix("# dependencies = ") {
            needs = serde_json::from_str::<Vec<String>>(list).map_err(|e| e.to_string())?;
        }
        until = line.strip_prefix("# exclude-newer = \"").map_or(until, |d| d.trim_end_matches('"'));
    }
    let uv = |args: &[&str], more: &[String]| -> Result<(), String> {
        let o = Command::new("uv").args(args).args(more).env("UV_PYTHON_INSTALL_DIR", store.join("python")).env("UV_CACHE_DIR", store.join("voice").join("uv")).output().map_err(|_| "uv was not found. Install it from astral.sh/uv")?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ")) }
    };
    let mark = home.join("tried");
    let want = format!("{} {until}", needs.join(" "));
    if fs::read_to_string(&mark).ok().as_deref() == Some(&want) && ready.exists() {
        return Ok(());
    }
    cramped(tool)?;
    needs.extend(tool.also.iter().map(|n| n.to_string()));
    told(tool, || {
        let env = home.join("env").to_string_lossy().to_string();
        uv(&["venv", "-q", "--clear", "--python", "3.12", "--python-preference", "only-managed", &env], &[])?;
        let work = uv(&["pip", "install", "-q", "--exclude-newer", until, "--python", &ready.to_string_lossy()], &needs);
        if let Err(m) = work {
            let _ = fs::remove_dir_all(home.join("env"));
            return Err(m);
        }
        let script = home.join(tool.file);
        fs::write(&script, tool.code).map_err(|e| e.to_string())?;
        let mut run = Command::new(&ready).arg(&script).env(PIP.0, PIP.1).envs(short_place().map(|d| ("PF_SHORT", d))).env("HF_HOME", store.join("models")).env_remove("HF_HUB_CACHE").env_remove("HF_HUB_OFFLINE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        writeln!(run.stdin.take().ok_or("no input")?, "{}", json!({"get": ENGLISH})).map_err(|e| e.to_string())?;
        let o = run.wait_with_output().map_err(|e| e.to_string())?;
        if !String::from_utf8_lossy(&o.stdout).contains("\"ok\"") {
            let _ = fs::remove_dir_all(home.join("env"));
            return Err(format!("{} {}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("")).trim().to_string());
        }
        fs::write(&mark, want).map_err(|e| e.to_string())
    })
}

pub fn fetch(wanted: &[String]) -> Result<String, String> {
    let all = languages();
    let mut langs: Vec<String> = wanted.iter().flat_map(|w| w.split(',')).map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()).collect();
    if langs.is_empty() {
        langs = all.iter().map(|l| l.to_string()).collect();
    }
    for l in &langs {
        if l != "hearing" {
            choose(Some(l), None)?;
        }
    }
    let place = store()?;
    let failed = |what: String, m: String| format!("{what} could not be fetched into {}: {m}", place.display());
    let mut out = String::new();
    for l in &langs {
        let code = l.split(['-', '_']).next().unwrap_or(l);
        if code == "en" {
            install(&SPEAKER).map_err(|m| failed("the English voice".into(), m))?;
            out += &format!("en  {}\n", ENGLISH.join(", "));
        }
        let mine: Vec<&Voice> = VOICES.iter().filter(|v| v.lang == code).collect();
        if !mine.is_empty() {
            install(&TALKER).map_err(|m| failed(format!("the {} voice", language(code)), m))?;
            out += &format!("{code}  {}\n", mine.iter().map(|v| v.name).collect::<Vec<_>>().join(", "));
        }
    }
    install(&LISTENER).map_err(|m| failed("the speech model".into(), m))?;
    let _ = fs::remove_dir_all(place.join("voice").join("uv"));
    Ok(format!("{out}In {}. These voices now work without network, and nothing is written there. {}", place.display(), if std::env::var_os("PF_STORE").is_some() { "Keep PF_STORE set to this folder when films are made." } else { "Set PF_STORE to use another folder." }))
}

pub fn list() -> String {
    let mut out = String::from("Voices. Choose by language: <film lang=\"fr\"> or <voice lang=\"fr\">, or by name: <voice speaker=\"fr-man\">.\n\n");
    out += &format!("  en  {}  Kokoro, Apache 2.0. Its makers do not document the origin of each voice\n", ENGLISH.join(", "));
    for v in &VOICES {
        out += &format!("  {}  {:<10} {:<16} {}. {}\n", v.lang, v.name, v.who, v.from, v.licence);
    }
    out += &format!("\nEvery film with one of these voices, except those by Kokoro, owes this line, in its description or its end: {MODEL}\n");
    for v in VOICES.iter().filter(|v| !v.credit.is_empty()) {
        out += &format!("With {} also: {}\n", v.name, v.credit);
    }
    let own = TALKER.size + LISTENER.size;
    out += &format!("What they download, once: `postyframes fetch voice en` about {} MB, any other language about {own} MB, and a second one nothing more. Rendering fetches only what the film needs: about {} MB for the default English voices, by Kokoro.\n", SPEAKER.size + own, SPEAKER.size);
    out + "`check` and `render` print the credits a film owes.\nAnother language, or your own voice: record it, <voice src=\"me.wav\" words=\"me.json\">; `postyframes hear me.wav -o me.json` writes down its words.\nWithout network: run `postyframes fetch voice fr` during setup (`fetch voice` for all). PF_STORE sets the folder.\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shaky(data: Vec<u8>, breaks: usize, ranges: bool) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.bin", l.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(vec![]));
        let told = seen.clone();
        std::thread::spawn(move || {
            for (k, s) in l.incoming().enumerate() {
                let mut s = s.unwrap();
                let (mut head, mut r) = (String::new(), BufReader::new(s.try_clone().unwrap()));
                while r.read_line(&mut head).unwrap_or(0) > 2 {}
                let from = head.to_lowercase().split("range: bytes=").nth(1).and_then(|v| v.split('-').next()?.parse::<usize>().ok());
                told.lock().unwrap().push(from.map_or("whole".into(), |f| f.to_string()));
                let at = from.filter(|_| ranges).unwrap_or(0);
                let rest = &data[at..];
                let first = if at > 0 { format!("206 Partial Content\r\nContent-Range: bytes {at}-{}/{}", data.len() - 1, data.len()) } else { "200 OK".into() };
                let _ = s.write_all(format!("HTTP/1.1 {first}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", rest.len()).as_bytes());
                let _ = s.write_all(if k < breaks { &rest[..rest.len() / 2] } else { rest });
            }
        });
        (url, seen)
    }

    #[test]
    fn a_download_that_breaks_off_is_carried_on() {
        let dir = std::env::temp_dir().join(format!("pf-pull-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let data: Vec<u8> = (0..400_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        let (file, whole) = (dir.join("a.bin"), dir.join("whole"));
        fs::write(&whole, &data).unwrap();
        let (sum, size) = (summed(&whole).unwrap(), data.len() as u64);
        let alone = || fs::read_dir(&dir).unwrap().count();
        let (url, seen) = shaky(data.clone(), 1, true);
        pull(&file, &url, size, &sum, "=http", 60, 20).unwrap();
        assert!(fs::read(&file).unwrap() == data && *seen.lock().unwrap() == ["whole", "200000"] && alone() == 2);
        fs::remove_file(&file).unwrap();
        let (url, seen) = shaky(data.clone(), 4, true);
        pull(&file, &url, size, &sum, "=http", 60, 20).unwrap();
        assert!(fs::read(&file).unwrap() == data && *seen.lock().unwrap() == ["whole", "200000", "300000", "350000", "375000"] && alone() == 2);
        fs::remove_file(&file).unwrap();
        let (url, _) = shaky(data.clone(), 1, false);
        pull(&file, &url, size, &sum, "=http", 60, 20).unwrap();
        assert!(fs::read(&file).unwrap() == data);
        fs::remove_file(&file).unwrap();
        let (url, seen) = shaky(vec![7; 400_000], 0, true);
        let said = pull(&file, &url, size, &sum, "=http", 60, 20).unwrap_err();
        assert!(said.contains("is not the file that was tried") && seen.lock().unwrap().len() == 1 && alone() == 1, "{said}");
        fs::remove_dir_all(&dir).unwrap();
    }

    fn slow(data: Vec<u8>, step: usize, cut: usize) -> (String, Arc<Mutex<Vec<String>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.bin", l.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(vec![]));
        let told = seen.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, data, told) = (s.unwrap(), data.clone(), told.clone());
                std::thread::spawn(move || {
                    let (mut head, mut r) = (String::new(), BufReader::new(s.try_clone().unwrap()));
                    while r.read_line(&mut head).unwrap_or(0) > 2 {}
                    let at = head.to_lowercase().split("range: bytes=").nth(1).and_then(|v| v.split('-').next()?.parse::<usize>().ok()).unwrap_or(0);
                    told.lock().unwrap().push(at.to_string());
                    if step == 0 {
                        std::thread::sleep(std::time::Duration::from_secs(30));
                        return;
                    }
                    let first = if at > 0 { format!("206 Partial Content\r\nContent-Range: bytes {at}-{}/{}", data.len() - 1, data.len()) } else { "200 OK".into() };
                    let _ = s.write_all(format!("HTTP/1.1 {first}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len() - at).as_bytes());
                    for b in data[at..data.len().min(at + cut)].chunks(step) {
                        if s.write_all(b).is_err() {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(300));
                    }
                });
            }
        });
        (url, seen)
    }

    #[test]
    fn a_slow_download_goes_on_while_data_arrives_and_says_when_it_was_too_slow() {
        let dir = std::env::temp_dir().join(format!("pf-slow-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let data: Vec<u8> = (0..400_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        let (file, whole) = (dir.join("a.bin"), dir.join("whole"));
        fs::write(&whole, &data).unwrap();
        let (sum, size) = (summed(&whole).unwrap(), data.len() as u64);
        let (url, seen) = slow(data.clone(), 20_000, 160_000);
        let since = std::time::Instant::now();
        pull(&file, &url, size, &sum, "=http", 60, 3).unwrap();
        assert!(fs::read(&file).unwrap() == data && *seen.lock().unwrap() == ["0", "160000", "320000"] && since.elapsed().as_secs() > 3);
        fs::remove_file(&file).unwrap();
        let (url, seen) = slow(data.clone(), 20_000, 400_000);
        let said = pull(&file, &url, size, &sum, "=http", 3, 3).unwrap_err();
        assert!(said.starts_with("the network was slow: after ") && said.ends_with(" of 400 KB are kept") && !file.exists(), "{said}");
        pull(&file, &url, size, &sum, "=http", 60, 3).unwrap();
        assert!(fs::read(&file).unwrap() == data && seen.lock().unwrap().iter().filter(|s| *s == "0").count() == 1);
        fs::remove_file(&file).unwrap();
        let since = std::time::Instant::now();
        let said = pull(&file, &slow(data, 0, 0).0, size, &sum, "=http", 60, 2).unwrap_err();
        assert!(said.starts_with("nothing arrived from 127.0.0.1:") && since.elapsed().as_secs() < 25, "{said}");
        fs::remove_dir_all(&dir).unwrap();
    }

    fn lines() -> Vec<(&'static str, Vec<&'static str>)> {
        include_str!("../tests/spoken.txt").split("= ").filter(|b| !b.trim().is_empty()).map(|b| (&b[..2], b.lines().skip(1).filter(|l| !l.is_empty()).collect())).collect()
    }

    #[test]
    fn words_in_their_own_language_give_no_warning() {
        for (lang, all) in lines() {
            for l in all {
                assert_eq!(foreign(l, lang), None, "{lang} {l}");
            }
        }
        for l in ["Order ahead, and skip the line.", "Die cast in one piece.", "Pick up your phone and tap once.", "Café de Flore, open all day.", "Harbour. Plan, write, post."] {
            assert_eq!(foreign(l, "en"), None, "{l}");
        }
    }

    #[test]
    fn words_in_another_language_are_named_with_numbers() {
        let mut seen = (0, 0);
        for (lang, all) in lines() {
            for l in all {
                seen.1 += 1;
                if foreign(l, "en").is_some_and(|m| m.contains(&format!("lang=\"{lang}\""))) {
                    seen.0 += 1;
                }
            }
        }
        assert!(seen.0 * 10 >= seen.1 * 8, "{seen:?}");
        assert!(foreign("آج ہی آرڈر کریں", "en").unwrap().contains("4 of its 4 words"));
    }

    #[test]
    fn arabic_words_and_numbers_get_their_own_advice() {
        assert!(foreign("اطلب الآن", "en").unwrap().contains("the voice speaks English. If they are Arabic, write lang=\"ar\""));
        assert!(foreign("Order ahead, and skip the line.", "ar").unwrap().contains("lang=\"en\""));
        assert!(foreign("آج ہی آرڈر کریں", "ar").unwrap().contains("no built-in voice can read"));
        for (text, first) in [("السعر 20 دولارا", "20"), ("السعر ٢٠ دولارا", "٢٠"), ("خصم كبير، ١٥٪ اليوم", "١٥٪")] {
            assert!(unread(text, "ar").unwrap().contains(&format!("\"{first}\"")), "{text}");
            assert_eq!(unread(text, "fr"), None);
        }
        assert_eq!(unread("السعر عشرون دولارا في الشهر.", "ar"), None);
    }

    #[test]
    fn the_older_speakers_keep_their_sound_their_settings_and_their_kept_files() {
        let mut all = Sha256::new();
        for v in VOICES.iter().filter(|v| v.lang != "ar") {
            all.update(v.name);
            all.update(v.sound);
            all.update(variety(v.lang, v.name).unwrap_or("none"));
            all.update(kept(Path::new(""), &Line { lang: v.lang.into(), speaker: v.name.into(), text: "Radio 9:30, 49,90 €.".into(), speed: 0.87 }).0.to_string_lossy().as_bytes());
        }
        for name in ENGLISH {
            all.update(kept(Path::new(""), &Line { lang: "en".into(), speaker: name.into(), text: "Radio 9:30.".into(), speed: 0.87 }).0.to_string_lossy().as_bytes());
        }
        assert_eq!(all.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>(), "39cd390875e216864c89f0c7a6b180b4c5c5db0b1363e1b02f37184930d4db2e");
    }

    #[test]
    fn a_language_or_a_name_picks_the_voice() {
        let pick = |l, s| choose(l, s).map(|x| format!("{} {}", x.0, x.1));
        assert_eq!(pick(None, None).unwrap(), "en af_heart");
        assert_eq!(pick(Some("pt-BR"), None).unwrap(), "pt pt-woman");
        assert_eq!(pick(None, Some("it-man")).unwrap(), "it it-man");
        assert_eq!(pick(Some("en"), None).unwrap(), "en af_heart");
        assert_eq!(pick(None, Some("gb-woman")).unwrap(), "en gb-woman");
        let line = |speaker: &str| Line { lang: "en".into(), speaker: speaker.into(), text: "At 9:30.".into(), speed: 1.0 };
        assert!(kokoro(&line("af_heart")) && !kokoro(&line("en-man")) && line("en-man").words() != "en" && line("af_heart").words() == "en");
        assert_eq!(pick(Some("de"), Some("af_bella")).unwrap(), "en af_bella");
        assert_eq!(pick(Some("ar-EG"), None).unwrap(), "ar ar-woman");
        assert!(pick(Some("ur"), None).unwrap_err().contains("me.json"));
        assert_eq!(pick(Some("fr"), None).unwrap(), "fr fr-man");
        assert!(pick(None, Some("nobody")).unwrap_err().contains("es-woman (es)"));
        for (old, lang, new) in [("lola", None, Some("es-woman")), ("lola", Some("pt-BR"), Some("pt-woman")), ("estelle", Some("de"), Some("de-woman")), ("giovanni", Some("nl"), Some("it-man")), ("af_heart", None, None)] {
            assert_eq!(gone(old, lang), new);
        }
        assert!(GONE.iter().all(|g| VOICES.iter().any(|v| v.name == g.1) && !VOICES.iter().any(|v| v.name == g.0)));
        assert!(credits("af_heart").is_empty() && credits("nl-man").len() == 1);
        assert!(VOICES.iter().all(|v| v.sound.len() % 128 == 0 && v.sound.len() > 4000));
    }
}
