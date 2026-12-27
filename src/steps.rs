pub const COMMANDS: [&str; 54] = ["guide", "start", "style", "things", "sets", "set", "parts", "scene", "icons", "schema", "palette", "measure", "where", "brand", "hear", "check", "why", "try", "apply", "state", "brief", "motion", "facts", "read", "glance", "diff", "back", "look", "sheet", "still", "doubts", "retell", "preview", "review", "render", "stale", "refresh", "embed", "captions", "serve", "machines", "pack", "part", "join", "mcp", "codec", "version", "voices", "music", "sounds", "cutout", "fetch", "chip", "tidy"];
pub const JSON: [&str; 12] = ["check", "review", "facts", "diff", "why", "try", "stale", "sounds", "where", "pack", "machines", "tidy"];
const OPTIONS: [&str; 42] = ["--threads", "--no-music", "--on", "--small", "--pieces", "--fill", "--token-file", "--around", "--over", "--marks", "--json", "--big", "--live", "--film", "--draft", "--light", "--no-blur", "--at", "--size", "--format", "--part", "--set", "--data", "--row", "--languages", "--language", "--all", "--out", "--help", "--font", "--font-size", "--weight", "--width", "--answers", "--keep", "--back", "--cell", "--captions", "--done", "--not-done", "--reason", "--state"];
const MEANT: [(&str, &str); 28] = [
    ("matte", "cutout"),
    ("outdated", "stale"),
    ("update", "refresh"),
    ("init", "start"),
    ("new", "start"),
    ("create", "start"),
    ("draft", "start"),
    ("docs", "guide"),
    ("manual", "guide"),
    ("examples", "style"),
    ("templates", "scene"),
    ("objects", "things"),
    ("catalog", "things"),
    ("library", "things"),
    ("places", "sets"),
    ("components", "parts"),
    ("lint", "check"),
    ("validate", "check"),
    ("inspect", "facts"),
    ("layout", "glance"),
    ("timeline", "motion"),
    ("snapshot", "still"),
    ("screenshot", "still"),
    ("frame", "still"),
    ("transcribe", "hear"),
    ("export", "render"),
    ("build", "render"),
    ("subtitles", "captions"),
];

pub fn nearest<'a>(name: &str, known: &[&'a str]) -> Option<&'a str> {
    let name = name.to_lowercase();
    let far = |k: &&str| crate::known::steps(&name, k);
    let meant = MEANT.iter().filter(|m| m.0 == name || m.0.len() > 4 && crate::known::steps(&name, m.0) == 1).find_map(|m| known.iter().find(|k| **k == m.1)).copied();
    let near = known.iter().copied().filter(|k| k.starts_with(name.as_str()) && name.len() > 1 || name.starts_with(*k) && k.len() > 3).min_by_key(far);
    known.iter().copied().filter(|k| far(k) <= 1).min_by_key(far).or(meant).or(near).or_else(|| known.iter().copied().filter(|k| far(k) <= 2 && k.len() > 3).min_by_key(far))
}

pub fn no_command(name: &str) -> String {
    if name.ends_with(".html") {
        return format!("the command comes first: postyframes check {name}");
    }
    let help = nearest(name, &COMMANDS).map_or_else(|| format!("There are: {}", COMMANDS.iter().filter(|c| **c != "set").copied().collect::<Vec<_>>().join(", ") + "."), |k| format!("Did you mean {k}?"));
    format!("there is no command {name}. {help} `postyframes help` tells what each does")
}

pub fn no_option(name: &str) -> String {
    let owner = match name {
        "--font" | "--font-size" | "--weight" | "--width" => Some("measure"),
        "--cell" => Some("where"),
        _ => None,
    };
    if let Some(cmd) = owner {
        return format!("{name} belongs to {cmd}; this command does not have it");
    }
    let choices: Vec<&str> = OPTIONS.iter().copied().filter(|k| *k != name).collect();
    let help = nearest(name, &choices).map_or_else(|| format!("There are: -o, {}", OPTIONS.join(", ")), |k| format!("Did you mean {k}?"));
    format!("{name} is not an option. {help}")
}

struct Call {
    tool: &'static str,
    given: Vec<(String, String)>,
}

impl Call {
    fn new(tool: &'static str) -> Self {
        Call { tool, given: vec![] }
    }

