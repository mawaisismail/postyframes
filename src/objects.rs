use crate::things::value;
use crate::voice::{piece, store};
use std::{fs, path::Path, path::PathBuf, sync::LazyLock};

const PACKED: &[u8] = include_bytes!("../assets/objects.zip");
const FAR: &str = "https://huggingface.co/datasets/codepawl/";
const BY: &str = "CC BY 4.0, creativecommons.org/licenses/by/4.0";
const NVIDIA: &str = "huggingface.co/datasets/nvidia/simready-assets";
const MOST: usize = 40_000;

const SAME: &[&[&str]] = &[
    &["burger", "hamburger", "cheeseburger"], &["couch", "sofa"], &["trolley", "cart"], &["soda", "can", "cola"], &["bin", "trash", "garbage", "rubbish", "waste"],
    &["bike", "bicycle"], &["boat", "ship", "ferry"], &["car", "sedan", "automobile"], &["lorry", "truck"], &["person", "people", "human", "character", "man", "woman"],
    &["fridge", "refrigerator"], &["laptop", "computer"], &["tv", "television"], &["mobile", "phone", "smartphone"], &["cooker", "stove", "oven"],
    &["cup", "mug"], &["fries", "chips"], &["doughnut", "donut"], &["aubergine", "eggplant"], &["courgette", "zucchini"], &["pepper", "paprika", "bell"],
    &["parcel", "box", "package", "carton"], &["plane", "airplane", "aircraft"], &["screen", "monitor", "display"], &["spanner", "wrench"], &["torch", "flashlight"],
    &["tap", "faucet", "fauset"], &["glasses", "eyeglasses", "spectacles"], &["rug", "carpet"], &["wardrobe", "closet", "cabinet"], &["shelf", "shelve", "bookcase", "rack"],
    &["lamp", "light"], &["plant", "flower"], &["house", "home", "building"], &["shop", "store", "market"], &["dog", "puppy", "pug", "husky"], &["cat", "kitten"],
    &["wheel", "tire", "tyre"], &["till", "register", "pos"], &["soap", "dispenser"], &["wine", "bottle"], &["cookie", "biscuit"], &["pie", "tart"], &["helmet", "hat"],
    &["toaster", "appliance"], &["pan", "skillet", "frying"], &["pot", "saucepan"], &["bed", "mattress"], &["seat", "chair"], &["stool", "seat"], &["loaf", "bread"],
];

const OTHER: &[(&str, &[&str])] = &[
    ("dog", &["hot", "corn", "bone", "bowl"]), ("pug", &["hot", "corn", "bone"]), ("puppy", &["hot", "corn", "bone", "bowl"]), ("husky", &["hot", "corn", "bone"]), ("cat", &["bowl"]), ("kitten", &["bowl"]),
    ("horse", &["chess", "statue"]), ("fish", &["sushi", "bone"]), ("sheep", &["building"]), ("chicken", &["egg"]), ("dragon", &["fruit"]), ("butterfly", &["marble"]), ("wizard", &["building"]), ("farmer", &["bread"]),
    ("tree", &["decorated", "snow"]), ("sailing", &["cargo", "ocean", "liner", "unit", "wreck", "ghost", "ferry"]),
    ("person", NOBODY), ("people", NOBODY), ("human", NOBODY), ("man", NOBODY), ("men", NOBODY), ("woman", NOBODY), ("women", NOBODY),
];
const NOBODY: &[&str] = &["gingerbread", "vampire", "zombie", "ghost", "skeleton", "orc", "alien", "robot", "oobi", "oodi", "ooli", "oopi", "oozi"];
const CALLED: &[(&str, &str)] = &[("woman", "female"), ("women", "female"), ("man", "male"), ("men", "male"), ("sailing", "sail"), ("christmas", "decorated"), ("xmas", "decorated")];
const NEAR: &[(&str, &str)] = &[("barn", "house"), ("stable", "house"), ("chicken", "animal-chick"), ("hen", "animal-chick"), ("farmer", "character-worker"), ("pug", "dog"), ("husky", "dog"), ("spaceship", "rocket"), ("bonfire", "campfire"), ("streetlight", "street-lamp")];

const COARSE: &[&str] = &["animal-horse", "animal-dog-prototype", "animal-bison"];
const LABELLED: &[&str] = &["terminal-pos-c01", "chips-d01", "ketchup-a01", "ketchup-a02", "ketchup-a03", "tequila-bottle-a01", "can-g01", "abrasive-powder-a01", "cutting-tool-d01", "threadlocker-blue-small-a01", "threadlocker-blue-stick-a01", "chips-o01", "chips-n01", "can-k01", "canned-food-i01", "dish-soap-a01", "gloves-cloth-a01", "needle-surgical-a01", "robot-surgical-c01", "grease-tub", "lubricant-oil-multi-purpose-a01", "lubricant-silicone-spray", "transmission-fluid-a01"];
const SEEN: &[(&str, &str)] = &[("ketchup-c01", "ketchup")];
const BEASTS: &[&str] = &["horse", "pony", "bison", "buffalo", "sheep", "goat", "shark", "whale", "dolphin", "snake", "spider", "frog", "dinosaur", "dragon", "duck", "wolf", "camel", "donkey", "mouse", "rat", "zebra", "llama", "octopus", "turtle"];
const FOLK: &[&str] = &["farmer", "chef", "doctor", "nurse", "teacher", "waiter", "dancer", "runner", "child", "baby", "wizard", "warrior"];
const UNLIKE: &[&str] = &["tree-holiday", "tunnel-marble", "flag-pirate", "bar-a01", "fish-food", "fish-survival", "supports-minigolf"];

pub struct Object {
    pub name: &'static str,
    pub title: String,
    from: char,
    key: &'static str,
    pub size: [f32; 3],
    pub triangles: usize,
    bytes: u64,
    grade: u8,
    pub colors: &'static str,
    pub clips: &'static str,
    turn: Option<f32>,
    seen: &'static str,
    pub mass: Option<f32>,
    pub grip: Option<f32>,
    pub bounce: Option<f32>,
    pub kilos: Option<f32>,
    sum: String,
}

