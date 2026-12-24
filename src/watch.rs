use crate::trim::Word;
use std::{
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Big,
    Local,
    Moving,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub kind: Kind,
    pub from: f64,
    pub to: f64,
    pub area: [f64; 4],
    pub still: f64,
    pub again: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Watched {
    pub seen: Vec<Seen>,
    pub long: f64,
}

const FPS: f64 = 10.0;
const CELL: usize = 4;
const LONG: usize = 240;
const CALM: usize = 4;
const SMALL: f64 = 0.055;

struct Frames {
    out: BufReader<std::process::ChildStdout>,
    child: std::process::Child,
    w: usize,
    h: usize,
}

impl Frames {
    fn open(file: &Path) -> Result<Frames, String> {
        let size = format!("fps={FPS},scale=w='if(gte(iw,ih),{LONG},-{CELL})':h='if(gte(iw,ih),-{CELL},{LONG})':flags=area");
        let mut child = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", crate::sound::MEDIA, "-i"]).arg(file).args(["-an", "-sn", "-vf", &size, "-f", "image2pipe", "-c:v", "ppm", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "ffmpeg was not found")?;
        let out = BufReader::with_capacity(1 << 20, child.stdout.take().ok_or("ffmpeg gave no picture")?);
        Ok(Frames { out, child, w: 0, h: 0 })
    }

    fn next(&mut self) -> Option<Vec<u8>> {
        let mut head = vec![];
        while head.len() < 3 {
            let mut line = String::new();
            if self.out.read_line(&mut line).ok()? == 0 {
                return None;
            }
            head.extend(line.split_whitespace().skip(usize::from(line.starts_with("P6"))).filter_map(|n| n.parse::<usize>().ok()));
        }
        (self.w, self.h) = (head[0], head[1]);
        let mut px = vec![0; self.w * self.h * 3];
        self.out.read_exact(&mut px).ok()?;
        Some(px)
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn step(a: &[u8], b: &[u8]) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2]))
}

fn noise(some: &[Vec<u8>]) -> u8 {
    let mut each: Vec<u8> = some.windows(2).map(|p| {
        let mut count = [0usize; 256];
        p[0].as_chunks::<3>().0.iter().zip(p[1].as_chunks::<3>().0).for_each(|(a, b)| count[step(a, b) as usize] += 1);
        let mut left = p[0].len() / 3 / 200;
        (0..256).rev().find(|v| {
            let over = count[*v] > left;
            left = left.saturating_sub(count[*v]);
            over
        }).unwrap_or(0) as u8
    }).collect();
    each.sort_unstable();
    each.get(each.len() / 4).copied().unwrap_or(0)
}

fn fresh(file: &Path) -> Vec<usize> {
    let Ok(o) = Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"]).arg(file).output() else { return vec![] };
    String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_once(',')).filter(|p| p.1.contains('K')).filter_map(|p| Some((p.0.parse::<f64>().ok()? * FPS).round() as usize)).collect()
}

#[derive(Clone, Copy)]
struct Burst {
    cell: usize,
    from: usize,
    to: usize,
    ink: [usize; 4],
}

struct Grid {
    w: usize,
    cols: usize,
    rows: usize,
    limit: u8,
}

impl Grid {
    fn faint(&self, a: &[u8], b: &[u8], cell: usize) -> bool {
        let (cx, cy) = (cell % self.cols * CELL, cell / self.cols * CELL);
        let most = self.limit.saturating_mul(3);
        (cy..cy + CELL).all(|y| (cx..cx + CELL).all(|x| {
            let i = (y * self.w + x) * 3;
            step(&a[i..i + 3], &b[i..i + 3]) <= most
        }))
    }

    fn keep(&self, rest: &mut [u8], now: &[u8], cell: usize) {
        for y in cell / self.cols * CELL..(cell / self.cols + 1) * CELL {
            let at = (y * self.w + cell % self.cols * CELL) * 3;
            rest[at..at + CELL * 3].copy_from_slice(&now[at..at + CELL * 3]);
        }
    }

