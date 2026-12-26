use crate::voice::{pull, store, summed};
use rayon::prelude::*;
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    thread::JoinHandle,
};

const TALK: u32 = 1;
const TAG: &str = "cutout-v1";
const SITE: &str = "https://github.com/xhusnain/postyframes/releases/download";
const BRING: &str = "`postyframes fetch cutout`";
const TRAINING: &str = "Some training pictures come from sets whose own terms do not allow commercial use of the pictures. Nobody has settled whether that touches the finished model.";
const LIMITS: &str = "Works best on one person who talks to the camera. Hair that flies or floats is cut off, whole locks of it, and the numbers above do not notice. Busy streets and several people go wrong too: look at some pictures before you use it.";

#[derive(Clone)]
struct Piece {
    name: &'static str,
    url: String,
    size: u64,
    sum: &'static str,
}

struct Program {
    os: &'static str,
    chip: &'static str,
    name: &'static str,
    size: u64,
    sum: &'static str,
}

const PROGRAMS: [Program; 4] = [
    Program { os: "linux", chip: "x86_64", name: "postyframes-cutout-linux-x64", size: 0, sum: "" },
    Program { os: "macos", chip: "aarch64", name: "postyframes-cutout-macos-apple", size: 0, sum: "" },
    Program { os: "macos", chip: "x86_64", name: "postyframes-cutout-macos-intel", size: 0, sum: "" },
    Program { os: "windows", chip: "x86_64", name: "postyframes-cutout-windows-x64.exe", size: 0, sum: "" },
];

struct Net {
    name: &'static str,
    path: &'static str,
    size: u64,
    sum: &'static str,
    wide: usize,
    high: usize,
}

struct Model {
    title: &'static str,
    licence: &'static str,
    page: &'static str,
    from: &'static str,
    lying: Net,
    standing: Net,
}

const MODEL: Model = Model {
    title: "Longpipe xl",
    licence: "MIT",
    page: "https://longpipe.dev/docs/licensing",
    from: "https://huggingface.co/Longpipe/longpipe/resolve/521aefefe13e238aeb8bab0916e6dfe2456bbdd1/onnx/xl",
    lying: Net { name: "longpipe-xl-wide.onnx", path: "matting_landscape.onnx", size: 29_198_204, sum: "9ee02f5a73df90d5b62af667eaf57ca85a4065e7fe676e845d4a28d410f56daa", wide: 1280, high: 768 },
    standing: Net { name: "longpipe-xl-tall.onnx", path: "matting_portrait.onnx", size: 29_198_204, sum: "4dd089eb2d4257f055fb782eda71cf7339a996c517cc73fb48a996bdc7261771", wide: 768, high: 1280 },
};

impl Net {
    fn piece(&self) -> Piece {
        Piece { name: self.name, url: format!("{}/{}", MODEL.from, self.path), size: self.size, sum: self.sum }
    }
}

fn program(all: &[Program], os: &str, chip: &str) -> Result<Piece, String> {
    let p = all.iter().find(|p| p.os == os && p.chip == chip).ok_or(format!("the part that cuts people out is not made for this system ({os}, {chip})"))?;
    if p.sum.is_empty() {
        return Err("the part that cuts people out is not available yet: its first release is still to be made. Nothing was downloaded. Until then use a clip that is already cut out".into());
    }
    Ok(Piece { name: p.name, url: format!("{SITE}/{TAG}/{}", p.name), size: p.size, sum: p.sum })
}

fn own() -> Option<PathBuf> {
    std::env::var_os("PF_CUTOUT").filter(|d| !d.is_empty()).map(PathBuf::from)
}

fn home() -> Result<PathBuf, String> {
    Ok(store()?.join("cutout"))
}

fn sound(file: &Path, p: &Piece) -> Result<(), String> {
    if !file.exists() {
        return Err(format!("{} is not on this computer yet. {BRING} brings what cutting out needs, once. After that it works without network", p.name));
    }
    let got = summed(file)?;
    if got == p.sum { Ok(()) } else { Err(format!("{} is not the file that was tried (checksum {}… instead of {}…). It was not used. {BRING} brings the right one", file.display(), &got[..12], p.sum.get(..12).unwrap_or(p.sum))) }
}

fn bring(dir: &Path, p: &Piece, kinds: &str) -> Result<PathBuf, String> {
    let file = dir.join(p.name);
    if sound(&file, p).is_ok() {
        return Ok(file);
    }
    let _ = fs::remove_file(&file);
    pull(&file, &p.url, p.size, p.sum, kinds, 1800, 90).map_err(|m| format!("{} could not be fetched into {}: {m}", p.name, dir.display()))?;
    Ok(file)
}

