use std::{
    any::Any,
    alloc::{GlobalAlloc, Layout, System},
    cell::{Cell, UnsafeCell},
    collections::HashMap,
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering},
    },
};

pub const MB: usize = 1 << 20;
const STEP: isize = 256 * 1024;

static LIVE: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static OWN: Cell<isize> = const { Cell::new(0) };
    static HERE: Cell<isize> = const { Cell::new(0) };
    static TOP: Cell<isize> = const { Cell::new(0) };
}

pub struct Counted;

fn count(n: isize) {
    let _ = OWN.try_with(|own| {
        let v = own.get() + n;
        if v.abs() >= STEP {
            LIVE.fetch_add(v, Ordering::Relaxed);
            own.set(0);
        } else {
            own.set(v);
        }
    });
    let _ = HERE.try_with(|here| {
        let v = here.get() + n;
        here.set(v);
        let _ = TOP.try_with(|top| top.set(top.get().max(v)));
    });
}

const BIG: usize = 256 * 1024;
const PAGE: usize = 16 * 1024;
static KEPT: AtomicUsize = AtomicUsize::new(64 * MB);

fn class(n: usize) -> usize {
    let step = (n.next_power_of_two() / 8).max(PAGE);
    n.div_ceil(step) * step
}

struct Shelf {
    busy: AtomicBool,
    slots: UnsafeCell<([(usize, usize); 96], usize)>,
}

unsafe impl Sync for Shelf {}

static SHELF: Shelf = Shelf { busy: AtomicBool::new(false), slots: UnsafeCell::new(([(0, 0); 96], 0)) };

impl Shelf {
    fn hold<T>(&self, work: impl FnOnce(&mut [(usize, usize); 96], &mut usize) -> T) -> T {
        while self.busy.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            std::hint::spin_loop();
        }
        let (slots, sum) = unsafe { &mut *self.slots.get() };
        let out = work(slots, sum);
        self.busy.store(false, Ordering::Release);
        out
    }

    fn take(&self, size: usize) -> Option<usize> {
        self.hold(|slots, sum| {
            let i = slots.iter().position(|s| s.1 == size)?;
            let at = slots[i].0;
            slots.copy_within(i + 1.., i);
            slots[95] = (0, 0);
            *sum -= size;
            Some(at)
        })
    }

    fn put(&self, at: usize, size: usize) {
        let mut gone = [(0usize, 0usize); 97];
        let most = KEPT.load(Ordering::Relaxed);
        self.hold(|slots, sum| {
            let mut n = 0;
            while *sum + size > most && slots[0].1 > 0 || slots[95].1 > 0 {
                gone[n] = slots[0];
                n += 1;
                *sum -= slots[0].1;
                slots.copy_within(1.., 0);
                slots[95] = (0, 0);
            }
            if size > most {
                gone[n] = (at, size);
                return;
            }
            let free = slots.iter().position(|s| s.1 == 0).unwrap_or(95);
            slots[free] = (at, size);
            *sum += size;
        });
        gone.iter().take_while(|g| g.1 > 0).for_each(|g| unsafe { pages::give(g.0 as *mut u8, g.1) });
    }
}

#[cfg(unix)]
mod pages {
    pub unsafe fn get(size: usize) -> *mut u8 {
        let p = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) };
        if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p as *mut u8 }
    }

    pub unsafe fn give(p: *mut u8, size: usize) {
        unsafe { libc::munmap(p as *mut libc::c_void, size) };
    }
}

#[cfg(windows)]
mod pages {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(at: *mut u8, size: usize, kind: u32, guard: u32) -> *mut u8;
        fn VirtualFree(at: *mut u8, size: usize, kind: u32) -> i32;
    }

    pub unsafe fn get(size: usize) -> *mut u8 {
        unsafe { VirtualAlloc(std::ptr::null_mut(), size, 0x3000, 0x04) }
    }

    pub unsafe fn give(p: *mut u8, _: usize) {
        unsafe { VirtualFree(p, 0, 0x8000) };
    }
}

