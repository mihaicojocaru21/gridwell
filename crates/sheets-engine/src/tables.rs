//! Excel's own tables: formulas that name their columns, and keeping them valid when the sheet changes.
use crate::carry::Trail;
use crate::formula::{quote_sheet, Shift};
use crate::workbook::{Rect, Sheet, Workbook};
use ooxml::{Node, Package, Xml};
use umya_spreadsheet::structs::{Table as XTable, TableColumn, Worksheet};

/// The filter buttons cover the table without its totals.
fn set_filter(t: &mut XTable, b: Rect) {
    let end = b.r1 - u32::from(t.totals_row_count() > 0 && b.r1 > b.r0);
    t.set_auto_filter(crate::xlsx::write_range(Rect { r1: end, ..b }, ""));
}

pub(crate) struct Table { names: [String; 2], sheet: String, all: Rect, totals: bool, columns: Vec<String> }

fn area(t: &umya_spreadsheet::structs::Table) -> Option<Rect> {
    let (a, b) = t.area();
    let r = Rect { r0: a.row_num().checked_sub(1)?, c0: a.col_num().checked_sub(1)?, r1: b.row_num().checked_sub(1)?, c1: b.col_num().checked_sub(1)? };
    (r.r0 <= r.r1 && r.c0 <= r.c1).then_some(r)
}

impl Table { pub(crate) fn new(name: &str, sheet: &str, all: Rect, totals: bool, columns: Vec<String>) -> Table { Table { names: [name.to_lowercase(), name.to_lowercase()], sheet: sheet.into(), all, totals, columns } } }

/// The tables of a sheet as Gridwell keeps them.
pub(crate) fn read(ws: &Worksheet) -> Vec<crate::lists::List> {
    ws.tables().iter().filter_map(|t| Some(crate::lists::List {
        name: t.display_name().into(), rect: area(t)?, totals: t.totals_row_count() > 0, buttons: !t.auto_filter().range().range().is_empty(), id: 0,
        // The library misreads the style; parts.rs reads it.
        style: String::new(), row_bands: false, col_bands: false, first: false, last: false,
    })).collect()
}

/// Where a table is after rows or columns were inserted or deleted. None when it is cut into.
pub(crate) fn move_area(a: Rect, sh: &Shift) -> Option<Rect> {
    if !crate::structure::covered(sh, a) { return Some(a); }
    let (from, to) = if sh.rows { (a.r0, a.r1) } else { (a.c0, a.c1) };
    let (from, to) = if !sh.delete {
        if sh.at <= from { (from + sh.n, to + sh.n) } else if sh.at > to { (from, to) } else { (from, to + sh.n) }
    } else if sh.at + sh.n <= from { (from - sh.n, to - sh.n) } else if sh.at > to { (from, to) }
        // Taken out of the middle; the heading and one row must stay.
        else if sh.rows && sh.at > from && sh.at + sh.n <= to { (from, to - sh.n) }
        else if !sh.rows && sh.at >= from && sh.at + sh.n <= to + 1 && sh.n <= to - from { (from, to - sh.n) } else { return None };
    Some(if sh.rows { Rect { r0: from, r1: to, ..a } } else { Rect { c0: from, c1: to, ..a } })
}

pub(crate) fn all(book: &umya_spreadsheet::Workbook) -> Vec<Table> {
    book.sheet_collection().iter().flat_map(|ws| ws.tables().iter().filter_map(|t| Some(Table {
        names: [t.name().to_lowercase(), t.display_name().to_lowercase()], sheet: ws.name().into(), all: area(t)?,
        totals: t.totals_row_count() > 0, columns: t.columns().iter().map(|c| c.name().to_lowercase()).collect(),
    }))).collect()
}

