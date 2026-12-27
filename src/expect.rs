use crate::{
    cause::{self, Miss, Want, What, neat},
    film::{Film, Problem},
    known::closest,
    style::seconds,
    track::{self, Who},
};
use rayon::prelude::*;
use vello_cpu::kurbo::Rect;

pub struct Pledge {
    pub scene: Option<usize>,
    pub attrs: Vec<(String, String)>,
    pub line: usize,
    pub text: String,
}

pub struct Answer {
    pub kept: bool,
    pub said: String,
    pub time: Option<(f64, f64)>,
    pub scene: usize,
}

pub const KINDS: [&str; 7] = ["fills", "moves", "touches", "stays", "with", "before", "still"];
const OTHER: [&str; 6] = ["what", "at", "from", "to", "within", "by"];
const HOW: &str = "Write one of: fills=\"35%\", moves=\"up 200px\", touches=\"#slot\", stays=\"in frame\", with=\"#count\", before=\"#steam\", still=\"1s\"";

struct Ask<'a> {
    film: &'a Film,
    p: &'a Pledge,
    what: String,
    who: Who,
    scene: usize,
    from: Option<f64>,
    to: Option<f64>,
    at: Option<f64>,
}

fn miss(m: Miss) -> String {
    match m {
        Miss::Name(m) | Miss::Never(m) => m,
    }
}

fn length(v: &str) -> Option<(f64, bool)> {
    let v = v.trim();
    v.strip_suffix("px").and_then(|n| n.trim().parse().ok()).map(|n| (n, false)).or_else(|| v.trim_end_matches("units").trim().parse().ok().map(|n| (n, true)))
}

fn moment(film: &Film, v: &str, near: usize) -> Result<(usize, f64), String> {
    let v = v.trim();
    let want = if cause::says(v) { cause::parse(v)? } else { Want { id: v.to_string(), what: What::Starts, nth: None, add: 0.0 } };
    cause::event(film, &want, near).map(|(s, t)| (s, film.scenes[s].start + t + want.add)).map_err(miss)
}

fn side(x: f64, y: f64, unit: &dyn Fn(f64) -> String) -> String {
    let mut out = vec![];
    if x.abs() >= 0.005 && unit(x.abs()).trim_start_matches(['0', '.', ' ']).starts_with(|c: char| c.is_ascii_digit()) {
        out.push(format!("{} {}", unit(x.abs()), if x > 0.0 { "right" } else { "left" }));
    }
    if y.abs() >= 0.005 && unit(y.abs()).trim_start_matches(['0', '.', ' ']).starts_with(|c: char| c.is_ascii_digit()) {
        out.push(format!("{} {}", unit(y.abs()), if y > 0.0 { "down" } else { "up" }));
    }
    if out.is_empty() { "not at all".into() } else { out.join(" and ") }
}

