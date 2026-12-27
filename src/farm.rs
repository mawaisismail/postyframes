use crate::{
    Args, film, net,
    pack::{self, Made, Open},
    render::{self, Set},
    serve,
    spread::{self, Work},
};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::Instant,
};

pub struct Task {
    pub file: String,
    pub values: Vec<(String, String)>,
    pub out: String,
    pub way: crate::stale::Way,
    pub row: Vec<(String, String)>,
}

fn settings(a: &Args) -> Set {
    Set { blur: a.blur, draft: a.draft, small: a.small, light: false, part: None, only: None, plain: true }
}

fn ending(out: &str) -> Result<String, String> {
    let e = Path::new(out).extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    if ["mp4", "webm", "mov"].contains(&e.as_str()) { Ok(e) } else { Err(format!("{out} must end in .mp4, or in .webm or .mov for a see-through video")) }
}

fn stem(p: &str) -> String {
    Path::new(p).file_stem().map_or("film".into(), |s| s.to_string_lossy().chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '-' }).collect::<String>()).trim_matches(['.', ' ']).to_string()
}

fn fill(t: &Task) -> Result<(), String> {
    *film::VALUES.write().map_err(|_| "values")? = t.values.clone();
    crate::lang::NOW.set(t.way.language.clone());
    Ok(())
}

fn folder_of(out: &str) -> Result<(), String> {
    match Path::new(out).parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) => std::fs::create_dir_all(d).map_err(|e| format!("can't make {}: {e}", d.display())),
        None => Ok(()),
    }
}

fn clock(s: f64) -> String {
    if s >= 90.0 { format!("{:.0} min {:.0} s", (s / 60.0).floor(), s % 60.0) } else { format!("{s:.1} s") }
}

