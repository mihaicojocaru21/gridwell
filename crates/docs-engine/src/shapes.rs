//! Text boxes and shapes: what Pagewell shows and changes of them. Everything else stays in their XML.
use crate::props::{hex, place, same, Theme};
use crate::read::place_of;
use ooxml::Xml;
use serde_json::{json, Value};

pub const URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";
const ORDER: [&str; 15] = ["a:xfrm", "a:custGeom", "a:prstGeom", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:ln", "a:effectLst", "a:effectDag", "a:scene3d", "a:sp3d", "a:extLst"];
const FILLS: [&str; 6] = ["a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill"];
/// What a shape is compared by.
pub const KEYS: [&str; 18] = ["z", "geo", "adj", "w", "h", "wrap", "x", "y", "hf", "vf", "ha", "rot", "fh", "fv", "fill", "bc", "bw", "va"];

fn number(s: Option<&str>) -> Option<f64> { s?.trim().parse().ok() }
fn points(s: Option<&str>) -> f64 { number(s).unwrap_or(0.0) / 12700.0 }
fn emu(v: &Value) -> i64 { (v.as_f64().unwrap_or(0.0).clamp(-20000.0, 20000.0) * 12700.0).round() as i64 }

/// The w:drawing of a shape, which newer files keep beside a copy for old programs.
pub fn drawing(x: &Xml) -> Option<&Xml> {
    match x.name.as_str() { "w:drawing" => Some(x), "mc:AlternateContent" => x.get("mc:Choice")?.get("w:drawing"), _ => None }
}
pub fn frame(x: &Xml) -> Option<&Xml> { drawing(x)?.elements().find(|e| matches!(e.name.as_str(), "wp:inline" | "wp:anchor")) }
fn wsp(x: &Xml) -> Option<&Xml> { frame(x)?.at("a:graphic/a:graphicData/wps:wsp") }
/// The text inside a shape.
pub fn text(x: &Xml) -> Option<&Xml> { wsp(x)?.at("wps:txbx/w:txbxContent") }

pub fn color(c: &Xml, t: &Theme) -> Option<String> {
    let base = match c.name.as_str() {
        "a:srgbClr" => hex(c.attr("val")?)?,
        "a:sysClr" => hex(c.attr("lastClr")?)?,
        "a:schemeClr" => {
            let n = match c.attr("val")? { "bg1" | "lt1" => 0, "tx1" | "dk1" => 1, "bg2" | "lt2" => 2, "tx2" | "dk2" => 3, v => 3 + v.strip_prefix("accent")?.parse::<usize>().ok()? };
            t.colors.get(n)?.clone()
        }
        _ => return None,
    };
    let mut p: Vec<f64> = (0..3).filter_map(|i| u8::from_str_radix(base.get(1 + i * 2..3 + i * 2)?, 16).ok()).map(f64::from).collect();
    if p.len() != 3 { return None; }
    for m in c.elements() {
        let v = number(m.attr("val")).unwrap_or(0.0) / 100_000.0;
        for x in &mut p {
            *x = match m.name.as_str() { "a:lumMod" | "a:shade" => *x * v, "a:lumOff" => *x + 255.0 * v, "a:tint" => *x * v + 255.0 * (1.0 - v), _ => *x }.clamp(0.0, 255.0);
        }
    }
    Some(format!("#{:02x}{:02x}{:02x}", p[0].round() as u8, p[1].round() as u8, p[2].round() as u8))
}
fn first_color(x: &Xml, t: &Theme) -> Option<String> { x.elements().find_map(|e| color(e, t).or_else(|| first_color(e, t))) }

/// Reads a single shape. None when it is something else, or has parts that Pagewell cannot show as they are.
pub fn read(x: &Xml, t: &Theme) -> Option<Value> {
    let (at, s) = (frame(x)?, wsp(x)?);
    let look = s.get("wps:spPr")?;
    let geo = look.get("a:prstGeom")?;
    let body = s.get("wps:bodyPr");
    if s.get("wps:linkedTxbx").is_some() || body.and_then(|b| b.attr("vert")).is_some_and(|v| v != "horz") { return None; }
    let size = at.get("wp:extent")?;
    let mut v = json!({ "k": "shp", "geo": geo.attr("prst")?, "w": points(size.attr("cx")), "h": points(size.attr("cy")), "wrap": "inline" });
    if at.name == "wp:anchor" { place_of(at, &mut v); }
    if let Some(d) = at.get("wp:docPr").and_then(|d| d.attr("descr")).filter(|d| !d.is_empty()) { v["alt"] = d.into(); }
    let mut adj = serde_json::Map::new();
    for g in geo.get("a:avLst").map(|a| a.all("a:gd").collect::<Vec<_>>()).unwrap_or_default() {
        if let (Some(n), Some(f)) = (g.attr("name"), number(g.attr("fmla").and_then(|f| f.strip_prefix("val ")))) { adj.insert(n.into(), f.into()); }
    }
    if !adj.is_empty() { v["adj"] = adj.into(); }
    if let Some(f) = look.get("a:xfrm") {
        if let Some(r) = number(f.attr("rot")).filter(|r| *r != 0.0) { v["rot"] = (r / 60000.0).into(); }
        for (k, n) in [("fh", "flipH"), ("fv", "flipV")] { if matches!(f.attr(n), Some("1" | "true")) { v[k] = true.into(); } }
    }
    // Without its own colours a shape has those of its style.
    let style = |n: &str| s.get("wps:style").and_then(|s| s.get(n)).filter(|r| r.attr("idx") != Some("0")).and_then(|r| first_color(r, t));
    let fill = match FILLS.iter().find_map(|n| look.get(n)) { Some(f) if f.name == "a:noFill" => None, Some(f) => first_color(f, t), None => style("a:fillRef") };
    if let Some(c) = fill { v["fill"] = c.into(); }
    let ln = look.get("a:ln");
    if ln.is_none_or(|l| l.get("a:noFill").is_none()) {
        if let Some(c) = ln.and_then(|l| l.get("a:solidFill")).and_then(|f| first_color(f, t)).or_else(|| style("a:lnRef")) {
            v["bc"] = c.into();
            v["bw"] = ln.and_then(|l| l.attr("w")).map_or(json!(0.75), |w| points(Some(w)).into());
        }
        if let Some(l) = ln { for (k, n) in [("head", "a:headEnd"), ("tail", "a:tailEnd")] { if l.get(n).and_then(|e| e.attr("type")).is_some_and(|t| t != "none") { v[k] = true.into(); } } }
    }
    if let Some(c) = s.get("wps:style").and_then(|s| s.get("a:fontRef")).and_then(|r| first_color(r, t)) { v["ink"] = c.into(); }
    if let Some(a) = body.and_then(|b| b.attr("anchor")).filter(|a| *a != "t") { v["va"] = a.into(); }
    let pad = |k: &str, d: f64| body.and_then(|b| b.attr(k)).map_or(d, |v| points(Some(v)));
    v["pad"] = json!([pad("tIns", 3.6), pad("rIns", 7.2), pad("bIns", 3.6), pad("lIns", 7.2)]);
    Some(v)
}

/// Puts a shape's looks into its XML, only where they differ from what the XML says already.
pub fn dress(s: &mut Xml, i: &Value, was: &Value) {
    let differs = |k: &str| !same(&i[k], &was[k]);
    let Some(look) = s.get_mut("wps:spPr") else { return };
    if let Some(f) = look.get_mut("a:xfrm") {
        match i["rot"].as_f64().filter(|r| *r != 0.0) { Some(r) => f.set("rot", &((r * 60000.0).round() as i64).to_string()), None => f.unset("rot") }
        for (k, n) in [("fh", "flipH"), ("fv", "flipV")] { if i[k] == true { f.set(n, "1") } else { f.unset(n) } }
        if let Some(e) = f.get_mut("a:ext") { e.set("cx", &emu(&i["w"]).max(0).to_string()); e.set("cy", &emu(&i["h"]).max(0).to_string()); }
    }
    if differs("geo") || differs("adj") {
        let mut a = Xml::new("a:avLst");
        for (k, v) in i["adj"].as_object().into_iter().flatten() { a.push(Xml::new("a:gd").with("name", k).with("fmla", &format!("val {}", v.as_f64().unwrap_or(0.0).round() as i64))); }
        look.remove("a:prstGeom");
        place(look, Xml::new("a:prstGeom").with("prst", i["geo"].as_str().unwrap_or("rect")).child(a), &ORDER);
    }
    let solid = |c: &str| Xml::new("a:solidFill").child(Xml::new("a:srgbClr").with("val", &c.trim_start_matches('#').to_uppercase()));
    if differs("fill") {
        for n in FILLS { look.remove(n); }
        place(look, i["fill"].as_str().map_or_else(|| Xml::new("a:noFill"), solid), &ORDER);
    }
    if ["bc", "bw", "head", "tail"].iter().any(|k| differs(k)) {
        let mut l = Xml::new("a:ln");
        if let Some(c) = i["bc"].as_str() {
            l = l.with("w", &emu(&i["bw"]).max(3175).to_string()).child(solid(c));
            for (k, n) in [("head", "a:headEnd"), ("tail", "a:tailEnd")] { if i[k] == true { l.push(Xml::new(n).with("type", "triangle")); } }
        } else { l.push(Xml::new("a:noFill")); }
        look.remove("a:ln");
        place(look, l, &ORDER);
    }
    if differs("va") { if let Some(b) = s.get_mut("wps:bodyPr") { b.set("anchor", i["va"].as_str().unwrap_or("t")); } }
}

/// A new shape, before its looks are put in.
pub fn new(line: bool, boxed: bool) -> Option<Xml> {
    let kind = if line { "<wps:cNvCnPr/>" } else if boxed { r#"<wps:cNvSpPr txBox="1"/>"# } else { "<wps:cNvSpPr/>" };
    Xml::parse(format!(r#"<wps:wsp xmlns:wps="{URI}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{kind}<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/></a:xfrm></wps:spPr><wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t" anchorCtr="0"><a:noAutofit/></wps:bodyPr></wps:wsp>"#).as_bytes()).ok()
}
/// Puts the text into a shape.
pub fn set_text(s: &mut Xml, blocks: Vec<Xml>) {
    let mut c = Xml::new("w:txbxContent");
    for b in blocks { c.push(b); }
    s.remove("wps:txbx");
    place(s, Xml::new("wps:txbx").child(c), &["wps:cNvPr", "wps:cNvSpPr", "wps:cNvCnPr", "wps:spPr", "wps:style", "wps:extLst", "wps:txbx", "wps:bodyPr"]);
}
