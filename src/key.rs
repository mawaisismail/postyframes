use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

pub enum Key {
    None,
    Own(String),
    Made(PathBuf),
}

const LETTERS: usize = 64;

#[cfg(unix)]
fn random(to: &mut [u8; 32]) -> Result<(), String> {
    if unsafe { libc::getentropy(to.as_mut_ptr().cast(), to.len()) } == 0 { Ok(()) } else { Err(format!("this system gave no random numbers: {}", std::io::Error::last_os_error())) }
}

#[cfg(windows)]
fn random(to: &mut [u8; 32]) -> Result<(), String> {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, length: u32, flags: u32) -> i32;
    }
    const PREFERRED: u32 = 2;
    let said = unsafe { BCryptGenRandom(std::ptr::null_mut(), to.as_mut_ptr(), to.len() as u32, PREFERRED) };
    if said == 0 { Ok(()) } else { Err(format!("this system gave no random numbers: {said:#x}")) }
}

#[cfg(not(any(unix, windows)))]
fn random(_: &mut [u8; 32]) -> Result<(), String> {
    Err("this system has no source of random numbers for a token".into())
}

fn fresh() -> Result<String, String> {
    let mut b = [0; 32];
    random(&mut b)?;
    Ok(crate::pack::hex(&b))
}

fn options() -> OpenOptions {
    let mut o = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        o.custom_flags(OPEN_REPARSE_POINT);
    }
    o
}

pub fn place() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|h| !h.is_empty()).ok_or("no home folder found to keep a token in: give your own with --token-file")?;
    Ok(PathBuf::from(home).join(".postyframes").join("serve").join("token"))
}

fn again(at: &Path, why: &str) -> String {
    format!("the token in {} is not used: {why}. `postyframes serve --new-token` puts a new one there", at.display())
}

#[cfg(unix)]
fn open_to(owner: u32, me: u32, mode: u32) -> Option<String> {
    if owner != me {
        return Some("the file belongs to another user of this computer".into());
    }
    (mode & 0o077 != 0).then(|| format!("others on this computer can use the file (its rights are {:o}). If nobody else has seen it: chmod 600", mode & 0o777))
}

fn write(at: &Path, token: &str) -> std::io::Result<()> {
    let mut f = options().write(true).create_new(true).open(at)?;
    f.write_all(token.as_bytes())?;
    f.sync_all()
}

fn sound(folder: &Path) -> Result<(), String> {
    let no = |why: &str| Err(format!("the folder {} is not used for a token: {why}", folder.display()));
    let about = fs::symlink_metadata(folder).map_err(|e| format!("can't use the folder {}: {e}", folder.display()))?;
    if about.file_type().is_symlink() {
        return no("it is a link to another place. Put a real folder there");
    }
    if !about.is_dir() {
        return no("it is not a folder");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if about.uid() != unsafe { libc::geteuid() } {
            return no("it belongs to another user of this computer");
        }
        if about.mode() & 0o022 != 0 {
            return no(&format!("others on this computer can write in it (its rights are {:o}). To close it: chmod 700", about.mode() & 0o777));
        }
    }
    Ok(())
}

pub fn folder() -> Result<PathBuf, String> {
    let at = place()?;
    let folder = at.parent().unwrap_or(&at).to_path_buf();
    let say = |e: std::io::Error| format!("can't make the folder {}: {e}", folder.display());
    fs::create_dir_all(folder.parent().unwrap_or(&folder)).map_err(say)?;
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut make = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    match make.create(&folder) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(say(e)),
        _ => Ok(folder),
    }
}

