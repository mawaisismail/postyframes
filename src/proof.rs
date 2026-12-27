use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const CODE: u8 = 3;
const FAULT: &str = "FAULT";

pub fn told(error: &str) -> bool {
    error.starts_with(FAULT)
}

const MOST: usize = 32;
const LEAST: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Yuv420,
    Rgba,
    Yuva420,
    Yuva444Ten,
}

impl Form {
    pub fn kept(saved: &str) -> Form {
        match saved {
            "webm" => Form::Yuva420,
            "mov" => Form::Yuva444Ten,
            _ => Form::Yuv420,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Form::Yuv420 => "yuv420p",
            Form::Rgba => "rgba",
            Form::Yuva420 => "yuva420p",
            Form::Yuva444Ten => "yuva444p10le",
        }
    }

    fn bytes(self, w: usize, h: usize) -> usize {
        match self {
            Form::Yuv420 => w * h * 3 / 2,
            Form::Rgba => w * h * 4,
            Form::Yuva420 => w * h * 5 / 2,
            Form::Yuva444Ten => w * h * 8,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub planes: Vec<Vec<f32>>,
}

fn cut(all: usize, parts: usize, n: usize) -> usize {
    all * n / parts
}

fn fields<const STEP: usize>(px: &[u8], (w, h): (usize, usize), (cols, rows): (usize, usize), sum: impl Fn(&[u8]) -> u32) -> Vec<f32> {
    let mut out = Vec::with_capacity(cols * rows);
    let mut line = vec![0u32; cols];
    for r in 0..rows {
        line.fill(0);
        let (from, to) = (cut(h, rows, r), cut(h, rows, r + 1));
        for row in px[from * w * STEP..to * w * STEP].chunks_exact(w * STEP) {
            for (c, all) in line.iter_mut().enumerate() {
                *all += sum(&row[cut(w, cols, c) * STEP..cut(w, cols, c + 1) * STEP]);
            }
        }
        out.extend(line.iter().enumerate().map(|(c, all)| *all as f32 / ((to - from) * (cut(w, cols, c + 1) - cut(w, cols, c))) as f32));
    }
    out
}

fn plain(px: &[u8]) -> u32 {
    px.iter().map(|v| *v as u32).sum()
}

fn ten(px: &[u8]) -> u32 {
    px.as_chunks::<2>().0.iter().map(|v| u16::from_le_bytes(*v) as u32).sum()
}

pub fn note(px: &[u8], form: Form, w: usize, h: usize) -> Note {
    let grid = ((w / LEAST).clamp(1, MOST), (h / LEAST).clamp(1, MOST));
    let all = w * h;
    let planes = match form {
        Form::Yuv420 | Form::Yuva420 => {
            let half = (w / 2, h / 2);
            let mut out = vec![
                fields::<1>(&px[..all], (w, h), grid, plain),
                fields::<1>(&px[all..all * 5 / 4], half, grid, plain),
                fields::<1>(&px[all * 5 / 4..all * 3 / 2], half, grid, plain),
            ];
            if form == Form::Yuva420 {
                out.push(fields::<1>(&px[all * 3 / 2..], (w, h), grid, plain));
            }
            out
        }
        Form::Yuva444Ten => (0..4)
            .map(|k| {
                let full = if k == 3 { 255.0 / 1023.0 } else { 0.25 };
                let mut plane = fields::<2>(&px[all * 2 * k..all * 2 * (k + 1)], (w, h), grid, ten);
                plane.iter_mut().for_each(|v| *v *= full);
                plane
            })
            .collect(),
        Form::Rgba => {
            let one = |k: usize| fields::<4>(px, (w, h), grid, |row| row.as_chunks::<4>().0.iter().map(|p| p[k] as u32).sum());
            let (r, g, b, a) = (one(0), one(1), one(2), one(3));
            let mix = |more: f32, [i, j, k]: [f32; 3]| r.iter().zip(&g).zip(&b).map(|((r, g), b)| more + (i * r + j * g + k * b) / 65536.0).collect::<Vec<f32>>();
            vec![mix(16.0, [11966.0, 40254.0, 4064.0]), mix(128.0, [-6596.0, -22189.0, 28785.0]), mix(128.0, [28785.0, -26145.0, -2640.0]), a]
        }
    };
    Note { planes }
}

pub fn apart(a: &Note, b: &Note) -> [f32; 3] {
    let far = |k: usize| match (a.planes.get(k), b.planes.get(k)) {
        (Some(a), Some(b)) => a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max),
        _ => 0.0,
    };
    [far(0), far(1).max(far(2)), far(3)]
}

pub const FAR: [f32; 3] = [6.0, 6.0, 6.0];

#[derive(Default)]
pub struct Told {
    pub count: usize,
    pub far: [f32; 3],
    pub wrong: Option<usize>,
    pub packets: Vec<String>,
}

fn ffmpeg() -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-loglevel", "error"]).stdin(Stdio::null()).stderr(Stdio::piped()).stdout(Stdio::piped());
    c
}