    fn with(mut self, name: &str, v: impl Into<String>) -> Self {
        let v = v.into();
        if !v.is_empty() {
            self.given.push((name.to_string(), v));
        }
        self
    }

    fn say(&self) -> String {
        if self.given.is_empty() { self.tool.to_string() } else { format!("{}({})", self.tool, self.given.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ")) }
    }
}

pub const SWITCHES: [&str; 13] = ["--no-music", "--draft", "--small", "--light", "--big", "--live", "--json", "--no-blur", "--marks", "--all", "--back", "--fill", "--state"];

fn tokens(text: &str, all: bool) -> (Vec<String>, usize) {
    let mut out = vec![];
    let mut at = 0;
    while let Some(rest) = text[at..].strip_prefix(' ') {
        let first = rest.chars().next().unwrap_or(' ');
        let (word, used) = match first {
            '"' | '\'' => match rest[1..].find(first) {
                Some(e) => (rest[1..=e].to_string(), e + 2),
                None => break,
            },
            '<' | '[' => match rest.find(if first == '<' { '>' } else { ']' }) {
                Some(e) => (rest[..=e].to_string(), e + 1),
                None => break,
            },
            _ => {
                let end = rest.find(|c: char| c.is_whitespace() || "`\")".contains(c)).unwrap_or(rest.len());
                let word = rest[..end].trim_end_matches(['.', ',', ':', ';']);
                (word.to_string(), word.len())
            }
        };
        let value = out.last().is_some_and(|l: &String| l.starts_with('-') && !SWITCHES.contains(&l.as_str()));
        let clear = all || value || "\"'<[-#".contains(first) || word.contains(['.', '/', ',', '\u{1}']) || word.starts_with(|c: char| c.is_ascii_digit()) || matches!(word.as_str(), "all" | "sound" | "falls" | "marks" | "mark" | "data" | "js" | "machines" | "sets");
        if word.is_empty() || !clear {
            break;
        }
        at += 1 + used;
        out.push(word);
        if rest[used..].starts_with(['.', ',', ':', ';']) {
            break;
        }
    }
    (out, at)
}

fn flags(args: &[String]) -> (Vec<String>, Vec<(String, String)>) {
    let (mut plain, mut out) = (vec![], vec![]);
    let mut it = args.iter().peekable();
    while let Some(a) = it.next() {
        if !a.starts_with('-') || a.len() < 2 {
            plain.push(a.clone());
            continue;
        }
        let name = match a.as_str() {
            "-o" => "out".to_string(),
            "--film" => "number".into(),
            x => x.trim_start_matches('-').replace('-', "_"),
        };
        let v = it.next_if(|v| !v.starts_with('-') && !["big", "draft", "small", "light", "live", "marks", "all", "back", "fill", "state"].contains(&name.as_str())).cloned().unwrap_or("true".into());
        let v = if name == "set" { format!("{{{}}}", v.replacen('=', ": ", 1)) } else if v.contains(',') && name == "at" { format!("[{v}]") } else { v };
        out.push((name, v));
    }
    (plain, out)
}

fn call(command: &str, args: &[String]) -> Option<String> {
    let (plain, flags) = flags(args);
    let one = |i: usize| plain.get(i).cloned().unwrap_or_default();
    let words = plain.join(" ");
    let flag = |k: &str| flags.iter().find(|f| f.0 == k).map(|f| f.1.clone());
    let rest = |mut c: Call, not: &[&str]| {
        c.given.extend(flags.iter().filter(|f| !not.contains(&f.0.as_str())).cloned());
        c.say()
    };
    let library = |kind: &'static str, name: String| Some(Call::new("library").with("kind", kind).with("name", name).say());
    match command {
        "guide" => Some(Call::new("guide").with("part", words).say()),
        "schema" => Some(Call::new("schema").with("part", one(0)).say()),
        "start" => Some(rest(Call::new("start").with("brief", one(0)), &[])),
        "brief" => Some(rest(Call::new("brief").with("brief", one(0)).with("film", one(1)), &[])),
        "check" | "facts" | "read" | "glance" | "motion" | "embed" | "captions" | "state" => Some(rest(Call::new(COMMANDS.iter().find(|c| **c == command)?).with("film", one(0)), &[])),
        "preview" if flag("state").is_some() => Some(Call::new("review").with("film", one(0)).say()),
        "review" => {
            let c = Call::new("review").with("film", one(0));
            Some(match (flag("done"), flag("not_done")) {
                (Some(n), _) => c.with("note", n).with("done", "true"),
                (_, Some(n)) => c.with("note", n).with("done", "false"),
                _ => c,
            }.with("reason", flag("reason").unwrap_or_default()).say())
        }
        "why" => Some(rest(Call::new("why").with("film", one(0)).with("what", plain.get(1..).unwrap_or(&[]).join(" ")), &[])),
        "try" => Some(rest(Call::new("try").with("film", one(0)).with("changes", if plain.len() > 1 { format!("{:?}", &plain[1..]) } else { String::new() }), &[])),
        "apply" => Some(rest(Call::new("apply").with("film", one(0)).with("change", plain.get(1..).unwrap_or(&[]).join(" ")), &[])),
        "where" => Some(rest(Call::new("where").with("picture", one(0)), &["out"])),
        "look" | "sheet" | "still" => Some(rest(Call::new("look").with("films", if plain.len() > 1 { format!("[{}]", plain.join(", ")) } else { one(0) }), &["out"])),
        "render" if plain.len() > 1 => {
            let to = flag("out").unwrap_or("out".into());
            Some(plain.iter().map(|f| rest(Call::new("render").with("film", f.clone()).with("out", format!("{to}/{}.mp4", f.rsplit(std::path::is_separator).next().unwrap_or(f).trim_end_matches(".html"))), &["out"])).collect::<Vec<_>>().join(", "))
        }
        "render" if flag("languages").is_some() => Some(rest(Call::new("render").with("film", one(0)), &[])),
        "stale" | "refresh" => Some(rest(Call::new(if command == "stale" { "stale" } else { "refresh" }).with("folder", one(0)), &[])),
        "render" => {
            let c = Call::new("render").with("film", one(0));
            Some(rest(match flag("out") {
                Some(o) if !o.contains('.') => c.with("out", format!("{o}/{}.mp4", one(0).rsplit(std::path::is_separator).next().unwrap_or("film").trim_end_matches(".html"))),
                Some(o) => c.with("out", o),
                None => c,
            }, &["out"]))
        }
        "doubts" => Some(rest(Call::new("doubts").with("film", one(0)), &["out"])),
        "retell" => Some(Call::new("retell").with("film", one(0)).with("answers", flag("answers").map_or(String::new(), |_| "{\"1\": \"…\"}".into())).say()),
        "back" => Some(Call::new("back").with("film", one(0)).with("version", one(1)).with("element", one(2)).say()),
        "diff" if !one(1).ends_with(".html") => Some(Call::new("diff").with("film", one(0)).with("from", one(1)).with("to", one(2)).say()),
        "chip" => Some(Call::new("chip").say()),
        "machines" => Some(Call::new("machines").with("machines", one(0)).say()),
        "pack" => Some(rest(Call::new("pack").with("film", one(0)), &[])),
        "join" => Some(rest(Call::new("join").with("pack", one(0)).with("parts", if plain.len() > 1 { format!("[{}]", plain[1..].join(", ")) } else { String::new() }), &[])),
        "diff" => Some(Call::new("diff").with("old", one(0)).with("new", one(1)).say()),
        "palette" => Some(Call::new("palette").with("colours", if plain.is_empty() { String::new() } else { format!("[{}]", plain.join(", ")) }).say()),
        "measure" => Some(rest(Call::new("measure").with("words", words), &[])),
        "brand" => Some(Call::new("brand").with("file", one(0)).say()),
        "hear" if one(0).ends_with(".html") || (flag("out").is_some_and(|o| !o.ends_with(".json"))) => Some(rest(Call::new("hear").with("film", one(0)).with("picture", flag("out").map_or(String::new(), |_| "true".into())), &["out"])),
        "hear" => Some(Call::new("hear").with("recording", one(0)).with("out", flag("out").unwrap_or_else(|| one(0).rsplit_once('.').map_or(String::new(), |f| format!("{}.json", f.0)))).say()),
        "things" if one(0) == "3d" => library("things 3d", plain[1..].join(" ")),
        "things" if one(0) == "sets" => library("sets", plain[1..].join(" ")),
        "things" => library("things", words),
        "sets" | "set" => library("sets", words),
        "parts" => library("parts", words),
        "scene" => library("scene", words),
        "style" => library("style", words),
        "icons" => library("icons", words),
        "voices" => Some(Call::new("voices").say()),
        "sounds" if one(0).ends_with(".html") => Some(rest(Call::new("sounds").with("film", one(0)).with("at", one(1)), &["-o"])),
        "sounds" if one(0).rsplit_once('.').is_some_and(|x| (3..5).contains(&x.1.len()) && !x.1.contains(' ')) => Some(rest(Call::new("sounds").with("files", format!("[{}]", one(0))), &["-o"])),
        "sounds" => Some(rest(Call::new("sounds").with("words", words), &["-o"])),
        "music" if one(0) == "get" => Some(rest(Call::new("music").with("get", one(1)), &[])),
        "music" => Some(Call::new("music").with("words", if plain.is_empty() { String::new() } else { format!("[{}]", plain.join(", ")) }).say()),
        "fetch" if one(0) == "music" => Some(Call::new("music").with("fetch", "true").say()),
        "cutout" => Some(rest(Call::new("cutout").with("clip", one(0)), &["out"])),
        "fetch" if one(0) == "cutout" => Some(Call::new("cutout").with("fetch", "true").say()),
        "fetch" if one(0) == "voice" => Some(Call::new("voices").with("fetch", format!("[{}]", plain[1..].join(", "))).say()),
        "fetch" if one(0) == "fonts" => Some(Call::new("fonts").with("languages", format!("[{}]", plain[1..].join(", "))).say()),
        "fetch" if one(0) == "object" => Some(rest(Call::new("object").with("name", plain[1..].join(" ")), &["out"])),
        _ => None,
    }
}

fn span(inside: &str) -> Option<String> {
    let first = inside.split(' ').next()?;
    if COMMANDS.contains(&first) && inside.len() > first.len() {
        let (args, used) = tokens(&inside[first.len()..], true);
        return (used + first.len() == inside.len()).then(|| call(first, &args)).flatten();
    }
    let (args, used) = tokens(&format!(" {inside}"), true);
    if inside == "--at" {
        return Some("at".into());
    }
    if inside == "-o sound.png" {
        return Some("picture: true".into());
    }
    let own = OPTIONS.contains(&first) || first == "-o";
    if !own || used != inside.len() + 1 || (args.len() < 2 && !["--big", "--draft", "--all", "--fill"].contains(&first)) {
        return None;
    }
    Some(flags(&args).1.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", "))
}

pub fn spoken(text: &str, code: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if crate::review::theirs(line) {
            out += line;
            continue;
        }
        if line.contains("postyframes codec") {
            out += "This machine has no program that can write the video. Ask the person to install ffmpeg, then render again.\n";
            continue;
        }
        if let Some((before, _)) = line.split_once("Look at the whole film before you hand it over: ") {
            out += before;
            out += "Look at the whole film before you hand it over: call look with this film\n";
            continue;
        }
        let mut at = 0;
        while at < line.len() {
            let rest = &line[at..];
            let quoted = !code && out.rsplit('\n').next().is_some_and(|l| l.matches('"').count() % 2 == 1);
            if let Some(end) = rest.strip_prefix('`').and_then(|r| r.find('`')).filter(|_| !quoted) {
                let inside = &rest[1..=end];
                out.push('`');
                out += &span(inside.strip_prefix("postyframes ").unwrap_or(inside)).or_else(|| inside.strip_prefix("postyframes ").and_then(|c| call(c, &[]))).unwrap_or_else(|| inside.to_string());
                out.push('`');
                at += end + 2;
                continue;
            }
            if let Some(after) = rest.strip_prefix("postyframes ").filter(|_| !quoted && !out.ends_with(['/', '.', '-', '@'])) {
                let name = after.split(|c: char| !c.is_ascii_lowercase()).next().unwrap_or("");
                if COMMANDS.contains(&name) {
                    let (args, used) = tokens(&after[name.len()..], false);
                    if let Some(said) = call(name, &args) {
                        out += &said;
                        at += "postyframes ".len() + name.len() + used;
                        continue;
                    }
                }
            }
            let c = rest.chars().next().unwrap_or(' ');
            out.push(c);
            at += c.len_utf8();
        }
    }
    out.trim_end().to_string()
}