#[cfg(not(any(unix, windows)))]
mod pages {
    pub unsafe fn get(_: usize) -> *mut u8 {
        std::ptr::null_mut()
    }

    pub unsafe fn give(_: *mut u8, _: usize) {}
}

fn big(l: &Layout) -> bool {
    l.size() >= BIG && l.align() <= 4096
}

static TRACK: AtomicBool = AtomicBool::new(false);
type Blocks = HashMap<usize, (usize, [usize; 24])>;
static BLOCKS: Mutex<Option<Blocks>> = Mutex::new(None);
thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });

unsafe extern "C" {
    fn backtrace(to: *mut *mut libc::c_void, n: libc::c_int) -> libc::c_int;
}

fn note(p: usize, size: usize) {
    if !TRACK.load(Ordering::Relaxed) || BUSY.try_with(|b| b.replace(true)).unwrap_or(true) {
        return;
    }
    let mut at = [0usize; 24];
    if size > 0 {
        unsafe { backtrace(at.as_mut_ptr().cast(), 24) };
    }
    if let Some(all) = BLOCKS.lock().unwrap().as_mut() {
        if size > 0 { all.insert(p, (size, at)); } else { all.remove(&p); }
    }
    let _ = BUSY.try_with(|b| b.set(false));
}

pub fn point(name: &str) {
    if std::env::var_os("PF_LEDGER").is_none() { return; }
    settle();
    let rss = number(&std::fs::read_to_string("/proc/self/status").unwrap_or_default(), "RssAnon:").unwrap_or(0) / 1024;
    let (maps, nooks, _) = crate::world::keeps();
    eprintln!("LEDGER point {name}: in use {} MB, resident {rss}, shelf {}, store says {}, shadow maps {maps}, light grids {nooks}, flat {}, finished {}", used() / MB, shelf() / MB, stored() / MB, crate::reuse::held() / MB, crate::clip::recent().0 / MB);
    if TRACK.load(Ordering::Relaxed) { write_sites(used(), &format!("{}.{name}", std::env::var("PF_SITES").unwrap())); }
}

fn sites(now: usize) {
    write_sites(now, &std::env::var("PF_SITES").unwrap());
}

fn write_sites(now: usize, to: &str) {
    BUSY.set(true);
    let all = BLOCKS.lock().unwrap().clone().unwrap_or_default();
    let mut sum: HashMap<[usize; 24], (usize, usize)> = HashMap::new();
    all.values().for_each(|(s, at)| { let e = sum.entry(*at).or_default(); e.0 += s; e.1 += 1; });
    let base = unsafe { let mut i: libc::Dl_info = std::mem::zeroed(); libc::dladdr(write_sites as *const () as *const _, &mut i); i.dli_fbase as usize };
    let mut list: Vec<_> = sum.into_iter().collect();
    list.sort_by_key(|x| std::cmp::Reverse(x.1.0));
    let mut out = format!("PEAK {} {} {:x}\n", now / MB, all.values().map(|x| x.0).sum::<usize>() / MB, base);
    list.iter().take(400).for_each(|(at, (s, n))| out += &format!("{s} {n} {}\n", at.iter().filter(|a| **a > 0).map(|a| format!("{a:x}")).collect::<Vec<_>>().join(" ")));
    let _ = std::fs::write(to, out);
    BUSY.set(false);
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = match big(&l) {
            true => SHELF.take(class(l.size())).map_or_else(|| unsafe { pages::get(class(l.size())) }, |p| p as *mut u8),
            false => unsafe { System.alloc(l) },
        };
        if !p.is_null() {
            count(l.size() as isize);
            if big(&l) { note(p as usize, l.size()); }
        }
        p
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = match big(&l) {
            true => match SHELF.take(class(l.size())) {
                Some(p) => {
                    unsafe { std::ptr::write_bytes(p as *mut u8, 0, l.size()) };
                    p as *mut u8
                }
                None => unsafe { pages::get(class(l.size())) },
            },
            false => unsafe { System.alloc_zeroed(l) },
        };
        if !p.is_null() {
            count(l.size() as isize);
            if big(&l) { note(p as usize, l.size()); }
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if big(&l) { note(p as usize, 0); }
        match big(&l) {
            true => SHELF.put(p as usize, class(l.size())),
            false => unsafe { System.dealloc(p, l) },
        }
        count(-(l.size() as isize));
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let Ok(to) = Layout::from_size_align(size, l.align()) else { return std::ptr::null_mut() };
        let q = match (big(&l), big(&to)) {
            (false, false) => unsafe { System.realloc(p, l, size) },
            (true, true) if class(l.size()) == class(size) => p,
            _ => {
                let q = unsafe { self.alloc(to) };
                if !q.is_null() {
                    unsafe {
                        std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
                        self.dealloc(p, l);
                    }
                }
                return q;
            }
        };
        if !q.is_null() {
            count(size as isize - l.size() as isize);
        }
        q
    }
}

