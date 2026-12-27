use std::sync::{Mutex, PoisonError, atomic::{AtomicUsize, Ordering}};

const LEAST: usize = 12;
pub const BLOCK: usize = 64;
const REACH: usize = LEAST / 4;
const BRIGHT: u16 = 110 << 8;
const CLEAR: u128 = 0x80000000_80000000_80000000_80000000;
const ONES: u128 = 0x7f7f7f7f_7f7f7f7f_7f7f7f7f_7f7f7f7f;
pub const STEPS: [[i32; 2]; 2] = [[32, 160], [224, 96]];

#[derive(Default)]
pub struct Slopes {
    off: Vec<i8>,
    long: Vec<u8>,
    rows: Vec<bool>,
    spots: Vec<bool>,
    wide: usize,
    open: Vec<u128>,
    same: Vec<bool>,
    since: Vec<[u16; 16]>,
    deep: Vec<u8>,
    dim: Vec<bool>,
    dark: Vec<bool>,
    near: Vec<bool>,
    runs: Vec<(usize, i8, usize)>,
    parts: Vec<Vec<i8>>,
    solid: bool,
    line: usize,
    any: bool,
}

static ROOMS: Mutex<Vec<Slopes>> = Mutex::new(vec![]);
pub static IDLE: AtomicUsize = AtomicUsize::new(usize::MAX);

fn back(room: Slopes) {
    let gone = {
        let mut all = ROOMS.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(room);
        let most = IDLE.load(Ordering::Relaxed).min(all.len());
        all.split_off(most)
    };
    drop(gone);
}

fn part(i: usize, n: usize) -> i8 {
    ((2 * i as i32 + 1) * 128 / n as i32 - 128).clamp(-127, 127) as i8
}

fn long(n: usize) -> u8 {
    ((n as f32).log2() * 16.0) as u8
}

fn word(px: &[u8]) -> u128 {
    px.first_chunk::<16>().map_or_else(
        || {
            let mut b = [0; 16];
            b[..px.len()].copy_from_slice(px);
            u128::from_le_bytes(b)
        },
        |b| u128::from_le_bytes(*b),
    )
}

fn still(v: u128) -> u128 {
    !((v & ONES) + ONES | v) & !ONES
}

fn calm(diff: u128) -> u32 {
    let two = diff as u64 | (diff >> 64) as u64;
    still((two as u32 | (two >> 32) as u32) as u128) as u32
}

fn bright(p: &[u8]) -> bool {
    54 * p[0] as u16 + 183 * p[1] as u16 + 19 * p[2] as u16 >= BRIGHT
}

fn clear(row: &[u8]) -> bool {
    row.as_chunks::<4>().0.iter().fold(u32::MAX, |a, p| a & u32::from_le_bytes(*p)) >> 24 == 255
}

fn alike(a: &[u8], b: &[u8]) -> bool {
    let ((a, c), (b, d)) = (a.as_chunks::<256>(), b.as_chunks::<256>());
    c == d && a.iter().zip(b).all(|(a, b)| a.iter().zip(b).fold(0, |o, (a, b)| o | (a ^ b)) == 0)
}

fn turn(a: u8, b: u8) -> i8 {
    match b as i16 - a as i16 {
        1 => 1,
        -1 => -1,
        _ => 0,
    }
}

impl Slopes {
    pub fn row(&self, y: usize) -> Option<&[i8]> {
        (self.any && self.rows[y]).then(|| &self.off[y * self.line..(y + 1) * self.line])
    }

    pub fn spots(&self, y: usize) -> &[bool] {
        &self.spots[y * self.wide..(y + 1) * self.wide]
    }

    fn find(&mut self, px: &[u8], w: usize) {
        if self.any {
            for y in (0..self.rows.len()).filter(|y| self.rows[*y]) {
                for k in (0..self.wide).filter(|k| self.spots[y * self.wide + k]) {
                    let to = y * self.line + k * BLOCK..y * self.line + ((k + 1) * BLOCK).min(self.line);
                    self.off[to.clone()].fill(0);
                    self.long[to].fill(0);
                }
                self.spots[y * self.wide..(y + 1) * self.wide].fill(false);
            }
        }
        self.rows.fill(false);
        self.line = w * 4;
        self.wide = self.line.div_ceil(BLOCK);
        self.any = false;
        self.shade(px);
        if self.dark.contains(&true) {
            self.across(px);
            self.down(px);
        }
        self.darken(px);
    }

