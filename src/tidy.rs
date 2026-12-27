use crate::using::{self, Door, Held};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

pub const CALM: Duration = Duration::from_secs(600);
const BUSY: Duration = Duration::from_secs(120);
const FRESH: Duration = if cfg!(test) { Duration::ZERO } else { Duration::from_millis(250) };
const HOUR: Duration = Duration::from_secs(3600);
const DAY: Duration = Duration::from_secs(86_400);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Seconds,
    Clips,
    Sound,
    Overviews,
    Notes,
    Half,
    Numbers,
    Lines,
    Packs,
    Pages,
    Versions,
    Voices,
    Music,
    Objects,
    Codec,
    Other,
}

use Kind::*;

impl Kind {
    fn told(self) -> (&'static str, &'static str) {
        match self {
            Seconds => ("finished seconds", "drawn again at the next render"),
            Clips => ("pictures cut out of videos", "cut again from the video at the next render"),
            Sound => ("mixed sound", "mixed again at the next render"),
            Overviews => ("overview pictures", "made again by the next render"),
            Notes => ("loudness and key of music", "measured again, a few seconds"),
            Half => ("half-made files of a stopped render", "nothing, they are of no use"),
            Numbers => ("worked out movements", "worked out again at the next check or render"),
            Lines => ("spoken lines", "spoken again, which takes time and can sound a little different"),
            Packs => ("opened packs", "opened again, if you still have the .pack file"),
            Pages => ("saved web pages", "fetched again over the network, and the page can have changed"),
            Versions => ("earlier versions of your films", "nothing brings them back"),
            Voices => ("voices and what they run on", "downloaded again"),
            Music => ("music", "downloaded again"),
            Objects => ("3D objects", "downloaded again"),
            Codec => ("video encoder", "downloaded again with: postyframes codec get"),
            Other => ("other files", "not known, look at them yourself"),
        }
    }

    fn again(self) -> bool {
        matches!(self, Seconds | Clips | Sound | Overviews | Notes | Half | Numbers)
    }

    fn limited(self) -> bool {
        matches!(self, Seconds | Clips | Sound | Overviews | Notes)
    }
}

fn hex(n: &str) -> bool {
    n.len() == 16 && n.bytes().all(|c| c.is_ascii_hexdigit())
}

fn piece(n: &str) -> bool {
    n.split_once('.').is_some_and(|(a, b)| hex(a) && ["mp4", "264", "webm", "mov"].contains(&b))
}

fn between<'a>(n: &'a str, before: &str, after: &str) -> Option<&'a str> {
    n.strip_prefix(before)?.strip_suffix(after)
}

fn number(n: &str) -> bool {
    !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())
}

fn half(n: &str) -> bool {
    let sound = |after: &str| between(n, "sound-", after).and_then(|m| m.split_once('.')).is_some_and(|(a, b)| hex(a) && number(b));
    n.split_once('.').is_some_and(|(a, b)| hex(a) && b.contains(".part.")) || between(n, "list-", ".txt").is_some_and(number) || between(n, "gif-", ".mp4").is_some_and(number) || sound(".raw") || sound(".part.m4a")
}

fn notes(n: &str) -> bool {
    let key = |m: &str| m.split_once('-').and_then(|(a, b)| Some((a, b.rsplit_once('-')?))).is_some_and(|(a, (skip, b))| hex(a) && hex(b) && skip.parse::<f64>().is_ok());
    between(n, "heard-", ".bin").is_some_and(hex) || between(n, "key-", ".txt").is_some_and(key)
}

const END: [u8; 12] = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82];
const WORD: &[u8] = b"tEXtpostyframes overview\0";
const MARK: usize = 4 + WORD.len() + 64 + 4;

fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
}

fn mark(name: &str, size: u64, last: &[u8]) -> Vec<u8> {
    let seal = Sha256::new().chain_update(size.to_be_bytes()).chain_update(last).chain_update(name).finalize();
    let said: Vec<u8> = WORD.iter().copied().chain(seal.iter().flat_map(|b| format!("{b:02x}").into_bytes())).collect();
    [&(said.len() as u32 - 4).to_be_bytes()[..], &said, &crc(&said).to_be_bytes()].concat()
}

