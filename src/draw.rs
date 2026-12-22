use crate::{
    formula::Now,
    film::{Aim, COUNT_RATE, Enter, Film, Frame, Frames, Glyphs, Kind, Move, Node, Scene},
    style::{Cut, Fill, Len, Style, Tf},
    vector::{Ink, fit, trim},
};
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, Mutex},
};
use vello_cpu::{
    Image, ImageSource, Pixmap, RenderContext, RenderSettings, Resources,
    color::{AlphaColor, Srgb},
    filter_effects::{EdgeMode, Filter, FilterPrimitive},
    kurbo::{Affine, BezPath, Cap, Circle, Join, Point, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke, Vec2},
    peniko::{ColorStop, Gradient, ImageQuality, ImageSampler},
};

#[derive(Clone, Debug)]
pub enum Paint {
    Solid(AlphaColor<Srgb>),
    Shade(Gradient, Affine),
}

pub enum Shape2 {
    Path(BezPath),
    Even(BezPath),
    Shadow(Rect, f32, f32),
    Line(BezPath, f64, bool),
    Pen(BezPath, Stroke),
    Glyphs(Glyphs),
    Image(Arc<Pixmap>, u64, BezPath, Affine),
    Clip(std::path::PathBuf, u64, usize, BezPath, Affine),
}

pub enum Op {
    Layer(f32),
    Blur(f32, Affine),
    Glow([f64; 3], AlphaColor<Srgb>, Affine),
    Clip(BezPath, Affine),
    Blend(vello_cpu::peniko::BlendMode, f32, BezPath, Affine),
    Frost(BezPath, f32, Affine),
    Mix(vello_cpu::peniko::Mix),
    Fx(u8, f32, f32, f32),
    Tilt([f64; 9]),
    Pop,
    Draw(Shape2, Paint, Affine, f32),
}

pub static TELL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Debug)]
pub struct Fact {
    pub scene: usize,
    pub node: usize,
    pub rect: Rect,
    pub ink: Vec<Rect>,
    pub tight: Vec<Rect>,
    pub opacity: f64,
    pub look: u64,
    pub order: usize,
    pub solid: bool,
    pub scale: f64,
    pub color: Tint,
    pub flat: Option<(usize, Vec<Rect>)>,
    pub shown: Rect,
    pub drawn: Vec<Rect>,
    pub props: Vec<(usize, Rect, Rect)>,
    pub words: Vec<(usize, Rect, f64, f64, [Point; 4])>,
    pub parts: Vec<(usize, Rect, f64, f64)>,
    pub turn: f64,
    pub buried: Option<usize>,
    pub hidden: Option<(usize, f64)>,
}

#[derive(Default)]
pub struct Shot {
    pub ops: Vec<Op>,
    pub facts: Vec<Fact>,
    pub lens: Option<(f64, Point)>,
    covers: Vec<(usize, BezPath)>,
}

fn carried(n: &Node, t: f64) -> Affine {
    let Some(f) = &n.flight else { return Affine::IDENTITY };
    let (x, y, turn) = f.spot(t);
    let c = n.rect.center();
    Affine::translate((x - c.x, y - c.y)) * if f.turn { Affine::rotate_about(turn.to_radians(), c) } else { Affine::IDENTITY }
}

fn spot(s: &Scene, i: usize, t: f64) -> Point {
    let n = &s.nodes[i];
    n.parents.iter().chain([&i]).fold(Affine::IDENTITY, |m, p| m * carried(&s.nodes[*p], t) * pose(&s.nodes[*p].style, &s.nodes[*p].moves, t, s.nodes[*p].rect).at) * n.rect.center()
}

pub fn lens(s: &Scene, t: f64, (w, h): (f64, f64)) -> Option<(f64, Point)> {
    if s.looks.is_empty() && s.drift == 1.0 {
        return None;
    }
    let (mut z, mut f, mut jolt) = (1.0f64, Point::new(w / 2.0, h / 2.0), Vec2::ZERO);
    for k in s.looks.iter().take_while(|k| t >= k.at) {
        let x = if k.time > 0.0 && k.at > 0.0 { ((t - k.at) / k.time).min(1.0) } else { 1.0 };
        let p = k.ease.at(x);
        if let Some(to) = k.zoom {
            z = (z.ln() + (to.ln() - z.ln()) * p).exp().max(1.0);
        }
        if let Some(a) = k.aim {
            let to = match a {
                Aim::Spot(x, y) => Point::new(x, y),
                Aim::Node(i) => spot(s, i, t),
            };
            f += (to - f) * p;
        }
        if k.shake > 0.0 && x < 1.0 {
            let a = k.shake * (1.0 - x).powi(2);
            z *= 1.0 + 2.0 * a / w.min(h);
            jolt += Vec2::new((t * 83.0).sin() * 0.7 + (t * 131.0).sin() * 0.3, (t * 71.0).cos() * 0.7 + (t * 113.0).sin() * 0.3) * a;
        }
    }
    z *= 1.0 + (s.drift - 1.0) * (t / s.dur).clamp(0.0, 1.0);
    let (x, y) = (w / (2.0 * z), h / (2.0 * z));
    let f = Point::new(f.x.clamp(x, w - x), f.y.clamp(y, h - y)) + jolt / z;
    (z > 1.0005 || (f - Point::new(w / 2.0, h / 2.0)).hypot() > 0.3).then_some((z, f))
}

fn through(lens: Option<(f64, Point)>, depth: f64, (w, h): (f64, f64)) -> Affine {
    let Some((z, f)) = lens else { return Affine::IDENTITY };
    let c = Point::new(w / 2.0, h / 2.0);
    Affine::translate(c.to_vec2()) * Affine::scale(1.0 + (z - 1.0) * depth) * Affine::translate(-(c + (f - c) * depth).to_vec2())
}

fn matrix(tf: &[Tf], size: (f64, f64)) -> Affine {
    tf.iter().fold(Affine::IDENTITY, |m, t| {
        m * match *t {
            Tf::Move(x, y) => Affine::translate((x.of(size.0), y.of(size.1))),
            Tf::Scale(x, y) => Affine::scale_non_uniform(x, y),
            Tf::Rotate(d) => Affine::rotate(d.to_radians()),
            Tf::Tilt(..) => Affine::IDENTITY,
        }
    })
}

fn between(a: &[Tf], b: &[Tf], p: f64, size: (f64, f64)) -> Affine {
    let mix = |x: f64, y: f64| x + (y - x) * p;
    let zero = |t: &Tf| match t {
        Tf::Move(..) => Tf::Move(Len::Px(0.0), Len::Px(0.0)),
        Tf::Scale(..) => Tf::Scale(1.0, 1.0),
        Tf::Rotate(_) => Tf::Rotate(0.0),
        Tf::Tilt(..) => Tf::Tilt(0.0, 0.0),
    };
    let (a, b) = match (a.is_empty(), b.is_empty()) {
        (true, false) => (b.iter().map(zero).collect(), b.to_vec()),
        (false, true) => (a.to_vec(), a.iter().map(zero).collect()),
        _ => (a.to_vec(), b.to_vec()),
    };
    if a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| std::mem::discriminant(x) == std::mem::discriminant(y)) {
        let v: Vec<Tf> = a
            .iter()
            .zip(&b)
            .map(|(x, y)| match (*x, *y) {
                (Tf::Move(a, b), Tf::Move(c, d)) => Tf::Move(Len::Px(mix(a.of(size.0), c.of(size.0))), Len::Px(mix(b.of(size.1), d.of(size.1)))),
                (Tf::Scale(a, b), Tf::Scale(c, d)) => Tf::Scale(mix(a, c), mix(b, d)),
                (Tf::Rotate(a), Tf::Rotate(b)) => Tf::Rotate(mix(a, b)),
                (x, _) => x,
            })
            .collect();
        return matrix(&v, size);
    }
    let (m, n) = (matrix(&a, size).as_coeffs(), matrix(&b, size).as_coeffs());
    Affine::new(std::array::from_fn(|i| mix(m[i], n[i])))
}

fn around<T: Clone>(f: &Frames, p: f64, get: impl Fn(&Frame) -> Option<T>, base: T) -> Option<(T, T, f64)> {
    let set: Vec<(f64, T)> = f.0.iter().filter_map(|x| get(x).map(|v| (x.at, v))).collect();
    if set.is_empty() {
        return None;
    }
    let a = set.iter().rev().find(|x| x.0 <= p).cloned().unwrap_or((0.0, base.clone()));
    let b = set.iter().find(|x| x.0 > p).cloned().unwrap_or(if a.0 >= 1.0 { a.clone() } else { (1.0, base) });
    let k = if b.0 > a.0 { (p - a.0) / (b.0 - a.0) } else { 0.0 };
    Some((a.1, b.1, k))
}

type Tint = AlphaColor<Srgb>;

#[derive(Clone)]
pub struct Pose {
    pub opacity: f64,
    pub at: Affine,
    pub color: Tint,
    pub ground: Option<Tint>,
    pub blur: f64,
    pub cut: Option<BezPath>,
    pub draw: f64,
    pub held: bool,
    pub tilt: (f64, f64),
}

fn lean(tf: &[Tf]) -> (f64, f64) {
    tf.iter().fold((0.0, 0.0), |s, t| if let Tf::Tilt(x, y) = t { (s.0 + x, s.1 + y) } else { s })
}

fn project(m: &[f64; 9], x: f64, y: f64) -> Option<(f64, f64)> {
    let w = m[6] * x + m[7] * y + m[8];
    (w > 1e-6).then(|| ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w))
}

fn undo(m: &[f64; 9]) -> [f64; 9] {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let k = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    [e * i - f * h, c * h - b * i, b * f - c * e, f * g - d * i, a * i - c * g, c * d - a * f, d * h - e * g, b * g - a * h, a * e - b * d].map(|v| v / k)
}

fn plane(tilt: (f64, f64), c: Point, far: f64) -> [f64; 9] {
    let ((sx, cx), (sy, cy)) = (tilt.0.to_radians().sin_cos(), tilt.1.to_radians().sin_cos());
    let (a, b, d, e) = (cy, 0.0, sx * sy, cx);
    let (g, h) = (cx * sy / far, -sx / far);
    let w = 1.0 - g * c.x - h * c.y;
    let rows = [[a, b, -a * c.x - b * c.y], [d, e, -d * c.x - e * c.y]];
    [rows[0][0] + c.x * g, rows[0][1] + c.x * h, rows[0][2] + c.x * w, rows[1][0] + c.y * g, rows[1][1] + c.y * h, rows[1][2] + c.y * w, g, h, w]
}