#[cfg(unix)]
fn may_run(file: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn may_run(_: &Path) -> Result<(), String> {
    Ok(())
}

fn terms() -> String {
    format!("The model is {} ({}, {}). {TRAINING}", MODEL.title, MODEL.licence, MODEL.page)
}

pub fn fetch() -> Result<String, String> {
    let part = program(&PROGRAMS, std::env::consts::OS, std::env::consts::ARCH)?;
    let nets = [MODEL.lying.piece(), MODEL.standing.piece()];
    let dir = home()?;
    let all = part.size + nets.iter().map(|n| n.size).sum::<u64>();
    eprintln!("To cut people out of clips: a small program ({:.1} MB, Apache 2.0) and a model ({:.0} MB), {:.0} MB in all, into {}.\n{}", part.size as f64 / 1e6, nets.iter().map(|n| n.size).sum::<u64>() as f64 / 1e6, all as f64 / 1e6, dir.display(), terms());
    let file = bring(&dir, &part, "=https")?;
    may_run(&file)?;
    let mut here = vec![];
    for n in &nets {
        here.push(bring(&dir, n, "=https")?);
    }
    Hands::open(&file, &here[0], &MODEL.lying)?;
    Ok(format!("In {}. `postyframes cutout clip.mp4 -o person.webm` now works without network. {LIMITS}", dir.display()))
}

struct Fed {
    child: Child,
    said: Option<JoinHandle<String>>,
}

impl Fed {
    fn start(c: &mut Command, what: &str) -> Result<Fed, String> {
        let mut child = c.stderr(Stdio::piped()).spawn().map_err(|e| format!("{what} could not be started: {e}"))?;
        let mut err = child.stderr.take().ok_or("no pipe")?;
        let said = std::thread::spawn(move || {
            let mut b = vec![];
            let _ = err.read_to_end(&mut b);
            String::from_utf8_lossy(&b).trim().to_string()
        });
        Ok(Fed { child, said: Some(said) })
    }

    fn end(&mut self) -> Result<(), String> {
        let good = self.child.wait().map_err(|e| e.to_string())?.success();
        let said = self.said.take().and_then(|s| s.join().ok()).unwrap_or_default();
        if good { Ok(()) } else { Err(said.lines().last().unwrap_or("it gave no reason").to_string()) }
    }
}

impl Drop for Fed {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Hands {
    run: Fed,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    size: usize,
}

impl Hands {
    fn open(file: &Path, model: &Path, net: &Net) -> Result<Hands, String> {
        let mut c = Command::new(file);
        c.arg(model).args([net.wide, net.high, rayon::current_num_threads()].map(|n| n.to_string())).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut run = Fed::start(&mut c, "the part that cuts people out")?;
        let to = run.child.stdin.take();
        let from = BufReader::new(run.child.stdout.take().ok_or("no pipe")?);
        let mut hands = Hands { run, to, from, size: net.wide * net.high };
        let hello = hands.line();
        let number = hello.strip_prefix("postyframes-cutout ").and_then(|n| n.parse::<u32>().ok());
        if number != Some(TALK) {
            return Err(match number {
                Some(n) => format!("the part that cuts people out is from another version: it hands pictures over in way {n}, this program in way {TALK}. Run {BRING}, and update PostyFrames if that does not help"),
                None => format!("{} is not the part that cuts people out: it did not say its version. Run {BRING}", file.display()),
            });
        }
        if hands.line() != "ready" {
            return Err(hands.why());
        }
        Ok(hands)
    }

    fn line(&mut self) -> String {
        let mut s = String::new();
        let _ = self.from.by_ref().take(200).read_line(&mut s);
        s.trim().to_string()
    }

    fn why(&mut self) -> String {
        self.to = None;
        let why = self.run.end().err().unwrap_or("it ended too early".into());
        format!("the part that cuts people out stopped: {why}")
    }

    fn cut(&mut self, picture: &[u8]) -> Result<Vec<u8>, String> {
        let sent = self.to.as_mut().is_some_and(|t| t.write_all(picture).and_then(|_| t.flush()).is_ok());
        let mut mask = vec![0; self.size];
        if sent && self.from.read_exact(&mut mask).is_ok() { Ok(mask) } else { Err(self.why()) }
    }
}

fn shares(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let k = from as f32 / to as f32;
    (0..to).map(|i| {
        if k > 1.0 {
            let (a, b) = (i as f32 * k, ((i + 1) as f32 * k).min(from as f32));
            let first = a as usize;
            let last = (b.ceil() as usize).clamp(first + 1, from);
            (first, (first..last).map(|j| (b.min((j + 1) as f32) - a.max(j as f32)).max(0.0) / (b - a)).collect())
        } else {
            let at = ((i as f32 + 0.5) * k - 0.5).clamp(0.0, (from - 1) as f32);
            let first = (at as usize).min(from.saturating_sub(2));
            let part = at - first as f32;
            if from == 1 { (0, vec![1.0]) } else { (first, vec![1.0 - part, part]) }
        }
    }).collect()
}

fn scaled(px: &[u8], n: usize, (w, h): (usize, usize), (tw, th): (usize, usize)) -> Vec<u8> {
    if (w, h) == (tw, th) {
        return px.to_vec();
    }
    let (across, down) = (shares(w, tw), shares(h, th));
    let mut out = vec![0u8; tw * th * n];
    out.par_chunks_mut(tw * n).zip(&down).for_each(|(row, (y0, ys))| {
        let mut mixed = vec![0f32; w * n];
        for (j, k) in ys.iter().enumerate() {
            let line = &px[(y0 + j) * w * n..][..w * n];
            mixed.iter_mut().zip(line).for_each(|(m, v)| *m += *v as f32 * k);
        }
        for (x, (x0, xs)) in across.iter().enumerate() {
            for c in 0..n {
                let v: f32 = xs.iter().enumerate().map(|(i, k)| mixed[(x0 + i) * n + c] * k).sum();
                row[x * n + c] = (v + 0.5) as u8;
            }
        }
    });
    out
}

struct Grey {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Grey {
    fn half(&self) -> Grey {
        let (w, h) = (self.w / 2, self.h / 2);
        let at = |x: usize, y: usize| self.px[y * self.w + x] as u32;
        let px = (0..w * h).map(|i| (i % w * 2, i / w * 2)).map(|(x, y)| ((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1) + 2) / 4) as u8).collect();
        Grey { w, h, px }
    }

    fn unlike(&self, other: &Grey, cx: usize, cy: usize, dx: i32, dy: i32) -> u32 {
        let clamp = |v: i32, n: usize| v.clamp(0, n as i32 - 1) as usize;
        let mut sum = 0;
        for y in cy as i32 - 2..(cy + CELL) as i32 + 2 {
            let (a, b) = (clamp(y, self.h) * self.w, clamp(y + dy, self.h) * self.w);
            for x in cx as i32 - 2..(cx + CELL) as i32 + 2 {
                sum += self.px[a + clamp(x, self.w)].abs_diff(other.px[b + clamp(x + dx, self.w)]) as u32;
            }
        }
        sum
    }
}

const CELL: usize = 8;
const LEVELS: usize = 4;

struct Shot {
    whole: Vec<u8>,
    small: Vec<u8>,
    mask: Vec<u8>,
    grey: Vec<Grey>,
}

struct Way {
    w: usize,
    h: usize,
    by: Vec<[f32; 2]>,
}

impl Way {
    fn between(a: &[Grey], b: &[Grey]) -> Way {
        let mut last: Option<Way> = None;
        for (one, two) in a.iter().zip(b).rev() {
            let (w, h) = (one.w.div_ceil(CELL), one.h.div_ceil(CELL));
            let coarse = last.as_ref();
            let by = (0..w * h).into_par_iter().map(|i| {
                let (cx, cy) = (i % w, i / w);
                let mut tries = vec![[0, 0]];
                if let Some(l) = coarse {
                    for (ox, oy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (x, y) = ((cx as i32 / 2 + ox).clamp(0, l.w as i32 - 1), (cy as i32 / 2 + oy).clamp(0, l.h as i32 - 1));
                        let v = l.by[y as usize * l.w + x as usize].map(|v| (v * 2.0).round() as i32);
                        if !tries.contains(&v) {
                            tries.push(v);
                        }
                    }
                }
                let cost = |v: [i32; 2]| one.unlike(two, cx * CELL, cy * CELL, v[0], v[1]);
                let price = |v: [i32; 2]| cost(v) + 6 * (v[0].unsigned_abs() + v[1].unsigned_abs()).min(8);
                let mut best = tries.into_iter().map(|v| (price(v), v)).min().unwrap_or((0, [0, 0]));
                for _ in 0..if coarse.is_none() { 6 } else { 2 } {
                    let now = best.1;
                    for (ox, oy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                        let v = [now[0] + ox, now[1] + oy];
                        best = best.min((price(v), v));
                    }
                    if best.1 == now {
                        break;
                    }
                }
                let v = best.1;
                let mid = cost(v) as f32;
                let fine = |a: [i32; 2], b: [i32; 2]| {
                    let (a, b) = (cost(a) as f32, cost(b) as f32);
                    let bend = a + b - 2.0 * mid;
                    if bend > 1.0 { ((a - b) / (2.0 * bend)).clamp(-0.5, 0.5) } else { 0.0 }
                };
                [v[0] as f32 + fine([v[0] - 1, v[1]], [v[0] + 1, v[1]]), v[1] as f32 + fine([v[0], v[1] - 1], [v[0], v[1] + 1])]
            }).collect();
            last = Some(Way { w, h, by });
        }
        last.unwrap_or(Way { w: 1, h: 1, by: vec![[0.0; 2]] })
    }

    fn at(&self, x: usize, y: usize) -> [f32; 2] {
        let place = |v: usize, n: usize| {
            let p = ((v as f32 + 0.5) / (2 * CELL) as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            let i = (p as usize).min(n.saturating_sub(2));
            (i, (i + 1).min(n - 1), p - i as f32)
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(x, self.w), place(y, self.h));
        [0, 1].map(|k| {
            let g = |x: usize, y: usize| self.by[y * self.w + x][k];
            2.0 * ((g(x0, y0) * (1.0 - fx) + g(x1, y0) * fx) * (1.0 - fy) + (g(x0, y1) * (1.0 - fx) + g(x1, y1) * fx) * fy)
        })
    }
}

fn read(px: &[u8], n: usize, c: usize, (w, h): (usize, usize), x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, (w - 1) as f32), y.clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let g = |x: usize, y: usize| px[(y * w + x) * n + c] as f32;
    (g(x0, y0) * (1.0 - fx) + g(x1, y0) * fx) * (1.0 - fy) + (g(x0, y1) * (1.0 - fx) + g(x1, y1) * fx) * fy
}

fn moved(now: &Shot, other: &Shot, mask: &[u8], way: &Way, size: (usize, usize)) -> Vec<Option<u8>> {
    let (w, h) = size;
    let mut found = vec![(0u8, 0u8); w * h];
    found.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, f) in row.iter_mut().enumerate() {
            let v = way.at(x, y);
            let (sx, sy) = (x as f32 + v[0], y as f32 + v[1]);
            let far = (0..3).map(|c| (read(&other.small, 3, c, size, sx, sy) - now.small[(y * w + x) * 3 + c] as f32).abs()).fold(0.0, f32::max);
            *f = (far as u8, (read(mask, 1, 0, size, sx, sy) + 0.5) as u8);
        }
    });
    let mut out = vec![None; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let (mut sum, mut n) = (0u32, 0u32);
            for j in y.saturating_sub(2)..(y + 3).min(h) {
                for f in &found[j * w + x.saturating_sub(2)..j * w + (x + 3).min(w)] {
                    (sum, n) = (sum + f.0 as u32, n + 1);
                }
            }
            *o = (sum < 8 * n).then_some(found[y * w + x].1);
        }
    });
    out
}