fn spread_out(a: &Args, tasks: &[Task], on: &str) -> Result<bool, String> {
    let begun = Instant::now();
    let token = net::token(a.token_file.as_deref())?;
    let hosts = spread::hosts(on, &token, true)?;
    let set = settings(a);
    let (mut works, mut taken, mut known): (Vec<Work>, HashSet<PathBuf>, HashMap<(String, usize), Vec<f64>>) = Default::default();
    let mut homes: HashMap<PathBuf, HashSet<PathBuf>> = HashMap::new();
    let mut using = vec![];
    let (mut fine, mut kept, mut twice, mut good) = (true, 0, 0, vec![]);
    for t in tasks {
        fill(t)?;
        let kind = ending(&t.out)?;
        let Some(film) = crate::open(&t.file, a.json, a.size)? else {
            fine = false;
            continue;
        };
        good.push(t);
        let cache = pack::home(&t.file);
        std::fs::create_dir_all(&cache).map_err(|e| format!("can't use {}: {e}", cache.display()))?;
        let plan = render::plan(&film, &cache, &set, render::coder(&kind)?.1).1;
        using.push(render::using(&film, &plan, &cache));
        let need: Vec<usize> = (0..plan.len()).filter(|i| !render::there(&plan[*i].1) && taken.insert(plan[*i].1.clone())).collect();
        let old = plan.iter().filter(|p| render::there(&p.1)).count();
        kept += old;
        homes.entry(cache).or_default().extend(plan.iter().map(|p| p.1.clone()));
        twice += plan.len() - old - need.len();
        if need.is_empty() {
            continue;
        }
        let packed = pack::make(&film, &t.file, a.size, &stem(&t.out), &kind, &set)?;
        packed.notes.iter().filter(|_| !a.json).for_each(|n| eprintln!("warning: {n}"));
        let costs = known.entry((t.file.clone(), plan.len())).or_insert_with(|| pack::costs(&film, &packed.about, &set)).clone();
        let head = plan.iter().find(|p| render::there(&p.1)).and_then(|p| std::fs::read(&p.1).ok()).map(|b| pack::head(packed.about.saved(), &b));
        works.push(Work { pieces: need.into_iter().map(|i| (i, costs[i], plan[i].1.clone())).collect(), packed, head });
    }
    let mut machines = vec![];
    if !works.is_empty() {
        let costs: Vec<f64> = works.iter().flat_map(|w| w.pieces.iter().map(|p| p.1)).collect();
        let sum: f64 = costs.iter().sum();
        let cores = crate::room::cores(std::thread::available_parallelism().map_or(1, |n| n.get()));
        if !a.json {
            eprintln!("{} piece{} to draw (a piece is one second of film){}{}. Measured work: {} of one processor core, the lightest piece {:.2} s, the heaviest {:.2} s. This computer alone would need about {}", costs.len(), if costs.len() == 1 { "" } else { "s" }, if twice > 0 { format!(", {twice} more are the same as one of them") } else { String::new() }, if kept > 0 { format!(", {kept} are kept from before") } else { String::new() }, clock(sum), costs.iter().copied().fold(f64::MAX, f64::min), costs.iter().copied().fold(0.0, f64::max), clock(sum / (cores as f64 * 0.8) + 0.5));
        }
        let told = spread::run(works, &hosts, a.json);
        spread::tidy();
        let told = told?;
        if !a.json {
            told.lines.iter().for_each(|l| println!("{l}"));
        }
        machines = told.machines;
    } else {
        spread::tidy();
    }
    let mut made = vec![];
    render::HOLD.store(true, Ordering::Relaxed);
    for t in good {
        fill(t)?;
        folder_of(&t.out)?;
        let Some(film) = crate::open(&t.file, a.json, a.size)? else { continue };
        let d = render::render(&film, Path::new(&t.out), &pack::home(&t.file), &set)?;
        crate::stale::remember(&t.file, &t.out, &t.way, &t.row)?;
        let sheet = crate::overview(&film, &t.out, &pack::home(&t.file), d.looks)?;
        let notes = crate::past::checked(&film, Path::new(&t.file), a.size, "render", None, Some(&t.out)).notes.into_iter().chain(crate::owes(&film)).collect::<Vec<_>>();
        if a.json {
            made.push(json!({"film": t.out, "length": film.dur, "pieces": d.pieces, "drawn_here": d.made, "sheet": sheet, "notes": notes}));
        } else {
            println!("{}  {:.1}s of film, joined from {} piece{}{}", t.out, film.dur, d.pieces, if d.pieces == 1 { "" } else { "s" }, if d.made > 0 { format!(", {} of them drawn here", d.made) } else { String::new() });
            notes.iter().for_each(|n| println!("{n}"));
            println!("Look at the whole film before you hand it over: {}", sheet.display());
        }
    }
    render::HOLD.store(false, Ordering::Relaxed);
    drop(using);
    homes.iter().for_each(|(cache, used)| crate::tidy::limit(cache, used, render::disk(), crate::tidy::CALM));
    if a.json {
        println!("{}", json!({"seconds": (begun.elapsed().as_secs_f64() * 10.0).round() / 10.0, "films": made, "machines": machines}));
    } else {
        println!("All done in {}", clock(begun.elapsed().as_secs_f64()));
    }
    Ok(fine)
}

fn pack_up(a: &Args, tasks: &[Task]) -> Result<bool, String> {
    let set = settings(a);
    let mut names = vec![];
    for t in tasks {
        fill(t)?;
        let Some(film) = crate::open(&t.file, a.json, a.size)? else { return Ok(false) };
        let p = pack::make(&film, &t.file, a.size, &stem(&t.out), &a.format, &set)?;
        let costs = pack::costs(&film, &p.about, &set);
        folder_of(&t.out)?;
        let size = pack::write(&p, &costs, Path::new(&t.out))?;
        let once = p.about.unique();
        let sum: f64 = once.iter().map(|i| costs[*i]).sum();
        if a.json {
            println!("{}", json!({"pack": t.out, "sum": p.sum, "bytes": size, "pieces": p.about.keys.len(), "to_draw": once, "cost": costs}));
        } else {
            println!("{}  {:.1} MB, {} file{}, checksum {}", t.out, size as f64 / 1e6, p.items.len(), if p.items.len() == 1 { "" } else { "s" }, &p.sum[..16]);
            println!("{} piece{} of one second (0-{}), {} different. Work: {} of one processor core, the heaviest piece {:.2} s", p.about.keys.len(), if p.about.keys.len() == 1 { "" } else { "s" }, p.about.keys.len() - 1, once.len(), clock(sum), once.iter().map(|i| costs[*i]).fold(0.0, f64::max));
            p.notes.iter().for_each(|n| println!("warning: {n}"));
            crate::bare::told(&p.washed).iter().for_each(|t| println!("{t}"));
        }
        names.push(t.out.clone());
    }
    if !a.json {
        let all = if names.len() > 3 { format!("{}/*.pack", Path::new(&names[0]).parent().map_or(".".into(), |p| p.display().to_string())) } else { names.join(" ") };
        println!("On each machine: postyframes part {all} --part 1/4 -o 1.part\nThen anywhere: postyframes join {all} *.part -o {}", if names.len() == 1 { format!("film.{}", a.format) } else { "out".into() });
    }
    Ok(true)
}

