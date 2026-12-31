//! The parts of an xlsx file that the spreadsheet library reads or writes incompletely, handled as XML:
//! rules, checks, links, merged cells, page setup, filters, names, array formulas and tables.
use crate::carry::{self, child, local, Trail};
use crate::extras::{Check, Cond, Look, Name, Page, Raw, Rule, Stop};
use crate::formula::{self};
use crate::structure::Filter;
use crate::workbook::{Rect, Sheet, Workbook};
use crate::xlsx::{read_range, write_range};
use ooxml::{Node, Package, Xml};
use std::collections::BTreeMap;
use std::sync::Arc;
use umya_spreadsheet::{drawing::Theme, structs::Color};

const LINK: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
/// What may follow the cells in a sheet, in the only order Excel accepts.
const ORDER: [&str; 30] = ["sheetCalcPr", "sheetProtection", "protectedRanges", "scenarios", "autoFilter", "sortState", "dataConsolidate", "customSheetViews", "mergeCells", "phoneticPr", "conditionalFormatting", "dataValidations", "hyperlinks", "printOptions", "pageMargins", "pageSetup", "headerFooter", "rowBreaks", "colBreaks", "customProperties", "cellWatches", "ignoredErrors", "smartTags", "drawing", "legacyDrawing", "legacyDrawingHF", "picture", "oleObjects", "controls", "tableParts"];

/// The parts of the sheets, in the order of the tabs.
pub(crate) fn sheet_parts(p: &Package) -> Vec<(String, String)> {
    let Some(Ok(wb)) = p.xml("xl/workbook.xml") else { return vec![] };
    let rels = p.rels("xl/workbook.xml");
    wb.get("sheets").map(|s| s.elements().filter_map(|x| {
        let id = x.attrs.iter().find(|a| a.0.ends_with(":id"))?;
        Some((x.attr("name")?.to_string(), rels.iter().find(|r| r.id == id.1)?.target.clone()))
    }).collect()).unwrap_or_default()
}

/// A sheet split around its cells, which can be many megabytes and are left as text.
pub(crate) struct Slices { pub head: Xml, pub cells: String, pub tail: Xml }
pub(crate) fn slices(bytes: &[u8]) -> Option<Slices> {
    let s = std::str::from_utf8(bytes).ok()?;
    let from = s.find("<sheetData")?;
    let open = from + s[from..].find('>')? + 1;
    let to = if s[..open].ends_with("/>") { open } else { from + s[from..].rfind("</sheetData>")? + 12 };
    let end = to + s[to..].rfind("</worksheet>")?;
    Some(Slices {
        head: Xml::parse(format!("{}</worksheet>", &s[..from]).as_bytes()).ok()?,
        cells: s[from..to].into(),
        tail: Xml::parse(format!("<x>{}</x>", &s[to..end]).as_bytes()).ok()?,
    })
}
impl Slices {
    pub fn join(self) -> Vec<u8> {
        let text = |x: &Xml| String::from_utf8(x.to_bytes()).unwrap_or_default();
        let head = text(&self.head);
        let head = head.strip_suffix("</worksheet>").map(String::from).unwrap_or_else(|| head.trim_end_matches("/>").to_string() + ">");
        let tail = text(&self.tail);
        let tail = tail.split_once("<x>").and_then(|x| x.1.strip_suffix("</x>")).unwrap_or("");
        format!("{head}{}{tail}</worksheet>", self.cells).into_bytes()
    }
    /// Puts an element in its place, instead of any that were there.
    pub fn put(&mut self, name: &str, new: Vec<Xml>) {
        self.tail.remove(name);
        let rank = |n: &str| ORDER.iter().position(|o| *o == n).unwrap_or(if n.ends_with(":AlternateContent") { 27 } else { 99 });
        let at = self.tail.children.iter().position(|c| matches!(c, Node::Element(e) if rank(&e.name) > rank(name))).unwrap_or(self.tail.children.len());
        self.tail.children.splice(at..at, new.into_iter().map(Node::Element));
    }
}

pub(crate) fn areas(s: &str) -> Vec<Rect> { s.split_whitespace().filter_map(|x| read_range(x).map(|x| x.1)).collect() }
pub(crate) fn sqref(l: &[Rect]) -> String { l.iter().map(|a| if a.rows() == 1 && a.cols() == 1 { formula::cell_name(a.r0, a.c0) } else { write_range(*a, "") }).collect::<Vec<_>>().join(" ") }
pub(crate) fn on(x: Option<&str>) -> bool { matches!(x, Some("1" | "true")) }
fn num(x: &Xml, k: &str) -> Option<f64> { x.attr(k)?.parse().ok() }
fn text_of(x: &Xml, k: &str) -> String { x.get(k).map(Xml::content).unwrap_or_default() }

// ---- Reading ----

/// What the numbers of styles and colours in a file stand for.
pub(crate) struct Ink { dxfs: Vec<Xml>, theme: Option<Theme> }
impl Ink {
    fn new(p: &Package, theme: Option<Theme>) -> Ink {
        Ink { theme, dxfs: carry::part_of(p, "/styles").and_then(|s| p.xml(&s)).and_then(Result::ok).and_then(|s| s.get("dxfs").map(|d| d.elements().cloned().collect())).unwrap_or_default() }
    }
    pub fn rgb(&self, x: Option<&Xml>) -> Option<String> {
        let x = x?;
        if let Some(v) = x.attr("rgb") { let c = v.get(v.len().checked_sub(6)?..)?.to_uppercase(); return c.bytes().all(|b| b.is_ascii_hexdigit()).then_some(c); }
        let mut c = Color::default();
        if let Some(i) = num(x, "indexed") { c.set_indexed(i as u32); } else { c.set_theme_index(num(x, "theme")? as u32); if let Some(t) = num(x, "tint") { c.set_tint(t); } }
        crate::xlsx::read_color(&c, self.theme.as_ref()?)
    }
}

