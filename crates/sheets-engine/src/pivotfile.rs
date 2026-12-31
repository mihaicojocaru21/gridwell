//! PivotTables in the file: their definitions, and the data they were last refreshed with.
use crate::carry::{self, child, drop_rel, Origin};
use crate::parts::on;
use crate::pivot::{key, By, Cache, Column, Data, Field, File, Form, Group, How, Kind, Line, Measure, Pivot, Show, Sort, VALUES};
use crate::value::{date_to_serial, full_number, serial_to_date, ErrorKind, Format, Value};
use crate::workbook::{Rect, Workbook};
use crate::xlsx::{code_format, read_range, write_code, write_range};
use ooxml::{Node, Package, Xml};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const KIND: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const BOOK: &str = "xl/workbook.xml";
const HOWS: [(How, &str); 11] = [(How::Sum, "sum"), (How::Count, "count"), (How::Average, "average"), (How::Max, "max"), (How::Min, "min"), (How::Product, "product"), (How::CountNums, "countNums"), (How::StdDev, "stdDev"), (How::StdDevp, "stdDevp"), (How::Var, "var"), (How::Varp, "varp")];
const SHOWS: [(Show, &str); 4] = [(Show::Normal, "normal"), (Show::PercentOfTotal, "percentOfTotal"), (Show::PercentOfCol, "percentOfCol"), (Show::PercentOfRow, "percentOfRow")];
const PERIODS: [(By, &str); 4] = [(By::Days, "days"), (By::Months, "months"), (By::Quarters, "quarters"), (By::Years, "years")];

fn n<T: std::str::FromStr>(x: &Xml, k: &str) -> Option<T> { x.attr(k)?.parse().ok() }
/// An attribute that counts as set when it is left out.
fn yes(x: &Xml, k: &str) -> bool { x.attr(k).is_none_or(|v| on(Some(v))) }
fn xml(p: &Package, part: &str) -> Option<Xml> { p.xml(part)?.ok() }

