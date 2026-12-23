use crate::sound;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
};

pub struct Line {
    pub lang: String,
    pub speaker: String,
    pub text: String,
    pub speed: f64,
}

pub struct Voice {
    pub lang: &'static str,
    pub name: &'static str,
    pub who: &'static str,
    pub licence: &'static str,
    pub credit: &'static str,
    size: u64,
    sum: &'static str,
    native: bool,
}

pub const MODEL: &str = "Speech made with Pocket TTS by Kyutai (CC BY 4.0), huggingface.co/kyutai/pocket-tts";
pub const ENGLISH: [&str; 6] = ["af_heart", "af_bella", "am_michael", "am_fenrir", "bf_emma", "bm_george"];

pub const VOICES: [Voice; 8] = [
    Voice { lang: "fr", name: "estelle", who: "a woman", licence: "CC0", credit: "", size: 7571256, sum: "d9efd55657f74ba9483caec23f9fd1d155e121b058feef86af3760d54ea8aa15", native: true },
    Voice { lang: "de", name: "bill_boerst", who: "a man", licence: "CC0", credit: "", size: 6539064, sum: "15c4f662fdd05a1d379a589466ce31a4fa34ebdec9a3e9d94ec6ef5d8a1efbd1", native: false },
    Voice { lang: "de", name: "estelle", who: "a woman", licence: "CC0", credit: "", size: 7571256, sum: "ea90dd538585661872343983fdf5ccff64e0013d749675d7dff81fcfe4dbe747", native: false },
    Voice { lang: "es", name: "lola", who: "a woman", licence: "CC0", credit: "", size: 5457720, sum: "967b8f08639345ff5ad1a912a5542fe421518c3f80b87d52078c6726348ab1e7", native: true },
    Voice { lang: "it", name: "giovanni", who: "a man", licence: "CC0", credit: "", size: 4130608, sum: "5cede7852c7076f611750e4a8d3c95d19c6386852abc55940b3279f775fc5f9b", native: true },
    Voice { lang: "pt", name: "giovanni", who: "a man", licence: "CC0", credit: "", size: 4130608, sum: "8ef09c84eea9f9b8a6fbea92518815514a09f59cc63a8bb1273ac67ef00e3b73", native: false },
    Voice { lang: "pt", name: "lola", who: "a woman", licence: "CC0", credit: "", size: 5457720, sum: "0169b537f8a562907eacba75bfa35ce645fa88f9f2e7da3b29aa35af8ac10bad", native: false },
    Voice { lang: "nl", name: "daan", who: "a man", licence: "CC BY 4.0", credit: "Dutch voice from the CML-TTS dataset (CC BY 4.0), openslr.org/146", size: 3884848, sum: "be6b053e504c8345a9832c1e3676f539304a2921c416b7140ec5ebb5f95016c4", native: true },
];