fn strip(form: Form) -> &'static [&'static str] {
    if form == Form::Yuv420 { &["-bsf:v", "filter_units=remove_types=7|8"] } else { &[] }
}

struct Packet {
    stream: usize,
    shown: f64,
    lasts: f64,
    sum: String,
}

#[derive(Default)]
struct List {
    size: Option<(usize, usize)>,
    streams: usize,
    packets: Vec<Packet>,
}

fn list(text: &str) -> List {
    let mut out = List::default();
    let mut ticks: Vec<f64> = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("#tb ") {
            let unit = rest.split_once(": ").and_then(|(_, r)| r.split_once('/')).and_then(|(a, b)| Some(a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?));
            ticks.push(unit.unwrap_or(0.0));
        } else if let Some(rest) = line.strip_prefix("#dimensions 0: ") {
            out.size = rest.split_once('x').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
        } else if !line.starts_with('#') {
            let parts: Vec<&str> = line.splitn(6, ',').map(str::trim).collect();
            if let [stream, _, shown, lasts, size, sum] = parts[..]
                && let (Ok(stream), Ok(shown), Ok(lasts)) = (stream.parse::<usize>(), shown.parse::<f64>(), lasts.parse::<f64>())
            {
                let unit = ticks.get(stream).copied().unwrap_or(0.0);
                out.packets.push(Packet { stream, shown: shown * unit, lasts: lasts * unit, sum: format!("{size} {}", sum.replace(' ', "")) });
            }
        }
    }
    out.streams = ticks.len();
    out
}

pub fn read(piece: &Path, form: Form, (w, h): (usize, usize), notes: &[&Note]) -> Result<Told, String> {
    let coder: &[&str] = if form == Form::Yuva420 { &["-c:v", "libvpx-vp9"] } else { &[] };
    let mut run = ffmpeg()
        .args(["-threads", "1"])
        .args(coder)
        .arg("-i")
        .arg(piece)
        .args(["-map", "0:v", "-pix_fmt", form.name(), "-f", "rawvideo", "pipe:1", "-map", "0:v", "-c", "copy"])
        .args(strip(form))
        .args(["-f", "framemd5", "pipe:2"])
        .spawn()
        .map_err(|e| e.to_string())?;
    let (mut pipe, mut side) = (run.stdout.take().ok_or("ffmpeg did not start")?, run.stderr.take().ok_or("ffmpeg did not start")?);
    let side = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = side.read_to_string(&mut text);
        text
    });
    let mut px = vec![0; form.bytes(w, h)];
    let mut told = Told::default();
    while pipe.read_exact(&mut px).is_ok() {
        if let Some(n) = notes.get(told.count) {
            let far = apart(&note(&px, form, w, h), n);
            if told.wrong.is_none() && far.iter().zip(FAR).any(|(a, b)| *a > b) {
                told.wrong = Some(told.count);
            }
            told.far = std::array::from_fn(|k| told.far[k].max(far[k]));
        }
        told.count += 1;
    }
    let _ = run.wait();
    told.packets = list(&side.join().unwrap_or_default()).packets.into_iter().map(|p| p.sum).collect();
    Ok(told)
}