struct Shelf {
    revisions: Vec<&'static str>,
    all: Vec<Object>,
}

static SHELF: LazyLock<Shelf> = LazyLock::new(|| open().unwrap_or(Shelf { revisions: vec![], all: vec![] }));

fn open() -> Option<Shelf> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(PACKED)).ok()?;
    let mut text = String::new();
    zip.by_name("objects.txt").ok()?.read_to_string(&mut text).ok()?;
    let mut sums = vec![];
    zip.by_name("sums").ok()?.read_to_end(&mut sums).ok()?;
    let text: &'static str = text.leak();
    let (head, rows) = text.split_once('\n')?;
    let mut last: Vec<&'static str> = vec![];
    let all = rows
        .lines()
        .zip(sums.chunks_exact(32))
        .filter_map(|(row, sum)| {
            let f: Vec<&'static str> = row.split('\t').collect();
            let [name, title, key, size, triangles, bytes, grade, colors, clips, turn, body, seen] = f[..] else { return None };
            last = f;
            let mut n = size.split(' ').map(|v| v.parse().unwrap_or(1.0));
            let mut b = body.split(' ').map(|v| v.parse::<f32>().ok());
            let (from, key) = (key.chars().next()?, &key[1..]);
            Some(Object {
                name,
                title: if !title.is_empty() { title.to_string() } else if from == 'n' { spoken(key) } else { name.replace('-', " ") },
                from,
                key,
                size: [n.next()?, n.next()?, n.next()?],
                triangles: triangles.parse().ok()?,
                bytes: bytes.parse().ok()?,
                grade: grade.parse().ok()?,
                colors,
                clips,
                turn: turn.parse().ok(),
                seen: SEEN.iter().find(|s| s.0 == name).map_or(seen, |s| s.1),
                kilos: b.next().flatten(),
                mass: b.next().flatten(),
                grip: b.next().flatten(),
                bounce: b.next().flatten(),
                sum: sum.iter().map(|b| format!("{b:02x}")).collect(),
            })
        })
        .collect();
    Some(Shelf { revisions: head.split(' ').collect(), all })
}

fn spoken(key: &str) -> String {
    let mut out = String::new();
    let mut small = false;
    for c in key.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            if c.is_uppercase() && small {
                out.push(' ');
            }
            out.extend(c.to_lowercase());
        }
        small = c.is_lowercase();
    }
    out
}

fn short(clip: &str) -> &str {
    let clip = clip.rsplit('|').next().unwrap_or(clip);
    clip.split_once('_').filter(|(a, b)| ["man", "human", "humanarmature", "armature", "female", "male", "woman", "characterarmature", "tank", "bat", "dragon", "skeleton", "slime", "wasp", "spider", "snake", "frog", "rat", "trex", "robot", "alien", "stegosaurus", "apatosaurus", "parasaurolophus", "triceratops", "velociraptor"].contains(&a.to_lowercase().as_str()) && !b.is_empty()).map_or(clip, |x| x.1)
}

fn number(v: f32) -> String {
    let v = if v >= 10.0 { (v * 10.0).round() / 10.0 } else if v >= 0.1 { (v * 100.0).round() / 100.0 } else { (v * 1000.0).round() / 1000.0 };
    format!("{v}")
}

impl Object {
    fn offered(&self) -> bool {
        self.from != 'q' && !COARSE.contains(&self.name) && !LABELLED.contains(&self.name)
    }

