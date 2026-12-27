use scraper::ElementRef;

#[derive(Clone, Copy, PartialEq)]
enum Want {
    Live,
    Plain,
    Number,
    Whole,
    Three,
    Size,
    Time,
    Moment,
    Flag,
    Off,
    Colour,
    Mixed,
    Free,
}

use Want::*;

type Row = (&'static str, Want);

const ALWAYS: [&str; 5] = ["id", "class", "style", "at", "title"];
const PAGE: [&str; 20] = ["until", "shutter", "sound", "over-music", "depth", "decorative", "join", "path", "time", "ease", "arc", "turn", "loop", "motion", "split", "stagger", "volume", "enter", "hidden", "lang"];
const AIR: [Row; 8] = [("sun", Live), ("sunlight", Colour), ("sky", Colour), ("ground", Colour), ("background", Colour), ("haze", Live), ("spot", Live), ("stars", Live)];
const WORLD: [Row; 16] = [("window", Free), ("window-on", Free), ("window-size", Plain), ("window-soft", Plain), ("wet", Plain), ("focus", Free), ("drift", Number), ("clear", Free), ("light", Free), ("camera", Live), ("look", Live), ("fov", Live), ("orbit", Plain), ("shadows", Off), ("aa", Plain), ("gravity", Plain)];
const PLACED: [Row; 8] = [("join", Free), ("avoid", Free), ("pos", Live), ("turn", Live), ("scale", Live), ("opacity", Live), ("from", Time), ("to", Time)];
const LOOKS: [Row; 18] = [("color", Mixed), ("glass", Free), ("shine", Plain), ("metal", Plain), ("texture", Free), ("surface", Free), ("grain", Plain), ("snow", Plain), ("glow", Flag), ("light", Off), ("shadow", Off), ("flat", Flag), ("soft", Free), ("sway", Live), ("oneside", Flag), ("thin", Flag), ("mirror", Flag), ("wet", Plain)];
const BODY: [Row; 16] = [("volume", Plain), ("over-music", Flag), ("moves", Free), ("goal", Free), ("soft", Free), ("tips", Free), ("made", Free), ("falls", Moment), ("lands", Moment), ("push", Free), ("hang", Free), ("solid", Off), ("bounce", Plain), ("mass", Plain), ("grip", Plain), ("sound", Free)];
const WAY: [Row; 6] = [("ground", Flag), ("lean", Plain), ("path", Free), ("time", Time), ("ease", Free), ("loop", Flag)];
const GROUP: [Row; 3] = [("float", Flag), ("shadow", Off), ("scenery", Flag)];
const LIGHT: [Row; 8] = [("pos", Live), ("color", Colour), ("power", Live), ("reach", Live), ("to", Live), ("cone", Live), ("beam", Live), ("from", Time)];
const MODEL: [Row; 4] = [("src", Free), ("fit", Free), ("play", Free), ("speed", Live)];
const TEXT: [Row; 9] = [("round", Plain), ("split", Free), ("stagger", Plain), ("size", Plain), ("fit", Plain), ("depth", Plain), ("edge", Colour), ("font", Free), ("weight", Number)];
const FLAME: [Row; 2] = [("size", Plain), ("power", Live)];
const PARTICLES: [Row; 8] = [("rate", Live), ("life", Plain), ("speed", Three), ("spread", Live), ("size", Live), ("grow", Plain), ("gravity", Plain), ("seed", Plain)];
const STEAM: [Row; 9] = [("on", Free), ("at", Free), ("from", Time), ("to", Time), ("strength", Plain), ("size", Plain), ("wind", Plain), ("kind", Free), ("seed", Plain)];
const SHOT: [Row; 14] = [("path", Free), ("drift", Number), ("on", Free), ("move", Free), ("by", Plain), ("over", Plain), ("at", Plain), ("time", Plain), ("angle", Live), ("height", Live), ("clear", Free), ("fill", Plain), ("push", Plain), ("still", Flag)];
const MOOD: [Row; 3] = [("at", Plain), ("over", Plain), ("light", Free)];
const MORPH: [Row; 4] = [("on", Free), ("to", Free), ("at", Plain), ("over", Plain)];
const COAT: [Row; 12] = [("on", Free), ("color", Colour), ("surface", Free), ("metal", Plain), ("shine", Plain), ("glow", Flag), ("at", Plain), ("over", Plain), ("way", Free), ("point", Free), ("edge", Colour), ("ragged", Plain)];
const SKIN: [Row; 2] = [("width", Whole), ("height", Whole)];
pub const THING: [&str; 42] = ["screen", "screen-start", "screen-skip", "screen-loop", "screen-volume", "screen-fit", "screen-glare", "name", "colors", "id", "join", "path", "lean", "ground", "at", "time", "ease", "loop", "pos", "turn", "scale", "opacity", "from", "to", "float", "falls", "lands", "push", "hang", "moves", "goal", "solid", "bounce", "mass", "grip", "made", "tips", "soft", "sound", "volume", "over-music", "avoid"];
const READY: [Row; 3] = [("name", Free), ("colors", Free), ("float", Flag)];
const MESH: [Row; 3] = [("shape", Free), ("size", Size), ("night", Flag)];
const MOVES: [Row; 2] = [("name", Free), ("values", Free)];
const SHAPED: [(Row, &str); 41] = [
    (("round", Plain), "box cut sweep body"),
    (("tube", Number), "torus pipe rope chain"),
    (("arc", Plain), "torus"),
    (("inner", Plain), "disc"),
    (("air", Plain), "sphere"),
    (("detail", Whole), "sphere cylinder cone capsule torus disc lathe body pipe mountain"),
    (("profile", Free), "lathe"),
    (("cuts", Free), "body"),
    (("path", Free), "pipe rope chain"),
    (("sharp", Flag), "pipe"),
    (("bend", Live), "leaf"),
    (("d", Free), "cut pressed"),
    (("deep", Plain), "pressed"),
    (("ink", Colour), "pressed"),
    (("wave", Live), "flag"),
    (("wind", Plain), "flag sea"),
    (("length", Plain), "sea plane"),
    (("shore", Flag), "sea plane"),
    (("seed", Number), "mountain grass flowers ferns stones leaves fir hills woods panes curtain sweep sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
    (("tones", Free), "grass flowers ferns stones leaves fir hills woods panes curtain sweep sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
    (("n", Plain), "grass flowers ferns stones leaves fir hills woods curtain"),
    (("clear", Plain), "grass flowers ferns stones"),
    (("wide", Plain), "grass flowers leaves"),
    (("blobs", Plain), "leaves"),
    (("island", Flag), "hills woods"),
    (("tall", Plain), "woods"),
    (("patch", Plain), "woods"),
    (("leafs", Plain), "woods"),
    (("of", Free), "woods"),
    (("cols", Plain), "panes"),
    (("rows", Plain), "panes"),
    (("part", Plain), "panes"),
    (("bond", Flag), "panes"),
    (("gap", Plain), "panes"),
    (("bars", Plain), "panes"),
    (("snow", Plain), "mountain"),
    (("grain", Plain), "mountain"),
    (("fur", Plain), "sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
    (("lie", Free), "sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
    (("bare", Free), "sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
    (("thick", Plain), "sphere box cylinder capsule cone torus wedge pyramid body lathe pipe"),
];

const MEANT: [(&str, &str); 46] = [
    ("color", "colors"),
    ("colors", "color"),
    ("colour", "color"),
    ("colour", "colors"),
    ("colours", "colors"),
    ("colours", "color"),
    ("tones", "color"),
    ("fill", "color"),
    ("tint", "color"),
    ("rotate", "turn"),
    ("rotation", "turn"),
    ("rot", "turn"),
    ("spin", "turn"),
    ("angle", "turn"),
    ("position", "pos"),
    ("translate", "pos"),
    ("size", "scale"),
    ("width", "size"),
    ("height", "size"),
    ("radius", "size"),
    ("depth", "size"),
    ("alpha", "opacity"),
    ("fade", "opacity"),
    ("until", "to"),
    ("end", "to"),
    ("start", "from"),
    ("delay", "at"),
    ("duration", "time"),
    ("duration", "over"),
    ("time", "over"),
    ("metalness", "metal"),
    ("metallic", "metal"),
    ("gloss", "shine"),
    ("roughness", "shine"),
    ("emissive", "glow"),
    ("material", "surface"),
    ("intensity", "power"),
    ("brightness", "power"),
    ("opacity", "power"),
    ("distance", "reach"),
    ("range", "reach"),
    ("target", "to"),
    ("target", "look"),
    ("target", "on"),
    ("zoom", "push"),
    ("src", "texture"),
];

const PLACES: [&str; 11] = crate::scenery::SHAPES;

fn rows(tag: &str) -> Vec<Row> {
    let looks = |skip: &[&str]| LOOKS.iter().filter(|r| !skip.contains(&r.0)).copied().collect::<Vec<Row>>();
    match tag {
        "world" => [&WORLD[..], &AIR[..]].concat(),
        "moves" => MOVES.to_vec(),
        "mood" => [&MOOD[..], &AIR[..]].concat(),
        "group" => [&PLACED[..], &GROUP[..], &WAY[..], &BODY[..]].concat(),
        "thing" => [&READY[..], &PLACED[..], &WAY[..], &BODY[..]].concat(),
        "light" => LIGHT.to_vec(),
        "shot" => SHOT.to_vec(),
        "morph" => MORPH.to_vec(),
        "coat" => COAT.to_vec(),
        "skin" => SKIN.to_vec(),
        "steam" => STEAM.to_vec(),
        "mesh" => [&MESH[..], &PLACED[..], &WAY[..], &looks(&["soft"])[..], &BODY[..]].concat(),
        "model" => [&MODEL[..], &PLACED[..], &WAY[..], &looks(&["soft"])[..], &BODY[..]].concat(),
        "text" => [&TEXT[..], &PLACED[..], &WAY[..], &looks(&["soft"])[..], &BODY[..]].concat(),
        "flame" => [&FLAME[..], &PLACED[..], &WAY[..], &looks(&["shine", "metal", "shadow"])[..]].concat(),
        "particles" => [&PARTICLES[..], &PLACED.iter().filter(|r| r.0 != "turn").copied().collect::<Vec<Row>>()[..], &looks(&["light", "shadow", "flat", "sway"])[..]].concat(),
        _ => vec![],
    }
}

#[cfg(test)]
pub fn names(tag: &str) -> Vec<&'static str> {
    let shaped = SHAPED.iter().map(|s| s.0.0).filter(|_| tag == "mesh");
    rows(tag).into_iter().map(|r| r.0).chain(shaped).collect()
}

fn free(name: &str) -> bool {
    ALWAYS.contains(&name) || name.starts_with("data-") || name.starts_with("aria-")
}

pub fn steps(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut old: Vec<usize> = (0..=b.len()).collect();
    let mut older = old.clone();
    for i in 0..a.len() {
        let mut row = vec![i + 1];
        for j in 0..b.len() {
            let swapped = i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j];
            let best = (old[j] + (a[i] != b[j]) as usize).min(old[j + 1] + 1).min(row[j] + 1);
            row.push(if swapped { best.min(older[j - 1] + 1) } else { best });
        }
        older = std::mem::replace(&mut old, row);
    }
    old[b.len()]
}

pub fn closest<'a>(name: &str, known: &[&'a str]) -> Option<&'a str> {
    let meant = || MEANT.iter().filter(|m| m.0 == name).find_map(|m| known.iter().find(|k| **k == m.1)).copied();
    let near = known.iter().map(|k| (steps(name, k), *k)).min_by_key(|k| k.0).filter(|k| k.0 <= if name.chars().count() < 4 { 1 } else { 2 }).map(|k| k.1);
    let slip = || MEANT.iter().filter(|m| m.0.len() > 4 && steps(name, m.0) <= 2).find_map(|m| known.iter().find(|k| **k == m.1)).copied();
    near.filter(|k| steps(name, k) <= 1).or_else(meant).or(near).or_else(slip)
}

pub fn unknown(place: &str, name: &str, known: &[&str]) -> String {
    let help = closest(name, known).map_or(String::new(), |k| format!(" The closest one that works is {k}."));
    format!("{place} has no {name}=, so it does nothing here.{help} It takes {}", known.join(", "))
}

fn words(v: &str) -> Vec<String> {
    let (mut out, mut deep) = (vec![String::new()], 0);
    for c in v.chars() {
        deep += (c == '{') as i32 - (c == '}') as i32;
        if c.is_whitespace() && deep == 0 {
            out.push(String::new());
        } else if let Some(w) = out.last_mut() {
            w.push(c);
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

fn wrong(tag: &str, name: &str, want: Want, v: &str) -> Option<String> {
    let live = v.contains('{');
    let number = |v: &str| v.trim().parse::<f32>().is_ok_and(f32::is_finite);
    let said = v.trim().to_ascii_lowercase();
    match want {
        Live | Mixed => None,
        Plain | Number | Whole if live => Some(format!("{name}=\"{v}\": {name} takes a plain number, not a formula{}", instead(tag, name))),
        Number if !number(v) => Some(format!("{name}=\"{v}\" is not a number")),
        Whole if v.trim().trim_end_matches("px").parse::<u32>().is_err() => Some(format!("{name}=\"{v}\" is not a whole number, like {name}=\"{}\"", if name == "detail" { "48" } else { "1024" })),
        Three if words(v).len() != 3 || !words(v).iter().all(|w| w.starts_with('{') || number(w)) => Some(format!("{name}=\"{v}\" is where the particles fly, three numbers in units a second, like speed=\"0 1.5 0\"")),
        Size => words(v).iter().find(|w| !w.starts_with('{') && !number(w)).map(|w| format!("size=\"{v}\": \"{w}\" is not a number or a {{formula}}")),
        Time if live => Some(format!("{name}=\"{v}\": {name} takes a plain time, like {name}=\"2s\". To show it by a formula use opacity=\"{{t > 2 ? 1 : 0}}\"")),
        Moment if live => Some(format!("{name}=\"{v}\": {name} takes a plain time, like {name}=\"1.8s\"")),
        Time if !number(v.trim().trim_end_matches('s')) => Some(format!("{name}=\"{v}\" is not a time in seconds, like {name}=\"1.5s\"")),
        Flag if live => Some(format!("{name}=\"{v}\": {name} takes no formula. It is on when it is written and off when it is left out")),
        Flag if ["false", "off", "no", "none", "0"].contains(&said.as_str()) => Some(format!("{name}=\"{v}\" still switches {name} on. Leave {name} out to switch it off")),
        Off if !["off", "on", "true", ""].contains(&said.as_str()) => Some(format!("{name}=\"{v}\": {name} takes only {name}=\"off\"{}", if live { ", not a formula" } else { "" })),
        Colour if live => Some(format!("{name}=\"{v}\": {name} takes a plain colour, not a formula{}", instead(tag, name))),
        Free if live => Some(format!("{name}=\"{v}\": {name} takes no formula")),
        _ => None,
    }
}

fn instead(tag: &str, name: &str) -> &'static str {
    match (tag, name) {
        ("world" | "mood", _) => ". For light that changes use <mood at=\"3s\" over=\"2s\" light=\"golden\"/>, or give a <mood> only this attribute",
        ("light", "color") => ". To change it, let the power of one <light> fall while another rises",
        ("text" | "flame", "size") => ". To grow or shrink it use scale=\"{…}\"",
        (_, "tube" | "round" | "depth") => ". To grow or shrink the object use scale=\"{…}\"",
        ("shot", "push" | "fill") => ". For a move of the camera use push=\"1.2\", or angle and height, which take formulas",
        _ => "",
    }
}

pub struct Said {
    pub error: bool,
    pub text: String,
}

fn look(tag: &str, place: &str, attrs: &[(&str, &str)], out: &mut Vec<Said>) {
    let own = |k: &str| attrs.iter().find(|a| a.0 == k).map(|a| a.1);
    let shape = own("shape").unwrap_or("box");
    let mut rows = rows(tag);
    let ready = PLACES.contains(&shape);
    if tag == "mesh" {
        rows.retain(|r| !SHAPED.iter().any(|s| s.0.0 == r.0 && s.1.split(' ').any(|k| k == shape)));
        rows.extend(SHAPED.iter().filter(|s| s.1.split(' ').any(|k| k == shape)).map(|s| s.0));
        if ready {
            rows.iter_mut().filter(|r| r.0 == "color").for_each(|r| r.1 = Colour);
        }
    }
    let mut say = |error: bool, text: String| out.push(Said { error, text: if text.starts_with(place) { text } else { format!("{place} {text}") } });
    for &(name, v) in attrs {
        let row = rows.iter().find(|r| r.0 == name);
        if let Some(row) = row {
            if let Some(m) = wrong(tag, name, row.1, v) {
                say(true, m);
                continue;
            }
            if row.1 == Flag && v.trim().parse::<f32>().is_ok_and(|k| k != 1.0) {
                say(false, format!("{name}=\"{v}\": the number does nothing, {name} is only on or off"));
            }
            continue;
        }
        if free(name) || (tag == "world" && PAGE.contains(&name)) {
            continue;
        }
        if tag == "world" && (name == "width" || name == "height") {
            say(false, format!("{name}=\"{v}\" does nothing. Give the size in style, like style=\"position: absolute; inset: 0px\""));
            continue;
        }
        if let Some(s) = SHAPED.iter().find(|s| tag == "mesh" && s.0.0 == name) {
            say(false, format!("{name}=\"{v}\" does nothing on shape=\"{shape}\". It works on {}", s.1.replace(' ', ", ")));
            continue;
        }
        if tag == "model" && name == "colors" && own("src").is_some_and(|v| v.starts_with("object:")) {
            say(false, format!("{name}=\"{v}\" does nothing on a fetched object: it keeps its own colours. color=\"{}\" gives the whole object one colour", v.split_whitespace().next().unwrap_or("#2f6fed")));
            continue;
        }
        let known: Vec<&str> = rows.iter().map(|r| r.0).filter(|k| *k != "scenery").collect();
        say(true, unknown(place, name, &known));
    }
    if !crate::physics::WORDS.iter().any(|k| own(k).is_some_and(|v| *k != "solid" || v.trim() != "off")) {
        if let Some(m) = own("sound").filter(|_| rows.iter().any(|r| r.0 == "volume")).and_then(|v| crate::sound::both(v, own("volume")).1) {
            say(false, m);
        }
    }
    let shows = own("data-shows").is_some();
    if shows && own("loop").is_some() && own("path").is_none() {
        say(false, "loop does nothing without path. To play the video on the screen again and again write screen-loop".to_string());
    }
    if let Some(v) = own("volume").filter(|_| shows && own("sound").is_none() && !crate::physics::WORDS.iter().any(|k| own(k).is_some_and(|v| *k != "solid" || v.trim() != "off"))) {
        say(false, format!("volume does nothing without sound. To hear the video on the screen write screen-volume=\"{v}\""));
    }
    if let Some(k) = ["time", "ease", "loop", "lean", "ground"].iter().find(|k| own(k).is_some() && !(shows && **k == "loop" && own("path").is_none()) && tag != "shot" && rows.iter().any(|r| r.0 == "path") && rows.iter().any(|r| r.0 == **k)) {
        if own("path").is_none() {
            say(false, format!("{k} does nothing without path, like path=\"0 0 0, 3 0 1, 5 0 1\""));
        } else if matches!(shape, "pipe" | "rope" | "chain") {
            say(false, format!("{k} does nothing here: the path of a {shape} is its shape. To move it, put it in a <group path=\"…\">"));
        }
    }
    if own("lean").is_some() && own("path").is_some() && !own("turn").is_some_and(|v| v.trim().is_empty()) && tag != "shot" {
        say(false, "lean does nothing without turn alone: write path=\"…\" turn lean, then it looks where it goes and leans into the curves".to_string());
    }
    if tag == "shot" && own("path").is_some() {
        if let Some(k) = ["angle", "height", "fill", "push", "by", "drift"].iter().find(|k| own(k).is_some()) {
            say(false, format!("{k} does nothing on a <shot> with path: the points of the path say where the camera is, and on what it looks at"));
        }
    }
    match tag {
        "world" => {
            let bare = own("background").map_or(own("light").is_none(), |v| ["none", "transparent", ""].contains(&v.trim()));
            if bare && own("stars").is_some_and(|v| v.trim() != "0") {
                say(false, "stars does nothing without a background: they are drawn on its colour. Give background=\"#05060c\" for stars all around, or background=\"sky #0d1630 #2b3a66\" for a night sky over the ground".to_string());
            }
        }
        "light" => {
            if let Some(v) = own("to").filter(|v| words(v).len() != 3) {
                say(true, format!("to=\"{v}\": on a <light>, to is the point it shines at, three numbers like to=\"0 0 0\". To switch it off after a time use power=\"{{t < 2 ? 1 : 0}}\""));
            }
        }
        "mesh" | "model" | "text" | "flame" | "particles" => {
            for k in ["grain", "snow"] {
                if own(k).is_some() && own("surface").is_none_or(|s| s == "water") && shape != "mountain" {
                    say(false, format!("{k} does nothing without a surface, like surface=\"stone\""));
                }
            }
            if tag == "mesh" && own("fur").is_none() {
                for k in ["tones", "seed", "lie", "bare", "thick"].iter().filter(|k| own(k).is_some() && SHAPED.iter().any(|s| s.0.0 == "fur" && s.1.split(' ').any(|x| x == shape))) {
                    say(false, format!("{k} does nothing on a {shape} without fur, like fur=\"0.02\""));
                }
            }
            if own("thin").is_some() && matches!(shape, "box" | "sphere" | "cylinder" | "capsule" | "cone" | "torus" | "wedge" | "pyramid") {
                let size: Option<Vec<f32>> = own("size").unwrap_or("1").split_whitespace().map(|v| v.parse().ok()).collect();
                let (least, most) = size.filter(|v| !v.is_empty()).map_or((0.0, 1.0), |v| (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(0.0, f32::max)));
                if least > most * 0.2 {
                    say(false, format!("thin lets light from behind shine through, like a leaf, paper or cloth, and this {shape} is a thick body. Leave thin out, or make it flat, like size=\"1 1 0.02\""));
                }
            }
            if matches!(tag, "mesh" | "model" | "text") && own("light").is_some() && own("glow").is_none() {
                say(false, "light does nothing without glow".to_string());
            }
            if let Some(k) = ["length", "shore"].iter().find(|k| shape == "plane" && own(k).is_some() && own("surface") != Some("water")) {
                say(false, format!("{k} does nothing on a plane without surface=\"water\""));
            }
            if ready && own("clear").is_some_and(|v| v.trim() != "0") && own("pos").is_some_and(|v| v.contains('{')) {
                say(true, "clear keeps the middle of the world free and needs a plain pos. Put the formula on a <group> around it".to_string());
            }
            if let Some(v) = own("of").filter(|v| !["round", "fir"].contains(v) && !v.contains('{')) {
                say(true, format!("of=\"{v}\" is the kind of trees: round or fir"));
            }
            if let Some(v) = own("detail").and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| !(8..=256).contains(v)) {
                say(false, format!("detail=\"{v}\" is drawn as {}: detail goes from 8 to 256", v.clamp(8, 256)));
            }
            let size = own("size").filter(|v| !v.contains('{')).map(words).unwrap_or_default();
            if tag == "mesh" && shape == "pipe" && own("size").is_some_and(|v| !v.contains('{')) {
                say(false, "size does nothing on a pipe. Its size comes from path and tube; use scale to make it larger".to_string());
            }
            if tag == "mesh" && matches!(shape, "lathe" | "body") && size.iter().any(|v| v.parse::<f32>().ok() != size[0].parse::<f32>().ok()) {
                say(false, format!("size=\"{}\": a {shape} takes only the first number. Use scale=\"1 2 1\" to stretch it", size.join(" ")));
            }
        }
        _ => {}
    }
}

pub fn ready(tag: &str, name: &str, own: &[&str], joints: &[&str], attrs: &str) -> Vec<String> {
    let mut given: Vec<(&str, &str)> = crate::parts::attrs(attrs).into_iter().collect();
    given.sort_unstable();
    let place = format!("<{tag} name=\"{name}\">");
    let table = rows("thing");
    let known: Vec<&str> = joints.iter().chain(own).copied().collect();
    given
        .into_iter()
        .filter(|(k, _)| *k != "/" && !free(k) && !joints.contains(k))
        .filter_map(|(k, v)| match table.iter().find(|r| r.0 == k && own.contains(&k)) {
            Some(r) => wrong(tag, k, r.1, v).map(|m| format!("{place} {m}")),
            None if own.contains(&k) => None,
            None if k.contains('=') => Some(format!("{place} {k}: a value needs quotes, like scale=\"2\"")),
            None if own.contains(&format!("screen-{k}").as_str()) => Some(format!("{place} {k} does nothing here. For what the screen shows write screen-{k}{}", if v.is_empty() { String::new() } else { format!("=\"{v}\"") })),
            None => Some(unknown(&place, k, &known)),
        })
        .collect()
}

pub fn world(e: ElementRef) -> Vec<Said> {
    let mut out = vec![];
    let up = |x: ElementRef, name: &str| x.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == name);
    for x in e.descendants().filter_map(ElementRef::wrap).filter(|x| !up(*x, "skin")) {
        let tag = x.value().name();
        if rows(tag).is_empty() {
            continue;
        }
        let attrs: Vec<(&str, &str)> = x.value().attrs().collect();
        let place = match (x.value().id(), tag, x.value().attr("shape")) {
            (Some(id), _, _) => format!("<{tag} id=\"{id}\">"),
            (None, "mesh", Some(s)) => format!("<mesh shape=\"{s}\">"),
            _ => format!("<{tag}>"),
        };
        look(tag, &place, &attrs, &mut out);
    }
    if e.descendants().filter_map(ElementRef::wrap).any(|x| x.value().name() == "shot" && !up(x, "skin")) {
        let idle: Vec<&str> = ["camera", "look", "orbit"].into_iter().filter(|k| e.value().attr(k).is_some()).collect();
        if !idle.is_empty() {
            out.push(Said { error: false, text: format!("<world> {} nothing when there is a <shot>: the <shot> places the camera", if idle.len() == 1 { format!("{} does", idle[0]) } else { format!("{} do", idle.join(" and ")) }) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAGS: [&str; 15] = ["world", "moves", "mood", "group", "thing", "light", "shot", "morph", "coat", "skin", "mesh", "model", "text", "flame", "particles"];

    #[test]
    fn no_word_is_told_to_need_one_its_tag_does_not_take() {
        let mut asked = 0;
        for tag in TAGS {
            let own = names(tag);
            assert!(!own.is_empty(), "{tag}");
            for name in &own {
                let mut out = vec![];
                look(tag, &format!("<{tag}>"), &[(name, "1")], &mut out);
                for m in out.iter().filter(|m| !m.error) {
                    let Some((_, need)) = m.text.split_once(" does nothing without ") else { continue };
                    let need = need.trim_start_matches("a ").split([',', '.', ':', '=', ' ']).next().unwrap_or("");
                    assert!(own.contains(&need), "<{tag} {name}>: {}", m.text);
                    asked += 1;
                }
            }
        }
        assert!(asked > 20, "{asked}");
    }
}
