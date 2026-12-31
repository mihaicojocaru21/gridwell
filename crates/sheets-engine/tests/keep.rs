//! What an Excel file holds must still be there after saving, at the right place.
use gridwell_engine::*;
use ooxml::{Package, Xml};
use serde_json::json;

fn rich() -> Workbook { Workbook::open_bytes(include_bytes!("excel-rich.xlsx")).unwrap() }
fn part(p: &Package, name: &str) -> String { String::from_utf8(p.parts.get(name).unwrap_or_else(|| panic!("{name} is missing")).clone()).unwrap() }
fn pack(w: &Workbook) -> Package { Package::from_bytes(w.to_bytes().unwrap()).unwrap() }
fn task(w: &mut Workbook, s: usize, v: serde_json::Value) { w.task(s, serde_json::from_value(v).unwrap()).unwrap(); }
fn count(x: &Xml, name: &str) -> usize { usize::from(x.name.rsplit(':').next() == Some(name)) + x.elements().map(|e| count(e, name)).sum::<usize>() }

#[test]
fn nothing_is_lost_on_save() {
    let (was, now) = (Package::from_bytes(include_bytes!("excel-rich.xlsx").to_vec()).unwrap(), pack(&rich()));
    for k in was.parts.keys().filter(|k| *k != "xl/calcChain.xml") {
        assert!(now.parts.contains_key(k), "{k} is lost");
        // Parts that Gridwell does not write are the same to the last byte.
        if ["slicer", "ctrlProps", "threaded", "persons", "theme", "pivot", "chart", "metadata"].iter().any(|n| k.contains(n)) && !k.ends_with(".rels") { assert!(was.xml(k).unwrap().unwrap() == now.xml(k).unwrap().unwrap(), "{k} changed"); }
    }
    for i in 1..=5 {
        let name = format!("xl/worksheets/sheet{i}.xml");
        let (a, b) = (was.xml(&name).unwrap().unwrap(), now.xml(&name).unwrap().unwrap());
        for k in ["cfRule", "dataValidation", "ext", "sparkline", "protectedRange", "ignoredError", "hyperlink", "control", "firstHeader", "tablePart", "slicer"] { assert_eq!(count(&a, k), count(&b, k), "{k} in {name}"); }
    }
    // And again, from the saved file.
    let twice = pack(&Workbook::open_bytes(&now.to_bytes().unwrap()).unwrap());
    assert_eq!(part(&now, "xl/worksheets/sheet1.xml"), part(&twice, "xl/worksheets/sheet1.xml"));
}

#[test]
fn newer_rules_move_with_their_cells() {
    let mut w = rich();
    w.insert(0, true, 0, 2).unwrap();
    w.insert(0, false, 0, 1).unwrap();
    w.insert(1, true, 0, 1).unwrap();
    w.rename_sheet(1, "New list").unwrap();
    let s = part(&pack(&w), "xl/worksheets/sheet1.xml").replace("&apos;", "'");
    for want in ["<xm:sqref>F4:F15</xm:sqref>", "<xm:sqref>D4:D15</xm:sqref>", "<xm:sqref>B4:B15</xm:sqref>", "'New list'!$A$2:$A$6", "'New list'!$B$4", "<xm:f>Data!D4:G4</xm:f><xm:sqref>I4</xm:sqref>"] { assert!(s.contains(want), "{want} is not in the sheet"); }
    let c = part(&pack(&w), "xl/threadedComments/threadedComment1.xml");
    assert!(c.contains("ref=\"C5\""));
}

#[test]
fn newer_rules_are_drawn() {
    let w = rich();
    let conds = w.sheet_info(0).conds;
    assert!(matches!(&conds[0].rule, Rule::Bars { negative: None, axis, .. } if axis == "middle"), "{:?}", conds[0].rule);
    assert!(conds.iter().any(|c| matches!(&c.rule, Rule::Icons { pick, .. } if pick.len() == 3)));
    let at = |r: u32, c: u32| w.view(0, Rect { r0: r, c0: c, r1: r, c1: c })[0].shown.clone().unwrap();
    let (plus, minus) = (at(1, 4).bar.unwrap(), at(3, 4).bar.unwrap());
    assert!(plus.from == 0.5 && plus.to > 0.5 && minus.to == 0.5 && minus.from < 0.5 && plus.color != minus.color, "{plus:?} {minus:?}");
}

