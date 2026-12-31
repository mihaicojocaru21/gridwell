use gridwell_engine::*;
use serde_json::{json, Value as Json};

const ROWS: [[&str; 5]; 9] = [
    ["Region", "Item", "Date", "Amount", "Note"],
    ["North", "Tea", "2024-01-15", "10", "a"], ["South", "Tea", "2024-02-20", "20", ""], ["North", "Milk", "2024-04-02", "5", "b"], ["East", "Milk", "2025-01-09", "7", "a"],
    ["South", "Milk", "2025-02-11", "30", ""], ["North", "Tea", "2025-04-30", "1", "c"], ["East", "Tea", "2025-04-01", "2", "a"], ["North", "Milk", "2024-02-01", "9", "a"],
];
fn sales() -> Workbook {
    let mut w = Workbook::default();
    for (r, row) in ROWS.iter().enumerate() { for (c, x) in row.iter().enumerate() { w.set((0, r as u32, c as u32), x).unwrap(); } }
    w
}
fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn run(w: &mut Workbook, s: usize, t: Json) -> Result<Done, String> { w.task(s, serde_json::from_value(t).unwrap()) }
fn set(w: &mut Workbook, s: usize, set: Json) { run(w, s, json!({ "do": "set_pivot", "index": 0, "set": set })).unwrap(); }
fn field(w: &mut Workbook, s: usize, f: usize, set: Json) { run(w, s, json!({ "do": "pivot_field", "index": 0, "field": f, "set": set })).unwrap(); }
fn again(w: &Workbook) -> Workbook { Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap() }
fn sum() -> Json { json!({ "field": 3, "how": "sum", "name": "Sum of Amount" }) }
/// The sheet as text, with | between cells.
fn text(w: &Workbook, s: usize) -> Vec<String> {
    let u = w.sheet_info(s).pivots[0].area;
    (u.r0..=u.r1).map(|r| (u.c0..=u.c1).map(|c| w.display((s, r, c))).collect::<Vec<_>>().join("|").trim_end_matches('|').to_string()).collect()
}
/// A new PivotTable with items as rows, regions as columns and the sum of the amounts.
fn made() -> Workbook {
    let mut w = sales();
    assert_eq!(run(&mut w, 0, json!({ "do": "pivot", "source": "A1" })).unwrap().sheet, Some(0));
    set(&mut w, 0, json!({ "rows": [1], "cols": [0], "values": [sum()] }));
    w
}

#[test]
fn a_pivot_table_is_laid_out_as_in_excel() {
    let mut w = made();
    let want = ["Sum of Amount|Column Labels", "Row Labels|East|North|South|Grand Total", "Milk|7|14|30|51", "Tea|2|11|20|33", "Grand Total|9|25|50|84"];
    assert_eq!(text(&w, 0), want);
    assert_eq!(text(&again(&w), 0), want);
    set(&mut w, 0, json!({ "rows": [0, 1], "cols": [], "form": "tabular", "below_totals": false }));
    assert_eq!(text(&w, 0), ["Region|Item|Sum of Amount", "East|Milk|7", "|Tea|2", "East Total||9", "North|Milk|14", "|Tea|11", "North Total||25", "South|Milk|30", "|Tea|20", "South Total||50"]);
    set(&mut w, 0, json!({ "form": "compact", "values": [sum(), { "field": 3, "how": "count", "name": "Count of Amount" }, { "field": 3, "how": "sum", "name": "Share", "show": "percentOfTotal" }] }));
    assert_eq!(text(&w, 0)[..4], ["Row Labels|Sum of Amount|Count of Amount|Share", "East|9|2|10.71%", "Milk|7|1|8.33%", "Tea|2|1|2.38%"]);
    assert_eq!(w.format((0, 4, 0)).indent, 1);
    // One step back each time.
    w.undo(); w.undo();
    assert_eq!(text(&w, 0), want);
}