pub fn beside(piece: &Path) -> PathBuf {
    let mut name = piece.as_os_str().to_os_string();
    name.push(".sums");
    name.into()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sums {
    pub compared: bool,
    pub packets: Vec<String>,
}

pub fn keep(piece: &Path, sums: &Sums) -> Result<(), String> {
    let to = beside(piece);
    let half = piece.with_extension(format!("{}.part.sums", std::process::id()));
    let text = format!("{}\n{}\n", if sums.compared { "compared" } else { "read" }, sums.packets.join("\n"));
    fs::write(&half, text).and_then(|_| fs::rename(&half, &to)).map_err(|e| {
        let _ = fs::remove_file(&half);
        format!("can't write {}: {e}", to.display())
    })
}

pub fn known(piece: &Path) -> Option<Sums> {
    let text = fs::read_to_string(beside(piece)).ok()?;
    let mut lines = text.lines();
    let compared = match lines.next()? {
        "compared" => true,
        "read" => false,
        _ => return None,
    };
    Some(Sums { compared, packets: lines.filter(|l| !l.is_empty()).map(str::to_string).collect() })
}

pub fn forget(piece: &Path) {
    let _ = fs::remove_file(beside(piece));
}

fn packets(files: &[&Path], maps: &[&str], form: Form) -> Result<List, String> {
    let mut run = ffmpeg();
    files.iter().for_each(|f| _ = run.arg("-i").arg(f));
    maps.iter().for_each(|m| _ = run.args(["-map", m]));
    let made = run.args(["-c", "copy"]).args(strip(form)).args(["-f", "framemd5", "pipe:1"]).output().map_err(|e| e.to_string())?;
    if !made.status.success() {
        return Err(String::from_utf8_lossy(&made.stderr).lines().next().unwrap_or("ffmpeg could not read it").to_string());
    }
    Ok(list(&String::from_utf8_lossy(&made.stdout)))
}

pub fn harmed(piece: &Path, form: Form) -> bool {
    let Some(sums) = known(piece) else { return false };
    packets(&[piece], &["0:v"], form).map_or(true, |l| l.packets.into_iter().map(|p| p.sum).ne(sums.packets))
}

pub struct Film<'a> {
    pub form: Form,
    pub size: (usize, usize),
    pub fps: usize,
    pub frames: usize,
    pub packets: Option<Vec<String>>,
    pub sound: Option<&'a Path>,
    pub same_sound: bool,
}

#[derive(Debug, PartialEq)]
pub struct Fault {
    pub at: Option<f64>,
    pub what: String,
}

fn fault<T>(at: Option<f64>, what: impl Into<String>) -> Result<T, Fault> {
    Err(Fault { at, what: what.into() })
}

pub fn whole(file: &Path, film: &Film) -> Result<(), Fault> {
    let (mut files, mut maps) = (vec![file], vec!["0:v"]);
    if let Some(s) = film.sound {
        files.push(s);
        maps.extend(["0:a?", "1:a"]);
    }
    let list = packets(&files, &maps, film.form).or_else(|e| fault(None, format!("it can't be read: {e}")))?;
    judge(&list, film)
}