fn every(files: &[String]) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for f in files {
        let (dir, name) = f.rfind(std::path::is_separator).map_or((".", f.as_str()), |i| (&f[..=i], &f[i + 1..]));
        let Some((a, b)) = name.split_once('*').filter(|_| !Path::new(f).exists()) else {
            out.push(f.clone());
            continue;
        };
        let mut found: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.len() >= a.len() + b.len() && n.starts_with(a) && n.ends_with(b)).collect();
        if found.is_empty() {
            return Err(format!("no file fits {f}"));
        }
        found.sort();
        out.extend(found.iter().map(|n| Path::new(dir).join(n).to_string_lossy().to_string()));
    }
    Ok(out)
}

fn open_all(files: &[String]) -> Result<Vec<Open>, String> {
    if files.is_empty() {
        return Err("which pack? Make one with: postyframes pack film.html -o film.pack".into());
    }
    files.iter().map(|f| pack::open(Path::new(f))).collect()
}

fn part(a: &Args) -> Result<bool, String> {
    let begun = Instant::now();
    let packs = open_all(&every(&a.files)?)?;
    let all: Vec<(usize, usize)> = packs.iter().enumerate().flat_map(|(p, o)| o.about.unique().into_iter().map(move |i| (p, i))).collect();
    let (mine, name): (Vec<(usize, usize)>, String) = match (&a.pieces, a.part) {
        (Some(list), None) => {
            if packs.len() > 1 {
                return Err("--pieces works with one pack at a time".into());
            }
            let list = pack::unspan(list)?;
            if let Some(i) = list.iter().find(|i| **i >= packs[0].about.keys.len()) {
                return Err(format!("there is no piece {i}. This film has the pieces 0-{}", packs[0].about.keys.len() - 1));
            }
            let first: HashSet<usize> = list.iter().map(|i| packs[0].about.first(*i)).collect();
            (all.into_iter().filter(|u| first.contains(&u.1)).collect(), "pieces".into())
        }
        (None, Some((k, n))) => {
            let costs: Vec<f64> = all.iter().map(|(p, i)| packs[*p].costs[*i]).collect();
            (pack::share(&costs, n)[k - 1].iter().map(|x| all[*x]).collect(), format!("{k}-of-{n}"))
        }
        _ => return Err("part needs a share of the work, like --part 1/4, or the numbers of pieces, like --pieces 3,7-9".into()),
    };
    let mut made: Vec<(&Open, Vec<Made>)> = vec![];
    for (p, o) in packs.iter().enumerate() {
        let list: Vec<usize> = mine.iter().filter(|u| u.0 == p).map(|u| u.1).collect();
        if !list.is_empty() {
            made.push((o, pack::draw(&o.dir, &o.about, &list, |_, _| {}).map_err(|e| format!("{}: {e}", o.file.display()))?));
        }
    }
    let out = a.out.clone().unwrap_or(format!("{name}.part"));
    folder_of(&out)?;
    let size = pack::write_part(Path::new(&out), &made)?;
    let what: Vec<String> = made.iter().map(|(o, m)| format!("{}{}", if packs.len() > 1 { format!("{} ", o.about.name) } else { String::new() }, pack::spans(&m.iter().map(|x| x.piece).collect::<Vec<_>>()))).collect();
    println!("{out}  {:.1} MB, {} drawn in {:.1} s", size as f64 / 1e6, if what.is_empty() { "no pieces (there are more parts than pieces)".into() } else { format!("pieces {}", what.join("; ")) }, begun.elapsed().as_secs_f64());
    Ok(true)
}

