//! Everyday commands: tables with Excel's styles, moving cells, finding, going to kinds of cells, checking formulas.
use gridwell_engine::{Question, Rect, Seek, Task, Workbook};
use serde_json::{json, Value};

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn fill(rows: &[&[&str]]) -> Workbook {
    let mut w = Workbook::default();
    for (r, row) in rows.iter().enumerate() { for (c, x) in row.iter().enumerate() { if !x.is_empty() { w.set((0, r as u32, c as u32), x).unwrap(); } } }
    w
}
fn run(w: &mut Workbook, t: Value) -> Result<(), String> { w.task(0, serde_json::from_value::<Task>(t).unwrap()).map(|_| ()) }
fn ask(w: &Workbook, q: Value) -> Value { w.ask(0, serde_json::from_value::<Question>(q).unwrap()).unwrap() }
fn again(w: &Workbook) -> Workbook { Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap() }
fn row(w: &Workbook, r: u32, n: u32) -> Vec<String> { (0..n).map(|c| w.display((0, r, c))).collect() }

/// The values on the right were compared with Excel's own.
#[test]
fn functions_give_what_excel_gives() {
    let mut w = fill(&[&["3", "5", "2", "7", "1", "4", "", "Name", "Region", "Sales", "", "Region", "Sales", "", "Name", "", "Test"], &["6", "9", "5", "3", "8", "TRUE", "", "Ann", "North", "120", "", "North", ">100", "", "B", "", "=J2>150"],
        &["8", "10", "4", "9", "6", "text", "", "Bob", "South", "200", "", "South", "<=200"], &["11", "16", "6", "2", "", "", "", "Cid", "North", "90"], &["2", "4", "3", "8", "", "", "", "Dan", "South", "310"], &["", "", "", "", "", "", "", "Eve", "West", "55"]]);
    run(&mut w, json!({ "do": "set_name", "old": null, "name": "FACT5", "refers": "=LAMBDA(n,IF(n<2,1,n*FACT5(n-1)))" })).unwrap();
    let list: Vec<(&str, &str)> = include_str!("functions.tsv").lines().map(|l| l.split_once('\t').unwrap()).collect();
    for (i, (f, _)) in list.iter().enumerate() { w.set((0, i as u32, 26), f).unwrap(); }
    w.set_format(0, rect(0, 26, 199, 26), &serde_json::from_value(json!({ "code": "0.00000000000E+00" })).unwrap()).unwrap();
    let back = again(&w);
    for w in [&w, &back] {
        for (i, (f, want)) in list.iter().enumerate() {
            let is = w.display((0, i as u32, 26));
            let close = is.parse::<f64>().ok().zip(want.parse::<f64>().ok()).is_some_and(|(a, b)| (a - b).abs() <= 1e-8 * b.abs().max(1e-9));
            assert!(close || is == want.trim_end(), "{f}: {is}, not {want}");
            assert_eq!(w.input((0, i as u32, 26)), *f);
        }
    }
    w.set((0, 0, 30), "=LAMBDA(x,x)").unwrap();
    assert_eq!(w.display((0, 0, 30)), "#CALC!");
    run(&mut w, json!({ "do": "set_name", "old": null, "name": "LOOP", "refers": "=LAMBDA(n,LOOP(n+1))" })).unwrap();
    w.set((0, 1, 30), "=LOOP(1)").unwrap();
    assert_eq!(w.display((0, 1, 30)), "#NUM!");
}

