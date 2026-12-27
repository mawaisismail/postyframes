#![cfg(target_os = "linux")]

mod common;

use std::{
    os::unix::process::CommandExt,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, UNIX_EPOCH},
};

#[test]
fn a_copied_program_starts_while_other_programs_are_being_started() {
    let d = std::env::temp_dir().join(format!("postyframes-copies-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let done = AtomicBool::new(false);
    let runs = std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                for _ in 0..1000 {
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                    let mut slow = Command::new("true");
                    unsafe { slow.pre_exec(|| Ok(std::thread::sleep(Duration::from_millis(20)))) };
                    slow.status().unwrap();
                }
            });
        }
        let runs: Vec<_> = (0..5)
            .map(|i| {
                let p = d.join(format!("twin{i}"));
                common::twin(&p);
                common::dated(&p, UNIX_EPOCH + Duration::from_secs(1_700_000_000));
                Command::new(&p).arg("--version").output().map(|o| o.status.success())
            })
            .collect();
        done.store(true, Ordering::Relaxed);
        runs
    });
    assert!(runs.iter().all(|r| matches!(r, Ok(true))), "{runs:?}");
    std::fs::remove_dir_all(d).unwrap();
}
