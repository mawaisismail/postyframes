use crate::bodies::{Body, Q, RATE, V, add, cross, len, mul, rot, spun, sub, unit};
use crate::formula::{self, Names, Now};
use crate::exact;
use crate::rules::{EARTH, Hold, Law, Link, Motor, Net, Rule, Tie};

const READY: &str = include_str!("../assets/moves.txt");
const WORDS: [&str; 12] = ["step", "points", "keep", "bend", "fill", "pin", "hinge", "slide", "motor", "wind", "drag", "touch"];

#[derive(Clone, Debug, Default)]
pub struct Kind {
    pub name: String,
    pub also: Vec<String>,
    pub values: Vec<(String, String)>,
    pub note: String,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub word: String,
    pub args: Vec<String>,
    keys: Vec<(String, String)>,
    text: String,
}

pub fn kinds(text: &str) -> Vec<Kind> {
    let mut out: Vec<Kind> = vec![];
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(h) = l.strip_prefix("= ") {
            let (name, also) = h.split_once('|').unwrap_or((h, ""));
            out.push(Kind { name: name.trim().into(), also: also.split_whitespace().map(str::to_string).collect(), ..Default::default() });
        } else if let Some(k) = out.last_mut() {
            if let Some(v) = l.strip_prefix("values:") {
                k.values = pairs(v).0;
            } else if let Some(v) = l.strip_prefix("note:") {
                k.note = v.trim().into();
            } else {
                k.lines.push(l.into());
            }
        }
    }
    out
}

pub fn ready() -> Vec<Kind> {
    kinds(READY)
}

pub fn own(name: &str, values: Option<&str>, text: &str) -> Result<Kind, String> {
    let lines: Vec<String> = text.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
    if lines.is_empty() {
        return Err(format!("<moves name=\"{name}\"> is empty. Write its rules, one on a line, like: hinge it at=0 0.5 0 axis=0 0 1"));
    }
    Ok(Kind { name: name.into(), values: pairs(values.unwrap_or("")).0, lines, ..Default::default() })
}

pub fn all(e: scraper::ElementRef) -> Result<Vec<Kind>, String> {
    let top = e.ancestors().last().and_then(|n| n.children().find_map(scraper::ElementRef::wrap)).unwrap_or(e);
    top.descendants().filter_map(scraper::ElementRef::wrap).filter(|x| x.value().name() == "moves").map(|x| {
        let name = x.value().attr("name").map(str::trim).filter(|n| !n.is_empty() && !n.contains(' ')).ok_or("<moves> needs a name of one word, like <moves name=\"metronome\">hinge it at=0 -0.5 0 axis=0 0 1</moves>")?;
        own(name, x.value().attr("values"), &x.text().collect::<String>())
    }).collect()
}

fn pairs(v: &str) -> (Vec<(String, String)>, Vec<String>) {
    let (mut keys, mut args): (Vec<(String, String)>, Vec<String>) = (vec![], vec![]);
    let mut deep = 0i32;
    for w in v.split_whitespace() {
        let key = (deep == 0).then(|| w.split_once('=')).flatten().filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        match (key, keys.last_mut()) {
            (Some((k, x)), _) => keys.push((k.into(), x.into())),
            (None, Some(l)) => {
                l.1.push(' ');
                l.1.push_str(w);
            }
            (None, None) => args.push(w.into()),
        }
        deep += w.matches(['{', '(']).count() as i32 - w.matches(['}', ')']).count() as i32;
    }
    (keys, args)
}

fn list(all: &[String]) -> String {
    all.join(", ")
}

pub fn read(spec: &str, own: &[Kind]) -> Result<(String, Vec<Line>), String> {
    let (given, args) = pairs(spec);
    let name = args.first().ok_or("moves=\"\" needs the name of a movement, like moves=\"door\"")?;
    let all = ready();
    let kind = own.iter().chain(&all).find(|k| k.name == *name).or_else(|| all.iter().find(|k| k.also.contains(name))).ok_or_else(|| format!("moves=\"{name}\" is not known. There are: {}. Or write your own: <moves name=\"{name}\">hinge it at=0 0.5 0 axis=0 0 1</moves>", list(&own.iter().chain(&all).map(|k| k.name.clone()).collect::<Vec<_>>())))?;
    if let Some(a) = args.get(1) {
        return Err(format!("moves=\"{spec}\": \"{a}\" has no name. Write values as name=value, one of: {}", list(&kind.values.iter().map(|v| v.0.clone()).collect::<Vec<_>>())));
    }
    if let Some((k, _)) = given.iter().find(|(k, _)| !kind.values.iter().any(|v| v.0 == *k)) {
        let names: Vec<String> = kind.values.iter().map(|v| v.0.clone()).collect();
        return Err(format!("moves=\"{name}\" has no value {k}. It takes {}", if names.is_empty() { "none".into() } else { list(&names) }));
    }
    let mut values = kind.values.clone();
    for (k, v) in given {
        values.iter_mut().filter(|x| x.0 == k).for_each(|x| x.1 = v.clone());
    }
    values.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    let mut lines = vec![];
    for l in &kind.lines {
        let mut text = l.clone();
        let mut empty = false;
        for (k, v) in &values {
            let tag = format!("@{k}");
            if text.contains(&tag) {
                empty |= v.is_empty() && (text.contains(&format!("to={tag}")) || text.contains(&format!("speed={tag}")));
                text = text.replace(&tag, v);
            }
        }
        if let Some(k) = text.split('@').nth(1) {
            return Err(format!("moves=\"{name}\": \"{l}\" uses @{}, which is not in its values", k.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("")));
        }
        if empty {
            continue;
        }
        let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((&text, ""));
        if !WORDS.contains(&word) {
            return Err(format!("moves=\"{name}\": \"{word}\" is no rule. Rules are {}", WORDS.join(", ")));
        }
        let (keys, args) = pairs(rest);
        lines.push(Line { word: word.into(), args, keys: keys.into_iter().filter(|k| !k.1.is_empty()).collect(), text: text.clone() });
    }
    Ok((kind.name.clone(), lines))
}