#[test]
fn tables_keep_their_style() {
    let mut w = fill(&[&["Region", "Sales"], &["North", "10"], &["South", "20"]]);
    run(&mut w, json!({ "do": "table", "rect": rect(0, 0, 2, 1), "style": "TableStyleMedium9", "header": true })).unwrap();
    run(&mut w, json!({ "do": "set_list", "index": 0, "set": { "row_bands": false, "col_bands": true, "first": true } })).unwrap();
    run(&mut w, json!({ "do": "list_totals", "index": 0, "on": true })).unwrap();
    assert!(w.view(0, rect(0, 0, 3, 1)).iter().all(|c| c.fmt.fill.is_none() && c.fmt.borders == 0));
    let l = again(&w).sheet_info(0).lists[0].clone();
    assert_eq!((l.style.as_str(), l.row_bands, l.col_bands, l.first, l.last, l.totals, l.buttons), ("TableStyleMedium9", false, true, true, false, true, true));
    // A new style in an opened file, and none.
    let mut b = again(&w);
    run(&mut b, json!({ "do": "set_list", "index": 0, "set": { "style": "TableStyleDark3", "last": true } })).unwrap();
    let mut b = again(&b);
    assert_eq!(b.sheet_info(0).lists[0].style, "TableStyleDark3");
    run(&mut b, json!({ "do": "set_list", "index": 0, "set": { "style": "" } })).unwrap();
    assert_eq!(again(&b).sheet_info(0).lists[0].style, "");
    // Without headings the cells move down for a row of them.
    let mut w = fill(&[&["1", "2", "x"], &["3", "4", "y"]]);
    run(&mut w, json!({ "do": "table", "rect": rect(0, 0, 1, 1), "style": "TableStyleLight1", "header": false })).unwrap();
    assert_eq!((row(&w, 0, 3), row(&w, 2, 3)), (["Column1", "Column2", "x"].map(String::from).to_vec(), ["3", "4", ""].map(String::from).to_vec()));
    w.undo();
    assert_eq!(row(&w, 0, 3), ["1", "2", "x"]);
}

#[test]
fn cells_move_and_formulas_follow() {
    let mut w = fill(&[&["1", "a", "=SUM(A1:A4)"], &["2", "b", "=A2"], &["3", "c", "=SUM(A1:B4)"], &["4", "d", "=A4*2"]]);
    run(&mut w, json!({ "do": "note", "r": 3, "c": 0, "text": "four" })).unwrap();
    run(&mut w, json!({ "do": "cond", "index": null, "cond": { "areas": [rect(0, 0, 3, 1)], "rule": { "kind": "cell", "op": "gt", "a": "2" }, "look": { "fill": "FFC7CE" } } })).unwrap();
    let w0 = again(&w);
    for mut w in [w, w0] {
        run(&mut w, json!({ "do": "cells", "rect": rect(1, 0, 2, 0), "rows": true, "delete": false })).unwrap();
        assert_eq!((0..6).map(|r| w.display((0, r, 0))).collect::<Vec<_>>(), ["1", "", "", "2", "3", "4"]);
        assert_eq!((0..4).map(|r| w.input((0, r, 2)).to_string()).collect::<Vec<_>>(), ["=SUM(A1:A6)", "=A4", "=SUM(A1:B4)", "=A6*2"]);
        assert_eq!((w.display((0, 1, 1)), w.cell_info((0, 5, 0)).note), ("b".into(), Some("four".into())));
        let areas = |w: &Workbook| { let mut l = w.sheet_info(0).conds[0].areas.clone(); l.sort_by_key(|a| a.c0); l };
        assert_eq!(areas(&w), [rect(0, 0, 5, 0), rect(0, 1, 3, 1)]);
        let back = again(&w);
        assert_eq!((back.display((0, 0, 2)), back.display((0, 3, 2)), areas(&back), back.cell_info((0, 5, 0)).note), ("10".into(), "8".into(), areas(&w), Some("four".into())));
        run(&mut w, json!({ "do": "cells", "rect": rect(1, 0, 3, 0), "rows": true, "delete": true })).unwrap();
        assert_eq!((w.input((0, 1, 2)), w.input((0, 0, 2)), w.display((0, 1, 0))), ("=#REF!", "=SUM(A1:A3)", "3".into()));
        w.undo(); w.undo();
        run(&mut w, json!({ "do": "cells", "rect": rect(0, 0, 0, 0), "rows": false, "delete": true })).unwrap();
        assert_eq!((row(&w, 0, 3), w.display((0, 1, 0))), (["a", "9", ""].map(String::from).to_vec(), "2".into()));
        assert!(row(&again(&w), 0, 3) == row(&w, 0, 3));
        w.undo();
        run(&mut w, json!({ "do": "merge", "rect": rect(3, 0, 3, 1), "mode": "merge" })).unwrap();
        assert!(run(&mut w, json!({ "do": "cells", "rect": rect(0, 0, 0, 0), "rows": true, "delete": false })).unwrap_err().contains("merged"));
    }
    // In a table whole rows of it move, and what lies beside it stays.
    let mut w = fill(&[&["Region", "Sales", "x"], &["North", "10", "y"], &["South", "20", "z"], &["", "", "w"]]);
    run(&mut w, json!({ "do": "table", "rect": rect(0, 0, 2, 1), "style": "TableStyleMedium2", "header": true })).unwrap();
    run(&mut w, json!({ "do": "cells", "rect": rect(1, 0, 1, 0), "rows": true, "delete": false })).unwrap();
    assert_eq!((w.sheet_info(0).lists[0].rect, row(&w, 2, 3)), (rect(0, 0, 3, 1), ["North", "10", "z"].map(String::from).to_vec()));
    assert_eq!(again(&w).sheet_info(0).lists[0].rect, rect(0, 0, 3, 1));
    assert!(run(&mut w, json!({ "do": "cells", "rect": rect(0, 1, 0, 2), "rows": true, "delete": false })).unwrap_err().contains("table"));
}

