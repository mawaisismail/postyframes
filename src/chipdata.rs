use super::*;

const WORN: u32 = 1 << 23;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GTri {
    pub scr: [V3; 3],
    pub p: [V3; 3],
    pub n: [V3; 3],
    pub rest: [V3; 3],
    pub uv: [[f32; 2]; 3],
    pub area: f32,
    pub who: u32,
    pub mat: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GThing {
    pub flags: u32,
    pub shine: f32,
    pub fade: f32,
    pub loud: f32,
    pub tint: V3,
    pub keep: u32,
    pub skin: u32,
    pub along: u32,
    pub grain: f32,
    pub snow: f32,
    pub top: f32,
    pub amp: f32,
    pub wave: f32,
    pub speed: f32,
    pub deep: f32,
    pub shore: u32,
    pub wet: f32,
    pub air: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GLamp {
    pub p: V3,
    pub reach: f32,
    pub c: V3,
    pub flags: u32,
    pub aim: V3,
    pub out: f32,
    pub full: f32,
    pub beam: f32,
    pub right: V3,
    pub up: V3,
    pub dir: V3,
    pub k: f32,
    pub size: u32,
    pub at: u32,
}

fn cut_out(world: &World, job: &Job, s: &Sub) -> bool {
    let ms = &world.things[s.who as usize].mesh.mats;
    let i = (s.mat as usize).min(ms.len() - 1);
    job.worn[s.who as usize].as_ref().filter(|_| i == 0).unwrap_or(&ms[i]).cut.is_some()
}

#[derive(Clone, Copy)]
pub struct Parts {
    pub plain: usize,
    pub holes: usize,
    pub panes: usize,
    pub clears: usize,
}

pub fn parts(world: &World, job: &Job) -> Parts {
    let mut p = Parts { plain: 0, holes: 0, panes: 0, clears: 0 };
    for s in job.subs {
        *match (s.clear, world.things[s.who as usize].glass.is_some()) {
            (true, true) => &mut p.panes,
            (true, false) => &mut p.clears,
            _ if cut_out(world, job, s) => &mut p.holes,
            _ => &mut p.plain,
        } += 1;
    }
    p
}

pub fn tris_into(world: &World, job: &Job, first: &[u32], p: Parts, mut put: impl FnMut(usize, GTri)) {
    let moved = job.lits.places();
    let mut lives = 0;
    let live: Vec<Option<u32>> = job.worn.iter().map(|w| w.as_ref().map(|_| { lives += 1; lives - 1 })).collect();
    let (mut a, mut b, mut c, mut d) = (0, p.plain, p.plain + p.holes, p.plain + p.holes + p.panes);
    for s in job.subs {
        let to = match (s.clear, world.things[s.who as usize].glass.is_some()) {
            (true, true) => &mut c,
            (true, false) => &mut d,
            _ if p.holes > 0 && cut_out(world, job, s) => &mut b,
            _ => &mut a,
        };
        let at = *to;
        *to += 1;
        let l = job.lits.at(s, job.extra, &moved);
        let many = world.things[s.who as usize].mesh.mats.len() as u32 - 1;
        put(at, GTri { scr: s.scr, p: l.p, n: l.n, rest: l.rest, uv: l.uv, area: s.area, who: s.who, mat: live[s.who as usize].filter(|_| (s.mat as u32).min(many) == 0).map_or(first[s.who as usize] + (s.mat as u32).min(many), |k| k | WORN) | (s.mat as u32).min(255) << 24 });
    }
}

pub fn things_of(world: &World, job: &Job) -> Vec<GThing> {
    world
        .things
        .iter()
        .enumerate()
        .map(|(i, th)| {
            let (sf, sea) = (th.surface.as_ref(), th.sea.as_ref());
            let flags = [th.unturned(), th.ground, th.endless, th.emit.is_some(), th.soft, th.mirror, th.flame.is_some(), sf.is_some(), sea.is_some(), job.tints[i].is_some(), th.shine.is_some(), sf.is_some_and(|s| s.snow.is_some()), job.pond.is_some_and(|p| p.on[i]), th.block == 1, th.block == 2, th.night, th.liquid, th.thin, sf.is_some_and(|s| s.along().is_some())];
            GThing {
                flags: bits(&flags),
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
        })
        .collect()
}

pub fn lamps_of(job: &Job) -> (Vec<GLamp>, Vec<f32>) {
    let mut cones: Vec<f32> = vec![];
    let lamps = job
        .lamps
        .iter()
        .map(|l| {
            let (aim, out, full, beam) = l.aim.unwrap_or(([0.0; 3], 0.0, 1.0, 0.0));
            let mut g = GLamp { p: l.p, reach: l.reach, c: l.c, flags: l.aim.is_some() as u32 | (l.shade.is_some() as u32) << 1, aim, out, full, beam, right: [0.0; 3], up: [0.0; 3], dir: [0.0; 3], k: 1.0, size: 0, at: cones.len() as u32 };
            if let Some(s) = &l.shade {
                (g.right, g.up, g.dir, g.k, g.size) = (s.right, s.up, s.dir, s.k, s.size as u32);
                cones.extend_from_slice(&s.depth);
            }
            g
        })
        .collect();
    (lamps, cones)
}

pub fn bits(flags: &[bool]) -> u32 {
    flags.iter().enumerate().map(|(k, on)| (*on as u32) << k).sum()
}
