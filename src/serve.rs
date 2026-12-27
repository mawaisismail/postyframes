use crate::{
    key::{self, Key},
    net::{self, Ask, answer},
    pack::{self, About},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub struct Limits {
    pub mb: u64,
    pub disk: u64,
    pub minutes: f64,
    pub length: f64,
    pub jobs: usize,
    pub waiting: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { mb: 500, disk: 4000, minutes: 30.0, length: 1800.0, jobs: 1, waiting: 16 }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Step {
    Waiting,
    Running,
    Done,
    Failed,
    Stopped,
}

struct Job {
    film: String,
    pieces: Vec<usize>,
    step: Step,
    begun: Option<Instant>,
    took: f64,
    load: f64,
    touched: Instant,
    places: Vec<(usize, PathBuf)>,
    sums: HashMap<usize, String>,
    same: bool,
    text: String,
    child: Option<Child>,
}

struct Stored {
    about: About,
    used: Instant,
}

#[derive(Default)]
struct Room {
    films: HashMap<String, Stored>,
    files: HashMap<String, (u64, Instant)>,
    wanted: HashMap<String, (u64, Instant)>,
    jobs: HashMap<u64, Job>,
    count: u64,
}

struct Server {
    root: PathBuf,
    key: Key,
    deaf: AtomicBool,
    limits: Limits,
    room: Mutex<Room>,
    open: AtomicUsize,
}

type Say = (u16, Value);

fn no(code: u16, text: impl Into<String>) -> Say {
    (code, json!({"error": text.into()}))
}

pub fn equal(a: &str, b: &str) -> bool {
    let (a, b) = (Sha256::digest(a), Sha256::digest(b));
    a.iter().zip(b.iter()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

impl Server {
    fn room(&self) -> MutexGuard<'_, Room> {
        self.room.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn film(&self, sum: &str) -> PathBuf {
        self.root.join("films").join(sum)
    }

    fn file(&self, sum: &str) -> PathBuf {
        self.root.join("files").join(sum)
    }

    fn about(&self) -> Value {
        let ffmpeg = pack::ffmpeg();
        let r = self.room();
        let n = |s: Step| r.jobs.values().filter(|j| j.step == s).count();
        let cores = std::env::var("PF_CORES").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        json!({"postyframes": pack::VERSION, "build": pack::BUILD, "on": pack::machine(), "cores": cores, "ffmpeg": ffmpeg, "running": n(Step::Running), "waiting": n(Step::Waiting), "limits": {"mb_for_one_film": self.limits.mb, "minutes_for_one_job": self.limits.minutes, "seconds_of_film": self.limits.length, "jobs_at_once": self.limits.jobs, "jobs_waiting": self.limits.waiting}})
    }

    fn put_film(&self, sum: &str, list: &[u8]) -> Say {
        if pack::digest(list) != sum {
            return no(400, "the list arrived damaged");
        }
        let about = match About::read(list) {
            Ok(a) => a,
            Err(e) => return no(409, e),
        };
        if about.files.iter().fold(0u64, |a, f| a.saturating_add(f.1)) > self.limits.mb << 20 {
            return no(413, format!("the film and its files are larger than {} MB, the limit of this machine (serve --max-mb)", self.limits.mb));
        }
        if about.frames as f64 / about.fps as f64 > self.limits.length {
            return no(413, format!("the film is longer than {} s, the limit of this machine (serve --max-length)", self.limits.length));
        }
        let now = Instant::now();
        {
            let mut r = self.room();
            if let Some(f) = r.films.get_mut(sum) {
                f.used = now;
                return (200, json!({"missing": []}));
            }
            let missing: Vec<String> = about.files.iter().filter(|f| r.files.get(&f.2).is_none_or(|x| x.0 != f.1)).map(|f| f.2.clone()).collect::<HashSet<_>>().into_iter().collect();
            if !missing.is_empty() {
                for f in about.files.iter().filter(|f| missing.contains(&f.2)) {
                    r.wanted.insert(f.2.clone(), (f.1, now));
                }
                return (202, json!({"missing": missing}));
            }
            for f in &about.files {
                if let Some(x) = r.files.get_mut(&f.2) {
                    x.1 = now;
                }
            }
        }
        let new = self.root.join("films").join(format!("new-{}", net::secret()));
        let made = (|| -> std::io::Result<()> {
            fs::create_dir_all(&new)?;
            for (name, _, s) in &about.files {
                let to = new.join(name);
                fs::create_dir_all(to.parent().unwrap_or(&new))?;
                fs::hard_link(self.file(s), &to).or_else(|_| fs::copy(self.file(s), &to).map(|_| ()))?;
            }
            fs::write(new.join(pack::LIST), list)?;
            fs::rename(&new, self.film(sum))
        })();
        if made.is_err() {
            let _ = fs::remove_dir_all(&new);
            if !self.film(sum).join(pack::LIST).exists() {
                return no(507, "the film could not be written. Is the disk full?");
            }
        }
        self.room().films.insert(sum.to_string(), Stored { about, used: now });
        (200, json!({"missing": []}))
    }

    fn put_file(&self, sum: &str, size: u64, from: &mut impl Read) -> Say {
        {
            let mut r = self.room();
            match r.wanted.get(sum) {
                Some(w) if w.0 == size => {}
                Some(_) => return no(400, "the file has another size than the film's list says"),
                None => return no(404, "no film here needs this file"),
            }
            let full: u64 = r.files.values().map(|f| f.0).sum();
            if full + size > self.limits.disk << 20 {
                self.clean(&mut r, Duration::from_secs(60));
                if r.files.values().map(|f| f.0).sum::<u64>() + size > self.limits.disk << 20 {
                    return no(507, format!("this machine keeps {} MB of films at most (serve --max-disk). Old films leave after an hour", self.limits.disk));
                }
            }
        }
        let tmp = self.root.join("files").join(format!("new-{}", net::secret()));
        let start = Instant::now();
        let made = (|| -> Result<String, String> {
            let mut f = fs::File::create(&tmp).map_err(|_| "the file could not be written")?;
            let (mut h, mut left, mut b) = (Sha256::new(), size, vec![0; 1 << 16]);
            while left > 0 {
                let most = b.len().min(left as usize);
                let n = from.read(&mut b[..most]).map_err(|_| "the file stopped arriving")?;
                if n == 0 || start.elapsed() > Duration::from_secs(900) {
                    return Err("the file stopped arriving".into());
                }
                h.update(&b[..n]);
                f.write_all(&b[..n]).map_err(|_| "the file could not be written. Is the disk full?")?;
                left -= n as u64;
            }
            Ok(pack::hex(&h.finalize()))
        })();
        let fine = made.as_deref() == Ok(sum) && fs::rename(&tmp, self.file(sum)).is_ok();
        if !fine {
            let _ = fs::remove_file(&tmp);
            return no(400, made.err().unwrap_or("the file arrived damaged".into()));
        }
        let mut r = self.room();
        r.wanted.remove(sum);
        r.files.insert(sum.to_string(), (size, Instant::now()));
        (200, json!({}))
    }

    fn add(&self, film: &str, pieces: &str) -> Say {
        let mut r = self.room();
        let Some(f) = r.films.get_mut(film) else { return no(404, "this film is not here. Send it first") };
        f.used = Instant::now();
        let most = f.about.keys.len();
        let pieces = match pack::unspan(pieces) {
            Ok(p) if p.iter().all(|i| *i < most) => p,
            _ => return no(400, format!("the pieces of this film are 0-{}", most - 1)),
        };
        if r.jobs.values().filter(|j| j.step == Step::Waiting).count() >= self.limits.waiting {
            return no(429, "this machine has enough jobs waiting. Ask again in a few seconds");
        }
        r.count += 1;
        let id = r.count;
        let now = Instant::now();
        r.jobs.insert(id, Job { film: film.into(), pieces, step: Step::Waiting, begun: None, took: 0.0, load: 0.0, touched: now, places: vec![], sums: HashMap::new(), same: true, text: String::new(), child: None });
        (202, json!({"job": id}))
    }

    fn state(&self, id: u64) -> Say {
        let fresh: Vec<(usize, PathBuf)> = {
            let mut r = self.room();
            let Some(j) = r.jobs.get_mut(&id) else { return no(404, "there is no such job") };
            j.touched = Instant::now();
            j.places.iter().filter(|p| !j.sums.contains_key(&p.0)).cloned().collect()
        };
        let made: Vec<(usize, String)> = fresh.into_iter().filter_map(|(i, p)| Some((i, pack::digest_file(&p).ok()?.0))).collect();
        let mut r = self.room();
        let ahead = r.jobs.iter().filter(|(k, j)| **k < id && matches!(j.step, Step::Waiting | Step::Running)).count();
        let Some(j) = r.jobs.get_mut(&id) else { return no(404, "there is no such job") };
        j.sums.extend(made);
        let word = match j.step {
            Step::Waiting => "waiting",
            Step::Running => "running",
            Step::Done => "done",
            Step::Failed => "failed",
            Step::Stopped => "stopped",
        };
        let took = if j.step == Step::Running { j.begun.map_or(0.0, |b| b.elapsed().as_secs_f64()) } else { j.took };
        let mut done: Vec<_> = j.sums.iter().map(|(i, s)| json!([i, s])).collect();
        done.sort_by_key(|d| d[0].as_u64());
        (200, json!({"job": id, "state": word, "pieces": j.pieces, "done": done, "seconds": (took * 100.0).round() / 100.0, "loading": (j.load * 100.0).round() / 100.0, "ahead": ahead, "same": j.same, "text": j.text}))
    }

    fn piece(&self, id: u64, i: usize) -> Result<Vec<u8>, Say> {
        let place = self.room().jobs.get(&id).and_then(|j| j.places.iter().find(|p| p.0 == i)).map(|p| p.1.clone());
        place.and_then(|p| fs::read(p).ok()).ok_or_else(|| no(404, "this piece is not drawn yet"))
    }

    fn stop(&self, id: u64) -> Say {
        let mut r = self.room();
        let Some(j) = r.jobs.get_mut(&id) else { return no(404, "there is no such job") };
        if let Some(c) = &mut j.child {
            let _ = c.kill();
        }
        if matches!(j.step, Step::Waiting | Step::Running) {
            j.step = Step::Stopped;
            j.text = "it was no longer needed".into();
        }
        (200, json!({}))
    }

    fn next(&self) -> Option<(u64, String, Vec<usize>, String)> {
        let mut r = self.room();
        let id = r.jobs.iter().filter(|j| j.1.step == Step::Waiting).map(|j| *j.0).min()?;
        let j = r.jobs.get_mut(&id)?;
        j.step = Step::Running;
        j.begun = Some(Instant::now());
        let (film, pieces) = (j.film.clone(), j.pieces.clone());
        let encoder = r.films.get(&film)?.about.encoder.clone();
        Some((id, film, pieces, encoder))
    }

    fn work(&self, id: u64, film: &str, pieces: &[usize], encoder: &str) {
        let dir = self.film(film);
        let log = self.root.join("logs").join(format!("{id}.txt"));
        let keep = ["PATH", "HOME", "USERPROFILE", "TMPDIR", "TEMP", "TMP", "SYSTEMROOT", "LANG", "PF_CORES", "PF_LANES", "PF_MEMORY", "PF_CODEC_DIR", "LD_LIBRARY_PATH", "FONTCONFIG_PATH", "FONTCONFIG_FILE"];
        let run = std::env::current_exe().and_then(|me| {
            let mut c = Command::new(me);
            c.env_clear().envs(keep.iter().filter_map(|k| Some((*k, std::env::var_os(k)?))));
            if encoder == "openh264" {
                c.env("PF_ENCODER", encoder);
            }
            c.arg("part-here").arg(&dir).arg(pack::spans(pieces)).current_dir(&dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(fs::File::create(&log)?).spawn()
        });
        let end = |step: Step, text: String| {
            let mut r = self.room();
            if let Some(j) = r.jobs.get_mut(&id) {
                j.took = j.begun.map_or(0.0, |b| b.elapsed().as_secs_f64());
                j.child = None;
                if j.step == Step::Running {
                    (j.step, j.text) = (step, text);
                }
            }
        };
        let mut run = match run {
            Ok(r) => r,
            Err(e) => return end(Step::Failed, format!("the render could not start: {e}")),
        };
        let out = run.stdout.take();
        {
            let mut r = self.room();
            match r.jobs.get_mut(&id) {
                Some(j) if j.step == Step::Running => j.child = Some(run),
                _ => {
                    let _ = run.kill();
                    let _ = run.wait();
                    return;
                }
            }
        }
        std::thread::scope(|s| {
            s.spawn(|| {
                let Some(out) = out else { return };
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                    let places = v["places"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_u64()? as usize, dir.join(".postyframes").join(Path::new(p[1].as_str()?).file_name()?)))).collect();
                    if let Some(j) = self.room().jobs.get_mut(&id) {
                        (j.places, j.same, j.load) = (places, v["same"] == true, j.begun.map_or(0.0, |b| b.elapsed().as_secs_f64()));
                    }
                }
            });
            let start = Instant::now();
            let most = Duration::from_secs_f64(self.limits.minutes * 60.0);
            let code = loop {
                {
                    let mut r = self.room();
                    let Some(j) = r.jobs.get_mut(&id) else { break None };
                    let left = start.elapsed() > most;
                    let alone = j.touched.elapsed() > Duration::from_secs(120);
                    let Some(c) = &mut j.child else { break None };
                    if left || alone {
                        let _ = c.kill();
                        let _ = c.wait();
                        j.step = if left { Step::Failed } else { Step::Stopped };
                        j.text = if left { format!("the job took longer than {} minutes, the limit of this machine (serve --max-minutes)", self.limits.minutes) } else { "nobody asked for it any more".into() };
                        break None;
                    }
                    if let Ok(Some(code)) = c.try_wait() {
                        break Some(code);
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            };
            match code {
                Some(c) if c.success() => end(Step::Done, String::new()),
                _ => {
                    let said = fs::read_to_string(&log).unwrap_or_default();
                    let said: String = said.replace(&format!("{}", dir.display()), "the film's folder").trim().chars().rev().take(1500).collect::<Vec<_>>().into_iter().rev().collect();
                    end(Step::Failed, if said.is_empty() { "the render stopped without a word. Did the machine run out of memory?".into() } else { said });
                }
            }
        });
        let _ = fs::remove_file(&log);
    }

    fn clean(&self, r: &mut Room, age: Duration) {
        r.jobs.retain(|_, j| matches!(j.step, Step::Waiting | Step::Running) || j.touched.elapsed() < age);
        r.jobs.values_mut().filter(|j| j.step == Step::Waiting && j.touched.elapsed() > Duration::from_secs(120)).for_each(|j| j.step = Step::Stopped);
        r.wanted.retain(|_, w| w.1.elapsed() < age);
        let busy: HashSet<&String> = r.jobs.values().map(|j| &j.film).collect();
        let old: Vec<String> = r.films.iter().filter(|(k, f)| f.used.elapsed() > age && !busy.contains(k)).map(|(k, _)| k.clone()).collect();
        for k in old {
            r.films.remove(&k);
            let _ = fs::remove_dir_all(self.film(&k));
        }
        let needed: HashSet<&String> = r.films.values().flat_map(|f| f.about.files.iter().map(|x| &x.2)).collect();
        let gone: Vec<String> = r.files.iter().filter(|(k, f)| f.1.elapsed() > age && !needed.contains(k)).map(|(k, _)| k.clone()).collect();
        for k in gone {
            r.files.remove(&k);
            let _ = fs::remove_file(self.file(&k));
        }
    }

    fn route(&self, a: &Ask, body: &mut BufReader<&TcpStream>) -> Result<Vec<u8>, Say> {
        let local = |h: &str| ["localhost", "127.0.0.1", "[::1]"].contains(&h.rsplit_once(':').filter(|x| !x.1.contains(']')).map_or(h, |x| x.0));
        if a.head("origin").is_some() || a.head("sec-fetch-site").is_some() {
            return Err(no(403, "web pages can't use this machine"));
        }
        let token = match self.key.now() {
            Ok(t) => t,
            Err(m) => {
                if !self.deaf.swap(true, Ordering::SeqCst) {
                    eprintln!("Nobody is let in: {m}");
                }
                std::thread::sleep(Duration::from_millis(300));
                return Err(no(401, "this machine can't read its own token, so it lets nobody in. It says why where it runs"));
            }
        };
        self.deaf.store(false, Ordering::SeqCst);
        match &token {
            Some(t) if !a.head("authorization").and_then(|h| h.strip_prefix("Bearer ")).is_some_and(|h| equal(h, t)) => {
                std::thread::sleep(Duration::from_millis(300));
                return Err(no(401, "the token is missing or wrong. Name a file with the token of this machine: --token-file token.txt, or PF_TOKEN_FILE"));
            }
            None if !a.head("host").is_some_and(local) => return Err(no(403, "only from this computer")),
            _ => {}
        }
        let parts: Vec<&str> = a.path.trim_matches('/').split('/').collect();
        let number = |s: &str| s.parse::<u64>().map_err(|_| no(404, "there is no such job"));
        Err(match (a.method.as_str(), &parts[..]) {
            ("GET", [""]) => (200, self.about()),
            ("PUT", ["v1", "films", sum]) if pack::is_sum(sum) => {
                if a.size > 4 << 20 {
                    return Err(no(413, "the film's list is too large"));
                }
                let mut b = vec![];
                body.take(a.size).read_to_end(&mut b).map_err(|_| no(400, "the list stopped arriving"))?;
                self.put_film(sum, &b)
            }
            ("PUT", ["v1", "files", sum]) if pack::is_sum(sum) => self.put_file(sum, a.size, body),
            ("POST", ["v1", "jobs"]) => self.add(a.value("film"), a.value("pieces")),
            ("GET", ["v1", "jobs", id]) => self.state(number(id)?),
            ("DELETE", ["v1", "jobs", id]) => self.stop(number(id)?),
            ("GET", ["v1", "jobs", id, "pieces", i]) => return self.piece(number(id)?, number(i)? as usize),
            _ => no(404, "there is nothing here"),
        })
    }

    fn meet(&self, s: TcpStream) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(60)));
        let _ = s.set_nodelay(true);
        let mut r = BufReader::new(&s);
        let a = match Ask::read(&mut r) {
            Ok(a) => a,
            Err((c, t)) => {
                let _ = answer(&s, c, "application/json", no(c, t).1.to_string().as_bytes());
                return;
            }
        };
        if a.head("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
            let _ = (&s).write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        let _ = match self.route(&a, &mut r) {
            Ok(b) => answer(&s, 200, "application/octet-stream", &b),
            Err((c, v)) => answer(&s, c, "application/json", v.to_string().as_bytes()),
        };
        let _ = s.shutdown(std::net::Shutdown::Write);
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        let _ = std::io::copy(&mut r.take(1 << 20), &mut std::io::sink());
    }
}

fn folder(given: Option<PathBuf>, port: u16) -> Result<PathBuf, String> {
    let root = match given {
        Some(p) => p,
        None => {
            key::folder().map_err(|e| format!("{e}. Or give a folder for the films with --folder"))?.join(port.to_string())
        }
    };
    let say = |e: std::io::Error| format!("can't use {}: {e}", root.display());
    let mark = root.join("postyframes-serve");
    if root.exists() && !mark.exists() && fs::read_dir(&root).map_err(say)?.next().is_some() {
        return Err(format!("{} has other files in it. The server empties its folder when it starts, so give it a new one", root.display()));
    }
    fs::create_dir_all(&root).map_err(say)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).map_err(say)?;
    }
    fs::write(&mark, "The render server of postyframes empties this folder when it starts.\n").map_err(say)?;
    for d in ["films", "files", "logs"] {
        let _ = fs::remove_dir_all(root.join(d));
        fs::create_dir_all(root.join(d)).map_err(say)?;
    }
    root.canonicalize().map_err(say)
}