fn seen_through(m: &[f64; 9], r: Rect) -> Rect {
    [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].iter().filter_map(|p| project(m, p.0, p.1)).map(|p| Rect::new(p.0, p.1, p.0, p.1)).reduce(|a, b| a.union(b)).unwrap_or(r)
}

fn ground(s: &Style) -> Option<Tint> {
    s.fills.iter().find_map(|f| if let Fill::Solid(c) = f { Some(*c) } else { None })
}

fn cut_between(a: Cut, b: Cut, p: f64, size: (f64, f64)) -> Cut {
    let mix = |x: Len, y: Len, full: f64| Len::Px(x.of(full) + (y.of(full) - x.of(full)) * p);
    match (a, b) {
        (Cut::Inset(a, r), Cut::Inset(b, q)) => Cut::Inset(std::array::from_fn(|i| mix(a[i], b[i], if i % 2 == 0 { size.1 } else { size.0 })), mix(r, q, size.0)),
        (Cut::Circle(r, x, y), Cut::Circle(q, v, w)) => Cut::Circle(mix(r, q, size.0.hypot(size.1) / 2f64.sqrt()), mix(x, v, size.0), mix(y, w, size.1)),
        (a, b) => if p < 0.5 { a } else { b },
    }
}

fn cut_path(c: Cut, r: Rect) -> BezPath {
    match c {
        Cut::Inset(s, k) => {
            let inner = Rect::new(r.x0 + s[3].of(r.width()), r.y0 + s[0].of(r.height()), r.x1 - s[1].of(r.width()), r.y1 - s[2].of(r.height()));
            let inner = Rect::new(inner.x0, inner.y0, inner.x1.max(inner.x0), inner.y1.max(inner.y0));
            RoundedRect::from_rect(inner, k.of(r.width())).to_path(0.1)
        }
        Cut::Circle(k, x, y) => Circle::new((r.x0 + x.of(r.width()), r.y0 + y.of(r.height())), k.of(r.width().hypot(r.height()) / 2f64.sqrt()).max(0.0)).to_path(0.1),
    }
}

pub fn pose(s: &Style, moves: &[Move], t: f64, area: Rect) -> Pose {
    let size = (area.width(), area.height());
    let (mut o, mut m): (Option<f64>, Option<Affine>) = (None, None);
    let mut out = Pose { opacity: 1.0, at: Affine::IDENTITY, color: s.color, ground: None, blur: s.blur, cut: None, draw: s.draw, held: false, tilt: lean(&s.tf) };
    let mut cut = s.cut;
    let mut own = true;
    for mv in moves {
        let a = &mv.anim;
        let x = (t - a.delay) / a.dur;
        if x < 0.0 && !a.before || x >= a.count && !a.after {
            continue;
        }
        let x = x.clamp(0.0, a.count);
        let round = if x >= a.count && x.fract() == 0.0 { (x - 1.0).max(0.0) } else { x.floor() };
        let mut p = (x - round).clamp(0.0, 1.0);
        if a.reverse != (a.alternate && round % 2.0 == 1.0) {
            p = 1.0 - p;
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.opacity, s.opacity) {
            o = Some(o.unwrap_or(1.0) * (x + (y - x) * a.ease.at(k)).clamp(0.0, 1.0));
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.tf.clone(), s.tf.clone()) {
            own &= crate::css::BUILT_IN_NAMES.contains(&a.name.as_str());
            let (from, to, k2) = (lean(&x), lean(&y), a.ease.at(k));
            if from != to || from != (0.0, 0.0) {
                out.tilt = (from.0 + (to.0 - from.0) * k2, from.1 + (to.1 - from.1) * k2);
            }
            m = Some(m.unwrap_or(Affine::IDENTITY) * between(&x, &y, a.ease.at(k), size));
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.color, s.color) {
            out.color = x.lerp_rect(y, a.ease.at(k).clamp(0.0, 1.0) as f32);
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.ground, ground(s).unwrap_or(AlphaColor::TRANSPARENT)) {
            out.ground = Some(x.lerp_rect(y, a.ease.at(k).clamp(0.0, 1.0) as f32));
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.blur, s.blur) {
            out.blur = (x + (y - x) * a.ease.at(k)).max(0.0);
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.draw, s.draw) {
            out.draw = (x + (y - x) * a.ease.at(k)).clamp(0.0, 1.0);
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.cut, s.cut.unwrap_or(Cut::Inset([Len::Px(0.0); 4], Len::Px(0.0)))) {
            let open = matches!(y, Cut::Inset(e, _) if e.iter().all(|l| l.of(1000.0) == 0.0));
            let done = open && (x == y || k >= 1.0 || p >= 1.0);
            cut = if done && s.cut.is_none() { None } else { Some(cut_between(x, y, a.ease.at(k), size)) };
        }
        out.held |= a.name == "reveal" && p < 1.0;
    }
    let c = area.origin().to_vec2() + Vec2::new(s.origin.0.of(size.0), s.origin.1.of(size.1));
    out.opacity = o.unwrap_or(s.opacity);
    out.at = Affine::translate(c) * m.map_or_else(|| matrix(&s.tf, size), |m| if own { m * matrix(&s.tf, size) } else { m }) * Affine::translate(-c);
    out.cut = cut.map(|c| cut_path(c, area));
    out
}

fn round(s: &Style, r: Rect, grow: f64) -> RoundedRect {
    let most = r.width().min(r.height()) / 2.0;
    let c = s.radius.map(|x| {
        let v = x.of(r.width()).min(most);
        if v > 0.0 { (v + grow).max(0.0) } else { 0.0 }
    });
    RoundedRect::from_rect(r, RoundedRectRadii::new(c[0], c[1], c[2], c[3]))
}

fn paint(f: &Fill, r: Rect) -> Paint {
    let list = |s: &[(f32, AlphaColor<Srgb>)]| s.iter().map(|x| ColorStop::from(*x)).collect::<Vec<_>>();
    match f {
        Fill::Solid(c) => Paint::Solid(*c),
        Fill::Linear(a, s) => {
            let (dx, dy) = (a.to_radians().sin(), -a.to_radians().cos());
            let l = (r.width() * dx).abs() + (r.height() * dy).abs();
            let (c, v) = (r.center(), Vec2::new(dx, dy) * l / 2.0);
            Paint::Shade(Gradient::new_linear(c - v, c + v).with_stops(list(s).as_slice()), Affine::IDENTITY)
        }
        Fill::Stripes(a, period, s) => {
            let (dx, dy) = (a.to_radians().sin(), -a.to_radians().cos());
            let l = (r.width() * dx).abs() + (r.height() * dy).abs();
            let from = r.center() - Vec2::new(dx, dy) * l / 2.0;
            Paint::Shade(Gradient::new_linear(from, from + Vec2::new(dx, dy) * *period).with_stops(list(s).as_slice()).with_extend(vello_cpu::peniko::Extend::Repeat), Affine::IDENTITY)
        }
        Fill::Radial(circle, x, y, s) => {
            let c = Point::new(r.x0 + x.of(r.width()), r.y0 + y.of(r.height()));
            let (w, h) = ((c.x - r.x0).abs().max((r.x1 - c.x).abs()), (c.y - r.y0).abs().max((r.y1 - c.y).abs()));
            let (rx, ry) = if *circle { (w.hypot(h), w.hypot(h)) } else { (w * 2f64.sqrt(), h * 2f64.sqrt()) };
            let squash = Affine::translate(c.to_vec2()) * Affine::scale_non_uniform(1.0, (ry / rx.max(0.01)).max(0.001)) * Affine::translate(-c.to_vec2());
            Paint::Shade(Gradient::new_radial(c, rx.max(0.01) as f32).with_stops(list(s).as_slice()), squash)
        }
    }
}

fn count_step(k: &crate::film::Count, t: f64) -> Option<&Vec<Glyphs>> {
    let x = ((t - k.delay) * COUNT_RATE).floor();
    if x < 0.0 { k.steps.first() } else { k.steps.get(x as usize) }
}

fn way(p: &BezPath, f: &mut impl FnMut(&[f64])) {
    use vello_cpu::kurbo::PathEl;
    for e in p.elements() {
        match e {
            PathEl::MoveTo(a) => f(&[1.0, a.x, a.y]),
            PathEl::LineTo(a) => f(&[2.0, a.x, a.y]),
            PathEl::QuadTo(a, b) => f(&[3.0, a.x, a.y, b.x, b.y]),
            PathEl::CurveTo(a, b, c) => f(&[4.0, a.x, a.y, b.x, b.y, c.x, c.y]),
            PathEl::ClosePath => f(&[5.0]),
        }
    }
}

impl Op {
    fn feed(&self, h: &mut DefaultHasher, exact: bool) {
        let mut f = |v: &[f64]| v.iter().for_each(|x| if exact { x.to_bits().hash(h) } else { ((x * 1024.0).round() as i64).hash(h) });
        match self {
            Op::Layer(o) => f(&[1.0, *o as f64]),
            Op::Clip(p, t) => {
                f(&t.as_coeffs());
                way(p, &mut f);
                f(&[2.0, 0.0]);
            }
            Op::Blur(k, t) => {
                f(&t.as_coeffs()[..4]);
                f(&[9.0, *k as f64]);
            }
            Op::Glow(n, c, t) => {
                f(&t.as_coeffs()[..4]);
                f(&[10.0, n[0], n[1], n[2]]);
                f(&c.components.map(f64::from));
            }
            Op::Pop => f(&[3.0]),
            Op::Fx(k, a, x, y) => f(&[16.0, *k as f64, *a as f64, *x as f64, *y as f64]),
            Op::Mix(m) => {
                f(&[15.0]);
                format!("{m:?}").hash(h);
            }
            Op::Frost(p, k, t) => {
                f(&t.as_coeffs());
                way(p, &mut f);
                f(&[14.0, *k as f64]);
            }
            Op::Tilt(m) => m.iter().for_each(|x| x.to_bits().hash(h)),
            Op::Blend(b, a, p, t) => {
                f(&t.as_coeffs());
                way(p, &mut f);
                f(&[12.0, *a as f64, 0.0]);
                format!("{b:?}").hash(h);
            }
            Op::Draw(s, p, t, a) => {
                f(&t.as_coeffs());
                f(&[*a as f64]);
                match s {
                    Shape2::Path(p) => {
                        way(p, &mut f);
                        f(&[4.0, 0.0]);
                    }
                    Shape2::Even(p) => {
                        way(p, &mut f);
                        f(&[14.0, 0.0]);
                    }
                    Shape2::Shadow(r, a, b) => f(&[5.0, r.x0, r.y0, r.x1, r.y1, *a as f64, *b as f64]),
                    Shape2::Line(p, w, soft) => {
                        way(p, &mut f);
                        f(&[6.0, *w]);
                        if exact {
                            soft.hash(h);
                        }
                    }
                    Shape2::Pen(p, s) => {
                        way(p, &mut f);
                        f(&[13.0, s.width, s.dash_offset]);
                        f(&s.dash_pattern);
                        if exact {
                            format!("{s:?}").hash(h);
                        }
                    }
                    Shape2::Clip(_, tag, i, p, m) => {
                        f(&m.as_coeffs());
                        way(p, &mut f);
                        f(&[11.0, 0.0]);
                        (tag, i).hash(h);
                    }
                    Shape2::Glyphs(g) => {
                        f(&[7.0, g.size as f64]);
                        g.glyphs.iter().for_each(|x| f(&[x.id as f64, x.x as f64, x.y as f64]));
                        (g.tag, &g.coords, g.skew, g.bold).hash(h);
                    }
                    Shape2::Image(_, tag, p, m) => {
                        f(&m.as_coeffs());
                        way(p, &mut f);
                        f(&[8.0, 0.0]);
                        tag.hash(h);
                    }
                }
                match p {
                    Paint::Solid(c) => c.components.iter().for_each(|x| x.to_bits().hash(h)),
                    Paint::Shade(g, m) => format!("{g:?}{m:?}").hash(h),
                }
            }
        }
    }
}