/// Fills in what the library leaves out.
fn read_tail(s: &mut Sheet, x: &Slices, rels: &[ooxml::Rel], ink: &Ink) {
    let t = &x.tail;
    s.merges = t.get("mergeCells").map(|m| m.all("mergeCell").filter_map(|c| read_range(c.attr("ref")?).map(|x| x.1)).collect()).unwrap_or_default();
    s.sparks = newer(t, "sparklineGroups").map(|g| crate::spark::read(g, ink)).unwrap_or_default();
    if let Some(p) = t.get("sheetProtection").filter(|p| on(p.attr("sheet"))) { (s.protected, s.guard) = (true, crate::protect::read(p)); }
    s.links = t.get("hyperlinks").map(|l| l.all("hyperlink").filter_map(|h| read_link(h, rels)).collect()).unwrap_or_default();
    let mut p = Page::default();
    if let Some(m) = t.get("pageMargins") { for (i, k) in ["left", "right", "top", "bottom"].iter().enumerate() { if let Some(v) = num(m, k) { p.margins[i] = v; } } }
    s.no_heads = x.head.at("sheetViews/sheetView").and_then(|v| v.attr("showRowColHeaders")).is_some_and(|v| v == "0" || v == "false");
    if let Some(m) = t.get("pageSetup") {
        p.landscape = m.attr("orientation") == Some("landscape");
        p.paper = num(m, "paperSize").unwrap_or(9.0) as u32;
        p.scale = num(m, "scale").unwrap_or(100.0) as u32;
        if x.head.at("sheetPr/pageSetUpPr").is_some_and(|f| on(f.attr("fitToPage"))) { p.fit = Some((num(m, "fitToWidth").unwrap_or(1.0) as u32, num(m, "fitToHeight").unwrap_or(1.0) as u32)); }
    }
    if let Some(m) = t.get("printOptions") { (p.gridlines, p.headings, p.center, p.middle) = (on(m.attr("gridLines")), on(m.attr("headings")), on(m.attr("horizontalCentered")), on(m.attr("verticalCentered"))); }
    if let Some(m) = t.get("headerFooter") { p.header = text_of(m, "oddHeader"); p.footer = text_of(m, "oddFooter"); }
    for (k, l) in [("rowBreaks", &mut p.breaks), ("colBreaks", &mut p.col_breaks)] { if let Some(m) = t.get(k) { *l = m.all("brk").filter_map(|b| num(b, "id").map(|i| i as u32)).collect(); } }
    s.page = p;
    s.checks = t.get("dataValidations").map(|d| d.all("dataValidation").map(|v| read_check(v, areas(v.attr("sqref").unwrap_or("")), text_of(v, "formula1"), text_of(v, "formula2"))).collect()).unwrap_or_default();
    for v in newer(t, "dataValidations").map(Xml::elements).into_iter().flatten() {
        let get = |k: &str| child(v, k).map(Xml::content).unwrap_or_default();
        s.checks.push(read_check(v, areas(&get("sqref")), get("formula1"), get("formula2")));
    }
    s.checks.retain(|c| !c.areas.is_empty());
    let host = |c: &Xml| c.attrs.iter().filter(|a| a.0 != "sqref" && !a.0.contains(':')).cloned().collect::<Vec<_>>();
    // The newer kind of rule completes an older one with the same id, or stands alone.
    let mut late: Vec<(Vec<Rect>, Vec<(String, String)>, &Xml)> = newer(t, "conditionalFormattings").map(Xml::elements).into_iter().flatten().flat_map(|c| {
        let a = child(c, "sqref").map(|s| areas(&s.content())).unwrap_or_default();
        c.elements().filter(|r| local(r) == "cfRule").map(move |r| (a.clone(), host(c), r))
    }).collect();
    let mut rules: Vec<(f64, Cond)> = Vec::new();
    for c in t.all("conditionalFormatting") {
        let a = areas(c.attr("sqref").unwrap_or(""));
        if a.is_empty() { continue; }
        for r in c.all("cfRule") {
            let id = r.get("extLst").and_then(|e| e.elements().find_map(|e| child(e, "id"))).map(Xml::content);
            let ext = id.and_then(|id| late.iter().position(|l| l.2.attr("id") == Some(&id))).map(|i| late.remove(i).2);
            let dxf = r.attr("dxfId").and_then(|i| ink.dxfs.get(i.parse::<usize>().ok()?)).cloned();
            rules.push((num(r, "priority").unwrap_or(1e9), read_rule(r, ext.map(plain).as_ref(), a.clone(), ink, Raw { main: Some(r.clone()), dxf, ext: ext.cloned(), host: host(c) })));
        }
    }
    for (a, host, r) in late {
        if a.is_empty() || r.attr("priority").is_none() { continue; }
        let x = plain(r);
        rules.push((num(r, "priority").unwrap_or(1e9), read_rule(&x, Some(&x), a, ink, Raw { main: None, dxf: None, ext: Some(r.clone()), host })));
    }
    rules.sort_by(|a, b| a.0.total_cmp(&b.0));
    s.conds = rules.into_iter().map(|r| r.1).collect();
}
/// An element that Excel 2010 and later keep in the list of additions at the end of a sheet.
fn newer<'a>(tail: &'a Xml, name: &str) -> Option<&'a Xml> { tail.get("extLst")?.elements().flat_map(Xml::elements).find(|e| local(e) == name) }
fn read_link(h: &Xml, rels: &[ooxml::Rel]) -> Option<((u32, u32), String)> {
    let a = read_range(h.attr("ref")?)?.1;
    let to = h.attrs.iter().find(|a| a.0.ends_with(":id")).and_then(|id| rels.iter().find(|r| r.id == id.1)).map(|r| r.target.clone());
    let to = match (to, h.attr("location")) { (Some(t), Some(l)) if !l.is_empty() => format!("{t}#{l}"), (Some(t), _) => t, (None, Some(l)) => format!("#{l}"), _ => return None };
    Some(((a.c0, a.r0), to))
}
fn read_check(v: &Xml, areas: Vec<Rect>, a: String, b: String) -> Check {
    let get = |k: &str| v.attr(k).unwrap_or("").to_string();
    Check {
        areas, a: formula::from_file(&a), b: formula::from_file(&b),
        kind: match v.attr("type") { None | Some("none") => "any", Some("textLength") => "length", Some(k) => k }.into(),
        op: match v.attr("operator").unwrap_or("between") { "greaterThan" => "gt", "greaterThanOrEqual" => "ge", "lessThan" => "lt", "lessThanOrEqual" => "le", "equal" => "eq", "notEqual" => "ne", "notBetween" => "notbetween", _ => "between" }.into(),
        blank: on(v.attr("allowBlank")), dropdown: !on(v.attr("showDropDown")),
        style: if v.attr("showErrorMessage").is_some_and(|x| !on(Some(x))) || v.attr("showErrorMessage").is_none() { "none".into() } else { v.attr("errorStyle").unwrap_or("stop").into() },
        title: get("errorTitle"), error: get("error"), hint_title: get("promptTitle"), hint: if on(v.attr("showInputMessage")) { get("prompt") } else { String::new() },
    }
}
fn write_check(c: &Check) -> Xml {
    let mut x = Xml::new("dataValidation");
    match c.kind.as_str() { "any" => {} "length" => x.set("type", "textLength"), k => x.set("type", k) }
    if matches!(c.style.as_str(), "warning" | "information") { x.set("errorStyle", &c.style); }
    let op = match c.op.as_str() { "gt" => "greaterThan", "ge" => "greaterThanOrEqual", "lt" => "lessThan", "le" => "lessThanOrEqual", "eq" => "equal", "ne" => "notEqual", "notbetween" => "notBetween", _ => "" };
    if !op.is_empty() && !matches!(c.kind.as_str(), "any" | "list" | "custom") { x.set("operator", op); }
    if c.blank { x.set("allowBlank", "1"); }
    if c.kind == "list" && !c.dropdown { x.set("showDropDown", "1"); }
    if !c.hint.is_empty() { x.set("showInputMessage", "1"); }
    if c.style != "none" { x.set("showErrorMessage", "1"); }
    for (k, v, max) in [("errorTitle", &c.title, 32), ("error", &c.error, 225), ("promptTitle", &c.hint_title, 32), ("prompt", &c.hint, 255)] { if !v.is_empty() { x.set(k, &v.chars().take(max).collect::<String>()); } }
    x.set("sqref", &sqref(&c.areas));
    for (k, f) in [("formula1", &c.a), ("formula2", &c.b)] { if c.kind != "any" && !f.is_empty() { x.push(Xml::new(k).text(&formula::to_file(f))); } }
    x
}

/// A check that looks at another sheet is written among the additions, as Excel does.
fn write_newer_check(c: &Check) -> Xml {
    let mut x = write_check(c);
    let place = x.attr("sqref").unwrap_or("").to_string();
    x.unset("sqref");
    x.name = "x14:dataValidation".into();
    for f in x.elements_mut() { f.name = format!("x14:{}", f.name); let t = f.content(); f.children = vec![Node::Element(Xml::new("xm:f").text(&t))]; }
    x.push(Xml::new("xm:sqref").text(&place));
    x
}

fn read_look(d: &Xml, ink: &Ink) -> Look {
    let f = d.get("font");
    let has = |k: &str| f.and_then(|f| f.get(k)).is_some_and(|x| x.attr("val").is_none_or(|v| v != "0" && v != "none" && v != "false"));
    let fill = d.at("fill/patternFill");
    Look { fill: ink.rgb(fill.and_then(|p| p.get("bgColor").or(p.get("fgColor")))), color: ink.rgb(f.and_then(|f| f.get("color"))), bold: has("b"), italic: has("i"), underline: has("u"), strike: has("strike") }
}
fn write_look(l: &Look) -> Xml {
    let mut font = Xml::new("font");
    for (on, k) in [(l.bold, "b"), (l.italic, "i"), (l.strike, "strike")] { if on { font.push(Xml::new(k)); } }
    if let Some(c) = &l.color { font.push(Xml::new("color").with("rgb", &format!("FF{c}"))); }
    if l.underline { font.push(Xml::new("u")); }
    let mut x = Xml::new("dxf");
    if !font.children.is_empty() { x.push(font); }
    if let Some(c) = &l.fill { x.push(Xml::new("fill").child(Xml::new("patternFill").child(Xml::new("bgColor").with("rgb", &format!("FF{c}"))))); }
    x
}

