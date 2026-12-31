//! Formatting properties: WordprocessingML elements to short JSON keys and back. Lengths are points.
use ooxml::{Node, Xml};
use serde_json::{json, Map, Value};

pub type Props = Map<String, Value>;

const RPR: &[&str] = &["w:ins", "w:del", "w:moveFrom", "w:moveTo", "w:rStyle", "w:rFonts", "w:b", "w:bCs", "w:i", "w:iCs", "w:caps", "w:smallCaps", "w:strike", "w:dstrike", "w:outline", "w:shadow", "w:emboss", "w:imprint", "w:noProof", "w:snapToGrid", "w:vanish", "w:webHidden", "w:color", "w:spacing", "w:w", "w:kern", "w:position", "w:sz", "w:szCs", "w:highlight", "w:u", "w:effect", "w:bdr", "w:shd", "w:fitText", "w:vertAlign", "w:rtl", "w:cs", "w:em", "w:lang", "w:eastAsianLayout", "w:specVanish", "w:oMath"];
const PPR: &[&str] = &["w:pStyle", "w:keepNext", "w:keepLines", "w:pageBreakBefore", "w:framePr", "w:widowControl", "w:numPr", "w:suppressLineNumbers", "w:pBdr", "w:shd", "w:tabs", "w:suppressAutoHyphens", "w:kinsoku", "w:wordWrap", "w:overflowPunct", "w:topLinePunct", "w:autoSpaceDE", "w:autoSpaceDN", "w:bidi", "w:adjustRightInd", "w:snapToGrid", "w:spacing", "w:ind", "w:contextualSpacing", "w:mirrorIndents", "w:suppressOverlap", "w:jc", "w:textDirection", "w:textAlignment", "w:textboxTightWrap", "w:outlineLvl", "w:divId", "w:cnfStyle", "w:rPr", "w:sectPr", "w:pPrChange"];
const TBLPR: &[&str] = &["w:tblStyle", "w:tblpPr", "w:tblOverlap", "w:bidiVisual", "w:tblStyleRowBandSize", "w:tblStyleColBandSize", "w:tblW", "w:jc", "w:tblCellSpacing", "w:tblInd", "w:tblBorders", "w:shd", "w:tblLayout", "w:tblCellMar", "w:tblLook", "w:tblCaption", "w:tblDescription", "w:tblPrChange"];
const TCPR: &[&str] = &["w:cnfStyle", "w:tcW", "w:gridSpan", "w:hMerge", "w:vMerge", "w:tcBorders", "w:shd", "w:noWrap", "w:tcMar", "w:textDirection", "w:tcFitText", "w:vAlign", "w:hideMark", "w:headers", "w:cellIns", "w:cellDel", "w:cellMerge", "w:tcPrChange"];
const SECT: &[&str] = &["w:headerReference", "w:footerReference", "w:footnotePr", "w:endnotePr", "w:type", "w:pgSz", "w:pgMar", "w:paperSrc", "w:pgBorders", "w:lnNumType", "w:pgNumType", "w:cols", "w:formProt", "w:vAlign", "w:noEndnote", "w:titlePg", "w:textDirection", "w:bidi", "w:rtlGutter", "w:docGrid", "w:printerSettings", "w:sectPrChange"];
pub const SETTINGS: &[&str] = &["w:writeProtection", "w:view", "w:zoom", "w:removePersonalInformation", "w:removeDateAndTime", "w:doNotDisplayPageBoundaries", "w:displayBackgroundShape", "w:printPostScriptOverText", "w:printFractionalCharacterWidth", "w:printFormsData", "w:embedTrueTypeFonts", "w:embedSystemFonts", "w:saveSubsetFonts", "w:saveFormsData", "w:mirrorMargins", "w:alignBordersAndEdges", "w:bordersDoNotSurroundHeader", "w:bordersDoNotSurroundFooter", "w:gutterAtTop", "w:hideSpellingErrors", "w:hideGrammaticalErrors", "w:activeWritingStyle", "w:proofState", "w:formsDesign", "w:attachedTemplate", "w:linkStyles", "w:stylePaneFormatFilter", "w:stylePaneSortMethod", "w:documentType", "w:mailMerge", "w:revisionView", "w:trackRevisions", "w:doNotTrackMoves", "w:doNotTrackFormatting", "w:documentProtection", "w:autoFormatOverride", "w:styleLockTheme", "w:styleLockQFSet", "w:defaultTabStop", "w:autoHyphenation", "w:consecutiveHyphenLimit", "w:hyphenationZone", "w:doNotHyphenateCaps", "w:showEnvelope", "w:summaryLength", "w:clickAndTypeStyle", "w:defaultTableStyle", "w:evenAndOddHeaders"];

/// Puts an element where the schema wants it, replacing one of the same name.
pub fn place(parent: &mut Xml, el: Xml, order: &[&str]) {
    parent.remove(&el.name);
    let rank = |n: &str| order.iter().position(|o| *o == n).unwrap_or(usize::MAX);
    let mine = rank(&el.name);
    let at = parent.children.iter().position(|c| matches!(c, Node::Element(e) if rank(&e.name) > mine)).unwrap_or(parent.children.len());
    parent.children.insert(at, Node::Element(el));
}