    fn toy(&self) -> Option<&'static str> {
        let kit = self.key.split('/').next().unwrap_or("");
        match (kit, self.name.split('-').next()) {
            ("cube-pets", _) => Some("a toy animal with a body like a cube"),
            (_, Some("character")) if self.from == 'k' => Some("a small toy figure from a game kit"),
            _ => None,
        }
    }

    pub fn real(&self) -> bool {
        self.from == 'n'
    }

    fn author(&self) -> &'static str {
        match self.from {
            'n' => "NVIDIA",
            'k' => "Kenney",
            _ => "Quaternius",
        }
    }

    fn page(&self) -> String {
        let kit = self.key.split('/').next().unwrap_or("");
        match self.from {
            'n' => format!("{NVIDIA}/tree/main/{}", self.key),
            'k' => format!("kenney.nl/assets/{kit}"),
            _ => format!("quaternius.com/packs/{kit}.html"),
        }
    }

    fn url(&self) -> String {
        let flat = self.key.replace('/', "__").replace(' ', "-");
        match self.from {
            'n' => format!("{FAR}simready-glb/resolve/{}/glb/{flat}.glb", SHELF.revisions[0]),
            'k' => format!("{FAR}kenney-glb/resolve/{}/engine/{flat}/{flat}.glb", SHELF.revisions[1]),
            _ => format!("{FAR}quaternius-glb/resolve/{}/engine/{flat}/{flat}.glb", SHELF.revisions[2]),
        }
    }

    pub fn long(&self) -> f32 {
        self.size.iter().fold(0.0, |a: f32, b| a.max(*b))
    }

    fn credit(&self) -> String {
        match self.from {
            'n' => format!("3D model \"{}\" by NVIDIA (SimReady Assets, {NVIDIA}), {BY}, changed: converted to GLB by CodePawl, simplified and its materials made plainer by PostyFrames", self.key),
            _ => format!("3D model \"{}\" by {} ({}), CC0 1.0", self.title, self.author(), self.page()),
        }
    }

    fn kept(&self) -> Result<PathBuf, String> {
        Ok(store()?.join("objects").join(format!("{}.glb", self.name)))
    }

    fn here(&self) -> bool {
        self.kept().is_ok_and(|p| p.is_file())
    }

    fn rest(&self) -> Option<&'static str> {
        ["idle", "stand", "walk", "swim", "fly", "forward", "run"].iter().find_map(|w| self.clips.split(',').filter(|c| c.to_lowercase().contains(w)).min_by_key(|c| c.len()))
    }

    fn clip(&self, asked: &str) -> Option<&'static str> {
        let all = || self.clips.split(',').filter(|c| !c.is_empty());
        all().find(|c| *c == asked).or_else(|| all().find(|c| c.eq_ignore_ascii_case(asked))).or_else(|| all().find(|c| short(c).eq_ignore_ascii_case(asked)))
    }

    fn renamed(&self) -> bool {
        self.real() && self.title != spoken(self.key)
    }

    fn plain(&self) -> bool {
        self.colors == "none"
    }

    pub fn tag(&self) -> String {
        self.sized(self.long())
    }

    pub fn whole(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn sized(&self, long: f32) -> String {
        let clip = self.rest();
        format!("<thing name=\"{}\" pos=\"0 0 0\" scale=\"{}\"{}/>", self.name, number(long), clip.map_or(String::new(), |c| format!(" play=\"{}\"", short(c))))
    }

    fn about(&self) -> String {
        let [w, h, d] = self.size.map(number);
        let mut out = format!("{}  ({}{}{})\n", self.tag(), if self.real() { "real" } else { "low-poly" }, if self.here() { ", already on this computer" } else { "" }, if self.grade == 0 { ", not tried yet" } else { "" });
        out += &if self.renamed() { format!("  The picture shows: {} (by {}). ", self.title, self.author()) } else { format!("  {} by {}. ", self.title, self.author()) };
        out += &if self.real() { format!("Real size {w} x {h} x {d} m (wide, high, deep)") } else { format!("Size guessed {w} x {h} x {d} m (wide, high, deep): change scale if it looks wrong") };
        out += &format!(", {} triangles{}", self.triangles, if self.triangles > MOST * 3 / 2 { ", heavy" } else { "" });
        if self.plain() {
            out += ". This copy is all white, its colours are missing: color=\"#c8714a\" paints it whole";
        } else if !self.colors.is_empty() && !self.renamed() {
            out += &format!(", {}", self.colors.replace(' ', " and "));
        }
        if let Some(k) = self.kilos {
            out += &format!(", {} kg", number(k));
        }
        if self.turn.is_some() {
            out += ". Front +z";
        } else {
            out += if self.real() { ". Front not known, name not checked against a picture: look, then set turn" } else { ". Front not known: look, then set turn" };
        }
        if !self.clips.is_empty() {
            out += &format!(". Moves: play=\"{}\"", self.clips.split(',').map(short).collect::<Vec<_>>().join("\", \""));
        }
        out + "\n"
    }
}

fn terms(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1 && !["3d", "the", "and", "for", "with", "of", "in", "on"].contains(w)).map(str::to_string).collect()
}

fn one(w: &str) -> &str {
    match w {
        w if w.len() > 4 && (w.ends_with("oes") || w.ends_with("xes") || w.ends_with("shes") || w.ends_with("ches")) => &w[..w.len() - 2],
        w if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") => &w[..w.len() - 1],
        w => w,
    }
}

fn fit(o: &Object, asked: &[String]) -> usize {
    let told = terms(&o.title);
    let name: Vec<&str> = if o.renamed() { told.iter().map(|w| one(w)).collect() } else { o.name.split('-').map(one).collect() };
    let more: Vec<String> = terms(&o.title).into_iter().chain(terms(if o.renamed() { "" } else { o.key })).chain(terms(o.colors)).chain(terms(if o.real() { "real nvidia" } else { "low poly kenney" })).chain((!o.clips.is_empty()).then(|| "animated".to_string())).map(|w| one(&w).to_string()).collect();
    let mut sum = 0;
    for w in asked {
        let w = one(w);
        let also = SAME.iter().filter(|s| s.contains(&w)).flat_map(|s| s.iter()).copied().collect::<Vec<_>>();
        sum += if name.contains(&w) {
            10 + if name.first() == Some(&w) { 2 } else { 0 }
        } else if more.iter().any(|m| m == w) {
            6
        } else if also.iter().any(|a| name.contains(a)) {
            4
        } else {
            0
        };
    }
    let shown = o.seen.split(',').any(|w| w == asked.iter().map(|a| one(a)).collect::<Vec<_>>().join(" "));
    if sum == 0 { 0 } else { sum * 20 + if shown { 60 } else { 0 } + o.grade as usize * 2 + 10usize.saturating_sub(name.len()) }
}

fn offered() -> impl Iterator<Item = &'static Object> {
    SHELF.all.iter().filter(|o| o.offered())
}

pub fn other(words: &str, name: &str) -> bool {
    let asked = terms(words);
    let has = |n: &str| asked.iter().any(|a| one(a) == n || CALLED.iter().any(|c| c.0 == a && c.1 == n));
    asked.iter().any(|a| OTHER.iter().filter(|o| o.0 == one(a)).any(|o| name.split('-').any(|n| o.1.contains(&one(n)) && !has(one(n)))))
}

fn near(words: &str) -> Option<&'static str> {
    let asked = terms(words);
    NEAR.iter().find(|n| asked.iter().any(|a| one(a) == n.0)).map(|n| n.1)
}

fn rather(person: bool) -> String {
    let (who, things) = if person { ("person", "the coat, the chair, the cup") } else { ("animal", "the bowl, the saddle, the collar") };
    format!("What works better: the thing without the {who} ({things}), or a drawing or a photo of your own.")
}

pub fn missing(words: &str) -> String {
    let asked = terms(words);
    let any = |l: &[&str]| asked.iter().any(|a| l.contains(&one(a)));
    let closest = near(words).map_or(String::new(), |n| format!("Nearest: `postyframes things 3d {n}`. "));
    if any(FOLK) { format!("{closest}{} ", rather(true)) } else if any(BEASTS) { format!("{closest}{} ", rather(false)) } else { closest }
}

