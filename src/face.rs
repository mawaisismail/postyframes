use crate::memo;
use std::{
    path::Path,
    process::Command,
    sync::{Arc, LazyLock},
};
use vello_cpu::Pixmap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub at: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub sure: f64,
}

const DATA: &[u8] = include_bytes!("../assets/face.bin");
const SIDE: usize = 192;
const CELLS: usize = 48;
const WHOLE: f64 = 0.5;
const PART: f64 = 0.65;
const PACE: f64 = 4.0;

struct Step {
    kind: u8,
    a: usize,
    b: usize,
    out: usize,
    relu: bool,
    stride: usize,
    side: usize,
    wide: usize,
    deep: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

struct Net {
    steps: Vec<Step>,
    slots: usize,
    sure: usize,
    place: usize,
}

#[derive(Clone, Default)]
struct Map {
    wide: usize,
    deep: usize,
    v: Vec<f32>,
}

static NET: LazyLock<Option<Net>> = LazyLock::new(|| Net::read(DATA));

fn take<'a>(d: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, b) = d.split_at_checked(n)?;
    *d = b;
    Some(a)
}

impl Net {
    fn read(mut d: &[u8]) -> Option<Net> {
        if take(&mut d, 8)? != b"pfface1\0" {
            return None;
        }
        let head = take(&mut d, 5)?;
        let count = u16::from_le_bytes([head[0], head[1]]) as usize;
        let mut depth = vec![0usize; head[2] as usize];
        *depth.first_mut()? = 3;
        let mut steps = vec![];
        for s in take(&mut d, count * 11)?.chunks_exact(11) {
            let deep = u16::from_le_bytes([s[9], s[10]]) as usize;
            steps.push(Step { kind: s[0], a: s[1] as usize, b: s[2] as usize, out: s[3] as usize, relu: s[4] > 0, stride: s[5] as usize, side: s[6] as usize, wide: s[7] as usize, deep, weights: vec![], bias: vec![] });
        }
        for s in &mut steps {
            let before = *depth.get(s.a)?;
            *depth.get_mut(s.out)? = s.deep;
            if s.kind > 1 {
                continue;
            }
            let many = s.side * s.side * s.deep * if s.kind == 0 { before } else { 1 };
            let mut row = || Some(take(&mut d, s.deep * 4)?.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<f32>>());
            let scale = row()?;
            s.bias = row()?;
            s.weights = take(&mut d, many)?.chunks_exact(s.deep).flat_map(|r| r.iter().zip(&scale).map(|(w, k)| *w as i8 as f32 * k)).collect();
        }
        Some(Net { steps, slots: head[2] as usize, sure: head[3] as usize, place: head[4] as usize })
    }

    fn run(&self, input: Vec<f32>) -> (Vec<f32>, Vec<f32>) {
        let mut all = vec![Map::default(); self.slots];
        all[0] = Map { wide: SIDE, deep: 3, v: input };
        for s in &self.steps {
            let mut out = std::mem::take(&mut all[s.out]);
            (out.wide, out.deep) = (s.wide, s.deep);
            out.v.clear();
            out.v.resize(s.wide * s.wide * s.deep, 0.0);
            let a = &all[s.a];
            match s.kind {
                0 => s.mix(a, &mut out),
                1 => s.each(a, &mut out),
                2 => out.v.iter_mut().zip(a.v.iter().zip(&all[s.b].v)).for_each(|(o, (a, b))| *o = a + b),
                3 => pool(a, &mut out),
                4 => grow(a, &mut out),
                _ => out.v.chunks_exact_mut(s.deep).zip(a.v.chunks_exact(a.deep)).for_each(|(o, a)| o[..a.len()].copy_from_slice(a)),
            }
            if s.relu {
                out.v.iter_mut().for_each(|v| *v = v.max(0.0));
            }
            all[s.out] = out;
        }
        (std::mem::take(&mut all[self.sure].v), std::mem::take(&mut all[self.place].v))
    }
}

impl Step {
    fn reach(&self, a: &Map) -> usize {
        ((self.wide - 1) * self.stride + self.side).saturating_sub(a.wide) / 2
    }