/// A rule of the newer kind in the words of the older one.
fn plain(x: &Xml) -> Xml {
    let mut o = Xml { name: local(x).into(), attrs: x.attrs.clone(), children: vec![] };
    for c in &x.children {
        match c {
            Node::Element(e) if local(e) == "f" && o.name == "cfvo" => o.set("val", &e.content()),
            Node::Element(e) => { let mut e = plain(e); if e.name == "f" { e.name = "formula".into(); } o.push(e); }
            Node::Text(t) => o.children.push(Node::Text(t.clone())),
        }
    }
    o
}
fn read_stops(x: &Xml) -> Vec<Stop> { x.all("cfvo").map(|v| Stop { kind: v.attr("type").unwrap_or("num").into(), at: formula::from_file(v.attr("val").unwrap_or("")), over: v.attr("gte") == Some("0") }).collect() }
fn usual(l: &[Stop], want: &[(&str, &str)]) -> bool { l.len() == want.len() && l.iter().zip(want).all(|(a, b)| a.kind == b.0 && !a.over && (a.at == b.1 || matches!(b.0, "min" | "max" | "autoMin" | "autoMax"))) }
const THIRDS: [(&str, &str); 3] = [("percent", "0"), ("percent", "33"), ("percent", "67")];
const RED: &str = "FF0000";
/// Excel's names for the sets of icons that can be drawn.
const SETS: [(&str, &str); 5] = [("arrows", "3Arrows"), ("lights", "3TrafficLights1"), ("flags", "3Flags"), ("signs", "3Signs"), ("lights", "3TrafficLights2")];
/// The icon that Excel means, if it can be drawn. Some(None) is no icon.
fn read_icon(set: &str, i: u8) -> Option<Option<(String, u8)>> {
    match set {
        "NoIcons" => Some(None),
        "5Rating" if i % 2 == 0 => Some(Some(("bars".into(), i / 2))),
        _ => SETS.iter().find(|s| s.1 == set).map(|s| Some((s.0.into(), i))),
    }
}
fn read_rule(r: &Xml, ext: Option<&Xml>, areas: Vec<Rect>, ink: &Ink, raw: Raw) -> Cond {
    let f: Vec<String> = r.all("formula").map(|f| formula::from_file(&f.content())).collect();
    let one = |i: usize| f.get(i).cloned().unwrap_or_default();
    let text = || r.attr("text").unwrap_or("").to_string();
    let hides = |x: &Xml| x.attr("showValue").is_some_and(|v| !on(Some(v)));
    let rule = match r.attr("type").unwrap_or("") {
        "cellIs" => Rule::Cell { op: match r.attr("operator").unwrap_or("") { "greaterThan" => "gt", "greaterThanOrEqual" => "ge", "lessThan" => "lt", "lessThanOrEqual" => "le", "equal" => "eq", "notEqual" => "ne", "between" => "between", _ => "notbetween" }.into(), a: one(0), b: one(1) },
        "containsText" => Rule::Text { op: "contains".into(), text: text() },
        "notContainsText" => Rule::Text { op: "notcontains".into(), text: text() },
        "beginsWith" => Rule::Text { op: "begins".into(), text: text() },
        "endsWith" => Rule::Text { op: "ends".into(), text: text() },
        "duplicateValues" => Rule::Duplicate { unique: false },
        "uniqueValues" => Rule::Duplicate { unique: true },
        "top10" => Rule::Top { n: num(r, "rank").unwrap_or(10.0) as u32, percent: on(r.attr("percent")), bottom: on(r.attr("bottom")) },
        "aboveAverage" if r.attr("stdDev").is_none() && !on(r.attr("equalAverage")) => Rule::Average { below: r.attr("aboveAverage").is_some_and(|x| !on(Some(x))) },
        "containsBlanks" => Rule::Blank { not: false }, "notContainsBlanks" => Rule::Blank { not: true },
        "containsErrors" => Rule::Error { not: false }, "notContainsErrors" => Rule::Error { not: true },
        "expression" => Rule::Formula { f: one(0) },
        "dataBar" => {
            let e = ext.and_then(|e| e.get("dataBar"));
            let b = r.get("dataBar").or(e);
            match (b, ink.rgb(e.and_then(|e| e.get("fillColor"))).or_else(|| ink.rgb(b.and_then(|b| b.get("color"))))) {
                (Some(b), Some(color)) => {
                    let mut at = read_stops(e.unwrap_or(b));
                    if usual(&at, &[("autoMin", ""), ("autoMax", "")]) || e.is_none() && usual(&at, &[("min", ""), ("max", "")]) { at.clear(); }
                    let same = e.is_some_and(|e| on(e.attr("negativeBarColorSameAsPositive")));
                    let negative = if same { Some(color.clone()) } else { ink.rgb(e.and_then(|e| e.get("negativeFillColor"))) }.filter(|c| c != RED);
                    let axis = e.and_then(|e| e.attr("axisPosition")).filter(|a| *a != "automatic").unwrap_or("").into();
                    if at.is_empty() || at.len() == 2 { Rule::Bars { color, negative, axis, at, hide: hides(b) } } else { Rule::Other }
                }
                _ => Rule::Other,
            }
        }
        "colorScale" => {
            let s = r.get("colorScale");
            let colors: Option<Vec<String>> = s.map(|s| s.all("color").map(|c| ink.rgb(Some(c))).collect()).unwrap_or(None);
            let mut at = s.map(read_stops).unwrap_or_default();
            match colors {
                Some(colors) if matches!(colors.len(), 2 | 3) && at.len() == colors.len() => {
                    if usual(&at, &[("min", ""), ("max", "")]) || usual(&at, &[("min", ""), ("percentile", "50"), ("max", "")]) { at.clear(); }
                    Rule::Scale { colors, at }
                }
                _ => Rule::Other,
            }
        }
        "iconSet" => {
            let s = r.get("iconSet").cloned().unwrap_or_default();
            let set = s.attr("iconSet").unwrap_or("3TrafficLights1");
            let mut at = read_stops(&s);
            let icons: Option<Vec<Option<(String, u8)>>> = if on(s.attr("custom")) { s.all("cfIcon").map(|c| read_icon(c.attr("iconSet").unwrap_or(""), num(c, "iconId").unwrap_or(0.0) as u8)).collect() } else { (0..3).map(|i| read_icon(set, i)).collect() };
            match icons {
                Some(mut pick) if at.len() == 3 && pick.len() == 3 => {
                    if usual(&at, &THIRDS) { at.clear(); }
                    if on(s.attr("reverse")) { pick.reverse(); }
                    let first = pick.iter().flatten().next().map(|x| x.0.clone()).unwrap_or_else(|| "arrows".into());
                    let whole = |up: bool| pick.iter().enumerate().all(|(i, p)| *p == Some((first.clone(), if up { i as u8 } else { 2 - i as u8 })));
                    let reverse = whole(false);
                    if reverse || whole(true) { pick.clear(); }
                    Rule::Icons { set: first, reverse, at, pick, hide: hides(&s) }
                }
                _ => Rule::Other,
            }
        }
        _ => Rule::Other,
    };
    let look = raw.dxf.as_ref().or(r.get("dxf")).map(|d| read_look(d, ink)).unwrap_or_default();
    Cond { areas, rule, look, stop: on(r.attr("stopIfTrue")), raw: Some(Arc::new(raw)) }
}
/// A rule as the older element, the newer one, or both.
fn write_rule(c: &Cond, i: usize, id: &str, dxfs: &mut Xml) -> (Option<Xml>, Option<Xml>) {
    let mut style = |d: &Xml| { let at = dxfs.elements().position(|x| x == d); if at.is_none() { dxfs.push(d.clone()); } at.unwrap_or(dxfs.elements().count() - 1).to_string() };
    let priority = (i + 1).to_string();
    if let Some(raw) = &c.raw {
        let (mut main, mut ext) = (raw.main.clone(), raw.ext.clone());
        if let Some(r) = &mut main {
            if let Some(d) = &raw.dxf { r.set("dxfId", &style(d)); } else { r.unset("dxfId"); }
            r.set("priority", &priority);
        } else if let Some(r) = &mut ext { r.set("priority", &priority); }
        return (main, ext);
    }
    let mut r = Xml::new("cfRule");
    let first = formula::cell_name(c.areas.iter().map(|a| a.r0).min().unwrap_or(0), c.areas.iter().map(|a| a.c0).min().unwrap_or(0));
    let mut f: Vec<String> = Vec::new();
    let mut body = None;
    let mut ext = None;
    let stop = |k: &str, v: &str, newer: bool| { let mut x = Xml::new(if newer { "x14:cfvo" } else { "cfvo" }).with("type", k); if !v.is_empty() { if newer { x.push(Xml::new("xm:f").text(&formula::to_file(v))); } else { x.set("val", &formula::to_file(v)); } } x };
    let stops = |at: &[Stop], usual: &[(&str, &str)], newer: bool| -> Vec<Xml> { if at.is_empty() { usual.iter().map(|(k, v)| stop(k, v, newer)).collect() } else { at.iter().map(|s| { let mut x = stop(&s.kind, &s.at, newer); if s.over { x.set("gte", "0"); } x }).collect() } };
    let color = |name: &str, c: &str| Xml::new(name).with("rgb", &format!("FF{c}"));
    let kind = match &c.rule {
        Rule::Cell { op, a, b } => {
            r.set("operator", match op.as_str() { "gt" => "greaterThan", "ge" => "greaterThanOrEqual", "lt" => "lessThan", "le" => "lessThanOrEqual", "eq" => "equal", "ne" => "notEqual", "between" => "between", _ => "notBetween" });
            f.push(formula::to_file(a));
            if op.contains("between") { f.push(formula::to_file(b)); }
            "cellIs"
        }
        Rule::Text { op, text } => {
            r.set("text", text);
            let q = text.replace('"', "\"\"");
            let n = text.chars().count();
            let (kind, name, formula) = match op.as_str() {
                "contains" => ("containsText", "containsText", format!("NOT(ISERROR(SEARCH(\"{q}\",{first})))")),
                "notcontains" => ("notContainsText", "notContains", format!("ISERROR(SEARCH(\"{q}\",{first}))")),
                "begins" => ("beginsWith", "beginsWith", format!("LEFT({first},{n})=\"{q}\"")),
                _ => ("endsWith", "endsWith", format!("RIGHT({first},{n})=\"{q}\"")),
            };
            r.set("operator", name);
            f.push(formula);
            kind
        }
        Rule::Duplicate { unique } => if *unique { "uniqueValues" } else { "duplicateValues" },
        Rule::Top { n, percent, bottom } => { r.set("rank", &n.to_string()); if *percent { r.set("percent", "1"); } if *bottom { r.set("bottom", "1"); } "top10" }
        Rule::Average { below } => { if *below { r.set("aboveAverage", "0"); } "aboveAverage" }
        Rule::Blank { not } => { f.push(format!("LEN(TRIM({first})){}0", if *not { ">" } else { "=" })); if *not { "notContainsBlanks" } else { "containsBlanks" } }
        Rule::Error { not } => { f.push(if *not { format!("NOT(ISERROR({first}))") } else { format!("ISERROR({first})") }); if *not { "notContainsErrors" } else { "containsErrors" } }
        Rule::Formula { f: x } => { f.push(formula::to_file(x)); "expression" }
        Rule::Bars { color: ink, negative, axis, at, hide } => {
            // The older form cannot say where the axis is or how bars below zero look.
            let mut old = Xml::new("dataBar").child(stop("min", "", false)).child(stop("max", "", false)).child(color("color", ink));
            let mut b = Xml::new("x14:dataBar").with("minLength", "0").with("maxLength", "100").with("gradient", "0");
            if *hide { old.set("showValue", "0"); b.set("showValue", "0"); }
            if negative.as_ref() == Some(ink) { b.set("negativeBarColorSameAsPositive", "1"); }
            if !axis.is_empty() { b.set("axisPosition", axis); }
            for s in stops(at, &[("autoMin", ""), ("autoMax", "")], true) { b.push(s); }
            if negative.as_ref() != Some(ink) { b.push(color("x14:negativeFillColor", negative.as_deref().unwrap_or(RED))); }
            if axis != "none" { b.push(color("x14:axisColor", "000000")); }
            ext = Some(Xml::new("x14:cfRule").with("type", "dataBar").with("id", id).child(b));
            body = Some(old);
            "dataBar"
        }
        Rule::Scale { colors, at } => {
            let mut s = Xml::new("colorScale");
            let usual: &[(&str, &str)] = if colors.len() > 2 { &[("min", ""), ("percentile", "50"), ("max", "")] } else { &[("min", ""), ("max", "")] };
            for v in stops(at, usual, false) { s.push(v); }
            for c in colors { s.push(color("color", c)); }
            body = Some(s);
            "colorScale"
        }
        Rule::Icons { set, reverse, at, pick, hide } => {
            let name = SETS.iter().find(|x| x.0 == set).map(|x| x.1);
            let own = !pick.is_empty() || name.is_none();
            let mut s = Xml::new(if own { "x14:iconSet" } else { "iconSet" }).with("iconSet", name.unwrap_or("3TrafficLights1"));
            if *hide { s.set("showValue", "0"); }
            for v in stops(at, &THIRDS, own) { s.push(v); }
            if own {
                // Icons that do not form one of Excel's sets are named one by one.
                s.set("custom", "1");
                let whole: Vec<Option<(String, u8)>> = (0..3).map(|i| Some((set.clone(), if *reverse { 2 - i } else { i }))).collect();
                for p in if pick.is_empty() { &whole } else { pick } {
                    let (n, k) = match p { None => ("NoIcons", 0), Some((n, k)) if n == "bars" => ("5Rating", k * 2), Some((n, k)) => (SETS.iter().find(|x| x.0 == n).map_or("3Arrows", |x| x.1), *k) };
                    s.push(Xml::new("x14:cfIcon").with("iconSet", n).with("iconId", &k.to_string()));
                }
                return (None, Some(Xml::new("x14:cfRule").with("type", "iconSet").with("priority", &priority).with("id", id).child(s)));
            }
            if *reverse { s.set("reverse", "1"); }
            body = Some(s);
            "iconSet"
        }
        Rule::Other => "expression",
    };
    r.set("type", kind);
    if body.is_none() { r.set("dxfId", &style(&write_look(&c.look))); }
    r.set("priority", &priority);
    if c.stop { r.set("stopIfTrue", "1"); }
    for x in f { r.push(Xml::new("formula").text(&x)); }
    if let Some(b) = body { r.push(b); }
    if ext.is_some() { r.push(Xml::new("extLst").child(Xml::new("ext").with("xmlns:x14", X14).with("uri", "{B025F937-C7B1-47D3-B67F-A62EFF666E3E}").child(Xml::new("x14:id").text(id)))); }
    // Another sheet can only be named in the newer form.
    if matches!(&c.rule, Rule::Cell { a, b, .. } if a.contains('!') || b.contains('!')) || matches!(&c.rule, Rule::Formula { f } if f.contains('!')) {
        r.name = "x14:cfRule".into();
        r.unset("dxfId");
        r.set("id", id);
        for f in r.elements_mut() { f.name = "xm:f".into(); }
        let mut d = write_look(&c.look);
        d.name = "x14:dxf".into();
        r.push(d);
        return (None, Some(r));
    }
    (Some(r), ext)
}
const X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const XM: &str = "http://schemas.microsoft.com/office/excel/2006/main";
/// Puts an addition at the end of a sheet, instead of the one with the same number.
fn put_newer(x: &mut Slices, uri: &str, new: Option<Xml>) {
    let mut l = x.tail.get("extLst").cloned().unwrap_or_else(|| Xml::new("extLst"));
    l.children.retain(|c| !matches!(c, Node::Element(e) if e.attr("uri").is_some_and(|u| u.eq_ignore_ascii_case(uri))));
    if let Some(n) = new { l.children.insert(0, Node::Element(Xml::new("ext").with("uri", uri).with("xmlns:x14", X14).child(n))); }
    x.put("extLst", if l.elements().next().is_some() { vec![l] } else { vec![] });
}
fn write_conds(s: &Sheet, i: usize, x: &mut Slices, dxfs: &mut Xml) {
    let (mut old, mut new) = (Vec::new(), Xml::new("x14:conditionalFormattings"));
    let used: Vec<&str> = s.conds.iter().filter_map(|c| c.raw.as_ref()?.ext.as_ref()?.attr("id")).collect();
    let mut n = 0;
    for (k, c) in s.conds.iter().enumerate() {
        let id = loop { n += 1; let id = format!("{{6772645A-77E1-4000-{:04X}-{n:012X}}}", i + 1); if !used.contains(&id.as_str()) { break id; } };
        let (a, b) = write_rule(c, k, &id, dxfs);
        let host = |mut x: Xml| { if let Some(r) = &c.raw { for (k, v) in &r.host { x.set(k, v); } } x };
        if let Some(a) = a { old.push(host(Xml::new("conditionalFormatting").with("sqref", &sqref(&c.areas))).child(a)); }
        if let Some(b) = b { new.push(host(Xml::new("x14:conditionalFormatting").with("xmlns:xm", XM)).child(b).child(Xml::new("xm:sqref").text(&sqref(&c.areas)))); }
    }
    x.put("conditionalFormatting", old);
    let any = new.elements().next().is_some();
    put_newer(x, "{78C0D931-6437-407d-A8EE-F0AAD7539E65}", any.then_some(new));
}
fn write_checks(s: &Sheet, x: &mut Slices) {
    let (mut old, mut new) = (Xml::new("dataValidations"), Xml::new("x14:dataValidations").with("xmlns:xm", XM));
    for c in &s.checks { if [&c.a, &c.b].iter().any(|f| f.contains('!') && !f.starts_with('"')) { new.push(write_newer_check(c)); } else { old.push(write_check(c)); } }
    for l in [&mut old, &mut new] { let n = l.elements().count(); l.set("count", &n.to_string()); }
    let any = new.elements().next().is_some();
    put_newer(x, "{CCE6A557-97BC-4b89-ADB6-D9C93CAAB3DF}", any.then_some(new));
    x.put("dataValidations", if old.elements().next().is_some() { vec![old] } else { vec![] });
}