pub fn relieve() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

pub fn used() -> usize {
    LIVE.load(Ordering::Relaxed).max(0) as usize
}

pub fn peak<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let before = HERE.get();
    TOP.set(before);
    let out = work();
    (out, (TOP.get() - before).max(0) as usize)
}

fn settle() {
    let _ = OWN.try_with(|own| LIVE.fetch_add(own.replace(0), Ordering::Relaxed));
}

#[cfg(target_arch = "wasm32")]
fn apart<T>(make: impl FnOnce() -> T) -> T {
    make()
}

#[cfg(not(target_arch = "wasm32"))]
fn apart<T: Send>(make: impl FnOnce() -> T + Send) -> T {
    let many = rayon::current_num_threads();
    let work = move || {
        let pool = |n: usize| rayon::ThreadPoolBuilder::new().num_threads(n).stack_size(8 * MB).start_handler(|_| crate::world::chip::pass()).exit_handler(|_| settle()).build();
        let hands = pool(many).or_else(|_| pool(1)).expect("the system gives no more threads");
        hands.install(|| {
            let before = HERE.get();
            let (made, top) = peak(make);
            (made, HERE.get() - before, top as isize)
        })
    };
    let (made, more, top) = std::thread::scope(|s| s.spawn(work).join()).unwrap_or_else(|e| std::panic::resume_unwind(e));
    TOP.set(TOP.get().max(HERE.get() + top));
    HERE.set(HERE.get() + more);
    made
}

type Slot = Arc<OnceLock<Arc<dyn Any + Send + Sync>>>;

struct Store {
    held: Vec<(u64, usize, Slot)>,
    most: usize,
}

static STORE: Mutex<Store> = Mutex::new(Store { held: Vec::new(), most: 144 * MB });

pub fn put<T: Send + Sync + 'static>(key: u64, made: Arc<T>, size: usize) {
    held(key, || (made, size));
}

pub fn keep<T: Send + Sync + 'static>(key: u64, make: impl FnOnce() -> (Arc<T>, usize) + Send) -> Arc<T> {
    held(key, || apart(make))
}

fn held<T: Send + Sync + 'static>(key: u64, make: impl FnOnce() -> (Arc<T>, usize)) -> Arc<T> {
    let slot = {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        let found = match s.held.iter().position(|h| h.0 == key) {
            Some(i) => s.held.remove(i),
            None => (key, 0, Slot::default()),
        };
        let slot = found.2.clone();
        s.held.push(found);
        slot
    };
    let mut fresh = None;
    let got = slot.get_or_init(|| {
        let (made, size) = make();
        fresh = Some(size);
        made
    }).clone();
    if let Some(size) = fresh {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = s.held.iter_mut().find(|h| h.0 == key) {
            h.1 = size;
        }
        trim(&mut s, Some(key));
    }
    got.downcast::<T>().unwrap_or_else(|_| unreachable!("two things share one key"))
}

