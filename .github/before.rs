use std::{path::Path, time::SystemTime};

pub fn twin(to: &Path) {
    std::fs::copy(env!("CARGO_BIN_EXE_postyframes"), to).unwrap();
}

#[allow(dead_code)]
pub fn dated(file: &Path, day: SystemTime) {
    std::fs::File::options().append(true).open(file).unwrap().set_modified(day).unwrap();
}
