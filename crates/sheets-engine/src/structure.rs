//! Changes to the shape of a workbook: rows, columns, sheets, frozen panes and charts.
use crate::formula::{self, Fix, Shift, ALL};
use crate::value::Value;
use crate::workbook::{Cell, Key, Rect, Sheet, Workbook, MAX_COLS, MAX_ROWS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(crate) enum Op { Shift(usize, Shift), AddSheet(String), Rename(usize, String), DropSheet(usize), /** From one position to another. */ Move(usize, usize) }

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Filter {
    /// The whole list, with its headings in the first row.
    pub rect: Rect,
    /// For each column, the texts whose rows are hidden.
    pub excluded: BTreeMap<u32, BTreeSet<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartKind { #[default] Column, Bar, Line, Area, Pie, Doughnut, Scatter, Combo }
/// How one series of a combined chart is drawn: as columns, a line or an area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part { pub kind: ChartKind, #[serde(default)] pub stacked: bool, /** Measured on the axis at the right. */ #[serde(default)] pub second: bool }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chart {
    pub kind: ChartKind,
    pub title: String,
    /// The cells it draws, on the same sheet.
    pub data: Rect,
    /// The cell its corner sits on, the offset within that cell, and its size in pixels.
    pub r: u32, pub c: u32, pub dx: u32, pub dy: u32, pub w: u32, pub h: u32,
    #[serde(default)] pub stacked: bool,
    /// Stacked up to 100%.
    #[serde(default)] pub percent: bool,
    /// For a combined chart, one for each series.
    #[serde(default)] pub parts: Vec<Part>,
    #[serde(default)] pub x_title: String,
    #[serde(default)] pub y_title: String,
    /// The title of the axis at the right.
    #[serde(default)] pub y2_title: String,
    /// right, bottom, top, left or none; empty means Gridwell chooses.
    #[serde(default)] pub legend: String,
    /// Shows each value next to its point.
    #[serde(default)] pub labels: bool,
    /// The points of a scatter chart stand at 1, 2, 3 because it has no column for them.
    #[serde(default)] pub numbered: bool,
    /// Only these series have labels; empty means all.
    #[serde(default)] pub labelled: BTreeSet<u32>,
    #[serde(default)] pub label: Labels,
    /// Colours that are not Gridwell's own, by series; by slice in a pie or doughnut.
    #[serde(default, deserialize_with = "numbered_keys")] pub colors: BTreeMap<u32, String>,
    #[serde(default)] pub trends: Vec<Trend>,
    #[serde(default)] pub x_axis: Axis, #[serde(default)] pub y_axis: Axis, #[serde(default)] pub y2_axis: Axis,
    /// Points on lines, and lines drawn as curves.
    #[serde(default)] pub markers: bool, #[serde(default)] pub smooth: bool,
    /// The space between columns, as a part of their width in percent; None is 80.
    #[serde(default)] pub gap: Option<u32>,
    /// The colour behind the chart when it is not white.
    #[serde(default)] pub back: Option<String>,
    #[serde(skip)] pub from: crate::drawing::Source,
}
/// Tagged enums hand on the keys of a map as text.
fn numbered_keys<'a, D: serde::Deserializer<'a>>(d: D) -> Result<BTreeMap<u32, String>, D::Error> {
    BTreeMap::<String, String>::deserialize(d)?.into_iter().map(|(k, v)| k.parse().map(|k| (k, v)).map_err(serde::de::Error::custom)).collect()
}
/// What data labels say and where they stand. With nothing chosen they show the value, or the share in a pie.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Labels { pub value: bool, pub percent: bool, pub name: bool, pub series: bool, /** Excel's word, such as outEnd; empty is automatic. */ pub place: String, pub num: Option<String> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Axis { pub min: Option<f64>, pub max: Option<f64>, pub step: Option<f64>, pub log: bool, /** In reverse order. */ pub back: bool, pub hide: bool, pub num: Option<String>, /** None is as usual: lines for the values, none for the labels. */ pub grid: Option<bool>, pub fine: bool }
/// Excel's kinds: linear, exp, log, power, poly and movingAvg. `order` is that of poly, or the period.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trend { pub series: u32, pub kind: String, pub order: u32, pub equation: bool, pub r2: bool, pub ahead: f64 }

#[derive(Serialize, Debug, PartialEq)]
pub struct Series { /** Its place in the cells; hidden ones are left out. */ pub at: u32, #[serde(skip_serializing_if = "Option::is_none")] pub part: Option<Part>, pub name: String, pub values: Vec<Option<f64>>, pub texts: Vec<String> }
#[derive(Serialize, Debug, PartialEq)]
pub struct ChartData { pub labels: Vec<String>, pub series: Vec<Series>, /** Where the points of a scatter chart stand; empty in others. */ #[serde(skip_serializing_if = "Vec::is_empty")] pub xs: Vec<Option<f64>>, /** The number format of the cells. */ #[serde(skip_serializing_if = "Option::is_none")] pub num: Option<String> }

impl Chart {
    pub(crate) fn part(&self, i: usize) -> Option<Part> { self.parts.get(i).or(self.parts.last()).copied() }
}

/// How a block of cells is read as a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout { pub by_row: bool, pub names: bool, pub labels: bool }

pub(crate) fn shift_rect(sh: &Shift, r: Rect) -> Option<Rect> {
    if !covered(sh, r) { return Some(r); }
    if sh.rows { sh.span(r.r0, r.r1).map(|(r0, r1)| Rect { r0, r1, ..r }) } else { sh.span(r.c0, r.c1).map(|(c0, c1)| Rect { c0, c1, ..r }) }
}

pub(crate) fn covered(sh: &Shift, r: Rect) -> bool { if sh.rows { sh.covers(r.c0, r.c1) } else { sh.covers(r.r0, r.r1) } }
/// The same for an area that may be cut, when only some of its columns (or rows) move.
pub(crate) fn shift_area(sh: &Shift, r: Rect) -> Vec<Rect> {
    let (lo, hi) = sh.band;
    let (a, b, end) = if sh.rows { (r.c0, r.c1, r.r1) } else { (r.r0, r.r1, r.c1) };
    if covered(sh, r) || b < lo || a > hi || end < sh.at { return shift_rect(sh, r).into_iter().collect(); }
    let part = |x: u32, y: u32| if sh.rows { Rect { c0: x, c1: y, ..r } } else { Rect { r0: x, r1: y, ..r } };
    let mut out: Vec<Rect> = shift_rect(sh, part(a.max(lo), b.min(hi))).into_iter().collect();
    if a < lo { out.push(part(a, lo - 1)); }
    if b > hi { out.push(part(hi + 1, b)); }
    out
}

impl Workbook {
    // ---- Rows and columns ----

    /// Inserts empty cells in the place of these, or deletes them. The rest of their columns moves down or up, or of their rows to the side.
    pub(crate) fn slide_cells(&mut self, sheet: usize, a: Rect, rows: bool, delete: bool) -> Result<Rect, String> {
        self.check_sheet(sheet)?;
        a.check()?;
        let (at, n, mut band, max, full) = if rows { (a.r0, a.rows(), (a.c0, a.c1), MAX_ROWS, a.cols() == MAX_COLS) } else { (a.c0, a.cols(), (a.r0, a.r1), MAX_COLS, a.rows() == MAX_ROWS) };
        if full { return if delete { self.delete(sheet, rows, at, n) } else { self.insert(sheet, rows, at, n) }.map(|()| a); }
        let s = &self.sheets[sheet];
        // Inside a table whole rows or columns of it move.
        if let Some(l) = s.lists.iter().map(|l| l.rect).find(|l| if rows { l.r0 < a.r0 && a.r1 <= l.r1 && l.c0 <= a.c0 && a.c1 <= l.c1 } else { l.r0 <= a.r0 && a.r1 <= l.r1 && l.c0 <= a.c0 && a.c1 <= l.c1 }) { band = if rows { (l.c0, l.c1) } else { (l.r0, l.r1) }; }
        let sh = Shift { rows, at, n, delete, band };
        let moving = if rows { Rect { r0: at, r1: MAX_ROWS - 1, c0: band.0, c1: band.1 } } else { Rect { r0: band.0, r1: band.1, c0: at, c1: MAX_COLS - 1 } };
        let cut = |x: Rect| crate::lists::meets(x, moving) && !covered(&sh, x);
        if s.merges.iter().any(|m| cut(*m)) { return Err("This would cut through a merged cell. Unmerge it first.".into()); }
        if s.lists.iter().any(|l| cut(l.rect)) { return Err("This would move only some of the cells of a table. Select all its columns or rows, or insert whole ones.".into()); }
        if s.pivots.iter().any(|p| cut(p.area())) { return Err("This would move only some of the cells of a PivotTable.".into()); }
        if s.filter.as_ref().is_some_and(|f| rows && !f.excluded.is_empty() && crate::lists::meets(f.rect, moving)) { return Err("Clear the filter first.".into()); }
        let mut last = 0;
        s.each(moving, &mut |r, c, _| last = last.max(1 + if rows { r } else { c }));
        if !delete && last.max(at) + n > max { return Err("There is no room to move the cells.".into()); }
        self.change((sheet, a.r0, a.c0), |wb| { wb.shift(sheet, sh); if !rows { wb.name_headings(sheet); } Ok(()) })?;
        Ok(a)
    }

    /// Inserts `n` empty rows (or columns) before `at`.
    pub fn insert(&mut self, sheet: usize, rows: bool, at: u32, n: u32) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let (max, what) = if rows { (MAX_ROWS, "rows") } else { (MAX_COLS, "columns") };
        let used = self.sheets[sheet].used().map_or(0, |u| 1 + if rows { u.r1 } else { u.c1 });
        if n == 0 || at >= max || n > max || used.max(at) + n > max { return Err(format!("There is no room for that many {what}.")); }
        let key = if rows { (sheet, at, 0) } else { (sheet, 0, at) };
        self.change(key, |wb| { wb.shift(sheet, Shift { rows, at, n, delete: false, band: ALL }); if !rows { wb.name_headings(sheet); } Ok(()) })
    }

    /// Deletes rows or columns. In a filtered list only the rows that can be seen are deleted.
    pub fn delete(&mut self, sheet: usize, rows: bool, at: u32, n: u32) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let max = if rows { MAX_ROWS } else { MAX_COLS };
        if n == 0 || at >= max || n > max - at { return Err("That is outside the sheet.".into()); }
        if n == max { return Err("A sheet needs at least one row and one column.".into()); }
        let key = if rows { (sheet, at, 0) } else { (sheet, 0, at) };
        self.change(key, |wb| {
            let mut end = at + n;
            if rows && wb.sheets[sheet].filter.is_some() {
                let hidden: Vec<u32> = wb.sheets[sheet].hidden.range(at..end).copied().collect();
                for h in hidden.into_iter().rev() {
                    if h + 1 < end { wb.shift(sheet, Shift { rows, at: h + 1, n: end - h - 1, delete: true, band: ALL }); }
                    end = h;
                }
            }
            if end > at { wb.shift(sheet, Shift { rows, at, n: end - at, delete: true, band: ALL }); }
            Ok(())
        })
    }

    pub(crate) fn shift(&mut self, sheet: usize, sh: Shift) {
        let s = self.sheet_mut(sheet);
        let move_key = |(c, r): (u32, u32)| sh.cell(r, c).map(|(r, c)| (c, r));
        let mut cells: BTreeMap<_, _> = std::mem::take(&mut s.cells).into_iter()
            // What a list filled is worked out again at the new place.
            .map(|(k, v)| (k, if v.spilled.is_some() || v.array.is_some() { v.typed() } else { v })).filter(|(_, v)| !v.is_blank())
            .filter_map(|(k, v)| move_key(k).map(|k| (k, v))).collect();
        if !sh.delete && sh.at > 0 {
            // New rows and columns take the formatting of the one before them, as in Excel.
            let model: Vec<_> = cells.iter().filter(|((c, r), _)| if sh.rows { *r == sh.at - 1 && sh.covers(*c, *c) } else { *c == sh.at - 1 && sh.covers(*r, *r) }).map(|(k, x)| (*k, x.fmt.clone())).collect();
            for ((c, r), fmt) in model {
                let blank = Cell { fmt, ..Cell::default() };
                if blank.is_blank() { continue; }
                for i in 0..sh.n.min(1000) { cells.insert(if sh.rows { (c, sh.at + i) } else { (sh.at + i, r) }, blank.clone()); }
            }
        }
        s.cells = cells;
        if !sh.whole() {} else if sh.rows { s.rows.shift(&sh); } else { s.cols.shift(&sh); }
        if !sh.whole() {} else if sh.rows { s.hidden = s.hidden.iter().filter_map(|r| sh.one(*r)).collect(); }
        else { s.widths = s.widths.iter().filter_map(|(c, w)| sh.one(*c).map(|c| (c, *w))).collect(); }
        if let Some(mut f) = s.filter.take() {
            let was = shift_rect(&sh, f.rect);
            // The filter goes if its heading row is deleted.
            if !sh.rows || !covered(&sh, f.rect) || sh.one(f.rect.r0).is_some() {
                if let Some(rect) = shift_rect(&sh, f.rect) {
                    f.rect = rect;
                    if !sh.rows && covered(&sh, rect) { f.excluded = f.excluded.into_iter().filter_map(|(c, x)| sh.one(c).map(|c| (c, x))).collect(); }
                    s.filter = Some(f);
                }
            }
            if s.filter.is_none() { if let Some(a) = was { s.hidden.retain(|r| *r < a.r0 || *r > a.r1); } }
        }
        s.charts.retain_mut(|ch| {
            if sh.whole() { let to = if sh.rows { &mut ch.r } else { &mut ch.c }; *to = sh.one(*to).unwrap_or(sh.at); }
            let was = ch.data;
            let Some(d) = shift_rect(&sh, was) else { return false };
            ch.data = d;
            if d == was { return true; }
            // Each series keeps its own look; a new one takes that of the one before.
            if !ch.parts.is_empty() && (was.cols() > was.rows()) == sh.rows {
                let ends = |a: Rect| if sh.rows { (a.r0, a.r1) } else { (a.c0, a.c1) };
                let first = (ends(was).1 + 1).saturating_sub(ch.parts.len() as u32);
                let moved: BTreeMap<u32, Part> = ch.parts.iter().enumerate().filter_map(|(k, p)| Some((sh.one(first + k as u32)?, *p))).collect();
                let from = sh.one(first).unwrap_or(sh.at);
                ch.parts = (from..=ends(d).1).map(|at| moved.range(..=at).next_back().or(moved.iter().next()).map_or(Part::default(), |x| *x.1)).collect();
            }
            true
        });
        let tables: Vec<(String, Rect)> = s.lists.iter().map(|l| (l.name.clone(), l.rect)).collect();
        s.lists.retain_mut(|l| crate::tables::move_area(l.rect, &sh).map(|r| l.rect = r).is_some());
        Workbook::shift_extras(s, &sh);
        let name = s.name.clone();
        self.follow_pivots(sheet, &sh);
        self.follow_slicers(&tables, sheet, &sh);
        self.fix_formulas(&name, Fix::Shift(sh));
        self.ops.push(Op::Shift(sheet, sh));
    }

    pub(crate) fn fix_formulas(&mut self, target: &str, how: Fix) {
        for s in 0..self.sheets.len() {
            let home = self.sheets[s].name == target;
            let new: Vec<_> = self.sheets[s].cells.iter().filter(|(_, x)| x.formula.is_some())
                .filter_map(|(k, x)| formula::fix(&x.input[1..], home, target, how).map(|f| (*k, x.with_formula(&f)))).collect();
            if !new.is_empty() { self.sheet_mut(s).cells.extend(new); }
        }
        self.fix_extras(target, how);
    }

    pub fn set_hidden(&mut self, sheet: usize, r0: u32, r1: u32, hide: bool) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if r0 > r1 || r1 >= MAX_ROWS { return Err("That is outside the sheet.".into()); }
        if hide && r1 - r0 >= 100_000 { return Err("Select fewer rows to hide.".into()); }
        self.restyle((sheet, r0, 0), |wb| {
            let h = &mut wb.sheet_mut(sheet).hidden;
            if hide { h.extend(r0..=r1); } else { h.retain(|r| !(r0..=r1).contains(r)); }
            Ok(())
        })
    }

    /// Keeps the first rows and columns in view. Zero for both turns it off.
    pub fn set_freeze(&mut self, sheet: usize, rows: u32, cols: u32) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if rows > 20 || cols > 10 { return Err("Up to 20 rows and 10 columns can be frozen. Select a cell nearer the top left.".into()); }
        self.restyle((sheet, 0, 0), |wb| { wb.sheet_mut(sheet).freeze = (rows, cols); Ok(()) })
    }

    // ---- Sheets ----

    /// Adds an empty sheet and returns its position.
    pub fn add_sheet(&mut self) -> usize {
        let name = (1..).map(|i| format!("Sheet{i}")).find(|n| self.sheet_index(n).is_none()).unwrap();
        let at: Key = (self.sheets.len(), 0, 0);
        let _ = self.change(at, |wb| {
            wb.sheets.push(Arc::new(Sheet::new(&name)));
            wb.ops.push(Op::AddSheet(name));
            Ok(())
        });
        self.sheets.len() - 1
    }

    pub fn rename_sheet(&mut self, sheet: usize, name: &str) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let name = name.trim();
        if name == self.sheets[sheet].name { return Ok(()); }
        if name.is_empty() { return Err("A sheet needs a name.".into()); }
        if name.chars().count() > 31 { return Err("A sheet name can have up to 31 characters.".into()); }
        if name.contains(['\\', '/', '?', '*', '[', ']', ':']) || name.starts_with('\'') || name.ends_with('\'') {
            return Err("A sheet name cannot contain \\ / ? * [ ] : or start or end with an apostrophe.".into());
        }
        if self.sheet_index(name).is_some_and(|i| i != sheet) { return Err("Another sheet already has that name.".into()); }
        self.change((sheet, 0, 0), |wb| {
            let old = wb.sheets[sheet].name.clone();
            wb.fix_formulas(&old, Fix::Rename(name));
            wb.sheet_mut(sheet).name = name.into();
            wb.rename_pivots(&old, name);
            wb.ops.push(Op::Rename(sheet, name.into()));
            Ok(())
        })
    }

    pub fn delete_sheet(&mut self, sheet: usize) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if self.sheets.len() == 1 { return Err("A workbook needs at least one sheet.".into()); }
        self.change((sheet, 0, 0), |wb| {
            let name = wb.sheets.remove(sheet).name.clone();
            wb.drop_slicers();
            wb.fix_formulas(&name, Fix::DropSheet);
            wb.ops.push(Op::DropSheet(sheet));
            Ok(())
        })
    }

    // ---- Charts ----

    /// Adds a chart (`index` None), or replaces one.
    pub fn set_chart(&mut self, sheet: usize, index: Option<usize>, mut chart: Chart) -> Result<(), String> {
        self.check_sheet(sheet)?;
        chart.data.check()?;
        if index.is_none() {
            // One cell means the block around it, and whole columns mean their used part.
            if chart.data.rows() == 1 && chart.data.cols() == 1 { chart.data = self.region(sheet, chart.data.r0, chart.data.c0); }
            if let Some(u) = self.sheets[sheet].used() {
                chart.data.r1 = chart.data.r1.min(u.r1).max(chart.data.r0);
                chart.data.c1 = chart.data.c1.min(u.c1).max(chart.data.c0);
            }
            if self.chart_data(sheet, &chart).series.iter().all(|s| s.values.iter().all(Option::is_none)) {
                return Err("Select some cells with numbers first.".into());
            }
        }
        chart.data.check_size()?;
        self.match_parts(sheet, &mut chart)?;
        self.match_looks(sheet, &mut chart)?;
        if chart.r >= MAX_ROWS || chart.c >= MAX_COLS { return Err("That is outside the sheet.".into()); }
        (chart.w, chart.h) = (chart.w.clamp(240, 1600), chart.h.clamp(160, 1000));
        if index.is_some_and(|i| i >= self.sheets[sheet].charts.len()) { return Err("That chart no longer exists.".into()); }
        self.restyle((sheet, chart.r, chart.c), |wb| {
            let all = &mut wb.sheet_mut(sheet).charts;
            match index { Some(i) => { chart.from = all[i].from; all[i] = chart; } None => all.push(chart) }
            Ok(())
        })
    }

    /// Gives each series of a combined chart its look, and makes other charts plain.
    fn match_parts(&self, sheet: usize, ch: &mut Chart) -> Result<(), String> {
        ch.percent &= ch.stacked;
        if ch.kind != ChartKind::Combo { ch.parts.clear(); ch.y2_title.clear(); return Ok(()); }
        let n = self.series_count(&self.sheets[sheet], ch) as usize;
        if n < 2 { return Err("A combined chart needs at least two series of numbers.".into()); }
        if ch.parts.is_empty() { ch.parts = vec![Part::default(), Part { kind: ChartKind::Line, ..Part::default() }]; }
        // Two looks for more series: the first half takes one, the rest the other.
        if ch.parts.len() == 2 { let p = ch.parts.clone(); ch.parts = (0..n).map(|i| p[usize::from(i >= n.div_ceil(2))]).collect(); }
        let last = ch.parts[ch.parts.len() - 1];
        ch.parts.resize(n, last);
        if ch.parts.iter().any(|p| !matches!(p.kind, ChartKind::Column | ChartKind::Line | ChartKind::Area)) { return Err("A combined chart is made of columns, lines and areas.".into()); }
        // Something has to stand on the first axis.
        if ch.parts.iter().all(|p| p.second) { for p in &mut ch.parts { p.second = false; } }
        for i in 0..n { let p = ch.parts[i]; if let Some(q) = ch.parts[..i].iter().find(|q| q.kind == p.kind && q.second == p.second) { ch.parts[i].stacked = q.stacked; } }
        (ch.stacked, ch.percent) = (false, false);
        if ch.parts.iter().all(|p| p.kind == ch.parts[0].kind && !p.second) { (ch.kind, ch.stacked) = (ch.parts[0].kind, ch.parts[0].stacked); ch.parts.clear(); }
        if !ch.parts.iter().any(|p| p.second) { ch.y2_title.clear(); }
        Ok(())
    }
    /// Checks the options of a chart, and gives new series the next colours of the theme when the others have those.
    fn match_looks(&self, sheet: usize, ch: &mut Chart) -> Result<(), String> {
        let round = matches!(ch.kind, ChartKind::Pie | ChartKind::Doughnut);
        let n = if round { let l = self.layout(&self.sheets[sheet], ch); ((if l.by_row { ch.data.cols() } else { ch.data.rows() }) - u32::from(l.names)).min(200) } else { self.series_count(&self.sheets[sheet], ch) };
        let good = |c: &String| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit());
        if ch.colors.values().chain(&ch.back).any(|c| !good(c)) { return Err("That colour is not valid.".into()); }
        for c in ch.colors.values_mut().chain(&mut ch.back) { c.make_ascii_uppercase(); }
        if ch.colors.contains_key(&0) { for i in 0..n { if !ch.colors.contains_key(&i) { ch.colors.insert(i, self.theme[&format!("accent{}", i % 6 + 1)].clone()); } } }
        ch.colors.retain(|i, c| *i < n && *c != crate::charts::PALETTE[*i as usize % crate::charts::PALETTE.len()]);
        if ch.back.as_deref() == Some("FFFFFF") { ch.back = None; }
        ch.labelled.retain(|i| *i < n && !round);
        if !ch.labels || ch.labelled.len() as u32 == n { ch.labelled.clear(); }
        if !ch.labels { ch.label = Labels::default(); }
        let plain = |ch: &Chart, i: u32| !round && !ch.part(i as usize).map_or(ch.stacked, |p| p.stacked);
        // What the kind of chart has no use for.
        let has = |k: &[ChartKind]| if ch.parts.is_empty() { k.contains(&ch.kind) } else { ch.parts.iter().any(|p| k.contains(&p.kind)) };
        let (bars, lines) = (has(&[ChartKind::Column, ChartKind::Bar]), has(&[ChartKind::Line]));
        if !bars { ch.gap = None; }
        if !lines { (ch.markers, ch.smooth) = (false, false); }
        ch.numbered &= ch.kind == ChartKind::Scatter;
        if round { (ch.x_axis, ch.y_axis) = Default::default(); }
        if ch.kind != ChartKind::Scatter { let a = &mut ch.x_axis; (a.min, a.max, a.step, a.log) = (None, None, None, false); }
        if !ch.parts.iter().any(|p| p.second) { ch.y2_axis = Axis::default(); }
        let keep: Vec<Trend> = ch.trends.iter().filter(|t| t.series < n && plain(ch, t.series) && ["linear", "exp", "log", "power", "poly", "movingAvg"].contains(&t.kind.as_str())).cloned().collect();
        ch.trends = keep;
        ch.trends.sort_by_key(|t| t.series);
        for t in &mut ch.trends { t.order = t.order.clamp(2, if t.kind == "poly" { 6 } else { 255 }); if t.kind == "movingAvg" { (t.equation, t.r2, t.ahead) = (false, false, 0.0); } }
        for a in [&ch.x_axis, &ch.y_axis, &ch.y2_axis] {
            if a.min.zip(a.max).is_some_and(|(a, b)| a >= b) { return Err("The lowest value of an axis must be below the highest.".into()); }
            if a.step.is_some_and(|s| s <= 0.0) { return Err("The distance between the values of an axis must be more than zero.".into()); }
            if a.log && a.min.is_some_and(|m| m <= 0.0) { return Err("A logarithmic axis starts above zero.".into()); }
        }
        Ok(())
    }
    fn series_count(&self, s: &Sheet, ch: &Chart) -> u32 { let (l, d) = (self.layout(s, ch), ch.data); (if l.by_row { d.rows() } else { d.cols() }) - u32::from(l.labels) }

    pub fn delete_chart(&mut self, sheet: usize, index: usize) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let Some(ch) = self.sheets[sheet].charts.get(index) else { return Err("That chart no longer exists.".into()) };
        self.restyle((sheet, ch.r, ch.c), |wb| { wb.sheet_mut(sheet).charts.remove(index); Ok(()) })
    }

    pub(crate) fn layout(&self, s: &Sheet, ch: &Chart) -> Layout {
        let d = ch.data;
        let by_row = d.cols() > d.rows();
        // Positions along the data (i) and across the series (j), whichever way the block lies.
        let at = |i: u32, j: u32| s.cells.get(&if by_row { (d.c0 + i, d.r0 + j) } else { (d.c0 + j, d.r0 + i) });
        let (len, count) = if by_row { (d.cols(), d.rows()) } else { (d.rows(), d.cols()) };
        let empty = |i, j| at(i, j).is_none_or(|x| x.value == Value::Empty);
        let text = |i, j| at(i, j).is_some_and(|x| matches!(x.value, Value::Text(_)));
        let date = |i, j| at(i, j).is_some_and(|x| x.fmt.is_date());
        let corner = len > 1 && count > 1 && empty(0, 0);
        // A column has a heading when text stands above something that is not text, or when a year stands
        // above ordinary numbers. Text above text says nothing: it may be the first label of a plain list.
        let year = |i, j| at(i, j).is_some_and(|x| x.formula.is_none() && matches!(x.value, Value::Num(n) if n.fract() == 0.0 && (1900.0..=2100.0).contains(&n)));
        let heading = |j: u32| (1..len.min(50)).any(|i| !text(i, j) && !empty(i, j)) && (text(0, j) || count > 1 && text(0, 0) && year(0, j) && !(1..len.min(50)).any(|i| year(i, j)));
        let names = len > 1 && (corner || (0..count).any(heading));

        let labels = count > 1 && if ch.kind == ChartKind::Scatter { !ch.numbered } else { corner || (u32::from(names)..len.min(200)).any(|i| text(i, 0) || date(i, 0)) };
        Layout { by_row, names, labels }
    }

    pub fn chart_data(&self, sheet: usize, ch: &Chart) -> ChartData {
        let (s, d) = (&self.sheets[sheet], ch.data);
        let l = self.layout(s, ch);
        let key = |i: u32, j: u32| if l.by_row { (sheet, d.r0 + j, d.c0 + i) } else { (sheet, d.r0 + i, d.c0 + j) };
        let (len, count) = if l.by_row { (d.cols(), d.rows()) } else { (d.rows(), d.cols()) };
        // Hidden rows are left out, so a chart follows the filter.
        let points: Vec<u32> = (u32::from(l.names)..len).filter(|i| l.by_row || !s.hidden.contains(&(d.r0 + i))).take(2000).collect();
        let first = u32::from(l.labels);
        let first_of = |f: crate::value::Format| Some(crate::xlsx::write_code(&f)).filter(|c| c != "General");
        ChartData {
            num: points.iter().map(|i| key(*i, first)).find(|k| matches!(self.value(*k), Value::Num(_))).and_then(|k| first_of(self.format(k))),
            xs: if ch.kind == ChartKind::Scatter { points.iter().map(|i| match self.value(key(*i, 0)) { Value::Num(x) if l.labels => Some(*x), _ => None }).collect() } else { vec![] },
            labels: points.iter().enumerate().map(|(n, i)| if l.labels { self.display(key(*i, 0)) } else { (n + 1).to_string() }).collect(),
            series: (first..count).filter(|j| !l.by_row || !s.hidden.contains(&(d.r0 + j))).take(50).map(|j| Series {
                at: j - first, part: ch.part((j - first) as usize),
                name: if l.names { self.display(key(0, j)) } else { format!("Series {}", j - first + 1) },
                values: points.iter().map(|i| match self.value(key(*i, j)) { Value::Num(n) => Some(*n), _ => None }).collect(),
                texts: points.iter().map(|i| self.display(key(*i, j))).collect(),
            }).collect(),
        }
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct ChartView { pub chart: Chart, pub data: ChartData }
/// Everything about a sheet except its cells.
#[derive(Serialize)]
pub struct SheetInfo {
    /// The ten colours of the theme, as Excel's palette shows them.
    pub theme: Vec<String>,
    pub col: f64, pub row: f64, pub widths: BTreeMap<u32, f64>, pub hidden: Vec<u32>, pub freeze: (u32, u32),
    pub filter: Option<Filter>, pub charts: Vec<ChartView>, pub sparks: Vec<crate::spark::Sparks>, pub slicers: Vec<crate::slicers::SlicerView>,
    pub heights: BTreeMap<u32, f64>, pub hidden_cols: BTreeSet<u32>, pub rows: crate::outline::Outline, pub cols: crate::outline::Outline, pub merges: Vec<Rect>,
    pub tab: Option<String>, pub conds: Vec<crate::extras::Cond>, pub checks: Vec<crate::extras::Check>,
    pub notes: Vec<(u32, u32, String)>, pub links: Vec<(u32, u32, String)>,
    pub page: crate::extras::Page, pub pictures: Vec<crate::extras::Picture>, pub shapes: Vec<crate::shapes::Shape>, pub protected: bool, pub guard: crate::protect::Guard, /** The sheets cannot be rearranged. */ pub shut: bool, pub no_grid: bool, pub no_heads: bool, pub used: (u32, u32), pub lists: Vec<crate::lists::List>, pub pivots: Vec<crate::pivot::PivotView>, /** The formulas here are a summary that older versions of Gridwell made. */ pub summary: bool,
}
impl Workbook {
    pub fn sheet_info(&self, sheet: usize) -> SheetInfo {
        let s = &self.sheets[sheet.min(self.sheets.len() - 1)];
        let used = s.sparks.iter().flat_map(|g| g.cells.keys()).fold(self.extent(sheet), |u, k| (u.0.max(k.1), u.1.max(k.0)));
        SheetInfo {
            theme: ["lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"].map(|n| format!("#{}", self.theme[n].to_lowercase())).to_vec(),
            sparks: s.sparks.clone(), used, slicers: self.slicer_views(sheet.min(self.sheets.len() - 1)),
            col: s.col, row: s.row, widths: s.widths.clone(), hidden: s.hidden.iter().copied().collect(), freeze: s.freeze, filter: s.filter.clone(),
            charts: s.charts.iter().map(|c| ChartView { chart: c.clone(), data: self.chart_data(sheet, c) }).collect(),
            heights: s.heights.clone(), hidden_cols: s.hidden_cols.clone(), rows: s.rows.clone(), cols: s.cols.clone(), merges: s.merges.clone(), tab: s.tab.clone(), conds: s.conds.clone(), checks: s.checks.clone(),
            notes: s.notes.iter().map(|(k, t)| (k.1, k.0, t.clone())).collect(), links: s.links.iter().map(|(k, t)| (k.1, k.0, t.clone())).collect(),
            page: s.page.clone(), pictures: s.pictures.clone(), shapes: s.shapes.clone(), protected: s.protected, guard: s.guard.clone(), shut: self.shut.is_some(), no_grid: s.no_grid, no_heads: s.no_heads, lists: s.lists.clone(), pivots: self.pivot_views(sheet.min(self.sheets.len() - 1)), summary: self.old_summary(sheet.min(self.sheets.len() - 1)).is_some(),
        }
    }
}
