use super::*;
use std::{
    ffi::{CStr, c_char, c_void},
    sync::{Condvar, Mutex, OnceLock, atomic::AtomicUsize},
};

type Id = *mut c_void;

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_msgSend();
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_release(x: Id);
    fn objc_autoreleasePoolPush() -> Id;
    fn objc_autoreleasePoolPop(x: Id);
}
#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> Id;
}

macro_rules! send {
    ($r:ty, $to:expr, $name:literal $(, $t:ty = $v:expr)*) => {{
        let call: unsafe extern "C" fn(Id, Id $(, $t)*) -> $r = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        call($to, sel_registerName($name.as_ptr()) $(, $v)*)
    }};
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size3(usize, usize, usize);
#[repr(C)]
#[derive(Clone, Copy)]
struct Port(f64, f64, f64, f64, f64, f64);
#[repr(C)]
#[derive(Clone, Copy)]
struct Tone(f64, f64, f64, f64);

static HELD: AtomicUsize = AtomicUsize::new(0);
static SHARE: AtomicUsize = AtomicUsize::new(SLOTS);

struct Own(Id, usize);
unsafe impl Send for Own {}
unsafe impl Sync for Own {}
impl Drop for Own {
    fn drop(&mut self) {
        unsafe { objc_release(self.0) }
        HELD.fetch_sub(self.1, Ordering::Relaxed);
    }
}
fn own(x: Id) -> Option<Own> {
    (!x.is_null()).then(|| Own(x, 0))
}

fn sized(x: Id, bytes: usize) -> Option<Own> {
    let mut x = own(x)?;
    x.1 = bytes;
    HELD.fetch_add(bytes, Ordering::Relaxed);
    Some(x)
}

#[cfg(test)]
pub fn held() -> usize {
    HELD.load(Ordering::Relaxed)
}

pub fn size(px: usize, aa: usize) -> (usize, usize) {
    ((px * aa * aa).min(MOST / PARTS + MOST / 8) * 40, px * 13 + (px * aa * aa).min(MOST / PARTS + MOST / 8) * 4 + (64 << 20))
}

pub fn share(slots: usize) {
    SHARE.store(slots, Ordering::Relaxed);
}

struct Sent(Vec<(Id, Given)>);
impl Sent {
    fn all(&mut self) -> bool {
        let mut good = true;
        for (cmd, _given) in self.0.drain(..) {
            unsafe {
                send!((), cmd, c"waitUntilCompleted");
                if send!(usize, cmd, c"status") != 4 {
                    let e = send!(Id, cmd, c"error");
                    if good {
                        because(stopped(if e.is_null() { 0 } else { send!(isize, e, c"code") }));
                    }
                    good = false;
                }
            }
        }
        good
    }
}
impl Drop for Sent {
    fn drop(&mut self) {
        self.all();
    }
}

struct Pool(Id);
impl Pool {
    fn new() -> Pool {
        Pool(unsafe { objc_autoreleasePoolPush() })
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

const SOURCE: &str = include_str!("chip.metal");
const MOST: usize = 4_400_000;
const PARTS: usize = 4;
pub const SLOTS: usize = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct GTri {
    scr: [V3; 3],
    p: [V3; 3],
    n: [V3; 3],
    rest: [V3; 3],
    uv: [[f32; 2]; 3],
    area: f32,
    who: u32,
    mat: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GThing {
    flags: u32,
    shine: f32,
    fade: f32,
    loud: f32,
    tint: V3,
    keep: u32,
    skin: u32,
    along: u32,
    grain: f32,
    snow: f32,
    top: f32,
    amp: f32,
    wave: f32,
    speed: f32,
    deep: f32,
    shore: u32,
    wet: f32,
    air: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GMat {
    color: V3,
    metal: f32,
    rough: f32,
    alpha: f32,
    cut: f32,
    flags: u32,
    tex: u32,
    holes: u32,
    w: u32,
    h: u32,
    ink: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GAir {
    sun: V3,
    sky: V3,
    sunlight: V3,
    ground: V3,
    back: V3,
    zenith: V3,
    horizon: V3,
    has: u32,
}

impl GAir {
    fn new(a: &Air) -> GAir {
        GAir { sun: a.sun, sky: a.sky, sunlight: a.sunlight, ground: a.ground, back: a.back.unwrap_or([0.0; 3]), zenith: a.zenith.unwrap_or([0.0; 3]), horizon: a.horizon, has: a.back.is_some() as u32 | (a.zenith.is_some() as u32) << 1 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GLamp {
    p: V3,
    reach: f32,
    c: V3,
    flags: u32,
    aim: V3,
    out: f32,
    full: f32,
    beam: f32,
    right: V3,
    up: V3,
    dir: V3,
    k: f32,
    size: u32,
    at: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Scene {
    eye: V3,
    look: V3,
    fwd: V3,
    right: V3,
    up: V3,
    f: f32,
    aspect: f32,
    w: u32,
    h: u32,
    ss: u32,
    bw: u32,
    bh: u32,
    from: u32,
    tall: u32,
    top: u32,
    span: u32,
    flags: u32,
    t: f32,
    faint: f32,
    cell: f32,
    bands: f32,
    bright: f32,
    haze: f32,
    spot: f32,
    dim: f32,
    stars: f32,
    blend: f32,
    air: GAir,
    was: GAir,
    next: GAir,
    key: V3,
    side: V3,
    home: f32,
    lamp: V3,
    floor: f32,
    floor_color: V3,
    floor_half: [f32; 2],
    floor_mid: [f32; 2],
    soil: V3,
    low: V3,
    n: [u32; 3],
    nook_floor: f32,
    s_right: V3,
    s_up: V3,
    s_dir: V3,
    s_centre: V3,
    reach: f32,
    soft: f32,
    size: u32,
    lamps: u32,
    halo: u32,
    fill: V3,
    pond_w: u32,
    pond_h: u32,
    panes: [[f32; 4]; 6],
}

struct Buffer {
    own: Option<Own>,
    room: usize,
}

impl Buffer {
    const fn new() -> Buffer {
        Buffer { own: None, room: 0 }
    }

    fn hold(&mut self, chip: &Chip, bytes: usize) -> Option<*mut u8> {
        if self.own.is_none() || bytes > self.room {
            let room = (bytes + if self.room > 0 { bytes / 4 } else { 0 }).max(256).next_multiple_of(16384);
            self.own = None;
            self.own = sized(unsafe { send!(Id, chip.device.0, c"newBufferWithLength:options:", usize = room, usize = 0) }, room);
            self.room = room;
            if self.own.is_none() {
                because(FULL.into());
            }
        }
        let p = unsafe { send!(*mut u8, self.own.as_ref()?.0, c"contents") };
        (!p.is_null()).then_some(p)
    }

    fn put<T: Copy>(&mut self, chip: &Chip, from: &[T]) -> Option<()> {
        let bytes = std::mem::size_of_val(from);
        let p = self.hold(chip, bytes)?;
        unsafe { std::ptr::copy_nonoverlapping(from.as_ptr().cast(), p, bytes) };
        Some(())
    }

    fn id(&self) -> Id {
        self.own.as_ref().map_or(std::ptr::null_mut(), |x| x.0)
    }
}

const TRIS: usize = 0;
const THINGS: usize = 1;
const NEAR: usize = 2;
const MID: usize = 3;
const FAR: usize = 4;
const DEPTH: usize = 5;
const FINE: usize = 6;
const ROUGH: usize = 7;
const LEAST: usize = 8;
const LAMPS: usize = 9;
const CONES: usize = 10;
const OUT: usize = 11;
const KEPT: usize = 12;
const HALO: usize = 13;
const POND: usize = 14;
const FAR_AWAY: usize = 15;
const LEFT: usize = 16;
const KINDS: usize = 17;

struct Sheets {
    size: (usize, usize),
    vis: Own,
    depth: Own,
    px: Own,
    lens: Option<Own>,
    more: Option<[Own; 2]>,
}

struct Slot {
    buffers: [Buffer; KINDS],
    shadow: Option<Arc<ShadowMap>>,
    nook: Option<Arc<Nook>>,
}

struct Parts<'a>(&'a Own, Own);

impl Parts<'_> {
    fn new(library: &Own, everyday: bool) -> Option<Parts<'_>> {
        unsafe {
            let set = own(send!(Id, objc_getClass(c"MTLFunctionConstantValues".as_ptr()), c"new"))?;
            send!((), set.0, c"setConstantValue:type:atIndex:", *const c_void = (&raw const everyday).cast(), usize = 53, usize = 0);
            Some(Parts(library, set))
        }
    }

    fn get(&self, name: &CStr) -> Option<Own> {
        unsafe { own(send!(Id, self.0.0, c"newFunctionWithName:constantValues:error:", Id = text(name), Id = self.1.0, *mut Id = std::ptr::null_mut())) }
    }
}

fn kernel(device: &Own, parts: &Parts, name: &CStr) -> Option<Own> {
    unsafe { own(send!(Id, device.0, c"newComputePipelineStateWithFunction:error:", Id = parts.get(name)?.0, *mut Id = std::ptr::null_mut())) }
}

fn drawer(device: &Own, parts: &Parts, name: &CStr, colours: &[usize]) -> Option<Own> {
    unsafe {
        let d = own(send!(Id, objc_getClass(c"MTLRenderPipelineDescriptor".as_ptr()), c"new"))?;
        send!((), d.0, c"setVertexFunction:", Id = parts.get(c"corner")?.0);
        send!((), d.0, c"setFragmentFunction:", Id = parts.get(name)?.0);
        send!((), d.0, c"setDepthAttachmentPixelFormat:", usize = DEEP);
        let all = send!(Id, d.0, c"colorAttachments");
        for (i, c) in colours.iter().enumerate() {
            send!((), send!(Id, all, c"objectAtIndexedSubscript:", usize = i), c"setPixelFormat:", usize = *c);
        }
        own(send!(Id, device.0, c"newRenderPipelineStateWithDescriptor:error:", Id = d.0, *mut Id = std::ptr::null_mut()))
    }
}

struct Passes {
    clear: Own,
    paint: Own,
    rest: Own,
}

fn passes(device: &Own, parts: &Parts) -> Option<Passes> {
    let one = |name: &CStr| {
        let _pool = Pool::new();
        if name == c"see_through" { drawer(device, parts, name, &[HALF, HALF, HALF]) } else { kernel(device, parts, name) }
    };
    let (clear, paint, rest) = std::thread::scope(|s| {
        let (paint, rest) = (s.spawn(|| one(c"paint")), s.spawn(|| one(c"rest")));
        (one(c"see_through"), paint.join().ok().flatten(), rest.join().ok().flatten())
    });
    Some(Passes { clear: clear?, paint: paint?, rest: rest? })
}

struct Chip {
    device: Own,
    queue: Own,
    solid: Own,
    holed: Own,
    usual: Passes,
    everyday: OnceLock<Option<Passes>>,
    finish: Own,
    shine: Own,
    deeper: Own,
    seen: Own,
    table: Buffer,
    slots: Mutex<Vec<Slot>>,
    sheets: Mutex<Vec<Arc<Sheets>>>,
    free: Condvar,
    library: Own,
}

pub struct Skins(OnceLock<Option<Fixed>>);
impl Default for Skins {
    fn default() -> Self {
        Skins(OnceLock::new())
    }
}

struct Fixed {
    mats: Buffer,
    tex: Buffer,
    holes: Buffer,
    first: Vec<u32>,
}

static CHIP: OnceLock<Option<Chip>> = OnceLock::new();

const FULL: &str = "its memory is too small for this film";

fn stopped(code: isize) -> String {
    match code {
        2 => "a picture took it too long".into(),
        8 => FULL.into(),
        11 => "the driver lost it".into(),
        n => format!("its driver reported error {n}"),
    }
}

pub fn prepare() {
    if let Some(Some(chip)) = CHIP.get() {
        chip.everyday();
    }
}

pub fn ready() -> bool {
    CHIP.get_or_init(Chip::new).is_some()
}

fn text(s: &CStr) -> Id {
    unsafe { send!(Id, objc_getClass(c"NSString".as_ptr()), c"stringWithUTF8String:", *const c_char = s.as_ptr()) }
}

const ID: usize = 53;
const DEEP: usize = 252;
const HALF: usize = 115;

impl Chip {
    fn new() -> Option<Chip> {
        if std::env::var("PF_DRAW").is_ok_and(|v| v == "no-chip") {
            return None;
        }
        let _pool = Pool::new();
        unsafe {
            let device = own(MTLCreateSystemDefaultDevice())?;
            if !send!(bool, device.0, c"supportsFamily:", isize = 1007) {
                return None;
            }
            let options = own(send!(Id, objc_getClass(c"MTLCompileOptions".as_ptr()), c"new"))?;
            send!((), options.0, c"setFastMathEnabled:", bool = false);
            let source = std::ffi::CString::new(SOURCE).ok()?;
            let mut why: Id = std::ptr::null_mut();
            let library = own(send!(Id, device.0, c"newLibraryWithSource:options:error:", Id = text(&source), Id = options.0, *mut Id = &mut why));
            if library.is_none() && std::env::var("PF_DRAW").is_ok_and(|v| v == "chip") {
                let said = send!(Id, why, c"localizedDescription");
                let said = send!(*const c_char, said, c"UTF8String");
                if !said.is_null() {
                    eprintln!("{}", CStr::from_ptr(said).to_string_lossy());
                }
            }
            let library = library?;
            let general = Parts::new(&library, false)?;
            let test = |write: bool| {
                let d = own(send!(Id, objc_getClass(c"MTLDepthStencilDescriptor".as_ptr()), c"new"))?;
                send!((), d.0, c"setDepthCompareFunction:", usize = 4);
                send!((), d.0, c"setDepthWriteEnabled:", bool = write);
                own(send!(Id, device.0, c"newDepthStencilStateWithDescriptor:", Id = d.0))
            };
            let blank = || Slot { buffers: [const { Buffer::new() }; KINDS], shadow: None, nook: None };
            let mut chip = Chip {
                queue: own(send!(Id, device.0, c"newCommandQueue"))?,
                solid: drawer(&device, &general, c"solid", &[ID])?,
                holed: drawer(&device, &general, c"holed", &[ID])?,
                usual: passes(&device, &general)?,
                everyday: OnceLock::new(),
                finish: kernel(&device, &general, c"finish")?,
                shine: kernel(&device, &general, c"shine_out")?,
                deeper: test(true)?,
                seen: test(false)?,
                table: Buffer::new(),
                slots: Mutex::new((0..SLOTS).map(|_| blank()).collect()),
                sheets: Mutex::new(vec![]),
                free: Condvar::new(),
                library,
                device,
            };
            let mut table = Buffer::new();
            table.put(&chip, super::super::shades())?;
            chip.table = table;
            Some(chip)
        }
    }

    fn sheet(&self, format: usize, (w, h): (usize, usize)) -> Option<Own> {
        unsafe {
            let d = send!(Id, objc_getClass(c"MTLTextureDescriptor".as_ptr()), c"texture2DDescriptorWithPixelFormat:width:height:mipmapped:", usize = format, usize = w, usize = h, bool = false);
            send!((), d, c"setStorageMode:", usize = 2);
            send!((), d, c"setUsage:", usize = if format == HALF { 7 } else { 5 });
            let made = sized(send!(Id, self.device.0, c"newTextureWithDescriptor:", Id = d), w * h * if format == HALF { 8 } else { 4 });
            if made.is_none() {
                because(FULL.into());
            }
            made
        }
    }

    fn sheets(&self, size: (usize, usize), clear: bool, lens: bool) -> Option<Arc<Sheets>> {
        let mut all = self.sheets.lock().ok()?;
        if let Some(i) = all.iter().position(|s| s.size == size && (s.more.is_some() || !clear) && (s.lens.is_some() || !lens)) {
            let s = all.remove(i);
            all.push(s.clone());
            return Some(s);
        }
        all.retain(|s| s.size != size);
        if all.len() > 1 {
            all.remove(0);
        }
        let half = || self.sheet(HALF, size);
        let more = if clear { Some([half()?, half()?]) } else { None };
        let lens = if lens { Some(half()?) } else { None };
        let made = Arc::new(Sheets { size, vis: self.sheet(ID, size)?, depth: self.sheet(DEEP, size)?, px: half()?, lens, more });
        all.push(made.clone());
        Some(made)
    }

    fn everyday(&self) -> Option<&Passes> {
        self.everyday.get_or_init(|| {
            let _pool = Pool::new();
            passes(&self.device, &Parts::new(&self.library, true)?)
        }).as_ref()
    }

    fn take(&self) -> Option<Slot> {
        let mut all = self.slots.lock().ok()?;
        loop {
            if SLOTS - all.len() < SHARE.load(Ordering::Relaxed)
                && let Some(s) = all.pop()
            {
                return Some(s);
            }
            all = self.free.wait(all).ok()?;
        }
    }
}

struct Lent<'a>(&'a Chip, Option<Slot>);
impl Drop for Lent<'_> {
    fn drop(&mut self) {
        if let (Ok(mut all), Some(s)) = (self.0.slots.lock(), self.1.take()) {
            all.push(s);
        }
        self.0.free.notify_one();
    }
}

fn fixed(chip: &Chip, world: &World) -> Option<Fixed> {
    use super::super::Ink;
    let (mut mats, mut tex, mut holes, mut first) = (vec![], Vec::<V3>::new(), Vec::<u8>::new(), vec![]);
    let mut known: Vec<(*const super::super::Tex, [u32; 3])> = vec![];
    let mut inks: Vec<(*const Vec<[u8; 3]>, u32)> = vec![];
    for th in &world.things {
        first.push(mats.len() as u32);
        for m in &th.mesh.mats {
            let [at, hole, ink] = m.texture.as_ref().map_or([0; 3], |x| {
                let p = Arc::as_ptr(x);
                if let Some(k) = known.iter().find(|k| k.0 == p) {
                    return k.1;
                }
                let (from, hole) = (tex.len() as u32 * 3, holes.len() as u32);
                holes.extend(x.a.iter().flatten());
                let ink = match &x.px {
                    Ink::Full(px) => {
                        tex.extend_from_slice(px);
                        0
                    }
                    Ink::Small(px, tone) => {
                        tex.extend(tone.as_flattened().as_chunks::<3>().0);
                        let q = Arc::as_ptr(px);
                        inks.iter().find(|k| k.0 == q).map(|k| k.1).unwrap_or_else(|| {
                            let at = holes.len() as u32;
                            holes.extend_from_slice(px.as_flattened());
                            inks.push((q, at));
                            at
                        })
                    }
                };
                known.push((p, [from, hole, ink]));
                [from, hole, ink]
            });
            let x = m.texture.as_ref();
            mats.push(GMat {
                color: m.color,
                metal: m.screen.unwrap_or(m.metal),
                rough: m.rough,
                alpha: m.alpha,
                cut: m.cut.unwrap_or(0.0),
                flags: m.blend as u32 | (m.glow as u32) << 1 | (m.cut.is_some() as u32) << 2 | (x.is_some() as u32) << 3 | (x.is_some_and(|x| x.a.is_some()) as u32) << 4 | (x.is_some_and(|x| matches!(x.px, Ink::Small(..))) as u32) << 5 | (m.screen.is_some() as u32) << 7,
                tex: at,
                holes: hole,
                w: x.map_or(1, |x| x.w),
                h: x.map_or(1, |x| x.h),
                ink,
            });
        }
    }
    let mut f = Fixed { mats: Buffer::new(), tex: Buffer::new(), holes: Buffer::new(), first };
    f.mats.put(chip, &mats)?;
    f.tex.put(chip, &tex)?;
    f.holes.put(chip, &holes)?;
    Some(f)
}

pub(in super::super) fn draw(world: &World, job: &Job) -> Option<Drawn> {
    if std::env::var("PF_DRAW").is_ok_and(|v| v == "chip-fails") && job.t > 0.5 {
        return None;
    }
    let chip = CHIP.get()?.as_ref()?;
    let skins = world.skins.metal.0.get_or_init(|| fixed(chip, world)).as_ref()?;
    let _pool = Pool::new();
    let mut lent = Lent(chip, chip.take());
    let slot = lent.1.as_mut()?;
    let ss = job.ss;
    let (w, h, bw, bh) = (job.w, job.h, job.w * ss, job.h * ss);
    let span = (MOST / (bw * ss) / 8 * 8).clamp(8, h.next_multiple_of(8)).min(h);
    let tall = span.div_ceil(PARTS).next_multiple_of(8).min(span);
    let size = (bw, tall * ss);
    let clears = job.subs.iter().rev().take_while(|s| s.clear).count();
    let sheets = chip.sheets(size, clears > 0, clears > 0 && job.lenses)?;
    let (vis, depth, px) = (sheets.vis.0, sheets.depth.0, sheets.px.0);
    let kind = |s: &Sub| {
        let ms = &world.things[s.who as usize].mesh.mats;
        ms[(s.mat as usize).min(ms.len() - 1)].cut.is_some()
    };
    let solids = &job.subs[..job.subs.len() - clears];
    let holes = solids.iter().filter(|s| kind(s)).count();
    let plain = solids.len() - holes;
    let to = slot.buffers[TRIS].hold(chip, std::mem::size_of::<GTri>() * job.subs.len())?.cast::<GTri>();
    let moved = job.lits.places();
    let (mut a, mut b) = (0, plain);
    for (i, s) in job.subs.iter().enumerate() {
        let at = if i >= solids.len() {
            i
        } else if holes > 0 && kind(s) {
            b += 1;
            b - 1
        } else {
            a += 1;
            a - 1
        };
        let l = job.lits.at(s, job.extra, &moved);
        let many = world.things[s.who as usize].mesh.mats.len() as u32 - 1;
        let g = GTri { scr: s.scr, p: l.p, n: l.n, rest: l.rest, uv: l.uv, area: s.area, who: s.who, mat: (skins.first[s.who as usize] + (s.mat as u32).min(many)) | (s.mat as u32).min(255) << 24 };
        unsafe { to.add(at).write(g) };
    }
    let things: Vec<GThing> = world.things.iter().enumerate().map(|(i, th)| {
        let (sf, sea) = (th.surface.as_ref(), th.sea.as_ref());
        let flags = [th.unturned(), th.ground, th.endless, th.emit.is_some(), th.soft, th.mirror, th.flame.is_some(), sf.is_some(), sea.is_some(), job.tints[i].is_some(), th.shine.is_some(), sf.is_some_and(|s| s.snow.is_some()), job.pond.is_some_and(|p| p.on[i]), th.block == 1, th.block == 2, th.night, th.liquid, th.thin, sf.is_some_and(|s| s.along().is_some())];
        GThing {
            flags: flags.iter().enumerate().map(|(k, on)| (*on as u32) << k).sum(),
            shine: th.shine.unwrap_or(0.0),
            fade: job.fades[i],
            loud: job.loud[i],
            tint: job.tints[i].map_or([0.0; 3], |x| x.0),
            keep: job.tints[i].map_or(256, |x| x.1.min(256) as u32),
            skin: sf.map_or(0, |s| s.skin as u32),
            along: sf.map_or(0, |s| s.long as u32),
            grain: sf.map_or(1.0, |s| s.grain),
            snow: sf.and_then(|s| s.snow).unwrap_or(0.0),
            top: sf.map_or(1.0, |s| s.top),
            amp: sea.map_or(0.0, |s| s.amp),
            wave: sea.map_or(1.0, |s| s.long),
            speed: sea.map_or(0.0, |s| s.speed),
            deep: sea.map_or(0.0, |s| s.deep),
            shore: sea.is_some_and(|s| s.shore) as u32,
            wet: th.wet,
            air: th.air,
        }
    }).collect();
    slot.buffers[THINGS].put(chip, &things)?;
    if let Some(n) = job.nook.filter(|n| slot.nook.as_ref().is_none_or(|o| !Arc::ptr_eq(o, n))) {
        slot.buffers[NEAR].put(chip, &n.near)?;
        slot.buffers[MID].put(chip, &n.mid)?;
        slot.buffers[FAR].put(chip, &n.far)?;
        slot.nook = Some(n.clone());
    }
    if let Some(s) = job.shadow.filter(|n| slot.shadow.as_ref().is_none_or(|o| !Arc::ptr_eq(o, n))) {
        let many = s.size * s.size;
        let to = slot.buffers[DEPTH].hold(chip, many * 4)?;
        s.whole(unsafe { std::slice::from_raw_parts_mut(to.cast::<f32>(), many) });
        slot.buffers[FINE].put(chip, &s.fine)?;
        slot.buffers[ROUGH].put(chip, &s.rough)?;
        slot.buffers[LEAST].put(chip, &s.least)?;
        slot.shadow = Some(s.clone());
    }
    let mut cones: Vec<f32> = vec![];
    let lamps: Vec<GLamp> = job.lamps.iter().map(|l| {
        let (aim, out, full, beam) = l.aim.unwrap_or(([0.0; 3], 0.0, 1.0, 0.0));
        let mut g = GLamp { p: l.p, reach: l.reach, c: l.c, flags: l.aim.is_some() as u32 | (l.shade.is_some() as u32) << 1, aim, out, full, beam, right: [0.0; 3], up: [0.0; 3], dir: [0.0; 3], k: 1.0, size: 0, at: cones.len() as u32 };
        if let Some(s) = &l.shade {
            (g.right, g.up, g.dir, g.k, g.size) = (s.right, s.up, s.dir, s.k, s.size as u32);
            cones.extend_from_slice(&s.depth);
        }
        g
    }).collect();
    slot.buffers[LAMPS].put(chip, &lamps)?;
    slot.buffers[CONES].put(chip, &cones)?;
    if let Some(p) = job.pond {
        slot.buffers[POND].put(chip, &p.px)?;
    }
    for k in [POND, NEAR, MID, FAR, DEPTH, FINE, ROUGH, LEAST] {
        if slot.buffers[k].own.is_none() {
            slot.buffers[k].hold(chip, 256)?;
        }
    }
    let (hw, hh) = (w.div_ceil(8), h.div_ceil(8));
    let out = slot.buffers[OUT].hold(chip, w * h * 4)?;
    let kept = slot.buffers[KEPT].hold(chip, if job.glowing { w * h } else { 256 })?;
    let halo = slot.buffers[HALO].hold(chip, if job.glowing { hw * hh * 12 } else { 256 })?;
    let deep = slot.buffers[FAR_AWAY].hold(chip, if job.deep { w * h * 4 } else { 256 })?;
    let room = 16 + w * tall * (ss * ss - 1) * 4;
    let left = slot.buffers[LEFT].hold(chip, room + 16)?.cast::<u32>();
    unsafe { left.byte_add(room).copy_from_nonoverlapping([0u32, 1, 1, 0].as_ptr(), 4) };
    let air = GAir::new(job.air);
    let (floor, shadow, nook) = (job.floor, job.shadow, job.nook);
    let flags = [floor.is_some(), nook.is_some(), shadow.is_some(), job.air.haze.is_some(), job.air.spot.is_some(), job.sides.is_some(), job.glowing, job.beams, job.lenses, world.shadows, nook.is_some_and(|n| n.floor.is_some()), clears > 0, job.deep, false, job.pane.is_some()];
    let mut scene = Scene {
        eye: job.view.eye,
        look: job.view.focus,
        fwd: job.view.fwd,
        right: job.view.right,
        up: job.view.up,
        f: job.view.f,
        aspect: job.view.aspect,
        w: w as u32,
        h: h as u32,
        ss: ss as u32,
        bw: bw as u32,
        bh: bh as u32,
        from: 0,
        tall: tall as u32,
        top: 0,
        span: span as u32,
        flags: flags.iter().enumerate().map(|(k, on)| (*on as u32) << k).sum(),
        t: job.t as f32,
        faint: job.faint,
        cell: world.cell,
        bands: job.bands,
        bright: job.bright,
        haze: job.air.haze.unwrap_or(1.0),
        spot: job.air.spot.unwrap_or(1.0),
        dim: job.air.dim,
        stars: job.air.stars,
        blend: job.sides.map_or(0.0, |s| s.2),
        air,
        was: job.sides.map_or(air, |s| GAir::new(&s.0)),
        next: job.sides.map_or(air, |s| GAir::new(&s.1)),
        key: job.rig.key,
        side: job.rig.side,
        home: job.rig.home,
        lamp: job.rig.lamp,
        floor: floor.map_or(0.0, |f| f.y),
        floor_color: floor.map_or([0.0; 3], |f| f.color),
        floor_half: floor.map_or([1.0; 2], |f| f.half),
        floor_mid: floor.map_or([0.0; 2], |f| f.mid),
        soil: job.soil.unwrap_or([0.0; 3]),
        low: nook.map_or([0.0; 3], |n| n.low),
        n: nook.map_or([4; 3], |n| n.n.map(|v| v as u32)),
        nook_floor: nook.and_then(|n| n.floor).unwrap_or(0.0),
        s_right: shadow.map_or([0.0; 3], |s| s.right),
        s_up: shadow.map_or([0.0; 3], |s| s.up),
        s_dir: shadow.map_or([0.0; 3], |s| s.dir),
        s_centre: shadow.map_or([0.0; 3], |s| s.centre),
        reach: shadow.map_or(1.0, |s| s.reach),
        soft: shadow.map_or(0.1, |s| s.soft),
        size: shadow.map_or(16, |s| s.size as u32),
        lamps: lamps.len() as u32,
        halo: hw as u32,
        fill: job.fill,
        pond_w: job.pond.map_or(1, |p| p.w as u32),
        pond_h: job.pond.map_or(1, |p| p.h as u32),
        panes: job.pane.map_or([[0.0; 4]; 6], |p| p.packed()),
    };
    let airs = scene.air.has | scene.was.has | scene.next.has;
    let shown = [things.iter().fold(0, |a, x| a | x.flags), airs, lamps.iter().fold(0, |a, x| a | x.flags)];
    let rare = shown.iter().zip(super::RARE).any(|(on, rare)| on & rare != 0);
    #[cfg(test)]
    assert!(!super::super::OWN.get() || !rare, "a rare thing was drawn that the film did not declare: {shown:?}");
    let passes = if super::super::OWN.get() && !rare { chip.everyday() } else { None }.unwrap_or(&chip.usual);
    #[cfg(test)]
    super::BY.set(if std::ptr::eq(passes, &chip.usual) { "the usual shader" } else { "the small shader" });
    let b = &slot.buffers;
    let bound = [b[TRIS].id(), b[THINGS].id(), skins.mats.id(), skins.tex.id(), skins.holes.id(), b[NEAR].id(), b[MID].id(), b[FAR].id(), b[DEPTH].id(), b[FINE].id(), b[ROUGH].id(), b[LEAST].id(), b[LAMPS].id(), b[CONES].id()];
    let more = [sheets.lens.as_ref(), sheets.more.as_ref().map(|m| &m[0]), sheets.more.as_ref().map(|m| &m[1])].map(|x| x.map_or(std::ptr::null_mut(), |x| x.0));
    let mut sent = Sent(vec![]);
    for (top, from) in (0..h).step_by(span).flat_map(|top| (top..(top + span).min(h)).step_by(tall).map(move |from| (top, from))) {
        scene.top = top as u32;
        scene.from = from as u32;
        let rows = tall.min((top + span).min(h) - from);
        unsafe {
            let cmd = send!(Id, chip.queue.0, c"commandBuffer");
            if cmd.is_null() {
                return None;
            }
            let bytes = (&raw const scene).cast::<c_void>();
            let long = std::mem::size_of::<Scene>();
            let port = Port(0.0, -(((from - top) * ss) as f64), bw as f64, (span * ss) as f64, 0.0, 1.0);
            let sheet = |d: Id, i: usize, t: Id, load: usize, tone: f64| {
                let a = send!(Id, send!(Id, d, c"colorAttachments"), c"objectAtIndexedSubscript:", usize = i);
                send!((), a, c"setTexture:", Id = t);
                send!((), a, c"setLoadAction:", usize = load);
                send!((), a, c"setStoreAction:", usize = 1);
                send!((), a, c"setClearColor:", Tone = Tone(tone, tone, tone, tone));
            };
            let depths = |d: Id, load: usize| {
                let a = send!(Id, d, c"depthAttachment");
                send!((), a, c"setTexture:", Id = depth);
                send!((), a, c"setLoadAction:", usize = load);
                send!((), a, c"setStoreAction:", usize = 1);
                send!((), a, c"setClearDepth:", f64 = 0.0);
            };
            let pass = || send!(Id, objc_getClass(c"MTLRenderPassDescriptor".as_ptr()), c"renderPassDescriptor");
            let begin = |d: Id, test: Id| {
                let e = send!(Id, cmd, c"renderCommandEncoderWithDescriptor:", Id = d);
                send!((), e, c"setViewport:", Port = port);
                send!((), e, c"setDepthStencilState:", Id = test);
                send!((), e, c"setVertexBytes:length:atIndex:", *const c_void = bytes, usize = long, usize = 0);
                send!((), e, c"setFragmentBytes:length:atIndex:", *const c_void = bytes, usize = long, usize = 0);
                for (i, x) in bound.iter().enumerate() {
                    if i < 2 {
                        send!((), e, c"setVertexBuffer:offset:atIndex:", Id = *x, usize = 0, usize = i + 1);
                    }
                    send!((), e, c"setFragmentBuffer:offset:atIndex:", Id = *x, usize = 0, usize = i + 1);
                }
                send!((), e, c"setFragmentBuffer:offset:atIndex:", Id = b[POND].id(), usize = 0, usize = 18);
                e
            };
            let run = |e: Id, how: Id, from: usize, many: usize| {
                if many > 0 {
                    send!((), e, c"setRenderPipelineState:", Id = how);
                    send!((), e, c"drawPrimitives:vertexStart:vertexCount:", usize = 3, usize = from * 3, usize = many * 3);
                }
            };
            let set = |how: Id, textures: &[Id], last: Id| {
                let e = send!(Id, cmd, c"computeCommandEncoder");
                send!((), e, c"setComputePipelineState:", Id = how);
                send!((), e, c"setBytes:length:atIndex:", *const c_void = bytes, usize = long, usize = 0);
                for (i, x) in bound.iter().enumerate() {
                    send!((), e, c"setBuffer:offset:atIndex:", Id = *x, usize = 0, usize = i + 1);
                }
                send!((), e, c"setBuffer:offset:atIndex:", Id = chip.table.id(), usize = 0, usize = 15);
                send!((), e, c"setBuffer:offset:atIndex:", Id = last, usize = 0, usize = 16);
                send!((), e, c"setBuffer:offset:atIndex:", Id = b[KEPT].id(), usize = 0, usize = 17);
                send!((), e, c"setBuffer:offset:atIndex:", Id = b[POND].id(), usize = 0, usize = 18);
                send!((), e, c"setBuffer:offset:atIndex:", Id = b[FAR_AWAY].id(), usize = 0, usize = 19);
                send!((), e, c"setBuffer:offset:atIndex:", Id = b[LEFT].id(), usize = 0, usize = 20);
                for (i, x) in textures.iter().enumerate() {
                    send!((), e, c"setTexture:atIndex:", Id = *x, usize = i);
                }
                e
            };
            let work = |how: Id, textures: &[Id], size: Size3, last: Id| {
                let e = set(how, textures, last);
                send!((), e, c"dispatchThreads:threadsPerThreadgroup:", Size3 = size, Size3 = Size3(8, 4, 1));
                send!((), e, c"endEncoding");
            };
            let d = pass();
            sheet(d, 0, vis, 2, 4294967295.0);
            depths(d, 2);
            let e = begin(d, chip.deeper.0);
            run(e, chip.solid.0, 0, plain);
            run(e, chip.holed.0, plain, holes);
            send!((), e, c"endEncoding");
            let grid = Size3(w, rows, 1);
            let e = send!(Id, cmd, c"blitCommandEncoder");
            send!((), e, c"copyFromBuffer:sourceOffset:toBuffer:destinationOffset:size:", Id = b[LEFT].id(), usize = room, Id = b[LEFT].id(), usize = 0, usize = 16);
            send!((), e, c"endEncoding");
            work(passes.paint.0, &[vis, px], grid, b[OUT].id());
            if ss > 1 {
                let e = set(passes.rest.0, &[vis, px], b[OUT].id());
                send!((), e, c"dispatchThreadgroupsWithIndirectBuffer:indirectBufferOffset:threadsPerThreadgroup:", Id = b[LEFT].id(), usize = 0, Size3 = Size3(32, 1, 1));
                send!((), e, c"endEncoding");
            }
            if clears > 0 {
                if job.lenses {
                    let e = send!(Id, cmd, c"blitCommandEncoder");
                    send!((), e, c"copyFromTexture:toTexture:", Id = px, Id = more[0]);
                    send!((), e, c"endEncoding");
                }
                let d = pass();
                sheet(d, 0, px, 1, 0.0);
                sheet(d, 1, more[1], 2, -1.0);
                sheet(d, 2, more[2], 2, 0.0);
                depths(d, 1);
                let e = begin(d, chip.seen.0);
                send!((), e, c"setFragmentTexture:atIndex:", Id = more[0], usize = 0);
                run(e, passes.clear.0, solids.len(), clears);
                send!((), e, c"endEncoding");
            }
            work(chip.finish.0, &[vis, px, depth, if clears > 0 { more[2] } else { px }], grid, b[OUT].id());
            if job.glowing {
                work(chip.shine.0, &[vis, px, if clears > 0 { more[2] } else { px }], Size3(hw, rows.div_ceil(8), 1), b[HALO].id());
            }
            sent.0.push((cmd, given(job.t)));
            send!((), cmd, c"commit");
        }
    }
    if !sent.all() {
        return None;
    }
    let own = |p: *mut u8, n: usize| unsafe { std::slice::from_raw_parts(p, n) }.to_vec();
    let kept = if job.glowing { own(kept, w * h) } else { vec![] };
    let halo = if job.glowing { unsafe { std::slice::from_raw_parts(halo.cast::<[f32; 3]>(), hw * hh) }.to_vec() } else { vec![] };
    let deep = if job.deep { unsafe { std::slice::from_raw_parts(deep.cast::<f32>(), w * h) }.to_vec() } else { vec![] };
    Some(Drawn { out: own(out, w * h * 4), kept, halo, deep })
}
