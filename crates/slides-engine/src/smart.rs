//! Diagrams (SmartArt). What they say is in one part, how they are arranged and coloured in three others, and a fifth holds
//! the finished drawing, which is what is shown until the diagram is edited.
use crate::{layouts, model::*, read::{self, num, untoken, token}, write::{color, put}, NS_A, REL};
use ooxml::{Node, Package, Rel, Xml};
use std::collections::{HashMap, HashSet};

pub const NS_DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
const NS_DSP: &str = "http://schemas.microsoft.com/office/drawing/2008/diagram";
pub const DRAWING: &str = "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing";
const Q: &str = "urn:microsoft.com/office/officeart/2005/8/";
/// The parts of a diagram: the attribute that points at each, its relationship, its name and its content type.
pub const PARTS: [(&str, &str, &str, &str); 5] = [("r:dm", "diagramData", "data", "application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml"), ("r:lo", "diagramLayout", "layout", "application/vnd.openxmlformats-officedocument.drawingml.diagramLayout+xml"),
    ("r:qs", "diagramQuickStyle", "quickStyle", "application/vnd.openxmlformats-officedocument.drawingml.diagramStyle+xml"), ("r:cs", "diagramColors", "colors", "application/vnd.openxmlformats-officedocument.drawingml.diagramColors+xml"), ("r:draw", "", "drawing", "application/vnd.ms-office.drawingml.diagramDrawing+xml")];
fn e(n: &str) -> Xml { Xml::new(n) }
pub fn kind(rel: &str) -> String { if rel.is_empty() { DRAWING.into() } else { format!("{REL}{rel}") } }
pub fn ids(frame: &Xml) -> Option<&Xml> { frame.at("a:graphic/a:graphicData/dgm:relIds") }
pub fn part(frame: &Xml, attr: &str) -> Option<String> { ids(frame)?.attr(attr).and_then(untoken).map(|r| r.target) }
fn find<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { x.elements().find_map(|c| if c.name == name { Some(c) } else { find(c, name) }) }
pub fn drawing_id(data: &Xml) -> Option<String> { find(data, "dsp:dataModelExt")?.attr("relId").map(Into::into) }
/// The last part of PowerPoint's name for a definition; a number after # tells apart definitions that differ between files.
fn short(s: Option<&str>) -> String { let s = s.unwrap_or(""); s.split('#').next().unwrap_or(s).strip_prefix(Q).and_then(|s| s.split_once('/')).map_or(s.into(), |p| p.1.into()) }