impl Ask<'_> {
    fn get(&self, k: &str) -> Option<&str> {
        self.p.attrs.iter().find(|a| a.0 == k).map(|a| a.1.trim())
    }

    fn base(&self) -> f64 {
        self.film.scenes[self.scene].start
    }

    fn last(&self) -> f64 {
        self.base() + self.film.reads(&self.film.scenes[self.scene]) - 1.0 / self.film.fps as f64
    }

    fn span(&self) -> (f64, f64) {
        match self.at {
            Some(t) => (t, t),
            None => (self.from.unwrap_or(self.base()), self.to.unwrap_or(self.last()).min(self.last())),
        }
    }

    fn frames(&self, a: f64, b: f64) -> Vec<f64> {
        let step = 1.0 / self.film.fps as f64;
        let n = ((b - a) / step).floor().max(0.0) as usize;
        let mut out: Vec<f64> = (0..=n).map(|i| a + i as f64 * step).collect();
        if b - out[n] > 1e-3 {
            out.push(b);
        }
        out
    }

    fn screen(&self, t: f64) -> Option<Rect> {
        track::screen(self.film, self.who, t - self.base())
    }

    fn when(&self) -> String {
        match (self.at, self.from, self.to) {
            (Some(t), ..) => format!(" at {} s", neat(t)),
            (_, None, None) => String::new(),
            _ => format!(" from {} to {} s", neat(self.span().0), neat(self.span().1)),
        }
    }

    fn unseen(&self, a: f64, b: f64) -> String {
        let seen = track::arrives(self.film, self.who).map_or("It is never seen".to_string(), |t| format!("It is first seen at {} s", neat(self.base() + t)));
        if b > a { format!("it is not on screen between {} and {} s. {seen}", neat(a), neat(b)) } else { format!("it is not on screen then. {seen}") }
    }

    fn fills(&self, v: &str) -> Result<Answer, String> {
        let nums: Vec<f64> = v.split("to").filter_map(|x| x.trim().trim_end_matches('%').trim().parse::<f64>().ok()).collect();
        let (low, high) = match (nums[..].first(), nums.get(1)) {
            (Some(a), b) if v.contains('%') && (0.0..=100.0).contains(a) => (*a, b.copied()),
            _ => return Err(format!("fills=\"{v}\" is not a share of the frame. Write fills=\"35%\" for at least that much, or fills=\"20% to 40%\"")),
        };
        let (a, b) = self.span();
        let frame = Rect::new(0.0, 0.0, self.film.w as f64, self.film.h as f64);
        let all: Vec<(f64, f64)> = self.frames(a, b).into_par_iter().map(|t| (t, self.screen(t).map_or(0.0, |r| { let r = r.intersect(frame); r.width().max(0.0) * r.height().max(0.0) / frame.area() * 100.0 }))).collect();
        let least = all.iter().copied().min_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or((a, 0.0));
        let most = all.iter().copied().max_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or((a, 0.0));
        let ask = format!("{} fills {v} of the frame{}", self.what, self.when());
        if least.1 + 0.05 < low {
            let fix = if least.1 < 0.05 { self.unseen(least.0, least.0) } else { format!("make it {:.2} times as wide and high", (low / least.1).sqrt()) };
            return Ok(self.answer(false, format!("{ask}: its box fills {:.1}% at {} s; {fix}", least.1, neat(least.0)), Some((least.0, least.0))));
        }
        if let Some(h) = high.filter(|h| most.1 > h + 0.05) {
            return Ok(self.answer(false, format!("{ask}: its box fills {:.1}% at {} s; make it {:.2} times as wide and high", most.1, neat(most.0), (h / most.1).sqrt()), Some((most.0, most.0))));
        }
        let said = if (most.1 - least.1) < 0.1 { format!("{:.1}%", least.1) } else { format!("{:.1}% to {:.1}%", least.1, most.1) };
        Ok(self.answer(true, format!("{ask}: {said}"), None))
    }

    fn answer(&self, kept: bool, said: String, time: Option<(f64, f64)>) -> Answer {
        Answer { kept, said, time, scene: self.scene }
    }

    fn moves(&self, v: &str) -> Result<Answer, String> {
        let bad = || format!("moves=\"{v}\" is not understood. Write a direction (up, down, left, right) and how far at least: moves=\"up 200px\" in the frame{}", if self.who.solid() { ", or moves=\"up 0.8\" in world units" } else { "" });
        let (way, far) = v.split_once(char::is_whitespace).ok_or_else(bad)?;
        let (far, units) = length(far).ok_or_else(bad)?;
        if units && !self.who.solid() {
            return Err(bad());
        }
        let dir = match way { "up" => (0.0, -1.0), "down" => (0.0, 1.0), "left" => (-1.0, 0.0), "right" => (1.0, 0.0), _ => return Err(bad()) };
        let place = |t: f64| if units {
            let c = track::clouds(self.film, self.who, t - self.base()).concat();
            (!c.is_empty()).then(|| track::mid(&c)).map(|m| (m[0], -m[1]))
        } else {
            self.screen(t).map(|r| (r.center().x, r.center().y))
        };
        let (a, b) = self.span();
        let ask = format!("{} moves {way} {}{}", self.what, if units { format!("{} units", neat(far)) } else { format!("{} px", neat(far)) }, self.when());
        let all: Vec<(f64, (f64, f64))> = self.frames(a, b).into_par_iter().filter_map(|t| place(t).map(|p| (t, p))).collect();
        let (Some(first), Some(last)) = (all.first(), all.last()) else { return Ok(self.answer(false, format!("{ask}: {}", self.unseen(a, b)), Some((a, b)))) };
        let (x, y) = (last.1.0 - first.1.0, last.1.1 - first.1.1);
        let went = x * dir.0 + y * dir.1;
        let unit = |v: f64| if units { format!("{v:.2} units") } else { format!("{v:.0} px") };
        let slack = if units { 0.005 } else { 0.5 };
        if went + slack >= far {
            return Ok(self.answer(true, format!("{ask}: it goes {}", side(x, y, &unit)), None));
        }
        let late = self.frames(b, self.last()).into_par_iter().find_first(|t| place(*t).is_some_and(|p| (p.0 - first.1.0) * dir.0 + (p.1 - first.1.1) * dir.1 + slack >= far));
        let fix = late.map_or_else(|| format!("{} too little; make the movement that much longer", unit(far - went)), |t| format!("it gets there at {} s; let it move {} s earlier, or ask for to=\"{}s\"", neat(t), neat(t - b), neat(t - self.p.scene.map_or(0.0, |s| self.film.scenes[s].start))));
        Ok(self.answer(false, format!("{ask}: it goes {}; {fix}", side(x, y, &unit)), Some((a, b))))
    }

    fn touches(&self, v: &str) -> Result<Answer, String> {
        let other = track::find(self.film, v, self.scene).ok_or_else(|| nameless(self.film, v))?;
        if other.scene() != self.scene || other.solid() != self.who.solid() {
            return Err(format!("{} and {v} are not in the same space, so they can't touch. Both must be in one scene, and both or neither inside its <world>", self.what));
        }
        let (a, b) = self.span();
        let ask = format!("{} touches {v}{}", self.what, self.when());
        let half = 0.5 / self.film.fps as f64;
        let times = if self.at.is_some() { (-8..=8).map(|k| (a + half * k as f64 / 8.0).clamp(self.base(), self.last())).collect() } else { self.frames(a, b) };
        let all: Vec<(f64, f64, [f64; 3])> = times.into_par_iter().filter_map(|t| track::near(self.film, self.who, other, t - self.base()).map(|g| (g.0, t, g.1))).collect();
        let small = track::close(self.who);
        if let Some(on) = all.iter().find(|g| g.0 <= small) {
            return Ok(self.answer(true, if self.at.is_some() { ask } else { format!("{ask}: from {} s", neat(on.1)) }, None));
        }
        let first = track::contact(self.film, self.who, other, 1).ok().map(|t| t + self.base());
        if let Some(t) = first.filter(|t| self.at.is_none() && (a..=b).contains(t)) {
            return Ok(self.answer(true, format!("{ask}: from {} s", neat(t)), None));
        }
        let Some(best) = all.iter().min_by(|x, y| x.0.total_cmp(&y.0)) else { return Ok(self.answer(false, format!("{ask}: they are not on screen together then"), Some((a, b)))) };
        let fix = if self.who.solid() {
            format!("move {} by \"{}\" in x y z", self.what, best.2.map(|v| format!("{v:.2}")).join(" "))
        } else {
            format!("move {} {}", self.what, side(best.2[0], best.2[1], &|v| format!("{v:.0} px")))
        };
        let later = self.at.and_then(|t| first.filter(|x| *x > t));
        let fix = later.map_or(fix.clone(), |t| format!("they first touch at {} s, {} s later; or {fix}", neat(t), neat(t - a)));
        Ok(self.answer(false, format!("{ask}: {} apart{}; {fix}", track::far(self.who, best.0), if self.at.is_some() { String::new() } else { format!(" at the closest, at {} s", neat(best.1)) }), Some((best.1, best.1))))
    }

    fn stays(&self, v: &str) -> Result<Answer, String> {
        if v != "in frame" {
            return Err(format!("stays=\"{v}\" is not understood. The one thing to write is stays=\"in frame\""));
        }
        let (mut a, b) = self.span();
        let ask = format!("{} stays in frame{}", self.what, self.when());
        let (w, h) = (self.film.w as f64, self.film.h as f64);
        let all: Vec<(f64, Option<Rect>)> = self.frames(a, b).into_par_iter().map(|t| (t, self.screen(t))).collect();
        let mut list = &all[..];
        if self.at.is_none() && self.from.is_none() {
            let settled = track::life(self.film, self.who).goes.first().filter(|g| g.land < self.film.scenes[self.scene].dur * 0.6).map_or(0.0, |g| if g.from < 0.05 || track::arrives(self.film, self.who).is_none_or(|t| t + 0.1 >= g.from) { g.land } else { 0.0 });
            a = self.base() + settled.max(track::arrives(self.film, self.who).unwrap_or(0.0));
            list = &all[all.iter().position(|x| x.0 >= a - 1e-6).unwrap_or(all.len() - 1)..];
        }
        let out = |r: &Rect| [("left", -r.x0, "right"), ("right", r.x1 - w, "left"), ("top", -r.y0, "down"), ("bottom", r.y1 - h, "up")].into_iter().max_by(|x, y| x.1.total_cmp(&y.1)).unwrap_or(("left", 0.0, "right"));
        if let Some(x) = list.iter().find(|x| x.1.is_none()) {
            return Ok(self.answer(false, format!("{ask}: it is not on screen at {} s", neat(x.0)), Some((x.0, b))));
        }
        let over: Vec<(f64, (&str, f64, &str))> = list.iter().filter_map(|x| x.1.as_ref().map(|r| (x.0, out(r)))).filter(|x| x.1.1 > 0.5).collect();
        let Some(worst) = over.iter().max_by(|x, y| x.1.1.total_cmp(&y.1.1)) else {
            let room = list.iter().filter_map(|x| x.1.as_ref().map(|r| -out(r).1)).fold(f64::MAX, f64::min);
            return Ok(self.answer(true, format!("{ask}: never nearer than {room:.0} px to an edge{}", if self.from.is_none() && self.at.is_none() { format!(", from {} s", neat(a)) } else { String::new() }), None));
        };
        Ok(self.answer(false, format!("{ask}: {:.0} px past the {} edge at {} s, first out at {} s; move it {:.0} px {}, or make it smaller", worst.1.1, worst.1.0, neat(worst.0), neat(over[0].0), worst.1.1, worst.1.2), Some((over[0].0, over[over.len() - 1].0))))
    }

    fn slack(&self, k: &str, d: f64) -> Result<f64, String> {
        self.get(k).map_or(Ok(d), |v| v.parse::<f64>().ok().map_or_else(|| seconds(v), Ok).map_err(|_| format!("{k}=\"{v}\" is not a time, like {k}=\"0.1s\"")))
    }

    fn with(&self, v: &str) -> Result<Answer, String> {
        let within = self.slack("within", 0.1)?;
        let near = self.p.scene.unwrap_or(0);
        let ask = format!("{} together with {v}", self.what);
        let (a, b) = (moment(self.film, &self.what, near)?.1, moment(self.film, v, near)?.1);
        let mut pairs = vec![("", a, b)];
        if !cause::says(&self.what) && !cause::says(v) {
            let end = |x: &str| moment(self.film, &format!("{x} ends"), near).map(|m| m.1);
            pairs[0].0 = "start";
            if let (Ok(x), Ok(y)) = (end(&self.what), end(v)) {
                pairs.push(("end", x, y));
            }
        }
        let gap = |p: &(&str, f64, f64)| format!("{}{} s and {} s", if p.0.is_empty() { String::new() } else { format!("they {} at ", p.0) }, neat(p.1), neat(p.2));
        match pairs.iter().find(|p| (p.1 - p.2).abs() > within + 1e-6) {
            None => Ok(self.answer(true, format!("{ask}: {}", pairs.iter().map(gap).collect::<Vec<_>>().join(", ")), None)),
            Some(p) => {
                let id = self.what.split_whitespace().next().unwrap_or("");
                let fix = if p.0 == "end" { format!("make {id} {} s {}", neat((p.1 - p.2).abs()), if p.1 > p.2 { "shorter" } else { "longer" }) } else { format!("let {id} move {} s {}", neat((p.1 - p.2).abs()), if p.1 > p.2 { "earlier" } else { "later" }) };
                Ok(self.answer(false, format!("{ask}: {}, {} s apart; {fix}", gap(p), neat((p.1 - p.2).abs())), Some((p.1.min(p.2), p.1.max(p.2)))))
            }
        }
    }

    fn before(&self, v: &str) -> Result<Answer, String> {
        let by = self.slack("by", 0.0)?;
        let near = self.p.scene.unwrap_or(0);
        let ((_, a), (_, b)) = (moment(self.film, &self.what, near)?, moment(self.film, v, near)?);
        let ask = format!("{} before {v}{}", self.what, if by > 0.0 { format!(" by {} s", neat(by)) } else { String::new() });
        let said = format!("{ask}: {} s and {} s", neat(a), neat(b));
        if b - a + if self.who.solid() { 0.012 } else { 0.004 } >= by {
            return Ok(self.answer(true, format!("{said}, {} s between them", neat((b - a).max(0.0))), None));
        }
        let short = by - (b - a);
        let id = v.split_whitespace().next().unwrap_or("");
        Ok(self.answer(false, format!("{said}; let {id} come at least {} s later", neat((short * 100.0).ceil() / 100.0)), Some((a.min(b), a.max(b)))))
    }

    fn still(&self, v: &str) -> Result<Answer, String> {
        let long = v.parse::<f64>().ok().map_or_else(|| seconds(v), Ok).ok().filter(|x| *x > 0.0).ok_or(format!("still=\"{v}\" is not a time. still=\"1s\" means it is seen and at rest for the last 1 s of the film"))?;
        let ask = format!("{} is still there and at rest for the last {} s", self.what, neat(long));
        let end = self.film.end() - 1.0 / self.film.fps as f64;
        if self.scene + 1 != self.film.scenes.len() {
            return Ok(self.answer(false, format!("{ask}: its scene ends at {} s and the film at {} s; put it in the last scene too", neat(self.last()), neat(self.film.dur)), Some((self.last(), self.film.dur))));
        }
        let from = (self.film.end() - long).max(self.base());
        let times = self.frames(from, end);
        let all: Vec<_> = times.par_iter().map(|t| track::clouds(self.film, self.who, t - self.base())).collect();
        if let Some(i) = all.iter().position(Vec::is_empty) {
            return Ok(self.answer(false, format!("{ask}: it is not on screen at {} s", neat(times[i])), Some((times[i], self.film.end()))));
        }
        let (lo, hi) = all.iter().map(|c| track::mid(&c.concat())).fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), m| ([0, 1, 2].map(|i| lo[i].min(m[i])), [0, 1, 2].map(|i| hi[i].max(m[i]))));
        let size = |c: &Vec<Vec<track::P>>| { let (a, b) = track::bounds(&c.concat()); [0, 1, 2].map(|i| b[i] - a[i]) };
        let grow = all.iter().map(|c| { let (x, y) = (size(c), size(&all[all.len() - 1])); (0..3).map(|i| (x[i] - y[i]).abs()).fold(0.0, f64::max) }).fold(0.0, f64::max);
        let drift = (0..3).map(|i| hi[i] - lo[i]).fold(grow, f64::max);
        let most = if self.who.solid() { 0.02 } else { self.film.w.min(self.film.h) as f64 * 0.005 };
        let far = track::far(self.who, drift);
        if drift <= most {
            return Ok(self.answer(true, format!("{ask}: it moves {far}"), None));
        }
        let last = track::life(self.film, self.who).goes.last().map(|g| self.base() + g.to).filter(|t| *t > from && *t < end - 0.05);
        Ok(self.answer(false, format!("{ask}: it moves {far} in that time; {}", last.map_or("stop its movement before then".into(), |t| format!("its movement ends at {} s, so end it {} s earlier or make the scene that much longer", neat(t), neat(t - from)))), Some((from, end))))
    }
}

