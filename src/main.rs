macro_rules! print {
    ($($said:tt)*) => { crate::fit::say(&format!($($said)*)) };
}

macro_rules! println {
    () => { crate::fit::say("\n") };
    ($($said:tt)*) => { crate::fit::say(&(format!($($said)*) + "\n")) };
}

macro_rules! eprintln {
    ($($said:tt)*) => { crate::fit::warn(format_args!($($said)*)) };
}

mod alive;
mod asked;
mod area;
mod farm;
mod net;
mod pack;
mod serve;
mod spread;
mod artwork;
mod attempt;
mod bodies;
mod bounce;
mod back;
mod bare;
mod beat;
mod brief;
mod carry;
mod cause;
mod check;
mod clear;
mod clip;
mod css;
mod doubt;
mod early;
mod draw;
mod even;
mod expect;
mod face;
mod figures;
mod film;
mod fit;
mod formula;
mod found;
mod guard;
mod guide;
mod h264;
mod gauge;
mod hear;
mod icons;
mod lang;
mod jobs;
mod lens;
mod light;
mod loft;
mod lottie;
mod memo;
mod midway;
mod meant;
mod moves;
mod mcp;
mod named;
mod note;
mod page;
mod shown;
mod site;
mod fetch;
mod fonts;
mod parts;
mod outline;
mod over;
mod physics;
mod matter;
mod past;
mod plot;
mod preview;
mod review;
mod render;
mod retell;
mod room;
mod using;
mod veil;
mod tidy;
mod same;
mod reuse;
mod scenery;
mod script;
mod seam;
mod see;
mod sets;
mod small;
mod spot;
mod marks;
mod place;
mod judge;
mod sound;
mod cues;
mod stuff;
mod foley;
mod heard;
mod wave;
mod ear;
mod aim;
mod source;
mod mist;
mod tags;
mod spoken;
mod stage;
mod state;
mod stale;
mod steam;
mod vapor;
mod steps;
mod stray;
mod style;
mod subs;
mod tell;
mod things;
mod thoughts;
mod track;
mod pulse;
mod ramp;
mod travel;
mod watch;
mod watching;
mod trim;
mod talk;
mod zones;
mod tree;
mod tongues;
mod trial;
mod truth;
mod turn;
mod vector;
mod voice;
mod music;
mod model;
mod objects;
mod wish;
mod known;
mod sheet;
mod short;
mod calc;
mod sides;
mod silent;
mod why;
mod world;
mod rules;
mod kinds;
mod exact;

#[global_allocator]
static HEAP: room::Counted = room::Counted;

static SET: std::sync::OnceLock<(Vec<(String, String)>, usize)> = std::sync::OnceLock::new();

use film::{Film, Kind, Problem};
use serde_json::json;
use std::{path::{Path, PathBuf}, process::ExitCode, time::Instant};

const BRIEFLY: &str = "postyframes <command> <film.html>

  guide                            how to write a film. This one part is enough for a flat film; `guide 3d` for a 3D one
  start   brief.md                 a first film for each film of a written brief: size, colours, words, timing. Or of your website:
                                   start https://example.com
  style   bright                   without a brief: a finished film to learn from
  look    a.html b.html -o look.png    check films and show them in one picture
  why     film.html                for each finding the line that causes it and a change that works. apply film.html 1 writes it
  brief   brief.md film.html       is every word on screen, does each movement of the brief happen
  motion  film.html                what moves, when and how, in words
  render  film.html -o film.mp4    make the video

More commands: `postyframes help all`. One command with its options: `postyframes render --help`.";

const HELP: &str = "postyframes <command> <film.html>

Start with `postyframes guide`. With a written brief: `postyframes start brief.md` next. Then write, check, look, render.

Begin
  guide                             how to write a film, in parts: each ends with the name of the next. A chapter more, when the film needs it:
                                    guide 3d, guide falls, guide causes, guide marks, guide js, guide sound, guide data, guide machines
  start   brief.md                  a first film for each film of a written brief (film.html, or film1.html,
                                    film2.html … when it has several): size,
                                    colours, every word large and timed. One film: --film 2 -o name.html
          https://example.com       a first film of a web page: its words, colours, logo and pictures, fetched once into
                                    site/ beside the film. No script of it runs. With a free piece of music that
                                    suits it: --no-music leaves it out. A saved page works too: start page.html
          talk.mp4                  a first film of a clip in which someone speaks: the long pauses are out, with captions
                                    when its words are known. The clip itself stays as it is. --size 1080x1920: upright
  style   [name]                    finished films in three styles, to learn from

Find
  things  [word]                    drawn objects for an <svg>. things 3d [word]: ready 3D objects for a <world>
  sets    [name]                    ready places for a <world>
  parts                             ready-made parts: charts, steps, phones, endings
  scene   [name]                    ready-made scenes to start from
  icons   <word> [word ...]         find one of the built-in icons
  voices                            the built-in voices by language, their licences and the credit a film owes
  sounds  a.wav [b.wav]  know a sound without hearing it: loud, sharp, heavy, rough, attack, pitch, how it dies away, exact repeats; several are compared
          film.html \"#lid lands\"    what a good sound for that moment is like; with files or words after it: for and against each
          [words]                   any sound from words, made here: sounds \"heavy wooden lid on a table, close\" -o lid.wav. Alone: all that can be made
  music   calm piano                free music in measured words, at most three that fit. music get <name> puts it and its licence there
  schema                            the film format as JSON: every tag, attribute and allowed word
                                    schema 3d: the same for what goes inside <world>. schema mark: rings, arrows and labels on words and things
  palette #hex #hex #hex            which of the brief's colours can carry words on which ground
  measure 'words' --font-size 90    how wide words come out, before you place them: --font 'Instrument Serif', --weight 800,
                                    and --width 920 gives the size that fills that width
  where   photo.jpg -o grid.png     where things are inside a picture or video (--at 2.5): text-like areas, plain areas, edges, in % of it,
                                    and a labelled grid. --cell C4-E6 or C4:b3-e6: exact numbers of what you see there, for a mark
  brand   harbor.brand              what a brand file holds (colours, font, feel, name, notes). A film that names it starts on-brand
  hear    talk.mp4 -o talk.json     write down the spoken words and when each is said

Ask, in words and numbers
  check   film.html                 find mistakes in every frame, and answer each <expect> promise, without rendering
  why     film.html                 for each finding: the line of the film that causes it, and a change that was tried and works
                                    Only one: why film.html contrast, or '#note', --at 2.5
  try     film.html '#title font-size 180px'   what a change would do, without writing it: findings that go and come, what moves
                                    Several: one '...' each. Two together: '#a at 1s; #b at 2s'. A range: '#a top 200px..500px'. --keep '#jar'
  apply   film.html 1               write number 1 of the last try or why into the film. --back takes it back
  state   film.html                 where a film stands, on one screen: scenes, what is large, what moves, open findings, notes,
                                    what changed and was not looked at. Start here when you take over a film or lost your memory
  brief   brief.md film.html        is every word of the brief on screen, in order, and does each movement happen
  motion  film.html                 what moves, when and how, in words, and how much of the picture changes: read it before looking at pictures
  facts   film.html                 the film in numbers at the moments that matter: place, size, speed, contrast, what lies on what,
                                    what changed, and the value that would fix it. Read it before any picture. --at 2.5: one moment
  read    film.html                 every line of words: when it shows, how long, how large, and whether that is enough to read it
  glance  film.html --at 2.5        the layout of a moment as a small text map: no picture to open
  hear    film.html -o sound.png    hear the film without rendering it: what sounds when, how loud, what is on screen at that
                                    moment, voice against music, silence, mistakes. -o adds a picture of the sound.
                                    Also for a finished film.mp4 or music.wav
  diff    old.html new.html         what an edit changed, in numbers, and what it left alone. film.html alone: since the version before;
                                    film.html 3: since version 3; film.html 3 5: from 3 to 5
  back    film.html                 the versions kept at each check and render. film.html 3: go back to 3; film.html 3 '#lid': only that element

See
  look    a.html b.html -o look.png     check films and show them all in one picture
  sheet   film.html -o sheet.png    the 12 moments that matter in one picture, each with its time and a fact
                                    --around 3.2 --over 1: 8 pictures of one movement and the path of what moves (--on '#cup' follows it)
  still   film.html --at 2.5 -o a.png   one picture. Several: --at 1,2.5,4 (960 px on the long side; --big for every pixel)
                                    --on '#cup' or --on 'Order by 11': only that, at full size. --marks: what check found, as numbered boxes
  doubts  film.html -o doubts.png   the places in this film that numbers do not answer, each with its question, in one picture
  retell  film.html                 pictures of the large drawn things without names or words, and the question for a fresh copy of you
                                    that knows nothing. --answers a.json: what each is meant as, and what it was seen as. A hint
  preview film.html                 watch it in the browser while you edit. Stop, click a thing, type what should change.
                                    --state: the second and the chosen thing of the open page
  review film.html                  what the person who watched wants changed. --done 3 --reason 'now 72 px' answers note 3,
                                    --not-done 3 --reason '...' too. --all shows the closed ones

Finish
  render  film.html -o film.mp4     make the video. Only changed seconds are drawn again
                                    --on render1,render2 lets other machines draw it, --on here,render1 this one too
  stale   films/                    which videos no longer say what their data files say, at which second, and what a new one costs
  refresh films/ -o new/            makes those videos again beside the old ones. Only changed seconds are drawn. Publishes nothing
  embed   film.html -o folder       the video with a small web player, ready to put on a website
                                    --live: no video file, the browser draws the film itself
  captions film.html -o film.srt    the spoken words as a subtitle file for YouTube, LinkedIn or Vimeo. -o film.vtt for a website.
                                    render film.html -o film.mp4 --captions srt writes it beside the video

Several machines
  serve                             make this machine draw films for others: for this computer only, or with a secret token
                                    in PF_TOKEN and --listen 0.0.0.0:7500 for a private network
  machines render1,render2          are they ready: version, cores, what they are doing
  pack    film.html -o film.pack    one file with the film and all it uses, to draw parts of it anywhere
  part    film.pack --part 1/4 -o 1.part    draw a share of a pack, equal in work and not in length. Or --pieces 3,7-9
  join    film.pack *.part -o film.mp4      put the parts together. It names what is missing; --fill draws that here

Set up
  fetch   voice fr | music | fonts ja | object forklift
                                    download once what voices, music, a language or a 3D object need, for films made later without
                                    network. fetch voice en: English, about 2400 MB (a film with the default voice: 1300 MB); fr, de,
                                    es, it, pt or nl: about 1100 MB for all six together; without a name, all. object with -o assets: into the film's folder.
                                    PF_STORE sets the folder
  mcp                               let an AI agent use all of this over MCP
  codec [get|on|off|remove|license] render a silent .mp4 with no ffmpeg: get downloads Cisco's OpenH264 encoder once
  tidy    [folder] [--yes]          how much disk the working files of your films take, what is largest and what getting it back
                                    costs. --yes deletes what the next render can make again, never a film or a finished video
  chip                              which graphics chip draws the 3D here, how much faster it is, and how close its pictures are
  version                           which version this is

Options: --json for check, review, facts, diff, why, try, stale, sounds, where, pack, machines, tidy and render --on. --draft and --no-blur for render. --small makes the .mp4 of render or embed 40 to 70% smaller, for a web page. --light renders with about 220 to 350 MB of memory, ffmpeg included, and more slowly. --big for a larger sheet. --threads 2 lets render, look, check, sheet, still and preview work with two threads, the same picture and more slowly; without it they take nearly all cores.
A film with background: transparent becomes a see-through video with -o film.webm (web) or film.mov (editors).
--format webm does that for several films. --part 1/4 draws a quarter of a film, to share it between machines.
--size 1080x1080 makes the same film in another shape.
look, check and render take several films. Then render's -o is a folder.
{{name}} in a film is a value: --set name=Ada fills it, --data rows.csv renders one video for each row (-o out/{name}.mp4), --row 2 picks one.
check film.html --data rows.csv checks every row and names it.
<source name=\"headline\" value=\"Ready\"/> at the top of a film writes a value once; --set and --data change it.
<source name=\"price\" from=\"prices.json\" at=\"pro.monthly\" as=\"$0\"/> in a film takes {{price}} from a file, and stale watches it.
--languages words.csv (key,en,de,ar) with check, still, render or captions: the same film in every language, with the room in letters. --language de: one.
check exits with 1 when it finds errors. A long answer is shortened, errors first, and names the file that holds all of it; --json is never shortened.
Every command says every 15 seconds how far it is. A render that was stopped goes on when you run it again.";

const LICENCES: &str = "postyframes-licenses.txt";

const SCENES: [(&str, &str, &str); 10] = [
    ("hook", "the opening: a few huge words that rise one by one", include_str!("../scenes/hook.html")),
    ("number", "one big number that counts up, with a ring", include_str!("../scenes/number.html")),
    ("steps", "three steps that arrive one after another", include_str!("../scenes/steps.html")),
    ("compare", "the old way and the new way, split across the frame", include_str!("../scenes/compare.html")),
    ("chat", "a message and its answer, typed like a chat", include_str!("../scenes/chat.html")),
    ("product", "a screen of your product in a phone", include_str!("../scenes/product.html")),
    ("quote", "a sentence from a person, word by word", include_str!("../scenes/quote.html")),
    ("list", "a checklist whose ticks draw themselves", include_str!("../scenes/list.html")),
    ("chart", "a line that draws itself over time", include_str!("../scenes/chart.html")),
    ("close", "the ending: a logo, one line and where to go", include_str!("../scenes/close.html")),
];

const STYLES: [(&str, &str, &str); 3] = [
    ("bright", "white and one strong colour, for apps and services", include_str!("../styles/bright.html")),
    ("paper", "warm paper, one drawn object that stays and changes, for food, craft and how-to", include_str!("../styles/paper.html")),
    ("poster", "huge words on loud colours, for events, sales and openings", include_str!("../styles/poster.html")),
];

fn gallery() -> String {
    let all: Vec<String> = SCENES.iter().enumerate().map(|(i, s)| if i == 0 { s.2.to_string() } else { s.2.replacen("<scene ", &format!("<scene enter=\"{}\" ", if s.0 == "close" { "grow #tip 0.6s" } else { ["fade 0.4s", "push 0.5s", "lift 0.6s", "wipe 0.6s", "zoom 0.6s"][i % 5] }), 1) }).collect();
    include_str!("../scenes/film.html").replace("<!-- scenes -->", all.join("\n").trim_end())
}

struct Args {
    files: Vec<String>,
    json: bool,
    big: bool,
    draft: bool,
    small: bool,
    captions: Option<String>,
    close: Option<(u64, bool)>,
    reason: Option<String>,
    light: bool,
    blur: bool,
    tune: bool,
    at: Vec<f64>,
    out: Option<String>,
    size: Option<(u32, u32)>,
    format: String,
    part: Option<(usize, usize)>,
    set: Vec<(String, String)>,
    data: Option<String>,
    row: Option<usize>,
    live: bool,
    answers: Option<String>,
    film: Option<usize>,
    on: Option<String>,
    token_file: Option<String>,
    pieces: Option<String>,
    fill: bool,
    around: Option<f64>,
    over: f64,
    marks: bool,
    languages: Option<String>,
    language: Option<String>,
    all: bool,
    keep: Option<String>,
    back: bool,
    state: bool,
}