struct Tongue {
    code: &'static str,
    name: &'static str,
    folder: &'static str,
    model: (u64, &'static str),
    speller: (u64, &'static str),
    common: &'static str,
}

const TONGUES: [Tongue; 7] = [
    Tongue {
        code: "en",
        name: "English",
        folder: "",
        model: (0, ""),
        speller: (0, ""),
        common: "the and of to a in is it you your that for on with this are be at by from or an we our not have has can will all one no more get now every when what how who it's don't before after their they but was so just only out up if than its into over never new",
    },
    Tongue {
        code: "fr",
        name: "French",
        folder: "french",
        model: (219029196, "56366cfed6c25bfcd3bf4c61e66e06efaf52e78a5d06e1dcade1c588495bc699"),
        speller: (246403, "6211acffe9cb95172f71f0051f18e26ea305b2b32ea00b331ee976551c70887f"),
        common: "le la les un une des du de et est vous votre vos nous notre nos que qui dans pour sur avec pas plus ne ce cette ces son sa ses il elle on au aux en par chaque sans mais ou où tout toute tous toutes être avez avant après chez pendant jour jours je tu c'est aujourd'hui deux trois",
    },
    Tongue {
        code: "de",
        name: "German",
        folder: "german",
        model: (219029196, "9fe42605604832349e3f495177bde56b77ae8fee73b2ed4b63236092ccde7621"),
        speller: (245966, "2d77849811e3d1b6ae80e5b11b203f57e1847901104d8a0573b34f46f8dddb53"),
        common: "der die das und ist ein eine einen einem einer den dem des sie ihr ihre ihren wir unser unsere nicht mit für auf von zu zum zur im am bei aus nach vor noch alle jede jeden jeder jedes nur oder aber wird werden sich es ich du dein deine wie was ohne heute mehr kein keine über unter durch während drei",
    },
    Tongue {
        code: "es",
        name: "Spanish",
        folder: "spanish",
        model: (219029196, "c4988ff376692f2ab1e85b17350755b08f16e49c0b5f0de8b271efa9abd71de7"),
        speller: (246610, "9ade09bbdc64ab2b59952b90773fa0890b780ece4fd5aef0d36a00c6ad5f0531"),
        common: "el la los las un una unos unas de del y es en que tu tus su sus con para por no se lo al más este esta estos estas cada sin pero o todo toda todos todas nuestro nuestra nuestros antes después hoy día muy ya te mi está son como donde cuando nosotros sólo solo mientras dos tres",
    },
    Tongue {
        code: "it",
        name: "Italian",
        folder: "italian",
        model: (219029196, "16365c43eaabee9b222cd414d6a48f0976b4800a21fe5d55253f645eff7eeb1f"),
        speller: (246586, "4bc1c0d4d54f9480183e94c94cfabf74fd89b0912537d4ef607d1982c4a381ec"),
        common: "il lo la i gli le un uno una di del della dei delle dal dalla e è in che tuo tua tuoi tue suo sua con per non si al alla più questo questa questi ogni senza ma o tutto tutta tutti tutte nostro nostra nostri prima dopo oggi giorno ti mi sono come dove quando su sul sulla nel nella davanti mentre due tre",
    },
    Tongue {
        code: "pt",
        name: "Portuguese",
        folder: "portuguese",
        model: (219029196, "28e20f32515ba8bd0eaec69671f11f8921414fcdc375aa072fa09f46cc1057c5"),
        speller: (247014, "b33e269f7f042a763080d71ba087d74d2f6759674b238a723c028e436b1a25ab"),
        common: "o a os as um uma uns de do da dos das e é em no na nos nas que seu sua seus suas com para por não se ao à mais este esta cada sem mas ou todo toda todos todas nosso nossa nossos antes depois hoje dia você te são como onde quando pelo pela muito já enquanto dois duas três",
    },
    Tongue {
        code: "nl",
        name: "Dutch",
        folder: "dutch",
        model: (219029196, "59b5c3249ab05e8b5fcb0a296e9b0cb0c0a20da5e1fd28c04bb90b2175612aeb"),
        speller: (245206, "e6f610b98c427641b4ab0e1024dca7843e3d6b620871a14b204932e42c5a1736"),
        common: "de het een en is van je jouw jij uw we wij onze ons niet met voor op te zijn dat die dit deze in aan bij uit naar om nog al alle elk elke geen maar of wordt worden zich ik als wat hoe zonder vandaag meer over onder door tijdens terwijl eigen per drie hij zij ze er",
    },
];

const PROGRAM: &str = "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/";
const PIECES: &str = "https://huggingface.co/kyutai/pocket-tts-without-voice-cloning/resolve/a3055dcb533cf2ec90458008a01e7cef550bae2a/languages/";
const RECORDING: &str = "your own recording: <voice src=\"me.wav\" words=\"me.json\">";

fn program() -> Option<(&'static str, u64, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some(("pocket-tts-3.3.0-aarch64-apple-darwin.tar.gz", 7696220, "ee9ca6c7c000ee72c5846e3a8ba01d08f56636d94a614d2259c3f12b8fd69afa")),
        ("macos", "x86_64") => Some(("pocket-tts-3.3.0-x86_64-apple-darwin.tar.gz", 8376592, "f04baa94d4fc47a689cc9f11ca2b0ba869dc002f9e78e15d387c6ecaeb1d654b")),
        ("linux", "aarch64") => Some(("pocket-tts-3.3.0-aarch64-unknown-linux-gnu.tar.gz", 8172287, "2b9a727bffd86ea6d73370d675cbd91a7db118f11b7f5a60343c2d5da12b187a")),
        ("linux", "x86_64") => Some(("pocket-tts-3.3.0-x86_64-unknown-linux-gnu.tar.gz", 8641335, "9abff0aa138a804e44052952d8c3bdaae247fb267ca8f4b83fe178897d1a0559")),
        ("windows", "x86_64") => Some(("pocket-tts-3.3.0-x86_64-pc-windows-msvc.zip", 7914990, "98753041f2e65744b989776f87bccb93f1f574a08afe1890c5427ec94cd6309c")),
        _ => None,
    }
}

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
    let dir = file.parent().ok_or("no folder")?;
    fs::create_dir_all(dir).map_err(|e| format!("can't write to {}: {e}", dir.display()))?;
    let part = file.with_extension(format!("part{}", std::process::id()));
    let done = Command::new("curl").args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "--max-time", "1800", "--proto", "=https", "-o"]).arg(&part).arg(url).stderr(Stdio::piped()).output();
    let bad = |m: String| {
        let _ = fs::remove_file(&part);
        Err(m)
    };
    match done {
        Err(_) => return bad("curl was not found".into()),
        Ok(o) if !o.status.success() => return bad(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("the download failed").to_string()),
        Ok(_) => {}
    }
    let (mut hash, mut from, mut block) = (Sha256::new(), fs::File::open(&part).map_err(|e| e.to_string())?, vec![0; 1 << 20]);
    loop {
        match from.read(&mut block).map_err(|e| e.to_string())? {
            0 => break,
            n => hash.update(&block[..n]),
        }
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got != sum {
        return bad(format!("{url} is not the file that was tried (checksum {}… instead of {}…), so it was thrown away", &got[..12], &sum[..12]));
    }
    fs::rename(&part, file).map_err(|e| e.to_string())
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

fn spoken() -> Vec<&'static str> {
    let mut all: Vec<&str> = VOICES.iter().map(|v| v.lang).collect();
    all.dedup();
    all
}