pub fn fingerprint(ops: &[Op]) -> u64 {
    let mut h = DefaultHasher::new();
    ops.iter().for_each(|o| o.feed(&mut h, false));
    h.finish()
}

fn same_picture(ops: &[Op], text: bool, size: (u16, u16)) -> u64 {
    let mut h = DefaultHasher::new();
    (text, size).hash(&mut h);
    ops.iter().for_each(|o| o.feed(&mut h, true));
    h.finish()
}

const FLAT_BYTES: usize = 48 << 20;

static FLATS: Mutex<VecDeque<Flat>> = Mutex::new(VecDeque::new());

#[derive(Clone)]
struct Flat {
    key: u64,
    map: Arc<Pixmap>,
    ink: Option<Rect>,
}

fn inked(map: &Pixmap) -> Option<Rect> {
    let mut ink: Option<Rect> = None;
    for (y, row) in map.data_as_u8_slice().chunks_exact(map.width() as usize * 4).enumerate() {
        if let Some(a) = row.as_chunks::<4>().0.iter().position(|p| p[3] > 0) {
            let b = row.as_chunks::<4>().0.iter().rposition(|p| p[3] > 0).unwrap_or(a);
            let r = Rect::new(a as f64, y as f64, b as f64 + 1.0, y as f64 + 1.0);
            ink = Some(ink.map_or(r, |i| i.union(r)));
        }
    }
    ink
}

struct Walk<'a> {
    scene: &'a Scene,
    index: usize,
    t: f64,
    held: f64,
    far: f64,
    shot: &'a mut Shot,
    view: Rect,
    cuts: usize,
    lens: Option<(f64, Point)>,
    base: Affine,
    size: (f64, f64),
}

