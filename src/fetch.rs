use crate::site::Links;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const FILE: usize = 5 << 20;
const TOTAL: usize = 40 << 20;
const PICTURES: usize = 12;
const STYLES: usize = 8;
const TIME: Duration = Duration::from_secs(75);
const AGAIN: &str = "Run the same command again in a few minutes. If it stays so: save the page in your browser (Save as, web page complete) and start that file, or give screenshots and your words in a brief.md";
const WORDS: &str = "Give screenshots and your words in a brief.md, and start that file";
const INSTEAD: &str = "Save the page in your browser (Save as, web page complete) and start that file, or give screenshots and your words in a brief.md";

#[derive(Clone, Debug, PartialEq)]
pub struct Address {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Address {
    pub fn text(&self) -> String {
        let port = if self.port == if self.secure { 443 } else { 80 } { String::new() } else { format!(":{}", self.port) };
        format!("{}://{}{port}{}", if self.secure { "https" } else { "http" }, self.host, self.path)
    }
}

pub struct Answer {
    pub code: u16,
    pub from: Option<IpAddr>,
    pub to: String,
    pub kind: String,
    pub body: Vec<u8>,
    pub cut: bool,
}

pub trait Net: Sync {
    fn find(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String>;
    fn get(&self, at: &Address, ip: IpAddr, most: usize, wait: Duration) -> Result<Answer, String>;
}

pub fn address(text: &str) -> Result<Address, String> {
    let text = text.trim();
    let (kind, rest) = text.split_once("://").ok_or(format!("{text} is not a web address"))?;
    let secure = match kind.to_ascii_lowercase().as_str() {
        "https" => true,
        "http" => false,
        k => return Err(format!("{k}:// is not read. Only http and https addresses are")),
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (place, path) = (&rest[..end], rest[end..].split('#').next().unwrap_or(""));
    if place.contains('@') || place.contains('\\') || place.contains('%') {
        return Err("an address with a name, a password or signs like \\ and % before the path is not read".into());
    }
    if text.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("the address has a space or a hidden sign in it".into());
    }
    let port = |p: &str| p.parse::<u16>().ok().filter(|p| *p > 0).ok_or(format!("\"{p}\" is not a port"));
    let usual = if secure { 443 } else { 80 };
    let (host, port) = if place.starts_with('[') {
        let end = place.find(']').ok_or("the address has no closing ]")?;
        (place[..=end].to_string(), place[end + 1..].strip_prefix(':').map_or(Ok(usual), port)?)
    } else {
        place.split_once(':').map_or(Ok((place.to_string(), usual)), |(h, p)| port(p).map(|p| (h.to_string(), p)))?
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err(format!("{text} names no place"));
    }
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(Address { secure, host, port, path })
}

pub fn joined(base: &Address, link: &str) -> Option<Address> {
    let link = link.trim().split('#').next()?;
    if link.is_empty() {
        return None;
    }
    let low = link.to_ascii_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") {
        return address(link).ok();
    }
    if let Some(rest) = link.strip_prefix("//") {
        return address(&format!("{}://{rest}", if base.secure { "https" } else { "http" })).ok();
    }
    if link.split(['/', '?']).next()?.contains(':') {
        return None;
    }
    let old = base.path.split('?').next().unwrap_or("/");
    let (way, asked) = link.split_once('?').map_or((link, String::new()), |(a, b)| (a, format!("?{b}")));
    let full = if way.is_empty() { old.to_string() } else if way.starts_with('/') { way.to_string() } else { format!("{}{way}", &old[..=old.rfind('/').unwrap_or(0)]) };
    let mut steps: Vec<&str> = vec![];
    for s in full.split('/').skip(1) {
        match s {
            ".." => { steps.pop(); }
            "." => {}
            s => steps.push(s),
        }
    }
    Some(Address { path: format!("/{}{asked}", steps.join("/")).replace(' ', "%20"), ..base.clone() })
}

pub fn public(ip: IpAddr) -> bool {
    let four = |a: Ipv4Addr| {
        let o = a.octets();
        !(o[0] == 0 || o[0] == 10 || o[0] == 127 || o[0] >= 224 || o[0] == 169 && o[1] == 254 || o[0] == 172 && (16..32).contains(&o[1]) || o[0] == 192 && o[1] == 168 || o[0] == 100 && (64..128).contains(&o[1]) || o[0] == 192 && o[1] == 0 && o[2] < 3 || o[0] == 198 && matches!(o[1], 18 | 19) || o[0] == 198 && o[1] == 51 && o[2] == 100 || o[0] == 203 && o[1] == 0 && o[2] == 113)
    };
    let six = |a: Ipv6Addr| {
        let s = a.segments();
        let inner = |h: u16, l: u16| Ipv4Addr::new((h >> 8) as u8, h as u8, (l >> 8) as u8, l as u8);
        match s {
            [0, 0, 0, 0, 0, 0xffff, h, l] | [0x64, 0xff9b, 0, 0, 0, 0, h, l] => four(inner(h, l)),
            [0x2002, h, l, ..] => four(inner(h, l)),
            [0, 0, 0, 0, ..] => false,
            _ => s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] == 0)),
        }
    };
    match ip {
        IpAddr::V4(a) => four(a),
        IpAddr::V6(a) => six(a),
    }
}