pub fn choose(lang: Option<&str>, speaker: Option<&str>) -> Result<(String, String), String> {
    let offered = || VOICES.iter().map(|v| format!("{} ({})", v.name, v.lang)).collect::<Vec<_>>().join(", ");
    let code = lang.map(|l| l.trim().to_lowercase().split(['-', '_']).next().unwrap_or("").to_string()).filter(|l| !l.is_empty());
    if let Some(why) = speaker.and_then(barred) {
        return Err(format!("the voice \"{}\" is left out: {why}. Voices that may be used in any film: {}, {}. Or use {RECORDING}", speaker.unwrap_or(""), offered(), ENGLISH.join(", ")));
    }
    let known = speaker.and_then(|s| VOICES.iter().find(|v| v.name == s && code.as_deref().is_none_or(|c| c == v.lang)).or_else(|| VOICES.iter().find(|v| v.name == s)));
    let english = |s: &str| s.len() > 3 && s.as_bytes()[2] == b'_';
    match (code.as_deref(), speaker) {
        (None, None) => Ok(("en".into(), ENGLISH[0].into())),
        (_, Some(_)) if known.is_some() => known.map(|v| (v.lang.to_string(), v.name.to_string())).ok_or(String::new()),
        (_, Some(s)) if english(s) => Ok(("en".into(), s.into())),
        (_, Some(s)) => Err(format!("there is no voice called \"{s}\". English: {}. Others: {}", ENGLISH.join(", "), offered())),
        (Some("en"), None) => Ok(("en".into(), ENGLISH[0].into())),
        (Some(c), None) => match VOICES.iter().find(|v| v.lang == c) {
            Some(v) => Ok((v.lang.into(), v.name.into())),
            None => Err(format!("there is no built-in voice for lang=\"{c}\". Built in: en, {}. Use {RECORDING}, and `postyframes hear me.wav -o me.json` writes down its words", spoken().join(", "))),
        },
    }
}