fn join(a: &Args) -> Result<bool, String> {
    let begun = Instant::now();
    let (packs, parts): (Vec<String>, Vec<String>) = every(&a.files)?.into_iter().partition(|f| f.ends_with(".pack"));
    let packs = open_all(&packs)?;
    let mut found: HashMap<(String, usize), (String, pack::Piece)> = HashMap::new();
    let (mut damaged, mut places): (Vec<String>, HashSet<String>) = Default::default();
    let mut encoders: HashMap<String, String> = HashMap::new();
    for f in &parts {
        let p = match pack::read_part(Path::new(f)) {
            Ok(p) => p,
            Err(e) if a.fill && e.contains("not complete") => {
                damaged.push(e);
                continue;
            }
            Err(e) => return Err(e),
        };
        if !p.films.is_empty() && !p.films.iter().any(|x| packs.iter().any(|o| o.sum == x.0)) {
            return Err(format!("{f} belongs to another film or to an older state of it: it was drawn from the pack {} ({}), and this pack is {}. Draw it again from this pack", &p.films[0].0[..p.films[0].0.len().min(16)], p.films[0].1, packs.iter().map(|o| o.sum[..16].to_string()).collect::<Vec<_>>().join(", ")));
        }
        places.insert(p.on.clone());
        encoders.insert(f.clone(), p.ffmpeg.clone());
        damaged.extend(p.damaged.iter().map(|d| format!("piece {} in {f} is damaged", d.1)));
        for x in p.pieces {
            found.entry((x.film.clone(), x.index)).or_insert((f.clone(), x));
        }
    }
    for o in packs.iter().filter(|o| o.about.saved() == "mp4") {
        let mine: Vec<&(String, pack::Piece)> = found.values().filter(|x| x.1.film == o.sum).collect();
        if let Some((x, y)) = mine.first().and_then(|x| Some((x, mine.iter().find(|y| y.1.head != x.1.head)?))) {
            return Err(format!("{} and {} were written by encoders that do not fit together (ffmpeg {} and {}). Use the same ffmpeg version for all parts, for example the Docker image, and draw one of them again", x.0, y.0, encoders[&x.0], encoders[&y.0]));
        }
    }
    damaged.iter().for_each(|d| println!("{d}"));
    let missing: Vec<(&Open, Vec<usize>)> = packs.iter().map(|o| (o, o.about.unique().into_iter().filter(|i| !found.contains_key(&(o.sum.clone(), *i))).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect();
    if !missing.is_empty() && !a.fill {
        for (o, m) in &missing {
            println!("missing: piece{} {} of {}. Draw {} on any machine: postyframes part {} --pieces {} -o more.part", if m.len() == 1 { "" } else { "s" }, pack::spans(m), o.file.display(), if m.len() == 1 { "it" } else { "them" }, o.file.display(), pack::spans(m));
        }
        println!("Then run the same join again with more.part added. Or add --fill, and this machine draws what is missing");
        return Ok(false);
    }
    let many = packs.len() > 1;
    let to = a.out.clone().unwrap_or(if many { ".".into() } else { format!("film.{}", packs[0].about.kind) });
    if many && Path::new(&to).extension().is_some() {
        return Err("with several packs, -o is a folder. Each film keeps the name of its pack".into());
    }
    if !many && ending(&to)? != packs[0].about.kind {
        return Err(format!("this pack was made for .{}. Use -o film.{}, or pack the film again with --format", packs[0].about.kind, packs[0].about.kind));
    }
    for (o, m) in &missing {
        println!("drawing the missing piece{} {} of {} here", if m.len() == 1 { "" } else { "s" }, pack::spans(m), o.file.display());
        pack::draw(&o.dir, &o.about, m, |_, _| {})?;
    }
    for o in &packs {
        let out = if many { Path::new(&to).join(format!("{}.{}", o.about.name, o.about.kind)).display().to_string() } else { to.clone() };
        folder_of(&out)?;
        let pieces: HashMap<usize, &[u8]> = found.iter().filter(|x| x.0.0 == o.sum).map(|x| (x.0.1, x.1.1.data.as_slice())).collect();
        let d = pack::finish(o, &pieces, Path::new(&out))?;
        println!("{out}  {:.1}s of film, joined from {} piece{} in {:.1} s{}", o.about.frames as f64 / o.about.fps as f64, d.pieces, if d.pieces == 1 { "" } else { "s" }, begun.elapsed().as_secs_f64(), if d.made > 0 { format!(", {} of them drawn here", d.made) } else { String::new() });
        let _ = std::fs::remove_dir_all(&o.dir);
    }
    if places.len() > 1 {
        let mut p: Vec<String> = places.into_iter().collect();
        p.sort();
        println!("The parts come from different kinds of machines ({}). Slight differences of colour between pieces are possible", p.join(", "));
    }
    Ok(true)
}

fn machines(a: &Args) -> Result<bool, String> {
    let list = a.on.clone().unwrap_or(a.files.join(","));
    let hosts = spread::hosts(&list, &net::token(a.token_file.as_deref())?, false)?;
    if hosts.is_empty() {
        return Err("which machines? Like: postyframes machines render1,192.168.1.20. Each one runs `postyframes serve`".into());
    }
    let mut fine = true;
    let mut all = vec![];
    let ours = crate::render::coder("mp4").is_ok_and(|c| c.0.is_none());
    for h in hosts {
        let (line, v) = match spread::ask(&h) {
            Ok(c) if ours && c.ffmpeg == "none" && pack::differs(&c.version, &c.build).is_none() => {
                fine = false;
                (format!("{}  not ready: {}", h.name, spread::NO_FFMPEG), json!({"machine": h.name, "ready": false, "why": spread::NO_FFMPEG, "version": c.version, "build": c.build, "on": c.on, "cores": c.cores, "ffmpeg": c.ffmpeg, "running": c.running, "waiting": c.waiting, "limits": c.limits}))
            }
            Ok(c) => {
                let other = pack::differs(&c.version, &c.build);
                let same = other.is_none();
                fine &= same;
                let note = other.map_or(String::new(), |o| format!(". It can't help: it runs {o}. Install the same release on both"));
                (format!("{}  ready: postyframes {}, {}, {:.0} cores, ffmpeg {}, {} running, {} waiting{note}", h.name, c.version, c.on, c.cores, c.ffmpeg, c.running, c.waiting), json!({"machine": h.name, "ready": same, "version": c.version, "build": c.build, "on": c.on, "cores": c.cores, "ffmpeg": c.ffmpeg, "running": c.running, "waiting": c.waiting, "limits": c.limits}))
            }
            Err((_, why)) => {
                fine = false;
                (format!("{}  not ready: {why}", h.name), json!({"machine": h.name, "ready": false, "why": why}))
            }
        };
        if !a.json {
            println!("{line}");
        }
        all.push(v);
    }
    if a.json {
        println!("{}", json!(all));
    }
    Ok(fine)
}

pub fn here(dir: &str, pieces: &str) -> Result<bool, String> {
    crate::world::chip::never();
    let dir = Path::new(dir);
    let list = std::fs::read(dir.join(pack::LIST)).map_err(|e| e.to_string())?;
    let about = pack::About::read(&list)?;
    pack::draw(dir, &about, &pack::unspan(pieces)?, |made, same| {
        let places: Vec<_> = made.iter().map(|m| json!([m.piece, m.path.file_name().map(|n| n.to_string_lossy().to_string())])).collect();
        println!("{}", json!({"places": places, "same": same}));
        let _ = std::io::stdout().flush();
    })?;
    Ok(true)
}

pub fn command(command: &str, a: &Args) -> Result<Option<bool>, String> {
    if matches!(command, "part" | "join" | "pack") || command == "render" && a.on.is_some() {
        crate::world::chip::never();
    }
    Ok(Some(match command {
        "part" => part(a)?,
        "join" => join(a)?,
        "machines" => machines(a)?,
        "pack" => pack_up(a, &crate::tasks(a, "pack")?)?,
        "render" if a.on.is_some() => spread_out(a, &crate::tasks(a, &a.format)?, a.on.as_deref().unwrap_or(""))?,
        _ => return Ok(None),
    }))
}

pub fn serve_command() -> Result<bool, String> {
    serve::command(&std::env::args().skip(2).collect::<Vec<_>>())
}
