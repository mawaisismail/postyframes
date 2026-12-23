use crate::draw::{Op, Shape2, fingerprint};
use vello_cpu::kurbo::{Affine, Rect, Shape};

fn grown(t: &Affine) -> f64 {
    let c = t.as_coeffs();
    c[0].hypot(c[1]).max(c[2].hypot(c[3])).max(0.01)
}

fn bounds(op: &Op) -> Option<Rect> {
    let Op::Draw(shape, _, t, _) = op else { return None };
    let k = grown(t);
    let path = |p: &vello_cpu::kurbo::BezPath, more: f64| t.transform_rect_bbox(p.bounding_box()).inflate(more * k + 2.0, more * k + 2.0);
    Some(match shape {
        Shape2::Path(p) | Shape2::Even(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _) => path(p, 0.0),
        Shape2::Shadow(r, _, soft, _) => t.transform_rect_bbox(*r).inflate(*soft as f64 * 4.0 * k + 4.0, *soft as f64 * 4.0 * k + 4.0),
        Shape2::Line(p, w, _) => path(p, w * 2.0),
        Shape2::Pen(p, s) => path(p, s.width * 4.0),
        Shape2::Glyphs(g) => {
            let far = g.size as f64 * 2.0;
            g.glyphs.iter().map(|x| Rect::from_center_size((x.x as f64, x.y as f64), (far * 2.0, far * 2.0))).reduce(|a, b| a.union(b)).map_or(Rect::ZERO, |r| t.transform_rect_bbox(r))
        }
    })
}

fn marks(ops: &[Op]) -> Option<Vec<(u64, Rect)>> {
    let mut around: Vec<(u64, Option<f64>)> = vec![];
    let mut out = vec![];
    for op in ops {
        match op {
            Op::Pop => {
                around.pop();
            }
            Op::Draw(..) => {
                let more = around.iter().try_fold(0.0, |s, a| Some(s + a.1?))?;
                let own = fingerprint(std::slice::from_ref(op));
                out.push((around.iter().fold(own, |h, a| h.rotate_left(7) ^ a.0.wrapping_mul(0x9e37_79b9_7f4a_7c15)), bounds(op)?.inflate(more, more)));
            }
            other => around.push((fingerprint(std::slice::from_ref(other)), match other {
                Op::Layer(_) | Op::Clip(..) => Some(0.0),
                Op::Blur(k, t) => Some(*k as f64 * grown(t).max(1.0) * 4.0 + 8.0),
                Op::Glow(n, _, t) => Some((n[0].abs().max(n[1].abs()) + n[2].abs() * 4.0) * grown(t).max(1.0) + 8.0),
                _ => None,
            })),
        }
    }
    Some(out)
}

pub fn touched(a: &[Op], b: &[Op]) -> Option<Vec<Rect>> {
    let (a, b) = (marks(a)?, marks(b)?);
    let front = a.iter().zip(&b).take_while(|(x, y)| x.0 == y.0).count();
    let back = a[front..].iter().rev().zip(b[front..].iter().rev()).take_while(|(x, y)| x.0 == y.0).count();
    let (a, b) = (&a[front..a.len() - back], &b[front..b.len() - back]);
    if a.len() * b.len() > 400_000 {
        return None;
    }
    let wide = b.len() + 1;
    let mut best = vec![0u32; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            best[i * wide + j] = if a[i].0 == b[j].0 { best[(i + 1) * wide + j + 1] + 1 } else { best[(i + 1) * wide + j].max(best[i * wide + j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i].0 == b[j].0 {
            (i, j) = (i + 1, j + 1);
        } else if j >= b.len() || i < a.len() && best[(i + 1) * wide + j] >= best[i * wide + j + 1] {
            out.push(a[i].1);
            i += 1;
        } else {
            out.push(b[j].1);
            j += 1;
        }
    }
    Some(out)
}

pub fn least(cells: &[f64], touched: &[Rect], (w, h): (f64, f64)) -> f64 {
    let near = (w.max(h) / 540.0) * 4.0 + 4.0;
    let kept = (0..144).filter(|k| cells[k / 48] as u64 >> (k % 48) & 1 == 1).filter(|k| {
        let cell = Rect::new((k % 12) as f64 * w / 12.0, (k / 12) as f64 * h / 12.0, (k % 12 + 1) as f64 * w / 12.0, (k / 12 + 1) as f64 * h / 12.0).inflate(near, near);
        !touched.iter().any(|r| r.x0 < cell.x1 && r.x1 > cell.x0 && r.y0 < cell.y1 && r.y1 > cell.y0)
    });
    kept.count() as f64 / 144.0
}
