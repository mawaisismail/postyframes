use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus},
    sync::{Once, OnceLock, mpsc},
    time::Duration,
};

const NOTE: &str = "PF_GUARD";
const LINE: &str = "PF_GUARD_LINE";
const FELL: &str = "PF_FELL";
const FROZE: &str = "froze: ";
const DONE: &str = "done: ";
const FILE: &str = "file: ";
const PAUSE: Duration = Duration::from_millis(300);

static OWN: OnceLock<PathBuf> = OnceLock::new();
static ALONE: OnceLock<()> = OnceLock::new();

pub fn write(line: &str) {
    if let Some(p) = OWN.get() {
        let _ = fs::OpenOptions::new().append(true).open(p).and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    }
}

pub fn file(p: &Path) {
    if OWN.get().is_some() {
        write(&format!("{FILE}{}", std::path::absolute(p).unwrap_or(p.into()).display()));
    }
}

pub fn watched() -> bool {
    OWN.get().is_some()
}

pub fn froze(why: &str) -> ! {
    write(&format!("{FROZE}{why}"));
    std::process::abort()
}

pub fn fell() -> Option<String> {
    std::env::var(FELL).ok()
}

pub fn done(code: u8) -> u8 {
    write(&format!("{DONE}{code}"));
    code
}

fn args() -> Vec<String> {
    std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect()
}

pub fn film() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let Some(p) = args().iter().skip(1).map(PathBuf::from).find(|p| p.is_file()).and_then(|p| p.canonicalize().ok()) else { return 0 };
    let passing = std::env::temp_dir().canonicalize().is_ok_and(|t| p.parent().and_then(Path::parent) == Some(&t));
    if passing { fs::read(&p).unwrap_or_default().hash(&mut h) } else { p.hash(&mut h) }
    h.finish()
}

fn solid(args: &[String]) -> bool {
    let command = args.first().map_or("", |a| a.as_str());
    let apart = command == "render" && args.iter().any(|a| ["--on", "--part", "--light"].contains(&a.as_str()));
    let off = std::env::var("PF_DRAW").is_ok_and(|v| ["processor", "plain", "no-chip"].contains(&v.as_str()));
    ["render", "still", "look", "sheet"].contains(&command) && !apart && !off && args.iter().filter(|a| a.ends_with(".html")).filter_map(|f| fs::read_to_string(f).ok()).any(|t| t.contains("<world"))
}

#[cfg(unix)]
fn leave() -> ! {
    unsafe { libc::_exit(1) }
}

#[cfg(not(unix))]
fn leave() -> ! {
    std::process::exit(1)
}

#[cfg(unix)]
fn signal(how: &ExitStatus) -> Option<i32> {
    std::os::unix::process::ExitStatusExt::signal(how)
}

#[cfg(unix)]
fn crashed(how: &ExitStatus) -> Option<String> {
    signal(how).filter(|s| [libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL, libc::SIGTRAP, libc::SIGFPE, libc::SIGSYS].contains(s)).map(|s| format!("signal {s}"))
}

#[cfg(not(unix))]
fn crashed(how: &ExitStatus) -> Option<String> {
    const STOPPED: u32 = 0xC000_013A;
    how.code().map(|c| c as u32).filter(|c| *c >= 0xC000_0000 && *c != STOPPED).map(|c| format!("code {c:#x}"))
}

fn code(how: &ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(s) = signal(how) {
        unsafe {
            libc::setrlimit(libc::RLIMIT_CORE, &libc::rlimit { rlim_cur: 0, rlim_max: 0 });
            libc::signal(s, libc::SIG_DFL);
            libc::raise(s);
        }
        return 128 + s;
    }
    how.code().unwrap_or(1)
}

fn twice<T>(pause: Duration, mut go: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    go().or_else(|_| {
        std::thread::sleep(pause);
        go()
    })
}

