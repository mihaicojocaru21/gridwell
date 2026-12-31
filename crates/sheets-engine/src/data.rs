//! Working with lists: sorting, filtering, finding, filling series, and CSV text.
use crate::eval::compare;
use crate::structure::Filter;
use crate::value::{self, Value};
use crate::workbook::{moved, split_table, Cell, Rect, Workbook, MAX_COLS, MAX_ROWS};
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Serialize)]
pub struct Choice { pub text: String, pub shown: bool }

const WORDS: [&[&str]; 4] = [
    &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
    &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
];

impl Workbook {
    /// The block of filled cells around a cell, bounded by empty rows and columns.
    pub(crate) fn region(&self, sheet: usize, r: u32, c: u32) -> Rect {
        let s = &self.sheets[sheet];
        let filled = |a: Rect| {
            let mut any = false;
            s.each(a, &mut |_, _, x| any |= x.value != Value::Empty);
            any
        };
        let mut a = Rect { r0: r, c0: c, r1: r, c1: c };
        loop {
            let before = a;
            let (l, t) = (a.c0.saturating_sub(1), a.r0.saturating_sub(1));
            let (rt, b) = ((a.c1 + 1).min(MAX_COLS - 1), (a.r1 + 1).min(MAX_ROWS - 1));
            if t < a.r0 && filled(Rect { r0: t, r1: t, c0: l, c1: rt }) { a.r0 = t; }
            if b > a.r1 && filled(Rect { r0: b, r1: b, c0: l, c1: rt }) { a.r1 = b; }
            if l < a.c0 && filled(Rect { r0: t, r1: b, c0: l, c1: l }) { a.c0 = l; }
            if rt > a.c1 && filled(Rect { r0: t, r1: b, c0: rt, c1: rt }) { a.c1 = rt; }
            if a == before { return a; }
        }
    }

    /// A first row of text above rows with other values, or bold above plain, is taken as headings.
    fn has_headings(&self, sheet: usize, a: Rect) -> bool {
        if a.rows() < 2 { return false; }
        let cell = |r, c| self.cell((sheet, r, c));
        let cols = || a.c0..=a.c1;
        let text = |r, c| cell(r, c).is_some_and(|x| matches!(x.value, Value::Text(_)));
        let bold = |r| cols().all(|c| cell(r, c).is_some_and(|x| x.fmt.bold));
        cols().all(|c| text(a.r0, c))
            && (bold(a.r0) && !bold(a.r0 + 1) || cols().any(|c| cell(a.r0 + 1, c).is_some_and(|x| !matches!(x.value, Value::Text(_) | Value::Empty))))
    }

    /// The list to sort when only a column was chosen, and whether its first row holds headings.
    /// Rows above the headings, such as a title, are left out. So is a table's row of totals.
    pub fn sort_area(&self, sheet: usize, col: u32) -> Result<(Rect, bool), String> {
        self.check_sheet(sheet)?;
        let s = &self.sheets[sheet];
        let used = s.used().ok_or("There is nothing to sort here")?;
        let across = |a: &Rect| a.c0 <= col && col <= a.c1;
        if let Some(f) = s.filter.as_ref().map(|f| f.rect).filter(across) { return Ok((Rect { r1: f.r1.min(used.r1), ..f }, true)); }
        if let Some(l) = s.lists.iter().find(|l| across(&l.rect)) { return Ok((Rect { r1: l.rect.r1 - l.totals as u32, ..l.rect }, true)); }
        // The tallest block of cells that this column is part of.
        let mut filled = Vec::new();
        s.each(Rect { r0: 0, r1: used.r1, c0: col, c1: col }, &mut |r, _, x| if x.value != Value::Empty { filled.push(r); });
        filled.sort_unstable();
        let mut best: Option<Rect> = None;
        let mut next = 0;
        for r in filled {
            if r < next { continue; }
            let a = self.region(sheet, r, col);
            next = a.r1 + 1;
            if best.is_none_or(|b| a.rows() > b.rows()) { best = Some(a); }
        }
        let mut a = best.ok_or("This column is empty, so there is nothing to sort")?;
        // Whole rows move, also past an empty column, so what stands in one row stays together.
        let wide = |a: Rect| Rect { c0: 0, c1: used.c1, ..a };
        let frozen = self.sheets[sheet].freeze.0;
        if frozen > a.r0 && frozen <= a.r1 { a.r0 = frozen - 1; return Ok((wide(a), true)); }
        // A title right above the headings fills less than half of the row.
        let full = |r: u32| { let mut n = 0; s.each(Rect { r0: r, r1: r, ..a }, &mut |_, _, x| n += (x.value != Value::Empty) as u32); n };
        while a.r0 < a.r1 && full(a.r0) * 2 < a.cols() { a.r0 += 1; }
        Ok((wide(a), self.looks_like_headings(sheet, a)))
    }
    /// Like `has_headings`, but some headings may be missing.
    fn looks_like_headings(&self, sheet: usize, a: Rect) -> bool {
        if a.rows() < 2 { return false; }
        let row = |r| (a.c0..=a.c1).filter_map(|c| self.cell((sheet, r, c)).filter(|x| x.value != Value::Empty).map(|x| (c, x))).collect::<Vec<_>>();
        let (top, below) = (row(a.r0), row(a.r0 + 1));
        !top.is_empty() && top.iter().all(|(_, x)| matches!(x.value, Value::Text(_)))
            && (top.iter().all(|(_, x)| x.fmt.bold) && !below.iter().all(|(_, x)| x.fmt.bold)
                || below.iter().any(|(c, x)| !matches!(x.value, Value::Text(_)) && top.iter().any(|t| t.0 == *c)))
    }

