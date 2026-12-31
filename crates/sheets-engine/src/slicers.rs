//! Slicers: buttons that filter a table or a PivotTable.
use crate::carry::{child, deep, drop_rel, local};
use crate::formula::Shift;
use crate::parts::{on, slices};
use crate::pivot::Pivot;
use crate::structure::Filter;
use crate::value::Value;
use crate::workbook::{Rect, Workbook};
use ooxml::{Node, Package, Xml};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Buttons for the values of one column of a table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slicer {
    /// Unique in the workbook.
    pub name: String,
    pub caption: String,
    /// Shows the caption and its buttons.
    pub header: bool,
    pub table: String,
    /// Counted from the first column of the table.
    pub col: u32,
    /// For PivotTables instead: the names of those it filters, and the field by its name in the data.
    pub pivots: Vec<String>, pub field: String,
    /// In pixels from the corner of the sheet, because hidden rows must not move it.
    pub x: u32, pub y: u32, pub w: u32, pub h: u32,
    /// How many buttons stand side by side, and how tall they are.
    pub columns: u32, pub row: u32,
    pub descending: bool,
    /// Excel's name, such as SlicerStyleLight1.
    pub style: String,
    #[serde(skip)] pub from: crate::drawing::Source,
}
/// A value to choose. `data` is false when the other filters hide all its rows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item { pub text: String, pub on: bool, pub data: bool }
#[derive(Clone, Debug, Serialize)]
pub struct SlicerView { #[serde(flatten)] pub slicer: Slicer, pub items: Vec<Item>, /** Some values are hidden. */ pub cut: bool, /** PivotTables it could filter, with their sheets. */ pub mates: Vec<(String, String)> }
pub(crate) type Kept = std::cell::RefCell<(u64, BTreeMap<(usize, usize), Arc<Vec<Item>>>)>;

impl Workbook {
    fn slicer_home(&self, x: &Slicer) -> Option<(usize, usize)> { self.sheets.iter().enumerate().find_map(|(s, t)| t.lists.iter().position(|l| l.name == x.table).map(|i| (s, i))) }
    fn slicer_items(&self, s: usize, i: usize) -> Arc<Vec<Item>> {
        let mut kept = self.slices.borrow_mut();
        if kept.0 != self.state_id { *kept = (self.state_id, BTreeMap::new()); }
        kept.1.entry((s, i)).or_insert_with(|| Arc::new(self.work_items(&self.sheets[s].slicers[i]))).clone()
    }
    fn sliced_pivot(&self, x: &Slicer) -> Option<(&Pivot, usize)> {
        let (s, i) = self.pivot_place(x.pivots.first()?)?;
        let p = &self.sheets[s].pivots[i];
        Some((p, p.cache.fields.iter().position(|c| c.name == x.field).filter(|_| p.fixed.is_none())?))
    }
    fn work_items(&self, x: &Slicer) -> Vec<Item> {
        if let Some((p, f)) = self.sliced_pivot(x) {
            let l = p.slice_items(f, x.descending);
            let mut l: Vec<Item> = l.into_iter().filter(|i| i.used).map(|i| Item { text: p.caption(f, i.item.into()), on: i.on, data: i.data }).collect();
            l.sort_by_key(|i| !i.data);
            return l;
        }
        let Some((s, l)) = self.slicer_home(x) else { return vec![] };
        let (body, c) = (self.sheets[s].lists[l].body(), self.sheets[s].lists[l].rect.c0 + x.col);
        let filter = self.sheets[s].filter.as_ref().filter(|f| self.sheets[s].lists[l].filtered(f.rect));
        let mut all: BTreeMap<String, (Value, bool)> = BTreeMap::new();
        for r in body.r0 + 1..=body.r1 {
            let text = self.display((s, r, c));
            let seen = filter.is_none_or(|f| f.excluded.iter().all(|(k, out)| *k == c || !out.contains(&self.display((s, r, *k)))));
            all.entry(text).or_insert_with(|| (self.value((s, r, c)).clone(), false)).1 |= seen;
        }
        let mut l: Vec<_> = all.into_iter().collect();
        l.sort_by(|a, b| crate::data::order(&a.1.0, &b.1.0, !x.descending).then_with(|| a.0.cmp(&b.0)));
        // Values that still have rows come first, as in Excel.
        l.sort_by_key(|x| !x.1.1);
        let out = filter.and_then(|f| f.excluded.get(&c));
        l.into_iter().map(|(text, (_, data))| Item { on: out.is_none_or(|o| !o.contains(&text)), data, text }).collect()
    }
    pub(crate) fn slicer_views(&self, s: usize) -> Vec<SlicerView> {
        self.sheets[s].slicers.iter().enumerate().map(|(i, x)| { let l = self.slicer_items(s, i); SlicerView { mates: self.slicer_mates(x), slicer: x.clone(), cut: l.iter().any(|i| !i.on), items: l.iter().take(2000).cloned().collect() } }).collect()
    }
    fn slicer_name(&self, base: &str) -> String {
        let taken = |n: &str| self.sheets.iter().flat_map(|s| &s.slicers).any(|x| x.name.eq_ignore_ascii_case(n));
        std::iter::once(base.to_string()).chain((1..).map(|i| format!("{base} {i}"))).find(|n| !taken(n)).unwrap()
    }
    /// Adds a slicer for each of these columns, one beside the other.
    pub(crate) fn add_slicers(&mut self, s: usize, list: usize, cols: &[u32], x: u32, y: u32) -> Result<(), String> {
        let l = self.sheets[s].lists.get(list).ok_or("Click a cell in a table first.")?.clone();
        if cols.is_empty() || cols.len() > 50 || cols.iter().any(|c| *c >= l.rect.cols()) { return Err("Choose at least one column of the table.".into()); }
        self.restyle((s, l.rect.r0, l.rect.c0), |wb| {
            for (k, &c) in cols.iter().enumerate() {
                let caption = wb.display((s, l.rect.r0, l.rect.c0 + c));
                let name = wb.slicer_name(&caption);
                let k = k as u32 * 32;
                wb.sheet_mut(s).slicers.push(Slicer { name, caption, header: true, table: l.name.clone(), col: c, pivots: vec![], field: String::new(), x: x + k, y: y + k, w: 192, h: 256, columns: 1, row: 27, descending: false, style: "SlicerStyleLight1".into(), from: Default::default() });
            }
            Ok(())
        })
    }
    /// The same for fields of a PivotTable.
    pub(crate) fn add_pivot_slicers(&mut self, s: usize, i: usize, fields: &[usize], x: u32, y: u32) -> Result<(), String> {
        let p = self.sheets[s].pivots.get(i).filter(|p| p.fixed.is_none() && !p.cache.hollow).ok_or("Refresh the PivotTable first.")?.clone();
        if fields.is_empty() || fields.len() > 50 || fields.iter().any(|f| *f >= p.fields.len()) { return Err("Choose at least one field of the PivotTable.".into()); }
        self.restyle((s, p.r, p.c), |wb| {
            for (k, &f) in fields.iter().enumerate() {
                let caption = p.fields[f].name.clone();
                let name = wb.slicer_name(&caption);
                let k = k as u32 * 32;
                wb.sheet_mut(s).slicers.push(Slicer { name, caption, header: true, table: String::new(), col: 0, pivots: vec![p.name.clone()], field: p.cache.fields[f].name.clone(), x: x + k, y: y + k, w: 192, h: 256, columns: 1, row: 27, descending: false, style: "SlicerStyleLight1".into(), from: Default::default() });
            }
            // Its items are listed in the file from now on.
            wb.sheet_mut(s).pivots[i].file.touched = true;
            Ok(())
        })
    }
    /// The fields of a PivotTable that have a slicer.
    pub(crate) fn pivot_sliced(&self, pivot: &str) -> Vec<String> { self.sheets.iter().flat_map(|s| &s.slicers).filter(|x| x.pivots.iter().any(|p| p == pivot)).map(|x| x.field.clone()).collect() }
    /// All PivotTables that a slicer for this field filters together with this one.
    pub(crate) fn pivot_friends(&self, pivot: &str, field: &str) -> BTreeSet<String> { self.sheets.iter().flat_map(|s| &s.slicers).filter(|x| x.field == field && x.pivots.iter().any(|p| p == pivot)).flat_map(|x| x.pivots.iter().cloned()).collect() }
    pub(crate) fn rename_pivot_slicers(&mut self, was: &str, now: &str) {
        for i in 0..self.sheets.len() { if self.sheets[i].slicers.iter().any(|x| x.pivots.iter().any(|p| p == was)) { for p in self.sheet_mut(i).slicers.iter_mut().flat_map(|x| &mut x.pivots) { if p == was { *p = now.into(); } } } }
    }
    pub(crate) fn set_slicer(&mut self, s: usize, i: usize, set: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let old = self.sheets[s].slicers.get(i).ok_or("That slicer no longer exists.")?;
        let bad = || "That setting is not valid.".to_string();
        if let Some(l) = set.get("pivots") { return self.link_slicer(s, i, serde_json::from_value(l.clone()).map_err(|_| bad())?); }
        let mut v = serde_json::to_value(old).map_err(|_| bad())?;
        for (k, x) in set { if matches!(k.as_str(), "name" | "table" | "col" | "pivots" | "field") { return Err(bad()); } *v.get_mut(k).ok_or_else(bad)? = x.clone(); }
        let mut new: Slicer = serde_json::from_value(v).map_err(|_| bad())?;
        new.from = old.from;
        (new.w, new.h, new.columns, new.row) = (new.w.clamp(60, 2000), new.h.clamp(40, 2000), new.columns.clamp(1, 100), new.row.clamp(12, 200));
        (new.x, new.y) = (new.x.min(1_500_000), new.y.min(20_000_000));
        self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).slicers[i] = new; Ok(()) })
    }
    /// PivotTables made from the same data as those of a slicer, with their sheets.
    fn slicer_mates(&self, x: &Slicer) -> Vec<(String, String)> {
        let Some((p, _)) = self.sliced_pivot(x) else { return vec![] };
        self.sheets.iter().flat_map(|t| t.pivots.iter().filter(|q| q.fixed.is_none() && Arc::ptr_eq(&q.cache, &p.cache)).map(|q| (q.name.clone(), t.name.clone()))).collect()
    }
    /// Chooses the PivotTables that a slicer filters.
    fn link_slicer(&mut self, s: usize, i: usize, to: Vec<String>) -> Result<(), String> {
        let x = self.sheets[s].slicers[i].clone();
        let mates = self.slicer_mates(&x);
        if to.is_empty() || to.iter().any(|n| !mates.iter().any(|m| m.0 == *n)) { return Err("Choose at least one PivotTable made from the same data.".into()); }
        let (p, f) = self.sliced_pivot(&x).unwrap();
        let (r, c, hidden) = (p.r, p.c, p.fields[f].hidden.clone());
        let (t, k) = self.pivot_place(&to[0]).unwrap();
        self.as_one((s, r, c), |wb| {
            wb.restyle((s, r, c), |wb| {
                wb.sheet_mut(s).slicers[i].pivots = to.clone();
                for n in &to { let (t, k) = wb.pivot_place(n).unwrap(); wb.sheet_mut(t).pivots[k].file.touched = true; }
                Ok(())
            })?;
            let mut set = serde_json::Map::new();
            set.insert("hidden".into(), serde_json::json!(hidden));
            wb.set_pivot_field(t, k, f, &set)
        })
    }
    pub(crate) fn delete_slicer(&mut self, s: usize, i: usize) -> Result<(), String> {
        if i >= self.sheets[s].slicers.len() { return Err("That slicer no longer exists.".into()); }
        self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).slicers.remove(i); Ok(()) })
    }
    /// Shows only the rows with these values, or changes these values with `flip`. None shows all.
    pub(crate) fn slice(&mut self, s: usize, i: usize, pick: Option<BTreeSet<String>>, flip: bool) -> Result<(), String> {
        let x = self.sheets[s].slicers.get(i).ok_or("That slicer no longer exists.")?.clone();
        if let Some((p, f)) = self.sliced_pivot(&x) {
            let l: Vec<(String, String, bool)> = p.slice_items(f, false).into_iter().filter(|i| i.used).map(|i| (p.caption(f, i.item.into()), i.key, i.on)).collect();
            let name = p.name.clone();
            let mut out: BTreeSet<String> = pick.map(|p| l.iter().filter(|x| if flip { x.2 == p.contains(&x.0) } else { !p.contains(&x.0) }).map(|x| x.1.clone()).collect()).unwrap_or_default();
            if out.len() == l.len() { out.clear(); }
            for n in &x.pivots { if self.pivot_place(n).is_some_and(|k| self.is_protected(k.0)) { return Err("The sheet with the PivotTable is protected. Unprotect it first.".into()); } }
            let (t, k) = self.pivot_place(&name).unwrap();
            let mut set = serde_json::Map::new();
            set.insert("hidden".into(), serde_json::json!(out));
            set.insert("only".into(), serde_json::Value::Null);
            return self.set_pivot_field(t, k, f, &set);
        }
        let (t, l) = self.slicer_home(&x).ok_or("The table of this slicer is gone.")?;
        if self.is_protected(t) { return Err("The sheet with the table is protected. Unprotect it first.".into()); }
        let l = self.sheets[t].lists[l].clone();
        let all = self.slicer_items(s, i);
        let mut out: BTreeSet<String> = pick.map(|p| all.iter().filter(|x| if flip { x.on == p.contains(&x.text) } else { !p.contains(&x.text) }).map(|x| x.text.clone()).collect()).unwrap_or_default();
        // Turning the last one off shows everything again, as in Excel.
        if out.len() == all.len() { out.clear(); }
        let on = self.sheets[t].filter.as_ref().is_some_and(|f| l.filtered(f.rect));
        if !on && self.sheets[t].filter.as_ref().is_some_and(|f| !f.excluded.is_empty()) { return Err("Another list on that sheet is being filtered. Clear its filter first.".into()); }
        self.as_one((t, l.rect.r0, l.rect.c0), |wb| {
            if !on { wb.restyle((t, l.rect.r0, l.rect.c0), |wb| { wb.sheet_mut(t).filter = Some(Filter { rect: l.body(), excluded: BTreeMap::new() }); Ok(()) })?; }
            wb.set_filter(t, l.rect.c0 + x.col, out)
        })
    }
    /// Slicers stay with their column when columns move, and go with it.
    pub(crate) fn follow_slicers(&mut self, before: &[(String, Rect)], sheet: usize, sh: &Shift) {
        if !sh.rows {
            let now: BTreeMap<String, Rect> = self.sheets[sheet].lists.iter().map(|l| (l.name.clone(), l.rect)).collect();
            for i in 0..self.sheets.len() {
                if self.sheets[i].slicers.is_empty() { continue; }
                self.sheet_mut(i).slicers.retain_mut(|x| {
                    let Some((n, was)) = before.iter().find(|b| b.0 == x.table) else { return true };
                    if !sh.covers(was.r0, was.r1) { return true; }
                    let to = sh.one(was.c0 + x.col).zip(now.get(n)).and_then(|(c, a)| c.checked_sub(a.c0));
                    if let Some(c) = to { x.col = c; }
                    to.is_some()
                });
            }
        }
        self.drop_slicers();
    }
    /// Removes the slicers of tables that are gone.
    pub(crate) fn drop_slicers(&mut self) {
        if self.sheets.iter().all(|s| s.slicers.is_empty()) { return; }
        let names: BTreeSet<String> = self.sheets.iter().flat_map(|s| s.lists.iter().map(|l| l.name.clone())).collect();
        let pivots: BTreeSet<String> = self.sheets.iter().flat_map(|s| s.pivots.iter().map(|p| p.name.clone())).collect();
        let good = |x: &Slicer| if x.pivots.is_empty() { names.contains(&x.table) } else { x.pivots.iter().all(|p| pivots.contains(p)) };
        for i in 0..self.sheets.len() { if !self.sheets[i].slicers.iter().all(good) { self.sheet_mut(i).slicers.retain_mut(|x| { if !x.pivots.is_empty() { x.pivots.retain(|p| pivots.contains(p)); return !x.pivots.is_empty(); } names.contains(&x.table) }); } }
    }
    /// The slicers of a copied sheet work on the tables of the copy.
    pub(crate) fn copy_slicers(&mut self, from: usize, to: usize) {
        for i in 0..self.sheets[to].slicers.len() {
            let x = &self.sheets[to].slicers[i];
            let table = self.sheets[from].lists.iter().position(|l| l.name == x.table).map(|k| self.sheets[to].lists[k].name.clone());
            let pivots: Vec<String> = x.pivots.iter().map(|n| self.sheets[from].pivots.iter().filter(|p| p.fixed.is_none()).position(|p| p.name == *n).map_or(n.clone(), |k| self.sheets[to].pivots[k].name.clone())).collect();
            let name = self.slicer_name(&x.caption);
            let x = &mut self.sheet_mut(to).slicers[i];
            (x.name, x.from, x.pivots) = (name, Default::default(), pivots);
            if let Some(t) = table { x.table = t; }
        }
    }
}

