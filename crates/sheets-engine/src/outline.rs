//! Groups of rows and columns that fold, and subtotals.
use crate::extras::Done;
use crate::formula::{col_name, Shift, ALL};
use crate::value::Value;
use crate::workbook::{Cell, Rect, Sheet, Workbook};
use ooxml::{Node, Xml};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The groups of the rows, or of the columns, of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    /// How many groups each row is in, from 1 to 7. Rows in none are left out.
    pub levels: BTreeMap<u32, u8>,
    /// The rows beside a folded group, where Excel shows the plus.
    pub folded: BTreeSet<u32>,
    /// The summary comes before its details instead of after them.
    pub before: bool,
}
impl Outline {
    fn level(&self, i: u32) -> u8 { self.levels.get(&i).copied().unwrap_or(0) }
    /// The group of this level around a row.
    fn run(&self, i: u32, level: u8) -> (u32, u32) {
        let (mut a, mut b) = (i, i);
        while a > 0 && self.level(a - 1) >= level { a -= 1; }
        while self.level(b + 1) >= level { b += 1; }
        (a, b)
    }
    /// All groups of a level between two rows.
    fn runs(&self, a: u32, b: u32, level: u8) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (&i, _) in self.levels.range(a..=b).filter(|x| *x.1 >= level) { match out.last_mut() { Some(l) if l.1 + 1 == i => l.1 = i, _ => out.push((i, i)) } }
        out
    }
    /// The row that sums up a group. One at the very top with its summary above has none.
    fn summary(&self, (a, b): (u32, u32)) -> Option<u32> { if self.before { a.checked_sub(1) } else { Some(b + 1) } }
    fn hide(&mut self, hidden: &mut BTreeSet<u32>, g: (u32, u32)) {
        hidden.extend(g.0..=g.1);
        if let Some(s) = self.summary(g) { self.folded.insert(s); }
    }
    /// Shows a group; groups inside it that were folded stay so.
    fn show(&mut self, hidden: &mut BTreeSet<u32>, g: (u32, u32), level: u8) {
        let own = self.summary(g);
        if let Some(s) = own { self.folded.remove(&s); }
        hidden.retain(|i| *i < g.0 || *i > g.1 || self.level(*i) > level);
        for x in self.runs(g.0, g.1, level + 1) {
            let s = self.summary(x);
            if s == own || s.is_none_or(|s| !self.folded.contains(&s)) { self.show(hidden, x, level + 1); }
        }
    }
    /// Forgets folds that no longer have a group beside them.
    fn tidy(&mut self) {
        let (levels, before) = (&self.levels, self.before);
        self.folded.retain(|s| if before { levels.contains_key(&(s + 1)) } else { *s > 0 && levels.contains_key(&(s - 1)) });
    }
    pub(crate) fn shift(&mut self, sh: &Shift) {
        let new = if sh.delete || sh.at == 0 { 0 } else { self.level(sh.at - 1).min(self.level(sh.at)) };
        self.levels = std::mem::take(&mut self.levels).into_iter().filter_map(|(i, l)| sh.one(i).map(|i| (i, l))).collect();
        // Rows put into a group belong to it.
        if new > 0 { self.levels.extend((sh.at..sh.at + sh.n).map(|i| (i, new))); }
        self.folded = std::mem::take(&mut self.folded).into_iter().filter_map(|i| sh.one(i)).collect();
        self.tidy();
    }
}

fn parts(s: &mut Sheet, rows: bool) -> (&mut Outline, &mut BTreeSet<u32>) { if rows { (&mut s.rows, &mut s.hidden) } else { (&mut s.cols, &mut s.hidden_cols) } }
fn side(s: &Sheet, rows: bool) -> &Outline { if rows { &s.rows } else { &s.cols } }
fn check(rows: bool, a: u32, b: u32) -> Result<(), String> {
    if a > b || b - a >= if rows { 200_000 } else { 5000 } { return Err(format!("Select fewer {} to group.", if rows { "rows" } else { "columns" })); }
    Ok(())
}