pub fn take<T: Send + Sync + 'static>(key: u64) -> Option<Arc<T>> {
    let slot = {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        let i = s.held.iter().position(|h| h.0 == key)?;
        s.held.remove(i).2
    };
    Arc::into_inner(slot)?.into_inner()?.downcast::<T>().ok()
}

pub fn leave(key: u64) -> bool {
    let gone = {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.held.iter().position(|h| h.0 == key).map(|i| s.held.remove(i))
    };
    gone.is_some()
}

#[cfg(test)]
pub fn holds(key: u64) -> bool {
    STORE.lock().unwrap_or_else(|e| e.into_inner()).held.iter().any(|h| h.0 == key)
}

fn trim(s: &mut Store, but: Option<u64>) {
    let mut sum: usize = s.held.iter().map(|h| h.1).sum();
    while sum > s.most {
        let Some(i) = s.held.iter().position(|h| h.1 > 0 && Some(h.0) != but) else { break };
        sum -= s.held.remove(i).1;
    }
}

#[cfg(test)]
pub static ALONE: Mutex<()> = Mutex::new(());

pub fn shrink(store: usize, shelf: usize) {
    KEPT.store(shelf, Ordering::Relaxed);
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    s.most = store;
    trim(&mut s, None);
}

pub fn stored() -> usize {
    STORE.lock().map_or(0, |s| s.held.iter().map(|h| h.1).sum())
}

#[cfg(any(test, not(windows)))]
fn number(text: &str, name: &str) -> Option<usize> {
    let line = text.lines().find(|l| l.trim_start().starts_with(name))?;
    line[line.find(name)? + name.len()..].split(|c: char| !c.is_ascii_digit()).find(|w| !w.is_empty())?.parse().ok()
}

#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn meminfo(text: &str) -> Option<usize> {
    number(text, "MemAvailable:").map(|k| k * 1024)
}

#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn fence(most: &str, now: &str, stat: &str) -> Option<usize> {
    let most = most.trim().parse::<u64>().ok().filter(|m| *m < 1 << 50)? as usize;
    let now: usize = now.trim().parse().ok()?;
    Some(most.saturating_sub(now.saturating_sub(number(stat, "inactive_file ").unwrap_or(0))))
}

#[cfg(any(test, target_os = "macos"))]
fn vm(text: &str) -> Option<usize> {
    let page = number(&text[text.find("page size of")?..], "page size of")?;
    let get = |n: &str| number(text, n).unwrap_or(0);
    Some((get("Pages free:") + get("Pages inactive:") + get("Pages speculative:")) * page)
}

#[cfg(target_os = "macos")]
pub fn free() -> Option<usize> {
    let out = std::process::Command::new("/usr/bin/vm_stat").output().ok()?;
    vm(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(windows)]
pub fn free() -> Option<usize> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(to: *mut u64) -> i32;
    }
    let mut to = [0u64; 8];
    to[0] = 64;
    (unsafe { GlobalMemoryStatusEx(to.as_mut_ptr()) } != 0).then_some(to[2] as usize)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn free() -> Option<usize> {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let machine = meminfo(&read("/proc/meminfo"));
    let own = read("/proc/self/cgroup");
    let new = own.lines().find_map(|l| l.strip_prefix("0::")).unwrap_or("/").trim_end_matches('/').to_string();
    let old = own.lines().find_map(|l| l.split_once(":memory:")).map_or("", |l| l.1).trim_end_matches('/').to_string();
    let mut least = machine;
    for (root, path, most, now) in [("/sys/fs/cgroup", new, "memory.max", "memory.current"), ("/sys/fs/cgroup/memory", old, "memory.limit_in_bytes", "memory.usage_in_bytes")] {
        let mut at = path.as_str();
        loop {
            let dir = format!("{root}{at}");
            let stat = read(&format!("{dir}/memory.stat"));
            least = [least, fence(&read(&format!("{dir}/{most}")), &read(&format!("{dir}/{now}")), &stat)].into_iter().flatten().min();
            let Some(i) = at.rfind('/') else { break };
            at = &at[..i];
        }
    }
    least
}