    fn lay(&mut self, px: &[u8], at: usize, step: usize, way: i8, n: usize, second: bool) {
        let light = |i: usize| bright(&px[(at + i * step) & !3..]);
        if light(0) && light(n / 2) && light(n - 1) {
            if (0..n).all(light) {
                return;
            }
        }
        if !self.any {
            self.any = true;
            if self.off.len() != px.len() || self.rows.len() != px.len() / self.line {
                (self.off, self.long) = (vec![], vec![]);
                (self.off, self.long) = (vec![0; px.len()], vec![0; px.len()]);
                self.rows = vec![false; px.len() / self.line];
                self.spots = vec![false; self.rows.len() * self.wide];
            }
        }
        let far = long(n);
        if self.parts.len() <= n {
            self.parts.resize(n + 1, vec![]);
        }
        if self.parts[n].is_empty() {
            self.parts[n] = (0..n).map(|i| part(i, n)).collect();
        }
        let to = at..at + (n - 1) * step + 1;
        let cells = self.off[to.clone()].iter_mut().step_by(step).zip(self.long[to].iter_mut().step_by(step)).zip(&self.parts[n]);
        if second {
            let spots = self.spots[at / self.line * self.wide + at % self.line / BLOCK..].iter_mut().step_by(self.wide);
            for ((((off, long), part), row), spot) in cells.zip(&mut self.rows[at / self.line..]).zip(spots) {
                if *long == 0 || far < *long {
                    (*off, *row, *spot) = (way * part, true, true);
                }
            }
        } else {
            let (y, x) = (at / self.line, at % self.line);
            self.rows[y] = true;
            self.spots[y * self.wide + x / BLOCK..=y * self.wide + (x + (n - 1) * 4) / BLOCK].fill(true);
            for ((off, long), part) in cells {
                (*off, *long) = (way * part, far);
            }
        }
    }

    fn shade(&mut self, px: &[u8]) {
        let (line, cells) = (self.line, self.line.div_ceil(16));
        self.same.clear();
        self.solid = true;
        self.dim.clear();
        self.dim.resize(cells, false);
        self.dark.clear();
        self.dark.resize(px.len().div_ceil(line * 4) * cells, false);
        for (y, row) in px.chunks_exact(line).enumerate() {
            let same = y > 0 && alike(row, &px[(y - 1) * line..y * line]);
            self.same.push(same);
            if !same {
                self.deep.resize(cells * 4, 0);
                self.deep.iter_mut().zip(row.as_chunks::<4>().0).for_each(|(d, p)| *d = !bright(p) as u8);
                self.dim.iter_mut().zip(self.deep.as_chunks::<4>().0).for_each(|(a, d)| *a = u32::from_ne_bytes(*d) != 0);
                self.solid &= clear(row);
            }
            let band = y / 4 * cells;
            self.dark[band..band + cells].iter_mut().zip(&self.dim).for_each(|(a, d)| *a |= d);
        }
    }

    fn darken(&mut self, px: &[u8]) {
        if !self.any {
            return;
        }
        for y in (0..self.rows.len()).filter(|y| self.rows[*y]) {
            for k in (0..self.wide).filter(|k| self.spots[y * self.wide + k]) {
                let to = y * self.line + k * BLOCK..y * self.line + ((k + 1) * BLOCK).min(self.line);
                for (p, d) in px[to.clone()].as_chunks::<4>().0.iter().zip(self.off[to].as_chunks_mut::<4>().0) {
                    *d = if bright(p) { [0; 4] } else { *d };
                }
            }
        }
    }

    fn across(&mut self, px: &[u8]) {
        let (line, cells) = (self.line, self.line.div_ceil(16));
        let (mut runs, mut near) = (std::mem::take(&mut self.runs), std::mem::take(&mut self.near));
        runs.clear();
        for (b, band) in px.chunks(line * 4).enumerate() {
            let dark = &self.dark[b * cells..(b + 1) * cells];
            if !dark.contains(&true) {
                runs.clear();
                continue;
            }
            near.clear();
            near.extend_from_slice(dark);
            for far in 1..=REACH.min(cells - 1) {
                near[far..].iter_mut().zip(dark).for_each(|(a, d)| *a |= d);
                near.iter_mut().zip(&dark[far..]).for_each(|(a, d)| *a |= d);
            }
            for (k, row) in band.chunks_exact(line).enumerate() {
                let y = b * 4 + k;
                if !self.same[y] {
                    runs.clear();
                    search(row, &near, self.solid, &mut runs);
                }
                for (from, way, n) in &runs {
                    self.lay(px, y * line + from, 4, *way, *n, false);
                }
            }
        }
        (self.runs, self.near) = (runs, near);
    }

