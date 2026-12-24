use vello_cpu::kurbo::Rect;

pub struct Zone {
    pub app: &'static str,
    pub kind: &'static str,
    pub free: &'static [[f64; 4]],
    pub date: &'static str,
    pub link: &'static str,
}

pub const SIZE: (f64, f64) = (1080.0, 1920.0);

pub const ZONES: [Zone; 1] = [Zone { app: "shorts", kind: "ads", free: &[[48.0, 288.0, 888.0, 1248.0]], date: "2025-05-26", link: "https://services.google.com/fh/files/misc/universalsafezones-youtube.pdf" }];

pub fn told() -> String {
    ZONES.iter().find(|z| z.app == "shorts").map_or(String::new(), |z| format!("the free box of {} {} ({}, {})", z.app, z.kind, z.date, z.link))
}

pub fn talk(w: f64, h: f64) -> Option<Rect> {
    if h < w * 1.5 {
        return None;
    }
    let [x0, y0, x1, y1] = ZONES.iter().find(|z| z.app == "shorts")?.free[0];
    let (x, y) = (w / SIZE.0, h / SIZE.1);
    Some(Rect::new(x0 * x, y0 * y, x1 * x, y1 * y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_tall_film_has_a_free_box() {
        assert_eq!(talk(1080.0, 1920.0), Some(Rect::new(48.0, 288.0, 888.0, 1248.0)));
        assert_eq!(talk(540.0, 960.0), Some(Rect::new(24.0, 144.0, 444.0, 624.0)));
        assert!(talk(1920.0, 1080.0).is_none() && talk(1080.0, 1080.0).is_none() && talk(1080.0, 1350.0).is_none());
        assert!(ZONES.iter().all(|z| z.link.starts_with("https://") && z.date.len() == 10 && !z.kind.is_empty()));
    }
}
