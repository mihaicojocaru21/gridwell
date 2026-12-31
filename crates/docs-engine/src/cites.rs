//! The sources of citations, which Word keeps as a custom XML part beside the document.
//!
//! JSON: {style: "APA", list: [{tag, type, f: {Title, Year, …}, authors, editors: [[last, first, middle]], corp, raw}]}. What a source has beyond that stays in `raw`.
use crate::{main_part, props::same, REL};
use ooxml::{Package, Xml};
use serde_json::{json, Map, Value};

const URI: &str = "http://schemas.openxmlformats.org/officeDocument/2006/bibliography";

fn local(x: &Xml) -> &str { x.name.rsplit(':').next().unwrap_or("") }
fn get<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { x.elements().find(|e| local(e) == name) }
fn part(p: &Package) -> Option<(String, Xml)> {
    let main = main_part(p).ok()?;
    p.rels(&main).into_iter().filter(|r| r.kind.ends_with("/customXml")).find_map(|r| {
        // Other custom parts can be large, so only those that name the bibliography are parsed.
        let b = p.parts.get(&r.target)?;
        if !b.windows(URI.len()).any(|w| w == URI.as_bytes()) { return None; }
        let x = Xml::parse(b).ok()?;
        (local(&x) == "Sources").then_some((r.target, x))
    })
}
fn people(x: Option<&Xml>) -> Vec<Value> {
    let text = |p: &Xml, n: &str| get(p, n).map(Xml::content).unwrap_or_default();
    x.and_then(|a| get(a, "NameList")).map(|l| l.elements().filter(|p| local(p) == "Person").map(|p| json!([text(p, "Last"), text(p, "First"), text(p, "Middle")])).collect()).unwrap_or_default()
}
fn source(s: &Xml) -> Value {
    let mut f = Map::new();
    let (mut tag, mut kind) = (String::new(), String::new());
    for e in s.elements().filter(|e| e.elements().next().is_none()) {
        match local(e) { "Tag" => tag = e.content(), "SourceType" => kind = e.content(), "RefOrder" => {} n => { f.insert(n.into(), e.content().into()); } }
    }
    let by = get(s, "Author");
    let who = by.and_then(|a| get(a, "Author"));
    let mut v = json!({ "tag": tag, "type": kind, "f": f, "authors": people(who), "editors": people(by.and_then(|a| get(a, "Editor"))) });
    if let Some(c) = who.and_then(|a| get(a, "Corporate")) { v["corp"] = c.content().into(); }
    v
}
pub fn read(p: &Package) -> Value {
    let Some((_, x)) = part(p) else { return json!({ "style": "APA", "list": [] }) };
    let list: Vec<Value> = x.elements().filter(|s| local(s) == "Source").map(|s| { let mut v = source(s); v["raw"] = String::from_utf8_lossy(&s.to_bytes()).into(); v }).collect();
    json!({ "style": x.attr("StyleName").filter(|s| !s.is_empty()).unwrap_or("APA"), "list": list })
}