fn read_date(s: &str) -> Option<f64> {
    let (d, t) = s.split_once('T').unwrap_or((s, ""));
    let mut d = d.splitn(3, '-').map(|x| x.parse::<i64>().ok());
    let day = date_to_serial(d.next()??, d.next()??, d.next()??);
    let secs = t.trim_end_matches('Z').split(':').zip([3600.0, 60.0, 1.0]).filter_map(|(x, k)| Some(x.parse::<f64>().ok()? * k)).sum::<f64>();
    Some(day + secs / 86_400.0)
}
fn write_date(v: f64) -> String {
    let secs = ((v - v.floor()) * 86_400.0).round() as i64;
    let (y, m, d) = serial_to_date(v.floor() + (secs / 86_400) as f64).unwrap_or((1900, 1, 1));
    let s = secs % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn read_value(tag: &str, v: &str) -> Option<(Value, bool)> {
    Some((match tag {
        "s" => Value::Text(v.into()), "n" => Value::Num(v.parse().ok()?), "b" => Value::Bool(on(Some(v))), "m" => Value::Empty,
        "d" => return Some((Value::Num(read_date(v)?), true)),
        "e" => ErrorKind::ALL.into_iter().find(|k| k.as_str() == v).map_or(Value::Text(v.into()), Value::Err),
        _ => return None,
    }, false))
}
fn escape(s: &str) -> String { String::from_utf8(Xml::new("x").with("v", s).to_bytes()).ok().and_then(|t| Some(t[t.find(" v=\"")? + 4..t.rfind('"')?].to_string())).unwrap_or_default() }
fn write_value(v: &Value, date: bool) -> String {
    match v {
        Value::Empty => "<m/>".into(), Value::Num(x) if date => format!("<d v=\"{}\"/>", write_date(*x)), Value::Num(x) => format!("<n v=\"{}\"/>", full_number(*x)),
        Value::Text(t) => format!("<s v=\"{}\"/>", escape(t)), Value::Bool(b) => format!("<b v=\"{}\"/>", u8::from(*b)), Value::Err(e) => format!("<e v=\"{}\"/>", e.as_str()),
    }
}

/// The number formats of the file, by number.
fn codes(p: &Package) -> HashMap<u32, String> {
    let mut l: HashMap<u32, String> = BUILT_IN.iter().map(|x| (x.0, x.1.to_string())).collect();
    if let Some(s) = carry::part_of(p, "/styles").and_then(|s| xml(p, &s)) { for f in s.get("numFmts").iter().flat_map(|f| f.elements()) { if let (Some(i), Some(c)) = (n(f, "numFmtId"), f.attr("formatCode")) { l.insert(i, c.into()); } } }
    l
}
const BUILT_IN: [(u32, &str); 24] = [(0, "General"), (1, "0"), (2, "0.00"), (3, "#,##0"), (4, "#,##0.00"), (9, "0%"), (10, "0.00%"), (11, "0.00E+00"), (12, "# ?/?"), (13, "# ??/??"), (14, "mm-dd-yy"), (15, "d-mmm-yy"), (16, "d-mmm"), (17, "mmm-yy"), (18, "h:mm AM/PM"), (19, "h:mm:ss AM/PM"), (20, "h:mm"), (21, "h:mm:ss"), (22, "m/d/yy h:mm"), (37, "#,##0 ;(#,##0)"), (38, "#,##0 ;[Red](#,##0)"), (45, "mm:ss"), (46, "[h]:mm:ss"), (49, "@")];
fn code_number(styles: &mut Xml, f: &Format) -> u32 { code_id(styles, &write_code(f)) }
fn code_id(styles: &mut Xml, code: &str) -> u32 {
    if let Some(x) = BUILT_IN.iter().find(|x| x.1 == code) { return x.0; }
    if styles.get("numFmts").is_none() { styles.children.insert(0, Node::Element(Xml::new("numFmts"))); }
    let l = styles.get_mut("numFmts").unwrap();
    if let Some(i) = l.elements().find(|e| e.attr("formatCode") == Some(code)).and_then(|e| n(e, "numFmtId")) { return i; }
    let i = l.elements().filter_map(|e| n::<u32>(e, "numFmtId")).max().unwrap_or(163).max(163) + 1;
    l.push(Xml::new("numFmt").with("numFmtId", &i.to_string()).with("formatCode", code));
    let count = l.elements().count().to_string();
    l.set("count", &count);
    i
}

// ---- Reading ----

/// Reads the rows of the data. They can be very many, so the text is gone through once without building a tree.
fn read_rows(bytes: &[u8], cache: &mut Cache, plain: &[usize]) -> Option<()> {
    let s = std::str::from_utf8(bytes).ok()?;
    let mut known: Vec<HashMap<String, u32>> = vec![HashMap::new(); plain.len()];
    let mut dated = vec![false; plain.len()];
    // Values that are not listed with their field are added to its items.
    let (mut at, mut rows) = (usize::MAX, 0);
    for t in s[s.find("<pivotCacheRecords")? + 1..].split('<').skip(1) {
        let (tag, rest) = t.split_at(t.find([' ', '>', '/']).unwrap_or(t.len()));
        match tag {
            "r" => { at = 0; rows += 1; continue; }
            "" if rest.starts_with("/r>") => { if at != plain.len() { return None; } continue; }
            "s" | "n" | "b" | "d" | "e" | "m" | "x" => {}
            _ => continue,
        }
        let f = *plain.get(at)?;
        let v = rest.find(" v=\"").map(|i| &rest[i + 4..]).and_then(|r| r.split_once('"')).map_or("", |x| x.0);
        let c = &mut cache.fields[f];
        let i = if tag == "x" { let i: u32 = v.parse().ok()?; if i as usize >= c.items.len() { return None; } i } else {
            let text; let v = if v.contains('&') { text = Xml::parse(format!("<x v=\"{v}\"/>").as_bytes()).ok()?.attr("v")?.to_string(); &text } else { v };
            let (v, date) = read_value(tag, v)?;
            dated[at] |= date;
            if known[at].is_empty() { known[at] = c.items.iter().enumerate().map(|(i, v)| (key(v), i as u32)).collect(); }
            *known[at].entry(key(&v)).or_insert_with(|| { c.items.push(v); c.items.len() as u32 - 1 })
        };
        c.of.push(i);
        at += 1;
    }
    for (k, f) in plain.iter().enumerate() { cache.fields[*f].date |= dated[k]; }
    cache.rows = rows;
    Some(())
}

/// The data of a PivotTable, where it comes from, and why it cannot be used if so.
fn read_cache(p: &Package, wb: &Workbook, part: &str, codes: &HashMap<u32, String>) -> Option<(Arc<Cache>, Data, Option<&'static str>)> {
    let x = xml(p, part)?;
    let src = x.get("cacheSource")?;
    let mut why = None;
    let mut data = Data::default();
    if src.attr("type") != Some("worksheet") { why = Some("data that is not on a sheet"); }
    if let Some(w) = src.get("worksheetSource") {
        if w.attrs.iter().any(|a| a.0.ends_with(":id")) { data.sheet = "\u{0}".into(); } else {
            data.sheet = w.attr("sheet").unwrap_or("").into();
            data.table = w.attr("name").map(String::from);
            if let Some(a) = w.attr("ref").and_then(read_range) { data.rect = a.1; }
            if let Some((s, l)) = data.table.as_ref().and_then(|t| wb.sheets.iter().find_map(|s| s.lists.iter().find(|l| l.name == *t).map(|l| (s, l)))) { (data.sheet, data.rect) = (s.name.clone(), l.body()); }
        }
    }
    let mut cache = Cache { part: Some(part.into()), ..Cache::default() };
    let mut plain = Vec::new();
    for f in x.get("cacheFields")?.elements() {
        let mut c = Column { name: f.attr("name")?.into(), num: n(f, "numFmtId").and_then(|i: u32| codes.get(&i)).map_or(Format::default(), |c| code_format(c)), ..Column::default() };
        for i in f.get("sharedItems").iter().flat_map(|s| s.elements()) { let (v, date) = read_value(&i.name, i.attr("v").unwrap_or(""))?; c.date |= date; c.items.push(v); }
        if f.attr("databaseField").is_none_or(|v| on(Some(v))) { plain.push(cache.fields.len()); }
        if f.attr("formula").is_some() { why = Some("calculated fields"); }
        if on(f.get("sharedItems").and_then(|s| s.attr("longText"))) && c.items.iter().any(|v| matches!(v, Value::Text(t) if t.len() > 30_000)) { why = Some("very long texts"); }
        cache.fields.push(c);
    }
    let rows = p.rels(part).into_iter().find(|r| r.kind.ends_with("/pivotCacheRecords")).and_then(|r| p.parts.get(&r.target));
    match rows { Some(b) if why.is_none() => if read_rows(b, &mut cache, &plain).is_none() { why = Some("data of a kind that is not known here"); }, _ => cache.hollow = true }
    // Groups come last: they need the dates.
    if why.is_none() {
        for (i, f) in x.get("cacheFields")?.elements().enumerate() {
            let Some(g) = f.get("fieldGroup") else { continue };
            let Some(r) = g.get("rangePr") else { if g.elements().next().is_some() { why = Some("groups made by hand"); } continue };
            let base: usize = n(g, "base").unwrap_or(i);
            let by = PERIODS.iter().find(|p| Some(p.1) == r.attr("groupBy")).map(|p| p.0);
            let (Some(by), true) = (by.filter(|_| n::<f64>(r, "groupInterval").is_none_or(|v| v == 1.0) && yes(r, "autoStart") && yes(r, "autoEnd")), base < cache.fields.len()) else { why = Some("groups of a kind that is not known here"); continue };
            let texts: Vec<Value> = g.get("groupItems").iter().flat_map(|l| l.elements()).filter_map(|e| Some(read_value(&e.name, e.attr("v")?)?.0)).collect();
            let (from, to) = (r.attr("startDate").and_then(read_date), r.attr("endDate").and_then(read_date));
            let c = cache.fields[base].clone();
            let name = f.attr("name")?.to_string();
            let (from, to) = (from.unwrap_or(0.0).floor(), to.unwrap_or(0.0));
            let mut new = Group { base, by, from, to, raw: None };
            if new.texts().len() != texts.len() { why = Some("groups of a kind that is not known here"); continue; }
            let (items, of) = match c.group.as_ref().and_then(|g| g.raw.clone()) { Some(r) => r, None => (c.items, c.of) };
            let place: Vec<u32> = items.iter().map(|v| new.place(v, texts.len())).collect();
            let at = of.iter().map(|i| place[*i as usize]).collect();
            if base == i { new.raw = Some((items, of)); }
            cache.fields[i] = Column { name, items: texts, of: at, date: false, num: Format::default(), group: Some(new) };
        }
    }
    Some((Arc::new(cache), data, why))
}

fn read_field(x: &Xml, c: &Column, codes: &HashMap<u32, String>, area: &str) -> Result<Field, &'static str> {
    let kind = if c.date { "date" } else if c.items.iter().any(|v| matches!(v, Value::Num(_))) && c.items.iter().all(|v| matches!(v, Value::Num(_) | Value::Empty | Value::Err(_))) { "number" } else { "text" };
    let num = n(x, "numFmtId").and_then(|i: u32| codes.get(&i)).map(|c| code_format(c)).filter(|f| *f != Format::default()).unwrap_or(if c.date { c.num.clone() } else { Format::default() });
    let mut f = Field { name: x.attr("name").unwrap_or(&c.name).into(), kind: kind.into(), base: c.group.as_ref().map(|g| g.base), by: c.group.as_ref().map(|g| g.by), num, no_subtotal: !yes(x, "defaultSubtotal"), ..Field::default() };
    if area == "axisPage" || area.is_empty() { f.no_subtotal = false; }
    else {
        if yes(x, "showAll") && x.attr("showAll").is_some() { return Err("items without data"); }
        if on(x.attr("insertBlankRow")) { return Err("blank rows between items"); }
        if x.attrs.iter().any(|a| a.0.ends_with("Subtotal") && a.0 != "defaultSubtotal" && on(Some(&a.1))) { return Err("subtotals of a chosen kind"); }
        if !yes(x, "subtotalTop") && yes(x, "outline") && !f.no_subtotal { return Err("subtotals below the items"); }
    }
    if on(x.attr("measureFilter")) || x.attr("topAutoShow").is_some() || on(x.attr("autoShow")) { return Err("top 10 filters"); }
    let mut order = Vec::new();
    for i in x.get("items").iter().flat_map(|l| l.elements()) {
        if i.attr("t").is_some_and(|t| t != "data") { continue; }
        let Some(v) = n::<usize>(i, "x").and_then(|i| c.items.get(i)) else { return Err("items of a kind that is not known here") };
        if i.attr("n").is_some() { return Err("items with other names"); }
        let k = key(v);
        if on(i.attr("h")) { f.hidden.insert(k.clone()); }
        if i.attr("sd").is_some_and(|v| !on(Some(v))) { f.folded.insert(k.clone()); }
        order.push(k);
    }
    f.sort = match x.attr("sortType") { Some("ascending") => Some(Sort { down: false, by: None }), Some("descending") => Some(Sort { down: true, by: None }), _ => None };
    if let Some(a) = x.get("autoSortScope") {
        let r = carry::deep(a, "references").filter(|r| r.elements().count() == 1).and_then(|r| r.elements().next()).filter(|r| r.attr("field") == Some("4294967294"));
        let Some(by) = r.and_then(|r| n(r.get("x")?, "v")) else { return Err("a sort by one of the columns") };
        if let Some(s) = &mut f.sort { s.by = Some(by); }
    }
    if f.sort.is_none() { f.order = order; }
    Ok(f)
}