pub fn overview(picture: image::RgbImage, to: &Path) -> Result<(), String> {
    let mut b = std::io::Cursor::new(vec![]);
    picture.write_to(&mut b, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let mut b = b.into_inner();
    if b.ends_with(&END) {
        b.truncate(b.len() - END.len());
        let mark = mark(&name(to), b.len() as u64, &b[b.len() - 4..]);
        b.extend(mark);
        b.extend(END);
    }
    fs::write(to, b).map_err(|e| e.to_string())
}

fn ours(p: &Path) -> bool {
    let read = || -> std::io::Result<bool> {
        if !fs::metadata(p)?.is_file() {
            return Ok(false);
        }
        let mut f = fs::File::open(p)?;
        let mut tail = [0; 4 + MARK + END.len()];
        let Some(size) = f.metadata()?.len().checked_sub((MARK + END.len()) as u64).filter(|s| *s >= 4) else { return Ok(false) };
        f.seek(SeekFrom::Start(size - 4))?;
        f.read_exact(&mut tail)?;
        Ok(tail[4..] == [mark(&name(p), size, &tail[..4]), END.to_vec()].concat())
    };
    read().unwrap_or(false)
}

fn kind(n: &str, store: bool) -> Kind {
    match n {
        _ if half(n) => Half,
        _ if piece(n) => Seconds,
        _ if between(n, "sound-", ".m4a").is_some_and(hex) => Sound,
        _ if n.ends_with("-sheet.png") => Overviews,
        _ if notes(n) => Notes,
        "physics" | "physics.gone" | "numbers.bin" => Numbers,
        "voice" if store => Voices,
        "music" if store => Music,
        "objects" if store => Objects,
        "codec" if store => Codec,
        "voice" => Lines,
        "packs" => Packs,
        "versions" => Versions,
        _ if n == "site" || n.starts_with("site-") => Pages,
        _ => Other,
    }
}

fn name(p: &Path) -> String {
    p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())
}

fn list(d: &Path) -> Vec<PathBuf> {
    fs::read_dir(d).into_iter().flatten().flatten().map(|f| f.path()).collect()
}

fn link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn touched(p: &Path) -> SystemTime {
    let when = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    when(p).max(when(&p.join("about.json")))
}

fn age(p: &Path) -> Duration {
    SystemTime::now().duration_since(touched(p)).unwrap_or_default()
}

fn weight(p: &Path) -> (u64, usize) {
    let Ok(m) = fs::symlink_metadata(p) else { return (0, 0) };
    if m.is_dir() { list(p).iter().map(|p| weight(p)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)) } else { (m.len(), 1) }
}

struct Item {
    path: PathBuf,
    kind: Kind,
    size: u64,
    files: usize,
    age: Duration,
}

fn item(path: PathBuf, kind: Kind) -> Item {
    let (size, files) = weight(&path);
    Item { age: age(&path), size, files, kind, path }
}

fn items(cache: &Path, store: bool) -> Vec<Item> {
    let mut out = vec![];
    for p in list(cache).into_iter().filter(|p| !link(p)) {
        let n = name(&p);
        if n.starts_with("using") || n.starts_with("by-") {
            continue;
        }
        if n == "clips" && p.is_dir() {
            for c in list(&p).into_iter().filter(|c| !link(c)) {
                let k = name(&c);
                let own = c.is_dir() && (hex(&k) || k.strip_suffix(".gone").is_some_and(hex));
                out.push(item(c, if own { Clips } else { Other }));
            }
            continue;
        }
        let kind = match kind(&n, store) {
            Overviews if !ours(&p) => Other,
            k => k,
        };
        out.push(item(p, kind));
    }
    out
}

fn delete(p: &Path) -> bool {
    if link(p) {
        return false;
    }
    if !p.is_dir() {
        return fs::remove_file(p).is_ok();
    }
    let gone = if name(p).ends_with(".gone") { p.to_path_buf() } else { p.with_extension("gone") };
    if link(&gone) || gone != p && gone.exists() && fs::remove_dir_all(&gone).is_err() {
        return false;
    }
    (gone == p || fs::rename(p, &gone).is_ok()) && fs::remove_dir_all(&gone).is_ok()
}

struct Watch<'a> {
    cache: &'a Path,
    held: Held,
    read: Instant,
}

