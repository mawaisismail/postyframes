use super::{Event, Give, Path, Told};
use crate::cues::{Knock, Step};
use crate::sound::Written;
use crate::rules::Spun;
use std::sync::{Arc, Mutex};

type Found = (Vec<Option<Path>>, Told);

static WORDS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn word(w: &str) -> Option<&'static str> {
    let mut all = WORDS.lock().ok()?;
    if let Some(k) = all.iter().find(|k| **k == w) {
        return Some(k);
    }
    let new: &'static str = Box::leak(w.to_string().into_boxed_str());
    all.push(new);
    Some(new)
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn whole(&mut self, mut v: u64) {
        while v > 127 {
            self.0.push(v as u8 | 128);
            v >>= 7;
        }
        self.0.push(v as u8);
    }

    fn num(&mut self, v: f64) {
        self.0.extend(v.to_bits().to_le_bytes());
    }

    fn text(&mut self, t: &str) {
        self.whole(t.len() as u64);
        self.0.extend(t.as_bytes());
    }

    fn row(&mut self, all: &[i64]) {
        let (mut a, mut b) = (0i64, 0i64);
        for v in all {
            let d = v.wrapping_sub(b.wrapping_mul(2).wrapping_sub(a));
            self.whole((d << 1 ^ d >> 63) as u64);
            (a, b) = (b, *v);
        }
    }

    fn maybe<T>(&mut self, v: &Option<T>, put: impl FnOnce(&mut Out, &T)) {
        self.0.push(v.is_some() as u8);
        if let Some(v) = v {
            put(self, v);
        }
    }

    fn list<T>(&mut self, all: &[T], put: impl Fn(&mut Out, &T)) {
        self.whole(all.len() as u64);
        all.iter().for_each(|v| put(self, v));
    }
}

struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn whole(&mut self) -> Option<u64> {
        let mut v = 0;
        for k in 0..10 {
            let b = self.take(1)?[0];
            v |= ((b & 127) as u64) << (7 * k);
            if b < 128 {
                return Some(v);
            }
        }
        None
    }

    fn count(&mut self) -> Option<usize> {
        self.whole().map(|n| n as usize).filter(|n| *n <= self.0.len())
    }

    fn num(&mut self) -> Option<f64> {
        Some(f64::from_bits(u64::from_le_bytes(self.take(8)?.try_into().ok()?)))
    }

    fn text(&mut self) -> Option<String> {
        let n = self.count()?;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }

    fn row(&mut self, n: usize) -> Option<Vec<i64>> {
        let (mut a, mut b) = (0i64, 0i64);
        (0..n).map(|_| {
            let z = self.whole()?;
            let v = ((z >> 1) as i64 ^ -((z & 1) as i64)).wrapping_add(b.wrapping_mul(2).wrapping_sub(a));
            (a, b) = (b, v);
            Some(v)
        }).collect()
    }

    fn maybe<T>(&mut self, get: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        if self.take(1)?[0] == 0 { Some(None) } else { get(self).map(Some) }
    }

    fn list<T>(&mut self, get: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..self.count()?).map(|_| get(self)).collect()
    }
}

fn flat(g: &Give) -> [f64; 7] {
    [g.off[0], g.off[1], g.off[2], g.way[0], g.way[1], g.way[2], g.tall]
}

