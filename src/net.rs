use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub const PORT: u16 = 7500;

pub enum Body<'a> {
    None,
    Bytes(&'a [u8]),
    File(&'a Path),
}

#[derive(Clone)]
pub struct Host {
    pub name: String,
    tls: bool,
    place: String,
    token: Option<String>,
}

pub fn token(file: Option<&str>) -> Result<Option<String>, String> {
    let named = file.map(str::to_string).or_else(|| std::env::var("PF_TOKEN_FILE").ok());
    let (t, from) = match named {
        Some(f) => (std::fs::read_to_string(&f).map_err(|e| format!("can't read the token file {f}: {e}"))?.trim().to_string(), f),
        None => match std::env::var("PF_TOKEN") {
            Ok(t) if !t.trim().is_empty() => (t.trim().to_string(), "PF_TOKEN".into()),
            _ => return Ok(None),
        },
    };
    if t.len() < 24 || t.len() > 500 || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b)) {
        return Err(format!("the token in {from} must be 24 or more letters and digits. Make one with: openssl rand -hex 32"));
    }
    Ok(Some(t))
}

pub fn near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local() || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]),
        IpAddr::V6(v) => v.is_loopback() || v.to_ipv4_mapped().is_some_and(|m| near(IpAddr::V4(m))) || v.segments()[0] & 0xfe00 == 0xfc00 || v.segments()[0] & 0xffc0 == 0xfe80,
    }
}

impl Host {
    pub fn new(name: &str, token: Option<String>) -> Result<Host, String> {
        let bad = || format!("\"{name}\" is not a machine. Write a name like render1, 192.168.1.20:{PORT}, https://render.example.com, or here for this computer");
        let (tls, rest) = match name.split_once("://") {
            Some(("https", r)) => (true, r),
            Some(("http", r)) => (false, r),
            Some(_) => return Err(bad()),
            None => (false, name),
        };
        let rest = rest.trim_end_matches('/');
        if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_:[]".contains(&b)) || rest.starts_with('-') {
            return Err(bad());
        }
        let ported = rest.rsplit_once(':').is_some_and(|(h, p)| p.parse::<u16>().is_ok() && (!h.contains(':') || h.ends_with(']')));
        let place = if ported || tls { rest.to_string() } else { format!("{rest}:{PORT}") };
        Ok(Host { name: rest.to_string(), tls, place, token })
    }

    pub fn call(&self, method: &str, path: &str, body: Body, wait: Duration) -> Result<(u16, Vec<u8>), String> {
        if self.tls { self.over_tls(method, path, body, wait) } else { self.plain(method, path, body, wait) }
    }

    fn plain(&self, method: &str, path: &str, body: Body, wait: Duration) -> Result<(u16, Vec<u8>), String> {
        let all: Vec<SocketAddr> = self.place.to_socket_addrs().map_err(|_| format!("the name {} is not known here", self.name))?.collect();
        if let Some(far) = all.iter().find(|a| !near(a.ip())) {
            return Err(format!("{} is {}, an address on the open internet. The token and the film would travel in the open. Use https://, a private network (WireGuard, Tailscale), or an SSH tunnel: ssh -N -L {PORT}:127.0.0.1:{PORT} {} and then --on 127.0.0.1:{PORT}", self.name, far.ip(), self.name.split(':').next().unwrap_or("")));
        }
        let mut last = "no address".to_string();
        let mut s = None;
        for a in &all {
            match TcpStream::connect_timeout(a, Duration::from_secs(4)) {
                Ok(c) => {
                    s = Some(c);
                    break;
                }
                Err(e) => last = if e.kind() == std::io::ErrorKind::ConnectionRefused { "nothing listens there".into() } else { e.to_string() },
            }
        }
        let mut s = s.ok_or(last)?;
        let say = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => "no answer in time".to_string(),
            _ => format!("the connection broke ({e})"),
        };
        s.set_read_timeout(Some(wait)).and_then(|_| s.set_write_timeout(Some(wait))).and_then(|_| s.set_nodelay(true)).map_err(say)?;
        let long = match &body {
            Body::None => 0,
            Body::Bytes(b) => b.len() as u64,
            Body::File(f) => std::fs::metadata(f).map_err(|e| e.to_string())?.len(),
        };
        let key = self.token.as_ref().map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        s.write_all(format!("{method} {path} HTTP/1.1\r\nHost: {}\r\n{key}Content-Length: {long}\r\nConnection: close\r\n\r\n", self.place).as_bytes()).map_err(say)?;
        let sent = match body {
            Body::None => Ok(()),
            Body::Bytes(b) => s.write_all(b),
            Body::File(f) => std::fs::File::open(f).and_then(|mut f| std::io::copy(&mut f, &mut s)).map(|_| ()),
        };
        let mut r = BufReader::new(&s);
        let answer = (|| {
            let mut line = String::new();
            r.by_ref().take(8000).read_line(&mut line).map_err(say)?;
            let code: u16 = line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or("the connection broke (no answer)")?;
            let mut size = None;
            for _ in 0..100 {
                let mut h = String::new();
                r.by_ref().take(8000).read_line(&mut h).map_err(say)?;
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    size = v.trim().parse::<u64>().ok();
                }
            }
            let size = size.ok_or("it did not answer like a postyframes server")?;
            let mut out = vec![];
            r.take(size).read_to_end(&mut out).map_err(say)?;
            if out.len() as u64 != size { Err("the connection broke in the middle of an answer".to_string()) } else { Ok((code, out)) }
        })();
        match (sent, answer) {
            (_, Ok(a)) => Ok(a),
            (Err(e), _) => Err(say(e)),
            (_, e) => e,
        }
    }

    fn over_tls(&self, method: &str, path: &str, body: Body, wait: Duration) -> Result<(u16, Vec<u8>), String> {
        let tmp = |b: &[u8]| -> Result<PathBuf, String> {
            let p = std::env::temp_dir().join(format!("postyframes-{}-{}", std::process::id(), secret()));
            std::fs::write(&p, b).map(|_| p).map_err(|e| e.to_string())
        };
        let (file, made) = match body {
            Body::None => (None, false),
            Body::Bytes(b) => (Some(tmp(b)?), true),
            Body::File(f) => (Some(f.to_path_buf()), false),
        };
        let mut c = Command::new("curl");
        c.args(["-q", "-sS", "--proto", "=https", "--connect-timeout", "6", "--max-time", &wait.as_secs().max(5).to_string(), "-w", "%{http_code}", "-H", "Expect:", "-K", "-"]);
        if let Some(f) = &file {
            c.arg("-T").arg(f);
        }
        let run = c.args(["-X", method]).arg(format!("https://{}{path}", self.place)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let done = run.map_err(|_| "https needs curl, and curl was not found".to_string()).and_then(|mut run| {
            let mut to = run.stdin.take().ok_or("curl did not start")?;
            if let Some(t) = &self.token {
                to.write_all(format!("header = \"Authorization: Bearer {t}\"\n").as_bytes()).map_err(|e| e.to_string())?;
            }
            drop(to);
            run.wait_with_output().map_err(|e| e.to_string())
        });
        if made && let Some(f) = &file {
            let _ = std::fs::remove_file(f);
        }
        let o = done?;
        let cut = o.stdout.len().saturating_sub(3);
        let code: u16 = String::from_utf8_lossy(&o.stdout[cut..]).parse().unwrap_or(0);
        if !o.status.success() || code == 0 {
            return Err(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("no answer").trim_start_matches("curl: ").to_string());
        }
        Ok((code, o.stdout[..cut].to_vec()))
    }
}

