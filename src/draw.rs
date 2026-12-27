use crate::{
    formula::Now,
    reuse::{Glide, Mark, Sheet, base, changed, close, settled, depth, level, loose, meets, scaled, shade, steady},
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
    Image, ImageSource, Pixmap, RasterizerSettings, RenderContext, RenderSettings, Resources, TargetInit,
    color::{AlphaColor, Srgb},
    filter_effects::{EdgeMode, Filter, FilterPrimitive},
    kurbo::{Affine, BezPath, Cap, Circle, Ellipse, Join, Point, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke, Vec2},
    peniko::{ColorStop, Gradient, ImageQuality, ImageSampler},
};

#[derive(Clone)]
pub enum Paint {
    Solid(AlphaColor<Srgb>),
    Shade(Gradient, Affine),
    Tiles(Arc<crate::sheet::Tiles>),
}

#[derive(Clone)]
pub enum Shape2 {
    Path(BezPath),
    Even(BezPath),
    Shadow(Rect, f32, f32, bool),
    Line(BezPath, f64, bool),
    Pen(BezPath, Stroke),
    Glyphs(Glyphs),
    Image(Arc<crate::clip::Pic>, u64, BezPath, Affine),
    Clip(std::path::PathBuf, u64, usize, BezPath, Affine),
}

#[derive(Clone)]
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
    pub opacity: f64,
    pub look: u64,
    pub order: usize,
    pub solid: bool,
    pub scale: f64,
    pub color: Tint,
    pub lent: bool,
    pub flat: Option<(usize, Vec<Rect>)>,
    pub shown: Rect,
    pub drawn: Vec<Rect>,
    pub props: Vec<(usize, Rect, Rect)>,
    pub words: Vec<(usize, Rect, f64, f64, [Point; 4])>,
    pub letters: Vec<(f64, f64)>,
    pub parts: Vec<(usize, Rect, f64, f64)>,
    pub turn: f64,
    pub buried: Option<usize>,
    pub hidden: Option<(usize, f64)>,
    pub ops: (usize, usize, usize),
    pub base: Vec<f64>,
}

#[derive(Default)]
pub struct Shot {
    pub ops: Vec<Op>,
    pub facts: Vec<Fact>,
    pub lens: Option<(f64, Point)>,
    pub covers: Vec<(usize, BezPath)>,
    pub pieces: Vec<(usize, usize, usize)>,
    pub marks: Vec<crate::marks::Drawn>,
    pub over: Vec<(usize, usize)>,
}

fn glide(a: Rect, b: Rect, p: f64) -> Rect {
    Rect::new(a.x0 + (b.x0 - a.x0) * p, a.y0 + (b.y0 - a.y0) * p, a.x1 + (b.x1 - a.x1) * p, a.y1 + (b.y1 - a.y1) * p)
}

fn sides(m: Affine, size: f64) -> (f64, f64) {
    let c = m.as_coeffs();
    (c[0].hypot(c[1]) * size, c[2].hypot(c[3]) * size)
}

pub fn pressed(l: (f64, f64)) -> Option<(f64, &'static str)> {
    let (small, large) = (l.0.min(l.1), l.0.max(l.1));
    (large > small * 2.0).then(|| (large / small.max(0.01), if l.0 < l.1 { "narrower" } else { "flatter" }))
}

pub fn unreadable(l: (f64, f64), side: f64) -> bool {
    pressed(l).is_some_and(|p| p.0 > 25.0 || l.0.min(l.1) < side * 0.012)
}

fn cells(s: &Scene, t: f64, (w, h): (f64, f64), ahead: f64) -> BezPath {
    let u = ((t - s.start) / s.over.max(1e-6)).clamp(0.0, 1.0);
    let r = s.frame.map_or(Rect::new(w * 0.45, h * 0.45, w * 0.55, h * 0.55), |f| f.0);
    let side = (w.min(h) / 14.0).round().max(4.0);
    let c = r.center();
    let (nx, ny) = ((w / side).ceil() as i64 + 1, (h / side).ceil() as i64 + 1);
    let (ox, oy) = ((c.x - side / 2.0).rem_euclid(side).round() - side, (c.y - side / 2.0).rem_euclid(side).round() - side);
    let gap = |p: Point| (p.x - p.x.clamp(r.x0, r.x1)).hypot(p.y - p.y.clamp(r.y0, r.y1));
    let far = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|q| gap(Point::new(q.0, q.1))).fold(1.0, f64::max);
    let goes = far * 1.32 * (0.1 * u + 0.9 * u.powf(1.7)) + ahead * side;
    let open = |x: i64, y: i64| {
        let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
        v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
        let rough = ((v >> 8) & 0xFFFF) as f64 / 65535.0;
        let d = gap(Point::new(ox + (x as f64 + 0.5) * side, oy + (y as f64 + 0.5) * side));
        d + (rough * 2.6 - 0.4) * side * (d / side).min(1.0) <= goes
    };
    let mut out = BezPath::new();
    for y in 0..=ny {
        let mut x = 0;
        while x <= nx {
            let from = x;
            while x <= nx && open(x, y) {
                x += 1;
            }
            if x > from {
                out.extend(Rect::new(ox + from as f64 * side, oy + y as f64 * side, ox + x as f64 * side, oy + (y + 1) as f64 * side).to_path(0.1));
            }
            x += 1;
        }
    }
    out
}

fn rushed(s: &Scene, t: f64, p: f64) -> Vec2 {
    let u = ((t - s.start) / s.over.max(1e-6)).clamp(0.0, 1.0);
    Vec2::new(s.rush.0, s.rush.1) * s.over * crate::carry::late(u) * (1.0 - p)
}

pub fn area(n: &Node, t: f64) -> Rect {
    n.track.as_ref().filter(|k| !k.then.is_empty()).map_or_else(|| n.spot(t), |k| k.at(t).rect)
}

pub fn carried(n: &Node, t: f64) -> Affine {
    if !n.hand.is_empty() {
        let tip = n.rect.origin() + Vec2::new(n.rect.width() * 0.1, n.rect.height() * 0.1);
        return Affine::translate(crate::film::story::hand(&n.hand, t) - tip);
    }
    let Some(f) = &n.flight else { return Affine::IDENTITY };
    let (x, y, turn) = f.spot(t);
    let c = area(n, t).center();
    Affine::translate((x - c.x, y - c.y)) * if f.turn { Affine::rotate_about(turn.to_radians(), c) } else { Affine::IDENTITY }
}

fn spot(s: &Scene, i: usize, t: f64) -> Point {
    let n = &s.nodes[i];
    n.parents.iter().chain([&i]).fold(Affine::IDENTITY, |m, p| m * carried(&s.nodes[*p], t) * pose(&s.nodes[*p].look(t), &s.nodes[*p].moves, t, area(&s.nodes[*p], t)).at) * area(n, t).center()
}

pub fn part_rect(nodes: &[Node], node_i: usize, a: usize, b: usize, t: f64) -> Option<Rect> {
    let n = &nodes[node_i];
    let m = n.parents.iter().chain([&node_i]).fold(Affine::IDENTITY, |m, p| {
        let pn = &nodes[*p];
        m * carried(pn, t) * pose(&pn.look(t), &pn.moves, t, area(pn, t)).at
    });
    let Kind::Drawing(d) = &n.kind else { return None };
    let base = m * d.place(area(n, t), &n.look(t));
    let slots = d.slots(t - n.since);
    let now_at = Now { t, u: 0.0, slots: &slots };
    d.pieces.get(a..b)?.iter().filter_map(|x| {
        let path = x.live.as_ref().and_then(|l| l.path(t, &slots, &now_at).ok()).map_or(std::borrow::Cow::Borrowed(&x.path), std::borrow::Cow::Owned);
        let place = x.groups.iter().fold(base, |acc, &g| {
            let g = &d.groups[g];
            let at = g.live.as_ref().and_then(|l| l.at(&now_at).get("transform").and_then(|v| crate::vector::transform(v).ok())).unwrap_or(g.place);
            acc * at * pose(g.look(t), &g.moves, t, g.area).at
        });
        (path.elements().len() > 1).then(|| place.transform_rect_bbox(path.bounding_box()))
    }).reduce(|r1, r2| r1.union(r2)).filter(|r| r.is_finite() && r.width() + r.height() > 0.5)
}

pub fn lens(s: &Scene, t: f64, (w, h): (f64, f64)) -> Option<(f64, Point)> {
    if s.looks.is_empty() && s.drift == 1.0 {
        return None;
    }
    let all = s.canvas.unwrap_or(Rect::new(0.0, 0.0, w, h));
    let least = if s.canvas.is_some() { (w / all.width()).min(h / all.height()) * 0.9 } else { 1.0 };
    let (mut z, mut f, mut jolt) = (1.0f64, Point::new(w / 2.0, h / 2.0), Vec2::ZERO);
    for k in s.looks.iter().take_while(|k| t >= k.at) {
        let x = if k.time > 0.0 && k.at > 0.0 { ((t - k.at) / k.time).min(1.0) } else { 1.0 };
        let p = k.ease.at(x);
        if let Some(to) = k.zoom {
            z = (z.ln() + (to.ln() - z.ln()) * p).exp().max(least);
        }
        if let Some(a) = k.aim {
            let to = match a {
                Aim::Spot(x, y) => Point::new(x, y),
                Aim::Node(i) => spot(s, i, t),
                Aim::Part(i, a, b) => part_rect(&s.nodes, i, a, b, t).map_or(f, |r| r.center()),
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
    let within = |v: f64, half: f64, a: f64, b: f64| if b - a > half * 2.0 { v.clamp(a + half, b - half) } else { (a + b) / 2.0 };
    let f = Point::new(within(f.x, x, all.x0, all.x1), within(f.y, y, all.y0, all.y1)) + jolt / z;
    ((z - 1.0).abs() > 0.0005 || (f - Point::new(w / 2.0, h / 2.0)).hypot() > 0.3).then_some((z, f))
}

pub fn through(lens: Option<(f64, Point)>, depth: f64, (w, h): (f64, f64)) -> Affine {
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
            Tf::Skew(x, y) => Affine::skew(x.to_radians().tan(), y.to_radians().tan()),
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
        Tf::Skew(..) => Tf::Skew(0.0, 0.0),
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
                (Tf::Skew(a, b), Tf::Skew(c, d)) => Tf::Skew(mix(a, c), mix(b, d)),
                (x, _) => x,
            })
            .collect();
        return matrix(&v, size);
    }
    let (m, n) = (matrix(&a, size).as_coeffs(), matrix(&b, size).as_coeffs());
    Affine::new(std::array::from_fn(|i| mix(m[i], n[i])))
}

pub fn around<T: Clone>(f: &Frames, p: f64, get: impl Fn(&Frame) -> Option<T>, base: T) -> Option<(T, T, f64)> {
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
    pub outer: bool,
}

fn lean(tf: &[Tf]) -> (f64, f64) {
    tf.iter().fold((0.0, 0.0), |s, t| if let Tf::Tilt(x, y) = t { (s.0 + x, s.1 + y) } else { s })
}

pub fn project(m: &[f64; 9], x: f64, y: f64) -> Option<(f64, f64)> {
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
        (Cut::Ellipse(a, b, x, y), Cut::Ellipse(c, d, v, w)) => Cut::Ellipse(mix(a, c, size.0), mix(b, d, size.1), mix(x, v, size.0), mix(y, w, size.1)),
        (Cut::Shape(a), Cut::Shape(b)) if a.len() == b.len() => Cut::Shape(a.iter().zip(b.iter()).map(|(a, b)| (mix(a.0, b.0, size.0), mix(a.1, b.1, size.1))).collect()),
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
        Cut::Ellipse(a, b, x, y) => Ellipse::new((r.x0 + x.of(r.width()), r.y0 + y.of(r.height())), (a.of(r.width()).max(0.0), b.of(r.height()).max(0.0)), 0.0).to_path(0.1),
        Cut::Shape(all) => {
            let mut path = BezPath::new();
            for (i, (x, y)) in all.iter().enumerate() {
                let at = Point::new(r.x0 + x.of(r.width()), r.y0 + y.of(r.height()));
                if i == 0 { path.move_to(at) } else { path.line_to(at) }
            }
            path.close_path();
            path
        }
    }
}

fn outer(tf: &[Tf]) -> bool {
    tf.iter().find(|x| !matches!(x, Tf::Move(..))).is_some_and(|x| matches!(x, Tf::Tilt(..)))
}

pub fn phase(a: &crate::style::Anim, t: f64) -> Option<f64> {
    let x = (t - a.delay) / a.dur;
    if x < 0.0 && !a.before || x >= a.count && !a.after {
        return None;
    }
    let x = x.clamp(0.0, a.count);
    let round = if x >= a.count && x.fract() == 0.0 { (x - 1.0).max(0.0) } else { x.floor() };
    let p = (x - round).clamp(0.0, 1.0);
    Some(if a.reverse != (a.alternate && round % 2.0 == 1.0) { 1.0 - p } else { p })
}

pub fn eased(a: &crate::style::Anim, t: f64, p: f64, k: f64) -> f64 {
    let x = (t - a.delay) / a.dur;
    if (x < 0.0 || x >= a.count) && p <= 0.0 { 0.0 } else { a.ease.at(k) }
}

pub fn pose(s: &Style, moves: &[Move], t: f64, area: Rect) -> Pose {
    let size = (area.width(), area.height());
    let (mut o, mut m): (Option<f64>, Option<Affine>) = (None, None);
    let mut out = Pose { opacity: 1.0, at: Affine::IDENTITY, color: s.color, ground: None, blur: s.blur, cut: None, draw: s.draw, held: false, tilt: lean(&s.tf), outer: outer(&s.tf) };
    let mut cut = s.cut.clone();
    let mut own = true;
    let mut lead = s.own.map(|x| x.map(|x| matrix(&[x], size)));
    let hue = |mv: &Move, base: Tint| {
        let p = phase(&mv.anim, t)?;
        around(&mv.frames, p, |f| f.color, base).map(|(x, y, k)| x.lerp_rect(y, eased(&mv.anim, t, p, k).clamp(0.0, 1.0) as f32))
    };
    out.color = s.hues.iter().fold(s.color, |c, (_, mv)| hue(mv, c).unwrap_or(c));
    let base = out.color;
    for mv in moves {
        let a = &mv.anim;
        let Some(p) = phase(a, t) else { continue };
        let eased = |k: f64| eased(a, t, p, k);
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.opacity, s.opacity) {
            o = Some(o.unwrap_or(1.0) * (x + (y - x) * eased(k)).clamp(0.0, 1.0));
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.tf.clone(), s.tf.clone()) {
            own &= crate::css::BUILT_IN_NAMES.contains(&a.name.as_str());
            let (from, to, k2) = (lean(&x), lean(&y), eased(k));
            if from != to || from != (0.0, 0.0) {
                out.tilt = (from.0 + (to.0 - from.0) * k2, from.1 + (to.1 - from.1) * k2);
                out.outer = outer(if to == (0.0, 0.0) { &x } else { &y });
            }
            m = Some(m.unwrap_or(Affine::IDENTITY) * between(&x, &y, eased(k), size));
        }
        for (i, l) in lead.iter_mut().enumerate().filter(|(i, _)| mv.frames.0.iter().any(|f| f.own[*i].is_some())) {
            let still = [Tf::Move(Len::Px(0.0), Len::Px(0.0)), Tf::Rotate(0.0), Tf::Scale(1.0, 1.0)][i];
            if let Some((x, y, k)) = around(&mv.frames, p, |f| f.own[i], s.own[i].unwrap_or(still)) {
                *l = Some(between(&[x], &[y], eased(k), size));
            }
        }
        if let Some(c) = hue(mv, base) {
            out.color = c;
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.ground, ground(s).unwrap_or(AlphaColor::TRANSPARENT)) {
            out.ground = Some(x.lerp_rect(y, eased(k).clamp(0.0, 1.0) as f32));
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.blur, s.blur) {
            out.blur = (x + (y - x) * eased(k)).max(0.0);
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.draw, s.draw) {
            out.draw = (x + (y - x) * eased(k)).clamp(0.0, 1.0);
        }
        if let Some((x, y, k)) = around(&mv.frames, p, |f| f.cut.clone(), s.cut.clone().unwrap_or(Cut::Inset([Len::Px(0.0); 4], Len::Px(0.0)))) {
            let open = matches!(&y, Cut::Inset(e, _) if e.iter().all(|l| l.of(1000.0) == 0.0));
            let done = open && (x == y || k >= 1.0 || p >= 1.0);
            cut = if done && s.cut.is_none() { None } else { Some(cut_between(x, y, eased(k), size)) };
        }
        out.held |= a.name == "reveal" && p < 1.0;
    }
    let c = area.origin().to_vec2() + Vec2::new(s.origin.0.of(size.0), s.origin.1.of(size.1));
    out.opacity = if s.hidden { 0.0 } else { o.unwrap_or(s.opacity) };
    out.at = lead.into_iter().flatten().fold(Affine::translate(c), |m, l| m * l) * m.map_or_else(|| matrix(&s.tf, size), |m| if own { m * matrix(&s.tf, size) } else { m }) * Affine::translate(-c);
    if s.flip {
        out.at *= Affine::new([-1.0, 0.0, 0.0, 1.0, area.x0 + area.x1, 0.0]);
    }
    out.cut = cut.map(|c| cut_path(c, area));
    out
}

