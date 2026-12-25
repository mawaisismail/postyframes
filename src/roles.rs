use super::{blend, bright, known, one};

const NUMBERS: [&str; 6] = ["two", "three", "four", "five", "2", "3"];

fn also(kind: &str, w: &str) -> bool {
    crate::things::solids().into_iter().find(|s| s.name == kind).is_some_and(|s| s.also.split_whitespace().any(|k| k == one(w)))
}

pub fn single(kind: &str, all: &[String], i: usize) -> bool {
    all[i] == kind && kind.ends_with('s') && !kind.ends_with("ss") && !all[i.saturating_sub(4)..i].iter().any(|w| NUMBERS.contains(&w.as_str()))
}

pub fn part_of(kind: &str, all: &[String], i: usize, chess: bool) -> bool {
    let holds = |j: usize| known(&one(&all[j]), all, j, chess).is_some_and(|k| k != kind && also(k, &all[i]));
    i > 0 && holds(i - 1) || all.get(i + 1).is_some_and(|w| w == "of") && i + 2 < all.len() && holds(i + 2)
}

pub fn of_street(kind: &str, all: &[String], i: usize) -> bool {
    ["shop", "house", "tower", "tree"].contains(&kind) && all[i.saturating_sub(4)..i].windows(2).any(|w| ["street", "streets", "road", "lane", "row", "rows"].contains(&w[0].as_str()) && ["of", "with"].contains(&w[1].as_str()))
}

pub fn quiet(main: &str, dark: &str) -> String {
    (5..=9).map(|k| blend(main, dark, k as f64 / 10.0)).find(|c| bright(c) < 0.035).unwrap_or_else(|| blend(main, dark, 0.9))
}