/// Excel repairs a file whose headings differ from the table's column names, so they are made to agree.
pub(crate) fn agree(ws: &mut Worksheet, sheet: &Sheet) {
    ws.tables_mut().retain(|t| sheet.lists.iter().any(|l| l.name == t.display_name()));
    for l in &sheet.lists {
        let to = l.rect;
        let to = ((to.c0 + 1, to.r0 + 1), (to.c1 + 1, to.r1 + 1));
        if !ws.tables().iter().any(|t| t.display_name() == l.name) { let mut t = XTable::new(&l.name, to); t.set_totals_row_shown(l.totals); ws.add_table(t); }
        let Some(t) = ws.tables_mut().iter_mut().find(|t| t.display_name() == l.name) else { continue };
        t.set_area(to);
        t.set_totals_row_count(u32::from(l.totals));
        // A sheet's own filter cannot lie over a table, so the table has it.
        if l.buttons || sheet.filter.as_ref().is_some_and(|f| l.filtered(f.rect)) { set_filter(t, l.rect); } else { t.set_auto_filter(""); }
    }
    ws.tables_mut().retain_mut(|t| {
        let Some(a) = area(t) else { return false };
        let heads: Vec<String> = (a.c0..=a.c1).map(|c| sheet.cells.get(&(c, a.r0)).map(|x| crate::value::display(&x.value, &x.fmt)).unwrap_or_default()).collect();
        // A line break in a heading is written as _x000a_ in the name.
        let plain = |s: &str| s.replace("_x000a_", "\n").replace("_x000A_", "\n").replace('\r', "").to_lowercase();
        if heads.len() == t.columns().len() && t.columns().iter().zip(&heads).all(|(c, h)| plain(c.name()) == plain(h)) { return true; }
        let mut seen = std::collections::BTreeSet::new();
        if !heads.iter().all(|h| !h.trim().is_empty() && !h.contains('\n') && seen.insert(h.to_lowercase())) { return false; }
        // Formulas kept with the columns could still use the old names, so only the totals are carried over.
        let old: Vec<TableColumn> = t.columns().to_vec();
        let mut new = umya_spreadsheet::structs::Table::new(t.name(), ((a.c0 + 1, a.r0 + 1), (a.c1 + 1, a.r1 + 1)));
        new.set_display_name(t.display_name());
        new.set_totals_row_count(t.totals_row_count());
        new.set_totals_row_shown(t.totals_row_shown());
        if let Some(s) = t.style_info() { new.set_style_info(Some(s.clone())); }
        for (i, h) in heads.iter().enumerate() {
            let mut n = TableColumn::new(h);
            // The same column may have moved; otherwise the one at the same place.
            let Some(c) = old.iter().find(|c| plain(c.name()) == plain(h)).or_else(|| old.get(i).filter(|_| old.len() == heads.len())) else {
                if t.totals_row_count() > 0 {
                    let cell = sheet.cells.get(&(a.c0 + i as u32, a.r1));
                    if cell.is_some_and(|x| x.input.starts_with("=SUBTOTAL(109,")) { n.set_totals_row_function(umya_spreadsheet::structs::TotalsRowFunctionValues::Sum); }
                    if let Some(x) = cell.filter(|x| x.formula.is_none() && !x.input.is_empty()) { n.set_totals_row_label(&x.input); }
                }
                new.add_column(n);
                continue;
            };
            if let Some(l) = c.totals_row_label() { n.set_totals_row_label(l); }
            n.set_totals_row_function(c.totals_row_function().clone());
            new.add_column(n);
        }
        if t.auto_filter().range().range().is_empty() { new.set_auto_filter(""); } else { set_filter(&mut new, a); }
        *t = new;
        true
    });
}

/// Rewrites Sales[Amount] and the like as ordinary cells. What cannot be worked out is left as it is.
pub(crate) fn expand(f: &str, tables: &[Table], sheet: &str, r: u32, c: u32) -> String {
    if tables.is_empty() || !f.contains('[') { return f.into(); }
    let b = f.as_bytes();
    let (mut out, mut i) = (String::with_capacity(f.len()), 0);
    while i < b.len() {
        if b[i] == b'"' || b[i] == b'\'' {
            let end = f[i + 1..].find(b[i] as char).map_or(b.len(), |e| i + e + 2);
            out.push_str(&f[i..end]);
            i = end;
            continue;
        }
        if b[i] != b'[' { let n = f[i..].chars().next().unwrap().len_utf8(); out.push_str(&f[i..i + n]); i += n; continue; }
        let Some(end) = closing(b, i) else { out.push_str(&f[i..]); break };
        let word = out.len() - out.chars().rev().take_while(|c| c.is_alphanumeric() || "_.\\".contains(*c)).map(char::len_utf8).sum::<usize>();
        let name = out[word..].to_lowercase();
        let t = if name.is_empty() { tables.iter().find(|t| t.sheet == sheet && t.all.r0 <= r && r <= t.all.r1 && t.all.c0 <= c && c <= t.all.c1) } else { tables.iter().find(|t| t.names.contains(&name)) };
        // [1]Sheet1!A1 is another file, not a table.
        match t.and_then(|t| resolve(&f[i + 1..end], t, r).map(|a| (t, a))) {
            Some((t, a)) => {
                out.truncate(word);
                if t.sheet != sheet { out.push_str(&quote_sheet(&t.sheet)); out.push('!'); }
                out.push_str(&crate::formula::cell_name(a.r0, a.c0));
                if a.r0 != a.r1 || a.c0 != a.c1 { out.push(':'); out.push_str(&crate::formula::cell_name(a.r1, a.c1)); }
            }
            None => out.push_str(&f[i..=end]),
        }
        i = end + 1;
    }
    out
}

