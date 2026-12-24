use std::{
    fs,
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
    if out.status.success() { Ok((start.elapsed().as_secs_f64(), said)) } else { Err(said.trim().to_string()) }
}

fn far(a: &Path, b: &Path) -> Result<(f64, u8, f64), String> {
    let read = |p: &Path| image::open(p).map(|x| x.to_rgb8().into_raw()).map_err(|e| e.to_string());
    let (a, b) = (read(a)?, read(b)?);
    let all: Vec<u8> = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).collect();
    let n = all.len().max(1) as f64;
    Ok((all.iter().map(|v| *v as f64).sum::<f64>() / n, all.iter().copied().max().unwrap_or(0), all.iter().filter(|v| **v > 8).count() as f64 / n * 100.0))
}

pub fn chip() -> Result<String, String> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut said = format!("PostyFrames {}, {} {}, {cores} processor threads\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    crate::world::chip::on();
    let (way, name) = crate::world::chip::told();
    said += &format!("Graphics chip: {name}\n");
    if way.is_empty() {
        return Ok(said + "3D is drawn by the processor on this machine. Nothing is wrong with your films; they only take longer.\n");
    }
    let home = std::env::temp_dir().join(format!("postyframes-chip-{}", std::process::id()));
    fs::create_dir_all(&home).map_err(|e| format!("can't make {}: {e}", home.display()))?;
    let made = compare(way, &home);
    let _ = fs::remove_dir_all(&home);
    Ok(said + &made?)
}

fn compare(way: &str, home: &Path) -> Result<String, String> {
    fs::write(home.join("f.html"), crate::render::TRIAL).map_err(|e| e.to_string())?;
    let mut said = String::new();
    let mut took = vec![];
    for (how, name) in [(way, "chip"), ("processor", "processor")] {
        let _ = fs::remove_dir_all(home.join(".postyframes"));
        match run(how, &["render", "f.html", "-o", &format!("{name}.mp4")], home) {
            Ok((s, text)) => {
                let true_way = text.contains(if name == "chip" { "3D by the graphics chip" } else { "3D by the processor" });
                let times = text.lines().find(|l| l.starts_with("Times: ")).unwrap_or_default();
                said += &format!("5 s film, 1280 x 720, 150 frames, by the {name}: {s:.1} s{}\n  {times}\n", if true_way { "" } else { ", BUT THE CHIP FAILED and the processor drew it" });
                took.push(s);
            }
            Err(e) => said += &format!("5 s film by the {name} was not made: {}\n", e.lines().last().unwrap_or_default()),
        }
    }
    if let [a, b] = took[..] {
        said += &format!("Chip against processor: {:.1} times as fast, all steps together\n", b / a);
    }
    said += "Picture difference, chip against processor, in steps of 0 to 255:\n";
    for (at, what) in PARTS {
        let [a, b] = [(way, "a.png"), ("processor", "b.png")].map(|(how, png)| run(how, &["still", "f.html", "--at", at, "--big", "-o", png], home).map(|_| home.join(png)));
        let (mean, most, many) = far(&a?, &b?)?;
        said += &format!("  {what}: mean {mean:.3}, largest {most}, {many:.3}% differ by more than 8\n");
    }
    said += "Send this text to https://github.com/xhusnain/postyframes/issues: it says how your chip does. It holds no names or paths of yours.\n";
    Ok(said)
}