impl Line {
    fn get(&self, k: &str) -> Option<&str> {
        self.keys.iter().find(|x| x.0 == k).map(|x| x.1.as_str())
    }

    fn only(&self, all: &[&str]) -> Result<(), String> {
        match self.keys.iter().find(|k| !all.contains(&k.0.as_str())) {
            Some(k) => Err(format!("\"{}\": {} has no {}. It takes {}", self.text, self.word, k.0, all.join(", "))),
            None => Ok(()),
        }
    }

    fn sum(&self, v: &str) -> Result<f64, String> {
        let inner = v.trim().trim_end_matches('s').trim_start_matches('{').trim_end_matches('}');
        formula::read(inner, &Names::new(), false).map(|e| e.at(&Now { t: 0.0, u: 0.0, slots: &[] })).map_err(|_| format!("\"{}\": \"{v}\" is not a number", self.text))
    }

    fn num(&self, k: &str, usual: f64) -> Result<f64, String> {
        self.get(k).map_or(Ok(usual), |v| self.sum(v))
    }

    fn three(&self, v: &str) -> Result<V, String> {
        let mut out = vec![];
        let (mut deep, mut word) = (0i32, String::new());
        for c in v.chars().chain([' ']) {
            deep += (c == '{' || c == '(') as i32 - (c == '}' || c == ')') as i32;
            if c.is_whitespace() && deep == 0 {
                if !word.is_empty() {
                    out.push(self.sum(&word)?);
                    word.clear();
                }
            } else {
                word.push(c);
            }
        }
        match out[..] {
            [a, b, c] => Ok([a, b, c]),
            [a, b] => Ok([a, b, 0.0]),
            _ => Err(format!("\"{}\": \"{v}\" should be three numbers, x y z", self.text)),
        }
    }

    fn soft(&self, usual: f64) -> Result<f64, String> {
        let v = self.num("soft", usual)?;
        if (0.0..=1.0).contains(&v) { Ok(v) } else { Err(format!("\"{}\": soft goes from 0 (stiff) to 1 (gives way by its own size)", self.text)) }
    }
}

pub struct Site<'a> {
    pub flat: bool,
    pub unit: f64,
    pub find: &'a dyn Fn(&str) -> Option<usize>,
    pub bodies: &'a [Body],
    pub long: f64,
}

impl Site<'_> {
    fn hold(&self, b: usize, at: V) -> Hold {
        let b0 = &self.bodies[b];
        Hold::Body(b, if b0.fixed { at } else { sub(at, b0.rest) })
    }

    fn bounds(&self, b: usize) -> (V, V) {
        let b = &self.bodies[b];
        let (lo, hi) = b.parts.iter().map(|p| p.reach()).fold(([f64::MAX; 3], [f64::MIN; 3]), |a, b| ([0, 1, 2].map(|i| a.0[i].min(b.0[i])), [0, 1, 2].map(|i| a.1[i].max(b.1[i]))));
        let at = if b.fixed { [0.0; 3] } else { b.rest };
        (add(at, lo), add(at, hi))
    }

    fn thing(&self, id: &str, line: &Line) -> Result<usize, String> {
        (self.find)(id).ok_or(format!("\"{}\": there is nothing solid called {id} here", line.text))
    }
}

fn ahead(d: &[(V, Q, bool)]) -> Option<V> {
    let far = d.iter().map(|p| { let d = sub(p.0, d[0].0); [d[0], 0.0, d[2]] }).fold([0.0; 3], |a, b| if len(b) > len(a) { b } else { a });
    (len(far) > 0.02).then(|| unit(far))
}

pub struct Walk {
    pub on: String,
    pub drive: Vec<(V, Q, bool)>,
    pub beat: f64,
    pub steps: Vec<(f64, f64, V)>,
}

pub struct Leg {
    pub hip: V,
    pub ankle: V,
    pub foot: usize,
}

pub fn dips(on: &[(V, Q, bool)], legs: &[Leg], bodies: &[Body]) -> Vec<f64> {
    let need: Vec<f64> = on.iter().enumerate().map(|(k, (p, q, _))| {
        legs.iter().filter_map(|l| {
            let d = bodies[l.foot].drive.as_ref()?;
            let (at, turn, _) = d[k.min(d.len() - 1)];
            let long = len(sub(l.hip, l.ankle)) * 0.985;
            let gap = sub(add(*p, rot(*q, l.hip)), add(at, rot(turn, sub(l.ankle, bodies[l.foot].rest))));
            let wide = exact::hypot(gap[0], gap[2]).min(long * 0.95);
            Some(gap[1] - (long * long - wide * wide).sqrt())
        }).fold(0.0, f64::max)
    }).collect();
    let near = (RATE * 0.1) as usize;
    let around = |v: &[f64], f: &dyn Fn(&[f64]) -> f64| -> Vec<f64> { (0..v.len()).map(|k| f(&v[k.saturating_sub(near)..(k + near + 1).min(v.len())])).collect() };
    let most = around(&need, &|v| v.iter().copied().fold(0.0, f64::max));
    around(&most, &|v| v.iter().sum::<f64>() / v.len() as f64)
}

const DOWN: f64 = 0.6;