#[test]
fn finding_with_options() {
    let mut w = fill(&[&["Total cost", "cost", "=1+11"], &["a (b) c (d) e", "what?", "12"]]);
    w.add_sheet();
    w.set((1, 4, 0), "COST").unwrap();
    let find = |w: &Workbook, text: &str, how: Value| w.seek(0, text, &serde_json::from_value::<Seek>(how).unwrap()).iter().map(|f| (f.sheet, f.r, f.c)).collect::<Vec<_>>();
    assert_eq!(find(&w, "cost", json!({ "all": true })), [(0, 0, 0), (0, 0, 1), (1, 4, 0)]);
    assert_eq!(find(&w, "COST", json!({ "all": true, "case": true })), [(1, 4, 0)]);
    assert_eq!(find(&w, "cost", json!({ "whole": true })), [(0, 0, 1)]);
    assert_eq!(find(&w, "12", json!({ "within": "values" })), [(0, 0, 2), (0, 1, 2)]);
    assert_eq!(find(&w, "12", json!({ "within": "formulas" })), [(0, 1, 2)]);
    assert_eq!(find(&w, "c?st", json!({ "rect": rect(0, 1, 5, 5) })), [(0, 0, 1)]);
    assert_eq!(find(&w, "~?", json!({})), [(0, 1, 1)]);
    assert_eq!(w.substitute(0, "(*)", "_", &Seek::default(), None).unwrap(), (1, 0));
    assert_eq!(w.display((0, 1, 0)), "a _ c _ e");
    assert_eq!(w.substitute(0, "cost", "price", &Seek { all: true, ..Seek::default() }, None).unwrap(), (3, 0));
    assert_eq!(w.display((1, 4, 0)), "price");
    w.undo();
    assert_eq!((w.display((1, 4, 0)), w.display((0, 0, 1))), ("COST".into(), "cost".into()));
}

