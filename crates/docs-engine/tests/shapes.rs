//! Text boxes and shapes that Word made or that were drawn here.
use pagewell_engine::{blank, read, write};
use serde_json::{json, Value};

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#;
const BOX: &str = r#"<w:p><w:r><w:t>Before</w:t></w:r><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor distT="45720" distB="45720" distL="114300" distR="114300" simplePos="0" relativeHeight="251659264" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="column"><wp:posOffset>1270000</wp:posOffset></wp:positionH><wp:positionV relativeFrom="paragraph"><wp:posOffset>254000</wp:posOffset></wp:positionV><wp:extent cx="2540000" cy="1270000"/><wp:effectExtent l="0" t="0" r="19050" b="14605"/><wp:wrapSquare wrapText="bothSides"/><wp:docPr id="217" name="Text Box 2"/><wp:cNvGraphicFramePr/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="bg1"/></a:solidFill><a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln></wps:spPr><wps:txbx><w:txbxContent><w:p><w:r><w:t>Boxed</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr rot="0" vert="horz" anchor="ctr"/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent></w:r></w:p>"#;

fn file(body: &str) -> ooxml::Package {
    let mut p = blank();
    p.parts.insert("word/document.xml".into(), format!("{HEAD}<w:document {NS}><w:body>{body}<w:sectPr/></w:body></w:document>").into_bytes());
    p
}
fn main(p: &ooxml::Package) -> String { String::from_utf8(p.parts["word/document.xml"].clone()).unwrap() }
fn shape(d: &Value) -> &Value { d["body"][0]["c"].as_array().unwrap().iter().find(|i| i["k"] == "shp").unwrap() }