pub fn write(p: &mut Package, was: &Value, now: &Value) -> Result<(), String> {
    if !now.is_object() || same(was, now) { return Ok(()); }
    let (name, mut x) = part(p).unwrap_or_else(|| {
        let n = (1..).find(|n| !p.parts.contains_key(&format!("customXml/item{n}.xml")) && !p.parts.contains_key(&format!("customXml/itemProps{n}.xml"))).unwrap_or(1);
        (format!("customXml/item{n}.xml"), Xml::new("b:Sources").with("xmlns:b", URI).with("xmlns", URI))
    });
    if !p.parts.contains_key(&name) {
        let main = main_part(p)?;
        let props = name.replace("item", "itemProps");
        p.add_rel(&main, &format!("{REL}customXml"), &name, false);
        p.add_rel(&name, &format!("{REL}customXmlProps"), &props, false);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let id = format!("{{{:08X}-{:04X}-4{:03X}-A{:03X}-{:012X}}}", (t >> 24) as u32, (t >> 8) as u16, t as u16 & 0xfff, std::process::id() & 0xfff, (t as u64).rotate_left(17) & 0xffff_ffff_ffff);
        let ds = "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
        p.set_xml(&props, &Xml::new("ds:datastoreItem").with("ds:itemID", &id).with("xmlns:ds", ds).child(Xml::new("ds:schemaRefs").child(Xml::new("ds:schemaRef").with("ds:uri", URI))));
        p.set_type(&props, "application/vnd.openxmlformats-officedocument.customXmlProperties+xml");
        p.set_default_type("xml", "application/xml");
    }
    if x.attr("StyleName") != now["style"].as_str() {
        let style = now["style"].as_str().unwrap_or("APA");
        let (file, version) = match style { "MLA" => ("\\MLASeventhEditionOfficeOnline.xsl", "7"), "Chicago" => ("\\CHICAGO.XSL", "16"), _ => ("\\APASixthEditionOfficeOnline.xsl", "6") };
        x.set("SelectedStyle", file); x.set("StyleName", style); x.set("Version", version);
    }
    let pre = x.name.strip_suffix("Sources").unwrap_or("b:").to_string();
    let e = |n: &str| Xml::new(&format!("{pre}{n}"));
    x.children.clear();
    for (n, s) in now["list"].as_array().into_iter().flatten().enumerate() {
        let old = s["raw"].as_str().and_then(|r| Xml::parse(r.as_bytes()).ok());
        let before = old.as_ref().map(source).unwrap_or_default();
        let mut o = old.unwrap_or_else(|| e("Source"));
        let mut put = |n: &str, v: &str| {
            if let Some(c) = o.elements_mut().find(|c| local(c) == n) { c.children = vec![ooxml::Node::Text(v.into())]; return; }
            o.push(e(n).text(v));
        };
        if s["tag"] != before["tag"] { put("Tag", s["tag"].as_str().unwrap_or("")); }
        if s["type"] != before["type"] { put("SourceType", s["type"].as_str().unwrap_or("Misc")); }
        let empty = Map::new();
        let (f, had) = (s["f"].as_object().unwrap_or(&empty), before["f"].as_object().unwrap_or(&empty));
        for (k, v) in f { if had.get(k) != Some(v) { put(k, v.as_str().unwrap_or("")); } }
        o.children.retain(|c| !matches!(c, ooxml::Node::Element(c) if had.contains_key(local(c)) && !f.contains_key(local(c))));
        if ["authors", "editors", "corp"].iter().any(|k| s[k] != before[k]) {
            let list = |v: &Value| { let mut l = e("NameList"); for q in v.as_array().into_iter().flatten() { let mut one = e("Person"); for (i, n) in ["Last", "First", "Middle"].iter().enumerate() { if let Some(t) = q[i].as_str().filter(|t| !t.is_empty()) { one.push(e(n).text(t)); } } l.push(one); } l };
            let some = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty());
            let mut by = o.elements().find(|c| local(c) == "Author").cloned().unwrap_or_else(|| e("Author"));
            by.children.retain(|c| !matches!(c, ooxml::Node::Element(c) if matches!(local(c), "Author" | "Editor")));
            if let Some(c) = s["corp"].as_str() { by.push(e("Author").child(e("Corporate").text(c))); } else if some(&s["authors"]) { by.push(e("Author").child(list(&s["authors"]))); }
            if some(&s["editors"]) { by.push(e("Editor").child(list(&s["editors"]))); }
            o.children.retain(|c| !matches!(c, ooxml::Node::Element(c) if local(c) == "Author"));
            if !by.children.is_empty() { o.push(by); }
        }
        if get(&o, "RefOrder").is_none() { o.push(e("RefOrder").text(&(n + 1).to_string())); }
        x.push(o);
    }
    p.set_xml(&name, &x);
    Ok(())
}
