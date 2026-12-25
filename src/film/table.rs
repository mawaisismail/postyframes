use scraper::ElementRef;
use std::collections::{HashMap, HashSet};
use taffy::{AlignContent, CompactLength, Display, prelude::{auto, length, line, percent, span, zero}};

use super::Loader;
use crate::style::{Color, Sit, Style};

type Edge = (f64, Color);

#[derive(Clone, Copy, PartialEq)]
pub enum Is {
    Table,
    Group,
    Row,
    Cell,
}

#[derive(Clone, Copy)]
pub struct Seat {
    pub is: Is,
    pub row: usize,
    pub col: usize,
    pub rows: usize,
    pub cols: usize,
}

pub fn part(tag: &str) -> bool {
    matches!(tag, "thead" | "tbody" | "tfoot" | "tr")
}

pub fn cell(tag: &str) -> bool {
    matches!(tag, "td" | "th")
}

fn name<'a>(e: &ElementRef<'a>) -> &'a str {
    e.value().name()
}

fn plan(table: ElementRef) -> HashMap<ego_tree::NodeId, Seat> {
    let of = |want: &'static [&'static str]| table.child_elements().filter(move |g| want.contains(&name(g)));
    let groups: Vec<ElementRef> = of(&["thead"]).chain(of(&["tbody", "tr"])).chain(of(&["tfoot"])).collect();
    let mut seats = HashMap::new();
    let mut taken: HashSet<(usize, usize)> = HashSet::new();
    let (mut row, mut wide) = (0, 1);
    for g in &groups {
        let rows: Vec<ElementRef> = if name(g) == "tr" { vec![*g] } else { g.child_elements().filter(|r| name(r) == "tr").collect() };
        let first = row;
        for (k, r) in rows.iter().enumerate() {
            let mut col = 0;
            for c in r.child_elements().filter(|c| cell(name(c))) {
                while taken.contains(&(row, col)) {
                    col += 1;
                }
                let covers = |k: &str, most: usize| c.value().attr(k).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, most);
                let seat = Seat { is: Is::Cell, row, col, rows: covers("rowspan", rows.len() - k), cols: covers("colspan", 100) };
                taken.extend((row..row + seat.rows).flat_map(|y| (col..col + seat.cols).map(move |x| (y, x))));
                col += seat.cols;
                wide = wide.max(col);
                seats.insert(c.id(), seat);
            }
            seats.insert(r.id(), Seat { is: Is::Row, row, col: 0, rows: 1, cols: 0 });
            row += 1;
        }
        if name(g) != "tr" {
            seats.insert(g.id(), Seat { is: Is::Group, row: first, col: 0, rows: rows.len(), cols: 0 });
        }
    }
    seats.values_mut().filter(|s| s.cols == 0).for_each(|s| s.cols = wide);
    seats.insert(table.id(), Seat { is: Is::Table, row: 0, col: 0, rows: row, cols: wide });
    seats
}

fn edges(s: &Style) -> [Edge; 4] {
    s.edges.map(|e| if s.border.0 > e.0 { s.border } else { e })
}