// ---- Files ----

const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const X15: &str = "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main";
const REL: &str = "http://schemas.microsoft.com/office/2007/relationships";
/// The caches of the file, by name.
fn caches(p: &Package) -> BTreeMap<String, String> { rels(p, BOOK, "/slicerCache").into_iter().filter_map(|r| Some((xml(p, &r.target)?.attr("name")?.to_string(), r.target))).collect() }
/// The number of a table in the file and those of its columns.
fn table_ids(p: &Package, name: &str) -> Option<(String, Vec<String>)> {
    crate::parts::table_parts(p).iter().filter_map(|t| xml(p, t)).find(|t| t.attr("displayName") == Some(name)).and_then(|t| Some((t.attr("id")?.to_string(), t.get("tableColumns")?.elements().filter_map(|c| c.attr("id").map(String::from)).collect())))
}

/// The slicers for tables on a sheet of the file. Their places are in the drawing.
pub(crate) fn read(p: &Package, wb: &Workbook, part: &str) -> Vec<Slicer> {
    let l = rels(p, part, "/slicer");
    if l.is_empty() { return vec![]; }
    let caches = caches(p);
    l.iter().filter_map(|r| xml(p, &r.target)).flat_map(|x| x.elements().cloned().collect::<Vec<_>>()).filter_map(|e| {
        let cache = xml(p, caches.get(e.attr("cache")?)?)?;
        let name = e.attr("name")?.to_string();
        let new = |table: String, col: u32, pivots: Vec<String>, field: String, descending: bool| Slicer {
            caption: e.attr("caption").unwrap_or(&name).into(), name: name.clone(), table, col, pivots, field, header: e.attr("showCaption").is_none_or(|v| on(Some(v))), x: 0, y: 0, w: 0, h: 0,
            columns: e.attr("columnCount").and_then(|v| v.parse().ok()).unwrap_or(1), row: e.attr("rowHeight").and_then(|v| v.parse::<u32>().ok()).unwrap_or(257175) / 9525,
            descending, style: e.attr("style").unwrap_or("SlicerStyleLight1").into(), from: Default::default(),
        };
        if let Some(l) = child(&cache, "pivotTables") {
            let field = cache.attr("sourceName")?;
            let names: Vec<String> = l.elements().filter_map(|t| t.attr("name").map(String::from)).collect();
            // Only when all it filters can be changed here.
            let good = names.iter().all(|n| wb.pivot_place(n).is_some_and(|(s, i)| { let q = &wb.sheets[s].pivots[i]; q.fixed.is_none() && !q.cache.hollow && q.cache.fields.iter().any(|c| c.name == field) }));
            return (good && !names.is_empty()).then(|| new(String::new(), 0, names, field.into(), deep(&cache, "tabular").is_some_and(|t| t.attr("sortOrder") == Some("descending"))));
        }
        let t = deep(&cache, "tableSlicerCache")?;
        let tables = crate::parts::table_parts(p).iter().filter_map(|k| xml(p, k)).find(|x| x.attr("id") == t.attr("tableId"))?;
        let col = tables.get("tableColumns")?.elements().position(|c| c.attr("id") == t.attr("column"))? as u32;
        let table = tables.attr("displayName")?.to_string();
        if !wb.sheets.iter().any(|s| s.lists.iter().any(|l| l.name == table)) { return None; }
        Some(new(table, col, vec![], String::new(), t.attr("sortOrder") == Some("descending")))
    }).collect()
}
/// The fields of PivotTables that slicers of the file filter: the name of the PivotTable and that of the field.
pub(crate) fn pivot_fields(p: &Package) -> BTreeSet<(String, String)> {
    caches(p).values().filter_map(|c| xml(p, c)).flat_map(|c| { let f = c.attr("sourceName").unwrap_or("").to_string(); child(&c, "pivotTables").iter().flat_map(|l| l.elements()).filter_map(|t| Some((t.attr("name")?.to_string(), f.clone()))).collect::<Vec<_>>() }).collect()
}
/// The buttons of a slicer for PivotTables, as the file lists them.
fn pivot_items(p: &mut Package, wb: &Workbook, parts: &[String], x: &Slicer) -> Option<(Xml, Xml)> {
    let (q, f) = wb.sliced_pivot(x)?;
    let book = xml(p, BOOK)?;
    let mut tables = Xml::new("pivotTables");
    let mut data = None;
    for n in &x.pivots {
        let (s, _) = wb.pivot_place(n)?;
        tables.push(Xml::new("pivotTable").with("tabId", book.get("sheets")?.elements().nth(s)?.attr("sheetId")?).with("name", n));
        let part = rels(p, &parts[s], "/pivotTable").into_iter().map(|r| r.target).find(|t| xml(p, t).is_some_and(|x| x.attr("name") == Some(n)))?;
        data.get_or_insert(rels(p, &part, "/pivotCacheDefinition").first()?.target.clone());
    }
    let data = data?;
    // The number by which slicers know this data.
    const URI: &str = "{725AE2AE-9491-48be-B2B4-4EB974FC3084}";
    let mut d = xml(p, &data)?;
    let id = match deep(&d, "extLst").and_then(|l| deep(l, "pivotCacheDefinition")).and_then(|e| e.attr("pivotCacheId")) {
        Some(i) => i.to_string(),
        None => {
            let taken: BTreeSet<String> = p.parts.keys().filter(|k| k.starts_with("xl/pivotCache/pivotCacheDefinition")).filter_map(|k| Some(deep(xml(p, k)?.get("extLst")?, "pivotCacheDefinition")?.attr("pivotCacheId")?.to_string())).collect();
            let id = (1u32..).map(|i| (100_000_000 + i * 7_919).to_string()).find(|i| !taken.contains(i))?;
            if d.get("extLst").is_none() { d.push(Xml::new("extLst")); }
            let l = d.get_mut("extLst")?;
            if !l.elements().any(|e| e.attr("uri") == Some(URI)) { l.children.insert(0, Node::Element(Xml::new("ext").with("uri", URI).with("xmlns:x14", X14).child(Xml::new("x14:pivotCacheDefinition")))); }
            l.elements_mut().find(|e| e.attr("uri") == Some(URI))?.elements_mut().next()?.set("pivotCacheId", &id);
            p.set_xml(&data, &d);
            id
        }
    };
    let l = q.slice_items(f, x.descending);
    let mut items = Xml::new("items").with("count", &l.len().to_string());
    for i in l {
        let mut e = Xml::new("i").with("x", &i.item.to_string());
        if i.on { e.set("s", "1"); }
        if !i.data { e.set("nd", "1"); }
        items.push(e);
    }
    let mut t = Xml::new("tabular").with("pivotCacheId", &id);
    if x.descending { t.set("sortOrder", "descending"); }
    Some((tables, Xml::new("data").child(t.child(items))))
}