    fn down(&mut self, px: &[u8]) {
        let (line, tall, cells) = (self.line, px.len() / self.line, self.line.div_ceil(16));
        let bands = tall.div_ceil(4);
        let (mut open, mut near) = (std::mem::take(&mut self.open), std::mem::take(&mut self.near));
        open.clear();
        open.resize(cells, 0);
        let mut since = std::mem::take(&mut self.since);
        since.resize(cells, [0; 16]);
        near.clear();
        near.resize(cells * 2, false);
        let skip = if self.solid { CLEAR } else { 0 };
        let mut whole = false;
        for b in 0..bands {
            let y = b * 4;
            let (before, now) = near.split_at_mut(cells);
            before.copy_from_slice(now);
            now.fill(false);
            for dark in self.dark[b.saturating_sub(REACH) * cells..(b + REACH + 1).min(bands) * cells].chunks_exact(cells) {
                now.iter_mut().zip(dark).for_each(|(a, d)| *a |= d);
            }
            let calm = self.same[y..(y + 4).min(tall)].iter().enumerate().all(|(k, s)| *s || y + k == 0);
            if calm && whole && before == now {
                continue;
            }
            whole = calm;
            let rows: [&[u8]; 5] = std::array::from_fn(|k| {
                let r = (y + k).saturating_sub(1).min(tall - 1);
                &px[r * line..(r + 1) * line]
            });
            for (n, ((open, near), since)) in open.iter_mut().zip(now).zip(&mut since).enumerate() {
                if *open == 0 && (!*near || b & 1 != 0 && !calm) {
                    continue;
                }
                let (x, end) = (n * 16, (n * 16 + 16).min(line));
                let v: [u128; 5] = rows.map(|r| word(&r[x..end]));
                let quiet = still((v[0] ^ v[1]) | (v[1] ^ v[2]) | (v[2] ^ v[3]) | (v[3] ^ v[4])) & !skip;
                let mut ended = *open & !quiet;
                let fresh = quiet & !*open;
                *open = quiet;
                if fresh != 0 {
                    since.iter_mut().zip(fresh.to_le_bytes()).for_each(|(s, f)| *s = if f != 0 { b as u16 } else { *s });
                }
                if ended != 0 {
                    let one = (b as u16).wrapping_sub(1);
                    let bits: [u8; 16] = std::array::from_fn(|c| if since[c] == one { 0x80 } else { 0 });
                    let short = u128::from_le_bytes(bits) & ended;
                    if short != 0 {
                        ended &= !short | if b < 3 { 0 } else {
                            let v: [u128; 5] = std::array::from_fn(|k| {
                                let r = (y + k - 9) * line;
                                word(&px[r + x..r + end])
                            });
                            still((v[0] ^ v[1]) | (v[1] ^ v[2]) | (v[2] ^ v[3]) | (v[3] ^ v[4]))
                        };
                    }
                }
                while ended != 0 {
                    let c = ended.trailing_zeros() as usize / 8;
                    let k = x + c;
                    ended &= ended - 1;
                    if k < line {
                        if let Some((from, way, n)) = run(px, y * line + k, since[c] as usize * 4 * line + k, line) {
                            self.lay(px, from, line, way, n, true);
                        }
                    }
                }
            }
        }
        (self.open, self.near, self.since) = (open, near, since);
    }
}

fn run(px: &[u8], mut at: usize, mut from: usize, step: usize) -> Option<(usize, i8, usize)> {
    while px[at] == px[at - step] {
        at += step;
    }
    let way = turn(px[at - step], px[at]);
    if way == 0 {
        return None;
    }
    while from >= step && px[from] == px[from - step] {
        from -= step;
    }
    let n = (at - from) / step;
    (from >= step && n >= LEAST && turn(px[from - step], px[from]) == way).then_some((from, way, n))
}

