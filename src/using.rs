use std::{
    collections::HashSet,
    fs::{self, File, TryLockError},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

const WEEK: Duration = Duration::from_secs(7 * 86_400);

fn open(p: &Path) -> Option<File> {
    File::options().create(true).truncate(false).write(true).open(p).ok()
}

#[cfg(unix)]
fn machine() -> String {
    let mut name = [0u8; 256];
    let good = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len() - 1) } == 0;
    let end = name.iter().position(|b| *b == 0).unwrap_or(0);
    format!("{:016x}", crate::film::hash(if good { &name[..end] } else { b"" }))
}

#[cfg(not(unix))]
fn machine() -> String {
    format!("{:016x}", crate::film::hash(std::env::var("COMPUTERNAME").unwrap_or_default().as_bytes()))
}

const LIMIT: Duration = if cfg!(test) { Duration::from_millis(200) } else { Duration::from_secs(10) };

pub enum Door {
    Mine(#[allow(dead_code)] File),
    NoLocks,
    Shut,
}

pub fn door(cache: &Path) -> Door {
    let Some(f) = open(&cache.join("using.lock")) else { return Door::NoLocks };
    let begun = Instant::now();
    loop {
        match f.try_lock() {
            Ok(()) => return Door::Mine(f),
            Err(TryLockError::WouldBlock) if begun.elapsed() < LIMIT => std::thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::WouldBlock) => return Door::Shut,
            Err(_) => return Door::NoLocks,
        }
    }
}

pub struct Using {
    list: PathBuf,
    held: Option<File>,
}

pub fn mark(cache: &Path, names: impl IntoIterator<Item = String>) -> Using {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    named(cache, &format!("{}-{now}", std::process::id()), names)
}

fn named(cache: &Path, who: &str, names: impl IntoIterator<Item = String>) -> Using {
    let _ = fs::create_dir_all(cache);
    let _door = door(cache);
    let mut n = 0;
    let (list, held) = loop {
        let list = cache.join(format!("using-{who}-{n}.txt"));
        match File::options().create_new(true).write(true).open(list.with_extension("lock")) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists && n < 1000 => n += 1,
            other => break (list, other.ok()),
        }
    };
    if let Some(f) = &held {
        let _ = f.try_lock();
        let _ = fs::write(&list, [machine()].into_iter().chain(names).collect::<Vec<_>>().join("\n") + "\n");
    }
    Using { list, held }
}

impl Drop for Using {
    fn drop(&mut self) {
        let Some(own) = self.held.take() else { return };
        drop(own);
        let _ = fs::remove_file(&self.list);
        let _ = fs::remove_file(self.list.with_extension("lock"));
    }
}

const ALL: &str = "*";
const OPENED: char = '~';

static AWAKE: Mutex<Vec<(PathBuf, Using, HashSet<String>)>> = Mutex::new(Vec::new());
static OWN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub fn awake(cache: &Path) {
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let mut all = AWAKE.lock().unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|a| a.0 == cache) {
        let own = mark(cache, [ALL.to_string()]);
        OWN.lock().unwrap_or_else(|e| e.into_inner()).push(own.list.clone());
        all.push((cache.to_path_buf(), own, HashSet::new()));
    }
}

pub fn opened(cache: &Path, what: &Path) {
    awake(cache);
    let Some(name) = what.file_name().map(|n| n.to_string_lossy().to_string()) else { return };
    let mut all = AWAKE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, mark, names)) = all.iter_mut().find(|a| a.0 == cache)
        && mark.held.is_some()
        && names.insert(name.clone())
    {
        let _ = File::options().append(true).open(&mark.list).and_then(|mut f| f.write_all(format!("{OPENED}{name}\n").as_bytes()));
    }
}