fn read_pivot(x: &Xml, part: &str, cache: &Arc<Cache>, source: &Data, codes: &HashMap<u32, String>) -> Result<Pivot, &'static str> {
    const BAD: &str = "settings that are not known here";
    for k in ["calculatedItems", "pivotHierarchies", "rowHierarchiesUsage", "colHierarchiesUsage"] { if x.get(k).is_some() { return Err("calculated items or a data model"); } }
    if x.get("conditionalFormats").is_some() { return Err("conditional formatting of its own"); }
    if x.get("filters").is_some_and(|f| f.elements().next().is_some()) { return Err("label, value or date filters"); }
    if on(x.attr("mergeItem")) { return Err("merged labels"); }
    let l = x.get("location").ok_or(BAD)?;
    let at = l.attr("ref").and_then(read_range).ok_or(BAD)?.1;
    let list = |name: &str, key: &str| x.get(name).map(|l| l.elements().filter_map(|f| n::<i32>(f, key)).collect::<Vec<_>>()).unwrap_or_default();
    let (rows, cols, filters) = (list("rowFields", "x"), list("colFields", "x"), list("pageFields", "fld"));
    if n::<u32>(x, "pageWrap").unwrap_or(0) > 0 && filters.len() > 1 { return Err("filters side by side"); }
    let all: Vec<&Xml> = x.get("pivotFields").ok_or(BAD)?.elements().collect();
    if all.len() != cache.fields.len() { return Err(BAD); }
    if rows.iter().rposition(|f| *f == VALUES).is_some_and(|i| i + 1 != rows.len()) { return Err("values above other row fields"); }
    let form = |compact: bool, outline: bool| if !outline { Form::Tabular } else if compact { Form::Compact } else { Form::Outline };
    let forms: BTreeSet<u8> = rows.iter().filter(|f| **f >= 0).filter_map(|f| all.get(*f as usize)).map(|f| form(yes(f, "compact"), yes(f, "outline")) as u8).collect();
    if forms.len() > 1 { return Err("a different layout for some fields"); }
    let form = match forms.first() { Some(k) => [Form::Compact, Form::Outline, Form::Tabular][*k as usize], None => form(yes(x, "compact"), yes(x, "compact") || on(x.attr("outline"))) };
    if form == Form::Tabular && rows.iter().any(|f| *f >= 0 && on(child(all[*f as usize], "extLst").and_then(|e| carry::deep(e, "pivotField")).and_then(|e| e.attr("fillDownLabels")))) { return Err("repeated labels"); }
    let mut fields = Vec::new();
    for (i, f) in all.iter().enumerate() { fields.push(read_field(f, &cache.fields[i], codes, f.attr("axis").unwrap_or(""))?); }
    for f in x.get("pageFields").iter().flat_map(|l| l.elements()) {
        let Some(i) = n::<usize>(f, "fld").filter(|i| *i < fields.len()) else { return Err(BAD) };
        let Some(k) = n::<usize>(f, "item") else { continue };
        let item = all[i].get("items").and_then(|l| l.elements().nth(k)).and_then(|e| n::<usize>(e, "x")).and_then(|x| cache.fields[i].items.get(x)).ok_or(BAD)?;
        fields[i].only = Some(key(item));
        fields[i].hidden.clear();
    }
    let mut values = Vec::new();
    for d in x.get("dataFields").iter().flat_map(|l| l.elements()) {
        let how = match d.attr("subtotal") { None => How::Sum, Some(s) => HOWS.iter().find(|h| h.1 == s).ok_or(BAD)?.0 };
        let show = match d.attr("showDataAs") { None => Show::Normal, Some(s) => SHOWS.iter().find(|h| h.1 == s).ok_or("values shown in a way that is not known here")?.0 };
        if child(d, "extLst").and_then(|e| carry::deep(e, "dataField")).is_some_and(|e| e.attr("pivotShowAs").is_some()) { return Err("values shown in a way that is not known here"); }
        let field = n::<usize>(d, "fld").filter(|f| *f < fields.len()).ok_or(BAD)?;
        values.push(Measure { field, how, show, name: d.attr("name").unwrap_or(&fields[field].name).into(), num: n(d, "numFmtId").and_then(|i: u32| codes.get(&i)).map_or(Format::default(), |c| code_format(c)) });
    }
    let style = x.get("pivotTableStyleInfo");
    let flag = |k: &str| on(style.and_then(|s| s.attr(k)));
    let known: BTreeSet<i32> = (0..fields.len() as i32).chain([VALUES]).collect();
    if rows.iter().chain(&cols).chain(&filters).any(|f| !known.contains(f)) { return Err(BAD); }
    Ok(Pivot {
        name: x.attr("name").unwrap_or("PivotTable").into(), r: at.r0, c: at.c0, source: source.clone(), fields, rows, cols, filters, values, form,
        right_totals: yes(x, "colGrandTotals"), below_totals: yes(x, "rowGrandTotals"), style: style.and_then(|s| s.attr("name")).unwrap_or("").into(),
        row_heads: flag("showRowHeaders"), col_heads: flag("showColHeaders"), row_bands: flag("showRowStripes"), col_bands: flag("showColStripes"),
        fixed: None, cache: cache.clone(), shape: Default::default(), file: File { part: Some(part.into()), attrs: x.attrs.clone(), ..File::default() },
    })
}