/// The name, number and words of what subtotals can work out.
const HOWS: [(&str, u32, &str); 11] = [("sum", 9, "Total"), ("count", 3, "Count"), ("average", 1, "Average"), ("max", 4, "Max"), ("min", 5, "Min"), ("product", 6, "Product"), ("numbers", 2, "Count"), ("stdev", 7, "StdDev"), ("stdevp", 8, "StdDevp"), ("var", 10, "Var"), ("varp", 11, "Varp")];
/// What the Subtotal dialog asks for.
#[derive(serde::Deserialize)]
pub struct Subtotals { rect: Rect, by: u32, how: String, cols: Vec<u32>, replace: bool, pages: bool, below: bool }

impl Workbook {
    pub(crate) fn group(&mut self, s: usize, rows: bool, a: u32, b: u32, on: bool) -> Result<(), String> {
        check(rows, a, b)?;
        let o = side(&self.sheets[s], rows);
        if on && (a..=b).all(|i| o.level(i) >= 7) { return Err("Groups cannot go deeper than eight levels.".into()); }
        if !on && o.levels.range(a..=b).next().is_none() { return Err(format!("These {} are not in a group.", if rows { "rows" } else { "columns" })); }
        self.restyle((s, if rows { a } else { 0 }, if rows { 0 } else { b }), |wb| {
            let (o, hidden) = parts(wb.sheet_mut(s), rows);
            for i in a..=b {
                let l = o.level(i);
                if on { o.levels.insert(i, (l + 1).min(7)); } else if l > 1 { o.levels.insert(i, l - 1); } else if o.levels.remove(&i).is_some() { hidden.remove(&i); }
            }
            o.tidy();
            Ok(())
        })
    }
    /// Takes the groups off the selected cells, or off the whole sheet, and shows what they hid.
    pub(crate) fn ungroup_all(&mut self, s: usize, rect: Option<Rect>) -> Result<(), String> {
        let any = |o: &Outline, a, b| o.levels.range(a..=b).next().is_some();
        let ((r0, r1), (c0, c1)) = rect.map_or(((0, u32::MAX), (0, u32::MAX)), |x| ((x.r0, x.r1), (x.c0, x.c1)));
        let x = &self.sheets[s];
        if !any(&x.rows, r0, r1) && !any(&x.cols, c0, c1) { return Err("There is no outline to clear here.".into()); }
        self.restyle((s, 0, 0), |wb| {
            for (rows, a, b) in [(true, r0, r1), (false, c0, c1)] {
                let (o, hidden) = parts(wb.sheet_mut(s), rows);
                hidden.retain(|i| !(a..=b).contains(i) || !o.levels.contains_key(i));
                o.levels.retain(|i, _| !(a..=b).contains(i));
                o.tidy();
            }
            Ok(())
        })
    }
    /// Folds or opens the group of a level that holds a row.
    pub(crate) fn fold(&mut self, s: usize, rows: bool, at: u32, level: u8, hide: bool) -> Result<(), String> {
        if level == 0 || side(&self.sheets[s], rows).level(at) < level { return Err("That group no longer exists.".into()); }
        self.restyle((s, if rows { at } else { 0 }, if rows { 0 } else { at }), |wb| {
            let (o, hidden) = parts(wb.sheet_mut(s), rows);
            let g = o.run(at, level);
            if hide { o.hide(hidden, g); } else { o.show(hidden, g, level); }
            Ok(())
        })
    }
    /// The buttons 1, 2, 3: shows everything above a level and folds the rest.
    pub(crate) fn fold_to(&mut self, s: usize, rows: bool, level: u8) -> Result<(), String> {
        self.restyle((s, 0, 0), |wb| {
            let (o, hidden) = parts(wb.sheet_mut(s), rows);
            for (i, l) in &o.levels { if *l < level { hidden.remove(i); } else { hidden.insert(*i); } }
            o.folded.clear();
            for l in level.max(1)..8 { for g in o.runs(0, u32::MAX, l) { if let Some(s) = o.summary(g) { o.folded.insert(s); } } }
            Ok(())
        })
    }
    /// Show detail and Hide detail: the groups that the selection sums up, or else those it is in.
    pub(crate) fn detail(&mut self, s: usize, rows: bool, a: u32, b: u32, show: bool) -> Result<(), String> {
        check(rows, a, b)?;
        let x = &self.sheets[s];
        let (o, hidden) = (side(x, rows), if rows { &x.hidden } else { &x.hidden_cols });
        let mut found = BTreeSet::new();
        for i in a..=b {
            let l = o.level(i);
            let inner = if o.before { Some(i + 1) } else { i.checked_sub(1) }.filter(|n| o.level(*n) > l).map(|n| (o.run(n, l + 1), l + 1));
            if let Some(g) = inner.filter(|g| hidden.contains(&g.0.0) == show) { found.insert(g); }
            else if l > 0 && !show && !(a..=b).any(|n| o.level(n) < l) { found.insert((o.run(i, l), l)); }
        }
        if found.is_empty() { return Err(if show { "There is no hidden detail here. Select the row or column that sums up the group." } else { "There is no detail to hide here. Select a cell in a group." }.into()); }
        self.restyle((s, if rows { a } else { 0 }, if rows { 0 } else { a }), |wb| {
            let (o, hidden) = parts(wb.sheet_mut(s), rows);
            for (g, l) in found { if show { o.show(hidden, g, l); } else { o.hide(hidden, g); } }
            Ok(())
        })
    }
    /// Whether summaries stand above and to the left of their details.
    pub(crate) fn outline_sides(&mut self, s: usize, above: bool, left: bool) -> Result<(), String> {
        self.restyle((s, 0, 0), |wb| {
            for (rows, before) in [(true, above), (false, left)] {
                let (o, hidden) = parts(wb.sheet_mut(s), rows);
                if o.before == before { continue; }
                o.before = before;
                o.folded.clear();
                for l in 1..8 { for g in o.runs(0, u32::MAX, l) { if (g.0..=g.1).all(|i| hidden.contains(&i)) { if let Some(s) = o.summary(g) { o.folded.insert(s); } } } }
            }
            Ok(())
        })
    }