impl Walk<'_> {
    fn node(&mut self, i: usize, up: Affine, seen: f64) {
        let n: &Node = &self.scene.nodes[i];
        let s = &n.style;
        let now = pose(s, &n.moves, self.t, n.rect);
        let o = now.opacity;
        if o <= 0.001 {
            return;
        }
        let up = match n.depth.filter(|_| self.lens.is_some()) {
            Some(d) => self.base * through(self.lens, d, self.size) * through(self.lens, 1.0, self.size).inverse() * self.base.inverse() * up,
            None => up,
        };
        let m = up * carried(n, self.t) * now.at;
        let c = m.as_coeffs();
        let scale = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
        if now.cut.as_ref().is_some_and(|p| p.bounding_box().area() < 1.0) {
            return;
        }
        let (from, order) = (self.shot.ops.len(), self.shot.facts.len());
        let mut wraps = 0;
        let tilt = (now.tilt.0.abs() + now.tilt.1.abs() > 0.02).then(|| {
            let o = n.rect.origin() + Vec2::new(s.origin.0.of(n.rect.width()), s.origin.1.of(n.rect.height()));
            plane(now.tilt, m * o, self.far)
        });
        if let Some(t) = tilt {
            self.shot.ops.push(Op::Tilt(t));
            wraps += 1;
        }
        let held = now.held.then(|| up.transform_rect_bbox(n.rect.inflate(s.size * 0.1, s.size * 0.12)));
        if let Some(h) = held {
            self.shot.ops.push(Op::Clip(h.to_path(0.1), Affine::IDENTITY));
            wraps += 1;
        }
        if let Some(b) = s.blend {
            self.shot.ops.push(Op::Mix(b));
            wraps += 1;
        }
        for (k, c) in &s.glow {
            self.shot.ops.push(Op::Glow(*k, *c, m));
            wraps += 1;
        }
        if now.blur > 0.05 {
            self.shot.ops.push(Op::Blur(now.blur as f32, m));
            wraps += 1;
        }
        if let Some(p) = &now.cut {
            self.shot.ops.push(Op::Clip(p.clone(), m));
            wraps += 1;
        }
        let shapes = s.fills.len() + s.shadows.len() + (s.border.0 > 0.0) as usize + s.edges.iter().filter(|e| e.0 > 0.0).count();
        let several = o < 0.999 && (shapes + n.kids.len() + matches!(n.kind, Kind::Text(_) | Kind::Image(..) | Kind::Clip(_)) as usize + if let Kind::Drawing(d) = &n.kind { d.pieces.len() * 2 } else { 0 } > 1 || !n.kids.is_empty());
        let a = if several {
            self.shot.ops.push(Op::Layer(o as f32));
            1.0
        } else {
            o as f32
        };
        let whole = self.cuts == 0 && tilt.is_none() && now.cut.is_none() && !now.held && o * seen > 0.98;
        let solid = s.fills.iter().any(|f| matches!(f, Fill::Solid(c) if c.components[3] > 0.9) || matches!(f, Fill::Linear(_, s) if s.iter().all(|x| x.1.components[3] > 0.9)));
        self.shot.facts.push(Fact { scene: self.index, node: i, rect: held.map_or(m.transform_rect_bbox(n.rect), |h| h.intersect(m.transform_rect_bbox(n.rect))), ink: vec![], tight: vec![], opacity: o * seen, look: 0, order, color: now.color, flat: None, shown: Rect::ZERO, drawn: vec![], props: vec![], words: vec![], parts: vec![], turn: { let c = m.as_coeffs(); c[1].atan2(c[0]).to_degrees() }, buried: None, hidden: None, solid: solid && !s.clip_text || matches!(&n.kind, Kind::Image(..)) || matches!(&n.kind, Kind::Clip(c) if c.spots.is_none()), scale });
        let mut shown = self.shot.facts[order].rect.intersect(self.view);
        if let Some(p) = &now.cut {
            shown = shown.intersect(m.transform_rect_bbox(p.bounding_box()));
        }
        self.shot.facts[order].shown = shown;
        if whole && self.shot.facts[order].solid && m.as_coeffs()[1].abs() < 1e-6 {
            self.shot.covers.push((order, shown.to_path(0.1)));
        }
        for (b, c) in &s.shadows {
            let r = n.rect.inflate(b[3], b[3]) + Vec2::new(b[0], b[1]);
            let corner = s.radius[0].of(r.width()).min(r.width().min(r.height()) / 2.0);
            self.shot.ops.push(Op::Draw(Shape2::Shadow(r, corner as f32, (b[2] / 2.0).max(0.01) as f32), Paint::Solid(*c), m, a));
        }
        let outline = round(s, n.rect, 0.0).to_path(0.1);
        if s.frost > 0.05 && o > 0.02 {
            self.shot.ops.push(Op::Frost(outline.clone(), (s.frost * scale * (o as f64).min(1.0)) as f32, m));
        }
        if !s.clip_text {
            if let Some(c) = now.ground.filter(|_| ground(s).is_none()) {
                self.shot.ops.push(Op::Draw(Shape2::Path(outline.clone()), Paint::Solid(c), m, a));
            }
            for f in s.fills.iter().rev() {
                let tinted = now.ground.filter(|_| matches!(f, Fill::Solid(_))).map(Fill::Solid);
                let f = tinted.as_ref().unwrap_or(f);
                self.shot.ops.push(Op::Draw(Shape2::Path(outline.clone()), paint(f, n.rect), m, a));
            }
        }
        if s.clip {
            self.shot.ops.push(Op::Clip(outline.clone(), m));
        }
        match &n.kind {
            Kind::Box => {}
            Kind::Drawing(d) => {
                let inner = d.place(n.rect, s.cover);
                let place = m * inner;
                let mut view = self.view;
                if d.photo {
                    let shown = inner.transform_rect_bbox(d.view).intersect(n.rect);
                    view = view.intersect(m.transform_rect_bbox(shown));
                    self.shot.ops.push(Op::Clip(if s.cover { outline.clone() } else { shown.to_path(0.1) }, m));
                }
                let slots = d.slots(self.t);
                let held = if self.held == self.t { slots.clone() } else { d.slots(self.held) };
                let said = Now { t: self.held, u: 0.0, slots: &held };
                let poses: Vec<Pose> = d.groups.iter().map(|g| pose(&g.style, &g.moves, self.t, g.area)).collect();
                let now_at = Now { t: self.t, u: 0.0, slots: &slots };
                let spots: Vec<(Affine, f64)> = d.groups.iter().map(|g| g.live.as_ref().map_or((g.place, 1.0), |l| {
                    let a = l.at(&now_at);
                    (a.get("transform").and_then(|v| crate::vector::transform(v).ok()).unwrap_or(g.place), a.get("opacity").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0).clamp(0.0, 1.0))
                })).collect();
                for (i, x) in d.pieces.iter().enumerate() {
                    let path = x.live.as_ref().and_then(|l| l.path(self.t, &slots, &said).ok()).map_or(std::borrow::Cow::Borrowed(&x.path), std::borrow::Cow::Owned);
                    let mut part = if d.stagger > 0.0 { pose(s, &n.moves, self.t - i as f64 * d.stagger, n.rect).draw } else { now.draw };
                    let (mut place, mut seen, mut tint) = (place, 1.0, now.color);
                    let mut clips: Vec<(vello_cpu::kurbo::BezPath, Affine)> = vec![];
                    for &g in &x.groups {
                        place = place * spots[g].0 * poses[g].at;
                        if let Some(c) = &d.groups[g].clip {
                            let mut c = c.clone();
                            for (tag, live, turn) in &d.groups[g].cuts {
                                if let Ok(p) = crate::vector::shape(tag, &live.at(&now_at)) {
                                    c.extend((*turn * p).iter());
                                }
                            }
                            clips.push((c, place));
                        }
                        seen *= poses[g].opacity * spots[g].1;
                        part *= poses[g].draw;
                        tint = poses[g].color;
                    }
                    if seen <= 0.001 {
                        continue;
                    }
                    let ink = |k: Ink| match k {
                        Ink::None => None,
                        Ink::Current => Some(Paint::Solid(tint)),
                        Ink::Own(c) => Some(Paint::Solid(c)),
                        Ink::Shade(i) => Some(Paint::Shade(d.shades[i].gradient.clone(), d.shades[i].over(path.bounding_box()))),
                    };
                    let own = a * seen as f32;
                    let pen = x.pen.as_ref().map(|l| l.at(&now_at)).unwrap_or_default();
                    let nib = |k: &str, d: f64| pen.get(k).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).map_or(d, |v| v.max(0.0));
                    let (width, over) = (nib("stroke-width", x.width), (nib("fill-opacity", x.opacity.0).min(1.0), nib("stroke-opacity", x.opacity.1).min(1.0)));
                    if let Some((said, size)) = x.word.as_ref().filter(|_| path.elements().len() > 1 && x.fill != Ink::None) {
                        let b = path.bounding_box();
                        let r = place.transform_rect_bbox(b);
                        let corners = [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].map(|p| place * Point::new(p.0, p.1));
                        let high = (corners[3] - corners[0]).hypot();
                        let tall = if said.chars().any(|c| c.is_uppercase() || c.is_ascii_digit() || "bdfhklt".contains(c)) { 0.73 } else { 0.55 };
                        self.shot.facts[order].words.push((i, r, (size * place.determinant().abs().sqrt()).min(high / tall), own as f64 * over.0, corners));
                    }
                    if TELL.load(std::sync::atomic::Ordering::Relaxed) && path.elements().len() > 1 && own > 0.02 {
                        let c = place.as_coeffs();
                        self.shot.facts[order].parts.push((i, place.transform_rect_bbox(path.bounding_box()), own as f64, c[1].atan2(c[0]).to_degrees()));
                    }
                    if own > 0.3 && part > 0.1 && path.elements().len() > 1 {
                        let grow = if x.stroke == Ink::None { 0.0 } else { width / 2.0 };
                        let r = place.transform_rect_bbox(path.bounding_box().inflate(grow, grow)).intersect(view);
                        if r.width() > 1.0 && r.height() > 1.0 {
                            self.shot.facts[order].drawn.push(r);
                        }
                    }
                    if whole && !x.even && !d.photo && own > 0.98 && part > 0.99 && over.0 > 0.98 && matches!(x.fill, Ink::Own(c) if c.components[3] > 0.98) {
                        let solid = place * path.clone().into_owned();
                        if solid.bounding_box().intersect(self.view).area() > self.far * self.far * 0.005 {
                            self.shot.covers.push((order, solid));
                        }
                    }
                    clips.iter().for_each(|(c, m)| self.shot.ops.push(Op::Clip(c.clone(), *m)));
                    if let Some(c) = ink(x.fill).filter(|_| part > 0.002) {
                        let shown = if ink(x.stroke).is_some() { ((part - 0.7) / 0.3).clamp(0.0, 1.0) } else { part };
                        let path = path.clone().into_owned();
                        self.shot.ops.push(Op::Draw(if x.even { Shape2::Even(path) } else { Shape2::Path(path) }, c, place, own * over.0 as f32 * shown as f32));
                    }
                    if let Some((l, wave)) = x.level.and_then(|l| l.surface(path.bounding_box(), self.t).map(|w| (l, w))) {
                        self.shot.ops.push(Op::Clip(path.clone().into_owned(), place));
                        self.shot.ops.push(Op::Draw(Shape2::Path(wave), Paint::Solid(l.color), place, own));
                        self.shot.ops.push(Op::Pop);
                    }
                    if let Some(c) = ink(x.stroke).filter(|_| part > 0.002 && width > 0.0) {
                        let line = trim(&path, part);
                        let line = if x.dash.is_empty() { line } else { vello_cpu::kurbo::dash(line.iter(), 0.0, &x.dash).collect() };
                        self.shot.ops.push(Op::Draw(Shape2::Line(line, width, x.round), c, place, own * over.1 as f32));
                    }
                    clips.iter().for_each(|_| self.shot.ops.push(Op::Pop));
                }
                if d.photo {
                    self.shot.ops.push(Op::Pop);
                }
            }
            Kind::Lottie(l) => {
                let place = m * fit(Rect::new(0.0, 0.0, l.made.width as f64, l.made.height as f64), n.rect);
                l.ops(self.t, place, a, &mut self.shot.ops);
            }
            Kind::Image(..) | Kind::Clip(_) => {
                let (w, h) = match &n.kind {
                    Kind::Image(p, _) => (p.width() as f64, p.height() as f64),
                    Kind::Clip(c) => (c.size.0 as f64, c.size.1 as f64),
                    _ => return,
                };
                let (x, y) = (n.rect.width() / w, n.rect.height() / h);
                let k = if s.cover { x.max(y) } else { x.min(y) };
                let c = n.rect.center();
                let place = Affine::translate((c.x - w * k / 2.0, c.y - h * k / 2.0)) * Affine::scale(k);
                let shown = place.transform_rect_bbox(Rect::new(0.0, 0.0, w, h)).intersect(n.rect);
                let path = if s.cover { outline.clone() } else { shown.to_path(0.1) };
                if let Kind::Clip(c) = &n.kind {
                    if let Some(at) = c.spots.as_ref().and_then(|s| s.at.get(c.index(self.t))).filter(|_| a > 0.3) {
                        let edge = m.transform_rect_bbox(shown).intersect(self.view);
                        let mut all: Option<Rect> = None;
                        for (i, b) in at.iter().enumerate().filter(|(_, b)| b[2] > b[0]) {
                            let r = (m * place).transform_rect_bbox(Rect::new(b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64));
                            let seen = r.intersect(edge);
                            self.shot.facts[order].props.push((i, r, seen));
                            if seen.width() > 1.0 && seen.height() > 1.0 {
                                all = Some(all.map_or(seen, |x| x.union(seen)));
                            }
                        }
                        self.shot.facts[order].drawn.extend(all);
                    }
                }
                let what = match &n.kind {
                    Kind::Image(p, tag) => Shape2::Image(p.clone(), *tag, path, place),
                    Kind::Clip(c) => Shape2::Clip(c.dir.clone(), c.tag, c.index(self.t), path, place),
                    _ => return,
                };
                self.shot.ops.push(Op::Draw(what, Paint::Solid(AlphaColor::WHITE), m, a));
            }
            Kind::Text(x) => {
                let runs = x.count.as_ref().and_then(|k| count_step(k, self.held)).unwrap_or(&x.glyphs);
                let mut parts: Vec<((usize, usize), Rect)> = vec![];
                for g in runs {
                    let key = (g.span, if x.split { g.part } else { 0 });
                    match parts.iter_mut().find(|p| p.0 == key) {
                        Some(p) => p.1 = p.1.union(g.rect),
                        None => parts.push((key, g.rect)),
                    }
                }
                let (mut ink, mut tight): (Vec<Rect>, Vec<Rect>) = (vec![], vec![]);
                for (key, area) in parts {
                    let root = &x.spans[0];
                    let span = &x.spans[key.0];
                    let t = self.t - if x.split { x.stagger.get(key.1).copied().unwrap_or(0.0) } else { 0.0 };
                    let mut o2 = 1.0;
                    let mut m2 = m;
                    let mut inner = 0;
                    let mut window: Option<Rect> = None;
                    let mut tint = [now.color, span.style.color];
                    let mut steps: Vec<(Pose, f64)> = vec![];
                    if x.split {
                        let mut neutral = root.style.clone();
                        (neutral.opacity, neutral.tf, neutral.blur, neutral.cut) = (1.0, vec![], 0.0, None);
                        steps.push((pose(&neutral, &root.moves, t, area), root.style.size));
                        tint[0] = steps[0].0.color;
                    }
                    if key.0 > 0 {
                        steps.push((pose(&span.style, &span.moves, self.t, area), span.style.size));
                        tint[1] = steps[steps.len() - 1].0.color;
                    }
                    for (q, size) in steps {
                        if o2 * q.opacity <= 0.001 {
                            o2 = 0.0;
                            break;
                        }
                        if q.held {
                            let w = m2.transform_rect_bbox(area.inflate(size * 0.1, size * 0.1));
                            window = Some(window.map_or(w, |x| x.intersect(w)));
                            self.shot.ops.push(Op::Clip(w.to_path(0.1), Affine::IDENTITY));
                            inner += 1;
                        }
                        o2 *= q.opacity;
                        m2 *= q.at;
                        if q.blur > 0.05 {
                            self.shot.ops.push(Op::Blur(q.blur as f32, m2));
                            inner += 1;
                        }
                        if let Some(c) = q.cut {
                            self.shot.ops.push(Op::Clip(c, m2));
                            inner += 1;
                        }
                    }
                    if o2 <= 0.001 {
                        (0..inner).for_each(|_| self.shot.ops.push(Op::Pop));
                        continue;
                    }
                    if key.0 > 0 {
                        for f in span.style.fills.iter().filter(|_| !span.style.clip_text) {
                            let r = Rect::new(area.x0 - span.style.size * 0.12, area.y0 - span.style.size * 0.12, area.x1 + span.style.size * 0.12, area.y1 + span.style.size * 0.08);
                            self.shot.ops.push(Op::Draw(Shape2::Path(round(&span.style, r, 0.0).to_path(0.1)), paint(f, r), m2, a * o2 as f32));
                        }
                    }
                    let shade = |st: &Style, r: Rect, own: Tint| match st.fills.first() {
                        Some(f) if st.clip_text => paint(f, r),
                        _ => Paint::Solid(own),
                    };
                    for g in runs.iter().filter(|g| (g.span, if x.split { g.part } else { 0 }) == key) {
                        let p = if key.0 == 0 { shade(s, n.rect, tint[0]) } else { shade(&span.style, area, tint[1]) };
                        if let Some(u) = g.underline {
                            self.shot.ops.push(Op::Draw(Shape2::Path(u.to_path(0.1)), p.clone(), m2, a * o2 as f32));
                        }
                        self.shot.ops.push(Op::Draw(Shape2::Glyphs(g.clone()), p.clone(), m2, a * o2 as f32));
                        if let Some(u) = g.struck {
                            self.shot.ops.push(Op::Draw(Shape2::Path(u.to_path(0.1)), p, m2, a * o2 as f32));
                        }
                        if o2 > 0.3 {
                            let seen = |r: Rect| {
                                let r = m2.transform_rect_bbox(r);
                                let r = window.map_or(r, |w| r.intersect(w));
                                held.map_or(r, |h| r.intersect(h))
                            };
                            ink.push(seen(g.rect));
                            tight.push(seen(Rect::new(g.rect.x0, g.rect.y0, g.rect.x1, g.rect.y1 - g.foot)));
                        }
                    }
                    (0..inner).for_each(|_| self.shot.ops.push(Op::Pop));
                }
                ink.retain(|r| r.width() > 1.0 && r.height() > 1.0);
                tight.retain(|r| r.width() > 1.0 && r.height() > 1.0);
                self.shot.facts[order].ink = ink;
                self.shot.facts[order].tight = tight;
            }
        }
        let own = fingerprint(&self.shot.ops[from..]);
        self.shot.facts[order].look = own;
        let before = (self.view, self.cuts);
        if s.clip {
            self.view = self.view.intersect(m.transform_rect_bbox(n.rect));
        }
        self.cuts += (now.cut.is_some() || now.held || tilt.is_some()) as usize;
        for k in &n.kids {
            self.node(*k, m, seen * o);
        }
        (self.view, self.cuts) = before;
        if s.clip {
            self.shot.ops.push(Op::Pop);
        }
        let b = n.rect;
        for (i, (w, c)) in s.edges.iter().enumerate().filter(|e| e.1.0 > 0.0) {
            let r = [Rect::new(b.x0, b.y0, b.x1, b.y0 + w), Rect::new(b.x1 - w, b.y0, b.x1, b.y1), Rect::new(b.x0, b.y1 - w, b.x1, b.y1), Rect::new(b.x0, b.y0, b.x0 + w, b.y1)][i];
            self.shot.ops.push(Op::Draw(Shape2::Path(r.to_path(0.1)), Paint::Solid(*c), m, a));
        }
        if s.border.0 > 0.0 {
            let w = s.border.0;
            let line = round(s, n.rect.inflate(-w / 2.0, -w / 2.0), -w / 2.0).to_path(0.1);
            let line = match s.dashes {
                1 => vello_cpu::kurbo::dash(line.iter(), 0.0, &[w * 3.0, w * 2.0]).collect(),
                2 => vello_cpu::kurbo::dash(line.iter(), 0.0, &[0.01, w * 2.0]).collect(),
                _ => line,
            };
            self.shot.ops.push(Op::Draw(Shape2::Line(line, w, s.dashes == 2), Paint::Solid(s.border.1), m, a));
        }
        if several {
            self.shot.ops.push(Op::Pop);
        }
        (0..wraps).for_each(|_| self.shot.ops.push(Op::Pop));
        if let Some(t) = tilt {
            for f in &mut self.shot.facts[order..] {
                f.flat = Some((order, f.ink.clone()));
                f.rect = seen_through(&t, f.rect);
                f.ink.iter_mut().for_each(|r| *r = seen_through(&t, *r));
            }
        }
    }
}