impl Watch<'_> {
    fn new(cache: &Path) -> Watch<'_> {
        Watch { cache, held: using::held(cache), read: Instant::now() }
    }

    fn now(&mut self) -> &Held {
        if self.read.elapsed() > FRESH {
            self.held = using::held(self.cache);
            self.read = Instant::now();
        }
        &self.held
    }
}

fn kept(i: &Item, held: &Held) -> bool {
    let n = name(&i.path);
    held.has(&n) || held.opened(&n) && i.age < HOUR
}

fn books(cache: &Path) -> Vec<(PathBuf, HashSet<String>)> {
    let own = |p: &PathBuf| name(p).strip_prefix("by-").and_then(|n| n.strip_suffix(".txt")).is_some_and(hex);
    list(cache).into_iter().filter(own).map(|p| (p.clone(), fs::read_to_string(&p).unwrap_or_default().lines().map(str::to_string).collect())).collect()
}

fn book(cache: &Path, seal: u64) -> PathBuf {
    cache.join(format!("by-{seal:016x}.txt"))
}

pub fn note(cache: &Path, names: &HashSet<String>) {
    let text: String = names.iter().map(|n| format!("{n}\n")).collect();
    let _ = fs::File::options().create(true).append(true).open(book(cache, crate::memo::seal())).and_then(|mut f| f.write_all(text.as_bytes()));
}

fn shorten(cache: &Path, seal: u64) {
    let there = |n: &String| !n.is_empty() && (cache.join(n).exists() || cache.join("clips").join(n).exists());
    let own = book(cache, seal);
    for (p, names) in books(cache) {
        let mut left: Vec<String> = names.into_iter().filter(there).collect();
        left.sort();
        if p == own {
            let _ = fs::write(&p, left.join("\n") + "\n");
        } else if left.is_empty() {
            let _ = fs::remove_file(p);
        }
    }
}

fn outdated(cache: &Path, seal: u64) -> HashSet<String> {
    let own = book(cache, seal);
    let (past, now): (Vec<_>, Vec<_>) = books(cache).into_iter().partition(|(p, _)| *p != own && age(p) > DAY);
    past.into_iter().flat_map(|x| x.1).filter(|n| !now.iter().any(|x| x.1.contains(n))).collect()
}

pub fn limit(cache: &Path, used: &HashSet<PathBuf>, most: u64, calm: Duration) {
    within(cache, used, most, calm, crate::memo::seal());
}

fn within(cache: &Path, used: &HashSet<PathBuf>, most: u64, calm: Duration, seal: u64) {
    let door = using::door(cache);
    if let Door::Shut = door {
        return;
    }
    shorten(cache, seal);
    let (mut watch, outdated) = (Watch::new(cache), outdated(cache, seal));
    let mut old = vec![];
    for i in items(cache, false) {
        let (n, held) = (name(&i.path), watch.now());
        if i.kind == Half && i.age > calm && !held.unsure && !held.makes(&n) || i.kind == Clips && n.ends_with(".gone") && !held.unsure {
            delete(&i.path);
        } else if i.kind.limited() && !used.contains(&i.path) && !kept(&i, held) {
            let span = [3600, 86_400, 7 * 86_400].iter().filter(|s| i.age.as_secs() >= **s).count();
            old.push(((outdated.contains(&n) && i.age > DAY, span, i.kind == Clips, i.age), i));
        }
    }
    old.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.path.cmp(&b.1.path)));
    let mut sum = 0;
    for (_, i) in old {
        sum += i.size;
        if !(sum > most && i.age > calm || sum > most.saturating_add(most / 2) && i.age > BUSY.min(calm)) {
            continue;
        }
        let held = watch.now();
        if held.unsure {
            eprintln!("Nothing old was deleted in {}: it can't be seen here whether another render still uses it (a network drive?). The folder may grow. Delete it when nothing renders", cache.display());
            return;
        }
        if !kept(&i, held) {
            delete(&i.path);
        }
    }
}

struct Row {
    kind: Kind,
    size: u64,
    files: usize,
    busy: u64,
}

struct Place {
    path: PathBuf,
    store: bool,
    asked: bool,
    rows: Vec<Row>,
}

fn free(i: &Item, held: &Held) -> bool {
    let n = name(&i.path);
    i.kind.again() && !held.unsure && !held.has(&n) && !(i.kind != Half && held.works(touched(&i.path))) && !(i.kind == Half && held.makes(&n)) && !(i.kind == Numbers && held.any())
}