#[test]
fn own_rules_are_written_in_both_forms() {
    let mut w = Workbook::default();
    w.paste_text("5\n-3\n8\n1", 0, 0, 0).unwrap();
    let rect = json!({ "r0": 0, "c0": 0, "r1": 3, "c1": 0 });
    let add = |w: &mut Workbook, rule: serde_json::Value| task(w, 0, json!({ "do": "cond", "cond": { "areas": [rect], "rule": rule } }));
    add(&mut w, json!({ "kind": "icons", "set": "bars", "reverse": false, "pick": [["bars", 0], null, ["flags", 2]], "hide": true, "at": [{ "kind": "percent", "at": "0" }, { "kind": "num", "at": "2" }, { "kind": "num", "at": "5", "over": true }] }));
    add(&mut w, json!({ "kind": "bars", "color": "2E75B6", "negative": "C8463C", "axis": "middle" }));
    add(&mut w, json!({ "kind": "bars", "color": "2E75B6" }));
    let want = w.sheet_info(0).conds;
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    let got = back.sheet_info(0).conds;
    assert_eq!(want.iter().map(|c| &c.rule).collect::<Vec<_>>(), got.iter().map(|c| &c.rule).collect::<Vec<_>>());
    let shown = back.view(0, Rect { r0: 0, c0: 0, r1: 3, c1: 0 });
    // 5 is not above 5, so it has no icon; 8 has a flag.
    assert_eq!((shown[0].shown.clone().unwrap().icon, shown[2].shown.clone().unwrap().icon), (None, Some(("flags".into(), 2))));
    assert_eq!(shown[1].shown.clone().unwrap().bar.unwrap().color, "FF0000");
}

#[test]
fn a_dropped_sheet_takes_its_parts_along() {
    let mut w = rich();
    w.delete_sheet(0).unwrap();
    let p = pack(&w);
    for gone in ["xl/slicers/slicer1.xml", "xl/tables/table1.xml", "xl/comments1.xml", "xl/ctrlProps/ctrlProp1.xml"] { assert!(!p.parts.contains_key(gone), "{gone} is still there"); }
    assert!(!part(&p, "xl/workbook.xml").contains("Slicer_Region"));
    assert!(p.parts.contains_key("xl/pivotTables/pivotTable1.xml"));
}

#[test]
fn notes_and_controls_share_a_part() {
    let mut w = rich();
    task(&mut w, 0, json!({ "do": "note", "r": 7, "c": 1, "text": "Mine" }));
    task(&mut w, 0, json!({ "do": "note", "r": 2, "c": 0, "text": null }));
    let p = pack(&w);
    let v = part(&p, "xl/drawings/vmlDrawing1.vml");
    assert!(v.contains("Checkbox") && v.contains("<x:Row>7</x:Row>") && !v.contains("<x:Row>2</x:Row><x:Column>0</x:Column>"));
    let back = Workbook::open_bytes(&p.to_bytes().unwrap()).unwrap();
    assert_eq!(back.sheet_info(0).notes.len(), 2);
}

#[test]
fn lists_move_with_inserted_rows() {
    let mut w = Workbook::default();
    w.set((0, 0, 0), "=SEQUENCE(3)").unwrap();
    w.insert(0, true, 0, 2).unwrap();
    assert_eq!((w.display((0, 2, 0)), w.display((0, 4, 0))), ("1".into(), "3".into()));
}

