use std::{path::{Path, PathBuf}, process::Command};

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(env!("CARGO_MANIFEST_DIR")).args(args).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("postyframes-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Tall,
    Square,
    Wide,
}
use Shape::*;

struct Case {
    name: &'static str,
    shape: Shape,
    style: &'static str,
    body: &'static str,
    mark: &'static str,
}

const fn case(name: &'static str, shape: Shape, style: &'static str, body: &'static str, mark: &'static str) -> Case {
    Case { name, shape, style, body, mark }
}

const CASES: [Case; 73] = [
    case("one word", Tall, "", "<p>Soup in <b>ten</b> minutes</p>", "on=\"'ten'\" look=\"ring\""),
    case("word after a line break", Tall, "", "<p>A long first line and then a <b>second</b> line follows it</p>", "on=\"'second'\" look=\"ring\""),
    case("phrase over two lines", Tall, "", "<p>Every one of them is <b>cooked slowly overnight</b> in clay</p>", "on=\"'cooked slowly overnight'\" look=\"ring\""),
    case("phrase over two lines, highlight", Tall, "", "<p>Every one of them is <b>cooked slowly overnight</b> in clay</p>", "on=\"'cooked slowly overnight'\" look=\"highlight\""),
    case("very long word", Tall, "p { font-size: 74px }", "<p>The <b>Donaudampfschifffahrt</b> starts</p>", "on=\"'Donaudampfschifffahrt'\" look=\"box\""),
    case("second place of a word", Square, "", "<p>one day, the next day, and <b>day</b> three</p>", "on=\"'day' 3\" look=\"ring\""),
    case("descenders", Square, "", "<p>Try the <b>gypsy</b> jazz</p>", "on=\"'gypsy'\" look=\"box\""),
    case("no descenders", Square, "", "<p>The <b>sun</b> is up</p>", "on=\"'sun'\" look=\"box\""),
    case("capitals", Square, "", "<p>It is <b>OPEN</b> now</p>", "on=\"'open'\" look=\"box\""),
    case("accents", Square, "p { line-height: 1.6 }", "<p>In <b>ÉTÉ</b> only</p>", "on=\"'ÉTÉ'\" look=\"box\""),
    case("underline", Wide, "", "<p>We asked <b>nine hundred</b> people</p>", "on=\"'nine hundred'\" look=\"underline\""),
    case("underline with descenders", Wide, "", "<p>We like <b>happy pigs</b> here</p>", "on=\"'happy pigs'\" look=\"underline\""),
    case("underline over two lines", Tall, "", "<p>Bread that is <b>baked every morning</b> here</p>", "on=\"'baked every morning'\" look=\"underline\""),
    case("ring by hand", Wide, "", "<p>We asked <b>nine hundred</b> people</p>", "on=\"'nine hundred'\" look=\"ring\" hand"),
    case("highlight by hand", Wide, "", "<p>We asked <b>nine hundred</b> people</p>", "on=\"'nine hundred'\" look=\"highlight\" hand"),
    case("underline by hand", Wide, "", "<p>We asked <b>nine hundred</b> people</p>", "on=\"'nine hundred'\" look=\"underline\" hand"),
    case("hebrew", Wide, "", "<p dir=\"rtl\">שלום <b>עולם</b> טוב מאוד</p>", "on=\"'עולם'\" look=\"ring\""),
    case("arabic", Wide, "", "<p dir=\"rtl\">مرحبا <b>بالعالم</b> الجميل</p>", "on=\"'بالعالم'\" look=\"box\""),
    case("arabic after a break", Tall, "", "<p dir=\"rtl\">هذا نص طويل جدا حتى ينتقل <b>السطر</b> الثاني هنا</p>", "on=\"'السطر'\" look=\"highlight\""),
    case("turned text", Square, "p { transform: rotate(-12deg) }", "<p>Only <b>today</b> here</p>", "on=\"'today'\" look=\"ring\""),
    case("turned a quarter", Square, "p { transform: rotate(90deg) }", "<p>Only <b>today</b></p>", "on=\"'today'\" look=\"box\""),
    case("turning text", Square, "@keyframes k { from { transform: rotate(-20deg) } to { transform: rotate(25deg) } } p { animation: k 2s linear }", "<p>Only <b>today</b></p>", "on=\"'today'\" look=\"ring\""),
    case("moving text", Wide, "@keyframes k { from { transform: translateX(-300px) } to { transform: translateX(320px) } } p { animation: k 2s ease-in-out }", "<p>Free <b>delivery</b></p>", "on=\"'delivery'\" look=\"ring\""),
    case("moving text, underline", Tall, "@keyframes k { from { transform: translateY(-400px) } to { transform: translateY(420px) } } p { animation: k 2s ease }", "<p>Free <b>coffee</b></p>", "on=\"'coffee'\" look=\"underline\""),
    case("growing text", Square, "@keyframes k { from { transform: scale(0.5) } to { transform: scale(1.4) } } p { animation: k 2s linear }", "<p>Now <b>open</b></p>", "on=\"'open'\" look=\"box\""),
    case("growing and highlight", Square, "@keyframes k { from { transform: scale(0.5) } to { transform: scale(1.4) } } p { animation: k 2s linear }", "<p>Now <b>open</b></p>", "on=\"'open'\" look=\"highlight\""),
    case("moving, turning, growing", Tall, "@keyframes k { from { transform: translate(-150px, 300px) rotate(14deg) scale(0.7) } to { transform: translate(120px, -300px) rotate(-10deg) scale(1.2) } } p { animation: k 2s linear }", "<p>Big <b>sale</b></p>", "on=\"'sale'\" look=\"ring\""),
    case("camera to an element", Tall, "", "<p id=\"p\">Order <b>today</b></p><div style=\"height: 500px\"></div><p>later</p><camera to=\"#p\" at=\"0.5s\" time=\"1s\"/>", "on=\"'today'\" look=\"ring\""),
    case("camera push", Wide, "", "<p>Order <b>today</b></p><camera to=\"all\" at=\"0s\" zoom=\"1.5\" time=\"2s\"/>", "on=\"'today'\" look=\"box\""),
    case("camera shake", Square, "", "<p>Order <b>today</b></p><camera shake=\"30\" at=\"0.5s\" time=\"1s\"/>", "on=\"'today'\" look=\"ring\""),
    case("words that come one by one", Tall, "p { animation: rise 0.3s }", "<p split=\"words\">Order it all <b>today</b> please</p>", "on=\"'today'\" look=\"ring\" at=\"0.8s\""),
    case("row in a list", Tall, "", "<div id=\"list\"><div class=\"r\">First</div><div class=\"r t\">Second</div><div class=\"r\">Third</div></div>", "on=\"#list row 2\" look=\"box\""),
    case("number in a text", Wide, "", "<p id=\"n\">From 12 to <b>48</b> cups</p>", "on=\"#n number 2\" look=\"ring\""),
    case("line of a text", Tall, "", "<p id=\"n\">First words<br/><b>second words</b><br/>third words</p>", "on=\"#n line 2\" look=\"box\""),
    case("element", Square, "", "<div class=\"t\" id=\"card\" style=\"width: 400px; height: 260px\"></div>", "on=\"#card\" look=\"box\""),
    case("element that slides", Wide, "@keyframes k { from { transform: translateX(0px) } to { transform: translateX(1100px) } } #card { animation: k 2s ease-in-out }", "<div class=\"t\" id=\"card\" style=\"width: 300px; height: 260px\"></div>", "on=\"#card\" look=\"ring\""),
    case("element that grows", Wide, "@keyframes k { from { transform: scale(0.4, 0.8) } to { transform: scale(1.6, 1.3) } } #card { animation: k 2s linear }", "<div class=\"t\" id=\"card\" style=\"width: 300px; height: 160px\"></div>", "on=\"#card\" look=\"box\""),
    case("part of a drawing", Square, "", "<svg viewBox=\"0 0 400 400\" style=\"width: 800px; height: 800px\"><circle cx=\"200\" cy=\"200\" r=\"150\" fill=\"#cccccc\"/><rect id=\"lid\" x=\"120\" y=\"90\" width=\"90\" height=\"50\" fill=\"#ff0000\"/></svg>", "on=\"#lid\" look=\"ring\""),
    case("moving part of a drawing", Square, "", "<svg viewBox=\"0 0 400 400\" style=\"width: 800px; height: 800px\"><circle cx=\"200\" cy=\"200\" r=\"150\" fill=\"#cccccc\"/><g id=\"arm\" transform=\"rotate({t*60} 200 200)\"><rect x=\"280\" y=\"180\" width=\"70\" height=\"40\" fill=\"#ff0000\"/></g></svg>", "on=\"#arm\" look=\"box\""),
    case("word in a drawing", Wide, "", "<svg viewBox=\"0 0 800 400\" style=\"width: 1400px; height: 700px\"><text x=\"100\" y=\"200\" font-size=\"70\" fill=\"#333333\">Plan</text><text x=\"400\" y=\"260\" font-size=\"70\" fill=\"#ff0000\">Growth</text></svg>", "on=\"'Growth'\" look=\"ring\""),
    case("place in a picture", Wide, "", "<img id=\"photo\" src=\"photo.png\" style=\"width: 1200px; height: 800px\"/>", "on=\"#photo 60% 30% 12% 20%\" look=\"box\""),
    case("picture cut by cover, tall", Tall, "", "<img id=\"photo\" src=\"photo.png\" style=\"width: 900px; height: 1400px; object-fit: cover\"/>", "on=\"#photo 60% 30% 12% 20%\" look=\"box\""),
    case("picture cut by cover, flat", Wide, "", "<img id=\"photo\" src=\"photo.png\" style=\"width: 1700px; height: 700px; object-fit: cover\"/>", "on=\"#photo 60% 30% 12% 20%\" look=\"ring\""),
    case("picture inside contain", Square, "", "<img id=\"photo\" src=\"photo.png\" style=\"width: 900px; height: 900px; object-fit: contain\"/>", "on=\"#photo 60% 30% 12% 20%\" look=\"box\""),
    case("picture that moves and grows", Tall, "@keyframes k { from { transform: scale(1) } to { transform: scale(1.5) translateX(-90px) } } #photo { animation: k 2s linear }", "<img id=\"photo\" src=\"photo.png\" style=\"width: 900px; height: 1200px; object-fit: cover\"/>", "on=\"#photo 60% 30% 12% 20%\" look=\"box\""),
    case("object in 3D", Wide, "", "<world light=\"soft\" style=\"position: absolute; inset: 0px\"><mesh id=\"cube\" shape=\"box\" size=\"1\" pos=\"{t - 1} 0.5 0\" color=\"#ff0000\"/><mesh shape=\"box\" size=\"0.6\" pos=\"-2 0.3 -1\" color=\"#cccccc\"/><shot on=\"cube\" angle=\"{20 - t*20}\" fill=\"0.4\" still/></world>", "on=\"#cube\" look=\"box\""),
    case("object in 3D, tall", Tall, "", "<world light=\"soft\" style=\"position: absolute; inset: 0px\"><mesh id=\"ball\" shape=\"sphere\" size=\"1\" pos=\"0 {0.5 + t*0.5} 0\" color=\"#ff0000\"/><shot on=\"ball\" angle=\"{t*20}\" fill=\"0.4\" still/></world>", "on=\"#ball\" look=\"ring\""),
    case("joint in 3D", Square, "", "<world light=\"soft\" style=\"position: absolute; inset: 0px\"><group id=\"crane\"><mesh shape=\"box\" size=\"0.2 1.6 0.2\" pos=\"0 0.8 0\" color=\"#cccccc\"/><group id=\"boom\" pos=\"0 1.6 0\" turn=\"0 0 {t*30 - 20}\"><mesh shape=\"box\" size=\"1.2 0.2 0.2\" pos=\"0.7 0 0\" color=\"#ff0000\"/></group></group><shot on=\"crane\" angle=\"{10 - t*10}\" fill=\"0.8\" still/></world>", "on=\"#boom\" look=\"box\""),
    case("arrow", Wide, "", "<p>Free <b>delivery</b> in town</p>", "on=\"'delivery'\" look=\"arrow\" label=\"new\""),
    case("arrow on a moving word", Tall, "@keyframes k { from { transform: translateY(-300px) } to { transform: translateY(300px) } } p { animation: k 2s ease-in-out }", "<p>Free <b>delivery</b></p>", "on=\"'delivery'\" look=\"arrow\" label=\"new\""),
    case("label in a full text", Square, "", "<p>Free delivery in every part of the <b>town</b> all day long and also at night</p>", "on=\"'town'\" look=\"label\" label=\"new\""),
    case("bracket", Tall, "", "<div class=\"t\" id=\"card\" style=\"width: 400px; height: 260px\"></div>", "on=\"#card\" look=\"bracket\""),
    case("words with a name of their own", Wide, "", "<p>It is <span id=\"n\" class=\"hot\">free</span> now</p>", "on=\"#n\" look=\"ring\""),
    case("story: words make room", Tall, "", "<p id=\"a\">Order <b>today</b></p><p id=\"b\">Fresh bread</p><p id=\"c\">Hot soup</p><story>wait 0.4s; add #b; add #c; wait 1s</story>", "on=\"'today'\" look=\"ring\""),
    case("box between two words", Wide, "p { font-size: 60px }", "<p>warm dinner <b>today</b> please</p>", "on=\"'today'\" look=\"box\""),
    case("ring between two words", Wide, "p { font-size: 60px }", "<p>warm dinner <b>today</b> please</p>", "on=\"'today'\" look=\"ring\""),
    case("ring in small text", Tall, "p { font-size: 44px }", "<p>Bring your own cup and pay <b>less</b> for every coffee</p>", "on=\"'less'\" look=\"ring\""),
    case("story: words glide to new lines", Tall, ".small { font-size: 60px }", "<p id=\"a\">Order your warm dinner <b>today</b> please</p><story>wait 0.4s; mark #a small for 0.9s; wait 1s</story>", "on=\"'today'\" look=\"box\""),
    case("story: highlight on gliding words", Tall, ".small { font-size: 60px }", "<p id=\"a\">Order your warm dinner <b>today</b> please</p><story>wait 0.4s; mark #a small for 0.9s; wait 1s</story>", "on=\"'today'\" look=\"highlight\""),
    case("story: words travel to another box", Square, "", "<div id=\"one\"><p>Pay <b>today</b></p></div><div id=\"two\"><p style=\"font-size: 60px\">Paid <b>today</b></p></div><story>at 0.5s: #one becomes #two for 0.6s; wait 1.5s</story>", "on=\"#two 'today'\" look=\"ring\" at=\"0.5s\""),
    case("story: a row moves up", Tall, ".r { color: #bbbbbb }", "<div id=\"list\"><div class=\"r\" id=\"x\">First</div><div class=\"r\" id=\"y\">Second</div><div class=\"r t\" id=\"z\">Third</div></div><story>wait 0.4s; move #z first; wait 1s</story>", "on=\"#z\" look=\"box\""),
    case("story: camera looks", Square, "", "<p id=\"a\">Order <b>today</b></p><p id=\"b\">Hot soup</p><story>wait 0.3s; look #a; look all</story>", "on=\"'today'\" look=\"box\""),
    case("story: second board", Wide, "", "<board id=\"a\"><p>One day</p></board><board id=\"b\"><p>Order <b>today</b></p></board><story>look #b; wait 2s</story>", "on=\"'today'\" look=\"ring\" at=\"1.1s\""),
    case("story: typed words", Square, "", "<p id=\"a\">Pay <b>today</b></p><story>type #a for 0.7s; wait 2s</story>", "on=\"'today'\" look=\"ring\" at=\"1.1s\""),
    case("story: a pressed button", Square, "", "<div id=\"a\"><p><b>Order</b></p></div><p>right now</p><story>tap #a; wait 2s</story>", "on=\"'Order'\" look=\"box\""),
    case("story: a counted number", Square, "", "<p>It costs</p><p class=\"hot\" id=\"n\">4800</p><story>wait 0.2s; count #n for 1s; wait 1s</story>", "on=\"#n\" look=\"ring\""),
    case("script: words it writes later", Square, "", "<p id=\"a\">Please wait here</p><script>setTimeout(() => { document.getElementById(\"a\").innerHTML = \"Order it <span class='hot'>today</span> please\" }, 400)</script>", "on=\"'today'\" look=\"ring\" at=\"0.5s\""),
    case("script: an element it makes", Square, "", "<p>Fresh bread</p><div id=\"box\"></div><script>const p = document.createElement(\"p\"); p.innerHTML = \"Order <span class='hot'>today</span>\"; document.getElementById(\"box\").append(p)</script>", "on=\"'today'\" look=\"ring\""),
    case("script: words it moves", Wide, "", "<p id=\"a\">Free <b>coffee</b></p><script>const a = document.getElementById(\"a\"); eachFrame(t => { a.style.transform = `translate(${t * 200 - 200}px, ${Math.sin(t * 3) * 200}px)` })</script>", "on=\"'coffee'\" look=\"box\""),
    case("script: a shape it moves", Square, "", "<svg viewBox=\"0 0 400 400\" style=\"width: 800px; height: 800px\"><rect id=\"lid\" x=\"20\" y=\"90\" width=\"90\" height=\"50\" fill=\"#ff0000\"/></svg><script>const lid = document.getElementById(\"lid\"); eachFrame(t => lid.setAttribute(\"x\", 20 + t * 100))</script>", "on=\"#lid\" look=\"box\""),
    case("script: a word in a drawing it moves", Wide, "", "<svg viewBox=\"0 0 800 400\" style=\"width: 1400px; height: 700px\"><text x=\"100\" y=\"80\" font-size=\"60\" fill=\"#333333\">Plan</text><text id=\"g\" x=\"100\" y=\"260\" font-size=\"60\" fill=\"#ff0000\">Growth</text></svg><script>const g = document.getElementById(\"g\"); eachFrame(t => g.setAttribute(\"x\", 100 + t * 150))</script>", "on=\"'Growth'\" look=\"box\""),
    case("a word in a drawing with a formula", Wide, "", "<svg viewBox=\"0 0 800 400\" style=\"width: 1400px; height: 700px\"><text x=\"{100 + t*150}\" y=\"260\" font-size=\"60\" fill=\"#ff0000\">Growth</text></svg>", "on=\"'Growth'\" look=\"box\""),
    case("object in 3D that makes room for words", Tall, "p { position: absolute; left: 60px; top: 60px }", "<world light=\"soft\" style=\"position: absolute; inset: 0px\"><mesh id=\"cube\" shape=\"box\" size=\"1\" pos=\"0 0.5 0\" color=\"#ff0000\"/><shot on=\"cube\" angle=\"{20 - t*20}\" clear=\"top\" still/></world><p>Warm all winter, every day and every night</p>", "on=\"#cube\" look=\"box\""),
];

