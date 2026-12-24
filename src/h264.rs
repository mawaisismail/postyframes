use openh264::{
    OpenH264API,
    encoder::{BitRate, Complexity, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, QpRange, RateControlMode, UsageType, VuiConfig},
    formats::YUVSlices,
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

pub const CREDIT: &str = "OpenH264 Video Codec provided by Cisco Systems, Inc.";
pub const LICENSE: &str = include_str!("../licenses/OpenH264-BINARY_LICENSE.txt");
const SOURCE: &str = "https://ciscobinary.openh264.org/";

fn name() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("libopenh264-2.7.0-mac-arm64.dylib"),
        ("macos", "x86_64") => Some("libopenh264-2.7.0-mac-x64.dylib"),
        ("linux", "x86_64") => Some("libopenh264-2.7.0-linux64.8.so"),
        ("linux", "aarch64") => Some("libopenh264-2.7.0-linux-arm64.8.so"),
        ("windows", "x86_64") => Some("openh264-2.7.0-win64.dll"),
        _ => None,
    }
}

fn folder() -> Result<PathBuf, String> {
    if let Some(d) = std::env::var_os("PF_CODEC_DIR") {
        return Ok(PathBuf::from(d));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).ok_or("no home folder found: set PF_CODEC_DIR to a folder for the encoder")?;
    Ok(PathBuf::from(home).join(".postyframes").join("codec"))
}

fn place() -> Result<PathBuf, String> {
    Ok(folder()?.join(name().ok_or("Cisco publishes no OpenH264 encoder for this kind of computer")?))
}

pub fn ready() -> Option<PathBuf> {
    let file = place().ok()?;
    (file.exists() && !file.with_file_name("off").exists()).then_some(file)
}

pub fn status() -> String {
    let state = match place() {
        Err(e) => e,
        Ok(file) if !file.exists() => "not installed. `postyframes codec get` downloads it from Cisco (about 0.5 MB)".to_string(),
        Ok(file) if file.with_file_name("off").exists() => format!("installed and switched off: {}. `postyframes codec on` switches it on", file.display()),
        Ok(file) => format!("installed and on: {}", file.display()),
    };
    format!("{CREDIT}\n{state}\nIt lets `render` write a silent .mp4 when ffmpeg is not installed. Commands: codec get, codec on, codec off, codec remove, codec license\n")
}

pub fn get() -> Result<String, String> {
    let file = place()?;
    let dir = folder()?;
    let closed = "https://github.com/xhusnain/postyframes#closed-machines";
    let shut = |e: std::io::Error| format!("the encoder can't be kept in {}: {e}. Name a folder you can write to, now and for every render: PF_CODEC_DIR=\"$PWD/.postyframes/codec\" postyframes codec get. With ffmpeg installed it is not needed. More: {closed}", dir.display());
    fs::create_dir_all(&dir).map_err(shut)?;
    fs::write(dir.join("try"), "").map_err(shut)?;
    let _ = fs::remove_file(dir.join("try"));
    let packed = file.with_extension("bz2");
    let url = format!("{SOURCE}{}.bz2", name().unwrap_or_default());
    eprintln!("Downloading Cisco's OpenH264 encoder (about 0.5 MB) into {}", dir.display());
    let fetched = Command::new("curl").args(["-fsSL", "--max-time", "120", "--proto", "=https", "-o"]).arg(&packed).arg(&url).status();
    if !fetched.is_ok_and(|s| s.success()) {
        let _ = fs::remove_file(&packed);
        return Err(format!("could not download {url} (curl is needed and the network must allow {}). Run `postyframes codec get` once where the network is open, for example during setup, or download the file yourself, unpack it and put it at {}. With ffmpeg installed it is not needed. More: {closed}", SOURCE.split('/').nth(2).unwrap_or(SOURCE), file.display()));
    }
    let mut data = vec![];
    let unpacked = fs::File::open(&packed).map_err(|e| e.to_string()).and_then(|f| bzip2_rs::DecoderReader::new(f).read_to_end(&mut data).map_err(|e| e.to_string()));
    let _ = fs::remove_file(&packed);
    unpacked.map_err(|e| format!("the download could not be unpacked: {e}"))?;
    fs::write(&file, &data).map_err(|e| format!("can't write {}: {e}", file.display()))?;
    if let Err(e) = OpenH264API::from_blob_path(&file) {
        let _ = fs::remove_file(&file);
        return Err(format!("the downloaded file is not the encoder Cisco published, so it was deleted: {e}"));
    }
    let _ = fs::remove_file(file.with_file_name("off"));
    Ok(format!("{CREDIT}\nInstalled at {} and checked against Cisco's published checksum.\n`render` now writes a silent .mp4 without ffmpeg. `postyframes codec off` switches it off, `postyframes codec license` shows its terms.\n", file.display()))
}

