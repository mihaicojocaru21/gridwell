//! What an opened file holds that the spreadsheet library does not keep. The original parts stay in memory;
//! saving starts from them and changes only what the user changed.
use crate::formula::{self, Fix, Shift};
use crate::parts::{areas, slices, sqref};
use crate::structure::{shift_rect, Op};
use crate::workbook::{Rect, Workbook};
use ooxml::{Node, Package, Xml};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

pub(crate) struct Origin {
    /// Every part of the file; sheets are without their cells.
    pub pkg: Package,
    /// The name and part of each sheet, and whether it has cells (a chart sheet has none).
    pub sheets: Vec<(String, String, bool)>,
    kept: Vec<Vec<Kept>>,
    /// Which objects of each sheet's drawing Gridwell shows itself, by their place in it.
    pub shown: Vec<BTreeSet<usize>>,
    /// The slicers of each sheet that Gridwell shows, by name.
    pub slicers: Vec<BTreeSet<String>>,
    pub tables: BTreeMap<u32, String>,
}
/// Marks on a cell and its style that the library drops.
struct Kept { r: u32, c: u32, legacy: bool, rich: Option<String>, look: Option<Arc<Extra>> }
type Attrs = Vec<(String, String)>;
#[derive(PartialEq)]
struct Extra { xf: Attrs, align: Attrs }

pub(crate) fn local(x: &Xml) -> &str { local_name(&x.name) }
fn local_name(n: &str) -> &str { n.rsplit_once(':').map_or(n, |x| x.1) }
/// The first child with this name, whatever its prefix.
pub(crate) fn child<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { x.elements().find(|e| local(e) == name) }
pub(crate) fn child_mut<'a>(x: &'a mut Xml, name: &str) -> Option<&'a mut Xml> { x.elements_mut().find(|e| local(e) == name) }
pub(crate) fn follow<'a>(x: &'a Xml, path: &str) -> Option<&'a Xml> { path.split('/').try_fold(x, child) }
/// The first element with this name at any depth.
pub(crate) fn deep<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { if local(x) == name { Some(x) } else { x.elements().find_map(|e| deep(e, name)) } }
pub(crate) fn each_mut(x: &mut Xml, f: &mut dyn FnMut(&mut Xml)) { f(x); for e in x.elements_mut() { each_mut(e, f); } }
fn set_text(x: &mut Xml, t: &str) { x.children = vec![Node::Text(t.into())]; }
pub(crate) fn num_of(x: &Xml, name: &str) -> Option<u32> { child(x, name)?.content().trim().parse().ok() }

fn cell_at(s: &str) -> Option<(u32, u32)> { crate::xlsx::read_range(s).map(|x| (x.1.r0, x.1.c0)) }
pub(crate) fn attr<'a>(tag: &'a str, k: &str) -> Option<&'a str> { let i = tag.find(&format!(" {k}=\""))? + k.len() + 3; tag[i..].split_once('"').map(|x| x.0) }

/// Reads the marks from the text of a sheet's cells.
fn scan(cells: &str, looks: &[Option<Arc<Extra>>]) -> Vec<Kept> {
    let styled = looks.iter().any(Option::is_some);
    if !styled && !cells.contains(" vm=\"") && !cells.contains(" t=\"array\"") { return vec![]; }
    let mut out = Vec::new();
    for (i, _) in cells.match_indices("<c ") {
        let Some(end) = cells[i..].find('>').map(|e| e + i) else { break };
        let tag = &cells[i..end];
        let look = attr(tag, "s").filter(|_| styled).and_then(|s| looks.get(s.parse::<usize>().ok()?)?.clone());
        let rest = &cells[end + 1..];
        let legacy = !tag.contains(" cm=\"") && rest.starts_with("<f ") && rest.find('>').is_some_and(|e| rest[..e].contains(" t=\"array\""));
        let rich = attr(tag, "vm").map(String::from);
        if !legacy && look.is_none() && rich.is_none() { continue; }
        if let Some((r, c)) = attr(tag, "r").and_then(cell_at) { out.push(Kept { r, c, legacy, rich, look }); }
    }
    out
}