pub fn find(words: &str) -> Vec<&'static Object> {
    let low = words.to_lowercase().replace("low-poly", "lowpoly").replace("low poly", "lowpoly");
    let (mut real, mut drawn) = (true, true);
    let asked: Vec<String> = terms(&low)
        .into_iter()
        .filter(|w| match w.as_str() {
            "lowpoly" => {
                real = false;
                false
            }
            "real" | "realistic" | "photo" | "nvidia" => {
                drawn = false;
                false
            }
            _ => true,
        })
        .map(|w| CALLED.iter().find(|c| c.0 == w).map_or(w, |c| c.1.to_string()))
        .collect();
    let need = asked.len().div_ceil(2);
    let mut found: Vec<(usize, &Object)> = offered().filter(|o| if o.real() { real || !drawn } else { drawn || !real }).filter(|o| !other(words, o.name)).map(|o| (fit(o, &asked), o)).filter(|f| f.0 > need.saturating_sub(1) * 80).collect();
    if found.iter().any(|f| f.0 >= 120) {
        found.retain(|f| f.0 >= 120);
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(b.1.name)));
    found.into_iter().map(|f| f.1).collect()
}

pub fn exact(name: &str) -> Option<&'static Object> {
    SHELF.all.iter().find(|o| o.name == name)
}

pub fn list(words: &str) -> Option<String> {
    let found = exact(words.trim()).filter(|o| o.offered()).map_or_else(|| find(words), |o| vec![o]);
    if found.is_empty() {
        return None;
    }
    let (real, low): (Vec<&Object>, Vec<&Object>) = found.iter().partition(|o| o.real());
    let first = found[0];
    let shown: Vec<&Object> = real.iter().take(4).chain(low.iter().take(4)).copied().collect();
    let mut out = String::from("Can be fetched, once, one at a time:\n");
    if let Some(what) = first.toy().filter(|_| first.name != words.trim() && shown.iter().all(|o| o.toy().is_some()) && !crate::things::find_solids(words).iter().any(|s| s.name == words.trim())) {
        out = format!("There is no natural \"{}\". The nearest is {}, {what}. {}\n", words.trim(), first.name, rather(first.name.starts_with("character-")));
    }
    shown.iter().for_each(|o| out += &o.about());
    let more = found.len() - shown.len();
    if more > 0 {
        let names: Vec<&str> = real.iter().skip(4).take(8).chain(low.iter().skip(4).take(8)).map(|o| o.name).collect();
        out += &format!("{more} more{}: {}{}\n", if more > names.len() { ", among them" } else { "" }, names.join(", "), if more > names.len() { ". Another word, a colour, real or low-poly narrows it" } else { "" });
    }
    if !real.is_empty() && !low.is_empty() {
        out += "Real ones and low-poly ones look like two different films: use one kind.\n";
    }
    Some(out + &format!("Fetch: `postyframes fetch object {}`. It stands on y 0; scale is its longest side in units. `check` and `render` print its credit.\n", first.name))
}

fn picks(brief: &str) -> Vec<(String, &'static Object)> {
    let told: Vec<String> = terms(brief).iter().map(|w| one(w).to_string()).collect();
    let mut out: Vec<(String, &Object)> = vec![];
    let mut at = 0;
    while at < told.len() && out.len() < 3 {
        let hit = (1..=3).rev().filter(|n| at + n <= told.len()).find_map(|n| {
            let words = told[at..at + n].join(" ");
            offered().find(|o| o.seen.split(',').any(|w| w == words)).map(|o| (n, words, o))
        });
        let Some((n, words, o)) = hit else {
            at += 1;
            continue;
        };
        at += n;
        let ours = if n == 1 { !crate::things::find_solids(&words).is_empty() } else { crate::things::find_solids(&words).iter().any(|s| s.name.replace('-', " ") == words) };
        if !ours && out.iter().all(|x| x.1.name != o.name) {
            out.push((words, o));
        }
    }
    out
}

pub fn named(brief: &str, film: &str) -> Vec<String> {
    let place = film.split("<set name=\"").nth(1).and_then(|r| r.split('"').next()).and_then(|n| crate::sets::all().into_iter().find(|s| s.name == n));
    let built = |w: &str| place.as_ref().is_some_and(|s| s.place.contains(&w) || s.holds(w));
    picks(brief)
        .into_iter()
        .filter(|(w, o)| !film.contains(&format!("name=\"{}\"", o.name)) && (film.contains(&format!("id=\"{}\"", w.replace(' ', "-"))) || !built(&w.replace(' ', "-"))))
        .map(|(w, o)| {
            let id = w.replace(' ', "-");
            let now = if film.contains(&format!("id=\"{id}\"")) { format!("in place of #{id}") } else { "set where it belongs: the draft leaves it out".to_string() };
            match o.here() {
                true => format!("\"{w}\" is not built in. A real one by NVIDIA is on this computer: {} {now}", o.tag()),
                false => format!("\"{w}\" is not built in. There is a real one by NVIDIA: `postyframes fetch object {}`, then {} {now}", o.name, o.tag()),
            }
        })
        .chain(nearer(brief, film))
        .collect()
}

fn special(word: &str) -> Option<(&'static str, &'static Object)> {
    let solids = crate::things::solids();
    let mut ours = solids.iter().filter(|s| s.also.split_whitespace().any(|a| a == word) || s.name.split('-').any(|n| n == word));
    let own = ours.next().filter(|s| ours.next().is_none() && !s.name.split('-').any(|n| n == word))?;
    let real = offered().find(|o| o.real() && o.name.split('-').any(|n| n == word))?;
    Some((own.name, real))
}

fn longest(own: &str) -> f32 {
    crate::things::solids().iter().find(|s| s.name == own).map_or(1.0, |s| {
        let note: Vec<&str> = s.note.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
        note.windows(2).filter(|w| matches!(w[1].trim_end_matches('.'), "high" | "wide" | "long" | "deep")).filter_map(|w| w[0].parse::<f32>().ok()).fold(0.0, f32::max)
    }).max(0.1)
}

