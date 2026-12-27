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
    use rquickjs::{CatchResultExt, CaughtError, Coerced, Context, Ctx, Exception, Function, Runtime, Value, qjs};
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::{CStr, CString, c_char, c_void};
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    const LONG: &str = "it ran longer than 10 s. A film script must finish quickly: no endless loops";
    const CHAIN: &str = "its promises start each other without end. Stop the chain, or wait for the next frame with requestAnimationFrame";
    const FULL: &str = "it used more than 512 MB of memory. Work with less data at once";

    pub fn plain(e: CaughtError) -> String {
        let text = e.to_string();
        let text = text.trim().trim_start_matches("Error:").trim();
        if text.contains("interrupted") {
            return LONG.into();
        }
        text.lines().take(3).collect::<Vec<_>>().join(" ")
    }

    pub struct Files {
        dir: PathBuf,
        names: RefCell<HashMap<String, String>>,
        texts: RefCell<HashMap<String, String>>,
    }

    pub struct Js {
        ctx: Context,
        rt: Runtime,
        said: Rc<RefCell<String>>,
        deadline: Rc<RefCell<Instant>>,
        lost: Rc<RefCell<Vec<String>>>,
        cut: Rc<Cell<bool>>,
        files: Box<Files>,
    }

    fn place(base: &str, asked: &str, names: &HashMap<String, String>) -> String {
        let near = || names.iter().filter(|(k, _)| k.ends_with('/') && asked.starts_with(k.as_str())).max_by_key(|(k, _)| k.len()).map(|(k, v)| format!("{v}{}", &asked[k.len()..]));
        let (from, name) = match names.get(asked).cloned().or_else(near) {
            Some(file) => ("", file),
            None if asked.starts_with('.') => (base.rsplit_once('/').map_or("", |b| b.0), asked.to_string()),
            None => return asked.to_string(),
        };
        if name.contains("://") || name.starts_with('/') {
            return name;
        }
        let mut parts: Vec<&str> = from.split('/').filter(|p| !p.is_empty()).collect();
        for p in name.split('/') {
            match p {
                "" | "." => {}
                ".." if parts.last().is_some_and(|l| *l != "..") => {
                    parts.pop();
                }
                p => parts.push(p),
            }
        }
        parts.join("/")
    }

    unsafe extern "C" fn settle(ctx: *mut qjs::JSContext, base: *const c_char, name: *const c_char, files: *mut c_void) -> *mut c_char {
        let files = unsafe { &*(files as *const Files) };
        let (base, asked) = unsafe { (CStr::from_ptr(base).to_string_lossy(), CStr::from_ptr(name).to_string_lossy()) };
        let file = CString::new(place(&base, &asked, &files.names.borrow())).unwrap_or_default();
        unsafe { qjs::js_strdup(ctx, file.as_ptr()) }
    }

    unsafe extern "C" fn module(ctx: *mut qjs::JSContext, name: *const c_char, files: *mut c_void) -> *mut qjs::JSModuleDef {
        let files = unsafe { &*(files as *const Files) };
        let asked = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
        let file = asked.clone();
        let got = if file.contains("://") || file.starts_with("//") {
            Err(format!("import \"{asked}\": modules load from files in the film's folder, not from the web. Save the module next to the film and write import ... from \"./name.js\""))
        } else {
            crate::film::fetch(&files.dir, &file).map_err(|m| if file.starts_with('.') || file.contains('/') || file.ends_with(".js") || file.ends_with(".mjs") { format!("import: {m}") } else { format!("import \"{asked}\": a bare name needs a file. Save the library's ES module build next to the film and write import ... from \"./{asked}.js\", or name it once: <script type=\"importmap\">{{\"imports\": {{\"{asked}\": \"./{asked}.js\"}}}}</script>") })
        };
        let code = match got {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(m) => {
                let m = CString::new(m).unwrap_or_default();
                unsafe { qjs::JS_ThrowReferenceError(ctx, c"%s".as_ptr(), m.as_ptr()) };
                return std::ptr::null_mut();
            }
        };
        let source = CString::new(code.replace('\0', "")).unwrap_or_default();
        files.texts.borrow_mut().insert(asked, code);
        unsafe {
            let made = qjs::JS_Eval(ctx, source.as_ptr(), source.as_bytes().len() as _, name, (qjs::JS_EVAL_TYPE_MODULE | qjs::JS_EVAL_FLAG_COMPILE_ONLY) as _);
            if qjs::JS_IsException(made) {
                return std::ptr::null_mut();
            }
            let at = qjs::JS_VALUE_GET_PTR(made) as *mut qjs::JSModuleDef;
            qjs::JS_FreeValue(ctx, made);
            at
        }
    }

    impl Js {
        pub fn new(prelude: &str) -> Option<Js> {
            let rt = Runtime::new().ok()?;
            rt.set_memory_limit((512.0 * 1024.0 * 1024.0 * super::share().1) as usize);
            rt.set_max_stack_size(4 * 1024 * 1024);
            let deadline = Rc::new(RefCell::new(Instant::now() + Duration::from_secs(10)));
            let watch = deadline.clone();
            let cut = Rc::new(Cell::new(false));
            let mark = cut.clone();
            rt.set_interrupt_handler(Some(Box::new(move || {
                let late = Instant::now() > *watch.borrow();
                mark.set(mark.get() || late);
                late
            })));
            let ctx = Context::full(&rt).ok()?;
            let said = Rc::new(RefCell::new(String::new()));
            ctx.with(|ctx| {
                let out = said.clone();
                if let Ok(f) = Function::new(ctx.clone(), move |s: Coerced<String>| out.borrow_mut().push_str(&s.0)) {
                    let _ = ctx.globals().set("emit", f);
                }
                let _ = ctx.eval::<(), _>(prelude);
            });
            let files = Box::new(Files { dir: PathBuf::from("."), names: RefCell::default(), texts: RefCell::default() });
            Some(Js { rt, ctx, said, deadline, lost: Rc::default(), cut, files })
        }

        pub fn page(&mut self, code: &[(&str, &str)], dir: &std::path::Path) -> Result<(), String> {
            self.files.dir = dir.to_path_buf();
            let at: *const Files = &*self.files;
            let lost = self.lost.clone();
            self.rt.set_host_promise_rejection_tracker(Some(Box::new(move |ctx: Ctx, _, reason: Value, handled| {
                if handled {
                    lost.borrow_mut().pop();
                } else {
                    let caught = CaughtError::from_error(&ctx, ctx.throw(reason));
                    lost.borrow_mut().push(caught.to_string());
                }
            })));
            let home = dir.to_path_buf();
            self.ctx.with(|ctx| {
                unsafe { qjs::JS_SetModuleLoaderFunc(qjs::JS_GetRuntime(ctx.as_raw().as_ptr()), Some(settle), Some(module), at as *mut c_void) };
                let ruler = RefCell::new(None);
                let f = Function::new(ctx.clone(), move |ctx: Ctx, op: String, a: Coerced<String>, b: Coerced<String>| crate::script::native(&op, &a.0, &b.0, &home, &ruler).map_err(|m| Exception::throw_message(&ctx, &m))).map_err(|e| e.to_string())?;
                ctx.globals().set("__native", f).map_err(|e| e.to_string())
            })?;
            for (name, text) in code {
                self.file(text, name, 1, false)?;
            }
            Ok(())
        }

        pub fn import(&mut self, name: String, file: String) {
            self.files.names.borrow_mut().insert(name, file);
        }

        fn whole<T>(&self, made: Result<T, String>) -> Result<T, String> {
            let cut = self.cut.take();
            made.and_then(|v| if cut { Err(LONG.into()) } else { Ok(v) })
        }

        fn wrong(&self, said: String) -> String {
            let said = said.trim().to_string();
            if said.contains("interrupted") {
                return LONG.into();
            }
            if said.contains("out of memory") || said.contains("generated by quickjs: Null") {
                return FULL.into();
            }
            let mut lines = said.lines();
            let first = lines.next().unwrap_or("").trim_start_matches("PageError: ").trim_start_matches("Error: ").trim().to_string();
            let spot = |l: &str| {
                let l = l.trim().trim_end_matches(')');
                let l = l.rsplit(['(', ' ']).next()?;
                let mut p = l.rsplitn(3, ':');
                let (c, n, f) = (p.next()?.parse::<usize>().ok()?, p.next()?.parse::<usize>().ok()?, p.next()?.to_string());
                (f != "page.js" && f != "canvas.js" && f != "eval_script").then_some((f, n, c))
            };
            let all: Vec<(String, usize, usize)> = lines.filter_map(spot).collect();
            let hint = self.ctx.with(|ctx| {
                let page: rquickjs::Object = ctx.globals().get("__page").ok()?;
                page.get::<_, Function>("hint").ok()?.call::<_, String>((first.clone(),)).ok()
            }).filter(|h| !h.is_empty()).unwrap_or(first);
            let mut out = hint.trim_end_matches('.').to_string();
            if let Some((f, n, c)) = all.first() {
                let near = self.files.texts.borrow().get(f).and_then(|t| t.lines().nth(n - 1).map(|l| {
                    let l: Vec<char> = l.chars().collect();
                    let (a, b) = (c.saturating_sub(30).min(l.len()), (c + 30).min(l.len()));
                    l[a..b].iter().collect::<String>().trim().to_string()
                })).unwrap_or_default();
                out += &format!(". It happened in {f} line {n}{}", if near.is_empty() { String::new() } else { format!(": {near}") });
                if let Some((_, n, _)) = all.iter().find(|x| x.0 == "film").filter(|_| f != "film") {
                    out += &format!(". Your line: {n}");
                }
            }
            out
        }

        pub fn file(&mut self, code: &str, name: &str, line: usize, module: bool) -> Result<(), String> {
            self.files.texts.borrow_mut().insert(name.to_string(), "\n".repeat(line - 1) + code);
            let source = CString::new(code.replace('\0', "")).unwrap_or_default();
            let label = CString::new(name).unwrap_or_default();
            let made: Result<(), String> = self.ctx.with(|ctx| {
                let kind = if module { qjs::JS_EVAL_TYPE_MODULE } else { qjs::JS_EVAL_TYPE_GLOBAL };
                let mut how = qjs::JSEvalOptions { version: 1, eval_flags: kind as _, filename: label.as_ptr(), line_num: line as _ };
                let v = unsafe { qjs::JS_Eval2(ctx.as_raw().as_ptr(), source.as_ptr(), source.as_bytes().len() as _, &mut how) };
                if unsafe { qjs::JS_IsException(v) } {
                    return Err(CaughtError::from_error(&ctx, rquickjs::Error::Exception).to_string());
                }
                drop(unsafe { Value::from_raw(ctx.clone(), v) });
                Ok(())
            });
            made.map_err(|m| {
                let said = self.wrong(m);
                let more = if module || name != "film" { "" } else { super::waits(said.split(". It happened in").next().unwrap_or(""), &said) };
                said + more
            })?;
            self.settle()
        }

        pub fn settle(&mut self) -> Result<(), String> {
            let mut jobs = 0;
            let made = self.finish(&mut jobs).map_err(|m| if m == FULL && jobs > 500_000 { CHAIN.into() } else { m });
            self.whole(made)
        }

        fn finish(&mut self, jobs: &mut usize) -> Result<(), String> {
            loop {
                *jobs += 1;
                let (more, left) = self.ctx.with(|ctx| unsafe {
                    let mut at = std::ptr::null_mut();
                    let more = qjs::JS_ExecutePendingJob(qjs::JS_GetRuntime(ctx.as_raw().as_ptr()), &mut at);
                    let left = qjs::JS_HasException(ctx.as_raw().as_ptr()).then(|| CaughtError::from_error(&ctx, rquickjs::Error::Exception).to_string());
                    (more, left)
                });
                if Instant::now() > *self.deadline.borrow() {
                    return Err(LONG.into());
                }
                if let Some(m) = left.map(|m| self.wrong(m)).filter(|m| more < 0 || m == FULL) {
                    return Err(m);
                }
                if more < 0 {
                    return Err("a promise failed".into());
                }
                if more == 0 {
                    break;
                }
                if *jobs >= 1_000_000 {
                    return Err(CHAIN.into());
                }
            }
            let bad = self.lost.borrow_mut().drain(..).next();
            bad.map_or(Ok(()), |m| Err(self.wrong(m)))
        }

        pub fn ask(&mut self, name: &str, a: f64, b: f64, text: Option<&str>) -> Result<String, String> {
            let made = self.ctx.with(|ctx| {
                let page: rquickjs::Object = ctx.globals().get("__page").map_err(|e| e.to_string())?;
                let f: Function = page.get(name).map_err(|e| e.to_string())?;
                let v = match text {
                    Some(t) => f.call::<_, Value>((t,)),
                    None => f.call::<_, Value>((a, b)),
                };
                let v = v.catch(&ctx).map_err(|e| e.to_string())?;
                Ok(v.get::<Coerced<String>>().map(|s| s.0).unwrap_or_default())
            });
            let made = made.map_err(|m: String| self.wrong(m));
            self.whole(made)
        }

        pub fn allow(&mut self, secs: u64) {
            *self.deadline.borrow_mut() = Instant::now() + Duration::from_secs(secs).mul_f64(super::share().0);
        }

        pub fn eval(&mut self, code: &str) -> Result<String, String> {
            self.said.borrow_mut().clear();
            let made = self.ctx.with(|ctx| ctx.eval::<(), _>(code).catch(&ctx).map_err(plain));
            self.whole(made)?;
            Ok(self.said.borrow().clone())
        }

        pub fn has(&mut self, name: &str) -> bool {
            self.ctx.with(|ctx| ctx.globals().get::<_, Value>(name).ok().is_some_and(|v| v.is_function()))
        }

        pub fn call(&mut self, name: &str, t: f64, k: usize) -> Result<Option<String>, String> {
            let made = self.ctx.with(|ctx| {
                let f: Function = ctx.globals().get::<_, Value>(name).ok().and_then(|v| v.into_function()).ok_or_else(|| "not a function".to_string())?;
                let v: Value = f.call((t, k)).catch(&ctx).map_err(plain)?;
                if v.is_undefined() || v.is_null() {
                    return Ok(None);
                }
                v.as_string().and_then(|s| s.to_string().ok()).map(Some).ok_or_else(|| "must return the shapes as a string".to_string())
            });
            self.whole(made)
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native(op: &str, a: &str, b: &str, dir: &std::path::Path, ruler: &std::cell::RefCell<Option<crate::film::Ruler>>) -> Result<String, String> {
    use vello_cpu::kurbo::{BezPath, ParamCurve, ParamCurveArclen, Shape};
    let path = || BezPath::from_svg(a).map_err(|e| format!("the path can't be read: {e}"));
    let part = |want: f64| -> Result<(f64, f64, f64), String> {
        let (mut gone, mut last) = (0.0, (0.0, 0.0));
        for s in path()?.segments() {
            let long = s.arclen(1e-3);
            last = (s.end().x, s.end().y);
            if gone + long >= want {
                let p = s.eval(if long > 0.0 { s.inv_arclen((want - gone).max(0.0), 1e-3) } else { 0.0 });
                return Ok((want, p.x, p.y));
            }
            gone += long;
        }
        Ok((gone, last.0, last.1))
    };
    match op {
        "say" => {
            eprintln!("the film's script says ({a}): {}", b.chars().take(400).collect::<String>());
            Ok(String::new())
        }
        "color" => {
            let [r, g, b, a] = crate::style::color(a)?.to_rgba8().to_u8_array();
            Ok(if a == 255 { format!("rgb({r}, {g}, {b})") } else { format!("rgba({r}, {g}, {b}, {})", (a as f64 / 255.0 * 1000.0).round() / 1000.0) })
        }
        "file" => crate::film::fetch(dir, a).map(|b| String::from_utf8_lossy(&b).into_owned()),
        "image" => {
            let bytes = crate::film::fetch(dir, a)?;
            let (p, _) = crate::film::pixels(&bytes).ok_or_else(|| format!("the picture {}", crate::film::unread(&bytes, a)))?;
            Ok(format!("{} {}", p.width(), p.height()))
        }
        "length" => Ok(format!("{:.4}", part(f64::INFINITY)?.0)),
        "point" => part(b.parse::<f64>().unwrap_or(0.0).max(0.0)).map(|p| format!("{:.4} {:.4}", p.1, p.2)),
        "box" => path().map(|p| p.bounding_box()).map(|r| format!("{} {} {} {}", r.x0, r.y0, r.x1, r.y1)),
        "ink" => {
            let mut held = ruler.borrow_mut();
            let r = held.get_or_insert_with(|| crate::film::Ruler::new(dir));
            let v: serde_json::Value = serde_json::from_str(b).unwrap_or_default();
            Ok(r.ink(a, v[1].as_str().unwrap_or("Inter"), v[2].as_str().unwrap_or("400"), v[3].as_bool().unwrap_or(false), v[4].as_str().unwrap_or("")).map_or(String::new(), |r| format!("{:.3} {:.3} {:.3} {:.3}", r.x0, r.y0, r.x1, r.y1)))
        }
        "text" => {
            let mut held = ruler.borrow_mut();
            let r = held.get_or_insert_with(|| crate::film::Ruler::new(dir));
            let v: serde_json::Value = serde_json::from_str(b).unwrap_or_default();
            Ok(r.wide(a, v[0].as_f64().unwrap_or(16.0), v[1].as_str().unwrap_or("Inter"), v[2].as_str().unwrap_or("400"), v[3].as_bool().unwrap_or(false), v[4].as_str().unwrap_or("")).to_string())
        }
        "layout" => {
            let (src, dir) = (a.to_string(), dir.to_path_buf());
            let old = crate::film::OLD.with_borrow(|o| o.clone());
            let only = crate::film::ONLY.with_borrow(|o| o.clone());
            std::thread::spawn(move || {
                crate::film::OLD.set(old);
                crate::film::ONLY.set(only);
                crate::clear::QUICK.set(true);
                crate::film::measure(&src, &dir)
            }).join().map_err(|_| "the page could not be measured".to_string())?
        }
        _ => Err(format!("{op} is not known")),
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

fn scripts(src: &str) -> impl Iterator<Item = (&str, &str)> {
    src.match_indices("<script").filter_map(move |(i, _)| {
        let close = i + src[i..].find('>')?;
        let end = close + src[close..].find("</script>")?;
        Some((&src[i..close], &src[close + 1..end]))
    })
}

fn bare(src: &str) -> String {
    let mut out = src.to_string();
    for (open, close) in [("<script", "</script>"), ("<draw", ">"), ("<canvas", "</canvas>")] {
        while let Some(i) = out.find(open) {
            let end = out[i..].find(close).map_or(out.len(), |e| i + e + close.len());
            out.replace_range(i..end, "");
        }
    }
    out
}

const PAGE: [&str; 17] = ["document", "window", "requestAnimationFrame", "setTimeout", "setInterval", "performance", "eachFrame", "fetch", "gsap", "anime", "d3.select", "jQuery", "getComputedStyle", "addEventListener", "navigator", "console", "import("];

fn naked(text: &str) -> Option<String> {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut open: Vec<usize> = vec![];
    let mut quoted = false;
    let mut i = 0;
    while i < c.len() {
        if quoted {
            match (c[i], c.get(i + 1)) {
                ('\\', _) => i += 1,
                ('`', _) => quoted = false,
                ('$', Some('{')) => {
                    out.push('(');
                    open.push(0);
                    quoted = false;
                    i += 1;
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        match (c[i], c.get(i + 1)) {
            ('/', Some('/')) => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            ('/', Some('*')) => {
                i = (i + 2..c.len()).find(|k| c[*k] == '*' && c.get(k + 1) == Some(&'/'))? + 2;
                out.push(' ');
                continue;
            }
            (q @ ('"' | '\''), _) => {
                i += 1;
                while *c.get(i).filter(|x| **x != '\n')? != q {
                    i += if c[i] == '\\' { 2 } else { 1 };
                }
                out.push_str("\"\"");
            }
            ('`', _) => {
                quoted = true;
                out.push_str("\"\"");
            }
            ('/', _) => {
                let last = out.trim_end();
                let word = last.rsplit(|x: char| !(x.is_alphanumeric() || x == '_' || x == '$')).next().unwrap_or("");
                let divides = if word.is_empty() { last.ends_with([')', ']', '}', '"']) } else { !["return", "typeof", "case", "in", "of", "void", "delete", "do", "else", "yield", "await"].contains(&word) };
                if divides {
                    out.push('/');
                } else {
                    let mut set = false;
                    i += 1;
                    while *c.get(i).filter(|x| **x != '\n')? != '/' || set {
                        match c[i] {
                            '\\' => i += 1,
                            '[' => set = true,
                            ']' => set = false,
                            _ => {}
                        }
                        i += 1;
                    }
                    out.push_str("\"\"");
                }
            }
            ('{', _) => {
                open.iter_mut().last().into_iter().for_each(|n| *n += 1);
                out.push('{');
            }
            ('}', _) if open.last() == Some(&0) => {
                open.pop();
                quoted = true;
                out.push(')');
            }
            ('}', _) => {
                open.iter_mut().last().into_iter().for_each(|n| *n -= 1);
                out.push('}');
            }
            (x, _) => out.push(x),
        }
        i += 1;
    }
    (!quoted && open.is_empty()).then_some(out)
}

fn paged(src: &str) -> bool {
    scripts(src).any(|(tag, text)| {
        let code = naked(text);
        let text = code.as_deref().unwrap_or(text);
        let word = |w: &str| text.match_indices(w).any(|(i, _)| !text[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$') && !text[i + w.len()..].starts_with(|c: char| c.is_alphanumeric() && !w.ends_with('(') || c == '_'));
        matches!(attr(tag, "type"), Some("module" | "importmap")) || PAGE.iter().any(|w| word(w))
    })
}

fn missing(m: &str) -> bool {
    m.contains("is not defined") && ["document", "window", "self", "navigator", "location", "setTimeout", "setInterval", "clearTimeout", "requestAnimationFrame", "performance", "console", "HTMLElement", "Element", "Node", "SVGElement", "Event", "CustomEvent", "Image", "fetch", "queueMicrotask", "getComputedStyle", "structuredClone", "Intl", "XMLHttpRequest", "gsap"].iter().any(|w| m.contains(&format!("{w} is not defined")) || m.contains(&format!("'{w}'")))
}

#[cfg(target_arch = "wasm32")]
fn play(_: &str, _: &std::path::Path) -> Result<String, (String, String)> {
    Err(("<script>".into(), "this film's scripts build or change elements over time, and the web library can't run those itself. Make the page with `postyframes embed film.html --live`: it runs the scripts first and ships the finished film".into()))
}

#[cfg(test)]
thread_local! {
    static SHARE: std::cell::Cell<(f64, f64)> = const { std::cell::Cell::new((1.0, 1.0)) };
}

#[cfg(test)]
fn share() -> (f64, f64) {
    SHARE.get()
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn share() -> (f64, f64) {
    (1.0, 1.0)
}

#[cfg(not(target_arch = "wasm32"))]
fn play(src: &str, dir: &std::path::Path) -> Result<String, (String, String)> {
    use serde_json::Value;
    let place = |p: &str| { let p = p.to_string(); move |m: String| (p, m) };
    let start = std::time::Instant::now();
    let mut js = engine::Js::new(PRELUDE).ok_or_else(|| ("<script>".to_string(), "JavaScript could not start".to_string()))?;
    js.page(&[("canvas.js", include_str!("canvas.js")), ("page.js", include_str!("page.js"))], dir).map_err(place("<script>"))?;
    let run = |js: &mut engine::Js, owner: f64, j: &Value| -> Result<(), (String, String)> {
        let (n, kind) = (j["n"].as_f64().unwrap_or(0.0), j["kind"].as_str().unwrap_or(""));
        let line = j["line"].as_u64().unwrap_or(1).max(1) as usize;
        let name = j["src"].as_str().map_or(format!("<script> at line {line}"), |s| format!("<script src=\"{s}\">"));
        js.allow(10);
        js.ask("begin", owner, n, None).map_err(place(&name))?;
        let code = match j["src"].as_str() {
            Some(file) if file.contains("://") || file.starts_with("//") => return Err((name, "scripts load from files in the film's folder, not from the web. Save the library next to the film".into())),
            Some(file) if kind != "data" => Some(crate::film::fetch(dir, file).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(place(&name))?),
            _ => None,
        };
        match kind {
            "draw" => js.allow(20),
            "importmap" => {
                let v: Value = serde_json::from_str(j["text"].as_str().unwrap_or("")).map_err(|e| (name.clone(), format!("the import map is not JSON: {e}")))?;
                v["imports"].as_object().into_iter().flatten().for_each(|(k, f)| js.import(k.clone(), f.as_str().unwrap_or("").trim_start_matches("./").to_string()));
            }
            _ => {}
        }
        match (kind, code) {
            ("draw", _) => { js.ask("draw", n, 0.0, None).map_err(place("<draw>"))?; }
            ("script" | "module", Some(c)) => js.file(&c, j["src"].as_str().unwrap_or("").trim_start_matches("./"), 1, kind == "module").map_err(place(&name))?,
            ("script" | "module", None) => js.file(j["text"].as_str().unwrap_or(""), "film", line, kind == "module").map_err(place(&name))?,
            _ => {}
        }
        js.ask("end", 0.0, 0.0, None).map_err(place(&name))?;
        Ok(())
    };
    let list = |t: &str| serde_json::from_str::<Value>(t).unwrap_or_default();
    let head = js.ask("open", 0.0, 0.0, Some(src)).map_err(place("<script>"))?;
    for j in list(&head).as_array().into_iter().flatten() {
        run(&mut js, -1.0, j)?;
    }
    let plan = list(&js.ask("scenes", 0.0, 0.0, None).map_err(place("<script>"))?);
    let (fps, total) = (plan["fps"].as_f64().unwrap_or(30.0), plan["total"].as_f64().unwrap_or(0.0));
    let scenes: Vec<Value> = plan["scenes"].as_array().cloned().unwrap_or_default();
    let mut next = 0;
    let wait = |js: &mut engine::Js, until: f64| -> Result<(), (String, String)> {
        js.allow(10);
        let at = move |m: String| ("<script>".to_string(), format!("{m} (a timer before {until:.2} s)"));
        while js.ask("next", until, 0.0, None).map_err(at)? == "1" {
            js.settle().map_err(at)?;
        }
        Ok(())
    };
    let frames = (total * fps).ceil() as usize;
    for f in 0..frames {
        let t = f as f64 / fps;
        let mut fresh = false;
        while let Some(s) = scenes.get(next).filter(|s| s["start"].as_f64().unwrap_or(0.0) <= t + 1e-9) {
            let from = s["start"].as_f64().unwrap_or(0.0);
            wait(&mut js, from)?;
            for j in s["jobs"].as_array().into_iter().flatten() {
                run(&mut js, next as f64, j)?;
            }
            next += 1;
            fresh = true;
        }
        if !fresh && js.ask("idle", 0.0, 0.0, None).map_err(place("<script>"))? == "true" {
            continue;
        }
        wait(&mut js, t)?;
        let at = move |m: String| ("<script>".to_string(), format!("{m} (while drawing {t:.2} s)"));
        js.allow(10);
        js.ask("frame", f as f64, 0.0, None).map_err(at)?;
        while js.ask("turn", 0.0, 0.0, None).map_err(at)? != "0" {
            js.settle().map_err(at)?;
        }
        js.ask("record", f as f64, 0.0, None).map_err(at)?;
        if start.elapsed().as_secs() > 180 {
            return Err(("<script>".into(), format!("the scripts of this film needed more than 180 s up to second {t:.1} of the film. Do less work in each frame")));
        }
    }
    js.allow(20);
    js.ask("close", 0.0, 0.0, None).map_err(place("<script>"))
}

pub fn expand(src: &str, dir: &std::path::Path, bad: &mut Vec<(String, String)>) -> String {
    if !src.contains("<script") && !src.contains("<draw") {
        return src.to_string();
    }
    let page = |bad: &mut Vec<(String, String)>| play(src, dir).inspect(|s| if let Some(f) = std::env::var_os("PF_DUMP") { let _ = std::fs::write(f, s); }).unwrap_or_else(|e| {
        bad.push(e);
        bare(src)
    });
    if paged(src) || std::env::var_os("PF_PAGE").is_some() {
        return page(bad);
    }
    let before = bad.len();
    let out = write(src, dir, bad);
    let library = scripts(src).any(|(tag, _)| attr(tag, "src").is_some_and(|f| !f.contains("://") && crate::film::fetch(dir, f).is_ok()));
    if bad.len() > before && library || bad[before..].iter().any(|b| missing(&b.1)) {
        bad.truncate(before);
        return page(bad);
    }
    out
}

#[cfg(target_arch = "wasm32")]
const NO_PAGE: &str = r#"
for (const [on, names] of [[typeof Document === "function" && Document.prototype, ["createElement", "createElementNS", "createTextNode", "querySelector", "querySelectorAll", "getElementById"]], [globalThis, ["requestAnimationFrame", "setTimeout", "setInterval"]]])
  for (const k of on ? names : []) on[k] = () => { throw new Error(`${k} builds or changes elements over time, and the web library can't run that itself. Make the page with: postyframes embed film.html --live`); };
"#;
#[cfg(not(target_arch = "wasm32"))]
const NO_PAGE: &str = "";

fn one(from: &str) -> (&str, usize) {
    let Some(close) = from.find('>') else { return (from, from.len()) };
    let tail = if from[..close].ends_with('/') { close + 1 } else { from[close..].find("</draw>").map_or(close + 1, |e| close + e + 7) };
    (&from[..close], tail)
}

fn draw(js: &mut engine::Js, tag: &str, fps: f64, out: &mut String, groups: &mut usize, bad: &mut Vec<(String, String)>) {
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
                    *out += &format!("<g data-draw=\"{name}\"{kept}>");
                    let (mut k, mut was) = (0, "-".to_string());
                    while k < all.len() {
                        let mut j = k + 1;
                        while j < all.len() && all[j] == all[k] {
                            j += 1;
                        }
                        if !all[k].trim().is_empty() {
                            *groups += 1;
                            let gone = if j < all.len() { format!("+{j}") } else { "-".into() };
                            *out += &format!("<g data-pf=\"w{groups} +{k} {gone} {was}\">{}</g>", all[k]);
                            was = format!("w{groups}");
                        }
                        k = j;
                    }
                    *out += "</g>";
                }
                Err(m) => bad.push(("<draw>".into(), m)),
            }
        }
    }
}

fn waits(said: &str, line: &str) -> &'static str {
    let slip = ["nexpected", "xpecting", "await"].iter().any(|w| said.contains(w)) && !said.contains("JSON");
    if slip && word_in(line, "await") { " (await outside an async function needs <script type=\"module\">)" } else { "" }
}

fn word_in(line: &str, word: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).any(|w| w == word)
}

fn spotted(m: &str, src: &str) -> String {
    let line = m.split_once("eval_script:").and_then(|x| x.1.split(':').next()?.parse::<usize>().ok());
    let Some(n) = line.filter(|n| *n > 0) else { return m.to_string() };
    let said = m.split("    at ").next().unwrap_or(m).trim();
    let near: String = src.lines().nth(n - 1).unwrap_or("").trim().chars().take(60).collect();
    format!("{said}{}. It happened in film line {n}{}", waits(said, src.lines().nth(n - 1).unwrap_or("")), if near.is_empty() { String::new() } else { format!(": {near}") })
}

fn write(src: &str, dir: &std::path::Path, bad: &mut Vec<(String, String)>) -> String {
    let Some(mut js) = engine::Js::new(&format!("{PRELUDE}{NO_PAGE}")) else {
        bad.push(("<script>".into(), "this page gives the engine no JavaScript: hand it the pf imports (see the guide) or make the page with `postyframes embed --live`".into()));
        return src.to_string();
    };
    let fps = src.find("<film").and_then(|i| attr(&src[i..i + src[i..].find('>').unwrap_or(0)], "fps")).and_then(|v| v.parse::<f64>().ok()).unwrap_or(30.0);
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    let mut drawn_groups = 0;
    let own = scripts(src).all(|(tag, _)| attr(tag, "src").is_none());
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
                None => Ok("\n".repeat(src[..src.len() - rest.len() + close + 1].matches('\n').count()) + inline),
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
                Ok(said) => {
                    let mut more = said.as_str();
                    while let Some(i) = more.find("<draw") {
                        out.push_str(&more[..i]);
                        let (tag, tail) = one(&more[i..]);
                        draw(&mut js, tag, fps, &mut out, &mut drawn_groups, bad);
                        more = &more[i + tail..];
                    }
                    out.push_str(more);
                }
                Err(m) => bad.push(("<script>".into(), if own { spotted(&m, src) } else { m })),
            }
            rest = &rest[end + 9..];
            continue;
        }
        draw(&mut js, tag, fps, &mut out, &mut drawn_groups, bad);
        rest = &rest[i + one(&rest[i..]).1..];
    }
    out + rest
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod limits {
    #[test]
    fn a_script_that_is_cut_off_is_always_told() {
        let film = |code: &str| format!("<film width=\"320\" height=\"240\" fps=\"30\"><scene id=\"s\" duration=\"1s\"><p>Hi</p><script>{code}</script></scene></film>");
        let tried = |code: &str, share: (f64, f64)| {
            super::SHARE.set(share);
            let mut bad = vec![];
            super::expand(&film(code), std::path::Path::new("."), &mut bad);
            super::SHARE.set((1.0, 1.0));
            bad
        };
        let promises = "document.title; const go = () => Promise.resolve().then(go); go();";
        let caught = "document.title; const go = () => Promise.resolve().then(go).catch(() => {}); go();";
        let waits = "document.title; async function go() { for (;;) await 1; } go();";
        for code in ["document.title; while (true) {}", "function again() { setTimeout(again, 0); } again();", promises, caught, waits] {
            for k in 0..8 {
                let bad = tried(code, (0.002 + 0.0007 * k as f64, 1.0));
                assert!(bad.len() == 1 && bad[0].0.starts_with("<script>") && bad[0].1.contains("longer than 10 s"), "{code} {k}: {bad:?}");
            }
        }
        for k in 0..60 {
            let bad = tried(promises, (1.0, 0.012 + 0.0007 * k as f64));
            assert!(bad.len() == 1 && bad[0].0 == "<script> at line 1" && (bad[0].1.contains("512 MB") || bad[0].1.contains("without end")), "{k}: {bad:?}");
        }
        for share in [0.8, 0.82, 0.84, 0.86] {
            let bad = tried(promises, (6.0, share));
            assert!(bad.len() == 1 && bad[0].1.contains("without end"), "{share}: {bad:?}");
        }
        for fine in ["document.title; Promise.reject(new Error('no')).catch(() => {});", "document.title; (async () => { try { await Promise.reject(1); } catch { document.title; } })();"] {
            assert!(tried(fine, (1.0, 1.0)).is_empty(), "{fine}");
        }
    }
}
