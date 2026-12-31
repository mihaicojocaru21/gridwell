//! Sheets of cells, automatic recalculation, undo, and copying.
use crate::formula::{self, Expr};
use crate::value::{self, Align, ErrorKind, Format, NumFmt, Value};
use serde::{Deserialize, Serialize};
use crate::extras::{Check, Cond, Name, Page, Picture};
use crate::structure::{Chart, Filter, Op};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const MAX_ROWS: u32 = 1_048_576;
pub const MAX_COLS: u32 = 16_384;
/// The most cells one format, fill or paste may touch.
const MAX_EDIT: u64 = 2_000_000;
/// From here on everything is calculated again instead of only what depends on the changes.
pub(crate) const MANY: usize = 20_000;
const MAX_UNDO: usize = 200;

/// Sheet, row, column; all counted from 0.
pub type Key = (usize, u32, u32);
/// A quick hash for cell positions; the standard one resists attacks that do not matter here and is slower.
#[derive(Clone, Copy, Default)]
pub struct Quick(u64);
impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 { self.0 ^ (self.0 >> 29) }
    fn write(&mut self, b: &[u8]) { for x in b { self.write_u64((*x).into()); } }
    fn write_u64(&mut self, x: u64) { self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95); }
    fn write_u32(&mut self, x: u32) { self.write_u64(x.into()); }
    fn write_usize(&mut self, x: usize) { self.write_u64(x as u64); }
}
pub type Hasher = std::hash::BuildHasherDefault<Quick>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect { pub r0: u32, pub c0: u32, pub r1: u32, pub c1: u32 }
impl Rect {
    pub(crate) fn rows(&self) -> u32 { self.r1 - self.r0 + 1 }
    pub(crate) fn cols(&self) -> u32 { self.c1 - self.c0 + 1 }
    pub(crate) fn contains(&self, r: u32, c: u32) -> bool { (self.r0..=self.r1).contains(&r) && (self.c0..=self.c1).contains(&c) }
    pub(crate) fn keys(self, sheet: usize) -> impl Iterator<Item = Key> {
        (self.r0..=self.r1).flat_map(move |r| (self.c0..=self.c1).map(move |c| (sheet, r, c)))
    }
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.r0 > self.r1 || self.c0 > self.c1 || self.r1 >= MAX_ROWS || self.c1 >= MAX_COLS {
            Err("That is outside the sheet.".into())
        } else { Ok(()) }
    }
    pub(crate) fn check_size(&self) -> Result<(), String> {
        self.check()?;
        if u64::from(self.rows()) * u64::from(self.cols()) > MAX_EDIT {
            Err("That selection is too large. Select up to 2 million cells.".into())
        } else { Ok(()) }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Cell {
    /// What the user typed, and sees again when editing.
    pub input: String,
    pub formula: Option<Arc<Expr>>,
    pub value: Value,
    pub fmt: Format,
    /// For a formula that gives a list: how many rows and columns it fills.
    pub array: Option<(u32, u32)>,
    /// For a cell filled by such a formula: the column and row of that formula.
    pub spilled: Option<(u32, u32)>,
}
impl Cell {
    /// Never fails: a formula that cannot be read is kept and shows #NAME?.
    pub fn from_input(input: &str, fmt: Format) -> Self {
        match input.strip_prefix('=').filter(|f| !f.trim().is_empty()) {
            Some(f) => Cell {
                input: input.into(),
                formula: Some(Arc::new(formula::parse(f).unwrap_or(Expr::Err(ErrorKind::Name)))),
                value: Value::Empty,
                fmt, array: None, spilled: None,
            },
            None => {
                let (value, num, code) = value::parse_literal(input);
                let mut fmt = fmt;
                if fmt.num == NumFmt::General && num != NumFmt::General {
                    fmt.num = num;
                    if num == NumFmt::Percent && input.contains('.') { fmt.decimals = Some(2); }
                    if num == NumFmt::Currency { fmt.symbol = value::typed_symbol(input); }
                    fmt.code = code.map(String::from);
                }
                let input = value::literal_input(&value, &fmt);
                Cell { input, value, fmt, ..Cell::default() }
            }
        }
    }
    /// The same cell with another formula text.
    pub fn with_formula(&self, f: &str) -> Self { Cell::from_input(&format!("={f}"), self.fmt.clone()) }
    pub fn is_blank(&self) -> bool { self.input.is_empty() && self.spilled.is_none() && self.fmt == Format::default() }
}

#[derive(Clone)]
pub(crate) struct Sheet {
    pub name: String,
    /// Keyed by (column, row) so that walking down a column is fast.
    pub cells: BTreeMap<(u32, u32), Cell>,
    pub widths: BTreeMap<u32, f64>,
    /// Rows hidden by hand or by the filter.
    pub hidden: BTreeSet<u32>,
    /// How many rows and columns stay in view while scrolling.
    pub freeze: (u32, u32),
    pub filter: Option<Filter>,
    pub charts: Vec<Chart>,
    pub sparks: Vec<crate::spark::Sparks>,
    pub slicers: Vec<crate::slicers::Slicer>,
    pub pivots: Vec<crate::pivot::Pivot>,
    pub heights: BTreeMap<u32, f64>,
    pub hidden_cols: BTreeSet<u32>,
    pub rows: crate::outline::Outline, pub cols: crate::outline::Outline,
    pub merges: Vec<Rect>,
    /// The colour of the tab.
    pub tab: Option<String>,
    /// The whole sheet is hidden.
    pub concealed: bool,
    pub conds: Vec<Cond>,
    pub checks: Vec<Check>,
    /// Notes and links, by (column, row) as the cells are.
    pub notes: BTreeMap<(u32, u32), String>,
    pub links: BTreeMap<(u32, u32), String>,
    pub page: Page,
    pub pictures: Vec<Picture>,
    pub shapes: Vec<crate::shapes::Shape>,
    pub protected: bool, pub guard: crate::protect::Guard,
    pub no_grid: bool,
    /// The letters and numbers of columns and rows are hidden.
    pub no_heads: bool,
    pub lists: Vec<crate::lists::List>,
    /// The usual width and height of columns and rows, in pixels.
    pub col: f64, pub row: f64,
}
impl Sheet {
    pub fn new(name: &str) -> Self {
        Sheet { name: name.into(), lists: vec![], sparks: vec![], slicers: vec![], pivots: vec![], col: 100.0, row: 20.0, cells: BTreeMap::new(), widths: BTreeMap::new(), hidden: BTreeSet::new(), freeze: (0, 0), filter: None, charts: vec![], heights: BTreeMap::new(), hidden_cols: BTreeSet::new(), rows: Default::default(), cols: Default::default(), merges: vec![], tab: None, concealed: false, conds: vec![], checks: vec![], notes: BTreeMap::new(), links: BTreeMap::new(), page: Page::default(), pictures: vec![], shapes: vec![], protected: false, guard: Default::default(), no_grid: false, no_heads: false }
    }

    /// Visits existing cells inside an area, skipping empty columns.
    pub fn each<'a>(&'a self, a: Rect, f: &mut impl FnMut(u32, u32, &'a Cell)) {
        let mut c = a.c0;
        while c <= a.c1 {
            let Some((&(next, _), _)) = self.cells.range((c, 0)..).next() else { return };
            if next > a.c1 { return; }
            for (&(c, r), cell) in self.cells.range((next, a.r0)..=(next, a.r1)) { f(r, c, cell); }
            c = next + 1;
        }
    }
    pub fn used(&self) -> Option<Rect> {
        let c1 = self.cells.keys().next_back()?.0;
        let r1 = self.cells.keys().map(|k| k.1).max()?;
        Some(Rect { r0: 0, c0: 0, r1, c1 })
    }
}

enum Edit {
    /// Cells with their contents before and after.
    Cells(Vec<(Key, Option<Cell>, Option<Cell>)>),
    /// Everything as it was on the other side of the change. Sheets are shared, not copied.
    Whole(Snapshot, Key),
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Calc { All, Shown }
struct Change { edit: Edit, before: u64, after: u64, calc: Calc }
struct Snapshot { sheets: Vec<Arc<Sheet>>, ops: Vec<Op>, names: Vec<Name>, shut: Option<crate::protect::Secret> }

pub struct Workbook {
    pub(crate) sheets: Vec<Arc<Sheet>>,
    undo: Vec<Change>,
    redo: Vec<Change>,
    /// Identifies the current contents, so undoing back to the saved state is not "unsaved".
    state: u64,
    pub(crate) next_state: u64,
    saved_state: u64,
    /// The Excel file as it was opened. It never changes: saving replays `ops` on a copy of it and
    /// then writes what differs, so parts Gridwell does not understand are kept.
    pub(crate) base: Option<umya_spreadsheet::Workbook>,
    /// The parts of that file, for what the library does not keep.
    pub(crate) origin: Option<Arc<crate::carry::Origin>>,
    /// Rows, columns and sheets added or removed since `base`, in order.
    pub(crate) ops: Vec<Op>,
    pub(crate) names: Vec<Name>,
    /// Set when the sheets of the workbook cannot be rearranged, with its password if any.
    pub(crate) shut: Option<crate::protect::Secret>,
    /// The colours of the theme by their short names.
    pub(crate) theme: Arc<BTreeMap<String, String>>,
    pub(crate) graph: crate::recalc::Graph,
    /// The last used row and column of each sheet.
    pub(crate) extents: Vec<(u32, u32)>,
    /// Changes with every edit; lets facts about rules be kept until then.
    pub(crate) state_id: u64,
    pub(crate) slices: crate::slicers::Kept,
    pub(crate) facts: std::cell::RefCell<(u64, std::collections::HashMap<(usize, usize), Arc<crate::extras::Facts>>)>,
}

#[derive(Serialize)]
pub struct CellView { pub r: u32, pub c: u32, pub text: String, pub input: String, pub kind: &'static str, pub fmt: Format,
    #[serde(skip_serializing_if = "Option::is_none")] pub shown: Option<crate::extras::Shown>,
    /// A colour that the number format asks for, as in [Red].
    #[serde(skip_serializing_if = "Option::is_none")] pub tint: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")] pub spark: Option<crate::spark::Spark>,
    /// Filled by a formula in another cell.
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub spilled: bool }

impl CellView { fn empty(r: u32, c: u32) -> CellView { CellView { r, c, text: String::new(), input: String::new(), kind: "empty", fmt: Format::default(), shown: None, spark: None, tint: None, spilled: false } } }

#[derive(Serialize, Debug, PartialEq)]
pub struct Stats { pub count: u32, pub numbers: u32, pub sum: String, pub average: String, pub min: String, pub max: String }

/// Only the fields present are changed. `null` clears a colour, alignment or decimals.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct FormatPatch {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub align: Option<Option<Align>>,
    pub num: Option<NumFmt>,
    #[serde(deserialize_with = "present")]
    pub decimals: Option<Option<u8>>,
    #[serde(deserialize_with = "present")]
    pub color: Option<Option<String>>,
    #[serde(deserialize_with = "present")]
    pub fill: Option<Option<String>>,
    #[serde(deserialize_with = "present")]
    pub symbol: Option<Option<String>>,
    pub border: Option<Border>,
    pub strike: Option<bool>,
    pub double: Option<bool>, pub script: Option<i8>, pub rotate: Option<i16>, pub shrink: Option<bool>, pub unlocked: Option<bool>, pub veiled: Option<bool>,
    /// Leaves the lines as they are when `all` is set.
    pub no_borders: bool,
    pub wrap: Option<bool>,
    #[serde(deserialize_with = "present")]
    pub valign: Option<Option<value::VAlign>>,
    pub indent: Option<u8>,
    #[serde(deserialize_with = "present")]
    pub font: Option<Option<String>>,
    #[serde(deserialize_with = "present")]
    pub size: Option<Option<u16>>,
    #[serde(deserialize_with = "present")]
    pub code: Option<Option<String>>,
    /// How the lines set by `border` look.
    pub line: Option<value::Line>,
    /// Goes back to the plain format before anything else is set.
    pub reset: bool,
    /// Replaces the whole format, as the format painter does.
    pub all: Option<Format>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Border { None, All, Outline, Inside, /** The lines between rows. */ Horizontal, /** The lines between columns. */ Vertical, Top, Bottom, Left, Right }
fn present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

impl Clip { pub fn is_cut(&self) -> bool { self.cut } }

/// Copied cells, held as they were at the moment of copying.
#[derive(Clone)]
pub struct Clip { pub(crate) sheet: usize, pub(crate) rect: Rect, pub(crate) rows: Vec<u32>, pub(crate) cells: Vec<Option<Cell>>, pub(crate) cut: bool, pub text: String,
    pub(crate) sparks: Vec<(u32, u32, crate::spark::Sparks)>,
    /// How wide the columns were; none for the usual width.
    pub(crate) widths: Vec<Option<f64>> }

impl Default for Workbook { fn default() -> Self { Self::with_sheets(vec![Sheet::new("Sheet1")]) } }

impl Workbook {
    pub(crate) fn with_sheets(sheets: Vec<Sheet>) -> Self { let mut wb = Workbook::unready(sheets); wb.recalc(); wb }
    /// A copy to try things on. It shares the sheets, so it costs little.
    pub(crate) fn twin(&self) -> Self { let mut wb = Workbook::unready(vec![]); wb.sheets = self.sheets.clone(); wb.names = self.names.clone(); wb.shut = self.shut.clone(); wb.theme = self.theme.clone(); wb.extents = self.extents.clone(); wb }
    /// A copy for writing to a file in the background. The opened file itself is copied too, or its other parts would be missing.
    pub fn snapshot(&self) -> Self { let mut wb = self.twin(); wb.base = self.base.clone(); wb.origin = self.origin.clone(); wb.ops = self.ops.clone(); wb.state_id = self.state_id; wb }
    /// Not yet calculated.
    pub(crate) fn unready(sheets: Vec<Sheet>) -> Self {
        Workbook {
            sheets: sheets.into_iter().map(Arc::new).collect(), base: None, origin: None, ops: vec![],
            undo: vec![], redo: vec![], state: 0, next_state: 1, saved_state: 0, names: vec![], shut: None, theme: Arc::new(crate::chartlook::theme(None)), graph: Default::default(), extents: vec![], state_id: 1, facts: Default::default(), slices: Default::default(),
        }
    }

    // ---- Reading ----

    pub fn sheet_names(&self) -> Vec<String> { self.sheets.iter().map(|s| s.name.clone()).collect() }
    pub fn sheet_index(&self, name: &str) -> Option<usize> {
        self.sheets.iter().position(|s| s.name == name)
            .or_else(|| self.sheets.iter().position(|s| s.name.to_lowercase() == name.to_lowercase()))
    }
    pub fn widths(&self, sheet: usize) -> BTreeMap<u32, f64> { self.sheets.get(sheet).map(|s| s.widths.clone()).unwrap_or_default() }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn is_dirty(&self) -> bool { self.state != self.saved_state }
    pub(crate) fn forget_history(&mut self) { self.undo.clear(); self.redo.clear(); self.saved_state = self.state; }
    /// Counts as unsaved until it is saved, as work brought back after a crash does.
    pub fn mark_unsaved(&mut self) { self.saved_state = u64::MAX; }
    /// Changes with every edit.
    pub fn version(&self) -> u64 { self.state_id }
    pub(crate) fn mark_saved(&mut self) { self.saved_state = self.state; }
    pub(crate) fn sheet_mut(&mut self, s: usize) -> &mut Sheet { Arc::make_mut(&mut self.sheets[s]) }

    pub(crate) fn cell(&self, (s, r, c): Key) -> Option<&Cell> { self.sheets.get(s)?.cells.get(&(c, r)) }
    pub fn value(&self, k: Key) -> &Value { self.cell(k).map_or(&Value::Empty, |c| &c.value) }
    pub fn display(&self, k: Key) -> String { self.cell(k).map_or(String::new(), |c| value::display(&c.value, &c.fmt)) }
    pub fn input(&self, k: Key) -> &str { self.cell(k).map_or("", |c| &c.input) }
    pub fn format(&self, k: Key) -> Format { self.cell(k).map(|c| c.fmt.clone()).unwrap_or_default() }

    /// Calls `f` with every filled cell in the area.
    pub(crate) fn for_each_in<'a>(&'a self, sheet: usize, rect: Rect, mut f: impl FnMut((u32, u32), &'a Value)) {
        self.sheets[sheet].each(rect, &mut |r, c, cell| if cell.value != Value::Empty { f((r, c), &cell.value) });
    }

    /// Whether a total of visible rows leaves this row out: always for the filter, and for hidden rows if asked.
    pub(crate) fn row_hidden(&self, s: usize, r: u32, only_filter: bool) -> bool { let x = &self.sheets[s]; x.hidden.contains(&r) && (!only_filter || x.filter.as_ref().is_some_and(|f| r > f.rect.r0 && r <= f.rect.r1)) }

    pub fn view(&self, sheet: usize, rect: Rect) -> Vec<CellView> {
        let mut out = Vec::new();
        let Some(s) = self.sheets.get(sheet) else { return out };
        s.each(rect, &mut |r, c, cell| out.push(CellView {
            r, c,
            text: value::display(&cell.value, &cell.fmt),
            input: cell.input.clone(),
            kind: match cell.value {
                Value::Empty => "empty", Value::Num(_) => "number", Value::Text(_) => "text",
                Value::Bool(_) => "bool", Value::Err(_) => "error",
            },
            fmt: cell.fmt.clone(),
            shown: None, spark: None, spilled: cell.spilled.is_some(),
            tint: cell.fmt.code.as_deref().filter(|_| cell.fmt.num == NumFmt::Custom).and_then(|c| crate::numfmt::apply(c, &cell.value).1),
        }));
        if !s.conds.is_empty() {
            // Rules can colour empty cells too, which are otherwise left out.
            let mut have: BTreeSet<(u32, u32)> = BTreeSet::new();
            for v in &mut out { v.shown = self.shown(sheet, v.r, v.c); have.insert((v.r, v.c)); }
            for a in s.conds.iter().flat_map(|c| &c.areas) {
                let (r0, r1, c0, c1) = (a.r0.max(rect.r0), a.r1.min(rect.r1), a.c0.max(rect.c0), a.c1.min(rect.c1));
                if r0 > r1 || c0 > c1 || u64::from(r1 - r0 + 1) * u64::from(c1 - c0 + 1) > 50_000 { continue; }
                for (_, r, c) in (Rect { r0, c0, r1, c1 }).keys(sheet) {
                    if !have.insert((r, c)) { continue; }
                    if let Some(x) = self.shown(sheet, r, c) { out.push(CellView { shown: Some(x), ..CellView::empty(r, c) }); }
                }
            }
        }
        for ((r, c), spark) in self.sparks_in(sheet, rect) {
            match out.iter_mut().find(|v| (v.r, v.c) == (r, c)) { Some(v) => v.spark = Some(spark), None => out.push(CellView { spark: Some(spark), ..CellView::empty(r, c) }) }
        }
        out
    }

    pub fn stats(&self, sheet: usize, rect: Rect) -> Stats { self.stats_of(sheet, &[rect]) }
    pub fn stats_of(&self, sheet: usize, areas: &[Rect]) -> Stats {
        let (mut count, mut numbers, mut sum) = (0, 0, 0.0);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut like: Option<Format> = None;
        if let Some(s) = self.sheets.get(sheet) {
            // Rows the filter hides are not part of what the user sees selected.
            let skip = |r| s.filter.is_some() && s.hidden.contains(&r);
            for rect in areas { s.each(*rect, &mut |r, _, cell| match cell.value {
                _ if skip(r) => {}
                Value::Empty => {}
                Value::Num(n) => { count += 1; numbers += 1; sum += n; lo = lo.min(n); hi = hi.max(n); if like.is_none() { like = Some(cell.fmt.clone()); } }
                _ => count += 1,
            }); }
        }
        // The totals are written like the first number, so money reads as money.
        let like = like.filter(|f| f.num != NumFmt::General && !f.is_date()).unwrap_or_default();
        let show = |n: f64| if n.is_finite() { value::display(&Value::Num(n), &Format { align: None, ..like.clone() }) } else { String::new() };
        Stats { count, numbers, sum: show(sum), average: show(if numbers > 0 { sum / f64::from(numbers) } else { 0.0 }), min: show(lo), max: show(hi) }
    }

    /// Where Ctrl+arrow lands: the edge of the current block, or the start of the next one.
    pub fn jump(&self, sheet: usize, r: u32, c: u32, dr: i64, dc: i64, rows: u32, cols: u32) -> (u32, u32) {
        let filled = |r: i64, c: i64| !self.input((sheet, r as u32, c as u32)).is_empty();
        let inside = |r: i64, c: i64| r >= 0 && c >= 0 && r < rows.into() && c < cols.into();
        let (mut r, mut c) = (i64::from(r), i64::from(c));
        if (dr, dc) == (0, 0) || !inside(r + dr, c + dc) { return (r as u32, c as u32); }
        let in_block = filled(r, c) && filled(r + dr, c + dc);
        while inside(r + dr, c + dc) {
            if in_block && !filled(r + dr, c + dc) { break; }
            r += dr;
            c += dc;
            if !in_block && filled(r, c) { break; }
        }
        (r as u32, c as u32)
    }

    // ---- Editing ----

    pub(crate) fn put(&mut self, (s, r, c): Key, cell: Option<Cell>) {
        self.relink((s, r, c), false);
        // A formula that filled other cells takes its list with it.
        if let Some(a) = self.spill_of((s, r, c)) {
            let cells = &mut self.sheet_mut(s).cells;
            for (_, i, j) in a.keys(s) { if let Some(x) = cells.get_mut(&(j, i)).filter(|x| x.spilled == Some((c, r))) { x.spilled = None; x.value = Value::Empty; if x.is_blank() { cells.remove(&(j, i)); } } }
            self.unlink_all();
        }
        let cells = &mut self.sheet_mut(s).cells;
        match cell { Some(x) => { cells.insert((c, r), x); } None => { cells.remove(&(c, r)); } }
        self.relink((s, r, c), true);
    }

    fn record(&mut self, edit: Edit, calc: Calc) {
        let before = self.state;
        self.state = self.next_state;
        self.next_state += 1;
        self.undo.push(Change { edit, before, after: self.state, calc });
        if self.undo.len() > MAX_UNDO { self.undo.remove(0); }
        self.redo.clear();
        self.settle(self.undo.len() - 1);
    }
    /// Brings results up to date after the change at this place in the undo list.
    fn settle(&mut self, i: usize) {
        self.state_id += 1;
        match &self.undo[i] {
            Change { edit: Edit::Cells(l), .. } => { let keys: Vec<Key> = l.iter().map(|x| x.0).collect(); self.recalc_cells(&keys); }
            Change { calc: Calc::Shown, .. } => self.recalc_volatile(),
            _ => self.recalc(),
        }
    }

    /// Makes one undoable change to anything: sheets, rows, charts. An error leaves everything as it was.
    pub(crate) fn change<T>(&mut self, at: Key, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> { self.change_with(at, Calc::All, f) }
    /// The same for changes to looks, sizes and hidden rows, which leave the values of cells alone.
    pub(crate) fn restyle<T>(&mut self, at: Key, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> { self.change_with(at, Calc::Shown, f) }
    fn change_with<T>(&mut self, at: Key, calc: Calc, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        let old = Snapshot { sheets: self.sheets.clone(), ops: self.ops.clone(), names: self.names.clone(), shut: self.shut.clone() };
        let moved = |wb: &Self| wb.ops.len() != old.ops.len() || wb.sheets.len() != old.sheets.len();
        match f(self).and_then(|v| self.check_pivots(&old.sheets, moved(self)).map(|()| v)) {
            Ok(v) => { self.record(Edit::Whole(old, at), calc); Ok(v) }
            Err(e) => { (self.sheets, self.ops, self.names, self.shut) = (old.sheets, old.ops, old.names, old.shut); Err(e) }
        }
    }

    /// Runs several changes and keeps them as one step.
    pub(crate) fn as_one<T>(&mut self, at: Key, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> {
        let old = Snapshot { sheets: self.sheets.clone(), ops: self.ops.clone(), names: self.names.clone(), shut: self.shut.clone() };
        let (undo, redo, state) = (std::mem::take(&mut self.undo), std::mem::take(&mut self.redo), self.state);
        let out = f(self);
        self.undo = undo;
        let same = self.state == state && old.ops.len() == self.ops.len() && old.sheets.len() == self.sheets.len() && old.sheets.iter().zip(&self.sheets).all(|(a, b)| Arc::ptr_eq(a, b));
        self.state = state;
        match out {
            Ok(v) => { if same { self.redo = redo; } else { self.record(Edit::Whole(old, at), Calc::All); } Ok(v) }
            Err(e) => { (self.sheets, self.ops, self.names, self.shut) = (old.sheets, old.ops, old.names, old.shut); self.redo = redo; self.unlink_all(); self.recalc(); Err(e) }
        }
    }

    /// Makes one undoable change.
    pub(crate) fn apply(&mut self, edits: Vec<(Key, Option<Cell>)>) -> Result<(), String> {
        self.guard_pivots(&edits)?;
        // So many changes end in a full recalculation, so there is no use in keeping the links up to date.
        if edits.len() > MANY { self.unlink_all(); }
        let mut cells = Vec::new();
        for (k, new) in edits {
            let new = new.map(Cell::typed).filter(|c| !c.is_blank());
            let old = self.cell(k).cloned().map(Cell::typed).filter(|c| !c.is_blank());
            let same = match (&old, &new) {
                (Some(a), Some(b)) => a.input == b.input && a.fmt == b.fmt,
                (None, None) => true,
                _ => false,
            };
            if same { continue; }
            self.put(k, new.clone());
            cells.push((k, old, new));
        }
        if !cells.is_empty() { self.record(Edit::Cells(cells), Calc::All); }
        Ok(())
    }

    /// Applies a change in either direction and returns where it was.
    fn travel(&mut self, ch: &mut Change, back: bool) -> Option<Key> {
        let at = match &mut ch.edit {
            Edit::Cells(cells) => {
                if cells.len() > MANY { self.unlink_all(); }
                // Backwards, so a cell changed twice ends with its oldest contents.
                if back { for (k, old, _) in cells.iter().rev() { self.put(*k, old.clone()); } }
                else { for (k, _, new) in cells.iter() { self.put(*k, new.clone()); } }
                cells.first().map(|c| c.0)
            }
            Edit::Whole(other, at) => {
                std::mem::swap(&mut self.sheets, &mut other.sheets);
                std::mem::swap(&mut self.ops, &mut other.ops);
                std::mem::swap(&mut self.names, &mut other.names);
                std::mem::swap(&mut self.shut, &mut other.shut);
                Some((at.0.min(self.sheets.len() - 1), at.1, at.2))
            }
        };
        self.state = if back { ch.before } else { ch.after };
        at
    }

    /// Undoes one change; returns the sheet and cell it was on.
    pub fn undo(&mut self) -> Option<Key> {
        let mut ch = self.undo.pop()?;
        let at = self.travel(&mut ch, true);
        self.undo.push(ch);
        self.settle(self.undo.len() - 1);
        let ch = self.undo.pop()?;
        self.redo.push(ch);
        at
    }
    pub fn redo(&mut self) -> Option<Key> {
        let mut ch = self.redo.pop()?;
        let at = self.travel(&mut ch, false);
        self.undo.push(ch);
        self.settle(self.undo.len() - 1);
        at
    }

    /// Rows the filter hides are left alone by edits to a selection, since nobody can see them.
    pub(crate) fn filtered_out(&self, sheet: usize, r: u32) -> bool {
        let s = &self.sheets[sheet];
        s.filter.is_some() && s.hidden.contains(&r)
    }

    pub(crate) fn check_sheet(&self, s: usize) -> Result<(), String> {
        if s < self.sheets.len() { Ok(()) } else { Err("That sheet does not exist.".into()) }
    }

    /// Types into a cell. An unreadable formula is refused with a message, and nothing changes.
    pub fn set(&mut self, k: Key, input: &str) -> Result<(), String> {
        self.check_sheet(k.0)?;
        Rect { r0: k.1, c0: k.2, r1: k.1, c1: k.2 }.check()?;
        let input = &self.plain_refs(k, input);
        if let Some(f) = input.strip_prefix('=').filter(|f| !f.trim().is_empty()) { formula::parse(f)?; }
        if !input.is_empty() {
            if let Some(g) = self.growth(k.0, Rect { r0: k.1, c0: k.2, r1: k.1, c1: k.2 }) {
                return self.change(k, |wb| {
                    wb.grow(k.0, g);
                    let cell = wb.entry(k, input);
                    wb.put(k, Some(cell));
                    Ok(())
                });
            }
        }
        let cell = self.entry(k, input);
        if cell.formula.is_some() { if let Some(keys) = self.column_of(k) {
            let edits = keys.into_iter().map(|to| { let text = moved(&cell, (k.1, k.2), (to.1, to.2)).input; (to, Some(self.entry(to, &text))) }).collect();
            self.apply(edits)?;
            return Ok(());
        } }
        self.apply(vec![(k, Some(cell))])
    }
    /// What a typed text makes of a cell.
    pub(crate) fn entry(&self, k: Key, input: &str) -> Cell {
        let mut cell = Cell::from_input(input, self.format(k));
        if let Some(e) = cell.formula.as_ref().filter(|_| cell.fmt.num == NumFmt::General && cell.fmt.decimals.is_none()) {
            let e = e.clone();
            self.adopt(k.0, &e, &mut cell.fmt, 0);
        }
        cell
    }

    /// A new formula is shown like the cells it adds up: dates stay dates and money stays money.
    fn adopt(&self, sheet: usize, e: &Expr, to: &mut Format, depth: u32) {
        if depth > 6 { return; }
        let like = |a: &formula::Area| {
            let s = a.sheet.as_ref().map_or(Some(sheet), |n| self.sheet_index(n))?;
            Some(self.format((s, a.r0, a.c0)))
        };
        let from = match e {
            Expr::Area(a) => like(a),
            Expr::Bin(formula::Op::Add | formula::Op::Sub, a, b) => {
                let (mut x, mut y) = (Format::default(), Format::default());
                self.adopt(sheet, a, &mut x, depth + 1);
                self.adopt(sheet, b, &mut y, depth + 1);
                // One date minus another is a number of days.
                if x.is_date() && y.is_date() { return; }
                Some(if x.num == NumFmt::General { y } else { x })
            }
            Expr::Bin(formula::Op::Mul, a, b) => {
                let (mut x, mut y) = (Format::default(), Format::default());
                self.adopt(sheet, a, &mut x, depth + 1);
                self.adopt(sheet, b, &mut y, depth + 1);
                [x, y].into_iter().find(|f| f.num == NumFmt::Currency)
            }
            Expr::Bin(formula::Op::Div, a, b) => {
                let (mut x, mut y) = (Format::default(), Format::default());
                self.adopt(sheet, a, &mut x, depth + 1);
                self.adopt(sheet, b, &mut y, depth + 1);
                Some(x).filter(|x| x.num == NumFmt::Currency && y.num != NumFmt::Currency)
            }
            Expr::Func(n, args) => match n.as_str() {
                "TODAY" | "DATE" | "EDATE" | "EOMONTH" | "WORKDAY" | "DATEVALUE" => Some(Format { num: NumFmt::Date, ..Format::default() }),
                "NOW" => Some(Format { num: NumFmt::Custom, code: Some("yyyy\\-mm\\-dd hh:mm".into()), ..Format::default() }),
                "TIME" | "TIMEVALUE" => Some(Format { num: NumFmt::Custom, code: Some("hh:mm".into()), ..Format::default() }),
                "SUM" | "AVERAGE" | "MIN" | "MAX" | "MEDIAN" | "SUBTOTAL" | "SUMIF" | "SUMIFS" | "IF" | "ROUND" | "ABS" | "PMT" | "PV" | "FV" => {
                    let pick = match n.as_str() { "SUBTOTAL" | "IF" => args.get(1), "SUMIF" => args.get(2), "PMT" | "PV" | "FV" => args.get(2), _ => args.first() };
                    pick.map(|a| { let mut f = Format::default(); self.adopt(sheet, a, &mut f, depth + 1); f })
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(f) = from { (to.num, to.decimals, to.symbol, to.code) = (f.num, f.decimals, f.symbol, f.code); }
    }

    pub(crate) fn existing(&self, sheet: usize, rect: Rect) -> Vec<Key> {
        let mut keys = Vec::new();
        self.sheets[sheet].each(rect, &mut |r, c, _| keys.push((sheet, r, c)));
        keys
    }

    /// Deletes contents and keeps formatting.
    pub fn clear(&mut self, sheet: usize, rect: Rect) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if self.sheets[sheet].pivots.iter().any(|p| { let a = p.area(); rect.contains(a.r0, a.c0) && rect.contains(a.r1, a.c1) }) {
            return self.as_one((sheet, rect.r0, rect.c0), |wb| { wb.change((sheet, rect.r0, rect.c0), |wb| { wb.clear_pivots(sheet, rect); Ok(()) })?; wb.clear(sheet, rect) });
        }
        let edits = self.existing(sheet, rect).into_iter().filter(|k| !self.filtered_out(sheet, k.1))
            .map(|k| (k, Some(Cell { fmt: self.format(k), ..Cell::default() }))).collect();
        let heads = self.sheets[sheet].lists.iter().any(|l| (rect.r0..=rect.r1).contains(&l.rect.r0) && rect.c0 <= l.rect.c1 && rect.c1 >= l.rect.c0);
        if !heads { return self.apply(edits); }
        self.as_one((sheet, rect.r0, rect.c0), |wb| { wb.apply(edits)?; wb.change((sheet, rect.r0, rect.c0), |wb| { wb.name_headings(sheet); Ok(()) }) })
    }

    /// Limits whole columns and rows to the part in use, plus some room to grow.
    pub(crate) fn practical(&self, sheet: usize, mut rect: Rect) -> Rect {
        let used = self.sheets[sheet].used().unwrap_or(Rect { r0: 0, c0: 0, r1: 0, c1: 0 });
        if rect.r0 == 0 && rect.r1 == MAX_ROWS - 1 { rect.r1 = used.r1.max(999); }
        if rect.c0 == 0 && rect.c1 == MAX_COLS - 1 { rect.c1 = used.c1.max(25); }
        rect
    }

    pub fn set_format(&mut self, sheet: usize, rect: Rect, p: &FormatPatch) -> Result<(), String> {
        self.check_sheet(sheet)?;
        rect.check()?;
        let rect = self.practical(sheet, rect);
        rect.check_size()?;
        let hex = |c: &Option<Option<String>>| c.iter().flatten().all(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()));
        if !hex(&p.color) || !hex(&p.fill) { return Err("That colour is not valid.".into()); }
        if p.symbol.iter().flatten().any(|s| s.is_empty() || s.chars().count() > 5 || s.contains(['"', '\\'])) { return Err("That currency is not valid.".into()); }
        let edits = rect.keys(sheet).filter(|k| !self.filtered_out(sheet, k.1)).map(|k| {
            let mut cell = self.cell(k).cloned().unwrap_or_default();
            let f = &mut cell.fmt;
            if p.reset { *f = Format::default(); }
            if let Some(v) = &p.all { let old = std::mem::replace(f, v.clone()); if p.no_borders { (f.borders, f.lines) = (old.borders, old.lines); } }
            if let Some(v) = p.double { f.double = v; }
            if let Some(v) = p.script { f.script = v.clamp(-1, 1); }
            if let Some(v) = p.rotate { f.rotate = if v == 255 { v } else { v.clamp(-90, 90) }; }
            if let Some(v) = p.shrink { f.shrink = v; }
            if let Some(v) = p.unlocked { f.unlocked = v; }
            if let Some(v) = p.veiled { f.veiled = v; }
            if let Some(v) = p.strike { f.strike = v; }
            if let Some(v) = p.wrap { f.wrap = v; }
            if let Some(v) = p.valign { f.valign = v; }
            if let Some(v) = p.indent { f.indent = v.min(15); if v > 0 && f.align == Some(Align::Center) { f.align = Some(Align::Left); } }
            if let Some(v) = &p.font { f.font = v.clone(); }
            if let Some(v) = p.size { f.size = v.map(|s| s.clamp(10, 4090)); }
            if let Some(v) = p.bold { f.bold = v; }
            if let Some(v) = p.italic { f.italic = v; }
            if let Some(v) = p.underline { f.underline = v; if p.double.is_none() { f.double = false; } }
            if let Some(v) = p.align { f.align = v; }
            if let Some(v) = p.num { f.num = v; f.decimals = None; f.symbol = None; f.code = None; }
            if let Some(v) = &p.code { f.code = v.clone(); if v.is_some() { f.num = NumFmt::Custom; } }
            if let Some(v) = &p.symbol { f.symbol = v.clone(); }
            if let Some(b) = p.border {
                let edge = u8::from(k.1 == rect.r0) | u8::from(k.2 == rect.c1) << 1 | u8::from(k.1 == rect.r1) << 2 | u8::from(k.2 == rect.c0) << 3;
                let set = match b {
                    Border::None => 0, Border::All => 15, Border::Outline => edge, Border::Inside => 15 & !edge,
                    Border::Horizontal => 5 & !edge, Border::Vertical => 10 & !edge,
                    Border::Top => edge & 1, Border::Right => edge & 2, Border::Bottom => edge & 4, Border::Left => edge & 8,
                };
                f.borders = if matches!(b, Border::None) { 0 } else { f.borders | set };
                let line = p.line.clone().unwrap_or_default();
                if f.borders == 0 { f.lines = None; }
                else if f.lines.is_some() || line != value::Line::default() {
                    let l = f.lines.get_or_insert_default();
                    for i in 0..4 { if set >> i & 1 == 1 { l[i] = line.clone(); } }
                }
            }
            if let Some(v) = p.decimals { f.decimals = v.map(|d| d.min(10)); }
            if let Some(v) = &p.color { f.color = v.clone(); }
            if let Some(v) = &p.fill { f.fill = v.clone(); }
            // A date is edited as a date only while it is formatted as one.
            if cell.formula.is_none() { cell.input = if cell.spilled.is_some() { String::new() } else { value::literal_input(&cell.value, &cell.fmt) }; }
            (k, Some(cell))
        }).collect();
        self.apply(edits)
    }

    pub fn set_width(&mut self, sheet: usize, col: u32, px: f64) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if col >= MAX_COLS || !px.is_finite() { return Err("That column does not exist.".into()); }
        self.restyle((sheet, 0, col), |wb| { wb.sheet_mut(sheet).widths.insert(col, px.clamp(24.0, 1200.0)); Ok(()) })
    }

    // ---- Copying ----

    pub fn copy(&self, sheet: usize, rect: Rect, cut: bool) -> Result<Clip, String> { self.copy_areas(sheet, &[rect], cut) }
    /// Copies several areas of the same columns, as after selecting only what can be seen. Their rows end up below each other.
    pub fn copy_areas(&self, sheet: usize, areas: &[Rect], cut: bool) -> Result<Clip, String> {
        self.check_sheet(sheet)?;
        for a in areas { a.check()?; }
        let Some(&first) = areas.first() else { return Err("Select some cells first.".into()) };
        if areas.len() > 1 && (cut || areas.iter().any(|a| (a.c0, a.c1) != (first.c0, first.c1))) { return Err("Only areas with the same columns can be copied together.".into()); }
        let rect = Rect { r0: areas.iter().map(|a| a.r0).min().unwrap_or(0), r1: areas.iter().map(|a| a.r1).max().unwrap_or(0), ..first };
        // Selecting whole columns copies only as far as the sheet is used.
        let mut rect = rect;
        if u64::from(rect.rows()) * u64::from(rect.cols()) > MAX_EDIT {
            if let Some(u) = self.sheets[sheet].used() {
                rect.r1 = rect.r1.min(u.r1).max(rect.r0);
                rect.c1 = rect.c1.min(u.c1).max(rect.c0);
            }
        }
        rect.check_size()?;
        let quote = |s: String| if s.contains(['\t', '\n', '\r', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s };
        // As in Excel, copying a filtered list takes only the rows that can be seen.
        let rows: Vec<u32> = (rect.r0..=rect.r1).filter(|r| cut || !self.filtered_out(sheet, *r) && areas.iter().any(|a| (a.r0..=a.r1).contains(r))).collect();
        if rows.is_empty() { return Err("Every row in that selection is hidden.".into()); }
        let text = rows.iter()
            .map(|r| (rect.c0..=rect.c1).map(|c| quote(self.display((sheet, *r, c)))).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>().join("\r\n");
        let cells = rows.iter().flat_map(|r| (rect.c0..=rect.c1).map(|c| self.cell((sheet, *r, c)).cloned())).collect();
        let widths = (rect.c0..=rect.c1).map(|c| self.sheets[sheet].widths.get(&c).copied()).collect();
        Ok(Clip { sheet, rect, rows, cells, cut, text, sparks: self.lift_sparks(sheet, rect), widths })
    }

    /// Pastes copied cells and returns the area filled. Copied formulas adjust; cut ones move as they are.
    pub fn paste(&mut self, clip: &Clip, sheet: usize, to: Rect) -> Result<Rect, String> {
        self.check_sheet(sheet)?;
        self.check_sheet(clip.sheet).map_err(|_| "The copied cells no longer exist.".to_string())?;
        let (h, w) = (clip.rows.len() as u32, clip.rect.cols());
        // A selection that is a whole multiple of the copied block is filled with repeats of it.
        let times = |sel: u32, size: u32| if !clip.cut && sel % size == 0 { sel } else { size };
        // Pasting onto whole columns or rows starts at their beginning.
        let rows = if to.rows() == MAX_ROWS { h } else { times(to.rows(), h) };
        let cols = if to.cols() == MAX_COLS { w } else { times(to.cols(), w) };
        let dest = Rect { r0: to.r0, c0: to.c0, r1: to.r0 + rows - 1, c1: to.c0 + cols - 1 };
        dest.check_size().map_err(|e| if dest.check().is_err() { "The copied cells do not fit there.".into() } else { e })?;
        let mut edits = Vec::new();
        if clip.cut {
            edits.extend(clip.rect.keys(clip.sheet).map(|k| (k, None)));
        }
        for (s, r, c) in dest.keys(sheet) {
            let (i, j) = ((r - dest.r0) % h, (c - dest.c0) % w);
            let from = (clip.rows[i as usize], clip.rect.c0 + j);
            let cell = clip.cells[(i * w + j) as usize].as_ref();
            edits.push(((s, r, c), cell.map(|x| if clip.cut { x.clone() } else { moved(x, from, (r, c)) })));
        }
        if clip.sparks.is_empty() { self.apply_beside(sheet, dest, edits)?; return Ok(dest); }
        self.as_one((sheet, dest.r0, dest.c0), |wb| { wb.apply_beside(sheet, dest, edits)?; wb.paste_sparks(clip, sheet, dest) })?;
        Ok(dest)
    }
    fn paste_sparks(&mut self, clip: &Clip, sheet: usize, dest: Rect) -> Result<(), String> {
        let (h, w) = (clip.rows.len() as u32, clip.rect.cols());
        let all = clip.sparks.iter().filter_map(|(r, c, g)| Some((clip.rows.iter().position(|x| x == r)? as u32, c - clip.rect.c0, (*r, *c), g)))
            .flat_map(|(i, j, from, g)| (dest.r0 + i..=dest.r1).step_by(h as usize).flat_map(move |r| (dest.c0 + j..=dest.c1).step_by(w as usize).map(move |c| (g.clone(), if clip.cut { (r, c) } else { from }, (r, c))))).collect();
        self.restyle((sheet, dest.r0, dest.c0), |wb| {
            if clip.cut { let _ = wb.clear_sparks(clip.sheet, &[clip.rect], false); }
            wb.lay_sparks(sheet, all, false);
            Ok(())
        })
    }

    /// Pastes part of what was copied: `what` is all, values, formats, formulas, numbers (values with their number format), widths, or plain (all but borders).
    /// `op` is add, sub, mul or div to combine with what is there. Transposing turns rows into columns.
    pub fn paste_special(&mut self, clip: &Clip, sheet: usize, to: Rect, what: &str, op: &str, transpose: bool, skip_blank: bool) -> Result<Rect, String> {
        self.check_sheet(sheet)?;
        let (h, w) = (clip.rows.len() as u32, clip.rect.cols());
        let (th, tw) = if transpose { (w, h) } else { (h, w) };
        let times = |sel: u32, size: u32, max: u32| if sel != max && sel % size == 0 { sel } else { size };
        let dest = Rect { r0: to.r0, c0: to.c0, r1: to.r0 + times(to.rows(), th, MAX_ROWS) - 1, c1: to.c0 + times(to.cols(), tw, MAX_COLS) - 1 };
        dest.check_size().map_err(|e| if dest.check().is_err() { "The copied cells do not fit there.".into() } else { e })?;
        if what == "widths" {
            if clip.widths.is_empty() { return Err("The widths of columns can only be taken from cells copied in Gridwell.".into()); }
            self.restyle((sheet, dest.r0, dest.c0), |wb| { let w = &mut wb.sheet_mut(sheet).widths; for c in dest.c0..=dest.c1 { match clip.widths[(c - dest.c0) as usize % clip.widths.len()] { Some(p) => { w.insert(c, p); } None => { w.remove(&c); } } } Ok(()) })?;
            return Ok(dest);
        }
        let mut edits = Vec::new();
        for k in dest.keys(sheet) {
            let (i, j) = ((k.1 - dest.r0) % th, (k.2 - dest.c0) % tw);
            let (i, j) = if transpose { (j, i) } else { (i, j) };
            let from = (clip.rows[i as usize], clip.rect.c0 + j);
            let src = clip.cells[(i * w + j) as usize].clone().unwrap_or_default();
            if skip_blank && src.value == Value::Empty { continue; }
            let old = self.cell(k).cloned().unwrap_or_default();
            let fixed = || Cell { input: value::literal_input(&src.value, &src.fmt), value: src.value.clone(), ..Cell::default() };
            let mut new = match what {
                "formats" => Cell { fmt: src.fmt.clone(), ..old.clone() },
                "values" => { let mut c = fixed(); c.fmt = old.fmt.clone(); c.input = value::literal_input(&c.value, &c.fmt); c }
                "numbers" => Cell { fmt: Format { num: src.fmt.num, decimals: src.fmt.decimals, symbol: src.fmt.symbol.clone(), code: src.fmt.code.clone(), ..old.fmt.clone() }, ..fixed() },
                "formulas" => Cell { fmt: old.fmt.clone(), ..moved(&src, from, (k.1, k.2)) },
                "plain" => Cell { fmt: Format { borders: old.fmt.borders, lines: old.fmt.lines.clone(), ..src.fmt.clone() }, ..moved(&src, from, (k.1, k.2)) },
                _ => moved(&src, from, (k.1, k.2)),
            };
            let sign = match op { "add" => "+", "sub" => "-", "mul" => "*", "div" => "/", _ => "" };
            if !sign.is_empty() && what != "formats" {
                let text = |c: &Cell| c.input.strip_prefix('=').map(|f| format!("({f})")).unwrap_or_else(|| match &c.value { Value::Num(n) => value::full_number(*n), Value::Empty => "0".into(), _ => String::new() });
                let (a, b) = (text(&old), text(&new));
                if a.is_empty() || b.is_empty() { continue; }
                let whole = old.formula.is_some() || new.formula.is_some();
                let f = format!("={a}{sign}{b}");
                let mut c = Cell::from_input(&f, old.fmt.clone());
                if !whole { if let Some(e) = c.formula.clone() { let v = self.work(k, &e); c = Cell { input: value::literal_input(&v, &old.fmt), value: v, fmt: old.fmt.clone(), ..Cell::default() }; } }
                new = c;
            }
            edits.push((k, Some(new)));
        }
        if what != "all" || transpose || !op.is_empty() || clip.sparks.is_empty() { self.apply(edits)?; return Ok(dest); }
        self.as_one((sheet, dest.r0, dest.c0), |wb| { wb.apply(edits)?; wb.paste_sparks(clip, sheet, dest) })?;
        Ok(dest)
    }

    /// Pastes tab-separated text from another program.
    pub fn paste_text(&mut self, text: &str, sheet: usize, r: u32, c: u32) -> Result<Rect, String> {
        self.check_sheet(sheet)?;
        self.put_table(split_table(text, '\t'), sheet, r, c)
    }
    pub(crate) fn put_table(&mut self, rows: Vec<Vec<String>>, sheet: usize, r: u32, c: u32) -> Result<Rect, String> {
        let w = rows.iter().map(Vec::len).max().unwrap_or(1).max(1) as u32;
        let dest = Rect { r0: r, c0: c, r1: r + (rows.len().max(1) as u32 - 1), c1: c + w - 1 };
        dest.check_size()?;
        let mut edits = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            for (j, field) in row.iter().enumerate() {
                let k = (sheet, r + i as u32, c + j as u32);
                edits.push((k, Some(Cell::from_input(field, self.format(k)))));
            }
        }
        self.apply_beside(sheet, dest, edits)?;
        Ok(dest)
    }

    /// Makes changes that may also make a table larger.
    fn apply_beside(&mut self, s: usize, dest: Rect, edits: Vec<(Key, Option<Cell>)>) -> Result<(), String> {
        match self.growth(s, dest) {
            Some(g) => self.as_one((s, dest.r0, dest.c0), |wb| { wb.apply(edits)?; wb.change((s, dest.r0, dest.c0), |wb| { wb.grow(s, g); Ok(()) }) }),
            None => self.apply(edits)
        }
    }

    /// Repeats the row or column at one edge over the selection: `way` is down, up, right or left.
    pub fn fill(&mut self, sheet: usize, rect: Rect, way: &str) -> Result<(), String> {
        self.check_sheet(sheet)?;
        rect.check()?;
        let rect = self.practical(sheet, rect);
        rect.check_size()?;
        let edits = rect.keys(sheet).filter(|k| !self.filtered_out(sheet, k.1)).filter_map(|(s, r, c)| {
            let from = match way { "up" => (rect.r1, c), "left" => (r, rect.c1), "right" => (r, rect.c0), _ => (rect.r0, c) };
            (from != (r, c)).then(|| ((s, r, c), self.cell((s, from.0, from.1)).map(|x| moved(x, from, (r, c)))))
        }).collect();
        let first = match way { "up" => Rect { r0: rect.r1, ..rect }, "left" => Rect { c0: rect.c1, ..rect }, "right" => Rect { c1: rect.c0, ..rect }, _ => Rect { r1: rect.r0, ..rect } };
        let sparks = self.lift_sparks(sheet, first).into_iter().flat_map(|(r, c, g)| {
            let to: Vec<(u32, u32)> = if matches!(way, "left" | "right") { (rect.c0..=rect.c1).filter(|x| *x != c).map(|c| (r, c)).collect() } else { (rect.r0..=rect.r1).filter(|x| *x != r && !self.filtered_out(sheet, *x)).map(|r| (r, c)).collect() };
            to.into_iter().map(move |t| (g.clone(), (r, c), t))
        }).collect();
        self.apply_filled((sheet, rect.r0, rect.c0), edits, sparks)
    }
    pub(crate) fn apply_filled(&mut self, at: Key, edits: Vec<(Key, Option<Cell>)>, sparks: Vec<(crate::spark::Sparks, (u32, u32), (u32, u32))>) -> Result<(), String> {
        if sparks.is_empty() { return self.apply(edits); }
        self.as_one(at, |wb| { wb.apply(edits)?; wb.restyle(at, |wb| { wb.lay_sparks(at.0, sparks, true); Ok(()) }) })
    }

}

pub(crate) fn moved(cell: &Cell, from: (u32, u32), to: (u32, u32)) -> Cell {
    match (&cell.formula, cell.input.strip_prefix('=')) {
        (Some(_), Some(f)) => {
            cell.with_formula(&formula::shift(f, i64::from(to.0) - i64::from(from.0), i64::from(to.1) - i64::from(from.1)))
        }
        _ => cell.clone(),
    }
}

pub(crate) fn now_serial() -> f64 {
    let now = jiff::Zoned::now();
    let secs = f64::from(now.hour()) * 3600.0 + f64::from(now.minute()) * 60.0 + f64::from(now.second());
    value::date_to_serial(now.year().into(), now.month().into(), now.day().into()) + secs / 86_400.0
}

pub(crate) fn split_table(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut quoted = false;
    let mut it = text.chars().peekable();
    while let Some(ch) = it.next() {
        let field = rows.last_mut().unwrap().last_mut().unwrap();
        match ch {
            '"' if quoted => if it.peek() == Some(&'"') { it.next(); field.push('"'); } else { quoted = false; },
            _ if quoted => field.push(ch),
            '"' if field.is_empty() => quoted = true,
            _ if ch == sep => rows.last_mut().unwrap().push(String::new()),
            '\r' if it.peek() == Some(&'\n') => {}
            '\n' | '\r' => rows.push(vec![String::new()]),
            _ => field.push(ch),
        }
    }
    // A trailing line break ends the last row; it does not start another.
    if rows.len() > 1 && rows.last().is_some_and(|r| r.len() == 1 && r[0].is_empty()) { rows.pop(); }
    rows
}