fn search(row: &[u8], near: &[bool], solid: bool, runs: &mut Vec<(usize, i8, usize)>) {
    let (line, skip) = (row.len(), if solid { CLEAR as u32 } else { 0 });
    let all = 0x8080_8080 & !skip;
    let (mut open, mut x, mut since) = (0u32, 0, [0; 4]);
    while x < line {
        if open == 0 && (x & 16 != 0 || !near[x / 16]) {
            x += 16;
            continue;
        }
        if open == all && x + 64 <= line && row[x..x + 64] == row[x - 4..x + 60] {
            x += 64;
            continue;
        }
        let end = (x + 16).min(line);
        let now = word(&row[x..end]);
        let mut diff = now ^ if x == 0 { now << 32 | (now & 0xffff_ffff) } else { word(&row[x - 4..end - 4]) };
        if end - x < 16 {
            diff &= (1 << ((end - x) * 8)) - 1;
        }
        let quiet = calm(diff) & !skip;
        let mut ended = open & !quiet;
        let fresh = quiet & !open;
        open = quiet;
        if fresh != 0 {
            since.iter_mut().enumerate().filter(|(c, _)| fresh >> (c * 8) & 0x80 != 0).for_each(|(_, s)| *s = x);
        }
        if ended != 0 {
            let short = since.iter().enumerate().fold(0u32, |a, (c, s)| a | ((s + 16 == x) as u32) << (c * 8 + 7)) & ended;
            if short != 0 {
                ended &= !short | if x < 36 { 0 } else { calm(word(&row[x - 32..x - 16]) ^ word(&row[x - 36..x - 20])) };
            }
        }
        while ended != 0 {
            let c = ended.trailing_zeros() as usize / 8;
            ended &= ended - 1;
            runs.extend(run(row, x + c, since[c] + c, 4));
        }
        x += 16;
    }
}

pub fn slopes<T>(px: &[u8], w: usize, then: impl FnOnce(&Slopes) -> T) -> T {
    let mut room = ROOMS.lock().unwrap_or_else(PoisonError::into_inner).pop().unwrap_or_default();
    room.find(px, w);
    let out = then(&room);
    back(room);
    out
}

fn dither(px: &mut [u8], w: usize, slopes: &Slopes) {
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        let Some(off) = slopes.row(y) else { continue };
        let step = STEPS[y & 1];
        for (x, (p, d)) in row.as_chunks_mut::<4>().0.iter_mut().zip(off.as_chunks::<4>().0).enumerate() {
            if *d != [0; 4] {
                (0..4).for_each(|c| p[c] = ((p[c] as i32 * 256 + d[c] as i32 + step[x & 1]) >> 8).clamp(0, 255) as u8);
            }
        }
    }
}

