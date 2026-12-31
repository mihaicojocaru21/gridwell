//! Charts made by Excel keep their formatting when something about them changes; the options read back as written.
use gridwell_engine::*;
use serde_json::{json, Value as Json};

fn excel() -> Workbook { Workbook::open_bytes(include_bytes!("excel-charts.xlsx")).unwrap() }
fn again(w: &Workbook) -> Workbook { Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap() }
fn charts(w: &Workbook) -> Vec<Json> { w.sheet_info(0).charts.iter().map(|c| serde_json::to_value(&c.chart).unwrap()).collect() }
fn merge(a: &mut Json, b: &Json) { match (a, b) { (Json::Object(a), Json::Object(b)) => for (k, v) in b { merge(a.entry(k.clone()).or_insert(Json::Null), v); }, (a, b) => *a = b.clone() } }
fn set(w: &mut Workbook, i: usize, patch: Json) -> Result<(), String> { let mut c = charts(w)[i].clone(); merge(&mut c, &patch); w.set_chart(0, Some(i), serde_json::from_value(c).unwrap()) }
fn part(w: &Workbook, n: usize) -> String { let p = ooxml::Package::from_bytes(w.to_bytes().unwrap()).unwrap(); String::from_utf8(p.parts[&format!("xl/charts/chart{n}.xml")].clone()).unwrap() }

#[test]
fn excel_charts_are_understood() {
    let c = charts(&excel());
    assert_eq!(c.len(), 10);
    let a = &c[0];
    assert_eq!((a["title"].as_str(), a["y_axis"]["max"].as_f64(), a["y_axis"]["step"].as_f64(), a["y_axis"]["num"].as_str()), (Some("Sales in all shops"), Some(1000.0), Some(250.0), Some("#,##0")));
    assert_eq!((&a["labelled"], &a["trends"][0]["kind"], &a["trends"][0]["r2"], &a["gap"]), (&json!([0]), &json!("linear"), &json!(true), &json!(60)));
    assert_eq!((&a["colors"]["1"], &a["back"]), (&json!("E97132"), &json!("F2F2F2")));
    assert_eq!((&c[1]["trends"][0]["kind"], &c[1]["trends"][0]["order"], &c[1]["y_axis"]["fine"], &c[1]["smooth"]), (&json!("movingAvg"), &json!(2), &json!(true), &json!(true)));
    assert_eq!((&c[2]["label"]["percent"], &c[2]["label"]["name"], &c[2]["label"]["place"]), (&json!(true), &json!(true), &json!("outEnd")));
    assert_eq!((&c[3]["kind"], &c[3]["y2_axis"]["num"]), (&json!("combo"), &json!("0\" kg\"")));
    assert_eq!((&c[4]["trends"][0]["kind"], &c[4]["trends"][0]["order"]), (&json!("poly"), &json!(3)));
    assert_eq!((&c[5]["x_axis"]["back"], &c[6]["legend"], &c[9]["y_axis"]["log"]), (&json!(true), &json!(""), &json!(true)));
}

#[test]
fn a_change_leaves_the_rest_of_an_excel_chart() {
    let mut w = excel();
    let tidy = |x: String| x.replace("?>\r\n", "?>").replace("?>\n", "?>");
    let part = |w: &Workbook, n| tidy(part(w, n));
    let before = part(&w, 1);
    set(&mut w, 0, json!({ "title": "New & better" })).unwrap();
    // The looks of the title stay; nothing else differs.
    let mut words = before.replace("Sales in all shops", "New &amp; better");
    assert_eq!(part(&w, 1), words);
    set(&mut w, 0, json!({ "y_axis": { "max": 1200.0 } })).unwrap();
    words = words.replace("<c:max val=\"1000\"/>", "<c:max val=\"1200\"/>");
    assert_eq!(part(&w, 1), words);
    set(&mut w, 0, json!({ "colors": { "0": "112233" } })).unwrap();
    let x = part(&w, 1);
    assert!(x.contains("<c:order val=\"0\"/>") && x.contains("112233") && x.contains("gradFill") && x.contains("00FF00") && x.contains("trendlineLbl"));
    set(&mut w, 0, json!({ "legend": "top" })).unwrap();
    assert_eq!(part(&w, 1), x.replace("<c:legendPos val=\"b\"/>", "<c:legendPos val=\"t\"/>"));
    for _ in 0..4 { w.undo(); }
    assert_eq!(part(&w, 1), before);
}

