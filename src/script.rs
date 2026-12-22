const PRELUDE: &str = r#"
(() => {
  let seed = 20261221;
  const next = () => { seed |= 0; seed = (seed + 0x6D2B79F5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  Math.random = next;
  globalThis.random = (i) => { let s = (Math.imul((i | 0) ^ 0x9E3779B9, 0x85EBCA6B) >>> 0); s = Math.imul(s ^ (s >>> 13), 0xC2B2AE35) >>> 0; return ((s ^ (s >>> 16)) >>> 0) / 4294967296; };
  const Real = Date;
  globalThis.Date = class extends Real { constructor(...a) { if (a.length === 0) { super(0); } else { super(...a); } } static now() { return 0; } };
  globalThis.mix = (a, b, p) => a + (b - a) * p;
  globalThis.clamp = (x, a, b) => Math.min(b, Math.max(a, x));
  globalThis.ramp = (t, a, b) => { const p = clamp((t - a) / (b - a), 0, 1); return p * p * (3 - 2 * p); };
})();
"#;

fn attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let at = tag.match_indices(&format!("{key}=\"")).find(|(i, _)| *i == 0 || tag[..*i].ends_with(char::is_whitespace))?.0 + key.len() + 2;
    tag[at..].split('"').next()
}

fn seconds(v: &str) -> Option<f64> {
    let v = v.trim();
    v.strip_suffix("ms").and_then(|n| n.trim().parse::<f64>().ok()).map(|n| n / 1000.0).or_else(|| v.trim_end_matches('s').trim().parse().ok())
}

#[cfg(not(target_arch = "wasm32"))]
mod engine {
    use rquickjs::{CatchResultExt, Context, Function, Runtime, Value};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

pub fn plain(e: rquickjs::CaughtError) -> String {
        let text = e.to_string();
        let text = text.trim().trim_start_matches("Error:").trim();
        if text.contains("interrupted") {
            return "it ran longer than 10 s. A film script must finish quickly: no endless loops".into();
        }
        text.lines().take(3).collect::<Vec<_>>().join(" ")
    }

    pub struct Js {
        _rt: Runtime,
        ctx: Context,
        said: Rc<RefCell<String>>,
        deadline: Rc<RefCell<Instant>>,
    }

    impl Js {
        pub fn new(prelude: &str) -> Option<Js> {
            let rt = Runtime::new().ok()?;
            rt.set_memory_limit(512 * 1024 * 1024);
            rt.set_max_stack_size(4 * 1024 * 1024);
            let deadline = Rc::new(RefCell::new(Instant::now() + Duration::from_secs(10)));
            let watch = deadline.clone();
            rt.set_interrupt_handler(Some(Box::new(move || Instant::now() > *watch.borrow())));
            let ctx = Context::full(&rt).ok()?;
            let said = Rc::new(RefCell::new(String::new()));
            ctx.with(|ctx| {
                let out = said.clone();
                if let Ok(f) = Function::new(ctx.clone(), move |s: rquickjs::Coerced<String>| out.borrow_mut().push_str(&s.0)) {
                    let _ = ctx.globals().set("emit", f);
                }
                let _ = ctx.eval::<(), _>(prelude);
            });
            Some(Js { _rt: rt, ctx, said, deadline })
        }

        pub fn allow(&mut self, secs: u64) {
            *self.deadline.borrow_mut() = Instant::now() + Duration::from_secs(secs);
        }

        pub fn eval(&mut self, code: &str) -> Result<String, String> {
            self.said.borrow_mut().clear();
            self.ctx.with(|ctx| ctx.eval::<(), _>(code).catch(&ctx).map_err(plain))?;
            Ok(self.said.borrow().clone())
        }

        pub fn has(&mut self, name: &str) -> bool {
            self.ctx.with(|ctx| ctx.globals().get::<_, Value>(name).ok().is_some_and(|v| v.is_function()))
        }

        pub fn call(&mut self, name: &str, t: f64, k: usize) -> Result<Option<String>, String> {
            self.ctx.with(|ctx| {
                let f: Function = ctx.globals().get::<_, Value>(name).ok().and_then(|v| v.into_function()).ok_or_else(|| "not a function".to_string())?;
                let v: Value = f.call((t, k)).catch(&ctx).map_err(plain)?;
                if v.is_undefined() || v.is_null() {
                    return Ok(None);
                }
                v.as_string().and_then(|s| s.to_string().ok()).map(Some).ok_or_else(|| "must return the shapes as a string".to_string())
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod engine {
    #[link(wasm_import_module = "pf")]
    unsafe extern "C" {
        fn js_start(at: *const u8, len: usize) -> i32;
        fn js_eval(at: *const u8, len: usize) -> i32;
        fn js_has(at: *const u8, len: usize) -> i32;
        fn js_call(at: *const u8, len: usize, t: f64, k: u32) -> i32;
        fn js_read(at: *mut u8);
    }

    fn back(n: i32) -> Result<String, String> {
        let len = if n < 0 { (-n - 1) as usize } else { n as usize };
        let mut buf = vec![0u8; len];
        if len > 0 {
            unsafe { js_read(buf.as_mut_ptr()) };
        }
        let text = String::from_utf8_lossy(&buf).into_owned();
        if n < 0 { Err(text) } else { Ok(text) }
    }

    pub struct Js;

    impl Js {
        pub fn new(prelude: &str) -> Option<Js> {
            (unsafe { js_start(prelude.as_ptr(), prelude.len()) } >= 0).then_some(Js)
        }

        pub fn allow(&mut self, _: u64) {}

        pub fn eval(&mut self, code: &str) -> Result<String, String> {
            back(unsafe { js_eval(code.as_ptr(), code.len()) })
        }

        pub fn has(&mut self, name: &str) -> bool {
            unsafe { js_has(name.as_ptr(), name.len()) == 1 }
        }

        pub fn call(&mut self, name: &str, t: f64, k: usize) -> Result<Option<String>, String> {
            let n = unsafe { js_call(name.as_ptr(), name.len(), t, k as u32) };
            if n == 0 {
                return Ok(None);
            }
            back(n).map(Some)
        }
    }
}

pub fn expand(src: &str, dir: &std::path::Path, bad: &mut Vec<(String, String)>) -> String {
    if !src.contains("<script") && !src.contains("<draw") {
        return src.to_string();
    }
    let Some(mut js) = engine::Js::new(PRELUDE) else {
        bad.push(("<script>".into(), "this page gives the engine no JavaScript: hand it the pf imports (see the guide) or make the page with `postyframes embed --live`".into()));
        return src.to_string();
    };
    let fps = src.find("<film").and_then(|i| attr(&src[i..i + src[i..].find('>').unwrap_or(0)], "fps")).and_then(|v| v.parse::<f64>().ok()).unwrap_or(30.0);
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    loop {
        let s = rest.find("<script");
        let d = rest.find("<draw");
        let Some(i) = [s, d].into_iter().flatten().min() else { break };
        out.push_str(&rest[..i]);
        let Some(close) = rest[i..].find('>').map(|e| i + e) else { break };
        let tag = &rest[i..close];
        if Some(i) == s {
            let Some(end) = rest[close..].find("</script>").map(|e| close + e) else {
                bad.push(("<script>".into(), "has no </script>".into()));
                rest = &rest[close + 1..];
                continue;
            };
            let inline = &rest[close + 1..end];
            let loaded = match attr(tag, "src") {
                Some(file) if file.contains("://") || file.starts_with("//") => Err(format!("<script src=\"{file}\">: scripts load from files in the film's folder, not from the web. Save the library next to the film")),
                Some(file) => crate::film::fetch(dir, file).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|m| format!("<script src>: {m}")),
                None => Ok(inline.to_string()),
            };
            let code = match loaded {
                Ok(c) => c,
                Err(m) => {
                    bad.push(("<script>".into(), m));
                    rest = &rest[end + 9..];
                    continue;
                }
            };
            js.allow(10);
            match js.eval(&code) {
                Ok(said) => out.push_str(&said),
                Err(m) => bad.push(("<script>".into(), m)),
            }
            rest = &rest[end + 9..];
            continue;
        }
        let tail = if tag.ends_with('/') { close + 1 } else { rest[close..].find("</draw>").map_or(close + 1, |e| close + e + 7) };
        let name = attr(tag, "js").unwrap_or("");
        let scene = out.rfind("<scene").map(|k| &out[k..k + out[k..].find('>').unwrap_or(0)]);
        let length = attr(tag, "for").or_else(|| scene.and_then(|t| attr(t, "duration"))).and_then(seconds);
        match (name.is_empty(), length) {
            (true, _) => bad.push(("<draw>".into(), "needs js=\"name\": the name of a function(t, frame) that returns svg shapes as a string".into())),
            (_, None) => bad.push(("<draw>".into(), format!("js=\"{name}\" needs a length: put it in a <scene duration=\"4s\"> or give for=\"4s\""))),
            (false, Some(length)) => {
                let frames = (length * fps).round().max(1.0) as usize;
                js.allow(20);
                let drawn: Result<Vec<String>, String> = if !js.has(name) {
                    Err(format!("js=\"{name}\" is not a function. Define it in a <script> before: function {name}(t, frame) {{ return `<circle cx=\"${{100 + 50 * t}}\" cy=\"100\" r=\"40\" fill=\"#e4572e\"/>` }}"))
                } else {
                    (0..frames)
                        .map(|k| match js.call(name, k as f64 / fps, k) {
                            Ok(v) => Ok(v.unwrap_or_default()),
                            Err(m) if m.contains("must return") => Err(format!("{name}(t) must return the shapes as a string, like `<circle .../>`")),
                            Err(m) => Err(format!("{name}(t = {:.2}): {m}", k as f64 / fps)),
                        })
                        .collect()
                };
                match drawn {
                    Ok(all) => {
                        let kept: String = ["id", "class", "style", "opacity", "transform"].iter().filter_map(|k| attr(tag, k).map(|v| format!(" {k}=\"{v}\""))).collect();
                        out += &format!("<g data-draw=\"{name}\"{kept}>");
                        let mut k = 0;
                        while k < all.len() {
                            let mut j = k + 1;
                            while j < all.len() && all[j] == all[k] {
                                j += 1;
                            }
                            if !all[k].trim().is_empty() {
                                let mut shown = vec![];
                                if k > 0 {
                                    shown.push(format!("fade 0.001s linear {:.5}s both", k as f64 / fps - 0.001));
                                }
                                if j < all.len() {
                                    shown.push(format!("pf-off 0.001s linear {:.5}s forwards", j as f64 / fps - 0.001));
                                }
                                let style = if shown.is_empty() { String::new() } else { format!(" style=\"animation: {}\"", shown.join(", ")) };
                                out += &format!("<g{style}>{}</g>", all[k]);
                            }
                            k = j;
                        }
                        out += "</g>";
                    }
                    Err(m) => bad.push(("<draw>".into(), m)),
                }
            }
        }
        rest = &rest[tail..];
    }
    out + rest
}
