//! What lies over the cells of a file: charts, pictures and the objects that are only kept.
use crate::slicers::Slicer;
use crate::carry::{child, deep, child_mut, drop_rel, each_mut, follow, local, num_of, Origin, Trail};
use crate::extras::Picture;
use crate::parts::Slices;
use crate::shapes::{self, Shape};
use crate::structure::Chart;
use crate::workbook::{Sheet, Workbook};
use ooxml::{Node, Package, Xml};
use std::sync::Arc;

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const EMU: u32 = 9525; // Excel's drawing units in one pixel

/// Which object of the file's drawing something was read from. It never makes two things differ.
#[derive(Clone, Copy, Debug, Default)]
pub struct Source(pub(crate) Option<usize>);
impl PartialEq for Source { fn eq(&self, _: &Source) -> bool { true } }

enum Thing { Chart(String), Picture(String), /** A slicer, by its name. */ Slicer(String), Shape, Other }
fn thing(p: &Package, drawing: &str, a: &Xml) -> Thing {
    let target = |id: Option<&(String, String)>| id.and_then(|id| p.rels(drawing).into_iter().find(|r| r.id == id.1 && !r.external)).map(|r| r.target);
    if let Some(d) = follow(a, "graphicFrame/graphic/graphicData").filter(|d| d.attr("uri").is_some_and(|u| u.ends_with("/2006/chart"))) {
        return target(child(d, "chart").and_then(|c| c.attrs.iter().find(|a| a.0.ends_with(":id")))).map_or(Thing::Other, Thing::Chart);
    }
    if let Some(b) = follow(a, "pic/blipFill/blip") { return target(b.attrs.iter().find(|a| a.0.ends_with(":embed"))).map_or(Thing::Other, Thing::Picture); }
    if let Some(n) = child(a, "AlternateContent").and_then(|a| deep(a, "graphicData")).and_then(|d| child(d, "slicer")).and_then(|s| s.attr("name")) { return Thing::Slicer(n.into()); }
    if child(a, "sp").or_else(|| child(a, "cxnSp")).is_some() { return Thing::Shape; }
    Thing::Other
}