fn barred(name: &str) -> Option<&'static str> {
    match name {
        "cosette" | "jean" => Some("its recording may only be used without earning money (CC BY-NC 4.0)"),
        "rafael" => Some("nobody has said where its recording comes from or what its licence is"),
        "juergen" => Some("the dataset its recording comes from was taken down, so its licence can't be checked"),
        _ => None,
    }
}

pub fn credits(speaker: &str) -> Vec<&'static str> {
    VOICES.iter().find(|v| v.name == speaker).map_or(vec![], |v| [MODEL, v.credit].into_iter().filter(|c| !c.is_empty()).collect())
}

pub fn digits(text: &str, lang: &str) -> Option<String> {
    let odd: Vec<String> = text.split_whitespace().filter(|w| lang != "en" && w.contains(|c: char| c.is_ascii_digit() || "€$£%&+=@".contains(c))).map(|w| format!("\"{}\"", w.trim_matches([',', '.', '!', '?', ':', ';']))).collect();
    if odd.is_empty() { None } else { Some(format!("the {} voice misreads digits and signs: {}. Write them as they are spoken, in words, and show the digits on screen", language(lang), odd.join(", "))) }
}

pub fn foreign(text: &str, lang: &str) -> Option<String> {
    let own = tongue(lang)?;
    let words: Vec<String> = text.to_lowercase().replace('’', "'").split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| w.chars().any(char::is_alphabetic)).map(str::to_string).collect();
    let far = words.iter().filter(|w| w.chars().any(|c| c.is_alphabetic() && c as u32 > 0x24f && !('\u{1e00}'..='\u{1eff}').contains(&c))).count();
    if far * 2 > words.len() {
        return Some(format!("{far} of its {} words are in letters that no built-in voice can read. Use {RECORDING}", words.len()));
    }
    let hits = |t: &Tongue| words.iter().filter(|w| t.common.split(' ').any(|c| c == *w)).count();
    let mine = hits(own);
    let (best, n) = TONGUES.iter().filter(|t| t.code != lang).map(|t| (t, hits(t))).max_by_key(|x| x.1)?;
    if n < mine + 2 || n < mine * 2 || n * 5 < words.len() {
        return None;
    }
    Some(format!("{n} of its {} words are common {} words and {mine} are {}, but the voice speaks {}. Write lang=\"{}\" on <film> or on this <voice>", words.len(), best.name, own.name, own.name, best.code))
}

struct Worker {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    said: Arc<Mutex<String>>,
}

