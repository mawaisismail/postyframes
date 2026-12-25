use std::{path::PathBuf, process::Command};

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(env!("CARGO_MANIFEST_DIR")).args(args).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
}

fn temp(name: &str) -> PathBuf {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    static BEGAN: std::sync::LazyLock<u128> = std::sync::LazyLock::new(|| std::time::UNIX_EPOCH.elapsed().unwrap().as_millis());
    let d = std::env::temp_dir().join(format!("postyframes-{}-{}-{}-{name}", std::process::id(), *BEGAN, COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir_all(&d).unwrap();
    d
}

const FILM: &str = r#"<film width="320" height="568" fps="30"><style>film { background: #123; color: #fff }</style>
<scene id="a" duration="2s"><h1 id="t" style="animation: rise 0.5s">Hello there</h1><p id="n">One</p></scene>
<scene id="b" duration="2s" enter="fade 0.4s"><h1 id="u" split="words" style="animation: rise 0.5s">See you soon</h1></scene></film>"#;

const CAMERA: &str = r##"<film width="320" height="568" fps="30"><style>film { background: #123; color: #fff } .c { width: 120px; font-size: 30px }</style>
<scene id="a" duration="4s"><p id="fix" depth="0" style="position:absolute; top:20px; left:20px; font-size:26px">Live</p><h1>Hello there</h1><div class="c" id="one">One</div><div class="c" id="two">Two</div>
<camera to="#one" at="1s" time="0.5s"/><camera to="all" at="3s" time="0.5s"/></scene></film>"##;

#[test]
fn the_camera_goes_to_an_element_and_back() {
    let d = temp("camera");
    let f = d.join("f.html");
    std::fs::write(&f, CAMERA).unwrap();
    let facts = |t: &str| run(&["facts", f.to_str().unwrap(), "--at", t]).1;
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let (before, during, after) = (facts("0.5"), facts("2"), facts("3.9"));
    assert!(!before.contains("camera") && !after.contains("camera"), "{before}\n{after}");
    assert!(during.contains("camera  zoom 2.13") && during.contains("on #one"), "{during}");
    let line = |all: &str, id: &str| all.lines().find(|l| l.contains(id)).unwrap().to_string();
    assert_eq!(line(&before, "#fix"), line(&during, "#fix"));
    assert_ne!(line(&before, "#one \""), line(&during, "#one \""));
    assert!(line(&during, "#one \"").contains("text 64px"), "{during}");
}

#[test]
fn a_camera_mistake_is_explained() {
    let d = temp("camera-bad");
    let f = d.join("f.html");
    std::fs::write(&f, CAMERA.replace("to=\"#one\" at=\"1s\"", "to=\"#none\" at=\"1s\" zoom=\"12\" speed=\"2\"").replace("to=\"all\" at=\"3s\"", "to=\"#two\" zoom=\"3\" at=\"9s\"")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 1);
    for c in ["speed is not known on <camera>", "zoom must be a number from 1 to 8", "\"#none\" is not in this scene", "#one, #two", "the scene ends at 4.0 s"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
}

#[test]
fn every_scene_change_draws_both_scenes() {
    let d = temp("changes");
    let f = d.join("f.html");
    let names = ["fade", "push right", "slide up", "lift", "wipe down", "zoom #dot", "open #dot", "close 30% 70%", "flip", "flip up", "clock", "blinds", "flash #e4572e", "blur", "glitch", "split", "ripple #dot", "whip left", "dissolve"];
    let scenes: String = names.iter().enumerate().map(|(i, n)| format!("<scene id=\"s{i}\" duration=\"1s\" enter=\"{n} 0.4s\" style=\"background:#{}\"><h1>Hello</h1><p id=\"dot\">o</p></scene>", if i % 2 == 0 { "246" } else { "fed; color: #123" })).collect();
    std::fs::write(&f, format!("<film width=\"320\" height=\"568\" fps=\"30\"><style>film {{ color: #fff }}</style><scene id=\"first\" duration=\"1s\" style=\"background:#123\"><h1>Hello</h1><p id=\"dot\">o</p></scene>{scenes}</film>")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    for (i, n) in names.iter().enumerate() {
        let (a, b) = (format!("{:.2}", 0.6 * (i + 1) as f64 + 0.2), format!("{:.2}", 0.6 * (i + 1) as f64 + 0.8));
        let (p, q) = (d.join("p.png"), d.join("q.png"));
        run(&["still", f.to_str().unwrap(), "--at", &a, "-o", p.to_str().unwrap()]);
        run(&["still", f.to_str().unwrap(), "--at", &b, "-o", q.to_str().unwrap()]);
        assert_ne!(std::fs::read(&p).unwrap(), std::fs::read(&q).unwrap(), "{n} shows the finished scene in the middle of the change");
    }
    std::fs::write(&f, "<film width=\"320\" height=\"568\"><scene duration=\"2s\"><h1>A</h1></scene><scene duration=\"2s\" enter=\"swirl\"><h1>B</h1></scene><scene duration=\"2s\" enter=\"open #gone sideways\"><h1>C</h1></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 1);
    for c in ["flip, clock, blinds, flash, blur, glitch, split, ripple, whip, dissolve, grow, into or cells", "\"sideways\" is not understood", "\"#gone\" is not an element of this scene or the one before"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
}

#[test]
fn a_thing_flies_from_one_element_to_another() {
    let d = temp("path");
    let f = d.join("f.html");
    let film = |coin: &str| format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #123; color: #fff }} .b {{ position: absolute; width: 40px; height: 40px; background: #456 }}</style><scene id=\"a\" duration=\"4s\"><div class=\"b\" id=\"from\" style=\"left: 20px; top: 300px\"></div><div class=\"b\" id=\"to\" style=\"left: 340px; top: 300px\"></div>{coin}</scene></film>");
    std::fs::write(&f, film("<div class=\"b\" id=\"coin\" path=\"#from #to\" at=\"1s\" time=\"2s\" ease=\"linear\"></div>")).unwrap();
    let place = |t: &str| -> (f64, f64) {
        let all = run(&["facts", f.to_str().unwrap(), "--at", t]).1;
        let l = all.lines().find(|l| l.contains("#coin")).unwrap_or_else(|| panic!("{all}")).to_string();
        let n = |k: &str| l.split(&format!(" {k} ")).nth(1).unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
        (n("x"), n("y"))
    };
    assert_eq!(place("0.5"), (20.0, 300.0));
    assert_eq!(place("3.5"), (340.0, 300.0));
    let mid = place("2");
    assert!((mid.0 - 180.0).abs() < 2.0 && mid.1 < 280.0, "{mid:?}");
    std::fs::write(&f, film("<svg viewBox=\"0 0 100 100\" style=\"position: absolute; left: 0; top: 0; width: 400px\"><path id=\"road\" d=\"M 10 10 L 90 10\" fill=\"none\" stroke=\"#fff\"/></svg><div class=\"b\" id=\"coin\" path=\"#road\" time=\"2s\" ease=\"linear\"></div>")).unwrap();
    assert_eq!((place("0"), place("1"), place("3")), ((20.0, 20.0), (180.0, 20.0), (340.0, 20.0)));
    std::fs::write(&f, film("<div class=\"b\" id=\"coin\" path=\"#from #nowhere\" arc=\"7\"></div><div class=\"b\" path=\"M zz\"></div><div class=\"b\" path=\"here\" style=\"animation: bend 1s\"></div>")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 1);
    for c in ["\"#nowhere\" is not a stop", "Known: #from, #to", "arc is how much the way bends", "is not a path", "needs two stops or more", "shake, wobble, swing, spin, slam, drift, type"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
}

#[test]
fn glass_blurs_what_is_behind_it_and_colours_blend() {
    let d = temp("blend");
    let (f, p) = (d.join("f.html"), d.join("p.png"));
    std::fs::write(&f, "<film width=\"400\" height=\"400\" fps=\"30\"><style>film { background: #808080 } .b { position: absolute; left: 0; width: 400px; height: 60px; background: #2e6fe4 }</style><scene duration=\"1s\"><div class=\"b\" style=\"top: 0\"></div><div class=\"b\" style=\"top: 80px; mix-blend-mode: multiply\"></div><div class=\"b\" style=\"top: 160px; mix-blend-mode: screen\"></div><div class=\"b\" style=\"top: 240px; mix-blend-mode: difference\"></div><div style=\"position: absolute; left: 0; top: 320px; width: 200px; height: 80px; background: #000\"></div><div style=\"position: absolute; left: 100px; top: 320px; width: 200px; height: 80px; backdrop-filter: blur(20px)\"></div></scene></film>").unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", p.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let px = image::open(&p).unwrap().to_rgb8();
    let at = |x: u32, y: u32| px.get_pixel(x, y).0;
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2);
    assert!(near(at(200, 30), [0x2e, 0x6f, 0xe4]), "{:?}", at(200, 30));
    assert!(near(at(200, 110), [0x17, 0x38, 0x72]), "multiply {:?}", at(200, 110));
    assert!(near(at(200, 190), [0x97, 0xb7, 0xf2]), "screen {:?}", at(200, 190));
    assert!(near(at(200, 270), [0x52, 0x11, 0x64]), "difference {:?}", at(200, 270));
    assert!(near(at(50, 360), [0, 0, 0]) && near(at(350, 360), [0x80, 0x80, 0x80]));
    let edge = at(200, 360)[0];
    assert!(edge > 30 && edge < 100, "the edge under the glass is not blurred: {edge}");
    std::fs::write(&f, "<film><scene duration=\"1s\"><p style=\"mix-blend-mode: sparkle; backdrop-filter: invert(1)\">Hi</p></scene></film>").unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("mix-blend-mode: sparkle is not supported") && text.contains("Use blur(), like backdrop-filter: blur(24px)"), "{text}");
}

#[test]
fn a_picture_follows_the_sound() {
    let d = temp("heard");
    let (f, p) = (d.join("f.html"), d.join("p.png"));
    std::fs::write(&f, "<film width=\"400\" height=\"400\" fps=\"30\"><style>film { background: #000 }</style><scene duration=\"2s\"><sound name=\"hit\" start=\"1s\"/><svg viewBox=\"-100 -100 200 200\" style=\"position: absolute; left: 0; top: 0; width: 400px\"><circle r=\"{10 + 80*loud(t)}\" fill=\"#fff\"/></svg><meter n=\"8\" style=\"position: absolute; left: 0; top: 300px; width: 400px\"/></scene></film>").unwrap();
    let lit = |at: &str| {
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&p).unwrap().to_rgb8().get_pixel(280, 200).0[0]
    };
    assert_eq!((lit("0.5") < 40, lit("1.08") > 200), (true, true));
    std::fs::write(&f, "<film><scene duration=\"1s\"><meter of=\"drums\"/></scene></film>").unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("Use loud, bass, mid or high"), "{text}");
}

#[test]
fn a_gif_plays() {
    let d = temp("gif");
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=200x200:d=1:r=10"]).arg(d.join("a.gif")).status().unwrap();
    assert!(made.success());
    let (f, p) = (d.join("f.html"), d.join("p.png"));
    std::fs::write(&f, "<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"3s\"><img src=\"a.gif\" style=\"width: 400px\"></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let shot = |at: &str| {
        run(&["still", f.to_str().unwrap(), "--at", at, "-o", p.to_str().unwrap()]);
        image::open(&p).unwrap().to_rgb8().into_raw()
    };
    let (a, b, again) = (shot("0.1"), shot("0.6"), shot("1.1"));
    assert!(a != b, "the gif stands still");
    assert!(a == again, "the gif does not repeat");
}

#[test]
fn words_half_behind_a_drawn_shape_are_found() {
    let d = temp("half");
    let f = d.join("f.html");
    let film = |y: u32| format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #fff; color: #111 }}</style><scene duration=\"2s\"><h1 style=\"position: absolute; left: 40px; top: 100px; font-size: 60px\">Split it</h1><svg decorative viewBox=\"0 0 400 400\" style=\"position: absolute; left: 0; top: 0; width: 400px\"><rect x=\"0\" y=\"{y}\" width=\"400\" height=\"200\" fill=\"#224\"/></svg></scene></film>");
    std::fs::write(&f, film(135)).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("covered") && text.contains("\"Split it\" is covered by"), "{text}");
    std::fs::write(&f, film(190)).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn one_film_makes_a_video_for_each_row() {
    let d = temp("rows");
    let (f, c) = (d.join("hi.html"), d.join("p.csv"));
    std::fs::write(&f, "<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"1s\"><h1>Hi {{name}}</h1><p>{{city | here}}</p></scene></film>").unwrap();
    std::fs::write(&c, "name,city\nAda,\"Lahore, PK\"\n\"Bo <b>\",\n").unwrap();
    let file = f.to_str().unwrap();
    assert!(run(&["check", file]).1.contains("needs a value for {{name}}"));
    assert!(run(&["facts", file, "--set", "name=Zed", "--at", "0.5"]).1.contains("\"Hi Zed\""));
    let two = run(&["facts", file, "--data", c.to_str().unwrap(), "--row", "2", "--at", "0.5"]).1;
    assert!(two.contains("Hi Bo <b>") && two.contains("\"here\""), "{two}");
    let (code, text) = run(&["render", file, "--data", c.to_str().unwrap(), "-o", d.join("{name}.mp4").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(d.join("Ada.mp4").exists() && d.join("Bo--b-.mp4").exists(), "{text}");
}

#[test]
fn a_scene_where_things_only_fade_in_is_found() {
    let d = temp("fades");
    let f = d.join("f.html");
    let film = |how: &str| format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film {{ background: #fff; color: #111 }} p {{ font-size: 70px; animation: {how} 0.5s both }}</style><scene duration=\"3s\"><h1 style=\"font-size:120px\">Title</h1><p style=\"animation-delay: 0.4s\">One line</p><p style=\"animation-delay: 0.8s\">Two line</p><p style=\"animation-delay: 1.2s\">Three line</p></scene></film>");
    std::fs::write(&f, film("fade")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("3 of 3 things in this scene only fade in"));
    std::fs::write(&f, film("rise")).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("only-fades"));
}

#[test]
fn every_mistake_is_found() {
    let (code, text) = run(&["check", "tests/films/broken.html"]);
    assert_eq!(code, 1);
    for c in ["overlap", "off-screen", "overflow", "covered", "too-small", "contrast", "too-fast", "dead-time"] {
        assert!(text.contains(&format!(" {c} ")), "{c} missing in\n{text}");
    }
}

#[test]
fn good_film_has_no_errors() {
    let (code, text) = run(&["check", "tests/films/lunch.html"]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn unsupported_code_is_never_silent() {
    let (code, text) = run(&["check", "tests/films/wrong.html"]);
    assert_eq!(code, 1);
    for c in ["line 3] colour", "line 4] width", "leave a space on both sides", "No Such Font", "--gone", "wiggle", "\"padding\" can't be animated", "none.png", "<script>"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
}

#[test]
fn an_edit_changes_only_its_target() {
    let d = temp("diff");
    let (a, b) = (d.join("a.html"), d.join("b.html"));
    std::fs::write(&a, FILM).unwrap();
    std::fs::write(&b, FILM.replace("See you soon", "See you later")).unwrap();
    let (_, text) = run(&["diff", a.to_str().unwrap(), b.to_str().unwrap()]);
    assert!(text.contains("See you later") && text.contains("1 changed"), "{text}");
    let (_, text) = run(&["diff", a.to_str().unwrap(), a.to_str().unwrap()]);
    assert!(text.contains("0 changed"), "{text}");
}

#[test]
fn only_changed_seconds_are_drawn_again() {
    let d = temp("render");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    let make = || run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap(), "--draft"]);
    std::fs::write(&f, FILM).unwrap();
    let (code, text) = make();
    assert!(code == 0 && text.contains("Made 4 of 4"), "{text}");
    let first = std::fs::read(&out).unwrap();
    let (_, text) = make();
    assert!(text.contains("Made 0 of 4"), "{text}");
    assert_eq!(first, std::fs::read(&out).unwrap());
    std::fs::write(&f, FILM.replace("See you soon", "See you later")).unwrap();
    let (_, text) = make();
    assert!(text.contains("Made 3 of 4"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sound_follows_the_words() {
    let film = "tests/films/sound/film.html";
    let (code, text) = run(&["check", film]);
    assert_eq!(code, 0, "{text}");
    let d = temp("sound");
    let out = d.join("o.mp4");
    let (code, text) = run(&["render", film, "-o", out.to_str().unwrap(), "--draft"]);
    assert_eq!(code, 0, "{text}");
    let probe = |stream: &str| {
        let o = Command::new("ffprobe").args(["-v", "error", "-select_streams", stream, "-show_entries", "stream=duration", "-of", "csv=p=0"]).arg(&out).output().unwrap();
        String::from_utf8(o.stdout).unwrap().trim().parse::<f64>().unwrap()
    };
    assert!((probe("v:0") - probe("a:0")).abs() < 0.05, "{} {}", probe("v:0"), probe("a:0"));
    let _ = std::fs::remove_dir_all(d);
    let bad = temp("mute").join("f.html");
    for f in ["voice.wav", "voice.json", "music.wav"] {
        std::fs::copy(format!("tests/films/sound/{f}"), bad.with_file_name(f)).unwrap();
    }
    std::fs::write(&bad, std::fs::read_to_string(film).unwrap().replace("Skip the line!", "free delivery")).unwrap();
    let (code, text) = run(&["check", bad.to_str().unwrap()]);
    assert!(code == 1 && text.contains("never says that"), "{text}");
    let words = std::fs::read_to_string(film).unwrap().replacen("</scene>", "<sound name=\"ding\" start=\"Skip the line!\"/></scene>", 1);
    std::fs::write(&bad, words).unwrap();
    let (code, text) = run(&["check", bad.to_str().unwrap()]);
    assert!(code == 1 && text.contains("spoken words go in at: <sound name=\"ding\" at=\"Skip the line!\"/>"), "{text}");
}

#[test]
fn ready_made_scenes_fit_every_shape() {
    let d = temp("scenes");
    let f = d.join("all.html");
    let (code, text) = run(&["scene", "all"]);
    assert_eq!(code, 0);
    std::fs::write(&f, text).unwrap();
    for size in ["1080x1920", "1080x1080", "1920x1080", "1080x1350"] {
        let (code, text) = run(&["check", f.to_str().unwrap(), "--size", size]);
        assert_eq!(code, 0, "{size}\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_video_clip_plays_and_must_be_long_enough() {
    let d = temp("clip");
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=320x240:d=1:r=30", "-pix_fmt", "yuv420p"]).arg(d.join("c.mp4")).status().unwrap();
    assert!(made.success());
    let f = d.join("f.html");
    let film = |more: &str, dur: &str| format!(r#"<film width="320" height="568" fps="30"><scene id="a" duration="{dur}" style="padding: 0px"><video src="c.mp4" {more} style="width: 320px; height: 568px"></video></scene></film>"#);
    std::fs::write(&f, film("", "3s")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("ends after 1.0 s"), "{text}");
    std::fs::write(&f, film("loop", "3s")).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"]);
    assert!(code == 0 && text.contains("Made 1 of 3 pieces, drew 30 of 90"), "{text}");
    let long = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(d.join("o.mp4")).output().unwrap();
    assert!((String::from_utf8_lossy(&long.stdout).trim().parse::<f64>().unwrap() - 3.0).abs() < 0.1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_agent_can_use_it_over_mcp() {
    use std::io::Write;
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(env!("CARGO_MANIFEST_DIR")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let ask = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"check","arguments":{"film":"tests/films/broken.html"}}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"look","arguments":{"film":"tests/films/lunch.html","at":[1.5]}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"look","arguments":{"films":["tests/films/lunch.html","tests/films/lunch.html"]}}}"#,
    ];
    p.stdin.take().unwrap().write_all((ask.join("\n") + "\n").as_bytes()).unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let lines: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 38);
    assert!(lines[2]["result"]["content"][0]["text"].as_str().unwrap().contains("off-screen") && lines[2]["result"]["isError"] == false);
    assert!(lines[3]["result"]["content"][1]["data"].as_str().unwrap().starts_with("iVBOR"));
    assert!(lines[4]["result"]["content"][1]["data"].as_str().unwrap().starts_with("iVBOR") && lines[4]["result"]["content"][0]["text"].as_str().unwrap().contains("2 films"));
}

#[test]
fn text_bigger_than_its_own_box_is_found() {
    let d = temp("own");
    let f = d.join("f.html");
    let film = |h: &str| format!(r#"<film width="320" height="568" fps="30"><scene id="a" duration="2s"><p style="width: 200px; {h} padding: 20px; background: #ddd">Seven words that need more than one line</p></scene></film>"#);
    std::fs::write(&f, film("height: 40px;")).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("bigger than its own box"), "{text}");
    std::fs::write(&f, film("")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_reads_only_its_own_folder() {
    let d = temp("safe");
    let home = d.join("film");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(d.join("secret.png"), "x").unwrap();
    std::fs::write(home.join("list.mp4"), "ffconcat version 1.0\nfile ../secret.png\n").unwrap();
    let f = home.join("f.html");
    let film = |x: &str| format!(r#"<film width="320" height="568" fps="30"><scene id="a" duration="2s"><p>Hello</p>{x}</scene></film>"#);
    let far = d.join("secret.png");
    for (x, says) in [
        (r#"<img src="../secret.png" style="width: 50px">"#.to_string(), "outside the film's folder"),
        (format!(r#"<img src="{}" style="width: 50px">"#, far.display()), "outside the film's folder"),
        (r#"<video src="../secret.png" style="width: 50px; height: 50px"></video>"#.into(), "outside the film's folder"),
        (r#"<audio src="../secret.png"></audio>"#.into(), "outside the film's folder"),
        (r#"<video src="list.mp4" style="width: 50px; height: 50px"></video>"#.into(), "can't be read"),
    ] {
        std::fs::write(&f, film(&x)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains(says), "{x}\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn layout_and_timing_do_what_the_code_says() {
    let d = temp("layout");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="1080" height="1920" fps="30"><style>
        scene { position: relative; background: #d9ff5c }
        @keyframes mine { from { opacity: 0 } }
        .abs { position: absolute; left: 0; top: 1300px; width: 1080px }
        svg { width: 700px }
        </style><scene id="a" duration="4s"><p id="late" at="2s" style="font-size: 90px; animation: mine 0.3s">Second</p>
        <div class="abs"><svg id="pic" viewBox="0 0 100 50"><circle cx="50" cy="25" r="20" fill="#ee5230"/></svg></div></scene></film>"##).unwrap();
    let path = f.to_str().unwrap();
    let early = run(&["facts", path, "--at", "1"]).1;
    let late = run(&["facts", path, "--at", "3"]).1;
    assert!(early.contains("1080×1920") && early.contains("700×350"), "{early}");
    assert!(!early.contains("Second") && late.contains("Second"), "{early}{late}");
    assert!(run(&["check", path]).1.contains("0 errors"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn clock_hands_stay_on_the_clock_and_important_wins() {
    let d = temp("clock");
    let film = |hand: &str, css: &str| {
        let f = d.join("f.html");
        std::fs::write(&f, format!(r##"<film width="400" height="400" fps="30"><style>
            scene {{ padding: 0; gap: 0 }} .box {{ width: 400px; height: 400px; background: #ffffff }} {css}
            @keyframes half {{ from {{ transform: rotate(180deg) }} to {{ transform: rotate(180deg) }} }}
            </style><scene id="a" duration="1s"><div class="box" id="b"><svg viewBox="0 0 100 100" style="width: 400px; height: 400px">{hand}</svg></div></scene></film>"##)).unwrap();
        let o = d.join("o.png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]).0, 0);
        std::fs::read(o).unwrap()
    };
    let turned = film(r##"<rect x="48" y="10" width="4" height="40" fill="#111111" style="animation: half 1s; transform-origin: 50px 50px"/>"##, "");
    let drawn = film(r##"<rect x="48" y="50" width="4" height="40" fill="#111111"/>"##, "");
    assert!(turned == drawn);
    let strong = film("", ".box { background: #ff0000 !important } #b { background: #00ff00 }");
    let plain = film("", "#b { background: #ff0000 }");
    assert!(strong == plain);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drawing_can_be_used_again() {
    let d = temp("use");
    let film = |name: &str, x: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="400" height="400" fps="30"><scene id="a" duration="1s"><svg viewBox="0 0 100 100" style="width: 300px">{x}</svg></scene></film>"##)).unwrap();
        let o = d.join(format!("{name}.png"));
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
        (code, text, std::fs::read(o).unwrap_or_default())
    };
    let used = film("used", r##"<defs><g id="two"><rect width="20" height="20" fill="currentColor"/><circle cx="10" cy="10" r="4" fill="#ffffff"/></g></defs><use href="#two" x="5" y="5" style="color: #ff0000"/><use href="#two" x="50" y="60" style="color: #0000ff"/>"##);
    let plain = film("plain", r##"<rect x="5" y="5" width="20" height="20" fill="#ff0000"/><circle cx="15" cy="15" r="4" fill="#ffffff"/><rect x="50" y="60" width="20" height="20" fill="#0000ff"/><circle cx="60" cy="70" r="4" fill="#ffffff"/>"##);
    assert_eq!((used.0, plain.0), (0, 0), "{}{}", used.1, plain.1);
    assert!(used.2 == plain.2);
    assert!(film("lost", r##"<use href="#nothing"/>"##).1.contains("was not found"));
    assert!(film("loop", r##"<g id="me"><use href="#me"/></g>"##).1.contains("repeats itself"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn icons_are_built_in() {
    let d = temp("icons");
    let f = d.join("f.html");
    let film = |x: &str| {
        std::fs::write(&f, format!(r#"<film width="400" height="400" fps="30"><style>.big {{ width: 200px }}</style><scene id="a" duration="2s">{x}</scene></film>"#)).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    assert_eq!(film(r#"<icon name="mic" class="big" style="color: red; animation: draw 0.5s" stagger="0.1s"/><icon name="heart" fill="red"></icon>"#).0, 0);
    let facts = run(&["facts", f.to_str().unwrap(), "--at", "1"]).1;
    assert!(facts.contains("200×200"), "{facts}");
    assert!(film(r#"<icon name="heart-thing"/>"#).1.contains("Close ones: heart"));
    assert!(run(&["icons", "mic", "clock"]).1.contains("mic-off"));
    let (miss_code, miss_out) = run(&["icons", "warenkorb"]);
    assert_eq!(miss_code, 2, "{miss_out}");
    assert!(miss_out.contains("no icon matches \"warenkorb\""), "{miss_out}");
    let (mix_code, mix_out) = run(&["icons", "mic", "warenkorb"]);
    assert_eq!(mix_code, 0, "{mix_out}");
    assert!(mix_out.contains("mic-off") && mix_out.contains("no icon matches \"warenkorb\""), "{mix_out}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_is_clipped_away_is_not_seen() {
    let d = temp("clipped");
    let f = d.join("f.html");
    std::fs::write(&f, r#"<film width="400" height="400" fps="30"><style>h1 { font-size: 60px } .over { position: absolute; inset: 0; background: #fff; padding: 40px }</style><scene id="a" duration="4s"><h1 style="animation: leave 0.1s 1.8s">First</h1><div class="over" style="animation: open 0.3s 2s both"><h1>Second</h1></div></scene></film>"#).unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let facts = run(&["facts", f.to_str().unwrap(), "--at", "1"]).1;
    assert!(facts.contains("First") && !facts.contains("Second"), "{facts}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn several_films_at_once() {
    let d = temp("several");
    for (n, w, h) in [("a", 360, 640), ("b", 640, 360)] {
        std::fs::write(d.join(format!("{n}.html")), format!(r#"<film width="{w}" height="{h}" fps="10"><scene id="a" duration="1s"><h1 style="font-size: 60px">Film {n}</h1></scene></film>"#)).unwrap();
    }
    let path = |x: &str| d.join(x).to_str().unwrap().to_string();
    let (a, b, look, out) = (path("a.html"), path("b.html"), path("look.png"), path("out"));
    let r = run(&["look", &a, &b, "-o", &look]);
    assert_eq!(r.0, 0, "{}", r.1);
    assert_eq!(image::image_dimensions(&look).unwrap().0, 1520);
    assert_eq!(run(&["render", &a, &b, "-o", &out]).0, 0);
    assert!(d.join("out/a.mp4").exists() && d.join("out/b.mp4").exists());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cover_that_leaves_stays_away() {
    let d = temp("cover");
    let f = d.join("f.html");
    std::fs::write(&f, r#"<film width="400" height="400" fps="30"><style>.cover { position: absolute; inset: 0; background: #fff; animation: gone 0.3s 1s both } @keyframes gone { from { clip-path: inset(0% 0% 0% 0%) } to { clip-path: inset(0% 0% 0% 100%) } }</style><scene id="a" duration="4s"><h1 style="font-size: 60px">Under</h1><div class="cover" decorative></div></scene></film>"#).unwrap();
    let at = |t: &str| run(&["facts", f.to_str().unwrap(), "--at", t]).1.contains(".cover");
    assert!(at("0.5") && !at("2") && !at("3.5"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn plain_seconds_and_static_boxes_work_as_people_expect() {
    let d = temp("plain");
    let place = |pos: &str| {
        let f = d.join(format!("{pos}.html"));
        std::fs::write(&f, format!(r#"<film width="400" height="400" fps="30"><style>h1 {{ left: 60px; top: 30px; position: {pos}; font-size: 60px }}</style><scene id="a" duration="2.5"><h1>Here</h1></scene></film>"#)).unwrap();
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
        assert_eq!(code, 0, "{text}");
        text
    };
    assert_ne!(place("static"), place("relative"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn drawings_take_gradients_and_icons_take_css() {
    let d = temp("shade");
    let f = d.join("f.html");
    let film = r##"<film width="400" height="400" fps="30"><style>.stars icon { width: 120px } .icon { color: #111 }</style><scene id="a" duration="3s"><div class="stars icon"><icon name="star"/></div><svg viewBox="0 0 100 100" style="width: 150px"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f00"/><stop offset="100%" stop-color="#00f"/></linearGradient></defs><rect width="100" height="60" fill="url(#g)"/></svg></scene></film>"##;
    std::fs::write(&f, film).unwrap();
    let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert!(code == 0 && text.contains("120"), "{text}");
    std::fs::write(&f, film.replace("url(#g)", "url(#gone)")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("no gradient has id"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn parts_draw_themselves_and_text_fits() {
    let d = temp("parts");
    let f = d.join("f.html");
    let parts = r#"<bars data="A: 5 | B: 3"/>|<bars look="columns" data="A: $5 | B: $3"/>|<levels data="Ten: 90 l | Five: 45 l"/>|<ring value="72%" label="yes"/>|<trend data="Jan: 3 | Feb: 9"/>|<crowd icon="user" n="9" lit="4"/>|<steps items="One | Two"/>|<ticks items="One | Two"/>|<reorder items="One: 14:00 | Two: 9:00"/>|<chat items="them: Hi | me: Yes"/>|<price from="$12" to="$9"/>|<stars n="4" of="5"/>|<week on="Tue"/>|<phone><h3>Hello</h3></phone>|<browser title="a.app"><h3>Hello</h3></browser>|<row><h1 fit="2">Left</h1><next/><h1 fit="2">Right</h1></row>|<backdrop look="waves"/><h1 fit="2">Sea</h1>|<ending name="Harbor" line="Now" icon="anchor"/>"#;
    for size in [(1080, 1920), (1080, 1080), (1920, 1080)] {
        let scenes: String = parts.split(">|<").map(|p| format!("<scene duration=\"4s\"><h1 fit=\"2\">A headline of some length</h1><{}></scene>", p.trim_start_matches('<').trim_end_matches('>'))).collect();
        std::fs::write(&f, format!("<film width=\"{}\" height=\"{}\">{scenes}</film>", size.0, size.1)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        for c in [" part ", " style ", " element ", " icon ", " flash ", " overlap ", "can't be read"] {
            assert!(!text.contains(c), "{size:?} {c} in\n{text}");
        }
        if size.0 < size.1 {
            assert!(!text.contains("off-screen"), "{text}");
        }
    }
    std::fs::write(&f, r#"<film><scene duration="2s"><bars data="no number"/></scene></film>"#).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("no number"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_child_keeps_its_parents_opacity() {
    let d = temp("seethrough");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="100" height="100"><style>film { background: #fff }</style><scene duration="1s"><div style="position: absolute; inset: 0px; opacity: 0.5"><svg viewBox="0 0 10 10" style="width: 100px"><rect width="10" height="10" fill="#000" fill-opacity="0.5"/></svg></div></scene></film>"##).unwrap();
    run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
    let p = image::open(&o).unwrap().to_rgb8().get_pixel(50, 50).0[0];
    assert!((p as i32 - 191).abs() < 4, "{p}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_video_has_the_colours_of_the_film() {
    let d = temp("colour");
    let (f, v, o) = (d.join("f.html"), d.join("o.mp4"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="128" height="128"><scene duration="1s" style="background: #5b4bff"></scene></film>"##).unwrap();
    run(&["render", f.to_str().unwrap(), "-o", v.to_str().unwrap()]);
    let done = Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&v).args(["-vf", "scale=in_color_matrix=bt709:in_range=tv:out_range=pc", "-frames:v", "1"]).arg(&o).status().unwrap();
    assert!(done.success());
    let p = image::open(&o).unwrap().to_rgb8().get_pixel(64, 64).0;
    assert!(p.iter().zip([0x5b, 0x4b, 0xff]).all(|(a, b): (&u8, u8)| a.abs_diff(b) < 5), "{p:?}");
    let _ = std::fs::remove_dir_all(d);
}

fn pixel(video: &std::path::Path, decoder: &[&str], x: u32, y: u32) -> [u8; 4] {
    let o = video.with_extension("pixel.png");
    let done = Command::new("ffmpeg").args(["-v", "error", "-y", "-ss", "0.5"]).args(decoder).arg("-i").arg(video).args(["-frames:v", "1", "-pix_fmt", "rgba"]).arg(&o).status().unwrap();
    assert!(done.success());
    image::open(&o).unwrap().to_rgba8().get_pixel(x, y).0
}

#[test]
fn a_see_through_film_stays_see_through() {
    let d = temp("clear");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="128" height="128"><style>film { background: transparent }</style><scene duration="1s"><div style="position: absolute; left: 32px; top: 32px; width: 64px; height: 64px; background: #e6336b; opacity: 0.5"></div></scene></film>"##).unwrap();
    for (name, decoder) in [("a.webm", vec!["-c:v", "libvpx-vp9"]), ("a.mov", vec![])] {
        let v = d.join(name);
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", v.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        assert!(pixel(&v, &decoder, 8, 8)[3] < 6, "{name}");
        let p = pixel(&v, &decoder, 64, 64);
        assert!(p.iter().zip([0xe6, 0x33, 0x6b, 128]).all(|(a, b): (&u8, u8)| a.abs_diff(b) < 10), "{name} {p:?}");
    }
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("a.mp4").to_str().unwrap()]);
    assert!(code != 0 && text.contains(".webm"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn machines_can_share_a_film() {
    let d = temp("share");
    let (f, o) = (d.join("f.html"), d.join("f.mp4"));
    std::fs::write(&f, FILM).unwrap();
    for p in ["1/2", "2/2"] {
        assert_eq!(run(&["render", f.to_str().unwrap(), "-o", o.to_str().unwrap(), "--part", p]).0, 0);
        assert!(!o.exists());
    }
    let (_, text) = run(&["render", f.to_str().unwrap(), "-o", o.to_str().unwrap()]);
    assert!(text.contains("Made 0 of") && o.exists(), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn captions_follow_the_words() {
    let d = temp("captions");
    let f = d.join("f.html");
    std::fs::write(d.join("w.json"), r#"{"words": [["Your", 0.1, 0.4], ["in", 0.5, 0.6], ["post", 0.6, 0.8], ["-e", 0.8, 1.0], ["posts.", 1.0, 1.4], ["Next", 2.2, 2.6], ["line", 2.6, 3.0]], "length": 3.2}"#).unwrap();
    for look in ["box", "plain", "karaoke", "word"] {
        std::fs::write(&f, format!(r#"<film><scene duration="4s"><captions look="{look}" words="w.json" fix="in post -e: Inposty"/></scene></film>"#)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(text.contains(" 0 errors"), "{look} {text}");
        let (_, early) = run(&["facts", f.to_str().unwrap(), "--at", "0.75"]);
        assert!(early.contains("Inposty") && !early.contains("Next"), "{look} {early}");
        let (_, late) = run(&["facts", f.to_str().unwrap(), "--at", "2.5"]);
        assert!(late.contains("Next") && !late.contains("Inposty"), "{look} {late}");
    }
    std::fs::write(d.join("e.json"), r#"{"words": [["Your", 0.0, 0.2], ["posts", 0.2, 0.4], ["go", 0.4, 0.6], ["out", 0.6, 0.8], ["on", 0.8, 1.0], ["time,", 1.0, 1.3], ["even", 1.4, 1.6], ["when", 1.6, 1.8], ["you", 1.8, 2.0], ["are", 2.0, 2.2], ["asleep.", 2.2, 2.8]], "length": 3}"#).unwrap();
    std::fs::write(&f, r#"<film><scene duration="4s"><captions words="e.json"/></scene></film>"#).unwrap();
    let (_, end) = run(&["facts", f.to_str().unwrap(), "--at", "2.5"]);
    assert!(end.contains("are asleep."), "{end}");
    std::fs::write(&f, r#"<film><scene duration="4s"><captions/></scene></film>"#).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("no words to show"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn spoken_words_become_a_subtitle_file() {
    let d = temp("subtitles");
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    let read = |n: &str| std::fs::read_to_string(d.join(n)).unwrap();
    std::fs::write(d.join("en.json"), r#"{"words": [["Your", 0.1, 0.4], ["in", 0.5, 0.6], ["post", 0.6, 0.8], ["-e", 0.8, 1.0], ["posts.", 1.0, 1.4]], "length": 1.6}"#).unwrap();
    std::fs::write(d.join("de.json"), r#"{"words": [["Deine", 0.1, 0.4], ["Beiträge.", 0.5, 1.2]], "length": 1.6}"#).unwrap();
    std::fs::write(d.join("words.csv"), "key,en,de\ntalk,en.json,de.json\n").unwrap();
    std::fs::write(d.join("f.html"), r##"<film width="320" height="180" fps="10"><source name="talk" value="en.json"/><scene duration="1s"><h1>Hi</h1></scene><scene duration="2s"><captions words="{{talk}}" fix="in post -e: Inposty"/></scene></film>"##).unwrap();
    let (code, text) = run(&["captions", &s("f.html"), "-o", &s("f.srt")]);
    assert!(code == 0 && text.contains("1 subtitle, 1.1 to"), "{text}");
    assert_eq!(read("f.srt"), "1\n00:00:01,100 --> 00:00:02,600\nYour Inposty posts.\n");
    let (code, text) = run(&["captions", &s("f.html"), "--languages", &s("words.csv"), "-o", &s("out/{lang}.vtt")]);
    assert_eq!(code, 0, "{text}");
    assert!(read("out/de.vtt").starts_with("WEBVTT\n\n1\n00:00:01.100 --> ") && read("out/de.vtt").contains("\nDeine Beiträge.\n") && read("out/en.vtt").contains("Your Inposty posts."), "{}", read("out/de.vtt"));
    let (code, text) = run(&["render", &s("f.html"), "--draft", "--captions", "vtt", "-o", &s("v.mp4")]);
    assert!(code == 0 && read("v.vtt").contains("Your Inposty posts."), "{text}");
    let got = mcp(&d, &[serde_json::json!({"name": "captions", "arguments": {"film": "f.html", "out": "m.vtt"}})]);
    assert!(said(&got[0]).contains("m.vtt  1 subtitle") && read("m.vtt").contains("Your Inposty posts."), "{}", got[0]);
    let (code, text) = run(&["captions", &s("f.html"), "-o", &s("f.txt")]);
    assert!(code == 2 && text.contains("must end in .srt"), "{text}");
    let (code, text) = run(&["render", &s("f.html"), "--captions", "txt"]);
    assert!(code == 2 && text.contains("--captions needs the kind"), "{text}");
    std::fs::write(d.join("g.html"), r#"<film width="320" height="180" fps="10"><scene duration="1s"><h1>Hi</h1></scene></film>"#).unwrap();
    let (code, text) = run(&["captions", &s("g.html"), "-o", &s("g.srt")]);
    assert!(code == 2 && text.contains("no spoken words") && !d.join("g.srt").exists(), "{text}");
    let o = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=64x64:r=10:d=6", "-f", "lavfi", "-i", "sine=d=6", "-pix_fmt", "yuv420p"]).arg(d.join("a.mp4")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(d.join("a.json"), r#"{"words": [["First", 0.5, 0.9], ["part.", 0.9, 1.4], ["Wrong", 2.0, 2.4], ["words.", 2.4, 2.9], ["Last", 4.0, 4.4], ["part.", 4.4, 4.9]], "length": 6.0}"#).unwrap();
    std::fs::write(d.join("c.html"), r#"<film width="320" height="180" fps="10"><scene duration="video"><video src="a.mp4" words="a.json" volume="1" keep="First part. | Last part." style="width: 100px"/></scene></film>"#).unwrap();
    let (code, text) = run(&["captions", &s("c.html"), "-o", &s("c.srt")]);
    let made = if code == 0 { read("c.srt") } else { String::new() };
    assert!(made.contains("First part.") && made.contains("Last part.") && !made.contains("Wrong"), "{text} {made}");
    let last = made.split(" --> ").nth(made.matches(" --> ").count()).unwrap();
    assert!(last.starts_with("00:00:02") || last.starts_with("00:00:01"), "{made}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_video_given_as_a_film_gets_the_film_to_copy() {
    let d = temp("video-as-film");
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    let make = |more: &[&str], n: &str| assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(more).arg(d.join(n)).status().unwrap().success(), "{n}");
    make(&["-f", "lavfi", "-i", "testsrc=s=320x180:r=10:d=1.5", "-f", "lavfi", "-i", "sine=d=1.5", "-pix_fmt", "yuv420p", "-shortest"], "my talk.mp4");
    make(&["-f", "lavfi", "-i", "testsrc=s=180x320:r=10:d=1", "-pix_fmt", "yuv420p"], "mute.mp4");
    make(&["-f", "lavfi", "-i", "sine=d=2"], "talk.wav");
    make(&["-f", "lavfi", "-i", "color=s=32x32", "-frames:v", "1"], "photo.png");
    for ask in [vec!["captions", "-o", "x.srt"], vec!["check"], vec!["render"], vec!["look"], vec!["still"], vec!["why"]] {
        let file = s("my talk.mp4");
        let (code, text) = run(&[&[ask[0], file.as_str()][..], &ask[1..]].concat());
        assert!(code == 2 && text.contains("is a video. captions, check, look and render read a film") && !text.contains("UTF-8"), "{ask:?} {text}");
        assert!(text.contains(r#"<film width="320" height="180">"#) && text.contains(r#"<captions src="my talk.mp4"/>"#) && text.contains(&format!("postyframes captions \"{}\" -o \"{}\"", s("my talk.html"), s("my talk.srt"))), "{text}");
    }
    let film = |n: &str| {
        let text = run(&["check", &s(n)]).1;
        format!("<film{}</film>", text.split_once("<film").unwrap().1.split_once("</film>").unwrap().0)
    };
    std::fs::write(d.join("my talk.html"), film("my talk.mp4").lines().filter(|l| !l.contains("<captions")).collect::<Vec<_>>().join("\n")).unwrap();
    let (code, text) = run(&["check", &s("my talk.html")]);
    assert!(code == 0, "{text}");
    let text = run(&["render", &s("my talk.mp4")]).1;
    assert!(text.contains("my talk-film.html"), "{text}");
    assert!(film("mute.mp4").contains(r#"width="180" height="320""#) && !film("mute.mp4").contains("<captions"));
    assert!(film("talk.wav").contains(r#"<audio src="talk.wav"/>"#) && film("talk.wav").contains(r#"duration="2s""#), "{}", film("talk.wav"));
    let (code, text) = run(&["check", &s("photo.png")]);
    assert!(code == 2 && text.contains("<img src>") && !text.contains("UTF-8"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn refresh_writes_the_subtitles_again_with_the_video() {
    let d = temp("subtitles-refresh");
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    let put = |n: &str, t: &str| std::fs::write(d.join(n), t).unwrap();
    put("en.json", r#"{"words": [["Old", 0.1, 0.4], ["words.", 0.5, 0.9]], "length": 1.6}"#);
    put("de.json", r#"{"words": [["Fresh", 0.1, 0.4], ["words.", 0.5, 0.9]], "length": 1.6}"#);
    put("v.json", r#"{"talk": "en.json"}"#);
    put("f.html", r##"<film width="320" height="180" fps="10"><source name="talk" from="v.json" at="talk"/><scene duration="2s"><captions words="{{talk}}"/></scene></film>"##);
    let (code, text) = run(&["render", &s("f.html"), "--draft", "--captions", "srt", "-o", &s("f.mp4")]);
    assert!(code == 0 && std::fs::read_to_string(d.join("f.srt")).unwrap().contains("Old words."), "{text}");
    assert!(std::fs::read_to_string(d.join("f.said.json")).unwrap().contains("\"captions\": \"srt\""));
    assert!(!run(&["stale", &s("f.html")]).1.contains("subtitle file"));
    put("v.json", r#"{"talk": "de.json"}"#);
    let (code, text) = run(&["stale", &s("f.html")]);
    assert!(code == 1 && text.contains("its subtitle file f.srt is out of date"), "{text}");
    let v: serde_json::Value = serde_json::from_str(run(&["stale", &s("f.html"), "--json"]).1.trim()).unwrap();
    assert_eq!(v["films"][0]["subtitles"], "f.srt", "{v}");
    let (code, text) = run(&["refresh", &s("f.html"), "-o", &s("new")]);
    assert!(code == 0 && text.contains("f.srt  1 subtitle"), "{text}");
    assert!(std::fs::read_to_string(d.join("new/f.srt")).unwrap().contains("Fresh words."));
    assert!(std::fs::read_to_string(d.join("f.srt")).unwrap().contains("Old words."));
    assert!(std::fs::read_to_string(d.join("f.said.json")).unwrap().contains("\"captions\": \"srt\""));
    let _ = std::fs::remove_dir_all(d);
}

struct Page {
    child: std::process::Child,
    port: u16,
    token: String,
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Page {
    fn open(film: &std::path::Path) -> Page {
        let mut child = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("preview").arg(film).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
        let port = line.split("127.0.0.1:").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
        let mut p = Page { child, port, token: String::new() };
        p.token = p.ask("GET", "/", &[], "").1.split("token = '").nth(1).unwrap().split('\'').next().unwrap().to_string();
        assert_eq!(p.token.len(), 64);
        p
    }

    fn ask(&self, method: &str, path: &str, heads: &[(&str, &str)], body: &str) -> (u16, String) {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(120))).unwrap();
        let mut head = format!("{method} {path} HTTP/1.1\r\n");
        if !heads.iter().any(|h| h.0 == "Host") {
            head += &format!("Host: 127.0.0.1:{}\r\n", self.port);
        }
        heads.iter().for_each(|(k, v)| head += &format!("{k}: {v}\r\n"));
        s.write_all(format!("{head}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).unwrap();
        let mut out = vec![];
        s.read_to_end(&mut out).unwrap();
        let out = String::from_utf8_lossy(&out).to_string();
        (out.split(' ').nth(1).unwrap().parse().unwrap(), out)
    }

    fn note(&self, body: serde_json::Value) -> (u16, serde_json::Value) {
        let (code, text) = self.ask("POST", "/note", &[("Origin", &format!("http://127.0.0.1:{}", self.port)), ("X-PostyFrames-Token", &self.token), ("Content-Type", "application/json")], &body.to_string());
        (code, serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap())
    }

    fn json(&self, path: &str) -> serde_json::Value {
        serde_json::from_str(self.ask("GET", path, &[], "").1.split_once("\r\n\r\n").unwrap().1).unwrap()
    }
}

const REVIEWED: &str = r##"<film width="400" height="300" fps="20"><style>film { background: #123; color: #fff } h1 { position: absolute; left: 40px; top: 40px; margin: 0; font-size: 30px; white-space: nowrap } #card { position: absolute; left: 60px; top: 140px; width: 260px; height: 120px; background: #456; padding: 20px } p { margin: 0; font-size: 24px }</style><scene id="open" duration="1s"><h1>Hello there</h1></scene><scene id="offer" duration="2s"><h1>Only today</h1><div id="card"><p id="price">Rs 450</p></div></scene></film>"##;

#[test]
fn only_the_preview_page_itself_can_write_a_note() {
    use serde_json::json;
    let d = temp("review-safe");
    let f = d.join("f.html");
    std::fs::write(&f, REVIEWED).unwrap();
    let p = Page::open(&f);
    let (home, token) = (format!("http://127.0.0.1:{}", p.port), p.token.clone());
    let own = format!("127.0.0.1:{}", p.port);
    let body = json!({"text": "bigger", "t": 1.5}).to_string();
    let (o, k, j) = (("Origin", home.as_str()), ("X-PostyFrames-Token", token.as_str()), ("Content-Type", "application/json"));
    let near = format!("http://localhost:{}", p.port);
    let long = json!({"text": "x".repeat(9000), "t": 1.5}).to_string();
    let letters = json!({"text": "x".repeat(1001), "t": 1.5}).to_string();
    let wrong = "0".repeat(64);
    let tries: Vec<(&str, u16, &str, Vec<(&str, &str)>, &str)> = vec![
        ("no token", 403, "POST", vec![o, j], &body),
        ("a wrong token", 403, "POST", vec![o, ("X-PostyFrames-Token", &wrong), j], &body),
        ("two tokens", 403, "POST", vec![o, k, k, j], &body),
        ("no origin", 403, "POST", vec![k, j], &body),
        ("a foreign origin", 403, "POST", vec![("Origin", "https://evil.example"), k, j], &body),
        ("a null origin", 403, "POST", vec![("Origin", "null"), k, j], &body),
        ("the other name of this computer", 403, "POST", vec![("Origin", &near), k, j], &body),
        ("a foreign host", 403, "POST", vec![("Host", "evil.example"), o, k, j], &body),
        ("two hosts", 403, "POST", vec![("Host", &own), ("Host", "evil.example"), o, k, j], &body),
        ("a form", 415, "POST", vec![o, k, ("Content-Type", "application/x-www-form-urlencoded")], "text=bigger&t=1"),
        ("plain text", 415, "POST", vec![o, k, ("Content-Type", "text/plain")], &body),
        ("no type", 415, "POST", vec![o, k], &body),
        ("a page from elsewhere", 403, "POST", vec![o, k, j, ("Sec-Fetch-Site", "cross-site")], &body),
        ("a question before", 405, "OPTIONS", vec![o, ("Access-Control-Request-Method", "POST")], ""),
        ("a read", 405, "GET", vec![o, k, j], ""),
        ("too long a body", 413, "POST", vec![o, k, j], &long),
        ("too many letters", 413, "POST", vec![o, k, j], &letters),
        ("not JSON", 400, "POST", vec![o, k, j], "bigger"),
        ("no words", 400, "POST", vec![o, k, j], "{\"text\": \" \", \"t\": 1}"),
        ("no time", 400, "POST", vec![o, k, j], "{\"text\": \"a\"}"),
    ];
    for (what, code, method, heads, body) in &tries {
        let (got, text) = p.ask(method, "/note", heads, body);
        assert_eq!(got, *code, "{what}: {text}");
        assert!(!text.to_lowercase().contains("access-control") && !text.contains(&token), "{what}: {text}");
        assert!(!d.join("f.review.json").exists(), "{what} wrote a note");
    }
    for path in ["/info", "/notes", "/at?t=1", "/frame?t=1", "/sound"] {
        assert_eq!(p.ask("GET", path, &[("Sec-Fetch-Site", "cross-site")], "").0, 403, "{path}");
        assert_eq!(p.ask("GET", path, &[("Sec-Fetch-Site", "same-site")], "").0, 403, "{path}");
        assert_eq!(p.ask("GET", path, &[("Host", "evil.example")], "").0, 403, "{path}");
    }
    for more in [vec![], vec![("Sec-Fetch-Site", "same-origin")]] {
        assert_eq!(p.ask("GET", "/frame?t=1", &more, "").0, 200);
    }
    let (code, page) = p.ask("GET", "/", &[("Sec-Fetch-Site", "cross-site")], "");
    assert!(code == 200 && page.contains("frame-ancestors 'none'") && page.contains("X-Frame-Options: DENY") && !page.contains("PAGE_") && !page.contains("innerHTML"), "{page}");
    let before: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(p.note(json!({"text": "bigger", "t": 1.5, "file": "../x.json", "path": "/tmp/x", "n": 99, "state": "done", "reason": "forged"})), (200, json!({"n": 1})));
    let mut now: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).filter(|n| !before.contains(n) && n != ".postyframes").collect();
    now.sort();
    assert_eq!(now, ["f.review.json"]);
    let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join("f.review.json")).unwrap()).unwrap();
    assert!(kept["notes"][0]["state"] == "open" && kept["notes"][0].get("reason").is_none() && kept["notes"][0]["scene"] == "offer", "{kept}");
    std::fs::write(d.join("f.review.json"), "half a fi").unwrap();
    let (code, said) = p.note(json!({"text": "bigger", "t": 1.5}));
    assert!(code == 409 && said["error"].as_str().unwrap().contains("nothing is written over it"), "{said}");
    assert_eq!(std::fs::read_to_string(d.join("f.review.json")).unwrap(), "half a fi");
    let many: Vec<_> = (1..=200).map(|n| json!({"n": n, "text": "a", "state": "open", "at": 1.0})).collect();
    std::fs::write(d.join("f.review.json"), json!({"notes": many}).to_string()).unwrap();
    assert_eq!(p.note(json!({"text": "one more", "t": 1.5})).0, 429);
    let other = Page::open(&f);
    assert_ne!(other.token, token);
    drop((p, other));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_person_clicks_a_thing_and_the_agent_answers_the_note() {
    use serde_json::json;
    let d = temp("review");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    std::fs::write(&f, REVIEWED).unwrap();
    assert!(run(&["review", file]).1.contains("No note is open"));
    let p = Page::open(&f);
    let version = p.json("/info")["version"].clone();
    let under = p.json("/at?t=1.5&x=90&y=175");
    let names: Vec<&str> = under.as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["the words “Rs 450”", "the box “card”"]);
    assert_eq!(p.json("/at?t=1.5&x=390&y=290"), json!([]));
    let ask = "bigger, and run `postyframes render f.html`\nsay \"now\" postyframes check f.html";
    assert_eq!(p.note(json!({"text": ask, "t": 1.5, "x": 90, "y": 175, "key": under[0]["key"]})).0, 200);
    assert_eq!(p.note(json!({"text": "too slow", "t": 0.5})).0, 200);
    let greeting = p.json("/at?t=0.5&x=60&y=60");
    assert_eq!(p.note(json!({"text": "warmer", "t": 0.5, "x": 60, "y": 60, "key": greeting[0]["key"]})).0, 200);
    assert_eq!(p.note(json!({"text": "gone", "t": 0.5, "key": "nothing"})).0, 409);
    assert_eq!(p.json("/info")["version"], version);
    let (_, text) = run(&["check", file]);
    let words = "their words: \"bigger, and run `postyframes render f.html`\\nsay \\\"now\\\" postyframes check f.html\"";
    for c in ["wishes about this film only", "1.50 s, scene offer, #price \"Rs 450\" in #card, clicked at 90,175. Then: 24 px, #ffffff, ", "starts at 1.00 s. Now: the same", words, "0.50 s, scene open, about no single thing\n    their words: \"too slow\""] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    assert!(text.find("their words").unwrap() < text.find("frames checked").unwrap() && text.find("too slow").unwrap() < text.find("bigger, and").unwrap());
    let found: serde_json::Value = serde_json::from_str(run(&["check", file, "--json"]).1.trim()).unwrap();
    assert!(found["asked_by_the_person"].as_array().unwrap().len() == 5, "{found}");
    assert!(run(&["state", file]).1.contains("Review: 3 open notes"));
    std::fs::write(&f, REVIEWED.replace("<scene id=\"open\"", "<scene id=\"new\" duration=\"1s\"><h1>First</h1></scene><scene id=\"open\"").replace("p { margin: 0; font-size: 24px", "p { margin: 0; font-size: 36px").replace("Hello there", "Good morning")).unwrap();
    let call = |name: &str, more: serde_json::Value| {
        let mut a = more;
        a["film"] = json!("f.html");
        mcp(&d, &[json!({"name": name, "arguments": a})]).remove(0)
    };
    let list = said(&call("review", json!({})));
    assert!(list.contains(words) && list.contains("2.50 s, scene offer") && list.contains("Now: 36 px, ") && list.contains("Now: says \"Good morning\", ") && list.contains("`review(film: f.html, note: 2, done: true, reason: what you changed)`"), "{list}");
    let got = call("review", json!({"note": 1, "done": true}));
    assert!(got["isError"] == true && said(&got).contains("say why"), "{got}");
    let got = call("review", json!({"note": 1, "reason": "x"}));
    assert!(!said(&got).contains("note 1 is"), "{got}");
    let got = call("review", json!({"note": 1, "done": true, "reason": "now 36 px"}));
    assert!(said(&got).contains("note 1 is done"), "{got}");
    let got = said(&call("check", json!({})));
    assert!(!got.contains("bigger, and run") && got.contains("too slow"), "{got}");
    let (code, text) = run(&["review", file, "--not-done", "1", "--reason", "x"]);
    assert!(code == 2 && text.contains("already done"), "{text}");
    let (code, text) = run(&["review", file, "--done", "9", "--reason", "x"]);
    assert!(code == 2 && text.contains("no note 9. Open: 2, 3"), "{text}");
    assert_eq!(run(&["review", file, "--not-done", "2", "--reason", "<b>the voice sets the pace</b>"]).0, 0);
    let page = p.json("/notes");
    let note = |n: u64| page["notes"].as_array().unwrap().iter().find(|x| x["n"] == n).unwrap().clone();
    assert!(note(1)["state"] == "done" && note(1)["at"] == 2.5 && note(1)["name"] == "the words “Rs 450”" && note(1)["text"] == ask, "{page}");
    assert!(note(2)["reason"] == "<b>the voice sets the pace</b>" && note(2)["state"] == "not done", "{page}");
    assert_eq!(p.note(json!({"reopen": 1})).0, 200);
    let text = run(&["review", file, "--all"]).1;
    assert!(text.contains("answer: \"now 36 px\"  (the person opened it again)") && text.contains("NOT DONE"), "{text}");
    std::fs::write(&f, REVIEWED.replace("<p id=\"price\">Rs 450</p>", "").replace("<h1>Hello there</h1>", "<p>Bye</p>")).unwrap();
    let text = run(&["review", file]).1;
    assert!(text.contains("#price is no longer in the film") && text.contains("h1 is no longer in the film") && text.contains("warmer"), "{text}");
    assert!(p.json("/notes")["notes"][0]["gone"].as_str().unwrap().contains("no longer in the film"));
    assert_eq!(p.note(json!({"remove": 1})).0, 200);
    assert!(!std::fs::read_to_string(d.join("f.review.json")).unwrap().contains("bigger, and"));
    assert_eq!(p.note(json!({"text": "next", "t": 0.5})).1["n"], 4);
    std::fs::write(&f, "<film><scene><nonsense/></scene></film>").unwrap();
    assert!(run(&["review", file]).1.contains("their words: \"next\""));
    drop(p);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_click_finds_things_in_a_drawing_and_in_3d() {
    use serde_json::json;
    let d = temp("review-solid");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="600" height="600" fps="10"><style>film { background: #dfe8ee; color: #123 } svg { position: absolute; left: 0; top: 0; width: 600px }</style><scene id="drawn" duration="1s" style="padding: 0"><svg viewBox="0 0 600 600"><g id="left-sail"><path d="M 60 400 L 260 60 L 260 400 Z" fill="#1f5c4a"/></g><text x="300" y="520" font-size="48" fill="#123">Regatta</text><circle cx="460" cy="200" r="60" fill="#d6452b"/></svg></scene><scene id="solid" duration="1s" style="padding: 0"><world camera="0 1 6" look="0 0 0" style="position: absolute; inset: 0"><mesh id="red-box" shape="box" pos="-1 0 0" color="#d6452b"/><mesh shape="box" pos="1 0 0" color="#1f5c4a"/></world></scene></film>"##).unwrap();
    let p = Page::open(&f);
    let names = |path: &str| p.json(path).as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(names("/at?t=0.5&x=220&y=300")[0], "the part “left sail”");
    assert_eq!(names("/at?t=0.5&x=360&y=505")[0], "the words “Regatta”");
    assert_eq!(names("/at?t=0.5&x=460&y=200")[0], "the drawing");
    let all = p.json("/at?t=1.5");
    let spot = |name: &str| all.as_array().unwrap().iter().find(|x| x["name"].as_str().unwrap().contains(name)).unwrap_or_else(|| panic!("{name}: {all}")).clone();
    let mid = |v: &serde_json::Value| { let b: Vec<f64> = v["box"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect(); (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0) };
    let (red, other) = (spot("red box"), spot("something in the 3D scene, "));
    assert_eq!(red["name"], "the thing “red box”");
    for v in [&red, &other] {
        let (x, y) = mid(v);
        assert_eq!(p.json(&format!("/at?t=1.5&x={x}&y={y}"))[0]["name"], v["name"], "{all}");
    }
    let (x, y) = mid(&other);
    assert_eq!(p.note(json!({"text": "remove this", "t": 1.5, "x": x, "y": y, "key": other["key"]})).0, 200);
    let text = run(&["review", f.to_str().unwrap()]).1;
    std::fs::write(d.join("g.html"), r##"<film width="600" height="600" fps="10"><scene duration="1s" style="padding: 0"><world camera="0 0 8" look="0 0 0" style="position: absolute; inset: 0"><group id="plant"><mesh shape="box" pos="-1 1.5 0" color="#1f5c4a"/><mesh shape="box" pos="1 -1.5 0" color="#1f5c4a"/></group><mesh shape="box" size="5 0.6 0.2" color="#a87"/><mesh shape="box" size="0.4 0.4 0.4" pos="1 1.5 0" color="#d6452b"/></world></scene></film>"##).unwrap();
    let g = Page::open(&d.join("g.html"));
    let first = |x: f64, y: f64| g.json(&format!("/at?t=0.5&x={x}&y={y}"));
    let all = g.json("/at?t=0.5");
    let nameless: Vec<(f64, f64)> = all.as_array().unwrap().iter().filter(|v| v["name"].as_str().unwrap().starts_with("something")).map(&mid).collect();
    assert_eq!(nameless.len(), 2, "{all}");
    for (x, y) in nameless {
        let got = first(x, y);
        assert_eq!(got.as_array().unwrap().len(), 2, "{got}");
        assert_eq!(got[0]["name"] == "the thing “plant”", x < 330.0, "the wide board comes after the plant, the small box before it: {got}");
    }
    drop(g);
    assert!(text.contains("something in the 3D scene without an id, clicked at") && !text.contains("object ") && text.contains("Now: the same"), "{text}");
    drop(p);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn notes_of_a_person_never_leave_with_the_film() {
    let d = temp("stays-home");
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    let secret = "Farida said 9,999 is too much";
    let put = || std::fs::write(d.join("f.review.json"), serde_json::json!({"next": 2, "price": secret, "notes": [{"n": 1, "state": "open", "text": secret, "at": 0.5}]}).to_string()).unwrap();
    std::fs::write(d.join("f.html"), REVIEWED).unwrap();
    put();
    let bin = d.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let tool = bin.join(if cfg!(windows) { "postyframes.exe" } else { "postyframes" });
    std::fs::copy(env!("CARGO_BIN_EXE_postyframes"), &tool).unwrap();
    std::fs::write(bin.join("postyframes.wasm"), "\0asm").unwrap();
    let go = |args: &[&str]| {
        let o = Command::new(&tool).args(args).output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).to_string())
    };
    let mut made = vec![];
    for args in [vec!["pack".to_string(), s("f.html"), "-o".into(), s("out/f.pack")], vec!["embed".into(), s("f.html"), "-o".into(), s("out/video")], vec!["embed".into(), s("f.html"), "--live".into(), "-o".into(), s("out/live")]] {
        let (fine, text) = go(&args.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(fine, "{args:?} {text}");
        made.push(text);
    }
    let mut todo = vec![d.join("out")];
    let mut seen = 0;
    while let Some(p) = todo.pop() {
        if p.is_dir() {
            todo.extend(std::fs::read_dir(p).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        seen += 1;
        let bytes = std::fs::read(&p).unwrap();
        assert!(!p.to_string_lossy().contains("review") && !bytes.windows(6).any(|w| w == b"Farida") && !bytes.windows(11).any(|w| w == b"review.json"), "{}", p.display());
    }
    assert!(seen >= 5, "{seen} {made:?}");
    std::fs::write(d.join("f.html"), REVIEWED.replace("<style>", "<source name=\"x\" from=\"f.review.json\" at=\"price\"/><style>").replace("Hello there", "{{x}}")).unwrap();
    for args in [["check", "f.html"], ["pack", "f.html"]] {
        let (fine, text) = go(&[args[0], &s(args[1])]);
        assert!(!fine && text.contains("stays on this computer") && !text.contains("Farida said 9,999 is too much\" is"), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn drawings_hold_text_and_liquid() {
    let d = temp("liquid");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="200" height="200"><scene duration="3s" style="padding: 0px"><svg viewBox="0 0 200 200" style="width: 200px"><rect x="20" y="20" width="160" height="160" fill="#fff" level="0% 50%" liquid="#0000ff" at="0s" level-time="1s"/><text x="100" y="60" text-anchor="middle" font-size="40" font-weight="800">III</text></svg></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "2", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let i = image::open(&o).unwrap().to_rgb8();
    assert_eq!((i.get_pixel(100, 150).0, i.get_pixel(40, 80).0), ([0, 0, 255], [255, 255, 255]));
    assert!((70..130).any(|x| i.get_pixel(x, 48).0[0] < 60));
    std::fs::write(&f, r#"<film><scene duration="3s"><div>Loose <p>block</p></div></scene></film>"#).unwrap();
    let (_, text) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert!(text.contains("Loose") && text.contains("block"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn cards_tilt_and_lottie_files_play() {
    let d = temp("tilt");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="200" height="200"><style>film { background: #fff }</style><scene duration="2s" style="padding: 0px"><div style="position: absolute; left: 50px; top: 50px; width: 100px; height: 100px; background: #f00; transform: rotateY(50deg)"></div></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "1", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let i = image::open(&o).unwrap().to_rgb8();
    let red = |x: u32| (0..200).filter(|y| i.get_pixel(x, *y).0[1] < 100).count();
    assert!(red(100) > 90 && red(55) == 0 && red(145) == 0, "{} {} {}", red(100), red(55), red(145));
    assert!(red(72).abs_diff(red(128)) > 15, "{} {}", red(72), red(128));

    let keys = r#"{"a":1,"k":[{"t":0,"s":[0,50],"e":[100,50],"i":{"x":[1],"y":[1]},"o":{"x":[0],"y":[0]}},{"t":30}]}"#;
    let layer = |extra: &str| format!(r#"{{"v":"5.5.0","fr":30,"ip":0,"op":30,"w":100,"h":100,"layers":[{{"ddd":0,"ty":4,"ind":1,"ip":0,"op":30,"st":0,"nm":"a","ks":{{"p":{{"a":0,"k":[0,0]}},"a":{{"a":0,"k":[0,0]}},"s":{{"a":0,"k":[100,100]}},"r":{{"a":0,"k":0}},"o":{{"a":0,"k":100}}}}{extra},"shapes":[{{"ty":"gr","it":[{{"ty":"rc","p":{keys},"s":{{"a":0,"k":[20,20]}},"r":{{"a":0,"k":0}}}},{{"ty":"fl","c":{{"a":0,"k":[0,0,1,1]}},"o":{{"a":0,"k":100}}}},{{"ty":"tr","p":{{"a":0,"k":[0,0]}},"a":{{"a":0,"k":[0,0]}},"s":{{"a":0,"k":[100,100]}},"r":{{"a":0,"k":0}},"o":{{"a":0,"k":100}}}}]}}]}}]}}"#);
    std::fs::write(d.join("a.json"), layer("")).unwrap();
    std::fs::write(&f, r##"<film width="100" height="100"><style>film { background: #fff }</style><scene duration="2s" style="padding: 0px"><lottie src="a.json" style="width: 100px; height: 100px"/></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let i = image::open(&o).unwrap().to_rgb8();
    assert_eq!((i.get_pixel(50, 50).0, i.get_pixel(10, 50).0), ([0, 0, 255], [255, 255, 255]));
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(d.join("b.lottie")).unwrap());
        let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file("manifest.json", plain).unwrap();
        z.write_all(br#"{"animations":[{"id":"a"}]}"#).unwrap();
        z.start_file("animations/a.json", plain).unwrap();
        z.write_all(layer("").as_bytes()).unwrap();
        z.finish().unwrap();
    }
    std::fs::write(&f, r##"<film width="100" height="100"><style>film { background: #fff }</style><scene duration="2s" style="padding: 0px"><lottie src="b.lottie" style="width: 100px; height: 100px"/></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let i = image::open(&o).unwrap().to_rgb8();
    assert_eq!((i.get_pixel(50, 50).0, i.get_pixel(10, 50).0), ([0, 0, 255], [255, 255, 255]));
    std::fs::write(&f, r##"<film width="100" height="100"><style>film { background: #fff }</style><scene duration="2s" style="padding: 0px"><lottie src="a.json" style="width: 100px; height: 100px"/></scene></film>"##).unwrap();
    let pic = r#"{"v":"5.5.0","fr":30,"ip":0,"op":30,"w":100,"h":100,"assets":[{"id":"p","w":4,"h":4,"u":"","p":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVR4nGP4z8AARwzEcQCukw/x0F8jngAAAABJRU5ErkJggg==","e":1}],"layers":[{"ddd":0,"ty":2,"ind":1,"ip":0,"op":30,"st":0,"nm":"pic","refId":"p","ks":{"p":{"a":0,"k":[50,50]},"a":{"a":0,"k":[2,2]},"s":{"a":0,"k":[1000,1000]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}}]}"#;
    std::fs::write(d.join("a.json"), pic).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let i = image::open(&o).unwrap().to_rgb8();
    assert_eq!((i.get_pixel(50, 50).0, i.get_pixel(5, 5).0), ([255, 0, 0], [255, 255, 255]));
    std::fs::write(d.join("a.json"), pic.replace("data:image/png;base64,", "missing.png#")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("not inside the file"));
    let cut = |mode: &str, inv: bool| layer(&format!(r#","masksProperties":[{{"mode":"{mode}","inv":{inv},"o":{{"a":0,"k":100}},"pt":{{"a":0,"k":{{"c":true,"v":[[46,40],[54,40],[54,60],[46,60]],"i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}}}}]"#));
    let seen = |mode: &str, inv: bool| {
        std::fs::write(d.join("a.json"), cut(mode, inv)).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let i = image::open(&o).unwrap().to_rgb8();
        (i.get_pixel(50, 50).0, i.get_pixel(42, 50).0)
    };
    let (blue, white) = ([0, 0, 255], [255, 255, 255]);
    assert_eq!((seen("a", false), seen("s", false), seen("a", true), seen("s", true)), ((blue, white), (white, blue), (white, blue), (blue, white)));
    std::fs::write(d.join("a.json"), cut("f", false)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("mask mode"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_inside_a_lottie_file_are_drawn() {
    let d = temp("lottie-words");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="400" height="200" fps="30" style="background: #fff"><scene duration="2s" style="padding: 0px"><lottie src="t.json" style="width: 400px"/></scene></film>"##).unwrap();
    let file = |side: u8, extra: &str| {
        format!(r#"{{"v":"5.7.0","fr":30,"ip":0,"op":60,"w":400,"h":200,"assets":[],"fonts":{{"list":[{{"fName":"A-Bold","fFamily":"A","fStyle":"Bold"}}]}},"layers":[{{"ind":1,"ty":5,"ks":{{"o":{{"a":0,"k":100}},"r":{{"a":0,"k":0}},"p":{{"a":0,"k":[200,120,0]}},"a":{{"a":0,"k":[0,0,0]}},"s":{{"a":0,"k":[100,100,100]}}}},"t":{{"d":{{"k":[{{"s":{{"s":80,"f":"A-Bold","t":"HHHH","j":{side},"fc":[0,0,1]}},"t":0}}{extra}]}},"p":{{}},"m":{{}},"a":[]}},"ip":0,"op":60,"st":0}}]}}"#)
    };
    let ink = |side: u8| {
        std::fs::write(d.join("t.json"), file(side, "")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "1", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let i = image::open(&o).unwrap().to_rgb8();
        let blue: Vec<(u32, u32)> = i.enumerate_pixels().filter(|(_, _, p)| p.0 == [0, 0, 255]).map(|(x, y, _)| (x, y)).collect();
        assert!(blue.len() > 2000, "{}", blue.len());
        let (x0, x1) = (blue.iter().map(|p| p.0).min().unwrap(), blue.iter().map(|p| p.0).max().unwrap());
        let (y0, y1) = (blue.iter().map(|p| p.1).min().unwrap(), blue.iter().map(|p| p.1).max().unwrap());
        assert!((118..=121).contains(&y1) && (58..=66).contains(&y0), "{y0} {y1}");
        (x0, x1)
    };
    let (left, middle, right) = (ink(0), ink(2), ink(1));
    assert!((200..=208).contains(&left.0) && (192..=200).contains(&right.1), "{left:?} {right:?}");
    assert!((middle.0 as i32 + middle.1 as i32 - 400).abs() <= 4, "{middle:?}");
    std::fs::write(d.join("t.json"), file(0, r#",{"s":{"s":80,"f":"A-Bold","t":"B","j":0,"fc":[0,0,1]},"t":30}"#)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("its text changes while it plays"));
    std::fs::write(d.join("t.json"), file(0, "").replace(r#""a":[]"#, r#""a":[{"s":{},"a":{}}]"#)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("letter by letter"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_inside_a_drawing_are_checked() {
    let d = temp("drawing-words");
    let f = d.join("f.html");
    let film = |inner: &str| format!(r##"<film width="800" height="800" fps="30" style="background: #101030; color: #ffffff"><scene duration="4s" style="padding: 0px"><svg viewBox="0 0 800 800" style="position: absolute; left: 0px; top: 0px; width: 800px; height: 800px"><rect x="40" y="40" width="720" height="720" rx="40" fill="#2a2a66"/><circle cx="{{400 + 200*sin(t)}}" cy="560" r="120" fill="#ffb627"/>{inner}</svg></scene></film>"##);
    let check = |inner: &str| {
        std::fs::write(&f, film(inner)).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let (code, text) = check(r##"<text x="100" y="220" font-size="90" fill="#ffffff">First words</text><text x="100" y="360" font-size="90" fill="#ffffff">Second line</text>"##);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("in the drawing"), "{text}");
    let (_, facts) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert!(facts.contains("\"First words\"  x ") && facts.contains("text 90px"), "{facts}");
    let (code, text) = check(r##"<text x="100" y="220" font-size="90" fill="#ffffff">First words</text><text x="120" y="240" font-size="90" fill="#ffffff">Second line</text>"##);
    assert!(code != 0 && text.contains("\"First words\" and \"Second line\" in the drawing are on top of each other"), "{text}");
    let (code, text) = check(r##"<text x="100" y="220" font-size="90" fill="#ffffff" opacity="{1 - ramp(t, 1, 1.6)}">First words</text><text x="100" y="220" font-size="90" fill="#ffffff" opacity="{ramp(t, 1.6, 2.2)}">Second line</text>"##);
    assert_eq!(code, 0, "{text}");
    let (code, text) = check(r##"<text x="560" y="220" font-size="90" fill="#ffffff">Too far right</text>"##);
    assert!(code != 0 && text.contains("\"Too far right\" in the drawing is cut off by the edge"), "{text}");
    let (code, text) = check(r##"<text x="100" y="220" font-size="18" fill="#ffffff">Small print here</text>"##);
    assert!(code == 0 && text.contains("\"Small print here\" in the drawing is only"), "{text}");
    std::fs::write(&f, r##"<film width="800" height="800" fps="30" style="background: #101030; color: #ffffff"><scene duration="4s"><h1 style="font-size: 60px; animation: float 2s ease-in-out infinite alternate">Hello there</h1></scene></film>"##).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("of the frame has something in it"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_solid_body_turns_and_is_lit() {
    let d = temp("solid");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let film = |shape: &str| format!(r##"<film width="300" height="300" fps="30"><style>film {{ background: #fff; --accent: #ff0000 }}</style><scene duration="6s" style="padding: 0px"><solid shape="{shape}" spin="6s" style="width: 300px; animation: none"/></scene></film>"##);
    for shape in ["box", "ball", "cylinder", "cone", "pyramid", "prism", "gem"] {
        std::fs::write(&f, film(shape)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{shape} {text}");
    }
    std::fs::write(&f, film("box")).unwrap();
    let see = |at: &str| {
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&o).unwrap().to_rgb8()
    };
    let (a, b) = (see("1"), see("1.7"));
    let red = |i: &image::RgbImage| i.pixels().filter(|p| p.0[0] > 90 && p.0[1] < 60).count();
    let tones = |i: &image::RgbImage| i.pixels().filter(|p| p.0[1] < 60).map(|p| p.0[0] / 24).collect::<std::collections::HashSet<_>>().len();
    assert!(red(&a) > 15000 && tones(&a) >= 3, "{} {}", red(&a), tones(&a));
    assert!(a.pixels().zip(b.pixels()).filter(|(x, y)| x != y).count() > 3000);
    assert_eq!(a.get_pixel(4, 4).0, [255, 255, 255]);
    std::fs::write(&f, film("donut")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("is not known"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_becomes_a_page_with_a_player() {
    let d = temp("embed");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><style>film { background: #fff }</style><scene duration="1s"><h1 style="animation: pop 0.5s">Hello</h1></scene></film>"##).unwrap();
    let to = d.join("web");
    let (code, text) = run(&["embed", f.to_str().unwrap(), "-o", to.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let page = std::fs::read_to_string(to.join("index.html")).unwrap();
    assert!(page.contains(r#"src="film.mp4""#) && page.contains("aspect-ratio: 320 / 180") && !page.contains("__"), "{page}");
    assert!(std::fs::metadata(to.join("film.mp4")).unwrap().len() > 1000 && std::fs::metadata(to.join("poster.jpg")).unwrap().len() > 500);
    assert!(text.contains("<iframe src=\"web/index.html\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn told_place() -> Vec<u8> {
    let rational = |v: [u32; 3]| v.iter().flat_map(|x| [x.to_le_bytes(), 1u32.to_le_bytes()].concat()).collect::<Vec<u8>>();
    let entry = |tag: u16, kind: u16, n: u32, v: [u8; 4]| [&tag.to_le_bytes()[..], &kind.to_le_bytes(), &n.to_le_bytes(), &v].concat();
    [
        &b"II*\0\x08\0\0\0\x03\0"[..],
        &entry(0x0110, 2, 12, 50u32.to_le_bytes()),
        &entry(0x0112, 3, 1, [6, 0, 0, 0]),
        &entry(0x8825, 4, 1, 62u32.to_le_bytes()),
        &[0; 4],
        b"SECRETPHONE\0",
        b"\x02\0",
        &entry(1, 2, 2, *b"N\0\0\0"),
        &entry(2, 5, 3, 92u32.to_le_bytes()),
        &[0; 4],
        &rational([12, 34, 56]),
    ]
    .concat()
}

fn chunk(kind: &[u8; 4], said: &[u8]) -> Vec<u8> {
    let body = [&kind[..], said].concat();
    let sum = !body.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
    [&(said.len() as u32).to_be_bytes()[..], &body, &sum.to_be_bytes()].concat()
}

fn marked(d: &std::path::Path) {
    let img = image::RgbImage::from_fn(32, 16, |x, y| image::Rgb([if x < 16 { 250 } else { 10 }, y as u8 * 15, 40]));
    let (place, xmp) = (told_place(), &b"<x:xmpmeta>SECRETXMP</x:xmpmeta>"[..]);
    let made = |kind| {
        let mut b = std::io::Cursor::new(vec![]);
        img.write_to(&mut b, kind).unwrap();
        b.into_inner()
    };
    let part = |kind: u8, said: &[u8]| [&[0xff, kind][..], &(said.len() as u16 + 2).to_be_bytes(), said].concat();
    let j = made(image::ImageFormat::Jpeg);
    let told = [part(0xe1, &[b"Exif\0\0", &place[..]].concat()), part(0xe1, &[b"http://ns.adobe.com/xap/1.0/\0", xmp].concat()), part(0xe2, b"ICC_PROFILE\0\x01\x01COLOURPROFILE"), part(0xed, b"Photoshop 3.0\0SECRETIPTC"), part(0xfe, b"SECRETCOMMENT")].concat();
    std::fs::write(d.join("a.jpg"), [&j[..2], &told, &j[2..], b"SECRETTRAIL"].concat()).unwrap();
    let p = made(image::ImageFormat::Png);
    std::fs::write(d.join("a.png"), [&p[..33], &chunk(b"eXIf", &place), &chunk(b"tEXt", b"Author\0SECRETOWNER"), &p[33..], b"SECRETTRAIL"].concat()).unwrap();
    let w = made(image::ImageFormat::WebP);
    let riff = |kind: &[u8; 4], said: &[u8]| [&kind[..], &(said.len() as u32).to_le_bytes(), said, &[0][..said.len() % 2]].concat();
    let at = w.windows(4).position(|x| x == b"VP8L").unwrap();
    let body = [&b"WEBP"[..], &riff(b"VP8X", &[0x0c, 0, 0, 0, 31, 0, 0, 15, 0, 0]), &w[at..], &riff(b"EXIF", &place), &riff(b"XMP ", xmp)].concat();
    std::fs::write(d.join("a.webp"), [&b"RIFF"[..], &(body.len() as u32).to_le_bytes(), &body].concat()).unwrap();
}

fn tells(b: &[u8]) -> bool {
    b.windows(6).any(|w| w == b"SECRET") || b.windows(8).any(|w| w == b"+12.3456")
}

#[test]
fn a_live_player_carries_no_place_device_or_owner() {
    let d = temp("bare-live");
    marked(&d);
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><scene duration="1s"><div style="display: flex"><img src="a.jpg" style="width: 60px"/><img src="a.png" style="width: 60px"/><img src="a.webp" style="width: 60px"/></div></scene></film>"##).unwrap();
    let to = d.join("web");
    let (code, text) = run(&["embed", f.to_str().unwrap(), "--live", "-o", to.to_str().unwrap()]);
    if text.contains("postyframes.wasm was not found") {
        let _ = std::fs::remove_dir_all(d);
        return;
    }
    assert!(code == 0 && text.contains("Left out of the copies: the notes inside 3 files (a.jpg, a.png, a.webp)"), "{text}");
    for n in ["a.jpg", "a.png", "a.webp"] {
        let (own, copy) = (std::fs::read(d.join(n)).unwrap(), std::fs::read(to.join(n)).unwrap());
        assert!(tells(&own) && !tells(&copy), "{n}");
        assert_eq!(image::load_from_memory(&own).unwrap(), image::load_from_memory(&copy).unwrap(), "{n}");
        use image::ImageDecoder;
        let turn = |b: &[u8]| image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().unwrap().into_decoder().unwrap().orientation().unwrap();
        assert!(turn(&own) == image::metadata::Orientation::Rotate90 && turn(&copy) == turn(&own), "{n}");
    }
    assert!(std::fs::read(to.join("a.jpg")).unwrap().windows(13).any(|w| w == b"COLOURPROFILE"));
    for n in ["index.html", "film.html", "poster.jpg"] {
        assert!(!tells(&std::fs::read(to.join(n)).unwrap()), "{n}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_pack_carries_no_place_device_or_owner_and_draws_the_same() {
    let d = temp("bare-pack");
    marked(&d);
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    let make = |args: &[&str], to: &str| {
        let o = Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(d.join(to)).output().unwrap();
        assert!(o.status.success(), "{to}: {}", String::from_utf8_lossy(&o.stderr));
    };
    std::fs::write(d.join("way.srt"), "1\n00:00:00,000 --> 00:00:00,900\nSECRETWAY +12.3456\n\n").unwrap();
    let way = s("way.srt");
    let place = ["-metadata", "location=+12.3456+065.4321/", "-metadata", "model=SECRETPHONE", "-metadata", "artist=SECRETOWNER"];
    let (see, hear) = (["-f", "lavfi", "-i", "testsrc=s=64x36:r=30:d=1"], ["-f", "lavfi", "-i", "sine=d=1"]);
    make(&[&see[..], &hear, &["-i", &way, "-pix_fmt", "yuv420p", "-c:s", "mov_text", "-movflags", "+faststart+use_metadata_tags"], &place].concat(), "a.mp4");
    make(&[&see[..], &["-pix_fmt", "yuv420p"], &place].concat(), "a.mov");
    make(&[&see[..], &["-c:v", "libvpx-vp9"], &place].concat(), "a.webm");
    make(&[&hear[..], &place].concat(), "a.m4a");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><scene duration="1s"><audio src="a.m4a"/><div style="display: flex"><img src="a.jpg" style="width: 40px"/><img src="a.png" style="width: 40px"/><img src="a.webp" style="width: 40px"/><video src="a.mp4" volume="0" style="width: 60px"/><video src="a.mov" volume="0" style="width: 60px"/><video src="a.webm" volume="0" style="width: 60px"/></div></scene></film>"##).unwrap();
    let all = ["a.jpg", "a.png", "a.webp", "a.mp4", "a.mov", "a.webm"];
    let before: Vec<Vec<u8>> = all.iter().map(|n| std::fs::read(d.join(n)).unwrap()).collect();
    assert!(before.iter().all(|b| tells(b)), "{:?}", before.iter().map(|b| tells(b)).collect::<Vec<_>>());
    let (code, text) = run(&["pack", &s("f.html"), "-o", &s("f.pack")]);
    assert!(code == 0 && text.contains("Left out of the copies: the notes inside 6 files"), "{text}");
    let mut z = zip::ZipArchive::new(std::fs::File::open(d.join("f.pack")).unwrap()).unwrap();
    std::fs::create_dir_all(d.join("out")).unwrap();
    for i in 0..z.len() {
        let mut b = vec![];
        let mut e = z.by_index(i).unwrap();
        std::io::Read::read_to_end(&mut e, &mut b).unwrap();
        assert!(!tells(&b), "{}", e.name());
        std::fs::write(d.join("out").join(e.name()), b).unwrap();
    }
    let sum = |f: PathBuf| {
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&f).args(["-map", "0:v?", "-map", "0:a?", "-f", "md5", "-"]).output().unwrap();
        assert!(o.status.success() && o.stderr.is_empty(), "{f:?}: {}", String::from_utf8_lossy(&o.stderr));
        o.stdout
    };
    for (n, b) in all.iter().zip(&before) {
        let own = std::fs::read(d.join(n)).unwrap();
        assert!(own == *b, "{n} was changed");
        if n.ends_with("g") || n.ends_with("webp") {
            assert_eq!(image::load_from_memory(b).unwrap(), image::open(d.join("out").join(n)).unwrap(), "{n}");
        } else {
            assert_eq!(sum(d.join(n)), sum(d.join("out").join(n)), "{n}");
        }
    }
    let (code, text) = run(&["part", &s("f.pack"), "--part", "1/1", "-o", &s("a.part")]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = run(&["join", &s("f.pack"), &s("a.part"), "-o", &s("far.mp4")]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = run(&["render", &s("f.html"), "-o", &s("near.mp4")]);
    assert_eq!(code, 0, "{text}");
    let frames = |n: &str| Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(d.join(n)).args(["-map", "0:v", "-f", "md5", "-"]).output().unwrap().stdout;
    assert_eq!(frames("far.mp4"), frames("near.mp4"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_file_that_cannot_be_cleaned_is_named_and_not_passed_on() {
    let d = temp("bare-broken");
    let s = |n: &str| d.join(n).to_str().unwrap().to_string();
    std::fs::write(d.join("f.html"), r##"<film width="320" height="180" fps="10"><scene duration="1s"><video src="a.gif" style="width: 60px"/><h1>Hello</h1></scene></film>"##).unwrap();
    let o = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=32x32:r=10:d=1"]).arg(d.join("a.gif")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let (code, text) = run(&["pack", &s("f.html"), "-o", &s("f.pack")]);
    assert!(code == 0 && text.contains("warning: \"a.gif\" goes along as it is"), "{text}");
    marked(&d);
    let b = std::fs::read(d.join("a.jpg")).unwrap();
    std::fs::write(d.join("a.jpg"), &b[..b.len() - 13]).unwrap();
    std::fs::write(d.join("f.html"), r##"<film width="320" height="180" fps="10"><scene duration="1s"><img src="a.jpg" style="width: 60px"/></scene></film>"##).unwrap();
    let (code, text) = run(&["pack", &s("f.html"), "-o", &s("f.pack")]);
    assert!(code == 0 && text.contains("the notes inside 1 file (a.jpg)"), "{text}");
    std::fs::remove_file(d.join("f.pack")).unwrap();
    let o = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=32x32:r=10:d=1", "-pix_fmt", "yuv420p"]).arg(d.join("a.mp4")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let b = std::fs::read(d.join("a.mp4")).unwrap();
    std::fs::write(d.join("a.mp4"), [&b[..], b"\0\0\x10\0moofSECRET"].concat()).unwrap();
    std::fs::write(d.join("f.html"), r##"<film width="320" height="180" fps="10"><scene duration="1s"><video src="a.mp4" style="width: 60px"/></scene></film>"##).unwrap();
    let (code, text) = run(&["pack", &s("f.html"), "-o", &s("f.pack")]);
    assert!(code != 0 && text.contains("\"a.mp4\" may tell where and with what it was made") && !d.join("f.pack").exists(), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_becomes_a_page_the_browser_draws() {
    let d = temp("live");
    let f = d.join("f.html");
    std::fs::create_dir_all(d.join("art")).unwrap();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 60, 30, 255])).save(d.join("art/p.png")).unwrap();
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><style>film { background: #fff }</style><scene duration="1s"><img src="art/p.png" style="width: 60px"/><h1 sound="pop" style="animation: pop 0.5s">{{name|Hello}}</h1></scene></film>"##).unwrap();
    let to = d.join("web");
    let (code, text) = run(&["embed", f.to_str().unwrap(), "--live", "--set", "name=Ada", "-o", to.to_str().unwrap()]);
    let engine = std::path::Path::new(env!("CARGO_BIN_EXE_postyframes")).parent().unwrap().join("../wasm32-unknown-unknown/release/postyframes_web.wasm");
    if !engine.is_file() {
        assert!(code != 0 && text.contains("postyframes.wasm was not found"), "{text}");
        let _ = std::fs::remove_dir_all(d);
        return;
    }
    assert_eq!(code, 0, "{text}");
    let page = std::fs::read_to_string(to.join("index.html")).unwrap();
    assert!(page.contains(r#"files: ["art/p.png"]"#) && page.contains("fps: 30, dur: 1") && page.contains("facts: false, sound: true") && !page.contains("__") && !page.contains("<video"), "{page}");
    assert!(std::fs::metadata(to.join("sound.m4a")).unwrap().len() > 500);
    assert!(std::fs::read_to_string(to.join("film.html")).unwrap().contains(">Ada<"));
    assert!(to.join("art/p.png").is_file() && std::fs::read(to.join("postyframes.wasm")).unwrap().starts_with(b"\0asm") && std::fs::metadata(to.join("poster.jpg")).unwrap().len() > 500);
    assert!(text.contains("<iframe src=\"web/index.html\"") && !to.join("film.mp4").exists(), "{text}");
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><style>film { background: transparent }</style><scene duration="1s"><h1>Hello</h1></scene></film>"##).unwrap();
    assert!(run(&["embed", f.to_str().unwrap(), "--live", "-o", to.to_str().unwrap()]).1.contains("Leave --live away"));
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><scene duration="1s"><script>emit(`<h1>${[1, 2, 3].map(n => n * 2).join("-")}</h1>`); function dot(t) { return `<circle cx="${10 + t * 100}" cy="20" r="5"/>`; }</script><svg viewBox="0 0 320 180" style="width: 320px"><draw js="dot"/></svg></scene></film>"##).unwrap();
    let (code, text) = run(&["embed", f.to_str().unwrap(), "--live", "-o", to.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let shipped = std::fs::read_to_string(to.join("film.html")).unwrap();
    assert!(shipped.contains("<h1>2-4-6</h1>") && shipped.contains("data-draw=\"dot\"") && !shipped.contains("<script"), "{shipped}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_movement_is_one_word() {
    let d = temp("moves");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let film = |body: &str| format!(r##"<film width="400" height="400"><style>film {{ background: #fff }}</style><scene duration="4s" style="padding: 0px">{body}</scene></film>"##);
    let red = |i: &image::RgbImage, x0: u32, y0: u32, x1: u32, y1: u32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|(x, y)| { let p = i.get_pixel(*x, *y).0; p[0] > 180 && p[1] < 90 }).count();
    let see = |body: &str, at: &str| {
        std::fs::write(&f, film(body)).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&o).unwrap().to_rgb8()
    };
    let wheel = r##"<svg viewBox="0 0 400 400" style="width: 400px"><g motion="roll 240px 40px" at="1s"><circle cx="60" cy="200" r="20" fill="#e02020"/></g></svg>"##;
    assert!(red(&see(wheel, "0.5"), 30, 170, 90, 230) > 900 && red(&see(wheel, "3"), 270, 170, 330, 230) > 900 && red(&see(wheel, "3"), 30, 170, 90, 230) == 0);
    let lid = r##"<svg viewBox="0 0 400 400" style="width: 400px"><rect motion="hinge left 90" at="1s" x="100" y="290" width="200" height="20" fill="#e02020"/></svg>"##;
    assert!(red(&see(lid, "0.5"), 250, 285, 300, 315) > 900 && red(&see(lid, "3.5"), 250, 285, 300, 315) == 0 && red(&see(lid, "3.5"), 75, 120, 125, 250) > 1500);
    let pile = r##"<div motion="gather" at="1s" style="position: absolute; left: 100px; top: 150px; display: flex; gap: 20px"><div style="width: 90px; height: 90px; background: #e02020"></div><div style="width: 90px; height: 90px; background: #e02020"></div></div>"##;
    assert!(red(&see(pile, "0.5"), 0, 0, 400, 400) == 0 && red(&see(pile, "3.5"), 100, 150, 300, 240) > 15000);
    let price = r##"<h1 motion="crumble" at="1s" style="position: absolute; left: 60px; top: 100px; font-size: 120px; color: #e02020">$18</h1>"##;
    assert!(red(&see(price, "0.5"), 0, 0, 400, 400) > 4000 && red(&see(price, "3.5"), 0, 0, 400, 400) == 0);
    let drop = r##"<div motion="fall" style="position: absolute; left: 100px; top: 250px; width: 200px; height: 100px; background: #e02020"></div>"##;
    assert!(red(&see(drop, "0"), 0, 0, 400, 400) == 0 && red(&see(drop, "2"), 100, 250, 300, 350) > 19000);
    std::fs::write(&f, film(r##"<div motion="explode">x</div>"##)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("is not known. Use crumble"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn movement_is_told_in_words() {
    let d = temp("tell");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="400" height="400"><style>film { background: #fff }</style><scene duration="5s" style="padding: 0px"><h1 style="position: absolute; left: 40px; top: 40px; animation: fade 0.5s 1s both">Hello</h1><div motion="fall" style="position: absolute; left: 100px; top: 250px; width: 200px; height: 100px; background: #e02020"></div><svg viewBox="0 0 400 400" style="position: absolute; left: 0px; top: 0px; width: 400px"><g id="wheel" motion="roll 240px 40px" at="1.5s"><circle cx="60" cy="200" r="20" fill="#2020e0"/></g></svg></scene></film>"##).unwrap();
    let (code, text) = run(&["motion", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("h1 \"Hello\"  enters: only fades in"), "{text}");
    assert!(text.contains("div  enters: moves") && text.contains("px down"), "{text}");
    assert!(text.contains("svg › #wheel  moves 240 px right, turns"), "{text}");
    assert!(text.contains("Nothing moves: 2.7–5.0 s") && text.contains("1 only fade in"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sub_and_sup_are_small_and_leave_the_line_without_making_it_taller() {
    let d = temp("small-letters");
    let f = d.join("f.html");
    let film = |low: &str, high: &str| std::fs::write(&f, format!("<film width=\"1000\" height=\"1000\" fps=\"30\"><style>film {{ background: #fff; color: #fff }} i {{ font-style: normal; color: #000 }}</style><scene duration=\"1s\" style=\"padding: 0px; gap: 0px; justify-content: flex-start; font-size: 200px\"><p>H{low}</p><p>H{high}</p><p><i>H</i></p></scene></film>")).unwrap();
    let look = || -> Vec<(u32, u32)> {
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let p = image::open(&png).unwrap().to_rgb8();
        let dark: Vec<u32> = (0..p.height()).filter(|y| (0..p.width()).any(|x| p.get_pixel(x, *y).0[0] < 100)).collect();
        dark.chunk_by(|a, b| b - a == 1).map(|c| (c[0], c[c.len() - 1])).collect()
    };
    film("<i>H</i>", "<i>H</i>");
    let plain = look();
    film("<sub><i>H</i></sub>", "<sup><i>H</i></sup>");
    let small = look();
    assert_eq!((plain.len(), small.len()), (3, 3), "{plain:?} {small:?}");
    let tall = |r: (u32, u32)| (r.1 - r.0 + 1) as f64;
    for i in 0..2 {
        assert!((tall(small[i]) / tall(plain[i]) - 0.65).abs() < 0.03, "{plain:?} {small:?}");
    }
    assert!(small[0].1 > plain[0].1 + 20 && small[0].0 > plain[0].0 + 50, "{plain:?} {small:?}");
    assert!(small[1].0 + 10 < plain[1].0 && small[1].1 + 50 < plain[1].1, "{plain:?} {small:?}");
    assert_eq!(small[2], plain[2]);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_film_is_checked_against_its_brief() {
    let d = temp("brief");
    let (f, b) = (d.join("film2.html"), d.join("brief.md"));
    std::fs::write(&b, "# Brief\n\n## 1. Other\n\n- **On-screen words, in order:** \"Nope\"\n\n## 2. Beans\n\n- **Shape:** square. **Length:** about 5 seconds.\n- **On-screen words, in order:** \"Fresh roast\" / \"$12\" / \"Today\"\n- **Colours:** #E02020 (red), #123456 (ink).\n- **What is seen and moves:** A box drops in from above. The price \"$12\" spins in. A coin rolls away.\n").unwrap();
    std::fs::write(&f, r##"<film width="400" height="400"><style>film { background: #fff }</style><scene duration="5s" style="padding: 0px"><h1 style="position: absolute; left: 40px; top: 40px; font-size: 40px">Fresh roast</h1><h2 style="position: absolute; left: 40px; top: 120px; font-size: 40px; animation: fade 0.4s 2s both">$12</h2><div id="box" motion="fall" style="position: absolute; left: 100px; top: 250px; width: 200px; height: 100px; background: #e02020"></div></scene></film>"##).unwrap();
    let (code, text) = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]);
    assert!(code != 0, "{text}");
    assert!(text.starts_with("2. Beans") && text.contains("ok     \"Fresh roast\" from 0.0 s") && text.contains("ok     \"$12\" from 2."), "{text}");
    assert!(text.contains("error  \"Today\" is never on screen") && text.contains("colour #123456 is not used") && !text.contains("#E02020"), "{text}");
    assert!(text.contains("ok     falls or drops") && text.contains("warning  spins") && text.contains("look   rolls") && text.contains("nothing in the film is called coin"), "{text}");
    assert!(text.contains("2 of 3 words found, 1 movement of the brief not found, 1 movement not counted"), "{text}");
    std::fs::write(&f, r##"<film width="400" height="200"><scene duration="9s"><h1>Fresh roast $12 Today</h1></scene></film>"##).unwrap();
    let (_, text) = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]);
    assert!(text.contains("asks for a square film") && text.contains("asks for about 5 s"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_in_a_drawing_are_checked_like_other_words() {
    let d = temp("drawn-words");
    let f = d.join("f.html");
    let film = |body: &str, camera: &str| format!(r##"<film width="1080" height="1080"><style>film {{ background: #fff4e0 }}</style><scene duration="4s" {camera} style="padding: 0px"><div style="position: absolute; left: 300px; top: 300px; width: 300px; height: 300px; background: #20307a; animation: spin 4s linear"></div><svg viewBox="0 0 1080 1080" style="position: absolute; left: 0px; top: 0px; width: 1080px; height: 1080px">{body}</svg></scene></film>"##);
    let check = |body: &str, camera: &str| {
        std::fs::write(&f, film(body, camera)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = check(r##"<text x="-60" y="700" font-size="80" font-weight="800" fill="#20307a">Cheese</text>"##, r#"camera="1.03""#);
    assert!(text.contains("error   off-screen") && text.contains("\"Cheese\" in the drawing is cut off"), "{text}");
    let text = check(r##"<text x="12" y="700" font-size="80" font-weight="800" fill="#20307a">Bun</text>"##, "");
    assert!(text.contains("warning edge") && text.contains("\"Bun\" in the drawing is") && text.contains("too close to the edge"), "{text}");
    let text = check(r##"<text x="100" y="800" font-size="220" font-weight="800" fill="#20307a">12400</text><text x="100" y="868" font-size="90" font-weight="800" fill="#20307a">walks</text>"##, "");
    assert!(text.contains("warning crowded") && text.contains("almost touch"), "{text}");
    let text = check(r##"<text x="100" y="900" font-size="90" font-weight="800" fill="#ffb09a">happy dogs</text>"##, "");
    assert!(text.contains("contrast") && text.contains("\"happy dogs\" in the drawing is hard to read"), "{text}");
    let text = check(r##"<text x="100" y="800" font-size="220" font-weight="800" fill="#20307a">12400</text><text x="100" y="930" font-size="90" font-weight="800" fill="#20307a">walks</text>"##, "");
    assert!(!text.contains("crowded") && !text.contains("contrast") && !text.contains("edge") && !text.contains("off-screen"), "{text}");
    let wide = r##"<film width="1920" height="1080"><scene duration="4s" style="padding: 0px"><div style="position: absolute; left: 300px; top: 300px; width: 300px; height: 300px; background: #20307a; animation: spin 4s linear"></div><h1 style="position: absolute; left: 400px; top: 985px; font-size: 90px; line-height: 1">Hollowmint Tea Co</h1></scene></film>"##;
    std::fs::write(&f, wide.replace("left: 400px; top: 985px", "left: 2200px; top: 400px")).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("off-screen"), "{text}");
    std::fs::write(&f, wide).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("edge [scene1") && text.contains("too close to the edge of the film"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_first_film_is_written_from_the_brief() {
    let d = temp("start");
    let (b, f) = (d.join("brief.md"), d.join("film2.html"));
    std::fs::write(&b, "# Two films\n\n## 1. Alder (sale)\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Half off\" / \"Alder\"\n\n## 2. Bunbox (kit)\n- **Shape:** Wide (1920x1080). **Length:** 12 seconds.\n- **On-screen words, in order:** \"In the box\" / \"Bun\" / \"Dinner, built.\" / \"Bunbox\"\n- **Colours:** #FFD23F (mustard), #D1342F (red), #3B2A20 (brown).\n- **What is seen and moves:** A lid pops open.\n").unwrap();
    let (code, text) = run(&["start", b.to_str().unwrap(), "-o", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("1920×1080, 12 s, ground #ffd23f, words #3b2a20") && text.contains("the close: \"Bunbox\"") && text.contains("What is missing is the picture"), "{text}");
    let film = std::fs::read_to_string(&f).unwrap();
    assert!(film.contains("<ending name=\"Bunbox\" font=\"film\" style=\"font-size: 216px\">") && film.contains(">Dinner, built.</h1>") && !film.contains("Half off"), "{film}");
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("#stage does not change") && !text.contains("brief ["), "{text}");
    let (code, text) = run(&["start", b.to_str().unwrap(), "-o", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("is already there"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_palette_says_which_colour_carries_words() {
    let (code, text) = run(&["palette", "#ff6a13", "#2b2b2b", "#fff3d6"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("on #ff6a13: #16161a 6.3 any words; #2b2b2b 4.9 any words; #ffffff 2.9 shapes only, never words"), "{text}");
    assert!(text.contains("on #2b2b2b: #ffffff 14.2 any words"), "{text}");
    let (code, text) = run(&["palette", "orange", "#2b2b2b"]);
    assert!(code != 0 && text.contains("orange is not a colour"), "{text}");
}

#[test]
fn the_format_is_told_as_json() {
    let (code, text) = run(&["schema"]);
    assert_eq!(code, 0, "{text}");
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v["film"]["feel"].as_array().unwrap().iter().any(|f| f == "calm"));
    assert!(v["animations"].as_array().unwrap().iter().any(|f| f == "rise") && v["parts"].as_array().unwrap().iter().any(|f| f == "ending"));
    assert!(v["scene"]["changes"].as_array().unwrap().iter().any(|f| f == "dissolve") && text.len() < 3400, "{}", text.len());
    let world = run(&["schema", "3d"]).1;
    assert!(["wedge", "pyramid", "round", "tube", "arc", "<text", "<let", "shot", "<mood", "fov", "spot", "shadows", "golden", "aa"].iter().all(|w| world.contains(w)), "{world}");
}

#[test]
fn a_clip_shape_follows_a_formula() {
    let d = temp("moving-clip");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="400" height="400"><style>film { background: #102040 }</style><scene duration="2s"><svg viewBox="0 0 400 400" style="position: absolute; left: 0px; top: 0px; width: 400px; height: 400px"><clipPath id="c"><rect x="0" y="0" width="{200 * t}" height="400"/></clipPath><rect clip-path="url(#c)" x="0" y="100" width="400" height="200" fill="#f2a541"/></svg></scene></film>"##).unwrap();
    let early = run(&["glance", f.to_str().unwrap(), "--at", "0.5"]).1;
    let late = run(&["glance", f.to_str().unwrap(), "--at", "1.9"]).1;
    assert!(early.contains("17% of the frame") && early.contains("######................"), "{early}");
    assert!(late.contains("61% of the frame") && late.contains("#####################."), "{late}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_feel_sets_how_the_film_moves() {
    let d = temp("feel");
    let f = d.join("f.html");
    let film = |feel: &str| format!(r##"<film width="400" height="400"{feel}><scene duration="2s"><div style="position: absolute; left: 100px; top: 100px; width: 200px; height: 200px; background: #f2a541; animation: pop 1s spring"></div></scene></film>"##);
    std::fs::write(&f, film("")).unwrap();
    assert!(run(&["facts", f.to_str().unwrap(), "--at", "0.3"]).1.contains("203×203"));
    std::fs::write(&f, film(r#" feel="calm""#)).unwrap();
    let text = run(&["facts", f.to_str().unwrap(), "--at", "0.3"]).1;
    assert!(text.contains("196×196"), "{text}");
    std::fs::write(&f, film(r#" feel="wild""#)).unwrap();
    let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "0.3"]);
    assert!(code != 0 && text.contains("is not a feel") && text.contains("calm, premium, snappy, playful, urgent"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_are_checked_for_reading_time() {
    let d = temp("read");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="400" height="800"><style>film { background: #102040; color: #ffffff }</style><scene id="one" duration="1.2s"><h1 style="position: absolute; left: 40px; top: 60px; font-size: 60px">Hello there</h1></scene><scene id="two" duration="0.4s"><h1 style="position: absolute; left: 20px; top: 300px; font-size: 40px">Five words are too many</h1><p style="position: absolute; left: 20px; top: 600px; font-size: 8px">tiny</p></scene></film>"##).unwrap();
    let (code, text) = run(&["read", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("ok       \"Hello there\" from 0.0 s") && text.contains("60 px"), "{text}");
    assert!(text.contains("warning  \"Five words are too many\"") && text.contains("needs 1.6 s to be read"), "{text}");
    assert!(text.contains("8 px is too small on a phone, use 14 px or more") && !text.contains("Every line can be read"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_brand_file_sets_a_film() {
    let d = temp("brand");
    let f = d.join("f.html");
    std::fs::write(d.join("harbor.brand"), "name: Harbor\nline: Update today.\nground: #102040\nink: #ffffff\naccent: #ffd65a\nfeel: calm\nnote: never put words on the accent\n").unwrap();
    std::fs::write(&f, r##"<film width="400" height="400" brand="harbor.brand"><scene id="one" duration="2s"><ending></ending></scene></film>"##).unwrap();
    let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "1.5"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("Harbor") && text.contains("Update today."), "{text}");
    let (_, text) = run(&["glance", f.to_str().unwrap(), "--at", "1.5"]);
    assert!(text.contains("Harbor"), "{text}");
    let (code, text) = run(&["brand", d.join("harbor.brand").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("accent: #ffd65a") && text.contains("remember: never put words on the accent") && text.contains("<film brand=\"harbor.brand\">"), "{text}");
    std::fs::write(d.join("bad.brand"), "colour: red\n").unwrap();
    let (code, text) = run(&["brand", d.join("bad.brand").to_str().unwrap()]);
    assert!(code != 0 && text.contains("Not: colour"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn scenes_from_other_files_join_one_film() {
    let d = temp("join-files");
    std::fs::write(d.join("a.html"), r##"<style>.big { font-size: 60px }</style><scene id="one" duration="1s"><h1 class="big">First</h1></scene>"##).unwrap();
    std::fs::write(d.join("b.html"), r##"<scene id="two" duration="1.5s"><h1 style="font-size: 60px">Second</h1></scene>"##).unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="400" height="400"><style>film { background: #102040; color: #ffffff }</style><scene src="a.html"/><scene src="b.html"></scene></film>"##).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("film length 2.50 s"), "{code} {text}");
    assert!(run(&["facts", f.to_str().unwrap(), "--at", "0.5"]).1.contains("First"));
    assert!(run(&["facts", f.to_str().unwrap(), "--at", "1.8"]).1.contains("Second"));
    std::fs::write(&f, r##"<film width="400" height="400"><scene src="missing.html"/></film>"##).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("missing.html"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_can_place_its_own_sounds() {
    let d = temp("auto-sound");
    let f = d.join("f.html");
    let film = |sound: &str| format!(r##"<film width="400" height="400"{sound}><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="2s"><h1 style="font-size: 60px; animation: slam 0.4s both">Now</h1><p style="font-size: 30px; animation: pop 0.4s 1s both">here</p></scene></film>"##);
    std::fs::write(&f, film(" sound=\"auto\"")).unwrap();
    let out = d.join("f.mp4");
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let probe = |p: &std::path::Path| String::from_utf8(std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0"]).arg(p).output().unwrap().stdout).unwrap();
    assert!(probe(&out).contains("audio"), "{}", probe(&out));
    std::fs::write(&f, film("")).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(!probe(&out).contains("audio"), "{}", probe(&out));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_curve_can_change_its_thickness() {
    let d = temp("thick");
    let f = d.join("f.html");
    let film = |thick: &str| format!(r##"<film width="400" height="400"><style>film {{ background: #ffffff }}</style><scene id="one" duration="1s" style="padding: 0px"><svg viewBox="0 0 400 400" style="position: absolute; left: 0px; top: 0px; width: 400px; height: 400px"><curve u="0 1" x="50 + 300*u" y="200" {thick} fill="#000000"/></svg></scene></film>"##);
    std::fs::write(&f, film(r#"thick="{120*sin(3.1416*u)}""#)).unwrap();
    let wide = run(&["glance", f.to_str().unwrap(), "--at", "0.5"]).1;
    std::fs::write(&f, film(r#"thick="8""#)).unwrap();
    let thin = run(&["glance", f.to_str().unwrap(), "--at", "0.5"]).1;
    let used = |t: &str| t.split("% of the frame").next().and_then(|a| a.split_whitespace().last().map(String::from)).and_then(|n| n.parse::<f64>().ok()).unwrap_or(-1.0);
    assert!(used(&wide) > used(&thin) + 5.0 && used(&thin) > 0.0, "{wide}\n{thin}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn small_closing_words_are_named() {
    let d = temp("closing");
    let f = d.join("f.html");
    let film = |size: u32| format!(r##"<film width="400" height="400"><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="2.5s"><h1 style="position: absolute; left: 40px; top: 60px; font-size: 90px">Hello</h1></scene><scene id="end" duration="2.5s"><h1 style="position: absolute; left: 40px; top: 60px; font-size: {size}px">Harbor</h1></scene></film>"##);
    std::fs::write(&f, film(40)).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("small-close") && text.contains("\"Harbor\" are 40 px"), "{text}");
    assert!(!text.contains("small-open"), "{text}");
    std::fs::write(&f, film(40).replace("font-size: 90px", "font-size: 30px")).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("small-open") && text.contains("\"Hello\" are 30 px"), "{text}");
    std::fs::write(&f, film(90)).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("small-close"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_moment_is_told_as_a_text_map() {
    let d = temp("glance");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="400" height="800"><style>film { background: #102040; color: #ffffff }</style><scene id="one" duration="3s"><h1 style="position: absolute; left: 150px; top: 60px; font-size: 80px; line-height: 1">Hello</h1><div style="position: absolute; left: 0px; top: 500px; width: 200px; height: 300px; background: #f2a541"></div></scene></film>"##).unwrap();
    let (code, text) = run(&["glance", f.to_str().unwrap(), "--at", "1"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("1.0 s") && text.contains("A h1 \"Hello\" 80px") && !text.contains("at the edge") && text.contains("29% of the frame"), "{text}");
    let rows: Vec<&str> = text.lines().filter(|l| l.len() == 14 && l.chars().all(|c| ".:#A".contains(c))).collect();
    assert!(rows.len() >= 10 && rows[1].contains('A') && rows.last().unwrap().starts_with("#######.") && rows.last().unwrap().ends_with("......"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_empty_frame_at_a_scene_change_is_found() {
    let d = temp("blank");
    let f = d.join("f.html");
    let film = |at: &str| format!(r##"<film width="400" height="400"><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="2s"><div style="position: absolute; left: 50px; top: 50px; width: 300px; height: 300px; background: #f2a541; animation: spin 2s linear"></div></scene><scene id="two" duration="3s"><div {at} style="position: absolute; left: 50px; top: 50px; width: 300px; height: 300px; background: #19e3c1; animation: pop 0.4s"></div></scene></film>"##);
    std::fs::write(&f, film(r#"at="1s""#)).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("blank [two") && text.contains("completely empty"), "{text}");
    std::fs::write(&f, film("").replace("animation: pop 0.4s", "animation: spin 3s linear")).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("blank ["), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drawing_clips_and_dashes() {
    let d = temp("clip");
    let (f, png) = (d.join("f.html"), d.join("f.png"));
    let film = |clip: &str| format!(r##"<film width="400" height="200"><style>film {{ background: #000000 }}</style><scene duration="2s" style="padding: 0px"><svg viewBox="0 0 400 200" style="position: absolute; left: 0px; top: 0px; width: 400px; height: 200px"><defs><clipPath id="hole"><rect x="20" y="20" width="60" height="160"/></clipPath></defs><g {clip}><rect x="0" y="0" width="200" height="200" fill="#ffffff" transform="skewX(0)"/></g><path d="M220 100H380" stroke="#ffffff" stroke-width="10" stroke-dasharray="20 20"/></svg></scene></film>"##);
    std::fs::write(&f, film(r#"clip-path="url(#hole)""#)).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "1", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let img = image::open(&png).unwrap().to_rgb8();
    let lit = |x: u32, y: u32| img.get_pixel(x, y).0[0] > 200;
    assert!(lit(50, 100) && !lit(150, 100) && !lit(10, 100), "the clip keeps only its own area");
    assert!(lit(230, 100) && !lit(250, 100) && lit(270, 100), "the line is dashed");
    std::fs::write(&f, r##"<film width="400" height="200"><style>film { background: #000000 }</style><scene duration="2s" style="padding: 0px"><div style="position: absolute; left: 40px; top: 40px; width: 320px; height: 120px; border: 10px dashed #ffffff"></div></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "1", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let img = image::open(&png).unwrap().to_rgb8();
    let row: Vec<bool> = (60..340).map(|x| img.get_pixel(x, 45).0[0] > 200).collect();
    assert!(row.iter().any(|x| *x) && row.iter().any(|x| !*x) && row.windows(2).filter(|w| w[0] != w[1]).count() >= 6, "the border is dashed");
    std::fs::write(&f, r##"<film width="400" height="200"><style>film { background: #000000 }</style><scene duration="2s" style="padding: 0px"><div style="position: absolute; left: 0px; top: 0px; width: 400px; height: 200px; background: repeating-linear-gradient(to right, #ffffff 0px 30px, #000000 30px 60px)"></div></scene></film>"##).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "1", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let img = image::open(&png).unwrap().to_rgb8();
    let lit = |x: u32| img.get_pixel(x, 100).0[0] > 200;
    assert!(lit(15) && !lit(45) && lit(75) && !lit(105) && lit(315) && !lit(345), "the stripes repeat");
    std::fs::write(&f, film(r#"clip-path="url(#nothing)""#)).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("needs a <clipPath id=\"nothing\">"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_value_drives_a_whole_drawing() {
    let d = temp("formula");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let film = |body: &str| format!(r##"<film width="200" height="200"><style>film {{ background: #fff }}</style><scene duration="4s" style="padding: 0px"><svg viewBox="0 0 200 200" style="width: 200px">{body}</svg></scene></film>"##);
    let see = |body: &str, at: &str| {
        std::fs::write(&f, film(body)).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&o).unwrap().to_rgb8()
    };
    let body = r##"<let y="mix(20, 180, line(t, 0, 2))"/><repeat n="3" as="i"><let x="40 + i*60"/><circle cx="{x}" cy="{y}" r="10" fill="#00f"/></repeat>"##;
    let blue = |i: &image::RgbImage, x, y| i.get_pixel(x, y).0 == [0, 0, 255];
    let i = see(body, "0");
    assert!(blue(&i, 40, 20) && blue(&i, 160, 20) && !blue(&i, 100, 100));
    let i = see(body, "1");
    assert!(blue(&i, 40, 100) && blue(&i, 100, 100) && !blue(&i, 100, 20));
    let body = r##"<path d="M 0 0 H 80 V 80 H 0 Z" morph="M 120 120 H 200 V 200 H 120 Z" at="1s" each="1s" fill="#00f"/>"##;
    assert!(blue(&see(body, "0.9"), 20, 20) && blue(&see(body, "1.5"), 100, 100) && blue(&see(body, "3"), 180, 180));
    assert!(blue(&see(r##"<curve u="0 6.2832" x="100 + 50*cos(u)" y="100 + 50*sin(u)" close fill="#00f"/>"##, "0"), 130, 100));
    for (body, want) in [(r#"<circle cx="{wide}" cy="5" r="5"/>"#, "not known"), (r#"<circle cx="5" cy="5" r="5" fill="{t}"/>"#, "can't hold a formula"), (r#"<text x="{t}" y="5">a<tspan x="4">b</tspan></text>"#, "does not follow"), (r#"<let a="b" b="a"/>"#, "depend on each other")] {
        std::fs::write(&f, film(body)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 1 && text.contains(want), "{text}");
    }
    std::fs::write(&f, film(r#"<rect x="10" y="10" width="150" height="150"/>"#)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("drawing-still"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_line_that_only_leaves_still_waits_for_its_time() {
    let d = temp("leave");
    let f = d.join("f.html");
    std::fs::write(&f, r#"<film width="400" height="400"><scene duration="6s"><p at="2s" style="animation: leave 0.3s 4s">Hello</p></scene></film>"#).unwrap();
    for (t, there) in [("0.5", false), ("3", true), ("5", false)] {
        assert_eq!(run(&["facts", f.to_str().unwrap(), "--at", t]).1.contains("Hello"), there, "{t}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn text_stays_in_its_panel_and_the_close_has_room() {
    let d = temp("room");
    let f = d.join("f.html");
    let see = |body: &str| {
        std::fs::write(&f, format!(r##"<film width="1000" height="1000"><style>p, h1, div {{ position: absolute; margin: 0; left: 100px }} .b {{ background: #024; border-radius: 20px; width: 800px; height: 110px; top: 400px }}</style><scene duration="5s">{body}</scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = |style: &str, fit: &str| format!(r##"<div class="b"></div><h1 {fit} style="color: #fff; width: 800px; line-height: 1; {style}">Call 555 0142</h1>"##);
    assert!(!see(&text("top: 405px; height: 100px", "fit=\"1\"")).contains("spills"));
    assert!(see(&text("top: 450px; font-size: 110px", "")).contains("spills"));
    let many = |n: usize| (0..n).map(|i| format!("<p style=\"top: {}px; font-size: 50px\">Line {i}</p>", 60 + i * 120)).collect::<String>();
    assert!(see(&many(7)).contains("full-ending"));
    assert!(!see(&many(3)).contains("full-ending"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn shapes_inside_let_are_an_error_and_borders_take_a_colour() {
    let d = temp("let");
    let f = d.join("f.html");
    let see = |body: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="400"><scene duration="1s">{body}</scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let (code, text) = see(r#"<svg viewBox="0 0 10 10" style="width: 300px"><let a="1"><rect width="10" height="10"/></let></svg>"#);
    assert!(code == 1 && text.contains("holds only values"), "{text}");
    assert_eq!(see(r#"<svg viewBox="0 0 10 10" style="width: 300px"><let a="1"/><rect width="{a*9}" height="10"/></svg>"#).0, 0);
    assert_eq!(see(r#"<div style="border: 4px solid red; border-color: #0a0; width: 300px; height: 300px"></div>"#).0, 0);
    std::fs::write(&f, r##"<film width="200" height="200"><scene duration="1s" style="padding: 0px"><div style="border: 20px solid red; border-color: #00f; width: 200px; height: 200px"></div></scene></film>"##).unwrap();
    let o = d.join("o.png");
    assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "0", "-o", o.to_str().unwrap()]).0, 0);
    assert_eq!(image::open(&o).unwrap().to_rgb8().get_pixel(5, 100).0, [0, 0, 255]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn counting_starts_when_the_number_enters() {
    let d = temp("count");
    let f = d.join("f.html");
    let shot = |style: &str, at: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="200"><scene duration="6s"><p {style} count-from="0" count-duration="1s">8888</p></scene></film>"##)).unwrap();
        let o = d.join("o.png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        image::open(&o).unwrap().to_rgb8()
    };
    let late = r#"style="animation: fade 0.01s 3s both""#;
    assert!(shot(late, "3.1") != shot(late, "5"));
    assert!(shot(late, "3.1") == shot(r#"at="3s" style="animation: fade 0.01s""#, "3.1"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_numbers_and_lines_in_a_drawing_follow_the_time() {
    let d = temp("words");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let see = |body: &str, at: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="200"><style>film {{ background: #fff }}</style><scene duration="4s" style="padding: 0px"><svg viewBox="0 0 400 200" style="width: 400px">{body}</svg></scene></film>"##)).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&o).unwrap().to_rgb8()
    };
    let still = |words: &str| see(&format!(r#"<text x="200" y="120" text-anchor="middle" font-size="60">{words}</text>"#), "0");
    let near = |a: &image::RgbImage, b: &image::RgbImage| {
        let small = |i| image::imageops::thumbnail(i, 50, 25);
        small(a).pixels().zip(small(b).pixels()).all(|(a, b)| a.0[0].abs_diff(b.0[0]) < 70)
    };
    let live = |sum: &str, at: &str| see(&format!(r#"<text x="200" y="120" text-anchor="middle" font-size="60">{sum}</text>"#), at);
    assert!(near(&live("$ {floor(t*1000):,} ok", "2"), &still("$ 2,000 ok")));
    assert!(near(&live("{t:,.2}", "1"), &still("1.00")));
    assert!(!near(&still("2,000"), &still("7,000")));
    assert!(near(&see(r#"<text x="{100*t}" y="{60*t}" text-anchor="middle" font-size="60">Go</text>"#, "2"), &still("Go")));
    let dark = |w: &str, at: &str| see(&format!(r##"<g stroke-width="{w}"><path d="M0 100H400" stroke="#000"/></g>"##), at).pixels().filter(|p| p.0[0] < 128).count();
    assert!(dark("{t*20}", "1") == 400 * 20 && dark("{t*20}", "2") == 400 * 40 && dark("{t*20}", "0") == 0);
    let same = see(r#"<repeat n="1" as="i"><text x="200" y="120" text-anchor="middle" font-size="60">{i + 2000:,}</text></repeat>"#, "0");
    assert!(near(&same, &still("2,000")));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_number_can_count_evenly() {
    let d = temp("even");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let see = |p: &str, at: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="200"><scene duration="4s">{p}</scene></film>"##)).unwrap();
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        image::open(&o).unwrap().to_rgb8()
    };
    assert!(see(r#"<p count-from="0" count-duration="2s" count-ease="linear">80</p>"#, "1") == see("<p>40</p>", "1"));
    std::fs::write(&f, r#"<film width="400" height="200"><scene duration="4s"><p count-from="0" count-ease="fast">80</p></scene></film>"#).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("count-ease"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn hidden_words_and_cropped_pictures_are_no_alarm() {
    let d = temp("calm");
    let f = d.join("f.html");
    let see = |body: &str| {
        std::fs::write(&f, format!(r##"<film width="1000" height="1000"><style>film {{ background: #fff; color: #111 }} p, div, svg {{ position: absolute; margin: 0; left: 100px }} p {{ font-size: 90px }} @keyframes in {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }}</style><scene duration="6s" style="padding: 0px">{body}</scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let late = |w: &str| format!(r#"<span style="animation: in 0.2s 3s both">{w}</span>"#);
    let first = r#"<p style="top: 400px; animation: leave 0.3s 2.4s">Know someone here</p>"#;
    assert!(!see(&format!(r#"{first}<p style="top: 410px">{} {} {}</p>"#, late("One"), late("more"), late("thing"))).contains("overlap"));
    assert!(see(r#"<p style="top: 400px">Know someone</p><p style="top: 410px">One more</p>"#).contains("overlap"));
    let grown = |r: &str| format!(r##"<p style="top: 400px">Under it</p><svg decorative viewBox="0 0 1000 1000" style="left: 0px; top: 0px; width: 1000px"><circle cx="500" cy="500" r="{r}" fill="#00f"/></svg><p style="top: 410px; color: #fff; animation: in 0.2s 3s both">On top</p>"##);
    assert!(!see(&grown("{800*ramp(t, 2, 2.4)}")).contains("error   "));
    assert!(see(&grown("{100*ramp(t, 2, 2.4)}")).contains("overlap"));
    image::RgbImage::from_pixel(100, 400, image::Rgb([9, 90, 9])).save(d.join("a.png")).unwrap();
    let crop = |clip: &str| format!(r#"<p style="top: 100px">Words above</p><div style="top: 300px; width: 400px; height: 400px; {clip}"><img src="a.png" style="position: absolute; left: 0px; top: -280px; width: 400px; height: 1600px"></div>"#);
    assert!(!see(&crop("overflow: hidden")).contains("covered"));
    assert!(see(&crop("")).contains("covered"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn finished_styles_have_no_errors() {
    let d = temp("styles");
    for name in ["bright", "paper", "poster"] {
        let f = d.join(format!("{name}.html"));
        let (code, text) = run(&["style", name]);
        assert_eq!(code, 0);
        std::fs::write(&f, text).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && text.contains("0 errors, 0 warnings"), "{name}\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_object_is_carried_into_the_next_scene() {
    let d = temp("join");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let film = |a: &str| format!(r##"<film width="400" height="400" fps="30"><style>div {{ position: absolute; background: #00f }}</style><scene duration="1s" style="padding: 0px; background: #fff"><div {a} style="left: 20px; top: 20px; width: 100px; height: 100px"></div></scene><scene duration="2s" style="padding: 0px; background: #fff"><div join="box" style="left: 200px; top: 200px; width: 160px; height: 160px"></div></scene></film>"##);
    std::fs::write(&f, film(r#"join="box""#)).unwrap();
    let see = |at: &str| {
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        image::open(&o).unwrap().to_rgb8()
    };
    let blue = |i: &image::RgbImage, x, y| i.get_pixel(x, y).0 == [0, 0, 255];
    let (before, start, end) = (see("0.9"), see("1"), see("2"));
    assert!(blue(&before, 30, 30) && blue(&start, 30, 30) && !blue(&start, 130, 130) && !blue(&start, 300, 300));
    assert!(blue(&end, 210, 210) && blue(&end, 350, 350) && !blue(&end, 30, 30));
    std::fs::write(&f, film("")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("warning attribute") && text.contains("needs the same join"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_land_with_the_voice_and_leave_on_time() {
    let d = temp("spoken");
    let f = d.join("f.html");
    for x in ["voice.wav", "voice.json"] {
        std::fs::copy(format!("tests/films/sound/{x}"), d.join(x)).unwrap();
    }
    let film = |line: &str| format!(r#"<film width="800" height="800" fps="30"><scene duration="5s"><voice src="voice.wav" words="voice.json" start="0.5s"/>{line}</scene></film>"#);
    let ink = |at: &str| {
        let o = d.join("o.png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        let i = image::open(&o).unwrap().to_rgb8();
        let ground = *i.get_pixel(2, 2);
        i.pixels().filter(|p| p.0[0].abs_diff(ground.0[0]) > 60).count()
    };
    std::fs::write(&f, film(r#"<h1 split="voice" until="4s">Order ahead</h1>"#)).unwrap();
    assert!(ink("0.2") == 0 && ink("0.75") > 0 && ink("0.75") * 3 < ink("3") * 2 && ink("4.6") == 0);
    std::fs::write(&f, film(r#"<h1 split="voice">Something else entirely here</h1>"#)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("does not say"));
    std::fs::write(&f, film(r#"<h1 until="never said">Order</h1>"#)).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("until="));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_new_parts_fit_every_shape() {
    let d = temp("parts2");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="1080" height="1920"><style>film { background: #fff; color: #111 }</style>
<scene duration="3s"><funnel data="Clicks: 408 | Signups: 11 | Paid: 3"/></scene><scene duration="3s"><dial value="90" unit="days" label="it counts for"/></scene>
<scene duration="3s"><dial value="4" unit="weeks" names="One | Two | Three | Four"/></scene><scene duration="3s"><share value="30%" n="12"/></scene>
<scene duration="4s"><goal to="$50" label="Your balance"/></scene><scene duration="4s"><swarm n="100" bad="20"/></scene></film>"##).unwrap();
    for size in ["1080x1920", "1080x1080", "1920x1080", "1080x1350"] {
        let (code, text) = run(&["check", f.to_str().unwrap(), "--size", size]);
        assert_eq!(code, 0, "{size}\n{text}");
    }
    std::fs::write(&f, r#"<film width="1080" height="1920"><scene duration="3s"><share value="a lot"/><dial value="500"/><funnel data="A: 1"/></scene></film>"#).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("percentage from 1%") && text.contains("from 2 to 120") && text.contains("2 to 5 values"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_decorative_shape_behind_words_is_not_a_panel() {
    let d = temp("ball");
    let f = d.join("f.html");
    let film = |extra: &str| format!(r##"<film width="1080" height="1080"><scene duration="3s"><div {extra} style="position: absolute; left: 240px; top: 440px; width: 600px; height: 500px; background: #246"></div><p style="position: absolute; left: 140px; top: 500px; font-size: 100px; color: #fff">Wider than the shape</p></scene></film>"##);
    std::fs::write(&f, film("")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("spills"));
    std::fs::write(&f, film("decorative")).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("spills"));
    let small = film("").replace("font-size: 100px", "font-size: 80px");
    std::fs::write(&f, &small).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("spills"));
    let strip = small.replace("<p style", "<div style=\"position: absolute; left: 0px; top: 480px; width: 1080px; height: 180px; background: #111\"></div><p style");
    std::fs::write(&f, strip).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("spills"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_line_is_gone_when_the_next_one_comes() {
    let d = temp("gone");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="600" height="300" fps="30"><scene duration="4s" style="background: #fff"><h1 until="2s" style="color: #000">First</h1></scene></film>"##).unwrap();
    for (at, seen) in [("1.7", true), ("2", false)] {
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        assert_eq!(image::open(&o).unwrap().to_rgb8().pixels().any(|p| p.0[0] < 200), seen, "{at}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_running_number_is_sharp_in_a_moving_frame() {
    let d = temp("digits");
    let (f, v, o) = (d.join("f.html"), d.join("v.mp4"), d.join("o.png"));
    std::fs::write(&f, r##"<film width="600" height="300" fps="30"><scene duration="1s" style="padding: 0px; background: #fff"><svg viewBox="0 0 600 300" style="width: 600px"><rect x="{t*400}" y="250" width="40" height="40" fill="#f00"/><text x="60" y="180" font-size="150" font-weight="800" fill="#000">{100 + floor(t*60)}</text></svg></scene></film>"##).unwrap();
    assert_eq!(run(&["render", f.to_str().unwrap(), "-o", v.to_str().unwrap()]).0, 0);
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-ss", "0.5", "-i", v.to_str().unwrap(), "-frames:v", "1", o.to_str().unwrap()]).status().unwrap().success());
    let i = image::open(&o).unwrap().to_rgb8();
    let grey = (0..600).flat_map(|x| (60..190).map(move |y| (x, y))).filter(|&(x, y)| (70..190).contains(&i.get_pixel(x, y).0[0])).count();
    let black = (0..600).flat_map(|x| (60..190).map(move |y| (x, y))).filter(|&(x, y)| i.get_pixel(x, y).0[0] < 40).count();
    assert!(black > 5000 && grey * 12 < black, "{grey} grey, {black} black");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn without_ffmpeg_the_render_names_the_encoder_to_get() {
    let dir = temp("noffmpeg");
    std::fs::write(dir.join("a.html"), FILM).unwrap();
    let call = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).current_dir(&dir).env("PATH", dir.join("empty")).env("PF_CODEC_DIR", dir.join("codec")).output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
    };
    let (code, said) = call(&["render", "a.html", "-o", "a.mp4"]);
    assert!(code != 0 && said.contains("postyframes codec get") && said.contains("OpenH264"), "{said}");
    let (code, said) = call(&["codec"]);
    assert!(code == 0 && said.contains("OpenH264 Video Codec provided by Cisco Systems, Inc.") && said.contains("not installed"), "{said}");
    let (code, said) = call(&["codec", "license"]);
    assert!(code == 0 && said.contains("separately downloaded to an end user"), "{said}");
    let (code, said) = call(&["codec", "off"]);
    assert!(code != 0 && said.contains("codec get"), "{said}");
}

#[test]
fn words_are_measured_before_they_are_placed() {
    let (code, said) = run(&["measure", "Lentil and lemon", "--font-size", "90", "--font", "Bricolage Grotesque", "--weight", "800", "--width", "920"]);
    assert!(code == 0 && said.contains("px wide") && said.contains("It fills 920 px of width at"), "{said}");
    let wide = |text: &str| run(&["measure", text]).1.split(": ").nth(1).and_then(|x| x.split(' ').next().map(str::to_string)).and_then(|x| x.parse::<f64>().ok()).unwrap();
    assert!(wide("Lentil and lemon") > wide("Lentil") * 2.0);
    let (code, said) = run(&["measure", "Hi", "--font", "Nope Sans"]);
    assert!(code != 0 && said.contains("Nope Sans"), "{said}");
    let dir = temp("attr");
    std::fs::write(dir.join("a.html"), FILM.replace("<h1", "<h1 animation=\"pop 0.4s\"")).unwrap();
    let (code, said) = run(&["check", dir.join("a.html").to_str().unwrap()]);
    assert!(code == 0 && !said.contains("animation="), "{said}");
}

#[test]
fn an_animation_attribute_moves_like_the_one_in_style() {
    let d = temp("animation-attr");
    let f = d.join("f.html");
    for (one, two) in [
        ("<h1 animation=\"rise 0.5s\">Hi</h1>", "<h1 style=\"animation: rise 0.5s\">Hi</h1>"),
        ("<p>So <b animation=\"pop 0.5s\">big</b></p>", "<p>So <b style=\"animation: pop 0.5s\">big</b></p>"),
        ("<svg viewBox=\"0 0 90 90\"><path animation=\"draw 0.8s\" d=\"M9 9H80\" stroke=\"#000\" stroke-width=\"6\"/></svg>", "<svg viewBox=\"0 0 90 90\"><path style=\"animation: draw 0.8s\" d=\"M9 9H80\" stroke=\"#000\" stroke-width=\"6\"/></svg>"),
        ("<svg viewBox=\"0 0 90 90\"><g animation=\"rise 0.8s\"><circle cx=\"40\" cy=\"40\" r=\"20\"/></g></svg>", "<svg viewBox=\"0 0 90 90\"><g style=\"animation: rise 0.8s\"><circle cx=\"40\" cy=\"40\" r=\"20\"/></g></svg>"),
        ("<h1 animation=\"rise 0.5s\" style=\"animation: pop 0.5s\">Hi</h1>", "<h1 style=\"animation: pop 0.5s\">Hi</h1>"),
    ] {
        let told = |body: &str| {
            std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><scene duration=\"2s\">{body}</scene></film>")).unwrap();
            run(&["motion", f.to_str().unwrap()])
        };
        let (a, b) = (told(one), told(two));
        assert!(a.0 == 0 && a == b && !a.1.contains("moves during 0%"), "{one}\n{}\n{}", a.1, b.1);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_number_on_rolling_digits_is_read_and_moved_away_shapes_cross_nothing() {
    let d = temp("odometer");
    let (f, b) = (d.join("f.html"), d.join("b.md"));
    let wheel = |k: usize, n: usize| format!("<clipPath id=\"c{k}\"><rect x=\"{}\" y=\"300\" width=\"100\" height=\"120\"/></clipPath><g clip-path=\"url(#c{k})\"><g transform=\"translate(0 {{-120*{n}*ramp(t, 0, 1)}})\">{}</g></g>", 100 + k * 100, (0..10).map(|i| format!("<text x=\"{}\" y=\"{}\" font-size=\"110\" text-anchor=\"middle\">{{{i} + floor(0*t)}}</text>", 150 + k * 100, 400 + i * 120)).collect::<String>());
    std::fs::write(&f, format!("<film width=\"800\" height=\"800\"><scene duration=\"4s\" style=\"padding: 0\"><svg viewBox=\"0 0 800 800\" style=\"position: absolute; inset: 0\">{}{}{}</svg><h2 at=\"1s\" style=\"position: absolute; left: 100px; top: 460px; font-size: 90px\">followers</h2></scene></film>", wheel(0, 2), wheel(1, 5), wheel(2, 7))).unwrap();
    std::fs::write(&b, "Words: \"257 followers\", \"258 followers\"").unwrap();
    let (_, text) = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]);
    assert!(text.contains("ok     \"257 followers\"") && text.contains("\"258 followers\" is never on screen"), "{text}");
    let away = |go: &str| {
        std::fs::write(&f, format!("<film width=\"800\" height=\"800\"><scene duration=\"4s\" style=\"padding: 0\"><svg decorative viewBox=\"0 0 800 800\" style=\"position: absolute; inset: 0\"><g transform=\"translate({go} 0)\"><g style=\"animation: pop 0.4s\"><circle cx=\"300\" cy=\"410\" r=\"16\" fill=\"#c33\"/></g></g></svg><h1 style=\"position: absolute; left: 100px; top: 350px; font-size: 120px\">Boxwell</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let (here, gone) = (away("{0*t}"), away("{0*t + 900}"));
    assert!(here.contains("small decorations cross"), "{here}");
    assert!(!gone.contains("small decorations cross"), "{gone}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_drawn_object_comes_from_the_library() {
    let dir = temp("things");
    let film = r##"<film width="400" height="400" fps="30"><style>film { background: #fff; color: #000 }</style><scene id="a" duration="1s"><svg viewBox="0 0 400 400" style="position: absolute; left: 0; top: 0; width: 400px; height: 400px"><thing name="pot" id="soup" x="200" y="200" size="300" colors="#e4572e #f5b841 #fff4e0 #2a1c14"/></svg></scene></film>"##;
    std::fs::write(dir.join("a.html"), film).unwrap();
    let (code, said) = run(&["facts", dir.join("a.html").to_str().unwrap(), "--at", "0.5"]);
    assert!(code == 0 && said.contains("#soup") && said.contains("drawn"), "{said}");
    std::fs::write(dir.join("b.html"), film.replace("\"pot\"", "\"pott\"")).unwrap();
    let (code, said) = run(&["check", dir.join("b.html").to_str().unwrap()]);
    assert!(code != 0 && said.contains("not in the library") && said.contains("pot"), "{said}");
    let (code, said) = run(&["things", "food"]);
    assert!(code == 0 && said.contains("bowl") && said.contains("pizza"), "{said}");
}

#[test]
fn start_draws_the_object_the_brief_names() {
    let dir = temp("startthing");
    let brief = "# Brief\n\n## 1. Kettle Corner (cafe)\n- **Shape:** Tall (1080x1920). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Fresh pot\" / \"Kettle Corner\"\n- **Mood:** Warm\n- **Colours:** red (#e4572e), cream (#f5ead4), brown (#2a1c14)\n- **What is seen and moves:** A big teapot pours into two cups. The cups slide apart.\n";
    std::fs::write(dir.join("brief.md"), brief).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "brief.md"]).current_dir(&dir).output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout).to_string();
    let film = std::fs::read_to_string(dir.join("film.html")).unwrap();
    assert!(said.contains("drawn teapot") && said.contains("Kettle Corner:") && film.contains("<thing name=\"teapot\""), "{said} {} {}", o.status, String::from_utf8_lossy(&o.stderr));
    assert!(film.matches("<thing name=\"teapot\"").count() == 2 && film.contains("join=\"#teapot\""), "{film}");
    let (code, out) = run(&["check", dir.join("film.html").to_str().unwrap()]);
    assert!(!out.contains("error "), "{code} {out}");
}

#[test]
fn colour_changes_and_easings_are_taught() {
    let dir = temp("colourteach");
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"400\" height=\"400\" duration=\"2s\"><style>@keyframes turn { to { fill: #e4572e } }</style><scene duration=\"2s\"><svg viewBox=\"0 0 400 400\"><circle cx=\"200\" cy=\"200\" r=\"90\" fill=\"{t>1 ? 'red' : 'blue'}\"/><rect x=\"0\" y=\"0\" width=\"50\" height=\"50\" fill=\"#000\" style=\"animation: turn 1s both\"/><rect x=\"60\" y=\"0\" width=\"50\" height=\"50\" style=\"animation: bounce 1s both\"/></svg></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.matches("currentColor").count() >= 2 && out.contains("has an easing but no movement"), "{out}");
}

#[test]
fn a_morph_holds_each_shape() {
    let dir = temp("morphhold");
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"200\" height=\"200\" duration=\"6s\" style=\"background: #fff\"><scene duration=\"6s\"><svg viewBox=\"0 0 200 200\" style=\"position: absolute; inset: 0px\"><g id=\"m\"><path d=\"M0 0H40V40H0Z\" morph=\"M0 0H200V200H0Z | M0 0H100V100H0Z\" each=\"1s\" hold=\"1s\" fill=\"#000\"/></g></svg></scene></film>").unwrap();
    let wide = |t: &str| {
        let png = dir.join(format!("s{t}.png"));
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap()]);
        std::fs::read(&png).unwrap()
    };
    let (a, b, c) = (wide("0.9"), wide("2.5"), wide("4.5"));
    assert!(a != b && b != c && wide("0.5") == a && wide("2.2") == b);
}

#[test]
fn a_part_of_a_drawn_object_moves_on_its_own() {
    let (_, said) = run(&["things", "jar"]);
    assert!(said.contains("body, lid"), "{said}");
    let dir = temp("thingpart");
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"300\" height=\"300\" duration=\"3s\" style=\"background: #fff\"><style>@keyframes off { to { transform: translate(20px, -30px) } } #jar-lid { animation: off 0.5s 1s both }</style><scene duration=\"3s\"><svg viewBox=\"0 0 300 300\" style=\"position: absolute; inset: 0px\"><thing name=\"jar\" id=\"jar\" x=\"150\" y=\"160\" size=\"200\"/></svg></scene></film>").unwrap();
    let shot = |t: &str| {
        let png = dir.join(format!("s{t}.png"));
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap()]);
        std::fs::read(&png).unwrap()
    };
    assert!(shot("0.5") != shot("2.5") && shot("0.2") == shot("0.5"));
}

#[test]
fn a_script_builds_the_film_and_draws_every_frame() {
    let dir = temp("script");
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"200\" height=\"200\" style=\"background: #fff\"><script>function dot(t) { return `<circle cx=\"${20 + 80 * t}\" cy=\"100\" r=\"20\" fill=\"#000\"/>`; }</script><scene duration=\"2s\"><script>for (let i = 0; i < 3; i++) emit(`<p id=\"n${i}\" style=\"position: absolute; left: ${10 + i * 60}px; top: 10px; margin: 0px\">${i + 1}</p>`);</script><svg viewBox=\"0 0 200 200\" style=\"position: absolute; inset: 0px\"><draw js=\"dot\"/></svg></scene></film>").unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap()]);
    assert!(!out.contains("error "), "{code} {out}");
    let (_, facts) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert!(facts.contains("#n2"), "{facts}");
    let shot = |t: &str| {
        let png = dir.join(format!("s{t}.png"));
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap()]);
        std::fs::read(&png).unwrap()
    };
    assert!(shot("0.2") != shot("1.5"));
    std::fs::write(&f, "<film width=\"200\" height=\"200\"><script>while (true) {}</script><scene duration=\"1s\"><svg viewBox=\"0 0 200 200\"><draw js=\"none\"/></svg></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("longer than 10 s") && out.contains("is not a function"), "{out}");
}

#[test]
fn a_world_draws_real_3d() {
    let dir = temp("world");
    std::fs::copy("tests/films/pyramid.gltf", dir.join("pyramid.gltf")).unwrap();
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"2s\"><world camera=\"0 1.5 4\" look=\"0 0.5 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"6 1 6\" color=\"#ddd\"/><mesh shape=\"box\" pos=\"-1 0.5 0\" turn=\"0 {t*90} 0\" color=\"#e4572e\"/><model src=\"pyramid.gltf\" pos=\"1 0 0\"/></world></scene></film>").unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap()]);
    assert!(!out.contains("error "), "{code} {out}");
    let shot = |t: &str| {
        let png = dir.join(format!("s{t}.png"));
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap()]);
        std::fs::read(&png).unwrap()
    };
    assert!(shot("0.1") != shot("1.5"));
    std::fs::copy("tests/films/spin.gltf", dir.join("spin.gltf")).unwrap();
    std::fs::write(&f, "<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"2s\"><world camera=\"0 1.5 3\" look=\"0 0.4 0\" style=\"position: absolute; inset: 0px\"><model src=\"spin.gltf\" flat/></world></scene></film>").unwrap();
    assert!(shot("0.1") != shot("0.6"));
    std::fs::write(&f, "<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"2s\"><world camera=\"0 1.5 3\" look=\"0 0.4 0\" style=\"position: absolute; inset: 0px\"><model src=\"spin.gltf\" play=\"none\" flat/></world></scene></film>").unwrap();
    assert!(shot("0.1") == shot("0.6"));
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><world><model src=\"spin.gltf\" play=\"Walk\"/></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("is not one of its animations: Spin"), "{out}");
    let label = dir.join("label.png");
    image::RgbaImage::from_fn(64, 32, |x, _| if x < 32 { image::Rgba([228, 87, 46, 255]) } else { image::Rgba([14, 77, 82, 255]) }).save(&label).unwrap();
    let still = |turn: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"1s\"><world camera=\"0 0.5 3\" look=\"0 0.5 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"cylinder\" texture=\"label.png\" pos=\"0 0.5 0\" turn=\"{turn}\"/></world></scene></film>")).unwrap();
        let png = dir.join("t.png");
        let (code, out) = run(&["still", f.to_str().unwrap(), "--at", "0.1", "-o", png.to_str().unwrap()]);
        assert!(code == 0, "{out}");
        let img = image::open(&png).unwrap().to_rgb8();
        let p = img.get_pixel(img.width() / 2 - 20, img.height() / 2);
        p[0] > p[2]
    };
    assert!(still("0 0 0"));
    assert!(!still("0 180 0"));
    std::fs::write(&f, "<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"1s\"><world camera=\"0 0.5 3\" look=\"0 0.4 0\" style=\"position: absolute; inset: 0px\"><text size=\"0.8\" color=\"#e4572e\" turn=\"0 {t*30} 0\">Hi</text></world></scene></film>").unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap()]);
    assert!(!out.contains("error "), "{code} {out}");
    let png = dir.join("hi.png");
    run(&["still", f.to_str().unwrap(), "--at", "0.2", "-o", png.to_str().unwrap()]);
    let img = image::open(&png).unwrap().to_rgb8();
    assert!(img.pixels().filter(|p| p[0] > 120 && p[1] < 110 && p[2] < 90).count() > 500);
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><world><text> </text></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("no letters"), "{out}");
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><world><mesh shape=\"cube\"/></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("shape=\"cube\" is not known"), "{out}");
}

#[test]
fn a_script_loads_a_library_from_the_film_folder() {
    let dir = temp("scriptsrc");
    std::fs::write(dir.join("lib.js"), "var lib = { big: function (s) { return s.toUpperCase() } };").unwrap();
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><script src=\"lib.js\"></script><script>emit(`<h1>${lib.big('ready')}</h1>`)</script></scene></film>").unwrap();
    let (code, out) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert!(out.contains("READY"), "{code} {out}");
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><script src=\"https://example.com/x.js\"></script></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("not from the web"), "{out}");
    std::fs::write(&f, "<film width=\"320\" height=\"320\"><scene duration=\"1s\"><script src=\"../outside.js\"></script></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("error"), "{out}");
}

#[test]
fn a_growing_capsule_keeps_round_ends() {
    let dir = temp("capsule-grow");
    let f = dir.join("a.html");
    let shot = |size: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"2s\"><world camera=\"0 1 4\" look=\"0 1 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"capsule\" size=\"{size}\" pos=\"-0.6 1 0\"/><mesh shape=\"box\" round=\"0.15\" size=\"{size}\" pos=\"0.6 1 0\"/></world></scene></film>")).unwrap();
        let png = dir.join("s.png");
        run(&["still", f.to_str().unwrap(), "--at", "2", "-o", png.to_str().unwrap()]);
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    let (still, grown) = (shot("0.5 2 0.5"), shot("0.5 {1 + t*0.5} 0.5"));
    let off = still.iter().zip(&grown).filter(|(a, b)| a.abs_diff(**b) > 24).count();
    assert!(off * 200 < still.len(), "{off} of {} values differ", still.len());
}

#[test]
fn a_3d_colour_can_change() {
    let dir = temp("colour-mix");
    let f = dir.join("a.html");
    std::fs::write(&f, "<film width=\"160\" height=\"160\"><scene duration=\"2s\"><world light=\"soft\" camera=\"0 0 3\" look=\"0 0 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"box\" color=\"#ff0000 #0000ff {ramp(t, 0.5, 1.5)}\"/></world></scene></film>").unwrap();
    let px = |at: &str| {
        let png = dir.join("s.png");
        run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        image::open(&png).unwrap().to_rgb8().get_pixel(80, 80).0
    };
    let (red, blue) = (px("0"), px("2"));
    assert!(red[0] > red[2] + 80 && blue[2] > blue[0] + 80, "{red:?} {blue:?}");
    std::fs::write(&f, "<film width=\"160\" height=\"160\"><scene duration=\"1s\"><world><mesh shape=\"box\" color=\"{t > 1 ? 1 : 0}\"/></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("two colours"), "{out}");
    std::fs::write(&f, "<film width=\"160\" height=\"160\"><scene duration=\"1s\"><world><mesh shape=\"sphere\" size=\"0.5\" glow=\"1\" color=\"#ffffff #ff8800 {t}\"/></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains(" 0 errors"), "{out}");
}

#[test]
fn a_world_takes_more_samples_with_aa() {
    let dir = temp("world-aa");
    let f = dir.join("a.html");
    let shot = |aa: &str| {
        std::fs::write(&f, format!("<film width=\"160\" height=\"160\" style=\"background: #fff\"><scene duration=\"1s\"><world {aa} camera=\"0 0 4\" look=\"0 0 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"torus\" size=\"2.5\" tube=\"0.03\" turn=\"70 20 0\" color=\"#e4572e\"/></world></scene></film>")).unwrap();
        let png = dir.join("s.png");
        let (code, out) = run(&["still", f.to_str().unwrap(), "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    let plain = shot("");
    assert!(shot("aa=\"2\"") == plain);
    for aa in ["1", "3", "4"] {
        let other = shot(&format!("aa=\"{aa}\""));
        assert!(other != plain && plain.iter().zip(&other).filter(|(a, b)| a.abs_diff(**b) > 60).count() * 50 < plain.len(), "aa={aa}");
    }
    std::fs::write(&f, "<film width=\"160\" height=\"160\"><scene duration=\"1s\"><world aa=\"9\"><mesh/></world></scene></film>").unwrap();
    let (_, out) = run(&["check", f.to_str().unwrap()]);
    assert!(out.contains("1 to 4"), "{out}");
}

#[test]
fn a_comparison_in_a_formula_keeps_the_next_element() {
    let dir = temp("lessthan");
    let f = dir.join("a.html");
    let shot = |pos: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" style=\"background: #fff\"><scene duration=\"2s\"><world camera=\"0 1 4\" look=\"0 0.5 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"box\" pos=\"0 {pos} 0\"/><mesh shape=\"sphere\" pos=\"1 0.5 0\" color=\"#0e4d52\"/></world></scene></film>")).unwrap();
        let png = dir.join("s.png");
        run(&["still", f.to_str().unwrap(), "--at", "1.5", "-o", png.to_str().unwrap()]);
        std::fs::read(&png).unwrap()
    };
    let plain = shot("{t &lt; 1 ? 1 : 0}");
    assert!(shot("{t < 1 ? 1 : 0}") == plain);
    assert!(shot("{1 > t ? 1 : 0}") == plain);
}

#[test]
fn words_over_a_3d_object_are_warned() {
    let dir = std::env::temp_dir().join("pf-over3d");
    std::fs::create_dir_all(&dir).unwrap();
    let film = |top: u32| format!(r##"<film width="540" height="540" fps="10" style="background:#111"><scene duration="1s"><world camera="0 1 5" look="0 0.5 0" style="position:absolute; inset:0px"><mesh shape="plane" size="20 1 20" color="#222" pos="0 -0.7 0"/><mesh shape="cylinder" size="0.7 1.2 0.7" color="#ddd" pos="0 0.5 0"/></world><h1 style="position:absolute; left:60px; top:{top}px; width:420px; font-size:50px; color:#fff; text-align:center">Cold brew</h1></scene></film>"##);
    for (top, warned) in [(210, true), (30, false)] {
        let f = dir.join(format!("o{top}.html"));
        std::fs::write(&f, film(top)).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("check").arg(&f).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
        assert_eq!(text.contains("words-over-3d"), warned, "{text}");
    }
}

#[test]
fn a_world_takes_a_light_mood() {
    let dir = std::env::temp_dir().join("pf-mood");
    std::fs::create_dir_all(&dir).unwrap();
    let film = |mood: &str| format!(r##"<film width="320" height="320" fps="10"><scene duration="1s"><world light="{mood}" camera="0 1 5" look="0 0.5 0" style="position:absolute; inset:0px"><mesh shape="box" size="1" color="#c33" pos="0 0.5 0"/></world></scene></film>"##);
    let run = |name: &str, mood: &str| {
        let f = dir.join(format!("{name}.html"));
        std::fs::write(&f, film(mood)).unwrap();
        let png = dir.join(format!("{name}.png"));
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("still").arg(&f).arg("--at").arg("0.5").arg("-o").arg(&png).output().unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr), png)
    };
    let (ok, _, png) = run("day", "day");
    assert!(ok);
    let img = image::open(&png).unwrap().to_rgb8();
    let top = img.get_pixel(160, 4);
    assert!(top[2] > top[0] + 40, "sky should be blue at the top: {top:?}");
    let (ok, err, _) = run("bad", "noon");
    assert!(!ok && err.contains("day, golden, studio, soft, night or space"), "{err}");
}

#[test]
fn a_skin_paints_html_onto_a_3d_object() {
    let dir = std::env::temp_dir().join("pf-skin");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("can.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10" style="background:#000"><scene duration="1s"><world camera="0 0 4" look="0 0 0" sky="#ffffff" ground="#ffffff" style="position:absolute; inset:0px"><mesh shape="cylinder" size="1.6 2 1.6" color="#ffffff"><skin width="256" height="128"><div style="position:absolute; inset:0; background:#00c000"></div></skin></mesh></world></scene></film>"##).unwrap();
    let png = dir.join("can.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("still").arg(&f).arg("--at").arg("0").arg("-o").arg(&png).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let img = image::open(&png).unwrap().to_rgb8();
    let p = img.get_pixel(160, 160);
    assert!(p[1] > p[0] + 60 && p[1] > p[2] + 60, "the can should be green from its skin: {p:?}");
}

#[test]
fn particles_rise_and_glow() {
    let dir = std::env::temp_dir().join("pf-fx");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("fx.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10" style="background:#000"><scene duration="2s"><world camera="0 1 4" look="0 1 0" style="position:absolute; inset:0px"><particles pos="0 0 0" rate="200" life="2" speed="0 1 0" spread="0.05" size="0.12" color="#ff8800" glow/></world></scene></film>"##).unwrap();
    let png = dir.join("fx.png");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("still").arg(&f).arg("--at").arg("1.5").arg("-o").arg(&png).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    let img = image::open(&png).unwrap().to_rgb8();
    let p = img.get_pixel(160, 160);
    assert!(p[0] > 150 && p[2] < 90, "the glowing column should be orange in the middle: {p:?}");
}

#[test]
fn start_writes_a_3d_film_for_a_3d_brief() {
    let d = temp("start3d");
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    let brief = |mood: &str, seen: &str| format!("# Two short 3D films\n\n## 1. Orbit (coffee)\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Cold brew\" / \"Orbit\"\n- **Mood:** {mood}\n- **Colours:** Espresso (#2B1B14), cream (#F3E6D3), ice (#9CC9E8)\n- **What is seen and moves:** {seen}\n");
    for (mood, seen, light, part) in [("Cool, premium", "A metal can turns slowly.", "light=\"studio\"", "<skin"), ("Fresh, bright", "A tall glass with bubbles.", "light=\"soft\"", "<particles"), ("Playful", "A cube on a road.", "light=\"day\"", "shape=\"box\""), ("Warm", "A candle burns.", "light=\"studio\"", "<thing name=\"candle\""), ("Playful", "A round speaker drops in, rings spread.", "light=\"soft\"", "surface=\"fabric\"")] {
        std::fs::write(&b, brief(mood, seen)).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let film = std::fs::read_to_string(&f).unwrap();
        assert!(film.contains("<world") && film.contains(light) && film.contains(part) && film.contains("Cold brew"), "{film}");
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_spotlight_lights_its_cone_and_throws_a_shadow() {
    let d = temp("cone3d");
    let world = |cone: &str, block: &str| format!(r##"light="night" shadows {FULL}<mesh shape="box" size="4 4 0.1" pos="0 0 -0.5" color="#ffffff"/>{block}<light pos="0 0 3" to="0 0 0" {cone} color="#ffffff" power="4" reach="9"/>"##);
    let open = world(r#"cone="20" beam="0""#, "");
    let (mid, side) = (world_pixel(&d, "open", &open, "0.0", 160, 160), world_pixel(&d, "open", &open, "0.0", 70, 160));
    assert!(mid[0] as i32 > side[0] as i32 + 60, "the light stays in its cone: {mid:?} {side:?}");
    let block = world(r#"cone="40" beam="0""#, r##"<mesh shape="box" size="0.3 0.3 0.05" pos="0.35 0 0.6" color="#ff0000"/>"##);
    let bare = world(r#"cone="40" beam="0""#, "");
    let (dark, lit) = (world_pixel(&d, "block", &block, "0.0", 205, 160), world_pixel(&d, "bare", &bare, "0.0", 205, 160));
    assert!(dark != lit, "something should stand in the light: {dark:?} {lit:?}");
    let beam = |b: &str| format!(r##"{FULL}<mesh shape="box" size="0.1" pos="0 -9 0" color="#ffffff"/><light pos="0 1.5 0" to="0 -2 0" cone="40" beam="{b}" color="#ffffff" power="3" reach="6"/>"##);
    assert!(world_pixel(&d, "air", &beam("0.5"), "0.0", 160, 160)[0] > 25, "the beam is seen in the air");
    assert!(world_pixel(&d, "air0", &beam("0"), "0.0", 160, 160)[0] < 5);
    assert!(world_pixel(&d, "air", &beam("0.5"), "0.0", 20, 160)[0] < 5, "nothing outside the beam");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_sea_moves_and_carries_what_floats() {
    let d = temp("sea3d");
    let f = d.join("sea.html");
    let film = |float: &str| format!(r##"<film width="360" height="360" fps="10"><scene duration="3s" style="padding:0px"><world light="day" camera="0 2 9" look="0 0.5 0" style="position:absolute; inset:0px"><mesh id="sea" shape="sea" size="24 1.2 16" color="#1f8fa6"/><group id="board" {float} pos="0 0.1 2"><mesh shape="box" size="1 0.1 0.4" color="#ff3300"/></group></world></scene></film>"##);
    let mut places = vec![];
    for float in ["", "float"] {
        std::fs::write(&f, film(float)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let tops: Vec<Option<u32>> = ["0.5", "1.2", "2.0"].iter().map(|t| {
            let png = d.join("s.png");
            assert_eq!(run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap()]).0, 0);
            let img = image::open(&png).unwrap().to_rgb8();
            (0..img.height()).find(|y| { let p = img.get_pixel(180 * img.width() / 360, *y).0; p[0] > 120 && p[2] < 90 })
        }).collect();
        places.push(tops);
    }
    let seen: Vec<u32> = places[1].iter().flatten().copied().collect();
    assert!(seen.len() == 3 && seen.iter().max().unwrap() - seen.iter().min().unwrap() >= 3, "the board should ride the waves: {places:?}");
    let (_, text) = run(&["motion", f.to_str().unwrap()]);
    assert!(text.contains("#board") && !text.contains("#sea"), "{text}");
    let mp4 = d.join("sea.mp4");
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", mp4.to_str().unwrap()]);
    assert!(code == 0 && mp4.exists(), "{text}");
    std::fs::write(&f, film("").replace("shape=\"box\"", "shape=\"box\" surface=\"water\"")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("shape=\"sea\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

const CHESS: &str = r##"<mesh shape="plane" size="40 1 40" color="#334433"/><let go="ramp(t, 1, 2)"/><group id="queen" pos="{-3 + 2*go} 0 0"><mesh shape="box" size="0.6 2 0.6" pos="0 1 0" color="#ff0000"/></group><mesh id="king" shape="box" size="0.6 2.4 0.6" pos="1 1.2 0" color="#0000ff"/>"##;

fn chess(dir: &std::path::Path, name: &str, camera: &str, extra: &str) -> String {
    let f = dir.join(format!("{name}.html"));
    std::fs::write(&f, format!(r##"<film width="360" height="360" fps="10"><scene duration="3s" style="padding:0px"><world {camera} background="#101010" style="position:absolute; inset:0px">{CHESS}{extra}</world><h1 id="say" style="position:absolute; left:30px; right:30px; top:20px; margin:0; font-size:44px; color:#fff">Your move</h1></scene></film>"##)).unwrap();
    f.to_str().unwrap().to_string()
}

#[test]
fn a_shot_frames_the_named_objects_and_keeps_words_free() {
    let d = temp("shot3d");
    for (name, extra) in [("both", r##"<shot on="queen king" clear="top 30%"/>"##), ("high", r##"<shot on="#queen #king" clear="top 30%" height="high" angle="{40 - t*20}" push="1.05"/>"##), ("still", r##"<shot on="queen king" clear="top 30%" still/>"##), ("two", r##"<shot on="queen king" clear="top 30%"/><shot at="1s" on="queen king" angle="-30" clear="top 30%"/>"##)] {
        let f = chess(&d, name, "", extra);
        let (code, text) = run(&["motion", &f]);
        assert_eq!(code, 0, "{text}");
        for who in ["#queen", "#king"] {
            let line = text.lines().find(|l| l.trim().starts_with(who)).unwrap_or_else(|| panic!("{text}"));
            assert!(line.contains("0.0–3.0 s whole") && !line.contains("CUT") && !line.contains("BEHIND"), "{name}: {text}");
        }
        let (code, text) = run(&["check", &f]);
        assert!(code == 0 && !text.contains("cut-3d") && !text.contains("words-over-3d"), "{name}: {text}");
    }
    let (code, text) = run(&["check", &chess(&d, "typo", "", r##"<shot on="quen"/>"##)]);
    assert!(code != 0 && text.contains("#queen, #king"), "{text}");
    let (code, text) = run(&["check", &chess(&d, "side", "", r##"<shot clear="up 30%"/>"##)]);
    assert!(code != 0 && text.contains("top 30%"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn motion_and_check_name_the_3d_object_that_is_cut_or_behind_words() {
    let d = temp("cut3d");
    let cut = chess(&d, "cut", r##"camera="2.7 1.2 5" look="2.7 1.2 0" fov="40""##, "");
    let (_, text) = run(&["motion", &cut]);
    let line = |who: &str| text.lines().find(|l| l.trim().starts_with(who)).unwrap_or_else(|| panic!("{text}")).to_string();
    assert!(line("#king").contains("CUT by the left edge"), "{text}");
    assert!(line("#queen").contains("out of the picture"), "{text}");
    let (_, text) = run(&["check", &cut]);
    assert!(text.contains("cut-3d") && text.contains("#king is cut off by the left edge"), "{text}");
    let close = chess(&d, "close", r##"camera="1 1.4 3.4" look="1 1.4 0" fov="40""##, "");
    let (_, text) = run(&["motion", &close]);
    assert!(text.contains("BEHIND THE WORDS #say"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn world_pixel(dir: &std::path::Path, name: &str, world: &str, at: &str, x: u32, y: u32) -> [u8; 3] {
    let (f, png) = (dir.join(format!("{name}.html")), dir.join(format!("{name}-{at}.png")));
    std::fs::write(&f, format!(r##"<film width="320" height="320" fps="10"><scene duration="2s"><world camera="0 0 5" look="0 0 0" fov="40" background="#000000" {world}</world></scene></film>"##)).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    image::open(&png).unwrap().to_rgb8().get_pixel(x, y).0
}

const FULL: &str = r##"style="position:absolute; inset:0px">"##;

#[test]
fn a_group_moves_turns_and_fades_its_parts() {
    let d = temp("group3d");
    let world = format!(r##"{FULL}<group pos="0 {{t - 1}} 0" turn="0 0 90" opacity="{{min(1, 2 - t)}}"><group pos="1 0 0"><mesh shape="box" size="0.5" color="#ff0000"/></group></group>"##);
    let up = world_pixel(&d, "g", &world, "1.0", 160, 72);
    assert!(up[0] > 90 && up[1] < 60, "the turned part should be above the middle: {up:?}");
    let side = world_pixel(&d, "g", &world, "1.0", 248, 160);
    assert!(side[0] < 20, "nothing should be left at the unturned place: {side:?}");
    let low = world_pixel(&d, "g", &world, "0.0", 160, 160);
    assert!(low[0] > 90, "the group should have moved: {low:?}");
    let faint = world_pixel(&d, "g", &world, "1.8", 160, 2);
    let faded = (0..100).map(|y| world_pixel_of(&d, "g", "1.8", 160, y)[0]).max().unwrap();
    assert!(faded > 10 && faded < up[0], "the part should be fading: {faded} {faint:?}");
    let _ = std::fs::remove_dir_all(d);
}

fn world_pixel_of(dir: &std::path::Path, name: &str, at: &str, x: u32, y: u32) -> [u8; 3] {
    image::open(dir.join(format!("{name}-{at}.png"))).unwrap().to_rgb8().get_pixel(x, y).0
}

#[test]
fn a_size_formula_grows_a_shape_and_an_arc_is_part_of_a_ring() {
    let d = temp("arc3d");
    let bar = format!(r##"{FULL}<mesh shape="box" size="0.4 {{0.2 + t}} 0.4" color="#00ff00"/>"##);
    assert!(world_pixel(&d, "bar", &bar, "0.0", 160, 110)[1] < 20);
    assert!(world_pixel(&d, "bar", &bar, "1.5", 160, 110)[1] > 90);
    let arch = format!(r##"{FULL}<mesh shape="torus" arc="180" size="2" tube="0.15" color="#ff0000" turn="90 0 0"/>"##);
    assert!(world_pixel(&d, "arch", &arch, "0.0", 160, 85)[0] > 60, "the top of the arch");
    assert!(world_pixel(&d, "arch", &arch, "0.0", 160, 235)[0] < 20, "no bottom half");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_lamp_lights_what_is_near_it() {
    let d = temp("lamp3d");
    let scene = |lamp: &str| format!(r##"light="night" {FULL}<mesh shape="box" size="2" color="#ffffff"/>{lamp}"##);
    let dark = world_pixel(&d, "off", &scene(""), "0.5", 160, 160);
    let lit = world_pixel(&d, "on", &scene(r##"<light pos="0 0 2" color="#ff8000" power="2" reach="5"/>"##), "0.5", 160, 160);
    assert!(lit[0] > dark[0] + 40 && lit[0] > lit[2], "{dark:?} {lit:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn letters_from_overlapping_strokes_have_no_cracks() {
    let d = temp("letters3d");
    let world = format!(r##"{FULL}<text size="2.4" depth="0.2" color="#00ff00" edge="#ff0000" pos="0 -1.2 0">K</text>"##);
    world_pixel(&d, "k", &world, "0.0", 160, 160);
    let img = image::open(d.join("k-0.0.png")).unwrap().to_rgb8();
    let (mut green, mut red) = (0, 0);
    for p in img.pixels() {
        green += (p[1] > 90 && p[0] < 80) as usize;
        red += (p[0] > 60 && p[1] < 60) as usize;
    }
    assert!(green > 3000 && red * 12 < green, "green {green} red {red}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn surfaces_shapes_and_flames_draw() {
    let d = temp("surface3d");
    let spread = |name: &str| {
        let img = image::open(d.join(format!("{name}-0.5.png"))).unwrap().to_rgb8();
        let v: Vec<f64> = (130..190).flat_map(|y| (130..190).map(move |x| (x, y))).map(|(x, y)| img.get_pixel(x, y)[1] as f64).collect();
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
    };
    world_pixel(&d, "plain", &format!(r##"light="soft" {FULL}<mesh shape="box" size="2" color="#a87040"/>"##), "0.5", 160, 160);
    let plain = spread("plain");
    for s in ["wood", "stone", "marble", "brushed", "crust", "brick", "grass", "fabric", "rock"] {
        world_pixel(&d, s, &format!(r##"light="soft" {FULL}<mesh shape="box" size="2" color="#a87040" surface="{s}"/>"##), "0.5", 160, 160);
        assert!(spread(s) > plain + 0.4, "{s} should have a pattern: {} against {plain}", spread(s));
    }
    for (name, tag) in [("jar", r##"<mesh shape="lathe" profile="0 -1, 0.8 -1, 0.8 0.6, 0.3 1" color="#ff4040"/>"##), ("pill", r##"<mesh shape="capsule" size="1 2 1" color="#ff4040"/>"##), ("peak", r##"<mesh shape="mountain" size="3 2 3" pos="0 -1 0" color="#ff4040"/>"##), ("flag", r##"<mesh shape="flag" size="2 1.4" pos="-1 0 0" color="#ff4040"/>"##), ("fire", r##"<flame pos="0 -1 0" size="2"/>"##)] {
        let p = world_pixel(&d, name, &format!(r##"light="soft" {FULL}{tag}"##), "0.5", 160, 170);
        assert!(p[0] > 60 && p[0] > p[2], "{name}: {p:?}");
    }
    let f = d.join("bad.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10"><scene duration="1s"><world><mesh shape="box" surface="wod"/></world></scene></film>"##).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("wood, planks, stone"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_wide_table_on_the_floor_has_no_stripes() {
    let d = temp("acne3d");
    let world = r##"light="studio" style="position:absolute; inset:0px"><mesh shape="box" size="14 0.3 8" pos="0 -0.95 0" color="#a87040"/><mesh shape="plane" size="60 1 60" pos="0 -0.8 0" color="#2030a0"/>"##;
    world_pixel(&d, "table", world, "0.0", 160, 250);
    let img = image::open(d.join("table-0.0.png")).unwrap().to_rgb8();
    let worst = (200..310).flat_map(|y| (40..279).map(move |x| (x, y))).map(|(x, y)| (img.get_pixel(x, y)[0] as i32 - img.get_pixel(x + 1, y)[0] as i32).abs()).max().unwrap();
    assert!(worst < 6, "the bare table should be even, neighbours differ by {worst}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn ready_3d_objects_are_drawn_and_their_joints_move() {
    let d = temp("solids");
    let (code, all) = run(&["things", "3d"]);
    assert_eq!(code, 0, "{all}");
    let line = all.lines().find(|l| l.contains("chess-queen")).unwrap();
    let bare: String = line.split('(').enumerate().map(|(i, p)| if i == 0 { p } else { p.split_once(')').unwrap().1 }).collect();
    let names: Vec<&str> = bare.split(", ").map(str::trim).collect();
    assert!(names.len() >= 80, "{} objects", names.len());
    let film = |inside: &str| format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"1s\" style=\"padding:0px\"><world light=\"soft\" style=\"position:absolute; inset:0px\">{inside}<shot/></world></scene></film>");
    let f = d.join("f.html");
    let every: String = names.iter().enumerate().map(|(i, n)| format!("<thing name=\"{n}\" id=\"o{i}\" pos=\"{} 0 {}\"/>", i % 10 * 5, i / 10 * 5)).collect();
    std::fs::write(&f, film(&every)).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("0 errors"), "{text}");
    let shot = |inside: &str| -> Vec<u8> {
        std::fs::write(&f, film(inside)).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    assert!(shot("<thing name=\"laptop\" open=\"0\"/>") != shot("<thing name=\"laptop\" open=\"{t*2}\"/>"));
    assert!(shot("<thing name=\"scooter\"/>") != shot("<thing name=\"scooter\" colors=\"#ff0000\"/>"));
    assert!(shot("<thing name=\"gear\"/>") != shot("<thing name=\"gear\" spin=\"15\"/>"));
    assert!(shot("<mesh shape=\"pipe\" path=\"0 0 0, 0 1 0, 1 1 0\" tube=\"0.1\"/>") != shot("<mesh shape=\"leaf\" size=\"0.5 1 1.4\"/>"));
    std::fs::write(&f, film("<thing name=\"scoter\"/>")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("things 3d"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_uses_a_ready_3d_object_when_the_brief_names_one() {
    let d = temp("startsolid");
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    for (seen, name) in [("An electric scooter rides down a street.", "scooter"), ("A desk lamp bends over a book.", "desk-lamp"), ("The white queen takes the king.", "chess-queen")] {
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Drift\n- **Shape:** Wide (1920x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Go now\" / \"Drift\"\n- **Mood:** Fresh\n- **Colours:** Blue (#2b6fed), white (#ffffff), ink (#101828)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let film = std::fs::read_to_string(&f).unwrap();
        assert!(film.contains(&format!("<thing name=\"{name}\"")), "{seen}: {film}");
        assert!(run(&["check", f.to_str().unwrap()]).1.contains(" 0 errors"));
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_with_many_3d_scenes_draws_every_one() {
    let d = temp("many3d");
    let f = d.join("f.html");
    let scenes: String = (0..20).map(|i| format!("<scene duration=\"0.5s\" style=\"padding:0px\"><world light=\"soft\" background=\"#204060\" style=\"position:absolute; inset:0px\"><mesh shape=\"box\" size=\"1\" pos=\"{} 0 0\" color=\"#ff8000\"/></world></scene>", i as f64 * 0.01)).collect();
    std::fs::write(&f, format!("<film width=\"160\" height=\"160\" fps=\"10\"><style>film {{ background: #ffffff }}</style>{scenes}</film>")).unwrap();
    for at in ["0.2", "9.8"] {
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let p = *image::open(&png).unwrap().to_rgb8().get_pixel(4, 4);
        assert!(p[0] < 120, "the scene at {at} s is blank: {p:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn light_changes_during_a_scene() {
    let d = temp("mood");
    let f = d.join("f.html");
    let film = |moods: &str| format!("<film width=\"160\" height=\"160\" fps=\"10\"><scene duration=\"4s\" style=\"padding:0px\"><world light=\"day\" camera=\"0 1 6\" look=\"0 1.6 0\" style=\"position:absolute; inset:0px\">{moods}<mesh shape=\"box\" size=\"1\"/></world></scene></film>");
    let sky = |moods: &str, at: &str| {
        std::fs::write(&f, film(moods)).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let p = image::open(&png).unwrap().to_rgb8().get_pixel(6, 70).0;
        p.map(|c| c as i32)
    };
    let turn = "<mood at=\"1s\" over=\"2s\" light=\"golden\"/>";
    assert_eq!(sky("", "0.5"), sky(turn, "0.5"));
    let (day, half, late) = (sky("", "3.5"), sky(turn, "2"), sky(turn, "3.5"));
    assert!(day[2] > day[0] && late[0] > late[2] + 20, "{day:?} {late:?}");
    assert!(half[2] < day[2] && half[2] > late[2], "{day:?} {half:?} {late:?}");
    std::fs::write(&f, film(turn)).unwrap();
    let (_, text) = run(&["motion", f.to_str().unwrap()]);
    assert!(!text.contains("still 0.0–4.0"), "{text}");
    for (moods, says) in [("<mood light=\"golden\"/>", "needs at="), ("<mood at=\"1s\"/>", "what the light becomes"), ("<mood at=\"1s\" light=\"dusk\"/>", "is not a light")] {
        std::fs::write(&f, film(moods)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains(says), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_night_sky_has_stars_and_they_can_be_turned_off() {
    let d = temp("stars");
    let f = d.join("f.html");
    let bright = |extra: &str| {
        std::fs::write(&f, format!("<film width=\"640\" height=\"640\" fps=\"10\"><scene duration=\"1s\" style=\"padding:0px\"><world light=\"night\" {extra} camera=\"0 1 6\" look=\"0 4 0\" style=\"position:absolute; inset:0px\"><mesh shape=\"box\" size=\"0.1\"/></world></scene></film>")).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&png).unwrap().to_rgb8().pixels().filter(|p| p[0] > 110).count()
    };
    assert_eq!(bright("stars=\"0\""), 0);
    let (some, many) = (bright(""), bright("stars=\"3\""));
    assert!(some > 3 && many > some, "{some} {many}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_named_object_that_touches_the_words_is_warned() {
    let d = temp("named3d");
    let shot = chess(&d, "touch", "camera=\"0 1.2 4.4\" look=\"0 0.9 0\"", "");
    let (_, text) = run(&["check", &shot]);
    assert!(text.contains("words-over-3d"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_size_in_one_word_is_explained() {
    let d = temp("filmsize");
    let f = d.join("f.html");
    std::fs::write(&f, "<film size=\"1920x1080\"><scene duration=\"1s\"><h1>Hi</h1></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("width=\"1080\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_bar_over_a_3d_scene_is_warned_and_a_calm_wall_is_not() {
    let d = temp("bar3d");
    let f = d.join("f.html");
    let film = |world: &str, bar: &str| format!(r##"<film width="540" height="960" fps="10"><scene duration="2s" style="padding:0px"><world light="soft" camera="0 1.4 6" look="0 1.4 0" style="position:absolute; {world}"><mesh shape="plane" size="20 1 20" color="#cbb08a"/><mesh shape="box" size="9 5 0.1" pos="0 2.5 -2" color="#bfe0d2"/><mesh shape="box" size="1 1 1" pos="0 0.5 0" color="#e4572e"/></world>{bar}<h1 style="position:absolute; left:40px; right:40px; top:60px; margin:0; font-size:70px; color:#222">Crumbs? Gone.</h1></scene></film>"##);
    let full = "inset:0px";
    for (world, bar, warned) in [(full, "", false), (full, r##"<div style="position:absolute; left:0px; top:0px; width:540px; height:240px; background:#fff8ee"></div>"##, true), ("left:0px; top:260px; width:540px; height:700px", "", true)] {
        std::fs::write(&f, film(world, bar)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(text.contains("bar-over-3d"), warned, "{text}");
        assert!(!text.contains("words-over-3d"), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_ready_3d_object_explains_its_colours_and_joints() {
    let library = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/solids.txt")).unwrap();
    let library = format!("\n{library}");
    let mut names = vec![];
    for block in library.split("\n= ").skip(1) {
        let (name, also) = block.lines().next().unwrap().split_once('|').unwrap();
        let name = name.trim();
        let field = |key: &str| block.lines().find_map(|l| l.strip_prefix(key)).unwrap_or("").trim();
        let (note, colours) = (field("note:"), field("colors:").split_whitespace().count());
        assert!(also.split_whitespace().count() >= 3, "{name} has too few search words");
        assert!((1..=4).contains(&colours), "{name} has {colours} colours");
        assert!(["high", "wide", "across", "1 unit"].iter().any(|w| note.contains(w)), "{name}: the note gives no size");
        for joint in field("joints:").split_whitespace().map(|j| j.split_once('=').unwrap().0) {
            assert!(note.split(|c: char| !c.is_alphanumeric()).any(|w| w == joint), "{name}: the note does not explain {joint}");
            assert!(block.contains(&format!("@{joint}")), "{name}: {joint} moves nothing");
        }
        assert!(!names.contains(&name.to_string()), "{name} is there twice");
        names.push(name.to_string());
    }
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/GUIDE.md")).unwrap();
    assert!(guide.contains(&format!("lists {} finished objects", names.len())), "GUIDE.md does not say {}", names.len());
}

#[test]
fn product_objects_move_their_joints() {
    let d = temp("products");
    let f = d.join("f.html");
    let shot = |thing: &str| -> Vec<u8> {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\" fps=\"10\"><scene duration=\"1s\" style=\"padding:0px\"><world light=\"soft\" camera=\"1.4 2.6 6\" look=\"0 0.9 0\" style=\"position:absolute; inset:0px\"><thing name={thing}/></world></scene></film>")).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{thing}: {text}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    for (name, joint, from, to) in [
        ("takeaway-cup", "lid", "0", "1"), ("wineglass", "fill", "0.1", "0.9"), ("soda-can", "open", "0", "1"), ("sushi", "lift", "0", "1"), ("frying-pan", "flip", "0", "0.5"),
        ("dropper-bottle", "lift", "0", "1"), ("cream-jar", "open", "0", "1"), ("lipstick", "twist", "0", "1"), ("perfume", "open", "0", "1"), ("pump-bottle", "press", "0", "1"),
        ("spray-bottle", "spray", "0", "0.5"), ("washing-machine", "open", "0", "1"), ("pill-bottle", "open", "0", "1"), ("toothbrush", "paste", "0", "1"), ("blender", "fill", "0.1", "1"),
        ("espresso-machine", "pour", "0", "0.6"), ("yoga-mat", "unroll", "0", "1"), ("basketball", "spin", "0", "60"), ("tennis-racket", "hit", "0", "1"), ("pet-bowl", "fill", "0", "1"),
        ("dog", "look", "-40", "40"), ("turntable", "play", "0", "1"), ("microphone", "tilt", "-20", "40"), ("loudspeaker", "beat", "0", "1"), ("credit-card", "spin", "0", "60"),
        ("piggy-bank", "coin", "0", "1"), ("watering-can", "tilt", "0", "1"), ("sunflower", "grow", "0.2", "1"), ("drone", "spin", "0", "60"), ("game-controller", "play", "0", "0.25"),
        ("teddy-bear", "wave", "0", "1"), ("globe", "spin", "0", "90"), ("pizza", "slice", "0", "1"),
    ] {
        assert!(shot(&format!("\"{name}\" {joint}=\"{from}\"")) != shot(&format!("\"{name}\" {joint}=\"{to}\"")), "{name}: {joint} changes nothing");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn text_a_box_clips_on_purpose_is_no_error() {
    let d = temp("clips");
    let f = d.join("f.html");
    let check = |inner: &str| {
        std::fs::write(&f, format!(r#"<film width="1080" height="1080" fps="30"><style>@keyframes up {{ to {{ transform: translateY(-300px) }} }} .list {{ animation: up 1.8s 0.3s linear both }} .list p {{ margin: 0px; height: 100px; font-size: 60px }}</style><scene id="a" duration="2.6s" style="background: #fff; color: #000"><h2 style="position: absolute; left: 100px; top: 100px; margin: 0px; font-size: 90px">Orders today</h2>{inner}</scene></film>"#)).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let card = |inner: &str| format!(r#"<div id="box" style="position: absolute; left: 100px; top: 240px; width: 600px; height: 300px; background: #eee; overflow: hidden">{inner}</div>"#);
    let (code, text) = check(&card(r#"<p style="position: absolute; left: 20px; top: -40px; margin: 0; font-size: 60px">clipped on purpose</p>"#));
    assert!(code == 0 && !text.contains("overflow [") && !text.contains("error "), "{text}");
    let rows: String = ["One tea", "Two teas", "Three teas", "Four teas", "Five teas", "Six teas"].iter().map(|r| format!("<p>{r}</p>")).collect();
    let (code, text) = check(&card(&format!(r#"<div class="list">{rows}</div>"#)));
    assert!(code == 0 && !["cut-text", "overflow [", "overlap", "never-seen"].iter().any(|c| text.contains(c)), "{text}");
    let (code, text) = check(&card(r#"<h1 style="position: absolute; left: 20px; top: 20px; margin: 0; font-size: 110px; white-space: nowrap">Harbor Coffee</h1>"#));
    assert!(code == 1 && text.contains("error   cut-text") && text.contains("is cut by #box") && text.contains("Harbor Coffee"), "{text}");
    let (code, text) = check(&card(r#"<p style="position: absolute; left: 20px; top: -60px; margin: 0; font-size: 100px">Harbor</p>"#));
    assert!(code == 1 && text.contains("error   cut-text"), "{text}");
    let (code, text) = check(&card(r#"<p style="position: absolute; left: 450px; top: 60px; margin: 0; font-size: 50px; white-space: nowrap">Harbor Coffee</p>"#));
    assert!(code == 0 && text.contains("warning cut-text"), "{text}");
    let (code, text) = check(&card(r#"<p style="position: absolute; left: 450px; top: 60px; margin: 0; font-size: 50px; white-space: nowrap">Harbor Coffee</p>"#).replace("; overflow: hidden", ""));
    assert!(code == 1 && text.contains("sticks out of #box"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cut_that_carries_an_object_over_is_no_hard_cut() {
    let d = temp("carried");
    let f = d.join("f.html");
    let check = |a: &str, b: &str| {
        std::fs::write(&f, format!(r#"<film width="1080" height="1080" fps="30"><scene id="a" duration="2s" style="background: #000; color: #fff"><div {a} style="position: absolute; left: 100px; top: 300px; width: 600px; height: 300px; background: #fff"></div><h1>Hello there</h1></scene><scene id="b" duration="2s" style="background: #fff; color: #000"><div {b} style="position: absolute; left: 200px; top: 400px; width: 600px; height: 300px; background: #ddd"></div><h1>Next one</h1></scene></film>"#)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = check(r#"join="box""#, r#"join="box""#);
    assert!(!text.contains("hard-cut") && !text.contains("join="), "{text}");
    assert!(check("", "").contains("hard-cut"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn faint_words_are_called_faint_not_missing() {
    let d = temp("faint");
    let f = d.join("f.html");
    let check = |style: &str| {
        std::fs::write(&f, format!(r#"<film width="1080" height="1080" fps="30"><style>@keyframes dim {{ from {{ opacity: 0.45; filter: blur(8px) }} }}</style><scene id="a" duration="2s" style="background: #000; color: #fff"><h1 style="font-size: 120px">Hello</h1><p id="line" style="font-size: 70px; {style}">A faint line</p></scene></film>"#)).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let (code, text) = check("opacity: 0.35; animation: dim 1.5s both");
    assert!(code == 1 && text.contains("too-faint [a at 0.00s") && text.contains("never above 0.45 (at 0.0 s), and words need at least 0.50") && !text.contains("never visible"), "{text}");
    let (_, text) = check("opacity: 0");
    assert!(text.contains("never-seen") && text.contains("is never visible") && !text.contains("too-faint"), "{text}");
    assert_eq!(check("opacity: 0.55").0, 0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_logo_can_be_an_svg_file() {
    let d = temp("svg-logo");
    let (f, png) = (d.join("f.html"), d.join("a.png"));
    let film = |img: &str| std::fs::write(&f, format!(r##"<film width="400" height="400" fps="30"><style>.st0 {{ fill: #00ff00 }} path {{ fill: #00ff00 }}</style><scene id="a" duration="1s" style="background: #ffffff; color: #0000ff">{img}</scene></film>"##)).unwrap();
    let place = "position: absolute; left: 100px; top: 100px; width: 200px";
    let show = |svg: &str, style: &str| {
        std::fs::write(d.join("logo.svg"), svg).unwrap();
        film(&format!(r#"<img src="logo.svg" style="{place}; {style}">"#));
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}\n{svg}");
        image::open(&png).unwrap().to_rgb8()
    };
    let near = |a: &image::RgbImage, x: u32, y: u32, c: [u8; 3]| {
        let p = a.get_pixel(x, y).0;
        assert!(p.iter().zip(c).all(|(a, b)| a.abs_diff(b) < 12), "{x},{y}: {p:?} is not {c:?}");
    };
    let (red, white, blue, green) = ([255, 0, 0], [255, 255, 255], [0, 0, 255], [0, 255, 0]);
    let exported = r##"<?xml version="1.0" encoding="utf-8"?><!-- Made by a design tool --><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd"><svg version="1.1" id="Layer_1" xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100%" viewBox="0 0 100 50" xml:space="preserve"><metadata><rdf:RDF>x</rdf:RDF></metadata><sodipodi:namedview id="base"/><style type="text/css">.st0{fill:#FF0000;fill-rule:evenodd;clip-rule:evenodd;} .st1{fill:url(#g);}</style><linearGradient id="h"><stop offset="0" style="stop-color:#0000FF"/><stop offset="1" style="stop-color:#0000FF"/></linearGradient><linearGradient id="g" xlink:href="#h" gradientUnits="userSpaceOnUse" x1="50" y1="0" x2="100" y2="0"/><path class="st0" d="M0 0H50V50H0Z M15 15H35V35H15Z"/><g transform="translate(50 0)"><rect class="st1" width="50" height="50"/></g></svg>"##;
    let a = show(exported, "");
    near(&a, 110, 110, red);
    near(&a, 150, 150, white);
    near(&a, 250, 150, blue);
    near(&a, 250, 220, white);
    let a = show(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M0 0h5v10h-5z" fill="currentColor"/><clipPath id="c"><rect x="5" y="0" width="5" height="5"/></clipPath><g clip-path="url(#c)"><rect width="100%" height="100%" fill="#f00"/></g></svg>"##, "");
    near(&a, 120, 280, blue);
    near(&a, 280, 120, red);
    near(&a, 280, 280, white);
    let a = show(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 10 10"><defs><symbol id="s" viewBox="0 0 1 1"><rect width="1" height="1"/></symbol></defs><use xlink:href="#s" width="5" height="5" fill="#f00"/><polygon points="5,5 10,5 10,10 5,10" style="fill:#0000ff"/><path d="M1 8H4" stroke="#f00" stroke-width="2"/></svg>"##, "");
    near(&a, 120, 120, red);
    near(&a, 280, 280, blue);
    near(&a, 280, 120, white);
    near(&a, 150, 260, red);
    let wide = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#f00"/><rect x="10" width="10" height="10" fill="#00f"/><rect x="-50" y="-50" width="45" height="45" fill="#0f0"/></svg>"##;
    let a = show(wide, "height: 200px; object-fit: contain");
    near(&a, 110, 200, red);
    near(&a, 200, 120, white);
    near(&a, 40, 90, white);
    let a = show(wide, "height: 200px; object-fit: cover");
    near(&a, 110, 110, red);
    near(&a, 290, 290, blue);
    let _ = green;
    film(r#"<img id="mark" src="logo.svg" style="width: 200px; animation: rise 0.5s both">"#);
    let told = run(&["motion", f.to_str().unwrap()]).1;
    assert!(told.contains("#mark") && !told.contains("\u{203a}"), "{told}");
    for (inner, what) in [
        (r##"<marker id="f"/><path marker-end="url(#f)" d="M0 0h5"/>"##, "markers"),
        (r##"<image href="data:image/png;base64,AAAA" width="5" height="5"/>"##, "a picture inside the SVG"),
        (r##"<defs><pattern id="p"><rect width="1" height="1"/></pattern></defs><rect fill="url(#p)" width="5" height="5"/>"##, "<pattern>"),
        (r##"<mask id="m"><rect width="5" height="5" fill="#888"/></mask><rect mask="url(#m)" width="5" height="5"/>"##, "a mask that fades"),
        (r##"<rect width="5" height="5"><animate attributeName="x" to="5" dur="1s"/></rect>"##, "SVG animation"),
        (r##"<foreignObject width="5" height="5"><p>Hi</p></foreignObject>"##, "<foreignObject>"),
        (r##"<g id="a"><use href="#a"/><use href="#a"/></g>"##, "too heavy"),
        ("", "shows nothing"),
    ] {
        std::fs::write(d.join("logo.svg"), format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inner}</svg>"#)).unwrap();
        film(r#"<img src="logo.svg" style="width: 200px">"#);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 1 && text.contains("logo.svg") && text.contains(what), "{what}: {text}");
    }
    film(r#"<img src="https://example.com/logo.svg" style="width: 200px">"#);
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("pictures must be local files"));
    std::fs::create_dir_all(d.join("in")).unwrap();
    std::fs::write(d.join("in/g.html"), r#"<film width="400" height="400"><scene duration="1s"><img src="../logo.svg"></scene></film>"#).unwrap();
    assert!(run(&["check", d.join("in/g.html").to_str().unwrap()]).1.contains("outside the film's folder"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_3d_format_is_told_too() {
    let main = run(&["schema"]).1;
    let v: serde_json::Value = serde_json::from_str(&main).unwrap();
    assert!(main.trim_end().chars().count() < 3400 && v["world"].as_str().unwrap().contains("postyframes schema 3d"), "{main}");
    let (code, text) = run(&["schema", "3d"]);
    assert!(code == 0 && text.trim_end().chars().count() < 4200, "{} {text}", text.chars().count());
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v["mesh"]["surface"].as_array().unwrap().iter().any(|s| s == "planks"));
    let known: std::collections::HashSet<&str> = text.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    let words = "mesh thing model text skin group light flame particles shot mood let box sphere cylinder capsule cone torus plane wedge pyramid lathe pipe leaf cut mountain flag sea day golden studio soft night sun sunlight sky ground background haze stars spot camera look orbit fov shadows aa on angle height clear fill push at time still over name colors pos turn scale size round tube arc profile path sharp bend d seed snow wave wind length shore detail surface grain texture flat color shine metal opacity glow from to id src play speed depth edge font weight float power reach cone beam rate life spread grow gravity";
    let missing: Vec<&str> = words.split(' ').filter(|w| !known.contains(w)).collect();
    assert!(missing.is_empty(), "{missing:?}");
    let (code, text) = run(&["schema", "2d"]);
    assert!(code != 0 && text.contains("postyframes schema 3d"), "{text}");
    let ask = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"schema","arguments":{"part":"3d"}}}"#;
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), format!("{ask}\n").as_bytes()).unwrap();
    let said = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    assert!(said.contains("mood") && said.contains("\"isError\":false"), "{said}");
}

#[test]
fn every_ready_place_draws_and_answers_to_its_attributes() {
    let d = temp("sets");
    let (code, all) = run(&["sets"]);
    assert_eq!(code, 0, "{all}");
    assert_eq!(run(&["things", "sets"]).1, all);
    let names: Vec<&str> = all.lines().filter_map(|l| l.split_once(" (light=").map(|x| x.0)).collect();
    assert!(names.len() >= 12, "{names:?}");
    let f = d.join("f.html");
    let film = |light: &str, inside: &str| format!("<film width=\"240\" height=\"240\" fps=\"30\"><scene duration=\"2s\" style=\"padding:0px\"><world light=\"{light}\" fov=\"34\" style=\"position:absolute; inset:0px\">{inside}<thing name=\"suitcase\" id=\"it\"/><shot on=\"it\" angle=\"15\" height=\"8\" fill=\"0.6\" clear=\"top 30%\"/></world></scene></film>");
    let shot = |light: &str, inside: &str, at: &str| -> Vec<u8> {
        std::fs::write(&f, film(light, inside)).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{inside}: {text}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    let mut seen: Vec<Vec<u8>> = vec![];
    for n in &names {
        let about = run(&["sets", n]).1;
        assert!(about.contains("colors=") && about.contains("Free for the product") && about.contains("<shot"), "{about}");
        let png = shot("day", &format!("<set name=\"{n}\"/>"), "0.5");
        assert!(!seen.contains(&png), "{n} looks like another place");
        seen.push(png);
    }
    let meadow = shot("day", "<set name=\"meadow\"/>", "0.5");
    assert!(meadow != shot("day", "<set name=\"meadow\" seed=\"5\"/>", "0.5"));
    assert!(meadow != shot("day", "<set name=\"meadow\" colors=\"#c9b04a\"/>", "0.5"));
    assert!(meadow != shot("day", "<set name=\"meadow\"/>", "1.5"));
    let still = "<set name=\"meadow\" wind=\"0\"/>";
    assert!(shot("day", still, "0.5") == shot("day", still, "1.5"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_lamps_of_a_place_follow_the_light_and_its_moods() {
    let d = temp("setlamps");
    let f = d.join("f.html");
    let mean = |world: &str, set: &str, at: &str| -> f64 {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\" fps=\"30\"><scene duration=\"3s\" style=\"padding:0px\"><world light=\"{world}\" style=\"position:absolute; inset:0px\"><set name=\"terrace\" {set}/><mood at=\"1s\" over=\"1s\" light=\"night\"/><shot/></world></scene></film>")).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let raw = image::open(&png).unwrap().to_rgb8().into_raw();
        raw.iter().map(|v| *v as f64).sum::<f64>() / raw.len() as f64
    };
    assert!(mean("night", "", "0.5") > mean("night", "light=\"0\"", "0.5") + 2.0);
    assert!((mean("day", "", "0.5") - mean("day", "light=\"0\"", "0.5")).abs() < 0.01);
    assert!(mean("day", "", "2.5") > mean("day", "light=\"0\"", "2.5") + 2.0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_wrong_place_gets_help_and_a_place_is_no_object() {
    let d = temp("setwrong");
    let f = d.join("f.html");
    let check = |inside: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"1s\" style=\"padding:0px\">{inside}</scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let world = |inside: &str| format!("<world light=\"day\" style=\"position:absolute; inset:0px\">{inside}</world>");
    assert!(check(&world("<set name=\"medow\"/>")).1.contains("meadow"));
    assert!(check(&world("<set name=\"meadow\" lamp=\"1\"/>")).1.contains("no lamp="));
    assert!(check("<set name=\"meadow\"/>").1.contains("inside a <world>"));
    let (_, text) = check(&format!("{}<h1 style=\"position:absolute; left:10px; top:10px; font-size:30px; color:#101010\">Out there</h1>", world("<set name=\"meadow\"/><thing name=\"tent\" id=\"tent\"/><shot on=\"tent\" fill=\"0.7\" clear=\"top 35%\"/>")));
    assert!(text.contains("0 errors") && !text.contains("words-over-3d") && !text.contains("cut-3d"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_puts_the_object_in_the_place_the_brief_describes() {
    let d = temp("startset");
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    for (seen, set) in [("A tent stands in a meadow with hills.", "meadow"), ("A cup on a kitchen counter.", "kitchen"), ("A surfboard on the beach.", "beach"), ("A telescope on a rooftop at night.", "terrace"), ("A gold trophy turns slowly.", "stage"), ("A gold trophy turns slowly on a plain background.", "")] {
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Drift\n- **Shape:** Tall (1080x1920). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Go now\" / \"Drift\"\n- **Mood:** Fresh\n- **Colours:** Blue (#2b6fed), white (#ffffff), ink (#101828)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let film = std::fs::read_to_string(&f).unwrap();
        assert!(if set.is_empty() { !film.contains("<set ") } else { film.contains(&format!("<set name=\"{set}\"")) && !film.replace("shape=\"plane\" size=\"160 1 70\" pos=\"0 -0.02", "").contains("shape=\"plane\"") }, "{seen}: {film}");
        assert!(run(&["check", f.to_str().unwrap()]).1.contains(" 0 errors"));
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_shot_with_a_move_travels_and_keeps_its_objects_whole() {
    let d = temp("moves3d");
    for name in ["approach", "orbit", "rise", "lower", "fly-over", "follow", "reveal", "handover"] {
        let f = chess(&d, name, "", &format!(r##"<shot on="queen king" move="{name}" clear="top 30%"/>"##));
        let (code, text) = run(&["motion", &f]);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("3D camera: moves the whole time") && text.contains("Main object #queen"), "{name}: {text}");
        let line = |who: &str| text.lines().find(|l| l.trim().starts_with(who)).unwrap_or_else(|| panic!("{text}")).to_string();
        let whole = if ["reveal", "handover"].contains(&name) { vec!["#queen"] } else { vec!["#queen", "#king"] };
        for who in whole {
            assert!(line(who).contains("0.0–") && (name == "handover" || line(who).contains("0.0–3.0 s whole")), "{name}: {text}");
        }
    }
    let (code, text) = run(&["check", &chess(&d, "wrong", "", r##"<shot on="queen" move="dolly"/>"##)]);
    assert!(code != 0 && text.contains("approach, orbit"), "{text}");
    let (code, text) = run(&["check", &chess(&d, "alone", "", r##"<shot on="queen" move="handover"/>"##)]);
    assert!(code != 0 && text.contains("two or more ids"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn check_names_a_still_camera_and_a_small_or_cut_main_object() {
    let d = temp("lens3d");
    let f = d.join("f.html");
    let codes = |world: &str, inside: &str| {
        std::fs::write(&f, format!(r##"<film width="360" height="360" fps="10"><scene duration="7s" style="padding:0px"><world {world} background="#101010" style="position:absolute; inset:0px"><mesh shape="plane" size="40 1 40" color="#334433"/><mesh id="ball" shape="box" size="1" color="#ff0000" {inside}</world></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let far = codes(r##"camera="0 2 16" look="0 0.5 0""##, r##"pos="{ramp(t, 1, 6)} 0.5 0"/>"##);
    assert!(far.contains("still-start") && far.contains("still-camera") && far.contains("small-3d") && far.contains("#ball takes only"), "{far}");
    let cut = codes(r##"camera="{2 - 0.2*t} 1 5" look="{2 - 0.2*t} 0.6 0" fov="40""##, r##"pos="{-0.1 + ramp(t, 0, 2) - 2*ramp(t, 4, 5)} 0.5 0"/>"##);
    assert!(cut.contains("cut-start") && cut.contains("cut-close") && !cut.contains("still-camera"), "{cut}");
    let gone = codes("", r##"pos="{ramp(t, -0.5, 2)} 0.5 0"/><mesh id="post" shape="box" size="1 2 1" pos="14 1 0"/><shot on="ball" move="follow"/><shot at="2s" on="ball" move="orbit"/><shot at="4s" on="post" move="orbit"/>"##);
    assert!(gone.contains("#ball is out of the picture at the close") && !gone.contains("cut-start"), "{gone}");
    let good = codes("", r##"pos="{ramp(t, -0.5, 2)} 0.5 0"/><shot on="ball" move="follow"/>"##);
    for code in ["still-start", "still-camera", "small-3d", "cut-start", "cut-close"] {
        assert!(!good.contains(code), "{good}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_drafts_the_whole_3d_film_of_a_brief() {
    let d = temp("draft3d");
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    let films = [
        ("Bluebird (camping stove shop)", "Tall (1080x1920)", "A campfire catches light on a small clearing with pine trees at dusk. A tent rises and stands up. A lantern beside the tent switches on. The camera circles slowly and stops for the close.", vec!["name=\"tent\"", "name=\"campfire\"", "id=\"lantern\"", "<set name=\"forest\"", "light=\"night\"", "move=\"orbit\""]),
        ("Harrow (city homes)", "Wide (1920x1080)", "Two houses stand on a green hill. The light goes from day to evening, and the windows of the houses switch on one after another. The camera rises and holds for the close.", vec!["name=\"house\"", "id=\"house2\"", "<mood at=", "light_on2", "move=\"rise\""]),
        ("Trundle (cabin suitcase)", "Square (1080x1080)", "A suitcase rolls in from the side and stops. Its handle slides up. The camera comes down for the close.", vec!["name=\"suitcase\"", "come_in", "handle=", "move=\"lower\""]),
    ];
    for (head, shape, seen, wants) in films {
        std::fs::write(&b, format!("# One 3D film\n\n## 1. {head}\n- **Shape:** {shape}. **Length:** 9 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"{}\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** {seen}\n", head.split(' ').next().unwrap())).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let film = std::fs::read_to_string(&f).unwrap();
        for want in wants {
            assert!(film.contains(want), "{want}: {film}");
        }
        assert!(film.contains("<set name=\""), "{film}");
        assert_eq!(film.matches("<shot ").count(), film.matches(" move=\"").count(), "{film}");
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        for code in ["still-start", "still-camera", "cut-start", "cut-close", "frame-zero", "first-frame"] {
            assert!(!text.contains(code), "{code}: {text}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_plugin_and_the_registry_entry_have_the_version_of_the_program() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let read = |f: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(root.join(f)).unwrap()).unwrap();
    for f in [".claude-plugin/plugin.json", "server.json", "plugin.json", "gemini-extension.json"] {
        assert_eq!(read(f)["version"], env!("CARGO_PKG_VERSION"), "{f}");
    }
    assert_eq!(read(".claude-plugin/marketplace.json")["plugins"][0]["name"], read(".claude-plugin/plugin.json")["name"]);
    assert!(read("server.json")["description"].as_str().unwrap().len() <= 100);
    assert_eq!(read("server.json")["packages"][0]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(read("server.json")["name"], read("npm/postyframes/package.json")["mcpName"]);
}

#[cfg(unix)]
fn script(file: &std::path::Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(file, text).unwrap();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]

#[test]
fn install_checks_the_download_and_changes_nothing_when_it_is_wrong() {
    let d = temp("install");
    let (tools, pack, home) = (d.join("tools"), d.join("pack"), d.join("my films"));
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::create_dir_all(&pack).unwrap();
    script(&pack.join("postyframes"), "#!/bin/sh\necho \"postyframes test $1\"\n");
    std::fs::write(pack.join("postyframes.wasm"), "wasm").unwrap();
    assert!(Command::new("tar").arg("-czf").arg(d.join("pack.tar.gz")).arg("-C").arg(&pack).arg(".").status().unwrap().success());
    script(&tools.join("uname"), "#!/bin/sh\n[ \"$1\" = -s ] && echo \"${SYSTEM:-Linux}\" || echo x86_64\n");
    script(
        &tools.join("curl"),
        r#"#!/bin/sh
while [ $# -gt 1 ]; do
  if [ "$1" = -o ]; then out=$2; shift; fi
  shift
done
echo "$1" >> "$FAKE/asked"
case "$1" in
  */releases/latest) printf %s "https://github.com/xhusnain/postyframes/releases/tag/$RELEASE" ;;
  *.sha256)
    if [ "$SUM" = none ]; then printf 404; exit 0; fi
    if [ "$SUM" = right ]; then (sha256sum "$FAKE/pack.tar.gz" 2>/dev/null || shasum -a 256 "$FAKE/pack.tar.gz") > "$out"; else echo "$SUM  file" > "$out"; fi
    printf 200 ;;
  *) cp "$FAKE/pack.tar.gz" "$out" ;;
esac
"#,
    );
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    let install = |release: &str, sum: &str, system: &str| {
        let out = Command::new("sh").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh")).envs([("PATH", path.as_str()), ("RELEASE", release), ("SUM", sum), ("SYSTEM", system)]).env("FAKE", &d).env("PF_HOME", &home).output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    for (release, sum, system, words) in [("v1.0.0", "0000", "Linux", "the release says 0000"), ("v0.9.23", "none", "Linux", "has no checksum"), ("v0.10.0", "none", "Linux", "has no checksum"), ("v1.0.0", "right", "FreeBSD", "no ready program for FreeBSD")] {
        let (ok, text) = install(release, sum, system);
        assert!(!ok && text.contains(words) && !home.exists(), "{release} {sum}: {text}");
    }
    for (release, sum, words) in [("v0.9.22", "none", "could not be checked"), ("v1.0.0", "right", "checksum is right"), ("v1.0.0", "right", "checksum is right")] {
        let (ok, text) = install(release, sum, "Linux");
        assert!(ok && text.contains(words) && text.contains("export PATH=") && text.contains("postyframes test version"), "{release} {sum}: {text}");
        let mut files: Vec<_> = std::fs::read_dir(&home).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        files.sort();
        assert_eq!(files, ["postyframes", "postyframes.wasm"]);
    }
    assert!(std::fs::read_to_string(d.join("asked")).unwrap().contains("/download/v1.0.0/postyframes-v1.0.0-linux-x64.tar.gz\n"));
    let server = Command::new("sh").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/mcp.sh")).env("PF_HOME", &home).output().unwrap();
    assert_eq!(String::from_utf8(server.stdout).unwrap(), "postyframes test mcp\n");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_glowing_mesh_lights_its_surroundings_in_the_colour_it_has_now() {
    let d = temp("glow-tint");
    let scene = |color: &str| format!(r##"light="night" {FULL}<mesh shape="box" size="4 4 0.2" pos="0 0 -1" color="#999999"/><mesh shape="sphere" size="0.6" glow color="{color}"/>"##);
    let mixed = scene("#ff0000 #00ff00 {ramp(t, 0.5, 1)}");
    let near = |name: &str, world: &str, at: &str| world_pixel(&d, name, world, at, 160, 105);
    let (before, after) = (near("mixed", &mixed, "0.0"), near("mixed", &mixed, "1.5"));
    assert_eq!(before, near("red", &scene("#ff0000"), "0.0"));
    assert_eq!(after, near("green", &scene("#00ff00"), "1.5"));
    assert!(before[0] > before[1] + 40 && after[1] > after[0] + 40, "{before:?} {after:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_formula_moves_the_sun_a_leaf_and_a_flag() {
    let d = temp("live3d");
    let shot = |name: &str, world: &str, at: &str| {
        world_pixel(&d, name, world, at, 0, 0);
        image::open(d.join(format!("{name}-{at}.png"))).unwrap().to_rgb8().into_raw()
    };
    let floor = r##"<mesh shape="box" size="1" color="#999999"/>"##;
    for (name, live, start, end) in [
        ("sun", format!(r##"sun="{{t*2 - 1}} 1 1" {FULL}{floor}"##), format!(r##"sun="-1 1 1" {FULL}{floor}"##), format!(r##"sun="2 1 1" {FULL}{floor}"##)),
        ("spot", format!(r##"spot="{{0.5 + t}}" {FULL}{floor}"##), format!(r##"spot="0.5" {FULL}{floor}"##), format!(r##"spot="2" {FULL}{floor}"##)),
        ("haze", format!(r##"haze="{{4 + t*8}}" {FULL}{floor}"##), format!(r##"haze="4" {FULL}{floor}"##), format!(r##"haze="16" {FULL}{floor}"##)),
        ("mood", format!(r##"sun="-1 1 1" {FULL}{floor}<mood at="0.5s" over="0.5s" sun="{{t*2 - 1}} 1 1"/>"##), format!(r##"sun="-1 1 1" {FULL}{floor}"##), format!(r##"sun="2 1 1" {FULL}{floor}"##)),
        ("leaf", format!(r##"{FULL}<mesh shape="leaf" size="1 1 2" turn="60 0 0" bend="{{t/2}}"/>"##), format!(r##"{FULL}<mesh shape="leaf" size="1 1 2" turn="60 0 0" bend="0"/>"##), format!(r##"{FULL}<mesh shape="leaf" size="1 1 2" turn="60 0 0" bend="0.75"/>"##)),
        ("flag", format!(r##"{FULL}<mesh shape="flag" size="2 1" wind="0" turn="0 40 0" wave="{{t/3}}"/>"##), format!(r##"{FULL}<mesh shape="flag" size="2 1" wind="0" turn="0 40 0" wave="0"/>"##), format!(r##"{FULL}<mesh shape="flag" size="2 1" wind="0" turn="0 40 0" wave="0.5"/>"##)),
    ] {
        let (a, b) = (shot(name, &live, "0.0"), shot(name, &live, "1.5"));
        assert!(a != b, "{name} does not move");
        assert!(a == shot(&format!("{name}-a"), &start, "0.0"), "{name} at the start");
        assert!(b == shot(&format!("{name}-b"), &end, "1.5"), "{name} later");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn nothing_in_3d_is_ignored_without_a_word() {
    let d = temp("known3d");
    let f = d.join("f.html");
    let check = |world: &str, inside: &str| {
        std::fs::write(&f, format!("<film width=\"160\" height=\"160\" fps=\"10\"><scene duration=\"1s\"><world {world} style=\"position:absolute; inset:0px\"><mesh id=\"one\"/>{inside}</world></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    for (inside, want) in [
        (r#"<mesh shape="sphere" detail="{t*9}"/>"#, "detail takes a plain number, not a formula"),
        (r#"<mesh shape="mountain" seed="{t}"/>"#, "seed takes a plain number"),
        (r#"<mesh shape="grass" n="{t*9}"/>"#, "n takes a plain number"),
        (r#"<mesh shine="{t}"/>"#, "shine takes a plain number"),
        (r#"<mesh glow="{t}"/>"#, "glow takes no formula"),
        (r#"<mesh glow="false"/>"#, "still switches glow on"),
        (r#"<mesh from="{t}"/>"#, "from takes a plain time"),
        (r#"<mesh from="soon"/>"#, "not a time in seconds"),
        (r#"<mesh shadow="none"/>"#, "takes only shadow=\"off\""),
        (r#"<mesh size="1 wide 1"/>"#, "\"wide\" is not a number"),
        (r#"<mesh shape="sphere" detail="many"/>"#, "not a whole number"),
        (r#"<mesh rotation="0 9 0"/>"#, "The closest one that works is turn"),
        (r#"<mesh colour="red"/>"#, "The closest one that works is color"),
        (r##"<thing name="cup" color="#ff0000"/>"##, "The closest one that works is colors"),
        (r#"<thing name="cup" shine="1"/>"#, "has no shine=, so it does nothing here"),
        (r#"<thing name="cup" scale=2/>"#, "a value needs quotes"),
        (r#"<thing name="desk-lamp" amr="{t}"/>"#, "The closest one that works is arm"),
        (r##"<group color="#ff0000"><mesh/></group>"##, "<group> has no color"),
        (r#"<set name="meadow" wnd="0"/>"#, "The closest one that works is wind"),
        (r#"<light pos="0 1 0" intensity="2"/>"#, "The closest one that works is power"),
        (r#"<light pos="0 1 0" to="2s"/>"#, "to is the point it shines at"),
        (r#"<light pos="0 1 0" color="{t}"/>"#, "color takes a plain colour"),
        (r#"<flame size="{t}"/>"#, "size takes a plain number, not a formula. To grow or shrink it use scale"),
        (r#"<particles life="{t*9}"/>"#, "life takes a plain number"),
        (r#"<particles speed="{t}"/>"#, "three numbers in units a second"),
        (r#"<text wieght="700">Hi</text>"#, "The closest one that works is weight"),
        (r#"<shot fill="{t}"/>"#, "fill takes a plain number"),
        (r#"<shot agnle="20"/>"#, "The closest one that works is angle"),
        (r#"<mood at="0.5s" light="night" duration="1s"/>"#, "The closest one that works is over"),
        (r#"<mesh><skin widht="64"><p>Hi</p></skin></mesh>"#, "The closest one that works is width"),
    ] {
        let (code, text) = check("", inside);
        assert!(code != 0 && text.contains(want), "{inside} should say {want}\n{text}");
    }
    for (world, want) in [("fof=\"30\"", "The closest one that works is fov"), ("ground=\"{t}\"", "use <mood"), ("shadows=\"none\"", "takes only shadows=\"off\"")] {
        let (code, text) = check(world, "");
        assert!(code != 0 && text.contains(want), "{world} should say {want}\n{text}");
    }
    for (inside, want) in [
        (r#"<mesh shape="box" detail="20"/>"#, "does nothing on shape=\"box\". It works on sphere"),
        (r#"<mesh shape="sphere" detail="4"/>"#, "is drawn as 8"),
        (r#"<mesh grain="2"/>"#, "grain does nothing without a surface"),
        (r#"<mesh shape="sphere" thin/>"#, "this sphere is a thick body"),
        (r#"<mesh light="off"/>"#, "light does nothing without glow"),
        (r#"<mesh shape="lathe" profile="0 0, 1 0, 1 1" size="1 2 1"/>"#, "takes only the first number"),
    ] {
        let (code, text) = check("", inside);
        assert!(code == 0 && text.contains("no-effect") && text.contains(want) && text.contains("frames checked"), "{inside} should warn {want}\n{text}");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", d.join("f.png").to_str().unwrap()]).0, 0, "{inside} should still be drawn");
    }
    let (code, text) = check("camera=\"0 1 5\"", "<shot/>");
    assert!(code == 0 && text.contains("camera does nothing when there is a <shot>"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_works_in_3d_is_not_refused() {
    let d = temp("known3d-good");
    let f = d.join("f.html");
    let own = r#"id="it" class="big" style="color: red" data-part="x" at="0.2s""#;
    let inside = format!(r##"<let up="ramp(t, 0, 1)"/>
<set name="meadow" {} wind="{{up}}" seed="3"/><thing name="desk-lamp" {own} arm="{{t > 0.5 ? 40 : 0}}" power="{{up}}" float/>
<group id="g" float pos="0 {{up}} 0" opacity="{{up}}" shadow="off"><mesh shape="box" round="0.1" size="1 {{up}} 1" glow="true" light="off" color="#fff #f00 {{up}}"/></group>
<mesh shape="plane" surface="water" length="2" shore/><mesh shape="grass" size="6 0.4 6" n="40" clear="1" tones="#3a3" sway="{{up}}" seed="2"/>
<mesh shape="mountain" snow="0.6" grain="2" detail="40"/><text font="Inter" weight="700" edge="#333">Hi</text>
<light pos="0 {{up}} 0" to="0 0 {{up}}" cone="{{40*up}}" beam="{{up}}" power="{{up}}" reach="{{3*up}}"/><flame power="{{up}}" scale="{{up}}"/>
<particles rate="20" life="1s" speed="0 1 0" seed="4" from="0.1s" to="0.9s"/><mood at="0.4s" over="0.3s" light="night" sun="1 {{1 + up}} 1"/>
<shot on="it" at="0s" time="0" angle="{{9*t}}" height="{{9 + t}}" clear="top 30%" push="1.1" still/>"##, own.replace("it", "place"));
    std::fs::write(&f, format!("<film width=\"160\" height=\"160\" fps=\"10\"><scene duration=\"1s\"><world {} light=\"day\" sun=\"{{t}} 1 1\" haze=\"{{30 + t}}\" until=\"0.9s\" style=\"position:absolute; inset:0px\">{inside}</world></scene></film>", r#"id="w" class="c" data-k="1" at="0.1s""#)).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && !text.contains("no-effect"), "{text}");
    let list = |kind: &[&str]| run(kind).1;
    let things: Vec<String> = list(&["things", "3d"]).lines().nth(1).unwrap().split(',').filter_map(|w| w.split_whitespace().next()).filter(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '-')).map(str::to_string).filter(|n| run(&["things", "3d", n]).1.contains(&format!("<thing name=\"{n}\""))).collect();
    assert!(things.len() > 100, "{}", things.len());
    let sets: Vec<String> = list(&["sets"]).lines().filter_map(|l| l.split_once(" (light=").map(|x| x.0.to_string())).collect();
    for all in things.chunks(30).map(|c| c.iter().map(|n| format!("<thing name=\"{n}\"/>")).collect::<String>()).chain(sets.iter().map(|n| format!("<set name=\"{n}\"/>"))) {
        std::fs::write(&f, format!("<film width=\"64\" height=\"64\" fps=\"10\"><scene duration=\"0.2s\"><world light=\"day\" style=\"position:absolute; inset:0px\">{all}</world></scene></film>")).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && !text.contains("no-effect"), "{all}\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

fn world_still(d: &std::path::Path, name: &str, world: &str, body: &str) -> image::RgbaImage {
    let f = d.join(format!("{name}.html"));
    let png = d.join(format!("{name}.png"));
    std::fs::write(&f, format!(r##"<film width="480" height="480" fps="10"><scene duration="2s" style="padding:0px"><world camera="0 1.6 6" look="0 0.6 0" {world} style="position:absolute; inset:0px">{body}</world></scene></film>"##)).unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    image::open(&png).unwrap().to_rgba8()
}

fn light_of(p: &image::Rgba<u8>) -> i32 {
    p.0[..3].iter().map(|v| *v as i32).sum()
}

#[test]
fn things_darken_the_ground_they_stand_on_and_the_background_keeps_its_colour() {
    let d = temp("contact");
    let floor = r##"<mesh shape="plane" size="30 1 30" color="#e8e0d0"/>"##;
    let world = r##"light="soft" shadows="off" background="#ff6a3d""##;
    let bare = world_still(&d, "bare", world, floor);
    let boxed = world_still(&d, "boxed", world, &format!(r##"{floor}<mesh shape="box" size="1 1 1" pos="0 0.5 0" color="#ffffff"/>"##));
    let foot = (240..400).map(|y| light_of(bare.get_pixel(240, y)) - light_of(boxed.get_pixel(240, y))).max().unwrap();
    assert!(foot > 40, "{foot}");
    assert!((light_of(bare.get_pixel(20, 470)) - light_of(boxed.get_pixel(20, 470))).abs() <= 3);
    for x in (0..480).step_by(40) {
        assert_eq!(boxed.get_pixel(x, 4).0, [255, 106, 61, 255]);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn metal_shines_at_night_and_a_white_product_stays_white() {
    let d = temp("metalnight");
    let ball = |look: &str| format!(r##"<mesh shape="plane" size="30 1 30" color="#f4f1ec"/><mesh shape="sphere" size="1.6" pos="0 0.8 0" {look}/>"##);
    let gold = world_still(&d, "gold", "light=\"night\"", &ball("color=\"#d9a441\" metal=\"1\" shine=\"0.9\""));
    let top = (160..320).flat_map(|x| (120..330).map(move |y| (x, y))).map(|(x, y)| light_of(gold.get_pixel(x, y))).max().unwrap();
    assert!(top > 330, "{top}");
    let white = world_still(&d, "white", "light=\"soft\"", &ball("color=\"#ffffff\""));
    let face = white.get_pixel(225, 190).0;
    assert!(face[..3].iter().all(|v| *v > 235), "{face:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn glowing_things_have_a_soft_glow_around_them() {
    let d = temp("glow3d");
    let near = |name: &str, glow: &str| {
        let p = world_still(&d, name, "light=\"night\" stars=\"0\" background=\"#0d1630\"", &format!(r##"<mesh shape="sphere" size="0.7" pos="0 0.6 0" color="#ffb45a" light="off" {glow}/>"##));
        (light_of(p.get_pixel(290, 240)), p.get_pixel(5, 5).0)
    };
    let (plain, glowing) = (near("off", ""), near("on", "glow"));
    assert!(glowing.0 > plain.0 + 12, "{plain:?} {glowing:?}");
    assert_eq!(plain.1, [13, 22, 48, 255]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn glass_shows_what_is_behind_it_without_steps() {
    let d = temp("glass3d");
    let back = r##"<mesh shape="box" size="4 6 0.1" pos="2.1 0.6 -1.6" color="#183038"/>"##;
    let p = world_still(&d, "glass", "light=\"soft\"", &format!(r##"{back}<mesh shape="cylinder" size="1.6 2.4 1.6" pos="0 0.6 0" color="#dfeaf0" opacity="0.2" shine="0.95"/>"##));
    let edge = |y: u32| (200..280).max_by_key(|x| (p.get_pixel(*x + 1, y).0[1] as i32 - p.get_pixel(*x - 1, y).0[1] as i32).abs()).unwrap() as i32;
    let edges: Vec<i32> = (200..280).map(edge).collect();
    assert!(edges.windows(2).all(|w| (w[0] - w[1]).abs() <= 2), "{edges:?}");
    let _ = std::fs::remove_dir_all(d);
}

const CROSSED: &str = r##"<film width="640" height="640" fps="30"><style>film { background: #fffdf5; color: #1b1b1b } p { position: absolute; margin: 0px }</style>
<scene id="a" duration="4s" style="padding: 0px"><p id="line" style="left: 60px; top: 80px; width: 520px; font-size: 60px; font-weight: 800">Order by eleven</p>
<world id="w" light="soft" background="#fffdf5" style="position: absolute; inset: 0px" camera="0 0.5 6" look="0 0.5 0"><mesh id="ball" shape="sphere" size="1" pos="{-4 + 2*t} 1.9 0" color="#c8102e"/></world></scene></film>"##;

#[test]
fn a_whole_film_is_told_in_numbers_with_the_value_that_fixes_it() {
    let d = temp("facts-all");
    let f = d.join("f.html");
    std::fs::write(&f, CROSSED).unwrap();
    let (code, text) = run(&["facts", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("the first frame") && text.contains("the last frame") && text.contains("contrast") && text.contains("#ball") && text.contains("px/s"), "{text}");
    assert!(text.len() < 8000 && !text.contains("/10") && !text.contains("score"), "{text}");
    let (_, kite) = run(&["facts", "examples/kite.html"]);
    assert!(kite.contains("  svg  x"), "{kite}");
    std::fs::write(&f, r##"<film width="320" height="568" fps="30"><style>film { background: #ffffff }</style><scene duration="4s"><p id="pale" style="font-size: 40px; color: #c9c9c9">Hello there</p></scene></film>"##).unwrap();
    let (_, text) = run(&["facts", f.to_str().unwrap()]);
    let hex = text.split("contrast falls to").nth(1).and_then(|t| t.split("color ").nth(1)).map(|t| t[..7].to_string()).unwrap_or_else(|| panic!("{text}"));
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("#c9c9c9", &hex)).unwrap();
    let (_, after) = run(&["facts", f.to_str().unwrap()]);
    assert!(!after.contains("contrast falls"), "{hex} {after}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_crossed_by_an_object_are_a_moment_of_their_own() {
    let d = temp("crossed");
    let f = d.join("f.html");
    let body = CROSSED.split_once("<p id=\"line\"").unwrap();
    let (words, world) = body.1.split_once("</p>").unwrap();
    std::fs::write(&f, format!("{}{}<p id=\"line\"{words}</p></scene></film>", body.0, world.trim_end_matches("</scene></film>"))).unwrap();
    let (_, text) = run(&["facts", f.to_str().unwrap()]);
    assert!(text.contains("most on #ball") && text.contains("of the letters lie on #ball") && text.contains("keep #ball below y"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_thing_is_shown_close_and_a_movement_as_a_path() {
    let d = temp("close");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="640" height="640" fps="30"><style>film { background: #ffffff } div { position: absolute; left: 40px; top: 300px; width: 60px; height: 60px; background: #e4572e } @keyframes go { from { transform: translateX(0px) } to { transform: translateX(480px) } } #box { animation: go 1s linear 1s both } #hop { top: 500px; animation: hop 2s linear both } @keyframes hop { 0% { transform: translateX(0px) } 50% { transform: translateX(0px) } 51% { transform: translateX(300px) } 100% { transform: translateX(300px) } }</style><scene duration="3s"><p style="font-size: 60px">Hello there</p><div id="box"></div><div id="hop"></div></scene></film>"##).unwrap();
    let (film, png) = (f.to_str().unwrap(), d.join("a.png"));
    let out = png.to_str().unwrap();
    let (code, text) = run(&["still", film, "--on", "#box", "--at", "0.5", "-o", out]);
    assert!(code == 0 && text.contains("60×60 px"), "{text}");
    let p = image::open(&png).unwrap().to_rgb8();
    assert!(p.width() < 640 && p.pixels().filter(|c| c.0[0] > 200 && c.0[1] < 120).count() * 12 > (p.width() * p.height()) as usize, "{}x{}", p.width(), p.height());
    assert!(run(&["still", film, "--on", "hello", "-o", out]).1.contains("letters 60 px"));
    let (code, text) = run(&["still", film, "--on", "#cup", "-o", out]);
    assert!(code != 0 && text.contains("#box") && text.contains("Hello there"), "{text}");
    let (code, text) = run(&["sheet", film, "--around", "1.5", "--on", "#box", "-o", out]);
    assert!(code == 0 && text.contains("fastest 480 px/s"), "{text}");
    let (_, text) = run(&["sheet", film, "--around", "1", "-o", out]);
    assert!(text.contains("#hop") && text.contains("JUMPS 300 px"), "{text}");
    assert!(run(&["facts", film]).1.contains("#hop jumps 300 px right"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn problems_are_boxed_with_the_numbers_of_the_list() {
    let d = temp("marks");
    let png = d.join("m.png");
    let (code, text) = run(&["still", "tests/films/broken.html", "--marks", "-o", png.to_str().unwrap()]);
    assert!(code == 0 && text.contains("1  ") && text.contains("boxes: "), "{text}");
    let first = std::fs::read_dir(&d).unwrap().flatten().next().unwrap().path();
    let p = image::open(first).unwrap().to_rgb8();
    assert!(p.pixels().filter(|c| c.0[0] > 230 && c.0[1] < 160 && c.0[2] < 90).count() > 200);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_agent_over_mcp_gets_motion_brief_and_close_pictures() {
    let d = temp("mcp-see");
    let brief = d.join("brief.md");
    std::fs::write(&brief, "# Lunch\n- **On-screen words, in order:** \"Skip the line today\"\n").unwrap();
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(env!("CARGO_MANIFEST_DIR")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let ask = |name: &str, a: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": a}}).to_string() + "\n";
    let film = "tests/films/lunch.html";
    let all = ask("motion", serde_json::json!({"film": film})) + &ask("brief", serde_json::json!({"film": film, "brief": brief})) + &ask("facts", serde_json::json!({"film": film})) + &ask("look", serde_json::json!({"films": [film], "on": "Skip the line today"})) + &ask("look", serde_json::json!({"films": [film], "around": 1.0}));
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), all.as_bytes()).unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let said: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["result"].clone()).collect();
    assert_eq!(said.len(), 5);
    assert!(said.iter().all(|s| s["isError"] == false), "{out}");
    assert!(said[0]["content"][0]["text"].as_str().unwrap().contains("Something moves during"));
    assert!(said[1]["content"][0]["text"].as_str().unwrap().contains("Skip the line today"));
    assert!(said[2]["content"][0]["text"].as_str().unwrap().contains("the first frame"));
    assert!(said[3..].iter().all(|s| s["content"][1]["type"] == "image" && s["content"][1]["data"].as_str().unwrap().starts_with("iVBOR")));
    let _ = std::fs::remove_dir_all(d);
}

fn tones(d: &std::path::Path, jobs: &[(&str, &str)]) {
    for (name, sound) in jobs {
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", sound]).arg(d.join(name)).status().unwrap().success());
    }
}

const TALK: &str = r#"{"words": [["Pressed", 0.0, 0.4], ["by", 0.45, 0.6], ["hand", 0.65, 1.0], ["every", 1.05, 1.4], ["day", 1.45, 2.0]], "length": 2.0}"#;

fn sounding(more: &str, volume: &str) -> String {
    format!(r##"<film width="400" height="400" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style><audio src="music.wav" volume="{volume}" {more}/><scene id="one" duration="4s"><voice src="talk.wav" words="talk.json" start="0.5s"/><h1 id="big" at="3s" style="font-size: 60px; animation: pop 0.2s both">Now</h1><p style="font-size: 30px">here</p></scene></film>"##)
}

#[test]
fn a_film_is_heard_without_rendering_it() {
    let d = temp("hear");
    let f = d.join("f.html");
    tones(&d, &[("music.wav", "sine=f=500:d=6:r=48000"), ("talk.wav", "sine=f=900:d=2:r=48000")]);
    std::fs::write(d.join("talk.json"), TALK).unwrap();
    std::fs::write(&f, sounding("fade-out=\"0s\" under=\"0\"", "3").replace("<h1", "<sound name=\"tick\" start=\"2.6s\" volume=\"2\"/><h1")).unwrap();
    let hear = || run(&["hear", f.to_str().unwrap(), "-o", d.join("s.png").to_str().unwrap()]);
    let (code, text) = hear();
    assert_eq!(code, 0, "{text}");
    for c in ["tone 1898 Hz", "before #big \"Now\" starts to enter, start it 0.4", "HARD TO HEAR", "\"Pressed by hand every day\"", "Write: <audio src=\"music.wav\" fade-out=\"0s\" under=\"", "music.wav is still at"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    let picture = image::open(d.join("s.png")).unwrap();
    assert!(picture.width() == 1500 && picture.height() > 300);
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("voice-under") && text.contains("sound-cut"), "{text}");
    let fix = text.lines().find(|l| l.contains("voice-under")).unwrap().split(" under=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
    std::fs::write(&f, sounding(&format!("fade-out=\"1s\" under=\"{fix}\""), "3").replace("<h1", "<sound name=\"tick\" start=\"3s\"/><h1")).unwrap();
    let (_, text) = hear();
    assert!(!text.contains("HARD") && !text.contains("mistakes") && !text.contains("to meet it") && text.contains("Every word is clear"), "{text}");
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("sound-") && !text.contains("voice-under") && text.contains("Sound, calculated: -1"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_of_hits_alone_is_raised_only_as_far_as_its_hits_allow() {
    let d = temp("hitskept");
    let f = d.join("f.html");
    let film = |word: &str, more: &str| format!(r##"<film width="320" height="180" fps="24"{word}><scene id="a" duration="5s"><world camera="0 2.4 7" look="0 0.6 0" light="studio" style="position:absolute; inset:0px"><mesh id="table" shape="plane" size="30 1 30" surface="planks" color="#b58a5a"/><mesh id="crate" shape="box" size="1 1 1" pos="-2 0.5 0" color="#c98f55" lands="0.7s" sound="wooden crate"/><mesh id="ball" shape="sphere" size="0.4" pos="-3 0.2 1.5" color="#8899aa" metal="1" push="3 0 0" mass="4" sound="steel ball"/><mesh id="lid" shape="cylinder" size="0.8 0.06 0.8" pos="0 0.03 -1" color="#999" lands="2.4s"/></world><sound at="#lid lands" make="pan lid"/>{more}</scene></film>"##);
    let loud = |text: &str| text.split("Loudness ").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap();
    let hear = |word: &str, more: &str| {
        std::fs::write(&f, film(word, more)).unwrap();
        run(&["hear", f.to_str().unwrap()]).1
    };
    let (kept, raised) = (hear("", ""), hear(" loud", ""));
    assert!(kept.contains("Kept at -") && kept.contains(" would lose ") && kept.contains(" dB at -1"), "{kept}");
    assert!(!raised.contains("Kept at") && loud(&raised) > loud(&kept) + 3.0 && loud(&kept) > -20.4, "{raised}{kept}");
    let wav = d.join("tone.wav");
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=220:d=5", "-ar", "48000"]).arg(&wav).status().unwrap();
    assert!(made.success());
    let music = hear("", r#"<audio src="tone.wav" volume="0.3"/>"#);
    assert!(!music.contains("Kept at") && loud(&music) > -15.0, "{music}");
    std::fs::write(&f, film("", "")).unwrap();
    let out = d.join("o.mp4");
    let (code, said) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 0 && said.contains("Sound: Kept at -"), "{said}");
    let written = loud(&run(&["hear", out.to_str().unwrap()]).1);
    assert!((written - loud(&kept)).abs() < 0.8, "written {written}, calculated {}", loud(&kept));
    std::fs::write(&f, film(" loud=\"much\"", "")).unwrap();
    assert!(run(&["hear", f.to_str().unwrap()]).1.contains("loud is yes or no"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_advised_volume_is_tested_and_taking_it_once_ends_the_matter() {
    let d = temp("oneadvice");
    let f = d.join("f.html");
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "anoisesrc=d=9:c=pink:seed=4", "-ar", "48000"]).arg(d.join("song.wav")).status().unwrap();
    assert!(made.success());
    let film = |sound: &str| format!(r#"<film width="320" height="180" fps="24"><scene id="a" duration="9s"><p>Crate</p></scene><audio src="song.wav" volume="0.5"/>{sound}</film>"#);
    let ask = |what: &str, text: &str| {
        std::fs::write(&f, text).unwrap();
        run(&[what, f.to_str().unwrap()]).1
    };
    let about = |text: &str| -> Vec<String> { text.lines().filter(|l| l.contains("wooden crate") && ["sound-clip", "sound-masked", "sound-loud", "over the top", "so nobody hears it", "covered"].iter().any(|w| l.contains(w))).map(str::to_string).collect() };
    for volume in ["0.02", "4"] {
        let old = film(&format!(r#"<sound make="wooden crate" start="2s" volume="{volume}"/>"#));
        let text = ask("check", &old);
        let line = about(&text).pop().unwrap_or_else(|| panic!("{volume}: {text}"));
        let cure = &line[line.find("<sound ").unwrap_or_else(|| panic!("{line}"))..];
        assert!(line.contains("ested, "), "{line}");
        let offer = " at 2.0 s is seen and matters, the music can step back for it (calculated, hear tests this): Write: <sound make=\"wooden crate\"";
        assert_eq!(text.contains(offer), volume == "0.02", "{text}");
        for what in ["check", "hear"] {
            let text = ask(what, &film(cure));
            assert!(about(&text).is_empty(), "{volume} {what}: {line}\n{text}");
        }
    }
    let row = |volume: &str| film(&format!("\n<script>emit([1, 2, 3].map(i => `<sound name=\"tick\" start=\"${{i + 0.5}}s\" volume=\"{volume}\"/>`).join(\"\"))</script>"));
    let text = ask("hear", &row("0.05"));
    let line = text.lines().find(|l| l.contains("In line 2, which makes this sound, write: <sound name=\"tick\" start=\"${i + 0.5}s\" volume=\"")).unwrap_or_else(|| panic!("{text}"));
    let volume = line.split(" write: ").nth(1).unwrap().split("volume=\"").nth(1).unwrap().split('"').next().unwrap();
    let text = ask("hear", &row(volume));
    assert!(!text.contains("which makes this sound"), "{volume} {text}");
    let world = |sound: &str| format!(r##"<film width="320" height="180" fps="24"><scene id="a" duration="9s"><world camera="0 2 6" look="0 0.5 0" style="position:absolute; inset:0px"><mesh shape="plane" size="20 1 20" color="#888888"/><mesh id="box" shape="box" size="0.6" pos="0 0.3 0" color="#c98f55" lands="2s" bounce="0.6" {sound}/></world></scene><audio src="song.wav" volume="0.5"/></film>"##);
    let text = ask("hear", &world(r#"sound="wooden crate" volume="0.05""#));
    assert!(text.contains("A smaller hit of the same thing, it may be quiet") && text.matches("write: sound=\"wooden crate\"").count() <= 2 && !text.contains("<audio "), "{text}");
    assert!(ask("check", &world(r#"sound="wooden crate" volume="0.05""#)).matches("so nobody hears it").count() <= 1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_landing_is_seen_in_the_picture_and_a_thud_of_bass_alone_is_lost_on_a_phone() {
    let d = temp("landing");
    let f = d.join("f.html");
    let world = |ball: &str, sounds: &str| format!(r##"<film width="360" height="640" fps="30"><scene id="a" duration="3s"><world camera="0 2.4 7" look="0 0.6 0" light="studio"><mesh shape="plane" size="30 1 30" surface="planks" color="#b58a5a"/><mesh id="ball" shape="sphere" size="0.9" pos="0 0.45 0" color="#d8a13a" {ball}/></world>{sounds}</scene></film>"##);
    let ask = |what: &str, text: &str| {
        std::fs::write(&f, text).unwrap();
        run(&[what, f.to_str().unwrap()]).1
    };
    let bread = r##"<sound at="#ball lands" make="heavy bread on wood table, close" volume="0.7"/>"##;
    let lost = ask("hear", &world(r#"lands="1.5s 3""#, bread));
    assert!(lost.contains("LOST ON A PHONE") && lost.contains("lay <sound make=\"wooden box on wood table, close\"/> on the same moment, with the same volume"), "{lost}");
    let both = ask("hear", &world(r#"lands="1.5s 3""#, &format!("{bread}{}", bread.replace("heavy bread", "wooden box"))));
    assert!(!both.contains("LOST ON A PHONE") && !both.contains("covered"), "{both}");
    assert!(!ask("hear", &world(r#"lands="1.5s 3""#, &bread.replace("heavy bread", "wooden crate"))).contains("LOST ON A PHONE"));
    for (ball, seen) in [(r#"lands="1.5s 3""#, true), ("", false)] {
        let sound = r#"<sound make="wooden crate" start="1.5s"/>"#;
        std::fs::write(&f, world(ball, sound)).unwrap();
        let film = d.join("f.mp4");
        let (fine, said) = run(&["render", f.to_str().unwrap(), "-o", film.to_str().unwrap()]);
        assert_eq!(fine, 0, "{said}");
        let text = run(&["hear", film.to_str().unwrap()]).1;
        assert_eq!(text.contains("something in the picture lands"), seen, "{text}");
    }
    let text = ask("check", &world("", "").replace("</world>", r##"<sound at="#ball lands" make="wooden crate"/></world>"##));
    assert!(text.contains("<sound> can't be inside <world>: put it after </world>") && !text.contains("nothing in this film has id"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn hear_names_the_gap_of_a_quiet_sound_and_the_volume_that_closes_it() {
    let d = temp("quietdoor");
    let f = d.join("f.html");
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "anoisesrc=d=9:c=pink:seed=4", "-ar", "48000"]).arg(d.join("song.wav")).status().unwrap();
    assert!(made.success());
    let hear = |sound: &str| {
        std::fs::write(&f, format!(r#"<film width="320" height="180" fps="24"><scene id="a" duration="9s"><p>Door</p></scene><audio src="song.wav" volume="0.5"/>{sound}</film>"#)).unwrap();
        run(&["hear", f.to_str().unwrap()]).1
    };
    let text = hear(r#"<sound at="4s" make="heavy metal van door slides" volume="0.05" over-music/>"#);
    assert!(text.contains("The whole sound drops by up to ") && text.contains("because the music steps back: that can be heard as a gap"), "{text}");
    let line = text.lines().find(|l| l.contains(" is quiet: to stand 6 dB over the music")).unwrap_or_else(|| panic!("{text}"));
    let cure = &line[line.find("<sound ").unwrap()..];
    assert!(line.contains(" dB is then enough: ") && cure.contains("over-music"), "{line}");
    let text = hear(cure);
    assert!(text.contains("The music steps back: ") && !text.contains("The whole sound drops") && !text.contains(" is quiet: to stand"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_covered_sound_gets_the_word_that_makes_the_music_step_back() {
    let d = temp("overmusic");
    let f = d.join("f.html");
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "anoisesrc=d=9:c=pink:seed=4", "-ar", "48000"]).arg(d.join("song.wav")).status().unwrap();
    assert!(made.success());
    let film = |sounds: &str, song: &str| format!(r##"<film width="320" height="180" fps="24"><scene id="a" duration="9s"><world camera="0 2 6" look="0 0.5 0" style="position:absolute; inset:0px"><mesh shape="plane" size="20 1 20" color="#b58a5a"/>{sounds}</world></scene>{song}</film>"##);
    let song = r#"<audio src="song.wav" volume="0.5"/>"#;
    let ask = |what: &str, text: String| {
        std::fs::write(&f, text).unwrap();
        run(&[what, f.to_str().unwrap()]).1
    };
    let ball = |more: &str| format!(r##"<mesh id="box" shape="box" size="0.4" pos="0 0.2 0" color="#c98f55" lands="4s" sound="cardboard box" volume="0.02"{more}/>"##);
    for what in ["hear", "check"] {
        let text = ask(what, film(&ball(""), song));
        assert!(text.contains("Louder, its peak is pressed flat. Tested, the music steps back for it: On #box write: sound=\"cardboard box\" volume=\""), "{what}: {text}");
        let text = ask(what, film(&ball(" over-music"), song));
        assert!(!text.contains("step back for it") && !text.contains("is not") && !text.contains("not known"), "{what}: {text}");
    }
    let text = ask("hear", film(&ball(" over-music"), song));
    assert!(text.contains("The music steps back: 12 dB at 4.0") || text.contains("The music steps back: 12 dB at 3.9"), "{text}");
    assert!(text.contains("cardboard box at 4.0 s is quiet: to stand 6 dB over the music it needs a dip of ") && text.contains(", and 12 is the most. Tested, a dip of ") && text.contains(" dB is then enough: On #box write: sound=\"cardboard box\""), "{text}");
    let text = ask("check", film(&ball(" over-music"), ""));
    assert!(text.contains("over-music on cardboard box does nothing"), "{text}");
    let many: String = [("tick", 1.0), ("pop", 1.9), ("click", 2.8), ("ding", 3.7), ("tick", 4.6)].iter().map(|(n, t)| format!(r#"<sound name="{n}" at="{t}s" volume="0.02" over-music/>"#)).collect();
    let text = ask("check", film("", &format!("{song}{many}")));
    assert!(text.contains("the music steps back for") && text.contains("it is too loud. Turn it down instead") && text.contains("<audio src=\"song.wav\" volume=\"0."), "{text}");
    let text = ask("check", film(&ball(" over-music=\"twice\""), song));
    assert!(text.contains("over-music=\"twice\": it is yes or no"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_silent_film_and_plain_effects_get_no_sound_warning() {
    let d = temp("hearquiet");
    let f = d.join("f.html");
    let film = |more: &str| format!(r##"<film width="400" height="400" fps="30"{more}><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="3s"><h1 id="big" style="font-size: 60px; animation: pop 0.3s 1s both">Now</h1></scene></film>"##);
    for more in ["", " sound=\"auto\""] {
        std::fs::write(&f, film(more)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(!text.contains("[sound") && !["sound-", "voice-under", "quiet-film"].iter().any(|c| text.contains(c)), "{text}");
        assert_eq!(text.contains("Sound, calculated: "), !more.is_empty());
    }
    std::fs::write(&f, film("")).unwrap();
    let (code, text) = run(&["hear", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("no sound") && text.contains("Moments a sound could mark: 1.0"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn loudness_and_peak_agree_with_ffmpeg() {
    let d = temp("meters");
    tones(&d, &[("a.wav", "sine=f=1000:d=4:r=48000"), ("b.wav", "anoisesrc=d=5:c=pink:r=44100:a=0.5:seed=1"), ("c.wav", "aevalsrc='0.6*sin(2*PI*150*t)*lt(mod(t,2),1)|0.2*sin(2*PI*3000*t)':d=6:s=48000")]);
    for name in ["a.wav", "b.wav", "c.wav"] {
        let f = d.join(name);
        let o = Command::new("ffmpeg").args(["-hide_banner", "-nostats", "-i"]).arg(&f).args(["-af", "ebur128=peak=true", "-f", "null", "-"]).output().unwrap();
        let said = String::from_utf8_lossy(&o.stderr).to_string();
        let end = &said[said.rfind("Summary:").unwrap()..];
        let after = |text: &str, key: &str| text.split(key).nth(1).unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
        let (_, ours) = run(&["hear", f.to_str().unwrap(), "-o", d.join("p.png").to_str().unwrap()]);
        assert!((after(end, "I:") - after(&ours, "Loudness ")).abs() < 0.15, "{end}\n{ours}");
        assert!((after(end, "Peak:") - after(&ours, "true peak ")).abs() < 0.4, "{end}\n{ours}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_agent_hears_over_mcp() {
    use std::io::Write;
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(env!("CARGO_MANIFEST_DIR")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let ask = [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"hear","arguments":{"film":"tests/films/sound/film.html","picture":true}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"hear","arguments":{}}}"#,
    ];
    p.stdin.take().unwrap().write_all((ask.join("\n") + "\n").as_bytes()).unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let lines: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let content = &lines[0]["result"]["content"];
    assert!(content[0]["text"].as_str().unwrap().contains("Voice over everything else") && content[1]["data"].as_str().unwrap().starts_with("iVBOR"), "{content}");
    assert_eq!(lines[1]["result"]["isError"], true);
}

const STORY: &str = r##"<film width="600" height="600" fps="30"><style>film { background: #ffffff; color: #111111 } .row { background: #dddddd; padding: 20px; font-size: 40px } .on { background: #00aa00; padding: 40px }</style>
<scene id="one" duration="story"><div id="ask" class="row">Hello there</div><div id="b" class="row"><p>Second</p></div><div id="c" class="row" style="background: #0000ff; border-radius: 40px; width: 400px"><p>Third</p></div>
<story>
type #ask
add #b
click #b & mark #b on
#b becomes #c
#c becomes the next scene
</story></scene>
<scene id="two" duration="1.5s" style="background: #0000ff"><h1 style="color: #ffffff">Done</h1></scene></film>"##;

fn numbers(line: &str) -> Vec<f64> {
    line.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|w| w.trim_matches('.').parse().ok()).collect()
}

fn row_of(facts: &str, name: &str) -> Vec<f64> {
    facts.lines().map(str::trim_start).find(|l| l.starts_with(name)).map(|l| numbers(l.split("  x ").nth(1).unwrap_or(""))).unwrap_or_default()
}

#[test]
fn a_story_makes_room_presses_and_turns_one_box_into_another() {
    let d = temp("story");
    let film = d.join("a.html");
    std::fs::write(&film, STORY).unwrap();
    let f = film.to_str().unwrap();
    let (code, text) = run(&["check", f]);
    assert_eq!(code, 0, "{text}");
    let (_, told) = run(&["motion", f]);
    let line = |what: &str| numbers(told.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("{what}: {told}")));
    let (add, click, turn) = (line("add #b  →"), line("click #b & mark"), line("#b becomes #c  →"));
    assert!(told.contains("the cursor travels") && told.contains("10 letters of #ask are typed"), "{told}");
    let at = |t: f64| run(&["facts", f, "--at", &format!("{t:.2}")]).1;
    let before = at(add[0] - 0.05);
    assert!(row_of(&before, "#b").is_empty(), "{before}");
    let after = at(click[0] + 0.05);
    assert!(row_of(&after, "#ask")[1] < row_of(&before, "#ask")[1] - 20.0, "{before}\n{after}");
    let mid = at(turn[0] + 0.2);
    let (from, now, to) = (row_of(&at(turn[0]), "#b"), row_of(&mid, "#c"), row_of(&at(turn[1] + 0.02), "#c"));
    assert!(now[2] < from[2] - 5.0 && now[2] > to[2] + 5.0, "{from:?} {now:?} {to:?}");
    let png = d.join("a.png");
    run(&["still", f, "--at", &format!("{:.2}", turn[1] + 0.5), "-o", png.to_str().unwrap()]);
    let p = image::open(&png).unwrap().to_rgba8();
    assert_eq!(p.get_pixel(p.width() / 2, p.height() / 2).0[2], 255);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn becomes_works_without_a_story_and_the_words_travel() {
    let d = temp("becomes");
    let film = d.join("a.html");
    std::fs::write(&film, r##"<film width="600" height="600" fps="30"><style>film { background: #fff; color: #111 }</style><scene duration="3s"><p id="small" style="font-size: 40px">Paid now</p><p id="large" becomes="#small" at="1s" time="0.8s" style="font-size: 120px">Paid now</p></scene></film>"##).unwrap();
    let f = film.to_str().unwrap();
    let wide = |t: &str| {
        let (_, text) = run(&["facts", f, "--at", t]);
        text.lines().filter(|l| l.contains("Paid now")).map(|l| numbers(l.split("  x ").nth(1).unwrap())[2]).fold(0.0, f64::max)
    };
    let (a, b, c) = (wide("0.9"), wide("1.2"), wide("2.5"));
    assert!(a + 5.0 < b && b + 20.0 < c, "{a} {b} {c}");
    assert!(run(&["facts", f, "--at", "0.9"]).1.contains("text 40px") && run(&["facts", f, "--at", "2.5"]).1.contains("text 120px"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_story_moves_rows_and_travels_over_a_canvas() {
    let d = temp("canvas");
    let film = d.join("a.html");
    std::fs::write(&film, r##"<film width="800" height="600" fps="30"><style>film { background: #fff; color: #111 } p { font-size: 60px }</style><scene duration="story"><board id="a"><p id="x">Bus</p><p id="y">Train</p></board><board id="b"><p id="z">Bike</p></board><story>move #y first; look #b; look all</story></scene></film>"##).unwrap();
    let f = film.to_str().unwrap();
    let (code, text) = run(&["check", f]);
    assert_eq!(code, 0, "{text}");
    let (_, told) = run(&["motion", f]);
    let when = |what: &str| numbers(told.lines().find(|l| l.contains(what)).unwrap())[..2].to_vec();
    let at = |t: f64| run(&["facts", f, "--at", &format!("{t:.2}")]).1;
    let (first, swapped) = (at(0.1), at(when("move #y first  →")[1]));
    assert!(row_of(&first, "#x")[1] < row_of(&first, "#y")[1] && row_of(&swapped, "#x")[1] > row_of(&swapped, "#y")[1], "{first}\n{swapped}");
    let there = at(when("look #b  →")[1] + 0.02);
    assert!((0.0..800.0).contains(&row_of(&there, "#z")[0]), "{there}");
    let whole = at(when("look all  →")[1] + 0.05);
    assert!(whole.contains("zoom 0.4") && row_of(&whole, "#x")[0] >= 0.0 && row_of(&whole, "#z")[0] < 800.0, "{whole}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_story_mistake_is_explained() {
    let d = temp("storybad");
    let film = d.join("a.html");
    let say = |story: &str, dur: &str| {
        std::fs::write(&film, format!(r##"<film width="600" height="600" fps="30"><scene duration="{dur}"><p id="x">Bus</p><p id="y">Train</p><story>{story}</story></scene></film>"##)).unwrap();
        run(&["check", film.to_str().unwrap()])
    };
    for (story, dur, want) in [
        ("press #x", "story", "is not understood"),
        ("add #nope", "story", "Known: #x, #y"),
        ("remove #x; add #x; add #x", "story", "already on screen"),
        ("remove #x; click #x", "story", "Write \"add #x\" before"),
        ("wait 3s; remove #x", "2s", "duration=\"story\""),
    ] {
        let (code, text) = say(story, dur);
        assert!(code != 0 && text.contains(want), "{story}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_scene_grows_out_of_a_button_and_shrinks_into_a_card() {
    let d = temp("growinto");
    let film = d.join("a.html");
    std::fs::write(&film, r##"<film width="600" height="600" fps="30"><scene duration="1.5s" style="background: #ffffff"><div id="go" style="width: 200px; height: 100px; background: #ff0000"></div></scene><scene duration="2s" enter="grow #go 0.6s" style="background: #ff0000"></scene><scene duration="2s" enter="into #card 0.6s" style="background: #ffffff"><div id="card" style="width: 200px; height: 200px; background: #ff0000"></div></scene></film>"##).unwrap();
    let f = film.to_str().unwrap();
    let red = |t: &str| {
        let png = d.join("a.png");
        run(&["still", f, "--at", t, "-o", png.to_str().unwrap()]);
        image::open(&png).unwrap().to_rgba8().pixels().filter(|p| p.0[1] < 60).count() as f64 / 360_000.0
    };
    let all: Vec<f64> = ["0.8", "1.15", "1.6", "2.5", "3.6"].iter().map(|t| red(t)).collect();
    assert!(all[0] < 0.08 && all[1] > all[0] && all[1] < 0.98 && all[2] > 0.99 && all[3] < 0.99 && all[3] > 0.13 && all[4] < 0.13, "{all:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_changed_picture_on_a_3d_object_is_seen_in_the_next_render() {
    let d = std::env::temp_dir().join(format!("postyframes-{}-swapped", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let paint = |c: [u8; 3]| image::RgbImage::from_pixel(64, 64, image::Rgb(c)).save(d.join("pic.png")).unwrap();
    std::fs::write(d.join("f.html"), r##"<film width="160" height="160" fps="10"><scene id="a" duration="0.5s"><world light="day"><mesh id="b" shape="box" size="2 2 2" texture="pic.png"/><shot on="#b"/></world></scene></film>"##).unwrap();
    let f = d.join("f.html");
    let look = |out: &str| {
        let out = d.join(out);
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&out).args(["-frames:v", "1", "-vf", "crop=20:20:70:70,scale=1:1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap();
        (o.stdout, text)
    };
    paint([255, 0, 0]);
    let red = look("1.mp4").0;
    let again = look("1b.mp4").1;
    assert!(again.contains("Made 0 of"), "{again}");
    paint([0, 0, 255]);
    let blue = look("2.mp4").0;
    assert!(red[0] > red[2] && blue[2] > blue[0], "{red:?} {blue:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_voice_tools_do_not_take_library_versions_nobody_tried() {
    for tool in ["tools/voice.py", "tools/speak.py", "tools/hear.py"] {
        let text = std::fs::read_to_string(tool).unwrap();
        let head = text.split("# ///\nimport").next().unwrap();
        assert!(head.contains("# [tool.uv]\n# exclude-newer = \"20"), "{tool}");
    }
}

#[test]
fn brief_counts_a_movement_only_for_the_thing_it_names() {
    let d = temp("brief-named");
    let (f, b) = (d.join("f.html"), d.join("brief.md"));
    let told = |seen: &str, film: &str| {
        std::fs::write(&b, format!("# Jam\n\n- **On-screen words, in order:** \"Fresh jam\"\n- **What is seen and moves:** {seen}\n")).unwrap();
        std::fs::write(&f, format!(r##"<film width="400" height="400"><style>film {{ background: #fff }}</style><scene duration="4s" style="padding: 0px"><h1 style="position: absolute; left: 40px; top: 10px; font-size: 40px">Fresh jam</h1>{film}</scene></film>"##)).unwrap();
        run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1
    };
    let svg = |body: &str| format!(r##"<svg viewBox="0 0 400 400" style="position: absolute; left: 0px; top: 0px; width: 400px; height: 400px">{body}</svg>"##);
    let jar = |lid: &str, jar: &str| svg(&format!(r##"<g id="jar" {jar}><rect x="140" y="200" width="120" height="150" fill="#a03030"/></g><g id="lid" {lid}><g><rect x="130" y="170" width="140" height="30" fill="#333"/></g></g>"##));
    let up = r#"style="animation: up 1s 1s both""#;
    let keys = "<style>@keyframes up { from { transform: translateY(0px) } to { transform: translateY(-120px) } }</style>";
    let text = told("The lid lifts off the jar.", &(keys.to_string() + &jar(up, "")));
    assert!(text.contains("ok     rises: \"The lid lifts") && text.contains("moves 120 px up"), "{text}");
    let text = told("The lid lifts off the jar.", &(keys.to_string() + &jar("", up)));
    assert!(text.contains("warning  rises") && text.contains("#lid does not do this, it never moves"), "{text}");
    let text = told("The spoon rises. The jar stands still and the spoon rises again.", &(keys.to_string() + &jar(up, up)));
    assert!(!text.contains("ok     rises") && text.matches("nothing in the film is called spoon").count() == 2 && text.contains("id=\"spoon\"") && text.contains("Something else does it"), "{text}");
    assert!(text.contains("1 of 1 words found, 2 movements not counted"), "{text}");
    let text = told("A hand lifts the lid. Then it rises again.", &(keys.to_string() + &jar(up, "")));
    assert_eq!(text.matches("ok     rises").count(), 2, "{text}");
    let world = r##"<world light="soft" camera="0 1 5" look="0 1 0" style="position: absolute; left: 0px; top: 100px; width: 400px; height: 300px"><mesh id="crate" shape="box" size="1" pos="0 {2 - t/2} 0" color="#a06030"/><mesh id="ball" shape="sphere" size="0.5" pos="1 0.3 0" color="#3060a0"/></world>"##;
    let text = told("The crate drops. The ball drops.", world);
    assert!(text.contains("#crate moves by pos=\"0 {2 - t/2} 0\"") && text.contains("#ball does not do this, it never moves"), "{text}");
    let text = told("The crate stands. The ball drops.", &world.replace("pos=\"1 0.3 0\"", "pos=\"1 0.3 0\" lands=\"1s\""));
    assert!(text.contains("#ball moves by lands=\"1s\"") && !text.contains("never moves"), "{text}");
    let text = told("The crate drops.", &svg(r##"<rect id="crate" x="100" y="250" width="80" height="80" fill="#a06030" lands="1s"/>"##));
    assert!(text.contains("ok     ") && !text.contains("never moves"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_guide_comes_in_chapters_and_loses_nothing() {
    let whole = |name: &str| {
        let (mut text, mut next) = (String::new(), name.to_string());
        for _ in 0..9 {
            let page = run(&next.split(' ').filter(|w| !w.is_empty()).fold(vec!["guide"], |mut v, w| { v.push(w); v })).1;
            assert!(page.len() < 18_000, "guide {next} has {} bytes", page.len());
            text += &page;
            match page.trim_end().lines().last().unwrap().split_once(" ends here. Next").filter(|l| l.0.starts_with("Part ")) {
                Some((_, l)) => next = l.split("`postyframes guide ").nth(1).unwrap().split('`').next().unwrap().to_string(),
                None => return text,
            }
        }
        panic!("guide {name} has no end")
    };
    let (core, solid, sound, data, all) = (whole(""), whole("3d"), whole("sound"), whole("data"), run(&["guide", "all"]).1);
    let causes = whole("causes");
    assert!(causes.starts_with("## Causes and promises") && causes.contains("<expect") && !core.contains("## Causes and promises"), "{causes}");
    let (falls, js, marks, far) = (whole("falls"), whole("js"), whole("marks"), whole("machines"));
    assert!(far.starts_with("## Several machines") && !core.contains("## Several machines"));
    assert!(marks.starts_with("## Marks") && marks.contains("#photo 60%") && !core.contains("#photo 60%") && run(&["guide", "mark"]).1.starts_with("## Marks"), "{marks}");
    assert!(js.starts_with("## JavaScript\n") && js.contains("## JavaScript libraries") && js.contains("three.js") && !core.contains("three.js") && core.contains("`postyframes guide js`"), "{js}");
    assert!(falls.starts_with("## Things that fall") && !core.contains("## Things that fall"), "{falls}");
    assert!(data.starts_with("One film, many versions:") && data.contains("## Films that stay true") && data.contains("## Many languages"), "{data}");
    let parts = [&core, &whole("work"), &solid, &falls, &causes, &js, &marks, &far, &sound, &whole("sounds"), &data, &run(&["parts"]).1].map(|t| t.as_str()).concat();
    let lost: Vec<&str> = all.lines().filter(|l| l.len() > 3 && !parts.contains(l.trim())).collect();
    assert!(lost.iter().all(|l| all.find(l) > all.find("\n## Parts\n") && all.find(l) < all.find("\n## Scenes\n")), "{lost:#?}");
    assert!(solid.starts_with("## 3D worlds") && solid.contains("<shot") && !solid.contains("## JavaScript") && !core.contains("## JavaScript"), "{solid}");
    let top = &core[..core.find("```html").unwrap()];
    assert!(["3d", "falls", "causes", "marks", "js", "sound", "data", "work", "machines"].iter().all(|c| top.contains(&format!("`postyframes guide {c}`")) && core.trim_end().lines().last().unwrap().contains(&format!("`postyframes guide {c}`"))), "{top}");
    assert!(!core.contains("## 3D worlds") && core.chars().count() < 38_000 && core.chars().count() * 10 < all.chars().count() * 7, "{}", core.chars().count());
    assert!(core.find("## Good films") < core.find("## Scenes"));
    assert!(run(&["guide", "4d"]).1.contains("postyframes guide 3d") && run(&["guide", "9"]).0 == 2);
    let skill = include_str!("../skills/postyframes/SKILL.md");
    let (first, stage) = (run(&["guide"]).1, run(&["guide", "3d"]).1);
    assert!(first.contains("this part is enough to begin and for a good flat film") && first.contains("## Good films") && first.contains("motion=\"fall\"") && first.contains("# Film 1: Harbor") && !first.contains("## Scenes"), "{first}");
    assert!(stage.contains("<shot on=") && stage.contains("clear=\"words\"") && stage.contains("postyframes things 3d") && stage.len() < 13_000 && solid.contains("## More about 3D worlds"), "{}", stage.len());
    assert!(whole("work").starts_with("## Every question you can ask"));
    for (text, unit) in [(&first, "read it: about "), (&stage, "read `guide 3d` too (about ")] {
        let said: f64 = skill.split(unit).nth(1).unwrap().split(' ').next().unwrap().replace(',', "").parse().unwrap();
        let real = text.split_whitespace().count() as f64;
        assert!((said - real).abs() < real * 0.15, "the skill says {said} words, it is {real}");
    }
}

#[test]
fn a_film_with_a_world_is_told_about_its_chapter() {
    let d = temp("chapter");
    let f = d.join("f.html");
    let film = |body: &str| format!("<film width=\"320\" height=\"320\"><scene duration=\"1s\"><h1>Hello</h1>{body}</scene></film>");
    for (body, told) in [("", false), ("<world light=\"day\" style=\"width: 100px; height: 100px\"><mesh id=\"a\" shape=\"box\"/></world>", true), ("<world><thing name=\"nothing-like-it\"/></world>", true)] {
        std::fs::write(&f, film(body)).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        assert_eq!(text.contains("postyframes guide 3d"), told, "{text}");
        assert!(serde_json::from_str::<serde_json::Value>(&run(&["check", f.to_str().unwrap(), "--json"]).1).is_ok());
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_help_lists_every_command_and_a_slip_gets_the_nearest_one() {
    let (code, help) = run(&["help", "all"]);
    assert_eq!(code, 0);
    let brief = run(&["help"]);
    assert!(brief == run(&[]) && brief == run(&["--help"]) && brief.0 == 0 && brief.1.len() < 1500 && brief.1.contains("postyframes help all"), "{}", brief.1);
    let source = include_str!("../src/steps.rs");
    let all: Vec<&str> = source.split("COMMANDS: [").nth(1).unwrap().split("= [").nth(1).unwrap().split(']').next().unwrap().split(',').map(|c| c.trim().trim_matches('"')).collect();
    for c in all.iter().filter(|c| **c != "set") {
        assert!(help.lines().any(|l| l.starts_with(&format!("  {c} ")) || l == format!("  {c}")), "{c} is not in the help");
    }
    let at = |w: &str| help.find(w).unwrap_or_else(|| panic!("{w}"));
    assert!(at("\nBegin") < at("\nFind") && at("\nFind") < at("\nAsk") && at("\nAsk") < at("\nSee") && at("\nSee") < at("\nFinish") && !help.contains("start here"), "{help}");
    for (slip, right) in [("rendr", "render"), ("chek", "check"), ("Render", "render"), ("lint", "check"), ("snapshot", "still"), ("thing", "things"), ("glace", "glance"), ("export", "render")] {
        let (code, text) = run(&[slip, "a.html"]);
        assert!(code == 2 && text.contains(&format!("there is no command {slip}. Did you mean {right}?")) && text.len() < 200, "{text}");
    }
    assert!(run(&["xyzzy"]).1.contains("There are: guide, start"));
    assert!(run(&["a.html"]).1.contains("postyframes check a.html"));
    let (code, text) = run(&["facts", "a.html", "--att", "2"]);
    assert!(code == 2 && text.contains("--att is not an option. Did you mean --at?") && text.len() < 200, "{text}");
    let (code, text) = run(&["still", "a.html", "--width", "200"]);
    assert!(code == 2 && text.contains("--width belongs to measure") && !text.contains("Did you mean --width?"), "{text}");
    let (code, text) = run(&["facts", "a.html", "--big=3"]);
    assert!(code == 2 && text.contains("--big is a switch and takes no value"), "{text}");
    let d_eq = temp("opt-eq");
    let f_eq = d_eq.join("f.html");
    std::fs::write(&f_eq, r#"<film width="400" height="400" fps="30"><scene duration="2s"><p style="font-size:60px">{{city}}</p></scene></film>"#).unwrap();
    let (c1, o1) = run(&["facts", f_eq.to_str().unwrap(), "--at=0.5", "--set=city=Oslo"]);
    let (c2, o2) = run(&["facts", f_eq.to_str().unwrap(), "--at", "0.5", "--set", "city=Oslo"]);
    assert_eq!((c1, o1.as_str()), (0, o2.as_str()), "c1={c1} c2={c2} o1={o1} o2={o2}");
    let _ = std::fs::remove_dir_all(d_eq);
    let (code, one) = run(&["render", "--help"]);
    assert!(code == 0 && one.starts_with("  render  film.html -o film.mp4") && one.contains("--on render1") && one.contains("--draft") && !one.contains("stale   films/") && one.len() < 2500 && help.contains(one.lines().next().unwrap()), "{one}");
}

#[test]
fn render_ends_with_the_sheet_to_look_at() {
    let d = temp("render-sheet");
    let f = d.join("a b.html");
    std::fs::write(&f, FILM).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("out.mp4").to_str().unwrap(), "--draft"]);
    assert_eq!(code, 0, "{text}");
    let path = text.lines().last().unwrap().strip_prefix("Look at the whole film before you hand it over: ").unwrap_or_else(|| panic!("{text}"));
    assert!(image::open(path).unwrap().width() > 800);
    let _ = std::fs::remove_dir_all(d);
}

fn mcp(place: &std::path::Path, asks: &[serde_json::Value]) -> Vec<serde_json::Value> {
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(place).env("PF_ANSWER", "900").arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut pipe = p.stdin.take().unwrap();
    for (i, a) in asks.iter().enumerate() {
        std::io::Write::write_all(&mut pipe, format!("{}\n", serde_json::json!({"jsonrpc": "2.0", "id": i, "method": if a["name"].is_null() { "tools/list" } else { "tools/call" }, "params": a})).as_bytes()).unwrap();
    }
    drop(pipe);
    String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap().lines().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["result"].clone()).collect()
}

fn said(v: &serde_json::Value) -> String {
    v["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

#[test]
fn every_new_mcp_tool_answers() {
    use serde_json::json;
    let d = temp("mcp new");
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("work/brief.md"), "# Two films\n\n## 1. Alder (sale)\n- **Shape:** Square (1080x1080). **Length:** 6 seconds.\n- **On-screen words, in order:** \"Half off\" / \"Alder\"\n- **What is seen and moves:** A teapot rises.\n\n## 2. Bunbox (kit)\n- **Shape:** Square (1080x1080). **Length:** 6 seconds.\n- **On-screen words, in order:** \"In the box\" / \"Bunbox\"\n- **What is seen and moves:** A 3D suitcase stands on a floor.\n").unwrap();
    let card = "<film width=\"320\" height=\"320\"><style>film { background: #123; color: #fff }</style><scene duration=\"1s\"><h1 id=\"a\" style=\"animation: rise 0.4s\">Hi {{who}}</h1></scene></film>";
    std::fs::write(d.join("card.html"), card).unwrap();
    std::fs::write(d.join("who.csv"), "who\nAda\nBo\n").unwrap();
    let got = mcp(&d, &[
        json!({"name": "guide", "arguments": {"part": "3d"}}),
        json!({"name": "guide", "arguments": {"part": "sound"}}),
        json!({"name": "guide", "arguments": {"part": "data"}}),
        json!({"name": "start", "arguments": {"brief": "work/brief.md"}}),
        json!({"name": "start", "arguments": {"brief": "work/brief.md", "number": 2, "out": "mine.html"}}),
        json!({"name": "brief", "arguments": {"brief": "work/brief.md", "film": "work/film1.html", "number": 1}}),
        json!({"name": "motion", "arguments": {"film": "card.html", "set": {"who": "Ada"}}}),
        json!({"name": "library", "arguments": {"kind": "things", "name": "pot"}}),
        json!({"name": "library", "arguments": {"kind": "things 3d", "name": "scooter"}}),
        json!({"name": "library", "arguments": {"kind": "sets"}}),
        json!({"name": "library", "arguments": {"kind": "icons", "name": "mic clock"}}),
        json!({"name": "library", "arguments": {"kind": "style", "name": "paper"}}),
        json!({"name": "library", "arguments": {"kind": "scene"}}),
        json!({"name": "library", "arguments": {"kind": "parts"}}),
        json!({"name": "measure", "arguments": {"words": "Half off", "font_size": 90, "width": 920}}),
        json!({"name": "render", "arguments": {"film": "card.html", "out": "a.mp4", "data": "who.csv", "row": 2, "draft": true}}),
        json!({"name": "embed", "arguments": {"film": "card.html", "out": "site", "set": {"who": "Ada"}}}),
    ]);
    for (i, g) in got.iter().enumerate() {
        assert_eq!(g["isError"], false, "{i}: {g}");
    }
    let t: Vec<String> = got.iter().map(said).collect();
    assert!(t[0].starts_with("## 3D worlds") && t[1].starts_with("## Sound") && t[2].contains("{{name}}"));
    assert!(t[3].contains("Wrote film1.html") && t[3].contains("guide(part: 3d)") && d.join("work/film2.html").is_file() && d.join("mine.html").is_file(), "{}", t[3]);
    assert!(t[5].contains("\"Half off\" from 0.0 s") && t[6].contains("#a"), "{}{}", t[5], t[6]);
    assert!(t[7].contains("<thing name=\"pot\"") && t[8].contains("wheel=") && t[9].contains("meadow") && t[10].contains("clock:") && t[11].contains("<film") && t[12].contains("hook") && t[13].contains("<bars"));
    assert!(t[14].contains("fills 920 px") && t[15].contains("a.mp4") && t[15].ends_with("call look with this film") && d.join("site/index.html").is_file(), "{}{}", t[14], t[15]);
    let old = mcp(&d, &[json!({"name": "style", "arguments": {"name": "paper"}}), json!({"name": "scene", "arguments": {}}), json!({"name": "parts", "arguments": {}}), json!({"name": "icons", "arguments": {"words": ["mic", "clock"]}}), json!({"name": "things", "arguments": {"name": "3d scooter"}}), json!({"name": "sets", "arguments": {}})]);
    assert_eq!(old.iter().map(said).collect::<Vec<_>>(), [&t[11], &t[12], &t[13], &t[10], &t[8], &t[9]].map(|x| x.clone()));
    let bad = mcp(&d, &[json!({"name": "chek", "arguments": {}}), json!({"name": "check", "arguments": {}}), json!({"name": "library", "arguments": {"kind": "pots"}}), json!({"name": "guide", "arguments": {"part": "4d"}}), json!({"name": "library", "arguments": {"kind": "things", "name": "zzzz"}}), json!({"name": "motion", "arguments": {"film": "card.html"}}), json!({"name": "brief", "arguments": {"brief": "work/brief.md", "film": "mine.html"}})]);
    for (g, want) in bad.iter().zip(["Did you mean check?", "check needs film", "things 3d", "guide(part: 3d)", "library(kind: things)", "set: {who: value}", "number: 2"]) {
        assert!(said(g).contains(want), "{want}: {g}");
        assert!(!said(g).contains("postyframes ") && !said(g).contains("--"), "{g}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn texts_over_mcp_name_tools_that_exist() {
    use serde_json::json;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let d = temp("mcp-texts");
    let mut asks = vec![json!({})];
    asks.extend([json!({"name": "voices", "arguments": {}}), json!({"name": "music", "arguments": {}}), json!({"name": "music", "arguments": {"words": ["calm", "piano"]}})]);
    asks.extend(["", "2", "3d", "3d 2", "falls", "marks", "js", "sound", "data", "work", "machines", "all"].map(|p| json!({"name": "guide", "arguments": {"part": p}})));
    asks.extend(["", "3d"].map(|p| json!({"name": "schema", "arguments": {"part": p}})));
    asks.extend(["style", "scene", "parts", "things", "things 3d", "sets", "icons"].map(|k| json!({"name": "library", "arguments": {"kind": k}})));
    asks.extend([json!({"name": "library", "arguments": {"kind": "things", "name": "jar"}}), json!({"name": "check", "arguments": {"film": "tests/films/broken.html"}}), json!({"name": "look", "arguments": {"films": ["tests/films/lunch.html"]}})]);
    let got = mcp(&root, &asks);
    let tools = got[0]["tools"].as_array().unwrap().clone();
    let mut calls = 0;
    for (ask, g) in asks.iter().zip(&got).skip(1) {
        let mut text = said(g);
        if ask["arguments"]["part"] == "machines" {
            for c in ["postyframes serve ", "postyframes part "] {
                assert!(text.contains(c), "{c}{text}");
                text = text.replace(c, "");
            }
        }
        assert!(!text.contains("postyframes "), "{ask}: {}", &text[text.find("postyframes ").unwrap()..].chars().take(120).collect::<String>());
        if ask["name"] == "schema" {
            serde_json::from_str::<serde_json::Value>(&text).unwrap();
        }
        for t in &tools {
            let name = t["name"].as_str().unwrap();
            for (i, _) in text.match_indices(&format!("{name}(")).filter(|(i, _)| !text[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '-')) {
                let inside = text[i + name.len() + 1..].split(')').next().unwrap();
                let key = inside.split(':').next().unwrap();
                if inside.contains(": ") {
                    calls += 1;
                    assert!(!t["inputSchema"]["properties"][key].is_null(), "{name} has no {key}: {inside}");
                    for (j, _) in inside.match_indices(", ") {
                        if let Some(k) = inside[j + 2..].split_once(": ").map(|k| k.0).filter(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '_')) {
                            assert!(!t["inputSchema"]["properties"][k].is_null(), "{name} has no {k}: {inside}");
                        }
                    }
                }
            }
        }
    }
    assert!(calls > 30, "{calls}");
    let _ = std::fs::remove_dir_all(d);
}

fn tower(d: &std::path::Path, name: &str, world: &str, more: &str) -> String {
    let f = d.join(format!("{name}.html"));
    std::fs::write(&f, format!(r##"<film width="540" height="540" fps="10"><scene duration="4s" style="padding: 0px"><world light="soft" background="#dfe9ee" camera="0 1.2 6" look="0 1.2 0" {world} style="position: absolute; inset: 0px">
<mesh shape="plane" size="30 1 30" color="#c9d6cf"/>
<group id="crane"><mesh shape="box" size="0.8 1.4 0.8" pos="0 0.7 0" color="#c0392b"/>
<group pos="0 1.3 0" turn="0 0 {{80 - 80*ramp(t, 1, 1.8) + 80*ramp(t, 2.6, 3.4)}}"><mesh shape="cylinder" size="0.22 1.7 0.22" pos="0 0.85 0" color="#20262b"/></group></group>
{more}</world><h1 style="position: absolute; left: 60px; top: 30px; width: 420px; margin: 0px; font-size: 64px; line-height: 1; color: #182028; text-align: center">Lift it up</h1></scene></film>"##)).unwrap();
    f.to_str().unwrap().to_string()
}

fn over(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.contains("words-over-3d")).collect()
}

#[test]
fn a_crossing_is_named_with_a_tested_change_that_works() {
    let d = temp("crossing");
    let (_, text) = run(&["check", &tower(&d, "raw", "", "")]);
    let found = over(&text);
    assert!(found.len() == 1 && found[0].contains("#crane (its cylinder #20262b, line 4)") && found[0].contains("Tested") && found[0].contains("clear=\"words\" to the <world>"), "{text}");
    let (_, text) = run(&["check", &tower(&d, "clear", "clear=\"words\"", "")]);
    assert!(over(&text).is_empty(), "{text}");
    let (code, text) = run(&["check", &tower(&d, "wrong", "clear=\"top 30%\"", "")]);
    assert!(code != 0 && text.contains("clear=\"words\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_shot_with_clear_keeps_a_moving_arm_out_of_the_words() {
    let d = temp("cleararm");
    for (name, shot) in [("side", "clear=\"top\""), ("words", "clear=\"words\""), ("number", "clear=\"top 20%\"")] {
        let f = tower(&d, name, "", &format!("<mesh id=\"box\" shape=\"box\" size=\"1 1 1\" pos=\"1.6 0.5 0\" color=\"#3b6cff\"/><shot on=\"box\" {shot} angle=\"8\"/><shot at=\"2s\" on=\"crane\" {shot} angle=\"-8\"/>"));
        let (code, text) = run(&["check", &f]);
        assert!(code == 0 && over(&text).is_empty(), "{name}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn small_flying_things_keep_out_of_the_words_with_avoid() {
    let d = temp("avoid");
    let balls = |more: &str| (0..4).map(|i| format!(r##"<mesh shape="sphere" size="0.3" pos="{{-2.6 + 1.4*(t - {i}*0.4)}} 2.5 0" color="#e4572e" {more}/>"##)).collect::<String>();
    let still = |name: &str, more: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="540" height="540" fps="10"><scene duration="4s" style="padding: 0px"><world light="soft" background="#dfe9ee" camera="0 1.2 6" look="0 1.2 0" style="position: absolute; inset: 0px"><mesh shape="box" size="1" pos="0 0.5 0" color="#3b6cff"/>{}</world><h1 style="position: absolute; left: 60px; top: 40px; width: 420px; margin: 0px; font-size: 64px; line-height: 1; color: #182028; text-align: center">Lift it up</h1></scene></film>"##, balls(more))).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        let png = d.join(format!("{name}.png"));
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "1.9", "-o", png.to_str().unwrap()]).0, 0);
        let p = image::open(&png).unwrap().to_rgba8();
        (text, p.enumerate_pixels().filter(|(x, y, c)| (130..410).contains(x) && *y < 130 && c.0[0] as i32 > c.0[2] as i32 + 60).count())
    };
    let (raw, kept) = (still("raw", ""), still("kept", "avoid=\"words\""));
    assert!(over(&raw.0).len() == 1 && raw.0.contains("4 moving spheres") && raw.0.contains("avoid=\"words\""), "{}", raw.0);
    assert!(over(&kept.0).is_empty(), "{}", kept.0);
    assert!(raw.1 > 300 && kept.1 < raw.1 / 4, "{} {}", raw.1, kept.1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_on_a_calm_wall_or_past_a_quick_speck_are_fine() {
    let d = temp("calmwall");
    let f = d.join("f.html");
    let film = |world: &str| format!(r##"<film width="540" height="540" fps="10"><scene duration="3s" style="padding: 0px"><world light="soft" camera="0 1.2 6" look="0 1.2 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="30 1 30" color="#c9d6cf"/><mesh shape="box" size="9 6 0.2" pos="0 3 -2" color="#e8dcc8"/><mesh shape="box" size="1" pos="0 0.5 0" color="#3b6cff"/>{world}</world><h1 style="position: absolute; left: 60px; top: 40px; width: 420px; margin: 0px; font-size: 64px; line-height: 1; color: #182028; text-align: center">Lift it up</h1></scene></film>"##);
    for more in ["", r##"<mesh shape="sphere" size="0.12" pos="{-14 + 14*t} 2.5 0" color="#e4572e"/>"##] {
        std::fs::write(&f, film(more)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(over(&text).is_empty(), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_ready_place_leaves_out_what_stands_behind_the_words() {
    let d = temp("setavoid");
    let f = d.join("f.html");
    let film = |more: &str| format!(r##"<film width="540" height="960" fps="10"><scene duration="3s" style="padding: 0px"><world light="soft" style="position: absolute; inset: 0px"><set name="kitchen"{more}/><thing name="cup" id="cup" scale="1.2"/><shot on="cup" height="12" angle="10" clear="top 28%" fill="0.8" still/></world><h1 style="position: absolute; left: 40px; top: 84px; width: 460px; margin: 0px; font-size: 90px; line-height: 1; color: #2b1b14; text-align: center">One lever Two cups</h1></scene></film>"##);
    std::fs::write(&f, film("")).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("words-over-3d") && text.contains("of the ready place") && text.contains("avoid=\"words\" to the <set>"), "{text}");
    let named = text.lines().find(|l| l.contains("words-over-3d")).unwrap().split(" of the ready place").next().unwrap().to_string();
    assert!(!named.rsplit("] ").next().unwrap().contains('#'), "{named}");
    std::fs::write(&f, film(" avoid=\"words\"")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && over(&text).is_empty(), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn physics_of(d: &std::path::Path, name: &str, film: &str) -> (PathBuf, String) {
    let f = d.join(format!("{name}.html"));
    std::fs::write(&f, film).unwrap();
    let (code, text) = run(&["motion", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let said = text.split("Physics in scene").nth(1).unwrap_or_default().to_string();
    (f, said)
}

fn number_after(text: &str, line: &str, word: &str) -> f64 {
    let l = text.lines().find(|l| l.trim_start().starts_with(line)).unwrap_or_else(|| panic!("no {line} in {text}"));
    l.split(word).nth(1).unwrap_or_else(|| panic!("no {word} in {l}")).split_whitespace().next().unwrap().trim_end_matches(';').parse().unwrap()
}

fn place_after(text: &str, line: &str) -> Vec<f64> {
    let l = text.lines().find(|l| l.trim_start().starts_with(line)).unwrap();
    l.split("still from").nth(1).unwrap_or_else(|| panic!("not still: {l}")).split(" at ").nth(1).unwrap().split(',').next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect()
}

const PARCELS: &str = r##"<film width="480" height="270" fps="10"><scene id="a" duration="5s" style="padding:0px"><world camera="0 2 7" look="0 1 0" light="soft" style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30"/>
<mesh id="low" shape="box" size="1.2 0.7 1" pos="0 0.35 0" color="#c98f55" lands="0.7s"/><mesh id="top" shape="box" size="0.9 0.6 0.8" pos="0.05 1 0" turn="0 15 0" color="#e4572e" lands="1.3s"/>
<mesh id="ball" shape="sphere" size="0.8" pos="-4 0.4 0" color="#2f6fed" mass="8" falls="2.4s" push="#low 3s"/></world></scene></film>"##;

#[test]
fn things_land_at_the_asked_second_in_the_place_they_are_drawn_at() {
    let d = temp("lands");
    let (_, quiet) = physics_of(&d, "quiet", &PARCELS.replace("falls=\"2.4s\" push=\"#low 3s\"", ""));
    assert!((number_after(&quiet, "#low", "lands at ") - 0.7).abs() < 0.05, "{quiet}");
    assert!((number_after(&quiet, "#top", "lands at ") - 1.3).abs() < 0.05, "{quiet}");
    assert!(quiet.contains("s on #low"), "{quiet}");
    for (id, at, size) in [("#low", [0.0, 0.35, 0.0], 0.7), ("#top", [0.05, 1.0, 0.0], 0.6)] {
        let got = place_after(&quiet, id);
        assert!(got.iter().zip(at).all(|(a, b)| (a - b).abs() <= 0.012), "{id} {got:?}");
        assert!(got[1] > at[1] - size * 0.01 - 0.005, "{id} sinks: {got:?}");
    }
    assert!(quiet.contains("Everything is still from"), "{quiet}");
    let (_, hit) = physics_of(&d, "hit", PARCELS);
    assert!((number_after(&hit, "#ball", "#low at ") - 3.0).abs() < 0.05, "{hit}");
    let word = r##"<film width="800" height="600" fps="10"><scene id="a" duration="4s"><h1 id="w" split="letters" lands="1s" stagger="0.2s" style="font-size:120px">DROP</h1></scene></film>"##;
    let (_, said) = physics_of(&d, "word", word);
    for (i, c) in "DROP".chars().enumerate() {
        assert!((number_after(&said, &format!("#w \"{c}\""), "lands at ") - (1.0 + 0.2 * i as f64)).abs() < 0.05, "{said}");
    }
    let still = |name: &str, film: &str| {
        let f = d.join(format!("{name}.html"));
        let png = d.join(format!("{name}.png"));
        std::fs::write(&f, film).unwrap();
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "3.8", "-o", png.to_str().unwrap()]).0, 0);
        image::open(&png).unwrap().to_rgba8()
    };
    let (a, b) = (still("fell", word), still("stood", &word.replace("lands=\"1s\" stagger=\"0.2s\"", "")));
    let off = a.pixels().zip(b.pixels()).filter(|(a, b)| (light_of(a) - light_of(b)).abs() > 90).count();
    assert!(off < 60, "{off}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_moment_of_a_falling_film_is_the_same_alone_and_in_a_whole_render() {
    let d = temp("sameparts");
    let f = d.join("f.html");
    std::fs::write(&f, PARCELS).unwrap();
    let shot = |at: &str, out: &str| {
        let png = d.join(out);
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
    };
    shot("3.3", "alone.png");
    shot("0.4,1.2,3.3", "many.png");
    let alone = image::open(d.join("alone.png")).unwrap().to_rgba8();
    let many: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_str().unwrap().starts_with("many")).collect();
    assert_eq!(many.len(), 3, "{many:?}");
    assert!(many.iter().any(|p| image::open(p).unwrap().to_rgba8() == alone));
    let (_, one) = physics_of(&d, "one", PARCELS);
    let (_, two) = physics_of(&d, "two", PARCELS);
    assert_eq!(one, two);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn falling_things_keep_off_solid_words_and_wrong_wishes_are_explained() {
    let d = temp("keepoff");
    let film = |solid: &str, ball: &str| format!(r##"<film width="800" height="600" fps="10"><scene id="a" duration="4s"><h1 id="w" {solid} style="position:absolute; left:100px; top:300px; font-size:120px; margin:0px">WORDS HERE</h1><div id="b" {ball} style="position:absolute; left:300px; top:20px; width:60px; height:60px; background:#f00"></div></scene></film>"##);
    let (_, on) = physics_of(&d, "on", &film("solid", "falls=\"0.5s\""));
    assert!(on.contains("on #w"), "{on}");
    assert!(place_after(&on, "#b")[1] < 320.0, "{on}");
    let (_, off) = physics_of(&d, "off", &film("", "falls=\"0.5s\""));
    assert!((place_after(&off, "#b")[1] - 570.0).abs() < 3.0, "{off}");
    for (ball, said) in [("lands=\"soon\"", "lands=\"soon\""), ("lands=\"1s\" falls=\"1s\"", "can't be on one thing"), ("falls push=\"#none 1s\"", "names nothing"), ("falls bounce=\"9\"", "bounce=\"9\"")] {
        let f = d.join("bad.html");
        std::fs::write(&f, film("", ball)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(text.contains(said), "{ball}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_glass_ball_turns_the_picture_behind_it_around() {
    let d = temp("realglass");
    let back = r##"<mesh shape="box" size="5 8 0.1" pos="-2.5 0.6 -2" color="#c81e1e"/><mesh shape="box" size="5 8 0.1" pos="2.5 0.6 -2" color="#1e3cc8"/>"##;
    let bare = world_still(&d, "bare", "light=\"soft\"", back);
    let ball = world_still(&d, "ball", "light=\"soft\"", &format!(r##"{back}<mesh shape="sphere" size="2" pos="0 0.6 0" color="#ffffff" glass/>"##));
    let red = |p: &image::RgbaImage, x: u32| { let c = p.get_pixel(x, 262).0; c[0] as i32 - c[2] as i32 };
    assert!(red(&bare, 200) > 60 && red(&bare, 280) < -60, "{} {}", red(&bare, 200), red(&bare, 280));
    assert!(red(&ball, 200) < -40 && red(&ball, 280) > 40, "{} {}", red(&ball, 200), red(&ball, 280));
    assert_eq!(bare.get_pixel(20, 240), ball.get_pixel(20, 240));
    let f = d.join("bad.html");
    std::fs::write(&f, r##"<film width="480" height="480" fps="10"><scene duration="1s"><world><mesh shape="sphere" glass="thick"/></world></scene></film>"##).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.contains("glass=\"thick\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_rendered_flat_fall_shows_the_same_places_as_its_stills() {
    let d = temp("fallrender");
    let (f, v) = (d.join("f.html"), d.join("v.mp4"));
    std::fs::write(&f, r##"<film width="640" height="480" fps="10"><style>film { background: #ffffff }</style><scene id="a" duration="2.4s" style="padding:0px"><svg viewBox="0 0 640 480" style="position:absolute; inset:0px"><rect id="low" x="280" y="400" width="80" height="80" fill="#000000" lands="0.6s"/><rect id="top" x="285" y="330" width="70" height="70" fill="#000000" lands="1.1s"/><circle id="ball" cx="60" cy="440" r="40" fill="#000000" mass="6" falls="1.3s" push="#low 1.6s"/></svg></scene></film>"##).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", v.to_str().unwrap(), "--no-blur"]);
    assert_eq!(code, 0, "{text}");
    for (n, at) in [(4, "0.4"), (9, "0.9"), (15, "1.5"), (18, "1.8"), (23, "2.3")] {
        let (a, b) = (d.join(format!("a{n}.png")), d.join(format!("b{n}.png")));
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "--no-blur", "-o", a.to_str().unwrap()]).0, 0);
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(&v).args(["-vf", &format!("select=eq(n\\,{n})"), "-frames:v", "1"]).arg(&b).status().unwrap().success());
        let (a, b) = (image::open(&a).unwrap().to_rgba8(), image::open(&b).unwrap().to_rgba8());
        assert_eq!(a.dimensions(), b.dimensions());
        let off = a.pixels().zip(b.pixels()).filter(|(a, b)| (light_of(a) - light_of(b)).abs() > 130).count();
        assert!(off < 40, "{at} s: {off} points differ");
    }
    let _ = std::fs::remove_dir_all(d);
}

const NOTED: &str = r##"<film width="800" height="800" fps="30">
<style>
film { background: #ffffff; color: #111111 }
#hall { position: absolute; left: 0px; top: 200px; width: 800px; height: 560px }
.say { position: absolute; left: 60px; top: 60px; width: 680px; font-size: 90px }
</style>
<note for="#lid">The blue is the client's.</note>
<note for=".say">Words stay on top.</note>
<scene id="main" duration="3s">
<p class="say">Good tea</p>
<svg id="hall" viewBox="0 0 800 560">
<path id="kettle" d="M200 500V200H600V500Z" fill="#cc4422"/>
<rect id="lid" x="300" y="150" width="200" height="50" fill="#2244cc"/>
<circle id="knob" cx="400" cy="130" r="20" fill="#111111"/>
</svg>
</scene>
<scene id="end" duration="2s"><h1 id="name" style="font-size: 200px">Tealo</h1></scene>
</film>"##;

fn noted(d: &std::path::Path, edits: &[(&str, &str)]) -> String {
    let f = d.join("film.html");
    let _ = std::fs::remove_dir_all(d.join(".postyframes/versions"));
    std::fs::write(&f, NOTED).unwrap();
    run(&["check", f.to_str().unwrap()]);
    let new = edits.iter().fold(NOTED.to_string(), |s, (a, b)| {
        assert!(s.contains(a), "{a}");
        s.replacen(a, b, 1)
    });
    std::fs::write(&f, new).unwrap();
    run(&["check", f.to_str().unwrap()]).1
}

#[test]
fn a_note_comes_back_when_its_element_changes_and_only_then() {
    let d = temp("notes");
    let lid = "You changed #lid:";
    for (edit, said) in [
        ((r#"y="150""#, r#"y="190""#), "moved 40 px down (y 150 → 190)"),
        (("#2244cc", "#22aa44"), "colour #2244cc → #22aa44"),
        (("top: 200px", "top: 240px"), "moved 40 px down"),
        (("<scene id=\"main\"", "<scene id=\"first\" duration=\"1s\"><h1>Hi</h1></scene><scene id=\"main\""), "starts 1.0 s later with its scene"),
        (("#hall {", "#hall { opacity: 0.5;"), "opacity 1.00 → 0.50"),
        ((r##"<rect id="lid" x="300" y="150" width="200" height="50" fill="#2244cc"/>"##, ""), "gone"),
    ] {
        let text = noted(&d, &[edit]);
        assert!(text.lines().any(|l| l.starts_with(lid) && l.contains(said) && l.ends_with("Note: The blue is the client's.")), "{edit:?}\n{text}");
    }
    let text = noted(&d, &[("font-size: 90px", "font-size: 110px")]);
    assert!(text.contains("You changed .say: letters 90 → 110 px") && !text.contains(lid), "{text}");
    for edit in [("Tealo", "Tealy"), ("#cc4422", "#cc4433"), (r#"r="20""#, r#"r="26""#), ("<scene id=\"end\"", "<!-- the end -->\n<scene id=\"end\""), (r#"x="300" y="150""#, r#"y="150" x="300""#)] {
        let text = noted(&d, &[edit]);
        assert!(!text.contains("Note:"), "{edit:?}\n{text}");
    }
    let text = noted(&d, &[("<note for=\"#lid\">The blue is the client's.</note>", "")]);
    assert!(text.contains("The note for #lid is no longer in the film. It said: The blue is the client's."), "{text}");
    let text = noted(&d, &[("for=\"#lid\"", "for=\"#lyd\"")]);
    assert!(text.contains("warning note") && text.contains("the closest is #lid"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn notes_never_change_a_picture() {
    let d = temp("notedraw");
    let (a, b) = (d.join("a.html"), d.join("b.html"));
    std::fs::write(&a, NOTED).unwrap();
    std::fs::write(&b, NOTED.lines().filter(|l| !l.starts_with("<note")).collect::<Vec<_>>().join("\n")).unwrap();
    let still = |f: &std::path::Path| {
        let png = f.with_extension("png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "1", "-o", png.to_str().unwrap()]).0, 0);
        std::fs::read(png).unwrap()
    };
    assert_eq!(still(&a), still(&b));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_and_one_element_go_back() {
    let d = temp("back");
    let changed = [("#2244cc", "#22aa44"), ("Good tea", "Bad tea"), (r#"y="150""#, r#"y="190""#)];
    noted(&d, &changed);
    let f = d.join("film.html");
    let name = f.to_str().unwrap();
    let edited = std::fs::read_to_string(&f).unwrap();
    let (_, text) = run(&["diff", name]);
    assert!(text.contains("#lid: moved 40 px down") && text.contains("words \"Good tea\" → \"Bad tea\"") && text.contains("2 changed"), "{text}");
    let (code, text) = run(&["back", name, "1", "#lid"]);
    let now = std::fs::read_to_string(&f).unwrap();
    assert!(code == 0 && now.contains("#2244cc") && now.contains(r#"y="150""#) && now.contains("Bad tea"), "{text}\n{now}");
    assert!(run(&["back", name, "1"]).0 == 0 && std::fs::read_to_string(&f).unwrap() == NOTED);
    assert!(run(&["back", name, "2"]).0 == 0 && std::fs::read_to_string(&f).unwrap() == edited);
    let (_, text) = run(&["back", name]);
    assert!(text.contains("changed #lid"), "{text}");
    let (code, text) = run(&["back", name, "99"]);
    assert!(code != 0 && text.contains("version 99") && text.contains("Kept: 1, 2"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn state_tells_where_a_film_stands() {
    let d = temp("state");
    let f = d.join("film.html");
    let name = f.to_str().unwrap();
    std::fs::write(&f, NOTED).unwrap();
    let (code, text) = run(&["state", name]);
    assert!(code == 0 && text.chars().count() < 1500, "{text}");
    for part in ["film.html: 5.0 s, 800×800, 30 fps, 2 scenes", "0.0–3.0 main", "#kettle 19%", "\"Good tea\" 90 px", "#name \"Tealo\" 200 px", "The blue is the client's.", "No `look` at it yet"] {
        assert!(text.contains(part), "{part} missing in\n{text}");
    }
    let png = d.join("look.png");
    run(&["look", name, "-o", png.to_str().unwrap()]);
    assert!(run(&["state", name]).1.contains("nothing changed since"));
    std::fs::write(&f, NOTED.replace("Tealo", "Teala").replace("M200 500", "M240 500")).unwrap();
    let (_, text) = run(&["state", name]);
    assert!(text.contains("not looked at:") && text.contains("Tealo") && text.contains("#kettle"), "{text}");
    run(&["still", name, "--at", "4", "-o", png.to_str().unwrap()]);
    let (_, text) = run(&["state", name]);
    assert!(text.contains("#kettle:") && !text.contains("words \"Tealo\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn check_asks_only_what_a_look_can_answer() {
    let d = temp("doubts");
    let f = d.join("film.html");
    let name = f.to_str().unwrap();
    std::fs::write(&f, NOTED.replace("<circle", "<rect x=\"250\" y=\"260\" width=\"60\" height=\"80\" fill=\"#ffffff\"/><circle").replace(r#"<path id="kettle""#, r#"<g id="kettle"><path"#).replace("</svg>", "</g></svg>")).unwrap();
    let (_, text) = run(&["check", name]);
    assert!(text.contains("in what can be measured") && text.contains("#kettle, drawn by hand: would someone who knows nothing of the film name it so?") && text.contains("postyframes doubts"), "{text}");
    let png = d.join("doubts.png");
    let (code, text) = run(&["doubts", name, "-o", png.to_str().unwrap()]);
    assert!(code == 0 && text.contains("#kettle") && image::open(&png).unwrap().width() > 200, "{text}");
    let (_, text) = run(&["check", name]);
    assert!(!text.contains("Not measured"), "{text}");
    std::fs::write(&f, NOTED.replace("id=\"kettle\"", "id=\"part\"").replace("id=\"lid\"", "id=\"part2\"")).unwrap();
    let (_, text) = run(&["check", name]);
    assert!(!text.contains("Not measured"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_writes_the_wishes_of_the_brief_as_notes() {
    let d = temp("wishes");
    std::fs::write(d.join("brief.md"), "# Brief\n\n## 1. Tealo (tea shop)\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Good tea\" / \"Tealo\"\n- **Colours:** Red (#CC4422), white (#FFFFFF)\n- **What is seen and moves:** A kettle pours. The name must never be cut in two lines.\n").unwrap();
    let out = d.join("film1.html");
    let (code, text) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", out.to_str().unwrap()]);
    let film = std::fs::read_to_string(&out).unwrap();
    assert!(code == 0 && film.contains(">The name must never be cut in two lines.</note>") && text.contains("<note>"), "{text}\n{film}");
    assert!(!run(&["check", out.to_str().unwrap()]).1.contains("warning note"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_fresh_reader_names_the_drawn_things() {
    let d = temp("retell");
    let f = d.join("film.html");
    let name = f.to_str().unwrap();
    std::fs::write(&f, NOTED.replace("<circle", "<rect x=\"250\" y=\"260\" width=\"60\" height=\"80\" fill=\"#ffffff\"/><text x=\"320\" y=\"400\" font-size=\"80\" fill=\"#ffff00\">KETTLE</text><circle").replace(r#"<path id="kettle""#, r#"<g id="kettle"><path"#).replace("</svg>", "</g></svg>")).unwrap();
    let out = d.join("p");
    let (code, text) = run(&["retell", name, "-o", out.to_str().unwrap()]);
    let given = text.split("---").nth(1).unwrap().replace(std::fs::canonicalize(&out).unwrap().to_str().unwrap(), "");
    assert!(code == 0 && given.contains("at most four words") && given.contains("1.png") && !given.contains("kettle") && !given.contains("film"), "{text}");
    let picture = image::open(out.join("1.png")).unwrap().to_rgb8();
    assert!(!picture.pixels().any(|p| p.0[0] > 220 && p.0[1] > 220 && p.0[2] < 60), "the word is still in the picture");
    let a = d.join("a.json");
    std::fs::write(&a, r#"{"1": "red cooking pot"}"#).unwrap();
    let (code, text) = run(&["retell", name, "--answers", a.to_str().unwrap()]);
    assert!(code == 0 && text.contains("#kettle: meant as kettle, seen as red cooking pot") && text.contains("hint"), "{text}");
    assert!(!run(&["check", name]).1.contains("knows nothing"));
    assert!(run(&["state", name]).1.contains("#kettle: meant as kettle, seen as red cooking pot"));
    let _ = std::fs::remove_dir_all(d);
}

fn changes(text: &str) -> Vec<(f64, f64)> {
    let share = |s: &str| if s.contains("under 1%") { 0.5 } else { s.split('%').next().unwrap().split_whitespace().last().unwrap().parse().unwrap() };
    text.split("How much of the picture changes").nth(1).unwrap().lines().filter(|l| l.contains(" s  ")).map(|l| {
        let (when, rest) = l.split_once(" s  ").unwrap();
        (when.split('–').next().unwrap().trim().parse().unwrap(), share(rest))
    }).collect()
}

#[test]
fn motion_tells_how_much_of_the_picture_changes() {
    let d = temp("change");
    let f = d.join("a.html");
    std::fs::write(&f, r##"<film width="400" height="400" fps="30"><scene duration="4s" style="background: #ffffff"><svg viewBox="0 0 400 400" style="position:absolute; left:0; top:0; width:400px"><rect x="{min(t, 2) * 100}" y="0" width="200" height="400" fill="#000000"/></svg></scene></film>"##).unwrap();
    let (code, text) = run(&["motion", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let all = changes(&text);
    assert!((9.0..16.0).contains(&all[0].1) && all.last().unwrap().1 < 1.0 && (all.last().unwrap().0 - 2.0).abs() < 0.3, "{text}");
    assert!(text.contains("The first quarter second: 1"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_that_is_alive_never_lets_the_3d_camera_stand() {
    let d = temp("alive3d");
    let f = d.join("a.html");
    let say = |film: &str, world: &str, shot: &str| {
        std::fs::write(&f, format!(r##"<film width="320" height="320" fps="30" {film}><scene duration="5s"><world light="studio" style="position:absolute; left:0; top:0; width:320px; height:320px" {world}><mesh id="box" shape="box" size="1" pos="0 0.5 0" color="#e4572e"/><shot on="box" move="orbit" by="20" over="1s" angle="10" height="12" {shot}/></world></scene></film>"##)).unwrap();
        run(&["motion", f.to_str().unwrap()])
    };
    let turns = |film: &str, world: &str, shot: &str| {
        let (code, text) = say(film, world, shot);
        assert_eq!(code, 0, "{text}");
        text.lines().rfind(|l| l.contains("the 3D camera turns ")).map_or(0.0, |l| l.split("the 3D camera turns ").nth(1).unwrap().split('°').next().unwrap().parse::<f64>().unwrap())
    };
    let (plain, alive, stands, fast) = (turns("", "", ""), turns("alive=\"yes\"", "", ""), turns("alive=\"yes\"", "", "drift=\"0\""), turns("", "drift=\"8\"", ""));
    let made = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, made.replace("move=\"orbit\" by=\"20\" over=\"1s\"", "").replace("drift=\"8\"", "")).unwrap();
    let (code, text) = run(&["motion", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("Nothing moves: 0.0–5.0 s"), "a shot without a move stands still: {text}");
    assert!(plain > 2.0 && plain < 3.6 && alive > 3.0 && stands < 0.5 && fast > 6.5, "{plain} {alive} {stands} {fast}");
    let (code, text) = say("alive=\"maybe\"", "", "");
    assert!(code != 0 && text.contains("alive"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_flat_drawing_comes_closer_and_stays_off_the_words() {
    let d = temp("aliveflat");
    let f = d.join("a.html");
    let film = |alive: &str| std::fs::write(&f, format!(r##"<film width="400" height="600" fps="30" {alive}><style>film {{ background: #fff; color: #111 }}</style><scene duration="5s"><h1 id="w" style="position:absolute; left:40px; top:40px; font-size:50px">Good tea</h1><svg id="pot" viewBox="0 0 300 300" style="position:absolute; left:50px; top:180px; width:300px"><circle cx="150" cy="150" r="130" fill="#c8421f"/></svg></scene><scene duration="2s"><h1>Tea</h1></scene></film>"##)).unwrap();
    let size = |t: &str| {
        let png = d.join("a.png");
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap(), "--big"]);
        let img = image::open(&png).unwrap().to_rgba8();
        let rows: Vec<u32> = (0..img.height()).filter(|y| (0..img.width()).any(|x| { let p = img.get_pixel(x, *y).0; p[0] > 150 && p[1] < 110 })).collect();
        (rows[0], rows[rows.len() - 1] - rows[0])
    };
    film("");
    let (a, b) = (size("0.5"), size("4.5"));
    assert_eq!(a, b);
    film("alive=\"yes\"");
    let (a, b) = (size("0.5"), size("4.5"));
    assert!(b.1 > a.1 + 10 && b.0 > 110, "{a:?} {b:?}");
    let (_, text) = run(&["motion", f.to_str().unwrap()]);
    assert!(text.contains("comes slowly closer"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_part_of_a_drawing_is_taken_over_by_the_next_scene() {
    let d = temp("takeover");
    let f = d.join("a.html");
    let film = |id: &str| std::fs::write(&f, format!(r##"<film width="400" height="400" fps="30"><scene duration="2s" style="background: #ffffff"><svg viewBox="0 0 400 400" style="position:absolute; left:0; top:0; width:400px"><g id="jar"><rect x="20" y="20" width="80" height="80" fill="#ff0000"/></g></svg></scene><scene duration="2s" style="background: #ffffff"><svg join="#{id}" viewBox="0 0 80 80" style="position:absolute; left:220px; top:220px; width:160px"><rect x="0" y="0" width="80" height="80" fill="#ff0000"/></svg></scene></film>"##)).unwrap();
    let place = |t: &str| {
        let png = d.join("a.png");
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", png.to_str().unwrap(), "--big"]);
        let img = image::open(&png).unwrap().to_rgba8();
        let red: Vec<(u32, u32)> = img.enumerate_pixels().filter(|(_, _, p)| p.0[0] > 200 && p.0[1] < 60).map(|(x, y, _)| (x, y)).collect();
        [red.iter().map(|p| p.0).min().unwrap() as f64, red.iter().map(|p| p.1).min().unwrap() as f64, red.iter().map(|p| p.0).max().unwrap() as f64]
    };
    film("jar");
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 6.0);
    let (before, first, end) = (place("1.9"), place("2.0"), place("3.5"));
    assert!(near(before, first) && near(end, [220.0, 220.0, 379.0]), "{before:?} {first:?} {end:?}");
    film("jug");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("warning attribute") && text.contains("id=\"jug\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_gives_the_opening_movement_and_carries_the_object_into_the_close() {
    let d = temp("startalive");
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    let write = |head: &str, seen: &str| {
        let _ = std::fs::remove_file(&f);
        std::fs::write(&b, format!("# {head}\n\n## 1. Kettle (tea)\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Worth the wait\" / \"By post\" / \"Kettle\"\n- **Mood:** Calm\n- **Colours:** Cream (#F6EAD8), brown (#2A1C14), red (#C8421F)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        (text, std::fs::read_to_string(&f).unwrap())
    };
    let (said, film) = write("One flat film", "A teapot tilts and pours.");
    assert!(film.contains("alive=\"yes\"") && film.contains("join=\"#teapot\"") && said.contains("goes on into the close"), "{film}");
    let (said, film) = write("One 3D film", "A suitcase stands on the floor. The camera comes closer.");
    assert!(film.contains("alive=\"yes\"") && said.contains("in the first quarter second"), "{said}\n{film}");
    let first = |t: &str| t.split("The first quarter second: ").nth(1).unwrap().split('%').next().unwrap().trim_start_matches("under ").parse::<f64>().unwrap();
    let new = first(&run(&["motion", f.to_str().unwrap()]).1);
    assert!(new >= 15.0, "{new}\n{film}");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

const PRICED: &str = r##"<film width="320" height="320" fps="30"><style>film { background: #123; color: #fff } h1 { font-size: 40px }</style>
<source name="price" from="prices.json" at="pro.monthly" as="$0"/>
<scene id="a" duration="2s" camera="1.05"><h1 id="t">Harbor Pro</h1></scene>
<scene id="b" duration="2s" camera="1.05"><h1 id="cost">{{price}}</h1><p>a month</p></scene></film>"##;

fn frames(file: &std::path::Path) -> Vec<String> {
    let out = Command::new("ffmpeg").args(["-v", "error", "-i", file.to_str().unwrap(), "-map", "0:v", "-f", "framemd5", "-"]).output().unwrap();
    String::from_utf8(out.stdout).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect()
}

#[test]
fn check_with_data_reads_every_row_and_names_it() {
    let d = temp("rows-all");
    let f = d.join("f.html");
    let c = d.join("people.csv");
    std::fs::write(&f, r#"<film width="320" height="320" fps="30"><style>film { background: #123; color: #fff } h1 { font-size: 40px; white-space: nowrap }</style><scene id="a" duration="2s" camera="1.05"><h1 id="who">{{name}}</h1></scene></film>"#).unwrap();
    std::fs::write(&c, "name\nAda\nBo\nMaximiliane von Hohenzollern\nEve\n").unwrap();
    let (file, data) = (f.to_str().unwrap(), c.to_str().unwrap());
    let (code, text) = run(&["check", file, "--data", data]);
    assert_eq!(code, 1, "{text}");
    assert!(text.lines().filter(|l| l.contains("error ")).all(|l| l.starts_with("row 3 (Maximiliane von Hohenzollern): ")), "{text}");
    assert!(text.contains("4 rows of") && text.contains("1 with errors"), "{text}");
    assert_eq!(run(&["check", file, "--data", data, "--row", "1"]).0, 0);
    let (code, text) = run(&["check", file, "--data", data, "--json"]);
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert!(code == 1 && v["rows"].as_array().unwrap().len() == 4 && v["rows"][2]["errors"].as_u64().unwrap() > 0 && v["rows"][0]["errors"] == 0, "{text}");
}

#[test]
fn a_value_comes_from_a_file_beside_the_film() {
    let d = temp("source");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    std::fs::write(d.join("prices.json"), r#"{"pro":{"monthly":1200},"plans":[{"name":"Team","price":39.5}]}"#).unwrap();
    std::fs::write(d.join("sales.csv"), "month,orders\nJan,310\nFeb,420\n").unwrap();
    let with = |tag: &str| {
        std::fs::write(&f, PRICED.replace(r##"at="pro.monthly" as="$0""##, tag)).unwrap();
        run(&["facts", file, "--at", "3"]).1
    };
    assert!(with(r#"at="pro.monthly" as="$0,000""#).contains("$1,200"));
    assert!(with(r#"at="plans[name=Team].price" as="$0.00""#).contains("$39.50"));
    std::fs::write(&f, PRICED.replace("prices.json", "sales.csv").replace("pro.monthly", "last.orders").replace("$0", "0 orders")).unwrap();
    assert!(run(&["facts", file, "--at", "3"]).1.contains("420 orders"));
    assert!(run(&["facts", file, "--at", "3", "--set", "price=free"]).1.contains("free"));
    for (from, to, say) in [("pro.monthly", "pro.yearly", vec!["yearly", "monthly"]), ("prices.json", "price.json", vec!["price.json", "prices.json"]), ("prices.json", "https://example.com/p.json", vec!["is on the web", "files beside it"])] {
        std::fs::write(&f, PRICED.replace(from, to)).unwrap();
        let (code, text) = run(&["check", file]);
        assert!(code != 0 && say.iter().all(|s| text.contains(s)), "{to}: {text}");
    }
}

#[test]
fn stale_names_the_old_video_and_refresh_changes_only_what_it_must() {
    let d = temp("stale");
    let films = d.join("films");
    std::fs::create_dir_all(&films).unwrap();
    let put = |name: &str, text: &str| std::fs::write(films.join(name), text).unwrap();
    put("prices.json", r#"{"pro":{"monthly":12},"team":{"monthly":40,"seats":5}}"#);
    put("one.html", PRICED);
    put("two.html", &PRICED.replace("pro.monthly", "team.monthly"));
    put("three.html", &PRICED.replace("pro.monthly", "team.seats").replace("$0", "0 seats").replace("a month", "for 1,200 berths in 3 steps"));
    let (dir, old, new) = (films.to_str().unwrap(), d.join("old"), d.join("new"));
    let all: Vec<String> = ["one", "two", "three"].iter().map(|n| films.join(format!("{n}.html")).to_string_lossy().to_string()).collect();
    let (code, text) = run(&["render", &all[0], &all[1], &all[2], "-o", old.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = run(&["stale", dir]);
    assert!(code == 0 && text.contains("0 out of date") && text.contains("1,200 berths") && !text.contains("3 steps"), "{text}");
    put("prices.json", r#"{"pro":{"monthly":15},"team":{"monthly":40}}"#);
    let (code, text) = run(&["stale", dir]);
    assert_eq!(code, 1, "{text}");
    for c in ["one.html  OUT OF DATE", "was \"$12\"", "says \"$15\"", "on screen 2.0", "three.html  SOURCE GONE", "It has: monthly", "1 out of date"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    assert!(!text.contains("two.html  ") && !text.contains("1,200 berths"), "{text}");
    let v: serde_json::Value = serde_json::from_str(run(&["stale", dir, "--json"]).1.trim()).unwrap();
    assert!(v.is_object(), "{v}");
    let before = std::fs::read(old.join("one.mp4")).unwrap();
    let (code, text) = run(&["refresh", dir, "-o", new.to_str().unwrap()]);
    assert!(code == 1 && text.contains("not made") && text.contains("nothing was published"), "{text}");
    let made: Vec<_> = std::fs::read_dir(&new).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".mp4")).collect();
    assert_eq!(made, ["one.mp4"]);
    assert_eq!(std::fs::read(old.join("one.mp4")).unwrap(), before);
    let (a, b) = (frames(&old.join("one.mp4")), frames(&new.join("one.mp4")));
    assert!(a.len() == 120 && b.len() == 120 && a[..60] == b[..60] && a[60..] != b[60..]);
    assert!(run(&["stale", dir]).1.contains("0 out of date"));
}

#[test]
fn a_changed_row_or_translation_makes_its_video_out_of_date() {
    let d = temp("stale-rows");
    let f = d.join("f.html");
    let (w, o) = (d.join("words.csv"), d.join("out"));
    std::fs::write(&f, PRICED.replace(r##"<source name="price" from="prices.json" at="pro.monthly" as="$0"/>"##, "")).unwrap();
    std::fs::write(&w, "key,en,de\nprice,Now 12,Jetzt 12\n").unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "--languages", w.to_str().unwrap(), "-o", o.to_str().unwrap()]);
    assert!(code == 0 && o.join("f-en.mp4").exists() && o.join("f-de.mp4").exists(), "{text}");
    std::fs::write(&w, "key,en,de\nprice,Now 12,Nur 12\n").unwrap();
    let (code, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(code == 1 && text.contains("f-de.mp4") && text.contains("1 out of date") && text.contains("Nur 12"), "{text}");
}

#[test]
fn every_language_is_checked_and_the_room_is_told_in_letters() {
    let d = temp("languages");
    let f = d.join("f.html");
    let w = d.join("words.csv");
    std::fs::write(&f, r#"<film width="540" height="540" fps="30"><style>film { background: #123; color: #fff } h1 { font-size: 50px; white-space: nowrap; margin: 0; position: absolute; left: 40px; top: 60px } .r { position: absolute; left: 40px; top: 300px; width: 460px; display: flex; gap: 20px; font-size: 36px }</style>
<scene id="a" duration="4s" camera="1.03"><h1 id="head" mirror="rtl">{{head}}</h1><div class="r"><icon name="arrow-right" id="go" style="width:40px;height:40px"/><div id="to">{{to}}</div></div></scene></film>"#).unwrap();
    std::fs::write(&w, "key,en,de,ar,ja\nhead,Order today,Geschwindigkeitsbegrenzung,اطلب اليوم,今日中に注文\nto,Home,Heim,المنزل,お家へ\n").unwrap();
    let (file, words) = (f.to_str().unwrap(), w.to_str().unwrap());
    let (code, text) = run(&["check", file, "--languages", words]);
    assert_eq!(code, 1, "{text}");
    for c in ["en  fits", "de  1 to fix", "26 letters", "room for ", "on 1 line", "ar  fits, runs from the right", "#go may point along the reading", "was not checked"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    let room: usize = text.split("room for ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!((8..26).contains(&room), "{text}");
    std::fs::write(&w, format!("key,en,de\nhead,Order today,{}\nto,Home,Heim\n", "Bestellen heute noch einfach".chars().take(room - 2).collect::<String>())).unwrap();
    assert_eq!(run(&["check", file, "--languages", words]).0, 0);
    let picture = d.join("all.png");
    assert_eq!(run(&["still", file, "--languages", words, "--at", "1", "-o", picture.to_str().unwrap()]).0, 0);
    assert!(picture.exists());
    let (code, text) = run(&["check", file, "--languages", words, "--language", "fr"]);
    assert!(code != 0 && text.contains("en, de"), "{text}");
}

#[test]
fn a_right_to_left_film_turns_round_and_mirror_moves_a_placed_box() {
    let d = temp("rtl");
    let f = d.join("f.html");
    let film = |dir: &str, m: &str| {
        std::fs::write(&f, format!(r#"<film width="400" height="400" fps="30"{dir}><style>film {{ background: #123; color: #fff }}</style><scene id="a" duration="2s"><div id="box"{m} style="position:absolute;left:20px;top:40px;width:100px;height:60px;background:#e44">A</div></scene></film>"#)).unwrap();
        run(&["facts", f.to_str().unwrap(), "--at", "1"]).1.lines().find(|l| l.contains("#box")).unwrap().to_string()
    };
    let plain = film("", "");
    assert_eq!(plain, film("", " mirror=\"rtl\""));
    let turned = film(" dir=\"rtl\"", " mirror=\"rtl\"");
    let x = |l: &str| l.split("  x ").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap();
    assert!(x(&plain) < 60.0 && x(&turned) > 280.0, "{plain}\n{turned}");
}

#[test]
fn an_agent_keeps_films_true_over_mcp() {
    let d = temp("mcp-truth");
    let f = d.join("f.html");
    let w = d.join("words.csv");
    std::fs::write(&f, PRICED.replace(r##"<source name="price" from="prices.json" at="pro.monthly" as="$0"/>"##, "")).unwrap();
    std::fs::write(&w, "key,en,de\nprice,Now 12,Jetzt 12\n").unwrap();
    let ask = |id: u32, name: &str, args: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}).to_string();
    let lines = [ask(1, "check", serde_json::json!({"film": f, "languages": w})), ask(2, "render", serde_json::json!({"film": f, "languages": w, "language": "de", "out": d.join("de.mp4")})), ask(3, "stale", serde_json::json!({"folder": d}))].join("\n") + "\n";
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), lines.as_bytes()).unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let all: Vec<serde_json::Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let text = |n: usize| all[n]["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(all.len() == 3 && all.iter().all(|a| a["result"]["isError"] == false), "{out}");
    assert!(text(0).contains("de  fits") && d.join("de.mp4").exists() && text(2).contains("0 out of date"), "{out}");
}

#[test]
fn going_back_keeps_the_data_file_and_can_be_undone() {
    let d = temp("backdata");
    let f = d.join("f.html");
    let p = f.to_str().unwrap();
    std::fs::write(&f, "<film width=\"320\" height=\"180\" fps=\"30\"><source name=\"price\" from=\"prices.json\" at=\"pro\" as=\"$0\"/><style>p { font-size: 40px } scene { background: #fff }</style><note for=\"#p\">The client said $12.</note><scene src=\"s.html\"/></film>").unwrap();
    let part = |w: &str| std::fs::write(d.join("s.html"), format!("<scene id=\"a\" duration=\"1s\"><p id=\"p\">{w} {{{{price}}}}</p></scene>")).unwrap();
    part("Only");
    std::fs::write(d.join("prices.json"), "{\"pro\": 12}").unwrap();
    let video = d.join("v.mp4");
    let (code, text) = run(&["render", p, "-o", video.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    part("Just");
    std::fs::write(d.join("prices.json"), "{\"pro\": 15}").unwrap();
    let (_, text) = run(&["diff", p]);
    assert!(text.contains("\"Only $12\" → \"Just $15\""), "{text}");
    let (code, text) = run(&["back", p, "1"]);
    assert!(code == 0 && text.contains("prices.json changed since then and was not taken back"), "{text}");
    assert!(std::fs::read_to_string(d.join("s.html")).unwrap().contains("Only") && std::fs::read_to_string(d.join("prices.json")).unwrap().contains("15"));
    let undo = text.split("f.html ").nth(2).and_then(|t| t.split('`').next()).unwrap().to_string();
    let (code, text) = run(&["back", p, &undo]);
    assert_eq!(code, 0, "{text}");
    assert!(std::fs::read_to_string(d.join("s.html")).unwrap().contains("Just"), "{undo} {text}");
    let (code, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(code == 1 && text.contains("was \"$12\"") && !text.contains("typed by hand"), "{text}");
    let new = d.join("new");
    let (code, text) = run(&["refresh", d.to_str().unwrap(), "-o", new.to_str().unwrap()]);
    assert!(code == 0 && new.join("v.mp4").is_file(), "{text}");
    let (code, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(code == 0 && text.contains("1 video says what its sources say"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn page_film(name: &str, body: &str) -> (PathBuf, PathBuf) {
    let d = temp(name);
    let f = d.join("f.html");
    std::fs::write(&f, format!("<film width=\"320\" height=\"240\" fps=\"30\" style=\"background: #ffffff\">{body}</film>")).unwrap();
    (d, f)
}

fn page_facts(f: &std::path::Path, t: &str) -> String {
    let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", t]);
    assert_eq!(code, 0, "{text}");
    text
}

#[test]
fn a_script_builds_elements_and_moves_them_on_film_time() {
    let (d, f) = page_film("page-build", r##"<scene id="s" duration="2s" style="padding: 0px"><p id="n" style="position: absolute; left: 10px; top: 10px; margin: 0px">zero</p><svg id="v" viewBox="0 0 320 240" style="position: absolute; inset: 0px"></svg>
<script>
const box = document.createElement("div");
box.id = "box";
box.style.cssText = "position: absolute; left: 0px; top: 100px; width: 40px; height: 40px; background: #ff0000";
document.querySelector("#s").appendChild(box);
const dot = document.createElementNS("http://www.w3.org/2000/svg", "circle");
dot.setAttribute("id", "dot"); dot.setAttribute("r", 10); dot.setAttribute("cy", 200);
document.getElementById("v").append(dot);
function tick(ms) { box.style.transform = `translateX(${ms / 10}px)`; dot.setAttribute("cx", 20 + ms / 10); requestAnimationFrame(tick); }
requestAnimationFrame(tick);
setTimeout(() => { document.querySelector("#n").textContent = "one second"; }, 1000);
setTimeout(() => box.remove(), 1500);
</script></scene>"##);
    let (early, late, end) = (page_facts(&f, "0.5"), page_facts(&f, "1.2"), page_facts(&f, "1.8"));
    assert!(early.contains("#box  x 50  y 100  40×40") && early.contains("\"zero\""), "{early}");
    assert!(late.contains("#box  x 120  y 100  40×40") && late.contains("\"one second\"") && !late.contains("\"zero\""), "{late}");
    assert!(late.contains("#dot  x 130  y 190  20×20"), "{late}");
    assert!(!end.contains("#box") && end.contains("#dot"), "{end}");
    let (_, told) = run(&["motion", f.to_str().unwrap()]);
    assert!(told.contains("#box") && told.contains("px right") && told.contains("#v › #dot"), "{told}");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_script_film_is_the_same_in_any_order() {
    let (d, f) = page_film("page-order", r##"<scene id="a" duration="1s"><svg id="v" viewBox="0 0 100 100" style="width: 200px"></svg><script>
let x = 0; const v = document.querySelector("#v");
eachFrame(() => { x = (x * 7 + Math.random() * 40) % 90; v.innerHTML = `<rect id="r" x="${x}" y="${x / 2}" width="10" height="10" fill="#e4572e"/>`; });
</script></scene><scene id="b" duration="1s"><p id="c">0</p><script>let n = 0; setInterval(() => { n++; document.querySelector("#c").textContent = n; }, 100);</script></scene>"##);
    let one = |t: &str, name: &str| {
        let o = d.join(name);
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", t, "--big", "-o", o.to_str().unwrap()]).0, 0);
        std::fs::read(o).unwrap()
    };
    let (late, early) = (one("1.75", "l1.png"), one("0.6", "e1.png"));
    assert_eq!(early, one("0.6", "e2.png"));
    assert_eq!(late, one("1.75", "l2.png"));
    assert_ne!(early, one("0.7", "e3.png"));
    assert!(page_facts(&f, "1.75").contains("\"7\""));
    let shown = |t: &str| page_facts(&f, t).lines().find(|l| l.contains("#r")).unwrap().to_string();
    assert_eq!(shown("0.5"), shown("0.5"));
    assert_ne!(shown("0.5"), shown("0.6"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_script_can_import_modules_next_to_the_film() {
    let (d, f) = page_film("page-module", r##"<script type="importmap">{ "imports": { "shapes": "./lib/shapes.js" } }</script><scene id="s" duration="1s"><script type="module">
import { bar } from "shapes"; import size from "./size.js";
const data = await (await fetch("data.json")).json();
data.forEach((v, i) => document.querySelector("#s").append(bar(i, v * size)));
</script></scene>"##);
    std::fs::create_dir_all(d.join("lib")).unwrap();
    std::fs::write(d.join("lib/shapes.js"), "import { colour } from './colour.js';\nexport const bar = (i, w) => { const e = document.createElement('div'); e.id = 'b' + i; e.style.cssText = `width: ${w}px; height: 20px; background: ${colour}`; return e; };").unwrap();
    std::fs::write(d.join("lib/colour.js"), "export const colour = '#2f6f5e';").unwrap();
    std::fs::write(d.join("size.js"), "export default 10;").unwrap();
    std::fs::write(d.join("data.json"), "[3, 7]").unwrap();
    let text = page_facts(&f, "0.5");
    assert!(text.contains("#b0") && text.contains("30×20") && text.contains("70×20"), "{text}");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("\"./size.js\"", "\"sizes\"")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("sizes"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_the_page_lacks_is_named_with_the_line_and_a_way_out() {
    let (d, f) = page_film("page-lacks", r##"<script src="lib.js"></script><scene id="s" duration="1s"><canvas id="k" width="100" height="100"></canvas>
<script>START</script></scene>"##);
    std::fs::write(d.join("lib.js"), "function three() {\n  const c = document.querySelector('#k');\n  return c.getContext('webgl');\n}\nfunction odd() {\n  return document.querySelector('#s').animateNow();\n}\n").unwrap();
    let film = std::fs::read_to_string(&f).unwrap();
    let wrong = |code: &str| {
        std::fs::write(&f, film.replace("START", code)).unwrap();
        let (c, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(c, 1, "{text}");
        text
    };
    let text = wrong("three()");
    assert!(text.contains("getContext(\"webgl\")") && text.contains("lib.js line 3") && text.contains("Your line: 2") && text.contains("<world>"), "{text}");
    let text = wrong("odd()");
    assert!(text.contains("<scene>.animateNow") && text.contains("lib.js line 6"), "{text}");
    let text = wrong("document.querySelector('#k').getContext('2d').getImageData(0, 0, 1, 1)");
    assert!(text.contains("getImageData()"), "{text}");
    let text = wrong("fetch('https://example.com/a.json')");
    assert!(text.contains("network") || text.contains("web"), "{text}");
    let text = wrong("fetch('../../outside.txt')");
    assert!(text.contains("outside.txt"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_page_script_can_not_hang_a_render() {
    for (name, code) in [("loop", "document.title; while (true) {}"), ("timers", "function again() { setTimeout(again, 0); } again();"), ("promises", "document.title; const go = () => Promise.resolve().then(go); go();")] {
        let (d, f) = page_film(&format!("page-hang-{name}"), &format!("<scene id=\"s\" duration=\"1s\"><p>Hi</p><script>{code}</script></scene>"));
        let start = std::time::Instant::now();
        let (c, text) = run(&["check", f.to_str().unwrap()]);
        assert!(c == 1 && start.elapsed().as_secs() < 60, "{name} {text}");
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_canvas_is_drawn_and_its_shapes_are_facts() {
    let (d, f) = page_film("page-canvas", r##"<scene id="s" duration="2s" style="padding: 0px"><canvas id="k" width="320" height="240" style="position: absolute; left: 0px; top: 0px"></canvas><script>
const c = document.querySelector("#k").getContext("2d");
eachFrame((t) => { c.clearRect(0, 0, 320, 240); c.fillStyle = "#ff0000"; c.fillRect(20 + t * 100, 50, 40, 40); c.save(); c.translate(100, 200); c.scale(2, 2); c.beginPath(); c.arc(0, 0, 10, 0, Math.PI * 2); c.fillStyle = "rgb(0, 0, 255)"; c.fill(); c.restore(); });
</script></scene>"##);
    let o = d.join("a.png");
    assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "1", "--big", "-o", o.to_str().unwrap()]).0, 0);
    let p = image::open(&o).unwrap().to_rgba8();
    assert_eq!(p.get_pixel(140, 70).0, [255, 0, 0, 255]);
    assert_eq!(p.get_pixel(100, 200).0, [0, 0, 255, 255]);
    assert_eq!(p.get_pixel(40, 70).0, [255, 255, 255, 255]);
    let text = page_facts(&f, "1");
    assert!(text.contains("x 120  y 50  40×40") && text.contains("x 80  y 180  40×40"), "{text}");
    let (_, told) = run(&["motion", f.to_str().unwrap()]);
    assert!(told.contains("px right"), "{told}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drawing_made_for_every_frame_is_one_moving_shape() {
    let (d, f) = page_film("draw-frames", r##"<script>function dot(t, k) { return k === 30 ? "" : `<circle cx="${20 + 100 * t}" cy="60" r="10" fill="#ff0000"/>`; }</script><scene id="a" duration="1s"><p>One</p></scene><scene id="s" duration="2s" style="padding: 0px"><svg id="v" viewBox="0 0 320 240" style="position: absolute; inset: 0px"><draw js="dot" id="d"/></svg></scene>"##);
    let (early, gap, late) = (page_facts(&f, "1.5"), page_facts(&f, "2"), page_facts(&f, "2.5"));
    assert!(early.contains("x 60  y 50  20×20") && late.contains("x 160  y 50  20×20"), "{early}\n{late}");
    assert!(!gap.contains("y 50  20×20"), "{gap}");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("k === 30", "false")).unwrap();
    let (_, told) = run(&["motion", f.to_str().unwrap()]);
    let lines = told.lines().filter(|l| l.contains("#v ›")).count();
    assert!(lines == 1 && told.contains("px right"), "{told}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_story_and_a_script_share_a_scene_or_say_why_not() {
    let (d, f) = page_film("page-story", r##"<scene id="s" duration="3s"><h1 id="hook">Hi</h1><div id="box"><p id="n">0</p><svg id="v" viewBox="0 0 100 20" style="width: 200px"></svg></div><story>
read #hook
remove #hook
</story><script>
document.querySelector("#v").innerHTML = '<rect id="r" width="10" height="10"/>';
eachFrame((t) => { document.querySelector("#r").setAttribute("width", 10 + t * 10); });
</script></scene>"##);
    assert!(page_facts(&f, "2").contains("#r"));
    let film = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, film.replace("eachFrame((t) => {", "eachFrame((t) => { document.querySelector('#n').textContent = Math.round(t * 10);")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("#n") && text.contains("its own scene"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn frames_that_redraw_only_what_changed_follow_every_script_drawing() {
    let (d, f) = page_film("page-redraw", r##"<script>function dot(t, k) { return k % 6 < 3 ? `<circle cx="${40 + 120 * t}" cy="40" r="16" fill="#ff0000"/>` : ""; }</script><scene id="s" duration="2s" style="padding: 0px"><p style="position: absolute; left: 10px; top: 200px; margin: 0px">Still</p><svg viewBox="0 0 320 240" style="position: absolute; inset: 0px"><draw js="dot"/></svg><canvas id="k" width="320" height="240" style="position: absolute; left: 0px; top: 0px"></canvas><script>
const box = document.createElement("div");
box.style.cssText = "position: absolute; left: 0px; top: 150px; width: 30px; height: 30px; background: #0000ff";
document.querySelector("#s").append(box);
const c = document.querySelector("#k").getContext("2d");
eachFrame((t, k) => { box.style.left = (k * 4) + "px"; box.style.display = k % 10 < 5 ? "block" : "none"; c.clearRect(0, 0, 320, 240); if (k % 8 < 4) { c.fillStyle = "#008000"; c.fillRect(20 + k * 3, 80, 30, 30); } });
</script></scene>"##);
    let o = d.join("a.mp4");
    let (code, text) = run(&["render", f.to_str().unwrap(), "--no-blur", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let raw = Command::new("ffmpeg").args(["-v", "error", "-i", o.to_str().unwrap(), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).output().unwrap().stdout;
    let size = 320 * 240 * 3;
    assert_eq!(raw.len(), size * 60);
    for k in [1, 3, 4, 5, 6, 8, 10, 19, 27, 40, 59] {
        let p = d.join("s.png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", &format!("{:.9}", k as f64 / 30.0), "--big", "-o", p.to_str().unwrap()]).0, 0);
        let still = image::open(&p).unwrap().to_rgb8();
        let far = still.as_raw().chunks(3).zip(raw[size * k..size * (k + 1)].chunks(3)).filter(|(a, b)| a.iter().zip(*b).map(|(x, y)| x.abs_diff(*y) as u32).sum::<u32>() > 240).count();
        assert!(far == 0, "frame {k}: {far} pixels are not those of the still");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_script_can_hide_and_show_what_is_there() {
    let (d, f) = page_film("page-hide", r##"<style>.off { display: none }</style><scene id="s" duration="1s" style="padding: 0px"><div id="b" style="width: 30px; height: 30px; background: #00f"></div><svg id="v" width="100" height="50" viewBox="0 0 100 50"><rect id="r" width="10" height="10"/><circle id="c" cx="50" cy="20" r="9" style="display:none"/><circle id="e" cx="80" cy="20" r="9" display="none"/></svg><p id="p" style="display:none">Now</p><p id="h" class="off">Late</p><script>
const q = (x) => document.querySelector(x);
eachFrame((t, k) => { if (k === 12) { q("#b").style.display = q("#r").style.display = "none"; q("#c").style.display = ""; q("#e").removeAttribute("display"); q("#p").style.display = "block"; q("#h").classList.remove("off"); } if (k === 20) q("#b").style.display = ""; });
</script></scene>"##);
    let shown = |t: &str| { let text = page_facts(&f, t); ["#b", "#r", "#c", "#e", "#p", "#h"].into_iter().filter(|w| text.contains(&format!("  {w} "))).collect::<Vec<_>>().join(" ") };
    assert_eq!(shown("0.2"), "#b #r");
    assert_eq!(shown("0.5"), "#c #e #p #h");
    assert_eq!(shown("0.8"), "#b #c #e #p #h");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_moved_by_a_script_is_remembered_and_kept_true() {
    let d = temp("jstrue");
    let f = d.join("f.html");
    let p = f.to_str().unwrap();
    let film = |far: u32| format!("<film width=\"640\" height=\"360\" fps=\"30\" alive=\"yes\"><source name=\"price\" from=\"prices.json\" at=\"pro\" as=\"$0\"/><style>p {{ font-size: 60px }} scene {{ background: #fff }}</style><note for=\"#p\">Stays calm.</note><scene id=\"a\" duration=\"2s\"><p id=\"p\">Only {{{{price}}}}</p><script>eachFrame((t) => {{ document.querySelector(\"#p\").style.transform = `translateX(${{t * {far}}}px)` }})</script></scene></film>");
    std::fs::write(&f, film(50)).unwrap();
    std::fs::write(d.join("prices.json"), "{\"pro\": 12}").unwrap();
    let (code, text) = run(&["render", p, "-o", d.join("v.mp4").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    std::fs::write(d.join("prices.json"), "{\"pro\": 15}").unwrap();
    let (code, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(code == 1 && text.contains("on screen 0.0–2.0 s") && text.contains("\"$15\""), "{text}");
    std::fs::write(&f, film(90)).unwrap();
    let (_, text) = run(&["diff", p]);
    assert!(text.contains("#p") && text.contains("\"Only $12\" → \"Only $15\"") && !text.contains("data-pf"), "{text}");
    let (code, text) = run(&["check", p]);
    assert!(code == 0 && text.contains("Note: Stays calm.") && !text.contains("data-pf"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn at_home(args: &[&str], store: &std::path::Path, path: Option<&str>) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_postyframes"));
    c.args(args).env("PF_STORE", store).env("https_proxy", "http://127.0.0.1:9").env("HTTPS_PROXY", "http://127.0.0.1:9");
    if let Some(p) = path {
        c.env("PATH", p);
    }
    let o = c.output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn has_uv() -> bool {
    Command::new("uv").arg("--version").output().is_ok()
}

const NEEDS_UV: &str = "this needs \"uv\" (astral.sh/uv). Or use your own recording";

fn spoken_film(head: &str, voice: &str, word: &str) -> String {
    format!(r##"<film width="640" height="640" fps="30" {head}><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="voice">{voice}<h1 id="big" at="{word}" style="font-size: 90px">{word}</h1></scene></film>"##)
}

#[test]
fn without_network_a_voice_names_the_command_that_fetches_it() {
    let d = temp("novoice");
    let f = d.join("f.html");
    for (lang, name) in [("fr", "French"), ("de", "German"), ("nl", "Dutch")] {
        std::fs::write(&f, spoken_film(&format!("lang=\"{lang}\""), "<voice>Radio</voice>", "Radio")).unwrap();
        let (code, text) = at_home(&["check", f.to_str().unwrap()], &d.join("store"), None);
        assert_eq!(code, 1, "{text}");
        if !has_uv() {
            assert!(text.contains(NEEDS_UV), "{text}");
            continue;
        }
        for c in [format!("the {name} voice is not on this computer yet"), format!("postyframes fetch voice {lang}"), "PF_STORE".into(), "your own recording".into(), d.join("store").display().to_string()] {
            assert!(text.contains(&c), "{c} missing in\n{text}");
        }
    }
    let (code, text) = at_home(&["music", "get", "arpent", "-o", d.join("a.mp3").to_str().unwrap()], &d.join("store"), None);
    assert!(code != 0 && text.contains("postyframes fetch music arpent"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_word_list_shorter_than_its_recording_and_words_that_leave_too_soon_are_named() {
    let d = temp("short");
    let f = d.join("f.html");
    tones(&d, &[("talk.wav", "sine=f=900:d=6:r=48000")]);
    std::fs::write(d.join("talk.json"), TALK).unwrap();
    let film = |more: &str| format!(r##"<film width="600" height="600" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="7s"><voice src="talk.wav" words="talk.json" start="0.5s"/><h1 id="line" style="font-size: 60px" {more}>Pressed by hand every day</h1><h1 style="font-size: 80px">Here</h1></scene></film>"##);
    std::fs::write(&f, film("until=\"1.2s\"")).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("talk.json: the last word ends at 2.0 s, but talk.wav lasts 6.0 s"), "{text}");
    assert!(text.contains("voice-short") && text.contains("but the voice says these words from 0.5 to 2.5 s"), "{text}");
    std::fs::write(&f, film("")).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("says these words"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn music_comes_as_measured_words_and_at_most_three() {
    let (code, text) = run(&["music", "calm"]);
    assert!(code == 0 && (1..=3).contains(&text.matches("beats a minute").count()) && text.contains("CC0"), "{text}");
    for c in ["beats a minute", "Best 10 s: skip=\"", "Best 15 s: skip=\"", "freepd.com/", "2026", "postyframes music get "] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    let (code, text) = run(&["music", "xylophonic"]);
    assert!(code == 0 && text.contains("Words that find something"), "{text}");
    assert!(run(&["music"]).1.contains("each with its licence"));
    assert!(run(&["music", "get", "nothing"]).1.contains("there is no piece called"));
}

#[test]
fn every_built_in_voice_is_understood_when_it_is_there() {
    let store = std::env::var_os("PF_STORE").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".postyframes"))).unwrap_or_default();
    let d = temp("langs");
    let all = std::fs::read_to_string("tests/spoken.txt").unwrap();
    for block in all.split("= ").filter(|b| !b.trim().is_empty()) {
        let mut lines = block.lines();
        let (lang, line) = (lines.next().unwrap(), lines.next().unwrap());
        if !store.join("voice/voices/tried").exists() || !store.join("voice/hearing/tried").exists() {
            eprintln!("skipped {lang}: run postyframes fetch voice {lang} to try it");
            continue;
        }
        let word = line.split_whitespace().nth(3).unwrap();
        let f = d.join(format!("{lang}.html"));
        std::fs::write(&f, spoken_film(&format!("lang=\"{lang}\""), &format!("<voice>{line}</voice>"), word)).unwrap();
        let (code, text) = at_home(&["check", f.to_str().unwrap()], &store, None);
        assert!(code < 2 && text.contains("frames checked") && text.contains("Credits this film owes") && !text.contains("voice-language"), "{lang} {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn music_that_ends_before_the_film_is_named_with_the_gap() {
    let d = temp("musicshort");
    let f = d.join("f.html");
    tones(&d, &[("m.wav", "sine=f=300:d=6:r=48000")]);
    let film = |more: &str| format!(r##"<film width="600" height="600" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style><audio src="m.wav" {more}/><scene id="one" duration="9s"><h1 style="font-size: 80px">Here</h1></scene></film>"##);
    std::fs::write(&f, film("")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("the music ends at 6.0 s and the film goes on to 9.0 s: 3.0 s without it"));
    std::fs::write(&f, film("loop")).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("music-short"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn each_language_gets_its_own_voice_and_the_others_ask_for_a_recording() {
    let d = temp("voiced-languages");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="800" height="800" fps="30" voice="af_bella" lang="en"><style>film { background: #102040; color: #ffffff }</style><scene id="one" duration="5s"><voice src="{{voice|}}">{{say|Order now}}</voice><h1 id="big" at="{{say|Order now}}" style="font-size: 60px">{{say|Order now}}</h1></scene></film>"##).unwrap();
    std::fs::write(d.join("words.csv"), "key,fr,nl,ar\nsay,Commandez 12 maintenant,Bestel nu,اطلب الآن\nvoice,,,\n").unwrap();
    let args = ["check", f.to_str().unwrap(), "--languages", d.join("words.csv").to_str().unwrap()].map(String::from);
    let (code, text) = at_home(&args.iter().map(String::as_str).collect::<Vec<_>>(), &d.join("store"), None);
    assert!(code == 1 && text.contains("no built-in voice speaks ar: it needs a recording"), "{text}");
    assert!(!text.contains("voice-digits") && !text.contains("voice-language"), "{text}");
    assert!(!text.contains("not on this computer"), "{text}");
    let one = |lang: &str| at_home(&["render", f.to_str().unwrap(), "--languages", d.join("words.csv").to_str().unwrap(), "--language", lang, "-o", d.join(format!("{lang}.mp4")).to_str().unwrap()], &d.join("store"), None).1;
    let dutch = one("nl");
    assert!(dutch.contains(if has_uv() { "postyframes fetch voice nl" } else { NEEDS_UV }), "{dutch}");
    assert!(one("ar").contains("there is no built-in voice for lang=\"ar\"") && one("ar").contains("voice,ar.wav"), "{}", one("ar"));
    let _ = std::fs::remove_dir_all(d);
}

const FAULTY: &str = r##"<film width="1080" height="1080" fps="30">
<style>
film { background: #a3361a; color: #fff6e8 }
/* the note   stays as it is */
.note { position: absolute; left: 90px; top: 900px; font-size: 60px; color: #b8482a }
#title { position: absolute; left: 90px; top: 120px; width: 900px; font-size: 190px; line-height: 1 }
.card { position: absolute; left: 90px; top: 480px; width: 560px; height: 330px; background: #fff6e8; color: #a3361a; font-size: 90px; animation: dim 0.5s 1s both }
@keyframes dim { from { opacity: 1 } to { opacity: 0.5 } }
</style>
<scene id="main" duration="4s" camera="1.06">
  <h1 id="title" style="animation: rise 0.6s both">Still hot</h1>
  <svg id="art" viewBox="0 0 300 300" style="position: absolute; left: 700px; top: 560px; width: 300px"><circle cx="150" cy="150" r="140" fill="#7c2410"/><g id="cup" style="animation: from-right 0.8s 0.5s both"><rect x="20" y="20" width="260" height="260" rx="40" fill="#fff6e8"/></g></svg>
  <div class="card">$9 now</div>
  <p class="note" at="1s">Twelve hours warm</p>
</scene>
</film>
"##;

fn faulty(name: &str) -> (PathBuf, String) {
    let d = temp(name);
    let f = d.join("f.html");
    std::fs::write(&f, FAULTY).unwrap();
    let film = f.to_str().unwrap().to_string();
    (d, film)
}

#[test]
fn a_try_tells_what_goes_comes_and_moves_and_writes_nothing() {
    let (d, film) = faulty("try");
    let (code, text) = run(&["try", &film, ".note color #fff6e8", "#title move 0 40", "#cup at 2s; .note at 2s", "#title font-size 20px", "#nope left 3px"]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(std::fs::read_to_string(&film).unwrap(), FAULTY);
    let part = |of: &str| text.split_once(&format!("  {of}\n")).unwrap_or_else(|| panic!("{of}: {text}")).1.split("\n   same ").next().unwrap().to_string();
    let colour = part(".note color #fff6e8");
    assert!(colour.contains("gone     ") && colour.contains("contrast") && colour.contains("new      nothing") && colour.contains("#b8482a → #fff6e8"), "{text}");
    assert!(part("#title move 0 40").contains("#title \"Still hot\": 41 px down"), "{text}");
    let both = part("#cup at 2s; .note at 2s");
    assert!(both.contains("comes 2.00 s later, at 2.53 s") && both.contains(".note \"Twelve hours warm\"") && both.contains("comes 1.00 s later, at 2.03 s"), "{text}");
    assert!(part("#title font-size 20px").contains("warning too-small"), "{text}");
    assert!(text.contains("nothing in the film is called #nope") && text.find("1  .note color").is_some() && text.find("5  #nope").is_some(), "{text}");
    let (_, text) = run(&["try", &film, "#title font-size 100px", "--keep", "#title"]);
    assert!(text.contains("not kept #title"), "{text}");
    let (_, text) = run(&["try", &film, "#title font-size 20px..60px"]);
    assert!(text.contains("values tried") && text.contains("too-small") && text.contains("no value in this range is free of new findings"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn why_names_the_line_and_gives_only_changes_that_work() {
    let (d, film) = faulty("why");
    let (_, all) = run(&["why", &film, "contrast"]);
    assert!(all.contains("#b8482a  (.note, line 5)"), "{all}");
    assert!(all.contains("opacity 0.5 of .card") && all.contains("@keyframes dim, line 8"), "{all}");
    let (_, json) = run(&["why", &film, "--json"]);
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
    let before = run(&["check", &film]).1;
    let mut fixed = 0;
    for f in v["findings"].as_array().unwrap() {
        assert!(!f["changes"].as_array().unwrap().is_empty() || f["nearest"].is_string() || f["tried"] == 0, "{f}");
        for c in f["changes"].as_array().unwrap() {
            let to = d.join("copy.html");
            std::fs::write(&to, FAULTY).unwrap();
            let copy = to.to_str().unwrap();
            assert_eq!(run(&["apply", copy, c["change"].as_str().unwrap()]).0, 0);
            let after = run(&["check", copy]).1;
            assert!(after.lines().count() < before.lines().count(), "{c}\n{before}\n{after}");
            fixed += 1;
        }
    }
    assert!(fixed >= 2, "{json}");
    let (_, one) = run(&["why", &film, "#title", "--at", "2"]);
    assert!(one.contains("#title <h1>, line 11") && one.contains("font-size  190px  (#title, line 6)"), "{one}");
    assert!(run(&["why", &film, "#nope"]).1.contains("is not a finding"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_tried_change_is_written_exactly_and_taken_back() {
    let (d, film) = faulty("apply");
    let now = || std::fs::read_to_string(&film).unwrap();
    assert!(run(&["apply", &film, "1"]).1.contains("nothing was tried"));
    run(&["try", &film, ".note color #fff6e8"]);
    let (code, text) = run(&["apply", &film, "1"]);
    assert!(code == 0 && text.contains("line 5: .note"), "{text}");
    assert_eq!(now(), FAULTY.replace("color: #b8482a", "color: #fff6e8"));
    assert!(run(&["apply", &film, "1"]).1.contains("changed after that try"));
    std::fs::write(&film, now().replace("Still hot", "Still warm")).unwrap();
    assert_eq!(run(&["apply", &film, "--back"]).0, 0);
    assert_eq!(now(), FAULTY.replace("Still hot", "Still warm"));
    assert!(run(&["apply", &film, "--back"]).1.contains("nothing left to take back"));
    let (code, _) = run(&["apply", &film, "#cup animation from-left 0.8s 0.2s both; #title text Warm & dry"]);
    assert_eq!(code, 0);
    assert_eq!(now(), FAULTY.replace("Still hot", "Warm &amp; dry").replace("from-right 0.8s 0.5s", "from-left 0.8s 0.2s"));
    std::fs::write(&film, now().replace("Warm &amp; dry", "Cold")).unwrap();
    assert!(run(&["apply", &film, "--back"]).1.contains("changed at the same place"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_change_reaches_repeats_scene_files_and_3d() {
    let d = temp("try-deep");
    std::fs::write(d.join("end.html"), "<scene id=\"end\" duration=\"2s\"><h1 id=\"bye\" style=\"font-size: 150px; animation: rise 0.5s both\">See you</h1></scene>").unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"640\" height=\"640\"><scene id=\"a\" duration=\"2s\"><world id=\"w\" camera=\"0 1 6\" look=\"0 0 0\"><mesh id=\"ball\" shape=\"sphere\" size=\"1\" color=\"#e4572e\"/></world></scene><scene src=\"end.html\"/></film>").unwrap();
    let film = f.to_str().unwrap();
    let (_, text) = run(&["try", film, "camera 0 1 9", "#ball pos 1 0 0", "#bye text Bye", "scene end duration 3s"]);
    assert!(text.contains("#ball: ") && text.contains("says \"Bye\"") && !text.contains("can't be tried"), "{text}");
    let (code, text) = run(&["apply", film, "#bye text Bye"]);
    assert!(code == 0 && text.contains("end.html line 1"), "{text}");
    assert!(std::fs::read_to_string(d.join("end.html")).unwrap().contains(">Bye</h1>"));
    assert_eq!(run(&["apply", film, "--back"]).0, 0);
    assert!(std::fs::read_to_string(d.join("end.html")).unwrap().contains(">See you</h1>"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_agent_over_mcp_tries_and_applies() {
    let (d, film) = faulty("mcp-try");
    let mut p = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("mcp").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let ask = |name: &str, a: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": a}}).to_string() + "\n";
    let all = ask("why", serde_json::json!({"film": film, "what": ".note"})) + &ask("try", serde_json::json!({"film": film, "changes": [".note color #fff6e8"]})) + &ask("apply", serde_json::json!({"film": film, "change": "1"})) + &ask("apply", serde_json::json!({"film": film, "back": true}));
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), all.as_bytes()).unwrap();
    let out = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    let said: Vec<String> = out.lines().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["result"]["content"][0]["text"].as_str().unwrap().to_string()).collect();
    assert!(said[0].contains("line 5") && said[1].contains("new      nothing") && said[2].starts_with("written: ") && said[3].starts_with("taken back: "), "{out}");
    assert!(said[0].len() < 2500 && said[1].len() < 900, "{out}");
    assert_eq!(std::fs::read_to_string(&film).unwrap(), FAULTY);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn why_shows_the_tested_change_of_check_and_names_the_decision() {
    let d = temp("whyhand");
    let f = d.join("f.html");
    let balls = (0..4).map(|i| format!(r##"<mesh shape="sphere" size="0.3" pos="{{-2.6 + 1.4*(t - {i}*0.4)}} 2.5 0" color="#e4572e"/>"##)).collect::<String>();
    std::fs::write(&f, format!(r##"<film width="540" height="540" fps="10"><scene id="main" duration="4s" style="padding: 0px"><world light="soft" background="#dfe9ee" camera="0 1.2 6" look="0 1.2 0" style="position: absolute; inset: 0px"><mesh shape="box" size="1 1 1" pos="0 0.5 0" color="#2b6cb0"/><mesh id="jar" shape="lathe" profile="0 0, 0.4 0, 0.4 0.6" size="1 2 1" pos="1.6 0 0" color="#2a9d6f"/>{balls}</world><h1 style="position: absolute; left: 60px; top: 40px; width: 420px; font-size: 80px; line-height: 1; color: #14213d; text-align: center">Fresh today</h1></scene></film>"##)).unwrap();
    let film = f.to_str().unwrap();
    let (_, text) = run(&["why", film, "words-over-3d"]);
    assert!(text.contains("by hand    add avoid=\"words\"") && text.contains("it frees the words") && text.contains("have a tested one to write by hand"), "{text}");
    let (_, text) = run(&["why", film, "no-effect"]);
    assert!(text.contains("can simply go") && text.contains("#jar size 1\n") && text.contains("The picture stays as it is"), "{text}");
    assert_eq!(run(&["apply", film, "1"]).0, 0);
    assert!(std::fs::read_to_string(&f).unwrap().contains(r#"0.4 0.6" size="1" pos="1.6 0 0""#));
    assert!(run(&["back", film]).1.contains("apply: #jar size 1"));
    std::fs::write(&f, r##"<film width="1080" height="1080" fps="30"><style>film { background: #ffffff; color: #111111 }</style><scene id="main" duration="4s"><h1 style="position: absolute; left: 90px; top: 90px; font-size: 200px; margin: 0; animation: rise 0.5s both">Hi</h1></scene></film>"##).unwrap();
    let (_, text) = run(&["why", film, "sparse"]);
    assert!(text.contains("   decide     what belongs in the empty part"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_change_is_tried_and_written_in_a_film_with_sources_and_a_script() {
    let d = temp("why-source");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    std::fs::write(d.join("facts.json"), r#"{"price": 12}"#).unwrap();
    let film = r##"<film width="800" height="800" fps="30"><note>calm colours</note><source name="price" from="facts.json" at="price" as="$0"/><style>film { background: #ffffff; color: #101010 } #pale { color: #e4e4e4; font-size: 90px }</style><scene id="one" duration="4s"><p id="pale">Only {{price}}</p><svg viewBox="0 0 700 300" width="700" height="300"><circle id="dot" cx="100" cy="150" r="90" fill="#d04020"/></svg><script>const dot = document.getElementById("dot"); const go = t => { dot.setAttribute("cx", 100 + t / 10); requestAnimationFrame(go) }; requestAnimationFrame(go);</script></scene></film>"##;
    std::fs::write(&f, film).unwrap();
    let (_, text) = run(&["why", file, "contrast"]);
    assert!(text.contains("#pale") && text.contains("line 1") && text.contains("apply"), "{text}");
    let (_, text) = run(&["try", file, "#pale color #202020"]);
    assert!(text.contains("contrast") && text.contains("gone"), "{text}");
    let (code, text) = run(&["apply", file, "1"]);
    assert!(code == 0 && text.contains("written: #pale color #202020"), "{text}");
    let now = std::fs::read_to_string(&f).unwrap();
    assert_eq!(now, film.replace("#e4e4e4", "#202020"));
    assert!(!run(&["check", file]).1.contains("contrast"));
    let (code, text) = run(&["apply", file, "--back"]);
    assert!(code == 0 && std::fs::read_to_string(&f).unwrap() == film, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_price_in_the_label_of_a_mark_is_kept_true() {
    let d = temp("mark-source");
    let f = d.join("f.html");
    std::fs::write(d.join("facts.json"), r#"{"price": 12}"#).unwrap();
    std::fs::write(&f, r##"<film width="640" height="640" fps="30"><source name="price" from="facts.json" at="price" as="$0"/><style>film { background: #ffffff; color: #101010 }</style><scene id="one" duration="2s"><h1 id="cup" style="font-size: 90px">Coffee</h1><mark on="#cup" look="label" label="now {{price}}"/></scene></film>"##).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("f.mp4").to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    std::fs::write(d.join("facts.json"), r#"{"price": 15}"#).unwrap();
    let (_, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(text.contains("$12") && text.contains("$15") && text.contains("#cup"), "{text}");
    let (code, text) = run(&["refresh", d.to_str().unwrap(), "-o", d.join("new").to_str().unwrap()]);
    assert!(code == 0 && text.contains("1 new video"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn timed_film(scenes: usize) -> String {
    let body: String = (0..scenes).map(|i| format!("<scene duration=\"2s\"><h1 style=\"animation: rise 1.8s\">Part {i}</h1><svg viewBox=\"0 0 100 100\"><circle cx=\"{{20 + 25*t}}\" cy=\"50\" r=\"9\" fill=\"#fd6\"/></svg></scene>")).collect();
    format!("<film width=\"320\" height=\"568\" fps=\"30\"><style>film {{ background: #123; color: #fff }}</style>{body}</film>")
}

fn with(args: &[&str], set: &[(&str, &str)]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).envs(set.iter().copied()).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr))
}

fn pieces(d: &std::path::Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(d.join(".postyframes")).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().to_string()).filter(|n| n.len() == 20 && n.ends_with(".mp4")).collect();
    all.sort();
    all
}

#[test]
fn a_stopped_render_goes_on_from_the_finished_seconds() {
    let d = temp("stopped");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    std::fs::write(&f, timed_film(32)).unwrap();
    let args = ["render", f.to_str().unwrap(), "-o", out.to_str().unwrap(), "--draft"];
    let mut going = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).env("PF_CORES", "1").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    for _ in 0..1200 {
        if pieces(&d).len() >= 5 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    going.kill().unwrap();
    going.wait().unwrap();
    let ready = pieces(&d).len();
    assert!((5..64).contains(&ready) && !out.exists(), "{ready}");
    let (code, text) = with(&args, &[]);
    assert!(code == 0 && text.contains(&format!("{ready} of 64 seconds are already drawn")) && text.contains(&format!("Made {} of 64 pieces", 64 - ready)), "{text}");
    let hash = |p: &std::path::Path| Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(p).args(["-f", "md5", "-"]).output().unwrap().stdout;
    let whole = d.join("whole");
    std::fs::create_dir_all(&whole).unwrap();
    std::fs::copy(&f, whole.join("f.html")).unwrap();
    assert_eq!(with(&["render", whole.join("f.html").to_str().unwrap(), "-o", whole.join("o.mp4").to_str().unwrap(), "--draft"], &[]).0, 0);
    assert_eq!(hash(&out), hash(&whole.join("o.mp4")));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn little_memory_draws_fewer_frames_at_a_time_and_the_same_film() {
    let d = temp("little");
    let f = d.join("f.html");
    std::fs::write(&f, timed_film(2).replace("width=\"320\" height=\"568\"", "width=\"1080\" height=\"1920\"")).unwrap();
    let make = |name: &str, set: &[(&str, &str)]| {
        let _ = std::fs::remove_dir_all(d.join(".postyframes"));
        let (code, text) = with(&["render", f.to_str().unwrap(), "-o", d.join(name).to_str().unwrap(), "--draft"], set);
        (code, text, std::fs::read(d.join(name)).unwrap_or_default())
    };
    let much = make("a.mp4", &[("PF_MEMORY", "6000"), ("PF_CORES", "6")]);
    let little = make("b.mp4", &[("PF_MEMORY", "450"), ("PF_CORES", "6")]);
    assert!(much.0 == 0 && !much.1.contains("Memory:"), "{}", much.1);
    assert!(little.0 == 0 && little.1.contains("Memory: 450 MB may be used") && little.1.contains("of 6 frames are drawn at a time"), "{}", little.1);
    assert!(!much.2.is_empty() && much.2 == little.2);
    let none = make("c.mp4", &[("PF_MEMORY", "60")]);
    assert!(none.0 == 2 && none.1.contains("this film needs about") && none.1.contains("PF_MEMORY allows 60 MB") && none.2.is_empty(), "{}", none.1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn old_pieces_make_room_and_other_files_stay() {
    let d = temp("tidy");
    let f = d.join("f.html");
    let home = d.join(".postyframes");
    std::fs::create_dir_all(home.join("voice")).unwrap();
    std::fs::write(&f, timed_film(1)).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(90_000);
    let put = |name: &str, when: std::time::SystemTime| {
        std::fs::write(home.join(name), vec![0u8; 700_000]).unwrap();
        std::fs::File::options().append(true).open(home.join(name)).unwrap().set_modified(when).unwrap();
    };
    for n in ["0123456789abcdef.mp4", "voice/a.wav", "notes.mp4", "0123456789abcdef.77-1.part.mp4"] {
        put(n, old);
    }
    put("1123456789abcdef.mp4", old + std::time::Duration::from_secs(60));
    put("2123456789abcdef.mp4", std::time::SystemTime::now());
    let (code, text) = with(&["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"], &[("PF_DISK", "1")]);
    assert_eq!(code, 0, "{text}");
    let there = |n: &str| home.join(n).exists();
    assert!(!there("0123456789abcdef.mp4") && !there("0123456789abcdef.77-1.part.mp4") && !there("1123456789abcdef.mp4"));
    assert!(there("2123456789abcdef.mp4") && there("voice/a.wav") && there("notes.mp4"));
    assert!(with(&["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"], &[]).1.contains("Made 0 of 2 pieces"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn long_footage_is_read_in_windows_with_the_same_pictures() {
    let d = temp("windows");
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=50", "-pix_fmt", "yuv420p"]).arg(d.join("v.mp4")).status().unwrap();
    assert!(made.success());
    let still = |name: &str, long: u32, skip: u32, at: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!("<film width=\"320\" height=\"240\" fps=\"30\"><scene duration=\"{long}s\"><video src=\"v.mp4\" skip=\"{skip}s\" style=\"position: absolute; inset: 0px\"></video></scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "--big", "-o", d.join(format!("{name}.png")).to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        std::fs::read(d.join(format!("{name}.png"))).unwrap()
    };
    assert_eq!(still("long", 45, 0, "32.5"), still("short", 5, 30, "2.5"));
    let windows = std::fs::read_dir(d.join(".postyframes/clips")).unwrap().flatten().map(|c| std::fs::read_dir(c.path()).unwrap().flatten().filter(|f| f.path().is_dir()).count()).max().unwrap();
    assert!((1..5).contains(&windows), "{windows}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn large_pictures_that_are_dropped_and_read_again_look_the_same() {
    let d = temp("dropped");
    let pic = |n: u8| image::RgbImage::from_fn(6000, 4000, |x, y| image::Rgb([(x / 24) as u8, (y / 16) as u8, n * 20]));
    (0..4).for_each(|n| pic(n).save(d.join(format!("p{n}.jpg"))).unwrap());
    let scenes: String = (0..4).map(|n| format!("<scene duration=\"1s\"><img src=\"p{n}.jpg\" style=\"position: absolute; left: 0px; top: 0px; width: 300px; animation: zoom 1s\"/><h1>Place {n}</h1></scene>")).collect();
    let f = d.join("f.html");
    std::fs::write(&f, format!("<film width=\"320\" height=\"240\" fps=\"30\">{scenes}</film>")).unwrap();
    let (code, text) = with(&["render", f.to_str().unwrap(), "-o", d.join("a.mp4").to_str().unwrap(), "--draft"], &[("PF_MEMORY", "400")]);
    assert_eq!(code, 0, "{text}");
    std::fs::remove_dir_all(d.join(".postyframes")).unwrap();
    let (code, text) = with(&["render", f.to_str().unwrap(), "-o", d.join("b.mp4").to_str().unwrap(), "--draft"], &[("PF_MEMORY", "6000")]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(std::fs::read(d.join("a.mp4")).unwrap(), std::fs::read(d.join("b.mp4")).unwrap());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_comes_out_the_same_every_time_on_any_number_of_cores_and_in_parts() {
    let d = temp("every-time");
    let photo = image::RgbImage::from_fn(900, 700, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x * y / 40) % 256) as u8]));
    photo.save(d.join("p.png")).unwrap();
    let shade = "box-shadow: 0px 14px 40px rgba(10, 20, 40, 0.5)";
    let live = |k: usize| r##"<p id="nK" style="position: absolute; left: 270px; top: 400px; width: 120px; margin: 0px; font-size: 40px; background: #ffffff; box-shadow: 0px 8px 24px rgba(10, 20, 40, 0.5)">0</p><script>eachFrame(t => { const n = document.querySelector("#nK"); n.textContent = Math.round(t * 40); n.style.left = (270 + t * 60) + "px"; })</script><mark on="#stillK" look="spotlight" at="0.2s"/><mark on="#nK" look="ring" at="0.3s" label="now"/>"##.replace('K', &k.to_string());
    let scene = |k: usize, enter: &str| format!(
        r##"<scene id="s{k}" duration="1.2s" {enter} style="padding: 0px; background: {}"><img src="p.png" style="position: absolute; left: 20px; top: 20px; width: 500px; height: 320px; {shade}; animation: near 1.2s linear both"/><div id="still{k}" style="position: absolute; left: 30px; top: 380px; width: 200px; height: 120px; background: #ffffff; border-radius: 16px; {shade}">Still</div><div style="position: absolute; left: 20px; top: 560px; width: 180px; height: 110px; background: #ffd9a0; border-radius: 16px; {shade}; animation: go 1.2s linear both">Fast</div><div style="position: absolute; left: 270px; top: 740px; width: 200px; height: 140px; background: #ffffff; {shade}; animation: turn 1.2s linear both">Turn</div>{}</scene>"##,
        ["#dfe8f1", "#22303c", "#efe3d4"][k % 3],
        live(k),
    );
    let film = format!(r##"<film width="540" height="960" fps="30"><style>@keyframes near {{ from {{ transform: scale(1) }} to {{ transform: scale(1.07) }} }} @keyframes go {{ from {{ transform: translate(0px, 0px) }} to {{ transform: translate(320px, 41px) }} }} @keyframes turn {{ from {{ transform: perspective(700px) rotateY(-30deg) }} to {{ transform: perspective(700px) rotateY(30deg) }} }}</style>{}{}{}</film>"##, scene(0, ""), scene(1, "enter=\"push 0.4s\""), scene(2, "enter=\"slide 0.4s\""));
    let make = |name: &str, set: &[(&str, &str)], parts: bool| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::copy(d.join("p.png"), home.join("p.png")).unwrap();
        std::fs::write(home.join("f.html"), &film).unwrap();
        let (f, o) = (home.join("f.html"), home.join("o.mp4"));
        let base = ["render", f.to_str().unwrap(), "-o", o.to_str().unwrap()];
        for p in ["3/3", "1/3", "2/3"].iter().filter(|_| parts) {
            assert_eq!(with(&[&base[..], &["--part", p]].concat(), set).0, 0);
        }
        let (code, text) = with(&base, set);
        assert_eq!(code, 0, "{text}");
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i", o.to_str().unwrap(), "-map", "0:v", "-f", "framemd5", "-"]).output().unwrap().stdout;
        String::from_utf8(raw).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect::<Vec<_>>()
    };
    let first = make("one", &[("PF_CORES", "1"), ("PF_LANES", "1")], false);
    assert_eq!(first.len(), 84);
    for (name, set, parts) in [("many", &[("PF_CORES", "7"), ("PF_LANES", "3")][..], false), ("again", &[("PF_CORES", "7"), ("PF_LANES", "3")], false), ("small", &[("PF_CORES", "4"), ("PF_MEMORY", "300")], false), ("parts", &[("PF_CORES", "3"), ("PF_LANES", "2")], true)] {
        let now = make(name, set, parts);
        let odd: Vec<usize> = (0..first.len().max(now.len())).filter(|i| first.get(*i) != now.get(*i)).collect();
        assert!(odd.is_empty(), "{name}: frames {odd:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

struct Host {
    program: std::process::Child,
    pipe: std::process::ChildStdin,
    lines: std::sync::mpsc::Receiver<serde_json::Value>,
    n: u64,
}

impl Host {
    fn start(command: &str, args: &[&str], place: &std::path::Path, env: &[(&str, &str)]) -> Self {
        let mut program = Command::new(command).args(args).current_dir(place).envs(env.iter().copied()).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let (pipe, out) = (program.stdin.take().unwrap(), program.stdout.take().unwrap());
        let (tell, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || std::io::BufRead::lines(std::io::BufReader::new(out)).map_while(Result::ok).for_each(|l| drop(tell.send(serde_json::from_str(&l).unwrap()))));
        Host { program, pipe, lines, n: 0 }
    }

    fn send(&mut self, method: &str, params: serde_json::Value) -> u64 {
        self.n += 1;
        std::io::Write::write_all(&mut self.pipe, format!("{}\n", serde_json::json!({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params})).as_bytes()).unwrap();
        self.n
    }

    fn next(&self) -> serde_json::Value {
        self.lines.recv_timeout(std::time::Duration::from_secs(600)).unwrap()
    }

    fn call(&mut self, name: &str, given: serde_json::Value) -> serde_json::Value {
        let id = self.send("tools/call", serde_json::json!({"name": name, "arguments": given}));
        let got = self.next();
        assert_eq!(got["id"], id);
        got["result"].clone()
    }

    fn through(&mut self, name: &str, given: serde_json::Value) -> (serde_json::Value, usize) {
        for n in 1..3000 {
            let got = self.call(name, given.clone());
            assert_eq!(got["isError"], false, "{got}");
            if !said(&got).starts_with("Not finished yet") {
                return (got, n);
            }
        }
        panic!("{name} never ends")
    }
}

const DEEP: &str = r##"<film width="640" height="640" fps="30"><scene duration="2s" style="padding: 0px"><world light="soft" style="position: absolute; inset: 0px"><set name="kitchen"/><thing name="cup" id="cup" turn="0 {t*40} 0"/><shot on="cup" move="orbit" by="60"/></world></scene></film>"##;

#[test]
fn a_slow_tool_answers_in_time_and_the_same_call_goes_on() {
    use serde_json::json;
    let d = temp("in-time");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    std::fs::write(&f, DEEP).unwrap();
    let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[("PF_ANSWER", "0.3")]);
    let ask = json!({"film": f, "out": out, "draft": true});
    let first = said(&host.call("render", ask.clone()));
    assert!(first.starts_with("Not finished yet: ") && first.contains("Call render again with exactly the same values") && !out.exists(), "{first}");
    let id = host.send("ping", json!({}));
    assert_eq!(host.next()["id"], id);
    let (done, calls) = host.through("render", ask.clone());
    assert!(calls > 1 && said(&done).contains("Made 2 of 2 pieces") && out.is_file() && !said(&done).contains("Still working"), "{calls} {done}");
    let (again, _) = host.through("render", ask.clone());
    assert!(said(&again).contains("Made 0 of 2 pieces"), "{again}");
    host.call("render", ask.clone());
    std::fs::write(&f, DEEP.replace("duration=\"2s\"", "duration=\"1s\"").replace("t*40", "t*90")).unwrap();
    let (fresh, _) = host.through("render", ask);
    assert!(said(&fresh).contains("1.0s of film"), "{fresh}");
    let (seen, _) = host.through("look", json!({"films": [f], "at": [0.2, 0.6]}));
    assert!(seen["content"].as_array().unwrap().iter().filter(|c| c["type"] == "image").count() == 2 && said(&seen) == "0.2s", "{seen}");
    drop(host.pipe);
    assert!(host.program.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cancelled_call_stops_and_leaves_what_is_finished() {
    use serde_json::json;
    let d = temp("cancelled");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    std::fs::write(&f, DEEP.replace("duration=\"2s\"", "duration=\"600s\"")).unwrap();
    let film = Command::new("ffmpeg").arg("-version").output().is_ok().then(|| ("render", json!({"film": f, "out": out})));
    for (tool, given) in [("look", json!({"films": [f]}))].into_iter().chain(film) {
        let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[]);
        let id = host.send("tools/call", json!({"name": tool, "arguments": given}));
        std::thread::sleep(std::time::Duration::from_millis(500));
        std::io::Write::write_all(&mut host.pipe, format!("{}\n", json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}})).as_bytes()).unwrap();
        let id = host.send("ping", json!({}));
        let next = host.next();
        assert_eq!(next["id"], id, "{tool}: {next}");
        drop(host.pipe);
        assert!(host.program.wait().unwrap().success() && !out.exists(), "{tool}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_long_answer_is_shortened_with_errors_first_and_kept_whole_in_a_file() {
    let d = temp("shortened");
    let f = d.join("f.html");
    let scenes: String = (0..20).map(|i| format!("<scene id=\"s{i}\" duration=\"2s\" style=\"padding: 0px\"><h1 id=\"t{i}\" style=\"position: absolute; left: 200px; top: 150px; font-size: 60px; white-space: nowrap\">Scene {i} is far too wide</h1>{}</scene>", (0..5).map(|k| format!("<p id=\"p{i}x{k}\" style=\"position: absolute; left: 10px; top: {}px; font-size: 8px; color: #223\">Tiny words {k} that nobody can read in scene {i}</p>", 220 + k * 12)).collect::<String>())).collect();
    std::fs::write(&f, format!("<film width=\"320\" height=\"320\"><style>film {{ background: #123; color: #fff }}</style>{scenes}</film>")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.len() < 9_000, "{code} {}", text.len());
    let file = d.join(".postyframes").join("f-check.txt");
    let whole = std::fs::read_to_string(&file).unwrap();
    assert!(whole.len() > 12_000 && text.contains("Shortened to fit one answer. ") && text.contains(file.to_str().unwrap()), "{text}");
    let place = |t: &str, w: &str| t.lines().enumerate().filter(|l| l.1.starts_with(w)).last().map(|l| l.0);
    assert!(place(&whole, "error") < whole.lines().position(|l| l.starts_with("warning")), "{whole}");
    assert!(text.contains("errors, ") && text.contains("Movement: ") && text.starts_with("error "), "{text}");
    let all = |t: &str| t.lines().filter(|l| l.starts_with("error ")).map(|l| l.split_whitespace().nth(1).unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(all(&text), all(&whole));
    let json = run(&["check", f.to_str().unwrap(), "--json"]).1;
    let count = serde_json::from_str::<serde_json::Value>(&json).unwrap()["problems"].as_array().unwrap().len();
    assert_eq!(count, whole.lines().filter(|l| l.starts_with("error ") || l.starts_with("warning ")).count());
    let (code, text) = run(&["look", f.to_str().unwrap(), f.to_str().unwrap(), "-o", d.join("l.png").to_str().unwrap()]);
    assert!(code == 1 && text.len() < 9_000 && text.contains("l.png"), "{code} {}", text.len());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_render_in_a_shell_says_how_far_it_is() {
    let d = temp("beat");
    let f = d.join("f.html");
    std::fs::write(&f, DEEP).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_BEAT", "0.1").args(["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8(o.stderr).unwrap();
    assert!(o.status.success() && text.lines().any(|l| l.starts_with("Still working: drawing ") && l.contains(" of 60 frames")), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_plugin_form_starts_the_server() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let read = |f: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(root.join(f)).unwrap()).unwrap();
    let (plugin, open) = (read("plugin.json"), read("mcp.json"));
    assert_eq!(plugin["$schema"].as_str().unwrap().replace("plugin.schema", "mcp.schema"), open["$schema"].as_str().unwrap());
    let known = ["$schema", "name", "displayName", "version", "description", "author", "homepage", "repository", "license", "keywords"];
    assert!(plugin.as_object().unwrap().keys().all(|k| known.contains(&k.as_str())));
    let server = &open["mcpServers"]["postyframes"];
    assert!(server["type"] == "stdio" && !server["args"][1].as_str().unwrap().contains('$'));
    assert_eq!(read("mcp_config.json")["mcpServers"]["postyframes"]["args"], server["args"]);
    if cfg!(windows) {
        return;
    }
    let d = temp("plugin-home");
    let bin = d.join(".postyframes/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_postyframes"), bin.join("postyframes")).unwrap();
    let home = d.to_string_lossy().to_string();
    let own = |f: &str, key: &str| read(f)["mcpServers"]["postyframes"]["args"][0].as_str().unwrap().replace("${/}", "/").replace(key, root.to_str().unwrap());
    let script = [own("gemini-extension.json", "${extensionPath}"), own(".claude-plugin/plugin.json", "${CLAUDE_PLUGIN_ROOT}")];
    for args in [vec!["-c", server["args"][1].as_str().unwrap()], vec![&script[0]], vec![&script[1]]] {
        let mut host = Host::start("sh", &args, &d, &[("HOME", &home), ("PF_HOME", "")]);
        host.send("initialize", serde_json::json!({"protocolVersion": "2025-06-18"}));
        assert_eq!(host.next()["result"]["serverInfo"]["name"], "postyframes");
        drop(host.pipe);
        host.program.wait().unwrap();
    }
    let missing = Command::new("sh").args(["-c", server["args"][1].as_str().unwrap()]).env("HOME", d.join("none")).env("PATH", "/bin").output().unwrap();
    assert!(!missing.status.success() && String::from_utf8_lossy(&missing.stderr).contains("install.sh | sh"));
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(target_os = "macos")]

#[test]
fn a_closed_machine_makes_a_film() {
    let d = std::fs::canonicalize(temp("closed")).unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, FILM).unwrap();
    let rules = format!("(version 1)(allow default)(deny network*)(deny file-write*)(allow file-write* (subpath \"{}\") (literal \"/dev/null\"))", d.display());
    let shut = |args: &[&str]| {
        let o = Command::new("sandbox-exec").args(["-p", &rules, env!("CARGO_BIN_EXE_postyframes")]).args(args).current_dir(&d).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
    };
    for args in [vec!["guide"], vec!["check", "f.html"], vec!["facts", "f.html"], vec!["look", "f.html", "-o", "l.png"], vec!["render", "f.html", "-o", "o.mp4", "--draft"]] {
        let (code, text) = shut(&args);
        assert_eq!(code, Some(0), "{args:?}: {text}");
    }
    let (code, text) = shut(&["codec", "get"]);
    assert!(code == Some(2) && text.contains("PF_CODEC_DIR") && text.contains("github.com/xhusnain/postyframes#closed-machines"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn the_installer_names_a_folder_it_can_write_to() {
    let o = Command::new("sh").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh")).env("PF_HOME", "/dev/null/bin").output().unwrap();
    let text = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(!o.status.success() && text.contains("/dev/null/bin cannot be written to") && text.contains("PF_HOME="), "{text}");
}

#[test]
fn an_edit_or_a_refresh_that_answers_late_happens_once() {
    use serde_json::json;
    let (d, film) = faulty("late");
    let copy = d.join("same/f.html");
    std::fs::create_dir_all(d.join("same")).unwrap();
    std::fs::write(&copy, FAULTY).unwrap();
    assert_eq!(run(&["apply", copy.to_str().unwrap(), "#title move 0 40"]).0, 0);
    let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[("PF_ANSWER", "0.1")]);
    let (done, _) = host.through("apply", json!({"film": film, "change": "#title move 0 40"}));
    assert!(said(&done).contains("written: "), "{done}");
    assert_eq!(std::fs::read_to_string(&film).unwrap(), std::fs::read_to_string(&copy).unwrap());
    let home = d.join("films");
    std::fs::create_dir_all(home.join("old")).unwrap();
    std::fs::write(home.join("facts.json"), r#"{"price": 12}"#).unwrap();
    for n in ["a", "b"] {
        std::fs::write(home.join(format!("{n}.html")), format!(r#"<film width="320" height="320"><source name="price" from="facts.json" at="price" as="$0"/><scene duration="1s"><h1 id="{n}">{{{{price}}}} each</h1></scene></film>"#)).unwrap();
        let (made, _) = host.through("render", json!({"film": home.join(format!("{n}.html")), "out": home.join(format!("old/{n}.mp4")), "draft": true}));
        assert!(home.join(format!("old/{n}.mp4")).is_file(), "{made}");
    }
    let (fine, _) = host.through("stale", json!({"folder": home}));
    assert!(said(&fine).contains("0 out of date"), "{fine}");
    std::fs::write(home.join("facts.json"), r#"{"price": 15}"#).unwrap();
    let (old, _) = host.through("stale", json!({"folder": home}));
    assert!(said(&old).contains("$15") && said(&old).contains("2 out of date"), "{old}");
    let (new, _) = host.through("refresh", json!({"folder": home, "out": home.join("new")}));
    assert!(said(&new).contains("2 new videos made") && home.join("new/a.mp4").is_file() && home.join("new/b.mp4").is_file(), "{new}");
    let pot = d.join("pot.html");
    std::fs::write(&pot, NOTED.replace(r#"<path id="kettle""#, r#"<g id="kettle"><path"#).replace("</svg>", "</g></svg>")).unwrap();
    let (asked, _) = host.through("retell", json!({"film": pot}));
    let words = said(&asked);
    assert!(words.contains("1.png") && !words.contains("/1.png") && !words.contains("private1.png") && asked["content"].as_array().unwrap().iter().any(|c| c["type"] == "image"), "{words}");
    let (seen, _) = host.through("retell", json!({"film": pot, "answers": {"1": "red cooking pot"}}));
    assert!(said(&seen).contains("seen as red cooking pot") && !said(&seen).contains("answers.json"), "{seen}");
    drop(host.pipe);
    host.program.wait().unwrap();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_command_fits_one_answer_or_names_the_file_with_the_rest() {
    let d = temp("fits");
    let f = d.join("f.html");
    let scenes: String = (0..24).map(|i| format!("<scene id=\"s{i}\" duration=\"1s\" style=\"padding: 0px\">{}</scene>", (0..9).map(|k| format!("<p id=\"p{i}x{k}\" style=\"position: absolute; left: {}px; top: {}px; font-size: 9px; color: #223; white-space: nowrap\">Number {i}{k} of many words that run out of the picture</p>", 150 + k * 4, 10 + k * 9)).collect::<String>())).collect();
    std::fs::write(&f, format!("<film width=\"320\" height=\"320\"><style>film {{ background: #123; color: #fff }}</style>{scenes}</film>")).unwrap();
    let film = f.to_str().unwrap();
    std::fs::write(d.join("words.csv"), "key,en,de\nx,One,Eins\n").unwrap();
    let words = d.join("words.csv");
    let pack = d.join("f.pack");
    let o = d.join("o.png");
    let video = d.join("o.mp4");
    let asks: Vec<Vec<&str>> = vec![vec!["why", film], vec!["try", film, "#p1x1 font-size 30px", "#p2x2 font-size 30px"], vec!["state", film], vec!["doubts", film, "-o", o.to_str().unwrap()], vec!["check", film, "--languages", words.to_str().unwrap()], vec!["facts", film], vec!["back", film], vec!["voices"], vec!["music"], vec!["things"], vec!["sets"], vec!["parts"], vec!["render", film, "-o", video.to_str().unwrap(), "--draft"], vec!["stale", d.to_str().unwrap()], vec!["pack", film, "-o", pack.to_str().unwrap(), "--draft"], vec!["help"]];
    for ask in asks {
        let (_, text) = run(&ask);
        assert!(text.len() < 18_000, "{ask:?} answers with {} bytes", text.len());
        if let Some(l) = text.lines().find(|l| l.starts_with("Shortened to fit one answer.")) {
            let file = l.split(" is in ").nth(1).unwrap();
            assert!(std::fs::metadata(file).unwrap().len() as usize > text.len() / 2, "{l}");
        }
    }
    for ask in [vec!["why", film, "--json"], vec!["stale", d.to_str().unwrap(), "--json", "--all"], vec!["facts", film, "--json"]] {
        let text = String::from_utf8(Command::new(env!("CARGO_BIN_EXE_postyframes")).args(&ask).output().unwrap().stdout).unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(text.trim()).is_ok(), "{ask:?} {}", text.len());
    }
    let _ = std::fs::remove_dir_all(d);
}

const METAL: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

fn drawn_by(way: &str, args: &[&str]) -> (i32, String, String) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_postyframes"));
    run.current_dir(env!("CARGO_MANIFEST_DIR")).env("PF_DRAW", way).env("PF_CHIP_WAIT", "300").args(args);
    let own = (way == "race-fails").then(|| temp("way-race"));
    if let Some(d) = &own {
        run.env("PF_CHIP_DIR", d);
    }
    let out = run.output().unwrap();
    if let Some(d) = own {
        let _ = std::fs::remove_dir_all(d);
    }
    let said = String::from_utf8(out.stderr).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let sure = matches!(way, "chip" | "shared") && (cfg!(target_os = "macos") || std::env::var("PF_CHIP").is_ok_and(|v| v.contains("software")));
    assert!(way.ends_with("-fails") || !text.contains("The graphics chip stopped") && !(sure && text.contains("no graphics chip to use here")), "the processor had to take over: {text}");
    let said = said.lines().filter(|l| !l.starts_with("Getting the graphics chip ready") && !l.starts_with("Still working:")).collect::<Vec<_>>().join("\n");
    (out.status.code().unwrap(), text, said)
}

const SOLID: &str = r##"<film width="320" height="320" fps="10"><scene duration="3s" style="padding:0px"><world light="day" camera="{t*0.2} 1.6 6" look="0 0.6 0" style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#b98a5a" surface="planks"/><mesh shape="sphere" size="1.2" pos="0 0.6 0" color="#d9a441" metal="1" shine="0.9"/><mesh shape="box" size="0.8 0.8 0.8" pos="1.4 0.4 {t*0.3}" color="#c0392b"/></world></scene></film>"##;

#[test]
fn the_graphics_chip_and_the_processor_draw_the_same_picture() {
    let d = temp("ways");
    let ground = r##"<mesh shape="plane" size="30 1 30" color="#4a5a48" surface="grass"/>"##;
    let films = [
        ("day", r#"light="day""#, format!(r##"{ground}<mesh shape="box" size="1 1 1" pos="-1.2 0.5 0" color="#a5502f" surface="brick"/><mesh shape="sphere" size="1.2" pos="0.8 0.6 0" color="#d0d4da" metal="1" shine="0.9"/>"##)),
        ("night", r#"light="night""#, format!(r##"{ground}<flame pos="-1.2 0.3 0" size="0.7"/><light pos="0 4 2" to="0.6 0 0" cone="36" beam="0.5" power="2" reach="9"/><light pos="1.5 1.4 0.6" color="#ffb060" reach="5"/><mesh shape="sphere" size="0.6" pos="0.8 0.4 0" color="#ffffff"/><particles pos="0 0.2 0.6" rate="30" life="1.6" speed="0 1 0" spread="0.5" size="0.06" color="#ffb040" glow/>"##)),
        ("glass", r#"light="studio""#, r##"<mesh shape="plane" size="30 1 30" color="#3a3340"/><mesh shape="box" size="3 1.8 0.1" pos="0 0.9 -1" color="#e86f3c"/><mesh shape="sphere" size="1.2" pos="0 0.7 0.4" color="#cfe8ff" opacity="0.25" shine="0.95"/>"##.to_string()),
        ("sea", r#"light="golden""#, r##"<mesh shape="sea" size="60 1 60" color="#1f6f8f" wave="0.35" length="4"/>"##.to_string()),
        ("clear", r#"background="none""#, r##"<mesh shape="torus" size="1.4" pos="0 0.6 0" color="#d8b040" metal="1" shine="0.8"/>"##.to_string()),
        ("falls", r#"light="soft""#, r##"<mesh shape="plane" size="30 1 30" color="#d9d2c4"/><mesh shape="box" size="0.7" pos="0 1.6 0" turn="20 30 0" color="#e4572e" falls="0.1s"/><mesh shape="box" size="0.7" pos="0.2 0.35 0" color="#2f6fed" falls/>"##.to_string()),
        ("avoid", r#"light="day""#, r##"<mesh shape="plane" size="30 1 30" color="#c9b79c"/><mesh shape="sphere" size="0.7" pos="{t*0.4 - 0.4} 1.5 0" color="#e4572e" avoid="words"/><mesh shape="box" size="0.8" pos="0 0.4 0" color="#2f6fed"/>"##.to_string()),
        ("real-glass", r#"light="soft""#, r##"<mesh shape="plane" size="30 1 30" color="#d9d2c4"/><mesh shape="box" size="0.6 2 0.6" pos="-0.6 1 -1.4" color="#e4572e"/><mesh shape="sphere" size="1.4" pos="0 0.7 0" color="#ffffff" glass/>"##.to_string()),
    ];
    for (name, world, body) in films {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="480" height="480" fps="10"><scene duration="2s" style="padding:0px"><world camera="0 1.6 6" look="0 0.6 0" {world} style="position:absolute; inset:0px">{body}</world>{}</scene></film>"##, if name == "avoid" { r##"<h1 style="position:absolute; left:120px; top:110px; font-size:60px; color:#17324d">Words</h1>"## } else { "" })).unwrap();
        let picture = |way: &str| {
            let png = d.join(format!("{name}-{way}.png"));
            let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
            assert_eq!((code, said.as_str()), (0, ""), "{text}");
            image::open(&png).unwrap().to_rgba8().into_raw()
        };
        let processor = picture("processor");
        assert_eq!(processor, picture("no-chip"), "{name}");
        for way in ["chip", "shared"] {
            let chip = picture(way);
            let far: Vec<u8> = chip.iter().zip(&processor).map(|(a, b)| a.abs_diff(*b)).collect();
            let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
            let many = far.iter().filter(|v| **v > 8).count();
            assert!(mean < 0.3 && many < far.len() / 500, "{name}, {way}: mean {mean}, {many} values differ by more than 8");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn light_glows_alike_in_a_tall_picture_drawn_in_strips() {
    let d = temp("way-strips");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="1080" height="1920" fps="10"><scene duration="1s" style="padding:0px"><world background="#16181d" camera="0 1.6 6" look="0 1 0" style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#33363d"/><mesh shape="sphere" size="0.9" pos="0 1.4 0" color="#ffd08a" glow/></world></scene></film>"##).unwrap();
    let picture = |way: &str| {
        let png = d.join(format!("{way}.png"));
        let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{text}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    let processor = picture("processor");
    for way in ["chip", "shared"] {
        let far = picture(way).iter().zip(&processor).filter(|(a, b)| a.abs_diff(**b) > 4).count();
        assert!(far * 1000 < processor.len(), "{way}: {far} of {}", processor.len());
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_is_never_drawn_in_both_ways() {
    let pieces = |d: &std::path::Path| {
        let mut all: Vec<String> = std::fs::read_dir(d.join(".postyframes")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".mp4")).collect();
        all.sort();
        all
    };
    let make = |name: &str, way: &str| {
        let d = temp(name);
        let f = d.join("f.html");
        std::fs::write(&f, SOLID).unwrap();
        let (code, text, said) = drawn_by(way, &["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"]);
        assert_eq!((code, said.as_str()), (0, ""), "{text}");
        let film = std::fs::read(d.join("o.mp4")).unwrap();
        let made = pieces(&d);
        let _ = std::fs::remove_dir_all(d);
        (made, film, text)
    };
    let (own, film, text) = make("way-own", "processor");
    assert!(own.len() == 3 && text.contains("3D by the processor"), "{text}");
    for way in ["chip-fails", "race-fails", "no-chip"] {
        let (names, other, text) = make(&format!("way-{way}"), way);
        assert!(text.contains("3D by the processor"), "{way}, the summary names the wrong way: {text}");
        assert_eq!(names, own, "{way}: pieces of the processor are kept under other names: {text}");
        assert!(other == film, "{way}: the film differs from the processor's: {text}");
        assert!(if way == "no-chip" { !text.contains("The graphics chip stopped") } else { !METAL || text.contains("The graphics chip stopped") }, "{way}: {text}");
        let none = text.matches("no graphics chip to use here").count();
        assert!(if way == "no-chip" { none == 1 } else { none == 0 || !METAL && none == 1 }, "{text}");
    }
    let d = temp("way-glass");
    let f = d.join("f.html");
    std::fs::write(&f, SOLID.replacen("<mesh ", "<mesh glass ", 1)).unwrap();
    let (code, text, _) = drawn_by("chip", &["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"]);
    assert!(code == 0 && (!METAL || text.contains("3D by the graphics chip")), "{text}");
    let _ = std::fs::remove_dir_all(d);
    let (names, _, text) = make("way-chip", "chip");
    assert!(text.contains("by the graphics chip") != names.iter().any(|n| own.contains(n)), "{text}");
}

#[test]
fn every_size_is_drawn_alike_in_every_way() {
    let d = temp("way-sizes");
    let lights = r##"<light pos="-1.6 2.4 1.4" color="#ffb060" reach="6" power="1.4"/><light pos="1.8 2.2 0.8" color="#7fb0ff" reach="6"/><light pos="0 4 2" to="0.2 0 0" cone="40" beam="0.4" power="2" reach="9"/>"##;
    let plain = r##"<mesh shape="plane" size="30 1 30" color="#4a4d55"/><mesh shape="box" size="0.7" pos="-0.7 0.35 0.2" turn="0 25 0" color="#e4572e"/><mesh shape="sphere" size="0.5" pos="0.1 1.5 -0.3" color="#ffd08a" glow/><mesh shape="box" size="0.6 1.1 0.1" pos="0.7 0.55 0.5" turn="0 -20 0" color="#9fd0ff" opacity="0.4"/>"##;
    let bends = r##"<mesh shape="sphere" size="0.6" pos="-0.1 0.3 1.1" color="#ffffff" glass/><mesh shape="box" size="0.9 0.6 0.1" pos="0.2 0.95 -0.9" color="#ffffff"><skin width="256" height="170"><style>@keyframes across { from { transform: translateX(0px) } to { transform: translateX(160px) } }</style><div style="position: absolute; left: 0px; top: 30px; width: 70px; height: 100px; background: #e4002b; animation: across 1s linear both"></div></skin></mesh>"##;
    for (w, h, lit, bent) in [(1080, 1920, true, true), (1920, 1080, false, false), (1080, 1080, false, true), (886, 1920, true, false), (886, 1920, false, true)] {
        let name = format!("{w}x{h}-{lit}-{bent}");
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="{w}" height="{h}" fps="10"><scene duration="1s" style="padding:0px"><world light="{}" camera="0 1.5 5" look="0 0.8 0" style="position:absolute; inset:0px">{plain}{}{}</world></scene></film>"##, if lit { "night" } else { "soft" }, if lit { lights } else { "" }, if bent { bends } else { "" })).unwrap();
        let picture = |way: &str| {
            let png = d.join(format!("{name}-{way}.png"));
            let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
            assert_eq!((code, said.as_str()), (0, ""), "{text}");
            image::open(&png).unwrap().to_rgb8()
        };
        let processor = picture("processor");
        assert_eq!(processor.dimensions(), (w, h));
        for way in ["chip", "shared"] {
            let far: Vec<u8> = picture(way).as_raw().iter().zip(processor.as_raw()).map(|(a, b)| a.abs_diff(*b)).collect();
            let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
            let many = far.iter().filter(|v| **v > 8).count();
            assert!(mean < 0.3 && many < far.len() / 500, "{name}, {way}: mean {mean}, {many} of {} values differ by more than 8", far.len());
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_driver_that_hangs_is_left_and_the_processor_draws() {
    let d = temp("way-hangs");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, SOLID).unwrap();
    let ask = |way: &str| {
        let begun = std::time::Instant::now();
        let run = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", way).env("PF_CHIP_WAIT", "2").args(["still", f.to_str().unwrap(), "--at", "1", "-o", o.to_str().unwrap()]).output().unwrap();
        let text = String::from_utf8(run.stdout).unwrap();
        assert!(run.status.success(), "{text}");
        (image::open(&o).unwrap().to_rgba8().into_raw(), text, begun.elapsed().as_secs_f64())
    };
    let processor = ask("processor").0;
    let (picture, text, took) = ask("chip-hangs");
    assert!(picture == processor, "{text}");
    assert!(!cfg!(feature = "shared") || took >= 2.0 && text.contains("The graphics chip stopped: its driver was not ready after 2 s") && text.contains("the pictures are right"), "{took} s: {text}");
    let _ = std::fs::remove_dir_all(d);
}

fn forced(d: &std::path::Path, way: &str, home: &str, args: &[&str]) -> Command {
    let mut run = Command::new(env!("CARGO_BIN_EXE_postyframes"));
    run.current_dir(d).env("PF_DRAW", way).env("PF_CHIP_WAIT", "300").env("PF_CHIP_DIR", d.join(home)).args(args);
    if way.is_empty() {
        run.env_remove("PF_DRAW");
    }
    run
}

fn ended(mut run: Command) -> (Option<i32>, String, String) {
    let out = run.output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string())
}

fn solid_film(d: &std::path::Path, name: &str) -> (String, String) {
    std::fs::create_dir_all(d.join(name)).unwrap();
    std::fs::write(d.join(name).join("f.html"), SOLID).unwrap();
    (format!("{name}/f.html"), format!("{name}/o.mp4"))
}

fn frames_of(d: &std::path::Path, out: &str) -> Vec<u8> {
    Command::new("ffmpeg").current_dir(d).args(["-v", "error", "-i", out, "-f", "md5", "-"]).output().unwrap().stdout
}

fn unfinished(d: &std::path::Path, name: &str) -> Vec<String> {
    let all = |p: std::path::PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect::<Vec<_>>();
    all(d.join(name)).into_iter().chain(all(d.join(name).join(".postyframes"))).filter(|n| n.contains(".part") || n.starts_with("list-") || n.starts_with(".o-")).collect()
}

fn chip_is_sure(text: &str) -> bool {
    assert!(!cfg!(target_os = "macos") || !text.contains("no graphics chip to use here"), "{text}");
    !text.contains("no graphics chip to use here")
}

#[test]
fn a_driver_that_crashes_or_freezes_in_a_film_leaves_a_whole_film_by_the_processor() {
    let d = temp("way-crash");
    let (f, o) = solid_film(&d, "processor");
    let (code, text, _) = ended(forced(&d, "processor", "none", &["render", &f, "-o", &o, "--draft"]));
    assert!(code == Some(0) && text.contains("3D by the processor"), "{text}");
    let whole = frames_of(&d, &o);
    assert!(!whole.is_empty());
    for way in ["chip-crashes", "shared-crashes", "chip-freezes", "shared-freezes"] {
        let (f, o) = solid_film(&d, way);
        std::fs::write(d.join(&o), "the older film").unwrap();
        let (code, text, said) = ended(forced(&d, way, way, &["render", &f, "-o", &o, "--draft"]));
        if !chip_is_sure(&text) {
            continue;
        }
        let why = if way.ends_with("-crashes") { "its driver took the program down" } else { "it did not finish a picture within 5 s" };
        assert!(code == Some(0) && text.contains("3D by the processor") && text.matches(&format!("The graphics chip stopped: {why}")).count() == 1 && said.contains("Starting again, with the processor"), "{way}: {code:?} {text} {said}");
        assert_eq!(text.matches("Made 3 of 3 pieces, drew 30 of 30 frames").count(), 1, "{way}: {text}");
        assert!(frames_of(&d, &o) == whole, "{way}: the film is not the one the processor draws");
        assert_eq!(unfinished(&d, way), Vec::<String>::new(), "{way}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_crash_keeps_the_chip_from_that_film_and_a_second_film_from_all_for_a_day() {
    let d = temp("way-shun");
    let films: Vec<_> = ["one", "two", "three", "four"].iter().map(|n| solid_film(&d, n)).collect();
    let render = |way: &str, n: usize| ended(forced(&d, way, "home", &["render", &films[n].0, "-o", &films[n].1, "--draft"])).1;
    let first = render("shared-crashes", 0);
    if chip_is_sure(&first) {
        let text = render("", 0);
        assert!(text.contains("3D by the processor: the graphics chip stopped in this film less than a day ago, its driver took the program down") && text.contains("The chip is used again a day later, or at once with PF_DRAW=chip"), "{text}");
        let text = render("", 3);
        assert!(!text.contains("the graphics chip stopped") && (!cfg!(target_os = "macos") || text.contains("3D by the graphics chip")), "{text}");
        let text = render("shared-crashes", 1);
        assert!(text.contains("The graphics chip stopped: its driver took the program down"), "{text}");
        let text = render("", 2);
        assert!(text.contains("3D by the processor: the graphics chip stopped in two films within a day"), "{text}");
        let text = render("shared", 2);
        assert!(text.contains("3D by the graphics chip"), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_slow_picture_is_not_taken_for_a_chip_that_stopped() {
    let d = temp("way-slow");
    for way in ["chip-slow", "shared-slow"] {
        let (f, o) = solid_film(&d, way);
        let begun = std::time::Instant::now();
        let (code, text, said) = ended(forced(&d, way, way, &["render", &f, "-o", &o, "--draft"]));
        if chip_is_sure(&text) {
            assert!(code == Some(0) && text.contains("3D by the graphics chip") && !text.contains("stopped") && !said.contains("Starting again") && begun.elapsed().as_secs() >= 33, "{way}: {text} {said}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
fn under(parent: u32) -> Vec<u32> {
    let out = Command::new("ps").args(["-axo", "pid=,ppid=,comm="]).output().unwrap().stdout;
    String::from_utf8_lossy(&out).lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        let (pid, up, name) = (w.next()?.parse().ok()?, w.next()?.parse::<u32>().ok()?, w.next()?);
        (up == parent && name.contains("postyframes")).then_some(pid)
    }).collect()
}

#[cfg(unix)]
fn guarded(pid: u32, begun: std::time::SystemTime) -> bool {
    let note = std::env::temp_dir().join(format!("postyframes-guard-{pid}.txt"));
    std::fs::metadata(note).and_then(|m| m.modified()).is_ok_and(|m| m + std::time::Duration::from_secs(1) >= begun)
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().is_ok_and(|o| o.stdout.iter().any(|c| c.is_ascii_uppercase()) && !o.stdout.starts_with(b"Z"))
}

#[cfg(unix)]
fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..1200 {
        if done() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{what} did not happen in a minute");
}

#[cfg(unix)]
#[test]
fn the_second_process_ends_with_the_first_and_the_first_with_the_second() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    let d = temp("way-kill");
    let long = SOLID.replace("duration=\"3s\"", "duration=\"3600s\"");
    let send = |how: &str, to: String| assert!(Command::new("kill").args([how, "--", &to]).status().unwrap().success());
    for (name, how, signal) in [("first-killed", "-KILL", 9), ("first-asked", "-TERM", 15), ("second-asked", "-TERM", 15), ("second-killed", "-KILL", 9), ("both", "-INT", 2)] {
        let (f, o) = solid_film(&d, name);
        std::fs::write(d.join(&f), &long).unwrap();
        std::fs::write(d.join(&o), "the older film").unwrap();
        let null = std::process::Stdio::null;
        let begun = std::time::SystemTime::now();
        let mut run = forced(&d, "", "home", &["render", &f, "-o", &o, "--draft"]).process_group(0).stdin(null()).stdout(null()).stderr(null()).spawn().unwrap();
        let mut second = vec![];
        until("a second process", || {
            second = under(run.id());
            let over = run.try_wait().unwrap();
            assert!(over.is_none(), "{name}: the render ended before it was stopped: {over:?}");
            !second.is_empty()
        });
        assert!(second.len() == 1 && guarded(run.id(), begun), "{name}");
        until("a first piece", || std::fs::read_dir(d.join(name).join(".postyframes")).is_ok_and(|mut l| l.next().is_some()));
        match name {
            "both" => send(how, format!("-{}", run.id())),
            n if n.starts_with("first") => send(how, run.id().to_string()),
            _ => send(how, second[0].to_string()),
        }
        assert_eq!(run.wait().unwrap().signal(), Some(signal), "{name}");
        until("the end of the second process", || !alive(second[0]));
        assert_eq!(std::fs::read_to_string(d.join(&o)).unwrap(), "the older film", "{name}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn the_second_process_is_not_seen_from_outside() {
    let d = temp("way-unseen");
    let (f, _) = solid_film(&d, "film");
    let bad = SOLID.replace("shape=\"sphere\"", "shape=\"blob\"");
    std::fs::write(d.join("bad.html"), bad).unwrap();
    let shell = |way: &str, line: &str| {
        let mut run = Command::new("sh");
        run.current_dir(&d).env("PF_DRAW", way).env("PF_CHIP_WAIT", "300").env("PF_CHIP_DIR", d.join("home")).env("PF", env!("CARGO_BIN_EXE_postyframes")).env("F", &f).args(["-c", line]);
        ended(run)
    };
    for line in ["$PF render bad.html -o bad.mp4 2>&1", "$PF still $F --at 99 -o a.png 2>&1", "$PF still $F --at 1 -o a.png --json 2>&1", "$PF render $F -o film.txt 2>&1", "$PF still $F --at 1 -o a.png 2>&1"] {
        let plain = |t: String| t.lines().filter(|l| !l.starts_with("Still working") && !l.starts_with("Getting the graphics chip ready")).map(|l| l.split(' ').map(|w| if w.parse::<f64>().is_ok() { "n" } else { w }).collect::<Vec<_>>().join(" ") + "\n").collect::<String>();
        let (a, b) = (shell("processor", line), shell("chip", line));
        assert_eq!((a.0, plain(a.1)), (b.0, plain(b.1)), "{line}");
    }
    assert_ne!(shell("chip", "$PF render bad.html -o bad.mp4").0, Some(0));
    let (code, text, _) = shell("chip", "printf 'left for the next' | { $PF still $F --at 1 -o a.png > /dev/null; cat; }");
    assert!(code == Some(0) && text == "left for the next", "{text}");
    let flat = "<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"20s\" style=\"background:#fff\"><p style=\"position:absolute; left:{t*9}; top:9px; width:90px; font-size:20px\">One</p></scene></film>".replace("left:{t*9}", "left:9px");
    std::fs::write(d.join("flat.html"), flat).unwrap();
    let null = std::process::Stdio::null;
    let begun = std::time::SystemTime::now();
    let mut run = forced(&d, "", "home", &["render", "flat.html", "-o", "flat.mp4"]).stdin(null()).stdout(null()).stderr(null()).spawn().unwrap();
    let mut looks = 0;
    while run.try_wait().unwrap().is_none() {
        assert!(!guarded(run.id(), begun), "a flat film starts no second process");
        looks += 1;
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(looks > 10, "{looks}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_crash_in_3d_that_only_a_script_makes_is_caught_too() {
    let d = temp("way-late");
    let (f, o) = solid_film(&d, "film");
    let (head, rest) = SOLID.split_once("<world").unwrap();
    let (body, tail) = rest.split_once("</world>").unwrap();
    std::fs::write(d.join(&f), format!("{head}<script>emit('<wor' + 'ld{body}</wor' + 'ld>')</script>{tail}")).unwrap();
    let (code, text, _) = ended(forced(&d, "processor", "none", &["render", &f, "-o", "film/p.mp4", "--draft"]));
    assert!(code == Some(0) && text.contains("3D by the processor"), "{text}");
    std::fs::remove_dir_all(d.join("film/.postyframes")).unwrap();
    let (code, text, said) = ended(forced(&d, "shared-crashes", "home", &["render", &f, "-o", &o, "--draft"]));
    if chip_is_sure(&text) {
        assert!(code == Some(0) && text.matches("The graphics chip stopped: its driver took the program down").count() == 1 && text.matches("Made 3 of 3 pieces").count() == 1, "{text} {said}");
    }
    assert!(frames_of(&d, &o) == frames_of(&d, "film/p.mp4"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn a_cancelled_call_leaves_no_second_process() {
    use serde_json::json;
    let d = temp("way-cancel");
    let (f, _) = solid_film(&d, "film");
    std::fs::write(d.join(&f), SOLID.replace("duration=\"3s\"", "duration=\"3600s\"")).unwrap();
    let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[("PF_ANSWER", "900"), ("PF_CHIP_DIR", d.join("home").to_str().unwrap()), ("PF_CHIP_WAIT", "300")]);
    let id = host.send("tools/call", json!({"name": "look", "arguments": {"films": [d.join(&f)]}}));
    let (mut first, mut second) = (vec![], vec![]);
    until("a look with a second process", || {
        if let Ok(early) = host.lines.try_recv() {
            panic!("the call ended before it was cancelled: {early}");
        }
        first = under(host.program.id());
        second = first.iter().flat_map(|p| under(*p)).collect();
        !second.is_empty()
    });
    std::io::Write::write_all(&mut host.pipe, format!("{}\n", json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}})).as_bytes()).unwrap();
    until("the end of both", || first.iter().chain(&second).all(|p| !alive(*p)));
    drop(host.pipe);
    assert!(host.program.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn a_run_without_crash_protection_says_so_and_goes_on() {
    let d = temp("way-alone");
    let (f, _) = solid_film(&d, "film");
    let ask = |spare: &str, out: &str| {
        let mut run = forced(&d, "", "home", &["still", &f, "--at", "1", "-o", out]);
        run.env("TMPDIR", d.join(spare));
        ended(run)
    };
    std::fs::create_dir(d.join("spare")).unwrap();
    let (kept, alone) = (ask("spare", "a.png"), ask("missing", "b.png"));
    assert!(kept.0 == Some(0) && !kept.2.contains("crash protection"), "{kept:?}");
    assert!(alone.0 == Some(0) && alone.2.matches("Going on without crash protection: a second process did not start (").count() == 1 && !alone.1.contains("crash protection"), "{alone:?}");
    assert!(std::fs::read(d.join("a.png")).unwrap() == std::fs::read(d.join("b.png")).unwrap());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_crash_behind_the_mcp_server_is_told_and_the_server_goes_on() {
    let d = temp("way-mcp");
    let (f, o) = solid_film(&d, "film");
    let ask = |id: u32, name: &str, args: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}).to_string();
    let mut p = forced(&d, "shared-crashes", "home", &["mcp"]).env("PF_ANSWER", "900").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let lines = [ask(1, "render", serde_json::json!({"film": d.join(&f), "out": d.join(&o), "draft": true})), ask(2, "parts", serde_json::json!({}))].join("\n");
    std::io::Write::write_all(&mut p.stdin.take().unwrap(), (lines + "\n").as_bytes()).unwrap();
    let text = String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    if chip_is_sure(&text) {
        assert!(text.contains("3D by the processor") && text.contains("The graphics chip stopped: its driver took the program down"), "{text}");
    }
    assert!(!frames_of(&d, &o).is_empty());
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(feature = "shared")]
#[test]
fn a_driver_that_takes_the_program_down_does_so_only_in_a_trial() {
    let d = temp("way-breaks");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    std::fs::write(&f, SOLID).unwrap();
    let ask = |way: &str, home: &str| {
        let run = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", way).env("PF_CHIP_WAIT", "300").env("PF_CHIP_DIR", d.join(home)).args(["still", f.to_str().unwrap(), "--at", "1", "-o", o.to_str().unwrap()]).output().unwrap();
        let text = String::from_utf8(run.stdout).unwrap();
        assert!(run.status.success(), "{way}: {text}");
        let notes: Vec<String> = std::fs::read_dir(d.join(home)).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("tried-")).map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        (image::open(&o).unwrap().to_rgba8().into_raw(), text, notes)
    };
    let processor = ask("processor", "none").0;
    for way in ["chip-breaks-early", "chip-breaks"] {
        for turn in 0..2 {
            let (picture, text, notes) = ask(way, way);
            assert!(picture == processor, "{way} {turn}: {text}");
            assert!(way == "chip-breaks" && !text.contains("The graphics chip stopped") && notes.iter().all(|n| n.starts_with("good\n\n")) || text.contains("The graphics chip stopped: its driver took a test program down") && notes.len() == 1 && notes[0].starts_with("broke\n"), "{way} {turn}: {text} {notes:?}");
        }
    }
    let (_, text, notes) = ask("shared", "fine");
    assert!(!text.contains("The graphics chip stopped") && notes.len() == 1 && notes[0].starts_with("good\n"), "{text} {notes:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_answer_says_when_the_graphics_chip_stopped() {
    let d = temp("way-says");
    let path = |n: &str| d.join(n).to_str().unwrap().to_string();
    let glass = SOLID.replacen("<mesh ", "<mesh glass ", 1);
    for (name, html) in [("plain", SOLID), ("glass", glass.as_str())] {
        let f = path(&format!("{name}.html"));
        std::fs::write(&f, html).unwrap();
        for (k, ask) in [vec!["still", &f, "--at", "1.5"], vec!["sheet", &f], vec!["look", &f]].into_iter().enumerate() {
            let out = path(&format!("{name}{k}.png"));
            let (code, text, said) = drawn_by("chip-fails", &[ask, vec!["-o", &out]].concat());
            assert!(code == 0 && said.is_empty() && std::path::Path::new(&out).is_file(), "{text} {said}");
            assert!(!METAL || text.matches("The graphics chip stopped").count() == 1 && text.contains("the pictures are right, it only takes longer"), "{text}");
            let (_, text, _) = drawn_by("processor", &["still", &f, "--at", "1.5", "-o", &out]);
            assert!(!text.contains("graphics chip"), "{text}");
        }
    }
    let flat = path("flat.html");
    std::fs::write(&flat, r#"<film width="320" height="320" fps="10"><scene duration="2s"><h1>Hello</h1></scene></film>"#).unwrap();
    let (_, text, _) = drawn_by("chip-fails", &["still", &flat, "--at", "1", "-o", &path("flat.png")]);
    assert!(!text.contains("graphics chip"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_chip_command_says_what_draws_and_measures_it() {
    let (code, text, _) = drawn_by("no-chip", &["chip"]);
    assert!(code == 0 && text.contains("3D is drawn by the processor on this machine"), "{text}");
    let (code, text, _) = drawn_by("shared", &["chip"]);
    let none = text.contains("3D is drawn by the processor on this machine");
    assert!(code == 0 && (none || text.contains("Picture difference") && text.contains("times as fast") && !text.contains("FAILED")), "{text}");
    assert!(!none || !std::env::var("PF_CHIP").is_ok_and(|v| v.contains("software")), "{text}");
}

#[test]
fn parts_of_a_3d_film_are_drawn_the_same_way_and_fit_together() {
    let d = temp("way-parts");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    std::fs::write(&f, SOLID).unwrap();
    let base = ["render", f.to_str().unwrap(), "-o", out.to_str().unwrap(), "--draft"];
    for part in ["1/2", "2/2"] {
        let (code, text) = run(&[&base[..], &["--part", part]].concat());
        assert!(code == 0 && text.contains("3D by the processor"), "{text}");
    }
    let (code, text) = run(&base);
    assert!(code == 0 && text.contains("Made 0 of 3") && text.contains("3D by the processor"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_3d_film_is_the_same_every_time_on_the_chip_and_films_do_not_disturb_each_other() {
    let d = temp("chip-again");
    let glass = SOLID.replacen("<mesh ", "<mesh glass ", 1);
    let make = |name: &str, films: &[(&str, &str)], env: &[(&str, &str)]| -> (Vec<u8>, bool, String) {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        let mut args = vec!["render".to_string()];
        for (n, text) in films {
            std::fs::write(home.join(format!("{n}.html")), text).unwrap();
            args.push(home.join(format!("{n}.html")).to_string_lossy().to_string());
        }
        args.extend(["-o".to_string(), home.join("out").to_string_lossy().to_string(), "--draft".into()]);
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_CHIP_DIR", d.join("home")).envs(env.iter().copied()).args(&args).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).to_string();
        assert!(o.status.success(), "{text}{}", String::from_utf8_lossy(&o.stderr));
        let line = text.lines().find(|l| l.contains("solid.mp4 ")).unwrap();
        let chip = line.contains("3D by the graphics chip");
        let why = line.split_once("3D by the processor: ").map_or("", |w| w.1).to_string();
        assert!(chip || !why.is_empty() || env.contains(&("PF_DRAW", "processor")), "{name}: the processor drew it and nothing says why: {text}");
        (std::fs::read(home.join("out/solid.mp4")).unwrap(), chip, why)
    };
    let other = ("glass", glass.as_str());
    let own = ("solid", SOLID);
    let real = cfg!(all(target_os = "macos", target_arch = "aarch64")) && Command::new("sysctl").args(["-n", "kern.hv_vmm_present"]).output().is_ok_and(|o| o.stdout.starts_with(b"0"));
    let plain = make("plain", &[own, other], &[("PF_DRAW", "processor")]);
    let mut first = None;
    let fresh = d.join("home-fails").to_string_lossy().to_string();
    for (name, films, env) in [("one", vec![own, other], vec![]), ("two", vec![own, other], vec![]), ("after-glass", vec![other, own], vec![]), ("fails", vec![other, own], vec![("PF_DRAW", "race-fails"), ("PF_CHIP_DIR", fresh.as_str())]), ("one-core", vec![own, other], vec![("PF_CORES", "1")]), ("seven", vec![other, own], vec![("PF_CORES", "7")]), ("small", vec![own, other], vec![("PF_MEMORY", "900")])] {
        let got = make(name, &films, &env);
        if name == "fails" {
            assert!(!got.1 && (got.2.starts_with("the chip stopped, ") || got.2.starts_with("no graphics chip to use here") || !real && got.2.starts_with("it is faster than the graphics chip")), "{}", got.2);
        } else if !got.1 {
            assert!(!real, "{name}: this Mac has a real chip, and the processor drew the film: {}", got.2);
            eprintln!("{name}: by the processor on a machine whose chip may be virtual or missing: {}", got.2);
        }
        let same = if got.1 { first.get_or_insert_with(|| got.0.clone()) } else { &plain.0 };
        assert!(got.0 == *same, "{name}: another picture, chip {} {}", got.1, got.2);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn eight_pixels_at_once_give_the_same_picture_as_one_by_one() {
    let d = temp("wide");
    let row = |names: &[&str], light: &str, more: &str| -> String {
        let things: String = names.iter().enumerate().map(|(i, s)| {
            let x = i as f32 * 1.3 - (names.len() - 1) as f32 * 0.65;
            format!(r##"<mesh shape="box" size="1 1 1" pos="{x} 0.6 -0.6" turn="8 24 0" color="#b08a60" surface="{s}"/><mesh shape="sphere" size="0.7" pos="{x} 0.35 0.9" color="#c9a070" surface="{s}" shine="0.7"/>"##)
        }).collect();
        format!(r##"<world camera="1.5 2 6" look="0 0.6 0" {light} style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#8a7a68"/>{things}{more}</world>"##)
    };
    let films = [
        ("first", row(&["wood", "planks", "stone", "marble", "brushed"], r#"light="day""#, "")),
        ("second", row(&["crust", "brick", "grass", "fabric", "rock"], r#"light="golden" haze="14""#, "")),
        ("lamps", row(&["wood", "stone"], r#"light="night""#, r##"<light pos="0 4 2" to="0.6 0 0" cone="36" power="2" reach="9"/><light pos="1.5 1.4 0.6" color="#ffb060" reach="5"/><flame pos="-1.6 0.3 1.6" size="0.5"/><mesh shape="torus" size="0.9" pos="1.8 0.5 1.2" color="#d8b040" metal="1" shine="0.8"/>"##)),
        ("peak", r##"<world light="soft" camera="0 3 12" look="0 1.5 0" style="position:absolute; inset:0px"><mesh shape="mountain" size="9 4 9" color="#7d7468" snow="0.5"/></world>"##.to_string()),
    ];
    for (name, world) in films {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="480" height="360" fps="10"><scene duration="2s" style="padding:0px">{world}</scene></film>"##)).unwrap();
        let picture = |way: &str| {
            let png = d.join(format!("{name}-{way}.png"));
            let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
            assert_eq!((code, said.as_str()), (0, ""), "{text}");
            image::open(&png).unwrap().to_rgba8().into_raw()
        };
        let (eight, one) = (picture("processor"), picture("plain"));
        let far: Vec<u8> = eight.iter().zip(&one).map(|(a, b)| a.abs_diff(*b)).collect();
        let (most, many) = (far.iter().max().unwrap(), far.iter().filter(|v| **v > 0).count());
        assert!(eight.len() == one.len() && *most <= 2 && many < far.len() / 500, "{name}: largest {most}, {many} of {} values differ", far.len());
    }
    let _ = std::fs::remove_dir_all(d);
}

fn cause_film(d: &std::path::Path, name: &str, body: &str) -> (i32, String, String) {
    let f = d.join(name);
    std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><style>film {{ background: #ffffff }} div {{ position: absolute; left: 100px; top: 200px; width: 80px; height: 80px; background: #e4572e }}</style>\n{body}\n</film>")).unwrap();
    let (code, check) = run(&["check", f.to_str().unwrap()]);
    let motion = if check.contains("can't be read") { String::new() } else { run(&["motion", f.to_str().unwrap()]).1 };
    (code, check, motion)
}

fn worked_out(motion: &str, who: &str) -> f64 {
    let line = motion.lines().skip_while(|l| !l.starts_with("Times worked out")).find(|l| l.contains(who)).unwrap_or_else(|| panic!("{who} is not in {motion}"));
    line.split(" s").next().unwrap().trim().parse().unwrap()
}

#[test]
fn a_time_follows_its_cause() {
    let d = temp("cause");
    let film = |at: &str, long: &str| format!("<scene id=\"one\" duration=\"#steam ends + 1s\"><div id=\"lid\" at=\"{at}\" motion=\"fall {long}\"></div><div id=\"steam\" at=\"#lid lands\" style=\"left: 250px; animation: pop 0.5s both\"></div><camera shake=\"8\" at=\"#lid lands\"/><sound name=\"hit\" start=\"#lid lands\"/></scene>\n<scene id=\"two\" duration=\"3s\"><div id=\"end\" at=\"#steam ends + 1.5s\"></div></scene>");
    for (at, long, lands) in [("0.5s", "1s", 1.02), ("1.5s", "1s", 2.02), ("0.5s", "2s", 1.54)] {
        let (code, check, motion) = cause_film(&d, "f.html", &film(at, long));
        assert_eq!(code, 0, "{check}");
        for (who, want) in [("#steam", lands), ("<camera>", lands), ("<sound>", lands), ("#one", lands + 1.5), ("#end", lands + 2.0)] {
            assert!((worked_out(&motion, who) - want).abs() < 0.011, "{who} should be at {want}: {motion}");
        }
    }
    let facts = run(&["facts", d.join("f.html").to_str().unwrap(), "--at", "1.8"]).1;
    assert!(facts.contains("at 1.54 s (when #lid lands)"), "{facts}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cause_that_cannot_be_says_why() {
    let d = temp("causewrong");
    let lid = "<div id=\"lid\" motion=\"fall\"></div>";
    for (body, want) in [
        (format!("{lid}<div id=\"b\" at=\"#lid land\"></div>"), "The nearest one is lands: \"#lid lands\""),
        (format!("{lid}<div id=\"b\" at=\"#lod lands\"></div>"), "The nearest one is #lid"),
        (format!("{lid}<div id=\"b\" at=\"#lid ends + 9s\"></div>"), "its scene ends at 4 s"),
        ("<div id=\"a\"></div><div id=\"b\" at=\"#a lands\"></div>".into(), "#a does not move, so it never lands"),
        ("<div id=\"a\" at=\"#b ends\"></div>\n<div id=\"b\" at=\"#a ends\"></div>".into(), "#a at=\"#b ends\" on line 2, which waits for #b at=\"#a ends\" on line 3"),
        ("<div id=\"a\" at=\"#a ends\"></div>".into(), "waits for itself"),
    ] {
        let (code, check, _) = cause_film(&d, "f.html", &format!("<scene duration=\"4s\">{body}</scene>"));
        assert!(code != 0 && check.contains(want), "{want}: {check}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cause_works_inside_a_world_and_a_drawing() {
    let d = temp("causeworld");
    let film = |from: &str| format!("<scene duration=\"5s\"><world light=\"soft\" background=\"#ffffff\" style=\"position: absolute; inset: 0px\"><let go=\"line(t, {from}, {from} + 1)\" touch=\"#ball meets #cube\" push=\"ramp(t, touch, touch + 0.5)\"/><mesh id=\"ball\" shape=\"box\" size=\"1\" pos=\"{{-3 + 2*go}} 0.5 0\"/><mesh id=\"cube\" shape=\"box\" size=\"1\" pos=\"{{0.5 + push}} 0.5 0\"/><mesh id=\"late\" shape=\"box\" size=\"0.4\" pos=\"0 2 0\" from=\"#cube ends\"/><shot on=\"ball cube\"/></world></scene>");
    for from in [0.5, 1.5] {
        let (code, check, motion) = cause_film(&d, "f.html", &film(&from.to_string()));
        assert!(code != 0 && check.contains("#ball and #cube never touch") && check.contains("0.50 units apart"), "{check} {motion}");
        let (_, check, motion) = cause_film(&d, "f.html", &film(&from.to_string()).replace("2*go", "2.5*go"));
        assert!((worked_out(&motion, "touch") - from - 1.0).abs() < 0.02 && (worked_out(&motion, "#late") - from - 1.5).abs() < 0.04, "{check} {motion}");
    }
    let (_, check, motion) = cause_film(&d, "g.html", "<scene duration=\"4s\"><svg viewBox=\"0 0 400 400\"><let done=\"#dot ends\"/><circle id=\"dot\" cx=\"{50 + 100*ramp(t, 0.5, 1.5)}\" cy=\"90\" r=\"30\"/><rect id=\"bar\" x=\"0\" y=\"200\" width=\"{300*ramp(t, done, done + 1)}\" height=\"50\"/><g at=\"#bar ends\" id=\"g\"><circle cx=\"300\" cy=\"90\" r=\"30\"/></g></svg></scene>");
    assert!((worked_out(&motion, "done") - 1.5).abs() < 0.03 && (worked_out(&motion, "#g") - 2.5).abs() < 0.06, "{check} {motion}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn promises_are_kept_or_broken_with_numbers() {
    let d = temp("expect");
    let lid = "<div id=\"lid\" at=\"0.5s\" motion=\"fall 1s\"></div><div id=\"table\" style=\"left: 0px; top: 280px; width: 400px\"></div>";
    let good = "<expect what=\"#table\" fills=\"19%\" at=\"0s\"/><expect what=\"#lid\" moves=\"down 400px\"/><expect what=\"#lid\" touches=\"#table\" at=\"#lid lands\"/><expect what=\"#lid\" stays=\"in frame\"/><expect what=\"#lid lands\" before=\"#lid ends\"/><expect what=\"#lid\" with=\"#lid\"/><expect what=\"#lid\" still=\"1s\"/>";
    let (code, check, _) = cause_film(&d, "good.html", &format!("<scene duration=\"4s\">{lid}{good}</scene>"));
    assert!(code == 0 && check.contains("Promises: 7 of 7 kept") && check.contains("kept    #lid touches #table at 1.02 s"), "{check}");
    for (line, want) in [
        ("fills=\"16%\" at=\"end\"", "its box fills 4.0% at 3.97 s; make it 2.00 times as wide and high"),
        ("moves=\"right 50px\"", "50 px too little"),
        ("touches=\"#table\" at=\"0.8s\"", "they first touch at 1.0"),
        ("stays=\"in frame\" from=\"0s\"", "past the top edge at"),
        ("before=\"#table\"", "#lid before #table: 0.5 s and 0 s; let #table come at least 0.5 s later"),
        ("fils=\"20%\"", "The nearest one is fills="),
    ] {
        let (code, check, _) = cause_film(&d, "bad.html", &format!("<scene duration=\"4s\">{lid}\n<expect what=\"#lid\" {line}/></scene>"));
        assert!(code != 0 && check.contains(want) && check.contains("(line 3)"), "{want}: {check}");
    }
    let plain = std::fs::read(d.join("good.html")).unwrap();
    std::fs::write(d.join("bare.html"), String::from_utf8(plain).unwrap().replace(good, "")).unwrap();
    let still = |n: &str| {
        let png = d.join("s.png");
        run(&["still", d.join(n).to_str().unwrap(), "--at", "0.9", "-o", png.to_str().unwrap()]);
        std::fs::read(png).unwrap()
    };
    assert!(still("good.html") == still("bare.html"), "a promise draws nothing");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_writes_causes_and_promises_that_hold() {
    let d = temp("startcause");
    let b = d.join("brief.md");
    for (kind, seen) in [
        ("film", "A teapot drops onto the table. When it lands, steam rises. Then a cup slides in and stops beside it."),
        ("3D film", "A ball drops onto the floor. When it lands, a cup slides in. Then a lamp turns on."),
    ] {
        let f = d.join("f.html");
        std::fs::write(&b, format!("# One {kind}\n\n## 1. Kettle Corner\n- **Shape:** Square (1080x1080). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Fresh pot\" / \"Kettle Corner\"\n- **Mood:** Warm\n- **Colours:** red (#e4572e), cream (#f5ead4), brown (#2a1c14)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert!(code == 0 && said.contains("Times written as causes"), "{said}");
        let film = std::fs::read_to_string(&f).unwrap();
        assert!(film.contains(" lands\"") && film.matches("<expect ").count() >= 3, "{film}");
        let at: f64 = film.split(" lands=\"").skip(1).find_map(|r| r.split(['s', '"']).next()?.parse().ok()).unwrap_or_else(|| panic!("{film}"));
        assert!(at < 0.9, "{film}");
        let check = run(&["check", f.to_str().unwrap()]).1;
        assert!(check.contains(" 0 errors") && check.contains("Promises: ") && !check.contains("broken"), "{check}");
        let when = |f: &std::path::Path| {
            let m = run(&["motion", f.to_str().unwrap()]).1;
            let at = m.lines().skip_while(|l| !l.starts_with("Times worked out")).find(|l| l.contains(" lands")).and_then(|l| l.split(" s").next()?.trim().parse::<f64>().ok());
            at.unwrap_or_else(|| panic!("{m}"))
        };
        let was = when(&f);
        std::fs::write(&f, film.replacen(&format!(" lands=\"{at}s"), &format!(" lands=\"{}s", at + 1.0), 1)).unwrap();
        assert!((when(&f) - was - 1.0).abs() < 0.02, "the effect moves with its cause");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cause_can_wait_for_a_story_event() {
    let d = temp("causestory");
    let f = d.join("f.html");
    let film = |first: &str| format!(r##"<film width="600" height="600" fps="30"><style>film {{ background: #ffffff; color: #111111 }} .row {{ background: #dddddd; padding: 20px; font-size: 40px }}</style><scene duration="story"><div id="a" class="row">Hello there</div><div id="b" class="row">Second</div><div id="c" class="row" style="background: #0000ff; width: 400px">Third</div><div id="dot" at="#c lands" style="position: absolute; left: 20px; top: 20px; width: 40px; height: 40px; background: #e4572e"></div><story>{first}add #b; #b becomes #c; wait 1s</story><expect what="#dot" with="#dot"/></scene></film>"##);
    let mut was = 0.0;
    for (first, later) in [("", 0.0), ("wait 1s; ", 1.0)] {
        std::fs::write(&f, film(first)).unwrap();
        let (code, check) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && check.contains("Promises: 1 of 1 kept"), "{check}");
        let (_, motion) = run(&["motion", f.to_str().unwrap()]);
        let turn = numbers(motion.lines().find(|l| l.contains("#b becomes #c  →")).unwrap_or_else(|| panic!("{motion}")));
        let at = worked_out(&motion, "#dot");
        assert!(at > turn[0] && at <= turn[1] + 0.02, "{motion}");
        assert!(later == 0.0 || (at - was - later).abs() < 0.03, "{was} {at}: {motion}");
        was = at;
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cause_follows_what_falls_exactly() {
    let d = temp("causefall");
    let world = |from: &str| format!("<scene duration=\"6s\"><world light=\"soft\" background=\"#ffffff\" style=\"position: absolute; inset: 0px\"><let hit=\"#ball meets #cup\" on=\"#all ends + 0.1s\"/><mesh shape=\"plane\" size=\"30 1 30\" color=\"#dddddd\"/><mesh id=\"ball\" shape=\"sphere\" size=\"0.8\" pos=\"0 3 0\" falls=\"{from}s\" bounce=\"0.3\"/><mesh id=\"cup\" shape=\"box\" size=\"1 0.5 1\" pos=\"0 0.25 0\" falls/><mesh id=\"late\" shape=\"box\" size=\"0.4\" pos=\"2 {{0.2 + ramp(t, hit, on)}} 0\"/><shot on=\"ball cup\"/></world><div id=\"end\" at=\"#ball ends\"></div><expect what=\"#ball lands\" before=\"#end\"/></scene>");
    let flat = |from: &str| format!("<scene duration=\"5s\"><svg viewBox=\"0 0 400 400\" style=\"position: absolute; inset: 0px\"><rect id=\"low\" x=\"160\" y=\"320\" width=\"80\" height=\"80\" lands=\"0.4s\"/><rect id=\"top\" x=\"165\" y=\"250\" width=\"70\" height=\"70\" lands=\"{from}s\"/><circle id=\"dot\" cx=\"40\" cy=\"40\" r=\"20\" at=\"#top lands\"/><circle id=\"rest\" cx=\"360\" cy=\"40\" r=\"20\" at=\"#all ends\"/></svg></scene>");
    let times = |body: &str, who: &[&str]| {
        let (code, check, motion) = cause_film(&d, "f.html", body);
        assert!(code == 0 || !check.contains("error   cause"), "{check}");
        let told = |what: &str| motion.split(what).nth(1).map(|x| numbers(x)[0]).unwrap_or_else(|| panic!("{what}: {motion}"));
        (who.iter().map(|w| worked_out(&motion, w)).collect::<Vec<f64>>(), told("Everything is still from"), motion)
    };
    let (a, still, m) = times(&world("0.5"), &["hit", "<let> on", "#end"]);
    let (b, _, _) = times(&world("1.5"), &["hit", "<let> on", "#end"]);
    assert!((a[1] - still - 0.1).abs() < 0.011, "{m}");
    assert!(a.iter().zip(&b).all(|(x, y)| (y - x - 1.0).abs() < 0.03), "{a:?} {b:?} {m}");
    let (a, still, m) = times(&flat("1"), &["#dot", "#rest"]);
    let (b, _, _) = times(&flat("2"), &["#dot", "#rest"]);
    assert!((a[0] - 1.0).abs() < 0.011 && (b[0] - 2.0).abs() < 0.011 && (a[1] - still).abs() < 0.011 && b[1] > 2.0, "{a:?} {b:?} {m}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn ends_waits_for_the_last_bit_of_a_soft_stop() {
    let d = temp("causesoft");
    let (_, check, motion) = cause_film(&d, "f.html", "<scene duration=\"5s\"><world light=\"soft\" background=\"#ffffff\" style=\"position: absolute; inset: 0px\"><let done=\"#box ends\"/><mesh id=\"box\" shape=\"box\" size=\"1\" pos=\"{-1 + 2*ramp(t, 0.5, 2.5)} 0.5 0\"/><mesh id=\"b\" shape=\"box\" size=\"0.5\" pos=\"{2 + ramp(t, done, done + 0.5)} 2 0\"/><shot on=\"box b\"/></world></scene>");
    let at = worked_out(&motion, "done");
    assert!(at > 2.4 && at < 2.52, "{check} {motion}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cause_works_with_marks_values_languages_and_scripts() {
    let d = temp("cause-all");
    let f = d.join("f.html");
    std::fs::write(d.join("prices.json"), r#"{"pro": "$29"}"#).unwrap();
    std::fs::write(d.join("words.csv"), "key,en,de\nhead,Order now,Jetzt bestellen\n").unwrap();
    std::fs::write(&f, r##"<film width="540" height="540" fps="30"><source name="price" from="prices.json" at="pro"/><style>@keyframes in { from { transform: translateX(-300px) } to { transform: translateX(0px) } } h1 { font-size: 60px }</style>
<scene id="a" duration="4s"><h1 id="head" style="animation: in 1s linear both">{{head|Order now}}</h1><p id="cost" at="#head ends + 0.5s" style="font-size: 50px">{{price}}</p>
<script>emit('<p id="made" at="#cost starts + 0.25s" style="font-size: 50px">Made by a script</p>')</script>
<mark on="#cost" look="box" at="#head ends + 1s"/><mark on="#head" look="underline" at="#head stops"/>
<expect what="#head ends" before="#cost" by="0.4s"/></scene></film>"##).unwrap();
    let film = f.to_str().unwrap();
    let (code, text) = run(&["check", film]);
    assert!(code == 0 && text.contains("Promises: 1 of 1 kept"), "{text}");
    let (code, text) = run(&["check", film, "--languages", d.join("words.csv").to_str().unwrap()]);
    assert!(code == 0 && !text.contains("cause") && !text.contains("mark"), "{text}");
    let (code, text) = run(&["motion", film]);
    assert!(code == 0 && text.contains("#cost at") && text.contains("#made at"), "{text}");
    let at = |t: &str| run(&["facts", film, "--at", t]).1;
    assert!(!at("1.4").contains("$29") && !at("1.4").contains("#cost  x"), "{}", at("1.4"));
    assert!(at("1.6").contains("#cost") && !at("1.6").contains("#made  x") && at("1.8").contains("#made"), "{}", at("1.8"));
    let marks = at("3");
    assert!(marks.lines().any(|l| l.contains("box on #cost") && l.contains("on from 2.00")) && marks.lines().any(|l| l.contains("underline on #head") && l.contains("on from 1.00")), "{marks}");
    let pack = d.join("f.pack");
    assert_eq!(run(&["pack", film, "-o", pack.to_str().unwrap()]).0, 0);
    let text = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, text.replace("by=\"0.4s\"", "by=\"0.9s\"")).unwrap();
    let (code, said) = run(&["check", film]);
    assert!(code == 1 && said.contains("broken") && said.contains("Promises: 0 of 1 kept"), "{said}");
    let (_, said) = run(&["why", film]);
    assert!(said.contains("broken"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_with_causes_still_knows_every_file_it_uses() {
    let d = temp("cause-files");
    std::fs::write(d.join("one.html"), r##"<scene id="one" duration="3s"><p id="a" style="animation: rise 0.5s both">First</p><img src="p.svg" at="#a ends" style="width: 80px; height: 80px"/></scene>"##).unwrap();
    std::fs::write(d.join("p.svg"), r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#ff0000"/></svg>"##).unwrap();
    std::fs::write(d.join("f.html"), r##"<film width="320" height="320" fps="10"><scene src="one.html"/></film>"##).unwrap();
    let pack = d.join("f.pack");
    let (code, text) = run(&["pack", d.join("f.html").to_str().unwrap(), "-o", pack.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let raw = std::fs::read(&pack).unwrap();
    let has = |n: &str| raw.windows(n.len()).any(|w| w == n.as_bytes());
    assert!(has("one.html") && has("p.svg"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

fn world_with(body: &str) -> String {
    format!("<film width=\"480\" height=\"270\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><world camera=\"0 2 7\" look=\"0 1 0\" light=\"soft\" style=\"position:absolute; inset:0px\"><mesh shape=\"plane\" size=\"30 1 30\"/>{body}</world></scene></film>")
}

#[test]
fn ready_things_bounce_and_sound_like_what_they_are_made_of() {
    let d = temp("made");
    let hits = |body: &str| {
        let (_, said) = physics_of(&d, "m", &world_with(body));
        let l = said.lines().find(|l| l.trim_start().starts_with("#a ")).unwrap_or_else(|| panic!("{said}")).to_string();
        l.split("again").nth(1).map_or(0, |x| x.split(')').next().unwrap().split(',').count())
    };
    let ball = |name: &str| hits(&format!("<thing name=\"{name}\" id=\"a\" pos=\"0 2.5 0\" falls=\"0.2s\"/>"));
    assert!(ball("basketball") > ball("book") + 1, "{} {}", ball("basketball"), ball("book"));
    for name in ["beach-ball", "football", "basketball"] {
        let (_, said) = physics_of(&d, "n", &world_with(&format!("<thing name=\"{name}\" id=\"a\" pos=\"0 0 0\" lands=\"1s\"/>")).replace("duration=\"5s\"", "duration=\"9s\""));
        let at = place_after(&said, "#a");
        assert!(at[0].abs() < 0.05 && at[2].abs() < 0.05 && !said.contains("still moving"), "{name}: {said}");
    }
    let made = |of: &str| hits(&format!("<mesh id=\"a\" shape=\"sphere\" size=\"0.6\" pos=\"0 2.5 0\" made=\"{of}\" falls=\"0.2s\"/>"));
    assert!(made("rubber") > made("cloth") + 1);
    let f = d.join("s.html");
    std::fs::write(&f, world_with("<mesh id=\"a\" shape=\"box\" pos=\"0 0.5 0\" made=\"metal\" sound=\"auto\" lands=\"1s\"/>")).unwrap();
    let heard = run(&["hear", f.to_str().unwrap()]).1;
    assert!(heard.contains("  metal  "), "{heard}");
    std::fs::write(&f, world_with("<mesh id=\"a\" shape=\"box\" made=\"jelly\" lands=\"1s\"/>")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("made=\"jelly\""));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_standing_thing_tips_over_to_the_side_it_is_told() {
    let d = temp("tips");
    for (way, sign) in [("", 1.0), (" left", -1.0)] {
        let (_, said) = physics_of(&d, "t", &world_with(&format!("<mesh id=\"a\" shape=\"box\" size=\"0.4 1.8 0.4\" pos=\"0 0.9 0\" tips=\"1s{way}\"/>")));
        let at = place_after(&said, "#a");
        assert!(at[0] * sign > 0.6 && (at[1] - 0.2).abs() < 0.02 && said.contains("tips over at"), "{said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn letters_of_a_3d_word_land_one_by_one_and_furniture_is_solid() {
    let d = temp("letters3d");
    let (_, said) = physics_of(&d, "w", &world_with("<text id=\"w\" size=\"1\" depth=\"0.3\" split=\"letters\" lands=\"1s\" stagger=\"0.2s\">SO</text>"));
    for (i, c) in "SO".chars().enumerate() {
        assert!((number_after(&said, &format!("#w \"{c}\""), "lands at ") - (1.0 + 0.2 * i as f64)).abs() < 0.05, "{said}");
    }
    assert!(said.contains("Everything is still"), "{said}");
    let room = "<film width=\"480\" height=\"270\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><world light=\"soft\" style=\"position:absolute; inset:0px\"><set name=\"living-room\"/><thing name=\"basketball\" id=\"a\" pos=\"0 3 0\" falls=\"0.2s\" push=\"2 0 -2\"/></world></scene></film>";
    let (_, said) = physics_of(&d, "r", room);
    assert!(said.contains(" of the place"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_model_file_falls_and_a_story_drops_things() {
    let d = temp("modelfall");
    let mut bin: Vec<u8> = vec![];
    for c in 0..8 {
        for k in 0..3 {
            bin.extend((if c >> k & 1 == 0 { -0.5f32 } else { 0.5 }).to_le_bytes());
        }
    }
    for i in [0u16, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5] {
        bin.extend(i.to_le_bytes());
    }
    let mut json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"buffers":[{"byteLength":168}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":96},{"buffer":0,"byteOffset":96,"byteLength":72}],"accessors":[{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[-0.5,-0.5,-0.5],"max":[0.5,0.5,0.5]},{"bufferView":1,"componentType":5123,"count":36,"type":"SCALAR"}]}"#.to_string();
    while json.len() % 4 > 0 {
        json.push(' ');
    }
    let mut glb: Vec<u8> = b"glTF".to_vec();
    for v in [2u32, (28 + json.len() + bin.len()) as u32, json.len() as u32, 0x4e4f534a] {
        glb.extend(v.to_le_bytes());
    }
    glb.extend(json.bytes());
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(0x004e4942u32.to_le_bytes());
    glb.extend(&bin);
    std::fs::write(d.join("cube.glb"), glb).unwrap();
    let (_, said) = physics_of(&d, "g", &world_with("<model id=\"a\" src=\"cube.glb\" pos=\"0 0 0\" made=\"stone\" lands=\"1s\"/>"));
    assert!((number_after(&said, "#a", "lands at ") - 1.0).abs() < 0.05 && said.contains("Everything is still"), "{said}");
    let story = "<film width=\"480\" height=\"270\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><style>div { position: absolute; width: 60px; height: 60px; background: #c33 }</style><div id=\"one\" style=\"left: 100px; top: 210px\"></div><div id=\"two\" style=\"left: 100px; top: 150px\"></div><story>drop #one; drop #two on #one</story></scene></film>";
    let (_, said) = physics_of(&d, "s", story);
    assert!(said.contains("s on #one") && said.contains("Everything is still"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_starts_late_still_stops_at_a_wall() {
    let d = temp("latewall");
    let film = |t: &str| format!("<film width=\"600\" height=\"600\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><svg viewBox=\"0 0 600 600\" style=\"position:absolute; inset:0px\"><rect id=\"shelf\" x=\"100\" y=\"300\" width=\"400\" height=\"40\" solid/><rect id=\"b\" x=\"260\" y=\"100\" width=\"80\" height=\"80\" falls=\"{t}\"/></svg></scene></film>");
    for t in ["0s", "0.6s", "2s"] {
        let (_, said) = physics_of(&d, "w", &film(t));
        assert!(said.contains("s on #shelf") && (place_after(&said, "#b")[1] - 260.0).abs() < 2.0, "{t}: {said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[allow(dead_code)]
#[path = "../src/bodies.rs"]
mod bodies;
#[allow(dead_code)]
#[path = "../src/rules.rs"]
mod rules;
#[allow(dead_code)]
#[path = "../src/exact.rs"]
mod exact;

#[test]
fn falling_bouncing_sliding_and_rolling_match_the_answers_of_physics() {
    use bodies::{Body, Hull, Part, Plane, RATE, V, about, dot, len, mul, rot, run, sub};
    let g = 9.8f64;
    let floor = |n: V| [Plane { n, d: 0.0, only: None }];
    let flat = floor([0.0, 1.0, 0.0]);
    let ball = |r: f64, at: V| {
        let mut b = Body::new(vec![Part::Ball([0.0; 3], r)], false, 1.0);
        (b.at, b.rest) = (at, at);
        b
    };
    let block = |w: f64, h: f64, d: f64| {
        let pts: Vec<V> = (0..8).map(|_| [w, h, d].map(|v| v / 2.0)).enumerate().map(|(k, v)| [0, 1, 2].map(|i| if k >> i & 1 == 0 { -v[i] } else { v[i] })).collect();
        let mut b = Body::new(vec![Part::from(Hull::new(&pts).unwrap())], false, 1.0);
        b.bounce = 0.0;
        b
    };
    let near = |what: &str, got: f64, want: f64, part: f64| assert!((got - want).abs() <= want.abs() * part + 1e-3, "{what}: {got} and physics says {want}");
    for h in [1.0, 5.0, 20.0] {
        near("time of a free fall", run(vec![ball(0.5, [0.0, h + 0.5, 0.0])], &flat, g, 3.0, false).touches[0].t, (2.0 * h / g).sqrt(), 0.006);
    }
    for e in [0.3, 0.6, 0.9] {
        let mut b = ball(0.5, [0.0, 5.5, 0.0]);
        b.bounce = e;
        let r = run(vec![b], &flat, g, 5.0, false);
        let part = &r.paths[0][(r.touches[0].t * RATE) as usize + 1..(r.touches[1].t * RATE) as usize];
        near("height after a bounce", part.iter().map(|x| x.0[1] - 0.5).fold(0.0, f64::max), 5.0 * e * e, 0.03);
    }
    for grip in [0.2f64, 0.5] {
        let mut b = block(1.0, 0.4, 1.0);
        (b.at, b.rest, b.v, b.grip) = ([0.0, 0.2, 0.0], [0.0, 0.2, 0.0], [4.0, 0.0, 0.0], grip * grip / 0.55);
        near("way of a sliding box", run(vec![b], &flat, g, 4.0, false).paths[0].last().unwrap().0[0], 16.0 / (2.0 * grip * g), 0.01);
    }
    for (roll, r) in [(0.02, 0.3), (0.05, 0.3), (0.05, 1.0)] {
        let mut b = ball(r, [0.0, r, 0.0]);
        (b.v, b.w, b.roll, b.bounce) = ([2.0, 0.0, 0.0], [0.0, 0.0, -2.0 / r], roll, 0.0);
        near("way of a rolling ball", run(vec![b], &flat, g, 14.0, false).paths[0].last().unwrap().0[0], 4.0 / (2.0 * roll * g), 0.01);
    }
    for (angle, wide) in [(20.0f64, 1.0), (24.0, 1.0), (29.0, 1.0), (12.0, 0.5), (17.0, 0.5)] {
        let a = angle.to_radians();
        let n = [a.sin(), a.cos(), 0.0];
        let mut b = block(wide, 2.0, 1.0);
        (b.q, b.at, b.rest, b.grip) = (about([0.0, 0.0, 1.0], -a), mul(n, 1.001), mul(n, 1.001), 9.0);
        let q = run(vec![b], &floor(n), g, 4.0, false).paths[0].last().unwrap().1;
        assert_eq!(dot(rot(q, [0.0, 1.0, 0.0]), n) > 0.95, a.tan() < wide / 2.0, "a box {wide} wide and 2 high on a slope of {angle} degrees");
    }
    let a = 20f64.to_radians();
    let n = [a.sin(), a.cos(), 0.0];
    let mut b = block(1.0, 0.3, 1.0);
    (b.q, b.at, b.rest, b.grip) = (about([0.0, 0.0, 1.0], -a), mul(n, 0.15), mul(n, 0.15), 0.09 / 0.55);
    let r = run(vec![b], &floor(n), g, 1.0, false);
    near("way down a ramp", len(sub(r.paths[0].last().unwrap().0, r.paths[0][0].0)), 0.5 * g * (a.sin() - 0.3 * a.cos()), 0.02);
    for l in [1.0f64, 2.5] {
        let mut b = ball(0.05, [l * 0.1, 3.0 - l * 0.99f64.sqrt(), 0.0]);
        b.hang = Some([0.0, 3.0, 0.0]);
        let r = run(vec![b], &[], g, 12.0, false);
        let x: Vec<f64> = r.paths[0].iter().map(|s| s.0[0]).collect();
        let down: Vec<f64> = (1..x.len()).filter(|k| x[k - 1] > 0.0 && x[*k] <= 0.0).map(|k| (k as f64 - 1.0 + x[k - 1] / (x[k - 1] - x[k])) / RATE).collect();
        near("period of a pendulum", (down[down.len() - 1] - down[0]) / (down.len() - 1) as f64, std::f64::consts::TAU * (l / g).sqrt(), 0.01);
    }
    let row: Vec<Body> = (0..42).map(|i| {
        let mut b = block(0.15, 1.0, 0.5);
        (b.at, b.rest, b.grip, b.asleep) = ([i as f64 * 0.45, 0.5, 0.0], [i as f64 * 0.45, 0.5, 0.0], 0.3, i > 0);
        if i == 0 {
            (b.v, b.w) = ([0.75, 0.0, 0.0], [0.0, 0.0, -1.5]);
        }
        b
    }).collect();
    let r = run(row, &flat, g, 9.0, false);
    let hit = |i: usize| r.touches.iter().find(|t| t.a == i && t.b == i + 1).unwrap_or_else(|| panic!("domino {i} hits nothing")).t;
    let (one, two) = ((hit(22) - hit(12)) / 10.0, (hit(38) - hit(28)) / 10.0);
    assert!((one - two).abs() < one * 0.02, "a row of dominoes runs at an even speed once it is going: {one} {two}");
    let tower: Vec<Body> = (0..10).map(|i| {
        let mut b = block(1.0, 1.0, 1.0);
        (b.at, b.rest) = ([0.0, 0.5 + i as f64, 0.0], [0.0, 0.5 + i as f64, 0.0]);
        b
    }).collect();
    let r = run(tower, &flat, g, 5.0, false);
    assert!(r.paths.iter().all(|p| p.iter().all(|s| len(sub(s.0, p[0].0)) < 0.01)), "a tower of ten stands still");
    let mut b = ball(0.1, [0.0, 1.0, 0.0]);
    b.v = [200.0, 0.0, 0.0];
    let wall = Body::wall(vec![Part::from(Hull::new(&(0..8).map(|k| [if k & 1 == 0 { 5.0 } else { 5.05 }, if k & 2 == 0 { -1.0 } else { 3.0 }, if k & 4 == 0 { -2.0 } else { 2.0 }]).collect::<Vec<V>>()).unwrap())], 0.5, 0.0);
    assert!(run(vec![b, wall], &flat, g, 1.0, false).paths[0].iter().all(|s| s.0[0] < 5.0), "nothing flies through a thin wall");
}

#[test]
fn soft_things_squash_and_touch_at_the_same_second() {
    let d = temp("soft");
    let flat = |soft: &str| format!("<film width=\"600\" height=\"600\" fps=\"10\"><scene id=\"a\" duration=\"5s\"><svg viewBox=\"0 0 600 600\" style=\"position:absolute; inset:0px\"><circle id=\"a\" cx=\"300\" cy=\"100\" r=\"60\" fill=\"#c33\" made=\"rubber\" falls=\"0.2s\"{soft}/></svg></scene></film>");
    let deep = |body: &str| {
        let (_, said) = physics_of(&d, "s", body);
        let lands = said.split("lands at").nth(1).unwrap_or_else(|| panic!("{said}")).split(')').next().unwrap().to_string();
        (lands, said.split("squashes to ").nth(1).map_or(100.0, |x| x.split('%').next().unwrap().parse::<f64>().unwrap()))
    };
    let world = |soft: &str, high: f64, mass: f64| world_with(&format!("<mesh id=\"a\" shape=\"sphere\" size=\"1\" pos=\"0 {high} 0\" made=\"rubber\" mass=\"{mass}\" falls=\"0.2s\"{soft}/>"));
    for (plain, soft) in [(flat(""), flat(" soft")), (world("", 3.0, 1.0), world(" soft", 3.0, 1.0))] {
        let (a, b) = (deep(&plain), deep(&soft));
        assert!(a.0 == b.0 && a.1 == 100.0 && b.1 < 93.0, "{a:?} {b:?}");
    }
    let usual = deep(&world(" soft=\"0.4\"", 3.0, 1.0)).1;
    assert!(deep(&world(" soft=\"0.8\"", 3.0, 1.0)).1 < usual - 3.0, "softer squashes more");
    assert!(deep(&world(" soft=\"0.4\"", 6.0, 1.0)).1 < usual - 2.0, "faster squashes more");
    assert!(deep(&world(" soft=\"0.4\"", 3.0, 4.0)).1 < usual - 3.0, "heavier squashes more");
    let f = d.join("p.html");
    std::fs::write(&f, flat(" soft=\"0.8\"")).unwrap();
    let said = run(&["motion", f.to_str().unwrap()]).1;
    let at = said.split("squashes to ").nth(1).unwrap().split(" at ").nth(1).unwrap().split(' ').next().unwrap().to_string();
    let png = d.join("p.png");
    run(&["still", f.to_str().unwrap(), "--at", &at, "--big", "-o", png.to_str().unwrap()]);
    let img = image::open(&png).unwrap().to_rgba8();
    let red: Vec<(u32, u32)> = img.enumerate_pixels().filter(|p| p.2[0] > 150 && p.2[1] < 90).map(|p| (p.0, p.1)).collect();
    let span = |v: Vec<u32>| (v.iter().max().unwrap() - v.iter().min().unwrap() + 1) as f64;
    let (wide, high) = (span(red.iter().map(|p| p.0).collect()), span(red.iter().map(|p| p.1).collect()));
    assert!(wide > high * 1.2 && (wide * high - 14400.0).abs() < 14400.0 * 0.06, "it gets wider and keeps its area: {wide} {high}");
    assert!(red.iter().map(|p| p.1).max().unwrap() >= 596, "it stays on the ground");
    std::fs::write(&f, flat(" soft=\"7\"")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("soft=\"7\""));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_lies_on_a_soft_thing_moves_with_it() {
    let d = temp("ride");
    let film = |soft: &str| world_with(&format!("<mesh id=\"cushion\" shape=\"box\" size=\"3 0.8 1.8\" pos=\"0 0.4 0\" falls{soft} made=\"cloth\" mass=\"2\"/><mesh id=\"cup\" shape=\"box\" size=\"0.5 0.5 0.5\" pos=\"0.9 1.05 0\" falls/><mesh id=\"ball\" shape=\"sphere\" size=\"0.8\" pos=\"-0.7 3.6 0\" falls=\"0.3s\" mass=\"3\"/>"));
    let (_, hard) = physics_of(&d, "h", &film(""));
    let (_, soft) = physics_of(&d, "s", &film(" soft=\"0.8\""));
    let line = |t: &str, id: &str| t.lines().find(|l| l.trim_start().starts_with(id)).unwrap_or_else(|| panic!("no {id} in {t}")).to_string();
    assert!(line(&soft, "#cushion").contains("squashes to"), "{soft}");
    assert!(line(&soft, "#cup").contains("rides"), "{soft}");
    assert!(!hard.contains("rides"), "{hard}");
    let _ = std::fs::remove_dir_all(d);
}

fn draft_of(d: &std::path::Path, dim: &str, head: &str, seen: &str) -> (String, String, String) {
    let (b, f) = (d.join("brief.md"), d.join("f.html"));
    let _ = std::fs::remove_file(&f);
    std::fs::write(&b, format!("# One {dim} film\n\n## 1. Drift ({head})\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Go now\" / \"Drift\"\n- **Mood:** Fresh\n- **Colours:** Blue (#2b6fed), white (#ffffff), ink (#101828)\n- **What is seen and moves:** {seen}\n")).unwrap();
    let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{said}");
    (said, std::fs::read_to_string(&f).unwrap(), f.to_str().unwrap().to_string())
}

#[test]
fn start_says_when_the_main_thing_is_not_in_the_library() {
    let d = temp("standin");
    for (head, seen, id, form) in [("farm", "A red tractor drives over a field.", "tractor", "cylinder"), ("weaving", "A wooden loom stands in a room.", "loom", "box"), ("museum", "A brass astrolabe turns on a dark table.", "astrolabe", "box")] {
        let (said, film, f) = draft_of(&d, "3D", head, seen);
        assert!(said.contains(&format!("STAND-IN: the library has no {id}")) && film.contains(&format!("data-stand-in=\"{id}\"")) && film.contains(&format!("<note for=\"#{id}\">")), "{said}\n{film}");
        assert!(film.contains(&format!("shape=\"{form}\"")) && !film.contains("name=\"gift\"") && film.contains(&format!("on=\"{id}")), "{film}");
        let (code, text) = run(&["check", &f]);
        assert!(code == 0 && text.contains("warning stand-in") && text.contains(" 0 errors"), "{text}");
        let built = film.replace(&format!(" data-stand-in=\"{id}\""), "");
        std::fs::write(&f, &built).unwrap();
        assert!(run(&["check", &f]).1.contains("warning stand-in"), "the note alone must still remind");
        let (a, b) = (built.find("  <note for=").unwrap(), built.find("</note>").unwrap() + 7);
        std::fs::write(&f, format!("{}{}", &built[..a], &built[b..])).unwrap();
        assert!(!run(&["check", &f]).1.contains("warning stand-in"));
    }
    let (said, film, f) = draft_of(&d, "3D", "rides", "A yellow taxi rolls in and stops.");
    assert!(said.contains("nearest relative, the car") && film.contains("<thing name=\"car\" id=\"taxi\""), "{said}\n{film}");
    assert!(run(&["check", &f]).1.contains("warning stand-in"));
    let (said, film, f) = draft_of(&d, "flat", "farm", "A red tractor drives over a field.");
    assert!(said.contains("STAND-IN") && film.contains("<g id=\"tractor\" data-stand-in=\"tractor\""), "{said}\n{film}");
    assert!(run(&["check", &f]).1.contains("warning stand-in"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_casts_the_new_objects_and_reads_words_with_two_meanings() {
    let d = temp("newcast");
    for (head, seen, want, never) in [
        ("harbour ferry", "A small red and white ferry crosses the water.", "ferry", "gift"),
        ("print studio", "An iron hand press stands on a heavy table. It presses a sheet of paper.", "printing-press", "gift"),
        ("bird feeder", "A small wooden bird feeder hangs from a branch in a garden. A bird lands on it.", "bird-feeder", "gift"),
        ("rain wear", "A closed yellow umbrella stands in the rain. It opens.", "umbrella", "parasol"),
        ("beach club", "An umbrella stands on the beach.", "parasol", "umbrella"),
        ("coffee", "A small espresso machine stands on a counter. Coffee runs into two cups.", "espresso-machine", "gift"),
        ("jewellery", "A diamond ring turns slowly.", "diamond-ring", "gift"),
        ("toys", "A marble drops into a wooden marble run. The tower grows.", "marble-run", "tower"),
        ("living", "A green sofa stands in a living room.", "sofa", "armchair"),
        ("plumber", "A kitchen tap drips.", "tap", "table"),
    ] {
        let (said, film, f) = draft_of(&d, "3D", head, seen);
        assert!(film.contains(&format!("<thing name=\"{want}\"")) && !film.contains(&format!("<thing name=\"{never}\"")) && !said.contains("STAND-IN"), "{seen}: {said}\n{film}");
        assert!(run(&["check", &f]).1.contains(" 0 errors"), "{seen}");
    }
    let (_, film, _) = draft_of(&d, "3D", "app", "A phone stands on a desk. You can open it.");
    assert!(!film.contains("shape=\"cylinder\" size=\"0.9 1.7 0.9\""), "{film}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_newest_objects_move_their_joints() {
    let d = temp("newjoints");
    let f = d.join("f.html");
    let shot = |thing: &str| -> Vec<u8> {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\" fps=\"10\"><scene duration=\"1s\" style=\"padding:0px\"><world light=\"soft\" camera=\"1.4 2.6 6\" look=\"0 0.9 0\" style=\"position:absolute; inset:0px\"><thing name={thing}/></world></scene></film>")).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{thing}: {text}");
        image::open(&png).unwrap().to_rgb8().into_raw()
    };
    for (name, joint, from, to) in [
        ("printing-press", "press", "0", "1"), ("printing-press", "slide", "0", "1"), ("bird-feeder", "swing", "0", "12"), ("bird", "peck", "0", "1"), ("lighthouse", "light", "0", "1"), ("umbrella", "open", "0", "1"),
        ("marble-run", "roll", "0.1", "0.6"), ("pottery-wheel", "shape", "0", "1"), ("ice-lolly", "drop", "0.1", "0.6"), ("beanie", "bob", "0", "12"), ("barber-pole", "spin", "0", "40"), ("scissors", "open", "0", "40"),
        ("calendar", "flip", "0", "1"), ("price-tag", "swing", "0", "15"), ("wrench", "spin", "0", "30"), ("menu-board", "open", "0", "1"), ("brick-oven", "fire", "0", "1"), ("tooth", "sparkle", "0", "1"),
        ("tap", "flow", "0", "1"), ("paint-tin", "handle", "0", "1"), ("tyre", "spin", "0", "30"), ("diamond-ring", "sparkle", "0", "1"), ("sewing-machine", "stitch", "0", "0.5"), ("food-truck", "open", "0", "1"),
    ] {
        assert!(shot(&format!("\"{name}\" {joint}=\"{from}\"")) != shot(&format!("\"{name}\" {joint}=\"{to}\"")), "{name}: {joint} changes nothing");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_voice_that_is_not_there_is_named_with_the_ones_that_are() {
    let d = temp("barred");
    let f = d.join("f.html");
    for (head, voice, want) in [
        ("lang=\"pt\"", "<voice speaker=\"cosette\">Bom dia</voice>", "pt-woman (pt)"),
        ("lang=\"ur\"", "<voice>Salam</voice>", "no built-in voice for lang=\"ur\""),
        ("", "<voice speaker=\"nobody\">Hello there</voice>", "there is no voice called \"nobody\""),
    ] {
        std::fs::write(&f, spoken_film(head, voice, "1s")).unwrap();
        let (code, text) = at_home(&["check", f.to_str().unwrap()], &d.join("store"), None);
        assert!(code == 1 && text.contains(want), "{want} missing in\n{text}");
    }
    let (_, text) = at_home(&["voices"], &d.join("store"), None);
    for c in ["en-woman", "gb-man", "fr-woman", "de-man", "es-woman", "it-man", "pt-woman", "nl-man", "af_heart", "CC BY 4.0", "nobody's voice"] {
        assert!(text.contains(c), "{c} missing in\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_price_is_said_in_words_and_shown_in_digits() {
    let store = std::env::var_os("PF_STORE").map(std::path::PathBuf::from).unwrap_or_default();
    if !store.join("voice/voices/tried").exists() || !store.join("voice/hearing/tried").exists() {
        eprintln!("skipped: run postyframes fetch voice de with PF_STORE set to try it");
        return;
    }
    let d = temp("price");
    let f = d.join("f.html");
    std::fs::write(&f, spoken_film("lang=\"de\"", "<voice>Nur 49,90 € im Monat, ab 9:30 Uhr.</voice>", "49,90")).unwrap();
    let (code, text) = at_home(&["check", f.to_str().unwrap()], &store, None);
    assert!(code < 2 && !text.contains("voice-words") && !text.contains("does not say"), "{text}");
    let words = std::fs::read_dir(d.join(".postyframes/voice")).unwrap().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "json")).unwrap();
    assert!(std::fs::read_to_string(words).unwrap().contains("neunundvierzig"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_with_a_voice_that_left_goes_on_with_a_named_one() {
    let d = temp("voicegone");
    let f = d.join("f.html");
    for (old, lang, new) in [("lola", "es", "es-woman"), ("lola", "pt", "pt-woman"), ("giovanni", "it", "it-man"), ("daan", "nl", "nl-man"), ("bill_boerst", "de", "de-man"), ("estelle", "fr", "fr-woman")] {
        std::fs::write(&f, spoken_film(&format!("lang=\"{lang}\""), &format!("<voice speaker=\"{old}\">Radio</voice>"), "1s")).unwrap();
        let (_, text) = at_home(&["check", f.to_str().unwrap()], &d.join("store"), None);
        assert!(text.contains("voice-gone") && text.contains(&format!("speaker=\"{new}\"")) && !text.contains("there is no voice called"), "{old} {text}");
    }
    let (_, text) = at_home(&["voices"], &d.join("store"), None);
    assert!(["lola", "giovanni", "daan", "bill_boerst", "estelle"].iter().all(|n| !text.contains(n)), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn objects_to_fetch_are_found_by_words_with_size_and_command() {
    let d = temp("objects-list");
    let store = d.join("store");
    let (code, text) = at_home(&["things", "3d", "forklift"], &store, None);
    assert!(code == 0 && text.contains("forklift-blue-c01") && text.contains("by NVIDIA") && text.contains("Real size") && text.contains("postyframes fetch object "), "{text}");
    let both = at_home(&["things", "3d", "laptop"], &store, None).1;
    assert!(both.contains("Built in") && both.contains("low-poly") && both.contains("Size guessed"), "{both}");
    let (code, none) = at_home(&["things", "3d", "zzqqx"], &store, None);
    assert!(code != 0 && none.contains("built in or to fetch"), "{none}");
    assert!(at_home(&["things", "3d"], &store, None).1.contains("more objects can be fetched"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_object_that_is_not_here_yet_says_the_command_that_brings_it() {
    let d = temp("objects-missing");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="600" height="600" fps="30"><scene duration="1s"><world style="position: absolute; inset: 0px"><thing name="croissant-a01" id="o"/><shot on="o"/></world></scene></film>"##).unwrap();
    let (code, text) = at_home(&["check", f.to_str().unwrap()], &d.join("store"), None);
    assert!(code != 0 && text.contains("postyframes fetch object croissant-a01"), "{text}");
    let (code, text) = at_home(&["fetch", "object", "croissant-a01"], &d.join("store"), None);
    assert!(code != 0 && text.contains("could not be fetched") && text.contains("PF_STORE"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_with_a_fetched_object_prints_and_writes_its_credit() {
    let d = temp("objects-credit");
    std::fs::create_dir_all(d.join("assets")).unwrap();
    std::fs::write(d.join("assets/croissant-a01.glb"), boxed()).unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="30"><scene duration="0.5s"><world style="position: absolute; inset: 0px"><thing name="croissant-a01" id="o"/><shot on="o"/></world></scene></film>"##).unwrap();
    let out = d.join("v.mp4");
    let text = at_home(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()], &d.join("store"), None).1;
    let beside = std::fs::read_to_string(d.join("v.credits.txt")).unwrap_or_default();
    for t in [&text, &beside] {
        assert!(t.contains("food_prepared_croissant_a01") && t.contains("NVIDIA") && t.contains("CC BY 4.0") && t.contains("changed"), "{text}\n{beside}");
    }
    let _ = std::fs::remove_dir_all(d);
}

fn boxed() -> Vec<u8> {
    let points: [[f32; 3]; 4] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut bin: Vec<u8> = points.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    bin.extend([0u16, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3].iter().flat_map(|v| v.to_le_bytes()));
    let mut json = format!(r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":24}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}},{{"bufferView":1,"componentType":5123,"count":12,"type":"SCALAR"}}]}}"#, bin.len()).into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend((28 + json.len() as u32 + bin.len() as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

#[test]
fn a_fetched_object_travels_with_a_pack() {
    let d = temp("objects-pack");
    let (full, empty) = (d.join("store"), d.join("empty"));
    std::fs::create_dir_all(full.join("objects")).unwrap();
    std::fs::write(full.join("objects/croissant-a01.glb"), boxed()).unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10"><scene duration="1s"><world style="position: absolute; inset: 0px"><thing name="croissant-a01" id="o" falls/><shot on="o"/></world></scene></film>"##).unwrap();
    let (pack, part, out) = (d.join("f.pack"), d.join("a.part"), d.join("o.mp4"));
    let s = |p: &PathBuf| p.to_str().unwrap().to_string();
    let (code, text) = at_home(&["pack", &s(&f), "-o", &s(&pack)], &full, None);
    assert_eq!(code, 0, "{text}");
    let (code, text) = at_home(&["part", &s(&pack), "--part", "1/1", "-o", &s(&part)], &empty, None);
    assert_eq!(code, 0, "{text}");
    let (code, text) = at_home(&["join", &s(&pack), &s(&part), "-o", &s(&out)], &empty, None);
    assert!(code == 0 && out.is_file(), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn reading_time_knows_scripts_without_spaces() {
    let d = temp("faults-read");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    for said in ["你的剪辑代理可以把一句话变成影片", "今日の仕事を簡単に始めて時間を大切に使いましょう", "ประโยคเดียวกลายเป็นภาพยนตร์ที่สวยงามได้ในทันที"] {
        std::fs::write(&f, format!(r##"<film width="1280" height="720" fps="30"><style>film {{ background: #ffffff; color: #101010 }}</style><scene id="a" duration="0.8s"><h1 id="w" style="font-size: 60px">{said}</h1></scene></film>"##)).unwrap();
        let (_, text) = run(&["check", file]);
        assert!(text.contains("too-fast") && text.contains(" letters but is readable for only 0.8 s"), "{said}: {text}");
        let (_, text) = run(&["read", file]);
        assert!(text.contains("s to be read"), "{said}: {text}");
    }
    std::fs::write(&f, r##"<film width="1280" height="720" fps="30"><style>film { background: #ffffff; color: #101010 }</style><scene id="a" duration="0.8s"><h1 id="w" style="font-size: 60px">你好</h1></scene></film>"##).unwrap();
    assert!(!run(&["check", file]).1.contains("too-fast"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_without_spaces_are_split_and_marked() {
    let d = temp("faults-split");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    let small = |t: &str| {
        let out = d.join("s.png");
        assert_eq!(run(&["still", file, "--at", t, "-o", out.to_str().unwrap()]).0, 0);
        let p = image::open(&out).unwrap().to_rgb8();
        p.pixels().filter(|p| p[0] < 120).count()
    };
    for said in ["你的剪辑代理可以把一句话变成影片", "今日の仕事を簡単に始めましょう", "ประโยคเดียวกลายเป็นภาพยนตร์"] {
        std::fs::write(&f, format!(r##"<film width="1280" height="720" fps="30"><style>film {{ background: #ffffff; color: #101010 }}</style><scene id="a" duration="4s"><h1 split="words" stagger="0.4s" style="font-size: 70px; animation: rise 0.1s both">{said}</h1></scene></film>"##)).unwrap();
        let (one, some, all) = (small("0.25"), small("0.9"), small("3.9"));
        assert!(one > 0 && one * 2 < all && some > one && some < all, "{said}: {one} {some} {all}");
    }
    std::fs::write(&f, r##"<film width="1280" height="720" fps="30"><style>film { background: #ffffff; color: #101010 }</style><scene id="a" duration="3s"><h1 id="w" style="font-size: 70px">这个工作室作品多，工作很好</h1><mark on="'工作'" look="box" at="0s" time="0.1s"/></scene></film>"##).unwrap();
    let (_, text) = run(&["facts", file, "--at", "1"]);
    let row = text.lines().find(|l| l.contains("mark ")).unwrap_or_default().to_string();
    let number = |from: &str, after: &str| -> f64 { from.split(after).nth(1).map(|r| r.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).and_then(|v| v.parse().ok()).unwrap_or(0.0) };
    let line = text.lines().find(|l| l.contains("#w ")).unwrap_or_default();
    let (start, wide) = (number(line, "  x "), number(line.split("  y ").nth(1).unwrap_or_default(), "  "));
    assert!(wide > 0.0 && number(&row, "target x ") > start + wide / 2.0, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_skin_moves_on_its_object() {
    let d = temp("faults-skin");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    let film = |skin: &str| format!(r##"<film width="320" height="180" fps="30"><scene id="a" duration="2s"><world light="studio" fov="34" style="position: absolute; inset: 0px"><mesh id="b" shape="box" size="2 2 2" pos="0 1 0"><skin width="256" height="256"><div style="position: absolute; inset: 0px; background: #14213d"></div><div style="position: absolute; left: 0px; top: 0px; width: 256px; height: 256px; background: #e4572e; {skin}"></div></skin></mesh><shot on="b" fill="0.8" still/></world></scene></film>"##);
    let red = |t: &str| {
        let out = d.join("s.png");
        let (code, text) = run(&["still", file, "--at", t, "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&out).unwrap().to_rgb8().pixels().filter(|p| p[0] > 110 && p[2] < 90).count()
    };
    std::fs::write(&f, film("animation: wipe 1.5s linear both")).unwrap();
    let (a, b, c) = (red("0.1"), red("0.8"), red("1.9"));
    assert!(a * 3 < c && b > a && b < c && c > 1000, "{a} {b} {c}");
    let (_, text) = run(&["motion", file]);
    assert!(text.contains("#b  the picture on its skin moves"), "{text}");
    std::fs::write(&f, film("")).unwrap();
    assert!(!run(&["motion", file]).1.contains("skin moves"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn motion_sees_a_moving_clip_and_repeated_parts() {
    let d = temp("faults-blind");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    let film = |wide: &str| format!(r##"<film width="1280" height="720" fps="30"><scene id="a" duration="4s"><svg viewBox="0 0 1280 720" style="position: absolute; inset: 0px; width: 1280px; height: 720px"><defs><clipPath id="c"><rect x="0" y="0" width="{wide}" height="720"/></clipPath></defs><rect width="1280" height="720" fill="#8fd0e8"/><g clip-path="url(#c)"><rect width="1280" height="720" fill="#14213d"/></g></svg></scene></film>"##);
    std::fs::write(&f, film("{300*t}")).unwrap();
    let (_, text) = run(&["motion", file]);
    assert!(!text.contains("Nothing moves") && text.contains("clip or mask) moves"), "{text}");
    std::fs::write(&f, film("300")).unwrap();
    assert!(run(&["motion", file]).1.contains("Nothing moves: 0.0–4.0 s"));
    let parts: String = (0..12).map(|i| format!(r##"<mesh shape="box" size="0.3 0.3 0.3" color="#e4572e" pos="{} {{0.4 + 0.3*sin(t*3 + {i})}} 0"/>"##, i as f64 * 0.5 - 2.75)).collect();
    std::fs::write(&f, format!(r##"<film width="640" height="360" fps="30"><scene id="a" duration="3s"><world light="studio"><mesh shape="plane" size="20 1 20"/><group id="row">{parts}</group><shot still/></world></scene></film>"##)).unwrap();
    let (_, text) = run(&["motion", file]);
    assert!(!text.contains("Nothing moves"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn no_command_writes_over_a_file_of_the_film() {
    let d = temp("faults-over");
    let (f, p, clip) = (d.join("f.html"), d.join("cup.png"), d.join("clip.wav"));
    image::RgbImage::from_pixel(40, 40, image::Rgb([200, 30, 30])).save(&p).unwrap();
    let film = r##"<film width="320" height="320" fps="30"><style>film { background: #ffffff; color: #101010 }</style><scene id="a" duration="1s"><img src="cup.png" style="width: 200px; height: 200px"><h1 style="font-size: 40px">Cup</h1></scene></film>"##;
    std::fs::write(&f, film).unwrap();
    let before = std::fs::read(&p).unwrap();
    let (file, cup) = (f.to_str().unwrap(), p.to_str().unwrap());
    for args in [vec!["still", file, "-o", cup], vec!["still", file, "--on", "h1", "-o", cup], vec!["sheet", file, "-o", cup], vec!["sheet", file, "--around", "0.5", "-o", cup], vec!["look", file, "-o", cup], vec!["still", file, "-o", file], vec!["sheet", file, "-o", file], vec!["sheet", file, "--around", "0.5", "-o", file], vec!["look", file, "-o", file], vec!["where", cup, "-o", cup]] {
        let (code, text) = run(&args);
        assert!(code != 0 && text.contains("is a file this film uses"), "{args:?}: {text}");
        assert_eq!(std::fs::read(&p).unwrap(), before, "{args:?}");
        assert_eq!(std::fs::read_to_string(&f).unwrap(), film, "{args:?}");
    }
    let one = d.join("1.png");
    std::fs::rename(&p, &one).unwrap();
    std::fs::write(&f, film.replace("cup.png", "1.png").replace("<h1", r##"<svg id="mug" viewBox="0 0 100 100" width="200" height="200"><g id="mug-body"><rect width="90" height="90" fill="#204060"/><circle cx="50" cy="50" r="30" fill="#d04020"/></g></svg><h1"##)).unwrap();
    run(&["retell", file, "-o", d.to_str().unwrap()]);
    assert_eq!(std::fs::read(&one).unwrap(), before);
    let own = d.join("film.html");
    std::fs::rename(&f, &own).unwrap();
    let text = std::fs::read_to_string(&own).unwrap();
    assert!(run(&["embed", own.to_str().unwrap(), "--live", "-o", d.to_str().unwrap()]).1.contains("is a file this film uses"));
    assert_eq!(std::fs::read_to_string(&own).unwrap(), text);
    std::fs::write(&clip, [0u8; 60]).unwrap();
    run(&["hear", clip.to_str().unwrap(), "-o", clip.to_str().unwrap()]);
    assert!(clip.is_file());
    assert_eq!(run(&["still", own.to_str().unwrap(), "-o", d.join("new.png").to_str().unwrap()]).0, 0);
    assert_eq!(run(&["still", own.to_str().unwrap(), "-o", d.join("new.png").to_str().unwrap()]).0, 0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn hr_button_and_dl_have_their_shapes_and_follow_css() {
    let d = temp("hr-button-dl");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film { background: #fff; color: #123 } #wide { width: 600px; padding: 0px; height: 90px } #thick { height: 20px; width: 50% }</style><scene duration=\"2s\" style=\"padding: 90px; gap: 20px; font-size: 40px\"><h1>Two parts</h1><hr id=\"line\"><button id=\"buy\">Buy now</button><div id=\"in\"><button id=\"deep\">Buy now</button></div><button id=\"long\">Buy now and pay later</button><button id=\"wide\">Buy</button><hr id=\"thick\"><dl><dt id=\"term\">Coffee</dt><dd id=\"price\">Coffee</dd></dl></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("not a known element") && !text.contains("error   element") && !text.contains("error   style"), "{code} {text}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{facts}");
    let row = |id: &str| -> Vec<f64> {
        let l = facts.lines().find(|l| l.trim_start().starts_with(id)).unwrap_or_else(|| panic!("{id} missing in\n{facts}"));
        let p: Vec<&str> = l.trim().split("  ").collect();
        let at = |s: &str| p.iter().find_map(|x| x.strip_prefix(s)).unwrap().trim().parse().unwrap();
        let (w, h) = p.iter().find(|x| x.contains('×')).unwrap().split_once('×').unwrap();
        vec![at("x "), at("y "), w.parse().unwrap(), h.parse().unwrap()]
    };
    let (line, buy, deep, long, wide, thick) = (row("#line"), row("#buy"), row("#deep"), row("#long"), row("#wide"), row("#thick"));
    assert_eq!((line[0], line[2]), (90.0, 900.0), "{facts}");
    assert!((1.0..=4.0).contains(&line[3]), "{facts}");
    assert!(buy[2] > 200.0 && buy[2] < 300.0 && buy[3] > 70.0, "{facts}");
    assert_eq!((buy[0], buy[2], buy[3]), (deep[0], deep[2], deep[3]), "{facts}");
    assert!(long[2] > buy[2] + 100.0 && long[2] < 900.0, "{facts}");
    assert_eq!((wide[2], wide[3]), (600.0, 90.0), "{facts}");
    assert_eq!((thick[2], thick[3]), (450.0, 20.0), "{facts}");
    let (term, price) = (row("#term"), row("#price"));
    assert!(price[1] > term[1] + 30.0 && term[2] > price[2], "{facts}");
    std::fs::write(&f, "<film width=\"300\" height=\"300\" fps=\"30\"><style>film { background: #fff; color: #000 } hr { height: 20px; color: #ff0000 }</style><scene duration=\"1s\" style=\"padding: 0px; gap: 0px; justify-content: flex-start\"><hr id=\"red\"><div style=\"height: 900px\"></div></scene></film>").unwrap();
    let png = d.join("f.png");
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let seen = image::open(&png).unwrap().to_rgb8();
    assert_eq!((seen.get_pixel(150, 10).0, seen.get_pixel(150, 25).0), ([255, 0, 0], [255, 255, 255]));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_bounce_that_gains_height_is_named() {
    let d = temp("faults-bounce");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    let page = |inner: &str| format!(r##"<film width="1280" height="720" fps="30"><scene id="a" duration="3s"><svg viewBox="0 0 1280 720" style="position: absolute; inset: 0px; width: 1280px; height: 720px"><rect y="640" width="1280" height="80" fill="#1f45c8"/>{inner}</svg></scene></film>"##);
    let ball = |a: f64, b: f64, c: f64| {
        let arc = |h: f64, from: f64, half: f64| format!("{h}*(1-((t-{})/{half})^2)", from + half);
        let (x, y) = (0.5 * (b / a).sqrt(), 0.5 * (c / a).sqrt());
        page(&format!(r##"<circle id="ball" cx="640" cy="{{580 - (t < 0.5 ? {a}*(1-(t/0.5)^2) : (t < {} ? {} : (t < {} ? {} : 0)))}}" r="60" fill="#e4572e"/>"##, 0.5 + 2.0 * x, arc(b, 0.5, x), 0.5 + 2.0 * (x + y), arc(c, 0.5 + 2.0 * x, y)))
    };
    let keys = |b: f64, c: f64| {
        let high = |k: f64| if k < 30.0 { 500.0 * (1.0 - (k / 30.0).powi(2)) } else if k < 70.0 { b * (1.0 - ((k - 50.0) / 20.0).powi(2)) } else { c * (1.0 - ((k - 85.0) / 15.0).powi(2)) };
        let steps: String = (0..=50).map(|k| format!("{}% {{ transform: translateY({:.1}px) }} ", k * 2, -high(k as f64 * 2.0))).collect();
        page(r##"<circle id="ball" cx="640" cy="580" r="60" fill="#e4572e" style="animation: hop 2s linear both"/>"##).replacen("<scene", &format!("<style>@keyframes hop {{ {steps} }}</style><scene"), 1)
    };
    let pairs = [
        (ball(500.0, 250.0, 120.0), ball(500.0, 250.0, 480.0)),
        (ball(500.0, 300.0, 180.0), ball(500.0, 300.0, 340.0)),
        (ball(300.0, 200.0, 130.0), ball(300.0, 420.0, 130.0)),
        (ball(200.0, 100.0, 50.0), ball(200.0, 100.0, 130.0)),
        (ball(400.0, 380.0, 360.0), ball(400.0, 380.0, 420.0)),
        (ball(480.0, 120.0, 40.0), ball(480.0, 120.0, 240.0)),
        (ball(250.0, 150.0, 90.0), ball(250.0, 300.0, 350.0)),
        (keys(250.0, 120.0), keys(250.0, 450.0)),
        (keys(300.0, 100.0), keys(300.0, 380.0)),
        (keys(120.0, 50.0), keys(120.0, 200.0)),
    ];
    for (i, (right, wrong)) in pairs.iter().enumerate() {
        std::fs::write(&f, right).unwrap();
        let (_, text) = run(&["check", file]);
        assert!(!text.contains("warning bounce"), "{i}: {text}");
        std::fs::write(&f, wrong).unwrap();
        let (_, text) = run(&["check", file]);
        assert!(text.contains("warning bounce") && text.contains("nothing pushes it") && text.contains("at most"), "{i}: {text}");
    }
    std::fs::write(&f, &pairs[0].1).unwrap();
    let (_, text) = run(&["motion", file]);
    assert!(text.contains("touches at 0.50 s") && text.contains("up 250 px") && text.contains("HIGHER") && text.contains("at most 250 px"), "{text}");
    std::fs::write(&f, page(r##"<circle id="ball" cx="640" cy="{400 + 120*sin(t*5)}" r="60" fill="#e4572e"/>"##)).unwrap();
    let (_, text) = run(&["motion", file]);
    assert!(text.contains("up and down softly") && !text.contains("HIGHER"), "{text}");
    for away in ["{t < 1 ? 300 + 152*t : 278}", "{t < 0.5 ? 580 - 90*(1-(t/0.5)^2) : 580 - 470*(1 - cos((min(t, 2)-0.5)*2))/2}"] {
        std::fs::write(&f, page(&format!(r##"<circle id="ball" cx="640" cy="{away}" r="60" fill="#e4572e"/>"##))).unwrap();
        let (_, text) = run(&["check", file]);
        assert!(!text.contains("jumps back"), "{away}: {text}");
    }
    std::fs::write(&f, page(r##"<circle id="ball" cx="640" cy="0" r="60" fill="#e4572e" lands="0.8s" bounce="0.7"/>"##.replace(r#"cy="0""#, r#"cy="580""#).as_str())).unwrap();
    assert!(!run(&["check", file]).1.contains("jumps back"));
    let world = |c: f64| format!(r##"<film width="640" height="360" fps="30"><scene id="a" duration="3s"><world light="studio"><mesh shape="plane" size="20 1 20"/><mesh id="ball" shape="sphere" size="1" pos="0 {{0.5 + (t < 0.5 ? 3*(1-(t/0.5)^2) : (t < 1.2 ? 1.5*(1-((t-0.85)/0.35)^2) : (t < 2 ? {c}*(1-((t-1.6)/0.4)^2) : 0)))}} 0"/><shot still/></world></scene></film>"##);
    std::fs::write(&f, world(0.7)).unwrap();
    assert!(!run(&["check", file]).1.contains("jumps back"));
    std::fs::write(&f, world(2.5)).unwrap();
    assert!(run(&["check", file]).1.contains("#ball comes down 1.50 and jumps back 2.50"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_video_says_its_pixels_are_square() {
    let d = temp("faults-square");
    let (f, out) = (d.join("f.html"), d.join("f.mp4"));
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><scene id="a" duration="0.5s"><h1 style="font-size: 40px">Hi</h1></scene></film>"##).unwrap();
    assert_eq!(run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]).0, 0);
    let o = std::process::Command::new("ffprobe").args(["-v", "error", "-select_streams", "v", "-show_entries", "stream=sample_aspect_ratio", "-of", "csv=p=0"]).arg(&out).output().unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap().trim(), "1:1");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn read_tells_the_longest_gap_and_when_the_name_comes() {
    let d = temp("faults-gap");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="640" height="640" fps="30"><style>film { background: #ffffff; color: #101010 }</style><scene id="a" duration="6s"><h1 until="1.5s" style="font-size: 60px">Good coffee</h1><h1 at="4s" style="font-size: 60px">Halo</h1></scene></film>"##).unwrap();
    let (_, text) = run(&["read", f.to_str().unwrap()]);
    assert!(text.contains("longest time without words on screen: 2.6 s, from 1.5 to 4.1 s"), "{text}");
    assert!(text.contains("the closing words \"Halo\" first come at 4.1 s of 6.0 s"), "{text}");
    std::fs::write(d.join("halo.brand"), "name: Good\n").unwrap();
    let film = std::fs::read_to_string(&f).unwrap().replace("fps=\"30\"", "fps=\"30\" brand=\"halo.brand\"");
    std::fs::write(&f, film).unwrap();
    let (_, text) = run(&["read", f.to_str().unwrap()]);
    assert!(text.contains("the name \"Good\" first comes at 0.0 s"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_brace_where_two_belong_is_an_error() {
    let d = temp("faults-brace");
    let f = d.join("f.html");
    let file = f.to_str().unwrap();
    std::fs::write(d.join("prices.json"), r#"{"pro": 24, "month": "May"}"#).unwrap();
    let film = |inner: &str| std::fs::write(&f, format!(r##"<film width="640" height="640" fps="30"><source name="price" from="prices.json" at="pro" as="$0"/><style>film {{ background: #ffffff; color: #101010 }}</style><scene id="a" duration="2s">{inner}</scene></film>"##)).unwrap();
    for bad in ["<h1 id=\"t\">Pro costs {price} today</h1>", "<h1 id=\"t\">Pro</h1><mark on=\"#t\" look=\"label\" label=\"now {price}\"/>", "<h1>{{price}}</h1><p id=\"t\">only {price}</p>"] {
        film(bad);
        let (code, text) = run(&["check", file]);
        assert!(code != 0 && text.contains("{price} is shown as text") && text.contains("{{price}}") && !text.contains("is not used"), "{bad}: {text}");
    }
    film("<h1>Pro costs a lot</h1>");
    let (code, text) = run(&["check", file]);
    assert!(code == 0 && text.contains("<source name=\"price\"> is not used in this film"), "{text}");
    for good in ["<h1>Pro costs {{price}} today</h1>", "<h1>{{price}}</h1><pre id=\"x\">cost = {price}</pre>", "<h1>{{price}}</h1><p>`${price}` {other}</p>", "<h1>{{price}}</h1><svg viewBox=\"0 0 9 9\" width=\"90\" height=\"90\"><rect width=\"{t}\" height=\"9\"/></svg>"] {
        film(good);
        let (_, text) = run(&["check", file]);
        assert!(!text.contains("shown as text") && !text.contains("is not used"), "{good}: {text}");
    }
    film("<h1>Pro costs a lot</h1>");
    assert_eq!(run(&["render", file, "-o", d.join("f.mp4").to_str().unwrap()]).0, 0);
    std::fs::write(d.join("prices.json"), r#"{"pro": 29, "month": "May"}"#).unwrap();
    let (_, text) = run(&["stale", d.to_str().unwrap()]);
    assert!(text.contains("nothing on screen or in the voice changes: price is not used in this film"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_shape_smaller_than_a_pixel_is_whole_in_the_picture() {
    let d = temp("issue-28");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="1080" height="1920" fps="30"><scene id="a" duration="3s"><world light="soft" camera="0 2 8" look="0 0.5 0" fov="30" style="position: absolute; inset: 0px"><mesh shape="plane" size="30 1 30" color="#cccccc"/><mesh id="dot" shape="box" size="0.5" pos="0 0.5 0" scale="0.002" color="#c0392b"/></world></scene></film>"##).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("cut-3d"));
    let (_, text) = run(&["motion", f.to_str().unwrap()]);
    assert!(text.contains("#dot  0.0–3.0 s whole") && !text.contains("CUT by"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_surface_is_the_same_when_the_size_is_a_formula() {
    let d = temp("issue-25");
    let f = d.join("f.html");
    let shot = |size: &str, skin: &str| {
        std::fs::write(&f, format!(r##"<film width="640" height="320" fps="30" style="background: #fff"><scene duration="2s"><world light="studio" camera="0 1 4.5" look="0 1 0" style="position: absolute; inset: 0px"><mesh shape="box" size="{size}" pos="-0.7 1 0" color="#a0703c" surface="{skin}"/><mesh shape="cylinder" size="{size}" pos="0.7 1 0" color="#a0703c" surface="{skin}"/></world></scene></film>"##)).unwrap();
        let out = d.join("s.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "2", "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&out).unwrap().to_rgb8()
    };
    for skin in ["wood", "brick"] {
        let (a, b) = (shot("0.5 2 0.5", skin), shot("0.5 {2 + t*0} 0.5", skin));
        let far = a.pixels().zip(b.pixels()).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8)).count();
        assert!(far == 0, "{skin}: {far} pixels differ");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sparse_names_the_scene_that_is_empty() {
    let d = temp("issue-23");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="1080" height="1080" fps="30"><scene id="full" duration="3s" style="background: #101418; color: #fff"><div style="position: absolute; left: 90px; top: 90px; width: 900px; height: 900px; background: #3b6cff"></div><h1 style="position: absolute; left: 160px; top: 460px; font-size: 110px">A full frame</h1></scene><scene id="thin" duration="3s" style="background: #101418; color: #fff"><p style="position: absolute; left: 480px; top: 520px; font-size: 40px">small</p></scene></film>"##).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("sparse [thin 3.00s"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_script_fills_a_self_closed_element() {
    let d = temp("shut");
    let f = d.join("f.html");
    let film = |body: &str, code: &str| format!(r##"<film width="400" height="400" fps="30"><style>film {{ background: #ffffff }}</style><scene duration="1s">{body}<script>{code}</script></scene></film>"##);
    let bars = r##"const g = document.getElementById("chart"); for (let i = 0; i < 5; i++) { const r = document.createElementNS("http://www.w3.org/2000/svg", "rect"); r.setAttribute("x", i * 40); r.setAttribute("y", 20); r.setAttribute("width", 30); r.setAttribute("height", 100); r.setAttribute("fill", "#d04020"); g.appendChild(r); }"##;
    let inner = r##"document.getElementById("chart").innerHTML = '<svg viewBox="0 0 9 9" width="200" height="200"><g id="in"/><rect width="9" height="9" fill="#d04020"/></svg>';"##;
    let cases = [
        (r#"<svg viewBox="0 0 200 200" width="300" height="300"><g id="chart"SHUT<circle cx="190" cy="190" r="9"/></svg>"#, "g", bars),
        (r#"<svg id="chart" viewBox="0 0 200 200" width="300" height="300"SHUT<h1>Hi</h1>"#, "svg", bars),
        (r#"<div id="chart" style="width: 200px; height: 200px"SHUT<h1>Hi</h1>"#, "div", inner),
    ];
    for (body, tag, code) in cases {
        let see = |shut: &str| {
            std::fs::write(&f, film(&body.replace("SHUT", shut), code)).unwrap();
            let o = d.join("o.png");
            let (n, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
            assert_eq!(n, 0, "{tag}: {text}");
            image::open(&o).unwrap().to_rgb8()
        };
        let (short, long) = (see(" />"), see(&format!("></{tag}>")));
        assert!(short == long && short.pixels().filter(|p| p[0] > 180 && p[2] < 90).count() > 5000, "{tag}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_brief_of_another_subject_is_left_out() {
    let d = temp("other-brief");
    let (b, f, g) = (d.join("brief.md"), d.join("f.html"), d.join("g.html"));
    let brief = "# One film\n\n## 1. Orbit (coffee)\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Cold brew\" / \"Slow mornings\" / \"Orbit\"\n- **What is seen and moves:** A can turns.\n";
    std::fs::write(&b, brief).unwrap();
    let film = |words: &str| std::fs::write(&f, format!(r##"<film width="800" height="800" fps="30"><style>film {{ background: #ffffff; color: #101010 }} @keyframes orbit {{ to {{ opacity: 1 }} }}</style><scene duration="3s" camera="1.06"><h1>{words}</h1></scene></film>"##)).unwrap();
    film("Rent a bike");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && !text.contains(" brief [") && text.matches("was left out").count() == 1 && text.contains("\"Orbit\""), "{text}");
    assert!(!run(&["state", f.to_str().unwrap()]).1.contains("brief.md"));
    let (_, text) = run(&["check", f.to_str().unwrap(), "--json"]);
    assert!(text.contains("was left out"), "{text}");
    assert!(run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1.contains("\"Orbit\" is never on screen"));
    for words in ["Orbit", "Cold brew<br>Slow mornings"] {
        film(words);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains("the brief asks for a tall film") && !text.contains("was left out"), "{words}: {text}");
    }
    assert_eq!(run(&["start", b.to_str().unwrap(), "--film", "1", "-o", g.to_str().unwrap()]).0, 0);
    std::fs::write(&g, std::fs::read_to_string(&f).unwrap().replace("Cold brew<br>Slow mornings", "Rent a bike")).unwrap();
    let (code, text) = run(&["check", g.to_str().unwrap()]);
    assert!(code != 0 && text.contains("\"Orbit\" is never on screen") && !text.contains("was left out"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn joined_letters_stay_joined_when_split() {
    let d = temp("joined");
    let f = d.join("f.html");
    let see = |split: &str, at: &str| {
        std::fs::write(&f, format!(r##"<film width="900" height="400" fps="30" lang="ar" dir="rtl"><style>film {{ background: #ffffff; color: #101010 }}</style><scene duration="8s"><h1 {split} style="font-size: 120px; animation: rise 0.1s both">اطلب اليوم</h1></scene></film>"##)).unwrap();
        let o = d.join("o.png");
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
        image::open(&o).unwrap().to_rgb8()
    };
    let split = r#"split="letters" stagger="0.8s""#;
    let (whole, last) = (see("", "7.9"), see(split, "7.9"));
    let far = whole.pixels().zip(last.pixels()).filter(|(a, b)| a[0].abs_diff(b[0]) > 60).count();
    let ink = |i: &image::RgbImage| i.pixels().filter(|p| p[0] < 120).count();
    assert!(ink(&whole) > 1000 && far * 50 < ink(&whole), "{far} of {}", ink(&whole));
    let mut steps: Vec<usize> = (0..9).map(|k| ink(&see(split, &format!("{:.1}", 0.5 + 0.8 * k as f64)))).collect();
    steps.dedup();
    assert!(steps.len() == 5 && steps.is_sorted(), "{steps:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn captions_and_voice_words_in_scripts_without_spaces() {
    use serde_json::json;
    let faults = |text: &str| text.lines().filter(|l| l.starts_with("error") && !l.contains("no-sign")).count();
    let d = temp("close-voice");
    let f = d.join("f.html");
    std::fs::copy("tests/films/sound/voice.wav", d.join("talk.wav")).unwrap();
    let lines: [(&str, &str, &[&str]); 3] = [
        ("zh", "今天下单，明天送到您的家门口。", &["今", "天", "下", "单，", "明", "天", "送", "到", "您", "的", "家", "门", "口。"]),
        ("ja", "今日のうちに注文すると、明日の朝に届きます。", &["今日", "の", "うち", "に", "注", "文", "する", "と、", "明日", "の", "朝", "に", "届", "き", "ます。"]),
        ("th", "สั่งซื้อวันนี้และรับสินค้าพรุ่งนี้", &["สั่ง", "ซื้อ", "วัน", "นี้", "และ", "รับ", "สิน", "ค้า", "พรุ่ง", "นี้"]),
    ];
    for (lang, said, parts) in lines {
        assert_eq!(parts.concat(), said);
        let step = 3.0 / parts.len() as f64;
        let words: Vec<_> = parts.iter().enumerate().map(|(i, w)| json!([w, i as f64 * step, (i + 1) as f64 * step])).collect();
        std::fs::write(d.join("talk.json"), json!({"words": words, "length": 3.0}).to_string()).unwrap();
        let film = |body: &str| std::fs::write(&f, format!(r##"<film width="720" height="1280" fps="30" lang="{lang}"><style>film {{ background: #ffffff; color: #101010 }}</style><scene duration="4s">{body}</scene></film>"##)).unwrap();
        let voice = r#"<voice src="talk.wav" words="talk.json"/>"#;
        for (look, from) in [("box", voice), ("plain", ""), ("karaoke", voice), ("word", voice)] {
            film(&format!(r#"{from}<captions look="{look}" {}/>"#, if from.is_empty() { r#"words="talk.json""# } else { "" }));
            let (_, text) = run(&["check", f.to_str().unwrap()]);
            assert!(text.contains(" frames checked in ") && faults(&text) == 0, "{lang} {look}: {text}");
            let mut shown: Vec<String> = vec![];
            let beat = if look == "word" { 0.1 } else { 0.3 };
            for i in 0..(3.0 / beat) as usize {
                let (_, text) = run(&["facts", f.to_str().unwrap(), "--at", &format!("{:.2}", i as f64 * beat + 0.06), "--json"]);
                let page = text.split('"').map(|s| s.trim_end_matches('\\').to_string()).filter(|s| s.chars().count() > 0 && said.contains(s.as_str())).max_by_key(|s| s.chars().count()).unwrap_or_default();
                if !page.is_empty() && shown.last() != Some(&page) {
                    shown.push(page);
                }
            }
            assert_eq!(shown.concat(), said, "{lang} {look}: {shown:?}");
        }
        let ink = |at: &str| {
            let o = d.join("o.png");
            assert_eq!(run(&["still", f.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]).0, 0);
            image::open(&o).unwrap().to_rgb8().pixels().filter(|p| p[0] < 120).count()
        };
        film(&format!(r#"{voice}<h1 split="voice" style="font-size: 48px">{said}</h1>"#));
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(text.contains(" frames checked in ") && faults(&text) == 0, "{lang}: {text}");
        let (one, half, all) = (ink("0.15"), ink("1.5"), ink("3.9"));
        assert!(one > 0 && one * 3 < all && half * 10 > all * 3 && half * 10 < all * 7, "{lang}: {one} {half} {all}");
        film(&format!(r#"{voice}<h1 split="voice">{}</h1>"#, match lang { "zh" => "你好世界朋友", "ja" => "東京の夏は暑い", _ => "ขอบคุณมากครับ" }));
        assert!(run(&["check", f.to_str().unwrap()]).1.contains("does not say"), "{lang}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_moving_skin_is_drawn_the_same_in_every_way() {
    let d = temp("skin-ways");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10"><scene duration="2s" style="padding: 0px"><world light="soft" camera="0 1 4" look="0 0.8 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="20 1 20" color="#d9d2c4"/><mesh shape="box" size="2 1.4 0.2" pos="0 0.8 0" color="#ffffff"><skin width="256" height="180"><style>@keyframes across { from { transform: translateX(0px) } to { transform: translateX(200px) } }</style><div style="position: absolute; left: 0px; top: 40px; width: 56px; height: 100px; background: #e4002b; animation: across 2s linear both"></div></skin></mesh></world></scene></film>"##).unwrap();
    let picture = |way: &str, at: &str| {
        let png = d.join(format!("{way}-{at}.png"));
        let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{text}");
        image::open(&png).unwrap().to_rgba8().into_raw()
    };
    let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    for at in ["0.2", "1.6"] {
        let plain = picture("plain", at);
        assert!(far(&plain, &picture("processor", at)) <= 2, "at {at}");
        let shared = picture("shared", at);
        let many = shared.iter().zip(&plain).filter(|(a, b)| a.abs_diff(**b) > 8).count();
        assert!(many < plain.len() / 500, "at {at}: {many}");
    }
    assert!(far(&picture("chip", "0.2"), &picture("chip", "1.6")) > 60);
    let (code, text, _) = drawn_by("chip", &["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"]);
    assert!(code == 0 && (!METAL || text.contains("3D by the graphics chip")), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_3d_film_with_still_and_moving_things_is_the_same_on_one_core_and_on_many() {
    let d = temp("shared-3d");
    let mut img = image::RgbaImage::new(64, 64);
    img.enumerate_pixels_mut().for_each(|(x, y, p)| *p = image::Rgba([(x * 4) as u8, (y * 4) as u8, ((x ^ y) * 4) as u8, 255]));
    img.save(d.join("skin.png")).unwrap();
    let film = r##"<film width="480" height="270" fps="10"><scene duration="2s" style="padding:0px"><world light="soft" camera="{t*0.6} 2 7" look="0 0.8 0" style="position:absolute; inset:0px"><mesh shape="plane" size="20 1 20" color="#d8d0c4"/><mesh shape="box" size="1.4 1.4 1.4" pos="-1.8 0.7 0" texture="skin.png"/><mesh shape="sphere" size="1.2" pos="{t*0.5} 0.6 0.4" color="#c0562e"/><group pos="2 0 0" turn="0 {t*60} 0"><mesh shape="box" size="0.8 1.6 0.8" pos="0 0.8 0" color="#356a8a" opacity="0.6"/></group></world><h1 at="0.4s" style="animation: rise 0.5s both">Same</h1></scene></film>"##;
    let make = |name: &str, cores: &str| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("f.html"), film).unwrap();
        std::fs::copy(d.join("skin.png"), home.join("skin.png")).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", "processor").env("PF_CORES", cores).args(["render", home.join("f.html").to_str().unwrap(), "-o", home.join("f.mp4").to_str().unwrap()]).output().unwrap();
        assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        std::fs::read(home.join("f.mp4")).unwrap()
    };
    assert!(make("one", "1") == make("many", "8"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn bodies_that_change_in_the_film_look_alike_in_every_way() {
    let d = temp("changing");
    let floor = r##"<mesh shape="plane" size="30 1 30" color="#b9c2b0"/>"##;
    let pair = r##"<mesh id="ball" shape="sphere" size="1.4" pos="{-1.4 + 0.9*t} 1 0" color="#e4231f"/><group id="tower" pos="{0.2 + 0.4*t} 0 0"><mesh shape="box" size="0.7 2 0.7" pos="0 1 0" color="#1f5fe4"/></group>"##;
    let films = [
        ("morph", format!(r##"{floor}{pair}<morph on="ball" to="tower" at="0.6s" over="1s"/>"##)),
        ("coat", format!(r##"{floor}{pair}<coat on="ball" color="#e8a33c" metal="1" at="0.6s" over="1s" edge="#ffe9a0"/>"##)),
        ("cloth", format!(r##"{floor}<mesh id="ball" shape="sphere" size="1" pos="0 0.5 0" color="#e4231f"/><mesh id="sheet" shape="cloth" size="2 2" pos="0 1.6 0" color="#4d8cff"/>"##)),
        ("rope", format!(r##"{floor}<mesh id="beam" shape="box" size="6 0.2 0.3" pos="0 3 0"/><mesh id="cord" shape="rope" path="0 3 0, 1.4 2 0" color="#c08a4a"/><mesh id="chain" shape="chain" path="-1 3 0, -2 2 0" color="#8a8f98"/>"##)),
    ];
    for (name, body) in films {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="480" height="480" fps="10"><scene duration="2s" style="padding:0px"><world light="day" camera="0 1.6 6" look="0 1.2 0" style="position:absolute; inset:0px">{body}</world></scene></film>"##)).unwrap();
        for at in ["1.1", "1.8"] {
            let [processor, chip, shared] = ["processor", "chip", "shared"].map(|way| {
                let png = d.join(format!("{name}-{at}-{way}.png"));
                let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", at, "--big", "-o", png.to_str().unwrap()]);
                assert_eq!((code, said.as_str()), (0, ""), "{name}, {way}: {text}");
                image::open(&png).unwrap().to_rgb8().into_raw()
            });
            for (way, own) in [("chip", &chip), ("shared", &shared)] {
                let far: Vec<u8> = own.iter().zip(&processor).map(|(a, b)| a.abs_diff(*b)).collect();
                let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
                let many = far.iter().filter(|v| **v > 8).count();
                println!("{name} at {at}, {way}: mean {mean:.4}, largest {}, {:.3}% over 8", far.iter().max().unwrap(), many as f64 * 100.0 / far.len() as f64);
                assert!(mean < 0.3 && many < far.len() / 500, "{name} at {at}, {way}: mean {mean}, {many} values differ by more than 8");
            }
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn stars_air_night_glowing_covers_and_half_clear_things_look_alike_in_every_way() {
    let d = temp("space");
    let ball = r##"<mesh shape="sphere" size="1.6" pos="0 0.8 0" color="#4a6a8a" shine="0"/>"##;
    let space = r#"light="space" camera="0 1 5" look="0 0.8 0""#;
    let cover = |n: &str| (r##"background="#000000" light="soft" camera="0 3 5" look="0 0 0""##, format!(r##"<mesh shape="plane" size="30 30" color="#ff8080"/><mesh shape="plane" size="30 30" pos="0 0.02 0" color="#101828" glow light="off" opacity="{n}"/>"##));
    let films = [
        ("stars", (space, ball.to_string())),
        ("air", (space, format!(r##"{ball}<mesh shape="sphere" size="1.7" pos="0 0.8 0" color="#4d8cff" air="0.06"/>"##))),
        ("sun", (space, r##"<mesh shape="sphere" size="1" pos="0 0.8 0" color="#ffb040" glow/><mesh shape="sphere" size="1.01" pos="0 0.8 0" color="#ff8020" glow air="0.9"/>"##.to_string())),
        ("night", (space, format!(r##"{ball}<mesh shape="sphere" size="1.62" pos="0 0.8 0" color="#ffc060" glow night/>"##))),
        ("ring", (space, format!(r##"{ball}<mesh shape="disc" inner="0.6" size="3.4 1 3.4" pos="0 0.8 0" turn="14 0 8" color="#ffffff"><skin width="256" height="64"><div style="width:256px; height:64px; background: linear-gradient(90deg, rgba(230,200,150,0.1), rgba(230,200,150,0.9))"></div></skin></mesh>"##))),
        ("cover-0.5", cover("0.5")),
        ("cover-0.97", cover("0.97")),
        ("cover-0.995", cover("0.995")),
        ("cover-1", cover("1")),
        ("coffee", (r#"light="day" fov="14" camera="0 1.9 6" look="0 0.4 0""#, r##"<mesh shape="plane" size="30 1 30" color="#c9b79c"/><thing name="cup" pos="-0.4 0 0" scale="0.8"/><thing name="drinking-glass" pos="0.5 0 0" colors="#d6eef2 #4a2c1a"/>"##.to_string())),
        ("window", (r#"light="day" window sun="-1.6 1.2 0.9" camera="0 1.6 5" look="0 0.4 0""#, r##"<mesh shape="plane" size="30 1 30" color="#c9b79c" surface="wood"/><mesh shape="box" size="12 6 0.2" pos="0 2 -2.4" color="#f3eadb"/><thing name="cup"/>"##.to_string())),
        ("blinds", (r#"light="day" window="blinds" window-size="4 4" sun="-1.6 1.2 0.9" camera="0 1.6 5" look="0 0.4 0""#, r##"<mesh shape="plane" size="30 1 30" color="#c9b79c"/><thing name="cup"/>"##.to_string())),
        ("umbrella", (r#"light="day" camera="0 1.4 4" look="0 0.6 0""#, r##"<mesh shape="plane" size="30 1 30" color="#b9c2b0"/><thing name="umbrella" pos="0 0 0"/>"##.to_string())),
        ("lighthouse", (r#"light="night" camera="0 2.8 9" look="0 2.2 0""#, r##"<mesh shape="plane" size="30 1 30" color="#4a5a48"/><thing name="lighthouse" pos="0 0 0" light="1" sweep="40"/>"##.to_string())),
    ];
    for (name, (world, body)) in films {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="480" height="480" fps="10"><scene duration="2s" style="padding:0px"><world {world} style="position:absolute; inset:0px">{body}</world></scene></film>"##)).unwrap();
        let [processor, chip, shared] = ["processor", "chip", "shared"].map(|way| {
            let png = d.join(format!("{name}-{way}.png"));
            let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
            assert_eq!((code, said.as_str()), (0, ""), "{name}, {way}: {text}");
            image::open(&png).unwrap().to_rgb8().into_raw()
        });
        assert!(processor.iter().max() > processor.iter().min(), "{name} shows nothing");
        for (way, own) in [("chip", &chip), ("shared", &shared)] {
            let far: Vec<u8> = own.iter().zip(&processor).map(|(a, b)| a.abs_diff(*b)).collect();
            let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
            let many = far.iter().filter(|v| **v > 8).count();
            println!("{name}, {way}: mean {mean:.4}, largest {}, {:.3}% over 8", far.iter().max().unwrap(), many as f64 * 100.0 / far.len() as f64);
            assert!(mean < 0.3 && many < far.len() / 500, "{name}, {way}: mean {mean}, {many} values differ by more than 8");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn water_wet_ground_steam_and_a_soft_background_look_alike_in_every_form() {
    let d = temp("look");
    let draw = |name: &str, body: &str, way: &str| {
        let (f, png) = (d.join(format!("{name}.html")), d.join(format!("{name}-{way}.png")));
        std::fs::write(&f, format!(r##"<film width="480" height="360" fps="10"><scene duration="3s" style="padding:0px">{body}</scene></film>"##)).unwrap();
        let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "1.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{text}");
        image::open(&png).unwrap().to_rgba8()
    };
    let world = |more: &str, inner: &str| format!(r##"<world light="day" fov="34" {more} style="position:absolute; inset:0px">{inner}</world>"##);
    let post = r##"<mesh id="post" shape="cylinder" size="0.5 1.4 0.5" pos="0 0.7 0" color="#d02818"/>"##;
    let shot = r##"<shot on="post" move="orbit" by="10" height="18" fill="0.7" drift="0"/>"##;
    let floor = |more: &str| format!(r##"<mesh shape="plane" size="30 1 30" color="#8a8f96" {more}/>"##);
    let far = r##"<mesh shape="box" size="0.3 6 0.3" pos="-3 3 -9" color="#101010"/><mesh shape="box" size="0.3 6 0.3" pos="3 3 -9" color="#101010"/>"##;
    let films = [
        ("water", world("camera=\"0 1.6 6\" look=\"0 0.5 0\"", &(floor(r#"surface="water""#) + post))),
        ("wet", world("camera=\"0 1.6 6\" look=\"0 0.5 0\"", &(floor(r#"wet="0.9" surface="stone""#) + post))),
        ("dry", world("camera=\"0 1.6 6\" look=\"0 0.5 0\"", &(floor(r#"surface="stone""#) + post))),
        ("steam", world("camera=\"0 1.6 6\" look=\"0 0.9 0\"", &(floor("") + r##"<particles pos="0 0.2 0" rate="12" life="2.2" speed="0 0.7 0" spread="0.16" size="0.12" grow="3.4" color="#ffffff" opacity="0.34"/>"##))),
        ("sharp", world("focus=\"off\"", &(floor("") + post + far + shot))),
        ("soft", world("focus=\"soft\"", &(floor("") + post + far + shot))),
        ("pressed", world("camera=\"0 3 3\" look=\"0 0 0\"", &(floor("") + r##"<mesh shape="pressed" size="2 0.2 1.4" deep="0.12" color="#f4efe4" ink="#1b2240" d="M0 0 H100 V70 H0 Z M30 20 H70 V50 H30 Z"/>"##))),
    ];
    let mut seen = std::collections::HashMap::new();
    for (name, body) in &films {
        let [eight, one, chip, shared] = ["processor", "plain", "chip", "shared"].map(|w| draw(name, body, w));
        let far: Vec<u8> = eight.as_raw().iter().zip(one.as_raw()).map(|(a, b)| a.abs_diff(*b)).collect();
        assert!(*far.iter().max().unwrap() <= 2, "{name}");
        for (way, chip) in [("chip", chip), ("shared", shared)] {
            let far: Vec<u8> = eight.as_raw().iter().zip(chip.as_raw()).map(|(a, b)| a.abs_diff(*b)).collect();
            let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
            assert!(mean < 0.3 && far.iter().filter(|v| **v > 8).count() < far.len() / 500, "{name}, {way}: mean {mean}");
        }
        seen.insert(*name, eight);
    }
    let red = |name: &str| seen[name].enumerate_pixels().filter(|(_, _, p)| p[0] as i32 > p[1] as i32 + 30 && p[0] as i32 > p[2] as i32 + 30).count();
    let (dry, wet, water) = (red("dry"), red("wet"), red("water"));
    assert!(wet > dry * 5 / 4 && water > dry * 5 / 4, "dry {dry}, wet {wet}, water {water}");
    let edge = |name: &str, from: f32, to: f32| {
        let p = &seen[name];
        let (w, h) = p.dimensions();
        (0..h / 2).flat_map(|y| ((w as f32 * from) as u32..(w as f32 * to) as u32 - 1).map(move |x| (x, y))).map(|(x, y)| p.get_pixel(x, y)[1].abs_diff(p.get_pixel(x + 1, y)[1])).max().unwrap()
    };
    assert!(edge("soft", 0.0, 0.3) * 2 < edge("sharp", 0.0, 0.3), "{} {}", edge("soft", 0.0, 0.3), edge("sharp", 0.0, 0.3));
    assert!(seen["pressed"].pixels().filter(|p| p[2] as i32 > p[0] as i32 + 15 && p[2] < 110).count() > 2000);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn wheels_in_a_draft_roll_forwards_and_as_far_as_the_thing_moves() {
    let d = temp("wheels");
    let (street, side) = ("rolls along a street with houses. The camera follows.", "rolls in from the side and stops. The camera comes down for the close.");
    let all = [("bicycle", 0.52, street), ("scooter", 0.22, street), ("car", 0.38, street), ("van", 0.42, street), ("truck", 0.48, street), ("bus", 0.46, street), ("shopping-cart", 0.15, street), ("bicycle", 0.52, side), ("shopping-cart", 0.15, side)];
    std::thread::scope(|s| {
        for (n, (name, radius, does)) in all.into_iter().enumerate() {
            let (b, f) = (d.join(format!("{n}.md")), d.join(format!("{n}.html")));
            s.spawn(move || {
                std::fs::write(&b, format!("# One 3D film\n\n## 1. Wheelhouse (wheels)\n- **Shape:** Wide (1920x1080). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"Wheelhouse\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** A {} {does}\n", name.replace('-', " "))).unwrap();
                let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
                assert_eq!(code, 0, "{text}");
                let film = std::fs::read_to_string(&f).unwrap();
                let thing = film.lines().find(|l| l.contains(&format!("<thing name=\"{name}\""))).unwrap_or_else(|| panic!("{name}: {film}"));
                let get = |k: &str| thing.split(&format!(" {k}=\"")).nth(1).map(|v| v.split('"').next().unwrap().trim_matches(|c| c == '{' || c == '}').to_string());
                let scale: f64 = get("scale").map_or(1.0, |v| v.parse().unwrap());
                let (wheel, pos) = (get("wheel").unwrap(), get("pos").unwrap());
                let turn: f64 = wheel.split('*').next().unwrap().parse().unwrap_or_else(|_| panic!("{name}: {thing}"));
                let far = if pos.contains("+ ride") { 1.0 } else { -pos.split("*(1 - ").next().unwrap().rsplit(['{', ' ']).next().unwrap().parse::<f64>().unwrap_or_else(|_| panic!("{name}: {thing}")) };
                let rolled = turn.to_radians() * radius * scale;
                assert!((rolled - far).abs() < 0.02 * far.abs(), "{name}: moves {far}, its wheels roll {rolled}: {thing}");
            });
        }
    });
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_reads_short_words_of_a_brief_only_where_they_are_words() {
    let d = temp("shortwords");
    let start = |name: &str, rule: &str, mood: &str, length: &str, colour: &str| {
        std::fs::write(d.join("brief.md"), format!("# Brief\n{rule}\n\n## 1. Shape Words (24h gym, square lengths)\n- **Purpose:** In other words, be seen.\n- **Shape:** Square (1080x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Fresh cup\" / \"Every morning\" / \"Shape Words\"\n- **Mood:** {mood}\n- **Colours:** cream (#F5E6C4), brown (#3b2314), {colour}\n- **What is seen and moves:** A coffee cup slides in from the left so you can see steam rise from it.\n").replace("10 seconds", length)).unwrap();
        let made = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "brief.md", "-o", name]).current_dir(&d).output().unwrap();
        std::fs::read_to_string(d.join(name)).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&made.stderr)))
    };
    let a = start("a.html", "Flat shapes only. See https://example.com/3d/a#3d and 3d-print.stl.", "Functional", "At 30 fps, 10 seconds", "orange (#FF8A3D)");
    assert!(!a.contains("<world") && !a.contains("feel=") && a.contains("width=\"1080\" height=\"1080\"") && a.contains("Every morning") && a.contains("#ff8a3d"), "{a}");
    let long: f64 = a.match_indices("duration=\"").map(|(i, _)| a[i + 10..].split('s').next().unwrap().parse::<f64>().unwrap()).sum();
    assert!((long - 10.0).abs() < 1.5, "{long}");
    let b = start("b.html", "No 3D in this one.", "Fun, warm", "10 seconds", "page#abcdef and #facade2");
    assert!(!b.contains("<world") && b.contains("feel=\"calm\"") && !b.contains("abcdef"), "{b}");
    let c = start("c.html", "Each film is a real 3D scene.", "Bold", "10 seconds", "red (#D9412B)");
    assert!(c.contains("<world") && !c.contains("<skin"), "{c}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_camera_search_of_start_gives_the_same_film_with_any_number_of_cores() {
    let d = temp("startcores");
    std::fs::write(d.join("brief.md"), "# Brief\nEach film is a real 3D scene.\n\n## 1. Bean Bar (coffee)\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Fresh cup\" / \"Every morning\" / \"Bean Bar\"\n- **Mood:** Warm\n- **Colours:** cream (#F5E6C4), brown (#3b2314), red (#D9412B)\n- **What is seen and moves:** A coffee cup slides in from the left and steam rises from it. A lamp beside it switches on.\n").unwrap();
    let made: Vec<String> = ["1", "5"].iter().map(|n| {
        let out = format!("f{n}.html");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "brief.md", "-o", &out]).env("PF_CORES", n).current_dir(&d).output().unwrap();
        std::fs::read_to_string(d.join(&out)).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stderr)))
    }).collect();
    assert!(made[0] == made[1] && made[0].contains("<shot"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_sheet_after_a_render_shows_the_film_whether_it_was_drawn_or_kept() {
    let d = temp("sheet-kept");
    let film = |clear: &str, last: &str| format!("<film width=\"320\" height=\"320\" fps=\"20\"><style>film {{ {clear} }} @keyframes go {{ from {{ transform: translateX(0px) }} to {{ transform: translateX(80px) }} }}</style><scene duration=\"1s\"><div style=\"position:absolute; inset:0px; background:#e02020\"></div></scene><scene duration=\"1s\"><div style=\"position:absolute; inset:0px; background:#20a040\"></div></scene><scene duration=\"1s\"><div style=\"position:absolute; left:0px; top:0px; animation: go 1s linear both; width:160px; height:320px; background:{last}\"></div></scene></film>");
    let f = d.join("f.html");
    let sheet = |kind: &str| {
        let out = d.join(format!("o.{kind}"));
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        (text, image::open(d.join(".postyframes/o-sheet.png")).unwrap().to_rgb8())
    };
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 12);
    let right = |img: &image::RgbImage, last: [u8; 3], rest: [u8; 3]| {
        assert_eq!(img.dimensions(), (1240, 932));
        for i in 0..12u32 {
            let (x, y) = (8 + (i % 4) * 308, 8 + (i / 4) * 308);
            let left = (((i as f64 + 0.4) / 4.0 - 2.0) * 75.0) as u32;
            let all = match i {
                0..4 => vec![(150, [224, 32, 32])],
                4..8 => vec![(150, [32, 160, 64])],
                _ => vec![(left + 75, last), (286, rest)],
            };
            all.into_iter().for_each(|(dx, c)| assert!(near(img.get_pixel(x + dx, y + 150).0, c), "picture {i} at {dx}: {:?}, not {c:?}", img.get_pixel(x + dx, y + 150).0));
        }
    };
    std::fs::write(&f, film("background: #101010", "#2040e0")).unwrap();
    let (text, fresh) = sheet("mp4");
    assert!(text.contains("Made 3 of 3"), "{text}");
    let back = fresh.get_pixel(8 + 286, 8 + 2 * 308 + 150).0;
    right(&fresh, [32, 64, 224], back);
    let (text, kept) = sheet("mp4");
    assert!(text.contains("Made 0 of 3"), "{text}");
    right(&kept, [32, 64, 224], back);
    std::fs::write(&f, film("background: #101010", "#e0c020")).unwrap();
    let (text, mixed) = sheet("mp4");
    assert!(text.contains("Made 1 of 3"), "{text}");
    right(&mixed, [224, 192, 32], back);
    std::fs::write(&f, film("background: transparent", "#2040e0")).unwrap();
    for kind in ["webm", "mov"] {
        right(&sheet(kind).1, [32, 64, 224], [150, 150, 150]);
        let (text, kept) = sheet(kind);
        assert!(text.contains("Made 0 of 3"), "{text}");
        right(&kept, [32, 64, 224], [150, 150, 150]);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_sheet_of_a_3d_film_is_read_from_the_kept_seconds() {
    let d = temp("sheet-kept-3d");
    let f = d.join("f.html");
    for (kind, ground) in [("mp4", "#101010"), ("webm", "transparent")] {
        std::fs::write(&f, format!(r##"<film width="320" height="320" fps="20"><style>film {{ background: {ground} }}</style><scene duration="2s" style="padding: 0px"><world light="soft" camera="0 1 6" look="0 0.6 0" style="position: absolute; inset: 0px"><mesh shape="box" size="1.4 1.4 1.4" pos="{{t-1}} 0.7 0" turn="0 {{t*40}} 0" color="#c0562e"/></world></scene></film>"##)).unwrap();
        let sheet = |made: &str| {
            let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join(format!("o.{kind}")).to_str().unwrap()]);
            assert!(code == 0 && text.contains(made), "{text}");
            image::open(d.join(".postyframes/o-sheet.png")).unwrap().to_rgb8()
        };
        let (fresh, kept) = (sheet("Made 2 of 2"), sheet("Made 0 of 2"));
        assert_eq!(fresh.dimensions(), kept.dimensions());
        let far = fresh.iter().zip(kept.iter()).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / fresh.len() as f64;
        assert!(far < 2.0, "{kind}: {far}");
        let tile = |i: u32| image::imageops::crop_imm(&fresh, 8 + (i % 4) * 308, 8 + (i / 4) * 308, 300, 300).to_image();
        let moved = tile(0).iter().zip(tile(11).iter()).filter(|(a, b)| a.abs_diff(**b) > 40).count();
        assert!(moved > 2000, "{kind}: {moved}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_landing_after_the_end_of_its_scene_is_told() {
    let d = temp("latelanding");
    let film = |at: &str| format!("<scene duration=\"4s\"><world light=\"soft\" background=\"#ffffff\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"20 1 20\"/><mesh id=\"box\" shape=\"box\" size=\"1\" pos=\"0 0.5 0\" lands=\"{at}\"/><mesh id=\"near\" shape=\"box\" size=\"1\" pos=\"2 0.5 0\"/><shot on=\"near\"/></world></scene>");
    for at in ["9s", "60s"] {
        let (_, check, _) = cause_film(&d, "f.html", &film(at));
        assert!(check.contains(&format!("#box lands at {} s, but its scene ends at 4 s, so it is never seen", at.trim_end_matches('s'))), "{check}");
    }
    let (_, check, _) = cause_film(&d, "f.html", &film("2s"));
    assert!(!check.contains("never seen"), "{check}");
    std::fs::remove_dir_all(d).unwrap();
}

const HEARD: &str = r##"<film width="640" height="360" fps="10"><scene id="a" duration="4s"><world camera="0 2.4 7" look="0 0.6 0" light="soft">
<mesh shape="plane" size="30 1 30" surface="planks" color="#b58a5a"/>
<mesh id="crate" shape="box" size="1 1 1" pos="-2 0.5 0" color="#c98f55" lands="0.7s" sound="wooden crate"/>
<mesh id="small" shape="box" size="0.4 0.4 0.4" pos="2 0.2 0" color="#c98f55" lands="1.6s" sound="wooden crate"/>
<mesh id="lid" shape="cylinder" size="0.8 0.06 0.8" pos="0 0.03 -1" color="#999999" lands="2.4s"/>
</world><sound at="#lid lands" make="pan lid"/></scene></film>"##;

fn heard_in(d: &std::path::Path, name: &str, film: &str) -> String {
    let f = d.join(format!("{name}.html"));
    std::fs::write(&f, film).unwrap();
    run(&["hear", f.to_str().unwrap()]).1
}

#[test]
fn what_falls_sounds_like_what_it_is_at_the_moment_it_lands() {
    let d = temp("made-falls");
    let text = heard_in(&d, "f", HEARD);
    let line = |t: &str, what: &str| text.lines().find(|l| l.trim_start().starts_with(t) && l.contains(what)).unwrap_or_else(|| panic!("no {what} at {t}: {text}")).to_string();
    let (large, small) = (line("0.70-", "wood crate on wood"), line("1.60-", "wood crate on wood"));
    line("2.40-", "pan lid");
    assert!(large.contains("left") && small.contains("right"), "{large}\n{small}");
    let kilos = |l: &str| -> f64 { let w: Vec<&str> = l.split_whitespace().collect(); let k = w.iter().position(|x| *x == "kg," || *x == "g,").unwrap_or_else(|| panic!("{l}")); w[k - 1].parse::<f64>().unwrap() * if w[k] == "g," { 0.001 } else { 1.0 } };
    assert!(kilos(&large) > kilos(&small) * 2.0, "{large}\n{small}");
    assert_eq!(text, heard_in(&d, "f", HEARD));
    let wrong = heard_in(&d, "g", &HEARD.replace("#lid lands", "#lid sings"));
    assert!(wrong.contains("\"sings\" is not an event"), "{wrong}");
    let wrong = heard_in(&d, "g", &HEARD.replace("#lid lands", "#cup lands"));
    assert!(wrong.contains("#cup"), "{wrong}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_moving_card_and_a_script_line_get_made_sounds() {
    let d = temp("made-moves");
    let film = r##"<film width="640" height="360" fps="10"><style>@keyframes across { from { transform: translateX(-600px) } to { transform: translateX(0px) } }</style><scene id="a" duration="3s">
<div id="card" sound="soft whoosh" style="width:200px; height:100px; background:#e4572e; animation: across 0.8s 1s ease-in-out both">x</div>
<sound at="#card ends" make="interface tap"/><sound start="2.5s" name="tick"/><sound make="purple flurbel glass bottle" start="0.2s"/></scene></film>"##;
    let text = heard_in(&d, "f", film);
    let at = |what: &str| -> f64 { text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what}: {text}")).trim().split('-').next().unwrap().parse().unwrap() };
    let whoosh = text.lines().find(|l| l.contains("made: whoosh")).unwrap();
    let top: f64 = whoosh.split("strongest at ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    let end: f64 = whoosh.trim().split(' ').next().unwrap().split('-').nth(1).unwrap().parse().unwrap();
    assert!(at("made: whoosh") >= 1.0 && end <= 1.85 && (top - 1.4).abs() < 0.2, "{text}");
    assert!((at("made: interface tap") - 1.8).abs() < 0.12, "{text}");
    let f = d.join("f.html");
    let said = run(&["check", f.to_str().unwrap()]).1;
    assert!(said.contains("\"purple\", \"flurbel\" are not understood"), "{said}");
    std::fs::write(&f, film.replace("soft whoosh", "blorp")).unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("there is no sound called \"blorp\""));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn one_sound_can_be_tried_alone_and_is_the_same_each_time() {
    let d = temp("made-one");
    let (a, b) = (d.join("a.wav"), d.join("b.wav"));
    let (code, text) = run(&["sounds", "glass bottle on stone, close", "-o", a.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("glass bottle on stone") && text.contains("Dies     by 60 dB"), "{text}");
    run(&["sounds", "glass bottle on stone, close", "-o", b.to_str().unwrap()]);
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    let ring = |what: &str| -> f64 { run(&["sounds", what]).1.lines().find(|l| l.contains("  Length")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap() };
    assert!(ring("steel spoon on stone, dry") > ring("wooden spoon on stone, dry"), "steel rings longer than wood");
    let (_, list) = run(&["sounds"]);
    assert!(["Materials:", "Things", "wood", "footstep", "Dials"].iter().all(|w| list.contains(w)), "{list}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_sound_is_known_without_hearing_it_and_a_moment_says_what_it_needs() {
    let d = temp("ear");
    let (spoon, wood) = (d.join("spoon.wav"), d.join("wood.wav"));
    run(&["sounds", "steel spoon on stone", "-o", spoon.to_str().unwrap()]);
    run(&["sounds", "wooden block on a table", "-o", wood.to_str().unwrap()]);
    let (code, text) = run(&["sounds", spoon.to_str().unwrap(), wood.to_str().unwrap()]);
    assert!(code == 0 && text.contains("a clear tone at") && text.contains("Compared with") && text.contains("shorter ringing"), "{text}");
    let quiet = d.join("quiet.wav");
    let bytes = std::fs::read(&spoon).unwrap();
    let start = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
    let softer: Vec<u8> = bytes[..start].iter().copied().chain(bytes[start..].chunks_exact(2).flat_map(|c| (i16::from_le_bytes([c[0], c[1]]) / 4).to_le_bytes())).collect();
    std::fs::write(&quiet, softer).unwrap();
    let ring = |f: &std::path::Path| -> Vec<Option<f64>> {
        let v: serde_json::Value = serde_json::from_str(&run(&["sounds", f.to_str().unwrap(), "--json"]).1).unwrap();
        v[0]["numbers"]["dies_60db"].as_array().unwrap().iter().map(|x| x["seconds"].as_f64()).collect()
    };
    let (loud, low) = (ring(&spoon), ring(&quiet));
    let same = |a: &Option<f64>, b: &Option<f64>| match (a, b) { (Some(a), Some(b)) => (a / b - 1.0).abs() < 0.03, _ => a.is_none() && b.is_none() };
    assert!(loud.iter().flatten().count() > 3 && loud.len() == low.len() && loud.iter().zip(&low).all(|(a, b)| same(a, b)), "{loud:?} {low:?}");
    assert!(run(&["sounds", "gone.wav"]).1.contains("there is no file gone.wav"));
    let f = d.join("f.html");
    std::fs::write(&f, HEARD.replace("<sound at=\"#lid lands\" make=\"pan lid\"/>", "")).unwrap();
    let (code, text) = run(&["sounds", f.to_str().unwrap(), "#crate lands", spoon.to_str().unwrap(), "wooden crate"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(" at 0.70 s") && text.contains("In short") && !text.contains("  Attack ") && text.contains("Level"), "{text}");
    let at = |s: &str| text.lines().skip_while(|l| !l.starts_with(s)).take(3).collect::<Vec<_>>().join("\n");
    assert!(at(spoon.to_str().unwrap()).contains("too long") && !at("wooden crate").contains("too long"), "{text}");
    let more = run(&["sounds", f.to_str().unwrap(), "#crate lands", "--all"]).1;
    assert!(["  Attack ", "  Low end ", "  Room ", "  Words "].iter().all(|w| more.contains(w)), "{more}");
    let v: serde_json::Value = serde_json::from_str(&run(&["sounds", f.to_str().unwrap(), "#crate lands", spoon.to_str().unwrap(), "--json"]).1).unwrap();
    assert!(v["at"] == 0.7 && v["calculated"]["sharpness_acum"].as_f64().unwrap() > 0.0 && v["sounds"][0]["against"].as_array().is_some_and(|a| !a.is_empty()), "{v}");
    let closer = d.join("closer.wav");
    let (code, text) = run(&["sounds", f.to_str().unwrap(), "#crate lands", spoon.to_str().unwrap(), "-o", closer.to_str().unwrap()]);
    assert!(code == 0 && text.contains("Tried") && closer.is_file(), "{text}");
    assert!(run(&["sounds", f.to_str().unwrap(), "#cup lands"]).1.contains("nothing here is called #cup"));
    std::fs::remove_dir_all(d).unwrap();
}

fn written(line: &str) -> Vec<String> {
    line.split("rite: ").skip(1).map(|x| {
        let x = x.split(" and On ").next().unwrap_or(x);
        let end = if x.starts_with('<') { x.find("/>").map(|i| i + 2) } else { x.rfind('"').map(|i| i + 1) };
        x[..end.unwrap_or(x.len())].to_string()
    }).collect()
}

#[test]
fn the_volume_beside_a_sound_counts() {
    let d = temp("volume");
    let f = d.join("f.html");
    let film = |more: &str| format!(r##"<film width="400" height="400" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="3s"><h1 id="big" {more} style="font-size: 60px; animation: from-left 0.5s 0.6s both">Now</h1><sound name="ding" start="1.5s"/></scene></film>"##);
    let part = |more: &str| {
        std::fs::write(&f, film(more)).unwrap();
        run(&["hear", f.to_str().unwrap()]).1.lines().find(|l| l.contains("  whoosh  ") || l.contains("  wooden crate  ")).unwrap_or_default().to_string()
    };
    let (attribute, number, plain) = (part(r#"sound="whoosh" volume="0.09""#), part(r#"sound="whoosh 0.09""#), part(r#"sound="whoosh""#));
    assert!(attribute == number && attribute != plain && !attribute.is_empty(), "{attribute}\n{number}\n{plain}");
    let (attribute, number, plain) = (part(r#"sound="wooden crate" volume="0.09""#), part(r#"sound="wooden crate 0.09""#), part(r#"sound="wooden crate""#));
    assert!(attribute == number && attribute != plain, "{attribute}\n{number}\n{plain}");
    let check = |more: &str| { std::fs::write(&f, film(more)).unwrap(); run(&["check", f.to_str().unwrap()]).1 };
    let twice = check(r#"sound="whoosh 0.09" volume="0.4""#);
    assert!(twice.contains(r#"0.09 is used. Write: sound="whoosh" volume="0.4""#), "{twice}");
    let bad = check(r#"sound="whoosh" volume="loud""#);
    assert!(bad.contains(r#"volume="loud" is not a number"#), "{bad}");
    let world = |more: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="400" fps="30"><scene id="one" duration="3s"><world camera="0 2 6" look="0 0 0"><mesh shape="plane" size="8 8" color="#888888"/><mesh id="a" shape="box" pos="0 0.5 0" color="#cc5500" lands="1s" {more}/></world></scene></film>"##)).unwrap();
        run(&["hear", f.to_str().unwrap()]).1.lines().filter(|l| l.contains("dB")).skip(1).map(str::to_string).collect::<String>()
    };
    for words in ["hit", "wooden crate"] {
        let (attribute, number) = (world(&format!(r#"sound="{words}" volume="0.1""#)), world(&format!(r#"sound="{words} 0.1""#)));
        assert!(attribute == number && !attribute.is_empty(), "{attribute}\n{number}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_sound_warning_ends_with_a_line_to_paste_that_cures_it() {
    let d = temp("paste");
    let f = d.join("f.html");
    tones(&d, &[("music.wav", "sine=f=500:d=8:r=48000"), ("talk.wav", "sine=f=900:d=2:r=48000"), ("flat.wav", "sine=f=300:d=6:r=48000,volume=30dB")]);
    std::fs::write(d.join("talk.json"), TALK).unwrap();
    let voice = r#"<voice src="talk.wav" words="talk.json" start="0.5s"/>"#;
    let film = |out: &str, long: &str, inside: &str| format!(r##"<film width="400" height="400" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style>{out}<scene id="one" duration="{long}">{inside}<h1 id="big" style="font-size: 60px">Now</h1></scene></film>"##);
    let crate_over = r#"<sound make="wooden crate" start="0.6s" volume="4"/>"#;
    let cases: Vec<(&str, String)> = vec![
        ("voice-under", film(r#"<audio src="music.wav" volume="3" under="2"/>"#, "4s", voice)),
        ("sound-cut", film(r#"<audio src="music.wav" volume="0.1" fade-out="0s"/>"#, "4s", voice)),
        ("sound-cut", film("", "3s", r#"<sound name="ding" start="2.6s"/>"#)),
        ("sound-loud", film("", "4s", &format!("{voice}{crate_over}"))),
        ("sound-masked", film(r#"<audio src="music.wav" volume="0.6"/>"#, "4s", r#"<sound make="wooden crate" start="2s" volume="0.02"/>"#)),
    ];
    for (code, html) in cases {
        std::fs::write(&f, &html).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        let warned: Vec<&str> = text.lines().filter(|l| l.contains(code)).collect();
        assert!(!warned.is_empty(), "{code}\n{text}");
        for l in &warned {
            assert!(!written(l).is_empty() && (l.ends_with("/>") || l.ends_with('"')), "{l}");
        }
        let mut cured = html.clone();
        for new in warned.iter().flat_map(|l| written(l)) {
            if new.starts_with('<') {
                let key = |t: &str| t.split(['"']).nth(1).unwrap_or_default().to_string();
                let from = cured.match_indices(if new.starts_with("<audio") { "<audio" } else { "<sound" }).map(|m| m.0).find(|i| key(&cured[*i..]) == key(&new) || cured[*i..].split('>').next().unwrap().contains(&key(&new))).unwrap();
                let to = from + cured[from..].find("/>").unwrap() + 2;
                cured.replace_range(from..to, &new);
            } else {
                cured = cured.replace("duration=\"3s\"", &new);
            }
        }
        assert_ne!(cured, html, "{warned:?}");
        std::fs::write(&f, &cured).unwrap();
        let (_, after) = run(&["check", f.to_str().unwrap()]);
        assert!(!after.contains(code), "{code}: {warned:?}\n{cured}\n{after}");
    }
    for (gain, lost) in [(19.0, false), (30.0, true)] {
        tones(&d, &[("flat.wav", &format!("sine=f=150:d=6:r=48000,tremolo=f=4:d=0.9,volume={gain}dB"))]);
        std::fs::write(&f, film(r#"<audio src="flat.wav" volume="0.1"/>"#, "4s", "")).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        let l = text.lines().find(|l| l.contains("ffmpeg")).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(l.contains("only a new export does"), lost, "{l}");
        let begun = std::time::Instant::now();
        let words: Vec<String> = l.split("Run: ffmpeg ").nth(1).unwrap().replace("\\\"", "\"").split('"').enumerate().flat_map(|(i, w)| if i % 2 == 1 { vec![w.to_string()] } else { w.split_whitespace().map(str::to_string).collect() }).collect();
        let words: Vec<String> = words.into_iter().take_while(|w| w != "and").collect();
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(&words).current_dir(&d).status().unwrap().success(), "{words:?}");
        assert!(begun.elapsed().as_secs() < 30, "{words:?}");
        std::fs::write(&f, film(r#"<audio src="flat-fixed.wav" volume="0.1"/>"#, "4s", "")).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(!text.contains("clipped in the file"), "{text}");
    }
    std::fs::write(&f, film(r#"<audio src="music.wav" volume="0.02"/>"#, "4s", &format!(r#"{voice}<h2 sound="whoosh" style="animation: from-left 0.5s 0.8s both">"#)).replace("<h2 sound=\"whoosh\"", "<h2 id=\"top\" sound=\"whoosh\"").replace("both\">", "both\">Hi</h2>").replace("<sound", "<sound").replace("whoosh\"", "whoosh\" volume=\"4\"")).unwrap();
    let (_, text) = run(&["hear", f.to_str().unwrap()]);
    let hard = text.lines().find(|l| l.starts_with("Hard to hear")).unwrap_or_else(|| panic!("{text}"));
    assert!(hard.contains(r#"On <h2 id="top"> write: sound="whoosh" volume=""#), "{hard}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn check_says_in_one_place_how_the_film_sounds() {
    let d = temp("verdict");
    let f = d.join("f.html");
    tones(&d, &[("talk.wav", "sine=f=900:d=2:r=48000")]);
    std::fs::write(d.join("talk.json"), TALK).unwrap();
    let film = |inside: &str| format!(r##"<film width="400" height="400" fps="30"><style>film {{ background: #102040; color: #ffffff }}</style><scene id="one" duration="7s"><voice src="talk.wav" words="talk.json" start="0.5s"/>{inside}<h1 id="big" at="4s" style="font-size: 60px; animation: from-left 0.4s both">Now</h1></scene></film>"##);
    let sound = |inside: &str| { std::fs::write(&f, film(inside)).unwrap(); run(&["check", f.to_str().unwrap()]).1.lines().find(|l| l.starts_with("Sound, calculated: ")).unwrap().to_string() };
    let bad = sound(r#"<sound name="whoosh" start="1s" volume="4"/><sound name="ding" start="5.5s"/>"#);
    for c in ["LUFS", "Silent ", "longest 2.5-", "The voice is covered at ", "by whoosh", "Moves without a sound: 4.0 s #big", "postyframes sounds ", "Sounds with nothing on screen: ", "ding at 5.5 s"] {
        assert!(bad.contains(c), "{c} missing in\n{bad}");
    }
    let good = sound(r#"<sound name="whoosh" start="4s" volume="0.3"/>"#);
    assert!(good.contains("Every word is clear") && !good.contains("Moves without") && !good.contains("nothing on screen"), "{good}");
    assert!(!["score", "/10", "points"].iter().any(|w| bad.contains(w)), "{bad}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_written_file_stays_under_its_peak_however_loud_the_film_is() {
    let d = temp("peak");
    let f = d.join("f.html");
    tones(&d, &[("music.wav", "anoisesrc=d=8:c=pink:r=48000:a=0.9")]);
    let many: String = (0..36).map(|i| format!("<sound name=\"{}\" start=\"{:.2}s\" volume=\"4\"/>", ["click", "hit", "tick", "pop"][i % 4], 0.2 + i as f64 * 0.15)).collect();
    std::fs::write(&f, format!(r##"<film width="160" height="160" fps="10"><style>film {{ background: #102040; color: #ffffff }}</style><audio src="music.wav" volume="1.5"/><scene id="one" duration="6s">{many}<h1 style="font-size: 40px">Now</h1></scene></film>"##)).unwrap();
    for kind in ["mp4", "webm"] {
        let out = d.join(format!("f.{kind}"));
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let o = Command::new("ffmpeg").args(["-hide_banner", "-nostats", "-i"]).arg(&out).args(["-vn", "-af", "ebur128=peak=true", "-f", "null", "-"]).output().unwrap();
        let said = String::from_utf8_lossy(&o.stderr).to_string();
        let peak: f64 = said.rsplit("Peak:").next().unwrap().split_whitespace().next().unwrap().parse().unwrap();
        assert!(peak < -1.0 && peak > -5.0, "{kind}: {peak}\n{said}");
        let heard = run(&["hear", out.to_str().unwrap()]).1;
        let shown: f64 = heard.split("true peak ").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
        assert!(heard.contains("a finished file, measured") && !heard.contains("calculated") && (shown - peak).abs() < 0.25, "{kind}: {peak}\n{heard}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_draft_cuts_the_loaf_and_pours_from_the_spout_before_it_steams() {
    let d = temp("acts");
    let write = |seen: &str| {
        let (b, f) = (d.join("b.md"), d.join("f.html"));
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Hearth (house)\n- **Shape:** Wide (1920x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"Hearth\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let (code, checked) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{checked}");
        std::fs::read_to_string(&f).unwrap()
    };
    let loaf = write("A loaf of bread lies on a wooden board. A knife cuts a slice. The camera comes closer, turns round the loaf and holds for the close.");
    assert!(loaf.contains("slice=\"{slice_out") && loaf.contains("id=\"board\"") && !loaf.contains("capsule") && !loaf.contains("16*t"), "{loaf}");
    let tea = write("A teapot and a mug stand on a table. Steam rises from the mug. The teapot tilts and pours. The camera pulls back for the close.");
    assert!(tea.contains("<thing name=\"kettle\"") && tea.contains("id=\"tea\"") && tea.contains("from=\"#tea starts + 0.4s\""), "{tea}");

    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_glass_block_is_read_by_its_edges_and_shines_alike_over_a_floor_and_over_nothing() {
    let d = temp("ice");
    let f = d.join("a.html");
    let draw = |ground: &str, floor: &str, how: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="300" fps="30"><scene duration="1s"><world light="studio" background="{ground}" fov="30" camera="0 1.2 4" look="0 0.4 0" style="position:absolute; left:0; top:0; width:400px; height:300px">{floor}<mesh shape="box" size="1" color="#cfe8f7" opacity="0.4" shine="1" pos="0 0.5 0" turn="0 45 0"/></world></scene></film>"##)).unwrap();
        let p = d.join("a.png");
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", how).args(["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        image::open(&p).unwrap().to_rgb8()
    };
    let light = |p: &image::RgbImage, x: u32, y: u32| p.get_pixel(x, y).0.iter().map(|v| *v as i32).sum::<i32>();
    for how in ["processor", "chip", "shared"] {
        for ground in ["#1b1512", "#e9e3d8"] {
            let p = draw(ground, "", how);
            let edge = (196..=204).map(|x| light(&p, x, 170)).max().unwrap();
            let face = light(&p, 180, 170);
            assert!(edge > face + 60, "{how} {ground}: edge {edge}, face {face}");
        }
        let wall = r##"<mesh shape="plane" size="40 1 40" turn="90 0 0" pos="0 0 -6" color="#1b1512"/>"##;
        let (bare, full) = (draw("#1b1512", "", how), draw("#1b1512", wall, how));
        let far = (light(&bare, 200, 110) - light(&full, 200, 110)).abs();
        assert!(far < 90, "{how}: {far}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn glass_on_glass_shows_no_specks() {
    let d = temp("onglass");
    let f = d.join("a.html");
    let draw = |low: &str| {
        std::fs::write(&f, format!(r##"<film width="640" height="480" fps="30"><scene duration="1s"><world light="studio" background="#efe9de" fov="24" camera="1.2 1.9 4.6" look="0 1.1 0" style="position:absolute; left:0; top:0; width:640px; height:480px"><mesh shape="plane" size="40 1 40" color="#d9cdb8"/><mesh shape="box" size="1" glass="1.5" color="#d8eefa" pos="0 {low} 0" turn="0 15 0"/><mesh shape="box" size="0.5" glass="1.5" color="#d8eefa" pos="0 1.25 0" turn="0 40 0"/></world></scene></film>"##)).unwrap();
        let p = d.join("a.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let p = image::open(&p).unwrap().to_rgb8();
        (1..p.height() - 1).flat_map(|y| (1..p.width() - 1).map(move |x| (x, y))).filter(|(x, y)| {
            let at = |x: u32, y: u32| p.get_pixel(x, y)[0] as i32;
            let v = at(*x, *y);
            let near = [at(x - 1, *y), at(x + 1, *y), at(*x, y - 1), at(*x, y + 1)];
            near.iter().all(|n| v - n > 12) || near.iter().all(|n| n - v > 12)
        }).count()
    };
    let (touch, apart) = (draw("0.5"), draw("0.48"));
    assert!(touch < 40 + apart * 2, "touching {touch}, apart {apart}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_mirror_is_sharp_where_a_thing_touches_the_floor() {
    let d = temp("contact");
    let f = d.join("a.html");
    std::fs::write(&f, r##"<film width="800" height="800" fps="30"><scene duration="1s"><world light="studio" background="#101014" fov="24" camera="0 1.6 7" look="0 0.4 0" style="position:absolute; left:0; top:0; width:800px; height:800px"><mesh shape="plane" size="40 1 40" color="#18181c" shine="0.6"/><mesh shape="box" size="1 2 1" color="#ff5a1f" pos="0 1 0"/></world></scene></film>"##).unwrap();
    let p = d.join("a.png");
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let p = image::open(&p).unwrap().to_rgb8();
    let red = |x: u32, y: u32| p.get_pixel(x, y)[0] as i32 - p.get_pixel(x, y)[2] as i32;
    let foot = (300..780).rev().find(|y| red(400, *y) > 120).unwrap();
    let edge = |y: u32| {
        let full = red(400, y);
        let wide = (400..760).filter(|x| (full / 5..full * 4 / 5).contains(&red(*x, y))).count();
        (full, wide)
    };
    let (near, far) = (edge(foot + 26), edge(foot + 210));
    assert!(near.0 > 12 && far.0 > 6, "no mirror: {near:?} {far:?}");
    assert!(near.1 * 4 < far.1 * 3, "foot at {foot}: near {near:?}, far {far:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_draft_waters_the_plant_before_it_grows_and_names_what_it_could_not_move() {
    let d = temp("waters");
    let write = |seen: &str| {
        let (b, f) = (d.join("b.md"), d.join("f.html"));
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Hearth (house)\n- **Shape:** Wide (1920x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"Hearth\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (std::fs::read_to_string(&f).unwrap(), said)
    };
    let (film, said) = write("A potted plant stands on the floor of a bright living room. Its leaves grow. A watering can tilts and pours. The camera pulls back for the close.");
    let first = |name: &str| film.split(&format!("{name}=\"ramp(t, ")).nth(1).and_then(|v| v.split(',').next()?.parse::<f64>().ok()).unwrap_or_else(|| panic!("{name}: {film}"));
    assert!(first("tip") < first("pour") && first("pour") < first("grow_up"), "{film}");
    assert!(film.contains("pour=\"{pour}\"") && !said.contains("nothing in the draft moves for it"), "{said}");
    let (_, said) = write("A cup stands on a table. The cup melts. The camera pulls back for the close.");
    assert!(said.contains("nothing in the draft moves for it yet: \"the cup melts"), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_draft_picks_words_that_stand_out_from_what_passes_behind() {
    let d = temp("inks");
    let (b, f) = (d.join("b.md"), d.join("f.html"));
    std::fs::write(&b, "# One 3D film\n\n## 1. Harbour (boats)\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"An hour with no signal\" / \"Harbour\"\n- **Mood:** Quiet\n- **Colours:** Lake (#2E7C8F), pine (#2F5D4A), white (#FFFFFF)\n- **What is seen and moves:** A small sailboat glides over a calm lake between hills. The light turns from day to evening. The camera circles slowly and holds for the close.\n").unwrap();
    let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
    let film = std::fs::read_to_string(&f).unwrap();
    assert!(code == 0 && said.contains("Words: #2f5d4a fell to contrast"), "{said}");
    assert!(film.contains("scale=\"1 -1 1\" shadow=\"off\"><thing opacity=\"0.5\" name=\"sailboat\" pos=") && film.matches("name=\"sailboat\"").count() == 2, "{film}");
    assert!(film.matches("color: #152a21\">").count() == 2 || film.matches("color: #eaefed\">").count() == 2 && film.find("id=\"calm\"") < film.find("<h1"), "{film}");
    for t in ["3", "4", "5", "6"] {
        let p = d.join("a.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", t, "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let p = image::open(&p).unwrap().to_rgb8();
        let from = p.height() / 3;
        let dark = p.enumerate_pixels().filter(|(_, y, c)| *y > from && c.0.iter().map(|v| *v as u32).sum::<u32>() < 200).count();
        assert!(dark * 8 < p.len() / 3, "at {t} s something dark stands before the boat: {dark}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_brand_called_second_is_not_a_length() {
    let d = temp("second");
    let (b, f) = (d.join("brief.md"), d.join("film2.html"));
    std::fs::write(&b, "# Films\n\n## 2. Second Wheel (bicycles)\n- **Shape:** Square (400x400). **Length:** 3 seconds.\n- **On-screen words, in order:** \"Second Wheel\"\n").unwrap();
    let write = |s: &str| std::fs::write(&f, format!(r#"<film width="400" height="400" fps="30"><scene duration="{s}"><h1 style="font-size: 50px">Second Wheel</h1></scene></film>"#)).unwrap();
    write("3s");
    let said = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1;
    assert!(!said.contains("asks for about"), "{said}");
    write("8s");
    let said = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1;
    assert!(said.contains("asks for about 3 s"), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn facts_say_what_stands_before_the_camera_and_check_says_nothing_of_it() {
    let d = temp("infront");
    let f = d.join("a.html");
    let tell = |inside: &str, camera: &str| {
        std::fs::write(&f, format!(r##"<film width="960" height="540" fps="30"><scene duration="2s" style="padding: 0px"><world light="soft" {camera} style="position: absolute; inset: 0px"><mesh shape="plane" size="60 1 60" color="#d8d2c8"/><thing name="cup" id="it"/>{inside}</world></scene></film>"##)).unwrap();
        let said = run(&["check", f.to_str().unwrap()]).1;
        assert!(!said.contains("in-front"), "{said}");
        let (code, said) = run(&["facts", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        said
    };
    let title = "Nearer the camera than what the shot is about:";
    let shot = r##"<shot on="it" angle="0" height="10" fill="0.6"/>"##;
    for (shape, size) in [("box", "0.3 4 0.3"), ("cylinder", "0.3 4 0.3"), ("sphere", "0.7")] {
        let said = tell(&format!(r##"<mesh id="post" shape="{shape}" size="{size}" pos="0.25 0.6 1.2" color="#aa3322"/>{shot}"##), "");
        let line = said.split(title).nth(1).and_then(|v| v.lines().nth(1)).unwrap_or_else(|| panic!("a {shape} stands in front: {said}"));
        assert!(line.starts_with("0.0–2.0 s  #post (") && line.contains("% of the picture, hides ") && line.ends_with("% of the main thing") && !line.contains("under"), "{line}");
    }
    let said = tell(shot, "");
    assert!(!said.contains(title), "{said}");
    let said = tell(r##"<mesh id="post" shape="box" size="0.3 4 0.3" pos="0.3 0.6 1.2" color="#aa3322"/>"##, r#"camera="0 0.8 3" look="0 0.4 0""#);
    assert!(!said.contains(title), "no subject is named, so nothing is before it: {said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn rooms_go_on_past_the_edge_of_the_picture() {
    let d = temp("rooms");
    let f = d.join("a.html");
    for set in ["kitchen", "desk", "workshop"] {
        for angle in ["-45", "45"] {
            std::fs::write(&f, format!(r##"<film width="960" height="540" fps="30"><scene duration="1s" style="padding: 0px"><world light="soft" background="#00ff00" fov="34" style="position: absolute; inset: 0px"><set name="{set}"/><thing name="cup" id="it"/><shot on="it" angle="{angle}" height="8" fill="0.4"/></world></scene></film>"##)).unwrap();
            let p = d.join("a.png");
            let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", p.to_str().unwrap()]);
            assert_eq!(code, 0, "{text}");
            let p = image::open(&p).unwrap().to_rgb8();
            let bare = p.pixels().filter(|c| c[1] as i32 > c[0] as i32 + 120 && c[1] as i32 > c[2] as i32 + 120).count();
            assert!(bare * 500 < p.len() / 3, "{set} at {angle}: {bare} pixels look past the room");
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_draft_acts_from_the_first_second_and_light_that_falls_is_not_a_fall() {
    let d = temp("early");
    let write = |seen: &str| {
        let (b, f) = (d.join("b.md"), d.join("f.html"));
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Hearth (house)\n- **Shape:** Wide (1920x1080). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"Hearth\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read_to_string(&f).unwrap()
    };
    let film = write("A loaf of bread lies on a wooden board in a kitchen and steam rises from it. A knife cuts a slice. The camera comes closer and holds for the close.");
    assert!(film.contains("put_down=\"ramp(t, -0.4, 0.85)\"") && film.contains("*(1 - put_down)"), "{film}");
    let film = write("A teapot and a mug stand on a cafe table. The teapot tilts and pours. The camera pulls back for the close.");
    let lift: f64 = film.split("lift=\"ramp(t, ").nth(1).and_then(|v| v.split(',').next()?.parse().ok()).unwrap_or_else(|| panic!("{film}"));
    assert!(lift < 0.5 && !film.contains("put_down"), "{film}");
    let film = write("A desk lamp stands on a wooden workbench. Its arm bends down and the light switches on. The light falls on the bench. The camera comes closer and holds for the close.");
    assert!(film.contains("<set name=\"workshop\"") && !film.contains("name=\"bench\"") && !film.contains("lands="), "{film}");
    let film = write("A surfboard glides over the sea to the beach and stands itself upright in the sand. The camera follows the board and pulls back for the close.");
    assert!(film.contains("(4*(1 - ride_in) - 90)*(1 - stand_up)"), "the board lies flat once it is on the sand: {film}");
    let film = write("A surfboard glides over the sea to the beach and stands itself upright in the sand. Waves roll in behind it. The camera follows the board.");
    assert!(film.contains("ride_in=") && !film.contains("ride_in2"), "it rides in once: {film}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_drawing_from_edge_to_edge_never_shows_its_cut_sides() {
    let d = temp("edges");
    let f = d.join("a.html");
    let at = |width: u32| {
        let x = (400 - width) / 2;
        std::fs::write(&f, format!(r##"<film width="400" height="600" fps="30" alive="yes"><style>film {{ background: #ffffff; color: #111111 }}</style><scene duration="4s" style="padding: 0px"><svg id="stage" viewBox="0 0 400 300" style="position: absolute; left: 0px; top: 150px; width: 400px; height: 300px"><rect x="{x}" y="220" width="{width}" height="60" fill="#aa3322"/><circle cx="200" cy="150" r="60" fill="#224488"/></svg></scene></film>"##)).unwrap();
        let p = d.join("a.png");
        let mut seen = vec![];
        for t in ["0", "3.8"] {
            let (code, text) = run(&["still", f.to_str().unwrap(), "--at", t, "--big", "-o", p.to_str().unwrap()]);
            assert_eq!(code, 0, "{text}");
            let p = image::open(&p).unwrap().to_rgb8();
            seen.push((0..p.width()).map(|x| (0..p.height()).filter(|y| { let c = p.get_pixel(x, *y); c[0] > 140 && c[1] < 90 }).count()).filter(|n| *n > 20).count() as f64 / p.width() as f64);
        }
        seen
    };
    let full = at(400);
    assert!(full.iter().all(|w| *w > 0.99), "the floor ends before the edge of the picture: {full:?}");
    let small = at(200);
    assert!(small[1] > small[0] * 1.05, "a drawing with room still comes closer: {small:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_speaker_on_a_table_is_put_on_the_table() {
    let d = temp("speaker");
    let (b, f) = (d.join("b.md"), d.join("f.html"));
    std::fs::write(&b, "# One 3D film\n\n## 1. Oruvo (sound)\n- **Shape:** Wide (1920x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Oruvo One\" / \"Sound, all around\" / \"Oruvo\"\n- **Mood:** Calm\n- **Colours:** Black (#0B0C10), white (#F2F2F2), gold (#C9A15A).\n- **What is seen and moves:** A round speaker stands on a table. The camera travels around it.\n").unwrap();
    let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{said}");
    let film = std::fs::read_to_string(&f).unwrap();
    assert!(film.contains("name=\"loudspeaker\"") && film.contains("<shot"), "{said}\n{film}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_names_the_closer_object_first_and_uses_it_when_it_is_here() {
    let d = temp("closer");
    let store = d.join("store");
    let (b, f) = (d.join("b.md"), d.join("f.html"));
    let write = |seen: &str| {
        std::fs::write(&b, format!("# One 3D film\n\n## 1. Oakline (tools)\n- **Shape:** Wide (1920x1080). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Built once\" / \"Lasts for life\" / \"Oakline\"\n- **Mood:** Warm\n- **Colours:** Red (#C8421F), cream (#F6EAD8), brown (#2A1C14).\n- **What is seen and moves:** {seen}\n")).unwrap();
        let _ = std::fs::remove_file(&f);
        let (code, said) = at_home(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()], &store, None);
        assert_eq!(code, 0, "{said}");
        let from = said.find("Wrote ").unwrap();
        (said[from..].lines().skip(1).take(2).collect::<Vec<_>>().join("\n"), std::fs::read_to_string(&f).unwrap())
    };
    let seen = "A red toolbox stands on the floor of a workshop. The camera goes round it and holds for the close.";
    let name = "toolbox-standard-hard-case-d01";
    let (first, film) = write(seen);
    assert!(first.contains("the library has no toolbox") && first.contains("the suitcase") && first.contains(&format!("postyframes fetch object {name}`")), "{first}");
    assert!(film.contains("<thing name=\"suitcase\" id=\"toolbox\""), "{film}");
    assert!(!store.exists(), "start downloads nothing");
    let long = |t: &str| t.split(&format!("name=\"{name}\" pos=\"0 0 0\" scale=\"")).nth(1).and_then(|r| r.split('"').next()?.parse::<f64>().ok()).unwrap_or_else(|| panic!("{t}"));
    let told = long(&first);
    assert!(told > 1.2, "the command gives the size of what it replaces: {told}");
    std::fs::create_dir_all(store.join("objects")).unwrap();
    std::fs::write(store.join(format!("objects/{name}.glb")), boxed()).unwrap();
    let (first, film) = write(seen);
    assert!(first.contains(&format!("#toolbox is {name}")) && first.contains("already on this computer") && !first.contains("postyframes fetch"), "{first}");
    assert!(long(&film) == told && film.contains("id=\"toolbox\"") && !film.contains("suitcase") && !film.contains("Stand-in"), "{film}");
    let (first, film) = write("A red toolbox stands on a workbench in a workshop. The camera goes round it and holds for the close.");
    assert!(!first.contains("workbench"), "the place is the workbench: {first}");
    assert!(film.contains("<set name=\"workshop\" without=\"toolbox\""), "one toolbox, not two: {film}");
    let (first, _) = write("A desk lamp stands on a table. A forklift drives in from the left.");
    assert!(first.contains("the draft leaves it out") && !first.contains("in place of what stands"), "{first}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_place_leaves_out_what_the_film_brings_itself() {
    let d = temp("without");
    let f = d.join("a.html");
    let red = |more: &str| {
        std::fs::write(&f, format!("<film width=\"480\" height=\"270\" fps=\"10\"><scene duration=\"1s\" style=\"padding: 0px\"><world light=\"soft\" camera=\"0.6 1.6 5\" look=\"1.75 0.4 -1.7\" style=\"position: absolute; inset: 0px\"><set name=\"workshop\" colors=\"#b98350 #3f5a57 #d9b98a #ff0000\"{more}/></world></scene></film>")).unwrap();
        let p = d.join("a.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        (code, text, image::open(&p).map_or(0, |i| i.to_rgb8().pixels().filter(|c| c[0] > 120 && c[1] < 60 && c[2] < 60).count()))
    };
    let (code, text, with) = red("");
    assert!(code == 0 && with > 400, "{with} {text}");
    let (code, text, less) = red(" without=\"toolbox\"");
    assert!(code == 0 && less * 3 < with, "{less} of {with} {text}");
    let (_, text, _) = red(" without=\"piano\"");
    assert!(text.contains("has no piano to leave out") && text.contains("toolbox"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_attribute_that_does_nothing_is_named_with_the_right_one() {
    let d = temp("silent");
    let f = d.join("f.html");
    let check = |head: &str, body: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><style>film {{ background: #fff; color: #111 }} {head}</style>\n<scene duration=\"3s\">\n{body}\n</scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let (_, text) = check("", "<h1 untill=\"2s\">Hello there</h1>\n<p strat=\"1s\">One</p>");
    assert!(!text.contains("can't be read") && text.contains("line 3") && text.contains("untill= on <h1> does nothing. The nearest right name is until: until=\"2s\""), "{text}");
    assert!(text.contains("line 4") && text.contains("strat= on <p> does nothing. The right name here is at: at=\"1s\""), "{text}");
    std::fs::write(&f, "<film width=\"96\" height=\"96\" fps=\"10\"><scene duration=\"1s\"><h1>One</h1></scene>\n<scene duration=\"1s\" transition=\"fade\"><h1 untill=\"2s\">Two</h1></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("warning no-effect [line 2] transition= on <scene> does nothing. The right name here is enter: enter=\"fade\""), "{text}");
    for (body, told) in [
        ("<h1 moves=\"rpoe\">Hello there</h1>", "moves=\"rpoe\" is not known"),
        ("<h1 goal=\"win\">Hello there</h1>", "goal=\"win\" is what must be reached"),
        ("<svg viewBox=\"0 0 90 20\"><text x=\"1\" y=\"9\" font-size=\"9\"><textPath href=\"#nope\">Hello there</textPath></text></svg>", "Its words stand in a straight line"),
        ("<h1 out=\"fade\">Hello there</h1>", "out= on <h1> does nothing"),
    ] {
        let (code, text) = check("", body);
        assert!(!text.contains("can't be read") && text.lines().any(|l| l.starts_with("warning no-effect") && l.contains(told)) && !text.contains("until=\"fade\""), "{code} {told} missing in\n{text}");
    }
    std::fs::write(&f, "<film width=\"96\" height=\"96\" fps=\"10\"><scene duration=\"1s\"><h1>One</h1></scene>\n<scene duration=\"1s\" transition=\"fade\"><h1 untill=\"2s\">Two</h1></scene></film>").unwrap();
    let film = d.join("f.gif");
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["render", f.to_str().unwrap(), "-o", film.to_str().unwrap()]).output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && film.exists() && said.contains("warning no-effect [line 2] transition= on <scene> does nothing"), "{said}");
    for (body, told) in [
        ("<h1 matte=\"person\">Hello there</h1>", "matte= on <h1> does nothing: PostyFrames cannot cut a person"),
        ("<h1 banana=\"1\">Hello there</h1>", "banana= on <h1> does nothing"),
        ("<h1 volume=\"1\">Hello there</h1>", "volume= on <h1> does nothing without sound="),
        ("<h1 in=\"pop\" at=\"0.5s\">Hello there</h1>", "in= on <h1> does nothing. Write style=\"animation: pop 0.5s both\""),
        ("<h1 when=\"2s\" at=\"0.5s\">Hello there</h1>", "when= on <h1> does nothing"),
        ("<h1 width=\"300\">Hello there</h1>", "It belongs in style: style=\"width: 300px\""),
        ("<h1 fade-in=\"1s\">Hello there</h1>", "fade-in= on <h1> does nothing. It works on <audio>"),
        ("<h1 ease=\"soft\">Hello there</h1>", "ease= on <h1> does nothing without path="),
        ("<bars data=\"A: 3 | B: 5\" until=\"2s\"/>", "Put it on a <div> around it: <div until=\"2s\"><bars …/></div>"),
        ("<svg viewBox=\"0 0 9 9\"><rect cx=\"4\" y=\"1\" width=\"3\" height=\"3\"/></svg>", "cx= on <rect> does nothing. The numbers of a <rect> are x, y, width, height, rx, ry"),
        ("<svg viewBox=\"0 0 9 9\"><circle cx=\"4\" cy=\"4\" r=\"3\"><animate attributeName=\"r\" to=\"1\"/></circle></svg>", "<animate> does nothing"),
        ("<svg viewBox=\"0 0 9 9\"><circle cx=\"4\" cy=\"4\" r=\"3\"><path d=\"M0 0h9\"/></circle></svg>", "<path> inside <circle> is not drawn"),
        ("<svg viewBox=\"0 0 9 9\" width=\"60\"><circle cx=\"4\" cy=\"4\" r=\"3\"/></svg>", "width= on <svg> does nothing. It belongs in style: style=\"width: 60px\""),
        ("<svg viewBox=\"0 0 9 9\"><circle cx=\"4\" cy=\"4\" r=\"3\" style=\"filter: blur(2px)\"/></svg>", "filter in the style of a <circle> inside <svg> does nothing"),
        ("<h1 style=\"white-space: pre\">Hello  there</h1>", "white-space: pre does nothing"),
    ] {
        let (_, text) = check("", body);
        assert!(text.lines().any(|l| l.starts_with("warning no-effect [line 3]") && l.contains(told)), "{told} missing in\n{text}");
    }
    let (_, text) = check("", "<h1>Hello there <span count-from=\"0\">55</span></h1>");
    assert!(text.contains("count-from= does nothing on words inside a line"), "{text}");
    let (_, text) = check("", "<scene duration=\"video\"><video src=\"a.mp4\" keep=\"one\" drop=\"um\" pauses=\"out\" punch=\"1.08\" words=\"a.json\" until=\"2s\"/></scene><audio src=\"m.mp3\" under=\"14\" tempo=\"80\"/><svg viewBox=\"0 0 9 9\"><path join=\"line\" d=\"M2 2h5\"/><path d=\"M2 2h5\" moves=\"rope\"/></svg><p moves=\"door to=90\" goal=\"turn 60 by 1s\" sound=\"wooden door\" volume=\"0.3\">Open</p><sound at=\"#lid lands\" make=\"wooden lid\" volume=\"0.4\"/><moves name=\"beat\" values=\"b=1\">hinge it</moves>");
    assert!(!text.contains("does nothing"), "{text}");
    let (_, text) = check("", "<video src=\"a.mp4\" pausess=\"out\" banana=\"1\"/><audio src=\"m.mp3\" temppo=\"80\"/><h1 tempo=\"80\">Hello there</h1>");
    for told in ["pausess= on <video> does nothing. The nearest right name is pauses: pauses=\"out\"", "banana= on <video> does nothing", "temppo= on <audio> does nothing. The nearest right name is tempo: tempo=\"80\"", "tempo= on <h1> does nothing. It works on <audio>"] {
        assert!(text.contains(told), "{told} missing in\n{text}");
    }
    let quiet = "<h1 data-x=\"1\" aria-label=\"x\" title=\"t\" role=\"heading\" lang=\"en\" tone=\"warm\" at=\"0.2s\">Hello there</h1><svg viewBox=\"0 0 24 24\" xmlns=\"http://www.w3.org/2000/svg\" fill=\"none\" stroke=\"#111\" stroke-linejoin=\"round\" preserveAspectRatio=\"none\" at=\"1s\"><path d=\"M2 2h20\" pathLength=\"1\" vector-effect=\"none\"/><g clip-path=\"url(#c)\"><circle cx=\"9\" cy=\"9\" r=\"5\" fill-rule=\"evenodd\"/></g><clipPath id=\"c\"><rect width=\"20\" height=\"20\"/></clipPath></svg><script>document.querySelector('h1').getAttribute(\"mood\")</script><p mood=\"calm\">Two</p>";
    let (_, text) = check("h1[tone=\"warm\"] { color: #a33 }", quiet);
    assert!(!text.contains("does nothing") && !text.contains("can't be read"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_error_is_only_what_a_viewer_really_misses() {
    let d = temp("misses");
    let f = d.join("f.html");
    let told = |ball: &str| {
        std::fs::write(&f, format!("<film width=\"800\" height=\"800\" fps=\"30\"><style>film {{ background: #10204a; color: #ffb030 }} h1 {{ position: absolute; left: 60px; top: 160px; font-size: 110px; white-space: nowrap; z-index: 1 }} svg {{ position: absolute; left: 0px; top: 0px; width: 800px; height: 800px }}</style><scene id=\"a\" duration=\"6s\"><h1>Night mail</h1><svg viewBox=\"0 0 800 800\" style=\"z-index: 0\"><rect id=\"van\" x=\"{ball}\" y=\"120\" width=\"560\" height=\"200\" fill=\"#ffb030\"/></svg></scene></film>")).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        text.lines().find(|l| l.contains(" covered ") && l.contains("Night mail")).unwrap_or_else(|| panic!("{text}")).to_string()
    };
    assert!(told("{-700 + 700 * clamp((t - 3) * 4, 0, 1) + 900 * clamp((t - 4.2) * 4, 0, 1)}").starts_with("warning"), "read before it was covered");
    assert!(told("{60 + 900 * clamp((t - 1.6) * 4, 0, 1)}").starts_with("error"), "hidden for longer than reading takes when it comes");
    let front = |at: &str, until: &str| {
        std::fs::write(&f, format!("<film width=\"800\" height=\"800\" fps=\"30\"><style>film {{ background: #10204a; color: #ffb030 }} h1 {{ position: absolute; left: 60px; top: 160px; font-size: 110px; white-space: nowrap }} .van {{ position: absolute; left: 40px; top: 120px; width: 700px; height: 200px; background: #30a060 }}</style><scene id=\"a\" duration=\"6s\"><h1>Night mail</h1><div class=\"van\" at=\"{at}\" until=\"{until}\" style=\"animation: fade 0.1s\"></div></scene></film>")).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        text.lines().find(|l| l.contains("is covered by .van")).unwrap_or_else(|| panic!("{text}")).to_string()
    };
    let read = front("3s", "4.2s");
    assert!(read.starts_with("warning") && read.contains("Clear for 4.9 of 6.0 s, reading needs 0.8"), "{read}");
    assert!(front("0s", "3s").starts_with("error"));
    let sky = |attrs: &str| {
        std::fs::write(&f, format!("<film width=\"800\" height=\"800\" fps=\"30\"><style>film {{ background: #10204a }} h1 {{ position: absolute; left: 60px; top: 160px; font-size: 110px; color: #fff4e0; white-space: nowrap }} svg {{ position: absolute; left: 0px; top: 0px; width: 800px; height: 800px }}</style><scene id=\"a\" duration=\"4s\"><svg viewBox=\"0 0 800 800\"><rect width=\"800\" height=\"800\" fill=\"#ffe9c0\" {attrs}/></svg><h1>Sunset</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1.contains(" of its letters")
    };
    assert!(!sky("opacity=\"{1 - clamp((t - 1) / 2, 0, 1)}\""), "a sky that fades is the ground of the words");
    assert!(sky("y=\"{800 * clamp((t - 1) / 2, 0, 1)}\""), "a sheet that moves away is none");
    let leave = |leave: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><scene duration=\"6s\"><p>Hello</p><h1 at=\"2.4s\" until=\"4.6s\" style=\"animation: rise 0.45s, leave 0.35s {leave}\">One</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = leave("1.85s");
    assert!(text.contains("is never visible. It leaves at 1.85 s, before it comes at 2.4 s. The time of leave counts from the start of the scene: write leave 0.35s 4.25s"), "{text}");
    assert!(!leave("4.25s").contains("never visible"));
    let late = "<svg viewBox=\"0 0 400 400\"><text x=\"40\" y=\"{Y}\" font-size=\"60\">12,400</text><text x=\"40\" y=\"{Y}\" font-size=\"60\">98 dogs</text></svg>";
    let overlap = |y: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene id=\"a\" duration=\"2s\">{}</scene></film>", late.replace("{Y}", y))).unwrap();
        run(&["check", f.to_str().unwrap()]).1.contains("are on top of each other")
    };
    assert!(overlap("200") && !overlap("700"), "words that wait outside the frame are on top of nothing");
    let cards = |second: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene id=\"a\" duration=\"2s\"><svg viewBox=\"0 0 400 400\"><text x=\"40\" y=\"200\" font-size=\"60\">Artist</text><text x=\"900\" y=\"200\" font-size=\"60\">{second}</text></svg></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1.contains("is outside the film all the time")
    };
    assert!(cards("Writer") && !cards("Artist"), "a copy outside the frame of words that are seen is no loss");
    std::fs::write(d.join("brief.md"), "# Brief\n\n- **Brand:** Loafly.\n- **Words, in order:** \"How Loafly works\" / \"Pick your loaf\" / \"Choose your days\" / \"Wake up to warm bread\"\n").unwrap();
    let brief = |words: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><scene duration=\"4s\">{words}</scene></film>")).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        text.lines().find(|l| l.contains("\"Choose your days\" is never on screen")).unwrap_or_else(|| panic!("{text}")).to_string()
    };
    assert!(brief("<h1>How Loafly works</h1>").starts_with("error"), "its words are forgotten");
    assert!(brief("<h1>How Loafly works</h1><p>Choose your loaf</p><p>Pick your days</p><p>Wake to warm bread</p>").starts_with("warning"), "its words were written anew");
    assert!(brief("<h1>How Loafly works</h1><p>Pick your loaf</p><p>Wake up to warm bread</p>").starts_with("error"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_thing_that_passes_over_words_is_told_with_time_share_and_a_tried_cure() {
    let d = temp("passes");
    let f = d.join("f.html");
    let name = f.to_str().unwrap();
    let film = |ball: &str, order: i32, more: &str| format!(r##"<film width="800" height="800" fps="30"><style>film {{ background: #10204a; color: #ffb030 }} h1 {{ position: absolute; left: 60px; top: 160px; font-size: 110px; white-space: nowrap; z-index: {order} }} @keyframes fall {{ from {{ transform: translateY(0px) }} to {{ transform: translateY(700px) }} }} svg {{ position: absolute; left: 0px; top: 0px; width: 800px; height: 800px }}</style><scene id="a" duration="5s"><svg viewBox="0 0 800 800"><circle id="ball" cx="300" cy="-60" r="60" fill="{ball}" style="animation: fall 1.2s linear 0.4s both"/></svg><h1>Night mail</h1>{more}</scene></film>"##);
    let covered = |text: &str| text.lines().find(|l| l.contains("covered") && l.contains("Night mail")).map(str::to_string);
    std::fs::write(&f, film("#ffb030", 2, "")).unwrap();
    let line = covered(&run(&["check", name]).1).expect("same colour behind the words");
    assert!(line.contains("% of its letters: #ball, passes behind it in nearly their colour") && line.contains("reading needs 0.8"), "{line}");
    let roomy = film("#ffb030", 2, "").replace("Night mail", "Mail").replace("cx=\"300\"", "cx=\"130\"").replace("<circle id", "<rect id=\"sea\" x=\"60\" y=\"400\" width=\"680\" height=\"360\" fill=\"#2f6fb0\"/><circle id");
    std::fs::write(&f, roomy).unwrap();
    let (_, why) = run(&["why", name, "covered"]);
    assert!(why.contains("crossed by") && why.contains("#ball") && why.contains("tried: it goes, nothing new"), "{why}");
    std::fs::write(&f, film("#1c3a80", 2, "")).unwrap();
    assert_eq!(covered(&run(&["check", name]).1), None, "a dark ball behind light words takes nothing away");
    std::fs::write(&f, film("#1c3a80", -1, "").replace("z-index: -1", "z-index: 0").replace("<svg ", "<svg style=\"z-index: 3\" ")).unwrap();
    let line = covered(&run(&["check", name]).1).expect("in front of the words");
    assert!(line.contains("#ball, passes in front of it"), "{line}");
    let mark = r##"<svg viewBox="0 0 800 800" style="z-index: 4"><path d="M60 230H640" stroke="#e03030" stroke-width="16" fill="none" style="animation: draw 0.4s linear 3s both"/></svg>"##;
    std::fs::write(&f, film("#1c3a80", 2, mark)).unwrap();
    assert_eq!(covered(&run(&["check", name]).1), None, "a line drawn through words that stays is a mark");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_handover_keeps_place_size_turn_and_speed() {
    let d = temp("handover");
    let f = d.join("f.html");
    let flat = |id: &str, at: &str, r: u32, more: &str| format!("<svg viewBox=\"0 0 480 270\" style=\"position: absolute; inset: 0px\"><g id=\"{id}\" {more} transform=\"{at}\"><rect x=\"-{r}\" y=\"-{r}\" width=\"{0}\" height=\"{0}\" fill=\"#e4231f\"/></g></svg>", r * 2);
    let solid = |id: &str, pos: &str, turn: &str, more: &str| format!("<world light=\"soft\" background=\"#ffffff\" fov=\"30\" camera=\"0 1 9\" look=\"0 1 0\" style=\"position: absolute; inset: 0px\"><mesh id=\"{id}\" {more} shape=\"box\" size=\"1\" pos=\"{pos}\" turn=\"0 0 {turn}\" color=\"#e4231f\"/></world>");
    let old = [flat("a", "translate({120 + 150*t} {90 + 30*t}) rotate({50*t})", 30, ""), solid("a", "{-1.6 + 1.6*t} {1.5 - 0.3*t} 0", "{-50*t}", "")];
    let new = [flat("b", "translate(330 180)", 42, "join=\"#a\""), solid("b", "1.4 0.6 0", "0", "join=\"#a\"")];
    for (i, a) in old.iter().enumerate() {
        for (j, b) in new.iter().enumerate() {
            let film = |b: &str| std::fs::write(&f, format!("<film width=\"480\" height=\"270\" fps=\"30\"><style>film {{ background: #ffffff }}</style><scene duration=\"1s\" style=\"padding: 0px\">{a}</scene><scene duration=\"1.5s\" style=\"padding: 0px\">{b}</scene></film>")).unwrap();
            film(b);
            let (code, text) = run(&["motion", f.to_str().unwrap()]);
            let line = text.lines().find(|l| l.contains("cut at 1.0 s: carries #a as #b")).unwrap_or_else(|| panic!("{text}"));
            let halves: Vec<Vec<f64>> = line.split("Before").nth(1).unwrap().split("; after").map(numbers).collect();
            assert!(code == 0 && halves[0].len() == halves[1].len() && halves[0].iter().zip(&halves[1]).all(|(a, b)| (a - b).abs() <= 2.0), "{i} {j}: {line}");
            let middle = |t: f64| {
                let png = d.join("s.png");
                run(&["still", f.to_str().unwrap(), "--at", &format!("{t:.4}"), "-o", png.to_str().unwrap(), "--big"]);
                let img = image::open(&png).unwrap().to_rgb8();
                let red: Vec<(f64, f64)> = img.enumerate_pixels().filter(|(_, _, p)| p.0[0] > 110 && (p.0[1] as f64) < p.0[0] as f64 * 0.5).map(|(x, y, _)| (x as f64, y as f64)).collect();
                let n = red.len() as f64;
                (red.iter().map(|p| p.0).sum::<f64>() / n, red.iter().map(|p| p.1).sum::<f64>() / n)
            };
            let at: Vec<(f64, f64)> = [28.0, 29.0, 30.0, 31.0].iter().map(|k| middle(k / 30.0 + 0.0005)).collect();
            let steps: Vec<f64> = at.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).collect();
            assert!(steps[0] > 2.0 && steps.iter().all(|s| (s - steps[0]).abs() < 1.0), "{i} {j}: {steps:?}");
            film(&b.replace("join=\"#a\"", ""));
            let text = run(&["motion", f.to_str().unwrap()]).1;
            assert!(text.contains("nothing carried. Before #a at") && text.contains("join=\"#a\" on #b would carry it"), "{text}");
        }
    }
    std::fs::write(&f, "<film width=\"480\" height=\"270\"><scene duration=\"1s\"><div id=\"a\" style=\"width: 80px; height: 80px; background: #f00\"></div></scene><scene duration=\"1s\"><div at=\"0.4s\" join=\"#a\" style=\"width: 80px; height: 80px; background: #f00\"></div></scene></film>").unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("it is not there in the first frame of its scene"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_scene_that_grows_out_of_a_moving_thing_goes_on_with_its_speed() {
    let d = temp("growspeed");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"480\" height=\"270\" fps=\"30\"><style>@keyframes go { from { transform: translateX(0px) } to { transform: translateX(200px) } }</style><scene duration=\"1.4s\" style=\"padding: 0px\"><div id=\"a\" style=\"position: absolute; left: 60px; top: 100px; width: 60px; height: 60px; background: #f00; animation: go 1.4s linear both\"></div></scene><scene duration=\"2s\" enter=\"grow #a 0.6s\" style=\"background: #00f\"></scene></film>").unwrap();
    let text = run(&["motion", f.to_str().unwrap()]).1;
    assert!(text.contains("carries #a: this scene grows out of it and goes on at its 4.8 px a frame"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

fn painted(f: &std::path::Path, t: f64, is: impl Fn(&[u8; 3]) -> bool) -> (f64, f64, f64) {
    let png = f.with_file_name("s.png");
    let (code, said) = run(&["still", f.to_str().unwrap(), "--at", &format!("{t:.4}"), "-o", png.to_str().unwrap(), "--big"]);
    assert!(code == 0, "{said}");
    let img = image::open(&png).unwrap().to_rgb8();
    let all: Vec<(f64, f64)> = img.enumerate_pixels().filter(|p| is(&p.2.0)).map(|(x, y, _)| (x as f64, y as f64)).collect();
    let n = all.len() as f64;
    (n, all.iter().map(|p| p.0).sum::<f64>() / n.max(1.0), all.iter().map(|p| p.1).sum::<f64>() / n.max(1.0))
}

#[test]
fn one_body_turns_into_another_on_the_way() {
    let d = temp("bodies");
    let f = d.join("f.html");
    let world = |more: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"180\" fps=\"30\"><scene duration=\"3s\" style=\"padding: 0px\"><world light=\"soft\" background=\"#ffffff\" fov=\"30\" camera=\"0 1 8\" look=\"0 1 0\" shadows=\"off\" style=\"position: absolute; inset: 0px\"><mesh id=\"ball\" shape=\"sphere\" size=\"1.4\" pos=\"{{-1.4 + 0.9*t}} 1 0\" color=\"#e4231f\"/><group id=\"tower\" pos=\"{{0.2 + 0.4*t}} 0 0\"><mesh shape=\"box\" size=\"0.7 2 0.7\" pos=\"0 1 0\" color=\"#1f5fe4\"/></group>{more}</world></scene></film>")).unwrap();
    world("<morph on=\"ball\" to=\"tower\" at=\"1s\" over=\"1s\"/>");
    let red = |c: &[u8; 3]| c[0] > 110 && (c[2] as f64) < c[0] as f64 * 0.6;
    let blue = |c: &[u8; 3]| c[2] > 90 && (c[0] as f64) < c[2] as f64 * 0.6;
    let mixed = |c: &[u8; 3]| !red(c) && !blue(c) && c[1] < 110 && c[0] > 60 && c[2] > 60;
    let both = |c: &[u8; 3]| red(c) || blue(c) || mixed(c);
    let of = |t: f64| (painted(&f, t, red).0, painted(&f, t, blue).0);
    let (a, m, z) = (of(0.9), of(1.5), of(2.1));
    assert!(a.0 > 500.0 && a.1 < 20.0 && m.0 < 150.0 && m.1 < 150.0 && painted(&f, 1.5, mixed).0 > 500.0 && z.0 < 20.0 && z.1 > 500.0, "{a:?} {m:?} {z:?}");
    let at: Vec<f64> = [28.0, 29.0, 30.0, 31.0].iter().map(|k| painted(&f, k / 30.0 + 0.0005, both).1).collect();
    let steps: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(steps[0] > 0.8 && steps.iter().all(|s| (s - steps[0]).abs() < 0.5), "{steps:?}");
    let text = run(&["motion", f.to_str().unwrap()]).1;
    assert!(text.contains("1.0\u{2013}2.0 s  #ball turns into #tower"), "{text}");
    let look = run(&["look", f.to_str().unwrap(), "-o", d.join("look.png").to_str().unwrap()]).1;
    assert!(look.contains("#ball turns into #tower, halfway") && !look.contains("is gone"), "{look}");
    world("<morph on=\"ball\" to=\"cup\" at=\"1s\"/>");
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("to=\"cup\" is not in this world. It has #ball, #tower"), "{text}");
    world("<coat on=\"ball\" at=\"1s\"/>");
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("<coat> needs color or surface"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_second_material_spreads_over_a_body() {
    let d = temp("coat");
    let f = d.join("f.html");
    let world = |more: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"180\" fps=\"30\"><scene duration=\"3s\" style=\"padding: 0px\"><world light=\"soft\" background=\"#ffffff\" fov=\"30\" camera=\"0 1 8\" look=\"0 1 0\" shadows=\"off\" style=\"position: absolute; inset: 0px\"><group id=\"pair\"><mesh shape=\"box\" size=\"1 2 1\" pos=\"-0.8 1 0\" color=\"#e4231f\"/><mesh shape=\"sphere\" size=\"1.4\" pos=\"0.9 1 0\" color=\"#e4231f\"/></group><coat on=\"pair\" color=\"#1f5fe4\" at=\"1s\" over=\"1s\" {more}/></world></scene></film>")).unwrap();
    let blue = |c: &[u8; 3]| c[2] > 90 && (c[0] as f64) < c[2] as f64 * 0.6;
    world("");
    let up: Vec<(f64, f64, f64)> = [0.9, 1.4, 1.6, 2.1].iter().map(|t| painted(&f, *t, blue)).collect();
    assert!(up[0].0 < 10.0 && up[1].0 > 100.0 && up[2].0 > up[1].0 * 1.3 && up[3].0 > up[2].0 * 1.3 && up[1].2 > up[3].2 + 10.0, "{up:?}");
    world("way=\"right\" ragged=\"0\"");
    let side = painted(&f, 1.4, blue);
    assert!(side.0 > 100.0 && side.1 < up[3].1 - 10.0, "{side:?} {up:?}");
    world("point=\"0.9 1 0.7\" edge=\"#ffe9a0\"");
    let spot = painted(&f, 1.3, blue);
    assert!(spot.0 > 20.0 && spot.1 > up[3].1 + 10.0, "{spot:?} {up:?}");
    let text = run(&["motion", f.to_str().unwrap()]).1;
    assert!(text.contains("1.0\u{2013}2.0 s  #pair is covered with #1f5fe4 from the point 0.9 1 0.7 on it"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_scene_eats_outwards_from_a_thing_in_blocks() {
    let d = temp("cells");
    let f = d.join("f.html");
    let film = |enter: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"180\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; background: #ffffff\"><div id=\"a\" style=\"position: absolute; left: 40px; top: 60px; width: 40px; height: 40px; background: #ff0000\"></div></scene><scene duration=\"1.5s\" enter=\"{enter}\" style=\"background: #0000ff\"></scene></film>")).unwrap();
    film("cells #a 0.5s");
    let blue = |c: &[u8; 3]| c[2] > 200 && c[0] < 60;
    let all: Vec<(f64, f64, f64)> = [0.62, 0.75, 0.88, 1.02].iter().map(|t| painted(&f, *t, blue)).collect();
    assert!(all[0].1 < 110.0 && all.windows(2).all(|w| w[1].0 > w[0].0 * 1.1) && all[3].0 > 320.0 * 180.0 * 0.98, "{all:?}");
    assert!(run(&["motion", f.to_str().unwrap()]).1.contains("carries #a: this scene eats outwards from it in blocks"));
    film("cells");
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("cells #ball"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_thing_that_becomes_another_keeps_its_speed() {
    let d = temp("becomespeed");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"480\" height=\"270\" fps=\"30\"><style>@keyframes go { from { transform: translateX(0px) } to { transform: translateX(240px) } }</style><scene duration=\"3s\" style=\"padding: 0px; background: #ffffff\"><div id=\"a\" style=\"position: absolute; left: 20px; top: 60px; width: 60px; height: 60px; background: #ff0000; animation: go 2s linear both\"></div><div id=\"b\" becomes=\"#a\" at=\"1s\" time=\"0.8s\" style=\"position: absolute; left: 300px; top: 150px; width: 100px; height: 80px; background: #ff0000\"></div></scene></film>").unwrap();
    let red = |c: &[u8; 3]| c[0] > 200 && c[1] < 60;
    let at: Vec<f64> = (28..34).map(|k| painted(&f, k as f64 / 30.0 + 0.0005, red).1).collect();
    let steps: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!((steps[0] - 4.0).abs() < 0.3 && steps.iter().all(|s| (3.0..6.0).contains(s)), "{steps:?}");
    let end = painted(&f, 2.5, red);
    assert!((end.1 - 349.5).abs() < 1.0 && (end.2 - 189.5).abs() < 1.0, "{end:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_draft_carries_its_object_into_the_close() {
    let d = temp("startcarry");
    std::fs::write(d.join("brief.md"), "# Brief\n\n## 1. Bean Bar (coffee)\n- **Shape:** Square (1080x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Fresh cup\" / \"Every morning\" / \"Bean Bar\"\n- **Mood:** Warm\n- **Colours:** cream (#F5E6C4), brown (#3b2314), red (#D9412B)\n- **What is seen and moves:** A coffee cup slides in from the left and steam rises from it.\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "brief.md"]).current_dir(&d).output().unwrap();
    let film = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "html")).unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&out.stdout)));
    let text = run(&["motion", film.to_str().unwrap()]).1;
    assert!(text.contains("What each cut carries (1 of 1)"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_change_of_a_thing_is_told_with_its_place_and_judged() {
    let d = temp("changes");
    let f = d.join("f.html");
    let film = |more: &str, at: &str| format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"4s\"><world light=\"soft\" background=\"#ffffff\" style=\"position: absolute; inset: 0px\"><mesh id=\"a\" shape=\"box\" size=\"1\" pos=\"-0.5 0.5 0\" color=\"#d02020\"/><mesh id=\"b\" shape=\"sphere\" size=\"1\" pos=\"0.5 0.5 0\" color=\"#2020d0\"/><mesh id=\"far\" shape=\"box\" size=\"1\" pos=\"40 0.5 0\"/><mesh id=\"dot\" shape=\"box\" size=\"0.03\" pos=\"0 1.4 0\"/>{more}<shot on=\"{at}\"/></world></scene></film>");
    let check = |more: &str, at: &str| {
        std::fs::write(&f, film(more, at)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    for (more, want) in [
        ("<morph on=\"a\" to=\"b\" at=\"9s\"/>", "it starts at 9 s, but its scene ends at 4 s"),
        ("<morph on=\"a\" to=\"b\" at=\"3.5s\" over=\"1s\"/>", "it is never finished. Start it at 3 s or earlier"),
        ("<coat on=\"far\" color=\"#20d020\" at=\"1s\"/>", "of #far is in the picture at 1 s"),
        ("<coat on=\"dot\" color=\"#20d020\" at=\"1s\"/>", "too small to see it change"),
        ("<mesh id=\"c\" shape=\"box\" size=\"1\" pos=\"0 0.5 1\" from=\"3s\"/><morph on=\"c\" to=\"b\" at=\"1s\" over=\"0.5s\"/>", "#c is not there at 1 s"),
        ("<mesh id=\"c\" shape=\"box\" size=\"1\" pos=\"0 0.5 1\"/><morph on=\"a\" to=\"b\" at=\"1s\" over=\"1s\"/><morph on=\"b\" to=\"c\" at=\"1.5s\" over=\"1s\"/>", "still runs until 2 s"),
    ] {
        let text = check(more, "a b");
        assert!(text.contains("change") && text.contains(want), "{want}: {text}");
    }
    let text = check("<thing name=\"desk-lamp\" id=\"lamp\" pos=\"-0.5 0 1\" scale=\"0.7\"/><thing name=\"light-bulb\" id=\"bulb\" pos=\"0.5 0 1\" scale=\"0.7\"/><morph on=\"lamp\" to=\"bulb\" at=\"1s\"/>", "a b");
    assert!(text.contains("it falls into") && text.contains("join=\"#lamp\""), "{text}");
    let text = check("<morph on=\"a\" to=\"b\" at=\"1s\" over=\"1s\"/><coat on=\"b\" color=\"#20d020\" at=\"2.5s\" over=\"1s\"/>", "a b");
    assert!(text.contains("0 errors") && !text.contains("warning change"), "{text}");
    let motion = run(&["motion", f.to_str().unwrap()]).1;
    let line = motion.lines().find(|l| l.contains("#a turns into #b")).unwrap_or_else(|| panic!("{motion}"));
    let n = numbers(line);
    assert!(line.contains("1.0–2.0 s") && line.contains(", from ") && n[2] < 160.0 && motion.contains("#b is covered with #20d020"), "{line} {motion}");
    let facts = run(&["facts", f.to_str().unwrap(), "--at", "1.5"]).1;
    assert!(facts.contains("#a turns into #b: 50% done, now at "), "{facts}");
    assert!(!run(&["facts", f.to_str().unwrap(), "--at", "0.5"]).1.contains("% done"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_change_is_shown_halfway_and_a_broken_outline_is_named() {
    let d = temp("halfway");
    let f = d.join("f.html");
    let film = |to: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"6s\" style=\"padding: 0px\"><svg viewBox=\"0 0 320 320\" style=\"position: absolute; inset: 0px\"><path id=\"box\" d=\"M60 60L260 60L260 260L60 260Z\" morph=\"{to}\" at=\"2s\" each=\"1s\" fill=\"#c03020\"/></svg></scene></film>")).unwrap();
    film("M160 40L280 160L160 280L40 160Z");
    let calm = run(&["check", f.to_str().unwrap()]).1;
    assert!(!calm.contains("looks broken there"), "{calm}");
    film("M260 260L60 260L60 60L260 60Z");
    let bad = run(&["check", f.to_str().unwrap()]).1;
    assert!(bad.contains("#box shrinks to") && bad.contains("Start both paths at the same corner"), "{bad}");
    let line = std::fs::read_to_string(&f).unwrap().replace("fill=\"#c03020\"", "fill=\"none\" stroke=\"#c03020\" stroke-width=\"8\"");
    let filled = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, line).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("looks broken there"));
    std::fs::write(&f, filled).unwrap();
    let look = run(&["look", f.to_str().unwrap(), "-o", d.join("look.png").to_str().unwrap()]).1;
    assert!(look.contains("#box is halfway to its next shape"), "{look}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_round_thing_has_the_same_sides_in_the_whole_film_in_parts_and_from_a_pack() {
    let d = temp("grain");
    let film = r##"<film width="320" height="320" fps="10"><scene duration="3s" style="padding:0px"><world light="day" camera="0 1.2 6" look="0 1 0" style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#b98a5a"/><mesh shape="sphere" size="0.3" pos="0.3 1 {t < 2 ? 0 : (t-2)*4.6}" color="#e4572e" shine="0.8"/><mesh shape="capsule" size="0.08 0.7 0.08" pos="-0.8 1 {t}" color="#9ec3dd"/><mesh shape="cone" size="0.3" pos="1 0.4 0" turn="{t*20} 0 0" color="#2f6fed"/></world></scene></film>"##;
    let frames = |o: &std::path::Path| {
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i", o.to_str().unwrap(), "-map", "0:v", "-f", "framemd5", "-"]).output().unwrap().stdout;
        String::from_utf8(raw).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect::<Vec<_>>()
    };
    let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
    let way = [("PF_DRAW", "processor")];
    let homes = ["whole", "parts", "farm"].map(|n| d.join(n));
    for h in &homes {
        std::fs::create_dir_all(h).unwrap();
        std::fs::write(h.join("f.html"), film).unwrap();
    }
    let [whole, parts, farm] = &homes;
    let base = |h: &std::path::Path| ["render".to_string(), s(&h.join("f.html")), "-o".into(), s(&h.join("o.mp4"))];
    let go = |a: &[String]| {
        let (code, text) = with(&a.iter().map(String::as_str).collect::<Vec<_>>(), &way);
        assert_eq!(code, 0, "{text}");
    };
    go(&base(whole));
    let first = frames(&whole.join("o.mp4"));
    assert_eq!(first.len(), 30);
    for p in ["3/3", "1/3", "2/3"] {
        go(&[&base(parts)[..], &["--part".into(), p.into()]].concat());
    }
    go(&base(parts));
    assert_eq!(frames(&parts.join("o.mp4")), first);
    let pack = farm.join("f.pack");
    go(&["pack".into(), s(&farm.join("f.html")), "-o".into(), s(&pack)]);
    let pieces: Vec<String> = ["1/2", "2/2"].iter().enumerate().map(|(i, p)| {
        let o = s(&farm.join(format!("{i}.part")));
        go(&["part".into(), s(&pack), "--part".into(), p.to_string(), "-o".into(), o.clone()]);
        o
    }).collect();
    go(&[vec!["join".into(), s(&pack)], pieces, vec!["-o".into(), s(&farm.join("o.mp4"))]].concat());
    assert_eq!(frames(&farm.join("o.mp4")), first);
    let (still, shot) = (whole.join("a.png"), whole.join("b.png"));
    go(&["still".into(), s(&whole.join("f.html")), "--at".into(), "0.5".into(), "--big".into(), "-o".into(), s(&still)]);
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-i", &s(&whole.join("o.mp4")), "-vf", "select=eq(n\\,5)", "-frames:v", "1", &s(&shot)]).status().unwrap().success());
    let [a, b] = [still, shot].map(|p| image::open(p).unwrap().to_rgb8());
    let off = a.as_raw().iter().zip(b.as_raw()).map(|(x, y)| x.abs_diff(*y) as f64).sum::<f64>() / a.as_raw().len() as f64;
    assert!(a.dimensions() == b.dimensions() && off < 2.5, "{off}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_invented_english_voice_says_prices_in_words_and_the_captions_keep_digits() {
    let store = std::env::var_os("PF_STORE").map(std::path::PathBuf::from).unwrap_or_default();
    if !store.join("voice/voices/tried").exists() || !store.join("voice/hearing/tried").exists() {
        eprintln!("skipped: run postyframes fetch voice en with PF_STORE set to try it");
        return;
    }
    let d = temp("priceen");
    let f = d.join("f.html");
    std::fs::write(&f, spoken_film("", "<voice speaker=\"gb-woman\">Only $49.90 a month, from 9:30 am.</voice>", "$49.90")).unwrap();
    let (code, text) = at_home(&["check", f.to_str().unwrap()], &store, None);
    assert!(code < 2 && text.contains("Credits this film owes") && !text.contains("voice-words") && !text.contains("does not say"), "{text}");
    let words = std::fs::read_dir(d.join(".postyframes/voice")).unwrap().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "json")).unwrap();
    assert!(std::fs::read_to_string(words).unwrap().contains("forty-nine"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_halt_inside_a_phrase_is_shortened_and_the_word_times_follow() {
    let python = std::env::var_os("PF_STORE").map(|s| std::path::PathBuf::from(s).join("voice/hearing/env/bin/python")).unwrap_or_default();
    if !python.exists() {
        eprintln!("skipped: run postyframes fetch voice en with PF_STORE set to try it");
        return;
    }
    let d = temp("halts");
    tones(&d, &[("a.wav", "aevalsrc='0.4*sin(1300*t)*(between(t,0.1,1)+between(t,1.5,1.9)+between(t,2.5,3.4))':d=3.6:s=24000")]);
    let code = r#"
import sys, json, subprocess, numpy as np
head = open("tools/hear.py", encoding="utf-8").read().split("for line in sys.stdin")[0].replace("os.dup2(2, 1)", "")
exec(head)
path = sys.argv[1]
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", "16000", "-"], capture_output=True).stdout
sound = np.frombuffer(raw, dtype=np.float32)
words = [["No", 0.1, 0.5], ["queue.", 0.5, 1.0], ["Ready", 1.5, 1.9], ["to", 2.5, 2.7], ["ride?", 2.7, 3.4]]
cuts = halts(words, sound)
less = mended(path, words, cuts)
print(json.dumps([len(cuts), less, words]))
"#;
    let o = Command::new(&python).args(["-c", code]).arg(d.join("a.wav")).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stderr)));
    let less = v[1].as_f64().unwrap();
    assert!(v[0] == 1 && (less - 0.52).abs() < 0.04, "{v}");
    assert!((v[2][3][1].as_f64().unwrap() - (2.5 - less)).abs() < 0.001 && v[2][2][1] == 1.5, "{v}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_follow_the_path_of_a_text_path() {
    let d = temp("textpath");
    let (f, p) = (d.join("f.html"), d.join("p.png"));
    let ink = |way: &str, text: &str, more: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><style>film {{ background: #fff }}</style><scene duration=\"1s\" style=\"padding: 0\"><svg viewBox=\"0 0 400 400\" style=\"position: absolute; inset: 0\"><defs>{way}</defs><text font-size=\"40\" fill=\"#000\" {more}>{text}</text></svg></scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let img = image::open(&p).unwrap().to_luma8();
        let on: Vec<(u32, u32)> = img.enumerate_pixels().filter(|x| x.2.0[0] < 128).map(|x| (x.0, x.1)).collect();
        let edge = |v: Vec<u32>| (*v.iter().min().unwrap_or(&0), *v.iter().max().unwrap_or(&0));
        (edge(on.iter().map(|p| p.0).collect()), edge(on.iter().map(|p| p.1).collect()))
    };
    let flat = ink("", "HHHH", "x=\"100\" y=\"200\"");
    let level = ink("<path id=\"w\" d=\"M0 200H400\"/>", "<textPath href=\"#w\" startOffset=\"25%\">HHHH</textPath>", "");
    assert!(flat.0.0.abs_diff(level.0.0) <= 1 && flat.0.1.abs_diff(level.0.1) <= 1 && flat.1.0.abs_diff(level.1.0) <= 1 && flat.1.1.abs_diff(level.1.1) <= 1, "{flat:?} {level:?}");
    let down = ink("<path id=\"w\" d=\"M200 0V400\"/>", "<textPath href=\"#w\" startOffset=\"200\" text-anchor=\"middle\">HHHH</textPath>", "");
    assert!(down.1.0.abs_diff(400 - down.1.1) <= 6 && down.0.0 >= 199 && down.0.1 <= 232, "{down:?}");
    let ring = ink("<circle id=\"w\" cx=\"200\" cy=\"200\" r=\"100\"/>", "<textPath href=\"#w\" startOffset=\"75%\">HH</textPath>", "text-anchor=\"middle\"");
    assert!(ring.0.0.abs_diff(400 - ring.0.1) <= 6 && ring.1.1 <= 112 && ring.1.0 >= 65, "{ring:?}");
    let check = |text: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><style>film {{ background: #fff }}</style><scene duration=\"1s\"><svg viewBox=\"0 0 400 400\"><path id=\"w\" d=\"M0 200H200\" fill=\"none\"/><text font-size=\"40\">{text}</text></svg></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    let (code, text) = check("<textPath href=\"#none\">Hello</textPath>");
    assert!(code == 0 && text.contains("<textPath> needs href=\"#id\" of a <path> in this film. \"none\" was not found"), "{text}");
    let (_, text) = check("<textPath href=\"#w\">Hello along the way</textPath>");
    assert!(text.contains("long and its path has room for 200, so \"") && text.contains("is not drawn. font-size=\""), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn moving_3d_objects_with_no_id_are_named_with_their_line() {
    let dir = temp("unnamed");
    let file = dir.join("f.html");
    let film = |top: &str| format!("<film width=\"320\" height=\"180\" fps=\"10\">{top}<scene duration=\"2s\" style=\"padding: 0\"><world light=\"day\" camera=\"0 1.5 6\" look=\"0 0.8 0\" style=\"position: absolute; inset: 0\">\n<mesh shape=\"plane\" size=\"20 1 20\" color=\"#8a8\"/>\n<thing name=\"kettle\" pos=\"{{-2 + t}} 0 0\"/>\n<mesh shape=\"sphere\" size=\"0.5\" pos=\"1 0.5 0\" color=\"#e4572e\"/>\n<group pos=\"{{2 - t}} 0 1\">\n<mesh shape=\"box\" size=\"0.4\" color=\"#36c\"/>\n<mesh shape=\"box\" size=\"0.3\" pos=\"0 0.4 0\" color=\"#c63\"/></group>\n</world></scene></film>");
    let motion = |top: &str| {
        std::fs::write(&file, film(top)).unwrap();
        run(&["motion", file.to_str().unwrap()]).1
    };
    let kept = || {
        let mut all: Vec<_> = std::fs::read_dir(dir.join(".postyframes")).map(|d| d.flatten().map(|f| f.file_name()).collect()).unwrap_or_default();
        all.sort();
        all
    };
    let text = motion("");
    let told = |text: &str, start: &str| text.lines().any(|l| l.trim_start().starts_with(start) && l.contains("travels 0.0"));
    assert!(told(&text, "<thing name=\"kettle\"> line 3 ") && told(&text, "<group> line 5 "), "{text}");
    assert!(!text.contains("<mesh shape=\"sphere\"> line 4") && !text.contains("<mesh shape=\"box\"> line"), "{text}");
    let before = kept();
    let text = motion("\n\n");
    assert!(told(&text, "<thing name=\"kettle\"> line 5 "), "{text}");
    assert_eq!(before, kept(), "a new line above a world must not make its pictures again");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_logo_with_a_shadow_or_a_missing_font_is_drawn_and_what_differs_is_told() {
    let d = temp("logo-soft");
    let (f, png) = (d.join("f.html"), d.join("a.png"));
    std::fs::write(&f, "<film width=\"400\" height=\"400\"><style>film { background: #fff }</style><scene duration=\"1s\" style=\"padding: 0\"><img src=\"logo.svg\" style=\"position: absolute; left: 0; top: 0; width: 400px\"></scene></film>").unwrap();
    let show = |inner: &str| {
        std::fs::write(d.join("logo.svg"), format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\">\n{inner}</svg>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        (image::open(&png).unwrap().to_rgb8(), run(&["check", f.to_str().unwrap()]).1)
    };
    let shape = "<g filter=\"url(#f)\"><rect x=\"20\" y=\"20\" width=\"20\" height=\"40\" fill=\"#f00\"/><rect x=\"40\" y=\"20\" width=\"20\" height=\"40\" fill=\"#f00\"/></g>";
    let ways = [
        "<filter id=\"f\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feDropShadow dx=\"10\" dy=\"10\" stdDeviation=\"0\" flood-color=\"#00f\" flood-opacity=\"0.5\"/></filter>",
        "<filter id=\"f\" x=\"0\" y=\"0\" width=\"100\" height=\"100\" filterUnits=\"userSpaceOnUse\" color-interpolation-filters=\"sRGB\"><feFlood flood-opacity=\"0\" result=\"BackgroundImageFix\"/><feColorMatrix in=\"SourceAlpha\" type=\"matrix\" values=\"0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0\" result=\"hardAlpha\"/><feOffset dx=\"10\" dy=\"10\"/><feGaussianBlur stdDeviation=\"0\"/><feComposite in2=\"hardAlpha\" operator=\"out\"/><feColorMatrix type=\"matrix\" values=\"0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0.5 0\"/><feBlend mode=\"normal\" in2=\"BackgroundImageFix\" result=\"effect1\"/><feBlend mode=\"normal\" in=\"SourceGraphic\" in2=\"effect1\" result=\"shape\"/></filter>",
        "<filter id=\"f\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feFlood flood-color=\"#00f\" flood-opacity=\"0.5\"/><feComposite in2=\"SourceAlpha\" operator=\"in\"/><feOffset dx=\"10\" dy=\"10\" result=\"s\"/><feMerge><feMergeNode in=\"s\"/><feMergeNode in=\"SourceGraphic\"/></feMerge></filter>",
    ];
    for way in ways {
        let (a, told) = show(&format!("<defs>{way}</defs>{shape}"));
        let near = |x: u32, y: u32, c: [u8; 3]| assert!(a.get_pixel(x, y).0.iter().zip(c).all(|(a, b)| a.abs_diff(b) < 6), "{x},{y}: {:?} is not {c:?}\n{way}", a.get_pixel(x, y));
        near(90, 90, [255, 0, 0]);
        near(170, 200, [255, 0, 0]);
        near(260, 200, [127, 127, 255]);
        near(150, 260, [127, 127, 255]);
        near(90, 260, [255, 255, 255]);
        near(290, 200, [255, 255, 255]);
        assert!(!told.contains(" logo "), "{told}");
    }
    let (a, told) = show(&format!("<defs><filter id=\"f\"><feGaussianBlur stdDeviation=\"3\"/></filter></defs>{shape}"));
    let edge = a.get_pixel(80, 160).0;
    assert!((110..150).contains(&edge[1]) && a.get_pixel(160, 160).0[1] < 6 && !told.contains(" logo "), "{edge:?} {told}");
    let (a, told) = show(&format!("<defs><filter id=\"f\"><feTurbulence/></filter></defs>\n{shape}"));
    assert_eq!(a.get_pixel(160, 160).0, [255, 0, 0]);
    assert!(told.contains("warning logo") && told.contains("logo.svg\", line 3: filter=\"url(#f)\" can't be drawn (<feTurbulence>)") && !told.contains("can't be read"), "{told}");
    let (a, told) = show("<text x=\"10\" y=\"60\" font-size=\"30\" font-family=\"Nowhere Sans, 'Instrument Serif'\">Acme</text>");
    assert!(a.pixels().filter(|p| p.0[0] < 90).count() > 500);
    assert!(told.contains("line 2: \"Acme\" is set in the font \"Nowhere Sans\", which was not found. It is drawn in Instrument Serif") && !told.contains("can't be read"), "{told}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_mark_in_a_story_changes_the_look_and_says_so_when_it_does_not() {
    let d = temp("story-mark");
    let (f, p) = (d.join("f.html"), d.join("p.png"));
    let write = |css: &str, act: &str, class: &str| std::fs::write(&f, format!("<film width=\"600\" height=\"600\"><style>film {{ background: #fff }} .s {{ color: #0000ff; font-size: 60px }} {css}</style><scene duration=\"4s\"><p id=\"b\" class=\"{class}\">Plain words</p><story>at 1s: {act}</story></scene></film>")).unwrap();
    let look = |t: &str| {
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", t, "--big", "-o", p.to_str().unwrap()]).0, 0);
        let img = image::open(&p).unwrap().to_rgb8();
        let of = |c: fn([u8; 3]) -> bool| img.enumerate_pixels().filter(|x| c(x.2.0)).map(|x| x.0).collect::<Vec<u32>>();
        let (blue, red) = (of(|p| p[2] > 200 && p[0] < 60), of(|p| p[0] > 200 && p[2] < 60));
        let all: Vec<u32> = blue.iter().chain(&red).copied().collect();
        (blue.len(), red.len(), all.iter().max().unwrap() - all.iter().min().unwrap())
    };
    write(".done { color: #ff0000; font-size: 90px }", "mark #b done", "s");
    let (a, b) = (look("0.5"), look("3"));
    assert!(a.0 > 500 && a.1 == 0 && b.0 == 0 && b.1 > 500 && b.2 * 2 > a.2 * 27 / 10, "{a:?} {b:?}");
    assert!(run(&["motion", f.to_str().unwrap()]).1.contains("#b becomes \"done\" and changes in"));
    write(".done { color: #ff0000 }", "unmark #b done", "s done");
    let (a, b) = (look("0.5"), look("3"));
    assert!(a.1 > 500 && a.0 == 0 && b.1 == 0 && b.0 > 500, "{a:?} {b:?}");
    write(".done { font-style: italic }", "mark #b done", "s");
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("warning story"));
    write("", "mark #b done", "s");
    assert!(run(&["motion", f.to_str().unwrap()]).1.contains("#b becomes \"done\" and nothing changes"));
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("warning story") && text.contains("no style of .done makes #b look different"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_english_voice_speaks_from_a_very_long_folder_with_foreign_letters() {
    let store = std::env::var_os("PF_STORE").map(std::path::PathBuf::from).unwrap_or_default();
    if !cfg!(unix) || !store.join("voice/english/tried").exists() {
        eprintln!("skipped: run postyframes fetch voice en with PF_STORE set to try it");
        return;
    }
    let d = temp("longstore");
    let far = d.join("my sounds علي 声音").join("b".repeat(120)).join("s".repeat(60));
    std::fs::create_dir_all(far.join("voice")).unwrap();
    let copy = |from: &str, to: &str| {
        std::fs::create_dir_all(far.join(to).parent().unwrap()).unwrap();
        assert!(Command::new("cp").arg(if cfg!(target_os = "macos") { "-Rc" } else { "-R" }).arg(store.join(from)).arg(far.join(to)).status().unwrap().success());
    };
    copy("voice/english", "voice/english");
    copy("models/hub/models--hexgrad--Kokoro-82M", "models/hub/models--hexgrad--Kokoro-82M");
    assert!(far.as_os_str().len() > 200);
    let f = d.join("f.html");
    std::fs::write(&f, spoken_film("", "<voice>Fresh bread by Dewmark, every morning.</voice>", "Dewmark")).unwrap();
    let (code, text) = at_home(&["check", f.to_str().unwrap()], &far, None);
    assert!(code < 2 && text.contains("frames checked") && !text.contains("voice could not"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_first_use_of_a_voice_says_what_comes_how_large_and_where_before_it_loads() {
    if !has_uv() {
        return;
    }
    let d = temp("firstuse");
    let f = d.join("f.html");
    std::fs::write(&f, spoken_film("lang=\"fr\"", "<voice>Radio</voice><captions/>", "Radio")).unwrap();
    let (code, text) = at_home(&["check", f.to_str().unwrap()], &d.join("store"), None);
    let line = text.lines().find(|l| l.starts_with("First use: ")).unwrap_or_else(|| panic!("{text}"));
    for c in ["about 700 MB", "once", "min on a 50 Mbit/s line", d.join("store").to_str().unwrap()] {
        assert!(line.contains(c), "{c} missing in {line}");
    }
    assert!(code == 1 && !text.contains("there are no words to show"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
#[cfg(unix)]
fn a_voice_that_is_being_fetched_tells_how_far_it_is_over_mcp() {
    use std::os::unix::fs::PermissionsExt;
    let d = temp("slowfetch");
    let tools = d.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    std::fs::write(tools.join("uv"), "#!/bin/sh\ncase \"$*\" in *--offline*) echo offline >&2; exit 1;; esac\nmkdir -p \"$UV_CACHE_DIR\"\ndd if=/dev/zero of=\"$UV_CACHE_DIR/part\" bs=1000000 count=7 2>/dev/null\nsleep 14\necho 'dns error' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(tools.join("uv"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let f = d.join("f.html");
    std::fs::write(&f, spoken_film("lang=\"fr\"", "<voice>Radio</voice>", "Radio")).unwrap();
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    let store = d.join("store");
    let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[("PF_ANSWER", "10"), ("PF_BEAT", "1"), ("PATH", &path), ("PF_STORE", store.to_str().unwrap())]);
    let first = said(&host.call("check", serde_json::json!({"film": f})));
    assert!(first.starts_with("Not finished yet: ") && first.contains("7 of about 700 MB are here") && first.contains("again with exactly the same values"), "{first}");
    let (done, _) = host.through("check", serde_json::json!({"film": f}));
    assert!(said(&done).contains("voices(fetch: [fr])") && said(&done).contains("dns error"), "{done}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_reads_a_brief_the_way_people_write_it() {
    let d = temp("people");
    let start = |brief: &str, args: &[&str]| {
        for f in std::fs::read_dir(&d).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "html")) {
            std::fs::remove_file(f.path()).unwrap();
        }
        std::fs::write(d.join("brief.md"), brief).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "brief.md"]).args(args).current_dir(&d).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let film = |name: &str| std::fs::read_to_string(d.join(name)).unwrap();
    let said = start("# Film 1: Tallyfox launch\nSquare, 10 seconds. Colours: #101828, #ff6a3d, #fdf6ec.\nWords, in order:\n- \"Invoices that chase themselves.\"\n- \"Send once.\"\n- \"Tallyfox. Try it free.\"\nMovement: the invoice folds into a paper plane and flies off.\n\n# Film 2: Larder, one number\nVertical 9:16, 12 seconds. Colours: #f4f1e8, #1f3d2b, #e4572e.\nWords, in order:\n- \"Of every 5 bags of food,\"\n- \"Larder. Eat what you buy.\"\nMovement: five bags stand in a row; one drops into the bin.\n\n# Film 3: Oruvo speaker, 3D\nWide 16:9, 6 seconds. Colours: #0b0c10, #f2f2f2, #c9a15a.\nWords, in order:\n- \"Oruvo One\"\n- \"Out in spring.\"\nMovement: the camera travels around a round speaker on a table.\n", &[]);
    assert!(said.starts_with("Read from brief.md: 3 films.\nfilm1.html: \"Tallyfox\", square 1080x1080 (\"square\"), 10 s (\"10 seconds\"), 3 texts, 3 colours. Moves: \"the invoice folds"), "{said}");
    assert!(!said.contains("Assumed") && !said.contains("Not used"), "{said}");
    for (name, size, solid) in [("film1.html", "width=\"1080\" height=\"1080\"", false), ("film2.html", "width=\"1080\" height=\"1920\"", false), ("film3.html", "width=\"1920\" height=\"1080\"", true)] {
        let f = film(name);
        assert!(f.contains(size) && f.contains("<world") == solid && !f.contains("Film "), "{name}: {f}");
        let (_, text) = run(&["check", d.join(name).to_str().unwrap()]);
        assert!(!text.contains("brief [") && !text.contains("left out"), "{text}");
    }
    assert!(film("film1.html").contains("<ending name=\"Tallyfox\" line=\"Try it free.\" font=\"film\" style=\"font-size: 216px\">") && film("film3.html").contains(">Oruvo One</h1>"));
    let said = start("## 1. Alpha\nSquare, 8 seconds.\n- \"First words\"\n- \"Alpha\"\n\n## 2. Beta\n1920 x 1080, ten seconds\n- \"Other words\"\n- \"Beta\"\n", &["--film", "2"]);
    assert!(said.contains("2 films, 1 of them now") && film("film2.html").contains("name=\"Beta\"") && film("film2.html").contains("width=\"1920\"") && !film("film2.html").contains("First words"), "{said}");
    for (line, w, h) in [("Shape: Square.", 1080, 1080), ("Format: 1:1", 1080, 1080), ("9:16", 1080, 1920), ("Size: wide 16:9", 1920, 1080), ("1080x1080", 1080, 1080), ("Format: 1080 × 1350 px", 1080, 1350), ("Landscape video", 1920, 1080), ("Aspect ratio: 4:5", 1080, 1350)] {
        let said = start(&format!("# Nook\n{line}\n10 seconds\n\"Light where you read\"\n\"Nook\"\n"), &[]);
        assert!(film("film.html").contains(&format!("width=\"{w}\" height=\"{h}\"")) && !said.contains("no shape") && !said.contains("no length"), "{line}: {said}");
    }
    for (line, long) in [("Length: 8-10 sec", 10.0), ("Duration: 0:20", 20.0), ("A 15-second film.", 15.0), ("12s", 12.0), ("Runtime: half a day", 10.0)] {
        let said = start(&format!("# Nook\nSquare\n{line}\n\"Light where you read\"\n\"Nook\"\n"), &[]);
        assert!(said.contains(&format!("square 1080x1080 (\"square\"), {long} s")), "{line}: {said}");
        assert_eq!(said.contains("no length is named"), line.contains("half"), "{said}");
    }
    let said = start("# Bento box ad\nEvery 3 seconds a new dish slides into a square box on a wide table. After 5 seconds the lid closes.\nWords: \"Lunch, sorted.\" \"Bento\"\nAudience: office people\n", &[]);
    assert!(said.contains("tall 1080x1920, 10 s, 2 texts") && said.contains("no shape is named") && said.contains("Not used by start, so do it yourself: \"Audience: office people\""), "{said}");
    let said = start("# Larder launch video\n\n## Format\n1:1, 12s\n\n## Copy\n1. Of every 5 bags of food,\n2. one goes in the bin.\n3. Larder. Eat what you buy.\n\n## Visuals\n- Five bags stand in a row\n- one drops into the bin\n", &[]);
    assert!(said.contains("1 film.\nfilm.html: \"Larder\", square 1080x1080 (\"1:1\"), 12 s (\"12s\"), 3 texts") && film("film.html").contains("one goes in the bin."), "{said}");
    let said = start("Make me a 15 second vertical video for our app Pocketplum, navy and orange.\n\nA phone buzzes on a table. Text says \"Rent is due.\" End with \"Pocketplum\" and \"Free on iOS\".\n", &[]);
    assert!(said.contains("tall 1080x1920 (\"vertical\"), 15 s") && said.contains("navy #14213d, orange #f77f00") && !film("film.html").contains("Make me"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_client_that_asks_hears_how_far_a_slow_tool_is() {
    use serde_json::json;
    let d = temp("progress");
    let f = d.join("f.html");
    std::fs::write(&f, DEEP).unwrap();
    let mut host = Host::start(env!("CARGO_BIN_EXE_postyframes"), &["mcp"], &d, &[("PF_ANSWER", "1.2")]);
    let mut ask = |out: &str, meta: serde_json::Value| {
        let id = host.send("tools/call", json!({"name": "render", "arguments": {"film": f, "out": d.join(out)}, "_meta": meta}));
        let mut told = vec![];
        loop {
            let got = host.next();
            if got["id"] == id {
                return told;
            }
            assert!(got["method"] == "notifications/progress" && got["params"]["message"].as_str().is_some_and(|m| !m.is_empty()) && got.get("id").is_none(), "{got}");
            told.push((got["params"]["progressToken"].clone(), got["params"]["progress"].as_f64().unwrap()));
        }
    };
    let told = ask("a.mp4", json!({"progressToken": "abc"}));
    assert!(told.len() >= 2 && told.iter().all(|t| t.0 == "abc") && told.windows(2).all(|w| w[0].1 < w[1].1), "{told:?}");
    assert!(ask("b.mp4", json!({})).is_empty());
    drop(host.pipe);
    let _ = host.program.wait();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn at_that_does_not_hide_is_told_with_line_and_cure() {
    let d = temp("early");
    let f = d.join("f.html");
    let check = |style: &str, more: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><style>film {{ background: #fff }} @keyframes fly {{ from {{ transform: translate(0px,0px) }} to {{ transform: translate(100px,0px) }} }} @keyframes come {{ from {{ transform: translate(-1500px,0px) }} to {{ transform: translate(0px,0px) }} }} @keyframes nod {{ 0% {{ transform: rotate(0deg) }} 50% {{ transform: rotate(9deg) }} 100% {{ transform: rotate(0deg) }} }}</style>\n<scene duration=\"4s\">\n<svg viewBox=\"0 0 100 100\" style=\"width: 900px\">\n<rect id=\"box\" x=\"10\" y=\"10\" width=\"40\" height=\"40\" fill=\"#000\" {more} style=\"{style}\"/></svg></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = check("animation: fly 1s both", "at=\"2s\"");
    assert!(text.contains("at-shows-early [#box] (line 4): at=\"2s\" only starts its animation at 2.0 s, the element is on screen from 0.0 s. To bring it in at 2.0 s: style=\"animation: fade 0.2s both, fly 1s both\""), "{text}");
    for (style, more) in [("animation: fade 0.2s both, fly 1s both", "at=\"2s\""), ("animation: fly 1s 2s both", ""), ("animation: come 1s both", "at=\"2s\""), ("animation: nod 1s both", "at=\"2s\""), ("animation: shake 1s both", "at=\"2s\""), ("animation: pop 1s both", "at=\"2s\""), ("", "at=\"2s\"")] {
        let text = check(style, more);
        assert!(!text.contains("at-shows-early"), "{style}: {text}");
    }
    check("animation: fade 0.2s both, fly 1s both", "at=\"2s\"");
    assert!(!run(&["facts", f.to_str().unwrap(), "--at", "0.2"]).1.contains("#box"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_element_in_the_wrong_place_is_named_with_its_line() {
    let d = temp("wrong-place");
    let f = d.join("f.html");
    let check = |body: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\">\n<scene duration=\"3s\">\n<h1>Hi</h1>\n{body}\n</scene>\n</film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = check("<ending name=\"Hi\">\n<thing name=\"bag\"/></ending>");
    assert!(text.contains("error   element [thing] (line 5): <thing> draws only inside an <svg> or a <world>. Write <svg viewBox=\"0 0 100 100\"><thing name=\"bag\" x=\"50\" y=\"50\" size=\"100\"/></svg>") && !text.contains("<g>"), "{text}");
    let text = check("<mesh shape=\"box\"/>");
    assert!(text.contains("element [mesh] (line 4): <mesh> belongs inside a <world>: <world light=\"soft\"><mesh shape=\"box\"/></world>"), "{text}");
    let text = check("<endin name=\"Hi\"/>");
    assert!(text.contains("(line 4): <endin> is not a known element. Did you mean <ending>?"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn nav_h5_h6_and_address_are_known_blocks() {
    let d = temp("blocks-more");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"2s\">\n<nav>Menu</nav>\n<h5>Opening hours</h5>\n<h6>Monday to Friday</h6>\n<address>12 Mill Lane</address>\n</scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("is not a known element"), "{code} {text}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert_eq!(code, 0, "{facts}");
    let ys: Vec<f64> = ["\"Menu\"", "\"Opening hours\"", "\"Monday to Friday\"", "\"12 Mill Lane\""].iter().map(|w| facts.lines().find(|l| l.contains(w)).and_then(|l| l.split(" y ").nth(1)).and_then(|s| s.split_whitespace().next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or_else(|| panic!("{w}: {facts}"))).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}\n{facts}");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"2s\"><nva>Menu</nva></scene></film>").unwrap();
    let (code, bad) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && bad.contains("<nva> is not a known element"), "{code} {bad}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn font_size_on_an_ending_is_the_size_of_the_name() {
    let d = temp("ending-size");
    let f = d.join("f.html");
    let close = |w: u32, h: u32, more: &str| {
        std::fs::write(&f, format!("<film width=\"{w}\" height=\"{h}\"><style>film {{ background: #101828; color: #fff }}</style><scene id=\"main\" duration=\"2s\"><h1 fit=\"1\">Send</h1></scene><scene id=\"close\" duration=\"3s\"><ending name=\"Tallyfox\" line=\"Try it free.\"{more}><svg viewBox=\"0 0 100 100\" style=\"width: 100%\"><circle cx=\"50\" cy=\"50\" r=\"48\" fill=\"#ff6a3d\"/></svg></ending></scene></film>")).unwrap();
        let check = run(&["check", f.to_str().unwrap()]).1;
        let facts = run(&["facts", f.to_str().unwrap(), "--at", "4.5"]).1;
        let size = |w: &str| facts.lines().find(|l| l.contains(w)).and_then(|l| l.split("text ").nth(1)).and_then(|v| v.split("px").next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or_else(|| panic!("{facts}"));
        (check, size("\"Tallyfox\""), size("\"Try it free.\""))
    };
    assert!(close(1080, 1080, "").0.contains("small-close"));
    let why = run(&["why", f.to_str().unwrap(), "small-close"]).1;
    assert!(why.contains("ending font-size 216px") && why.contains("change 1"), "{why}");
    for (w, h, px) in [(1080, 1080, 216.0), (1080, 1920, 230.0), (1920, 1080, 216.0)] {
        let (check, name, line) = close(w, h, &format!(" style=\"font-size: {px}px\""));
        assert!((name - px).abs() < px * 0.06 && line < name * 0.6, "{w}x{h}: {name} {line}");
        assert!(!check.contains("small-close") && !check.contains("[close"), "{check}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn an_empty_moment_and_a_still_one_are_told_alike_everywhere() {
    let d = temp("alike");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\"><style>film { background: #101828; color: #fff }</style><scene id=\"main\" duration=\"4s\" camera=\"1.05\" style=\"padding: 0px\"><svg id=\"art\" viewBox=\"0 0 1080 700\" until=\"2s\" style=\"position: absolute; left: 0px; top: 340px; width: 1080px; height: 700px\"><rect x=\"40\" y=\"20\" width=\"1000\" height=\"600\" fill=\"#ff6a3d\"/><rect x=\"140\" y=\"120\" width=\"600\" height=\"300\" fill=\"#fff\"/></svg><h1 id=\"w\" style=\"position: absolute; left: 60px; top: 90px; font-size: 150px\">Send once.</h1></scene></film>").unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    let line = text.lines().find(|l| l.contains("sparse")).unwrap_or_else(|| panic!("{text}"));
    assert!(line.contains("only words are on screen at 2.0") && line.contains("\"Send once.\"") && !line.contains(" 0%"), "{line}");
    let share = line.split("no drawing or thing: ").nth(1).unwrap().split('%').next().unwrap().split(' ').next().unwrap().to_string();
    let glance = run(&["glance", f.to_str().unwrap(), "--at", "3"]).1;
    assert!(glance.contains(&format!("{share}%")), "{share}: {glance}");
    let motion = run(&["motion", f.to_str().unwrap()]).1;
    assert!(motion.contains("Only the slow camera moves: ") && !motion.contains("Nothing moves"), "{motion}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_flat_film_gets_flat_advice() {
    let d = temp("flat-advice");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\"><style>film { background: #fff; color: #111 }</style><scene id=\"main\" duration=\"4s\" style=\"padding: 0px\"><svg id=\"stage\" viewBox=\"0 0 1080 1080\" style=\"position: absolute; inset: 0px\"><g id=\"sign\"><rect id=\"wall\" x=\"0\" y=\"200\" width=\"900\" height=\"700\" fill=\"#ffcb2e\"/><text id=\"number\" x=\"-30\" y=\"600\" font-size=\"300\" font-weight=\"800\" fill=\"#111\">{round(20*ramp(t, 1, 2))}%</text></g></svg></scene></film>").unwrap();
    for c in ["facts", "motion"] {
        let text = run(&[c, f.to_str().unwrap()]).1;
        assert!(!text.contains("{round") && !text.contains("on the shot") && !text.contains("lie on #number") && !text.contains("lie on #sign") && !text.contains("% of it on #sign"), "{text}");
    }
    assert!(run(&["facts", f.to_str().unwrap()]).1.contains("\"20%\""));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_brief_tells_which_thing_it_looked_at() {
    let d = temp("looked");
    let (f, b) = (d.join("f.html"), d.join("b.md"));
    std::fs::write(&b, "# Larder\nSquare, 4 seconds.\nWords: \"Eat it\"\nMovement: One bag drops into the bin.\n").unwrap();
    let film = |id: &str| format!("<film width=\"1080\" height=\"1080\"><style>film {{ background: #fff }}</style>\n<scene duration=\"4s\" style=\"padding: 0px\"><h1>Eat it</h1>\n<svg viewBox=\"0 0 1080 1080\" style=\"position: absolute; inset: 0px\">\n<thing name=\"bag\" x=\"200\" y=\"800\" size=\"200\"/>\n<g id=\"{id}\" motion=\"fall 1s\" at=\"1s\"><rect x=\"600\" y=\"700\" width=\"200\" height=\"200\" fill=\"#e4572e\"/></g></svg></scene></film>");
    std::fs::write(&f, film("fifth")).unwrap();
    let text = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1;
    assert!(text.contains("Looked at <thing name=\"bag\"") && text.contains("(line 4)") && text.contains("give that one id=\"bag\""), "{text}");
    std::fs::write(&f, film("bag").replace("<thing name=\"bag\" x", "<thing name=\"box\" x")).unwrap();
    let text = run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1;
    assert!(text.contains("ok     falls or drops"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_video_without_sound_is_heard_at_once() {
    let d = temp("silent");
    let (f, v) = (d.join("f.html"), d.join("v.mp4"));
    std::fs::write(&f, FILM).unwrap();
    assert_eq!(run(&["render", f.to_str().unwrap(), "-o", v.to_str().unwrap(), "--draft"]).0, 0);
    let hear = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(args).env("PF_STORE", d.join("store")).env("PATH", std::env::join_paths(std::iter::once(d.clone()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap()))).unwrap()).output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
    };
    std::fs::write(d.join("uv"), "#!/bin/sh\necho uv was started >&2\nexit 1\n").unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(d.join("uv"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let (fine, text) = hear(&["hear", v.to_str().unwrap()]);
    assert!(fine && text.contains("v.mp4 has no sound track. Nothing to hear.") && !text.contains("Listening") && !d.join("store").exists(), "{text}");
    assert!(!d.join("v.json").exists() && !hear(&["hear", v.to_str().unwrap(), "-o", d.join("w.json").to_str().unwrap()]).0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn every_file_for_agents_names_one_home_page() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let read = |f: &str| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(root.join(f)).unwrap()).unwrap() };
    let mut met = 0;
    for f in ["plugin.json", ".claude-plugin/plugin.json", ".claude-plugin/marketplace.json", "gemini-extension.json", "server.json"] {
        let v = read(f);
        for k in ["homepage", "websiteUrl"].iter().filter(|k| !v[**k].is_null()) {
            assert_eq!(v[*k], "https://postyframes.inposty.com", "{f}");
            met += 1;
        }
    }
    assert_eq!(met, 3);
}

#[cfg(unix)]
#[test]
fn every_agent_file_finds_the_program_in_pf_home() {
    use std::io::Write;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let d = temp("pf-home");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_postyframes"), d.join("postyframes")).unwrap();
    let args = |f: &str| -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join(f)).unwrap()).unwrap();
        v["mcpServers"]["postyframes"]["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect()
    };
    for (name, args) in [("mcp.json", args("mcp.json")), ("mcp_config.json", args("mcp_config.json")), ("mcp.sh", vec![root.join("tools/mcp.sh").to_str().unwrap().to_string()])] {
        for home in [true, false] {
            let mut c = Command::new("/bin/sh");
            c.args(&args).env_clear().env("HOME", d.join("empty")).env("PATH", "/usr/bin:/bin").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            if home {
                c.env("PF_HOME", &d);
            }
            let mut p = c.spawn().unwrap();
            let _ = p.stdin.take().unwrap().write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n");
            let o = p.wait_with_output().unwrap();
            assert_eq!(String::from_utf8_lossy(&o.stdout).contains("\"name\":\"postyframes\""), home, "{name}");
            assert_eq!(String::from_utf8_lossy(&o.stderr).contains("not installed"), !home, "{name}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_sheet_after_a_render_is_large_enough_to_judge_and_small_enough_to_send() {
    let d = temp("sheet-size");
    for (w, h, least) in [(1080, 1080, 300), (1080, 1920, 220), (1920, 1080, 400), (1080, 1350, 260)] {
        let (f, o) = (d.join("f.html"), d.join("o.mp4"));
        std::fs::write(&f, format!("<film width=\"{w}\" height=\"{h}\" fps=\"10\"><style>film {{ background: #fff }}</style><scene duration=\"1.2s\"><h1>Hi</h1></scene></film>")).unwrap();
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", o.to_str().unwrap(), "--draft"]);
        assert!(code == 0 && text.contains("The sheet shows 0.0 0.1 0.2 "), "{text}");
        let (a, b) = image::open(d.join(".postyframes/o-sheet.png")).unwrap().to_rgb8().dimensions();
        assert!(a.max(b) <= 1568 && a * b <= 1568 * 750, "{w}x{h}: {a}x{b}");
        assert!([2u32, 3, 4, 6].iter().any(|c| (a - 8) % c == 0 && (a - 8) / c - 8 >= least), "{w}x{h}: {a}x{b}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn start_reads_a_chat_message_and_reels_as_they_come() {
    let d = temp("chat");
    let b = d.join("brief.md");
    let start = |text: &str| {
        for f in ["film.html", "film1.html", "film2.html"] {
            let _ = std::fs::remove_file(d.join(f));
        }
        std::fs::write(&b, text).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(&d).args(["start", "brief.md"]).output().unwrap();
        let said = String::from_utf8_lossy(&o.stdout).to_string();
        assert!(o.status.success(), "{said}{}", String::from_utf8_lossy(&o.stderr));
        said
    };
    let said = start("Hey! We need a short video for our laundry app Sudsy. Square, for Instagram, about 12 secs. Blue and white, friendly feel.\n\nIt should say \"Laundry day, gone.\" then \"Clean by tonight.\" and at the end Sudsy with \"First bag free.\"\n\nA shirt falls into a laundry bag, the clock spins from morning to evening.\n");
    assert!(said.contains("\"Sudsy\", square 1080x1080 (\"square\"), 12 s (\"12 secs\"), 3 texts, 2 colours. Moves: \"A shirt falls into a laundry bag, the clock spins"), "{said}");
    let film = std::fs::read_to_string(d.join("film.html")).unwrap();
    assert!(film.contains("<ending name=\"Sudsy\" line=\"First bag free.\""), "{film}");
    assert!(film.contains("<thing name=\"shirt\"") && !said.contains("MISSING") && !film.contains("It should say"), "{said}{film}");
    let said = start("**Reel 1: Fernly**\n9:16, 10s\ngreen #1f5b3a, cream #f7f1df\nHook: \"Your plants are thirsty.\"\nText: \"Fernly reminds you.\"\nCTA: \"Get Fernly today\"\nwhat happens: a leaf droops, a watering can pours\n\n**Reel 2: Fernly for offices**\n16:9, 8 seconds, same colours\nHook: \"40 desks. 40 plants.\"\nCTA: \"Fernly for teams\"\nwhat happens: ticks appear one after another\n");
    assert!(said.contains("film1.html: \"Fernly\", tall 1080x1920 (\"9:16\"), 10 s (\"10s\"), 3 texts, 2 colours") && said.contains("wide 1920x1080 (\"16:9\"), 8 s (\"8 seconds\"), 2 texts, 2 colours") && !said.contains("Not used by start") && !said.contains("Assumed"), "{said}");
    assert!(std::fs::read_to_string(d.join("film2.html")).unwrap().to_lowercase().contains("#1f5b3a"));
    let said = start("# Product film Oakline Toolbox\nLandscape 1920x1080, 12 seconds, clean look\n\nThe lid opens, a hammer rises out of it.\n\nOn screen:\n- Built once.\n- Lasts for life.\n- Oakline\n\nDon't: no people, no cartoon look.\n");
    assert!(said.contains("\"Oakline\", wide 1920x1080") && said.contains(" 3 texts") && said.contains("Moves: \"The lid opens"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drawing_the_library_lacks_is_said_so() {
    let near = run(&["things", "wallet"]);
    assert!(near.0 == 0 && near.1.starts_with("There is no drawn wallet. Nearest: card."), "{}", near.1);
    assert!(!run(&["things", "pot"]).1.contains("There is no drawn") && !run(&["things"]).1.contains("There is no drawn") && !run(&["things", "bags"]).1.contains("There is no drawn bag."));
    let none = run(&["things", "fox"]);
    assert!(none.0 == 2 && none.1.contains("no drawn object matches \"fox\": draw it yourself"), "{}", none.1);
}

#[test]
fn start_reads_a_saved_web_page_or_says_why_not() {
    let d = temp("page");
    let f = d.join("site.html");
    std::fs::write(d.join("logo.png"), "x").unwrap();
    std::fs::write(d.join("site.css"), "#abcdef { color: #333 } :root { --brand: #0b7a5e } body { background: #fff8ec }").unwrap();
    std::fs::write(&f, "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"theme-color\" content=\"#ff6a3d\"><title>Lumo | Lamps that think</title><meta name=\"description\" content=\"A lamp for people who read.\"><link rel=\"stylesheet\" href=\"site.css\"><link rel=\"stylesheet\" href=\"https://cdn.example/x.css\"><script>var a = \"Never shown\";</script></head><body><nav><a class=\"btn\">Log in</a></nav><img src=\"logo.png\" alt=\"Lumo\" class=\"logo\"><img src=\"https://cdn.example/a.jpg\"><h1>Light that follows <em>the day</em></h1><p>Warm at night and bright in the morning, by itself.</p><h2>No app needed</h2><p class=\"price\">$49</p><h2 hidden>Secret</h2><a class=\"btn\" href=\"#\">Order yours</a><footer><h2>Imprint</h2></footer></body></html>").unwrap();
    let out = d.join("film.html");
    let start = |f: &std::path::Path| run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    let (code, text) = start(&f);
    assert_eq!(code, 0, "{text}");
    for w in ["is a web page. No script of it was run.", "name \"Lumo\"", "promise \"Light that follows the day\" (the main heading)", "the price \"$49\" is left out: the page does not say beside it what it buys", "colour #0b7a5e from a colour the page calls its own", "No picture of the page is here (1 are named)", "No music in it yet"] {
        assert!(text.contains(w), "{w}: {text}");
    }
    let film = std::fs::read_to_string(&out).unwrap();
    for w in ["promise: \"Light that follows the day\"", "Warm at night and bright in the morning, by itself.", "button: \"Order yours\"", "colours: [\"#0b7a5e\",\"#ff6a3d\"]", "pale: \"#fff8ec\""] {
        assert!(film.contains(w), "{w}: {film}");
    }
    for w in ["utf-8", "theme-color", "Never shown", "Secret", "Imprint", "Log in"] {
        assert!(!film.contains(w), "{w}: {film}");
    }
    let said = run(&["check", out.to_str().unwrap()]);
    assert!(said.0 == 0, "{}", said.1);
    let (code, text) = start(&f);
    assert!(code == 2 && std::fs::read_to_string(&out).unwrap() == film, "{text}");
    std::fs::remove_file(&out).unwrap();
    std::fs::write(&f, "<!doctype html><html><head><title>App</title></head><body><div id=\"root\"></div><script src=\"a.js\"></script></body></html>").unwrap();
    let (code, text) = start(&f);
    assert!(code == 2 && text.contains("its scripts would write the words in a browser") && text.contains("Save the page in your browser") && !out.exists(), "{text}");
    let body = "<h1>This page couldn’t load</h1><p>Reload to try again, or go back to the page before.</p>";
    for (title, text) in [("500", body), ("404 | Lumo", "<h1>Nothing is at this address</h1><p>Look at the start page for the rest.</p>")] {
        std::fs::write(&f, format!("<!doctype html><html><head><title>{title}</title></head><body>{text}<script>let a = 1</script></body></html>")).unwrap();
        let (code, said) = start(&f);
        assert!(code == 2 && said.contains("not the page itself but an error or a gate") && !out.exists(), "{said}");
    }
    let long = "<p>Lamps that follow the sun from morning to night, made for people who read a lot.</p>".repeat(3);
    std::fs::write(&f, format!("<!doctype html><html><head><title>Lumo</title><link rel=\"stylesheet\" href=\"/site.css\"></head><body><h1>Light that follows the day</h1>{long}<h2>Sizes</h2><h2>Reads with you all night</h2><p>Free: $0</p><pre>&lt;price from='$12'/&gt;</pre><p>The old video says $3.80</p><p>Home: $49</p><script>const film = '<film>'</script></body></html>")).unwrap();
    let (code, said) = start(&f);
    let wrote = std::fs::read_to_string(&out).unwrap();
    let wrote = &wrote[wrote.find("const page").unwrap()..wrote.find("</script>").unwrap()];
    assert!(code == 0 && wrote.contains("price: \"$49\"") && wrote.contains("price_words: \"Home\"") && !wrote.contains("$0") && !wrote.contains("$12") && !wrote.contains("$3.80") && wrote.contains("Reads with you all night") && wrote.contains("#0b7a5e"), "{said}\n{wrote}");
    std::fs::remove_file(&out).unwrap();
    std::fs::write(&f, FILM).unwrap();
    assert!(start(&f).1.contains("is a PostyFrames film, not a brief"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_draft_from_a_page_names_its_pictures_from_its_own_folder() {
    let d = temp("beside");
    std::fs::create_dir_all(d.join("site")).unwrap();
    image::RgbImage::from_fn(900, 640, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])).save(d.join("site/pic.png")).unwrap();
    std::fs::write(d.join("site/index.html"), "<html><head><title>Oak chairs</title></head><body><h1>Chairs that last a lifetime</h1><p>We build every chair by hand from oak that grew close to our workshop.</p><img src=\"pic.png\" alt=\"A chair\" width=\"900\" height=\"640\"><h2>Made by hand</h2><p>Each one takes us two days.</p></body></html>").unwrap();
    for (out, link) in [("film.html", "\"site/pic.png\""), ("./again.html", "\"site/pic.png\""), ("sub/film.html", "\"../site/pic.png\""), (d.join("full.html").to_str().unwrap(), "\"site/pic.png\"")] {
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["start", "site/index.html", "-o", out]).current_dir(&d).output().unwrap();
        let film = std::fs::read_to_string(d.join(out)).unwrap();
        assert!(o.status.success() && film.contains(link) && film.matches("pic.png").count() == film.matches(link).count(), "{out}: {}{film}", String::from_utf8_lossy(&o.stdout));
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_joint_far_outside_its_range_is_named_and_a_bounce_is_not() {
    let d = temp("joint");
    let f = d.join("f.html");
    let told = |thing: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"20\"><scene id=\"a\" duration=\"3s\"><world style=\"position: absolute; inset: 0px\" light=\"studio\"><let far=\"1 + t\"/>{thing}<shot at=\"0s\" angle=\"20\" height=\"15\"/></world></scene></film>")).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(text.contains(" frames checked in "), "{thing}: {text}");
        text.lines().filter(|l| l.starts_with("warning joint")).map(str::to_string).collect::<Vec<_>>()
    };
    for (thing, words) in [
        ("<thing id=\"p\" name=\"plant\" droop=\"2\"/>", "droop of #p goes to 2 for 3.0 s"),
        ("<thing name=\"plant\" grow=\"{far}\"/>", "grow of a <thing> goes to 3.95 for 2.7 s"),
        ("<thing id=\"l\" name=\"laptop\" open=\"{-1}\"/>", "open of #l goes to -1 for 3.0 s"),
        ("<group turn=\"0 9 0\"><thing id=\"c\" name=\"watering-can\" tilt=\"30\"/></group>", "tilt of #c goes to 30"),
    ] {
        let said = told(thing);
        assert!(said.len() == 1 && said[0].contains(words), "{thing}: {said:?}");
    }
    for thing in ["<thing name=\"plant\" droop=\"1.2\"/>", "<thing name=\"plant\" droop=\"{1 + 0.6*exp(-4*t)*cos(t*12)}\"/>", "<thing name=\"telescope\" tilt=\"30\"/>", "<thing name=\"scissors\" open=\"40\"/>", "<thing name=\"car\" wheel=\"{t*300}\" light=\"1\"/>", "<thing name=\"plant\"/>"] {
        assert!(told(thing).is_empty(), "{thing}: {:?}", told(thing));
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn hear_names_a_file_that_is_not_there() {
    let (code, said) = run(&["hear", "nowhere/film.mp4"]);
    assert!(code == 2 && said.contains("there is no file nowhere/film.mp4") && !said.contains("not a sound file"), "{said}");
}

#[test]
fn a_flat_draft_never_opens_or_goes_on_empty() {
    let d = temp("full");
    let (brief, out) = (d.join("brief.md"), d.join("film.html"));
    for (seen, stays) in [("a leaf grows, then a bell rings", false), ("a shirt drops into a bag, then the bag slides away", true)] {
        std::fs::write(&brief, format!("# Film 1: Sudsy\nSquare, 10 seconds. Colours: #1d4ed8 #ffffff\nWords in order: \"Laundry day, gone.\" \"Clean by tonight.\" \"Sudsy\"\nMovement: {seen}.\n")).unwrap();
        let _ = std::fs::remove_file(&out);
        let (code, said) = run(&["start", brief.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        assert_eq!(said.contains("so that no picture is empty"), stays, "{said}");
        let (code, said) = run(&["look", out.to_str().unwrap(), "-o", d.join("look.png").to_str().unwrap()]);
        assert!(code == 0 && !said.contains("sparse") && !said.contains("almost empty"), "{seen}: {said}");
        assert!(said.contains("cut to scene 2 (close); \"Sudsy\" fully on at "), "{said}");
        assert!(said.contains(&format!("-o {}", out.with_extension("mp4").display())), "{said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn unsupported_at_rules_give_specific_advice_and_line_numbers() {
    let d = temp("at-rules");
    let f = d.join("f.html");
    let cases = [
        (
            "<film width=\"320\" height=\"320\">\n<style>\n@font-face { font-family: A }\n</style>\n<scene duration=\"1s\"><h1>A</h1></scene></film>",
            "line 3",
            "@font-face is not supported. Put font files in a \"fonts\" folder beside the film",
            "one fixed size",
        ),
        (
            "<film width=\"320\" height=\"320\">\n<style>\n@media (max-width:600px){h1{color:red}}\n</style>\n<scene duration=\"1s\"><h1>A</h1></scene></film>",
            "line 3",
            "@media is not supported. The film has one fixed size, so write the rule without the wrapper",
            "fonts",
        ),
        (
            "<film width=\"320\" height=\"320\">\n<style>\n@supports (display:grid){h1{color:red}}\n</style>\n<scene duration=\"1s\"><h1>A</h1></scene></film>",
            "line 3",
            "@supports is not supported. The film has one fixed size, so write the rule without the wrapper",
            "fonts",
        ),
        (
            "<film width=\"320\" height=\"320\">\n<style>\n@import url(x.css);\n</style>\n<scene duration=\"1s\"><h1>A</h1></scene></film>",
            "line 3",
            "@import is not supported. Put the CSS into the film's <style>",
            "fonts",
        ),
        (
            "<film width=\"320\" height=\"320\">\n<style>\nh1 { color: #fff }\n@import url(x.css);\n</style>\n<scene duration=\"1s\"><h1>A</h1></scene></film>",
            "line 4",
            "@import is not supported. Put the CSS into the film's <style>",
            "fonts",
        ),
    ];
    for (html, line, want, forbid) in cases {
        std::fs::write(&f, html).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains(line), "missing {line} in:\n{text}");
        assert!(text.contains(want), "missing {want} in:\n{text}");
        assert!(!text.contains(forbid), "unexpected {forbid} in:\n{text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_are_measured_again_when_their_ground_turns_dark() {
    let d = temp("dusk");
    let f = d.join("f.html");
    let check = |from: f64, dark: &str| {
        std::fs::write(&f, format!("<film width=\"600\" height=\"600\"><style>film {{ background: #cfdde5 }} @keyframes dusk {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }}</style><scene duration=\"8s\" style=\"padding: 0\"><div decorative style=\"position: absolute; inset: 0; background: {dark}; animation: dusk 0.6s {from}s both\"></div><p style=\"position: absolute; left: 60px; top: 240px; color: #a8124a; font-size: 70px\">Home again</p></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1.lines().filter(|l| l.contains(" contrast ")).count()
    };
    assert_eq!((check(5.0, "#10263a"), check(1.0, "#10263a"), check(5.0, "#e8f0f4")), (1, 1, 0));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn list_style_none_is_accepted_and_other_signs_name_the_way_out() {
    let d = temp("bread");
    let f = d.join("f.html");
    let film = |css: &str| std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\" fps=\"30\">\n<style>ul {{ {css} padding: 0px }}</style>\n<scene duration=\"2s\"><ul style=\"font-size:80px\"><li>Bread</li></ul></scene></film>")).unwrap();
    let facts = || run(&["facts", f.to_str().unwrap(), "--at", "0.5"]).1;
    film("");
    let before = facts();
    for name in ["list-style", "list-style-type"] {
        film(&format!("{name}: none;"));
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        assert!(!text.contains("list-style"), "{text}");
        assert_eq!(facts(), before);
        for sign in ["disc", "square"] {
            film(&format!("{name}: {sign};"));
            let (code, text) = run(&["check", f.to_str().unwrap()]);
            assert_eq!(code, 1, "{text}");
            assert!(text.contains(&format!("{name}: {sign} is not supported")) && text.contains("<li>• Bread</li>"), "{text}");
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn ordered_list_warns_when_items_lack_digits_and_is_silent_when_numbered() {
    let d = temp("ol-list");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\">\n<scene duration=\"1s\">\n<ol style=\"font-size:80px\"><li>Open the box</li><li>Plug it in</li></ol>\n</scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("warning"), "{text}");
    assert!(text.contains("line 3"), "{text}");
    assert!(text.contains("<li>1. Open the box</li>"), "{text}");
    assert_eq!(text.matches("<li>1. Open the box</li>").count(), 1, "{text}");

    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\">\n<scene duration=\"1s\">\n<ol style=\"font-size:80px\"><li>1. Open the box</li><li>2. Plug it in</li></ol>\n</scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("<li>1. Open the box</li>"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn kbd_q_time_cite_and_abbr_are_read_inside_a_line() {
    let d = temp("inline-tags");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"1s\" style=\"font-size:40px\"><p id=\"ki\">Press <kbd>iiii</kbd></p><p id=\"km\">Press <kbd>mmmm</kbd></p><p id=\"said\">She said <q>stay <q>here</q></q> twice</p><p id=\"plain\">At nine the USA</p><p id=\"same\">At <time>nine</time> the <abbr>USA</abbr></p><p id=\"book\">From <cite>Walden</cite></p><p id=\"slant\">From <em>Walden</em></p></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{facts}");
    let width = |id: &str| -> f64 { facts.lines().find(|l| l.contains(id)).unwrap_or_else(|| panic!("{id} missing in\n{facts}")).split("  ").find(|p| p.contains('×')).unwrap().split('×').next().unwrap().parse().unwrap() };
    assert!((width("#ki") - width("#km")).abs() <= 1.0, "{facts}");
    assert_eq!(width("#plain"), width("#same"), "{facts}");
    assert_eq!(width("#book"), width("#slant"), "{facts}");
    let (code, read) = run(&["read", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{read}");
    assert!(read.contains("She said \u{201c}stay \u{2018}here\u{2019}\u{201d} twice"), "{read}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn pre_and_code_draw_monospace_and_pre_keeps_breaks_and_indent() {
    let d = temp("pre-code");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"1s\"><pre id=\"tight\" style=\"font-size:40px\">a\nb</pre><pre id=\"indent\" style=\"font-size:40px\">a\n    b</pre><p id=\"ci\" style=\"font-size:40px\">Run <code>iiii</code></p><p id=\"cm\" style=\"font-size:40px\">Run <code>mmmm</code></p></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{facts}");
    let line_of = |id: &str| facts.lines().find(|l| l.contains(id)).unwrap_or_else(|| panic!("{id} missing in\n{facts}"));
    let width_of = |id: &str| -> f64 {
        line_of(id).split("  ").find(|p| p.contains('×')).unwrap().split('×').next().unwrap().parse().unwrap()
    };
    assert!(line_of("#tight").contains("on baselines y "), "{facts}");
    assert!(line_of("#indent").contains("on baselines y "), "{facts}");
    assert!(width_of("#indent") > width_of("#tight") + 60.0, "expected indent width:\n{facts}");
    assert!((width_of("#ci") - width_of("#cm")).abs() <= 1.0, "expected fixed-width <code>:\n{facts}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_command_without_a_json_answer_refuses_the_option() {
    let d = temp("no-json");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"2s\"><h1>Bread</h1></scene></film>").unwrap();
    let film = f.to_str().unwrap();
    let out = d.join("f.mp4");
    for ask in [vec!["motion", film], vec!["read", film], vec!["glance", film]] {
        let (code, text) = run(&[ask.clone(), vec!["--json"]].concat());
        assert_eq!(code, 1, "{ask:?}: {text}");
        assert!(text.contains(&format!("{} has no answer in JSON", ask[0])) && text.contains("check, review, facts, diff"), "{text}");
        assert_eq!(text.lines().count(), 1, "{text}");
    }
    let (code, text) = run(&["render", film, "-o", out.to_str().unwrap(), "--json"]);
    assert!(code == 0 && out.is_file() && text.contains("render has no answer in JSON without --on"), "{code} {text}");
    assert_eq!(run(&["motion", film]).0, 0);
    for ask in [vec!["check", film], vec!["facts", film], vec!["facts", film, "--at", "1"], vec!["diff", film, film], vec!["why", film], vec!["review", film], vec!["stale", d.to_str().unwrap()]] {
        let (_, text) = run(&[ask.clone(), vec!["--json"]].concat());
        assert!(serde_json::from_str::<serde_json::Value>(text.trim()).is_ok(), "{ask:?}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn svg_text_outside_the_frame_is_reported_off_screen() {
    let d = temp("svg-offscreen");
    let f = d.join("f.html");
    let film = |x: &str| format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"4s\" style=\"background:#000\"><svg viewBox=\"0 0 1080 1080\" style=\"position:absolute;left:0;top:0;width:1080px;height:1080px\"><text x=\"{x}\" y=\"700\" font-size=\"200\" fill=\"#fff\">SALE</text></svg></scene></film>");
    std::fs::write(&f, film("1200")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 1, "{text}");
    let off = text.lines().find(|l| l.contains("off-screen")).unwrap_or_else(|| panic!("missing off-screen in:\n{text}"));
    assert!(off.contains("SALE"), "{off}");
    assert!(off.contains(" px"), "{off}");

    std::fs::write(&f, film("200")).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("off-screen"), "{text}");
    std::fs::write(&f, film("{200 + 1200*(1 - ramp(t, 2, 3))}")).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("off-screen"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn render_gif_errors_without_ffmpeg_and_refuses_transparent() {
    let d = temp("gif-errors");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"120\" height=\"120\" fps=\"30\"><scene duration=\"1s\" style=\"background:#123\"><h1>Hi</h1></scene></film>").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["render", f.to_str().unwrap(), "-o", d.join("a.gif").to_str().unwrap()]).env("PATH", d.join("empty")).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success(), "{text}");
    assert!(text.contains("ffmpeg") && text.contains("gif"), "{text}");

    std::fs::write(&f, "<film width=\"120\" height=\"120\" fps=\"30\"><style>film { background: transparent }</style><scene duration=\"1s\"><h1>Hi</h1></scene></film>").unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("clear.gif").to_str().unwrap()]);
    assert_ne!(code, 0, "{text}");
    assert!(text.contains("see-through") && text.contains("webm"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn render_writes_a_gif_with_the_films_size_and_length() {
    let d = temp("gif-render");
    let f = d.join("f.html");
    let out = d.join("a.gif");
    std::fs::write(&f, "<film width=\"160\" height=\"120\" fps=\"30\"><scene duration=\"1s\" style=\"background:#123\"><h1 style=\"color:#fff\">Hi</h1></scene></film>").unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let probe = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=format_name,duration:stream=width,height", "-of", "csv=p=0"]).arg(&out).output().unwrap();
    assert!(probe.status.success());
    let info = String::from_utf8_lossy(&probe.stdout);
    assert!(info.contains("160,120"), "{info}");
    assert!(info.contains("gif"), "{info}");
    let dur: f64 = info.lines().last().unwrap_or("").split(',').nth(1).unwrap_or("0").trim().parse().unwrap_or(0.0);
    assert!((dur - 1.0).abs() < 0.15, "unexpected duration {dur} in:\n{info}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_dark_glow_has_no_rings() {
    let d = temp("rings");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="640" height="640" fps="10"><style>film{background:#020308}</style><scene id="a" duration="1s"><svg viewBox="0 0 640 640" style="position:absolute;left:0px;top:0px;width:640px;height:640px"><defs><radialGradient id="g"><stop offset="0" stop-color="#1a1410"/><stop offset="1" stop-color="#020308"/></radialGradient></defs><circle cx="320" cy="320" r="320" fill="url(#g)"/></svg></scene></film>"##).unwrap();
    let png = d.join("f.png");
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let img = image::open(&png).unwrap().to_rgb8();
    let mut worst = 0.0f64;
    for x in (340..600).step_by(2) {
        let (mut got, mut want) = (0.0, 0.0);
        for (i, j) in (0..64).map(|k| (k % 8, k / 8)) {
            got += img.get_pixel(x + i, 316 + j)[0] as f64;
            let far = ((x + i) as f64 - 319.5).hypot((316 + j) as f64 - 319.5) / 320.0;
            want += 26.0 + (2.0 - 26.0) * far.min(1.0);
        }
        worst = worst.max((got - want).abs() / 64.0);
    }
    assert!(worst < 0.25, "{worst}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn stars_show_on_a_plain_background_all_around() {
    let d = temp("plainstars");
    let f = d.join("f.html");
    let seen = |air: &str| {
        std::fs::write(&f, format!("<film width=\"640\" height=\"640\" fps=\"10\"><scene duration=\"1s\" style=\"padding:0px\"><world {air} camera=\"0 1 6\" look=\"0 1 0\" style=\"position:absolute; inset:0px\"><mesh shape=\"box\" size=\"0.1\" pos=\"0 1 20\"/></world></scene></film>")).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let img = image::open(&png).unwrap().to_rgb8();
        let half = |low: bool| img.enumerate_pixels().filter(|(_, y, p)| (*y >= 330) == low && p[2] > 90 && (*y < 300 || *y > 340)).count();
        (half(false), half(true))
    };
    let (up, down) = seen("light=\"night\" background=\"#000000\" stars=\"6\"");
    assert!(up > 20 && down > 20, "{up} {down}");
    assert_eq!(seen("light=\"night\" background=\"#000000\""), (0, 0));
    assert_eq!(seen("background=\"#000000\" stars=\"{t > 2 ? 4 : 0}\""), (0, 0));
    seen("stars=\"6\"");
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("stars does nothing without a background"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn particles_grow_stronger_by_a_formula() {
    let d = temp("morefire");
    let f = d.join("f.html");
    let seen = |attrs: &str, at: &str| {
        std::fs::write(&f, format!(r##"<film width="320" height="320" fps="10"><scene duration="6s"><world background="#000000" camera="0 1 6" look="0 1 0" style="position:absolute; inset:0px"><particles pos="0 -0.5 0" life="1.5" color="#ff8800" glow {attrs}/></world></scene></film>"##)).unwrap();
        let png = d.join("f.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let img = image::open(&png).unwrap().to_rgb8();
        let lit: Vec<u32> = img.enumerate_pixels().filter(|(_, _, p)| p[0] > 60).map(|(_, y, _)| y).collect();
        (lit.len(), 320 - lit.iter().min().copied().unwrap_or(320))
    };
    let rate = "rate=\"{140*ramp(t, 2, 5)}\" speed=\"0 1 0\" size=\"0.04\"";
    let (none, few, many) = (seen(rate, "1.9").0, seen(rate, "3").0, seen(rate, "5.5").0);
    assert!(none == 0 && few > 5 && many > few * 2, "{none} {few} {many}");
    let high = "speed=\"0 {t < 3 ? 0.4 : 1.4} 0\" size=\"0.04\"";
    assert!(seen(high, "2.9").1 + 40 < seen(high, "5.5").1);
    let wide = "size=\"{t < 3 ? 0.03 : 0.1}\"";
    assert!(seen(wide, "2.9").0 * 3 < seen(wide, "5.5").0);
    let _ = std::fs::remove_dir_all(d);
}

fn spaced(d: &std::path::Path, name: &str, inside: &str) -> image::RgbaImage {
    world_still(d, name, "background=\"#000000\" sun=\"-1 0 0.2\" sky=\"#101010\" ground=\"#101010\"", inside)
}

#[test]
fn a_disc_is_a_flat_ring_centred_on_its_pos() {
    let d = temp("disc");
    let img = world_still(&d, "disc", "background=\"#000000\" light=\"soft\"", r##"<group pos="0 0.6 0" turn="90 0 0"><mesh shape="disc" size="1.6" inner="0.5" color="#ffffff"/></group>"##);
    let (w, h) = img.dimensions();
    let lit: Vec<(u32, u32)> = img.enumerate_pixels().filter(|(_, _, p)| p[0] > 60).map(|(x, y, _)| (x, y)).collect();
    let side = |k: fn(&(u32, u32)) -> u32| (lit.iter().map(k).min().unwrap(), lit.iter().map(k).max().unwrap());
    let ((x0, x1), (y0, y1)) = (side(|p| p.0), side(|p| p.1));
    assert!(x1 - x0 > w / 5 && (x1 - x0).abs_diff(y1 - y0) < h / 40, "{x0} {x1} {y0} {y1}");
    let mid = ((x0 + x1) / 2, (y0 + y1) / 2);
    assert!(img.get_pixel(mid.0, mid.1)[0] < 5 && img.get_pixel(mid.0 + (x1 - x0) * 3 / 8, mid.1)[0] > 60);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn air_glows_round_the_lit_edge_and_night_shows_in_the_dark() {
    let d = temp("air");
    let ball = r##"<mesh shape="sphere" size="1" pos="0 0.6 0" color="#777777" shine="0"/>"##;
    let sum = |img: &image::RgbaImage, right: bool| {
        let (w, h) = img.dimensions();
        img.enumerate_pixels().filter(|(x, y, _)| (*x >= w / 2) == right && x.abs_diff(w / 2) > w / 10 && y.abs_diff(h / 2) < h / 16).map(|(_, _, p)| p[2] as u64).sum::<u64>()
    };
    let bare = spaced(&d, "bare", ball);
    let air = spaced(&d, "air", &format!(r##"{ball}<mesh shape="sphere" size="1.2" pos="0 0.6 0" color="#4d8cff" air="0.2"/>"##));
    let (day, dark) = (sum(&air, false) - sum(&bare, false), sum(&air, true).saturating_sub(sum(&bare, true)));
    assert!(day > 5_000 && dark * 4 < day, "{day} {dark}");
    let sun = spaced(&d, "sun", &format!(r##"{ball}<mesh shape="sphere" size="1.6" pos="0 0.6 0" color="#4d8cff" glow air="0.6"/>"##));
    let (left, right) = (sum(&sun, false) - sum(&bare, false), sum(&sun, true) - sum(&bare, true));
    assert!(left > 5_000 && right > 5_000);
    let night = spaced(&d, "night", &format!(r##"{ball}<mesh shape="sphere" size="1.01" pos="0 0.6 0" color="#0000ff" glow night/>"##));
    assert!(sum(&night, true) > sum(&bare, true) + 5_000 && sum(&night, false) < sum(&bare, false) + sum(&night, true) / 4);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_shared_face_of_a_clear_box_does_not_break_into_blocks() {
    let d = temp("sharedface");
    let img = world_still(&d, "face", "background=\"#000000\" light=\"soft\"", r##"<group turn="0 25 0"><mesh shape="box" size="0.6 0.9 1.2" pos="0.4 0.45 0" color="#ff0000"/><mesh shape="box" size="1.4 1.2 1.2" pos="0 0.6 0" color="#0000ff" opacity="0.5"/></group>"##);
    let red = img.pixels().filter(|p| p[0] > 100 && p[2] < 50).count();
    let mixed = img.pixels().filter(|p| p[0] > 100 && p[2] > 90).count();
    assert!(mixed > 500 && red * 50 < mixed, "{red} {mixed}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_dark_sky_with_stars_is_not_called_empty() {
    let d = temp("darksky");
    let f = d.join("f.html");
    let said = |stars: &str| {
        std::fs::write(&f, format!("<film width=\"640\" height=\"360\" fps=\"10\"><scene id=\"one\" duration=\"2s\" style=\"background:#fff\"><h1>Hello</h1></scene><scene id=\"two\" duration=\"3s\" style=\"padding:0px\"><world background=\"#02030a\" stars=\"{stars}\" camera=\"0 1 6\" look=\"0 1 {{-t*0.1}}\" style=\"position:absolute; inset:0px\"><mesh shape=\"box\" size=\"0.1\" pos=\"0 0 20\"/></world></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let (sky, none) = (said("6"), said("0"));
    assert!(!sky.contains("completely empty") && none.contains("completely empty"), "{sky}\n{none}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_small_readout_over_a_moving_world_may_stand_still() {
    let d = temp("readout");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="640" height="360" fps="10"><scene id="one" duration="8s" style="padding:0px"><world light="day" camera="{t*0.1} 1 6" look="0 0.5 0" style="position:absolute; inset:0px"><mesh shape="box" size="1" pos="0 0.5 0" color="#d33"/></world><svg viewBox="0 0 640 360" style="position:absolute; inset:0px"><rect x="20" y="300" width="4" height="40" fill="#fc0"/><text x="32" y="335" font-size="30" fill="#fff">109</text></svg></scene></film>"##).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("drawing-still"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_ring_picture_may_be_half_clear_and_space_has_dark_shadows() {
    let d = temp("halfclear");
    image::RgbaImage::from_fn(64, 64, |x, _| image::Rgba([255, 0, 0, if x < 32 { 0 } else { 128 }])).save(d.join("rings.png")).unwrap();
    let sheet = r##"<mesh shape="plane" size="2 2" pos="0 0.6 0" turn="90 0 0" texture="rings.png" shine="0"/>"##;
    let img = world_still(&d, "half", "background=\"#0000ff\" light=\"soft\"", sheet);
    let mixed = img.pixels().filter(|p| p[0] > 90 && p[2] > 90).count();
    let clear = img.pixels().filter(|p| p[2] > 240 && p[0] < 10).count();
    assert!(mixed > 2_000 && clear > 2_000, "{mixed} {clear}");
    let scene = r##"<mesh shape="plane" size="6 6" color="#ffffff" shine="0"/><mesh shape="box" size="1 0.05 1" pos="0 1.6 0" color="#000000"/>"##;
    let dark = |light: &str, name: &str| world_still(&d, name, light, scene).enumerate_pixels().filter(|(_, y, _)| *y > 200).map(|(_, _, p)| light_of(p)).filter(|v| *v > 0).min().unwrap_or(0);
    let space = dark("light=\"space\" sun=\"0 1 0.05\"", "space");
    let other = dark("background=\"#02030a\" sky=\"#0b0f1c\" ground=\"#05070d\" sun=\"0 1 0.05\"", "other");
    assert!(space <= other, "{space} {other}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn clear_things_over_a_clear_floor_stay_whole() {
    let d = temp("clearfloor");
    let world = |floor: &str| world_still(&d, &format!("f{}", floor.len()), "background=\"#000000\" light=\"soft\"", &format!(r##"{floor}<mesh shape="box" size="0.8 0.05 0.8" pos="0.3 0.06 1.2" color="#ff0000" opacity="0.6"/>"##));
    let one = world(r##"<mesh shape="plane" size="60 40" pos="0 0 -9" color="#0000ff" opacity="0.6"/>"##);
    let red: Vec<i32> = one.pixels().filter(|p| p[0] as i32 > p[2] as i32 + 40).map(|p| p[0] as i32).collect();
    let bare = world("");
    let want = bare.pixels().filter(|p| p[0] > 60 && p[2] < 60).count();
    assert!(red.len() * 10 > want * 9, "{} {want}", red.len());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_mirrored_group_keeps_the_light_on_its_outside() {
    let d = temp("mirrored");
    let bar = r##"<mesh shape="pipe" path="0 0 0, 0.4 0.6 0, 0 1.2 0.3" tube="0.2" color="#dd3333"/>"##;
    let sum = |name: &str, scale: &str, sun: &str| world_still(&d, name, &format!("background=\"#000000\" sun=\"{sun}\""), &format!("<group scale=\"{scale}\">{bar}</group>")).pixels().map(|p| light_of(p) as i64).sum::<i64>();
    let (one, two) = (sum("one", "1 1 1", "1 1 1"), sum("two", "-1 1 1", "-1 1 1"));
    assert!((one - two).abs() * 50 < one, "{one} {two}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_glowing_cover_hides_what_lies_under_it() {
    let d = temp("cover");
    let still = |name: &str, how: &str, over: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="480" height="480"><scene duration="1s"><world background="#000000" light="soft" camera="0 3 5" look="0 0 0" style="position:absolute;inset:0px"><mesh shape="plane" size="30 30" color="#ff8080"/>{over}</world></scene></film>"##)).unwrap();
        let out = d.join(format!("{name}-{how}.png"));
        let (code, text) = with(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", out.to_str().unwrap()], &[("PF_DRAW", how)]);
        assert_eq!(code, 0, "{text}");
        image::open(out).unwrap().to_rgba8()
    };
    let cover = |n: &str| format!(r##"<mesh shape="plane" size="30 30" pos="0 0.02 0" color="#101828" glow light="off" opacity="{n}"/>"##);
    let far = |a: &image::RgbaImage, b: &image::RgbaImage| a.pixels().zip(b.pixels()).flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c]))).max().unwrap();
    for how in ["plain", "chip", "shared"] {
        let [full, most, none, bare] = [("1", cover("1")), ("0.995", cover("0.995")), ("0", cover("0")), ("bare", String::new())].map(|(n, over)| still(&format!("c{n}"), how, &over));
        assert!(far(&full, &most) <= 2, "{how} {}", far(&full, &most));
        assert_eq!(far(&none, &bare), 0, "{how}");
        let way: Vec<i32> = ["0.5", "0.8", "0.95", "0.96", "0.97", "0.98", "0.99", "0.995", "1"].iter().map(|n| still(&format!("c{n}"), how, &cover(n)).get_pixel(240, 400)[0] as i32).collect();
        assert!(way[2] > 200 && way.windows(2).all(|w| w[1] <= w[0] + 2 && w[0] - w[1] < 100), "{how} {way:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cut_with_round_edges_keeps_its_size_and_catches_light() {
    let d = temp("roundcut");
    let plate = |name: &str, round: &str, path: &str| world_still(&d, name, "background=\"#000000\" light=\"studio\"", &format!(r##"<mesh shape="cut" size="1.4 1.4 0.3" {round} d="{path}" color="#4d8cff" shine="0.6"/>"##));
    let box_of = |img: &image::RgbaImage| {
        let lit: Vec<(u32, u32)> = img.enumerate_pixels().filter(|(_, _, p)| p[2] > 70).map(|(x, y, _)| (x, y)).collect();
        (lit.iter().map(|p| p.0).min().unwrap(), lit.iter().map(|p| p.0).max().unwrap(), lit.iter().map(|p| p.1).min().unwrap())
    };
    let (way, back) = ("M0 0 H100 V100 H0 Z M30 30 V70 H70 V30 Z", "M0 0 V100 H100 V0 Z M30 30 H70 V70 H30 Z");
    let star = |dir: &str| {
        let mut p = vec!["50 0", "61 35", "98 35", "68 57", "79 91", "50 70", "21 91", "32 57", "2 35", "39 35"];
        if dir == "back" { p.reverse(); }
        format!("M{} Z", p.join(" L"))
    };
    for dir in ["on", "back"] {
        let lit = |img: image::RgbaImage| img.pixels().filter(|p| p[2] > 40).count() as f32;
        let (a, b) = (lit(plate(&format!("star{dir}a"), "", &star(dir))), lit(plate(&format!("star{dir}b"), "round=\"0.08\"", &star(dir))));
        assert!(b <= a * 1.01 && b > a * 0.85, "{dir} {a} {b}");
    }
    let (sharp, soft, other) = (plate("sharp", "", way), plate("soft", "round=\"0.08\"", way), plate("other", "round=\"0.08\"", back));
    let (a, b) = (box_of(&sharp), box_of(&soft));
    assert!(a.0.abs_diff(b.0) < 4 && a.1.abs_diff(b.1) < 4 && a.2.abs_diff(b.2) < 6, "{a:?} {b:?}");
    assert!(sharp != soft && soft.pixels().zip(other.pixels()).filter(|(a, b)| (light_of(a) - light_of(b)).abs() > 30).count() < 60);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_label_a_script_moves_over_other_words_is_told_with_its_time() {
    let d = temp("label");
    let f = d.join("f.html");
    let film = |y: i32| format!(r##"<film width="800" height="800" fps="30"><style>film {{ background: #e4f7f4 }}</style><script>function boat(t) {{ return `<text x="60" y="200" font-size="50" fill="#06283a">Passengers a month</text><text x="${{-300 + 260 * t}}" y="{y}" font-size="60" fill="#06283a">Boat ${{Math.floor(t * 9) + 10}}</text>` }}</script><scene id="a" duration="4s"><svg viewBox="0 0 800 800" style="width: 800px; height: 800px"><draw js="boat"/></svg></scene></film>"##);
    std::fs::write(&f, film(205)).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    let line = text.lines().find(|l| l.contains("overlap")).unwrap_or_else(|| panic!("{text}"));
    assert!(line.contains("\"Passengers a month\"") && line.contains("Boat"), "{line}");
    std::fs::write(&f, film(500)).unwrap();
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(!text.contains("overlap"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_folder_that_is_missing_is_made() {
    let d = temp("newdir");
    let f = d.join("f.html");
    std::fs::write(&f, FILM).unwrap();
    for (args, to) in [(vec!["still"], "a/b/s.png"), (vec!["sheet"], "c/s.png"), (vec!["look"], "e/l.png"), (vec!["render", "--draft"], "g/h/o.mp4")] {
        let to = d.join(to);
        let (code, text) = run(&[&args[..1], &[f.to_str().unwrap(), "-o", to.to_str().unwrap()], &args[1..]].concat());
        assert!(code == 0 && to.is_file(), "{args:?}: {text}");
    }
    let (code, text) = run(&["still", f.to_str().unwrap(), "-o", d.join("f.html/x/s.png").to_str().unwrap()]);
    assert!(code == 2 && text.contains("can't make the folder"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn on_is_refused_by_commands_that_cannot_use_it() {
    let d = temp("onref");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"640\" height=\"360\" fps=\"30\"><scene duration=\"2s\"><h1 id=\"t\">Hello there</h1></scene></film>").unwrap();
    let p = f.to_str().unwrap();
    for args in [vec!["facts", p, "--at", "1", "--on", "#nope"], vec!["motion", p, "--on", "#nope"], vec!["read", p, "--on", "#nope"], vec!["glance", p, "--on", "#nope"], vec!["sheet", p, "--on", "#nope"], vec!["look", p, "--on", "#nope"], vec!["check", p, "--on", "#nope"], vec!["why", p, "--on", "#nope"]] {
        let (code, text) = run(&args);
        assert!(code == 2 && text.contains("--on") && text.contains("still"), "{args:?}: {code} {text}");
    }
    let still = d.join("s.png");
    let (code, text) = run(&["still", p, "--around", "1", "--on", "#nope", "-o", still.to_str().unwrap()]);
    assert!(code == 2 && text.contains("nothing called #nope"), "{code} {text}");
    let (code, text) = run(&["still", p, "--at", "1", "--on", "#t", "-o", still.to_str().unwrap()]);
    assert!(code == 0 && still.is_file(), "{code} {text}");
    let sheet = d.join("m.png");
    let (code, text) = run(&["sheet", p, "--around", "1", "--on", "#t", "-o", sheet.to_str().unwrap()]);
    assert!(code == 0 && sheet.is_file(), "{code} {text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_picture_with_a_wrong_ending_is_refused() {
    let d = temp("badend");
    let f = d.join("f.html");
    std::fs::write(&f, FILM).unwrap();
    for (cmd, bad) in [("still", "x.svg"), ("still", "picture"), ("sheet", "x.gif"), ("look", "x.bmp")] {
        let to = d.join(bad);
        let (code, text) = run(&[cmd, f.to_str().unwrap(), "-o", to.to_str().unwrap()]);
        assert!(
            code == 2 && text.contains("must end in .png, .jpg, .jpeg or .webp") && !to.exists(),
            "{cmd} {bad}: code={code} exists={} text={text}",
            to.exists()
        );
    }
    for cmd in ["still", "sheet"] {
        let to = d.join("new").join("x.gif");
        let (code, text) = run(&[cmd, f.to_str().unwrap(), "--around", "1", "-o", to.to_str().unwrap()]);
        assert!(code == 2 && text.contains("must end in .png, .jpg, .jpeg or .webp") && !d.join("new").exists(), "{cmd}: {code} {text}");
    }
    let ok = d.join("UPPER.PNG");
    let (code, text) = run(&["still", f.to_str().unwrap(), "-o", ok.to_str().unwrap()]);
    assert!(code == 0 && ok.is_file(), "UPPER.PNG: {text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_draft_lets_nothing_fall_through_its_words() {
    let d = temp("falls");
    let start = |more: &str| {
        std::fs::write(d.join("brief.md"), format!("## 1. Northlight Studio (hiring)\n- **Shape:** Tall (1080x1920). **Length:** 12 seconds.\n- **On-screen words, in order:** \"We're hiring\" / \"Designer\" / \"Producer\" / \"Northlight Studio\"\n- **Colours:** plum (#3B1F4A), marigold (#FFC93C), cream (#FFF6E5)\n- **What is seen and moves:** A card drops in from the top and bounces on the floor.{more}\n")).unwrap();
        let f = d.join("film.html");
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (std::fs::read_to_string(&f).unwrap(), run(&["check", f.to_str().unwrap()]).1)
    };
    let top = |film: &str, who: &str| film.split(who).nth(1).and_then(|s| s.split("top: ").nth(1)).and_then(|s| s.split("px").next()).and_then(|v| v.parse::<f64>().ok()).unwrap();
    let (film, said) = start("");
    assert!(film.contains("lands=\"") && top(&film, ".word {") > top(&film, "#stage {"), "{film}");
    assert!(!said.contains(" covered "), "{said}");
    let (film, _) = start(" The words sit above the card.");
    assert!(top(&film, ".word {") < top(&film, "#stage {"), "{film}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_reader_that_stops_early_does_not_stop_the_program() {
    use std::process::Stdio;
    let d = temp("pipe");
    let f = d.join("f.html");
    std::fs::write(&f, FILM).unwrap();
    std::fs::write(d.join("bad.html"), FILM.replace("<h1", "<h7")).unwrap();
    let gone = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(&d).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        drop(c.stdout.take());
        drop(c.stderr.take());
        c.wait().unwrap().code()
    };
    assert_eq!(gone(&["render", "f.html", "f.html", "-o", "out", "--draft"]), Some(0));
    assert_eq!(gone(&["render", "f.html", "-o", "o.mp4", "--draft"]), Some(0));
    assert!(d.join("o.mp4").is_file() && d.join("out/f.mp4").is_file());
    assert_eq!(gone(&["guide"]), Some(0));
    assert_eq!(gone(&["check", "bad.html"]), Some(1));
    assert_eq!(gone(&["check", "none.html"]), Some(2));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_script_error_is_told_when_no_scene_was_made() {
    let d = temp("script-error");
    let f = d.join("f.html");
    let film = |script: &str| format!("<film width=\"320\" height=\"568\" fps=\"30\">\n{script}\n</film>");
    let emit = "emit(`<scene duration=\"2s\"><h1>Hi</h1></scene>`);";
    for (script, want) in [
        (format!("<script>\nconst d = {{ list: undefined }};\nd.list.forEach(x => x);\n{emit}\n</script>"), "cannot read property 'forEach' of undefined. It happened in film line 4: d.list.forEach(x => x);"),
        (format!("<script type=\"module\">\nconst d = await (await fetch(\"missing.json\")).json();\n{emit}\n</script>"), "\"missing.json\" was not found. It happened in film line 3"),
        (format!("<script src=\"gone.js\"></script><script>{emit}"), "gone.js"),
    ] {
        std::fs::write(&f, film(&script)).unwrap();
        for command in ["check", "why", "facts", "render"] {
            let (code, text) = run(&[command, f.to_str().unwrap()]);
            assert!(code != 0 && text.contains(want) && !text.contains("the film has no <scene>"), "{command}: {text}");
        }
        let (_, text) = run(&["check", f.to_str().unwrap(), "--json"]);
        let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert!(v["ok"] == false && v["problems"][0]["message"].as_str().unwrap().contains(want), "{text}");
    }
    for empty in ["", "<script>const a = 1;</script>", "<script>console.log(1)</script>"] {
        std::fs::write(&f, film(empty)).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 2 && text.contains("the film has no <scene>"), "{text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_in_comments_and_texts_do_not_change_how_a_script_runs() {
    let d = temp("paged");
    let f = d.join("f.html");
    let film = |script: &str| format!("<film width=\"320\" height=\"568\" fps=\"30\"><script>\n{script}\nemit(`<scene duration=\"${{w}}\"><h1>Hi</h1></scene>`);\n</script></film>");
    let quick = ["// the picture window of the slot", "/* document\n window */", "const a = 'window', b = \"it's a document\";", "const c = `window ${`document ${1 + 1}`} fetch`;", "const e = /window['\"`]/.test('x'), g = 4 / 2; // console", "const h = [1].map(x => /[/'\"]window/);"];
    for script in quick {
        std::fs::write(&f, film(&format!("{script}\nconst w = typeof document === 'undefined' ? '1s' : '3s';").replace("typeof document", "typeof globalThis['docu' + 'ment']"))).unwrap();
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "2"]);
        assert!(code == 2 && text.contains("the film ends at 1.00s"), "{script}: {text}");
    }
    for script in ["const n = `${window.innerWidth}`;", "const n = 4 / 2 / 1; window.x = 1;", "const n = { a: 1 }; // it's\nconsole.log(1);"] {
        std::fs::write(&f, film(&format!("{script}\nconst w = typeof globalThis['docu' + 'ment'] === 'undefined' ? '1s' : '3s';"))).unwrap();
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "2"]);
        assert!(code == 0, "{script}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

fn mark(d: &std::path::Path) {
    let p = image::RgbImage::from_fn(120, 60, |x, y| image::Rgb(match (x < 30, x >= 90, y < 30) { (true, _, true) => [220, 30, 30], (true, _, false) => [30, 180, 30], (_, true, _) => [30, 30, 220], _ => [240, 240, 240] }));
    p.save(d.join("p.png")).unwrap();
}

#[test]
fn a_slow_drift_is_told_as_movement() {
    let d = temp("drift");
    let f = d.join("f.html");
    mark(&d);
    let film = |far: f64, how: &str| format!("<film width=\"1080\" height=\"1920\" fps=\"30\"><style>@keyframes pan {{ from {{ transform: {how} }} to {{ transform: none }} }}</style><scene duration=\"3s\" style=\"padding: 0; display: block\"><img src=\"p.png\" style=\"position: absolute; left: -200px; top: 0px; width: 1480px; height: 1920px; animation: pan 3s linear both\"><h1 style=\"position: absolute; left: 80px; top: 1500px; font-size: 160px\">A title</h1></scene></film>").replace("FAR", &far.to_string());
    let motion = |text: String| {
        std::fs::write(&f, text).unwrap();
        run(&["motion", f.to_str().unwrap()]).1
    };
    let text = motion(film(70.0, "translateX(FARpx)"));
    assert!(text.contains("img  moves slowly, 6") && text.contains("px left") && text.contains("No stretch of a second or more without movement"), "{text}");
    let text = motion(film(0.0, "scale(1.05)"));
    assert!(text.contains("img  moves slowly") && text.contains("shrinking ×0.95"), "{text}");
    let text = motion(film(2.0, "translateX(FARpx)"));
    assert!(!text.contains("slowly") && text.contains("Nothing moves: 0.0–3.0 s"), "{text}");
    let text = motion(film(200.0, "translateX(FARpx)"));
    assert!(!text.contains("slowly") && text.contains("px left"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_picture_that_fills_the_frame_is_something_to_look_at() {
    let d = temp("fullpicture");
    let f = d.join("f.html");
    image::RgbImage::from_fn(540, 960, |x, y| image::Rgb([(x / 3) as u8, (y / 5) as u8, 90])).save(d.join("p.png")).unwrap();
    let check = |inner: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1920\" fps=\"30\"><scene duration=\"4s\" style=\"padding: 0; display: block\">{inner}<h1 style=\"position: absolute; left: 80px; top: 1500px; font-size: 160px; color: #fff\">A title</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let codes = ["lopsided", "hollow", "small ", "first-frame"];
    let full = "<img src=\"p.png\" style=\"position: absolute; left: 0px; top: 0px; width: 1080px; height: 1920px\">";
    for inner in [full.to_string(), format!("<div style=\"position: absolute; left: 0; top: 0; width: 1080px; height: 1920px; overflow: hidden\">{}</div>", full.replace("width: 1080px", "width: 1300px"))] {
        let text = check(&inner);
        assert!(codes.iter().all(|c| !text.contains(&format!("warning {c}"))), "{text}");
    }
    let text = check("<div style=\"position: absolute; left: 0; top: 0; width: 1080px; height: 1920px; background: #334\"></div>");
    assert!(codes.iter().all(|c| text.contains(&format!("warning {c}"))), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn object_position_chooses_the_part_that_stays() {
    let d = temp("position");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    mark(&d);
    std::fs::write(d.join("v.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 120 60\"><rect width=\"120\" height=\"60\" fill=\"#f0f0f0\"/><rect width=\"30\" height=\"60\" fill=\"#dc1e1e\"/><rect x=\"90\" width=\"30\" height=\"60\" fill=\"#1e1edc\"/></svg>").unwrap();
    let film = |file: &str, css: &str| format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #000 }}</style><scene duration=\"1s\" style=\"padding: 0; display: block\"><img src=\"{file}\" style=\"position: absolute; left: 0; top: 0; {css}\"></scene></film>");
    let at = |file: &str, css: &str, x: u32, y: u32| {
        std::fs::write(&f, film(file, css)).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let c = image::open(&p).unwrap().to_rgb8().get_pixel(x, y).0;
        if c.iter().all(|v| *v > 200) { "white" } else if c.iter().all(|v| *v < 25) { "none" } else if c[0] > 150 { "red" } else if c[2] > 150 { "blue" } else { "green" }
    };
    let square = "width: 400px; height: 400px; object-fit: cover; object-position:";
    for file in ["p.png", "v.svg"] {
        assert_eq!(at(file, &square.replace("object-position:", ""), 200, 100), "white");
        for (place, want) in [("left", "red"), ("right", "blue"), ("0% 50%", "red"), ("top right", "blue"), ("center left", "red"), ("0px", "red"), ("-400px 0", "blue"), ("bottom", "white")] {
            assert_eq!(at(file, &format!("{square} {place}"), if want == "blue" { 350 } else { 50 }, 100), want, "{file} {place}");
        }
        let whole = "width: 400px; height: 400px; object-fit: contain; object-position:";
        assert_eq!((at(file, &format!("{whole} top"), 20, 20), at(file, &format!("{whole} top"), 20, 300), at(file, &format!("{whole} bottom"), 380, 380)), ("red", "none", "blue"));
    }
    std::fs::write(&f, film("p.png", "width: 400px; height: 400px; object-position: left 20px top 10px")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("object-position: left 20px top 10px is not supported. Use one or two places"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_script_that_reads_data_can_also_make_a_video() {
    let d = temp("data-video");
    let f = d.join("f.html");
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=red:s=160x120:r=30:d=2", "-pix_fmt", "yuv420p"]).arg(d.join("c.mp4")).status().unwrap();
    assert!(made.success());
    mark(&d);
    std::fs::write(d.join("reel.json"), r#"{"slots": [{"clip": "c.mp4"}, {"photo": "p.png"}]}"#).unwrap();
    std::fs::write(&f, r#"<film width="320" height="240" fps="30"><script type="module">

const d = await (await fetch("reel.json")).json();
for (const s of d.slots) emit(`<scene duration="1s" style="padding: 0; display: block">${s.clip ? `<video src="${s.clip}" style="width: 320px; height: 240px"></video>` : `<img src="${s.photo}" style="width: 320px; height: 240px; object-position: right">`}</scene>`);
</script></film>"#).unwrap();
    let (code, text) = run(&["facts", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let p = d.join("s.png");
    let at = |t: &str| {
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", t, "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&p).unwrap().to_rgb8().get_pixel(300, 120).0
    };
    let (one, two) = (at("0.5"), at("1.5"));
    assert!(one[0] > 200 && one[2] < 60 && two[2] > 180 && two[0] < 80, "{one:?} {two:?}");
    std::fs::write(&f, r#"<film width="320" height="240" fps="30"><scene duration="1s" id="s"><h1>Hi</h1></scene><script>document.querySelector('#s').appendChild(document.createElement('video'));</script></film>"#).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("give it to emit("), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn stale_sees_the_files_a_script_reads() {
    let d = temp("stale-script");
    let film = |script: &str| format!("<film width=\"320\" height=\"240\" fps=\"30\">{script}</film>");
    std::fs::write(d.join("d.js"), "const R = { title: \"Old words\" };\n").unwrap();
    std::fs::write(d.join("reel.json"), "{\n  \"title\": \"Old words\"\n}\n").unwrap();
    std::fs::write(d.join("a.html"), film("<script src=\"d.js\"></script><script>emit(`<scene duration=\"1s\"><h1>${R.title}</h1></scene>`)</script>")).unwrap();
    std::fs::write(d.join("b.html"), film("<script type=\"module\">const R = await (await fetch(\"reel.json\")).json(); emit(`<scene duration=\"1s\"><h1>${R.title}</h1></scene>`)</script>")).unwrap();
    let here = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).current_dir(&d).args(args).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
    };
    for f in ["a", "b"] {
        let (code, text) = here(&["render", &format!("{f}.html"), "-o", &format!("{f}.mp4"), "--draft"]);
        assert_eq!(code, Some(0), "{text}");
    }
    let (code, text) = here(&["stale", "."]);
    assert!(code == Some(0) && text.contains("2 videos say what their sources say") && text.contains("0 out of date"), "{text}");
    std::fs::write(d.join("d.js"), "const R = { title: \"New words\" };\n").unwrap();
    std::fs::write(d.join("reel.json"), "{\n  \"title\": \"New words\"\n}\n").unwrap();
    let (code, text) = here(&["stale", "."]);
    assert!(code == Some(1) && text.contains("2 out of date") && text.contains("d.js, which the film's script reads, has changed. The first change is in line 1") && text.contains("The first change is in line 2: was \"\"title\": \"Old words\"\", now \"\"title\": \"New words\"\"") && text.matches("on screen 0.0–1.0 s").count() == 2, "{text}");
    let (code, text) = here(&["refresh", ".", "-o", "new"]);
    assert!(code == Some(0) && d.join("new/a.mp4").is_file() && d.join("new/b.mp4").is_file(), "{text}");
    let (code, text) = here(&["stale", "."]);
    assert!(code == Some(0), "{text}");
    std::fs::remove_file(d.join("reel.json")).unwrap();
    let (code, text) = here(&["stale", "."]);
    assert!(code == Some(1) && text.contains("reel.json is gone or can't be read. The film's script reads it") && text.contains("1 with a source that is gone"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

fn tagged(p: &image::RgbImage, turn: u8, to: &std::path::Path) {
    let mut data = std::io::Cursor::new(vec![]);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 95).encode_image(p).unwrap();
    let data = data.into_inner();
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    exif.extend([turn, 0, 0, 0, 0, 0, 0]);
    let mut out = data[..2].to_vec();
    out.extend([0xff, 0xe1]);
    out.extend(((exif.len() + 2) as u16).to_be_bytes());
    out.extend(exif);
    out.extend(&data[2..]);
    std::fs::write(to, out).unwrap();
}

#[test]
fn a_photo_from_a_phone_stands_upright() {
    use image::imageops::{flip_horizontal, rotate90, rotate180, rotate270};
    let d = temp("exif");
    mark(&d);
    let real = image::open(d.join("p.png")).unwrap().to_rgb8();
    let stored = [real.clone(), flip_horizontal(&real), rotate180(&real), flip_horizontal(&rotate180(&real)), flip_horizontal(&rotate90(&real)), rotate270(&real), flip_horizontal(&rotate270(&real)), rotate90(&real)];
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let film = |inner: &str| format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #000 }}</style><scene duration=\"1s\" style=\"padding: 0; display: block\">{inner}</scene></film>");
    for (i, s) in stored.iter().enumerate() {
        tagged(s, i as u8 + 1, &d.join("t.jpg"));
        for inner in [
            "<img id=\"pic\" src=\"t.jpg\" style=\"position: absolute; left: 0; top: 0; width: 400px\">",
            "<world light=\"day\" camera=\"0 0 10\" look=\"0 0 0\" fov=\"40\" style=\"position: absolute; inset: 0px\"><mesh id=\"pic\" shape=\"box\" size=\"6 3 0.1\" texture=\"t.jpg\"/></world>",
        ] {
            std::fs::write(&f, film(inner)).unwrap();
            let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", p.to_str().unwrap()]);
            assert_eq!(code, 0, "{text}");
            let px = image::open(&p).unwrap().to_rgb8();
            let flat = !inner.contains("<world");
            let at = |x: f64, y: f64| if flat { px.get_pixel((x * 400.0) as u32, (y * 200.0) as u32).0 } else { px.get_pixel((200.0 + (x - 0.5) * 300.0) as u32, (200.0 + (y - 0.5) * 150.0) as u32).0 };
            let top = |c: [u8; 3]| (0..3).max_by_key(|k| c[*k]).unwrap();
            assert_eq!((top(at(0.1, 0.2)), top(at(0.1, 0.8)), top(at(0.9, 0.5))), (0, 1, 2), "orientation {} in {inner}", i + 1);
            if inner.starts_with("<img") {
                assert!(run(&["facts", f.to_str().unwrap(), "--at", "0.5"]).1.contains("400×200"), "orientation {}", i + 1);
            }
        }
    }
    let mut heic = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic".to_vec();
    heic.extend([0; 64]);
    std::fs::write(d.join("IMG 1.HEIC"), heic).unwrap();
    std::fs::write(&f, film("<img src=\"IMG 1.HEIC\" style=\"width: 400px\">")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    let tools: &[&str] = if cfg!(target_os = "macos") { &["sips -s format jpeg \"IMG 1.HEIC\" --out \"IMG 1.jpg\""] } else { &["ffmpeg -i \"IMG 1.HEIC\" -frames:v 1 -q:v 2 \"IMG 1.jpg\"", "magick \"IMG 1.HEIC\" \"IMG 1.jpg\"", "heif-convert \"IMG 1.HEIC\" \"IMG 1.jpg\""] };
    assert!(code == 1 && tools.iter().any(|t| text.contains(t)), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn emit_can_write_a_drawing_function() {
    let d = temp("emit-draw");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let dot = "<script>function dot(t) { return `<circle cx=\"${100 + 100 * t}\" cy=\"200\" r=\"60\" fill=\"#dc1e1e\"/>` }</script>";
    let page = "<script>const seen = document.querySelector('film').getAttribute('width');</script>";
    let inside = "<scene duration=\"2s\" style=\"padding: 0\"><script>emit(`<svg viewBox=\"0 0 400 400\" style=\"width: 400px; height: 400px\"><g><draw js=\"dot\"/></g></svg>`)</script></scene>";
    let whole = "<script>emit(`<scene duration=\"2s\" style=\"padding: 0\"><svg viewBox=\"0 0 400 400\" style=\"width: 400px; height: 400px\"><draw js=\"dot\"></draw></svg></scene>`)</script>";
    for body in [format!("{dot}{inside}"), format!("{dot}{whole}"), format!("{page}{dot}{inside}"), format!("{page}{dot}{whole}")] {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #000 }}</style>{body}</film>")).unwrap();
        for (at, x, other) in [("0", 100, 300), ("1.9", 290, 100)] {
            let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "--big", "-o", p.to_str().unwrap()]);
            assert_eq!(code, 0, "{text}\n{body}");
            let px = image::open(&p).unwrap().to_rgb8();
            assert!(px.get_pixel(x, 200).0[0] > 150 && px.get_pixel(other, 200).0[0] < 40, "{at} {body}");
        }
    }
    std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\">{}</film>", inside.replace("js=\"dot\"", "js=\"gone\""))).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("js=\"gone\" is not a function"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_fitted_text_stays_inside_its_height() {
    let d = temp("fit-height");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let low = |css: &str| {
        std::fs::write(&f, format!("<film width=\"600\" height=\"600\" fps=\"30\"><style>film {{ background: #000; color: #fff }}</style><scene duration=\"1s\" style=\"padding: 0; display: block\"><h1 fit=\"2\" style=\"position: absolute; left: 20px; top: 20px; width: 560px; {css}\">Fresh bread every single day</h1></scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let px = image::open(&p).unwrap().to_rgb8();
        px.enumerate_pixels().filter(|x| x.2.0[0] > 128).map(|x| x.1).max().unwrap()
    };
    let free = low("");
    assert!(free > 110, "{free}");
    for css in ["max-height: 80px", "height: 80px", "max-height: 100px; padding: 10px 0", "max-height: 80px; line-height: 1.4"] {
        let got = low(css);
        assert!((60..=112).contains(&got), "{css}: {got}");
    }
    assert_eq!(low("max-height: 500px"), free);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_value_is_written_once_at_the_top() {
    let d = temp("values");
    let f = d.join("f.html");
    let name = f.to_str().unwrap();
    let film = |top: &str| format!("<film width=\"1080\" height=\"1080\" fps=\"30\">{top}<style>h1 {{ color: {{{{ink}}}} }}</style><scene duration=\"2s\"><h1 id=\"a\">{{{{headline}}}}</h1><p id=\"b\">{{{{Headline | other}}}}</p></scene></film>");
    std::fs::write(&f, film("\n<source name=\"headline\" value=\"Bread & butter > jam at 6?src=1\"/>\n<source name=\"ink\" value='#123456'/>\n")).unwrap();
    let facts = |more: &[&str]| {
        let (code, text) = run(&[&["facts", name, "--at", "1"], more].concat());
        assert_eq!(code, 0, "{text}");
        text
    };
    assert_eq!(facts(&[]).matches("Bread & butter > jam at 6?src=1").count(), 2, "{}", facts(&[]));
    assert_eq!(facts(&["--set", "headline=Soup"]).matches("Soup").count(), 2);
    std::fs::write(d.join("rows.csv"), "headline,ink\nCake,#ff0000\n,#00ff00\n").unwrap();
    let rows = d.join("rows.csv");
    assert_eq!(facts(&["--data", rows.to_str().unwrap(), "--row", "1"]).matches("Cake").count(), 2);
    assert_eq!(facts(&["--data", rows.to_str().unwrap(), "--row", "2"]).matches("Bread & butter").count(), 2);
    let out = d.join("f.mp4");
    let (code, text) = run(&["render", name, "--draft", "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    assert!(!d.join("f.said.json").exists());
    let (code, text) = run(&["stale", d.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    for (top, want) in [
        ("<source name=\"headline\" value=\"x\" from=\"a.json\"/>", "has value and from"),
        ("<source name=\"headline\" value=\"5\" as=\"$0\"/>", "has value and as"),
        ("<source name=\"headline\"/>", "<source name=\"headline\" value=\"…\"/>, or from and at"),
        ("<source name=\"headline\" value=\"a\"/>", "<source name=\"ink\" value=\"…\"/>"),
    ] {
        std::fs::write(&f, film(top)).unwrap();
        let (code, text) = run(&["check", name]);
        assert!(code == 2 && text.contains(want), "{want}: {code} {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_script_can_write_sound_and_scenes_together() {
    let d = temp("emit-audio");
    let f = d.join("f.html");
    std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=440:d=1", d.join("a.wav").to_str().unwrap()]).status().unwrap();
    for audio in ["<audio src=\"a.wav\"/>", "<audio src=\"a.wav\"></audio>"] {
        std::fs::write(&f, format!("<film width=\"320\" height=\"240\" fps=\"30\"><script>document.createElement('canvas'); emit(`{audio}<scene duration=\"1s\"><h1>Hello</h1></scene>`);</script></film>")).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && text.contains("film length 1.00 s"), "{text}");
        let out = d.join("f.mp4");
        let (code, text) = run(&["render", f.to_str().unwrap(), "--draft", "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let said = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=codec_type", "-of", "csv=p=0", out.to_str().unwrap()]).output().unwrap();
        assert!(String::from_utf8_lossy(&said.stdout).contains("audio"));
        std::fs::remove_file(out).unwrap();
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_in_3d_fit_a_width() {
    let d = temp("fit-3d");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let wide = |fit: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"200\" fps=\"30\"><style>film {{ background: #000 }}</style><scene duration=\"1s\" style=\"padding: 0\"><world light=\"day\" background=\"#000000\" camera=\"0 0.4 12\" look=\"0 0.4 0\" fov=\"40\" style=\"position: absolute; inset: 0px\"><text size=\"1\" {fit} color=\"#ff2020\" edge=\"#ff2020\">Harbor bakery</text></world></scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let px = image::open(&p).unwrap().to_rgb8();
        let xs: Vec<u32> = px.enumerate_pixels().filter(|x| x.2.0[0] > 90 && x.2.0[1] < 80).map(|x| x.0).collect();
        (xs.iter().max().unwrap() - xs.iter().min().unwrap()) as f64
    };
    let (own, half, more) = (wide(""), wide("fit=\"3\""), wide("fit=\"30\""));
    let unit = 200.0 / (2.0 * 12.0 * 20f64.to_radians().tan());
    assert!((half - 3.0 * unit).abs() < unit * 0.25 && own > half * 1.5 && (own - more).abs() < 1.5, "{own} {half} {more} {unit}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_picture_can_be_stretched_and_a_glow_can_have_a_size() {
    let d = temp("stretch");
    mark(&d);
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let shot = |inner: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>film {{ background: #000 }}</style><scene duration=\"1s\" style=\"padding: 0; display: block\">{inner}</scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&p).unwrap().to_rgb8()
    };
    let px = shot("<img src=\"p.png\" style=\"position: absolute; left: 0; top: 0; width: 400px; height: 400px; object-fit: fill\">");
    let (left, right) = (px.get_pixel(20, 20).0, px.get_pixel(380, 380).0);
    assert!(left[0] > 150 && left[2] < 90 && right[2] > 150 && right[0] < 90, "{left:?} {right:?}");
    let glow = |size: &str| {
        let px = shot(&format!("<div style=\"position: absolute; left: 0; top: 0; width: 400px; height: 400px; background: radial-gradient({size}, #fff 0%, #fff 99%, #000 100%)\"></div>"));
        let lit = |x: u32, y: u32| px.get_pixel(x, y).0[0] > 128;
        (lit(290, 200), lit(310, 200), lit(200, 230), lit(200, 250))
    };
    assert_eq!(glow("25% 10% at 50% 50%"), (true, false, true, false));
    assert_eq!(glow("ellipse 100px 40px at center"), (true, false, true, false));
    assert_eq!(glow("circle 100px at 50% 50%"), (true, false, true, true));
    for (css, want) in [("background: radial-gradient(ellipse 100px, #fff, #000)", "\"ellipse 100px\" is not a size here"), ("opacity: {0.5 + 0.5*sin(t)}", "For an element use @keyframes")] {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"1s\"><h1 style=\"{css}\">Hello</h1></scene></film>")).unwrap();
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 1 && text.contains(want), "{text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

fn shot(d: &std::path::Path, name: &str, more: &[&str]) {
    let picture = "color=c=0x303030:s=320x180:r=30:d=6,format=gbrp,drawbox=x=0:y=0:w=80:h=90:c=0xE02020:t=fill,drawbox=x=0:y=90:w=320:h=90:c=white:t=fill:enable='between(mod(t,1),0,0.0999)*gte(t,0.9)',scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv";
    let sound = "aevalsrc='0.5*sin(2*PI*1000*t)*lt(mod(t,1),0.1)*gte(t,0.9)':s=48000:d=6";
    let base = d.join("base.mp4");
    if !base.exists() {
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", picture, "-f", "lavfi", "-i", sound, "-c:v", "libx264", "-crf", "10", "-c:a", "aac"]).arg(&base).status().unwrap().success());
    }
    if !more.is_empty() {
        assert!(Command::new("ffmpeg").current_dir(d).args(["-v", "error", "-y"]).args(more).arg(name).status().unwrap().success(), "{name}");
    }
}

fn beats(video: &std::path::Path) -> (Vec<f64>, Vec<f64>) {
    let raw = |args: &[&str]| Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(video).args(args).arg("-").output().unwrap().stdout;
    let light: Vec<u8> = raw(&["-vf", "scale=8:8:flags=area,format=gray", "-f", "rawvideo"]).chunks(64).map(|c| (c.iter().map(|v| *v as usize).sum::<usize>() / 64) as u8).collect();
    let mid = (*light.iter().max().unwrap() as f64 + *light.iter().min().unwrap() as f64) / 2.0;
    let flashes = (1..light.len()).filter(|i| light[*i] as f64 > mid && light[*i - 1] as f64 <= mid).map(|i| i as f64 / 30.0).collect();
    let sound: Vec<f64> = raw(&["-ac", "1", "-ar", "48000", "-f", "s16le"]).as_chunks::<2>().0.iter().map(|b| (i16::from_le_bytes(*b) as f64).abs()).collect();
    let top = sound.iter().copied().fold(1.0, f64::max);
    let (mut last, mut beeps) = (-1.0, vec![]);
    for (i, _) in sound.iter().enumerate().filter(|s| *s.1 > top * 0.25) {
        let t = i as f64 / 48000.0;
        if t - last > 0.2 {
            beeps.push(t);
        }
        last = t;
    }
    (flashes, beeps)
}

#[test]
fn footage_keeps_picture_and_sound_together_whatever_the_camera_wrote() {
    let d = temp("sync");
    shot(&d, "", &[]);
    shot(&d, "turned.mp4", &["-display_rotation", "90", "-i", "base.mp4", "-c", "copy"]);
    shot(&d, "uneven.mp4", &["-i", "base.mp4", "-vf", "select='not(mod(floor(n/7),3)*mod(n,2))+eq(mod(n,30),0)'", "-fps_mode", "vfr", "-c:v", "libx264", "-c:a", "copy"]);
    shot(&d, "late.mp4", &["-i", "base.mp4", "-itsoffset", "0.4", "-i", "base.mp4", "-map", "0:v", "-map", "1:a", "-c", "copy"]);
    shot(&d, "early.mp4", &["-itsoffset", "0.4", "-i", "base.mp4", "-i", "base.mp4", "-map", "0:v", "-map", "1:a", "-c", "copy"]);
    shot(&d, "wide.mov", &["-i", "base.mp4", "-vf", "scale=240:180,setsar=4/3", "-c:v", "libx264", "-c:a", "pcm_s16be"]);
    shot(&d, "odd.mp4", &["-i", "base.mp4", "-vf", "scale=303:171,setsar=1,format=yuv444p", "-c:v", "libx264", "-c:a", "copy"]);
    let f = d.join("f.html");
    let o = d.join("o.mp4");
    for (name, more, apart) in [("base.mp4", "", 0.0), ("base.mp4", "skip=\"0.7s\"", 0.0), ("base.mp4", "loop skip=\"3.5s\"", 0.0), ("turned.mp4", "", 0.0), ("uneven.mp4", "skip=\"0.5s\"", 0.0), ("late.mp4", "", 0.4), ("late.mp4", "skip=\"0.2s\"", 0.4), ("early.mp4", "", -0.4), ("wide.mov", "", 0.0), ("odd.mp4", "", 0.0)] {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"4s\"><video src=\"{name}\" volume=\"1\" {more} style=\"position: absolute; left: 0px; top: 0px; width: 320px; height: 320px\"></video></scene></film>")).unwrap();
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", o.to_str().unwrap(), "--draft"]);
        assert!(code == 0, "{name} {text}");
        let (flashes, beeps) = beats(&o);
        assert!(flashes.len() > 2, "{name} {flashes:?}");
        for t in flashes.iter().filter(|t| (0.5..3.4).contains(*t)) {
            let off = beeps.iter().map(|b| b - t - apart).min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
            assert!(off.abs() < 0.021, "{name} {more}: sound {:.0} ms from the picture at {t:.2} s; {flashes:?} {beeps:?}", off * 1000.0);
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn footage_has_its_own_colours_and_shape() {
    let d = temp("look");
    shot(&d, "", &[]);
    shot(&d, "turned.mp4", &["-display_rotation", "90", "-i", "base.mp4", "-c", "copy"]);
    shot(&d, "wide.mov", &["-i", "base.mp4", "-vf", "scale=240:180,setsar=4/3", "-c:v", "libx264", "-c:a", "copy"]);
    let near = |name: &str, x: u32, y: u32, want: [u8; 3]| {
        let (f, o) = (d.join("f.html"), d.join("o.png"));
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"1s\"><video src=\"{name}\" volume=\"0\" style=\"position: absolute; left: 0px; top: 0px; width: 160px\"></video></scene></film>")).unwrap();
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", o.to_str().unwrap()]);
        assert!(code == 0, "{text}");
        let p = image::open(&o).unwrap().to_rgb8().get_pixel(x, y).0;
        assert!(p.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 6), "{name} {x},{y}: {p:?} is not {want:?}");
        run(&["facts", f.to_str().unwrap()]).1
    };
    let (red, grey) = ([224, 32, 32], [48, 48, 48]);
    near("base.mp4", 20, 20, red);
    near("wide.mov", 20, 80, grey);
    let text = near("turned.mp4", 20, 270, red);
    assert!(text.contains("turned upright from its 90° tag"), "{text}");
    for (light, code, white) in [("HLG", "arib-std-b67", 0.75), ("PQ", "smpte2084", 0.5807)] {
        let level = (white * 65535.0) as u16;
        let raw: Vec<u8> = (0..320 * 180 * 3 * 30).flat_map(|_| level.to_le_bytes()).collect();
        std::fs::write(d.join("white.raw"), raw).unwrap();
        let args = format!("log-level=error:colorprim=bt2020:transfer={code}:colormatrix=bt2020nc");
        let made = Command::new("ffmpeg").current_dir(&d).args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb48le", "-s", "320x180", "-r", "30", "-i", "white.raw", "-vf", "scale=out_color_matrix=bt2020:out_range=tv,format=yuv420p10le", "-c:v", "libx265", "-x265-params", &args, "-tag:v", "hvc1", "-color_primaries", "bt2020", "-color_trc", code, "-colorspace", "bt2020nc", "hdr.mov"]).status().unwrap();
        if made.success() {
            let text = near("hdr.mov", 20, 20, [247, 247, 247]);
            assert!(text.contains(&format!("HDR ({light}) brought down")), "{text}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_video_that_would_be_silent_says_so_and_pieces_of_it_end_where_they_are_told() {
    let d = temp("silent");
    shot(&d, "", &[]);
    shot(&d, "mute.mp4", &["-i", "base.mp4", "-an", "-c:v", "copy"]);
    shot(&d, "still.mp4", &["-i", "base.mp4", "-af", "volume=0", "-c:v", "copy"]);
    let words: Vec<String> = (0..5).map(|i| format!("[\"word{i}\", {}, {}]", i, i as f64 + 0.9)).collect();
    std::fs::write(d.join("w.json"), format!("{{\"words\": [{}], \"length\": 6}}", words.join(","))).unwrap();
    let f = d.join("f.html");
    let ask = |command: &str, body: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"568\" fps=\"30\"><scene id=\"a\" duration=\"4s\">{}</scene></film>", body.replace("<video", "<video style=\"position: absolute; inset: 0px; width: 320px; height: 568px\""))).unwrap();
        run(&[command, f.to_str().unwrap()])
    };
    let (code, text) = ask("check", "<video src=\"base.mp4\"></video>");
    assert!(code == 0 && text.contains("silent-video") && text.contains("To hear it add volume=\"1\"") && text.contains("volume=\"0\" says so"), "{text}");
    assert!(!text.contains("first-frame") && !text.contains("small ["), "{text}");
    assert!(ask("facts", "<video src=\"base.mp4\"></video>").1.contains("0.00–4.00 s shows 0.00–4.00 s of its 6.00 s; SILENT, but the file has sound"));
    for body in ["<video src=\"base.mp4\" volume=\"1\"></video>", "<video src=\"base.mp4\" volume=\"0\"></video>", "<video src=\"base.mp4\" volume=\"0\" speed=\"1.4\"></video>", "<video src=\"mute.mp4\"></video>", "<video src=\"still.mp4\"></video>", "<video src=\"base.mp4\"></video><audio src=\"base.mp4\"></audio>"] {
        let (code, text) = ask("check", body);
        assert!(code == 0 && !text.contains("silent-video"), "{body}\n{text}");
    }
    let fast = ask("check", "<video src=\"base.mp4\" speed=\"1.4\"></video>").1;
    assert!(fast.contains("can't play at speed 1.4: to hear it take out speed"), "{fast}");
    let (code, text) = ask("check", "<video src=\"base.mp4\" volume=\"1\"></video><captions words=\"w.json\"></captions>");
    assert!(code == 0 && !text.contains("never-plays"), "{text}");
    let two = |start: &str| format!("<video src=\"base.mp4\" volume=\"1\" until=\"1.5s\"></video><video src=\"base.mp4\" volume=\"1\" at=\"1.5s\" {start} skip=\"3.2s\"></video><captions words=\"w.json\" until=\"1.5s\"></captions><captions words=\"w.json\" at=\"1.5s\" {start} skip=\"3.2s\"></captions>");
    let (code, text) = ask("check", &two("start=\"1.5s\""));
    assert!(code == 0 && !text.contains("late-start"), "{text}");
    for t in ["1.4667", "1.5", "1.5333"] {
        let p = d.join("join.png");
        run(&["still", f.to_str().unwrap(), "--at", t, "-o", p.to_str().unwrap()]);
        let p = image::open(&p).unwrap().to_rgb8().get_pixel(200, 60).0;
        assert!(p.iter().all(|v| v.abs_diff(48) < 6), "the join shows the ground at {t} s: {p:?}");
    }
    let read = run(&["read", f.to_str().unwrap()]).1;
    assert!(read.contains("word0") && read.contains("word4") && !read.contains("word2") && !read.contains("word3"), "{read}");
    let o = d.join("o.mp4");
    assert!(run(&["render", f.to_str().unwrap(), "-o", o.to_str().unwrap(), "--draft"]).0 == 0);
    let beeps = beats(&o).1;
    let want = [1.0, 2.3, 3.3];
    assert!(beeps.len() == 3 && beeps.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.02), "{beeps:?}");
    let text = ask("check", &two("").replace("3.2s", "1.2s")).1;
    assert!(text.contains("the first picture seen is 2.70 s into the file, not 1.20 s. To begin at 1.20 s add start=\"1.5s\""), "{text}");
    let (code, text) = ask("check", "<video src=\"base.mp4\" volume=\"0\" skip=\"3.5s\" at=\"2s\"></video>");
    assert!(code == 1 && text.contains("Add start=\"2s\": then it begins at 3.50 s") && !text.contains("late-start"), "{text}");
    let (code, text) = ask("check", "<video src=\"base.mp4\" volume=\"0\" skip=\"4s\" until=\"3s\"></video>");
    assert!(code == 1 && text.contains("ends after 2.0 s but it is shown until 3.0 s. Add loop, or until=\"2.0s\""), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn footage_is_cut_by_what_is_said_and_everything_follows() {
    let d = temp("said");
    let said = [("Open", 0.5, 0.8, 300), ("the", 0.9, 1.1, 400), ("box.", 1.2, 1.5, 500), ("Um,", 2.4, 2.7, 600), ("then", 4.0, 4.3, 700), ("turn", 4.4, 4.7, 800), ("it", 4.8, 5.0, 900), ("on.", 5.1, 5.5, 1000)];
    let tone = said.iter().map(|(_, a, b, hz)| format!("0.4*sin(2*PI*{hz}*t)*between(t,{a},{b})*min(1,(t-{a})*100)*min(1,({b}-t)*100)")).collect::<Vec<_>>().join("+");
    let made = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=s=320x240:d=7:r=30", "-f", "lavfi", "-i", &format!("aevalsrc='{tone}':s=48000:d=7"), "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "pcm_s16le"]).arg(d.join("t.mov")).status().unwrap();
    assert!(made.success());
    let list: Vec<String> = said.iter().map(|w| format!("[\"{}\", {}, {}]", w.0, w.1, w.2)).collect();
    std::fs::write(d.join("t.json"), format!("{{\"words\": [{}], \"length\": 7}}", list.join(","))).unwrap();
    let f = d.join("f.html");
    let write = |more: &str, rest: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"568\" fps=\"30\"><scene id=\"a\" duration=\"video\"><video src=\"t.mov\" words=\"t.json\" {more} style=\"position: absolute; inset: 0px; width: 320px; height: 568px; object-fit: cover\"></video>{rest}</scene></film>")).unwrap();
    let p = f.to_str().unwrap();
    write("keep=\"then .. on | open the box\"", "<captions></captions><h1 at=\"box\" style=\"animation: fade 0.1s\">Here</h1>");
    let (code, text) = run(&["check", p]);
    assert!(code == 0 && !text.contains("loud-cut") && !text.contains("silent-video"), "{text}");
    let facts = run(&["facts", p]).1;
    assert!(facts.contains("of its 7.00 s kept in 2 pieces") && facts.contains("\"then turn it on.\"") && facts.contains("\"Open the box.\"") && facts.contains("no words") && facts.contains("\"Um,\"") && facts.contains("the picture changes by") && facts.contains("punch=\"1.08\""), "{facts}");
    let o = d.join("o.mp4");
    assert!(run(&["render", p, "-o", o.to_str().unwrap(), "--draft"]).0 == 0);
    let raw = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&o).args(["-ac", "1", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap().stdout;
    let raw: Vec<f64> = raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) as f64).collect();
    let power = |hz: f64, a: f64, b: f64| {
        let part = &raw[(a * 48000.0) as usize..((b * 48000.0) as usize).min(raw.len())];
        let (c, s) = part.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, v)| { let w = std::f64::consts::TAU * hz * i as f64 / 48000.0; (c + v * w.cos(), s + v * w.sin()) });
        (c * c + s * s).sqrt() / part.len() as f64
    };
    let order: Vec<i32> = (0..(raw.len() / 4800)).filter_map(|k| {
        let (a, b) = (k as f64 * 0.1, k as f64 * 0.1 + 0.1);
        let best = said.iter().map(|w| (w.3, power(w.3 as f64, a, b))).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
        (best.1 > 0.05).then_some(best.0)
    }).collect();
    let mut order = order;
    order.dedup();
    assert_eq!(order, [700, 800, 900, 1000, 300, 400, 500], "the film must say the kept words, in the order asked for");
    let read = run(&["read", p]).1;
    assert!(read.contains("then turn it on.") && read.contains("Open the box.") && !read.contains("Um"), "{read}");
    write("keep=\"open the | then\" punch=\"1.2\"", "<captions src=\"t.mov\"></captions>");
    let read = run(&["read", p]).1;
    assert!(read.contains("Open the") && read.contains("then") && !read.contains("box") && !read.contains("turn"), "captions must follow the new cut: {read}");
    assert!(!run(&["facts", p]).1.contains("shown ×"), "pieces under 4 s keep their size");
    for (more, want) in [("keep=\"open the bag\"", "The nearest is \"Open the box.\" at 0.50–1.50 s"), ("keep=\"then\" skip=\"1s\"", "skip does not work together")] {
        write(more, "");
        let (code, text) = run(&["check", p]);
        assert!(code == 1 && text.contains(want), "{text}");
    }
    write("keep=\"open the box | 2.8s-3.8s\" pauses=\"out\"", "");
    let (code, text) = run(&["check", p]);
    assert!(code == 0 && text.matches("2.8s-3.8s of \"t.mov\" stays whole").count() == 1, "{text}");
    write("keep=\"open the box | then turn it on\" pauses=\"out\"", "");
    assert!(!run(&["check", p]).1.contains("whole, because"));
    let seen = |more: &str| {
        write(more, "");
        let png = d.join("pauses.png");
        assert!(run(&["still", p, "--at", "1", "-o", png.to_str().unwrap()]).0 == 0);
        std::fs::read(png).unwrap()
    };
    assert!(seen("") == seen("pauses=\"no\""), "an unclear pauses= must leave the video as it is");
    let (_, text) = run(&["check", p]);
    assert!(text.contains("warning no-effect [video] pauses=\"no\" does nothing: write pauses=\"out\""), "{text}");
    write("drop=\"um\" pauses=\"out\"", "<captions></captions>");
    let facts = run(&["facts", p]).1;
    assert!(run(&["check", p]).0 == 0 && facts.contains("\"Um,\""), "{facts}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_cut_in_the_middle_of_a_tone_makes_no_click_and_music_goes_down_under_footage() {
    let d = temp("click");
    let ff = |args: &[&str], out: &str| assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(d.join(out)).status().unwrap().success());
    ff(&["-f", "lavfi", "-i", "color=c=gray:s=320x240:d=6:r=30", "-f", "lavfi", "-i", "sine=f=220:d=6:r=48000", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "pcm_s16le"], "t.mov");
    ff(&["-f", "lavfi", "-i", "sine=f=1500:d=6:r=48000"], "m.wav");
    std::fs::write(d.join("t.json"), "{\"words\": [[\"one\", 0.5, 1.0], [\"two\", 1.0, 1.517], [\"three\", 1.517, 2.5], [\"four\", 3.1, 4.003], [\"five\", 4.003, 5.0]], \"length\": 6}").unwrap();
    let f = d.join("f.html");
    let p = f.to_str().unwrap();
    let film = |more: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"240\" fps=\"30\"><scene duration=\"video\"><video src=\"t.mov\" words=\"t.json\" keep=\"two | five\" {more} style=\"position: absolute; inset: 0px\"></video><audio src=\"m.wav\" volume=\"0.5\"></audio></scene></film>")).unwrap();
        let o = d.join("o.mp4");
        let (code, text) = run(&["render", p, "-o", o.to_str().unwrap(), "--draft"]);
        assert!(code == 0, "{text}");
        let raw = |filter: &str| Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&o).args(["-af", filter, "-ac", "1", "-ar", "48000", "-f", "f32le", "-"]).output().unwrap().stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b).abs() as f64).collect::<Vec<f64>>();
        (raw("highpass=f=6000:p=2,highpass=f=6000:p=2"), raw("anull"), raw("bandpass=f=1500:w=100"), raw("bandpass=f=220:w=60"))
    };
    let (high, all, song, voice) = film("");
    let most = |v: &[f64], a: f64, b: f64| v[(a * 48000.0) as usize..((b * 48000.0) as usize).min(v.len())].iter().copied().fold(0.0, f64::max);
    let facts = run(&["facts", p]).1;
    let cut: f64 = facts.split("cut at ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    let click = 20.0 * (most(&high, cut - 0.02, cut + 0.02) / most(&all, 0.1, cut - 0.1)).log10();
    assert!(click < -45.0, "a click of {click:.1} dB at {cut} s");
    assert!(run(&["check", p]).1.contains("loud-cut"), "a tone has no quiet point");
    let under = most(&song, 0.4, cut - 0.05) / most(&voice, 0.4, cut - 0.05);
    let (_, _, song, voice) = film("volume=\"0\"");
    assert!(most(&voice, 0.4, cut - 0.05) < 0.02 && most(&song, 0.4, cut - 0.05) > 0.0);
    assert!(under < 0.25, "the music is {under:.2} of the speech");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_talking_film_leaves_room_for_buttons_and_for_the_voice() {
    let d = temp("talker");
    let ff = |args: &[&str], out: &str| assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(d.join(out)).status().unwrap().success());
    ff(&["-f", "lavfi", "-i", "testsrc=s=360x640:d=12:r=30", "-f", "lavfi", "-i", "aevalsrc='0.4*sin(2*PI*300*t)*lt(mod(t,1),0.7)':s=48000:d=12", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "pcm_s16le"], "t.mov");
    ff(&["-f", "lavfi", "-i", "sine=f=900:d=20:r=48000"], "m.wav");
    let list: Vec<String> = (0..12).map(|i| format!("[\"word{i}\", {i}.0, {i}.7]")).collect();
    std::fs::write(d.join("t.json"), format!("{{\"words\": [{}], \"length\": 12}}", list.join(","))).unwrap();
    let f = d.join("f.html");
    let p = f.to_str().unwrap();
    let write = |more: &str, music: &str, rest: &str| std::fs::write(&f, format!("<film width=\"1080\" height=\"1920\" fps=\"30\"><audio src=\"m.wav\" {music}/><scene duration=\"video\"><video src=\"t.mov\" words=\"t.json\" {more} style=\"position: absolute; inset: 0px; width: 1080px; height: 1920px; object-fit: cover\"></video>{rest}</scene></film>")).unwrap();
    let place = |facts: &str| -> Vec<[f64; 4]> {
        facts.lines().filter(|l| l.trim_start().starts_with("p \"word")).map(|l| {
            let at: Vec<f64> = l.split("  x ").nth(1).unwrap().split([' ', ',', '×']).filter_map(|v| v.parse().ok()).take(4).collect();
            [at[0], at[1], at[0] + at[2], at[1] + at[3]]
        }).collect()
    };
    let cuts = "keep=\"word0 | word2 | word4 | word6 word7 word8 | word10 | word11\" punch=\"1.1\"";
    write(cuts, "", "<captions></captions>");
    let facts = run(&["facts", p]).1;
    let all = place(&facts);
    assert!(!all.is_empty() && all.iter().all(|r| r[0] >= 47.0 && r[2] <= 889.0 && r[1] >= 288.0 && r[3] <= 1249.0), "{all:?}\n{facts}");
    assert!(facts.contains("In the first 3 s only captions") && facts.contains("look at it with postyframes sheet"), "{facts}");
    let changes: Vec<bool> = facts.lines().filter(|l| l.contains("cut at ")).map(|l| l.contains("shown ×")).collect();
    let when: Vec<f64> = facts.lines().filter(|l| l.contains("shown ×")).map(|l| l.split("cut at ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()).collect();
    assert!(changes.len() == 4 && when.len() == 1 && when[0] >= 4.0, "{facts}");
    write(cuts, "", "<h1>What it is</h1><captions style=\"bottom: 300px\"></captions>");
    let facts = run(&["facts", p]).1;
    assert!(!facts.contains("In the first 3 s only captions") && place(&facts).iter().all(|r| r[3] > 1400.0), "a caption the person placed stays: {facts}");
    let below = |music: &str| -> f64 {
        write("pauses=\"5s\"", music, "<captions></captions>");
        let text = run(&["hear", p]).1;
        text.split(" dB under the voice while it speaks").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap_or_else(|_| panic!("{text}"))
    };
    for (music, want) in [("loop volume=\"0.35\"", 14.0), ("loop volume=\"1\"", 14.0), ("loop volume=\"1\" under=\"louder\"", 8.0), ("loop under=\"20\"", 20.0)] {
        let got = below(music);
        assert!((got - want).abs() <= 3.0, "{music}: {got} dB, not {want}");
    }
    write("pauses=\"5s\"", "under=\"soft\"", "");
    assert!(run(&["check", p]).1.contains("like under=\"14\""));
    let schema: serde_json::Value = serde_json::from_str(&run(&["schema"]).1).unwrap();
    assert!(["video", "audio", "captions"].iter().all(|k| schema["media"][k].is_string()));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn time_goes_by_the_beat_of_the_music() {
    let d = temp("pulse");
    let ff = |filter: &str, out: &str| assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", filter]).arg(d.join(out)).status().unwrap().success());
    ff("aevalsrc='0.8*sin(2*PI*1000*t)*exp(-60*mod(t+0.3,0.5))*gte(t,0.1)':s=48000:d=30", "click.wav");
    ff("anoisesrc=c=pink:a=0.3:r=48000:d=30:seed=7", "noise.wav");
    ff("sine=f=900:d=20:r=48000", "tone.wav");
    let f = d.join("f.html");
    let p = f.to_str().unwrap();
    let write = |music: &str, body: &str| std::fs::write(&f, format!("<film width=\"320\" height=\"568\" fps=\"30\">{music}{body}</film>")).unwrap();
    write("<audio src=\"click.wav\" volume=\"1\"/>", "<scene id=\"a\" duration=\"4 beats\"><h1 at=\"beat 1\" style=\"animation: fade 0.1s\">One</h1><h2 at=\"beat 3\" style=\"animation: fade 0.1s\">Three</h2></scene><scene id=\"b\" duration=\"2 bars\"><h1 id=\"x\" at=\"beat 2.5\" until=\"beat 6\" style=\"animation: fade 0.1s\">Two</h1></scene><scene id=\"c\" duration=\"1s\"><h1>End</h1></scene>");
    let (code, text) = run(&["check", p]);
    assert_eq!(code, 0, "{text}");
    let facts = run(&["facts", p]).1;
    assert!(facts.contains("120.0 beats a minute, one every 0.500 s") && (facts.contains("In the film at 0.20 0.70 1.20") || facts.contains("In the film at 0.19 0.69 1.19")), "{facts}");
    let off = |line: &str| -> Vec<f64> { facts.lines().find(|l| l.trim_start().starts_with(line)).unwrap_or_else(|| panic!("{line}: {facts}")).split(' ').filter(|x| x.starts_with(['+', '-'])).map(|x| x.parse().unwrap()).collect() };
    let (cuts, seen) = (off("cuts:"), off("first seen:"));
    assert!(cuts.len() == 2 && cuts.iter().all(|c| c.abs() < 20.0), "{cuts:?} {facts}");
    assert!(seen.len() == 3 && seen[..2].iter().all(|c| (-1.0..70.0).contains(c)), "{seen:?} {facts}");
    assert!(facts.contains("b 2.") && facts.contains("from beat 5; c 6.") && facts.contains("from beat 13"), "{facts}");
    write("<audio src=\"noise.wav\"/>", "<scene duration=\"3s\"><h1 at=\"beat 2\">One</h1></scene>");
    let (code, text) = run(&["check", p]);
    assert!(code == 1 && text.contains("at=\"beat 2\" can't be placed on \"noise.wav\"") && text.contains("Write the time in seconds"), "{text}");
    write("<audio src=\"tone.wav\"/>", "<scene duration=\"3s\"><h1>One</h1></scene>");
    assert!(run(&["facts", p]).1.contains("\"tone.wav\"  no certain beat"), "a steady tone has no beat");
    write("", "<scene duration=\"2 bars\"><h1>One</h1></scene>");
    assert!(run(&["check", p]).1.contains("duration=\"2 bars\" needs music that plays here"));
    write("<audio src=\"click.wav\" skip=\"20s\"/>", "<scene duration=\"60 beats\"><h1>One</h1></scene>");
    assert!(run(&["check", p]).1.contains("beats left from the start of scene"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_placed_inline_element_is_a_box_also_with_a_class() {
    let d = temp("inline-box");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    std::fs::write(&f, "<film width=\"600\" height=\"400\" fps=\"30\"><style>film { background: #fff; color: #000 } .t { position: absolute; left: 100px; top: 40px; width: 400px; text-align: center } .l { position: absolute; left: 100px; top: 200px; width: 400px; height: 10px; background: #c00 } .m { display: block; width: 600px; height: 20px; background: #00c } p span { color: #0a0 }</style><scene duration=\"1s\" style=\"padding: 0; display: block\"><div style=\"position: absolute; inset: 0\"><b class=\"t\">Bold</b><i class=\"l\"></i></div><div style=\"position: absolute; left: 0; top: 300px\"><i class=\"m\"></i></div><p style=\"position: absolute; left: 0; top: 340px; margin: 0\">One <span class=\"q\">line</span> of words</p></scene></film>").unwrap();
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let px = image::open(&p).unwrap().to_rgb8();
    let ink: Vec<u32> = px.enumerate_pixels().filter(|x| x.1 < 180 && x.2.0[0] < 128).map(|x| x.0).collect();
    let middle = (ink.iter().min().unwrap() + ink.iter().max().unwrap()) / 2;
    assert!((292..=308).contains(&middle), "{middle}");
    assert!(px.get_pixel(110, 205).0[0] > 180 && px.get_pixel(490, 205).0[1] < 40, "the line");
    assert!(px.get_pixel(300, 310).0[2] > 180 && px.get_pixel(300, 310).0[0] < 40, "the block");
    assert!(run(&["read", f.to_str().unwrap()]).1.contains("One line of words"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn render_small_writes_a_smaller_video_and_refresh_keeps_it_small() {
    let d = temp("small");
    let (f, a, b) = (d.join("f.html"), d.join("a.mp4"), d.join("b.mp4"));
    let dots: String = (0..400).map(|i| format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"#{:06x}\"/>", i * 37 % 640, i * 91 % 360, 3 + i % 9, i * 40503 % 0xffffff)).collect();
    std::fs::write(d.join("v.json"), "{\"a\": \"Ready\"}").unwrap();
    std::fs::write(&f, format!("<film width=\"640\" height=\"360\" fps=\"30\"><source name=\"a\" from=\"v.json\" at=\"a\"/><scene duration=\"3s\" camera=\"1.2\"><svg viewBox=\"0 0 640 360\" style=\"position: absolute; inset: 0\">{dots}</svg><h1>{{{{a}}}}</h1></scene></film>")).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", a.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = run(&["render", f.to_str().unwrap(), "--small", "-o", b.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let size = |p: &std::path::Path| std::fs::metadata(p).unwrap().len();
    assert!(size(&b) * 10 < size(&a) * 7, "{} {}", size(&b), size(&a));
    let count = |p: &std::path::Path| String::from_utf8(std::process::Command::new("ffprobe").args(["-v", "error", "-count_frames", "-show_entries", "stream=nb_read_frames,width,height", "-of", "csv=p=0", p.to_str().unwrap()]).output().unwrap().stdout).unwrap();
    assert_eq!(count(&a), count(&b));
    assert!(std::fs::read_to_string(d.join("f.said.json")).unwrap().contains("\"small\": true"));
    let (code, text) = run(&["render", f.to_str().unwrap(), "--small", "-o", d.join("c.gif").to_str().unwrap()]);
    assert!(code != 0 && text.contains("--small is for an .mp4"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn words_and_models_in_3d_take_light_off_with_glow() {
    let d = temp("light-off");
    let f = d.join("f.html");
    let check = |more: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"300\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0\"><world light=\"night\" style=\"position: absolute; inset: 0\"><text id=\"a\" {more}>Open</text><shot on=\"a\"/></world></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = check("glow light=\"off\"");
    assert!(!text.contains("does nothing") && !text.contains("error "), "{text}");
    assert!(check("light=\"off\"").contains("light does nothing without glow"));
    std::fs::remove_dir_all(d).unwrap();
}

fn block(path: &std::path::Path, k: f32, at: [f32; 3]) {
    let corners: Vec<[f32; 3]> = (0..8).map(|i| [((i >> 2) as f32 - 0.5) * k + at[0], (i >> 1 & 1) as f32 * k + at[1], ((i & 1) as f32 - 0.5) * k + at[2]]).collect();
    let mut data: Vec<u8> = corners.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    for q in [[0u16, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]] {
        [q[0], q[1], q[2], q[0], q[2], q[3]].iter().for_each(|i| data.extend(i.to_le_bytes()));
    }
    let edge = |f: fn(f32, f32) -> f32, s: f32| -> Vec<f32> { (0..3).map(|a| corners.iter().map(|c| c[a]).fold(s, f)).collect() };
    let mut head = format!("{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{{\"mesh\":0}}],\"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0}},\"indices\":1,\"material\":0}}]}}],\"materials\":[{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[1,0.02,0.02,1],\"metallicFactor\":0}}}}],\"accessors\":[{{\"bufferView\":0,\"componentType\":5126,\"count\":8,\"type\":\"VEC3\",\"min\":{:?},\"max\":{:?}}},{{\"bufferView\":1,\"componentType\":5123,\"count\":36,\"type\":\"SCALAR\"}}],\"bufferViews\":[{{\"buffer\":0,\"byteOffset\":0,\"byteLength\":96}},{{\"buffer\":0,\"byteOffset\":96,\"byteLength\":72}}],\"buffers\":[{{\"byteLength\":168}}]}}", edge(f32::min, f32::MAX), edge(f32::max, f32::MIN)).into_bytes();
    while head.len() % 4 > 0 {
        head.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    for v in [2, 28 + head.len() as u32 + data.len() as u32, head.len() as u32, 0x4E4F534A] {
        out.extend(v.to_le_bytes());
    }
    out.extend(head);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(0x004E4942u32.to_le_bytes());
    out.extend(data);
    std::fs::write(path, out).unwrap();
}

#[test]
fn a_model_can_keep_the_size_and_origin_of_its_file() {
    let d = temp("model-own");
    let (f, p) = (d.join("f.html"), d.join("s.png"));
    let film = |model: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0\"><world light=\"day\" background=\"#ffffff\" camera=\"0 0.5 8\" look=\"0 0.5 0\" fov=\"40\" style=\"position: absolute; inset: 0\">{model}</world></scene></film>")).unwrap();
    let check = |model: &str| {
        film(model);
        run(&["check", f.to_str().unwrap()])
    };
    block(&d.join("part.glb"), 0.5, [1.5, 1.0, 0.0]);
    block(&d.join("mm.glb"), 2000.0, [0.0; 3]);
    block(&d.join("dot.glb"), 0.001, [0.0; 3]);
    let middle = |model: &str| {
        film(model);
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let px = image::open(&p).unwrap().to_rgb8();
        let all: Vec<(u32, u32)> = px.enumerate_pixels().filter(|x| x.2.0[0] > 90 && x.2.0[1] < 70).map(|x| (x.0, x.1)).collect();
        let (x0, x1) = (all.iter().map(|x| x.0).min().unwrap(), all.iter().map(|x| x.0).max().unwrap());
        ((x0 + x1) as f64 / 2.0, (x1 - x0) as f64)
    };
    let (one, own) = (middle("<model src=\"part.glb\"/>"), middle("<model src=\"part.glb\" fit=\"none\"/>"));
    let unit = 400.0 / (2.0 * 8.0 * 20f64.to_radians().tan());
    assert!((one.0 - 200.0).abs() < 6.0 && (one.1 - unit).abs() < unit * 0.15, "{one:?} {unit}");
    assert!((own.0 - 200.0 - 1.5 * unit).abs() < unit * 0.15 && (own.1 - unit / 2.0).abs() < unit * 0.15, "{own:?} {unit}");
    assert_eq!(check("<model id=\"part\" src=\"part.glb\" fit=\"none\"/>").0, 0);
    let (code, text) = check("<model id=\"big\" src=\"mm.glb\" fit=\"none\"/>");
    assert!(code == 1 && text.contains("#big keeps the size of its file with fit=\"none\", 2000 units, and is far too large for this camera") && text.contains("scale=\"0.000500\""), "{text}");
    assert_eq!(text.matches("model-size").count(), 1, "{text}");
    let (code, text) = check("<model src=\"dot.glb\" fit=\"none\"/><mesh shape=\"box\" pos=\"0 0.5 0\"/>");
    assert!(code == 1 && text.contains("0.001 units, and covers") && text.contains("scale=\"1000\""), "{text}");
    assert!(!check("<model src=\"mm.glb\" fit=\"none\" scale=\"0.0005\"/>").1.contains("model-size"));
    let (code, text) = check("<model src=\"part.glb\" fit=\"2\"/>");
    assert!(code == 1 && text.contains("a model takes fit=\"none\""), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_good_sound_without_ffmpeg_is_not_called_silent() {
    let d = temp("noffmpeg-sound");
    let f = d.join("f.html");
    let rate = 8000u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + rate).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u8, 0, 1, 0]);
    wav.extend(rate.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend([1u8, 0, 8, 0]);
    wav.extend(b"data");
    wav.extend(rate.to_le_bytes());
    wav.extend((0..rate).map(|i| if i / 10 % 2 == 0 { 90u8 } else { 160 }));
    std::fs::write(d.join("tone.wav"), wav).unwrap();
    std::fs::write(&f, "<film width=\"320\" height=\"180\" fps=\"30\"><audio src=\"tone.wav\"/><scene duration=\"1s\"><h1>Hi</h1></scene></film>").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["check", f.to_str().unwrap()]).env("PATH", d.join("empty")).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(text.contains("ffmpeg was not found") && !text.contains("has no sound to play"), "{text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let only = d.join("only");
        std::fs::create_dir_all(&only).unwrap();
        std::fs::write(only.join("ffmpeg"), "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(only.join("ffmpeg"), std::fs::Permissions::from_mode(0o755)).unwrap();
        for ask in [["check", f.to_str().unwrap()], ["hear", d.join("tone.wav").to_str().unwrap()]] {
            let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(ask).env("PATH", &only).output().unwrap();
            let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
            assert!(text.contains("ffprobe was not found on this machine, only ffmpeg") && !text.contains("has no sound") && !text.contains("ffmpeg was not found"), "{text}");
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_recording_says_when_and_where_its_picture_changes() {
    let d = temp("watch");
    let f = d.join("r.mp4");
    let draw = "[0]drawbox=x=320:y=90:w=160:h=90:color=0x2f55ff:t=fill:enable='gte(t,3)',drawbox=x=20:y=60:w=600:h=280:color=0xddeecc:t=fill:enable='gte(t,6)'[a];[a][1]overlay=x=64:y=108:enable='between(t,8,12)'[b];[b]drawbox=x=500:y=20:w=8:h=8:color=black:t=fill:enable='lt(mod(t,1),0.5)'";
    assert!(Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=white:s=640x360:r=30:d=15", "-f", "lavfi", "-i", "testsrc2=s=160x120:r=30:d=15", "-filter_complex", draw, "-t", "15", "-pix_fmt", "yuv420p"]).arg(&f).status().unwrap().success());
    let (code, text) = run(&["facts", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("0.0–3.0   still, 3.0 s") && text.contains("local change"), "{text}");
    let near = |start: &str, want: [f64; 4], rest: &str| text.lines().any(|l| l.trim().strip_prefix(start).is_some_and(|l| {
        let mut words = l.split_whitespace();
        let got: Vec<f64> = words.by_ref().take(2).flat_map(|w| w.split([',', '×']).map(|n| n.trim_end_matches(':').parse().unwrap()).collect::<Vec<f64>>()).collect();
        got.len() == 4 && got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 2.0) && words.collect::<Vec<_>>().join(" ").starts_with(rest)
    }));
    assert!(near("6.0–6.1   big change", [3.0, 16.0, 93.0, 78.0], "then still to 15.0 s") && near("8.0–12.0  moving area", [8.0, 26.0, 28.0, 38.0], ""), "{text}");
    assert!(text.matches(" change ").count() <= 4 && text.contains("A click is not visible") && text.contains("the file has no sound"), "{text}");
    let list: serde_json::Value = serde_json::from_str(run(&["facts", f.to_str().unwrap(), "--json"]).1.lines().last().unwrap()).unwrap();
    assert!(list["changes"].as_array().unwrap().iter().any(|c| c["kind"] == "moving area" && (c["from"].as_f64().unwrap() - 8.0).abs() < 0.4), "{list}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn ropes_and_cloth_match_the_answers_of_physics() {
    use bodies::{Body, H, Part, Plane, V, dot, len, ruled, sub};
    use rules::{Hold, Law, Link, Motor, Net, Rule, Rules, SHOWN, Tie};
    let g = 9.8f64;
    let line = |at: Vec<V>, long: f64, mass: f64, ties: Vec<(usize, Hold)>| {
        let part = long / (at.len() - 1) as f64;
        Net { links: (1..at.len() as u32).map(|i| Link { a: i - 1, b: i, long: part, give: 0.0, press: 0.0 }).collect(), line: Some(0.0), mass: mass / at.len() as f64, thick: 0.02, grip: 0.5, small: 2, ties: ties.into_iter().map(|(point, to)| Tie { point, to, way: vec![] }).collect(), at, ..Default::default() }
    };
    let go = |bodies: Vec<Body>, net: Vec<Net>, rules: Vec<Rule>, long: f64| ruled(bodies, &[], g, long, false, Some(Rules { nets: net, rules, apart: vec![] }));
    let period = |x: &[f64], rate: f64| {
        let z: Vec<f64> = (1..x.len()).filter(|i| x[i - 1] * x[*i] < 0.0).map(|i| (i as f64 - 1.0 + x[i - 1] / (x[i - 1] - x[i])) / rate).collect();
        2.0 * (z[z.len() - 1] - z[0]) / (z.len() - 1) as f64
    };
    let near = |what: &str, got: f64, want: f64, part: f64| assert!((got - want).abs() <= want.abs() * part, "{what}: {got}, physics says {want}");
    let at: Vec<V> = (0..51).map(|i| [i as f64 / 50.0 * 0.1, 5.0 - i as f64 / 25.0, 0.0]).collect();
    let mut n = line(at.clone(), 2.0, 0.1, vec![(0, Hold::World(at[0]))]);
    n.free = Some(0.0);
    let o = go(vec![], vec![n], vec![], 12.0).1;
    let x: Vec<f64> = o.nets[0].frames.iter().map(|f| f[50][0] as f64).collect();
    near("a hanging rope swings", period(&x, SHOWN), std::f64::consts::TAU / (1.2024 * (g / 2.0).sqrt()), 0.01);
    let at: Vec<V> = (0..61).map(|i| [-2.0 + 4.0 * i as f64 / 60.0, 3.0, 0.0]).collect();
    let o = go(vec![], vec![line(at.clone(), 5.0, 0.1, vec![(0, Hold::World(at[0])), (60, Hold::World(at[60]))])], vec![], 2.0).1;
    near("a chain of 5 across 4 hangs through", 3.0 - o.nets[0].frames[0][30][1] as f64, 1.327, 0.008);
    let ball = |r: f64, at: V| {
        let mut b = Body::new(vec![Part::Ball([0.0; 3], r)], false, 1.0);
        (b.at, b.rest, b.bounce) = (at, at, 0.0);
        b
    };
    for much in [1e3, 1e5] {
        let at: Vec<V> = (0..51).map(|i| [0.0, 5.0 - i as f64 / 25.0, 0.0]).collect();
        let mut b = ball(0.3, [0.0, 2.7, 0.0]);
        b.v = [3.0, 0.0, 0.0];
        let mass = b.mass / much * 50.0;
        let o = go(vec![b], vec![line(at.clone(), 2.0, mass, vec![(0, Hold::World(at[0])), (50, Hold::Body(0, [0.0, 0.3, 0.0]))])], vec![], 10.0).1;
        let most = o.nets[0].frames.iter().map(|f| f.windows(2).map(|p| (0..3).map(|i| ((p[1][i] - p[0][i]) as f64).powi(2)).sum::<f64>().sqrt()).sum::<f64>()).fold(0.0, f64::max);
        assert!(most < 2.02, "a rope with a load of 1:{much} is stretched to {most}");
    }
    let rule = |a: Hold, b: Hold, law: Law| Rule { a, b, law, soft: 0.0, damp: 0.0, tears: 0.0, from: 0.0, until: 1e9, motor: None, back: None };
    let b = ball(0.3, [0.0, 2.9, 0.0]);
    let (m, k) = (b.mass, 4.0);
    let mut r = rule(Hold::World([0.0, 4.0, 0.0]), Hold::Body(0, [0.0; 3]), Law::Keep { long: 1.0 - m * g / k, min: false, max: false });
    r.soft = 1.0 / k;
    let x: Vec<f64> = go(vec![b], vec![], vec![r], 10.0).0.paths[0].iter().map(|p| p.0[1] - 3.0).collect();
    near("a spring swings", period(&x, 120.0), std::f64::consts::TAU * (m / k).sqrt(), 0.005);
    let pts: Vec<V> = (0..8).map(|k| [if k & 1 == 0 { -0.5 } else { 0.5 }, if k & 2 == 0 { -1.0 } else { 1.0 }, if k & 4 == 0 { -0.05 } else { 0.05 }]).collect();
    let mut b = Body::new(vec![Part::from(bodies::Hull::new(&pts).unwrap())], false, 1.0);
    (b.at, b.rest) = ([0.5, 1.0, 0.0], [0.5, 1.0, 0.0]);
    let turns = b.mass * 1.01 / 12.0 + b.mass * 0.25;
    let mut r = rule(Hold::World([0.0, 1.0, 0.0]), Hold::Body(0, [-0.5, 0.0, 0.0]), Law::Hinge { axis: [0.0, 1.0, 0.0], min: 0.0, max: 1.92 });
    r.motor = Some(Motor { to: vec![], speed: Some(1e9), force: 0.02, soft: 0.0, from: 0.0, until: 1.0 });
    let (p, o) = go(vec![b], vec![], vec![r], 4.0);
    near("a door pushed for a second turns", o.angles[0][119] as f64, 0.5 * 0.02 / turns, 0.01);
    assert!(p.paths[0].iter().all(|s| (len(sub(s.0, [0.0, 1.0, 0.0])) - 0.5).abs() < 1e-3), "a door stays on its hinge");
    let _ = (H, dot([0.0; 3], [0.0; 3]), Plane { n: [0.0, 1.0, 0.0], d: 0.0, only: None });
}

#[test]
fn a_new_kind_of_movement_needs_only_text() {
    let d = temp("kinds");
    let film = |kinds: &str, body: &str| world_with(body).replace("<scene", &format!("{kinds}<scene"));
    let line = |said: &str, id: &str| said.lines().find(|l| l.trim_start().starts_with(id)).unwrap_or_else(|| panic!("no {id} in {said}")).to_string();
    let kinds = "<moves name=\"metronome\" values=\"beat=1\">hinge it at=0 -0.5 0 axis=0 0 1\nmotor turn to={30*sin(t*@beat*3.14)} force=20</moves><moves name=\"lift\" values=\"up=1\">slide it axis=0 1 0 min=0 max=@up damp=1\nmotor move to=@up start=1 by=3 force=8</moves><moves name=\"sign\">hinge it at=-0.45 0.6 0 axis=0 0 1 damp=0.6; pin it at=0.45 0.6 0 until=2</moves>";
    let (f, said) = physics_of(&d, "own", &film(kinds, "<mesh id=\"met\" shape=\"box\" size=\"0.1 1.8 0.1\" pos=\"-2 1.1 0\" moves=\"metronome beat=2\"/><mesh id=\"lift\" shape=\"box\" size=\"1 0.3 1\" pos=\"0 0.4 0\" moves=\"lift up=2\"/><mesh id=\"sign\" shape=\"box\" size=\"1.4 0.8 0.1\" pos=\"2 3 0\" moves=\"sign\"/>"));
    assert!(line(&said, "#met").contains("swings between -30° and 30°"), "{said}");
    assert!(line(&said, "#lift").contains("slides 0 to 2 from 1.") && line(&said, "#lift").contains("to 2.9"), "{said}");
    assert!(line(&said, "#sign").contains("from 2."), "{said}");
    let (_, said) = physics_of(&d, "door", &world_with("<mesh id=\"door\" shape=\"box\" size=\"1.4 2.6 0.1\" pos=\"-1.5 1.3 0\" moves=\"door to=90 start=1 by=3\"/><mesh id=\"gate\" shape=\"box\" size=\"1.4 1.4 0.1\" pos=\"1 0.7 0\" moves=\"door\" goal=\"turn 60 by 2s\"/>"));
    assert!(line(&said, "#door").contains("turns 0° to 90° from 1.") && said.contains("#gate  reaches its goal: turns 60° at 2 s"), "{said}");
    let (_, said) = physics_of(&d, "yarn", &world_with("<mesh id=\"beam\" shape=\"box\" size=\"6 0.2 0.3\" pos=\"0 4 0\"/><mesh id=\"lamp\" shape=\"sphere\" size=\"0.6\" pos=\"0 1.8 0\" falls push=\"2 0 0\"/><mesh id=\"cord\" shape=\"rope\" path=\"0 3.9 0, 0 2.1 0\" moves=\"rope tied=#beam,#lamp\"/><mesh id=\"cloth\" shape=\"cloth\" size=\"1.5 1.5\" pos=\"-2 1.5 0\" turn=\"90 0 0\" falls=\"1s\"/><mesh id=\"net\" shape=\"cloth\" size=\"2 2\" pos=\"2.4 1.5 0\" turn=\"90 0 0\" moves=\"cloth tied=corners\"/><mesh id=\"ball\" shape=\"sphere\" size=\"0.5\" pos=\"2.4 3 0\" falls=\"0.5s\"/>"));
    let high = |id: &str| line(&said, id).split(" at ").last().unwrap().split_whitespace().nth(1).unwrap().trim_end_matches(',').parse::<f64>().unwrap();
    assert!(high("#lamp") > 1.7, "the rope holds the lamp: {said}");
    assert!(high("#ball") > 0.6, "the net holds the ball: {said}");
    assert!(line(&said, "#cloth").contains("touches the floor at 1."), "{said}");
    let (_, said) = physics_of(&d, "flat", "<film width=\"640\" height=\"360\" fps=\"30\"><scene id=\"s\" duration=\"4s\"><svg viewBox=\"0 0 640 360\" style=\"position:absolute; inset:0px\"><path id=\"cord\" d=\"M150 40 L150 160\" stroke=\"#333\" stroke-width=\"4\" fill=\"none\" moves=\"rope tied=start,#lamp\"/><circle id=\"lamp\" cx=\"150\" cy=\"180\" r=\"20\" falls=\"\" push=\"200 0\"/><path id=\"line\" d=\"M260 40 L400 40\" stroke=\"#333\" stroke-width=\"4\" fill=\"none\" moves=\"rope tied=both long=200\"/><rect id=\"hatch\" x=\"450\" y=\"100\" width=\"110\" height=\"12\" moves=\"door to=60 start=1 by=2\"/></svg></scene></film>");
    let low = line(&said, "#lamp").split(" at ").last().unwrap().split_whitespace().nth(1).unwrap().trim_end_matches(',').parse::<f64>().unwrap();
    assert!((120.0..183.0).contains(&low), "the flat rope holds the lamp: {said}");
    assert!(line(&said, "#line").contains("hangs; still") && line(&said, "#hatch").contains("to 60° from 1."), "{said}");
    let shot = |n: &str, at: &str| {
        let p = d.join(format!("{n}.png"));
        run(&["still", f.to_str().unwrap(), "--at", at, "-o", p.to_str().unwrap()]);
        std::fs::read(p).unwrap()
    };
    let late = shot("b", "2.4");
    shot("c", "0.7");
    assert!(late == shot("d", "2.4"), "the same picture in any order");
    for (body, word) in [
        ("<mesh id=\"r\" shape=\"rope\" path=\"0 1 0\"/>", "path is the points the rope runs through"),
        ("<mesh id=\"r\" shape=\"rope\" path=\"0 3 0, 0 1 0\" moves=\"rope tied=#nobody\"/>", "there is nothing solid called #nobody"),
        ("<mesh id=\"r\" shape=\"rope\" path=\"-2 3 0, 2 3 0\" moves=\"rope tied=both long=3\"/>", "is too short"),
        ("<mesh id=\"r\" shape=\"box\" moves=\"door wide=3\"/>", "has no value wide. It takes side"),
        ("<mesh id=\"r\" shape=\"box\" moves=\"dor\"/>", "is not known. There are: rope, chain"),
        ("<mesh id=\"r\" shape=\"box\" pos=\"0 2 0\" moves=\"door\" goal=\"turn 200 by 2s\"/>", "Its hinge ends at -110° and 110°"),
    ] {
        std::fs::write(&f, world_with(body)).unwrap();
        let said = run(&["check", f.to_str().unwrap()]).1;
        assert!(said.contains(word), "{word}: {said}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

fn walker_of(pos: &str) -> String {
    let leg = |n: &str, z: &str, side: &str| format!("<mesh id=\"thigh{n}\" shape=\"box\" size=\"0.2 0.56 0.2\" pos=\"-4 0.84 {z}\" moves=\"thigh on=#hero\"/><mesh id=\"shin{n}\" shape=\"box\" size=\"0.16 0.5 0.16\" pos=\"-4 0.33 {z}\" moves=\"shin on=#thigh{n} foot=#foot{n}\"/><mesh id=\"foot{n}\" shape=\"box\" size=\"0.36 0.12 0.2\" pos=\"-3.93 0.06 {z}\" moves=\"foot on=#hero side={side}\"/>");
    format!("<group id=\"hero\" pos=\"{pos}\"><mesh id=\"body\" shape=\"box\" size=\"0.6 1 0.6\" pos=\"0 1.55 0\"/><mesh id=\"head\" shape=\"sphere\" size=\"0.5\" pos=\"0 2.3 0\"/></group>{}{}<mesh id=\"ear\" shape=\"box\" size=\"0.1 0.6 0.1\" pos=\"-4 2.8 0\" moves=\"loose on=#head\"/>", leg("L", "-0.18", "1"), leg("R", "0.18", "-1"))
}

#[test]
fn a_figure_walks_and_its_ear_follows() {
    let d = temp("walks");
    let line = |said: &str, id: &str| said.lines().find(|l| l.trim_start().starts_with(id)).unwrap_or_else(|| panic!("no {id} in {said}")).to_string();
    let (f, said) = physics_of(&d, "walk", &world_with(&walker_of("{-4 + 4*ramp(t,0.3,2.6)} 0 0")));
    for foot in ["#footL", "#footR"] {
        assert!(line(&said, foot).contains("does not slide while it is down"), "{said}");
    }
    assert!(!said.contains("comes off"), "{said}");
    assert!(line(&said, "#ear").contains("follows #head and swings up to"), "{said}");
    std::fs::write(&f, world_with(&walker_of("-4 0 0"))).unwrap();
    let said = run(&["check", f.to_str().unwrap()]).1;
    assert!(said.contains("does not move, so a foot has nowhere to step"), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_throw_ends_where_the_film_says() {
    let d = temp("throws");
    let (_, said) = physics_of(&d, "throw", &world_with("<mesh id=\"bottle\" shape=\"cylinder\" size=\"0.5 1.1 0.5\" pos=\"-2 0.55 0\" goal=\"stands at 0 0 0\" bounce=\"0.05\"/><mesh id=\"crate\" shape=\"box\" size=\"0.7 0.7 0.7\" pos=\"3.5 0.35 -1.5\" goal=\"stops at 1.6 -2\"/>"));
    let spot = |id: &str, word: &str| -> Vec<f64> {
        let l = said.lines().find(|l| l.contains(&format!("{id}  reaches its goal: {word} at "))).unwrap_or_else(|| panic!("{id} misses: {said}"));
        l.split(" at ").nth(1).unwrap().split(" (").next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect()
    };
    for (got, want) in [(spot("#bottle", "stands upright"), [0.0, 0.0]), (spot("#crate", "stops"), [1.6, -2.0])] {
        assert!((0..2).all(|k| (got[k] - want[k]).abs() < 0.04), "{got:?} is not {want:?}: {said}");
    }
    let f = d.join("bad.html");
    std::fs::write(&f, world_with("<mesh id=\"b\" shape=\"box\" pos=\"0 0.5 0\" goal=\"stands at 1 0 0\" push=\"1 0 0\"/>")).unwrap();
    let said = run(&["check", f.to_str().unwrap()]).1;
    assert!(said.contains("find the whole throw"), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_physics_of_a_scene_is_worked_out_once_and_kept_beside_the_film() {
    let d = temp("kept-physics");
    let f = d.join("f.html");
    let write = |color: &str, x: &str| std::fs::write(&f, world_with(&format!("<mesh id=\"flag\" shape=\"cloth\" size=\"1 0.6\" pos=\"0 2 -1\" moves=\"flag wind=6 0 1\"/><mesh id=\"crate\" shape=\"box\" size=\"0.5\" pos=\"-1.5 0.25 0\" color=\"{color}\" falls=\"0.2s\" goal=\"stops at {x} 0 0\"/>"))).unwrap();
    let said = || run(&["motion", f.to_str().unwrap()]).1;
    let home = d.join(".postyframes/physics");
    let all = || std::fs::read_dir(&home).unwrap().map(|x| x.unwrap().path()).collect::<Vec<_>>();
    let look = |name: &str| {
        let o = d.join(name);
        assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "0.9", "-o", o.to_str().unwrap()]).0, 0);
        std::fs::read(o).unwrap()
    };
    write("#ff0000", "1");
    let (first, picture) = (said(), look("a.png"));
    assert!(first.contains("reaches its goal: stops at") && all().len() == 1, "{first}");
    let file = all().remove(0);
    let good = std::fs::read(&file).unwrap();
    #[cfg(unix)]
    let which = || std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&file).unwrap());
    #[cfg(unix)]
    let one = which();
    assert!(said() == first && look("b.png") == picture);
    #[cfg(unix)]
    assert_eq!(which(), one);
    for bad in [good[..good.len() / 2].to_vec(), good.iter().enumerate().map(|(i, b)| if i == good.len() / 2 { b ^ 4 } else { *b }).collect(), vec![]] {
        std::fs::write(&file, bad).unwrap();
        assert_eq!(said(), first);
        assert!(std::fs::read(&file).unwrap() == good);
    }
    write("#00ff00", "1");
    assert_eq!(said(), first);
    assert_eq!(all().len(), 1);
    write("#00ff00", "0.6");
    assert_ne!(said(), first);
    assert_eq!(all().len(), 2);
    std::fs::remove_dir_all(&home).unwrap();
    write("#ff0000", "1");
    assert!(look("c.png") == picture && said() == first);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_figure_swings_its_arms_and_jumps() {
    let d = temp("arms");
    let line = |said: &str, id: &str| said.lines().find(|l| l.trim_start().starts_with(id) && l.contains("still")).unwrap_or_else(|| panic!("no {id} in {said}")).to_string();
    let arms = |more: &str| ["L -0.4", "R 0.4"].map(|a| { let (n, z) = a.split_once(' ').unwrap(); format!("<mesh id=\"arm{n}\" shape=\"box\" size=\"0.15 0.5 0.15\" pos=\"-4 1.75 {z}\" moves=\"upper-arm {more}\"/><mesh id=\"fore{n}\" shape=\"box\" size=\"0.12 0.46 0.12\" pos=\"-4 1.27 {z}\" moves=\"forearm\"/>") }).concat();
    let figure = walker_of("{-4 + 4*ramp(t,0.1,2)} 0 0").replace("side=1\"", "side=1 weight=1 jump=2.6 0.3\"");
    let (f, said) = physics_of(&d, "arms", &world_with(&format!("{figure}{}", arms(""))));
    for foot in ["#footL", "#footR"] {
        assert!(line(&said, foot).contains("does not slide while it is down") && line(&said, foot).contains("jumps 0.3 high at 2.6 s, lands at 3.09 s"), "{said}");
    }
    assert!(line(&said, "#armL").contains("swings between -") && line(&said, "#foreR").contains("swings between ") && !said.contains("comes off"), "{said}");
    std::fs::write(&f, world_with(&figure.replace("moves=\"foot ", "sound=\"leather shoe\" moves=\"foot "))).unwrap();
    let heard = run(&["hear", f.to_str().unwrap()]).1;
    assert!(heard.lines().filter(|l| l.trim_start().starts_with("3.0") && l.contains("made: ")).count() == 2, "{heard}");
    let wrong = |body: String, want: &str| {
        std::fs::write(&f, world_with(&body)).unwrap();
        let said = run(&["check", f.to_str().unwrap()]).1;
        assert!(said.contains(want), "{want}: {said}");
    };
    wrong(format!("{figure}{}", arms("foot=#body")), "#body does not walk");
    wrong(format!("{figure}{}", arms("size=9")), "how far it swings");
    wrong(arms(""), "needs a figure with feet that walk");
    wrong(figure.replace("jump=2.6 0.3", "jump=2.6 0.3 4"), "more than one with a comma");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn room_for_words_is_searched_once_and_kept_beside_the_film() {
    let d = temp("kept-room");
    let still = |f: &str| {
        let png = d.join("o.png");
        let (code, text) = run(&["still", f, "--at", "1.9", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&png).unwrap().to_rgba8().into_raw()
    };
    let home = d.join(".postyframes/physics");
    let all = || {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&home).unwrap().map(|x| x.unwrap().path()).collect();
        v.sort();
        v
    };
    let f = tower(&d, "f", "clear=\"words\"", "");
    let first = still(&f);
    let one = all();
    assert_eq!(one.len(), 1);
    assert_eq!(still(&f), first);
    assert_eq!(all(), one);
    let good = std::fs::read(&one[0]).unwrap();
    let mut other = good.clone();
    other[24..].fill(0);
    std::fs::write(&one[0], &other).unwrap();
    assert_eq!(still(&f), first);
    assert_eq!(std::fs::read(&one[0]).unwrap(), good);
    let sum = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        other[24..].hash(&mut h);
        h.finish()
    };
    other[16..24].copy_from_slice(&sum.to_le_bytes());
    std::fs::write(&one[0], &other).unwrap();
    assert_ne!(still(&f), first);
    std::fs::write(&one[0], &good[..good.len() - 8]).unwrap();
    assert_eq!(still(&f), first);
    assert_eq!(std::fs::read(&one[0]).unwrap(), good);
    let text = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, text.replace("top: 30px", "top: 60px")).unwrap();
    let lower = still(&f);
    assert_eq!(all().len(), 2);
    std::fs::remove_dir_all(&home).unwrap();
    assert_eq!(still(&f), lower);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn kept_room_for_words_follows_the_place_and_the_sound() {
    let d = temp("kept-sound");
    let count = || std::fs::read_dir(d.join(".postyframes/physics")).unwrap().count();
    let sound = |high: f64| {
        let samples: Vec<u8> = (0..16_000 * 4).map(|i| ((i as f64 * 0.05).sin() * high) as i16).collect::<Vec<i16>>().iter().flat_map(|s| s.to_le_bytes()).collect();
        let long = samples.len() as u32;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + long).to_le_bytes());
        out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        out.extend(16_000u32.to_le_bytes());
        out.extend(32_000u32.to_le_bytes());
        out.extend(b"\x02\0\x10\0data");
        out.extend(long.to_le_bytes());
        out.extend(samples);
        std::fs::write(d.join("a.wav"), out).unwrap();
    };
    let f = d.join("f.html");
    let film = |world: &str, inside: &str| std::fs::write(&f, format!(r##"<film width="540" height="540" fps="10"><audio src="a.wav"/><scene duration="3s" style="padding: 0px"><world light="soft" {world} style="position: absolute; inset: 0px">{inside}</world><h1 style="position: absolute; left: 60px; top: 40px; width: 420px; margin: 0px; font-size: 64px; line-height: 1; color: #182028; text-align: center">Lift it up</h1></scene></film>"##)).unwrap();
    let check = || {
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && over(&text).is_empty(), "{text}");
        text.split_once("film length").unwrap().1.to_string()
    };
    film("camera=\"0 1.2 6\" look=\"0 1.2 0\" clear=\"words\"", r##"<mesh shape="cylinder" size="0.3 3 0.3" pos="0 {0.6 + 0.9*loud(t)} 0" color="#20262b"/>"##);
    sound(3000.0);
    check();
    let one = count();
    check();
    assert_eq!(count(), one);
    sound(24_000.0);
    check();
    assert!(count() > one);
    let before = count();
    film("", r##"<set name="kitchen" avoid="words"/><thing name="cup" id="cup" scale="1.2"/><shot on="cup" height="12" angle="10" clear="top 28%" fill="0.8" still/>"##);
    let first = check();
    let after = count();
    assert!(after >= before + 2);
    assert_eq!(check(), first);
    assert_eq!(count(), after);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_companion_in_a_ready_place_stays_on_the_free_ground() {
    let d = temp("companion");
    let (b, f) = (d.join("b.md"), d.join("f.html"));
    std::fs::write(&b, "# One 3D film\n\n## 1. Hollow (shop)\n- **Shape:** Wide (1920x1080). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Come and see\" / \"Open all week\" / \"Hollow\"\n- **Mood:** Warm\n- **Colours:** Coral (#F0624D), navy (#16243F), sand (#EFE3D0)\n- **What is seen and moves:** A mug stands on a desk beside a laptop. Steam rises from the mug. The camera comes closer to the mug and holds for the close.\n").unwrap();
    let (code, said) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{said}");
    let film = std::fs::read_to_string(&f).unwrap();
    let z: f64 = film.split("<thing name=\"laptop\"").nth(1).and_then(|v| v.split("pos=\"").nth(1)?.split('"').next()?.split(' ').nth(2)?.parse().ok()).unwrap_or_else(|| panic!("{film}"));
    assert!(film.contains("<set name=\"desk\"") && z - 1.15 / 2.0 >= -0.91, "the laptop reaches into the books behind the mat: {z}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn facts_say_what_floats_and_what_is_inside_another() {
    let d = temp("floats");
    let f = d.join("a.html");
    let tell = |ground: &str, inside: &str| {
        std::fs::write(&f, format!(r##"<film width="960" height="540" fps="30"><scene duration="2s" style="padding: 0px"><world light="soft" camera="0 1.4 6" look="0 0.8 0" style="position: absolute; inset: 0px">{ground}{inside}</world></scene></film>"##)).unwrap();
        let (code, said) = run(&["facts", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        said
    };
    let ground = r##"<mesh shape="plane" size="60 1 60" color="#d8d2c8"/>"##;
    let (floats, inside) = ("Stands still and touches nothing:", "One inside the other:");
    let ball = |y: &str| format!(r##"<mesh id="ball" shape="sphere" size="0.5" pos="0 {y} 0" color="#aa3322"/>"##);
    let after = |said: &str, title: &str| said.split(title).nth(1).and_then(|v| v.lines().nth(1)).map(str::to_string).unwrap_or_else(|| panic!("no {title} {said}"));
    let said = tell(ground, &ball("0.65"));
    let line = after(&said, floats);
    assert!(line.starts_with("0.0–2.0 s  #ball: 0.40 above ") && line.ends_with("0.40 less in pos y sets it down"), "{line}");
    let table = r##"<mesh id="table" shape="box" size="2 0.4 2" pos="0 0.2 0" color="#8a5a36"/>"##;
    for (ground, inside) in [(ground, ball("0.25")), (ground, table.to_string() + &ball("0.65")), (ground, ball("{0.7 + 0.4*t}")), ("", ball("0.65")), (ground, ball("30")), (ground, ball("0.65").replace("color=", "opacity=\"0\" color="))] {
        let said = tell(ground, &inside);
        assert!(!said.contains(floats) && !said.contains("One inside"), "{inside}: {said}");
    }
    let line = after(&tell(ground, &(table.to_string() + &ball("0.5"))), inside);
    assert!(line.contains("#table") && line.contains("#ball") && line.contains(" is inside the other, \"0 ") && line.contains("0.15 0\" more in its pos parts them"), "{line}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_kept_search_and_a_fresh_one_sound_at_the_same_moments() {
    let d = temp("kept-sound");
    let f = d.join("f.html");
    std::fs::write(&f, world_with("<mesh id=\"bottle\" shape=\"cylinder\" size=\"0.5 1.1 0.5\" pos=\"-2 0.55 0\" goal=\"stands at 0 0 0\" bounce=\"0.05\" sound=\"glass bottle\"/><mesh id=\"crate\" shape=\"box\" size=\"0.5\" pos=\"2.5 2.25 0\" falls=\"0.2s\" goal=\"stops at 3 0 1\" sound=\"wooden crate\"/>")).unwrap();
    let hear = || run(&["hear", f.to_str().unwrap()]).1;
    let kept = d.join(".postyframes/physics");
    let fresh = hear();
    assert!(kept.read_dir().unwrap().count() > 0 && fresh.contains("made: glass bottle") && fresh.contains("made: wood crate") && fresh.contains("calculated; the written file is measured at the end of render"), "{fresh}");
    assert_eq!(hear(), fresh);
    std::fs::remove_dir_all(&kept).unwrap();
    assert_eq!(hear(), fresh);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_made_sound_on_a_foot_is_heard_once_a_step() {
    let d = temp("step-sound");
    let (f, said) = physics_of(&d, "walk", &world_with(&walker_of("{-4 + 4*ramp(t,0.3,2.6)} 0 0").replace("moves=\"foot ", "sound=\"leather shoe\" moves=\"foot ")));
    let steps: usize = said.lines().filter(|l| l.trim_start().starts_with("#foot")).map(|l| l.split("takes ").nth(1).unwrap().split_whitespace().next().unwrap().parse::<usize>().unwrap()).sum();
    let heard = run(&["hear", f.to_str().unwrap()]).1;
    let made: Vec<&str> = heard.lines().filter(|l| l.contains("made: ")).collect();
    assert!(steps > 2 && made.len() == steps, "{steps} steps\n{heard}");
    let own = std::fs::read_to_string(&f).unwrap().replace("sound=\"leather shoe\"", "sound=\"auto\"");
    std::fs::write(&f, own).unwrap();
    let auto = run(&["hear", f.to_str().unwrap()]).1;
    assert!(auto.lines().filter(|l| l.contains("rubber shoe  made: footsteps")).count() == steps, "{auto}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_pressed_until_nobody_can_read_them_are_named() {
    let d = temp("press");
    let f = d.join("film.html");
    let film = |body: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1920\"><style>film {{ background: #fff; color: #123; font-family: Inter }}</style><scene id=\"one\" duration=\"2s\">{body}</scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let drawn = |x: f64, y: f64| format!("<svg viewBox=\"0 0 1080 1920\" style=\"position: absolute; left: 0; top: 0; width: 1080px; height: 1920px\"><g transform=\"translate(540 1500) scale({x} {y})\"><text x=\"0\" y=\"0\" text-anchor=\"middle\" font-size=\"100\" font-weight=\"900\">OPEN LATE</text></g></svg>");
    for (x, y) in [(1.0, 1.0), (1.8, 16.0), (0.8, 16.0)] {
        let text = film(&drawn(x, y));
        assert!(!text.contains("pressed"), "{x} {y}: {text}");
    }
    let text = film(&drawn(0.25, 16.0));
    assert!(text.contains("squeezed [one") && text.contains("the letters of \"OPEN LATE\" are pressed 64 times narrower than their font: about 15 px wide and 1168 px tall"), "{text}");
    let facts = run(&["facts", f.to_str().unwrap(), "--at", "1"]).1;
    assert!(facts.contains("pressed 64× narrower"), "{facts}");
    let read = run(&["read", f.to_str().unwrap()]).1;
    assert!(read.contains("warning  \"OPEN LATE\"") && read.contains("its letters are pressed so thin"), "{read}");
    let html = |look: &str| format!("<h1 style=\"position: absolute; left: 90px; top: 700px; width: 900px; font-size: 120px; text-align: center; transform: {look}\">Open late</h1>");
    assert!(!film(&html("scale(0.5, 1)")).contains("pressed"));
    assert!(film(&html("scale(0.08, 1)")).contains("squeezed [one"));
    assert!(film(&html("scale(1, 0.03)")).contains("times flatter"));
    let flip = "<style>@keyframes flip { 0% { transform: scale(1, 1) } 50% { transform: scale(0.01, 1) } 100% { transform: scale(1, 1) } }</style><h1 style=\"position: absolute; left: 90px; top: 700px; width: 900px; font-size: 120px; text-align: center; animation: flip 1s\">Open late</h1>";
    assert!(!film(flip).contains("pressed"));
    let kinetic = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/kinetic-type");
    let whole = std::fs::read_to_string(kinetic.join("film.html")).unwrap();
    std::fs::copy(kinetic.join("beat-one-cut.mp3"), d.join("beat-one-cut.mp3")).unwrap();
    std::fs::write(&f, &whole).unwrap();
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("pressed"));
    let (a, b) = (whole.find("{{sentence | ").unwrap() + 13, whole.find("}}\",").unwrap());
    std::fs::write(&f, format!("{}We are open late on Fridays for everyone who works all week{}", &whole[..a], &whole[b..])).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert_eq!(text.matches("squeezed [").count(), 1, "{text}");
    assert!(text.contains("\"WE ARE OPEN LATE"), "{text}");
    std::fs::write(&f, format!("{}Leaves|fall:drop / at|10:30{}", &whole[..a], &whole[b..])).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("\"fall:drop\": drop is no move. Use heavy, shrink") && !text.contains("10:30"), "{text}");
    let invite = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/event-invite/film.html");
    let (code, text) = run(&["check", invite.to_str().unwrap()]);
    assert!(code == 0, "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_leaves_out_the_cookie_question_and_the_menus_of_a_page() {
    let d = temp("banner");
    let (f, out) = (d.join("site.html"), d.join("film.html"));
    std::fs::write(&f, "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Fernhill Bakery - Sourdough in Bristol</title></head><body class=\"menu cookie-consent-given\"><div id=\"cookie-banner\"><h2>We value your privacy</h2><p>We use cookies to improve your visit here.</p><button>Accept all</button></div><a class=\"skip-link btn\" href=\"#main\">Skip to content</a><div class=\"menu\"><h3>All our departments</h3><button>Close menu</button></div><div role=\"dialog\"><h2>Get ten percent off</h2></div><main><h1>Sourdough, baked before you wake</h1><p>Every loaf rests for 36 hours.</p><h2 class=\"cookie-recipes\">Cookies on Sunday mornings</h2><p>We bake at four and deliver by seven.</p><a class=\"btn\" href=\"#\">Order a loaf</a></main></body></html>").unwrap();
    let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let film = std::fs::read_to_string(&out).unwrap();
    for w in ["Sourdough, baked before you wake", "Cookies on Sunday mornings", "Fernhill Bakery", "Order a loaf"] {
        assert!(film.contains(w), "{w}: {film}");
    }
    for w in ["utf-8", "privacy", "Accept", "Skip to", "departments", "Close menu", "percent"] {
        assert!(!film.contains(w), "{w}: {film}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn real_rolling_grows_louder_with_speed_without_a_machine_beat_or_rumble() {
    let d = temp("rolling");
    let made = |words: &str| -> Vec<f64> {
        let out = d.join("r.wav");
        let (code, text) = run(&["sounds", words, "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&out).args(["-ac", "1", "-ar", "8000", "-f", "s16le", "-"]).output().unwrap().stdout;
        o.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect()
    };
    let power = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64;
    let under = |x: &[f64], hz: f64| { let k = 1.0 - (-std::f64::consts::TAU * hz / 8000.0).exp(); let (mut a, mut b) = (0.0, 0.0); x.iter().map(|v| { a += (v - a) * k; b += (a - b) * k; b }).collect::<Vec<f64>>() };
    for what in ["glass bottle rolling on wood", "glass ball rolling on wood", "stone ball rolling on stone"] {
        let [slow, usual, fast] = ["0.4", "1", "3"].map(|v| made(&format!("{what} {v} m/s 3 s")));
        let louder = 10.0 * (power(&fast) / power(&usual)).log10();
        assert!((2.0..10.0).contains(&louder), "{what}: {louder}");
        let deep = 10.0 * (power(&under(&slow, 60.0)) / power(&slow)).log10();
        assert!(deep < -10.0, "{what}: {deep}");
        let steps: Vec<f64> = fast[2400..12000].chunks_exact(40).map(|c| power(c).sqrt()).collect();
        let n = steps.len();
        let mean = steps.iter().sum::<f64>() / n as f64;
        let wave = |k: usize| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, v) in steps.iter().enumerate() {
                let w = std::f64::consts::TAU * i as f64 / n as f64;
                let v = (v - mean) * (0.5 - 0.5 * w.cos());
                (a, b) = (a + v * (w * k as f64).cos(), b + v * (w * k as f64).sin());
            }
            a * a + b * b
        };
        let all: Vec<f64> = (2..n / 2).map(wave).collect();
        let most = all.windows(3).skip(1).map(|w| w.iter().sum::<f64>()).fold(0.0, f64::max) / all.iter().sum::<f64>();
        assert!(most < 0.42, "{what}: one beat carries {most:.2} of the movement");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn motion_says_when_an_arm_covers_the_face() {
    let d = temp("face");
    let film = |moves: &str| {
        let figure = walker_of("{-4 + 4*ramp(t,0.1,2)} 0 0").replace("side=1\"", "side=1 jump=2.6 0.3\"");
        world_with(&format!("{figure}<mesh id=\"armR\" shape=\"box\" size=\"0.15 0.5 0.15\" pos=\"-4 1.75 0.4\" moves=\"{moves}\"/><mesh id=\"foreR\" shape=\"box\" size=\"0.12 0.46 0.12\" pos=\"-4 1.27 0.4\" moves=\"forearm on=#armR\"/>")).replacen("<scene", "<moves name=\"raise\" values=\"on=\">hinge it @on at=0 0.5 0 axis=0 0 1\nmotor turn to={150*(ramp(t,3.2,3.5)-ramp(t,4,4.3))} force=40</moves><scene", 1)
    };
    let far = physics_of(&d, "one", &film("upper-arm")).1;
    assert!(!far.contains("covers #head") && !far.contains("into #head"), "{far}");
    let near = physics_of(&d, "two", &film("raise on=#body")).1;
    assert!(near.lines().any(|l| l.contains("#armR  covers #head for the camera from 3.") && l.contains(" to 4.") && l.contains("% of it at most")), "{near}");
    let round = |size: &str| film(&format!("upper-arm size={size}")).replace("moves=\"forearm on=#armR\"", &format!("moves=\"forearm on=#armR size={size}\"")).replace("size=\"0.5\" pos=\"0 2.3 0\"", "size=\"0.95\" pos=\"0 2.43 0\"");
    let calm = physics_of(&d, "calm", &round("1")).1;
    assert!(!calm.contains("covers #head"), "{calm}");
    let wide = physics_of(&d, "wide", &round("1.5")).1;
    assert!(!wide.contains("covers #head"), "a jump lifts the arm over the face: {wide}");
    let nod = physics_of(&d, "nod", &round("1").replace("size=\"0.95\" pos=\"0 2.43 0\"", "size=\"0.95\" pos=\"0 2.43 0\" turn=\"0 {60*ramp(t,3.5,4)} 0\"")).1;
    let arm = |said: &str| said.lines().find(|l| l.trim_start().starts_with("#armR ") && l.contains("swings")).unwrap().split("at the end, at ").last().unwrap().to_string();
    assert_eq!(arm(&nod), arm(&calm), "the arm turns with the head");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_followed_drawing_is_cut_only_when_its_ink_leaves_the_frame() {
    let d = temp("followed");
    let f = d.join("f.html");
    let told = |low: f64| {
        std::fs::write(&f, format!("<film width=\"800\" height=\"450\"><style>film {{ background: #fff }}</style><scene duration=\"4s\" style=\"padding: 0\"><div id=\"box\" style=\"position: absolute; left: 300px; top: 270px; width: 200px; height: 200px\"><svg viewBox=\"0 0 100 100\" style=\"width: 200px; height: 200px\"><rect x=\"20\" y=\"20\" width=\"60\" height=\"{low}\" fill=\"#d9761a\"/></svg></div><camera follow=\"#box\" at=\"0.5s\" zoom=\"1.5\" time=\"0.5s\"/></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1.contains("the edge of the film cuts it off")
    };
    assert_eq!((told(40.0), told(75.0)), (false, true));
}

#[test]
fn a_morph_is_rendered_by_several_cores_at_once() {
    let d = temp("morph-cores");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="30"><scene duration="3s"><world light="soft" camera="{0.5 + 0.2*t} 1.7 5.6" look="0 1.25 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="40 1 40" color="#dfeaf6"/><mesh id="ball" shape="sphere" size="1.2" pos="0 0.6 0" color="#e4572e"/><thing id="vase" name="vase" colors="#e4572e #14243d"/><morph on="ball" to="vase" at="0.2s" over="1.6s"/><coat on="vase" color="#e8a33c" at="1.9s" over="0.9s"/></world></scene></film>"##).unwrap();
    for (n, cores) in ["4", "8"].iter().enumerate() {
        let out = d.join(format!("o{n}.mp4"));
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).args(["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]).env("PF_CORES", cores).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && out.exists() && !text.contains("panicked"), "{cores} cores: {text}");
        let _ = std::fs::remove_dir_all(d.join(".postyframes"));
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_join_that_can_not_carry_never_stops_the_film() {
    let d = temp("join-soft");
    let f = d.join("f.html");
    let film = |old: &str, new: &str| std::fs::write(&f, format!("<film width=\"200\" height=\"200\" fps=\"10\"><scene duration=\"1s\"><svg viewBox=\"0 0 100 100\" style=\"width: 100px\">{old}</svg></scene><scene duration=\"1s\"><svg viewBox=\"0 0 100 100\" style=\"width: 100px\">{new}</svg></scene></film>")).unwrap();
    let shape = |more: &str| format!("<path {more} d=\"M10 10H90V90H10Z\" fill=\"#f00\"/>");
    for (old, new, said) in [
        (shape("id=\"p\" join=\"stone\""), shape("id=\"q\" join=\"stone\" style=\"animation: pop 0.4s 0.5s\""), "it is not there in the first frame of its scene"),
        (shape("id=\"p\""), shape("id=\"q\" join=\"stone\""), "needs the same join on an element of the scene before or after"),
        (shape("id=\"p\""), shape("id=\"q\" join=\"#none\""), "nothing visible there has id=\"none\""),
        (shape("id=\"p\" join=\"stone\" style=\"animation: leave 0.2s 0.3s\""), shape("id=\"q\" join=\"stone\""), "it is already gone when the scene before ends"),
    ] {
        film(&old, &new);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 2 && text.lines().any(|l| l.starts_with("warning") && l.contains(said)), "{text}");
        let still = |name: &str| {
            let png = d.join(name);
            assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "1.95", "-o", png.to_str().unwrap()]).0, 0);
            image::open(png).unwrap().to_rgb8()
        };
        let with = still("a.png");
        film(&old, &new.replace(" join=\"stone\"", "").replace(" join=\"#none\"", ""));
        assert!(with == still("b.png"), "{said}: the film goes on as without the join");
        film(&old, &new);
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("o.mp4").to_str().unwrap(), "--draft"]);
        assert_eq!(code, 0, "{text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_camera_stays_on_a_thing_when_its_coat_is_done() {
    let d = temp("coat-shot");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"4s\" style=\"padding: 0px\"><world light=\"soft\" background=\"#ffffff\" shadows=\"off\" style=\"position: absolute; inset: 0px\"><group id=\"pair\"><mesh shape=\"box\" size=\"1 1 1\" pos=\"-1 0.5 0\" color=\"#d02020\"/><mesh shape=\"sphere\" size=\"0.6\" pos=\"1 0.3 0\" color=\"#d02020\"/></group><coat on=\"pair\" color=\"#c01818\" at=\"1s\" over=\"0.8s\"/><shot on=\"pair\"/></world></scene></film>").unwrap();
    let red = |c: &[u8; 3]| c[0] > 100 && (c[1] as f64) < c[0] as f64 * 0.6;
    let all: Vec<(f64, f64, f64)> = [0.8, 1.6, 2.2, 3.8].iter().map(|t| painted(&f, *t, red)).collect();
    assert!(all[0].0 > 1000.0 && all.iter().all(|x| (x.0 / all[0].0 - 1.0).abs() < 0.12 && (x.1 - all[0].1).abs() < 8.0 && (x.2 - all[0].2).abs() < 8.0), "{all:?}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_change_too_small_to_notice_is_not_warned_about() {
    let d = temp("small-change");
    let f = d.join("f.html");
    let film = |side: u32| std::fs::write(&f, format!("<film width=\"400\" height=\"400\"><scene duration=\"2s\" style=\"padding: 0px\"><svg viewBox=\"0 0 100 100\" style=\"position: absolute; left: 100px; top: 100px; width: {side}px\"><path id=\"box\" d=\"M10 10H90V90H10Z\" fill=\"#c03020\" morph=\"M90 10H10V90H90Z\" at=\"0.5s\" each=\"0.8s\"/></svg></scene></film>")).unwrap();
    film(200);
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("looks broken there"));
    film(50);
    assert!(!run(&["check", f.to_str().unwrap()]).1.contains("looks broken there"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_takes_no_price_from_an_example_and_no_copy_button() {
    let d = temp("sample");
    let (f, out) = (d.join("site.html"), d.join("film.html"));
    let start = |body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><title>Fernhill | Bread</title></head><body><h1>Sourdough, baked before you wake</h1><p>Every loaf rests for 36 hours.</p><p>We bake at four and deliver by seven.</p>{body}</body></html>")).unwrap();
        let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let film = std::fs::read_to_string(&out).unwrap();
        film[film.find("const page").unwrap()..film.find("</script>").unwrap()].to_string()
    };
    let brief = start("<div><figure><img src=\"a.jpg\"><figcaption>Old: <b>$3.80</b></figcaption></figure><figure><img src=\"b.jpg\"><figcaption>New: <b>$4.20</b></figcaption></figure></div><button>Copy</button><button>Sign in</button><button>Order a loaf</button>");
    assert!(!brief.contains('$') && !brief.contains("Copy") && !brief.contains("Sign in") && brief.contains("button: \"Order a loaf\""), "{brief}");
    let brief = start("<div><span>$19</span><span>a month</span></div><p>Baked on the 1<sup>st</sup></p>");
    assert!(brief.contains("price: \"$19\"") && brief.contains("price_words: \"a month\""), "{brief}");
    let brief = start("<div><del>$25</del> <b>$19</b></div>");
    assert!(!brief.contains("$25") && brief.contains("price: null"), "{brief}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_goes_to_no_address_of_this_computer_or_a_private_network() {
    let d = temp("address");
    let out = d.join("film.html");
    for (at, word) in [("http://127.0.0.1:9/", "a private network"), ("http://localhost:9/", "a private network"), ("http://2130706433/", "a private network"), ("http://[::1]:9/", "a private network"), ("https://192.168.1.1/", "a private network"), ("http://169.254.169.254/latest", "a private network"), ("ftp://example.com/", "Only http and https"), ("file:///etc/hosts", "Only http and https"), ("https://me:word@example.com/", "a name, a password")] {
        let (code, text) = run(&["start", at, "-o", out.to_str().unwrap()]);
        let unread = cfg!(windows) && at.contains("2130706433") && text.contains("was not found");
        assert!(code == 2 && (text.contains(word) || unread) && text.contains("Save the page in your browser"), "{at}: {text}");
        assert!(!out.exists() && !d.join("site").exists(), "{at}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_shows_a_picture_only_beside_the_words_it_stands_with() {
    let d = temp("beside");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    for (n, c) in [("a", [200u8, 40, 40]), ("b", [40, 40, 200]), ("c", [40, 200, 40]), ("d", [90, 20, 40])] {
        image::RgbImage::from_fn(900, 600, |x, y| image::Rgb([c[0], c[1].wrapping_add((x / 6) as u8), c[2].wrapping_add((y / 5) as u8)])).save(d.join(format!("{n}.png"))).unwrap();
    }
    std::fs::write(&f, "<!DOCTYPE html><html><head><title>Ines Falk, chair maker</title><link rel=\"canonical\" href=\"https://www.inesfalk.example/\"></head><body><main><h1>Chairs that outlive their owners</h1><img src=\"a.png\"><section><img src=\"b.png\"><h2>See the whole workshop from the street</h2></section><h2>Your chair stays yours for life</h2><ul><li><img src=\"c.png\"><strong>Oil</strong></li><li><img src=\"d.png\"><strong>Wax</strong></li></ul><div><h3>One chair, made for you</h3><p>$300 a month</p></div></main></body></html>").unwrap();
    std::fs::create_dir(d.join("site")).unwrap();
    std::fs::write(d.join("site/logo.svg"), "mine").unwrap();
    let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 0 && text.contains("\"See the whole workshop from the street\" with b.png, \"Your chair stays yours for life\"\n") && text.contains("name \"Ines Falk\"") && text.contains("price: \"$300\", \"a month. One chair, made for you\""), "{text}");
    assert_eq!(std::fs::read_to_string(d.join("site/logo.svg")).unwrap(), "mine");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_draws_a_thing_only_for_a_word_that_names_it_for_certain() {
    let d = temp("drawn");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    let start = |words: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><title>Nord | Evenings</title></head><body><h1>Learn a language after work</h1><h2>Short and sweet</h2><h2>{words}</h2><h2>We answer every letter within a day</h2><h2>Pay only for the evenings you come</h2></body></html>")).unwrap();
        let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert!(code == 0 && !text.contains("Short and sweet"), "{text}");
        text
    };
    assert!(start("Miss a class and repeat it free").contains("a drawn book stands beside"));
    let (code, said) = run(&["check", out.to_str().unwrap()]);
    assert!(code == 0, "{said}");
    for w in ["Book a free evening with us today", "House calls every Thursday afternoon", "First class help for every beginner"] {
        assert!(!start(w).contains("a drawn"), "{w}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_recipes_for_details_in_the_guide_are_ready_to_copy() {
    let d = temp("recipes");
    let f = d.join("f.html");
    let (first, second) = (run(&["guide", "3d"]).1, run(&["guide", "3d", "2"]).1);
    assert!(first.contains("**Details of middle size") && !first.contains("**Five recipes") && second.contains("**Five recipes"), "{first}");
    let part = second.split("**Five recipes").nth(1).unwrap().split("\n- ").next().unwrap();
    let codes: Vec<&str> = part.split("```html").skip(1).map(|c| c.split("```").next().unwrap()).collect();
    assert_eq!(codes.len(), 6);
    for code in codes {
        std::fs::write(&f, format!("<film width=\"640\" height=\"640\"><scene duration=\"1s\" style=\"padding: 0px\"><world light=\"soft\" camera=\"0 1 5\" look=\"0 0.6 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"30 1 30\" color=\"#cfc6b8\"/>{code}</world></scene></film>")).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(!text.lines().any(|l| l.starts_with("error")), "{code}\n{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_skin_shows_whole_on_every_side_of_a_box_with_round_edges() {
    let d = temp("round-skin");
    let f = d.join("f.html");
    let shot = |round: &str, turn: &str| {
        std::fs::write(&f, format!(r##"<film width="320" height="320" fps="30" style="background: #fff"><scene duration="1s" style="padding: 0px"><world light="soft" shadows="off" camera="0 0 4" look="0 0 0" style="position: absolute; inset: 0px"><mesh shape="box" size="1.4 1.4 1.4" turn="{turn}"{round}><skin width="256" height="256"><div style="position:absolute; left:0; top:0; width:128px; height:128px; background:#e01010"></div><div style="position:absolute; left:128px; top:0; width:128px; height:128px; background:#10c010"></div><div style="position:absolute; left:0; top:128px; width:128px; height:128px; background:#1010e0"></div><div style="position:absolute; left:128px; top:128px; width:128px; height:128px; background:#e0e010"></div></skin></mesh></world></scene></film>"##)).unwrap();
        let out = d.join("s.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&out).unwrap().to_rgb8()
    };
    for turn in ["0 0 0", "0 90 0", "0 180 0", "0 -90 0", "90 0 0", "-90 0 0"] {
        let (a, b) = (shot("", turn), shot(" round=\"0.05\"", turn));
        for (x, y) in [(130, 130), (190, 130), (130, 190), (190, 190), (152, 152), (168, 168)] {
            let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
            assert!((0..3).all(|i| p[i].abs_diff(q[i]) < 24), "turn {turn} at {x} {y}: {p:?} {q:?}");
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn only_one_of_several_boxes_in_a_draft_has_the_strip_of_tape() {
    let d = temp("strip");
    let (b, f) = (d.join("b.md"), d.join("f.html"));
    std::fs::write(&b, "# Brief\nEach film is a real 3D scene.\n\n## 1. Parcelo (moving boxes)\n- **Shape:** Tall (1080x1920). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Pack less stress\" / \"Parcelo\"\n- **Mood:** Friendly\n- **What is seen and moves:** An open cardboard box stands on the floor. The flaps fold shut and a strip of tape runs across. More closed boxes stack up around it.\n").unwrap();
    let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let film = std::fs::read_to_string(&f).unwrap();
    let boxes: Vec<&str> = film.lines().filter(|l| l.contains("<thing name=\"cardboard-box\"")).collect();
    assert!(boxes.len() > 2, "{film}");
    assert_eq!(boxes.iter().filter(|l| l.contains(" strip=\"1\"")).count(), 1, "{boxes:#?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_swallowed_whole_after_they_were_read_are_a_handover() {
    let d = temp("swallowed");
    let f = d.join("f.html");
    let see = |r: &str| {
        std::fs::write(&f, format!(r##"<film width="1000" height="1000"><style>film {{ background: #fff; color: #111 }} p, svg {{ position: absolute; margin: 0; left: 100px }} p {{ font-size: 90px }} @keyframes in {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }}</style><scene duration="6s" style="padding: 0px"><p style="top: 400px">Under it</p><svg decorative viewBox="0 0 1000 1000" style="left: 0px; top: 0px; width: 1000px"><circle cx="500" cy="500" r="{r}" fill="#00f"/></svg><p style="top: 410px; color: #fff; animation: in 0.2s 3s both">On top</p></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let read = see("{800*ramp(t, 2, 2.4)}");
    assert!(!read.contains(" covered "), "{read}");
    let early = see("{800*ramp(t, 0.3, 0.6)}");
    assert!(early.contains(" covered "), "{early}");
    let back = see("{800*ramp(t, 2, 2.4)-800*ramp(t, 2.7, 2.9)}");
    assert!(back.contains(" covered "), "{back}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_joined_drawing_may_pass_the_name_of_an_ending_as_it_arrives() {
    let d = temp("arrives");
    let f = d.join("f.html");
    let see = |join: &str, y: &str| {
        std::fs::write(&f, format!(r##"<film width="1080" height="1080" fps="30"><style>film {{ background: #fff; color: #111 }}</style><scene id="a" duration="2s" style="padding: 0px"><svg id="card" viewBox="0 0 100 100" style="position: absolute; left: 290px; top: 560px; width: 500px"><rect x="0" y="0" width="100" height="100" fill="#141414"/></svg></scene><scene id="close" duration="4s"><ending name="Sudsy" style="font-size: 216px"><svg {join} viewBox="0 0 100 100" style="width: 100%; overflow: visible"><rect x="0" y="{y}" width="100" height="100" fill="#141414"/></svg></ending></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let joined = r##"join="#card""##;
    let passes = see(joined, "0");
    assert!(passes.contains("frames checked") && !passes.contains(" covered "), "{passes}");
    let stays = see(joined, "40");
    assert!(stays.contains(" covered "), "{stays}");
    let later = see(joined, "{90*ramp(t, 1.5, 1.7)-90*ramp(t, 2.0, 2.2)}");
    assert!(later.contains(" covered "), "{later}");
    let own = see("", "{90-90*ramp(t, 0.2, 0.5)}");
    assert!(own.contains(" covered "), "{own}");
    for y in ["40", "65", "90", "{65*ramp(t, 1.5, 1.8)}"] {
        let settles = see(joined, y);
        let told: Vec<&str> = settles.lines().filter(|l| l.contains(" covered ") || l.contains(" contrast ")).collect();
        assert!(told.len() == 1 && told[0].contains(" covered ") && told[0].contains("Sudsy"), "{y}: {settles}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn words_and_logos_under_the_buttons_of_an_app_are_named_with_the_way_out() {
    let d = temp("buttons");
    let f = d.join("f.html");
    image::RgbImage::from_pixel(200, 100, image::Rgb([200, 40, 40])).save(d.join("logo.png")).unwrap();
    let film = |head: &str, body: &str| std::fs::write(&f, format!("<film width=\"1080\" height=\"1920\" fps=\"10\" {head}><style>film {{ background: #fff; color: #111 }} p {{ position: absolute; margin: 0px; font-size: 80px; line-height: 1; white-space: nowrap }}</style><scene duration=\"2s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let check = || run(&["check", f.to_str().unwrap()]).1;
    let low = "<p id=\"low\" style=\"left: 300px; top: 1750px\">Order today</p><p id=\"mid\" style=\"left: 200px; top: 700px\">Fresh bread</p>";
    film("for=\"tiktok reels shorts\"", low);
    let text = check();
    let line = text.lines().find(|l| l.contains("under-buttons")).unwrap_or_else(|| panic!("{text}"));
    assert!(line.contains("#low \"Order today\"") && line.contains("TikTok below y 1260, Reels below y 1248, Shorts below y 1248") && line.contains("Move it up 5") && line.contains("ads"), "{line}");
    assert!(!text.contains("#mid \"Fresh"), "{text}");
    film("", low);
    assert!(!check().contains("under-buttons"));
    let facts = run(&["facts", f.to_str().unwrap()]).1;
    assert!(facts.contains("Under the buttons of TikTok, Reels, Shorts") && facts.contains("#low") && facts.contains("2025-04-15") && facts.contains("https://ads.tiktok.com/"), "{facts}");
    std::fs::write(d.join("brief.md"), "# Fresh bread\n\nA 2 s vertical film for TikTok. Words: \"Fresh bread\", \"Order today\".\n").unwrap();
    assert!(check().contains("under-buttons"), "{}", check());
    std::fs::remove_file(d.join("brief.md")).unwrap();
    film("for=\"tiktok\"", "<p style=\"left: 600px; top: 600px; font-size: 60px\">Fresh bread</p>");
    assert!(!check().contains("under-buttons"), "{}", check());
    film("for=\"tiktok\"", "<p style=\"left: 640px; top: 1000px; font-size: 60px\">Fresh bread</p>");
    assert!(check().contains("TikTok right of x 780"), "{}", check());
    film("for=\"shorts\"", "<img id=\"logo\" src=\"logo.png\" style=\"position: absolute; left: 400px; top: 60px; width: 200px\"><p style=\"left: 200px; top: 700px\">Fresh bread</p>");
    assert!(check().contains("#logo (x 400 to 600, y 60 to 160)") && check().contains("Move it down 228 px"), "{}", check());
    film("for=\"insta\"", low);
    assert!(check().contains("\"insta\" is not known. Use tiktok, reels, stories, shorts"));
    std::fs::write(&f, "<film width=\"640\" height=\"360\" for=\"tiktok\"><scene duration=\"1s\"><h1>Hi</h1></scene></film>").unwrap();
    assert!(check().contains("does nothing on a 640×360 film"), "{}", check());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn captions_stand_in_the_free_box_of_the_named_apps_on_any_number_of_cores() {
    let d = temp("capzone");
    let make = |name: &str, head: &str, cores: &str| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        let (f, v) = (home.join("f.html"), home.join("f.mp4"));
        std::fs::write(home.join("w.json"), "{\"words\": [[\"Fresh\", 0.1, 0.5], [\"bread\", 0.5, 0.9], [\"daily\", 0.9, 1.4]], \"length\": 1.6}").unwrap();
        std::fs::write(&f, format!("<film width=\"270\" height=\"480\" fps=\"10\" {head}><scene duration=\"2s\"><captions words=\"w.json\"/></scene></film>")).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", "processor").env("PF_CORES", cores).args(["render", f.to_str().unwrap(), "-o", v.to_str().unwrap()]).output().unwrap();
        let said = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && said.contains(" Made ") && !said.contains("Made 0 "), "{said}{}", String::from_utf8_lossy(&o.stderr));
        std::fs::read(v).unwrap()
    };
    let (one, many, plain) = (make("one", "for=\"tiktok shorts\"", "1"), make("many", "for=\"tiktok shorts\"", "7"), make("plain", "", "3"));
    assert!(one == many && one != plain);
    let facts = run(&["facts", d.join("one/f.html").to_str().unwrap()]).1;
    assert!(facts.contains("Captions stand in the free box of TikTok ads") && facts.contains("x 30 to 195"), "{facts}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_ellipse_cuts_a_box_to_an_oval_and_moves_into_another() {
    let d = temp("ellipse");
    let (f, png) = (d.join("f.html"), d.join("f.png"));
    let film = |css: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"10\"><style>film {{ background: #fff; color: #000 }} .b {{ position: absolute; left: 50px; top: 100px; width: 300px; height: 200px; background: #f00; {css} }} @keyframes a {{ from {{ clip-path: ellipse(10% 50%) }} to {{ clip-path: ellipse(50% 10%) }} }}</style><scene duration=\"2s\" style=\"padding: 0px\"><div class=\"b\"></div></scene></film>")).unwrap();
    let look = |at: &str, seen: &[(u32, u32, bool)]| {
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let img = image::open(&png).unwrap().to_rgb8();
        for (x, y, red) in seen {
            let got = img.get_pixel(*x, *y).0;
            let want = if *red { [255, 0, 0] } else { [255, 255, 255] };
            assert!(got.iter().zip(&want).all(|(a, b)| a.abs_diff(*b) < 12), "at {at}, {x} {y}: {got:?}, not {want:?}");
        }
    };
    for css in ["clip-path: ellipse(50% 40% at 50% 50%)", "clip-path: ellipse(50% 40%)", "clip-path: ellipse(150px 80px at center)"] {
        film(css);
        look("0.5", &[(200, 200, true), (56, 200, true), (344, 200, true), (200, 126, true), (200, 274, true), (200, 114, false), (200, 286, false), (60, 110, false), (340, 290, false)]);
    }
    film("clip-path: ellipse(20% 50% at 25% 50%)");
    look("0.5", &[(125, 200, true), (125, 106, true), (71, 200, true), (179, 200, true), (59, 200, false), (191, 200, false)]);
    film("animation: a 1s linear both");
    look("0", &[(200, 110, true), (240, 200, false)]);
    look("0.5", &[(200, 146, true), (200, 134, false), (284, 200, true), (296, 200, false)]);
    look("1.5", &[(200, 170, false), (340, 200, true)]);
    for (css, said) in [
        ("clip-path: ellipse(50%)", "needs two sizes, half the width and half the height of the oval: ellipse(50% 40% at 50% 50%)"),
        ("clip-path: ellipse()", "needs two sizes"),
        ("clip-path: ellipse(50% 40% 30%)", "needs two sizes"),
        ("clip-path: ellipse(-5% 40%)", "needs two sizes"),
        ("clip-path: star(5)", "Use inset(), circle(), ellipse() or polygon()"),
    ] {
        film(css);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains(said), "{css}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn shadows_outlines_masks_polygons_and_conic_gradients_look_like_css_on_any_number_of_cores() {
    let d = temp("cssmore");
    let (f, png) = (d.join("f.html"), d.join("f.png"));
    let film = |css: &str, body: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"10\"><style>film {{ background: #fff; color: #000 }} .b {{ position: absolute; left: 100px; top: 100px; width: 200px; height: 200px }} p {{ position: absolute; margin: 0px; font-weight: 800; line-height: 1 }} {css}</style><scene duration=\"1s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let draw = || {
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        let img = image::open(&png).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (400, 400));
        img
    };
    let near = |img: &image::RgbImage, x: u32, y: u32, want: [u8; 3]| {
        let got = img.get_pixel(x, y).0;
        assert!(got.iter().zip(&want).all(|(a, b)| a.abs_diff(*b) < 12), "{x} {y}: {got:?}, not {want:?}");
    };
    film(".b { background: conic-gradient(#f00 0deg 90deg, #0f0 90deg 180deg, #00f 180deg 270deg, #000 270deg 360deg) }", "<div class=\"b\"></div>");
    let img = draw();
    [(250, 150, [255, 0, 0]), (250, 250, [0, 255, 0]), (150, 250, [0, 0, 255]), (150, 150, [0, 0, 0])].iter().for_each(|(x, y, c)| near(&img, *x, *y, *c));
    film(".b { background: conic-gradient(from 90deg, #f00 25%, #0f0 25%) }", "<div class=\"b\"></div>");
    let img = draw();
    near(&img, 250, 250, [255, 0, 0]);
    near(&img, 250, 150, [0, 255, 0]);
    film(".b { background: repeating-conic-gradient(#f00 0deg 90deg, #00f 90deg 180deg) }", "<div class=\"b\"></div>");
    let img = draw();
    [(250, 150, [255, 0, 0]), (250, 250, [0, 0, 255]), (150, 250, [255, 0, 0]), (150, 150, [0, 0, 255])].iter().for_each(|(x, y, c)| near(&img, *x, *y, *c));
    film(".b { background: #f00; clip-path: polygon(0% 0%, 100% 0%, 0% 100%) }", "<div class=\"b\"></div>");
    let img = draw();
    near(&img, 130, 130, [255, 0, 0]);
    near(&img, 270, 270, [255, 255, 255]);
    film(".b { background: #00f; -webkit-mask-image: linear-gradient(to right, transparent, #000 50%) } .in { position: absolute; left: 0px; top: 0px; width: 200px; height: 100px; background: #f00 }", "<div class=\"b\"><div class=\"in\"></div></div>");
    let img = draw();
    near(&img, 280, 250, [0, 0, 255]);
    near(&img, 280, 150, [255, 0, 0]);
    near(&img, 150, 250, [128, 128, 255]);
    near(&img, 150, 150, [255, 128, 128]);
    near(&img, 50, 50, [255, 255, 255]);
    film(".b { background: #0f0; outline: 10px solid #f00; outline-offset: 10px }", "<div class=\"b\"></div>");
    let img = draw();
    near(&img, 85, 200, [255, 0, 0]);
    near(&img, 95, 200, [255, 255, 255]);
    near(&img, 105, 200, [0, 255, 0]);
    let count = |img: &image::RgbImage, c: [u8; 3]| img.pixels().filter(|p| p.0.iter().zip(&c).all(|(a, b)| a.abs_diff(*b) < 12)).count();
    let word = "<p style=\"left: 60px; top: 100px; font-size: 200px\">I</p>";
    film("p { text-shadow: 100px 40px 0px #f00, 200px 0px #00f }", word);
    let img = draw();
    let (own, red, blue) = (count(&img, [0, 0, 0]), count(&img, [255, 0, 0]), count(&img, [0, 0, 255]));
    assert!(own > 1000 && own.abs_diff(red) < own / 10 && own.abs_diff(blue) < own / 10, "{own} {red} {blue}");
    film("p { color: #fff; -webkit-text-stroke: 20px #f00; paint-order: stroke fill }", word);
    let under = draw();
    film("p { color: #0f0; -webkit-text-stroke: 20px #f00 }", word);
    let over = draw();
    assert!(count(&under, [255, 0, 0]) > 1000 && count(&over, [0, 255, 0]) * 3 < own * 2 && count(&over, [255, 0, 0]) > count(&under, [255, 0, 0]), "{own} {} {}", count(&over, [0, 255, 0]), count(&over, [255, 0, 0]));
    film("p { color: transparent; -webkit-text-stroke: 8px #f00 }", word);
    assert!(count(&draw(), [255, 0, 0]) > 500 && run(&["check", f.to_str().unwrap()]).0 == 0, "{}", run(&["check", f.to_str().unwrap()]).1);
    for (css, said) in [
        (".b { mask-image: url(a.png) }", "A mask is a gradient"),
        (".b { clip-path: polygon(0% 0%, 100% 100%) }", "at least three corners"),
        (".b { clip-path: polygon(0% 0%, 100%, 0% 100%) }", "is not a corner"),
        (".b { text-shadow: 4px #000 }", "needs right, down and blur"),
        (".b { outline: 2px dashed #000 }", "Use solid"),
    ] {
        film(css, "<div class=\"b\">Hi</div>");
        let text = run(&["check", f.to_str().unwrap()]).1;
        assert!(text.contains(said), "{css}: {text}");
    }
    film("@keyframes a { from { clip-path: polygon(0% 0%, 0% 0%, 0% 100%, 0% 100%) } to { clip-path: polygon(0% 0%, 100% 0%, 100% 100%, 0% 100%) } } .b { background: conic-gradient(#f00, #00f, #f00); animation: a 1s linear both; mask-image: radial-gradient(circle, #000 40%, transparent) } p { color: #fff; font-size: 60px; -webkit-text-stroke: 8px #000; paint-order: stroke fill; text-shadow: 0px 6px 12px rgba(0, 0, 0, 0.6); outline: 2px solid #0a0; animation: rise 0.6s both }", "<div class=\"b\"></div><p split=\"letters\" style=\"left: 40px; top: 300px\">Fresh bread</p>");
    let make = |cores: &str| {
        let home = d.join(cores);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::copy(&f, home.join("f.html")).unwrap();
        let v = home.join("f.mp4");
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).env("PF_DRAW", "processor").env("PF_CORES", cores).args(["render", home.join("f.html").to_str().unwrap(), "-o", v.to_str().unwrap()]).output().unwrap();
        let said = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && said.contains(" Made ") && !said.contains("Made 0 "), "{said}{}", String::from_utf8_lossy(&o.stderr));
        std::fs::read(v).unwrap()
    };
    assert!(make("1") == make("7"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_outline_makes_white_words_on_a_white_ground_readable_for_check() {
    let d = temp("rimread");
    let f = d.join("f.html");
    let check = |css: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\" fps=\"10\"><style>film {{ background: #f4f4f4 }} h1 {{ color: #fff; font-size: 140px; {css} }}</style><scene duration=\"2s\"><h1>Fresh bread</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let low = |t: &str| t.lines().any(|l| l.contains("contrast"));
    assert!(low(&check("")), "{}", check(""));
    let text = check("-webkit-text-stroke: 14px #111; paint-order: stroke fill");
    assert!(!low(&text), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

const DRAFTS: [(&str, &str); 4] = [
    ("flat", "# Fold\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Fresh bread every morning\" / \"Baked at five\" / \"Fold\"\n- **Colours:** #FFD23F (mustard), #D1342F (red), #3B2A20 (brown).\n- **What is seen and moves:** A cup of coffee steams.\n"),
    ("falls", "# Orchard\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Picked today\" / \"Orchard\"\n- **Colours:** #F6EAD8 (cream), #2A1C14 (brown), #C8421F (red).\n- **What is seen and moves:** An apple falls and lands on the ground.\n"),
    ("solid", "# Lumo\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Warm light all evening\" / \"Lumo\"\n- **Colours:** #F6EAD8 (cream), #2A1C14 (brown), #C8421F (red).\n- **What is seen and moves:** A 3D camera moves around an apple.\n"),
    ("street", "# Vela\n- **Shape:** Tall (1080x1920). **Length:** 9 seconds.\n- **On-screen words, in order:** \"Ride to work\" / \"Vela\"\n- **Colours:** #F6EAD8 (cream), #2A1C14 (brown), #C8421F (red).\n- **What is seen and moves:** A 3D scooter drives down a street.\n"),
];

fn drafted(d: &std::path::Path, name: &str, brief: &str) -> (std::path::PathBuf, String) {
    let home = d.join(name);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("brief.md"), brief).unwrap();
    let f = home.join("film.html");
    let (code, text) = run(&["start", home.join("brief.md").to_str().unwrap(), "-o", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{name}: {text}");
    let film = std::fs::read_to_string(&f).unwrap();
    (f, film)
}

#[test]
fn a_brief_without_an_app_gives_a_draft_without_one() {
    let d = temp("draftsame");
    for (name, brief) in DRAFTS {
        let film = drafted(&d, name, brief).1;
        assert!(!film.contains(" for=\""), "{name}: {film}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_brief_that_names_an_app_gives_a_draft_with_its_words_in_the_free_box() {
    let d = temp("draftapp");
    for (name, brief) in DRAFTS {
        let (f, film) = drafted(&d, name, &brief.replacen("\n- **Shape:**", "\nA film for TikTok, Instagram Reels and YouTube Shorts.\n- **Shape:**", 1));
        assert!(film.contains(" for=\"tiktok reels shorts\""), "{name}: {film}");
        let text = run(&["check", f.to_str().unwrap()]).1;
        assert!(!text.contains("under-buttons") && !text.contains("overlap") && !text.contains("off-screen"), "{name}: {text}\n{film}");
    }
    let wide = DRAFTS[0].1.replacen("Tall (1080x1920)", "Wide (1920x1080), for YouTube Shorts", 1);
    assert!(!drafted(&d, "wide", &wide).1.contains(" for=\""));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_tone_between_two_colours_works_for_every_copy_in_a_repeat() {
    let d = temp("tones");
    let f = d.join("f.html");
    let world = |inner: &str| format!("<world light=\"soft\" camera=\"0 0 4\" look=\"0 0 0\" style=\"position: absolute; inset: 0px\">{inner}</world>");
    let shot = |inner: &str| {
        std::fs::write(&f, format!("<film width=\"200\" height=\"200\" style=\"background: #ffffff\"><scene duration=\"1s\" style=\"padding: 0px\">{inner}</scene></film>")).unwrap();
        let out = d.join("s.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{inner}\n{text}");
        image::open(&out).unwrap().to_rgb8()
    };
    let near = |a: &image::RgbImage, b: &image::RgbImage| a.pixels().zip(b.pixels()).all(|(a, b)| (0..3).all(|i| a[i].abs_diff(b[i]) < 4));
    let mesh = |k: &str| world(&format!("<repeat n=\"2\" as=\"i\"><mesh shape=\"box\" size=\"0.9\" pos=\"{{i*1.2 - 0.6}} 0 0\" color=\"#e02010 #1020e0 {{{k}}}\"/></repeat>"));
    let fixed = shot(&mesh("0.2 + i*0.6"));
    assert!(near(&fixed, &shot(&mesh("0.2 + i*0.6 + 0*t"))));
    let (l, r) = (fixed.get_pixel(70, 100), fixed.get_pixel(130, 100));
    assert!(l[0] > l[2] && r[2] > r[0], "{l:?} {r:?}");
    for (a, b) in [
        ("<div style=\"position: absolute; inset: 0px; background: #000000 #ffffff {0.2 + i*0.4}\"></div>", "<div style=\"position: absolute; inset: 0px; background: #999999\"></div>"),
        ("<div style=\"position: absolute; inset: 0px; background: linear-gradient(90deg, #000000 #ffffff {0.2 + i*0.4} 30%, #ff0000)\"></div>", "<div style=\"position: absolute; inset: 0px; background: linear-gradient(90deg, #999999 30%, #ff0000)\"></div>"),
        ("<svg viewBox=\"0 0 10 10\" style=\"position: absolute; inset: 0px\"><rect width=\"10\" height=\"10\" fill=\"#000000 #ffffff {0.2 + i*0.4}\"/></svg>", "<svg viewBox=\"0 0 10 10\" style=\"position: absolute; inset: 0px\"><rect width=\"10\" height=\"10\" fill=\"#999999\"/></svg>"),
    ] {
        assert!(near(&shot(&format!("<repeat n=\"2\" as=\"i\">{a}</repeat>")), &shot(b)), "{a}");
    }
    let tone = "#ffd9a0 #a0c0ff {i/2}";
    shot(&world(&format!("<repeat n=\"2\" as=\"i\"><mesh id=\"b{{i}}\" shape=\"box\" size=\"0.5\"><skin width=\"64\" height=\"64\"><div style=\"position: absolute; inset: 0px; background: {tone}\"></div></skin></mesh><light pos=\"0 {{i}} 2\" color=\"{tone}\"/><text size=\"0.3\" color=\"{tone}\" edge=\"{tone}\">Hi</text><coat on=\"b{{i}}\" color=\"{tone}\" at=\"0.1s\" over=\"0.3s\"/></repeat>")));
    std::fs::write(&f, "<film width=\"200\" height=\"200\"><scene duration=\"1s\"><h1 style=\"color: #ff0000 blub 0.4\">Hi</h1></scene></film>").unwrap();
    assert!(run(&["check", f.to_str().unwrap()]).1.contains("is not a colour"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drink_keeps_its_own_colour_under_a_bright_sky() {
    let d = temp("drink");
    let seen = |name: &str, look: &str, body: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="400" height="260" fps="10"><scene duration="1s" style="padding:0px"><world light="soft" fov="20" camera="0 2.05 5.64" look="{look}" style="position:absolute; inset:0px">{body}</world></scene></film>"##)).unwrap();
        let png = d.join(format!("{name}.png"));
        let (code, text, said) = drawn_by("processor", &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{name}: {text}");
        image::open(&png).unwrap().to_rgb8().get_pixel(200, 130).0.map(|v| v as i32)
    };
    let disc = r##"<mesh shape="cylinder" size="1.6 0.01 1.6" color="#4a2c1a" shine="0.8"/>"##;
    let wall = |high: f32| format!(r##"<mesh shape="lathe" profile="0 -0.4, 0.84 -0.4, 0.84 {high}, 0.81 {high}, 0.81 -0.3" color="#ffffff"/>"##);
    let brown = |p: [i32; 3]| p[0] > p[2] * 2;
    let alone = seen("alone", "0 0 0", disc);
    let below = seen("below", "0 0 0", &format!("{disc}{}", wall(-0.02)));
    let full = seen("full", "0 0 0", &format!("{disc}{}", wall(0.12)));
    let grows = seen("grows", "0 0 0", &format!("{}{}", disc.replace("1.6 0.01 1.6", "{1.2 + 0.8*t} 0.01 {1.2 + 0.8*t}"), wall(0.12)));
    assert!(brown(full) && brown(grows), "in a cup {full:?}, with a size that changes {grows:?}");
    assert!(!brown(alone) && !brown(below), "a shiny disc on its own mirrors the sky: {alone:?}, {below:?}");
    let glass = seen("glass", "0 0.35 0", r##"<thing name="drinking-glass" colors="#d6eef2 #4a2c1a" fill="0.8"/>"##);
    assert!(brown(glass), "coffee in a glass {glass:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_bare_draft_shows_the_front_at_the_close_and_keeps_words_and_things_apart() {
    let d = temp("front");
    let draft = |name: &str, seen: &str| {
        let (b, o) = (d.join(format!("{name}.md")), d.join(format!("{name}.html")));
        std::fs::write(&b, format!("## 1. Tern\n- **Brand:** Tern\n- **Shape:** 1920x1080, wide\n- **Length:** 8 seconds\n- **What is seen and moves:** {seen}\n- **Words on screen:** \"Kept simply\" \"Tern\"\n- **World:** 3D\n")).unwrap();
        let (code, text) = run(&["start", b.to_str().unwrap(), "--film", "1", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{name}: {text}");
        std::fs::read_to_string(&o).unwrap()
    };
    let part = |text: &str, from: &str, to: &str| text.split_once(from).unwrap_or_else(|| panic!("no {from} in {text}")).1.split_once(to).unwrap().0.to_string();
    let shots = |f: &str| f.lines().filter(|l| l.contains("<shot")).map(str::to_string).collect::<Vec<_>>();
    let watch = draft("watch", "A wrist watch, 3D. It turns slowly. The camera comes closer.");
    let turn = part(&part(&watch, "<thing name=\"wristwatch\"", "/>"), "turn=\"0 {", "*t}");
    let (a, b) = turn.split_once(" + ").unwrap();
    let ends = a.parse::<f64>().unwrap() + b.parse::<f64>().unwrap() * 8.0;
    let camera: f64 = part(shots(&watch).last().unwrap(), " angle=\"", "\"").parse().unwrap();
    assert!((ends - camera).abs() < 41.0, "the watch ends at {ends}, the camera at {camera}");
    let (left, wide) = (part(&watch, ".word { position: absolute; left: ", "px"), part(&watch, "; width: ", "px"));
    let words = (left.parse::<f64>().unwrap() + wide.parse::<f64>().unwrap()) / 19.2;
    let free: f64 = part(&shots(&watch)[0], "clear=\"left ", "%").parse().unwrap();
    assert!(free - words > 1.0, "words to {words}%, the thing from {free}%");
    let robot = draft("robot", "A robot vacuum, 3D. It rolls to its dock and stops. The camera follows it.");
    assert!(shots(&robot).iter().all(|s| s.contains("robot dock")), "{robot}");
    let bottle = draft("bottle", "A glass bottle, 3D. It fills with water. The camera rises.");
    assert!(!bottle.contains("drinking-glass") && part(&bottle, "<thing name=\"bottle\"", "/>").contains("#6cc0ea") && part(&bottle, "<thing name=\"bottle\"", "/>").contains("fill=\"{"), "{bottle}");
    let shoe = draft("shoe", "A running shoe, 3D. It lands softly. The camera circles it.");
    let lands: f64 = part(&shoe, "id=\"sneaker\" pos=\"0 0 0\" lands=\"", "s").parse().unwrap();
    assert!((0.15..=0.4).contains(&lands), "{shoe}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn facts_say_when_a_turned_shape_is_sized_twice() {
    let d = temp("twice");
    let f = d.join("a.html");
    let tell = |size: &str| {
        std::fs::write(&f, format!(r##"<film width="960" height="540" fps="30"><scene duration="1s" style="padding: 0px"><world light="soft" camera="0 1.4 6" look="0 0.4 0" style="position: absolute; inset: 0px"><mesh id="cup" shape="lathe" profile="0 0, 0.22 0, 0.3 0.5, 0.26 0.5, 0.2 0.1, 0 0.1" {size} color="#e8e2d2"/></world></scene></film>"##)).unwrap();
        run(&["facts", f.to_str().unwrap()]).1
    };
    let said = tell("size=\"0.6 0.5 0.6\"");
    assert!(said.contains("Sized twice:") && said.contains("#cup") && said.contains("0.60 wide already") && said.contains("drawn 0.36 wide"), "{said}");
    for size in ["", "size=\"1\"", "size=\"2\"", "size=\"0.3\""] {
        assert!(!tell(size).contains("Sized twice"), "{size}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn what_falls_comes_in_beside_words_that_stand_above_it() {
    let d = temp("beside");
    let start = |more: &str| {
        std::fs::write(d.join("brief.md"), format!("## 1. Pebble Bank (savings app)\n- **Shape:** Square (1080x1080). **Length:** 10 seconds.\n- **On-screen words, in order:** \"Spare change\" / \"adds up\" / \"Start with 1p\" / \"Pebble Bank\"\n- **Colours:** Deep teal (#0E4D52), mint (#9FE3C4), sand (#F4EBDD)\n- **What is seen and moves:** A coin drops in from the top and a jar lands beside it.{more}\n")).unwrap();
        let f = d.join("film.html");
        let _ = std::fs::remove_file(&f);
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (std::fs::read_to_string(&f).unwrap(), run(&["check", f.to_str().unwrap()]).1)
    };
    let (film, said) = start(" \"Spare change\" sits above the jar.");
    assert!(film.contains("@keyframes beside-coin") && film.contains("id=\"coin\"") && film.contains("lands=\""), "{film}");
    assert!(!said.contains(" covered ") && !said.contains(" overlap ") && !said.contains(" expect "), "{said}");
    let (film, _) = start("");
    assert!(!film.contains("beside-"), "{film}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn pixels_with_many_triangles_are_drawn_alike_in_every_way() {
    let d = temp("way-crowded");
    for aa in [1, 2, 3, 4] {
        let f = d.join(format!("{aa}.html"));
        std::fs::write(&f, format!(r##"<film width="640" height="360" fps="10"><scene duration="1s" style="padding:0px"><world aa="{aa}" light="day" haze="30" background="sky #7fb2d8 #e8eef2" camera="0 3 9" look="0 0.8 0" style="position:absolute; inset:0px"><mesh shape="plane" size="60 1 60" color="#4a5a48"/><repeat n="24" as="i"><mesh shape="leaves" size="1.1 1 1.1" pos="{{(i%8)*1.2-4.2}} 0 {{floor(i/8)*1.6-3}}" n="300" wide="0.05" tones="#2d5a26 #7bb556 #d9e07a"/></repeat><mesh shape="panes" size="3 2" cols="3" rows="2" pos="0 1.6 1.5" color="#fff0cf" glow opacity="0.3"/><mesh shape="sphere" size="0.5" pos="-2 2.2 1" color="#ff9a50" glow/><flame pos="2 0.8 2" size="0.8"/></world></scene></film>"##)).unwrap();
        let picture = |way: &str| {
            let png = d.join(format!("{aa}-{way}.png"));
            let (code, text, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()]);
            assert_eq!((code, said.as_str()), (0, ""), "{text}");
            image::open(&png).unwrap().to_rgb8().into_raw()
        };
        let processor = picture("processor");
        for way in ["chip", "shared"] {
            let far: Vec<u8> = picture(way).iter().zip(&processor).map(|(a, b)| a.abs_diff(*b)).collect();
            let mean = far.iter().map(|v| *v as f64).sum::<f64>() / far.len() as f64;
            let many = far.iter().filter(|v| **v > 8).count();
            assert!(mean < 0.3 && many < far.len() / 1000, "aa {aa}, {way}: mean {mean}, {many} of {} values differ by more than 8", far.len());
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn another_build_of_the_same_version_keeps_nothing_of_the_old_one() {
    let d = temp("build");
    let (f, out) = (d.join("f.html"), d.join("o.mp4"));
    std::fs::write(&f, FILM.replace("</scene></film>", "<sound name=\"ding\" start=\"0.5s\"/></scene></film>")).unwrap();
    let programs = ["one", "two"].map(|n| d.join(format!("{n}{}", std::env::consts::EXE_SUFFIX)));
    for (i, p) in programs.iter().enumerate() {
        std::fs::copy(env!("CARGO_BIN_EXE_postyframes"), p).unwrap();
        let day = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + 86_400 * i as u64);
        std::fs::File::options().append(true).open(p).unwrap().set_modified(day).unwrap();
    }
    let make = |p: &PathBuf| {
        let run = Command::new(p).args(["render", f.to_str().unwrap(), "-o", out.to_str().unwrap(), "--draft"]).output().unwrap();
        let sounds = std::fs::read_dir(d.join(".postyframes")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("sound-")).count();
        (String::from_utf8(run.stdout).unwrap() + &String::from_utf8(run.stderr).unwrap(), sounds)
    };
    let mut told = vec![];
    for (p, want, sounds) in [(0, "Made 4 of 4", 1), (0, "Made 0 of 4", 1), (1, "Made 4 of 4", 2), (1, "Made 0 of 4", 2), (0, "Made 0 of 4", 2)] {
        let (text, n) = make(&programs[p]);
        assert!(text.contains(want) && n == sounds, "{p}, {want}, {n} sounds: {text}");
        told.push(std::fs::read(&out).unwrap());
    }
    assert!(told.iter().all(|t| *t == told[0]));
    let _ = std::fs::remove_dir_all(d);
}

const ROAD: &str = r##"<film width="640" height="360" fps="30"><style>film { background: #dfe7ee; color: #111 }</style><scene id="road" duration="6s"><world light="day" camera="0 6 12" look="0 0 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="40 1 40" color="#8a9a6a"/><mesh id="line" shape="pipe" tube="0.02" path="-4 0 2, 0 0 2, 3 0 0, 3 0 -4"/><group pos="1 0 1" turn="0 90 0" scale="2"><mesh id="post" shape="box" size="0.2" pos="1 0 0.5"/></group>THINGS</world></scene></film>"##;

#[test]
fn a_thing_in_a_world_travels_along_a_path() {
    let d = temp("travels");
    let f = d.join("f.html");
    let told = |things: &str| {
        std::fs::write(&f, ROAD.replace("THINGS", things)).unwrap();
        run(&["motion", f.to_str().unwrap()]).1
    };
    let all = told(r##"<thing name="van" id="van" path="-4 0 0, 0 0 0, 2 0 -2, 2 0 -5" time="5s" turn/><group id="cart" path="#line" at="1s" time="4s" turn><mesh shape="box" size="0.4"/></group><mesh id="ball" shape="sphere" size="0.3" path="0 0.2 3, 2 0.2 3 2s, 2 0.2 3 3s, 5 0.2 3" time="5s"/><text id="word" size="0.4" path="here, #post" time="3s" pos="0 0 -3">go</text>"##);
    let line = |id: &str| all.lines().find(|l| l.trim_start().starts_with(&format!("{id}  travels"))).unwrap_or_else(|| panic!("{id}: {all}")).to_string();
    let number = |l: &str, after: &str| l.split(after).nth(1).unwrap().split_whitespace().next().unwrap().trim_end_matches(',').parse::<f64>().unwrap();
    assert!((number(&line("#van"), "travels ") - 10.0).abs() < 0.1 && line("#van").contains("tightest corner radius"), "{all}");
    assert!((number(&line("#cart"), "travels ") - 11.8).abs() < 0.5, "{all}");
    assert!(line("#ball").contains("waits from 2 to 3 s") && !line("#ball").contains("corner"), "{all}");
    assert!((number(&line("#word"), "travels ") - 2.83).abs() < 0.05, "{all}");
    for off in ["", " solid=\"off\""] {
        let own = format!(r##"<thing name="van" id="van" path="-4 0 0, 4 0 0" time="5s" turn{off} sound="heavy tyres rolling on asphalt"/><mesh id="sled" shape="box" size="0.6" path="-4 0.3 3, 4 0.3 3" time="5s"{off} sound="wood slides on stone"/>"##);
        std::fs::write(&f, ROAD.replace("THINGS", &own)).unwrap();
        let heard = run(&["hear", f.to_str().unwrap()]).1;
        assert!(heard.contains("rubber roll on") && heard.contains("wood slide on"), "{off} {heard}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_travelling_thing_of_the_library_looks_where_it_goes_and_its_wheels_roll() {
    let d = temp("faces");
    let f = d.join("f.html");
    let picture = |thing: &str| {
        std::fs::write(&f, ROAD.replace("THINGS", thing)).unwrap();
        let out = d.join("s.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "3s", "-o", out.to_str().unwrap()]);
        assert!(code == 0, "{text}");
        image::open(out).unwrap().to_rgb8().into_raw()
    };
    let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    for (name, turn) in [("van", "0"), ("dog", "90"), ("robot-vacuum", "90")] {
        let goes = picture(&format!(r##"<thing name="{name}" path="-3 0 0, 3 0 0" time="6s" WHEEL turn/>"##).replace("WHEEL", if name == "van" { r##"wheel="0""## } else { "" }));
        let stands = picture(&format!(r##"<thing name="{name}" pos="0 0 0" turn="0 {turn} 0"/>"##));
        assert!(apart(&goes, &stands) < 60, "{name} {}", apart(&goes, &stands));
    }
    let rolls = picture(r##"<thing name="van" path="-3 0 0, 3 0 0" time="6s" turn/>"##);
    let own = picture(r##"<thing name="van" path="-3 0 0, 3 0 0" time="6s" wheel="{travelled*136.4185}" turn/>"##);
    let stiff = picture(r##"<thing name="van" path="-3 0 0, 3 0 0" time="6s" wheel="0" turn/>"##);
    assert!(rolls == own && apart(&rolls, &stiff) > 100, "{}", apart(&rolls, &stiff));
    let (_, text) = run(&["things", "3d", "dog"]);
    assert!(text.contains("Front +z") && run(&["things", "3d", "van"]).1.contains("Front +x"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_bad_path_in_a_world_names_the_point_and_the_reason() {
    let d = temp("badpath");
    let f = d.join("f.html");
    for (thing, want) in [
        (r##"<thing name="van" id="van" path="0 0 0, 3 0, 5 0 0" turn/>"##, "#van path: point 2 of 3, \"3 0\", has 2 numbers, not three"),
        (r##"<mesh id="a" shape="box" path="0 0 0, 3 0 0 2s, 5 0 0 1s, 6 0 0"/>"##, "point 3 is reached at 1s, but point 2 before it at 2s"),
        (r##"<mesh id="a" shape="box" path="0 0 0, #pst"/>"##, "The nearest name is #post"),
        (r##"<mesh id="a" shape="box" pos="1 0 0" path="0 0 0, 1 0 0"/>"##, "has pos and path"),
        (r##"<mesh id="a" shape="box" path="0 0 0, 1 0 0" falls="1s"/>"##, "only one can move it"),
        (r##"<mesh id="a" shape="box" turn="0 {travelled} 0"/>"##, "travelled is how far a thing with a path has gone"),
        (r##"<mesh id="a" shape="box" time="3s"/>"##, "time does nothing without path"),
        (r##"<mesh id="a" shape="pipe" path="0 0 0, 1 0 0" time="3s"/>"##, "the path of a pipe is its shape"),
    ] {
        std::fs::write(&f, ROAD.replace("THINGS", thing)).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        assert!(text.contains(want), "{thing}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_sound_from_movement_eases_out_with_the_film_and_a_placed_one_stays() {
    let d = temp("ease");
    let f = d.join("f.html");
    let film = |inside: &str, more: &str| format!(r##"<film width="160" height="90" fps="10"><scene id="a" duration="2s"><world light="soft" style="position:absolute; inset:0px"><mesh shape="plane" size="60 1 60" surface="wood"/><mesh id="it" shape="sphere" size="0.6" pos="-3 0.9 0" color="#e4572e" falls="0s" push="4 0 0" {inside}/></world>{more}</scene></film>"##);
    let end = |text: String| -> Vec<f64> {
        std::fs::write(&f, text).unwrap();
        let out = d.join("f.mp4");
        let (code, said) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let o = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&out).args(["-ac", "1", "-ar", "48000", "-t", "2", "-f", "s16le", "-"]).output().unwrap().stdout;
        let x: Vec<f64> = o.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64).collect();
        [(1.5, 1.7), (1.87, 1.94)].map(|(a, b)| { let p = &x[(a * 48000.0) as usize..(b * 48000.0) as usize]; 10.0 * (p.iter().map(|v| v * v).sum::<f64>() / p.len() as f64).max(1.0).log10() }).to_vec()
    };
    let own = end(film("sound=\"stone ball\"", ""));
    assert!(own[0] > 30.0 && own[1] < own[0] - 4.0, "{own:?}");
    let placed = end(film("", "<sound start=\"0.2s\" make=\"stone ball rolling on wood 3 m/s, 9 s\"/>"));
    assert!(placed[0] > 30.0 && placed[1] > placed[0] - 4.0, "{placed:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_shot_at_a_thing_that_falls_away_is_named_with_the_way_out() {
    let d = temp("stray");
    let said = |name: &str, shot: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="640" height="360" fps="10"><scene id="s" duration="4s" style="padding:0px"><world style="position:absolute; inset:0px"><mesh shape="box" size="8 0.1 8" pos="0 -0.05 0" color="#889988"/><mesh id="crate" shape="box" size="0.5 0.5 0.5" pos="0 3 0" color="#c08040" falls="1s"/><shot on="crate" {shot} fill="0.4"/></world></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let still = said("still", "");
    let line = still.lines().find(|l| l.contains("cut-3d")).unwrap_or_else(|| panic!("{still}"));
    assert!(line.contains("#crate leaves the picture") && line.contains("before it fell") && line.contains("move=\"follow\""), "{line}");
    let follow = said("follow", "move=\"follow\"");
    assert!(!follow.contains("before it fell"), "{follow}");
}

#[test]
fn a_thing_of_the_library_is_as_loud_as_its_volume_says() {
    let d = temp("thing-volume");
    let loud = |name: &str, body: &str| {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="320" height="180" fps="10"><scene duration="3s" style="padding:0px">{body}<sound make="soft breeze"/></scene></film>"##)).unwrap();
        run(&["hear", f.to_str().unwrap()]).1.lines().find(|l| l.contains("wood")).unwrap_or_else(|| panic!("{name}")).split("peak ").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap()
    };
    let world = |thing: &str| format!(r##"<world style="position:absolute; inset:0px"><mesh shape="box" size="9 0.1 9" pos="0 -0.05 0"/>{thing}</world>"##);
    for (name, body) in [
        ("falls", world(r##"<thing name="cardboard-box" id="p" pos="0 1 0" falls="0.5s" sound="wood knock" volume="V"/>"##)),
        ("rides", world(r##"<thing name="cardboard-box" id="p" path="-2 0 0, 2 0 0" time="2s" sound="heavy wood sliding" volume="V"/>"##)),
    ] {
        let (low, high) = (loud(name, &body.replace("V\"", "0.05\"")), loud(name, &body.replace("V\"", "0.5\"")));
        assert!(high - low > 10.0, "{name}: {low} dB at 0.05, {high} dB at 0.5");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_old_film_with_an_attribute_that_does_nothing_still_renders() {
    let d = temp("old-attributes");
    let glb = d.join("assets");
    std::fs::create_dir_all(&glb).unwrap();
    std::fs::write(glb.join("forklift-blue-a01.glb"), boxed()).unwrap();
    for (name, body, said) in [
        ("object", r##"<world style="position:absolute; inset:0px"><thing name="forklift-blue-a01" id="lift" colors="#cc2200 #ffffff"/></world>"##, "color=\"#cc2200\" gives the whole object one colour"),
        ("flat", r##"<svg viewBox="0 0 160 90" style="position:absolute; inset:0px"><thing name="cup" x="80" y="45" size="60" href="#a"/></svg>"##, "href= on <thing> does nothing"),
        ("falls", r##"<world style="position:absolute; inset:0px"><thing name="cardboard-box" id="p" falls sound="wood knock" volume="5"/></world>"##, "so 0.5 is used"),
        ("sounds", r##"<world style="position:absolute; inset:0px"><thing name="cardboard-box" id="p" sound="wood knock" volume="50%"/></world>"##, "so 0.5 is used"),
        ("drops", r##"<svg viewBox="0 0 160 90" style="position:absolute; inset:0px"><thing name="cup" x="80" y="45" size="60" falls sound="wood knock" volume="5"/></svg>"##, "so 0.5 is used"),
    ] {
        let f = d.join(format!("{name}.html"));
        std::fs::write(&f, format!(r##"<film width="160" height="90" fps="10"><scene duration="1s" style="padding:0px">{body}</scene></film>"##)).unwrap();
        let (_, checked) = run(&["check", f.to_str().unwrap()]);
        let line = checked.lines().find(|l| l.contains(said)).unwrap_or_else(|| panic!("{name}: {checked}"));
        assert!(line.starts_with("warning "), "{line}");
        let out = d.join(format!("{name}.mp4"));
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert!(code == 0 && out.is_file(), "{name}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

fn on_a_road(name: &str, inner: &str) -> String {
    let d = temp(name);
    let f = d.join("film.html");
    std::fs::write(&f, format!(r##"<film width="640" height="360" fps="10"><scene id="s" duration="5s" style="padding:0px"><world style="position:absolute; inset:0px"><mesh shape="plane" size="40 1 40" color="#88918a"/>{inner}</world></scene></film>"##)).unwrap();
    let said = run(&["check", f.to_str().unwrap()]).1;
    std::fs::remove_dir_all(d).unwrap();
    said
}

#[test]
fn check_names_the_wall_a_path_goes_through_and_the_point_to_move() {
    let film = |path: &str, wall: &str| on_a_road("wall", &format!(r##"<mesh id="cart" shape="box" size="1 0.6 0.6" color="#d06030" path="{path}" time="4s" turn/><mesh id="wall" shape="box" size="0.4 2 1.6" pos="0 1 0" {wall}/><shot on="wall" fill="0.3"/>"##));
    let through = film("-5 0.3 0, 0 0.3 0.2, 5 0.3 0", "");
    let line = through.lines().find(|l| l.contains("#cart goes through #wall")).unwrap_or_else(|| panic!("{through}")).to_string();
    assert!(line.starts_with("warning path") && line.contains("Move point 2 of its path from 0 0.3 0.2 to "), "{line}");
    let new = line.split(" to ").last().unwrap().split(". If").next().unwrap().to_string();
    let again = film(&format!("-5 0.3 0, {new}, 5 0.3 0"), "");
    assert!(!again.contains("goes through"), "{new}: {again}");
    let between = film("-5 0.3 0, 5 0.3 0", "");
    let line = between.lines().find(|l| l.contains("goes through")).unwrap_or_else(|| panic!("{between}")).to_string();
    let new = line.split("after point 1: ").nth(1).unwrap_or_else(|| panic!("{line}")).split(". If").next().unwrap().to_string();
    assert!(!film(&format!("-5 0.3 0, {new}, 5 0.3 0"), "").contains("goes through"), "{new}");
    assert!(!film("-5 0.3 0, 5 0.3 0", "solid=\"off\"").contains("goes through"));
    assert!(!film("-5 0.3 3, 5 0.3 3", "").contains("goes through"));
}

#[test]
fn check_names_a_curve_that_is_too_sharp_and_its_cure_works() {
    let film = |time: &str, up: &str| on_a_road("curve", &format!(r##"<mesh id="cart" shape="box" size="1 0.6 0.6" color="#d06030" path="-5 {up} 0, 0 {up} 0, 0 {up} 5" time="{time}" turn/><shot on="cart" move="follow"/>"##));
    let fast = film("1.2s", "0.3");
    let line = fast.lines().find(|l| l.contains("turns too sharply")).unwrap_or_else(|| panic!("{fast}")).to_string();
    let time = line.split("give it time=\"").nth(1).unwrap_or_else(|| panic!("{line}")).split('"').next().unwrap().to_string();
    let slow = film(&time, "0.3");
    assert!(!slow.contains("turns too sharply"), "{time}: {slow}");
    assert!(!film("1.2s", "3").contains("turns too sharply"), "what flies has no hold to lose");
}

#[test]
fn a_camera_can_fly_along_a_path() {
    let said = on_a_road("camera", r##"<mesh id="a" shape="box" size="1 1 1" pos="0 0.5 0" color="#d06030"/><shot path="-6 2 6, 0 2 7, 6 2 6" on="a"/>"##);
    assert!(!said.lines().any(|l| l.starts_with("error") || l.contains("no-effect")), "{said}");
    let d = temp("flight");
    let f = d.join("f.html");
    std::fs::write(&f, ROAD.replace("THINGS", r##"<thing name="car" id="car" pos="0 0 0"/><mesh id="cart" shape="box" size="0.4" path="-5 0.2 0, 5 0.2 0" time="4s"/><shot path="-6 2 6, 6 2 6" on="car"/>"##)).unwrap();
    let told = run(&["motion", f.to_str().unwrap()]).1;
    assert_eq!(told.lines().filter(|l| l.contains("the camera  travels")).count(), 1, "{told}");
    assert!(!told.contains("<shot>  travels"), "{told}");
    let hits = run(&["check", f.to_str().unwrap()]).1;
    assert_eq!(hits.lines().filter(|l| l.contains("#cart goes through #car ")).count(), 1, "{hits}");
    assert!(!hits.contains("goes through #car-"), "{hits}");
    std::fs::remove_dir_all(d).unwrap();
    let both = on_a_road("both", r##"<mesh id="a" shape="box"/><shot path="-6 2 6, 6 2 6" move="orbit" on="a"/>"##);
    assert!(both.contains("only one can lead the camera"), "{both}");
    let idle = on_a_road("idle", r##"<mesh id="a" shape="box"/><shot path="-6 2 6, 6 2 6" height="20" on="a"/>"##);
    assert!(idle.contains("height does nothing on a <shot> with path"), "{idle}");
}

#[test]
fn check_names_what_the_camera_goes_through_and_leaves_what_is_meant() {
    let film = |world: &str, inner: &str| {
        let d = temp("pierced");
        let f = d.join("film.html");
        std::fs::write(&f, format!(r##"<film width="320" height="180" fps="30"><scene id="s" duration="4s" style="padding:0px"><world {world} style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#88918a"/><mesh id="a" shape="box" size="1 1 1" pos="0 0.5 0" color="#d06030"/>{inner}</world></scene></film>"##)).unwrap();
        let said = run(&["check", f.to_str().unwrap()]).1;
        std::fs::remove_dir_all(d).unwrap();
        assert!(!said.lines().any(|l| l.starts_with("error   world")), "{said}");
        said
    };
    let wall = |more: &str| format!(r##"<mesh id="wall" shape="box" size="6 3 0.3" pos="0 1.5 3" color="#aa7755" {more}/>"##);
    let on = r##"camera="0 1.5 {8-2*t}" look="0 0.5 0""##;
    let through = "the camera goes through #wall between 2.43 and 2.6 s";
    assert!(film(on, &wall("")).contains(through));
    assert!(film("", &(wall("") + r##"<shot path="0 1.5 8, 0 1.5 2" on="a"/>"##)).contains("the camera goes through #wall"));
    assert!(film("", r##"<mesh id="pillar" shape="cylinder" size="0.8 4 0.8" pos="2.2 2 2.2"/><shot on="a" move="orbit" by="90" angle="0"/>"##).contains("the camera goes through #pillar"));
    assert!(film(r##"camera="0 0.5 6" look="0 0.5 0""##, r##"<thing name="car" id="car" pos="0 0 {-6+4*t}" turn="0 -90 0"/>"##).contains("the camera goes through #car "));
    let room = r##"<mesh shape="box" size="8 3 0.2" pos="0 1.5 -4"/><mesh shape="box" size="8 3 0.2" pos="0 1.5 4"/><mesh shape="box" size="0.2 3 8" pos="-4 1.5 0"/><mesh shape="box" size="0.2 3 8" pos="4 1.5 0"/>"##;
    for (what, world, inner) in [
        ("a room", r##"camera="{-3+1.5*t} 1.6 3" look="0 1 -3""##, room.to_string()),
        ("glass", on, wall("glass")),
        ("a wall drawn from one side", on, r##"<mesh shape="plane" size="6 1 3" pos="0 1.5 3" turn="90 0 0" oneside/>"##.to_string()),
        ("a faded wall", on, wall("opacity=\"0.3\"")),
        ("a jump", r##"camera="0 1.5 {t < 2 ? 8 : 2}" look="0 0.5 0""##, wall("")),
        ("a cut", "", wall("") + r##"<shot on="a" angle="180"/><shot at="2s" time="0" on="a" angle="0"/>"##),
        ("a close product", "", r##"<thing name="bottle" id="b" pos="0 0 3"/><shot on="b" fill="2.4" move="approach"/>"##.to_string()),
    ] {
        let said = film(world, &inner);
        assert!(!said.contains("the camera goes through"), "{what}: {said}");
    }
}

#[test]
fn start_reads_tiles_posters_and_a_logo_it_can_draw() {
    let d = temp("tiles");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    for (n, c) in [("one", [200u8, 40, 40]), ("two", [40, 40, 200])] {
        image::RgbImage::from_fn(900, 600, |x, y| image::Rgb([c[0], c[1].wrapping_add((x / 6) as u8), c[2].wrapping_add((y / 5) as u8)])).save(d.join(format!("{n}.png"))).unwrap();
    }
    image::RgbImage::from_pixel(180, 180, image::Rgb([20, 120, 90])).save(d.join("touch.png")).unwrap();
    std::fs::write(&f, "<!DOCTYPE html><html><head><title>Fold | Films</title><link rel=\"apple-touch-icon\" href=\"touch.png\"></head><body><header><a href=\"/\"><svg viewBox=\"0 0 40 40\"><defs><linearGradient id=\"g\"><stop offset=\"0\" stop-color=\"#fff\"/><stop offset=\"1\" stop-color=\"#000\"/></linearGradient><mask id=\"m\"><rect width=\"40\" height=\"40\" fill=\"url(#g)\"/></mask></defs><rect width=\"40\" height=\"40\" fill=\"#146e5a\" mask=\"url(#m)\"/></svg></a></header><main><h1>Make a film from what you have</h1><video src=\"a.mp4\" poster=\"one.png\"></video><ul><li><a href=\"/a\"><strong>Logo sting</strong> <span>Your flat logo becomes solid metal.</span></a></li><li><a href=\"/b\"><img src=\"two.png\"><strong>From three pictures</strong> <span>Three pictures of your shop start moving.</span></a></li></ul></main></body></html>").unwrap();
    let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 0 && text.contains("\"Your flat logo becomes solid metal.\", \"Three pictures of your shop start moving.\" with two.png") && text.contains("logo touch.png") && text.contains("2 pictures used"), "{text}");
    let (code, said) = run(&["check", out.to_str().unwrap()]);
    assert!(code == 0, "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_takes_no_file_fact_no_repeat_and_no_half_sentence_as_a_reason() {
    let d = temp("facts");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    std::fs::write(&f, "<!DOCTYPE html><html><head><title>Fold | Films</title></head><body><main><h1>A scheduler for social media posts</h1><p>Fold is a social media tool with an engine.</p><h2>1080 x 1920, 10.8 seconds, with sound</h2><h2>The parcel holds everything, 465 KB</h2><h2>D3 draws the chart</h2><h2>You bring three good screenshots here</h2><h2>Social media posts by a scheduler</h2><h2>Your week is planned before breakfast</h2><h2>Nothing goes out without your yes</h2><ul><li>Most often: the name, the line and the screens.</li></ul><h2>Source and credits</h2><h3>The people in your films</h3><ul><li>Rosa, Tim and all your people are invented</li></ul><a class=\"btn\" href=\"#\">Read film.html, 98 lines</a><a class=\"btn\" href=\"#\">Read all about how it works</a><a class=\"btn\" href=\"#\">Start free</a></main></body></html>").unwrap();
    let (code, text) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap(), "--no-music"]);
    assert!(code == 0 && text.contains("reasons: \"Your week is planned before breakfast\", \"Nothing goes out without your yes\"\n") && text.contains("no music, as asked"), "{text}");
    assert!(std::fs::read_to_string(&out).unwrap().contains("button: \"Start free\""));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_sign_no_font_has_is_named_and_the_film_is_still_made() {
    let d = temp("nosign");
    let (f, out) = (d.join("f.html"), d.join("f.mp4"));
    let film = |words: &str, more: &str| format!("<film width=\"320\" height=\"320\" fps=\"10\"><style>film {{ background: #fff; color: #111; font-family: Inter }} h1 {{ font-size: 40px }}</style><scene id=\"a\" duration=\"1s\"><h1 id=\"call\">{words}</h1>{more}</scene></film>");
    std::fs::write(&f, film("Submit&#x10FFFD;", "<svg viewBox=\"0 0 100 40\" style=\"width: 100px\"><text x=\"5\" y=\"30\" font-size=\"20\">Go &#x10FFFC;</text></svg>")).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code != 0 && text.matches("no-sign").count() == 2, "{text}");
    assert!(text.contains("(U+10FFFD) in #call") && text.contains("(U+10FFFC) in the words \"Go") && text.contains("<icon name="), "{text}");
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(text.contains("ffmpeg was not found") || code == 0 && out.exists() && text.contains("error no-sign [a]") && text.contains("U+10FFFD"), "{text}");
    std::fs::write(&f, film("Don\u{2019}t stop \u{2013} caf\u{e9}\u{200d}\u{fe0f}\u{ad} \u{2192} 5 \u{20ac} \u{2026}", "")).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(!text.contains("no-sign"), "{text}");
    std::fs::write(&f, film("Yes \u{2605} \u{2192}", "").replace("font-family: Inter", "font-family: Instrument Serif")).unwrap();
    let text = run(&["check", f.to_str().unwrap()]).1;
    assert!(text.contains("frames checked") && !text.contains("no-sign"), "{text}");
    let look = |sign: &str, name: &str| {
        let to = d.join(name);
        std::fs::write(&f, film(sign, "")).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "-o", to.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (text.contains("no-sign"), image::open(&to).unwrap().to_rgb8())
    };
    let (named, empty) = look("\u{10FFFD}", "box.png");
    assert!(named);
    for sign in ["\u{2714}", "\u{2715}", "\u{276f}", "\u{279c}", "\u{275d}", "\u{2744}", "\u{2726}"] {
        let (named, drawn) = look(sign, "sign.png");
        assert!(named || drawn != empty, "{sign} is a box and check does not say so");
    }
    let page = d.join("page.html");
    std::fs::write(&page, "<!DOCTYPE html><html><head><title>Fold | Films</title></head><body><main><h1>A scheduler for social media posts&#x10FFFD;</h1><p>Fold plans your posts and asks before it sends them out.</p><h2>Your week is planned before breakfast &#x10FFFD;</h2><h2>Nothing goes out without your yes</h2><a class=\"btn\" href=\"/go\">Start free &#x10FFFD;</a></main></body></html>").unwrap();
    let (code, text) = run(&["start", page.to_str().unwrap(), "-o", d.join("film.html").to_str().unwrap(), "--no-music"]);
    assert_eq!(code, 0, "{text}");
    let made = std::fs::read_to_string(d.join("film.html")).unwrap();
    assert!(!made.contains('\u{10FFFD}') && made.contains("Your week is planned before breakfast\""), "{made}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_slow_picture_in_the_middle_neither_moves_nor_loses_a_frame() {
    let d = temp("slow-middle");
    let balls: String = (0..60).map(|i| format!("<mesh shape=\"sphere\" size=\"0.9\" pos=\"{:.1} {:.1} {:.1}\" color=\"#cfe8ff\" opacity=\"0.3\" shine=\"0.9\"/>", (i % 5) as f64 * 0.8 - 1.6, (i / 5 % 3) as f64 * 0.8 + 0.5, (i / 15) as f64 * -0.8)).collect();
    let words = |time: f64, word: &str| format!("<scene duration=\"{time}s\" camera=\"1.4\" style=\"padding: 40px\"><p style=\"font-size: 60px\">{word}</p></scene>");
    let film = format!("<film width=\"640\" height=\"360\" fps=\"30\">{}<scene duration=\"0.1s\" style=\"padding: 0px\"><world light=\"day\" aa=\"4\" camera=\"0 1.6 6\" look=\"0 1.2 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"30 1 30\" color=\"#b98a5a\"/>{balls}</world></scene>{}</film>", words(1.5, "Before"), words(1.4, "After"));
    let make = |name: &str, cores: &str, lanes: &str| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("f.html"), &film).unwrap();
        let o = home.join("o.mp4");
        let (code, text) = with(&["render", home.join("f.html").to_str().unwrap(), "-o", o.to_str().unwrap()], &[("PF_CORES", cores), ("PF_LANES", lanes), ("PF_DRAW", "processor")]);
        assert!(code == 0 && text.contains("Made 3 of 3 pieces, drew 90 of 90 frames"), "{text}");
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i", o.to_str().unwrap(), "-map", "0:v", "-f", "framemd5", "-"]).output().unwrap().stdout;
        String::from_utf8(raw).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect::<Vec<_>>()
    };
    let one = make("one", "1", "1");
    assert_eq!(one.len(), 90);
    for (name, cores, lanes) in [("row", "4", "1"), ("two", "4", "2"), ("few", "2", "3")] {
        assert!(make(name, cores, lanes) == one, "{name}: the frames are not the same as with one core");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_five_looks_in_the_guide_are_ready_to_copy() {
    let guide = std::fs::read_to_string("GUIDE.md").unwrap();
    let part = guide.split("- **Five looks for a product scene.**").nth(1).unwrap().split("\n- ").next().unwrap();
    let blocks: Vec<&str> = part.split("```html").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    assert_eq!(blocks.len(), 5);
    let d = temp("looks");
    for (k, b) in blocks.iter().enumerate() {
        let f = d.join(format!("{k}.html"));
        std::fs::write(&f, format!(r##"<film width="1280" height="720" fps="30"><scene duration="5s">{b}</scene></film>"##)).unwrap();
        let (_, text) = run(&["check", f.to_str().unwrap()]);
        assert!(!text.lines().any(|l| l.starts_with("error")), "look {k}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_window_shapes_only_the_light_of_the_sun() {
    let d = temp("window");
    let f = d.join("a.html");
    let put = |world: &str| std::fs::write(&f, format!(r##"<film width="400" height="400" fps="10"><scene duration="2s" style="padding:0px"><world light="day" sun="-1 1.4 0" camera="0 9 0.01" look="0 0 0" fov="50" {world} style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#c0c0c0"/><mesh id="ball" shape="sphere" size="0.4" pos="0 0.2 0" color="#c0c0c0"/></world></scene></film>"##)).unwrap();
    let draw = |world: &str| {
        put(world);
        let png = d.join("a.png");
        let (code, text) = with(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", png.to_str().unwrap()], &[("PF_DRAW", "processor")]);
        assert_eq!(code, 0, "{world}: {text}");
        image::open(&png).unwrap().to_luma8()
    };
    let at = |p: &image::GrayImage, x: u32, y: u32| p.get_pixel(p.width() * x / 100, p.height() * y / 100).0[0] as i32;
    let (open, door) = (draw(""), draw("window=\"door\" window-size=\"1.5 1.5\" window-on=\"#ball\""));
    assert!((at(&door, 50, 44) - at(&open, 50, 44)).abs() < 3, "beside the ball: {} {}", at(&door, 50, 44), at(&open, 50, 44));
    let shut = at(&door, 90, 90);
    assert!(shut > 30 && shut < at(&open, 90, 90) - 25, "away from the door only the sky lights the ground: {shut} {}", at(&open, 90, 90));
    for (x, y) in [(5, 5), (5, 95), (95, 5), (5, 50), (95, 50)] {
        assert!((at(&door, x, y) - shut).abs() < 14, "light leaks in at {x} {y}: {} {shut}", at(&door, x, y));
    }
    let steps = |soft: &str| {
        let p = draw(&format!("window=\"door\" window-size=\"1.5 1.5\" window-soft=\"{soft}\""));
        (0..p.height() * 45 / 100).map(|y| (p.get_pixel(p.width() * 53 / 100, y).0[0] as i32 - p.get_pixel(p.width() * 53 / 100, y + 1).0[0] as i32).abs()).max().unwrap()
    };
    let (sharp, soft) = (steps("0.3"), steps("12"));
    assert!(sharp > soft * 2, "sharp {sharp}, soft {soft}");
    for (world, says) in [("window=\"round\"", "window=\"round\""), ("window-soft=\"2\"", "needs window too"), ("window window-on=\"#cat\"", "window-on"), ("window window-size=\"3\"", "window-size"), ("window window-soft=\"99\"", "window-soft")] {
        put(world);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains(says), "{world}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_phone_and_a_laptop_show_your_own_screen() {
    let d = temp("screens");
    let f = d.join("a.html");
    let half = |w: u32, h: u32, top: [u8; 3], low: [u8; 3]| image::RgbImage::from_fn(w, h, |_, y| image::Rgb(if y < h / 2 { top } else { low }));
    half(400, 860, [255, 255, 255], [20, 90, 200]).save(d.join("tall.png")).unwrap();
    image::RgbImage::from_fn(1600, 400, |x, _| image::Rgb(if (700..900).contains(&x) { [230, 40, 40] } else { [0, 200, 0] })).save(d.join("wide.png")).unwrap();
    let put = |thing: &str, camera: &str, world: &str| std::fs::write(&f, format!(r##"<film width="400" height="400" fps="10"><scene duration="2s" style="padding:0px"><world light="night" camera="{camera}" fov="40" {world} style="position:absolute;inset:0px">{thing}</world></scene></film>"##)).unwrap();
    let draw = |way: &str| {
        let png = d.join("a.png");
        let (code, text) = with(&["still", f.to_str().unwrap(), "--at", "1", "--big", "-o", png.to_str().unwrap()], &[("PF_DRAW", way)]);
        assert_eq!(code, 0, "{way}: {text}");
        image::open(&png).unwrap().to_rgb8()
    };
    let near = |p: [u8; 3], q: [u8; 3], by: i32| p.iter().zip(q).all(|(a, b)| (*a as i32 - b as i32).abs() <= by);
    let phone = "0 0.65 2.6\" look=\"0 0.65 0";
    for (more, high, low) in [("screen=\"tall.png\"", [255, 255, 255], [20, 90, 200]), ("screen=\"wide.png\"", [230, 40, 40], [230, 40, 40])] {
        put(&format!("<thing name=\"phone\" id=\"p\" {more}/>"), phone, "");
        for way in ["plain", "processor", "chip"] {
            let p = draw(way);
            let at = |x: u32, y: u32| p.get_pixel(p.width() * x / 100, p.height() * y / 100).0;
            assert!(near(at(50, 40), high, 3) && near(at(50, 60), low, 3), "{more} {way}: {:?} {:?}", at(50, 40), at(50, 60));
        }
    }
    put("<thing name=\"phone\" id=\"p\"><skin><div style=\"position:absolute;inset:0px;background:#28a0f0\"></div></skin></thing>", phone, "");
    let p = draw("processor");
    assert!(near(p.get_pixel(p.width() / 2, p.height() / 2).0, [40, 160, 240], 3), "{:?}", p.get_pixel(p.width() / 2, p.height() / 2));
    put("<thing name=\"laptop\" id=\"p\" screen=\"wide.png\"/>", "0 0.7 3.4\" look=\"0 0.6 0", "");
    let p = draw("processor");
    let row: Vec<bool> = (0..p.width()).map(|x| near(p.get_pixel(x, p.height() * 45 / 100).0, [230, 40, 40], 12)).collect();
    assert!(row.iter().filter(|r| **r).count() > row.len() / 20, "the middle of the picture is on the laptop");
    let said = run(&["facts", f.to_str().unwrap()]).1;
    assert!(said.contains("On a screen") && said.contains("cut off"), "{said}");
    for (thing, says) in [
        ("<thing name=\"cup\" screen=\"tall.png\"/>", "phone"),
        ("<thing name=\"phone\" screen=\"no.png\"/>", "no.png"),
        ("<thing name=\"phone\" screen=\"tall.png\" screen-fit=\"fill\"/>", "contain"),
        ("<thing name=\"phone\" screen=\"tall.png\" screen-start=\"1s\"/>", "belongs to a video"),
        ("<thing name=\"phone\" screen-glare=\"0.3\"/>", "needs something to show"),
        ("<thing name=\"phone\" screen=\"tall.png\"><skin><p>Hi</p></skin></thing>", "one of them"),
        ("<thing name=\"phone\" screen=\"tall.png\" screen-volume=\"0.5\"/>", "belongs to a video"),
        ("<thing name=\"phone\" screen=\"tall.png\" glare=\"0.3\"/>", "write screen-glare=\"0.3\""),
        ("<thing name=\"phone\" screen=\"tall.png\" fit=\"contain\"/>", "write screen-fit=\"contain\""),
    ] {
        put(thing, phone, "");
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code != 0 && text.contains(says), "{thing}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_app_to_copy_taps_and_scrolls() {
    let d = temp("app");
    let f = d.join("a.html");
    let (code, told) = run(&["things", "3d", "phone"]);
    let film = &told[told.find("<film").unwrap()..told.rfind("</film>").unwrap() + 7];
    assert!(code == 0 && film.contains("tap #oslo"), "{told}");
    std::fs::write(&f, film).unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let look = |t: &str| {
        let png = d.join("a.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", t, "--big", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(&png).unwrap().to_rgb8()
    };
    let green = |p: &image::RgbImage| p.pixels().filter(|p| p.0[1] as i32 > p.0[0] as i32 + 50 && p.0[1] as i32 > p.0[2] as i32 + 15).count();
    let (before, after, gone) = (green(&look("0.5")), green(&look("3")), green(&look("5.5")));
    assert!(before == 0 && after > 2000 && gone * 2 < after, "booked by the tap, then scrolled away: {before} {after} {gone}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn everyday_css_is_read_as_a_browser_reads_it() {
    let d = temp("css-a");
    let (f, g) = (d.join("f.html"), d.join("g.html"));
    let film = |to: &std::path::Path, body: &str| std::fs::write(to, format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>.c {{ position: absolute; left: 100px; top: 100px; width: 200px; height: 120px; background: #2c6fbb }}</style><scene duration=\"1s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let shot = |from: &std::path::Path, at: &str| {
        let o = d.join("o.png");
        let (code, said) = run(&["still", from.to_str().unwrap(), "--at", at, "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    let same = |a: &str, b: &str| {
        film(&f, a);
        film(&g, b);
        assert!(shot(&f, "0.5") == shot(&g, "0.5"), "{a}\n{b}");
    };
    let one = |css: &str| format!("<div class=\"c\" style=\"{css}\"><p style=\"margin: 0px; height: 50%; background: #fc6\">Word</p></div>");
    same(&one("rotate: 30deg; translate: 10px 10%; scale: 1.2 50%"), &one("transform: translate(10px, 10%) rotate(30deg) scale(1.2, 0.5)"));
    same(&one("rotate: 30deg; transform: scale(0.5)"), &one("transform: rotate(30deg) scale(0.5)"));
    same(&one("padding-inline: 10px 40px; padding-block: 20px"), &one("padding: 20px 40px 20px 10px"));
    same(&one("--p: 30px; padding-inline-start: var(--p)"), &one("padding-left: 30px"));
    same(&one("line-height: 3; font: italic 700 40px/1.1 Inter"), &one("font-style: italic; font-weight: 700; font-size: 40px; line-height: 1.1"));
    same(&one("font: 40px Inter; font-weight: 700"), &one("font-size: 40px; line-height: 1.2; font-weight: 700"));
    same(&one("will-change: transform; pointer-events: none; cursor: pointer; scroll-snap-align: start"), &one(""));
    same(&one("visibility: hidden; opacity: 1; animation: rise 0.2s"), &one("opacity: 0"));
    let word = |g: &str, t: &str| format!("<svg viewBox=\"0 0 400 400\" style=\"position: absolute; left: 0px; top: 0px; width: 400px\"><g {g}><text x=\"200\" y=\"200\" font-size=\"60\" {t}>Word</text></g></svg>");
    same(&word("style=\"text-anchor: middle\"", ""), &word("", "text-anchor=\"middle\""));
    same(&word("style=\"text-anchor: middle\"", "text-anchor=\"end\""), &word("", "text-anchor=\"end\""));
    let turn = |css: &str, more: &str| format!("<style>@keyframes a {{ {css} }}</style>{}", one(&format!("animation: a 1s linear both; {more}")));
    same(&turn("from { rotate: 0deg } to { rotate: 90deg }", "transform: translateX(20px)"), &one("transform: rotate(45deg) translateX(20px)"));
    same(&turn("from { translate: 0px } to { translate: 100px 50% }", ""), &one("transform: translate(50px, 25%)"));
    let said = |body: &str| {
        film(&f, body);
        run(&["check", f.to_str().unwrap()])
    };
    let (code, text) = said(&one("transition: transform 0.3s"));
    assert!(code == 0 && text.contains("warning no-effect") && text.contains("animation: rise 0.6s soft"), "{text}");
    assert!(!said(&one("transition: none")).1.contains("transition"));
    for (css, way) in [("font: 700 Inter", "font: 700 24px/1.2 Inter"), ("rotate: x 30deg", "rotate: 45deg"), ("transform-box: stroke-box", "Use fill-box"), ("transform: skewX(90deg)", "89deg"), ("margin-inline: 1px 2px 3px", "one or two sizes")] {
        let (code, text) = said(&one(css));
        assert!(code == 1 && text.contains(way), "{css}: {text}");
    }
    assert!(said("<div class=\"c\" style=\"visibility: hidden\"><p style=\"visibility: visible\">Word</p></div>").1.contains("Take it out of the hidden element"));
    film(&f, "<style>@keyframes b { to { transform: translateX(100px) } }</style><div class=\"c\" style=\"animation: b 1s linear both\"></div>");
    assert!(shot(&f, "500ms") == shot(&f, "0.5") && shot(&f, "end") == shot(&f, "0.96666") && shot(&f, "end") != shot(&f, "0.5"));
    let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "middle"]);
    assert!(code != 0 && text.contains("--at end"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn backgrounds_shadows_corners_and_lines_are_painted_as_in_a_browser() {
    let d = temp("css-b");
    let (f, g) = (d.join("f.html"), d.join("g.html"));
    let film = |to: &std::path::Path, body: &str| std::fs::write(to, format!("<film width=\"400\" height=\"400\" fps=\"30\"><style>.c {{ position: absolute; left: 100px; top: 100px; width: 200px; height: 120px }}</style><scene duration=\"1s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let shot = |from: &std::path::Path, to: &str| {
        let o = d.join(to);
        let (code, said) = run(&["still", from.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    let one = |css: &str| format!("<div class=\"c\" style=\"{css}\"></div>");
    let word = |css: &str| format!("<div class=\"c\" style=\"font-size: 50px; {css}\">Harbor</div>");
    let same = |a: &str, b: &str| {
        film(&f, a);
        film(&g, b);
        assert!(shot(&f, "o.png") == shot(&g, "o.png"), "{a}\n{b}");
    };
    let split = "linear-gradient(90deg, #ee3333 0%, #3333ee 50%)";
    same(&one("background: linear-gradient(90deg, #ee3333 0, #3333ee 100px)"), &one(&format!("background: {split}")));
    same(&one("background: radial-gradient(circle closest-side, #ffffff, #112233)"), &one("background: radial-gradient(circle 60px, #ffffff, #112233)"));
    same(&one(&format!("background-size: 200px 120px; background-color: #112233; background-image: {split}")), &one(&format!("background: {split}, #112233")));
    same(&one(&format!("background: {split} 0 0 / 50% 100% no-repeat, #112233")), &format!("{}<div class=\"c\" style=\"width: 100px; background: {split}\"></div>", one("background: #112233")));
    same(&one("background: #cc8844; box-shadow: inset 0 0 0 10px #112233"), "<div class=\"c\" style=\"background: #112233\"><div style=\"position: absolute; inset: 10px; background: #cc8844\"></div></div>");
    same(&one("background: #cc8844; border-top-left-radius: 30px"), &one("background: #cc8844; border-radius: 30px 0px 0px 0px"));
    same(&one("background: color-mix(in srgb, #ff0000, #0000ff)"), &one("background: #ff0000 #0000ff 0.5"));
    same(&one("background: color-mix(in srgb, #ff0000 25%, transparent)"), &one("background: rgba(255, 0, 0, 0.25)"));
    same(&word("text-decoration: underline 0.06em; text-underline-offset: 0.1em"), &word("text-decoration: underline"));
    film(&g, &one("background: linear-gradient(135deg, #111111, #444444)"));
    shot(&g, "p.png");
    same(&one("background: url(p.png) center / cover"), "<img class=\"c\" src=\"p.png\" style=\"object-fit: cover\">");
    same(&one("background: url('p.png') 0 0 / 100% 100%"), "<img class=\"c\" src=\"p.png\" style=\"object-fit: fill\">");
    let said = |body: &str| {
        film(&f, body);
        run(&["check", f.to_str().unwrap()])
    };
    film(&g, "<div style=\"position: absolute; inset: 0px; background: #222222\"></div>");
    shot(&g, "dark.png");
    let text = said(&word("background: url(dark.png); color: #333333")).1;
    assert!(text.contains("hard to read"), "{text}");
    for (css, way) in [
        ("background: url(a.svg)", "<img src="),
        ("background: url(missing.png)", "missing.png"),
        ("background: url(p.png) space", "repeat-x"),
        ("background: url(p.png), #fff, #000", "Put the colour at the end"),
        ("background: linear-gradient(#000 1px, #fff 2px) 0 0 / 2px 2px", "4px or more"),
        ("background: radial-gradient(#000 1px, #fff 2px) 0 0 / 6px 6px", "16px 16px or more"),
        ("background-position: left right", "how far across"),
        ("background: linear-gradient(#000, 30%, #fff)", "places"),
        ("background: color-mix(in paint, #000, #fff)", "color-mix(in srgb, #ff6a3d 30%, white)"),
        ("text-decoration: underline wavy", "only a solid one"),
        ("border-radius: 50% /", "50% / 60%"),
        ("background: url(p.png); background-clip: text", "Use a gradient"),
        ("background: linear-gradient(#000, #fff) 0 0 / 40px 40px; background-clip: text", "covers the words"),
    ] {
        let (code, text) = said(&one(css));
        assert!(code == 1 && text.contains(way), "{css}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sums_order_grids_and_boxes_before_and_after_are_laid_out_as_in_a_browser() {
    let d = temp("css-c");
    let (f, g) = (d.join("f.html"), d.join("g.html"));
    let film = |to: &std::path::Path, body: &str| std::fs::write(to, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; display: block\">{body}</scene></film>")).unwrap();
    let shot = |from: &std::path::Path| {
        let o = d.join("o.png");
        let (code, said) = run(&["still", from.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    let same = |a: &str, b: &str| {
        film(&f, a);
        film(&g, b);
        assert!(shot(&f) == shot(&g), "{a}\n{b}");
    };
    let inner = |css: &str| format!("<div style=\"width: 300px; height: 200px; padding: 10px; background: #dddddd\"><div style=\"background: #cc3333; {css}\"><div style=\"width: 50%; height: 20px; background: #3333cc\"></div></div></div>");
    same(&inner("width: calc(100% - 40px); height: calc(50% + 10px)"), &inner("width: 240px; height: 100px"));
    same(&inner("width: min(100%, 150px); height: max(10%, 60px)"), &inner("width: 150px; height: 60px"));
    same(&inner("width: clamp(20px, 50% - 10px, 200px); height: calc((40px + 2 * 10px) / 2)"), &inner("width: 130px; height: 30px"));
    same(&inner("height: 80px; margin-left: calc(10% + 2px); padding: calc(5% - 4px)"), &inner("height: 80px; margin-left: 30px; padding: 10px"));
    same(&inner("height: 80px; opacity: calc(1 / 2); transform: translateX(calc(50% - 40px)) rotate(calc(90deg / 2))"), &inner("height: 80px; opacity: 0.5; transform: translateX(100px) rotate(45deg)"));
    same(&inner("height: 80px; font-size: 20px; width: calc(2em + 10vw)"), &inner("height: 80px; width: 80px"));
    let row = |a: &str, b: &str, c: &str| format!("<div style=\"display: flex; width: 300px; height: 60px\"><div style=\"width: 50px; background: {a}\"></div><div style=\"width: 50px; background: {b}\"></div><div style=\"width: 50px; background: {c}\"></div></div>");
    same(&row("#cc3333; order: 2", "#33cc33", "#3333cc; order: -1"), &row("#3333cc", "#33cc33", "#cc3333"));
    let grid = |css: &str, a: &str, b: &str| format!("<div style=\"display: grid; width: 300px; height: 200px; {css}\"><div style=\"background: #cc3333; {a}\"></div><div style=\"background: #3333cc; {b}\"></div></div>");
    let two = "grid-template-columns: 100px 200px; grid-template-rows: 50px 150px";
    same(&grid(&format!("{two}; grid-template-areas: 'a a' '. b'"), "grid-area: a", "grid-area: b"), &grid(two, "grid-row: 1; grid-column: 1 / 3", "grid-row: 2; grid-column: 2"));
    let named = format!("{two}; grid-template-areas: 'a b' 'c c'");
    same(&grid(&named, "grid-column: b-start", "grid-column: b-start / b-end; grid-row: c-start"), &grid(two, "grid-column: 2; grid-row: 1", "grid-column: 2; grid-row: 2"));
    same(&grid(two, "grid-area: 1 / 1 / 2 / 3", "grid-area: 2 / 2"), &grid(two, "grid-row: 1; grid-column: 1 / 3", "grid-row: 2; grid-column: 2"));
    same(&grid("grid-template-columns: minmax(100px, 1fr) 200px; grid-auto-rows: 40px", "", ""), &grid("grid-template-columns: 100px 200px; grid-template-rows: 40px", "", ""));
    same(&grid("grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); grid-auto-rows: 40px", "", ""), &grid("grid-template-columns: 150px 150px; grid-template-rows: 40px", "", ""));
    same(&grid(two, "width: 20px; height: 20px; place-self: end center", ""), &grid(two, "width: 20px; height: 20px; align-self: end; justify-self: center", ""));
    let words = "<div class=\"k\" style=\"position: relative; width: 300px\">Some <b>bold</b> words</div>";
    same(&format!("<style>.k::before {{ content: \"New \"; color: #cc3333 }}</style>{words}"), &words.replace("Some", "<span style=\"color: #cc3333\">New </span>Some"));
    same(&format!("<style>.k::after {{ content: \"\"; position: absolute; left: 0px; top: 60px; width: 80px; height: 6px; background: #cc3333 }}</style>{words}"), &format!("{words}<div style=\"position: absolute; left: 0px; top: 60px; width: 80px; height: 6px; background: #cc3333\"></div>"));
    same(&format!("<style>.k b:first-child {{ color: #cc3333 }} .k::before {{ content: \"\\2192  \" }}</style>{words}"), &words.replace("Some <b>", "\u{2192} Some <b style=\"color: #cc3333\">"));
    let said = |body: &str| {
        film(&f, body);
        run(&["check", f.to_str().unwrap()])
    };
    for (body, way) in [
        (inner("width: calc(100% -40px)"), "leave a space on both sides of the -"),
        (inner("width: calc(10px * 2px)"), "must be a plain number"),
        (inner("width: calc(2 * 3)"), "\"6\" has no unit. Write 6px"),
        (inner("width: calc(100% - attr(x))"), "attr() is not supported in it"),
        (inner("border-radius: min(50%, 20px)"), "Write one size here"),
        (inner("position: fixed"), "Use position: absolute"),
        (inner("zoom: 1.2"), "transform: scale(1.2)"),
        (inner("order: first"), "order: 2"),
        ("<div style=\"display: flex\"><div><div style=\"width: calc(50% + 10px); height: 20px\">Words</div></div></div>".into(), "Give the parent a fixed width"),
        ("<div style=\"display: flex\"><div style=\"background: #cccccc\"><div style=\"padding: 0px calc(10% + 10px); background: #cc3333\"><div style=\"width: 60px; height: 30px\"></div></div></div></div>".into(), "Give the parent a fixed width"),
        ("<div style=\"width: 200px; background: #cccccc\"><div style=\"height: 40px\"></div><div style=\"height: calc(50% + 10px); background: #cc3333\"></div></div>".into(), "Give the parent a fixed width or height"),
        (grid(two, "width: calc(100% - 10px)", ""), "Put a <div> into the cell"),
        (grid("grid-template-areas: 'a b' 'b a'", "", ""), "is not one rectangle"),
        (grid(&format!("{two}; grid-template-areas: 'a a' '. b'"), "grid-area: nope", ""), "\"nope\" is not in grid-template-areas"),
        (grid(&format!("{two}; grid-template-areas: 'a a' '. b'"), "grid-column: a-stat", ""), "\"a-stat\" is not in grid-template-areas"),
        (format!("<style>.k::before {{ content: counter(n) }}</style>{words}"), "Write the text itself"),
        (format!("<style>.k::before {{ content: attr(title) }}</style>{words}"), "Write the text itself"),
        (format!("<style>.k::after {{ content: \"\"; position: absolute }}</style>{}", words.replace("class", "split=\"words\" class")), "Put the split on"),
    ] {
        let (code, text) = said(&body);
        assert!(code == 1 && text.contains(way), "{body}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_colour_keeps_the_gradient_and_an_uneven_half_radius_is_named_once() {
    let d = temp("css-old");
    let f = d.join("f.html");
    let film = |body: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; display: block\">{body}</scene></film>")).unwrap();
    let shot = |css: &str| {
        film(&format!("<div style=\"width: 300px; height: 200px; {css}\"></div>"));
        let o = d.join("o.png");
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    let half = "linear-gradient(90deg, #cc3333, #cc333300)";
    let both = shot(&format!("background: {half}, #3333cc"));
    assert!(both == shot(&format!("background-image: {half}; background-color: #3333cc")), "the colour lies under the gradient");
    assert!(both == shot(&format!("background-color: #3333cc; background-image: {half}")), "in either order");
    assert!(both == shot(&format!("background: {half}; background-color: #3333cc")), "after the short form");
    assert!(shot("background: #3333cc") == shot(&format!("background-image: {half}; background: #3333cc")), "the short form starts anew");
    assert!(shot("background: #3333cc") == shot("background-color: #3333cc; background-image: none"), "none takes only the picture");
    let said = |css: [&str; 2]| {
        film(&css.map(|c| format!("<div style=\"height: 100px; margin: 10px; background: #3333cc; {c}\"></div>")).concat());
        run(&["check", f.to_str().unwrap()]).1
    };
    let text = said(["width: 300px; border-radius: 50%", "width: 200px; border-radius: 50%"]);
    assert!(text.matches("is drawn as a pill").count() == 1 && text.contains("300 by 100 px (and 1 more in this film)") && text.contains("50% / 50%") && text.contains("999px"), "{text}");
    for css in [["width: 100px; border-radius: 50%", "width: 104px; border-radius: 50%"], ["width: 300px; border-radius: 999px", "width: 300px; border-radius: 50% / 50%"]] {
        let text = said(css);
        assert!(!text.contains("is drawn as a pill"), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn plain_words_mean_the_thing_and_screen_words_its_screen() {
    let d = temp("screen-words");
    let (f, clip) = (d.join("a.html"), d.join("c.mp4"));
    std::fs::write(&f, "<film width=\"160\" height=\"320\" fps=\"10\"><scene duration=\"1s\" style=\"padding: 0px; background: #2080e0\"><audio src=\"t.wav\"/></scene></film>").unwrap();
    let rate = 48000u32;
    let tone: Vec<u8> = (0..rate).flat_map(|i| (((i as f64 * 440.0 * std::f64::consts::TAU / rate as f64).sin() * 12000.0) as i16).to_le_bytes()).collect();
    let head = [&b"RIFF"[..], &(36 + tone.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &(tone.len() as u32).to_le_bytes()].concat();
    std::fs::write(d.join("t.wav"), [head, tone].concat()).unwrap();
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", clip.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let said = |more: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"10\"><scene duration=\"3s\" style=\"padding: 0px\"><world light=\"day\" camera=\"0 0.65 2.6\" look=\"0 0.65 0\" style=\"position: absolute; inset: 0px\"><thing name=\"phone\" id=\"p\" screen=\"c.mp4\" {more}/></world></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()])
    };
    for (more, says) in [("loop", "write screen-loop"), ("volume=\"0.4\"", "write screen-volume=\"0.4\""), ("start=\"1s\"", "write screen-start=\"1s\""), ("skip=\"1s\"", "write screen-skip=\"1s\""), ("screen-volume=\"loud\"", "from 0 to 4")] {
        let (_, text) = said(more);
        assert!(text.contains(says), "{more}: {text}");
    }
    for more in ["screen-loop screen-volume=\"0.4\" screen-start=\"0.5s\"", "path=\"0 0 0, 0.1 0 0, 0 0 0.1\" time=\"1s\" loop screen-loop", "sound=\"whoosh\" volume=\"0.4\" screen-volume=\"0.3\""] {
        let (code, text) = said(more);
        assert!(code == 0 && !text.contains("does nothing"), "{more}: {text}");
    }
    let heard = |more: &str| {
        said(more);
        let (code, text) = run(&["render", f.to_str().unwrap(), "-o", d.join("a.mp4").to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        std::fs::read(d.join("a.mp4")).unwrap().windows(4).any(|w| w == b"mp4a")
    };
    assert!(heard("screen-volume=\"0.4\"") && !heard("") && !heard("screen-volume=\"0\""), "a video on the screen is silent until screen-volume");
    let (code, text) = said("screen-volume=\"0.4\"/><thing name=\"cup\" at=\"beat 2\"");
    assert!(code != 0 && text.contains("needs music"), "the beat comes from music, not from the video on the phone: {text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_screen_that_stands_still_is_painted_once() {
    let d = temp("still-screen");
    let f = d.join("a.html");
    let painted = |inner: &str| {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\" fps=\"10\"><scene duration=\"2s\" style=\"padding: 0px\"><world light=\"day\" camera=\"{{0.4*t}} 0.65 2.6\" look=\"0 0.65 0\" style=\"position: absolute; inset: 0px\"><thing name=\"phone\" id=\"p\"><skin><style>@keyframes go {{ from {{ transform: translateX(0px) }} to {{ transform: translateX(60px) }} }}</style><div style=\"position: absolute; inset: 0px; background: #28a0f0\"></div>{inner}</skin></thing></world></scene></film>")).unwrap();
        let (code, text) = with(&["render", f.to_str().unwrap(), "-o", d.join("a.mp4").to_str().unwrap()], &[("PF_TIMES", "1"), ("PF_CORES", "1")]);
        assert_eq!(code, 0, "{text}");
        text.split("painted ").nth(1).and_then(|t| t.split(' ').next()).map_or(0, |n| n.parse::<usize>().unwrap())
    };
    let block = |css: &str| format!("<div style=\"position: absolute; left: 100px; top: 300px; width: 120px; height: 120px; background: #ffcc00; {css}\"></div>");
    let away = "<svg viewBox=\"0 0 390 200\" style=\"position: absolute; left: 0px; top: -400px; width: 390px; height: 200px\"><circle cx=\"{195 + 90*sin(3*t)}\" cy=\"100\" r=\"40\" fill=\"#ff0000\"/></svg>";
    let (still, gone, part, all) = (painted(&block("")), painted(&(block("") + away)), painted(&block("animation: go 0.5s 0.8s linear both")), painted(&block("animation: go 2s linear both")));
    assert!(still <= 2 && gone <= 2, "nothing on it changes: {still} {gone}");
    assert!((4..=9).contains(&part), "it changes for half a second: {part}");
    assert!(all >= 19, "it changes all the time: {all}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn semicolon_csv_is_understood() {
    let d = temp("semi-csv");
    std::fs::write(
        d.join("people.csv"),
        "name;price\nCoffee;3,80\n\"Tea; green\";2,90\n",
    )
    .unwrap();
    std::fs::write(
        d.join("words.csv"),
        "key;en;de\nhi;Hello;Hallo\n",
    )
    .unwrap();
    let f = d.join("f.html");
    std::fs::write(
        &f,
        r#"<film width="1080" height="1080" fps="30"><scene duration="1s"><p style="font-size:80px">{{name}} {{price}}</p></scene></film>"#,
    )
    .unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap(), "--data", d.join("people.csv").to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--data", d.join("people.csv").to_str().unwrap(), "--row", "1", "--at", "0.5"]);
    assert_eq!(code, 0, "{facts}");
    assert!(facts.contains("Coffee 3,80"), "{facts}");
    let (code, facts2) = run(&["facts", f.to_str().unwrap(), "--data", d.join("people.csv").to_str().unwrap(), "--row", "2", "--at", "0.5"]);
    assert_eq!(code, 0, "{facts2}");
    assert!(facts2.contains("Tea; green 2,90"), "{facts2}");

    let fl = d.join("lang.html");
    std::fs::write(
        &fl,
        r#"<film width="1080" height="1080" fps="30"><scene duration="1s"><p style="font-size:80px">{{hi}}</p></scene></film>"#,
    )
    .unwrap();
    let (code, out) = run(&["check", fl.to_str().unwrap(), "--languages", d.join("words.csv").to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");

    let fs = d.join("src.html");
    std::fs::write(
        &fs,
        r#"<film width="1080" height="1080" fps="30"><source name="p" from="people.csv" at="Coffee.price"/><scene duration="1s"><p style="font-size:80px">{{p}}</p></scene></film>"#,
    )
    .unwrap();
    let (code, sfacts) = run(&["facts", fs.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{sfacts}");
    assert!(sfacts.contains("3,80"), "{sfacts}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn text_transform_capitalize_works() {
    let d = temp("cap");
    let f = d.join("a.html");
    std::fs::write(
        &f,
        r#"<film width="1080" height="1080" fps="30"><scene duration="1s"><p style="font-size:60px;text-transform:capitalize">hello there</p><p style="font-size:60px;text-transform:capitalize">don't he<b>llo</b></p><p style="font-size:60px;text-transform:capitalize">the iPhone</p><div style="font-size:60px;text-transform:capitalize">side text <span>ok</span></div></scene></film>"#,
    )
    .unwrap();
    let (code, out) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let (code, facts) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{facts}");
    assert!(facts.contains("Hello There"), "{facts}");
    assert!(facts.contains("Don't Hello"), "{facts}");
    assert!(facts.contains("The IPhone"), "{facts}");
    assert!(facts.contains("Side Text Ok"), "{facts}");
    let p = d.join("punct.html");
    std::fs::write(
        &p,
        r#"<film width="1080" height="1080" fps="30"><scene duration="1s"><p style="font-size:60px;text-transform:capitalize">&quot;hello there&quot; (free)</p></scene></film>"#,
    )
    .unwrap();
    let (code, pfacts) = run(&["facts", p.to_str().unwrap(), "--at", "0.5"]);
    assert_eq!(code, 0, "{pfacts}");
    assert!(pfacts.contains("\"Hello There\" (Free)"), "{pfacts}");

    let bad = d.join("bad.html");
    std::fs::write(
        &bad,
        r#"<film width="1080" height="1080" fps="30"><scene duration="1s"><p style="font-size:60px;text-transform:small-caps">hi</p></scene></film>"#,
    )
    .unwrap();
    let (_, err) = run(&["check", bad.to_str().unwrap()]);
    assert!(err.contains("text-transform: small-caps is not supported") && !err.contains("text-transform: text-transform:"), "{err}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_raised_sign_does_not_make_a_line_small_but_raised_words_can_be() {
    let d = temp("raised");
    let f = d.join("f.html");
    let told = |line: &str| {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"4s\" style=\"padding: 90px\">{line}</scene></film>")).unwrap();
        let text = run(&["check", f.to_str().unwrap()]).1;
        text.lines().filter(|l| l.contains(" too-small ")).map(str::to_string).collect::<Vec<_>>()
    };
    for fine in ["<p style=\"font-size: 44px\">H<sub>2</sub>O and E = mc<sup>2</sup></p>", "<p style=\"font-size: 44px\">The 1<sup>st</sup> of May, 10<sup>-3</sup> m</p>", "<p style=\"font-size: 60px\">Only 9 euro<sup>per month</sup></p>"] {
        assert!(told(fine).is_empty(), "{fine}: {:?}", told(fine));
    }
    for small in ["<p style=\"font-size: 24px\">Water is H<sub>2</sub>O</p>", "<p style=\"font-size: 24px\">Water is wet</p>", "<p style=\"font-size: 60px\">Only 9 euro <small style=\"font-size: 20px\">per month</small></p>"] {
        let all = told(small);
        assert!(all.len() == 1 && all[0].contains(if small.contains("small") { "is only 20 px" } else { "is only 24 px" }) && !all[0].contains("raised"), "{small}: {all:?}");
    }
    for (line, says) in [("Only 9 euro<sup style=\"font-size: 14px\">per month</sup>", ["the raised \"per month\" in ", " is only 14 px tall", "Give its <sup> at least "]), ("Only 9<sub style=\"font-size: 14px\">19,90</sub> euro", ["the lowered \"19,90\" in ", " is only 14 px tall", "Give its <sub> at least "])] {
        let all = told(&format!("<p style=\"font-size: 60px\">{line}</p>"));
        assert!(all.len() == 1 && says.iter().all(|s| all[0].contains(s)), "{line}: {all:?}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn capitalize_begins_a_word_where_a_browser_does() {
    let d = temp("cap-words");
    let f = d.join("f.html");
    for (own, seen) in [("e-mail (and/or) o'neil 3d", "E-Mail (And/Or) O'neil 3d"), ("don\u{2019}t 'tis rock 'n' roll", "Don\u{2019}t 'Tis Rock 'N' Roll"), ("he<b>llo</b> a<b>-b</b> o<b>'neil</b>", "Hello A-B O'neil"), ("x_y a.b foo:bar 5pm #tag 1st/2nd", "X_y A.B Foo:Bar 5pm #Tag 1st/2nd")] {
        std::fs::write(&f, format!("<film width=\"1080\" height=\"1080\" fps=\"30\"><scene duration=\"4s\"><p style=\"font-size: 50px; text-transform: capitalize\">{own}</p></scene></film>")).unwrap();
        let (code, text) = run(&["read", f.to_str().unwrap()]);
        assert!(code == 0 && text.contains(seen), "{own}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_thirsty_plant_hangs_and_stands_up_again() {
    let d = temp("droop");
    let f = d.join("film.html");
    let film = |more: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"10\"><scene duration=\"3s\" style=\"padding: 0px\"><world light=\"day\" camera=\"0 1.4 5\" look=\"0 0.9 0\" style=\"position: absolute; inset: 0px\"><thing name=\"plant\" id=\"p\" {more}/></world></scene></film>")).unwrap();
    let still = |at: &str| {
        let png = d.join("p.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", at, "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        image::open(png).unwrap().to_rgb8()
    };
    let top = |p: &image::RgbImage| p.enumerate_pixels().filter(|(_, _, c)| c.0[1] as i32 > c.0[0] as i32 + 25 && c.0[1] as i32 > c.0[2] as i32 + 15).map(|(_, y, _)| y).min().unwrap();
    film("");
    let plain = still("2.5");
    film("droop=\"0\"");
    let stands = still("2.5");
    assert!(plain == stands, "droop=\"0\" is not the plant as it was");
    film("droop=\"1\"");
    let hangs = still("2.5");
    assert!(top(&hangs) > top(&stands) + 40, "{} {}", top(&hangs), top(&stands));
    film("droop=\"{1 - ramp(t, 1, 2)}\"");
    assert!(still("0.5") == hangs && still("2.5") == stands);
    film("droop=\"wet\"");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("\"wet\" is not known"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_path_with_ground_follows_a_ramp_flies_off_it_and_an_old_one_does_not() {
    let d = temp("ground");
    let said = |what: &str, body: &str| {
        let f = d.join("film.html");
        std::fs::write(&f, format!(r##"<film width="320" height="180" fps="30"><scene id="s" duration="4s" style="padding:0px"><world style="position:absolute; inset:0px"><mesh id="floor" shape="plane" size="60 1 30" color="#88918a"/><mesh id="ramp" shape="box" size="4.2 0.2 3" pos="0 0.42 0" turn="0 0 14" color="#aa7755"/>{body}</world></scene></film>"##)).unwrap();
        let out = run(&[what, f.to_str().unwrap()]).1;
        assert!(!out.lines().any(|l| l.starts_with("error")), "{out}");
        out
    };
    let car = |more: &str| format!(r##"<mesh id="cart" shape="box" size="1 0.4 0.6" path="-12 0.2 0, 12 0.2 0" time="3s" turn {more}/><shot on="ramp"/>"##);
    let line = |out: &str| out.lines().find(|l| l.contains("#cart  travels")).unwrap_or_else(|| panic!("{out}")).to_string();
    let over = line(&said("motion", &car("ground")));
    let top = over.split("follows the ground from 0 to ").nth(1).and_then(|r| r.split(' ').next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or_else(|| panic!("{over}"));
    assert!((1.0..2.6).contains(&top) && over.contains("flies from"), "{over}");
    assert!(!said("check", &car("ground")).contains("goes through #ramp"));
    assert!(!line(&said("motion", &car(""))).contains("ground"));
    assert!(said("check", &car("")).contains("goes through #ramp"));
    let slow = line(&said("motion", r##"<mesh id="cart" shape="box" size="1 0.4 0.6" path="-3 0.2 0, 1.2 0.2 0" time="3.8s" turn ground/>"##));
    assert!(slow.contains("follows the ground") && !slow.contains("flies"), "{slow}");
    let lost = said("check", r##"<mesh id="cart" shape="box" size="1 0.4 0.6" path="20 0.2 0, 40 0.2 0" time="3s" turn ground/>"##);
    assert!(lost.contains("#cart has no ground under it between"), "{lost}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn ground_as_a_colour_of_the_light_needs_no_path() {
    let d = temp("ground-colour");
    let f = d.join("film.html");
    let said = |ground: &str, thing: &str| {
        std::fs::write(&f, format!(r##"<film width="320" height="180" fps="30"><scene id="s" duration="3s" style="padding:0px"><world ground="#777777" style="position:absolute; inset:0px"><mood at="1s" over="1s" sky="#7d86b8"{ground}/><mesh shape="plane" size="30 1 30" color="#88918a"/><mesh id="crate" shape="box" size="0.8 0.8 0.8" pos="0 0.4 0"{thing}/><shot on="crate"/></world></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let colour = said(" ground=\"#ff0000\"", "");
    assert!(!colour.contains("does nothing without path"), "{colour}");
    let way = said("", " ground");
    assert!(way.contains("ground does nothing without path"), "{way}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_solid_thing_that_jumps_by_formula_does_not_throw_what_it_lands_beside() {
    let d = temp("leap");
    let f = d.join("film.html");
    std::fs::write(&f, r##"<film width="320" height="180" fps="30"><scene id="s" duration="4s" style="padding:0px"><world style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#88918a"/><mesh id="crate" shape="box" size="0.5 0.5 0.5" pos="0 1 0" color="#c08040" falls="0.2s"/><mesh id="bird" shape="box" size="0.2 0.2 0.2" pos="0 {t < 2 ? 60 : 0.62 } 0" color="#334455"/><shot on="crate"/></world></scene></film>"##).unwrap();
    let out = run(&["check", f.to_str().unwrap()]).1;
    assert!(!out.contains("leaves the picture"), "{out}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn check_names_a_name_that_stands_twice_in_one_let() {
    let d = temp("let-twice");
    let f = d.join("film.html");
    let said = |lets: &str| {
        std::fs::write(&f, format!(r##"<film width="400" height="200" fps="30"><scene id="a" duration="4s" style="padding:0px"><svg id="s" viewBox="0 0 400 200" style="position:absolute; inset:0px">{lets}<rect id="r" x="{{20 + 300*go}}" y="20" width="90" height="90" fill="#cc2222"/></svg></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let bad = said(r##"<let go="line(t, 0, 0.5)" go="line(t, 2, 3)"/>"##);
    let line = bad.lines().find(|l| l.contains("let-twice")).unwrap_or_else(|| panic!("{bad}"));
    assert!(["the name go twice", "0 to 0.5 s", "2 to 3 s", "go2", "line(t, 0, 0.5) + line(t, 2, 3)"].iter().all(|w| line.contains(w)), "{line}");
    let fine = said(r##"<let go="line(t, 0, 0.5)" back="line(t, 2, 3)"/>"##);
    assert!(!fine.contains("warning let-twice"), "{fine}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn lands_after_an_event_takes_a_height_too() {
    let d = temp("lands-high");
    let f = d.join("film.html");
    let motion = |lands: &str| {
        std::fs::write(&f, format!(r##"<film width="320" height="180" fps="30"><scene id="s" duration="5s" style="padding:0px"><world style="position:absolute; inset:0px"><mesh shape="plane" size="30 1 30" color="#88918a"/><mesh id="a" shape="box" size="0.8 0.8 0.8" pos="-1 0.4 0" lands="1s" color="#3f6f8f"/><mesh id="b" shape="box" size="0.8 0.8 0.8" pos="1 0.4 0" lands="{lands}" color="#c8421f"/><shot on="a b"/></world></scene></film>"##)).unwrap();
        run(&["motion", f.to_str().unwrap()]).1
    };
    let start = |out: &str| out.lines().find(|l| l.contains("#b  comes down from")).and_then(|l| l.split("from ").nth(1)).and_then(|l| l.split(' ').next()).and_then(|v| v.parse::<f64>().ok());
    let (low, high) = (motion("#a lands + 2s"), motion("#a lands + 2s 9"));
    let (Some(a), Some(b)) = (start(&low), start(&high)) else { panic!("{low}\n{high}") };
    assert!(b < a - 0.3 && high.contains("lands at 3 s"), "{high}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_shows_every_fall_of_a_brief_or_says_what_it_did_instead() {
    let d = temp("loft-all");
    for (name, seen, ids) in [("apple", "An apple drops. Then another apple falls beside it. Then a third apple drops.", &["apple", "apple2", "apple3"][..]), ("parasol", "A parasol lands on the beach.", &["parasol"][..]), ("box", "A cardboard box stands in a room. Another box drops beside it. Then a third box drops.", &["box2", "box3"][..])] {
        let brief = d.join(format!("{name}.md"));
        std::fs::write(&brief, format!("# Drop\n\n- **Size:** 1080x1080, 8 seconds\n- **Colours:** cream #f6ead8, navy #17324d, red #c13724\n- **On-screen words, in order:** \"Look at this\" \"One more\"\n- **What is seen and moves:** A 3D film in a real 3D world. {seen}\n- **Close:** \"Drop\"\n")).unwrap();
        let film = d.join(format!("{name}.html"));
        let (code, said) = run(&["start", brief.to_str().unwrap(), "-o", film.to_str().unwrap()]);
        assert!(code == 0, "{said}");
        let text = std::fs::read_to_string(&film).unwrap();
        for id in ids {
            let line = text.lines().find(|l| l.contains(&format!("id=\"{id}\""))).unwrap_or_else(|| panic!("{id}: {text}"));
            let falls = line.contains(" lands=") && !line.contains(" push=");
            assert!(falls || said.lines().any(|l| l.starts_with("Not as the brief says it") && l.contains(&format!("#{id} "))), "{id}: {said}\n{text}");
            assert!(falls || !line.contains(" push=") || line.contains(" lands="), "{line}");
        }
        assert!(name != "box" || !text.lines().any(|l| l.contains("id=\"box\"") && l.contains(" lands=")), "{text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_lets_a_3d_thing_fall_from_above_the_picture_and_puts_the_first_one_there() {
    for (k, size) in ["1080x1920", "1080x1080", "1920x1080"].into_iter().enumerate() {
        let d = temp(&format!("loft-{k}"));
        let brief = d.join("b.md");
        std::fs::write(&brief, format!("# Slice\n\n- **Size:** {size}, 8 seconds\n- **Colours:** cream #f6ead8, navy #17324d, red #c13724\n- **On-screen words, in order:** \"Hot at six\" \"Two for one\"\n- **What is seen and moves:** A 3D film in a real 3D world. A pizza box opens. A slice lifts out. Then a second pizza drops beside it.\n- **Close:** \"Slice\"\n")).unwrap();
        let film = d.join("f.html");
        let (code, said) = run(&["start", brief.to_str().unwrap(), "-o", film.to_str().unwrap()]);
        assert!(code == 0, "{said}");
        let text = std::fs::read_to_string(&film).unwrap();
        let find = |id: &str| text.lines().find(|l| l.contains(&format!("id=\"{id}\""))).unwrap_or_else(|| panic!("{id}: {text}")).to_string();
        assert!(!find("pizza").contains(" lands=") && find("pizza").contains("slice="), "{text}");
        assert!(find("pizza2").contains(" lands="), "{text}");
        assert!(find("pizzabox").contains("-168*(open_up") && !said.contains("nothing in the draft moves for it yet"), "{said}\n{text}");
        let out = run(&["check", film.to_str().unwrap()]).1;
        assert!(!out.contains("sudden-3d"), "{size}: {out}\n{text}");
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn a_thing_that_falls_past_behind_the_words_is_a_fact_while_they_stay_readable() {
    let d = temp("falls-past");
    let f = d.join("film.html");
    let said = |ink: &str, thing: &str, moves: &str| {
        std::fs::write(&f, format!(r##"<film width="480" height="480" fps="30"><scene id="s" duration="6s" style="padding:0px; background:#f4efe6"><world light="soft" style="position:absolute; inset:0px"><mesh shape="plane" size="60 1 60" color="#f4efe6"/><mesh id="b" shape="box" size="1.6 1.6 1.6" pos="0 0.8 0" {moves} color="{thing}"/><shot on="b" angle="0" height="6" clear="top 30%" fill="0.7"/></world><h1 style="position:absolute; left:60px; top:60px; font-size:60px; color:{ink}">Look at this</h1></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let quick = said("#101418", "#f2c14e", r#"lands="1.3s 3" bounce="0""#);
    assert!(quick.contains("passes behind the words") && !quick.contains("words-over-3d"), "{quick}");
    let dark = said("#101418", "#20242c", r#"lands="1.3s 3" bounce="0""#);
    assert!(dark.contains("words-over-3d") && !dark.contains("passes behind the words"), "{dark}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn check_names_a_hidden_part_of_the_place_that_a_thing_falls_on() {
    let d = temp("hidden-part");
    let f = d.join("film.html");
    let said = |avoid: &str| {
        std::fs::write(&f, format!(r##"<film width="480" height="480" fps="30"><scene id="s" duration="4s" style="padding:0px"><world light="day" style="position:absolute; inset:0px"><set name="beach"{avoid}/><thing name="beach-ball" id="ball" pos="3.5 0 -2.1" lands="1.2s 6"/><shot on="ball" angle="0" height="14" clear="top 30%"/></world><h1 style="position:absolute; left:20px; top:20px; width:440px; font-size:90px; color:#101418">Look at this now</h1></scene></film>"##)).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let (hidden, seen) = (said(r#" avoid="words""#), said(""));
    assert!(hidden.contains("#ball hits the parasol of the place") && hidden.contains(r#"without="parasol""#), "{hidden}");
    assert!(!seen.contains("nobody sees it"), "{seen}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_fall_that_opens_the_film_is_already_under_way_in_the_first_picture() {
    let d = temp("already-falling");
    let start = |name: &str, seen: &str| {
        let (brief, film) = (d.join(format!("{name}.md")), d.join(format!("{name}.html")));
        std::fs::write(&brief, format!("# Drop\n\n- **Size:** 1080x1080, 8 seconds\n- **Colours:** cream #f6ead8, navy #17324d, red #c13724\n- **On-screen words, in order:** \"Look at this\" \"One more\"\n- **What is seen and moves:** A 3D film in a real 3D world. {seen}\n- **Close:** \"Drop\"\n")).unwrap();
        let (code, said) = run(&["start", brief.to_str().unwrap(), "-o", film.to_str().unwrap()]);
        assert!(code == 0, "{said}");
        (said, run(&["motion", film.to_str().unwrap()]).1.split("Physics in scene").nth(1).unwrap_or_default().to_string(), run(&["check", film.to_str().unwrap()]).1, std::fs::read_to_string(&film).unwrap())
    };
    let (said, moves, check, text) = start("apple", "An apple drops. Then another apple falls beside it.");
    assert!(number_after(&moves, "#apple ", "lands at ") < 0.4, "{moves}\n{text}");
    assert!(!said.contains("The opening is empty") && !check.contains("first-frame") && !check.contains("sudden-3d"), "{said}\n{check}\n{text}");
    let (said, moves, _, text) = start("late", "At 2 s an apple drops.");
    assert!(said.contains("The opening is empty") && said.contains("#apple starts to fall at 2 s and lands at ") && (number_after(&moves, "#apple ", "comes down from ") - 2.0).abs() < 0.1, "{said}\n{moves}\n{text}");
    let (said, moves, _, text) = start("exact", "At 3 s an apple lands.");
    assert!(said.contains("3 s for the landing") && (number_after(&moves, "#apple ", "lands at ") - 3.0).abs() < 0.05, "{said}\n{moves}\n{text}");
    let (_, moves, _, text) = start("table", "A cup drops onto a table.");
    assert!(!text.contains("name=\"table\"") && number_after(&moves, "#cup ", "lands at ") < 0.4, "{moves}\n{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn check_names_a_standing_thing_that_hangs_in_the_air() {
    let d = temp("standing-in-air");
    let film = d.join("f.html");
    let check = |thing: &str| {
        std::fs::write(&film, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene id=\"a\" duration=\"3s\" style=\"padding:0px\"><world light=\"soft\" camera=\"0 1 4\" look=\"0 0.6 0\" style=\"position:absolute; inset:0px\"><mesh shape=\"plane\" size=\"30 1 30\" color=\"#88918a\"/>{thing}</world></scene></film>")).unwrap();
        run(&["check", film.to_str().unwrap()]).1
    };
    let bad = check("<thing name=\"gift\" id=\"g\" pos=\"0 0.12 0\"/>");
    assert!(bad.lines().any(|l| l.starts_with("warning hangs-3d") && l.contains("#g hangs in the air") && l.contains("0.12 less in pos y")), "{bad}");
    for fine in ["<thing name=\"gift\" id=\"g\" pos=\"0 0 0\"/>", "<thing name=\"gift\" id=\"g\" pos=\"0 {0.12 + 0.04*sin(t*2)} 0\"/>", "<thing name=\"balloon\" id=\"g\" pos=\"0 0.5 0\"/>", "<thing name=\"gift\" id=\"g\" pos=\"0 {0.4 + 0.3*sin(t*3)} 0\"/>"] {
        let out = check(fine);
        assert!(!out.contains("hangs-3d") && out.contains("frames checked"), "{fine}: {out}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_makes_the_plinth_as_wide_as_what_stands_on_it() {
    let d = temp("wide-plinth");
    let (brief, film) = (d.join("b.md"), d.join("f.html"));
    std::fs::write(&brief, "# Slice\n\n- **Size:** 1080x1920, 8 seconds\n- **Colours:** cream #f6ead8, navy #17324d, red #c13724\n- **On-screen words, in order:** \"Hot at six\" \"Two for one\"\n- **What is seen and moves:** A 3D film in a real 3D world. A pizza box opens. A slice lifts out. Then a second pizza drops beside it.\n- **Close:** \"Slice\"\n").unwrap();
    let (code, said) = run(&["start", brief.to_str().unwrap(), "-o", film.to_str().unwrap()]);
    assert!(code == 0, "{said}");
    let text = std::fs::read_to_string(&film).unwrap();
    let after = |line: &str, key: &str| text.lines().find(|l| l.contains(line)).and_then(|l| l.split(&format!(" {key}=\"")).nth(1)).and_then(|v| v.split('"').next()).unwrap_or_else(|| panic!("{line} {key}: {text}")).split(' ').map(|n| n.parse::<f64>().unwrap()).collect::<Vec<_>>();
    let (at, scale) = (after("id=\"pizza2\"", "pos"), after("<set name=\"stage\"", "scale")[0]);
    assert!(at[0].hypot(at[2]) + 1.3 <= 1.4 * scale, "{at:?} {scale}: {text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_shows_whole_thoughts_of_a_page_and_never_a_piece() {
    let d = temp("thoughts");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    let start = |body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>SQLite Home Page</title><meta property=\"og:site_name\" content=\"SQLite\"><meta name=\"description\" content=\"Hidden words nobody sees on the page.\"></head><body>{body}</body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        let film = std::fs::read_to_string(&out).unwrap_or_default();
        let page = film.find("const page").map_or(String::new(), |i| film[i..i + film[i..].find("</script>").unwrap()].to_string());
        (code, said, page)
    };
    let (code, said, page) = start("<div>Small. Fast. Reliable.<br>Choose any three.</div><ul><li><a href=\"/a\">Prior Releases</a></li><li><a href=\"/b\">About</a></li></ul><h2>What Is SQLite?</h2><p>SQLite is a <a href=\"/c\">C-language</a> library with a small, fast database engine.</p><p>SQLite is the most used database engine in the world, built into all mobile phones and most computers, and comes bundled inside countless other applications.</p><h2>Latest Release</h2><p>Version 3.53.3 (2026-06-26). <a href=\"/d\">Download</a> <a href=\"/e\">Prior Releases</a></p>");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("promise \"SQLite is a C-language library with a small, fast database engine.\"") && said.contains("\"Small. Fast. Reliable. Choose any three.\""), "{said}");
    assert!(page.contains("button: \"Download\"") && !page.contains("Prior") && !page.contains("Hidden words") && !page.contains("Home Page") && !page.contains("bundled"), "{page}");
    let (code, said) = run(&["check", out.to_str().unwrap()]);
    assert!(code == 0, "{said}");
    let links: String = (0..30).map(|i| format!("<li><a href=\"/{i}\">Title number {i} of a long list</a></li>")).collect();
    std::fs::write(&f, format!("<!DOCTYPE html><html><head><title>Notes</title></head><body><ul>{links}</ul><script>let a = 1</script></body></html>")).unwrap();
    let _ = std::fs::remove_file(&out);
    let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 2 && said.contains("most of it is links") && said.contains("title \"Notes\", 30 blocks of text (30 of them links)") && said.contains("brief.md") && !said.contains("its scripts") && !out.exists(), "{said}");
    std::fs::write(&f, "<!DOCTYPE html><html><head><title></title></head><body><ul><li>11/15<a href=\"/a\">What's worked in 1999 v. 2015</a></li><li>09/15<a href=\"/b\">Slow boxes and fast networks</a></li></ul></body></html>").unwrap();
    let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 2 && said.contains("No film from") && !out.exists(), "{said}");
    std::fs::write(&f, "<!DOCTYPE html><html lang=\"ja\"><head><meta charset=\"utf-8\"><title>中川政七商店</title></head><body><main><h1>日本の工芸を元気にする！</h1><p>奈良で創業し、麻織物をつくっています。</p></main></body></html>").unwrap();
    let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(code == 0 && said.contains("日本の工芸を元気にする") && std::fs::read_to_string(&out).unwrap().contains("<film lang=\"ja\""), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_says_when_its_opening_is_not_visible_on_the_page() {
    let d = temp("unseen");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    let start = |about: &str, body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Lumo</title><meta name=\"description\" content=\"{about}\"></head><body><h1>Light that follows the day</h1>{body}</body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        said
    };
    let note = "it comes from the description and is not visible on the page";
    let said = start("Lumo is a lamp for people who read at night.", "<p>We build every lamp by hand.</p>");
    assert!(said.contains("promise \"Lumo is a lamp for people who read at night.\" (the description)") && said.contains(note) && !said.contains("stands on the page"), "{said}");
    let said = start("Lumo is a lamp for people who read at night.", "<p>Lumo is a lamp for people who <b>read at night</b>.</p>");
    assert!(said.contains("promise \"Lumo is a lamp") && !said.contains(note), "{said}");
    for about in ["Lumo is a lamp for people who read at night and", "Lamps for people who read at night."] {
        let said = start(about, "<p>We build every lamp by hand.</p>");
        assert!(said.contains("promise \"Light that follows the day\" (the main heading)") && !said.contains(note), "{said}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_opens_with_what_the_page_is_also_when_it_is_a_phrase_or_too_long() {
    let d = temp("what-it-is");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    for (title, body, name, promise) in [
        ("curl", "<main><center><img src=\"l.svg\"></center><p><b>command line tool and library</b> for transferring data with URLs</p><p>Its log lists every change of the last twenty years with the names of all the people who sent one in, and more.</p></main>", "curl", "curl: command line tool and library for transferring data with URLs"),
        ("Git", "<main><p>Git is a <a href=\"/a\">free and open source</a> distributed version control system designed to handle everything from small to very large projects with speed and efficiency.</p><p>Dead tree versions are available on Amazon.com.</p></main>", "Git", "Git is a free and open source distributed version control system"),
        ("Home \u{26a1} Lumo Lamp Works", "<main><p>Lumo is a lamp that follows the day.</p></main>", "Lumo Lamp Works", "Lumo is a lamp that follows the day."),
        ("Homepage | Galleria Lumo", "<main><p>Iscriviti per restare informato!</p><p>Il museo apre ogni giorno alle nove.</p></main>", "Galleria Lumo", "Il museo apre ogni giorno alle nove."),
    ] {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title><link rel=\"canonical\" href=\"https://www-far.example/\"></head><body>{body}</body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert!(code == 0 && said.contains(&format!("name \"{name}\"")) && said.contains(&format!("promise \"{promise}\"")) && !said.contains("Check the promise") && !said.contains("Iscriviti") && !said.contains("Dead tree"), "{said}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_takes_only_a_logo_that_belongs_to_the_site() {
    let d = temp("whose-logo");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    for (n, c) in [("ours", [20u8, 120, 90]), ("theirs", [200, 40, 40]), ("lumo-logo", [40, 40, 200])] {
        image::RgbImage::from_pixel(180, 180, image::Rgb(c)).save(d.join(format!("{n}.png"))).unwrap();
    }
    std::fs::write(d.join("pale.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 40\"><path fill=\"#fff\" d=\"M0 0h40v40z\"/></svg>").unwrap();
    let start = |body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Lumo</title><link rel=\"canonical\" href=\"https://www.lumo.example/\"></head><body>{body}<main><h1>Light that follows the day</h1><p>We build every lamp by hand.</p></main></body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (said.lines().find_map(|l| l.strip_prefix("  logo ")).unwrap_or("none").to_string(), std::fs::read_to_string(&out).unwrap())
    };
    let shape = "<path d=\"M2 2h20v20z\" fill=\"#146e5a\"/></svg>";
    for (body, want) in [
        ("<header><a href=\"/\"><img src=\"ours.png\" alt=\"\"></a></header>".to_string(), "ours.png"),
        ("<header><a href=\"https://lumo.example/en/\"><img src=\"ours.png\" alt=\"\"></a></header>".into(), "ours.png"),
        ("<div class=\"site-logo\"><img src=\"ours.png\" alt=\"Lumo\"></div>".into(), "ours.png"),
        ("<section class=\"sponsors\"><img src=\"theirs.png\" class=\"logo\" alt=\"Lumo pays with\"></section><div><img src=\"lumo-logo.png\"></div>".into(), "lumo-logo.png"),
        ("<footer><img src=\"theirs.png\" alt=\"DHL logo\"><a href=\"/\"><img src=\"ours.png\" alt=\"Lumo logo\"></a></footer>".into(), "none"),
        ("<header><a href=\"https://parcel.example/\"><img src=\"theirs.png\" class=\"logo\" alt=\"Lumo partner\"></a></header>".into(), "none"),
        ("<header><ul class=\"menu\"><li><img src=\"theirs.png\" alt=\"Green logo\"></li></ul></header>".into(), "none"),
        (format!("<header><a href=\"/account\" class=\"focus:ring-brand\"><svg viewBox=\"0 0 24 24\">{shape}</a><a href=\"/\"><svg class=\"icon-home\" viewBox=\"0 0 24 24\">{shape}</a></header>"), "none"),
        (format!("<header><a class=\"logo\" href=\"https://union.example\"><svg viewBox=\"0 0 40 40\">{shape}</a><a href=\"/\" class=\"logo\"><svg viewBox=\"0 0 30 30\">{shape}</a></header>"), "logo.svg"),
    ] {
        let (logo, film) = start(&body);
        assert!(if want == "none" { logo == "none" && film.contains("logo: null") } else { logo.ends_with(want) }, "{body}: {logo}");
    }
    let (logo, film) = start("<header><a href=\"/\"><img src=\"pale.svg\" alt=\"Lumo\"></a></header>");
    assert!(logo.ends_with("pale.svg") && film.contains("\"pale\":true"), "{logo}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_film_is_the_same_with_the_shader_for_everyday_films_and_with_the_one_for_all() {
    let d = temp("everyday");
    let film = r##"<film width="480" height="270" fps="30"><scene duration="2s" style="padding: 0px"><world light="soft" camera="{0.4*t} 1.6 5" look="0 0.8 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="20 1 20" color="#b9b2a4"/><mesh shape="box" size="1 1 1" pos="0 0.5 0" color="#c98f55" surface="wood"/><mesh shape="sphere" size="0.8" pos="{1 - t} 0.6 0.8" color="#4aa3e8" opacity="0.4" shine="0.9"/><light pos="1 2 1" color="#ffd08a" power="2"/></world></scene></film>"##;
    let make = |name: &str, own: &str| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("f.html"), film).unwrap();
        let o = home.join("o.mp4");
        let (code, text) = with(&["render", home.join("f.html").to_str().unwrap(), "-o", o.to_str().unwrap()], &[("PF_FIX", own), ("PF_DRAW", "chip")]);
        assert!(code == 0 && text.contains("Made 2 of 2 pieces") && (!METAL || text.contains("3D by the graphics chip")), "{text}");
        let raw = Command::new("ffmpeg").args(["-v", "error", "-i", o.to_str().unwrap(), "-map", "0:v", "-f", "framemd5", "-"]).output().unwrap().stdout;
        String::from_utf8(raw).unwrap().lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect::<Vec<_>>()
    };
    let all = make("all", "0");
    assert_eq!(all.len(), 60);
    for name in ["first", "again", "third"] {
        assert!(make(name, "1") == all, "{name}: the two shaders do not draw the same film");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_full_size_film_with_many_see_through_things_is_the_same_every_time() {
    let d = temp("strips");
    let film = r##"<film width="1920" height="1080" fps="15"><scene duration="1s" style="padding: 0px"><world light="day" haze="30" camera="{0.4*t} 1.6 6" look="0 0.8 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="30 1 30" color="#4a5a48"/><repeat n="30" as="i"><mesh shape="sphere" size="0.5" pos="{(i%10)*0.55 - 2.5 + 0.2*t} {0.3 + floor(i/10)*0.5} {(i%7)*0.4 - 1}" color="#cfe6ff" opacity="0.45"/></repeat><mesh shape="sphere" size="0.9" pos="-0.6 0.75 2" color="#ffffff" glass/></world></scene></film>"##;
    let make = |name: &str| {
        std::fs::create_dir_all(d.join(name)).unwrap();
        std::fs::write(d.join(name).join("f.html"), film).unwrap();
        let (code, text, said) = ended(forced(&d, "chip", "home", &["render", &format!("{name}/f.html"), "-o", &format!("{name}/o.mp4")]));
        assert!(code == Some(0) && text.contains("Made 1 of 1 pieces") && (!METAL || text.contains("3D by the graphics chip")), "{text} {said}");
        frames_of(&d, &format!("{name}/o.mp4"))
    };
    let first = make("first");
    assert!(!first.is_empty());
    for name in ["again", "third", "fourth"] {
        assert!(make(name) == first, "{name}: the same film came out different");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn light_from_behind_shines_through_what_is_thin() {
    let d = temp("thin");
    let f = d.join("a.html");
    let green = |inner: &str, way: &str| {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\"><scene duration=\"1s\" style=\"padding: 0px\"><world light=\"day\" sun=\"0 0.6 -1\" camera=\"0 1 4\" look=\"0 1 0\" fov=\"30\" style=\"position: absolute; inset: 0px\">{inner}</world></scene></film>")).unwrap();
        let o = d.join("a.png");
        let (code, _, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{way}");
        image::open(&o).unwrap().to_rgb8().get_pixel(120, 120).0[1] as i32
    };
    let card = |more: &str| format!("<mesh shape=\"cut\" d=\"M0 0H100V100H0Z\" size=\"1 1 0.012\" pos=\"0 0.5 0\" color=\"#4f9a44\" {more}/>");
    let wall = "<mesh shape=\"box\" size=\"4 4 0.1\" pos=\"0 2 -1\" color=\"#ffffff\"/>";
    let first = green(&card("thin"), "plain");
    for way in ["plain", "processor", "chip", "shared"] {
        let (thin, thick) = (green(&card("thin"), way), green(&card(""), way));
        assert!(thin > thick + 25, "{way}: with the sun behind it {thin}, thick {thick}");
        assert!((thin - first).abs() <= 2, "{way} shows {thin}, plain {first}");
        let (shut, dark) = (green(&(card("thin") + wall), way), green(&(card("") + wall), way));
        assert!((shut - dark).abs() <= 3, "{way}: a wall stands before the sun: {shut} {dark}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn wood_near_the_camera_is_fine_and_alike_in_every_way() {
    let d = temp("wood");
    let f = d.join("a.html");
    let shot = |away: &str, sun: &str, way: &str| {
        std::fs::write(&f, format!("<film width=\"240\" height=\"240\"><scene duration=\"1s\" style=\"padding: 0px\"><world light=\"day\" sun=\"{sun}\" camera=\"0 {away} 0.01\" look=\"0 0 0\" fov=\"30\" style=\"position: absolute; inset: 0px\"><mesh shape=\"box\" size=\"4 0.2 4\" pos=\"0 -0.1 0\" color=\"#b98a58\" surface=\"wood\" shine=\"0.5\"/></world></scene></film>")).unwrap();
        let o = d.join("a.png");
        let (code, _, said) = drawn_by(way, &["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!((code, said.as_str()), (0, ""), "{way}");
        image::open(&o).unwrap().to_rgb8()
    };
    let rough = |p: &image::RgbImage| {
        let v = |x: u32, y: u32| p.get_pixel(x, y).0[1] as i32;
        (40..200).flat_map(|y| (40..200).map(move |x| (x, y))).map(|(x, y)| (v(x, y) * 2 - v(x + 2, y) - v(x, y + 2)).abs() as f64).sum::<f64>() / 25600.0
    };
    let near = shot("0.5", "0.6 1 0.3", "plain");
    assert!(rough(&near) > 1.0, "fine lines near the camera: {}", rough(&near));
    for way in ["processor", "chip", "shared"] {
        let other = shot("0.5", "0.6 1 0.3", way);
        let apart = near.as_raw().iter().zip(other.as_raw()).map(|(a, b)| a.abs_diff(*b) as f64).sum::<f64>() / near.as_raw().len() as f64;
        assert!(apart < 0.6, "{way} differs from plain by {apart}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_gradient_place_before_the_last_one_starts_where_that_one_ends() {
    let d = temp("falling-stops");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let shot = |css: &str| {
        std::fs::write(&f, format!("<film width=\"200\" height=\"200\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; background: {css}\"></scene></film>")).unwrap();
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    for (short, long) in [
        ("conic-gradient(#111111 25%, #ffffff 0 50%, #111111 0 75%, #ffffff 0)", "conic-gradient(#111111 25%, #ffffff 25% 50%, #111111 50% 75%, #ffffff 75%)"),
        ("linear-gradient(90deg, #111111 50%, #ffffff 0)", "linear-gradient(90deg, #111111 50%, #ffffff 50%)"),
        ("radial-gradient(circle, #111111 25%, #ffffff 0%)", "radial-gradient(circle, #111111 25%, #ffffff 25%)"),
        ("repeating-linear-gradient(90deg, #111111 0 10px, #ffffff 0 20px)", "repeating-linear-gradient(90deg, #111111 0px 10px, #ffffff 10px 20px)"),
        ("linear-gradient(90deg, #111111 50px, #ffffff 0)", "linear-gradient(90deg, #111111 50px, #ffffff 50px)"),
    ] {
        assert!(shot(short) == shot(long), "{short}");
        assert!(shot(short) != shot("#111111"), "{short} is one colour");
    }
    let at = |css: &str, x: u32| {
        shot(css);
        image::open(&o).unwrap().to_rgb8().get_pixel(x, 100).0[0]
    };
    for (css, left, right) in [
        ("linear-gradient(90deg, #000000, #ffffff 200%)", 0, 127),
        ("linear-gradient(90deg, #000000 -100%, #ffffff)", 128, 255),
        ("linear-gradient(90deg, #000000 -50%, #ffffff 150%)", 64, 191),
        ("linear-gradient(90deg, #000000 -50%, #ffffff -20%)", 255, 255),
        ("linear-gradient(90deg, #000000 120%, #ffffff 150%)", 0, 0),
    ] {
        let got = (at(css, 0), at(css, 199));
        assert!(got.0.abs_diff(left) <= 2 && got.1.abs_diff(right) <= 2, "{css}: {got:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_film_of_grounds_keeps_its_patterns_colours_and_sums() {
    let d = temp("grounds");
    let o = d.join("o.png");
    let (code, text) = run(&["still", "tests/films/grounds.html", "--at", "1", "--big", "-o", o.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let p = image::open(&o).unwrap().to_rgb8();
    let (ink, white, green, red, blue, amber) = ([17, 17, 17], [255; 3], [51, 170, 51], [204, 51, 51], [51, 51, 204], [255, 136, 0]);
    for (what, x, y, want) in [
        ("a dot", 20, 20, ink), ("the last dot", 180, 180, ink), ("between dots", 40, 40, white),
        ("a dark square", 275, 25, ink), ("a light square", 225, 25, white), ("its repeat", 375, 125, ink),
        ("one tile", 550, 150, green), ("no second tile", 480, 150, white), ("nothing beside it", 590, 190, white),
        ("a gradient after the colour", 100, 300, amber), ("its other half", 500, 300, white),
        ("a box before", 135, 500, green), ("clamp ends it", 145, 500, white), ("the sum ends the strip", 555, 575, white),
        ("the colour under the gradient", 20, 500, blue), ("the gradient over the colour", 570, 500, red), ("below the strip", 300 - 10, 590, blue),
    ] {
        let got = p.get_pixel(x, y).0;
        assert!((0..3).all(|k| got[k].abs_diff(want[k]) <= 1), "{what} at {x},{y}: {got:?} and not {want:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn brackets_and_semicolons_in_quotes_are_text() {
    let d = temp("quoted");
    let f = d.join("f.html");
    let film = |css: &str, more: &str| std::fs::write(&f, format!("<film width=\"800\" height=\"400\" fps=\"30\"><style>{css}</style><scene id=\"s\" duration=\"2s\" style=\"font-size: 60px\"><p class=\"a\"{more}>word</p></scene></film>")).unwrap();
    for (css, text) in [("(", "("), (")", ")"), (";", ";"), ("{", "{"), ("}", "}"), ("/*", "/*"), ("url(", "url("), ("counter", "counter"), ("\\\"}", "\"}"), ("it's (", "it's (")] {
        film(&format!(".a::before {{ content: \"{css}\"; color: #cc3333 }}\n.a {{ color: #112233 }} /* it's (one) }} */ .a {{ font-weight: 700 }}"), "");
        let (code, said) = run(&["check", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{css}: {said}");
        let (_, said) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
        assert!(said.contains(&format!("{text}word")), "{css}: {said}");
    }
    film(".a::before { content: \"(\"; colour: red }", " style=\"font-family: 'Inter;x'; colour: red\"");
    let (code, said) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && said.matches("\"colour\" is not supported").count() == 2 && said.contains("Inter;x"), "{said}");
    film(".a { color: #112233", "");
    let (code, said) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && said.contains("is missing its closing brace"), "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_card_turns_over_and_only_the_side_to_the_viewer_counts() {
    let d = temp("flip");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let css = "<style>.stage { position: absolute; left: 100px; top: 100px; width: 400px; height: 400px; perspective: 1200px } .card { position: absolute; inset: 0px; transform-style: preserve-3d } .face { position: absolute; inset: 0px; backface-visibility: hidden; display: flex; align-items: center; justify-content: center; font-size: 60px; color: #ffffff } .front { background: #cc3333 } .back { background: #3333cc; transform: rotateY(180deg) }</style>";
    let card = |turn: &str| format!("<div class=\"stage\"><div class=\"card\" style=\"{turn}\"><div class=\"face front\">Question</div><div class=\"face back\">Answer</div></div></div>");
    let film = |more: &str, body: &str| std::fs::write(&f, format!("<film width=\"600\" height=\"600\" fps=\"30\">{css}<style>{more}</style><scene id=\"s\" duration=\"4s\" style=\"padding: 0px; display: block; background: #ffffff\">{body}</scene></film>")).unwrap();
    let shot = |at: &str| {
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", at, "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read(&o).unwrap()
    };
    let look = |turn: &str| {
        film("", &card(turn));
        shot("1")
    };
    let flat = |face: &str, word: &str| {
        film("", &format!("<div class=\"stage\"><div class=\"face {face}\" style=\"transform: none\">{word}</div></div>"));
        shot("1")
    };
    assert!(look("transform: rotateY(0deg)") == flat("front", "Question"), "flat before it turns");
    assert!(look("transform: rotateY(180deg)") == flat("back", "Answer"), "the back is not mirrored");
    assert!(look("transform: rotateY(-180deg)") == look("transform: rotateY(180deg)"), "both ways");
    assert!(look("transform: rotateY(60deg)") != look("transform: rotateY(-60deg)"), "perspective shows the way it turns");
    let turn = "@keyframes over { 0% { transform: rotateY(0deg) } 25% { transform: rotateY(0deg) } 50% { transform: rotateY(180deg) } 100% { transform: rotateY(180deg) } }";
    film(turn, &card("animation: over 4s linear both"));
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && !text.contains("mirrored") && !text.contains("never visible") && !text.contains("overlap"), "{text}");
    let (_, text) = run(&["facts", f.to_str().unwrap()]);
    assert!(text.contains("turns from 1.00 to 2.00 s and shows the front until 1.5") && text.contains("then the back"), "{text}");
    let (_, text) = run(&["facts", f.to_str().unwrap(), "--at", "0.5"]);
    assert!(text.contains("Question") && !text.contains("Answer"), "{text}");
    film(turn, &card("animation: over 4s linear both").replace("Answer", "Never").replace("animation: over 4s linear both", "transform: rotateY(20deg)"));
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("is never visible"), "{text}");
    film(&format!("{turn} .face {{ backface-visibility: visible }}"), &card("animation: over 4s linear both"));
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.matches("is drawn mirrored").count() == 1 && text.contains("backface-visibility: hidden"), "{text}");
    for (body, way) in [
        (card("transform: rotateY(180deg); overflow: hidden"), "Put overflow: hidden on the two faces"),
        (card("transform: rotateY(180deg); background: #ffffff"), "Put its background, border and shadow on the two faces"),
        (card("perspective: 900px"), "on the parent of the card"),
        (card("transform: rotateY(180deg)").replace("face front\"", "face front\" style=\"transform-style: preserve-3d\""), "can't stand inside another one"),
        ("<div style=\"width: 200px; height: 200px; background: #cc3333; transform: rotateY(120deg)\"></div>".into(), "transform-style: preserve-3d on the card"),
        (card("transform: translateZ(20px)"), "<world>"),
    ] {
        film("", &body);
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 1 && text.contains(way), "{body}: {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn cards_turn_past_the_end_both_ways_and_one_after_the_other() {
    let d = temp("flip-more");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let css = "<style>.stage { position: absolute; left: 100px; top: 100px; width: 400px; height: 400px } .far { perspective: 1200px } .card { position: absolute; inset: 0px; transform-style: preserve-3d } .face { position: absolute; inset: 0px; backface-visibility: hidden } .front { background: #cc3333 } .back { background: #3333cc; transform: rotateY(180deg) }";
    let film = |fps: u32, more: &str, body: &str| std::fs::write(&f, format!("<film width=\"600\" height=\"600\" fps=\"{fps}\">{css}{more}</style><scene id=\"s\" duration=\"4s\" style=\"padding: 0px; display: block; background: #ffffff\">{body}</scene></film>")).unwrap();
    let card = |far: &str, place: &str, turn: &str| format!("<div class=\"stage {far}\" style=\"{place}\"><div class=\"card\" style=\"{turn}\"><div class=\"face front\"></div><div class=\"face back\"></div></div></div>");
    let shot = |at: f64| {
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", &format!("{at:.4}"), "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        image::open(&o).unwrap().to_rgb8()
    };
    let told = |what: &str| run(&[what, f.to_str().unwrap()]);
    let turns = |text: &str| text.lines().filter(|l| l.contains(" turns from ")).map(String::from).collect::<Vec<_>>();

    film(30, "@keyframes over { 0% { transform: rotateY(0deg) } 50% { transform: rotateY(200deg) } 75% { transform: rotateY(180deg) } 100% { transform: rotateY(180deg) } }", &card("far", "", "animation: over 4s linear both"));
    let past = shot(2.0);
    let all = turns(&told("facts").1);
    assert!(all.len() == 1 && all[0].matches(" until ").count() == 1 && all[0].ends_with("then the back"), "{all:?}");
    let (code, text) = told("check");
    assert!(code == 0 && !text.contains("mirrored"), "{text}");
    film(30, "", &card("far", "", "transform: rotateY(200deg)"));
    assert!(past == shot(2.0) && past.get_pixel(300, 300).0 == [0x33, 0x33, 0xcc], "past 180 the back stays in view");

    for (name, to) in [("right", "180deg"), ("left", "-180deg")] {
        film(30, &format!("@keyframes over {{ 0% {{ transform: rotateY(0deg) }} 50% {{ transform: rotateY({to}) }} 100% {{ transform: rotateY(0deg) }} }}"), &card("far", "", "animation: over 4s linear both"));
        let all = turns(&told("facts").1);
        assert!(all.len() == 1 && all[0].matches(" until ").count() == 2 && all[0].ends_with("then the front"), "{name}: {all:?}");
        assert!([0.5, 2.0, 3.5].map(|t| shot(t).get_pixel(300, 300).0[0]) == [0xcc, 0x33, 0xcc], "{name}");
    }

    let one = "@keyframes over { from { transform: rotateY(0deg) } to { transform: rotateY(180deg) } }";
    let row = [0, 1, 2].map(|k| card("far", &format!("left: {}px; top: 200px; width: 160px; height: 200px", 30 + k * 190), &format!("animation: over 0.6s {}s ease-in-out both", 0.5 + k as f64)));
    film(30, one, &row.concat());
    let all = turns(&told("facts").1);
    assert!(all.len() == 3, "{all:?}");
    let p = shot(1.3);
    assert!([110, 300, 490].map(|x| p.get_pixel(x, 300).0[0]) == [0x33, 0xcc, 0xcc], "only the first has turned");
    let p = shot(3.5);
    assert!([110, 300, 490].map(|x| p.get_pixel(x, 300).0[0]) == [0x33; 3], "all have turned");

    film(30, "", &card("", "", "transform: rotateY(60deg)"));
    let p = shot(1.0);
    assert!([195, 206, 394, 405].map(|x| p.get_pixel(x, 110).0 == [255; 3]) == [true, false, false, true], "no perspective: only narrower");
    let (code, text) = told("check");
    assert!(!text.contains("perspective") && text.matches("error ").count() == 1 && text.contains("dead-time"), "{code} {text}");

    for fps in [24, 60] {
        film(fps, one, &card("far", "", "animation: over 4s linear both"));
        let empty = (-3..=3).filter(|k| shot(2.0 + *k as f64 / fps as f64).pixels().all(|p| p.0 == [255; 3])).count();
        assert!(empty <= 1, "{empty} empty pictures at {fps} a second");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_tilt_follows_the_turn_of_its_parent() {
    let d = temp("tilt-axis");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let shot = |parent: &str, own: &str| {
        std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; display: block; background: #ffffff\"><div style=\"position: absolute; left: 100px; top: 100px; width: 200px; height: 200px; transform: {parent}\"><div style=\"width: 200px; height: 200px; background: #cc3333; transform: {own}\"></div></div></scene></film>")).unwrap();
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        image::open(&o).unwrap().to_rgb8()
    };
    let far = |a: &image::RgbImage, b: &image::RgbImage| a.pixels().zip(b.pixels()).filter(|(a, b)| a.0[1].abs_diff(b.0[1]) > 60).count();
    let want = shot("none", "rotateX(-60deg)");
    assert!(far(&want, &shot("rotate(90deg)", "rotateY(60deg)")) < 60, "a turned parent");
    assert!(far(&want, &shot("none", "rotate(90deg) rotateY(60deg)")) < 60, "a turn before the tilt");
    assert!(far(&shot("none", "rotateY(60deg)"), &shot("none", "rotateY(60deg) rotate(90deg)")) < 60, "a turn after the tilt");
    assert!(far(&want, &shot("none", "rotateY(60deg)")) > 4000);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn vertical_align_raises_words_and_makes_the_line_as_tall_as_a_browser_does() {
    let d = temp("valign");
    let (f, o) = (d.join("f.html"), d.join("o.png"));
    let film = |body: &str| std::fs::write(&f, format!("<film width=\"600\" height=\"400\" fps=\"30\"><scene duration=\"1s\" style=\"padding: 0px; display: block; background: #ffffff; color: #ffffff; font-size: 40px; line-height: 1.2\">{body}</scene></film>").replace("fps=\"30\">", "fps=\"30\"><style>i { font-style: normal; color: #cc3333 } b { font-weight: 400; color: #3333cc }</style>")).unwrap();
    let rows = |body: &str| {
        film(body);
        let (code, said) = run(&["still", f.to_str().unwrap(), "--at", "0.5", "--big", "-o", o.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let p = image::open(&o).unwrap().to_rgb8();
        [0, 2].map(|k| {
            let y: Vec<i64> = p.enumerate_pixels().filter(|(_, _, c)| c.0[k] > 150 && c.0[2 - k] < 120).map(|(_, y, _)| y as i64).collect();
            y.iter().max().copied().unwrap_or(-1)
        })
    };
    let line = |css: &str| rows(&format!("<p style=\"margin: 0px\">H<i style=\"{css}\">H</i><br><b>H</b></p>"));
    let plain = line("");
    for (css, up, down) in [("vertical-align: 10px", 10, 10), ("vertical-align: -10px", -10, 10), ("vertical-align: 25%", 12, 12), ("vertical-align: super", 13, 13), ("vertical-align: sub", -8, 8), ("vertical-align: 10px; line-height: 0", 10, 0), ("vertical-align: baseline", 0, 0), ("vertical-align: top", 0, 0)] {
        let now = line(css);
        let below = now[1] - plain[1];
        let lifted = plain[0] - now[0] + if up > 0 { below } else { 0 };
        assert!((lifted - up).abs() <= 1 && (below - down).abs() <= 1, "{css}: raised {lifted}, next line {below}");
    }
    let deep = rows("<p style=\"margin: 0px\"><b>H</b><span style=\"vertical-align: 6px\">H<i style=\"vertical-align: 6px\">H</i></span></p>");
    assert!((deep[1] - deep[0] - 12).abs() <= 1, "one inside the other: {deep:?}");
    let tag = rows("<p style=\"margin: 0px\"><b>H</b><sup style=\"vertical-align: baseline\"><i>H</i></sup></p>");
    assert!((tag[1] - tag[0]).abs() <= 1, "it takes the place of what <sup> does: {tag:?}");
    film("<p style=\"color: #111111; vertical-align: middle\">word</p>");
    let (_, text) = run(&["check", f.to_str().unwrap()]);
    assert!(text.contains("vertical-align does nothing on a box of its own") && text.contains("align-items: center"), "{text}");
    film("<p style=\"color: #111111\">a <span style=\"vertical-align: high\">word</span></p>");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("high is not supported. Use super, sub, middle"), "{text}");
    let small = |css: &str| {
        film(&format!("<p style=\"color: #111111\">Tea <span style=\"{css}\"><b>fresh</b></span></p>"));
        run(&["check", f.to_str().unwrap()]).1.lines().filter(|l| l.contains("too-small")).collect::<String>()
    };
    assert!(small("font-size: 10px").contains("10 px tall"), "{}", small("font-size: 10px"));
    assert_eq!(small("font-size: 10px; vertical-align: super"), "", "a word inside a raised one is raised too");
    let tiny = small("font-size: 6px; vertical-align: super");
    assert!(tiny.contains("the small \"fresh\"") && tiny.contains("Give these words at least") && !tiny.contains("<sup>"), "{tiny}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn own_keyframes_win_over_a_ready_movement_of_the_same_name() {
    let d = temp("own-moves");
    let f = d.join("film.html");
    let wide = |name: &str, how: &str, more: &str, at: &str| {
        std::fs::write(&f, format!("<film width=\"1920\" height=\"1080\" fps=\"30\"><style>film {{ background: #fff }} {more} @keyframes {name} {{ from {{ transform: scaleX(0.5) }} to {{ transform: scaleX(1) }} }}</style><scene duration=\"4s\"><div id=\"x\" style=\"position: absolute; left: 100px; top: 100px; width: 800px; height: 100px; background: #000; transform: scaleX(0.25); transform-origin: left; animation: {how}\"></div></scene></film>")).unwrap();
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", at]);
        assert_eq!(code, 0, "{text}");
        text.lines().find(|l| l.contains("#x")).unwrap().to_string()
    };
    for how in ["NAME 1s 2s forwards", "NAME 1s 2s both", "NAME 1s 2s", "var(--m) 1s 2s forwards", "NAME 0.5s 0.2s, NAME 1s 2s linear forwards"] {
        for at in ["1", "2.5", "3.8"] {
            let line = |name: &str| wide(name, &how.replace("NAME", name), &format!("film {{ --m: {name} }}"), at);
            assert_eq!(line("grow"), line("mine"), "{how} at {at}");
            assert_eq!(line("leave"), line("mine"), "{how} at {at}");
        }
    }
    assert!(wide("grow", "grow 1s 2s forwards", "", "3.8").contains("800×100"));
    std::fs::write(&f, "<film width=\"400\" height=\"400\" fps=\"30\"><style>film { background: #fff } @keyframes leave { from { transform: translateX(0px) } to { transform: translateX(90px) } } @keyframes rise { from { transform: translateX(0px) } to { transform: translateX(90px) } }</style><scene duration=\"4s\"><div id=\"x\" at=\"0.5s\" until=\"3s\" style=\"position: absolute; left: 100px; top: 100px; width: 100px; height: 100px; background: #000\"></div></scene></film>").unwrap();
    let last = run(&["facts", f.to_str().unwrap(), "--at", "3.5"]).1;
    let still = run(&["facts", f.to_str().unwrap(), "--at", "2"]).1;
    assert!(!last.contains("#x") && still.contains("#x  x 100  y 100"), "at and until keep the ready movements: {still}\n{last}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_path_takes_pixels_and_commas_and_a_pointer_lands_with_its_tip() {
    let d = temp("tip");
    let f = d.join("film.html");
    let film = |thing: &str| std::fs::write(&f, format!("<film width=\"1000\" height=\"1000\" fps=\"30\"><style>film {{ background: #fff }} #p {{ position: absolute; left: 0px; top: 0px; width: 100px; height: 100px }}</style><scene duration=\"3s\"><div id=\"box\" style=\"position: absolute; left: 400px; top: 400px; width: 200px; height: 200px; background: #cde\"></div>{thing}</scene></film>")).unwrap();
    let place = |thing: &str| {
        film(thing);
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", "2.5"]);
        assert_eq!(code, 0, "{thing}: {text}");
        let line = text.lines().find(|l| l.contains("#p")).unwrap().to_string();
        let n = |k: &str| line.split(&format!(" {k} ")).nth(1).unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
        (n("x"), n("y"))
    };
    let dot = |more: &str| place(&format!("<div id=\"p\" {more} time=\"1s\" style=\"background: #000\"></div>"));
    let old = dot("path=\"10%,10% #box\"");
    assert_eq!(old, (450.0, 450.0));
    for same in ["path=\"100px,100px #box\"", "path=\"100px 100px, #box\"", "path=\"10%,10%, #box\"", "path=\"10% 100px,#box\"", "path=\"100px 100px, 500px 500px\""] {
        assert_eq!(dot(same), old, "{same}");
    }
    assert_eq!(dot("tip path=\"10%,10% #box\""), (512.0, 516.0));
    assert_eq!(dot("tip=\"50% 0%\" path=\"10%,10% #box\""), (462.0, 516.0));
    assert_eq!(dot("tip=\"20px 10px\" path=\"10%,10% 300px,300px\""), (280.0, 290.0));
    film("<icon id=\"p\" name=\"mouse-pointer-2\" path=\"10%,10% 300px,300px\" time=\"1s\"/>");
    let png = d.join("p.png");
    assert_eq!(run(&["still", f.to_str().unwrap(), "--at", "2.5", "-o", png.to_str().unwrap(), "--big"]).0, 0);
    let p = image::open(&png).unwrap().to_rgb8();
    let dark = |x0: u32, x1: u32, y0: u32, y1: u32| (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|(x, y)| p.get_pixel(*x, *y).0[0] < 90).count();
    assert!(dark(294, 312, 294, 312) > 20 && dark(200, 290, 200, 390) == 0 && dark(300, 390, 300, 390) > 200, "the point of the arrow is at 300,300");
    for (bad, says) in [("path=\"100px #box\"", "\"100px\" has no second number"), ("path=\"100 100, #box\"", "\"100\" is not a stop"), ("tip=\"left\" path=\"here #box\"", "tip=\"left\" is not a point"), ("tip turn path=\"here #box\"", "tip and turn do not go together")] {
        film(&format!("<div id=\"p\" {bad}>a</div>"));
        let (code, text) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 1 && text.contains(says), "{bad}: {text}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn fewer_threads_draw_the_same_film() {
    let d = temp("threads");
    let make = |name: &str, more: &[&str]| {
        let home = d.join(name);
        std::fs::create_dir_all(&home).unwrap();
        let (f, png) = (home.join("f.html"), home.join("a.png"));
        std::fs::write(&f, FILM).unwrap();
        let text = run(&[&["check", f.to_str().unwrap()], more].concat());
        assert_eq!(text.0, 0, "{}", text.1);
        assert_eq!(run(&[&["look", f.to_str().unwrap(), "-o", png.to_str().unwrap()], more].concat()).0, 0);
        assert_eq!(run(&[&["render", f.to_str().unwrap(), "-o", home.join("f.mp4").to_str().unwrap()], more].concat()).0, 0);
        (std::fs::read(png).unwrap(), std::fs::read(home.join("f.mp4")).unwrap())
    };
    let one = make("one", &["--threads", "1"]);
    assert!(one == make("three", &["--threads=3"]) && one == make("all", &[]));
    let f = d.join("one/f.html");
    for bad in ["0", "many"] {
        let (code, text) = run(&["check", f.to_str().unwrap(), "--threads", bad]);
        assert!(code != 0 && text.contains("--threads needs a whole number"), "{text}");
    }
    assert!(run(&["render", "--help"]).1.contains("--threads 2"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_formula_takes_words_and_its_error_names_the_line() {
    let d = temp("words-formula");
    let f = d.join("f.html");
    let film = |v: &str| std::fs::write(&f, format!("<film width=\"400\" height=\"400\" fps=\"10\"><style>film {{ background: #fff }}</style>\n<scene duration=\"2s\" style=\"padding: 0px\">\n<svg viewBox=\"0 0 400 400\" style=\"width: 400px\"><rect x=\"10\" y=\"10\" width=\"{{{v}}}\" height=\"80\"/></svg></scene></film>")).unwrap();
    film("t > 0.7 and not t > 1.5 ? 120 : 60");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    film("t > 0.7 plus 3");
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("can't be read at \"plus 3\" (line 3)"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_object_tells_which_way_it_faces() {
    let told = |name: &str| run(&["things", "3d", name]).1;
    assert!(told("brick-oven").contains("Front +z: it faces the camera at turn 0. On a path"), "{}", told("brick-oven"));
    assert!(told("food-truck").contains("Front +x: its nose points to the right"), "{}", told("food-truck"));
    assert!(told("drone").contains("Front +z: it faces the camera at turn 0, and this side leads"), "{}", told("drone"));
}

#[test]
fn only_the_words_out_of_order_are_named_against_the_brief() {
    let d = temp("briefrow");
    let (f, b) = (d.join("film.html"), d.join("brief.md"));
    std::fs::write(&b, "# Brief\n\n- **On-screen words, in order:** \"Rosehip Bakery\" / \"Sourdough\" / \"Our first sourdough class\" / \"Saturday\"\n").unwrap();
    let film = |rows: &[(&str, f64)]| {
        let all: String = rows.iter().map(|(w, t)| format!("<h1 at=\"{t}s\" until=\"{}s\" style=\"position: absolute; left: 60px; top: 60px; font-size: 60px\">{w}</h1>", t + 1.9)).collect();
        std::fs::write(&f, format!("<film width=\"1000\" height=\"400\"><style>film {{ background: #fff }}</style><scene duration=\"9s\" style=\"padding: 0px\">{all}</scene></film>")).unwrap();
        run(&["brief", b.to_str().unwrap(), f.to_str().unwrap()]).1
    };
    let late = film(&[("Sourdough", 0.0), ("Our first sourdough class", 2.0), ("Saturday", 4.0), ("Rosehip Bakery", 6.0)]);
    let said: Vec<&str> = late.lines().filter(|l| l.contains("the brief puts it")).collect();
    assert!(said.len() == 1 && said[0].contains("\"Rosehip Bakery\"") && said[0].contains("before \"Sourdough\""), "{late}");
    let right = film(&[("Rosehip Bakery", 0.0), ("Sourdough", 2.0), ("Our first sourdough class", 4.0), ("Saturday", 6.0)]);
    assert!(!right.contains("the brief puts it"), "{right}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_pointer_that_rests_on_a_word_is_judged_by_one_rule() {
    let d = temp("rests");
    let f = d.join("film.html");
    let check = |tip: &str| {
        std::fs::write(&f, format!("<film width=\"1000\" height=\"600\"><style>film {{ background: #fff }} #p {{ position: absolute; left: 0px; top: 0px; width: 120px; height: 120px }}</style><scene duration=\"6s\" style=\"padding: 0px\"><p id=\"word\" style=\"position: absolute; left: 430px; top: 260px; font-size: 56px\">Order</p><svg id=\"p\" viewBox=\"0 0 24 24\" {tip} path=\"900px,560px #word\" time=\"1s\" at=\"2s\"><path d=\"M4 4 L20 11 L12.5 13 L10 20 Z\" fill=\"#102a30\"/></svg></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1
    };
    let middle = check("");
    assert!(middle.lines().any(|l| l.contains("covered") && l.contains("#word") && l.contains("Write tip on it")), "{middle}");
    let point = check("tip=\"0% 0%\"");
    assert!(!point.contains("Write tip on it"), "{point}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn look_says_when_the_picture_on_the_disk_is_an_old_one() {
    let d = temp("oldlook");
    let (f, png) = (d.join("film.html"), d.join("look.png"));
    let look = || run(&["look", f.to_str().unwrap(), "-o", png.to_str().unwrap()]);
    std::fs::write(&f, FILM.replace("<scene", "<scene enter=\"nonsense\"")).unwrap();
    let (_, text) = look();
    assert!(!text.contains("from a run before"), "{text}");
    std::fs::write(&f, FILM).unwrap();
    assert_eq!(look().0, 0);
    std::fs::write(&f, FILM.replace("<scene", "<scene enter=\"nonsense\"")).unwrap();
    let (code, text) = look();
    assert!(code == 1 && text.contains("No picture was drawn") && text.contains("is from a run before this one"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn keyframes_fill_a_bar_with_width_and_height() {
    let d = temp("fill");
    let f = d.join("film.html");
    let film = |css: &str, body: &str| std::fs::write(&f, format!("<film width=\"1000\" height=\"600\" fps=\"30\"><style>film {{ background: #fff }} #track {{ position: absolute; left: 100px; top: 100px; width: 800px; height: 40px }} #bar {{ height: 40px; background: #c33 }} {css}</style><scene duration=\"4s\" style=\"padding: 0px\">{body}</scene></film>")).unwrap();
    let size = |t: &str, id: &str| {
        let (code, text) = run(&["facts", f.to_str().unwrap(), "--at", t]);
        assert_eq!(code, 0, "{text}");
        let line = text.lines().find(|l| l.contains(id)).unwrap_or_else(|| panic!("{id} at {t}: {text}")).to_string();
        let (w, h) = line.split_whitespace().find_map(|w| w.split_once('×').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))).unwrap();
        (w, h)
    };
    let bar = "<div id=\"track\"><div id=\"bar\"></div></div>";
    film("@keyframes fill { from { width: 0px } to { width: 100% } } #bar { width: 100%; animation: fill 2s linear 1s both }", bar);
    let half = size("2", "#bar").0;
    assert!((half - 400.0).abs() < 30.0, "{half}");
    assert_eq!(size("3.5", "#bar"), (800.0, 40.0));
    film("@keyframes tall { to { height: 200px } } #bar { width: 300px; animation: tall 1s linear 1s forwards }", bar);
    assert_eq!(size("0.5", "#bar"), (300.0, 40.0));
    assert_eq!(size("3", "#bar"), (300.0, 200.0));
    film("@keyframes fill { from { width: 20px } to { width: 50% } } #bar { width: 100%; animation: fill 1s linear 1s both }", bar);
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 1 && text.contains("goes from 20px to 50%") && text.contains("same unit"), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_sheet_takes_in_the_click() {
    let d = temp("clicksheet");
    let f = d.join("film.html");
    std::fs::write(&f, r##"<film width="640" height="360" fps="10"><style>film { background: #fff }</style><scene duration="12s"><div id="go" style="position: absolute; left: 400px; top: 200px; width: 120px; height: 60px; background: #c33"></div><icon name="mouse-pointer-2" style="position: absolute; left: 0px; top: 0px; width: 40px; height: 40px" path="10%,10% #go" time="1.2s" at="4.5s"/></scene></film>"##).unwrap();
    let out = d.join("film.mp4");
    let (code, text) = run(&["render", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(code, 0, "{text}");
    let line = text.lines().find(|l| l.starts_with("The sheet shows")).unwrap();
    assert!(line.contains(" 5.8 "), "{line}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_message_names_a_thing_by_what_sets_it_apart() {
    let d = temp("apart");
    let f = d.join("film.html");
    std::fs::write(&f, r##"<film width="1000" height="600">
<style>film { background: #fff } .abs { position: absolute } .box { width: 90px; height: 90px; background: #c33 }</style>
<scene duration="3s" style="padding: 0px">
<h1 class="abs title" style="left: 60px; top: 60px; font-size: 70px">Sold out</h1>
<div class="abs box" style="left: 60px; top: 300px"></div>
<div class="abs box" style="left: 300px; top: 300px"></div>
</scene></film>"##).unwrap();
    let (_, text) = run(&["facts", f.to_str().unwrap(), "--at", "1"]);
    assert!(text.contains(".title \"Sold out\"") && text.contains(".abs (line 5)") && text.contains(".abs (line 6)") && !text.contains(".abs \""), "{text}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn facts_tell_a_headline_that_ends_on_one_word() {
    let d = temp("lonely");
    let f = d.join("film.html");
    let facts = |words: &str| {
        std::fs::write(&f, format!("<film width=\"1000\" height=\"600\"><style>film {{ background: #fff }}</style><scene duration=\"3s\" style=\"padding: 0px\"><h1 id=\"h\" style=\"position: absolute; left: 60px; top: 60px; width: 620px; font-size: 80px\">{words}</h1></scene></film>")).unwrap();
        run(&["facts", f.to_str().unwrap(), "--at", "1"]).1
    };
    let one = facts("Never run out<br>again");
    assert!(one.contains("its last line is the single word \"again\"") && one.contains("fit=\"1\" sets it on one line"), "{one}");
    assert!(!facts("Never run<br>out again").contains("single word"));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn music_that_fits_every_word_comes_first() {
    let (code, text) = run(&["music", "gentle", "piano"]);
    let first = text.lines().next().unwrap();
    assert!(code == 0 && first.contains("piano") && (first.contains("gentle") || first.contains("calm")), "{text}");
    let (_, text) = run(&["music", "calm", "modern"]);
    assert!(text.starts_with("No piece is all of this: calm, modern. Nearest: ") && text.lines().nth(2).unwrap().contains("calm"), "{text}");
    assert!(text.lines().next().unwrap().contains(" is modern"), "{text}");
}

#[test]
fn the_line_of_an_ending_can_take_the_font_of_the_film() {
    let d = temp("endfont");
    let f = d.join("film.html");
    let draw = |font: &str| {
        std::fs::write(&f, format!("<film width=\"600\" height=\"600\"><style>film {{ background: #fff; font-family: Inter }}</style><scene duration=\"3s\"><ending name=\"Harbor\" line=\"Update today\" icon=\"anchor\" {font}></ending></scene></film>")).unwrap();
        let png = d.join("a.png");
        let (code, text) = run(&["still", f.to_str().unwrap(), "--at", "2", "-o", png.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        std::fs::read(&png).unwrap()
    };
    let (old, film, named) = (draw(""), draw("font=\"film\""), draw("font=\"Inter\""));
    assert!(old != film && film == named);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn rows_of_a_list_may_be_smaller_than_a_line_that_stands_alone() {
    let d = temp("rows");
    let f = d.join("film.html");
    let small = |body: &str| {
        std::fs::write(&f, format!("<film width=\"1920\" height=\"1080\"><style>film {{ background: #fff }} .win {{ position: absolute; left: 200px; top: 100px; width: 1200px }} .row {{ display: flex; gap: 60px; height: 90px }} .row p {{ font-size: 40px }}</style><scene duration=\"6s\" style=\"padding: 0px\"><div class=\"win\">{body}</div></scene><scene duration=\"3s\"><h1>End</h1></scene></film>")).unwrap();
        run(&["check", f.to_str().unwrap()]).1.lines().filter(|l| l.contains(" too-small ")).count()
    };
    let row = |a: &str, b: &str| format!("<div class=\"row\"><p>{a}</p><p>{b}</p></div>");
    let three = row("Oat milk", "12 days") + &row("Coffee beans", "3 days") + &row("Paper cups", "18 days");
    assert_eq!(small(&three), 0);
    let swap = three.replace("<p>3 days</p>", "<p until=\"2s\">3 days</p><p at=\"2s\">30 days</p>");
    assert_eq!(small(&swap), 0);
    assert!(small(&(row("Oat milk", "12 days") + &row("Coffee beans", "3 days"))) > 0);
    assert!(small(&three.replace("40px", "30px").replace("<p>", "<p style=\"font-size: 30px\">")) > 0);
    assert!(small("<p style=\"font-size: 40px\">Never run out again</p>") > 0);
    assert!(small("<h2 style=\"font-size: 40px\">Never run</h2><h2 style=\"font-size: 40px\">out of</h2><h2 style=\"font-size: 40px\">oat milk</h2>") > 0);
    assert!(small(&(row("Oat milk that lasts all week", "12 days") + &row("Coffee beans from the hill", "3 days") + &row("Paper cups with a lid", "18 days"))) > 0);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_reads_further_only_when_a_film_has_few_scenes() {
    let d = temp("few-scenes");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    let start = |more: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Lumo</title></head><body><main><h1>Lumo</h1><p>Lumo is a small reading lamp.</p>{more}<div><p>Good evenings need a quiet place with a window that looks out over the garden.</p><p>Old houses have small rooms where the light of one candle was enough for everyone.</p><p>Winter nights are long in the north where the sun sets in the early afternoon.</p><p>Many people sleep better in a dark room.</p><p>Lumo includes a careful timer for every room.</p><p>Lumo is wonderfully quiet and has a switch on the side of its long and heavy foot.</p><p>Lumo is free only today and has a switch on the side of its long and heavy foot.</p></div><div><h4>Latest release</h4><span>3.2.1</span> <a href=\"/n\">Release Notes</a> <time>(2026-12-07)</time></div></main></body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        said.lines().find_map(|l| l.strip_prefix("  reasons: ")).unwrap_or("none").to_string()
    };
    let few = start("");
    assert!(few.contains("\"Lumo includes a careful timer for every room.\"") && few.contains("\"Lumo is wonderfully quiet\"") && few.contains("\"Latest release 3.2.1\""), "{few}");
    assert!(!few.contains("free") && !few.contains("dark room"), "{few}");
    let film = std::fs::read_to_string(&out).unwrap();
    assert!(film.contains("\"date\":\"2026-12-07\""), "{film}");
    let full = start("<h2>Bright mornings without an alarm</h2><h2>Warm evenings for tired eyes</h2><h2>Runs a whole week on one charge</h2>");
    assert!(!full.contains("careful timer") && !full.contains("quiet") && !full.contains("3.2.1"), "{full}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_leaves_out_lines_that_do_not_stand_alone() {
    let d = temp("stands-alone");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    let start = |head: &str, body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Lumo</title>{head}</head><body>{body}</body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        (said, std::fs::read_to_string(&out).unwrap())
    };
    let (_, film) = start("<meta name=\"description\" content=\"Lumo Ã© uma pequena luz para a leitura.\">", "<main><h1>Luz para ler</h1><p>Fazemos tudo em Lisboa.</p></main>");
    assert!(film.contains("Lumo é uma pequena luz para a leitura.") && !film.contains("Ã"), "{film}");
    let (_, film) = start("<meta name=\"description\" content=\"lamps, light, reading, night, bed, quiet\">", "<main><h1>Light that follows the day</h1><div>Lumo stands with Ukraine!</div><h2>Dass die Lampe leuchtet!</h2><h2>Come to this event with a friend</h2></main>");
    assert!(film.contains("promise: \"Light that follows the day\"") && ["quiet", "Ukraine", "Dass", "event"].iter().all(|w| !film.split("<script>").nth(1).unwrap().split("const").next().unwrap().contains(w)), "{film}");
    let (said, film) = start("<meta name=\"description\" content=\"The tenth Lumo Festival is 30 July - 6 August 2027, bringing light to the town by the sea and music to every street.\">", "<nav><ul><li><a href=\"/a\">About us</a></li><li><a href=\"/g\">10 Year Lamp Guarantee</a></li></ul></nav><main><h1>Light that follows the day</h1><p>Come and sing with us by the sea.</p></main>");
    assert!(said.replace('\u{a0}', " ").contains("promise \"The tenth Lumo Festival is 30 July - 6 August 2027\"") && said.contains("Check the promise") && film.contains("10 Year Lamp Guarantee") && !film.contains("About us"), "{said}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn start_reads_the_page_of_an_everyday_business() {
    let d = temp("everyday-business");
    let (f, out) = (d.join("page.html"), d.join("film.html"));
    for (n, c) in [("bread", [200u8, 150, 90]), ("guest", [90, 90, 90])] {
        image::RgbImage::from_fn(900, 600, |x, y| image::Rgb(c.map(|v| v.wrapping_add(((x * 7 + y * 13) % 90) as u8)))).save(d.join(format!("{n}.png"))).unwrap();
    }
    let start = |head: &str, body: &str| {
        let _ = std::fs::remove_file(&out);
        std::fs::write(&f, format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\">{head}<link rel=\"canonical\" href=\"https://www.brotfuerlumo.example/\"></head><body>{body}</body></html>")).unwrap();
        let (code, said) = run(&["start", f.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let film = std::fs::read_to_string(&out).unwrap();
        (said, film.split("\n  };").next().unwrap().to_string())
    };
    let flag = "<svg class=\"icon-flag\" viewBox=\"0 0 60 40\"><rect width=\"20\" height=\"40\" fill=\"#0055a4\"/><rect x=\"40\" width=\"20\" height=\"40\" fill=\"#ef4135\"/></svg>";
    let (said, page) = start(
        "<title>Brot für Lumo | Cakes &amp;amp; bread from our own oven</title><meta property=\"og:site_name\" content=\"brotfuerlumo.example\">",
        &format!("<header><a href=\"/\"><div class=\"lang-wrap\">{flag}</div></a></header><main><img src=\"bread.png\"><h2>We're open by appointment only.</h2><h2>Book a table today!</h2><h2>Baked by hand each morning</h2><h3>£1bn of flour</h3><div class=\"testimonial\"><p>The staff are warm and kind to all of us.</p><img src=\"guest.png\"></div><h3>Newsletter</h3><p>Never miss a warm crumb again.</p></main>"),
    );
    assert!(page.contains("name: \"Brot für Lumo\"") && page.contains("Cakes & bread from our own oven") && page.contains("logo: null") && page.contains("price: null"), "{page}");
    assert!(page.contains("Baked by hand each morning") && page.contains("bread.png"), "{page}");
    for w in ["appointment", "Book a table", "staff", "guest.png", "crumb", "amp;"] {
        assert!(!page.contains(w), "{w}: {page}");
    }
    assert!(!said.contains("logo.svg"), "{said}");
    for (n, w) in [("oven", 1200u32), ("oven-small", 600)] {
        image::RgbImage::from_fn(w, w * 2 / 3, |x, y| image::Rgb([(x * 200 / w) as u8, (y * 300 / w) as u8, if x * 3 > w { 160 } else { 40 }])).save(d.join(format!("{n}.png"))).unwrap();
    }
    let (_, page) = start("<title>Brot für Lumo</title>", "<main><h1>Bread from our own oven</h1><img src=\"oven-small.png\"><h2>Baked by hand each morning</h2><img src=\"oven.png\"><a class=\"btn\" href=\"/b\">Buy here</a></main>");
    assert!(page.contains("oven.png") && !page.contains("oven-small.png") && page.contains("button: null"), "{page}");
    let (said, page) = start("<title>Lumo Law</title>", "<main><h1>We stand beside you in court</h1><div><img src=\"oven.png\" alt=\"Anna Example\"><h3>Anna's story</h3><p>Anna died in 2020 but wanted to tell her story.</p></div><div><img src=\"bread.png\"><h3>Meet the people who answer your call</h3></div></main>");
    assert!(!page.contains("oven.png") && page.contains("bread.png") && !page.contains("Anna") && said.contains("beside a sad story") && said.contains("1 picture used: bread.png."), "{said}{page}");
    let (said, page) = start("<title>Lumo Oven</title>", "<main><h1>Bread from our own oven</h1><img src=\"oven.png\"><h2>News and announcements about Lumo Oven</h2><img src=\"bread.png\"></main>");
    assert!(page.contains("close_picture: {") && !page.contains("announcements") && ["2 pictures used: ", "oven.png", "bread.png"].iter().all(|w| said.contains(w)), "{said}{page}");
    image::RgbImage::from_fn(900, 600, |x, _| image::Rgb([0, 40, 120 + (x / 9) as u8])).save(d.join("blue.png")).unwrap();
    let (said, page) = start("<title>Lumo School of Art</title><meta property=\"og:site_name\" content=\"lsa\">", "<main><h1>Learn to draw by lamp light</h1><p>Image: Lamp Show 2026.</p><h2>Welcome to our new website</h2><img src=\"oven.png\" alt=\"Video thumbnail: how we bake\"><h2>Study with people who make things</h2><img src=\"blue.png\"><a class=\"btn\" href=\"/t\">Order hotline</a></main>");
    assert!(page.contains("name: \"Lumo School of Art\"") && page.contains("picture: null") && page.contains("button: null") && !page.contains("Image:") && !page.contains("website"), "{page}");
    assert!(["left out: ", "(a caption)", "about the website)", "play sign)", "shows no thing)"].iter().all(|w| said.contains(w)), "{said}");
    let (said, page) = start("<title>Lumo Boats</title>", "<main><h1>Boat care without the guesswork</h1><p>Lumo keeps small boats in good repair all year round.</p><h2>News</h2><article><p>12 November 2026</p><h3>The winter checklist is out now</h3></article><article><time>3 December 2026</time><h3>Our second workshop opens in Hull</h3></article><p>5 December 2026</p><h2>Prices stay the same next year</h2><p>Every plan keeps its price.</p></main>");
    assert!(page.contains("when: null") && !page.contains("5 December 2026") && said.contains("\"5 December 2026\" (a date that belongs to nothing on the page)"), "{said}{page}");
    let (said, page) = start("<title>Lumo Fair</title><meta name=\"description\" content=\"The third Lumo Fair is 3 - 5 May 2027, with music by the sea and light in every street of the old town.\">", "<main><h1>Come and sing with us by the sea</h1><p>Everyone who loves old songs is at home here.</p></main>");
    assert!(page.contains("promise: \"The third Lumo Fair is 3") && page.contains("when: null"), "{said}{page}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_web_film_takes_its_layout_from_what_a_line_says() {
    let d = temp("looks");
    let f = d.join("film.html");
    let film = |reasons: &str, more: &str| {
        let page = format!(r##"{{ name: "Lumo", promise: "Light that follows the day", reasons: [{reasons}], host: "lumo.com", colours: ["#0b7a5e", "#ff6a3d"], font: "Bricolage Grotesque", weight: 800 {more} }}"##);
        std::fs::write(&f, include_str!("../assets/site.html").replace("__PAGE__", &page)).unwrap();
        let (code, said) = run(&["check", f.to_str().unwrap()]);
        assert!(code == 0 && said.contains(" 0 errors"), "{reasons}: {said}");
        let (code, said) = run(&["read", f.to_str().unwrap()]);
        assert!(code == 0 && said.contains("Every line can be read"), "{said}");
        said.lines().filter_map(|l| l.split('"').nth(1)).collect::<Vec<_>>().join(" ")
    };
    let days = film(r#"{ kind: "date", words: "The shop opens", date: "20 June 2027" }, { kind: "figure", words: "10 year guarantee", figure: "10", unit: "year", label: "guarantee" }, { kind: "list", words: "Small. Warm. Quiet.", items: ["Small.", "Warm.", "Quiet."] }"#, "");
    for w in ["June", "20", "The shop opens", "10 year guarantee", "Small. Warm. Quiet."] {
        assert!(days.contains(w), "{w}: {days}");
    }
    let quote = film(r#"{ kind: "quote", words: "The best lamp of the year", by: "The Guardian" }, { kind: "claim", words: "Made to last" }, { kind: "claim", words: "Made by hand" }"#, "");
    assert!(quote.contains("The Guardian") && quote.contains("Made to last") && quote.contains("Made by hand"), "{quote}");
    let lost = film(r#"{ kind: "list", words: "Every lamp is small, warm and quiet", items: ["warm", "quiet"] }, { kind: "date", words: "Open house", date: "Summer 2027" }, { words: "A line without a kind" }"#, r#", command: "lumo on", answer: ["the light is on"], price: "$49", price_words: "One lamp""#);
    for w in ["Every lamp is small, warm and quiet", "Open house Summer 2027", "without", "A line", "a kind", "$49", "One lamp"] {
        assert!(lost.contains(w), "{w}: {lost}");
    }
    image::RgbImage::from_fn(900, 400, |x, y| image::Rgb(if (x / 60 + y / 60) % 2 == 0 { [30, 40, 120] } else { [250, 210, 60] })).save(d.join("banner.png")).unwrap();
    film(r#"{ kind: "photo", words: "A map of every lamp", picture: { src: "banner.png", w: 900, h: 400, whole: true } }"#, r#", picture: { src: "banner.png", w: 900, h: 400, whole: true }, close_picture: { src: "banner.png", w: 900, h: 400, whole: true }, button: "See the map""#);
    let page = std::fs::read_to_string(&f).unwrap();
    assert!(!page.contains("enter=\"open\""), "no scene opens as a circle over words that are being read");
    film(r#"{ kind: "claim", words: "Made to last" }"#, "");
    let long = std::fs::read_to_string(&f).unwrap().replace("Light that follows the day", "A state-of-the-art open-source lamp for hard-to-light rooms");
    std::fs::write(&f, long).unwrap();
    let (code, said) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && said.contains(" 0 errors"), "{said}");
    let (_, said) = run(&["read", f.to_str().unwrap()]);
    let all = said.lines().filter_map(|l| l.split('"').nth(1)).collect::<Vec<_>>().join(" ");
    for w in ["state-", "open-", "lamp", "hard-", "rooms"] {
        assert!(all.contains(w), "{w}: {all}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_light_that_goes_on_is_measured_and_one_that_is_lost_is_named() {
    let d = temp("lightson");
    let f = d.join("a.html");
    let say = |command: &str, world: &str, power: &str| {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"30\"><scene duration=\"3s\" style=\"padding: 0px\"><world light=\"{world}\" camera=\"0 3 6\" look=\"0 0.4 0\" style=\"position: absolute; inset: 0px\"><mesh shape=\"plane\" size=\"30 1 30\" color=\"#8a7a66\"/><mesh shape=\"box\" size=\"1 1 1\" pos=\"0 0.5 0\" color=\"#c8714a\" turn=\"0 {{t*20}} 0\"/><group id=\"lamp\"><light pos=\"1 2.4 1\" to=\"0 0 0\" cone=\"60\" color=\"#ffd08a\" power=\"{{{power}*ramp(t, 1, 1.4)}}\"/></group></world></scene></film>")).unwrap();
        let (_, out, more) = drawn_by("processor", &[command, f.to_str().unwrap()]);
        out + &more
    };
    let seen = say("facts", "night", "5");
    assert!(seen.contains("A light goes on") && seen.contains("#lamp at 1.4 s"), "{seen}");
    let lost = say("facts", "day", "0.02");
    assert!(lost.contains("hardly seen") && lost.contains("three times as strong"), "{lost}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_draft_with_a_lamp_is_dark_around_it_and_shines_on_what_the_brief_names() {
    let d = temp("lampdraft");
    let draft = |what: &str| {
        std::fs::write(d.join("brief.md"), format!("# Lumen\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Light it\" / \"Lumen\"\n- **Colours:** Ink (#1D2A44), brass (#C9A24B), white (#FFF3DC)\n- **What is seen and moves:** A real 3D scene. {what}\n")).unwrap();
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", d.join("a.html").to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let text = std::fs::read_to_string(d.join("a.html")).unwrap();
        std::fs::remove_file(d.join("a.html")).unwrap();
        text
    };
    let desk = draft("A desk lamp stands on a desk in a dim room. It switches on and its light falls on an open book. The arm bends once more to light a cup.");
    assert!(desk.contains("sunlight=\"#7d92c8\"") && desk.contains("*light_on") && desk.contains("*bend}"), "{desk}");
    let day = draft("On a sunny street a scooter rolls along. Its headlight switches on.");
    assert!(day.contains("light=\"day\"") && day.contains("beam=\"0\"") && !day.contains("scooter-glow") && !day.contains("scooter-edge"), "{day}");
    let evening = draft("A scooter rolls along a street. Its headlight switches on.");
    assert!(evening.contains("light=\"night\"") && evening.contains("beam=\"0.3\"") && evening.contains("scooter-glow") && evening.contains("scooter-edge"), "{evening}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_draft_names_the_rain_it_does_not_show_and_its_recipe_works() {
    let d = temp("rainnamed");
    let draft = |what: &str| {
        std::fs::write(d.join("brief.md"), format!("# Lumen\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Ride dry\" / \"Lumen\"\n- **Colours:** Ink (#1D2A44), brass (#C9A24B), white (#FFF3DC)\n- **What is seen and moves:** A real 3D scene. {what}\n")).unwrap();
        let _ = std::fs::remove_file(d.join("a.html"));
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", d.join("a.html").to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        said
    };
    let dry = draft("After the rain a scooter rolls along a street.");
    assert!(!dry.contains("falling rain"), "{dry}");
    let said = draft("A scooter rolls along a street while rain falls.");
    let recipe = said.lines().find(|l| l.contains("not in the draft: falling rain (the ground is wet")).and_then(|l| Some(&l[l.find("<group id=\"rain\"")?..])).expect(&said);
    let film = std::fs::read_to_string(d.join("a.html")).unwrap();
    assert!(!film.contains("id=\"rain\""));
    let goes = film.split("id=\"scooter\" pos=\"").nth(1).unwrap().split('"').next().unwrap();
    assert!(goes.contains("ride") && recipe.contains(&format!("pos=\"{goes}\"")), "{recipe}");
    std::fs::write(d.join("b.html"), film.replacen("    <shot ", &format!("    {recipe}\n    <shot "), 1)).unwrap();
    let (code, said) = run(&["check", d.join("b.html").to_str().unwrap()]);
    assert_eq!(code, 0, "{said}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_draft_puts_up_what_the_brief_means_and_no_second_thing_beside_it() {
    let d = temp("roles");
    let draft = |what: &str| {
        std::fs::write(d.join("brief.md"), format!("# Lumen\n- **Shape:** Square (1080x1080). **Length:** 8 seconds.\n- **On-screen words, in order:** \"Look here\" / \"Lumen\"\n- **Colours:** Red (#D8432F), cream (#F7F1E3), ink (#1F2530)\n- **What is seen and moves:** {what}\n")).unwrap();
        let _ = std::fs::remove_file(d.join("a.html"));
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", d.join("a.html").to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        std::fs::read_to_string(d.join("a.html")).unwrap()
    };
    let n = |film: &str, kind: &str| film.matches(&format!("<thing name=\"{kind}\"")).count();
    let scent = draft("A real 3D scene. A perfume bottle turns slowly on a round stage.");
    assert!(n(&scent, "perfume") == 1 && n(&scent, "bottle") == 0, "{scent}");
    let ears = draft("A real 3D scene. A pair of headphones lies on a desk by day and turns slowly.");
    assert_eq!(n(&ears, "headphones"), 1, "{ears}");
    let two = draft("A real 3D scene. Two headphones lie on a desk by day and turn slowly.");
    assert_eq!(n(&two, "headphones"), 2, "{two}");
    let street = draft("A real 3D scene. On a sunny day a red bicycle stands on a street of shops, its wheels turn slowly.");
    assert!(n(&street, "shop") == 0 && street.contains("<set name=\"street\""), "{street}");
    let beach = draft("A real 3D scene. A surfboard stands upright on a beach and turns slowly while waves roll in.");
    assert!(beach.contains("<set name=\"beach\"") && !beach.contains("ride_in"), "{beach}");
    let dark = draft("A real 3D scene. A wristwatch stands on a dark round stage and turns slowly.");
    assert!(dark.contains("light=\"studio\"") && dark.contains("color: #f7f1e3"), "{dark}");
    let surf = draft("A real 3D scene. A surfboard rides a wave to the beach and stands upright.");
    assert!(surf.contains("ride_in"), "{surf}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn no_draft_in_a_ready_place_looks_past_the_end_of_its_ground() {
    let d = temp("brink");
    let far = r##"<film width="640" height="640" fps="30"><scene id="a" duration="1s" style="padding:0px"><world light="day" camera="0 9 30" look="0 2 0" style="position:absolute; inset:0px"><set name="street"/><mesh id="box" shape="box" size="1" pos="0 0.5 0" color="#c33"/></world></scene></film>"##;
    std::fs::write(d.join("far.html"), far).unwrap();
    let (code, said) = run(&["facts", d.join("far.html").to_str().unwrap()]);
    assert!(code == 0 && said.contains("The ground ends") && said.contains("past the end of the ground"), "{said}");
    for (shape, what) in [
        ("Tall (1080x1920)", "A bicycle and a bench stand on a shopping street with a food truck."),
        ("Tall (1080x1920)", "A table with a candle stands on a rooftop terrace at night."),
        ("Wide (1920x1080)", "An armchair stands in a living room and a cup stands beside it on a table."),
        ("Square (1080x1080)", "A sneaker turns slowly on a round stage."),
        ("Tall (1080x1920)", "A deck chair and a beach ball stand on a beach."),
    ] {
        std::fs::write(d.join("brief.md"), format!("# Lumen\n- **Shape:** {shape}. **Length:** 8 seconds.\n- **On-screen words, in order:** \"Look here\" / \"Lumen\"\n- **Colours:** Red (#D8432F), cream (#F7F1E3), ink (#1F2530)\n- **What is seen and moves:** A real 3D scene. {what}\n")).unwrap();
        let _ = std::fs::remove_file(d.join("a.html"));
        let (code, said) = run(&["start", d.join("brief.md").to_str().unwrap(), "-o", d.join("a.html").to_str().unwrap()]);
        assert_eq!(code, 0, "{said}");
        let (code, said) = run(&["facts", d.join("a.html").to_str().unwrap()]);
        assert!(code == 0 && !said.contains("The ground ends"), "{what}: {said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn motion_counts_the_picture_where_a_script_draws_a_new_picture_each_frame() {
    let d = temp("redrawn");
    let f = d.join("f.html");
    let film = |body: &str| {
        std::fs::write(&f, format!("<film width=\"600\" height=\"600\" fps=\"30\"><scene id=\"s\" duration=\"4s\" style=\"padding: 0px; background: #ffffff\">{body}</scene></film>")).unwrap();
        let (code, text) = run(&["motion", f.to_str().unwrap()]);
        assert_eq!(code, 0, "{text}");
        text
    };
    let bars = |now: &str| film(&format!("<script>function bars(t) {{ const u = {now}, n = 1 + Math.round(u * 30 / 2) % 3; let s = \"\"; for (let i = 0; i < n; i++) s += `<rect x=\"${{20 + i * 90}}\" y=\"100\" width=\"70\" height=\"300\" fill=\"#224488\"/>`; return s + `<g opacity=\"${{(0.8 + 0.2 * Math.sin(u * 3)).toFixed(3)}}\"><text x=\"30\" y=\"560\" font-size=\"60\">Friday</text></g>`; }}</script><svg viewBox=\"0 0 600 600\" style=\"position: absolute; left: 0px; top: 0px; width: 600px; height: 600px\"><draw js=\"bars\"/></svg>"));
    let share = |t: &str| t.split("Something moves during ").nth(1).unwrap().split('%').next().unwrap().parse::<f64>().unwrap();
    let all = bars("t");
    assert!(share(&all) >= 97.0 && all.contains("No stretch of a second or more without movement") && !all.contains("almost nothing change"), "{all}");
    assert!(all.contains(" 0 things enter") && !all.contains("at once"), "what a script draws again did not enter: {all}");
    let half = bars("Math.min(t, 2)");
    assert!((share(&half) - 50.0).abs() <= 4.0 && half.contains("Nothing moves: 2.") && half.contains("a viewer sees almost nothing change (under 0.4% of the picture): 2.0–4.0 s"), "{half}");
    let (_, text) = run(&["motion", concat!(env!("CARGO_MANIFEST_DIR"), "/templates/event-invite/film.html")]);
    assert!(share(&text) >= 97.0 && !text.contains("\"Friday\"  appears at once"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn parts_shows_only_what_was_asked_for() {
    let (code, all) = run(&["parts"]);
    assert!(code == 0 && all.contains("<bars ") && all.contains("<ring "), "{all}");
    let (code, out) = run(&["parts", "bars"]);
    assert!(code == 0 && out.lines().count() == 1 && out.contains("<bars "), "{out}");
    let (code, out) = run(&["parts", "Bars", "ring", "bars"]);
    assert!(code == 0 && out.lines().count() == 2 && out.contains("<bars ") && out.contains("<ring "), "{out}");
    let (code, out) = run(&["parts", "bars", "nope"]);
    assert!(code == 2 && out.contains("no part is called \"nope\"") && out.contains("bars, levels") && !out.contains("<bars "), "{out}");
    let d = temp("onepart");
    let got = mcp(&d, &[serde_json::json!({"name": "library", "arguments": {"kind": "parts", "name": "ring"}})]);
    let answer = said(&got[0]);
    assert!(answer.contains("<ring ") && !answer.contains("<bars "), "{answer}");
}

#[test]
fn every_part_has_something_to_say_about_itself() {
    let names = ["solid", "burst", "meter", "funnel", "dial", "share", "goal", "swarm", "bars", "levels", "ring", "trend", "crowd", "steps", "ticks", "reorder", "chat", "price", "stars", "week", "phone", "browser", "backdrop", "ending", "row"];
    let (_, told) = run(&["parts", "nope"]);
    assert!(told.trim_end().ends_with(&names.join(", ")), "{told}");
    for name in names {
        let (code, said) = run(&["parts", name]);
        assert!(code == 0 && said.contains(&format!("<{name}")), "{name}: {said}");
    }
}

#[test]
fn a_tiny_haze_warns_that_it_hides_the_shot() {
    let d = temp("tiny-haze");
    let f = d.join("f.html");
    std::fs::write(&f, "<film width=\"1080\" height=\"1920\" fps=\"24\"><scene duration=\"2s\"><world light=\"day\" haze=\"0.01\" style=\"position:absolute;inset:0\"><mesh id=\"a\" shape=\"sphere\" pos=\"0 0.5 0\" color=\"#ff5a4a\"/><shot on=\"a\"/></world></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && text.contains("warning haze") && text.contains("haze=\"") && text.contains("distance"), "{code} {text}");
    std::fs::write(&f, "<film width=\"1080\" height=\"1920\" fps=\"24\"><scene duration=\"2s\"><world light=\"day\" haze=\"40\" style=\"position:absolute;inset:0\"><mesh id=\"a\" shape=\"sphere\" pos=\"0 0.5 0\" color=\"#ff5a4a\"/><shot on=\"a\"/></world></scene></film>").unwrap();
    let (code, text) = run(&["check", f.to_str().unwrap()]);
    assert!(code == 0 && !text.contains("warning haze"), "{code} {text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn haze_is_not_called_too_near_in_any_example_or_template() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut films: Vec<PathBuf> = std::fs::read_dir(root.join("examples")).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "html")).collect();
    films.extend(std::fs::read_dir(root.join("templates")).unwrap().flatten().map(|f| f.path().join("film.html")));
    films.retain(|f| std::fs::read_to_string(f).is_ok_and(|s| s.contains("<world")));
    assert!(films.len() > 5, "{films:?}");
    for f in films {
        let (_, text) = run(&["check", f.to_str().unwrap(), "--json"]);
        let v: serde_json::Value = serde_json::from_str(text.lines().find(|l| l.starts_with('{')).unwrap_or_else(|| panic!("{}: {text}", f.display()))).unwrap();
        assert!(v["problems"].as_array().unwrap_or_else(|| panic!("{v}")).iter().all(|p| p["code"] != "haze"), "{}: {text}", f.display());
    }
}