#[test]
fn groups_fold_and_come_back_from_the_file() {
    let mut w = rich();
    let i = w.sheet_info(2);
    assert_eq!((i.rows.levels.get(&1), i.rows.levels.get(&4), i.cols.levels.len()), (Some(&2), Some(&1), 2));
    let (a, b) = (part(&pack(&w), "xl/worksheets/sheet3.xml"), Package::from_bytes(include_bytes!("excel-rich.xlsx").to_vec()).unwrap());
    let b = part(&b, "xl/worksheets/sheet3.xml");
    for k in ["outlineLevel=\"1\"", "outlineLevel=\"2\"", "collapsed=\"1\"", "summaryRight=\"0\"", "outlineLevelRow=\"2\""] { assert_eq!(a.matches(k).count(), b.matches(k).count(), "{k}"); }
    // A row put into a group belongs to it.
    w.insert(2, true, 2, 1).unwrap();
    assert_eq!(w.sheet_info(2).rows.levels.get(&2), Some(&2));

    let mut w = Workbook::default();
    for r in 0..12 { w.set((0, r, 0), "1").unwrap(); }
    let group = |a: u32, b: u32| json!({ "do": "group", "rows": true, "a": a, "b": b, "on": true });
    task(&mut w, 0, group(1, 8));
    task(&mut w, 0, group(2, 4));
    task(&mut w, 0, json!({ "do": "fold", "rows": true, "at": 2, "level": 2, "hide": true }));
    assert_eq!(w.sheet_info(0).hidden, [2, 3, 4]);
    task(&mut w, 0, json!({ "do": "fold", "rows": true, "at": 1, "level": 1, "hide": true }));
    assert_eq!(w.sheet_info(0).hidden.len(), 8);
    let mut w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    task(&mut w, 0, json!({ "do": "detail", "rows": true, "a": 9, "b": 9, "show": true }));
    assert_eq!(w.sheet_info(0).hidden, [2, 3, 4], "the inner group stays folded");
    task(&mut w, 0, json!({ "do": "fold_to", "rows": true, "level": 1 }));
    assert_eq!(w.sheet_info(0).hidden.len(), 8);
    task(&mut w, 0, json!({ "do": "clear_outline", "rect": null }));
    assert!(w.sheet_info(0).hidden.is_empty() && w.sheet_info(0).rows.levels.is_empty());
    w.undo();
    assert_eq!(w.sheet_info(0).hidden.len(), 8);
}

#[test]
fn subtotals_nest_and_leave_no_trace() {
    let mut w = Workbook::default();
    let text = "Region\tMonth\tSales\nEast\tJan\t1\nEast\tJan\t2\nEast\tFeb\t3\nWest\tJan\t4\nWest\tFeb\t5";
    w.paste_text(text, 0, 0, 0).unwrap();
    let rect = json!({ "r0": 1, "c0": 1, "r1": 1, "c1": 1 });
    let add = |by: u32, how: &str, replace: bool, below: bool| json!({ "do": "subtotal", "rect": rect, "by": by, "how": how, "cols": [2], "replace": replace, "pages": false, "below": below });
    task(&mut w, 0, add(0, "sum", true, true));
    let show = |w: &Workbook, n: u32| (0..n).map(|r| format!("{}|{}|{}|{}", w.display((0, r, 0)), w.display((0, r, 1)), w.display((0, r, 2)), w.sheet_info(0).rows.levels.get(&r).unwrap_or(&0))).collect::<Vec<_>>();
    assert_eq!(show(&w, 9), ["Region|Month|Sales|0", "East|Jan|1|2", "East|Jan|2|2", "East|Feb|3|2", "East Total||6|1", "West|Jan|4|2", "West|Feb|5|2", "West Total||9|1", "Grand Total||15|0"]);
    task(&mut w, 0, add(1, "sum", false, true));
    let got = show(&w, 13);
    assert_eq!((got[3].as_str(), got[4].as_str(), got[6].as_str(), got[12].as_str()), ("|Jan Total|3|2", "East|Feb|3|3", "East Total||6|1", "Grand Total||15|0"), "{got:?}");
    // The other way up, instead of what was there.
    task(&mut w, 0, add(0, "average", true, false));
    assert_eq!(show(&w, 5), ["Region|Month|Sales|0", "Grand Average||3|0", "East Average||2|1", "East|Jan|1|2", "East|Jan|2|2"]);
    let mut w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert!(w.sheet_info(0).rows.before);
    task(&mut w, 0, json!({ "do": "remove_subtotals", "rect": rect }));
    assert_eq!((w.display((0, 1, 0)), w.display((0, 5, 2)), w.display((0, 6, 0)), w.sheet_info(0).rows.levels.len()), ("East".into(), "5".into(), "".into(), 0));
}

