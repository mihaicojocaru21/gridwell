//! .docx to the document the window edits.
//!
//! {body, sect, styles, defaults, nums, hf: {part: blocks}, fn, en: {id: blocks}, comments, wraps, bg, settings, theme, props}
//! Blocks: {t:'p', pp, raw, at (attributes), c: [inlines], sect, w}, {t:'t', tp, raw, grid, rows:[{rp, raw, cells:[{cp, raw, c: blocks}]}]}, {t:'x', xml, text}.
//! Inlines: {s: text, f}, or {k: 'img'|'chart'|'br'|'fld'|'note'|'x'|'wm', f}. `f` holds formatting plus where the text is: link, ins, del, cm (comments), w (wrappers).
use crate::{main_part, props::*, related};
use ooxml::{Package, Rel, Xml};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub(crate) struct Reader<'a> {
    p: &'a Package,
    pub theme: Theme,
    pub part: &'a str,
    pub rels: Vec<Rel>,
    pub wraps: &'a mut Map<String, Value>,
    /// Comments whose range is open here, and all that had one.
    active: Vec<String>,
    seen: Vec<String>,
    /// Markers between blocks, waiting for a paragraph to sit in.
    loose: Vec<Value>,
    /// The text of the text boxes met so far, by the id their shape has. None where they are kept as they are.
    pub boxes: Option<Map<String, Value>>,
}

pub(crate) fn xml_text(x: &Xml) -> String { String::from_utf8_lossy(&x.to_bytes()).split_once("?>").map_or(String::new(), |s| s.1.to_string()) }
/// A copy without its element children, apart from the ones named.
fn shell(x: &Xml, keep: &[&str]) -> Xml { let mut e = Xml::new(&x.name); e.attrs = x.attrs.clone(); for c in x.elements() { if keep.contains(&c.name.as_str()) { e.push(c.clone()); } } e }
const WRAPS: &[&str] = &["w:sdt", "w:smartTag", "w:customXml", "w:fldSimple", "w:dir", "w:bdo"];
const DROPPED: &[&str] = &["w:proofErr", "w:moveFromRangeStart", "w:moveFromRangeEnd", "w:moveToRangeStart", "w:moveToRangeEnd"];
fn shown(x: &Xml) -> String {
    // Text of an element, taking only one branch of alternatives.
    match x.name.as_str() {
        "w:t" | "m:t" | "a:t" => x.content(),
        "mc:Fallback" | "w:instrText" | "w:pPr" | "w:rPr" => String::new(),
        "w:p" | "a:p" => x.elements().map(shown).collect::<String>() + "\n",
        _ => x.elements().map(shown).collect(),
    }
}
fn deep<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { x.elements().find_map(|e| if e.name == name { Some(e) } else { deep(e, name) }) }
fn emu(s: Option<&str>) -> f64 { num(s).unwrap_or(0.0) / 12700.0 }

