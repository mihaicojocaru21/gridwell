use gridwell_engine::*;
use std::collections::BTreeSet;

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn wb(rows: &[&[&str]]) -> Workbook {
    let mut w = Workbook::default();
    for (r, row) in rows.iter().enumerate() { for (c, s) in row.iter().enumerate() { w.set((0, r as u32, c as u32), s).unwrap(); } }
    w
}
fn column(w: &Workbook, c: u32, n: u32) -> Vec<String> { (0..n).map(|r| w.display((0, r, c))).collect() }

fn found(w: &Workbook, text: &str) -> Vec<(u32, u32)> { w.seek(0, text, &Default::default()).iter().map(|f| (f.r, f.c)).collect() }

#[test]
fn inserting_and_deleting_rows_updates_formulas() {
    let mut w = wb(&[&["1", "=SUM(A1:A4)", "=$A$2"], &["2", "=A3", "=SUM(A2:A3)"], &["3", "=SUM(A:A)", "=SUM(1:3)"], &["4", "=\"A1\"&A1"]]);
    w.add_sheet();
    w.set((1, 0, 0), "=Sheet1!A3+A3").unwrap();
    w.insert(0, true, 1, 2).unwrap();
    let f = |w: &Workbook, r, c| w.input((0, r, c)).to_string();
    assert_eq!([f(&w, 0, 1), f(&w, 0, 2), f(&w, 3, 1), f(&w, 3, 2)], ["=SUM(A1:A6)", "=$A$4", "=A5", "=SUM(A4:A5)"]);
    assert_eq!([f(&w, 4, 1), f(&w, 4, 2), f(&w, 5, 1)], ["=SUM(A:A)", "=SUM(1:5)", "=\"A1\"&A1"]);
    assert_eq!(w.input((1, 0, 0)), "=Sheet1!A5+A3");
    assert_eq!(w.display((0, 0, 1)), "10");
    w.delete(0, true, 1, 3).unwrap(); // the two new rows and the "2" row
    assert_eq!([f(&w, 0, 1), f(&w, 0, 2)], ["=SUM(A1:A3)", "=#REF!"]);
    assert_eq!(w.display((0, 0, 1)), "8");
    w.undo();
    w.undo();
    assert_eq!([f(&w, 0, 1), f(&w, 0, 2), w.input((1, 0, 0)).to_string()], ["=SUM(A1:A4)", "=$A$2", "=Sheet1!A3+A3"]);
    w.redo();
    assert_eq!(w.display((0, 5, 0)), "4");
}

#[test]
fn deleting_the_ends_of_a_range_shrinks_it() {
    for (at, n, want) in [(0, 2, "=SUM(A1:A3)"), (3, 2, "=SUM(A2:A3)"), (1, 4, "=SUM(#REF!)"), (2, 1, "=SUM(A2:A4)"), (0, 1, "=SUM(A1:A4)"), (0, 9, "=SUM(#REF!)")] {
        let mut w = Workbook::default();
        w.set((0, 20, 3), "=SUM(A2:A5)").unwrap();
        w.delete(0, true, at, n).unwrap();
        assert_eq!(w.input((0, 20 - n, 3)), want, "delete {n} at {at}");
    }
}