/// The "]" that belongs to the "[" at `i`. An apostrophe makes the next character ordinary.
fn closing(b: &[u8], i: usize) -> Option<usize> {
    let (mut depth, mut k) = (0, i);
    while k < b.len() {
        match b[k] { b'\'' => k += 1, b'[' => depth += 1, b']' => { depth -= 1; if depth == 0 { return Some(k); } } _ => {} }
        k += 1;
    }
    None
}

fn resolve(s: &str, t: &Table, r: u32) -> Option<Rect> {
    let bare = |s: &str| { let mut o = String::new(); let mut it = s.chars(); while let Some(c) = it.next() { if c == '\'' { o.extend(it.next()); } else { o.push(c); } } o.to_lowercase() };
    let column = |s: &str| t.columns.iter().position(|c| *c == bare(s)).map(|i| t.all.c0 + i as u32);
    // The pieces: [#Headers],[Name] or [First]:[Last], or one piece without brackets of its own.
    let (mut items, mut b) = (Vec::new(), s.trim());
    let mut this = false;
    if let Some(rest) = b.strip_prefix('@') { this = true; b = rest.trim(); }
    let mut range = false;
    if b.starts_with('[') {
        while !b.is_empty() {
            let e = closing(b.as_bytes(), 0)?;
            items.push(&b[1..e]);
            b = b[e + 1..].trim_start();
            if let Some(n) = b.strip_prefix(':') { range = true; b = n.trim_start(); } else if let Some(n) = b.strip_prefix(',') { b = n.trim_start(); }
            if !b.is_empty() && !b.starts_with('[') { return None; }
        }
    } else if !b.is_empty() { items.push(b); }
    let (mut top, mut bottom) = (u32::MAX, 0);
    let (first, last) = (t.all.r0 + 1, t.all.r1 - u32::from(t.totals && t.all.r1 > t.all.r0));
    let mut take = |a: u32, z: u32| { top = top.min(a); bottom = bottom.max(z); };
    let mut cols = Vec::new();
    for i in items {
        match i.trim().to_lowercase().as_str() {
            "#all" => take(t.all.r0, t.all.r1), "#headers" => take(t.all.r0, t.all.r0), "#data" => take(first, last),
            "#totals" => if t.totals { take(t.all.r1, t.all.r1) } else { return None },
            "#this row" => this = true,
            _ => cols.push(column(i)?),
        }
    }
    if this { if r < first || r > last { return None; } take(r, r); }
    if top == u32::MAX { (top, bottom) = (first, last); }
    let (c0, c1) = match cols[..] { [] => (t.all.c0, t.all.c1), [c] => (c, c), [a, z] if range => (a.min(z), a.max(z)), _ => return None };
    (top <= bottom).then_some(Rect { r0: top, c0, r1: bottom, c1 })
}