pub(crate) fn table_parts(p: &Package) -> Vec<String> { p.parts.keys().filter(|k| k.starts_with("xl/tables/") && k.ends_with(".xml")).cloned().collect() }
/// The texts that a filter shows, by column.
fn shown(f: &Xml) -> BTreeMap<u32, (Vec<String>, bool)> {
    let mut out = BTreeMap::new();
    let start = f.attr("ref").and_then(read_range).map_or(0, |x| x.1.c0);
    for c in f.all("filterColumn") {
        let (Some(id), Some(l)) = (num(c, "colId"), c.get("filters")) else { continue };
        if l.get("dateGroupItem").is_some() { continue; }
        out.insert(start + id as u32, (l.all("filter").filter_map(|f| f.attr("val").map(String::from)).collect(), on(l.attr("blank"))));
    }
    out
}
/// Adds what only the XML shows to sheets the library has read. Returns the filter conditions of each sheet.
pub(crate) struct Found { pub filters: Vec<BTreeMap<u32, (Vec<String>, bool)>>, /** Formulas that fill an area, by sheet. */ pub arrays: Vec<(usize, Rect)> }
pub(crate) fn read(p: &Package, wb: &mut Workbook, theme: &Theme) -> Found {
    let mut arrays = Vec::new();
    let ink = Ink::new(p, Some(theme.clone()));
    let tables: Vec<(String, u32, Option<Xml>)> = table_parts(p).iter().filter_map(|t| { let t = p.xml(t)?.ok()?; Some((t.attr("displayName")?.into(), t.attr("id")?.parse().ok()?, t.get("tableStyleInfo").cloned())) }).collect();
    let parts = sheet_parts(p);
    let mut filters = vec![BTreeMap::new(); wb.sheets.len()];
    for (name, part) in &parts {
        let Some(i) = wb.sheet_index(name) else { continue };
        let Some(x) = p.parts.get(part).and_then(|b| slices(b)) else {
            // A sheet that is only a chart: nothing can be typed there.
            wb.sheet_mut(i).protected = true;
            continue;
        };
        let s = wb.sheet_mut(i);
        read_tail(s, &x, &p.rels(part), &ink);
        s.notes = crate::notes::read(p, part);
        for l in &mut s.lists {
            let Some((_, id, look)) = tables.iter().find(|t| t.0 == l.name) else { continue };
            l.id = *id;
            let Some(x) = look else { continue };
            l.style = x.attr("name").unwrap_or_default().into();
            for (to, k) in [(&mut l.row_bands, "showRowStripes"), (&mut l.col_bands, "showColumnStripes"), (&mut l.first, "showFirstColumn"), (&mut l.last, "showLastColumn")] { *to = on(x.attr(k)); }
        }
        for (at, _) in x.cells.match_indices(" t=\"array\"") {
            let Some((from, to)) = x.cells[..at].rfind('<').zip(x.cells[at..].find('>').map(|e| e + at)) else { continue };
            let area = x.cells[from..to].split_once("ref=\"").and_then(|r| r.1.split_once('"')).and_then(|r| read_range(r.0));
            if let Some((_, a)) = area.filter(|a| a.1.rows() * a.1.cols() > 1) { arrays.push((i, a)); }
        }
        if let Some(f) = x.head.get("sheetFormatPr") {
            wb.sheet_mut(i).col = num(f, "defaultColWidth").map_or(64.0, crate::xlsx::to_px);
            if let Some(h) = num(f, "defaultRowHeight") { wb.sheet_mut(i).row = (h / 0.75).round().clamp(4.0, 400.0); }
        } else { wb.sheet_mut(i).col = 64.0; }
        crate::outline::read(wb.sheet_mut(i), &x.head, &x.cells);
        // A width that is the usual one says nothing.
        let s = wb.sheet_mut(i);
        let col = s.col;
        s.widths.retain(|_, w| *w != col);
        if let Some(f) = x.tail.get("autoFilter") { filters[i] = shown(f); }
        if let Some(l) = wb.sheets[i].lists.iter().find(|l| l.buttons && x.tail.get("autoFilter").is_none()) {
            for part in table_parts(p) {
                let Some(Ok(t)) = p.xml(&part) else { continue };
                if t.attr("displayName") == Some(&l.name) { if let Some(f) = t.get("autoFilter") { filters[i] = shown(f); } }
            }
        }
    }
    if let Some(Ok(w)) = p.xml("xl/workbook.xml") {
        wb.shut = w.get("workbookProtection").filter(|p| crate::protect::is_shut(p)).map(|p| crate::protect::secret_of(p, "workbook"));
        for d in w.get("definedNames").map(|d| d.elements().collect::<Vec<_>>()).unwrap_or_default() {
            let (Some(name), refers) = (d.attr("name"), formula::from_file(&d.content())) else { continue };
            let scope = d.attr("localSheetId").and_then(|i| parts.get(i.parse::<usize>().ok()?)).map(|x| x.0.clone());
            if let Some(kind) = name.strip_prefix("_xlnm.") {
                let Some(i) = scope.as_ref().and_then(|s| wb.sheet_index(s)) else { continue };
                let ranges: Vec<Rect> = split_areas(&refers).iter().filter_map(|x| read_range(x).map(|x| x.1)).collect();
                match kind {
                    "Print_Area" => wb.sheet_mut(i).page.area = ranges.first().copied(),
                    "Print_Titles" => { let p = &mut wb.sheet_mut(i).page; p.title_rows = ranges.iter().find(|r| r.cols() > 16_000).map(|r| (r.r0, r.r1)); p.title_cols = ranges.iter().find(|r| r.rows() > 1_000_000).map(|r| (r.c0, r.c1)); }
                    _ => {}
                }
            } else { wb.names.push(Name::new(name, &refers, scope, on(d.attr("hidden")))); }
        }
    }
    Found { filters, arrays }
}
/// Splits "'a,b'!$1:$2,Sheet1!A1" at the commas outside quotes.
fn split_areas(s: &str) -> Vec<String> {
    let (mut out, mut quoted) = (vec![String::new()], false);
    for c in s.chars() { if c == '\'' { quoted = !quoted; } if c == ',' && !quoted { out.push(String::new()); } else { out.last_mut().unwrap().push(c); } }
    out
}