    /// Sorts whole rows of a list by one column and returns the rows sorted.
    pub fn sort(&mut self, sheet: usize, rect: Rect, col: u32, ascending: bool) -> Result<Rect, String> {
        self.check_sheet(sheet)?;
        rect.check()?;
        let filter = self.sheets[sheet].filter.as_ref().map(|f| f.rect).filter(|f| f.contains(rect.r0, col));
        let mut a = match filter {
            Some(f) => Rect { r0: f.r0 + 1, ..f },
            None => {
                let whole = rect.rows() == MAX_ROWS || rect.cols() == MAX_COLS || rect.rows() == 1;
                let mut a = if whole { self.region(sheet, rect.r0, col) } else { rect };
                if self.has_headings(sheet, a) { a.r0 += 1; }
                a
            }
        };
        if let Some(u) = self.sheets[sheet].used() { a.r1 = a.r1.min(u.r1); }
        if a.r0 >= a.r1 { return Err("There is nothing to sort here. Select a cell in a list.".into()); }
        a.check_size()?;
        let mut rows: Vec<u32> = (a.r0..=a.r1).collect();
        rows.sort_by(|x, y| order(self.value((sheet, *x, col)), self.value((sheet, *y, col)), ascending));
        self.reorder(sheet, a, &rows)?;
        Ok(a)
    }
    /// Puts the rows of a list in another order.
    pub(crate) fn reorder(&mut self, sheet: usize, a: Rect, order: &[u32]) -> Result<(), String> {
        let col = a.c0;
        let mut edits = Vec::new();
        for (to, &from) in (a.r0..=a.r1).zip(order) {
            if from == to { continue; }
            for c in a.c0..=a.c1 {
                edits.push(((sheet, to, c), self.cell((sheet, from, c)).map(|x| moved(x, (from, c), (to, c)))));
            }
        }
        if self.sheets[sheet].filter.as_ref().is_some_and(|f| !f.excluded.is_empty()) {
            self.change((sheet, a.r0, col), |wb| {
                for ((_, r, c), cell) in edits {
                    wb.put((sheet, r, c), cell.map(Cell::typed));
                }
                wb.recalc();
                wb.refilter(sheet);
                Ok(())
            })?;
        } else { self.apply(edits)?; }
        Ok(())
    }