#[derive(PartialEq, Clone, Copy)]
struct Place { r: u32, c: u32, dx: u32, dy: u32, w: u32, h: u32 }
pub(crate) fn col_px(s: &Sheet, c: u32) -> u32 { if s.hidden_cols.contains(&c) { 0 } else { s.widths.get(&c).copied().unwrap_or(s.col) as u32 } }
pub(crate) fn row_px(s: &Sheet, r: u32) -> u32 { if s.hidden.contains(&r) { 0 } else { s.heights.get(&r).copied().unwrap_or(s.row) as u32 } }
/// Finds the cell and offset that lie `px` to the right of (or below) a cell.
fn walk(start: u32, px: u32, size: impl Fn(u32) -> u32) -> (u32, u32) {
    let (mut i, mut left) = (start, px);
    while i < start + 100_000 && left >= size(i) { left -= size(i); i += 1; }
    (i, left)
}
fn place(a: &Xml, s: &Sheet) -> Option<Place> {
    let off = |x: &Xml, k: &str| child(x, k).and_then(|e| e.content().trim().parse::<i64>().ok()).unwrap_or(0).max(0) as u32 / EMU;
    let from = child(a, "from")?;
    let (r, c, dx, dy) = (num_of(from, "row")?, num_of(from, "col")?, off(from, "colOff"), off(from, "rowOff"));
    let (w, h) = match (child(a, "to"), child(a, "ext")) {
        (Some(to), _) => {
            let span = |a: u32, b: u32, size: &dyn Fn(u32) -> u32| (a..b.min(a + 2000)).map(size).sum::<u32>();
            ((span(c, num_of(to, "col")?, &|c| col_px(s, c)) + off(to, "colOff")).saturating_sub(dx), (span(r, num_of(to, "row")?, &|r| row_px(s, r)) + off(to, "rowOff")).saturating_sub(dy))
        }
        (_, Some(e)) => { let n = |k: &str| e.attr(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0).max(0) as u32 / EMU; (n("cx"), n("cy")) }
        _ => return None,
    };
    Some(Place { r, c, dx, dy, w, h })
}
fn corner(name: &str, c: (u32, u32), r: (u32, u32)) -> Xml {
    let e = |k: &str, v: u32| Xml::new(k).text(&v.to_string());
    Xml::new(name).child(e("xdr:col", c.0)).child(e("xdr:colOff", c.1 * EMU)).child(e("xdr:row", r.0)).child(e("xdr:rowOff", r.1 * EMU))
}
fn put_place(a: &mut Xml, s: &Sheet, p: Place) {
    let to = corner("xdr:to", walk(p.c, p.dx + p.w, |c| col_px(s, c)), walk(p.r, p.dy + p.h, |r| row_px(s, r)));
    for (k, new) in [("from", corner("xdr:from", (p.c, p.dx), (p.r, p.dy))), ("to", to)] { if let Some(e) = child_mut(a, k) { e.children = new.children; } }
    if let Some(e) = child_mut(a, "ext") { e.set("cx", &(p.w * EMU).to_string()); e.set("cy", &(p.h * EMU).to_string()); }
}
fn left(s: &Sheet, c: u32) -> u32 { c * s.col as u32 + s.widths.range(..c).map(|(_, w)| *w as u32).sum::<u32>() - s.widths.range(..c).count() as u32 * s.col as u32 - s.hidden_cols.range(..c).map(|c| s.widths.get(c).copied().unwrap_or(s.col) as u32).sum::<u32>() }
fn top(s: &Sheet, r: u32) -> u32 { r * s.row as u32 + s.heights.range(..r).map(|(_, h)| *h as u32).sum::<u32>() - s.heights.range(..r).count() as u32 * s.row as u32 - s.hidden.range(..r).map(|r| s.heights.get(r).copied().unwrap_or(s.row) as u32).sum::<u32>() }
/// The place of something that is fixed to the sheet and not to its cells.
fn fixed(s: &Sheet, x: &Slicer) -> Place { let ((c, dx), (r, dy)) = (walk(0, x.x, |c| col_px(s, c)), walk(0, x.y, |r| row_px(s, r))); Place { r, c, dx, dy, w: x.w, h: x.h } }
fn chart_place(p: Place) -> Place { Place { w: p.w.clamp(240, 1600), h: p.h.clamp(160, 1000), ..p } }
fn of_chart(c: &Chart) -> Place { Place { r: c.r, c: c.c, dx: c.dx, dy: c.dy, w: c.w, h: c.h } }
fn of_picture(p: &Picture) -> Place { Place { r: p.r, c: p.c, dx: p.dx, dy: p.dy, w: p.w, h: p.h } }
fn of_shape(s: &Sheet, x: &Shape) -> Place { let p = Place { r: x.r, c: x.c, dx: x.dx, dy: x.dy, w: x.w, h: x.h }; if x.on_side() { quarter(s, p) } else { p } }
/// The same middle, with width and height changed over.
fn quarter(s: &Sheet, p: Place) -> Place {
    let mid = |at: u32, a: u32, b: u32| (at + a / 2).saturating_sub(b / 2);
    let ((c, dx), (r, dy)) = (walk(0, mid(left(s, p.c) + p.dx, p.w, p.h), |c| col_px(s, c)), walk(0, mid(top(s, p.r) + p.dy, p.h, p.w), |r| row_px(s, r)));
    Place { r, c, dx, dy, w: p.h, h: p.w }
}
fn picture_place(p: Place) -> Place { Place { w: p.w.max(8), h: p.h.max(8), ..p } }

/// The drawing of a sheet, by the name of its part.
pub(crate) fn drawing_of(p: &Package, part: &str, tail: &Xml) -> Option<String> {
    let id = &tail.get("drawing")?.attrs.iter().find(|a| a.0.ends_with(":id"))?.1;
    p.rels(part).into_iter().find(|r| r.id == *id).map(|r| r.target)
}