fn middle(own: u8, a: Option<u8>, b: Option<u8>) -> u8 {
    let mut v = [own, a.unwrap_or(own), b.unwrap_or(own)];
    v.sort_unstable();
    v[1]
}

fn unrest(now: &[u8], before: &[Option<u8>], w: usize) -> f64 {
    let edge = |v: u8| (13..=242).contains(&v);
    let h = now.len() / w;
    let rows: Vec<(f64, usize)> = (0..h).into_par_iter().map(|y| {
        let (a, b) = (&now[y * w..][..w], &before[y * w..][..w]);
        let mut sum = (0.0, 0);
        for x in 0..w {
            let Some(o) = b[x] else { continue };
            let far = a[x].abs_diff(o);
            if far <= 64 && !edge(o) && !a[x.saturating_sub(6)..(x + 7).min(w)].iter().any(|n| edge(*n)) {
                continue;
            }
            let near = (y.saturating_sub(1)..(y + 2).min(h)).flat_map(|j| &before[j * w + x.saturating_sub(1)..j * w + (x + 2).min(w)]).flatten().map(|o| a[x].abs_diff(*o)).min().unwrap_or(far);
            sum = (sum.0 + near as f64 / 2.55, sum.1 + 1);
        }
        sum
    }).collect();
    let (sum, n) = rows.iter().fold((0.0, 0), |s, r| (s.0 + r.0, s.1 + r.1));
    if n < 200 { 0.0 } else { sum / n as f64 }
}