fn nearer(brief: &str, film: &str) -> Vec<String> {
    let mut seen: Vec<&str> = vec![];
    terms(brief).iter().filter_map(|w| {
        let word = one(w);
        let (own, o) = special(&word)?;
        let tag = film.split("<thing ").skip(1).filter_map(|t| t.split('>').next()).find(|t| t.contains(&format!("name=\"{own}\"")))?;
        if film.contains(&format!("name=\"{}\"", o.name)) || seen.contains(&own) {
            return None;
        }
        seen.push(own);
        let long = longest(own);
        let now = crate::things::value(tag, "id").map_or(format!("in place of the {own}"), |id| format!("in place of #{id}"));
        Some(match o.here() {
            true => format!("The brief says \"{word}\", the draft has the drawn {own}. A real one by NVIDIA is on this computer: {} {now}", o.sized(long)),
            false => format!("The brief says \"{word}\", the draft has the drawn {own}. There is a real one by NVIDIA: `postyframes fetch object {}`, then {} {now}", o.name, o.sized(long)),
        })
    }).collect()
}

pub fn closer(word: &str) -> Option<&'static Object> {
    picks(&word.replace('-', " ")).into_iter().next().map(|p| p.1)
}

pub fn ready(word: &str) -> Option<&'static Object> {
    closer(word).filter(|o| o.here())
}

pub fn counts() -> String {
    let n = |c| offered().filter(|o| o.from == c).count();
    format!("{} more objects can be fetched, one at a time: {} real ones by NVIDIA, {} low-poly by Kenney, {} of them animated. Ask by words: `postyframes things 3d forklift`, `postyframes things 3d low-poly tree`.", offered().count(), n('n'), n('k'), offered().filter(|o| !o.clips.is_empty()).count())
}

fn bring(o: &Object) -> Result<(PathBuf, usize), String> {
    let to = o.kept()?;
    if to.is_file() {
        return Ok((to, 0));
    }
    let near = || find(&o.title).into_iter().filter(|n| n.name != o.name && n.real() == o.real()).max_by_key(|n| n.here()).map_or(String::new(), |n| format!(". Nearest to it: {}", n.name));
    let raw = store()?.join("objects").join(format!("{}.raw", &o.sum[..16]));
    piece(&raw, &o.url(), o.bytes, &o.sum).map_err(|why| if why.contains("404") || why.contains("is not the file") { format!("the source of \"{}\" is gone or changed ({why}){}", o.name, near()) } else { format!("\"{}\" could not be fetched ({why}). Run this where the network is open, for example during setup: `postyframes fetch object {}`. It fills {}; set PF_STORE to use another folder, then and now", o.name, o.name, to.parent().unwrap_or(&to).display()) })?;
    let bytes = fs::read(&raw).map_err(|e| e.to_string())?;
    let made = crate::light::make(&bytes, &crate::light::Wish { credit: &o.credit(), most: MOST, turn: o.turn.unwrap_or(0.0) }).map_err(|m| format!("\"{}\" can't be used: {m}", o.name))?;
    let part = to.with_extension(format!("part{}", std::process::id()));
    fs::write(&part, &made.glb).and_then(|_| fs::rename(&part, &to)).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let _ = fs::remove_file(&raw);
    Ok((to, made.triangles))
}

pub fn fetch(asked: &[String], out: Option<&str>) -> Result<String, String> {
    if asked.is_empty() {
        return Err("which object? Find one with `postyframes things 3d forklift`, then `postyframes fetch object forklift-blue-c01`".into());
    }
    let mut said = String::new();
    let all: Vec<&Object> = if asked.iter().all(|a| exact(a).is_some()) {
        asked.iter().filter_map(|a| exact(a)).collect()
    } else {
        let words = asked.join(" ");
        let found = find(&words);
        let o = *found.first().ok_or(format!("no object matches \"{words}\". {}`postyframes things 3d` tells what there is; try one plain word, like forklift", missing(&words)))?;
        let others: Vec<&str> = found.iter().skip(1).take(6).map(|o| o.name).collect();
        if !others.is_empty() {
            said += &format!("\"{words}\" fits {} best. Others: {}\n", o.name, others.join(", "));
        }
        vec![o]
    };
    for o in &all {
        let (file, _) = bring(o)?;
        let mut place = file.clone();
        if let Some(dir) = out {
            fs::create_dir_all(dir).map_err(|e| format!("can't make {dir}: {e}"))?;
            place = Path::new(dir).join(format!("{}.glb", o.name));
            fs::copy(&file, &place).map_err(|e| format!("can't write {}: {e}", place.display()))?;
        }
        said += &format!("{}Credit it owes (check and render print it too): {}\nIt is in {} ({} KB)\n", o.about(), o.credit(), place.display(), fs::metadata(&place).map_or(0, |m| m.len() / 1000));
    }
    if let Some(l) = left(&all) {
        said += &format!("{l}\n");
    }
    Ok(said + if out.is_some() { "Films find it by its name in their own folder or in its assets folder, so film and folder can go anywhere." } else { "Films on this computer find it by its name, without network. To send a film elsewhere, add `-o assets`: it puts the object into the film's assets folder." })
}

fn instead(o: &Object) -> Option<&'static Object> {
    let stem = spoken(o.key.rsplit('/').next()?).replace(|c: char| c.is_ascii_digit(), " ");
    let asked = terms(&stem);
    let whole = |n: &&&Object| {
        let kit = n.key.split_once('/').map_or("", |k| k.0);
        let code = |w: &str| w.len() == 1 || w.chars().any(|c| c.is_ascii_digit());
        asked.iter().all(|a| n.name.split('-').any(|w| one(w) == one(a))) && n.name.split('-').all(|w| asked.iter().any(|a| one(w) == one(a)) || code(w) || kit.split('-').any(|k| k == w))
    };
    if asked.is_empty() { None } else { find(&asked.join(" ")).iter().filter(|n| n.toy().is_none() && !UNLIKE.contains(&n.name)).find(whole).copied() }
}

