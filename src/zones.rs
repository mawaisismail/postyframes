use crate::film::{Film, Kind, Problem};
use std::collections::BTreeMap;
use vello_cpu::kurbo::Rect;

pub struct Zone {
    pub app: &'static str,
    pub name: &'static str,
    pub free: &'static [[f64; 4]],
    pub date: &'static str,
    pub link: &'static str,
}

pub const SIZE: (f64, f64) = (1080.0, 1920.0);

pub const ZONES: [Zone; 4] = [
    Zone { app: "shorts", name: "Shorts", free: &[[48.0, 288.0, 888.0, 1248.0]], date: "file of 2025-05-26", link: "https://services.google.com/fh/files/misc/universalsafezones-youtube.pdf" },
    Zone { app: "tiktok", name: "TikTok", free: &[[120.0, 240.0, 960.0, 840.0], [120.0, 240.0, 780.0, 1260.0]], date: "file of 2025-04-15", link: "https://ads.tiktok.com/help/article/tiktok-auction-in-feed-ads" },
    Zone { app: "reels", name: "Reels", free: &[[65.0, 269.0, 1015.0, 1248.0]], date: "page read 2026-12-23", link: "https://www.facebook.com/business/ads-guide/update/video/instagram-reels" },
    Zone { app: "stories", name: "Stories", free: &[[65.0, 269.0, 1015.0, 1248.0]], date: "page read 2026-12-23", link: "https://www.facebook.com/business/ads-guide/update/video/instagram-story" },
];

const FEED: [&str; 3] = ["tiktok", "reels", "shorts"];
const STEP: f64 = 0.2;
const HELD: f64 = 0.6;
const SLACK: f64 = 0.012;
const MOST: usize = 5;

fn tall(w: f64, h: f64) -> bool {
    h >= w * 1.5
}

fn zone(app: &str) -> Option<&'static Zone> {
    ZONES.iter().find(|z| z.app == app)
}

pub fn named(list: &str) -> Result<Vec<&'static str>, String> {
    let mut out: Vec<&'static str> = vec![];
    for k in list.split([' ', ',']).filter(|k| !k.is_empty()) {
        let z = zone(&k.to_lowercase()).ok_or(format!("<film for=\"{list}\">: \"{k}\" is not known. Use tiktok, reels, stories, shorts, one or more, like for=\"tiktok reels\""))?;
        if !out.contains(&z.app) {
            out.push(z.app);
        }
    }
    Ok(out)
}

pub fn meant(text: &str) -> Vec<&'static str> {
    const LIST: [&str; 13] = ["instagram", "facebook", "youtube", "tiktok", "tiktoks", "reels", "reel", "shorts", "stories", "and", "or", "an", "a"];
    const THING: [&str; 9] = ["ad", "ads", "video", "videos", "film", "films", "clip", "clips", "post"];
    let words: Vec<String> = text.split_inclusive(['.', '!', '?', '\n']).flat_map(|s| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).chain([".".to_string()]).collect::<Vec<_>>()).collect();
    let mut out = vec![];
    for (i, w) in words.iter().enumerate() {
        let before = words[..i].iter().rev().find(|k| !LIST.contains(&k.as_str())).map_or("", |k| k.as_str());
        let near = i.checked_sub(1).map_or("", |k| words[k].as_str());
        let app = match w.as_str() {
            "tiktok" | "tiktoks" => "tiktok",
            "reels" | "reel" if w == "reels" || ["instagram", "facebook"].contains(&near) => "reels",
            "shorts" if near == "youtube" || words.iter().any(|k| ["youtube", "tiktok", "reels"].contains(&k.as_str())) => "shorts",
            "stories" if ["instagram", "facebook"].contains(&near) => "stories",
            _ => continue,
        };
        let thing = words.get(i + 1).is_some_and(|k| THING.contains(&k.as_str()));
        if (["for", "platform", "platforms", "channel", "channels"].contains(&before) || thing) && !out.contains(&app) {
            out.push(app);
        }
    }
    out
}

fn scaled(z: &Zone, w: f64, h: f64) -> Vec<Rect> {
    let (x, y) = (w / SIZE.0, h / SIZE.1);
    z.free.iter().map(|f| Rect::new(f[0] * x, f[1] * y, f[2] * x, f[3] * y)).collect()
}