    fn mix(&self, a: &Map, out: &mut Map) {
        let (n, before, pad) = (self.deep, a.deep, self.reach(a));
        for (i, o) in out.v.chunks_exact_mut(n).enumerate() {
            o.copy_from_slice(&self.bias);
            let (x, y) = (i % self.wide * self.stride, i / self.wide * self.stride);
            for k in 0..self.side * self.side {
                let (px, py) = (x + k % self.side, y + k / self.side);
                if px < pad || py < pad || px - pad >= a.wide || py - pad >= a.wide {
                    continue;
                }
                let at = ((py - pad) * a.wide + px - pad) * before;
                let weights = &self.weights[k * before * n..(k + 1) * before * n];
                for (v, w) in a.v[at..at + before].chunks(4).zip(weights.chunks(4 * n)) {
                    if let [a, b, c, d] = *v {
                        let (w0, rest) = w.split_at(n);
                        let (w1, rest) = rest.split_at(n);
                        let (w2, w3) = rest.split_at(n);
                        for ((((o, p), q), r), s) in o.iter_mut().zip(w0).zip(w1).zip(w2).zip(w3) {
                            *o += a * p + b * q + c * r + d * s;
                        }
                    } else {
                        v.iter().zip(w.chunks_exact(n)).for_each(|(v, w)| o.iter_mut().zip(w).for_each(|(o, w)| *o += v * w));
                    }
                }
            }
        }
    }

    fn each(&self, a: &Map, out: &mut Map) {
        let (n, pad) = (self.deep, self.reach(a));
        for (i, o) in out.v.chunks_exact_mut(n).enumerate() {
            o.copy_from_slice(&self.bias);
            let (x, y) = (i % self.wide * self.stride, i / self.wide * self.stride);
            for (k, w) in self.weights.chunks_exact(n).enumerate() {
                let (px, py) = (x + k % self.side, y + k / self.side);
                if px < pad || py < pad || px - pad >= a.wide || py - pad >= a.wide {
                    continue;
                }
                let at = ((py - pad) * a.wide + px - pad) * n;
                o.iter_mut().zip(&a.v[at..at + n]).zip(w).for_each(|((o, v), w)| *o += v * w);
            }
        }
    }
}

fn pool(a: &Map, out: &mut Map) {
    let n = a.deep;
    for (i, o) in out.v.chunks_exact_mut(n).enumerate() {
        let at = (i / out.wide * 2 * a.wide + i % out.wide * 2) * n;
        for (c, o) in o.iter_mut().enumerate() {
            *o = [at, at + n, at + a.wide * n, at + (a.wide + 1) * n].map(|k| a.v[k + c]).into_iter().fold(f32::MIN, f32::max);
        }
    }
}

fn grow(a: &Map, out: &mut Map) {
    let n = a.deep;
    let spot = |i: usize| {
        let v = ((i as f32 + 0.5) * a.wide as f32 / out.wide as f32 - 0.5).max(0.0);
        (v as usize, (v as usize + 1).min(a.wide - 1), v.fract())
    };
    for (i, o) in out.v.chunks_exact_mut(n).enumerate() {
        let ((x0, x1, fx), (y0, y1, fy)) = (spot(i % out.wide), spot(i / out.wide));
        for (x, y, k) in [(x0, y0, (1.0 - fx) * (1.0 - fy)), (x1, y0, fx * (1.0 - fy)), (x0, y1, (1.0 - fx) * fy), (x1, y1, fx * fy)] {
            let at = (y * a.wide + x) * n;
            o.iter_mut().zip(&a.v[at..at + n]).for_each(|(o, v)| *o += v * k);
        }
    }
}

struct Photo<'a> {
    w: usize,
    h: usize,
    step: usize,
    px: &'a [u8],
}