#[test]
fn kinds_of_cells() {
    let mut w = fill(&[&["1", "x", "=A1"], &["", "2", "=1/0"], &["3", "", "=A3"]]);
    let go = |w: &Workbook, what: &str, a: Rect, kinds: &[&str]| ask(w, json!({ "ask": "special", "rect": a, "what": what, "kinds": kinds }));
    let all = rect(0, 0, 0, 0);
    assert_eq!(go(&w, "blanks", rect(0, 0, 9, 9), &[]), json!([rect(1, 0, 1, 0), rect(2, 1, 2, 1)]));
    assert_eq!(go(&w, "formulas", all, &["error"]), json!([rect(1, 2, 1, 2)]));
    assert_eq!(go(&w, "constants", all, &["number"]), json!([rect(0, 0, 0, 0), rect(1, 1, 1, 1), rect(2, 0, 2, 0)]));
    assert_eq!(go(&w, "last", all, &[]), json!([rect(2, 2, 2, 2)]));
    w.set_hidden(0, 1, 1, true).unwrap();
    assert_eq!(go(&w, "visible", rect(0, 0, 2, 2), &[]), json!([rect(0, 0, 0, 2), rect(2, 0, 2, 2)]));
}

#[test]
fn formulas_explained() {
    let mut w = fill(&[&["5", "=A1*2", "=IF(B1>A1,ROUND(B1/3,1)+SUM(A1:A2),\"no\")"], &["7", "=A2*2", ""], &["1", "=A3*3", ""], &["2", "=A4*2", "'12"], &["4", "=A5*2", "=SUM(A2:A4)"]]);
    let step = |n: u32| { let v = ask(&w, json!({ "ask": "evaluate", "r": 0, "c": 2, "steps": n })); let t = v["text"].as_str().unwrap().to_string(); (t.clone(), v["next"].as_array().map(|a| t[a[0].as_u64().unwrap() as usize..a[1].as_u64().unwrap() as usize].to_string())) };
    assert_eq!(step(0), ("IF(B1>A1,ROUND(B1/3,1)+SUM(A1:A2),\"no\")".into(), Some("B1".into())));
    assert_eq!(step(3), ("IF(TRUE,ROUND(B1/3,1)+SUM(A1:A2),\"no\")".into(), Some("IF(TRUE,ROUND(B1/3,1)+SUM(A1:A2),\"no\")".into())));
    assert_eq!(step(5).0, "ROUND(10/3,1)+SUM(A1:A2)");
    assert_eq!(step(40), ("15.3".into(), None));
    assert_eq!(w.display((0, 0, 2)), "15.3");
    let to = |back: bool, r: u32, c: u32, deep: bool| ask(&w, json!({ "ask": "trace", "r": r, "c": c, "back": back, "deep": deep })).as_array().unwrap().len();
    assert_eq!((to(true, 0, 2, false), to(true, 0, 2, true), to(false, 1, 0, false)), (3, 4, 3));
    let l = ask(&w, json!({ "ask": "problems" }));
    let kinds: Vec<(u64, u64, &str)> = l.as_array().unwrap().iter().map(|x| (x["r"].as_u64().unwrap(), x["c"].as_u64().unwrap(), x["kind"].as_str().unwrap())).collect();
    assert_eq!(kinds, [(2, 1, "differs"), (3, 2, "text"), (4, 2, "omits")].into_iter().filter(|k| k.2 != "omits").collect::<Vec<_>>());
    w.set((0, 5, 0), "=SUM(A1:A4)").unwrap();
    assert!(ask(&w, json!({ "ask": "problems" })).as_array().unwrap().iter().any(|x| x["kind"] == "omits"));
    w.set((0, 6, 0), "=ISBLANK(F9)").unwrap();
    assert_eq!(ask(&w, json!({ "ask": "evaluate", "r": 6, "c": 0, "steps": 1 }))["text"], "TRUE");
}

