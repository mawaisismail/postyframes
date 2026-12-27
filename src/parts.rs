use crate::figures::{self, Side, amount};
use std::{cell::Cell, collections::HashMap};

pub const LIST: &str = "Parts: one line of code, already drawn and moving. Use them anywhere inside a scene.

  <bars data=\"Germany: 5,900 | Spain: 3,100\"/>        bars that grow and count. look=\"columns\" stands them up
  <levels data=\"10 min: 90 litres | 5 min: 45 litres\"/>  glasses that fill to compare amounts
  <ring value=\"72%\" label=\"came back\"/>              a ring that fills, the number counts in it
  <trend data=\"Jan: 3 | Feb: 5 | Mar: 9\"/>           a line that draws itself, with its last value
  <crowd icon=\"user\" n=\"20\" lit=\"14\"/>               rows of icons, some light up one by one
  <steps items=\"Pick | Pay | Eat\" each=\"1.2s\"/>      rows that light up in turn
  <ticks items=\"Fast | Free\" each=\"0.6s\"/>           a checklist whose ticks draw themselves
  <reorder items=\"Book train: 14:00 | Run: 9:00\" sort=\"2s\"/>  a messy pile that sorts itself by its values
  <chat items=\"them: Are you open? | me: Yes!\" each=\"1.2s\"/>
  <price from=\"$12\" to=\"$9\"/>                       the old price is struck out, the new one lands
  <stars n=\"5\"/>                                    stars that fill in turn
  <week on=\"Tue Thu\"/>                              a week whose days light up
  <funnel data=\"Clicks: 408 | Signups: 11 | Paid: 3\"/>  layers that light up from many to few
  <dial value=\"90\" unit=\"days\" label=\"it counts for\"/>  a round scale that lights up step by step. names=\"Jan | Feb | ...\" labels up to 12
  <share value=\"30%\" n=\"12\" names=\"Jan | Feb\"/>       a row of columns, the same part of each is yours
  <goal from=\"$0\" to=\"$50\" label=\"Your balance\"/>    a card whose total fills up, then turns into the accent
  <solid shape=\"box\" spin=\"6s\"/>                    a real 3D body that turns, lit from the top left: box, ball, cylinder, cone, pyramid, prism, gem. size=\"1 2 1\", sides, tilt, turn, colors=\"#f00, #fc0\"
  <burst at=\"2s\"/>                                 confetti that flies out from the middle and leaves it clear. n, hole=\"30\", colors=\"#f00, #fc0\"
  <meter/>                                          bars that follow the film's sound. look=\"wave\" or \"ring\", of=\"bass\"
  <swarm n=\"120\" bad=\"20\" out=\"2s\"/>                 a field of marks around an empty middle, the bad ones are thrown out
  <phone> ... </phone>   <browser title=\"harbor.app\"> ... </browser>   frames that hold your own HTML
  <row> left side <next/> right side </row>          side by side in a wide film, stacked in a tall one
  <backdrop look=\"rays\"/>                           slow moving ground behind everything. rays, rings, dots, glow or waves
  <ending name=\"Harbor\" line=\"Update today.\" font=\"film\"> your drawing </ending>  the last picture, filled: your own drawing (or icon=\"anchor\"), the name edge to edge, a line (without font it is a serif italic). style=\"font-size: 216px\" sets the name, and the drawing takes what is left. Side by side in a wide film

All take at=\"1.2s\" (or words of the voice), and style. font-size in style makes the whole part bigger or smaller.
top and left move it only together with position: absolute, as on any element.
Colours come from variables on film or scene: --accent, --on (text on the accent), --card, --card-ink, --soft, --round.
";

pub const NAMES: [&str; 25] = ["solid", "burst", "meter", "funnel", "dial", "share", "goal", "swarm", "bars", "levels", "ring", "trend", "crowd", "steps", "ticks", "reorder", "chat", "price", "stars", "week", "phone", "browser", "backdrop", "ending", "row"];

pub fn about(asked: &[String]) -> Result<String, String> {
    if asked.is_empty() {
        return Ok(LIST.to_string());
    }
    let mut said = String::new();
    for word in asked {
        let name = word.to_lowercase();
        if !NAMES.contains(&name.as_str()) {
            return Err(format!("no part is called \"{word}\". There are: {}", NAMES.join(", ")));
        }
        for line in LIST.lines().filter(|l| l.split('<').skip(1).any(|t| t.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with([' ', '>', '/'])))) {
            if !said.lines().any(|s| s == line) {
                said += line;
                said.push('\n');
            }
        }
    }
    Ok(said)
}

const ACCENT: &str = "var(--accent, currentColor)";
const ON: &str = "var(--on, #ffffff)";
const CARD: &str = "var(--card, #ffffff)";
const INK: &str = "var(--card-ink, #14151f)";
const SOFT: &str = "var(--soft, #8a8a9a3d)";
const ROUND: &str = "var(--round, 0.7em)";
const SHADE: &str = "0px 0.5em 1.4em #0000002b";

type Get<'a> = HashMap<&'a str, &'a str>;

struct Part<'a> {
    a: Get<'a>,
    inner: &'a str,
    n: usize,
    wide: bool,
    size: (f64, f64),
    side: Option<Side>,
    sure: Cell<Option<Side>>,
}

pub fn attrs(mut s: &str) -> Get<'_> {
    let mut out = HashMap::new();
    while let Some(i) = s.find('=') {
        let name = s[..i].split_whitespace().last().unwrap_or("");
        for bare in s[..i].split_whitespace().rev().skip(1) {
            out.insert(bare, "");
        }
        let rest = s[i + 1..].trim_start();
        let Some(q) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
        let Some(end) = rest[1..].find(q) else { break };
        out.insert(name, &rest[1..1 + end]);
        s = &rest[end + 2..];
    }
    s.split_whitespace().for_each(|b| {
        out.insert(b, "");
    });
    out
}