/// Writes the tables of a sheet: the file's own parts, changed only where the table did. Returns the old and new names of renamed tables.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write(p: &mut Package, q: &Package, qpart: &str, part: &str, x: &mut crate::parts::Slices, wb: &Workbook, i: usize, trail: &Trail) -> Vec<(String, String)> {
    let (s, mut renamed, mut l) = (&wb.sheets[i], Vec::new(), Xml::new("tableParts"));
    for r in p.rels(part).into_iter().filter(|r| r.kind.ends_with("/table")) { crate::carry::drop_rel(p, part, &r.target); }
    let origin = wb.origin.as_ref().zip(trail.now[i]);
    let plain = |s: Option<&str>| s.unwrap_or("").replace("_x000a_", "\n").replace("_x000A_", "\n").replace('\r', "").to_lowercase();
    for r in q.rels(qpart).into_iter().filter(|r| r.kind.ends_with("/table")) {
        let Some(Ok(mut t)) = q.xml(&r.target) else { continue };
        let name = t.attr("displayName").unwrap_or("").to_string();
        let Some(list) = s.lists.iter().find(|l| l.name == name) else { continue };
        let old = origin.and_then(|(o, id)| { let part = o.tables.get(&list.id)?; Some((part.clone(), o.pkg.xml(part)?.ok()?, id)) });
        let mut filter = t.get("autoFilter").cloned();
        for c in t.get_mut("tableColumns").into_iter().flat_map(Xml::elements_mut) { for (k, none) in [("totalsRowLabel", ""), ("totalsRowFunction", "none")] { if c.attr(k) == Some(none) { c.unset(k); } } }
        let target = if let Some((target, o, id)) = old {
            if let Some(n) = o.attr("name").filter(|n| *n != name) { renamed.push((n.to_string(), name.clone())); }
            t.set("id", &list.id.to_string());
            for (k, v) in &o.attrs { if t.attr(k).is_none() && !k.starts_with("totalsRow") { t.set(k, v); } }
            let was: Vec<Xml> = o.get("tableColumns").map(|c| c.elements().cloned().collect()).unwrap_or_default();
            let mut next = was.iter().filter_map(|c| c.attr("id")?.parse::<u32>().ok()).max().unwrap_or(0);
            if let Some(cols) = t.get_mut("tableColumns") {
                let names: Vec<String> = cols.elements().map(|c| plain(c.attr("name"))).collect();
                let whole = was.iter().all(|c| names.contains(&plain(c.attr("name"))));
                for (k, c) in cols.elements_mut().enumerate() {
                    // The same column, or a renamed one at the same place.
                    let o = was.iter().find(|w| plain(w.attr("name")) == names[k]).or_else(|| was.get(k).filter(|w| was.len() == names.len() && !names.contains(&plain(w.attr("name")))));
                    let Some(o) = o else { next += 1; c.set("id", &next.to_string()); continue };
                    c.set("id", o.attr("id").unwrap_or("1"));
                    for (k, v) in &o.attrs { if c.attr(k).is_none() && !k.starts_with("totalsRowL") && !k.starts_with("totalsRowF") { c.set(k, v); } }
                    if whole { c.children = o.children.clone(); trail.tidy(c, id); } else if c.attr("totalsRowFunction") == Some("custom") { c.unset("totalsRowFunction"); }
                }
            }
            if let Some(mut f) = o.get("autoFilter").cloned().filter(|_| filter.is_some()) { if trail.filter(&mut f, id) && f.attr("ref") == filter.as_ref().and_then(|f| f.attr("ref")) { filter = Some(f); } }
            for k in ["tableStyleInfo", "extLst"] { t.remove(k); if let Some(e) = o.get(k) { t.push(e.clone()); } }
            if let Some(mut e) = o.get("sortState").cloned() { if trail.tidy(&mut e, id) { t.children.insert(0, Node::Element(e)); } }
            target
        } else {
            let next = crate::parts::table_parts(p).iter().filter_map(|k| p.xml(k)?.ok()?.attr("id")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
            t.set("id", &next.to_string());
            p.free_name("xl/tables/table", ".xml")
        };
        let shown = t.get("tableStyleInfo").is_some_and(|x| x.attr("name").is_some());
        if shown || !list.style.is_empty() {
            let mut x = t.get("tableStyleInfo").cloned().unwrap_or_else(|| Xml::new("tableStyleInfo"));
            if list.style.is_empty() { x.unset("name"); } else { x.set("name", &list.style); }
            for (k, v) in [("showFirstColumn", list.first), ("showLastColumn", list.last), ("showRowStripes", list.row_bands), ("showColumnStripes", list.col_bands)] { x.set(k, if v { "1" } else { "0" }); }
            t.remove("tableStyleInfo");
            let at = t.children.iter().position(|n| matches!(n, Node::Element(e) if e.name == "extLst")).unwrap_or(t.children.len());
            t.children.insert(at, Node::Element(x));
        }
        if let Some(f) = s.filter.as_ref().filter(|f| list.filtered(f.rect)) { filter = Some(crate::parts::write_filter(wb, i, f, filter.as_ref())); }
        t.remove("autoFilter");
        if let Some(f) = filter { t.children.insert(0, Node::Element(f)); }
        p.set_xml(&target, &t);
        p.set_type(&target, "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml");
        let id = p.add_rel(part, "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table", &target, false);
        l.push(Xml::new("tablePart").with("r:id", &id));
    }
    let n = l.elements().count();
    l.set("count", &n.to_string());
    if n > 0 { x.head.set("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"); }
    x.put("tableParts", if n > 0 { vec![l] } else { vec![] });
    renamed
}