fn shares(from: usize, long: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let k = long as f64 / to as f64;
    (0..to).map(|i| {
        if k <= 1.0 {
            let v = ((i as f64 + 0.5) * k - 0.5).clamp(0.0, long as f64 - 1.0);
            return vec![(from + v as usize, 1.0 - v.fract() as f32), (from + (v as usize + 1).min(long - 1), v.fract() as f32)];
        }
        let (a, b) = (i as f64 * k, ((i + 1) as f64 * k).min(long as f64));
        (a as usize..(b.ceil() as usize).min(long)).map(|p| (from + p, ((b.min(p as f64 + 1.0) - a.max(p as f64)) / k) as f32)).collect()
    }).collect()
}

impl Photo<'_> {
    fn look(&self, net: &Net, (x, y, w, h): (usize, usize, usize, usize), least: f64) -> Vec<Face> {
        let k = SIDE as f64 / w.max(h) as f64;
        let (nw, nh) = (((w as f64 * k).round() as usize).clamp(1, SIDE), ((h as f64 * k).round() as usize).clamp(1, SIDE));
        let (ox, oy) = ((SIDE - nw) / 2, (SIDE - nh) / 2);
        let (across, down) = (shares(x, w, nw), shares(y, h, nh));
        let mut input = vec![-1.0f32; SIDE * SIDE * 3];
        for (j, rows) in down.iter().enumerate() {
            for (i, cols) in across.iter().enumerate() {
                let mut c = [0.0f32; 3];
                for (r, a) in rows {
                    for (p, b) in cols {
                        let at = (r * self.w + p) * self.step;
                        c.iter_mut().zip(&self.px[at..at + 3]).for_each(|(c, v)| *c += *v as f32 * a * b);
                    }
                }
                let at = ((oy + j) * SIDE + ox + i) * 3;
                input[at..at + 3].iter_mut().zip(c).for_each(|(o, c)| *o = c / 127.5 - 1.0);
            }
        }
        let (sure, place) = net.run(input);
        sure.iter().zip(place.chunks_exact(16)).enumerate().filter_map(|(i, (s, r))| {
            let sure = 1.0 / (1.0 + (-*s as f64).exp());
            let mid = |cell: usize, by: f32| (cell as f64 + 0.5) / CELLS as f64 * SIDE as f64 + by as f64;
            let (fw, fh) = (r[2] as f64 / k, r[3] as f64 / k);
            let left = x as f64 + (mid(i % CELLS, r[0]) - ox as f64) / k - fw / 2.0;
            let top = y as f64 + (mid(i / CELLS, r[1]) - oy as f64) / k - fh / 2.0;
            let (pw, ph) = (self.w as f64, self.h as f64);
            (sure >= least && fw > 0.0 && fh > 0.0).then_some(Face { at: 0.0, x: left / pw, y: top / ph, w: fw / pw, h: fh / ph, sure })
        }).collect()
    }

    fn faces(&self) -> Vec<Face> {
        let Some(net) = NET.as_ref().filter(|_| self.w > 1 && self.h > 1) else { return vec![] };
        let whole = best(self.look(net, (0, 0, self.w, self.h), WHOLE));
        let side = (self.w.min(self.h) as f64 * 0.6).round() as usize;
        if !whole.is_empty() || side < 100 {
            return whole;
        }
        let along = |long: usize| {
            let n = ((long as f64 / side as f64 * 1.3).ceil() as usize).max(2);
            (0..n).map(move |i| (long - side) * i / (n - 1))
        };
        best(along(self.h).flat_map(|y| along(self.w).map(move |x| (x, y))).flat_map(|(x, y)| self.look(net, (x, y, side, side), PART)).collect())
    }
}

fn alike(a: &Face, b: &Face) -> f64 {
    let (w, h) = ((a.x + a.w).min(b.x + b.w) - a.x.max(b.x), (a.y + a.h).min(b.y + b.h) - a.y.max(b.y));
    if w <= 0.0 || h <= 0.0 { 0.0 } else { w * h / (a.w * a.h + b.w * b.h - w * h) }
}

fn best(mut all: Vec<Face>) -> Vec<Face> {
    all.sort_by(|a, b| b.sure.total_cmp(&a.sure));
    let mut out: Vec<Face> = vec![];
    for f in all {
        if out.iter().all(|o| alike(o, &f) < 0.3) {
            out.push(f);
        }
    }
    out.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    out
}

