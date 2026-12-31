use ooxml::Package;
use pagewell_engine::{blank, read, write};
use serde_json::{json, Value};

fn text(p: &Package, n: &str) -> String { String::from_utf8(p.parts[n].clone()).unwrap() }
fn book() -> Value { json!({ "tag": "Smi20", "type": "Book", "f": { "Title": "Quiet Rivers & more", "Year": "2020" }, "authors": [["Smith", "John", "Q."], ["Brown", "Ann", ""]], "editors": [] }) }

#[test]
fn sources_are_written_read_and_changed() {
    let p = blank();
    let mut d = read(&p).unwrap();
    assert_eq!(d["cites"], json!({ "style": "APA", "list": [] }));
    assert!(!write(&p, &d).unwrap().parts.keys().any(|k| k.starts_with("customXml")));
    d["cites"] = json!({ "style": "MLA", "list": [book(), { "tag": "Web1", "type": "InternetSite", "f": { "Title": "Counts" }, "authors": [], "editors": [["Moss", "Ned", ""]], "corp": "City" }] });
    let q = write(&p, &d).unwrap();
    let mut e = read(&q).unwrap();
    for (i, k) in [(0, "authors"), (0, "f"), (1, "corp"), (1, "editors"), (1, "type")] { assert_eq!(e["cites"]["list"][i][k], d["cites"]["list"][i][k]); }
    assert_eq!(e["cites"]["style"], "MLA");
    assert!(write(&q, &e).unwrap().parts["customXml/item1.xml"] == q.parts["customXml/item1.xml"], "nothing changed");

    // What Pagewell has no field for survives an edit of the source.
    let x = text(&q, "customXml/item1.xml").replacen("<b:Title>", "<b:LCID>2057</b:LCID><b:Extra><b:In>1</b:In></b:Extra><b:Title>", 1);
    let mut q = q;
    q.parts.insert("customXml/item1.xml".into(), x.into_bytes());
    e = read(&q).unwrap();
    e["cites"]["list"][0]["f"]["Title"] = "Changed".into();
    e["cites"]["list"][0]["f"].as_object_mut().unwrap().remove("Year");
    e["cites"]["list"].as_array_mut().unwrap().pop();
    let r = write(&q, &e).unwrap();
    let x = text(&r, "customXml/item1.xml");
    assert!(x.contains("<b:LCID>2057</b:LCID><b:Extra><b:In>1</b:In></b:Extra><b:Title>Changed</b:Title>") && !x.contains("Year") && !x.contains("Web1"), "{x}");
    assert_eq!(r.parts.keys().filter(|k| k.starts_with("customXml/item")).count(), 2);
}

#[test]
fn fields_in_controls_and_index_entries_come_back() {
    let p = blank();
    let mut d = read(&p).unwrap();
    d["wraps"] = json!({ "n1": "<w:sdt><w:sdtPr><w:id w:val=\"77\"/><w:citation/></w:sdtPr></w:sdt>" });
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "s": "Rivers ", "f": {} }, { "k": "fld", "instr": "CITATION Smi20 \\l 2057", "text": "(Smith, 2020)", "f": { "w": ["n1"] } }, { "k": "fld", "instr": "XE \"rivers:quiet\"", "text": "", "f": {} }] }]);
    let q = write(&p, &d).unwrap();
    let x = text(&q, "word/document.xml");
    assert!(x.contains("<w:citation/></w:sdtPr><w:sdtContent><w:r><w:fldChar") && x.matches("\"separate\"").count() == 1, "{x}");
    let e = read(&q).unwrap();
    let c = &e["body"][0]["c"];
    assert_eq!((c[1]["text"].as_str(), c[2]["instr"].as_str(), c[2]["text"].as_str()), (Some("(Smith, 2020)"), Some("XE \"rivers:quiet\""), Some("")));
}