fn size(s: Shape) -> (u32, u32) {
    match s {
        Tall => (1080, 1920),
        Square => (1080, 1080),
        Wide => (1920, 1080),
    }
}

fn film(c: &Case, mark: bool) -> String {
    let (w, h) = size(c.shape);
    let body = c.body.replace("<b>", "<span class=\"hot\">").replace("</b>", "</span>");
    let at = if c.mark.contains(" at=") { "" } else { " at=\"0.05s\"" };
    let mark = if mark { format!("<mark {}{at} time=\"0.1s\" color=\"#0000ff\"/>", c.mark) } else { String::new() };
    format!("<film width=\"{w}\" height=\"{h}\" fps=\"30\"><style>film {{ background: #ffffff; color: #333333; font-family: Inter }} p {{ margin: 0px; font-size: 96px; font-weight: 700; line-height: 1.35 }} .hot {{ color: #ff0000 }} .t {{ background: #ff0000 }} .r {{ width: 700px; height: 120px; margin: 24px; font-size: 48px }} {}</style><scene id=\"s\" duration=\"{}\">{body}{mark}</scene></film>", c.style, if c.body.contains("<story>") { "story" } else { "2s" })
}

fn photo(to: &Path) {
    let (w, h) = (1500u32, 1000u32);
    let mut p = image::RgbImage::from_fn(w, h, |x, y| {
        let v = 150 + ((x * 7 + y * 13 + x * y / 9) % 60) as u8;
        image::Rgb([v, v, v])
    });
    for y in 300..500 {
        for x in 900..1080 {
            p.put_pixel(x, y, image::Rgb([255, 0, 0]));
        }
    }
    p.save(to).unwrap();
}

