//! Text boxes, shapes and lines over the cells. One that came with the file is changed in its own XML,
//! so what Gridwell does not show of it (shadows, gradients, mixed text) stays.
use crate::carry::{child, child_mut, deep, each_mut, follow, local};
use crate::chartlook::{drop, fill_of, have, insert, solid, FILLS, LINE, SHAPE};
use crate::drawing::Source;
use ooxml::{Node, Xml};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub r: u32, pub c: u32, pub dx: u32, pub dy: u32, pub w: u32, pub h: u32,
    /// The name of the outline in the file, such as "rect", with the numbers that bend it.
    pub kind: String,
    #[serde(default)] pub adj: BTreeMap<String, i64>,
    #[serde(default)] pub text: String,
    /// Colours as RRGGBB; none is no fill and no outline.
    #[serde(default)] pub fill: Option<String>, #[serde(default)] pub line: Option<String>,
    /// In points, as the size of the text is.
    pub weight: f64, pub size: f64,
    pub color: String,
    #[serde(default)] pub bold: bool, #[serde(default)] pub italic: bool,
    /// "l", "ctr" or "r", and "t", "ctr" or "b".
    pub align: String, pub valign: String,
    /// In degrees, clockwise.
    #[serde(default)] pub rot: i32, #[serde(default)] pub flip_h: bool, #[serde(default)] pub flip_v: bool,
    /// A line with an arrow at its end.
    #[serde(default)] pub arrow: bool,
    /// A text box, which Excel names differently from a shape.
    #[serde(default)] pub boxed: bool,
    #[serde(skip)] pub from: Source,
}
impl Shape {
    pub fn is_line(&self) -> bool { self.kind == "line" || self.kind.contains("Connector") }
    /// The file gives the place of a shape on its side as if it were turned back by a quarter.
    pub(crate) fn on_side(&self) -> bool { matches!(self.rot.rem_euclid(180), 45..135) }
}

const CHAR: &[&str] = &["ln", "noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill", "effectLst", "effectDag", "highlight", "uLnTx", "uLn", "uFillTx", "uFill", "latin", "ea", "cs", "sym", "hlinkClick", "hlinkMouseOver", "rtl", "extLst"];
const BODY: &[&str] = &["nvSpPr", "nvCxnSpPr", "spPr", "style", "txBody"];
const PARA: &[&str] = &["pPr", "br", "r", "fld", "endParaRPr"];