pub fn rest() {
    AWAKE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

enum Mark {
    Gone,
    Lives,
    Unsure,
}

fn state(lock: &Path, near: bool) -> Mark {
    let old = || fs::metadata(lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > WEEK);
    match open(lock).map(|f| f.try_lock()) {
        Some(Ok(())) if near => Mark::Gone,
        Some(Err(TryLockError::WouldBlock)) => Mark::Lives,
        Some(Ok(())) if !old() => Mark::Lives,
        Some(Ok(())) => Mark::Gone,
        _ if old() => Mark::Gone,
        _ => Mark::Unsure,
    }
}

#[derive(Default)]
pub struct Held {
    pub unsure: bool,
    names: HashSet<String>,
    who: HashSet<String>,
    since: Option<SystemTime>,
}

impl Held {
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub fn opened(&self, name: &str) -> bool {
        self.names.contains(&format!("{OPENED}{name}"))
    }

    pub fn works(&self, touched: SystemTime) -> bool {
        self.since.is_some_and(|s| touched + Duration::from_secs(2) >= s)
    }

    pub fn any(&self) -> bool {
        !self.who.is_empty()
    }

    pub fn makes(&self, name: &str) -> bool {
        name.split(['.', '-']).skip(1).any(|p| self.who.contains(p))
    }
}

pub fn held(cache: &Path) -> Held {
    let (mut out, own) = (Held::default(), machine());
    let ours: Vec<PathBuf> = OWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for lock in fs::read_dir(cache).into_iter().flatten().flatten().map(|f| f.path()) {
        let name = lock.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        let Some((who, _)) = name.strip_prefix("using-").and_then(|n| n.strip_suffix(".lock")).and_then(|n| n.split_once('-')) else { continue };
        let list = lock.with_extension("txt");
        let text = fs::read_to_string(&list).ok().filter(|t| t.ends_with('\n'));
        let fresh = || fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|a| a < Duration::from_secs(60));
        if text.is_none() && fresh() {
            out.unsure = true;
            continue;
        }
        let near = text.as_ref().is_none_or(|t| t.lines().next() == Some(own.as_str()));
        let state = state(&lock, near);
        if let Mark::Gone = state {
            let _ = fs::remove_file(&list);
            let _ = fs::remove_file(&lock);
            continue;
        }
        out.unsure |= matches!(state, Mark::Unsure) || text.is_none();
        out.who.insert(who.to_string());
        let mine = ours.iter().any(|o| o.file_name() == list.file_name());
        out.names.extend(text.unwrap_or_default().lines().skip(1).filter(|n| !mine || !n.starts_with(OPENED)).map(str::to_string));
        if out.names.remove(ALL) {
            let begun = fs::metadata(&lock).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            out.since = Some(out.since.map_or(begun, |s| s.min(begun)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_living_render_uses_is_known_and_a_dead_one_leaves_nothing() {
        let d = std::env::temp_dir().join(format!("postyframes-using-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("using-1-0.txt"), machine() + "\ngone.mp4\n").unwrap();
        fs::write(d.join("using-1-0.lock"), "").unwrap();
        let (a, b) = (mark(&d, ["a.mp4".to_string(), "both.mp4".to_string()]), mark(&d, ["both.mp4".to_string()]));
        let h = held(&d);
        assert!(h.has("a.mp4") && h.has("both.mp4") && !h.has("gone.mp4") && !h.has(""));
        let own = std::process::id();
        assert!(h.makes(&format!("0123456789abcdef.{own}-3.part.mp4")) && h.makes(&format!("list-{own}.txt")) && !h.makes("0123456789abcdef.1-3.part.mp4"));
        assert!(!d.join("using-1-0.txt").exists() && !d.join("using-1-0.lock").exists());
        assert!(!h.unsure);
        let far = d.join("using-2-0.lock");
        fs::write(&far, "").unwrap();
        fs::write(far.with_extension("txt"), "another machine\nfar.mp4\n").unwrap();
        assert!(held(&d).has("far.mp4"), "a lock on another machine is not seen here, so its mark counts");
        fs::File::options().append(true).open(&far).unwrap().set_modified(SystemTime::now() - 2 * WEEK).unwrap();
        assert!(!held(&d).has("far.mp4") && !far.exists() && !far.with_extension("txt").exists());
        fs::create_dir(d.join("using-3-0.lock")).unwrap();
        assert!(held(&d).unsure);
        fs::remove_dir(d.join("using-3-0.lock")).unwrap();
        drop(a);
        assert!(!held(&d).has("a.mp4") && held(&d).has("both.mp4"));
        drop(b);
        assert!(!held(&d).has("both.mp4"));
        let left: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, ["using.lock"]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_renders_with_the_same_number_keep_a_mark_each() {
        let d = std::env::temp_dir().join(format!("postyframes-using-same-{}", std::process::id()));
        let first = named(&d, "7-1", ["first.mp4".to_string()]);
        let second = named(&d, "7-1", ["second.mp4".to_string()]);
        assert!(held(&d).has("first.mp4") && held(&d).has("second.mp4"));
        drop(second);
        assert!(held(&d).has("first.mp4") && !held(&d).has("second.mp4") && !held(&d).unsure);
        drop(first);
        assert!(!held(&d).has("first.mp4"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_door_that_stays_shut_stops_no_render_and_deletes_nothing() {
        let d = std::env::temp_dir().join(format!("postyframes-using-door-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let old = d.join("0123456789abcdef.mp4");
        fs::write(&old, "old").unwrap();
        fs::File::options().append(true).open(&old).unwrap().set_modified(SystemTime::now() - Duration::from_secs(9000)).unwrap();
        let tidy = || crate::tidy::limit(&d, &HashSet::new(), 0, Duration::from_secs(600));
        let shut = open(&d.join("using.lock")).unwrap();
        shut.lock().unwrap();
        let begun = Instant::now();
        let mark = mark(&d, ["a.mp4".to_string()]);
        tidy();
        assert!(old.exists() && begun.elapsed() < Duration::from_secs(5) && held(&d).has("a.mp4"));
        drop(shut);
        tidy();
        assert!(!old.exists());
        drop(mark);
        fs::remove_dir_all(d).unwrap();
    }
}