fn dress(e: &mut Xml, x: &Slicer) {
    e.set("caption", &x.caption);
    if x.columns > 1 || e.attr("columnCount").is_some() { e.set("columnCount", &x.columns.to_string()); }
    if !x.header { e.set("showCaption", "0"); } else { e.unset("showCaption"); }
    if x.style != "SlicerStyleLight1" || e.attr("style").is_some() { e.set("style", &x.style); }
    if e.attr("rowHeight").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) / 9525 != x.row { e.set("rowHeight", &(x.row * 9525).to_string()); }
}
fn dress_cache(t: &mut Xml, x: &Slicer, ids: &(String, Vec<String>)) {
    t.set("tableId", &ids.0);
    t.set("column", ids.1.get(x.col as usize).map_or("1", String::as_str));
    if x.descending { t.set("sortOrder", "descending"); } else { t.unset("sortOrder"); }
}

/// Brings the slicers for tables up to date, once the tables are written.
pub(crate) fn write(p: &mut Package, wb: &Workbook, parts: &[String], trail: &crate::carry::Trail) {
    let mut known = caches(p);
    for (i, part) in parts.iter().enumerate() {
        let s = &wb.sheets[i];
        let home = trail.now[i].and_then(|id| wb.origin.as_ref().map(|o| &o.slicers[id]));
        for r in rels(p, part, "/slicer") {
            let (Some(home), Some(mut x)) = (home, xml(p, &r.target)) else { continue };
            let was = x.clone();
            x.children.retain_mut(|c| {
                let Node::Element(e) = c else { return true };
                let Some(name) = e.attr("name").filter(|n| home.contains(*n)).map(String::from) else { return true };
                let Some(now) = s.slicers.iter().find(|x| x.from.0.is_some() && x.name == name) else { return false };
                dress(e, now);
                if !now.pivots.is_empty() {
                    // The items as they are chosen now, when a PivotTable it filters is written again.
                    let fresh = now.pivots.iter().any(|n| wb.pivot_place(n).is_none_or(|(s, i)| wb.sheets[s].pivots[i].file.touched));
                    let Some(k) = e.attr("cache").and_then(|c| known.get(c)).cloned() else { return true };
                    let Some(mut c) = xml(p, &k) else { return true };
                    let was = c.clone();
                    if let Some((tables, data)) = pivot_items(p, wb, parts, now).filter(|_| fresh || deep(&c, "tabular").is_some_and(|t| (t.attr("sortOrder") == Some("descending")) != now.descending)) {
                        for new in [tables, data] { if let Some(o) = c.elements_mut().find(|e| local(e) == new.name) { *o = new; } }
                    }
                    if c != was { p.set_xml(&k, &c); }
                    return true;
                }
                if let Some((k, ids)) = e.attr("cache").and_then(|c| known.get(c)).zip(table_ids(p, &now.table)) {
                    if let Some(mut c) = xml(p, k) {
                        let was = c.clone();
                        crate::carry::each_mut(&mut c, &mut |t| if local(t) == "tableSlicerCache" { dress_cache(t, now, &ids); });
                        if c != was { p.set_xml(k, &c); }
                    }
                }
                true
            });
            if x.elements().next().is_none() { drop_part(p, part, &r); } else if x != was { p.set_xml(&r.target, &x); }
        }
        let new: Vec<&Slicer> = s.slicers.iter().filter(|x| home.is_none() || x.from.0.is_none()).collect();
        if new.is_empty() { continue; }
        for pivots in [false, true] {
        let mut l = Xml::new("slicers").with("xmlns", X14);
        for x in new.iter().filter(|x| x.pivots.is_empty() != pivots) {
            let ids = if pivots { None } else { let Some(i) = table_ids(p, &x.table) else { continue }; Some(i) };
            let body = if pivots { let Some(b) = pivot_items(p, wb, parts, x) else { continue }; Some(b) } else { None };
            let base: String = "Slicer_".chars().chain(x.caption.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })).collect();
            let cache = std::iter::once(base.clone()).chain((1..).map(|i| format!("{base}{i}"))).find(|n| !known.keys().any(|k| k.eq_ignore_ascii_case(n)) && !wb.names.iter().any(|k| k.name.eq_ignore_ascii_case(n))).unwrap();
            let to = p.free_name("xl/slicerCaches/slicerCache", ".xml");
            let mut c = Xml::new("slicerCacheDefinition").with("xmlns", X14).with("xmlns:x", "http://schemas.openxmlformats.org/spreadsheetml/2006/main").with("name", &cache);
            if let Some(ids) = &ids {
                let mut t = Xml::new("x15:tableSlicerCache");
                dress_cache(&mut t, x, ids);
                let head = wb.slicer_home(x).map(|(s, i)| { let a = wb.sheets[s].lists[i].rect; wb.display((s, a.r0, a.c0 + x.col)) }).unwrap_or_default();
                c = c.with("sourceName", &head).child(Xml::new("extLst").child(Xml::new("x:ext").with("uri", "{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}").with("xmlns:x15", X15).child(t)));
            } else if let Some((tables, data)) = body { c = c.with("sourceName", &x.field).child(tables).child(data); }
            p.set_xml(&to, &c);
            p.set_type(&to, "application/vnd.ms-excel.slicerCache+xml");
            let id = p.add_rel(BOOK, &format!("{REL}/slicerCache"), &to, false);
            if let Some(mut w) = xml(p, BOOK) {
                w.set("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships");
                if pivots { add_ext(&mut w, "{BBE1A952-AA13-448e-AADC-164F8A28A991}", "x14:slicerCaches", "x14:slicerCache", &id); } else { add_ext(&mut w, "{46BE6895-7355-4a93-B00E-2C351335B9C9}", "x15:slicerCaches", "x14:slicerCache", &id); }
                if w.get("definedNames").is_none() { let at = w.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == "calcPr")).unwrap_or(w.children.len()); w.children.insert(at, Node::Element(Xml::new("definedNames"))); }
                w.get_mut("definedNames").unwrap().push(Xml::new("definedName").with("name", &cache).text("#N/A"));
                p.set_xml(BOOK, &w);
            }
            let mut e = Xml::new("slicer").with("name", &x.name).with("cache", &cache);
            dress(&mut e, x);
            l.push(e);
            known.insert(cache, to);
        }
        if l.elements().next().is_none() { continue; }
        let to = p.free_name("xl/slicers/slicer", ".xml");
        p.set_xml(&to, &l);
        p.set_type(&to, "application/vnd.ms-excel.slicer+xml");
        let id = p.add_rel(part, &format!("{REL}/slicer"), &to, false);
        let Some(mut x) = p.parts.get(part).and_then(|b| slices(b)) else { continue };
        x.head.set("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships");
        let mut l = Xml::new("x").child(x.tail.get("extLst").cloned().unwrap_or_else(|| Xml::new("extLst")));
        add_ext(&mut l, if pivots { "{A8765BA9-456A-4dab-B4F3-ACF838C121DE}" } else { "{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}" }, "x14:slicerList", "x14:slicer", &id);
        x.put("extLst", l.elements().cloned().collect());
        p.parts.insert(part.clone(), x.join());
        }
    }
}
/// Adds a reference to a list among the additions at the end of a part.
fn add_ext(x: &mut Xml, uri: &str, list: &str, item: &str, id: &str) {
    if x.get("extLst").is_none() { x.push(Xml::new("extLst")); }
    let l = x.get_mut("extLst").unwrap();
    if !l.elements().any(|e| e.attr("uri") == Some(uri)) { l.push(Xml::new("ext").with("uri", uri).with("xmlns:x15", X15).child(Xml::new(list).with("xmlns:x14", X14))); }
    let to = l.elements_mut().find(|e| e.attr("uri") == Some(uri)).and_then(|e| e.elements_mut().next());
    if let Some(e) = to { e.push(Xml::new(item).with("r:id", id)); }
}
fn drop_part(p: &mut Package, part: &str, r: &ooxml::Rel) {
    drop_rel(p, part, &r.target);
    let Some(mut s) = p.parts.get(part).and_then(|b| slices(b)) else { return };
    if let Some(l) = s.tail.get_mut("extLst") { take_out(l, &|e| local(e) == "slicer" && rid(e) == Some(&r.id)); }
    if s.tail.get("extLst").is_some_and(|l| l.elements().next().is_none()) { s.put("extLst", vec![]); }
    p.parts.insert(part.to_string(), s.join());
}