fn one(net: &dyn Net, at: &Address, most: usize, end: Instant) -> Result<(Address, Answer), String> {
    let mut at = at.clone();
    for _ in 0..6 {
        let left = end.saturating_duration_since(Instant::now());
        if left < Duration::from_millis(200) {
            return Err("it took too long".into());
        }
        let all = net.find(&at.host, at.port)?;
        if let Some(no) = all.iter().find(|ip| !public(**ip)) {
            return Err(format!("{} leads to {no}, this computer or a private network. start does not go there", at.host));
        }
        let ip = *all.first().ok_or(format!("{} was not found", at.host))?;
        let a = net.get(&at, ip, most, left.min(Duration::from_secs(20)))?;
        if a.from != Some(ip) {
            return Err(format!("{} answered from another place than the one that was checked", at.host));
        }
        if !matches!(a.code, 301 | 302 | 303 | 307 | 308) {
            return Ok((at, a));
        }
        let next = if a.to.contains("://") { Some(address(&a.to)?) } else { joined(&at, &a.to) };
        at = next.ok_or("it sends on to an address that cannot be read")?;
    }
    Err("it sends on from address to address without an end".into())
}

pub fn allowed(robots: &str, path: &str) -> bool {
    let mut groups: Vec<(Vec<String>, Vec<(bool, String)>)> = vec![];
    for l in robots.lines() {
        let Some((k, v)) = l.split('#').next().unwrap_or("").split_once(':') else { continue };
        let v = v.trim().to_string();
        match k.trim().to_ascii_lowercase().as_str() {
            "user-agent" => match groups.last_mut().filter(|g| g.1.is_empty()) {
                Some(g) => g.0.push(v.to_ascii_lowercase()),
                None => groups.push((vec![v.to_ascii_lowercase()], vec![])),
            },
            k @ ("allow" | "disallow") => if let Some(g) = groups.last_mut() { g.1.push((k == "allow", v)) },
            _ => {}
        }
    }
    let own = groups.iter().any(|g| g.0.iter().any(|a| a == "postyframes"));
    let fits = |rule: &str| {
        let (rule, whole) = rule.strip_suffix('$').map_or((rule, false), |r| (r, true));
        let mut at = 0;
        for (i, part) in rule.split('*').enumerate() {
            match path[at..].find(part).filter(|k| i > 0 || *k == 0) {
                Some(k) => at += k + part.len(),
                None => return false,
            }
        }
        !whole || at == path.len() || rule.ends_with('*')
    };
    groups.iter().filter(|g| g.0.iter().any(|a| if own { a == "postyframes" } else { a == "*" })).flat_map(|g| &g.1).filter(|r| !r.1.is_empty() && fits(&r.1)).max_by_key(|r| (r.1.len(), r.0)).is_none_or(|r| r.0)
}

fn sort(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        _ if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" => Some("webp"),
        _ => {
            let t = String::from_utf8_lossy(&b[..b.len().min(600)]).to_lowercase();
            (t.contains("<svg") && !t.contains("<html")).then_some("svg")
        }
    }
}