#[derive(Clone, Debug, Default)]
struct Seen {
    share: f64,
    unrest: f64,
    shapes: usize,
    place: Option<[f64; 4]>,
}

fn measured(mask: &[u8], (w, h): (usize, usize), unrest: f64) -> Seen {
    let (cw, ch) = (w / CELL, h / CELL);
    let full: Vec<bool> = (0..cw * ch).map(|i| {
        let (x, y) = (i % cw * CELL, i / cw * CELL);
        (0..CELL).map(|j| mask[(y + j) * w + x..][..CELL].iter().map(|v| *v as u32).sum::<u32>()).sum::<u32>() > 127 * (CELL * CELL) as u32
    }).collect();
    let mut taken = vec![false; cw * ch];
    let mut shapes: Vec<(usize, [usize; 4])> = vec![];
    for i in 0..cw * ch {
        if !full[i] || taken[i] {
            continue;
        }
        let (mut open, mut n, mut b) = (vec![i], 0, [cw, ch, 0, 0]);
        taken[i] = true;
        while let Some(k) = open.pop() {
            let (x, y) = (k % cw, k / cw);
            n += 1;
            b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            for (x, y) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if x < cw && y < ch && full[y * cw + x] && !taken[y * cw + x] {
                    taken[y * cw + x] = true;
                    open.push(y * cw + x);
                }
            }
        }
        shapes.push((n, b));
    }
    let most = shapes.iter().map(|s| s.0).max().unwrap_or(0);
    shapes.retain(|s| s.0 * 5 >= most && s.0 * 200 >= cw * ch);
    let place = shapes.iter().map(|s| s.1).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let place = place.map(|b| [b[0] as f64 / cw as f64, b[1] as f64 / ch as f64, b[2] as f64 / cw as f64, b[3] as f64 / ch as f64]);
    Seen { share: mask.iter().map(|v| *v as u64).sum::<u64>() as f64 / 2.55 / mask.len() as f64, unrest, shapes: shapes.len(), place }
}

fn spread(px: &mut [[f32; 4]], w: usize, h: usize, far: usize) {
    let blur = |line: &mut dyn FnMut(usize) -> [f32; 4], n: usize| -> Vec<[f32; 4]> {
        let all: Vec<[f32; 4]> = (0..n).map(line).collect();
        let mut sum = [0f64; 4];
        let mut out = Vec::with_capacity(n);
        for v in &all[..far.min(n)] {
            (0..4).for_each(|c| sum[c] += v[c] as f64);
        }
        for i in 0..n {
            if i + far < n {
                (0..4).for_each(|c| sum[c] += all[i + far][c] as f64);
            }
            if i > far {
                (0..4).for_each(|c| sum[c] -= all[i - far - 1][c] as f64);
            }
            out.push(sum.map(|v| (v / (2 * far + 1) as f64) as f32));
        }
        out
    };
    px.par_chunks_mut(w).for_each(|row| {
        let done = blur(&mut |i| row[i], w);
        row.copy_from_slice(&done);
    });
    let columns: Vec<Vec<[f32; 4]>> = (0..w).into_par_iter().map(|x| blur(&mut |y| px[y * w + x], h)).collect();
    px.par_chunks_mut(w).enumerate().for_each(|(y, row)| row.iter_mut().enumerate().for_each(|(x, p)| *p = columns[x][y]));
}

