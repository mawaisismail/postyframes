use crate::things::Solid;

pub struct Ask<'a> {
    pub seen: &'a str,
    pub head: &'a str,
    pub size: (f64, f64),
    pub main: f64,
    pub hues: &'a [(String, String)],
    pub body: &'a [String],
    pub fresh: bool,
    pub raw: Option<(String, String)>,
    pub light: &'static str,
    pub floor: String,
    pub back: String,
}

pub struct Made {
    pub world: String,
    pub light: &'static str,
    pub ink: String,
    pub second: String,
    pub left: bool,
    pub foot: bool,
    pub clear: f64,
    pub said: String,
    pub plot: crate::plot::Plot,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Plain,
    Room,
    Table,
    Terrace,
    Hill,
    Forest,
    Street,
    Beach,
    Board,
}

#[derive(Clone, Copy, PartialEq)]
enum Hour {
    Bright,
    Turning,
    Dusk,
    Night,
    Dim,
}

const SOON: f64 = 0.8;

struct Actor {
    id: String,
    kind: String,
    raw: Option<String>,
    colors: Vec<String>,
    size: [f64; 3],
    at: [f64; 3],
    face: f64,
    k: f64,
    go: [Vec<String>; 6],
    grow: Option<String>,
    joints: Vec<(String, String)>,
    from: Option<f64>,
    fall: Option<(&'static str, f64, Option<String>)>,
    said: usize,
    extra: bool,
    near: String,
}

struct Mark {
    lets: usize,
    props: usize,
    #[allow(clippy::type_complexity)]
    cast: Vec<([usize; 6], Option<String>, Vec<(String, String)>, Option<f64>)>,
}

struct Done {
    who: usize,
    id: String,
    moves: bool,
    event: &'static str,
    end: f64,
}

struct Leg {
    from: f64,
    to: f64,
    x: f64,
    z: f64,
    head: f64,
}

const LONG: [&str; 15] = ["ferry", "food-truck", "bird", "boot", "scooter", "car", "van", "truck", "bus", "bicycle", "sneaker", "shopping-cart", "airplane", "sailboat", "deck-chair"];
const OWN: [&str; 27] = ["cup", "pizza", "tree", "pine", "palm", "bush", "house", "campfire", "chess-queen", "chess-king", "chess-pawn", "chess-rook", "chess-bishop", "chess-knight", "chess-board", "plant", "pot", "succulent", "cardboard-box", "burger", "loaf", "apple", "donut", "chair", "table", "stool", "book"];

const HOLDS: [&str; 2] = ["table", "stool"];
const PARTS: [&str; 10] = ["on", "in", "at", "by", "beside", "under", "behind", "below", "near", "floor"];

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn soft(t: f64, a: f64, b: f64) -> f64 {
    let p = ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

fn scatter(i: usize, k: usize) -> f64 {
    let x = ((i * 37 + k * 101 + 7) as f64 * 12.9898).sin() * 43758.5453;
    x - x.floor()
}

fn bright(hex: &str) -> f64 {
    let v = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0) as f64 / 255.0;
    0.2126 * v(0).powf(2.2) + 0.7152 * v(2).powf(2.2) + 0.0722 * v(4).powf(2.2)
}

fn vivid(hex: &str) -> f64 {
    let v = [0, 2, 4].map(|i| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0) as f64 / 255.0);
    let (lo, hi) = (v.iter().copied().fold(1.0, f64::min), v.iter().copied().fold(0.0, f64::max));
    if hi <= 0.0 { 0.0 } else { (hi - lo) / hi }
}

fn blend(a: &str, b: &str, k: f64) -> String {
    let v = |h: &str, i: usize| h.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0) as f64;
    [0, 2, 4].map(|i| format!("{:02x}", (v(a, i) + (v(b, i) - v(a, i)) * k).round() as u8)).concat()
}

pub fn measured(s: &Solid) -> [f64; 3] {
    let note: Vec<&str> = s.note.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')' || c == ';').filter(|w| !w.is_empty()).collect();
    let find = |k: &[&str]| note.windows(2).find(|w| k.contains(&w[1].trim_end_matches('.'))).and_then(|w| w[0].parse::<f64>().ok());
    let high = find(&["high", "unit"]).unwrap_or(1.0);
    let long = LONG.contains(&s.name);
    let wide = if long { find(&["long"]) } else { find(&["wide"]) }.or(find(&["wide", "long"])).unwrap_or(high * 0.8);
    let deep = if long { Some(wide * 0.4) } else { find(&["deep", "long"]) }.unwrap_or(wide.min(high.max(wide * 0.5)));
    [wide, high, deep]
}

fn tyre(kind: &str) -> Option<f64> {
    let s = crate::things::solids().into_iter().find(|s| s.name == kind)?;
    let line = s.body.lines().find(|l| l.contains("{-@wheel}"))?;
    line.split("pos=\"").nth(1)?.split([' ', '"']).nth(1)?.parse().ok().filter(|r| *r > 0.0)
}

fn words(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '-').filter(|w| !w.is_empty()).map(str::to_string).collect()
}

fn ending(w: &str, k: &str) -> bool {
    w.strip_prefix(k).is_some_and(|e| matches!(e, "" | "s" | "ed" | "ing") || e == "es" && k.ends_with(['s', 'x', 'z', 'h', 'o']) || e == "d" && k.ends_with('e')) || k.strip_suffix('e').is_some_and(|k| w.strip_suffix("ing") == Some(k))
}

pub fn told(text: &str, list: &[&str]) -> bool {
    let all = words(text);
    list.iter().any(|k| {
        let k = words(k);
        k.split_last().is_some_and(|(last, before)| all.windows(k.len()).any(|w| w[..before.len()] == *before && ending(&w[before.len()], last)))
    })
}

pub fn one(w: &str) -> String {
    for (many, single) in [("leaves", "leaf"), ("knives", "knife"), ("boxes", "box"), ("glasses", "glass"), ("branches", "branch"), ("buses", "bus"), ("bus", "bus"), ("glass", "glass"), ("chess", "chess"), ("scissors", "scissors"), ("dice", "dice"), ("headphones", "headphones"), ("lens", "lens")] {
        if w == many {
            return single.into();
        }
    }
    w.strip_suffix('s').filter(|x| x.len() > 2 && !x.ends_with('s')).unwrap_or(w).to_string()
}

fn lit(all: &[String]) -> bool {
    all.windows(2).any(|w| matches!(w[1].as_str(), "falls" | "fall") && ["light", "glow", "shadow", "shadows", "snow", "rain", "night", "darkness", "sun", "sunlight", "moonlight"].contains(&w[0].as_str()))
}

pub fn known(w: &str, all: &[String], i: usize, chess: bool) -> Option<&'static str> {
    let next = |k: &str| all.get(i + 1).is_some_and(|n| one(n) == k);
    let prev = |k: &str| i > 0 && one(&all[i - 1]) == k;
    if all.get(i + 1).is_some_and(|n| n == "shaped" || n == "size") || w.ends_with("-shaped") {
        return None;
    }
    if w == "speaker" && all.iter().any(|o| ["table", "desk", "shelf", "sideboard", "floor", "counter"].contains(&o.as_str())) {
        return Some("loudspeaker");
    }
    if let Some(k) = crate::meant::known(w, all, i) {
        return k;
    }
    Some(match w {
        "camera" | "light" | "board" if !(w == "board" && chess) => return None,
        "turbine" | "windmill" => "wind-turbine",
        "vacuum" => "robot-vacuum",
        "dock" => "robot-dock",
                "lamp" if prev("street") => "street-lamp",
        "lamp" => "desk-lamp",
        "bulb" => "light-bulb",
        "ball" => "beach-ball",
        "box" if next("pizza") || prev("pizza") => "pizza-box",
        "box" | "carton" | "parcel" => "cardboard-box",
        "pizza" if next("box") => return None,
        "king" | "queen" | "rook" | "bishop" | "knight" | "pawn" if chess => match w { "king" => "chess-king", "queen" => "chess-queen", "rook" => "chess-rook", "bishop" => "chess-bishop", "knight" => "chess-knight", _ => "chess-pawn" },
        "board" | "chessboard" => "chess-board",
        "watch" => "wristwatch",
        "bike" => "bicycle",
        "luggage" => "suitcase",
        "bread" => "loaf",
        "mug" | "teacup" => "cup",
        "teapot" => "kettle",
        "burger" | "cheeseburger" => "burger",
        "fire" | "campfire" | "bonfire" => "campfire",
        "umbrella-stand" => return None,
        "glass" | "tumbler" => "drinking-glass",
        "bag" => "shopping-bag",
        "cart" | "trolley" => "shopping-cart",
        "cake" => "birthday-cake",
        "shoe" | "trainer" => "sneaker",
                "cottage" | "house" => "house",
        "skyscraper" | "tower" => "tower",
        "fir" | "spruce" | "pine" => "pine",
        "planet" | "moon" => "planet",
        "lantern" => "lantern",
        "locker" | "frame" | "shelf" => "frame",
        "crumb" => "crumbs",
        "brush" => "paint-brush",
        "desk" => "table",
        _ => crate::things::solids().into_iter().find(|s| s.name == w).map(|s| s.name).or_else(|| crate::meant::alone(w, all, i))?,
    })
}

fn place_in_row(all: &[String], i: usize) -> Option<usize> {
    all[i.saturating_sub(4)..i].iter().rev().find_map(|w| ["second", "third", "fourth", "fifth"].iter().position(|o| o == w)).map(|k| k + 1)
}

fn count(all: &[String], i: usize) -> (usize, bool) {
    let mut n = if one(&all[i]) != all[i] { 3 } else { 1 };
    let mut extra = all[i] == "others";
    if i > 1 && all[i - 1] == "of" && one(&all[i - 2]) == "stack" {
        n = 1;
    }
    if all.get(i + 1).is_some_and(|w| w == "after") && all.get(i + 2).is_some_and(|w| one(w) == one(&all[i])) {
        n = 3;
    }
    for w in all[i.saturating_sub(4)..i].iter() {
        match w.as_str() {
            "two" | "both" | "pair" => n = 2,
            "three" => n = 3,
            "four" => n = 4,
            "five" => n = 5,
            "second" | "third" | "fourth" | "fifth" | "another" | "more" | "smaller" | "other" | "others" => extra = true,
            _ => {}
        }
    }
    (n, extra)
}

fn make(kind: &str, size: [f64; 3], name: &dyn Fn(&str) -> Option<String>, main: &str, second: &str) -> Option<(String, [f64; 3], Vec<(String, String)>)> {
    let joint = |j: &str, v: &str| vec![(j.to_string(), v.to_string())];
    Some(match kind {
        "pizza-box" => {
            let c = name("tomato").unwrap_or(main.into());
            let mut s = String::from("<mesh shape=\"box\" size=\"2.9 0.04 2.9\" pos=\"0 0.02 0\" color=\"#c79a63\"/>");
            for (w, d, x, z) in [(2.9, 0.05, 0.0, 1.43), (2.9, 0.05, 0.0, -1.43), (0.05, 2.9, 1.43, 0.0), (0.05, 2.9, -1.43, 0.0)] {
                s += &format!("<mesh shape=\"box\" size=\"{w} 0.3 {d}\" pos=\"{x} 0.15 {z}\" color=\"#e2bd86\"/>");
            }
            s += &format!("<group pos=\"0 0.31 -1.45\" turn=\"{{-168*@lid}} 0 0\"><mesh shape=\"box\" size=\"2.94 0.05 2.94\" pos=\"0 0.02 1.47\" color=\"#e2bd86\" round=\"0.02\"/><mesh shape=\"cylinder\" size=\"1.9 0.012 1.9\" pos=\"0 0.05 1.47\" color=\"#{c}\"/><mesh shape=\"cylinder\" size=\"1.6 0.014 1.6\" pos=\"0 0.052 1.47\" color=\"#{}\"/>", name("cheese").unwrap_or("f6c445".into()));
            for [x, z] in [[0.0, 0.05], [0.42, -0.28], [-0.4, -0.34], [0.3, 0.45], [-0.42, 0.34]] {
                s += &format!("<mesh shape=\"cylinder\" size=\"0.3 0.016 0.3\" pos=\"{x} 0.055 {}\" color=\"#{c}\"/>", num(1.47 + z));
            }
            s += "</group>";
            (s, [2.9, 0.34, 2.9], joint("lid", "0"))
        }
        "planet" => {
            let (body, ring) = (name("moon").or(name("planet")).unwrap_or("f1ecdd".into()), name("brass").or(name("gold")).unwrap_or(second.into()));
            let shade = name("violet").unwrap_or(second.into());
            let bands = format!("linear-gradient(180deg,#{0} 0%,#{0} 18%,#{1} 24%,#{0} 34%,#{2} 44%,#{0} 52%,#{1} 62%,#{0} 72%,#{2} 84%,#{0} 100%)", body, blend(&body, &ring, 0.5), blend(&body, &shade, 0.55));
            (format!("<group turn=\"24 0 -18\"><mesh shape=\"sphere\" size=\"1.4\" color=\"#ffffff\" shine=\"0.2\" turn=\"0 {{t*14}} 0\"><skin width=\"512\" height=\"256\"><div style=\"position:absolute; inset:0; background:{bands}\"></div></skin></mesh><mesh shape=\"lathe\" detail=\"96\" profile=\"0.92 -0.01, 1.24 -0.012, 1.24 0.012, 0.92 0.01\" color=\"#{ring}\" shine=\"0.5\"/><mesh shape=\"lathe\" detail=\"96\" profile=\"1.29 -0.01, 1.42 -0.01, 1.42 0.01, 1.29 0.01\" color=\"#{}\" shine=\"0.5\"/></group><light pos=\"-2 1.2 2.6\" color=\"#fff1d8\" power=\"2.6\" reach=\"6\"/>", blend(&ring, "ffffff", 0.35)), [2.6, 1.5, 2.6], vec![])
        }
        "lantern" => ("<mesh shape=\"cylinder\" size=\"0.46 0.1 0.46\" pos=\"0 0.05 0\" color=\"#2f2c2a\" metal=\"0.6\" shine=\"0.6\"/><mesh shape=\"cylinder\" size=\"0.36 0.46 0.36\" pos=\"0 0.34 0\" color=\"#ffd9a0\" opacity=\"0.35\" shine=\"0.9\"/><mesh shape=\"sphere\" size=\"0.2 0.3 0.2\" pos=\"0 0.33 0\" color=\"#ffb45a\" glow light=\"off\" opacity=\"{0.02 + 0.98*@light}\"/><mesh shape=\"cylinder\" size=\"0.37 0.42 0.37\" pos=\"0 0.34 0\" color=\"#ffc46e\" glow light=\"off\" opacity=\"{0.85*@light}\"/><mesh shape=\"cylinder\" size=\"0.03 0.48 0.03\" pos=\"0.19 0.34 0\" color=\"#2f2c2a\"/><mesh shape=\"cylinder\" size=\"0.03 0.48 0.03\" pos=\"-0.19 0.34 0\" color=\"#2f2c2a\"/><mesh shape=\"cone\" size=\"0.5 0.2 0.5\" pos=\"0 0.68 0\" color=\"#2f2c2a\" metal=\"0.6\" shine=\"0.6\"/><mesh shape=\"torus\" size=\"0.3\" tube=\"0.025\" turn=\"90 0 0\" pos=\"0 0.86 0\" color=\"#2f2c2a\"/><light pos=\"0 0.36 0.3\" color=\"#ffb45a\" power=\"{1.8*@light}\" reach=\"4.5\"/>".to_string(), [0.5, 1.0, 0.5], joint("light", "0")),
        "frame" => {
            let [w, h, d] = [size[0] + 0.3, size[1] + 0.24, size[2] + 0.5];
            let mut s = format!("<mesh shape=\"box\" size=\"{} {} 0.08\" pos=\"0 {} {}\" color=\"#{}\"/>", num(w + 0.24), num(h + 0.24), num(h / 2.0 + 0.01), num(-d / 2.0), blend(second, "ffffff", 0.18));
            for (a, b, x, y) in [(0.14, h + 0.14, -w / 2.0 - 0.07, (h + 0.14) / 2.0), (0.14, h + 0.14, w / 2.0 + 0.07, (h + 0.14) / 2.0), (w + 0.28, 0.14, 0.0, h + 0.07)] {
                s += &format!("<mesh shape=\"box\" size=\"{} {} {}\" round=\"0.04\" pos=\"{} {} 0\" color=\"#{second}\" shine=\"0.5\"/>", num(a), num(b), num(d), num(x), num(y));
            }
            s += &format!("<mesh shape=\"box\" size=\"{} 0.03 {}\" pos=\"0 0.015 0\" color=\"#{second}\"/>", num(w), num(d));
            (s, [w + 0.28, h + 0.14, d], vec![])
        }
        _ => return None,
    })
}

#[path = "lit.rs"]
mod lit;
#[path = "roles.rs"]
mod roles;

struct Stage<'a> {
    ready: Option<(&'static str, f64)>,
    ask: &'a Ask<'a>,
    cast: Vec<Actor>,
    lets: Vec<(String, String)>,
    props: String,
    moods: String,
    place: Place,
    hour: Hour,
    hero: usize,
    legs: Vec<Leg>,
    start: [f64; 2],
    did: Vec<String>,
    dusk: Option<f64>,
    acts: Vec<Done>,
    plot: crate::plot::Plot,
    starts: Vec<(usize, String)>,
    fell: Vec<(usize, f64, f64)>,
    edge: Option<(usize, bool)>,
    absent: Vec<String>,
    on: Vec<(String, String)>,
}

