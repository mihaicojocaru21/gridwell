//! The document back into its .docx package. Parts and properties that did not change are left exactly as they were.
use crate::{main_part, props::*, read::{read, theme}, related, REL, WML};
use ooxml::{Node, Package, Xml};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

struct Writer<'a> {
    p: &'a mut Package,
    main: String,
    part: String,
    theme: Theme,
    wraps: &'a Map<String, Value>,
    boxes: &'a Value,
    wrapped: BTreeSet<String>,
    renamed: HashMap<String, String>,
    rels: HashMap<(String, String, String), String>,
    /// How many places still have each comment; the first opens its range and the last closes it.
    left: BTreeMap<String, usize>,
    open: BTreeSet<String>,
    paras: BTreeSet<String>,
    /// Pictures that the document shows but whose data is not here.
    lost: usize,
    drawings: BTreeSet<u32>,
    /// Chart parts that already have a place in the document. A copy of a chart gets its own.
    charts: BTreeSet<String>,
    /// Whether the file knows the attribute for the time in UTC.
    utc: bool,
    next: u32,
}
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
fn props(v: &Value) -> Props { v.as_object().cloned().unwrap_or_default() }
fn raw(v: &Value) -> Option<Xml> { v["raw"].as_str().and_then(|s| Xml::parse(s.as_bytes()).ok()) }
fn str<'v>(v: &'v Value, k: &str) -> &'v str { v[k].as_str().unwrap_or("") }
fn emu(v: &Value) -> i64 { (v.as_f64().unwrap_or(0.0).clamp(0.0, 20000.0) * 12700.0).round() as i64 }
/// Blocks without the numbers that the window gives them.
fn bare(v: &Value) -> Value {
    match v {
        Value::Array(a) => a.iter().map(bare).collect(),
        Value::Object(o) => o.iter().filter(|(k, _)| *k != "id" || !o.contains_key("t")).map(|(k, v)| (k.clone(), bare(v))).collect::<Map<_, _>>().into(),
        _ => v.clone(),
    }
}
/// Calls `f` on every inline of the blocks, inside tables and text boxes too.
fn each<'v>(blocks: &'v [Value], boxes: &'v Value, f: &mut dyn FnMut(&'v Value)) {
    for b in blocks {
        for i in list(&b["c"]) { f(i); if str(i, "k") == "shp" { each(list(&boxes[str(i, "box")]), &Value::Null, f); } }
        for r in list(&b["rows"]) { for c in list(&r["cells"]) { each(list(&c["c"]), boxes, f); } }
    }
}