pub fn num(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    // Newer files may write a length with its unit.
    for (unit, k) in [("pt", 20.0), ("in", 1440.0), ("cm", 566.929), ("mm", 56.6929)] { if let Some(n) = s.strip_suffix(unit) { return n.parse::<f64>().ok().map(|v| v * k); } }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}
fn tw(x: &Xml, k: &str) -> Option<f64> { num(x.attr(k)).map(|v| v / 20.0) }
fn on(x: &Xml) -> bool { !matches!(x.attr("w:val"), Some("0" | "false" | "off")) }
pub fn f(v: &Value) -> Option<f64> { v.as_f64() }
fn twips(v: f64) -> String { format!("{}", (v * 20.0).round() as i64) }
pub fn hex(s: &str) -> Option<String> { (s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", s.to_lowercase())) }
fn unhex(v: &Value) -> String { v.as_str().map(|s| s.trim_start_matches('#').to_uppercase()).filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("auto".into()) }

/// Equal, with room for the rounding of numbers on their way through the window.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 0.011,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, a)| y.get(k).is_some_and(|b| same(a, b))),
        _ => a == b,
    }
}

#[derive(Default, Clone, Debug)]
pub struct Theme { pub major: String, pub minor: String, pub colors: Vec<String> }
impl Theme {
    fn font(&self, name: &str) -> Option<String> { let f = if name.starts_with("major") { &self.major } else { &self.minor }; (!f.is_empty()).then(|| f.clone()) }
}

// ---- Borders and shading ----
fn border(x: &Xml) -> Value {
    json!({ "v": x.attr("w:val").unwrap_or("single"), "s": num(x.attr("w:sz")).unwrap_or(4.0) / 8.0, "c": x.attr("w:color").and_then(hex), "p": num(x.attr("w:space")).unwrap_or(0.0) })
}
fn borders(x: &Xml) -> Value {
    Value::Object(x.elements().filter_map(|e| {
        let n = match e.name.trim_start_matches("w:") { "start" => "left", "end" => "right", n => n };
        Some((n.to_string(), border(e)))
    }).collect())
}
fn border_xml(name: &str, b: &Value) -> Xml {
    let v = b["v"].as_str().unwrap_or("single");
    Xml::new(name).with("w:val", v).with("w:sz", &format!("{}", (f(&b["s"]).unwrap_or(0.5) * 8.0).round() as i64))
        .with("w:space", &format!("{}", f(&b["p"]).unwrap_or(0.0).round() as i64)).with("w:color", &unhex(&b["c"]))
}
fn borders_xml(name: &str, b: &Value, keys: &[&str]) -> Xml {
    let mut x = Xml::new(name);
    for k in keys { if let Some(v) = b.get(*k).filter(|v| v.is_object()) { x.push(border_xml(&format!("w:{k}"), v)); } }
    x
}
fn shade(x: &Xml) -> Option<Value> {
    // A solid pattern shows its foreground colour.
    let c = if x.attr("w:val") == Some("solid") { x.attr("w:color") } else { x.attr("w:fill") };
    c.map(|c| hex(c).map_or(json!("none"), Value::from))
}
fn shade_xml(v: &Value) -> Xml { Xml::new("w:shd").with("w:val", "clear").with("w:color", "auto").with("w:fill", &unhex(v)) }

/// Changes `raw` so that it says what `now` says. `read` is what `raw` says; `write` handles one changed key.
fn patch(raw: Option<Xml>, name: &str, now: &Props, read: impl Fn(&Xml) -> Props, keys: &[&str], write: impl Fn(&mut Xml, &str, Option<&Value>)) -> Option<Xml> {
    let mut x = raw.unwrap_or_else(|| Xml::new(name));
    let was = read(&x);
    for k in keys {
        let v = now.get(*k).filter(|v| !v.is_null());
        let same = match (v, was.get(*k)) { (None, None) => true, (Some(a), Some(b)) => same(a, b), _ => false };
        if !same { write(&mut x, k, v); }
    }
    (!x.children.is_empty() || !x.attrs.is_empty()).then_some(x)
}
fn flag(x: &mut Xml, name: &str, v: Option<&Value>, order: &[&str]) {
    match v { None => x.remove(name), Some(Value::Bool(false)) => place(x, Xml::new(name).with("w:val", "0"), order), _ => place(x, Xml::new(name), order) }
}
fn val(x: &mut Xml, name: &str, v: Option<String>, order: &[&str]) {
    match v { None => x.remove(name), Some(v) => place(x, Xml::new(name).with("w:val", &v), order) }
}
/// Changes attributes of a child that may hold others Pagewell does not know.
fn attrs(x: &mut Xml, name: &str, set: &[(&str, Option<String>)], order: &[&str]) {
    let mut e = x.get(name).cloned().unwrap_or_else(|| Xml::new(name));
    for (k, v) in set { match v { Some(v) => e.set(k, v), None => e.unset(k) } }
    if e.attrs.is_empty() && e.children.is_empty() { x.remove(name) } else { place(x, e, order) }
}
fn text(v: Option<&Value>) -> Option<String> { v.and_then(|v| v.as_str()).map(String::from) }