pub fn walk(l: &Line, it: usize, site: &Site) -> Result<Walk, String> {
    l.only(&["side", "beat", "lift"])?;
    let id = l.args.get(1).filter(|a| a.starts_with('#')).ok_or_else(|| format!("\"{}\": say under what it walks, on=#body", l.text))?;
    let on = site.thing(id, l)?;
    let still = || format!("{id} does not move, so a foot has nowhere to step. Move it with a formula, like pos=\"{{-3 + 1.2*t}} 1 0\"");
    let d = site.bodies[on].drive.as_ref().filter(|d| d.len() > 2).ok_or_else(still)?;
    let (low, high) = site.bounds(on);
    let mid = mul(add(low, high), 0.5);
    let (sole, _) = site.bounds(it);
    let rest = site.bodies[it].rest;
    let end = d.len() - 1;
    let pose = |t: f64| -> (V, f64) {
        let x = t * RATE;
        let (p, q, _) = d[(x.max(0.0) as usize).min(end)];
        let at = add(p, rot(q, mid));
        let past = (x - end as f64).max(0.0);
        let last = sub(add(d[end].0, rot(d[end].1, mid)), add(d[end - 1].0, rot(d[end - 1].1, mid)));
        let f = rot(q, [1.0, 0.0, 0.0]);
        (add(at, mul(last, past)), if site.flat { 0.0 } else { exact::atan2(-f[2], f[0]) })
    };
    let yaw = |a: f64| -> Q { let (s, c) = exact::sin_cos(a / 2.0); [0.0, s, 0.0, c] };
    let level = |v: V| [v[0], 0.0, v[2]];
    let wide = RATE as usize / 5;
    let fast = (0..end.saturating_sub(wide)).map(|k| len(level(sub(pose((k + wide) as f64 / RATE).0, pose(k as f64 / RATE).0))) * 5.0).fold(0.0, f64::max);
    if fast < 0.02 {
        return Err(still());
    }
    let tall = (low[1] - sole[1]).max(0.1 * (high[1] - sole[1])).max(1e-3);
    let usual = 2.0 * fast / (1.9 * tall * exact::pow(fast * fast / (EARTH * tall), 0.3));
    let beat = l.num("beat", usual.clamp(0.8, 5.0))?;
    if !(0.2..=12.0).contains(&beat) {
        return Err(format!("\"{}\": beat is steps a second, 0.2 to 12", l.text));
    }
    let lift = l.num("lift", 0.16 * tall * site.unit)? / site.unit;
    let phase = if l.num("side", 1.0)? < 0.0 { 0.5 } else { 0.0 };
    let round = 2.0 / beat;
    let plant = |k: f64| -> (V, f64) {
        let (at, a) = pose((k + phase + DOWN / 2.0) * round);
        let off = rot(yaw(a), sub(rest, mid));
        ([at[0] + off[0], rest[1], at[2] + off[2]], a)
    };
    let mut steps: Vec<(f64, f64, V)> = vec![];
    let drive = (0..=end).map(|s| {
        let x = s as f64 / RATE / round - phase;
        let k = x.floor();
        let part = x - k;
        let (from, a) = plant(k);
        if part < DOWN {
            if steps.last().is_none_or(|l| len(sub(l.2, from)) > 1e-9) {
                steps.push((s as f64 / RATE, s as f64 / RATE, from));
            } else if let Some(l) = steps.last_mut() {
                l.1 = s as f64 / RATE;
            }
            return (from, yaw(a), d[s].2);
        }
        let (to, b) = plant(k + 1.0);
        let u = (part - DOWN) / (1.0 - DOWN);
        let way = sub(to, from);
        let much = (len(way) / (0.25 * tall)).min(1.0);
        let ease = u * u * (3.0 - 2.0 * u);
        let mut at = add(from, mul(way, ease));
        at[1] += lift * much * 16.0 * u * u * (1.0 - u) * (1.0 - u);
        let turn = b - a - ((b - a) / std::f64::consts::TAU).round() * std::f64::consts::TAU;
        let q = yaw(a + turn * ease);
        if len(way) < 1e-6 {
            return (at, q, d[s].2);
        }
        let side = cross([0.0, 1.0, 0.0], unit(way));
        let (s1, c1) = exact::sin_cos(0.2 * much * exact::sin(u * std::f64::consts::TAU));
        (at, spun([side[0] * s1, side[1] * s1, side[2] * s1, c1], q), d[s].2)
    }).collect();
    Ok(Walk { on: id.clone(), drive, beat, steps })
}

