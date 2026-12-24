use std::{fs, path::Path};

fn list(at: &Path, all: &mut Vec<String>) {
    let name = at.to_string_lossy().replace('\\', "/");
    if at.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
        return;
    }
    if at.is_dir() {
        fs::read_dir(at).into_iter().flatten().flatten().for_each(|f| list(&f.path(), all));
    } else {
        all.push(name);
    }
}

fn main() {
    let mut all = vec![];
    for name in ["Cargo.lock", "Cargo.toml", "assets", "src"] {
        println!("cargo:rerun-if-changed={name}");
        list(Path::new(name), &mut all);
    }
    println!("cargo:rerun-if-changed=build.rs");
    all.sort();
    let mut mark: u64 = 0xcbf29ce484222325;
    for name in all {
        let data = fs::read(&name).unwrap_or_default();
        for b in name.bytes().chain([0]).chain(data.into_iter().filter(|b| *b != b'\r')).chain([0]) {
            mark = (mark ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    println!("cargo:rustc-env=PF_BUILD={mark:016x}");
}