/// Finds the PivotTables of the file.
pub(crate) fn read(o: &Origin, wb: &mut Workbook) {
    let p = &o.pkg;
    let mut caches: BTreeMap<String, Option<(Arc<Cache>, Data, Option<&'static str>)>> = BTreeMap::new();
    let mut numbers = None;
    let sliced = crate::slicers::pivot_fields(p);
    for (name, part, _) in &o.sheets {
        let Some(s) = wb.sheet_index(name) else { continue };
        for r in p.rels(part).into_iter().filter(|r| r.kind.ends_with("/pivotTable")) {
            let Some(x) = xml(p, &r.target) else { continue };
            let Some(at) = x.get("location").and_then(|l| read_range(l.attr("ref")?)).map(|a| a.1) else { continue };
            let codes = numbers.get_or_insert_with(|| codes(p));
            let from = p.rels(&r.target).into_iter().find(|r| r.kind.ends_with("/pivotCacheDefinition")).map(|r| r.target).unwrap_or_default();
            let cache = caches.entry(from.clone()).or_insert_with(|| read_cache(p, wb, &from, codes));
            let made = match cache { Some((_, _, Some(why))) => Err(*why), Some((c, d, None)) => read_pivot(&x, &r.target, c, d, codes), None => Err("data that is not known here") };
            let mut made = made.and_then(|mut m| {
                // Excel remembers what was hidden in a field that is not used, but filters by it only through a slicer.
                let used: BTreeSet<i32> = m.rows.iter().chain(&m.cols).chain(&m.filters).copied().collect();
                for (i, f) in m.fields.iter_mut().enumerate() { if !used.contains(&(i as i32)) && !sliced.contains(&(m.name.clone(), m.cache.fields[i].name.clone())) { f.hidden.clear(); } }
                if m.settle(at) { Ok(m) } else { Err("a layout that is not known here") }
            });
            if made.is_err() && cache.as_ref().is_some_and(|c| c.0.hollow) && cache.as_ref().is_some_and(|c| c.2.is_none()) { made = read_pivot(&x, &r.target, &cache.as_ref().unwrap().0, &cache.as_ref().unwrap().1, codes).map(|mut m| { m.assume(at); m }); }
            let pivot = made.unwrap_or_else(|why| {
                let (above, cache) = (n::<u32>(x.get("location").unwrap(), "rowPageCount").map_or(0, |n| n + 1), Arc::new(Cache { part: Some(from.clone()), ..Cache::default() }));
                let mut m = Pivot { name: x.attr("name").unwrap_or("PivotTable").into(), r: at.r0, c: at.c0, source: Data::default(), fields: vec![], rows: vec![], cols: vec![], filters: vec![], values: vec![], form: Form::Compact, right_totals: true, below_totals: true, style: String::new(), row_heads: false, col_heads: false, row_bands: false, col_bands: false, fixed: Some(why.into()), cache, shape: Default::default(), file: File { part: Some(r.target.clone()), ..File::default() } };
                m.assume(at);
                Arc::get_mut(&mut m.shape).unwrap().above = above;
                m
            });
            wb.sheet_mut(s).pivots.push(pivot);
        }
    }
}

// ---- Writing ----

/// The parts of a sheet that are PivotTables.
fn pivot_rels(p: &Package, part: &str) -> Vec<String> { p.rels(part).into_iter().filter(|r| r.kind.ends_with("/pivotTable")).map(|r| r.target).collect() }

/// Styles are numbered again when the file is written, so what stays has to follow.
fn renumber(p: &mut Package, wb: &Workbook, styles: &mut Xml) {
    let Some(old) = wb.origin.as_ref().map(|o| codes(&o.pkg)) else { return };
    for k in p.parts.keys().filter(|k| (k.starts_with("xl/pivotTables/") || k.starts_with("xl/pivotCache/pivotCacheDefinition")) && k.ends_with(".xml")).cloned().collect::<Vec<_>>() {
        let Some(mut x) = xml(p, &k) else { continue };
        let was = x.clone();
        carry::each_mut(&mut x, &mut |e| if let Some(c) = n::<u32>(e, "numFmtId").filter(|i| *i > 49).and_then(|i| old.get(&i)) { let i = code_id(styles, c); e.set("numFmtId", &i.to_string()); });
        if x != was { p.set_xml(&k, &x); }
    }
}

/// Brings the PivotTables up to date. Those that did not change stay as they are in the file.
pub(crate) fn write(p: &mut Package, wb: &Workbook, parts: &[String], styles: &mut Xml) {
    renumber(p, wb, styles);
    let mut gone = false;
    for (i, part) in parts.iter().enumerate() {
        for t in pivot_rels(p, part) { if !wb.sheets[i].pivots.iter().any(|x| x.file.part.as_ref() == Some(&t)) { drop_rel(p, part, &t); gone = true; } }
    }
    let all: Vec<(usize, &Pivot)> = wb.sheets.iter().enumerate().flat_map(|(i, s)| s.pivots.iter().map(move |x| (i, x))).collect();
    if !gone && all.iter().all(|(_, x)| !x.file.touched) { return; }
    let mut done: Vec<(*const Cache, String, u32)> = Vec::new();
    for (i, x) in &all {
        if !x.file.touched || x.fixed.is_some() { continue; }
        let (to, id) = match done.iter().find(|d| d.0 == Arc::as_ptr(&x.cache)) {
            Some(d) => (d.1.clone(), d.2),
            None => { let users: Vec<&Pivot> = all.iter().filter(|a| Arc::ptr_eq(&a.1.cache, &x.cache)).map(|a| a.1).collect(); let (to, id) = write_cache(p, wb, &users, styles); done.push((Arc::as_ptr(&x.cache), to.clone(), id)); (to, id) }
        };
        let part = x.file.part.clone().filter(|t| p.parts.contains_key(t)).unwrap_or_else(|| {
            let t = p.free_name("xl/pivotTables/pivotTable", ".xml");
            p.set_type(&t, &format!("{KIND}.pivotTable+xml"));
            p.add_rel(&parts[*i], &format!("{REL}/pivotTable"), &t, false);
            t
        });
        let old = xml(p, &part);
        let new = write_pivot(wb, x, old, id, styles);
        p.set_xml(&part, &new);
        for r in p.rels(&part) { if r.kind.ends_with("/pivotCacheDefinition") && r.target != to { drop_rel(p, &part, &r.target); } }
        if p.rels(&part).iter().all(|r| r.target != to) { p.add_rel(&part, &format!("{REL}/pivotCacheDefinition"), &to, false); }
    }
    prune(p, parts);
}
/// Takes data that no PivotTable uses any more out of the workbook.
fn prune(p: &mut Package, parts: &[String]) {
    let used: BTreeSet<String> = parts.iter().flat_map(|s| pivot_rels(p, s)).flat_map(|t| p.rels(&t)).map(|r| r.target).collect();
    let dead: Vec<ooxml::Rel> = p.rels(BOOK).into_iter().filter(|r| r.kind.ends_with("/pivotCacheDefinition") && !used.contains(&r.target)).collect();
    if dead.is_empty() { return; }
    if let Some(mut w) = xml(p, BOOK) {
        if let Some(l) = w.get_mut("pivotCaches") { l.children.retain(|c| !matches!(c, Node::Element(e) if e.attrs.iter().any(|a| a.0.ends_with(":id") && dead.iter().any(|d| d.id == a.1)))); }
        if w.get("pivotCaches").is_some_and(|l| l.elements().next().is_none()) { w.remove("pivotCaches"); }
        p.set_xml(BOOK, &w);
    }
    for d in dead { drop_rel(p, BOOK, &d.target); }
}

/// Which fields have their items listed, because a PivotTable refers to them by number.
fn listed(wb: &Workbook, users: &[&Pivot]) -> Vec<bool> {
    let c = &users[0].cache;
    (0..c.fields.len()).map(|f| c.fields.iter().any(|g| g.group.as_ref().is_some_and(|g| g.base == f)) || users.iter().any(|x| lists(wb, x, f))).collect()
}
fn lists(wb: &Workbook, x: &Pivot, f: usize) -> bool { let k = f as i32; x.rows.contains(&k) || x.cols.contains(&k) || x.filters.contains(&k) || !x.fields[f].hidden.is_empty() || wb.pivot_sliced(&x.name).contains(&x.cache.fields[f].name) }

fn shared_items(items: &[Value], date: bool, list: bool) -> Xml {
    let mut x = Xml::new("sharedItems");
    let nums: Vec<f64> = items.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }).collect();
    let (blank, text) = (items.contains(&Value::Empty), items.iter().any(|v| matches!(v, Value::Text(_) | Value::Bool(_) | Value::Err(_))));
    let mut set = |k: &str, v: &str| x.set(k, v);
    if !text {
        if !blank && !nums.is_empty() { set("containsSemiMixedTypes", "0"); }
        if nums.is_empty() && blank || date { set("containsNonDate", "0"); }
        if date && !nums.is_empty() { set("containsDate", "1"); }
        if blank || !nums.is_empty() { set("containsString", "0"); }
    } else if date && !nums.is_empty() { set("containsDate", "1"); }
    if blank { set("containsBlank", "1"); }
    if text && !nums.is_empty() { set("containsMixedTypes", "1"); }
    if !nums.is_empty() {
        let (lo, hi) = nums.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, n| (a.0.min(*n), a.1.max(*n)));
        if date { set("minDate", &write_date(lo)); set("maxDate", &write_date(if hi.fract() == 0.0 { hi + 1.0 } else { hi })); } else {
            set("containsNumber", "1");
            if nums.iter().all(|n| n.fract() == 0.0) { set("containsInteger", "1"); }
            set("minValue", &full_number(lo)); set("maxValue", &full_number(hi));
        }
    }
    if list {
        set("count", &items.len().to_string());
        if items.iter().any(|v| matches!(v, Value::Text(t) if t.chars().count() > 255)) { set("longText", "1"); }
        for v in items { if let Ok(e) = Xml::parse(write_value(v, date).as_bytes()) { x.push(e); } }
    }
    x
}