impl Origin {
    pub fn new(mut pkg: Package) -> Origin {
        let pick = |x: Option<&Xml>, names: &[&str]| x.map(|x| x.attrs.iter().filter(|a| names.contains(&a.0.as_str())).cloned().collect::<Attrs>()).unwrap_or_default();
        let looks: Vec<Option<Arc<Extra>>> = part_of(&pkg, "/styles").and_then(|p| pkg.xml(&p)).and_then(Result::ok).and_then(|s| s.get("cellXfs").map(|x| x.all("xf").map(|x| {
            let e = Extra { xf: pick(Some(x), &["quotePrefix", "pivotButton"]), align: pick(x.get("alignment"), &["shrinkToFit", "readingOrder", "justifyLastLine", "relativeIndent"]) };
            (!e.xf.is_empty() || !e.align.is_empty()).then(|| Arc::new(e))
        }).collect())).unwrap_or_default();
        let rels = pkg.rels("xl/workbook.xml");
        let mut o = Origin { sheets: vec![], kept: vec![], shown: vec![], slicers: vec![], tables: BTreeMap::new(), pkg: Package::default() };
        for (name, part) in crate::parts::sheet_parts(&pkg) {
            let grid = rels.iter().any(|r| r.target == part && r.kind.ends_with("/worksheet"));
            let mut kept = Vec::new();
            if let Some(mut x) = pkg.parts.get(&part).filter(|_| grid).and_then(|b| slices(b)) {
                kept = scan(&x.cells, &looks);
                x.cells = "<sheetData/>".into();
                pkg.parts.insert(part.clone(), x.join());
            }
            o.sheets.push((name, part, grid));
            o.kept.push(kept);
            o.shown.push(BTreeSet::new());
            o.slicers.push(BTreeSet::new());
        }
        for part in crate::parts::table_parts(&pkg) { if let Some(id) = pkg.xml(&part).and_then(Result::ok).and_then(|t| t.attr("id")?.parse().ok()) { o.tables.insert(id, part); } }
        o.pkg = pkg;
        o
    }
}

/// The part that the workbook refers to for this kind of content.
pub(crate) fn part_of(p: &Package, kind: &str) -> Option<String> { p.rels("xl/workbook.xml").into_iter().find(|r| r.kind.ends_with(kind)).map(|r| r.target) }

// ---- What happened to the sheets since ----

