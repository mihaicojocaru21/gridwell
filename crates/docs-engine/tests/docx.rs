//! Files built the way Word writes them go through read and write without losing anything.
use ooxml::{Node, Package, Xml};
use pagewell_engine::{add_picture, blank, has_macros, read, set_kind, write};
use serde_json::{json, Value};

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns:wpc="http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:wp14="http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" mc:Ignorable="w14 w15 wp14""#;
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 1, 2, 3];

const PIC: &str = r#"<w:r><w:rPr><w:noProof/></w:rPr><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0" wp14:anchorId="1A2B3C4D" wp14:editId="50D07946"><wp:extent cx="1270000" cy="635000"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:docPr id="7" name="Picture 7" descr="A lake"/><wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" noChangeAspect="1"/></wp:cNvGraphicFramePr><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="7" name="lake.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId20" cstate="print"><a:extLst><a:ext uri="{28A0092B}"/></a:extLst></a:blip><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:effectLst><a:softEdge rad="12700"/></a:effectLst></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#;

fn body() -> String {
    [
        r#"<w:sdt><w:sdtPr><w:id w:val="-1"/><w:docPartObj><w:docPartGallery w:val="Table of Contents"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtEndPr><w:rPr><w:b/></w:rPr></w:sdtEndPr><w:sdtContent><w:p w14:paraId="00000001" w14:textId="77777777" w:rsidR="00A1" w:rsidRDefault="00A1"><w:pPr><w:pStyle w:val="TOC1"/><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9016"/></w:tabs></w:pPr><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/><w:noProof/></w:rPr><w:t>Start</w:t></w:r><w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r><w:r><w:rPr><w:noProof/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:hyperlink></w:p><w:p w:rsidR="00A1"><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:sdtContent></w:sdt>"#,
        r#"<w:p w:rsidR="00B2" w:rsidRPr="00C3"><w:pPr><w:pStyle w:val="Heading1"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="3"/></w:numPr><w:ind w:left="432" w:hangingChars="100" w:hanging="432"/><w:rPr><w:lang w:val="ro-RO"/></w:rPr></w:pPr><w:bookmarkStart w:id="0" w:name="_Toc1"/><w:r w:rsidRPr="00C3"><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi" w:cstheme="majorBidi"/><w:color w:val="2E74B5" w:themeColor="accent1" w:themeShade="BF"/><w:lang w:val="ro-RO"/></w:rPr><w:t>St</w:t></w:r><w:proofErr w:type="spellStart"/><w:r w:rsidR="00D4"><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi" w:cstheme="majorBidi"/><w:color w:val="2E74B5" w:themeColor="accent1" w:themeShade="BF"/><w:lang w:val="ro-RO"/></w:rPr><w:t>art</w:t></w:r><w:proofErr w:type="spellEnd"/><w:bookmarkEnd w:id="0"/></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:before="120" w:beforeAutospacing="1" w:line="360" w:lineRule="exact"/><w:jc w:val="both"/></w:pPr><w:commentRangeStart w:id="4"/><w:r><w:t xml:space="preserve">A </w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t><w:noBreakHyphen/><w:t>d</w:t></w:r><w:r><w:rPr><w:b/><w:shadow/><w:u w:val="wave" w:color="FF0000"/><w:shd w:val="pct15" w:color="auto" w:fill="FFFFFF"/></w:rPr><w:t>bold</w:t></w:r><w:commentRangeEnd w:id="4"/><w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="4"/></w:r><w:hyperlink r:id="rId21" w:tgtFrame="_blank" w:history="1"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/></w:rPr><w:t>site</w:t></w:r></w:hyperlink><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="2"/></w:r><w:r><w:lastRenderedPageBreak/><w:br w:type="page"/></w:r></w:p>"#,
        r#"<w:p><w:ins w:id="90" w:author="Ana" w:date="2024-01-02T03:04:05Z"><w:r><w:t>new</w:t></w:r></w:ins><w:del w:id="91" w:author="Ion" w:date="2024-01-02T03:04:05Z"><w:r><w:rPr><w:i/></w:rPr><w:delText>old</w:delText></w:r></w:del><w:sdt><w:sdtPr><w:alias w:val="Client"/><w:id w:val="55"/><w:text/></w:sdtPr><w:sdtContent><w:r><w:t>Acme</w:t></w:r></w:sdtContent></w:sdt><m:oMath><m:r><m:t>x+1</m:t></m:r></m:oMath></w:p>"#,
        r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor behindDoc="0"><wp:extent cx="2540000" cy="1270000"/><wps:wsp><wps:txbx><w:txbxContent><w:p><w:r><w:t>Boxed</w:t></w:r></w:p></w:txbxContent></wps:txbx></wps:wsp></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:shape style="width:200pt;height:100pt"><v:textbox><w:txbxContent><w:p><w:r><w:t>Boxed</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r>"#, PIC, r#"</w:p>"#,
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblpPr w:leftFromText="180" w:vertAnchor="text" w:tblpY="1"/><w:tblW w:w="5000" w:type="pct"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid><w:tr w:rsidR="00E5" w14:paraId="00000005"><w:trPr><w:cnfStyle w:val="100000000000"/><w:trHeight w:hRule="exact" w:val="500"/><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:cnfStyle w:val="001000000000"/><w:tcW w:w="6000" w:type="dxa"/><w:gridSpan w:val="2"/><w:shd w:val="clear" w:color="auto" w:fill="D9E2F3" w:themeFill="accent1" w:themeFillTint="33"/></w:tcPr><w:p><w:r><w:t>Head</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:vMerge w:val="restart"/><w:hideMark/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="1000"/></w:tblGrid><w:tr><w:tc><w:p><w:r><w:t>inner</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/></w:tc><w:tc><w:p/></w:tc><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
        r#"<w:p><w:pPr><w:sectPr w:rsidR="00F6"><w:headerReference w:type="default" r:id="rId10"/><w:pgSz w:w="16838" w:h="11906" w:orient="landscape" w:code="9"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/><w:cols w:num="2" w:space="708"/><w:docGrid w:linePitch="360"/></w:sectPr></w:pPr></w:p>"#,
        r#"<w:p><w:r><w:t>End</w:t></w:r></w:p><w:sectPr w:rsidR="00F6"><w:footerReference w:type="first" r:id="rId11"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/><w:cols w:space="708"/><w:titlePg/><w:docGrid w:linePitch="360"/></w:sectPr>"#,
    ].concat()
}
fn word_file(body: &str) -> Package {
    let mut p = blank();
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
    p.parts.insert("word/document.xml".into(), format!("{HEAD}<w:document {NS}><w:body>{body}</w:body></w:document>").into_bytes());
    let mut rels = p.rels("word/document.xml");
    let mut part = |id: &str, kind: &str, name: &str, xml: String| {
        rels.push(ooxml::Rel { id: id.into(), kind: format!("{rel}{kind}"), target: name.into(), external: false });
        p.parts.insert(name.into(), xml.into_bytes());
        if name.ends_with(".xml") { p.set_type(name, &format!("application/vnd.openxmlformats-officedocument.wordprocessingml.{kind}+xml")); }
    };
    part("rId10", "header", "word/header1.xml", format!(r#"{HEAD}<w:hdr {NS}><w:p><w:pPr><w:pStyle w:val="Header"/></w:pPr><w:r><w:t>Top</w:t></w:r></w:p></w:hdr>"#));
    part("rId11", "footer", "word/footer1.xml", format!(r#"{HEAD}<w:ftr {NS}><w:p><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:ftr>"#));
    part("rId12", "footnotes", "word/footnotes.xml", format!(r#"{HEAD}<w:footnotes {NS}><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote><w:footnote w:id="2"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Note</w:t></w:r></w:p></w:footnote></w:footnotes>"#));
    part("rId13", "comments", "word/comments.xml", format!(r#"{HEAD}<w:comments {NS}><w:comment w:id="4" w:author="Ana" w:date="2024-01-01T00:00:00Z" w:initials="A"><w:p w14:paraId="0000AAAA"><w:r><w:annotationRef/></w:r><w:r><w:t>Check this</w:t></w:r></w:p></w:comment></w:comments>"#));
    part("rId14", "numbering", "word/numbering.xml", format!(r#"{HEAD}<w:numbering {NS}><w:abstractNum w:abstractNumId="0" w15:restartNumberingAfterBreak="0"><w:nsid w:val="1F2E"/><w:multiLevelType w:val="multilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="upperRoman"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="432" w:hanging="432"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="3"><w:abstractNumId w:val="0"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="4"/></w:lvlOverride></w:num></w:numbering>"#));
    part("rId20", "image", "word/media/image1.png", String::new());
    part("rId30", "customXml", "customXml/item1.xml", "<b/>".into());
    p.parts.insert("word/media/image1.png".into(), PNG.to_vec());
    p.set_default_type("png", "image/png");
    rels.push(ooxml::Rel { id: "rId21".into(), kind: format!("{rel}hyperlink"), target: "https://example.com/a?b=1&c=2".into(), external: true });
    p.set_rels("word/document.xml", &rels);
    p
}
/// Without what Pagewell leaves out on purpose: revision ids of runs, spelling marks, old page positions, and the borders between equal runs.
fn plain(x: &Xml) -> Xml {
    let mut e = Xml::new(&x.name);
    e.attrs = x.attrs.iter().filter(|(k, _)| !((x.name == "w:r" || x.name == "w:sectPr") && k.starts_with("w:rsid") || x.name == "w:ins" && k == "w:id" || x.name == "w:del" && k == "w:id" || k == "xml:space")).cloned().collect();
    e.attrs.sort();
    for c in &x.children {
        match c {
            Node::Text(t) => { if !t.trim().is_empty() || matches!(x.name.as_str(), "w:t" | "w:delText" | "w:instrText") { e.children.push(Node::Text(t.clone())) } }
            Node::Element(k) if matches!(k.name.as_str(), "w:proofErr" | "w:lastRenderedPageBreak") => {}
            Node::Element(k) => {
                let k = plain(k);
                if k.name == "w:r" && k.elements().all(|c| c.name == "w:rPr") { continue; }
                // One child per run, then equal text joined.
                if k.name == "w:r" {
                    let pr = k.get("w:rPr").cloned();
                    for c in k.elements().filter(|c| c.name != "w:rPr") {
                        if c.name == "w:t" {
                            if let Some(Node::Element(last)) = e.children.last_mut() { if last.name == "w:r" && last.get("w:rPr") == pr.as_ref() { if let Some(t) = last.get_mut("w:t") { let s = t.content() + &c.content(); t.children = vec![Node::Text(s)]; continue; } } }
                        }
                        let mut r = Xml::new("w:r");
                        if let Some(p) = &pr { r.push(p.clone()); }
                        r.push(c.clone());
                        e.push(r);
                    }
                } else { e.push(k); }
            }
        }
    }
    e
}
fn show(x: &Xml) -> String { String::from_utf8(plain(x).to_bytes()).unwrap().replace("><", ">\n<") }
fn assert_same(a: &Xml, b: &Xml) {
    let (a, b) = (show(a), show(b));
    for (i, (l, r)) in a.lines().zip(b.lines()).enumerate() { assert_eq!(l, r, "line {i}, after\n{}", a.lines().skip(i.saturating_sub(6)).take(6).collect::<Vec<_>>().join("\n")); }
    assert_eq!(a.lines().count(), b.lines().count());
}
fn part(p: &Package, n: &str) -> Xml { p.xml(n).unwrap().unwrap() }
fn again(p: &Package, d: &Value) -> (Package, Value) { let q = Package::from_bytes(write(p, d).unwrap().to_bytes().unwrap()).unwrap(); let v = read(&q).unwrap(); (q, v) }
fn find<'a>(d: &'a Value, text: &str) -> &'a Value { d["body"].as_array().unwrap().iter().find(|b| b.to_string().contains(text)).unwrap() }

#[test]
fn untouched_file_keeps_everything() {
    // Set DOCX_OUT to look at this file in the app.
    if let Ok(path) = std::env::var("DOCX_OUT") { word_file(&body()).save(std::path::Path::new(&path)).unwrap(); }
    let p = word_file(&body());
    let d = read(&p).unwrap();
    let q = write(&p, &d).unwrap();
    assert_same(&part(&p, "word/document.xml"), &part(&q, "word/document.xml"));
    for (n, b) in &p.parts { if n != "word/document.xml" && n != "word/comments.xml" && !n.contains("_rels") { assert!(q.parts.get(n) == Some(b), "{n} changed"); } }
    assert_same(&part(&p, "word/comments.xml").get("w:comment").unwrap().clone(), &part(&q, "word/comments.xml").get("w:comment").unwrap().clone());
    assert_eq!(p.rels("word/document.xml"), q.rels("word/document.xml"));
    // A second trip through the program is stable.
    let e = read(&q).unwrap();
    assert_same(&part(&q, "word/document.xml"), &part(&write(&q, &e).unwrap(), "word/document.xml"));
}

#[test]
fn reads_what_the_window_needs() {
    let d = read(&word_file(&body())).unwrap();
    let b = d["body"].as_array().unwrap();
    assert_eq!((b[0]["pp"]["style"].as_str(), b[0]["w"][0].as_str(), b[1]["w"][0].as_str()), (Some("TOC1"), Some("w1"), Some("w1")));
    let h = &b[2];
    assert_eq!((&h["pp"]["num"], &h["pp"]["first"], &h["m"]["lang"]), (&json!(3), &json!(-21.6), &json!("ro-RO")));
    let texts: Vec<&str> = h["c"].as_array().unwrap().iter().filter_map(|i| i["s"].as_str()).collect();
    assert_eq!(texts, ["Start"], "runs that differ only in revision ids join");
    assert_eq!(h["c"][1]["f"]["font"], "Calibri");
    assert_eq!(d["nums"]["3"]["levels"][0]["fmt"], "upperRoman");
    assert_eq!(d["nums"]["3"]["over"]["0"], 4);
    assert_eq!(d["comments"][0]["text"], "Check this");
    assert_eq!((find(&d, "wave")["c"][0]["s"].as_str(), &find(&d, "wave")["c"][0]["f"]["cm"]), (Some("A \tb\nc\u{2011}d"), &json!(["4"])));
    let t = b.iter().find(|b| b["t"] == "t").unwrap();
    assert_eq!((&t["tp"]["look"]["fr"], &t["tp"]["w"]["pct"], &t["rows"][0]["cells"][0]["cp"]["span"], &t["rows"][1]["cells"][2]["cp"]["vm"]), (&json!(true), &json!(100.0), &json!(2), &json!("more")));
    assert_eq!(d["fn"]["2"][0]["c"][1]["s"], " Note");
}

#[test]
fn an_edit_changes_only_its_place() {
    let p = word_file(&body());
    let mut d = read(&p).unwrap();
    let i = d["body"].as_array().unwrap().iter().position(|b| b.to_string().contains("wave")).unwrap();
    d["body"][i]["c"][1]["s"] = "changed".into();
    d["body"][i]["c"][1]["f"]["size"] = json!(20);
    d["body"][i]["pp"]["align"] = "center".into();
    let q = write(&p, &d).unwrap();
    let r = show(&part(&q, "word/document.xml"));
    for keep in ["<w:u w:color=\"FF0000\" w:val=\"wave\"/>", "<w:shadow/>", "w:themeShade=\"BF\"", "<w:sz w:val=\"40\"/>", "<w:jc w:val=\"center\"/>", "w:beforeAutospacing=\"1\"", "changed", "<a:softEdge rad=\"12700\"/>", "<w:tblpPr"] { assert!(r.contains(keep), "{keep} is missing"); }
    assert!(r.find("<w:shadow/>").unwrap() < r.find("<w:sz w:val=\"40\"/>").unwrap() && r.find("<w:sz w:val=\"40\"/>").unwrap() < r.find("<w:u w:color").unwrap(), "schema order");
}

#[test]
fn new_content_survives() {
    let mut p = blank();
    let src = add_picture(&mut p, PNG.to_vec()).unwrap();
    let mut d = read(&p).unwrap();
    let f = json!({});
    d["body"] = json!([
        { "t": "p", "pp": { "style": "Heading1", "num": 1, "lvl": 1, "tabs": [{ "p": 100, "v": "right", "l": "dot" }], "bdr": { "bottom": { "v": "single", "s": 1.5, "c": "#ff0000", "p": 1 } } }, "c": [
            { "s": "one\ttwo", "f": { "b": true, "font": "Georgia", "size": 10.5, "color": "#123456", "hl": "yellow", "u": "double", "va": "superscript", "ins": { "a": "Me", "d": "2024-01-01T00:00:00Z" }, "cm": ["0", "1"] } },
            { "k": "note", "v": "fn", "id": "1", "f": { "style": "FootnoteReference", "cm": ["0", "1"] } }, { "k": "fld", "instr": "PAGE", "text": "3", "f": f },
            { "s": "web", "f": { "link": { "to": "https://example.com", "tip": "Go" } } }, { "s": "gone", "f": { "del": { "a": "Me", "d": "" } } } ] },
        { "t": "p", "pp": {}, "c": [{ "k": "img", "src": src, "w": 100, "h": 50, "alt": "a < b & \"c\"", "wrap": "left", "bc": "#00ff00", "bw": 2, "f": f }, { "k": "img", "src": src, "w": 10, "h": 5, "wrap": "inline", "f": f }], "sect": { "w": 841.9, "h": 595.3, "land": true, "cols": 2, "hdr": { "default": "new-header1" } } },
        { "t": "t", "tp": { "style": "TableGrid", "w": { "pct": 100 }, "look": { "fr": true } }, "grid": [100, 200], "rows": [{ "rp": { "head": true }, "cells": [{ "cp": { "shd": "#eeeeee", "span": 2, "bdr": { "top": { "v": "single", "s": 1, "c": null, "p": 0 } } }, "c": [{ "t": "p", "pp": {}, "c": [{ "s": "x", "f": f }] }] }] }] }
    ]);
    d["hf"]["new-header1"] = json!([{ "t": "p", "pp": {}, "c": [{ "k": "wm", "text": "DRAFT \"1\"", "color": "#c0c0c0", "slant": true, "f": f }, { "s": "Top", "f": f }] }]);
    d["fn"]["1"] = json!([{ "t": "p", "pp": { "style": "FootnoteText" }, "c": [{ "k": "x", "v": 0, "r": 1, "xml": "<w:footnoteRef/>", "f": f }, { "s": " A note", "f": f }] }]);
    d["comments"] = json!([{ "id": "0", "a": "Me", "i": "M", "d": "2024-01-01T00:00:00Z", "text": "First\nSecond", "done": true }, { "id": "1", "a": "You", "i": "Y", "d": "", "text": "Reply", "parent": "0" }, { "id": "9", "a": "", "i": "", "d": "", "text": "nowhere" }]);
    d["nums"]["1"] = json!({ "levels": [{ "fmt": "decimal", "text": "%1.", "start": 1, "pp": { "left": 36, "first": -18 }, "rp": {} }, { "fmt": "bullet", "text": "•", "start": 1, "pp": { "left": 72, "first": -18 }, "rp": { "font": "Arial" } }], "over": { "0": 5 } });
    d["bg"] = "#fff8e7".into();
    d["settings"]["track"] = true.into();
    d["styles"].as_array_mut().unwrap().push(json!({ "id": "GridTable4", "name": "Grid Table 4", "type": "t", "based": "TableNormal", "pp": {}, "rp": {}, "tbl": { "band": 1, "all": { "bdr": { "top": { "v": "single", "s": 0.5, "c": "#111111", "p": 0 } } }, "fr": { "shd": "#0b6370", "rp": { "b": true, "color": "#ffffff" } } } }));
    let (q, e) = again(&p, &d);
    let one = &e["body"][0]["c"][0];
    assert_eq!((one["s"].as_str(), &one["f"]["size"], one["f"]["u"].as_str(), &one["f"]["cm"], one["f"]["ins"]["a"].as_str()), (Some("one\ttwo"), &json!(10.5), Some("double"), &json!(["0", "1"]), Some("Me")));
    assert_eq!((&e["body"][0]["pp"]["num"], &e["body"][0]["pp"]["tabs"], &e["body"][0]["pp"]["bdr"]["bottom"]["c"]), (&json!(1), &json!([{ "p": 100.0, "v": "right", "l": "dot" }]), &json!("#ff0000")));
    assert_eq!((e["body"][0]["c"][2]["instr"].as_str(), e["body"][0]["c"][3]["f"]["link"]["to"].as_str(), e["body"][0]["c"][4]["f"]["del"]["a"].as_str()), (Some("PAGE"), Some("https://example.com"), Some("Me")));
    let img = &e["body"][1]["c"][0];
    assert_eq!((img["wrap"].as_str(), img["alt"].as_str(), img["bc"].as_str(), &img["w"], img["src"].as_str()), (Some("left"), Some("a < b & \"c\""), Some("#00ff00"), &json!(100.0), Some(src.as_str())));
    assert_eq!((&e["body"][1]["sect"]["land"], &e["body"][1]["sect"]["cols"]), (&json!(true), &json!(2.0)));
    let head = e["body"][1]["sect"]["hdr"]["default"].as_str().unwrap();
    assert_eq!((e["hf"][head][0]["c"][0]["text"].as_str(), e["hf"][head][0]["c"][1]["s"].as_str()), (Some("DRAFT \"1\""), Some("Top")));
    assert_eq!(e["body"][2]["rows"][0]["cells"][0]["cp"]["shd"], "#eeeeee");
    assert_eq!(e["body"][3]["t"], "p", "a paragraph follows a last table");
    assert_eq!((e["fn"]["1"][0]["c"][1]["s"].as_str(), e["comments"].as_array().unwrap().len(), e["comments"][0]["text"].as_str(), &e["comments"][0]["done"], e["comments"][1]["parent"].as_str()), (Some(" A note"), 2, Some("First\nSecond"), &json!(true), Some("0")));
    assert_eq!((&e["nums"]["1"]["levels"][0]["start"], &e["bg"], &e["settings"]["track"]), (&json!(5), &json!("#fff8e7"), &json!(true)));
    let st = e["styles"].as_array().unwrap().iter().find(|s| s["id"] == "GridTable4").unwrap();
    assert_eq!((&st["tbl"]["fr"]["shd"], &st["tbl"]["fr"]["rp"]["b"]), (&json!("#0b6370"), &json!(true)));
    let types = String::from_utf8_lossy(&q.parts["[Content_Types].xml"]).into_owned();
    for t in ["comments+xml", "footnotes+xml", "header+xml", "numbering+xml", "commentsExtended+xml", "Extension=\"png\""] { assert!(types.contains(t), "{t}"); }
    // Every relationship used in the document exists.
    let (rels, text) = (q.rels("word/document.xml"), String::from_utf8_lossy(&q.parts["word/document.xml"]).into_owned());
    for id in text.split("r:id=\"").skip(1).chain(text.split("r:embed=\"").skip(1)).map(|s| s.split('"').next().unwrap()) { assert!(rels.iter().any(|r| r.id == id), "{id}"); }
    let ids: Vec<&str> = text.split("<wp:docPr id=\"").skip(1).map(|s| s.split('"').next().unwrap()).collect();
    assert!(ids.len() == 2 && ids[0] != ids[1]);
}

#[test]
fn styles_and_defaults_change_in_place() {
    let p = word_file(&body());
    let mut d = read(&p).unwrap();
    let i = d["styles"].as_array().unwrap().iter().position(|s| s["id"] == "Heading1").unwrap();
    d["styles"][i]["rp"]["color"] = "#ff0000".into();
    d["styles"][i]["pp"]["before"] = json!(30);
    d["defaults"]["rp"]["font"] = "Georgia".into();
    let (q, e) = again(&p, &d);
    assert_eq!((&e["styles"][i]["rp"]["color"], &e["styles"][i]["pp"]["before"], &e["defaults"]["rp"]["font"]), (&json!("#ff0000"), &json!(30.0), &json!("Georgia")));
    let s = part(&q, "word/styles.xml");
    let h = s.all("w:style").find(|s| s.attr("w:styleId") == Some("Heading1")).unwrap();
    assert!(h.get("w:pPr").unwrap().get("w:keepNext").is_some() && h.at("w:rPr/w:rFonts").unwrap().attr("w:asciiTheme") == Some("majorHAnsi"));
    assert_eq!(s.elements().next().unwrap().name, "w:docDefaults");
}

#[test]
fn moved_content_takes_its_links_along() {
    let p = word_file(&body());
    let mut d = read(&p).unwrap();
    let pic = json!([{ "t": "p", "pp": {}, "c": [{ "k": "x", "v": 1, "r": 1, "xml": "<w:object><v:imagedata r:id=\"rId20\"/></w:object>", "part": "word/document.xml", "f": {} }] }]);
    d["hf"]["word/header1.xml"] = pic;
    let q = write(&p, &d).unwrap();
    let r = q.rels("word/header1.xml");
    assert_eq!(r[0].target, "word/media/image1.png");
    assert!(String::from_utf8_lossy(&q.parts["word/header1.xml"]).contains(&r[0].id));
}

#[test]
fn macros_stay_unless_the_kind_of_file_cannot_hold_them() {
    let mut p = word_file("<w:p><w:r><w:t>Text</w:t></w:r></w:p>");
    let bin: Vec<u8> = (0..=255).cycle().take(3000).collect();
    let ms = "http://schemas.microsoft.com/office/2006/relationships/";
    p.set_type("word/document.xml", "application/vnd.ms-word.document.macroEnabled.main+xml");
    p.set_default_type("bin", "application/vnd.ms-office.vbaProject");
    p.set_type("word/vbaData.xml", "application/vnd.ms-word.vbaData+xml");
    p.parts.insert("word/vbaProject.bin".into(), bin.clone());
    p.parts.insert("word/vbaData.xml".into(), b"<wne:vbaSuppData/>".to_vec());
    p.add_rel("word/document.xml", &format!("{ms}vbaProject"), "word/vbaProject.bin", false);
    p.add_rel("word/vbaProject.bin", &format!("{ms}wordVbaData"), "word/vbaData.xml", false);
    let mut d = read(&p).unwrap();
    d["body"][0]["c"][0]["s"] = "Changed".into();
    let mut q = write(&p, &d).unwrap();
    set_kind(&mut q, "docm").unwrap();
    let q = Package::from_bytes(q.to_bytes().unwrap()).unwrap();
    assert!(has_macros(&q) && q.parts["word/vbaProject.bin"] == bin);
    for n in ["word/vbaData.xml", "word/_rels/vbaProject.bin.rels", "[Content_Types].xml"] { assert!(q.parts[n] == p.parts[n], "{n}"); }
    assert_eq!(p.rels("word/document.xml"), q.rels("word/document.xml"));
    let types = |p: &Package| String::from_utf8(p.parts["[Content_Types].xml"].clone()).unwrap();
    let mut t = q.clone();
    set_kind(&mut t, "dotm").unwrap();
    assert!(has_macros(&t) && types(&t).contains("template.macroEnabledTemplate.main+xml"));
    set_kind(&mut t, "docx").unwrap();
    assert!(!has_macros(&t) && !t.parts.keys().any(|n| n.contains("vba")) && !types(&t).contains("macro") && !types(&t).contains("vba"));
    assert_eq!(read(&t).unwrap()["body"][0]["c"][0]["s"], "Changed");
}

#[test]
fn odd_files_do_not_panic() {
    assert!(read(&Package::default()).is_err());
    for b in ["", "<w:p><w:r><w:fldChar/></w:r></w:p>", "<w:tbl/>", "<w:tbl><w:tr/></w:tbl>", "<w:sdt/>", "<w:p><w:commentRangeStart w:id=\"1\"/></w:p>", "<w:p><w:r><w:drawing/></w:r><w:r><w:pict/></w:r><w:r><w:sym/></w:r></w:p>",
        "<w:p><w:pPr><w:ind w:left=\"NaN\"/><w:spacing w:line=\"-5\"/><w:numPr/></w:pPr><w:hyperlink/><w:ins/></w:p>", "<w:bookmarkStart w:id=\"1\" w:name=\"é\"/>", "<w:p><w:r><w:t>ăîșț 😀 &lt;b&gt;</w:t></w:r></w:p>"] {
        let p = word_file(b);
        let d = read(&p).unwrap_or_else(|e| panic!("{b}: {e}"));
        let q = write(&p, &d).unwrap();
        assert_eq!(read(&q).unwrap()["body"].to_string().contains('😀'), b.contains('😀'));
    }
    for d in [json!({}), json!({ "body": 5, "hf": [] }), json!({ "body": [{ "t": "p", "c": [{ "k": "img" }, { "k": "fld" }, { "k": "note" }, { "s": 3 }] }, { "t": "t" }, {}] })] { let _ = write(&blank(), &d); }
}

/// Set DOCX_IN to a file to see what a trip through the program changes in it. DOCX_BACK is where the result goes.
#[test]
fn a_given_file_keeps_everything() {
    let Ok(path) = std::env::var("DOCX_IN") else { return };
    let p = Package::open(std::path::Path::new(&path)).unwrap();
    let q = write(&p, &read(&p).unwrap()).unwrap();
    if let Ok(path) = std::env::var("DOCX_BACK") { q.save(std::path::Path::new(&path)).unwrap(); }
    for (n, b) in &p.parts {
        let Some(c) = q.parts.get(n) else { println!("{n} is gone"); continue };
        if b == c { continue; }
        let (Ok(a), Ok(b)) = (Xml::parse(b), Xml::parse(c)) else { println!("{n} changed"); continue };
        let (a, b) = (show(&a), show(&b));
        let (a, b): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] { i += 1; j += 1; continue; }
            let (di, dj) = (0..60).flat_map(|s| (0..=s).map(move |k| (k, s - k))).find(|(x, y)| i + x < a.len() && j + y < b.len() && a[i + x..].iter().take(3).eq(b[j + y..].iter().take(3))).unwrap_or((a.len() - i, b.len() - j));
            for l in &a[i..i + di] { println!("{n} - {l}"); }
            for l in &b[j..j + dj] { println!("{n} + {l}"); }
            i += di; j += dj;
        }
    }
}