fn args() -> Result<Args, String> {
    let mut a = Args { files: vec![], json: false, big: false, draft: false, small: false, captions: None, close: None, reason: None, light: false, blur: true, tune: true, at: vec![], out: None, size: None, format: "mp4".into(), part: None, set: vec![], data: None, row: None, live: false, answers: None, film: None, on: None, token_file: None, pieces: None, fill: false, around: None, over: 1.0, marks: false, languages: None, language: None, all: false, keep: None, back: false, state: false };
    let mut it: std::collections::VecDeque<String> = std::env::args().skip(2).collect();
    while let Some(raw) = it.pop_front() {
        let x = if raw.starts_with("--") {
            if let Some((flag, val)) = raw.split_once('=') {
                if steps::SWITCHES.contains(&flag) {
                    return Err(format!("{flag} is a switch and takes no value (got \"{val}\")"));
                }
                it.push_front(val.to_string());
                flag.to_string()
            } else {
                raw
            }
        } else {
            raw
        };
        match x.as_str() {
            "--json" => a.json = true,
            "--big" => a.big = true,
            "--live" => a.live = true,
            "--answers" => a.answers = Some(it.pop_front().ok_or("--answers needs a file, like --answers a.json")?),
            "--fill" => a.fill = true,
            "--token-file" => a.token_file = Some(it.pop_front().ok_or("--token-file needs a file that holds the token")?),
            "--pieces" => a.pieces = Some(it.pop_front().ok_or("--pieces needs numbers, like --pieces 3,7-9")?),
            "--film" => a.film = Some(it.pop_front().and_then(|v| v.parse().ok()).ok_or("--film needs a number, like --film 2")?),
            "--on" => a.on = Some(it.pop_front().ok_or("--on needs an id or words, like --on '#cup' or --on 'Order by 11'. For render it needs machines, like --on render1,192.168.1.20")?),
            "--around" => a.around = Some(it.pop_front().and_then(|v| v.trim_end_matches('s').parse().ok()).ok_or("--around needs a time in seconds, like --around 3.2")?),
            "--over" => a.over = it.pop_front().and_then(|v| v.trim_end_matches('s').parse().ok()).filter(|v| *v > 0.0).ok_or("--over needs a length in seconds, like --over 0.5")?,
            "--marks" => a.marks = true,
            "--all" => a.all = true,
            "--languages" => a.languages = Some(it.pop_front().ok_or("--languages needs a .csv file with one column for each language, like --languages words.csv")?),
            "--language" => a.language = Some(it.pop_front().ok_or("--language needs one language of the words file, like --languages words.csv --language de")?),
            "--keep" => a.keep = Some(it.pop_front().ok_or("--keep needs what must stay as it is, like --keep '#jar, scene proof'")?),
            "--back" => a.back = true,
            "--state" => a.state = true,
            "--draft" => a.draft = true,
            "--small" => a.small = true,
            "--captions" => a.captions = Some(it.pop_front().filter(|v| v == "srt" || v == "vtt").ok_or("--captions needs the kind of subtitle file: render film.html -o film.mp4 --captions srt, or vtt")?),
            "--done" | "--not-done" => {
                let n = it.pop_front().and_then(|v| v.parse().ok()).ok_or(format!("{x} needs the number of a note, like {x} 3"))?;
                if a.close.is_some() {
                    return Err("one note at a time, with its own --reason".into());
                }
                a.close = Some((n, x == "--done"));
            }
            "--reason" => a.reason = Some(it.pop_front().ok_or("--reason needs words, like --reason \"now 72 px\"")?),
            "--light" => a.light = true,
            "--threads" => {
                it.pop_front().and_then(|v| threads(&v)).ok_or(THREADS)?;
            }
            "--no-blur" => a.blur = false,
            "--no-music" => a.tune = false,
            "--at" => {
                let v = it.pop_front().ok_or("--at needs a time in seconds")?;
                a.at = v.split(',').map(moment).collect::<Result<_, _>>()?;
            }
            "--size" => {
                let v = it.pop_front().ok_or("--size needs a size, like --size 1080x1080")?;
                a.size = Some(v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or(format!("\"{v}\" is not a size. Use 1080x1080"))?);
            }
            "--format" => {
                a.format = it.pop_front().ok_or("--format needs mp4, webm or mov")?;
                if !["mp4", "webm", "mov"].contains(&a.format.as_str()) {
                    return Err(format!("\"{}\" is not a video format here. Use mp4, webm or mov", a.format));
                }
            }
            "--part" => {
                let v = it.pop_front().ok_or("--part needs a share of the work, like --part 1/4")?;
                a.part = Some(v.split_once('/').and_then(|(k, n)| Some((k.parse().ok()?, n.parse().ok()?))).filter(|(k, n): &(usize, usize)| *k >= 1 && k <= n).ok_or(format!("\"{v}\" is not a share. Use --part 1/4"))?);
            }
            "--set" => {
                let v = it.pop_front().ok_or("--set needs name=value, like --set city=Lahore")?;
                let (k, v) = v.split_once('=').ok_or(format!("\"{v}\" has no =. Use --set city=Lahore"))?;
                a.set.push((k.trim().to_string(), v.to_string()));
            }
            "--data" => a.data = Some(it.pop_front().ok_or("--data needs a .csv or .json file with one row for each film")?),
            "--row" => a.row = Some(it.pop_front().and_then(|v| v.parse().ok()).filter(|n| *n >= 1).ok_or("--row needs the number of a row, from 1")?),
            "-o" | "--out" => a.out = Some(it.pop_front().ok_or("-o needs a file name")?),
            x if x.starts_with('-') => return Err(steps::no_option(x)),
            _ => a.files.push(x),
        }
    }
    Ok(a)
}

fn rows(file: &str) -> Result<Vec<Vec<(String, String)>>, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
    if file.to_ascii_lowercase().ends_with(".json") {
        let all: Vec<serde_json::Map<String, serde_json::Value>> = serde_json::from_str(&text).map_err(|e| format!("{file} must be a list of objects, like [{{\"name\": \"Ada\"}}]: {e}"))?;
        return Ok(all.into_iter().map(|o| o.into_iter().map(|(k, v)| (k, v.as_str().map_or(v.to_string(), str::to_string))).collect()).collect());
    }
    let lines = truth::cells(&text);
    let head = lines.first().cloned().ok_or(format!("{file} is empty. The first line names the columns"))?;
    Ok(lines[1..].iter().map(|l| head.iter().zip(l).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()).collect())
}

fn named(to: &str, row: &[(String, String)], stem: &str, n: usize, end: &str) -> Result<String, String> {
    if to.contains('{') {
        return Ok(row.iter().fold(to.to_string(), |o, (k, v)| o.replace(&format!("{{{k}}}"), &v.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect::<String>())));
    }
    if Path::new(to).extension().is_some() {
        return Err(format!("with --data, -o is a folder, or a name with a column in it like -o out/{{name}}.{end}"));
    }
    Ok(Path::new(to).join(format!("{stem}-{}.{end}", n + 1)).to_string_lossy().to_string())
}

fn tongue_rows(a: &Args, file: &str, end: &str) -> Result<Vec<(String, Vec<(String, String)>, String)>, String> {
    let words = a.languages.as_deref().ok_or("--language belongs to --languages: postyframes still film.html --languages words.csv --language de")?;
    if a.data.is_some() {
        return Err("--languages and --data do not go together. Put the texts of one row in --set name=value".into());
    }
    let sheet = tongues::open(words)?;
    let which = match &a.language {
        Some(l) => vec![sheet.languages.iter().find(|x| x.eq_ignore_ascii_case(l)).ok_or(format!("{words} has no language \"{l}\". It has: {}", sheet.languages.join(", ")))?.clone()],
        None => sheet.languages.clone(),
    };
    let to = a.out.clone().unwrap_or(".".into());
    let single = a.language.is_some() && Path::new(&to).extension().is_some();
    if !single && !to.contains("{lang}") && Path::new(&to).extension().is_some() {
        return Err(format!("with --languages, -o is a folder, or a name with {{lang}} in it like -o out/film-{{lang}}.{end}"));
    }
    let stem = Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string());
    which.into_iter().map(|l| {
        let out = if single { to.clone() } else if to.contains("{lang}") { to.replace("{lang}", &l) } else { Path::new(&to).join(format!("{stem}-{l}.{end}")).to_string_lossy().to_string() };
        Ok((l.clone(), sheet.column(&l)?, out))
    }).collect()
}

fn tasks(a: &Args, end: &str) -> Result<Vec<farm::Task>, String> {
    let file = a.files.first().ok_or("which film? Give the .html file")?;
    if a.languages.is_some() || a.language.is_some() {
        return Ok(tongue_rows(a, file, end)?.into_iter().map(|(l, row, out)| farm::Task { file: file.clone(), values: row.iter().cloned().chain(a.set.clone()).collect(), out, way: stale::Way { file: a.languages.clone(), language: Some(l), ..way(a) }, row }).collect());
    }
    let stem = |f: &str| Path::new(f).file_stem().map_or("film".to_string(), |s| s.to_string_lossy().to_string());
    if let Some(data) = &a.data {
        let all = rows(data)?;
        if all.is_empty() || a.row.is_some_and(|n| n > all.len()) {
            return Err(format!("{data} has {} rows under its first line", all.len()));
        }
        let to = a.out.clone().unwrap_or(".".into());
        let names = stale::row_names(&all);
        let list = all.iter().enumerate().filter(|(n, _)| a.row.is_none_or(|r| r == n + 1)).map(|(n, row)| {
            let out = if a.row.is_some() && !to.contains('{') && Path::new(&to).extension().is_some() { to.clone() } else { named(&to, row, &stem(file), n, end)? };
            let way = stale::Way { file: Some(data.clone()), row: Some(names[n].clone()), ..way(a) };
            Ok(farm::Task { file: file.clone(), values: row.iter().cloned().chain(a.set.clone()).collect(), out, way, row: row.clone() })
        });
        let list: Vec<farm::Task> = list.collect::<Result<_, String>>()?;
        let mut seen = std::collections::HashSet::new();
        if let Some(t) = list.iter().find(|t| !seen.insert(&t.out)) {
            return Err(format!("two rows would write {}. Use a column in -o that is different in every row", t.out));
        }
        return Ok(list);
    }
    if a.files.len() == 1 {
        return Ok(vec![farm::Task { file: file.clone(), values: a.set.clone(), out: a.out.clone().unwrap_or(format!("film.{end}")), way: way(a), row: vec![] }]);
    }
    let dir = PathBuf::from(a.out.as_deref().unwrap_or("."));
    if dir.extension().is_some() {
        return Err("with several films, -o is a folder. Each film keeps its own name".into());
    }
    Ok(a.files.iter().map(|f| farm::Task { file: f.clone(), values: a.set.clone(), out: dir.join(format!("{}.{end}", stem(f))).to_string_lossy().to_string(), way: way(a), row: vec![] }).collect())
}

fn show(p: &Problem) -> String {
    let time = p.time.map_or(String::new(), |(a, b)| if b - a < 0.005 { format!(" at {a:.2}s") } else { format!(" {a:.2}s–{b:.2}s") });
    format!("{} {} [{}{}] {}", if p.error { "error  " } else { "warning" }, p.code, p.place, time, p.text)
}

fn report(list: &[Problem], json: bool, head: &str, more: &[(&str, &[String])]) {
    let errors = list.iter().filter(|p| p.error).count();
    if json {
        let items: Vec<_> = list.iter().map(|p| json!({"level": if p.error { "error" } else { "warning" }, "code": p.code, "where": p.place, "from": p.time.map(|t| (t.0 * 100.0).round() / 100.0), "to": p.time.map(|t| (t.1 * 100.0).round() / 100.0), "message": p.text})).collect();
        let mut all = json!({"ok": errors == 0, "errors": errors, "warnings": list.len() - errors, "problems": items});
        more.iter().for_each(|(k, v)| all[*k] = json!(v));
        println!("{all}");
        return;
    }
    list.iter().for_each(|p| println!("{}", show(p)));
    let n = list.len() - errors;
    println!("{head}: {errors} error{}, {n} warning{} in what can be measured", if errors == 1 { "" } else { "s" }, if n == 1 { "" } else { "s" });
    if n > 0 {
        println!("A viewer notices what a warning names. Fix each one, unless the brief asks for exactly that.");
    }
}

fn open(path: &str, json: bool, size: Option<(u32, u32)>) -> Result<Option<Film>, String> {
    beat::now(format!("reading {path}"));
    let (film, problems) = film::load(Path::new(path), size)?;
    if problems.is_empty() {
        render::suit(&film);
        world::chip::choose(!render::glass(&film));
        return Ok(Some(film));
    }
    report(&problems, json, "The film can't be read yet", &[]);
    if !json {
        chapter_3d(path, size);
    }
    Ok(None)
}

fn chapter_3d(path: &str, size: Option<(u32, u32)>) {
    if film::source(Path::new(path), size).is_ok_and(|s| s.contains("<world")) {
        println!("3D: `postyframes guide 3d` is the chapter about <world>, `postyframes schema 3d` lists its tags");
    }
}

fn read(film: &Film) -> (String, bool, [Option<(String, f64, f64)>; 2]) {
    let frame = vello_cpu::kurbo::Rect::new(0.0, 0.0, film.w as f64, film.h as f64);
    let short = film.w.min(film.h) as f64;
    let mut lines: Vec<((usize, usize, usize), String, f64, f64, f64, f64)> = vec![];
    let mut plain: std::collections::HashSet<(usize, usize, usize)> = Default::default();
    let mut busy: Vec<(f64, usize, bool)> = vec![];
    let mut passing: std::collections::BTreeMap<(usize, usize, usize), (f64, f64, brief::Passing)> = Default::default();
    let step = 0.1;
    let mut t = 0.0;
    while t < film.end() {
        let shot = draw::shot(film, t);
        let mut now: Vec<((usize, usize, usize), String, f64, f64)> = vec![];
        for (i, f) in shot.facts.iter().enumerate() {
            let n = &film.scenes[f.scene].nodes[f.node];
            for (k, _) in f.letters.iter().enumerate().filter(|(_, l)| !draw::unreadable(**l, short)) {
                plain.insert((f.scene, f.node, f.words.get(k).map_or(usize::MAX, |w| w.0)));
            }
            match &n.kind {
                Kind::Text(x) if f.opacity > 0.3 && !f.ink.is_empty() && spot::stands(film, &shot, i) => {
                    let live = n.text(t - film.scenes[f.scene].start).unwrap_or(x);
                    let part = spot::shares(film, &shot, i, live);
                    if let Some(part) = part.as_ref().filter(|p| p.iter().any(|w| w.2 > 0.5)) {
                        let own = passing.entry((f.scene, f.node, usize::MAX)).or_insert((t, 0.0, Default::default()));
                        own.1 += step;
                        own.2.add(&live.words, t, part);
                    }
                    let said = part.map_or(x.words.clone(), |p| spot::kept(&live.words, p.into_iter().map(|w| (w.0, w.1, w.2 > 0.5))));
                    now.push(((f.scene, f.node, usize::MAX), said, x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale, f.ink.iter().copied().reduce(|a, b| a.union(b)).map_or(0.0, |r| r.area())));
                }
                Kind::Drawing(d) => {
                    for w in f.words.iter().filter(|w| w.3 > 0.3 && w.1.intersect(frame).area() > w.1.area() * 0.5 && spot::open(film, &shot, i, w.1) > 0.5) {
                        if let Some(said) = &d.pieces[w.0].word {
                            now.push(((f.scene, f.node, w.0), said.0.clone(), w.2, w.1.area()));
                        }
                    }
                }
                _ => {}
            }
        }
        busy.push((t, now.iter().map(|n| lang::words(&n.1).into_iter().filter(|w| w.chars().any(lang::close_script) || w.chars().filter(|c| c.is_alphabetic()).count() > 1).count()).sum(), now.iter().any(|n| n.1.chars().any(char::is_alphanumeric))));
        for (key, said, size, area) in now {
            let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
            if said.is_empty() {
                continue;
            }
            match lines.iter_mut().find(|l| l.0 == key) {
                Some(l) => {
                    (l.3, l.4, l.5) = (l.3 + step, l.4.max(size), l.5.max(area));
                    if said.len() > l.1.len() && said.contains(&l.1) {
                        (l.1, l.2, l.3) = (said, t, step);
                    }
                }
                None => lines.push((key, said, t, step, size, area)),
            }
        }
        t = busy.len() as f64 * step;
    }
    let mut out = String::new();
    let mut fine = true;
    let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut singly: std::collections::HashSet<(usize, usize, usize)> = Default::default();
    for l in lines.iter_mut() {
        if let Some((from, held, p)) = passing.get(&l.0) {
            let all = tidy(&p.said());
            if all.len() > l.1.len() {
                (l.1, l.2, l.3) = (all, *from, *held);
                singly.insert(l.0);
            }
        }
    }
    for (key, said, at, held, size, _) in &lines {
        let count = said.split_whitespace().count() as f64;
        let need = if lang::foreign(&film.lang, said) { lang::time(&film.lang, said) } else { 0.3 + 0.25 * count }.max(0.8);
        let mut notes = vec![];
        if *held + 0.05 < need {
            notes.push(format!("needs {need:.1} s to be read"));
        }
        let (least, good) = check::legible(short, false);
        if *size < least {
            notes.push(format!("{size:.0} px is too small on a phone, use {good:.0} px or more"));
        }
        if *held >= 0.5 && !plain.contains(key) {
            notes.push("its letters are pressed so thin that nobody can read them".to_string());
        }
        fine &= notes.is_empty();
        out += &format!("{}  \"{}\" from {at:.1} s, on screen {held:.1} s, {size:.0} px{}{}\n", if notes.is_empty() { "ok     " } else { "warning" }, said.chars().take(48).collect::<String>(), if singly.contains(key) { ", shown word by word in a moving box, never whole" } else { "" }, if notes.is_empty() { String::new() } else { format!(": {}", notes.join("; ")) });
    }
    if let Some((at, most, _)) = busy.iter().copied().max_by_key(|b| b.1).filter(|b| b.1 > 14) {
        fine = false;
        out += &format!("warning  {most} words are on screen together at {at:.1} s: a viewer reads about 4 words a second, show fewer at once\n");
    }
    if lines.is_empty() {
        out += "This film has no words to read.\n";
    }
    let mut gaps: Vec<(f64, f64)> = vec![];
    for (k, b) in busy.iter().enumerate().filter(|(_, b)| !b.2) {
        match gaps.last_mut() {
            Some(g) if k > 0 && !busy[k - 1].2 => g.1 = (b.0 + step).min(film.end()),
            _ => gaps.push((b.0, (b.0 + step).min(film.end()))),
        }
    }
    let voice = |a: f64, b: f64| film.said.iter().any(|w| w.1 < b - 0.1 && w.2 > a + 0.1);
    if let Some((a, b)) = gaps.iter().copied().max_by(|x, y| (x.1 - x.0).total_cmp(&(y.1 - y.0)).then(y.0.total_cmp(&x.0))).filter(|g| g.1 - g.0 > 0.25 && !lines.is_empty()) {
        out += &format!("longest time without words on screen: {:.1} s, from {a:.1} to {b:.1} s{}\n", b - a, if voice(a, b) { ", and the voice speaks in it" } else { "" });
    } else if !lines.is_empty() {
        out += "there are words on screen all the time\n";
    }
    let talks: Vec<bool> = film.scenes.iter().map(|s| s.nodes.iter().any(|n| matches!(&n.kind, Kind::Clip(c) if c.shot.as_ref().is_some_and(|x| x.volume.is_some_and(|v| v > 0.0))) && n.rect.intersect(frame).area() > frame.area() * 0.6)).collect();
    let under = |k: &(usize, usize, usize)| talks[k.0] && film.scenes[k.0].nodes[k.1].parents.iter().any(|p| film.scenes[k.0].nodes[*p].label == ".pf-caps");
    let last = lines.iter().filter(|l| !under(&l.0)).filter(|l| l.1.chars().filter(|c| c.is_alphabetic()).count() > 1 && l.2 + l.3 >= film.end() - 0.6).max_by(|a, b| a.4.total_cmp(&b.4)).filter(|l| lines.len() > 1 && l.5 < film.w as f64 * film.h as f64 * 0.08).map(|l| (l.1.clone(), l.2, l.4));
    let open = lines.iter().filter(|l| !under(&l.0)).filter(|l| l.1.chars().filter(|c| c.is_alphabetic()).count() > 1 && l.2 <= 1.0).max_by(|a, b| a.4.total_cmp(&b.4)).map(|l| (l.1.clone(), l.2, l.4));
    let same = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let name = film.name.clone().map(|n| (n, "the name")).or(last.as_ref().map(|l| (l.0.clone(), "the closing words")));
    if let Some((name, what)) = name.filter(|n| !same(&n.0).is_empty()) {
        let short: String = name.chars().take(48).collect();
        let first = lines.iter().filter(|l| same(&l.1).contains(&same(&name))).map(|l| l.2).reduce(f64::min);
        let heard = sound::span(&film.said, &name).map_or(String::new(), |s| format!(". The voice says {} at {:.1} s", if what == "the name" { "it" } else { "them" }, s.0));
        out += &match first {
            Some(t) => format!("{what} \"{short}\" first {} at {t:.1} s of {:.1} s{heard}\n", if what == "the name" { "comes" } else { "come" }, film.dur),
            None => format!("{what} \"{short}\" {} never on screen as words{heard}\n", if what == "the name" { "is" } else { "are" }),
        };
    }
    (out, fine, [last, open])
}