static WORKERS: Mutex<Vec<(&'static str, Worker)>> = Mutex::new(vec![]);

struct Tool {
    name: &'static str,
    file: &'static str,
    code: &'static str,
}

const SPEAKER: Tool = Tool { name: "english", file: "voice.py", code: include_str!("../tools/voice.py") };
const LISTENER: Tool = Tool { name: "hearing", file: "hear.py", code: include_str!("../tools/hear.py") };

fn python(home: &Path) -> PathBuf {
    if cfg!(windows) { home.join("env").join("Scripts").join("python.exe") } else { home.join("env").join("bin").join("python") }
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
        c.args(["run", "-q"]);
        if std::env::var_os("PF_STORE").is_some() {
            for (key, folder) in [("UV_CACHE_DIR", "uv"), ("UV_PYTHON_INSTALL_DIR", "python"), ("HF_HOME", "models")] {
                if std::env::var_os(key).is_none() {
                    c.env(key, store.join(folder));
                }
            }
        }
        c
    };
    let mut child = run.arg(&script).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| format!("this needs \"uv\" (astral.sh/uv). Or use {RECORDING}"))?;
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
            let why = w.said.lock().map(|s| s.trim().lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" ")).unwrap_or_default();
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
    !["onnect", "resolve", "etwork", "ffline", "dns error", "cannot find", "LocalEntry", "ermission", "ead-only", "not permitted", "timed out", "ailed to fetch", "offline mode", "ailed to download"].iter().any(|w| why.contains(w))
}

fn use_python(tool: &Tool, dir: &Path, jobs: &[Value], what: &str, words: &str) -> Result<(), String> {
    ask(tool, dir, jobs).map_err(|why| if reachable(&why) { why } else { absent(what, words, why.lines().last().unwrap_or("").chars().take(200).collect::<String>().trim()) })
}

fn settings(folder: &Path) -> String {
    let path = |n: &str| json!(folder.join(n).to_string_lossy()).to_string();
    format!(
        "weights_path: {}\nreplace_characters: {{}}\nflow_lm:\n  insert_bos_before_voice: true\n  dtype: float32\n  flow: {{depth: 6, dim: 512}}\n  transformer: {{d_model: 1024, hidden_scale: 4, max_period: 10000, num_heads: 16, num_layers: 6}}\n  lookup_table: {{dim: 1024, n_bins: 4000, tokenizer: tokenizers, tokenizer_path: {}}}\nmimi:\n  dtype: float32\n  sample_rate: 24000\n  inner_dim: 32\n  outer_dim: 512\n  channels: 1\n  frame_rate: 12.5\n  seanet: {{dimension: 512, channels: 1, n_filters: 64, n_residual_layers: 1, ratios: [6, 5, 4], kernel_size: 7, residual_kernel_size: 3, last_kernel_size: 3, dilation_base: 2, pad_mode: constant, compress: 2}}\n  transformer: {{d_model: 512, num_heads: 8, num_layers: 2, layer_scale: 0.01, context: 250, dim_feedforward: 2048, input_dimension: 512, output_dimensions: [512]}}\n  quantizer: {{dimension: 32, output_dimension: 512}}\n",
        path("model.safetensors"),
        path("tokenizer.json")
    )
}