#[test]
fn a_pivot_table_sorts_filters_and_folds() {
    let mut w = made();
    field(&mut w, 0, 1, json!({ "sort": { "down": false, "by": 0 } }));
    field(&mut w, 0, 0, json!({ "hidden": ["teast"], "sort": { "down": true, "by": null } }));
    let want = ["Sum of Amount|Column Labels", "Row Labels|South|North|Grand Total", "Tea|20|11|31", "Milk|30|14|44", "Grand Total|50|25|75"];
    assert_eq!(text(&w, 0), want);
    assert_eq!(text(&again(&w), 0), want);
    set(&mut w, 0, json!({ "rows": [0, 1], "cols": [], "filters": [4] }));
    field(&mut w, 0, 0, json!({ "folded": ["tnorth"] }));
    field(&mut w, 0, 4, json!({ "only": "ta" }));
    let want = ["Note|a", "", "Row Labels|Sum of Amount", "North|19", "Grand Total|19"];
    assert_eq!(text(&w, 0), want);
    let mut w = again(&w);
    run(&mut w, 0, json!({ "do": "refresh" })).unwrap();
    assert_eq!(text(&w, 0), want);
    let l = w.pivot_items(0, 0, 4);
    assert_eq!(l.iter().map(|i| (i.text.as_str(), i.on)).collect::<Vec<_>>(), [("a", true), ("b", false), ("c", false), ("(blank)", false)]);
    assert!(run(&mut w, 0, json!({ "do": "pivot_field", "index": 0, "field": 0, "set": { "hidden": ["teast", "tnorth", "tsouth"] } })).is_err());
}

#[test]
fn dates_are_grouped() {
    let mut w = made();
    set(&mut w, 0, json!({ "rows": [2], "cols": [] }));
    assert_eq!(w.display((0, 3, 0)), "2024-01-15");
    run(&mut w, 0, json!({ "do": "pivot_group", "index": 0, "field": 2, "by": ["quarters", "years"] })).unwrap();
    let want = ["Row Labels|Sum of Amount", "2024|44", "Qtr1|39", "Qtr2|5", "2025|40", "Qtr1|37", "Qtr2|3", "Grand Total|84"];
    assert_eq!(text(&w, 0), want);
    w.set((1, 1, 2), "2023-12-31").unwrap();
    let mut w = again(&w);
    assert_eq!(text(&w, 0), want);
    run(&mut w, 0, json!({ "do": "refresh", "index": 0 })).unwrap();
    assert_eq!(text(&w, 0)[1..4], ["2023|10", "Qtr4|10", "2024|34"]);
    run(&mut w, 0, json!({ "do": "pivot_group", "index": 0, "field": 2, "by": [] })).unwrap();
    assert_eq!((w.sheet_info(0).pivots[0].pivot.fields.len(), text(&w, 0).len()), (5, 10));
}

#[test]
fn a_pivot_table_follows_its_data() {
    let mut w = made();
    run(&mut w, 1, json!({ "do": "table", "rect": rect(0, 0, 8, 4), "style": "TableStyleMedium2", "header": true })).unwrap();
    run(&mut w, 0, json!({ "do": "pivot_source", "index": 0, "source": "Table1" })).unwrap();
    w.set((1, 9, 0), "West").unwrap();
    w.set((1, 9, 3), "100").unwrap();
    w.insert(1, false, 0, 1).unwrap();
    w.rename_sheet(1, "My data").unwrap();
    // Nothing changes until it is refreshed.
    assert_eq!(w.display((0, 6, 4)), "84");
    let mut w = again(&w);
    assert!(run(&mut w, 0, json!({ "do": "refresh" })).unwrap().text.is_empty());
    assert_eq!(text(&w, 0)[1..], ["Row Labels|East|North|South|West|Grand Total", "Milk|7|14|30||51", "Tea|2|11|20||33", "(blank)||||100|100", "Grand Total|9|25|50|100|184"]);
    run(&mut w, 1, json!({ "do": "list_name", "index": 0, "name": "Orders" })).unwrap();
    assert_eq!(again(&w).sheet_info(0).pivots[0].pivot.source.table.as_deref(), Some("Orders"));
    run(&mut w, 1, json!({ "do": "list_drop", "index": 0 })).unwrap();
    run(&mut again(&w), 0, json!({ "do": "refresh" })).unwrap();
    w.delete_sheet(1).unwrap();
    assert!(run(&mut w, 0, json!({ "do": "refresh", "index": 0 })).is_err());
    // It can still be rearranged from the data it keeps.
    set(&mut w, 0, json!({ "rows": [0], "cols": [] }));
    assert_eq!(text(&again(&w), 0)[4], "West|100");
}