impl<'a> Part<'a> {
    fn get(&self, k: &str) -> Option<&'a str> {
        self.a.get(k).copied().filter(|v| !v.trim().is_empty())
    }

    fn secs(&self, k: &str, d: f64) -> Result<f64, String> {
        self.get(k).map_or(Ok(d), |v| v.trim().trim_end_matches('s').parse().map_err(|_| format!("{k}=\"{v}\" is not a time, like {k}=\"1.2s\"")))
    }

    fn list(&self, k: &str) -> Result<Vec<&'a str>, String> {
        let l: Vec<_> = self.get(k).unwrap_or("").split('|').map(str::trim).filter(|x| !x.is_empty()).collect();
        if l.is_empty() { Err(format!("needs {k}=\"...\", with | between the parts")) } else { Ok(l) }
    }

    fn pairs(&self, k: &str) -> Result<Vec<(&'a str, &'a str, f64)>, String> {
        let all = self.list(k)?;
        let told = self.told(&all.iter().filter_map(|x| x.split_once(": ")).map(|x| x.1).collect::<Vec<_>>());
        all.into_iter().map(|x| x.split_once(": ").and_then(|(a, b)| Some((a.trim(), b.trim(), amount(b, told)?))).ok_or(format!("\"{x}\" must be a name, a colon, a space and a number, like \"Germany: 5,900\""))).collect()
    }

    fn told(&self, all: &[&str]) -> Option<Side> {
        let told = figures::told(all, self.side);
        self.sure.set(told);
        told
    }

    fn unclear(&self, name: &str) {
        let data = self.get("data").or(self.get("items")).unwrap_or("");
        let mut all: Vec<&str> = match name {
            "bars" | "levels" | "trend" | "reorder" => data.split('|').filter_map(|x| x.split_once(": ")).map(|x| x.1).collect(),
            "ring" | "dial" | "share" => self.get("value").into_iter().collect(),
            _ => return,
        };
        if all.len() == 1 && self.get("value").is_some() {
            all.push(self.get("of").filter(|_| name == "ring").unwrap_or("100"));
        }
        if let Some(m) = figures::turned(&all, self.side, false).or_else(|| figures::unclear(&all, figures::told(&all, self.side))) {
            let whence = m.split(' ').next().and_then(crate::truth::whence).map_or(String::new(), |w| format!(". It stands in {w}"));
            figures::UNCLEAR.with_borrow_mut(|u| u.push((format!("<{name}>"), m + &whence)));
        }
    }

    fn way(&self) -> String {
        self.sure.get().map_or(String::new(), |s| format!(" data-number=\"{}\"", s.name()))
    }

    fn go(&self, anim: &str, delay: f64) -> String {
        let mut p = anim.splitn(2, ' ');
        let (name, rest) = (p.next().unwrap_or(""), p.next().unwrap_or("0.6s"));
        format!("at=\"{}\" style=\"animation: {name} {rest} {delay:.2}s both; ", self.get("at").unwrap_or("0s"))
    }

    fn count(&self, delay: f64, value: &str) -> String {
        if value.contains(':') || figures::read(value, self.sure.get()).is_none_or(|f| value[f.to..].contains(|c: char| c.is_ascii_digit())) {
            return String::new();
        }
        format!("{} at=\"{}\" count-from=\"0\" count-duration=\"1.1s\" count-delay=\"{delay:.2}s\"", self.way(), self.get("at").unwrap_or("0s"))
    }

    fn root(&self, css: &str, inner: &str) -> String {
        self.base(css, inner, self.get("style").unwrap_or(""))
    }

    fn base(&self, css: &str, inner: &str, style: &str) -> String {
        let id = self.get("id").map_or(String::new(), |v| format!(" id=\"{v}\""));
        let class = self.get("class").map_or(String::new(), |v| format!(" class=\"{v}\""));
        let css = css.split("; ").map(|d| match d.strip_prefix("font-size: ").and_then(|v| v.strip_suffix("fu")).and_then(|v| v.parse::<f64>().ok()) {
            Some(v) if self.wide && !css.contains("36em") && !css.contains("6.6fu") => format!("font-size: {:.2}fu", v * 1.3),
            _ => d.to_string(),
        }).collect::<Vec<_>>().join("; ");
        let quiet = if self.a.contains_key("decorative") { " decorative" } else { "" };
        format!("<div{id}{class}{quiet} style=\"{css}; {}\">{inner}</div>", style.replace('"', "'"))
    }

    fn bars(&self) -> Result<String, String> {
        let d = self.pairs("data")?;
        let each = self.secs("each", 0.16)?;
        let top = d.iter().map(|x| x.2).fold(0.0, f64::max).max(1e-9);
        let lead = d.iter().position(|x| x.2 == top).unwrap_or(0);
        let tone = |i: usize| if i == lead { ACCENT } else { "var(--bar, #9a9ab0)" };
        if self.get("look") == Some("columns") {
            let all: String = d
                .iter()
                .enumerate()
                .map(|(i, (n, v, x))| {
                    let t = i as f64 * each;
                    format!(
                        "<div style=\"flex: 1; height: 100%; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 0.3em\"><div {}font-weight: 800; font-size: 1.1em; font-variant-numeric: tabular-nums; white-space: nowrap\">{v}</div><div decorative {}transform-origin: center bottom; width: 100%; height: {:.1}%; border-radius: 0.5em 0.5em 0.12em 0.12em; background: {}\"></div><div style=\"font-size: 0.8em; font-weight: 600; text-align: center\">{n}</div></div>",
                        self.go("rise 0.6s", t + 0.35),
                        self.go("grow 0.9s", t),
                        (x / top * 74.0).max(2.0),
                        tone(i)
                    )
                })
                .collect();
            return Ok(self.root("width: 100%; height: 13em; min-height: 9em; font-size: 5.2fu; display: flex; align-items: flex-end; gap: 0.6em", &all));
        }
        let all: String = d
            .iter()
            .enumerate()
            .map(|(i, (n, v, x))| {
                let t = i as f64 * each;
                format!(
                    "<div style=\"display: flex; flex-direction: column; gap: 0.28em\"><div {}display: flex; justify-content: space-between; align-items: baseline; gap: 1em\"><div style=\"font-weight: 600\">{n}</div><div{} style=\"font-weight: 800; font-size: {}em; font-variant-numeric: tabular-nums; white-space: nowrap\">{v}</div></div><div decorative style=\"height: {}em; border-radius: 0.3em; background: {SOFT}; overflow: hidden\"><div {}transform-origin: left center; width: {:.1}%; height: 100%; border-radius: 0.3em; background: {}\"></div></div></div>",
                    self.go("rise 0.5s", t),
                    self.count(t + 0.15, v),
                    if i == lead { 1.35 } else { 1.0 },
                    if i == lead { 1.0 } else { 0.62 },
                    self.go("stretch 1.1s", t + 0.15),
                    (x / top * 100.0).max(1.5),
                    tone(i)
                )
            })
            .collect();
        Ok(self.root("width: 100%; font-size: 5.4fu; display: flex; flex-direction: column; gap: 0.85em", &all))
    }

    fn levels(&self) -> Result<String, String> {
        let d = self.pairs("data")?;
        let each = self.secs("each", 0.9)?;
        let top = d.iter().map(|x| x.2).fold(0.0, f64::max).max(1e-9);
        let n = self.n;
        let css = format!("<style>@keyframes pf-fill{n} {{ from {{ transform: translateY(104%) }} to {{ transform: translateY(0%) }} }} @keyframes pf-sway{n} {{ from {{ transform: translateX(0%) }} to {{ transform: translateX(-50%) }} }}</style>");
        let all: String = d
            .iter()
            .enumerate()
            .map(|(i, (a, v, x))| {
                let t = i as f64 * each;
                let high = x / top * 82.0;
                format!(
                    "<div style=\"flex: 1; height: 100%; display: flex; flex-direction: column; align-items: center; gap: 0.5em\"><div{} style=\"font-weight: 800; font-size: 1.25em; white-space: nowrap; font-variant-numeric: tabular-nums\">{v}</div><div decorative style=\"position: relative; flex: 1; width: 100%; overflow: hidden; background: {SOFT}; border-radius: 0.5em 0.5em 1.3em 1.3em; border: 0.16em solid {SOFT}\"><div {}position: absolute; left: 0px; right: 0px; bottom: 0px; height: {high:.1}%; background: {ACCENT}\"><svg viewBox=\"0 0 400 20\" style=\"position: absolute; left: 0px; top: -0.7em; width: 200%; height: 0.75em; color: {ACCENT}; animation: pf-sway{n} 2.6s linear infinite\"><path fill=\"currentColor\" d=\"M0 12 Q25 0 50 12 T100 12 T150 12 T200 12 T250 12 T300 12 T350 12 T400 12 V20 H0 Z\"/></svg><div style=\"position: absolute; left: 10%; top: 8%; width: 0.35em; height: 60%; border-radius: 1em; background: #ffffff55\"></div></div></div><div style=\"font-weight: 600; white-space: nowrap\">{a}</div></div>",
                    self.count(t, v),
                    self.go(&format!("pf-fill{n} 1.3s soft"), t),
                )
            })
            .collect();
        Ok(css + &self.root("width: 100%; height: 14em; min-height: 10em; font-size: 5.4fu; display: flex; gap: 1.2em", &all))
    }

    fn ring(&self) -> Result<String, String> {
        let v = self.get("value").ok_or("needs value=\"72%\"")?;
        let told = self.told(&[v, self.get("of").unwrap_or("")]);
        let x = amount(v, told).ok_or(format!("value=\"{v}\" has no number"))?;
        let of = self.get("of").and_then(|v| amount(v, told)).unwrap_or(100.0);
        let k = (x / of).clamp(0.005, 1.0);
        let a = k * std::f64::consts::TAU;
        let arc = if k > 0.998 { "M50 8 A42 42 0 1 1 49.99 8".to_string() } else { format!("M50 8 A42 42 0 {} 1 {:.3} {:.3}", (k > 0.5) as u8, 50.0 + 42.0 * a.sin(), 50.0 - 42.0 * a.cos()) };
        let label = self.get("label").map_or(String::new(), |l| format!("<div {}font-size: 0.9em; font-weight: 600; text-align: center; line-height: 1.15\">{l}</div>", self.go("rise 0.6s", 0.5)));
        let inner = format!(
            "<svg decorative viewBox=\"0 0 100 100\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%; color: {ACCENT}\"><circle cx=\"50\" cy=\"50\" r=\"42\" fill=\"none\" stroke=\"#8a8a9a\" stroke-opacity=\"0.24\" stroke-width=\"11\"/><path d=\"{arc}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"11\" stroke-linecap=\"round\" {}\"/></svg><div{} style=\"font-size: 3em; line-height: 1; font-weight: 800; letter-spacing: -0.04em; font-variant-numeric: tabular-nums; white-space: nowrap\">{v}</div>{label}",
            self.go("draw 1.3s soft", 0.0),
            self.count(0.0, v)
        );
        Ok(self.root("position: relative; width: 13em; height: 13em; align-self: center; font-size: 5.8fu; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.3em; padding: 2.4em", &inner))
    }

    fn line(&self) -> Result<String, String> {
        let d = self.pairs("data")?;
        if d.len() < 2 {
            return Err("needs two values or more in data".into());
        }
        let (lo, hi) = d.iter().fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.2), a.1.max(x.2)));
        let low = if lo > hi * 0.5 { lo - (hi - lo) * 0.4 } else { 0.0 };
        let at = |i: usize| (4.0 + 88.0 * i as f64 / (d.len() - 1) as f64, 52.0 - 42.0 * (d[i].2 - low) / (hi - low).max(1e-9));
        let mut path = format!("M{:.2} {:.2}", at(0).0, at(0).1);
        for i in 1..d.len() {
            let ((a, b), (x, y)) = (at(i - 1), at(i));
            let m = (a + x) / 2.0;
            path += &format!(" C{m:.2} {b:.2} {m:.2} {y:.2} {x:.2} {y:.2}");
        }
        let (ex, ey) = at(d.len() - 1);
        let last = d[d.len() - 1];
        let names: String = d.iter().enumerate().filter(|(i, _)| d.len() <= 6 || *i == 0 || *i == d.len() - 1).map(|(_, x)| format!("<div>{}</div>", x.0)).collect();
        let inner = format!(
            "<div{} style=\"font-weight: 800; font-size: 2.6em; line-height: 1; letter-spacing: -0.03em; align-self: flex-end; font-variant-numeric: tabular-nums; white-space: nowrap\">{}</div><svg decorative viewBox=\"0 0 100 56\" style=\"width: 100%; color: {ACCENT}\"><path d=\"M4 53 H96 M4 33 H96 M4 13 H96\" fill=\"none\" stroke=\"#8a8a9a\" stroke-opacity=\"0.3\" stroke-width=\"0.4\"/><path d=\"{path} V53 H4 Z\" fill=\"currentColor\" fill-opacity=\"0.16\" {}\"/><path d=\"{path}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2.2\" stroke-linecap=\"round\" {}\"/><circle cx=\"{ex:.2}\" cy=\"{ey:.2}\" r=\"3.2\" fill=\"currentColor\" {}\"/></svg><div style=\"display: flex; justify-content: space-between; font-weight: 600; font-size: 0.85em; padding: 0px 6% 0px 2%\">{names}</div>",
            self.count(0.4, last.1),
            last.1,
            self.go("fade 0.8s", 1.0),
            self.go("draw 1.5s snap", 0.1),
            self.go("pop 0.5s spring", 1.4)
        );
        Ok(self.root("width: 100%; font-size: 5.2fu; display: flex; flex-direction: column; gap: 0.4em", &inner))
    }

    fn crowd(&self) -> Result<String, String> {
        let n = self.get("n").and_then(|v| v.parse::<usize>().ok()).filter(|n| (1..=200).contains(n)).ok_or("needs n=\"20\", from 1 to 200")?;
        let lit = self.get("lit").map_or(Ok(n), |v| v.parse::<usize>().map_err(|_| format!("lit=\"{v}\" is not a whole number")))?;
        let columns = self.get("columns").and_then(|v| v.parse::<usize>().ok()).filter(|c| *c > 0).unwrap_or(((n as f64 * 1.1).sqrt().ceil() as usize).max(1));
        let icon = self.get("icon").unwrap_or("user");
        let gap = (1.4 / lit.max(1) as f64).min(0.12);
        let all: String = (0..n)
            .map(|i| {
                let top = if i < lit { format!("<div {}position: absolute; inset: 0px\"><icon name=\"{icon}\" stroke-width=\"2.4\" style=\"width: 100%; color: {ACCENT}\"/></div>", self.go("pop 0.45s spring", 0.2 + i as f64 * gap)) } else { String::new() };
                format!("<div style=\"position: relative\"><icon name=\"{icon}\" style=\"width: 100%; opacity: 0.22\"/>{top}</div>")
            })
            .collect();
        Ok(self.root(&format!("width: 100%; display: grid; grid-template-columns: repeat({columns}, 1fr); gap: 3fu"), &all))
    }

    fn steps(&self) -> Result<String, String> {
        let l = self.list("items")?;
        let each = self.secs("each", 1.1)?;
        let n = self.n;
        let css = format!("<style>@keyframes pf-on{n} {{ from {{ background-color: {CARD}; color: {INK}; transform: scale(1) }} 50% {{ transform: scale(1.04) }} to {{ background-color: {ACCENT}; color: {ON}; transform: scale(1) }} }} @keyframes pf-dot{n} {{ from {{ background-color: {SOFT}; color: {INK} }} to {{ background-color: {ON}; color: {ACCENT} }} }} @keyframes pf-ink{n} {{ from {{ color: {INK} }} to {{ color: {ON} }} }}</style>");
        let all: String = l
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let t = 0.4 + i as f64 * each;
                format!("<div {}background: {CARD}; color: {INK}; display: flex; align-items: center; gap: 0.7em; padding: 0.7em 0.8em; border-radius: {ROUND}; box-shadow: {SHADE}\"><div {}width: 1.9em; height: 1.9em; flex-shrink: 0; border-radius: 50%; display: flex; align-items: center; justify-content: center; font-weight: 800; background: {SOFT}\">{}</div><div {}font-weight: 700; line-height: 1.15; letter-spacing: -0.01em; flex: 1\">{x}</div></div>", self.go(&format!("pf-on{n} 0.5s soft"), t), self.go(&format!("pf-dot{n} 0.4s soft"), t), i + 1, self.go(&format!("pf-ink{n} 0.5s soft"), t))
            })
            .collect();
        Ok(css + &self.root("width: 100%; font-size: 6fu; display: flex; flex-direction: column; gap: 0.55em", &all))
    }

    fn ticks(&self) -> Result<String, String> {
        let l = self.list("items")?;
        let each = self.secs("each", 0.6)?;
        let all: String = l
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let t = 0.2 + i as f64 * each;
                format!("<div style=\"display: flex; align-items: center; gap: 0.6em\"><svg decorative viewBox=\"0 0 24 24\" style=\"width: 1.7em; flex-shrink: 0; color: {ACCENT}\"><circle cx=\"12\" cy=\"12\" r=\"11\" fill=\"#8a8a9a\" fill-opacity=\"0.25\"/><circle cx=\"12\" cy=\"12\" r=\"11\" fill=\"currentColor\" {}\"/><path d=\"M7 12.6 L10.6 16 L17.2 8.8\" fill=\"none\" stroke=\"white\" stroke-width=\"2.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" {}\"/></svg><div {}font-weight: 700; line-height: 1.15; flex: 1\">{x}</div></div>", self.go("pop 0.45s spring", t), self.go("draw 0.35s", t + 0.18), self.go("from-left 0.5s", t - 0.15))
            })
            .collect();
        Ok(self.root("width: 100%; font-size: 6.6fu; display: flex; flex-direction: column; gap: 0.75em", &all))
    }

    fn reorder(&self) -> Result<String, String> {
        let d = self.pairs("items")?;
        let sort = self.secs("sort", 1.8)?;
        let mut to: Vec<usize> = (0..d.len()).collect();
        to.sort_by(|a, b| d[*a].2.total_cmp(&d[*b].2));
        let n = self.n;
        let (mut css, mut all) = (String::from("<style>"), String::new());
        for (place, i) in to.iter().enumerate() {
            let up = *i as f64 - place as f64;
            let (turn, side) = ([-3.0, 2.6, -2.0, 3.2][i % 4], [-0.5, 0.7, 0.3, -0.7][i % 4]);
            css += &format!("@keyframes pf-sort{n}-{place} {{ from {{ transform: translate({side}em, {:.0}%) translateY({:.2}em) rotate({turn}deg) }} to {{ transform: translate(0em, 0%) translateY(0em) rotate(0deg) }} }}", up * 100.0, up * 0.6);
            all += &format!(
                "<div {}background: {CARD}; color: {INK}; display: flex; align-items: center; justify-content: space-between; gap: 0.6em; height: 2.7em; padding: 0px 0.6em 0px 0.9em; border-radius: {ROUND}; box-shadow: {SHADE}\"><div style=\"font-weight: 700; line-height: 1.1; letter-spacing: -0.01em\">{}</div><div {}background: {ACCENT}; color: {ON}; font-weight: 800; font-size: 0.85em; padding: 0.35em 0.6em; border-radius: 0.5em; white-space: nowrap; font-variant-numeric: tabular-nums\">{}</div></div>",
                self.go(&format!("pf-sort{n}-{place} 0.8s snap"), sort + place as f64 * 0.08),
                d[*i].0,
                self.go("pop 0.45s spring", sort + 0.75 + place as f64 * 0.14),
                d[*i].1
            );
        }
        Ok(css + "</style>" + &self.root("width: 100%; max-width: 19em; font-size: 6fu; display: flex; flex-direction: column; gap: 0.6em", &all))
    }

    fn chat(&self) -> Result<String, String> {
        let each = self.secs("each", 1.1)?;
        let all: String = self
            .list("items")?
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let (who, say) = x.split_once(": ").unwrap_or(("them", x));
                let me = who.trim() == "me";
                let t = i as f64 * each;
                let (side, paint, corner, from) = if me { ("flex-end", format!("background: {ACCENT}; color: {ON}"), "1em 1em 0.25em 1em", "right bottom") } else { ("flex-start", format!("background: {CARD}; color: {INK}"), "1em 1em 1em 0.25em", "left bottom") };
                format!("<div {}transform-origin: {from}; align-self: {side}; max-width: 84%; {paint}; padding: 0.6em 0.85em; border-radius: {corner}; line-height: 1.25; font-weight: 600; box-shadow: {SHADE}\">{say}</div>", self.go("pop 0.45s spring", t))
            })
            .collect();
        Ok(self.root("width: 100%; font-size: 6fu; display: flex; flex-direction: column; gap: 0.55em", &all))
    }

    fn price(&self) -> Result<String, String> {
        let (a, b) = (self.get("from").ok_or("needs from=\"$12\"")?, self.get("to").ok_or("needs to=\"$9\"")?);
        let inner = format!("<div style=\"position: relative; font-size: 0.42em; font-weight: 700\"><div style=\"opacity: 0.65; white-space: nowrap\">{a}</div><div decorative {}position: absolute; left: -6%; top: 50%; width: 112%; height: 0.11em; border-radius: 1em; background: {ACCENT}; transform-origin: left center\"></div></div><div {}font-weight: 800; line-height: 1; letter-spacing: -0.05em; white-space: nowrap\">{b}</div>", self.go("stretch 0.35s snap", 0.6), self.go("pop 0.6s spring", 0.95));
        Ok(self.root("font-size: 34fu; display: flex; flex-direction: column; align-items: center; align-self: center; gap: 0.06em", &inner))
    }

    fn burst(&self) -> Result<String, String> {
        let n = self.get("n").and_then(|v| amount(v, None)).unwrap_or(48.0).clamp(6.0, 160.0) as usize;
        let hole = self.secs("hole", 30.0)?.clamp(0.0, 80.0);
        let colours: Vec<&str> = self.get("colors").map_or(vec!["var(--accent, inherit)", "inherit"], |c| c.split(',').map(str::trim).filter(|c| !c.is_empty()).collect());
        let at = self.get("at").unwrap_or("0s");
        let (mut css, mut all) = (String::new(), String::new());
        for i in 0..n {
            let r = |k: usize| (((i * 7 + k * 13) as f64 * 12.9898).sin() * 43758.5453).rem_euclid(1.0);
            let a = (i as f64 + r(1) * 0.8) / n as f64 * std::f64::consts::TAU;
            let far = hole + 28.0 + r(2) * 62.0;
            let (x0, y0, x1, y1) = (a.cos() * hole * 1.5, a.sin() * hole * 0.7, a.cos() * far * 1.15, a.sin() * far * 1.5);
            let turn = (r(3) - 0.5) * 900.0;
            let name = format!("pf-burst{}-{i}", self.n);
            css += &format!("@keyframes {name} {{ 0% {{ opacity: 0; transform: translate({x0:.1}px, {y0:.1}px) rotate(0deg) scale(0.3) }} 8% {{ opacity: 1 }} 45% {{ opacity: 1; transform: translate({x1:.1}px, {y1:.1}px) rotate({:.0}deg) scale(1) }} 100% {{ opacity: 0; transform: translate({:.1}px, {:.1}px) rotate({turn:.0}deg) scale(0.8) }} }} ", turn * 0.6, x1 * 1.06, y1 * 1.06 + 16.0 + r(4) * 22.0);
            let shape = match i % 3 {
                0 => "<rect x=\"-4.4\" y=\"-2.2\" width=\"8.8\" height=\"4.4\" rx=\"1\"",
                1 => "<circle r=\"3\"",
                _ => "<path d=\"M0 -5L1.4 -1.4L5 0L1.4 1.4L0 5L-1.4 1.4L-5 0L-1.4 -1.4Z\"",
            };
            all += &format!("<g style=\"color: {}\">{shape} fill=\"currentColor\" at=\"{at}\" style=\"animation: {name} {:.2}s cubic-bezier(0.1, 0.7, 0.3, 1) {:.2}s both\"/></g>", colours[i % colours.len()], 1.1 + r(5) * 0.6, r(6) * 0.12);
        }
        Ok(format!("<style>{css}</style>") + &self.root("position: absolute; inset: 0px", &format!("<svg decorative viewBox=\"-100 -100 200 200\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%\"><g>{all}</g></svg>")))
    }

    fn meter(&self) -> Result<String, String> {
        let n = self.get("n").and_then(|v| amount(v, None)).unwrap_or(24.0).clamp(3.0, 96.0) as usize;
        let band = self.get("of").unwrap_or("loud");
        if !["loud", "bass", "mid", "high"].contains(&band) {
            return Err(format!("of=\"{band}\" is not a part of the sound. Use loud, bass, mid or high"));
        }
        let body = match self.get("look").unwrap_or("bars") {
            "bars" => {
                let mid = (n as f64 - 1.0) / 2.0;
                let all: String = (0..n).map(|i| format!("<rect x=\"{}\" y=\"{{47 - 47*{band}(t - {d:.3})}}\" width=\"6\" height=\"{{6 + 94*{band}(t - {d:.3})}}\" rx=\"3\" fill=\"currentColor\"/>", i * 10 + 2, d = (i as f64 - mid).abs() * 0.035)).collect();
                format!("<svg decorative viewBox=\"0 0 {} 100\" style=\"width: 100%; color: var(--accent, inherit)\">{all}</svg>", n * 10)
            }
            "wave" => format!("<svg decorative viewBox=\"0 0 400 100\" style=\"width: 100%; color: var(--accent, inherit)\"><curve u=\"0 1\" x=\"400*u\" y=\"50 + 44*{band}(t - abs(u - 0.5)*0.5)*sin(u*{n} + t*6)\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"4\" stroke-linecap=\"round\"/></svg>"),
            "ring" => {
                let all: String = (0..n).map(|i| format!("<g transform=\"rotate({:.2})\"><rect x=\"-3\" y=\"{{-60 - 38*{band}(t - {d:.3})}}\" width=\"6\" height=\"{{8 + 38*{band}(t - {d:.3})}}\" rx=\"3\" fill=\"currentColor\"/></g>", i as f64 * 360.0 / n as f64, d = (i % 6) as f64 * 0.03)).collect();
                format!("<svg decorative viewBox=\"-100 -100 200 200\" style=\"width: 100%; color: var(--accent, inherit)\">{all}</svg>")
            }
            x => return Err(format!("look=\"{x}\" is not a look of meter. Use bars, wave or ring")),
        };
        Ok(self.root("width: 100%", &body))
    }

    fn solid(&self) -> Result<String, String> {
        let shape = self.get("shape").unwrap_or("box");
        let size: Vec<f64> = self.get("size").unwrap_or("1 1 1").split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let (w, h, d) = (*size.first().unwrap_or(&1.0), *size.get(1).or(size.first()).unwrap_or(&1.0), *size.get(2).or(size.first()).unwrap_or(&1.0));
        if size.is_empty() || [w, h, d].iter().any(|v| !(0.05..=20.0).contains(v)) {
            return Err("size takes one to three numbers, like size=\"1 2 1\" (wide, high, deep)".into());
        }
        let sides = |d: usize| self.get("sides").and_then(|v| amount(v, None)).map_or(d, |v| v as usize).clamp(3, 40);
        let mut v: Vec<[f64; 3]> = vec![];
        let mut faces: Vec<(Vec<usize>, usize)> = vec![];
        let stack = |n: usize, top: f64, low: f64, v: &mut Vec<[f64; 3]>, faces: &mut Vec<(Vec<usize>, usize)>| {
            let turn = if n == 4 { std::f64::consts::FRAC_PI_4 } else { 0.0 };
            let ring = |r: f64, y: f64, v: &mut Vec<[f64; 3]>| -> Vec<usize> {
                if r <= 0.0 {
                    v.push([0.0, y, 0.0]);
                    return vec![v.len() - 1; n];
                }
                (0..n).map(|i| {
                    let a = turn + std::f64::consts::TAU * i as f64 / n as f64;
                    v.push([r * w * a.cos(), y, r * d * a.sin()]);
                    v.len() - 1
                }).collect()
            };
            let (a, b) = (ring(top, h, v), ring(low, -h, v));
            for i in 0..n {
                let j = (i + 1) % n;
                let mut f = vec![a[i], a[j], b[j], b[i]];
                f.dedup();
                if f.first() == f.last() {
                    f.pop();
                }
                faces.push((f, i + 1));
            }
            if top > 0.0 {
                faces.push((a, 0));
            }
            if low > 0.0 {
                faces.push((b, 0));
            }
        };
        match shape {
            "box" | "cube" => stack(4, std::f64::consts::SQRT_2, std::f64::consts::SQRT_2, &mut v, &mut faces),
            "cylinder" => stack(sides(28), 1.0, 1.0, &mut v, &mut faces),
            "cone" => stack(sides(28), 0.0, 1.0, &mut v, &mut faces),
            "pyramid" => stack(sides(4), 0.0, if self.get("sides").is_some() { 1.0 } else { std::f64::consts::SQRT_2 }, &mut v, &mut faces),
            "prism" => stack(sides(6), 1.0, 1.0, &mut v, &mut faces),
            "gem" => {
                let n = sides(6);
                let ring: Vec<usize> = (0..n).map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    v.push([w * a.cos(), 0.0, d * a.sin()]);
                    v.len() - 1
                }).collect();
                v.push([0.0, h * 1.3, 0.0]);
                v.push([0.0, -h * 1.3, 0.0]);
                for i in 0..n {
                    faces.push((vec![v.len() - 2, ring[i], ring[(i + 1) % n]], i + 1));
                    faces.push((vec![v.len() - 1, ring[(i + 1) % n], ring[i]], i + 2));
                }
            }
            "ball" => {
                let (n, m) = (sides(16), 9usize);
                let at = |i: usize, j: usize| if j == 0 { 0 } else if j == m { 1 } else { 2 + (j - 1) * n + i % n };
                v.push([0.0, h, 0.0]);
                v.push([0.0, -h, 0.0]);
                for j in 1..m {
                    let b = std::f64::consts::PI * j as f64 / m as f64;
                    for i in 0..n {
                        let a = std::f64::consts::TAU * i as f64 / n as f64;
                        v.push([w * b.sin() * a.cos(), h * b.cos(), d * b.sin() * a.sin()]);
                    }
                }
                for j in 0..m {
                    for i in 0..n {
                        let mut f = vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                        f.dedup();
                        if f.first() == f.last() {
                            f.pop();
                        }
                        faces.push((f, i + 1));
                    }
                }
            }
            other => return Err(format!("shape=\"{other}\" is not known. Use box, ball, cylinder, cone, pyramid, prism or gem")),
        }
        let far = v.iter().map(|p| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()).fold(0.001, f64::max);
        v.iter_mut().for_each(|p| p.iter_mut().for_each(|c| *c /= far));
        let colors: Vec<&str> = self.get("colors").map_or(vec![], |c| c.split(',').map(str::trim).filter(|c| !c.is_empty()).collect());
        if colors.iter().any(|c| c.contains(['"', '<', '{'])) {
            return Err("colors takes colours with a comma between them, like colors=\"#f00, #fc0\"".into());
        }
        let spin = self.get("spin").filter(|s| !matches!(*s, "0" | "0s" | "none")).map(|_| self.secs("spin", 6.0)).transpose()?.filter(|s| s.abs() > 0.05);
        let (turn, tilt) = (self.get("turn").and_then(|v| amount(v, None)).unwrap_or(32.0), self.get("tilt").and_then(|v| amount(v, None)).unwrap_or(22.0));
        let formula = |k: &str, plain: String| self.get(k).map_or(Ok(plain), |f| if f.contains(['"', '<', '{', '}']) { Err(format!("{k} takes a formula of t, like {k}=\"t*90\"")) } else { Ok(f.to_string()) });
        let ry = formula("ry", spin.map_or(format!("{turn}"), |s| format!("{turn} + {:.4}*t", 360.0 / s)))?;
        let rx = formula("rx", format!("{tilt}"))?;
        let name = |i: usize| {
            let mut out = String::new();
            let mut k = i;
            loop {
                out.push((b'a' + (k % 26) as u8) as char);
                k /= 26;
                if k == 0 {
                    break out;
                }
            }
        };
        let light = [-0.45f64, 0.66, 0.6];
        let (deep, wide) = (4.2f64, 100.0 * 3.2 / 4.2);
        let mut lets = format!("<let pfa=\"({ry})*0.0174533\" pfb=\"({rx})*(-0.0174533)\" pfca=\"cos(pfa)\" pfsa=\"sin(pfa)\" pfcb=\"cos(pfb)\" pfsb=\"sin(pfb)\" /><let pfnx=\"pfca*({}) + pfsa*pfsb*({}) - pfsa*pfcb*({})\" pfny=\"pfcb*({}) + pfsb*({})\" pfnz=\"pfsa*({}) - pfca*pfsb*({}) + pfca*pfcb*({})\"/>", light[0], light[1], light[2], light[1], light[2], light[0], light[1], light[2]);
        for (i, p) in v.iter().enumerate() {
            let n = name(i);
            let (x, y, z) = (p[0], p[1], p[2]);
            lets += &format!("<let pfk{n}=\"{deep}/({deep} - (({:.4})*pfsa*pfcb + ({y:.4})*pfsb + ({z:.4})*pfca*pfcb))\" pfx{n}=\"{wide:.3}*pfk{n}*(({x:.4})*pfca + ({z:.4})*pfsa)\" pfy{n}=\"({:.3})*pfk{n}*(({x:.4})*pfsa*pfsb + ({y:.4})*pfcb - ({z:.4})*pfca*pfsb)\"/>", -x, -wide);
        }
        let mut out = String::new();
        for (k, (f, group)) in faces.iter().enumerate() {
            if f.len() < 3 {
                continue;
            }
            let mut n = [0.0f64; 3];
            let mut mid = [0.0f64; 3];
            for i in 0..f.len() {
                let (a, b) = (v[f[i]], v[f[(i + 1) % f.len()]]);
                n[0] += (a[1] - b[1]) * (a[2] + b[2]);
                n[1] += (a[2] - b[2]) * (a[0] + b[0]);
                n[2] += (a[0] - b[0]) * (a[1] + b[1]);
                (0..3).for_each(|c| mid[c] += a[c] / f.len() as f64);
            }
            let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            let out_side = if n[0] * mid[0] + n[1] * mid[1] + n[2] * mid[2] < 0.0 { -1.0 } else { 1.0 };
            n.iter_mut().for_each(|c| *c *= out_side / long);
            let order: Vec<usize> = if out_side < 0.0 { f.iter().rev().copied().collect() } else { f.clone() };
            let area: String = (0..order.len()).map(|i| {
                let (a, b) = (name(order[i]), name(order[(i + 1) % order.len()]));
                format!("pfx{a}*pfy{b} - pfx{b}*pfy{a}")
            }).collect::<Vec<_>>().join(" + ");
            let id = name(k);
            lets += &format!("<let pfv{id}=\"max(0, sign({area}))\" pfl{id}=\"clamp(0.5 + 0.5*(pfnx*({:.4}) + pfny*({:.4}) + pfnz*({:.4})), 0, 1)\"/>", n[0], n[1], n[2]);
            let d: String = order.iter().enumerate().map(|(i, p)| format!("{}{{pfx{n}}} {{pfy{n}}}", if i == 0 { "M" } else { "L" }, n = name(*p))).collect::<String>() + "Z";
            let color = if colors.is_empty() { "currentColor" } else { colors[group % colors.len()] };
            out += &format!("<path d=\"{d}\" fill=\"{color}\" stroke=\"{color}\" stroke-width=\"0.5\" stroke-linejoin=\"round\" opacity=\"{{pfv{id}}}\"/><path d=\"{d}\" fill=\"#000\" stroke=\"#000\" stroke-width=\"0.5\" stroke-linejoin=\"round\" opacity=\"{{pfv{id}*(1 - pfl{id})*0.5}}\"/><path d=\"{d}\" fill=\"#fff\" opacity=\"{{pfv{id}*max(0, pfl{id} - 0.82)*1.2}}\"/>");
        }
        let svg = format!("<svg viewBox=\"-115 -115 230 230\" {}width: 100%; color: {ACCENT}\">{lets}{out}</svg>", self.go("pop 0.6s spring", 0.0));
        Ok(self.root("width: 46fu", &svg))
    }

    fn stars(&self) -> Result<String, String> {
        let n = self.get("n").and_then(|v| amount(v, None)).unwrap_or(5.0).clamp(0.0, 10.0) as usize;
        let of = self.get("of").and_then(|v| amount(v, None)).unwrap_or(n.max(5) as f64) as usize;
        let d = "M12 1.8 L15.1 8.3 L22.2 9.2 L17 14.1 L18.3 21.2 L12 17.7 L5.7 21.2 L7 14.1 L1.8 9.2 L8.9 8.3 Z";
        let all: String = (0..of.min(10))
            .map(|i| {
                let top = if i < n { format!("<path d=\"{d}\" fill=\"currentColor\" stroke=\"currentColor\" stroke-width=\"1.4\" stroke-linejoin=\"round\" {}\"/>", self.go("pop 0.5s spring", 0.1 + i as f64 * 0.13)) } else { String::new() };
                format!("<svg decorative viewBox=\"0 0 24 24\" style=\"width: 1em; color: var(--star, #f5a623)\"><path d=\"{d}\" fill=\"#8a8a9a\" fill-opacity=\"0.28\"/>{top}</svg>")
            })
            .collect();
        Ok(self.root("font-size: 14fu; display: flex; gap: 0.14em", &all))
    }

    fn week(&self) -> Result<String, String> {
        let on = self.get("on").ok_or("needs on=\"Tue\"")?.to_lowercase();
        let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let mut k = 0;
        let all: String = days
            .iter()
            .map(|d| {
                let lit = on.contains(&d.to_lowercase());
                let top = if lit {
                    k += 1;
                    format!("<div {}position: absolute; inset: -0.12em; border-radius: 0.75em; background: {ACCENT}; color: {ON}; display: flex; align-items: center; justify-content: center; font-weight: 800; box-shadow: {SHADE}\">{d}</div>", self.go("pop 0.5s spring", 0.5 + k as f64 * 0.2))
                } else {
                    String::new()
                };
                let quiet = if lit { " decorative" } else { "" };
                format!("<div style=\"position: relative; flex: 1; height: 3.2em\"><div{quiet} style=\"position: absolute; inset: 0px; border-radius: 0.65em; background: {CARD}; color: {INK}; display: flex; align-items: center; justify-content: center; font-weight: 600\">{d}</div>{top}</div>")
            })
            .collect();
        Ok(self.root("width: 100%; font-size: 4.4fu; display: flex; gap: 0.35em", &all))
    }

    fn phone(&self) -> Result<String, String> {
        let inner = format!("<div decorative style=\"position: absolute; left: 50%; top: 0.75em; width: 5em; height: 1.35em; margin-left: -2.5em; border-radius: 1em; background: #0b0b10; z-index: 5\"></div><div style=\"position: relative; width: 100%; height: 100%; overflow: hidden; border-radius: 2.1em; background: {CARD}; color: {INK}; display: flex; flex-direction: column; gap: 0.7em; padding: 3em 1.1em 1.3em\">{}</div>", self.inner);
        Ok(self.root("position: relative; align-self: center; width: 19em; height: 36em; font-size: 4fu; flex-shrink: 0; padding: 0.45em; border-radius: 2.5em; background: linear-gradient(150deg, #3a3b47, #0f1016); box-shadow: 0px 1.6em 3.2em #00000052", &inner))
    }

    fn browser(&self) -> Result<String, String> {
        let dots: String = ["#ff5f57", "#febc2e", "#28c840"].iter().map(|c| format!("<div decorative style=\"width: 0.7em; height: 0.7em; border-radius: 50%; background: {c}\"></div>")).collect();
        let title = self.get("title").map_or(String::new(), |t| format!("<div style=\"margin-left: 0.8em; padding: 0.25em 1em; border-radius: 1em; background: #8a8a9a2b; font-size: 0.9em; font-weight: 500\">{t}</div>"));
        let inner = format!("<div style=\"display: flex; align-items: center; gap: 0.4em; padding: 0.7em 0.9em; border-bottom: 1px solid #8a8a9a3d\">{dots}{title}</div><div style=\"position: relative; flex: 1; overflow: hidden; display: flex; flex-direction: column; gap: 0.7em; padding: 1.1em\">{}</div>", self.inner);
        Ok(self.root(&format!("width: 100%; font-size: 4fu; display: flex; flex-direction: column; border-radius: 0.9em; overflow: hidden; background: {CARD}; color: {INK}; box-shadow: 0px 1.4em 3em #0000003d"), &inner))
    }

    fn backdrop(&self) -> Result<String, String> {
        let n = self.n;
        let hold = |inner: String, o: f64| format!("<div decorative style=\"position: absolute; inset: 0px; overflow: hidden; opacity: {o}; color: {ACCENT}; {}\">{inner}</div>", self.get("style").unwrap_or("").replace('"', "'"));
        let full = "position: absolute; left: 50%; top: 50%;";
        Ok(match self.get("look").unwrap_or("glow") {
            "rays" => {
                let rays: String = (0..12)
                    .map(|i| {
                        let p = |a: f64| (100.0 + 150.0 * a.to_radians().cos(), 100.0 + 150.0 * a.to_radians().sin());
                        let (a, b) = (p(i as f64 * 30.0), p(i as f64 * 30.0 + 15.0));
                        format!("<path d=\"M100 100 L{:.1} {:.1} L{:.1} {:.1} Z\" fill=\"currentColor\"/>", a.0, a.1, b.0, b.1)
                    })
                    .collect();
                format!("<style>@keyframes pf-turn{n} {{ from {{ transform: rotate(0deg) }} to {{ transform: rotate(30deg) }} }}</style>") + &hold(format!("<svg viewBox=\"0 0 200 200\" style=\"{full} width: 240vmax; height: 240vmax; margin: -120vmax 0px 0px -120vmax; animation: pf-turn{n} 12s linear infinite\">{rays}</svg>"), 0.16)
            }
            "rings" => {
                let rings: String = (1..=7).map(|i| format!("<circle cx=\"100\" cy=\"100\" r=\"{}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" style=\"animation: pf-ring{n} 3.4s ease-in-out -{:.1}s infinite alternate\"/>", i * 13, i as f64 * 0.5)).collect();
                format!("<style>@keyframes pf-ring{n} {{ from {{ transform: scale(0.94) }} to {{ transform: scale(1.06) }} }}</style>") + &hold(format!("<svg viewBox=\"0 0 200 200\" style=\"{full} width: 130vmax; height: 130vmax; margin: -65vmax 0px 0px -65vmax\">{rings}</svg>"), 0.28)
            }
            "dots" => {
                let dots: String = (0..15 * 15).map(|i| format!("<circle cx=\"{}\" cy=\"{}\" r=\"1.1\" fill=\"currentColor\"/>", i % 15 * 14 + 2, i / 15 * 14 + 2)).collect();
                format!("<style>@keyframes pf-drift{n} {{ from {{ transform: translate(0%, 0%) }} to {{ transform: translate(-7%, -7%) }} }}</style>") + &hold(format!("<svg viewBox=\"0 0 200 200\" style=\"{full} width: 120vmax; height: 120vmax; margin: -56vmax 0px 0px -56vmax; animation: pf-drift{n} 8s linear infinite\">{dots}</svg>"), 0.3)
            }
            "waves" => {
                let wave = "M0 20 Q25 6 50 20 T100 20 T150 20 T200 20 T250 20 T300 20 T350 20 T400 20 V100 H0 Z";
                let all: String = [(0.35, 58, 9.0), (0.5, 68, 7.0), (0.8, 78, 5.5)].iter().map(|(o, h, t)| format!("<svg viewBox=\"0 0 400 100\" style=\"position: absolute; left: 0px; top: {}vh; width: 260vmax; height: 65vmax; opacity: {o}; animation: pf-swell{n} {t}s linear infinite\"><path d=\"{wave}\" fill=\"currentColor\"/></svg>", h)).collect();
                format!("<style>@keyframes pf-swell{n} {{ from {{ transform: translateX(0%) }} to {{ transform: translateX(-25%) }} }}</style>") + &hold(all, 0.45)
            }
            "glow" => {
                let css = format!("<style>@keyframes pf-glow{n} {{ from {{ transform: translate(-12%, -8%) scale(0.9) }} to {{ transform: translate(14%, 12%) scale(1.15) }} }}</style>");
                css + &hold(format!("<div style=\"position: absolute; left: -30vmin; top: -30vmin; width: 150vmin; height: 150vmin; background: radial-gradient(circle, {ACCENT}, transparent 68%); animation: pf-glow{n} 5s ease-in-out infinite alternate\"></div><div style=\"position: absolute; right: -40vmin; bottom: -40vmin; width: 150vmin; height: 150vmin; background: radial-gradient(circle, var(--glow, {ACCENT}), transparent 68%); animation: pf-glow{n} 6s ease-in-out -5s infinite alternate\"></div>"), 0.5)
            }
            x => return Err(format!("look=\"{x}\" is not known. Use rays, rings, dots, glow or waves")),
        })
    }

    fn voice(&self) -> String {
        match self.get("font") {
            Some("film") => "font-style: normal".into(),
            Some(f) => format!("font-family: '{}'", f.replace(['\'', '"', ';'], "")),
            None => "font-family: 'Instrument Serif'; font-style: italic".into(),
        }
    }

    fn ending(&self) -> Result<String, String> {
        let name = self.get("name").ok_or("needs name=\"...\"")?;
        let own = self.inner.trim();
        let held = |inner: String, wide: &str| format!("<div {}width: {wide}; display: flex; justify-content: center\"><div style=\"width: 100%; display: flex; justify-content: center; animation: float 2.2s 0.7s ease-in-out infinite alternate\">{inner}</div></div>", if own.contains("join=\"#") { "style=\"".to_string() } else { self.go("pop 0.6s spring", 0.0) });
        let mark = if !own.is_empty() {
            held(own.to_string(), if self.wide { "40%" } else { "50vh; max-width: 100%" })
        } else {
            self.get("icon").map_or(String::new(), |i| held(format!("<icon name=\"{i}\" style=\"width: 6em; color: {ACCENT}; animation: draw 0.8s 0.25s both\"/>"), "6em"))
        };
        let rule = format!("<div decorative {}width: 30%; height: 0.2em; border-radius: 0.1em; background: {ACCENT}\"></div>", self.go("stretch 0.5s", 0.45));
        let line = self.get("line").map_or(String::new(), |l| format!("<div fit=\"1\" {}width: 100%; {}; font-size: 1.45em; text-align: center; line-height: 1.1\">{l}</div>", self.go("rise 0.6s", 0.6), self.voice()));
        let size = self.get("style").and_then(|s| s.split(';').find_map(|d| d.trim().strip_prefix("font-size:"))).and_then(|v| v.trim().strip_suffix("px")).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| *v > 0.0);
        if let Some(px) = size {
            return Ok(self.ending_at(px, own, name, &rule));
        }
        let words = format!("<div data-called fit=\"3\" {}width: 88%; text-align: center; font-size: 2.5em; font-weight: 800; line-height: 1.04; letter-spacing: -0.025em; text-wrap: balance\">{name}</div>{rule}{line}", if own.contains("join=\"#") { self.go("rise 0.35s", 0.42) } else { self.go("slam 0.5s", -0.2) });
        if self.wide && !own.is_empty() {
            let side = format!("{mark}<div style=\"width: 52%; display: flex; flex-direction: column; align-items: center; gap: 0.8em\">{words}</div>");
            return Ok(self.root("width: 100%; font-size: 6.6fu; display: flex; flex-direction: row; align-items: center; justify-content: center; gap: 1.2em", &side));
        }
        Ok(self.root("width: 100%; font-size: 6.6fu; display: flex; flex-direction: column; align-items: center; gap: 0.8em", &format!("{mark}{words}")))
    }

    fn ending_at(&self, px: f64, own: &str, name: &str, rule: &str) -> String {
        let joined = own.contains("join=\"#");
        let under = px * 0.42;
        let line = self.get("line").map(|l| format!("<div fit=\"1\" {}width: 100%; height: {:.0}px; {}; text-align: center; line-height: 1.1\">{l}</div>", self.go("rise 0.6s", 0.6), under * 1.12, self.voice()));
        let lines = if name.trim().contains(' ') && name.chars().count() as f64 * px * 0.5 > self.size.0 * if self.wide && !own.is_empty() { 0.44 } else { 0.82 } { 2.0 } else { 1.0 };
        let tall = px * 1.05 * lines;
        let called = format!("<div data-called fit=\"{lines}\" {}width: 100%; height: {tall:.0}px; text-align: center; font-weight: 800; line-height: 1.04; letter-spacing: -0.025em\">{name}</div>", if joined { self.go("rise 0.3s", 0.05) } else { self.go("slam 0.5s", -0.2) });
        let taken = tall + if line.is_some() { under * 1.12 } else { 0.0 };
        let words = format!("{called}{rule}{}", line.unwrap_or_default());
        let wide = self.wide && !own.is_empty();
        let mark = if own.is_empty() && self.get("icon").is_none() { String::new() } else {
            let inner = if own.is_empty() { format!("<icon name=\"{}\" style=\"width: 100%; color: {ACCENT}; animation: draw 0.8s 0.25s both\"/>", self.get("icon").unwrap_or("")) } else { own.to_string() };
            let (w, h) = self.size;
            let fu = (w / 100.0).min(h / 148.0);
            let room = if wide { w * 0.36 } else { (h - w * 0.18 - fu * 20.0 - taken).min(h * 0.5).min(w * 0.82).max(h * 0.12) };
            format!("<div {}width: {room:.0}px; display: flex; justify-content: center\"><div style=\"width: 100%; display: flex; justify-content: center; animation: float 2.2s 0.7s ease-in-out infinite alternate\">{inner}</div></div>", if joined { "style=\"".to_string() } else { self.go("pop 0.6s spring", 0.0) })
        };
        let all = if wide { format!("{mark}<div style=\"flex: 1; display: flex; flex-direction: column; align-items: center; gap: 0.8em\">{words}</div>") } else { format!("{mark}{words}") };
        let own = self.get("style").unwrap_or("").split(';').filter(|d| !d.trim().starts_with("font-size:") && !d.trim().is_empty()).collect::<Vec<_>>().join(";");
        self.base(&format!("width: 100%; font-size: 6.6fu; display: flex; flex-direction: {}; align-items: center; {}", if wide { "row" } else { "column" }, if wide { "justify-content: center; gap: 1.2em" } else { "gap: 0.8em" }), &all, &own)
    }

    fn row(&self) -> Result<String, String> {
        let (a, b) = self.inner.split_once("<next/>").or_else(|| self.inner.split_once("<next></next>")).ok_or("needs <next/> between its two sides")?;
        Ok(format!("<div class=\"pf-row\" style=\"{}\"><div class=\"pf-side\">{a}</div><div class=\"pf-side\">{b}</div></div>", self.get("style").unwrap_or("").replace('"', "'")))
    }

    fn funnel(&self) -> Result<String, String> {
        let d = self.pairs("data")?;
        if !(2..=5).contains(&d.len()) {
            return Err("takes 2 to 5 values in data".into());
        }
        let each = self.secs("each", 0.5)?;
        let k = d.len() as f64;
        let wide = |i: f64| 100.0 - 46.0 * (i / k).powf(0.85);
        let all: String = d
            .iter()
            .enumerate()
            .map(|(i, (name, v, _))| {
                let (a, b, last) = (wide(i as f64), wide(i as f64 + 0.94), i + 1 == d.len());
                let shape = format!("M{:.2} 0H{:.2}L{:.2} 30H{:.2}Z", 50.0 - a / 2.0, 50.0 + a / 2.0, 50.0 + b / 2.0, 50.0 - b / 2.0);
                let t = 0.3 + i as f64 * each;
                let tone = 0.38 + 0.62 * i as f64 / (k - 1.0);
                let words = if tone > 0.6 { ON } else { INK };
                format!("<div style=\"display: flex; align-items: center; gap: 0.6em\"><div{} style=\"width: 3.2em; font-size: 1.5em; font-weight: 800; letter-spacing: -0.04em; white-space: nowrap; font-variant-numeric: tabular-nums; animation: fade 0.2s {t:.2}s both{}\">{v}</div><div style=\"position: relative; flex: 1; height: 3.5em; display: flex; align-items: center; justify-content: center\"><svg decorative preserveaspectratio=\"none\" viewBox=\"0 0 100 30\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%\"><path d=\"{shape}\" fill=\"#8a8a9a\" opacity=\"0.16\"/></svg><svg decorative viewBox=\"0 0 100 30\" {}position: absolute; inset: 0px; width: 100%; height: 100%; color: {ACCENT}\"><path d=\"{shape}\" fill=\"currentColor\" opacity=\"{tone:.2}\"/></svg><div {}position: relative; font-weight: 700; color: {words}\">{name}</div></div></div>", self.count(t, v), if last { format!("; color: {ACCENT}") } else { String::new() }, self.go("wipe-down 0.45s soft", t).replace("wipe-down", &format!("pf-down{}", self.n)), self.go("fade 0.3s", t + 0.15))
            })
            .collect();
        let css = format!("<style>@keyframes pf-down{} {{ from {{ clip-path: inset(0% 0% 100% 0%) }} to {{ clip-path: inset(0% 0% 0% 0%) }} }}</style>", self.n);
        Ok(css + &self.root("width: 100%; font-size: 5.2fu; display: flex; flex-direction: column; gap: 0.28em", &all))
    }

    fn dial(&self) -> Result<String, String> {
        let v = self.get("value").ok_or("needs value=\"90\"")?;
        let n = amount(v, self.told(&[v])).map(|x| x.round() as usize).filter(|n| (2..=120).contains(n)).ok_or(format!("value=\"{v}\" must hold a number from 2 to 120"))?;
        let time = self.secs("time", 1.6)?;
        let names = if self.get("names").is_some() { self.list("names")? } else { vec![] };
        if !names.is_empty() && (names.len() != n || n > 12) {
            return Err(format!("names needs one name for each of the {n} steps, and 12 at most"));
        }
        let (mut low, mut top) = (String::new(), String::new());
        let turn = std::f64::consts::TAU / n as f64;
        let far = if names.is_empty() { 46.0 } else { 38.0 };
        for i in 0..n {
            let t = i as f64 / n as f64 * time;
            let d = if n <= 24 {
                let r = far - 5.0;
                let (a, b) = (turn * i as f64 + 0.035, turn * (i + 1) as f64 - 0.035);
                format!("M{:.2} {:.2}A{r} {r} 0 {} 1 {:.2} {:.2}", 50.0 + r * a.sin(), 50.0 - r * a.cos(), (b - a > std::f64::consts::PI) as u8, 50.0 + r * b.sin(), 50.0 - r * b.cos())
            } else {
                let a = turn * (i as f64 + 0.5);
                format!("M{:.2} {:.2}L{:.2} {:.2}", 50.0 + (far - 8.0) * a.sin(), 50.0 - (far - 8.0) * a.cos(), 50.0 + far * a.sin(), 50.0 - far * a.cos())
            };
            let w = if n <= 24 { "9".to_string() } else { format!("{:.2}\" stroke-linecap=\"round", (150.0 / n as f64).min(2.2)) };
            low += &format!("<path d=\"{d}\" stroke=\"#8a8a9a\" stroke-opacity=\"0.24\" stroke-width=\"{w}\"/>");
            top += &format!("<path d=\"{d}\" stroke=\"currentColor\" stroke-width=\"{w}\" {}\"/>", self.go(if n <= 24 { "draw 0.2s linear" } else { "fade 0.08s linear" }, t));
            if let Some(name) = names.get(i) {
                let a = turn * (i as f64 + 0.5);
                top += &format!("<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"middle\" font-size=\"4.6\" font-weight=\"700\" fill=\"currentColor\" {}\">{name}</text>", 50.0 + 45.0 * a.sin(), 50.0 - 45.0 * a.cos(), self.go("fade 0.2s", t + 0.05));
            }
        }
        let label = self.get("label").map_or(String::new(), |l| format!("<div {}font-size: 0.85em; font-weight: 600; line-height: 1.1; text-align: center\">{l}</div>", self.go("rise 0.5s", 0.1)));
        let unit = self.get("unit").map_or(String::new(), |l| format!("<div {}font-size: 1.35em; font-weight: 700; line-height: 1.1\">{l}</div>", self.go("rise 0.5s", 0.2)));
        let inner = format!("<svg decorative viewBox=\"0 0 100 100\" fill=\"none\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%; color: {ACCENT}\">{low}{top}</svg>{label}<div at=\"{}\" count-from=\"0\" count-duration=\"{time}s\" count-delay=\"0s\" count-ease=\"linear\" style=\"font-size: 4.6em; line-height: 1; font-weight: 800; letter-spacing: -0.05em; font-variant-numeric: tabular-nums; text-align: center; animation: pop 0.4s soft both; color: {ACCENT}\">{v}</div>{unit}", self.get("at").unwrap_or("0s"));
        Ok(self.root("position: relative; width: 16em; height: 16em; align-self: center; font-size: 5.2fu; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.22em; padding: 3.2em", &inner))
    }

    fn share(&self) -> Result<String, String> {
        let v = self.get("value").ok_or("needs value=\"30%\"")?;
        let k = amount(v, self.told(&[v])).map(|x| x / 100.0).filter(|k| (0.01..=0.99).contains(k)).ok_or(format!("value=\"{v}\" must be a percentage from 1% to 99%"))?;
        let names = if self.get("names").is_some() { self.list("names")? } else { vec![] };
        let n = self.get("n").map_or(Ok(if names.is_empty() { 12 } else { names.len() }), |v| v.parse::<usize>().map_err(|_| format!("n=\"{v}\" is not a whole number")))?;
        if !(1..=24).contains(&n) || !names.is_empty() && names.len() != n {
            return Err("takes n from 1 to 24, with one name for each column if there are names".into());
        }
        let all: String = (0..n)
            .map(|i| {
                let t = i as f64 * 0.05;
                let lit = 0.9 + i as f64 * 0.09;
                let name = names.get(i).map_or(String::new(), |x| format!("<div {}font-size: 0.8em; font-weight: 600; text-align: center; white-space: nowrap; margin-top: 0.5em\">{x}</div>", self.go("fade 0.3s", t + 0.2)));
                format!("<div style=\"flex: 1; height: 100%; display: flex; flex-direction: column\"><div decorative {}flex: 1; transform-origin: center bottom; display: flex; flex-direction: column; gap: 0.12em\"><div style=\"flex: {:.1}; background: {SOFT}; border-radius: 0.3em\"></div><div style=\"position: relative; flex: {:.1}; background: {SOFT}; border-radius: 0.3em\"><div {}position: absolute; inset: 0px; background: {ACCENT}; border-radius: 0.3em\"></div></div></div>{name}</div>", self.go("grow 0.5s soft", t), (1.0 - k) * 100.0, k * 100.0, self.go("pop 0.35s soft", lit))
            })
            .collect();
        Ok(self.root("width: 100%; height: 13em; font-size: 5fu; display: flex; align-items: stretch; gap: 0.32em", &all))
    }

    fn goal(&self) -> Result<String, String> {
        let (from, to) = (self.get("from").unwrap_or("0"), self.get("to").ok_or("needs to=\"$50\"")?);
        let told = self.told(&[from, to]);
        amount(to, told).ok_or(format!("to=\"{to}\" has no number"))?;
        let time = self.secs("time", 2.0)?;
        let at = self.get("at").unwrap_or("0s");
        let start = amount(from, told).unwrap_or(0.0);
        let label = self.get("label").unwrap_or("");
        let face = |ink: &str, number: String, bar: String, mark: &str, q: &str| format!("<div {q} style=\"font-weight: 600; opacity: 0.8; color: {ink}\">{label}</div><div {q} {number} color: {ink}\">{to}</div><div decorative style=\"position: relative; width: 100%; height: 0.62em; border-radius: 1em; background: #8a8a9a3d; margin-top: 0.5em; overflow: hidden\"><div {bar}position: absolute; inset: 0px; border-radius: 1em\"></div></div>{mark}");
        let big = "font-size: 3.4em; line-height: 1.1; font-weight: 800; letter-spacing: -0.05em; font-variant-numeric: tabular-nums; white-space: nowrap;";
        let first = face(INK, format!("at=\"{at}\"{} count-from=\"{start}\" count-duration=\"{time}s\" count-delay=\"0.2s\" count-ease=\"ease-in-out\" style=\"{big}", self.way()), format!("{}transform-origin: left center; background: {ACCENT}; ", self.go(&format!("stretch {time}s ease-in-out"), 0.2)), "", "");
        let check = format!("<div decorative {}position: absolute; right: 1em; top: 1em; width: 2.3em; height: 2.3em; border-radius: 50%; background: {ON}; display: flex; align-items: center; justify-content: center\"><icon name=\"check\" stroke-width=\"3\" style=\"width: 1.4em; color: {ACCENT}\"/></div>", self.go("pop 0.4s spring", time + 0.35));
        let second = face(ON, format!("style=\"{big}"), format!("style=\"background: {ON}; "), &check, "decorative");
        let pad = "display: flex; flex-direction: column; padding: 1em 1.1em 1.2em";
        let inner = format!("<div style=\"position: relative; {pad}; background: {CARD}; border-radius: {ROUND}; box-shadow: {SHADE}\">{first}</div><div {}position: absolute; inset: 0px; {pad}; background: {ACCENT}; border-radius: {ROUND}\">{second}</div>", self.go("fade 0.12s linear", time + 0.2));
        Ok(self.root("position: relative; width: 100%; font-size: 5.6fu", &inner))
    }

    fn swarm(&self) -> Result<String, String> {
        let n = self.get("n").map_or(Ok(120), |v| v.parse::<usize>().map_err(|_| format!("n=\"{v}\" is not a whole number")))?;
        let bad = self.get("bad").map_or(Ok(0), |v| v.parse::<usize>().map_err(|_| format!("bad=\"{v}\" is not a whole number")))?;
        if !(10..=260).contains(&n) || bad > n {
            return Err("takes n from 10 to 260, and bad of them at most".into());
        }
        let out = self.secs("out", 2.0)?;
        let hole = self.secs("hole", 38.0)?;
        let mark = match self.get("icon") {
            None | Some("cursor") => "M-3 -4V4.5L-0.8 2.6L0.7 6L2.2 5.3L0.7 2H3.3Z".to_string(),
            Some("dot") => "M-3 0a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z".into(),
            Some("person") => "M-1.9 -2.6a1.9 1.9 0 1 0 3.8 0a1.9 1.9 0 1 0 -3.8 0ZM-3.4 4.4C-3.4 0.4 3.4 0.4 3.4 4.4Z".into(),
            Some(x) => return Err(format!("icon=\"{x}\" is not known. Use cursor, dot or person")),
        };
        let (mut css, mut all) = (String::new(), String::new());
        let end: f64 = 104.0;
        let step = if bad == 0 { usize::MAX } else { (n as f64 / bad as f64).floor().max(1.0) as usize };
        for i in 0..n {
            let r = (hole * hole + (end * end - hole * hole) * (i as f64 + 0.5) / n as f64).sqrt();
            let a = i as f64 * 2.39996;
            let (x, y) = (r * a.cos(), r * a.sin());
            let wrong = i % step == 0 && i / step < bad;
            let t = 0.02 + r / end * 0.45;
            let enter = self.go("pop 0.45s soft", t);
            if wrong {
                let name = format!("pf-out{}-{i}", self.n);
                css += &format!("@keyframes {name} {{ from {{ opacity: 1; transform: translate(0px, 0px) rotate(0deg) }} to {{ opacity: 0; transform: translate({:.1}px, {:.1}px) rotate(160deg) }} }} ", x / r * 45.0, y / r * 45.0);
                all += &format!("<g transform=\"translate({x:.1} {y:.1})\"><path d=\"{mark}\" fill=\"currentColor\" {}\"/><g style=\"color: var(--bad, #ff8a9b); animation: {name} 0.7s ease-in {:.2}s both\" at=\"{}\"><path d=\"{mark}\" fill=\"currentColor\" {}\"/></g></g>", enter.trim_end_matches("; ").replace("both", &format!("both, fade 0.01s {:.2}s reverse both", out * 0.5)), out + (i % 7) as f64 * 0.05, self.get("at").unwrap_or("0s"), self.go("fade 0.2s", out * 0.5));
            } else {
                all += &format!("<path transform=\"translate({x:.1} {y:.1})\" d=\"{mark}\" fill=\"currentColor\" fill-opacity=\"{:.2}\" {enter}\"/>", 0.55 + 0.45 * ((i * 7 % 10) as f64 / 10.0));
            }
        }
        let view = if self.wide { "-100 -56.25 200 112.5" } else { "-56.25 -100 112.5 200" };
        Ok(format!("<style>{css}</style>") + &self.root("position: absolute; inset: 0px", &format!("<svg decorative viewBox=\"{view}\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%; animation: pf-turn{n}z 1s\"><g>{all}</g></svg>", n = self.n)).replace(&format!("; animation: pf-turn{}z 1s", self.n), ""))
    }

    fn make(&self, name: &str) -> Result<String, String> {
        match name {
            "bars" => self.bars(),
            "levels" => self.levels(),
            "ring" => self.ring(),
            "trend" => self.line(),
            "crowd" => self.crowd(),
            "steps" => self.steps(),
            "ticks" => self.ticks(),
            "reorder" => self.reorder(),
            "chat" => self.chat(),
            "price" => self.price(),
            "stars" => self.stars(),
            "solid" => self.solid(),
            "meter" => self.meter(),
            "burst" => self.burst(),
            "week" => self.week(),
            "phone" => self.phone(),
            "browser" => self.browser(),
            "backdrop" => self.backdrop(),
            "ending" => self.ending(),
            "row" => self.row(),
            "funnel" => self.funnel(),
            "dial" => self.dial(),
            "share" => self.share(),
            "goal" => self.goal(),
            "swarm" => self.swarm(),
            _ => Err("is not a part. See: postyframes parts".into()),
        }
    }
}