impl Loader<'_> {
    pub fn seat(&mut self, e: ElementRef, parent: &Style, s: &mut Style, lay: &mut taffy::Style, place: &str) {
        let tag = name(&e);
        if tag != "table" && !part(tag) && !cell(tag) {
            return;
        }
        let Some(table) = std::iter::once(e).chain(e.ancestors().filter_map(ElementRef::wrap)).find(|x| name(x) == "table") else { return };
        if !self.seats.contains_key(&e.id()) {
            self.seats.extend(plan(table));
        }
        let Some(seat) = self.seats.get(&e.id()).copied() else { return };
        if lay.display == Display::None {
            return;
        }
        if !cell(tag) && lay.display != Display::Block {
            self.fail("style", place, format!("display on <{tag}> is not supported: a table lays out its own rows. For another layout use <div> with display: grid"));
        }
        if tag == "table" {
            lay.display = Display::Grid;
            lay.grid_template_columns = vec![auto(); seat.cols];
            if s.joined {
                lay.gap = zero();
            } else if s.apart != (0.0, 0.0) {
                lay.gap = taffy::Size { width: length(s.apart.0 as f32), height: length(s.apart.1 as f32) };
                let more = |p: &mut taffy::LengthPercentage, by: f64| if p.into_raw().tag() == CompactLength::LENGTH_TAG { *p = length(p.into_raw().value() + by as f32) };
                more(&mut lay.padding.left, s.apart.0);
                more(&mut lay.padding.right, s.apart.0);
                more(&mut lay.padding.top, s.apart.1);
                more(&mut lay.padding.bottom, s.apart.1);
            }
            return;
        }
        lay.grid_row = taffy::Line { start: line(seat.row as i16 + 1), end: span(seat.rows.max(1) as u16) };
        lay.grid_column = taffy::Line { start: line(seat.col as i16 + 1), end: span(seat.cols as u16) };
        let tall = lay.size.height.into_raw();
        let least = match tall.tag() {
            CompactLength::LENGTH_TAG => Some(length(tall.value())),
            CompactLength::PERCENT_TAG => Some(percent(tall.value())),
            _ => None,
        };
        if let Some(v) = least {
            (lay.min_size.height, lay.size.height) = (v, auto());
        }
        let empty = |r: &taffy::Rect<taffy::LengthPercentage>| [r.left, r.right, r.top, r.bottom].iter().all(|v| *v == zero());
        let loose = [lay.margin.left, lay.margin.right, lay.margin.top, lay.margin.bottom].iter().any(|v| *v != zero());
        if loose {
            self.idle(place, format!("margin on <{tag}> does nothing. For room between cells write border-spacing: 12px on the <table>, for room inside them padding on the <td>"));
            lay.margin = zero();
        }
        s.sits = s.sits.or(parent.sits.filter(|_| e.parent().and_then(ElementRef::wrap).is_some_and(|p| part(name(&p)))));
        if part(tag) {
            if !empty(&lay.padding) {
                self.idle(place, format!("padding on <{tag}> does nothing. Put it on the cells: td {{ padding: 20px }}"));
                lay.padding = zero();
            }
            lay.display = if seat.rows == 0 { Display::None } else { Display::Block };
            lay.size.width = auto();
            return;
        }
        for k in ["colspan", "rowspan"] {
            if let Some(v) = e.value().attr(k).filter(|v| v.trim().parse::<usize>().ok().is_none_or(|n| !(1..=100).contains(&n))) {
                self.fail("attribute", place, format!("{k}=\"{v}\" is how many {} the cell covers, from 1 to 100, like {k}=\"2\"", if k == "colspan" { "columns" } else { "rows" }));
            }
        }
        let sits = s.sits.take();
        if lay.display == Display::Block && lay.align_content == AlignContent::NORMAL {
            lay.align_content = match sits {
                None | Some(Sit::Middle) => AlignContent::CENTER,
                Some(Sit::Top | Sit::Line) => AlignContent::START,
                Some(Sit::Bottom) => AlignContent::END,
                Some(_) => {
                    self.fail("style", place, format!("vertical-align on <{tag}> takes top, middle or bottom"));
                    AlignContent::CENTER
                }
            };
        }
    }

    pub fn ruled(&mut self, me: usize, all: &[(usize, Seat)]) -> Result<(), taffy::TaffyError> {
        let cells: Vec<(usize, Seat)> = all.iter().copied().filter(|c| c.1.is == Is::Cell).collect();
        let mut own = self.tree.style(self.ids[me])?.clone();
        let wide = own.grid_template_columns.len();
        let (first, last) = if own.direction == taffy::Direction::Rtl { (1, 3) } else { (3, 1) };
        let outside = |at: &Seat, top: usize, end: usize| {
            let mut out = [at.row == top, false, at.row + at.rows == end, false];
            (out[first], out[last]) = (at.col == 0, at.col + at.cols == wide);
            out
        };
        let mut given: Vec<Option<(bool, f32)>> = vec![None; wide];
        for (i, seat) in cells.iter().filter(|c| c.1.cols == 1) {
            let mut lay = self.tree.style(self.ids[*i])?.clone();
            let raw = lay.size.width.into_raw();
            if lay.size.width.is_auto() || raw.tag() == CompactLength::CALC_TAG {
                continue;
            }
            let new = (crate::calc::share(raw), raw.value());
            given[seat.col] = given[seat.col].into_iter().chain([new]).max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            lay.size.width = auto();
            self.tree.set_style(self.ids[*i], lay)?;
        }
        let alike = !own.size.width.is_auto() && given.iter().all(|g| g.is_some_and(|g| Some(g.0) == given[0].map(|x| x.0)));
        for (track, (share, v)) in own.grid_template_columns.iter_mut().zip(&given).filter_map(|(t, g)| Some((t, (*g)?))) {
            let most = if alike { format!("{}fr", if share { v * 100.0 } else { v }) } else if share { format!("{}%", v * 100.0) } else { format!("{v}px") };
            if let Ok(t) = format!("minmax(min-content, {most})").parse() {
                *track = t;
            }
        }
        self.tree.set_style(self.ids[me], own)?;
        let joined = self.nodes[me].style.joined;
        let mut lines: HashMap<usize, [Edge; 4]> = cells.iter().filter(|c| joined && self.nodes[c.0].style.dashes == 0).map(|c| (c.0, edges(&self.nodes[c.0].style))).collect();
        let mut parts: Vec<(usize, Seat)> = all.iter().copied().filter(|c| c.1.is != Is::Cell && edges(&self.nodes[c.0].style).iter().any(|e| e.0 > 0.0)).collect();
        parts.sort_by_key(|p| p.1.is != Is::Row);
        for (i, seat) in parts {
            let own = edges(&self.nodes[i].style);
            for (c, at) in &cells {
                let Some(e) = lines.get_mut(c) else { continue };
                let within = at.row < seat.row + seat.rows && at.row + at.rows > seat.row;
                let meets = outside(at, seat.row, seat.row + seat.rows);
                for k in (0..4).filter(|k| within && meets[*k]) {
                    if own[k].0 > e[k].0 {
                        e[k] = own[k];
                    }
                }
            }
            if !joined {
                let place = self.nodes[i].label.clone();
                self.idle(&place, "a border on a table row does nothing without border-collapse: collapse on the <table>. Or put the border on the cells".into());
            }
            self.lined(i, [(0.0, Color::TRANSPARENT); 4])?;
        }
        if !joined {
            return Ok(());
        }
        let rows = all.iter().map(|c| c.1.row + c.1.rows).max().unwrap_or(0);
        let around = edges(&self.nodes[me].style);
        for (c, at) in &cells {
            let Some(e) = lines.get_mut(c) else { continue };
            let outer = outside(at, 0, rows);
            for k in (0..4).filter(|k| outer[*k]) {
                if around[k].0 >= e[k].0 {
                    e[k].0 = 0.0;
                }
            }
        }
        for (before, after) in [(last, first), (2, 0)] {
            let along = |s: &Seat| if before != 2 { (s.row, s.row + s.rows) } else { (s.col, s.col + s.cols) };
            let near = |a: &Seat, b: &Seat| if before != 2 { a.col + a.cols == b.col } else { a.row + a.rows == b.row };
            for (b, at) in &cells {
                let Some(mine) = lines.get(b).map(|e| e[after]) else { continue };
                let (from, to) = along(at);
                let next: Vec<(usize, bool)> = cells.iter().filter(|(a, s)| lines.contains_key(a) && near(s, at) && along(s).0 < to && along(s).1 > from).map(|(a, s)| (*a, along(s).0 >= from && along(s).1 <= to)).collect();
                let covered = next.iter().all(|n| lines[&n.0][before].0 >= mine.0);
                if next.is_empty() || !covered && !next.iter().all(|n| n.1) {
                    continue;
                }
                for (a, _) in next {
                    if let Some(e) = lines.get_mut(&a).filter(|e| e[before].0 < mine.0) {
                        e[before] = mine;
                    }
                }
                if let Some(e) = lines.get_mut(b) {
                    e[after].0 = 0.0;
                }
            }
        }
        lines.into_iter().try_for_each(|(i, e)| self.lined(i, e))
    }

    fn lined(&mut self, i: usize, e: [Edge; 4]) -> Result<(), taffy::TaffyError> {
        let mut lay = self.tree.style(self.ids[i])?.clone();
        let [top, right, bottom, left] = e.map(|e| length(e.0 as f32));
        lay.border = taffy::Rect { left, right, top, bottom };
        self.tree.set_style(self.ids[i], lay)?;
        let s = &mut self.nodes[i].style;
        (s.border.0, s.edges) = (0.0, e);
        Ok(())
    }

    pub fn frame(&self, i: usize) -> Option<usize> {
        let up = self.tree.parent(self.ids[i]);
        let all = &self.nodes[i].parents;
        all.iter().rev().find(|p| up == Some(self.ids[**p])).or(all.last()).copied()
    }
}
