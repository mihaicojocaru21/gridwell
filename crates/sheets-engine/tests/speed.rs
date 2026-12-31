//! Times for a large file. Run with: cargo test --test speed -- --ignored --nocapture
use gridwell_engine::*;
use std::time::Instant;

#[test]
#[ignore = "prints times instead of checking something"]
fn hundred_thousand_rows() {
    let path = std::env::temp_dir().join("gridwell-speed.xlsx");
    let n = 100_000;
    let time = |what: &str, t: Instant| println!("{what}: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut text = String::from("Item,Price,Count,Total,Tax,Code\n");
    for r in 2..=n + 1 { text += &format!("Item {r},{},{},=B{r}*C{r},\"=ROUND(D{r}*$H$1,2)\",\"=VLOOKUP(MOD(A1,3),$J$1:$K$3,2,FALSE)\"\n", r % 97, r % 13).replace("MOD(A1,3)", &format!("MOD(C{r},3)")); }
    let csv = std::env::temp_dir().join("gridwell-speed.csv");
    std::fs::write(&csv, text).unwrap();
    let t = Instant::now();
    let mut w = Workbook::open_csv(&csv).unwrap();
    time("open csv, 100,000 rows with 300,000 formulas", t);
    w.set((0, 0, 7), "0.2").unwrap();
    for r in 0..3 { w.set((0, r, 9), &r.to_string()).unwrap(); w.set((0, r, 10), &format!("group {r}")).unwrap(); }
    w.set((0, 0, 12), "=SUM(D2:D100001)").unwrap();
    w.set((0, 1, 12), "=SUMIFS(D:D,F:F,\"group 1\")").unwrap();
    let t = Instant::now();
    w.set((0, 5, 1), "999").unwrap();
    time("change one cell that two formulas and two totals use", t);
    let t = Instant::now();
    w.set((0, 0, 7), "0.25").unwrap();
    time("change one cell that 100,000 formulas use", t);
    let t = Instant::now();
    w.undo();
    time("undo it", t);
    let t = Instant::now();
    for r in 0..100 { w.view(0, Rect { r0: r * 900, c0: 0, r1: r * 900 + 50, c1: 25 }); }
    time("100 screens of cells", t);
    let t = Instant::now();
    w.insert(0, true, 50, 1).unwrap();
    time("insert a row", t);
    let t = Instant::now();
    w.save(&path).unwrap();
    time("save xlsx", t);
    let t = Instant::now();
    let mut w = Workbook::open(&path).unwrap();
    time("open xlsx", t);
    assert_eq!(w.display((0, 1, 12)).is_empty(), false);
    let t = Instant::now();
    w.set((0, 5, 1), "5").unwrap();
    time("first change after opening", t);
    for (what, json) in [("sort by one column", r#"{"do":"sort_by","rect":{"r0":0,"c0":0,"r1":100000,"c1":5},"keys":[[2,true]],"headings":true}"#), ("remove duplicates", r#"{"do":"dedupe","rect":{"r0":0,"c0":0,"r1":100000,"c1":5},"cols":[1],"headings":true}"#)] {
        let t = Instant::now();
        w.task(0, serde_json::from_str(json).unwrap()).unwrap();
        time(what, t);
    }
    let _ = (std::fs::remove_file(&path), std::fs::remove_file(&csv));
}