pub fn write((paths, told): &Found) -> Vec<u8> {
    let mut o = Out::default();
    o.list(paths, |o, p| o.maybe(p, |o, p| {
        [p.here, p.com[0], p.com[1], p.com[2]].into_iter().for_each(|v| o.num(v));
        o.whole(p.steps.len() as u64);
        (0..7).for_each(|k| o.row(&p.steps.iter().map(|s| if k < 3 { s.0[k] } else { s.1[k - 3] }.to_bits() as i64).collect::<Vec<_>>()));
        o.whole(p.give.len() as u64);
        (0..7).for_each(|k| o.row(&p.give.iter().map(|g| flat(g)[k].to_bits() as i64).collect::<Vec<_>>()));
    }));
    o.list(&told.events, |o, e| {
        o.text(&e.id);
        o.text(e.what);
        o.maybe(&e.other, |o, t| o.text(t));
        o.num(e.at);
        o.num(e.speed);
    });
    [&told.lines, &told.notes].into_iter().for_each(|l| o.list(l, |o, t| o.text(t)));
    [&told.sounds, &told.quiet].into_iter().for_each(|l| o.list(l, |o, s| {
        o.text(&s.0);
        o.num(s.1);
        o.num(s.2);
        o.text(&s.3.before);
        o.text(&s.3.text);
        o.num(s.3.gain);
    }));
    o.list(&told.knocks, |o, k| {
        [&k.ids, &k.on_ids].into_iter().for_each(|l| o.list(l, |o, t| o.text(t)));
        [&k.label, &k.mine, &k.on].into_iter().for_each(|t| o.text(t));
        [&k.words, &k.on_words].into_iter().for_each(|w| o.maybe(w, |o, t| o.text(t)));
        [k.volume, k.at, k.speed, k.mass, k.size, k.side].into_iter().chain(k.spot).for_each(|v| o.num(v));
        o.list(&k.way, |o, w| [w.0, w.1, w.2[0], w.2[1], w.2[2]].into_iter().for_each(|v| o.num(v)));
        [&k.sides, &k.slip].into_iter().for_each(|l| o.list(l, |o, v| o.num(*v)));
        o.maybe(&k.far, |o, v| o.num(*v));
        o.maybe(&k.hollow, |o, v| o.0.push(*v as u8));
        o.maybe(&k.step, |o, s| {
            o.whole(s.nth as u64);
            o.0.push(s.left as u8);
            [s.load, s.down, s.along, s.turn, s.flat].into_iter().for_each(|v| o.num(v));
        });
        o.0.extend([k.rolls as u8, k.free as u8 | (k.over as u8) << 1]);
    });
    o.list(&told.limbs, |o, l| [&l.0, &l.1].into_iter().for_each(|t| o.text(t)));
    o.list(&told.nets, |o, n| {
        let wide = n.frames.first().map_or(0, Vec::len);
        o.whole(n.frames.len() as u64);
        o.whole(wide as u64);
        for i in 0..wide {
            (0..3).for_each(|k| o.row(&n.frames.iter().map(|f| f[i][k].to_bits() as i64).collect::<Vec<_>>()));
        }
        o.list(&n.met, |o, m| {
            o.num(m.0);
            o.whole(m.1 as u64);
            o.num(m.2);
        });
        o.maybe(&n.still, |o, v| o.num(*v));
        o.num(n.over);
    });
    o.0
}