fn yes(x: Option<&str>) -> bool { matches!(x, Some("1" | "true")) }
/// The colour that the style of a shape gives to its fill, outline or text.
fn styled(x: &Xml, part: &str, theme: &BTreeMap<String, String>) -> Option<String> {
    let s = follow(x, &format!("style/{part}"))?;
    if part != "fontRef" && s.attr("idx") == Some("0") { return None; }
    fill_of(Some(&Xml { children: vec![Node::Element(Xml { name: "a:solidFill".into(), ..s.clone() })], ..Default::default() }), theme)
}
/// The shape of an anchor, without its place. None for what is only kept, such as drawings by hand.
pub(crate) fn read(a: &Xml, theme: &BTreeMap<String, String>) -> Option<Shape> {
    let x = child(a, "sp").or_else(|| child(a, "cxnSp"))?;
    let (p, name) = (child(x, "spPr")?, deep(x, "cNvPr")?);
    let geom = child(p, "prstGeom")?;
    if yes(name.attr("hidden")) || child(p, "blipFill").is_some() { return None; }
    let paint = |on: &Xml, part: &str| if child(on, "noFill").is_some() { None } else { fill_of(Some(on), theme).or_else(|| styled(x, part, theme)) };
    let ln = child(p, "ln");
    let line = ln.map_or_else(|| styled(x, "lnRef", theme), |l| paint(l, "lnRef"));
    let body = child(x, "txBody");
    let paras = || body.into_iter().flat_map(|b| b.elements()).filter(|p| local(p) == "p");
    let runs = body.and_then(|b| deep(b, "rPr").or_else(|| deep(b, "endParaRPr")));
    let text = paras().map(|p| p.elements().map(|r| match local(r) { "r" | "fld" => child(r, "t").map(Xml::content).unwrap_or_default(), "br" => "\n".into(), _ => String::new() }).collect::<String>()).collect::<Vec<_>>().join("\n");
    let (xf, boxed) = (child(p, "xfrm"), deep(x, "cNvSpPr").is_some_and(|c| yes(c.attr("txBox"))));
    let has = |k: &str| runs.is_some_and(|r| yes(r.attr(k)));
    Some(Shape {
        r: 0, c: 0, dx: 0, dy: 0, w: 0, h: 0, kind: geom.attr("prst")?.into(),
        adj: child(geom, "avLst").map(|l| l.elements().filter_map(|g| Some((g.attr("name")?.to_string(), g.attr("fmla")?.strip_prefix("val ")?.trim().parse().ok()?))).collect()).unwrap_or_default(),
        text, fill: paint(p, "fillRef"), line,
        weight: ln.and_then(|l| l.attr("w")?.parse::<f64>().ok()).map_or(if follow(x, "style/lnRef").is_some() { 1.0 } else { 0.75 }, |w| w / 12700.0),
        size: runs.and_then(|r| r.attr("sz")?.parse::<f64>().ok()).map_or(11.0, |s| s / 100.0),
        color: fill_of(runs, theme).or_else(|| styled(x, "fontRef", theme)).unwrap_or_else(|| "000000".into()),
        bold: has("b"), italic: has("i"),
        align: paras().find_map(|p| child(p, "pPr")?.attr("algn")).map_or("l", |a| if matches!(a, "ctr" | "r") { a } else { "l" }).into(),
        valign: body.and_then(|b| child(b, "bodyPr")?.attr("anchor")).map_or("t", |a| if matches!(a, "ctr" | "b") { a } else { "t" }).into(),
        rot: xf.and_then(|f| f.attr("rot")?.parse::<i64>().ok()).map_or(0, |r| (r as f64 / 60_000.0).round() as i32),
        flip_h: xf.is_some_and(|f| yes(f.attr("flipH"))), flip_v: xf.is_some_and(|f| yes(f.attr("flipV"))),
        arrow: ln.and_then(|l| child(l, "tailEnd")).is_some_and(|t| t.attr("type").is_some_and(|t| t != "none")),
        boxed, from: Source::default(),
    })
}