const BOOK: &str = "xl/workbook.xml";
fn rels(p: &Package, part: &str, kind: &str) -> Vec<ooxml::Rel> { p.rels(part).into_iter().filter(|r| r.kind.ends_with(kind)).collect() }
fn xml(p: &Package, part: &str) -> Option<Xml> { p.xml(part)?.ok() }
fn rid(x: &Xml) -> Option<&str> { x.attrs.iter().find(|a| a.0.ends_with(":id")).map(|a| a.1.as_str()) }
/// Takes elements out at any depth, and the lists and additions that are empty after that.
fn take_out(x: &mut Xml, gone: &dyn Fn(&Xml) -> bool) -> bool {
    let mut any = false;
    x.children.retain_mut(|c| {
        let Node::Element(e) = c else { return true };
        if gone(e) { any = true; return false; }
        let inner = take_out(e, gone);
        any |= inner;
        !(inner && e.elements().next().is_none() && matches!(local(e), "ext" | "extLst" | "slicerList" | "slicerCaches"))
    });
    any
}

/// Removes slicers whose table or PivotTable is gone, wherever the file names them.
pub(crate) fn prune(p: &mut Package, parts: &[String]) {
    let caches = rels(p, BOOK, "/slicerCache");
    if caches.is_empty() { return; }
    let tables: BTreeSet<String> = parts.iter().flat_map(|s| rels(p, s, "/table")).filter_map(|r| xml(p, &r.target)?.attr("id").map(String::from)).collect();
    let pivots: BTreeSet<String> = parts.iter().flat_map(|s| rels(p, s, "/pivotTable")).filter_map(|r| xml(p, &r.target)?.attr("name").map(String::from)).collect();
    let mut used = BTreeSet::new();
    for s in parts { for r in rels(p, s, "/slicer") { for e in xml(p, &r.target).iter().flat_map(Xml::elements) { if let Some(c) = e.attr("cache") { used.insert(c.to_string()); } } } }
    let mut dead = BTreeSet::new();
    let (mut ids, mut names) = (BTreeSet::new(), BTreeSet::new());
    for r in caches {
        let Some(mut x) = xml(p, &r.target) else { continue };
        let name = x.attr("name").unwrap_or("").to_string();
        let table = deep(&x, "tableSlicerCache").map(|t| t.attr("tableId").is_some_and(|i| tables.contains(i)));
        let cut = take_out(&mut x, &|e| local(e) == "pivotTable" && e.attr("name").is_some_and(|n| !pivots.contains(n)));
        let alive = table.unwrap_or_else(|| child(&x, "pivotTables").is_none_or(|l| l.elements().next().is_some()));
        if !alive || !used.contains(&name) {
            dead.insert(name.clone());
            ids.insert(r.id);
            names.insert(name);
            drop_rel(p, BOOK, &r.target);
        } else if cut { p.set_xml(&r.target, &x); }
    }
    if dead.is_empty() { return; }
    if let Some(mut w) = xml(p, BOOK) {
        take_out(&mut w, &|e| local(e) == "slicerCache" && rid(e).is_some_and(|i| ids.contains(i)) || e.name == "definedName" && e.attr("name").is_some_and(|n| names.contains(n)));
        p.set_xml(BOOK, &w);
    }
    for part in parts {
        let mut gone = BTreeSet::new();
        for r in rels(p, part, "/slicer") {
            let Some(mut x) = xml(p, &r.target) else { continue };
            for e in x.elements() { if e.attr("cache").is_some_and(|c| dead.contains(c)) { gone.insert(e.attr("name").unwrap_or("").to_string()); } }
            if !take_out(&mut x, &|e| e.attr("cache").is_some_and(|c| dead.contains(c))) { continue; }
            if x.elements().next().is_some() { p.set_xml(&r.target, &x); continue; }
            drop_part(p, part, &r);
        }
        if gone.is_empty() { continue; }
        for r in rels(p, part, "/drawing") {
            let Some(mut d) = xml(p, &r.target) else { continue };
            d.children.retain(|c| !matches!(c, Node::Element(a) if deep(a, "graphicFrame").and_then(|g| deep(g, "slicer")).and_then(|s| s.attr("name")).is_some_and(|n| gone.contains(n))));
            if d.elements().next().is_some() { p.set_xml(&r.target, &d); continue; }
            drop_rel(p, part, &r.target);
            if let Some(mut s) = p.parts.get(part).and_then(|b| slices(b)) { s.put("drawing", vec![]); p.parts.insert(part.clone(), s.join()); }
        }
    }
}