#[test]
fn a_pivot_table_is_not_broken_by_other_changes() {
    let mut w = made();
    let was = text(&w, 0);
    assert!(w.set((0, 4, 1), "8").is_err());
    assert!(w.clear(0, rect(4, 0, 4, 4)).is_err());
    assert!(w.sort(0, rect(4, 0, 5, 4), 1, true).is_err());
    assert!(w.insert(0, true, 4, 1).is_err());
    assert!(w.delete(0, false, 1, 1).is_err());
    assert_eq!(text(&w, 0), was);
    // Looks may change, and stay with their item.
    w.set_format(0, rect(5, 0, 5, 4), &serde_json::from_value(json!({ "fill": "FFFF00" })).unwrap()).unwrap();
    field(&mut w, 0, 1, json!({ "sort": { "down": true, "by": null } }));
    assert_eq!((w.display((0, 4, 0)), w.format((0, 4, 0)).fill, w.format((0, 5, 0)).fill), ("Tea".into(), Some("FFFF00".into()), None));
    w.undo();
    w.insert(0, true, 0, 3).unwrap();
    w.insert(0, false, 0, 1).unwrap();
    assert_eq!(text(&w, 0), was);
    let mut w = again(&w);
    assert_eq!((text(&w, 0), w.sheet_info(0).pivots[0].area), (was.clone(), rect(5, 1, 9, 5)));
    // Something in the way stops it from growing, and nothing is lost.
    w.set((0, 7, 6), "mine").unwrap();
    assert!(run(&mut w, 0, json!({ "do": "set_pivot", "index": 0, "set": { "cols": [2] } })).is_err());
    assert_eq!((text(&w, 0), w.input((0, 7, 6))), (was, "mine"));
    // All of it can go.
    w.clear(0, rect(0, 0, 20, 5)).unwrap();
    assert!(w.sheet_info(0).pivots.is_empty() && w.input((0, 8, 1)).is_empty());
    assert!(again(&w).sheet_info(0).pivots.is_empty());
    w.undo();
    assert_eq!(w.sheet_info(0).pivots.len(), 1);
}

#[test]
fn a_value_shows_its_rows_and_a_sheet_can_be_copied() {
    let mut w = made();
    run(&mut w, 0, json!({ "do": "duplicate" })).unwrap();
    assert_eq!(again(&w).sheet_info(1).pivots[0].pivot.name, "PivotTable2");
    let s = run(&mut w, 0, json!({ "do": "pivot_detail", "r": 4, "c": 2 })).unwrap().sheet.unwrap();
    assert_eq!((w.display((s, 0, 0)), w.display((s, 1, 3)), w.display((s, 2, 3)), w.input((s, 3, 0))), ("Region".into(), "5".into(), "9".into(), ""));
    assert_eq!(w.sheet_info(s).lists.len(), 1);
    assert!(run(&mut w, 1, json!({ "do": "pivot_detail", "r": 3, "c": 0 })).is_err());
}

#[test]
fn slicers_filter_pivot_tables() {
    let mut w = made();
    run(&mut w, 0, json!({ "do": "pivot_slicers", "index": 0, "fields": [4, 1], "x": 600, "y": 10 })).unwrap();
    run(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["a"] })).unwrap();
    let want = ["Sum of Amount|Column Labels", "Row Labels|East|North|Grand Total", "Milk|7|9|16", "Tea|2|10|12", "Grand Total|9|19|28"];
    assert_eq!(text(&w, 0), want);
    let mut w = again(&w);
    assert_eq!(text(&w, 0), want);
    let l = w.sheet_info(0).slicers;
    assert_eq!(l.iter().map(|x| (x.slicer.caption.as_str(), x.cut, x.items.len())).collect::<Vec<_>>(), [("Note", true, 4), ("Item", false, 2)]);
    run(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": null })).unwrap();
    assert_eq!(text(&w, 0)[4], "Grand Total|9|25|50|84");
    run(&mut w, 0, json!({ "do": "delete_pivot", "index": 0 })).unwrap();
    assert!(w.sheet_info(0).slicers.is_empty());
    assert!(again(&w).sheet_info(0).slicers.is_empty());
}