fn shared(apps: &[&str], w: f64, h: f64) -> Vec<Rect> {
    let mut all = vec![Rect::new(0.0, 0.0, w, h)];
    for z in apps.iter().filter_map(|a| zone(a)) {
        let own = scaled(z, w, h);
        all = all.iter().flat_map(|a| own.iter().map(|b| a.intersect(*b))).filter(|r| r.area() > 0.0).collect();
    }
    all
}

pub fn told(apps: &[&str]) -> String {
    let all: Vec<String> = list(apps).iter().filter_map(|a| zone(a)).map(|z| format!("{} ads ({}, {})", z.name, z.date, z.link)).collect();
    format!("the free box of {}", all.join(" and "))
}

fn list<'a>(apps: &[&'a str]) -> Vec<&'a str> {
    if apps.is_empty() { vec!["shorts"] } else { apps.to_vec() }
}

pub fn talk(w: f64, h: f64, apps: &[&str]) -> Option<Rect> {
    if !tall(w, h) {
        return None;
    }
    shared(&list(apps), w, h).into_iter().max_by(|a, b| a.y1.total_cmp(&b.y1).then(a.width().total_cmp(&b.width())))
}

struct Outside {
    scene: usize,
    who: String,
    ink: Rect,
    from: f64,
    to: f64,
}

fn seen(film: &Film) -> Vec<Outside> {
    let (w, h) = (film.w as f64, film.h as f64);
    let full = Rect::new(0.0, 0.0, w, h);
    let least = w * 0.025;
    let mut all: BTreeMap<(usize, usize, usize), Vec<(f64, Rect, String)>> = BTreeMap::new();
    for k in 0..(film.end() / STEP).ceil() as usize {
        let t = (k as f64 * STEP + 0.001).min(film.end() - 0.001);
        for f in &crate::draw::shot(film, t).facts {
            let n = &film.scenes[f.scene].nodes[f.node];
            if f.opacity < 0.5 || n.quiet {
                continue;
            }
            let label = n.label.to_lowercase();
            let brand = ["logo", "brand", "wordmark"].iter().any(|k| label.contains(k));
            let mut keep = |part: usize, r: Rect, who: String| {
                if r.intersect(full).area() > r.area() * 0.5 && r.width() < w && r.height() < h * 0.6 {
                    all.entry((f.scene, f.node, part)).or_default().push((t, r, who));
                }
            };
            match &n.kind {
                Kind::Text(x) => {
                    let Some(r) = f.ink.iter().copied().reduce(|a, b| a.union(b)) else { continue };
                    let who = if n.label.starts_with(".pf-cap") || n.parents.iter().any(|p| film.scenes[f.scene].nodes[*p].label.starts_with(".pf-cap")) { "a caption".to_string() } else { format!("{} \"{}\"", n.label.split(" \"").next().unwrap_or(&n.label), crate::tree::short(&x.words.split_whitespace().collect::<Vec<_>>().join(" "), 40)) };
                    if x.words.chars().any(char::is_alphanumeric) && r.height() >= least {
                        keep(0, r, who);
                    }
                }
                Kind::Drawing(d) => {
                    for word in f.words.iter().filter(|x| x.2 >= least && x.3 > 0.5) {
                        if let Some((said, _)) = d.pieces.get(word.0).and_then(|p| p.word.as_ref()) {
                            keep(word.0 + 1, word.1, format!("\"{}\" in the drawing", crate::tree::short(said.trim(), 40)));
                        }
                    }
                    if d.photo || brand {
                        if let Some(r) = f.drawn.iter().copied().reduce(|a, b| a.union(b)) {
                            keep(0, r, n.label.clone());
                        }
                    }
                }
                Kind::Image(..) if brand => keep(0, f.rect, n.label.clone()),
                _ => {}
            }
        }
    }
    let far = |a: &Rect, b: &Rect| (a.center() - b.center()).hypot() < h * 0.012;
    let mut out = vec![];
    for ((scene, ..), seen) in all {
        let mut from = 0;
        for i in 1..=seen.len() {
            if i < seen.len() && seen[i].0 - seen[i - 1].0 < STEP * 1.5 && far(&seen[i].1, &seen[i - 1].1) && seen[i].2 == seen[i - 1].2 {
                continue;
            }
            let run = &seen[from..i];
            from = i;
            let (a, b) = (run[0].0, run[run.len() - 1].0 + STEP);
            if b - a >= HELD {
                out.push(Outside { scene, who: run[0].2.clone(), ink: run[run.len() / 2].1, from: a, to: b.min(film.end()) });
            }
        }
    }
    out
}