#[test]
fn a_text_box_from_word_can_be_changed() {
    let p = file(BOX);
    let mut d = read(&p).unwrap();
    let s = shape(&d).clone();
    assert_eq!((s["geo"].as_str(), s["w"].as_f64(), s["x"].as_f64(), s["wrap"].as_str(), s["fill"].as_str(), s["va"].as_str()), (Some("rect"), Some(200.0), Some(100.0), Some("left"), Some("#ffffff"), Some("ctr")));
    let id = s["box"].as_str().unwrap();
    assert_eq!(d["box"][id][0]["c"][0]["s"], "Boxed");
    // Nothing changed: Word's own XML stays, with the copy for old programs. Numbers that the window gives to blocks do not count.
    d["box"][id][0]["id"] = 77.into();
    assert!(main(&write(&p, &d).unwrap()).contains("mc:Fallback"));
    // New words, place and colour.
    d["box"][id][0]["c"][0]["s"] = "Changed".into();
    let i = &mut d["body"][0]["c"][1];
    (i["x"], i["y"], i["fill"], i["w"]) = (12.5.into(), 40.into(), "#ffeecc".into(), 250.into());
    let q = write(&p, &d).unwrap();
    let x = main(&q);
    assert!(!x.contains("Boxed") && !x.contains("mc:Fallback") && x.contains("FFEECC") && x.contains(r#"txBox="1""#));
    let e = read(&q).unwrap();
    let s = shape(&e);
    assert_eq!((s["x"].as_f64(), s["y"].as_f64(), s["w"].as_f64(), s["fill"].as_str(), s["bc"].as_str()), (Some(12.5), Some(40.0), Some(250.0), Some("#ffeecc"), Some("#000000")));
    assert_eq!(e["box"][s["box"].as_str().unwrap()][0]["c"][0]["s"], "Changed");
}

/// Word itself allows no comments in text boxes and ignores them. Files from other programs may have them, and they stay.
#[test]
fn comments_in_text_boxes_stay() {
    let mut p = file(&BOX.replace("<w:r><w:t>Boxed</w:t></w:r>", r#"<w:commentRangeStart w:id="3"/><w:r><w:t>Boxed</w:t></w:r><w:commentRangeEnd w:id="3"/><w:r><w:commentReference w:id="3"/></w:r>"#));
    p.parts.insert("word/comments.xml".into(), format!(r#"{HEAD}<w:comments {NS}><w:comment w:id="3" w:author="Ana"><w:p><w:r><w:t>Inside</w:t></w:r></w:p></w:comment></w:comments>"#).into_bytes());
    p.add_rel("word/document.xml", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments", "word/comments.xml", false);
    let mut d = read(&p).unwrap();
    let id = shape(&d)["box"].as_str().unwrap().to_string();
    assert_eq!((d["comments"][0]["text"].as_str(), &d["box"][&id][0]["c"][0]["f"]["cm"]), (Some("Inside"), &json!(["3"])));
    let e = read(&write(&p, &d).unwrap()).unwrap();
    assert_eq!(e["comments"].as_array().unwrap().len(), 1, "nothing changed");
    // Answered and resolved.
    d["comments"][0]["done"] = true.into();
    d["comments"].as_array_mut().unwrap().push(json!({ "id": "4", "a": "Me", "i": "M", "d": "", "text": "Answer", "parent": "3" }));
    d["box"][&id][0]["c"][0]["f"]["cm"] = json!(["3", "4"]);
    let q = write(&p, &d).unwrap();
    let e = read(&q).unwrap();
    assert_eq!((&e["comments"][0]["done"], e["comments"][1]["parent"].as_str()), (&json!(true), Some("3")));
    for n in ["commentRangeStart", "commentRangeEnd", "commentReference"] { assert_eq!(main(&q).matches(n).count(), 2, "{n}"); }
    // Deleted.
    d["comments"] = json!([]);
    d["box"][&id][0]["c"][0]["f"] = json!({});
    let q = write(&p, &d).unwrap();
    assert!(read(&q).unwrap()["comments"] == json!([]) && !main(&q).contains("comment"));
}

#[test]
fn new_shapes_are_written() {
    let p = blank();
    let mut d = read(&p).unwrap();
    let shp = |b: &str, more: Value| { let mut v = json!({ "k": "shp", "box": b, "geo": "star5", "w": 100, "h": 80, "wrap": "front", "x": -5, "y": 10, "hf": "column", "vf": "paragraph", "fill": "#0b6370", "bc": "#000000", "bw": 1, "f": {} }); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v };
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [shp("a", json!({ "rot": 30 })), shp("b", json!({ "geo": "straightConnector1", "h": 0, "tail": true, "fv": true })), shp("c", json!({ "geo": "rect", "wrap": "right", "x": null, "y": null })), { "s": "text", "f": {} }] }]);
    d["box"] = json!({ "a": [{ "t": "p", "pp": {}, "c": [{ "s": "Star", "f": { "b": true } }] }], "b": [], "c": [{ "t": "p", "pp": {}, "c": [] }] });
    let e = read(&write(&p, &d).unwrap()).unwrap();
    let c = e["body"][0]["c"].as_array().unwrap();
    assert_eq!((c[0]["geo"].as_str(), c[0]["x"].as_f64(), c[0]["rot"].as_f64(), c[0]["bw"].as_f64()), (Some("star5"), Some(-5.0), Some(30.0), Some(1.0)));
    assert_eq!((c[1]["tail"].as_bool(), c[1]["fv"].as_bool(), c[1]["h"].as_f64()), (Some(true), Some(true), Some(0.0)));
    assert_eq!((c[2]["wrap"].as_str(), c[2]["geo"].as_str()), (Some("right"), Some("rect")));
    assert_eq!(e["box"]["s1"][0]["c"][0]["s"], "Star");
    // Freely placed with the text beside it.
    d["body"][0]["c"] = json!([shp("a", json!({ "wrap": "left", "x": 60, "y": 25 }))]);
    let e = read(&write(&p, &d).unwrap()).unwrap();
    assert_eq!((shape(&e)["wrap"].as_str(), shape(&e)["x"].as_f64(), shape(&e)["y"].as_f64(), shape(&e)["ha"].is_null()), (Some("left"), Some(60.0), Some(25.0), true));
}

fn chart(d: &Value, n: usize) -> &Value { d["body"][0]["c"].as_array().unwrap().iter().filter(|i| i["k"] == "chart").nth(n).unwrap() }
fn column() -> Value {
    json!({ "k": "chart", "w": 300, "h": 200, "wrap": "inline", "alt": "Sales", "f": {}, "chart": { "kind": "column", "group": "stacked", "title": "Sales", "legend": "b", "labels": "v", "grid": true, "ytitle": "Tons", "cats": ["North", "South"],
        "series": [{ "name": "A", "vals": [1, 2.5] }, { "name": "B", "vals": [null, -4], "c": "#aa00aa" }] } })
}

#[test]
fn charts_are_written_and_read_back() {
    let p = blank();
    let mut d = read(&p).unwrap();
    for (kind, group) in [("column", "clustered"), ("column", "percent"), ("bar", "stacked"), ("line", "clustered"), ("line", "stacked"), ("area", "clustered"), ("area", "percent"), ("pie", "clustered"), ("doughnut", "clustered")] {
        let mut c = column();
        (c["chart"]["kind"], c["chart"]["group"]) = (kind.into(), group.into());
        d["body"] = json!([{ "t": "p", "pp": {}, "c": [c.clone()] }]);
        let e = read(&write(&p, &d).unwrap()).unwrap();
        let g = &chart(&e, 0)["chart"];
        for k in ["kind", "group", "title", "legend", "labels", "cats"] { assert_eq!(g[k], c["chart"][k], "{kind} {group} {k}"); }
        assert_eq!((g["series"][0]["name"].as_str(), g["series"][0]["vals"][1].as_f64(), g["series"][1]["vals"][0].is_null()), (Some("A"), Some(2.5), true));
        if !matches!(kind, "pie" | "doughnut") { assert_eq!((g["ytitle"].as_str(), g["grid"].as_bool(), g["series"][1]["c"].as_str()), (Some("Tons"), Some(true), Some("#aa00aa"))); }
    }
}

#[test]
fn a_chart_changes_only_where_it_was_edited() {
    let p = blank();
    let mut d = read(&p).unwrap();
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [column()] }]);
    let mut p = write(&p, &d).unwrap();
    let part = "word/charts/chart1.xml";
    let text = |p: &ooxml::Package, n: &str| String::from_utf8(p.parts[n].clone()).unwrap();
    // A look that Pagewell does not know, and a workbook with a table and a second sheet, as Word makes them.
    let x = text(&p, part).replacen("<c:invertIfNegative val=\"0\"/>", "<c:invertIfNegative val=\"0\"/><c:pictureOptions><c:applyToFront/></c:pictureOptions>", 1);
    p.parts.insert(part.into(), x.into_bytes());
    let book = p.rels(part).into_iter().find(|r| r.kind.ends_with("/package")).unwrap().target;
    let mut b = ooxml::Package::from_bytes(p.parts[&book].clone()).unwrap();
    b.parts.insert("xl/tables/table1.xml".into(), br#"<table ref="A1:C3"><tableColumns count="3"><tableColumn id="1" name=" "/><tableColumn id="2" name="A"/><tableColumn id="3" name="B"/></tableColumns></table>"#.to_vec());
    b.add_rel("xl/worksheets/sheet1.xml", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/table", "xl/tables/table1.xml", false);
    b.parts.insert("xl/worksheets/sheet2.xml".into(), b"<worksheet/>".to_vec());
    p.parts.insert(book.clone(), b.to_bytes().unwrap());

    let mut d = read(&p).unwrap();
    let q = write(&p, &d).unwrap();
    assert!(q.parts[part] == p.parts[part] && q.parts[&book] == p.parts[&book], "nothing changed");
    // A new row and series, and the second series gone.
    let c = &mut d["body"][0]["c"][0]["chart"];
    c["cats"] = json!(["North", "South", "East"]);
    c["series"][0]["vals"] = json!([1, 2.505, 3]);
    c["series"][1] = json!({ "name": "New", "vals": [7, 8, 9] });
    let q = write(&p, &d).unwrap();
    let e = read(&q).unwrap();
    assert_eq!((chart(&e, 0)["chart"]["series"][0]["vals"][1].as_f64(), chart(&e, 0)["chart"]["series"][1]["name"].as_str()), (Some(2.505), Some("New")));
    assert!(text(&q, part).contains("applyToFront"));
    let b = ooxml::Package::from_bytes(q.parts[&book].clone()).unwrap();
    assert!(b.parts.contains_key("xl/worksheets/sheet2.xml") && text(&b, "xl/tables/table1.xml").contains(r#"ref="A1:C4""#) && text(&b, "xl/tables/table1.xml").contains(r#"name="New""#));
    let s = text(&b, "xl/worksheets/sheet1.xml");
    assert!(s.contains("2.505") && s.contains("East") && s.contains(r#"<c r="C4"><v>9</v></c>"#) && !s.contains("-4"), "{s}");
    // A copy of the chart gets parts of its own.
    let i = d["body"][0]["c"][0].clone();
    d["body"][0]["c"].as_array_mut().unwrap().push(i);
    d["body"][0]["c"][1]["chart"]["title"] = "Copy".into();
    let q = write(&p, &d).unwrap();
    let e = read(&q).unwrap();
    assert_eq!((chart(&e, 0)["chart"]["title"].as_str(), chart(&e, 1)["chart"]["title"].as_str()), (Some("Sales"), Some("Copy")));
    let books: Vec<String> = [0, 1].iter().map(|n| q.rels(chart(&e, *n)["chart"]["part"].as_str().unwrap()).into_iter().find(|r| r.kind.ends_with("/package")).unwrap().target).collect();
    assert!(books[0] != books[1] && books.iter().all(|b| q.parts.contains_key(b)));
}

#[test]
fn inserted_and_deleted_rows_are_marked() {
    let p = blank();
    let mut d = read(&p).unwrap();
    let who = json!({ "a": "Ana", "d": "2026-01-02T03:04:05Z" });
    let row = |rp: Value| json!({ "rp": rp, "cells": [{ "cp": {}, "c": [{ "t": "p", "pp": {}, "c": [{ "s": "x", "f": {} }] }] }] });
    d["body"] = json!([{ "t": "t", "tp": {}, "grid": [100], "rows": [row(json!({ "ins": who, "h": 20 })), row(json!({ "del": who })), row(json!({}))] }, { "t": "p", "pp": {}, "c": [] }]);
    let q = write(&p, &d).unwrap();
    let mut e = read(&q).unwrap();
    let r = &e["body"][0]["rows"];
    assert!(r[0]["rp"]["ins"] == who && r[1]["rp"]["del"] == who && r[2]["rp"]["ins"].is_null());
    e["body"][0]["rows"][0]["rp"].as_object_mut().unwrap().remove("ins");
    let e = read(&write(&q, &e).unwrap()).unwrap();
    assert!(e["body"][0]["rows"][0]["rp"]["ins"].is_null() && e["body"][0]["rows"][0]["rp"]["h"] == 20.0 && e["body"][0]["rows"][1]["rp"]["del"] == who);
}