pub fn secret() -> String {
    use std::hash::{BuildHasher, Hasher};
    (0..4).map(|i| {
        let mut h = std::hash::RandomState::new().build_hasher();
        h.write_u64(i);
        format!("{:016x}", h.finish())
    }).collect()
}

pub struct Ask {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub heads: Vec<(String, String)>,
    pub size: u64,
}

impl Ask {
    pub fn read(r: &mut BufReader<&TcpStream>) -> Result<Ask, (u16, String)> {
        let start = Instant::now();
        let mut left = 16_000u64;
        let mut line = || -> Result<String, (u16, String)> {
            let mut l = String::new();
            let n = r.by_ref().take(left).read_line(&mut l).map_err(|_| (400, "the request can't be read".to_string()))?;
            left -= n as u64;
            if n == 0 || !l.ends_with('\n') || start.elapsed() > Duration::from_secs(20) {
                return Err((400, "the request is not complete".into()));
            }
            Ok(l.trim_end().to_string())
        };
        let first = line()?;
        let mut it = first.split(' ');
        let (method, target) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
        if !target.starts_with('/') || !it.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
            return Err((400, "the request can't be read".into()));
        }
        let mut heads = vec![];
        loop {
            let l = line()?;
            if l.is_empty() {
                break;
            }
            let (k, v) = l.split_once(':').ok_or((400, "a header has no colon".to_string()))?;
            heads.push((k.to_ascii_lowercase(), v.trim().to_string()));
        }
        if heads.iter().any(|h| h.0 == "transfer-encoding") {
            return Err((411, "send the body with a Content-Length".into()));
        }
        let sizes: Vec<&String> = heads.iter().filter(|h| h.0 == "content-length").map(|h| &h.1).collect();
        let size = match sizes[..] {
            [] => 0,
            [n] => n.parse().map_err(|_| (400, "the Content-Length is not a number".to_string()))?,
            _ => return Err((400, "there are two lengths".into())),
        };
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        let query = query.split('&').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.to_string(), b.to_string())).collect();
        Ok(Ask { method, path: path.to_string(), query, heads, size })
    }

    pub fn head(&self, name: &str) -> Option<&str> {
        self.heads.iter().find(|h| h.0 == name).map(|h| h.1.as_str())
    }

    pub fn value(&self, name: &str) -> &str {
        self.query.iter().find(|q| q.0 == name).map_or("", |q| q.1.as_str())
    }
}

pub fn answer(s: &TcpStream, code: u16, kind: &str, body: &[u8]) -> std::io::Result<()> {
    answer_with(s, code, kind, "", body)
}

pub fn answer_with(mut s: &TcpStream, code: u16, kind: &str, more: &str, body: &[u8]) -> std::io::Result<()> {
    let word = match code {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        429 => "Too Many Requests",
        507 => "Insufficient Storage",
        _ => "Error",
    };
    write!(s, "HTTP/1.1 {code} {word}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n{more}Connection: close\r\n\r\n", body.len())?;
    s.write_all(body)?;
    s.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_addresses_are_near() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.0.9", "172.20.0.2", "100.101.1.1", "::1", "fd00::1", "::ffff:10.0.0.1"] {
            assert!(near(a.parse().unwrap()), "{a}");
        }
        for a in ["8.8.8.8", "172.32.0.1", "100.128.0.1", "2606:4700::1", "0.0.0.0", "::ffff:8.8.8.8"] {
            assert!(!near(a.parse().unwrap()), "{a}");
        }
        assert!(Host::new("http://8.8.8.8", None).unwrap().call("GET", "/", Body::None, Duration::from_secs(1)).unwrap_err().contains("ssh -N -L"));
        for bad in ["ftp://x", "-x", "a b", "", "x/../y"] {
            assert!(Host::new(bad, None).is_err(), "{bad}");
        }
    }
}