enum Step { Shift(Shift), Rename(String), Drop }
/// The changes since the file was opened, to bring what it says about cells up to date.
pub(crate) struct Trail { steps: Vec<(usize, String, Step)>, /** For each sheet as it is now, its place in the file. */ pub now: Vec<Option<usize>> }
impl Trail {
    pub fn is_still(&self) -> bool { self.steps.is_empty() }
    pub fn new(wb: &Workbook) -> Trail {
        let Some(o) = &wb.origin else { return Trail { steps: vec![], now: vec![None; wb.sheets.len()] } };
        let n = o.sheets.len();
        let mut l: Vec<(usize, String)> = o.sheets.iter().enumerate().map(|(i, s)| (i, s.0.clone())).collect();
        let (mut steps, mut next) = (Vec::new(), n);
        for op in &wb.ops {
            match op {
                Op::Shift(s, sh) => steps.push((l[*s].0, l[*s].1.clone(), Step::Shift(*sh))),
                Op::AddSheet(name) => { l.push((next, name.clone())); next += 1; }
                Op::Rename(s, name) => { let old = std::mem::replace(&mut l[*s].1, name.clone()); steps.push((l[*s].0, old, Step::Rename(name.clone()))); }
                Op::DropSheet(s) => { let x = l.remove(*s); steps.push((x.0, x.1, Step::Drop)); }
                Op::Move(a, b) => { let x = l.remove(*a); l.insert(*b, x); }
            }
        }
        Trail { steps, now: l.into_iter().map(|x| Some(x.0).filter(|i| *i < n)).collect() }
    }
    fn shifts(&self, id: usize) -> impl Iterator<Item = &Shift> { self.steps.iter().filter_map(move |s| match &s.2 { Step::Shift(sh) if s.0 == id => Some(sh), _ => None }) }
    pub fn formula(&self, f: &str, home: Option<usize>) -> String {
        let mut f = f.to_string();
        for (id, name, step) in &self.steps {
            let how = match step { Step::Shift(sh) => Fix::Shift(*sh), Step::Rename(n) => Fix::Rename(n), Step::Drop => Fix::DropSheet };
            if let Some(n) = formula::fix(&f, home == Some(*id), name, how) { f = n; }
        }
        f
    }
    pub fn rect(&self, a: Rect, id: usize) -> Option<Rect> { self.shifts(id).try_fold(a, |a, sh| shift_rect(sh, a)) }
    fn pieces(&self, l: Vec<Rect>, id: usize) -> Vec<Rect> { self.shifts(id).fold(l, |l, sh| l.into_iter().flat_map(|a| crate::structure::shift_area(sh, a)).collect()) }
    pub fn cell(&self, r: u32, c: u32, id: usize) -> Option<(u32, u32)> { self.shifts(id).try_fold((r, c), |(r, c), sh| sh.cell(r, c)) }
    /// Where the corner of an object goes: it stays at the edge of what was deleted.
    pub fn corner(&self, r: u32, c: u32, id: usize) -> (u32, u32) { self.shifts(id).filter(|sh| sh.whole()).fold((r, c), |(r, c), sh| if sh.rows { (sh.one(r).unwrap_or(sh.at), c) } else { (r, sh.one(c).unwrap_or(sh.at)) }) }

    /// Brings the cells and formulas inside an element up to date. False when nothing is left of what it is about.
    pub fn tidy(&self, x: &mut Xml, id: usize) -> bool {
        if self.steps.is_empty() { return true; }
        let name = local(x).to_string();
        for k in ["sqref", "ref"] {
            let Some(v) = x.attr(k).map(str::to_string) else { continue };
            let was = areas(&v);
            let now: Vec<Rect> = if k == "ref" { was.iter().filter_map(|a| self.rect(*a, id)).collect() } else { self.pieces(was.clone(), id) };
            if now.is_empty() && !was.is_empty() { return false; }
            if now != was { x.set(k, &sqref(&now)); }
        }
        if matches!(name.as_str(), "inputCells" | "cellWatch") {
            let Some((r, c)) = x.attr("r").and_then(cell_at).and_then(|(r, c)| self.cell(r, c, id)) else { return false };
            x.set("r", &formula::cell_name(r, c));
        }
        for k in ["topLeftCell", "activeCell"] { if let Some((r, c)) = x.attr(k).and_then(cell_at) { let (r, c) = self.corner(r, c, id); x.set(k, &formula::cell_name(r, c)); } }
        if matches!(name.as_str(), "rowBreaks" | "colBreaks") {
            let rows = name == "rowBreaks";
            x.children.retain_mut(|b| {
                let Node::Element(b) = b else { return true };
                let to = b.attr("id").and_then(|i| i.parse().ok()).and_then(|i: u32| self.shifts(id).filter(|sh| sh.whole() && sh.rows == rows).try_fold(i, |i, sh| sh.one(i)));
                if let Some(i) = to { b.set("id", &i.to_string()); }
                to.is_some()
            });
            let n = x.elements().count().to_string();
            for k in ["count", "manualBreakCount"] { if x.attr(k).is_some() { x.set(k, &n); } }
            return n != "0";
        }
        if matches!(name.as_str(), "from" | "to") && child(x, "col").is_some() { self.marker(x, id); return true; }
        if x.elements().next().is_none() {
            if name == "f" || name.to_lowercase().contains("formula") { let f = x.content(); let n = self.formula(&f, Some(id)); if n != f { set_text(x, &n); } }
            if name == "sqref" {
                let now = self.pieces(areas(&x.content()), id);
                if now.is_empty() { return false; }
                set_text(x, &sqref(&now));
            }
            return true;
        }
        let mut gone = false;
        x.children.retain_mut(|c| match c { Node::Element(e) => { let keep = self.tidy(e, id); gone |= !keep && local(e) == "sqref"; keep } _ => true });
        !gone && x.elements().next().is_some() && (name != "sparklineGroup" || child(x, "sparklines").is_some())
    }
    /// The same for a filter, whose columns are counted from its first one.
    pub fn filter(&self, x: &mut Xml, id: usize) -> bool {
        let Some(a) = x.attr("ref").and_then(crate::xlsx::read_range).map(|a| a.1) else { return true };
        let Some(to) = self.rect(a, id) else { return false };
        x.children.retain_mut(|n| {
            let Node::Element(e) = n else { return true };
            if local(e) != "filterColumn" { return self.tidy(e, id); }
            let c = e.attr("colId").and_then(|i| i.parse::<u32>().ok()).and_then(|i| self.cell(a.r0, a.c0 + i, id)).map(|x| x.1 - to.c0);
            if let Some(c) = c { e.set("colId", &c.to_string()); }
            c.is_some()
        });
        x.set("ref", &crate::xlsx::write_range(to, ""));
        true
    }
    pub fn marker(&self, x: &mut Xml, id: usize) {
        let (Some(r), Some(c)) = (num_of(x, "row"), num_of(x, "col")) else { return };
        let (r2, c2) = self.corner(r, c, id);
        for (k, was, now) in [("row", r, r2), ("col", c, c2)] { if was != now { if let Some(e) = child_mut(x, k) { set_text(e, &now.to_string()); } } }
    }
}