pub fn even(px: &mut [u8], w: usize) {
    let mut room = ROOMS.lock().unwrap_or_else(PoisonError::into_inner).pop().unwrap_or_default();
    room.find(px, w);
    dither(px, w, &room);
    back(room);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(f: impl Fn(usize, usize) -> [u8; 4], w: usize, h: usize) -> Vec<u8> {
        (0..w * h).flat_map(|i| f(i % w, i / w)).collect()
    }

    #[test]
    fn no_more_idle_rooms_stay_than_asked() {
        let px = vec![40u8; 64 * 48 * 4];
        IDLE.store(1, Ordering::Relaxed);
        slopes(&px, 64, |_| slopes(&px, 64, |_| slopes(&px, 64, |_| ())));
        let left = ROOMS.lock().unwrap().len();
        IDLE.store(usize::MAX, Ordering::Relaxed);
        assert!(left <= 1, "{left} stay");
    }

    #[test]
    fn a_soft_slope_has_no_steps_and_moves_by_one_at_most() {
        let (w, h) = (256, 64);
        let true_one = |x: usize| 10.0 + x as f64 / 32.0;
        for turned in [false, true] {
            let (w, h) = if turned { (h, w) } else { (w, h) };
            let old = wide(|x, y| [true_one(if turned { y } else { x }).round() as u8, 8, 8, 255], w, h);
            let mut new = old.clone();
            even(&mut new, w);
            assert!(old.iter().zip(&new).all(|(a, b)| a.abs_diff(*b) <= 1));
            let miss = |px: &[u8]| {
                let mut worst = 0.0f64;
                for k in (24..216).step_by(4) {
                    let mean = (0..64).map(|i| { let (a, b) = (k + i % 4, 16 + i / 4); px[if turned { a * w + b } else { b * w + a } * 4] as f64 }).sum::<f64>() / 64.0;
                    worst = worst.max((mean - true_one(k) - 1.5 / 32.0).abs());
                }
                worst
            };
            assert!(miss(&old) > 0.4 && miss(&new) < 0.2, "{} {}", miss(&old), miss(&new));
        }
    }

    fn plainly(px: &[u8], w: usize) -> Vec<i8> {
        let (line, h) = (w * 4, px.len() / w / 4);
        let (mut out, mut kept) = (vec![0i8; px.len()], vec![0u8; px.len()]);
        for (step, many, starts) in [(4, w, (0..h).flat_map(|y| (0..4).map(move |c| y * line + c)).collect::<Vec<_>>()), (line, h, (0..line).collect())] {
            for at in starts {
                let (mut from, mut way) = (0, 0i8);
                for i in 1..many {
                    let (a, b) = (px[at + (i - 1) * step], px[at + i * step]);
                    if a == b {
                        continue;
                    }
                    let (now, n) = (turn(a, b), i - from);
                    if now != 0 && now == way && n >= LEAST {
                        for j in 0..n {
                            let at = at + (from + j) * step;
                            if step == 4 || kept[at] == 0 || long(n) < kept[at] {
                                out[at] = now * part(j, n);
                                kept[at] = long(n);
                            }
                        }
                    }
                    (from, way) = (i, now);
                }
            }
        }
        out.iter().enumerate().map(|(i, v)| if bright(&px[i & !3..]) { 0 } else { *v }).collect()
    }

    #[test]
    fn the_quick_search_finds_what_a_plain_one_finds() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as usize % n
        };
        let mut found = 0;
        for n in 0..1500 {
            let (w, h) = (1 + dice(150), 1 + dice(90));
            let (base, kind) = ([dice(160), dice(160), dice(160), if dice(3) == 0 { dice(250) } else { 255 }], n % 6);
            let (k, m, off, edge, spots) = (4 + dice(40), 4 + dice(40), dice(32), dice(w), dice(60));
            let px: Vec<u8> = (0..w * h * 4).map(|i| {
                let (x, y, c) = (i / 4 % w, i / 4 / w, i % 4);
                let v = base[c] + match kind {
                    0 => (x + off) / k,
                    1 => (y + off) / m,
                    2 => (x + y * 2 + off) / k,
                    3 => x / k + y / m,
                    4 => (y / m) * (c % 2) + dice(20) / 19,
                    _ => if x > edge { (x + off) / k } else { c },
                };
                if dice(2000) < spots { dice(256) as u8 } else { v.min(255) as u8 }
            }).collect();
            let want = plainly(&px, w);
            slopes(&px, w, |got| for (y, want) in want.chunks_exact(w * 4).enumerate() {
                assert!(got.row(y).map_or(want.iter().all(|v| *v == 0), |row| row == want), "{n}: {w} x {h}, row {y}");
            });
            found += want.iter().any(|v| *v != 0) as usize;
        }
        assert!(found > 500, "{found}");
    }

    #[test]
    fn only_wide_steps_in_the_dark_are_touched() {
        let same = |f: &dyn Fn(usize) -> u8| {
            let old = wide(|x, _| [f(x), f(x), f(x), 255], 256, 16);
            let mut new = old.clone();
            even(&mut new, 256);
            old == new
        };
        assert!(!same(&|x| 20 + (x / 16) as u8) && same(&|x| 150 + (x / 16) as u8) && same(&|x| 20 + (x / 6) as u8));
    }

    #[test]
    fn plain_areas_edges_and_letters_stay() {
        let (w, h) = (64, 64);
        for f in [|x: usize, y: usize| [[20, 21, 20][x / 22], [9, 200][y / 32], 7, 255], |x: usize, y: usize| [(x * 37 + y * 11) as u8, (x / 2) as u8, 50, 255]] {
            let old = wide(f, w, h);
            let mut new = old.clone();
            even(&mut new, w);
            assert!(old == new);
        }
    }
}