fn nameless(film: &Film, id: &str) -> String {
    match cause::event(film, &Want { id: id.to_string(), what: What::Starts, nth: None, add: 0.0 }, 0) {
        Err(m) => miss(m),
        Ok(_) => format!("{id} is not found"),
    }
}

fn one(film: &Film, p: &Pledge) -> Result<Answer, String> {
    let get = |k: &str| p.attrs.iter().find(|a| a.0 == k).map(|a| a.1.trim());
    let known: Vec<&str> = KINDS.iter().chain(&OTHER).copied().collect();
    if let Some(a) = p.attrs.iter().find(|a| !known.contains(&a.0.as_str())) {
        return Err(closest(&a.0, &known).map_or(format!("{}= is not a promise. {HOW}", a.0), |n| format!("{}= is not a promise. The nearest one is {n}=. {HOW}", a.0)));
    }
    let kinds: Vec<&str> = KINDS.into_iter().filter(|k| get(k).is_some()).collect();
    let [kind] = kinds[..] else { return Err(format!("{}. {HOW}", if kinds.is_empty() { "it promises nothing" } else { "one <expect> holds one promise, so write a line for each" })) };
    let what = get("what").filter(|w| w.starts_with('#')).ok_or("it needs the id it is about, like what=\"#lid\"")?.to_string();
    let near = p.scene.unwrap_or(0);
    let id = what.split_whitespace().next().unwrap_or("").to_string();
    if cause::says(&what) && !["with", "before"].contains(&kind) {
        return Err(format!("what=\"{what}\" is a moment, and {kind}= is about a thing. Write what=\"{id}\" and give the moment as at=\"{what}\""));
    }
    let who = track::find(film, &id, near).ok_or_else(|| nameless(film, &id))?;
    let scene = who.scene();
    if film.scenes.get(near).is_none() {
        return Err("its scene can't be read".into());
    }
    let base = p.scene.map_or(0.0, |s| film.scenes[s].start);
    let end = p.scene.map_or(film.end(), |s| base + film.reads(&film.scenes[s])) - 1.0 / film.fps as f64;
    let time = |k: &str| -> Result<Option<f64>, String> {
        let Some(v) = get(k) else { return Ok(None) };
        if v == "end" {
            return Ok(Some(end));
        }
        if v == "start" {
            return Ok(Some(base));
        }
        if v.starts_with('#') {
            return cause::parse(v).and_then(|_| moment(film, v, near)).map(|m| Some(m.1)).map_err(|m| format!("{k}=\"{v}\": {m}"));
        }
        let t = v.parse::<f64>().ok().map_or_else(|| seconds(v), Ok).map_err(|_| format!("{k}=\"{v}\" is not a time. Write seconds, \"end\", or a cause like \"#lid lands\""))?;
        if base + t > end + 0.05 {
            return Err(format!("{k}=\"{v}\" is after its scene ends ({} s)", neat(end - base)));
        }
        Ok(Some((base + t).min(end)))
    };
    let ask = Ask { film, p, what, who, scene, at: time("at")?, from: time("from")?, to: time("to")? };
    if ask.at.is_some() && (ask.from.is_some() || ask.to.is_some()) {
        return Err("give at= for one moment, or from= and to= for a stretch, not both".into());
    }
    if ask.span().1 < ask.span().0 - 1e-6 {
        return Err(format!("to comes before from: {} s and {} s", neat(ask.span().1), neat(ask.span().0)));
    }
    let v = get(kind).unwrap_or("");
    match kind {
        "fills" => ask.fills(v),
        "moves" => ask.moves(v),
        "touches" => ask.touches(v),
        "stays" => ask.stays(v),
        "with" => ask.with(v),
        "before" => ask.before(v),
        _ => ask.still(v),
    }
}

pub fn answers(film: &Film) -> (Vec<String>, Vec<Problem>) {
    let (mut kept, mut bad) = (vec![], vec![]);
    for p in &film.pledges {
        let line = if p.line > 0 { format!(" (line {})", p.line) } else { String::new() };
        let place = |s: Option<usize>| s.and_then(|s| film.scenes.get(s)).map_or("film".to_string(), |s| s.id.clone());
        match one(film, p) {
            Ok(a) if a.kept => kept.push(format!("{}{line}", a.said)),
            Ok(a) => bad.push(Problem { error: true, code: "broken", text: format!("{}{line}", a.said), place: place(Some(a.scene)), time: a.time }),
            Err(m) => bad.push(Problem { error: true, code: "expect", text: format!("{}{line}: {m}", p.text), place: place(p.scene), time: None }),
        }
    }
    (kept, bad)
}
