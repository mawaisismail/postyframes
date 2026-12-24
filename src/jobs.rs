use crate::beat::MARK;
use serde_json::{Value, json};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

pub const FOLDER: &str = "{folder}";

pub struct Ask {
    pub args: Vec<String>,
    pub place: Option<PathBuf>,
    pub end: End,
    pub files: Vec<(&'static str, String)>,
}

#[derive(Clone)]
pub enum End {
    Text { soft: bool },
    Written(PathBuf),
    Pictures,
    Moments(Vec<f64>, bool),
    Sound(bool),
}

#[derive(Default)]
struct State {
    child: Option<Child>,
    out: Vec<u8>,
    err: Vec<u8>,
    behind: Option<String>,
    stopped: bool,
    result: Option<Value>,
}

pub struct Job {
    key: u64,
    stamp: u64,
    begun: Instant,
    reads: Vec<PathBuf>,
    writes: Vec<PathBuf>,
    heavy: bool,
    state: Mutex<State>,
    bell: Condvar,
}

static JOBS: Mutex<Vec<Arc<Job>>> = Mutex::new(vec![]);
static COUNT: AtomicUsize = AtomicUsize::new(0);

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn patience() -> Duration {
    Duration::from_secs_f64(std::env::var("PF_ANSWER").ok().and_then(|v| v.parse::<f64>().ok()).filter(|v| (0.1..=86_400.0).contains(v)).unwrap_or(25.0))
}

fn full(path: &str, place: Option<&Path>) -> PathBuf {
    let path = place.map_or(PathBuf::from(path), |p| p.join(path));
    std::path::absolute(&path).unwrap_or(path)
}

fn named(file: &Path) -> Vec<PathBuf> {
    let kind = file.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    if !["html", "css", "gltf"].contains(&kind.as_str()) {
        return vec![];
    }
    let home = file.parent().unwrap_or(Path::new(""));
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut all: Vec<PathBuf> = text.split(['"', '\'', '(', ')', ',', '\n']).map(str::trim).filter(|w| w.contains('.') && w.len() < 300 && !w.starts_with("data:")).map(|w| home.join(w)).filter(|p| p.is_file()).collect();
    all.sort();
    all.dedup();
    all
}

fn inside(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    all.retain(|p| {
        let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        let kind = p.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
        !name.starts_with('.') && name != "node_modules" && !name.ends_with(".said.json") && (p.is_dir() || ["html", "csv", "json"].contains(&kind.as_str()))
    });
    all.sort();
    all
}

fn stamp(files: &[PathBuf], made: &[PathBuf]) -> u64 {
    let mut h = DefaultHasher::new();
    crate::memo::program().hash(&mut h);
    let mut met: Vec<PathBuf> = vec![];
    let mut next = files.to_vec();
    while let Some(f) = next.pop() {
        if met.contains(&f) || made.contains(&f) || met.len() > 2000 {
            continue;
        }
        match std::fs::metadata(&f) {
            Ok(m) if m.is_dir() => {
                f.hash(&mut h);
                next.extend(inside(&f));
            }
            Ok(m) => {
                (&f, m.len(), m.modified().ok()).hash(&mut h);
                next.extend(named(&f));
            }
            Err(_) => {}
        }
        met.push(f);
    }
    h.finish()
}

fn near(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

impl Job {
    fn done(&self) -> bool {
        hold(&self.state).result.is_some()
    }

    fn wait(&self, until: Option<Instant>) -> Option<Value> {
        let mut s = hold(&self.state);
        loop {
            if s.result.is_some() {
                return s.result.clone();
            }
            s = match until {
                None => self.bell.wait(s).unwrap_or_else(|e| e.into_inner()),
                Some(end) => {
                    let left = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
                    self.bell.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0
                }
            };
        }
    }

    pub fn stop(&self) {
        let mut s = hold(&self.state);
        s.stopped = true;
        if let Some(c) = &mut s.child {
            let _ = c.kill();
        }
    }

    fn finish(&self, value: Value) {
        let mut s = hold(&self.state);
        s.child = None;
        s.result = Some(value);
        self.bell.notify_all();
    }

    fn so_far(&self) -> (String, String) {
        let s = hold(&self.state);
        let err = String::from_utf8_lossy(&s.err);
        let line = err.lines().rev().find_map(|l| l.strip_prefix(MARK)).map(String::from);
        (s.behind.clone().or(line).unwrap_or("starting".into()), String::from_utf8_lossy(&s.out).trim().to_string())
    }
}

fn drain(mut pipe: impl Read + Send + 'static, job: Arc<Job>, out: bool) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut part = [0u8; 8192];
        while let Ok(n @ 1..) = pipe.read(&mut part) {
            let mut s = hold(&job.state);
            if out { &mut s.out } else { &mut s.err }.extend_from_slice(&part[..n]);
        }
    })
}

