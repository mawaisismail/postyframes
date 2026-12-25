use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub struct Pace(Vec<[f64; 2]>);

const HOW: &str = "speed must be a number from 0.1 to 8, or a list of speeds with their times, like speed=\"1 0s, 3 1s\"";

impl Pace {
    pub fn flat(v: f64) -> Pace {
        Pace(vec![[0.0, v]])
    }

    pub fn read(text: &str) -> Result<Pace, String> {
        let speed = |v: &str| v.trim().parse::<f64>().ok().filter(|v| (0.1..=8.0).contains(v)).ok_or(HOW.to_string());
        if !text.contains(',') && text.split_whitespace().count() < 2 {
            return speed(text).map(Pace::flat);
        }
        let mut all: Vec<[f64; 2]> = vec![];
        for part in text.split(',').map(str::trim) {
            let (v, t) = part.split_once(char::is_whitespace).ok_or_else(|| format!("speed=\"{text}\": \"{part}\" needs a speed and the time it is reached, like \"3 1s\""))?;
            let (v, t) = (speed(v)?, crate::style::seconds(t.trim()).map_err(|m| format!("speed: {m}"))?);
            if t < 0.0 || all.last().is_some_and(|l| l[0] > t) {
                return Err(format!("speed=\"{text}\": the times must go up, and \"{part}\" comes before the one in front of it"));
            }
            all.push([t, v]);
        }
        if all.len() < 2 {
            return Err(format!("speed=\"{text}\" has only one speed. Say where it starts too, like speed=\"1 0s, {text}\""));
        }
        Ok(Pace(all))
    }

    pub fn plain(&self) -> Option<f64> {
        self.0.iter().all(|p| p[1] == self.0[0][1]).then_some(self.0[0][1])
    }

    pub fn points(&self) -> &[[f64; 2]] {
        &self.0
    }

    pub fn at(&self, t: f64) -> f64 {
        let k = self.0.partition_point(|p| p[0] <= t);
        match (k.checked_sub(1).map(|k| self.0[k]), self.0.get(k)) {
            (None, _) => self.0[0][1],
            (Some(a), None) => a[1],
            (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]),
        }
    }

    pub fn place(&self, t: f64) -> f64 {
        let first = self.0[0];
        if t <= first[0] || self.0.len() == 1 {
            return t * first[1];
        }
        let mut sum = first[0] * first[1];
        for w in self.0.windows(2) {
            let ([a, _], [b, to]) = (w[0], w[1]);
            if t < b {
                return sum + (w[0][1] + self.at(t)) / 2.0 * (t - a);
            }
            sum += (w[0][1] + to) / 2.0 * (b - a);
        }
        let last = self.0[self.0.len() - 1];
        sum + (t - last[0]) * last[1]
    }

    pub fn when(&self, place: f64) -> f64 {
        let first = self.0[0];
        if place <= first[0] * first[1] || self.0.len() == 1 {
            return place / first[1];
        }
        let mut left = place - first[0] * first[1];
        for w in self.0.windows(2) {
            let ([a, from], [b, to]) = (w[0], w[1]);
            let all = (from + to) / 2.0 * (b - a);
            if left < all {
                return a + 2.0 * left / (from + (from * from + 2.0 * (to - from) / (b - a) * left).sqrt());
            }
            left -= all;
        }
        let last = self.0[self.0.len() - 1];
        last[0] + left / last[1]
    }

    pub fn told(&self, begin: f64, into: impl Fn(f64) -> f64) -> String {
        if let Some(v) = self.plain() {
            return format!("speed {v}");
        }
        let mut out = String::from("speed ");
        for (k, p) in self.0.iter().enumerate() {
            let _ = write!(out, "{}{} at {:.2} s ({:.2} s of the file)", if k > 0 { ", " } else { "" }, p[1], begin + p[0], into(p[0]));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Pace;

    #[test]
    fn the_place_is_the_sum_of_the_speed_and_leads_back_to_the_time() {
        for text in ["1 0s, 3 1s", "1 0.8s, 0.25 1.2s, 0.25 2.2s, 2 2.6s", "8 0s, 0.1 500ms, 8 0.5s, 1 3s", "0.5 1s, 0.5 2s"] {
            let p = Pace::read(text).unwrap();
            let (mut sum, step) = (0.0, 1e-4);
            for k in 0..40_000 {
                let t = k as f64 * step;
                if k % 500 == 0 {
                    assert!((p.place(t) - sum).abs() < 2e-3, "{text} at {t}: {} is not {sum}", p.place(t));
                    assert!((p.when(p.place(t)) - t).abs() < 1e-9, "{text} at {t}: back at {}", p.when(p.place(t)));
                }
                sum += p.at(t + step / 2.0) * step;
            }
        }
    }

    #[test]
    fn one_speed_is_a_plain_product() {
        for v in [0.1, 0.7, 1.0, 1.4, 8.0] {
            let p = Pace::read(&v.to_string()).unwrap();
            for t in [0.0, 0.0333, 1.7, 61.3] {
                assert_eq!((p.place(t), p.when(t)), (t * v, t / v));
            }
        }
    }

    #[test]
    fn a_ramp_that_is_not_clear_is_refused_with_the_way_to_write_it() {
        for (text, says) in [("fast", "speed=\"1 0s, 3 1s\""), ("9", "from 0.1 to 8"), ("1 0s, 0 1s", "from 0.1 to 8"), ("1, 3 1s", "\"1\" needs a speed and the time"), ("1 0s, 3 1", "is not a time"), ("1 2s, 3 1s", "the times must go up"), ("3 1s", "like speed=\"1 0s, 3 1s\""), ("1 0s,", "needs a speed and the time"), ("NaN", "from 0.1 to 8")] {
            let m = Pace::read(text).unwrap_err();
            assert!(m.contains(says), "{text}: {m}");
        }
    }
}
