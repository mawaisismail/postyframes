use crate::{
    formula::Now,
    film::{COUNT_RATE, Enter, Film, Frame, Frames, Glyphs, Kind, Move, Node, Scene},
    style::{Cut, Fill, Len, Style, Tf},
    vector::{Ink, fit, trim},
};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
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
    Tilt([f64; 9]),
    Pop,
    Draw(Shape2, Paint, Affine, f32),
}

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
    pub buried: Option<usize>,
}

#[derive(Default)]
pub struct Shot {
    pub ops: Vec<Op>,
    pub facts: Vec<Fact>,
    covers: Vec<(usize, BezPath)>,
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
    fn feed(&self, h: &mut DefaultHasher) {
        let mut f = |v: &[f64]| v.iter().for_each(|x| ((x * 1024.0).round() as i64).hash(h));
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
                    Shape2::Shadow(r, a, b) => f(&[5.0, r.x0, r.y0, r.x1, r.y1, *a as f64, *b as f64]),
                    Shape2::Line(p, w, _) => {
                        way(p, &mut f);
                        f(&[6.0, *w]);
                    }
                    Shape2::Pen(p, s) => {
                        way(p, &mut f);
                        f(&[13.0, s.width, s.dash_offset]);
                        f(&s.dash_pattern);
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
    ops.iter().for_each(|o| o.feed(&mut h));
    h.finish()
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
        let m = up * now.at;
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
        self.shot.facts.push(Fact { scene: self.index, node: i, rect: held.map_or(m.transform_rect_bbox(n.rect), |h| h.intersect(m.transform_rect_bbox(n.rect))), ink: vec![], tight: vec![], opacity: o * seen, look: 0, order, color: now.color, flat: None, shown: Rect::ZERO, drawn: vec![], buried: None, solid: solid && !s.clip_text || matches!(n.kind, Kind::Image(..) | Kind::Clip(_)), scale });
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
                let place = m * fit(d.view, n.rect);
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
                    for &g in &x.groups {
                        place = place * spots[g].0 * poses[g].at;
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
                    if own > 0.3 && part > 0.1 && path.elements().len() > 1 {
                        let grow = if x.stroke == Ink::None { 0.0 } else { width / 2.0 };
                        let r = place.transform_rect_bbox(path.bounding_box().inflate(grow, grow)).intersect(self.view);
                        if r.width() > 1.0 && r.height() > 1.0 {
                            self.shot.facts[order].drawn.push(r);
                        }
                    }
                    if whole && own > 0.98 && part > 0.99 && over.0 > 0.98 && matches!(x.fill, Ink::Own(c) if c.components[3] > 0.98) {
                        let solid = place * path.clone().into_owned();
                        if solid.bounding_box().intersect(self.view).area() > self.far * self.far * 0.005 {
                            self.shot.covers.push((order, solid));
                        }
                    }
                    if let Some(c) = ink(x.fill).filter(|_| part > 0.002) {
                        let shown = if ink(x.stroke).is_some() { ((part - 0.7) / 0.3).clamp(0.0, 1.0) } else { part };
                        self.shot.ops.push(Op::Draw(Shape2::Path(path.clone().into_owned()), c, place, own * over.0 as f32 * shown as f32));
                    }
                    if let Some((l, wave)) = x.level.and_then(|l| l.surface(path.bounding_box(), self.t).map(|w| (l, w))) {
                        self.shot.ops.push(Op::Clip(path.clone().into_owned(), place));
                        self.shot.ops.push(Op::Draw(Shape2::Path(wave), Paint::Solid(l.color), place, own));
                        self.shot.ops.push(Op::Pop);
                    }
                    if let Some(c) = ink(x.stroke).filter(|_| part > 0.002 && width > 0.0) {
                        self.shot.ops.push(Op::Draw(Shape2::Line(trim(&path, part), width, x.round), c, place, own * over.1 as f32));
                    }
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
            self.shot.ops.push(Op::Draw(Shape2::Line(round(s, n.rect.inflate(-w / 2.0, -w / 2.0), -w / 2.0).to_path(0.1), w, false), Paint::Solid(s.border.1), m, a));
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
    let grown = |k: f64| Affine::translate((w / 2.0, h / 2.0)) * Affine::scale(k) * Affine::translate((-w / 2.0, -h / 2.0));
    if p < 1.0 && i > 0 {
        let b = &film.scenes[i - 1];
        let m = match s.enter {
            Enter::Push => Affine::translate((-w * p, 0.0)),
            Enter::Lift => Affine::translate((0.0, -h * 0.18 * p)),
            Enter::Zoom => grown(1.0 + 0.5 * p),
            Enter::Wipe => Affine::translate((-w * 0.12 * p, 0.0)),
            _ => Affine::IDENTITY,
        };
        Walk { scene: b, index: i - 1, t: t - b.start, held: frame - b.start, far: w.max(h) * 1.1, shot: &mut out, view: Rect::new(0.0, 0.0, w, h), cuts: 0 }.node(0, m, if matches!(s.enter, Enter::Fade | Enter::Zoom) { 1.0 - p } else { 1.0 });
    }
    let m = match s.enter {
        Enter::Push => Affine::translate((w * (1.0 - p), 0.0)),
        Enter::Lift => Affine::translate((0.0, h * (1.0 - p))),
        Enter::Zoom => grown(1.3 - 0.3 * p),
        _ => Affine::IDENTITY,
    };
    let wipe = s.enter == Enter::Wipe && p < 1.0;
    if wipe {
        out.ops.push(Op::Clip(Rect::new(w * (1.0 - p), 0.0, w, h).to_path(0.1), Affine::IDENTITY));
    }
    let wipe = wipe || s.enter == Enter::Open && p < 1.0;
    if s.enter == Enter::Open && p < 1.0 {
        out.ops.push(Op::Clip(Circle::new((w / 2.0, h / 2.0), w.hypot(h) / 2.0 * p.max(0.001)).to_path(0.1), Affine::IDENTITY));
    }
    let fade = matches!(s.enter, Enter::Fade | Enter::Zoom) && p < 1.0;
    if fade {
        out.ops.push(Op::Layer(p as f32));
    }
    Walk { scene: s, index: i, t: t - s.start, held: frame - s.start, far: w.max(h) * 1.1, shot: &mut out, view: Rect::new(0.0, 0.0, w, h), cuts: 0 }.node(0, m, if fade { p } else { 1.0 });
    if fade {
        out.ops.push(Op::Pop);
    }
    if wipe {
        out.ops.push(Op::Pop);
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
        }
    }
}

pub struct Canvas {
    cx: RenderContext,
    res: Resources,
    map: Pixmap,
    sum: Vec<u16>,
    grain: Vec<i8>,
    side: Option<Box<Canvas>>,
}

impl Canvas {
    pub fn new(film: &Film) -> Canvas {
        let set = RenderSettings { num_threads: 0, ..Default::default() };
        Canvas { cx: RenderContext::new_with(film.w, film.h, set), res: Resources::new(), map: Pixmap::new(film.w, film.h), sum: vec![], grain: vec![], side: None }
    }

    fn tilted(&mut self, ops: &[Op], text: bool, m: &[f64; 9]) -> Pixmap {
        let (w, h) = (self.map.width(), self.map.height());
        let mut side = self.side.take().unwrap_or_else(|| {
            let set = RenderSettings { num_threads: 0, ..Default::default() };
            Box::new(Canvas { cx: RenderContext::new_with(w, h, set), res: Resources::new(), map: Pixmap::new(w, h), sum: vec![], grain: vec![], side: None })
        });
        side.draw(ops, text);
        let (wide, high) = (w as i64, h as i64);
        let back = undo(m);
        let mut out = Pixmap::new(w, h);
        let src = side.map.data_as_u8_slice();
        let k = [-0.25, 0.25];
        let line = w as usize * 4;
        let mut ink: Option<Rect> = None;
        for (y, row) in src.chunks_exact(line).enumerate() {
            if let Some(a) = row.as_chunks::<4>().0.iter().position(|p| p[3] > 0) {
                let b = row.as_chunks::<4>().0.iter().rposition(|p| p[3] > 0).unwrap_or(a);
                let r = Rect::new(a as f64, y as f64, b as f64 + 1.0, y as f64 + 1.0);
                ink = Some(ink.map_or(r, |i| i.union(r)));
            }
        }
        let Some(ink) = ink else {
            self.side = Some(side);
            return out;
        };
        let near = [(ink.x0, ink.y0), (ink.x1, ink.y0), (ink.x0, ink.y1), (ink.x1, ink.y1)].iter().all(|p| project(m, p.0, p.1).is_some());
        let full = Rect::new(0.0, 0.0, w as f64, h as f64);
        let area = if near { seen_through(m, ink).inflate(2.0, 2.0).intersect(full) } else { full };
        let (x0, x1, y0, y1) = (area.x0 as usize, area.x1.ceil() as usize, area.y0 as usize, area.y1.ceil() as usize);
        for (y, row) in out.data_mut().chunks_exact_mut(w as usize).enumerate().take(y1).skip(y0) {
            for (x, px) in row.iter_mut().enumerate().take(x1).skip(x0) {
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
        self.side = Some(side);
        out
    }

    pub fn draw(&mut self, ops: &[Op], text: bool) -> &[u8] {
        self.cx.reset();
        let mut skip = 0;
        for (i, op) in ops.iter().enumerate() {
            if i < skip {
                continue;
            }
            if let Op::Tilt(m) = op {
                let mut deep = 0;
                let end = ops[i..].iter().position(|o| {
                    deep += match o {
                        Op::Pop => -1,
                        Op::Draw(..) => 0,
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
                Op::Tilt(_) => {}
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
                            let sampler = ImageSampler { quality: ImageQuality::High, alpha: *a, ..Default::default() };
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
        self.cx.flush();
        self.cx.render(&mut self.map, &mut self.res);
        self.map.data_as_u8_slice()
    }

    pub fn average(&mut self, film: &Film, t: f64, n: usize, open: f64) -> Vec<u8> {
        let mut out = self.blend(film, t, n, open);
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
        out
    }

    fn blend(&mut self, film: &Film, t: f64, n: usize, open: f64) -> Vec<u8> {
        if n <= 1 {
            return self.draw(&shot(film, t).ops, true).to_vec();
        }
        let mut sum = std::mem::take(&mut self.sum);
        sum.clear();
        sum.resize(film.w as usize * film.h as usize * 4, 0);
        for k in 0..n {
            let s = shot_at(film, t + open * k as f64 / n as f64, t);
            sum.iter_mut().zip(self.draw(&s.ops, true)).for_each(|(a, b)| *a += *b as u16);
        }
        let out = sum.iter().map(|x| ((*x as usize + n / 2) / n) as u8).collect();
        self.sum = sum;
        out
    }
}

pub fn samples(a: &Shot, b: &Shot) -> usize {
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