/// Makes the XML say what the shape is now, touching only what differs from `was`.
pub(crate) fn change(a: &mut Xml, was: Option<&Shape>, now: &Shape) {
    let Some(x) = a.elements_mut().find(|e| matches!(local(e), "sp" | "cxnSp")) else { return };
    let new = |f: &dyn Fn(&Shape) -> String| was.is_none_or(|w| f(w) != f(now));
    let p = have(x, BODY, "xdr:spPr");
    if new(&|s| format!("{} {} {}", s.rot, s.flip_h, s.flip_v)) {
        let f = have(p, SHAPE, "a:xfrm");
        for (k, v) in [("rot", (now.rot as i64 * 60_000).to_string()), ("flipH", (now.flip_h as u8).to_string()), ("flipV", (now.flip_v as u8).to_string())] { if v == "0" { f.unset(k); } else { f.set(k, &v); } }
        if child(f, "off").is_none() { f.push(Xml::new("a:off").with("x", "0").with("y", "0")); f.push(Xml::new("a:ext").with("cx", &(now.w * 9525).to_string()).with("cy", &(now.h * 9525).to_string())); }
    }
    if new(&|s| format!("{} {:?}", s.kind, s.adj)) {
        let g = have(p, SHAPE, "a:prstGeom");
        g.set("prst", &now.kind);
        let mut l = Xml::new("a:avLst");
        for (k, v) in &now.adj { l.push(Xml::new("a:gd").with("name", k).with("fmla", &format!("val {v}"))); }
        g.children = vec![Node::Element(l)];
    }
    let fill = |x: &mut Xml, order: &[&str], c: &Option<String>| { drop(x, &FILLS); insert(x, order, c.as_ref().map_or_else(|| Xml::new("a:noFill"), |c| solid(c))); };
    if new(&|s| format!("{:?}", s.fill)) && !now.is_line() { fill(p, SHAPE, &now.fill); }
    if new(&|s| format!("{:?}", s.line)) { fill(have(p, SHAPE, "a:ln"), LINE, &now.line); }
    if new(&|s| s.weight.to_string()) { have(p, SHAPE, "a:ln").set("w", &((now.weight * 12700.0) as i64).to_string()); }
    if was.is_none() && now.arrow { insert(have(p, SHAPE, "a:ln"), LINE, Xml::new("a:tailEnd").with("type", "triangle")); }
    if now.is_line() || (now.text.is_empty() && was.is_some_and(|w| w.text.is_empty())) { return; }
    if new(&|s| s.text.clone()) { x.unset("textlink"); if local(x) == "sp" { x.set("textlink", ""); } }
    let b = have(x, BODY, "xdr:txBody");
    if child(b, "bodyPr").is_none() { b.children.insert(0, Node::Element(Xml::new("a:lstStyle"))); b.children.insert(0, Node::Element(Xml::new("a:bodyPr").with("vertOverflow", "clip").with("horzOverflow", "clip").with("wrap", "square").with("rtlCol", "0"))); }
    if new(&|s| s.valign.clone()) { child_mut(b, "bodyPr").unwrap().set("anchor", &now.valign); }
    if new(&|s| s.text.clone()) || child(b, "p").is_none() {
        // The new text looks like the start of the old one.
        let (look, para) = (deep(b, "rPr").or_else(|| deep(b, "endParaRPr")).cloned().unwrap_or_else(|| Xml::new("a:rPr").with("lang", "en-GB")), deep(b, "pPr").cloned());
        b.children.retain(|c| !matches!(c, Node::Element(e) if local(e) == "p"));
        for l in now.text.split('\n') {
            let mut p = Xml::new("a:p");
            if let Some(x) = &para { p.push(x.clone()); }
            if l.is_empty() { p.push(Xml { name: "a:endParaRPr".into(), ..look.clone() }); } else { p.push(Xml::new("a:r").child(Xml { name: "a:rPr".into(), ..look.clone() }).child(Xml::new("a:t").text(l))); }
            b.push(p);
        }
    }
    let (size, bold, italic, color) = (new(&|s| s.size.to_string()), new(&|s| s.bold.to_string()), new(&|s| s.italic.to_string()), new(&|s| s.color.clone()));
    if size || bold || italic || color {
        each_mut(b, &mut |r| if local(r) == "r" && child(r, "rPr").is_none() { r.children.insert(0, Node::Element(Xml::new("a:rPr").with("lang", "en-GB"))); });
        each_mut(b, &mut |r| if matches!(local(r), "rPr" | "endParaRPr") {
            if size { r.set("sz", &((now.size * 100.0) as i64).to_string()); }
            if bold { r.set("b", if now.bold { "1" } else { "0" }); }
            if italic { r.set("i", if now.italic { "1" } else { "0" }); }
            if color { drop(r, &FILLS); insert(r, CHAR, solid(&now.color)); }
        });
    }
    if new(&|s| s.align.clone()) { for p in b.elements_mut().filter(|p| local(p) == "p") { have(p, PARA, "a:pPr").set("algn", &now.align); } }
}

/// A shape that was made here.
pub(crate) fn write(s: &Shape, name: Xml) -> Xml {
    let mut a = Xml::new("a").child(if s.is_line() {
        Xml::new("xdr:cxnSp").with("macro", "").child(Xml::new("xdr:nvCxnSpPr").child(name).child(Xml::new("xdr:cNvCxnSpPr")))
    } else {
        let inner = Xml::new("xdr:cNvSpPr");
        Xml::new("xdr:sp").with("macro", "").with("textlink", "").child(Xml::new("xdr:nvSpPr").child(name).child(if s.boxed { inner.with("txBox", "1") } else { inner }))
    });
    change(&mut a, None, s);
    match a.children.remove(0) { Node::Element(e) => e, _ => unreachable!() }
}