impl Stage<'_> {
    fn hue(&self, k: &str) -> Option<String> {
        self.ask.hues.iter().find(|h| h.0.split_whitespace().any(|w| w == k)).map(|h| h.1.clone())
    }

    fn beat(&mut self, name: &str, a: f64, b: f64) -> String {
        let (a, b) = if name == "open_up" && a <= 0.05 && self.cast[self.hero].kind == "tent" { (-1.5, b.max(2.2)) } else if a <= 0.05 { (-0.35 * (b - a), b) } else { (a, b) };
        let mut id = name.to_string();
        let mut n = 2;
        while self.lets.iter().any(|l| l.0 == id) {
            id = format!("{name}{n}");
            n += 1;
        }
        self.lets.push((id.clone(), format!("ramp(t, {}, {})", num(a), num(b))));
        id
    }

    fn find(&self, w: &str, from: usize, all: &[String], chess: bool) -> Option<usize> {
        let kind = known(&one(w), all, from, chess)?;
        self.cast.iter().position(|a| a.kind == kind)
    }

    fn joint(&mut self, i: usize, names: &[&str], v: String) -> bool {
        let a = &mut self.cast[i];
        let Some(j) = a.joints.iter_mut().find(|j| names.contains(&j.0.as_str())) else { return false };
        j.1 = v;
        true
    }

    fn roll(&self, i: usize) -> f64 {
        let a = &self.cast[i];
        tyre(&a.kind).map_or(0.0, |r| (a.face.to_radians().cos() / (r * a.k)).to_degrees())
    }

    fn fills(&self) -> bool {
        words(self.ask.seen).iter().any(|w| w == "pours" || w == "pour") && ["kettle", "cup"].iter().all(|k| self.cast.iter().any(|a| a.kind == *k))
    }

    fn pour(&mut self, i: usize, cup: usize, a: f64, b: f64) {
        let (k, q, c) = (self.cast[i].k, self.cast[cup].at, self.cast[cup].k);
        let tilt = -38.0f64;
        let (s, o) = tilt.to_radians().sin_cos();
        let mouth = [(1.03 * o - 0.79 * s) * k, (1.03 * s + 0.79 * o) * k];
        let top = q[1] + 0.62 * c + 0.34;
        self.cast[i].at = [q[0] - 1.45 * k - 0.1, q[1], q[2]];
        self.cast[i].face = 0.0;
        self.cast[i].go = Default::default();
        let at = self.cast[i].at;
        let a = a.min(0.15);
        let lift = self.beat("lift", a + 0.06, a + 1.2);
        let tip = self.beat("tip", a + 0.6, a + 1.5);
        let (start, end) = (a + 1.5, (b - 0.9).max(a + 3.0).min(self.ask.main - 0.2).max(a + 2.4));
        let down = self.beat("set_down", end, end + 1.2);
        let full = format!("0.06 + 0.82*line(t, {}, {})", num(start + 0.15), num(end));
        self.cast[i].go[0].push(format!("{}*({lift} - {down})", num(q[0] - mouth[0] - at[0])));
        self.cast[i].go[1].push(format!("{}*({lift} - {down})", num(top - mouth[1] - at[1])));
        self.cast[i].go[5].push(format!("{}*({tip} - {down})", num(tilt)));
        self.joint(cup, &["fill"], full.clone());
        let color = self.cast[cup].colors.get(1).cloned().unwrap_or("6b3a1c".into());
        let long = format!("({} - {}*({full}))*line(t, {}, {})", num(top - q[1] - 0.2 * c), num(0.34 * c), num(start), num(start + 0.15));
        self.props += &format!("    <mesh id=\"tea\" shape=\"cylinder\" size=\"{{0.045*(1 - line(t, {}, {}))}} {{{long}}} {{0.045*(1 - line(t, {}, {}))}}\" pos=\"{} {{{} - 0.5*{long}}} {}\" color=\"#{color}\" shine=\"0.25\" from=\"{}s\" to=\"{}s\"/>\n", num(end - 0.2), num(end), num(end - 0.2), num(end), num(q[0]), num(top), num(q[2]), num(start), num(end));
        let cause = "#tea starts + 0.4s".to_string();
        self.props += &format!("    <steam id=\"steam\" on=\"#{}\" from=\"{cause}\"/>\n", self.cast[cup].id);
        self.plot.causes.push((cause, format!("{}s", num(start + 0.4))));
        self.plot.links.push(("#tea starts".into(), "#steam".into()));
        self.did.push("pours".into());
    }

    fn waters(&self) -> Option<(usize, usize)> {
        let at = |k: &str| self.cast.iter().position(|a| a.kind == k);
        at("watering-can").zip(at("plant")).filter(|_| words(self.ask.seen).iter().any(|w| ["pours", "pour", "waters"].contains(&w.as_str())))
    }

    fn water(&mut self, can: usize, plant: usize, a: f64, b: f64) {
        let (p, k) = (self.cast[plant].at, self.cast[can].k);
        let a = a.max(0.3);
        let end = (b - 0.6).max(a + 3.0).min(self.ask.main - 0.4).max(a + 2.2);
        self.cast[can].at = [p[0] - 1.55 * k, p[1], p[2] + 0.1];
        self.cast[can].face = 0.0;
        self.cast[can].go = Default::default();
        let tip = self.beat("tip", a, a + 1.2);
        let back = self.beat("tip_back", end, end + 1.0);
        let pour = self.beat("pour", a + 1.1, end + 0.2);
        let grow = self.beat("grow_up", a + 1.6, end + 1.2);
        self.joint(can, &["tilt"], format!("{tip} - {back}"));
        self.joint(can, &["pour"], pour);
        self.joint(plant, &["grow"], format!("0.3 + 0.7*{grow}"));
        self.joint(plant, &["soil"], "1".into());
        self.did.push("waters".into());
    }

    fn whole(&self) -> f64 {
        self.ask.main + (self.ask.main * 0.3158).clamp(2.4, 3.4)
    }

    fn pace(&self, by: f64, most: f64) -> f64 {
        (by / self.whole().max(1.0)).min(most)
    }

    fn faces(&self, i: usize) -> f64 {
        self.cast[i].face + self.cast[i].go[4].iter().filter_map(|g| {
            let (a, b) = g.split_once(" + ")?;
            Some(a.trim().parse::<f64>().ok()? + b.strip_suffix("*t")?.parse::<f64>().ok()? * self.whole())
        }).sum::<f64>()
    }

    fn podium(&mut self, stays: &[usize]) {
        if let Some(("stage", scale)) = self.ready {
            let far = stays.iter().filter(|i| self.cast[**i].kind != "planet").map(|i| { let a = &self.cast[*i]; a.at[0].hypot(a.at[2]) + (a.size[0].max(a.size[2]) * 0.5 + if a.kind == "loaf" && a.joints.iter().any(|j| j.0 == "slice") { 0.9 } else { 0.0 }) * a.k }).fold(0.0, f64::max);
            self.ready = Some(("stage", scale.max(((far / 1.38).min(4.0) * 20.0).ceil() / 20.0)));
        }
    }

    fn settles(&mut self, i: usize, place: Place, said: &str) -> Option<f64> {
        let a = &self.cast[i];
        let own: Vec<&String> = a.go.iter().flatten().chain(a.joints.iter().map(|j| &j.1)).chain(&a.grow).collect();
        let first = |v: &str| v.split("(t, ").nth(1).and_then(|r| r.split(',').next()).and_then(|n| n.trim().parse::<f64>().ok());
        let soon = own.iter().any(|g| g.contains("sin(") || g.contains("*t") || g.contains("t*") || first(g).is_some_and(|f| f < SOON)) || self.lets.iter().any(|l| first(&l.1).is_some_and(|f| f < SOON));
        let still = crate::meant::stays(&a.kind) || a.fall.is_some() || a.raw.is_some() || a.from.is_some_and(|f| f > 0.0);
        let small = a.size[0].max(a.size[2]) < 2.6 && a.size[1] < 2.2;
        if soon || still || !small || !matches!(place, Place::Plain | Place::Table | Place::Terrace | Place::Room) {
            return None;
        }
        let spills = crate::things::solids().into_iter().find(|s| s.name == a.kind).is_some_and(|s| s.body.contains("<flame") || s.joints.iter().any(|j| j.0 == "fill"));
        if spills || !told(said, &SET_DOWN) {
            return Some(if place == Place::Plain { 1.4 } else { 2.4 });
        }
        let up = num((a.size[1] * 0.55).clamp(0.25, 0.7));
        self.lets.push(("put_down".into(), "ramp(t, -0.4, 0.85)".into()));
        self.cast[i].go[1].push(format!("{up}*(1 - put_down)"));
        self.cast[i].go[5].push("7*(1 - put_down)".into());
        None
    }

    fn unmoved(&self, m: &Mark) -> bool {
        self.fell.is_empty() && self.lets.len() == m.lets && self.props.len() == m.props && self.cast.len() == m.cast.len() && self.cast.iter().zip(&m.cast).all(|(a, b)| a.go.each_ref().map(Vec::len) == b.0 && a.grow == b.1 && a.joints == b.2 && a.from == b.3)
    }

    fn row(&self, i: usize) -> Vec<usize> {
        let k = self.cast[i].kind.clone();
        (0..self.cast.len()).filter(|j| self.cast[*j].kind == k && self.cast[*j].extra == self.cast[i].extra).collect()
    }

    fn cast_all(&mut self, sentences: &[String], chess: bool) {
        let first = |s: &Stage, k: &str| s.cast.iter().any(|a| a.kind == k);
        for (j, s) in sentences.iter().enumerate() {
            let all = words(s);
            let mut here: Vec<(usize, String)> = vec![];
            for (i, w) in all.iter().enumerate() {
                let clone = (w == "others").then(|| self.cast.last().map(|a| a.kind.clone())).flatten();
                let Some(kind) = clone.as_deref().or(known(&one(w), &all, i, chess)) else {
                    continue;
                };
                let (mut n, extra) = count(&all, i);
                if first(self, kind) && (!extra || crate::meant::stays(kind)) {
                    let id = self.cast.iter().find(|a| a.kind == kind).map(|a| a.id.clone()).unwrap_or_default();
                    self.stands(&all, i, &id, kind, &here);
                    here.push((i, id));
                    continue;
                }
                if w == "glass" && all.get(i + 1).is_some_and(|n| known(&one(n), &all, i + 1, chess).is_some_and(|k| k != "drinking-glass")) {
                    continue;
                }
                let nth = place_in_row(&all, i);
                let another = all[i.saturating_sub(4)..i].iter().any(|w| w == "another");
                if !first(self, kind) && (nth.is_some() || another) && !crate::meant::stays(kind) {
                    self.add(kind, 0, false, "");
                }
                if let Some(nth) = nth {
                    n = (nth + 1).saturating_sub(self.cast.iter().filter(|a| a.kind == kind).count());
                }
                if kind == "bench" && self.place == Place::Table {
                    continue;
                }
                if roles::part_of(kind, &all, i, chess) || self.place == Place::Street && roles::of_street(kind, &all, i) {
                    continue;
                }
                if matches!(kind, "crumbs" | "chess-board") || roles::single(kind, &all, i) {
                    n = 1;
                }
                if kind == "pine" || kind == "tree" && self.place == Place::Forest || kind == "table" && self.place == Place::Table || kind == "chess-board" && self.place == Place::Board {
                    continue;
                }
                let near = all[i.saturating_sub(5)..i].iter().rev().find(|w| ["on", "beside", "front", "below", "behind", "into", "between", "under", "over"].contains(&w.as_str())).cloned().unwrap_or_default();
                let had = self.cast.len();
                for _ in 0..n.min(5) {
                    self.add(kind, j, extra, &near);
                }
                for k in had..self.cast.len() {
                    let id = self.cast[k].id.clone();
                    self.stands(&all, i, &id, kind, &here);
                    here.push((i, id));
                }
            }
        }
    }

    fn stands(&mut self, all: &[String], i: usize, id: &str, kind: &str, here: &[(usize, String)]) {
        let from = i.saturating_sub(5);
        let before = all[from..i].iter().rposition(|w| ["on", "onto", "with", "under", "beside", "behind", "below", "front"].contains(&w.as_str())).map(|k| k + from);
        let Some(k) = before else { return };
        let small = |s: &Stage, id: &str| s.cast.iter().find(|a| a.id == id).is_some_and(|a| !HOLDS.contains(&a.kind.as_str()) && a.size[0].max(a.size[2]) <= 1.6 && a.size[1] <= 1.5);
        if HOLDS.contains(&kind) && matches!(all[k].as_str(), "on" | "onto") {
            let mut to = k;
            for (at, who) in here.iter().rev() {
                let apart = all[*at..to].iter().any(|w| PARTS.contains(&w.as_str())) && to != k;
                if apart || !small(self, who) {
                    break;
                }
                self.on.retain(|p| p.0 != *who);
                self.on.push((who.clone(), id.to_string()));
                to = *at;
            }
        } else if all[k] == "with" && k > 0 && HOLDS.contains(&one(&all[k - 1]).as_str()) && small(self, id) {
            if let Some((_, table)) = here.iter().rev().find(|h| h.0 + 1 == k) {
                self.on.push((id.to_string(), table.clone()));
            }
        }
    }

    fn holder(&self, i: usize) -> Option<usize> {
        let to = &self.on.iter().find(|p| p.0 == self.cast[i].id)?.1;
        self.cast.iter().position(|a| a.id == *to)
    }

    fn put(&mut self) {
        for t in 0..self.cast.len() {
            let who: Vec<usize> = (0..self.cast.len()).filter(|i| *i != self.hero && self.holder(*i) == Some(t)).collect();
            let [w, h, _] = self.cast[t].size.map(|v| v * self.cast[t].k);
            let beside = self.holder(self.hero) == Some(t);
            for (n, i) in who.iter().enumerate() {
                let own = self.cast[*i].size;
                let k = self.cast[*i].k.min(0.45 * h / own[1]).min(w * 0.7 / who.len() as f64 / own[0].max(own[2]));
                let x = if beside { w * 0.33 * if n % 2 == 0 { 1.0 } else { -1.0 } } else { (n as f64 - (who.len() - 1) as f64 / 2.0) * w * 0.8 / who.len() as f64 };
                let [a, b, c] = self.cast[t].at;
                self.cast[*i].k = (k * 100.0).round() / 100.0;
                self.cast[*i].at = [a + x, b + h, c];
                self.cast[*i].face = -14.0;
            }
        }
    }

    fn add(&mut self, kind: &str, said: usize, extra: bool, near: &str) -> usize {
        let n = self.cast.iter().filter(|a| a.kind == kind).count();
        let stem = kind.rsplit('-').next().unwrap_or(kind).to_string();
        let stem = match kind { "wind-turbine" => "turbine".into(), "robot-vacuum" => "robot".into(), "desk-lamp" => "lamp".into(), "cardboard-box" => "box".into(), "pizza-box" => "pizzabox".to_string(), _ => stem };
        let kin = crate::meant::kin().filter(|k| k.0 == kind && n == 0).map(|k| k.1);
        let mut a = Actor { id: if let Some(k) = kin { k } else if n == 0 { stem } else { format!("{stem}{}", n + 1) }, kind: kind.into(), raw: None, colors: vec![], size: [1.0; 3], at: [0.0; 3], face: 0.0, k: 1.0, go: Default::default(), grow: None, joints: vec![], from: None, fall: None, said, extra, near: near.into() };
        if let Some(s) = crate::things::solids().into_iter().find(|s| s.name == kind) {
            a.size = measured(&s);
            a.colors = self.paint(&s);
            a.joints = s.joints.iter().map(|j| (j.0.to_string(), j.1.to_string())).collect();
        }
        self.cast.push(a);
        self.cast.len() - 1
    }

    fn brand(&self) -> [String; 3] {
        let hues: Vec<String> = self.ask.hues.iter().map(|h| h.1.clone()).collect();
        let main = hues.iter().find(|h| (0.06..0.75).contains(&bright(h)) && vivid(h) > 0.15).or(hues.first()).cloned().unwrap_or("c8421f".into());
        let dark = hues.iter().filter(|h| **h != main).min_by(|a, b| bright(a).total_cmp(&bright(b))).cloned().unwrap_or("22242a".into());
        let third = hues.iter().filter(|h| **h != main && **h != dark).max_by(|a, b| vivid(a).total_cmp(&vivid(b))).cloned().unwrap_or("f4ead8".into());
        [main, dark, third]
    }

    fn drink(&self) -> Option<String> {
        const DRINKS: [(&str, &str); 10] = [("water", "6cc0ea"), ("juice", "f39a1f"), ("lemonade", "f2dc6a"), ("milk", "fbf6ea"), ("coffee", "4a2c1a"), ("tea", "b5601c"), ("wine", "7c1730"), ("oil", "d9a520"), ("beer", "e0a02a"), ("cola", "3a1c12")];
        let all = words(&self.ask.seen.to_lowercase());
        let (name, usual) = DRINKS.iter().find(|d| all.iter().any(|w| w == d.0))?;
        Some(self.hue(name).unwrap_or(usual.to_string()))
    }

    fn paint(&self, s: &Solid) -> Vec<String> {
        if let Some(c) = crate::meant::paint(s.name, &s.colors, &self.brand(), |k| self.hue(k)) {
            return c;
        }
        let mut c: Vec<String> = s.colors.iter().map(|c| c.trim_start_matches('#').to_string()).collect();
        let [main, dark, third] = self.brand();
        let mut set = |i: usize, v: Option<String>| if let (Some(slot), Some(v)) = (c.get_mut(i), v) { *slot = v; };
        match s.name {
            "tent" => {
                let canvas = self.hue("canvas").unwrap_or(main.clone());
                set(1, Some(blend(&canvas, &self.hue("ember").unwrap_or(main), 0.6)));
                set(0, Some(canvas));
            }
            "telescope" => set(0, self.hue("brass").or(self.hue("gold"))),
            "chess-queen" | "chess-rook" | "chess-bishop" | "chess-knight" | "chess-pawn" => set(0, self.hue("ivory")),
            "chess-king" => set(0, Some("2e2622".into())),
            "chess-board" => {
                set(0, self.hue("ivory"));
                set(1, self.hue("walnut"));
            }
            "plant" | "pot" => {
                let clay = self.hue("clay").or(self.hue("terracotta"));
                let rim = clay.as_ref().map(|c| blend(c, "ffffff", 0.14));
                set(0, clay);
                if s.name == "pot" {
                    set(1, rim);
                } else {
                    set(3, rim);
                    let leaf = self.hue("leaf");
                    set(2, leaf.as_ref().map(|l| blend(l, "a8e070", 0.3)));
                    set(1, leaf);
                }
            }
            "desk-lamp" => {
                set(0, Some(self.hue("brass").unwrap_or(main)));
                set(2, Some(blend(&dark, "000000", 0.2)));
            }
            "robot-dock" => {
                set(1, Some(dark));
                set(2, Some(third));
            }
            "drinking-glass" | "wineglass" | "bottle" | "dropper-bottle" => {
                set(1, self.drink());
                if s.name == "bottle" {
                    set(2, Some(third));
                    set(3, Some(main));
                }
            }
            "cardboard-box" => set(2, Some(self.hue("teal").unwrap_or(main))),
            "wind-turbine" => {}
            "surfboard" => {
                set(0, Some("f8f4ea".into()));
                set(1, self.hue("sunset").or(Some(third)));
                set(2, Some(main));
            }
            "car" if self.place == Place::Street => {
                let n = self.cast.iter().filter(|a| a.kind == "car").count();
                set(0, Some(["e6e4ee", "9a9bb0", "f0c95a", "c8c9d6", "7d8098"][n % 5].into()));
            }
            "pizza" => set(2, self.hue("tomato").map(|t| blend(&t, "7a1a10", 0.25))),
            n if OWN.contains(&n) => {}
            _ => {
                set(0, Some(main));
                set(1, Some(dark));
                set(2, Some(third));
            }
        }
        c
    }

    fn low(&self) -> bool {
        let [w, h, _] = self.cast[self.hero].size;
        h < w * 0.4
    }

    fn pair(&self) -> Option<usize> {
        let still = |a: &Actor| a.go[0].is_empty() && a.go[2].is_empty();
        let main = &self.cast[self.hero];
        let tall = self.ask.size.1 > self.ask.size.0 * 1.2;
        let round: Vec<usize> = (0..self.cast.len()).filter(|i| *i != self.hero && !matches!(self.cast[*i].kind.as_str(), "pizza-box" | "crumbs")).collect();
        let [one] = round[..] else { return None };
        let b = &self.cast[one];
        let fits = tall && matches!(self.place, Place::Plain | Place::Table) && self.ready.is_none_or(|r| r.0 == "stage") && self.on.is_empty() && self.legs.is_empty();
        let beside = !["front", "behind", "between", "under", "over", "below", "into"].contains(&b.near.as_str()) && !matches!(b.kind.as_str(), "frame" | "planet" | "table" | "house");
        let level = (b.at[1] - main.at[1]).abs() < 0.01 && b.size[1] * b.k <= (main.size[1] * main.k * 1.5).max(1.6);
        (fits && beside && level && still(main) && still(b) && b.fall.is_some()).then_some(one)
    }

    fn next(&self) -> bool {
        let lands = |a: &Actor| a.fall.as_ref().is_some_and(|f| f.0 == "lands");
        let wide = self.ask.size.0 > self.ask.size.1 * 1.2;
        let fits = wide && self.place == Place::Plain && self.legs.is_empty() && self.on.is_empty() && self.ask.main >= 4.0;
        fits && lands(&self.cast[self.hero]) && self.cast.iter().filter(|a| lands(a)).count() > 1
    }

    fn aside(&self) -> Option<usize> {
        let said = words(&format!("{} {}", self.ask.head, self.ask.body.join(" ")).to_lowercase());
        let wide = self.ask.size.0 > self.ask.size.1 * 1.2;
        let falls = self.cast.iter().filter(|a| a.fall.is_some()).count();
        (0..self.cast.len()).find(|i| *i != self.hero && self.cast[*i].kind == "desk-lamp").filter(|_| wide && self.place == Place::Plain && falls > 1 && !said.iter().any(|w| matches!(one(w).as_str(), "lamp" | "light")))
    }

    fn arc(&self) -> Option<usize> {
        self.pair().filter(|j| self.cast[*j].kind == "pizza" && self.cast.iter().any(|a| a.kind == "pizza-box"))
    }

    fn opening(&self, up: bool, pair: Option<usize>, next: bool) -> Option<(Vec<usize>, f64)> {
        let main = vec![self.hero];
        let tall = self.ask.size.1 > self.ask.size.0 * 1.2;
        let boxed = self.cast.iter().position(|a| a.kind == "pizza-box").filter(|_| tall && self.cast[self.hero].kind == "pizza");
        if let Some(i) = boxed {
            return Some((vec![self.hero, i], 0.95));
        }
        if up {
            return Some((main, 0.55));
        }
        if pair.is_some() {
            return Some((main, 0.95));
        }
        next.then_some((main, 0.65))
    }

    fn spread(&mut self, pair: Option<usize>) {
        let main = &self.cast[self.hero];
        let (over, tall) = (main.size[0].max(main.size[2]) * main.k, main.size[1] * main.k);
        if main.kind != "cardboard-box" {
            self.cast.iter_mut().filter(|a| a.kind == "cardboard-box" && a.fall.is_some()).for_each(|a| a.k = a.k.min((over * 1.4 / a.size[0]).min(tall / a.size[1]).max(0.45)));
        }
        let wide = |a: &Actor| if a.kind == "cardboard-box" { if a.joints.iter().any(|j| j.0 == "tape" && j.1 == "1") { 1.02 * a.k } else { 1.25 * a.k } } else { a.size[0].hypot(a.size[2]) * a.k / 2.0 };
        let still = |a: &Actor| a.go[0].is_empty() && a.go[2].is_empty();
        let flat = |a: &Actor| matches!(a.kind.as_str(), "frame" | "planet" | "table");
        let apart = |a: &Actor, b: &Actor| (a.fall.is_some() || b.fall.is_some()) && still(a) && still(b) && (a.at[1] - b.at[1]).abs() <= 0.3 && !flat(a) && !flat(b);
        let need = |a: &Actor, b: &Actor| wide(a) + wide(b) + 0.12;
        if let Some(j) = pair {
            let b = &self.cast[j];
            let far = self.cast.iter().enumerate().filter(|(i, a)| *i != j && apart(a, b)).map(|(_, a)| need(a, b)).fold(0.0, f64::max);
            let [x, _, z] = self.cast[self.hero].at;
            if far > 0.0 {
                let boxed = self.cast.iter().any(|a| a.kind == "pizza-box");
                let (aside, back) = if boxed { (0.32, -0.95) } else if self.low() { (0.5, 0.87) } else { (0.71, 0.71) };
                (self.cast[j].at[0], self.cast[j].at[2]) = (((x + far * aside) * 100.0).round() / 100.0, ((z - far * back) * 100.0).round() / 100.0);
            }
        }
        let main = &self.cast[self.hero];
        let front: Vec<usize> = (0..self.cast.len()).filter(|j| *j != self.hero).filter(|j| { let b = &self.cast[*j]; b.fall.is_some() && apart(main, b) && b.at[2] > 0.0 && b.size[0] * b.k > main.size[0] * main.k * 1.6 }).collect();
        front.into_iter().for_each(|j| self.cast[j].at[2] = -0.5);
        for i in 0..self.cast.len() {
            for j in 0..self.cast.len() {
                let (a, b) = (&self.cast[i], &self.cast[j]);
                if i == j || j == self.hero || !apart(a, b) {
                    continue;
                }
                let (dx, dz, need) = (b.at[0] - a.at[0], b.at[2] - a.at[2], need(a, b));
                if dx.hypot(dz) < need {
                    let side = if dx < 0.0 { -1.0 } else { 1.0 };
                    let x = a.at[0] + side * (need * need - (dz * dz).min(need * need)).sqrt();
                    self.cast[j].at[0] = x;
                }
            }
        }
        let aside = self.aside();
        let [x, _, z] = self.cast[self.hero].at;
        let next = self.cast.iter().filter(|a| a.fall.is_some() && a.at[0] > x + 0.5).min_by(|a, b| a.at[0].total_cmp(&b.at[0])).map(|a| [a.at[0], a.at[2]]);
        let between = aside.zip(next);
        if let Some((j, to)) = between {
            self.cast[j].k = 1.15;
            let taken: Vec<([f64; 2], f64)> = self.cast.iter().enumerate().filter(|(i, a)| *i != j && apart(a, &self.cast[j])).map(|(_, a)| ([a.at[0], a.at[2]], need(a, &self.cast[j]))).collect();
            let (mid, back) = ((x + to[0]) / 2.0, z.min(to[1]) - 1.25);
            let back = (0..12).map(|k| back - k as f64 * 0.2).find(|b| taken.iter().all(|(at, r)| (mid - at[0]).hypot(b - at[1]) >= *r)).unwrap_or(back);
            (self.cast[j].at[0], self.cast[j].at[2]) = ((mid * 100.0).round() / 100.0, (back * 100.0).round() / 100.0);
        }
        for j in (0..self.cast.len()).filter(|j| *j != self.hero && between.is_none_or(|b| b.0 != *j)) {
            let b = &self.cast[j];
            let taken: Vec<([f64; 2], f64)> = self.cast.iter().enumerate().filter(|(i, a)| *i != j && apart(a, b)).map(|(_, a)| ([a.at[0], a.at[2]], need(a, b))).collect();
            let gap = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
            let free = |p: [f64; 2]| taken.iter().all(|(at, r)| gap(p, *at) >= r - 0.01);
            let here = [b.at[0], b.at[2]];
            let front = if aside == Some(j) { self.cast[self.hero].at[2] - 0.9 } else if b.fall.is_none() { self.cast[self.hero].at[2] + 0.2 } else { f64::MAX };
            let cost = |p: [f64; 2]| gap(p, here) + (p[1] - front).max(0.0) * 3.0;
            let right = self.cast.iter().filter(|a| a.fall.is_some()).map(|a| a.at[0]).fold(f64::MIN, f64::max);
            let set = aside == Some(j) && !self.props.contains(" cone=\"120\"");
            if !free(here) || set {
                let round = taken.iter().flat_map(|(at, r)| (if aside == Some(j) { -3 } else { 0 }..=12).map(move |k| (k as f64 * 15.0).to_radians()).map(move |a| [at[0] + r * a.cos(), at[1] + r * a.sin()]));
                if let Some(p) = round.filter(|p| free(*p) && (aside != Some(j) || p[0] > right)).min_by(|p, q| cost(*p).total_cmp(&cost(*q))) {
                    (self.cast[j].at[0], self.cast[j].at[2]) = ((p[0] * 100.0).round() / 100.0, (p[1] * 100.0).round() / 100.0);
                }
            }
        }
    }

    fn lay(&mut self) {
        let [main, dark, _] = self.brand();
        let tall = self.ask.size.1 > self.ask.size.0 * 1.2;
        let hues: Vec<(String, String)> = self.ask.hues.to_vec();
        let name = |k: &str| hues.iter().find(|h| h.0.split_whitespace().any(|w| w == k)).map(|h| h.1.clone());
        let hero = self.hero;
        for a in self.cast.iter_mut() {
            a.k = match (a.kind.as_str(), self.place) {
                ("wind-turbine", _) => 0.42,
                ("telescope", Place::Terrace) => 1.3,
                ("house", Place::Hill) => 0.34,
                ("robot-vacuum" | "robot-dock", _) => 0.8,
                ("chair", Place::Room) => 1.25,
                ("table", Place::Room) => 1.0,
                ("beach-ball", _) => 1.0,
                ("parasol", _) => 1.15,
                ("campfire", _) => 0.95,
                ("cup", _) => 0.8,
                (_, Place::Street) if a.kind == "car" => 0.8,
                ("chair" | "desk-lamp", _) if a.said > 0 || a.extra => 0.62,
                _ => 1.0,
            };
            if a.extra && matches!(a.kind.as_str(), "pot" | "plant" | "succulent") {
                a.k = 0.62;
            }
        }
        let big = self.cast[hero].size.map(|v| v * self.cast[hero].k);
        for i in 0..self.cast.len() {
            if self.cast[i].raw.is_some() {
                continue;
            }
            let kind = self.cast[i].kind.clone();
            if let Some((raw, size, joints)) = make(&kind, big, &name, &main, &dark) {
                let a = &mut self.cast[i];
                (a.raw, a.size, a.joints) = (Some(raw), size, joints);
            }
        }
        let (mut side, mut used) = (1.0, [big[0] / 2.0; 2]);
        let room = self.ready.filter(|r| r.0 != "living-room").and_then(|(name, scale)| crate::sets::all().into_iter().find(|s| s.name == name)?.deep().map(|v| v * scale));
        let heroes = self.row(hero);
        let hops = words(self.ask.seen).iter().any(|w| w == "hop" || w == "hops");
        let mut base = 0.0;
        let held: Vec<Option<usize>> = (0..self.cast.len()).map(|i| self.holder(i)).collect();
        for t in (0..self.cast.len()).filter(|t| *t != hero && held.contains(&Some(*t)) && held[hero] != Some(*t)) {
            self.cast[t].k = (big[1] * 0.55 / self.cast[t].size[1]).clamp(0.5, 1.0);
        }
        for i in 0..self.cast.len() {
            if i != hero && held[i].is_some() {
                continue;
            }
            let [w, h, d] = self.cast[i].size.map(|v| v * self.cast[i].k);
            let near = self.cast[i].near.clone();
            let kind = self.cast[i].kind.clone();
            if let Some(n) = heroes.iter().position(|x| *x == i) {
                if self.place == Place::Hill {
                    let [x, z] = [[0.4, -1.6], [-3.6, -4.4], [4.3, -5.0], [-7.0, -7.0], [8.0, -7.5]][n.min(4)];
                    self.cast[i].at = [x * if tall { 0.7 } else { 1.0 }, 0.0, z];
                } else if n > 0 {
                    let s = if n % 2 == 1 { 1.0 } else { -1.0 };
                    self.cast[i].at = [s * (w + 0.3) * n.div_ceil(2) as f64, 0.0, -0.5 * n as f64];
                }
                continue;
            }
            match (kind.as_str(), self.place) {
                ("planet", _) => self.cast[i].at = if tall { [0.9, 4.3, -1.4] } else { [2.5, 3.3, -1.5] },
                ("frame", _) => self.cast[i].at = [0.0, 0.0, -big[2] / 2.0 - d / 2.0 - 1.5],
                ("pizza-box", _) => (self.cast[i].at, self.cast[i].face) = ([0.0, 0.0, 0.0], if tall { -6.0 } else { 78.0 }),
                ("crumbs", _) => {}
                _ if hops && !self.cast[i].extra && self.cast[i].said == 1 => {
                    let [x, z] = [[1.25, 0.75], [-1.3, 0.8], [1.35, -0.75], [-1.35, -0.7], [0.0, 1.5]][i % 5];
                    self.cast[i].at = [x, 0.0, z];
                }
                ("robot-dock", _) => self.cast[i].at = [if tall { 0.55 } else { 1.3 }, 0.0, -2.05],
                ("house", Place::Hill) => {
                    let n = i - self.row(i)[0];
                    let [x, z] = [[-2.1, 0.9], [2.5, 0.5], [-3.9, 0.1], [4.1, 1.0], [0.9, 2.2]][n.min(4)];
                    self.cast[i].at = [x * if tall { 0.62 } else { 1.0 }, 0.0, z];
                    self.cast[i].face = [18.0, -16.0, 30.0, -28.0, 6.0][n.min(4)];
                }
                ("house", Place::Street) => {
                    let n = i - self.row(i)[0];
                    self.cast[i].at = [(n as f64 - 1.0) * (w + 0.5), 0.0, -d / 2.0 - 3.2];
                }
                ("car", Place::Street) => {
                    let n = i - self.row(i)[0];
                    self.cast[i].at = [-5.0 + n as f64 * 3.9, 0.0, -2.2];
                }
                ("campfire", _) => self.cast[i].at = [1.15, 0.0, big[2] / 2.0 + 0.55],
                ("chair", Place::Room) => self.cast[i].at = [if tall { -0.75 } else { -1.5 }, 0.0, -0.3],
                ("table", Place::Room) if !held.contains(&Some(i)) => {
                    self.cast[i].k = 0.8;
                    self.cast[i].at = [if tall { -2.7 } else { -3.6 }, 0.0, -1.2];
                }
                ("cardboard-box", _) if self.cast[i].extra => {
                    let n = i - self.row(i)[0];
                    let [x, y, z] = [[1.02, 0.0, -0.1], [-1.02, 0.0, -0.14], [0.52, 1.0, -0.1], [-0.5, 1.0, -0.06], [0.0, 2.0, -0.1]][n.min(4)];
                    self.cast[i].at = [x * w, y * 0.94, z];
                    self.cast[i].face = [3.0, -4.0, -3.0, 5.0, 2.0][n.min(4)];
                    for j in &mut self.cast[i].joints {
                        j.1 = if j.0 == "tape" || j.0 == "strip" && n == 0 { "1".into() } else { "0".into() };
                    }
                }
                _ if held[hero] == Some(i) => {
                    base = h;
                    self.cast[i].at = [0.0, 0.0, 0.0];
                }
                _ if near == "on" && !held.contains(&Some(i)) && self.cast[i].said == self.cast[hero].said && base == 0.0 && matches!(kind.as_str(), "stool" | "table" | "book" | "cardboard-box" | "chair") => {
                    base = h;
                    self.cast[i].at = [0.0, 0.0, 0.0];
                }
                _ => {
                    let s = (side < 0.0) as usize;
                    let gap = if tall { 0.06 } else { 0.28 };
                    let x = side * (used[s] + gap + w / 2.0);
                    used[s] += gap + w;
                    let z = if near == "front" { big[2] / 2.0 + d / 2.0 + 0.3 } else if near == "behind" || h > big[1] * 1.25 { -0.7 } else { 0.35 };
                    let z = room.map_or(z, |deep| z.max((d - deep) / 2.0).min(z.max(0.35)));
                    self.cast[i].at = [x, 0.0, z];
                    if self.place == Place::Beach {
                        self.cast[i].at = [x * 1.45, 0.0, z - 0.6];
                    }
                    self.cast[i].face = -side * 14.0;
                    side = -side;
                }
            }
        }
        if base > 0.0 {
            heroes.iter().for_each(|i| self.cast[*i].at[1] = base);
        }
        if self.place == Place::Hill {
            for i in 0..self.cast.len() {
                let [x, _, z] = self.cast[i].at;
                self.cast[i].at[1] = if self.ready.is_some() { 0.0 } else { hill(x, z) - 0.05 };
            }
        }
        if self.place == Place::Board {
            let mut free = [[1.5, -1.5], [-1.5, -2.5], [2.5, 0.5], [-2.5, 0.5], [0.5, -3.5], [-3.5, -1.5], [3.5, -2.5]].into_iter();
            for i in 0..self.cast.len() {
                self.cast[i].at = match self.cast[i].kind.as_str() {
                    "chess-queen" => [-0.5, 0.3, 0.5],
                    "chess-king" => [0.5, 0.3, 0.5],
                    _ => free.next().map_or([-0.5, 0.3, -2.5], |[x, z]| [x, 0.3, z]),
                };
                self.cast[i].face = 0.0;
            }
        }
        self.put();
    }

    fn set(&mut self) -> String {
        let [_, dark, _] = self.brand();
        let light = self.ask.hues.iter().map(|h| h.1.clone()).max_by(|a, b| bright(a).total_cmp(&bright(b))).unwrap_or("f4efe6".into());
        let evening = matches!(self.hour, Hour::Dusk | Hour::Night | Hour::Dim);
        let mut out = String::new();
        let mut put = |s: String| out += &format!("    {s}\n");
        if crate::meant::afloat() {
            put(crate::meant::sea(self.hue("sea").or(self.hue("water"))));
            return out + &self.props;
        }
        if let Some((name, scale)) = self.ready {
            let [main, _, _] = self.brand();
            let wall = blend(&dark, "000000", 0.15);
            let tones = match name {
                "stage" if evening => format!(" colors=\"#{} #{} #{} #{}\"", blend(&dark, "000000", 0.2), blend(&dark, "ffffff", 0.2), roles::quiet(&main, &dark), blend(&main, &dark, 0.85)),
                "stage" => format!(" colors=\"#{} #{} #{} #{}\"", blend(&light, "e6d3c3", 0.25), if self.legs.is_empty() { blend(&light, "ffffff", 0.5) } else { blend(&light, "a8957f", 0.5) }, blend(&main, &light, 0.72), blend(&main, &light, 0.82)),
                "desk" if evening => format!(" colors=\"#a8703f #{wall} #{} #{main}\"", blend(&dark, "ffffff", 0.15)),
                "living-room" if evening => format!(" colors=\"#{wall} #{} #8a5f3c #{main} #{}\"", blend(&dark, "ffffff", 0.18), blend(&light, &dark, 0.5)),
                "living-room" => format!(" colors=\"#{} #{} #c79a68 #{} #f3ecdf\"", blend(&light, "ffffff", 0.1), blend(&light, "b9c4bd", 0.45), blend(&main, "ffffff", 0.3)),
                "kitchen" if evening => format!(" colors=\"#cfc8bf #{wall} #{} #a8703f\"", blend(&dark, "ffffff", 0.1)),
                _ => String::new(),
            };
            let away = match name { "living-room" if self.ask.size.0 > self.ask.size.1 * 1.2 => " pos=\"-5 0 -1.5\"", "living-room" => " pos=\"0 0 -1.5\"", _ => "" };
            let twice = self.cast.get(self.hero).and_then(|h| {
                let set = crate::sets::all().into_iter().find(|s| s.name == name)?;
                [h.id.as_str(), h.kind.as_str(), h.kind.rsplit('-').next().unwrap_or("")].into_iter().find(|w| set.holds(w)).map(|w| format!(" without=\"{w}\""))
            });
            let twice = twice.unwrap_or(if name == "stage" { " without=\"ring\"".into() } else { String::new() });
            let twice = if name == "living-room" && self.lamp().is_some_and(|i| self.cast[i].kind == "campfire") { " without=\"sofa\"".to_string() } else { twice };
            let twice = match self.lamp().filter(|_| matches!(name, "desk" | "kitchen")) {
                Some(_) if twice.is_empty() => " without=\"moonlight\"".to_string(),
                Some(_) => twice.replacen("without=\"", "without=\"moonlight ", 1),
                None => twice,
            };
            let faint = if self.lamp().is_some() && self.hour != Hour::Bright && crate::sets::all().iter().any(|s| s.name == name && s.joints.iter().any(|j| j.0 == "light")) { if name == "street" { " light=\"0.15\"" } else { " light=\"0.1\"" } } else { "" };
            put(format!("<set name=\"{name}\"{twice}{tones}{faint}{away}{} avoid=\"words\"/>", if scale == 1.0 { String::new() } else { format!(" scale=\"{}\"", num(scale)) }));
            return out;
        }
        match self.place {
            Place::Plain => put(format!("<mesh shape=\"plane\" size=\"60 1 60\" color=\"{}\"{}/>", self.ask.floor, if self.ask.floor == "#7fae6b" { " surface=\"grass\"" } else { " shine=\"0.2\"" })),
            Place::Room => {
                let wall = if evening { blend(&dark, "000000", 0.15) } else { blend(&light, "ffffff", 0.1) };
                put("<mesh shape=\"plane\" size=\"24 1 18\" color=\"#d8b688\" surface=\"planks\" shine=\"0.35\"/>".into());
                put(format!("<mesh shape=\"box\" size=\"24 10 0.2\" pos=\"0 5 -2.5\" color=\"#{wall}\"/>"));
                put(format!("<mesh shape=\"box\" size=\"24 0.22 0.06\" pos=\"0 0.11 -2.38\" color=\"#{}\"/>", blend(&wall, "ffffff", 0.5)));
            }
            Place::Table => {
                put(format!("<mesh shape=\"plane\" size=\"60 1 60\" pos=\"0 -2.4 0\" color=\"#{}\"/>", if evening { blend(&dark, "000000", 0.3) } else { light.clone() }));
                put("<mesh shape=\"box\" size=\"34 0.26 9\" round=\"0.06\" pos=\"0 -0.13 2.3\" color=\"#9a6236\" surface=\"wood\" shine=\"0.35\"/>".into());
            }
            Place::Terrace => {
                put(format!("<mesh shape=\"box\" size=\"40 0.3 11\" pos=\"0 -0.15 0.6\" color=\"#{}\" surface=\"stone\"/>", if evening { "7d7a90" } else { "cfc6b8" }));
                put(format!("<mesh shape=\"box\" size=\"40 0.12 0.24\" round=\"0.03\" pos=\"0 0.86 -4.4\" color=\"#{}\" surface=\"stone\"/>", if evening { "8d8aa2" } else { "ddd5c8" }));
                put(format!("<repeat n=\"48\" as=\"i\"><mesh shape=\"lathe\" profile=\"0.09 0, 0.09 0.06, 0.05 0.12, 0.1 0.34, 0.05 0.62, 0.09 0.74, 0.09 0.82\" pos=\"{{-15.6 + i*0.65}} 0 -4.4\" color=\"#{}\"/></repeat>", if evening { "8d8aa2" } else { "ddd5c8" }));
            }
            Place::Hill => {
                let grass = self.hue("grass").unwrap_or("6fa85a".into());
                put(format!("<mesh shape=\"plane\" size=\"120 1 120\" pos=\"0 -0.05 0\" color=\"#{grass}\" surface=\"grass\"/>"));
                put(format!("<mesh shape=\"sphere\" size=\"{} {} {}\" pos=\"0 {} {}\" color=\"#{grass}\" surface=\"grass\" detail=\"96\"/>", num(HILL[0] * 2.0), num(HILL[1] * 2.0), num(HILL[2] * 2.0), num(HILL[3]), num(HILL[4])));
                put(format!("<mesh shape=\"sphere\" size=\"60 9 26\" pos=\"-24 -1.5 -34\" color=\"#{}\" surface=\"grass\"/>", blend(&grass, "8ec5e8", 0.25)));
                put(format!("<mesh shape=\"sphere\" size=\"64 11 26\" pos=\"26 -1.5 -40\" color=\"#{}\" surface=\"grass\"/>", blend(&grass, "8ec5e8", 0.35)));
            }
            Place::Forest => {
                let pine = self.hue("pine").or(self.hue("forest")).unwrap_or("2f7049".into());
                put(format!("<mesh shape=\"plane\" size=\"60 1 60\" color=\"#{}\" surface=\"grass\"/>", blend(&pine, "8a7a4a", 0.35)));
                for (i, [x, z, k]) in [[-3.7, -2.2, 0.72], [3.8, -2.4, 0.7], [-1.9, -4.4, 0.6], [1.6, -4.6, 0.56], [-5.6, -4.2, 1.15], [5.6, -4.6, 1.2], [-0.2, -6.2, 0.62], [-3.6, -6.6, 0.8], [3.4, -6.8, 0.78], [-6.8, -0.6, 1.2], [6.8, -1.0, 1.2], [-8.2, -6.4, 1.4], [8.2, -6.8, 1.4]].into_iter().enumerate() {
                    put(format!("<thing name=\"pine\" pos=\"{x} 0 {z}\" turn=\"0 {} {{0.8*sin(t*0.9 + {i})}}\" scale=\"{k}\" colors=\"#{} #{} #5b3d2a\"/>", i * 47 % 360, blend(&pine, "3f7d52", 0.35), blend(&pine, "5c9a62", 0.45)));
                }
            }
            Place::Street => {
                put(format!("<mesh shape=\"plane\" size=\"120 1 60\" color=\"#{}\" surface=\"stone\"/>", blend(&dark, "6a6a78", 0.55)));
                put("<mesh shape=\"box\" size=\"120 0.12 14\" pos=\"0 0.06 -11.6\" color=\"#c9c6d2\" surface=\"stone\"/>".into());
                put("<repeat n=\"24\" as=\"i\"><mesh shape=\"box\" size=\"1 0.01 0.12\" pos=\"{-24 + i*2} 0.006 -1\" color=\"#f4f2ff\"/></repeat>".into());
                let [main, _, third] = self.brand();
                for i in 0..13 {
                    let kind = ["shop", "tower", "house", "tower"][i % 4];
                    let tones = [format!("#{} #{main} #{third} #{dark}", blend(&main, "ffffff", 0.75)), format!("#{} #{} #{dark}", blend(&main, "ffffff", 0.55), blend(&main, "ffffff", 0.3)), format!("#{} #{main} #{dark} #ffffff", blend(&third, "ffffff", 0.45)), format!("#{} #{} #{dark}", blend(&third, "ffffff", 0.6), blend(&main, "ffffff", 0.5))];
                    put(format!("<thing name=\"{kind}\" pos=\"{} 0 -16\" scale=\"{}\" colors=\"{}\"/>", num(-24.0 + i as f64 * 3.4), [0.8, 0.34, 0.6, 0.38][i % 4], tones[i % 4]));
                }
            }
            Place::Beach => {
                let (sea, sand) = (self.hue("sea").unwrap_or("1c8fb0".into()), self.hue("sand").unwrap_or("f0d9a8".into()));
                put(format!("<mesh shape=\"plane\" size=\"70 1 40\" color=\"#{sand}\" surface=\"stone\"/>"));
                put(format!("<mesh id=\"sea\" shape=\"sea\" size=\"70 0.8 40\" length=\"5\" pos=\"0 0.05 -22.6\" color=\"#{sea}\" shore/>"));
            }
            Place::Board => {
                let tones = [self.hue("ivory").unwrap_or("ead9b5".into()), self.hue("walnut").unwrap_or("6e4a32".into())];
                let green = self.hue("green").unwrap_or(blend(&tones[1], "000000", 0.4));
                put(format!("<mesh shape=\"plane\" size=\"60 1 60\" color=\"#{green}\"/>"));
                put(format!("<thing name=\"chess-board\" colors=\"#{} #{} #{}\"/>", tones[0], blend(&tones[1], "8a5a3a", 0.25), blend(&tones[1], "000000", 0.25)));
                let taken: Vec<[f64; 2]> = self.cast.iter().map(|a| [a.at[0], a.at[2]]).collect();
                for (kind, x, z, black) in [("pawn", -2.5, 0.5, false), ("knight", -3.5, -0.5, false), ("rook", -3.5, 2.5, false), ("bishop", 2.5, -1.5, true), ("pawn", 1.5, -0.5, true), ("pawn", -1.5, -1.5, true), ("knight", 3.5, 0.5, true)] {
                    if taken.iter().all(|p| (p[0] - x).hypot(p[1] - z) > 0.6) {
                        put(format!("<thing name=\"chess-{kind}\" pos=\"{x} 0.3 {z}\" turn=\"0 {} 0\" colors=\"#{}\"/>", if black { 200 } else { 20 }, if black { "2e2622".to_string() } else { tones[0].clone() }));
                    }
                }
            }
        }
        out
    }

    fn drive(&mut self, i: usize, x: f64, z: f64, from: f64, to: f64, back: bool) {
        let (px, pz) = self.legs.last().map_or((self.start[0], self.start[1]), |l| (l.x, l.z));
        let mut head = if back { 0.0 } else { (x - px).atan2(z - pz).to_degrees() };
        let _ = i;
        let was = self.legs.last().map_or(head, |l| l.head);
        while head - was > 180.0 {
            head -= 360.0;
        }
        while head - was < -180.0 {
            head += 360.0;
        }
        self.legs.push(Leg { from, to, x, z, head });
    }

    fn act(&mut self, clause: &str, who: usize, a: f64, b: f64, chess: bool) -> Option<usize> {
        let all = words(clause);
        let has = |k: &[&str]| k.iter().any(|k| all.iter().any(|w| w == k));
        let says = |k: &[&str]| told(clause, k);
        let mut subject = None;
        let mut target = None;
        let mut alone = None;
        let verb = all.iter().position(|w| ["rolls", "slides", "drives", "rides", "drops", "drop", "hop", "hops", "swings", "swing", "opens", "rises", "tilts", "turns", "turn", "turning", "grows", "switches", "switch", "lifts", "falls", "fills", "stands", "catches", "stack", "leave", "open", "fold", "runs", "bends", "unfolds", "fly", "vanish", "wobbles", "stops", "slide", "roll", "comes", "point", "points"].contains(&w.as_str())).unwrap_or(all.len());
        for (n, w) in all.iter().enumerate() {
            let hit = if (count(&all, n).1 || w == "others") && !self.cast.is_empty() { known(&one(w), &all, n, chess).and_then(|k| self.cast.iter().position(|a| a.kind == k && a.extra)) } else { None }.or_else(|| self.find(w, n, &all, chess));
            let hit = match (hit, place_in_row(&all, n)) {
                (Some(h), Some(k)) => {
                    let kind = &self.cast[h].kind;
                    let nth = self.cast.iter().enumerate().filter(|a| a.1.kind == *kind).nth(k).map(|a| a.0);
                    alone = nth.or(alone);
                    if nth.is_none() {
                        self.absent.push(clause.trim().to_string());
                    }
                    nth.or(Some(h))
                }
                (Some(h), None) if all[n.saturating_sub(4)..n].iter().any(|w| w == "another") => {
                    let kind = &self.cast[h].kind;
                    let free = self.cast.iter().position(|a| a.kind == *kind && a.extra && a.fall.is_none() && a.go.iter().all(Vec::is_empty)).unwrap_or(h);
                    alone = Some(free);
                    alone
                }
                (h, _) => h,
            };
            match hit {
                Some(h) if n < verb => subject = subject.or(Some(h)),
                Some(h) => target = target.or(Some(h)),
                None => {}
            }
        }
        let i = subject.unwrap_or(who);
        let kind = self.cast[i].kind.clone();
        let robot = kind == "robot-vacuum";
        let long = LONG.contains(&kind.as_str());
        let end = a + (b - a).clamp(0.6, 1.5);
        let row = self.row(i);
        let joint = |s: &Stage, k: &[&str]| s.cast[i].joints.iter().any(|j| k.contains(&j.0.as_str()));
        if robot && has(&["drives", "rolls", "turns", "moves", "glides", "vanish"]) {
            let tall = self.ask.size.1 > self.ask.size.0 * 1.2;
            let k = if tall { 0.75 } else { 1.0 };
            if says(&["dock", "base", "charger"]) {
                let d = self.cast.iter().find(|c| c.kind == "robot-dock").map_or([1.0, 0.0, -1.7], |c| c.at);
                let mid = a + (b - a) * 0.5;
                self.drive(i, d[0], d[2] + 1.35, a, mid, false);
                self.drive(i, d[0], d[2] + 0.28, mid, b, true);
            } else if let Some(p) = self.cast.iter().find(|c| c.kind == "chair" && says(&["chair", "armchair"])).map(|c| c.at) {
                self.drive(i, p[0], p[2] + 1.15, a, a + (b - a) * 0.45, false);
                self.drive(i, p[0], p[2] - 0.95, a + (b - a) * 0.45, b, false);
                self.did.push(format!("chair {}", num(a + (b - a) * 0.3)));
            } else if says(&["wall"]) {
                let p = self.legs.last().map_or(0.0, |l| l.x);
                self.drive(i, p + 0.4, -1.75, a, b, false);
            } else if !has(&["vanish"]) {
                self.start = [-1.5 * k, 2.35];
                self.drive(i, -0.2, 2.8, a, a + (b - a) * 0.36, false);
                self.drive(i, 0.95 * k, 2.3, a + (b - a) * 0.36, a + (b - a) * 0.68, false);
                self.drive(i, 0.75 * k, 1.9, a + (b - a) * 0.68, b, false);
            }
            self.did.push("drives its path".into());
            return Some(i);
        }
        if says(&["switches on", "switch on", "lights up", "catches light", "turns on", "glow", "is lit", "come on"]) {
            if !self.cast.iter().any(|c| c.joints.iter().any(|j| ["light", "power", "fire", "lit"].contains(&j.0.as_str()))) && says(&["window", "light"]) {
                let shop = self.cast.iter().position(|c| c.kind == "shop")?;
                self.beat("light_on", a.max(0.9), a.max(0.9) + 0.45);
                return Some(shop);
            }
            let i = if joint(self, &["light", "power", "fire", "lit", "flame"]) { i } else { self.cast.iter().position(|c| c.joints.iter().any(|j| ["light", "power", "fire", "lit"].contains(&j.0.as_str())))? };
            let row = self.row(i);
            let gap = if row.len() > 1 { (b - a) / row.len() as f64 } else { 0.0 };
            for (n, r) in row.iter().enumerate() {
                let from = a + gap * n as f64;
                let on = self.beat("light_on", from.max(0.9), from.max(0.9) + 0.45);
                self.joint(*r, &["light", "power", "fire", "lit", "flame"], on);
            }
            if self.cast[i].kind == "campfire" {
                let p = self.cast[i].at;
                self.props += &format!("    <particles avoid=\"words\" pos=\"{} 0.5 {}\" rate=\"14\" life=\"1.5\" speed=\"0.1 1.5 0\" spread=\"0.35\" size=\"0.035\" grow=\"0.3\" color=\"#ffb04a\" glow from=\"{}s\"/>\n", num(p[0]), num(p[2]), num(a.max(0.9) + 0.3));
            }
            return Some(i);
        }
        if let Some((can, plant)) = self.waters() {
            if has(&["pours", "pour", "waters"]) {
                self.water(can, plant, a, b);
                return Some(can);
            }
            if has(&["grows", "grow"]) {
                return Some(plant);
            }
        }
        if has(&["pours", "pour"]) {
            let from = Some(i).filter(|i| self.cast[*i].kind == "kettle").or_else(|| self.cast.iter().position(|a| a.kind == "kettle"));
            let into = self.cast.iter().position(|a| a.kind == "cup");
            if let Some((from, into)) = from.zip(into) {
                self.pour(from, into, a, b);
                return Some(from);
            }
        }
        if says(&["steam"]) && !self.fills() && !self.props.contains("<steam ") {
            self.props += &format!("    <steam on=\"#{}\" from=\"{}s\"/>\n", self.cast[i].id, num(a - 1.5));
        }
        let parts: [(&[&str], &[&str], &str); 14] = [(&["handle"], &["handle"], "handle_up"), (&["slice"], &["slice"], "slice_out"), (&["lid", "flaps", "cover"], &["lid", "open"], "open_up"), (&["door"], &["door"], "door_open"), (&["tape"], &["tape"], "tape_on"), (&["soil", "fills"], &["soil", "fill"], "fill_up"), (&["stem", "leaves", "grows"], &["grow", "flowers"], "grow_up"), (&["blades"], &["spin"], ""), (&["tube", "barrel"], &["tilt"], "tilt_up"), (&["headlight"], &["light"], "light_on"), (&["wobbles"], &[], ""), (&["unfolds"], &["arm"], "unfold"), (&["opens", "rises", "unfolds"], &["open"], "open_up"), (&["opens"], &["lid"], "open_up")];
        for (said, on, name) in parts {
            if !says(said) || said.contains(&"unfolds") && !says(&["unfold"]) {
                continue;
            }
            let Some(i) = [Some(i), target, Some(self.hero)].into_iter().flatten().chain(0..self.cast.len()).find(|k| (name != "open_up" || !on.contains(&"lid") || on.len() > 1 || *k == i) && self.cast[*k].joints.iter().any(|j| on.contains(&j.0.as_str()))) else { continue };
            if name == "handle_up" {
                self.did.push("handle".into());
            }
            if name.is_empty() {
                for (n, r) in self.row(i).into_iter().enumerate() {
                    self.joint(r, on, format!("{} - {}*t", 40 * n + 10, 74 + 13 * n));
                }
                return Some(i);
            }
            if name == "unfold" {
                let go = self.beat(name, a, b.max(a + 1.4));
                for (j, from, to) in [("arm", -14.0, 25.0), ("elbow", 125.0, 100.0), ("head", -10.0, 22.0)] {
                    self.joint(i, &[j], format!("{from} + {}*{go}", to - from));
                }
                self.joint(i, &["power"], "0".into());
                return Some(i);
            }
            if name == "tilt_up" {
                let go = self.beat(name, a, end + 0.3);
                let (p, k) = (self.cast[i].at, self.cast[i].k);
                let q = self.cast.iter().find(|c| c.kind == "planet").map_or([p[0] + 3.0, p[1] + 4.2, p[2] - 1.0], |c| c.at);
                let (x, y, z) = (q[0] - p[0], q[1] - p[1] - 1.56 * k, q[2] - p[2]);
                let (tilt, pan) = (y.atan2(x.hypot(z)).to_degrees(), (-z).atan2(x).to_degrees());
                self.joint(i, &["tilt"], format!("6 + {}*{go}", num(tilt - 6.0)));
                self.joint(i, &["pan"], format!("{} + 52*{go}", num(pan - 52.0)));
                return Some(i);
            }
            let shut = says(&["shut", "close", "closes"]);
            let row = self.row(i);
            for (n, r) in row.iter().enumerate() {
                let from = a + n as f64 * 0.25;
                let to = if name == "grow_up" { b.max(end) } else { end.min(from + 1.1) } + n as f64 * 0.25;
                let go = self.beat(if shut { "shut" } else { name }, from, to);
                let was = self.cast[*r].joints.iter().find(|j| on.contains(&j.0.as_str())).map_or("0".into(), |j| j.1.clone());
                let v = if shut { if was.contains(|c: char| c.is_alphabetic()) { format!("({was})*(1 - {go})") } else { format!("1 - {go}") } } else { go };
                self.joint(*r, on, v);
            }
            return Some(i);
        }
        if says(&["vanish", "flicker", "throwing"]) {
            return Some(i);
        }
        let cast = |s: &Stage, k: usize| s.cast[k].at;
        if let Some(t) = target.filter(|t| *t != i && has(&["into", "onto"]) && has(&["slides", "rolls", "glides", "moves"])) {
            let (p, q) = (cast(self, i), cast(self, t));
            let go = self.beat("fit_in", a, a + 1.3);
            self.cast[i].go[0].push(format!("{}*{go}", num(q[0] - p[0])));
            self.cast[i].go[2].push(format!("{}*{go}", num(q[2] - p[2] + 0.12)));
            if self.did.iter().any(|d| d == "handle") {
                let was = self.cast[i].joints.iter().find(|j| j.0 == "handle").map(|j| j.1.clone()).unwrap_or_default();
                let down = self.beat("handle_down", (a - 0.35).max(0.1), a + 0.15);
                self.joint(i, &["handle"], format!("{was} - {down}"));
            }
            self.did.push(format!("in {} {}", num(q[0] - p[0]), num(q[2] - p[2] + 0.12)));
            return Some(i);
        }
        if says(&["rolls out", "slides out", "comes out", "drives out", "moves out"]) {
            if let Some(d) = self.did.iter().rev().find_map(|d| d.strip_prefix("in ").map(str::to_string)) {
                let v: Vec<f64> = d.split(' ').filter_map(|v| v.parse().ok()).collect();
                let go = self.beat("roll_out", a, a + 1.4);
                self.cast[i].go[0].push(format!("{}*{go}", num(-v[0])));
                self.cast[i].go[2].push(format!("{}*{go}", num(-v[1] + 0.5)));
            }
            return Some(i);
        }
        let round = ["basketball", "football", "beach-ball", "balloon", "dice", "apple"].contains(&kind.as_str());
        let over = says(&["falls over", "fall over", "falls asleep", "falls quiet"]);
        if has(&["drops", "drop", "lands", "land", "hop", "hops", "stack", "stacks", "tumbles"]) || has(&["falls", "fall"]) && !over && !lit(&all) || round && has(&["bounces", "bounce"]) {
            let list: Vec<usize> = if has(&["hop", "hops"]) { (0..self.cast.len()).filter(|k| *k != self.hero && self.cast[*k].said == self.cast[i].said && !self.cast[*k].extra).collect() } else if alone == Some(i) { vec![i] } else { row.clone() };
            let into = has(&["hop", "hops"]) || says(&["into it", "into the"]);
            let gap = if list.len() > 1 { ((b - a) / list.len() as f64).min(0.6) } else { 0.0 };
            let shut = (list.len() > 1 || !list.contains(&self.hero)) && !words(self.ask.seen).iter().any(|w| w.starts_with("open"));
            for (n, k) in list.into_iter().enumerate() {
                let from = (a + gap * n as f64).max(0.0);
                if into {
                    let (p, q) = (cast(self, k), cast(self, self.hero));
                    let id = self.cast[k].id.clone();
                    let go = self.beat(&format!("hop_{id}"), if from == 0.0 { 0.06 } else { from }, from + 0.75);
                    self.cast[k].go[0].push(format!("{}*{go}", num(q[0] - p[0])));
                    self.cast[k].go[2].push(format!("{}*{go}", num(q[2] - p[2])));
                    self.cast[k].go[1].push(format!("4*{go}*(1 - {go})"));
                    self.cast[k].grow = Some(format!("{} - {}*{go}", num(self.cast[k].k), num(self.cast[k].k * 0.55)));
                    let turn = self.cast[k].size[1] > 1.2;
                    self.cast[k].go[5].push(format!("{}*{go}", if turn { 50 } else { 20 }));
                    self.cast[k].from = Some(-(from + 0.8));
                } else {
                    if self.cast[k].fall.is_some() || self.cast[k].raw.as_ref().is_some_and(|r| r.contains(" lands=\"")) {
                        continue;
                    }
                    let took = if from < 0.05 && k == self.hero { 0.4 } else { 0.8 };
                    self.cast[k].fall = Some(("lands", from + took, None));
                    if shut && self.cast[k].kind == "cardboard-box" {
                        self.cast[k].joints.iter_mut().for_each(|j| j.1 = if j.0 == "tape" || j.0 == "strip" && n == 1 { "1".into() } else { "0".into() });
                    }
                    self.fell.push((k, from, from + took));
                    self.plot.deeds.push((format!("#{}", self.cast[k].id), clause.trim().to_string()));
                }
            }
            return Some(i);
        }
        if says(&["lifts out", "lift out", "lifts", "floats up"]) {
            let go = self.beat("lift", a, end);
            let down = self.beat("set_down", self.ask.main - 2.2, self.ask.main - 1.1);
            self.cast[i].go[1].push(format!("1.27*{go}*(1 - {down})"));
            self.cast[i].go[3].push(format!("34*{go}*(1 - {down})"));
            if has(&["turns", "turning", "spins"]) {
                let pace = num(self.pace(20.0, 14.0));
                self.cast[i].go[4].push(format!("20*{go} + {pace}*t"));
            }
            self.did.push(format!("lifted {down}"));
            return Some(i);
        }
        if says(&["falls over", "fall over", "tips over", "tip over", "topples", "wobbles and falls"]) {
            let from = (a + 0.4).max(0.2);
            if self.cast[i].fall.is_none() {
                self.cast[i].fall = Some(("tips", from, None));
                self.fell.push((i, from, from + 1.1));
            }
            return Some(i);
        }
        if says(&["stands itself upright", "stands upright"]) && !has(&["rolls", "slides", "rides", "glides", "travels"]) {
            return Some(i);
        }
        if has(&["rolls", "slides", "rides", "drives", "comes", "slide", "roll", "glides", "travels"]) && !(self.cast[i].kind == "surfboard" && says(&["waves roll", "waves come"]) && !has(&["rides", "glides", "slides"])) {
            let kind = self.cast[i].kind.clone();
            if self.place == Place::Street && long {
                let stop = self.ask.main - 0.4;
                self.lets.push(("ride".into(), format!("{}*(1 - (1 - line(t, 0, {}))^1.7)", num(stop * 2.1), num(stop))));
                self.cast[i].go[0].push(format!("{} + ride", num(-stop * 2.1)));
                let roll = self.roll(i);
                self.joint(i, &["wheel"], format!("{}*ride", num(roll)));
                self.did.push("rides".into());
                return Some(i);
            }
            if kind == "surfboard" {
                if self.lets.iter().any(|l| l.0 == "ride_in") {
                    return Some(i);
                }
                let shore = b.max(a + 1.8).min(a + 3.0);
                let go = self.beat("ride_in", a, shore);
                let up = self.beat("stand_up", shore - 0.1, shore + 0.8);
                self.cast[i].go[2].push(format!("-12*(1 - {go})"));
                self.cast[i].go[1].push(format!("(0.24 + 0.05*sin(t*3))*(1 - {go}) + 0.02*(1 - {up})"));
                self.cast[i].go[3].push(format!("(4*(1 - {go}) - 90)*(1 - {up})"));
                self.cast[i].go[4].push(format!("180*(1 - {up})"));
                return Some(i);
            }
            let across = target.is_some_and(|t| t != i) && has(&["across", "stops"]);
            for (n, r) in row.iter().enumerate() {
                let from = a + n as f64 * 0.3;
                let go = self.beat(if across { "slide_across" } else { "come_in" }, from, (from + 1.4).min(b.max(from + 1.0)));
                let x = self.cast[*r].at[0];
                let side = if x > 0.2 || across && x > 0.0 { 1.0 } else { -1.0 };
                let far = if row.len() == 1 && *r == self.hero { 2.6 } else if across { 3.0 } else { 2.8 };
                self.cast[*r].go[0].push(format!("{}*(1 - {go})", num(side * far)));
                let roll = self.roll(*r);
                self.joint(*r, &["wheel"], format!("{}*{go}", num(-side * far * roll)));
            }
            return Some(i);
        }
        if says(&["grows", "grow"]) {
            let go = self.beat("grow", a, b.max(end));
            self.cast[i].grow = Some(format!("{} + {}*{go}", num(self.cast[i].k), num(self.cast[i].k * 0.18)));
            return Some(i);
        }
        if has(&["bends"]) && joint(self, &["elbow"]) {
            let go = self.beat("bend", a, end);
            for (j, d) in [("elbow", -22.0), ("arm", 12.0)] {
                let was = self.cast[i].joints.iter().find(|x| x.0 == j).map(|x| x.1.clone()).unwrap_or("25".into());
                self.joint(i, &[j], format!("{was} + {d}*{go}"));
            }
            return Some(i);
        }
        if has(&["turns", "turning", "turn", "spins", "rotates"]) && self.cast[i].kind != "telescope" && self.cast[i].kind != "planet" && !self.did.iter().any(|d| d == "rides") {
            let whole = kind == "coin" || kind == "gear";
            if !self.joint(i, &["spin"], format!("{}*t", if whole { 60 } else { 16 })) {
                let pace = num(if whole { 60.0 } else { self.pace(90.0, 16.0) });
                self.cast[i].go[4].push(format!("{} + {pace}*t", if whole { -20 } else { -50 }));
            }
            return Some(i);
        }
        subject
    }

    fn path(&mut self, i: usize) {
        if self.legs.is_empty() {
            return;
        }
        let slack = 0.12;
        let first = self.legs[0].head;
        let (mut x, mut z, mut r) = (String::new(), String::new(), String::new());
        let (mut px, mut pz, mut head) = (self.start[0], self.start[1], first);
        for (n, l) in self.legs.iter().enumerate() {
            let a = if n == 0 { -0.4 } else { l.from - slack };
            let name = format!("leg{}", n + 1);
            self.lets.push((name.clone(), format!("ramp(t, {}, {})", num(a), num(l.to + slack))));
            x += &format!(" + {}*{name}", num(l.x - px));
            z += &format!(" + {}*{name}", num(l.z - pz));
            if n > 0 && (l.head - head).abs() > 1.0 {
                r += &format!(" + {}*ramp(t, {}, {})", num(l.head - head), num(l.from - 0.28), num(l.from + 0.24));
            }
            (px, pz, head) = (l.x, l.z, l.head);
        }
        self.cast[i].at = [self.start[0], 0.0, self.start[1]];
        self.cast[i].face = first;
        self.cast[i].go[0].push(x.trim_start_matches(" + ").into());
        self.cast[i].go[2].push(z.trim_start_matches(" + ").into());
        self.cast[i].go[4].push(r.trim_start_matches(" + ").into());
        self.joint(i, &["brush"], "720*t".into());
        let place = |t: f64| {
            let (mut p, mut last) = (self.start, self.start);
            for (n, l) in self.legs.iter().enumerate() {
                let k = soft(t, if n == 0 { -0.4 } else { l.from - slack }, l.to + slack);
                p = [p[0] + (l.x - last[0]) * k, p[1] + (l.z - last[1]) * k];
                last = [l.x, l.z];
            }
            p
        };
        let k = self.cast[i].k;
        if let Some(c) = self.cast.iter().position(|a| a.kind == "crumbs") {
            let mut s = String::new();
            for n in 0..46 {
                let t = 0.5 + 2.6 * n as f64 / 46.0;
                let p = place(t.min(self.legs.last().map_or(3.0, |l| l.to)));
                let (dx, dz) = ((scatter(n, 1) - 0.5) * 0.66, (scatter(n, 2) - 0.5) * 0.66);
                let q = [p[0] + dx, p[1] + dz];
                let gone = (0..200).map(|i| i as f64 * 0.03).find(|t| { let p = place(*t); (p[0] - q[0]).hypot(p[1] - q[1]) < 0.36 * k });
                let size = 0.05 + 0.055 * scatter(n, 3);
                let Some(gone) = gone.filter(|g| *g > 0.15) else { continue };
                s += &format!("<mesh shape=\"sphere\" detail=\"8\" flat size=\"{} {} {}\" pos=\"{} {} {}\" turn=\"0 {} 0\" color=\"#{}\" scale=\"{{1 - line(t, {}, {})}}\"/>", num(size * 1.3), num(size * 0.8), num(size), num(q[0]), num(size * 0.35), num(q[1]), (scatter(n, 4) * 360.0) as i32, ["c98a48", "a8642c", "e0ab62"][n % 3], num(gone), num(gone + 0.1));
            }
            self.cast[c].raw = Some(s);
        }
    }

    fn mark(&self) -> Mark {
        Mark { lets: self.lets.len(), props: self.props.len(), cast: self.cast.iter().map(|a| (a.go.each_ref().map(Vec::len), a.grow.clone(), a.joints.clone(), a.from)).collect() }
    }

    fn link(&mut self, was: &Mark, i: usize, caused: bool) {
        let mut spans: Vec<(f64, f64)> = self.lets[was.lets..].iter().flat_map(|l| crate::plot::times(&l.1)).collect();
        for (a, m) in self.cast.iter().zip(&was.cast) {
            (0..6).for_each(|k| spans.extend(a.go[k][m.0[k]..].iter().flat_map(|g| crate::plot::times(g))));
        }
        let moves = self.cast.get(i).zip(was.cast.get(i)).is_some_and(|(a, m)| (0..6).any(|k| a.go[k].len() > m.0[k]) || a.grow != m.1 || a.joints.iter().any(|j| !["light", "power", "fire", "lit", "flame", "spin", "wheel"].contains(&j.0.as_str()) && !m.2.contains(j)));
        let tail = self.props[was.props..].to_string();
        let time = |k: &str| tail.split_once(k).and_then(|x| x.1.split_once("s\"")).and_then(|x| x.0.parse::<f64>().ok());
        if let (true, Some(from), Some(to)) = (tail.contains("<particles"), time(" from=\""), time(" to=\"")) {
            if let Some(c) = self.acts.iter().rev().find(|c| c.moves && (caused || c.end <= from + 0.01)) {
                let words = format!("#{} {}", c.id, c.event);
                let wait = if caused { 0.0 } else { from - c.end };
                let say = |d: f64| if d < 0.005 { words.clone() } else { format!("{words} + {}s", crate::plot::num(d)) };
                let new = tail.replacen("<particles", "<particles id=\"steam\"", 1).replace(&format!(" from=\"{}s\"", num(from)), &format!(" from=\"{}\"", say(wait))).replace(&format!(" to=\"{}s\"", num(to)), &format!(" to=\"{}\"", say(wait + to - from)));
                self.plot.causes.push((say(wait), format!("{}s", num(from))));
                self.plot.causes.push((say(wait + to - from), format!("{}s", num(to))));
                self.plot.links.push((words, "#steam".into()));
                self.props.truncate(was.props);
                self.props += &new;
            }
        }
        let new = std::mem::take(&mut self.fell);
        spans.extend(new.iter().map(|f| (f.1, f.2)));
        let Some((from, to)) = spans.into_iter().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { return };
        let moves = moves || !new.is_empty();
        let fell = new.iter().find(|f| self.cast[f.0].fall.as_ref().is_some_and(|x| x.0 == "lands")).map(|f| f.2);
        let id = self.cast[i].id.clone();
        let mut late = 0.0;
        if let Some(c) = self.acts.iter().rev().find(|c| c.who != i && c.moves && (caused || c.end <= from + 0.01)) {
            let name = format!("{}_{}", c.id.replace(|x: char| !x.is_ascii_alphanumeric(), "_").to_lowercase(), c.event);
            let words = format!("#{} {}", c.id, c.event);
            let base = if caused { from } else { c.end };
            late = if caused { c.end - from } else { 0.0 };
            self.lets[was.lets..].iter_mut().for_each(|l| l.1 = crate::plot::shift(&l.1, base, &name));
            for (k, ..) in &new {
                if let Some(f) = &mut self.cast[*k].fall {
                    let d = f.1 - base;
                    let text = if d.abs() < 0.005 { words.clone() } else { format!("{words} {} {}s", if d > 0.0 { "+" } else { "-" }, crate::plot::num(d.abs())) };
                    self.plot.causes.push((text.clone(), format!("{}s", crate::plot::num(f.1 + late))));
                    f.2 = Some(text);
                }
            }
            for (k, a) in self.cast.iter_mut().enumerate() {
                let Some(m) = was.cast.get(k) else { continue };
                for n in 0..6 {
                    a.go[n][m.0[n]..].iter_mut().for_each(|g| *g = crate::plot::shift(g, base, &name));
                }
                if let Some(v) = a.from.filter(|_| a.from != m.3) {
                    let d = v.abs() - base;
                    let text = if d.abs() < 0.005 { words.clone() } else { format!("{words} {} {}s", if d > 0.0 { "+" } else { "-" }, crate::plot::num(d.abs())) };
                    self.plot.causes.push((text.clone(), format!("{}s", crate::plot::num(v.abs() + late))));
                    self.starts.push((k, text));
                }
            }
            if !self.lets.iter().any(|l| l.0 == name) {
                let first = self.lets.iter().take_while(|l| l.1.starts_with('#')).count();
                self.lets.insert(first, (name.clone(), words.clone()));
                self.plot.causes.push((words.clone(), crate::plot::num(c.end)));
            }
            if moves {
                self.plot.links.push((words, format!("#{id}")));
            }
        }
        if moves {
            if fell.is_some() {
                self.plot.falls.push((format!("#{id}"), String::new()));
            } else {
                self.plot.moved.push(format!("#{id}"));
            }
        }
        self.acts.push(Done { who: i, id, moves, event: if fell.is_some() { "lands" } else { "ends" }, end: fell.unwrap_or(to) + late });
    }

    fn write(&self) -> String {
        let mut out = String::new();
        if !self.lets.is_empty() {
            let mut line = String::from("    <let");
            for (k, v) in &self.lets {
                line += &format!(" {k}=\"{v}\"");
            }
            out += &(line + "/>\n");
        }
        let arc = self.arc();
        for (n, a) in self.cast.iter().enumerate() {
            if a.raw.is_none() && a.colors.is_empty() {
                continue;
            }
            let sum = |base: f64, v: &[String]| {
                let v: Vec<&String> = v.iter().filter(|x| !x.is_empty()).collect();
                if v.is_empty() { num(base) } else { format!("{{{}{}}}", if base.abs() > 0.004 { format!("{} + ", num(base)) } else { String::new() }, v.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" + ")).replace("+ -", "- ") }
            };
            let both = a.fall.is_some() && (a.go.iter().any(|g| !g.is_empty()) || a.grow.is_some());
            let fall = a.fall.as_ref().map_or(String::new(), |f| format!(" {}=\"{}{}", f.0, f.2.clone().unwrap_or(format!("{}s", num(f.1))), if arc == Some(n) { " 3.9\" push=\"-5 0 0\"" } else { "\"" }));
            if both {
                out += &format!("    <group id=\"{}\" pos=\"{} {} {}\"{fall}>\n", a.id, num(a.at[0]), num(a.at[1]), num(a.at[2]));
            }
            let at = if both { [0.0; 3] } else { a.at };
            let pos = format!("{} {} {}", sum(at[0], &a.go[0]), sum(at[1], &a.go[1]), sum(at[2], &a.go[2]));
            let turn = format!("{} {} {}", sum(0.0, &a.go[3]), sum(a.face, &a.go[4]), sum(0.0, &a.go[5]));
            let mut attrs = if both { format!(" id=\"{}-own\" pos=\"{pos}\"", a.id) } else { format!(" id=\"{}\" pos=\"{pos}\"{fall}", a.id) };
            if turn != "0 0 0" {
                attrs += &format!(" turn=\"{turn}\"");
            }
            if let Some(g) = &a.grow {
                attrs += &format!(" scale=\"{{{g}}}\"");
            } else if (a.k - 1.0).abs() > 0.001 {
                attrs += &format!(" scale=\"{}\"", num(a.k));
            }
            let caused = self.starts.iter().find(|x| std::ptr::eq(&self.cast[x.0], a)).map(|x| x.1.as_str());
            match a.from {
                Some(v) if caused.is_some() => attrs += &format!(" {}=\"{}\"", if v > 0.0 { "from" } else { "to" }, caused.unwrap_or("")),
                Some(v) if v > 0.0 => attrs += &format!(" from=\"{}s\"", num(v)),
                Some(v) if v < 0.0 => attrs += &format!(" to=\"{}s\"", num(-v)),
                _ => {}
            }
            let live = |v: &str| if v.contains(|c: char| c.is_alphabetic()) { format!("{{{v}}}") } else { v.to_string() };
            match &a.raw {
                Some(raw) => {
                    let mut raw = raw.clone();
                    for (j, v) in &a.joints {
                        raw = raw.replace(&format!("@{j}"), &format!("({v})"));
                    }
                    out += &format!("    <group{attrs}>{}</group>\n", raw.trim());
                }
                None => {
                    let plain = crate::things::solids().into_iter().find(|s| s.name == a.kind);
                    let joints: String = a.joints.iter().filter(|(j, v)| plain.as_ref().is_none_or(|s| s.joints.iter().all(|d| d.0 != j || d.1 != v))).map(|(j, v)| format!(" {j}=\"{}\"", live(v))).collect();
                    out += &format!("    <thing name=\"{}\"{attrs} colors=\"{}\"{joints}/>\n", a.kind, a.colors.iter().map(|c| format!("#{c}")).collect::<Vec<_>>().join(" "));
                    out += &lit::pool(a, &attrs);
                    if let Some((i, lamp)) = self.edge.filter(|e| std::ptr::eq(&self.cast[e.0], a)) {
                        out += &lit::edge(&self.cast[i], &pos, lamp);
                    }
                }
            }
            if both {
                out += "    </group>\n";
            }
        }
        out + &self.props
    }
}