fn colours(small: &[u8], mask: &[u8], (w, h): (usize, usize), person: bool) -> (Vec<u8>, usize, usize) {
    let (cw, ch) = (w / 4, h / 4);
    let mut near = vec![[0f32; 4]; cw * ch];
    near.par_chunks_mut(cw).enumerate().for_each(|(cy, row)| {
        for (cx, p) in row.iter_mut().enumerate() {
            for (y, x) in (0..4).flat_map(|j| (0..4).map(move |i| (cy * 4 + j, cx * 4 + i))) {
                let a = mask[y * w + x] as f32 / 255.0;
                let k = if person { a } else { 1.0 - a }.powi(4);
                (0..3).for_each(|c| p[c] += k * small[(y * w + x) * 3 + c] as f32);
                p[3] += k;
            }
        }
    });
    let mut wide = near.clone();
    spread(&mut near, cw, ch, 2);
    spread(&mut near, cw, ch, 2);
    spread(&mut wide, cw, ch, 12);
    spread(&mut wide, cw, ch, 12);
    let out = near.iter().zip(&wide).flat_map(|(n, f)| {
        let sum = [0, 1, 2, 3].map(|c| n[c] + 0.02 * f[c]);
        [0, 1, 2].map(|c| if sum[3] > 1e-6 { (sum[c] / sum[3] + 0.5) as u8 } else { 0 })
    }).collect();
    (out, cw, ch)
}

fn laid(whole: &[u8], small: &[u8], mask: &[u8], size: (usize, usize), full: (usize, usize)) -> Vec<u8> {
    let own = colours(small, mask, size, true);
    let old = colours(small, mask, size, false);
    let clear = scaled(mask, 1, size, full);
    let (w, h) = full;
    let mut out = vec![0u8; w * h * 4];
    out.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let i = y * w + x;
            let a = clear[i];
            let seen = &whole[i * 3..i * 3 + 3];
            p[3] = a;
            if a == 255 {
                p[..3].copy_from_slice(seen);
                continue;
            }
            let k = a as f32 / 255.0;
            let from = |c: &(Vec<u8>, usize, usize), n: usize| read(&c.0, 3, n, (c.1, c.2), (x as f32 + 0.5) * c.1 as f32 / w as f32 - 0.5, (y as f32 + 0.5) * c.2 as f32 / h as f32 - 0.5);
            for n in 0..3 {
                let f = from(&own, n);
                let v = if a == 0 { f } else { f + k * (seen[n] as f32 - k * f - (1.0 - k) * from(&old, n)) };
                p[n] = v.clamp(0.0, 255.0) as u8;
            }
        }
    });
    out
}

struct Maker {
    to: ChildStdin,
    size: (usize, usize),
    full: (usize, usize),
    seen: Vec<Seen>,
    before: Option<Vec<u8>>,
}

impl Maker {
    fn put(&mut self, last: Option<&Shot>, now: &Shot, next: Option<&Shot>) -> Result<(), String> {
        let way = |o: &Shot| Way::between(&now.grey, &o.grey);
        let (back, on) = rayon::join(|| last.map(|o| (o, way(o))), || next.map(|o| (o, way(o))));
        let get = |s: &Option<(&Shot, Way)>| s.as_ref().map(|(o, way)| moved(now, o, &o.mask, way, self.size));
        let (a, b) = (get(&back), get(&on));
        let mask: Vec<u8> = now.mask.iter().enumerate().map(|(i, v)| middle(*v, a.as_ref().and_then(|a| a[i]), b.as_ref().and_then(|b| b[i]))).collect();
        let unrest = match (&back, &self.before) {
            (Some((o, way)), Some(old)) => unrest(&mask, &moved(now, o, old, way, self.size), self.size.0),
            _ => 0.0,
        };
        self.seen.push(measured(&mask, self.size, unrest));
        let sent = self.to.write_all(&laid(&now.whole, &now.small, &mask, self.size, self.full));
        self.before = Some(mask);
        crate::beat::more(1);
        sent.map_err(|e| format!("the new clip could not be written: {e}"))
    }
}

fn shot(hands: &mut Hands, whole: Vec<u8>, full: (usize, usize), size: (usize, usize)) -> Result<Shot, String> {
    let small = scaled(&whole, 3, full, size);
    let mask = hands.cut(&small)?;
    let (w, h) = size;
    let luma: Vec<u8> = small.chunks_exact(3).map(|p| ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8).collect();
    let mut grey = vec![Grey { w, h, px: luma }.half()];
    while grey.len() < LEVELS {
        grey.push(grey[grey.len() - 1].half());
    }
    Ok(Shot { whole, small, mask, grey })
}

