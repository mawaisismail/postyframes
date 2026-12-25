use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    pub name: &'static str,
    words: &'static str,
    pub dense: f64,
    pub stiff: f64,
    pub press: f64,
    pub loss: f64,
    pub rough: f64,
    pub grain: Option<[f64; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Build {
    Plate,
    Table,
    Floor,
    Bar,
    Box,
    Shell,
    Solid,
    Frame,
    Bag,
    Ball,
    Sheet,
    Links,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named {
    pub name: &'static str,
    words: &'static str,
    pub build: Build,
    pub stuff: usize,
    pub size: f64,
    pub thick: f64,
}

pub fn stuffs() -> &'static [Stuff] {
    static ALL: OnceLock<Vec<Stuff>> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../assets/stuff.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
            let part: Vec<&str> = l.split('|').map(str::trim).collect();
            let n = |s: &str| s.split_whitespace().filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<f64>>();
            let [dense, stiff, press, loss, rough] = n(part.get(2)?)[..] else { return None };
            let grain = part.get(3).and_then(|g| n(g).try_into().ok());
            Some(Stuff { name: part[0], words: part[1], dense, stiff: stiff * 1e9, press: press * 1e9, loss, rough: rough * 1e-3, grain })
        }).collect()
    })
}

pub fn things() -> &'static [Named] {
    static ALL: OnceLock<Vec<Named>> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../assets/named.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| {
            let part: Vec<&str> = l.split('|').map(str::trim).collect();
            let v: Vec<&str> = part.get(2)?.split_whitespace().collect();
            let build = match *v.first()? {
                "plate" => Build::Plate,
                "table" => Build::Table,
                "floor" => Build::Floor,
                "bar" => Build::Bar,
                "box" => Build::Box,
                "shell" => Build::Shell,
                "solid" => Build::Solid,
                "frame" => Build::Frame,
                "bag" => Build::Bag,
                "air-ball" => Build::Ball,
                "links" => Build::Links,
                _ => Build::Sheet,
            };
            Some(Named { name: part[0], words: part[1], build, stuff: stuff(v.get(1)?)?, size: v.get(2)?.parse().ok()?, thick: v.get(3)?.parse().ok()? })
        }).collect()
    })
}

pub fn stuff(word: &str) -> Option<usize> {
    let hit = |w: &str| stuffs().iter().position(|s| s.name == w || s.words.split(' ').any(|x| x == w));
    hit(word).or_else(|| word.strip_suffix('s').and_then(hit))
}

pub fn thing(word: &str) -> Option<&'static Named> {
    let hit = |w: &str| things().iter().find(|s| s.name == w || s.words.split(' ').any(|x| x == w));
    hit(word).or_else(|| word.strip_suffix("es").and_then(hit)).or_else(|| word.strip_suffix('s').and_then(hit))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Hit,
    Slide,
    Roll,
    Whoosh,
    Cloth,
    Paper,
    Tear,
    Creak,
    Click,
    Keys,
    Step,
    Break,
    Pour,
    Drip,
    Splash,
    Stream,
    Rain,
    Sea,
    Fire,
    Wind,
    Air,
    Crickets,
    Hum,
    Rise,
    Boom,
    Ui,
    Chime,
}

