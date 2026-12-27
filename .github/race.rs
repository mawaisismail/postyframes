use std::{fs, io::Write, os::unix::process::CommandExt, path::Path, process::Command, sync::atomic::*, time::*};

fn holders(p: &Path) -> String {
    let mut out = vec![];
    for e in fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        for f in fs::read_dir(e.path().join("fd")).into_iter().flatten().flatten() {
            if fs::read_link(f.path()).is_ok_and(|l| l == p) {
                let stat = fs::read_to_string(e.path().join("stat")).unwrap_or_default();
                let parent = stat.rsplit(')').next().unwrap_or("").split_whitespace().nth(1).unwrap_or("?").to_string();
                let flags = fs::read_to_string(e.path().join("fdinfo").join(f.file_name())).unwrap_or_default().lines().find(|l| l.starts_with("flags")).unwrap_or("").to_string();
                out.push(format!("pid {pid} parent {parent} {flags}"));
            }
        }
    }
    format!("this process {}; the copy is open in: {}", std::process::id(), if out.is_empty() { "nobody any more".into() } else { out.join(", ") })
}

fn copy(way: &str, own: &Path, to: &Path) {
    if way == "cp" { assert!(Command::new("cp").arg(own).arg(to).status().unwrap().success()) } else { fs::copy(own, to).unwrap(); }
}

fn main() {
    let d = std::env::temp_dir().join("race");
    fs::create_dir_all(&d).unwrap();
    if std::env::args().nth(1).as_deref() == Some("quit") { return }
    let own = d.join("own");
    fs::copy(std::env::current_exe().unwrap(), &own).unwrap();
    if std::env::args().nth(1).as_deref() == Some("quit") { return }
    fs::File::options().append(true).open(&own).unwrap().write_all(&vec![0u8; 46_000_000]).unwrap();

    let p = d.join("held");
    let open = fs::File::create(&p).unwrap();
    std::thread::scope(|s| {
        s.spawn(|| { let mut c = Command::new("true"); unsafe { c.pre_exec(|| Ok(std::thread::sleep(Duration::from_millis(1500)))) }; c.status().unwrap(); });
        std::thread::sleep(Duration::from_millis(300));
        (&open).write_all(&fs::read(&own).unwrap()).unwrap();
        fs::set_permissions(&p, fs::metadata(&own).unwrap().permissions()).unwrap();
        drop(open);
        println!("1. a child is between fork and exec: {:?}", Command::new(&p).arg("quit").status().map_err(|e| e.kind()));
        println!("   {}", holders(&p));
        std::thread::sleep(Duration::from_millis(1800));
        println!("   the child has started its program: {:?}", Command::new(&p).arg("quit").status().map_err(|e| e.kind()));
        println!("   {}", holders(&p));
    });

    for (way, slow) in [("fs::copy", false), ("cp", false), ("fs::copy", true), ("cp", true)] {
        let (done, started) = (AtomicBool::new(false), AtomicUsize::new(0));
        let (mut busy, mut other, mut tries, mut seen) = (0, 0, 0, vec![]);
        std::thread::scope(|s| {
            for _ in 0..8 { s.spawn(|| while !done.load(Ordering::Relaxed) {
                let mut c = Command::new("true");
                if slow { unsafe { c.pre_exec(|| Ok(std::thread::sleep(Duration::from_millis(20)))) }; } else { c.current_dir("/"); }
                c.status().unwrap(); started.fetch_add(1, Ordering::Relaxed);
            }); }
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(60) {
                let p = d.join(format!("c{tries}")); tries += 1;
                copy(way, &own, &p);
                match Command::new(&p).arg("quit").status() {
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => { busy += 1; if seen.len() < 3 { seen.push(holders(&p)) } }
                    Err(e) => { other += 1; println!("{e}") }
                }
                fs::remove_file(p).unwrap();
            }
            done.store(true, Ordering::Relaxed);
        });
        println!("2. {way}, 8 threads starting programs{}: {busy} busy, {other} other errors of {tries} copies, beside {} starts", if slow { ", each 20 ms between fork and exec" } else { "" }, started.load(Ordering::Relaxed));
        seen.iter().for_each(|s| println!("   {s}"));
    }
}