pub fn asked() -> Option<usize> {
    std::env::var("PF_MEMORY").ok()?.trim().parse::<usize>().ok().filter(|m| *m > 0).map(|m| m * MB)
}

#[cfg(target_os = "macos")]
pub fn whole() -> usize {
    let (mut size, mut wide) = (0u64, 8usize);
    let got = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut size).cast(), &mut wide, std::ptr::null_mut(), 0) };
    if got == 0 { size as usize } else { 0 }
}

#[cfg(not(target_os = "macos"))]
pub fn whole() -> usize {
    0
}

pub fn cores(all: usize) -> usize {
    std::env::var("PF_CORES").ok().and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(all)
}

struct Inside {
    taken: usize,
    count: usize,
    known: HashMap<usize, usize>,
}

pub struct Gate {
    room: usize,
    guess: usize,
    state: Mutex<Inside>,
    left: Condvar,
}

thread_local! {
    static INSIDE: Cell<usize> = const { Cell::new(0) };
}

pub struct Pass<'a> {
    gate: &'a Gate,
    size: usize,
}

impl Gate {
    pub fn new(room: usize, guess: usize) -> Gate {
        Gate { room, guess, state: Mutex::new(Inside { taken: 0, count: 0, known: HashMap::new() }), left: Condvar::new() }
    }

    pub fn enter(&self, kind: usize) -> Pass<'_> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let size = s.known.get(&kind).copied().unwrap_or(self.guess);
            if s.count == 0 || INSIDE.get() > 0 || s.taken + size + crate::reuse::held() <= self.room {
                INSIDE.set(INSIDE.get() + 1);
                (s.taken, s.count) = (s.taken + size, s.count + 1);
                return Pass { gate: self, size };
            }
            s = self.left.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn learn(&self, kind: usize, size: usize) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let k = s.known.entry(kind).or_insert(0);
        *k = size.max(*k);
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        let mut s = self.gate.state.lock().unwrap_or_else(|e| e.into_inner());
        (s.taken, s.count) = (s.taken - self.size, s.count - 1);
        INSIDE.set(INSIDE.get() - 1);
        self.gate.left.notify_all();
    }
}

pub fn sum() -> usize {
    settle();
    used()
}

pub static PHASE: Mutex<&'static str> = Mutex::new("load");

pub fn phase(name: &'static str) {
    *PHASE.lock().unwrap() = name;
}

pub fn shelf() -> usize {
    SHELF.hold(|_, sum| *sum)
}

