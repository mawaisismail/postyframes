use vello_cpu::kurbo::{Affine, Point, Rect};

#[derive(Clone, Copy, Debug)]
pub struct Space {
    m: [f64; 12],
    pub card: bool,
    far: Option<f64>,
    eye: Point,
    unit: f64,
}

const FLAT: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
pub const READ: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn times(a: &[f64; 12], b: &[f64; 12]) -> [f64; 12] {
    std::array::from_fn(|k| {
        let (r, c) = (k / 4, k % 4);
        (0..3).map(|i| a[r * 4 + i] * b[i * 4 + c]).sum::<f64>() + if c == 3 { a[r * 4 + 3] } else { 0.0 }
    })
}

impl Space {
    pub fn new(far: Option<f64>, unit: f64, eye: Point) -> Space {
        Space { m: FLAT, card: false, far: far.map(|d| d * unit), eye, unit }
    }

    pub fn turned(&self, tilt: (f64, f64), lies: Affine, o: Point) -> Space {
        let ((sx, cx), (sy, cy)) = (tilt.0.to_radians().sin_cos(), tilt.1.to_radians().sin_cos());
        let r = [cy, 0.0, sy, 0.0, sx * sy, cx, -sx * cy, 0.0, -cx * sy, sx, cx * cy, 0.0];
        let [a, b, c, d, ..] = lies.as_coeffs();
        let det = a * d - b * c;
        let u = self.unit;
        let r = if det.abs() < 1e-9 || u < 1e-9 {
            r
        } else {
            let there = [a, c, 0.0, 0.0, b, d, 0.0, 0.0, 0.0, 0.0, u, 0.0];
            let home = [d / det, -c / det, 0.0, 0.0, -b / det, a / det, 0.0, 0.0, 0.0, 0.0, 1.0 / u, 0.0];
            times(&there, &times(&r, &home))
        };
        let to = [1.0, 0.0, 0.0, o.x, 0.0, 1.0, 0.0, o.y, 0.0, 0.0, 1.0, 0.0];
        let back = [1.0, 0.0, 0.0, -o.x, 0.0, 1.0, 0.0, -o.y, 0.0, 0.0, 1.0, 0.0];
        Space { m: times(&self.m, &times(&to, &times(&r, &back))), ..*self }
    }

    pub fn held(self) -> Space {
        Space { card: true, ..self }
    }

    pub fn plane(&self) -> [f64; 9] {
        let m = &self.m;
        let k = self.far.map_or(0.0, |d| 1.0 / d);
        let w = [-m[8] * k, -m[9] * k, 1.0 - m[11] * k];
        let (ex, ey) = (self.eye.x, self.eye.y);
        [m[0] + ex * w[0], m[1] + ex * w[1], m[3] - ex + ex * w[2], m[4] + ey * w[0], m[5] + ey * w[1], m[7] - ey + ey * w[2], w[0], w[1], w[2]]
    }

    pub fn level(&self) -> bool {
        self.m.iter().zip(&FLAT).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    pub fn facing(&self) -> f64 {
        self.m[0] * self.m[5] - self.m[1] * self.m[4]
    }

    pub fn away(&self, mid: Point) -> bool {
        let p = self.plane();
        let [a, b, c, d, e, f, g, h, i] = p;
        let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
        let w = g * mid.x + h * mid.y + i;
        det * w < 0.0
    }

    pub fn thin(&self, r: Rect) -> bool {
        let p = self.plane();
        let q: Vec<(f64, f64)> = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)].iter().filter_map(|c| crate::draw::project(&p, c.0, c.1)).collect();
        if q.len() < 4 {
            return false;
        }
        let next = |i: usize| q[(i + 1) % 4];
        let area = (0..4).map(|i| q[i].0 * next(i).1 - next(i).0 * q[i].1).sum::<f64>().abs() / 2.0;
        let long = (0..4).map(|i| (next(i).0 - q[i].0).hypot(next(i).1 - q[i].1)).fold(1e-6, f64::max);
        area / long < 1.0
    }
}

pub fn leaned(tilt: (f64, f64), lies: Affine, o: Point, far: f64) -> Option<[f64; 9]> {
    let [a, b, c, d, ..] = lies.as_coeffs();
    let unit = (a * d - b * c).abs().sqrt();
    let turned = b.abs().max(c.abs()) > unit * 1e-6 || a < 0.0 || d < 0.0;
    (turned && unit > 1e-6).then(|| Space::new(Some(far / unit), unit, o).turned(tilt, lies, o).plane())
}

