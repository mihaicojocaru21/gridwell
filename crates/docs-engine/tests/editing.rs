//! What the everyday editing commands add to a file: page and picture settings, tab stops, text effects, formulas and protection.
use ooxml::Package;
use pagewell_engine::{add_picture, blank, read, write};
use serde_json::{json, Value};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 1, 2, 3];
fn again(p: &Package, d: &Value) -> (Package, Value) { let q = Package::from_bytes(write(p, d).unwrap().to_bytes().unwrap()).unwrap(); let v = read(&q).unwrap(); (q, v) }
fn text(p: &Package, n: &str) -> String { String::from_utf8(p.parts[n].clone()).unwrap() }
fn has(x: &str, parts: &[&str]) { for p in parts { assert!(x.contains(p), "{p} is not in {x}"); } }

#[test]
fn page_settings_come_back_and_go_away() {
    let p = blank();
    let mut d = read(&p).unwrap();
    let ln = json!({ "by": 5, "start": 3, "re": "continuous", "dist": 18.0 });
    d["sect"]["ln"] = ln.clone();
    d["settings"]["hyph"] = true.into();
    d["settings"]["tab"] = 50.0.into();
    d["settings"]["protect"] = json!({ "edit": "comments", "enforcement": "1", "algorithmName": "SHA-512", "hashValue": "aGk=", "saltValue": "aGk=", "spinCount": "100000" });
    d["body"] = json!([{ "t": "p", "pp": { "noln": true, "nohyph": true, "tabs": [{ "p": 100.0, "v": "decimal", "l": "dot" }, { "p": 200.0, "v": "clear", "l": "none" }] }, "c": [{ "s": "x", "f": { "shadow": true, "outline": true } }, { "s": "y", "f": { "emboss": true, "imprint": false } }] }]);
    let (q, e) = again(&p, &d);
    has(&text(&q, "word/document.xml"), &[r#"<w:lnNumType w:countBy="5" w:start="2" w:distance="360" w:restart="continuous"/>"#, "<w:suppressLineNumbers/>", "<w:suppressAutoHyphens/>", r#"<w:tab w:val="decimal" w:leader="dot" w:pos="2000"/>"#, "<w:outline/><w:shadow/>", r#"<w:emboss/><w:imprint w:val="0"/>"#]);
    has(&text(&q, "word/settings.xml"), &["<w:autoHyphenation/>", r#"<w:defaultTabStop w:val="1000"/>"#, r#"w:edit="comments""#, r#"w:spinCount="100000""#]);
    assert_eq!(e["sect"]["ln"], ln);
    assert_eq!(e["settings"], d["settings"]);
    for k in ["pp", "c"] { assert_eq!(e["body"][0][k], d["body"][0][k]); }
    let mut e = e;
    e["sect"]["ln"] = Value::Null; e["settings"]["hyph"] = false.into(); e["settings"].as_object_mut().unwrap().remove("protect");
    let (r, _) = again(&q, &e);
    assert!(!text(&r, "word/document.xml").contains("lnNumType"));
    for t in ["autoHyphenation", "documentProtection"] { assert!(!text(&r, "word/settings.xml").contains(t)); }
}

#[test]
fn pictures_keep_their_corrections_and_order() {
    let mut p = blank();
    let src = add_picture(&mut p, PNG.to_vec()).unwrap();
    let mut d = read(&p).unwrap();
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "k": "img", "src": src, "w": 100.0, "h": 50.0, "wrap": "front", "x": 3.0, "y": 4.0, "z": 9000, "fh": true, "lb": 20.0, "lc": -40.0, "tone": "gray", "fade": 30.0, "crop": [10.0, 0.0, 0.0, 5.0], "alt": "", "f": {} }] }]);
    let (q, e) = again(&p, &d);
    has(&text(&q, "word/document.xml"), &[r#"<a:alphaModFix amt="70000"/><a:grayscl/><a:lum bright="20000" contrast="-40000"/>"#, r#"flipH="1""#, r#"relativeHeight="9000""#, "<a:srcRect"]);
    let i = &e["body"][0]["c"][0];
    for k in ["lb", "lc", "tone", "fade", "fh", "crop"] { assert_eq!(i[k], d["body"][0]["c"][0][k], "{k}"); }
    let mut e2 = e.clone();
    for k in ["lb", "lc", "tone", "fade", "fh", "crop"] { e2["body"][0]["c"][0].as_object_mut().unwrap().remove(k); }
    let x = text(&again(&q, &e2).0, "word/document.xml");
    for t in ["a:lum", "grayscl", "alphaModFix", "flipH", "srcRect"] { assert!(!x.contains(t), "{t} is still there"); }
}

#[test]
fn formulas_and_deleted_styles() {
    let p = blank();
    let mut d = read(&p).unwrap();
    d["styles"].as_array_mut().unwrap().push(json!({ "id": "Mine", "name": "Mine", "type": "p", "based": "Normal", "custom": true, "quick": true, "pp": {}, "rp": { "b": true } }));
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "k": "fld", "instr": r##"=SUM(ABOVE) \# "#,##0.00""##, "text": "1,200.00", "f": {} }] }]);
    let (q, mut e) = again(&p, &d);
    assert_eq!(e["body"][0]["c"][0]["instr"], d["body"][0]["c"][0]["instr"]);
    assert!(text(&q, "word/styles.xml").contains(r#"w:styleId="Mine""#));
    e["styles"].as_array_mut().unwrap().retain(|s| s["id"] != "Mine");
    assert!(!text(&again(&q, &e).0, "word/styles.xml").contains(r#"w:styleId="Mine""#));
}

#[test]
fn columns_of_unequal_width() {
    let p = blank();
    let mut d = read(&p).unwrap();
    d["sect"]["cols"] = 2.into(); d["sect"]["gap"] = 36.0.into(); d["sect"]["cw"] = json!([[132.0, 36.0], [300.0, 0.0]]);
    let (q, mut e) = again(&p, &d);
    has(&text(&q, "word/document.xml"), &[r#"w:equalWidth="0""#, r#"w:num="2""#, r#"<w:col w:w="2640" w:space="720"/><w:col w:w="6000"/></w:cols>"#]);
    assert_eq!(e["sect"]["cw"], d["sect"]["cw"]);
    assert_eq!(text(&again(&q, &e).0, "word/document.xml"), text(&q, "word/document.xml"));
    e["sect"]["cols"] = 3.into(); e["sect"].as_object_mut().unwrap().remove("cw");
    let x = text(&again(&q, &e).0, "word/document.xml");
    assert!(x.contains(r#"w:num="3""#) && !x.contains("equalWidth") && !x.contains("<w:col "), "{x}");
}

#[test]
fn kerning_size() {
    let p = blank();
    let mut d = read(&p).unwrap();
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "s": "AVA", "f": { "kern": 1.0 } }, { "s": "AVA", "f": {} }] }]);
    let (q, e) = again(&p, &d);
    assert_eq!(text(&q, "word/document.xml").matches(r#"<w:kern w:val="2"/>"#).count(), 1);
    assert_eq!(e["body"][0]["c"], d["body"][0]["c"]);
}