fn write_cache(p: &mut Package, wb: &Workbook, users: &[&Pivot], styles: &mut Xml) -> (String, u32) {
    let (c, source) = (&users[0].cache, &users[0].source);
    let list = listed(wb, users);
    let old = c.part.as_ref().and_then(|t| xml(p, t));
    let mut x = old.clone().unwrap_or_else(|| Xml::new("pivotCacheDefinition").with("xmlns", MAIN).with("xmlns:r", REL).with("createdVersion", "8").with("refreshedVersion", "8").with("minRefreshableVersion", "3"));
    if c.touched || old.is_none() {
        x.set("refreshedDate", &full_number(crate::workbook::now_serial()));
        for k in ["refreshOnLoad", "invalid"] { x.unset(k); }
    }
    if !c.hollow { x.set("recordCount", &c.rows.to_string()); }
    let mut src = Xml::new("worksheetSource");
    if source.sheet == "\u{0}" { src = x.at("cacheSource/worksheetSource").cloned().unwrap_or(src); }
    else if let Some(t) = &source.table { src.set("name", t); } else { src.set("ref", &write_range(source.rect, "")); src.set("sheet", &source.sheet); }
    let src = Xml::new("cacheSource").with("type", "worksheet").child(src);
    let mut fields = Xml::new("cacheFields").with("count", &c.fields.len().to_string());
    for (i, f) in c.fields.iter().enumerate() {
        let id = if f.num == Format::default() || f.group.is_some() && !f.date && f.group.as_ref().is_some_and(|g| g.raw.is_none()) { 0 } else if f.date || f.items.iter().any(|v| matches!(v, Value::Num(_))) || f.group.is_some() { code_number(styles, &f.num) } else { 0 };
        let mut e = Xml::new("cacheField").with("name", &f.name).with("numFmtId", &id.to_string());
        let mut group = Xml::new("fieldGroup");
        // A date field names the last of the groups above it.
        let above = c.fields.iter().enumerate().rev().find(|(k, g)| *k != i && g.group.as_ref().is_some_and(|g| g.base == i)).map(|x| x.0);
        match &f.group {
            None => { e.push(shared_items(&f.items, f.date, list[i])); if let Some(a) = above { group.set("par", &a.to_string()); e.push(group); } }
            Some(g) => {
                match &g.raw { Some((items, _)) => e.push(shared_items(items, true, true)), None => e.set("databaseField", "0") }
                if let Some(a) = above { group.set("par", &a.to_string()); }
                group.set("base", &g.base.to_string());
                let by = PERIODS.iter().find(|p| p.0 == g.by).unwrap().1;
                group.push(Xml::new("rangePr").with("groupBy", by).with("startDate", &write_date(g.from)).with("endDate", &write_date(g.to)));
                let mut l = Xml::new("groupItems").with("count", &f.items.len().to_string());
                for v in &f.items { if let Value::Text(t) = v { l.push(Xml::new("s").with("v", t)); } }
                group.push(l);
                e.push(group);
            }
        }
        fields.push(e);
    }
    for (k, new) in [("cacheSource", src), ("cacheFields", fields)] { match x.get_mut(k) { Some(e) => *e = new, None => x.push(new) } }
    let part = c.part.clone().filter(|_| old.is_some()).unwrap_or_else(|| { let t = p.free_name("xl/pivotCache/pivotCacheDefinition", ".xml"); p.set_type(&t, &format!("{KIND}.pivotCacheDefinition+xml")); t });
    if !c.hollow {
        let plain: Vec<usize> = (0..c.fields.len()).filter(|f| c.fields[*f].group.as_ref().is_none_or(|g| g.raw.is_some())).collect();
        let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<pivotCacheRecords xmlns=\"{MAIN}\" xmlns:r=\"{REL}\" count=\"{}\">", c.rows);
        let words: Vec<Vec<String>> = plain.iter().map(|f| { let c = &c.fields[*f]; if list[*f] || c.group.is_some() { vec![] } else { c.items.iter().map(|v| write_value(v, c.date)).collect() } }).collect();
        for r in 0..c.rows {
            s.push_str("<r>");
            for (f, w) in plain.iter().zip(&words) {
                let c = &c.fields[*f];
                let i = c.group.as_ref().and_then(|g| g.raw.as_ref()).map_or(&c.of, |r| &r.1)[r];
                if list[*f] || c.group.is_some() { s.push_str("<x v=\""); s.push_str(&i.to_string()); s.push_str("\"/>"); } else { s.push_str(&w[i as usize]); }
            }
            s.push_str("</r>");
        }
        s.push_str("</pivotCacheRecords>");
        let have = p.rels(&part).into_iter().find(|r| r.kind.ends_with("/pivotCacheRecords"));
        let rows = have.as_ref().map(|r| r.target.clone()).unwrap_or_else(|| { let t = p.free_name("xl/pivotCache/pivotCacheRecords", ".xml"); p.set_type(&t, &format!("{KIND}.pivotCacheRecords+xml")); t });
        p.parts.insert(rows.clone(), s.into_bytes());
        if have.is_none() { let id = p.add_rel(&part, &format!("{REL}/pivotCacheRecords"), &rows, false); x.set("r:id", &id); x.unset("saveData"); }
    }
    p.set_xml(&part, &x);
    (part.clone(), cache_number(p, &part))
}
/// The number of the data in the workbook, which it gets here if it is new.
fn cache_number(p: &mut Package, part: &str) -> u32 {
    let Some(mut w) = xml(p, BOOK) else { return 0 };
    let rels = p.rels(BOOK);
    let ids: Vec<(u32, String)> = w.get("pivotCaches").map(|l| l.elements().filter_map(|e| Some((n(e, "cacheId")?, e.attrs.iter().find(|a| a.0.ends_with(":id"))?.1.clone()))).collect()).unwrap_or_default();
    if let Some(i) = ids.iter().find(|i| rels.iter().any(|r| r.id == i.1 && r.target == part)) { return i.0; }
    let id = ids.iter().map(|i| i.0).max().unwrap_or(0) + 1;
    let rel = p.add_rel(BOOK, &format!("{REL}/pivotCacheDefinition"), part, false);
    w.set("xmlns:r", REL);
    if w.get("pivotCaches").is_none() {
        let at = w.children.iter().rposition(|c| matches!(c, Node::Element(e) if ["sheets", "functionGroups", "externalReferences", "definedNames", "calcPr", "oleSize", "customWorkbookViews"].contains(&e.name.as_str()))).map_or(w.children.len(), |i| i + 1);
        w.children.insert(at, Node::Element(Xml::new("pivotCaches")));
    }
    w.get_mut("pivotCaches").unwrap().push(Xml::new("pivotCache").with("cacheId", &id.to_string()).with("r:id", &rel));
    p.set_xml(BOOK, &w);
    id
}