pub fn joints(lines: &[Line], it: usize, site: &Site) -> Result<Vec<Rule>, String> {
    let mut out: Vec<Rule> = vec![];
    let b = &site.bodies[it];
    let (lo, hi) = site.bounds(it);
    let (mid, wide) = (mul(add(lo, hi), 0.5), sub(hi, lo));
    let size = wide.iter().copied().fold(0.0, f64::max).max(1e-6);
    let pull = b.mass * EARTH;
    for l in lines {
        let two = |keys: &[&str]| -> Result<(Hold, Hold, V), String> {
            let mut all = vec!["at", "soft", "damp", "break", "from", "until"];
            all.extend(keys);
            l.only(&all)?;
            if l.args.first().is_none_or(|a| a != "it") {
                return Err(format!("\"{}\": say what it holds, {} it", l.text, l.word));
            }
            let at = l.get("at").map_or(Ok([0.0; 3]), |v| l.three(v))?;
            let mut at = [0, 1, 2].map(|i| mid[i] + at[i] * wide[i]);
            if site.flat {
                at[2] = 0.0;
            }
            let other = match l.args.get(1) {
                Some(id) if id.starts_with('#') => site.hold(site.thing(id, l)?, at),
                Some(x) => return Err(format!("\"{}\": \"{x}\" should be the id of another thing, like #base", l.text)),
                None => Hold::World(at),
            };
            Ok((other, site.hold(it, at), at))
        };
        let axis = || -> Result<V, String> {
            if l.get("axis") == Some("walk") {
                let ids = lines.iter().flat_map(|l| &l.args).filter(|a| a.starts_with('#')).filter_map(|a| (site.find)(a));
                let way = ids.filter_map(|b| site.bodies[b].drive.as_ref().and_then(|d| ahead(d))).next().unwrap_or([1.0, 0.0, 0.0]);
                return Ok(if site.flat { [0.0, 0.0, -1.0] } else { cross([0.0, 1.0, 0.0], way) });
            }
            let v = l.get("axis").map_or(Ok(if site.flat || l.word == "slide" { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] }), |v| l.three(v))?;
            let v = if l.word == "slide" && l.get("axis").is_none() { [0.0, 1.0, 0.0] } else { v };
            if len(v) < 1e-9 {
                return Err(format!("\"{}\": axis can't be 0 0 0", l.text));
            }
            Ok(if site.flat && l.word != "slide" { [0.0, 0.0, -1.0] } else { unit(v) })
        };
        let springs = || -> Result<Option<(f64, f64)>, String> {
            let Some(swings) = l.get("swings").map(|v| l.sum(v)).transpose()? else { return Ok(None) };
            let calm = l.num("calm", 1.0)?;
            if !(0.2..=12.0).contains(&swings) || !(0.1..=20.0).contains(&calm) {
                return Err(format!("\"{}\": swings is how often it swings in a second, 0.2 to 12, and calm the seconds until it is still, 0.1 to 20", l.text));
            }
            Ok(Some((swings, calm)))
        };
        let rule = |a: Hold, b: Hold, law: Law, soft: f64| -> Result<Rule, String> {
            Ok(Rule { a, b, law, soft: soft * soft * size / pull, damp: l.num("damp", 0.0)?, tears: l.num("break", 0.0)? * pull, from: l.num("from", 0.0)?, until: l.num("until", 1e9)?, motor: None, back: springs()? })
        };
        match l.word.as_str() {
            "pin" => {
                let (a, b, _) = two(&["swings", "calm"])?;
                out.push(rule(a, b, Law::Pin, l.soft(0.0)?)?);
            }
            "keep" => {
                let (a, _, at) = two(&["long", "min", "max"])?;
                let b = site.hold(it, mid);
                let a = match (&a, l.args.get(1)) {
                    (_, Some(id)) => {
                        let o = site.thing(id, l)?;
                        let (lo, hi) = site.bounds(o);
                        site.hold(o, mul(add(lo, hi), 0.5))
                    }
                    _ => Hold::World(at),
                };
                let place = |h: &Hold| match h { Hold::World(p) => *p, Hold::Body(k, p) => if site.bodies[*k].fixed { *p } else { add(site.bodies[*k].rest, *p) } };
                let usual = len(sub(place(&a), place(&b)));
                let soft = l.soft(0.0)?;
                let sag = if l.get("long").is_none() { soft * soft * size } else { 0.0 };
                let (min, max) = (l.get("min").is_some(), l.get("max").is_some());
                out.push(rule(a, b, Law::Keep { long: l.num(if min { "min" } else if max { "max" } else { "long" }, (usual - sag).max(usual * 0.2) * site.unit)? / site.unit, min, max }, soft)?);
            }
            "hinge" => {
                let (a, b, _) = two(&["axis", "min", "max", "swings", "calm"])?;
                out.push(rule(a, b, Law::Hinge { axis: axis()?, min: l.num("min", -1e9)?.to_radians(), max: l.num("max", 1e9)?.to_radians() }, l.soft(0.0)?)?);
            }
            "slide" => {
                let (a, b, _) = two(&["axis", "min", "max", "turns"])?;
                out.push(rule(a, b, Law::Slide { axis: axis()?, min: l.num("min", -1e9)? / site.unit, max: l.num("max", 1e9)? / site.unit, turns: l.get("turns").is_some() }, l.soft(0.0)?)?);
            }
            "motor" => {
                l.only(&["to", "speed", "force", "soft", "start", "by", "until"])?;
                let turn = match l.args.first().map(String::as_str) {
                    Some("turn") => true,
                    Some("move") => false,
                    _ => return Err(format!("\"{}\": say motor turn (on a hinge) or motor move (on a slide)", l.text)),
                };
                let on = out.iter_mut().rev().find(|r| if turn { matches!(r.law, Law::Hinge { .. }) } else { matches!(r.law, Law::Slide { .. }) }).ok_or(format!("\"{}\" needs a {} line above it", l.text, if turn { "hinge" } else { "slide" }))?;
                let k = if turn { 1f64.to_radians() } else { 1.0 / site.unit };
                let start = l.num("start", 0.0)?;
                let steps = (site.long * RATE).ceil() as usize + 2;
                let to = match l.get("to") {
                    None => vec![],
                    Some(v) => {
                        let e = formula::read(v.trim().trim_start_matches('{').trim_end_matches('}'), &Names::new(), false).map_err(|m| format!("\"{}\": {m}", l.text))?;
                        let by = l.get("by").map(|v| l.sum(v)).transpose()?;
                        if by.is_some_and(|b| b <= start) {
                            return Err(format!("\"{}\": by is the second it gets there, later than start={start}", l.text));
                        }
                        (0..steps).map(|s| {
                            let t = s as f64 / RATE;
                            let v = e.at(&Now { t, u: 0.0, slots: &[] }) * k;
                            by.map_or(v, |b| { let x = ((t - start) / (b - start)).clamp(0.0, 1.0); v * x * x * (3.0 - 2.0 * x) })
                        }).collect()
                    }
                };
                let speed = l.get("speed").map(|v| l.sum(v)).transpose()?.map(|v| v * k);
                if to.is_empty() && speed.is_none() {
                    return Err(format!("\"{}\": a motor needs to= or speed=", l.text));
                }
                let arm = if turn { pull * size / 2.0 } else { pull };
                let soft = l.soft(0.0)?;
                on.motor = Some(Motor { to, speed, force: l.num("force", 10.0)? * arm, soft: soft * soft * if turn { 1.0 } else { size } / arm, from: if l.get("by").is_some() { 0.0 } else { start }, until: l.num("until", 1e9)? });
            }
            "step" => {}
            w => return Err(format!("\"{}\": {w} is for things made of points (shape=\"rope\", \"cloth\"), this is a stiff one", l.text)),
        }
    }
    Ok(out)
}

pub enum Form {
    Line { at: Vec<V>, thick: f64, long: f64 },
    Grid { at: Vec<V>, cols: usize },
}