fn step(r: Rect, boxes: &[Rect]) -> Option<(f64, f64)> {
    let shift = |a0: f64, a1: f64, b0: f64, b1: f64| if a0 < b0 { b0 - a0 } else if a1 > b1 { b1 - a1 } else { 0.0 };
    boxes.iter().filter(|b| r.width() <= b.width() && r.height() <= b.height()).map(|b| (shift(r.x0, r.x1, b.x0, b.x1), shift(r.y0, r.y1, b.y0, b.y1))).min_by(|a, b| (a.0.abs() + a.1.abs()).total_cmp(&(b.0.abs() + b.1.abs())))
}

fn way((x, y): (f64, f64)) -> String {
    let part = |v: f64, less: &str, more: &str| (v.abs() >= 1.0).then(|| format!("{} {:.0} px", if v < 0.0 { less } else { more }, v.abs().ceil()));
    [part(y, "up", "down"), part(x, "left", "right")].into_iter().flatten().collect::<Vec<_>>().join(" and ")
}

fn reason(z: &Zone, r: Rect, w: f64, h: f64) -> Option<String> {
    let own = scaled(z, w, h);
    let slack = w * SLACK;
    let near = own.iter().map(|b| {
        let over = [(r.y1 - b.y1, format!("below y {:.0}", b.y1)), (b.y0 - r.y0, format!("above y {:.0}", b.y0)), (r.x1 - b.x1, format!("right of x {:.0}", b.x1)), (b.x0 - r.x0, format!("left of x {:.0}", b.x0))];
        let over: Vec<(f64, String)> = over.into_iter().filter(|o| o.0 > slack).collect();
        (over.iter().map(|o| o.0).sum::<f64>(), over)
    }).min_by(|a, b| a.0.total_cmp(&b.0))?;
    (!near.1.is_empty()).then(|| format!("{} {}", z.name, near.1.into_iter().map(|o| o.1).collect::<Vec<_>>().join(" and ")))
}

fn lines(film: &Film, apps: &[&str]) -> Vec<(usize, f64, f64, String)> {
    let (w, h) = (film.w as f64, film.h as f64);
    let boxes = shared(apps, w, h);
    let mut out: Vec<(usize, f64, f64, String)> = vec![];
    for x in seen(film) {
        let why: Vec<String> = apps.iter().filter_map(|a| zone(a)).filter_map(|z| reason(z, x.ink, w, h)).collect();
        if why.is_empty() {
            continue;
        }
        let r = x.ink;
        let cure = step(r, &boxes).map_or_else(|| {
            let most = boxes.iter().max_by(|a, b| a.area().total_cmp(&b.area())).copied().unwrap_or_default();
            let k = (most.width() / r.width()).min(most.height() / r.height());
            format!("It is {:.0}×{:.0} px and the free box is {:.0}×{:.0} px (x {:.0} to {:.0}, y {:.0} to {:.0}): make it {:.2} times its size and put it there", r.width(), r.height(), most.width(), most.height(), most.x0, most.x1, most.y0, most.y1, (k * 100.0).floor() / 100.0)
        }, |s| format!("Move it {}", way(s)));
        let text = format!("{} (x {:.0} to {:.0}, y {:.0} to {:.0}) lies where the app may put its own buttons and text: {}. {cure}", x.who, r.x0, r.x1, r.y0, r.y1, why.join(", "));
        match out.iter_mut().find(|o| o.0 == x.scene && (o.3 == text || x.who == "a caption" && o.3.starts_with("a caption"))) {
            Some(o) => o.2 = o.2.max(x.to),
            None => out.push((x.scene, x.from, x.to, text)),
        }
    }
    out
}

pub fn problems(film: &Film, wish: Vec<&'static str>) -> Vec<Problem> {
    let first = film.scenes.first().map_or(String::new(), |s| s.id.clone());
    let warn = |text: String, place: String, time| Problem { error: false, code: "under-buttons", text, place, time };
    if !tall(film.w as f64, film.h as f64) {
        return if film.posts.is_empty() { vec![] } else { vec![warn(format!("for=\"{}\" does nothing on a {}×{} film: the numbers are for tall ones, like 1080×1920", film.posts.join(" "), film.w, film.h), first, None)] };
    }
    let apps = if film.posts.is_empty() { wish } else { film.posts.clone() };
    if apps.is_empty() {
        return vec![];
    }
    let all = lines(film, &apps);
    let more = all.len().saturating_sub(MOST);
    let mut out: Vec<Problem> = all.into_iter().take(MOST).map(|(s, from, to, text)| warn(text, film.scenes[s].id.clone(), Some((from, to)))).collect();
    if let Some(p) = out.last_mut().filter(|_| more > 0) {
        p.text += &format!(". {more} more like this: postyframes facts lists them");
    }
    if let Some(p) = out.first_mut() {
        p.text += ". The numbers are those for ads; no app publishes any for normal posts";
    }
    out
}

