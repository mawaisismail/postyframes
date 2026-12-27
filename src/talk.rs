use crate::{clip, face, film, hear, past, sound, trim, watch};
use std::path::{Path, PathBuf};

pub fn is(file: &str) -> bool {
    let low = file.to_ascii_lowercase();
    ["mp4", "mov", "webm", "mkv", "m4v", "mp3", "wav", "m4a", "aac", "flac", "ogg"].iter().any(|e| low.ends_with(&format!(".{e}")))
}

fn stage(w: f64, h: f64) -> (u32, u32) {
    let k = (1920.0 / w.max(h)).min(1080.0 / w.min(h));
    let even = |v: f64| ((v * k / 2.0).round() as u32 * 2).max(2);
    let own = (even(w), even(h));
    [(1080u32, 1920u32), (1920, 1080), (1080, 1080)].into_iter().find(|s| s.0.abs_diff(own.0) <= 10 && s.1.abs_diff(own.1) <= 10).unwrap_or(own)
}

fn listed(rests: &[trim::Rest]) -> String {
    let all: Vec<String> = rests.iter().map(|r| format!("{:.2}s-{:.2}s", r.from, r.to)).collect();
    all.chunks(5).map(|c| c.join(" | ")).collect::<Vec<_>>().join(" |\n      ")
}

const RATE: usize = 8000;

