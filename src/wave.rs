use crate::sound::RATE;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const TAPS: usize = 48;

pub fn read(path: &Path, most: f64) -> Option<Vec<[f32; 2]>> {
    let mut f = File::open(path).ok()?;
    let whole = f.metadata().ok()?.len();
    let mut head = [0u8; 12];
    f.read_exact(&mut head).ok()?;
    if &head[..4] != b"RIFF" || &head[8..] != b"WAVE" {
        return None;
    }
    let mut form: Option<(u16, usize, u32, usize)> = None;
    let mut at = 12u64;
    loop {
        let mut h = [0u8; 8];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut h).ok()?;
        let size = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
        if &h[..4] == b"fmt " {
            let mut b = vec![0u8; size.min(40) as usize];
            f.read_exact(&mut b).ok()?;
            let two = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
            let kind = match two(0)? { 0xfffe => two(24)?, k => k };
            form = Some((kind, two(2)? as usize, u32::from_le_bytes(b.get(4..8)?.try_into().ok()?), two(14)? as usize));
        } else if &h[..4] == b"data" {
            let (kind, sides, rate, bits) = form?;
            if !matches!((kind, bits), (1, 8 | 16 | 24 | 32) | (3, 32 | 64)) || !(1..=2).contains(&sides) || !(4000..=384000).contains(&rate) {
                return None;
            }
            let step = bits / 8 * sides;
            let there = if size == 0 || size >= 0xffff_ff00 { whole } else { size.min(whole.saturating_sub(at + 8)) };
            let want = ((most * rate as f64).ceil() as u64 * step as u64).min(there);
            let mut raw = vec![];
            f.take(want).read_to_end(&mut raw).ok()?;
            let one = |b: &[u8]| match (kind, bits) {
                (1, 8) => (b[0] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                (1, 24) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388608.0,
                (1, _) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
                (_, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                _ => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32,
            };
            let data: Vec<[f32; 2]> = raw.chunks_exact(step).map(|b| if sides == 2 { [one(b), one(&b[step / 2..])] } else { [one(b) * std::f32::consts::FRAC_1_SQRT_2; 2] }).map(|s| s.map(|v| if v.is_finite() { v } else { 0.0 })).collect();
            return (!data.is_empty()).then(|| turned(data, rate as usize));
        }
        at += 8 + size + size % 2;
    }
}

fn turned(data: Vec<[f32; 2]>, from: usize) -> Vec<[f32; 2]> {
    let to = RATE as usize;
    if from == to {
        return data;
    }
    let common = (1..=from.min(to)).rev().find(|d| from.is_multiple_of(*d) && to.is_multiple_of(*d)).unwrap_or(1);
    let (up, down) = (to / common, from / common);
    let cut = (to as f64 / from as f64).min(1.0) * 0.97;
    let half = ((TAPS / 2) as f64 / cut.min(1.0)).ceil() as isize;
    let phases = up.min(4096);
    let table: Vec<Vec<f32>> = (0..phases).map(|p| {
        let part = p as f64 / phases as f64;
        let row: Vec<f64> = (-half + 1..=half).map(|k| {
            let x = k as f64 - part;
            let sinc = if x.abs() < 1e-9 { cut } else { (std::f64::consts::PI * x * cut).sin() / (std::f64::consts::PI * x) };
            let w = std::f64::consts::PI * x / half as f64;
            sinc * if x.abs() >= half as f64 { 0.0 } else { 0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos() }
        }).collect();
        let sum: f64 = row.iter().sum();
        row.iter().map(|v| (v / sum) as f32).collect()
    }).collect();
    (0..data.len() * up / down).map(|i| {
        let at = i * down;
        let (mid, row) = ((at / up) as isize, &table[(at % up) * phases / up]);
        let first = mid - half + 1;
        let mut o = [0f32; 2];
        for (k, w) in row.iter().enumerate() {
            if let Some(s) = usize::try_from(first + k as isize).ok().and_then(|j| data.get(j)) {
                o[0] += s[0] * w;
                o[1] += s[1] * w;
            }
        }
        o
    }).collect()
}