pub fn within(p: &Pixmap) -> Vec<Face> {
    Photo { w: p.width() as usize, h: p.height() as usize, step: 4, px: p.data_as_u8_slice() }.faces()
}

fn number(d: &mut &[u8]) -> Option<f64> {
    Some(f64::from_le_bytes(take(d, 8)?.try_into().ok()?))
}

pub type Known = Vec<(f64, Vec<Face>)>;

pub fn unpack(mut d: &[u8]) -> Known {
    let mut out = vec![];
    while let (Some(at), Some(n)) = (number(&mut d), number(&mut d)) {
        let mut one = || Some(Face { at, x: number(&mut d)?, y: number(&mut d)?, w: number(&mut d)?, h: number(&mut d)?, sure: number(&mut d)? });
        out.push((at, (0..n as usize).map_while(|_| one()).collect()));
    }
    out
}

pub fn pack(all: &Known) -> Vec<u8> {
    all.iter().flat_map(|(at, f)| [*at, f.len() as f64].into_iter().chain(f.iter().flat_map(|f| [f.x, f.y, f.w, f.h, f.sure]))).flat_map(f64::to_le_bytes).collect()
}

fn stream(mut d: &[u8], from: f64) -> Vec<(f64, usize, usize, &[u8])> {
    let mut out = vec![];
    while d.starts_with(b"P6") {
        let mut words = d.splitn(4, |b| b.is_ascii_whitespace());
        let mut next = || words.next().and_then(|w| std::str::from_utf8(w).ok()).map(str::to_string);
        let (Some(_), Some(w), Some(h)) = (next(), next().and_then(|w| w.parse::<usize>().ok()), next().and_then(|h| h.parse::<usize>().ok())) else { break };
        let Some(rest) = words.next().and_then(|r| r.strip_prefix(b"255\n")).filter(|r| r.len() >= w * h * 3) else { break };
        let (px, after) = rest.split_at(w * h * 3);
        out.push((from + out.len() as f64 / PACE, w, h, px));
        d = after;
    }
    out
}

pub fn faces(file: &Path, from: f64, to: f64) -> Result<Vec<Face>, String> {
    use rayon::prelude::*;
    let meta = std::fs::metadata(file).map_err(|_| format!("the video \"{}\" was not found", file.display()))?;
    let age = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let key = (crate::film::hash(format!("faces|{}|{}|{age}", file.display(), meta.len()).as_bytes()), crate::film::hash(format!("{from:.3}|{to:.3}").as_bytes()));
    memo::beside(file.parent().unwrap_or(Path::new("")), || {
        if let Some(d) = memo::shelf(key) {
            return Ok(unpack(&d).into_iter().flat_map(|x| x.1).collect());
        }
        let shape = format!("fps={PACE}:round=down,scale='if(gt(iw*sar,ih),640,-2)':'if(gt(iw*sar,ih),trunc(640*ih/(iw*sar)/2)*2,640)':flags=area,setsar=1,format=rgb24");
        let o = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", crate::sound::MEDIA, "-ss", &from.max(0.0).to_string(), "-t", &(to - from).max(0.05).to_string(), "-i"]).arg(file).args(["-an", "-vf", &shape, "-f", "image2pipe", "-c:v", "ppm", "-"]).output().map_err(|_| "ffmpeg was not found")?;
        if !o.status.success() {
            return Err(format!("\"{}\" could not be looked at: {}", file.display(), String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("ffmpeg gave no reason")));
        }
        let all: Known = stream(&o.stdout, from.max(0.0)).into_par_iter().map(|(at, w, h, px)| (at, Photo { w, h, step: 3, px }.faces().into_iter().map(|f| Face { at, ..f }).collect())).collect();
        memo::shelve(key, || pack(&all));
        Ok(all.into_iter().flat_map(|x| x.1).collect())
    })
}

