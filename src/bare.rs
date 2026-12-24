use std::{
    fs::File,
    io::{BufReader, Read, Seek, Write},
    path::Path,
};

type Made<T> = Result<T, String>;

#[derive(Default)]
pub struct Patch {
    zeros: Vec<(u64, u64)>,
    words: Vec<(u64, Vec<u8>)>,
}

pub enum Bare {
    Same,
    New(Vec<u8>),
    Patched(Patch),
    Unknown,
}

const CUT: &str = "it ends too early or its parts do not fit together";

fn part(b: &[u8], at: usize, n: usize) -> Made<&[u8]> {
    at.checked_add(n).and_then(|e| b.get(at..e)).ok_or(CUT.to_string())
}

fn be(b: &[u8], at: usize, n: usize) -> Made<u64> {
    Ok(part(b, at, n)?.iter().fold(0, |s, x| s << 8 | *x as u64))
}

fn le(b: &[u8], at: usize, n: usize) -> Made<u64> {
    Ok(part(b, at, n)?.iter().rev().fold(0, |s, x| s << 8 | *x as u64))
}

fn empty(b: &[u8]) -> bool {
    b.iter().all(|x| *x == 0)
}

fn turn(tiff: &[u8]) -> Option<Vec<u8>> {
    let n = image::metadata::Orientation::from_exif_chunk(tiff)?.to_exif();
    (n > 1).then(|| [&b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0"[..], &[n], &[0; 6]].concat())
}

fn jpeg(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let (mut kept, mut tiff, mut lost, mut drawn, mut i) = (vec![], None, false, false, 2);
    let mut head = vec![0xff, 0xd8];
    loop {
        if drawn && i >= b.len() {
            if crate::film::upright(b).is_none() {
                return Err(CUT.into());
            }
            break;
        }
        if *part(b, i, 1)?.first().unwrap_or(&0) != 0xff {
            return Err(CUT.into());
        }
        while part(b, i + 1, 1)?[0] == 0xff {
            i += 1;
        }
        let kind = b[i + 1];
        if kind == 0xd9 {
            kept.extend([0xff, 0xd9]);
            lost |= i + 2 < b.len();
            break;
        }
        if matches!(kind, 0x01 | 0xd0..=0xd7) {
            i += 2;
            continue;
        }
        let n = be(b, i + 2, 2)? as usize;
        if n < 2 {
            return Err(CUT.into());
        }
        let (all, said) = (part(b, i, n + 2)?, part(b, i + 4, n - 2)?);
        i += n + 2;
        match kind {
            0xe0 if said.starts_with(b"JFIF\0") && said.len() >= 14 => {
                lost |= said.len() > 14 || head.len() > 2;
                if head.len() == 2 {
                    head.extend([0xff, 0xe0, 0, 16]);
                    head.extend(&said[..12]);
                    head.extend([0, 0]);
                }
            }
            0xe2 if said.starts_with(b"ICC_PROFILE\0") => kept.extend(all),
            0xee if said.starts_with(b"Adobe") => kept.extend(all),
            0xe1 => {
                if tiff.is_none() && let Some(x) = said.strip_prefix(b"Exif\0\0") {
                    tiff = Some(x);
                }
                lost = true;
            }
            0xe0..=0xef | 0xfe => lost = true,
            0xda => {
                kept.extend(all);
                let from = i;
                while i < b.len() && !matches!(b[i..], [0xff, x, ..] if !matches!(x, 0 | 0xd0..=0xd7 | 0xff)) {
                    i += 1;
                }
                kept.extend(&b[from..i]);
                drawn = true;
            }
            _ => kept.extend(all),
        }
    }
    if !lost {
        return Ok(None);
    }
    if let Some(t) = tiff.and_then(turn) {
        head.extend([0xff, 0xe1]);
        head.extend((t.len() as u16 + 8).to_be_bytes());
        head.extend(b"Exif\0\0");
        head.extend(t);
    }
    head.extend(kept);
    Ok((head != b).then_some(head))
}

fn sum(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
}

fn png(b: &[u8]) -> Made<Option<Vec<u8>>> {
    const KEEP: [&[u8; 4]; 21] = [b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"mDCv", b"cLLi", b"bKGD", b"hIST", b"pHYs", b"sPLT", b"acTL", b"fcTL"];
    let (mut out, mut lost, mut i, mut kept) = (b[..8].to_vec(), false, 8, None);
    let mut spot = None;
    loop {
        let n = be(b, i, 4)? as usize;
        let all = part(b, i, n.checked_add(12).ok_or(CUT)?)?;
        let kind = &all[4..8];
        i += n + 12;
        if kind == b"IDAT" && spot.is_none() {
            spot = Some(out.len());
        }
        if KEEP.iter().any(|k| kind == *k) || kind == b"fdAT" {
            out.extend(all);
        } else if kind[0].is_ascii_uppercase() {
            return Err("it has a part that is not known here".into());
        } else {
            if kind == b"eXIf" && kept.is_none() {
                kept = turn(&all[8..8 + n]);
            }
            lost = true;
        }
        if kind == b"IEND" {
            break;
        }
    }
    lost |= i < b.len();
    if let (Some(t), Some(at)) = (kept, spot) {
        let body = [&b"eXIf"[..], &t].concat();
        let whole = [&(t.len() as u32).to_be_bytes()[..], &body, &sum(&body).to_be_bytes()].concat();
        out.splice(at..at, whole);
    }
    Ok((lost && out != b).then_some(out))
}

fn webp(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let end = le(b, 4, 4)? as usize + 8;
    part(b, 0, end)?;
    let (mut out, mut lost, mut i, mut kept, mut wide) = (b[..12].to_vec(), b.len() > end, 12, None, None);
    while i < end {
        let n = le(b, i + 4, 4)? as usize;
        let kind = part(b, i, 4)?;
        let said = part(b, i + 8, n)?;
        match kind {
            b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => {
                if kind == b"VP8X" {
                    wide = Some(out.len() + 8);
                }
                out.extend(&b[i..i + 8 + n]);
                out.extend(&[0][..n % 2]);
            }
            _ => {
                if kind == b"EXIF" && kept.is_none() {
                    kept = turn(said.strip_prefix(b"Exif\0\0").unwrap_or(said));
                }
                lost = true;
            }
        }
        i += 8 + n + n % 2;
    }
    if !lost {
        return Ok(None);
    }
    if let Some(at) = wide.filter(|at| *at < out.len()) {
        out[at] = out[at] & !0x0c | if kept.is_some() { 8 } else { 0 };
        if let Some(t) = kept {
            out.extend(b"EXIF");
            out.extend((t.len() as u32).to_le_bytes());
            out.extend(t);
        }
    }
    let n = out.len() as u32 - 8;
    out[4..8].copy_from_slice(&n.to_le_bytes());
    Ok((out != b).then_some(out))
}

fn glb(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let n = le(b, 12, 4)? as usize;
    let v: serde_json::Value = serde_json::from_slice(part(b, 20, n)?).map_err(|_| CUT)?;
    let (mut out, mut lost) = (b.to_vec(), false);
    let bin = 20 + n + 8;
    for i in v["images"].as_array().into_iter().flatten() {
        let Some(k) = i["bufferView"].as_u64() else { continue };
        let view = &v["bufferViews"][k as usize];
        if view["buffer"].as_u64().unwrap_or(0) != 0 {
            continue;
        }
        let at = bin + view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let long = view["byteLength"].as_u64().ok_or(CUT)? as usize;
        if let Some(x) = picture(part(b, at, long)?)?.filter(|x| x.len() <= long) {
            out[at..at + long].fill(0);
            out[at..at + x.len()].copy_from_slice(&x);
            lost = out != b;
        }
    }
    if let Some(x) = words(part(b, 20, n)?)?.filter(|x| x.len() <= n) {
        out[20..20 + n].fill(b' ');
        out[20..20 + x.len()].copy_from_slice(&x);
        lost = true;
    }
    Ok(lost.then_some(out))
}

fn words(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let Ok(text) = std::str::from_utf8(b) else { return Ok(None) };
    let (mut out, mut rest, mut lost) = (String::new(), text, false);
    while let Some(i) = rest.find("data:image/") {
        let head = rest[i..].char_indices().take(80).map(|c| c.0).last().unwrap_or(0) + i;
        let Some(j) = rest[i..head].find(";base64,").map(|j| i + j + 8) else {
            out += &rest[..i + 11];
            rest = &rest[i + 11..];
            continue;
        };
        let end = rest[j..].find(|c: char| !c.is_ascii_alphanumeric() && !"+/=-_\\ \n\r\t".contains(c)).map_or(rest.len(), |k| j + k);
        let code = rest[j..end].replace("\\/", "/").replace("\\n", "").replace("\\r", "");
        out += &rest[..j];
        match crate::lottie::base64(&code).map(|x| picture(&x)).transpose()?.flatten() {
            Some(x) => {
                out += &base64(&x);
                lost = true;
            }
            None => out += &rest[j..end],
        }
        rest = &rest[end..];
    }
    Ok(lost.then(|| (out + rest).into_bytes()))
}

pub fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { SET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn svg(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let washed = words(b)?;
    let Ok(text) = std::str::from_utf8(washed.as_deref().unwrap_or(b)) else { return Ok(washed) };
    let mut out = text.to_string();
    for tag in ["metadata", "sodipodi:namedview"] {
        while let Some(i) = out.find(&format!("<{tag}")).filter(|i| out[i + tag.len() + 1..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')) {
            let open = i + out[i..].find('>').ok_or(CUT)? + 1;
            let end = if out[..open].ends_with("/>") { open } else { open + out[open..].find(&format!("</{tag}>")).ok_or(CUT)? + tag.len() + 3 };
            out.replace_range(i..end, "");
        }
    }
    for name in ["sodipodi:docname", "sodipodi:absref", "inkscape:export-filename"] {
        while let Some(i) = out.find(&format!("{name}=")) {
            let at = i + name.len() + 1;
            let mark = out[at..].chars().next().filter(|c| "\"'".contains(*c)).ok_or(CUT)?;
            let end = at + 1 + out[at + 1..].find(mark).ok_or(CUT)? + 1;
            out.replace_range(i..end, "");
        }
    }
    Ok((out.as_bytes() != b).then(|| out.into_bytes()))
}

fn lottie(b: &[u8]) -> Made<Option<Vec<u8>>> {
    let bad = |_| CUT.to_string();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(bad)?;
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let mut lost = false;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(bad)?;
        if f.is_dir() {
            continue;
        }
        let (name, mut data) = (f.name().to_string(), vec![]);
        if f.by_ref().take(1 << 28).read_to_end(&mut data).is_err() || f.size() > data.len() as u64 {
            return Err(CUT.into());
        }
        if let Some(x) = whole(&data, &name)? {
            data = x;
            lost = true;
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).map_err(bad)?;
        out.write_all(&data).map_err(|e| e.to_string())?;
    }
    let made = out.finish().map_err(bad)?.into_inner();
    Ok(lost.then_some(made))
}

fn picture(b: &[u8]) -> Made<Option<Vec<u8>>> {
    match b {
        [0xff, 0xd8, 0xff, ..] => jpeg(b),
        _ if b.starts_with(b"\x89PNG\r\n\x1a\n") => png(b),
        _ if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") => webp(b),
        _ => Ok(None),
    }
}

fn whole(b: &[u8], name: &str) -> Made<Option<Vec<u8>>> {
    let end = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match end.as_str() {
        _ if b.starts_with(b"glTF") => glb(b),
        "lottie" if b.starts_with(b"PK") => lottie(b),
        "svg" => svg(b),
        "json" | "lottie" | "gltf" | "html" | "htm" | "css" | "js" | "mjs" => words(b),
        _ => picture(b),
    }
}

pub fn tag(b: &[u8]) -> u64 {
    match picture(b) {
        Ok(Some(x)) => crate::film::hash(&x),
        _ => crate::film::hash(b),
    }
}

impl Patch {
    fn free(&mut self, at: u64, name: &[u8], from: u64, to: u64) {
        self.words.push((at, name.to_vec()));
        self.zeros.push((from, to));
    }

    fn sorted(mut self) -> Bare {
        if self.zeros.is_empty() && self.words.is_empty() {
            return Bare::Same;
        }
        self.zeros.sort_unstable();
        let mut all: Vec<(u64, u64)> = vec![];
        for (a, b) in self.zeros.drain(..).filter(|z| z.0 < z.1) {
            match all.last_mut() {
                Some(l) if a <= l.1 => l.1 = l.1.max(b),
                _ => all.push((a, b)),
            }
        }
        self.zeros = all;
        Bare::Patched(self)
    }

    pub fn put(&self, at: u64, b: &mut [u8]) {
        let end = at + b.len() as u64;
        let first = self.zeros.partition_point(|z| z.1 <= at);
        for z in self.zeros[first..].iter().take_while(|z| z.0 < end) {
            b[(z.0.max(at) - at) as usize..(z.1.min(end) - at) as usize].fill(0);
        }
        for (from, w) in &self.words {
            for (i, x) in w.iter().enumerate() {
                if let Some(p) = (from + i as u64).checked_sub(at).filter(|p| *p < b.len() as u64) {
                    b[p as usize] = *x;
                }
            }
        }
    }

    pub fn open(&self, file: &Path) -> std::io::Result<Patched<'_>> {
        Ok(Patched { file: File::open(file)?, at: 0, how: self })
    }
}

pub struct Patched<'a> {
    file: File,
    at: u64,
    how: &'a Patch,
}

impl Read for Patched<'_> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.file.read(b)?;
        self.how.put(self.at, &mut b[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

type Open = BufReader<File>;

fn read(f: &mut Open, at: u64, n: usize) -> Made<Vec<u8>> {
    let mut b = vec![0; n];
    let here = f.stream_position().map_err(|e| e.to_string())?;
    f.seek_relative(at as i64 - here as i64).map_err(|e| e.to_string())?;
    f.read_exact(&mut b).map_err(|_| CUT)?;
    Ok(b)
}

fn boxes(b: &[u8], from: usize, to: usize) -> Made<Vec<([u8; 4], usize, usize, usize)>> {
    let (mut out, mut i) = (vec![], from);
    while i + 8 <= to {
        let n = be(b, i, 4)? as usize;
        let (head, n) = match n {
            0 => (8, to - i),
            1 => (16, be(b, i + 8, 8)? as usize),
            _ => (8, n),
        };
        if n < head || n > to - i {
            return Err(CUT.into());
        }
        out.push(([b[i + 4], b[i + 5], b[i + 6], b[i + 7]], i, i + head, i + n));
        i += n;
    }
    Ok(out)
}

fn samples(b: &[u8], stbl: (usize, usize), size: u64, p: &mut Patch) -> Made<()> {
    let all = boxes(b, stbl.0, stbl.1)?;
    let find = |k: &[u8; 4]| all.iter().find(|x| x.0 == *k).map(|x| &b[x.2..x.3]);
    let (Some(sizes), Some(chunks)) = (find(b"stsz"), find(b"stsc")) else { return Err("a track with notes in it can't be read".into()) };
    let (wide, spots) = match (find(b"stco"), find(b"co64")) {
        (Some(x), _) => (4, x),
        (_, Some(x)) => (8, x),
        _ => return Err("a track with notes in it can't be read".into()),
    };
    let (same, many) = (be(sizes, 4, 4)?, be(sizes, 8, 4)? as usize);
    let (count, runs) = (be(spots, 4, 4)? as usize, be(chunks, 4, 4)? as usize);
    let (mut run, mut k) = (0, 0);
    for c in 0..count {
        while run + 1 < runs && be(chunks, 8 + (run + 1) * 12, 4)? as usize <= c + 1 {
            run += 1;
        }
        let from = be(spots, 8 + c * wide, wide)?;
        let mut to = from;
        for _ in 0..be(chunks, 8 + run * 12 + 4, 4)? {
            if k >= many {
                break;
            }
            to = to.saturating_add(if same > 0 { same } else { be(sizes, 12 + k * 4, 4)? });
            k += 1;
        }
        if to > size {
            return Err(CUT.into());
        }
        p.zeros.push((from, to));
    }
    if k < many { Err(CUT.into()) } else { Ok(()) }
}

fn dates(b: &[u8], at: usize, base: u64, p: &mut Patch) -> Made<()> {
    let n = if part(b, at, 1)?[0] == 1 { 16 } else { 8 };
    if part(b, at + 4, n)?.iter().any(|x| *x != 0) {
        p.zeros.push((base + at as u64 + 4, base + (at + 4 + n) as u64));
    }
    Ok(())
}

fn movie(b: &[u8], base: u64, size: u64, split: bool, p: &mut Patch) -> Made<()> {
    let at = |i: usize| base + i as u64;
    let mut gone = false;
    let mut tied = vec![];
    for (kind, i, from, to) in boxes(b, 0, b.len())? {
        match &kind {
            b"mvhd" => dates(b, from, base, p)?,
            b"trak" => {
                let inner = boxes(b, from, to)?;
                let media = inner.iter().find(|x| &x.0 == b"mdia").ok_or(CUT)?;
                let deep = boxes(b, media.2, media.3)?;
                let who = deep.iter().find(|x| &x.0 == b"hdlr").ok_or(CUT)?;
                if !matches!(part(b, who.2 + 8, 4)?, b"vide" | b"soun" | b"tmcd") {
                    if split {
                        return Err("its notes are spread over the whole file".into());
                    }
                    let minf = deep.iter().find(|x| &x.0 == b"minf").ok_or(CUT)?;
                    let tables = boxes(b, minf.2, minf.3)?.into_iter().find(|x| &x.0 == b"stbl").ok_or(CUT)?;
                    samples(b, (tables.2, tables.3), size, p)?;
                    p.free(at(i) + 4, b"free", at(from), at(to));
                    gone = true;
                    continue;
                }
                deep.iter().filter(|x| &x.0 == b"mdhd").try_for_each(|x| dates(b, x.2, base, p))?;
                for (kind, i, from, to) in inner {
                    match &kind {
                        b"tkhd" => dates(b, from, base, p)?,
                        b"free" | b"skip" if empty(&b[from..to]) => {}
                        b"udta" | b"meta" | b"uuid" | b"free" | b"skip" => p.free(at(i) + 4, b"free", at(from), at(to)),
                        b"tref" => tied.push((at(i) + 4, at(from), at(to))),
                        _ => {}
                    }
                }
            }
            b"free" | b"skip" if empty(&b[from..to]) => {}
            b"udta" | b"meta" | b"uuid" | b"free" | b"skip" => p.free(at(i) + 4, b"free", at(from), at(to)),
            _ => {}
        }
    }
    if gone {
        tied.into_iter().for_each(|(a, b, c)| p.free(a, b"free", b, c));
    }
    Ok(())
}

fn mp4(f: &mut Open, size: u64) -> Made<Bare> {
    let (mut p, mut i, mut moov, mut split) = (Patch::default(), 0, None, false);
    while i < size {
        let head = if size - i >= 8 { read(f, i, 8)? } else { vec![0; 8] };
        let n = be(&head, 0, 4)?;
        let (long, n) = match n {
            0 => (8, size - i),
            1 if size - i >= 16 => (16, be(&read(f, i + 8, 8)?, 0, 8)?),
            _ => (8, n),
        };
        let n = if &head[4..8] == b"mdat" && n >= long { n.min(size - i) } else { n };
        let name = head[4..8].iter().all(|c| c.is_ascii_graphic() || *c == b' ');
        if !name || n < long || n > size - i {
            if moov.is_none() || name && matches!(&head[4..8], b"moov" | b"moof" | b"mfra" | b"sidx") {
                return Err(CUT.into());
            }
            p.zeros.push((i, size));
            if let Ok(n) = u32::try_from(size - i) && n >= 8 {
                p.words.push((i, [&n.to_be_bytes()[..], b"free"].concat()));
            }
            break;
        }
        match &head[4..8] {
            b"moov" if n < 1 << 29 => moov = Some((i + long, read(f, i + long, (n - long) as usize)?)),
            b"moov" => return Err("its list of contents is too large".into()),
            b"moof" => split = true,
            b"ftyp" | b"styp" | b"sidx" | b"mdat" | b"mfra" | b"wide" | b"pdin" | b"prft" | b"emsg" => {}
            b"free" | b"skip" if n < 1 << 24 && empty(&read(f, i + long, (n - long) as usize)?) => {}
            _ => p.free(i + 4, b"free", i + long, i + n),
        }
        i += n;
    }
    let (base, b) = moov.ok_or("it has no list of contents")?;
    movie(&b, base, size, split, &mut p)?;
    Ok(p.sorted())
}

fn number(f: &mut Open, at: u64, id: bool) -> Made<(u64, u64, bool)> {
    let first = read(f, at, 1)?[0];
    let n = first.leading_zeros() as u64 + 1;
    if n > if id { 4 } else { 8 } {
        return Err(CUT.into());
    }
    let v = be(&read(f, at, n as usize)?, 0, n as usize)?;
    let mask = (1u64 << (7 * n)) - 1;
    Ok(if id { (v, n, false) } else { (v & mask, n, v & mask == mask) })
}

fn void(p: &mut Patch, at: u64, end: u64) {
    let n = end - at;
    let head = if n < 9 { vec![0xec, 0x80 | (n as u8).saturating_sub(2)] } else { [&[0xec][..], &(1u64 << 56 | (n - 9)).to_be_bytes()].concat() };
    p.zeros.push((at, end));
    p.words.push((at, head));
}

fn webm(f: &mut Open, size: u64) -> Made<Bare> {
    let (mut p, mut i, mut inside) = (Patch::default(), 0, false);
    while i < size {
        let (id, a, _) = number(f, i, true)?;
        let (n, b, open) = number(f, i + a, false)?;
        let from = i + a + b;
        if id == 0x1853_8067 {
            inside = true;
            i = from;
            continue;
        }
        if open {
            if id != 0x1f43_b675 {
                return Err(CUT.into());
            }
            i = from;
            continue;
        }
        let end = from.checked_add(n).filter(|e| *e <= size).ok_or(CUT)?;
        match id {
            0x1254_c367 | 0x1941_a469 if inside => void(&mut p, i, end),
            0x1549_a966 => {
                let mut k = from;
                while k < end {
                    let (id, a, _) = number(f, k, true)?;
                    let (n, b, _) = number(f, k + a, false)?;
                    let to = (k + a + b).checked_add(n).filter(|e| *e <= end).ok_or(CUT)?;
                    if matches!(id, 0x7ba9 | 0x4461 | 0xbf | 0x7384) {
                        void(&mut p, k, to);
                    }
                    k = to;
                }
            }
            _ => {}
        }
        i = end;
    }
    Ok(p.sorted())
}

pub fn copy(file: &Path, name: &str) -> Made<Bare> {
    let say = |e: String| format!("\"{name}\" may tell where and with what it was made, and that can't be taken out safely: {e}. Save it again in another program without its details and use that copy");
    let open = || File::open(file).map_err(|e| format!("can't read {}: {e}", file.display()));
    let size = open()?.metadata().map_err(|e| e.to_string())?.len();
    let (mut f, mut head) = (BufReader::new(open()?), vec![]);
    f.by_ref().take(12).read_to_end(&mut head).map_err(|e| e.to_string())?;
    f.rewind().map_err(|e| e.to_string())?;
    let kind = |a: usize, b: usize| head.get(a..b).unwrap_or(&[]);
    let made = match () {
        _ if matches!(kind(4, 8), b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip") => mp4(&mut f, size),
        _ if kind(0, 4) == [0x1a, 0x45, 0xdf, 0xa3] => webm(&mut f, size),
        _ if matches!(kind(0, 4), b"OggS" | b"GIF8" | b"FORM" | b"RIFF" | b"fLaC") && kind(8, 12) != b"WEBP" || kind(0, 3) == b"ID3" => Ok(Bare::Unknown),
        _ if matches!(kind(0, 4), [0, 1, 0, 0] | b"OTTO" | b"ttcf" | b"true" | b"wOFF" | b"wOF2") => Ok(Bare::Same),
        _ => {
            let b = std::fs::read(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
            whole(&b, name).map(|x| x.map_or(Bare::Same, Bare::New))
        }
    };
    made.map_err(say)
}

pub fn unknown(name: &str) -> String {
    format!("\"{name}\" goes along as it is. This kind of file can hold notes about its owner or device, and they can't be taken out here. Look at it before you pass it on, or use an .mp4 instead")
}

pub fn told(names: &[String]) -> Option<String> {
    let few = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let more = names.len().saturating_sub(3);
    (!names.is_empty()).then(|| format!("Left out of the copies: the notes inside {} ({few}{}), which can tell place, time, device or owner. Your own files are unchanged", if names.len() == 1 { "1 file".into() } else { format!("{} files", names.len()) }, if more > 0 { format!(" and {more} more") } else { String::new() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret() -> Vec<u8> {
        [&b"II*\0\x08\0\0\0\x02\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\x10\x01\x02\0\x0b\0\0\0\x26\0\0\0\0\0\0\0"[..], b"SECRETPHON\0"].concat()
    }

    fn photo() -> Vec<u8> {
        let mut b = std::io::Cursor::new(vec![]);
        image::RgbImage::from_fn(16, 8, |x, y| image::Rgb([x as u8 * 15, y as u8 * 30, 90])).write_to(&mut b, image::ImageFormat::Jpeg).unwrap();
        let (b, t) = (b.into_inner(), secret());
        [&b[..2], &[0xff, 0xe1], &(t.len() as u16 + 8).to_be_bytes(), b"Exif\0\0", &t, &b[2..], b"SECRETEND"].concat()
    }

    fn has(b: &[u8]) -> bool {
        b.windows(6).any(|w| w == b"SECRET")
    }

    #[test]
    fn pictures_inside_other_files_lose_their_notes() {
        let p = photo();
        let clean = picture(&p).unwrap().unwrap();
        assert!(has(&p) && !has(&clean) && picture(&clean).unwrap().is_none());
        assert!(crate::film::upright(&p).unwrap() == crate::film::upright(&clean).unwrap() && crate::film::upright(&clean).unwrap().width() == 8);
        assert_eq!(tag(&p), tag(&clean));
        let uri = format!("data:image/jpeg;base64,{}", base64(&p));
        let json = format!("{{\"assets\":[{{\"id\":\"a\",\"p\":\"{uri}\"}}],\"w\":5}}");
        let made = String::from_utf8(whole(json.as_bytes(), "a.json").unwrap().unwrap()).unwrap();
        assert_eq!(made, json.replace(&base64(&p), &base64(&clean)));
        let drawn = format!("<svg sodipodi:docname=\"SECRET.svg\" width=\"5\"><metadata id=\"m\">SECRET</metadata><image href=\"{uri}\"/><rect/></svg>");
        let made = String::from_utf8(whole(drawn.as_bytes(), "a.svg").unwrap().unwrap()).unwrap();
        assert!(made.starts_with("<svg  width=\"5\"><image") && made.ends_with("<rect/></svg>") && !made.contains("SECRET") && !made.contains(&base64(&p)), "{made}");
        let mut text = format!("{{\"images\":[{{\"bufferView\":0}}],\"bufferViews\":[{{\"buffer\":0,\"byteOffset\":4,\"byteLength\":{}}}]}}", p.len()).into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let model = [&b"glTF\x02\0\0\0\0\0\0\0"[..], &(text.len() as u32).to_le_bytes(), b"JSON", &text, &(p.len() as u32 + 8).to_le_bytes(), b"BIN\0", b"head", &p, b"tail"].concat();
        let made = whole(&model, "a.glb").unwrap().unwrap();
        assert!(made.len() == model.len() && !has(&made) && made.ends_with(b"tail"));
        let at = made.len() - 4 - p.len();
        assert!(made[at..].starts_with(&clean) && crate::film::upright(&made[at..at + p.len()]).unwrap() == crate::film::upright(&p).unwrap());
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        z.start_file("images/a.jpg", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        z.write_all(&p).unwrap();
        let packed = z.finish().unwrap().into_inner();
        let made = whole(&packed, "a.lottie").unwrap().unwrap();
        let mut back = vec![];
        zip::ZipArchive::new(std::io::Cursor::new(made)).unwrap().by_name("images/a.jpg").unwrap().read_to_end(&mut back).unwrap();
        assert_eq!(back, clean);
    }

    #[test]
    fn a_font_travels_byte_for_byte() {
        let d = std::env::temp_dir().join(format!("pf-bare-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let font = include_bytes!("../assets/fonts/JetBrainsMono.ttf");
        for (n, b) in [("a.ttf", font.to_vec()), ("a.otf", [b"OTTO", &font[4..]].concat()), ("a.ttc", [b"ttcf", &font[..]].concat())] {
            std::fs::write(d.join(n), b).unwrap();
            assert!(matches!(copy(&d.join(n), n), Ok(Bare::Same)), "{n}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_cut_off_file_is_never_called_clean() {
        let p = photo();
        for n in [4, 40] {
            assert!(picture(&p[..n]).is_err(), "{n}");
        }
        for less in [10, 11, 12, 30] {
            let cut = &p[..p.len() - less];
            let made = picture(cut).unwrap().unwrap();
            assert!(made.ends_with(&cut[cut.len() - 8..]) && !has(&made) && picture(&made).unwrap().is_none(), "{less}");
            assert!(crate::film::upright(cut).unwrap() == crate::film::upright(&made).unwrap() && tag(cut) == tag(&made), "{less}");
        }
        assert!(png(b"\x89PNG\r\n\x1a\n\0\0").is_err() && webp(b"RIFF\xff\0\0\0WEBP").is_err());
    }
}