const LEAST: f64 = 0.4;

fn times(list: &[usize], rate: f64) -> String {
    let mut out: Vec<String> = vec![];
    let mut k = 0;
    while k < list.len() {
        let from = k;
        while k + 1 < list.len() && list[k + 1] <= list[k] + 3 {
            k += 1;
        }
        let (a, b) = (list[from] as f64 / rate, list[k] as f64 / rate);
        out.push(if list[k] > list[from] { format!("{a:.2} to {b:.2} s") } else { format!("{a:.2} s") });
        k += 1;
    }
    let more = out.len().saturating_sub(6);
    out.truncate(6);
    out.join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() }
}

fn told(seen: &[Seen], (w, h): (usize, usize), rate: f64) -> Option<String> {
    let there: Vec<&Seen> = seen.iter().filter(|s| s.share >= LEAST && s.place.is_some()).collect();
    if there.is_empty() {
        return None;
    }
    let mut shares: Vec<f64> = there.iter().map(|s| s.share).collect();
    shares.sort_by(f64::total_cmp);
    let mut out = format!("person   {:.0} to {:.0}% of the picture, usually {:.0}%", shares[0], shares[shares.len() - 1], shares[shares.len() / 2]);
    let spot = |b: [f64; 4]| format!("left {:.0} to {:.0} px, top {:.0} to {:.0} px", b[0] * w as f64, b[2] * w as f64, b[1] * h as f64, b[3] * h as f64);
    if let Some(b) = there.iter().filter_map(|s| s.place).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) {
        out += &format!("\nplace    {} over the whole clip", spot(b));
    }
    let marks = [0, seen.len() / 2, seen.len() - 1];
    let some: Vec<String> = marks.iter().enumerate().filter(|(i, k)| !marks[..*i].contains(k)).filter_map(|(_, k)| Some(format!("{:.1} s: {}", *k as f64 / rate, spot(seen[*k].place?)))).collect();
    out += &format!("\n         {}", some.join("; "));
    let away: Vec<usize> = (0..seen.len()).filter(|i| seen[*i].share < LEAST || seen[*i].place.is_none()).collect();
    if !away.is_empty() {
        out += &format!("\nnobody   at {}", times(&away, rate));
    }
    let side = |s: &Seen| s.place.is_none_or(|b| b[0] < 0.01 || b[2] > 0.99);
    let jumps: Vec<usize> = (1..seen.len()).filter(|i| {
        let (now, old) = (&seen[*i], &seen[*i - 1]);
        now.unrest > ROUGH || (now.share - old.share).abs() > STEP && (now.unrest > 2.0 || !side(now) && !side(old))
    }).collect();
    let calm = there.iter().map(|s| s.unrest).sum::<f64>() / there.len() as f64;
    let worst = (0..seen.len()).max_by(|a, b| seen[*a].unrest.total_cmp(&seen[*b].unrest)).unwrap_or(0);
    out += &format!("\nedge     changes by {calm:.1}% from picture to picture with movement taken out, at most {:.1}% at {:.2} s", seen[worst].unrest, worst as f64 / rate);
    out += &if jumps.is_empty() { ". No jumps".into() } else { format!("\njumps    at {}: the outline takes in or loses a piece there. Look at these moments, or cut them away with skip and until", times(&jumps, rate)) };
    let several = seen.iter().filter(|s| s.shapes > 1).count();
    if several * 10 > seen.len() {
        out += &format!("\nseveral  {} separate shapes in {:.0}% of the pictures: more than one person, or a thing beside them. All of them are kept", seen.iter().map(|s| s.shapes).max().unwrap_or(2), several as f64 * 100.0 / seen.len() as f64);
    }
    Some(out)
}

const ROUGH: f64 = 9.0;
const STEP: f64 = 1.2;

pub fn cutout(files: &[String], out: Option<&str>) -> Result<String, String> {
    let [clip] = files else { return Err("which clip? One at a time: postyframes cutout clip.mp4 -o person.webm".into()) };
    let out = out.ok_or(format!("where to? postyframes cutout {clip} -o person.webm"))?;
    if !out.to_ascii_lowercase().ends_with(".webm") {
        return Err(format!("{out}: the person needs a clear background, so the name has to end in .webm"));
    }
    let file = Path::new(clip).canonicalize().map_err(|_| format!("the video \"{clip}\" was not found"))?;
    let to = std::path::absolute(out).map_err(|e| e.to_string())?;
    if to.canonicalize().is_ok_and(|t| t == file) {
        return Err(format!("{out} is the clip itself. Give the person another name"));
    }
    let work = std::env::temp_dir().join(format!("postyframes-cutout-{}", std::process::id()));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let part = to.with_file_name(format!("{}.{}.part.webm", to.file_stem().unwrap_or_default().to_string_lossy(), std::process::id()));
    let done = make(&file, clip, &to, &part, &work);
    let _ = fs::remove_dir_all(&work);
    crate::guard::remove(&part);
    done
}