pub fn told(film: &crate::film::Film) -> Vec<String> {
    let step = 1.0 / film.fps.max(1) as f64;
    let mut out = vec![];
    for s in &film.scenes {
        for n in s.nodes.iter().filter(|n| n.style.solid) {
            let tilt = |t: f64| crate::draw::pose(&n.look(t), &n.moves, t, crate::draw::area(n, t)).tilt;
            let front = |x: (f64, f64)| x.0.to_radians().cos() * x.1.to_radians().cos() >= 0.0;
            let side = |f: bool| if f { "front" } else { "back" };
            let mut open: Option<(f64, String)> = None;
            let mut was = tilt(0.0);
            for k in 1..=(film.reads(s) / step).ceil() as usize {
                let t = (k as f64 * step).min(film.reads(s));
                let now = tilt(t);
                let moves = (now.0 - was.0).abs() + (now.1 - was.1).abs() > 0.02;
                if moves {
                    let line = &mut open.get_or_insert_with(|| (t - step, format!("the {}", side(front(was))))).1;
                    if front(now) != front(was) {
                        *line += &format!(" until {:.2} s, then the {}", s.start + t, side(front(now)));
                    }
                }
                if (!moves || t >= film.reads(s)) && let Some((from, line)) = open.take() {
                    let end = if moves { t } else { t - step };
                    if line.contains(" until ") {
                        out.push(format!("{} {} turns from {:.2} to {:.2} s and shows {line}", s.id, n.label, s.start + from.max(0.0), s.start + end));
                    }
                }
                was = now;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tilt: f64, own: f64) -> Space {
        let mid = Point::new(100.0, 100.0);
        Space::new(Some(800.0), 1.0, mid).turned((0.0, tilt), Affine::IDENTITY, mid).turned((0.0, own), Affine::IDENTITY, mid)
    }

    #[test]
    fn one_face_looks_at_the_viewer_at_every_angle_but_the_edge() {
        let mid = Point::new(100.0, 100.0);
        for a in (-40..80).map(|k| k as f64 * 5.0 + 1.0) {
            assert!(at(a, 0.0).away(mid) != at(a, 180.0).away(mid), "{a}");
        }
        assert!(!at(0.0, 0.0).away(mid) && at(180.0, 0.0).away(mid) && !at(180.0, 180.0).away(mid) && !at(195.0, 180.0).away(mid));
    }

    #[test]
    fn a_face_is_left_out_only_when_it_is_thinner_than_a_pixel() {
        let r = Rect::new(0.0, 0.0, 200.0, 200.0);
        assert!(at(90.0, 0.0).thin(r) && !at(89.5, 0.0).thin(r) && !at(90.5, 180.0).thin(r) && !at(0.0, 0.0).thin(r));
    }

    #[test]
    fn a_turned_parent_turns_the_axis_and_a_smaller_card_keeps_its_depth() {
        let mid = Point::new(0.0, 0.0);
        let go = |lies: Affine, p: (f64, f64)| {
            let q = lies * Point::new(p.0, p.1);
            crate::draw::project(&Space::new(Some(800.0), 1.0, mid).turned((0.0, 60.0), lies, mid).plane(), q.x, q.y).unwrap()
        };
        let (x, y) = go(Affine::IDENTITY, (100.0, 40.0));
        let (p, q) = go(Affine::rotate(0.5), (100.0, 40.0));
        let want = Affine::rotate(0.5) * Point::new(x, y);
        assert!((p - want.x).abs() < 1e-6 && (q - want.y).abs() < 1e-6, "{p} {q} {want:?}");
        let (p, q) = go(Affine::scale(0.5), (100.0, 40.0));
        assert!((p - x / 2.0).abs() < 1e-6 && (q - y / 2.0).abs() < 1e-6, "{p} {q} {x} {y}");
    }

    #[test]
    fn a_plain_tilt_changes_only_where_its_axis_is_turned() {
        let o = Point::new(50.0, 60.0);
        for lies in [Affine::IDENTITY, Affine::scale(0.4), Affine::scale_non_uniform(2.0, 0.5), Affine::translate((30.0, 9.0))] {
            assert!(leaned((10.0, 60.0), lies, o, 900.0).is_none(), "{lies:?}");
        }
        let (a, b) = (leaned((0.0, 60.0), Affine::rotate_about(std::f64::consts::FRAC_PI_2, o), o, 900.0).unwrap(), leaned((-60.0, 0.0), Affine::rotate(1e-5), o, 900.0).unwrap());
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 0.01), "{a:?} {b:?}");
    }

    #[test]
    fn a_back_turned_all_the_way_lies_flat_again() {
        assert!(at(180.0, 180.0).level() && at(0.0, 0.0).level() && !at(170.0, 180.0).level());
    }
}