    /// Turns the filter on for the list around the selection, or off if there is one.
    pub fn toggle_filter(&mut self, sheet: usize, rect: Rect) -> Result<(), String> {
        self.check_sheet(sheet)?;
        rect.check()?;
        let on = self.sheets[sheet].filter.is_none();
        let small = rect.rows() == 1 || rect.rows() == MAX_ROWS || rect.cols() == MAX_COLS;
        let list = match self.list_at(sheet, rect.r0, rect.c0) { Some(i) => self.sheets[sheet].lists[i].body(), None if small => self.region(sheet, rect.r0, rect.c0), None => rect };
        if on && list.rows() < 2 { return Err("Select a cell in a list with headings first.".into()); }
        self.restyle((sheet, list.r0, list.c0), |wb| {
            let s = wb.sheet_mut(sheet);
            match s.filter.take() {
                Some(f) => { s.hidden.retain(|r| *r <= f.rect.r0 || *r > f.rect.r1); for l in &mut s.lists { if l.rect.r0 == f.rect.r0 && l.rect.c0 == f.rect.c0 { l.buttons = false; } } }
                None => s.filter = Some(Filter { rect: list, excluded: BTreeMap::new() }),
            }
            Ok(())
        })
    }

    /// The different texts in a filtered column, for the user to choose from.
    pub fn filter_choices(&self, sheet: usize, col: u32) -> Vec<Choice> {
        let Some((s, f)) = self.sheets.get(sheet).and_then(|s| s.filter.as_ref().map(|f| (s, f))) else { return vec![] };
        let mut all: BTreeMap<String, Value> = BTreeMap::new();
        for r in f.rect.r0 + 1..=self.list_end(sheet, f.rect) {
            let x = s.cells.get(&(col, r));
            all.entry(self.display((sheet, r, col))).or_insert_with(|| x.map_or(Value::Empty, |x| x.value.clone()));
        }
        let mut all: Vec<_> = all.into_iter().collect();
        all.sort_by(|a, b| (a.1 == Value::Empty).cmp(&(b.1 == Value::Empty)).then_with(|| compare(&a.1, &b.1)));
        let out = f.excluded.get(&col);
        all.into_iter().take(5000).map(|(text, _)| Choice { shown: out.is_none_or(|o| !o.contains(&text)), text }).collect()
    }