fn work(job: &Arc<Job>, ask: &Ask, before: &[Arc<Job>], folder: &Path) -> Value {
    for b in before {
        hold(&job.state).behind = Some("waiting for the call before it, which works on the same files or is another render".into());
        b.wait(None);
    }
    for (name, text) in &ask.files {
        if let Err(m) = std::fs::write(folder.join(name), text) {
            return super::mcp::wrong(format!("can't write {}: {m}", folder.join(name).display()));
        }
    }
    let place = folder.to_string_lossy();
    let args: Vec<String> = ask.args.iter().map(|a| a.replace(FOLDER, &place)).collect();
    let made = std::env::current_exe().map_err(|e| e.to_string()).and_then(|me| {
        let mut c = Command::new(me);
        c.args(&args).env("PF_BEAT", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(p) = ask.place.as_ref().filter(|p| p.is_dir()) {
            c.current_dir(p);
        }
        let mut s = hold(&job.state);
        s.behind = None;
        if s.stopped {
            return Err("this call was cancelled".into());
        }
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let pipes = (child.stdout.take(), child.stderr.take());
        s.child = Some(child);
        Ok(pipes)
    });
    let pipes = match made {
        Ok(p) => p,
        Err(m) => return super::mcp::wrong(m),
    };
    let readers = [pipes.0.map(|p| drain(p, job.clone(), true)), pipes.1.map(|p| drain(p, job.clone(), false))];
    readers.into_iter().flatten().for_each(|r| {
        let _ = r.join();
    });
    let (child, out, err) = {
        let mut s = hold(&job.state);
        (s.child.take(), std::mem::take(&mut s.out), std::mem::take(&mut s.err))
    };
    let ok = child.is_some_and(|mut c| c.wait().is_ok_and(|s| s.success()));
    let err: String = String::from_utf8_lossy(&err).split_inclusive('\n').filter(|l| !l.starts_with(MARK) && !crate::render::passing(l)).collect();
    let text = format!("{}{err}", String::from_utf8_lossy(&out));
    let text = if text.trim().is_empty() && !ok { "The program stopped without a word. The machine may have run out of memory: call again, it goes on from what is finished".into() } else { text };
    super::mcp::answer(&args, text.trim(), ok, &ask.end, folder)
}

fn folder() -> PathBuf {
    let name = format!("postyframes-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let spots = [std::env::temp_dir(), std::env::current_dir().unwrap_or_default().join(".postyframes")];
    spots.iter().map(|s| s.join(&name)).find(|d| std::fs::create_dir_all(d).is_ok()).unwrap_or(spots[0].join(&name))
}

pub fn open(ask: Ask) -> Arc<Job> {
    let place = ask.place.as_deref();
    let out = ask.args.iter().position(|a| a == "-o").map(|i| i + 1);
    let files: Vec<PathBuf> = ask.args.iter().enumerate().skip(1).filter(|(i, a)| Some(*i) != out && !a.starts_with('-')).map(|(_, a)| full(a, place)).filter(|p| p.exists()).collect();
    let mut writes: Vec<PathBuf> = out.and_then(|i| ask.args.get(i)).filter(|a| !a.starts_with(FOLDER)).map(|a| full(a, place)).into_iter().collect();
    if let End::Written(to) = &ask.end {
        writes.push(to.clone());
    }
    let stamp = stamp(&files, &writes);
    let command = ask.args.first().map_or("", String::as_str);
    let edits = command == "apply" || command == "back" && ask.args.len() > 2;
    if edits {
        writes.extend(files.iter().cloned());
    }
    let mut h = DefaultHasher::new();
    (&ask.args, &ask.place, &ask.files).hash(&mut h);
    let key = h.finish();
    let heavy = matches!(command, "render" | "embed" | "refresh" | "pack" | "join");
    let mut jobs = hold(&JOBS);
    if let Some(i) = jobs.iter().position(|j| j.key == key) {
        let fresh = (edits || jobs[i].stamp == stamp) && (!jobs[i].done() || writes.iter().all(|w| w.exists()));
        if fresh {
            return jobs[i].clone();
        }
        jobs.remove(i).stop();
    }
    jobs.retain(|j| !j.done() || j.begun.elapsed() < Duration::from_secs(3600));
    let before: Vec<Arc<Job>> = jobs
        .iter()
        .filter(|j| !j.done())
        .filter(|j| heavy && j.heavy || j.writes.iter().any(|w| files.iter().chain(&writes).any(|f| near(f, w))) || writes.iter().any(|w| j.reads.iter().any(|f| near(f, w))))
        .cloned()
        .collect();
    let job = Arc::new(Job { key, stamp, begun: Instant::now(), reads: files, writes, heavy, state: Mutex::default(), bell: Condvar::new() });
    jobs.push(job.clone());
    drop(jobs);
    let own = job.clone();
    std::thread::spawn(move || {
        let folder = folder();
        let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&own, &ask, &before, &folder))).unwrap_or_else(|_| super::mcp::wrong("the answer could not be put together. Call again".into()));
        let _ = std::fs::remove_dir_all(&folder);
        own.finish(value);
    });
    job
}

