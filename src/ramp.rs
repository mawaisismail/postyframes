#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    marks: Vec<Mark>,
}

#[derive(Clone, Debug, PartialEq)]
struct Mark {
    t: f64,
    speed: f64,
    far: f64,
}

pub const MOST: f64 = 8.0;
const LIKE: &str = "speed=\"1 0s, 3 1s\": the speed, then the second at which it is reached, counted from the start of the clip";

impl Ramp {
    pub fn plain(speed: f64) -> Ramp {
        Ramp { marks: vec![Mark { t: 0.0, speed, far: 0.0 }] }
    }

    pub fn read(v: &str) -> Result<Ramp, String> {
        let bad = |why: String| format!("speed=\"{v}\": {why}. Write {LIKE}");
        if let Ok(n) = v.trim().parse::<f64>() {
            return if (0.1..=MOST).contains(&n) { Ok(Ramp::plain(n)) } else { Err(format!("speed must be a number from 0.1 to {MOST}, or change over time, like {LIKE}")) };
        }
        let mut said: Vec<(f64, f64)> = vec![];
        for (k, one) in v.split(',').enumerate() {
            let words: Vec<&str> = one.split_whitespace().collect();
            let (speed, when) = match words[..] {
                [speed] if k == 0 => (speed, None),
                [speed, when] => (speed, Some(when)),
                [speed] => return Err(bad(format!("\"{speed}\" has no second"))),
                [] => return Err(bad("a part between the commas is empty".into())),
                _ => return Err(bad(format!("\"{}\" holds more than one speed and one second, put a comma between the points", one.trim()))),
            };
            let speed = speed.parse::<f64>().ok().filter(|n| (0.0..=MOST).contains(n)).ok_or_else(|| bad(format!("\"{speed}\" is not a speed from 0 (the picture stands still) to {MOST}")))?;
            let t = match when {
                None => 0.0,
                Some(w) => second(w).ok_or_else(|| bad(format!("\"{w}\" is not a time in seconds")))?,
            };
            if let Some(l) = said.last().filter(|l| t < l.0) {
                return Err(bad(format!("{t} s comes after {} s, the points go forward in time", l.0)));
            }
            said.push((t, speed));
        }
        if said[0].0 > 0.0 {
            said.insert(0, (0.0, said[0].1));
        }
        let mut marks: Vec<Mark> = vec![];
        for (t, speed) in said {
            let far = marks.last().map_or(0.0, |l| l.far + (t - l.t) * (l.speed + speed) / 2.0);
            marks.push(Mark { t, speed, far });
        }
        Ok(Ramp { marks })
    }

    pub fn changes(&self) -> bool {
        self.marks.iter().any(|m| m.speed != self.marks[0].speed)
    }

    pub fn even(&self) -> bool {
        !self.changes() && self.marks[0].speed == 1.0
    }

    pub fn slowest(&self) -> f64 {
        self.marks.iter().map(|m| m.speed).fold(f64::MAX, f64::min)
    }

    pub fn told(&self, from: f64) -> String {
        self.marks.iter().map(|m| format!("{} at {:.2} s", m.speed, from + m.t)).collect::<Vec<_>>().join(", ")
    }

    pub fn marks(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.marks.iter().map(|m| (m.t, m.speed))
    }

    fn part(&self, t: f64) -> (&Mark, Option<&Mark>) {
        let k = self.marks.partition_point(|m| m.t <= t).max(1);
        (&self.marks[k - 1], self.marks.get(k))
    }

    pub fn at(&self, t: f64) -> f64 {
        let (a, b) = self.part(t);
        let Some(b) = b else { return a.speed };
        let u = ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
        a.speed + (b.speed - a.speed) * u * u * (3.0 - 2.0 * u)
    }