/// Finds the charts and pictures that can be shown.
pub(crate) fn read(o: &mut Origin, wb: &mut Workbook) {
    for (id, (name, part, grid)) in o.sheets.iter().enumerate() {
        let Some(i) = wb.sheet_index(name).filter(|_| *grid) else { continue };
        let Some(x) = o.pkg.parts.get(part).and_then(|b| crate::parts::slices(b)) else { continue };
        let Some(d) = drawing_of(&o.pkg, part, &x.tail) else { continue };
        let Some(Ok(root)) = o.pkg.xml(&d) else { continue };
        let (mut charts, mut pictures, mut slicers, mut drawn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let inks = crate::chartlook::theme(Some(&o.pkg));
        let known = crate::slicers::read(&o.pkg, wb, part);
        for (k, a) in root.elements().enumerate() {
            let (Some(at), what) = (place(a, &wb.sheets[i]), thing(&o.pkg, &d, a)) else { continue };
            match what {
                Thing::Chart(part) => {
                    let Some(c) = o.pkg.xml(&part).and_then(Result::ok).and_then(|x| crate::charts::read(&x, wb, i)) else { continue };
                    let at = chart_place(at);
                    charts.push(Chart { r: at.r, c: at.c, dx: at.dx, dy: at.dy, w: at.w, h: at.h, from: Source(Some(k)), ..c });
                }
                Thing::Picture(part) => {
                    // Drawings such as EMF stay in the file but cannot be shown.
                    let Some(data) = o.pkg.parts.get(&part).filter(|d| matches!(d.get(..3), Some([0x89, b'P', b'N'] | [0xFF, 0xD8, _] | [b'G', b'I', b'F']))) else { continue };
                    let at = picture_place(at);
                    pictures.push(Picture { r: at.r, c: at.c, dx: at.dx, dy: at.dy, w: at.w, h: at.h, name: part.rsplit('/').next().unwrap_or("").into(), data: Arc::new(data.clone()), from: Source(Some(k)) });
                }
                Thing::Slicer(n) => {
                    let Some(x) = known.iter().find(|x| x.name == n) else { continue };
                    let s = &wb.sheets[i];
                    slicers.push(Slicer { x: left(s, at.c) + at.dx, y: top(s, at.r) + at.dy, w: at.w, h: at.h, from: Source(Some(k)), ..x.clone() });
                    o.slicers[id].insert(n);
                }
                Thing::Shape => {
                    let Some(x) = shapes::read(a, &inks) else { continue };
                    let at = if x.on_side() { quarter(&wb.sheets[i], at) } else { at };
                    drawn.push(Shape { r: at.r, c: at.c, dx: at.dx, dy: at.dy, w: at.w, h: at.h, from: Source(Some(k)), ..x });
                }
                Thing::Other => continue,
            }
            o.shown[id].insert(k);
        }
        if !o.shown[id].is_empty() { let s = wb.sheet_mut(i); (s.charts, s.pictures, s.slicers, s.shapes) = (charts, pictures, slicers, drawn); }
    }
}

/// Writes the drawing of a sheet: what is only kept moves with its cells, and the rest is as Gridwell has it.
pub(crate) fn write(p: &mut Package, part: &str, x: &mut Slices, wb: &Workbook, i: usize, trail: &Trail) {
    let s = &wb.sheets[i];
    let home = trail.now[i].and_then(|id| Some((id, &wb.origin.as_ref()?.shown[id])));
    let old = drawing_of(p, part, &x.tail);
    let mut d = old.as_ref().and_then(|d| p.xml(d)).and_then(Result::ok).unwrap_or_else(|| Xml::new("xdr:wsDr").with("xmlns:xdr", "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing").with("xmlns:a", "http://schemas.openxmlformats.org/drawingml/2006/main"));
    let name = old.clone().unwrap_or_else(|| p.free_name("xl/drawings/drawing", ".xml"));
    if let Some((id, shown)) = home {
        let inks = crate::chartlook::theme(Some(p));
        let (mut k, mut gone) = (0, Vec::new());
        d.children.retain_mut(|n| {
            let Node::Element(e) = n else { return true };
            k += 1;
            if e.attr("editAs") != Some("absolute") { each_mut(e, &mut |m| if matches!(local(m), "from" | "to") { trail.marker(m, id); }); }
            if !shown.contains(&(k - 1)) { return true; }
            let is = |f: &Source| f.0 == Some(k - 1);
            let now = place(e, s);
            let want = match thing(p, &name, e) {
                Thing::Chart(target) => s.charts.iter().find(|c| is(&c.from)).map(|c| {
                    let was = p.xml(&target).and_then(Result::ok).and_then(|x| crate::charts::read(&x, wb, i));
                    let at = of_chart(c);
                    // One that did not change stays exactly as it is in the file.
                    if was.as_ref().is_none_or(|w| Chart { r: at.r, c: at.c, dx: at.dx, dy: at.dy, w: at.w, h: at.h, ..w.clone() } != *c) {
                        let new = match (was, p.xml(&target).and_then(Result::ok)) { (Some(w), Some(x)) => crate::chartlook::change(x, &w, c, wb, i).to_bytes(), _ => crate::charts::write(wb, i, c) };
                        p.parts.insert(target.clone(), new);
                    }
                    (at, now.map(chart_place))
                }).ok_or(target),
                Thing::Picture(target) => s.pictures.iter().find(|c| is(&c.from)).map(|c| (of_picture(c), now.map(picture_place))).ok_or(target),
                Thing::Slicer(_) => {
                    let Some(x) = s.slicers.iter().find(|x| is(&x.from)) else { return false };
                    if now.is_none_or(|n| (left(s, n.c) + n.dx, top(s, n.r) + n.dy, n.w, n.h) != (x.x, x.y, x.w, x.h)) { put_place(e, s, fixed(s, x)); }
                    return true;
                }
                Thing::Shape => {
                    let (Some(x), Some(was)) = (s.shapes.iter().find(|x| is(&x.from)), shapes::read(e, &inks)) else { return false };
                    if now != Some(of_shape(s, x)) && now.map(|n| if x.on_side() { quarter(s, n) } else { n }) != Some(Place { r: x.r, c: x.c, dx: x.dx, dy: x.dy, w: x.w, h: x.h }) { put_place(e, s, of_shape(s, x)); }
                    shapes::change(e, Some(&was), x);
                    return true;
                }
                Thing::Other => return true,
            };
            match want {
                Ok((want, now)) => { if now != Some(want) { put_place(e, s, want); } true }
                Err(target) => { gone.push(target); false }
            }
        });
        for g in gone { if !d.elements().any(|a| matches!(thing(p, &name, a), Thing::Chart(t) | Thing::Picture(t) if t == g)) { drop_rel(p, &name, &g); } }
    }
    let new = |f: &Source| home.is_none() || f.0.is_none();
    let mut ids = 1;
    each_mut(&mut d, &mut |e| if local(e) == "cNvPr" { ids = ids.max(e.attr("id").and_then(|i| i.parse().ok()).unwrap_or(0)); });
    let mut frame = |at: Place, one: bool, title: &str, body: &dyn Fn(Xml) -> Xml| {
        ids += 1;
        let mut a = Xml::new(if one { "xdr:oneCellAnchor" } else { "xdr:twoCellAnchor" }).child(Xml::new("xdr:from")).child(Xml::new(if one { "xdr:ext" } else { "xdr:to" }));
        put_place(&mut a, s, at);
        a.push(body(Xml::new("xdr:cNvPr").with("id", &ids.to_string()).with("name", title)));
        a.push(Xml::new("xdr:clientData"));
        d.push(a);
    };
    for (k, c) in s.charts.iter().enumerate().filter(|c| new(&c.1.from)) {
        let target = p.free_name("xl/charts/chart", ".xml");
        p.parts.insert(target.clone(), crate::charts::write(wb, i, c));
        p.set_type(&target, "application/vnd.openxmlformats-officedocument.drawingml.chart+xml");
        let id = p.add_rel(&name, &format!("{REL}/chart"), &target, false);
        frame(of_chart(c), false, &format!("Chart {}", k + 1), &|n| Xml::new("xdr:graphicFrame").with("macro", "")
            .child(Xml::new("xdr:nvGraphicFramePr").child(n).child(Xml::new("xdr:cNvGraphicFramePr")))
            .child(Xml::new("xdr:xfrm").child(Xml::new("a:off").with("x", "0").with("y", "0")).child(Xml::new("a:ext").with("cx", "0").with("cy", "0")))
            .child(Xml::new("a:graphic").child(Xml::new("a:graphicData").with("uri", "http://schemas.openxmlformats.org/drawingml/2006/chart").child(Xml::new("c:chart").with("xmlns:c", "http://schemas.openxmlformats.org/drawingml/2006/chart").with("xmlns:r", REL).with("r:id", &id)))));
    }
    for (k, c) in s.pictures.iter().enumerate().filter(|c| new(&c.1.from)) {
        let ext = match c.data.first() { Some(0x89) => "png", Some(0xFF) => "jpeg", _ => "gif" };
        let mut target = format!("xl/media/{}", c.name);
        if p.parts.get(&target).is_some_and(|d| *d != *c.data) { target = p.free_name("xl/media/image", &format!(".{ext}")); }
        p.set_default_type(target.rsplit('.').next().unwrap_or(ext), &format!("image/{ext}"));
        p.parts.insert(target.clone(), c.data.to_vec());
        let id = p.add_rel(&name, &format!("{REL}/image"), &target, false);
        frame(of_picture(c), true, &format!("Picture {}", k + 1), &|n| Xml::new("xdr:pic")
            .child(Xml::new("xdr:nvPicPr").child(n).child(Xml::new("xdr:cNvPicPr").child(Xml::new("a:picLocks").with("noChangeAspect", "1"))))
            .child(Xml::new("xdr:blipFill").child(Xml::new("a:blip").with("xmlns:r", REL).with("r:embed", &id)).child(Xml::new("a:stretch").child(Xml::new("a:fillRect"))))
            .child(Xml::new("xdr:spPr").child(Xml::new("a:prstGeom").with("prst", "rect").child(Xml::new("a:avLst")))));
    }
    for (k, x) in s.shapes.iter().enumerate().filter(|x| new(&x.1.from)) {
        frame(of_shape(s, x), false, &format!("{} {}", if x.boxed { "TextBox" } else if x.is_line() { "Straight Connector" } else { "Shape" }, k + 1), &|n| shapes::write(x, n));
    }
    let mut count = 0;
    for x in s.slicers.iter().filter(|x| new(&x.from)) {
        count += 1;
        let (at, xfrm) = (fixed(s, x), |x: u32, y: u32, w: u32, h: u32| [Xml::new("a:off").with("x", &(x * EMU).to_string()).with("y", &(y * EMU).to_string()), Xml::new("a:ext").with("cx", &(w * EMU).to_string()).with("cy", &(h * EMU).to_string())]);
        let shape = |name: &str, l: [Xml; 2]| { let mut x = Xml::new(name); for e in l { x.push(e); } x };
        let solid = |c: &str| Xml::new("a:solidFill").child(Xml::new("a:prstClr").with("val", c));
        frame(at, false, &x.name, &|n| Xml::new("mc:AlternateContent").with("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006")
            .child((if x.pivots.is_empty() { Xml::new("mc:Choice").with("xmlns:sle15", "http://schemas.microsoft.com/office/drawing/2012/slicer").with("Requires", "sle15") } else { Xml::new("mc:Choice").with("xmlns:a14", "http://schemas.microsoft.com/office/drawing/2010/main").with("Requires", "a14") }).child(Xml::new("xdr:graphicFrame").with("macro", "")
                .child(Xml::new("xdr:nvGraphicFramePr").child(n).child(Xml::new("xdr:cNvGraphicFramePr"))).child(shape("xdr:xfrm", xfrm(0, 0, 0, 0)))
                .child(Xml::new("a:graphic").child(Xml::new("a:graphicData").with("uri", "http://schemas.microsoft.com/office/drawing/2010/slicer").child(Xml::new("sle:slicer").with("xmlns:sle", "http://schemas.microsoft.com/office/drawing/2010/slicer").with("name", &x.name))))))
            .child(Xml::new("mc:Fallback").child(Xml::new("xdr:sp").with("macro", "").with("textlink", "")
                .child(Xml::new("xdr:nvSpPr").child(Xml::new("xdr:cNvPr").with("id", "0").with("name", "")).child(Xml::new("xdr:cNvSpPr").child(Xml::new("a:spLocks").with("noTextEdit", "1"))))
                .child(Xml::new("xdr:spPr").child(shape("a:xfrm", xfrm(x.x.min(200_000), x.y.min(200_000), x.w, x.h))).child(Xml::new("a:prstGeom").with("prst", "rect").child(Xml::new("a:avLst"))).child(solid("white")).child(Xml::new("a:ln").with("w", "1").child(solid("green"))))
                .child(Xml::new("xdr:txBody").child(Xml::new("a:bodyPr").with("vertOverflow", "clip").with("horzOverflow", "clip")).child(Xml::new("a:lstStyle")).child(Xml::new("a:p").child(Xml::new("a:r").child(Xml::new("a:rPr").with("lang", "en-GB").with("sz", "1100")).child(Xml::new("a:t").text("This is a table slicer. This program cannot show it."))))))));
    }
    let all = d.elements().count();
    for a in d.elements_mut().skip(all - count) { a.set("editAs", "absolute"); }
    if d.elements().next().is_none() {
        if let Some(old) = old { x.put("drawing", vec![]); drop_rel(p, part, &old); }
        return;
    }
    p.set_xml(&name, &d);
    if old.is_none() {
        p.set_type(&name, "application/vnd.openxmlformats-officedocument.drawing+xml");
        let id = p.add_rel(part, &format!("{REL}/drawing"), &name, false);
        x.head.set("xmlns:r", REL);
        x.put("drawing", vec![Xml::new("drawing").with("r:id", &id)]);
    }
}