// ---- Characters ----
const RFLAGS: &[(&str, &str)] = &[("b", "w:b"), ("i", "w:i"), ("strike", "w:strike"), ("dstrike", "w:dstrike"), ("caps", "w:caps"), ("smallCaps", "w:smallCaps"), ("hide", "w:vanish"), ("rtl", "w:rtl"), ("shadow", "w:shadow"), ("outline", "w:outline"), ("emboss", "w:emboss"), ("imprint", "w:imprint")];
pub fn read_rpr(x: &Xml, t: &Theme) -> Props {
    let mut p = Props::new();
    for e in x.elements() {
        let v = e.attr("w:val");
        if let Some((k, _)) = RFLAGS.iter().find(|(_, n)| *n == e.name) { p.insert((*k).into(), on(e).into()); continue; }
        let (k, v): (&str, Option<Value>) = match e.name.as_str() {
            "w:rStyle" => ("style", v.map(Value::from)),
            "w:rFonts" => ("font", e.attr("w:asciiTheme").or(e.attr("w:hAnsiTheme")).and_then(|n| t.font(n)).or(e.attr("w:ascii").or(e.attr("w:hAnsi")).map(String::from)).map(Value::from)),
            "w:sz" => ("size", num(v).map(|v| json!(v / 2.0))),
            "w:color" => ("color", v.map(|v| hex(v).map_or(json!("auto"), Value::from))),
            "w:highlight" => ("hl", v.map(Value::from)),
            "w:shd" => ("shd", shade(e)),
            "w:u" => ("u", v.map(Value::from)),
            "w:vertAlign" => ("va", v.map(Value::from)),
            "w:spacing" => ("sp", tw(e, "w:val").map(Value::from)),
            "w:position" => ("rise", num(v).map(|v| json!(v / 2.0))),
            "w:kern" => ("kern", num(v).map(|v| json!(v / 2.0))),
            "w:lang" => ("lang", v.map(Value::from)),
            _ => continue,
        };
        if let Some(v) = v { p.insert(k.into(), v); }
    }
    p
}
pub fn write_rpr(raw: Option<Xml>, now: &Props, t: &Theme) -> Option<Xml> {
    let keys = ["b", "i", "strike", "dstrike", "caps", "smallCaps", "hide", "rtl", "shadow", "outline", "emboss", "imprint", "style", "font", "size", "color", "hl", "shd", "u", "va", "sp", "rise", "kern", "lang"];
    patch(raw, "w:rPr", now, |x| read_rpr(x, t), &keys, |x, k, v| {
        if let Some((_, n)) = RFLAGS.iter().find(|(f, _)| *f == k) {
            flag(x, n, v, RPR);
            if k == "b" { flag(x, "w:bCs", v, RPR) } else if k == "i" { flag(x, "w:iCs", v, RPR) }
            return;
        }
        match k {
            "style" => val(x, "w:rStyle", text(v), RPR),
            "font" => { x.remove("w:rFonts"); if let Some(n) = text(v) { place(x, Xml::new("w:rFonts").with("w:ascii", &n).with("w:hAnsi", &n).with("w:eastAsia", &n).with("w:cs", &n), RPR) } }
            "size" => { let s = v.and_then(f).map(|v| format!("{}", (v * 2.0).round() as i64)); val(x, "w:sz", s.clone(), RPR); val(x, "w:szCs", s, RPR) }
            "color" => { x.remove("w:color"); val(x, "w:color", v.map(unhex), RPR) }
            "hl" => val(x, "w:highlight", text(v), RPR),
            "shd" => { x.remove("w:shd"); if let Some(v) = v { place(x, shade_xml(v), RPR) } }
            "u" => match text(v) { None => x.remove("w:u"), v => attrs(x, "w:u", &[("w:val", v)], RPR) },
            "va" => val(x, "w:vertAlign", text(v), RPR),
            "sp" => val(x, "w:spacing", v.and_then(f).map(twips), RPR),
            "kern" => val(x, "w:kern", v.and_then(f).map(|v| format!("{}", (v * 2.0).round() as i64)), RPR),
            "rise" => val(x, "w:position", v.and_then(f).map(|v| format!("{}", (v * 2.0).round() as i64)), RPR),
            _ => attrs(x, "w:lang", &[("w:val", text(v))], RPR),
        }
    })
}

