use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Encoder {
    Processor,
    Auto,
    Chip,
}

impl Encoder {
    pub fn read(word: &str) -> Option<Encoder> {
        match word {
            "processor" => Some(Encoder::Processor),
            "auto" => Some(Encoder::Auto),
            "chip" => Some(Encoder::Chip),
            _ => None,
        }
    }
}

#[derive(Clone, Hash)]
pub struct Way {
    pub name: &'static str,
    before: Vec<String>,
    filter: &'static str,
    coding: Vec<String>,
    head: Vec<u8>,
}

const TRIAL: usize = 6;
const PATIENCE: Duration = Duration::from_secs(20);
const NEAR: f64 = 4.0;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

fn known(draft: bool) -> Vec<Way> {
    let way = |name, before: &[&str], filter, coding: &[&str]| Way { name, before: words(before), filter, coding: words(coding), head: vec![] };
    let pick = |fine: &'static str, fast: &'static str| if draft { fast } else { fine };
    let mut all = vec![];
    if cfg!(target_os = "macos") {
        all.push(way("h264_videotoolbox", &[], "", &["-q:v", pick("90", "65"), "-profile:v", "high", "-bf", "2"]));
        return all;
    }
    let level = pick("18", "22");
    all.push(way("h264_nvenc", &[], "", &["-preset", "p4", "-rc", "vbr", "-cq", level, "-b:v", "0", "-profile:v", "high", "-bf", "0"]));
    all.push(way("h264_qsv", &[], ",format=nv12", &["-global_quality", level, "-profile:v", "high", "-bf", "0"]));
    if cfg!(windows) {
        all.push(way("h264_amf", &[], "", &["-rc", "cqp", "-qp_i", level, "-qp_p", level, "-profile:v", "high", "-bf", "0"]));
    } else if let Some(node) = (128..136).map(|n| format!("/dev/dri/renderD{n}")).find(|p| Path::new(p).exists()) {
        all.push(way("h264_vaapi", &["-vaapi_device", &node], ",format=nv12,hwupload", &["-qp", level, "-profile:v", "high", "-bf", "0"]));
    }
    all
}

