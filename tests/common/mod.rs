use std::{path::Path, process::Command, time::SystemTime};

pub fn twin(to: &Path) {
    let own = env!("CARGO_BIN_EXE_postyframes");
    if cfg!(windows) {
        std::fs::copy(own, to).unwrap();
    } else {
        assert!(Command::new("cp").arg(own).arg(to).status().unwrap().success());
    }
}

#[allow(dead_code)]
pub fn dated(file: &Path, day: SystemTime) {
    std::fs::File::options().read(true).append(cfg!(windows)).open(file).unwrap().set_modified(day).unwrap();
}