fn squeeze(l: Option<&(f64, f64)>) -> String {
    l.and_then(|l| draw::pressed(*l)).map_or(String::new(), |p| format!(", pressed {:.0}× {}", p.0, p.1))
}

fn sited(file: &str, page: Option<&str>, out: &str, tune: bool) -> Result<bool, String> {
    if Path::new(out).exists() {
        return Err(format!("{out} is already there. Give another name with -o, or remove it first"));
    }
    let home = Path::new(out).parent().unwrap_or(Path::new("")).to_path_buf();
    let shelf = std::iter::once(home.join("site")).chain((2..).map(|n| home.join(format!("site-{n}")))).find(|p| !p.exists()).unwrap_or_default();
    let made = match page {
        Some(text) => site::read(file, text, Path::new(out), &shelf, &Default::default()),
        None => fetch::page(&fetch::Curl, file, &shelf).and_then(|(text, links, said)| {
            print!("{said}");
            site::read(&shelf.join("page.html").to_string_lossy(), &text, Path::new(out), &shelf, &links)
        }),
    };
    let made = made.inspect_err(|_| if page.is_none() && shelf.join("page.html").exists() { let _ = std::fs::remove_dir_all(&shelf); })?;
    let offer = |why: &str| music::offer(file, &made.mood, made.secs, Path::new(out), true, why);
    let (whole, heard) = if !tune {
        (made.film.clone(), "  no music, as asked\n".to_string())
    } else if page.is_some() {
        (made.film.clone(), offer(""))
    } else if made.loud {
        (made.film.clone(), "  no music: the page has its own sound\n".to_string())
    } else {
        let link = shelf.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
        film::room_for(Path::new(out))?;
        std::fs::write(out, &made.film).map_err(|e| format!("can't write {out}: {e}"))?;
        let found = music::under(file, &made.mood, made.secs, &shelf, &link);
        let later = found.as_ref().err().map(|why| offer(why)).filter(|o| !o.is_empty());
        let (whole, said) = music::into_film(&made.film, found);
        (whole, later.unwrap_or(said))
    };
    film::room_for(Path::new(out))?;
    std::fs::write(out, &whole).map_err(|e| format!("can't write {out}: {e}"))?;
    past::start(Path::new(out), &if page.is_some() { Path::new(file).to_path_buf() } else { shelf.join("page.html") });
    print!("{}{heard}Wrote {out}. Its words, colours, pictures and music stand at the top of the file: change them there.\n", made.said);
    println!("Next: postyframes check {out}, look at it with postyframes sheet {out}, then postyframes render {out} -o film.mp4");
    Ok(true)
}

fn glance(film: &Film, t: f64) -> Result<String, String> {
    let t = t.clamp(0.0, film.dur - 0.01);
    let (w, h) = (film.w as usize, film.h as usize);
    let px = render::over_grey(draw::Canvas::new(film).average(film, t, 1, 0.0));
    let at = |x: usize, y: usize| [px[(y * w + x) * 4], px[(y * w + x) * 4 + 1], px[(y * w + x) * 4 + 2]];
    let mut seen: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for y in (0..h).step_by(6) {
        for x in (0..w).step_by(6) {
            *seen.entry(at(x, y).map(|v| v / 16)).or_default() += 1;
        }
    }
    let ground = seen.iter().max_by_key(|x| x.1).map_or([8; 3], |x| x.0.map(|v| v * 16 + 8));
    let cols = if w > h { 32 } else if w == h { 22 } else { 14 };
    let cell = w as f64 / cols as f64;
    let rows = ((h as f64 / (cell * 2.0)).round() as usize).max(4);
    let tall = h as f64 / rows as f64;
    let mut map = vec![vec!['.'; cols]; rows];
    let mut full = 0;
    for (r, row) in map.iter_mut().enumerate() {
        for (c, spot) in row.iter_mut().enumerate() {
            let (mut n, mut hit) = (0, 0);
            for y in ((r as f64 * tall) as usize..(((r + 1) as f64 * tall) as usize).min(h)).step_by(4) {
                for x in ((c as f64 * cell) as usize..(((c + 1) as f64 * cell) as usize).min(w)).step_by(4) {
                    n += 1;
                    hit += usize::from((0..3).any(|i| (at(x, y)[i] as i32 - ground[i] as i32).abs() > 28));
                }
            }
            let share = hit as f64 / n.max(1) as f64;
            *spot = if share < 0.06 { '.' } else if share < 0.45 { ':' } else { '#' };
            full += usize::from(share >= 0.06);
        }
    }
    let shot = draw::shot(film, t);
    let mut legend = vec![];
    for f in &shot.facts {
        let n = &film.scenes[f.scene].nodes[f.node];
        let size = if let Kind::Text(x) = &n.kind { x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale } else { 0.0 };
        let Some(ink) = f.ink.iter().copied().reduce(|a, b| a.union(b)).filter(|_| size > 0.0 && f.opacity > 0.3) else { continue };
        if legend.len() >= 26 || ink.x1 < 0.0 || ink.y1 < 0.0 || ink.x0 > w as f64 || ink.y0 > h as f64 {
            continue;
        }
        let letter = (b'A' + legend.len() as u8) as char;
        for (r, row) in map.iter_mut().enumerate() {
            for (c, spot) in row.iter_mut().enumerate() {
                let (x, y) = ((c as f64 + 0.5) * cell, (r as f64 + 0.5) * tall);
                if x >= ink.x0 - cell * 0.5 && x <= ink.x1 + cell * 0.5 && y >= ink.y0 - tall * 0.5 && y <= ink.y1 + tall * 0.5 {
                    *spot = letter;
                }
            }
        }
        let edge = ink.x0.min(ink.y0).min(w as f64 - ink.x1).min(h as f64 - ink.y1);
        legend.push(format!("{letter} {} {:.0}px{}", n.label, size, if edge < w.min(h) as f64 * 0.03 { ", at the edge" } else { "" }));
    }
    let side = |from: usize, to: usize, across: bool| {
        let cells: Vec<char> = if across { map.iter().flat_map(|r| r[from..to].to_vec()).collect() } else { map[from..to].concat() };
        cells.iter().filter(|c| **c != '.').count() as f64 / cells.len().max(1) as f64
    };
    let mut empty = vec![];
    for (name, share) in [("left third", side(0, cols / 3, true)), ("right third", side(cols - cols / 3, cols, true)), ("top third", side(0, rows / 3, false)), ("bottom third", side(rows - rows / 3, rows, false))] {
        if share < 0.05 {
            empty.push(name);
        }
    }
    let body: String = map.iter().map(|r| r.iter().collect::<String>() + "\n").collect();
    Ok(format!("{t:.1} s  {:.0}% of the frame is used{}\n{body}{}\n", full as f64 / (rows * cols) as f64 * 100.0, if empty.is_empty() { String::new() } else { format!(", empty: {}", empty.join(", ")) }, if legend.is_empty() { "no words".to_string() } else { legend.join("  ") }))
}

fn used(full: &image::RgbaImage) -> f64 {
    busy(full)[0]
}

fn busy(full: &image::RgbaImage) -> Vec<f64> {
    let k = 540.0 / full.width().max(full.height()) as f64;
    let (w, h) = (((full.width() as f64 * k).round() as u32).max(24), ((full.height() as f64 * k).round() as u32).max(24));
    let grey = image::DynamicImage::ImageRgba8(small::shrink(full, w, h)).to_luma8();
    let edge = |x: u32, y: u32| {
        let v = grey.get_pixel(x, y).0[0] as i32;
        (x + 1 < w && (grey.get_pixel(x + 1, y).0[0] as i32 - v).abs() > 12) || (y + 1 < h && (grey.get_pixel(x, y + 1).0[0] as i32 - v).abs() > 12) || (x > 0 && (grey.get_pixel(x - 1, y).0[0] as i32 - v).abs() > 12) || (y > 0 && (grey.get_pixel(x, y - 1).0[0] as i32 - v).abs() > 12)
    };
    let mut busy = [0u64; 3];
    for r in 0..12 {
        for c in 0..12 {
            let (x0, x1, y0, y1) = (c * w / 12, (c + 1) * w / 12, r * h / 12, (r + 1) * h / 12);
            let edges = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|(x, y)| edge(*x, *y)).count();
            if edges as f64 >= 0.01 * ((x1 - x0) * (y1 - y0)) as f64 {
                let k = (r * 12 + c) as usize;
                busy[k / 48] |= 1 << (k % 48);
            }
        }
    }
    let all: u32 = busy.iter().map(|b| b.count_ones()).sum();
    vec![all as f64 / 144.0, busy[0] as f64, busy[1] as f64, busy[2] as f64]
}

fn tiles(film: &Film, (columns, (wide, high)): (usize, (u32, u32)), all: &[image::RgbaImage], times: &[f64]) -> image::RgbaImage {
    let rows = all.len().div_ceil(columns) as u32;
    let mut page = image::RgbaImage::from_pixel(columns as u32 * (wide + 8) + 8, rows * (high + 8) + 8, image::Rgba([128, 128, 128, 255]));
    for (i, small) in all.iter().enumerate() {
        image::imageops::replace(&mut page, small, (8 + (i % columns) as u32 * (wide + 8)) as i64, (8 + (i / columns) as u32 * (high + 8)) as i64);
    }
    let marks: String = times.iter().enumerate().filter(|(_, t)| midway::all(film, render::MIDS).iter().any(|m| (m.t - **t).abs() < 0.6 / film.fps as f64)).map(|(i, t)| {
        see::label((8 + (i % columns) as u32 * (wide + 8) + 4) as f64, (8 + (i / columns) as u32 * (high + 8) + high.saturating_sub(22)) as f64, 140.0, 13.0, "", &format!("{t:.1} s, in a change")).replace("width: 140px", "width: auto; padding: 2px 6px; background: #000000")
    }).collect();
    if !marks.is_empty() {
        let _ = see::overlay(&mut page, &marks);
    }
    page
}

fn page(film: &Film, times: &[f64]) -> Result<(image::RgbaImage, f64), String> {
    let (wide, high) = render::tile(film, times.len());
    let mut canvas = draw::Canvas::new(film);
    let (mut fill, mut all) = (0.0, vec![]);
    for t in times {
        let px = render::over_grey(canvas.average(film, t.min(film.dur - 0.01), 1, 0.0));
        let full = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
        let cells = busy(&full);
        let part = if check::pictured(film, &draw::shot(film, t.min(film.dur - 0.01)).facts) { 1.0 } else { cells[0] };
        memo::put(found::mark(film, t.min(film.dur - 0.01)), &cells);
        fill += part / times.len().max(1) as f64;
        all.push(image::imageops::resize(&full, wide, high, image::imageops::FilterType::Triangle));
    }
    Ok((tiles(film, (render::columns(film, times.len()), (wide, high)), &all, times), fill))
}

fn numbered(list: &[Problem]) {
    list.iter().enumerate().for_each(|(i, p)| println!("{}  {}", i + 1, show(p)));
}

fn keep(film: &str, command: &str) -> PathBuf {
    let film = Path::new(film);
    let home = film.parent().unwrap_or(Path::new("")).join(".postyframes");
    home.join(format!("{}-{command}.txt", film.file_stem().map_or("film".into(), |s| s.to_string_lossy())))
}

fn check_one(file: &str, json: bool, size: Option<(u32, u32)>, number: bool, quiet: bool) -> Result<Option<(Film, bool, Vec<Problem>)>, String> {
    let Some(film) = open(file, json, size)? else { return Ok(None) };
    beat::now(format!("checking every frame of {file}"));
    let _small = clip::Small::on();
    memo::open(&Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes"), false);
    let src = film::source(Path::new(file), size).ok();
    let wishes = past::text(Path::new(file)).map(|t| past::whole(Path::new(file), &t)).unwrap_or_default();
    let all = found::find(&film, file, src.as_deref(), &wishes, true, None);
    memo::close();
    let (list, fine, took, sheet, line, kept, promised, aside) = (all.told(), all.fine, all.took, all.sheet, all.line, all.kept, film.pledges.len(), all.aside.into_iter().chain(all.unread));
    let n = (film.dur * film.fps as f64).round();
    let times = render::moments(&film);
    if quiet {
        return Ok(Some((film, fine, list)));
    }
    let mut after = past::checked(&film, Path::new(file), size, "check", Some(&list), None);
    after.notes.extend(aside);
    after.notes.extend(film.retired.clone());
    after.notes.extend(seam::line(&film));
    after.notes.extend(vapor::notes(&film, src.as_deref()));
    let cuts = film.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| if let film::Kind::Clip(c) = &n.kind { c.shot.as_ref()?.cut.as_ref()?.0.spared.clone() } else { None });
    for line in cuts {
        if !after.notes.contains(&line) {
            after.notes.push(line);
        }
    }
    let doubts = doubt::lines(&doubt::ask(&film, Path::new(file), &list, true));
    let errors = list.iter().filter(|p| p.error).count();
    let head = format!("{file}: {n} frames checked in {took:.0} ms, film length {:.2} s", film.dur);
    if number {
        numbered(&list);
        println!("{head}: {errors} error{}, {} warning{}", if errors == 1 { "" } else { "s" }, list.len() - errors, if list.len() - errors == 1 { "" } else { "s" });
        after.notes.iter().for_each(|n| println!("{n}"));
        return Ok(Some((film, fine, list)));
    }
    let asked = review::open(Path::new(file), &film);
    if !json {
        asked.iter().for_each(|n| println!("{n}"));
    }
    report(&list, json, &head, &[("asked_by_the_person", &asked), ("notes", &after.notes), ("not_measured", &doubts), ("kept", &kept)]);
    if !json {
        after.notes.iter().for_each(|n| println!("{n}"));
    }
    if !json {
        kept.iter().for_each(|k| println!("kept    {k}"));
        if promised > 0 {
            println!("Promises: {} of {promised} kept", kept.len());
        }
        let told = tell::tell(&film, &[]);
        let mut hops = false;
        let end: Vec<&str> = told.lines().skip_while(|l| !l.is_empty()).filter(|l| {
            hops = (hops || l.starts_with("Up and down again")) && !l.is_empty();
            !hops && !l.is_empty()
        }).collect();
        println!("Movement: {}", end.join(" ").replace("Something moves during ", "moving ").replace(" of the film.", ";").replace(" things enter: ", " enter, ").replace(" only fade in, ", " fade only, ").replace(" appear with no movement.", " with no movement;").replace("Nothing moves: ", "still "));
        if !line.is_empty() {
            println!("{line} {file}");
        }
        owed(&film);
    }
    if !json {
        chapter_3d(file, size);
    }
    if let Some((p, _)) = sheet.filter(|_| !json) {
        let home = Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes");
        let to = home.join(format!("{}-sheet.png", Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy())));
        if std::fs::create_dir_all(&home).is_ok() && tidy::overview(image::DynamicImage::ImageRgba8(p).to_rgb8(), &to).is_ok() {
            println!("Sheet: {}  ({} s, left to right, then down)", to.display(), times.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(" "));
        }
    }
    if !json && !doubts.is_empty() {
        println!("Not measured, only a look answers:\n{}\nAll in one picture: `postyframes doubts {file} -o doubts.png`", doubts.join("\n"));
    }
    Ok(Some((film, fine, list)))
}