// ---- Putting the saved file together ----

/// Adds the names of namespaces that `from` declares and `to` lacks.
pub(crate) fn namespaces(to: &mut Xml, from: &Xml) {
    for (k, v) in &from.attrs { if k.starts_with("xmlns:") && to.attr(k).is_none() { to.set(k, v); } }
    let mut all: Vec<String> = Vec::new();
    for x in [&*to, from] { for t in x.attr("mc:Ignorable").unwrap_or("").split_whitespace() { if !all.iter().any(|a| a == t) { all.push(t.into()); } } }
    all.retain(|t| to.attr(&format!("xmlns:{t}")).is_some());
    if all.is_empty() { to.unset("mc:Ignorable"); } else { to.set("mc:Ignorable", &all.join(" ")); }
}

/// The library's styles with the parts it does not keep.
pub(crate) fn styles(mut new: Xml, old: Option<&Xml>) -> Xml {
    if let Some(old) = old {
        namespaces(&mut new, old);
        for k in ["dxfs", "tableStyles", "colors", "extLst"] { new.remove(k); if let Some(x) = old.get(k) { new.push(x.clone()); } }
    }
    if new.get("dxfs").is_none() {
        let at = new.children.iter().position(|c| matches!(c, Node::Element(e) if matches!(e.name.as_str(), "tableStyles" | "colors" | "extLst"))).unwrap_or(new.children.len());
        new.children.insert(at, Node::Element(Xml::new("dxfs")));
    }
    new
}