#[test]
fn sparklines() {
    let mut w = rich();
    let g = w.sheet_info(0).sparks;
    assert_eq!(g.iter().map(|g| (g.kind.as_str(), g.cells.len(), g.negative, g.markers, g.high)).collect::<Vec<_>>(), [("stacked", 4, true, false, false), ("column", 4, false, false, false), ("line", 4, false, true, true)]);
    let here = |w: &Workbook, s: usize, r: u32, c: u32| w.view(s, Rect { r0: r, c0: c, r1: r, c1: c }).into_iter().find_map(|v| v.spark);
    assert_eq!(here(&w, 0, 1, 7).unwrap().values.len(), 4);
    // One group changes; the others stay as Excel wrote them.
    task(&mut w, 0, json!({ "do": "spark_style", "areas": [{ "r0": 1, "c0": 7, "r1": 1, "c1": 7 }], "set": { "low": true, "min": "group", "colors": { "low": "00AA00" }, "weight": 2.25 } }));
    let x = part(&pack(&w), "xl/worksheets/sheet1.xml");
    assert!(x.contains("minAxisType=\"group\"") && x.contains("lineWeight=\"2.25\"") && x.contains("<x14:colorLow rgb=\"FF00AA00\"/>") && x.contains("{35E7A6D5-AD3C-4227-A0EF-15D016C1D01E}"));
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(back.sheet_info(0).sparks, w.sheet_info(0).sparks);

    let mut w = Workbook::default();
    w.paste_text("a\t1\t-2\t3\nb\t4\t\t6\nc\t7\t8\t9", 0, 0, 0).unwrap();
    let at = |r0: u32, c0: u32, r1: u32, c1: u32| json!({ "r0": r0, "c0": c0, "r1": r1, "c1": c1 });
    let refuse = |w: &mut Workbook, v: serde_json::Value| w.task(0, serde_json::from_value(v).unwrap()).unwrap_err();
    refuse(&mut w, json!({ "do": "spark", "data": "B1:D3", "at": at(0, 5, 1, 5), "kind": "line" }));
    task(&mut w, 0, json!({ "do": "spark", "data": "B1:D1", "at": at(0, 4, 0, 4), "kind": "column" }));
    // Filling down adds to the group and looks one row further each time.
    w.fill(0, Rect { r0: 0, c0: 4, r1: 2, c1: 4 }, "down").unwrap();
    assert_eq!((w.sheet_info(0).sparks.len(), here(&w, 0, 1, 4).unwrap().values), (1, vec![Some(4.0), None, Some(6.0)]));
    task(&mut w, 0, json!({ "do": "spark_style", "areas": [at(0, 4, 0, 4)], "set": { "max": "group", "empty": "zero" } }));
    assert_eq!((here(&w, 0, 1, 4).unwrap().values[1], here(&w, 0, 0, 4).unwrap().max), (Some(0.0), Some(9.0)));
    w.undo();
    assert_eq!(here(&w, 0, 0, 4).unwrap().max, None);
    w.redo();
    // Copies elsewhere, and rows that move.
    let c = w.copy(0, Rect { r0: 0, c0: 0, r1: 2, c1: 4 }, false).unwrap();
    w.paste(&c, 0, Rect { r0: 5, c0: 0, r1: 5, c1: 0 }).unwrap();
    assert_eq!((w.sheet_info(0).sparks.len(), w.cell_info((0, 6, 4)).spark.unwrap().1), (2, "Sheet1!B7:D7".to_string()));
    w.insert(0, true, 1, 2).unwrap();
    w.delete(0, false, 0, 1).unwrap();
    assert_eq!(w.cell_info((0, 3, 3)).spark.unwrap().1, "Sheet1!A4:C4");
    let sheet = part(&pack(&w), "xl/worksheets/sheet1.xml");
    assert!(sheet.contains("<x14:sparkline><xm:f>Sheet1!A4:C4</xm:f><xm:sqref>D4</xm:sqref></x14:sparkline>"), "{sheet}");
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(back.sheet_info(0).sparks, w.sheet_info(0).sparks);
    task(&mut w, 0, json!({ "do": "group_spark", "areas": [at(0, 3, 0, 3), at(7, 3, 9, 3)], "on": true }));
    task(&mut w, 0, json!({ "do": "clear_spark", "areas": [at(0, 3, 0, 3)], "group": true }));
    assert_eq!(w.sheet_info(0).sparks.iter().map(|g| g.cells.len()).collect::<Vec<_>>(), [2]);
    task(&mut w, 0, json!({ "do": "clear_spark", "areas": [at(0, 3, 9, 3)], "group": false }));
    assert!(!part(&pack(&w), "xl/worksheets/sheet1.xml").contains("sparkline"));
}