pub fn switch(on: bool) -> Result<String, String> {
    let file = place()?;
    if !file.exists() {
        return Err("the encoder is not installed. `postyframes codec get` downloads it".into());
    }
    let mark = file.with_file_name("off");
    if on {
        let _ = fs::remove_file(&mark);
    } else {
        fs::write(&mark, "").map_err(|e| e.to_string())?;
    }
    Ok(format!("{CREDIT}\nThe encoder is switched {}.\n", if on { "on" } else { "off" }))
}

pub fn remove() -> Result<String, String> {
    let file = place()?;
    let _ = fs::remove_file(file.with_file_name("off"));
    match fs::remove_file(&file) {
        Ok(()) => Ok(format!("Removed {}.\n", file.display())),
        Err(_) => Ok("The encoder was not installed.\n".into()),
    }
}

pub struct Part {
    enc: Encoder,
    size: (usize, usize),
    head: Option<(Vec<u8>, Vec<u8>)>,
    frames: Vec<u8>,
}

fn settings(w: usize, h: usize, fps: f32, draft: bool) -> EncoderConfig {
    let qp = if draft { 26 } else { 18 };
    EncoderConfig::new()
        .max_frame_rate(FrameRate::from_hz(fps))
        .bitrate(BitRate::from_bps((w * h) as u32 / 100 * fps as u32))
        .rate_control_mode(RateControlMode::Off)
        .qp(QpRange::new(qp, qp))
        .usage_type(UsageType::ScreenContentRealTime)
        .complexity(if draft { Complexity::Low } else { Complexity::Medium })
        .skip_frames(false)
        .adaptive_quantization(false)
        .background_detection(false)
        .num_threads(1)
        .intra_frame_period(IntraFramePeriod::from_num_frames(100_000))
        .vui(VuiConfig::bt709())
}

impl Part {
    pub fn new(lib: &Path, w: usize, h: usize, fps: f32, draft: bool) -> Result<Self, String> {
        let api = OpenH264API::from_blob_path(lib).map_err(|e| format!("the OpenH264 encoder could not be loaded: {e}. `postyframes codec get` installs it again"))?;
        let config = settings(w, h, fps, draft);
        let enc = Encoder::with_api_config(api, config).map_err(|e| format!("the OpenH264 encoder did not start: {e}"))?;
        Ok(Self { enc, size: (w, h), head: None, frames: vec![] })
    }

    pub fn frame(&mut self, yuv: &[u8]) -> Result<(), String> {
        let (w, h) = self.size;
        let (y, rest) = yuv.split_at(w * h);
        let (u, v) = rest.split_at(w / 2 * (h / 2));
        let bits = self.enc.encode(&YUVSlices::new((y, u, v), (w, h), (w, w / 2, w / 2))).map_err(|e| format!("the OpenH264 encoder failed: {e}"))?;
        let (mut key, mut data, mut sps, mut pps) = (false, vec![], vec![], vec![]);
        for l in 0..bits.num_layers() {
            let Some(layer) = bits.layer(l) else { continue };
            for n in 0..layer.nal_count() {
                let Some(unit) = layer.nal_unit(n) else { continue };
                let skip = if unit.starts_with(&[0, 0, 0, 1]) { 4 } else if unit.starts_with(&[0, 0, 1]) { 3 } else { 0 };
                let unit = &unit[skip..];
                match unit.first().map(|b| b & 31) {
                    Some(7) => sps = unit.to_vec(),
                    Some(8) => pps = unit.to_vec(),
                    Some(kind) => {
                        key |= kind == 5;
                        data.extend((unit.len() as u32).to_be_bytes());
                        data.extend(unit);
                    }
                    None => {}
                }
            }
        }
        if self.head.is_none() && !sps.is_empty() && !pps.is_empty() {
            self.head = Some((sps, pps));
        }
        self.frames.push(key as u8);
        self.frames.extend((data.len() as u32).to_be_bytes());
        self.frames.extend(data);
        Ok(())
    }

    pub fn finish(self, path: &Path) -> Result<(), String> {
        let (sps, pps) = self.head.ok_or("the OpenH264 encoder wrote no picture")?;
        let mut out = vec![];
        for part in [&sps, &pps] {
            out.extend((part.len() as u32).to_be_bytes());
            out.extend(part.iter());
        }
        out.extend(self.frames);
        fs::write(path, out).map_err(|e| format!("can't write {}: {e}", path.display()))
    }
}