// ---- Paragraphs ----
const PFLAGS: &[(&str, &str)] = &[("keepNext", "w:keepNext"), ("keepLines", "w:keepLines"), ("pageBreak", "w:pageBreakBefore"), ("widow", "w:widowControl"), ("ctx", "w:contextualSpacing"), ("bidi", "w:bidi"), ("noln", "w:suppressLineNumbers"), ("nohyph", "w:suppressAutoHyphens")];
pub fn read_ppr(x: &Xml) -> Props {
    let mut p = Props::new();
    let mut put = |k: &str, v: Option<Value>| if let Some(v) = v { p.insert(k.into(), v); };
    for e in x.elements() {
        let v = e.attr("w:val");
        if let Some((k, _)) = PFLAGS.iter().find(|(_, n)| *n == e.name) { put(k, Some(on(e).into())); continue; }
        match e.name.as_str() {
            "w:pStyle" => put("style", v.map(Value::from)),
            "w:jc" => put("align", v.map(|v| match v { "both" | "distribute" => "justify", "center" => "center", "right" | "end" => "right", _ => "left" }.into())),
            "w:ind" => {
                put("left", tw(e, "w:left").or(tw(e, "w:start")).map(Value::from));
                put("right", tw(e, "w:right").or(tw(e, "w:end")).map(Value::from));
                put("first", tw(e, "w:hanging").map(|v| -v).or(tw(e, "w:firstLine")).map(Value::from));
            }
            "w:spacing" => {
                let auto = |k: &str| matches!(e.attr(k), Some("1" | "true" | "on"));
                put("before", if auto("w:beforeAutospacing") { Some(json!(14)) } else { tw(e, "w:before").map(Value::from) });
                put("after", if auto("w:afterAutospacing") { Some(json!(14)) } else { tw(e, "w:after").map(Value::from) });
                let rule = e.attr("w:lineRule").unwrap_or("auto");
                put("line", num(e.attr("w:line")).map(|l| json!(if rule == "auto" { l / 240.0 } else { l / 20.0 })));
                if rule != "auto" { put("rule", Some(rule.into())); }
            }
            "w:numPr" => {
                put("num", e.get("w:numId").and_then(|n| num(n.attr("w:val"))).map(|v| json!(v as i64)));
                put("lvl", e.get("w:ilvl").and_then(|n| num(n.attr("w:val"))).map(|v| json!((v as i64).clamp(0, 8))));
            }
            "w:pBdr" => put("bdr", Some(borders(e))),
            "w:shd" => put("shd", shade(e)),
            "w:tabs" => put("tabs", Some(e.all("w:tab").map(|t| json!({ "p": tw(t, "w:pos").unwrap_or(0.0), "v": t.attr("w:val").unwrap_or("left"), "l": t.attr("w:leader").unwrap_or("none") })).collect())),
            "w:outlineLvl" => put("outline", num(v).map(|v| json!(v as i64))),
            "w:rPr" => for (k, n) in [("mi", "w:ins"), ("md", "w:del")] { put(k, e.get(n).map(author)); },
            _ => {}
        }
    }
    p
}
pub fn author(x: &Xml) -> Value {
    let mut v = json!({ "a": x.attr("w:author").unwrap_or(""), "d": x.attr("w:date").unwrap_or("") });
    if let Some(u) = x.attr("w16du:dateUtc") { v["u"] = u.into(); }
    v
}
pub fn write_ppr(raw: Option<Xml>, now: &Props) -> Option<Xml> {
    let keys = ["keepNext", "keepLines", "pageBreak", "widow", "ctx", "bidi", "noln", "nohyph", "style", "align", "left", "right", "first", "before", "after", "line", "rule", "num", "lvl", "bdr", "shd", "tabs", "outline"];
    patch(raw, "w:pPr", now, read_ppr, &keys, |x, k, v| {
        if let Some((_, n)) = PFLAGS.iter().find(|(f, _)| *f == k) { return flag(x, n, v, PPR); }
        let n = v.and_then(f);
        match k {
            "style" => val(x, "w:pStyle", text(v), PPR),
            "align" => val(x, "w:jc", text(v).map(|v| if v == "justify" { "both".into() } else { v }), PPR),
            "left" => attrs(x, "w:ind", &[("w:start", None), ("w:leftChars", None), ("w:startChars", None), ("w:left", n.map(twips))], PPR),
            "right" => attrs(x, "w:ind", &[("w:end", None), ("w:rightChars", None), ("w:endChars", None), ("w:right", n.map(twips))], PPR),
            "first" => attrs(x, "w:ind", &[("w:firstLineChars", None), ("w:hangingChars", None), ("w:hanging", n.filter(|v| *v < 0.0).map(|v| twips(-v))), ("w:firstLine", n.filter(|v| *v >= 0.0).map(twips))], PPR),
            "before" => attrs(x, "w:spacing", &[("w:beforeAutospacing", None), ("w:beforeLines", None), ("w:before", n.map(twips))], PPR),
            "after" => attrs(x, "w:spacing", &[("w:afterAutospacing", None), ("w:afterLines", None), ("w:after", n.map(twips))], PPR),
            "line" | "rule" => {
                let rule = now.get("rule").and_then(|v| v.as_str()).filter(|r| matches!(*r, "exact" | "atLeast")).unwrap_or("auto");
                let line = now.get("line").and_then(f).map(|l| format!("{}", (l * if rule == "auto" { 240.0 } else { 20.0 }).round() as i64));
                attrs(x, "w:spacing", &[("w:lineRule", line.is_some().then(|| rule.into())), ("w:line", line)], PPR)
            }
            "num" | "lvl" => {
                x.remove("w:numPr");
                if let Some(id) = now.get("num").and_then(|v| v.as_i64()) {
                    let mut e = Xml::new("w:numPr");
                    if let Some(l) = now.get("lvl").and_then(|v| v.as_i64()) { e.push(Xml::new("w:ilvl").with("w:val", &l.to_string())); }
                    place(x, e.child(Xml::new("w:numId").with("w:val", &id.to_string())), PPR)
                }
            }
            "bdr" => { x.remove("w:pBdr"); if let Some(b) = v { let e = borders_xml("w:pBdr", b, &["top", "left", "bottom", "right", "between", "bar"]); if !e.children.is_empty() { place(x, e, PPR) } } }
            "shd" => { x.remove("w:shd"); if let Some(v) = v { place(x, shade_xml(v), PPR) } }
            "tabs" => {
                x.remove("w:tabs");
                let mut e = Xml::new("w:tabs");
                for t in v.and_then(|v| v.as_array()).into_iter().flatten() { e.push(Xml::new("w:tab").with("w:val", t["v"].as_str().unwrap_or("left")).with("w:leader", t["l"].as_str().unwrap_or("none")).with("w:pos", &twips(f(&t["p"]).unwrap_or(0.0)))); }
                if !e.children.is_empty() { place(x, e, PPR) }
            }
            _ => val(x, "w:outlineLvl", v.and_then(|v| v.as_i64()).map(|v| v.to_string()), PPR),
        }
    })
}
pub fn place_ppr(x: &mut Xml, el: Xml) { place(x, el, PPR) }
pub fn place_rpr(x: &mut Xml, el: Xml) { place(x, el, RPR) }