pub fn facts(film: &Film, most: usize) -> String {
    if !tall(film.w as f64, film.h as f64) {
        return String::new();
    }
    let apps: Vec<&str> = if film.posts.is_empty() { FEED.to_vec() } else { film.posts.clone() };
    let all = lines(film, &apps);
    let names: Vec<&str> = apps.iter().filter_map(|a| zone(a)).map(|z| z.name).collect();
    let boxes: Vec<String> = shared(&apps, film.w as f64, film.h as f64).iter().map(|b| format!("x {:.0} to {:.0}, y {:.0} to {:.0}", b.x0, b.x1, b.y0, b.y1)).collect();
    if all.is_empty() {
        return format!("Free of the buttons of {}: every word and logo\n", names.join(", "));
    }
    let mut out = format!("Under the buttons of {}. Free in all of them: {}. Numbers for ads, none are published for normal posts:\n", names.join(", "), boxes.join(", or "));
    all.iter().take(most).for_each(|l| out += &format!("  {:.1}–{:.1} s  {}\n", l.1, l.2, l.3));
    if all.len() > most {
        return out + &format!("  and {} more, with the sources of the numbers: postyframes facts\n", all.len() - most);
    }
    for z in apps.iter().filter_map(|a| zone(a)) {
        out += &format!("  {}: {}, {}\n", z.name, z.date, z.link);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tall_film_has_a_free_box() {
        assert_eq!(talk(1080.0, 1920.0, &[]), Some(Rect::new(48.0, 288.0, 888.0, 1248.0)));
        assert_eq!(talk(540.0, 960.0, &[]), Some(Rect::new(24.0, 144.0, 444.0, 624.0)));
        assert_eq!(talk(1080.0, 1920.0, &["tiktok", "reels", "shorts"]), Some(Rect::new(120.0, 288.0, 780.0, 1248.0)));
        assert!(talk(1920.0, 1080.0, &[]).is_none() && talk(1080.0, 1080.0, &[]).is_none() && talk(1080.0, 1350.0, &[]).is_none());
        assert!(ZONES.iter().all(|z| z.link.starts_with("https://") && z.date.chars().filter(char::is_ascii_digit).count() == 8));
    }

    #[test]
    fn the_way_out_is_the_shortest_one_and_follows_the_step_in_the_corner() {
        let at = |x: f64, y: f64, apps: &[&str]| step(Rect::new(x, y, x + 300.0, y + 100.0), &shared(apps, 1080.0, 1920.0));
        assert_eq!(at(640.0, 600.0, &["tiktok"]), Some((0.0, 0.0)));
        assert_eq!(at(640.0, 800.0, &["tiktok"]), Some((0.0, -60.0)));
        assert_eq!(at(500.0, 1100.0, &["tiktok"]), Some((-20.0, 0.0)));
        assert_eq!(at(300.0, 1750.0, &["tiktok", "reels", "shorts"]), Some((0.0, -602.0)));
        assert_eq!(step(Rect::new(0.0, 0.0, 1000.0, 100.0), &shared(&["tiktok"], 1080.0, 1920.0)), None);
        assert_eq!(way((-20.0, -602.0)), "up 602 px and left 20 px");
    }

    #[test]
    fn a_brief_says_where_a_film_goes_only_when_it_does() {
        assert_eq!(meant("A 12 s vertical film for Instagram Reels, TikTok and YouTube Shorts."), ["reels", "tiktok", "shorts"]);
        assert_eq!(meant("Make a TikTok ad for a bakery"), ["tiktok"]);
        assert_eq!(meant("- **Platform:** TikTok / Reels"), ["tiktok", "reels"]);
        assert!(meant("New linen shorts for the summer. We tell stories. TikTok banned it; our reel of film").is_empty());
        assert!(named("tiktok, reels").is_ok_and(|a| a == ["tiktok", "reels"]) && named("insta").is_err());
    }
}
