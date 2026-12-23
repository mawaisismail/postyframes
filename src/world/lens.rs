use super::{V3, World, dot, sub};

pub struct Focus {
    pub far: f32,
    pub wide: f32,
}

impl World {
    pub(super) fn focused(&self, t: f64, eye: V3, focus: V3, fwd: V3, h: usize) -> Option<Focus> {
        if self.blur <= 0.0 {
            return None;
        }
        let mid = dot(sub(focus, eye), fwd).max(0.05);
        let reach = |k: usize| {
            let s = &self.shots[k];
            let at = ((t - s.at).max(0.0) * super::SHOT_RATE).round() as usize;
            s.sets.iter().filter_map(|key| key.get(at.min(key.len().saturating_sub(1)))).flatten().map(|p| dot(sub(*p, eye), fwd)).fold(mid, f32::max)
        };
        let far = match self.shots.iter().rposition(|s| t >= s.at).or((!self.shots.is_empty()).then_some(0)) {
            None => mid * 1.35,
            Some(k) => {
                let (s, now) = (&self.shots[k], reach(k));
                if k > 0 && s.time > 0.0 && t < s.at + s.time { reach(k - 1).max(now) + (now - reach(k - 1).max(now)) * super::smooth(0.0, 1.0, ((t - s.at) / s.time) as f32) } else { now }
            }
        };
        Some(Focus { far: far + mid * 0.12, wide: self.blur * h as f32 * 0.011 })
    }
}

fn boxes(px: &mut Vec<[f32; 4]>, w: usize, h: usize, r: usize) {
    let mut to = vec![[0.0f32; 4]; w * h];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        let mut sum = [0.0f32; 4];
        (0..=2 * r).for_each(|i| (0..4).for_each(|c| sum[c] += row[i.saturating_sub(r).min(w - 1)][c]));
        for x in 0..w {
            to[y * w + x] = sum.map(|v| v * k);
            let (a, b) = (row[(x + r + 1).min(w - 1)], row[x.saturating_sub(r)]);
            (0..4).for_each(|c| sum[c] += a[c] - b[c]);
        }
    }
    let mut sums = vec![[0.0f32; 4]; w];
    for i in 0..=2 * r {
        let y = i.saturating_sub(r).min(h - 1);
        sums.iter_mut().zip(&to[y * w..(y + 1) * w]).for_each(|(s, v)| (0..4).for_each(|c| s[c] += v[c]));
    }
    for y in 0..h {
        let (a, b) = ((y + r + 1).min(h - 1) * w, y.saturating_sub(r) * w);
        for x in 0..w {
            px[y * w + x] = sums[x].map(|v| v * k);
            (0..4).for_each(|c| sums[x][c] += to[a + x][c] - to[b + x][c]);
        }
    }
}

pub fn soften(out: &mut [u8], near: &[f32], w: usize, h: usize, f: &Focus) {
    const STEP: usize = 4;
    let (sw, sh) = (w.div_ceil(STEP), h.div_ceil(STEP));
    let circle = |z: f32| (1.0 - f.far * z).clamp(0.0, 1.0);
    let mut small = vec![[0.0f32; 4]; sw * sh];
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let k = circle(near[y * w + x]);
            let p = &out[(y * w + x) * 4..(y * w + x) * 4 + 4];
            if k > 0.02 && p[3] == 255 {
                any = true;
                let k = (k * 4.0).min(1.0);
                let s = &mut small[y / STEP * sw + x / STEP];
                (0..3).for_each(|c| s[c] += p[c] as f32 * k);
                s[3] += k;
            }
        }
    }
    if !any {
        return;
    }
    let mut soft = small;
    let r = (f.wide / STEP as f32 / 1.6).round().max(1.0) as usize;
    boxes(&mut soft, sw, sh, r);
    let mut wide = soft.clone();
    boxes(&mut wide, sw, sh, r + r / 2);
    for y in 0..h {
        let gy = ((y as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, sh as f32 - 1.001);
        let (j, v) = (gy as usize, gy.fract());
        for x in 0..w {
            let k = circle(near[y * w + x]);
            let o = (y * w + x) * 4;
            if k <= 0.02 || out[o + 3] != 255 {
                continue;
            }
            let gx = ((x as f32 + 0.5) / STEP as f32 - 0.5).clamp(0.0, sw as f32 - 1.001);
            let (i, u) = (gx as usize, gx.fract());
            let (i2, j2) = ((i + 1).min(sw - 1), (j + 1).min(sh - 1));
            let pick = |from: &[[f32; 4]]| -> [f32; 4] {
                let (a, b, c, d) = (&from[j * sw + i], &from[j * sw + i2], &from[j2 * sw + i], &from[j2 * sw + i2]);
                [0, 1, 2, 3].map(|n| (a[n] * (1.0 - u) + b[n] * u) * (1.0 - v) + (c[n] * (1.0 - u) + d[n] * u) * v)
            };
            let (a, b) = (pick(&soft), pick(&wide));
            let far = ((k - 0.35) / 0.4).clamp(0.0, 1.0);
            let mix = [0, 1, 2, 3].map(|n| a[n] + (b[n] - a[n]) * far);
            if mix[3] <= 1e-3 {
                continue;
            }
            let share = (k / 0.3).min(1.0);
            (0..3).for_each(|c| out[o + c] = (out[o + c] as f32 + (mix[c] / mix[3] - out[o + c] as f32) * share + 0.5) as u8);
        }
    }
}