#[derive(Clone, Copy, Debug)]
struct Area {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

fn turn(c: &Case, t: f64) -> f64 {
    match c.name {
        "turned text" => -12.0,
        "turning text" => -20.0 + 22.5 * t,
        "moving, turning, growing" => 14.0 - 12.0 * t,
        _ => 0.0,
    }
}

fn found(p: &image::RgbImage, angle: f64, is: impl Fn([u8; 3]) -> bool) -> Option<Area> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let half = (sin.abs() + cos.abs()) / 2.0;
    let mut a = Area { x0: f64::MAX, y0: f64::MAX, x1: f64::MIN, y1: f64::MIN };
    for (x, y, c) in p.enumerate_pixels().filter(|c| is(c.2.0)) {
        let _ = c;
        let (x, y) = (x as f64 + 0.5, y as f64 + 0.5);
        let (x, y) = (x * cos + y * sin, y * cos - x * sin);
        a = Area { x0: a.x0.min(x - half), y0: a.y0.min(y - half), x1: a.x1.max(x + half), y1: a.y1.max(y + half) };
    }
    (a.x1 > a.x0).then_some(a)
}

fn red(c: [u8; 3]) -> bool {
    c[0] as i32 - c[1] as i32 > 70 && c[0] as i32 - c[2] as i32 > 70
}