    fn apart(&self, a: &[u8], b: &[u8], cell: usize) -> Option<[usize; 4]> {
        let (cx, cy) = (cell % self.cols * CELL, cell / self.cols * CELL);
        let (mut n, mut ink) = (0, [usize::MAX, usize::MAX, 0, 0]);
        for y in cy..cy + CELL {
            let at = (y * self.w + cx) * 3;
            for x in 0..CELL {
                let i = at + x * 3;
                if step(&a[i..i + 3], &b[i..i + 3]) > self.limit {
                    n += 1;
                    ink = [ink[0].min(cx + x), ink[1].min(y), ink[2].max(cx + x + 1), ink[3].max(y + 1)];
                }
            }
        }
        (n >= 2).then_some(ink)
    }

    fn small(&self, k: [usize; 4]) -> bool {
        let most = SMALL * self.w.max(self.rows * CELL) as f64;
        ((k[2].saturating_sub(k[0])) as f64) < most && ((k[3].saturating_sub(k[1])) as f64) < most
    }

    fn around(&self, cell: usize, by: usize) -> impl Iterator<Item = usize> + use<> {
        let (x, y, cols) = (cell % self.cols, cell / self.cols, self.cols);
        let (x1, y1) = ((x + by).min(self.cols - 1), (y + by).min(self.rows - 1));
        (y.saturating_sub(by)..=y1).flat_map(move |b| (x.saturating_sub(by)..=x1).map(move |a| b * cols + a))
    }
}