/// Notes on the frame which part holds the drawing: PowerPoint keeps that in the data, as an id of the slide.
pub fn attach(frame: &mut Xml, pkg: &Package, rels: &[Rel], used: &mut HashSet<String>) {
    let Some(r) = part(frame, "r:dm").and_then(|d| drawing_id(&pkg.xml(&d)?.ok()?)).and_then(|id| rels.iter().find(|r| r.id == id && r.kind == DRAWING)) else { return };
    used.insert(r.id.clone());
    if let Some(i) = frame.get_mut("a:graphic").and_then(|g| g.get_mut("a:graphicData")).and_then(|g| g.get_mut("dgm:relIds")) { i.set("r:draw", &token(r)); }
}
pub fn drawing(pkg: &Package, part: &str) -> Option<Vec<El>> {
    let mut d = pkg.xml(part)?.ok()?;
    fn rename(x: &mut Xml) { if let Some(n) = x.name.strip_prefix("dsp:") { x.name = format!("p:{n}"); } for c in x.elements_mut() { rename(c); } }
    rename(&mut d);
    read::tokenise(&mut d, &pkg.rels(part), &mut HashSet::new());
    Some(d.get("p:spTree")?.elements().filter(|e| read::is_shape(&e.name)).map(|x| read::el(x, pkg)).collect())
}
fn words(pt: &Xml) -> String { pt.get("dgm:t").map(|t| read::text_body(t).paras.iter().map(|p| p.runs.iter().map(|r| r.t.as_str()).collect::<String>()).collect::<Vec<_>>().join("\u{b}")).unwrap_or_default() }
pub fn read(data: &Xml) -> Option<Smart> {
    let pts: Vec<&Xml> = data.get("dgm:ptLst")?.elements().collect();
    let doc = pts.iter().find(|p| p.attr("type") == Some("doc"))?;
    let set = doc.get("dgm:prSet");
    let get = |k: &str| set.and_then(|s| s.attr(k));
    let mut s = Smart { layout: short(get("loTypeId")), style: short(get("qsTypeId")), color: short(get("csTypeId")), ..Smart::default() };
    let pres = |p: &&&Xml| p.attr("type") == Some("pres");
    s.rev = pts.iter().filter(pres).any(|p| p.at("dgm:prSet/dgm:presLayoutVars/dgm:dir").and_then(|d| d.attr("val")) == Some("rev"));
    let own = |p: &Xml| p.get("dgm:spPr").is_some_and(|x| !x.children.is_empty()) || p.get("dgm:prSet").is_some_and(|x| x.attrs.iter().any(|a| a.0.starts_with("cust")));
    s.own = pts.iter().any(|p| own(p));
    let node: HashMap<&str, &&Xml> = pts.iter().filter(|p| matches!(p.attr("type"), None | Some("node" | "asst"))).filter_map(|p| Some((p.attr("modelId")?, p))).collect();
    let mut kids: HashMap<&str, Vec<(i64, &str)>> = HashMap::new();
    for c in data.get("dgm:cxnLst")?.elements().filter(|c| matches!(c.attr("type"), None | Some("parOf"))) { kids.entry(c.attr("srcId")?).or_default().push((num(c, "srcOrd").unwrap_or_default().0, c.attr("destId")?)); }
    fn walk(id: &str, lvl: i64, kids: &HashMap<&str, Vec<(i64, &str)>>, node: &HashMap<&str, &&Xml>, out: &mut Vec<SNode>) {
        let mut l = kids.get(id).cloned().unwrap_or_default();
        l.sort();
        for (_, k) in l { if lvl > 40 { return; } let Some(p) = node.get(k) else { continue }; out.push(SNode { id: k.into(), lvl: N(lvl), t: words(p), asst: p.attr("type") == Some("asst") }); walk(k, lvl + 1, kids, node, out); }
    }
    walk(doc.attr("modelId")?, 0, &kids, &node, &mut s.nodes);
    Some(s)
}