fn left(all: &[&Object]) -> Option<String> {
    let gone: Vec<&&Object> = all.iter().filter(|o| !o.offered()).collect();
    let names = |l: Vec<String>| l.join(", ");
    if gone.is_empty() {
        return None;
    }
    let new: Vec<String> = gone.iter().filter_map(|o| Some(format!("{} for {}", instead(o)?.name, o.name))).collect();
    let one = gone.len() == 1;
    Some(format!("Note: {} {} no longer offered for new films. Films that have {} keep working as they are.{}", names(gone.iter().map(|o| format!("\"{}\"", o.name)).collect()), if one { "is" } else { "are" }, if one { "it" } else { "them" }, if new.is_empty() { String::new() } else { format!(" In a new film: {}", names(new)) }))
}

pub fn kept_on(src: &str) -> Option<String> {
    let mut all: Vec<&Object> = vec![];
    for o in src.split("<model ").skip(1).filter_map(|t| exact(value(t.split('>').next()?, "src")?.strip_prefix("object:")?)) {
        if all.iter().all(|a| a.name != o.name) {
            all.push(o);
        }
    }
    left(&all)
}

pub fn thing(name: &str, attrs: &str) -> Option<String> {
    let o = exact(name)?;
    let mut kept = attrs.replacen(&format!("name=\"{name}\""), "", 1).replacen(&format!("name='{name}'"), "", 1);
    let play = value(attrs, "play");
    if let Some(list) = play {
        let named: Vec<String> = list.split(',').map(|p| p.trim()).map(|p| { let (w, at) = p.rsplit_once(' ').filter(|x| x.1.starts_with(|c: char| c.is_ascii_digit())).map_or((p, String::new()), |x| (x.0, format!(" {}", x.1))); o.clip(w).map_or(p.to_string(), |c| format!("{c}{at}")) }).collect();
        kept = kept.replacen(&format!("play=\"{list}\""), &format!("play=\"{}\"", named.join(", ")), 1);
    } else if let Some(c) = o.rest() {
        kept += &format!(" {}=\"{c}\"", if value(attrs, "does").is_some() { "data-rest" } else { "play" });
    }
    if ["falls", "lands", "push", "hang", "tips", "solid"].iter().any(|k| value(attrs, k).is_some() || crate::things::bare(attrs, k)) {
        for (k, v) in [("mass", o.mass), ("grip", o.grip), ("bounce", o.bounce)] {
            if let Some(v) = v.filter(|_| value(attrs, k).is_none()) {
                kept += &format!(" {k}=\"{v}\"");
            }
        }
    }
    if value(attrs, "path").is_some() {
        kept = format!("data-front=\"{}\" {}", if o.turn.is_some() { "+z" } else { "?" }, kept.trim_start());
    }
    Some(format!("<model src=\"object:{name}\" {}></model>", kept.trim().trim_end_matches('/')))
}

pub fn read(dir: &Path, name: &str) -> Result<Vec<u8>, String> {
    for at in [format!("assets/{name}.glb"), format!("{name}.glb")] {
        if let Ok(b) = crate::film::fetch(dir, &at) {
            return Ok(b);
        }
    }
    let o = exact(name).ok_or(format!("there is no object called \"{name}\". `postyframes things 3d {}` finds one", name.replace('-', " ")))?;
    if let Some(bytes) = o.kept().ok().and_then(|p| fs::read(p).ok()) {
        crate::film::took(format!("assets/{name}.glb"));
        return Ok(bytes);
    }
    Err(format!("the object \"{name}\" is not on this computer yet. Run: `postyframes fetch object {name}`"))
}

pub fn place(dir: &Path, name: &str) -> PathBuf {
    let own = dir.join(name);
    let kept = || exact(name.strip_prefix("assets/")?.strip_suffix(".glb")?)?.kept().ok().filter(|p| p.is_file());
    if own.is_file() { own } else { kept().unwrap_or(own) }
}