impl Way {
    pub fn command(&self, size: &str, rate: &str, out: &Path) -> Command {
        let mut c = Command::new("ffmpeg");
        c.args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(&self.before)
            .args(["-filter_threads", "1", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", size, "-r", rate, "-i", "-", "-vf"])
            .arg(format!("setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709{}", self.filter))
            .args(["-c:v", self.name])
            .args(&self.coding)
            .args(["-g", rate, "-video_track_timescale", "90000", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"])
            .arg(out)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        c
    }

    pub fn flaw(&self, file: &Path, frames: usize) -> Option<String> {
        match facts(file) {
            None => Some("it wrote a file that can't be read".into()),
            Some((_, n)) if n != frames => Some(format!("it wrote {n} of {frames} frames")),
            Some((head, _)) if head != self.head => Some("its pieces do not fit together".into()),
            _ => None,
        }
    }
}

pub fn said(errors: &str) -> String {
    let line = errors.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("it gave no reason");
    let line = if line.starts_with('[') { line.split_once("] ").map_or(line, |x| x.1) } else { line };
    line.trim_end_matches('.').chars().take(160).collect()
}

fn inside(data: &[u8], name: &[u8; 4]) -> Option<usize> {
    data.windows(4).position(|w| w == name)
}

fn facts(file: &Path) -> Option<(Vec<u8>, usize)> {
    let mut f = File::open(file).ok()?;
    let end = f.metadata().ok()?.len();
    let mut at = 0u64;
    while at + 16 <= end {
        let mut top = [0u8; 16];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut top).ok()?;
        let long = match u32::from_be_bytes(top[..4].try_into().ok()?) {
            0 => end - at,
            1 => u64::from_be_bytes(top[8..].try_into().ok()?),
            n => n as u64,
        };
        if long < 8 || long > end - at {
            return None;
        }
        if &top[4..8] == b"moov" {
            let mut data = vec![0; long as usize];
            f.seek(SeekFrom::Start(at)).ok()?;
            f.read_exact(&mut data).ok()?;
            let number = |i: usize| Some(u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?) as usize);
            let (head, count) = (inside(&data, b"avcC")?, inside(&data, b"stsz")?);
            return Some((data.get(head + 4..(head + number(head.checked_sub(4)?)?).checked_sub(4)?)?.to_vec(), number(count + 12)?));
        }
        at += long;
    }
    None
}

fn pattern(w: usize, h: usize, n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3 / 2);
    (0..h).for_each(|_| out.extend((0..w).map(|x| (40 + (x + n * 4) % w * 160 / w) as u8)));
    for (top, low) in [(90, 170), (170, 100)] {
        (0..h / 2).for_each(|y| out.extend(std::iter::repeat_n(if y < h / 4 { top } else { low }, w / 2)));
    }
    out
}

fn seen(file: &Path, w: usize, h: usize) -> Result<(), String> {
    let mut run = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(file)
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = run.stdout.take().ok_or("ffmpeg gave no picture")?;
    let mut px = vec![0; w * h * 3 / 2];
    let off = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / a.len().max(1) as f64;
    let same = (0..TRIAL).all(|n| {
        let want = pattern(w, h, n);
        pipe.read_exact(&mut px).is_ok() && [0..w * h, w * h..w * h * 5 / 4, w * h * 5 / 4..w * h * 3 / 2].into_iter().all(|r| off(&px[r.clone()], &want[r]) < NEAR)
    });
    drop(pipe);
    let _ = run.wait();
    if same { Ok(()) } else { Err("its pictures do not look like what it was given".into()) }
}

fn attempt(way: &Way, (w, h, fps): (usize, usize, u32), file: &Path) -> Result<Vec<u8>, String> {
    let mut run = way.command(&format!("{w}x{h}"), &fps.to_string(), file).spawn().map_err(|_| "ffmpeg was not found")?;
    let mut pipe = run.stdin.take().ok_or("ffmpeg did not start")?;
    let mut errors = run.stderr.take().ok_or("ffmpeg did not start")?;
    std::thread::spawn(move || (0..TRIAL).try_for_each(|n| pipe.write_all(&pattern(w, h, n))));
    let heard = std::thread::spawn(move || {
        let mut text = vec![];
        let _ = errors.read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let until = Instant::now() + PATIENCE;
    let how = loop {
        match run.try_wait().map_err(|e| e.to_string())? {
            Some(how) => break how,
            None if Instant::now() > until => {
                let _ = run.kill();
                let _ = run.wait();
                return Err(format!("it did not answer within {} s", PATIENCE.as_secs()));
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    if !how.success() {
        return Err(said(&heard.join().unwrap_or_default()));
    }
    let (head, frames) = facts(file).ok_or("it wrote a file that can't be read")?;
    if frames != TRIAL {
        return Err(format!("it wrote {frames} of {TRIAL} frames"));
    }
    seen(file, w, h)?;
    Ok(head)
}

type Tried = HashMap<(usize, usize, u32, bool), Result<Way, String>>;

pub fn find(w: usize, h: usize, fps: u32, draft: bool, cache: &Path) -> Result<Way, String> {
    static TRIED: Mutex<Option<Tried>> = Mutex::new(None);
    let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
    tried
        .get_or_insert_default()
        .entry((w, h, fps, draft))
        .or_insert_with(|| {
            let mut reasons = vec![];
            for mut way in known(draft) {
                let file: PathBuf = cache.join(format!("{:016x}.{}-try.part.mp4", 0, std::process::id()));
                crate::guard::file(&file);
                let made = attempt(&way, (w, h, fps), &file);
                let _ = std::fs::remove_file(&file);
                match made {
                    Ok(head) => {
                        way.head = head;
                        return Ok(way);
                    }
                    Err(why) => reasons.push(format!("{}: {why}", way.name)),
                }
            }
            Err(reasons.join("; "))
        })
        .clone()
}