pub fn read(at: &Path) -> Result<String, String> {
    sound(at.parent().unwrap_or(at))?;
    let mut f = options().read(true).open(at).map_err(|e| {
        let link = fs::symlink_metadata(at).is_ok_and(|m| m.file_type().is_symlink());
        again(at, &if link { "it is a link to another place".into() } else { e.to_string() })
    })?;
    let about = f.metadata().map_err(|e| again(at, &e.to_string()))?;
    if about.file_type().is_symlink() {
        return Err(again(at, "it is a link to another place"));
    }
    if !about.is_file() {
        return Err(again(at, "it is not a file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Some(why) = open_to(about.uid(), unsafe { libc::geteuid() }, about.mode()) {
            return Err(again(at, &why));
        }
    }
    let mut t = String::new();
    Read::by_ref(&mut f).take(1000).read_to_string(&mut t).map_err(|_| again(at, "it holds no token"))?;
    let t = t.trim();
    if t.len() != LETTERS || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(again(at, "it holds no whole token"));
    }
    Ok(t.to_string())
}

pub fn made() -> Result<PathBuf, String> {
    let at = place()?;
    let say = |e: std::io::Error| format!("can't write a token to {}: {e}", at.display());
    sound(&folder()?)?;
    match write(&at, &fresh()?) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let another_writes = || fs::symlink_metadata(&at).is_ok_and(|m| m.is_file() && m.len() < LETTERS as u64);
            (0..50).take_while(|_| another_writes()).for_each(|_| std::thread::sleep(Duration::from_millis(20)));
        }
        Err(e) => return Err(say(e)),
    }
    read(&at)?;
    Ok(at)
}

pub fn renew() -> Result<PathBuf, String> {
    let at = place()?;
    let say = |e: std::io::Error| format!("can't write a token to {}: {e}", at.display());
    sound(&folder()?)?;
    let new = at.with_file_name(format!("token-{}", crate::net::secret()));
    let done = write(&new, &fresh()?).and_then(|_| fs::rename(&new, &at));
    if let Err(e) = done {
        let _ = fs::remove_file(&new);
        return Err(say(e));
    }
    Ok(at)
}

impl Key {
    pub fn new(file: Option<&str>, reached: bool) -> Result<Key, String> {
        let own = crate::net::token(file)?;
        let named = file.map(str::to_string).or_else(|| std::env::var("PF_TOKEN_FILE").ok());
        let same = |f: String| Some(fs::canonicalize(f).ok()? == fs::canonicalize(place().ok()?).ok()?);
        match own {
            Some(_) if named.and_then(same) == Some(true) => made().map(Key::Made),
            Some(t) => Ok(Key::Own(t)),
            None if reached => made().map(Key::Made),
            None => Ok(Key::None),
        }
    }

    pub fn none(&self) -> bool {
        matches!(self, Key::None)
    }

    pub fn now(&self) -> Result<Option<String>, String> {
        match self {
            Key::None => Ok(None),
            Key::Own(t) => Ok(Some(t.clone())),
            Key::Made(at) => read(at).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_tokens_are_never_alike_and_hold_32_bytes() {
        let all: std::collections::HashSet<String> = (0..200).map(|_| fresh().unwrap()).collect();
        assert!(all.len() == 200 && all.iter().all(|t| t.len() == LETTERS && t.bytes().all(|b| b.is_ascii_hexdigit())));
        let bytes: std::collections::HashSet<&str> = all.iter().flat_map(|t| (0..32).map(move |i| &t[i * 2..i * 2 + 2])).collect();
        assert_eq!(bytes.len(), 256);
    }

    #[cfg(unix)]
    #[test]
    fn a_token_that_others_can_use_is_refused() {
        assert!(open_to(501, 501, 0o100600).is_none() && open_to(501, 501, 0o100400).is_none());
        assert!(open_to(0, 501, 0o100600).unwrap().contains("another user") && open_to(502, 501, 0o100600).unwrap().contains("another user"));
        for mode in [0o644, 0o640, 0o620, 0o604, 0o601, 0o660] {
            assert!(open_to(501, 501, 0o100000 | mode).unwrap().contains(&format!("{mode:o}")), "{mode:o}");
        }
    }
}