fn unmarked(all: &[Item], held: &Held) -> bool {
    all.iter().any(|i| i.kind == Half && i.age < CALM && !held.makes(&name(&i.path)))
}

fn look(path: &Path, store: bool, asked: bool) -> (Place, Vec<Item>, bool) {
    let all = items(path, store);
    let mut held = if asked { using::held(path) } else { Held::default() };
    held.unsure |= unmarked(&all, &held);
    let mut rows: Vec<Row> = vec![];
    for i in &all {
        let busy = if asked && i.kind.again() && !free(i, &held) { i.size } else { 0 };
        match rows.iter_mut().find(|r| r.kind == i.kind) {
            Some(r) => (r.size, r.files, r.busy) = (r.size + i.size, r.files + i.files, r.busy + busy),
            None => rows.push(Row { kind: i.kind, size: i.size, files: i.files, busy }),
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.size));
    let go = if asked { all.into_iter().filter(|i| free(i, &held)).collect() } else { vec![] };
    (Place { path: path.to_path_buf(), store, asked, rows }, go, held.unsure)
}

fn amount(b: u64) -> String {
    match b {
        0..1_000_000 => format!("{:.0} KB", (b as f64 / 1e3).ceil()),
        1_000_000..1_000_000_000 => format!("{:.0} MB", b as f64 / 1e6),
        _ => format!("{:.1} GB", b as f64 / 1e9),
    }
}