// ---- Tables ----
fn width(x: &Xml) -> Option<Value> {
    let kind = x.attr("w:type").unwrap_or("dxa");
    let w = x.attr("w:w")?;
    if let Some(p) = w.strip_suffix('%') { return p.parse::<f64>().ok().map(|v| json!({ "pct": v })); }
    match kind { "pct" => num(Some(w)).map(|v| json!({ "pct": v / 50.0 })), "dxa" => num(Some(w)).map(|v| json!({ "pt": v / 20.0 })), _ => None }
}
fn width_xml(name: &str, v: Option<&Value>) -> Xml {
    let x = Xml::new(name);
    match v { Some(v) if v["pct"].is_number() => x.with("w:w", &format!("{}", (f(&v["pct"]).unwrap_or(100.0) * 50.0).round() as i64)).with("w:type", "pct"), Some(v) if v["pt"].is_number() => x.with("w:w", &twips(f(&v["pt"]).unwrap_or(0.0))).with("w:type", "dxa"), _ => x.with("w:w", "0").with("w:type", "auto") }
}
fn margins(x: &Xml) -> Value { Value::Object(x.elements().map(|e| (match e.name.as_str() { "w:start" => "left", "w:end" => "right", n => n.trim_start_matches("w:") }.to_string(), json!(tw(e, "w:w").unwrap_or(0.0)))).collect()) }
fn margins_xml(name: &str, v: &Value) -> Xml { let mut x = Xml::new(name); for k in ["top", "left", "bottom", "right"] { if let Some(n) = v.get(k).and_then(f) { x.push(Xml::new(&format!("w:{k}")).with("w:w", &twips(n)).with("w:type", "dxa")); } } x }
const LOOK: &[(&str, &str, u32)] = &[("fr", "w:firstRow", 0x20), ("lr", "w:lastRow", 0x40), ("fc", "w:firstColumn", 0x80), ("lc", "w:lastColumn", 0x100), ("nh", "w:noHBand", 0x200), ("nv", "w:noVBand", 0x400)];
pub fn read_tblpr(x: &Xml) -> Props {
    let mut p = Props::new();
    for e in x.elements() {
        let (k, v) = match e.name.as_str() {
            "w:tblStyle" => ("style", e.attr("w:val").map(Value::from)),
            "w:jc" => ("align", e.attr("w:val").map(|v| match v { "center" => "center", "right" | "end" => "right", _ => "left" }.into())),
            "w:tblW" => ("w", width(e)),
            "w:tblInd" => ("ind", tw(e, "w:w").map(Value::from)),
            "w:tblBorders" => ("bdr", Some(borders(e))),
            "w:shd" => ("shd", shade(e)),
            "w:tblLayout" => ("fixed", (e.attr("w:type") == Some("fixed")).then_some(json!(true))),
            "w:tblCellMar" => ("mar", Some(margins(e))),
            "w:tblLook" => ("look", Some(match e.attr("w:val").and_then(|v| u32::from_str_radix(v, 16).ok()) {
                Some(bits) if e.attr("w:firstRow").is_none() => Value::Object(LOOK.iter().map(|(k, _, b)| ((*k).into(), json!(bits & b != 0))).collect()),
                _ => Value::Object(LOOK.iter().map(|(k, n, _)| ((*k).into(), json!(matches!(e.attr(n), Some("1" | "true" | "on"))))).collect()),
            })),
            "w:tblCaption" => ("title", e.attr("w:val").map(Value::from)),
            "w:tblDescription" => ("alt", e.attr("w:val").map(Value::from)),
            _ => continue,
        };
        if let Some(v) = v { p.insert(k.into(), v); }
    }
    p
}
pub fn write_tblpr(raw: Option<Xml>, now: &Props) -> Option<Xml> {
    patch(raw, "w:tblPr", now, read_tblpr, &["style", "align", "w", "ind", "bdr", "shd", "fixed", "mar", "look", "title", "alt"], |x, k, v| match k {
        "style" => val(x, "w:tblStyle", text(v), TBLPR),
        "align" => val(x, "w:jc", text(v), TBLPR),
        "w" => place(x, width_xml("w:tblW", v), TBLPR),
        "ind" => { x.remove("w:tblInd"); if let Some(n) = v.and_then(f) { place(x, Xml::new("w:tblInd").with("w:w", &twips(n)).with("w:type", "dxa"), TBLPR) } }
        "bdr" => { x.remove("w:tblBorders"); if let Some(b) = v { place(x, borders_xml("w:tblBorders", b, &["top", "left", "bottom", "right", "insideH", "insideV"]), TBLPR) } }
        "shd" => { x.remove("w:shd"); if let Some(v) = v { place(x, shade_xml(v), TBLPR) } }
        "fixed" => place(x, Xml::new("w:tblLayout").with("w:type", if v == Some(&json!(true)) { "fixed" } else { "autofit" }), TBLPR),
        "mar" => { x.remove("w:tblCellMar"); if let Some(v) = v { place(x, margins_xml("w:tblCellMar", v), TBLPR) } }
        "look" => {
            x.remove("w:tblLook");
            let Some(v) = v else { return };
            let is = |k: &str| v[k].as_bool().unwrap_or(false);
            let bits = LOOK.iter().filter(|(k, ..)| is(k)).fold(0, |a, (_, _, b)| a | b);
            let mut e = Xml::new("w:tblLook").with("w:val", &format!("{bits:04X}"));
            for (k, n, _) in LOOK { e.set(n, if is(k) { "1" } else { "0" }); }
            place(x, e, TBLPR)
        }
        "title" => val(x, "w:tblCaption", text(v), TBLPR),
        _ => val(x, "w:tblDescription", text(v), TBLPR),
    })
}
pub fn read_trpr(x: &Xml) -> Props {
    let mut p = Props::new();
    for e in x.elements() {
        let (k, v) = match e.name.as_str() {
            "w:trHeight" => { if let Some(r) = e.attr("w:hRule") { p.insert("hr".into(), r.into()); } ("h", tw(e, "w:val").map(Value::from)) }
            "w:tblHeader" => ("head", Some(on(e).into())),
            "w:cantSplit" => ("cant", Some(on(e).into())),
            "w:gridBefore" => ("gb", num(e.attr("w:val")).map(|v| json!(v.clamp(0.0, 63.0) as i64))),
            "w:gridAfter" => ("ga", num(e.attr("w:val")).map(|v| json!(v.clamp(0.0, 63.0) as i64))),
            "w:ins" => ("ins", Some(author(e))),
            "w:del" => ("del", Some(author(e))),
            _ => continue,
        };
        if let Some(v) = v { p.insert(k.into(), v); }
    }
    p
}
pub fn write_trpr(raw: Option<Xml>, now: &Props) -> Option<Xml> {
    // The children of trPr may come in any order, apart from the tracked changes at the end.
    let order = ["w:cnfStyle", "w:divId", "w:gridBefore", "w:gridAfter", "w:wBefore", "w:wAfter", "w:cantSplit", "w:trHeight", "w:tblHeader", "w:tblCellSpacing", "w:jc", "w:hidden", "w:ins", "w:del", "w:trPrChange"];
    patch(raw, "w:trPr", now, read_trpr, &["h", "hr", "head", "cant", "gb", "ga", "ins", "del"], |x, k, v| match k {
        "h" | "hr" => match now.get("h").and_then(f) { None => x.remove("w:trHeight"), Some(h) => attrs(x, "w:trHeight", &[("w:val", Some(twips(h))), ("w:hRule", text(now.get("hr")))], &order) },
        "head" => flag(x, "w:tblHeader", v, &order),
        "cant" => flag(x, "w:cantSplit", v, &order),
        "gb" | "ga" => val(x, if k == "gb" { "w:gridBefore" } else { "w:gridAfter" }, v.and_then(|v| v.as_i64()).filter(|v| *v > 0).map(|v| v.to_string()), &order),
        _ => if v.is_none() { x.remove(&format!("w:{k}")) },
    })
}
pub fn read_tcpr(x: &Xml) -> Props {
    let mut p = Props::new();
    for e in x.elements() {
        let v = e.attr("w:val");
        let (k, v) = match e.name.as_str() {
            "w:tcW" => ("w", width(e)),
            "w:gridSpan" => ("span", num(v).filter(|v| *v > 1.0).map(|v| json!(v.min(63.0) as i64))),
            "w:vMerge" => ("vm", Some(if v == Some("restart") { "start" } else { "more" }.into())),
            "w:tcBorders" => ("bdr", Some(borders(e))),
            "w:shd" => ("shd", shade(e)),
            "w:vAlign" => ("va", v.map(Value::from)),
            "w:tcMar" => ("mar", Some(margins(e))),
            "w:textDirection" => ("dir", v.map(Value::from)),
            "w:noWrap" => ("nowrap", Some(on(e).into())),
            _ => continue,
        };
        if let Some(v) = v { p.insert(k.into(), v); }
    }
    p
}
pub fn write_tcpr(raw: Option<Xml>, now: &Props) -> Option<Xml> {
    patch(raw, "w:tcPr", now, read_tcpr, &["w", "span", "vm", "bdr", "shd", "va", "mar", "dir"], |x, k, v| match k {
        "w" => place(x, width_xml("w:tcW", v), TCPR),
        "span" => val(x, "w:gridSpan", v.and_then(|v| v.as_i64()).filter(|v| *v > 1).map(|v| v.to_string()), TCPR),
        "vm" => match text(v).as_deref() { None => x.remove("w:vMerge"), Some("start") => place(x, Xml::new("w:vMerge").with("w:val", "restart"), TCPR), _ => place(x, Xml::new("w:vMerge"), TCPR) },
        "bdr" => { x.remove("w:tcBorders"); if let Some(b) = v { let e = borders_xml("w:tcBorders", b, &["top", "left", "bottom", "right", "insideH", "insideV", "tl2br", "tr2bl"]); if !e.children.is_empty() { place(x, e, TCPR) } } }
        "shd" => { x.remove("w:shd"); if let Some(v) = v { place(x, shade_xml(v), TCPR) } }
        "va" => val(x, "w:vAlign", text(v), TCPR),
        "mar" => { x.remove("w:tcMar"); if let Some(v) = v { place(x, margins_xml("w:tcMar", v), TCPR) } }
        _ => val(x, "w:textDirection", text(v), TCPR),
    })
}