fn oval(r: Rect, (a, b): ([crate::style::Len; 4], [crate::style::Len; 4]), grow: f64) -> BezPath {
    let (w, h) = (r.width() - 2.0 * grow, r.height() - 2.0 * grow);
    let (x, y) = (a.map(|v| v.of(w).max(0.0)), b.map(|v| v.of(h).max(0.0)));
    let k = [w / (x[0] + x[1]), w / (x[2] + x[3]), h / (y[0] + y[3]), h / (y[1] + y[2])].into_iter().filter(|v| v.is_finite()).fold(1.0, f64::min);
    let c: [(f64, f64); 4] = std::array::from_fn(|i| if x[i] > 0.0 && y[i] > 0.0 { ((x[i] * k + grow).max(0.0), (y[i] * k + grow).max(0.0)) } else { (0.0, 0.0) });
    let bow = 1.0 - 0.5522847498;
    let mut p = BezPath::new();
    p.move_to((r.x0 + c[0].0, r.y0));
    p.line_to((r.x1 - c[1].0, r.y0));
    p.curve_to((r.x1 - c[1].0 * bow, r.y0), (r.x1, r.y0 + c[1].1 * bow), (r.x1, r.y0 + c[1].1));
    p.line_to((r.x1, r.y1 - c[2].1));
    p.curve_to((r.x1, r.y1 - c[2].1 * bow), (r.x1 - c[2].0 * bow, r.y1), (r.x1 - c[2].0, r.y1));
    p.line_to((r.x0 + c[3].0, r.y1));
    p.curve_to((r.x0 + c[3].0 * bow, r.y1), (r.x0, r.y1 - c[3].1 * bow), (r.x0, r.y1 - c[3].1));
    p.line_to((r.x0, r.y0 + c[0].1));
    p.curve_to((r.x0, r.y0 + c[0].1 * bow), (r.x0 + c[0].0 * bow, r.y0), (r.x0 + c[0].0, r.y0));
    p.close_path();
    p
}

fn round(s: &Style, r: Rect, grow: f64) -> BezPath {
    if let Some(b) = s.oval {
        return oval(r, (s.radius, b), grow);
    }
    let most = r.width().min(r.height()) / 2.0;
    let c = s.radius.map(|x| {
        let v = x.of(r.width()).min(most);
        if v > 0.0 { (v + grow).max(0.0) } else { 0.0 }
    });
    RoundedRect::from_rect(r, RoundedRectRadii::new(c[0], c[1], c[2], c[3])).to_path(0.1)
}

fn covered(s: &Style, ground: Option<Tint>) -> bool {
    let full = |c: &AlphaColor<Srgb>| c.components[3] >= 1.0;
    !s.clip_text
        && s.fills.iter().any(|f| match f {
            Fill::Solid(c) => full(&ground.unwrap_or(*c)),
            Fill::Linear(_, l) | Fill::Stripes(_, _, l) | Fill::Radial(_, _, _, l) | Fill::Conic(_, _, _, l) => l.iter().all(|x| full(&x.1)),
            Fill::Sheet(_) => false,
        })
}

fn beside(s: &Style, own: Rect, outline: &BezPath) -> BezPath {
    let far = s.shadows.iter().map(|(b, _)| b[0].abs().max(b[1].abs()) + b[2] * 2.0 + b[3].abs()).fold(4.0, f64::max) + 4.0;
    let mut out = own.inflate(far, far).to_path(0.1);
    out.extend(if out.area() * outline.area() > 0.0 { outline.reverse_subpaths() } else { outline.clone() });
    out
}

pub fn paint(f: &Fill, r: Rect) -> Paint {
    let list = |s: &[(f32, AlphaColor<Srgb>)]| s.iter().map(|x| ColorStop::from(*x)).collect::<Vec<_>>();
    match f {
        Fill::Solid(c) => Paint::Solid(*c),
        Fill::Sheet(x) => x.shade(r),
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
        Fill::Radial(circle, (x, y), size, s) => {
            let c = Point::new(r.x0 + x.of(r.width()), r.y0 + y.of(r.height()));
            let (w, h) = ((c.x - r.x0).abs().max((r.x1 - c.x).abs()), (c.y - r.y0).abs().max((r.y1 - c.y).abs()));
            let (rx, ry) = if let Some((a, b)) = size { (a.of(r.width()).max(0.01), b.of(r.height()).max(0.01)) } else if *circle { (w.hypot(h), w.hypot(h)) } else { (w * 2f64.sqrt(), h * 2f64.sqrt()) };
            let squash = Affine::translate(c.to_vec2()) * Affine::scale_non_uniform(1.0, (ry / rx.max(0.01)).max(0.001)) * Affine::translate(-c.to_vec2());
            Paint::Shade(Gradient::new_radial(c, rx.max(0.01) as f32).with_stops(list(s).as_slice()), squash)
        }
        Fill::Conic(from, (x, y), round, s) => {
            let c = Point::new(r.x0 + x.of(r.width()), r.y0 + y.of(r.height()));
            let sweep = Gradient::new_sweep(c, 0.0, (round * std::f64::consts::TAU) as f32).with_stops(list(s).as_slice());
            Paint::Shade(if *round < 1.0 { sweep.with_extend(vello_cpu::peniko::Extend::Repeat) } else { sweep }, Affine::rotate_about((from - 90.0).to_radians(), c))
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
    pub fn place(&self) -> Option<Affine> {
        match self {
            Op::Clip(_, t) | Op::Blur(_, t) | Op::Glow(_, _, t) | Op::Blend(_, _, _, t) | Op::Frost(_, _, t) | Op::Draw(_, _, t, _) => Some(*t),
            _ => None,
        }
    }

    pub fn look(&self, moved: bool) -> u64 {
        let mut h = DefaultHasher::new();
        self.feed(&mut h, moved, 1024.0);
        h.finish()
    }

    fn feed(&self, h: &mut DefaultHasher, moved: bool, fine: f64) {
        let exact = fine.is_infinite();
        let fine = if exact { 1.0 } else { fine };
        let whole = |t: &Affine| {
            let c = t.as_coeffs();
            [c[0] * fine, c[1] * fine, c[2] * fine, c[3] * fine, c[4], c[5]]
        };
        let from = |t: &Affine| {
            let c = t.as_coeffs();
            let s = [c[0], c[1], c[2], c[3]].map(|v| v * fine);
            if moved { [s[0], s[1], s[2], s[3], c[4], c[5]] } else { [s[0], s[1], s[2], s[3], 0.0, 0.0] }
        };
        let mut f = |v: &[f64]| v.iter().for_each(|x| if exact { x.to_bits().hash(h) } else { ((x * 1024.0).round() as i64).hash(h) });
        match self {
            Op::Layer(o) => f(&[1.0, *o as f64]),
            Op::Clip(p, t) => {
                f(&from(t));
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
                f(&from(t));
                way(p, &mut f);
                f(&[14.0, *k as f64]);
            }
            Op::Tilt(m) => m.iter().for_each(|x| x.to_bits().hash(h)),
            Op::Blend(b, a, p, t) => {
                f(&from(t));
                way(p, &mut f);
                f(&[12.0, *a as f64, 0.0]);
                format!("{b:?}").hash(h);
            }
            Op::Draw(s, p, t, a) => {
                f(&from(t));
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
                    Shape2::Shadow(r, a, b, calm) => {
                        f(&[5.0, r.x0, r.y0, r.x1, r.y1, *a as f64, *b as f64]);
                        if exact {
                            calm.hash(h);
                        }
                    }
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
                        f(&whole(m));
                        way(p, &mut f);
                        f(&[11.0, 0.0]);
                        (tag, i).hash(h);
                    }
                    Shape2::Glyphs(g) => {
                        f(&[7.0, g.size as f64]);
                        g.glyphs.iter().for_each(|x| f(&[x.id as f64, x.x as f64, x.y as f64]));
                        if g.line > 0.0 {
                            f(&[12.0, g.line]);
                        }
                        (g.tag, &g.coords, g.skew, g.bold).hash(h);
                    }
                    Shape2::Image(_, tag, p, m) => {
                        f(&whole(m));
                        way(p, &mut f);
                        f(&[8.0, 0.0]);
                        tag.hash(h);
                    }
                }
                match p {
                    Paint::Solid(c) => c.components.iter().for_each(|x| x.to_bits().hash(h)),
                    Paint::Shade(g, m) => format!("{g:?}{m:?}").hash(h),
                    Paint::Tiles(x) => x.key.hash(h),
                }
            }
        }
    }
}

pub fn fingerprint(ops: &[Op]) -> u64 {
    let mut h = DefaultHasher::new();
    ops.iter().for_each(|o| o.feed(&mut h, true, 1.0));
    h.finish()
}

pub fn fingerprint_bare(ops: &[Op]) -> u64 {
    let mut h = DefaultHasher::new();
    ops.iter().filter(|o| !matches!(o, Op::Draw(Shape2::Glyphs(_), ..))).for_each(|o| o.feed(&mut h, true, 1.0));
    h.finish()
}

pub fn same_picture(ops: &[Op], text: bool, size: (u16, u16)) -> u64 {
    same_of(ops.iter(), text, size)
}

fn same_of<'a>(ops: impl Iterator<Item = &'a Op>, text: bool, size: (u16, u16)) -> u64 {
    let mut h = DefaultHasher::new();
    (text, size, crate::clip::rough()).hash(&mut h);
    ops.for_each(|o| o.feed(&mut h, true, f64::INFINITY));
    h.finish()
}

pub fn same_in_sight(ops: &[Op], size: (u16, u16)) -> u64 {
    same_of(in_sight(ops, size).into_iter(), true, size)
}

fn in_sight(ops: &[Op], (w, h): (u16, u16)) -> Vec<&Op> {
    let all = Rect::new(-8.0, -8.0, w as f64 + 8.0, h as f64 + 8.0);
    let gone = |r: Rect| r.x1 < all.x0 || r.x0 > all.x1 || r.y1 < all.y0 || r.y0 > all.y1;
    let (mut out, mut open, mut dead) = (vec![], vec![], 0usize);
    for op in ops {
        let wraps = !matches!(op, Op::Draw(..) | Op::Frost(..) | Op::Pop);
        if dead > 0 {
            dead = if wraps { dead + 1 } else { dead - matches!(op, Op::Pop) as usize };
            continue;
        }
        let plain = open.iter().all(|p| *p);
        match op {
            Op::Clip(p, m) if plain && gone(m.transform_rect_bbox(p.bounding_box())) => {
                dead = 1;
                continue;
            }
            Op::Draw(Shape2::Path(p) | Shape2::Even(p), _, m, _) if plain && gone(m.transform_rect_bbox(p.bounding_box())) => continue,
            Op::Pop => {
                open.pop();
            }
            _ if wraps => open.push(matches!(op, Op::Clip(..) | Op::Layer(_))),
            _ => {}
        }
        out.push(op);
    }
    out
}

static FLATS: Mutex<VecDeque<Flat>> = Mutex::new(VecDeque::new());

pub fn flats() -> usize {
    FLATS.lock().map_or(0, |l| l.iter().map(|f| f.map.data().len() * 4).sum())
}

pub fn forget() {
    crate::clip::forget();
    crate::reuse::forget();
    if let Ok(mut l) = FLATS.lock() {
        l.clear();
    }
}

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

pub const SHUTTER: f64 = 0.3;

impl Film {
    pub fn asks(&self) -> bool {
        self.shutter.is_some() || self.scenes.iter().flat_map(|s| &s.nodes).any(|n| n.shutter.is_some())
    }

    pub fn asked(&self, (s, n): (usize, usize)) -> Option<f64> {
        let nodes = &self.scenes[s].nodes;
        nodes[n].shutter.or_else(|| nodes[n].parents.iter().rev().find_map(|p| nodes[*p].shutter)).or(self.shutter)
    }

    pub fn widest(&self) -> f64 {
        self.scenes.iter().flat_map(|s| &s.nodes).filter_map(|n| n.shutter).fold(self.shutter.unwrap_or(SHUTTER), f64::max)
    }
}

struct Walk<'a> {
    open: f64,
    span: f64,
    asked: bool,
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
    space: Option<crate::turn::Space>,
}

