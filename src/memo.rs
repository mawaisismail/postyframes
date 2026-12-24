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

fn seal() -> u64 {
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
    let old = HOME.replace((!stays).then(|| dir.join(".postyframes/goals")));
    let out = run();
    HOME.set(old);
    out
}

pub fn kept(key: u64, long: usize, make: impl FnOnce() -> Vec<f64>) -> Vec<f64> {
    let Some(home) = HOME.with_borrow(|h| h.clone()) else { return make() };
    let file = home.join(format!("{key:016x}"));
    let data = std::fs::read(&file).unwrap_or_default();
    let all: Vec<u64> = data.as_chunks::<8>().0.iter().map(|b| u64::from_le_bytes(*b)).collect();
    if data.len() == 8 * (long + 2) && all[0] == seal() && all[1] == key {
        return all[2..].iter().map(|x| f64::from_bits(*x)).collect();
    }
    let v = make();
    if v.len() == long && v.iter().all(|x| x.is_finite()) && std::fs::create_dir_all(&home).is_ok() {
        room(&home);
        let out: Vec<u8> = [seal(), key].into_iter().chain(v.iter().map(|x| x.to_bits())).flat_map(u64::to_le_bytes).collect();
        let part = home.join(format!("{key:016x}.{}.{:?}.part", std::process::id(), std::thread::current().id()));
        if std::fs::write(&part, out).is_err() || std::fs::rename(&part, &file).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
    v
}

fn room(home: &Path) {
    let mut all: Vec<_> = std::fs::read_dir(home).into_iter().flatten().flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    if all.len() < 400 {
        return;
    }
    all.sort();
    all.iter().take(200).for_each(|f| drop(std::fs::remove_file(&f.1)));
}