impl<'a> Reader<'a> {
    pub fn new(p: &'a Package, part: &'a str, theme: &Theme, wraps: &'a mut Map<String, Value>) -> Reader<'a> {
        Reader { p, theme: theme.clone(), part, rels: p.rels(part), wraps, active: vec![], seen: vec![], loose: vec![], boxes: None }
    }
    fn wrap(&mut self, x: &Xml) -> Value {
        let id = format!("w{}", self.wraps.len() + 1);
        self.wraps.insert(id.clone(), xml_text(&shell(x, &["w:sdtPr", "w:sdtEndPr", "w:smartTagPr", "w:customXmlPr", "w:fldData"])).into());
        id.into()
    }
    /// The parts of a wrapper that hold content.
    fn inside(x: &'_ Xml) -> &'_ Xml { if x.name == "w:sdt" { x.get("w:sdtContent").unwrap_or(x) } else { x } }

    pub fn blocks(&mut self, x: &Xml) -> Vec<Value> {
        let mut out = vec![];
        self.blocks_in(x, &[], &mut out);
        let loose = std::mem::take(&mut self.loose);
        if !loose.is_empty() {
            match out.iter_mut().rev().find(|b| b["t"] == "p") {
                Some(p) => if let Some(c) = p["c"].as_array_mut() { c.extend(loose) },
                None => out.push(json!({ "t": "p", "pp": {}, "c": loose })),
            }
        }
        out
    }
    fn blocks_in(&mut self, x: &Xml, path: &[Value], out: &mut Vec<Value>) {
        for e in x.elements() {
            let mut b = match e.name.as_str() {
                "w:p" => self.paragraph(e),
                "w:tbl" => self.table(e),
                "w:sectPr" | "w:tcPr" | "w:sdtPr" | "w:sdtEndPr" | "w:customXmlPr" | "w:smartTagPr" => continue,
                n if DROPPED.contains(&n) => continue,
                "w:sdt" | "w:customXml" => {
                    let id = self.wrap(e);
                    let mut p = path.to_vec();
                    p.push(id);
                    let n = out.len();
                    self.blocks_in(Self::inside(e), &p, out);
                    if out.len() > n { continue; }
                    json!({ "t": "x", "xml": xml_text(e), "text": "" })
                }
                n if n.starts_with("w:bookmark") || n.starts_with("w:comment") || n.starts_with("w:perm") || n.contains("Range") => { let mut v = vec![]; self.inline(e, &Props::new(), &mut v); self.loose.extend(v); continue }
                _ => json!({ "t": "x", "xml": xml_text(e), "text": shown(e).trim() }),
            };
            if !path.is_empty() { b["w"] = path.into(); }
            out.push(b);
        }
    }
    pub fn paragraph(&mut self, x: &Xml) -> Value {
        let mut c = std::mem::take(&mut self.loose);
        let mut p = json!({ "t": "p", "pp": {} });
        if let Some(e) = x.get("w:pPr") {
            p["pp"] = read_ppr(e).into();
            if let Some(m) = e.get("w:rPr") { let f = read_rpr(m, &self.theme); if !f.is_empty() { p["m"] = f.into(); } }
            if let Some(s) = e.get("w:sectPr") { p["sect"] = self.section(s); }
            let mut raw = e.clone();
            raw.remove("w:sectPr");
            if !raw.children.is_empty() { p["raw"] = xml_text(&raw).into(); }
        }
        if !x.attrs.is_empty() { p["at"] = x.attrs.iter().map(|(k, v)| json!([k, v])).collect(); }
        self.inlines(x, &Props::new(), &mut c);
        p["c"] = c.into();
        p
    }
    pub fn section(&self, x: &Xml) -> Value {
        let mut s = read_sect(x);
        for (key, name) in [("hdr", "w:headerReference"), ("ftr", "w:footerReference")] {
            let m: Map<String, Value> = x.all(name).filter_map(|e| Some((e.attr("w:type").unwrap_or("default").to_string(), self.target(e.attr("r:id")?)?.into()))).collect();
            if !m.is_empty() { s.insert(key.into(), m.into()); }
        }
        s.insert("raw".into(), xml_text(x).into());
        s.into()
    }
    fn target(&self, id: &str) -> Option<String> { self.rels.iter().find(|r| r.id == id).map(|r| r.target.clone()) }

    fn inlines(&mut self, x: &Xml, base: &Props, out: &mut Vec<Value>) {
        let kids: Vec<&Xml> = x.elements().collect();
        let mut i = 0;
        while i < kids.len() {
            if let Some((v, n)) = self.field(&kids[i..], base) { push(out, v); i += n; continue; }
            self.inline(kids[i], base, out);
            i += 1;
        }
    }
    fn inline(&mut self, e: &Xml, base: &Props, out: &mut Vec<Value>) {
        match e.name.as_str() {
            "w:r" => self.run(e, base, out),
            "w:pPr" | "w:sdtPr" | "w:sdtEndPr" | "w:customXmlPr" | "w:smartTagPr" | "w:fldData" => {}
            n if DROPPED.contains(&n) => {}
            "w:hyperlink" => {
                let href = e.attr("r:id").and_then(|i| self.target(i)).unwrap_or_default() + &e.attr("w:anchor").map_or(String::new(), |a| format!("#{a}"));
                let mut f = base.clone();
                f.insert("link".into(), json!({ "to": href, "tip": e.attr("w:tooltip").unwrap_or(""), "raw": xml_text(&shell(e, &[])) }));
                self.inlines(e, &f, out);
            }
            "w:ins" | "w:del" | "w:moveFrom" | "w:moveTo" => {
                let mut f = base.clone();
                f.insert(if matches!(e.name.as_str(), "w:ins" | "w:moveTo") { "ins" } else { "del" }.into(), author(e));
                self.inlines(e, &f, out);
            }
            "w:fldSimple" if !e.attr("w:instr").unwrap_or("").trim().starts_with("TOC") && e.elements().all(|r| r.name == "w:r" && r.elements().all(|t| matches!(t.name.as_str(), "w:rPr" | "w:t"))) => {
                let mut f = base.clone();
                if let Some(p) = e.at("w:r/w:rPr") { self.format(p, &mut f); }
                push(out, json!({ "k": "fld", "instr": e.attr("w:instr").unwrap_or("").trim(), "text": shown(e), "raw": xml_text(e), "f": f }));
            }
            n if WRAPS.contains(&n) => {
                let id = self.wrap(e);
                let mut f = base.clone();
                let mut path = f.get("w").and_then(|w| w.as_array().cloned()).unwrap_or_default();
                path.push(id);
                f.insert("w".into(), path.into());
                let n = out.len();
                self.inlines(Self::inside(e), &f, out);
                if out.len() == n { push(out, json!({ "k": "x", "v": 0, "xml": xml_text(e), "f": base })); }
            }
            "w:commentRangeStart" => if let Some(id) = e.attr("w:id") { self.active.push(id.into()); self.seen.push(id.into()); },
            "w:commentRangeEnd" => if let Some(id) = e.attr("w:id") { self.active.retain(|a| a != id); },
            _ => {
                let t = if e.name.starts_with("m:") || !shown(e).is_empty() { shown(e) } else { String::new() };
                let mut v = json!({ "k": "x", "v": i32::from(!t.is_empty()), "xml": xml_text(e), "f": base });
                if !t.is_empty() { v["text"] = t.trim().into(); }
                if e.name.starts_with("m:") { v["math"] = true.into(); }
                if e.name == "w:bookmarkStart" { v["bm"] = e.attr("w:name").unwrap_or("").into(); }
                self.foreign(e, &mut v);
                push(out, v);
            }
        }
    }
    /// Notes which part's relationships some kept XML points into, so it can be moved elsewhere.
    fn foreign(&self, e: &Xml, v: &mut Value) { if has_rel(e) { v["part"] = self.part.into(); } }

    /// Fills `f` with a run's formatting. What has no key of its own stays in `raw`.
    fn format(&self, p: &Xml, f: &mut Props) {
        f.extend(read_rpr(p, &self.theme));
        // Leaving out raw XML that the keys fully describe keeps the document small and lets equal runs join.
        let again = write_rpr(None, &read_rpr(p, &self.theme), &self.theme);
        if again.as_ref() != Some(p) && !p.children.is_empty() { f.insert("raw".into(), xml_text(p).into()); }
    }
    fn run(&mut self, x: &Xml, base: &Props, out: &mut Vec<Value>) {
        let mut f = base.clone();
        if let Some(p) = x.get("w:rPr") { self.format(p, &mut f); }
        if !self.active.is_empty() { f.insert("cm".into(), self.active.clone().into()); }
        for e in x.elements() {
            let v = match e.name.as_str() {
                "w:rPr" | "w:lastRenderedPageBreak" => continue,
                "w:t" | "w:delText" => json!({ "s": e.content(), "f": f }),
                "w:tab" => json!({ "s": "\t", "f": f }),
                "w:cr" => json!({ "s": "\n", "f": f }),
                "w:br" => match e.attr("w:type") { Some(t @ ("page" | "column")) => json!({ "k": "br", "v": t, "f": f }), _ => json!({ "s": "\n", "f": f }) },
                "w:noBreakHyphen" => json!({ "s": "\u{2011}", "f": f }),
                "w:softHyphen" => json!({ "s": "\u{ad}", "f": f }),
                "w:footnoteReference" | "w:endnoteReference" => json!({ "k": "note", "v": if e.name == "w:footnoteReference" { "fn" } else { "en" }, "id": e.attr("w:id").unwrap_or("0"), "raw": xml_text(e), "f": f }),
                "w:commentReference" => {
                    let id = e.attr("w:id").unwrap_or("").to_string();
                    self.wraps.insert(format!("ref{id}"), xml_text(x).into());
                    if self.seen.contains(&id) { continue; }
                    json!({ "k": "x", "v": 0, "cref": id, "xml": "", "f": f })
                }
                "w:drawing" | "mc:AlternateContent" if self.boxes.is_some() && crate::shapes::read(e, &self.theme).is_some() => self.shape(e, &f),
                "w:drawing" => self.drawing(e, &f),
                "w:pict" => self.pict(e, &f),
                "w:sym" => {
                    let c = e.attr("w:char").and_then(|c| u32::from_str_radix(c, 16).ok()).and_then(char::from_u32).unwrap_or(' ');
                    json!({ "k": "x", "v": 1, "r": 1, "text": c.to_string(), "font": e.attr("w:font"), "xml": xml_text(e), "f": f })
                }
                n => {
                    let mut v = json!({ "k": "x", "v": 0, "r": 1, "xml": xml_text(e), "f": f });
                    if n == "w:ptab" { v["v"] = 1.into(); v["text"] = "\t".into(); }
                    if matches!(n, "mc:AlternateContent" | "w:object") {
                        v["v"] = 1.into();
                        v["text"] = shown(e).trim().into();
                        if let Some(s) = deep(e, "wp:extent") { v["w"] = emu(s.attr("cx")).into(); v["h"] = emu(s.attr("cy")).into(); }
                        else if let Some((w, h)) = deep(e, "v:shape").and_then(|s| s.attr("style")).and_then(vml_size) { v["w"] = w.into(); v["h"] = h.into(); }
                        if let Some(c) = deep(e, "wps:spPr").and_then(|s| s.at("a:solidFill/a:srgbClr")).and_then(|c| c.attr("val")).and_then(hex) { v["fill"] = c.into(); }
                        if let Some(a) = deep(e, "wp:anchor") { v["float"] = true.into(); place_of(a, &mut v); }
                        if let Some(b) = deep(e, "v:imagedata").and_then(|b| b.attr("r:id")).and_then(|i| self.target(i)) { v["src"] = b.into(); }
                        if n == "w:object" && v["text"] == "" { v["text"] = "Embedded object".into(); }
                    }
                    self.foreign(e, &mut v);
                    v
                }
            };
            push(out, v);
        }
    }
    fn shape(&mut self, e: &Xml, f: &Props) -> Value {
        let mut v = crate::shapes::read(e, &self.theme).unwrap_or_default();
        // The text is a story of its own, like a footnote. Boxes inside boxes are kept as they are.
        let mut all = self.boxes.take().unwrap_or_default();
        let (active, loose) = (std::mem::take(&mut self.active), std::mem::take(&mut self.loose));
        let mut c = crate::shapes::text(e).map(|t| self.blocks(t)).unwrap_or_default();
        (self.active, self.loose) = (active, loose);
        if c.is_empty() { c.push(json!({ "t": "p", "pp": {}, "c": [] })); }
        let id = format!("s{}", all.len() + 1);
        all.insert(id.clone(), c.into());
        self.boxes = Some(all);
        v["box"] = id.into(); v["raw"] = xml_text(e).into(); v["f"] = f.clone().into();
        v
    }
    fn drawing(&self, e: &Xml, f: &Props) -> Value {
        let Some(at) = e.elements().find(|a| matches!(a.name.as_str(), "wp:inline" | "wp:anchor")) else { return json!({ "k": "x", "v": 0, "r": 1, "xml": xml_text(e), "f": f }) };
        let size = at.get("wp:extent");
        let mut v = json!({ "k": "img", "w": emu(size.and_then(|s| s.attr("cx"))), "h": emu(size.and_then(|s| s.attr("cy"))), "f": f, "raw": xml_text(e) });
        if let Some(d) = at.get("wp:docPr") { v["alt"] = d.attr("descr").unwrap_or("").into(); }
        v["wrap"] = "inline".into();
        if at.name == "wp:anchor" { place_of(at, &mut v); }
        let pic = at.at("a:graphic/a:graphicData/pic:pic");
        match pic.and_then(|p| p.at("pic:blipFill/a:blip")).and_then(|b| b.attr("r:embed")).and_then(|i| self.target(i)) {
            Some(src) => {
                v["src"] = src.into();
                if let Some(p) = pic.and_then(|p| p.get("pic:spPr")) {
                    if let Some(r) = p.get("a:xfrm").and_then(|x| num(x.attr("rot"))) { v["rot"] = (r / 60000.0).into(); }
                    for (k, n) in [("fh", "flipH"), ("fv", "flipV")] { if p.get("a:xfrm").is_some_and(|x| matches!(x.attr(n), Some("1" | "true"))) { v[k] = true.into(); } }
                    if let Some(l) = p.get("a:ln").filter(|l| l.get("a:noFill").is_none()) {
                        if let Some(c) = l.at("a:solidFill/a:srgbClr").and_then(|c| c.attr("val")).and_then(hex) { v["bc"] = c.into(); v["bw"] = emu(l.attr("w").or(Some("9525"))).into(); }
                    }
                }
                if let Some(b) = pic.and_then(|p| p.at("pic:blipFill/a:blip")) {
                    let pc = |e: &Xml, n: &str| num(e.attr(n)).unwrap_or(0.0) / 1000.0;
                    if let Some(l) = b.get("a:lum") { for (k, n) in [("lb", "bright"), ("lc", "contrast")] { if pc(l, n) != 0.0 { v[k] = pc(l, n).into(); } } }
                    if b.get("a:grayscl").is_some() { v["tone"] = "gray".into(); } else if b.get("a:biLevel").is_some() { v["tone"] = "bw".into(); }
                    if let Some(a) = b.get("a:alphaModFix") { v["fade"] = (100.0 - num(a.attr("amt")).unwrap_or(100000.0) / 1000.0).into(); }
                }
                if let Some(r) = pic.and_then(|p| p.at("pic:blipFill/a:srcRect")) { let g = |k| num(r.attr(k)).unwrap_or(0.0) / 1000.0; let c = [g("t"), g("r"), g("b"), g("l")]; if c.iter().any(|v| *v != 0.0) { v["crop"] = c.to_vec().into(); } }
            }
            None => {
                let id = at.at("a:graphic/a:graphicData").filter(|g| g.attr("uri") == Some(crate::chart::URI)).and_then(|g| g.get("c:chart")).and_then(|c| c.attr("r:id"));
                if let Some(c) = id.and_then(|i| self.target(i)).and_then(|n| crate::chart::read(self.p, &n, &self.theme)) { v["k"] = "chart".into(); v["chart"] = c; self.foreign(e, &mut v); return v; }
                v["k"] = "x".into(); v["v"] = 1.into(); v["r"] = 1.into(); v["xml"] = v["raw"].take();
                let uri = at.at("a:graphic/a:graphicData").and_then(|g| g.attr("uri")).unwrap_or("");
                let t = shown(e);
                v["text"] = if !t.trim().is_empty() { t.trim().into() } else if uri.ends_with("/chart") { "Chart".into() } else if uri.ends_with("/diagram") { "SmartArt".into() } else { "Drawing".into() };
                if at.name == "wp:anchor" { v["float"] = true.into(); }
                self.foreign(e, &mut v);
            }
        }
        v
    }
    fn pict(&self, e: &Xml, f: &Props) -> Value {
        if let Some(s) = deep(e, "v:shape") {
            if s.attr("id").is_some_and(|i| i.contains("WaterMark")) {
                if let Some(t) = s.get("v:textpath") {
                    let slant = s.attr("style").is_some_and(|s| s.contains("rotation"));
                    return json!({ "k": "wm", "text": t.attr("string").unwrap_or(""), "color": s.attr("fillcolor").unwrap_or("silver"), "slant": slant, "raw": xml_text(e), "f": f });
                }
            }
        }
        let mut v = json!({ "k": "x", "v": 1, "r": 1, "xml": xml_text(e), "text": shown(e).trim(), "f": f });
        if let Some((w, h)) = deep(e, "v:shape").or(deep(e, "v:rect")).and_then(|s| s.attr("style")).and_then(vml_size) { v["w"] = w.into(); v["h"] = h.into(); }
        if deep(e, "v:rect").is_some_and(|r| r.attr("o:hr").is_some()) { v["hr"] = true.into(); }
        if let Some(b) = deep(e, "v:imagedata").and_then(|b| b.attr("r:id")).and_then(|i| self.target(i)) { v["src"] = b.into(); }
        if e.children.is_empty() { v["v"] = 0.into(); }
        self.foreign(e, &mut v);
        v
    }
    /// A complex field that lies within these siblings and shows nothing but text becomes one item.
    fn field(&mut self, kids: &[&Xml], base: &Props) -> Option<(Value, usize)> {
        let kind = |e: &Xml| e.attr("w:fldCharType").unwrap_or("").to_string();
        if kids[0].name != "w:r" || kids[0].elements().find(|e| e.name != "w:rPr").is_none_or(|e| e.name != "w:fldChar" || kind(e) != "begin") { return None; }
        let (mut depth, mut result, mut instr, mut text, mut f) = (0, false, String::new(), String::new(), None);
        for (i, r) in kids.iter().enumerate() {
            if DROPPED.contains(&r.name.as_str()) { continue; }
            if r.name != "w:r" { return None; }
            for e in r.elements() {
                match e.name.as_str() {
                    "w:rPr" | "w:lastRenderedPageBreak" => {}
                    "w:fldChar" => match kind(e).as_str() {
                        "begin" => { if e.get("w:ffData").is_some() { return None; } depth += 1 }
                        "separate" => if depth == 1 { result = true },
                        _ => depth -= 1,
                    },
                    "w:instrText" => if depth == 1 { instr += &e.content() },
                    "w:t" => { if depth == 0 || !result && depth == 1 { return None; } if result && depth == 1 { text += &e.content(); f.get_or_insert(*r); } }
                    // The pattern of an address block has its line breaks between the pieces of the instruction.
                    "w:br" | "w:cr" if depth == 1 && !result => instr.push('\n'),
                    "w:tab" | "w:noBreakHyphen" if result => return None,
                    _ => return None,
                }
            }
            if depth == 0 {
                if matches!(instr.split_whitespace().next(), Some("HYPERLINK" | "TOC" | "INCLUDEPICTURE" | "FORMTEXT") | None) { return None; }
                let mut p = base.clone();
                if let Some(x) = f.unwrap_or(kids[0]).get("w:rPr") { self.format(x, &mut p); }
                if !self.active.is_empty() { p.insert("cm".into(), self.active.clone().into()); }
                let raw: String = kids[..=i].iter().map(|r| xml_text(r)).collect();
                return Some((json!({ "k": "fld", "instr": instr.trim(), "text": text, "raw": raw, "f": p }), i + 1));
            }
        }
        None
    }

    fn table(&mut self, x: &Xml) -> Value {
        let mut t = json!({ "t": "t", "tp": x.get("w:tblPr").map(read_tblpr).unwrap_or_default() });
        if let Some(p) = x.get("w:tblPr") { t["raw"] = xml_text(p).into(); }
        t["grid"] = x.get("w:tblGrid").map(|g| g.all("w:gridCol").map(|c| json!(num(c.attr("w:w")).unwrap_or(0.0) / 20.0)).collect::<Vec<_>>()).unwrap_or_default().into();
        let mut rows = vec![];
        self.rows(x, &[], &mut rows);
        t["rows"] = rows.into();
        t
    }
    fn rows(&mut self, x: &Xml, path: &[Value], out: &mut Vec<Value>) {
        for e in x.elements() {
            match e.name.as_str() {
                "w:tr" => {
                    let mut r = json!({ "rp": e.get("w:trPr").map(read_trpr).unwrap_or_default(), "cells": [] });
                    if let Some(p) = e.get("w:trPr") { r["raw"] = xml_text(p).into(); }
                    if let Some(p) = e.get("w:tblPrEx") { r["ex"] = xml_text(p).into(); }
                    if !e.attrs.is_empty() { r["at"] = e.attrs.iter().map(|(k, v)| json!([k, v])).collect(); }
                    let mut cells = vec![];
                    self.cells(e, &[], &mut cells);
                    r["cells"] = cells.into();
                    if !path.is_empty() { r["w"] = path.into(); }
                    out.push(r);
                }
                "w:sdt" | "w:customXml" => { let mut p = path.to_vec(); p.push(self.wrap(e)); self.rows(Self::inside(e), &p, out) }
                n if n.starts_with("w:bookmark") || n.starts_with("w:comment") => { let mut v = vec![]; self.inline(e, &Props::new(), &mut v); self.loose.extend(v) }
                _ => {}
            }
        }
    }
    fn cells(&mut self, x: &Xml, path: &[Value], out: &mut Vec<Value>) {
        for e in x.elements() {
            match e.name.as_str() {
                "w:tc" => {
                    let mut c = json!({ "cp": e.get("w:tcPr").map(read_tcpr).unwrap_or_default() });
                    if let Some(p) = e.get("w:tcPr") { c["raw"] = xml_text(p).into(); }
                    let mut b = vec![];
                    self.blocks_in(e, &[], &mut b);
                    if b.is_empty() { b.push(json!({ "t": "p", "pp": {}, "c": [] })); }
                    c["c"] = b.into();
                    if !path.is_empty() { c["w"] = path.into(); }
                    out.push(c);
                }
                "w:sdt" | "w:customXml" => { let mut p = path.to_vec(); p.push(self.wrap(e)); self.cells(Self::inside(e), &p, out) }
                n if n.starts_with("w:bookmark") || n.starts_with("w:comment") => { let mut v = vec![]; self.inline(e, &Props::new(), &mut v); self.loose.extend(v) }
                _ => {}
            }
        }
    }
}
pub(crate) fn has_rel(e: &Xml) -> bool { e.attrs.iter().any(|(k, _)| k.starts_with("r:")) || e.elements().any(has_rel) }
/// Where a floating object sits.
pub(crate) fn place_of(a: &Xml, v: &mut Value) {
    let align = a.at("wp:positionH/wp:align").map(Xml::content).unwrap_or_default();
    let x = a.at("wp:positionH/wp:posOffset").map(|o| emu(Some(&o.content()))).unwrap_or(0.0);
    let y = a.at("wp:positionV/wp:posOffset").map(|o| emu(Some(&o.content()))).unwrap_or(0.0);
    let from = |n: &str| a.get(n).and_then(|p| p.attr("relativeFrom")).unwrap_or("column").to_string();
    let none = a.get("wp:wrapNone").is_some();
    v["wrap"] = if none { if a.attr("behindDoc") == Some("1") { "behind" } else { "front" } }
        else if a.get("wp:wrapTopAndBottom").is_some() || align == "center" { "center" }
        else if align == "right" || align == "outside" || align.is_empty() && x > 200.0 { "right" } else { "left" }.into();
    if let Some(z) = num(a.attr("relativeHeight")) { v["z"] = z.into(); }
    v["x"] = x.into(); v["y"] = y.into(); v["hf"] = from("wp:positionH").into(); v["vf"] = from("wp:positionV").into();
    if !align.is_empty() { v["ha"] = align.into(); }
}
fn vml_size(style: &str) -> Option<(f64, f64)> {
    let get = |k: &str| style.split(';').find_map(|s| s.trim().strip_prefix(k)?.strip_prefix(':').map(str::trim)).and_then(|s| num(Some(s))).map(|v| if style.contains("pt") || style.contains("in") { v / 20.0 } else { v * 0.75 });
    Some((get("width")?, get("height")?))
}
/// Adds an inline, joining text with the same formatting.
fn push(out: &mut Vec<Value>, v: Value) {
    if let (Some(s), Some(last)) = (v.get("s").and_then(|s| s.as_str()), out.last_mut()) {
        if s.is_empty() { return; }
        if last.get("s").is_some() && last["f"] == v["f"] { if let Some(Value::String(t)) = last.get_mut("s") { t.push_str(s); return; } }
    }
    if v.get("s").is_some_and(|s| s == "") { return; }
    out.push(v);
}

pub(crate) fn theme(p: &Package, main: &str) -> Theme {
    let Some(x) = related(p, main, "/theme").and_then(|t| p.xml(&t)).and_then(Result::ok) else { return Theme::default() };
    let font = |k: &str| x.at(&format!("a:themeElements/a:fontScheme/{k}/a:latin")).and_then(|l| l.attr("typeface")).unwrap_or("").to_string();
    let color = |n: &str| x.at(&format!("a:themeElements/a:clrScheme/a:{n}")).and_then(|c| c.elements().next()).and_then(|c| c.attr("lastClr").or(c.attr("val"))).and_then(hex).unwrap_or("#000000".into());
    Theme { major: font("a:majorFont"), minor: font("a:minorFont"), colors: ["lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6"].map(color).to_vec() }
}

fn styles(p: &Package, main: &str, t: &Theme) -> (Value, Value) {
    let mut defaults = json!({ "pp": {}, "rp": {} });
    let Some(x) = related(p, main, "/styles").and_then(|s| p.xml(&s)).and_then(Result::ok) else { return (json!([]), defaults) };
    if let Some(e) = x.at("w:docDefaults/w:pPrDefault/w:pPr") { defaults["pp"] = read_ppr(e).into(); }
    if let Some(e) = x.at("w:docDefaults/w:rPrDefault/w:rPr") { defaults["rp"] = read_rpr(e, t).into(); }
    let list = x.all("w:style").map(|s| {
        let v = |n: &str| s.get(n).and_then(|e| e.attr("w:val"));
        let kind = match s.attr("w:type") { Some("character") => "c", Some("table") => "t", Some("numbering") => "n", _ => "p" };
        let mut o = json!({ "id": s.attr("w:styleId").unwrap_or(""), "name": v("w:name").unwrap_or(""), "type": kind, "pp": s.get("w:pPr").map(read_ppr).unwrap_or_default(), "rp": s.get("w:rPr").map(|r| read_rpr(r, t)).unwrap_or_default() });
        for (k, n) in [("based", "w:basedOn"), ("next", "w:next"), ("link", "w:link")] { if let Some(v) = v(n) { o[k] = v.into(); } }
        if matches!(s.attr("w:default"), Some("1" | "true" | "on")) { o["def"] = true.into(); }
        if s.get("w:qFormat").is_some() { o["quick"] = true.into(); }
        if matches!(s.attr("w:customStyle"), Some("1" | "true" | "on")) { o["custom"] = true.into(); }
        if s.get("w:semiHidden").is_some() { o["hidden"] = true.into(); }
        if kind == "t" { o["tbl"] = read_table_style(s, t); }
        o
    }).collect::<Vec<_>>();
    (list.into(), defaults)
}
fn level(l: &Xml, t: &Theme) -> Value {
    let v = |n: &str| l.get(n).and_then(|e| e.attr("w:val"));
    let pp = l.get("w:pPr").map(read_ppr).unwrap_or_default();
    let mut o = json!({ "fmt": v("w:numFmt").unwrap_or("decimal"), "text": v("w:lvlText").unwrap_or(""), "start": num(v("w:start")).unwrap_or(1.0) as i64, "pp": pp, "rp": l.get("w:rPr").map(|r| read_rpr(r, t)).unwrap_or_default() });
    for (k, n) in [("suff", "w:suff"), ("jc", "w:lvlJc"), ("ps", "w:pStyle")] { if let Some(v) = v(n) { o[k] = v.into(); } }
    if l.get("w:isLgl").is_some() { o["lgl"] = true.into(); }
    if let Some(r) = num(v("w:lvlRestart")) { o["restart"] = (r as i64).into(); }
    o
}
fn numbering(p: &Package, main: &str, t: &Theme) -> Value {
    let Some(x) = related(p, main, "/numbering").and_then(|s| p.xml(&s)).and_then(Result::ok) else { return json!({}) };
    let lv = |e: &Xml| num(e.attr("w:ilvl")).unwrap_or(0.0).clamp(0.0, 8.0) as usize;
    let abs: BTreeMap<&str, &Xml> = x.all("w:abstractNum").filter_map(|a| Some((a.attr("w:abstractNumId")?, a))).collect();
    // A list may borrow its levels from a list style, which names the list that has them.
    let owner = |a: &'_ Xml| -> Option<String> { let s = a.get("w:numStyleLink")?.attr("w:val")?; x.all("w:abstractNum").find(|b| b.get("w:styleLink").and_then(|l| l.attr("w:val")) == Some(s))?.attr("w:abstractNumId").map(String::from) };
    let mut out = Map::new();
    for n in x.all("w:num") {
        let (Some(id), Some(aid)) = (n.attr("w:numId"), n.get("w:abstractNumId").and_then(|a| a.attr("w:val"))) else { continue };
        let mut levels = vec![Value::Null; 9];
        let Some(a) = abs.get(aid) else { continue };
        let a = owner(a).and_then(|o| abs.get(o.as_str()).copied()).unwrap_or(a);
        for l in a.all("w:lvl") { levels[lv(l)] = level(l, t); }
        let mut over = Map::new();
        for o in n.all("w:lvlOverride") {
            if let Some(l) = o.get("w:lvl") { levels[lv(o)] = level(l, t); }
            if let Some(s) = o.get("w:startOverride").and_then(|s| num(s.attr("w:val"))) { over.insert(lv(o).to_string(), json!(s as i64)); }
        }
        out.insert(id.into(), json!({ "abs": aid, "levels": levels, "over": over }));
    }
    out.into()
}

/// Reads a document. Fails with a sentence for the user when it is not one.
pub fn read(p: &Package) -> Result<Value, String> {
    let main = main_part(p)?;
    let x = p.xml(&main).ok_or("This file does not contain a Word document.")??;
    let body = x.get("w:body").ok_or("This file does not contain a Word document that Pagewell can read.")?;
    let t = theme(p, &main);
    let mut wraps = Map::new();
    let mut r = Reader::new(p, &main, &t, &mut wraps);
    r.boxes = Some(Map::new());
    let blocks = r.blocks(body);
    let sect = body.get("w:sectPr").map_or_else(|| json!({}), |s| r.section(s));
    let boxes = r.boxes.take();
    let mut hf = Map::new();
    let mut settings = json!({ "tab": 36 });
    if let Some(Ok(s)) = related(p, &main, "/settings").and_then(|s| p.xml(&s)) {
        let on = |n: &str| s.get(n).is_some_and(|e| !matches!(e.attr("w:val"), Some("0" | "false" | "off")));
        settings = json!({ "tab": s.get("w:defaultTabStop").and_then(|e| num(e.attr("w:val"))).filter(|v| *v > 0.0).unwrap_or(720.0) / 20.0, "evenOdd": on("w:evenAndOddHeaders"), "track": on("w:trackRevisions"), "hyph": on("w:autoHyphenation") });
        if let Some(e) = s.get("w:documentProtection").filter(|e| matches!(e.attr("w:enforcement"), Some("1" | "true" | "on"))) { settings["protect"] = Value::Object(e.attrs.iter().map(|(k, v)| (k.trim_start_matches("w:").to_string(), v.as_str().into())).collect()); }
    }
    for rel in p.rels(&main).iter().filter(|r| !r.external && (r.kind.ends_with("/header") || r.kind.ends_with("/footer"))) {
        if let Some(h) = p.xml(&rel.target) { hf.insert(rel.target.clone(), Reader::new(p, &rel.target, &t, &mut wraps).blocks(&h?).into()); }
    }
    let mut notes = |kind: &str, tag: &str| -> Result<Value, String> {
        let mut m = Map::new();
        if let Some(part) = related(p, &main, kind) {
            if let Some(n) = p.xml(&part) {
                for e in n?.all(tag).filter(|e| e.attr("w:type").is_none_or(|t| t == "normal")) { m.insert(e.attr("w:id").unwrap_or("").into(), Reader::new(p, &part, &t, &mut wraps).blocks(e).into()); }
            }
        }
        Ok(m.into())
    };
    let (foot, end) = (notes("/footnotes", "w:footnote")?, notes("/endnotes", "w:endnote")?);
    let mut comments = vec![];
    if let Some(Ok(c)) = related(p, &main, "/comments").and_then(|c| p.xml(&c)) {
        let ex = related(p, &main, "/commentsExtended").and_then(|c| p.xml(&c)).and_then(Result::ok);
        let mut by_para = BTreeMap::new();
        for e in c.all("w:comment") {
            let id = e.attr("w:id").unwrap_or("").to_string();
            let para = e.all("w:p").last().and_then(|p| p.attr("w14:paraId")).unwrap_or("").to_string();
            if !para.is_empty() { by_para.insert(para.clone(), id.clone()); }
            comments.push(json!({ "id": id, "a": e.attr("w:author").unwrap_or(""), "i": e.attr("w:initials").unwrap_or(""), "d": e.attr("w:date").unwrap_or(""), "text": shown(e).trim_end(), "para": para }));
        }
        for c in &mut comments {
            let Some(e) = ex.as_ref().and_then(|x| x.elements().find(|e| c["para"].as_str().is_some_and(|p| !p.is_empty() && e.attr("w15:paraId") == Some(p)))) else { continue };
            if matches!(e.attr("w15:done"), Some("1" | "true")) { c["done"] = true.into(); }
            if let Some(id) = e.attr("w15:paraIdParent").and_then(|p| by_para.get(p)) { c["parent"] = id.clone().into(); }
        }
    }
    let mut props = json!({ "title": "", "author": "" });
    if let Some(Ok(c)) = p.rels("").iter().find(|r| r.kind.ends_with("/core-properties")).and_then(|r| p.xml(&r.target)) {
        for (k, n) in [("title", "dc:title"), ("author", "dc:creator"), ("subject", "dc:subject"), ("keywords", "cp:keywords")] { if let Some(e) = c.get(n) { props[k] = e.content().into(); } }
    }
    let (list, defaults) = styles(p, &main, &t);
    let bg = x.get("w:background").and_then(|b| b.attr("w:color")).and_then(hex);
    Ok(json!({ "body": blocks, "sect": sect, "styles": list, "defaults": defaults, "nums": numbering(p, &main, &t), "hf": hf, "fn": foot, "en": end, "box": boxes, "comments": comments, "wraps": wraps,
        "bg": bg, "settings": settings, "theme": { "major": t.major, "minor": t.minor, "colors": t.colors }, "props": props, "cites": crate::cites::read(p) }))
}