    /// Hides the rows whose text in `col` is in `excluded`.
    pub fn set_filter(&mut self, sheet: usize, col: u32, excluded: BTreeSet<String>) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let Some(at) = self.sheets[sheet].filter.as_ref().map(|f| f.rect.r0) else { return Err("The filter is no longer on.".into()) };
        self.restyle((sheet, at, col), |wb| {
            let f = wb.sheet_mut(sheet).filter.as_mut().unwrap();
            if excluded.is_empty() { f.excluded.remove(&col); } else { f.excluded.insert(col, excluded); }
            wb.refilter(sheet);
            Ok(())
        })
    }

    /// Turns the texts that a file shows into the texts to hide.
    pub(crate) fn restore_filter(&mut self, s: usize, shown: BTreeMap<u32, (Vec<String>, bool)>) {
        let Some(rect) = self.sheets[s].filter.as_ref().map(|f| f.rect) else { return };
        for (c, (texts, blank)) in shown {
            let texts: BTreeSet<String> = texts.into_iter().collect();
            let out: BTreeSet<String> = (rect.r0 + 1..=self.list_end(s, rect)).map(|r| self.display((s, r, c))).filter(|t| if t.is_empty() { !blank } else { !texts.contains(t) }).collect();
            if !out.is_empty() { self.sheet_mut(s).filter.as_mut().unwrap().excluded.insert(c, out); }
        }
    }
    /// A list grows as rows are typed directly below it.
    pub(crate) fn list_end(&self, sheet: usize, a: Rect) -> u32 {
        if let Some(l) = self.sheets[sheet].lists.iter().find(|l| l.rect.r0 == a.r0 && l.rect.c0 == a.c0) { return l.end(); }
        let filled = |r| (a.c0..=a.c1).any(|c| *self.value((sheet, r, c)) != Value::Empty);
        let mut end = a.r1;
        while end + 1 < MAX_ROWS && filled(end + 1) { end += 1; }
        end
    }

    fn refilter(&mut self, sheet: usize) {
        let Some(mut f) = self.sheets[sheet].filter.clone() else { return };
        f.rect.r1 = self.list_end(sheet, f.rect);
        let out: Vec<u32> = (f.rect.r0 + 1..=f.rect.r1).filter(|r| f.excluded.iter().any(|(c, x)| x.contains(&self.display((sheet, *r, *c))))).collect();
        let s = self.sheet_mut(sheet);
        s.hidden.retain(|r| *r <= f.rect.r0 || *r > f.rect.r1);
        s.hidden.extend(out);
        s.filter = Some(f);
    }

    /// The cells with words that were typed, in reading order.
    pub fn words(&self, sheet: usize) -> Vec<(u32, u32, String)> {
        let Some(s) = self.sheets.get(sheet) else { return vec![] };
        let mut out: Vec<_> = s.cells.iter().filter(|(_, x)| matches!(x.value, Value::Text(_)) && !x.input.starts_with(['=', '\''])).map(|(&(c, r), x)| (r, c, x.input.clone())).collect();
        out.sort_unstable();
        out
    }
    /// Continues a pattern from `src` over `dest`, which contains it and extends down or to the right.
    pub fn autofill(&mut self, sheet: usize, src: Rect, dest: Rect) -> Result<(), String> {
        self.check_sheet(sheet)?;
        src.check()?;
        dest.check_size()?;
        let down = dest.r1 > src.r1;
        if (dest.r0, dest.c0) != (src.r0, src.c0) || dest.r1 < src.r1 || dest.c1 < src.c1 || (down && dest.c1 != src.c1) { return Err("That area cannot be filled.".into()); }
        let (n, len) = if down { (src.rows(), dest.rows()) } else { (src.cols(), dest.cols()) };
        let mut edits = Vec::new();
        for line in 0..if down { src.cols() } else { src.rows() } {
            let at = |i: u32| if down { (sheet, src.r0 + i, src.c0 + line) } else { (sheet, src.r0 + line, src.c0 + i) };
            let cells: Vec<Option<&Cell>> = (0..n).map(|i| self.cell(at(i))).collect();
            let next = pattern(&cells);
            for i in n..len {
                let from = at(i % n);
                let new = self.cell(from).map(|x| match next(i) {
                    Some(v) => Cell { input: value::literal_input(&v, &x.fmt), value: v, fmt: x.fmt.clone(), ..Cell::default() },
                    None => moved(x, (from.1, from.2), (at(i).1, at(i).2)),
                });
                edits.push((at(i), new));
            }
        }
        let sparks = self.lift_sparks(sheet, src).into_iter().flat_map(|(r, c, g)| {
            let to: Vec<(u32, u32)> = if down { (r + n..=dest.r1).step_by(n as usize).map(|r| (r, c)).collect() } else { (c + n..=dest.c1).step_by(n as usize).map(|c| (r, c)).collect() };
            to.into_iter().map(move |t| (g.clone(), (r, c), t))
        }).collect();
        self.apply_filled((sheet, dest.r0, dest.c0), edits, sparks)
    }

    // ---- CSV ----

    pub fn open_csv(path: &Path) -> Result<Workbook, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Could not open the file: {e}"))?;
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        // Older programs write one byte per letter instead of UTF-8.
        let text = String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|b| *b as char).collect());
        let first = text.lines().next().unwrap_or("");
        let sep = [',', ';', '\t'].into_iter().max_by_key(|s| (first.matches(*s).count(), *s == ',')).unwrap();
        let mut rows = split_table(&text, sep);
        if rows.len() > MAX_ROWS as usize || rows.iter().any(|r| r.len() > MAX_COLS as usize) { return Err("This file has too many rows or columns.".into()); }
        let mut wb = Workbook::default();
        for (r, row) in rows.iter_mut().enumerate() {
            for (c, field) in row.iter_mut().enumerate() {
                // Where ; separates the columns, a comma is the decimal sign.
                if sep == ';' && field.matches(',').count() == 1 && field.bytes().all(|b| b.is_ascii_digit() || b == b',' || b == b'-') { *field = field.replace(',', "."); }
                let cell = Cell::from_input(field, value::Format::default());
                if !cell.is_blank() { wb.sheet_mut(0).cells.insert((c as u32, r as u32), cell); }
            }
        }
        wb.recalc();
        Ok(wb)
    }

    /// Writes one sheet as displayed, with values only.
    pub fn save_csv(&self, sheet: usize, path: &Path) -> Result<(), String> {
        self.check_sheet(sheet)?;
        // The mark at the start tells Excel that the text is UTF-8.
        let mut out = String::from("\u{feff}");
        if let Some(u) = self.sheets[sheet].used() {
            for r in 0..=u.r1 {
                for c in 0..=u.c1 {
                    if c > 0 { out.push(','); }
                    let s = match self.value((sheet, r, c)) {
                        Value::Num(n) if !self.format((sheet, r, c)).is_date() => value::full_number(*n),
                        _ => self.display((sheet, r, c)),
                    };
                    if s.contains([',', '"', '\n', '\r']) { out += &format!("\"{}\"", s.replace('"', "\"\"")); } else { out += &s; }
                }
                out += "\r\n";
            }
        }
        std::fs::write(path, out).map_err(|e| format!("Could not save the file: {e}"))
    }
}