impl Walk<'_> {
    fn node(&mut self, i: usize, up: Affine, seen: f64) {
        let Some(open) = self.scene.nodes[i].shutter else { return self.shown(i, up, seen) };
        let asked = std::mem::replace(&mut self.asked, true);
        if open == self.open {
            self.shown(i, up, seen);
            self.asked = asked;
            return;
        }
        let before = (self.t, self.open, self.lens);
        (self.t, self.open) = (self.held + self.span * open, open);
        self.lens = lens(self.scene, self.t, self.size);
        let up = self.above(i);
        self.shown(i, up, seen);
        (self.t, self.open, self.lens) = before;
        self.asked = asked;
    }

    fn above(&self, i: usize) -> Affine {
        self.scene.nodes[i].parents.iter().fold(self.base * through(self.lens, 1.0, self.size), |up, p| {
            let n = &self.scene.nodes[*p];
            let look = n.look(self.t);
            let turned = n.track.as_ref().filter(|k| !k.then.is_empty()).map(|k| k.at(self.t));
            let own = match self.scene.canvas.filter(|_| *p == 0) {
                Some(c) => c.inflate(c.width(), c.height()),
                None => area(n, self.t),
            };
            self.near(n, up) * carried(n, self.t) * pose(turned.as_ref().map_or(&*look, |k| &k.style), &n.moves, self.t, own).at
        })
    }

    fn near(&self, n: &Node, up: Affine) -> Affine {
        match n.depth.filter(|_| self.lens.is_some()) {
            Some(d) => self.base * through(self.lens, d, self.size) * through(self.lens, 1.0, self.size).inverse() * self.base.inverse() * up,
            None => up,
        }
    }

    fn shown(&mut self, i: usize, up: Affine, seen: f64) {
        let n: &Node = &self.scene.nodes[i];
        let around = self.space.take();
        if !n.here(self.t) {
            return;
        }
        let look = n.look(self.t);
        let turned = n.track.as_ref().filter(|k| !k.then.is_empty()).map(|k| k.at(self.t));
        let s = turned.as_ref().map_or(&*look, |k| &k.style);
        let mut own = turned.as_ref().map_or_else(|| n.spot(self.t), |k| k.rect);
        if let Some(c) = self.scene.canvas.filter(|_| i == 0) {
            own = c.inflate(c.width(), c.height());
        }
        let now = pose(s, &n.moves, self.t, own);
        let o = now.opacity * n.track.as_ref().map_or(1.0, |k| k.alpha(self.t));
        if o <= 0.001 {
            return;
        }
        let up = self.near(n, up);
        let m = up * carried(n, self.t) * now.at;
        let c = m.as_coeffs();
        let scale = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
        if now.cut.as_ref().is_some_and(|p| p.bounding_box().area() < 1.0) {
            return;
        }
        let hinge = m * (own.origin() + Vec2::new(s.origin.0.of(own.width()), s.origin.1.of(own.height())));
        let lies = if now.outer { up * carried(n, self.t) } else { m };
        let space = (around.is_some() || s.solid).then(|| around.unwrap_or(crate::turn::Space::new(None, 1.0, hinge)).turned(now.tilt, lies, hinge));
        let mut seen = seen;
        if let Some(x) = space.filter(|_| !s.solid) {
            let flat = m.transform_rect_bbox(own);
            if x.thin(flat) || s.hide && x.away(flat.center()) {
                return;
            }
            if x.card && x.facing() < crate::turn::READ {
                seen = 0.0;
            }
        }
        let (from, order) = (self.shot.ops.len(), self.shot.facts.len());
        let mut wraps = 0;
        let tilt = match space {
            Some(x) => (!s.solid && !x.level()).then(|| x.plane()),
            None => (now.tilt.0.abs() + now.tilt.1.abs() > 0.02).then(|| crate::turn::leaned(now.tilt, lies, hinge, self.far).unwrap_or_else(|| plane(now.tilt, hinge, self.far))),
        };
        let inside = match space.filter(|_| s.solid) {
            Some(x) => Some(x.held()),
            None => s.far.map(|d| crate::turn::Space::new(Some(d), scale, m * (own.origin() + Vec2::new(s.eye.0.of(own.width()), s.eye.1.of(own.height()))))),
        };
        if let Some(t) = tilt {
            self.shot.ops.push(Op::Tilt(t));
            wraps += 1;
        }
        let held = now.held.then(|| up.transform_rect_bbox(own.inflate(s.size * 0.1, s.size * 0.12)));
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
        if !s.mask.is_empty() {
            self.shot.ops.push(Op::Blend(Default::default(), 1.0, own.to_path(0.1), m));
            wraps += 1;
        }
        let shapes = s.fills.len() + s.shadows.len() + s.wells.len() + s.fills.iter().filter(|f| matches!(f, Fill::Sheet(_))).count() + (s.border.0 > 0.0) as usize + s.edges.iter().filter(|e| e.0 > 0.0).count();
        let several = o < 0.999 && (shapes + n.kids.len() + matches!(n.kind, Kind::Text(_) | Kind::Image(..) | Kind::Clip(_)) as usize + if let Kind::Drawing(d) = &n.kind { d.pieces.len() * 2 } else { 0 } > 1 || !n.kids.is_empty());
        let a = if several {
            self.shot.ops.push(Op::Layer(o as f32));
            1.0
        } else {
            o as f32
        };
        let whole = self.cuts == 0 && tilt.is_none() && now.cut.is_none() && s.mask.is_empty() && !now.held && o * seen > 0.98;
        let solid = s.fills.iter().any(|f| matches!(f, Fill::Solid(c) if c.components[3] > 0.9) || matches!(f, Fill::Linear(_, s) if s.iter().all(|x| x.1.components[3] > 0.9)) || matches!(f, Fill::Sheet(x) if x.solid()));
        self.shot.facts.push(Fact { scene: self.index, node: i, rect: held.map_or(m.transform_rect_bbox(own), |h| h.intersect(m.transform_rect_bbox(own))), ink: vec![], opacity: o * seen, look: 0, order, color: now.color, lent: !s.hues.is_empty(), flat: None, shown: Rect::ZERO, drawn: vec![], props: vec![], words: vec![], letters: vec![], parts: vec![], turn: { let c = m.as_coeffs(); c[1].atan2(c[0]).to_degrees() }, buried: None, hidden: None, ops: (from, from, from), base: vec![], solid: solid && !s.clip_text || matches!(&n.kind, Kind::Image(..)) || matches!(&n.kind, Kind::Clip(c) if c.spots.is_none() && !c.clear), scale });
        if let Kind::Text(x) = &n.kind {
            self.shot.facts[order].letters = vec![sides(m, x.glyphs.iter().map(|g| g.size as f64).fold(0.0, f64::max))];
        }
        let mut shown = self.shot.facts[order].rect.intersect(self.view);
        if let Some(p) = &now.cut {
            shown = shown.intersect(m.transform_rect_bbox(p.bounding_box()));
        }
        self.shot.facts[order].shown = shown;
        if whole && self.shot.facts[order].solid && m.as_coeffs()[1].abs() < 1e-6 {
            self.shot.covers.push((order, shown.to_path(0.1)));
        }
        let outline = round(s, own, 0.0);
        if s.frost > 0.05 && o > 0.02 {
            self.shot.ops.push(Op::Frost(outline.clone(), (s.frost * scale * (o as f64).min(1.0)) as f32, m));
        }
        let bare = !s.shadows.is_empty() && own.area() > 0.0 && !covered(s, now.ground);
        if bare {
            self.shot.ops.push(Op::Clip(beside(s, own, &outline), m));
        }
        for (b, c) in s.shadows.iter().rev() {
            let r = own.inflate(b[3], b[3]) + Vec2::new(b[0], b[1]);
            let sides = s.radius.map(|x| x.of(r.width()));
            let soft = b[2] > 0.2;
            if s.oval.is_some() || !soft || sides.iter().any(|x| (x - sides[0]).abs() > b[2]) {
                if soft {
                    self.shot.ops.push(Op::Blur((b[2] / 2.0) as f32, m));
                }
                self.shot.ops.push(Op::Draw(Shape2::Path(round(s, r, b[3])), Paint::Solid(*c), m, a));
                (0..soft as usize).for_each(|_| self.shot.ops.push(Op::Pop));
                continue;
            }
            let most = (r.width().min(r.height()) / 2.0).max(0.0);
            let corner = if sides[0] > 0.0 { (sides[0].min(most) + b[3]).clamp(0.0, most) } else { 0.0 };
            self.shot.ops.push(Op::Draw(Shape2::Shadow(r, corner as f32, (b[2] / 2.0).max(0.01) as f32, false), Paint::Solid(*c), m, a));
        }
        if bare {
            self.shot.ops.push(Op::Pop);
        }
        if !s.clip_text {
            if let Some(c) = now.ground.filter(|_| ground(s).is_none()) {
                self.shot.ops.push(Op::Draw(Shape2::Path(outline.clone()), Paint::Solid(c), m, a));
            }
            for f in s.fills.iter().rev() {
                let tinted = now.ground.filter(|_| matches!(f, Fill::Solid(_))).map(Fill::Solid);
                let f = tinted.as_ref().unwrap_or(f);
                crate::sheet::lay(f, own, s, &outline, m, a, &mut self.shot.ops);
            }
        }
        for (b, c) in s.wells.iter().rev() {
            let e = |i: usize| s.border.0.max(s.edges[i].0);
            let r = Rect::new(own.x0 + e(3), own.y0 + e(0), (own.x1 - e(1)).max(own.x0 + e(3)), (own.y1 - e(2)).max(own.y0 + e(0)));
            let thin = -(e(0) + e(1) + e(2) + e(3)) / 4.0;
            let hole = r.inflate(-b[3], -b[3]) + Vec2::new(b[0], b[1]);
            let far = b[2] * 2.0 + b[0].abs() + b[1].abs() + b[3].abs() + 4.0;
            let mut ring = r.inflate(far, far).to_path(0.1);
            if hole.width() > 0.0 && hole.height() > 0.0 {
                ring.extend(round(s, hole, thin - b[3]));
            }
            let soft = b[2] > 0.2;
            self.shot.ops.push(Op::Clip(round(s, r, thin), m));
            if soft {
                self.shot.ops.push(Op::Blur((b[2] / 2.0) as f32, m));
            }
            self.shot.ops.push(Op::Draw(Shape2::Even(ring), Paint::Solid(*c), m, a));
            (0..1 + soft as usize).for_each(|_| self.shot.ops.push(Op::Pop));
        }
        if s.clip {
            self.shot.ops.push(Op::Clip(outline.clone(), m));
        }
        self.shot.facts[order].ops.1 = self.shot.ops.len();
        match &n.kind {
            Kind::Box => {}
            Kind::Drawing(d) => {
                let inner = d.place(own, s);
                let place = m * inner;
                let mut view = self.view;
                if d.photo {
                    let shown = inner.transform_rect_bbox(d.view).intersect(own);
                    view = view.intersect(m.transform_rect_bbox(shown));
                    self.shot.ops.push(Op::Clip(if s.cover { outline.clone() } else { shown.to_path(0.1) }, m));
                }
                let slots = d.slots(self.t - n.since);
                let held = if self.held == self.t { slots.clone() } else { d.slots(self.held - n.since) };
                let said = Now { t: self.held, u: 0.0, slots: &held };
                let now_at = Now { t: self.t, u: 0.0, slots: &slots };
                let mut poses: std::collections::HashMap<usize, (Pose, Affine, f64)> = Default::default();
                let (mut open, mut wraps): (&[usize], usize) = (&[], 0);
                for i in d.now(self.t) {
                    let x = &d.pieces[i];
                    if x.groups.iter().any(|g| !d.groups[*g].here(self.t)) {
                        continue;
                    }
                    for &g in &x.groups {
                        poses.entry(g).or_insert_with(|| {
                            let g = &d.groups[g];
                            let (at, seen) = g.live.as_ref().map_or((g.place, 1.0), |l| {
                                let a = l.at(&now_at);
                                (a.get("transform").and_then(|v| crate::vector::transform(v).ok()).unwrap_or(g.place), a.get("opacity").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0).clamp(0.0, 1.0))
                            });
                            (pose(g.look(self.t), &g.moves, self.t, g.area), at, seen)
                        });
                    }
                    let around = &x.groups[..x.groups.iter().rposition(|g| d.groups[*g].mist.is_some()).map_or(0, |k| k + 1)];
                    if around != open {
                        (0..wraps).for_each(|_| self.shot.ops.push(Op::Pop));
                        (open, wraps) = (around, 0);
                        for g in around.iter().map(|g| &d.groups[*g]) {
                            let mut wrap = |op: Op| {
                                self.shot.ops.push(op);
                                wraps += 1;
                            };
                            g.clip.iter().for_each(|c| wrap(Op::Clip(c.clone(), place)));
                            let Some(f) = &g.mist else { continue };
                            f.region.iter().for_each(|c| wrap(Op::Clip(c.clone(), place)));
                            f.glow.iter().for_each(|(k, c)| wrap(Op::Glow(*k, *c, place)));
                            if f.blur > 0.0 {
                                wrap(Op::Blur(f.blur as f32, place));
                            }
                        }
                    }
                    let path = x.live.as_ref().and_then(|l| l.path(self.t, &slots, &said).ok()).map_or(std::borrow::Cow::Borrowed(&x.path), std::borrow::Cow::Owned);
                    let mut part = if d.stagger > 0.0 { pose(s, &n.moves, self.t - i as f64 * d.stagger, own).draw } else { now.draw };
                    let (mut place, mut seen, mut tint) = (place, 1.0, now.color);
                    let mut clips: Vec<(vello_cpu::kurbo::BezPath, Affine)> = vec![];
                    for &g in &x.groups {
                        let (pose, at, shown) = &poses[&g];
                        place = place * *at * pose.at;
                        if let Some(c) = d.groups[g].clip.as_ref().filter(|_| !around.contains(&g)) {
                            let mut c = c.clone();
                            for (tag, live, turn) in &d.groups[g].cuts {
                                if let Ok(p) = crate::vector::shape(tag, &live.at(&now_at)) {
                                    c.extend((*turn * p).iter());
                                }
                            }
                            clips.push((c, place));
                        }
                        seen *= pose.opacity * shown;
                        part *= pose.draw;
                        tint = pose.color;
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
                    let (fill, stroke) = x.inks.as_ref().map_or((x.fill, x.stroke), |k| (crate::formula::step(&k[0], self.t).copied().unwrap_or(x.fill), crate::formula::step(&k[1], self.t).copied().unwrap_or(x.stroke)));
                    let own = a * seen as f32;
                    let pen = x.pen.as_ref().map(|l| l.at(&now_at)).unwrap_or_default();
                    let nib = |k: &str, d: f64| pen.get(k).and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).map_or(d, |v| v.max(0.0));
                    let (width, over) = (nib("stroke-width", x.width), (nib("fill-opacity", x.opacity.0).min(1.0), nib("stroke-opacity", x.opacity.1).min(1.0)));
                    if let Some((said, size)) = x.word.as_ref().filter(|_| path.elements().len() > 1 && fill != Ink::None).filter(|_| {
                        let r = place.transform_rect_bbox(path.bounding_box());
                        clips.iter().all(|(c, m)| m.transform_rect_bbox(c.bounding_box()).intersect(r).area() > r.area() * 0.4)
                    }) {
                        let b = path.bounding_box();
                        let r = place.transform_rect_bbox(b);
                        let corners = [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)].map(|p| place * Point::new(p.0, p.1));
                        let high = (corners[3] - corners[0]).hypot();
                        let tall = if said.chars().any(|c| c.is_uppercase() || c.is_ascii_digit() || "bdfhklt".contains(c)) { 0.73 } else { 0.55 };
                        self.shot.facts[order].words.push((i, r, (size * place.determinant().abs().sqrt()).min(high / tall), own as f64 * over.0, corners));
                        self.shot.facts[order].letters.push(sides(place, *size));
                    }
                    if TELL.load(std::sync::atomic::Ordering::Relaxed) && path.elements().len() > 1 && own > 0.02 {
                        let c = place.as_coeffs();
                        let area = place.transform_rect_bbox(path.bounding_box());
                        self.shot.facts[order].parts.push((i, area, own as f64, c[1].atan2(c[0]).to_degrees()));
                    }
                    if own > 0.3 && part > 0.1 && path.elements().len() > 1 {
                        let grow = if stroke == Ink::None { 0.0 } else { width / 2.0 };
                        let r = place.transform_rect_bbox(path.bounding_box().inflate(grow, grow)).intersect(view);
                        if r.width() > 1.0 && r.height() > 1.0 {
                            self.shot.facts[order].drawn.push(r);
                        }
                    }
                    if whole && !x.even && !d.photo && own > 0.98 && part > 0.99 && over.0 > 0.98 && matches!(fill, Ink::Own(c) if c.components[3] > 0.98) {
                        let solid = place * path.clone().into_owned();
                        if solid.bounding_box().intersect(self.view).area() > self.far * self.far * 0.005 {
                            self.shot.covers.push((order, solid));
                        }
                    }
                    let start = self.shot.ops.len();
                    clips.iter().for_each(|(c, m)| self.shot.ops.push(Op::Clip(c.clone(), *m)));
                    let first = self.shot.ops.len();
                    if let Some(c) = ink(fill).filter(|_| part > 0.002) {
                        let shown = if ink(stroke).is_some() { ((part - 0.7) / 0.3).clamp(0.0, 1.0) } else { part };
                        let path = path.clone().into_owned();
                        self.shot.ops.push(Op::Draw(if x.even { Shape2::Even(path) } else { Shape2::Path(path) }, c, place, own * over.0 as f32 * shown as f32));
                    }
                    if let Some((l, wave)) = x.level.and_then(|l| l.surface(path.bounding_box(), self.t).map(|w| (l, w))) {
                        self.shot.ops.push(Op::Clip(path.clone().into_owned(), place));
                        self.shot.ops.push(Op::Draw(Shape2::Path(wave), Paint::Solid(l.color), place, own));
                        self.shot.ops.push(Op::Pop);
                    }
                    if let Some(c) = ink(stroke).filter(|_| part > 0.002 && width > 0.0) {
                        let line = trim(&path, part);
                        let line = if let Some(l) = &x.slide {
                            let a = l.at(&now_at);
                            let gaps: Vec<f64> = a.get("dash").map_or("", String::as_str).split([' ', ',']).filter_map(|v| v.parse::<f64>().ok()).filter(|v| *v >= 0.0).collect();
                            let sum: f64 = gaps.iter().sum();
                            let slide = a.get("slide").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                            if sum <= 1e-6 { line } else { vello_cpu::kurbo::dash(line.iter(), slide.rem_euclid(sum), &gaps).collect() }
                        } else if x.dash.is_empty() { line } else { vello_cpu::kurbo::dash(line.iter(), 0.0, &x.dash).collect() };
                        self.shot.ops.push(Op::Draw(Shape2::Line(line, width, x.round), c, place, own * over.1 as f32));
                        if x.under && self.shot.ops.len() == first + 2 {
                            self.shot.ops.swap(first, first + 1);
                        }
                    }
                    clips.iter().for_each(|_| self.shot.ops.push(Op::Pop));
                    self.shot.pieces.push((start, self.shot.ops.len(), i));
                }
                (0..wraps).for_each(|_| self.shot.ops.push(Op::Pop));
                if d.photo {
                    self.shot.ops.push(Op::Pop);
                }
            }
            Kind::Lottie(l) => {
                let place = m * fit(Rect::new(0.0, 0.0, l.made.width as f64, l.made.height as f64), own);
                l.ops(self.t, place, a, &mut self.shot.ops);
            }
            Kind::Image(..) | Kind::Clip(_) => {
                let (w, h) = match &n.kind {
                    Kind::Image(p, _) => (p.width() as f64, p.height() as f64),
                    Kind::Clip(c) => (c.size.0 as f64, c.size.1 as f64),
                    _ => return,
                };
                let grown = if let Kind::Clip(c) = &n.kind { c.pick(self.t).3 } else { 1.0 };
                let seat = crate::style::seat(own, (w, h), s);
                let aim = if let Kind::Clip(c) = &n.kind { c.aim(self.t).filter(|_| grown > 1.0) } else { None };
                let middle = aim.map_or(own.center(), |(x, y)| {
                    let at = seat * vello_cpu::kurbo::Point::new(x * w, y * h);
                    let hold = |at: f64, goal: f64, a: f64, b: f64| ((grown * at - goal) / (grown - 1.0)).clamp(a, b);
                    vello_cpu::kurbo::Point::new(hold(at.x, own.center().x, own.x0, own.x1), hold(at.y, own.y0 + own.height() * if own.height() > own.width() * 1.2 { 0.34 } else { 0.42 }, own.y0, own.y1))
                }).to_vec2();
                let place = Affine::translate(middle) * Affine::scale(grown) * Affine::translate(-middle) * seat;
                let shown = place.transform_rect_bbox(Rect::new(0.0, 0.0, w, h)).intersect(own);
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
                    Kind::Clip(c) => {
                        let (dir, tag, i, _) = c.pick(self.t);
                        let i = if self.asked && c.spots.is_some() { crate::clip::between(c.index(self.held), (self.t - self.held) * c.fps) } else { i };
                        Shape2::Clip(dir.to_path_buf(), tag, i, path, place)
                    }
                    _ => return,
                };
                self.shot.ops.push(Op::Draw(what, Paint::Solid(AlphaColor::WHITE), m, a));
            }
            Kind::Text(x) => {
                let x = n.text(self.t).unwrap_or(x);
                let runs = x.count.as_ref().and_then(|k| count_step(k, self.held)).unwrap_or(turned.as_ref().and_then(|k| k.glyphs.as_ref()).unwrap_or(&x.glyphs));
                let m = if x.count.as_ref().and_then(|k| count_step(k, self.held)).is_some() { m * Affine::translate(own.origin() - n.rect.origin()) } else { m };
                if turned.is_some() {
                    let most = |g: &[crate::film::Glyphs]| g.iter().map(|g| g.size as f64).fold(0.0, f64::max);
                    if most(runs) > 0.0 && most(&x.glyphs) > 0.0 {
                        self.shot.facts[order].scale *= most(runs) / most(&x.glyphs);
                    }
                }
                let mut parts: Vec<((usize, usize), Rect)> = vec![];
                for g in runs {
                    let key = (g.span, if x.split { g.part } else { 0 });
                    match parts.iter_mut().find(|p| p.0 == key) {
                        Some(p) => p.1 = p.1.union(g.rect),
                        None => parts.push((key, g.rect)),
                    }
                }
                let (mut ink, mut base): (Vec<Rect>, Vec<f64>) = (vec![], vec![]);
                let mut inks: Vec<(usize, Tint, f64)> = vec![];
                for (key, zone) in parts {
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
                        (neutral.opacity, neutral.tf, neutral.own, neutral.blur, neutral.cut) = (1.0, vec![], [None; 3], 0.0, None);
                        steps.push((pose(&neutral, &root.moves, t, zone), root.style.size));
                        if s.hues.is_empty() || !root.style.tints.is_empty() {
                            tint[0] = steps[0].0.color;
                        }
                    }
                    if key.0 > 0 {
                        steps.push((pose(crate::formula::step(&span.looks, self.t).unwrap_or(&span.style), &span.moves, self.t, zone), span.style.size));
                        tint[1] = steps[steps.len() - 1].0.color;
                    }
                    for (q, size) in steps {
                        if o2 * q.opacity <= 0.001 {
                            o2 = 0.0;
                            break;
                        }
                        if q.held {
                            let w = m2.transform_rect_bbox(zone.inflate(size * 0.1, size * 0.1));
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
                            let r = Rect::new(zone.x0 - span.style.size * 0.12, zone.y0 - span.style.size * 0.12, zone.x1 + span.style.size * 0.12, zone.y1 + span.style.size * 0.08);
                            crate::sheet::lay(f, r, &span.style, &round(&span.style, r, 0.0), m2, a * o2 as f32, &mut self.shot.ops);
                        }
                    }
                    let shade = |st: &Style, r: Rect, own: Tint| match st.fills.first() {
                        Some(f) if st.clip_text => paint(f, r),
                        _ => Paint::Solid(own),
                    };
                    let look = if key.0 == 0 { s } else { &span.style };
                    let mut a = a * o2 as f32;
                    let mut rims: Vec<(BezPath, f32)> = vec![];
                    let own_ink = if key.0 == 0 { shade(s, own, tint[0]) } else { shade(&span.style, zone, tint[1]) };
                    let wide = look.rim.0;
                    let edge = look.rim.1.unwrap_or(tint[(key.0 > 0) as usize]);
                    let hollow = wide > 0.0 && matches!(&own_ink, Paint::Solid(c) if c.components[3] < 0.05);
                    if !look.casts.is_empty() || wide > 0.0 && !hollow {
                        if a < 0.999 {
                            self.shot.ops.push(Op::Layer(a));
                            a = 1.0;
                            inner += 1;
                        }
                        rims = runs.iter().filter(|g| (g.span, if x.split { g.part } else { 0 }) == key && g.fade > 0.001).map(|g| (crate::film::outlines(g), g.fade)).collect();
                        for (b, c) in look.casts.iter().rev().filter(|c| c.1.components[3] > 0.0) {
                            let place = m2 * Affine::translate((b[0], b[1]));
                            let soft = b[2] > 0.2;
                            let both = wide > 0.0 && c.components[3] < 0.999;
                            if soft {
                                self.shot.ops.push(Op::Blur((b[2] / 2.0) as f32, place));
                            }
                            if both {
                                self.shot.ops.push(Op::Layer(c.components[3]));
                            }
                            let tone = Paint::Solid(if both { c.with_alpha(1.0) } else { *c });
                            for (p, fade) in &rims {
                                if !hollow {
                                    self.shot.ops.push(Op::Draw(Shape2::Path(p.clone()), tone.clone(), place, a * fade));
                                }
                                if wide > 0.0 {
                                    self.shot.ops.push(Op::Draw(Shape2::Line(p.clone(), wide, true), tone.clone(), place, a * fade));
                                }
                            }
                            (0..both as usize + soft as usize).for_each(|_| self.shot.ops.push(Op::Pop));
                        }
                        if wide <= 0.0 || hollow {
                            rims.clear();
                        }
                        let filled = match look.fills.first().filter(|_| look.clip_text) {
                            Some(f) if !matches!(f, Fill::Solid(_)) => f.tones().iter().all(|c| c.components[3] > 0.99),
                            _ => matches!(&own_ink, Paint::Solid(c) if c.components[3] > 0.99),
                        };
                        for (p, fade) in &rims {
                            if filled && *fade > 0.99 && wide >= look.size * 0.03 {
                                self.shot.ops.push(Op::Draw(Shape2::Path(p.clone()), Paint::Solid(edge), m2, a));
                            }
                            if look.under {
                                self.shot.ops.push(Op::Draw(Shape2::Line(p.clone(), wide, true), Paint::Solid(edge), m2, a * fade));
                            }
                        }
                    }
                    if hollow {
                        let seen = if key.0 == 0 { &mut self.shot.facts[order].color } else { &mut tint[1] };
                        *seen = edge;
                    }
                    for g in runs.iter().filter(|g| (g.span, if x.split { g.part } else { 0 }) == key) {
                        if g.fade <= 0.001 {
                            continue;
                        }
                        let p = if hollow { Paint::Solid(edge) } else { own_ink.clone() };
                        let ruled = look.rule.color.map_or(p.clone(), Paint::Solid);
                        if let Some(u) = g.underline {
                            self.shot.ops.push(Op::Draw(Shape2::Path(u.to_path(0.1)), ruled.clone(), m2, a * g.fade));
                        }
                        self.shot.ops.push(Op::Draw(Shape2::Glyphs(if hollow { crate::film::Glyphs { line: wide, ..g.clone() } } else { g.clone() }), p.clone(), m2, a * g.fade));
                        if let Some(u) = g.struck {
                            self.shot.ops.push(Op::Draw(Shape2::Path(u.to_path(0.1)), ruled, m2, a * g.fade));
                        }
                        if o2 * g.fade as f64 > 0.3 {
                            let c = m2.as_coeffs();
                            let r = if c[1].abs() + c[2].abs() < 1e-9 { Some(m2.transform_rect_bbox(g.ink)) } else { (0..g.glyphs.len()).filter_map(|i| crate::spot::letter_box(g, i, m2)).reduce(|a, b| a.union(b)) };
                            let r = r.unwrap_or(m2.transform_rect_bbox(g.ink));
                            let r = window.map_or(r, |w| r.intersect(w));
                            let r = held.map_or(r, |h| r.intersect(h));
                            if r.width() > 1.0 && r.height() > 1.0 {
                                ink.push(r);
                                let plain = key.0 > 0 && !hollow && !span.style.clip_text;
                                inks.push((if plain { key.0 } else { 0 }, tint[1], r.area()));
                                base.push((m2 * Point::new(g.glyphs[0].x as f64, g.glyphs[0].y as f64)).y);
                            }
                        }
                    }
                    for (p, fade) in rims.into_iter().filter(|_| !look.under) {
                        self.shot.ops.push(Op::Draw(Shape2::Line(p, wide, true), Paint::Solid(edge), m2, a * fade));
                    }
                    (0..inner).for_each(|_| self.shot.ops.push(Op::Pop));
                }
                if let Some((from, done, _)) = x.caret.filter(|c| self.t >= c.0 && self.t < c.2) {
                    let last = runs.iter().filter(|g| x.stagger.get(g.part).is_some_and(|d| self.t >= d + from + 0.12)).last();
                    if let Some(g) = last.or(runs.first()).filter(|_| self.t < done || ((self.t - done) / 0.5) as i64 % 2 == 0) {
                        let size = g.size as f64;
                        let left = if last.is_some() { g.rect.x1 + size * 0.07 } else { g.rect.x0 };
                        let bar = Rect::new(left, g.rect.y0 - size * 0.12, left + size * 0.075, g.rect.y1 - size * 0.02);
                        self.shot.ops.push(Op::Draw(Shape2::Path(RoundedRect::from_rect(bar, size * 0.035).to_path(0.1)), Paint::Solid(now.color), m, a));
                    }
                }
                if inks.iter().all(|k| k.0 > 0) && let Some(k) = inks.iter().max_by(|a, b| a.2.total_cmp(&b.2)) {
                    let f = &mut self.shot.facts[order];
                    f.lent |= k.1 != f.color;
                    f.color = k.1;
                }
                self.shot.facts[order].ink = ink;
                self.shot.facts[order].base = base;
            }
        }
        let print = fingerprint(&self.shot.ops[from..]);
        self.shot.facts[order].look = print;
        let before = (self.view, self.cuts);
        if s.clip {
            self.view = self.view.intersect(m.transform_rect_bbox(own));
        }
        self.cuts += (now.cut.is_some() || !s.mask.is_empty() || now.held || tilt.is_some()) as usize;
        for k in &n.kids {
            self.space = inside;
            self.node(*k, m, seen * o);
        }
        self.space = None;
        (self.view, self.cuts) = before;
        if s.clip {
            self.shot.ops.push(Op::Pop);
        }
        let b = own;
        for (i, (w, c)) in s.edges.iter().enumerate().filter(|e| e.1.0 > 0.0) {
            let r = [Rect::new(b.x0, b.y0, b.x1, b.y0 + w), Rect::new(b.x1 - w, b.y0, b.x1, b.y1), Rect::new(b.x0, b.y1 - w, b.x1, b.y1), Rect::new(b.x0, b.y0, b.x0 + w, b.y1)][i];
            self.shot.ops.push(Op::Draw(Shape2::Path(r.to_path(0.1)), Paint::Solid(*c), m, a));
        }
        if s.border.0 > 0.0 {
            let w = s.border.0;
            let line = round(s, own.inflate(-w / 2.0, -w / 2.0), -w / 2.0);
            let line = match s.dashes {
                1 => vello_cpu::kurbo::dash(line.iter(), 0.0, &[w * 3.0, w * 2.0]).collect(),
                2 => vello_cpu::kurbo::dash(line.iter(), 0.0, &[0.01, w * 2.0]).collect(),
                _ => line,
            };
            self.shot.ops.push(Op::Draw(Shape2::Line(line, w, s.dashes == 2), Paint::Solid(s.border.1), m, a));
        }
        if s.ring.0 > 0.0 {
            let (w, _, gap) = s.ring;
            let grow = gap + w / 2.0;
            self.shot.ops.push(Op::Draw(Shape2::Line(round(s, own.inflate(grow, grow), grow), w, false), Paint::Solid(s.ring.1), m, a));
        }
        if several {
            self.shot.ops.push(Op::Pop);
        }
        if !s.mask.is_empty() {
            use vello_cpu::peniko::{BlendMode, Compose, Mix};
            let all = own.inflate(4.0, 4.0).to_path(0.1);
            self.shot.ops.push(Op::Blend(BlendMode::new(Mix::Normal, Compose::DestIn), 1.0, all.clone(), m));
            s.mask.iter().rev().for_each(|f| self.shot.ops.push(Op::Draw(Shape2::Path(all.clone()), paint(f, own), m, 1.0)));
            self.shot.ops.push(Op::Pop);
        }
        (0..wraps).for_each(|_| self.shot.ops.push(Op::Pop));
        self.shot.facts[order].ops.2 = self.shot.ops.len();
        if let Some(t) = tilt {
            for f in &mut self.shot.facts[order..] {
                f.flat = Some((order, f.ink.clone()));
                f.rect = seen_through(&t, f.rect);
                f.base = f.ink.iter().zip(&f.base).map(|(r, b)| project(&t, r.center().x, *b).map_or(*b, |p| p.1)).collect();
                f.ink.iter_mut().for_each(|r| *r = seen_through(&t, *r));
            }
        }
    }
}