pub fn answer(job: &Arc<Job>, name: &str, until: Instant, tell: Option<&dyn Fn(f64, &str)>) -> Value {
    let begun = Instant::now();
    let step = Duration::from_secs_f64((patience().as_secs_f64() / 6.0).min(4.0));
    loop {
        let stop = if tell.is_some() { until.min(Instant::now() + step) } else { until };
        if let Some(v) = job.wait(Some(stop)) {
            hold(&JOBS).retain(|j| !Arc::ptr_eq(j, job));
            return v;
        }
        if Instant::now() >= until {
            break;
        }
        if let Some(t) = tell {
            t(begun.elapsed().as_secs_f64(), &job.so_far().0);
        }
    }
    let (doing, had) = job.so_far();
    let kept = if matches!(name, "render" | "refresh" | "embed") { "Finished seconds are kept. " } else { "" };
    let mut text = format!("Not finished yet: {doing}. Nothing is wrong, the work goes on by itself. {kept}Call {name} again with exactly the same values: it answers when it is done, or after {:.0} s with how far it is. A film you change before that starts again.", patience().as_secs_f64());
    if !had.is_empty() {
        text += &format!("\n\nFinished so far:\n{}", super::mcp::spoken(had.trim()));
    }
    json!({"content": [{"type": "text", "text": text}], "isError": false})
}

pub fn stop_all() {
    hold(&JOBS).drain(..).for_each(|j| j.stop());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_call_makes_itself_does_not_count_as_a_change() {
        let home = std::env::temp_dir().join(format!("postyframes-{}-stamp", std::process::id()));
        let new = home.join("new");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("a.html"), "<film/>").unwrap();
        let (files, made) = ([home.clone()], [new.clone()]);
        let before = stamp(&files, &made);
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("a.json"), "{}").unwrap();
        assert_eq!(stamp(&files, &made), before);
        assert_ne!(stamp(&files, &[]), before);
        std::fs::write(home.join("b.html"), "<film/>").unwrap();
        assert_ne!(stamp(&files, &made), before);
        let _ = std::fs::remove_dir_all(home);
    }
}
