//! Tables that know their size: they grow as rows and columns are typed next to them. Also PivotTables that can be refreshed.
use crate::formula::{self, Expr, Fix, Shift, ALL};
use crate::value::{Format, Value};
use crate::workbook::{moved, Cell, Key, Rect, Workbook, MAX_ROWS};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct List {
    pub name: String,
    /// Everything: the headings, the rows and the totals.
    pub rect: Rect,
    pub totals: bool,
    /// The file shows filter buttons in its headings.
    pub buttons: bool,
    /// The name of its style, or empty, and which parts of it are shown.
    pub style: String, pub row_bands: bool, pub col_bands: bool, pub first: bool, pub last: bool,
    /// Its number in the file; 0 for a new one.
    #[serde(skip)] pub(crate) id: u32,
}
impl List {
    /// The last row that is not the totals.
    pub(crate) fn end(&self) -> u32 { self.rect.r1 - u32::from(self.totals && self.rect.r1 > self.rect.r0) }
    /// Whether a filter over this area is the table's.
    pub(crate) fn filtered(&self, f: Rect) -> bool { f.r0 == self.rect.r0 && f.c0 <= self.rect.c1 && f.c1 >= self.rect.c0 }
    pub(crate) fn body(&self) -> Rect { Rect { r1: self.end(), ..self.rect } }
}

pub(crate) const STYLE: &str = "TableStyleMedium2";
#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct ListSet { style: Option<String>, row_bands: Option<bool>, col_bands: Option<bool>, first: Option<bool>, last: Option<bool>, /** Also takes away the colours and lines of its cells. */ clear: bool }

/// Older versions made summaries with formulas, and kept what they were about in hidden names.
const PIVOT: &str = "_gridwell_";

/// Where rows or columns go into a table.
#[derive(Clone, Copy)]
pub(crate) enum Growth { Rows(usize, u32), Cols(usize, u32) }

fn has(a: Rect, r: u32, c: u32) -> bool { a.r0 <= r && r <= a.r1 && a.c0 <= c && c <= a.c1 }
pub(crate) fn meets(a: Rect, b: Rect) -> bool { a.r0 <= b.r1 && b.r0 <= a.r1 && a.c0 <= b.c1 && b.c0 <= a.c1 }

impl Workbook {
    fn list_name(&self) -> String {
        let taken = |n: &str| self.sheets.iter().flat_map(|s| &s.lists).any(|l| l.name.eq_ignore_ascii_case(n)) || self.names.iter().any(|x| x.name.eq_ignore_ascii_case(n));
        (1..).map(|i| format!("Table{i}")).find(|n| !taken(n)).unwrap()
    }
    /// A copied sheet needs its own table names.
    pub(crate) fn rename_lists(&mut self, s: usize) {
        for i in 0..self.sheets[s].lists.len() { let n = self.list_name(); self.sheet_mut(s).lists[i].name = n; }
    }
    pub(crate) fn list_at(&self, s: usize, r: u32, c: u32) -> Option<usize> { self.sheets[s].lists.iter().position(|l| has(l.rect, r, c)) }
    fn empty(&self, a: Rect, s: usize) -> bool { let mut any = false; self.sheets[s].each(a, &mut |_, _, x| any |= x.value != Value::Empty || !x.input.is_empty()); !any }

