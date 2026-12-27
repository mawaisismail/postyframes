mod common;

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn pf() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_postyframes"));
    c.env_remove("PF_TOKEN").env_remove("PF_TOKEN_FILE").env_remove("PF_ENCODER");
    c
}

fn run(args: &[&str]) -> (i32, String) {
    let o = pf().env("PF_TOKEN", TOKEN).args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

fn alone(args: &[&str]) -> (i32, String) {
    let o = pf().env("PF_DRAW", "processor").args(args).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("postyframes-farm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn film(d: &Path) -> PathBuf {
    let f = d.join("f.html");
    std::fs::create_dir_all(d.join("img")).unwrap();
    image::RgbImage::from_fn(200, 120, |x, y| image::Rgb([x as u8, y as u8 * 2, 90])).save(d.join("img/a b.png")).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/JetBrainsMono.ttf"), d.join("img/not-used.ttf")).unwrap();
    std::fs::write(&f, r##"<film width="320" height="568" fps="30" sound="auto"><style>film { background: #123; color: #fff } img { width: 200px; animation: drift 3s infinite }</style>
<scene id="a" duration="3s"><h1 id="t" style="animation: rise 0.5s">Hello {{who | you}}</h1><img src="img/a b.png"/></scene>
<scene id="b" duration="2s"><world light="soft"><mesh shape="torus" size="1.6" pos="0 0.8 0" turn="{t*60} 0 0" color="#e4572e"/></world></scene>
<scene id="c" duration="2.5s" enter="fade 0.4s"><h1 split="words" style="animation: rise 0.5s">See you soon</h1><sound name="ding" start="0.5s"/></scene></film>"##).unwrap();
    f
}

fn frames(f: &Path) -> String {
    let o = Command::new("ffmpeg").args(["-v", "error", "-i", s(f), "-f", "framemd5", "-"]).output().unwrap();
    let t = String::from_utf8(o.stdout).unwrap();
    assert!(t.lines().any(|l| l.starts_with("0,")) && t.lines().any(|l| l.starts_with("1,")), "no picture or no sound: {}", String::from_utf8_lossy(&o.stderr));
    t
}

struct Server(Child, String);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(d: &Path, name: &str, token: bool, more: &[&str]) -> Server {
    serve_by(pf(), d, name, token, more)
}

fn serve_by(mut c: Command, d: &Path, name: &str, token: bool, more: &[&str]) -> Server {
    if token {
        c.env("PF_TOKEN", TOKEN);
    }
    let mut run = c.env("PF_CORES", "2").args(["serve", "--listen", "127.0.0.1:0", "--folder", s(&d.join(name))]).args(more).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(run.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let at = line.split("127.0.0.1:").nth(1).unwrap_or_else(|| panic!("{line}")).split(|c: char| !c.is_ascii_digit()).next().unwrap();
    Server(run, format!("127.0.0.1:{at}"))
}

fn raw(at: &str, text: &str) -> String {
    let mut c = TcpStream::connect(at).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    c.write_all(text.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = c.read_to_string(&mut out);
    out
}

#[test]
fn a_packed_film_is_drawn_in_parts_that_share_nothing() {
    let d = temp("pack");
    let home = d.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let f = film(&home);
    let whole = d.join("whole.mp4");
    let (code, text) = alone(&["render", s(&f), "-o", s(&whole), "--set", "who=Ada"]);
    assert_eq!(code, 0, "{text}");
    let pack = d.join("film.pack");
    let (code, text) = run(&["pack", s(&f), "-o", s(&pack), "--set", "who=Ada"]);
    assert!(code == 0 && text.contains("8 pieces of one second (0-7)"), "{text}");
    let again = d.join("again.pack");
    run(&["pack", s(&f), "-o", s(&again), "--set", "who=Ada"]);
    let sum = |t: &str| t.split("checksum ").nth(1).unwrap()[..16].to_string();
    assert_eq!(sum(&text), sum(&run(&["pack", s(&f), "-o", s(&again), "--set", "who=Ada"]).1));
    let (_, other) = run(&["pack", s(&f), "-o", s(&again), "--set", "who=Bob"]);
    assert_ne!(sum(&text), sum(&other));
    std::fs::rename(&home, d.join("gone")).unwrap();
    let mut parts = vec![];
    for k in 1..=3 {
        let m = d.join(format!("machine{k}"));
        std::fs::create_dir_all(&m).unwrap();
        std::fs::copy(&pack, m.join("film.pack")).unwrap();
        let out = m.join(format!("{k}.part"));
        let (code, text) = run(&["part", s(&m.join("film.pack")), "--part", &format!("{k}/3"), "-o", s(&out)]);
        assert_eq!(code, 0, "{text}");
        parts.push(out);
    }
    let end = d.join("end");
    std::fs::create_dir_all(&end).unwrap();
    std::fs::copy(&pack, end.join("film.pack")).unwrap();
    let (p, o) = (end.join("film.pack"), end.join("film.mp4"));
    let (code, text) = run(&["join", s(&p), s(&parts[0]), s(&parts[2]), "-o", s(&o)]);
    assert!(code == 1 && text.contains("missing: piece") && text.contains("--pieces ") && !o.exists(), "{text}");
    let list = text.split("--pieces ").nth(1).unwrap().split(' ').next().unwrap().to_string();
    let more = d.join("more.part");
    assert_eq!(run(&["part", s(&p), "--pieces", &list, "-o", s(&more)]).0, 0);
    let (code, text) = run(&["join", s(&p), s(&parts[0]), s(&parts[2]), s(&more), "-o", s(&o)]);
    assert!(code == 0 && !text.contains("drawn here"), "{text}");
    assert_eq!(frames(&whole), frames(&o));
    assert_eq!(std::fs::read(&whole).unwrap(), std::fs::read(&o).unwrap());

    let mut hurt = std::fs::read(&parts[1]).unwrap();
    let at = hurt.len() / 3;
    hurt[at] ^= 0x55;
    let bad = d.join("bad.part");
    std::fs::write(&bad, hurt).unwrap();
    let (code, text) = run(&["join", s(&p), s(&parts[0]), s(&bad), s(&parts[2]), "-o", s(&o)]);
    assert!(code == 1 && text.contains("is damaged") && text.contains("missing: piece"), "{text}");
    let filled = end.join("filled.mp4");
    let (code, text) = run(&["join", s(&p), s(&parts[0]), s(&bad), s(&parts[2]), "--fill", "-o", s(&filled)]);
    assert!(code == 0 && text.contains("drawing the missing piece"), "{text}");
    assert_eq!(frames(&whole), frames(&filled));
    let (code, text) = run(&["join", s(&again), s(&parts[0]), "-o", s(&o)]);
    assert!(code == 2 && text.contains("belongs to another film or to an older state of it"), "{text}");
    let (code, text) = run(&["part", s(&p), "--pieces", "40", "-o", s(&more)]);
    assert!(code == 2 && text.contains("the pieces 0-7"), "{text}");
    let (code, text) = run(&["part", s(&parts[0]), "--part", "1/2"]);
    assert!(code == 2 && text.contains("is not a pack"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_pack_never_writes_outside_its_folder() {
    let d = temp("slip");
    for name in ["../out.txt", "/tmp/out.txt", ".postyframes/x.mp4", "a/../../out.txt", "a\\..\\out.txt"] {
        let list = serde_json::json!({"pack": 1, "postyframes": env!("CARGO_PKG_VERSION"), "build": env!("PF_BUILD"), "film": "f", "kind": "mp4", "encoder": "ffmpeg", "blur": true, "draft": false, "fps": 30, "frames": 30, "loose": false, "from": "x", "keys": ["a"], "faces": [], "files": [[name, 2, "8f434346648f6b96df89dda901c5176b10a6d83961dd3c1ac88b59b2dc327aa4"]]});
        let f = d.join("evil.pack");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
        for (n, b) in [("postyframes-pack.json", list.to_string()), (name, "hi".to_string())] {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let (code, text) = run(&["part", s(&f), "--part", "1/1"]);
        assert!(code == 2 && text.contains("is not allowed"), "{name}: {text}");
    }
    let f = d.join("old.pack");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
    z.start_file("postyframes-pack.json", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(br#"{"pack": 1, "postyframes": "0.1.0"}"#).unwrap();
    z.finish().unwrap();
    let (code, text) = run(&["part", s(&f), "--part", "1/1"]);
    assert!(code == 2 && text.contains("made by postyframes 0.1.0") && text.contains("same release"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn machines_never_need_the_graphics_chip() {
    let d = temp("nochip");
    let f = film(&d);
    let (x, y) = (d.join("x.mp4"), d.join("y.mp4"));
    assert_eq!(alone(&["render", s(&f), "-o", s(&x)]).0, 0);
    std::fs::remove_dir_all(d.join(".postyframes")).unwrap();
    let a = serve(&d, "a", true, &[]);
    let o = pf().env("PF_TOKEN", TOKEN).env("PF_DRAW", "shared-crashes").env("PF_CHIP_DIR", d.join("home")).args(["render", s(&f), "-o", s(&y), "--on", &format!("here,{}", a.1)]).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success() && text.contains("joined from 8 pieces") && !text.contains("chip stopped"), "{text}");
    assert_eq!(frames(&x), frames(&y));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn machines_draw_a_film_together_even_when_one_dies() {
    let d = temp("serve");
    let f = film(&d);
    let long: String = (0..14).map(|i| format!(r##"<scene id="s{i}" duration="1s"><world light="soft"><mesh shape="torus" size="1.6" pos="0 0.8 0" turn="{{t*60 + {i}}} 0 0" color="#e4572e"/><mesh shape="sphere" size="0.6" pos="0 1.{i} 0" color="#fff4e0"/></world></scene>"##)).collect();
    let big = d.join("big.html");
    std::fs::write(&big, format!("<film width=\"540\" height=\"960\" fps=\"30\" sound=\"auto\">{long}<scene duration=\"2s\"><h1 style=\"animation: rise 0.5s\">End</h1><sound name=\"ding\"/></scene></film>")).unwrap();
    let (a, mut b) = (serve(&d, "a", true, &[]), serve(&d, "b", true, &[]));
    let copy = |name: &str, from: &Path| {
        let to = d.join(name);
        std::fs::create_dir_all(to.join("img")).unwrap();
        std::fs::copy(from, to.join("f.html")).unwrap();
        std::fs::copy(d.join("img/a b.png"), to.join("img/a b.png")).unwrap();
        to.join("f.html")
    };
    let (one, two) = (copy("one", &f), copy("two", &f));
    let (x, y) = (d.join("x.mp4"), d.join("y.mp4"));
    assert_eq!(alone(&["render", s(&one), "-o", s(&x)]).0, 0);
    let on = format!("{},{}", a.1, b.1);
    let (code, text) = run(&["machines", &on]);
    assert!(code == 0 && text.matches("ready: postyframes").count() == 2, "{text}");
    let (code, text) = run(&["render", s(&two), "-o", s(&y), "--on", &on]);
    assert!(code == 0 && text.contains("joined from 8 pieces") && !text.contains("drawn here"), "{text}");
    assert_eq!(frames(&x), frames(&y));
    assert_eq!(std::fs::read(&x).unwrap(), std::fs::read(&y).unwrap());
    let (_, text) = run(&["render", s(&two), "-o", s(&y), "--on", "127.0.0.1:1"]);
    assert!(text.contains("joined from 8 pieces"), "nothing was left to draw, so no machine is needed: {text}");

    let (one, two) = (copy("three", &big), copy("four", &big));
    assert_eq!(alone(&["render", s(&one), "-o", s(&x)]).0, 0);
    let mut going = pf().env("PF_TOKEN", TOKEN).args(["render", s(&two), "-o", s(&y), "--on", &on]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let start = Instant::now();
    let drawn = |name: &str| std::fs::read_dir(d.join(name).join("films")).unwrap().flatten().flat_map(|f| std::fs::read_dir(f.path().join(".postyframes")).into_iter().flatten().flatten()).filter(|f| f.path().extension().is_some_and(|e| e == "mp4") && !f.file_name().to_string_lossy().contains("part")).count();
    let before = drawn("b");
    while drawn("b") <= before && start.elapsed().as_secs() < 120 && going.try_wait().unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(5));
    }
    b.0.kill().unwrap();
    let still = going.try_wait().unwrap().is_none();
    let o = going.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(still && o.status.success() && text.contains(&format!("{} does not answer", b.1)), "{text}");
    assert_eq!(frames(&x), frames(&y));

    let lone = copy("five", &f);
    let (code, text) = run(&["render", s(&lone), "-o", s(&y), "--on", &b.1]);
    assert!(code == 2 && text.contains("nothing listens there") && text.contains("Missing: y pieces 0-7") && text.contains("here"), "{text}");
    let (code, text) = run(&["render", s(&lone), "-o", s(&y), "--on", &format!("here,{}", b.1)]);
    assert!(code == 0 && text.contains("here  8 pieces"), "{text}");
    drop(a);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_machine_without_ffmpeg_is_not_ready_and_gets_no_pieces() {
    let d = temp("noffmpeg");
    let f = film(&d);
    let tools = d.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    let mut c = pf();
    c.env("PATH", &tools);
    let (a, b) = (serve(&d, "a", true, &[]), serve_by(c, &d, "b", true, &[]));
    let both = format!("{},{}", a.1, b.1);

    let (code, text) = run(&["machines", &both]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains(&format!("{}  ready: ", a.1)) && text.contains(&format!("{}  not ready: it has no ffmpeg", b.1)), "{text}");
    let (_, text) = run(&["machines", &b.1, "--json"]);
    let told: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(told[0]["ready"] == false && told[0]["ffmpeg"] == "none" && told[0]["why"].as_str().unwrap().contains("Install ffmpeg there"), "{text}");

    let (code, text) = run(&["render", s(&f), "-o", s(&d.join("one.mp4")), "--on", &b.1]);
    assert!(code != 0 && text.contains("no machine can draw this film") && text.contains("it has no ffmpeg"), "{text}");
    let (code, text) = run(&["render", s(&f), "-o", s(&d.join("two.mp4")), "--on", &both]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(&format!("{} is left out: it has no ffmpeg", b.1)) && !text.contains("moved to another machine"), "{text}");
    assert!(std::fs::read_dir(d.join("b/films")).map_or(0, |l| l.count()) == 0, "the machine without ffmpeg was sent a film");

    #[cfg(unix)]
    {
        for name in ["ffmpeg", "ffprobe"] {
            let at = std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|p| p.join(name)).find(|p| p.is_file()).unwrap();
            std::os::unix::fs::symlink(at, tools.join(name)).unwrap();
        }
        let (code, text) = run(&["machines", &both]);
        assert_eq!(code, 0, "found without a new start: {text}");
        std::fs::remove_dir_all(d.join(".postyframes")).unwrap();
        let (code, text) = run(&["render", s(&f), "-o", s(&d.join("three.mp4")), "--on", &b.1]);
        assert!(code == 0 && text.contains(&format!("{}  8 pieces in", b.1)), "{text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_render_server_is_closed_by_default() {
    let d = temp("closed");
    let o = pf().env("PF_TOKEN", "short").args(["serve", "--folder", s(&d.join("x"))]).output().unwrap();
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("24 or more"));
    std::fs::create_dir_all(d.join("mine")).unwrap();
    std::fs::write(d.join("mine/precious.txt"), "x").unwrap();
    let o = pf().args(["serve", "--listen", "127.0.0.1:0", "--folder", s(&d.join("mine"))]).output().unwrap();
    assert!(!o.status.success() && d.join("mine/precious.txt").exists());

    let open = serve(&d, "open", false, &[]);
    assert!(raw(&open.1, &format!("GET / HTTP/1.1\r\nHost: {}\r\n\r\n", open.1)).starts_with("HTTP/1.1 200"));
    for bad in ["Host: evil.example", "Host: localhost\r\nOrigin: https://evil.example"] {
        assert!(raw(&open.1, &format!("GET / HTTP/1.1\r\n{bad}\r\n\r\n")).starts_with("HTTP/1.1 403"), "{bad}");
    }

    let shut = serve(&d, "shut", true, &["--max-length", "2", "--max-mb", "1"]);
    let good = format!("Host: x\r\nAuthorization: Bearer {TOKEN}");
    for (ask, want) in [
        ("GET / HTTP/1.1\r\nHost: localhost".to_string(), "401"),
        (format!("GET / HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {}", TOKEN.replace('0', "1")), "401"),
        (format!("GET / HTTP/1.1\r\n{good}"), "200"),
        (format!("GET /../../etc/passwd HTTP/1.1\r\n{good}"), "404"),
        (format!("PUT /v1/films/..%2f..%2fx HTTP/1.1\r\n{good}\r\nContent-Length: 0"), "404"),
        (format!("PUT /v1/files/{} HTTP/1.1\r\n{good}\r\nContent-Length: 0", "a".repeat(64)), "404"),
        (format!("PUT /v1/films/{} HTTP/1.1\r\n{good}\r\nContent-Length: 99999999", "a".repeat(64)), "413"),
        (format!("PUT /v1/films/{} HTTP/1.1\r\n{good}\r\nTransfer-Encoding: chunked", "a".repeat(64)), "411"),
        (format!("GET /v1/jobs/1/pieces/0 HTTP/1.1\r\n{good}"), "404"),
        ("hello".to_string(), "400"),
        (format!("GET / HTTP/1.1\r\n{}", "X: y\r\n".repeat(9000)), "400"),
    ] {
        let got = raw(&shut.1, &format!("{ask}\r\n\r\n"));
        assert!(got.starts_with(&format!("HTTP/1.1 {want}")), "{} gave {got}", &ask[..ask.len().min(90)]);
        assert!(!got.contains(TOKEN));
    }
    let f = film(&d);
    let (code, text) = run(&["render", s(&f), "-o", s(&d.join("o.mp4")), "--on", &shut.1]);
    assert!(code == 2 && text.contains("longer than 2 s"), "{text}");
    let o = pf().env("PF_TOKEN", TOKEN.replace('0', "9")).args(["render", s(&f), "-o", s(&d.join("o.mp4")), "--on", &shut.1]).output().unwrap();
    assert!(String::from_utf8_lossy(&o.stderr).contains("token is missing or wrong"));
    drop((open, shut));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn many_versions_are_spread_over_machines() {
    let d = temp("many");
    let f = film(&d);
    let csv = d.join("p.csv");
    std::fs::write(&csv, "who\nAda\nBob\nCleo\nDan\n").unwrap();
    let (a, b) = (serve(&d, "a", true, &[]), serve(&d, "b", true, &[]));
    let on = format!("{},{}", a.1, b.1);
    let to = format!("{}/out/{{who}}.mp4", s(&d));
    let (code, text) = run(&["render", s(&f), "--data", s(&csv), "-o", &to, "--on", &on]);
    assert!(code == 0 && text.contains("of film, joined from 8 pieces"), "{text}");
    let to_draw: usize = text.split(" pieces to draw").next().unwrap().rsplit(char::is_whitespace).next().unwrap().parse().unwrap();
    assert!(to_draw < 32, "seconds that all versions share are drawn once: {text}");
    let alone = temp("many-alone");
    let g = film(&alone);
    self::alone(&["render", s(&g), "--data", s(&csv), "-o", s(&alone.join("out"))]);
    for (i, n) in ["Ada", "Bob", "Cleo", "Dan"].iter().enumerate() {
        assert_eq!(frames(&d.join(format!("out/{n}.mp4"))), frames(&alone.join(format!("out/f-{}.mp4", i + 1))), "{n}");
    }
    let packs = d.join("packs");
    let (code, text) = run(&["pack", s(&f), "--data", s(&csv), "-o", s(&packs)]);
    assert_eq!(code, 0, "{text}");
    let list: Vec<String> = (1..=4).map(|i| packs.join(format!("f-{i}.pack")).display().to_string()).collect();
    let list: Vec<&str> = list.iter().map(String::as_str).collect();
    for k in ["1", "2"] {
        let (code, text) = run(&[&["part"], &list[..], &["--part", &format!("{k}/2"), "-o", s(&d.join(format!("{k}.part")))]].concat());
        assert_eq!(code, 0, "{text}");
    }
    let (code, text) = run(&[&["join"], &list[..], &[s(&d.join("*.part")), "-o", s(&d.join("joined"))]].concat());
    assert_eq!(code, 0, "{text}");
    assert_eq!(frames(&d.join("joined/f-3.mp4")), frames(&d.join("out/Cleo.mp4")));
    let (code, text) = run(&["render", s(&f), "--data", s(&csv), "-o", s(&d.join("same.mp4")), "--on", &on]);
    assert!(code == 2 && text.contains("-o is a folder"), "{text}");
    drop((a, b));
    let _ = std::fs::remove_dir_all(d);
    let _ = std::fs::remove_dir_all(alone);
}

#[test]
fn agents_reach_the_render_machines_over_mcp() {
    let d = temp("mcp");
    let f = film(&d);
    let mut c = pf().arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let ask = |id: u32, tool: &str, args: serde_json::Value| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": tool, "arguments": args}}).to_string();
    let pack = d.join("f.pack");
    let lines = [
        ask(1, "pack", serde_json::json!({"film": s(&f), "out": s(&pack)})),
        ask(2, "join", serde_json::json!({"pack": s(&pack), "parts": [], "out": s(&d.join("f.mp4"))})),
        ask(3, "machines", serde_json::json!({"machines": "127.0.0.1:1"})),
    ];
    c.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let text = String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap();
    for want in ["checksum", "missing: pieces 0-7", "nothing listens there"] {
        assert!(text.contains(want), "{want} missing in {text}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn the_recipe_for_task_machines_draws_its_share() {
    let d = temp("task");
    let f = film(&d);
    let pack = d.join("f.pack");
    assert_eq!(run(&["pack", s(&f), "-o", s(&pack)]).0, 0);
    let out = d.join("parts");
    std::fs::create_dir_all(&out).unwrap();
    for (name, count) in [("CLOUD_RUN_TASK_INDEX", "CLOUD_RUN_TASK_COUNT"), ("AWS_BATCH_JOB_ARRAY_INDEX", "COUNT")].iter().zip(0..2).map(|(n, i)| ((n.0, i), n.1)) {
        let o = Command::new("sh").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/recipes/task.sh")).args([s(&pack), s(&out)]).env("POSTYFRAMES", env!("CARGO_BIN_EXE_postyframes")).env(name.0, name.1.to_string()).env(count, "2").output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }
    let (code, text) = run(&["join", s(&pack), s(&out.join("1.part")), s(&out.join("2.part")), "-o", s(&d.join("f.mp4"))]);
    assert_eq!(code, 0, "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_pack_brings_video_voice_words_and_models_along() {
    let d = temp("media");
    let home = d.join("home");
    std::fs::create_dir_all(home.join("m")).unwrap();
    for (out, args) in [
        ("talk.wav", vec!["-f", "lavfi", "-i", "sine=frequency=300:duration=2"]),
        ("song.wav", vec!["-f", "lavfi", "-i", "aevalsrc=0.4*sin(2*PI*220*t)*(1-mod(t\\,0.5)):d=4"]),
        ("clip.mp4", vec!["-f", "lavfi", "-i", "testsrc=s=160x120:r=30:d=2", "-pix_fmt", "yuv420p"]),
    ] {
        assert!(Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).arg(home.join(out)).status().unwrap().success());
    }
    std::fs::write(home.join("talk.json"), r#"{"words": [["Order", 0.1, 0.5], ["ahead", 0.6000000000000001, 1.1]], "length": 2.0}"#).unwrap();
    let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    std::fs::write(home.join("m/a b.bin"), corners.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    std::fs::write(home.join("m/tri.gltf"), r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"bufferViews":[{"buffer":0,"byteLength":36}],"buffers":[{"byteLength":36,"uri":"a%20b.bin"}]}"#).unwrap();
    std::fs::write(home.join("shop.brand"), "name: Harbor\naccent: #ffd65a\n").unwrap();
    let f = home.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="568" fps="30" brand="shop.brand"><style>film { background: #123; color: #fff }</style><audio src="song.wav" volume="0.3"/>
<scene duration="2.5s"><voice src="talk.wav" words="talk.json"/><h1 split="voice">Order ahead</h1><video src="clip.mp4" loop style="width: 160px; height: 120px"></video><svg viewBox="0 0 100 100" style="width: 90px"><circle cx="50" cy="50" r="{20 + 25*bass(t)}" fill="#ffd65a"/></svg></scene>
<scene duration="2s"><world light="soft"><model src="m/tri.gltf" scale="1.5" color="#e4572e"/></world></scene></film>"##).unwrap();
    let whole = d.join("whole.mp4");
    let (code, text) = alone(&["render", s(&f), "-o", s(&whole)]);
    assert_eq!(code, 0, "{text}");
    let pack = d.join("f.pack");
    let (code, text) = run(&["pack", s(&f), "-o", s(&pack)]);
    assert_eq!(code, 0, "{text}");
    std::fs::rename(&home, d.join("gone")).unwrap();
    let part = d.join("all.part");
    let (code, text) = run(&["part", s(&pack), "--part", "1/1", "-o", s(&part)]);
    assert_eq!(code, 0, "{text}");
    let o = d.join("o.mp4");
    let (code, text) = run(&["join", s(&pack), s(&part), "-o", s(&o)]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(frames(&whole), frames(&o));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_machine_without_the_font_draws_nothing() {
    let d = temp("font");
    let f = film(&d);
    let pack = d.join("f.pack");
    assert_eq!(run(&["pack", s(&f), "-o", s(&pack)]).0, 0);
    let mut old = zip::ZipArchive::new(std::fs::File::open(&pack).unwrap()).unwrap();
    let other = d.join("other.pack");
    let mut new = zip::ZipWriter::new(std::fs::File::create(&other).unwrap());
    for i in 0..old.len() {
        let mut e = old.by_index(i).unwrap();
        let mut b = vec![];
        e.read_to_end(&mut b).unwrap();
        if e.name() == "postyframes-pack.json" {
            let mut v: serde_json::Value = serde_json::from_slice(&b).unwrap();
            v["faces"] = serde_json::json!(["0".repeat(64)]);
            b = v.to_string().into_bytes();
        }
        new.start_file(e.name(), zip::write::SimpleFileOptions::default()).unwrap();
        new.write_all(&b).unwrap();
    }
    new.finish().unwrap();
    let (code, text) = run(&["part", s(&other), "--part", "1/2", "-o", s(&d.join("1.part"))]);
    assert!(code == 2 && text.contains("a font that this machine does not have") && !d.join("1.part").exists(), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_machine_asks_the_fonts_of_the_pack_before_its_own() {
    use sha2::Digest;
    let sum = |b: &[u8]| sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let d = temp("first");
    let (f, pack, other, part) = (d.join("f.html"), d.join("f.pack"), d.join("other.pack"), d.join("1.part"));
    std::fs::write(&f, "<film width=\"320\" height=\"320\" fps=\"10\"><style>film { background: #fff; color: #111; font-family: sans-serif } h1 { font-size: 40px }</style><scene id=\"a\" duration=\"1s\"><h1>Hello world</h1></scene></film>").unwrap();
    let (code, text) = run(&["pack", s(&f), "-o", s(&pack)]);
    assert_eq!(code, 0, "{text}");
    let mut old = zip::ZipArchive::new(std::fs::File::open(&pack).unwrap()).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    for i in 0..old.len() {
        let mut e = old.by_index(i).unwrap();
        let mut b = vec![];
        e.read_to_end(&mut b).unwrap();
        files.push((e.name().to_string(), b));
    }
    let list = String::from_utf8(files.iter().find(|f| f.0 == "postyframes-pack.json").unwrap().1.clone()).unwrap();
    let noted: serde_json::Value = serde_json::from_str(&list).unwrap();
    for font in noted["asked"].as_array().unwrap().iter().flat_map(|a| a[2].as_array().unwrap()) {
        let (sum, name) = (font[0].as_str().unwrap(), font[1].as_str().unwrap());
        assert!(font.as_array().unwrap().len() == 2 && sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()) && !name.contains(['/', '\\']), "{font}");
    }
    for home in ["HOME", "USERPROFILE"].iter().filter_map(|k| std::env::var(k).ok()).filter(|h| h.len() > 3).chain([s(&d).to_string()]) {
        assert!(!list.contains(&home) && !list.contains(&home.replace('\\', "\\\\")), "{home} in {list}");
    }
    if let Some(mine) = files.iter().position(|f| f.0.starts_with("fonts/this-computer-")) {
        let theirs = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/BricolageGrotesque.ttf")).unwrap();
        let (was, now, size) = (sum(&files[mine].1), sum(&theirs), files[mine].1.len());
        for named in [true, false] {
            let mut new = zip::ZipWriter::new(std::fs::File::create(&other).unwrap());
            for (i, (name, b)) in files.iter().enumerate() {
                let b = if i == mine {
                    theirs.clone()
                } else if name == "postyframes-pack.json" {
                    let mut v: serde_json::Value = serde_json::from_slice(b).unwrap();
                    assert!(v["asked"].as_array().unwrap().iter().any(|a| a[0] == "sans-serif" && a[2][0][0] == was.as_str()), "{}", v["asked"]);
                    let row = v["files"].as_array_mut().unwrap().iter_mut().find(|f| f[2] == was.as_str()).unwrap();
                    assert_eq!(row[1], size);
                    row[1] = theirs.len().into();
                    v["from"] = "another-computer".into();
                    if !named {
                        v["asked"] = serde_json::json!([]);
                    }
                    v.to_string().replace(&was, &now).into_bytes()
                } else {
                    b.clone()
                };
                new.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
                new.write_all(&b).unwrap();
            }
            new.finish().unwrap();
            let (code, text) = run(&["part", s(&other), "--part", "1/1", "-o", s(&part)]);
            if named {
                assert!(code == 0 && part.exists(), "{text}");
                std::fs::remove_file(&part).unwrap();
            } else {
                assert!(code == 2 && text.contains("a font that this machine does not have") && !part.exists(), "{text}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn joining_many_films_never_clears_the_pieces_of_the_next_one() {
    let d = temp("hold");
    for (n, word) in [("a", "One"), ("b", "Two"), ("c", "Three")] {
        std::fs::write(d.join(format!("{n}.html")), format!("<film width=\"160\" height=\"160\" fps=\"30\"><style>film {{ background: #123; color: #fff }}</style><scene duration=\"2s\"><h1 style=\"animation: rise 1.5s\">{word}</h1></scene></film>")).unwrap();
    }
    let films = ["a", "b", "c"].map(|n| d.join(format!("{n}.html")).to_string_lossy().to_string());
    let go = |on: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_postyframes"));
        c.arg("render").args(&films).arg("-o").arg(d.join("out")).env("PF_DISK", "0");
        if on {
            c.args(["--on", "here", "--json"]);
        }
        let o = c.output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    go(false);
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for f in std::fs::read_dir(d.join(".postyframes")).unwrap().flatten().filter(|f| f.path().is_file()) {
        std::fs::File::options().append(true).open(f.path()).unwrap().set_modified(old).unwrap();
    }
    let told: serde_json::Value = serde_json::from_str(go(true).trim()).unwrap();
    assert!(told["films"].as_array().unwrap().iter().all(|f| f["drawn_here"] == 0) && told["machines"].as_array().unwrap().is_empty(), "{told}");
    let _ = std::fs::remove_dir_all(d);
}

fn names_in(zip: &[u8]) -> String {
    let heads = (0..zip.len().saturating_sub(46)).filter(|i| zip[*i..].starts_with(b"PK\x01\x02"));
    heads.filter_map(|i| zip.get(i + 46..i + 46 + u16::from_le_bytes([zip[i + 28], zip[i + 29]]) as usize)).map(|n| String::from_utf8_lossy(n) + "\n").collect()
}

#[test]
fn sources_scripts_marks_and_languages_come_out_the_same_on_other_machines() {
    let d = temp("whole-toolbox");
    let home = d.join("home");
    std::fs::create_dir_all(&home).unwrap();
    assert!(Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=300:duration=1.5"]).arg(home.join("song.wav")).status().unwrap().success());
    std::fs::write(home.join("facts.json"), r#"{"price": 12, "secret": "margin 71%"}"#).unwrap();
    std::fs::write(home.join("bars.json"), "[3, 7, 5]").unwrap();
    std::fs::write(home.join("lib.js"), "globalThis.lib = { wide: n => n * 14 };").unwrap();
    std::fs::write(home.join("words.csv"), "key,en,de,ar\nhead,Order now,Jetzt bestellen,اطلب الآن\n").unwrap();
    let f = home.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="568" fps="30"><source name="price" from="facts.json" at="price" as="$0"/><style>film { background: #ffffff; color: #101820 } h1, p { margin: 0px }</style><audio src="song.wav" volume="0.4"/><script src="lib.js"></script>
<scene id="a" duration="2s"><h1 id="head">{{head | Order now}}</h1><p id="cost" style="font-size: 60px; box-shadow: 0px 6px 20px rgba(0, 0, 0, 0.4)">{{price}}</p><div id="chart"></div><script>fetch("bars.json").then(r => r.json()).then(all => { document.querySelector("#chart").innerHTML = all.map((n, i) => `<div id="b${i}" style="width: ${lib.wide(n)}px; height: 20px; background: #2f6fed"></div>`).join(""); eachFrame(t => { document.querySelector("#b0").style.width = (40 + t * 60) + "px"; }); })</script><mark on="#cost" look="ring" at="0.4s"/></scene>
<scene id="b" duration="1.5s" enter="push 0.4s"><h1>{{head | Order now}}</h1></scene></film>"##).unwrap();
    let direct = d.join("direct");
    let words = home.join("words.csv");
    let (code, text) = alone(&["render", s(&f), "--languages", s(&words), "-o", s(&direct)]);
    assert_eq!(code, 0, "{text}");
    let _ = std::fs::remove_dir_all(home.join(".postyframes"));
    let a = serve(&d, "a", true, &[]);
    let (code, text) = run(&["render", s(&f), "--languages", s(&words), "-o", s(&d.join("far/f-{lang}.mp4")), "--on", &a.1]);
    assert!(code == 0 && !text.contains("drawn here"), "{text}");
    for l in ["en", "de", "ar"] {
        assert_eq!(frames(&direct.join(format!("f-{l}.mp4"))), frames(&d.join(format!("far/f-{l}.mp4"))), "{l}");
    }
    drop(a);
    let (code, text) = run(&["stale", s(&home)]);
    assert_eq!(code, 0, "{text}");
    std::fs::write(home.join("facts.json"), r#"{"price": 15, "secret": "margin 71%"}"#).unwrap();
    let (code, text) = run(&["stale", s(&home)]);
    assert!(code == 1 && text.contains("far/f-de.mp4") && text.contains("$15"), "{text}");
    std::fs::write(home.join("facts.json"), r#"{"price": 12, "secret": "margin 71%"}"#).unwrap();
    let pack = d.join("de.pack");
    let (code, text) = run(&["pack", s(&f), "--languages", s(&words), "--language", "de", "-o", s(&pack)]);
    assert_eq!(code, 0, "{text}");
    let names = names_in(&std::fs::read(&pack).unwrap());
    assert!(names.contains("lib.js") && names.contains("bars.json") && !names.contains("facts.json") && !names.contains("words.csv"), "{names}");
    std::fs::rename(&home, d.join("gone")).unwrap();
    let parts: Vec<PathBuf> = (1..=2).map(|k| {
        let p = d.join(format!("{k}.part"));
        let o = pf().env("PF_CORES", if k == 1 { "1" } else { "5" }).args(["part", s(&pack), "--part", &format!("{k}/2"), "-o", s(&p)]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        p
    }).collect();
    let o = d.join("de.mp4");
    let (code, text) = run(&["join", s(&pack), s(&parts[0]), s(&parts[1]), "-o", s(&o)]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(frames(&direct.join("f-de.mp4")), frames(&o));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_3d_film_for_other_machines_is_drawn_by_the_processor_everywhere() {
    let d = temp("solid");
    let f = d.join("f.html");
    std::fs::write(&f, r##"<film width="320" height="320" fps="10"><scene duration="3s" style="padding: 0px"><sound name="pop" start="1s"/><world light="day" camera="{t*0.2} 1.6 6" look="0 0.6 0" style="position: absolute; inset: 0px"><mesh shape="plane" size="30 1 30" color="#b98a5a" surface="planks"/><mesh shape="sphere" size="1.2" pos="0 0.6 0" color="#d9a441" metal="1" shine="0.9"/><mesh shape="box" size="0.8 0.8 0.8" pos="1.4 0.4 {t*0.3}" color="#c0392b"/></world></scene></film>"##).unwrap();
    let plain = d.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::copy(&f, plain.join("f.html")).unwrap();
    let o = pf().env("PF_DRAW", "processor").args(["render", s(&plain.join("f.html")), "-o", s(&plain.join("o.mp4"))]).output().unwrap();
    assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("3D by the processor"));
    let want = frames(&plain.join("o.mp4"));
    let (code, text) = run(&["render", s(&f), "-o", s(&d.join("own.mp4"))]);
    assert_eq!(code, 0, "{text}");
    let pack = d.join("f.pack");
    assert_eq!(run(&["pack", s(&f), "-o", s(&pack)]).0, 0);
    let part = d.join("a.part");
    let (code, text) = run(&["part", s(&pack), "--pieces", "0-1", "-o", s(&part)]);
    assert_eq!(code, 0, "{text}");
    let o = d.join("joined.mp4");
    let (code, text) = run(&["join", s(&pack), s(&part), "--fill", "-o", s(&o)]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(frames(&o), want);
    let a = serve(&d, "a", true, &[]);
    let far = d.join("far.mp4");
    let (code, text) = run(&["render", s(&f), "-o", s(&far), "--on", &format!("here,{}", a.1)]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(frames(&far), want);
    drop(a);
    let _ = std::fs::remove_dir_all(d);
}

fn rewritten(from: &Path, to: &Path, name: &str, change: impl Fn(&mut serde_json::Value)) {
    let mut old = zip::ZipArchive::new(std::fs::File::open(from).unwrap()).unwrap();
    let mut new = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for i in 0..old.len() {
        let mut e = old.by_index(i).unwrap();
        let mut b = vec![];
        e.read_to_end(&mut b).unwrap();
        if e.name() == name {
            let mut v = serde_json::from_slice(&b).unwrap();
            change(&mut v);
            b = v.to_string().into_bytes();
        }
        new.start_file(e.name(), zip::write::SimpleFileOptions::default()).unwrap();
        new.write_all(&b).unwrap();
    }
    new.finish().unwrap();
}

#[test]
fn two_builds_of_one_version_never_mix_their_pieces() {
    let d = temp("builds");
    let f = film(&d);
    let (pack, part, out) = (d.join("f.pack"), d.join("all.part"), d.join("o.mp4"));
    assert_eq!(run(&["pack", s(&f), "-o", s(&pack)]).0, 0);
    let twin = d.join(format!("twin{}", std::env::consts::EXE_SUFFIX));
    common::twin(&twin);
    common::dated(&twin, std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    let o = Command::new(&twin).args(["part", s(&pack), "--part", "1/1", "-o", s(&part)]).output().unwrap();
    assert!(o.status.success(), "the same program, installed at another time, may help: {}", String::from_utf8_lossy(&o.stderr));

    let (strange, old) = (d.join("strange.pack"), d.join("old.pack"));
    rewritten(&pack, &strange, "postyframes-pack.json", |v| v["build"] = "00000000000000aa".into());
    rewritten(&pack, &old, "postyframes-pack.json", |v| drop(v.as_object_mut().unwrap().remove("build")));
    for (p, mark) in [(&strange, "00000000000000aa"), (&old, "unknown")] {
        let (code, text) = run(&["part", s(p), "--part", "1/1", "-o", s(&d.join("no.part"))]);
        assert!(code == 2 && text.contains("made by another build of postyframes") && text.contains(mark) && text.contains("same release") && !d.join("no.part").exists(), "{text}");
    }
    let other = d.join("other.part");
    rewritten(&part, &other, "part.json", |v| v["build"] = "00000000000000aa".into());
    let (code, text) = run(&["join", s(&pack), s(&other), "-o", s(&out)]);
    assert!(code == 2 && text.contains("other.part was drawn by another build of postyframes") && !out.exists(), "{text}");

    let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = door.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for c in door.incoming() {
            let Ok(mut c) = c else { return };
            let mut line = String::new();
            let mut heads = BufReader::new(c.try_clone().unwrap());
            while heads.read_line(&mut line).is_ok_and(|n| n > 2) {}
            let card = serde_json::json!({"postyframes": env!("CARGO_PKG_VERSION"), "build": "00000000000000aa", "on": "linux-x86_64", "cores": 8, "ffmpeg": "7", "running": 0, "waiting": 0, "limits": {}}).to_string();
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{card}", card.len());
        }
    });
    let (code, text) = run(&["machines", &at]);
    assert!(code == 1 && text.contains("It can't help: it runs another build of postyframes"), "{code} {text}");
    let (code, text) = run(&["render", s(&f), "-o", s(&out), "--on", &at]);
    assert!(code == 2 && text.contains("it runs another build of postyframes") && !out.exists(), "{code} {text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_sign_from_another_font_is_drawn_from_the_font_in_the_pack() {
    let d = temp("sign");
    let f = d.join("f.html");
    for (sign, before) in [("\u{2605}", ""), ("\u{2714}", ""), ("\u{10FFFD}", ""), ("now", "h1::before { content: \"\u{2714}\" }")] {
        std::fs::write(&f, format!("<film width=\"320\" height=\"320\" fps=\"10\"><style>film {{ background: #fff; color: #111; font-family: Instrument Serif }} h1 {{ font-size: 60px }} {before}</style><scene id=\"a\" duration=\"1s\"><h1>Done {sign}</h1></scene></film>")).unwrap();
        let (pack, part) = (d.join("f.pack"), d.join("1.part"));
        let (code, text) = run(&["pack", s(&f), "-o", s(&pack)]);
        assert_eq!(code, 0, "{sign} {text}");
        let (code, text) = run(&["part", s(&pack), "--part", "1/1", "-o", s(&part)]);
        assert!(code == 0 && part.exists(), "{sign} {text}");
        std::fs::remove_file(&pack).unwrap();
        std::fs::remove_file(&part).unwrap();
    }
    let _ = std::fs::remove_dir_all(d);
}

struct Shared {
    _run: Server,
    home: PathBuf,
    said: String,
    at: String,
    heard: std::sync::Arc<std::sync::Mutex<String>>,
}

fn at_home(home: &Path) -> Command {
    let mut c = pf();
    c.env("HOME", home).env("USERPROFILE", home);
    c
}

fn share(home: &Path, d: &Path, more: &[&str], own: Option<&str>) -> Shared {
    std::fs::create_dir_all(home).unwrap();
    let mut c = at_home(home);
    if let Some(t) = own {
        c.env("PF_TOKEN", t);
    }
    let folder = d.join(format!("films-{}", home.file_name().unwrap().to_string_lossy()));
    let mut run = c.args(["serve", "--folder", s(&folder)]).args(more).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(run.stdout.take().unwrap());
    let mut err = BufReader::new(run.stderr.take().unwrap());
    let mut said = String::new();
    while !said.contains("--on ") && out.read_line(&mut said).unwrap() > 0 {}
    let heard = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let to = heard.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        while err.read_line(&mut line).unwrap_or(0) > 0 {
            to.lock().unwrap().push_str(&std::mem::take(&mut line));
        }
    });
    let to = heard.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        while out.read_line(&mut line).unwrap_or(0) > 0 {
            to.lock().unwrap().push_str(&std::mem::take(&mut line));
        }
    });
    let at = said.split("--on ").nth(1).unwrap_or("").split_whitespace().next().unwrap_or("").trim_start_matches("here,").to_string();
    Shared { _run: Server(run, at.clone()), home: home.to_path_buf(), said, at, heard }
}

impl Shared {
    fn file(&self) -> PathBuf {
        self.home.join(".postyframes/serve/token")
    }

    fn token(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }
}

fn knock(at: &str, token: &str) -> String {
    raw(at, &format!("GET / HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n\r\n"))
}

fn output(c: &mut Command) -> (i32, String) {
    let o = c.output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn a_shared_machine_makes_its_token_and_says_how_to_use_it() {
    let d = temp("share");
    let m = share(&d.join("home"), &d, &["--share", "--listen", "127.0.0.1:0"], None);
    let slashes = |t: &str| t.replace('\\', "/");
    assert!(m.said.contains("with the token") && slashes(&m.said).contains(&slashes(s(&m.file()))) && m.said.contains("scp ") && m.said.contains(&format!("postyframes machines {} --token-file token.txt", m.at)), "{}", m.said);
    let token = m.token();
    assert!(token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()));
    std::fs::copy(m.file(), d.join("token.txt")).unwrap();
    let (code, text) = output(pf().current_dir(&d).args(["machines", &m.at, "--token-file", "token.txt"]));
    assert!(code == 0 && text.contains("ready"), "{text}");
    let f = film(&d);
    let (code, text) = output(pf().current_dir(&d).args(["render", s(&f), "-o", "one.mp4", "--on", &m.at, "--token-file", "token.txt"]));
    assert!(code == 0 && text.contains(&format!("{}  8 pieces in", m.at)), "{text}");
    let (code, text) = output(pf().env("PF_TOKEN", TOKEN).args(["machines", &m.at]));
    assert!(code == 1 && text.contains("token is missing or wrong"), "a wrong token must not be let in: {text}");
    let (code, text) = output(pf().args(["machines", &m.at]));
    assert!(code == 1 && text.contains("token is missing or wrong"), "{text}");
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_server_opens_to_others_only_when_asked_and_then_with_a_token() {
    let d = temp("asked");
    let m = share(&d.join("alone"), &d, &["--listen", "127.0.0.1:0"], None);
    assert!(m.said.contains("Only this computer can reach it") && !m.file().exists() && !m.said.contains("not encrypted"), "{}", m.said);
    drop(m);
    let m = share(&d.join("listen"), &d, &["--listen", "0.0.0.0:0"], None);
    let port = m.said.split("0.0.0.0:").nth(1).unwrap().split(',').next().unwrap().to_string();
    assert!(m.file().exists() && m.said.contains("with the token"), "{}", m.said);
    assert!(knock(&format!("127.0.0.1:{port}"), "").starts_with("HTTP/1.1 401") && knock(&format!("127.0.0.1:{port}"), &m.token()).starts_with("HTTP/1.1 200"));
    std::thread::sleep(std::time::Duration::from_millis(200));
    let heard = m.heard.lock().unwrap().clone();
    assert!(heard.contains("not encrypted") && heard.contains("every network of this computer") && heard.contains("--listen "), "{heard}");
    drop(m);
    let (_, help) = output(pf().args(["serve", "--help"]));
    let (_, guide) = output(pf().args(["guide", "machines"]));
    assert!(help.contains("--share") && help.contains("not encrypted") && help.contains("public Wi-Fi"), "{help}");
    assert!(guide.contains("not encrypted") && guide.contains("private network"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_token_of_your_own_always_wins() {
    let d = temp("own");
    let m = share(&d.join("home"), &d, &["--share", "--listen", "127.0.0.1:0"], Some(TOKEN));
    assert!(!m.file().exists() && m.said.contains("your own") && !m.said.contains(TOKEN), "{}", m.said);
    assert!(knock(&m.at, TOKEN).starts_with("HTTP/1.1 200"));
    let (code, text) = output(at_home(&m.home).env("PF_TOKEN", TOKEN).args(["serve", "--new-token"]));
    assert!(code == 0 && text.contains("Your own token wins"), "{text}");
    assert!(knock(&m.at, TOKEN).starts_with("HTTP/1.1 200") && knock(&m.at, &m.token()).starts_with("HTTP/1.1 401"));
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_new_token_stops_the_old_one_in_a_server_that_is_running() {
    let d = temp("renew");
    let m = share(&d.join("home"), &d, &["--share", "--listen", "127.0.0.1:0"], None);
    let old = m.token();
    assert!(knock(&m.at, &old).starts_with("HTTP/1.1 200"));
    let (code, text) = output(at_home(&m.home).args(["serve", "--new-token"]));
    let new = m.token();
    assert!(code == 0 && old != new && new.len() == 64 && !text.contains(&new) && !text.contains(&old), "{text}");
    assert!(knock(&m.at, &old).starts_with("HTTP/1.1 401") && knock(&m.at, &new).starts_with("HTTP/1.1 200"));
    let named = share(&d.join("home"), &d.join("named"), &["--listen", "127.0.0.1:0", "--token-file", s(&m.file())], None);
    assert!(knock(&named.at, &new).starts_with("HTTP/1.1 200"));
    assert_eq!(output(at_home(&m.home).args(["serve", "--new-token"])).0, 0);
    assert!(knock(&named.at, &new).starts_with("HTTP/1.1 401") && knock(&named.at, &m.token()).starts_with("HTTP/1.1 200"), "a file named by hand is the same file");
    let held = m.token();
    std::fs::remove_file(m.file()).unwrap();
    assert!(knock(&m.at, &held).starts_with("HTTP/1.1 401") && knock(&m.at, "").starts_with("HTTP/1.1 401"), "without its token nobody is let in");
    let (code, text) = output(at_home(&m.home).args(["serve", "--new-token", "--share"]));
    assert!(code != 0 && text.contains("goes alone") && !m.file().exists(), "{text}");
    assert_eq!(std::fs::read_dir(m.home.join(".postyframes/serve")).unwrap().count(), 0, "nothing is left beside the token");
    drop((m, named));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_running_server_takes_the_same_token_again() {
    let d = temp("again");
    let m = share(&d.join("home"), &d, &["--share", "--listen", "127.0.0.1:0"], None);
    let first = m.token();
    let home = m.home.clone();
    drop(m);
    let m = share(&home, &d, &["--share", "--listen", "127.0.0.1:0"], None);
    assert_eq!(m.token(), first);
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_token_is_never_shown() {
    let d = temp("shown");
    let m = share(&d.join("home"), &d, &["--share", "--listen", "127.0.0.1:0"], None);
    let token = m.token();
    std::fs::copy(m.file(), d.join("token.txt")).unwrap();
    let mut seen = m.said.clone();
    for t in ["", "wrong", &token] {
        seen += &knock(&m.at, t);
    }
    let f = film(&d);
    seen += &output(pf().current_dir(&d).args(["machines", &m.at, "--json", "--token-file", "token.txt"])).1;
    seen += &output(pf().current_dir(&d).args(["render", s(&f), "-o", "one.mp4", "--on", &format!("{},127.0.0.1:1", m.at), "--token-file", "token.txt"])).1;
    let ask = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "machines", "arguments": {"machines": m.at}}});
    let mut mcp = pf().env("PF_TOKEN_FILE", d.join("token.txt")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    writeln!(mcp.stdin.take().unwrap(), "{ask}").unwrap();
    let o = mcp.wait_with_output().unwrap();
    let told = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    assert!(told.contains("ready"), "{told}");
    seen += &told;
    #[cfg(unix)]
    {
        let lines = output(Command::new("ps").args(["-A", "-o", "args"])).1;
        assert!(lines.contains("--share"), "{lines}");
        seen += &lines;
    }
    std::fs::write(m.file(), format!("{token}{token}")).unwrap();
    seen += &knock(&m.at, &token);
    let (code, text) = output(at_home(&m.home).args(["serve", "--share", "--listen", "127.0.0.1:0", "--folder", s(&d.join("y"))]));
    assert!(code != 0 && text.contains("no whole token") && text.contains("--new-token"), "{text}");
    seen += &text;
    std::thread::sleep(std::time::Duration::from_millis(200));
    let heard = m.heard.lock().unwrap().clone();
    assert!(heard.contains("Nobody is let in"), "{heard}");
    seen += &heard;
    assert!(!seen.contains(&token) && !seen.contains(&token[..16]), "the token was shown");
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[cfg(unix)]
#[test]
fn only_its_owner_can_read_the_token_and_a_link_is_never_followed() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let d = temp("rights");
    let home = d.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let wide = || {
        let mut c = Command::new("sh");
        c.env("HOME", &home).env_remove("PF_TOKEN").env_remove("PF_TOKEN_FILE").args(["-c", "umask 000; exec \"$0\" serve --new-token", env!("CARGO_BIN_EXE_postyframes")]);
        output(&mut c)
    };
    let file = home.join(".postyframes/serve/token");
    let rights = || std::fs::symlink_metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(wide().0, 0);
    assert_eq!(rights(), 0o600, "even where new files are open to all");
    std::fs::remove_file(&file).unwrap();
    let m = share(&home, &d, &["--share", "--listen", "127.0.0.1:0"], None);
    assert_eq!(rights(), 0o600);
    let token = m.token();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
    assert!(knock(&m.at, &token).starts_with("HTTP/1.1 401"), "a file that others can read lets nobody in");
    drop(m);

    let start = || output(at_home(&home).args(["serve", "--share", "--listen", "127.0.0.1:0", "--folder", s(&d.join("z"))]));
    let (code, text) = start();
    assert!(code != 0 && text.contains("rights are 640") && text.contains("chmod 600"), "{text}");
    let folder = home.join(".postyframes/serve");
    let open = |mode: u32| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    for mode in [0o770, 0o702, 0o777] {
        open(mode);
        let (code, text) = start();
        assert!(code != 0 && text.contains("others on this computer can write in it") && text.contains("chmod 700"), "{mode:o}: {text}");
        assert!(wide().0 != 0, "{mode:o}");
    }
    open(0o755);
    let m = share(&home, &d, &["--share", "--listen", "127.0.0.1:0"], None);
    let token = m.token();
    assert!(knock(&m.at, &token).starts_with("HTTP/1.1 200"));
    open(0o777);
    assert!(knock(&m.at, &token).starts_with("HTTP/1.1 401"), "a folder that others can write in lets nobody in");
    drop(m);
    open(0o700);
    std::fs::rename(&folder, d.join("moved")).unwrap();
    symlink(d.join("moved"), &folder).unwrap();
    let (code, text) = start();
    assert!(code != 0 && text.contains("it is a link to another place"), "{text}");
    assert!(wide().0 != 0 && std::fs::read_to_string(d.join("moved/token")).unwrap() == token, "nothing is written through the link");
    std::fs::remove_file(&folder).unwrap();
    assert_eq!(wide().0, 0);
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700, "a new folder is closed from the start");
    let aim = d.join("aim");
    std::fs::write(&aim, "a".repeat(64)).unwrap();
    std::fs::set_permissions(&aim, std::fs::Permissions::from_mode(0o600)).unwrap();
    for to in [aim.clone(), d.join("not-there")] {
        std::fs::remove_file(&file).unwrap();
        symlink(&to, &file).unwrap();
        let (code, text) = start();
        assert!(code != 0 && text.contains("it is a link"), "{text}");
    }
    assert!(!d.join("not-there").exists());
    std::fs::remove_file(&file).unwrap();
    symlink(&aim, &file).unwrap();
    assert_eq!(wide().0, 0);
    assert!(std::fs::symlink_metadata(&file).unwrap().is_file() && rights() == 0o600 && std::fs::read_to_string(&aim).unwrap() == "a".repeat(64), "a new token takes the place of the link and leaves its aim alone");
    let _ = std::fs::remove_dir_all(d);
}
