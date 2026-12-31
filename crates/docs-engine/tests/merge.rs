use ooxml::Package;
use pagewell_engine::{blank, detach, read, recipients, write};
use serde_json::{json, Value};

fn list(t: &[u8]) -> Value { recipients(t.to_vec()).unwrap() }

#[test]
fn separated_lists_are_read() {
    assert_eq!(list(b"\xEF\xBB\xBFName;Street\r\n\"Smith; \"\"Jo\"\"\";\"1 Way\r\nTown\"\r\n\r\nAnn\r\n"), json!({ "head": ["Name", "Street"], "rows": [["Smith; \"Jo\"", "1 Way\nTown"], ["Ann", ""]] }));
    assert_eq!(list(b"A,,A\n1,2,Caf\xE9 \x80\n"), json!({ "head": ["A", "F2", "A1"], "rows": [["1", "2", "Café €"]] }));
    assert_eq!(list(b"\xFF\xFEa\0\t\0b\0\n\x001\0\t\x002\0")["rows"], json!([["1", "2"]]));
    assert_eq!(list(b"Name\nAnn")["rows"], json!([["Ann"]]));
    assert!(recipients(vec![]).is_err());
}

#[test]
fn the_first_sheet_of_a_workbook_is_read() {
    let mut p = Package::default();
    for (n, x) in [
        ("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>"),
        ("_rels/.rels", "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"r1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"),
        ("xl/workbook.xml", "<workbook xmlns:r=\"x\"><sheets><sheet name=\"H\" state=\"hidden\" r:id=\"r9\"/><sheet name=\"S\" r:id=\"r1\"/></sheets></workbook>"),
        ("xl/_rels/workbook.xml.rels", "<Relationships><Relationship Id=\"r1\" Type=\"a/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"r2\" Type=\"a/sharedStrings\" Target=\"sharedStrings.xml\"/><Relationship Id=\"r3\" Type=\"a/styles\" Target=\"styles.xml\"/></Relationships>"),
        ("xl/sharedStrings.xml", "<sst><si><t>Name</t></si><si><r><t>An</t></r><r><t>na</t></r><rPh><t>no</t></rPh></si></sst>"),
        ("xl/styles.xml", "<styleSheet><numFmts><numFmt numFmtId=\"170\" formatCode=\"[Red]&quot;day&quot; 0\"/><numFmt numFmtId=\"171\" formatCode=\"dd/mm/yyyy\"/></numFmts><cellXfs><xf numFmtId=\"0\"/><xf numFmtId=\"14\"/><xf numFmtId=\"170\"/><xf numFmtId=\"171\"/></cellXfs></styleSheet>"),
        ("xl/worksheets/sheet1.xml", "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"inlineStr\"><is><t>Born</t></is></c><c r=\"D1\" t=\"str\"><v>Sum</v></c></row><row r=\"3\"><c r=\"A3\" t=\"s\"><v>1</v></c><c r=\"C3\" s=\"1\"><v>46386</v></c><c r=\"D3\"><v>0.30000000000000004</v></c></row><row r=\"4\"><c r=\"A4\" s=\"2\"><v>7</v></c><c r=\"C4\" s=\"3\"><v>1.5</v></c><c r=\"D4\" t=\"b\"><v>1</v></c></row></sheetData></worksheet>"),
    ] { p.parts.insert(n.into(), x.as_bytes().to_vec()); }
    assert_eq!(recipients(p.to_bytes().unwrap()).unwrap(), json!({ "head": ["Name", "F2", "Born", "Sum"], "rows": [["Anna", "", { "d": "2026-12-30" }, "0.3"], ["7", "", { "d": "1900-01-01T12:00" }, "True"]] }));
    assert!(recipients(blank().to_bytes().unwrap()).is_err());
}

#[test]
fn merge_fields_come_back_and_a_finished_merge_has_no_list() {
    let mut p = blank();
    let mut d = read(&p).unwrap();
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "s": "Dear ", "f": {} }, { "k": "fld", "instr": "MERGEFIELD First_Name", "text": "«First_Name»", "f": { "b": true } }] }]);
    p = write(&p, &d).unwrap();
    let c = &read(&p).unwrap()["body"][0]["c"][1];
    assert_eq!((&c["instr"], &c["text"], &c["f"]["b"]), (&json!("MERGEFIELD First_Name"), &json!("«First_Name»"), &json!(true)));
    let s = String::from_utf8(p.parts["word/settings.xml"].clone()).unwrap();
    let with = s.replacen("</w:settings>", "<w:mailMerge><w:mainDocumentType w:val=\"formLetters\"/></w:mailMerge></w:settings>", 1);
    p.parts.insert("word/settings.xml".into(), with.into_bytes());
    detach(&mut p).unwrap();
    assert!(!String::from_utf8(p.parts["word/settings.xml"].clone()).unwrap().contains("mailMerge"));
}

#[test]
fn an_address_block_keeps_its_lines() {
    let p = blank();
    let mut d = read(&p).unwrap();
    let instr = "ADDRESSBLOCK \\f \"<<_FIRST0_>>\n<<_CITY_>><<\n_COUNTRY_>>\" \\c 1";
    d["body"] = json!([{ "t": "p", "pp": {}, "c": [{ "k": "fld", "instr": instr, "text": "«AddressBlock»", "f": {} }] }]);
    let q = write(&p, &d).unwrap();
    assert!(String::from_utf8(q.parts["word/document.xml"].clone()).unwrap().contains("<w:br/><w:instrText xml:space=\"preserve\">&lt;&lt;_CITY_"));
    assert_eq!(read(&q).unwrap()["body"][0]["c"][0]["instr"], instr);
}