fn render_one(film: &Film, file: &str, out: &str, a: &Args) -> Result<(), String> {
    let start = Instant::now();
    let home = Path::new(file).parent().unwrap_or(Path::new("")).join(".postyframes");
    render::measure(film);
    beat::now(format!("checking {file}"));
    let errors = {
        let _small = clip::Small::on();
        check::check(film).into_iter().filter(|p| p.error).count()
    };
    let d = render::render(film, Path::new(out), &home, &render::Set { blur: a.blur, draft: a.draft, small: a.small, light: a.light, part: a.part, only: None, plain: false })?;
    let why = world::chip::why();
    let way = match d.chip {
        Some(true) => ", 3D by the graphics chip".to_string(),
        Some(false) if !why.is_empty() => format!(", 3D by the processor: {}{why}", if world::chip::fault().is_some() { "the chip stopped, " } else { "" }),
        Some(false) => ", 3D by the processor".into(),
        None => String::new(),
    };
    if let Some((k, n)) = a.part {
        println!("part {k} of {n} is in {}: made {} pieces{way}. When all parts are there, run the same command without --part", home.display(), d.made);
        return Ok(());
    }
    beat::now(format!("comparing {file} with the version before"));
    let after = past::checked(film, Path::new(file), a.size, "render", None, Some(out));
    println!("{out}  {:.1}s of film in {:.2}s. Made {} of {} pieces, drew {} of {} frames{way}", film.dur, start.elapsed().as_secs_f64(), d.made, d.pieces, d.drawn, d.frames);
    beat::now(format!("listening to the sound of {out}"));
    if let Some(w) = if out.ends_with(".gif") { None } else { hear::kept(film) } {
        println!("Sound: {w}");
    }
    if let Some(kind) = &a.captions {
        println!("{}", subs::told(film, Path::new(out), kind));
    }
    owed(film);
    beside(film, out).iter().for_each(|n| println!("{n}"));
    after.notes.iter().for_each(|n| println!("{n}"));
    if std::env::var("PF_TIMES").is_ok() {
        println!("Times: {}", d.times);
        world::screen::times().iter().for_each(|n| println!("{n}"));
    }
    let idle: Vec<&Problem> = film.notes.iter().filter(|p| p.code == "no-effect").collect();
    idle.iter().take(5).for_each(|p| println!("warning no-effect [{}] {}", p.place, p.text));
    if idle.len() > 5 {
        println!("And {} more like this. Run: postyframes check {file}", idle.len() - 5);
    }
    film.notes.iter().filter(|p| p.code == "clear-lost").take(3).for_each(|p| println!("warning clear-lost [{}] {}", p.place, p.text));
    film.notes.iter().filter(|p| p.code == "no-sign").take(3).for_each(|p| println!("error no-sign [{}] {}", p.place, p.text));
    if errors > 0 {
        println!("This film has {errors} error{}. Run: postyframes check {file}", if errors == 1 { "" } else { "s" });
    }
    println!("The sheet shows {} s, left to right, then down. One moment larger: postyframes still {file} --at {:.1} -o a.png", render::moments(film).iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>().join(" "), (film.dur * 5.0).floor() / 10.0);
    println!("Look at the whole film before you hand it over: {}", overview(film, out, &home, d.looks)?.display());
    Ok(())
}

fn help_for(command: &str) -> Option<String> {
    let (list, options) = HELP.split_once("\nOptions: ")?;
    let mut lines: Vec<&str> = vec![];
    let mut on = false;
    for l in list.lines() {
        on = if l.starts_with("  ") && !l.starts_with("   ") { l.split_whitespace().next() == Some(command) } else { on && l.starts_with("      ") };
        if on {
            lines.push(l);
        }
    }
    if command.is_empty() || lines.is_empty() {
        return None;
    }
    let word = |l: &str| l.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').any(|w| w == command);
    let first = options.lines().next().unwrap_or("").split(". ").filter(|s| word(s)).map(str::to_string);
    let more = options.lines().skip(1).filter(|l| word(l)).map(str::to_string);
    lines.extend([""]);
    let mut out = lines.join("\n");
    first.chain(more).for_each(|l| out += &format!("\n{l}"));
    Some(out.trim_end().to_string())
}

fn overview(film: &Film, out: &str, home: &Path, looks: Vec<(f64, render::Look)>) -> Result<PathBuf, String> {
    beat::count(format!("making the overview picture of {out} from finished frames"), 0, looks.len());
    let sheet = home.join(format!("{}-sheet.png", Path::new(out).file_stem().map_or("film".into(), |s| s.to_string_lossy())));
    let layout = render::sheet(film);
    let times: Vec<f64> = looks.iter().map(|l| l.0).collect();
    let whole = tiles(film, layout, &render::stills(film, looks, layout.1)?, &times);
    std::fs::create_dir_all(home).map_err(|e| format!("can't make {}: {e}", home.display()))?;
    film::free(&sheet)?;
    tidy::overview(image::DynamicImage::ImageRgba8(whole).to_rgb8(), &sheet).map_err(|e| format!("can't write {}: {e}", sheet.display()))?;
    Ok(sheet)
}

fn owes(film: &Film) -> Option<String> {
    (!film.credits.is_empty()).then(|| format!("Credits this film owes, for its end or its description: {}", film.credits.join("; ")))
}

fn owed(film: &Film) {
    owes(film).iter().for_each(|n| println!("{n}"));
}

fn beside(film: &Film, out: &str) -> Option<String> {
    if !film.credits.iter().any(|c| c.contains("3D model")) {
        return None;
    }
    let to = Path::new(out).with_extension("credits.txt");
    std::fs::write(&to, film.credits.join("\n") + "\n").ok().map(|_| format!("The credits are also in {}: put them into the description of the video", to.display()))
}

fn quoted(v: &str) -> String {
    if v.chars().all(|c| c.is_alphanumeric() || "=._-/:,+@%".contains(c)) { v.to_string() } else { format!("'{}'", v.replace('\'', "'\\''")) }
}

fn look(a: &Args) -> Result<bool, String> {
    if a.files.is_empty() {
        return Err("which films? Give one or more .html files".into());
    }
    let base = a.out.clone().unwrap_or("look.png".into());
    a.files.iter().for_each(|f| film::ours(Path::new(f)));
    film::picture(&base)?;
    let (mut strips, mut fine, mut broken) = (vec![], true, vec![]);
    for f in &a.files {
        let Some((film, good, list)) = check_one(f, false, a.size, true, false)? else {
            fine = false;
            broken.push(f.as_str());
            fit::end(&keep(f, "look"));
            continue;
        };
        fine &= good;
        if !good {
            broken.push(f);
        }
        let many = a.files.len() > 1;
        let most = if !many { 12 } else if film.w == film.h { 6 } else { 8 };
        let own: Vec<f64> = a.at.iter().map(|t| film.at(*t)).filter(|t| *t < film.dur).collect();
        beat::now(format!("measuring {f}"));
        let seen = see::facts(&film, most, &own, if many { 0 } else { 3 })?;
        if many {
            println!("  moments: {}. Exact numbers for each: postyframes facts {f}", seen.whys.join(" | "));
            seen.text.split_once("\nOutside").inspect(|t| print!("Outside{}", t.1));
        } else {
            print!("\n{}", seen.text);
        }
        let story = see::sheet(&film, &seen, a.big && !many, many)?;
        let marks = if a.at.is_empty() { see::marked(&film, &list, if film.w > film.h { 2 } else { 4 }, |p| !many || p.error || matches!(p.code, "busy" | "crowded" | "off-centre" | "overlap" | "covered" | "face-covered" | "contrast" | "words-over-3d" | "cut-3d" | "cut-start" | "cut-close")) } else { vec![] };
        let far = if film.w > film.h { 744 } else { 368 };
        let boxes = marks.iter().map(|m| see::draw_marks(&film, &list, m, far)).collect::<Result<Vec<_>, _>>()?;
        let more = boxes.first().map_or(0, |b| b.height() + 8);
        let mut strip = image::RgbaImage::from_pixel(story.width(), story.height() + more, image::Rgba([44, 46, 50, 255]));
        image::imageops::replace(&mut strip, &story, 0, 0);
        for (i, b) in boxes.iter().enumerate() {
            image::imageops::replace(&mut strip, b, (8 + i as u32 * (far + 8)) as i64, story.height() as i64);
        }
        if !marks.is_empty() {
            println!("  last row of the picture: boxes with the numbers of the list above, {}", marks.iter().map(|m| format!("{:.2} s ({})", m.t, m.on.iter().map(|o| (o.0 + 1).to_string()).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(", "));
        }
        strips.push(strip);
        past::looked(&film, Path::new(f), &seen.times, a.at.is_empty());
        fit::end(&keep(f, "look"));
    }
    let mut with = String::new();
    a.set.iter().for_each(|(k, v)| with += &format!(" --set {}", quoted(&format!("{k}={v}"))));
    if let Some(d) = &a.data {
        with += &format!(" --data {} --row {}", quoted(d), a.row.unwrap_or(1));
    }
    let next = if broken.is_empty() {
        format!("No errors. If the pictures look right: postyframes render {}{with} -o {}", a.files.join(" "), if let [one] = &a.files[..] { Path::new(one).with_extension("mp4").display().to_string() } else { "out".into() })
    } else {
        format!("Next: fix everything above in one edit, for all films at once. Then look only at what had errors: postyframes look {}{with}", broken.join(" "))
    };
    if strips.is_empty() {
        let old = a.out.clone().unwrap_or("look.png".into());
        if Path::new(&old).exists() {
            println!("No picture was drawn: {old} is from a run before this one");
        }
        println!("{next}");
        return Ok(false);
    }
    let gap = 16;
    let mut pages: Vec<Vec<&image::RgbaImage>> = vec![vec![]];
    for s in &strips {
        let used: u32 = pages[pages.len() - 1].iter().map(|x| x.height() + gap).sum();
        if used > 0 && used + s.height() > 1560 {
            pages.push(vec![]);
        }
        let last = pages.len() - 1;
        pages[last].push(s);
    }
    let many = pages.len();
    for (i, list) in pages.iter().enumerate() {
        let mut page = image::RgbaImage::from_pixel(list.iter().map(|s| s.width()).max().unwrap_or(1520), list.iter().map(|s| s.height() + gap).sum::<u32>(), image::Rgba([44, 46, 50, 255]));
        let mut y = 8;
        for s in list {
            image::imageops::replace(&mut page, *s, 0, y as i64);
            y += s.height() + gap;
        }
        let file = if i == 0 { base.clone() } else { format!("{}-{}.png", base.trim_end_matches(".png"), i + 1) };
        film::free(&file)?;
        image::DynamicImage::ImageRgba8(page).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
        println!("{file}  {} film{}, in this order{}", list.len(), if list.len() == 1 { "" } else { "s" }, if many > 1 { format!(". Picture {} of {many}", i + 1) } else { String::new() });
    }
    println!("{next}");
    if a.files.len() == 1 && a.at.is_empty() {
        println!("Making more films? Write them all first, then look at them together. That is much faster");
    }
    Ok(fine)
}

fn moment(t: &str) -> Result<f64, String> {
    let t = t.trim();
    let bad = || format!("\"{t}\" is not a time. Write seconds, like --at 2.5, --at 500ms or --at end for the last picture");
    if t == "end" {
        return Ok(f64::INFINITY);
    }
    let (n, k) = t.strip_suffix("ms").map_or((t.trim_end_matches('s'), 1.0), |n| (n, 1000.0));
    n.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n / k).ok_or_else(bad)
}

fn way(a: &Args) -> stale::Way {
    stale::Way { size: a.size, set: a.set.clone(), draft: a.draft, small: a.small, blur: a.blur, captions: a.captions.clone(), ..Default::default() }
}

fn spoken(command: &str, a: &Args) -> Result<bool, String> {
    let words = a.languages.as_deref().ok_or("--language belongs to --languages: postyframes still film.html --languages words.csv --language de")?;
    let file = a.files.first().ok_or("which film? Give the .html file")?;
    if a.data.is_some() {
        return Err("--languages and --data do not go together. Put the texts of one row in --set name=value".into());
    }
    let only = a.language.as_deref();
    match command {
        "check" => tongues::check_all(file, words, only, a.size, &a.set, a.json),
        "still" => tongues::stills(file, words, only, a.size, &a.set, &a.at, a.out.as_deref().unwrap_or("languages.png")),
        "render" => {
            let which = tongue_rows(a, file, &a.format)?;
            let mut left = vec![];
            for (l, row, out) in &which {
                let way = stale::Way { file: Some(words.into()), language: Some(l.clone()), ..way(a) };
                let film = match stale::load(Path::new(file), &way, row, &Default::default()) {
                    Ok((film, bad)) if bad.iter().all(|p| !p.error) => film,
                    Ok((_, bad)) => {
                        left.push(format!("{l}: {}", bad.iter().filter(|p| p.error).take(3).map(show).collect::<Vec<_>>().join("\n    ")));
                        continue;
                    }
                    Err(m) => {
                        left.push(format!("{l}: {m}"));
                        continue;
                    }
                };
                if let Some(dir) = Path::new(out).parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
                }
                render_one(&film, file, out, a)?;
                if a.part.is_none() {
                    stale::remember(file, out, &way, row)?;
                }
            }
            left.iter().for_each(|l| println!("not made  {l}"));
            Ok(left.is_empty())
        }
        "captions" => {
            let mut left = 0;
            for (l, row, out) in tongue_rows(a, file, "srt")? {
                let way = stale::Way { file: Some(words.into()), language: Some(l.clone()), ..way(a) };
                let made = stale::load(Path::new(file), &way, &row, &Default::default()).and_then(|(film, bad)| match bad.iter().find(|p| p.error) {
                    Some(p) => Err(show(p)),
                    None => subs::write(&film, &out),
                });
                match made {
                    Ok(m) => println!("{m}"),
                    Err(m) => {
                        println!("not made  {l}: {m}");
                        left += 1;
                    }
                }
            }
            Ok(left == 0)
        }
        _ => Err(format!("--languages works with check, still, render and captions, not with {command}")),
    }
}

fn check_rows(a: &Args) -> Result<bool, String> {
    let data = a.data.as_deref().unwrap_or("");
    let all = rows(data)?;
    if all.is_empty() {
        return Err(format!("{data} has no rows under its first line"));
    }
    let names = stale::row_names(&all);
    let (mut items, mut fine, mut good) = (vec![], true, vec![]);
    let mut same: Vec<(String, Vec<String>)> = vec![];
    for file in &a.files {
        for (n, row) in all.iter().enumerate() {
            let who = if names[n].starts_with('#') { format!("row {}", n + 1) } else { format!("row {} ({})", n + 1, names[n]) };
            let who = if a.files.len() > 1 { format!("{file} {who}") } else { who };
            *film::VALUES.write().map_err(|_| "values")? = row.iter().cloned().chain(a.set.clone()).collect();
            let list = match film::load(Path::new(file), a.size) {
                Err(m) => vec![Problem { error: true, code: "value", text: m, place: "film".into(), time: None }],
                Ok((_, bad)) if bad.iter().any(|p| p.error) => bad,
                Ok(_) => check_one(file, false, a.size, false, true)?.map_or(vec![], |x| x.2),
            };
            let errors = list.iter().filter(|p| p.error).count();
            fine &= errors == 0;
            if a.json {
                items.push(json!({"row": n + 1, "name": names[n], "film": file, "errors": errors, "problems": list.iter().map(|p| json!({"level": if p.error { "error" } else { "warning" }, "code": p.code, "where": p.place, "message": p.text})).collect::<Vec<_>>()}));
                continue;
            }
            if list.is_empty() {
                good.push(who.clone());
            }
            for p in &list {
                let line = show(p);
                match same.iter_mut().find(|s| s.0 == line) {
                    Some(s) => s.1.push(who.clone()),
                    None => same.push((line, vec![who.clone()])),
                }
            }
        }
    }
    let total = all.len() * a.files.len();
    if a.json {
        println!("{}", json!({"ok": fine, "rows": items}));
        return Ok(fine);
    }
    same.sort_by_key(|s| (!s.0.starts_with("error"), s.1.len() == total));
    for (line, who) in &same {
        let more = who.len().saturating_sub(6);
        println!("{}: {line}", if total > 1 && who.len() == total { format!("all {total} rows") } else { format!("{}{}", who[..who.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }) });
    }
    let bad: std::collections::BTreeSet<&String> = same.iter().filter(|s| s.0.starts_with("error")).flat_map(|s| &s.1).collect();
    let (rows, alone) = if total == 1 { ("row", "") } else { ("rows", ". One row alone: `--row 2`") };
    println!("{total} {rows} of {data} checked: {} with errors, {} without any remark{alone}", bad.len(), good.len());
    Ok(fine)
}