pub fn tag_end(s: &str) -> Option<usize> {
    let mut q = None;
    s.char_indices().find(|(_, c)| {
        match q {
            Some(x) if x == *c => q = None,
            None if matches!(c, '"' | '\'') => q = Some(*c),
            _ => {}
        }
        *c == '>' && q.is_none()
    }).map(|x| x.0)
}

fn traced(h: &str, mark: &str) -> String {
    let at = h.find('<').and_then(|i| h[i + 1..].find(|c: char| !c.is_ascii_alphanumeric() && c != '-').map(|k| i + 1 + k));
    at.map_or(h.to_string(), |i| format!("{} data-src=\"{mark}\"{}", &h[..i], &h[i..]))
}

fn second(value: &str) -> Option<&str> {
    let b = value.as_bytes();
    let i = (1..b.len()).find(|i| matches!(b[*i], b',' | b';') && b[i - 1].is_ascii_digit() && b.get(i + 1).is_some_and(u8::is_ascii_whitespace) && value[i + 1..].trim_start().starts_with(|c: char| c.is_ascii_digit()))?;
    Some(value[..i].trim())
}

pub fn doubled(src: &str) -> Vec<(String, String)> {
    let (mut out, mut rest) = (vec![], src);
    while let Some(i) = rest.find('<') {
        let tail = &rest[i + 1..];
        let skip = if tail.starts_with("style") { tail.find("</style>") } else if tail.starts_with("!--") { tail.find("-->") } else { None };
        if let Some(k) = skip {
            rest = &tail[k..];
            continue;
        }
        let name = &tail[..tail.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(tail.len())];
        let Some(end) = ["bars", "levels", "trend", "funnel"].contains(&name).then(|| tag_end(tail)).flatten() else {
            rest = tail;
            continue;
        };
        for (who, value) in attrs(&tail[name.len()..end]).get("data").into_iter().flat_map(|d| d.split('|')).filter_map(|x| x.split_once(": ")) {
            if let Some(first) = second(value.trim()) {
                out.push((format!("<{name}>"), format!("\"{}: {}\" has two numbers, but <{name}> draws one for each name: only {first} is drawn, and both are written beside it. Give each number its own name, like \"{} before: … | {} after: …\", or use two <{name}>", who.trim(), value.trim(), who.trim(), who.trim())));
            }
        }
        rest = &tail[end..];
    }
    out
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>, n: &mut usize, wide: bool) -> String {
    let film = src.find("<film").and_then(|i| tag_end(&src[i + 1..]).map(|e| attrs(&src[i + 5..i + 1 + e])));
    let side = |k: &str, or: f64| film.as_ref().and_then(|a| a.get(k)).and_then(|v| v.trim_end_matches("px").parse().ok()).unwrap_or(or);
    figures::UNCLEAR.with_borrow_mut(Vec::clear);
    let tongue = figures::of_film(src);
    grow(src, bad, n, wide, (side("width", 1080.0), side("height", 1920.0)), tongue)
}