fn write_pivot(wb: &Workbook, x: &Pivot, old: Option<Xml>, id: u32, styles: &mut Xml) -> Xml {
    let at = |v: usize| Xml::new("x").with("v", &v.to_string());
    let bare = |v: usize| if v == 0 { Xml::new("x") } else { at(v) };
    let mut d = Xml::new("pivotTableDefinition");
    d.attrs = x.file.attrs.clone();
    if d.attrs.is_empty() {
        d = d.with("xmlns", MAIN).with("name", "").with("cacheId", "");
        for (k, v) in [("applyNumberFormats", "0"), ("applyBorderFormats", "0"), ("applyFontFormats", "0"), ("applyPatternFormats", "0"), ("applyAlignmentFormats", "0"), ("applyWidthHeightFormats", "1"), ("dataCaption", "Values"), ("updatedVersion", "8"), ("minRefreshableVersion", "3"), ("useAutoFormatting", "1"), ("itemPrintTitles", "1"), ("createdVersion", "8"), ("indent", "0"), ("multipleFieldFilters", "0")] { d.set(k, v); }
    }
    d.set("name", &x.name);
    d.set("cacheId", &id.to_string());
    let mut flag = |k: &str, v: Option<&str>| match v { Some(v) => d.set(k, v), None => d.unset(k) };
    flag("dataOnRows", x.rows.contains(&VALUES).then_some("1"));
    let place = x.cols.iter().position(|f| *f == VALUES).filter(|i| i + 1 < x.cols.len()).map(|i| i.to_string());
    flag("dataPosition", place.as_deref());
    flag("rowGrandTotals", (!x.below_totals).then_some("0"));
    flag("colGrandTotals", (!x.right_totals).then_some("0"));
    let (compact, outline) = (x.form == Form::Compact, x.form != Form::Tabular);
    flag("compact", (!compact).then_some("0")); flag("compactData", (!compact).then_some("0"));
    flag("outline", (x.form != Form::Tabular && !compact).then_some("1").or(d_outline(x)));
    flag("outlineData", (x.form != Form::Tabular && !compact).then_some("1").or(d_outline(x)));

    let s = &x.shape;
    let flat = x.cols.is_empty() || x.cols == [VALUES];
    let bare_filters = s.rows == 1 && s.heads == 0;
    let body = Rect { r0: x.r, c0: x.c, r1: x.r + s.rows - 1, c1: x.c + s.cols - 1 };
    let mut l = Xml::new("location").with("ref", &crate::parts::sqref(&[body]))
        .with("firstHeaderRow", if bare_filters || x.cols == [VALUES] { "0" } else { "1" }).with("firstDataRow", &if bare_filters { 0 } else if flat { 1 } else { s.heads }.to_string()).with("firstDataCol", &s.labels.to_string());
    if !x.filters.is_empty() { l.set("rowPageCount", &x.filters.len().to_string()); l.set("colPageCount", "1"); }
    d.push(l);

    // The place of each item in the list of its field, which rows and columns name it by.
    let mut spots: HashMap<usize, HashMap<u32, usize>> = HashMap::new();
    let mut fields = Xml::new("pivotFields").with("count", &x.fields.len().to_string());
    for (i, f) in x.fields.iter().enumerate() {
        let k = i as i32;
        let mut e = Xml::new("pivotField");
        if f.name != x.cache.fields[i].name { e.set("name", &f.name); }
        let axis = if x.rows.contains(&k) { "axisRow" } else if x.cols.contains(&k) { "axisCol" } else if x.filters.contains(&k) { "axisPage" } else { "" };
        if !axis.is_empty() { e.set("axis", axis); }
        if x.values.iter().any(|m| m.field == i) { e.set("dataField", "1"); }
        if !compact { e.set("compact", "0"); }
        if f.num != Format::default() { e.set("numFmtId", &code_number(styles, &f.num).to_string()); }
        if !outline { e.set("outline", "0"); }
        if axis == "axisPage" && !f.hidden.is_empty() { e.set("multipleItemSelectionAllowed", "1"); }
        e.set("showAll", "0");
        if let Some(s) = f.sort { e.set("sortType", if s.down { "descending" } else { "ascending" }); }
        if f.no_subtotal { e.set("defaultSubtotal", "0"); }
        let grouped = x.cache.fields.iter().any(|g| g.group.as_ref().is_some_and(|g| g.base == i && g.raw.is_none()));
        if lists(wb, x, i) || grouped {
            let order = x.sorted(i);
            let mut l = Xml::new("items").with("count", &(order.len() + usize::from(!f.no_subtotal)).to_string());
            for n in &order {
                let k = key(&x.cache.fields[i].items[*n as usize]);
                let mut e = Xml::new("item");
                if f.hidden.contains(&k) { e.set("h", "1"); }
                if f.folded.contains(&k) { e.set("sd", "0"); }
                l.push(e.with("x", &n.to_string()));
            }
            if !f.no_subtotal { l.push(Xml::new("item").with("t", "default")); }
            e.push(l);
            spots.insert(i, order.into_iter().enumerate().map(|(i, n)| (n, i)).collect());
        }
        if let Some(by) = f.sort.and_then(|s| s.by) {
            e.push(Xml::new("autoSortScope").child(Xml::new("pivotArea").with("dataOnly", "0").with("outline", "0").with("fieldPosition", "0").child(Xml::new("references").with("count", "1")
                .child(Xml::new("reference").with("field", "4294967294").with("count", "1").with("selected", "0").child(at(by))))));
        }
        fields.push(e);
    }
    d.push(fields);
    let g = x.grid();
    let items = |name: &str, dims: &[i32], lines: &[Line]| {
        let mut l = Xml::new(name).with("count", &lines.len().to_string());
        let inside = dims.contains(&VALUES);
        for line in lines {
            let mut e = Xml::new("i");
            let mut from = line.from;
            match line.kind { Kind::Sub => e.set("t", "default"), Kind::Grand => { e.set("t", "grand"); from = 0; } Kind::Only => { l.push(e); continue; } _ => {} }
            if from > 0 { e.set("r", &from.to_string()); }
            if inside && line.val > 0 && !matches!(line.kind, Kind::Head(_)) { e.set("i", &line.val.to_string()); }
            for (k, key) in line.keys.iter().enumerate().skip(from) {
                e.push(if line.kind == Kind::Grand { Xml::new("x") } else if *key < 0 { at(1_048_832) } else if dims[k] == VALUES { bare(*key as usize) } else { bare(spots.get(&(dims[k] as usize)).and_then(|s| s.get(&(*key as u32))).copied().unwrap_or(0)) });
            }
            l.push(e);
        }
        l
    };
    let empty = x.rows.is_empty() && x.cols.is_empty() && x.values.is_empty();
    let named = |name: &str, dims: &[i32]| { let mut l = Xml::new(name).with("count", &dims.len().to_string()); for f in dims { l.push(Xml::new("field").with("x", &f.to_string())); } l };
    if !x.rows.is_empty() { d.push(named("rowFields", &x.rows)); }
    if !empty { d.push(items("rowItems", &x.rows, &g.rows)); }
    if !x.cols.is_empty() { d.push(named("colFields", &x.cols)); }
    if !empty { d.push(items("colItems", &x.cols, &g.cols)); }
    if !x.filters.is_empty() {
        let mut l = Xml::new("pageFields").with("count", &x.filters.len().to_string());
        for f in &x.filters {
            let i = *f as usize;
            let mut e = Xml::new("pageField").with("fld", &f.to_string());
            if let Some(n) = x.fields[i].only.as_ref().and_then(|k| x.cache.fields[i].items.iter().position(|v| key(v) == *k)) { e.set("item", &spots[&i][&(n as u32)].to_string()); }
            l.push(e.with("hier", "-1"));
        }
        d.push(l);
    }
    if !x.values.is_empty() {
        let mut l = Xml::new("dataFields").with("count", &x.values.len().to_string());
        for m in &x.values {
            let mut e = Xml::new("dataField").with("name", &m.name).with("fld", &m.field.to_string());
            if m.how != How::Sum { e.set("subtotal", HOWS.iter().find(|h| h.0 == m.how).unwrap().1); }
            if m.show != Show::Normal { e.set("showDataAs", SHOWS.iter().find(|h| h.0 == m.show).unwrap().1); }
            e = e.with("baseField", "0").with("baseItem", "0");
            let num = x.shown_as(m);
            if num != Format::default() { e.set("numFmtId", &code_number(styles, &num).to_string()); }
            l.push(e);
        }
        d.push(l);
    }
    // Looks that Excel keeps for parts of the table name items by number, so they stay only while those are the same.
    let same = old.as_ref().is_some_and(|o| o.get("pivotFields") == d.get("pivotFields") && ["rowFields", "colFields", "dataFields"].iter().all(|k| o.get(k).map(|x| x.elements().count()) == d.get(k).map(|x| x.elements().count())));
    if let Some(f) = old.as_ref().filter(|_| same) { for k in ["formats", "chartFormats"] { if let Some(e) = f.get(k) { d.push(e.clone()); } } }
    let on = |b: bool| if b { "1" } else { "0" };
    let mut style = Xml::new("pivotTableStyleInfo");
    if !x.style.is_empty() { style.set("name", &x.style); }
    d.push(style.with("showRowHeaders", on(x.row_heads)).with("showColHeaders", on(x.col_heads)).with("showRowStripes", on(x.row_bands)).with("showColStripes", on(x.col_bands)).with("showLastColumn", "1"));
    if let Some(e) = old.as_ref().and_then(|o| o.get("extLst")) { d.push(e.clone()); }
    d
}
/// The outline marks of a compact table stay as the file has them.
fn d_outline(x: &Pivot) -> Option<&str> { (x.form == Form::Compact).then(|| x.file.attrs.iter().find(|a| a.0 == "outline").map(|a| a.1.as_str())).flatten() }

/// The cells with a button, which Excel finds by their style.
pub(crate) fn buttons(wb: &Workbook, i: usize) -> (Vec<(u32, u32)>, Vec<Rect>) {
    let l: Vec<&Pivot> = wb.sheets[i].pivots.iter().filter(|p| p.file.touched).collect();
    (l.iter().flat_map(|p| { let a = p.area(); p.shape.buttons.iter().map(move |b| (a.r0 + b.r, a.c0 + b.c)) }).collect(), l.iter().map(|p| p.area()).collect())
}