/// Marks list formulas in the text of a sheet's cells, and gives back the marks its cells had.
pub(crate) fn dress(cells: &mut String, wb: &Workbook, i: usize, trail: &Trail, styles: &mut Xml, p: &mut Package) {
    #[derive(Default)]
    struct Mark<'a> { array: Option<(u32, u32)>, legacy: bool, rich: Option<&'a str>, look: Option<&'a Arc<Extra>> }
    let s = &wb.sheets[i];
    let mut marks: BTreeMap<(u32, u32), Mark> = s.cells.iter().filter_map(|(&(c, r), x)| x.array.map(|a| ((r, c), Mark { array: Some(a), ..Mark::default() }))).collect();
    if let (Some(o), Some(id)) = (&wb.origin, trail.now[i]) {
        for k in &o.kept[id] {
            let Some((r, c)) = trail.cell(k.r, k.c, id) else { continue };
            let x = s.cells.get(&(c, r));
            let m = marks.entry((r, c)).or_default();
            m.legacy = k.legacy;
            m.look = k.look.as_ref();
            if matches!(x.map(|x| &x.value), Some(crate::value::Value::Err(_))) { m.rich = k.rich.as_deref(); }
        }
    }
    // PivotTables that changed have their buttons elsewhere.
    let (buttons, pivots) = crate::pivotfile::buttons(wb, i);
    let button = Arc::new(Extra { xf: vec![("pivotButton".into(), "1".into())], align: vec![] });
    for (&(r, c), m) in &mut marks { if pivots.iter().any(|a| a.contains(r, c)) { m.look = None; } }
    for at in buttons { marks.entry(at).or_default().look = Some(&button); }
    marks.retain(|_, m| m.array.is_some() || m.rich.is_some() || m.look.is_some());
    if marks.is_empty() { return; }
    let dynamic = if marks.values().any(|m| m.array.is_some() && !m.legacy) { dynamic_mark(p) } else { String::new() };
    let mut made: HashMap<(usize, *const Extra), usize> = HashMap::new();
    // In the file the cells go row by row, as the marks do.
    let (mut out, mut last) = (String::with_capacity(cells.len() + marks.len() * 30), 0);
    for ((r, c), m) in marks {
        let at = formula::cell_name(r, c);
        let Some(from) = cells[last..].find(&format!("<c r=\"{at}\"")).map(|i| i + last) else { continue };
        let Some(end) = cells[from..].find('>').map(|e| e + from) else { continue };
        let close = if cells[..end].ends_with('/') { end - 1 } else { end };
        let mut tag = cells[from..close].to_string();
        if let Some(l) = m.look {
            let old: usize = attr(&tag, "s").and_then(|s| s.parse().ok()).unwrap_or(0);
            let new = *made.entry((old, Arc::as_ptr(l))).or_insert_with(|| {
                let Some(all) = styles.get_mut("cellXfs") else { return old };
                let Some(mut x) = all.all("xf").nth(old).cloned() else { return old };
                for (k, v) in &l.xf { x.set(k, v); }
                if !l.align.is_empty() {
                    if x.get("alignment").is_none() { x.children.insert(0, Node::Element(Xml::new("alignment"))); }
                    for (k, v) in &l.align { x.get_mut("alignment").unwrap().set(k, v); }
                    x.set("applyAlignment", "1");
                }
                all.push(x);
                let n = all.all("xf").count();
                all.set("count", &n.to_string());
                n - 1
            });
            tag = tag.replace(&format!(" s=\"{old}\""), "") + &format!(" s=\"{new}\"");
        }
        if let Some(v) = m.rich { tag += &format!(" vm=\"{v}\""); }
        let f = m.array.and_then(|a| cells[end..].starts_with("><f>").then_some(a));
        if f.is_some() && !m.legacy { tag += &format!(" cm=\"{dynamic}\""); }
        out.push_str(&cells[last..from]);
        out.push_str(&tag);
        last = close;
        if let Some((h, w)) = f {
            out.push_str(&format!("><f t=\"array\" ref=\"{at}{}\">", if h * w > 1 { format!(":{}", formula::cell_name(r + h - 1, c + w - 1)) } else { String::new() }));
            last = end + 4;
        }
    }
    out.push_str(&cells[last..]);
    *cells = out;
}