fn join(a: [usize; 4], b: [usize; 4]) -> [usize; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn top(of: &mut [usize], mut i: usize) -> usize {
    while of[i] != i {
        of[i] = of[of[i]];
        i = of[i];
    }
    i
}

fn groups(g: &Grid, all: &[Burst], reach: usize, gap: usize) -> Vec<Vec<Burst>> {
    let mut of: Vec<usize> = (0..all.len()).collect();
    let mut at: Vec<Vec<usize>> = vec![vec![]; g.cols * g.rows];
    for (i, b) in all.iter().enumerate() {
        for c in g.around(b.cell, reach) {
            for k in at[c].iter().rev().take(8).filter(|k| all[**k].to + gap >= b.from && b.to + gap >= all[**k].from) {
                let (p, q) = (top(&mut of, *k), top(&mut of, i));
                of[p] = q;
            }
        }
        at[b.cell].push(i);
    }
    let mut out: std::collections::BTreeMap<usize, Vec<Burst>> = Default::default();
    for (i, b) in all.iter().enumerate() {
        out.entry(top(&mut of, i)).or_default().push(*b);
    }
    out.into_values().collect()
}

pub fn watch(file: &Path) -> Result<Watched, String> {
    let mut film = Frames::open(file)?;
    let keys = fresh(file);
    let mut first: Vec<Vec<u8>> = vec![];
    while first.len() < 300 {
        match film.next() {
            Some(f) => first.push(f),
            None => break,
        }
    }
    if first.is_empty() {
        return Err(format!("{} has no picture that can be read", file.display()));
    }
    let limit = (noise(&first) as usize * 4).clamp(9, 40) as u8;
    let g = Grid { w: film.w, cols: film.w / CELL, rows: film.h / CELL, limit };
    let cells = g.cols * g.rows;
    let mut rest = first[0].clone();
    let mut last: Vec<Vec<u8>> = vec![first[0].clone(); CALM];
    let mut open: Vec<Option<(usize, usize)>> = vec![None; cells];
    let mut bursts: Vec<Burst> = vec![];
    let mut acts: Vec<Vec<bool>> = vec![vec![false; cells]];
    let mut n = 1;
    let mut early = first.into_iter().skip(1);
    while let Some(now) = early.next().or_else(|| film.next()) {
        let again = keys.iter().any(|k| *k == n || k + 1 == n);
        let mut act: Vec<Option<[usize; 4]>> = vec![None; cells];
        for (c, open) in open.iter_mut().enumerate() {
            act[c] = g.apart(&now, &last[CALM - 1], c);
            let moved = act[c].is_some();
            match open {
                None => {
                    if g.apart(&now, &rest, c).is_none() {
                    } else if again && g.faint(&now, &rest, c) {
                        g.keep(&mut rest, &now, c);
                    } else {
                        *open = Some((n, 0));
                    }
                }
                Some((from, calm)) => {
                    *calm = if moved || g.apart(&now, &last[0], c).is_some() && *calm + 1 >= CALM { 0 } else { *calm + 1 };
                    if *calm >= CALM {
                        if let Some(ink) = g.apart(&now, &rest, c) {
                            bursts.push(Burst { cell: c, from: *from, to: n - CALM, ink });
                        }
                        g.keep(&mut rest, &now, c);
                        *open = None;
                    }
                }
            }
        }
        acts.push(large(&g, &act));
        last.rotate_left(1);
        last[CALM - 1] = now;
        n += 1;
    }
    for (c, o) in open.iter().enumerate() {
        if let Some(((from, _), ink)) = o.zip(g.apart(&last[CALM - 1], &rest, c)) {
            bursts.push(Burst { cell: c, from, to: n - 1, ink });
        }
    }
    Ok(Watched { seen: sorted(&g, bursts, &running(&g, &acts), n), long: n as f64 / FPS })
}

fn large(g: &Grid, act: &[Option<[usize; 4]>]) -> Vec<bool> {
    let (mut out, mut done) = (vec![false; act.len()], vec![false; act.len()]);
    for c in 0..act.len() {
        if done[c] || act[c].is_none() {
            continue;
        }
        let (mut part, mut at, mut ink) = (vec![c], 0, [usize::MAX, usize::MAX, 0, 0]);
        done[c] = true;
        while at < part.len() {
            ink = act[part[at]].map_or(ink, |k| join(ink, k));
            for k in g.around(part[at], 1) {
                if !done[k] && act[k].is_some() {
                    done[k] = true;
                    part.push(k);
                }
            }
            at += 1;
        }
        if !g.small(ink) {
            part.iter().for_each(|k| out[*k] = true);
        }
    }
    out
}

fn running(g: &Grid, acts: &[Vec<bool>]) -> Vec<Burst> {
    let (n, wide) = (acts.len(), (2.0 * FPS) as usize);
    let mut out = vec![];
    for c in 0..g.cols * g.rows {
        let live: Vec<bool> = acts.iter().map(|a| g.around(c, 1).any(|k| a[k])).collect();
        let ink = [c % g.cols * CELL, c / g.cols * CELL, (c % g.cols + 1) * CELL, (c / g.cols + 1) * CELL];
        let mut sum = 0usize;
        let mut keep = |s: (usize, usize)| {
            let (from, to) = (s.0 + live[s.0..=s.1].iter().position(|l| *l).unwrap_or(0), s.0 + live[s.0..=s.1].iter().rposition(|l| *l).unwrap_or(0));
            if to >= from + wide {
                out.push(Burst { cell: c, from, to, ink });
            }
        };
        let mut span: Option<(usize, usize)> = None;
        for i in 0..n {
            sum += usize::from(live[i]);
            if i >= wide {
                sum -= usize::from(live[i - wide]);
            }
            if i + 1 >= wide && sum * 10 >= wide * 7 {
                let from = i + 1 - wide;
                match &mut span {
                    Some(s) if from <= s.1 + 5 => s.1 = i,
                    _ => {
                        span.into_iter().for_each(&mut keep);
                        span = Some((from, i));
                    }
                }
            }
        }
        span.into_iter().for_each(keep);
    }
    out.sort_by_key(|b| b.from);
    out
}

fn parted(g: &Grid, runs: Vec<Burst>) -> Vec<Vec<Burst>> {
    let all = g.cols * g.rows;
    let end = runs.iter().map(|b| b.to).max().unwrap_or(0);
    let mut live = vec![0usize; end + 1];
    runs.iter().for_each(|b| live[b.from..=b.to].iter_mut().for_each(|n| *n += 1));
    let most = |n: &usize| *n * 4 >= all;
    let (Some(from), Some(to)) = (live.iter().position(most), live.iter().rposition(most)) else { return vec![runs] };
    if to < from + FPS as usize {
        return vec![runs];
    }
    let long = |b: &Burst| b.to >= b.from + (2.0 * FPS) as usize;
    let before: Vec<Burst> = runs.iter().map(|b| Burst { to: b.to.min(from), ..*b }).filter(long).collect();
    let after: Vec<Burst> = runs.iter().map(|b| Burst { from: b.from.max(to), ..*b }).filter(long).collect();
    let wide: Vec<Burst> = runs.iter().filter(|b| b.from <= to && b.to >= from).map(|b| Burst { from: b.from.max(from), to: b.to.min(to), ..*b }).collect();
    let mut out = vec![wide];
    out.extend(groups(g, &before, 1, 0));
    out.extend(groups(g, &after, 1, 0));
    out
}

fn wide(a: &[f64; 4]) -> bool {
    a[2] * a[3] >= 4000.0
}

fn shared(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let along = |i: usize| ((a[i] + a[i + 2]).min(b[i] + b[i + 2]) - a[i].max(b[i])).max(0.0);
    along(0) * along(1)
}

fn both(a: &[f64; 4], b: &[f64; 4]) -> [f64; 4] {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

fn joined(all: Vec<Seen>) -> Vec<Seen> {
    struct Same {
        of: Vec<usize>,
        area: [f64; 4],
        to: f64,
        last: f64,
    }
    let size = |a: &[f64; 4]| a[2] * a[3];
    let page = |s: &&Seen| s.kind == Kind::Big && size(&s.area) >= 5000.0 || s.kind == Kind::Moving && wide(&s.area);
    let stops: Vec<f64> = all.iter().filter(page).map(|s| s.from).collect();
    let cut = |a: f64, b: f64| stops.iter().any(|t| a < *t && *t <= b + 0.05);
    let part = |s: &Seen| s.kind != Kind::Big && !wide(&s.area);
    let mut same: Vec<Same> = vec![];
    for (i, s) in all.iter().enumerate().filter(|(_, s)| part(s) && s.to - s.from >= 0.95) {
        let mut one = Same { of: vec![i], area: s.area, to: s.to, last: s.from };
        same.retain(|o| {
            let hit = s.from - o.to <= 2.5 && !cut(o.last, s.from) && shared(&o.area, &s.area) >= 0.6 * size(&o.area).min(size(&s.area));
            if hit {
                one.of.extend(&o.of);
                (one.area, one.to, one.last) = (both(&one.area, &o.area), one.to.max(o.to), one.last.max(o.last));
            }
            !hit
        });
        same.push(one);
    }
    let (mut gone, mut new) = (vec![false; all.len()], vec![]);
    for o in same {
        let start = o.of.iter().map(|i| all[*i].from).fold(f64::MAX, f64::min);
        let mut spans: Vec<(f64, f64)> = o.of.iter().map(|i| (all[*i].from, all[*i].to)).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let busy = spans.iter().fold((0.0, start), |(sum, end), s| (sum + (s.1 - s.0.max(end)).max(0.0), s.1.max(end))).0;
        let near = |s: &Seen| s.from >= start && s.from <= o.to || s.from >= start - 1.0 && s.from <= o.to + 1.0 && !cut(o.last, s.from) && !cut(s.from, start);
        let rest = || all.iter().enumerate().filter(|(i, s)| !gone[*i] && !o.of.contains(i) && near(s));
        let inside: Vec<usize> = rest().filter(|(_, s)| part(s) && shared(&s.area, &o.area) >= 0.8 * size(&s.area)).map(|(i, _)| i).collect();
        let mut large: Vec<usize> = rest().filter(|(_, s)| s.kind == Kind::Big && size(&s.area) < 5000.0 && shared(&s.area, &o.area) >= 0.6 * size(&o.area)).map(|(i, _)| i).collect();
        if large.len() < 3 {
            large.clear();
        }
        let every: Vec<usize> = o.of.iter().copied().chain(inside).chain(large.iter().copied()).collect();
        if every.len() < 3 && o.of.len() < 2 || o.to - start < 3.0 || busy < 0.5 * (o.to - start) {
            continue;
        }
        let area = large.iter().fold(o.area, |a, i| both(&a, &all[*i].area));
        let from = every.iter().map(|i| all[*i].from).fold(f64::MAX, f64::min);
        let to = every.iter().map(|i| all[*i].to).fold(0.0, f64::max);
        every.iter().for_each(|i| gone[*i] = true);
        new.push(Seen { kind: Kind::Moving, from, to, area, still: 0.0, again: true });
    }
    let mut out: Vec<Seen> = all.into_iter().zip(gone).filter(|(_, g)| !g).map(|(s, _)| s).chain(new).collect();
    out.sort_by(|a, b| a.from.total_cmp(&b.from));
    out
}

fn sorted(g: &Grid, mut bursts: Vec<Burst>, runs: &[Burst], n: usize) -> Vec<Seen> {
    let (w, h) = (g.w as f64, (g.rows * CELL) as f64);
    let small = |k: [usize; 4]| g.small(k);
    let thin = |k: [usize; 4]| (k[2] - k[0]).min(k[3] - k[1]) < 3;
    let seen = |kind: Kind, from: usize, to: usize, k: [usize; 4]| Seen { kind, from: from as f64 / FPS, to: (to as f64 / FPS).max((from as f64 + 1.0) / FPS), area: [k[0] as f64 / w * 100.0, k[1] as f64 / h * 100.0, (k[2] - k[0]) as f64 / w * 100.0, (k[3] - k[1]) as f64 / h * 100.0], still: 0.0, again: false };
    let whole = |all: &[Burst]| all.iter().map(|b| b.ink).reduce(join).unwrap_or([0; 4]);
    let mut out: Vec<Seen> = vec![];
    let mut busy: Vec<(usize, usize, [usize; 4])> = vec![];
    for r in groups(g, runs, 1, 0).into_iter().flat_map(|r| parted(g, r)) {
        let (k, from, to) = (whole(&r), r.iter().map(|b| b.from).min().unwrap_or(0), r.iter().map(|b| b.to).max().unwrap_or(0));
        if !small(k) && r.len() >= 6 {
            busy.push((from, to, k));
            out.push(seen(Kind::Moving, from, to, k));
        }
    }
    bursts.retain(|b| !busy.iter().any(|(from, to, k)| b.from + 3 >= *from && b.from <= to + 6 && b.ink[0] + CELL >= k[0] && b.ink[1] + CELL >= k[1] && b.ink[2] <= k[2] + CELL && b.ink[3] <= k[3] + CELL));
    let mut each: Vec<Vec<usize>> = vec![vec![]; g.cols * g.rows];
    bursts.iter().for_each(|b| each[b.cell].push(b.from));
    bursts.retain(|b| each[b.cell].iter().filter(|f| f.abs_diff(b.from) <= 15).count() < 3);
    bursts.sort_by_key(|b| b.from);
    let mut left: Vec<Burst> = vec![];
    let mut i = 0;
    while i < bursts.len() {
        let j = i + bursts[i..].partition_point(|b| b.from <= bursts[i].from + 3);
        let part = &bursts[i..j];
        let k = whole(part);
        if part.len() as f64 >= 0.12 * (g.cols * g.rows) as f64 && ((k[2] - k[0]) * (k[3] - k[1])) as f64 >= 0.4 * w * h {
            let mut ends: Vec<usize> = part.iter().map(|b| b.to).collect();
            ends.sort_unstable();
            let (from, mut to, mut k, mut m) = (part[part.len() / 10].from, ends[ends.len() * 9 / 10], k, j);
            while m < bursts.len() && bursts[m].from <= to + 1 && bursts[m].from <= from + 10 {
                to = to.max(bursts[m].to.min(from + 15));
                k = join(k, bursts[m].ink);
                m += 1;
            }
            left.retain(|b| b.to + 2 < from);
            out.push(seen(Kind::Big, from, to, k));
            i = m;
        } else {
            left.push(bursts[i]);
            i += 1;
        }
    }
    let mut wait = groups(g, &left, 3, 5);
    while let Some(r) = wait.pop() {
        if small(whole(&r)) || thin(whole(&r)) {
            continue;
        }
        let reach = |i: usize| i + r[i..].partition_point(|b| b.from <= r[i].from + 2);
        let core = (0..r.len()).max_by_key(|i| reach(*i) - i).unwrap_or(0);
        let mut end = reach(core);
        let main = (end - core) * 2 >= r.len() && !small(whole(&r[core..end]));
        let (mut mine, mut more) = if main { (r[core..end].to_vec(), r[..core].to_vec()) } else { (r.clone(), vec![]) };
        let mut k = whole(&mine);
        while main && end < r.len() {
            let (b, near) = (r[end], 2 * CELL);
            if b.from <= mine[mine.len() - 1].from + 3 && b.ink[0] + near >= k[0] && b.ink[1] + near >= k[1] && b.ink[2] <= k[2] + near && b.ink[3] <= k[3] + near {
                k = join(k, b.ink);
                mine.push(b);
            } else {
                more.push(b);
            }
            end += 1;
        }
        wait.extend(groups(g, &more, 3, 5));
        out.push(seen(Kind::Local, mine[0].from, mine.iter().map(|b| b.to).max().unwrap_or(0), whole(&mine)));
    }
    let size = |a: &Seen| a.area[2] * a.area[3];
    out.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let mut all: Vec<Seen> = vec![];
    for s in out {
        let inside = |o: &Seen| ((o.area[0] + o.area[2]).min(s.area[0] + s.area[2]) - o.area[0].max(s.area[0])).max(0.0) * ((o.area[1] + o.area[3]).min(s.area[1] + s.area[3]) - o.area[1].max(s.area[1])).max(0.0) > 0.6 * size(&s);
        match all.iter_mut().find(|o| s.kind == Kind::Local && o.kind == Kind::Local && s.from <= o.to + 0.15 && o.from <= s.to + 0.15 && inside(o)) {
            Some(o) => (o.from, o.to) = (o.from.min(s.from), o.to.max(s.to)),
            None => all.push(s),
        }
    }
    all.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut out = joined(all);
    let ends = n as f64 / FPS;
    for i in 0..out.len() {
        let next = out.iter().enumerate().filter(|(k, s)| *k != i && (s.kind != Kind::Moving || wide(&s.area)) && s.to > out[i].to).map(|(_, s)| s.from).fold(ends, f64::min);
        out[i].still = (next - out[i].to).max(0.0);
    }
    out
}

fn place(a: &[f64; 4]) -> String {
    format!("{:.0},{:.0} {:.0}×{:.0}", a[0], a[1], a[2], a[3])
}

fn during(words: &[Word], from: f64, to: f64) -> String {
    let said = |w: &[Word]| w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
    let now: Vec<Word> = words.iter().filter(|w| w.1 < to && w.2 > from).cloned().collect();
    if let Some(l) = now.last() {
        let some = &now[now.len().saturating_sub(8)..];
        return format!("  while \"{}\"{}", said(some), if to > l.2 + 0.1 { format!(", {:.1} s longer than the words", to - l.2) } else { String::new() });
    }
    let last = words.iter().rposition(|w| w.2 <= from).filter(|i| from - words[*i].2 < 3.0);
    last.map_or(String::new(), |i| {
        let first = (0..=i).rev().take(5).take_while(|k| *k == i || !crate::lang::stops(&words[*k].0)).last().unwrap_or(i);
        format!("  {:.1} s after \"{}\": +{:.1}s shows it", from - words[i].2, said(&words[first..=i]), ((to - words[i].2 + 0.5) * 10.0).ceil() / 10.0)
    })
}

pub fn tell(w: &Watched, words: &[Word]) -> String {
    let mut lines: Vec<(Kind, f64, f64, Vec<[f64; 4]>, bool)> = vec![];
    for s in &w.seen {
        match lines.last_mut().filter(|l| l.0 == s.kind && s.kind == Kind::Local && s.from <= l.1 + 0.25) {
            Some(l) => {
                l.2 = l.2.max(s.to);
                l.3.push(s.area);
            }
            None => lines.push((s.kind, s.from, s.to, vec![s.area], s.again)),
        }
    }
    let mut out = String::from("Changes in the picture (boxes in %: left,top width×height)\n");
    let first = lines.iter().find(|l| l.0 != Kind::Moving).map_or(w.long, |l| l.1);
    if first >= 1.0 {
        out += &format!("  {:6.1}–{:<5.1} still, {first:.1} s\n", 0.0, first);
    }
    let all = lines.len();
    for (i, (kind, from, to, at, again)) in lines.iter().enumerate().take(60) {
        let name = match kind { Kind::Big => "big change", Kind::Local => "local change", Kind::Moving => "moving area" };
        let mut at = at.clone();
        at.sort_by(|a, b| (b[2] * b[3]).total_cmp(&(a[2] * a[3])));
        let more = at.len().saturating_sub(3);
        out += &format!("  {from:6.1}–{to:<5.1} {name:<12} {}{}", at.iter().take(3).map(place).collect::<Vec<_>>().join(" and "), if more > 0 { format!(" and {more} smaller") } else { String::new() });
        if *kind == Kind::Moving {
            out += if *again { "  changes again and again: probably a film or an animation. It can hide a small change close beside it\n" } else if wide(&at[0]) { "  most of the picture keeps changing: a page that scrolls, a film or an animation. Look at it before you cut here\n" } else { "  never still: a film, an animation or a part that scrolls. The other lines leave it out\n" };
            continue;
        }
        out += &during(words, *from, *to);
        let counts = |l: &&(Kind, f64, f64, Vec<[f64; 4]>, bool)| l.0 != Kind::Moving || wide(&l.3[0]);
        let end = lines[..=i].iter().filter(counts).map(|l| l.2).fold(0.0, f64::max);
        let next = lines[i + 1..].iter().find(counts).map_or(w.long, |l| l.1);
        out += &if next - end >= 0.5 { format!("  then still to {next:.1} s ({:.1} s)\n", next - end) } else { "\n".to_string() };
    }
    if all > 60 {
        out += &format!("  and {} more\n", all - 60);
    }
    out + "A click is not visible in a picture, only what it changes. The pointer, blinking and whatever is smaller than about 5% of the long side are left out\n"
}

pub fn list(w: &Watched) -> serde_json::Value {
    serde_json::json!({"seconds": w.long, "changes": w.seen.iter().map(|s| serde_json::json!({"kind": match s.kind { Kind::Big => "big change", Kind::Local => "local change", Kind::Moving => "moving area" }, "from": s.from, "to": s.to, "box": s.area.map(|v| (v * 10.0).round() / 10.0), "again_and_again": s.again, "still_after": if s.kind == Kind::Moving { serde_json::Value::Null } else { serde_json::json!((s.still * 10.0).round() / 10.0) }})).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_on_a_page_that_scrolls_later_stays_its_own_area() {
        let g = Grid { w: 160, cols: 40, rows: 30, limit: 9 };
        let cell = |c: usize, from: usize, to: usize| Burst { cell: c, from, to, ink: [c % 40 * CELL, c / 40 * CELL, (c % 40 + 1) * CELL, (c / 40 + 1) * CELL] };
        let film = |c: usize| (10..20).contains(&(c % 40)) && (10..20).contains(&(c / 40));
        let runs: Vec<Burst> = (0..1200).map(|c| cell(c, if film(c) { 12 } else { 60 }, 90)).collect();
        let page: Vec<Burst> = (0..1200).map(|c| cell(c, 10, 11)).collect();
        let seen = sorted(&g, page, &runs, 120);
        let all: Vec<(Kind, f64, f64)> = seen.iter().map(|s| (s.kind, s.from, s.to)).collect();
        assert_eq!(all, [(Kind::Big, 1.0, 1.1), (Kind::Moving, 1.2, 6.0), (Kind::Moving, 6.0, 9.0)]);
        assert!(!wide(&seen[1].area) && wide(&seen[2].area));
        assert!((seen[0].still - 4.9).abs() < 0.01, "{}", seen[0].still);
        let told = tell(&Watched { seen, long: 12.0 }, &[]);
        assert!(told.contains("then still to 6.0 s") && told.contains("a page that scrolls"), "{told}");
    }

    fn one(kind: Kind, from: f64, to: f64, area: [f64; 4]) -> Seen {
        Seen { kind, from, to, area, still: 0.0, again: false }
    }

    #[test]
    fn a_film_that_holds_still_between_moves_is_one_line() {
        let film = [5.0, 50.0, 40.0, 30.0];
        let mut all: Vec<Seen> = (0..5).map(|i| one(Kind::Local, 10.0 + 5.0 * i as f64, 13.5 + 5.0 * i as f64, film)).collect();
        all.push(one(Kind::Local, 16.0, 16.2, [60.0, 20.0, 20.0, 10.0]));
        all.push(one(Kind::Local, 21.0, 21.2, [10.0, 55.0, 10.0, 8.0]));
        all.sort_by(|a, b| a.from.total_cmp(&b.from));
        let out = joined(all);
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out[0].again && out[0].from == 10.0 && out[0].to == 33.5 && out[0].area == film);
        assert!(!out[1].again && out[1].area[0] == 60.0);
        let told = tell(&Watched { seen: out, long: 40.0 }, &[]);
        assert!(told.contains("changes again and again: probably a film or an animation"), "{told}");
    }

    #[test]
    fn a_page_change_breaks_the_line_and_clicks_in_one_place_are_no_film() {
        let film = [5.0, 50.0, 40.0, 30.0];
        let mut all: Vec<Seen> = (0..6).map(|i| one(Kind::Local, 2.0 + 2.0 * i as f64, 3.5 + 2.0 * i as f64, film)).collect();
        all.push(one(Kind::Big, 7.8, 7.9, [0.0, 0.0, 100.0, 100.0]));
        all.sort_by(|a, b| a.from.total_cmp(&b.from));
        let out = joined(all);
        assert_eq!(out.iter().map(|s| (s.kind, s.again)).collect::<Vec<_>>(), [(Kind::Moving, true), (Kind::Big, false), (Kind::Moving, true)], "{out:?}");
        let clicks: Vec<Seen> = (0..6).map(|i| one(Kind::Local, 2.0 * i as f64, 2.0 * i as f64 + 0.2, film)).collect();
        assert_eq!(joined(clicks).len(), 6);
    }
}