fn blue(c: [u8; 3]) -> bool {
    c[2] as i32 - c[0] as i32 > 45 && c[2] as i32 - c[1] as i32 > 45
}

fn dark(p: &image::RgbImage) -> usize {
    p.pixels().filter(|c| c.0.iter().all(|v| *v < 90)).count()
}

fn nearest(p: &image::RgbImage, most: i64) -> i64 {
    let (w, h) = (p.width() as i64, p.height() as i64);
    let hot: Vec<(i64, i64)> = p.enumerate_pixels().filter(|c| red(c.2.0)).map(|c| (c.0 as i64, c.1 as i64)).collect();
    let mut best = most;
    for (x, y) in hot {
        for dy in -best + 1..best {
            for dx in -best + 1..best {
                let (a, b) = (x + dx, y + dy);
                let d = ((dx * dx + dy * dy) as f64).sqrt() as i64;
                if d < best && a >= 0 && b >= 0 && a < w && b < h && blue(p.get_pixel(a as u32, b as u32).0) {
                    best = d;
                }
            }
        }
    }
    best
}

fn beside(p: &image::RgbImage) -> i64 {
    let (w, h) = (p.width() as i64, p.height() as i64);
    let mut best = 6;
    for (x, y, _) in p.enumerate_pixels().filter(|c| c.2.0.iter().all(|v| *v < 90)) {
        for dy in -best + 1..best {
            for dx in -best + 1..best {
                let (a, b) = (x as i64 + dx, y as i64 + dy);
                let d = ((dx * dx + dy * dy) as f64).sqrt() as i64;
                if d < best && a >= 0 && b >= 0 && a < w && b < h && blue(p.get_pixel(a as u32, b as u32).0) {
                    best = d;
                }
            }
        }
    }
    best
}

fn judge(c: &Case, t: f64, with: &image::RgbImage, plain: &image::RgbImage) -> Result<f64, String> {
    let hot = found(plain, turn(c, t), red).ok_or("no target in the picture")?;
    let mark = found(with, turn(c, t), blue).ok_or("no mark in the picture")?;
    let look = c.mark.split("look=\"").nth(1).and_then(|l| l.split('"').next()).unwrap_or("");
    let hand = c.mark.contains(" hand");
    let near = nearest(with, 6);
    let lost = dark(plain).saturating_sub(dark(with));
    if matches!(look, "ring" | "box") && !hand && !matches!(c.name, "story: typed words" | "a language") && beside(with) < 3 {
        return Err(format!("its line is {} px from another word", beside(with)));
    }
    let gaps = [hot.x0 - mark.x0, mark.x1 - hot.x1, hot.y0 - mark.y0, mark.y1 - hot.y1];
    let (dx, dy) = ((mark.x0 + mark.x1 - hot.x0 - hot.x1) / 2.0, (mark.y0 + mark.y1 - hot.y0 - hot.y1) / 2.0);
    let say = |why: &str| Err(format!("{why}: target {hot:?}, mark {mark:?}, gaps {gaps:?}, nearest {near}, dark px lost {lost}"));
    if look != "highlight" && lost > 12 && c.name != "story: typed words" {
        return say("it covers other words");
    }
    match look {
        "ring" | "box" => {
            let loose = if hand { 14.0 } else { 2.5 };
            if gaps.iter().any(|g| *g < 3.0) {
                return say("a part of the target is outside");
            }
            if gaps.iter().any(|g| *g > 95.0) {
                return say("too much room");
            }
            if near < 2 {
                return say("it touches the target");
            }
            if dx.abs() > loose || dy.abs() > loose {
                return say("not centred");
            }
            Ok(dx.hypot(dy))
        }
        "highlight" => {
            if gaps.iter().any(|g| *g < -0.5) || gaps.iter().any(|g| *g > 40.0) {
                return say("the band does not fit");
            }
            Ok(dx.abs())
        }
        "underline" => {
            if gaps[0].abs() > 14.0 || gaps[1].abs() > 14.0 {
                return say("the line does not begin and end with the words");
            }
            if gaps[3] < 0.0 && !c.name.contains("descenders") && !c.name.contains("two lines") || gaps[3] > 40.0 {
                return say("the line is not under the words");
            }
            if !c.name.contains("two lines") && mark.y0 < hot.y0 + (hot.y1 - hot.y0) * 0.6 {
                return say("the line crosses the words");
            }
            Ok(dx.abs())
        }
        "bracket" => {
            if dy.abs() > 2.5 || near < 2 || gaps[0].max(gaps[1]) > 60.0 {
                return say("the bracket does not stand beside it");
            }
            Ok(dy.abs())
        }
        _ => {
            let wide = nearest(with, 46);
            if !(2..46).contains(&wide) {
                return say(&format!("its point is {wide} px from the target"));
            }
            Ok(0.0)
        }
    }
}

fn frames(file: &Path, times: &[String]) -> Vec<image::RgbImage> {
    let out = file.with_extension("png");
    let (code, text) = run(&["still", file.to_str().unwrap(), "--at", &times.join(","), "--big", "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    times.iter().map(|t| {
        let name = if times.len() == 1 { out.clone() } else { PathBuf::from(format!("{}-{t}.png", out.to_str().unwrap().trim_end_matches(".png"))) };
        let p = image::open(&name).unwrap_or_else(|e| panic!("{}: {e}\n{text}", name.display())).to_rgb8();
        if std::env::var_os("MARKS_KEEP").is_none() {
            let _ = std::fs::remove_file(name);
        }
        p
    }).collect()
}