pub fn watch() {
    if std::env::var_os("PF_LEDGER").is_none() {
        return;
    }
    if std::env::var_os("PF_SITES").is_some() {
        *BLOCKS.lock().unwrap() = Some(HashMap::new());
        TRACK.store(true, Ordering::Relaxed);
    }
    std::thread::spawn(|| {
        let mut best: Vec<(&'static str, usize)> = vec![];
        loop {
            std::thread::sleep(std::time::Duration::from_millis(4));
            let now = used();
            let name = *PHASE.lock().unwrap();
            let k = best.iter().position(|b| b.0 == name).unwrap_or_else(|| { best.push((name, 0)); best.len() - 1 });
            if now > best[k].1 + MB {
                best[k].1 = now;
                let rss = number(&std::fs::read_to_string("/proc/self/status").unwrap_or_default(), "RssAnon:").unwrap_or(0) / 1024;
                let (maps, nooks, n) = crate::world::keeps();
                let held = STORE.lock().map_or(0, |s| s.held.len());
                if TRACK.load(Ordering::Relaxed) && name == "draw" { sites(now); }
                eprintln!("LEDGER {name}: in use {} MB, resident {rss}, shelf {}, store says {} in {held}, shadow maps kept {maps}, light grids kept {nooks} ({n}), flat pictures {}, finished world pictures {} in {}", now / MB, shelf() / MB, stored() / MB, crate::reuse::held() / MB, crate::clip::recent().0 / MB, crate::clip::recent().1);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_memory_is_read_on_every_system() {
        assert_eq!(meminfo("MemTotal: 2000 kB\nMemFree: 10 kB\nMemAvailable:    1500 kB\n"), Some(1500 * 1024));
        assert_eq!(fence("1073741824\n", "600000000\n", "anon 5\ninactive_file 100000000\n"), Some(1073741824 - 500000000));
        assert_eq!(fence("max\n", "5\n", ""), None);
        assert_eq!(fence("9223372036854771712", "5", ""), None);
        assert_eq!(vm("Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:   10.\nPages active: 7.\nPages inactive:  20.\nPages speculative: 5.\n"), Some(35 * 16384));
        assert!(free().is_some_and(|m| m > MB));
    }

    #[test]
    fn a_store_lets_the_oldest_go() {
        let mut s = Store { held: (1..=4).map(|k| (k, 10, Slot::default())).collect(), most: 25 };
        trim(&mut s, Some(4));
        assert_eq!(s.held.iter().map(|h| h.0).collect::<Vec<_>>(), [3, 4]);
    }

    #[test]
    fn a_gate_lets_in_what_fits_and_always_one() {
        let g = Gate::new(100, 40);
        let (a, b) = (g.enter(0), g.enter(0));
        assert_eq!(g.state.lock().unwrap().taken, 80);
        drop((a, b));
        g.learn(1, 500);
        let c = g.enter(1);
        assert_eq!(g.state.lock().unwrap().count, 1);
        drop(c);
        assert_eq!(g.state.lock().unwrap().taken, 0);
    }

    #[test]
    fn who_makes_a_kept_thing_never_waits_for_itself() {
        use rayon::prelude::*;
        thread_local!(static CANVAS: std::cell::RefCell<usize> = const { std::cell::RefCell::new(0) });
        let lost = Arc::new(AtomicUsize::new(0));
        let (to, done) = std::sync::mpsc::channel();
        let twice = lost.clone();
        std::thread::spawn(move || {
            for round in 0..45u64 {
                let hands = rayon::ThreadPoolBuilder::new().num_threads([2, 3, 6][round as usize % 3]).build().unwrap();
                hands.in_place_scope(|s| (0..48u64).for_each(|i| {
                    let twice = twice.clone();
                    s.spawn(move |_| CANVAS.with(|c| {
                        let Ok(mut c) = c.try_borrow_mut() else {
                            twice.fetch_add(1, Ordering::Relaxed);
                            return;
                        };
                        *c += *keep(0x6b65_6570_0000 + round * 10 + i / 12 % 2, || {
                            let sum: usize = (0..64usize).into_par_iter().with_max_len(1).map(|k| {
                                std::thread::sleep(std::time::Duration::from_micros((k * 7 % 5 * 60) as u64));
                                k
                            }).sum();
                            (Arc::new(sum), 1)
                        });
                    }));
                }));
                to.send(round).unwrap();
            }
        });
        for round in 0..45 {
            let got = done.recv_timeout(std::time::Duration::from_secs(20));
            assert_eq!(got, Ok(round), "the workers wait for each other, {} frames met a canvas in use", lost.load(Ordering::Relaxed));
        }
        assert_eq!(lost.load(Ordering::Relaxed), 0, "a worker began a frame inside another");
    }

    #[test]
    fn big_blocks_keep_what_is_in_them() {
        let mut v: Vec<u32> = vec![];
        (0..3_000_000).for_each(|i| v.push(i));
        v.shrink_to(10);
        assert!(v.iter().enumerate().all(|(i, x)| i as u32 == *x));
        drop(v);
        assert!(vec![0u8; 5_000_000].iter().all(|b| *b == 0));
    }
}