    // ---- Subtotals ----

    fn is_subtotal(&self, s: usize, a: Rect, r: u32) -> bool { (a.c0..=a.c1).any(|c| self.input((s, r, c)).to_ascii_uppercase().starts_with("=SUBTOTAL(")) }
    /// Inserts a row before each of these, moving the cells only once.
    fn open_rows(&mut self, s: usize, ats: &[u32]) {
        let mut cells = std::mem::take(&mut self.sheet_mut(s).cells);
        let name = self.sheets[s].name.clone();
        let shifts: Vec<Shift> = ats.iter().rev().map(|&at| Shift { rows: true, at, n: 1, delete: false, band: ALL }).collect();
        for sh in &shifts { self.shift(s, *sh); }
        for x in cells.values_mut() {
            if x.spilled.is_some() || x.array.is_some() { *x = std::mem::take(x).typed(); }
            if x.formula.is_none() { continue; }
            for sh in &shifts { if let Some(f) = crate::formula::fix(&x.input[1..], true, &name, crate::formula::Fix::Shift(*sh)) { *x = x.with_formula(&f); } }
        }
        self.sheet_mut(s).cells = cells.into_iter().map(|((c, r), x)| ((c, r + ats.partition_point(|a| *a <= r) as u32), x)).collect();
    }
    fn subtotal_list(&self, s: usize, rect: Rect) -> Result<Rect, String> {
        let mut a = if rect.rows() == 1 && rect.cols() == 1 { self.region(s, rect.r0, rect.c0) } else { rect };
        if let Some(u) = self.sheets[s].used() { a.r1 = a.r1.min(u.r1).max(a.r0); a.c1 = a.c1.min(u.c1).max(a.c0); }
        if a.rows() < 2 { return Err("Select a cell in a list with headings first.".into()); }
        if self.sheets[s].lists.iter().any(|l| crate::lists::meets(l.rect, a)) { return Err("Subtotals do not work in a table. Convert it to a range on the Table design tab first.".into()); }
        if self.sheets[s].filter.as_ref().is_some_and(|f| !f.excluded.is_empty()) { return Err("Clear the filter first, then add subtotals.".into()); }
        Ok(a)
    }
    /// Takes out the rows with subtotals and the groups of the list; gives back what is left of it.
    fn strip_subtotals(&mut self, s: usize, mut a: Rect) -> (Rect, u32) {
        let mut n = 0;
        for r in (a.r0 + 1..=a.r1).rev() { if self.is_subtotal(s, a, r) { self.shift(s, Shift { rows: true, at: r, n: 1, delete: true, band: ALL }); a.r1 -= 1; n += 1; } }
        if n > 0 {
            let (o, hidden) = parts(self.sheet_mut(s), true);
            hidden.retain(|r| *r < a.r0 || *r > a.r1 || !o.levels.contains_key(r));
            o.levels.retain(|r, _| *r < a.r0 || *r > a.r1);
            o.tidy();
        }
        (a, n)
    }
    pub(crate) fn remove_subtotals(&mut self, s: usize, rect: Rect) -> Result<Done, String> {
        let a = self.subtotal_list(s, rect)?;
        self.change((s, a.r0, a.c0), |wb| {
            let (a, n) = wb.strip_subtotals(s, a);
            if n == 0 { return Err("There are no subtotals in this list.".into()); }
            Ok(Done { area: Some(a), ..Done::default() })
        })
    }
    /// Adds a row that sums up each run of equal values in a column, and one for the whole list.
    pub(crate) fn subtotal(&mut self, s: usize, q: Subtotals) -> Result<Done, String> {
        let a = self.subtotal_list(s, q.rect)?;
        let inside = |c: &u32| (a.c0..=a.c1).contains(c);
        let Some(&(_, code, word)) = HOWS.iter().find(|h| h.0 == q.how) else { return Err("Choose a function for the subtotals.".into()) };
        if !inside(&q.by) || q.cols.is_empty() || !q.cols.iter().all(inside) { return Err("Choose at least one column to add subtotals to.".into()); }
        let taken = |c: &u32| q.cols.contains(c);
        let Some(name_at) = Some(q.by).filter(|c| !taken(c)).or_else(|| (a.c0..q.by).rev().find(|c| !taken(c))).or_else(|| (a.c0..=a.c1).find(|c| !taken(c))) else { return Err("Leave one column without a subtotal, for the names of the groups.".into()) };
        self.change((s, a.r0, a.c0), |wb| {
            let mut a = if q.replace { wb.strip_subtotals(s, a).0 } else { a };
            let first = a.r0 + 1;
            // Runs of equal values; subtotals that are already there come between them.
            let mut runs: Vec<(u32, u32, String)> = Vec::new();
            for r in first..=a.r1 {
                if wb.is_subtotal(s, a, r) { continue; }
                let text = wb.display((s, r, q.by));
                match runs.last_mut() { Some(l) if l.1 + 1 == r && l.2.to_lowercase() == text.to_lowercase() => l.1 = r, _ => runs.push((r, r, text)) }
            }
            if runs.is_empty() { return Err("There are no rows to sum up here.".into()); }
            if runs.len() as u64 * wb.sheets.iter().flat_map(|x| x.cells.values()).filter(|x| x.formula.is_some()).count() as u64 > 4_000_000 || runs.len() > 5000 { return Err("This list changes too often in that column. Sort it by the column first.".into()); }
            let grand = format!("Grand {word}");
            let there: Vec<u32> = (first..=a.r1).filter(|r| wb.is_subtotal(s, a, *r)).collect();
            let more = !there.iter().any(|r| (a.c0..=a.c1).any(|c| wb.display((s, *r, c)) == grand));
            let line = |wb: &mut Workbook, at: u32, model: u32, name: &str, r0: u32, r1: u32| {
                for c in a.c0..=a.c1 {
                    let mut fmt = wb.format((s, model, c));
                    fmt.bold = true;
                    let n = col_name(c);
                    let text = if c == name_at { name.to_string() } else if taken(&c) { format!("=SUBTOTAL({code},{n}{}:{n}{})", r0 + 1, r1 + 1) } else { String::new() };
                    if taken(&c) && matches!(code, 2 | 3) { fmt.num = Default::default(); }
                    let cell = if c == name_at { Cell { input: text.clone(), value: Value::Text(text), fmt, ..Cell::default() } } else { Cell::from_input(&text, fmt) };
                    wb.put((s, at, c), Some(cell));
                }
            };
            let depth: Vec<u8> = runs.iter().map(|g| wb.sheets[s].rows.level(g.0)).collect();
            wb.open_rows(s, &runs.iter().map(|g| if q.below { g.1 + 1 } else { g.0 }).collect::<Vec<_>>());
            let last = a.r1;
            for (k, ((r0, r1, text), depth)) in runs.iter().zip(depth).enumerate() {
                let (r0, r1) = (&(r0 + k as u32), &(r1 + k as u32));
                let name = format!("{text} {word}");
                let own = depth + u8::from(there.is_empty());
                let (at, from) = if q.below { (*r1 + 1, *r0) } else { (*r0, *r0 + 1) };
                let to = from + (r1 - r0);
                line(wb, at, if q.below { *r1 } else { at + 1 }, name.trim_start(), from, to);
                let l = &mut wb.sheet_mut(s).rows.levels;
                for r in from..=to { l.insert(r, (own + 1).min(7)); }
                if own > 0 { l.insert(at, own.min(7)); } else { l.remove(&at); }
                if q.pages { let next = if q.below { at + 1 } else { at }; if if q.below { r1 - (k as u32) < last } else { k > 0 } { wb.sheet_mut(s).page.breaks.insert(next); } }
                a.r1 += 1;
            }
            let insert = |wb: &mut Workbook, at: u32| wb.shift(s, Shift { rows: true, at, n: 1, delete: false, band: ALL });
            if more {
                let (at, from) = if q.below { (a.r1 + 1, first) } else { (first, first + 1) };
                insert(wb, at);
                a.r1 += 1;
                line(wb, at, if q.below { at - 1 } else { at + 1 }, &grand, from, if q.below { at - 1 } else { a.r1 });
                wb.sheet_mut(s).rows.levels.remove(&at);
            }
            let o = &mut wb.sheet_mut(s).rows;
            o.before = !q.below;
            o.tidy();
            Ok(Done { area: Some(a), ..Done::default() })
        })
    }
}

