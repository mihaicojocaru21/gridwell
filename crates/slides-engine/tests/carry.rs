use slidewell_engine::{add_media, blank, carry, Package};

/// A deck whose chart has a workbook of its own, as PowerPoint makes them.
fn with_chart(book: &[u8]) -> Package {
    let mut p = blank();
    p.parts.insert("ppt/charts/chart1.xml".into(), b"<c:chartSpace/>".to_vec());
    p.set_type("ppt/charts/chart1.xml", "application/vnd.openxmlformats-officedocument.drawingml.chart+xml");
    p.parts.insert("ppt/embeddings/book1.xlsx".into(), book.to_vec());
    p.set_default_type("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
    p.add_rel("ppt/charts/chart1.xml", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package", "ppt/embeddings/book1.xlsx", false);
    p
}

#[test]
fn pictures_and_charts_move_without_replacing_others() {
    let (mut from, mut to) = (with_chart(b"theirs"), with_chart(b"ours"));
    let a = add_media(&mut from, "png", b"picture a".to_vec()).unwrap();
    let b = add_media(&mut to, "png", b"picture b".to_vec()).unwrap();
    assert_eq!(a, b);
    let data = format!(r#"{{"els":[{{"pic":{{"media":"{a}"}}}},{{"chart":{{"part":"ppt/charts/chart1.xml"}}}}],"from":"ppt/slides/slide1.xml"}}"#);
    let file = Package::from_bytes(carry::pack(&from, &data).to_bytes().unwrap()).unwrap();
    let out = carry::unpack(&mut to, &file, &data);
    assert!(out.contains("ppt/slides/slide1.xml") && !out.contains(&a) && !out.contains("chart1.xml"), "{out}");
    assert_eq!(to.parts[&b], b"picture b");
    let find = |k: &str| { let i = out.find(k).unwrap(); out[i..].split('"').next().unwrap().to_string() };
    assert_eq!(to.parts[&find("ppt/media/")], b"picture a");
    let rels = to.rels(&find("ppt/charts/"));
    assert_eq!(to.parts[&rels[0].target], b"theirs");
    assert_eq!(to.parts["ppt/embeddings/book1.xlsx"], b"ours");
    // Pasting again adds nothing.
    let n = to.parts.keys().filter(|k| k.contains("media")).count();
    carry::unpack(&mut to, &file, &data);
    assert_eq!(to.parts.keys().filter(|k| k.contains("media")).count(), n);
}