pub fn net(lines: &[Line], form: Form, name: &str, mass: f64, falls: Option<f64>, site: &Site) -> Result<(Net, f64), String> {
    let line = matches!(form, Form::Line { .. });
    let mut n = Net { grip: 0.6, touch: true, small: 2, free: falls, ..Default::default() };
    let (at, cols, mut long) = match form {
        Form::Line { at, thick, long } => {
            n.thick = thick;
            (at, 0, long)
        }
        Form::Grid { mut at, cols } => {
            let (u, v) = (sub(at[cols - 1], at[0]), sub(at[at.len() - cols], at[0]));
            let way = mul(unit(cross(u, v)), 0.002 * len(u).max(len(v)));
            let rows = at.len() / cols;
            for (i, p) in at.iter_mut().enumerate() {
                let (x, y) = ((i % cols) as f64 / (cols - 1) as f64, (i / cols) as f64 / (rows - 1) as f64);
                *p = add(*p, mul(way, exact::sin(7.3 * x + 5.1 * y) + exact::sin(11.0 * y - 3.0 * x + 1.0)));
            }
            (at, cols, 0.0)
        }
    };
    let count = at.len();
    let far = |a: usize, b: usize| len(sub(at[a], at[b]));
    let mut press = 0.0;
    if line {
        let round = n.thick.max(0.01);
        n.line = Some(0.0);
        n.drag = 0.0;
        n.mass = mass * 3.1416 * round * round * long / count as f64;
    } else {
        let rows = count / cols;
        let area = far(0, cols - 1) * far(0, (rows - 1) * cols);
        let part = far(0, 1).min(far(0, cols));
        n.mass = mass * 0.3 * area / count as f64;
        (n.thick, n.apart) = (part * 0.35, part * 0.8);
        n.drag = 0.6;
        n.calm = 0.05;
        n.faces = (1..rows).flat_map(|r| (1..cols).flat_map(move |c| { let i = r * cols + c; [[i - cols - 1, i - 1, i], [i - cols - 1, i, i - cols]] })).collect();
        n.small = ((cols.max(rows) as f64 / 20.0).ceil() as usize).clamp(1, 3);
        press = 8.5e-5 / n.mass;
    }
    let mut kept = false;
    for l in lines {
        match l.word.as_str() {
            "points" => {
                let want = if line { "line" } else { "grid" };
                if l.args.first().is_none_or(|a| a != want) {
                    return Err(format!("moves=\"{name}\" is made of points {}, and this shape gives a {want}. Use {}", l.args.first().map_or("", |a| a), if line { "rope or chain" } else { "cloth, flag or curtain" }));
                }
            }
            "keep" => {
                l.only(&["long", "soft"])?;
                kept = true;
                let soft = l.soft(0.0)?;
                let give = soft * soft * 0.02 / n.mass;
                if line {
                    let want = l.num("long", long * site.unit)? / site.unit;
                    if want < long * 0.999 && n.ties.len() > 1 || want <= 0.0 {
                        return Err(format!("{name}: long={} is shorter than its path, {:.2}", want * site.unit, long * site.unit));
                    }
                    n.mass *= want / long;
                    long = want;
                    n.line = Some(give);
                    let part = long / (count - 1) as f64;
                    let first: Vec<Link> = (1..count).map(|i| Link { a: i as u32 - 1, b: i as u32, long: part, give, press: give }).collect();
                    n.links.splice(0..0, first);
                } else {
                    let rows = count / cols;
                    let mut own = vec![];
                    let mut tie = |a: usize, b: usize, give: f64, press: f64| own.push(Link { a: a as u32, b: b as u32, long: far(a, b), give, press });
                    (1..rows).for_each(|r| (0..cols).for_each(|c| tie((r - 1) * cols + c, r * cols + c, give, press)));
                    (1..cols).for_each(|c| (0..rows).for_each(|r| tie(r * cols + c - 1, r * cols + c, give, press)));
                    let shear = press / 10.0 + give;
                    (1..rows).for_each(|r| (1..cols).for_each(|c| tie((r - 1) * cols + c - 1, r * cols + c, shear, shear)));
                    (1..rows).for_each(|r| (1..cols).for_each(|c| tie((r - 1) * cols + c, r * cols + c - 1, shear, shear)));
                    n.links.splice(0..0, own);
                }
            }
            "bend" => {
                l.only(&["soft"])?;
                let soft = l.soft(0.7)?;
                if soft >= 1.0 {
                    continue;
                }
                let k = 1.0 / ((1.0 - soft) * (1.0 - soft)) / n.mass;
                let mut tie = |a: usize, b: usize, far: f64, k: f64| n.links.push(Link { a: a as u32, b: b as u32, long: far, give: if line { 1e30 } else { k }, press: k });
                if line {
                    (2..count).for_each(|i| tie(i - 2, i, long / (count - 1) as f64 * 2.0, 2e-4 * k));
                } else {
                    let rows = count / cols;
                    (2..rows).for_each(|r| (0..cols).for_each(|c| tie((r - 2) * cols + c, r * cols + c, far((r - 2) * cols + c, r * cols + c), 1.2e-3 * k)));
                    (2..cols).for_each(|c| (0..rows).for_each(|r| tie(r * cols + c - 2, r * cols + c, far(r * cols + c - 2, r * cols + c), 1.2e-3 * k)));
                }
            }
            "pin" => {
                l.only(&[])?;
                let spec = l.args.join(",");
                let ends: Vec<&str> = spec.split(',').map(str::trim).filter(|x| !x.is_empty()).collect();
                let on = |id: &str, k: usize| -> Result<Tie, String> { Ok(Tie { point: k, to: site.hold(site.thing(id, l)?, at[k]), way: vec![] }) };
                let here = |k: usize| Tie { point: k, to: Hold::World(at[k]), way: vec![] };
                n.ties = if line {
                    let last = count - 1;
                    match ends[..] {
                        ["off"] | [] => vec![],
                        ["start"] => vec![here(0)],
                        ["end"] => vec![here(last)],
                        ["both"] => vec![here(0), here(last)],
                        [id] if id.starts_with('#') => vec![here(0), on(id, last)?],
                        [a, b] if [a, b].iter().all(|x| x.starts_with('#') || ["start", "end"].contains(x)) => vec![if a.starts_with('#') { on(a, 0)? } else { here(0) }, if b.starts_with('#') { on(b, last)? } else { here(last) }],
                        _ => return Err(format!("{name} tied={spec}: use start, end, both, off, a thing its end hangs on (tied=#lamp) or two things (tied=#hook,#lamp)")),
                    }
                } else {
                    let rows = count / cols;
                    let who: Vec<usize> = match ends[..] {
                        ["off"] | [] => vec![],
                        ["corners"] => vec![0, cols - 1, (rows - 1) * cols, rows * cols - 1],
                        ["ends"] => vec![0, cols - 1],
                        ["left"] => (0..rows).map(|r| r * cols).collect(),
                        ["right"] => (0..rows).map(|r| r * cols + cols - 1).collect(),
                        ["top"] => (0..cols).collect(),
                        [id] if id.starts_with('#') => (0..cols).collect(),
                        _ => return Err(format!("{name} tied={spec}: a cloth is tied at its top, ends (the two upper corners), corners (all four), left or right, to a thing with its top edge (tied=#rail), or off")),
                    };
                    who.into_iter().map(|k| if ends[0].starts_with('#') { on(ends[0], k) } else { Ok(here(k)) }).collect::<Result<_, _>>()?
                };
                n.skip = n.ties.iter().filter_map(|t| if let Hold::Body(b, _) = t.to { Some(b) } else { None }).collect();
                n.skip.dedup();
            }
            "wind" => n.wind = l.three(&l.args.join(" "))?,
            "drag" => {
                let v = l.sum(&l.args.join(" "))?;
                n.calm = v;
            }
            "touch" => {
                l.only(&["grip"])?;
                n.touch = l.args.first().is_none_or(|a| a != "off");
                n.grip = l.num("grip", 0.6)?;
            }
            w => return Err(format!("\"{}\": {w} is for stiff things. A {} takes keep, bend, pin, wind, drag, touch", l.text, if line { "rope" } else { "cloth" })),
        }
    }
    if !kept {
        return Err(format!("moves=\"{name}\" needs a line \"keep it\", or its points fall apart"));
    }
    if line && n.ties.len() == 2 {
        let gap = far(0, count - 1);
        if long < gap * 0.999 {
            return Err(format!("{name} is too short: its ends are {gap:.2} apart and long is {long:.2}. Give it long={:.2} or more", gap * 1.03));
        }
    }
    n.at = at;
    Ok((n, long))
}

