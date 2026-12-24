use std::cell::RefCell;

const LEAST: usize = 12;
const BRIGHT: i32 = 110 << 8;
pub const STEPS: [[i32; 2]; 2] = [[32, 160], [224, 96]];

#[derive(Default)]
struct Room {
    long: Vec<u8>,
    from: Vec<u32>,
    way: Vec<i8>,
}

thread_local! {
    static ROOM: RefCell<Room> = RefCell::default();
}

fn part(way: i8, i: usize, n: usize) -> i8 {
    (way as i32 * ((2 * i as i32 + 1) * 128 / n as i32 - 128)).clamp(-127, 127) as i8
}

fn long(n: usize) -> u8 {
    ((n as f32).log2() * 16.0) as u8
}

fn word(px: &[u8], at: usize) -> u128 {
    px[at..].first_chunk::<16>().map_or(0, |b| u128::from_le_bytes(*b))
}

fn turn(a: u8, b: u8) -> i8 {
    match b as i16 - a as i16 {
        1 => 1,
        -1 => -1,
        _ => 0,
    }
}

pub fn slopes(px: &[u8], w: usize, out: &mut Vec<i8>) {
    let line = w * 4;
    out.clear();
    out.resize(px.len(), 0);
    ROOM.with_borrow_mut(|room| {
        room.long.clear();
        room.long.resize(px.len(), 0);
        for ((row, out), kept) in px.chunks_exact(line).zip(out.chunks_exact_mut(line)).zip(room.long.chunks_exact_mut(line)) {
            across(row, out, kept);
        }
        down(px, line, out, room);
    });
    for (p, d) in px.as_chunks::<4>().0.iter().zip(out.as_chunks_mut::<4>().0) {
        if *d != [0; 4] && 54 * p[0] as i32 + 183 * p[1] as i32 + 19 * p[2] as i32 >= BRIGHT {
            *d = [0; 4];
        }
    }
}

fn across(row: &[u8], out: &mut [i8], kept: &mut [u8]) {
    let (mut from, mut way) = ([0usize; 4], [0i8; 4]);
    let mut x = 4;
    while x < row.len() {
        if x + 16 <= row.len() && word(row, x) == word(row, x - 4) {
            x += 16;
            continue;
        }
        for c in 0..4 {
            let (a, b) = (row[x + c - 4], row[x + c]);
            if a == b {
                continue;
            }
            let (now, n) = (turn(a, b), x / 4 - from[c]);
            if now != 0 && now == way[c] && n >= LEAST {
                let k = long(n);
                for i in 0..n {
                    let at = (from[c] + i) * 4 + c;
                    out[at] = part(now, i, n);
                    kept[at] = k;
                }
            }
            (from[c], way[c]) = (x / 4, now);
        }
        x += 4;
    }
}

fn down(px: &[u8], line: usize, out: &mut [i8], room: &mut Room) {
    let Room { long: kept, from, way } = room;
    from.clear();
    from.resize(line, 0);
    way.clear();
    way.resize(line, 0);
    for y in 1..px.len() / line {
        let (old, new) = (&px[(y - 1) * line..y * line], &px[y * line..(y + 1) * line]);
        let mut x = 0;
        while x < line {
            if x + 16 <= line && word(old, x) == word(new, x) {
                x += 16;
                continue;
            }
            for k in x..x + 4 {
                if old[k] == new[k] {
                    continue;
                }
                let (now, n) = (turn(old[k], new[k]), y - from[k] as usize);
                if now != 0 && now == way[k] && n >= LEAST {
                    let far = long(n);
                    for i in 0..n {
                        let at = (from[k] as usize + i) * line + k;
                        if kept[at] == 0 || far < kept[at] {
                            out[at] = part(now, i, n);
                        }
                    }
                }
                (from[k], way[k]) = (y as u32, now);
            }
            x += 4;
        }
    }
}

pub fn dither(px: &mut [u8], w: usize, slopes: &[i8]) {
    for (y, (row, off)) in px.chunks_exact_mut(w * 4).zip(slopes.chunks_exact(w * 4)).enumerate() {
        let step = STEPS[y & 1];
        for (x, (p, d)) in row.as_chunks_mut::<4>().0.iter_mut().zip(off.as_chunks::<4>().0).enumerate() {
            if *d != [0; 4] {
                (0..4).for_each(|c| p[c] = ((p[c] as i32 * 256 + d[c] as i32 + step[x & 1]) >> 8).clamp(0, 255) as u8);
            }
        }
    }
}

pub fn even(px: &mut [u8], w: usize) {
    let mut off = vec![];
    slopes(px, w, &mut off);
    dither(px, w, &off);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(f: impl Fn(usize, usize) -> [u8; 4], w: usize, h: usize) -> Vec<u8> {
        (0..w * h).flat_map(|i| f(i % w, i / w)).collect()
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