#[test]
fn protected_sheets() {
    let mut w = Workbook::default();
    w.set((0, 0, 0), "1").unwrap(); w.set((0, 1, 0), "=A1*2").unwrap(); w.set((0, 0, 1), "x").unwrap();
    let a = |r0, c0, r1, c1| Rect { r0, c0, r1, c1 };
    w.set_format(0, a(0, 0, 0, 0), &serde_json::from_value(json!({ "unlocked": true })).unwrap()).unwrap();
    w.set_format(0, a(1, 0, 1, 0), &serde_json::from_value(json!({ "veiled": true })).unwrap()).unwrap();
    run(&mut w, json!({ "do": "protect", "on": true, "allow": ["selectLockedCells", "selectUnlockedCells", "sort", "formatColumns"], "password": "Pass 1" })).unwrap();
    run(&mut w, json!({ "do": "protect_book", "on": true, "password": "w" })).unwrap();
    let mut w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert!(w.is_protected(0) && w.is_shut() && w.may_edit(0, a(0, 0, 0, 0)).is_ok() && w.may_edit(0, a(0, 0, 0, 1)).is_err());
    assert!(w.may(0, "sort").is_ok() && w.may(0, "formatColumns").is_ok() && w.may(0, "formatCells").is_err() && w.may(0, "objects").is_err() && w.may_arrange().is_err());
    assert!(w.view(0, a(1, 0, 1, 0))[0].fmt.veiled);
    assert!(w.may_drop(0, true, 0, 1).is_err() && w.may_drop(0, true, 9, 3).is_ok());
    assert_eq!(run(&mut w, json!({ "do": "protect", "on": false })).unwrap_err(), "password");
    assert!(run(&mut w, json!({ "do": "protect", "on": false, "password": "pass 1" })).is_err());
    run(&mut w, json!({ "do": "protect", "on": false, "password": "Pass 1" })).unwrap();
    run(&mut w, json!({ "do": "protect_book", "on": false, "password": "w" })).unwrap();
    assert!(!w.is_protected(0) && !w.is_shut());
    w.undo();
    assert!(w.is_shut());
    w.redo();
    let w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert!(!w.is_protected(0) && !w.is_shut());
}