#[test]
fn whole_areas_of_rules_can_be_deleted() {
    for (rows, at, n) in [(false, 2, 3), (false, 0, 6), (false, 1, 8), (true, 1, 12), (true, 0, 4)] {
        let mut w = rich();
        for s in 0..5 { w.delete(s, rows, at, n).unwrap(); }
        Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    }
}

#[test]
fn slicers() {
    let mut w = rich();
    let s = w.sheet_info(0).slicers;
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].slicer.table.as_str(), s[0].slicer.col, s[0].items.iter().map(|i| i.text.as_str()).collect::<Vec<_>>()), ("Sales", 0, vec!["East", "North", "South", "West"]));
    assert!(w.names().iter().all(|n| !n.name.starts_with("Slicer_")));
    // Choosing filters the table; the slicer stays where it is when rows go away.
    let y = s[0].slicer.y;
    task(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["East", "West"] }));
    let i = w.sheet_info(0);
    assert!(i.slicers[0].cut && i.slicers[0].slicer.y == y && !i.hidden.is_empty() && i.slicers[0].items.iter().filter(|i| i.on).count() == 2);
    let x = pack(&w);
    assert!(part(&x, "xl/tables/table1.xml").contains("<filter val=\"East\"/><filter val=\"West\"/>"));
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(back.sheet_info(0).slicers[0].slicer, w.sheet_info(0).slicers[0].slicer);
    assert_eq!(back.sheet_info(0).slicers[0].items, w.sheet_info(0).slicers[0].items);
    w.undo();
    assert!(!w.sheet_info(0).slicers[0].cut && w.sheet_info(0).hidden.is_empty());
    // Columns that move take it along, and it goes with its column.
    w.insert(0, false, 0, 1).unwrap();
    w.insert(0, false, 2, 1).unwrap();
    assert_eq!(w.sheet_info(0).slicers[0].slicer.col, 0);
    task(&mut w, 0, json!({ "do": "set_slicer", "index": 0, "set": { "columns": 2, "caption": "Where", "header": false, "x": 700 } }));
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(back.sheet_info(0).slicers[0].slicer, w.sheet_info(0).slicers[0].slicer);
    w.delete(0, false, 1, 1).unwrap();
    assert!(w.sheet_info(0).slicers.is_empty());
    let x = pack(&w);
    assert!(x.parts.keys().filter(|k| k.contains("slicer")).count() == 2 && !part(&x, "xl/workbook.xml").contains("Slicer_Region"));

    // One of our own, with two columns, and a copy of the sheet.
    let mut w = Workbook::default();
    w.paste_text("Shop\tMonth\tSales\nCluj\tJan\t1\nIasi\tFeb\t2\nCluj\tFeb\t3", 0, 0, 0).unwrap();
    task(&mut w, 0, json!({ "do": "table", "rect": { "r0": 0, "c0": 0, "r1": 3, "c1": 2 }, "style": "TableStyleMedium2", "header": true }));
    task(&mut w, 0, json!({ "do": "slicers", "list": 0, "cols": [0, 1], "x": 400, "y": 30 }));
    task(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["Iasi"] }));
    task(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["Cluj"], "flip": true }));
    assert!(!w.sheet_info(0).slicers[0].cut);
    task(&mut w, 0, json!({ "do": "slice", "index": 0, "pick": ["Cluj"], "flip": true }));
    assert_eq!(w.sheet_info(0).slicers[0].items.iter().map(|i| i.on).collect::<Vec<_>>(), [false, true]);
    assert_eq!(w.sheet_info(0).slicers[1].items.iter().map(|i| (i.text.as_str(), i.on, i.data)).collect::<Vec<_>>(), [("Feb", true, true), ("Jan", true, false)]);
    task(&mut w, 0, json!({ "do": "duplicate" }));
    task(&mut w, 0, json!({ "do": "list_name", "index": 0, "name": "Shops" }));
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    for s in 0..2 { for k in 0..2 { assert_eq!(back.sheet_info(s).slicers[k].slicer, w.sheet_info(s).slicers[k].slicer); } }
    assert_ne!(w.sheet_info(0).slicers[0].slicer.table, w.sheet_info(1).slicers[0].slicer.table);
    task(&mut w, 0, json!({ "do": "delete_slicer", "index": 1 }));
    task(&mut w, 1, json!({ "do": "list_drop", "index": 0 }));
    assert_eq!(pack(&w).parts.keys().filter(|k| k.contains("slicer")).count(), 2);
}