/// Works out how a run of cells continues: gives the value at position `i`, or None to copy instead.
fn pattern(cells: &[Option<&Cell>]) -> Box<dyn Fn(u32) -> Option<Value>> {
    let n = cells.len() as u32;
    let copy = || Box::new(|_| None) as Box<dyn Fn(u32) -> Option<Value>>;
    if cells.iter().any(|x| x.is_none_or(|x| x.formula.is_some())) { return copy(); }
    let values: Vec<&Value> = cells.iter().map(|x| &x.unwrap().value).collect();
    let even = |v: &[f64]| { let d = v[1] - v[0]; v.windows(2).all(|w| (w[1] - w[0] - d).abs() <= d.abs().max(1.0) * 1e-9).then_some(d) };
    if let Some(nums) = values.iter().map(|v| match v { Value::Num(x) => Some(*x), _ => None }).collect::<Option<Vec<f64>>>() {
        let step = if n > 1 { even(&nums) } else if cells[0].unwrap().fmt.is_date() { Some(1.0) } else { None };
        let first = nums[0];
        return match step {
            // Rounding hides binary noise, so 0.1, 0.2 continues with 0.3.
            Some(d) => Box::new(move |i| Some(Value::Num(format!("{:.12e}", first + d * f64::from(i)).parse().unwrap()))),
            None => copy(),
        };
    }
    let Some(texts) = values.iter().map(|v| match v { Value::Text(s) => Some(s.as_str()), _ => None }).collect::<Option<Vec<&str>>>() else { return copy() };
    for list in WORDS {
        let Some(at) = texts.iter().map(|t| list.iter().position(|w| w.eq_ignore_ascii_case(t))).collect::<Option<Vec<_>>>() else { continue };
        let step = if n > 1 { (at[1] + list.len() - at[0]) % list.len() } else { 1 };
        if at.windows(2).any(|w| (w[0] + step) % list.len() != w[1]) { continue; }
        return Box::new(move |i| Some(Value::Text(list[(at[0] + step * i as usize) % list.len()].into())));
    }
    // "Item 1", "Item 2" and so on.
    let split = |t: &str| { let p = t.trim_end_matches(|c: char| c.is_ascii_digit()).len(); t[p..].parse::<u32>().ok().map(|x| (t[..p].to_string(), f64::from(x), t.len() - p)) };
    let Some(parts) = texts.iter().map(|t| split(t)).collect::<Option<Vec<_>>>() else { return copy() };
    if parts.iter().any(|p| p.0 != parts[0].0) { return copy(); }
    let step = if n > 1 { even(&parts.iter().map(|p| p.1).collect::<Vec<_>>()) } else { Some(1.0) };
    let (stem, first, width) = parts[0].clone();
    match step {
        Some(d) => Box::new(move |i| { let x = first + d * f64::from(i); (x >= 0.0).then(|| Value::Text(format!("{stem}{:0width$}", x as u64))) }),
        None => copy(),
    }
}
/// Empty cells and errors go last in both directions.
pub(crate) fn order(x: &Value, y: &Value, ascending: bool) -> Ordering {
    let group = |v: &Value| match v { Value::Empty => 2, Value::Err(_) => 1, _ => 0 };
    group(x).cmp(&group(y)).then_with(|| if group(x) > 0 { Ordering::Equal } else if ascending { compare(x, y) } else { compare(y, x) })
}