pub fn shot(film: &Film, t: f64) -> Shot {
    shot_at(film, t, t)
}

fn shot_at(film: &Film, t: f64, frame: f64) -> Shot {
    let mut out = Shot::default();
    let i = film.scenes.iter().rposition(|s| t >= s.start - 1e-9).unwrap_or(0);
    let s = &film.scenes[i];
    let p = if s.over > 0.0 { crate::style::Ease::Bezier(0.6, 0.0, 0.1, 1.0).at((t - s.start) / s.over) } else { 1.0 };
    let (w, h) = (film.w as f64, film.h as f64);
    let full = Rect::new(0.0, 0.0, w, h);
    let mid = full.center();
    let c = s.spot.map_or(mid, |p| Point::new(p.0, p.1));
    let about = |c: Point, k: f64| Affine::translate(c.to_vec2()) * Affine::scale(k) * Affine::translate(-c.to_vec2());
    let step = Vec2::new(s.way.0 * w, s.way.1 * h);
    let far = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|q| (Point::new(q.0, q.1) - c).hypot()).fold(0.0, f64::max);
    let mixing = p < 1.0 && i > 0;
    let (mut a, mut b): ((Affine, f64, Vec<Op>), (Affine, f64, Vec<Op>)) = ((Affine::IDENTITY, 1.0, vec![]), (Affine::IDENTITY, 1.0, vec![]));
    let (mut old, mut new, mut top) = (mixing, true, false);
    let mut veil: Option<(Tint, f32)> = None;
    let ring = |k: f64| Op::Clip(Circle::new(c, (far * k).max(0.5)).to_path(0.1), Affine::IDENTITY);
    if mixing {
        match s.enter {
            Enter::Cut => {}
            Enter::Fade => (a.1, b.1, b.2) = (1.0 - p, p, vec![Op::Layer(p as f32)]),
            Enter::Push => (a.0, b.0) = (Affine::translate(step * p), Affine::translate(-step * (1.0 - p))),
            Enter::Slide => (a.0, b.0) = (Affine::translate(step * 0.12 * p), Affine::translate(-step * (1.0 - p))),
            Enter::Lift => (a.0, b.0) = (Affine::translate((0.0, -h * 0.18 * p)), Affine::translate((0.0, h * (1.0 - p)))),
            Enter::Zoom => (a.0, a.1, b.0, b.1, b.2) = (about(c, 1.0 + if s.spot.is_some() { 2.5 } else { 0.5 } * p), 1.0 - p, about(mid, 1.3 - 0.3 * p), p, vec![Op::Layer(p as f32)]),
            Enter::Wipe => {
                a.0 = Affine::translate(step * 0.12 * p);
                let r = match s.way {
                    (x, _) if x < 0.0 => Rect::new(w * (1.0 - p), 0.0, w, h),
                    (x, _) if x > 0.0 => Rect::new(0.0, 0.0, w * p, h),
                    (_, y) if y < 0.0 => Rect::new(0.0, h * (1.0 - p), w, h),
                    _ => Rect::new(0.0, 0.0, w, h * p),
                };
                b.2 = vec![Op::Clip(r.to_path(0.1), Affine::IDENTITY)];
            }
            Enter::Open => b.2 = vec![ring(p)],
            Enter::Close => (top, a.2) = (true, vec![ring(1.0 - p)]),
            Enter::Clock => {
                let mut pie = BezPath::new();
                pie.move_to(mid);
                let n = (p * 90.0).ceil().max(1.0) as usize;
                (0..=n).for_each(|k| {
                    let v = (p * 360.0 * k as f64 / n as f64 - 90.0).to_radians();
                    pie.line_to(mid + Vec2::new(v.cos(), v.sin()) * w.hypot(h));
                });
                pie.close_path();
                b.2 = vec![Op::Clip(pie, Affine::IDENTITY)];
            }
            Enter::Blinds => {
                let mut bars = BezPath::new();
                for k in 0..8 {
                    let r = if s.way.0 != 0.0 { Rect::new(w * k as f64 / 8.0, 0.0, w * (k as f64 + p) / 8.0, h) } else { Rect::new(0.0, h * k as f64 / 8.0, w, h * (k as f64 + p) / 8.0) };
                    bars.extend(r.to_path(0.1));
                }
                b.2 = vec![Op::Clip(bars, Affine::IDENTITY)];
            }
            Enter::Flip => {
                let side = if s.way.1 != 0.0 { (-s.way.1 * 180.0, 0.0) } else { (0.0, -s.way.0 * 180.0) };
                (old, new) = (p < 0.5, p >= 0.5);
                let turn = if p < 0.5 { (side.0 * p, side.1 * p) } else { (-side.0 * (1.0 - p), -side.1 * (1.0 - p)) };
                let lean = Op::Tilt(plane((turn.0.clamp(-88.0, 88.0), turn.1.clamp(-88.0, 88.0)), mid, w.max(h) * 1.6));
                if old { a.2 = vec![lean] } else { b.2 = vec![lean] }
                if !film.clear {
                    let g = ground(&s.nodes[0].style).unwrap_or(AlphaColor::BLACK).components;
                    veil = Some((AlphaColor::new([g[0] * 0.45, g[1] * 0.45, g[2] * 0.45, 1.0]), -1.0));
                }
            }
            Enter::Flash => {
                (old, new) = (p < 0.5, p >= 0.5);
                veil = Some((s.tint.unwrap_or(AlphaColor::WHITE), (1.0 - (2.0 * p - 1.0).abs()).powf(0.6) as f32));
            }
            Enter::Glitch => {
                (old, new) = (p < 0.5, p >= 0.5);
                let fx = Op::Fx(0, (1.0 - (2.0 * p - 1.0).abs()) as f32, (t * 20.0).floor() as f32, 0.0);
                if old { a.2 = vec![fx] } else { b.2 = vec![fx] }
            }
            Enter::Split | Enter::Ripple => {
                let k = (p * std::f64::consts::PI).sin() as f32;
                let fx = || if s.enter == Enter::Split { Op::Fx(1, k, 0.0, 0.0) } else { Op::Fx(2, k, c.x as f32, c.y as f32) };
                (a.1, b.1) = (1.0 - p, p);
                a.2 = vec![fx()];
                b.2 = vec![Op::Layer(p as f32), fx()];
            }
            Enter::Whip => {
                let k = (p * std::f64::consts::PI).sin() as f32;
                (a.0, b.0) = (Affine::translate(step * p), Affine::translate(-step * (1.0 - p)));
                a.2 = vec![Op::Fx(3, k, s.way.0 as f32, s.way.1 as f32)];
                b.2 = vec![Op::Fx(3, k, s.way.0 as f32, s.way.1 as f32)];
            }
            Enter::Dissolve => b.2 = vec![Op::Fx(4, p as f32, 0.0, 0.0)],
            Enter::Blur => {
                let k = w.min(h) * 0.05;
                (a.1, b.1) = (1.0 - p, p);
                a.2 = vec![Op::Blur((k * p).max(0.01) as f32, Affine::IDENTITY)];
                b.2 = vec![Op::Layer(p as f32), Op::Blur((k * (1.0 - p)).max(0.01) as f32, Affine::IDENTITY)];
            }
        }
    }
    if let Some((c, _)) = veil.filter(|v| v.1 < 0.0) {
        out.ops.push(Op::Draw(Shape2::Path(full.to_path(0.1)), Paint::Solid(c), Affine::IDENTITY, 1.0));
    }
    let scene = |out: &mut Shot, k: usize, set: &mut (Affine, f64, Vec<Op>), main: bool| {
        let x = &film.scenes[k];
        let wraps = set.2.len();
        out.ops.append(&mut set.2);
        let lens = lens(x, t - x.start, (w, h));
        if main {
            out.lens = lens;
        }
        Walk { scene: x, index: k, t: t - x.start, held: frame - x.start, far: w.max(h) * 1.1, shot: out, view: full, cuts: 0, lens, base: set.0, size: (w, h) }.node(0, set.0 * through(lens, 1.0, (w, h)), set.1);
        (0..wraps).for_each(|_| out.ops.push(Op::Pop));
    };
    if old && !top {
        scene(&mut out, i - 1, &mut a, false);
    }
    if new {
        scene(&mut out, i, &mut b, true);
    }
    if old && top {
        scene(&mut out, i - 1, &mut a, false);
    }
    if let Some((c, k)) = veil.filter(|v| v.1 > 0.0) {
        out.ops.push(Op::Draw(Shape2::Path(full.to_path(0.1)), Paint::Solid(c), Affine::IDENTITY, k));
    }
    out.bury();
    out
}