// ---- Writing ----

/// Joins what the library wrote (cells, sizes and styles) with everything else.
pub(crate) fn write(q: &Package, wb: &Workbook) -> Result<Package, String> {
    let mut trail = Trail::new(wb);
    let origin = wb.origin.as_ref();
    let missing = "Could not save the file: a sheet could not be written.";
    let mut p = origin.map_or_else(|| q.clone(), |o| o.pkg.clone());
    let part_of = |p: &Package, kind: &str| carry::part_of(p, kind);
    let theme = wb.base.as_ref().map(|b| b.theme().clone());
    let ink = Ink::new(&p, theme);
    let style_part = part_of(&p, "/styles").unwrap_or_else(|| "xl/styles.xml".into());
    let mut styles = carry::styles(q.xml("xl/styles.xml").ok_or("Could not save the file: its styles are missing.")??, origin.and_then(|_| p.xml(&style_part)).and_then(Result::ok).as_ref());
    crate::xlsx::put_looks(&mut styles);
    let from = sheet_parts(q);
    if origin.is_some() {
        for (kind, ty) in [("styles", "styles"), ("sharedStrings", "sharedStrings")] {
            let part = part_of(&p, &format!("/{kind}")).unwrap_or_else(|| {
                let part = format!("xl/{kind}.xml");
                p.add_rel("xl/workbook.xml", &format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}"), &part, false);
                p.set_type(&part, &format!("application/vnd.openxmlformats-officedocument.spreadsheetml.{ty}+xml"));
                part
            });
            if let Some(b) = q.parts.get(&format!("xl/{kind}.xml")) { p.parts.insert(part, b.clone()); } else { p.parts.remove(&part); carry::drop_rel(&mut p, "xl/workbook.xml", &part); }
        }
        // Excel makes the order of calculation again.
        if let Some(c) = part_of(&p, "/calcChain") { carry::drop_rel(&mut p, "xl/workbook.xml", &c); }
        follow_parts(&mut p, wb, &trail);
    } else {
        for t in table_parts(&p) { p.parts.remove(&t); for (_, s) in &from { carry::drop_rel(&mut p, s, &t); } }
    }
    let mut parts = Vec::new();
    let mut renamed = Vec::new();
    for (i, s) in wb.sheets.iter().enumerate() {
        let qpart = &from.get(i).ok_or(missing)?.1;
        let new = q.parts.get(qpart).and_then(|b| slices(b)).ok_or(missing)?;
        let old = trail.now[i].map(|id| &origin.unwrap().sheets[id]);
        // A sheet that is only a chart has no cells to write.
        if let Some(o) = old.filter(|o| !o.2 && s.cells.is_empty()) { parts.push(o.1.clone()); continue; }
        let was = old.and_then(|o| Some((o.1.clone(), slices(p.parts.get(&o.1)?)?)));
        let (part, mut x) = match was {
            Some((part, mut o)) => {
                let id = trail.now[i].unwrap();
                o.tail.children.retain_mut(|c| match c { Node::Element(e) => if e.name == "autoFilter" { trail.filter(e, id) } else { trail.tidy(e, id) }, _ => true });
                carry::namespaces(&mut o.head, &new.head);
                let mut pr = o.head.get("sheetPr").cloned().unwrap_or_else(|| Xml::new("sheetPr"));
                pr.remove("tabColor");
                if let Some(t) = new.head.at("sheetPr/tabColor") { pr.children.insert(0, Node::Element(t.clone())); }
                let format = o.head.get("sheetFormatPr").cloned();
                let mut head = Xml { children: vec![], ..o.head };
                if !pr.children.is_empty() || !pr.attrs.is_empty() { head.push(pr); }
                for e in new.head.elements().filter(|e| e.name != "sheetPr") { head.push(if e.name == "sheetFormatPr" { format.clone().unwrap_or_else(|| e.clone()) } else { e.clone() }); }
                (part, Slices { head, cells: new.cells, tail: o.tail })
            }
            None => {
                trail.now[i] = None;
                let part = if origin.is_some() { p.free_name("xl/worksheets/sheet", ".xml") } else { qpart.clone() };
                if origin.is_some() { p.set_type(&part, "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"); }
                p.parts.insert(part.clone(), vec![]);
                (part, new)
            }
        };
        let mut was = Sheet::new("");
        read_tail(&mut was, &x, &p.rels(&part), &ink);
        if was.merges != s.merges {
            let mut m = Xml::new("mergeCells").with("count", &s.merges.len().to_string());
            for a in &s.merges { m.push(Xml::new("mergeCell").with("ref", &write_range(*a, ""))); }
            x.put("mergeCells", if s.merges.is_empty() { vec![] } else { vec![m] });
        }
        if (was.protected, &was.guard) != (s.protected, &s.guard) { x.put("sheetProtection", if s.protected { vec![crate::protect::write(&s.guard)] } else { vec![] }); }
        if was.no_heads != s.no_heads {
            if x.head.at("sheetViews/sheetView").is_none() {
                x.head.remove("sheetViews");
                let at = x.head.children.iter().rposition(|n| matches!(n, Node::Element(e) if matches!(e.name.as_str(), "sheetPr" | "dimension"))).map_or(0, |i| i + 1);
                x.head.children.insert(at, Node::Element(Xml::new("sheetViews").child(Xml::new("sheetView").with("workbookViewId", "0"))));
            }
            if let Some(v) = x.head.get_mut("sheetViews").and_then(|v| v.get_mut("sheetView")) { if s.no_heads { v.set("showRowColHeaders", "0"); } else { v.unset("showRowColHeaders"); } }
        }
        // What did not change stays as Excel wrote it.
        if was.conds != s.conds { write_conds(s, i, &mut x, styles.get_mut("dxfs").unwrap()); }
        if was.checks != s.checks { write_checks(s, &mut x); }
        // Excel refuses a file in which a sparkline names cells that are gone.
        if was.sparks != s.sparks || s.sparks.iter().any(|g| g.cells.values().any(|f| f.contains("#REF!"))) { put_newer(&mut x, "{05C60535-1F16-4fd2-B633-F4F36F0B64E0}", crate::spark::write(&s.sparks, &ink)); }
        if was.links != s.links {
            x.head.set("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships");
            let rels = p.rels(&part);
            let old: Vec<(((u32, u32), String), Xml)> = x.tail.get("hyperlinks").map(|l| l.all("hyperlink").filter_map(|h| Some((read_link(h, &rels)?, h.clone()))).collect()).unwrap_or_default();
            let mut l = Xml::new("hyperlinks");
            for (&(c, r), to) in &s.links {
                if let Some(o) = old.iter().find(|o| o.0.0 == (c, r) && o.0.1 == *to) { l.push(o.1.clone()); continue; }
                let mut h = Xml::new("hyperlink").with("ref", &formula::cell_name(r, c));
                if let Some(place) = to.strip_prefix('#') { h.set("location", place); } else { h.set("r:id", &p.add_rel(&part, LINK, to, true)); }
                l.push(h);
            }
            x.put("hyperlinks", if s.links.is_empty() { vec![] } else { vec![l] });
        }
        write_page(&mut x, &was.page, &s.page, trail.now[i].is_none());
        renamed.extend(crate::tables::write(&mut p, q, qpart, &part, &mut x, wb, i, &trail));
        if let Some(f) = s.filter.as_ref().filter(|f| !s.lists.iter().any(|l| l.filtered(f.rect))) {
            let a = write_filter(wb, i, f, x.tail.get("autoFilter"));
            x.put("autoFilter", vec![a]);
        } else { x.put("autoFilter", vec![]); }
        let mut f = x.head.get("sheetFormatPr").cloned().unwrap_or_else(|| Xml::new("sheetFormatPr").with("defaultRowHeight", "15"));
        f.set("defaultRowHeight", &format!("{}", s.row * 0.75));
        if num(&f, "defaultColWidth").map_or(64.0, crate::xlsx::to_px) != s.col { f.set("defaultColWidth", &format!("{}", crate::xlsx::to_chars(s.col))); }
        match x.head.get_mut("sheetFormatPr") { Some(old) => *old = f, None => x.head.push(f) }
        crate::outline::write(s, &mut x.head, &mut x.cells);
        let cols = crate::outline::write_cols(s, x.head.get("cols"));
        x.head.remove("cols");
        x.head.children.extend(cols.map(Node::Element));
        crate::drawing::write(&mut p, &part, &mut x, wb, i, &trail);
        crate::notes::write(&mut p, &part, &mut x, wb, i, &trail);
        carry::dress(&mut x.cells, wb, i, &trail, &mut styles, &mut p);
        p.parts.insert(part.clone(), x.join());
        parts.push(part);
    }
    crate::pivotfile::write(&mut p, wb, &parts, &mut styles);
    let dxfs = styles.get_mut("dxfs").unwrap();
    let n = dxfs.elements().count();
    dxfs.set("count", &n.to_string());
    if n == 0 { styles.remove("dxfs"); }
    p.set_xml(&style_part, &styles);
    // PivotTables find their table by its name.
    for k in p.parts.keys().filter(|k| k.starts_with("xl/pivotCache/pivotCacheDefinition")).cloned().collect::<Vec<_>>() {
        let Some(Ok(mut c)) = p.xml(&k).filter(|_| !renamed.is_empty()) else { continue };
        let Some(s) = c.get_mut("cacheSource").and_then(|s| s.get_mut("worksheetSource")) else { continue };
        if let Some((_, new)) = renamed.iter().find(|r: &&(String, String)| s.attr("name") == Some(&r.0)) { s.set("name", new); p.set_xml(&k, &c); }
    }
    write_book(&mut p, wb, &trail, &parts)?;
    crate::slicers::write(&mut p, wb, &parts, &trail);
    crate::slicers::prune(&mut p, &parts);
    if let Some(o) = origin { carry::sweep(&mut p, &o.pkg); }
    Ok(p)
}