// ---- In the file ----

fn number(tag: &str, k: &str) -> Option<u32> { crate::carry::attr(tag, k)?.parse().ok() }
/// Reads the columns of a sheet, and the groups of its rows and columns.
pub(crate) fn read(s: &mut Sheet, head: &Xml, cells: &str) {
    let on = |v: Option<&str>| matches!(v, Some("1" | "true"));
    for (i, _) in cells.match_indices("<row ") {
        let Some(end) = cells[i..].find('>') else { break };
        let tag = &cells[i..i + end];
        if !tag.contains(" outlineLevel=") && !tag.contains(" collapsed=") { continue; }
        let Some(r) = number(tag, "r").and_then(|r| r.checked_sub(1)) else { continue };
        if let Some(l) = number(tag, "outlineLevel").filter(|l| *l > 0) { s.rows.levels.insert(r, l.min(7) as u8); }
        if on(crate::carry::attr(tag, "collapsed")) { s.rows.folded.insert(r); }
    }
    for c in head.get("cols").iter().flat_map(|c| c.elements()) {
        let n = |k: &str| c.attr(k).and_then(|v| v.parse::<u32>().ok());
        let (Some(a), Some(b)) = (n("min"), n("max")) else { continue };
        if a == 0 { continue; }
        let b = b.min(crate::workbook::MAX_COLS);
        if let Some(px) = c.attr("width").and_then(|w| w.parse::<f64>().ok()).filter(|w| *w > 0.0).map(crate::xlsx::to_px) {
            // One width for most of the sheet is its usual width.
            if b - a > 8000 { s.col = px; } else { s.widths.extend((a..=b).map(|i| (i - 1, px))); }
        }
        if on(c.attr("hidden")) { s.hidden_cols.extend(a - 1..b); }
        if let Some(l) = n("outlineLevel").filter(|l| *l > 0) { for i in a..=b { s.cols.levels.insert(i - 1, l.min(7) as u8); } }
        if on(c.attr("collapsed")) { s.cols.folded.insert(a - 1); }
    }
    if let Some(p) = head.at("sheetPr/outlinePr") { (s.rows.before, s.cols.before) = (p.attr("summaryBelow").is_some_and(|v| !on(Some(v))), p.attr("summaryRight").is_some_and(|v| !on(Some(v)))); }
}
/// Writes the levels on the rows, which the library has all written, and the sides in the head of the sheet.
pub(crate) fn write(s: &Sheet, head: &mut Xml, cells: &mut String) {
    let all: BTreeSet<u32> = s.rows.levels.keys().chain(&s.rows.folded).copied().collect();
    if !all.is_empty() {
        let (mut out, mut last) = (String::with_capacity(cells.len() + all.len() * 20), 0);
        for r in all {
            let Some(from) = cells[last..].find(&format!("<row r=\"{}\"", r + 1)).map(|i| i + last) else { continue };
            let Some(end) = cells[from..].find('>').map(|e| e + from) else { continue };
            let end = if cells[..end].ends_with('/') { end - 1 } else { end };
            out.push_str(&cells[last..end]);
            if let Some(l) = s.rows.levels.get(&r) { out.push_str(&format!(" outlineLevel=\"{l}\"")); }
            if s.rows.folded.contains(&r) { out.push_str(" collapsed=\"1\""); }
            last = end;
        }
        out.push_str(&cells[last..]);
        *cells = out;
    }
    let was = head.at("sheetPr/outlinePr").cloned();
    let mut p = was.clone().unwrap_or_else(|| Xml::new("outlinePr"));
    for (k, before) in [("summaryBelow", s.rows.before), ("summaryRight", s.cols.before)] { if before { p.set(k, "0"); } else { p.unset(k); } }
    if was.as_ref() != Some(&p) && (was.is_some() || !p.attrs.is_empty()) {
        if head.get("sheetPr").is_none() { head.children.insert(0, Node::Element(Xml::new("sheetPr"))); }
        let pr = head.get_mut("sheetPr").unwrap();
        pr.remove("outlinePr");
        let at = pr.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == "tabColor")).map_or(0, |i| i + 1);
        if !p.attrs.is_empty() { pr.children.insert(at, Node::Element(p)); }
    }
    let f = head.get_mut("sheetFormatPr").unwrap();
    for (k, o) in [("outlineLevelRow", &s.rows), ("outlineLevelCol", &s.cols)] { match o.levels.values().max() { Some(m) => f.set(k, &m.to_string()), None => f.unset(k) } }
}
/// The columns with their widths and groups. Styles come from `old`, and exact widths where they did not change.
pub(crate) fn write_cols(s: &Sheet, old: Option<&Xml>) -> Option<Xml> {
    use crate::xlsx::{to_chars, to_px};
    let n = |c: &Xml, k: &str| c.attr(k).and_then(|v| v.parse::<u32>().ok());
    let old: Vec<(u32, u32, &Xml)> = old.iter().flat_map(|c| c.elements()).filter_map(|c| Some((n(c, "min")?.checked_sub(1)?, n(c, "max")?, c))).collect();
    let mut cuts: BTreeSet<u32> = old.iter().flat_map(|c| [c.0, c.1]).collect();
    for c in s.widths.keys().chain(&s.hidden_cols).chain(s.cols.levels.keys()).chain(&s.cols.folded) { cuts.extend([*c, c + 1]); }
    let cuts: Vec<u32> = cuts.into_iter().filter(|c| *c <= crate::workbook::MAX_COLS).collect();
    let mut out: Vec<(u32, u32, Xml)> = Vec::new();
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let was = old.iter().find(|c| c.0 <= a && a < c.1).map(|c| c.2);
        let width = s.widths.get(&a);
        let mut x = Xml::new("col");
        let exact = was.and_then(|c| c.attr("width")).filter(|v| v.parse::<f64>().is_ok_and(|v| to_px(v) == width.copied().unwrap_or(s.col)));
        x.set("width", &exact.map_or_else(|| format!("{}", to_chars(width.copied().unwrap_or(s.col))), String::from));
        if let Some(v) = was.and_then(|c| c.attr("style")).filter(|v| *v != "0") { x.set("style", v); }
        if s.hidden_cols.contains(&a) { x.set("hidden", "1"); }
        if exact.is_some() { if let Some(v) = was.and_then(|c| c.attr("bestFit")) { x.set("bestFit", v); } }
        if width.is_some() { x.set("customWidth", "1"); }
        if let Some(l) = s.cols.levels.get(&a) { x.set("outlineLevel", &l.to_string()); }
        if s.cols.folded.contains(&a) { x.set("collapsed", "1"); }
        if x.attrs.len() == 1 { continue; }
        match out.last_mut() { Some(l) if l.1 == a && l.2 == x => l.1 = b, _ => out.push((a, b, x)) }
    }
    if out.is_empty() { return None; }
    let mut l = Xml::new("cols");
    for (a, b, mut x) in out { x.attrs.splice(0..0, [("min".into(), (a + 1).to_string()), ("max".into(), b.to_string())]); l.push(x); }
    Some(l)
}