/// The number by which cells say that their formula fills as many cells as it needs.
fn dynamic_mark(p: &mut Package) -> String {
    const URI: &str = "{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}";
    let part = part_of(p, "/sheetMetadata").unwrap_or_else(|| {
        p.add_rel("xl/workbook.xml", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sheetMetadata", "xl/metadata.xml", false);
        p.set_type("xl/metadata.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml");
        "xl/metadata.xml".into()
    });
    let mut x = p.xml(&part).and_then(Result::ok).unwrap_or_else(|| Xml::new("metadata").with("xmlns", "http://schemas.openxmlformats.org/spreadsheetml/2006/main"));
    let place = |x: &Xml| -> Option<usize> {
        let t = (x.get("metadataTypes")?.elements().position(|t| t.attr("name") == Some("XLDAPR"))? + 1).to_string();
        x.get("cellMetadata")?.elements().position(|b| b.elements().any(|r| r.attr("t") == Some(&t))).map(|i| i + 1)
    };
    if let Some(i) = place(&x) { return i.to_string(); }
    let mut section = |name: &str, before: &[&str], new: Xml, key: Option<&str>| {
        let have = x.elements().any(|e| e.name == name && (key.is_none() || e.attr("name") == key));
        if !have {
            let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if before.contains(&e.name.as_str()))).unwrap_or(x.children.len());
            let mut e = Xml::new(name);
            if let Some(k) = key { e.set("name", k); }
            x.children.insert(at, Node::Element(e));
        }
        let e = x.elements_mut().find(|e| e.name == name && (key.is_none() || e.attr("name") == key)).unwrap();
        e.push(new);
        let n = e.elements().count();
        e.set("count", &n.to_string());
        n
    };
    let mut kind = Xml::new("metadataType").with("name", "XLDAPR").with("minSupportedVersion", "120000");
    for k in ["copy", "pasteAll", "pasteValues", "merge", "splitFirst", "rowColShift", "clearFormats", "clearComments", "assign", "coerce", "cellMeta"] { kind.set(k, "1"); }
    let t = section("metadataTypes", &["metadataStrings", "mdxMetadata", "futureMetadata", "cellMetadata", "valueMetadata", "extLst"], kind, None);
    let ext = Xml::new("ext").with("uri", URI).child(Xml::new("xda:dynamicArrayProperties").with("xmlns:xda", "http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray").with("fDynamic", "1").with("fCollapsed", "0"));
    let v = section("futureMetadata", &["cellMetadata", "valueMetadata", "extLst"], Xml::new("bk").child(Xml::new("extLst").child(ext)), Some("XLDAPR"));
    let i = section("cellMetadata", &["valueMetadata", "extLst"], Xml::new("bk").child(Xml::new("rc").with("t", &t.to_string()).with("v", &(v - 1).to_string())), None);
    p.set_xml(&part, &x);
    i.to_string()
}

/// Takes the relationship with this target off a part.
pub(crate) fn drop_rel(p: &mut Package, part: &str, target: &str) {
    let mut rels = p.rels(part);
    let n = rels.len();
    rels.retain(|r| r.external || r.target != target);
    if rels.len() != n { p.set_rels(part, &rels); }
}

fn reachable(p: &Package) -> BTreeSet<String> {
    let (mut seen, mut next) = (BTreeSet::new(), vec![String::new()]);
    while let Some(part) = next.pop() { for r in p.rels(&part) { if !r.external && seen.insert(r.target.clone()) { next.push(r.target); } } }
    seen
}
/// Removes parts that nothing refers to any more, though something did before.
pub(crate) fn sweep(p: &mut Package, before: &Package) {
    let (was, now) = (reachable(before), reachable(p));
    let gone: BTreeSet<&String> = was.difference(&now).collect();
    if gone.is_empty() { return; }
    for g in &gone {
        p.parts.remove(*g);
        let (dir, file) = g.rsplit_once('/').unwrap_or(("", g));
        p.parts.remove(&format!("{dir}/_rels/{file}.rels"));
    }
    if let Some(Ok(mut t)) = p.xml("[Content_Types].xml") {
        t.children.retain(|c| !matches!(c, Node::Element(e) if e.attr("PartName").is_some_and(|n| gone.contains(&n.trim_start_matches('/').to_string()))));
        p.set_xml("[Content_Types].xml", &t);
    }
}