/// Charts and PivotTables name cells in parts of their own.
fn follow_parts(p: &mut Package, wb: &Workbook, trail: &Trail) {
    let sheets = &wb.origin.as_ref().unwrap().sheets;
    if trail.is_still() { return; }
    for k in p.parts.keys().filter(|k| k.starts_with("xl/charts/chart") && k.ends_with(".xml")).cloned().collect::<Vec<_>>() {
        let Some(Ok(mut x)) = p.xml(&k) else { continue };
        let mut changed = false;
        carry::each_mut(&mut x, &mut |e| if local(e) == "f" && e.elements().next().is_none() {
            let f = e.content();
            let n = trail.formula(&f, None);
            if n != f { e.children = vec![Node::Text(n)]; changed = true; }
        });
        if changed { p.set_xml(&k, &x); }
    }
    for (id, (_, part, _)) in sheets.iter().enumerate() {
        for r in p.rels(part).into_iter().filter(|r| r.kind.ends_with("/pivotTable")) {
            let Some(Ok(mut x)) = p.xml(&r.target) else { continue };
            let Some(l) = x.get_mut("location") else { continue };
            let Some(a) = l.attr("ref").and_then(read_range).map(|a| a.1) else { continue };
            match trail.rect(a, id) { Some(to) if to != a => { l.set("ref", &write_range(to, "")); p.set_xml(&r.target, &x); } Some(_) => {} None => carry::drop_rel(p, part, &r.target) }
        }
    }
    for k in p.parts.keys().filter(|k| k.starts_with("xl/pivotCache/pivotCacheDefinition")).cloned().collect::<Vec<_>>() {
        let Some(Ok(mut x)) = p.xml(&k) else { continue };
        let Some(s) = x.get_mut("cacheSource").and_then(|s| s.get_mut("worksheetSource")) else { continue };
        let Some(id) = s.attr("sheet").and_then(|n| sheets.iter().position(|s| s.0 == n)) else { continue };
        let Some(i) = trail.now.iter().position(|n| *n == Some(id)) else { continue };
        s.set("sheet", &wb.sheets[i].name);
        if let Some(a) = s.attr("ref").and_then(read_range).and_then(|a| trail.rect(a.1, id)) { s.set("ref", &write_range(a, "")); }
        p.set_xml(&k, &x);
    }
}