fn pocket(lang: &str, name: &str) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let t = tongue(lang).ok_or("no such language")?;
    let v = VOICES.iter().find(|v| v.lang == lang && v.name == name).ok_or("no such voice")?;
    let home = store()?.join("voice");
    let (pack, size, sum) = program().ok_or(format!("the {} voice does not run on this kind of computer. Use {RECORDING}", t.name))?;
    let engine = home.join("pocket-4.0.1").join(if cfg!(windows) { "pocket-tts.exe" } else { "pocket-tts" });
    let folder = home.join(lang);
    let (config, sample) = (folder.join("model.yaml"), folder.join(format!("{name}.safetensors")));
    let parts = [("model.safetensors", t.model), ("tokenizer.json", t.speller)];
    let whole = |f: &Path, n: u64| fs::metadata(f).is_ok_and(|m| m.len() == n);
    if !engine.exists() || !whole(&sample, v.size) || parts.iter().any(|p| !whole(&folder.join(p.0), p.1.0)) {
        let missing: u64 = parts.iter().map(|p| (folder.join(p.0), p.1.0)).chain([(sample.clone(), v.size)]).filter(|x| !whole(&x.0, x.1)).map(|x| x.1).sum();
        eprintln!("Fetching the {} voice {name}, once ({} MB)", t.name, missing.div_ceil(1_000_000));
        let get = || -> Result<(), String> {
            for (file, (size, sum)) in parts {
                piece(&folder.join(file), &format!("{PIECES}{}/{file}", t.folder), size, sum)?;
            }
            piece(&sample, &format!("{PIECES}{}/embeddings/{name}.safetensors", t.folder), v.size, v.sum)?;
            if !engine.exists() {
                let packed = home.join(pack);
                piece(&packed, &format!("{PROGRAM}{pack}"), size, sum)?;
                let open = home.join(format!("open{}", std::process::id()));
                fs::create_dir_all(&open).map_err(|e| e.to_string())?;
                let fine = Command::new("tar").arg("-xf").arg(&packed).arg("-C").arg(&open).status().is_ok_and(|s| s.success());
                let inner = fs::read_dir(&open).map_err(|e| e.to_string())?.flatten().map(|f| f.path()).find(|p| p.is_dir()).unwrap_or(open.clone());
                let place = engine.parent().ok_or("no folder")?;
                let moved = fine && (fs::rename(&inner, place).is_ok() || engine.exists());
                let _ = fs::remove_dir_all(&open);
                let _ = fs::remove_file(&packed);
                if !moved || !engine.exists() {
                    return Err(format!("{pack} could not be unpacked"));
                }
            }
            Ok(())
        };
        get().map_err(|why| absent(&format!("the {} voice", t.name), &format!("voice {lang}"), &why))?;
    }
    let text = settings(&folder);
    if fs::read_to_string(&config).ok().as_deref() != Some(&text) {
        fs::write(&config, text).map_err(|e| format!("can't write {}: {e}", config.display()))?;
    }
    Ok((engine, config, sample))
}

fn sayable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '"' | '“' | '”' | '„' | '«' | '»' | '(' | ')' | '[' | ']' | '¡' | '¿' => {}
            '’' | '‘' => out.push('\''),
            ';' | ':' => out.push(','),
            '–' | '—' => {
                while out.ends_with(' ') {
                    out.pop();
                }
                out.push(',');
            }
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn say(line: &Line, wav: &Path) -> Result<(), String> {
    let (engine, config, sample) = pocket(&line.lang, &line.speaker)?;
    let raw = wav.with_extension(format!("raw{}.wav", std::process::id()));
    let o = Command::new(engine).args(["generate", "-q", "--config"]).arg(config).arg("--voice").arg(sample).arg("--output-path").arg(&raw).arg(format!("--text={}", sayable(&line.text))).output().map_err(|e| format!("the voice did not start: {e}"))?;
    if !o.status.success() {
        let _ = fs::remove_file(&raw);
        return Err(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("the voice stopped").to_string());
    }
    if (line.speed - 1.0).abs() < 0.005 {
        return fs::rename(&raw, wav).map_err(|e| e.to_string());
    }
    let fine = Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&raw).args(["-af", &format!("atempo={}", line.speed)]).arg(wav).status().is_ok_and(|s| s.success());
    let _ = fs::remove_file(&raw);
    if fine { Ok(()) } else { Err("ffmpeg could not change the speed of the voice".into()) }
}

pub fn kept(dir: &Path, l: &Line) -> (PathBuf, PathBuf) {
    let key = if l.lang == "en" { format!("1|{}|{}|{}", l.speaker, l.speed, l.text) } else { format!("pocket-4.0.1|{}|{}|{}|{}", l.lang, l.speaker, l.speed, l.text) };
    let k = format!("{:016x}", crate::film::hash(key.as_bytes()));
    (dir.join(format!("{k}.wav")), dir.join(format!("{k}.json")))
}