#[test]
fn combined_and_full_charts() {
    let w = rich();
    let s = (0..w.sheet_names().len()).find(|s| !w.sheet_info(*s).charts.is_empty()).unwrap();
    let l = w.sheet_info(s).charts;
    let combo = l.iter().find(|c| c.chart.kind == ChartKind::Combo).unwrap();
    assert_eq!(combo.data.series.iter().map(|s| s.part.unwrap().kind).collect::<Vec<_>>(), [ChartKind::Column, ChartKind::Column, ChartKind::Line]);
    assert!(l.iter().filter(|c| c.chart.percent && c.chart.stacked).count() == 2);

    let mut w = Workbook::default();
    w.paste_text("Month\tA\tB\tC\nJan\t1\t2\t30\nFeb\t2\t3\t40\nMar\t4\t1\t20", 0, 0, 0).unwrap();
    let ch = |v: serde_json::Value| -> Chart { let mut b = json!({ "kind": "combo", "title": "T", "data": { "r0": 0, "c0": 0, "r1": 3, "c1": 3 }, "r": 5, "c": 0, "dx": 0, "dy": 0, "w": 480, "h": 300 }); b.as_object_mut().unwrap().extend(v.as_object().unwrap().clone()); serde_json::from_value(b).unwrap() };
    let plain = |v: &Workbook| v.sheet_info(0).charts.into_iter().map(|c| { let c = serde_json::to_value(&c.chart).unwrap(); c }).collect::<Vec<_>>();
    // Two looks: the first half and the rest.
    w.set_chart(0, None, ch(json!({ "parts": [{ "kind": "column" }, { "kind": "line", "second": true }], "y2_title": "Right" }))).unwrap();
    let kinds = |w: &Workbook, i: usize| w.sheet_info(0).charts[i].data.series.iter().map(|s| (s.part.unwrap().kind, s.part.unwrap().second)).collect::<Vec<_>>();
    assert_eq!(kinds(&w, 0), [(ChartKind::Column, false), (ChartKind::Column, false), (ChartKind::Line, true)]);
    w.set_chart(0, None, ch(json!({ "parts": [{ "kind": "line" }, { "kind": "area", "stacked": true }, { "kind": "column", "second": true }] }))).unwrap();
    for kind in ["column", "bar", "line", "area"] { w.set_chart(0, None, ch(json!({ "kind": kind, "stacked": true, "percent": true }))).unwrap(); }
    // All the same look is a plain chart.
    w.set_chart(0, None, ch(json!({ "parts": [{ "kind": "line" }, { "kind": "line" }, { "kind": "line" }] }))).unwrap();
    assert_eq!(w.sheet_info(0).charts[6].chart.kind, ChartKind::Line);
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(plain(&back), plain(&w));
    // A series that goes takes its look along; a new one takes that of its neighbour.
    w.delete(0, false, 1, 1).unwrap();
    assert_eq!(kinds(&w, 0), [(ChartKind::Column, false), (ChartKind::Line, true)]);
    w.insert(0, false, 2, 1).unwrap();
    assert_eq!(kinds(&w, 0), [(ChartKind::Column, false), (ChartKind::Column, false), (ChartKind::Line, true)]);
    assert!(w.set_chart(0, None, ch(json!({ "data": { "r0": 0, "c0": 0, "r1": 3, "c1": 1 } }))).is_err());
}