// ---- Table styles ----
pub const PARTS: &[(&str, &str)] = &[("b1v", "band1Vert"), ("b2v", "band2Vert"), ("b1h", "band1Horz"), ("b2h", "band2Horz"), ("fc", "firstCol"), ("lc", "lastCol"), ("fr", "firstRow"), ("lr", "lastRow"), ("ne", "neCell"), ("nw", "nwCell"), ("se", "seCell"), ("sw", "swCell")];
pub fn read_table_style(x: &Xml, t: &Theme) -> Value {
    let part = |e: &Xml| -> Value {
        let mut m = Map::new();
        if let Some(p) = e.get("w:pPr") { m.insert("pp".into(), read_ppr(p).into()); }
        if let Some(p) = e.get("w:rPr") { m.insert("rp".into(), read_rpr(p, t).into()); }
        if let Some(p) = e.get("w:tblPr") { for k in ["bdr", "mar", "shd"] { if let Some(v) = read_tblpr(p).get(k) { m.insert(k.into(), v.clone()); } } }
        if let Some(p) = e.get("w:tcPr") { let c = read_tcpr(p); for k in ["shd", "va"] { if let Some(v) = c.get(k) { m.insert(k.into(), v.clone()); } } if let Some(v) = c.get("bdr") { m.insert("cb".into(), v.clone()); } }
        Value::Object(m)
    };
    let mut m = Map::from_iter([("all".to_string(), part(x))]);
    for e in x.all("w:tblStylePr") { if let Some((k, _)) = PARTS.iter().find(|(_, n)| e.attr("w:type") == Some(n)) { m.insert((*k).into(), part(e)); } }
    Value::Object(m)
}
pub fn write_table_style(x: &mut Xml, v: &Value, t: &Theme) {
    let obj = |v: &Value| v.as_object().cloned().unwrap_or_default();
    let fill = |x: &mut Xml, v: &Value, whole: bool| {
        if let Some(p) = write_ppr(None, &obj(&v["pp"])) { x.push(p); }
        if let Some(p) = write_rpr(None, &obj(&v["rp"]), t) { x.push(p); }
        let mut tp = Props::new();
        for k in ["bdr", "mar"] { if v[k].is_object() { tp.insert(k.into(), v[k].clone()); } }
        if whole {
            let mut e = write_tblpr(None, &tp).unwrap_or_else(|| Xml::new("w:tblPr"));
            if v.get("band").is_some() { place(&mut e, Xml::new("w:tblStyleRowBandSize").with("w:val", "1"), TBLPR); place(&mut e, Xml::new("w:tblStyleColBandSize").with("w:val", "1"), TBLPR); }
            x.push(e);
        }
        let mut c = Props::new();
        if v["shd"].is_string() { c.insert("shd".into(), v["shd"].clone()); }
        if v["cb"].is_object() { c.insert("bdr".into(), v["cb"].clone()); }
        if let Some(e) = write_tcpr(None, &c) { x.push(e); }
    };
    fill(x, &v["all"], true);
    for (k, n) in PARTS { if v[*k].is_object() { let mut e = Xml::new("w:tblStylePr").with("w:type", n); fill(&mut e, &v[*k], false); x.push(e); } }
}