#[test]
fn another_kind_keeps_the_looks_that_fit() {
    let mut w = excel();
    set(&mut w, 0, json!({ "kind": "bar" })).unwrap();
    let x = part(&w, 1);
    assert!(x.contains("barDir val=\"bar\"") && x.contains("gradFill") && x.contains("sz=\"2000\"") && x.contains("<c:max val=\"1000\"/>") && x.contains("<c:gapWidth val=\"60\"/>") && x.contains("F2F2F2"));
    let c = charts(&w);
    assert_eq!(charts(&again(&w))[0], c[0]);
    // Points of a scatter chart that stand at numbers.
    assert_eq!((&c[4]["numbered"], &w.sheet_info(0).charts[4].data.xs[0]), (&json!(false), &Some(130.0)));
    // Fewer series, then a pie: still what the app shows.
    set(&mut w, 0, json!({ "data": { "c1": 2 } })).unwrap();
    assert_eq!(charts(&again(&w))[0]["data"]["c1"], 2);
    for kind in ["line", "area", "pie", "doughnut", "scatter", "column"] { set(&mut w, 0, json!({ "kind": kind })).unwrap(); // A pie only refers to the series it shows.
        let sorted = |w: &Workbook| { let mut c = charts(w).remove(0); if ["pie", "doughnut"].contains(&kind) { c["data"] = json!(0); } c };
        assert_eq!(sorted(&again(&w)), sorted(&w), "{kind}");
    }
}

#[test]
fn options_of_new_charts_come_back() {
    let mut w = Workbook::default();
    w.paste_text("Month\tA\tB\tC\nJan\t1\t2\t30\nFeb\t2\t3\t40\nMar\t4\t1\t20", 0, 0, 0).unwrap();
    let base = json!({ "kind": "column", "title": "T", "data": { "r0": 0, "c0": 0, "r1": 3, "c1": 3 }, "r": 5, "c": 0, "dx": 0, "dy": 0, "w": 480, "h": 300 });
    let mut add = |p: Json| { let mut b = base.clone(); merge(&mut b, &p); w.set_chart(0, None, serde_json::from_value(b).unwrap()) };
    let axes = json!({ "min": 0.5, "max": 50.0, "step": 5.0, "num": "0.0", "fine": true, "grid": false });
    add(json!({ "colors": { "1": "00AA00" }, "labels": true, "labelled": [0, 2], "label": { "value": true, "name": true, "place": "inEnd", "num": "0.00" }, "y_axis": axes, "x_axis": { "grid": true, "back": true }, "gap": 150, "back": "202020" })).unwrap();
    add(json!({ "kind": "line", "markers": true, "smooth": true, "trends": [{ "series": 0, "kind": "poly", "order": 3, "equation": true, "r2": true, "ahead": 1.0 }, { "series": 0, "kind": "movingAvg", "order": 2 }, { "series": 2, "kind": "exp", "order": 2 }], "colors": { "0": "123456" } })).unwrap();
    add(json!({ "kind": "pie", "data": { "c1": 1 }, "labels": true, "label": { "percent": true, "name": true, "place": "outEnd" }, "colors": { "1": "ABCDEF" } })).unwrap();
    add(json!({ "kind": "doughnut", "data": { "c1": 1 }, "labels": true })).unwrap();
    add(json!({ "kind": "scatter", "x_axis": { "min": 0.0, "max": 9.0 }, "y_axis": { "log": true }, "trends": [{ "series": 0, "kind": "linear", "order": 2, "ahead": 0.0 }], "colors": { "0": "123456" } })).unwrap();
    add(json!({ "kind": "combo", "parts": [{ "kind": "column" }, { "kind": "column" }, { "kind": "line", "second": true }], "y2_axis": { "max": 100.0, "num": "0%" }, "y_axis": { "hide": true }, "labels": true })).unwrap();
    add(json!({ "kind": "bar", "stacked": true, "percent": true, "labels": true, "label": { "value": true, "series": true, "place": "ctr" } })).unwrap();
    assert!(add(json!({ "y_axis": { "min": 9.0, "max": 1.0 } })).is_err());
    assert!(add(json!({ "colors": { "0": "red" } })).is_err());
    let (a, b) = (charts(&w), charts(&again(&w)));
    for (i, (a, b)) in a.iter().zip(&b).enumerate() { assert_eq!(a, b, "chart {i}"); }
    // Changing what the app itself wrote, back to the plain look.
    let mut v = again(&w);
    for i in 0..2 { set(&mut v, i, json!({ "labels": false, "trends": [], "back": null, "gap": null, "markers": false, "smooth": false })).unwrap_or_else(|e| panic!("{e}")); }
}
