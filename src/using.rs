use std::{
    collections::HashSet,
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

const DAY: Duration = Duration::from_secs(86_400);

fn open(p: &Path) -> Option<File> {
    File::options().create(true).truncate(false).write(true).open(p).ok()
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
    let held = open(&list.with_extension("lock")).inspect(|f| drop(f.try_lock()));
    let _ = fs::write(&list, names.into_iter().collect::<Vec<_>>().join("\n"));
    Using { list, held }
}

impl Drop for Using {
    fn drop(&mut self) {
        drop(self.held.take());
        let _ = fs::remove_file(&self.list);
        let _ = fs::remove_file(self.list.with_extension("lock"));
    }
}

fn lives(lock: &Path) -> bool {
    match open(lock).map(|f| f.try_lock()) {
        Some(Ok(())) => false,
        Some(Err(TryLockError::WouldBlock)) => true,
        _ => fs::metadata(lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|a| a < DAY),
    }
}

#[derive(Default)]
pub struct Held {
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
    let mut out = Held::default();
    for lock in fs::read_dir(cache).into_iter().flatten().flatten().map(|f| f.path()) {
        let name = lock.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        let Some((who, _)) = name.strip_prefix("using-").and_then(|n| n.strip_suffix(".lock")).and_then(|n| n.split_once('-')) else { continue };
        let list = lock.with_extension("txt");
        if lives(&lock) {
            out.who.insert(who.to_string());
            out.names.extend(fs::read_to_string(&list).unwrap_or_default().lines().map(str::to_string));
        } else {
            let _ = fs::remove_file(&list);
            let _ = fs::remove_file(&lock);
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
        fs::write(d.join("using-1-0.txt"), "gone.mp4").unwrap();
        fs::write(d.join("using-1-0.lock"), "").unwrap();
        let (a, b) = (mark(&d, ["a.mp4".to_string(), "both.mp4".to_string()]), mark(&d, ["both.mp4".to_string()]));
        let h = held(&d);
        assert!(h.has("a.mp4") && h.has("both.mp4") && !h.has("gone.mp4") && !h.has(""));
        let own = std::process::id();
        assert!(h.makes(&format!("0123456789abcdef.{own}-3.part.mp4")) && h.makes(&format!("list-{own}.txt")) && !h.makes("0123456789abcdef.1-3.part.mp4"));
        assert!(!d.join("using-1-0.txt").exists() && !d.join("using-1-0.lock").exists());
        drop(a);
        assert!(!held(&d).has("a.mp4") && held(&d).has("both.mp4"));
        drop(b);
        assert!(!held(&d).has("both.mp4"));
        let left: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, ["using.lock"]);
        fs::remove_dir_all(d).unwrap();
    }
}