fn grow(src: &str, bad: &mut Vec<(String, String)>, n: &mut usize, wide: bool, size: (f64, f64), side: Option<Side>) -> String {
    let mut out = String::with_capacity(src.len() * 2);
    let mut rest = src;
    while let Some(i) = rest.find('<') {
        let tail = &rest[i + 1..];
        let name = &tail[..tail.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(tail.len())];
        let skip = if tail.starts_with("style") { tail.find("</style>") } else if tail.starts_with("!--") { tail.find("-->") } else { None };
        if let Some(k) = skip {
            out.push_str(&rest[..i + 1 + k]);
            rest = &tail[k..];
            continue;
        }
        let Some(end) = NAMES.contains(&name).then(|| tag_end(tail)).flatten() else {
            out.push_str(&rest[..=i]);
            rest = tail;
            continue;
        };
        out.push_str(&rest[..i]);
        let head = tail[name.len()..end].trim_end();
        let closed = head.ends_with('/');
        let body = &tail[end + 1..];
        let shut = format!("</{name}>");
        let (inner, after) = if closed { ("", body) } else { body.find(&shut).map_or(("", body), |k| (&body[..k], &body[k + shut.len()..])) };
        let lines = tail[..end].matches('\n').count();
        let inside = grow(inner, bad, n, wide, size, side);
        *n += 1;
        let part = Part { a: attrs(head.trim_end_matches('/')), inner: &inside, n: *n, wide, size, side, sure: Cell::new(None) };
        match part.make(name) {
            Ok(h) => {
                part.unclear(name);
                out += &part.a.get("data-src").map_or(h.clone(), |m| traced(&h, m));
            }
            Err(m) => bad.push((format!("<{name}>"), m)),
        }
        out.push_str(&"\n".repeat(lines));
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_numbers_for_one_name_are_seen() {
        for (value, first) in [("620, 410", Some("620")), ("$1,250, 900", Some("$1,250")), ("12; 14", Some("12"))] {
            assert_eq!(super::second(value), first, "{value}");
        }
        for value in ["5,900", "1,250.50", "12 km", "90 litres, cold", "9:30", "3, about", "é, 4", ""] {
            assert_eq!(super::second(value), None, "{value}");
        }
    }

    #[test]
    fn values_are_read() {
        assert_eq!(super::attrs(" a=\"x > y\" b='2' c").len(), 3);
    }
}