fn tell_sound(ears: &hear::Ears, out: Option<&str>) -> Result<bool, String> {
    print!("{}", hear::text(ears));
    match out {
        Some(_) if ears.film && ears.parts.is_empty() => println!("No picture was made: there is no sound to draw."),
        Some(out) => {
            film::free(out)?;
            hear::picture(ears)?.save(out).map_err(|e| format!("can't write {out}: {e}"))?;
            println!("\n{out}  a picture of the sound: its shape, the levels, and what starts when");
        }
        None => println!("\nA picture of the sound: add -o sound.png"),
    }
    Ok(true)
}

struct Drafted {
    film: String,
    said: String,
    lively: String,
    more: String,
    wishes: usize,
}

fn drafted(text: &str, pick: Option<usize>, out: &Path) -> Result<Drafted, String> {
    let (film, said, plot) = brief::start(text, pick)?;
    let part = brief::section(text, pick)?;
    cause::keep(true);
    world::trying(true);
    let mut done = vec![];
    let film = loft::raise(film, &plot.deeds, &mut done, out);
    let film = plot::settle(film, &plot, out);
    let (film, wishes) = wish::first(&film, &asked::around(text, pick)?, &part);
    let film = loft::seen_at_rest(clear::broad(alive::swings(&film, out), out), out, |f, p| clear::mend(f, p, stage::opened()));
    let (film, lively) = alive::start(&film, out);
    let film = if stage::opened() { film } else { clear::close_up(film, out) };
    let film = clear::broad(film, out);
    let (film, lost) = loft::prove(film, &plot.deeds, done, out);
    let film = clear::firm(film, out);
    let (film, more) = plot::renew(film, out);
    let more = lost + &more;
    let (film, faint) = vapor::clear(film, out);
    let lively = lively + &faint;
    world::trying(false);
    cause::keep(false);
    Ok(Drafted { film, said, lively, more, wishes })
}

