use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Default)]
struct Store {
    known: HashMap<u64, (Vec<f64>, bool)>,
    file: Option<PathBuf>,
}

thread_local! {
    static HOME: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
const MOST: usize = 40_000;

fn store() -> MutexGuard<'static, Option<Store>> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn seal() -> u64 {
    static SEAL: std::sync::LazyLock<u64> = std::sync::LazyLock::new(program);
    *SEAL
}

pub fn program() -> u64 {
    let exe = std::env::current_exe().ok().and_then(|e| e.metadata().ok());
    let when = exe.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    crate::film::hash(format!("{} {} {when}", env!("CARGO_PKG_VERSION"), exe.map_or(0, |m| m.len())).as_bytes())
}

pub fn open(dir: &Path, old: bool) {
    let file = dir.join("numbers.bin");
    let mut known = HashMap::new();
    let data = if old { std::fs::read(&file).unwrap_or_default() } else { vec![] };
    let mut it = data.as_chunks::<8>().0.iter().map(|b| u64::from_le_bytes(*b));
    if it.next() == Some(seal()) {
        while let (Some(key), Some(n)) = (it.next(), it.next()) {
            let v: Vec<f64> = it.by_ref().take((n as usize).min(4096)).map(f64::from_bits).collect();
            if v.len() as u64 != n {
                break;
            }
            known.insert(key, (v, false));
        }
    }
    *store() = Some(Store { known, file: Some(file) });
}

pub fn close() {
    let Some(s) = store().take() else { return };
    let Some(file) = s.file.filter(|_| s.known.values().any(|v| v.1)) else { return };
    let mut all: Vec<_> = s.known.into_iter().collect();
    all.sort_by_key(|x| !x.1.1);
    let mut out = seal().to_le_bytes().to_vec();
    for (key, (v, _)) in all.into_iter().take(MOST) {
        out.extend(key.to_le_bytes());
        out.extend((v.len() as u64).to_le_bytes());
        v.iter().for_each(|x| out.extend(x.to_bits().to_le_bytes()));
    }
    let part = file.with_extension(format!("{}.part", std::process::id()));
    let made = file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(&part, out).is_ok();
    if made && std::fs::rename(&part, &file).is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

pub fn get(key: u64) -> Option<Vec<f64>> {
    store().as_ref().and_then(|s| s.known.get(&key).map(|v| v.0.clone()))
}

pub fn put(key: u64, v: &[f64]) {
    if let Some(s) = store().as_mut() {
        s.known.insert(key, (v.to_vec(), true));
    }
}

pub fn numbers(key: u64, make: impl FnOnce() -> Vec<f64>) -> Vec<f64> {
    if let Some(v) = get(key) {
        return v;
    }
    let v = make();
    put(key, &v);
    v
}

pub fn beside<T>(dir: &Path, run: impl FnOnce() -> T) -> T {
    let stays = cfg!(target_arch = "wasm32") || crate::film::GIVEN.with_borrow(|g| g.is_some());
    let old = HOME.replace((!stays).then(|| dir.join(".postyframes/physics")));
    let out = run();
    HOME.set(old);
    out
}

const ROOM: u64 = 96 << 20;

fn spot(key: (u64, u64)) -> Option<PathBuf> {
    HOME.with_borrow(|h| h.as_ref().map(|h| h.join(format!("{:016x}", crate::film::hash(format!("{} {key:?}", seal()).as_bytes())))))
}

pub fn shelf(key: (u64, u64)) -> Option<Vec<u8>> {
    let file = spot(key)?;
    let mut data = std::fs::read(&file).ok()?;
    let head: Vec<u64> = data.get(..24)?.as_chunks::<8>().0.iter().map(|b| u64::from_le_bytes(*b)).collect();
    if head != [key.0, key.1, crate::film::hash(&data[24..])] {
        return None;
    }
    if let Ok(f) = std::fs::File::options().append(true).open(&file) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
    data.drain(..24);
    Some(data)
}

pub fn shelve(key: (u64, u64), make: impl FnOnce() -> Vec<u8>) {
    let Some(file) = spot(key) else { return };
    let Some(home) = file.parent().filter(|h| std::fs::create_dir_all(h).is_ok()) else { return };
    let body = make();
    if body.len() as u64 > ROOM / 4 {
        return;
    }
    let out: Vec<u8> = [key.0, key.1, crate::film::hash(&body)].into_iter().flat_map(u64::to_le_bytes).chain(body).collect();
    let part = file.with_extension(format!("{}-{:?}.part", std::process::id(), std::thread::current().id()));
    if std::fs::write(&part, out).is_err() || std::fs::rename(&part, &file).is_err() {
        let _ = std::fs::remove_file(&part);
        return;
    }
    trim(home, &file, ROOM);
}

pub fn kept(key: u64, long: usize, make: impl FnOnce() -> Vec<f64>) -> Vec<f64> {
    let mark = (key, long as u64);
    if let Some(b) = shelf(mark).filter(|b| b.len() == 8 * long) {
        return b.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    }
    let v = make();
    if v.len() == long && v.iter().all(|x| x.is_finite()) {
        shelve(mark, || v.iter().flat_map(|x| x.to_le_bytes()).collect());
    }
    v
}

fn trim(home: &Path, keep: &Path, most: u64) {
    let mut all: Vec<_> = std::fs::read_dir(home).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok().and_then(|m| Some((m.modified().ok()?, f.path(), m.len())))).collect();
    let mut full: u64 = all.iter().map(|f| f.2).sum();
    all.sort();
    for (_, old, size) in all {
        if full <= most {
            break;
        }
        if old != keep && std::fs::remove_file(&old).is_ok() {
            full -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_shelf_loses_what_was_not_used_longest() {
        let d = std::env::temp_dir().join(format!("pf-shelf-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (k, name) in ["a", "b", "c", "d"].iter().enumerate() {
            std::fs::write(d.join(name), [0u8; 100]).unwrap();
            let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + [30, 10, 20, 0][k]);
            std::fs::File::options().append(true).open(d.join(name)).unwrap().set_modified(when).unwrap();
        }
        trim(&d, &d.join("d"), 250);
        let mut left: Vec<_> = std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["a", "d"]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