fn folder(asked: &str) -> Result<PathBuf, String> {
    let p = Path::new(asked);
    if !p.exists() {
        return Err(format!("can't find {asked}. Give a folder with films, or a film"));
    }
    let dir = if p.is_dir() { p } else { p.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")) };
    let dir: PathBuf = dir.components().collect();
    let home = if dir.file_name().is_some_and(|n| n == ".postyframes") { dir } else { dir.join(".postyframes") };
    if link(&home) {
        return Err(format!("{} is a link to another place, and tidy never follows one. Give the real folder", home.display()));
    }
    Ok(home)
}

pub fn run(args: &[String]) -> Result<bool, String> {
    let (flags, mut places): (Vec<&String>, Vec<&str>) = (args.iter().filter(|a| a.starts_with("--")).collect(), args.iter().filter(|a| !a.starts_with("--")).map(String::as_str).collect());
    if let Some(f) = flags.iter().find(|f| !["--yes", "--json"].contains(&f.as_str())) {
        return Err(format!("tidy does not know {f}. It takes folders or films, --yes to delete, and --json"));
    }
    let (yes, tell) = (flags.iter().any(|f| *f == "--yes"), flags.iter().any(|f| *f == "--json"));
    if places.is_empty() {
        places.push(".");
    }
    let same = |a: &Path, b: &Path| fs::canonicalize(a).ok().zip(fs::canonicalize(b).ok()).is_some_and(|(a, b)| a == b);
    let store = crate::voice::store().ok();
    let (mut all, mut freed, mut unsure): (Vec<Place>, u64, bool) = (vec![], 0, false);
    let mut could = 0;
    let begun = SystemTime::now();
    for p in places {
        let home = folder(p)?;
        if !home.is_dir() || all.iter().any(|a| same(&a.path, &home)) {
            continue;
        }
        let door = if yes { Some(using::door(&home)) } else { None };
        if let Some(Door::Shut) = door {
            return Err(format!("another program is tidying {} right now. Try again in a moment", home.display()));
        }
        let (place, go, doubt) = look(&home, store.as_ref().is_some_and(|s| same(s, &home)), true);
        unsure |= doubt;
        could += go.iter().map(|i| i.size).sum::<u64>();
        if yes {
            let mut watch = Watch::new(&home);
            freed += go.iter().filter(|i| free(i, watch.now()) && touched(&i.path) <= begun && delete(&i.path)).map(|i| i.size).sum::<u64>();
        }
        all.push(place);
    }
    if let Some(s) = store.filter(|s| s.is_dir() && !all.iter().any(|a| same(&a.path, s))) {
        all.push(look(&s, true, false).0);
    }
    let mut largest: Vec<(&Place, &Row)> = all.iter().flat_map(|p| p.rows.iter().map(move |r| (p, r))).filter(|x| x.1.size > 0).collect();
    largest.sort_by_key(|x| std::cmp::Reverse(x.1.size));
    largest.truncate(3);
    let goes = |p: &Place, r: &Row| p.asked && r.kind.again();
    if tell {
        let row = |p: &Place, r: &Row| json!({"what": r.kind.told().0, "bytes": r.size, "files": r.files, "in_use": r.busy, "tidy_deletes_it": goes(p, r), "to_get_it_back": r.kind.told().1});
        let places: Vec<Value> = all.iter().map(|p| json!({"folder": p.path, "downloads": p.store, "bytes": p.rows.iter().map(|r| r.size).sum::<u64>(), "holds": p.rows.iter().map(|r| row(p, r)).collect::<Vec<_>>()})).collect();
        println!("{}", json!({"places": places, "largest": largest.iter().map(|(p, r)| { let mut v = row(p, r); v["folder"] = json!(p.path); v }).collect::<Vec<_>>(), "can_go": could, "deleted": freed, "unsure": unsure}));
        return Ok(true);
    }
    if !all.iter().any(|p| p.asked) {
        println!("There is no .postyframes folder here, so there is nothing to tidy.");
    }
    for p in &all {
        println!("{}: {}{}", p.path.display(), amount(p.rows.iter().map(|r| r.size).sum()), if p.asked { "" } else { ", for all your films. tidy deletes nothing here" });
        for r in p.rows.iter().filter(|r| r.size > 0) {
            let stays = if goes(p, r) { if r.busy > 0 { format!(" ({} stay: another program may be using them)", amount(r.busy)) } else { String::new() } } else { " (stays)".into() };
            println!("  {:>7}  {}{stays}", amount(r.size), r.kind.told().0);
        }
    }
    if !largest.is_empty() {
        println!("The largest, and what it costs to get them back:");
        largest.iter().enumerate().for_each(|(k, (_, r))| println!("  {}. {}, {}: {}", k + 1, r.kind.told().0, amount(r.size), r.kind.told().1));
    }
    if unsure {
        println!("Nothing can be deleted now: a render may be running that can't be seen from here. Try again 10 minutes after the last one ended.");
    } else if yes {
        println!("Deleted {}. Your films, their files and finished videos were not touched.", amount(freed));
    } else if could > 0 {
        println!("Nothing was deleted. `postyframes tidy --yes` deletes {}; your films, their files and finished videos are never touched.", amount(could));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Shelf(PathBuf);

    impl Shelf {
        fn new(word: &str) -> Shelf {
            let d = std::env::temp_dir().join(format!("postyframes-tidy-{}-{word}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("clips")).unwrap();
            Shelf(d)
        }

        fn put(&self, n: &str, size: usize, seconds: u64) {
            let p = self.0.join(n);
            if n.starts_with("clips/") {
                fs::create_dir_all(&p).unwrap();
                fs::write(p.join("a.jpg"), vec![0; size]).unwrap();
            } else {
                fs::write(&p, vec![0; size]).unwrap();
            }
            let when = SystemTime::now() - Duration::from_secs(seconds);
            fs::File::options().read(true).append(p.is_file()).open(&p).unwrap().set_modified(when).unwrap();
        }

        fn draw(&self, n: &str, seconds: u64) {
            let p = self.0.join(n);
            overview(image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8 * 6, y as u8 * 8, 90])), &p).unwrap();
            fs::File::options().append(true).open(&p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(seconds)).unwrap();
        }

        fn has(&self, n: &str) -> bool {
            self.0.join(n).exists()
        }

        fn limit(&self, most: u64) {
            within(&self.0, &HashSet::new(), most, CALM, 7);
        }
    }

    impl Drop for Shelf {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const A: &str = "aaaaaaaaaaaaaaaa.mp4";
    const B: &str = "bbbbbbbbbbbbbbbb.mp4";
    const C: &str = "cccccccccccccccc.mp4";

    #[test]
    fn in_a_busy_hour_the_folder_stays_near_its_limit() {
        let s = Shelf::new("busy");
        s.put(A, 1000, 30);
        s.put(B, 1000, 200);
        s.put(C, 1000, 300);
        s.limit(2000);
        assert!(s.has(A) && s.has(B) && s.has(C), "up to one and a half times the limit, what is younger than 10 minutes stays");
        s.limit(1000);
        assert!(s.has(A) && !s.has(B) && !s.has(C));
        s.limit(0);
        assert!(s.has(A), "what is younger than two minutes always stays");
    }

    #[test]
    #[cfg(unix)]
    fn pictures_of_clips_go_before_seconds_of_about_the_same_age() {
        let s = Shelf::new("clips");
        s.put(A, 1000, 80_000);
        s.put("clips/dddddddddddddddd", 1000, 4000);
        s.put("clips/eeeeeeeeeeeeeeee", 1000, 700);
        s.limit(2000);
        assert!(s.has(A) && !s.has("clips/dddddddddddddddd") && s.has("clips/eeeeeeeeeeeeeeee"));
        assert!(!s.has("clips/dddddddddddddddd.gone"));
    }

    #[test]
    fn what_an_older_version_made_goes_first_once_it_was_not_used_for_a_day() {
        let s = Shelf::new("older");
        let day = 86_400;
        s.put(A, 1000, 2 * day);
        s.put(B, 1000, 3 * day);
        fs::write(s.0.join("by-0000000000000001.txt"), format!("{A}\n")).unwrap();
        s.limit(1000);
        assert!(s.has(A) && !s.has(B), "the older version was used today, so age alone counts");
        s.put(B, 1000, 3 * day);
        fs::File::options().append(true).open(s.0.join("by-0000000000000001.txt")).unwrap().set_modified(SystemTime::now() - 2 * DAY).unwrap();
        s.limit(1000);
        assert!(!s.has(A) && s.has(B));
        s.limit(1000);
        assert!(!s.has("by-0000000000000001.txt"));
    }

    #[test]
    fn small_things_count_and_what_is_dear_stays() {
        let s = Shelf::new("small");
        let go = ["film-sheet.png", "heard-0123456789abcdef.bin", "key-0123456789abcdef-0.5-0123456789abcdef.txt", "list-7.txt", "gif-7.mp4", "sound-0123456789abcdef.7.raw", "sound-0123456789abcdef.7.part.m4a", "sound-0123456789abcdef.m4a", "0123456789abcdef.7-1.part.mp4"];
        let stay = ["notes.txt", "film.mp4", "asked.json", "numbers.bin", "voice.wav", "gif-demo.mp4", "list-shots.txt", "sound-intro.m4a", "sound-intro.part.m4a", "sound-take.raw", "heard-it.bin", "key-notes.txt", "key-a-b-c.txt"];
        go.iter().chain(&stay).for_each(|n| s.put(n, 100, 9000));
        s.draw("film-sheet.png", 9000);
        s.limit(0);
        assert!(go.iter().all(|n| !s.has(n)) && stay.iter().all(|n| s.has(n)));
    }

    #[test]
    fn only_an_overview_the_program_wrote_itself_goes() {
        let s = Shelf::new("overviews");
        let at = |n: &str| s.0.join(n);
        s.draw("film-sheet.png", 9000);
        s.draw("übersicht 日本-sheet.png", 9000);
        assert_eq!(image::open(at("film-sheet.png")).unwrap().to_rgb8().get_pixel(3, 5).0, [18, 40, 90]);
        let own = image::open(at("film-sheet.png")).unwrap();
        own.save(at("logo-sheet.png")).unwrap();
        fs::copy(at("film-sheet.png"), at("copy-sheet.png")).unwrap();
        let drawn = fs::read(at("film-sheet.png")).unwrap();
        let body = drawn.len() - MARK - END.len();
        let mut other = drawn.clone();
        other[body - 1] ^= 1;
        fs::write(at("painted-sheet.png"), [&other[..body], &mark("painted-sheet.png", body as u64, &drawn[body - 4..body]), &END].concat()).unwrap();
        fs::write(at("longer-sheet.png"), [&drawn[..body], &[0; 9], &drawn[body..]].concat()).unwrap();
        fs::write(at("cut-sheet.png"), &drawn[..drawn.len() - 5]).unwrap();
        fs::write(at("empty-sheet.png"), "").unwrap();
        fs::create_dir(at("folder-sheet.png")).unwrap();
        let (_, go, _) = look(&s.0, false, true);
        let mut names: Vec<String> = go.iter().map(|i| name(&i.path)).collect();
        names.sort();
        assert_eq!(names, ["film-sheet.png", "übersicht 日本-sheet.png"]);
        within(&s.0, &HashSet::new(), 0, Duration::ZERO, 7);
        assert!(!s.has("film-sheet.png") && !s.has("übersicht 日本-sheet.png"));
        for n in ["logo", "copy", "painted", "longer", "cut", "empty", "folder"] {
            assert!(s.has(&format!("{n}-sheet.png")), "{n}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_with_the_name_of_an_overview_is_not_opened() {
        let s = Shelf::new("pipe");
        let at = s.0.join("x-sheet.png");
        assert!(std::process::Command::new("mkfifo").arg(&at).status().unwrap().success());
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || tell.send(ours(&at)));
        assert_eq!(told.recv_timeout(Duration::from_secs(20)), Ok(false));
    }

    #[test]
    fn what_a_program_opened_stays_for_an_hour_in_a_busy_folder() {
        let s = Shelf::new("opened");
        let sound = "sound-0123456789abcdef.m4a";
        s.put(sound, 1000, 300);
        s.put(A, 1000, 300);
        using::opened(&s.0, &s.0.join(sound));
        s.limit(0);
        assert!(!s.has(sound) && !s.has(A), "a program that makes many films does not keep what it opened for the first ones");
        s.put(sound, 1000, 300);
        s.put(A, 1000, 300);
        let _other = using::mark(&s.0, ["*".to_string(), format!("~{sound}")]);
        s.limit(0);
        assert!(s.has(sound) && !s.has(A));
        s.put(sound, 1000, 4000);
        s.limit(0);
        assert!(!s.has(sound), "a program that stays open for days does not switch the limit off");
    }

    #[test]
    fn a_render_that_begins_while_old_files_go_is_seen() {
        let s = Shelf::new("begins");
        let mut watch = Watch::new(&s.0);
        assert!(!watch.now().has(A));
        let _mark = using::mark(&s.0, [A.to_string()]);
        assert!(watch.now().has(A));
    }

    #[test]
    fn a_folder_whose_deletion_was_broken_off_can_go_later() {
        let s = Shelf::new("broken");
        for n in ["physics", "physics.gone"] {
            fs::create_dir_all(s.0.join(n)).unwrap();
            fs::write(s.0.join(n).join("a.bin"), "a").unwrap();
        }
        assert!(delete(&s.0.join("physics")) && !s.has("physics") && !s.has("physics.gone"));
        assert!(kind("physics.gone", false) == Numbers);
    }

    #[test]
    fn the_time_of_a_clip_is_also_read_from_the_file_in_it() {
        let s = Shelf::new("time");
        let p = s.0.join("clips/dddddddddddddddd");
        fs::create_dir_all(&p).unwrap();
        let about = p.join("about.json");
        fs::write(&about, "{}").unwrap();
        let later = SystemTime::now() + DAY;
        fs::File::options().append(true).open(&about).unwrap().set_modified(later).unwrap();
        assert!(touched(&p) > SystemTime::now() + DAY / 2);
    }

    #[test]
    fn a_limit_without_end_deletes_nothing() {
        let s = Shelf::new("endless");
        s.put(A, 1000, 9000);
        s.limit(0xaaaa_aaaa_aaaa_aaab);
        assert!(s.has(A));
    }

    #[test]
    fn what_a_living_render_uses_is_never_offered() {
        let s = Shelf::new("living");
        s.put(A, 1000, 9000);
        s.put(B, 1000, 9000);
        let mark = using::mark(&s.0, [A.to_string()]);
        s.limit(0);
        assert!(s.has(A) && !s.has(B));
        s.put(B, 1000, 9000);
        let names = |x: Vec<Item>| x.iter().map(|i| name(&i.path)).collect::<Vec<_>>();
        let (place, go, unsure) = look(&s.0, false, true);
        assert!(names(go) == [B] && !unsure && place.rows[0].busy == 1000);
        drop(mark);
        assert_eq!(names(look(&s.0, false, true).1).len(), 2);
        let open = using::mark(&s.0, ["*".to_string()]);
        s.put(C, 1000, 0);
        assert_eq!(names(look(&s.0, false, true).1).len(), 2, "what was made since another program began stays");
        drop(open);
        assert_eq!(names(look(&s.0, false, true).1).len(), 3);
        s.put("0123456789abcdef.1-1.part.mp4", 100, 5);
        assert!(look(&s.0, false, true).1.is_empty(), "a render of an older version leaves no mark");
    }
}