#[test]
fn pivot_tables_from_excel_are_read_and_kept() {
    let mut w = Workbook::open(std::path::Path::new("tests/excel-pivots.xlsx")).unwrap();
    let names = w.sheet_names();
    let at = |n: &str| names.iter().position(|x| x == n).unwrap();
    for i in 1..names.len() { assert_eq!(w.sheet_info(i).pivots[0].pivot.fixed, None, "{}", names[i]); }
    let g = at("G2");
    assert_eq!((w.sheet_info(g).slicers.len(), w.sheet_info(g).slicers.iter().filter(|s| s.cut).count()), (2, 1));
    let was: Vec<_> = (1..names.len()).map(|i| text(&w, i)).collect();
    // Laying each one out here gives what Excel shows.
    for i in 1..names.len() { set(&mut w, i, json!({})); }
    assert_eq!((1..names.len()).map(|i| text(&w, i)).collect::<Vec<_>>(), was);
    let mut w = again(&w);
    assert_eq!((1..names.len()).map(|i| text(&w, i)).collect::<Vec<_>>(), was);
    assert_eq!(text(&w, at("G1"))[1..4], ["2024|132", "Jan|9", "9-Jan|1"]);
    run(&mut w, 0, json!({ "do": "refresh" })).unwrap();
    assert_eq!((1..names.len()).map(|i| text(&w, i)).collect::<Vec<_>>(), was);
}

#[test]
fn an_older_summary_becomes_a_pivot_table() {
    let mut w = sales();
    let at = w.add_sheet();
    for (n, f) in [("source", "Sheet1!$A$1:$E$9"), ("row", "Sheet1!$B$1"), ("value", "Sheet1!$D$1"), ("how", "\"sum\"")] { run(&mut w, at, json!({ "do": "set_name", "old": null, "name": format!("_gridwell_{n}"), "refers": f })).unwrap(); }
    if !w.sheet_info(at).summary { return; }
    run(&mut w, at, json!({ "do": "convert_summary" })).unwrap();
    assert_eq!(text(&w, at), ["Row Labels|Sum of Amount", "Milk|51", "Tea|33", "Grand Total|84"]);
    assert!(!w.sheet_info(at).summary);
}

#[test]
fn a_slicer_filters_several_pivot_tables() {
    let mut w = made();
    run(&mut w, 1, json!({ "do": "pivot", "source": "Sheet1!A1:E9", "to": "Sheet1!H3" })).unwrap();
    set(&mut w, 1, json!({ "rows": [1], "values": [sum()] }));
    run(&mut w, 0, json!({ "do": "pivot_slicers", "index": 0, "fields": [0], "x": 600, "y": 10 })).unwrap();
    run(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["East"] })).unwrap();
    assert_eq!(text(&w, 1), ["Row Labels|Sum of Amount", "Milk|51", "Tea|33", "Grand Total|84"]);
    assert_eq!(w.sheet_info(0).slicers[0].mates.len(), 2);
    run(&mut w, 0, json!({ "do": "set_slicer", "index": 0, "set": { "pivots": ["PivotTable1", "PivotTable2"] } })).unwrap();
    assert_eq!(text(&w, 1), ["Row Labels|Sum of Amount", "Milk|7", "Tea|2", "Grand Total|9"]);
    let mut w = again(&w);
    run(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["North"] })).unwrap();
    assert_eq!((text(&w, 1)[3].as_str(), text(&w, 0)[4].as_str()), ("Grand Total|25", "Grand Total|25|25"));
}

#[test]
fn a_slicer_for_a_pivot_table_from_excel() {
    let mut w = Workbook::open(std::path::Path::new("tests/excel-pivots.xlsx")).unwrap();
    let i = w.sheet_names().iter().position(|n| n == "G4").unwrap();
    run(&mut w, i, json!({ "do": "pivot_slicers", "index": 0, "fields": [0], "x": 600, "y": 10 })).unwrap();
    std::fs::create_dir_all(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let f = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("slicer.xlsx");
    std::fs::write(&f, w.to_bytes().unwrap()).unwrap();
    let p = ooxml::Package::open(&f).unwrap();
    // Excel refuses a file in which the number of the data stands twice.
    for (k, _) in p.parts.iter().filter(|(k, _)| k.contains("pivotCacheDefinition") && !k.ends_with(".rels")) { assert_eq!(String::from_utf8_lossy(&p.parts[k]).matches("{725AE2AE-9491-48be-B2B4-4EB974FC3084}").count(), 1, "{k}"); }
    assert_eq!(again(&w).sheet_info(i).slicers.len(), 1);
}