pub fn read(data: &[u8]) -> Option<Found> {
    let mut i = In(data);
    let paths = i.list(|i| i.maybe(|i| {
        let (here, com) = (i.num()?, [i.num()?, i.num()?, i.num()?]);
        let rows = |i: &mut In| -> Option<Vec<[f64; 7]>> {
            let n = i.count()?;
            let all: Vec<Vec<i64>> = (0..7).map(|_| i.row(n)).collect::<Option<_>>()?;
            Some((0..n).map(|j| std::array::from_fn(|k| f64::from_bits(all[k][j] as u64))).collect())
        };
        let steps = rows(i)?.into_iter().map(|r| ([r[0], r[1], r[2]], [r[3], r[4], r[5], r[6]])).collect();
        let give = rows(i)?.into_iter().map(|r| Give { off: [r[0], r[1], r[2]], way: [r[3], r[4], r[5]], tall: r[6] }).collect();
        Some(Path { here, com, steps, give })
    }))?;
    let events = i.list(|i| Some(Event { id: i.text()?, what: word(&i.text()?)?, other: i.maybe(|i| i.text())?, at: i.num()?, speed: i.num()? }))?;
    let (lines, notes) = (i.list(|i| i.text())?, i.list(|i| i.text())?);
    let sound = |i: &mut In| Some((i.text()?, i.num()?, i.num()?, Written { before: i.text()?, text: i.text()?, gain: i.num()? }));
    let (sounds, quiet) = (i.list(sound)?, i.list(sound)?);
    let knocks = i.list(|i| {
        let (ids, on_ids) = (i.list(|i| i.text())?, i.list(|i| i.text())?);
        let (label, mine, on) = (i.text()?, i.text()?, i.text()?);
        let (words, on_words) = (i.maybe(|i| i.text())?, i.maybe(|i| i.text())?);
        let [volume, at, speed, mass, size, side] = [i.num()?, i.num()?, i.num()?, i.num()?, i.num()?, i.num()?];
        let spot = [i.num()?, i.num()?, i.num()?];
        let way = i.list(|i| Some((i.num()?, i.num()?, [i.num()?, i.num()?, i.num()?])))?;
        let (sides, slip) = (i.list(|i| i.num())?, i.list(|i| i.num())?);
        let (far, hollow) = (i.maybe(|i| i.num())?, i.maybe(|i| Some(i.take(1)?[0] != 0))?);
        let step = i.maybe(|i| Some(Step { nth: i.whole()? as usize, left: i.take(1)?[0] != 0, load: i.num()?, down: i.num()?, along: i.num()?, turn: i.num()?, flat: i.num()? }))?;
        let last = i.take(2)?;
        Some(Knock { ids, label, words, volume, mine, on, on_ids, on_words, at, speed, mass, size, spot, way, sides, slip, hollow, rolls: last[0] != 0, step, free: last[1] & 1 != 0, far, side, joint: None, over: last[1] & 2 != 0 })
    })?;
    let limbs = i.list(|i| Some((i.text()?, i.text()?)))?;
    let nets = i.list(|i| {
        let (long, wide) = (i.whole()? as usize, i.count()?);
        if long.checked_mul(wide)?.checked_mul(3)? > i.0.len() || wide == 0 && long > 1 << 20 {
            return None;
        }
        let mut frames = vec![vec![[0f32; 3]; wide]; long];
        for p in 0..wide {
            for k in 0..3 {
                i.row(long)?.into_iter().zip(&mut frames).for_each(|(v, f)| f[p][k] = f32::from_bits(v as u32));
            }
        }
        let met = i.list(|i| Some((i.num()?, i.whole()? as usize, i.num()?)))?;
        Some(Arc::new(Spun { frames, met, still: i.maybe(|i| i.num())?, over: i.num()? }))
    })?;
    i.0.is_empty().then_some((paths, Told { events, lines, notes, sounds, knocks, quiet, nets, limbs }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_comes_back_bit_for_bit() {
        let odd = [0.0, -0.0, 1.0, f64::MIN_POSITIVE, f64::MAX, f64::MIN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 1e-320, 0.1, -7.25];
        let steps = (0..odd.len()).map(|k| ([odd[k], odd[(k + 5) % 12], 1.0], [0.0, odd[(k + 3) % 12], -1.0, 0.5])).collect();
        let give = vec![super::super::WHOLE; 3];
        let paths = vec![None, Some(Path { here: 0.5, com: [1.0, -2.0, f64::NAN], steps, give }), Some(Path { here: -0.0, com: [0.0; 3], steps: vec![], give: vec![] })];
        let frames = (0..9).map(|f| (0..4).map(|p| [f as f32 * 0.37 - p as f32, if f == 4 { f32::NAN } else { -0.0 }, f32::MAX * (f % 2) as f32]).collect()).collect();
        let told = Told {
            events: vec![Event { id: "#a".into(), what: "lands", other: Some("the floor".into()), at: 1.25, speed: 3.0 }, Event { id: String::new(), what: "ends", other: None, at: 2.0, speed: 0.0 }],
            lines: vec!["  #a  lands 90°".into()],
            notes: vec![],
            sounds: vec![("#a".into(), 1.25, 0.5, Written::default())],
            knocks: vec![Knock { ids: vec!["#a".into()], words: Some("wood".into()), way: vec![(0.1, 2.0, [1.0, -0.0, 3.0])], slip: vec![0.25], hollow: Some(true), rolls: true, step: Some(Step { nth: 300, left: true, load: 0.5, down: 1.0, along: 2.0, turn: -3.0, flat: 0.04 }), far: Some(4.0), ..Default::default() }, Knock::default()],
            quiet: vec![],
            nets: vec![Arc::new(Spun { frames, met: vec![(1.0, 300, 2.0)], still: Some(4.0), over: 0.1 }), Arc::new(Spun::default())],
            limbs: vec![("#arm".into(), "#head".into())],
        };
        let data = write(&(paths, told));
        let back = read(&data).unwrap();
        assert_eq!(write(&back), data);
        assert_eq!(back.1.events[0].what, "lands");
        assert!(back.1.knocks[0].rolls && !back.1.knocks[0].free && back.1.knocks[0].slip == [0.25] && back.1.knocks[0].hollow == Some(true) && back.1.knocks[0].step.unwrap().nth == 300 && back.1.limbs[0].1 == "#head");
        let Some(p) = &back.0[1] else { panic!() };
        assert!(p.steps.iter().zip(odd).all(|(s, v)| s.0[0].to_bits() == v.to_bits()));
        assert_eq!(back.1.nets[0].frames[3][2][0].to_bits(), (3.0f32 * 0.37 - 2.0).to_bits());
        (0..data.len()).for_each(|n| assert!(read(&data[..n]).is_none(), "{n}"));
    }
}