    /// Makes a table of an area whose first row holds headings. Headings that are missing or repeated get a name, as in Excel.
    pub(crate) fn add_list(&mut self, s: usize, rect: Rect, totals: bool) {
        self.sheet_mut(s).lists.retain(|l| !meets(l.rect, rect));
        let mut seen = std::collections::BTreeSet::new();
        for c in rect.c0..=rect.c1 {
            let was = self.display((s, rect.r0, c));
            let base = if was.trim().is_empty() { format!("Column{}", c - rect.c0 + 1) } else { was.clone() };
            let new = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base}{i}"))).find(|n| !seen.contains(&n.to_lowercase())).unwrap();
            seen.insert(new.to_lowercase());
            let old = self.cell((s, rect.r0, c)).cloned().unwrap_or_default();
            // Headings are text in Excel, also when they look like numbers.
            if new != was || !matches!(old.value, Value::Text(_)) || old.formula.is_some() { self.put((s, rect.r0, c), Some(Cell { input: new.clone(), value: Value::Text(new), fmt: old.fmt, ..Cell::default() })); }
        }
        let name = self.list_name();
        self.sheet_mut(s).lists.push(List { name, rect, totals, buttons: false, style: STYLE.into(), row_bands: true, col_bands: false, first: false, last: false, id: 0 });
    }

    /// Gives headings that are empty a name, as every column of a table needs one.
    pub(crate) fn name_headings(&mut self, s: usize) {
        for i in 0..self.sheets[s].lists.len() {
            let a = self.sheets[s].lists[i].rect;
            for c in a.c0..=a.c1 {
                let mut x = self.cell((s, a.r0, c)).cloned().unwrap_or_default();
                if !x.input.is_empty() { continue; }
                let used: Vec<String> = (a.c0..=a.c1).map(|c| self.display((s, a.r0, c)).to_lowercase()).collect();
                let name = (1..).map(|i| format!("Column{i}")).find(|n| !used.contains(&n.to_lowercase())).unwrap();
                x.value = Value::Text(name.clone()); x.input = name;
                self.put((s, a.r0, c), Some(x));
            }
        }
    }

    /// Whether something entered here makes a table larger.
    pub(crate) fn growth(&self, s: usize, a: Rect) -> Option<Growth> {
        self.sheets[s].lists.iter().enumerate().find_map(|(i, l)| {
            let t = l.rect;
            let g = if !l.totals && a.r0 == t.r1 + 1 && a.c0 >= t.c0 && a.c1 <= t.c1 { (Growth::Rows(i, a.rows()), Rect { r0: a.r0, r1: a.r1, ..t }) }
                else if a.c0 == t.c1 + 1 && a.r0 >= t.r0 && a.r1 <= t.r1 { (Growth::Cols(i, a.cols()), Rect { c0: a.c0, c1: a.c1, ..t }) }
                else { return None };
            // Anything already there belongs to something else.
            (self.empty(g.1, s) && !self.sheets[s].lists.iter().any(|l| meets(l.rect, g.1)) && !self.sheets[s].merges.iter().any(|m| meets(*m, g.1))).then_some(g.0)
        })
    }

    /// Makes a table larger: what refers to all its rows takes in the new ones, and looks and formulas are carried on.
    pub(crate) fn grow(&mut self, s: usize, g: Growth) {
        match g {
            Growth::Rows(i, n) => {
                let l = self.sheets[s].lists[i].clone();
                let (a, end) = (l.rect, l.end());
                if l.totals { self.shift(s, Shift { rows: true, at: end + 1, n, delete: false, band: ALL }); } else { self.sheet_mut(s).lists[i].rect.r1 += n; }
                self.stretch(s, Shift { rows: true, at: end, n, delete: false, band: ALL }, a);
                let filled = |wb: &Self, r: u32| (a.c0..=a.c1).any(|c| wb.format((s, r, c)).fill.is_some());
                // Banded rows take turns.
                let banded = end >= a.r0 + 2 && filled(self, end) != filled(self, end - 1);
                for c in a.c0..=a.c1 {
                    let from = self.cell((s, end, c)).cloned().unwrap_or_default();
                    let above = self.cell((s, end.max(1) - 1, c)).cloned().unwrap_or_default();
                    // One formula all the way down goes on in the new rows.
                    let calc = from.formula.is_some() && end > a.r0 && (end == a.r0 + 1 || above.formula.is_some() && moved(&above, (end - 1, c), (end, c)).input == from.input);
                    for r in end + 1..=end + n {
                        let mut x = self.cell((s, r, c)).cloned().unwrap_or_default();
                        let blank = x.input.is_empty();
                        if end > a.r0 { let fmt = &if banded && (r - end) % 2 == 1 { &above } else { &from }.fmt; if blank || l.totals || x.fmt == Format::default() { x.fmt = fmt.clone(); } }
                        if blank && calc { x = Cell { fmt: x.fmt, ..moved(&from, (end, c), (r, c)) }; }
                        self.put((s, r, c), Some(x).filter(|x| !x.is_blank()));
                    }
                }
            }
            Growth::Cols(i, n) => {
                let l = self.sheets[s].lists[i].clone();
                let a = l.rect;
                self.sheet_mut(s).lists[i].rect.c1 += n;
                if let Some(f) = &mut self.sheet_mut(s).filter { if f.rect.r0 == a.r0 && f.rect.c1 == a.c1 { f.rect.c1 += n; } }
                for r in a.r0..=a.r1 {
                    let fmt = self.format((s, r, a.c1));
                    for c in a.c1 + 1..=a.c1 + n {
                        let mut x = self.cell((s, r, c)).cloned().unwrap_or_default();
                        if x.fmt == Format::default() {
                            // The look, but not how numbers are written: the new column holds something else.
                            x.fmt = Format { num: Default::default(), decimals: None, symbol: None, code: None, ..fmt.clone() };
                        }
                        if r == a.r0 && x.input.is_empty() {
                            let used: Vec<String> = (a.c0..c).map(|c| self.display((s, r, c)).to_lowercase()).collect();
                            let name = (c - a.c0 + 1..).map(|i| format!("Column{i}")).find(|n| !used.contains(&n.to_lowercase())).unwrap();
                            x.value = Value::Text(name.clone()); x.input = name;
                        }
                        self.put((s, r, c), Some(x).filter(|x| !x.is_blank()));
                    }
                }
            }
        }
    }

    /// Ranges that end at the table's last row are made longer: in formulas, names, rules, charts and the filter.
    fn stretch(&mut self, s: usize, by: Shift, a: Rect) {
        let name = self.sheets[s].name.clone();
        self.fix_formulas(&name, Fix::Grow { r0: a.r0, c0: a.c0, c1: a.c1, end: by.at, n: by.n });
        let longer = |x: &mut Rect| if x.r1 == by.at && x.r0 <= a.r0 + 1 && x.r0 >= a.r0 && x.c0 >= a.c0 && x.c1 <= a.c1 { x.r1 += by.n; };
        let x = self.sheet_mut(s);
        for c in &mut x.conds { c.areas.iter_mut().for_each(longer); }
        for c in &mut x.checks { c.areas.iter_mut().for_each(longer); }
        for c in &mut x.charts { longer(&mut c.data); }
        if let Some(f) = &mut x.filter { longer(&mut f.rect); }
    }

    /// The rows of a table column that a new formula fills: all of them, when the column has nothing else.
    pub(crate) fn column_of(&self, k: Key) -> Option<Vec<Key>> {
        let l = &self.sheets[k.0].lists[self.list_at(k.0, k.1, k.2)?];
        let rows = l.rect.r0 + 1..=l.end();
        if !rows.contains(&k.1) || l.end() - l.rect.r0 < 2 { return None; }
        let keys: Vec<Key> = rows.map(|r| (k.0, r, k.2)).collect();
        keys.iter().all(|x| *x == k || self.input(*x).is_empty()).then_some(keys)
    }

    /// Sales[Amount] and the like, written as cells.
    pub(crate) fn plain_refs(&self, k: Key, input: &str) -> String {
        if !input.starts_with('=') || !input.contains('[') { return input.into(); }
        let tables: Vec<_> = self.sheets.iter().flat_map(|s| s.lists.iter().map(|l| crate::tables::Table::new(&l.name, &s.name, l.rect, l.totals, (l.rect.c0..=l.rect.c1).map(|c| s.cells.get(&(c, l.rect.r0)).map(|x| crate::value::display(&x.value, &x.fmt)).unwrap_or_default().to_lowercase()).collect()))).collect();
        format!("={}", crate::tables::expand(&input[1..], &tables, &self.sheets[k.0].name, k.1, k.2))
    }

    fn list(&self, s: usize, i: usize) -> Result<List, String> { self.sheets[s].lists.get(i).cloned().ok_or("That table no longer exists.".into()) }

    /// Adds an empty row at the end of a table, above its totals.
    pub(crate) fn list_row(&mut self, s: usize, i: usize) -> Result<Rect, String> {
        let l = self.list(s, i)?;
        let r = l.end() + 1;
        if r + 1 >= MAX_ROWS { return Err("There is no room for another row.".into()); }
        self.change((s, r, l.rect.c0), |wb| {
            // Something directly below makes room.
            if !l.totals && !wb.empty(Rect { r0: r, r1: r, ..l.rect }, s) { wb.shift(s, Shift { rows: true, at: r, n: 1, delete: false, band: ALL }); }
            wb.grow(s, Growth::Rows(i, 1));
            Ok(Rect { r0: r, c0: l.rect.c0, r1: r, c1: l.rect.c0 })
        })
    }
    pub(crate) fn list_rename(&mut self, s: usize, i: usize, name: &str) -> Result<(), String> {
        let (l, name) = (self.list(s, i)?, name.trim());
        if l.name == name { return Ok(()); }
        let good = name.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') && name.chars().count() < 256;
        if !good || matches!(formula::parse(name), Ok(Expr::Area(_))) { return Err("A table name starts with a letter, has no spaces, and does not look like a cell.".into()); }
        if self.sheets.iter().flat_map(|x| &x.lists).any(|x| x.name.eq_ignore_ascii_case(name) && x.name != l.name) || self.names.iter().any(|x| x.name.eq_ignore_ascii_case(name)) { return Err("That name is already used in this workbook.".into()); }
        self.restyle((s, l.rect.r0, l.rect.c0), |wb| {
            wb.sheet_mut(s).lists[i].name = name.into();
            for k in 0..wb.sheets.len() { if wb.sheets[k].slicers.iter().any(|x| x.table == l.name) { for x in &mut wb.sheet_mut(k).slicers { if x.table == l.name { x.table = name.into(); } } } }
            wb.rename_pivot_table(&l.name, Some(name));
            Ok(())
        })
    }
    pub(crate) fn set_list(&mut self, s: usize, i: usize, set: ListSet) -> Result<(), String> {
        let l = self.list(s, i)?;
        self.restyle((s, l.rect.r0, l.rect.c0), |wb| {
            if set.clear { wb.unpaint(s, l.rect); }
            let x = &mut wb.sheet_mut(s).lists[i];
            if let Some(v) = set.style { x.style = v; }
            for (to, v) in [(&mut x.row_bands, set.row_bands), (&mut x.col_bands, set.col_bands), (&mut x.first, set.first), (&mut x.last, set.last)] { if let Some(v) = v { *to = v; } }
            Ok(())
        })
    }
    fn unpaint(&mut self, s: usize, a: Rect) {
        for k in self.existing(s, a) {
            let mut x = self.cell(k).cloned().unwrap_or_default();
            (x.fmt.fill, x.fmt.color, x.fmt.borders, x.fmt.lines) = (None, None, 0, None);
            if k.1 == a.r0 { x.fmt.bold = false; }
            self.put(k, Some(x).filter(|x| !x.is_blank()));
        }
    }
    /// The cells stay as they are, but are no longer a table.
    pub(crate) fn list_drop(&mut self, s: usize, i: usize) -> Result<(), String> {
        let l = self.list(s, i)?;
        self.restyle((s, l.rect.r0, l.rect.c0), |wb| { wb.rename_pivot_table(&l.name, None); wb.sheet_mut(s).lists.remove(i); wb.drop_slicers(); Ok(()) })
    }
    pub(crate) fn list_totals(&mut self, s: usize, i: usize, on: bool) -> Result<(), String> {
        let l = self.list(s, i)?;
        if l.totals == on { return Ok(()); }
        self.change((s, l.rect.r1, l.rect.c0), |wb| {
            if on {
                let r = l.rect.r1 + 1;
                if r >= MAX_ROWS { return Err("There is no room for the totals.".into()); }
                if !wb.empty(Rect { r0: r, r1: r, ..l.rect }, s) { wb.shift(s, Shift { rows: true, at: r, n: 1, delete: false, band: ALL }); }
                let color = l.style.is_empty().then(|| wb.format((s, l.rect.r0, l.rect.c0)).fill.unwrap_or("808080".into()));
                wb.total_row(s, l.rect, color.as_deref(), true);
                let x = &mut wb.sheet_mut(s).lists[i];
                (x.rect.r1, x.totals) = (r, true);
            } else {
                for c in l.rect.c0..=l.rect.c1 { wb.put((s, l.rect.r1, c), None); }
                let x = &mut wb.sheet_mut(s).lists[i];
                (x.rect.r1, x.totals) = (l.rect.r1 - 1, false);
            }
            Ok(())
        })
    }
    pub(crate) fn list_resize(&mut self, s: usize, i: usize, to: Rect) -> Result<(), String> {
        let l = self.list(s, i)?;
        to.check()?;
        if to.r0 != l.rect.r0 || to.r1 <= to.r0 || to.c1 < l.rect.c0 || to.c0 > l.rect.c1 { return Err("The headings must stay in the same row, and the new area must overlap the table.".into()); }
        if l.totals && to.r1 != l.rect.r1 { return Err("Turn off the total row first, then change the size.".into()); }
        if self.sheets[s].lists.iter().enumerate().any(|(j, x)| j != i && meets(x.rect, to)) { return Err("Another table is in the way.".into()); }
        self.change((s, to.r0, to.c0), |wb| {
            wb.sheet_mut(s).lists.remove(i);
            wb.add_list(s, to, l.totals);
            let x = wb.sheet_mut(s).lists.last_mut().unwrap();
            *x = List { rect: x.rect, id: x.id, ..l.clone() };
            // Columns are counted from another place now.
            let was = l.rect.c0;
            for k in 0..wb.sheets.len() { if wb.sheets[k].slicers.iter().any(|x| x.table == l.name) { wb.sheet_mut(k).slicers.retain_mut(|x| x.table != l.name || (to.c0..=to.c1).contains(&(was + x.col)) && { x.col = was + x.col - to.c0; true }); } }
            Ok(())
        })
    }

    // ---- PivotTables ----

    /// What a summary made by an older version was made from: the area, the columns of rows, columns and values, and how it adds up.
    pub(crate) fn old_summary(&self, at: usize) -> Option<(usize, Rect, u32, Option<u32>, u32, String)> {
        let scope = &self.sheets.get(at)?.name;
        let find = |n: &str| self.names.iter().find(|x| x.scope.as_ref() == Some(scope) && x.name.strip_prefix(PIVOT) == Some(n));
        let area = |n: &str| match formula::parse(&find(n)?.refers).ok()? { Expr::Area(a) => Some((self.sheet_index(a.sheet.as_ref()?)?, Rect { r0: a.r0, c0: a.c0, r1: a.r1, c1: a.c1 })), _ => None };
        let (sheet, mut rect) = area("source")?;
        rect = match self.list_at(sheet, rect.r0, rect.c0) { Some(i) => self.sheets[sheet].lists[i].body(), None => Rect { r1: self.list_end(sheet, rect), ..rect } };
        Some((sheet, rect, area("row")?.1.c0, area("column").map(|a| a.1.c0), area("value")?.1.c0, find("how")?.refers.trim_matches('"').to_string()))
    }
    /// Puts a PivotTable in the place of such a summary.
    pub(crate) fn convert_summary(&mut self, at: usize) -> Result<(), String> {
        let Some((sheet, a, row, col, value, how)) = self.old_summary(at) else { return Err("What this summary was made from is gone. Make a PivotTable from the data.".into()) };
        let scope = self.sheets[at].name.clone();
        let source = format!("{}!{}", formula::quote_sheet(&self.sheets[sheet].name), crate::xlsx::write_range(a, ""));
        let how = if ["count", "average", "min", "max"].contains(&how.as_str()) { how } else { "sum".into() };
        self.as_one((at, 0, 0), |wb| {
            let old = wb.region(at, 2, 0);
            wb.change((at, 0, 0), |wb| {
                wb.names.retain(|n| !(n.name.starts_with(PIVOT) && n.scope.as_ref() == Some(&scope)));
                for k in wb.existing(at, Rect { r0: 0, ..old }) { wb.put(k, None); }
                Ok(())
            })?;
            wb.add_pivot(at, &source, Some("A3"))?;
            let i = wb.sheets[at].pivots.len() - 1;
            let word = how[..1].to_uppercase() + &how[1..];
            let set = serde_json::json!({ "rows": [row - a.c0], "cols": col.map(|c| vec![c - a.c0]).unwrap_or_default(), "values": [{ "field": value - a.c0, "how": how, "name": format!("{word} of {}", wb.display((sheet, a.r0, value))) }] });
            wb.set_pivot(at, i, set.as_object().unwrap())
        })
    }

    /// Several changes that are undone together.
    pub fn together<T>(&mut self, at: Key, f: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String> { self.as_one(at, f) }
}