pub fn owed(dir: &Path, src: &str) -> Vec<String> {
    let mut nvidia: Vec<&str> = vec![];
    let mut out: Vec<String> = vec![];
    for tag in src.split("<model ").skip(1) {
        let Some(s) = value(tag.split('>').next().unwrap_or(""), "src") else { continue };
        let line = match s.strip_prefix("object:").and_then(exact) {
            Some(o) if o.real() => {
                if !nvidia.contains(&o.key) {
                    nvidia.push(o.key);
                }
                continue;
            }
            Some(o) => o.credit(),
            None if s.to_ascii_lowercase().ends_with(".glb") => match crate::film::fetch(dir, s).ok().and_then(|b| crate::model::credit(&b)) {
                Some(c) => c,
                None => continue,
            },
            None => continue,
        };
        if !out.contains(&line) {
            out.push(line);
        }
    }
    if !nvidia.is_empty() {
        out.insert(0, format!("3D model{} {} by NVIDIA (SimReady Assets, {NVIDIA}), {BY}, changed: converted to GLB by CodePawl, simplified and {} materials made plainer by PostyFrames", if nvidia.len() > 1 { "s" } else { "" }, nvidia.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", "), if nvidia.len() > 1 { "their" } else { "its" }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(c: [f32; 3]) -> &'static str {
        let s = c.map(|v| if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 });
        let (hi, lo) = (s.iter().cloned().fold(0.0, f32::max), s.iter().cloned().fold(1.0, f32::min));
        let d = hi - lo;
        if d < 0.09 || d / hi.max(0.01) < 0.14 {
            return if hi < 0.24 { "black" } else if hi < 0.8 { "grey" } else { "white" };
        }
        let [r, g, b] = s;
        let h = if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
        match h {
            h if !(14.0..345.0).contains(&h) => if hi < 0.4 { "brown" } else if d < 0.35 && hi > 0.7 { "pink" } else { "red" },
            h if h < 42.0 => if hi < 0.62 || d < 0.3 { if hi > 0.72 { "beige" } else { "brown" } } else { "orange" },
            h if h < 68.0 => if d < 0.3 && hi > 0.6 { "beige" } else if hi < 0.5 { "olive" } else { "yellow" },
            h if h < 165.0 => "green",
            h if h < 195.0 => "turquoise",
            h if h < 255.0 => "blue",
            h if h < 290.0 => "purple",
            _ => "pink",
        }
    }

    fn measured(raw: &[u8]) -> Result<String, String> {
        let begun = std::time::Instant::now();
        let made = crate::light::make(raw, &crate::light::Wish { credit: "x", most: MOST, turn: 0.0 })?;
        let dir = std::env::temp_dir().join(format!("pf-measure-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("x.glb"), &made.glb).map_err(|e| e.to_string())?;
        let loaded = crate::model::load(&dir, "x.glb", None, false, false);
        let _ = fs::remove_dir_all(&dir);
        let (m, ..) = loaded?;
        let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        if lo.iter().chain(&hi).any(|v| !v.is_finite()) {
            return Err("its size is not a number".into());
        }
        let mut tally: Vec<(&str, f32)> = vec![];
        let (mut sum, mut all, mut sq) = ([0.0f32; 3], 0.0f32, 0.0f32);
        for (t, k) in m.tri.iter().zip(&m.tri_mat) {
            let [a, b, c] = t.map(|v| m.pos[v as usize]);
            let (u, v) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| c[i] - a[i]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let area = n.iter().map(|x| x * x).sum::<f32>().sqrt();
            let mat = &m.mats[*k as usize];
            for w in [[0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]] {
                let color = mat.texture.as_ref().map_or(mat.color, |x| {
                    let uv = [0, 1].map(|i| (0..3).map(|j| m.uv[t[j] as usize][i] * w[j]).sum::<f32>().rem_euclid(1.0));
                    x.px.at(((uv[1] * x.h as f32) as usize).min(x.h as usize - 1) * x.w as usize + ((uv[0] * x.w as f32) as usize).min(x.w as usize - 1))
                });
                let name = named(color);
                match tally.iter_mut().find(|x| x.0 == name) {
                    Some(x) => x.1 += area,
                    None => tally.push((name, area)),
                }
                let l = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
                all += area;
                sq += area * l * l;
                (0..3).for_each(|i| sum[i] += area * color[i]);
            }
        }
        tally.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mean = sum.map(|v| v / all.max(1e-9));
        let light = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
        let colors: Vec<&str> = tally.iter().filter(|x| x.1 > all * 0.22).take(2).map(|x| x.0).collect();
        let colors = if colors.is_empty() { tally.iter().take(1).map(|x| x.0).collect() } else { colors };
        let pixels = m.mats.iter().filter_map(|k| k.texture.as_ref()).map(|t| t.w.max(t.h)).max().unwrap_or(0);
        Ok(format!("{}\t{:.5} {:.5} {:.5}\t{}\t{}\t{}\t{:.4}\t{:.4}\t{}", made.triangles, hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], colors.join(" "), m.mats.len(), pixels, light, (sq / all.max(1e-9) - light * light).max(0.0).sqrt(), begun.elapsed().as_millis()))
    }

    #[test]
    #[ignore = "measures a folder of downloaded files: PF_MEASURE=folder PF_MEASURED=out.tsv"]
    fn measure() {
        use rayon::prelude::*;
        let (Ok(from), Ok(to)) = (std::env::var("PF_MEASURE"), std::env::var("PF_MEASURED")) else { return };
        let files: Vec<PathBuf> = fs::read_dir(from).unwrap().filter_map(|f| f.ok().map(|f| f.path())).filter(|p| p.extension().is_some_and(|e| e == "glb")).collect();
        let rows: Vec<String> = files
            .par_iter()
            .map(|f| {
                let name = f.file_stem().unwrap().to_string_lossy().to_string();
                let bytes = fs::read(f).unwrap();
                match std::panic::catch_unwind(|| measured(&bytes)) {
                    Ok(Ok(r)) => format!("{name}\tok\t{r}"),
                    Ok(Err(m)) => format!("{name}\tbad\t{m}"),
                    Err(_) => format!("{name}\tbad\tthe importer stopped"),
                }
            })
            .collect();
        fs::write(to, rows.join("\n")).unwrap();
    }

    #[test]
    fn every_object_has_a_source_a_size_and_a_checksum() {
        let all = &SHELF.all;
        assert!(all.len() > 7000, "{}", all.len());
        let mut names: Vec<&str> = all.iter().map(|o| o.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len());
        assert!(all.iter().all(|o| o.bytes > 100 && o.triangles > 0 && o.long() > 0.0 && o.sum.len() == 64 && o.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')));
        assert!(PACKED.len() < 480_000, "{}", PACKED.len());
        for (words, start) in [("forklift", "forklift-blue-c01"), ("pallet stacker", "forklift-blue-a01"), ("a red apple", "apple"), ("burgers", "burger"), ("couch", "sofa")] {
            assert!(find(words)[0].name.contains(start), "{words}: {}", find(words)[0].name);
        }
    }

    #[test]
    fn retired_objects_are_never_offered_and_still_known_by_name() {
        let gone: Vec<&Object> = SHELF.all.iter().filter(|o| !o.offered()).collect();
        assert_eq!((gone.len(), offered().count()), (821, 6811));
        assert!(counts().starts_with("6811 more objects") && counts().contains("2363 real ones by NVIDIA, 4448 low-poly by Kenney, 155 of them animated"), "{}", counts());
        assert!(LABELLED.iter().all(|n| gone.iter().any(|o| o.name == *n)));
        assert_eq!(picks("a bottle of ketchup").iter().map(|p| p.1.name).collect::<Vec<_>>(), ["ketchup-c01"]);
        for (i, o) in gone.iter().enumerate() {
            assert!(exact(o.name).is_some() && thing(o.name, "").is_some_and(|t| t.contains(&format!("object:{}", o.name))) && o.credit().contains(match o.from { 'q' => "by Quaternius", 'n' => "NVIDIA", _ => "Kenney" }), "{}", o.name);
            let words = o.name.replace('-', " ");
            assert!(find(&words).iter().all(|n| n.offered()) && picks(&words).iter().all(|p| p.1.offered()) && closer(&words).is_none_or(|n| n.offered()), "{words}");
            assert!(i % 20 > 0 || list(o.name).is_none_or(|l| !l.contains("Quaternius") && !l.contains(&format!("fetch object {}`", o.name))), "{}", o.name);
            assert!(!LABELLED.contains(&o.name) || instead(o).is_none_or(|n| !LABELLED.contains(&n.name)), "{}", o.name);
            if let Some(n) = instead(o) {
                assert!(!["grease", "paddle", "clamp", "cutter", "boat-house", "holiday", "fish"].iter().any(|w| n.name.contains(w)), "{} -> {}", o.name, n.name);
                println!("instead {} -> {}", o.name, n.name);
                assert!(n.offered() && n.toy().is_none());
            }
        }
        let film = r#"<model src="object:horse" id="a"></model><model src="object:horse"></model><model src="object:croissant-a01"></model>"#;
        assert_eq!(kept_on(film).unwrap().matches("horse").count(), 1);
        assert!(kept_on(r#"<model src="object:croissant-a01"></model><model src="horse.glb"></model>"#).is_none());
    }

    #[test]
    fn a_plain_word_leads_to_the_thing_itself_or_says_there_is_none() {
        let names = |w: &str| find(w).iter().map(|o| o.name).collect::<Vec<_>>();
        for (word, first) in [("cow", "animal-cow"), ("dog", "animal-dog"), ("cat", "animal-cat"), ("fish", "fish-rainbow-trout-a01"), ("woman", "character-female-"), ("man", "character-male-"), ("person", "character-"), ("sailing ship", "boat-sail-"), ("tree", "tree-"), ("hot dog", "hot-dog-"), ("gingerbread man", "gingerbread-man"), ("farmer bread", "bread-farmer-"), ("christmas tree", "tree-decorated")] {
            assert!(names(word).first().is_some_and(|n| n.starts_with(first)), "{word}: {:?}", names(word));
        }
        for word in ["horse", "pony", "bison", "bird", "barn", "shark", "sheep", "dragon", "farmer"] {
            assert!(names(word).is_empty(), "{word}: {:?}", names(word));
        }
        for word in ["person", "people", "woman", "man", "cow", "cat"] {
            assert!(list(word).unwrap().starts_with(&format!("There is no natural \"{word}\"")), "{word}");
        }
        for word in ["dog", "tree", "fish", "boat"] {
            assert!(!list(word).unwrap().contains("There is no natural"), "{word}");
        }
        for (word, wrong) in [("dog", "hot-"), ("person", "vampire"), ("man", "gingerbread"), ("fish", "bones"), ("tree", "decorated"), ("sailing ship", "cargo")] {
            assert!(names(word).iter().all(|n| !n.contains(wrong)), "{word}: {:?}", names(word));
        }
        for (word, what) in [("cow", "body like a cube"), ("woman", "small toy figure")] {
            let said = list(word).unwrap();
            assert!(said.starts_with(&format!("There is no natural \"{word}\". The nearest is ")) && said.contains(what) && said.contains("What works better: the thing without the "), "{said}");
        }
        assert!(["dog", "tree", "fish"].iter().all(|w| !list(w).unwrap().contains("There is no")));
        assert_eq!((near("a red barn"), near("bird")), (Some("house"), None));
        assert!(["sheep", "horse"].iter().all(|w| missing(w).contains("without the animal")) && missing("farmer").contains("character-worker") && missing("farmer").contains("without the person") && missing("barn") == "Nearest: `postyframes things 3d house`. " && missing("zzqqx").is_empty());
        for n in NEAR {
            assert!(exact(n.1).is_some_and(|o| o.offered()) || crate::things::solids().iter().any(|s| s.name == n.1), "{}", n.1);
        }
        assert!(other("horse", "chess-knight") && !other("chess horse", "chess-knight") && !other("knight", "chess-knight"));
    }

    #[test]
    fn a_brief_is_offered_only_what_the_picture_shows() {
        let offered = |brief: &str| picks(brief).iter().map(|p| p.1.name).collect::<Vec<_>>();
        assert_eq!(offered("A forklift drives through the hall"), ["forklift-blue-c01"]);
        assert_eq!(offered("a pallet stacker"), ["forklift-blue-a01"]);
        assert_eq!(offered("Hot dogs with mustard"), ["hot-dog-d01", "bottle-mustard-a01"]);
        assert!(offered("A farmer with a dragon and a big heart, soda in hand, a rainbow over the island").is_empty());
        for o in SHELF.all.iter().filter(|o| !o.seen.is_empty()) {
            assert!(o.turn.is_some() && o.grade > 0, "{}", o.name);
            assert!(o.seen.split(',').all(|w| terms(w).iter().map(|t| one(t)).collect::<Vec<_>>().join(" ") == w), "{}: {}", o.name, o.seen);
        }
        assert!(exact("forklift-blue-a01").unwrap().about().contains("The picture shows: pallet stacker"));
        assert!(!find("forklift").iter().any(|o| o.name == "forklift-blue-a01"));
        assert!(exact("trolley-a01").unwrap().about().contains("147131 triangles, heavy"));
    }

    #[test]
    fn a_real_object_is_named_when_the_brief_says_what_the_drawn_one_is_not() {
        let film = r#"<thing name="loaf" id="bread" pos="0 0 0"/>"#;
        let said = super::named("Our first sourdough class", film);
        assert!(said.len() == 1 && said[0].contains("sourdough") && said[0].contains("in place of #bread"), "{said:?}");
        assert!(super::named("A loaf of bread", film).is_empty());
        let words: std::collections::BTreeSet<String> = super::SHELF.all.iter().filter(|o| o.real()).flat_map(|o| o.name.split('-').map(str::to_string)).collect();
        for w in words {
            if let Some((own, o)) = super::special(&w) {
                println!("special {w}: {own} -> {}", o.name);
            }
        }
    }
}
