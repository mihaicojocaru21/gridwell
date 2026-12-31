use gridwell_engine::*;

fn rect(r1: u32, c1: u32) -> Rect { Rect { r0: 0, c0: 0, r1, c1 } }
fn sample() -> Workbook {
    let mut w = Workbook::default();
    for (k, s) in [((0, 0, 0), "3.14159265"), ((0, 0, 1), "$1,234.50"), ((0, 0, 2), "2026-12-30"), ((0, 1, 0), "a <b> & \"c\"\nsecond line"), ((0, 1, 1), "=A1*2"), ((0, 1, 2), "=1/0"), ((0, 2, 0), "TRUE"), ((0, 2, 2), "25.5%")] { w.set(k, s).unwrap(); }
    let p: FormatPatch = serde_json::from_str(r#"{"bold":true,"fill":"FFFF00","color":"C00000","align":"center","wrap":true,"size":140,"font":"Georgia"}"#).unwrap();
    w.set_format(0, Rect { r0: 1, c0: 0, r1: 1, c1: 1 }, &p).unwrap();
    w
}
fn shown(w: &Workbook) -> Vec<String> { w.view(0, rect(2, 2)).into_iter().map(|c| format!("{} {} {} {}", c.r, c.c, c.text, serde_json::to_string(&c.fmt).unwrap())).collect() }

#[test]
fn copies_survive_excels_form() {
    let w = sample();
    let c = Clip::from_excel(&w.copy(0, rect(2, 2), false).unwrap().to_excel()).unwrap();
    let mut to = Workbook::default();
    to.paste(&c, 0, rect(0, 0)).unwrap();
    assert_eq!(shown(&to), shown(&w));
    // The value is exact, not what the cell shows.
    to.set((0, 5, 0), "=A1*1000000").unwrap();
    assert!(to.display((0, 5, 0)).starts_with("3141592.65"));
}

#[test]
fn copies_reach_another_window_with_their_formulas() {
    let w = sample();
    let c = Clip::from_own(&w.copy(0, rect(2, 2), false).unwrap().to_own()).unwrap();
    let mut to = Workbook::default();
    to.paste(&c, 0, Rect { r0: 0, c0: 0, r1: 0, c1: 0 }).unwrap();
    assert_eq!(shown(&to), shown(&w));
    to.set((0, 0, 0), "10").unwrap();
    assert_eq!(to.display((0, 1, 1)), "20");
    assert!(Clip::from_own(b"[]").is_none() && Clip::from_excel(b"<Workbook/>").is_none());
}