fn take<'a>(data: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
    let part = data.get(*at..*at + n)?;
    *at += n;
    Some(part)
}

fn number(data: &[u8], at: &mut usize) -> Option<usize> {
    take(data, at, 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn boxed(kind: &[u8; 4], body: &[&[u8]]) -> Vec<u8> {
    let size: usize = 8 + body.iter().map(|b| b.len()).sum::<usize>();
    let mut out = Vec::with_capacity(size);
    out.extend((size as u32).to_be_bytes());
    out.extend(kind);
    body.iter().for_each(|b| out.extend(*b));
    out
}

const MATRIX: [u8; 36] = [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x40, 0, 0, 0];

type Frames<'a> = dyn FnMut(bool, &[u8]) -> Result<(), String> + 'a;

fn walk(part: &[u8], each: &mut Frames) -> Result<(Vec<u8>, Vec<u8>), String> {
    let broken = || "a cached part of the video is damaged: delete the .postyframes folder and render again".to_string();
    let mut at = 0;
    let n = number(part, &mut at).ok_or_else(broken)?;
    let sps = take(part, &mut at, n).ok_or_else(broken)?.to_vec();
    let n = number(part, &mut at).ok_or_else(broken)?;
    let pps = take(part, &mut at, n).ok_or_else(broken)?.to_vec();
    while at < part.len() {
        let key = take(part, &mut at, 1).ok_or_else(broken)?[0] == 1;
        let n = number(part, &mut at).ok_or_else(broken)?;
        each(key, take(part, &mut at, n).ok_or_else(broken)?)?;
    }
    Ok((sps, pps))
}

pub fn mp4(count: usize, part: &dyn Fn(usize) -> Result<Vec<u8>, String>, (w, h, fps): (u32, u32, u32), to: &mut dyn Write) -> Result<(), String> {
    let (mut head, mut sizes, mut keys): (Option<(Vec<u8>, Vec<u8>)>, Vec<u32>, Vec<u32>) = (None, vec![], vec![]);
    for i in 0..count {
        let own = walk(&part(i)?, &mut |key, data| {
            sizes.push(data.len() as u32);
            if key {
                keys.push(sizes.len() as u32);
            }
            Ok(())
        })?;
        match &head {
            None => head = Some(own),
            Some(first) if *first != own => return Err("parts of the video were encoded with different settings: delete the .postyframes folder and render again".into()),
            _ => {}
        }
    }
    let (sps, pps) = head.filter(|h| h.0.len() > 3 && !sizes.is_empty()).ok_or("there is no picture to write")?;
    let scale = fps * 512;
    let ticks = sizes.len() as u32 * 512;
    let length = (sizes.len() as u64 * 1000 / fps as u64) as u32;
    let be = |n: u32| n.to_be_bytes();
    let mut avcc = vec![1, sps[1], sps[2], sps[3], 0xff, 0xe1];
    avcc.extend((sps.len() as u16).to_be_bytes());
    avcc.extend(&sps);
    avcc.push(1);
    avcc.extend((pps.len() as u16).to_be_bytes());
    avcc.extend(&pps);
    if [100, 110, 122, 144].contains(&sps[1]) {
        avcc.extend([0xfd, 0xf8, 0xf8, 0]);
    }
    let entry = boxed(
        b"avc1",
        &[
            &[0; 6],
            &[0, 1],
            &[0; 16],
            &(w as u16).to_be_bytes(),
            &(h as u16).to_be_bytes(),
            &[0, 0x48, 0, 0, 0, 0x48, 0, 0],
            &[0; 4],
            &[0, 1],
            &[0; 32],
            &[0, 0x18, 0xff, 0xff],
            &boxed(b"avcC", &[&avcc]),
            &boxed(b"colr", &[b"nclx", &[0, 1, 0, 1, 0, 1, 0]]),
            &boxed(b"pasp", &[&be(1), &be(1)]),
        ],
    );
    let table = |offset: u32| {
        let stsz: Vec<u8> = sizes.iter().flat_map(|s| s.to_be_bytes()).collect();
        let stss: Vec<u8> = keys.iter().flat_map(|k| k.to_be_bytes()).collect();
        boxed(
            b"stbl",
            &[
                &boxed(b"stsd", &[&be(0), &be(1), &entry]),
                &boxed(b"stts", &[&be(0), &be(1), &be(sizes.len() as u32), &be(512)]),
                &boxed(b"stss", &[&be(0), &be(keys.len() as u32), &stss]),
                &boxed(b"stsc", &[&be(0), &be(1), &be(1), &be(sizes.len() as u32), &be(1)]),
                &boxed(b"stsz", &[&be(0), &be(0), &be(sizes.len() as u32), &stsz]),
                &boxed(b"stco", &[&be(0), &be(1), &be(offset)]),
            ],
        )
    };
    let movie = |offset: u32| {
        let minf = boxed(
            b"minf",
            &[&boxed(b"vmhd", &[&be(1), &[0; 8]]), &boxed(b"dinf", &[&boxed(b"dref", &[&be(0), &be(1), &boxed(b"url ", &[&be(1)])])]), &table(offset)],
        );
        let mdia = boxed(
            b"mdia",
            &[
                &boxed(b"mdhd", &[&be(0), &be(0), &be(0), &be(scale), &be(ticks), &[0x55, 0xc4, 0, 0]]),
                &boxed(b"hdlr", &[&be(0), &be(0), b"vide", &[0; 12], b"VideoHandler\0"]),
                &minf,
            ],
        );
        let tkhd = boxed(b"tkhd", &[&be(3), &be(0), &be(0), &be(1), &be(0), &be(length), &[0; 8], &[0; 8], &MATRIX, &be(w << 16), &be(h << 16)]);
        let mvhd = boxed(b"mvhd", &[&be(0), &be(0), &be(0), &be(1000), &be(length), &[0, 1, 0, 0, 1, 0], &[0; 10], &MATRIX, &[0; 24], &be(2)]);
        boxed(b"moov", &[&mvhd, &boxed(b"trak", &[&tkhd, &mdia])])
    };
    let kind = boxed(b"ftyp", &[b"isom", &be(512), b"isomiso2avc1mp41"]);
    let body: u64 = sizes.iter().map(|s| *s as u64).sum();
    let mark = if body + 8 > u32::MAX as u64 { [&be(1)[..], b"mdat", &(body + 16).to_be_bytes()].concat() } else { [&be(body as u32 + 8)[..], b"mdat"].concat() };
    let offset = (kind.len() + movie(0).len() + mark.len()) as u32;
    let mut put = |data: &[u8]| to.write_all(data).map_err(|e| format!("could not write the video: {e}"));
    put(&kind)?;
    put(&movie(offset))?;
    put(&mark)?;
    for i in 0..count {
        walk(&part(i)?, &mut |_, data| put(data))?;
    }
    to.flush().map_err(|e| format!("could not write the video: {e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_encoder_is_not_asked_for_what_it_refuses() {
        let said = format!("{:?}", super::settings(320, 240, 30.0, false));
        for part in ["ScreenContentRealTime", "adaptive_quantization: false", "background_detection: false"] {
            assert!(said.contains(part), "{said}");
        }
    }

    #[test]
    fn a_film_of_parts_becomes_one_mp4() {
        let part = |frames: &[(bool, &[u8])]| {
            let mut p = vec![0, 0, 0, 4, 0x67, 66, 0xc0, 40, 0, 0, 0, 2, 0x68, 0xce];
            for (key, data) in frames {
                p.push(*key as u8);
                p.extend((data.len() as u32).to_be_bytes());
                p.extend(*data);
            }
            p
        };
        let join = |parts: &[Vec<u8>], w, h| {
            let mut file = vec![];
            super::mp4(parts.len(), &|i| Ok(parts[i].clone()), (w, h, 30), &mut file).map(|_| file)
        };
        let file = join(&[part(&[(true, &[1, 2, 3]), (false, &[4])]), part(&[(true, &[5, 6])])], 1080, 1920).unwrap();
        assert_eq!(&file[4..8], b"ftyp");
        let at = |name: &[u8]| file.windows(4).position(|w| w == name).unwrap();
        let offset = u32::from_be_bytes(file[at(b"stco") + 12..at(b"stco") + 16].try_into().unwrap()) as usize;
        assert_eq!(&file[offset..], &[1, 2, 3, 4, 5, 6]);
        assert_eq!(&file[at(b"stss") + 8..at(b"stss") + 16], &[0, 0, 0, 2, 0, 0, 0, 1]);
        assert_eq!(&file[at(b"stss") + 16..at(b"stss") + 20], &[0, 0, 0, 3]);
        assert!(join(&[part(&[(true, &[1])]), vec![0, 0, 0, 1, 0x67]], 64, 64).is_err());
    }
}