// ---- Sections ----
pub fn read_sect(x: &Xml) -> Props {
    let mut p = Props::new();
    let mut put = |k: &str, v: Option<f64>| if let Some(v) = v { p.insert(k.into(), json!(v)); };
    if let Some(e) = x.get("w:pgSz") { put("w", tw(e, "w:w")); put("h", tw(e, "w:h")); }
    if let Some(e) = x.get("w:pgMar") { for (k, n) in [("mt", "w:top"), ("mb", "w:bottom"), ("ml", "w:left"), ("mr", "w:right"), ("hd", "w:header"), ("fd", "w:footer"), ("gut", "w:gutter")] { put(k, tw(e, n)); } }
    if let Some(e) = x.get("w:cols") { put("cols", num(e.attr("w:num")).map(|v| v.clamp(1.0, 12.0))); put("gap", tw(e, "w:space")); if matches!(e.attr("w:sep"), Some("1" | "true" | "on")) { p.insert("sep".into(), json!(true)); }
        // Columns of their own widths; the count comes from the list.
        let own: Vec<_> = e.all("w:col").map(|c| json!([tw(c, "w:w").unwrap_or(0.0), tw(c, "w:space").unwrap_or(0.0)])).collect();
        if matches!(e.attr("w:equalWidth"), Some("0" | "false" | "off")) && own.len() > 1 { p.insert("cols".into(), json!(own.len())); p.insert("cw".into(), own.into()); } }
    if let Some(e) = x.get("w:pgNumType") { if let Some(v) = num(e.attr("w:start")) { p.insert("pstart".into(), json!(v as i64)); } if let Some(v) = e.attr("w:fmt") { p.insert("pfmt".into(), v.into()); } }
    if let Some(v) = x.get("w:type").and_then(|e| e.attr("w:val")) { p.insert("type".into(), v.into()); }
    if x.get("w:pgSz").and_then(|e| e.attr("w:orient")) == Some("landscape") { p.insert("land".into(), json!(true)); }
    if x.get("w:titlePg").is_some_and(on) { p.insert("title".into(), json!(true)); }
    if let Some(v) = x.get("w:vAlign").and_then(|e| e.attr("w:val")) { p.insert("va".into(), v.into()); }
    if let Some(e) = x.get("w:pgBorders") { p.insert("bdr".into(), borders(e)); }
    // Line numbers show only when there is a step to count by.
    if let Some(e) = x.get("w:lnNumType") { if let Some(by) = num(e.attr("w:countBy")).filter(|v| *v >= 1.0) { p.insert("ln".into(), json!({ "by": by as i64, "start": num(e.attr("w:start")).unwrap_or(0.0) as i64 + 1, "re": e.attr("w:restart").unwrap_or("newPage"), "dist": tw(e, "w:distance").unwrap_or(0.0) })); } }
    p
}
pub fn write_sect(raw: Option<Xml>, now: &Props) -> Xml {
    patch(raw, "w:sectPr", now, read_sect, &["w", "land", "mt", "h", "mb", "ml", "mr", "hd", "fd", "gut", "cols", "gap", "sep", "cw", "pstart", "pfmt", "type", "title", "va", "bdr", "ln"], |x, k, v| {
        let n = v.and_then(f);
        match k {
            "w" | "h" => attrs(x, "w:pgSz", &[(if k == "w" { "w:w" } else { "w:h" }, n.map(twips)), ("w:code", None)], SECT),
            "land" => attrs(x, "w:pgSz", &[("w:orient", v.map(|_| "landscape".into()))], SECT),
            "mt" | "mb" | "ml" | "mr" | "hd" | "fd" | "gut" => {
                // Word asks for all seven.
                let get = |k: &str, d: f64| Some(twips(now.get(k).and_then(f).unwrap_or(d)));
                attrs(x, "w:pgMar", &[("w:top", get("mt", 72.0)), ("w:right", get("mr", 72.0)), ("w:bottom", get("mb", 72.0)), ("w:left", get("ml", 72.0)), ("w:header", get("hd", 36.0)), ("w:footer", get("fd", 36.0)), ("w:gutter", get("gut", 0.0))], SECT)
            }
            "cols" => { let mut e = x.get("w:cols").cloned().unwrap_or_else(|| Xml::new("w:cols")); e.children.clear(); e.unset("w:equalWidth"); e.set("w:num", &format!("{}", n.unwrap_or(1.0) as i64)); place(x, e, SECT) }
            "gap" => attrs(x, "w:cols", &[("w:space", n.map(twips))], SECT),
            "cw" => {
                let mut e = x.get("w:cols").cloned().unwrap_or_else(|| Xml::new("w:cols"));
                e.children.clear(); e.unset("w:equalWidth");
                if let Some(l) = v.and_then(|v| v.as_array()) {
                    e.set("w:equalWidth", "0"); e.set("w:num", &l.len().to_string());
                    for (i, c) in l.iter().enumerate() { let n = |k: usize| twips(c[k].as_f64().unwrap_or(0.0)); let mut q = Xml::new("w:col").with("w:w", &n(0)); if i + 1 < l.len() { q.set("w:space", &n(1)); } e.push(q); }
                }
                place(x, e, SECT)
            }
            "sep" => attrs(x, "w:cols", &[("w:sep", v.map(|_| "1".into()))], SECT),
            "pstart" => attrs(x, "w:pgNumType", &[("w:start", v.and_then(|v| v.as_i64()).map(|v| v.to_string()))], SECT),
            "pfmt" => attrs(x, "w:pgNumType", &[("w:fmt", text(v))], SECT),
            "type" => val(x, "w:type", text(v), SECT),
            "title" => flag(x, "w:titlePg", v, SECT),
            "va" => val(x, "w:vAlign", text(v), SECT),
            "ln" => match v {
                None => x.remove("w:lnNumType"),
                Some(l) => { let i = |k: &str| l[k].as_i64().unwrap_or(1); attrs(x, "w:lnNumType", &[("w:countBy", Some(i("by").to_string())), ("w:start", (i("start") != 1).then(|| (i("start") - 1).to_string())), ("w:distance", l["dist"].as_f64().filter(|d| *d > 0.0).map(twips)), ("w:restart", l["re"].as_str().filter(|r| *r != "newPage").map(String::from))], SECT) }
            },
            _ => { x.remove("w:pgBorders"); if let Some(b) = v { let e = borders_xml("w:pgBorders", b, &["top", "left", "bottom", "right"]); if !e.children.is_empty() { place(x, e.with("w:offsetFrom", "page"), SECT) } } }
        }
    }).unwrap_or_else(|| Xml::new("w:sectPr"))
}