impl Writer<'_> {
    fn rel(&mut self, kind: &str, target: &str, external: bool) -> String {
        let key = (self.part.clone(), kind.to_string(), target.to_string());
        if let Some(id) = self.rels.get(&key) { return id.clone(); }
        // An existing link may have been written with another form of the same relationship type.
        let old = self.p.rels(&self.part).into_iter().find(|r| r.target == target && r.external == external && r.kind.ends_with(&format!("/{kind}"))).map(|r| r.id);
        let id = old.unwrap_or_else(|| self.p.add_rel(&self.part, &format!("{REL}{kind}"), target, external));
        self.rels.insert(key, id.clone());
        id
    }
    fn comment_ref(&self, id: &str) -> Xml { self.wraps.get(&format!("ref{id}")).and_then(|s| Xml::parse(s.as_str()?.as_bytes()).ok()).unwrap_or_else(|| Xml::new("w:r").child(Xml::new("w:commentReference").with("w:id", id))) }
    fn id(&mut self) -> String { self.next += 1; self.next.to_string() }
    /// Kept XML that points into another part's relationships is pointed at this part's.
    fn adopt(&mut self, x: &mut Xml, from: &str) {
        if from.is_empty() || from == self.part { return; }
        let theirs = self.p.rels(from);
        fn walk(x: &mut Xml, f: &mut impl FnMut(&str) -> Option<String>) {
            for (k, v) in &mut x.attrs { if k.starts_with("r:") { if let Some(n) = f(v) { *v = n; } } }
            for e in x.elements_mut() { walk(e, f); }
        }
        let part = self.part.clone();
        walk(x, &mut |id| { let r = theirs.iter().find(|r| r.id == id)?; Some(self.p.add_rel(&part, &r.kind, &r.target, r.external)) });
    }

    /// Writes items in the content controls and other wrappers they were read from.
    fn wrapped(&mut self, items: &[Value], depth: usize, path: fn(&Value) -> &Value, inline: bool, emit: &mut dyn FnMut(&mut Self, &[Value], &mut Vec<Xml>), out: &mut Vec<Xml>) {
        let at = |v: &Value| path(v).get(depth).and_then(|s| s.as_str()).unwrap_or("").to_string();
        let mut i = 0;
        while i < items.len() {
            let id = at(&items[i]);
            let n = items[i..].iter().take_while(|v| at(v) == id).count();
            let Some(mut x) = self.wraps.get(&id).and_then(|s| s.as_str()).and_then(|s| Xml::parse(s.as_bytes()).ok()) else {
                if id.is_empty() { emit(self, &items[i..i + n], out) } else { self.wrapped(&items[i..i + n], depth + 1, path, inline, emit, out) }
                i += n; continue;
            };
            let mut inner = vec![];
            self.wrapped(&items[i..i + n], depth + 1, path, inline, emit, &mut inner);
            // A control that was split or copied must not repeat its id.
            if !self.wrapped.insert(id) { if let Some(p) = x.get_mut("w:sdtPr") { p.remove("w:id"); } }
            if x.name == "w:sdt" {
                let mut c = Xml::new("w:sdtContent");
                c.children = inner.into_iter().map(Node::Element).collect();
                x.push(c);
            } else { x.children.extend(inner.into_iter().map(Node::Element)); }
            out.push(x);
            i += n;
        }
    }

    fn blocks(&mut self, b: &[Value]) -> Vec<Xml> {
        let mut out = vec![];
        self.wrapped(b, 0, |v| &v["w"], false, &mut |me, items, out| for b in items {
            match str(b, "t") {
                "t" => { let t = me.table(b); out.push(t) }
                "x" => if let Ok(mut x) = Xml::parse(str(b, "xml").as_bytes()) { me.adopt(&mut x, str(b, "part")); out.push(x) },
                _ => { let p = me.paragraph(b); out.push(p) }
            }
        }, &mut out);
        out
    }
    fn paragraph(&mut self, b: &Value) -> Xml {
        let mut x = Xml::new("w:p");
        for a in list(&b["at"]) {
            let (Some(k), Some(v)) = (a[0].as_str(), a[1].as_str()) else { continue };
            if k == "w14:paraId" && !self.paras.insert(v.into()) { continue; }
            x.set(k, v);
        }
        let pp = props(&b["pp"]);
        let mut p = write_ppr(raw(b), &pp).unwrap_or_else(|| Xml::new("w:pPr"));
        let mut mark = write_rpr(p.get("w:rPr").cloned(), &props(&b["m"]), &self.theme).unwrap_or_else(|| Xml::new("w:rPr"));
        for (k, n) in [("mi", "w:ins"), ("md", "w:del")] {
            match pp.get(k) { None => mark.remove(n), Some(a) if mark.get(n).map(author).as_ref() != Some(a) => { let e = self.change(n, a); place_rpr(&mut mark, e) } _ => {} }
        }
        p.remove("w:rPr");
        if !mark.children.is_empty() { place_ppr(&mut p, mark); }
        if b["sect"].is_object() { let s = self.section(&b["sect"]); place_ppr(&mut p, s); }
        if !p.children.is_empty() { x.push(p); }
        for e in self.inlines(list(&b["c"])) { x.push(e); }
        x
    }
    fn change(&mut self, name: &str, a: &Value) -> Xml {
        let x = Xml::new(name).with("w:id", &self.id()).with("w:author", if str(a, "a").is_empty() { "Author" } else { str(a, "a") });
        let x = if str(a, "d").is_empty() { x } else { x.with("w:date", str(a, "d")) };
        if self.utc && !str(a, "u").is_empty() { x.with("w16du:dateUtc", str(a, "u")) } else { x }
    }
    fn section(&mut self, s: &Value) -> Xml {
        let mut x = write_sect(raw(s), &props(s));
        x.remove("w:headerReference"); x.remove("w:footerReference");
        let mut refs = vec![];
        for (key, name, kind) in [("hdr", "w:headerReference", "header"), ("ftr", "w:footerReference", "footer")] {
            for t in ["even", "default", "first"] {
                let Some(k) = s[key][t].as_str() else { continue };
                let part = self.renamed.get(k).cloned().unwrap_or(k.into());
                if !self.p.parts.contains_key(&part) { continue; }
                let id = self.rel(kind, &part, false);
                refs.push(Node::Element(Xml::new(name).with("w:type", t).with("r:id", &id)));
            }
        }
        x.children.splice(0..0, refs);
        x
    }

    fn inlines(&mut self, c: &[Value]) -> Vec<Xml> {
        let mut out = vec![];
        self.wrapped(c, 0, |v| &v["f"]["w"], true, &mut |me, items, out| {
            // Links hold tracked changes, which hold runs.
            for same_link in items.chunk_by(|a, b| a["f"]["link"] == b["f"]["link"]) {
                let mut runs = vec![];
                for same in same_link.chunk_by(|a, b| a["f"]["ins"] == b["f"]["ins"] && a["f"]["del"] == b["f"]["del"]) {
                    let (ins, del) = (&same[0]["f"]["ins"], &same[0]["f"]["del"]);
                    let mut inner = vec![];
                    for i in same { me.item(i, del.is_object(), &mut inner, ins.is_object() || del.is_object(), &mut runs, ins, del); }
                    me.tracked(&mut inner, &mut runs, ins, del);
                }
                let link = &same_link[0]["f"]["link"];
                if !link.is_object() { out.extend(runs); continue; }
                let mut x = raw(link).unwrap_or_else(|| Xml::new("w:hyperlink").with("w:history", "1"));
                let to = str(link, "to");
                x.unset("w:anchor");
                if let Some(a) = to.strip_prefix('#') { x.unset("r:id"); x.set("w:anchor", a); }
                else {
                    let (url, anchor) = match raw(link).and_then(|r| r.attr("w:anchor").map(String::from)) { Some(a) => (to.strip_suffix(&format!("#{a}")).unwrap_or(to), to.ends_with(&format!("#{a}")).then_some(a)), None => (to, None) };
                    let id = me.rel("hyperlink", url, true);
                    x.set("r:id", &id);
                    if let Some(a) = anchor { x.set("w:anchor", &a); }
                }
                if str(link, "tip").is_empty() { x.unset("w:tooltip") } else { x.set("w:tooltip", str(link, "tip")) }
                x.children.extend(runs.into_iter().map(Node::Element));
                out.push(x);
            }
        }, &mut out);
        out
    }
    fn tracked(&mut self, inner: &mut Vec<Xml>, out: &mut Vec<Xml>, ins: &Value, del: &Value) {
        if inner.is_empty() { return; }
        let mut kids = std::mem::take(inner);
        for (n, v) in [("w:del", del), ("w:ins", ins)] {
            if v.is_object() { let mut x = self.change(n, v); x.children = kids.into_iter().map(Node::Element).collect(); kids = vec![x]; }
        }
        out.extend(kids);
    }
    #[allow(clippy::too_many_arguments)]
    fn item(&mut self, i: &Value, del: bool, inner: &mut Vec<Xml>, split: bool, out: &mut Vec<Xml>, ins: &Value, dl: &Value) {
        let ids: Vec<String> = list(&i["f"]["cm"]).iter().filter_map(|c| c.as_str().map(String::from)).collect();
        let new: Vec<&String> = ids.iter().filter(|c| !self.open.contains(*c)).collect();
        // Comment markers stay outside insertions and deletions.
        if !new.is_empty() && split { self.tracked(inner, out, ins, dl); }
        let marks = if split { &mut *out } else { &mut *inner };
        for c in new { marks.push(Xml::new("w:commentRangeStart").with("w:id", c)); }
        self.open.extend(ids.iter().cloned());
        self.content(i, del, inner);
        let mut done = vec![];
        for c in ids { if let Some(n) = self.left.get_mut(&c) { *n -= 1; if *n == 0 { done.push(c); } } }
        if done.is_empty() { return; }
        if split { self.tracked(inner, out, ins, dl); }
        let marks = if split { out } else { inner };
        for c in done { marks.push(Xml::new("w:commentRangeEnd").with("w:id", &c)); marks.push(self.comment_ref(&c)); }
    }
    fn content(&mut self, i: &Value, del: bool, out: &mut Vec<Xml>) {
        let f = &i["f"];
        let rpr = write_rpr(raw(f), &props(f), &self.theme);
        let run = |kids: Vec<Xml>| { let mut r = Xml::new("w:r"); if let Some(p) = &rpr { r.push(p.clone()); } for k in kids { r.push(k); } r };
        let say = |s: &str| Xml::new(if del { "w:delText" } else { "w:t" }).with("xml:space", "preserve").text(s);
        if let Some(s) = i["s"].as_str() {
            let (mut kids, mut t) = (vec![], String::new());
            for c in s.chars() {
                let special = match c { '\t' => "w:tab", '\n' => "w:br", '\u{2011}' => "w:noBreakHyphen", '\u{ad}' => "w:softHyphen", _ => { t.push(c); continue } };
                if !t.is_empty() { kids.push(say(&std::mem::take(&mut t))); }
                kids.push(Xml::new(special));
            }
            if !t.is_empty() { kids.push(say(&t)); }
            if !kids.is_empty() { out.push(run(kids)); }
            return;
        }
        match str(i, "k") {
            "br" => out.push(run(vec![Xml::new("w:br").with("w:type", if str(i, "v") == "column" { "column" } else { "page" })])),
            "note" => {
                let mut x = raw(i).unwrap_or_else(|| Xml::new(if str(i, "v") == "en" { "w:endnoteReference" } else { "w:footnoteReference" }));
                x.set("w:id", str(i, "id"));
                out.push(run(vec![x]));
            }
            "fld" => {
                if let Some(Ok(x)) = i["raw"].as_str().filter(|_| !del).map(|s| Xml::parse(format!("<x>{s}</x>").as_bytes())) { out.extend(x.elements().cloned()); return; }
                let mark = |t: &str| Xml::new("w:fldChar").with("w:fldCharType", t);
                out.push(run(vec![mark("begin")]));
                for (n, line) in format!(" {} ", str(i, "instr")).split('\n').enumerate() {
                    let words = Xml::new(if del { "w:delInstrText" } else { "w:instrText" }).with("xml:space", "preserve").text(line);
                    out.push(run(if n > 0 { vec![Xml::new("w:br"), words] } else { vec![words] }));
                }
                // An index entry shows nothing, so it has no result.
                if !str(i, "instr").trim_start().starts_with("XE ") {
                    out.push(run(vec![mark("separate")]));
                    out.push(run(vec![say(str(i, "text"))]));
                }
                out.push(run(vec![mark("end")]));
            }
            "img" => if let Some(x) = self.picture(i) { out.push(run(vec![x])); },
            "chart" => if let Some(x) = self.chart(i) { out.push(run(vec![x])); },
            "shp" => if let Some(x) = self.shape(i) { out.push(run(vec![x])); },
            "wm" => out.push(run(vec![raw(i).unwrap_or_else(|| self.watermark(i))])),
            _ => {
                if let Some(c) = i["cref"].as_str() { out.push(self.comment_ref(c)); return; }
                let Ok(mut x) = Xml::parse(str(i, "xml").as_bytes()) else { return };
                self.adopt(&mut x, str(i, "part"));
                out.push(if i["r"].is_null() { x } else { run(vec![x]) });
            }
        }
    }
    fn drawing_id(&mut self, old: Option<u32>) -> String {
        let id = old.filter(|i| *i > 0 && !self.drawings.contains(i)).unwrap_or_else(|| (1..).find(|i| !self.drawings.contains(i)).unwrap_or(1));
        self.drawings.insert(id);
        id.to_string()
    }
    fn picture(&mut self, i: &Value) -> Option<Xml> {
        let src = str(i, "src");
        if !self.p.parts.contains_key(src) { let old = raw(i); if old.is_none() { self.lost += 1; } return old; }
        let rid = self.rel("image", src, false);
        let (w, h) = (emu(&i["w"]).max(1).to_string(), emu(&i["h"]).max(1).to_string());
        let old = raw(i);
        let was = old.as_ref().and_then(|d| d.elements().find(|e| matches!(e.name.as_str(), "wp:inline" | "wp:anchor"))).cloned();
        let mut pic = was.as_ref().and_then(|a| a.at("a:graphic/a:graphicData/pic:pic")).cloned().unwrap_or_else(|| Xml::parse(format!(
            r#"<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="0" name="Picture"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#).as_bytes()).unwrap_or_default());
        if let Some(b) = pic.get_mut("pic:blipFill") {
            if let Some(b) = b.get_mut("a:blip") { b.set("r:embed", &rid); corrections(b, i); }
            if i["crop"].is_null() { b.remove("a:srcRect"); }
            if let Some(c) = i["crop"].as_array().filter(|c| c.len() == 4) {
                b.remove("a:srcRect");
                let v = |n: usize| format!("{}", (c[n].as_f64().unwrap_or(0.0).clamp(0.0, 99.0) * 1000.0).round() as i64);
                place(b, Xml::new("a:srcRect").with("l", &v(3)).with("t", &v(0)).with("r", &v(1)).with("b", &v(2)), &["a:blip", "a:srcRect", "a:tile", "a:stretch"]);
            }
        }
        if let Some(s) = pic.get_mut("pic:spPr") {
            let order = ["a:xfrm", "a:custGeom", "a:prstGeom", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:ln", "a:effectLst", "a:effectDag", "a:scene3d", "a:sp3d", "a:extLst"];
            if let Some(f) = s.get_mut("a:xfrm") {
                match i["rot"].as_f64().filter(|r| *r != 0.0) { Some(r) => f.set("rot", &format!("{}", (r * 60000.0).round() as i64)), None => f.unset("rot") }
                for (k, n) in [("fh", "flipH"), ("fv", "flipV")] { if i[k] == true { f.set(n, "1") } else { f.unset(n) } }
                if let Some(e) = f.get_mut("a:ext") { e.set("cx", &w); e.set("cy", &h); }
            }
            let line = s.get("a:ln").filter(|l| l.get("a:noFill").is_none()).and_then(|l| l.at("a:solidFill/a:srgbClr")).and_then(|c| c.attr("val")).and_then(hex);
            match i["bc"].as_str() {
                None => if line.is_some() { s.remove("a:ln"); },
                Some(c) => place(s, Xml::new("a:ln").with("w", &emu(&i["bw"]).max(3175).to_string()).child(Xml::new("a:solidFill").child(Xml::new("a:srgbClr").with("val", &c.trim_start_matches('#').to_uppercase()))), &order),
            }
        }
        let mut at = self.frame(i, was, "Picture", "http://schemas.openxmlformats.org/drawingml/2006/picture")?;
        let data = at.get_mut("a:graphic")?.get_mut("a:graphicData")?;
        data.remove("pic:pic");
        data.push(pic);
        let mut d = old.unwrap_or_else(|| Xml::new("w:drawing"));
        d.children = vec![Node::Element(at)];
        Some(d)
    }
    fn chart(&mut self, i: &Value) -> Option<Xml> {
        use crate::chart;
        let mut part = i["chart"]["part"].as_str().filter(|n| self.p.parts.contains_key(*n)).map(String::from);
        if part.as_ref().is_some_and(|n| self.charts.contains(n)) { part = part.map(|n| chart::copy(self.p, &n)); }
        let part = chart::write(self.p, part.as_deref(), &i["chart"], &self.theme);
        self.charts.insert(part.clone());
        let rid = self.rel("chart", &part, false);
        let old = raw(i);
        let was = old.as_ref().and_then(crate::shapes::frame).cloned();
        let mut at = self.frame(i, was, "Chart", chart::URI)?;
        let data = at.get_mut("a:graphic")?.get_mut("a:graphicData")?;
        match data.get_mut("c:chart") { Some(c) => c.set("r:id", &rid), None => data.push(Xml::new("c:chart").with("xmlns:c", chart::URI).with("xmlns:r", R).with("r:id", &rid)) }
        let mut d = old.unwrap_or_else(|| Xml::new("w:drawing"));
        d.children = vec![Node::Element(at)];
        Some(d)
    }
    /// Where a picture or shape stands: in the line, or placed on the page with the text around it.
    fn frame(&mut self, i: &Value, was: Option<Xml>, name: &str, uri: &str) -> Option<Xml> {
        let (w, h) = (emu(&i["w"]).max(1).to_string(), emu(&i["h"]).max(i64::from(uri != crate::shapes::URI)).to_string());
        let wrap = match str(i, "wrap") { "" => "inline", w => w };
        let mut place_was = json!({ "wrap": "inline" });
        if let Some(a) = was.as_ref().filter(|a| a.name == "wp:anchor") { crate::read::place_of(a, &mut place_was); }
        let differs = |k: &str| !i[k].is_null() && !same(&place_was[k], &i[k]);
        let free = !i["x"].is_null() && i["ha"].is_null();
        let moved = str(&place_was, "wrap") != wrap || matches!(wrap, "front" | "behind" | "left" | "right") && (["x", "y", "hf", "vf"].iter().any(|k| differs(k)) || free && !place_was["ha"].is_null());
        let mut at = match was {
            Some(a) if !moved => a,
            was => {
                let xy = |k: &str| emu_signed(&i[k]);
                let body = match wrap {
                    "inline" => format!(r#"<wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent/><wp:docPr id="1" name="{name}"/><wp:cNvGraphicFramePr/>"#),
                    _ => {
                        let z = wrap == "behind";
                        let h = match wrap { "left" | "right" | "center" if !free || wrap == "center" => format!("<wp:align>{wrap}</wp:align>"), _ => format!("<wp:posOffset>{}</wp:posOffset>", xy("x")) };
                        let t = match wrap { "left" | "right" => r#"<wp:wrapSquare wrapText="bothSides"/>"#, "center" => "<wp:wrapTopAndBottom/>", _ => "<wp:wrapNone/>" };
                        format!(r#"<wp:anchor distT="45720" distB="45720" distL="114300" distR="114300" simplePos="0" relativeHeight="251659264" behindDoc="{}" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column">{h}</wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>{}</wp:posOffset></wp:positionV><wp:extent/>{t}<wp:docPr id="1" name="{name}"/><wp:cNvGraphicFramePr/>"#, i32::from(z), xy("y"))
                    }
                };
                let end = if wrap == "inline" { "</wp:inline>" } else { "</wp:anchor>" };
                let mut a = Xml::parse(format!(r#"{body}<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="{uri}"/></a:graphic>{end}"#).as_bytes()).ok()?;
                a.set("xmlns:wp", "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing");
                if let Some(d) = was.as_ref().and_then(|w| w.get("wp:docPr")) { if let Some(n) = a.get_mut("wp:docPr") { *n = d.clone(); } }
                a
            }
        };
        if let Some(z) = i["z"].as_f64().filter(|_| at.name == "wp:anchor") { at.set("relativeHeight", &format!("{}", z.max(0.0) as i64)); }
        if let Some(e) = at.get_mut("wp:extent") { e.set("cx", &w); e.set("cy", &h); }
        if let Some(d) = at.get_mut("wp:docPr") {
            let id = self.drawing_id(d.attr("id").and_then(|i| i.parse().ok()));
            d.set("id", &id);
            if str(i, "alt").is_empty() { d.unset("descr") } else { d.set("descr", str(i, "alt")) }
        }
        Some(at)
    }
    fn shape(&mut self, i: &Value) -> Option<Xml> {
        use crate::shapes;
        let old = raw(i);
        let was = old.as_ref().and_then(|x| shapes::read(x, &self.theme)).unwrap_or_default();
        let blocks = list(&self.boxes[str(i, "box")]);
        let had = old.as_ref().and_then(shapes::text);
        let mut wraps = Map::new();
        let before = had.map(|t| crate::read::Reader::new(self.p, &self.part, &self.theme, &mut wraps).blocks(t));
        let empty = blocks.iter().all(|b| str(b, "t") == "p" && list(&b["c"]).is_empty());
        let text_same = match &before { Some(b) => same(&bare(&json!(b)), &bare(&json!(blocks))), None => empty };
        let line = str(i, "geo") == "line" || str(i, "geo").contains("Connector");
        if text_same && shapes::KEYS.iter().all(|k| same(&i[*k], &was[*k])) && str(i, "alt") == str(&was, "alt") {
            if let Some(x) = &old { if let Some(n) = shapes::frame(x).and_then(|f| f.get("wp:docPr")).and_then(|d| d.attr("id")?.parse().ok()) { if self.drawings.insert(n) { return old; } } }
        }
        let mut s = old.as_ref().and_then(|x| shapes::frame(x)?.at("a:graphic/a:graphicData/wps:wsp")).cloned().or_else(|| shapes::new(line, str(i, "geo") == "rect"))?;
        shapes::dress(&mut s, i, &was);
        if !line && !(empty && had.is_none()) {
            let mut b = self.blocks(blocks);
            if b.last().is_none_or(|e| e.name == "w:tbl") { b.push(Xml::new("w:p")); }
            shapes::set_text(&mut s, b);
        }
        let mut at = self.frame(i, old.as_ref().and_then(shapes::frame).cloned(), if line { "Line" } else { "Text Box" }, shapes::URI)?;
        let data = at.get_mut("a:graphic")?.get_mut("a:graphicData")?;
        data.children = vec![Node::Element(s)];
        let d = Xml::new("w:drawing").child(at);
        if old.as_ref().is_some_and(|x| x.name == "w:drawing") { return Some(d); }
        // The copy for old programs would show the text as it was, so it goes.
        Some(Xml::new("mc:AlternateContent").with("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006").child(Xml::new("mc:Choice").with("xmlns:wps", shapes::URI).with("Requires", "wps").child(d)))
    }
    fn watermark(&mut self, i: &Value) -> Xml {
        let id = self.id();
        let turn = if i["slant"] == true { "rotation:315;" } else { "" };
        let len = str(i, "text").chars().count().max(3) as f64;
        let (w, h) = (460.0, (460.0 / len * 1.7).clamp(40.0, 180.0));
        let mut x = Xml::parse(format!(r##"<w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shapetype id="_x0000_t136" coordsize="21600,21600" o:spt="136" adj="10800" path="m@7,l@8,m@5,21600l@6,21600e"><v:formulas><v:f eqn="sum #0 0 10800"/><v:f eqn="prod #0 2 1"/><v:f eqn="sum 21600 0 @1"/><v:f eqn="sum 0 0 @2"/><v:f eqn="sum 21600 0 @3"/><v:f eqn="if @0 @3 0"/><v:f eqn="if @0 21600 @1"/><v:f eqn="if @0 0 @2"/><v:f eqn="if @0 @4 21600"/><v:f eqn="mid @5 @6"/><v:f eqn="mid @8 @5"/><v:f eqn="mid @7 @8"/><v:f eqn="mid @6 @7"/><v:f eqn="sum @6 0 @5"/></v:formulas><v:path textpathok="t" o:connecttype="custom" o:connectlocs="@9,0;@10,10800;@11,21600;@12,10800" o:connectangles="270,180,90,0"/><v:textpath on="t" fitshape="t"/><v:handles><v:h position="#0,bottomRight" xrange="6629,14971"/></v:handles><o:lock v:ext="edit" text="t" shapetype="t"/></v:shapetype><v:shape id="PowerPlusWaterMarkObject{id}" o:spid="_x0000_s{}" type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;width:{w}pt;height:{h:.0}pt;{turn}z-index:-251658752;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin" o:allowincell="f" stroked="f"><v:fill opacity=".5"/><v:textpath style="font-family:&quot;Calibri&quot;;font-size:1pt"/></v:shape></w:pict>"##, 2048 + self.next).as_bytes()).unwrap_or_default();
        if let Some(s) = x.get_mut("v:shape") { s.set("fillcolor", str(i, "color")); if let Some(t) = s.get_mut("v:textpath") { t.set("string", str(i, "text")); } }
        x
    }

    fn table(&mut self, t: &Value) -> Xml {
        let mut x = Xml::new("w:tbl");
        x.push(write_tblpr(raw(t), &props(&t["tp"])).unwrap_or_else(|| Xml::new("w:tblPr")));
        let mut g = Xml::new("w:tblGrid");
        for w in list(&t["grid"]) { g.push(Xml::new("w:gridCol").with("w:w", &format!("{}", (w.as_f64().unwrap_or(0.0) * 20.0).round() as i64))); }
        x.push(g);
        let mut rows = vec![];
        self.wrapped(list(&t["rows"]), 0, |v| &v["w"], false, &mut |me, items, out| for r in items {
            let mut x = Xml::new("w:tr");
            for a in list(&r["at"]) { if let (Some(k), Some(v)) = (a[0].as_str(), a[1].as_str()) { if k != "w14:paraId" || me.paras.insert(v.into()) { x.set(k, v); } } }
            if let Some(Ok(e)) = r["ex"].as_str().map(|s| Xml::parse(s.as_bytes())) { x.push(e); }
            let mut p = write_trpr(raw(r), &props(&r["rp"])).unwrap_or_else(|| Xml::new("w:trPr"));
            for (k, n) in [("ins", "w:ins"), ("del", "w:del")] {
                let a = &r["rp"][k];
                if a.is_object() && p.get(n).map(author).as_ref() != Some(a) {
                    p.remove(n);
                    let e = me.change(n, a);
                    let at = p.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == "w:trPrChange" || n == "w:ins" && e.name == "w:del")).unwrap_or(p.children.len());
                    p.children.insert(at, Node::Element(e));
                }
            }
            if !p.children.is_empty() { x.push(p); }
            let mut cells = vec![];
            me.wrapped(list(&r["cells"]), 0, |v| &v["w"], false, &mut |me, items, out| for c in items {
                let mut x = Xml::new("w:tc");
                if let Some(p) = write_tcpr(raw(c), &props(&c["cp"])) { x.push(p); }
                let b = me.blocks(list(&c["c"]));
                let ends = b.last().is_some_and(|b| b.name == "w:p");
                for e in b { x.push(e); }
                // Word reports a cell without a last paragraph as damage.
                if !ends { x.push(Xml::new("w:p")); }
                out.push(x);
            }, &mut cells);
            for c in cells { x.push(c); }
            out.push(x);
        }, &mut rows);
        for r in rows { x.push(r); }
        x
    }
    /// Starts on another part: relationships and comment ranges are its own.
    fn enter(&mut self, part: &str, blocks: &[Value]) {
        self.part = part.into();
        self.left.clear(); self.open.clear();
        each(blocks, self.boxes, &mut |i| for c in list(&i["f"]["cm"]) { if let Some(c) = c.as_str() { *self.left.entry(c.into()).or_default() += 1; } });
    }
    /// A part of the right kind, made when there is none.
    fn need(&mut self, kind: &str, name: &str, root: Xml) -> String {
        if let Some(p) = related(self.p, &self.main, &format!("/{kind}")) { return p; }
        self.p.set_xml(name, &root);
        self.p.set_type(name, &format!("{WML}{kind}+xml"));
        let main = self.main.clone();
        self.p.add_rel(&main, &format!("{REL}{kind}"), name, false);
        name.into()
    }
}
fn emu_signed(v: &Value) -> i64 { (v.as_f64().unwrap_or(0.0).clamp(-20000.0, 20000.0) * 12700.0).round() as i64 }

fn root(name: &str) -> Xml { Xml::new(name).with("xmlns:w", W).with("xmlns:r", R) }
/// Kept XML may use prefixes that only the main part declares.
fn declare(x: &mut Xml, main: &Xml) {
    for (k, v) in &main.attrs { if (k.starts_with("xmlns:") || k == "mc:Ignorable") && x.attr(k).is_none() { x.set(k, v); } }
}
fn part_xml(p: &Package, part: &str) -> Result<Xml, String> { p.xml(part).ok_or_else(|| format!("{part} is missing."))? }

/// Writes the document over the package it was read from (or the blank one) and returns the new package.
pub fn write(from: &Package, doc: &Value) -> Result<Package, String> {
    let was = read(from)?;
    let main = main_part(from)?;
    let mut p = from.clone();
    let empty = Map::new();
    let t = theme(&p, &main);
    let mut w = Writer { p: &mut p, main: main.clone(), part: main.clone(), theme: t.clone(), wraps: doc["wraps"].as_object().unwrap_or(&empty), boxes: &doc["box"], wrapped: BTreeSet::new(), renamed: HashMap::new(), rels: HashMap::new(),
        left: BTreeMap::new(), open: BTreeSet::new(), paras: BTreeSet::new(), lost: 0, drawings: BTreeSet::new(), charts: BTreeSet::new(), utc: false, next: 9000 };
    let mut x = part_xml(w.p, &main)?;
    w.utc = x.attr("xmlns:w16du").is_some();
    if x.attr("xmlns:r").is_none() { x.set("xmlns:r", R); }
    let body = list(&doc["body"]);

    // Headers and footers first, so that sections can refer to new ones.
    for (key, blocks) in doc["hf"].as_object().unwrap_or(&empty) {
        if same(blocks, &was["hf"][key]) { continue; }
        let mut part = key.clone();
        let mut h = match w.p.xml(key) { Some(h) => h?, None => {
            let kind = if key.contains("header") { "header" } else { "footer" };
            part = w.p.free_name(&format!("word/{kind}"), ".xml");
            let h = root(if kind == "header" { "w:hdr" } else { "w:ftr" });
            w.p.set_xml(&part, &h);
            w.p.set_type(&part, &format!("{WML}{kind}+xml"));
            w.renamed.insert(key.clone(), part.clone());
            h
        } };
        declare(&mut h, &x);
        w.enter(&part, list(blocks));
        h.children = w.blocks(list(blocks)).into_iter().map(Node::Element).collect();
        if h.children.is_empty() { h.push(Xml::new("w:p")); }
        w.p.set_xml(&part, &h);
    }

    let mut used: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut anchored: BTreeSet<&str> = BTreeSet::new();
    let look = |i: &'_ Value| -> Option<(String, String)> { (str(i, "k") == "note").then(|| (str(i, "v").to_string(), str(i, "id").to_string())) };
    let mut noted: Vec<(String, String)> = vec![];
    each(body, &doc["box"], &mut |i| {
        if let Some(n) = look(i) { noted.push(n); }
        for c in list(&i["f"]["cm"]) { if let Some(c) = c.as_str() { anchored.insert(c); } }
        if let Some(c) = i["cref"].as_str() { anchored.insert(c); }
    });
    for (k, id) in &noted { used.entry(k.as_str()).or_default().push(id.as_str()); }

    for (key, kind, tag) in [("fn", "footnotes", "w:footnote"), ("en", "endnotes", "w:endnote")] {
        let ids = used.remove(key).unwrap_or_default();
        let old: Vec<&String> = was[key].as_object().map(|m| m.keys().collect()).unwrap_or_default();
        for id in &ids { each(list(&doc[key][*id]), &Value::Null, &mut |i| for c in list(&i["f"]["cm"]) { if let Some(c) = c.as_str() { anchored.insert(c); } }); }
        if ids.len() == old.len() && ids.iter().all(|i| same(&doc[key][*i], &was[key][*i])) { continue; }
        let mark = |id: &str, t: &str, el: &str| Xml::new(tag).with("w:type", t).with("w:id", id).child(Xml::new("w:p").child(Xml::new("w:pPr").child(Xml::new("w:spacing").with("w:after", "0").with("w:line", "240").with("w:lineRule", "auto"))).child(Xml::new("w:r").child(Xml::new(el))));
        let part = w.need(kind, &format!("word/{kind}.xml"), root(&format!("w:{kind}")).child(mark("-1", "separator", "w:separator")).child(mark("0", "continuationSeparator", "w:continuationSeparator")));
        let mut n = part_xml(w.p, &part)?;
        declare(&mut n, &x);
        let kept: Vec<Xml> = n.all(tag).filter(|e| e.attr("w:type").is_none_or(|t| t == "normal")).cloned().collect();
        n.children.retain(|c| matches!(c, Node::Element(e) if e.attr("w:type").is_some_and(|t| t != "normal")));
        for id in ids {
            let blocks = list(&doc[key][id]);
            let mut e = Xml::new(tag);
            if let Some(k) = kept.iter().find(|k| k.attr("w:id") == Some(id)) { e.attrs = k.attrs.clone(); }
            e.set("w:id", id);
            w.enter(&part, blocks);
            e.children = w.blocks(blocks).into_iter().map(Node::Element).collect();
            if e.children.is_empty() { e.push(Xml::new("w:p")); }
            n.push(e);
        }
        w.p.set_xml(&part, &n);
    }

    let comments: Vec<&Value> = list(&doc["comments"]).iter().filter(|c| anchored.contains(str(c, "id"))).collect();
    if !comments.is_empty() || !list(&was["comments"]).is_empty() { write_comments(&mut w, &was, &comments)?; }
    write_styles(&mut w, &was, doc)?;
    write_numbering(&mut w, &was, doc)?;
    write_settings(&mut w, &was, doc)?;

    w.enter(&main, body);
    // Comments that are gone must not leave markers behind.
    let known: BTreeSet<&str> = comments.iter().map(|c| str(c, "id")).collect();
    w.left.retain(|k, _| known.contains(k.as_str()));
    let gone: BTreeSet<String> = anchored.iter().filter(|c| !known.contains(**c)).map(|c| c.to_string()).collect();
    w.open.extend(gone);
    let mut b = Xml::new("w:body");
    b.children = w.blocks(body).into_iter().map(Node::Element).collect();
    if b.elements().last().is_none_or(|e| e.name == "w:tbl") { b.push(Xml::new("w:p")); }
    let s = w.section(&doc["sect"]);
    b.push(s);
    x.remove("w:body");
    if doc["bg"] != was["bg"] {
        x.remove("w:background");
        if let Some(c) = doc["bg"].as_str() { x.children.insert(0, Node::Element(Xml::new("w:background").with("w:color", &c.trim_start_matches('#').to_uppercase()))); }
    }
    x.push(b);
    w.p.set_xml(&main, &x);
    if w.lost > 0 { return Err("A picture in this document is no longer available, so nothing was saved. Undo until the picture is gone, or delete it and insert it again.".into()); }
    crate::cites::write(w.p, &was["cites"], &doc["cites"])?;
    write_core(w.p, &was, doc);
    Ok(p)
}

/// Whether the file holds macros. They are kept, and never run.
pub fn has_macros(p: &Package) -> bool { main_part(p).is_ok_and(|m| related(p, &m, "/vbaProject").is_some()) }
/// Makes the package the kind of file its extension says. Only .docm and .dotm can hold macros; from any other kind they are taken out.
pub fn set_kind(p: &mut Package, ext: &str) -> Result<(), String> {
    let main = main_part(p)?;
    let kind = match ext { "docm" => "application/vnd.ms-word.document.macroEnabled.main+xml".into(), "dotm" => "application/vnd.ms-word.template.macroEnabledTemplate.main+xml".into(), _ => format!("{WML}document.main+xml") };
    let name = "[Content_Types].xml";
    let types = part_xml(p, name)?;
    if types.all("Override").find(|o| o.attr("PartName") == Some(&format!("/{main}"))).and_then(|o| o.attr("ContentType")) != Some(kind.as_str()) { p.set_type(&main, &kind); }
    if matches!(ext, "docm" | "dotm") { return Ok(()); }
    let rels = p.rels(&main);
    let kept: Vec<_> = rels.iter().filter(|r| !r.kind.ends_with("/vbaProject") && !r.kind.ends_with("/keyMapCustomizations")).cloned().collect();
    if kept.len() < rels.len() { p.set_rels(&main, &kept); }
    let gone = |n: &str| n.contains("vbaProject") || n.contains("vbaData") || n.ends_with("customizations.xml") || n.ends_with("attachedToolbars.bin");
    if !p.parts.keys().any(|n| gone(n)) { return Ok(()); }
    p.parts.retain(|n, _| !gone(n));
    let mut types = part_xml(p, name)?;
    types.children.retain(|c| !matches!(c, Node::Element(e) if e.attr("PartName").is_some_and(gone) || e.attr("ContentType").is_some_and(|t| t.ends_with(".vbaProject"))));
    p.set_xml(name, &types);
    Ok(())
}

fn write_comments(w: &mut Writer, was: &Value, comments: &[&Value]) -> Result<(), String> {
    let part = w.need("comments", "word/comments.xml", root("w:comments"));
    let mut x = part_xml(w.p, &part)?;
    let old: Vec<Xml> = x.all("w:comment").cloned().collect();
    x.children.clear();
    x.set("xmlns:w14", W14);
    if x.attr("mc:Ignorable").is_none() { x.set("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"); x.set("mc:Ignorable", "w14"); }
    let mut ids: BTreeMap<&str, String> = BTreeMap::new();
    for (n, c) in comments.iter().enumerate() {
        let before = list(&was["comments"]).iter().find(|o| o["id"] == c["id"]);
        let mut e = old.iter().find(|e| e.attr("w:id") == Some(str(c, "id")) && before.is_some_and(|b| b["text"] == c["text"])).cloned().unwrap_or_else(|| {
            let mut e = Xml::new("w:comment").with("w:id", str(c, "id")).with("w:author", str(c, "a")).with("w:initials", str(c, "i"));
            if !str(c, "d").is_empty() { e.set("w:date", str(c, "d")); }
            for (n, line) in str(c, "text").split('\n').enumerate() {
                let mut p = Xml::new("w:p");
                if n == 0 { p.push(Xml::new("w:r").child(Xml::new("w:annotationRef"))); }
                p.push(Xml::new("w:r").child(Xml::new("w:t").with("xml:space", "preserve").text(line)));
                e.push(p);
            }
            e
        });
        let last = e.children.iter_mut().rev().find_map(|c| match c { Node::Element(p) if p.name == "w:p" => Some(p), _ => None });
        if let Some(p) = last {
            if p.attr("w14:paraId").is_none() { p.set("w14:paraId", &format!("{:08X}", 0x5A00_0000 + n)); }
            ids.insert(str(c, "id"), p.attr("w14:paraId").unwrap_or("").into());
        }
        x.push(e);
    }
    w.p.set_xml(&part, &x);
    let main = w.main.clone();
    let ex = related(w.p, &main, "/commentsExtended");
    if ex.is_none() && !comments.iter().any(|c| c["done"] == true || c["parent"].is_string()) { return Ok(()); }
    let name = ex.unwrap_or_else(|| {
        w.p.set_type("word/commentsExtended.xml", &format!("{WML}commentsExtended+xml"));
        w.p.parts.insert("word/commentsExtended.xml".into(), vec![]);
        w.p.add_rel(&main, "http://schemas.microsoft.com/office/2011/relationships/commentsExtended", "word/commentsExtended.xml", false);
        "word/commentsExtended.xml".into()
    });
    let mut x = Xml::new("w15:commentsEx").with("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006").with("xmlns:w15", W15).with("mc:Ignorable", "w15");
    for c in comments {
        let Some(id) = ids.get(str(c, "id")) else { continue };
        let mut e = Xml::new("w15:commentEx").with("w15:paraId", id);
        if let Some(p) = ids.get(str(c, "parent")) { e.set("w15:paraIdParent", p); }
        e.set("w15:done", if c["done"] == true { "1" } else { "0" });
        x.push(e);
    }
    w.p.set_xml(&name, &x);
    Ok(())
}

fn write_styles(w: &mut Writer, was: &Value, doc: &Value) -> Result<(), String> {
    if same(&doc["styles"], &was["styles"]) && same(&doc["defaults"], &was["defaults"]) { return Ok(()); }
    let order = ["w:name", "w:aliases", "w:basedOn", "w:next", "w:link", "w:autoRedefine", "w:hidden", "w:uiPriority", "w:semiHidden", "w:unhideWhenUsed", "w:qFormat", "w:locked", "w:personal", "w:personalCompose", "w:personalReply", "w:rsid", "w:pPr", "w:rPr", "w:tblPr", "w:trPr", "w:tcPr", "w:tblStylePr"];
    let part = w.need("styles", "word/styles.xml", root("w:styles"));
    let mut x = part_xml(w.p, &part)?;
    let t = w.theme.clone();
    if !same(&doc["defaults"], &was["defaults"]) {
        let mut d = x.get("w:docDefaults").cloned().unwrap_or_else(|| Xml::new("w:docDefaults"));
        for (outer, inner, key) in [("w:rPrDefault", "w:rPr", "rp"), ("w:pPrDefault", "w:pPr", "pp")] {
            let old = d.at(&format!("{outer}/{inner}")).cloned();
            let now = props(&doc["defaults"][key]);
            let new = if key == "rp" { write_rpr(old, &now, &t) } else { write_ppr(old, &now) };
            let mut o = Xml::new(outer);
            if let Some(n) = new { o.push(n); }
            place(&mut d, o, &["w:rPrDefault", "w:pPrDefault"]);
        }
        place(&mut x, d, &["w:docDefaults", "w:latentStyles", "w:style"]);
    }
    // Styles made in the document can be deleted there.
    for o in list(&was["styles"]).iter().filter(|o| o["custom"] == true && !list(&doc["styles"]).iter().any(|s| s["id"] == o["id"])) { x.children.retain(|c| !matches!(c, Node::Element(e) if e.name == "w:style" && e.attr("w:styleId") == Some(str(o, "id")))); }
    for s in list(&doc["styles"]) {
        let id = str(s, "id");
        let before = list(&was["styles"]).iter().find(|o| str(o, "id") == id);
        if before.is_some_and(|b| same(b, s)) { continue; }
        let mut e = x.all("w:style").find(|e| e.attr("w:styleId") == Some(id)).cloned().unwrap_or_else(|| {
            let e = Xml::new("w:style").with("w:type", match str(s, "type") { "c" => "character", "t" => "table", "n" => "numbering", _ => "paragraph" });
            (if s["custom"] == true { e.with("w:customStyle", "1") } else { e }).with("w:styleId", id)
        });
        for (k, n) in [("name", "w:name"), ("based", "w:basedOn"), ("next", "w:next"), ("link", "w:link")] {
            if before.is_some_and(|b| b[k] == s[k]) { continue; }
            match s[k].as_str().filter(|v| !v.is_empty()) { Some(v) => place(&mut e, Xml::new(n).with("w:val", v), &order), None => e.remove(n) }
        }
        if s["quick"] == true { place(&mut e, Xml::new("w:qFormat"), &order); e.remove("w:semiHidden"); }
        if before.is_none_or(|b| !same(&b["pp"], &s["pp"])) { let n = write_ppr(e.get("w:pPr").cloned(), &props(&s["pp"])); e.remove("w:pPr"); if let Some(n) = n { place(&mut e, n, &order); } }
        if before.is_none_or(|b| !same(&b["rp"], &s["rp"])) { let n = write_rpr(e.get("w:rPr").cloned(), &props(&s["rp"]), &t); e.remove("w:rPr"); if let Some(n) = n { place(&mut e, n, &order); } }
        if before.is_none() && s["tbl"].is_object() { for n in ["w:pPr", "w:rPr"] { e.remove(n); } write_table_style(&mut e, &s["tbl"], &t); }
        match x.children.iter_mut().find(|c| matches!(c, Node::Element(o) if o.name == "w:style" && o.attr("w:styleId") == Some(id))) { Some(c) => *c = Node::Element(e), None => x.push(e) }
    }
    w.p.set_xml(&part, &x);
    Ok(())
}

fn write_numbering(w: &mut Writer, was: &Value, doc: &Value) -> Result<(), String> {
    let empty = Map::new();
    let new: Vec<(&String, &Value)> = doc["nums"].as_object().unwrap_or(&empty).iter().filter(|(k, _)| was["nums"].get(k.as_str()).is_none()).collect();
    if new.is_empty() { return Ok(()); }
    let part = w.need("numbering", "word/numbering.xml", root("w:numbering"));
    let mut x = part_xml(w.p, &part)?;
    let mut next = x.all("w:abstractNum").filter_map(|a| a.attr("w:abstractNumId")?.parse::<i64>().ok()).max().unwrap_or(-1) + 1;
    for (id, n) in new {
        let mut a = Xml::new("w:abstractNum").with("w:abstractNumId", &next.to_string()).child(Xml::new("w:multiLevelType").with("w:val", "hybridMultilevel"));
        for (i, l) in list(&n["levels"]).iter().enumerate().take(9).filter(|(_, l)| l.is_object()) {
            let val = |n: &str, v: &str| Xml::new(n).with("w:val", v);
            let start = n["over"][i.to_string()].as_i64().or(l["start"].as_i64()).unwrap_or(1);
            let mut e = Xml::new("w:lvl").with("w:ilvl", &i.to_string()).child(val("w:start", &start.to_string())).child(val("w:numFmt", str(l, "fmt")));
            if let Some(s) = l["ps"].as_str() { e.push(val("w:pStyle", s)); }
            if let Some(s) = l["suff"].as_str() { e.push(val("w:suff", s)); }
            e.push(val("w:lvlText", str(l, "text")));
            e.push(val("w:lvlJc", l["jc"].as_str().unwrap_or("left")));
            if let Some(p) = write_ppr(None, &props(&l["pp"])) { e.push(p); }
            if let Some(p) = write_rpr(None, &props(&l["rp"]), &w.theme) { e.push(p); }
            a.push(e);
        }
        let order = ["w:numPicBullet", "w:abstractNum", "w:num", "w:numIdMacAtCleanup"];
        // All abstract lists come before the lists that use them.
        let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if order[2..].contains(&e.name.as_str()))).unwrap_or(x.children.len());
        x.children.insert(at, Node::Element(a));
        let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == order[3])).unwrap_or(x.children.len());
        x.children.insert(at, Node::Element(Xml::new("w:num").with("w:numId", id).child(Xml::new("w:abstractNumId").with("w:val", &next.to_string()))));
        next += 1;
    }
    w.p.set_xml(&part, &x);
    Ok(())
}
/// Brightness, contrast and colour of a picture, which Word applies when it shows it.
fn corrections(b: &mut Xml, i: &Value) {
    let order = ["a:alphaBiLevel", "a:alphaCeiling", "a:alphaFloor", "a:alphaInv", "a:alphaMod", "a:alphaModFix", "a:alphaRepl", "a:biLevel", "a:blur", "a:clrChange", "a:clrRepl", "a:duotone", "a:fillOverlay", "a:grayscl", "a:hsl", "a:lum", "a:tint", "a:extLst"];
    let pc = |k: &str| i[k].as_f64().filter(|v| *v != 0.0).map(|v| format!("{}", (v * 1000.0).round() as i64));
    match (pc("lb"), pc("lc")) { (None, None) => b.remove("a:lum"), (l, c) => { let mut e = Xml::new("a:lum"); if let Some(l) = l { e.set("bright", &l); } if let Some(c) = c { e.set("contrast", &c); } place(b, e, &order); } }
    if str(i, "tone") != "gray" { b.remove("a:grayscl"); } else if b.get("a:grayscl").is_none() { place(b, Xml::new("a:grayscl"), &order); }
    if str(i, "tone") != "bw" { b.remove("a:biLevel"); } else if b.get("a:biLevel").is_none() { place(b, Xml::new("a:biLevel").with("thresh", "50000"), &order); }
    match i["fade"].as_f64().filter(|v| *v > 0.0) { None => b.remove("a:alphaModFix"), Some(v) => place(b, Xml::new("a:alphaModFix").with("amt", &format!("{}", ((100.0 - v) * 1000.0).round() as i64)), &order) }
}
fn write_settings(w: &mut Writer, was: &Value, doc: &Value) -> Result<(), String> {
    let (s, o) = (&doc["settings"], &was["settings"]);
    let bg = doc["bg"].is_string() && doc["bg"] != was["bg"];
    if ["evenOdd", "track", "tab", "hyph", "protect"].iter().all(|k| s[*k] == o[*k]) && !bg { return Ok(()); }
    let part = w.need("settings", "word/settings.xml", root("w:settings"));
    let mut x = part_xml(w.p, &part)?;
    for (k, n) in [("evenOdd", "w:evenAndOddHeaders"), ("track", "w:trackRevisions"), ("hyph", "w:autoHyphenation")] {
        if s[k] == o[k] { continue; }
        if s[k] == true { place(&mut x, Xml::new(n), SETTINGS) } else { x.remove(n) }
    }
    if s["protect"] != o["protect"] {
        x.remove("w:documentProtection");
        if let Some(p) = s["protect"].as_object() { let mut e = Xml::new("w:documentProtection"); for (k, v) in p { if let Some(v) = v.as_str() { e.set(&format!("w:{k}"), v); } } place(&mut x, e, SETTINGS); }
    }
    if s["tab"] != o["tab"] { if let Some(v) = s["tab"].as_f64() { place(&mut x, Xml::new("w:defaultTabStop").with("w:val", &format!("{}", (v * 20.0).round() as i64)), SETTINGS) } }
    if bg { place(&mut x, Xml::new("w:displayBackgroundShape"), SETTINGS); }
    w.p.set_xml(&part, &x);
    Ok(())
}
fn write_core(p: &mut Package, was: &Value, doc: &Value) {
    let Some(part) = p.rels("").into_iter().find(|r| r.kind.ends_with("/core-properties")).map(|r| r.target) else { return };
    let Some(Ok(mut x)) = p.xml(&part) else { return };
    let before = x.clone();
    for (k, n) in [("title", "dc:title"), ("author", "dc:creator"), ("subject", "dc:subject"), ("keywords", "cp:keywords")] {
        if doc["props"][k].is_string() && doc["props"][k] != was["props"][k] { x.remove(n); x.push(Xml::new(n).text(str(&doc["props"], k))); }
    }
    if let (Some(m), Some(e)) = (doc["props"]["modified"].as_str(), x.get_mut("dcterms:modified")) { e.children = vec![Node::Text(m.into())]; }
    if x != before { p.set_xml(&part, &x); }
}