/// An id made from another, the same every time.
fn derive(id: &str, k: u32) -> String {
    match (id.len() == 38).then(|| u32::from_str_radix(id.get(1..9).unwrap_or(""), 16)) { Some(Ok(v)) => format!("{{{:08X}{}", v ^ (k * 0x0101_0101), &id[9..]), _ => format!("{{0000000{k}-0000-4000-8000-{:0>12}}}", id.chars().filter(char::is_ascii_hexdigit).collect::<String>().chars().rev().take(12).collect::<String>()) }
}
fn body(t: &str, was: Option<&Xml>) -> Xml {
    let props = was.and_then(|w| find(w, "a:rPr").or_else(|| find(w, "a:endParaRPr"))).cloned().map(|mut p| { p.name = "a:rPr".into(); p }).unwrap_or_else(|| e("a:rPr").with("lang", "en-US"));
    let mut p = e("a:p");
    for (i, l) in t.split('\u{b}').enumerate() { if i > 0 { p.push(e("a:br").child(props.clone())); } if !l.is_empty() { p.push(e("a:r").child(props.clone()).child(e("a:t").text(l))); } }
    let get = |n: &str| was.and_then(|w| w.get(n)).cloned().unwrap_or_else(|| e(n));
    e("dgm:t").child(get("a:bodyPr")).child(get("a:lstStyle")).child(p)
}
pub fn data(old: Option<&Xml>, s: &Smart) -> Xml {
    let was = old.and_then(read);
    let mut x = old.cloned().unwrap_or_else(|| e("dgm:dataModel").with("xmlns:dgm", NS_DGM).with("xmlns:a", NS_A).child(e("dgm:ptLst")).child(e("dgm:cxnLst")).child(e("dgm:bg")).child(e("dgm:whole")));
    let shape = |s: &Smart| (s.layout.clone(), s.color.clone(), s.style.clone(), s.rev, s.nodes.iter().map(|n| (n.id.clone(), n.lvl, n.asst)).collect::<Vec<_>>());
    let same = was.as_ref().map(shape) == Some(shape(s));
    let old_pts: Vec<Xml> = x.get("dgm:ptLst").map(|l| l.elements().cloned().collect()).unwrap_or_default();
    let old_cx: Vec<Xml> = x.get("dgm:cxnLst").map(|l| l.elements().cloned().collect()).unwrap_or_default();
    let by = |id: &str| old_pts.iter().find(|p| p.attr("modelId") == Some(id)).cloned();
    let fresh = |id: &str, t: &str| { let mut p = e("dgm:pt").with("modelId", id); if !t.is_empty() { p.set("type", t); } p.child(e("dgm:prSet")).child(e("dgm:spPr")).child(body("", None)) };
    let order = ["dgm:prSet", "dgm:spPr", "dgm:t", "dgm:extLst"];
    let say = |p: &mut Xml, t: &str| {
        if words(p) != t { let b = body(t, p.get("dgm:t")); put(p, &["dgm:t"], Some(b), &order); }
        if let Some(q) = p.get_mut("dgm:prSet") { if t.is_empty() { q.set("phldr", "1") } else { q.unset("phldr"); q.unset("phldrT"); } }
    };
    if same {
        // Only the words changed: the arrangement, with what was set by hand in it, stays.
        if let Some(l) = x.get_mut("dgm:ptLst") { for p in l.elements_mut() { if let Some(n) = s.nodes.iter().find(|n| p.attr("modelId") == Some(&n.id)) { say(p, &n.t); } } }
        return x;
    }
    let mut doc = old_pts.iter().find(|p| p.attr("type") == Some("doc")).cloned().unwrap_or_else(|| fresh("{5B0E2C11-7D3A-4C5E-9A40-6E1D2B7F9C01}", "doc"));
    let root = doc.attr("modelId").unwrap_or("0").to_string();
    if let Some(q) = doc.get_mut("dgm:prSet") {
        let cat = layouts::LAYOUTS.iter().find(|l| l.0 == s.layout).map_or("list", |l| l.1);
        let full = |k: &str, v: &str| if v.contains(':') { v.to_string() } else { format!("{Q}{k}/{v}") };
        // The suffix a file adds to a definition of its own has to stay while that definition does.
        let mut to = |k: &str, sort: &str, v: &str| if short(q.attr(k)) != v { q.set(k, &full(sort, v)); };
        to("loTypeId", "layout", &s.layout); to("qsTypeId", "quickstyle", &s.style); to("csTypeId", "colors", &s.color);
        q.set("loCatId", cat); q.set("qsCatId", "simple"); q.set("csCatId", if s.color.starts_with("colorful") { "colorful" } else if s.color.starts_with("accent0") { "mainScheme" } else { s.color.split('_').next().unwrap_or("accent1") });
        q.unset("phldr");
    }
    let (mut pts, mut cx) = (vec![doc], vec![]);
    let mut up: Vec<(String, i64)> = vec![(root.clone(), 0)];
    for n in &s.nodes {
        let lvl = (n.lvl.0.max(0) as usize).min(up.len() - 1);
        up.truncate(lvl + 1);
        let link = old_cx.iter().find(|c| c.attr("destId") == Some(&n.id) && matches!(c.attr("type"), None | Some("parOf")));
        let id = |k: &str, i: u32| link.and_then(|l| l.attr(k)).map_or_else(|| derive(&n.id, i), Into::into);
        let (cid, par, sib) = (id("modelId", 1), id("parTransId", 2), id("sibTransId", 3));
        let mut p = by(&n.id).unwrap_or_else(|| fresh(&n.id, ""));
        if n.asst { p.set("type", "asst") } else { p.unset("type") }
        say(&mut p, &n.t);
        pts.push(p);
        for (i, t) in [(&par, "parTrans"), (&sib, "sibTrans")] { let mut p = by(i).unwrap_or_else(|| fresh(i, t)); p.set("cxnId", &cid); pts.push(p); }
        cx.push(e("dgm:cxn").with("modelId", &cid).with("srcId", &up[lvl].0).with("destId", &n.id).with("srcOrd", &up[lvl].1.to_string()).with("destOrd", "0").with("parTransId", &par).with("sibTransId", &sib));
        up[lvl].1 += 1;
        up.push((n.id.clone(), 0));
    }
    if s.rev {
        // PowerPoint works out the rest of the arrangement itself; only the direction has to be told.
        let id = derive(&root, 4);
        let first = layouts::layout(&s.layout).and_then(|l| Some(l.split_once("<layoutNode name=\"")?.1.split_once('"')?.0.to_string())).unwrap_or_default();
        let vars = e("dgm:presLayoutVars").child(e("dgm:dir").with("val", "rev")).child(e("dgm:resizeHandles").with("val", "exact"));
        pts.push(e("dgm:pt").with("modelId", &id).with("type", "pres").child(e("dgm:prSet").with("presAssocID", &root).with("presName", &first).with("presStyleCnt", "0").child(vars)).child(e("dgm:spPr")));
        cx.push(e("dgm:cxn").with("modelId", &derive(&root, 5)).with("type", "presOf").with("srcId", &root).with("destId", &id).with("srcOrd", "0").with("destOrd", "0").with("presId", &format!("{Q}layout/{}", s.layout)));
    }
    let list = |n: &str, l: Vec<Xml>| { let mut x = e(n); for c in l { x.push(c); } x };
    let order = ["dgm:ptLst", "dgm:cxnLst", "dgm:bg", "dgm:whole", "dgm:extLst"];
    put(&mut x, &["dgm:ptLst"], Some(list("dgm:ptLst", pts)), &order);
    put(&mut x, &["dgm:cxnLst"], Some(list("dgm:cxnLst", cx)), &order);
    x
}
/// Tells the data where the drawing is.
pub fn point(data: &mut Xml, id: &str) {
    let ext = e("a:ext").with("uri", NS_DSP).child(e("dsp:dataModelExt").with("xmlns:dsp", NS_DSP).with("relId", id).with("minVer", NS_DGM));
    let mut l = data.get("dgm:extLst").cloned().unwrap_or_else(|| e("dgm:extLst"));
    l.children.retain(|c| !matches!(c, Node::Element(x) if x.attr("uri") == Some(NS_DSP)));
    l.push(ext);
    put(data, &["dgm:extLst"], Some(l), &["dgm:ptLst", "dgm:cxnLst", "dgm:bg", "dgm:whole", "dgm:extLst"]);
}
/// The drawing, from shapes already written as slides hold them.
pub fn picture(shapes: Vec<Xml>, els: &[El], s: &Smart) -> Xml {
    let effect = layouts::refs(&s.style).2;
    let mut tree = e("dsp:spTree").child(e("dsp:nvGrpSpPr").child(e("dsp:cNvPr").with("id", "0").with("name", "")).child(e("dsp:cNvGrpSpPr"))).child(e("dsp:grpSpPr"));
    for (i, (mut x, el)) in shapes.into_iter().zip(els).enumerate() {
        x.name = "p:sp".into();
        x.children.retain(|c| !matches!(c, Node::Element(c) if !matches!(c.name.as_str(), "p:nvSpPr" | "p:nvCxnSpPr" | "p:spPr" | "p:txBody")));
        if let Some(n) = x.elements_mut().find(|c| c.name.starts_with("p:nv")) { n.name = "p:nvSpPr".into(); n.children = vec![Node::Element(e("p:cNvPr").with("id", "0").with("name", "")), Node::Element(e("p:cNvSpPr"))]; }
        if let Some(t) = &el.style {
            let c = |n: &str, idx: String, c: &Option<Color>| { let y = e(n).with("idx", &idx); match c { Some(c) => y.child(color(c)), None => y } };
            put(&mut x, &["p:style"], Some(e("p:style").child(c("a:lnRef", t.line.to_string(), &t.linec)).child(c("a:fillRef", t.fill.to_string(), &t.fillc))
                .child(c("a:effectRef", if t.fill.0 > 0 { effect } else { 0 }.to_string(), &t.fillc)).child(c("a:fontRef", t.font.clone().unwrap_or("minor".into()), &t.fontc))), &["p:nvSpPr", "p:spPr", "p:style", "p:txBody"]);
        }
        if let Some(t) = el.xf.as_ref().filter(|_| x.get("p:txBody").is_some()) { if el.geom.as_ref().is_none_or(|g| g.name == "rect") { x.push(e("p:txXfrm").child(e("a:off").with("x", &t.x.to_string()).with("y", &t.y.to_string())).child(e("a:ext").with("cx", &t.w.to_string()).with("cy", &t.h.to_string()))); } }
        fn rename(x: &mut Xml) { if let Some(n) = x.name.strip_prefix("p:") { x.name = format!("dsp:{n}"); } for c in x.elements_mut() { rename(c); } }
        rename(&mut x);
        x.set("modelId", &format!("{{{:08X}-3C1F-4E6B-8D52-0B7A6F2E9D13}}", i + 1));
        tree.push(x);
    }
    e("dsp:drawing").with("xmlns:dgm", NS_DGM).with("xmlns:dsp", NS_DSP).with("xmlns:a", NS_A).with("xmlns:r", crate::NS_R).child(tree)
}