#[test]
fn columns_carry_widths_and_formats() {
    let mut w = wb(&[&["1", "2", "=A1+B1"]]);
    w.set_width(0, 1, 200.0).unwrap();
    w.set_format(0, rect(0, 0, 0, 0), &serde_json::from_str(r#"{"bold":true}"#).unwrap()).unwrap();
    w.insert(0, false, 1, 1).unwrap();
    assert_eq!((w.input((0, 0, 3)), w.widths(0).get(&2), w.format((0, 0, 1)).bold), ("=A1+C1", Some(&200.0), true));
    w.delete(0, false, 0, 1).unwrap();
    assert_eq!(w.input((0, 0, 2)), "=#REF!+B1");
    assert!(w.insert(0, false, 0, MAX_COLS).is_err());
}

#[test]
fn sheets_can_be_renamed_and_deleted() {
    let mut w = wb(&[&["5"]]);
    w.add_sheet();
    w.set((1, 0, 0), "=Sheet1!A1+SUM(sheet1!A1:A2)").unwrap();
    w.rename_sheet(0, "My data").unwrap();
    assert_eq!((w.input((1, 0, 0)), w.display((1, 0, 0))), ("='My data'!A1+SUM('My data'!A1:A2)", "10".into()));
    for bad in ["", "a/b", "sheet2", "'x", &"x".repeat(32)] { assert!(w.rename_sheet(0, bad).is_err(), "{bad}"); }
    w.rename_sheet(0, "Q1").unwrap(); // looks like a cell, so it needs quotes
    assert_eq!(w.input((1, 0, 0)), "='Q1'!A1+SUM('Q1'!A1:A2)");
    w.delete_sheet(0).unwrap();
    assert_eq!((w.input((0, 0, 0)), w.sheet_names().len()), ("=#REF!+SUM(#REF!)", 1));
    assert!(w.delete_sheet(0).is_err());
    w.undo();
    assert_eq!(w.display((1, 0, 0)), "10");
}

#[test]
fn sorting_keeps_rows_together_and_headings_on_top() {
    let mut w = wb(&[&["Name", "Qty", "Double"], &["pear", "3", "=B2*2"], &["Apple", "10", "=B3*2"], &["", "1", "=B4*2"], &["fig", "2", "=B5*2"]]);
    w.sort(0, rect(2, 0, 2, 0), 0, true).unwrap();
    assert_eq!(column(&w, 0, 5), ["Name", "Apple", "fig", "pear", ""]);
    assert_eq!(column(&w, 2, 5), ["Double", "20", "4", "6", "2"]);
    w.sort(0, rect(0, 1, 0, 1), 1, false).unwrap();
    assert_eq!(column(&w, 1, 5), ["Qty", "10", "3", "2", "1"]);
    w.sort(0, rect(0, 0, 0, 0), 0, false).unwrap();
    assert_eq!(column(&w, 0, 5), ["Name", "pear", "fig", "Apple", ""]);
}

#[test]
fn filtering_hides_rows_and_protects_them() {
    let mut w = wb(&[&["Kind", "N"], &["a", "1"], &["b", "2"], &["a", "3"], &["b", "4"]]);
    w.toggle_filter(0, rect(1, 0, 1, 0)).unwrap();
    assert_eq!(w.filter_choices(0, 0).iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    w.set_filter(0, 0, BTreeSet::from(["b".into()])).unwrap();
    assert_eq!(w.sheet_info(0).hidden, [2, 4]);
    assert_eq!(w.stats(0, rect(1, 1, 4, 1)).sum, "4"); // 1 and 3 only
    // Clearing, copying and deleting must not touch rows nobody can see.
    w.clear(0, rect(1, 1, 4, 1)).unwrap();
    assert_eq!(column(&w, 1, 5), ["N", "", "2", "", "4"]);
    w.undo();
    assert_eq!(w.copy(0, rect(1, 0, 4, 1), false).unwrap().text, "a\t1\r\na\t3");
    w.delete(0, true, 1, 3).unwrap();
    assert_eq!(column(&w, 1, 3), ["N", "2", "4"]);
    assert_eq!(w.sheet_info(0).hidden, [1, 2]);
    w.undo();
    w.sort(0, rect(1, 1, 1, 1), 1, false).unwrap();
    assert_eq!((column(&w, 1, 5), w.sheet_info(0).hidden), (["N", "4", "3", "2", "1"].map(String::from).to_vec(), vec![1, 3]));
    w.toggle_filter(0, rect(1, 0, 1, 0)).unwrap();
    assert!(w.sheet_info(0).hidden.is_empty());
}

#[test]
fn find_and_replace() {
    let mut w = wb(&[&["Total cost", "=SUM(C1:C2)", "5"], &["COST", "costly", "7"]]);
    assert_eq!(found(&w, "cost"), [(0, 0), (1, 0), (1, 1)]);
    assert_eq!(found(&w, "12"), [(0, 1)]);
    assert_eq!(w.substitute(0, "cost", "price", &Default::default(), None).unwrap().0, 3);
    assert_eq!((w.input((0, 0, 0)), w.input((0, 1, 1))), ("Total price", "pricely"));
    assert_eq!(w.substitute(0, "C2", "(", &Default::default(), None).unwrap().0, 0); // would break the formula
    assert_eq!(w.substitute(0, "C2", "C1", &Default::default(), Some((0, 1))).unwrap().0, 1);
    assert_eq!(w.display((0, 0, 1)), "5");
}

#[test]
fn filling_continues_patterns() {
    for (from, want) in [
        (&["1", "2"][..], ["3", "4"]), (&["0.1", "0.2"], ["0.3", "0.4"]), (&["5"], ["5", "5"]), (&["10", "8"], ["6", "4"]),
        (&["1", "2", "9"], ["1", "2"]), (&["Item 9"], ["Item 10", "Item 11"]), (&["x01"], ["x02", "x03"]), (&["Fri"], ["Sat", "Sun"]),
        (&["January", "March"], ["May", "July"]), (&["2026-12-30"], ["2026-12-31", "2027-01-01"]), (&["a", "b"], ["a", "b"]), (&["=B1"], ["=B2", "=B3"]),
    ] {
        let mut w = wb(&from.iter().map(std::slice::from_ref).collect::<Vec<_>>());
        let n = from.len() as u32;
        w.autofill(0, rect(0, 0, n - 1, 0), rect(0, 0, n + 1, 0)).unwrap();
        assert_eq!([w.input((0, n, 0)), w.input((0, n + 1, 0))], want, "{from:?}");
    }
}

#[test]
fn charts_read_names_and_labels() {
    let mut w = wb(&[&["", "2025", "2026"], &["North", "1", "2"], &["South", "3", "x"], &["East", "5", "6"]]);
    let ch = |data| Chart { kind: ChartKind::Column, title: String::new(), data, r: 6, c: 0, dx: 0, dy: 0, w: 480, h: 280, ..Chart::default() };
    w.set_chart(0, None, ch(rect(1, 1, 1, 1))).unwrap();
    let info = w.sheet_info(0);
    assert_eq!(info.charts[0].chart.data, rect(0, 0, 3, 2));
    let d = &info.charts[0].data;
    assert_eq!(d.labels, ["North", "South", "East"]);
    assert_eq!((d.series[1].name.as_str(), &d.series[1].values), ("2026", &vec![Some(2.0), None, Some(6.0)]));
    w.insert(0, true, 0, 1).unwrap();
    assert_eq!(w.sheet_info(0).charts[0].chart.data, rect(1, 0, 4, 2));
    assert!(w.set_chart(0, None, ch(rect(50, 5, 50, 5))).is_err());
    w.delete_chart(0, 0).unwrap();
    w.undo();
    assert_eq!(w.sheet_info(0).charts.len(), 1);
}

#[test]
fn lines_between_rows_or_columns_only() {
    let mut w = wb(&[&[""]]);
    w.set_format(0, rect(1, 1, 2, 2), &serde_json::from_str(r#"{"border":"horizontal"}"#).unwrap()).unwrap();
    assert_eq!([(1, 1), (1, 2), (2, 1), (2, 2)].map(|(r, c)| w.format((0, r, c)).borders), [4, 4, 1, 1]);
    w.set_format(0, rect(1, 1, 2, 2), &serde_json::from_str(r#"{"border":"none"}"#).unwrap()).unwrap();
    w.set_format(0, rect(1, 1, 2, 2), &serde_json::from_str(r#"{"border":"vertical"}"#).unwrap()).unwrap();
    assert_eq!([(1, 1), (1, 2), (2, 1), (2, 2)].map(|(r, c)| w.format((0, r, c)).borders), [2, 8, 2, 8]);
}

#[test]
fn currencies_and_borders() {
    let mut w = wb(&[&["€5", "12 lei", "-£3.50", "5 €"]]);
    assert_eq!([0, 1, 2, 3].map(|c| w.display((0, 0, c))), ["€5.00", "12.00 lei", "-£3.50", "€5.00"]);
    w.set_format(0, rect(1, 1, 2, 2), &serde_json::from_str(r#"{"border":"outline"}"#).unwrap()).unwrap();
    assert_eq!([w.format((0, 1, 1)).borders, w.format((0, 2, 2)).borders], [9, 6]);
}

#[test]
fn csv_files() {
    let p = std::env::temp_dir().join(format!("gridwell-{}.csv", std::process::id()));
    std::fs::write(&p, "Nume;Preț\r\n\"a;b\";1,5\r\nx;=1+1\r\n").unwrap();
    let w = Workbook::open_csv(&p).unwrap();
    assert_eq!([w.display((0, 0, 1)), w.display((0, 1, 0)), w.display((0, 1, 1)), w.display((0, 2, 1))], ["Preț", "a;b", "1.5", "2"]);
    w.save_csv(0, &p).unwrap();
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "\u{feff}Nume,Preț\r\na;b,1.5\r\nx,2\r\n");
    std::fs::remove_file(&p).unwrap();
}

#[test]
fn a_chart_keeps_the_first_row_of_a_list_without_headings() {
    let data = |rows: &[&[&str]]| {
        let mut w = wb(rows);
        let chart: Chart = serde_json::from_str(&format!(r#"{{"kind":"pie","title":"","data":{{"r0":0,"c0":0,"r1":{},"c1":{}}},"r":6,"c":0,"dx":0,"dy":0,"w":480,"h":280}}"#, rows.len() - 1, rows[0].len() - 1)).unwrap();
        w.set_chart(0, None, chart).unwrap();
        w.sheet_info(0).charts.remove(0).data
    };
    let d = data(&[&["Rent", "850"], &["Food", "420"], &["Bills", "190"]]);
    assert_eq!((d.labels.len(), d.series[0].values[0], d.series.len()), (3, Some(850.0), 1));
    let d = data(&[&["Region", "2025", "2026"], &["North", "120", "150"], &["South", "90", "85"]]);
    assert_eq!((d.labels.clone(), d.series[1].name.as_str(), d.series.len()), (vec!["North".to_string(), "South".into()], "2026", 2));
    let d = data(&[&["Month", "Sales"], &["Jan", "1"], &["Feb", "2"]]);
    assert_eq!((d.labels.len(), d.series[0].name.as_str()), (2, "Sales"));
}

#[test]
fn a_column_sorts_the_whole_list_below_its_title() {
    let mut w = wb(&[&["Stock list"], &[], &["Ref", "", "Fruit"], &["30", "x", "Pear"], &["10", "y", "Apple"], &["20", "z", "Fig"]]);
    let (a, headings) = w.sort_area(0, 0).unwrap();
    assert_eq!((a, headings), (rect(2, 0, 5, 2), true));
    assert_eq!(w.sort_area(0, 2).unwrap(), (rect(2, 0, 5, 2), true));
    assert!(w.sort_area(0, 7).is_err());
    // An empty column does not split the rows.
    w = wb(&[&["Ref", "", "By", "", "", "Unit"], &["3", "", "Ann", "", "", "7"], &["1", "", "Ben", "", "", "8"]]);
    let (a, headings) = w.sort_area(0, 0).unwrap();
    assert_eq!((a, headings), (rect(0, 0, 2, 5), true));
    w.sort_by(0, a, &[(0, true)], headings).unwrap();
    assert_eq!((column(&w, 0, 3), column(&w, 2, 3), column(&w, 5, 3)), (vec!["Ref".into(), "1".into(), "3".into()], vec!["By".into(), "Ben".into(), "Ann".into()], vec!["Unit".into(), "8".into(), "7".into()]));
    // A title right above the headings stays out too, and numbers alone are not headings.
    w = wb(&[&["Stock list"], &["Ref", "Unit", "Fruit"], &["30", "7", "Pear"], &["10", "8", "Apple"]]);
    assert_eq!(w.sort_area(0, 1).unwrap(), (rect(1, 0, 3, 2), true));
    w = wb(&[&["3", "c"], &["1", "a"], &["2", "b"]]);
    assert_eq!(w.sort_area(0, 0).unwrap(), (rect(0, 0, 2, 1), false));
}
#[test]
fn a_long_list_is_found_quickly() {
    let mut w = Workbook::default();
    for r in 0..20_000u32 { for c in 0..6 { w.set((0, r, c), if r == 0 { "Heading" } else { "5" }).unwrap(); } }
    let t = std::time::Instant::now();
    assert_eq!(w.sort_area(0, 3).unwrap(), (rect(0, 0, 19_999, 5), true));
    println!("took {:?}", t.elapsed());
}
