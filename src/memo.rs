use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

#[derive(Default)]
struct Store {
    known: HashMap<u64, (Vec<f64>, bool)>,
    file: Option<PathBuf>,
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