#[test]
fn every_mark_stands_on_its_target_measured_in_pixels() {
    let d = temp("marks");
    photo(&d.join("photo.png"));
    let every = std::env::var("MARKS_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(9usize);
    let only = std::env::var("MARKS_ONLY").unwrap_or_default();
    let (mut bad, mut count, mut worst) = (vec![], 0, 0.0f64);
    for (i, c) in CASES.iter().enumerate().filter(|c| c.1.name.contains(&only)) {
        let from = if c.mark.contains(" at=") { 36 } else { 6 };
        let times: Vec<String> = (from..60).step_by(every).map(|n| format!("{:.4}", n as f64 / 30.0)).map(|t| t.trim_end_matches('0').trim_end_matches('.').to_string()).collect();
        let (a, b) = (d.join(format!("c{i}.html")), d.join(format!("c{i}-plain.html")));
        std::fs::write(&a, film(c, true)).unwrap();
        std::fs::write(&b, film(c, false)).unwrap();
        let (with, plain) = (frames(&a, &times), frames(&b, &times));
        let mut wrong = vec![];
        let mut most = 0.0f64;
        for ((t, w), p) in times.iter().zip(&with).zip(&plain) {
            count += 1;
            match judge(c, t.parse().unwrap(), w, p) {
                Ok(off) => most = most.max(off),
                Err(e) => wrong.push(format!("  {t} s: {e}")),
            }
        }
        println!("{} {}: {} frames, {} wrong, off by at most {most:.1} px", if wrong.is_empty() { "ok " } else { "BAD" }, c.name, times.len(), wrong.len());
        if !c.mark.contains(" hand") {
            worst = worst.max(most);
        }
        if !wrong.is_empty() {
            bad.push(format!("{} (c{i}.html), {} of {} frames:\n{}", c.name, wrong.len(), times.len(), wrong[..wrong.len().min(3)].join("\n")));
        }
    }
    println!("{} cases, {count} frames, {} cases wrong, clean marks off by at most {worst:.1} px", CASES.len(), bad.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

struct Hand {
    name: &'static str,
    base: &'static str,
    of: &'static str,
    at: &'static str,
    wrong: fn([f64; 4]) -> String,
    right: fn([f64; 4]) -> String,
}

const TEXT: &str = "<p>Fresh pasta in only ten minutes, every single evening</p>§";

fn oval(id: &str, r: [f64; 4], style: &str) -> String {
    format!("<div id=\"{id}\" style=\"position: absolute; left: {:.0}px; top: {:.0}px; width: {:.0}px; height: {:.0}px; border: 6px solid #e8472b; border-radius: 60px; {style}\"></div>", r[0], r[1], r[2], r[3])
}

fn pad(r: [f64; 4], by: f64) -> [f64; 4] {
    [r[0] - by, r[1] - by, r[2] + by * 2.0, r[3] + by * 2.0]
}

fn by(r: [f64; 4], x: f64, y: f64) -> [f64; 4] {
    [r[0] + x, r[1] + y, r[2], r[3]]
}

fn drawn(body: String) -> String {
    format!("<svg id=\"art\" viewBox=\"0 0 1080 1080\" style=\"position: absolute; left: 0px; top: 0px; width: 1080px; height: 1080px\">{body}</svg>")
}

fn loop_(r: [f64; 4]) -> String {
    let [x, y, w, h] = r;
    drawn(format!("<path d=\"M{:.0} {:.0} C {:.0} {:.0} {:.0} {:.0} {:.0} {:.0} C {:.0} {:.0} {:.0} {:.0} {:.0} {:.0}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"7\"/>", x + w * 0.5, y, x - w * 0.18, y, x - w * 0.18, y + h, x + w * 0.5, y + h, x + w * 1.18, y + h, x + w * 1.18, y, x + w * 0.52, y - 4.0))
}

fn bar(id: &str, x: f64, y: f64, w: f64) -> String {
    format!("<div id=\"{id}\" style=\"position: absolute; left: {x:.0}px; top: {y:.0}px; width: {w:.0}px; height: 9px; background: #e8472b\"></div>")
}

fn arrow(x: f64, y: f64) -> String {
    drawn(format!("<path d=\"M{:.0} {:.0} L{x:.0} {y:.0}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"8\"/><path d=\"M{:.0} {:.0} L{x:.0} {y:.0} L{:.0} {:.0}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"8\"/>", x + 20.0, y + 190.0, x - 24.0, y + 40.0, x + 34.0, y + 36.0))
}

fn band(r: [f64; 4]) -> String {
    format!("<div id=\"m\" style=\"position: absolute; left: {:.0}px; top: {:.0}px; width: {:.0}px; height: {:.0}px; background: #ffd54a; z-index: -1\"></div>", r[0], r[1], r[2], r[3])
}

const SLIDE: &str = "<style>@keyframes go { from { transform: translateX(0px) } to { transform: translateX(260px) } } .go { animation: go 1s ease-in-out 0.8s both }</style><p class=\"go\">Save ten hours</p>§";

const HANDS: [Hand; 20] = [
    Hand { name: "ring too far left", base: TEXT, of: "minutes", at: "1", wrong: |r| oval("c1", by(pad(r, 18.0), -70.0, 0.0), ""), right: |r| oval("c1", pad(r, 16.0), "") },
    Hand { name: "box between two lines", base: TEXT, of: "pasta", at: "1", wrong: |r| oval("frame", by(pad(r, 14.0), 0.0, 60.0), "border-radius: 8px"), right: |r| oval("frame", pad(r, 14.0), "border-radius: 8px") },
    Hand { name: "drawn ellipse too small", base: TEXT, of: "minutes", at: "1", wrong: |r| drawn(format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"6\"/>", r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2] * 0.4, r[3] * 0.6)), right: |r| drawn(format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"6\"/>", r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2] * 0.6, r[3] * 0.85)) },
    Hand { name: "hand loop on half a word", base: TEXT, of: "Fresh", at: "1", wrong: |r| loop_(by(pad(r, 16.0), r[2] * 0.4, 4.0)), right: |r| loop_([r[0] - 34.0, r[1] - 44.0, r[2] + 68.0, r[3] + 74.0]) },
    Hand { name: "highlighter over half a word", base: TEXT, of: "pasta", at: "1", wrong: |r| band([r[0] + r[2] * 0.45, r[1] - 6.0, r[2], r[3] + 12.0]), right: |r| band(pad(r, 8.0)) },
    Hand { name: "underline through the letters", base: TEXT, of: "single", at: "1", wrong: |r| bar("line", r[0], r[1] + r[3] * 0.68, r[2]), right: |r| bar("line", r[0], r[1] + r[3] + 6.0, r[2]) },
    Hand { name: "underline from the middle of a word", base: TEXT, of: "pasta", at: "1", wrong: |r| drawn(format!("<path d=\"M{:.0} {:.0} h{:.0}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"9\"/>", r[0] + r[2] * 0.4, r[1] + r[3] + 8.0, r[2])), right: |r| drawn(format!("<path d=\"M{:.0} {:.0} h{:.0}\" fill=\"none\" stroke=\"#e8472b\" stroke-width=\"9\"/>", r[0], r[1] + r[3] + 8.0, r[2])) },
    Hand { name: "arrow at nothing", base: "<p>Save ten hours</p>§", of: "hours", at: "1", wrong: |r| arrow(r[0] + r[2] / 2.0, r[1] + r[3] + 190.0), right: |r| arrow(r[0] + r[2] / 2.0, r[1] + r[3] + 22.0) },
    Hand { name: "arrow tip on the letters", base: "<p>Save ten hours</p>§", of: "hours", at: "1", wrong: |r| arrow(r[0] + r[2] * 0.3, r[1] + r[3] * 0.4).replace("id=\"art\"", "id=\"arrow\""), right: |r| arrow(r[0] + r[2] * 0.3, r[1] + r[3] + 20.0).replace("id=\"art\"", "id=\"arrow\"") },
    Hand { name: "ring that lags behind", base: SLIDE, of: "ten", at: "0.3", wrong: |r| oval("c1", pad(r, 14.0), "animation: go 1s ease-in-out 0.93s both"), right: |r| oval("c1", pad(r, 14.0), "animation: go 1s ease-in-out 0.8s both") },
    Hand { name: "ring that stays behind", base: SLIDE, of: "ten", at: "0.3", wrong: |r| oval("c1", pad(r, 14.0), ""), right: |r| oval("c1", pad(r, 14.0), "animation: go 1s ease-in-out 0.8s both") },
    Hand { name: "ring before its word", base: "<div style=\"width: 300px; height: 300px; background: #1d5c8a\"></div><p at=\"1.2s\">Save ten hours</p>§", of: "ten", at: "2", wrong: |r| oval("ring", pad(r, 14.0), ""), right: |r| oval("ring", pad(r, 14.0), "").replace("id=\"ring\"", "id=\"ring\" at=\"1.4s\"") },
    Hand { name: "ring after its word", base: "<div style=\"width: 300px; height: 300px; background: #1d5c8a\"></div><p until=\"1.8s\">Save ten hours</p>§", of: "ten", at: "1", wrong: |r| oval("ring", pad(r, 14.0), ""), right: |r| oval("ring", pad(r, 14.0), "").replace("id=\"ring\"", "id=\"ring\" until=\"1.8s\"") },
    Hand { name: "ring beside its word", base: "<p>Save ten hours</p>§", of: "hours", at: "1", wrong: |r| oval("circle", by(pad(r, 16.0), r[2] + 60.0, 10.0), ""), right: |r| oval("circle", pad(r, 16.0), "") },
    Hand { name: "spotlight beside the word", base: TEXT, of: "minutes", at: "1", wrong: |r| oval("focus", by(pad(r, 20.0), 90.0, 0.0), "border: none; box-shadow: 0 0 0 2400px #000000a0"), right: |r| oval("focus", pad(r, 14.0), "border: none; box-shadow: 0 0 0 2400px #000000a0") },
    Hand { name: "ring that ignores the camera", base: "<p id=\"p\">Save ten hours</p><camera to=\"#p\" at=\"1s\" time=\"0.8s\" zoom=\"1.2\"/>§", of: "ten", at: "0.5", wrong: |r| oval("c1", pad(r, 14.0), "").replace("id=\"c1\"", "id=\"c1\" depth=\"0\""), right: |r| oval("c1", pad(r, 14.0), "") },
    Hand { name: "box between two rows", base: "<div class=\"r\">Tagliatelle</div><div class=\"r\">Ravioli</div><div class=\"r\">Gnocchi</div>§", of: "Ravioli", at: "1", wrong: |r| oval("b", by(pad(r, 16.0), 0.0, 62.0 - r[3] / 2.0), "border-radius: 10px"), right: |r| oval("b", pad(r, 16.0), "border-radius: 10px") },
    Hand { name: "ring planned for one line, but the word wrapped", base: TEXT, of: "ten", at: "1", wrong: |r| oval("ring", [r[0] + 120.0, r[1] - 16.0, 260.0, r[3] + 32.0], ""), right: |r| oval("ring", pad(r, 15.0), "") },
    Hand { name: "box that does not grow with the word", base: "<style>@keyframes up { from { transform: scale(1) } to { transform: scale(1.7) } } #up { animation: up 1s ease 0.8s both; align-self: center }</style><p id=\"up\">Sale</p>§", of: "Sale", at: "0.3", wrong: |r| oval("c1", pad(r, 14.0), ""), right: |r| oval("c1", pad(r, 14.0), "animation: up 1s ease 0.8s both") },
    Hand { name: "ring that loses a 3D object", base: "<world light=\"soft\" style=\"position: absolute; inset: 0px\"><mesh id=\"ball\" shape=\"sphere\" size=\"1\" pos=\"{ramp(t, 0.8, 2)*1.6 - 0.8} 0.5 0\" color=\"#2f6fed\"/><mesh id=\"cube\" shape=\"box\" size=\"0.7\" pos=\"0 0.35 -2\" color=\"#c9c2b4\"/><shot on=\"cube\" fill=\"0.25\" still/></world>§", of: "#ball", at: "0.3", wrong: |r| oval("c1", pad(r, 14.0), "border-radius: 400px"), right: |_| String::from("<mark on=\"#ball\" look=\"ring\" at=\"0.3s\"/>") },
];