/// The filter of a list: Gridwell's own conditions, or those of the file while they still hide something.
pub(crate) fn write_filter(wb: &Workbook, i: usize, f: &Filter, old: Option<&Xml>) -> Xml {
    let s = &wb.sheets[i];
    let same = old.filter(|o| o.attr("ref").and_then(read_range).is_some_and(|a| a.1 == f.rect));
    let mut a = same.cloned().unwrap_or_else(|| Xml::new("autoFilter").with("ref", &write_range(f.rect, "")));
    let hiding = s.hidden.range(f.rect.r0..=f.rect.r1).next().is_some();
    let known = shown(&a);
    a.children.retain(|c| {
        let Node::Element(e) = c else { return true };
        let Some(id) = num(e, "colId").filter(|_| e.name == "filterColumn") else { return true };
        let c = f.rect.c0 + id as u32;
        e.elements().next().is_none() || hiding && !f.excluded.contains_key(&c) && !known.contains_key(&c)
    });
    for (c, out) in f.excluded.iter().rev() {
        let mut l = Xml::new("filters");
        let mut texts: Vec<String> = (f.rect.r0 + 1..=f.rect.r1).map(|r| wb.display((i, r, *c))).filter(|t| !out.contains(t)).collect();
        texts.sort_unstable();
        texts.dedup();
        for t in texts { if t.is_empty() { l.set("blank", "1"); } else { l.push(Xml::new("filter").with("val", &t)); } }
        a.children.insert(0, Node::Element(Xml::new("filterColumn").with("colId", &(c - f.rect.c0).to_string()).child(l)));
    }
    let id = |c: &Node| match c { Node::Element(e) if e.name == "filterColumn" => num(e, "colId").unwrap_or(0.0) as u32, _ => u32::MAX };
    a.children.sort_by_key(id);
    a
}

