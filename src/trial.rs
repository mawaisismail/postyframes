use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

const PARTS: [(&str, &str); 5] = [("0.5", "floor, metal, shadows"), ("1.5", "lamps, flame, sparks"), ("2.5", "see-through, reflections"), ("3.5", "sea, snow, haze"), ("4.5", "printed label, plant, words")];

fn run(way: &str, args: &[&str], home: &Path) -> Result<(f64, String), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let start = Instant::now();
    let out = Command::new(me).current_dir(home).env("PF_DRAW", way).env("PF_TIMES", "1").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        return Ok((start.elapsed().as_secs_f64(), said));
    }
    let why = said.lines().rev().find(|l| l.starts_with("error")).unwrap_or("it broke off without a reason, as when a driver takes the program down");
    Err(format!("{why} ({}, after {:.0} s)", out.status, start.elapsed().as_secs_f64()))
}

fn far(a: &Path, b: &Path) -> Result<(f64, u8, f64), String> {
    let read = |p: &Path| image::open(p).map(|x| x.to_rgb8().into_raw()).map_err(|e| e.to_string());
    let (a, b) = (read(a)?, read(b)?);
    let all: Vec<u8> = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).collect();
    let n = all.len().max(1) as f64;
    Ok((all.iter().map(|v| *v as f64).sum::<f64>() / n, all.iter().copied().max().unwrap_or(0), all.iter().filter(|v| **v > 8).count() as f64 / n * 100.0))
}

fn say(text: &str) {
    print!("{text}");
    let _ = std::io::stdout().flush();
}

pub fn chip() -> Result<(), String> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    say(&format!("PostyFrames {}, {} {}, {cores} processor threads\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    crate::world::chip::on();
    let (way, name) = crate::world::chip::told();
    say(&format!("Graphics chip: {name}\n"));
    if way.is_empty() {
        say("3D is drawn by the processor on this machine. Nothing is wrong with your films; they only take longer.\n");
        return Ok(());
    }
    let home = std::env::temp_dir().join(format!("postyframes-chip-{}", std::process::id()));
    fs::create_dir_all(&home).map_err(|e| format!("can't make {}: {e}", home.display()))?;
    let made = compare(way, &home);
    let _ = fs::remove_dir_all(&home);
    made
}

fn compare(way: &str, home: &Path) -> Result<(), String> {
    fs::write(home.join("f.html"), crate::render::TRIAL).map_err(|e| e.to_string())?;
    let mut took = vec![];
    for (how, name) in [(way, "chip"), ("processor", "processor")] {
        let _ = fs::remove_dir_all(home.join(".postyframes"));
        match run(how, &["render", "f.html", "-o", &format!("{name}.mp4")], home) {
            Ok((s, text)) => {
                let true_way = text.contains(if name == "chip" { "3D by the graphics chip" } else { "3D by the processor" });
                let times = text.lines().find(|l| l.starts_with("Times: ")).unwrap_or_default();
                say(&format!("5 s film, 1280 x 720, 150 frames, by the {name}: {s:.1} s{}\n  {times}\n", if true_way { "" } else { ", BUT THE CHIP FAILED and the processor drew it" }));
                took.push(s);
            }
            Err(e) => say(&format!("5 s film by the {name} was not made: {e}\n")),
        }
    }
    if let [a, b] = took[..] {
        say(&format!("Chip against processor: {:.1} times as fast, all steps together\n", b / a));
    }
    say("Picture difference, chip against processor, in steps of 0 to 255:\n");
    for (at, what) in PARTS {
        let [a, b] = [(way, "a.png"), ("processor", "b.png")].map(|(how, png)| run(how, &["still", "f.html", "--at", at, "--big", "-o", png], home).map(|(_, said)| (home.join(png), said.contains("The graphics chip stopped"))));
        let line = a.and_then(|a| b.map(|b| (a, b))).and_then(|(a, b)| Ok((far(&a.0, &b.0)?, a.1)));
        say(&match line {
            Ok(((mean, most, many), failed)) => format!("  {what}: mean {mean:.3}, largest {most}, {many:.3}% differ by more than 8{}\n", if failed { ", BUT THE CHIP FAILED and the processor drew it" } else { "" }),
            Err(e) => format!("  {what}: not made: {e}\n"),
        });
    }
    say("Send this text to https://github.com/xhusnain/postyframes/issues: it says how your chip does. It holds no names or paths of yours.\n");
    Ok(())
}