#[test]
fn looks_pages_and_lists() {
    let a = |r0, c0, r1, c1| Rect { r0, c0, r1, c1 };
    let mut w = Workbook::default();
    let looks = json!({ "underline": true, "double": true, "script": -1, "rotate": -45, "shrink": true, "indent": 2 });
    w.set((0, 0, 0), "a").unwrap();
    w.set_format(0, a(0, 0, 0, 0), &serde_json::from_value(looks.clone()).unwrap()).unwrap();
    let page = json!({ "landscape": false, "paper": 9, "margins": [1.0, 0.5, 0.75, 0.75], "scale": 80, "fit": null, "gridlines": false, "headings": false, "center": true, "middle": true, "area": null, "title_rows": [0, 1], "title_cols": [0, 0], "header": "", "footer": "", "breaks": [5], "col_breaks": [3] });
    run(&mut w, json!({ "do": "page", "page": page })).unwrap();
    let mut w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    let f = serde_json::to_value(&w.view(0, a(0, 0, 0, 0))[0].fmt).unwrap();
    for (k, v) in looks.as_object().unwrap() { assert_eq!(&f[k], v, "{k}"); }
    w.insert(0, false, 0, 1).unwrap();
    let p = serde_json::to_value(w.sheet_info(0)).unwrap()["page"].clone();
    assert_eq!((&p["title_cols"], &p["col_breaks"], &p["middle"], &p["scale"]), (&json!([1, 1]), &json!([4]), &json!(true), &json!(80)));

    let mut w = Workbook::default();
    for (r, row) in [["Name", "Town", "Sum"], ["Ana", "Iasi", "5"], ["Dan", "Cluj", "9"], ["Eva", "Iasi", "12"], ["Eva", "Iasi", "12"]].iter().enumerate() { for (c, x) in row.iter().enumerate() { w.set((0, r as u32, c as u32), x).unwrap(); } }
    for (r, c, x) in [(0, 5, "Town"), (0, 6, "Sum"), (1, 5, "Iasi"), (1, 6, ">6"), (2, 5, "Cluj")] { w.set((0, r, c), x).unwrap(); }
    let d = w.task(0, serde_json::from_value(json!({ "do": "advanced_filter", "rect": a(0, 0, 4, 2), "criteria": "F1:G3", "to": "J1", "unique": true })).unwrap()).unwrap();
    assert_eq!((d.area, w.view(0, a(0, 9, 9, 11)).iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ")), (Some(a(0, 9, 2, 11)), "Name Dan Eva Town Cluj Iasi Sum 9 12".into()));
    run(&mut w, json!({ "do": "advanced_filter", "rect": a(0, 0, 4, 2), "criteria": "F1:G3", "to": null, "unique": false })).unwrap();
    assert_eq!(serde_json::to_value(w.sheet_info(0)).unwrap()["hidden"], json!([1]));
    w.undo();
    run(&mut w, json!({ "do": "headings", "on": false })).unwrap();
    let mut w = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert!(w.sheet_info(0).no_heads);
    w.set((0, 20, 0), "AB12xyz").unwrap();
    run(&mut w, json!({ "do": "split", "rect": a(20, 0, 20, 0), "by": "", "merge": false, "cuts": [2, 4] })).unwrap();
    assert_eq!(w.view(0, a(20, 0, 20, 5)).iter().map(|c| c.text.clone()).collect::<Vec<_>>(), ["AB", "12", "xyz"]);
    w.set((0, 20, 5), "end").unwrap();
    w.fill(0, a(20, 3, 20, 5), "left").unwrap();
    assert_eq!(w.view(0, a(20, 3, 20, 3))[0].text, "end");
}

#[test]
fn shapes_and_text_boxes() {
    let mut w = fill(&[&["a", "b"]]);
    let shape = |more: Value| { let mut x = json!({ "r": 2, "c": 1, "dx": 10, "dy": 5, "w": 160, "h": 80, "kind": "roundRect", "text": "First line\nand <more>", "fill": "FFF2CC", "line": "1F6FB2", "weight": 2.25, "size": 14.0, "color": "C00000", "bold": true, "align": "ctr", "valign": "ctr" }); for (k, v) in more.as_object().unwrap() { x[k] = v.clone(); } x };
    for more in [json!({}), json!({ "kind": "rect", "boxed": true, "text": "Note", "line": null, "r": 8 }), json!({ "kind": "straightConnector1", "text": "", "fill": null, "arrow": true, "size": 11.0, "color": "000000", "bold": false, "align": "l", "valign": "t", "h": 0, "flip_h": true, "r": 12 }), json!({ "kind": "rightArrow", "adj": { "adj1": 40000 }, "rot": 90, "r": 14, "c": 4 })] {
        run(&mut w, json!({ "do": "set_shape", "index": null, "shape": shape(more) })).unwrap();
    }
    let get = |w: &Workbook| serde_json::to_value(w.sheet_info(0).shapes).unwrap();
    let mut b = again(&w);
    assert_eq!(get(&b), get(&w));
    // Changing one leaves the rest, and what the file has beside it, alone.
    let mut one = get(&b)[0].clone();
    (one["text"], one["fill"], one["r"]) = (json!("Other"), Value::Null, json!(20));
    run(&mut b, json!({ "do": "set_shape", "index": 0, "shape": one })).unwrap();
    run(&mut b, json!({ "do": "delete_shape", "index": 1 })).unwrap();
    b.insert(0, true, 1, 2).unwrap();
    let c = again(&b);
    assert_eq!(get(&c), get(&b));
    assert_eq!((get(&c)[0]["r"].clone(), get(&c)[0]["text"].clone(), get(&c).as_array().unwrap().len()), (json!(22), json!("Other"), 3));
    b.undo(); b.undo(); b.undo();
    assert_eq!(get(&b), get(&w));
}