const ACTS: [(Act, &str, &str); 27] = [
    (Act::Hit, "hit", "hits lands land landing drop drops dropped falls fall fallen knock knocks bump thud thump clunk clank clink clang slam slams strike struck tap put set placed rattle bounce bounces contact"),
    (Act::Slide, "slide", "slides sliding scrape scrapes scraping drag drags dragged dragging push pushed grind"),
    (Act::Roll, "roll", "rolls rolling"),
    (Act::Whoosh, "whoosh", "swish swoosh swing swings flies fly flying pass passing throw thrown dash zoom"),
    (Act::Cloth, "rustle", "rustling flutter flap flapping unfold unfolds cape sleeve"),
    (Act::Paper, "crumple", "crumpled crumpling crinkle fold folds folding page-turn turn-page turned"),
    (Act::Tear, "tear", "tears tearing rip rips ripped torn peel peels unzip zip zipper velcro"),
    (Act::Creak, "creak", "creaks creaking squeak squeaks squeal squeaky"),
    (Act::Click, "click", "clicks switch latch lock locks unlock snap shutter button lighter"),
    (Act::Keys, "typing", "type types keyboard typewriter keystrokes"),
    (Act::Step, "footsteps", "footstep step steps walk walks walking run runs running walker stomp"),
    (Act::Break, "break", "breaks breaking broken shatter shatters shattering smash smashes crash crack cracks"),
    (Act::Pour, "pour", "pours pouring fill fills filling poured"),
    (Act::Drip, "drip", "drips dripping droplet drops-of-water plop bubble bubbles"),
    (Act::Splash, "splash", "splashes splashing plunge"),
    (Act::Stream, "stream", "brook creek river waterfall fountain tap-water"),
    (Act::Rain, "rain", "raining drizzle shower"),
    (Act::Sea, "sea", "ocean waves surf beach shore"),
    (Act::Fire, "fire", "campfire fireplace burn burns burning flame flames crackle crackling bonfire candle"),
    (Act::Wind, "wind", "windy breeze gust gusts storm"),
    (Act::Air, "room-tone", "ambience atmosphere silence city traffic office"),
    (Act::Crickets, "crickets", "cricket night cicadas"),
    (Act::Hum, "hum", "humming buzz buzzing motor engine fridge"),
    (Act::Rise, "riser", "rise rises rising build-up"),
    (Act::Boom, "boom", "impact explosion sub-hit cinematic thunder"),
    (Act::Ui, "interface", "ui app"),
    (Act::Chime, "chime", "chimes accent tone note ping sparkle shimmer jingle"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Tap,
    Hover,
    On,
    Off,
    Open,
    Close,
    Success,
    Error,
    Notify,
    Send,
    Receive,
    Delete,
    Select,
    Type,
}

const SIGNS: [(Sign, &str, &str); 14] = [
    (Sign::Tap, "tap", "press pressed button"),
    (Sign::Hover, "hover", "focus"),
    (Sign::On, "toggle-on", "on enable enabled start toggle"),
    (Sign::Off, "toggle-off", "off disable disabled stop"),
    (Sign::Open, "open", "opens opening expand show menu"),
    (Sign::Close, "close", "closes closing collapse hide dismiss"),
    (Sign::Success, "success", "done complete completed confirm confirmed paid saved win"),
    (Sign::Error, "error", "fail failed wrong denied warning invalid"),
    (Sign::Notify, "notification", "notify alert reminder"),
    (Sign::Send, "send", "sent submit upload"),
    (Sign::Receive, "message", "receive received incoming download"),
    (Sign::Delete, "delete", "deleted remove removed trash"),
    (Sign::Select, "select", "selected choose pick check checked tab"),
    (Sign::Type, "key", "keypress letter"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub stuff: usize,
    pub build: Build,
    pub size: f64,
    pub thick: f64,
    pub name: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tread {
    pub nth: usize,
    pub left: bool,
    pub load: f64,
    pub down: f64,
    pub along: f64,
    pub turn: f64,
    pub flat: f64,
    pub tone: u64,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub act: Act,
    pub said: String,
    pub a: Part,
    pub b: Option<Part>,
    pub sure: (bool, bool),
    pub mass: Option<f64>,
    pub speed: Option<f64>,
    pub far: Option<f64>,
    pub side: Option<f64>,
    pub room: Option<f64>,
    pub long: Option<f64>,
    pub heavy: f64,
    pub grow: f64,
    pub hard: f64,
    pub bright: f64,
    pub loud: f64,
    pub count: Option<usize>,
    pub sign: Sign,
    pub voice: Option<usize>,
    pub root: f64,
    pub minor: bool,
    pub pitch: f64,
    pub quick: bool,
    pub sized: bool,
    pub curve: Vec<[f64; 3]>,
    pub slip: Vec<f64>,
    pub tread: Option<Tread>,
    pub joint: Option<f64>,
    pub seed: u64,
    pub made: u8,
}

pub const MADE: u8 = 1;

pub fn plain(act: Act) -> Recipe {
    let part = Part { stuff: stuff("wood").unwrap_or(0), build: Build::Plate, size: 0.25, thick: 0.012, name: None };
    Recipe { act, said: String::new(), a: part, b: None, sure: (false, false), mass: None, speed: None, far: None, side: None, room: None, long: None, heavy: 1.0, grow: 1.0, hard: 1.0, bright: 0.0, loud: 0.0, count: None, sign: Sign::Tap, voice: None, root: 440.0, minor: false, pitch: 0.0, quick: false, sized: false, curve: vec![], slip: vec![], tread: None, joint: None, seed: 1, made: MADE }
}

const IDLE: &str = "a an the of and its is it sound sounds effect noise very one from to by as with that this some quite rather onto over up down out through real realistic short-lived away feel like for old new thing per each when while mouse frying computer light-switch glasses";
const SPLIT: [&str; 7] = ["on", "onto", "against", "into", "across", "upon", "along"];

pub const DIALS: [(&str, &str); 9] = [
    ("weight", "heavy, light, or 3 kg"),
    ("size", "big, small, huge, tiny, thick, thin, or 30 cm"),
    ("speed", "hard, soft, fast, slow, or 4 m/s"),
    ("distance", "close, far, distant, or 6 m away"),
    ("side", "left, right"),
    ("room", "dry, outside, room, hall, church"),
    ("tone", "bright, dull, muffled, deep, high"),
    ("length", "short, long, or 2 s"),
    ("level", "loud, quiet"),
];

fn number(w: &str, next: Option<&&str>) -> Option<(f64, String, bool)> {
    let end = w.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(w.len());
    let v: f64 = w[..end].parse().ok()?;
    let own = &w[end..];
    if !own.is_empty() {
        return Some((v, own.to_string(), false));
    }
    next.map(|n| (v, n.to_string(), true))
}

pub fn read(words: &str) -> Result<(Recipe, Vec<String>), String> {
    let low = words.to_lowercase().replace("room tone", "room-tone");
    let list: Vec<&str> = low.split(|c: char| c.is_whitespace() || ",;:!?()\"".contains(c)).map(|w| w.trim_matches(['.', '\''])).filter(|w| !w.is_empty()).collect();
    let mut r = plain(Act::Hit);
    r.said = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let ui = list.iter().any(|w| ["ui", "interface", "app", "menu", "toggle", "notification"].contains(w));
    let (mut act, mut sign): (Option<Act>, Option<Sign>) = (None, None);
    let mut lost = vec![];
    let mut sides: [(Option<usize>, Option<&'static Named>); 2] = [(None, None); 2];
    let mut k = 0;
    let mut i = 0;
    while i < list.len() {
        let w = list[i];
        i += 1;
        let vessel = |n: &str| n == "glass" || thing(n).is_some_and(|t| matches!(t.build, Build::Shell | Build::Box));
        if stuff(w).is_some_and(|s| stuffs()[s].name == "water") && list.get(i).is_some_and(|n| vessel(n)) {
            continue;
        }
        if SPLIT.contains(&w) && !(ui && w == "on") {
            if sides[0] != (None, None) || act.is_some() {
                k = 1;
            }
            continue;
        }
        if let Some((v, unit, two)) = number(w, list.get(i)) {
            let used = match unit.as_str() {
                "s" | "sec" | "seconds" | "second" => { r.long = Some(v.clamp(0.02, 600.0)); true }
                "ms" => { r.long = Some((v / 1000.0).clamp(0.02, 600.0)); true }
                "kg" => { r.mass = Some(v.clamp(0.0005, 5000.0)); true }
                "g" => { r.mass = Some((v / 1000.0).clamp(0.0005, 5000.0)); true }
                "m/s" => { r.speed = Some(v.clamp(0.02, 80.0)); true }
                "cm" => { r.grow = -(v / 100.0).clamp(0.002, 20.0); true }
                "mm" => { r.grow = -(v / 1000.0).clamp(0.002, 20.0); true }
                "m" => {
                    let away = |n: usize| list.get(n).is_some_and(|x| *x == "away" || *x == "far" || *x == "distance");
                    if away(i + two as usize) { r.far = Some(v.clamp(0.1, 300.0)) } else { r.grow = -v.clamp(0.002, 20.0) }
                    true
                }
                "hz" => { r.root = v.clamp(20.0, 12000.0); r.pitch = 1.0; true }
                "x" | "times" => { r.count = Some((v as usize).clamp(1, 200)); true }
                _ => false,
            };
            i += (used && two) as usize;
            if !used {
                match list.get(i) {
                    Some(n) if thing(n).is_some() || ACTS.iter().any(|a| a.1 == *n || a.2.split(' ').any(|x| x == *n)) => r.count = Some((v as usize).clamp(1, 200)),
                    _ => lost.push(w.to_string()),
                }
            }
            continue;
        }
        let next = list.get(i).copied().unwrap_or("");
        let known = match w {
            "heavy" => { r.heavy *= 3.0; true }
            "light" if next != "switch" => { r.heavy *= 0.35; true }
            "light" => true,
            "lightweight" => { r.heavy *= 0.3; true }
            "big" | "large" | "wide" => { r.grow = r.grow.abs() * 1.8; true }
            "huge" | "giant" | "massive" => { r.grow = r.grow.abs() * 3.0; true }
            "small" | "little" => { r.grow = r.grow.abs() * 0.55; true }
            "tiny" => { r.grow = r.grow.abs() * 0.3; true }
            "thick" => { r.a.thick = -1.7; true }
            "thin" => { r.a.thick = -0.55; true }
            "hollow" | "empty" => { r.a.build = Build::Box; r.sure.1 = true; true }
            "solid" | "full" => { r.a.build = Build::Solid; r.sure.1 = true; true }
            "hard" | "fast" | "quick" | "strong" | "violent" | "quickly" => { r.hard *= 1.9; r.quick = true; true }
            "soft" | "softly" | "gentle" | "gently" | "slow" | "slowly" | "careful" => { r.hard *= 0.42; true }
            "loud" => { r.loud += 6.0; true }
            "quiet" | "faint" | "subtle" => { r.loud -= 8.0; true }
            "bright" | "sharp" | "crisp" => { r.bright += 0.6; true }
            "dull" | "muffled" | "dark" | "warm" => { r.bright -= 0.7; true }
            "deep" | "low" => { r.pitch -= 0.35; r.bright -= 0.2; true }
            "high" => { r.pitch += 0.35; true }
            "close" if !(ui && sign.is_none()) => { r.far = Some(0.6); true }
            "near" | "nearby" => { r.far = Some(1.2); true }
            "far" => { r.far = Some(12.0); true }
            "distant" => { r.far = Some(35.0); true }
            "left" => { r.side = Some(-0.7); true }
            "right" => { r.side = Some(0.7); true }
            "middle" | "centre" | "center" => { r.side = Some(0.0); true }
            "dry" => { r.room = Some(0.0); true }
            "outside" | "outdoor" | "outdoors" => { r.room = Some(0.02); true }
            "room" | "indoors" | "inside" | "kitchen" => { r.room = Some(0.3); true }
            "hall" | "garage" | "warehouse" | "corridor" => { r.room = Some(0.65); true }
            "church" | "cave" | "cathedral" => { r.room = Some(1.0); true }
            "short" => { r.long = Some(-0.5); true }
            "long" => { r.long = Some(-2.2); true }
            "minor" | "sad" => { r.minor = true; true }
            "in" | "at" => true,
            _ => IDLE.split(' ').any(|x| x == w),
        };
        if known {
            continue;
        }
        let found_sign = SIGNS.iter().find(|s| s.1 == w || s.2.split(' ').any(|x| x == w)).map(|s| s.0);
        if let Some(s) = found_sign.filter(|_| ui || !matches!(w, "tap" | "press" | "button" | "on" | "off" | "open" | "opens" | "close" | "closes" | "letter" | "start" | "stop" | "key" | "show" | "check" | "pick" | "opening" | "closing")) {
            if sign.is_none() || matches!(sign, Some(Sign::Tap | Sign::Open)) && !matches!(s, Sign::Tap) {
                sign = Some(s);
            }
            act = Some(Act::Ui);
            continue;
        }
        let verb = ACTS.iter().find(|a| a.1 == w || a.2.split(' ').any(|x| x == w)).map(|a| a.0);
        if let Some(a) = verb {
            let weak = |a: Act| matches!(a, Act::Hit | Act::Click);
            if act.is_none() || act.is_some_and(weak) && !weak(a) || a == Act::Break {
                act = Some(a);
            }
            r.quick |= matches!(w, "run" | "runs" | "running");
            if matches!(w, "slam" | "slams" | "smash" | "crash" | "stomp") { r.hard *= 1.7 }
            if matches!(w, "tap" | "put" | "set" | "placed") { r.hard *= 0.5 }
            if w == "steps" || w == "footsteps" || w == "walking" || w == "running" { r.count = r.count.or(Some(0)) }
            if matches!(w, "typing" | "keyboard" | "bubbles" | "dripping" | "keystrokes") { r.count = r.count.or(Some(0)) }
            continue;
        }
        if let Some(t) = thing(w).filter(|_| stuffs().iter().all(|s| s.name != w)) {
            if sides[k].1.is_none() {
                sides[k].1 = Some(t);
            } else if k == 0 {
                sides[0].0 = sides[0].0.or(sides[0].1.map(|f| f.stuff));
                sides[0].1 = Some(t);
            }
            continue;
        }
        if let Some(s) = stuff(w) {
            let at = if sides[k].0.is_some() && k == 0 { 1 } else { k };
            sides[at].0 = sides[at].0.or(Some(s));
            continue;
        }
        lost.push(w.to_string());
    }
    if act.is_none() && sides[0] == (None, None) && !ui {
        return Err(format!("sound \"{}\" names nothing that can be made. Say what happens and to what, like \"heavy wooden lid on a table, close\" or \"soft whoosh\". `postyframes sounds` lists all of it", r.said));
    }
    let make = |(s, t): (Option<usize>, Option<&'static Named>), usual: Option<Part>| -> Option<Part> {
        match (s, t) {
            (None, None) => usual,
            (s, Some(t)) => Some(Part { stuff: s.unwrap_or(t.stuff), build: t.build, size: t.size, thick: t.thick, name: Some(t.name) }),
            (Some(s), None) => Some(Part { stuff: s, build: usual.map_or(Build::Plate, |u| u.build), size: usual.map_or(0.25, |u| u.size), thick: usual.map_or(0.012, |u| u.thick), name: None }),
        }
    };
    let (thick, forced) = (r.a.thick, r.sure.1.then_some(r.a.build));
    let first = plain(Act::Hit).a;
    r.sure = (sides[0].0.is_some() || sides[0].1.is_some(), sides[1] != (None, None));
    r.a = make(sides[0], Some(first)).unwrap_or(first);
    if sides[0].1.is_none() {
        let name = stuffs()[r.a.stuff].name;
        r.a.build = match name { "stone" | "concrete" | "brick" | "ice" | "wax" | "bone" => Build::Solid, "rubber" => Build::Ball, "leather" | "flesh" | "bread" | "foam" | "fabric" => Build::Bag, "paper" => Build::Sheet, "cardboard" => Build::Box, _ => r.a.build };
        if r.a.build == Build::Solid { (r.a.size, r.a.thick) = (0.12, 0.07) }
        if name == "glass" { (r.a.size, r.a.thick, r.a.build) = (0.09, 0.002, Build::Shell) }
        if name == "ceramic" { (r.a.size, r.a.thick, r.a.build) = (0.1, 0.004, Build::Shell) }
        if ["steel", "iron", "brass", "aluminium", "tin"].contains(&name) { r.a.thick = 0.003 }
        if name == "plastic" { r.a.thick = 0.003 }
        if r.a.build == Build::Bag { r.a.size = 0.35 }
    }
    if let Some(b) = forced { r.a.build = b }
    if thick < 0.0 { r.a.thick *= -thick }
    if r.a.build == Build::Solid && r.a.thick < r.a.size * 0.3 { r.a.thick = r.a.size * 0.5 }
    r.b = make(sides[1], None).map(|b| ground(b, sides[1].1.is_some()));
    if r.grow < 0.0 {
        r.sized = true;
        let k = -r.grow / r.a.size;
        r.grow = 1.0;
        (r.a.size, r.a.thick) = (r.a.size * k, r.a.thick * k.powf(0.6));
    }
    let k = r.grow;
    (r.a.size, r.a.thick, r.grow) = (r.a.size * k, r.a.thick * k.powf(0.6), 1.0);
    let soft = |p: &Part| ["fabric", "leather"].contains(&stuffs()[p.stuff].name);
    r.act = match act {
        Some(Act::Cloth) if stuffs()[r.a.stuff].name == "paper" => Act::Paper,
        Some(Act::Paper) if soft(&r.a) => Act::Cloth,
        Some(a) => a,
        None if ui => Act::Ui,
        None => match sides[0].0.map(|s| stuffs()[s].name) {
            Some("water") if sides[0].1.is_none() => Act::Stream,
            _ => Act::Hit,
        },
    };
    r.sign = sign.unwrap_or(Sign::Tap);
    if r.act == Act::Ui || r.act == Act::Chime {
        r.voice = sides[0].0.map(|s| match stuffs()[s].name { "glass" | "ice" | "ceramic" => 0, "wood" | "bamboo" | "plywood" | "cork" | "cardboard" | "bone" => 1, "steel" | "iron" | "brass" | "aluminium" | "tin" => 2, "plastic" | "rubber" => 4, _ => 3 });
    }
    if let Some(x) = r.long.filter(|x| *x < 0.0) {
        r.long = Some(-x * usual(&r));
    }
    Ok((r, lost))
}

pub fn ground(b: Part, named: bool) -> Part {
    let under = matches!(b.build, Build::Plate | Build::Sheet) && !named;
    if !under { return b }
    let hard = ["concrete", "stone", "brick", "ceramic", "ice"].contains(&stuffs()[b.stuff].name);
    Part { build: Build::Floor, size: 3.0, thick: if hard { 0.12 } else { 0.022 }, ..b }
}

pub fn usual(r: &Recipe) -> f64 {
    match r.act {
        Act::Whoosh => 0.5 / r.hard.powf(0.4),
        Act::Slide | Act::Roll => 0.8,
        Act::Cloth | Act::Paper => 0.7,
        Act::Tear => 0.6,
        Act::Creak => 0.8,
        Act::Keys => 1.5,
        Act::Pour => 2.0,
        Act::Rise => 1.6,
        Act::Stream | Act::Rain | Act::Sea | Act::Fire | Act::Wind | Act::Air | Act::Crickets | Act::Hum => 4.0,
        _ => 0.0,
    }
}

pub fn bed(a: Act) -> bool {
    matches!(a, Act::Stream | Act::Rain | Act::Sea | Act::Fire | Act::Wind | Act::Air | Act::Crickets | Act::Hum)
}

pub fn moving(a: Act) -> bool {
    matches!(a, Act::Whoosh | Act::Slide | Act::Roll | Act::Cloth | Act::Paper | Act::Tear | Act::Creak | Act::Rise)
}

impl Recipe {
    pub fn weight(&self) -> f64 {
        self.mass.unwrap_or_else(|| mass(&self.a) * self.heavy)
    }

    pub fn pace(&self) -> f64 {
        self.speed.unwrap_or_else(|| self.hard * match self.act {
            Act::Whoosh => 9.0,
            Act::Slide | Act::Roll => 0.8,
            Act::Break => 5.0,
            Act::Step => 1.0,
            Act::Cloth | Act::Paper | Act::Tear => 1.2,
            _ => 2.2,
        })
    }

    pub fn under(&self) -> Part {
        self.b.unwrap_or(Part { stuff: stuff("wood").unwrap_or(0), build: Build::Table, size: 1.3, thick: 0.028, name: Some("table") })
    }

    pub fn name(&self) -> String {
        if self.said.is_empty() { self.title() } else { self.said.clone() }
    }

    pub fn title(&self) -> String {
        let of = |p: &Part| { let s = stuffs()[p.stuff].name; p.name.map_or(s.to_string(), |n| if n == s { n.to_string() } else { format!("{s} {n}") }) };
        let act = ACTS.iter().find(|a| a.0 == self.act).map_or("", |a| a.1);
        match self.act {
            Act::Hit => format!("{} on {}", of(&self.a), of(&self.under())),
            Act::Slide | Act::Roll => format!("{} {act} on {}", of(&self.a), of(&self.under())),
            Act::Ui => format!("interface {}", SIGNS.iter().find(|s| s.0 == self.sign).map_or("", |s| s.1)),
            Act::Step => format!("footsteps on {}", of(&self.b.unwrap_or(self.a))),
            Act::Break | Act::Cloth | Act::Paper | Act::Tear | Act::Creak => format!("{} {act}", of(&self.a)),
            _ => act.to_string(),
        }
    }
}

pub fn mass(p: &Part) -> f64 {
    let (s, t, d) = (p.size, p.thick, stuffs()[p.stuff].dense);
    let v = match p.build {
        Build::Plate | Build::Sheet => s * s * 0.7 * t,
        Build::Table | Build::Floor => s * s * 0.6 * t,
        Build::Bar => s * t * t * 1.2,
        Build::Links => s * t * t * 2.5,
        Build::Box => s * s * 4.0 * t,
        Build::Shell => s * s * 2.8 * t,
        Build::Solid => s * t * t * 1.1,
        Build::Frame => s * t * t * 7.0,
        Build::Bag => s * s * t * 0.5,
        Build::Ball => s * s * 3.14 * t,
    };
    (v * d).clamp(0.0004, 3000.0)
}

pub fn guess(words: &str) -> (Option<usize>, Option<&'static Named>) {
    let mut out = (None, None);
    for w in words.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').flat_map(|w| std::iter::once(w).chain(w.split('-'))).filter(|w| w.len() > 2) {
        let w = w.trim_end_matches(|c: char| c.is_ascii_digit());
        out.1 = out.1.or_else(|| thing(w));
        out.0 = out.0.or_else(|| match w { "planks" | "crust" if w == "planks" => stuff("wood"), "brushed" => stuff("steel"), "marble" | "rock" => stuff("stone"), _ => stuff(w) });
    }
    out
}

pub fn list() -> String {
    let rows = |l: Vec<String>| l.join(", ");
    let acts: String = ACTS.iter().filter(|a| a.0 != Act::Ui).map(|a| format!("  {:<11} {}\n", a.1, a.2.split(' ').take(7).collect::<Vec<_>>().join(" "))).collect();
    format!(
        "Any sound, made by the engine from words. Say what happens, to what, on what, and how: \"heavy wooden lid on a table, close, dry\".\nTry one and read its numbers: postyframes sounds \"glass bottle on stone\" -o bottle.wav\n\nWhat can happen (and words that mean the same):\n{acts}  interface   {}\n\nMaterials: {}\nThings with their usual size: {}\nDials:\n{}Lay it on a thing that falls, slides or moves with sound=\"wooden crate\" and the engine fills in speed, weight, distance and side from the film.\nThe seven fixed ones: pop, tick, click, whoosh, swell, hit, ding. More: postyframes guide sounds\n",
        rows(SIGNS.iter().map(|s| s.1.to_string()).collect()),
        rows(stuffs().iter().map(|s| s.name.to_string()).collect()),
        rows(things().iter().map(|s| s.name.to_string()).collect()),
        DIALS.iter().map(|d| format!("  {:<9} {}\n", d.0, d.1)).collect::<String>()
    )
}