impl Shot {
    fn bury(&mut self) {
        for f in &mut self.facts {
            let all = f.ink.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(f.shown);
            if all.width() < 1.0 || all.height() < 1.0 || f.solid && f.ink.is_empty() && f.node == 0 {
                continue;
            }
            let r = all.inflate(-0.5, -0.5);
            let spots: Vec<Point> = (0..5).flat_map(|i| (0..3).map(move |j| Point::new(r.x0 + r.width() * i as f64 / 4.0, r.y0 + r.height() * j as f64 / 2.0))).collect();
            f.buried = self.covers.iter().rev().take_while(|c| c.0 > f.order).find(|c| spots.iter().all(|p| c.1.contains(*p))).map(|c| c.0);
            if f.buried.is_none() {
                let over: Vec<&(usize, BezPath)> = self.covers.iter().rev().take_while(|c| c.0 > f.order).collect();
                let worst = f.ink.iter().filter(|l| l.width() > 1.0 && l.height() > 1.0).map(|l| {
                    let dots: Vec<Point> = (0..9).flat_map(|i| (0..5).map(move |j| Point::new(l.x0 + l.width() * (i as f64 + 0.5) / 9.0, l.y0 + l.height() * (0.14 + 0.18 * j as f64)))).collect();
                    let by = over.iter().map(|c| (dots.iter().filter(|p| c.1.contains(**p)).count(), c.0)).max().unwrap_or((0, 0));
                    (dots.iter().filter(|p| over.iter().any(|c| c.1.contains(**p))).count() as f64 * 100.0 / dots.len() as f64, by.1)
                }).max_by(|a, b| a.0.total_cmp(&b.0));
                f.hidden = worst.filter(|w| w.0 >= 40.0).map(|w| (w.1, w.0));
            }
        }
    }
}

#[inline(always)]
fn taps(src: &[u8], back: &[f64; 9], lines: &[[f64; 4]; 3], mid: f64, (w, h): (usize, usize)) -> Option<[u8; 4]> {
    let at = [mid - 0.25, mid + 0.25, mid - 0.25, mid + 0.25];
    let z: [f64; 4] = std::array::from_fn(|i| back[6] * at[i] + lines[2][i]);
    let near: [f64; 4] = std::array::from_fn(|i| 1.0 / z[i]);
    let u: [f32; 4] = std::array::from_fn(|i| ((back[0] * at[i] + lines[0][i]) * near[i] - 0.5) as f32);
    let v: [f32; 4] = std::array::from_fn(|i| ((back[3] * at[i] + lines[1][i]) * near[i] - 0.5) as f32);
    let (right, low) = ((w - 1) as f32, (h - 1) as f32);
    if !(0..4).fold(true, |ok, i| ok & (z[i] > 1e-6) & (u[i] >= 0.0) & (v[i] >= 0.0) & (u[i] < right) & (v[i] < low)) {
        return None;
    }
    let (c, d): ([usize; 4], [usize; 4]) = (std::array::from_fn(|i| u[i] as usize), std::array::from_fn(|i| v[i] as usize));
    let pair = |o: usize| src.get(o..).and_then(|s| s.first_chunk::<8>()).map_or(0, |p| u64::from_le_bytes(*p));
    let top: [u64; 4] = std::array::from_fn(|i| pair((d[i] * w + c[i]) * 4));
    let under: [u64; 4] = std::array::from_fn(|i| pair(((d[i] + 1) * w + c[i]) * 4));
    let one = top[0] & 0xffff_ffff;
    let both = one | one << 32;
    if (0..4).fold(0, |odd, i| odd | (top[i] ^ both) | (under[i] ^ both)) == 0 {
        return Some((one as u32).to_le_bytes());
    }
    let mut total = [0u32; 4];
    for i in 0..4 {
        let (fu, fv) = (((u[i] - c[i] as f32) * 256.0) as u32, ((v[i] - d[i] as f32) * 256.0) as u32);
        let share = [(256 - fu) * (256 - fv), fu * (256 - fv), (256 - fu) * fv, fu * fv];
        let (a, b) = (top[i].to_le_bytes(), under[i].to_le_bytes());
        for n in 0..4 {
            total[n] += a[n] as u32 * share[0] + a[n + 4] as u32 * share[1] + b[n] as u32 * share[2] + b[n + 4] as u32 * share[3];
        }
    }
    Some(total.map(|s| ((s + (1 << 17)) >> 18) as u8))
}

pub struct Canvas {
    cx: RenderContext,
    res: Resources,
    map: Pixmap,
    sum: Vec<u16>,
    grain: Vec<i8>,
    side: Option<Box<Canvas>>,
    pub hold: Vec<u8>,
}

impl Canvas {
    pub fn new(film: &Film) -> Canvas {
        Canvas::sized(film.w, film.h)
    }

    fn sized(w: u16, h: u16) -> Canvas {
        let set = RenderSettings { num_threads: 0, ..Default::default() };
        Canvas { cx: RenderContext::new_with(w, h, set), res: Resources::new(), map: Pixmap::new(w, h), sum: vec![], grain: vec![], side: None, hold: vec![] }
    }

    fn flat(&mut self, ops: &[Op], text: bool) -> Flat {
        let (w, h) = (self.map.width(), self.map.height());
        let key = same_picture(ops, text, (w, h));
        if let Ok(mut kept) = FLATS.lock()
            && let Some(f) = kept.iter().position(|f| f.key == key).and_then(|i| kept.remove(i))
        {
            kept.push_front(f.clone());
            return f;
        }
        let side = self.side.get_or_insert_with(|| Box::new(Canvas::sized(w, h)));
        side.draw(ops, text);
        let ink = inked(&side.map);
        let room = (FLAT_BYTES / (w as usize * h as usize * 4)).max(1);
        let old = FLATS.lock().ok().and_then(|mut kept| if kept.len() >= room { kept.pop_back() } else { None });
        let spare = old.and_then(|f| Arc::into_inner(f.map)).filter(|m| (m.width(), m.height()) == (w, h)).unwrap_or_else(|| Pixmap::new(w, h));
        let made = Flat { key, map: Arc::new(std::mem::replace(&mut side.map, spare)), ink };
        if let Ok(mut kept) = FLATS.lock() {
            kept.push_front(made.clone());
            kept.truncate(room);
        }
        made
    }

    fn tilted(&mut self, ops: &[Op], text: bool, m: &[f64; 9]) -> Pixmap {
        let (w, h) = (self.map.width(), self.map.height());
        let flat = self.flat(ops, text);
        let (wide, high) = (w as i64, h as i64);
        let back = undo(m);
        let mut out = Pixmap::new(w, h);
        let src = flat.map.data_as_u8_slice();
        let k = [-0.25, 0.25];
        let Some(ink) = flat.ink else {
            return out;
        };
        let near = [(ink.x0, ink.y0), (ink.x1, ink.y0), (ink.x0, ink.y1), (ink.x1, ink.y1)].iter().all(|p| project(m, p.0, p.1).is_some());
        let full = Rect::new(0.0, 0.0, w as f64, h as f64);
        let area = if near { seen_through(m, ink).inflate(2.0, 2.0).intersect(full) } else { full };
        let (x0, x1, y0, y1) = (area.x0 as usize, area.x1.ceil() as usize, area.y0 as usize, area.y1.ceil() as usize);
        for (y, row) in out.data_mut().chunks_exact_mut(w as usize).enumerate().take(y1).skip(y0) {
            let lines = [0, 1].map(|n| {
                let v = y as f64 + 0.5 + k[n];
                [0, 3, 6].map(|r| back[r + 1] * v + back[r + 2])
            });
            let lines = std::array::from_fn(|r| [lines[0][r], lines[0][r], lines[1][r], lines[1][r]]);
            for (x, px) in row.iter_mut().enumerate().take(x1).skip(x0) {
                if let Some([r, g, b, a]) = taps(src, &back, &lines, x as f64 + 0.5, (w as usize, h as usize)) {
                    *px = vello_cpu::color::PremulRgba8 { r, g, b, a };
                    continue;
                }
                let mut sum = [0.0f64; 4];
                for (sx, sy) in k.iter().flat_map(|a| k.iter().map(move |b| (*a, *b))) {
                    let Some((u, v)) = project(&back, x as f64 + 0.5 + sx, y as f64 + 0.5 + sy) else { continue };
                    let (u, v) = (u - 0.5, v - 0.5);
                    if u <= -1.0 || v <= -1.0 || u >= wide as f64 || v >= high as f64 {
                        continue;
                    }
                    let (a, b) = (u.floor(), v.floor());
                    for (i, j, p) in [(0, 0, (1.0 - (u - a)) * (1.0 - (v - b))), (1, 0, (u - a) * (1.0 - (v - b))), (0, 1, (1.0 - (u - a)) * (v - b)), (1, 1, (u - a) * (v - b))] {
                        let (c, d) = (a as i64 + i, b as i64 + j);
                        if c >= 0 && d >= 0 && c < wide && d < high {
                            let o = ((d * wide + c) * 4) as usize;
                            (0..4).for_each(|n| sum[n] += src[o + n] as f64 * p);
                        }
                    }
                }
                let v = sum.map(|s| (s / 4.0).round().min(255.0) as u8);
                *px = vello_cpu::color::PremulRgba8 { r: v[0], g: v[1], b: v[2], a: v[3] };
            }
        }
        out.recompute_may_have_transparency();
        out
    }