pub fn shot(film: &Film, t: f64) -> Shot {
    let t = film.turned(t);
    shot_at(film, t, t)
}

const WHOLE: f64 = 0.95;

fn whole(op: &Op, cuts: &[(&BezPath, Affine)], (w, h): (f64, f64)) -> bool {
    let (path, at) = match op {
        Op::Draw(Shape2::Path(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _), _, t, _) => (p, *t),
        _ => return false,
    };
    let all: Vec<(&BezPath, Affine)> = cuts.iter().copied().chain([(path, at)]).collect();
    let full = Rect::new(0.0, 0.0, w, h);
    if all.iter().any(|(p, m)| m.transform_rect_bbox(p.bounding_box()).intersect(full).area() < WHOLE * full.area()) {
        return false;
    }
    let all: Vec<(&BezPath, Affine)> = all.iter().map(|(p, m)| (*p, m.inverse())).collect();
    let n = 100;
    let hit = (0..n * n).filter(|i| {
        let spot = Point::new(((i % n) as f64 + 0.5) / n as f64 * w, ((i / n) as f64 + 0.5) / n as f64 * h);
        all.iter().all(|(p, m)| p.contains(*m * spot))
    });
    hit.count() as f64 >= WHOLE * (n * n) as f64
}

fn groups(ops: &[Op], (from, to): (usize, usize), inside: u64, each: &mut impl FnMut(usize, usize, u64) -> bool) {
    let mut i = from;
    while i < to {
        let end = close(ops, i).min(to);
        let own = fingerprint(&ops[i..end]);
        if each(i, end, inside.rotate_left(7) ^ own) && end > i + 1 {
            groups(ops, (i + 1, end - 1), inside.rotate_left(7) ^ fingerprint(&ops[i..i + 1]), each);
        }
        i = end;
    }
}