fn lettered(body: &[u8], kind: &str) -> Result<String, String> {
    if let Ok(t) = std::str::from_utf8(body) {
        return Ok(t.to_string());
    }
    let top = format!("{kind} {}", String::from_utf8_lossy(&body[..body.len().min(2048)]).to_lowercase());
    let set = top.split("charset=").nth(1).map(|s| s.trim_start_matches(['"', '\'']).split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_').next().unwrap_or("").to_string()).unwrap_or_default();
    match set.as_str() {
        "iso-8859-1" | "latin1" | "windows-1252" => Ok(body.iter().map(|b| *b as char).collect()),
        "" | "utf-8" | "utf8" => Ok(String::from_utf8_lossy(body).to_string()),
        s => Err(format!("its letters are written as {s}, and only utf-8 and latin pages are read")),
    }
}

fn reason(m: &str) -> (String, &'static str) {
    if m == "it took too long" {
        return (m.into(), AGAIN);
    }
    if m.contains(" was not found. Is the address right") {
        return (m.into(), "Open it in your browser: if it opens there, run the same command again");
    }
    let Some((code, _)) = m.strip_prefix('(').and_then(|r| r.split_once(')')) else { return (m.into(), INSTEAD) };
    let say = match code {
        "6" => "its name was not found",
        "7" => "it did not take the connection",
        "28" if m.contains("bytes received") && !m.contains(" 0 bytes") => "it sent only a part of the page in the time start waits",
        "28" => "it did not answer in the time start waits",
        "35" | "51" | "60" => return (format!("no safe connection to it was possible (curl: {m})"), INSTEAD),
        "18" | "52" | "55" | "56" | "92" => "it broke off the connection",
        _ => return (m.into(), INSTEAD),
    };
    (format!("{say} (curl: {m})"), AGAIN)
}

pub fn page(net: &dyn Net, text: &str, shelf: &Path) -> Result<(String, Links, String), String> {
    let end = Instant::now() + TIME;
    let told = |m: String, next: &str| format!("{text} was not read: {m}{} {next}", if m.ends_with('?') { "" } else { "." });
    let no = |m: String| { let (m, next) = reason(&m); told(m, next) };
    let at = address(text).map_err(no)?;
    let asks = |at: &Address| match one(net, &Address { path: "/robots.txt".into(), ..at.clone() }, 512 << 10, end) {
        Err(m) if m.contains("private network") => Err(no(m)),
        Ok((_, a)) if a.code == 200 && !allowed(&String::from_utf8_lossy(&a.body), &at.path) => Err(no("its robots.txt asks programs to stay away from this page".into())),
        _ => Ok(()),
    };
    asks(&at)?;
    let (base, a) = one(net, &at, FILE, end).map_err(no)?;
    if base != at {
        asks(&base)?;
    }
    match a.code {
        200 => {}
        401 | 403 | 407 | 451 => return Err(no(format!("it does not let programs in, or needs a login (answer {})", a.code))),
        404 | 410 => return Err(told(format!("there is no page at this address (answer {})", a.code), "Open it in your browser and copy the address from there")),
        429 => return Err(told("it says too many have asked (answer 429)".into(), AGAIN)),
        c @ 500..600 => return Err(told(format!("its server has a fault at the moment (answer {c})"), AGAIN)),
        c => return Err(no(format!("it answered with {c}"))),
    }
    if a.cut {
        return Err(no("the page is larger than 5 MB".into()));
    }
    let html = lettered(&a.body, &a.kind).map_err(no)?;
    if !(a.kind.contains("html") || a.kind.is_empty()) || !html.contains('<') {
        return Err(told(format!("it is not a web page but {}", if a.kind.is_empty() { "something else" } else { &a.kind }), WORDS));
    }
    if crate::site::walled(&html) {
        return Err(no("it shows a check for bots instead of the page".into()));
    }
    let wants = crate::site::wants(&html, &base.host);
    let base = wants.base.as_ref().and_then(|b| joined(&base, b)).unwrap_or(base);
    std::fs::create_dir_all(shelf).map_err(|e| format!("can't make {}: {e}", shelf.display()))?;
    let write = |name: &str, b: &[u8]| std::fs::write(shelf.join(name), b).map_err(|e| format!("can't write {name}: {e}"));
    write("page.html", html.as_bytes())?;
    let mut links = Links::from([(String::new(), base.text())]);
    let (mut sum, mut kept, mut left) = (html.len(), [0usize; 3], 0usize);
    let mut seen = std::collections::HashMap::new();
    for (group, list, most) in [(0, &wants.styles, STYLES), (1, &wants.marks, 5), (2, &wants.pictures, PICTURES)] {
        for link in list {
            if kept[group] >= most || links.contains_key(link) {
                continue;
            }
            let Some(to) = joined(&base, link) else { continue };
            if let Some(name) = seen.get(&to.text()) {
                links.insert(link.clone(), String::clone(name));
                continue;
            }
            if sum >= TOTAL || Instant::now() >= end {
                left += 1;
                continue;
            }
            let Ok((_, a)) = one(net, &to, FILE.min(TOTAL - sum), end) else { left += 1; continue };
            if a.code != 200 || a.cut {
                left += 1;
                continue;
            }
            let name = if group == 0 {
                if a.kind.contains("html") { left += 1; continue }
                format!("style-{}.css", kept[0] + 1)
            } else {
                let Some(kind) = sort(&a.body) else { left += 1; continue };
                format!("{}-{}.{kind}", if group == 1 { "mark" } else { "picture" }, kept[group] + 1)
            };
            write(&name, &a.body)?;
            sum += a.body.len();
            kept[group] += 1;
            seen.insert(to.text(), name.clone());
            links.insert(link.clone(), name);
        }
    }
    let said = format!("Fetched {} into {}: the page, {} style file{} and {} picture{}, {:.1} MB{}. The film needs no network now.\n", base.text(), shelf.display(), kept[0], if kept[0] == 1 { "" } else { "s" }, kept[1] + kept[2], if kept[1] + kept[2] == 1 { "" } else { "s" }, sum as f64 / 1048576.0, if left > 0 { format!("; {left} file{} could not be fetched or used", if left == 1 { "" } else { "s" }) } else { String::new() });
    Ok((html, links, said))
}

pub struct Curl;

impl Net for Curl {
    fn find(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
        if let Some(six) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            return six.parse::<Ipv6Addr>().map(|a| vec![a.into()]).map_err(|_| format!("{host} is not an address"));
        }
        let mut all: Vec<IpAddr> = (host, port).to_socket_addrs().map_err(|_| format!("{host} was not found. Is the address right, and is there a network?"))?.map(|a| a.ip()).collect();
        all.sort_by_key(IpAddr::is_ipv6);
        Ok(all)
    }

    fn get(&self, at: &Address, ip: IpAddr, most: usize, wait: Duration) -> Result<Answer, String> {
        let to = if ip.is_ipv6() { format!("[{ip}]") } else { ip.to_string() };
        let mut c = Command::new("curl");
        c.args(["-q", "-sS", "-g", "--proto", "=http,https", "--noproxy", "*", "--max-redirs", "0", "--connect-timeout", "8", "--max-time"]).arg(format!("{:.1}", wait.as_secs_f64())).arg("--connect-to").arg(format!("::{to}:{}", at.port));
        c.args(["-A", concat!("PostyFrames/", env!("CARGO_PKG_VERSION")), "-H", "Accept: text/html,text/css,image/png,image/jpeg,image/webp,image/svg+xml;q=0.9,*/*;q=0.5", "-w", "%{stderr}\n%{http_code}\n%{remote_ip}\n%{redirect_url}\n%{content_type}\n", "--url"]).arg(at.text());
        let mut run = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "curl was not found on this computer".to_string())?;
        let mut err = run.stderr.take().ok_or("curl did not start")?;
        let talk = std::thread::spawn(move || { let mut s = String::new(); let _ = err.read_to_string(&mut s); s });
        let mut body = vec![];
        let read = run.stdout.take().ok_or("curl did not start")?.take(most as u64 + 1).read_to_end(&mut body);
        let cut = body.len() > most;
        if cut {
            let _ = run.kill();
        }
        let done = run.wait().map_err(|e| e.to_string())?;
        let said = talk.join().unwrap_or_default();
        read.map_err(|e| e.to_string())?;
        if cut {
            return Ok(Answer { code: 200, from: Some(ip), to: String::new(), kind: String::new(), body, cut });
        }
        if !done.success() {
            return Err(said.lines().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim_start_matches("curl: ").to_string());
        }
        let lines: Vec<String> = said.lines().map(str::to_string).collect();
        let n = lines.len().saturating_sub(4);
        let at = |i: usize| lines.get(n + i).map_or(String::new(), |l| l.trim().to_string());
        Ok(Answer { code: at(0).parse().unwrap_or(0), from: at(1).trim_matches(['[', ']']).parse().ok(), to: at(2), kind: at(3).to_lowercase(), body, cut })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        names: HashMap<&'static str, Vec<&'static str>>,
        pages: HashMap<&'static str, (u16, &'static str, &'static str, Vec<u8>)>,
        asked: Mutex<Vec<String>>,
        lies: bool,
    }

    impl Net for Fake {
        fn find(&self, host: &str, _: u16) -> Result<Vec<IpAddr>, String> {
            if let Ok(ip) = host.trim_matches(['[', ']']).parse() {
                return Ok(vec![ip]);
            }
            self.names.get(host).map(|v| v.iter().map(|a| a.parse().unwrap()).collect()).ok_or(format!("{host} was not found"))
        }
        fn get(&self, at: &Address, ip: IpAddr, most: usize, _: Duration) -> Result<Answer, String> {
            self.asked.lock().unwrap().push(at.text());
            let (code, to, kind, body) = self.pages.get(at.text().as_str()).cloned().unwrap_or((404, "", "text/html", vec![]));
            let cut = body.len() > most;
            Ok(Answer { code, from: Some(if self.lies { "127.0.0.1".parse().unwrap() } else { ip }), to: to.into(), kind: kind.into(), body, cut })
        }
    }

    fn try_it(f: &Fake, at: &str) -> Result<(String, Links, String), String> {
        let d = std::env::temp_dir().join(format!("pf-fetch-{}-{}", std::process::id(), crate::net::secret()));
        let r = page(f, at, &d);
        let _ = std::fs::remove_dir_all(d);
        r
    }

    #[test]
    fn every_private_kind_of_address_is_refused() {
        for ip in ["127.0.0.1", "127.8.8.8", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.1", "169.254.169.254", "0.0.0.0", "100.64.0.1", "198.18.0.1", "224.0.0.1", "255.255.255.255", "::1", "::", "fc00::1", "fd12:3456::1", "fe80::1", "ff02::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::7f00:1", "2002:7f00:1::", "2001:db8::1"] {
            assert!(!public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "172.15.0.1", "172.32.0.1", "192.167.1.1", "100.63.0.1", "93.184.216.34", "2606:4700::1111", "::ffff:1.1.1.1"] {
            assert!(public(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn nothing_is_asked_of_a_private_place_also_after_a_redirect() {
        let ok = |b: &str| (200, "", "text/html", b.as_bytes().to_vec());
        let mut f = Fake::default();
        f.names = HashMap::from([("good.example", vec!["93.184.216.34"]), ("inside.example", vec!["10.0.0.5"]), ("both.example", vec!["93.184.216.34", "127.0.0.1"]), ("six.example", vec!["fd00::5"])]);
        f.pages = HashMap::from([("https://good.example/", ok("<html><h1>A page with words</h1></html>")), ("https://good.example/a", (302, "http://127.0.0.1/admin", "", vec![])), ("https://good.example/b", (301, "https://inside.example/", "", vec![])), ("https://good.example/c", (307, "https://both.example/", "", vec![])), ("https://good.example/d", (308, "file:///etc/passwd", "", vec![])), ("https://good.example/e", (302, "https://good.example/e", "", vec![])), ("https://good.example/f", (302, "/", "", vec![])), ("https://good.example/g", (302, "http://[::1]/", "", vec![])), ("https://good.example/h", (302, "http://169.254.169.254/latest", "", vec![]))]);
        for at in ["http://127.0.0.1/", "http://localhost.example@127.0.0.1/", "http://192.168.0.1:8080/", "http://[::1]/", "http://[fc00::1]/", "https://inside.example/", "https://both.example/", "https://six.example/", "ftp://good.example/", "file:///etc/passwd", "https://good.example/a", "https://good.example/b", "https://good.example/c", "https://good.example/d", "https://good.example/e", "https://good.example/g", "https://good.example/h"] {
            assert!(try_it(&f, at).is_err(), "{at}");
        }
        let said = |at: &str| try_it(&f, at).unwrap_err();
        assert!(said("https://good.example/a").contains("127.0.0.1") && said("https://good.example/e").contains("without an end") && said("https://good.example/d").contains("Only http and https"));
        assert!(try_it(&f, "https://good.example/b").unwrap_err().contains("inside.example leads to 10.0.0.5"));
        assert!(f.asked.lock().unwrap().iter().all(|a| a.starts_with("https://good.example/")), "{:?}", f.asked);
        assert!(try_it(&f, "https://good.example/").is_ok() && try_it(&f, "https://good.example/f").is_ok());
        f.lies = true;
        assert!(try_it(&f, "https://good.example/").unwrap_err().contains("another place"));
    }

    #[test]
    fn a_page_brings_its_files_and_leaves_what_is_too_large_or_private() {
        let png = [&[0x89, b'P', b'N', b'G'][..], &[0; 40]].concat();
        let mut f = Fake::default();
        f.names = HashMap::from([("shop.example", vec!["93.184.216.34"]), ("cdn.example", vec!["1.1.1.1"]), ("inside.example", vec!["192.168.3.3"])]);
        let html = "<html><head><link rel=\"stylesheet\" href=\"/a.css\"></head><body><h1>Chairs that last</h1><img src=\"p/one.png\"><img src=\"//cdn.example/two.png\"><img src=\"https://inside.example/three.png\"><img src=\"big.png\"><img src=\"fake.png\"></body></html>";
        f.pages = HashMap::from([("https://shop.example/x/", (200, "", "text/html; charset=utf-8", html.as_bytes().to_vec())), ("https://shop.example/a.css", (200, "", "text/css", b"body{}".to_vec())), ("https://shop.example/x/p/one.png", (200, "", "image/png", png.clone())), ("https://cdn.example/two.png", (200, "", "image/png", png.clone())), ("https://shop.example/x/big.png", (200, "", "image/png", [png, vec![0; FILE]].concat())), ("https://shop.example/x/fake.png", (200, "", "image/png", b"<html>no</html>".to_vec()))]);
        let (_, links, said) = try_it(&f, "https://shop.example/x/").unwrap();
        assert!(links["/a.css"] == "style-1.css" && links["p/one.png"] == "picture-1.png" && links["//cdn.example/two.png"] == "picture-2.png" && links.len() == 4, "{links:?}");
        assert!(said.contains("1 style file and 2 pictures") && said.contains("3 files could not"), "{said}");
        assert!(!f.asked.lock().unwrap().iter().any(|a| a.contains("inside")));
    }

    #[test]
    fn robots_logins_and_other_answers_are_told() {
        assert!(allowed("", "/a") && allowed("User-agent: *\nDisallow:", "/a") && !allowed("User-agent: *\nDisallow: /", "/") && allowed("User-agent: x\nDisallow: /", "/"));
        assert!(!allowed("User-agent: *\nDisallow: /private\nAllow: /private/open", "/private/x") && allowed("User-agent: *\nDisallow: /private\nAllow: /private/open", "/private/open/1"));
        assert!(!allowed("User-agent: *\nDisallow: /*.php$", "/a/b.php") && allowed("User-agent: *\nDisallow: /\n\nUser-agent: PostyFrames\nAllow: /", "/a"));
        let mut f = Fake::default();
        f.names = HashMap::from([("a.example", vec!["1.1.1.1"])]);
        f.pages = HashMap::from([("https://a.example/robots.txt", (200, "", "text/plain", b"User-agent: *\nDisallow: /no".to_vec())), ("https://a.example/no", (200, "", "text/html", b"<html>".to_vec())), ("https://a.example/in", (401, "", "text/html", vec![])), ("https://a.example/pdf", (200, "", "application/pdf", b"%PDF <".to_vec())), ("https://a.example/huge", (200, "", "text/html", vec![b'<'; FILE + 1]))]);
        f.pages.insert("https://a.example/on", (302, "/no", "", vec![]));
        f.pages.insert("https://a.example/old", (200, "", "text/html; charset=iso-8859-1", b"<h1>Caf\xe9 bread</h1>".to_vec()));
        f.pages.insert("https://a.example/kana", (200, "", "text/html; charset=shift_jis", b"<h1>\x83\x4a</h1>".to_vec()));
        assert!(try_it(&f, "https://a.example/old").unwrap().0.contains("Café bread"));
        for (at, word) in [("on", "robots.txt"), ("kana", "shift_jis"), ("no", "robots.txt"), ("in", "login"), ("huge", "larger than 5 MB")] {
            let m = try_it(&f, &format!("https://a.example/{at}")).unwrap_err();
            assert!(m.contains(word) && m.contains("Save the page in your browser"), "{m}");
        }
    }

    #[test]
    fn a_check_for_bots_is_not_taken_for_the_page() {
        let walls = [
            "<title>Lumo</title><script id=\"anubis_challenge\" type=\"application/json\">{}</script><h1>One moment</h1>",
            "<title>Un instant</title><script>window._cf_chl_opt = {}</script>",
            "<title>Making sure you&#39;re not a bot!</title><p>Thank you for your understanding and patience.</p>",
            "<title>Lumo</title><h1>Please check that you\u{2019}re not a robot</h1>",
            "<title>Checking your browser before you go on</title>",
        ];
        let long = "<p>Lamps that follow the sun from morning to night.</p>".repeat(10);
        let pages = [
            "<title>Lumo</title><script src=\"/cdn-cgi/challenge-platform/scripts/main.js\"></script><h1>Lamps for people who read</h1>".to_string(),
            "<title>I\u{2019}m not a robot: a short film</title><h1>Tickets for Friday</h1>".to_string(),
            format!("<title>Are you sure you are not a robot?</title><h1>A history of the test</h1>{long}"),
        ];
        let mut f = Fake::default();
        f.names = HashMap::from([("a.example", vec!["1.1.1.1"])]);
        for html in walls {
            assert!(crate::site::walled(html), "{html}");
            f.pages = HashMap::from([("https://a.example/", (200, "", "text/html", html.as_bytes().to_vec()))]);
            let m = try_it(&f, "https://a.example/").unwrap_err();
            assert!(m.contains("was not read: it shows a check for bots") && m.contains(INSTEAD), "{m}");
        }
        for html in pages {
            assert!(!crate::site::walled(&html), "{html}");
        }
    }

    #[test]
    fn a_page_that_was_not_read_says_what_helps() {
        let mut f = Fake::default();
        f.names = HashMap::from([("a.example", vec!["1.1.1.1"])]);
        f.pages = HashMap::from([("https://a.example/pdf", (200, "", "application/pdf", b"%PDF <".to_vec())), ("https://a.example/many", (429, "", "text/html", vec![])), ("https://a.example/ill", (503, "", "text/html", vec![]))]);
        for (at, word, next) in [("gone", "no page at this address", "copy the address from there"), ("pdf", "not a web page", "your words in a brief.md"), ("many", "too many have asked", "Run the same command again"), ("ill", "a fault at the moment (answer 503)", "Run the same command again")] {
            let m = try_it(&f, &format!("https://a.example/{at}")).unwrap_err();
            assert!(m.contains(word) && m.contains(next), "{m}");
        }
        assert!(!try_it(&f, "https://a.example/gone").unwrap_err().contains("Save the page"));
        for (m, word, next) in [
            ("(28) SSL connection timeout", "did not answer", AGAIN), ("(28) Operation timed out after 20007 milliseconds with 65536 bytes received", "only a part", AGAIN), ("(28) Operation timed out after 20007 milliseconds with 0 bytes received", "did not answer", AGAIN),
            ("(7) Failed to connect", "did not take the connection", AGAIN), ("(60) SSL certificate problem", "no safe connection", INSTEAD), ("it took too long", "too long", AGAIN), ("(3) URL rejected", "rejected", INSTEAD),
        ] {
            let (said, then) = reason(m);
            assert!(said.contains(word) && said.contains(m) && then == next, "{m}: {said} {then}");
        }
    }

    #[test]
    fn links_are_joined_as_a_browser_does() {
        let b = address("https://a.example/x/y.html?q=1").unwrap();
        for (l, t) in [("z.png", "https://a.example/x/z.png"), ("../z.png", "https://a.example/z.png"), ("/z.png?w=2", "https://a.example/z.png?w=2"), ("//c.example/z", "https://c.example/z"), ("http://d.example", "http://d.example/"), ("../../../z", "https://a.example/z"), ("a b.png", "https://a.example/x/a%20b.png")] {
            assert_eq!(joined(&b, l).unwrap().text(), t);
        }
        assert!(joined(&b, "data:image/png;base64,AA").is_none() && joined(&b, "javascript:x()").is_none() && joined(&b, "#top").is_none());
    }
}