fn run() -> Result<bool, String> {
    let start = Instant::now();
    let command = std::env::args().nth(1).unwrap_or_default();
    if matches!(command.as_str(), "version" | "--version" | "-V") {
        println!("postyframes {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    let asks = |w: &str| matches!(w, "help" | "--help" | "-h");
    if command.is_empty() || std::env::args().nth(1).is_some_and(|a| asks(&a)) || std::env::args().skip(1).any(|a| matches!(a.as_str(), "--help" | "-h")) {
        let topic = std::env::args().skip(1).find(|a| !asks(a)).unwrap_or_default();
        match help_for(&topic) {
            _ if topic == "all" => println!("{HELP}"),
            Some(text) => println!("{text}"),
            None => println!("{BRIEFLY}"),
        }
        return Ok(true);
    }
    if command != "part-here" && !steps::COMMANDS.contains(&command.as_str()) {
        return Err(steps::no_command(&command));
    }
    let has = |name: &str| std::env::args().skip(2).any(|a| a == name);
    if has("--json") && command != "part-here" && !steps::JSON.contains(&command.as_str()) && command != "render" && !(command == "preview" && has("--state")) {
        eprintln!("{command} has no answer in JSON, so leave --json out. These have one: {}, render with --on and preview with --state", steps::JSON.join(", "));
        return Ok(false);
    }
    if command == "render" && has("--json") && !has("--on") {
        eprintln!("render has no answer in JSON without --on, so --json does nothing here");
    }
    if ["render", "refresh", "embed", "pack", "part", "part-here", "join", "captions", "fetch"].contains(&command.as_str()) {
        voice::may_fetch();
    }
    let whole = ["guide", "schema", "render", "embed", "codec", "mcp", "preview", "style", "scene", "serve", "part-here"];
    if !whole.contains(&command.as_str()) && !std::env::args().any(|a| a == "--json") {
        fit::begin(fit::FINE, 1);
    }
    if !["mcp", "preview", "serve", "part-here"].contains(&command.as_str()) {
        beat::now(format!("working on {command}"));
        beat::start();
    }
    if command == "tidy" {
        return tidy::run(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    let places = command == "things" && std::env::args().nth(2).is_some_and(|a| a.eq_ignore_ascii_case("sets"));
    if places || matches!(command.as_str(), "sets" | "set") {
        let asked: Vec<String> = std::env::args().skip(if places { 3 } else { 2 }).collect();
        if asked.is_empty() {
            println!("Ready places for a <world>. One line builds the ground, the background and the small things round an empty middle: <world light=\"day\"><set name=\"meadow\"/> your product, standing on y 0 <shot on=\"product\" fill=\"0.75\" clear=\"top 30%\"/></world>. Leave out your own floor and background.");
            for s in sets::all() {
                println!("{} (light=\"{}\"): {}", s.name, s.light, s.note.split_once(". ").map_or(s.note, |n| n.0));
            }
            println!("`postyframes sets meadow` shows one with its colours, joints, free space and camera; words like coffee or summer also work.");
            return Ok(true);
        }
        let exact = sets::all().into_iter().find(|s| asked.len() == 1 && s.name == asked[0].to_lowercase());
        let found = exact.map_or_else(|| sets::find(&asked.join(" ")), |s| vec![s]);
        if found.is_empty() {
            return Err(format!("no ready place matches \"{}\". There are: {}", asked.join(" "), sets::all().iter().map(|s| s.name).collect::<Vec<_>>().join(", ")));
        }
        println!("{}", found.iter().map(|s| s.about()).collect::<Vec<_>>().join("\n"));
        return Ok(true);
    }
    if command == "things" {
        let mut asked: Vec<String> = std::env::args().skip(2).collect();
        if asked.first().is_some_and(|a| a.eq_ignore_ascii_case("3d")) {
            asked.remove(0);
            let all = things::solids();
            if !asked.is_empty() {
                let words = asked.join(" ");
                let (mut found, more) = (things::find_solids(&words), objects::list(&words));
                found.retain(|s| !objects::other(&words, s.name));
                if found.is_empty() && more.is_none() {
                    return Err(format!("no 3D object matches \"{words}\", built in or to fetch. {}`postyframes things 3d` lists all that are built in", objects::missing(&words)));
                }
                if !found.is_empty() && more.is_some() {
                    println!("Built in, plain smooth shapes with colours and joints to set:");
                }
                let screens = found.iter().any(|s| s.screen.is_some());
                for s in found {
                    println!("{}\n  {} {}", s.tag(s.name), s.note, s.faces());
                }
                if screens {
                    println!("On the screen of the {}: screen=\"app.mp4\" or screen=\"app.png\" instead of the sample app, or your own HTML in a <skin> inside the <thing>. It fills the screen from the middle (screen-fit=\"contain\" keeps all of it) and shines by itself. For a video: screen-start (when it runs), screen-skip, screen-loop, screen-volume (silent without it). screen-glare=\"0.3\" adds a reflection. The plain words loop, volume and sound mean the thing itself. HTML has 390 x 838 px on the phone and 1280 x 780 on the laptop. What moves in it moves on the screen: animations, formulas in an <svg>, a <story> with tap, type and mark. Ready to copy, an app that is tapped and scrolls:\n{}", things::with_screens(), things::APP);
                }
                more.iter().for_each(|m| print!("{m}"));
                return Ok(true);
            }
            println!("Ready 3D objects for inside a <world>: <thing name=\"cup\" id=\"cup\" pos=\"1 0 0\" turn=\"0 30 0\" colors=\"#c8714a\"/>. They stand on y 0 and face the camera; what drives, flies or walks points its nose to the right (+x). Joints are attributes that take formulas, like steer=\"{{20*sin(t)}}\".");
            println!("{}\n`postyframes things 3d scooter` shows one with its size, colours and joints; words like coffee or travel also work. `postyframes sets` lists ready places to put them in.\n{}", all.iter().map(|s| if s.joints.is_empty() { s.name.to_string() } else { format!("{} ({})", s.name, s.joints.iter().map(|j| j.0).collect::<Vec<_>>().join(", ")) }).collect::<Vec<_>>().join(", "), objects::counts());
            return Ok(true);
        }
        if let Some((name, _, body)) = asked.first().and_then(|n| things::all().into_iter().find(|t| t.0 == n)) {
            println!("<thing name=\"{name}\" x=\"540\" y=\"900\" size=\"600\" colors=\"#main #second #light #dark\"/> inside an <svg>. x and y are its middle, size its width and height.\nIt takes id, style (animation), at, until, opacity, transform and motion.{}\nTo change its drawing, paste its shapes instead (a 100 by 100 box; a line \"- name\" starts a part):\n{}", { let p = things::parts(body); if p.is_empty() { String::new() } else { format!("\nParts you can move on their own (give the thing an id, then style #id-part in CSS; they move in the object's 100-unit box): {}. Example: #jar-lid {{ transform-origin: 20% 50%; animation: tip 0.6s 2s both }}", p.join(", ")) } }, things::coloured(body, "#main #second #light #dark"));
            return Ok(true);
        }
        let found = things::search(&asked.join(" "));
        if found.is_empty() {
            let icons = icons::search(&asked.join(" "), 4);
            return Err(format!("no drawn object matches \"{}\": draw it yourself from 10 to 60 shapes. {}`postyframes things` lists all of them", asked.join(" "), if icons.is_empty() { String::new() } else { format!("Line icons of it: {}. ", icons.join(", ")) }));
        }
        if !asked.is_empty() && !found.iter().any(|f| asked.iter().any(|w| f.split('-').any(|p| p == w.to_lowercase()) || f.contains(w.to_lowercase().as_str()))) {
            println!("There is no drawn {}. Nearest: {}. If that is not what you mean, draw it yourself.\n", asked.join(" "), found.join(", "));
        }
        println!("Drawn objects, flat shapes in the colours you give: <thing name=\"pot\" x=\"540\" y=\"900\" size=\"600\" colors=\"#e4572e #4f9d69 #f5ead4 #2a1c14\"/> inside an <svg> (colours: main, second, light, dark).\n{}\n`postyframes things pot` shows one with its shapes, to change or move a part. `postyframes things 3d` lists the 3D objects for a <world>.", found.join(" "));
        return Ok(true);
    }
    if command == "measure" {
        let raw: Vec<String> = std::env::args().skip(2).collect();
        let flag = |name: &str| raw.iter().position(|x| x == name).and_then(|i| raw.get(i + 1)).cloned();
        let named = ["--size", "--font-size", "--font", "--weight", "--width"];
        let words: Vec<&String> = raw.iter().enumerate().filter(|(i, x)| !named.contains(&x.as_str()) && (*i == 0 || !named.contains(&raw[i - 1].as_str()))).map(|(_, x)| x).collect();
        if words.is_empty() {
            return Err("measure needs the words, like: postyframes measure \"Lentil and lemon\" --font-size 90 --font \"Bricolage Grotesque\" --weight 800 --width 920".into());
        }
        let number = |name: &str, or: f64| flag(name).map_or(Ok(or), |v| v.trim_end_matches("px").parse::<f64>().map_err(|_| format!("{name} {v} is not a number")));
        let (size, weight, font) = (number("--font-size", number("--size", 100.0)?)?.max(1.0), number("--weight", 700.0)?, flag("--font").unwrap_or("Inter".into()));
        let room = flag("--width").map(|_| number("--width", 0.0)).transpose()?;
        for line in words {
            let safe = line.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            let src = format!("<film width=\"4096\" height=\"256\" fps=\"30\"><style>film {{ background: #000000; color: #ffffff; font-family: \"{font}\" }} h1 {{ position: absolute; left: 0px; top: 60px; font-size: 40px; font-weight: {weight}; white-space: nowrap; line-height: 1; margin: 0 }}</style><scene duration=\"1s\"><h1>{safe}</h1></scene></film>");
            let (film, found) = film::read(&src, Path::new("measure.html"))?;
            if let Some(p) = found.first() {
                return Err(p.text.clone());
            }
            let ink = draw::shot(&film, 0.5).facts.iter().flat_map(|f| f.ink.iter().copied()).reduce(|a, b| a.union(b)).ok_or(format!("\"{line}\" draws nothing"))?;
            let (wide, high) = (ink.width() / 40.0, ink.height() / 40.0);
            let fits = room.map_or(String::new(), |r| format!(" It fills {r:.0} px of width at {:.0} px.", r / wide));
            println!("\"{line}\" in {font} {weight:.0}: {:.0} px wide and {:.0} px high at {size:.0} px ({wide:.2} times its size).{fits}", wide * size, high * size);
        }
        return Ok(true);
    }
    if command == "where" {
        return place::run(&std::env::args().skip(2).collect::<Vec<_>>());
    }
    if command == "serve" {
        return farm::serve_command();
    }
    if command == "part-here" {
        return farm::here(&std::env::args().nth(2).unwrap_or_default(), &std::env::args().nth(3).unwrap_or_default());
    }
    let mut a = args()?;
    SET.set((a.set.clone(), a.files.len())).ok();
    a.files.iter().chain(&a.data).chain(&a.languages).for_each(|f| film::ours(Path::new(f)));
    if !a.json && matches!(command.as_str(), "check" | "look" | "brief") {
        fit::begin(if command == "look" { fit::FAILS - fit::TAIL } else { fit::FAILS }, if command == "brief" { 1 } else { a.files.len() });
    }
    if a.on.is_some() && !matches!(command.as_str(), "still" | "sheet" | "render" | "machines") {
        return Err(format!("--on works with still, sheet --around, render and machines, not with {command}"));
    }
    if let Some(done) = farm::command(&command, &a)? {
        return Ok(done);
    }
    if command == "codec" {
        let said = match a.files.first().map(String::as_str) {
            None | Some("status") => h264::status(),
            Some("get") => h264::get()?,
            Some("on") => h264::switch(true)?,
            Some("off") => h264::switch(false)?,
            Some("remove") => h264::remove()?,
            Some("license" | "licence") => format!("{}\n{}\n", h264::CREDIT, h264::LICENSE),
            Some(other) => return Err(format!("codec does not know \"{other}\". Use: codec, codec get, codec on, codec off, codec remove, codec license")),
        };
        print!("{said}");
        return Ok(true);
    }
    if command == "chip" {
        trial::chip()?;
        return Ok(true);
    }
    if command == "voices" {
        print!("{}", voice::list());
        return Ok(true);
    }
    if command == "fetch" {
        let said = match a.files.first().map(String::as_str) {
            Some("voice" | "voices") => voice::fetch(&a.files[1..])?,
            Some("music") => music::fetch(&a.files[1..])?,
            Some("font" | "fonts") => fonts::fetch(&a.files[1..])?,
            Some("object" | "objects") => objects::fetch(&a.files[1..], a.out.as_deref())?,
            _ => return Err("fetch what? postyframes fetch voice (all), postyframes fetch voice fr de, postyframes fetch music, postyframes fetch fonts ja, or postyframes fetch object forklift. PF_STORE sets the folder".into()),
        };
        println!("{said}");
        return Ok(true);
    }
    if command == "sounds" {
        print!("{}", heard::sounds(&a.files, a.out.as_deref(), a.all, a.json)?);
        return Ok(true);
    }
    if command == "music" {
        print!("{}", music::music(&a.files, a.out.as_deref())?);
        return Ok(true);
    }
    if command == "brand" {
        let file = a.files.first().ok_or("which brand? Give its file, like: postyframes brand harbor.brand")?;
        let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
        let facts = film::brand(&text)?;
        for (k, v) in facts.iter().filter(|f| f.0 != "note") {
            println!("{k}: {v}");
        }
        for (_, v) in facts.iter().filter(|f| f.0 == "note") {
            println!("remember: {v}");
        }
        let name = std::path::Path::new(file).file_name().map_or(file.clone(), |n| n.to_string_lossy().to_string());
        println!("Use it with <film brand=\"{name}\">: the ground, the colour of words, var(--accent), the font and the feel are set, and <ending> takes the name and the line. The film's own style still wins.");
        return Ok(true);
    }
    if command == "palette" {
        let hues: Vec<(String, f64)> = a
            .files
            .iter()
            .map(|h| {
                let x = h.trim_start_matches('#');
                let v: Vec<f64> = (0..3).filter_map(|i| x.get(i * 2..i * 2 + 2).and_then(|p| u8::from_str_radix(p, 16).ok())).map(|c| c as f64 / 255.0).map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }).collect();
                if x.len() != 6 || v.len() != 3 {
                    return Err(format!("{h} is not a colour. Write six hex digits, like #1f6f5c"));
                }
                Ok((format!("#{}", x.to_lowercase()), 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]))
            })
            .collect::<Result<_, String>>()?;
        if hues.len() < 2 {
            return Err("palette needs the colours of the brief, like: postyframes palette #5bb8f5 #ffd65a #3b2a4f".into());
        }
        let ratio = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
        for (ground, g) in &hues {
            let mut on: Vec<(f64, String)> = hues.iter().filter(|h| h.0 != *ground).map(|h| (ratio(*g, h.1), h.0.clone())).collect();
            on.extend([(ratio(*g, 1.0), "#ffffff".to_string()), (ratio(*g, 0.008), "#16161a".to_string())].into_iter().filter(|x| hues.iter().all(|h| h.0 != x.1)));
            on.sort_by(|a, b| b.0.total_cmp(&a.0));
            let say = |r: f64| if r >= 4.5 { "any words" } else if r >= 3.0 { "large words only" } else { "shapes only, never words" };
            println!("on {ground}: {}", on.iter().map(|(r, h)| format!("{h} {r:.1} {}", say(*r))).collect::<Vec<_>>().join("; "));
        }
        return Ok(true);
    }
    if command == "schema" {
        if let Some(part) = a.files.first().map(|f| f.to_lowercase()) {
            if part == "mark" {
                println!("{}", marks::schema());
                return Ok(true);
            }
            if part != "3d" {
                return Err(format!("schema has no part \"{part}\". Use postyframes schema for the whole format, postyframes schema mark for marks, or postyframes schema 3d for what goes inside <world>"));
            }
            println!("{}", world::schema());
            return Ok(true);
        }
        let changes: Vec<&str> = film::CHANGES.split([',', ' ']).filter(|w| !w.is_empty() && *w != "or").collect();
        let schema = json!({
            "film": {"width": "even, 64 to 4096", "height": "same", "fps": "10 to 120 (30)", "feel": style::FEELS, "lang": "voice: en fr de es it pt nl", "sound": "auto: at each entrance", "loud": "yes", "alive": "yes", "loop": "0.4s: ends as it began", "contains": ["style", "scene", "note", "source"]},
            "scene": {"id": "name", "duration": "2.5s, voice, video or story", "enter": "fade 0.5s, one of changes", "changes": changes, "camera": "1 to 2: push in", "contains": "HTML, svg, parts, camera, voice"},
            "media": {"video": "src start skip until volume; speed: 2 or 1 0s, 3 1s; by words: keep drop pauses punch (1.08, 1.3 face, 1.3 40% 30%)", "audio": "src volume loop skip under", "sound": "name or make, at, volume, over-music: music steps back", "captions": "src look fix", "use": "guide sound"},
            "element": {"at": "1.2s, spoken words or a cause: #lid starts|lands|ends|leaves + 0.3s, #a meets #b", "until": "it leaves, same", "join": "#cup: goes on at its speed", "motion": ["crumble", "fall", "stamp", "settle", "unfold", "hinge", "roll", "gather", "scatter"], "fit": "largest in 1 to 8 lines", "split": ["words", "letters", "voice"], "stagger": "seconds", "count-from": "number", "style": "CSS, with animation: <name> <seconds> <easing> <delay>"},
            "expect": {"use": "<expect what=\"#lid\" touches=\"#jar\"/>: check answers", "kinds": expect::KINDS},
            "story": "one event a line, timed: <story>add #a; type #a; click #b; #b becomes #c; mark #c on; remove #a; count #n; look #c; read #c; #c becomes the next scene</story>",
            "animations": css::BUILT_IN_NAMES,
            "easings": ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "soft", "snap", "spring", "bounce", "elastic", "overshoot", "anticipate", "cubic-bezier(a, b, c, d)", "steps(4)"],
            "animated": style::ANIMATED,
            "svg": {"shapes": ["path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "curve", "text", "g", "use"], "defs": ["linearGradient", "radialGradient", "clipPath"], "formulas": "of t, seconds: r=\"{40 + 9*sin(t*3)}\"", "morph": "d=\"…\" morph=\"… | …\" each=\"1.5s\": path into path"},
            "mark": "point at words: schema mark",
            "world": "3D: <world light=\"day\"><set name=\"meadow\"/><thing name=\"tent\" id=\"tent\"/><shot on=\"tent\"/></world>. Read postyframes schema 3d first (tool: part 3d)", "script": "<script>emit(html)</script>; <draw js=\"f\"/> in <svg> draws f(t, frame); d3, gsap: guide js", "parts": parts::NAMES, "things": {"use": "<thing name=\"pot\" x y size=\"600\" colors=\"main second light dark\"/> in <svg>; x, y: middle", "count": things::all().len(), "find": "postyframes things <word>"},
            "more": {"parts": "postyframes parts", "scenes": "postyframes scene", "examples": "postyframes style", "sound": "postyframes hear film.html", "rules": "postyframes guide", "source, languages": "postyframes guide data"}
        });
        println!("{schema}");
        return Ok(true);
    }
    if command == "guide" {
        print!("{}", guide::guide(&a.files)?);
        return Ok(true);
    }
    if command == "mcp" {
        return mcp::serve();
    }
    if a.state && command != "preview" {
        return Err("--state goes with preview: postyframes preview film.html --state tells where the person's preview stands".into());
    }
    if a.state {
        return watching::run(a.files.first().ok_or("which film? Give the .html file")?, a.json);
    }
    if command == "preview" {
        return preview::serve(a.files.first().ok_or("which film? Give the .html file")?, a.size);
    }
    if command == "review" {
        return review::run(a.files.first().ok_or("which film? Give the .html file")?, a.size, a.close, a.reason.as_deref(), a.all, a.json);
    }
    if a.close.is_some() || a.reason.is_some() {
        return Err("--done, --not-done and --reason go with review: postyframes review film.html --done 3 --reason \"now 72 px\"".into());
    }
    if command == "icons" {
        if a.files.is_empty() {
            println!("{} icons. Find one: postyframes icons <word> [word ...]\nUse it: <icon name=\"mic\" style=\"width: 20fu; color: #5b4bff\"/>", icons::all().count());
            return Ok(true);
        }
        let mut any = false;
        let mut missing = Vec::new();
        for w in &a.files {
            let found = icons::search(w, 14);
            if found.is_empty() {
                missing.push(format!("no icon matches \"{w}\". Use another English word for it, or draw it as an <svg>"));
            } else {
                any = true;
                println!("{w}: {}", found.join(" "));
            }
        }
        if !any {
            return Err(missing.join("\n"));
        }
        for line in missing {
            println!("{line}");
        }
        return Ok(true);
    }
    if command == "start" {
        let file = a.files.first().ok_or("start needs the brief: postyframes start brief.md --film 2 -o film2.html")?;
        if let Some(at) = page::address(file) {
            return sited(&at, None, &a.out.clone().unwrap_or("film.html".into()), a.tune);
        }
        if talk::is(file) {
            print!("{}", talk::start(Path::new(file), a.out.as_deref(), a.size)?);
            return Ok(true);
        }
        let text = std::fs::read_to_string(file).map_err(|e| format!("can't read {file}: {e}"))?;
        if page::is(file, &text) {
            let out = a.out.clone().unwrap_or("film.html".into());
            if text.contains("<film") && !["<html", "<head", "<body"].iter().any(|t| text.to_lowercase().contains(t)) {
                return Err(format!("{file} is a PostyFrames film, not a brief. Look at it with: postyframes check {file}"));
            }
            return sited(file, Some(&text), &out, a.tune);
        }
        let many = asked::count(&text);
        if let Some(n) = a.film.filter(|n| !asked::holds(&text, *n)) {
            return Err(format!("the brief has {many} film{}, there is no film {n}", if many == 1 { "" } else { "s" }));
        }
        let jobs: Vec<(Option<usize>, String)> = if a.film.is_none() && a.out.is_none() && many >= 2 {
            (1..=many).map(|n| (Some(n), format!("film{n}.html"))).collect()
        } else {
            let out = a.out.clone().unwrap_or(a.film.map_or("film.html".into(), |n| format!("film{n}.html")));
            let pick = a.film.or_else(|| Path::new(&out).file_stem().and_then(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()));
            vec![(pick, out)]
        };
        if let Some((_, out)) = jobs.iter().find(|j| Path::new(&j.1).exists()) {
            return Err(format!("{out} is already there. Give another name with -o, or remove it first"));
        }
        let told = asked::told(file, &text, &jobs)?;
        print!("{told}");
        let mut solid = false;
        for (pick, out) in jobs {
            let Drafted { film, mut said, lively, more, wishes } = drafted(&text, pick, Path::new(&out))?;
            solid |= film.contains("<world");
            if solid {
                for n in objects::named(&brief::section(&text, pick)?, &film).iter().rev().filter(|n| n.split('`').nth(1).is_none_or(|c| !said.contains(c))).cloned().collect::<Vec<_>>() {
                    said = meant::opened(&said, &n);
                }
            }
            let offer = if a.tune && music::quiet(&film) {
                let scenes: Vec<&str> = film.split("<scene ").skip(1).collect();
                let long = |s: &&str| s.split_once("duration=\"").and_then(|d| d.1.split_once("s\"")).and_then(|d| d.0.parse::<f64>().ok());
                music::offer(&brief::section(&text, pick)?, &music::Told { lines: brief::section(&text, pick)?.to_string(), ..Default::default() }, scenes.iter().filter_map(long).sum(), Path::new(&out), false, "")
            } else {
                String::new()
            };
            let open = asked::unsaid(&text, pick, &film)?;
            film::room_for(Path::new(&out))?;
            std::fs::write(&out, film).map_err(|e| format!("can't write {out}: {e}"))?;
            past::start(Path::new(&out), Path::new(file));
            print!("Wrote {out}. {said}{more}{lively}{offer}");
            if !open.is_empty() {
                let more = open.len().saturating_sub(12);
                println!("  Numbers and addresses of the brief that are not on screen: {}{}. start places only words in quotation marks or after `Words:`, so add what the film should say.", open.iter().take(12).map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
            }
            if wishes > 0 {
                println!("  {wishes} wish{} of the brief written into it as <note>: check repeats a note when an edit touches what it is about", if wishes == 1 { "" } else { "es" });
            }
        }
        println!("{}", if solid { brief::NEXT_3D } else { brief::NEXT });
        return Ok(true);
    }
    if command == "style" {
        for name in &a.files {
            let s = STYLES.iter().find(|s| s.0 == name).ok_or(format!("there is no style called {name}. Use bright, paper or poster"))?;
            println!("{}", s.2);
        }
        if a.files.is_empty() {
            println!("Finished films in three styles, to learn from. Print one with: postyframes style <name>\n");
            STYLES.iter().for_each(|s| println!("  {:<10} {}", s.0, s.1));
        }
        return Ok(true);
    }
    if command == "scene" {
        let Some(name) = a.files.first() else {
            println!("Ready-made scenes. Print one with: postyframes scene <name>\n");
            SCENES.iter().for_each(|s| println!("  {:<10} {}", s.0, s.1));
            println!("\nAll of them in one film: postyframes scene all");
            return Ok(true);
        };
        if name == "all" {
            println!("{}", gallery());
            return Ok(true);
        }
        let s = SCENES.iter().find(|s| s.0 == name).ok_or(format!("there is no scene called \"{name}\". See: postyframes scene"))?;
        print!("{}", s.2);
        return Ok(true);
    }
    if command == "hear" && !a.files.first().is_some_and(|f| f.to_ascii_lowercase().ends_with(".html")) {
        let src = a.files.first().ok_or("what should be heard? Give a film.html, or a sound or video file")?;
        let own = format!("{}.json", src.rsplit_once('.').map_or(src.as_str(), |x| x.0));
        let ends = |x: &str| a.out.as_ref().is_some_and(|o| o.to_ascii_lowercase().ends_with(x));
        sound::length(Path::new(src))?;
        if hear::silent(Path::new(src)) {
            let said = format!("{src} has no sound track. Nothing to hear.");
            if a.out.is_some() {
                return Err(said);
            }
            println!("{said} A film gets sound from <voice>, <audio> or <sound>: `postyframes guide sound`");
            return Ok(true);
        }
        let mut words = vec![];
        if ends(".png") {
            let age = |f: &str| std::fs::metadata(f).and_then(|m| m.modified()).ok();
            if age(&own).zip(age(src)).is_some_and(|(j, s)| j >= s) {
                words = sound::list(Path::new(&own)).unwrap_or_default();
            }
        } else {
            let out = a.out.clone().unwrap_or(own);
            let away = voice::deaf().map(|m| format!("the words in {src} could not be heard: {m}"));
            if away.is_none() {
                film::free(&out)?;
                let _ = std::fs::remove_file(&out);
                if a.out.is_none() {
                    let (loud, peak) = gauge::gauged(Path::new(src))?;
                    println!("{src}  {loud:.1} LUFS, true peak {peak:.1} dBTP. Its words and moments follow");
                }
            }
            match away.map_or_else(|| sound::hear(Path::new(src), Path::new(&out), &Path::new(&out).parent().unwrap_or(Path::new("")).join(".postyframes/voice"), a.files.get(1).map(String::as_str)), Err) {
                Ok(s) => {
                    print!("{}", trim::talk(&s.words, trim::loud(Path::new(src), &s.words).ok().as_deref()));
                    println!("{out}  {} words in {:.1} s. Use it: <captions words=\"{out}\"/>", s.words.len(), s.length);
                    words = s.words;
                }
                Err(m) if a.out.is_some() => return Err(m),
                Err(m) => println!("No words: {m}"),
            }
            if a.out.is_some() {
                return Ok(true);
            }
            println!();
        }
        return tell_sound(&hear::file(Path::new(src), words)?, a.out.as_deref());
    }
    if command == "facts" && a.files.first().is_some_and(|f| ["mp4", "mov", "webm", "mkv", "m4v"].iter().any(|e| f.to_ascii_lowercase().ends_with(&format!(".{e}")))) {
        let src = Path::new(&a.files[0]);
        let (dir, name) = (src.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")), src.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string()));
        let length = sound::length(src)?;
        let seen = watch::watch(src)?;
        if a.json {
            println!("{}", watch::list(&seen));
            return Ok(true);
        }
        println!("{}  {length:.1} s", src.display());
        let heard = if hear::silent(src) { Err("the file has no sound".to_string()) } else { sound::heard(dir, &dir.join(".postyframes"), &name) };
        let words = match &heard {
            Ok(s) => trim::loud(src, &s.words).map_or(s.words.clone(), |l| trim::snug(&s.words, &l)),
            Err(_) => vec![],
        };
        print!("{}", watch::tell(&seen, &words));
        print!("{}", face::faces(src, 0.0, length).map_or_else(|m| format!("No faces beside the changes: {m}\n"), |f| face::told(&f)));
        match heard {
            Ok(s) => {
                print!("{}", trim::loud(src, &s.words).map_or(String::new(), |l| trim::alone(&words, &l)));
                println!("What is said, with pauses and repeats: postyframes hear {}", src.display());
            }
            Err(m) => println!("No words beside the changes: {m}"),
        }
        return Ok(true);
    }
    if command == "parts" {
        print!("{}", parts::about(&a.files)?);
        return Ok(true);
    }
    if command == "stale" {
        return stale::stale(&a.files, a.json, a.all);
    }
    if command == "refresh" {
        return stale::refresh(&a.files, a.out.as_deref());
    }
    if a.languages.is_some() || a.language.is_some() {
        return spoken(&command, &a);
    }
    if a.captions.is_some() && (command != "render" || a.on.is_some() || a.part.is_some()) {
        return Err("--captions goes with a whole render on this computer. The file alone: postyframes captions film.html -o film.srt".into());
    }
    if a.data.is_some() && a.row.is_none() && command == "check" {
        return check_rows(&a);
    }
    *film::VALUES.write().map_err(|_| "values")? = a.set.clone();
    if let Some(data) = &a.data {
        let all = rows(data)?;
        if all.is_empty() {
            return Err(format!("{data} has no rows under its first line"));
        }
        let pick = |n: usize| -> Result<(), String> {
            let row = all.get(n).ok_or(format!("{data} has {} rows, so there is no row {}", all.len(), n + 1))?;
            *film::VALUES.write().map_err(|_| "values")? = row.iter().cloned().chain(a.set.clone()).collect();
            Ok(())
        };
        if command == "render" && a.row.is_none() {
            let file = a.files.first().ok_or("which film? Give the .html file")?;
            let to = a.out.clone().unwrap_or(".".into());
            let stem = Path::new(file).file_stem().map_or("film".to_string(), |s| s.to_string_lossy().to_string());
            let mut fine = true;
            for (n, row) in all.iter().enumerate() {
                pick(n)?;
                let Some(film) = open(file, a.json, a.size)? else {
                    fine = false;
                    continue;
                };
                let out = named(&to, row, &stem, n, &a.format)?;
                if let Some(dir) = Path::new(&out).parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
                }
                render_one(&film, file, &out, &a)?;
                if a.part.is_none() {
                    stale::remember(file, &out, &stale::Way { file: Some(data.clone()), row: Some(stale::row_names(&all)[n].clone()), ..way(&a) }, row)?;
                }
            }
            return Ok(fine);
        }
        pick(a.row.unwrap_or(1) - 1)?;
    }
    if a.files.len() > 1 && command == "check" {
        let mut fine = true;
        for f in &a.files {
            fine &= check_one(f, a.json, a.size, false, false)?.is_some_and(|x| x.1);
            fit::end(&keep(f, "check"));
        }
        return Ok(fine);
    }
    if command == "look" {
        return look(&a);
    }
    if matches!(command.as_str(), "try" | "why" | "apply") {
        let (file, rest) = a.files.split_first().ok_or("which film? Give the .html file first")?;
        return match command.as_str() {
            "try" => attempt::attempt(Path::new(file), a.size, rest, a.keep.as_deref(), a.json),
            "apply" => attempt::apply(Path::new(file), a.size, rest, a.back),
            _ => why::why(Path::new(file), a.size, rest, a.at.first().copied(), a.json),
        };
    }
    if a.files.len() > 1 && command == "render" {
        let dir = std::path::PathBuf::from(a.out.as_deref().unwrap_or("."));
        if dir.extension().is_some() {
            return Err("with several films, -o is a folder. Each film keeps its own name".into());
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
        let mut fine = true;
        for f in &a.files {
            let Some(film) = open(f, a.json, a.size)? else {
                fine = false;
                continue;
            };
            let out = dir.join(Path::new(f).with_extension(&a.format).file_name().ok_or("which film?")?);
            render_one(&film, f, &out.to_string_lossy(), &a)?;
            if a.part.is_none() {
                stale::remember(f, &out.to_string_lossy(), &way(&a), &[])?;
            }
        }
        return Ok(fine);
    }
    let file = a.files.iter().find(|f| command != "brief" || f.ends_with(".html")).ok_or("which film? Give the .html file")?;
    let number = |i: usize| a.files.get(i).map(|v| v.parse::<usize>().map_err(|_| format!("\"{v}\" is not the number of a version. `postyframes back {file}` lists them"))).transpose();
    if command == "back" {
        match number(1)? {
            None => print!("{}", back::list(Path::new(file))),
            Some(n) => {
                let _ = film::load(Path::new(file), a.size);
                print!("{}", back::back(Path::new(file), a.size, n, a.files.get(2).map(String::as_str))?)
            }
        }
        return Ok(true);
    }
    if command == "diff" && !a.files.get(1).is_some_and(|f| f.ends_with(".html")) {
        let _ = film::load(Path::new(file), a.size);
        print!("{}", back::diff(Path::new(file), a.size, number(1)?, number(2)?)?);
        return Ok(true);
    }
    let Some(film) = open(file, a.json, a.size)? else { return Ok(false) };
    a.at.iter_mut().for_each(|t| *t = film.at(*t));
    let ms = || start.elapsed().as_secs_f64() * 1000.0;
    for t in &a.at {
        if !(0.0..=film.dur).contains(t) {
            return Err(format!("the film ends at {:.2}s, so there is nothing at {t}s", film.dur));
        }
    }
    if let Some(t) = a.around {
        if !matches!(command.as_str(), "sheet" | "still") {
            return Err("--around belongs to sheet: postyframes sheet film.html --around 3.2 -o move.png".into());
        }
        if !(0.0..=film.dur).contains(&t) {
            return Err(format!("the film ends at {:.2}s, so there is nothing at {t}s", film.dur));
        }
        let out = a.out.unwrap_or("move.png".into());
        film::picture(&out)?;
        let (page, text) = see::around(&film, t, a.over, a.on.as_deref())?;
        film::free(&out)?;
        image::DynamicImage::ImageRgba8(page).to_rgb8().save(&out).map_err(|e| format!("can't write {out}: {e}"))?;
        past::looked(&film, Path::new(file), &(0..8).map(|i| t + a.over * (i as f64 / 7.0 - 0.5)).collect::<Vec<_>>(), false);
        println!("{text}{out}");
        return Ok(true);
    }
    beat::now(format!("working on {command} for {file}"));
    match command.as_str() {
        "check" => Ok(check_one(file, a.json, a.size, false, false)?.is_some_and(|x| x.1)),
        "brief" => {
            let film_file = a.files.iter().find(|f| f.ends_with(".html")).ok_or("brief needs the brief and the film: postyframes brief brief.md film.html")?;
            let text_file = a.files.iter().find(|f| !f.ends_with(".html")).ok_or("brief needs the brief and the film: postyframes brief brief.md film.html")?;
            let text = std::fs::read_to_string(text_file).map_err(|e| format!("can't read {text_file}: {e}"))?;
            let pick = a.film.or_else(|| Path::new(film_file).file_stem().and_then(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().ok()));
            let (said, fine) = brief::brief(&film, &note::strip(&film::source(Path::new(film_file), a.size)?), &text, pick)?;
            print!("{said}");
            Ok(fine)
        }
        "state" => {
            let list = match past::findings(Path::new(file), a.size) {
                Some(l) => l,
                None => match check_one(file, false, a.size, false, true)? {
                    Some(c) => c.2,
                    None => return Ok(false),
                },
            };
            print!("{}", state::tell(&film, Path::new(file), a.size, &list)?);
            review::count(Path::new(file)).iter().for_each(|n| println!("{n}"));
            Ok(true)
        }
        "retell" => {
            print!("{}", match a.answers {
                Some(f) => retell::compare(Path::new(file), &f)?,
                None => retell::ask(&film, Path::new(file), a.size, a.out)?,
            });
            Ok(true)
        }
        "doubts" => {
            let list = match past::findings(Path::new(file), a.size) {
                Some(l) => l,
                None => match check_one(file, false, a.size, false, true)? {
                    Some(c) => c.2,
                    None => return Ok(false),
                },
            };
            let all = doubt::ask(&film, Path::new(file), &list, false);
            if all.is_empty() {
                println!("No picture: nothing in this film stands out as a question that only a look answers. That says nothing about how it looks");
                return Ok(true);
            }
            let out = a.out.unwrap_or("doubts.png".into());
            doubt::show(&film, Path::new(file), &all, &out)?;
            println!("{out}  left to right:\n{}", doubt::lines(&all).join("\n"));
            Ok(true)
        }
        "hear" => {
            if a.out.as_ref().is_some_and(|o| !o.to_ascii_lowercase().ends_with(".png")) {
                return Err("for a film, hear writes a picture of its sound: -o sound.png. The words themselves are printed".into());
            }
            let mut film = film;
            film.cues.retain(|c| !c.absent());
            tell_sound(&hear::film(&film, file, hear::Ask::All)?, a.out.as_deref())
        }
        "motion" => {
            let seen = alive::looks(&film);
            print!("{}{}{}", tell::tell(&film, &seen), format!("{}{}", carry::tell(&film), alive::tell(&film, &seen)), cause::tell(&film));
            Ok(true)
        }
        "captions" => {
            let out = a.out.clone().unwrap_or_else(|| Path::new(file).with_extension("srt").to_string_lossy().to_string());
            println!("{}", subs::write(&film, &out)?);
            Ok(true)
        }
        "embed" => {
            let dir = PathBuf::from(a.out.clone().unwrap_or("embed".into()));
            if dir.extension().is_some() {
                return Err("embed writes a folder: -o folder".into());
            }
            std::fs::create_dir_all(&dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
            ["index.html", "poster.jpg", "film.html", "film.mp4", "film.webm", "sound.json", "sound.m4a", "postyframes.wasm", LICENCES].iter().try_for_each(|n| film::free(dir.join(n)))?;
            let title: String = Path::new(file).file_stem().map_or("film".into(), |s| s.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect());
            let frame = format!("<iframe src=\"{}/index.html\" style=\"width: 100%; aspect-ratio: {} / {}; border: 0\" allow=\"fullscreen\" loading=\"lazy\" title=\"{title}\"></iframe>", dir.file_name().map_or("embed".into(), |n| n.to_string_lossy().to_string()), film.w, film.h);
            if a.live {
                let files = film::TAKEN.with_borrow(|t| t.clone());
                let src = film::source(Path::new(file), a.size)?;
                let home0 = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                let mut bad = vec![];
                let src = script::expand(&note::strip(&src), home0, &mut bad);
                if let Some((w, m)) = bad.first() {
                    return Err(format!("{w} {m}"));
                }
                if src.contains("<video") || film.clear {
                    return Err("a live player draws the film in the browser, and it has no video clips or see-through ground yet. Leave --live away for this film".into());
                }
                let facts = sound::KEPT.with_borrow(|k| k.clone());
                let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
                let engine = [exe.join("postyframes.wasm"), exe.join("../wasm32-unknown-unknown/release/postyframes_web.wasm")].into_iter().find(|p| p.is_file()).ok_or("postyframes.wasm was not found beside the postyframes program. It comes in the same download")?;
                let licences = [LICENCES, "THIRD-PARTY.txt", "../../licenses/THIRD-PARTY.txt"].iter().map(|n| exe.join(n)).find(|p| p.is_file());
                let home = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
                let (mut names, mut washed) = (vec![], vec![]);
                for f in &files {
                    if names.contains(f) {
                        continue;
                    }
                    let to = dir.join(f);
                    film::free(&to)?;
                    let from = objects::place(home, f);
                    let made = bare::copy(&from, f)?;
                    let failed = |e: std::io::Error| format!("can't copy {f}: {e}");
                    std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(failed)?;
                    match &made {
                        bare::Bare::Same | bare::Bare::Unknown => std::fs::copy(&from, &to).map_err(failed)?,
                        bare::Bare::New(b) => std::fs::write(&to, b).map(|_| 0).map_err(failed)?,
                        bare::Bare::Patched(p) => std::io::copy(&mut p.open(&from).map_err(failed)?, &mut std::fs::File::create(&to).map_err(failed)?).map_err(failed)?,
                    };
                    match made {
                        bare::Bare::Unknown => println!("warning: {}", bare::unknown(f)),
                        bare::Bare::Same => {}
                        _ => washed.push(f.clone()),
                    }
                    if f.ends_with(".html") {
                        let text = std::fs::read_to_string(&to).map_err(|e| format!("can't read {f}: {e}"))?;
                        std::fs::write(&to, note::strip(&text)).map_err(|e| format!("can't write {f}: {e}"))?;
                    }
                    names.push(f.clone());
                }
                std::fs::copy(&engine, dir.join("postyframes.wasm")).map_err(|e| format!("can't copy the engine: {e}"))?;
                match &licences {
                    Some(from) => std::fs::copy(from, dir.join(LICENCES)).map(|_| ()).map_err(|e| format!("can't copy the licences of the engine: {e}"))?,
                    None => println!("warning: the licences of the libraries in postyframes.wasm are not beside the postyframes program, so they are missing in this folder. Install PostyFrames again, or put licenses/THIRD-PARTY.txt from {} into the folder as {LICENCES} before you publish it", env!("CARGO_PKG_REPOSITORY")),
                }
                std::fs::write(dir.join("film.html"), note::strip(&src)).map_err(|e| format!("can't write the film: {e}"))?;
                if !facts.is_empty() {
                    std::fs::write(dir.join("sound.json"), json!(facts).to_string()).map_err(|e| format!("can't write the sound facts: {e}"))?;
                }
                if !film.cues.is_empty() {
                    let cache = home.join(".postyframes");
                    std::fs::create_dir_all(&cache).map_err(|e| format!("can't make {}: {e}", cache.display()))?;
                    let track = sound::track(&film.cues, film.loud, film.dur, film.back > 0.0, &cache)?;
                    std::fs::copy(&track, dir.join("sound.m4a")).map_err(|e| format!("can't copy the sound: {e}"))?;
                }
                let px = render::over_grey(draw::Canvas::new(&film).average(&film, (film.dur * 0.6).min(film.dur - 0.01), 1, 0.0));
                let poster = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
                image::DynamicImage::ImageRgba8(poster).to_rgb8().save(dir.join("poster.jpg")).map_err(|e| format!("can't write the poster: {e}"))?;
                let page = include_str!("live.html").replace("__TITLE__", &title).replace("__W__", &film.w.to_string()).replace("__H__", &film.h.to_string()).replace("__FPS__", &film.fps.to_string()).replace("__DUR__", &film.dur.to_string()).replace("__POSTER__", "poster.jpg").replace("__FILES__", &json!(names).to_string()).replace("__FACTS__", &(!facts.is_empty()).to_string()).replace("__SOUND__", &(!film.cues.is_empty()).to_string()).replace("__BACK__", &(film.back > 0.0).to_string());
                std::fs::write(dir.join("index.html"), page).map_err(|e| format!("can't write the page: {e}"))?;
                let weight: u64 = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
                println!("{}  the live player: the film is drawn in the browser from film.html, with no video file ({:.1} MB in the folder, the engine is fetched on the first play). Put the folder on your site, then:", dir.join("index.html").display(), weight as f64 / 1e6);
                println!("{frame}");
                bare::told(&washed).iter().for_each(|t| println!("{t}"));
                println!("Add ?autoplay to the address to start it. Space plays and pauses, the arrows step a second. It needs a web server: a page opened as a file can not fetch the film.");
                return Ok(true);
            }
            let kind = if film.clear { "webm" } else { "mp4" };
            render_one(&film, file, &dir.join(format!("film.{kind}")).to_string_lossy(), &a)?;
            let px = render::over_grey(draw::Canvas::new(&film).average(&film, (film.dur * 0.6).min(film.dur - 0.01), 1, 0.0));
            let poster = image::RgbaImage::from_raw(film.w as u32, film.h as u32, px).ok_or("the picture could not be made")?;
            image::DynamicImage::ImageRgba8(poster).to_rgb8().save(dir.join("poster.jpg")).map_err(|e| format!("can't write the poster: {e}"))?;
            let page = include_str!("player.html").replace("__TITLE__", &title).replace("__W__", &film.w.to_string()).replace("__H__", &film.h.to_string()).replace("__VIDEO__", &format!("film.{kind}")).replace("__POSTER__", "poster.jpg").replace("__SOUND__", if film.cues.is_empty() { "false" } else { "true" });
            std::fs::write(dir.join("index.html"), page).map_err(|e| format!("can't write the page: {e}"))?;
            println!("{}  the player page, with film.{kind} and poster.jpg beside it. Put the folder on your site, then:", dir.join("index.html").display());
            println!("{frame}");
            println!("Add ?autoplay to the address to start it muted. Space plays and pauses, the arrows step a second.");
            Ok(true)
        }
        "read" => {
            let (text, fine, _) = read(&film);
            print!("{text}");
            if fine && !text.starts_with("This film has no words") {
                println!("Every line can be read in the time it is on screen.");
            }
            Ok(true)
        }
        "glance" => {
            let times = if a.at.is_empty() { (0..6).map(|i| film.end() * (i as f64 + 0.5) / 6.0).collect() } else { a.at.clone() };
            for t in times {
                print!("{}", glance(&film, t)?);
            }
            Ok(true)
        }
        "facts" => {
            let Some(&t) = a.at.first().filter(|_| a.at.len() == 1) else {
                let seen = see::facts(&film, if a.big { 24 } else { 12 }, &a.at, usize::MAX)?;
                if a.json {
                    let [floats, inside, edges] = clear::resting(&film);
                    println!("{}", json!({"moments": seen.times, "facts": seen.text, "nearer": clear::nearer(&film), "floats": floats, "inside": inside, "edges": edges, "twice": clear::twice(&film), "turns": turn::told(&film), "lights": clear::lights(&film), "steam": vapor::shades(&film), "brinks": clear::brinks(&film), "screens": clear::screens(&film).into_iter().map(|s| s.1.text).collect::<Vec<_>>(), "causes": cause::tell(&film)}));
                } else {
                    let [floats, inside, edges] = clear::resting(&film);
                    let list = |title: &str, all: Vec<String>| if all.is_empty() { String::new() } else { format!("\n{title}:\n{}\n", all.join("\n")) };
                    let near = list("Cards that turn over", turn::told(&film)) + &list("Nearer the camera than what the shot is about", clear::nearer(&film)) + &list("Stands still and touches nothing", floats) + &list("One inside the other", inside) + &list("Stands over an edge", edges) + &list("Sized twice", clear::twice(&film)) + &list("A light goes on", clear::lights(&film)) + &list("The ground ends", clear::brinks(&film)) + &list("On a screen", clear::screens(&film).into_iter().map(|s| s.1.text).collect()) + &list("Steam", vapor::shades(&film));
                    print!("{}{near}{}", seen.text, cause::tell(&film));
                }
                return Ok(true);
            };
            draw::TELL.store(true, std::sync::atomic::Ordering::Relaxed);
            let now = draw::shot(&film, t);
            draw::TELL.store(false, std::sync::atomic::Ordering::Relaxed);
            let soon = draw::shot(&film, t + 0.02);
            let mut items = vec![];
            let scene = film.scenes.iter().rev().find(|s| t >= s.start - 1e-9).unwrap_or(&film.scenes[0]);
            let on = scene.looks.iter().rev().find(|l| t - scene.start >= l.at && l.aim.is_some()).map_or("", |l| l.name.as_str());
            if let Some((z, c)) = now.lens.filter(|_| !a.json) {
                println!("camera  zoom {z:.2}  centre {:.0},{:.0}{}", c.x, c.y, if on.is_empty() { String::new() } else { format!("  on {on}") });
            }
            let marks = judge::facts(&film, t);
            let faces = veil::seen(&film, &now);
            let told: Vec<&film::story::Told> = scene.story.iter().filter(|l| (l.from..=l.to).contains(&(t - scene.start))).collect();
            for l in told.iter().filter(|_| !a.json) {
                println!("story  {}  ({:.2}–{:.2} s)  {}", l.line, scene.start + l.from, scene.start + l.to, l.did);
            }
            for f in &now.facts {
                let n = &film.scenes[f.scene].nodes[f.node];
                let r = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.rect);
                let next = soon.facts.iter().find(|g| (g.scene, g.node) == (f.scene, f.node)).map_or(f.rect, |g| g.rect);
                let speed = (next.center() - f.rect.center()).hypot() / 0.02;
                let here = t - film.scenes[f.scene].start;
                let size = if let Some(t) = n.text(here) { t.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max) * f.scale } else { 0.0 };
                if a.json {
                    items.push(json!({"element": n.title(here), "scene": film.scenes[f.scene].id, "x": r.x0.round(), "y": r.y0.round(), "width": r.width().round(), "height": r.height().round(), "opacity": (f.opacity * 100.0).round() / 100.0, "speed": speed.round(), "font_size": size.round(), "baselines": see::rows(&f.base)}));
                    if let (Some((times, how)), Some(last)) = (f.letters.first().filter(|_| size > 0.0).and_then(|l| draw::pressed(*l)), items.last_mut()) {
                        last["pressed"] = json!({"times": (times * 10.0).round() / 10.0, "how": how});
                    }
                } else {
                    let text = if size > 0.0 { format!("  text {size:.0}px{}{}{}", squeeze(f.letters.first()), see::baselines(&f.base), see::alone(&film, f.scene, f.node, size)) } else { String::new() };
                    let moving = if speed > 1.0 { format!("  moving {speed:.0}px/s") } else { String::new() };
                    let fade = if f.opacity < 0.995 { format!("  opacity {:.2}", f.opacity) } else { String::new() };
                    println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}{text}{fade}{moving}{}", "  ".repeat(n.parents.len()), n.title(here), r.x0, r.y0, r.width(), r.height(), cause::of(&film, f.scene, &n.label));
                    if let Kind::Clip(clip::Clip { spots: Some(s), .. }) = &n.kind {
                        let after = soon.facts.iter().find(|g| (g.scene, g.node) == (f.scene, f.node));
                        for (i, full, seen) in f.props.iter().filter(|p| s.names[p.0].1).take(40) {
                            let speed = after.and_then(|g| g.props.iter().find(|p| p.0 == *i)).map_or(0.0, |p| (p.1.center() - full.center()).hypot() / 0.02);
                            let share = seen.width().max(0.0) * seen.height().max(0.0) / full.area().max(1.0);
                            let cut = if share < 0.005 { "  out of the picture".into() } else if share < 0.98 { format!("  {:.0}% inside the frame", share * 100.0) } else { String::new() };
                            println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}  3D{cut}{}", "  ".repeat(n.parents.len() + 1), s.names[*i].0, full.x0, full.y0, full.width(), full.height(), if speed > 1.0 { format!("  moving {speed:.0}px/s") } else { String::new() });
                        }
                    }
                    if let Kind::Drawing(d) = &n.kind {
                        for ((piece, r, size, seen, _), l) in f.words.iter().zip(&f.letters).filter(|w| w.0.3 > 0.02) {
                            let said = d.pieces[*piece].word.as_ref().map_or("", |w| w.0.as_str());
                            let fade = if *seen < 0.995 { format!("  opacity {seen:.2}") } else { String::new() };
                            println!("{}\"{said}\"  x {:.0}  y {:.0}  {:.0}×{:.0}  text {size:.0}px{}{fade}", "  ".repeat(n.parents.len() + 1), r.x0, r.y0, r.width(), r.height(), squeeze(Some(l)));
                        }
                        let mut named: Vec<(usize, vello_cpu::kurbo::Rect, f64)> = vec![];
                        for (piece, r, seen, _) in &f.parts {
                            let Some(&g) = d.pieces[*piece].groups.iter().find(|g| d.groups[**g].name.starts_with(['#', '.'])) else { continue };
                            match named.iter_mut().find(|x| x.0 == g) {
                                Some(x) => (x.1, x.2) = (x.1.union(*r), x.2.max(*seen)),
                                None => named.push((g, *r, *seen)),
                            }
                        }
                        for (g, r, seen) in named.iter().take(24) {
                            let fade = if *seen < 0.995 { format!("  opacity {seen:.2}") } else { String::new() };
                            println!("{}{}  x {:.0}  y {:.0}  {:.0}×{:.0}  drawn{fade}{}", "  ".repeat(n.parents.len() + 1), d.groups[*g].name, r.x0, r.y0, r.width(), r.height(), cause::of(&film, f.scene, &d.groups[*g].name));
                        }
                    }
                }
            }
            if a.json {
                let camera = now.lens.map(|(z, c)| json!({"zoom": (z * 100.0).round() / 100.0, "x": c.x.round(), "y": c.y.round(), "on": on}));
                let at = film.scenes.iter().position(|s| std::ptr::eq(s, scene)).unwrap_or(0);
                let mut all = json!({"time": t, "camera": camera, "story": told.iter().map(|l| json!({"line": l.line, "from": scene.start + l.from, "to": scene.start + l.to, "does": l.did})).collect::<Vec<_>>(), "elements": items, "marks": marks});
                if !faces.is_empty() {
                    all["faces"] = faces.iter().map(|(who, r)| json!({"in": who, "x": r.x0.round(), "y": r.y0.round(), "width": r.width().round(), "height": r.height().round()})).collect();
                }
                if !film.causes.is_empty() {
                    all["causes"] = cause::json(&film, at);
                }
                let changing = carry::now(&film, at, t - scene.start);
                if !changing.is_empty() {
                    all["changing"] = json!(changing);
                }
                println!("{all}");
            } else {
                marks.iter().for_each(|m| println!("{m}"));
                faces.iter().for_each(|(who, r)| println!("{}", veil::line(who, *r)));
                let at = film.scenes.iter().position(|s| std::ptr::eq(s, scene)).unwrap_or(0);
                let shown: Vec<&str> = now.facts.iter().flat_map(|f| { let n = &film.scenes[f.scene].nodes[f.node]; let inner: Vec<&str> = if let Kind::Drawing(d) = &n.kind { d.groups.iter().map(|g| g.name.as_str()).collect() } else { vec![] }; inner.into_iter().chain([n.label.as_str()]) }).collect();
                carry::now(&film, at, t - scene.start).iter().for_each(|l| println!("{l}"));
                print!("{}", cause::rest(&film, at, &shown));
            }
            Ok(true)
        }
        "still" => {
            let times = if a.at.is_empty() { vec![film.dur / 2.0] } else { a.at.clone() };
            let name = a.out.unwrap_or("still.png".into());
            film::picture(&name)?;
            if a.on.is_some() || a.marks {
                let list = if a.marks { check_one(file, false, a.size, false, true)?.map_or(vec![], |x| x.2) } else { vec![] };
                let marks = if !a.marks { vec![] } else if a.at.is_empty() { see::marked(&film, &list, 4, |_| true) } else { a.at.iter().map(|t| see::marks_at(&film, &list, *t)).collect() };
                if a.marks {
                    numbered(&list);
                }
                let many = if a.marks { marks.len() } else { a.at.len().max(1) };
                if many == 0 {
                    println!("No picture: nothing in this list has a place in the frame.");
                }
                for i in 0..many {
                    let t = if a.marks { Some(marks[i].t) } else { a.at.get(i).copied() };
                    let file = if many == 1 { name.clone() } else { format!("{}-{}.png", name.trim_end_matches(".png"), t.map_or("best".into(), |t| format!("{t:.2}"))) };
                    let (page, text) = if let Some(who) = a.on.as_deref().filter(|_| !a.marks) {
                        see::close(&film, who, t)?
                    } else {
                        let wide = if film.w >= film.h { 960 } else { (960.0 * film.w as f64 / film.h as f64) as u32 };
                        (see::draw_marks(&film, &list, &marks[i], wide)?, format!("{:.2}s  boxes: {}", marks[i].t, if marks[i].on.is_empty() { "none at this moment".into() } else { marks[i].on.iter().map(|o| (o.0 + 1).to_string()).collect::<Vec<_>>().join(", ") }))
                    };
                    film::free(&file)?;
                    image::DynamicImage::ImageRgba8(page).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {text}");
                }
                past::looked(&film, Path::new(a.files.first().map_or("", String::as_str)), &a.at, false);
                return Ok(true);
            }
            let mut canvas = draw::Canvas::new(&film);
            for t in &times {
                let px = canvas.average(&film, *t, 1, 0.0);
                let file = if times.len() == 1 { name.clone() } else { format!("{}-{t}.png", name.trim_end_matches(".png")) };
                if film.clear {
                    film::free(&file)?;
                    image::save_buffer(&file, &render::straight(px), film.w as u32, film.h as u32, image::ExtendedColorType::Rgba8).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {t:.2}s  {:.0} ms, see-through", ms());
                    continue;
                }
                let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
                let long = film.w.max(film.h) as f64;
                if a.big || long <= 960.0 {
                    film::free(&file)?;
                    image::save_buffer(&file, &rgb, film.w as u32, film.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| format!("can't write {file}: {e}"))?;
                    println!("{file}  {t:.2}s  {:.0} ms", ms());
                    continue;
                }
                let (w, h) = ((film.w as f64 * 960.0 / long).round() as u32, (film.h as f64 * 960.0 / long).round() as u32);
                let full = image::RgbImage::from_raw(film.w as u32, film.h as u32, rgb).ok_or("the picture has the wrong size")?;
                film::free(&file)?;
                image::imageops::resize(&full, w, h, image::imageops::FilterType::CatmullRom).save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
                println!("{file}  {t:.2}s  {:.0} ms  {w}×{h}, --big for all {}×{} pixels", ms(), film.w, film.h);
            }
            past::looked(&film, Path::new(a.files.first().map_or("", String::as_str)), &times, false);
            Ok(true)
        }
        "sheet" => {
            if a.on.is_some() {
                return Err("--on works with still, sheet --around, render and machines, not with sheet without --around".into());
            }
            let file = a.out.unwrap_or("sheet.png".into());
            film::picture(&file)?;
            let seen = see::facts(&film, 12, &a.at, usize::MAX)?;
            film::free(&file)?;
            image::DynamicImage::ImageRgba8(see::sheet(&film, &seen, a.big, false)?).to_rgb8().save(&file).map_err(|e| format!("can't write {file}: {e}"))?;
            past::looked(&film, Path::new(a.files.first().map_or("", String::as_str)), &seen.times, a.at.is_empty());
            println!("{file}  left to right, then down:");
            seen.notes.iter().for_each(|n| println!("  {n}"));
            Ok(true)
        }
        "diff" => {
            let other = a.files.get(1).ok_or("diff needs two films: the old one, then the new one")?;
            let old = past::whole(Path::new(file), &past::text(Path::new(file))?);
            let Some(new) = open(other, a.json, a.size)? else { return Ok(false) };
            if a.json {
                let (list, same) = check::diff(&film, &new);
                let items: Vec<_> = list.iter().map(|(n, w, x, y)| json!({"element": n, "changed": w, "from": (x * 100.0).round() / 100.0, "to": (y * 100.0).round() / 100.0})).collect();
                println!("{}", json!({"changed": items, "unchanged": same, "old_length": film.dur, "new_length": new.dur}));
            } else {
                let (said, n, same) = back::told(&film, &old, &new, &past::whole(Path::new(other), &past::text(Path::new(other))?), 24);
                println!("{said}{n} changed, {same} unchanged, compared in {:.0} ms", ms());
            }
            Ok(true)
        }
        _ => {
            let out = a.out.clone().unwrap_or(format!("film.{}", a.format));
            render_one(&film, file, &out, &a)?;
            if a.part.is_none() {
                let all = a.data.as_ref().map(|d| rows(d)).transpose()?.unwrap_or_default();
                let n = a.row.unwrap_or(1) - 1;
                let of = stale::Way { file: a.data.clone(), row: stale::row_names(&all).get(n).cloned(), ..way(&a) };
                stale::remember(file, &out, &of, all.get(n).map_or(&[], |r| r.as_slice()))?;
            }
            Ok(true)
        }
    }
}