pub fn start(listen: SocketAddr, key: Key, limits: Limits, at: Option<PathBuf>) -> Result<(SocketAddr, PathBuf), String> {
    if !listen.ip().is_loopback() && key.none() {
        return Err("a server that other machines can reach needs a secret token. `postyframes serve --share` makes one".into());
    }
    let door = TcpListener::bind(listen).map_err(|e| format!("can't listen on {listen}: {e}"))?;
    let real = door.local_addr().map_err(|e| e.to_string())?;
    let root = folder(at, real.port())?;
    let jobs = limits.jobs;
    let s = Arc::new(Server { root: root.clone(), key, deaf: AtomicBool::new(false), limits, room: Mutex::default(), open: AtomicUsize::new(0) });
    for _ in 0..jobs {
        let s = s.clone();
        std::thread::spawn(move || loop {
            match s.next() {
                Some((id, film, pieces, encoder)) => s.work(id, &film, &pieces, &encoder),
                None => std::thread::sleep(Duration::from_millis(40)),
            }
        });
    }
    let old = s.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        old.clean(&mut old.room(), Duration::from_secs(3600));
    });
    std::thread::spawn(move || {
        for c in door.incoming().flatten() {
            if s.open.fetch_add(1, Ordering::SeqCst) >= 64 {
                s.open.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let s = s.clone();
            std::thread::spawn(move || {
                s.meet(c);
                s.open.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok((real, root))
}

fn lan() -> Option<IpAddr> {
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    probe.connect("192.0.2.1:9").ok()?;
    Some(probe.local_addr().ok()?.ip()).filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
}

fn copy(at: &Path, host: &str) -> String {
    let user = ["USER", "USERNAME"].iter().find_map(|k| std::env::var(k).ok()).filter(|u| !u.is_empty()).map_or(String::new(), |u| format!("{u}@"));
    if cfg!(windows) {
        return format!("(copy it there from here) scp \"{}\" <name>@<that computer>:token.txt", at.display());
    }
    let from = format!("{user}{host}:{}", at.display());
    if from.bytes().all(|b| b.is_ascii_alphanumeric() || b"@:/._-".contains(&b)) { format!("scp -p {from} token.txt") } else { format!("scp -p \"{from}\" token.txt") }
}

fn renew() -> Result<bool, String> {
    let at = key::renew()?;
    println!("A new token is in {}. Only you can read that file. The old token no longer works, also for a server that is running now.", at.display());
    println!("Copy the file to your other computers again: `postyframes serve --share` says how.");
    if ["PF_TOKEN", "PF_TOKEN_FILE"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty())) {
        println!("PF_TOKEN or PF_TOKEN_FILE is set here. Your own token wins over this file.");
    }
    Ok(true)
}

pub fn command(raw: &[String]) -> Result<bool, String> {
    let (mut listen, mut limits, mut at, mut file, mut share) = (None, Limits::default(), None, None, false);
    let mut it = raw.iter();
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().cloned().ok_or(format!("{x} needs {what}"));
        let number = |v: String| v.parse::<f64>().ok().filter(|n| *n > 0.0 && n.is_finite()).ok_or(format!("{x} {v} is not a number above 0"));
        match x.as_str() {
            "--listen" => listen = Some(value("an address, like --listen 0.0.0.0:7500")?),
            "--share" => share = true,
            "--new-token" if raw.len() == 1 => return renew(),
            "--new-token" => return Err("--new-token goes alone: postyframes serve --new-token. A server that is running takes the new one by itself".into()),
            "--token-file" => file = Some(value("a file that holds the token")?),
            "--folder" => at = Some(PathBuf::from(value("a folder for the films while they are drawn")?)),
            "--max-mb" => limits.mb = number(value("megabytes for one film")?)? as u64,
            "--max-disk" => limits.disk = number(value("megabytes for all films")?)? as u64,
            "--max-minutes" => limits.minutes = number(value("minutes for one job")?)?,
            "--max-length" => limits.length = number(value("seconds of film")?)?,
            "--jobs" => limits.jobs = (number(value("how many jobs at once")?)? as usize).clamp(1, 64),
            "--max-waiting" => limits.waiting = number(value("how many jobs may wait")?)? as usize,
            _ => return Err(format!("serve does not know {x}. It knows --share, --new-token, --listen 0.0.0.0:7500, --token-file, --folder, --jobs, --max-waiting, --max-mb, --max-disk, --max-minutes and --max-length")),
        }
    }
    let listen = listen.unwrap_or(format!("{}:{}", if share { "0.0.0.0" } else { "127.0.0.1" }, net::PORT));
    let listen = if listen.contains(':') { listen } else { format!("{listen}:{}", net::PORT) };
    let to: SocketAddr = listen.replace("localhost", "127.0.0.1").parse().map_err(|_| format!("\"{listen}\" is not an address to listen on. Use 127.0.0.1:7500 for this computer only, or 0.0.0.0:7500 for all networks"))?;
    let key = Key::new(file.as_deref(), share || !to.ip().is_loopback())?;
    let locked = !key.none();
    let made = if let Key::Made(at) = &key { Some(at.clone()) } else { None };
    let text = format!("Limits: {} MB for one film, {} s of film, {} minutes for one job, {} at once, {} waiting.", limits.mb, limits.length, limits.minutes, limits.jobs, limits.waiting);
    let (real, root) = start(to, key, limits, at)?;
    let mut lines = vec![];
    lines.push(format!("postyframes {} draws films for other machines on {real}{}", pack::VERSION, if locked { ", with the token" } else { ". Only this computer can reach it, no token is needed" }));
    lines.push(format!("{text} Films stay in {} for an hour after their last use.", root.display()));
    let host = if to.ip().is_unspecified() { lan().filter(|ip| net::near(*ip)).map_or("<address of this machine>".into(), |ip| ip.to_string()) } else { real.to_string().rsplit_once(':').map_or(String::new(), |x| x.0.to_string()) };
    let reach = format!("{host}:{}", real.port());
    if locked {
        lines.push(match &made {
            Some(at) => format!("The token is in {}. Only you can read that file, and the token is never printed. On the computer with the film:\n  {}", at.display(), copy(at, &host)),
            None => "The token is your own. On the computer with the film, with the same token in token.txt:".into(),
        });
        lines.push(format!("  postyframes machines {reach} --token-file token.txt"));
        lines.push(format!("  postyframes render film.html -o film.mp4 --on here,{reach} --token-file token.txt"));
        if made.is_some() {
            lines.push("More machines use the same token: copy the file to .postyframes/serve/token in your home folder there, then run `postyframes serve --share`.".into());
        }
    } else {
        lines.push(format!("Use it: postyframes render film.html -o film.mp4 --on {reach}"));
    }
    if pack::ffmpeg() == "none" {
        let then = if cfg!(windows) { "Install it, then start this server again in a new window" } else { "Install it; this server finds it without a new start" };
        lines.push(format!("ffmpeg was not found here. Without it this machine can't help a computer that renders with ffmpeg. {then}."));
    }
    if to.ip().is_unspecified() {
        let one = if host.starts_with('<') { "192.168.1.20".to_string() } else { host.clone() };
        lines.push(format!("It listens on every network of this computer, a public Wi-Fi too. For one network only, name its address: --listen {one}:{}", real.port()));
    }
    if !real.ip().is_loopback() {
        lines.push("The connection is not encrypted. Keep it on a private network (WireGuard, Tailscale) or behind a proxy with TLS, never open on the internet.".into());
    }
    let _ = std::io::stdout().write_all((lines.join("\n") + "\n").as_bytes()).and_then(|_| std::io::stdout().flush());
    loop {
        std::thread::park();
    }
}
