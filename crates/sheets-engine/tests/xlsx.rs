use gridwell_engine::*;
use std::path::PathBuf;

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self { Temp(std::env::temp_dir().join(format!("gridwell-{}-{name}", std::process::id()))) }
}
impl Drop for Temp { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn patch(s: &str) -> FormatPatch { serde_json::from_str(s).unwrap() }

#[test]
fn everything_survives_saving_and_opening() {
    let file = Temp::new("round.xlsx");
    let mut w = Workbook::default();
    let inputs = ["42.5", "hello <&> \"x\"", "TRUE", "'007", "2026-12-29", "=A1*2", "=A1&\"!\"", "=1/0", "50%", "#N/A", " padded ", "$5"];
    for (i, s) in inputs.iter().enumerate() { w.set((0, 0, i as u32), s).unwrap(); }
    w.add_sheet();
    w.set((1, 0, 0), "=Sheet1!A1").unwrap();
    w.set_format(0, rect(0, 0, 0, 0), &patch(r#"{"bold":true,"italic":true,"underline":true,"align":"center","color":"C0392B","fill":"FFF2CC","num":"number","decimals":1}"#)).unwrap();
    w.set_width(0, 1, 180.0).unwrap();
    w.save(&file.0).unwrap();
    assert!(!w.is_dirty());

    let back = Workbook::open(&file.0).unwrap();
    assert!(!back.is_dirty());
    assert_eq!(back.sheet_names(), ["Sheet1", "Sheet2"]);
    for c in 0..inputs.len() as u32 {
        let k = (0, 0, c);
        assert_eq!((back.input(k), back.display(k), back.format(k)), (w.input(k), w.display(k), w.format(k)), "column {c}");
    }
    assert_eq!(back.display((1, 0, 0)), "42.5");
    assert_eq!(back.widths(0)[&1], 180.0);
}

#[test]
fn formats_can_be_removed_from_an_opened_file() {
    let file = Temp::new("unformat.xlsx");
    let mut w = Workbook::default();
    w.set((0, 0, 0), "1").unwrap();
    w.set_format(0, rect(0, 0, 0, 0), &patch(r#"{"bold":true,"underline":true,"color":"C0392B","fill":"FFF2CC","align":"right","num":"percent"}"#)).unwrap();
    w.save(&file.0).unwrap();
    let mut w = Workbook::open(&file.0).unwrap();
    w.set_format(0, rect(0, 0, 0, 0), &patch(r#"{"bold":false,"underline":false,"color":null,"fill":null,"align":null,"num":"general"}"#)).unwrap();
    w.save(&file.0).unwrap();
    assert_eq!(Workbook::open(&file.0).unwrap().format((0, 0, 0)), Format::default());
}

#[test]
fn saving_keeps_what_gridwell_does_not_understand() {
    let (a, b) = (Temp::new("foreign.xlsx"), Temp::new("foreign2.xlsx"));
    let mut book = umya_spreadsheet::new_file();
    let ws = book.sheet_mut(0).unwrap();
    ws.cell_mut("A1").set_value_number(1.0);
    ws.cell_mut("A1").style_mut().font_mut().set_name("Georgia");
    ws.cell_mut("A2").set_formula("CUBEVALUE(2)").set_formula_result_number(7.0);
    ws.cell_mut("A3").set_value_number(3.5);
    ws.cell_mut("A3").style_mut().numbering_format_mut().set_format_code("[$€-407]#,##0.000");
    ws.add_merge_cells("C1:D2");
    ws.cell_mut("B1").set_formula("A1+1");
    umya_spreadsheet::writer::xlsx::write(&book, &a.0).unwrap();

    let mut w = Workbook::open(&a.0).unwrap();
    assert_eq!((w.display((0, 1, 0)), w.display((0, 2, 0))), ("#NAME?".into(), "€3.500".into()));
    w.set((0, 0, 0), "5").unwrap();
    w.save(&b.0).unwrap();

    let book = umya_spreadsheet::reader::xlsx::read(&b.0).unwrap();
    let ws = book.sheet(0).unwrap();
    let cell = |at: &str| ws.cell(at).unwrap();
    assert_eq!(cell("A1").value(), "5");
    assert_eq!(cell("A1").style().font().unwrap().name(), "Georgia");
    assert_eq!((cell("A2").formula(), cell("A2").value().as_ref()), ("CUBEVALUE(2)", "7"));
    assert_eq!(cell("A3").style().numbering_format().unwrap().format_code(), "[$€-407]#,##0.000");
    assert_eq!(ws.merge_cells().len(), 1);
    assert_eq!((cell("B1").formula(), cell("B1").value().as_ref()), ("A1+1", "6"));
}

#[test]
fn bad_files_give_an_error() {
    let file = Temp::new("bad.xlsx");
    std::fs::write(&file.0, b"this is not a spreadsheet").unwrap();
    assert!(Workbook::open(&file.0).is_err());
    assert!(Workbook::open(&file.0.with_extension("missing")).is_err());
}

#[test]
fn structure_survives_saving_and_undo_after_saving() {
    let (a, b) = (Temp::new("shape.xlsx"), Temp::new("shape2.xlsx"));
    let mut book = umya_spreadsheet::new_file();
    let ws = book.sheet_mut(0).unwrap();
    for r in 1..=6u32 { ws.cell_mut((1, r)).set_value_number(f64::from(r)); }
    ws.cell_mut("A5").style_mut().font_mut().set_name("Georgia");
    ws.add_merge_cells("D5:E5");
    book.new_sheet("Other").unwrap().cell_mut("A5").set_value_number(50.0);
    umya_spreadsheet::writer::xlsx::write(&book, &a.0).unwrap();

    let mut w = Workbook::open(&a.0).unwrap();
    w.insert(0, true, 2, 2).unwrap();
    w.delete(0, true, 0, 1).unwrap();
    w.rename_sheet(1, "Other one").unwrap();
    w.add_sheet();
    w.set((2, 0, 0), "='Other one'!A5").unwrap();
    w.save(&b.0).unwrap();
    let back = Workbook::open(&b.0).unwrap();
    let col = |w: &Workbook, s| (0..8).map(|r| w.display((s, r, 0))).collect::<Vec<_>>();
    assert_eq!(col(&back, 0), ["2", "", "", "3", "4", "5", "6", ""]);
    assert_eq!(col(&back, 1), ["", "", "", "", "50", "", "", ""]); // rows on other sheets stay put
    assert_eq!((back.sheet_names(), back.display((2, 0, 0))), (vec!["Sheet1".into(), "Other one".into(), "Sheet2".to_string()], "50".into()));
    let raw = umya_spreadsheet::reader::xlsx::read(&b.0).unwrap();
    assert_eq!(raw.sheet(0).unwrap().cell("A6").unwrap().style().font().unwrap().name(), "Georgia");
    assert_eq!(raw.sheet(0).unwrap().merge_cells()[0].range(), "D6:E6");

    while w.can_undo() { w.undo(); }
    w.save(&b.0).unwrap();
    let back = Workbook::open(&b.0).unwrap();
    assert_eq!((col(&back, 0), back.sheet_names()), (col(&Workbook::open(&a.0).unwrap(), 0), vec!["Sheet1".into(), "Other".to_string()]));
}

#[test]
fn view_settings_and_charts_survive() {
    let file = Temp::new("view.xlsx");
    let mut w = Workbook::default();
    for (r, row) in [["", "2025", "2026"], ["North", "1", "2"], ["South", "3", "4"], ["East", "5", "6"]].iter().enumerate() {
        for (c, s) in row.iter().enumerate() { w.set((0, r as u32, c as u32), s).unwrap(); }
    }
    w.set((0, 9, 9), "12 lei").unwrap();
    w.set_format(0, rect(1, 1, 2, 2), &patch(r#"{"border":"outline","num":"currency","symbol":"€"}"#)).unwrap();
    w.rename_sheet(0, "Sales 2026").unwrap();
    w.set_freeze(0, 1, 1).unwrap();
    w.toggle_filter(0, rect(1, 0, 1, 0)).unwrap();
    w.set_filter(0, 0, ["South".to_string()].into()).unwrap();
    for (i, kind) in [ChartKind::Column, ChartKind::Bar, ChartKind::Line, ChartKind::Area, ChartKind::Pie].into_iter().enumerate() {
        w.set_chart(0, None, Chart { kind, title: format!("Chart {i}"), data: rect(0, 0, 3, if kind == ChartKind::Pie { 1 } else { 2 }), r: 6 + i as u32, c: 1, dx: 7, dy: 3, w: 480, h: 280, ..Chart::default() }).unwrap();
    }
    w.save(&file.0).unwrap();
    let check = |w: &Workbook, b: &Workbook| {
        let (x, y) = (w.sheet_info(0), b.sheet_info(0));
        assert_eq!((y.hidden, y.freeze, y.filter.unwrap().rect), (x.hidden, x.freeze, x.filter.unwrap().rect));
        assert_eq!(y.charts, x.charts);
        for k in [(0, 1, 1), (0, 2, 2), (0, 9, 9)] { assert_eq!((b.format(k), b.display(k)), (w.format(k), w.display(k))); }
    };
    let mut back = Workbook::open(&file.0).unwrap();
    check(&w, &back);
    // Saving again must not duplicate or lose anything, and removals must stick.
    back.save(&file.0).unwrap();
    let mut back = Workbook::open(&file.0).unwrap();
    check(&w, &back);
    back.delete_chart(0, 0).unwrap();
    back.set_freeze(0, 0, 0).unwrap();
    back.toggle_filter(0, rect(0, 0, 0, 0)).unwrap();
    back.save(&file.0).unwrap();
    let i = Workbook::open(&file.0).unwrap().sheet_info(0);
    assert_eq!((i.charts.len(), i.freeze, i.filter.is_none(), i.hidden.is_empty()), (4, (0, 0), true, true));
}

#[test]
fn changing_the_first_shared_formula_keeps_the_others() {
    use umya_spreadsheet::{structs::CellFormula, CellFormulaValues};
    let file = Temp::new("shared.xlsx");
    let mut book = umya_spreadsheet::new_file();
    let ws = book.sheet_mut(0).unwrap();
    for r in 1..=3u32 {
        ws.cell_mut((1, r)).set_value_number(f64::from(r));
        let mut f = CellFormula::default();
        f.set_formula_type(CellFormulaValues::Shared);
        f.set_shared_index(0);
        if r == 1 { f.set_text("A1*10"); f.set_reference("B1:B3"); }
        ws.cell_mut((2, r)).cell_value_mut().set_formula_obj(f);
    }
    umya_spreadsheet::writer::xlsx::write(&book, &file.0).unwrap();
    let mut w = Workbook::open(&file.0).unwrap();
    assert_eq!(w.input((0, 2, 1)), "=A3*10");
    w.set((0, 0, 1), "7").unwrap();
    w.save(&file.0).unwrap();
    let back = Workbook::open(&file.0).unwrap();
    assert_eq!([0, 1, 2].map(|r| back.display((0, r, 1))), ["7", "20", "30"]);
}

#[test]
fn ordinary_excel_bar_charts_are_not_turned_into_stacked_ones() {
    use std::io::{Read, Write};
    let (a, b) = (Temp::new("bars.xlsx"), Temp::new("bars2.xlsx"));
    let mut w = Workbook::default();
    for r in 0..3 { w.set((0, r, 0), "4").unwrap(); }
    w.set_chart(0, None, Chart { kind: ChartKind::Column, title: String::new(), data: rect(0, 0, 2, 0), r: 5, c: 0, dx: 0, dy: 0, w: 400, h: 300, ..Chart::default() }).unwrap();
    w.save(&a.0).unwrap();
    // Rewrites the chart the way Excel stores it.
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&a.0).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(&b.0).unwrap());
    let mut seen = false;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if f.name().contains("charts/chart") {
            let s = String::from_utf8(data).unwrap();
            seen = s.contains("<c:grouping val=\"clustered\"/>");
            data = s.replace("<c:grouping val=\"standard\"/>", "<c:grouping val=\"clustered\"/>").into_bytes();
        }
        out.start_file(f.name().to_string(), zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&data).unwrap();
    }
    out.finish().unwrap();
    assert!(seen);
    let mut w = Workbook::open(&b.0).unwrap();
    assert_eq!(w.sheet_info(0).charts.len(), 1);
    w.save(&b.0).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&b.0).unwrap()).unwrap();
    let name = zip.file_names().find(|n| n.contains("charts/chart")).unwrap().to_string();
    let mut s = String::new();
    zip.by_name(&name).unwrap().read_to_string(&mut s).unwrap();
    assert!(s.contains("<c:grouping val=\"clustered\"/>") && !s.contains("percentStacked"));
}

/// tests/excel-table.xlsx was made by Excel: a table called Sales in A1:C6, a sparkline, a chart and data bars.
fn from_excel() -> Workbook { Workbook::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/excel-table.xlsx"))).unwrap() }
fn entry(path: &std::path::Path, part: &str) -> String { String::from_utf8(ooxml::Package::open(path).unwrap().parts[part].clone()).unwrap() }

#[test]
fn table_formulas_work_and_stay_as_they_were() {
    let file = Temp::new("table.xlsx");
    let mut w = from_excel();
    assert_eq!(w.display((0, 0, 4)), "200");
    w.set((0, 1, 1), "120").unwrap();
    assert_eq!(w.display((0, 0, 4)), "300");
    w.save(&file.0).unwrap();
    let x = entry(&file.0, "xl/worksheets/sheet1.xml");
    assert!(x.contains("Sales[Q1]") && x.contains("x14:sparklineGroups"), "{x}");
    assert_eq!(Workbook::open(&file.0).unwrap().display((0, 0, 4)), "300");
}

#[test]
fn a_table_follows_moved_rows_and_new_headings() {
    let file = Temp::new("table-moved.xlsx");
    let mut w = from_excel();
    w.insert(0, true, 0, 2).unwrap();
    w.set((0, 2, 1), "First quarter").unwrap();
    w.save(&file.0).unwrap();
    let t = entry(&file.0, "xl/tables/table1.xml");
    assert!(t.contains("ref=\"A3:C8\"") && t.contains("name=\"First quarter\"") && !t.contains("A1:C6"), "{t}");
    assert_eq!(Workbook::open(&file.0).unwrap().display((0, 2, 4)), "200");
}

#[test]
fn a_chart_from_excel_is_never_doubled() {
    let changes: [(&str, fn(&mut Workbook)); 5] = [
        ("rows in", |w| w.insert(0, true, 0, 2).unwrap()),
        ("row out", |w| w.delete(0, true, 2, 1).unwrap()),
        ("series out", |w| w.delete(0, false, 2, 1).unwrap()),
        ("renamed", |w| w.rename_sheet(0, "My sales").unwrap()),
        ("heading is a number", |w| { w.set((0, 0, 1), "2026").unwrap(); }),
    ];
    for (i, (what, change)) in changes.into_iter().enumerate() {
        let file = Temp::new(&format!("chart-{i}.xlsx"));
        let mut w = from_excel();
        change(&mut w);
        w.save(&file.0).unwrap();
        let p = ooxml::Package::open(&file.0).unwrap();
        let charts: Vec<_> = p.parts.keys().filter(|k| k.starts_with("xl/charts/chart")).collect();
        assert_eq!(charts.len(), 1, "{what}");
        assert!(!String::from_utf8_lossy(&p.parts[charts[0]]).contains("#REF!"), "{what}");
        let (was, now) = (w.sheet_info(0), Workbook::open(&file.0).unwrap().sheet_info(0));
        assert_eq!(now.charts.iter().map(|c| c.chart.data).collect::<Vec<_>>(), was.charts.iter().map(|c| c.chart.data).collect::<Vec<_>>(), "{what}");
    }
}