pub fn make(dir: &Path, lines: &[Line], listen: bool) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let dir = dir.join("voice");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let files: Vec<(PathBuf, PathBuf)> = lines
        .iter()
        .map(|l| kept(&dir, l))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let new: Vec<(&Line, &(PathBuf, PathBuf))> = lines.iter().zip(&files).filter(|(_, f)| !(f.0.exists() && f.1.exists()) && seen.insert(f.1.clone())).collect();
    let (english, others): (Vec<_>, Vec<_>) = new.into_iter().partition(|x| x.0.lang == "en");
    let many = |n: usize| format!("{n} line{}", if n == 1 { "" } else { "s" });
    if !english.is_empty() {
        eprintln!("Making the English voice for {}{}", many(english.len()), first(&SPEAKER, "it"));
        let jobs: Vec<Value> = english.iter().map(|(l, f)| json!({"speaker": l.speaker, "text": l.text, "speed": l.speed, "wav": f.0, "json": f.1})).collect();
        use_python(&SPEAKER, &dir, &jobs, "the English voice", "voice en").map_err(|m| format!("the voice could not be made: {m}"))?;
    }
    if !others.is_empty() {
        for (l, _) in &others {
            pocket(&l.lang, &l.speaker)?;
        }
        eprintln!("Making the voice for {}", many(others.len()));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let failed = Mutex::new(None);
        std::thread::scope(|s| {
            for _ in 0..others.len().min(3) {
                s.spawn(|| {
                    while let Some((l, f)) = others.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let made = say(l, &f.0).and_then(|_| sound::measure(&f.0)).and_then(|long| fs::write(&f.1, json!({"words": [], "length": long}).to_string()).map_err(|e| e.to_string()));
                        if let (Err(m), Ok(mut x)) = (made, failed.lock()) {
                            x.get_or_insert(format!("the voice \"{}\" could not say \"{}\": {m}", l.speaker, l.text));
                        }
                    }
                });
            }
        });
        if let Some(m) = failed.into_inner().ok().flatten() {
            return Err(m);
        }
    }
    if listen {
        let mut seen = std::collections::HashSet::new();
        let jobs: Vec<Value> = lines
            .iter()
            .zip(&files)
            .filter(|(l, f)| l.lang != "en" && sound::list(&f.1).is_ok_and(|w| w.is_empty()) && seen.insert(f.1.clone()))
            .map(|(l, f)| json!({"sound": f.0, "json": f.1, "media": sound::MEDIA, "text": l.text, "language": l.lang}))
            .collect();
        if !jobs.is_empty() {
            eprintln!("Listening for the time of each word in {}{}", many(jobs.len()), first(&LISTENER, "the speech model"));
            let lang = lines.iter().find(|l| l.lang != "en").map_or("en", |l| l.lang.as_str());
            use_python(&LISTENER, &dir, &jobs, "the speech model that finds the time of each word", &format!("voice {lang}"))?;
        }
    }
    Ok(files)
}

pub fn listen(job: Value, dir: &Path) -> Result<(), String> {
    use_python(&LISTENER, dir, &[job], "the speech model that hears words", "voice hearing")
}