fn tools(net: &Net) -> Result<(PathBuf, PathBuf), String> {
    if let Some(d) = own() {
        eprintln!("PF_CUTOUT is set: the program and the model in {} are used as they are, without a checksum", d.display());
        return Ok((d.join(format!("postyframes-cutout{}", std::env::consts::EXE_SUFFIX)), d.join(net.name)));
    }
    let part = program(&PROGRAMS, std::env::consts::OS, std::env::consts::ARCH)?;
    let dir = home()?;
    let (file, model) = (dir.join(part.name), dir.join(net.name));
    sound(&file, &part)?;
    sound(&model, &net.piece())?;
    Ok((file, model))
}

fn make(file: &Path, clip: &str, to: &Path, part: &Path, work: &Path) -> Result<String, String> {
    let plain = crate::clip::plain(file, work)?;
    let (said, rate) = crate::clip::pace(file).ok_or(format!("the video \"{clip}\" does not say how many pictures a second it has"))?;
    let full = plain.size;
    let net = if full.1 > full.0 { &MODEL.standing } else { &MODEL.lying };
    let (program, model) = tools(net)?;
    let mut hands = Hands::open(&program, &model, net)?;
    let size = (net.wide, net.high);
    let mut c = Command::new("ffmpeg");
    c.current_dir(work).args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", crate::sound::MEDIA]).args(plain.decoder.iter().flat_map(|d| ["-c:v", d.as_str()])).arg("-i").arg(file);
    c.args(["-map", "0:v:0", "-vf", &format!("fps={said}:start_time=0,{}", plain.filter), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).stdin(Stdio::null()).stdout(Stdio::piped());
    let mut reader = Fed::start(&mut c, "ffmpeg")?;
    let mut from = BufReader::new(reader.child.stdout.take().ok_or("no pipe")?);
    let threads = rayon::current_num_threads().to_string();
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", full.0, full.1), "-r", &said, "-i", "-", "-vf", "scale=out_color_matrix=bt709:out_range=tv,setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709"]);
    c.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-auto-alt-ref", "0", "-b:v", "0", "-crf", "20", "-deadline", "good", "-cpu-used", "4", "-row-mt", "1", "-threads", &threads]).arg(part).stdin(Stdio::piped()).stdout(Stdio::null());
    crate::guard::file(part);
    let mut writer = Fed::start(&mut c, "ffmpeg")?;
    let mut maker = Maker { to: writer.child.stdin.take().ok_or("no pipe")?, size, full, seen: vec![], before: None };
    crate::beat::count(format!("cutting the person out of {clip}"), 0, (plain.long * rate).round() as usize);
    let (mut last, mut now): (Option<Shot>, Option<Shot>) = (None, None);
    let mut wrong = None;
    loop {
        let mut whole = vec![0u8; full.0 * full.1 * 3];
        if from.read_exact(&mut whole).is_err() {
            break;
        }
        let next = shot(&mut hands, whole, full, size)?;
        if let Some(n) = &now {
            wrong = maker.put(last.as_ref(), n, Some(&next)).err();
        }
        if wrong.is_some() {
            break;
        }
        last = now.replace(next);
    }
    if let (Some(n), None) = (&now, &wrong) {
        wrong = maker.put(last.as_ref(), n, None).err();
    }
    let Maker { to: end, seen, .. } = maker;
    drop(end);
    if let Some(w) = wrong {
        return Err(writer.end().err().map_or(w.clone(), |m| format!("{w} ({m})")));
    }
    reader.end().map_err(|m| format!("the video \"{clip}\" can't be read to its end: {m}"))?;
    writer.end().map_err(|m| format!("the new clip could not be written: {m}"))?;
    if seen.is_empty() {
        return Err(format!("the video \"{clip}\" has no pictures"));
    }
    let facts = told(&seen, full, rate).ok_or(format!("no person was found in {clip}, so nothing was written"))?;
    fs::rename(part, to).map_err(|e| format!("can't write to {}: {e}", to.display()))?;
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let blind = if crate::clip::decoders().iter().any(|d| d == "libvpx-vp9") { "" } else { "\nwarning  this ffmpeg lacks the decoder libvpx-vp9, so a film here shows the person on a full background that covers the words (check says clear-lost). Install a full build of ffmpeg" };
    Ok(format!("{}  {} x {} px, {} pictures, {} a second, {:.2} s: like {clip}, so both lie exactly on each other. Without sound\n{facts}{blind}\nuse      <video src=\"{clip}\"/> then the words, then <video src=\"{name}\"/>, both clips with the same place, size, skip, speed and until\n{LIMITS}\n{}", to.display(), full.0, full.1, seen.len(), (rate * 1000.0).round() / 1000.0, seen.len() as f64 / rate, terms()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pf-cutout-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_part_without_a_checksum_is_said_to_be_missing() {
        let all = [Program { os: "linux", chip: "x86_64", name: "part", size: 0, sum: "" }, Program { os: "macos", chip: "aarch64", name: "part-mac", size: 5, sum: "abc" }];
        let why = program(&all, "linux", "x86_64").err().unwrap();
        assert!(why.contains("not available yet") && why.contains("Nothing was downloaded"), "{why}");
        assert!(program(&all, "plan9", "x86_64").err().unwrap().contains("not made for this system (plan9, x86_64)"));
        let p = program(&all, "macos", "aarch64").unwrap();
        assert!(p.url.ends_with("/cutout-v1/part-mac") && p.url.starts_with("https://github.com/xhusnain/postyframes/"), "{}", p.url);
        assert!(PROGRAMS.iter().all(|p| p.sum.is_empty() == (p.size == 0) && [0, 64].contains(&p.sum.len())));
    }

    #[test]
    fn only_the_file_that_was_tried_is_used() {
        let d = temp("sums");
        let far = d.join("far");
        fs::write(&far, "the right file").unwrap();
        let sum: &'static str = summed(&far).unwrap().leak();
        let url = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, far.display().to_string().replace('\\', "/"));
        let right = Piece { name: "near", url: url.clone(), size: 14, sum };
        let near = d.join("near");
        assert!(sound(&near, &right).unwrap_err().contains("`postyframes fetch cutout`"));
        fs::write(&near, "another file!!").unwrap();
        let why = sound(&near, &right).unwrap_err();
        assert!(why.contains("not the file that was tried") && why.contains("`postyframes fetch cutout`"), "{why}");
        assert_eq!(bring(&d, &right, "=file").unwrap(), near);
        assert!(sound(&near, &right).is_ok() && fs::read(&near).unwrap() == b"the right file");
        let wrong = Piece { name: "wrong", url, size: 14, sum: "00000000000000000000000000000000000000000000000000000000000000ff" };
        let why = bring(&d, &wrong, "=file").unwrap_err();
        assert!(why.contains("thrown away") && !d.join("wrong").exists(), "{why}");
        let _ = fs::remove_dir_all(d);
    }

    fn cloth(w: usize, h: usize, by: f32) -> Vec<u8> {
        (0..w * h).map(|i| ((i % w) as f32 + by, (i / w) as f32)).map(|(x, y)| (128.0 + 60.0 * (x * 0.13).sin() * (y * 0.09).cos() + 50.0 * (x * 0.041 + y * 0.07).sin()) as u8).collect()
    }

    fn levels(w: usize, h: usize, px: Vec<u8>) -> Vec<Grey> {
        let mut g = vec![Grey { w, h, px }.half()];
        while g.len() < LEVELS {
            g.push(g[g.len() - 1].half());
        }
        g
    }

    #[test]
    fn movement_is_found_and_a_mask_that_flickers_once_is_steadied() {
        let (w, h) = (640, 384);
        let shot = |by: f32, mask: u8| {
            let px = cloth(w, h, by);
            Shot { whole: vec![], small: px.iter().flat_map(|v| [*v; 3]).collect(), mask: vec![mask; w * h], grey: levels(w, h, px) }
        };
        let (a, b, c) = (shot(0.0, 255), shot(14.0, 0), shot(28.0, 255));
        let (back, on) = (Way::between(&b.grey, &a.grey), Way::between(&b.grey, &c.grey));
        let v = back.at(320, 192);
        assert!((v[0] - 14.0).abs() < 1.0 && v[1].abs() < 1.0, "{v:?}");
        let v = on.at(320, 192);
        assert!((v[0] + 14.0).abs() < 1.0 && v[1].abs() < 1.0, "{v:?}");
        let (p, n) = (moved(&b, &a, &a.mask, &back, (w, h)), moved(&b, &c, &c.mask, &on, (w, h)));
        let i = 192 * w + 320;
        assert_eq!(middle(b.mask[i], p[i], n[i]), 255);
        assert_eq!(middle(0, None, Some(255)), 0);
    }

    #[test]
    fn half_clear_edges_lose_the_colour_behind_them() {
        let (w, h) = (128, 64);
        let mask: Vec<u8> = (0..w * h).map(|i| ((72.0 - (i % w) as f32) * 32.0).clamp(0.0, 255.0) as u8).collect();
        let small: Vec<u8> = mask.iter().flat_map(|a| { let k = *a as f32 / 255.0; [200.0 * k, 40.0 * k + 220.0 * (1.0 - k), 60.0 * k].map(|v| v as u8) }).collect();
        let out = laid(&small, &small, &mask, (w, h), (w, h));
        let half = (0..w).find(|x| (100..160).contains(&mask[32 * w + x])).unwrap();
        let p = &out[(32 * w + half) * 4..][..4];
        assert!(small[(32 * w + half) * 3 + 1] > 110, "the clip shows green there");
        assert!(p[0].abs_diff(200) < 25 && p[1].abs_diff(40) < 30 && p[2].abs_diff(60) < 25 && p[3] == mask[32 * w + half], "{p:?}");
    }

    #[test]
    fn two_people_are_two_shapes_and_a_speck_is_none() {
        let (w, h) = (640, 384);
        let of = |boxes: &[[usize; 4]]| (0..w * h).map(|i| if boxes.iter().any(|b| (b[0]..b[2]).contains(&(i % w)) && (b[1]..b[3]).contains(&(i / w))) { 255 } else { 0 }).collect::<Vec<u8>>();
        let two = measured(&of(&[[80, 80, 200, 384], [400, 96, 520, 384], [600, 8, 616, 24]]), (w, h), 0.0);
        assert_eq!((two.shapes, two.place), (2, Some([0.125, 80.0 / 384.0, 0.8125, 1.0])));
        assert!(measured(&of(&[]), (w, h), 0.0).place.is_none());
        assert_eq!(times(&[3, 4, 5, 40], 10.0), "0.30 to 0.50 s, 4.00 s");
    }
}