pub fn strung(from: &[V], count: usize) -> Vec<V> {
    let far: f64 = from.windows(2).map(|p| len(sub(p[1], p[0]))).sum();
    (0..count).map(|k| {
        let mut left = far * k as f64 / (count - 1) as f64;
        for p in from.windows(2) {
            let l = len(sub(p[1], p[0]));
            if left <= l {
                return add(p[0], mul(sub(p[1], p[0]), left / l.max(1e-12)));
            }
            left -= l;
        }
        from[from.len() - 1]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bodies::{Hull, Part, Plane, back, dot, ruled};
    use crate::rules::Rules;

    fn block(w: f64, h: f64, d: f64, at: V) -> Body {
        let pts: Vec<V> = (0..8).map(|k| [if k & 1 == 0 { -w } else { w }, if k & 2 == 0 { -h } else { h }, if k & 4 == 0 { -d } else { d }].map(|v| v / 2.0)).collect();
        let mut b = Body::new(vec![Part::from(Hull::new(&pts).unwrap())], false, 1.0);
        (b.at, b.rest) = (at, at);
        b
    }

    fn sheet() -> Vec<V> {
        (0..441).map(|i| [(i % 21) as f64 / 10.0 - 1.0, 4.0 - (i / 21) as f64 / 10.0, 0.02 * (i as f64 * 0.7 - (i as f64 * 0.7).floor())]).collect()
    }

    #[test]
    fn no_ready_movement_makes_energy_from_nothing() {
        let g = 9.8;
        for k in ready() {
            let spec = k.name.clone() + if k.values.iter().any(|v| v.0 == "speed" && v.1.is_empty()) { " speed=90" } else { "" } + if k.values.iter().any(|v| v.0 == "to" && v.1.is_empty()) { " to=90 by=2" } else { "" };
            let (_, lines) = read(&spec, &[]).unwrap();
            if lines.iter().any(|l| l.word == "step") {
                continue;
            }
            let bodies = vec![block(0.4, 2.0, 0.2, [0.0, 3.0, 0.0])];
            let site = Site { flat: false, unit: 1.0, find: &|_| None, bodies: &bodies, long: 6.0 };
            if let Some(p) = lines.iter().find(|l| l.word == "points") {
                let form = if p.args[0] == "line" { Form::Line { at: (0..31).map(|i| [i as f64 / 15.0, 4.0, 0.0]).collect(), thick: 0.03, long: 2.0 } } else { Form::Grid { at: sheet(), cols: 21 } };
                let (mut n, _) = net(&lines, form, &k.name, 1.0, Some(0.0), &site).unwrap();
                n.wind = [0.0; 3];
                let m = n.mass;
                let o = ruled(vec![], &[], g, 6.0, false, Some(Rules { nets: vec![n], ..Default::default() })).1;
                let f = &o.nets[0].frames;
                let e = |i: usize| f[i].iter().zip(&f[i + 1]).map(|(a, b)| m * (g * (a[1] + b[1]) as f64 / 2.0 + 0.5 * (0..3).map(|j| ((b[j] - a[j]) as f64 * 60.0).powi(2)).sum::<f64>())).sum::<f64>();
                let (first, most) = (e(0), (0..f.len() - 1).map(e).fold(f64::MIN, f64::max));
                assert!(most < first + m * f[0].len() as f64 * g * 0.03, "{}: {first} grows to {most}", k.name);
                assert!(o.nets[0].over < 0.05, "{} stretches by {}", k.name, o.nets[0].over);
                continue;
            }
            let lines: Vec<Line> = lines.into_iter().filter(|l| l.word != "motor").collect();
            let rules = joints(&lines, 0, &site).unwrap();
            assert!(!rules.is_empty(), "{} has no rule", k.name);
            let mut b = bodies.clone();
            (b[0].v, b[0].w) = ([0.0; 3], [0.4, 1.0, 1.5]);
            let (mass, long) = (b[0].mass, 6.0);
            let r = ruled(b, &[], g, long, false, Some(Rules { rules, ..Default::default() })).0;
            let e = |i: usize| {
                let (p, q) = (&r.paths[0][i], &r.paths[0][i + 1]);
                let v = mul(sub(q.0, p.0), RATE);
                let d = spun(q.1, back(p.1));
                mass * (g * p.0[1] + 0.5 * dot(v, v) + 0.5 * 0.35 * 4.0 * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) * RATE * RATE)
            };
            let (first, most) = (e(0), (0..r.paths[0].len() - 1).map(e).fold(f64::MIN, f64::max));
            assert!(most < first + mass * g * 0.35, "{}: {first} grows to {most}", k.name);
        }
    }

    fn round(r: f64, at: V) -> Body {
        let mut b = Body::new(vec![Part::Ball([0.0; 3], r)], false, 1.0);
        (b.at, b.rest) = (at, at);
        b
    }

    #[test]
    fn a_ball_caught_by_a_cloth_keeps_its_calm() {
        let ground = [Plane { n: [0.0, 1.0, 0.0], d: 0.0, only: None }];
        let veil = |z: f64, free: f64| {
            let at = (0..465).map(|i| ((i % 31) as f64 / 30.0, (i / 31) as f64 / 14.0)).map(|(u, v)| [u * 7.4 - 3.7, 3.2 - 3.0 * v, z]).collect();
            let site = Site { flat: false, unit: 1.0, find: &|_| None, bodies: &[], long: 4.0 };
            net(&read("cloth", &[]).unwrap().1, Form::Grid { at, cols: 31 }, "cloth", 1.0, Some(free), &site).unwrap().0
        };
        for gap in [0.3, 0.5, 0.65] {
            let mut wall = block(8.0, 4.0, 0.4, [0.0, 2.0, -0.9]);
            wall.fixed = true;
            let ball = round(0.35, [0.3, 0.35, -0.35 + (gap - 0.65) * 0.3]);
            let run = ruled(vec![wall, ball], &ground, 9.8, 4.0, false, Some(Rules { nets: vec![veil(gap - 0.7, 0.5)], ..Default::default() })).0;
            let fast = run.paths[1].windows(2).map(|p| len(sub(p[1].0, p[0].0)) * RATE).fold(0.0, f64::max);
            assert!(fast < 4.0, "a cloth {gap} from the wall throws the ball at {fast} a second");
        }
        let mut ball = round(0.35, [0.3, 0.35, 3.0]);
        ball.v = [0.0, 0.0, -6.0];
        let run = ruled(vec![ball], &ground, 9.8, 2.0, false, Some(Rules { nets: vec![veil(0.0, 1.5)], ..Default::default() })).0;
        let least = run.paths[0].iter().map(|p| p.0[2]).fold(f64::MAX, f64::min);
        assert!(least > 0.25, "the ball goes through a cloth that waits, to {least}");
    }

    #[test]
    fn a_loose_part_swings_as_often_and_as_long_as_it_says() {
        let stop = 1.5;
        for (spec, flat) in [("loose on=#head swings=2 calm=1", false), ("loose on=#head swings=2 calm=1", true), ("loose on=#head swings=5 calm=0.6", false)] {
            let (_, lines) = read(spec, &[]).unwrap();
            let (swings, calm) = if spec.contains("swings=2") { (2.0, 1.0) } else { (5.0, 0.6) };
            let mut head = block(1.0, 1.0, 1.0, [0.0; 3]);
            (head.fixed, head.rest) = (true, [0.0; 3]);
            head.drive = Some((0..482).map(|k| ([3.0 * (k as f64 / RATE - 0.5).clamp(0.0, stop - 0.5), 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], true)).collect());
            let bodies = vec![head, block(0.1, 0.8, 0.1, [0.3, 0.9, 0.0])];
            let site = Site { flat, unit: 1.0, find: &|_| Some(0), bodies: &bodies, long: 4.0 };
            let rules = joints(&lines, 1, &site).unwrap();
            let run = ruled(bodies.clone(), &[], 9.8, 4.0, flat, Some(Rules { rules, ..Default::default() })).0;
            let turn: Vec<f64> = run.paths[1].iter().map(|p| 2.0 * exact::atan2(p.1[2], p.1[3]).to_degrees()).collect();
            assert!(turn[59].abs() < 0.01, "{spec}: it moves by {} before its head does", turn[59]);
            let s = (stop * RATE) as usize + 2;
            let (x, v) = (turn[s], (turn[s + 1] - turn[s - 1]) * RATE / 2.0);
            let (fade, round) = (3.0 / calm, std::f64::consts::TAU * swings);
            let most = turn[s..].iter().fold(0.0f64, |a, b| a.max(b.abs()));
            assert!(most > 5.0, "{spec}: it swings only {most} degrees");
            for (k, got) in turn[s..].iter().enumerate() {
                let t = k as f64 / RATE;
                let want = exact::exp(-fade * t) * (x * exact::cos(round * t) + (v + fade * x) / round * exact::sin(round * t));
                assert!((want - got).abs() < 0.01 * most, "{spec}, {t} s after the stop: {got} degrees, a spring says {want}");
            }
        }
    }

    #[test]
    fn a_foot_on_the_ground_does_not_slide() {
        let long = 5.0;
        let way = |t: f64| { let x = ((t - 0.5) / 4.0).clamp(0.0, 1.0); 5.0 * x * x * (3.0 - 2.0 * x) };
        let mut hips = block(0.4, 0.8, 0.5, [0.0; 3]);
        let up = [0.0, 1.35, 0.0];
        hips.parts = vec![Part::from(Hull::new(&(0..8).map(|k| add(up, [if k & 1 == 0 { -0.2 } else { 0.2 }, if k & 2 == 0 { -0.4 } else { 0.4 }, if k & 4 == 0 { -0.25 } else { 0.25 }])).collect::<Vec<V>>()).unwrap())];
        (hips.fixed, hips.at, hips.rest) = (true, [0.0; 3], [0.0; 3]);
        hips.drive = Some((0..(long * RATE) as usize + 2).map(|k| ([way(k as f64 / RATE), 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], true)).collect());
        let mut bodies = vec![hips];
        for z in [-0.15, 0.15] {
            bodies.extend([block(0.3, 0.1, 0.15, [0.05, 0.05, z]), block(0.14, 0.52, 0.14, [0.0, 0.8, z]), block(0.12, 0.52, 0.12, [0.0, 0.3, z])]);
        }
        let find = |id: &str| [["body", "foot", "thigh", "shin"].iter().position(|x| *x == id), ["", "foot2", "thigh2", "shin2"].iter().position(|x| *x == id).map(|k| k + 3)].into_iter().flatten().next();
        let mut walks = vec![];
        for (i, side) in [(1, 1), (4, -1)] {
            let (_, lines) = read(&format!("foot on=#body side={side}"), &[]).unwrap();
            let site = Site { flat: false, unit: 1.0, find: &|id| find(id.trim_start_matches('#')), bodies: &bodies, long };
            let w = walk(&lines[0], i, &site).unwrap();
            assert!(w.steps.len() >= 4 && (0.8..5.0).contains(&w.beat), "{} steps, {} a second", w.steps.len(), w.beat);
            for (from, to, at) in &w.steps {
                for k in (from * RATE).round() as usize..=(to * RATE).round() as usize {
                    assert!(len(sub(w.drive[k].0, *at)) < 1e-9 || w.drive[k].0[1] > at[1], "it slides at {} s", k as f64 / RATE);
                }
            }
            walks.push((i, w.drive));
        }
        assert!((0..walks[0].1.len()).all(|k| walks.iter().any(|w| w.1[k].0[1] < 0.0501)), "both feet are in the air");
        for (i, d) in walks {
            bodies[i].drive = Some(d);
        }
        let legs: Vec<Leg> = [(1, -0.15), (4, 0.15)].iter().map(|(foot, z)| Leg { hip: [0.0, 1.06, *z], ankle: [0.0, 0.04, *z], foot: *foot }).collect();
        let dip = dips(bodies[0].drive.as_ref().unwrap(), &legs, &bodies);
        let most = dip.iter().copied().fold(0.0, f64::max);
        assert!(dip[0] < 0.03 && (0.02..0.2).contains(&most), "the body goes down by {} and {most}", dip[0]);
        bodies[0].drive.iter_mut().flatten().zip(&dip).for_each(|(p, d)| p.0[1] -= d);
        let mut rules = vec![];
        for (i, n) in [(2, ""), (5, "2")] {
            let site = Site { flat: false, unit: 1.0, find: &|id| find(id.trim_start_matches('#')), bodies: &bodies, long };
            rules.extend(joints(&read("thigh on=#body", &[]).unwrap().1, i, &site).unwrap());
            rules.extend(joints(&read(&format!("shin on=#thigh{n} foot=#foot{n}"), &[]).unwrap().1, i + 1, &site).unwrap());
        }
        let apart = (0..7).flat_map(|a| (a + 1..7).map(move |b| (a, b))).collect();
        let run = ruled(bodies.clone(), &[], 9.8, long, false, Some(Rules { rules, apart, ..Default::default() })).0;
        let end = |i: usize, k: usize, at: V| { let p = run.paths[i][k]; add(p.0, rot(p.1, at)) };
        let mut bent = 0.0f64;
        for k in 0..run.paths[1].len() {
            for i in [1, 4] {
                let gap = len(sub(end(i + 2, k, [0.0, -0.26, 0.0]), end(i, k, [-0.05, -0.01, 0.0])));
                assert!(gap < 0.03, "at {} s the leg is {gap} away from its foot", k as f64 / RATE);
                let (hip, knee) = (end(i + 1, k, [0.0, 0.26, 0.0]), end(i + 1, k, [0.0, -0.26, 0.0]));
                let (a, b) = (sub(knee, hip), sub(end(i + 2, k, [0.0, -0.26, 0.0]), knee));
                bent = bent.max(a[1] * b[0] - a[0] * b[1]);
                assert!(a[1] * b[0] - a[0] * b[1] > -0.01, "the knee bends forwards at {} s", k as f64 / RATE);
            }
        }
        assert!(bent.abs() > 0.02, "the knees stay stiff");
    }

    #[test]
    fn the_same_end_on_every_machine() {
        let mut all: Vec<Body> = (0..6).map(|i| block(0.6, 0.4, 0.5, [0.1 * i as f64, 0.3 + 0.7 * i as f64, 0.02 * i as f64])).collect();
        all.push(block(0.4, 1.0, 0.2, [3.0, 3.0, 0.0]));
        let site = Site { flat: false, unit: 1.0, find: &|_| Some(6), bodies: &all, long: 3.0 };
        let (_, door) = read("arm to=20", &[]).unwrap();
        let rules = joints(&door, 6, &site).unwrap();
        let (_, cloth) = read("flag", &[]).unwrap();
        let (n, _) = net(&cloth, Form::Grid { at: sheet(), cols: 21 }, "flag", 1.0, None, &site).unwrap();
        let (_, rope) = read("rope tied=#x", &[]).unwrap();
        let (l, _) = net(&rope, Form::Line { at: (0..31).map(|i| [3.0, 5.5 - i as f64 / 15.0, 0.0]).collect(), thick: 0.03, long: 2.0 }, "rope", 1.0, None, &site).unwrap();
        let (r, o) = ruled(all.clone(), &[Plane { n: [0.0, 1.0, 0.0], d: 0.0, only: None }], 9.8, 3.0, false, Some(Rules { nets: vec![n, l], rules, apart: vec![] }));
        let mut sum = 0xcbf29ce484222325u64;
        let mut put = |v: u64| sum = (sum ^ v).wrapping_mul(0x100000001b3);
        r.paths.iter().for_each(|p| p[p.len() - 1].0.iter().chain(&p[p.len() - 1].1).for_each(|v| put(v.to_bits())));
        o.nets.iter().for_each(|n| n.frames[n.frames.len() - 1].iter().flatten().for_each(|v| put(v.to_bits() as u64)));
        assert_eq!(sum, 10975455563509631627, "the end of this scene is another one than on the machine it was written on");
    }
}