    pub fn draw(&mut self, ops: &[Op], text: bool) -> &[u8] {
        self.cx.reset();
        let mut skip = 0;
        let mut open = 0usize;
        for (i, op) in ops.iter().enumerate() {
            if i < skip {
                continue;
            }
            if let Op::Frost(p, k, t) = op {
                let back = Arc::new(self.behind(&ops[..i], text));
                let full = Rect::new(0.0, 0.0, back.width() as f64, back.height() as f64).to_path(0.1);
                self.cx.set_transform(*t);
                self.cx.push_clip_layer(p);
                self.cx.set_transform(Affine::IDENTITY);
                self.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::gaussian_blur(*k, EdgeMode::None)));
                self.cx.set_paint(Image { image: ImageSource::Pixmap(back), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                self.cx.set_paint_transform(Affine::IDENTITY);
                self.cx.fill_path(&full);
                self.cx.reset_paint_transform();
                self.cx.pop_layer();
                self.cx.pop_layer();
                continue;
            }
            match op {
                Op::Pop => open = open.saturating_sub(1),
                Op::Draw(..) | Op::Tilt(_) | Op::Frost(..) | Op::Mix(_) | Op::Fx(..) => {}
                _ => open += 1,
            }
            if let Op::Fx(kind, k, x, y) = op {
                let mut deep = 0;
                let end = ops[i..].iter().position(|o| {
                    deep += match o {
                        Op::Pop => -1,
                        Op::Draw(..) | Op::Frost(..) => 0,
                        _ => 1,
                    };
                    deep == 0
                }).map_or(ops.len(), |n| i + n);
                let inner = self.behind(&ops[i + 1..end], text);
                let p = Arc::new(fx(&inner, *kind, *k, *x, *y));
                let full = Rect::new(0.0, 0.0, p.width() as f64, p.height() as f64).to_path(0.1);
                self.cx.set_transform(Affine::IDENTITY);
                self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                self.cx.set_paint_transform(Affine::IDENTITY);
                self.cx.fill_path(&full);
                self.cx.reset_paint_transform();
                skip = end + 1;
                continue;
            }
            if let Op::Mix(mode) = op {
                let mut deep = 0;
                let end = ops[i..].iter().position(|o| {
                    deep += match o {
                        Op::Pop => -1,
                        Op::Draw(..) | Op::Frost(..) => 0,
                        _ => 1,
                    };
                    deep == 0
                }).map_or(ops.len(), |n| i + n);
                let back = self.behind(&ops[..i], text);
                let top = self.behind(&ops[i + 1..end], text);
                let p = Arc::new(mixed(&back, &top, *mode));
                let full = Rect::new(0.0, 0.0, p.width() as f64, p.height() as f64).to_path(0.1);
                self.cx.set_transform(Affine::IDENTITY);
                self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                self.cx.set_paint_transform(Affine::IDENTITY);
                self.cx.fill_path(&full);
                self.cx.reset_paint_transform();
                skip = end + 1;
                continue;
            }
            if let Op::Tilt(m) = op {
                let mut deep = 0;
                let end = ops[i..].iter().position(|o| {
                    deep += match o {
                        Op::Pop => -1,
                        Op::Draw(..) | Op::Frost(..) => 0,
                        _ => 1,
                    };
                    deep == 0
                }).map_or(ops.len(), |n| i + n);
                let p = Arc::new(self.tilted(&ops[i + 1..end], text, m));
                let full = Rect::new(0.0, 0.0, p.width() as f64, p.height() as f64).to_path(0.1);
                self.cx.set_transform(Affine::IDENTITY);
                self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                self.cx.set_paint_transform(Affine::IDENTITY);
                self.cx.fill_path(&full);
                self.cx.reset_paint_transform();
                skip = end + 1;
                continue;
            }
            match op {
                Op::Layer(o) => self.cx.push_opacity_layer(*o),
                Op::Blur(k, t) => {
                    self.cx.set_transform(*t);
                    self.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::gaussian_blur(*k, EdgeMode::None)));
                }
                Op::Glow(n, c, t) => {
                    self.cx.set_transform(*t);
                    self.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::DropShadow { dx: n[0] as f32, dy: n[1] as f32, std_deviation: n[2] as f32, color: *c, edge_mode: EdgeMode::None }));
                }
                Op::Clip(p, t) => {
                    self.cx.set_transform(*t);
                    self.cx.push_clip_layer(p);
                }
                Op::Blend(b, a, p, t) => {
                    self.cx.set_transform(*t);
                    self.cx.push_layer(Some(p), Some(*b), Some(*a), None, None);
                }
                Op::Tilt(_) | Op::Frost(..) | Op::Mix(_) | Op::Fx(..) => {}
                Op::Pop => self.cx.pop_layer(),
                Op::Draw(s, p, t, a) => {
                    self.cx.set_transform(*t);
                    match p {
                        Paint::Solid(c) => self.cx.set_paint(c.multiply_alpha(*a)),
                        Paint::Shade(g, m) => {
                            self.cx.set_paint(g.clone().multiply_alpha(*a));
                            self.cx.set_paint_transform(*m);
                        }
                    }
                    match s {
                        Shape2::Path(p) => self.cx.fill_path(p),
                        Shape2::Even(p) => {
                            self.cx.set_fill_rule(vello_cpu::peniko::Fill::EvenOdd);
                            self.cx.fill_path(p);
                            self.cx.set_fill_rule(vello_cpu::peniko::Fill::NonZero);
                        }
                        Shape2::Shadow(r, c, b) => self.cx.fill_blurred_rounded_rect(r, *c, *b),
                        Shape2::Line(p, w, soft) => {
                            let s = Stroke::new(*w);
                            self.cx.set_stroke(if *soft { s.with_caps(Cap::Round).with_join(Join::Round) } else { s.with_caps(Cap::Butt) });
                            self.cx.stroke_path(p);
                        }
                        Shape2::Pen(p, s) => {
                            self.cx.set_stroke(s.clone());
                            self.cx.stroke_path(p);
                        }
                        Shape2::Image(..) | Shape2::Clip(..) => {
                            let (p, path, m) = match s {
                                Shape2::Image(p, _, path, m) => (p.clone(), path, m),
                                Shape2::Clip(d, tag, i, path, m) => (crate::clip::frame(d, *tag, *i), path, m),
                                _ => continue,
                            };
                            let c = (*t * *m).as_coeffs();
                            let exact = [c[0] - 1.0, c[1], c[2], c[3] - 1.0, c[4] - c[4].round(), c[5] - c[5].round()].iter().all(|v| v.abs() < 1e-6);
                            let sampler = ImageSampler { quality: if exact && matches!(s, Shape2::Clip(..)) { ImageQuality::Medium } else { ImageQuality::High }, alpha: *a, ..Default::default() };
                            self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler });
                            self.cx.set_paint_transform(*m);
                            self.cx.fill_path(path);
                        }
                        Shape2::Glyphs(g) if text => {
                            let mut b = self.cx.glyph_run(&mut self.res, &g.font).font_size(g.size).hint(false).normalized_coords(&g.coords);
                            if g.skew {
                                b = b.glyph_transform(Affine::skew(-(14f64.to_radians().tan()), 0.0));
                            }
                            if g.bold {
                                let k = g.size as f64 * 0.02;
                                b = b.font_embolden(glifo::FontEmbolden::new(vello_cpu::kurbo::Diagonal2::new(k, k)));
                            }
                            let _ = b.fill_glyphs(g.glyphs.iter().copied());
                        }
                        Shape2::Glyphs(_) => {}
                    }
                    self.cx.reset_paint_transform();
                }
            }
        }
        (0..open).for_each(|_| self.cx.pop_layer());
        self.cx.flush();
        self.cx.render(&mut self.map, &mut self.res);
        self.map.data_as_u8_slice()
    }

    fn behind(&mut self, ops: &[Op], text: bool) -> Pixmap {
        let (w, h) = (self.map.width(), self.map.height());
        let mut side = self.side.take().unwrap_or_else(|| Box::new(Canvas::sized(w, h)));
        side.draw(ops, text);
        let out = side.map.clone();
        self.side = Some(side);
        out
    }

    pub fn average(&mut self, film: &Film, t: f64, n: usize, open: f64) -> Vec<u8> {
        let mut out = vec![];
        self.average_into(film, t, n, open, &mut out);
        out
    }

    pub fn average_into(&mut self, film: &Film, t: f64, n: usize, open: f64, out: &mut Vec<u8>) {
        self.blend(film, t, n, open, out);
        if film.grain > 0.0 {
            if self.grain.is_empty() {
                let mut x = 0x2545_f491u32;
                self.grain = (0..film.w as usize * film.h as usize)
                    .map(|_| {
                        x ^= x << 13;
                        x ^= x >> 17;
                        x ^= x << 5;
                        let n = ((x & 0xff) as f64 + (x >> 8 & 0xff) as f64) / 255.0 - 1.0;
                        (n * film.grain).round() as i8
                    })
                    .collect();
            }
            for (px, g) in out.as_chunks_mut::<4>().0.iter_mut().zip(&self.grain) {
                px[..3].iter_mut().for_each(|c| *c = c.saturating_add_signed(*g));
            }
        }
    }

    fn blend(&mut self, film: &Film, t: f64, n: usize, open: f64, out: &mut Vec<u8>) {
        out.clear();
        if n <= 1 {
            out.extend_from_slice(self.draw(&shot(film, t).ops, true));
            return;
        }
        let mut sum = std::mem::take(&mut self.sum);
        sum.clear();
        sum.resize(film.w as usize * film.h as usize * 4, 0);
        for k in 0..n {
            let s = shot_at(film, t + open * k as f64 / n as f64, t);
            sum.iter_mut().zip(self.draw(&s.ops, true)).for_each(|(a, b)| *a += *b as u16);
        }
        out.extend(sum.iter().map(|x| ((*x as usize + n / 2) / n) as u8));
        self.sum = sum;
    }
}