const THREADS: &str = "--threads needs a whole number from 1 to 512, like --threads 2";

fn threads(v: &str) -> Option<usize> {
    v.parse().ok().filter(|n| (1..=512).contains(n))
}

fn idle(set: &[(String, String)]) -> Vec<String> {
    let (gone, known) = film::unused(set);
    let known: Vec<&str> = known.iter().map(String::as_str).collect();
    let help = |name: &str| match steps::nearest(name, &known) {
        Some(k) => format!("Did you mean {k}?"),
        None if known.is_empty() => "It takes no values".into(),
        None => format!("It takes: {}{}", known[..known.len().min(12)].join(", "), if known.len() > 12 { format!(" and {} more", known.len() - 12) } else { String::new() }),
    };
    gone.iter().map(|n| format!("warning --set {n} changes nothing: the film has no {{{{{n}}}}}. {}", help(n))).collect()
}

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().replacen("--threads=", "--threads ", 1)).collect();
    if let Some(n) = given.join(" ").split(' ').skip_while(|a| *a != "--threads").nth(1).and_then(threads) {
        unsafe { std::env::set_var("PF_CORES", n.to_string()) };
    }
    #[cfg(target_os = "linux")]
    if ["XDG_RUNTIME_DIR", "WAYLAND_DISPLAY"].iter().all(|k| std::env::var_os(k).is_none_or(|v| v.is_empty())) {
        unsafe { std::env::set_var("XDG_RUNTIME_DIR", "/nonexistent") };
    }
    if std::env::var_os("PF_CHIP_TRIAL").is_none()
        && let Some(code) = guard::stand()
    {
        std::process::exit(code);
    }
    memo::seal();
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let _ = rayon::ThreadPoolBuilder::new().num_threads(room::cores(all)).build_global();
    world::chip::OURS.store(true, std::sync::atomic::Ordering::SeqCst);
    if std::env::var_os("PF_CHIP_TRIAL").is_some() {
        render::try_chip();
        return ExitCode::SUCCESS;
    }
    if let Some(why) = guard::fell() {
        world::chip::fell(why);
    }
    let done = run();
    using::rest();
    let mut asked = std::env::args().skip(1);
    let command = asked.next().unwrap_or_default();
    let film = asked.find(|f| f.ends_with(".html")).unwrap_or("answer.html".into());
    fit::end(&keep(&film, &command));
    let (set, films) = SET.get().cloned().unwrap_or_default();
    let sure = done.is_ok() || films == 1 && set.iter().all(|s| !s.1.contains("{{"));
    for f in world::chip::fault().into_iter().chain(idle(&set).into_iter().filter(|_| sure)) {
        if matches!(command.as_str(), "mcp" | "part-here") || std::env::args().any(|a| a == "--json") {
            eprintln!("{f}");
        } else {
            fit::last(&f);
        }
    }
    match done {
        Ok(true) => ExitCode::from(guard::done(0)),
        Ok(false) => ExitCode::from(guard::done(1)),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(guard::done(2))
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_draft_with_causes_asks_the_physics_only_a_few_times() {
        let brief = "# Brief\nEach film is a real 3D scene.\n\n## 1. Parcelo (moving boxes)\n- **Shape:** Tall (1080x1920). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Pack less stress\" / \"We carry it all\" / \"Parcelo\"\n- **Mood:** Friendly, cheerful\n- **Colours:** Cardboard (#C99A62), teal (#1F8A8C), cream (#FFF6E6), coral (#F2705B)\n- **What is seen and moves:** An open cardboard box stands on the floor. A lamp, a ball, a stack of books and a small chair hop into it one by one. The flaps fold shut and a strip of tape runs across. More closed boxes stack up around it, and the camera pulls back to show the neat stack for the close.\n";
        let d = std::env::temp_dir().join(format!("pf-count-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos()));
        std::fs::create_dir_all(&d).unwrap();
        crate::physics::WORK.set((0, 0.0));
        let _look = crate::clip::LOOK.write().unwrap_or_else(|e| e.into_inner());
        let made = crate::drafted(brief, Some(1), &d.join("count-test.html"));
        let (runs, seconds) = crate::physics::WORK.with_borrow(|w| *w);
        let _ = std::fs::remove_dir_all(&d);
        let made = made.unwrap_or_else(|m| panic!("{m}"));
        assert!(made.film.contains(" ends + "), "{}", made.film);
        assert!(!made.more.contains("does not come to rest"), "{}", made.more);
        println!("the physics ran {runs} times over {seconds:.0} s of falling");
        assert!(runs > 0 && runs <= 60 && seconds < 600.0, "the physics ran {runs} times over {seconds:.0} s of falling");
    }
}