fn staying(ops: &[Op], other: &[Op], size: (f64, f64)) -> Vec<bool> {
    let mut there = std::collections::HashSet::new();
    groups(other, (0, other.len()), 0, &mut |_, _, key| {
        there.insert(key);
        true
    });
    let mut stay = vec![false; ops.len()];
    let mut open: Vec<(usize, usize)> = vec![];
    groups(ops, (0, ops.len()), 0, &mut |i, end, key| {
        open.retain(|o| i < o.1);
        let flat = open.iter().all(|o| !matches!(ops[o.0], Op::Tilt(_)));
        let cuts: Vec<(&BezPath, Affine)> = open.iter().filter_map(|o| if let Op::Clip(p, m) | Op::Blend(_, _, p, m) = &ops[o.0] { Some((p, *m)) } else { None }).collect();
        let same = there.contains(&key);
        if same || flat && whole(&ops[i], &cuts, size) {
            stay[i..end].fill(true);
            open.iter().for_each(|o| (stay[o.0], stay[o.1 - 1]) = (true, true));
        }
        open.push((i, end));
        !same
    });
    stay
}

fn waiting(s: &mut Shot, stay: &[bool], k: f64) {
    let cuts: Vec<usize> = s.over.iter().flat_map(|o| [o.0, o.1]).collect();
    let (mut ops, mut at, mut open, mut deep) = (Vec::with_capacity(s.ops.len() + 8), vec![], false, 0);
    for (i, op) in std::mem::take(&mut s.ops).into_iter().enumerate() {
        if open && deep == 0 && (stay[i] || cuts.contains(&i)) {
            ops.push(Op::Pop);
            open = false;
        }
        at.push(ops.len());
        if !stay[i] {
            if !open {
                ops.push(Op::Layer(k as f32));
                open = true;
            }
            deep += match op {
                Op::Pop => -1,
                Op::Draw(..) | Op::Frost(..) => 0,
                _ => 1,
            };
        }
        ops.push(op);
    }
    if open {
        ops.push(Op::Pop);
    }
    at.push(ops.len());
    let to = |i: usize| at[i.min(at.len() - 1)];
    for f in &mut s.facts {
        if !stay.iter().take(f.ops.2).skip(f.ops.0).any(|v| *v) {
            f.opacity *= k;
        }
        f.ops = (to(f.ops.0), to(f.ops.1), to(f.ops.2));
    }
    s.pieces.iter_mut().for_each(|p| (p.0, p.1) = (to(p.0), to(p.1)));
    s.over.iter_mut().for_each(|p| *p = (to(p.0), to(p.1)));
    s.ops = ops;
}

fn returning(film: &Film, t: f64, frame: f64) -> Shot {
    let q = ((t - film.end()) / (film.last() - film.end()).max(1e-9)).clamp(0.0, 1.0);
    let soft = |v: f64| { let v = v.clamp(0.0, 1.0); v * v * (3.0 - 2.0 * v) };
    let p = soft(q);
    let (mut old, mut new) = (plain_at(film, t, frame), plain_at(film, 0.0, 0.0));
    let size = (film.w as f64, film.h as f64);
    let (a, b) = (staying(&old.ops, &new.ops, size), staying(&new.ops, &old.ops, size));
    waiting(&mut old, &a, soft(1.0 - 2.0 * q));
    waiting(&mut new, &b, soft(2.0 * q - 1.0));
    if film.clear {
        old.ops.insert(0, Op::Layer((1.0 - p) as f32));
        old.ops.push(Op::Pop);
        old.shift(1);
    }
    new.shift(old.ops.len() + 1);
    let mut ops = std::mem::take(&mut old.ops);
    ops.push(Op::Layer(p as f32));
    ops.append(&mut new.ops);
    ops.push(Op::Pop);
    let over: Vec<(usize, usize)> = old.over.iter().chain(&new.over).copied().collect();
    let (mut out, seen) = if q < 0.5 { (old, 1.0 - p) } else { (new, p) };
    out.facts.iter_mut().for_each(|f| f.opacity *= seen);
    (out.ops, out.over) = (ops, over);
    out
}

fn shot_at(film: &Film, t: f64, frame: f64) -> Shot {
    if film.back > 0.0 && t > film.end() + 1e-9 { returning(film, t, frame) } else { plain_at(film, t, frame) }
}

pub fn alone(film: &Film, k: usize, t: f64) -> Shot {
    let mut out = Shot::default();
    let x = &film.scenes[k];
    let (w, h) = (film.w as f64, film.h as f64);
    let lens = lens(x, t, (w, h));
    out.lens = lens;
    Walk { open: SHUTTER, span: 0.0, asked: false, scene: x, index: k, t, held: t, far: w.max(h) * 1.1, shot: &mut out, view: Rect::new(0.0, 0.0, w, h), cuts: 0, lens, base: Affine::IDENTITY, size: (w, h), space: None }.node(0, through(lens, 1.0, (w, h)), 1.0);
    out.bury();
    out
}

pub fn placed(film: &Film, t: f64, at: Affine, (w, h): (f64, f64)) -> Shot {
    let mut out = Shot::default();
    let size = (film.w as f64, film.h as f64);
    let x = &film.scenes[0];
    let lens = lens(x, t, size);
    out.lens = lens;
    let k = at.as_coeffs()[0];
    Walk { open: SHUTTER, span: 0.0, asked: false, scene: x, index: 0, t, held: t, far: size.0.max(size.1) * 1.1 * k, shot: &mut out, view: Rect::new(0.0, 0.0, w, h), cuts: 0, lens, base: at, size, space: None }.node(0, at * through(lens, 1.0, size), 1.0);
    out.bury();
    out
}

pub fn closing(film: &Film, t: f64, open: f64) -> Shot {
    if film.asks() { shot_at(film, t + open, t) } else { shot(film, t + open) }
}

fn plain_at(film: &Film, t: f64, frame: f64) -> Shot {
    let (own, widest) = (film.shutter.unwrap_or(SHUTTER), film.widest());
    let span = if widest > 0.0 { (t - frame) / widest } else { 0.0 };
    let t = if own == widest { t } else { frame + span * own };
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
            Enter::Grow => {
                let (r, k, _) = s.frame.unwrap_or((full, 0.0, None));
                let r = glide(r, full, p) + rushed(s, t, p);
                b.0 = Affine::translate(r.center().to_vec2()) * Affine::scale((r.width() / w).max(r.height() / h)) * Affine::translate(-mid.to_vec2());
                b.2 = vec![Op::Clip(RoundedRect::from_rect(r, k * (1.0 - p)).to_path(0.1), Affine::IDENTITY)];
            }
            Enter::Into => {
                let (r, k, _) = s.frame.unwrap_or((full, 0.0, None));
                let r = glide(full, r, p);
                top = true;
                a.0 = Affine::translate(r.center().to_vec2()) * Affine::scale((r.width() / w).max(r.height() / h)) * Affine::translate(-mid.to_vec2());
                let raw = ((t - s.start) / s.over).clamp(0.0, 1.0);
                a.2 = vec![Op::Layer((1.0 - ((raw - 0.7) / 0.3).clamp(0.0, 1.0)) as f32), Op::Clip(RoundedRect::from_rect(r, k * p).to_path(0.1), Affine::IDENTITY)];
            }
            Enter::Cells => b.2 = vec![Op::Clip(cells(s, t, (w, h), 0.0), Affine::IDENTITY)],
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
    let lead = s.frame.filter(|_| mixing && s.enter == Enter::Cells).map(|f| (cells(s, t, (w, h), 1.3), f.2.or_else(|| ground(&s.nodes[0].style)).unwrap_or(AlphaColor::WHITE)));
    let scene = |out: &mut Shot, k: usize, set: &mut (Affine, f64, Vec<Op>), main: bool| {
        let x = &film.scenes[k];
        let wraps = set.2.len();
        out.ops.append(&mut set.2);
        let (first, start) = (out.facts.len(), out.ops.len());
        let lens = lens(x, t - x.start, (w, h));
        if main {
            out.lens = lens;
        }
        Walk { open: own, span, asked: film.shutter.is_some(), scene: x, index: k, t: t - x.start, held: frame - x.start, far: w.max(h) * 1.1, shot: out, view: full, cuts: 0, lens, base: set.0, size: (w, h), space: None }.node(0, set.0 * through(lens, 1.0, (w, h)), set.1);
        if !x.steam.is_empty() {
            crate::vapor::draw(film, k, t - x.start, out, first, start);
        }
        if !x.marks.is_empty() {
            crate::marks::draw(film, k, t - x.start, out, first, start);
        }
        (0..wraps).for_each(|_| out.ops.push(Op::Pop));
    };
    if old && !top {
        scene(&mut out, i - 1, &mut a, false);
    }
    if let Some((path, c)) = lead {
        out.ops.push(Op::Draw(Shape2::Path(path), Paint::Solid(c), Affine::IDENTITY, 1.0));
    }
    if new {
        scene(&mut out, i, &mut b, true);
    }
    if let (true, Enter::Grow, Some((r, k, c))) = (mixing, s.enter, s.frame) {
        let skin = c.or_else(|| ground(&s.nodes[0].style)).unwrap_or(AlphaColor::WHITE);
        let left = 1.0 - ((t - s.start) / s.over / 0.42).clamp(0.0, 1.0);
        if left > 0.0 {
            out.ops.push(Op::Draw(Shape2::Path(RoundedRect::from_rect(glide(r, full, p) + rushed(s, t, p), k * (1.0 - p)).to_path(0.1)), Paint::Solid(skin), Affine::IDENTITY, left as f32));
        }
    }
    if old && top {
        scene(&mut out, i - 1, &mut a, false);
    }
    if let Some((c, k)) = veil.filter(|v| v.1 > 0.0) {
        out.ops.push(Op::Draw(Shape2::Path(full.to_path(0.1)), Paint::Solid(c), Affine::IDENTITY, k));
    }
    let at = loose(&mut out.ops, full);
    out.moved(&at);
    out.bury();
    out
}

impl Shot {
    fn shift(&mut self, by: usize) {
        self.facts.iter_mut().for_each(|f| f.ops = (f.ops.0 + by, f.ops.1 + by, f.ops.2 + by));
        self.pieces.iter_mut().for_each(|p| (p.0, p.1) = (p.0 + by, p.1 + by));
        self.over.iter_mut().for_each(|p| *p = (p.0 + by, p.1 + by));
    }

    pub fn plain(&self) -> std::borrow::Cow<'_, [Op]> {
        if self.over.is_empty() {
            return std::borrow::Cow::Borrowed(&self.ops);
        }
        std::borrow::Cow::Owned(self.ops.iter().enumerate().filter(|(i, _)| !self.over.iter().any(|o| (o.0..o.1).contains(i))).map(|o| o.1.clone()).collect())
    }

    fn moved(&mut self, at: &[usize]) {
        let Some(last) = at.last() else { return };
        let to = |i: usize| at.get(i).copied().unwrap_or(*last);
        self.facts.iter_mut().for_each(|f| f.ops = (to(f.ops.0), to(f.ops.1), to(f.ops.2)));
        self.pieces.iter_mut().for_each(|p| (p.0, p.1) = (to(p.0), to(p.1)));
        self.over.iter_mut().for_each(|p| *p = (to(p.0), to(p.1)));
    }

    pub fn unlettered(&self, film: &Film) -> Vec<Op> {
        let word = |f: &Fact, p: &(usize, usize, usize)| p.0 >= f.ops.0 && p.1 <= f.ops.2 && matches!(&film.scenes[f.scene].nodes[f.node].kind, Kind::Drawing(d) if d.pieces.get(p.2).is_some_and(|x| x.word.is_some()));
        let gone: std::collections::HashSet<usize> = self.facts.iter().flat_map(|f| self.pieces.iter().filter(move |p| word(f, p)).flat_map(|p| p.0..p.1)).filter(|i| matches!(self.ops.get(*i), Some(Op::Draw(Shape2::Path(_) | Shape2::Even(_), ..)))).chain(self.over.iter().flat_map(|o| o.0..o.1)).collect();
        self.ops.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|o| o.1.clone()).collect()
    }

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

struct Under {
    list: usize,
    end: usize,
    mixed: bool,
    level: bool,
    map: Arc<Pixmap>,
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

fn clips(ops: &[Op]) -> Vec<(u64, usize)> {
    ops.iter().filter_map(|o| if let Op::Draw(Shape2::Clip(_, tag, i, ..), ..) = o { Some((*tag, *i)) } else { None }).collect()
}

pub struct Canvas {
    cx: RenderContext,
    res: Resources,
    size: (u16, u16),
    map: Pixmap,
    sum: Vec<u16>,
    grain: Vec<i8>,
    side: Option<Box<Canvas>>,
    lead: Vec2,
    base: Option<(usize, Arc<Pixmap>)>,
    under: Vec<Under>,
    fresh: bool,
    pub hold: Vec<u8>,
}

impl Canvas {
    pub fn new(film: &Film) -> Canvas {
        Canvas::sized(film.w, film.h)
    }

    pub fn window(w: u16, h: u16) -> Canvas {
        Canvas::sized(w, h)
    }

    pub fn aim(&mut self, r: Rect) {
        self.lead = -r.origin().to_vec2();
    }

    pub fn wide(&self) -> usize {
        self.size.0 as usize
    }

    fn sized(w: u16, h: u16) -> Canvas {
        let set = RenderSettings { num_threads: 0, ..Default::default() };
        Canvas { cx: RenderContext::new_with(w, h, set), res: Resources::new(), size: (w, h), map: Pixmap::new(w, h), sum: vec![], grain: vec![], side: None, lead: Vec2::ZERO, base: None, under: vec![], fresh: false, hold: vec![] }
    }

    fn sheet(&mut self) {
        if (self.map.width(), self.map.height()) != self.size {
            self.map = Pixmap::new(self.size.0, self.size.1);
        }
    }

    fn rest(&mut self) {
        (self.map, self.sum) = (Pixmap::new(1, 1), vec![]);
    }

    fn flat(&mut self, ops: &[Op], text: bool) -> Flat {
        let (w, h) = self.size;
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
        let room = (crate::reuse::room() / (w as usize * h as usize * 4)).max(1);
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
        let (w, h) = self.size;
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
        self.under.clear();
        self.record(ops, 0, text, None);
        self.sheet();
        self.cx.render(&mut self.map, &mut self.res);
        self.map.data_as_u8_slice()
    }

    fn draw_part(&mut self, ops: &[Op], marks: &[Mark], part: Rect, map: &mut Pixmap) {
        let start = self.base.as_ref().map_or(0, |b| b.0);
        self.record(&ops[start..], 0, true, Some((&marks[start..], part)));
        let mut set = RasterizerSettings { offset: (-(part.x0 as i32), -(part.y0 as i32)), ..Default::default() };
        if let Some((_, base)) = &self.base {
            let (line, x, wide) = (base.width() as usize * 4, part.x0 as usize * 4, part.width() as usize * 4);
            for (o, b) in map.data_as_u8_slice_mut().chunks_exact_mut(wide).zip(base.data_as_u8_slice().chunks_exact(line).skip(part.y0 as usize)) {
                o.copy_from_slice(&b[x..x + wide]);
            }
            set.target_init = TargetInit::SrcOver;
        }
        self.cx.render_with(map, &mut self.res, set);
    }

    fn settle(&mut self, film: &Film, ops: &[Op], next: &Shot) {
        self.base = steady(ops, &next.ops, film.w, film.h).map(|(end, key)| {
            let map = base(key, || {
                self.record(&ops[..end], 0, true, None);
                let mut map = Pixmap::new(film.w, film.h);
                self.cx.render(&mut map, &mut self.res);
                map
            });
            (end, map)
        });
    }