fn first(tool: &Tool, what: &str) -> String {
    if store().is_ok_and(|s| s.join("voice").join(tool.name).join("tried").exists()) { String::new() } else { format!(". The first time also downloads {what}") }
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
    let env = home.join("env").to_string_lossy().to_string();
    uv(&["venv", "-q", "--clear", "--python", "3.12", "--python-preference", "only-managed", &env], &[])?;
    let work = uv(&["pip", "install", "-q", "--exclude-newer", until, "--python", &ready.to_string_lossy()], &needs);
    if let Err(m) = work {
        let _ = fs::remove_dir_all(home.join("env"));
        return Err(m);
    }
    let script = home.join(tool.file);
    fs::write(&script, tool.code).map_err(|e| e.to_string())?;
    let mut run = Command::new(&ready).arg(&script).env("HF_HOME", store.join("models")).env_remove("HF_HUB_CACHE").env_remove("HF_HUB_OFFLINE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    writeln!(run.stdin.take().ok_or("no input")?, "{}", json!({"get": ENGLISH})).map_err(|e| e.to_string())?;
    let o = run.wait_with_output().map_err(|e| e.to_string())?;
    if !String::from_utf8_lossy(&o.stdout).contains("\"ok\"") {
        let _ = fs::remove_dir_all(home.join("env"));
        return Err(format!("{} {}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("")).trim().to_string());
    }
    fs::write(&mark, want).map_err(|e| e.to_string())
}

pub fn fetch(wanted: &[String]) -> Result<String, String> {
    let all: Vec<&str> = std::iter::once("en").chain(spoken()).collect();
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
            eprintln!("Fetching the English voice (about 1.3 GB with its libraries)");
            install(&SPEAKER).map_err(|m| failed("the English voice".into(), m))?;
            out += &format!("en  {}\n", ENGLISH.join(", "));
        }
        for v in VOICES.iter().filter(|v| v.lang == code) {
            pocket(v.lang, v.name)?;
            out += &format!("{}  {} ({}, {}{})\n", v.lang, v.name, v.who, v.licence, if v.native { "" } else { ", with an accent" });
        }
    }
    eprintln!("Fetching the speech model that finds the time of each word (about 0.4 GB with its libraries)");
    install(&LISTENER).map_err(|m| failed("the speech model".into(), m))?;
    let _ = fs::remove_dir_all(place.join("voice").join("uv"));
    Ok(format!("{out}In {}. These voices now work without network, and nothing is written there. {}", place.display(), if std::env::var_os("PF_STORE").is_some() { "Keep PF_STORE set to this folder when films are made." } else { "Set PF_STORE to use another folder." }))
}

pub fn list() -> String {
    let mut out = String::from("Voices. Choose by language: <film lang=\"fr\"> or <voice lang=\"fr\">, or by name: <voice speaker=\"estelle\">.\n\n");
    out += &format!("  en  {:<44} Kokoro, Apache 2.0\n", ENGLISH.join(", "));
    for v in &VOICES {
        out += &format!("  {}  {:<44} Pocket TTS, model CC BY 4.0, voice {}{}\n", v.lang, format!("{} ({})", v.name, v.who), v.licence, if v.native { "" } else { ". Not a native speaker: expect an accent, and let somebody who speaks it listen" });
    }
    out += &format!("\nEvery film with a voice other than English owes this line, in its description or its end: {MODEL}\n");
    for v in VOICES.iter().filter(|v| !v.credit.is_empty()) {
        out += &format!("With {} also: {}\n", v.name, v.credit);
    }
    out + "`check` and `render` print the credits a film owes.\nAnother language: record it, <voice src=\"me.wav\" words=\"me.json\">; `postyframes hear me.wav -o me.json` writes down its words.\nWithout network: run `postyframes fetch voice fr` during setup (`fetch voice` for all). PF_STORE sets the folder.\n"
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_language_or_a_name_picks_the_voice() {
        let pick = |l, s| choose(l, s).map(|x| format!("{} {}", x.0, x.1));
        assert_eq!(pick(None, None).unwrap(), "en af_heart");
        assert_eq!(pick(Some("pt-BR"), None).unwrap(), "pt giovanni");
        assert_eq!(pick(None, Some("giovanni")).unwrap(), "it giovanni");
        assert_eq!(pick(Some("pt"), Some("lola")).unwrap(), "pt lola");
        assert_eq!(pick(Some("de"), Some("af_bella")).unwrap(), "en af_bella");
        assert!(pick(Some("ar"), None).unwrap_err().contains("me.json"));
        assert!(credits("af_heart").is_empty() && credits("daan").len() == 2 && credits("lola").len() == 1);
    }

    #[test]
    fn marks_the_voice_cannot_read_are_replaced() {
        assert_eq!(sayable("«Bonjour» – dit-elle ; voilà : l’été"), "Bonjour, dit-elle , voilà , l'été");
    }
}