    pub fn place(&self, t: f64) -> f64 {
        let (a, b) = self.part(t);
        let Some(b) = b else { return if a.t == 0.0 { a.far + t * a.speed } else { a.far + (t - a.t) * a.speed } };
        let long = b.t - a.t;
        let u = ((t - a.t) / long).clamp(0.0, 1.0);
        (a.far + long * (a.speed * u + (b.speed - a.speed) * u * u * u * (1.0 - u / 2.0))).clamp(a.far, b.far)
    }

    pub fn when(&self, place: f64) -> Option<f64> {
        let k = self.marks.partition_point(|m| m.far < place).max(1);
        let a = &self.marks[k - 1];
        let Some(b) = self.marks.get(k) else {
            return if place <= a.far { Some(a.t) } else { (a.speed > 0.0).then(|| a.t + (place - a.far) / a.speed) };
        };
        let (mut low, mut high) = (a.t, b.t);
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            if self.place(mid) < place { low = mid } else { high = mid }
        }
        Some(high)
    }
}

fn second(w: &str) -> Option<f64> {
    let n = match w.strip_suffix("ms") {
        Some(n) => n.parse::<f64>().ok()? / 1000.0,
        None => w.strip_suffix('s')?.parse().ok()?,
    };
    (n.is_finite() && n >= 0.0).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_speed_is_the_same_number_as_before() {
        for speed in [0.1, 0.7, 1.0, 1.4, 3.3, 8.0] {
            let r = Ramp::read(&speed.to_string()).unwrap();
            for k in 0..2000 {
                let t = k as f64 / 29.97;
                assert_eq!((r.place(t) * 30.0).to_bits(), (t * speed * 30.0).to_bits());
                assert_eq!((2.0 + r.when(t).unwrap()).to_bits(), (2.0 + t / speed).to_bits());
            }
        }
    }

    #[test]
    fn the_place_is_the_sum_of_the_speed_and_never_goes_back() {
        for v in ["1 0s, 3 1s", "1, 0.2 800ms, 0.2 2s, 4 2.5s", "2 0.5s, 0 1s, 0 2s, 1 2s, 8 4s", "0 0s, 1 1s"] {
            let r = Ramp::read(v).unwrap();
            let (step, mut sum, mut last) = (1e-4, 0.0, 0.0);
            for k in 0..50_000 {
                let t = k as f64 * step;
                let now = r.place(t);
                assert!(now >= last && (now - sum).abs() < 2e-3, "{v} at {t}: {now}, summed {sum}");
                (last, sum) = (now, sum + r.at(t + step / 2.0) * step);
            }
        }
        let r = Ramp::read("1 0s, 3 1s").unwrap();
        assert!((r.place(0.5) - 0.6875).abs() < 1e-12 && r.place(1.0) == 2.0 && r.place(2.0) == 5.0);
    }

    #[test]
    fn a_place_in_the_clip_is_found_again_on_the_screen() {
        let r = Ramp::read("1 0s, 0.2 1s, 0.2 2s, 3 3s").unwrap();
        for k in 0..100 {
            let p = k as f64 * 0.07;
            assert!((r.place(r.when(p).unwrap()) - p).abs() < 1e-9);
        }
        let still = Ramp::read("1 0s, 0 1s").unwrap();
        assert!(still.when(0.5).is_some() && still.when(0.6).is_none());
    }

    #[test]
    fn a_ramp_that_is_not_clear_says_how_to_write_it() {
        for (v, why) in [("fast", "\"fast\" is not a speed"), ("1 0s 3 1s", "put a comma"), ("1 0s, 3", "\"3\" has no second"), ("1 0s, 9 1s", "\"9\" is not a speed from 0"), ("1 0s, -1 1s", "\"-1\" is not a speed"), ("1 1s, 3 0.5s", "go forward"), ("0s 1, 1s 3", "\"0s\" is not a speed"), ("1 0s,", "is empty"), ("1 0s, 3 1", "\"1\" is not a time"), ("9", "from 0.1 to 8")] {
            let m = Ramp::read(v).unwrap_err();
            assert!(m.contains(why) && m.contains("speed=\"1 0s, 3 1s\""), "{v}: {m}");
        }
    }
}