const HILL: [f64; 5] = [26.0, 7.0, 15.0, -5.4, -7.0];

fn hill(x: f64, z: f64) -> f64 {
    let k = 1.0 - (x / HILL[0]).powi(2) - ((z - HILL[4]) / HILL[2]).powi(2);
    if k <= 0.0 { 0.0 } else { (HILL[3] + HILL[1] * k.sqrt()).max(0.0) }
}

struct View {
    at: f64,
    on: String,
    course: &'static str,
    angle: f64,
    height: f64,
    by: f64,
    over: Option<f64>,
    time: f64,
    fill: f64,
}

const SET_DOWN: [&str; 16] = ["put down", "puts down", "set down", "sets down", "is put on", "is placed on", "lands", "drops onto", "falls onto", "jumps", "leaps", "floats", "weightless", "light on your feet", "light as", "lightweight"];

thread_local! {
    static OPENED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn opened() -> bool {
    OPENED.get()
}

fn course(s: &str) -> Option<(&'static str, f64)> {
    let has = |k: &[&str]| told(s, k);
    Some(if has(&["above to", "comes down", "lowers", "sinks"]) {
        ("lower", 8.0)
    } else if has(&["circle", "swings around", "orbit", "goes around", "moves around", "turns around"]) {
        ("orbit", 11.0)
    } else if has(&["look down"]) {
        ("rise", 38.0)
    } else if has(&["pulls back", "opens up", "zooms out"]) {
        ("reveal", 14.0)
    } else if has(&["tracks", "follows it", "follows the", "along with", "beside it"]) {
        ("follow", 10.0)
    } else if has(&["rises", "climbs", "goes up", "lifts"]) {
        ("rise", 16.0)
    } else if has(&["over the", "flies"]) {
        ("fly-over", 16.0)
    } else {
        ("approach", if has(&["low"]) { 4.0 } else { 10.0 })
    })
}

pub fn build(ask: &Ask) -> Made {
    let text = ask.seen.trim_start_matches(['-', ' ']).split_once(":**").map_or(ask.seen, |b| b.1).trim();
    let sentences: Vec<String> = text.split(". ").map(|s| s.trim().trim_end_matches('.').to_string()).filter(|s| s.len() > 3).collect();
    let low = text.to_lowercase();
    let all = words(&low);
    let sees = |k: &[&str]| k.iter().any(|k| all.iter().any(|w| w == k || one(w) == *k));
    let chess = sees(&["chess", "queen", "bishop", "rook", "pawn"]);
    let place = if chess { Place::Board } else if sees(&["beach", "sea", "shore"]) { Place::Beach } else if sees(&["street", "road", "traffic"]) { Place::Street } else if sees(&["forest", "clearing", "pine", "woods", "campsite"]) { Place::Forest } else if sees(&["hill", "valley", "field", "meadow"]) { Place::Hill } else if sees(&["terrace", "balcony", "roof", "rooftop"]) { Place::Terrace } else if sees(&["room", "living-room", "kitchen", "wall", "bedroom", "hallway"]) && !sees(&["desk"]) { Place::Room } else if ["on a table", "on a wooden table", "on the table", "on a desk", "on the desk", "on a counter", "on a wooden board", "onto a table", "onto a wooden table", "onto the table", "onto a desk", "onto the desk", "onto a counter"].iter().any(|k| low.contains(k)) { Place::Table } else { Place::Plain };
    let bare = told(&low, &["plain", "white background", "empty background", "nothing else", "no background", "bare floor"]);
    let found = crate::sets::seen(ask.seen).map(|p| p.name).filter(|n| *n != "lake" || sees(&["lake"])).filter(|n| *n != "forest" || place == Place::Forest).or(crate::meant::place()).map(|n| if n == "desk" && sees(&["workbench", "workshop"]) { "workshop" } else { n });
    let afloat = crate::meant::afloat();
    let place = match found {
        _ if afloat => Place::Beach,
        _ if chess || bare => place,
        Some("kitchen" | "cafe-table" | "desk" | "workshop") => Place::Table,
        Some("living-room") => Place::Room,
        Some("meadow" | "lake") => Place::Hill,
        Some("forest") => Place::Forest,
        Some("street") => Place::Street,
        Some("beach") => Place::Beach,
        Some("terrace") => Place::Terrace,
        _ => place,
    };
    let own = afloat || place == Place::Street && sees(&["ride", "roll", "drive", "pass", "brake", "car"]) || place == Place::Beach && (sees(&["ride", "sail", "glide", "surf"]) || sees(&["wave"]) && !low.contains(" stands ")) || place == Place::Table && found.is_none();
    let ready = (!bare && !chess && !own).then(|| found.unwrap_or(match place {
        Place::Room => "living-room",
        Place::Terrace => "terrace",
        Place::Hill => "meadow",
        Place::Forest => "forest",
        Place::Street => "street",
        Place::Beach => "beach",
        _ => "stage",
    })).map(|n| (n, if n == "cafe-table" { 1.7 } else if n == "stage" && (sees(&["roll", "slide", "hop", "drive", "stool", "floor"])) { 3.0 } else { 1.0 }));
    let hour = if told(&low, &["day to evening", "day to night", "evening falls", "gets dark", "sun sets"]) {
        Hour::Turning
    } else if sees(&["night", "star", "midnight"]) && (!ask.fresh || place == Place::Terrace) {
        Hour::Night
    } else if sees(&["dusk", "evening", "twilight"]) {
        Hour::Dusk
    } else if sees(&["dim", "dark"]) || place == Place::Board && !ask.fresh || ask.light == "studio" || ask.light == "night" {
        Hour::Dim
    } else {
        Hour::Bright
    };
    let mut s = Stage { ready, ask, cast: vec![], lets: vec![], props: String::new(), moods: String::new(), place, hour, hero: 0, legs: vec![], start: [0.0; 2], did: vec![], dusk: None, acts: vec![], plot: Default::default(), starts: vec![], fell: vec![], edge: None, absent: vec![], on: vec![] };
    s.cast_all(&sentences, chess);
    if sees(&["stem", "leaf"]) && sees(&["grow"]) {
        if let Some(i) = s.cast.iter().position(|a| a.kind == "pot" && !a.extra) {
            let said = s.cast[i].said;
            s.cast.remove(i);
            s.cast.retain(|a| a.kind != "plant");
            let i = s.add("plant", said, false, "");
            s.cast[i].joints.iter_mut().for_each(|j| j.1 = "0".into());
        }
    }
    if let Some((raw, _)) = ask.raw.as_ref().filter(|r| !r.1.starts_with("a rounded block") || s.cast.is_empty()) {
        let mut hero = Actor { id: "hero".into(), kind: "hero".into(), raw: Some(raw.clone()), colors: vec![], size: [1.6, 1.8, 1.4], at: [0.0; 3], face: 0.0, k: 1.0, go: Default::default(), grow: None, joints: vec![], from: None, fall: None, said: 0, extra: false, near: String::new() };
        if let Some((id, size)) = crate::meant::stands() {
            (hero.id, hero.size) = (id, size);
        }
        if raw.contains(" lands=\"") {
            hero.face = -16.0;
        } else {
            hero.go[4].push("-16 + 5*t".into());
        }
        s.cast.insert(0, hero);
    } else {
        let head = words(ask.head);
        let told = head.iter().enumerate().filter_map(|(i, w)| known(&one(w), &head, i, chess)).find_map(|k| s.cast.iter().position(|a| a.kind == k));
        let small = |a: &Actor| matches!(a.kind.as_str(), "table" | "stool" | "chair" | "crumbs" | "pizza-box" | "frame" | "planet" | "lantern" | "house" | "robot-dock");
        s.hero = told.or_else(|| s.cast.iter().position(|a| crate::meant::is(&a.kind))).or_else(|| s.cast.iter().position(|a| !small(a))).unwrap_or(0);
    }
    if s.cast.is_empty() {
        if let Some(k) = all.iter().enumerate().find_map(|(i, w)| known(&one(w), &all, i, chess)) {
            s.add(k, 0, false, "");
        } else {
            let (id, raw) = crate::meant::nothing();
            s.cast.push(Actor { id, kind: "hero".into(), raw: Some(raw), colors: vec![], size: [1.4, 1.4, 1.2], at: [0.0; 3], face: 0.0, k: 1.0, go: Default::default(), grow: None, joints: vec![], from: None, fall: None, said: 0, extra: false, near: String::new() });
        }
    }
    let named = words(ask.head);
    let named = named.iter().enumerate().any(|(i, w)| known(&one(w), &named, i, chess) == Some(s.cast[s.hero].kind.as_str()));
    let held = (0..s.cast.len()).find(|i| s.holder(*i) == Some(s.hero) && s.on.len() == 1 && s.cast[s.hero].kind == "table" && place == Place::Terrace && !named);
    let up = held.is_some();
    s.hero = held.unwrap_or(s.hero);
    s.lay();
    if let Some(t) = s.holder(s.hero).filter(|_| up) {
        let [w, h, _] = s.cast[t].size.map(|v| v * s.cast[t].k);
        let main = s.hero;
        let own = s.cast[main].size;
        let k = s.cast[main].k.min(0.6 * h / own[1]).min(w * 0.5 / own[0].max(own[2]));
        s.cast[main].k = (k * 100.0).round() / 100.0;
        s.cast[main].at[1] = (h * 100.0).round() / 100.0;
        s.cast[main].face = -14.0;
    }
    if s.cast[s.hero].kind == "loaf" && all.iter().any(|w| w == "board") {
        let (h, k) = (s.cast[s.hero].at, s.cast[s.hero].k);
        s.props += &format!("    <mesh id=\"board\" shape=\"box\" size=\"{} 0.12 {}\" round=\"0.05\" pos=\"{} {} {}\" color=\"#8a5a34\" surface=\"wood\"/>\n", num(3.3 * k), num(1.6 * k), num(h[0] + 0.3 * k), num(h[1] + 0.06), num(h[2]));
        s.cast[s.hero].at[1] += 0.12;
    }
    let kinds: Vec<String> = s.cast.iter().map(|a| a.kind.clone()).collect();
    for (i, at, k, face) in crate::meant::spots(&kinds, s.hero, s.cast[s.hero].at) {
        (s.cast[i].at, s.cast[i].k, s.cast[i].face) = (at, k, face);
    }
    if s.ready.is_some_and(|r| r.0 == "lake") && !crate::meant::afloat() {
        for a in s.cast.iter_mut().filter(|a| ["sailboat", "boat", "rowing-boat", "canoe", "kayak"].contains(&a.kind.as_str())) {
            (a.at[1], a.at[2]) = (-0.4, -21.0);
            a.go[5].push("2.4*sin(t*1.5)".into());
        }
    }
    let slot = ask.main / ask.body.len().max(1) as f64;
    let verbs = ["rolls", "slides", "slide", "drives", "rides", "drops", "drop", "hop", "swings", "opens", "open", "rises", "tilts", "turns", "turning", "grows", "switches", "switch", "lifts", "falls", "fills", "catches", "stack", "fold", "bends", "unfolds", "goes", "roll", "wobbles", "pours", "pour", "cuts", "cut", "slices", "lights"];
    let leads = ["goes", "pulls", "moves", "comes", "holds", "circles", "stops", "stays", "turns", "rises", "drops", "tilts", "lifts", "slides"];
    let is_camera = |c: &str| c.contains("camera");
    let clauses = |x: &str| -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for c in x.to_lowercase().replace(", and ", "|").replace(" and ", "|").replace("; ", "|").replace(", ", "|").replace(" as it ", "|it ").replace("tilts|pours", "pours").split('|') {
            let c = c.trim();
            let fresh = words(c).iter().any(|w| verbs.contains(&w.as_str())) || is_camera(c) || told(c, &["steam", "spark", "sparkle", "vanish", "vanishes", "handle"]);
            let mut first = c.split(' ').skip_while(|w| *w == "then");
            let on = out.last().is_some_and(|l| is_camera(l)) && first.next().is_some_and(|w| leads.contains(&w));
            match out.last_mut() {
                Some(l) if !fresh || on => *l += &format!(" and {c}"),
                _ => out.push(c.to_string()),
            }
        }
        out
    };
    let busy: Vec<bool> = sentences.iter().map(|x| clauses(x).iter().any(|c| !is_camera(c) && words(c).iter().any(|w| verbs.contains(&w.as_str())))).collect();
    let anchor = |x: &str| ask.body.iter().position(|b| x.to_lowercase().contains(&b.to_lowercase())).map(|i| i as f64 * slot);
    let n = sentences.len();
    let mut starts = vec![None; n + 1];
    starts[n] = Some(ask.main - 0.2);
    for (j, x) in sentences.iter().enumerate() {
        starts[j] = anchor(x).filter(|t| *t > 0.0);
    }
    starts[0] = starts[0].or(Some(0.0));
    let weight = |j: usize| if busy[j] { clauses(&sentences[j]).iter().filter(|c| !is_camera(c)).count().clamp(1, 3) as f64 * 0.5 + 0.7 } else if j + 1 == n { 0.25 } else { 0.0 };
    let mut from = 0;
    while from < n {
        let to = (from + 1..=n).find(|j| starts[*j].is_some()).unwrap_or(n);
        let (a, b) = (starts[from].unwrap_or(0.0), starts[to].unwrap_or(ask.main));
        let sum: f64 = (from..to).map(weight).sum::<f64>().max(0.01);
        let mut t = a;
        for j in from..to {
            starts[j] = Some(t);
            t += (b - a) * weight(j) / sum;
        }
        from = to;
    }
    let starts: Vec<f64> = starts.into_iter().map(|s| s.unwrap_or(0.0)).collect();
    let mut last = s.hero;
    let mut views: Vec<(usize, f64, String)> = vec![];
    let mut story = vec![];
    let mut missed: Vec<String> = vec![];
    let stirs = ["spins", "flies", "melts", "shakes", "swims", "walks", "jumps", "floats", "breaks", "splashes", "closes", "bounces", "flickers", "glides", "flows", "swirls", "spills", "burns", "bakes", "peels", "cracks", "lands", "land", "thrown", "throws", "bounce", "topples"];
    for (j, x) in sentences.iter().enumerate() {
        let list = clauses(x);
        let acts: Vec<&String> = list.iter().filter(|c| !is_camera(c)).collect();
        if let Some(c) = list.iter().find(|c| is_camera(c)) {
            views.push((j, starts[j], x.to_lowercase()[x.to_lowercase().find("camera").unwrap_or(0)..].to_string()));
            let _ = c;
        }
        let (a, b) = (starts[j], starts[j + 1].max(starts[j] + 0.5));
        let step = (b - a) / acts.len().max(1) as f64;
        for (n, c) in acts.iter().enumerate() {
            let t = a + step * n as f64;
            if c.contains("evening") && c.contains("day") || c.contains("gets dark") || c.contains("sun sets") {
                s.dusk = Some(t);
                continue;
            }
            if s.lamp().is_some() && words(x).iter().any(|w| matches!(w.as_str(), "light" | "glow" | "lights")) && words(c).first().is_some_and(|w| matches!(w.as_str(), "falls" | "lights" | "reaches" | "shines")) {
                continue;
            }
            let was = s.mark();
            let acted = s.act(c, last, t, t + step.max(0.5), chess);
            if s.unmoved(&was) && !lit(&words(c)) && !(s.fills() && c.contains("steam")) && s.waters().is_none_or(|_| !words(c).iter().any(|w| w == "grow" || w == "grows")) && words(c).iter().any(|w| verbs.contains(&w.as_str()) || stirs.contains(&w.as_str())) {
                missed.push(c.to_string());
            }
            if let Some(i) = acted {
                last = i;
                s.link(&was, i, n == 0 && crate::plot::caused(x) || crate::plot::caused(c) || n > 0 && crate::plot::caused(acts[n - 1]));
            }
        }
        if !acts.is_empty() && busy[j] {
            story.push(format!("{:.1} s {}", a, sentences[j].chars().take(60).collect::<String>()));
        }
    }
    for a in s.cast.iter_mut().filter(|a| crate::meant::stays(&a.kind)) {
        (a.go, a.from) = (Default::default(), None);
    }
    let used: String = s.cast.iter().flat_map(|a| a.go.iter().flatten().chain(a.joints.iter().map(|j| &j.1)).chain(&a.grow)).fold(s.props.clone(), |a, b| a + " " + b);
    let trim = s.cast.iter().any(|a| crate::meant::stays(&a.kind));
    if crate::meant::stays(&s.cast[s.hero].kind) {
        s.did.clear();
    }
    s.lets.retain(|l| !trim || used.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == l.0));
    let kinds: Vec<(String, Vec<String>)> = s.cast.iter().map(|a| (a.kind.clone(), a.joints.iter().filter(|j| !j.1.contains(|c: char| c.is_alphabetic())).map(|j| j.0.clone()).collect())).collect();
    for (i, joint, v) in crate::meant::drives(&kinds, &sentences, &starts, ask.main) {
        missed.retain(|c| !s.cast[i].kind.split('-').any(|k| words(c).iter().any(|w| one(w) == k)));
        if joint == "x" {
            s.cast[i].go[0] = vec![v];
        } else {
            s.joint(i, &[joint], v);
        }
    }
    if let Some(r) = s.cast.iter().position(|a| a.kind == "robot-vacuum") {
        s.path(r);
    }
    let hero = s.hero;
    if let Some(d) = s.did.iter().find_map(|d| d.strip_prefix("lifted ").map(str::to_string)) {
        if let Some(two) = s.cast.iter().position(|a| a.extra && a.kind == s.cast[hero].kind) {
            let half = s.cast[hero].size[0] / 2.0 + 0.12;
            s.cast[hero].go[0].push(format!("{}*{d}", num(-half)));
            s.cast[hero].go[2].push(format!("2.1*{d}"));
            s.cast[two].at = [half, 0.02, 2.0];
        } else {
            s.cast[hero].go[2].push(format!("2.4*{d}"));
        }
    }
    if s.did.iter().any(|d| d == "rides") && low.contains("show its side") {
        s.cast[hero].go[4].push(format!("-24*ramp(t, {}, {})", num(ask.main - 1.2), num(ask.main)));
    }
    let lamp = s.lamp();
    let (outside, day) = (matches!(place, Place::Hill | Place::Forest | Place::Terrace | Place::Street | Place::Beach), lit::insists(&low));
    let hour = if lamp.is_some() && hour == Hour::Bright && !day { if outside { Hour::Dusk } else { Hour::Dim } } else { hour };
    s.hour = hour;
    if s.aside().is_some() {
        s.spread(None);
    }
    if let Some(i) = lamp {
        s.light_up(&low, i, hour == Hour::Bright);
    }
    let evening = matches!(hour, Hour::Dusk | Hour::Night | Hour::Dim);
    if evening {
        s.lift(hero, lamp, outside);
    }
    let moving = s.cast[hero].go.iter().any(|g| !g.is_empty()) || s.cast[hero].joints.iter().any(|j| j.1.contains('t'));
    let bears = up || (0..s.cast.len()).any(|i| s.holder(i) == Some(hero));
    let pair = s.pair();
    if ask.size.1 > ask.size.0 * 1.2 && s.cast[hero].kind == "pizza" && s.cast.iter().any(|a| a.kind == "pizza-box") {
        for l in s.lets.iter_mut().filter(|l| l.0 == "open_up" && l.1.starts_with("ramp(t, -")) {
            l.1 = format!("ramp(t, -0.6,{}", l.1.splitn(3, ',').nth(2).unwrap_or(" 1.1)"));
        }
    }
    if let Some(j) = pair.filter(|j| s.cast[*j].kind == "gift" && s.cast[hero].kind == "gift" && !ask.hues.iter().any(|h| words(&h.0).iter().any(|w| all.contains(w)))) {
        if s.cast[j].colors.len() > 1 && s.cast[j].colors[0] == s.cast[hero].colors[0] {
            s.cast[j].colors.swap(0, 1);
        }
    }
    if let Some(f) = pair.filter(|_| s.cast[hero].fall.is_none() && ask.main >= 4.0 && s.cast[hero].kind != "pizza").and_then(|j| s.cast[j].fall.as_mut()).filter(|f| f.0 == "lands" && f.2.is_none()) {
        f.1 = f.1.max(1.6);
    }
    let eased = if bears { None } else { s.settles(hero, place, &format!("{low} {} {}", ask.head, ask.body.join(" ")).to_lowercase()) };
    if !moving && !bears && place != Place::Board && lamp.is_none_or(|i| s.cast[i].kind != "shop") {
        let pace = s.pace(32.0, 4.0);
        s.cast[hero].go[4].push(format!("-12 + {}*t", num(pace)));
    }
    let tall = ask.size.1 > ask.size.0 * 1.2;
    let wide = ask.size.0 > ask.size.1 * 1.2;
    let hearth = place == Place::Room && lamp.is_some_and(|i| s.cast[i].kind == "campfire");
    let left = wide && !hearth && matches!(place, Place::Plain | Place::Table | Place::Terrace | Place::Room);
    let ids = |v: &[usize]| v.iter().filter(|i| **i == hero).chain(v.iter().filter(|i| **i != hero)).map(|i| s.cast[*i].id.clone()).collect::<Vec<_>>().join(" ");
    let mut heroes = s.row(hero);
    if s.did.iter().any(|d| d == "waters") {
        heroes.extend((0..s.cast.len()).filter(|i| ["watering-can", "plant"].contains(&s.cast[*i].kind.as_str()) && *i != hero));
    }
    if s.did.iter().any(|d| d == "pours") {
        heroes.extend((0..s.cast.len()).filter(|i| ["kettle", "cup"].contains(&s.cast[*i].kind.as_str()) && *i != hero));
    }
    let stays: Vec<usize> = (0..s.cast.len()).filter(|i| s.cast[*i].kind != "crumbs" && s.cast[*i].from.is_none_or(|f| f > 0.0) && !(place == Place::Street && matches!(s.cast[*i].kind.as_str(), "car" | "house") && !heroes.contains(i)) && !(place == Place::Room && matches!(s.cast[*i].kind.as_str(), "chair" | "table") && !s.on.iter().any(|p| p.1 == s.cast[*i].id))).collect();
    let flat = s.cast[hero].size[1] < s.cast[hero].size[0] * 0.4;
    let open = views.iter().find(|v| v.0 <= 1 || v.2.contains("above to")).map(|v| course(&v.2).unwrap_or(("approach", 10.0)));
    let end = views.iter().rev().find(|v| v.0 + 1 >= n).map(|v| course(&v.2).unwrap_or(("approach", 10.0)));
    let first_on = if place == Place::Terrace || heroes.len() == 1 { ids(&[hero]) } else { ids(&heroes) };
    let mut shots: Vec<View> = vec![];
    let from_above = views.iter().any(|v| v.2.contains("above to"));
    let ride = [0, 2].iter().any(|k| s.cast[hero].go[*k].first().is_some_and(|g| ["come_in", "ride"].iter().any(|w| g.contains(w)))) || !s.legs.is_empty();
    let (mut kind, mut height) = open.unwrap_or((if ride { "follow" } else { "approach" }, 12.0));
    if from_above {
        (kind, height) = ("approach", 52.0);
    } else if flat {
        height = height.max(30.0);
    }
    if kind == "rise" {
        height = 24.0;
    }
    if place == Place::Hill {
        height = height.min(-5.0);
    }
    if !s.legs.is_empty() {
        height = 46.0;
    }
    let hops: Vec<usize> = (0..s.cast.len()).filter(|i| *i == hero || s.cast[*i].from.is_some_and(|f| f < 0.0)).collect();
    let first_on = if hops.len() > 1 { ids(&hops) } else if s.cast.iter().any(|a| a.kind == "planet") { ids(&(0..s.cast.len()).filter(|i| *i == hero || s.cast[*i].kind == "planet").collect::<Vec<_>>()) } else if place == Place::Hill { ids(&heroes[..1]) } else if place == Place::Forest { ids(&stays) } else if let Some(b) = (0..s.cast.len()).find(|i| *i != hero && s.cast[hero].at[1] > 0.4 && s.cast[*i].at == [0.0; 3]) { ids(&[hero, b]) } else { first_on };
    let few = matches!(place, Place::Plain | Place::Table) && (2..4).contains(&stays.len()) && stays.contains(&hero) && stays.iter().all(|i| s.cast[*i].from.is_none() && s.cast[*i].fall.is_none() && s.cast[*i].kind != "planet") && !s.cast.iter().any(|a| a.kind == "frame");
    let me = s.cast[hero].id.clone();
    let first_on = if few && first_on == me { ids(&stays) } else { first_on };
    let (kind, height) = if few && kind == "follow" { ("approach", height.min(30.0)) } else { (kind, height) };
    let next = s.plot.links.iter().find(|l| l.0 == format!("#{me} lands")).and_then(|l| s.cast.iter().find(|c| l.1 == format!("#{}", c.id)));
    let first_on = match next {
        Some(c) if first_on == me => format!("{me} {}", c.id),
        _ => first_on,
    };
    let second = pair.and_then(|j| s.cast[j].fall.as_ref().map(|f| (s.cast[j].id.clone(), f.1)));
    let boxed_in = s.cast.iter().any(|a| a.kind == "pizza-box");
    let next = s.next() && !views.iter().any(|v| v.0 > 1 && v.0 + 1 < n);
    let opening = s.opening(up, pair, next).filter(|_| !ride);
    OPENED.set(opening.is_some());
    let first_on = opening.as_ref().map_or(first_on, |o| ids(&o.0));
    let beside = s.on.iter().find(|p| p.0 != me && p.1 != me).map(|p| p.1.clone()).filter(|to| !tall && !first_on.split(' ').any(|w| w == to));
    let first_on = beside.map_or(first_on.clone(), |to| format!("{first_on} {to}"));
    let kind = if tall && boxed_in && opening.is_some() { "orbit" } else { kind };
    let soon = (pair.is_some() && !ride && kind == "approach" && !boxed_in).then_some(1.3);
    shots.push(View { at: 0.0, on: first_on, course: kind, angle: if s.legs.is_empty() && s.cast.iter().any(|a| a.kind == "frame") { -5.0 } else if !s.legs.is_empty() { -14.0 } else if ride { 24.0 } else { -28.0 }, height: if s.cast.iter().any(|a| a.kind == "frame") { 7.0 } else if place == Place::Street { 3.0 } else { height }, by: if kind == "orbit" { 56.0 } else if !s.legs.is_empty() { -20.0 } else if found == Some("kitchen") { 13.0 } else { 24.0 }, over: soon.or(eased.filter(|_| kind == "approach")), time: 0.0, fill: if let Some(o) = &opening { o.1 } else if place == Place::Hill { 0.84 } else if from_above { 0.86 } else if s.legs.is_empty() || few { 0.95 } else { 0.68 } });
    let boxed = s.cast.iter().any(|a| a.kind == "frame");
    let mut mids: Vec<(f64, String, &'static str, f64, f64)> = vec![];
    for (j, t, what) in views.iter().filter(|v| v.0 > 1 && v.0 + 1 < n) {
        let (c, h) = course(what).unwrap_or(("approach", 12.0));
        let far = s.cast.iter().find(|a| what.contains(a.id.as_str()) && a.id != s.cast[hero].id || sentences[*j].to_lowercase().contains(a.id.as_str()) && a.kind == "planet").map(|a| a.id.clone());
        let far = far.map(|f| (f, "approach"));
        let who: Vec<usize> = (0..s.cast.len()).filter(|i| *i == hero || s.cast[*i].kind == "frame" || heroes.len() > 1 && s.cast[*i].kind == "cup" && heroes.contains(i)).collect();
        let (on, c) = far.unwrap_or((ids(&who), if c == "follow" { "approach" } else { c }));
        mids.push((*t, on, c, h, if place == Place::Terrace { -14.0 } else { 26.0 }));
    }
    let chair = s.did.iter().any(|d| d.starts_with("chair "));
    if mids.is_empty() {
        let under = s.did.iter().find_map(|d| d.strip_prefix("chair ").and_then(|v| v.parse::<f64>().ok()));
        let mid = under.unwrap_or(ask.main * 0.5);
        let now = starts.iter().take(n).rposition(|t| *t <= mid + 0.4).unwrap_or(0);
        let who: Vec<usize> = (0..s.cast.len()).filter(|i| heroes.contains(i) || stays.contains(i) && s.cast[*i].from.is_none_or(|f| f < mid + 1.0) && s.cast[*i].kind != "house" && (heroes.contains(i) || s.cast[*i].go[0].is_empty()) && s.cast[*i].said + 1 >= now && s.cast[*i].said <= now + 1).collect();
        let who = if place == Place::Hill { stays.clone() } else if chair { (0..s.cast.len()).filter(|i| *i == hero || s.cast[*i].kind == "chair").collect() } else if few { stays.clone() } else if s.did.iter().any(|d| d == "rides") || !s.legs.is_empty() { vec![hero] } else { who };
        let mid_at = mid - 0.3;
        mids.push((mid_at, ids(&who), if ride && !s.legs.is_empty() && !few { "follow" } else { "orbit" }, if chair { 9.0 } else if from_above { 34.0 } else if flat { 32.0 } else if matches!(place, Place::Hill | Place::Street) { 3.0 } else { 14.0 }, if place == Place::Street { 14.0 } else { 20.0 }));
        if chair {
            mids.push((mid + 1.5, ids(&[hero]), "follow", 26.0, 32.0));
        }
    }
    for (t, on, c, h, angle) in mids {
        shots.push(View { at: t, on, course: c, angle: if boxed { 8.0 } else { angle }, height: h, by: if boxed { 16.0 } else { 44.0 }, over: None, time: if chair && c == "follow" && h < 12.0 { 0.0 } else { 1.3 }, fill: if place == Place::Hill { 0.84 } else if c == "follow" && chair { 0.74 } else { 0.95 } });
    }
    if let Some((_, at)) = second.as_ref().filter(|b| shots.len() == 2 && b.1 >= 1.1 && b.1 < shots[1].at && !s.low() && !boxed_in) {
        (shots[1].at, shots[1].time) = (((at - 0.3) * 100.0).round() / 100.0, 0.7);
        shots[1].angle = -7.0;
    }
    if next && opening.is_some() {
        let all: Vec<usize> = (0..s.cast.len()).filter(|i| *i == hero || s.cast[*i].fall.is_some()).collect();
        shots.insert(1, View { at: 0.8, on: ids(&all), course: "approach", angle: -14.0, height: shots[0].height, by: 12.0, over: None, time: 0.6, fill: 0.95 });
    }
    let (kind, height) = end.unwrap_or(("lower", 9.0));
    let height = if place == Place::Hill { 5.0 } else if place == Place::Board { 27.0 } else if place == Place::Street { 4.0 } else if flat && kind != "rise" { if from_above || s.legs.is_empty() && s.cast[hero].size[1] < s.cast[hero].size[0] * 0.35 { 28.0 } else { 14.0 } } else { height };
    shots.push(View { at: ask.main - 0.9, on: ids(&stays), course: if kind == "follow" { "approach" } else { kind }, angle: if place == Place::Street { 6.0 } else if (s.faces(hero) + 18.0).abs() > 40.0 { (s.faces(hero) - 18.0).clamp(-40.0, 40.0) } else { -18.0 }, height, by: if kind == "orbit" { 40.0 } else { 26.0 }, over: Some(2.4), time: 1.5, fill: 0.97 });
    if second.is_some() && !boxed_in && kind == "lower" {
        shots.last_mut().into_iter().for_each(|v| v.by = 12.0);
    }
    let bare = ids(&stays.iter().copied().filter(|i| tall || s.cast[*i].kind != "pizza-box").collect::<Vec<_>>());
    shots.last_mut().into_iter().for_each(|v| v.on = bare.clone());
    for v in &mut shots {
        for (who, to) in &s.on {
            let has = |id: &str| v.on.split(' ').any(|w| w == id);
            if has(to) && !has(who) {
                v.on += &format!(" {who}");
            }
        }
    }
    if let Some(lamp) = s.aside().map(|i| s.cast[i].id.clone()) {
        shots.iter_mut().for_each(|v| v.on = v.on.split(' ').filter(|w| *w != lamp).collect::<Vec<_>>().join(" "));
    }
    if tall && boxed_in {
        shots.iter_mut().filter(|v| v.on.contains("pizzabox")).for_each(|v| v.height = v.height.max(36.0));
        shots[1].time = shots[1].time.min(1.0);
    }
    if tall && s.did.iter().any(|d| d == "pours" || d == "waters") {
        shots.iter_mut().filter(|v| v.angle.abs() > 10.0).for_each(|v| v.angle = 42.0f64.copysign(v.angle));
    }
    if let Some(i) = lamp {
        let kind = s.cast[i].kind.clone();
        let with: Vec<usize> = (0..s.cast.len()).filter(|j| *j == i || stays.contains(j) && !matches!(s.cast[*j].kind.as_str(), "bus" | "car" | "table")).collect();
        let last = shots.len() - 1;
        for (n, v) in shots.iter_mut().enumerate() {
            match kind.as_str() {
                "desk-lamp" => (v.height, v.angle, v.by) = (v.height.min(13.0), v.angle.clamp(-14.0, 14.0), v.by.clamp(-24.0, 24.0)),
                "campfire" if place == Place::Room => (v.on, v.height, v.angle, v.by) = (ids(&with), 6.0, [-2.0, 14.0, 8.0][n.min(2)], [14.0, -10.0, 8.0][n.min(2)]),
                "street-lamp" | "shop" => {
                    if n < last {
                        v.on = ids(&with);
                        if v.course == "follow" {
                            v.course = "approach";
                        }
                    }
                    (v.angle, v.height) = (v.angle.clamp(-14.0, 14.0), v.height.clamp(3.0, 8.0));
                }
                _ => {}
            }
        }
    }
    let clear = if left { 42.0 } else if tall { 28.0 } else if wide { 29.0 } else { 33.0 };
    let foot = hearth || place == Place::Street || place == Place::Terrace && !left;
    let mut cams = String::new();
    for (i, v) in shots.iter().enumerate() {
        let time = if i > 0 { format!(" at=\"{}s\" time=\"{}\"", num(v.at), num(v.time)) } else { String::new() };
        cams += &format!("    <shot{time} on=\"{}\" move=\"{}\" by=\"{}\"{} angle=\"{}\" height=\"{}\" clear=\"{}\" fill=\"{}\"/>\n", v.on, v.course, num(v.by), v.over.map_or(String::new(), |o| format!(" over=\"{}s\"", num(o))), num(v.angle), num(if foot && tall && place == Place::Terrace && !s.on.is_empty() { v.height.max(if up { 23.0 } else { 30.0 }) } else if foot && !hearth { v.height.max(9.0) } else { v.height }), if left { format!("left {}%", if i + 1 == shots.len() { clear + 4.0 } else { clear }) } else if foot { format!("bottom {clear}%") } else { format!("top {clear}%") }, num(v.fill));
    }
    let by = |dark: bool| ask.hues.iter().map(|h| h.1.clone()).max_by(|a, b| if dark { bright(b).total_cmp(&bright(a)) } else { bright(a).total_cmp(&bright(b)) }).unwrap_or(if dark { "16161a".into() } else { "f7f4ee".into() });
    let (darkest, lightest) = (by(true), by(false));
    let night = |c: Option<String>| c.unwrap_or("141a38".into());
    let deep = s.hue("dusk").or(s.hue("midnight")).or(s.hue("night"));
    let (light, attrs) = match (hour, outside) {
        (Hour::Turning, _) => {
            let t = s.dusk.unwrap_or(ask.main * 0.45);
            s.moods = format!("    <mood at=\"{}s\" over=\"2.4s\" light=\"golden\" ground=\"#a8845e\"/>\n    <mood at=\"{}s\" over=\"2.2s\" light=\"golden\" sun=\"-2 0.5 0.8\" sunlight=\"#d98a6a\" sky=\"#c4b4dc\" ground=\"#a87860\" background=\"sky #3d4a86 #f0a070\"/>\n", num(t), num(t + 2.2));
            ("day", s.hue("sky").map_or(String::new(), |c| format!(" ground=\"#9fb596\" background=\"sky #{} #{}\"", blend(&c, "2f78c0", 0.35), blend(&c, "ffffff", 0.55))))
        }
        (Hour::Dusk, true) => ("night", format!(" background=\"sky #{} #a9584c\" sunlight=\"#ffc2a0\" sky=\"#6a67a8\" ground=\"#7d5a5c\" stars=\"0.6\"", night(deep))),
        (Hour::Night, true) => ("night", format!(" sun=\"-1 1.2 1.5\" background=\"sky #{} #{}\" sunlight=\"#c4c8ff\" sky=\"#6468a8\" ground=\"#4c4a84\" stars=\"2\"", night(deep), s.hue("violet").map_or("3a3f78".into(), |v| blend(&v, "20245a", 0.35)))),
        (Hour::Bright, true) => ("day", format!(" ground=\"#{}\"", if place == Place::Beach { "b8b4a0" } else { "a8b0a8" })),
        (Hour::Bright, false) if s.ready.is_some() => ("soft", String::new()),
        (Hour::Bright, false) => ("soft", format!(" background=\"#{}\"", if place == Place::Plain { ask.back.clone() } else { lightest.clone() })),
        (_, false) if s.ready.is_some() => ("studio", String::new()),
        (_, false) if place == Place::Plain => (if ask.light == "night" { "night" } else { "studio" }, if ask.light == "night" { String::new() } else { format!(" background=\"#{}\"", ask.back) }),
        (_, false) => ("studio", format!(" background=\"#{}\" spot=\"6\"", blend(&darkest, "000000", 0.2))),
        (Hour::Dim, true) => ("golden", String::new()),
    };
    let flame = lamp.is_none() && hour == Hour::Night && outside && s.flame();
    let attrs = match lamp.and_then(|_| s.gloom(hour, outside)) {
        Some(more) => {
            let back = attrs.find("background=\"").map(|i| &attrs[i..i + 12 + attrs[i + 12..].find('"').map_or(0, |e| e + 1)]);
            back.map_or(String::new(), |b| format!(" {b}")) + more
        }
        None if flame => attrs.replace("sunlight=\"#c4c8ff\" sky=\"#6468a8\" ground=\"#4c4a84\"", "sunlight=\"#4a5290\" sky=\"#2c3058\" ground=\"#15152a\""),
        None => attrs,
    };
    let dim = evening || place == Place::Street && sees(&["rain", "rainy", "wet", "puddle"]);
    let ink = if dim { lightest } else { darkest };
    let ink = if dim && bright(&ink) < 0.4 { "fbf6ea".into() } else if !dim && bright(&ink) > 0.12 { "16181f".into() } else { ink };
    if flame {
        let a = &s.cast[hero];
        s.props += &format!("    <light pos=\"{} {} {}\" color=\"#ffb765\" power=\"1.1\" reach=\"3.6\"/>\n", num(a.at[0]), num(a.at[1] + a.size[1] * a.k + 0.55), num(a.at[2] + 0.5));
    } else if lamp.is_none() && (hour == Hour::Night || hour == Hour::Dusk || hour == Hour::Dim && ask.raw.is_none() && place != Place::Plain) {
        let p = s.cast[hero].at;
        s.props += &format!("    <light pos=\"{} {} {}\" color=\"#ffd9a0\" power=\"{}\" reach=\"7\"/>\n", num(p[0] - 1.6), num(p[1] + 2.8), num(p[2] + 2.6), if place == Place::Forest { "0.7" } else { "1.8" });
    }
    s.spread(pair);
    s.podium(&stays);
    let set = s.set();
    s.cast.iter_mut().filter(|a| a.kind == "surfboard").for_each(|a| a.face *= 0.6);
    let rained = if sees(&["rain", "rainy", "wet", "puddle"]) && outside { " wet=\"0.7\"" } else { "" };
    let world = format!("  <world light=\"{light}\"{attrs}{rained} focus=\"soft\" fov=\"34\" style=\"position: absolute; inset: 0px\">\n{}{set}{}{cams}  </world>\n", s.moods, s.write());
    let [_, _, third] = s.brand();
    let world = crate::meant::finish(world);
    let twins: String = world.lines().filter(|l| l.contains(" -21\"") && l.trim_start().starts_with("<thing ")).map(|l| {
        let bare = l.trim().split(" id=\"").enumerate().map(|(n, x)| if n == 0 { x.to_string() } else { x.split_once('"').map_or(String::new(), |v| v.1.to_string()) }).collect::<String>();
        format!("    <group pos=\"0 -0.24 0\" scale=\"1 -1 1\" shadow=\"off\">{}</group>\n", bare.replacen("<thing ", "<thing opacity=\"0.5\" ", 1))
    }).collect();
    let world = if twins.is_empty() { world } else { world.replacen("    <shot ", &format!("{twins}    <shot "), 1) };
    s.plot.hero = format!("#{}", s.cast[hero].id);
    let lost = if missed.is_empty() { String::new() } else { format!(". Asked for in the brief, and nothing in the draft moves for it yet: {}", missed.iter().map(|c| format!("\"{}\"", c.chars().take(70).collect::<String>())).collect::<Vec<_>>().join(", ")) };
    let lost = s.absent.iter().fold(lost, |l, c| format!("{l}. Not on stage as the brief counts it, so another one of its kind moves instead: \"{c}\""));
    let lost = s.arc().map_or(lost.clone(), |j| format!("{lost}. #{} comes in from the right in an arc and not straight down, so that its top is seen", s.cast[j].id));
    Made { plot: std::mem::take(&mut s.plot), world, light, ink, second: third, left, foot, clear, said: format!("On stage: {}. {}", s.cast.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", "), if story.is_empty() { "No movement of the brief could be built: write it yourself, and check that every object it names is there".to_string() } else { format!("The brief's beats: {}", story.join("; ")) }) + &lost }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_word_is_never_found_inside_a_longer_one() {
        for (word, other, own) in [
            ("low", "the camera moves slowly closer to the yellow flower below the window", "the camera stays low"),
            ("over the", "we discover the harbour", "the camera flies over the harbour"),
            ("flies", "the camera comes closer to the butterflies", "it flies past"),
            ("rises", "two sunrises", "the camera rises"),
            ("circle", "a semicircle of stones", "the camera is circling it"),
            ("wall", "a wallet lies on the wallpaper", "it hangs on the walls"),
            ("base", "a basement with a baseball", "back on its base"),
            ("close", "the camera comes closer", "the lid is closing"),
            ("light", "it moves slightly, a delight", "the light"),
            ("steam", "a steamboat passes", "it is steaming"),
            ("grow", "for grown-ups", "the plant grows"),
            ("spark", "a sparkling drink", "sparks fly"),
            ("plain", "we explain it", "on a plain ground"),
            ("noon", "in the afternoon", "at noon"),
            ("in the sun", "in the sunset", "it lies in the sun"),
            ("by day", "by daybreak", "open by day"),
            ("lands", "islands in the bay", "the box lands"),
            ("cup", "a cupboard", "two cups"),
            ("ring", "in spring, during the day", "two rings"),
            ("car", "a card for your care", "cars"),
            ("pan", "our company", "a pan"),
            ("top", "a laptop that never stops", "on top"),
        ] {
            assert!(!told(other, &[word]), "{word}: {other}");
            assert!(told(own, &[word]), "{word}: {own}");
        }
        assert_eq!(course("the camera moves slowly closer"), Some(("approach", 10.0)));
        assert_eq!(course("the camera stays low and comes closer"), Some(("approach", 4.0)));
    }
}