    fn within(&mut self, ops: &[Op], under: &[usize], at: std::ops::Range<usize>) {
        self.cx.reset();
        let open = under.iter().map(|u| self.lay(&ops[*u..u + 1], 0, true, None)).sum::<i32>() + self.lay(&ops[at], 0, true, None);
        (0..open).for_each(|_| self.cx.pop_layer());
        self.cx.flush();
    }

    fn first(&mut self, ops: &[Op]) -> &[u8] {
        let Some((start, base)) = self.base.clone() else { return self.draw(ops, true) };
        self.record(&ops[start..], 0, true, None);
        self.sheet();
        self.map.data_as_u8_slice_mut().copy_from_slice(base.data_as_u8_slice());
        self.cx.render_with(&mut self.map, &mut self.res, RasterizerSettings { target_init: TargetInit::SrcOver, ..Default::default() });
        self.map.data_as_u8_slice()
    }

    fn record(&mut self, ops: &[Op], from: usize, text: bool, only: Option<(&[Mark], Rect)>) {
        self.cx.reset();
        (0..self.lay(ops, from, text, only)).for_each(|_| self.cx.pop_layer());
        self.cx.flush();
    }

    fn lay(&mut self, ops: &[Op], from: usize, text: bool, only: Option<(&[Mark], Rect)>) -> i32 {
        let lead = Affine::translate(self.lead);
        let mut skip = from;
        let mut open = 0i32;
        let mut filters: Vec<bool> = vec![];
        let full = Rect::new(0.0, 0.0, self.size.0 as f64, self.size.1 as f64);
        for (i, op) in ops.iter().enumerate() {
            if i < skip {
                continue;
            }
            if let Some((marks, part)) = only {
                let far = !meets(&marks[i].area, &part);
                match op {
                    Op::Pop => {
                        filters.pop();
                    }
                    Op::Draw(..) if far && !filters.contains(&true) => continue,
                    Op::Draw(..) => {}
                    _ if far => {
                        let mut deep = 0;
                        skip = ops[i..].iter().position(|o| {
                            deep += match o {
                                Op::Pop => -1,
                                Op::Draw(..) | Op::Frost(..) => 0,
                                _ => 1,
                            };
                            deep == 0
                        }).map_or(ops.len(), |n| i + n + 1);
                        continue;
                    }
                    Op::Tilt(_) => {}
                    _ => filters.push(matches!(op, Op::Blur(..) | Op::Glow(..))),
                }
            }
            if let Op::Frost(p, k, t) = op {
                let soft = match self.known(ops, i, true) {
                    Some(p) => p,
                    None => {
                        let back = self.under(ops, i, text);
                        let p = Arc::new(self.softened(back, *k));
                        self.keep(ops, i, true, p.clone());
                        p
                    }
                };
                let full = Rect::new(0.0, 0.0, soft.width() as f64, soft.height() as f64).to_path(0.1);
                self.cx.set_transform(lead * *t);
                self.cx.push_clip_layer(p);
                self.cx.set_transform(Affine::IDENTITY);
                self.cx.set_paint(Image { image: ImageSource::Pixmap(soft), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                self.cx.set_paint_transform(Affine::IDENTITY);
                self.cx.fill_path(&full);
                self.cx.reset_paint_transform();
                self.cx.pop_layer();
                continue;
            }
            match op {
                Op::Pop => open -= 1,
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
                let p = match self.known(ops, i, true) {
                    Some(p) => p,
                    None => {
                        let back = self.under(ops, i, text);
                        let top = self.behind(&ops[i + 1..end], text);
                        let p = Arc::new(mixed(&back, &top, *mode));
                        self.keep(ops, i, true, p.clone());
                        p
                    }
                };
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
                    self.cx.set_transform(lead * *t);
                    self.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::gaussian_blur(*k, EdgeMode::None)));
                }
                Op::Glow(n, c, t) => {
                    self.cx.set_transform(lead * *t);
                    self.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::DropShadow { dx: n[0] as f32, dy: n[1] as f32, std_deviation: n[2] as f32, color: *c, edge_mode: EdgeMode::None }));
                }
                Op::Clip(p, t) => {
                    self.cx.set_transform(lead * *t);
                    self.cx.push_clip_layer(p);
                }
                Op::Blend(b, a, p, t) => {
                    self.cx.set_transform(lead * *t);
                    self.cx.push_layer(Some(p), Some(*b), Some(*a), None, None);
                }
                Op::Tilt(_) | Op::Frost(..) | Op::Mix(_) | Op::Fx(..) => {}
                Op::Pop => self.cx.pop_layer(),
                Op::Draw(_, Paint::Tiles(x), t, a) => self.tiles(x, lead * *t, *a),
                Op::Draw(s, p, t, a) => {
                    self.cx.set_transform(lead * *t);
                    match p {
                        Paint::Tiles(_) => {}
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
                        Shape2::Shadow(r, c, b, calm) => {
                            let tone = if let (Paint::Solid(tone), true) = (p, *calm) { Some(tone.multiply_alpha(*a)) } else { None };
                            let Some((map, at)) = tone.and_then(|tone| shade(r, *c, *b, tone, &(lead * *t), full)) else {
                                self.cx.fill_blurred_rounded_rect(r, *c, *b);
                                self.cx.reset_paint_transform();
                                continue;
                            };
                            let area = Rect::from_origin_size(at, (map.width() as f64, map.height() as f64)).intersect(full);
                            self.cx.set_transform(Affine::IDENTITY);
                            self.cx.set_paint(Image { image: ImageSource::Pixmap(map), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
                            self.cx.set_paint_transform(Affine::translate(at.to_vec2()));
                            self.cx.fill_path(&area.to_path(0.1));
                            self.cx.reset_paint_transform();
                        }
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
                                Shape2::Image(p, _, path, m) => (p.get(), path, m),
                                Shape2::Clip(d, tag, i, path, m) => (crate::clip::frame(d, *tag, *i), path, m),
                                _ => continue,
                            };
                            let c = (lead * *t * *m).as_coeffs();
                            let look = match s {
                                Shape2::Image(_, tag, ..) => (*tag, usize::MAX),
                                Shape2::Clip(_, tag, i, ..) => (*tag ^ (crate::clip::rough() as u64) << 48, *i),
                                _ => (0, 0),
                            };
                            let exact = [c[0] - 1.0, c[1], c[2], c[3] - 1.0, c[4] - c[4].round(), c[5] - c[5].round()].iter().all(|v| v.abs() < 1e-6);
                            let smooth = !(exact && matches!(s, Shape2::Clip(..)));
                            let seen = (lead * *t).transform_rect_bbox(path.bounding_box()).inflate(1.0, 1.0).intersect(only.filter(|_| !filters.contains(&true)).map_or(full, |o| o.1));
                            if let Some((p, at)) = if smooth { scaled(&p, look, &(lead * *t * *m), seen) } else { None } {
                                self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler: ImageSampler { quality: ImageQuality::Low, alpha: *a, ..Default::default() } });
                                self.cx.set_paint_transform((lead * *t).inverse() * Affine::translate(at.to_vec2()));
                                self.cx.fill_path(path);
                                self.cx.reset_paint_transform();
                                continue;
                            }
                            let sampler = ImageSampler { quality: if exact && matches!(s, Shape2::Clip(..)) { ImageQuality::Medium } else { ImageQuality::High }, alpha: *a, ..Default::default() };
                            self.cx.set_paint(Image { image: ImageSource::Pixmap(p), sampler });
                            self.cx.set_paint_transform(*m);
                            self.cx.fill_path(path);
                        }
                        Shape2::Glyphs(g) if text && g.line > 0.0 => {
                            self.cx.set_stroke(Stroke::new(g.line).with_caps(Cap::Round).with_join(Join::Round));
                            self.cx.stroke_path(&crate::film::outlines(g));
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
        open
    }

    fn tiles(&mut self, x: &crate::sheet::Tiles, t: Affine, a: f32) {
        self.cx.set_transform(t);
        for (r, p) in x.each() {
            if let Paint::Shade(g, m) = p {
                self.cx.set_paint(g.multiply_alpha(a));
                self.cx.set_paint_transform(m);
                self.cx.fill_path(&r.to_path(0.1));
            }
        }
        self.cx.reset_paint_transform();
    }

    fn known(&self, ops: &[Op], end: usize, mixed: bool) -> Option<Arc<Pixmap>> {
        let list = ops.as_ptr() as usize;
        self.under.iter().find(|u| u.list == list && u.end == end && u.mixed == mixed).map(|u| u.map.clone())
    }

    fn keep(&mut self, ops: &[Op], end: usize, mixed: bool, map: Arc<Pixmap>) {
        if self.fresh {
            return;
        }
        let list = ops.as_ptr() as usize;
        let level = depth(&ops[..end]) == 0;
        self.under.retain(|u| !(level && u.level && u.list == list && u.end < end));
        self.under.push(Under { list, end, mixed, level, map });
    }

    fn under(&mut self, ops: &[Op], end: usize, text: bool) -> Arc<Pixmap> {
        if let Some(map) = self.known(ops, end, false) {
            return map;
        }
        let (w, h) = self.size;
        let list = ops.as_ptr() as usize;
        let start = self.under.iter().filter(|u| u.list == list && u.level && !u.mixed && u.end < end).max_by_key(|u| u.end).map(|u| (u.end, u.map.clone()));
        let mut side = self.side.take().unwrap_or_else(|| Box::new(Canvas::sized(w, h)));
        side.fresh = self.fresh;
        std::mem::swap(&mut side.under, &mut self.under);
        match start {
            Some((from, map)) => {
                side.sheet();
                side.map.data_as_u8_slice_mut().copy_from_slice(map.data_as_u8_slice());
                side.record(&ops[..end], from, text, None);
                side.cx.render_with(&mut side.map, &mut side.res, RasterizerSettings { target_init: TargetInit::SrcOver, ..Default::default() });
            }
            None => {
                side.record(&ops[..end], 0, text, None);
                side.sheet();
                side.cx.render(&mut side.map, &mut side.res);
            }
        }
        std::mem::swap(&mut side.under, &mut self.under);
        side.map.recompute_may_have_transparency();
        let map = Arc::new(side.map.clone());
        self.side = Some(side);
        self.keep(ops, end, false, map.clone());
        map
    }