fn wave(file: &Path) -> Vec<f32> {
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-i"]).arg(file).args(["-map", "0:a:0", "-af", &format!("highpass=f=90,lowpass=f=1500,aresample={RATE}:async=1:first_pts=0"), "-ac", "1", "-f", "f32le", "-"]).output();
    made.map_or(vec![], |o| o.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

fn tuned(wave: &[f32], from: f64, to: f64) -> bool {
    let at = |t: f64| ((t * RATE as f64) as usize).min(wave.len());
    let alike = |part: &[f32], lag: usize| {
        let (a, b) = (&part[lag..], &part[..part.len() - lag]);
        let power = |x: &[f32]| x.iter().map(|v| (v * v) as f64).sum::<f64>();
        a.iter().zip(b).map(|(x, y)| (x * y) as f64).sum::<f64>() / (power(a) * power(b)).sqrt().max(1e-12)
    };
    let (mut sung, mut all) = (0, 0);
    for part in wave[at(from)..at(to)].as_chunks::<1200>().0 {
        let first = (8..400).find(|lag| alike(part, *lag) < 0.3).unwrap_or(400);
        let best = (first..400).map(|lag| alike(part, lag)).fold(0.0, f64::max);
        let mains = alike(part, RATE / 50).max(alike(part, RATE / 60));
        all += 1;
        sung += usize::from(best > 0.6 && mains < 0.9 * best);
    }
    all > 0 && sung * 2 > all
}

struct Known {
    words: Vec<trim::Word>,
    list: Option<String>,
    missing: Option<String>,
}

fn known(file: &Path, dir: &Path, name: &str) -> Result<Known, String> {
    let list = file.with_extension("json");
    if list.exists() {
        let words = sound::list(&list).map_err(|m| format!("{} lies beside the clip but holds no list of its words: {m}. Write it again with: postyframes hear {} -o {}", list.display(), file.display(), list.display()))?;
        return Ok(Known { words, list: Path::new(name).with_extension("json").to_str().map(str::to_string), missing: None });
    }
    let cache = dir.join(".postyframes");
    if let Some(m) = sound::unheard(dir, &cache, name) {
        return Ok(Known { words: vec![], list: None, missing: Some(m) });
    }
    Ok(Known { words: sound::heard(dir, &cache, name)?.words, list: None, missing: None })
}

pub fn start(file: &Path, out: Option<&str>, size: Option<(u32, u32)>) -> Result<String, String> {
    let shown = file.display();
    if !file.is_file() {
        return Err(format!("can't read {shown}: there is no such file"));
    }
    let long = sound::length(file)?;
    let (w, h) = clip::shape(file).ok_or(format!("{shown} has no picture. start makes a film of a clip in which someone is seen speaking. For a sound file write a film with <voice src=\"…\">: postyframes guide sound"))?;
    if hear::silent(file) {
        return Err(format!("{shown} has no sound track, so there are no pauses and no words to go by. To show it in a film: <video src=\"…\"/>, postyframes guide sound"));
    }
    let beside = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let out = out.map_or_else(|| file.with_file_name("film.html"), PathBuf::from);
    if out.exists() {
        return Err(format!("{} is already there. Give another name with -o, or remove it first", out.display()));
    }
    let dir = out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let whole = |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("can't read {}: {e}", p.display()));
    let name = dir.is_dir().then(|| whole(dir)).transpose()?.and_then(|d| whole(file).ok()?.strip_prefix(d).ok().map(|p| p.to_string_lossy().replace('\\', "/")));
    let name = name.ok_or(format!("a film only uses files in its own folder, and {shown} is not in the folder of {}. Write it beside the clip: -o {}", out.display(), beside.join("film.html").display()))?;
    let known = known(file, dir, &name)?;
    if known.missing.is_none() && known.words.is_empty() {
        return Err(format!("nobody is heard speaking in {shown}, so no film was written. To show the clip in a film: <video src=\"{name}\" volume=\"1\"/>"));
    }
    let loud = trim::loud(file, &known.words)?;
    let turns: Vec<f64> = watch::watch(file).map(|w| w.seen.into_iter().filter(|s| s.kind == watch::Kind::Big).map(|s| s.from).collect()).unwrap_or_default();
    let rests = {
        let wave = wave(file);
        trim::rests(&known.words, &loud, &turns, |a, b| tuned(&wave, a, b))
    };

    let own = stage(w, h);
    let (fw, fh) = size.unwrap_or(own);
    let group = face::group(file, 0.0, long);
    let seen = group.map(|g| g.0);
    let cropped = group.is_some_and(|g| g.2 > 1 && g.0.w * w * (fh as f64 / h) > fw as f64 * 0.85);
    let across = group.map(|g| if cropped { g.1 } else { g.0 }).and_then(|f| {
        let (stage, wide) = (fw as f64, w * (fh as f64 / h));
        (wide > stage * 1.02).then(|| (((stage / 2.0 - (f.x + f.w / 2.0) * wide) / (stage - wide)).clamp(0.0, 1.0) * 100.0).round())
    });
    let spot = across.map_or(String::new(), |x| format!("; object-position: {x}% 50%"));
    let inner = rests.out.iter().any(|r| r.from > 0.0 && r.to < long);
    let large = (fw as f64 / w).max(fh as f64 / h);
    let near = seen.filter(|_| !cropped).map_or(0.0, |f| {
        let room = if fh as f64 > fw as f64 * 1.2 { 0.37 } else { 0.45 };
        let fits = (room * fh as f64 / (f.h * h * large)).min(0.5 * fw as f64 / (f.w * w * large));
        (fits.min(2.0 / large).min(1.3) * 100.0).floor() / 100.0
    });
    let close = if near >= 1.12 && inner { format!(" punch=\"{near} face\"") } else { String::new() };
    let fps = clip::rate(file).map_or(30, |r| r.round().clamp(24.0, 60.0) as u32);
    let attr = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let words = known.list.as_ref().map_or(String::new(), |l| format!(" words=\"{}\"", attr(l)));
    let drop = if rests.out.is_empty() && known.words.is_empty() { String::new() } else { format!("\n    drop=\"{}\"", listed(&rests.out)) };
    let captions = if known.words.is_empty() { "" } else { "\n  <captions/>" };
    let text = format!("<film width=\"{fw}\" height=\"{fh}\" fps=\"{fps}\">\n<scene id=\"talk\" duration=\"video\">\n  <video id=\"clip\" src=\"{}\"{words} volume=\"1\"{close}{drop}\n    style=\"position: absolute; left: 0px; top: 0px; width: {fw}px; height: {fh}px; object-fit: cover{spot}\"/>{captions}\n</scene>\n</film>\n", attr(&name));
    film::room_for(&out)?;
    std::fs::write(&out, text).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    past::start(&out, file);

    let gone: f64 = rests.out.iter().map(|r| r.to - r.from).sum();
    let mut said = format!("Wrote {}: {fw}×{fh}, {:.1} s of the {long:.1} s of {shown}. The clip itself is unchanged.\n", out.display(), long - gone);
    if !rests.out.is_empty() {
        said += &format!("Taken out: {} pause{}, {gone:.1} s. To put one back, delete it from drop=\"…\" in the film:\n", rests.out.len(), if rests.out.len() == 1 { "" } else { "s" });
        for r in &rests.out {
            let place = match (r.before.is_empty(), r.after.is_empty()) {
                (true, true) => String::new(),
                (true, false) => format!("  before \"{}\"", r.after),
                (false, true) => format!("  after \"{}\"", r.before),
                (false, false) => format!("  between \"{}\" and \"{}\"", r.before, r.after),
            };
            said += &format!("  {:.2}s-{:.2}s  {:.1} s{place}\n", r.from, r.to, r.to - r.from);
        }
        said += &format!("At each cut at least {:.1} s of rest stays, half after the last sound and half before the next, so that a word can fade and the speaker can breathe; a breath before a word stays whole. Pauses under {} s were left alone\n", trim::REST * 2.0, trim::LONG);
    }
    for (a, b, why) in &rests.left {
        said += &format!("Left in: the pause {a:.2}s-{b:.2}s, because {why}\n");
    }
    if let Some(why) = &rests.why {
        said += &format!("No pause was taken out: {why}\n");
    }
    said += "Only the sound was judged, and changes of the whole picture. What someone does or shows without a word was not looked at: postyframes facts lists each cut, postyframes sheet shows it\n";
    match &known.missing {
        Some(m) => said += &format!("No captions, because {m}. Then write <captions/> under the <video>. Whether someone speaks was not judged either\n"),
        None => {
            let hints = trim::hints(&known.words, Some(&loud));
            if !hints.is_empty() {
                said += &format!("Not cut, only suggested. Add what is in drop=\"…\" to the drop of the film, with | between:\n{hints}");
            }
        }
    }
    said += &match (seen.is_some(), close.is_empty()) {
        (true, false) => format!("Close-ups:{close} comes closer to the face at a cut and goes back at a later one, at least 4 s apart. Without it the picture stays as it is\n"),
        (true, true) if cropped => "No close-ups: several people, and not all of them fit into this shape\n".to_string(),
        (true, true) if inner && large * 1.12 > 2.0 => format!("No close-ups: the clip is already drawn {large:.1} times its own size, so closer it would look soft\n"),
        (true, true) if inner => "No close-ups: the face is already large, closer it would touch the edge or the captions\n".to_string(),
        (true, true) => String::new(),
        _ => "No close-ups: no face was found, which is no proof that there is none. punch=\"1.3 40% 30%\" comes closer to a place in the picture at the cuts\n".to_string(),
    };
    let (clip, stage) = (w / h, fw as f64 / fh as f64);
    if size.is_some() && (clip / stage - 1.0).abs() > 0.02 {
        said += &if let Some(x) = across { format!("The clip is cropped to fit {fw}×{fh}, around the face: object-position: {x}% 50%, one place for the whole clip. {}Look at it with postyframes sheet {}\n", if cropped { format!("{} FACES WERE FOUND AND ONLY ONE FITS: whoever stands beside it is not seen, also when they speak. Without --size all stay in the picture. ", group.map_or(0, |g| g.2)) } else { String::new() }, out.display()) } else { format!("The clip is cropped around its middle to fit {fw}×{fh}. No face was found to go by: look at it with postyframes sheet {}\n", out.display()) };
    } else if size.is_none() && clip > 0.8 {
        said += "For a phone: --size 1080x1920. The clip is then cropped around the face, or its middle if none is found, so look whether the speaker is still in the picture\n";
    }
    let o = out.display();
    said += &format!("Next: postyframes check {o}, look at it with postyframes sheet {o}, then postyframes render {o} -o film.mp4\n");
    Ok(said)
}
