//! Notes on cells. Excel keeps their texts in one part and their boxes in another, old-fashioned one,
//! which also holds buttons and the like. Comments with replies have a third part.
use crate::carry::{child, child_mut, drop_rel, local, num_of, Trail};
use crate::formula::cell_name;
use crate::parts::Slices;
use crate::workbook::Workbook;
use crate::xlsx::read_range;
use ooxml::{Node, Package, Xml};
use std::collections::{BTreeMap, BTreeSet};

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
type At = (u32, u32); // column and row, as the sheet keeps notes
fn target(p: &Package, part: &str, kind: &str) -> Option<String> { p.rels(part).into_iter().find(|r| r.kind.ends_with(kind)).map(|r| r.target) }
fn at(x: &Xml) -> Option<At> { x.attr("ref").and_then(read_range).map(|a| (a.1.c0, a.1.r0)) }
fn text_of(x: &Xml) -> String { x.elements().map(|e| match local(e) { "t" => e.content(), "rPh" => String::new(), _ => text_of(e) }).collect() }

/// The notes of a sheet. A comment with replies reads as one line for each.
pub(crate) fn read(p: &Package, part: &str) -> BTreeMap<At, String> {
    let mut out: BTreeMap<At, String> = target(p, part, "/comments").and_then(|t| p.xml(&t)).and_then(Result::ok)
        .and_then(|x| child(&x, "commentList").map(|l| l.elements().filter_map(|c| Some((at(c)?, child(c, "text").map(text_of).unwrap_or_default()))).collect())).unwrap_or_default();
    let Some(Ok(t)) = target(p, part, "/threadedComment").and_then(|t| p.xml(&t)) else { return out };
    let people: BTreeMap<String, String> = crate::carry::part_of(p, "/person").and_then(|t| p.xml(&t)).and_then(Result::ok).map(|x| x.elements().filter_map(|e| Some((e.attr("id")?.into(), e.attr("displayName")?.into()))).collect()).unwrap_or_default();
    let mut talks: BTreeMap<At, Vec<String>> = BTreeMap::new();
    for c in t.elements() {
        let Some(k) = at(c) else { continue };
        let who = c.attr("personId").and_then(|i| people.get(i)).map(|n| format!("{n}: ")).unwrap_or_default();
        talks.entry(k).or_default().push(who + &child(c, "text").map(Xml::content).unwrap_or_default());
    }
    for (k, l) in talks { out.insert(k, l.join("\n")); }
    out
}

pub(crate) fn write(p: &mut Package, part: &str, x: &mut Slices, wb: &Workbook, i: usize, trail: &Trail) {
    let notes = &wb.sheets[i].notes;
    let was: BTreeMap<At, String> = if trail.now[i].is_some() { read(p, part) } else { BTreeMap::new() };
    let to = |(c, r): At| trail.now[i].and_then(|id| trail.cell(r, c, id)).map(|(r, c)| (c, r));
    // Those that are as they were, by where they were.
    let same: BTreeSet<At> = was.iter().filter(|(k, t)| to(**k).is_some_and(|k| notes.get(&k) == Some(t))).map(|x| *x.0).collect();
    let still = |x: &Xml| at(x).filter(|k| same.contains(k)).and_then(to);
    let kept: BTreeSet<At> = same.iter().filter_map(|k| to(*k)).collect();
    let new: Vec<(&At, &String)> = notes.iter().filter(|(k, _)| !kept.contains(k)).collect();

    if let Some(t) = target(p, part, "/threadedComment") {
        if let Some(Ok(mut l)) = p.xml(&t) {
            l.children.retain_mut(|c| match c { Node::Element(e) => still(e).map(|(c, r)| e.set("ref", &cell_name(r, c))).is_some(), _ => true });
            if l.elements().next().is_some() { p.set_xml(&t, &l); } else { drop_rel(p, part, &t); }
        }
    }
    let old = target(p, part, "/comments");
    if let Some(t) = old.clone().or_else(|| (!new.is_empty()).then(|| p.free_name("xl/comments", ".xml"))) {
        let mut l = old.as_ref().and_then(|t| p.xml(t)).and_then(Result::ok).unwrap_or_else(|| Xml::new("comments").with("xmlns", "http://schemas.openxmlformats.org/spreadsheetml/2006/main").child(Xml::new("authors")).child(Xml::new("commentList")));
        let mut author = 0;
        if let Some(a) = child_mut(&mut l, "authors").filter(|_| !new.is_empty()) {
            let at = a.elements().position(|x| x.content() == "Gridwell");
            if at.is_none() { a.push(Xml::new("author").text("Gridwell")); }
            author = at.unwrap_or(a.elements().count().saturating_sub(1));
        }
        if let Some(list) = child_mut(&mut l, "commentList") {
            list.children.retain_mut(|c| match c { Node::Element(e) => still(e).map(|(c, r)| e.set("ref", &cell_name(r, c))).is_some(), _ => true });
            for &(&(c, r), text) in &new { list.push(Xml::new("comment").with("ref", &cell_name(r, c)).with("authorId", &author.to_string()).child(Xml::new("text").child(Xml::new("r").child(Xml::new("t").with("xml:space", "preserve").text(text))))); }
        }
        if notes.is_empty() { drop_rel(p, part, &t); } else {
            p.set_xml(&t, &l);
            if old.is_none() { p.set_type(&t, "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml"); p.add_rel(part, &format!("{REL}/comments"), &t, false); }
        }
    }
    boxes(p, part, x, trail, trail.now[i], &same, &new);
}