fn place(file: &Path, of: &str, at: &str) -> [f64; 4] {
    let (code, text) = run(&["still", file.to_str().unwrap(), "--on", of, "--at", at, "-o", file.with_extension("png").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let from = text.split("  x ").nth(1).unwrap_or_else(|| panic!("{text}"));
    let (x, rest) = from.split_once(" y ").unwrap();
    let (y, rest) = rest.split_once(", ").unwrap();
    let (w, rest) = rest.split_once('×').unwrap();
    [x, y, w, rest.split(' ').next().unwrap()].map(|v| v.parse().unwrap())
}

fn sheet(body: &str) -> String {
    let (style, body) = body.split_once("</style>").map_or(("", body), |(a, b)| (a.trim_start_matches("<style>"), b));
    format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film {{ background: #f6efe4; color: #1d1a17; font-family: Inter }} p {{ margin: 0px; font-size: 96px; font-weight: 700; line-height: 1.3 }} .r {{ width: 700px; height: 100px; margin: 12px; font-size: 56px }} {style}</style><scene id=\"s\" duration=\"3s\">{body}</scene></film>")
}

#[test]
fn check_finds_marks_that_are_placed_wrong_and_leaves_right_ones_alone() {
    let d = temp("marks-hand");
    let (mut missed, mut false_) = (vec![], vec![]);
    for (i, h) in HANDS.iter().enumerate() {
        let file = d.join(format!("h{i}.html"));
        std::fs::write(&file, sheet(&h.base.replace('§', ""))).unwrap();
        let r = place(&file, h.of, h.at);
        let told = |mark: String, kind: &str| {
            let f = d.join(format!("h{i}-{kind}.html"));
            std::fs::write(&f, sheet(&h.base.replace('§', &mark))).unwrap();
            let text = run(&["check", f.to_str().unwrap()]).1;
            text.lines().filter(|l| l.contains(" mark ")).map(String::from).collect::<Vec<_>>()
        };
        let (wrong, right) = (told((h.wrong)(r), "wrong"), told((h.right)(r), "right"));
        println!("{}: {}", h.name, wrong.first().map_or("MISSED", |l| l.as_str()));
        if wrong.is_empty() || !wrong[0].contains("<mark on=") {
            missed.push(h.name);
        }
        if !right.is_empty() {
            println!("   FALSE: {}", right[0]);
            false_.push(h.name);
        }
    }
    println!("{} of {} wrong marks found, {} of {} right marks accused", HANDS.len() - missed.len(), HANDS.len(), false_.len(), HANDS.len());
    assert!(missed.len() <= 2, "{missed:?}");
    assert!(false_.is_empty(), "{false_:?}");
}

#[test]
fn one_word_gives_the_box_of_its_ink_and_its_baseline() {
    let d = temp("marks-word");
    let f = d.join("f.html");
    for (word, up, down) in [("gypsy", 0.55, true), ("sun", 0.55, false), ("OPEN", 0.73, false), ("\u{c9}T\u{c9}", 0.95, false)] {
        std::fs::write(&f, sheet(&format!("<p style=\"line-height: 1.6\">Long words come before the {word} here</p>"))).unwrap();
        let [_, y, _, h] = place(&f, word, "1");
        let text = run(&["still", f.to_str().unwrap(), "--on", word, "--at", "1", "-o", d.join("w.png").to_str().unwrap()]).1;
        let base: f64 = text.split("on baseline y ").nth(1).unwrap().split(',').next().unwrap().parse().unwrap();
        assert_eq!(y + h > base + 10.0, down, "{word}: {text}");
        assert!(down || (y + h - base).abs() <= 3.0, "{word}: {text}");
        assert!(((base - y) / 96.0 - up).abs() < 0.06, "{word}: {text}");
    }
}

fn drawn_from(f: &Path, at: &str) -> Option<(f64, f64)> {
    let out = f.with_extension("png");
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let picture = image::open(&out).unwrap().to_rgb8();
    let rows: Vec<f64> = picture.enumerate_pixels().filter(|(_, _, p)| blue(p.0)).map(|(_, y, _)| y as f64).collect();
    Some((rows.iter().copied().reduce(f64::min)?, rows.iter().copied().reduce(f64::max)?))
}

#[test]
fn a_mark_points_at_the_word_that_is_there_at_its_moment() {
    let d = temp("marks-namesake");
    let f = d.join("f.html");
    let write = |body: &str| std::fs::write(&f, format!("<film width=\"600\" height=\"600\"><style>film {{ background: #fff; color: #111 }} h1 {{ position: absolute; left: 60px; margin: 0px; font-size: 60px }}</style><scene duration=\"4s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let low = |body: &str, why: &str| {
        write(body);
        let (top, end) = drawn_from(&f, "3.4").unwrap_or_else(|| panic!("{why}: no mark is drawn"));
        assert!(top > 300.0 && end < 560.0, "{why}: the mark stands at y {top} to {end}, the word at 400 to 470");
    };
    let two = "<h1 style=\"top: 100px\" until=\"2s\">Pay less</h1><h1 style=\"top: 400px\" at=\"2s\">Pay less now</h1>";
    for look in ["underline", "ring", "box", "arrow", "highlight", "bracket"] {
        for on in ["'less'", "less"] {
            low(&format!("{two}<mark on=\"{on}\" look=\"{look}\" at=\"2.5s\" color=\"#0000ff\"/>"), &format!("{look} on {on}"));
        }
    }
    low("<h1 style=\"top: 100px\" until=\"2s\">Pay less</h1><h1 style=\"top: 400px\" at=\"2s\">Pay <mark look=\"underline\" color=\"#0000ff\">less</mark> now</h1>", "a mark around the word");
    low("<h1 style=\"top: 100px\" until=\"2s\">Pay less</h1><h1 style=\"top: 400px\" at=\"2s\">Pay <span id=\"w\">less</span> now</h1><mark on=\"#w\" look=\"underline\" at=\"2.5s\" color=\"#0000ff\"/>", "a span with an id");
    low(&format!("{two}<mark on=\"'less' 2\" look=\"underline\" at=\"2.5s\" color=\"#0000ff\"/>"), "the second one by number");
    write(&format!("{two}<mark on=\"'less'\" look=\"underline\" at=\"0.5s\" color=\"#0000ff\"/>"));
    assert!(drawn_from(&f, "1.6").is_some_and(|y| y.1 < 230.0) && drawn_from(&f, "3.4").is_none(), "the first one, while it is there");
    write(&format!("{two}<mark on=\"'less'\" look=\"underline\" at=\"1.6s\" color=\"#0000ff\"/>"));
    assert!(drawn_from(&f, "1.75").is_some_and(|y| y.1 < 230.0) && drawn_from(&f, "3.4").is_none(), "a mark that begins while the first one is there stays on it");
    write(&format!("{two}<mark on=\"'less' 1\" look=\"underline\" at=\"2.5s\" color=\"#0000ff\"/>"));
    assert!(drawn_from(&f, "3.4").is_none(), "a number is an order");
    write("<h1 style=\"top: 100px\">Pay less</h1><h1 style=\"top: 400px\">Pay less now</h1><mark on=\"'less'\" look=\"underline\" at=\"0.5s\" color=\"#0000ff\"/>");
    assert!(drawn_from(&f, "3.4").is_some_and(|y| y.1 < 230.0), "of two that both stand there it stays the first");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn facts_and_check_tell_about_marks_and_mistakes_in_them() {
    let d = temp("marks-facts");
    let f = d.join("f.html");
    let write = |body: &str| std::fs::write(&f, sheet(body)).unwrap();
    write("<p>Free delivery in town</p><mark on=\"'delivery'\" look=\"ring\" at=\"0.2s\" label=\"new\"/>");
    let text = run(&["facts", f.to_str().unwrap(), "--at", "2"]).1;
    for w in ["mark ring on 'delivery'", "centre off by 0 px, 0% of the target outside", "label \"new\" at", "touches no other word"] {
        assert!(text.contains(w), "{w} missing in {text}");
    }
    write("<p>Free delivery</p><mark on=\"'delivry'\" look=\"ring\"/>");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("delivry"), "{text}");
    write("<p>Free delivery</p><mark on=\"'delivery'\" look=\"circle\"/>");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("ring, box, underline"), "{text}");
    write("<p>Free delivery</p><mark on=\"'delivery'\" look=\"ring\" at=\"9s\"/>");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("the scene ends at 3.0 s"), "{text}");
}

#[test]
fn where_tells_places_in_a_picture_in_shares_of_it() {
    let d = temp("marks-where");
    let p = d.join("photo.png");
    photo(&p);
    let (code, text) = run(&["where", p.to_str().unwrap(), "-o", d.join("grid.png").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("#ff0000, a full rectangle") && text.contains("cells A1 to L8"), "{text}");
    let red = text.lines().find(|l| l.contains("#ff0000")).unwrap();
    let got: Vec<f64> = red.split('%').take(4).map(|v| v.trim().parse().unwrap()).collect();
    assert!(got.iter().zip([60.0, 30.0, 12.0, 20.0]).all(|(a, b)| (a - b).abs() < 0.4), "{red}");
    assert!(image::open(d.join("grid.png")).unwrap().width() > 1200);
    let text = run(&["where", p.to_str().unwrap(), "--cell", "C2-D3"]).1;
    assert!(text.contains("16.7% 12.5% 16.7% 25.0%"), "{text}");
    let text = run(&["where", p.to_str().unwrap(), "--cell", "C2:a1-e10"]).1;
    assert!(text.contains("16.7% 12.5% 4.2% 12.5%"), "{text}");
    let (code, text) = run(&["where", p.to_str().unwrap(), "--cell", "Z9"]);
    assert!(code != 0 && text.contains("A1 to L8"), "{text}");
}

#[test]
fn words_that_change_the_line_never_cross_words_that_stay() {
    let d = temp("lines");
    let words = ["Order", "your", "warm", "dinner", "today", "please"];
    for (n, (first, change)) in [("", "mark #a small for 0.9s"), ("small", "unmark #a small for 0.9s"), ("", "mark #a narrow for 0.9s"), ("narrow", "unmark #a narrow for 0.9s"), ("mid", "unmark #a mid for 0.9s")].iter().enumerate() {
        let film = |only: Option<usize>, not: Option<usize>| {
            let all: Vec<String> = words.iter().enumerate().map(|(i, w)| format!("<span style=\"color: {}\">{w}</span>", if only == Some(i) { "#ff0000" } else if only.is_some() || not == Some(i) { "transparent" } else { "#111111" })).collect();
            format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film {{ background: #ffffff; font-family: Inter }} p {{ font-size: 96px; font-weight: 700; line-height: 1.35 }} .small {{ font-size: 60px }} .narrow {{ width: 520px }} .mid {{ text-align: center; width: 640px }}</style><scene duration=\"story\"><p id=\"a\" class=\"{first}\">{}</p><story>wait 0.2s; {change}; wait 1s</story></scene></film>", all.join(" "))
        };
        let times: Vec<String> = (1..15).map(|i| format!("{:.2}", 0.2 + i as f64 * 0.065)).map(|t| t.trim_end_matches('0').to_string()).collect();
        let mut seen = 0;
        for i in 0..words.len() {
            let (a, b) = (d.join(format!("l{n}-{i}.html")), d.join(format!("l{n}-{i}-rest.html")));
            std::fs::write(&a, film(Some(i), None)).unwrap();
            std::fs::write(&b, film(None, Some(i))).unwrap();
            for ((t, one), rest) in times.iter().zip(frames(&a, &times)).zip(frames(&b, &times)) {
                let hit = one.pixels().zip(rest.pixels()).filter(|(p, q)| red(p.0) && q.0.iter().all(|v| *v < 170)).count();
                seen += one.pixels().filter(|p| red(p.0)).count();
                assert!(hit < 12, "{change} from \"{first}\": \"{}\" lies on other words at {t} s, {hit} px (l{n}-{i}.html)", words[i]);
            }
        }
        assert!(seen > 100_000, "{seen}");
    }
    if std::env::var_os("MARKS_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn facts_say_when_a_ring_has_no_room() {
    let d = temp("noroom");
    let f = d.join("f.html");
    let say = |size: u32| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\"><scene duration=\"2s\"><p style=\"font-size: {size}px\">Pay less today for it</p><mark on=\"'less'\" look=\"box\" at=\"0.1s\"/></scene></film>")).unwrap();
        run(&["facts", f.to_str().unwrap(), "--at", "1.5"]).1
    };
    let (small, large) = (say(18), say(90));
    assert!(small.contains("There is no more room between them"), "{small}");
    assert!(large.contains("its line is") && !large.contains("There is no more room"), "{large}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_mark_takes_the_thing_not_the_scene_and_its_label_stays_beside_it() {
    let d = temp("names");
    let f = d.join("f.html");
    let write = |mark: &str| std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\"><scene id=\"price\" duration=\"2s\"><div id=\"price\" style=\"width: 700px; height: 200px; background: #e4482b\"></div>{mark}</scene></film>")).unwrap();
    write("<mark on=\"#price\" look=\"box\" at=\"0.1s\"/>");
    let text = run(&["facts", f.to_str().unwrap(), "--at", "1.5"]).1;
    assert!(text.contains("700×200"), "{text}");
    write("<mark on=\"#price\" look=\"arrow\" side=\"right\" label=\"keeps warm for hours\" size=\"60\" at=\"0.1s\"/>");
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("lies on its own target"), "{text}");
    write("<mark on=\"#price\" look=\"arrow\" label=\"keeps warm for hours\" size=\"60\" at=\"0.1s\"/>");
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("lies on its own target"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_mark_stands_right_on_the_words_of_every_language() {
    let d = temp("marks-languages");
    let f = d.join("f.html");
    let film = |mark: &str| format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film {{ background: #ffffff; color: #333333; font-family: Inter }} p {{ margin: 0px; font-size: 84px; font-weight: 700; line-height: 1.5 }} .hot {{ color: #ff0000 }}</style><scene id=\"s\" duration=\"1s\"><p>{{{{first|Fresh pasta}}}}</p><p>{{{{in|in}}}} <span id=\"n\" class=\"hot\">{{{{fast|10 minutes}}}}</span></p>{mark}</scene></film>");
    std::fs::write(d.join("w.csv"), "key,de,fr,ar\nfirst,Frische Nudeln,Des p\u{e2}tes,\u{645}\u{639}\u{643}\u{631}\u{648}\u{646}\u{629}\nin,in,en,\u{641}\u{64a}\nfast,zehn Minuten,dix minutes,\u{639}\u{634}\u{631} \u{62f}\u{642}\u{627}\u{626}\u{642}\n").unwrap();
    let words = d.join("w.csv");
    let frame = |lang: &str| {
        let (video, still) = (d.join("v.mp4"), d.join("v.png"));
        let (code, text) = run(&["render", f.to_str().unwrap(), "--languages", words.to_str().unwrap(), "--language", lang, "-o", video.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-ss", "0.6", "-i"]).arg(&video).args(["-frames:v", "1"]).arg(&still).status().unwrap().success());
        image::open(&still).unwrap().to_rgb8()
    };
    for on in ["'{{fast|10 minutes}}'", "#n"] {
        for lang in ["de", "fr", "ar"] {
            let c = case("a language", Square, "", "", "look=\"box\"");
            std::fs::write(&f, film("")).unwrap();
            let plain = frame(lang);
            std::fs::write(&f, film(&format!("<mark on=\"{on}\" look=\"box\" at=\"0.05s\" time=\"0.1s\" color=\"#0000ff\"/>"))).unwrap();
            judge(&c, 0.6, &frame(lang), &plain).unwrap_or_else(|e| panic!("{on} in {lang}: {e}"));
        }
    }
    std::fs::write(&f, film("<mark on=\"'10 minutes'\" look=\"box\"/>")).unwrap();
    let text = run(&["check", f.to_str().unwrap(), "--languages", words.to_str().unwrap()]).1;
    assert!(text.contains("The words differ in each language"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}
