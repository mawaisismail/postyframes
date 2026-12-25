use std::{
    collections::HashSet,
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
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

pub struct Door(#[allow(dead_code)] Option<File>);

pub fn door(cache: &Path) -> Door {
    Door(open(&cache.join("using.lock")).filter(|f| f.lock().is_ok()))
}

pub struct Using {
    list: PathBuf,
    held: Option<File>,
}

pub fn mark(cache: &Path, names: impl IntoIterator<Item = String>) -> Using {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let _ = fs::create_dir_all(cache);
    let _door = door(cache);
    let list = cache.join(format!("using-{}-{}.txt", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::write(&list, [machine()].into_iter().chain(names).collect::<Vec<_>>().join("\n") + "\n");
    let held = open(&list.with_extension("lock")).inspect(|f| drop(f.try_lock()));
    Using { list, held }
}

impl Drop for Using {
    fn drop(&mut self) {
        drop(self.held.take());
        let _ = fs::remove_file(&self.list);
        let _ = fs::remove_file(self.list.with_extension("lock"));
    }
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
}

impl Held {
    pub fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub fn makes(&self, name: &str) -> bool {
        name.split(['.', '-']).skip(1).any(|p| self.who.contains(p))
    }
}

pub fn held(cache: &Path) -> Held {
    let (mut out, own) = (Held::default(), machine());
    for lock in fs::read_dir(cache).into_iter().flatten().flatten().map(|f| f.path()) {
        let name = lock.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        let Some((who, _)) = name.strip_prefix("using-").and_then(|n| n.strip_suffix(".lock")).and_then(|n| n.split_once('-')) else { continue };
        let list = lock.with_extension("txt");
        let text = fs::read_to_string(&list).ok().filter(|t| t.ends_with('\n'));
        let near = text.as_ref().is_none_or(|t| t.lines().next() == Some(own.as_str()));
        let state = state(&lock, near);
        if let Mark::Gone = state {
            let _ = fs::remove_file(&list);
            let _ = fs::remove_file(&lock);
            continue;
        }
        out.unsure |= matches!(state, Mark::Unsure) || text.is_none();
        out.who.insert(who.to_string());
        out.names.extend(text.unwrap_or_default().lines().skip(1).map(str::to_string));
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
        fs::File::options().append(true).open(&far).unwrap().set_modified(std::time::SystemTime::now() - 2 * WEEK).unwrap();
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
}