/// The boxes of the notes, and the controls that lie beside them in the same part.
fn boxes(p: &mut Package, part: &str, x: &mut Slices, trail: &Trail, home: Option<usize>, same: &BTreeSet<At>, new: &[(&At, &String)]) {
    let id = x.tail.get("legacyDrawing").and_then(|d| d.attrs.iter().find(|a| a.0.ends_with(":id"))).map(|a| a.1.clone());
    let old = id.and_then(|id| p.rels(part).into_iter().find(|r| r.id == id)).map(|r| r.target);
    if old.is_none() && new.is_empty() { return; }
    let mut v = old.as_ref().and_then(|t| p.parts.get(t)).and_then(|b| Xml::parse(String::from_utf8_lossy(b).replace("<br>", "<br/>").as_bytes()).ok())
        .unwrap_or_else(|| Xml::parse(br#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel"><o:shapelayout v:ext="edit"><o:idmap v:ext="edit" data="1"/></o:shapelayout></xml>"#).unwrap());
    if let Some(id) = home {
        v.children.retain_mut(|n| {
            let Node::Element(e) = n else { return true };
            if e.name != "v:shape" { return true; }
            let Some(d) = child_mut(e, "ClientData") else { return true };
            let mut moved = (0, 0);
            if d.attr("ObjectType") == Some("Note") {
                let (Some(r), Some(c)) = (num_of(d, "Row"), num_of(d, "Column")) else { return true };
                if !same.contains(&(c, r)) { return false; }
                let Some((r2, c2)) = trail.cell(r, c, id) else { return false };
                for (k, v) in [("Row", r2), ("Column", c2)] { if let Some(e) = child_mut(d, k) { e.children = vec![Node::Text(v.to_string())]; } }
                moved = (i64::from(r2) - i64::from(r), i64::from(c2) - i64::from(c));
            } else if let Some(a) = child(d, "Anchor").map(anchor).filter(|a| a.len() == 8) {
                let (r, c) = trail.corner(a[2] as u32, a[0] as u32, id);
                moved = (i64::from(r) - a[2], i64::from(c) - a[0]);
            }
            if moved != (0, 0) { if let Some(a) = child_mut(d, "Anchor") {
                let mut l = anchor(a);
                if l.len() == 8 { for (i, by) in [(0, moved.1), (2, moved.0), (4, moved.1), (6, moved.0)] { l[i] = (l[i] + by).max(0); } a.children = vec![Node::Text(l.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))]; }
            } }
            true
        });
    }
    if !new.is_empty() && !v.elements().any(|e| e.attr("id") == Some("_x0000_t202")) {
        v.push(Xml::parse(br#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#).unwrap());
    }
    let block = v.elements().find_map(|e| child(e, "idmap")).and_then(|m| m.attr("data")?.split(',').next()?.trim().parse::<u32>().ok()).unwrap_or(1) * 1024;
    let mut spid = v.elements().filter_map(|e| e.attr("id")?.strip_prefix("_x0000_s")?.parse::<u32>().ok()).max().unwrap_or(block).max(block);
    for &(&(c, r), text) in new {
        spid += 1;
        let lines: usize = text.lines().map(|l| 1 + l.chars().count() / 22).sum();
        let top = r.saturating_sub(1);
        v.push(Xml::parse(format!(r##"<v:shape id="_x0000_s{spid}" type="#_x0000_t202" style="position:absolute;margin-left:60pt;margin-top:2pt;width:108pt;height:59pt;z-index:{};visibility:hidden" fillcolor="infoBackground [80]" strokecolor="none [81]" o:insetmode="auto"><v:fill color2="infoBackground [80]"/><v:shadow color="none [81]" obscured="t"/><v:path o:connecttype="none"/><v:textbox style="mso-direction-alt:auto"><div style="text-align:left"></div></v:textbox><x:ClientData ObjectType="Note"><x:MoveWithCells/><x:SizeWithCells/><x:Anchor>{}, 15, {top}, 10, {}, 31, {}, 9</x:Anchor><x:AutoFill>False</x:AutoFill><x:Row>{r}</x:Row><x:Column>{c}</x:Column></x:ClientData></v:shape>"##, spid - block, c + 1, c + 3, top as usize + lines.clamp(4, 20)).as_bytes()).unwrap());
    }
    if !v.elements().any(|e| e.name == "v:shape" || e.name == "v:group") {
        if let Some(t) = old { x.put("legacyDrawing", vec![]); drop_rel(p, part, &t); }
        return;
    }
    let t = old.clone().unwrap_or_else(|| p.free_name("xl/drawings/vmlDrawing", ".vml"));
    p.set_xml(&t, &v);
    if old.is_none() {
        p.set_default_type("vml", "application/vnd.openxmlformats-officedocument.vmlDrawing");
        let id = p.add_rel(part, &format!("{REL}/vmlDrawing"), &t, false);
        x.head.set("xmlns:r", REL);
        x.put("legacyDrawing", vec![Xml::new("legacyDrawing").with("r:id", &id)]);
    }
}
fn anchor(x: &Xml) -> Vec<i64> { x.content().split(',').filter_map(|v| v.trim().parse().ok()).collect() }