fn fx(src: &Pixmap, kind: u8, k: f32, x: f32, y: f32) -> Pixmap {
    use vello_cpu::color::PremulRgba8 as Px;
    let (w, h) = (src.width() as i32, src.height() as i32);
    let data = src.data();
    let at = |px: i32, py: i32| data[(py.clamp(0, h - 1) * w + px.clamp(0, w - 1)) as usize];
    let rnd = |a: i32, b: i32| {
        let v = ((a as f32 * 127.1 + b as f32 * 311.7 + x * 74.7).sin() * 43758.547).fract();
        v.abs()
    };
    let mut out = Pixmap::new(w as u16, h as u16);
    out.data_mut().chunks_mut(w as usize).enumerate().for_each(|(row, line)| {
        let py = row as i32;
        match kind {
            0 => {
                let band = py / (h / 22).max(8);
                let shift = if rnd(band, 1) < 0.5 { ((rnd(band, 2) - 0.5) * 2.0 * k * w as f32 * 0.14) as i32 } else { 0 };
                let part = (k * w as f32 * 0.014) as i32;
                for (px, o) in line.iter_mut().enumerate() {
                    let px = px as i32 + shift;
                    let (r, g, b) = (at(px + part, py), at(px, py), at(px - part, py));
                    *o = Px { r: r.r, g: g.g, b: b.b, a: g.a.max(r.a).max(b.a) };
                }
            }
            1 => {
                let part = (k * w as f32 * 0.035) as i32;
                for (px, o) in line.iter_mut().enumerate() {
                    let px = px as i32;
                    let (r, g, b) = (at(px + part, py), at(px, py), at(px - part, py));
                    *o = Px { r: r.r, g: g.g, b: b.b, a: g.a.max(r.a).max(b.a) };
                }
            }
            2 => {
                let reach = w.max(h) as f32;
                for (px, o) in line.iter_mut().enumerate() {
                    let (dx, dy) = (px as f32 - x, py as f32 - y);
                    let d = (dx * dx + dy * dy).sqrt().max(1.0);
                    let push = (d / reach * 34.0 - k * 9.0).sin() * k * reach * 0.022;
                    *o = at((px as f32 + dx / d * push) as i32, (py as f32 + dy / d * push) as i32);
                }
            }
            3 => {
                let long = k * w.max(h) as f32 * 0.22;
                for (px, o) in line.iter_mut().enumerate() {
                    let mut sum = [0u32; 4];
                    for i in 0..16 {
                        let f = (i as f32 / 15.0 - 0.5) * long;
                        let c = at((px as f32 + x * f) as i32, (py as f32 + y * f) as i32);
                        sum = [sum[0] + c.r as u32, sum[1] + c.g as u32, sum[2] + c.b as u32, sum[3] + c.a as u32];
                    }
                    *o = Px { r: (sum[0] / 16) as u8, g: (sum[1] / 16) as u8, b: (sum[2] / 16) as u8, a: (sum[3] / 16) as u8 };
                }
            }
            _ => {
                let cell = (w.min(h) / 26).max(4);
                for (px, o) in line.iter_mut().enumerate() {
                    let (cx, cy) = (px as i32 / cell, py / cell);
                    let (fx, fy) = ((px as i32 % cell) as f32 / cell as f32, (py % cell) as f32 / cell as f32);
                    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
                    let n = (rnd(cx, cy) * (1.0 - sx) + rnd(cx + 1, cy) * sx) * (1.0 - sy) + (rnd(cx, cy + 1) * (1.0 - sx) + rnd(cx + 1, cy + 1) * sx) * sy;
                    let far = n * 0.7 + 0.3 * (py as f32 / h as f32);
                    let m = ((k * 1.2 - far) / 0.1).clamp(0.0, 1.0);
                    let c = at(px as i32, py);
                    let s = |v: u8| (v as f32 * m) as u8;
                    *o = Px { r: s(c.r), g: s(c.g), b: s(c.b), a: s(c.a) };
                }
            }
        }
    });
    out.recompute_may_have_transparency();
    out
}

fn mixed(back: &Pixmap, top: &Pixmap, mode: vello_cpu::peniko::Mix) -> Pixmap {
    use vello_cpu::peniko::Mix;
    let mut out = Pixmap::new(top.width(), top.height());
    let lum = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let clip = |c: [f32; 3]| {
        let (l, n, x) = (lum(c), c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        let mut c = c;
        if n < 0.0 {
            c = c.map(|v| l + (v - l) * l / (l - n));
        }
        if x > 1.0 {
            c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
        }
        c
    };
    let set_lum = |c: [f32; 3], l: f32| {
        let d = l - lum(c);
        clip(c.map(|v| v + d))
    };
    let sat = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
    let set_sat = |c: [f32; 3], s: f32| {
        let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        if x > n { c.map(|v| (v - n) * s / (x - n)) } else { [0.0; 3] }
    };
    let one = |b: f32, s: f32| match mode {
        Mix::Multiply => b * s,
        Mix::Screen => b + s - b * s,
        Mix::Overlay => if b <= 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) },
        Mix::Darken => b.min(s),
        Mix::Lighten => b.max(s),
        Mix::ColorDodge => if b <= 0.0 { 0.0 } else if s >= 1.0 { 1.0 } else { (b / (1.0 - s)).min(1.0) },
        Mix::ColorBurn => if b >= 1.0 { 1.0 } else if s <= 0.0 { 0.0 } else { 1.0 - ((1.0 - b) / s).min(1.0) },
        Mix::HardLight => if s <= 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) },
        Mix::SoftLight => {
            let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
            if s <= 0.5 { b - (1.0 - 2.0 * s) * b * (1.0 - b) } else { b + (2.0 * s - 1.0) * (d - b) }
        }
        Mix::Difference => (b - s).abs(),
        Mix::Exclusion => b + s - 2.0 * b * s,
        _ => s,
    };
    for ((o, b), s) in out.data_mut().iter_mut().zip(back.data()).zip(top.data()) {
        if s.a == 0 {
            continue;
        }
        let (sa, ba) = (s.a as f32 / 255.0, b.a as f32 / 255.0);
        let cs = [s.r, s.g, s.b].map(|v| v as f32 / 255.0 / sa);
        let cb = if b.a == 0 { [0.0; 3] } else { [b.r, b.g, b.b].map(|v| v as f32 / 255.0 / ba) };
        let m = match mode {
            Mix::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
            Mix::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
            Mix::Color => set_lum(cs, lum(cb)),
            Mix::Luminosity => set_lum(cb, lum(cs)),
            _ => std::array::from_fn(|i| one(cb[i], cs[i])),
        };
        let c: [u8; 3] = std::array::from_fn(|i| (((1.0 - ba) * cs[i] + ba * m[i]) * sa * 255.0).round().clamp(0.0, 255.0) as u8);
        *o = vello_cpu::color::PremulRgba8 { r: c[0], g: c[1], b: c[2], a: s.a };
    }
    out.recompute_may_have_transparency();
    out
}

pub fn samples(a: &Shot, b: &Shot) -> usize {
    if a.ops.iter().any(|o| matches!(o, Op::Fx(..))) {
        return 1;
    }
    let mut far: f64 = 0.0;
    let gap = |p: Rect, q: Rect| [(p.x0 - q.x0).abs(), (p.y0 - q.y0).abs(), (p.x1 - q.x1).abs(), (p.y1 - q.y1).abs()].into_iter().fold(0.0, f64::max);
    for x in &a.facts {
        let Some(y) = b.facts.iter().find(|y| y.scene == x.scene && y.node == x.node) else { continue };
        far = far.max(gap(x.rect, y.rect));
        if x.ink.len() == y.ink.len() {
            far = x.ink.iter().zip(&y.ink).fold(far, |f, (p, q)| f.max(gap(*p, *q)));
        }
    }
    if far < 0.6 { 1 } else { (far / 1.5).ceil().clamp(4.0, 32.0) as usize }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(x: f64) -> Vec<Op> {
        vec![Op::Draw(Shape2::Path(Rect::new(x, 10.0, x + 20.0, 40.0).to_path(0.1)), Paint::Solid(AlphaColor::BLACK), Affine::IDENTITY, 1.0)]
    }

    fn tilted(x: f64, turn: f64) -> Vec<Op> {
        let mut ops = vec![Op::Tilt(plane((0.0, turn), Point::new(32.0, 32.0), 100.0))];
        ops.extend(block(x));
        ops.push(Op::Pop);
        ops
    }

    #[test]
    fn a_tilted_group_is_drawn_once_while_it_does_not_change() {
        let mut canvas = Canvas::sized(64, 64);
        let first = canvas.flat(&block(5.0), true).map;
        assert!(Arc::ptr_eq(&first, &Canvas::sized(64, 64).flat(&block(5.0), true).map));
        assert!(!Arc::ptr_eq(&first, &canvas.flat(&block(5.000_001), true).map));
        assert!(!Arc::ptr_eq(&first, &canvas.flat(&block(5.0), false).map));
        for (x, turn) in [(5.0, 20.0), (5.0, -15.0), (30.0, 20.0), (5.0, 20.0)] {
            let ops = tilted(x, turn);
            let reused = canvas.draw(&ops, true).to_vec();
            FLATS.lock().unwrap().clear();
            assert_eq!(reused, Canvas::sized(64, 64).draw(&ops, true));
        }
    }

    #[test]
    fn four_taps_of_one_colour_give_that_colour_and_edges_are_left_to_the_slow_path() {
        let same = [7u8, 80, 9, 200].repeat(64);
        let mut mixed = same.clone();
        mixed[(3 * 8 + 3) * 4] = 255;
        let back = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let lines = |y: f64| [[0.0; 4], [y - 0.25, y - 0.25, y + 0.25, y + 0.25], [1.0; 4]];
        assert_eq!(taps(&same, &back, &lines(3.5), 3.5, (8, 8)), Some([7, 80, 9, 200]));
        assert_eq!(taps(&mixed, &back, &lines(3.5), 3.5, (8, 8)), Some([147, 80, 9, 200]));
        assert_eq!(taps(&same, &back, &lines(0.5), 3.5, (8, 8)), None);
        assert_eq!(taps(&same, &back, &lines(3.5), 7.5, (8, 8)), None);
    }
}