fn judge(list: &List, film: &Film) -> Result<(), Fault> {
    let long = film.frames as f64 / film.fps as f64;
    let of = |k: usize| list.packets.iter().filter(move |p| p.stream == k);
    if let Some((w, h)) = list.size
        && (w, h) != film.size
    {
        return fault(None, format!("its pictures are {w}x{h}, and the film is {}x{}", film.size.0, film.size.1));
    }
    let first = of(0).map(|p| p.shown).fold(f64::INFINITY, f64::min);
    let step = 1.0 / film.fps as f64;
    if let Some(want) = &film.packets {
        let near = |n: usize| (n / film.fps) as f64;
        if let Some(n) = of(0).zip(want).position(|(a, b)| a.sum != *b) {
            return fault(Some(near(n)), "the second that begins there is not the one the film drew");
        }
    }
    let count = of(0).count();
    if count < film.frames {
        return fault(Some(count as f64 * step), format!("the pictures end there, and the film is {long:.1} s long"));
    }
    if count > film.frames {
        return fault(Some(long), "the film ends there, and the video goes on");
    }
    let mut shown: Vec<f64> = of(0).map(|p| p.shown - first).collect();
    shown.sort_by(f64::total_cmp);
    if let Some(n) = shown.iter().enumerate().position(|(n, t)| (t - n as f64 * step).abs() > step * 0.5) {
        return fault(Some(n as f64 * step), "from there on the pictures come at the wrong time");
    }
    if film.sound.is_some() {
        if list.streams < 3 {
            return fault(None, "it has no sound, and the film has some");
        }
        let end = |k: usize| of(k).map(|p| p.shown + p.lasts).fold(0.0, f64::max);
        let (here, mixed) = (end(1), end(2));
        if film.same_sound
            && let Some(p) = of(1).zip(of(2)).find(|(a, b)| a.sum != b.sum)
        {
            return fault(Some(p.1.shown.max(0.0)), "the sound from there on is not the one that was mixed for the film");
        }
        if (here - mixed).abs() > 0.1 || film.same_sound && of(1).count() != of(2).count() {
            return fault(Some(here.min(mixed)), format!("the sound ends at {here:.1} s, and the film's sound at {mixed:.1} s"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_the_same_for_every_form_of_one_picture() {
        let (w, h) = (64, 48);
        let px: Vec<u8> = (0..w * h).flat_map(|i| if i % w < 32 { [200, 40, 90, 255] } else { [10, 180, 60, 255] }).collect();
        let (given, kept) = (note(&px, Form::Rgba, w, h), note(&crate::render::yuv(&px, w, h), Form::Yuv420, w, h));
        assert_eq!(kept.planes.len(), 3);
        let far = apart(&given, &kept);
        assert!(far.iter().all(|f| *f < 0.6), "{far:?}");
        let ten: Vec<u8> = [400u16, 512, 512, 1023].iter().flat_map(|v| std::iter::repeat_n(v.to_le_bytes(), w * h).flatten()).collect();
        let n = note(&ten, Form::Yuva444Ten, w, h);
        assert!([100.0, 128.0, 128.0, 255.0].iter().zip(&n.planes).all(|(a, p)| p.iter().all(|v| (v - a).abs() < 0.01)));
    }

    #[test]
    fn one_wrong_field_is_enough_and_colour_counts() {
        let (w, h) = (320, 320);
        let grey = vec![128u8; w * h * 3 / 2];
        let whole = note(&grey, Form::Yuv420, w, h);
        let mut light = grey.clone();
        (0..16).for_each(|y| light[(100 + y) * w + 60..(100 + y) * w + 76].fill(200));
        let mut tone = grey.clone();
        tone[w * h..w * h + 400].fill(150);
        assert_eq!(apart(&whole, &note(&grey, Form::Yuv420, w, h)), [0.0; 3]);
        assert!(apart(&whole, &note(&light, Form::Yuv420, w, h))[0] > FAR[0]);
        let far = apart(&whole, &note(&tone, Form::Yuv420, w, h));
        assert!(far[0] == 0.0 && far[1] > FAR[1], "{far:?}");
    }

    fn packed(sums: &[&str], step: f64) -> List {
        List { size: Some((320, 568)), streams: 1, packets: sums.iter().enumerate().map(|(n, s)| Packet { stream: 0, shown: n as f64 * step, lasts: step, sum: s.to_string() }).collect() }
    }

    #[test]
    fn a_finished_file_is_judged_by_its_film() {
        let want = ["a", "b", "c", "d", "e", "f"];
        let film = |packets: bool| Film { form: Form::Yuv420, size: (320, 568), fps: 2, frames: 6, packets: packets.then(|| want.map(str::to_string).to_vec()), sound: None, same_sound: true };
        let at = |sums: &[&str], step: f64, packets: bool| judge(&packed(sums, step), &film(packets)).err().map(|f| f.at);
        assert_eq!(at(&want, 0.5, true), None);
        assert_eq!(at(&["a", "b", "e", "f", "c", "d"], 0.5, true), Some(Some(1.0)));
        assert_eq!(at(&["a", "b", "c", "d", "e"], 0.5, true), Some(Some(2.5)));
        assert_eq!(at(&["a", "b", "c", "d", "e", "f", "g"], 0.5, true), Some(Some(3.0)));
        assert_eq!(at(&want, 0.4, true), Some(Some(1.5)));
        assert_eq!(at(&["1", "2", "3", "4", "5", "6"], 0.5, false), None);
        let mut small = packed(&want, 0.5);
        small.size = Some((160, 284));
        assert!(judge(&small, &film(true)).is_err());
    }
}