fn write_book(p: &mut Package, wb: &Workbook, trail: &Trail, parts: &[String]) -> Result<(), String> {
    const BOOK: &str = "xl/workbook.xml";
    let mut w = p.xml(BOOK).ok_or("Could not save the file: its list of sheets is missing.")??;
    let old: Vec<Xml> = w.get("sheets").map(|s| s.elements().cloned().collect()).unwrap_or_default();
    let open = w.at("bookViews/workbookView").and_then(|v| num(v, "activeTab")).unwrap_or(0.0) as usize;
    let rels = p.rels(BOOK);
    let mut next = old.iter().filter_map(|s| num(s, "sheetId")).fold(0.0, f64::max) as u32;
    let mut list = Xml::new("sheets");
    let mut kept = Vec::new();
    for (i, s) in wb.sheets.iter().enumerate() {
        // Slicers and PivotTables know a sheet by its number, so that stays.
        let was = old.iter().position(|o| o.attrs.iter().find(|a| a.0.ends_with(":id")).is_some_and(|id| rels.iter().any(|r| r.id == id.1 && r.target == parts[i])));
        let mut x = was.map(|w| old[w].clone()).unwrap_or_else(|| { next += 1; Xml::new("sheet").with("name", "").with("sheetId", &next.to_string()) });
        x.set("name", &s.name);
        if was.is_none() { w.set("xmlns:r", "http://schemas.openxmlformats.org/officeDocument/2006/relationships"); x.set("r:id", &p.add_rel(BOOK, "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet", &parts[i], false)); }
        if !s.concealed { x.unset("state"); } else if x.attr("state").is_none_or(|v| v == "visible") { x.set("state", "hidden"); }
        kept.push(was);
        list.push(x);
    }
    for (_, part, _) in wb.origin.iter().flat_map(|o| &o.sheets) { if !parts.contains(part) { carry::drop_rel(p, BOOK, part); } }
    match w.get_mut("sheets") { Some(s) => *s = list, None => w.push(list) }
    let open = kept.iter().position(|k| *k == Some(open)).filter(|i| !wb.sheets[*i].concealed).or_else(|| wb.sheets.iter().position(|s| !s.concealed)).unwrap_or(0);
    if let Some(v) = w.get_mut("bookViews").and_then(|v| v.get_mut("workbookView")) { if open > 0 || v.attr("activeTab").is_some() { v.set("activeTab", &open.to_string()); } v.unset("firstSheet"); }

    crate::protect::write_shut(&mut w, &wb.shut);

    let was: Vec<Xml> = w.get("definedNames").map(|d| d.elements().cloned().collect()).unwrap_or_default();
    let mut names = Vec::new();
    // The sheet that a name of the file belongs to, as it is now.
    let home = |x: &Xml| x.attr("localSheetId").and_then(|i| i.parse::<usize>().ok()).map(|id| trail.now.iter().position(|n| *n == Some(id)));
    let find = |name: &str, scope: Option<usize>| was.iter().find(|x| wb.origin.is_some() && x.attr("name") == Some(name) && home(x).unwrap_or(None) == scope && x.attr("localSheetId").is_some() == scope.is_some());
    let mut add = |name: &str, refers: String, scope: Option<usize>, hidden: bool| {
        // Comments and the like stay with their name.
        let mut x = find(name, scope).cloned().unwrap_or_else(|| Xml::new("definedName").with("name", name));
        x.children.clear();
        if let Some(i) = scope { x.set("localSheetId", &i.to_string()); }
        if hidden { x.set("hidden", "1"); } else { x.unset("hidden"); }
        names.push(x.text(&refers));
    };
    for n in &wb.names {
        let scope = n.scope.as_ref().map(|s| wb.sheet_index(s));
        if scope != Some(None) { add(&n.name, formula::to_file(&n.refers), scope.flatten(), n.hidden); }
    }
    for (i, s) in wb.sheets.iter().enumerate() {
        let q = formula::quote_sheet(&s.name);
        let before = |name: &str| find(name, Some(i)).map(|x| split_areas(&trail.formula(&x.content(), None))).unwrap_or_default().into_iter().filter_map(|t| read_range(&t).map(|a| a.1)).collect::<Vec<_>>();
        if let Some(f) = s.filter.as_ref().filter(|f| !s.lists.iter().any(|l| l.filtered(f.rect))) { add("_xlnm._FilterDatabase", format!("{q}!{}", write_range(f.rect, "$")), Some(i), true); }
        if let Some(a) = s.page.area {
            // Only the first of several areas is shown; the others stay while it does.
            let mut all = before("_xlnm.Print_Area");
            if all.first() != Some(&a) { all = vec![a]; }
            add("_xlnm.Print_Area", all.iter().map(|a| format!("{q}!{}", write_range(*a, "$"))).collect::<Vec<_>>().join(","), Some(i), false);
        }
        let mut titles: Vec<String> = s.page.title_cols.iter().map(|(a, b)| format!("{q}!${}:${}", formula::col_name(*a), formula::col_name(*b))).collect();
        if let Some((a, b)) = s.page.title_rows { titles.push(format!("{q}!${}:${}", a + 1, b + 1)); }
        if !titles.is_empty() { add("_xlnm.Print_Titles", titles.join(","), Some(i), false); }
    }
    for x in &was {
        let name = x.attr("name").unwrap_or("");
        if wb.origin.is_none() || !name.starts_with("_xlnm.") || matches!(name, "_xlnm._FilterDatabase" | "_xlnm.Print_Area" | "_xlnm.Print_Titles") { continue; }
        let scope = home(x);
        if scope == Some(None) { continue; }
        let mut n = x.clone();
        if let Some(Some(i)) = scope { n.set("localSheetId", &i.to_string()); }
        n.children = vec![Node::Text(trail.formula(&x.content(), None))];
        names.push(n);
    }
    w.remove("definedNames");
    let after = |w: &Xml, l: &[&str]| w.children.iter().rposition(|c| matches!(c, Node::Element(e) if l.contains(&e.name.as_str()))).map_or(w.children.len(), |i| i + 1);
    if !names.is_empty() {
        let mut d = Xml::new("definedNames");
        names.into_iter().for_each(|n| d.push(n));
        // External books and function groups come between the sheets and the names.
        let at = after(&w, &["sheets", "functionGroups", "externalReferences"]);
        w.children.insert(at, Node::Element(d));
    }
    // Excel works everything out again when it opens the file.
    match w.get_mut("calcPr") {
        Some(c) => c.set("fullCalcOnLoad", "1"),
        None => { let at = after(&w, &["sheets", "functionGroups", "externalReferences", "definedNames"]); w.children.insert(at, Node::Element(Xml::new("calcPr").with("fullCalcOnLoad", "1"))); }
    }
    p.set_xml(BOOK, &w);
    Ok(())
}

fn write_page(x: &mut Slices, was: &Page, p: &Page, new: bool) {
    let n = |v: f64| format!("{v}");
    if was.margins != p.margins || x.tail.get("pageMargins").is_none() {
        let mut m = x.tail.get("pageMargins").cloned().unwrap_or_else(|| Xml::new("pageMargins").with("header", "0.3").with("footer", "0.3"));
        for (i, k) in ["left", "right", "top", "bottom"].iter().enumerate() { m.set(k, &n(p.margins[i])); }
        x.put("pageMargins", vec![m]);
    }
    if (was.landscape, was.paper, was.scale, was.fit) != (p.landscape, p.paper, p.scale, p.fit) || new && x.tail.get("pageSetup").is_none() {
        let mut m = x.tail.get("pageSetup").cloned().unwrap_or_else(|| Xml::new("pageSetup"));
        m.set("paperSize", &p.paper.to_string());
        m.set("orientation", if p.landscape { "landscape" } else { "portrait" });
        for k in ["scale", "fitToWidth", "fitToHeight"] { m.unset(k); }
        if let Some((w, h)) = p.fit { m.set("fitToWidth", &w.to_string()); m.set("fitToHeight", &h.to_string()); } else if p.scale != 100 { m.set("scale", &p.scale.to_string()); }
        x.put("pageSetup", vec![m]);
        if x.head.get("sheetPr").is_none() { x.head.children.insert(0, Node::Element(Xml::new("sheetPr"))); }
        let pr = x.head.get_mut("sheetPr").unwrap();
        let mut f = pr.get("pageSetUpPr").cloned().unwrap_or_else(|| Xml::new("pageSetUpPr"));
        if p.fit.is_some() { f.set("fitToPage", "1"); } else { f.unset("fitToPage"); }
        pr.remove("pageSetUpPr");
        if !f.attrs.is_empty() { pr.push(f); }
    }
    if (was.gridlines, was.headings, was.center, was.middle) != (p.gridlines, p.headings, p.center, p.middle) {
        let mut m = x.tail.get("printOptions").cloned().unwrap_or_else(|| Xml::new("printOptions"));
        for (k, v) in [("gridLines", p.gridlines), ("headings", p.headings), ("horizontalCentered", p.center), ("verticalCentered", p.middle)] { if v { m.set(k, "1"); } else { m.unset(k); } }
        x.put("printOptions", if m.attrs.is_empty() { vec![] } else { vec![m] });
    }
    if (&was.header, &was.footer) != (&p.header, &p.footer) {
        let mut m = x.tail.get("headerFooter").cloned().unwrap_or_else(|| Xml::new("headerFooter"));
        for (k, v) in [("oddFooter", &p.footer), ("oddHeader", &p.header)] { m.remove(k); if !v.is_empty() { m.children.insert(0, Node::Element(Xml::new(k).text(v))); } }
        x.put("headerFooter", if m.children.is_empty() { vec![] } else { vec![m] });
    }
    for (name, old, new, max) in [("rowBreaks", &was.breaks, &p.breaks, "16383"), ("colBreaks", &was.col_breaks, &p.col_breaks, "1048575")] {
        if old == new { continue; }
        let k = new.len().to_string();
        let mut m = Xml::new(name).with("count", &k).with("manualBreakCount", &k);
        for r in new { m.push(Xml::new("brk").with("id", &r.to_string()).with("max", max).with("man", "1")); }
        x.put(name, if new.is_empty() { vec![] } else { vec![m] });
    }
}