    fn softened(&mut self, back: Arc<Pixmap>, k: f32) -> Pixmap {
        let (w, h) = self.size;
        let mut side = self.side.take().unwrap_or_else(|| Box::new(Canvas::sized(w, h)));
        side.cx.reset();
        side.cx.push_filter_layer(Filter::from_primitive(FilterPrimitive::gaussian_blur(k, EdgeMode::None)));
        side.cx.set_paint(Image { image: ImageSource::Pixmap(back), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
        side.cx.set_paint_transform(Affine::IDENTITY);
        side.cx.fill_path(&Rect::new(0.0, 0.0, w as f64, h as f64).to_path(0.1));
        side.cx.reset_paint_transform();
        side.cx.pop_layer();
        side.cx.flush();
        side.sheet();
        side.cx.render(&mut side.map, &mut side.res);
        side.map.recompute_may_have_transparency();
        let out = side.map.clone();
        self.side = Some(side);
        out
    }

    fn behind(&mut self, ops: &[Op], text: bool) -> Pixmap {
        let (w, h) = self.size;
        let mut side = self.side.take().unwrap_or_else(|| Box::new(Canvas::sized(w, h)));
        side.fresh = self.fresh;
        side.draw(ops, text);
        let out = side.map.clone();
        self.side = Some(side);
        out
    }

    fn glide(&mut self, shots: &[Shot], plan: Vec<Glide>, out: &mut Vec<u8>) {
        let (w, h, n) = (self.size.0, self.size.1, shots.len());
        let mut sheets: Vec<Sheet> = plan.iter().filter_map(|g| match g {
            Glide::Live(..) => None,
            Glide::Sheet(ops, under, way) => {
                let room = |k: fn(&Vec2) -> f64| (way.iter().map(|v| k(v).abs()).fold(0.0, f64::max) / 32.0).ceil() * 32.0 + if way.iter().any(|v| k(v) != 0.0) { 32.0 } else { 0.0 };
                let pad = Vec2::new(room(|v| v.x), room(|v| v.y));
                let (wide, high) = (w + pad.x as u16 * 2, h + pad.y as u16 * 2);
                let mut own = Canvas::sized(wide, high);
                own.lead = pad;
                own.within(&shots[0].ops, under, ops.clone());
                own.cx.render(&mut own.map, &mut own.res);
                Some(Sheet::new(own.map, pad))
            }
        }).collect();
        let mut order: Vec<usize> = (0..n).collect();
        if let Some(Glide::Sheet(_, _, way)) = plan.iter().find(|g| matches!(g, Glide::Sheet(_, _, v) if v.iter().any(|v| *v != Vec2::ZERO))) {
            order.sort_by_key(|k| Sheet::part(way.get(*k).copied().unwrap_or_default()).1);
        }
        let mut sum = std::mem::take(&mut self.sum);
        sum.clear();
        sum.resize(w as usize * h as usize * 4, 0);
        self.sheet();
        for k in order {
            let mut next = 0;
            self.map.data_as_u8_slice_mut().fill(0);
            for g in &plan {
                match g {
                    Glide::Live(ops, under) => {
                        self.within(&shots[k].ops, under, ops.clone());
                        self.cx.render_with(&mut self.map, &mut self.res, RasterizerSettings { target_init: TargetInit::SrcOver, ..Default::default() });
                    }
                    Glide::Sheet(_, _, way) => {
                        sheets[next].put(way.get(k).copied().unwrap_or_default(), &mut self.map);
                        next += 1;
                    }
                }
            }
            sum.iter_mut().zip(self.map.data_as_u8_slice()).for_each(|(a, b)| *a += *b as u16);
        }
        out.extend(sum.iter().map(|x| ((*x as usize + n / 2) / n) as u8));
        self.sum = sum;
    }

    pub fn measured(&mut self, film: &Film, t: f64) -> Vec<u8> {
        if film.grain > 0.0 {
            return self.average(film, t, 1, 0.0);
        }
        let mut out = vec![];
        self.average_into(film, t, 1, 0.0, &mut out);
        out
    }

    pub fn average(&mut self, film: &Film, t: f64, n: usize, open: f64) -> Vec<u8> {
        let mut out = vec![];
        self.average_into(film, t, n, open, &mut out);
        if film.grain <= 0.0 {
            crate::even::even(&mut out, film.w as usize);
        }
        out
    }

    pub fn picture<'a>(&'a mut self, film: &Film, t: f64, n: usize, open: f64, out: &'a mut Vec<u8>) -> &'a [u8] {
        let t = film.turned(t);
        if n > 1 || film.grain > 0.0 {
            self.average_into(film, t, n, open, out);
            let [a, b, next] = [t, t + if n > 1 { open } else { 0.0 }, t + 1.0 / film.fps as f64].map(|t| clips(&shot(film, t).ops));
            crate::clip::leave(&a.into_iter().chain(b).filter(|k| !next.contains(k)).collect::<Vec<_>>());
            return out;
        }
        (*out, self.sum) = (vec![], vec![]);
        let gone = self.alone(film, t);
        self.done();
        crate::clip::leave(&gone);
        self.map.data_as_u8_slice()
    }

    fn done(&mut self) {
        self.under.clear();
        self.base = None;
        self.cx.reset();
    }

    fn alone(&mut self, film: &Film, t: f64) -> Vec<(u64, usize)> {
        let mut now = [shot(film, t)];
        let next = shot(film, t + 1.0 / film.fps as f64);
        crate::reuse::calm(&mut now, Some(&next));
        let used = clips(&now[0].ops);
        if !used.is_empty() {
            self.rest();
        }
        self.settle(film, &now[0].ops, &next);
        self.first(&now[0].ops);
        let next = clips(&next.ops);
        used.into_iter().filter(|k| !next.contains(k)).collect()
    }

    pub fn average_into(&mut self, film: &Film, t: f64, n: usize, open: f64, out: &mut Vec<u8>) {
        let t = film.turned(t);
        self.blend(film, t, n, open, out);
        self.done();
        if film.grain > 0.0 {
            crate::even::even(out, film.w as usize);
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
            self.alone(film, t);
            out.extend_from_slice(self.map.data_as_u8_slice());
            return;
        }
        let mut shots: Vec<Shot> = (0..n).map(|k| shot_at(film, t + open * k as f64 / n as f64, t)).collect();
        crate::reuse::calm(&mut shots, None);
        if !clips(&shots[0].ops).is_empty() {
            self.rest();
        }
        if let Some((marks, parts)) = changed(&shots, film.w, film.h) {
            settled(&mut shots);
            self.settle(film, &shots[0].ops, &shot(film, t + 1.0 / film.fps as f64));
            let common = shots.iter().map(|s| level(&shots[0].ops, &s.ops)).min().unwrap_or(0);
            self.base = self.base.take().filter(|b| b.0 <= common);
            out.extend_from_slice(self.first(&shots[0].ops));
            let line = film.w as usize * 4;
            let mut sum = std::mem::take(&mut self.sum);
            for part in parts {
                let mut map = Pixmap::new(part.width() as u16, part.height() as u16);
                let (x, y, wide) = (part.x0 as usize * 4, part.y0 as usize, part.width() as usize * 4);
                sum.clear();
                sum.reserve(part.area() as usize * 4);
                out.chunks_exact(line).skip(y).take(part.height() as usize).for_each(|row| sum.extend(row[x..x + wide].iter().map(|v| *v as u16)));
                for (s, m) in shots.iter().zip(&marks).skip(1) {
                    self.draw_part(&s.ops, m, part, &mut map);
                    sum.iter_mut().zip(map.data_as_u8_slice()).for_each(|(a, b)| *a += *b as u16);
                }
                for (row, s) in out.chunks_exact_mut(line).skip(y).zip(sum.chunks_exact(wide)) {
                    row[x..x + wide].iter_mut().zip(s).for_each(|(o, s)| *o = ((*s as usize + n / 2) / n) as u8);
                }
            }
            self.sum = sum;
            return;
        }
        if let Some(plan) = Glide::plan(&shots, film.w, film.h) {
            self.glide(&shots, plan, out);
            return;
        }
        settled(&mut shots);
        let mut sum = std::mem::take(&mut self.sum);
        sum.clear();
        sum.resize(film.w as usize * film.h as usize * 4, 0);
        for s in &shots {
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
    let stage = |s: &Shot| s.ops.iter().filter_map(|o| if let Op::Draw(Shape2::Clip(_, tag, i, ..), ..) = o { Some((*tag, *i)) } else { None }).collect::<Vec<_>>();
    let least = if stage(b).iter().any(|c| crate::clip::moment(c.1).fract() > 0.0) { crate::clip::FINE / 2 } else { 1 };
    if far < 0.6 { least } else { ((far / 1.5).ceil().clamp(4.0, 32.0) as usize).max(least) }
}

#[cfg(test)]
mod quick {
    use super::*;

    fn circle(more: &str, back: &str) -> Film {
        let text = format!(r##"<film width="320" height="400" fps="20" {more} {back}><style>film {{ background: #102040; color: #fff }}</style><scene id="open" duration="1.5s" style="padding: 20px">{}<h1 id="first" style="position: absolute; left: 20px; top: 150px; font-size: 40px">Begin</h1><div style="position: absolute; left: 20px; top: 20px; width: 60px; height: 60px; background: #f60; animation: from-left 1s both"></div></scene><scene id="close" duration="2.5s" enter="fade 0.3s" style="padding: 20px; background: #f4efe6; color: #111"><h1 id="end" style="position: absolute; left: 20px; top: 150px; font-size: 40px">Finish</h1></scene></film>"##, if more.contains("grain") { "" } else { r##"<world style="position: absolute; inset: 0px"><mesh id="box" shape="box" color="#d33" turn="0 {t*60} 0"/></world>"## });
        let dir = std::env::temp_dir().join(format!("pf-circle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (film, wrong) = crate::film::read(&text, &dir.join("f.html")).unwrap();
        assert!(wrong.iter().all(|p| !p.error), "{:?}", wrong.iter().map(|p| &p.text).collect::<Vec<_>>());
        film
    }

    fn drawn(film: &Film, f: usize) -> Vec<u8> {
        let (t, open) = (film.turned(f as f64 / 20.0), 0.5 / 20.0);
        let n = samples(&shot(film, t), &shot(film, t + open));
        Canvas::new(film).average(film, t, n, open)
    }

    fn strengths(ops: &[Op]) -> Vec<(&Op, f32)> {
        let mut open = vec![1.0];
        let mut out = vec![];
        for o in ops {
            let now = *open.last().unwrap();
            match o {
                Op::Draw(_, _, _, a) => out.push((o, now * a)),
                Op::Frost(..) => {}
                Op::Pop => drop(open.pop()),
                Op::Layer(a) => open.push(now * a),
                _ => open.push(now),
            }
        }
        assert_eq!(open.len(), 1, "a layer stays open");
        out
    }

    fn tinted(ops: &[Op], c: [u8; 3]) -> f32 {
        let want = AlphaColor::<Srgb>::from_rgba8(c[0], c[1], c[2], 255).to_rgba8();
        strengths(ops).iter().filter(|(o, _)| matches!(o, Op::Draw(_, Paint::Solid(x), ..) if x.to_rgba8() == want)).fold(0.0, |m, x| m.max(x.1))
    }

    fn turn(open: &str, close: &str) -> Film {
        let dir = std::env::temp_dir().join(format!("pf-turn-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        if !dir.join("p.png").exists() {
            image::RgbImage::from_fn(320, 200, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, 90])).save(dir.join("p.png")).unwrap();
        }
        let text = format!(r##"<film width="320" height="200" fps="20" loop="0.4s"><scene duration="1.5s" style="background: #102040; color: #00ff80; padding: 0px">{open}</scene><scene duration="1.5s" style="background: #f4efe6; color: #aa0011; padding: 0px">{close}</scene></film>"##);
        let (film, wrong) = crate::film::read(&text, &dir.join("f.html")).unwrap();
        assert!(wrong.iter().all(|p| !p.error), "{:?}", wrong.iter().map(|p| &p.text).collect::<Vec<_>>());
        film
    }

    fn at(film: &Film, q: f64) -> Shot {
        shot_at(film, film.end() + (film.last() - film.end()) * q, film.end() + (film.last() - film.end()) * q)
    }

    const WORDS: &str = r##"<h1 style="position: absolute; left: 120px; top: 60px; font-size: 40px">Word</h1>"##;

    #[test]
    fn nothing_of_the_opening_is_seen_before_the_close_is_gone() {
        let open = format!(r##"{WORDS}<div style="position: absolute; left: 20px; top: 20px; width: 60px; height: 60px; background: #ff6600"></div>"##);
        let close = r##"<div style="position: absolute; left: 100px; top: 40px; width: 180px; height: 120px; overflow: hidden; opacity: 0.9; border-radius: 12px; background: #1144ff"><h1 style="font-size: 40px">End</h1></div>"##;
        let film = turn(&open, close);
        let ways: Vec<[f32; 5]> = (1..40).map(|j| at(&film, j as f64 / 40.0)).map(|s| [[17, 68, 255], [170, 0, 17], [255, 102, 0], [0, 255, 128], [16, 32, 64]].map(|c| tinted(&s.ops, c))).collect();
        assert!(ways.iter().all(|w| w[0].max(w[1]) < 1e-6 || w[2].max(w[3]) < 1e-6), "{ways:?}");
        assert!(ways.windows(2).all(|w| w[1][0] <= w[0][0] && w[1][1] <= w[0][1] && w[1][2] >= w[0][2] && w[1][3] >= w[0][3] && w[1][4] > w[0][4]), "{ways:?}");
        assert!(ways[0][0] > 0.8 && ways[0][1] > 0.8 && ways[38][2] > 0.9 && ways[38][3] > 0.9, "{ways:?}");
        let middle = at(&film, 0.5);
        let map = Canvas::new(&film).draw(&middle.ops, true).to_vec();
        assert!(map.chunks(4).all(|p| p == &map[..4]), "something stands in the middle of the return");
        for (s, own) in [(at(&film, 0.2), 1), (at(&film, 0.8), 0)] {
            assert!(s.facts.iter().all(|f| f.scene == own && f.ops.0 <= f.ops.1 && f.ops.1 <= f.ops.2 && f.ops.2 <= s.ops.len()));
            let words = s.facts.iter().find(|f| matches!(film.scenes[f.scene].nodes[f.node].kind, Kind::Text(_))).unwrap();
            assert!(s.ops[words.ops.0..words.ops.2].iter().any(|o| matches!(o, Op::Draw(Shape2::Glyphs(_), ..))));
        }
    }

    #[test]
    fn a_picture_or_world_that_fills_the_frame_goes_back_like_the_ground() {
        let photo = |high: f64| format!(r##"<img src="p.png" style="position: absolute; left: 0px; top: 0px; width: 320px; height: {high}px; object-fit: cover">{WORDS}"##);
        let world = |high: f64| format!(r##"<world background="#224422" style="position: absolute; left: 0px; top: 0px; width: 320px; height: {high}px"><mesh shape="box" color="#dd3333"/></world>{WORDS}"##);
        let picture = |s: &Shot| strengths(&s.ops).iter().filter(|(o, _)| matches!(o, Op::Draw(Shape2::Image(..) | Shape2::Clip(..), ..))).fold(0f32, |m, x| m.max(x.1));
        for (say, thing, fills) in [("photo", photo(200.0), true), ("photo just over the line", photo(192.0), true), ("photo just under the line", photo(186.0), false), ("world", world(200.0), true), ("world just under the line", world(186.0), false)] {
            let film = turn("", &thing);
            let way: Vec<f32> = [0.1, 0.25, 0.5, 0.75].map(|q| picture(&at(&film, q))).to_vec();
            assert!(if fills { way.iter().all(|a| *a == 1.0) } else { way[0] > way[1] && way[1] > 0.01 && way[2].max(way[3]) < 1e-6 }, "{say} at the close: {way:?}");
            assert!(tinted(&at(&film, 0.5).ops, [170, 0, 17]) < 1e-6, "{say}: the words still stand in the middle");
            let film = turn(&thing, "");
            let way: Vec<f32> = [0.25, 0.5, 0.75, 0.9].map(|q| picture(&at(&film, q))).to_vec();
            assert!(if fills { way[0] > 0.1 && (way[1] - 0.5).abs() < 1e-6 } else { way[0].max(way[1]) < 1e-6 && way[2] > 0.01 } && way[3] > way[2], "{say} at the opening: {way:?}");
            assert!(tinted(&at(&film, 0.5).ops, [0, 255, 128]) < 1e-6, "{say}: the words come too early");
        }
    }

    #[test]
    fn what_stands_in_both_pictures_does_not_blink_in_the_return() {
        let logo = r##"<div style="position: absolute; left: 20px; top: 20px; width: 60px; height: 60px; background: #ffcc00"></div>"##;
        let film = turn(&format!("{logo}{WORDS}"), logo);
        let mut canvas = Canvas::new(&film);
        for j in 0..=40 {
            let map = canvas.draw(&at(&film, j as f64 / 40.0).ops, true);
            let spot = &map[(50 * 320 + 50) * 4..][..3];
            assert!(spot.iter().zip([255u8, 204, 0]).all(|(a, b)| a.abs_diff(b) <= 1), "{j}: {spot:?}");
        }
    }

    #[test]
    fn a_film_in_a_circle_ends_on_its_first_picture() {
        for more in ["grain=\"8\"", "feel=\"calm\""] {
            let (film, plain) = (circle(more, "loop"), circle(more, ""));
            assert_eq!((film.dur, film.back, plain.back), (plain.dur, 0.4, 0.0));
            let total = (film.dur * 20.0).round() as usize;
            assert!(drawn(&film, 0) == drawn(&film, total - 1), "{more}: the last picture is not the first");
            assert!(drawn(&plain, 0) != drawn(&plain, total - 1), "{more}");
            for f in 0..(film.end() * 20.0).round() as usize {
                let t = f as f64 / 20.0;
                assert_eq!(fingerprint(&shot(&film, t).ops), fingerprint(&shot(&plain, t).ops), "{more} {t}");
            }
            let first = drawn(&film, 0);
            let far = |f: usize| drawn(&film, f).iter().zip(&first).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
            let way: Vec<u64> = (total - 8..total).map(far).collect();
            assert!(way.windows(2).all(|w| w[1] <= w[0] + first.len() as u64 / 100) && way[0] > way[4] && way[4] > 0, "{more} {way:?}");
        }
    }

    #[test]
    fn a_film_in_a_circle_meets_its_first_picture_with_blur_on() {
        let card = r##"<div WORD style="position: absolute; left: 20px; top: 60px; width: 60px; height: 60px; background: #ff6600; animation: go 1s linear both"></div>"##;
        let world = r##"<world WORD camera="0 0 8" look="0 0 0" background="#000000" style="position: absolute; left: 20px; top: 60px; width: 120px; height: 80px"><mesh shape="box" size="1.5 6 0.1" pos="{-1 + t*12} 0 0" color="#ffffff" glow/></world>"##;
        let film = |whole: &str, one: &str, thing: &str, back: &str| {
            let text = format!(r##"<film width="320" height="200" fps="20" {whole} {back}><style>film {{ background: #102040 }} @keyframes go {{ from {{ transform: translateX(0px) }} to {{ transform: translateX(600px) }} }}</style><scene duration="1.5s" style="padding: 0px">{}</scene><scene duration="1.5s" style="background: #f4efe6; padding: 0px"><div style="position: absolute; left: 200px; top: 60px; width: 60px; height: 60px; background: #111111"></div></scene></film>"##, thing.replace("WORD", one));
            let (film, wrong) = crate::film::read(&text, std::path::Path::new("f.html")).unwrap();
            assert!(wrong.iter().all(|p| !p.error), "{:?}", wrong.iter().map(|p| &p.text).collect::<Vec<_>>());
            film
        };
        let picture = |film: &Film, f: usize| {
            let (t, open) = (film.turned(f as f64 / 20.0), film.widest() / 20.0);
            let n = samples(&shot(film, t), &closing(film, t, open));
            (n, Canvas::new(film).average(film, t, n, open))
        };
        let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
        let (off, on) = ("shutter=\"0\"", "shutter=\"1\"");
        for (whole, one, thing, say) in [(on, "", card, "film"), ("", on, card, "element"), (off, on, card, "element in a sharp film"), ("", on, world, "world")] {
            let (round, plain) = (film(whole, one, thing, "loop"), film(whole, one, thing, ""));
            let total = (round.dur * 20.0).round() as usize;
            let (n, first) = picture(&round, 0);
            assert!(n > 1 && first != picture(&film(off, off, thing, "loop"), 0).1, "{say}: the first picture has no blur, {n} samples");
            assert!(picture(&round, total - 1) == (n, first.clone()), "{say}: the last picture is not the first");
            assert!(picture(&plain, 0).1 == first && picture(&plain, total - 1).1 != first, "{say}: loop changed the first picture, or nothing had to go back");
            let way: Vec<u64> = (total - 8..total).map(|f| far(&picture(&round, f).1, &first)).collect();
            assert!(way.windows(2).all(|w| w[1] <= w[0] + first.len() as u64 / 100) && way[0] > way[4] && way[4] > 0, "{say} {way:?}");
            assert!(way[6] > 0 && way.windows(2).all(|w| w[0].saturating_sub(w[1]) <= way[0] * 2 / 5), "{say}: one of the last pictures jumps: {way:?}");
        }
    }

    #[test]
    fn the_words_of_the_close_leave_before_those_of_the_opening_come() {
        let film = circle("grain=\"1\"", "loop=\"0.6s\"");
        let strong = |ops: &[Op]| strengths(ops).into_iter().filter_map(|(o, a)| if let Op::Draw(Shape2::Glyphs(g), ..) = o { Some((g.glyphs.len(), a)) } else { None }).fold((0f32, 0f32), |s, (n, a)| if n == 6 { (s.0.max(a), s.1) } else { (s.0, s.1.max(a)) });
        let seen: Vec<(f32, f32)> = {
            let total = (film.dur * 20.0).round() as usize;
            (total - 12..total).map(|f| strong(&shot(&film, f as f64 / 20.0).ops)).collect()
        };
        assert!(seen.iter().all(|s| s.0 < 0.001 || s.1 < 0.001), "{seen:?}");
        assert!(seen[0].0 > 0.8 && seen[11] == (0.0, 1.0), "{seen:?}");
    }

    #[test]
    fn every_thing_knows_its_own_steps_after_a_clip_as_large_as_the_frame() {
        let film = |high: u32| {
            let clip = |k: u32| format!(r##"<svg viewBox="0 0 100 100" style="position: absolute; left: 0px; top: 0px; width: 400px; height: 400px"><defs><clipPath id="c{k}"><path d="M0 0 H100 V{high} H0 Z"/></clipPath></defs><g clip-path="url(#c{k})"><g clip-path="url(#c{k})"><circle cx="50" cy="75" r="12" fill="#ee5230"/><circle cx="20" cy="75" r="6" fill="#ee5230"/></g></g></svg>"##);
            let text = format!(r##"<film width="400" height="400"><scene duration="2s" style="padding: 0px">{}{}<h1 style="position: absolute; left: 20px; top: 20px; font-size: 40px">Read this</h1><svg viewBox="0 0 10 10" style="position: absolute; left: 40px; top: 90px; width: 90px; height: 90px"><circle cx="5" cy="5" r="4" fill="#5b4bff"/><circle cx="5" cy="5" r="2" fill="#ffffff"/></svg></scene></film>"##, clip(1), clip(2));
            let (film, wrong) = crate::film::read(&text, std::path::Path::new("f.html")).unwrap();
            assert!(wrong.iter().all(|p| !p.error), "{:?}", wrong.iter().map(|p| &p.text).collect::<Vec<_>>());
            film
        };
        let own = |s: &Shot| {
            let drawn = |a: usize, b: usize| s.ops[a..b].iter().filter(|o| matches!(o, Op::Draw(..))).map(|o| fingerprint(std::slice::from_ref(o))).collect::<Vec<_>>();
            let facts: Vec<_> = s.facts.iter().map(|f| (f.node, drawn(f.ops.0, f.ops.1), drawn(f.ops.1, f.ops.2))).collect();
            (facts, s.pieces.iter().map(|p| (drawn(p.0, p.1), p.2)).collect::<Vec<_>>())
        };
        let (wide, short) = (shot(&film(100), 1.0), shot(&film(99), 1.0));
        assert!(wide.ops.len() < short.ops.len(), "no clip was left out, so this proves nothing: {} and {}", wide.ops.len(), short.ops.len());
        assert!(own(&wide) == own(&short) && own(&wide).1.iter().any(|p| !p.0.is_empty()));
    }

    #[test]
    fn blend_and_frost_layers_continue_from_the_picture_made_so_far() {
        let block = |x: f64, y: f64, c: [u8; 4], a: f32| Op::Draw(Shape2::Path(Rect::new(x, y, x + 90.3, y + 70.7).to_path(0.1)), Paint::Solid(AlphaColor::from_rgba8(c[0], c[1], c[2], c[3])), Affine::IDENTITY, a);
        for nested in [false, true] {
            for frost in [false, true] {
                let mut ops = vec![block(0.0, 0.0, [240, 200, 90, 255], 1.0)];
                if nested {
                    ops.push(Op::Layer(0.7));
                }
                for k in 0..4 {
                    let at = 12.4 * k as f64;
                    ops.push(block(at, 30.0 - at / 2.0, [20 + 50 * k as u8, 90, 200, 255], 0.6));
                    if frost {
                        ops.push(Op::Frost(Rect::new(at, at, at + 60.5, at + 40.0).to_path(0.1), 3.0, Affine::IDENTITY));
                    } else {
                        let modes = [vello_cpu::peniko::Mix::Multiply, vello_cpu::peniko::Mix::Screen];
                        ops.extend([Op::Mix(modes[k % 2]), block(at + 8.0, at, [200, 30, 60 * k as u8, 255], 0.8), Op::Pop]);
                    }
                }
                if nested {
                    ops.push(Op::Pop);
                }
                let mut slow = Canvas::sized(120, 100);
                slow.fresh = true;
                assert_eq!(Canvas::sized(120, 100).draw(&ops, true), slow.draw(&ops, true), "nested {nested} frost {frost}");
            }
        }
    }

    fn plain(c: &mut Canvas, film: &Film, t: f64, n: usize, open: f64) -> Vec<u8> {
        let mut sum = vec![0u32; film.w as usize * film.h as usize * 4];
        for k in 0..n {
            let s = shot_at(film, t + open * k as f64 / n as f64, t);
            sum.iter_mut().zip(c.draw(&s.ops, true)).for_each(|(a, b)| *a += *b as u32);
        }
        sum.iter().map(|v| ((*v as usize + n / 2) / n) as u8).collect()
    }

    #[test]
    fn a_pattern_of_many_tiles_is_one_drawing_step() {
        let ops = |css: &str| {
            let text = format!(r##"<film width="1080" height="1920" fps="30"><scene duration="1s" style="padding: 0px; {css}"></scene></film>"##);
            shot(&crate::film::read(&text, std::path::Path::new("test.html")).unwrap().0, 0.5).ops
        };
        let plain = ops("background: #f4f1ea");
        let dots = ops("background: radial-gradient(#cc3333 3px, transparent 4px), #f4f1ea; background-size: 24px 24px");
        let tiles: Vec<usize> = dots.iter().filter_map(|o| if let Op::Draw(_, Paint::Tiles(x), ..) = o { Some(x.each().count()) } else { None }).collect();
        assert_eq!((tiles, dots.len()), (vec![3600], plain.len() + 1));
    }

    #[test]
    fn short_ways_draw_the_same_picture_as_a_full_redraw() {
        let scene = |id: &str, enter: &str, back: &str| {
            format!(
                r#"<scene id="{id}" duration="0.8s" {enter} style="background: {back}"><div style="position: absolute; left: 0px; top: 0px; width: 640px; height: 360px; background: linear-gradient(135deg, #ef8354, transparent 70%)"></div><div style="position: absolute; left: 60px; top: 60px; width: 380px; height: 200px; border-radius: 20px; background: #fff; box-shadow: 0px 20px 40px rgba(0,0,0,0.45)"></div><h1 style="position: absolute; left: 90px; top: 90px; font-size: 40px; color: #222">Words {id}</h1><div style="position: absolute; left: 100px; top: 290px; width: 40px; height: 40px; background: #0a7; animation: stretch 0.8s both"></div></scene>"#
            )
        };
        let ways = ["", r#"enter="push 0.4s""#, r#"enter="slide 0.4s""#, r#"enter="wipe 0.4s""#, r#"enter="fade 0.4s""#, r#"enter="lift 0.4s""#];
        let body: String = ways.iter().enumerate().map(|(i, w)| scene(&format!("s{i}"), w, ["#12263a", "#f4efe6"][i % 2])).collect();
        let (film, bad) = crate::film::read(&format!(r#"<film width="640" height="360" fps="30">{body}</film>"#), std::path::Path::new("test.html")).unwrap();
        assert!(bad.is_empty(), "{:?}", bad.iter().map(|b| format!("{b:?}")).collect::<Vec<_>>());
        let open = 0.5 / 30.0;
        let (mut quick, mut slow) = (Canvas::new(&film), Canvas::new(&film));
        let mut out = vec![];
        for f in 0..(film.dur * 30.0) as usize {
            let t = f as f64 / 30.0;
            let n = samples(&shot(&film, t), &shot(&film, t + open));
            quick.blend(&film, t, n, open, &mut out);
            let full = plain(&mut slow, &film, t, n, open);
            let worst = out.iter().zip(&full).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            let sum: u64 = out.iter().zip(&full).map(|(a, b)| a.abs_diff(*b) as u64).sum();
            let mean = sum as f64 / full.len() as f64;
            assert!(worst <= 12 && mean < 0.3, "frame {f} with {n} draws: worst {worst}, mean {mean}");
        }
    }
}

#[cfg(test)]
mod again {
    use super::*;
    use rayon::prelude::*;

    fn film(dir: &std::path::Path) -> Film {
        let photo = image::RgbImage::from_fn(700, 500, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x * y / 40) % 256) as u8]));
        photo.save(dir.join("p.png")).unwrap();
        let card = |id: &str, at: &str, more: &str| format!(r#"<div id="{id}" style="position: absolute; {at}; width: 150px; height: 90px; background: #ffffff; border-radius: 14px; box-shadow: 0px 12px 30px rgba(10, 20, 40, 0.45); {more}">Card</div>"#);
        let scene = |k: usize, enter: &str| format!(
            r#"<scene id="s{k}" duration="0.6s" {enter} style="padding: 0px; background: {}"><img src="p.png" style="position: absolute; left: 20px; top: 20px; width: 440px; height: 220px; box-shadow: 0px 10px 36px rgba(0, 0, 0, 0.4); animation: near 0.6s linear both"/>{}{}{}{}<div style="position: absolute; left: 60px; top: 60px; width: 200px; height: 80px; background: rgba(255, 255, 255, 0.3); backdrop-filter: blur(6px)"></div></scene>"#,
            ["#dfe8f1", "#22303c"][k % 2],
            card("still", "left: 30px; top: 270px", ""),
            card("slow", "left: 250px; top: 270px", "animation: near 0.6s linear both"),
            card("fast", "left: 20px; top: 390px", "animation: go 0.6s linear both"),
            card("tilt", "left: 200px; top: 500px", "animation: turn 0.6s linear both"),
        );
        let body: String = ["", r#"enter="push 0.4s""#, r#"enter="slide 0.4s""#, r#"enter="fade 0.4s""#].iter().enumerate().map(|(k, w)| scene(k, w)).collect();
        let text = format!(r#"<film width="480" height="640" fps="30"><style>@keyframes near {{ from {{ transform: scale(1) }} to {{ transform: scale(1.06) }} }} @keyframes go {{ from {{ transform: translate(0px, 0px) }} to {{ transform: translate(290px, 33px) }} }} @keyframes turn {{ from {{ transform: perspective(700px) rotateY(-30deg) }} to {{ transform: perspective(700px) rotateY(30deg) }} }}</style>{body}</film>"#);
        crate::film::read(&text, &dir.join("f.html")).unwrap().0
    }

    fn frame(c: &mut Canvas, film: &Film, f: usize) -> Vec<u8> {
        let (t, open) = (f as f64 / 30.0, 0.5 / 30.0);
        let n = samples(&shot(film, t), &shot(film, t + open));
        c.average(film, t, n, open)
    }

    #[test]
    fn an_outer_shadow_stays_out_of_its_box() {
        let look = |css: &str| {
            let text = format!(r#"<film width="400" height="400" fps="30"><style>film {{ background: #ffffff }} #b {{ position: absolute; left: 100px; top: 100px; width: 200px; height: 200px; {css} }}</style><scene id="s" duration="1s" style="padding: 0px"><div id="b"></div></scene></film>"#);
            let film = crate::film::read(&text, &std::env::temp_dir().join("pf-shadow.html")).unwrap().0;
            let p = frame(&mut Canvas::new(&film), &film, 3);
            move |x: usize, y: usize| [0, 1, 2].map(|c| p[(y * 400 + x) * 4 + c])
        };
        let (white, red, green) = ([255, 255, 255], [255, 0, 0], [0, 255, 0]);
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) < 3);
        let p = look("border-radius: 40px; box-shadow: 0px 0px 0px 20px #ff0000");
        assert_eq!([p(200, 200), p(90, 200), p(104, 104), p(116, 116), p(60, 200)], [white, red, red, white, white]);
        let p = look("border-radius: 50% / 30%; box-shadow: 0px 0px 30px 10px #000000");
        assert!(p(200, 200) == white && p(103, 200)[0] > 250 && p(95, 200)[0] < 160, "{:?} {:?} {:?}", p(200, 200), p(103, 200), p(95, 200));
        let p = look("background: rgba(0, 0, 255, 0.5); box-shadow: 0px 10px 40px 10px #000000");
        assert!(near(p(200, 200), [127, 127, 255]) && p(200, 310)[0] < 120, "{:?} {:?}", p(200, 200), p(200, 310));
        let p = look("box-shadow: 0px 0px 0px 10px #00ff00, 0px 0px 0px 20px #ff0000");
        assert_eq!([p(200, 200), p(95, 200), p(85, 200)], [white, green, red]);
        let p = look("border-radius: 30px; box-shadow: 0px 0px 0px 40px #ff0000");
        assert_eq!([p(76, 76), p(84, 84), p(65, 200)], [white, red, red]);
        let p = look("border-radius: 80px 0px 80px 0px; box-shadow: 0px 0px 0px 20px #ff0000");
        assert_eq!([p(86, 86), p(281, 81), p(315, 315)], [white, red, white]);
        let p = look("transform: rotate(45deg) scale(0.5); box-shadow: 0px 0px 0px 20px #ff0000");
        assert_eq!([p(200, 200), p(200, 135), p(200, 123), p(104, 104)], [white, white, red, white]);
        let p = look("backdrop-filter: blur(20px); box-shadow: 0px 0px 40px 20px #000000");
        assert!(near(p(200, 200), white) && near(p(104, 200), white), "{:?} {:?}", p(200, 200), p(104, 200));
        let p = look("box-shadow: inset 0px 0px 0px 20px #ff0000");
        assert_eq!([p(200, 200), p(110, 200), p(90, 200)], [white, red, white]);
        let p = look("background: #00ff00; box-shadow: 0px 0px 0px 20px #ff0000");
        assert_eq!([p(200, 200), p(90, 200)], [green, red]);
    }

    #[test]
    fn layers_that_differ_by_a_hair_or_are_rough_never_share_a_picture() {
        let shade = |x: f64| Op::Draw(Shape2::Shadow(Rect::new(x, 10.0, 90.0, 90.0), 4.0, 12.0, true), Paint::Solid(AlphaColor::BLACK), Affine::IDENTITY, 1.0);
        let key = |x: f64, h: u16| crate::reuse::steady(&[shade(x)], &[shade(x)], 100, h).unwrap().1;
        assert_eq!(key(10.0, 100), key(10.0, 100));
        assert!(key(10.0, 100) != key(10.0002, 100) && key(10.0, 100) != key(10.0, 101));
        assert!(crate::reuse::steady(&[shade(10.0)], &[shade(10.0002)], 100, 100).is_none());
        let fine = same_picture(&[shade(10.0)], true, (100, 100));
        let _look = crate::clip::LOOK.write().unwrap_or_else(|e| e.into_inner());
        let _small = crate::clip::Small::on();
        assert!(fine != same_picture(&[shade(10.0)], true, (100, 100)));
    }

    #[test]
    fn a_frame_is_the_same_whatever_was_drawn_before_it() {
        let _look = crate::clip::LOOK.read().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("pf-again-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let film = film(&dir);
        let all: Vec<usize> = (0..(film.dur * 30.0).round() as usize).step_by(3).collect();
        let clean: Vec<Vec<u8>> = all.iter().map(|f| {
            forget();
            frame(&mut Canvas::new(&film), &film, *f)
        }).collect();
        let mut one = Canvas::new(&film);
        let forward: Vec<Vec<u8>> = all.iter().map(|f| frame(&mut one, &film, *f)).collect();
        let mut back: Vec<Vec<u8>> = all.iter().rev().map(|f| frame(&mut one, &film, *f)).collect();
        back.reverse();
        let many: Vec<Vec<u8>> = all.par_iter().with_max_len(1).map_init(|| Canvas::new(&film), |c, f| frame(c, &film, *f)).collect();
        let odd = |v: &[Vec<u8>]| -> Vec<String> {
            (0..all.len()).filter(|f| v[*f] != clean[*f]).map(|f| format!("{} by {}", all[f], v[f].iter().zip(&clean[f]).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0))).collect()
        };
        assert_eq!([odd(&forward), odd(&back), odd(&many)], [const { Vec::<String>::new() }; 3]);
        let _ = std::fs::remove_dir_all(dir);
    }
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
        assert!((0..200).any(|_| Arc::ptr_eq(&canvas.flat(&block(5.0), true).map, &Canvas::sized(64, 64).flat(&block(5.0), true).map)));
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