fn start(note: &Path, more: &[(&str, &str)]) -> io::Result<(Child, impl Sized + use<>)> {
    fs::write(note, "")?;
    let mut c = Command::new(std::env::current_exe()?);
    c.args(std::env::args_os().skip(1)).env(NOTE, note).envs(more.iter().copied());
    #[cfg(unix)]
    {
        use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
        let mut ends = [0; 2];
        if unsafe { libc::pipe(ends.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let [far, near] = ends.map(|e| unsafe { OwnedFd::from_raw_fd(e) });
        unsafe { libc::fcntl(near.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        c.env(LINE, far.as_raw_fd().to_string());
        c.spawn().map(|c| (c, near))
    }
    #[cfg(not(unix))]
    {
        let mut c = c.stdin(std::process::Stdio::piped()).spawn()?;
        let near = c.stdin.take();
        Ok((c, near))
    }
}

fn stay() {
    #[cfg(unix)]
    let line = {
        use std::os::fd::{FromRawFd, RawFd};
        let Some(fd) = std::env::var(LINE).ok().and_then(|v| v.parse::<RawFd>().ok()).filter(|f| *f > 2) else { return };
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
            return;
        }
        unsafe { fs::File::from_raw_fd(fd) }
    };
    #[cfg(not(unix))]
    let line = std::io::stdin();
    std::thread::spawn(move || {
        let mut line = line;
        let _ = line.read_to_end(&mut vec![]);
        leave()
    });
}

fn wait(mut child: Child, note: &Path) -> Option<ExitStatus> {
    let (tell, end) = mpsc::channel();
    std::thread::spawn(move || tell.send(child.wait().ok()));
    loop {
        match end.recv_timeout(Duration::from_secs(1)) {
            Ok(how) => return how,
            Err(mpsc::RecvTimeoutError::Disconnected) => return None,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if fs::read_to_string(note).is_ok_and(|t| t.contains(FROZE)) {
            return end.recv_timeout(Duration::from_secs(5)).ok().flatten();
        }
    }
}

pub fn remove(p: &Path) {
    for _ in 0..20 {
        if !p.exists() || fs::remove_file(p).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn clean(text: &str) {
    text.lines().filter_map(|l| l.strip_prefix(FILE)).map(Path::new).for_each(remove);
}

fn run() -> Option<i32> {
    let note = std::env::temp_dir().join(format!("postyframes-guard-{}.txt", std::process::id()));
    let read = || {
        let text = fs::read_to_string(&note).unwrap_or_default();
        let _ = fs::remove_file(&note);
        text
    };
    let (child, line) = match twice(PAUSE, || start(&note, &[])) {
        Ok(c) => c,
        Err(e) => {
            read();
            let _ = ALONE.set(());
            eprintln!("Going on without crash protection: a second process did not start ({e}). If the graphics chip stops the program, run it again with PF_DRAW=processor");
            return None;
        }
    };
    let how = wait(child, &note);
    let text = read();
    drop(line);
    let fault = how.as_ref().map_or(Some("no answer".into()), crashed);
    let Some(fault) = fault.filter(|_| !text.is_empty()) else { return Some(how.map_or(1, |h| code(&h))) };
    if let Some(c) = text.lines().find_map(|l| l.strip_prefix(DONE)?.parse::<i32>().ok()) {
        return Some(c);
    }
    let why = text.lines().find_map(|l| l.strip_prefix(FROZE)).map_or_else(|| format!("its driver took the program down ({fault})"), String::from);
    clean(&text);
    crate::world::chip::shun(&why);
    eprintln!("The graphics chip stopped: {why}. Starting again, with the processor");
    let again = twice(PAUSE, || start(&note, &[(FELL, &why), ("PF_DRAW", "processor")])).and_then(|(mut c, _line)| c.wait()).ok();
    read();
    clean(&text);
    Some(again.map_or(1, |h| code(&h)))
}

pub fn stand() -> Option<i32> {
    if let Some(p) = std::env::var_os(NOTE) {
        let _ = OWN.set(p.into());
        stay();
        return None;
    }
    if solid(&args()) { run() } else { None }
}

pub fn late() {
    static ONCE: Once = Once::new();
    let command = args().first().cloned().unwrap_or_default();
    if watched() || ALONE.get().is_some() || std::env::var_os("PF_CHIP_TRIAL").is_some() || ["mcp", "preview", "serve", "part-here", "chip"].contains(&command.as_str()) {
        return;
    }
    ONCE.call_once(|| {
        crate::beat::hush();
        if let Some(code) = run() {
            std::process::exit(code);
        }
        crate::beat::speak();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_that_fails_is_tried_once_more() {
        let ask = |good: usize| {
            let mut tries = 0;
            let got = twice(Duration::ZERO, || {
                tries += 1;
                if tries >= good { Ok(tries) } else { Err(io::Error::other(format!("try {tries}"))) }
            });
            (got.map_err(|e| e.to_string()), tries)
        };
        assert_eq!([ask(1), ask(2), ask(3)], [(Ok(1), 1), (Ok(2), 2), (Err("try 2".into()), 2)]);
    }
}