pub fn main(file: &Path, from: f64, to: f64) -> Option<Face> {
    let all = faces(file, from, to).ok()?;
    let mut first: Vec<Face> = vec![];
    for f in all {
        if first.last().is_none_or(|l| l.at != f.at) {
            first.push(f);
        }
    }
    let middle = |of: &dyn Fn(&Face) -> f64| {
        let mut v: Vec<f64> = first.iter().map(of).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let f = *first.first()?;
    Some(Face { x: middle(&|f| f.x), y: middle(&|f| f.y), w: middle(&|f| f.w), h: middle(&|f| f.h), ..f })
}

pub fn told(all: &[Face]) -> String {
    let mut out = String::new();
    let mut runs: Vec<(Face, f64)> = vec![];
    for f in all {
        match runs.iter_mut().find(|r| f.at - r.1 < 1.5 / PACE && f.at > r.1 && alike(&r.0, f) > 0.6) {
            Some(r) => r.1 = f.at,
            None => runs.push((*f, f.at)),
        }
    }
    for (f, to) in runs.iter().take(24) {
        out += &format!("  {:.2}–{:.2} s  x {:.0}–{:.0}%, y {:.0}–{:.0}% of the picture\n", f.at, to + 1.0 / PACE, f.x * 100.0, (f.x + f.w) * 100.0, f.y * 100.0, (f.y + f.h) * 100.0);
    }
    if runs.len() > 24 {
        out += &format!("  and {} more\n", runs.len() - 24);
    }
    if out.is_empty() { "Faces: none found. That is no proof that there is none\n".into() } else { format!("Faces (only where one is, never whose; a turned, bowed or far one can be missed):\n{out}") }
}

pub fn kept(key: u64, wanted: Vec<(usize, Box<dyn Fn() -> Arc<Pixmap> + Send + Sync + '_>)>) -> Vec<(usize, Vec<Face>)> {
    use rayon::prelude::*;
    let mark = (key, 0xface);
    let mut known = memo::shelf(mark).map(|d| unpack(&d)).unwrap_or_default();
    let new: Known = wanted.par_iter().filter(|w| known.iter().all(|k| k.0 != w.0 as f64)).map(|(i, p)| (*i as f64, within(&p()))).collect();
    if !new.is_empty() {
        known.extend(new);
        memo::shelve(mark, || pack(&known));
    }
    known.into_iter().map(|(i, f)| (i as usize, f)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weights_are_whole() {
        let net = Net::read(DATA).unwrap();
        assert!(net.steps.len() > 90);
        assert!(Net::read(&DATA[..DATA.len() - 1]).is_none());
        let (sure, place) = net.run(vec![-1.0; SIDE * SIDE * 3]);
        assert_eq!((sure.len(), place.len()), (CELLS * CELLS, CELLS * CELLS * 16));
        assert!(sure.iter().all(|s| s.is_finite() && *s < 0.0));
    }

    #[test]
    fn what_is_kept_comes_back() {
        let f = Face { at: 2.0, x: 0.1, y: 0.2, w: 0.3, h: 0.4, sure: 0.9 };
        let all = vec![(1.0, vec![]), (2.0, vec![f, f])];
        assert_eq!(unpack(&pack(&all)), all);
    }
}

#[cfg(test)]
mod bench {
    #[test]
    #[ignore]
    fn raw() {
        let dir = std::env::var("FACES").unwrap();
        let mut out = String::new();
        let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        all.sort();
        let start = std::time::Instant::now();
        for p in &all {
            let i = image::open(p).unwrap().to_rgb8();
            let faces = super::Photo { w: i.width() as usize, h: i.height() as usize, step: 3, px: i.as_raw() }.faces();
            out += &format!("{}\t{}\n", p.file_name().unwrap().to_string_lossy(), faces.iter().map(|f| format!("{:.5} {:.5} {:.5} {:.5} {:.4}", f.x, f.y, f.w, f.h, f.sure)).collect::<Vec<_>>().join("\t"));
        }
        println!("{} pictures {:?}", all.len(), start.elapsed());
        std::fs::write(std::env::var("FACES_OUT").unwrap(), out).unwrap();
    }
}
