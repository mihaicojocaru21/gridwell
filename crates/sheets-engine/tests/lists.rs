use gridwell_engine::*;

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn sales() -> Workbook {
    let mut w = Workbook::default();
    for (r, row) in [["Region", "Item", "Amount"], ["North", "Tea", "10"], ["South", "Tea", "20"], ["North", "Milk", "5"]].iter().enumerate() {
        for (c, x) in row.iter().enumerate() { w.set((0, r as u32, c as u32), x).unwrap(); }
    }
    w
}
fn table(w: &mut Workbook, total: bool) { w.task(0, Task::Table { rect: rect(0, 0, 3, 2), style: "TableStyleMedium2".into(), header: true }).unwrap(); if total { w.task(0, Task::ListTotals { index: 0, on: true }).unwrap(); } }
fn again(w: &Workbook) -> Workbook { Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap() }

#[test]
fn a_table_grows_with_what_refers_to_it() {
    let mut w = sales();
    table(&mut w, false);
    w.set((0, 0, 5), "=SUM(C2:C4)").unwrap();
    w.set((0, 1, 5), "=SUM(Table1[Amount])").unwrap();
    w.set((0, 2, 5), "=SUM(C2:C3)").unwrap();
    assert_eq!(w.input((0, 1, 5)), "=SUM(C2:C4)");
    w.set((0, 4, 2), "100").unwrap();
    assert_eq!(w.sheet_info(0).lists[0].rect, rect(0, 0, 4, 2));
    assert_eq!((w.display((0, 0, 5)), w.display((0, 1, 5)), w.display((0, 2, 5))), ("135".into(), "135".into(), "30".into()));
    // The banding goes on, and one undo takes it all back.
    assert_eq!(w.format((0, 4, 0)).fill, w.format((0, 2, 0)).fill);
    w.undo();
    assert_eq!((w.sheet_info(0).lists[0].rect, w.display((0, 0, 5)), w.input((0, 4, 2))), (rect(0, 0, 3, 2), "35".into(), ""));
    w.redo();
    assert_eq!(w.display((0, 0, 5)), "135");
    // Something typed one row further down is not part of it.
    w.set((0, 6, 0), "note").unwrap();
    assert_eq!(w.sheet_info(0).lists[0].rect.r1, 4);
}

#[test]
fn new_columns_and_formulas_fill_the_table() {
    let mut w = sales();
    table(&mut w, false);
    w.set((0, 0, 3), "Tax").unwrap();
    assert_eq!(w.sheet_info(0).lists[0].rect, rect(0, 0, 3, 3));
    w.set((0, 1, 3), "=C2*0.2").unwrap();
    assert_eq!((w.input((0, 3, 3)), w.display((0, 3, 3))), ("=C4*0.2".into(), "1".into()));
    w.set((0, 4, 0), "East").unwrap();
    assert_eq!(w.input((0, 4, 3)), "=C5*0.2");
    let r = w.paste_text("West\tTea\t7\nWest\tMilk\t8", 0, 5, 0).unwrap();
    assert_eq!((r, w.sheet_info(0).lists[0].rect.r1, w.input((0, 6, 3))), (rect(5, 0, 6, 2), 6, "=C7*0.2".into()));
    w.undo();
    assert_eq!((w.sheet_info(0).lists[0].rect.r1, w.input((0, 5, 0))), (4, ""));
}

#[test]
fn totals_stay_below_new_rows() {
    let mut w = sales();
    table(&mut w, true);
    assert_eq!(w.input((0, 4, 2)), "=SUBTOTAL(109,C2:C4)");
    w.task(0, Task::ListRow { index: 0 }).unwrap();
    w.set((0, 4, 2), "50").unwrap();
    assert_eq!((w.input((0, 5, 2)), w.display((0, 5, 2))), ("=SUBTOTAL(109,C2:C5)".into(), "85".into()));
    w.task(0, Task::ListTotals { index: 0, on: false }).unwrap();
    assert_eq!(w.sheet_info(0).lists[0].rect, rect(0, 0, 4, 2));
    w.task(0, Task::ListTotals { index: 0, on: true }).unwrap();
    assert_eq!(w.display((0, 5, 2)), "85");
    assert!(w.task(0, Task::ListName { index: 0, name: "A1".into() }).is_err());
    w.task(0, Task::ListName { index: 0, name: "Sales".into() }).unwrap();
    w.task(0, Task::Duplicate).unwrap();
    let mut b = again(&w);
    let l = b.sheet_info(0).lists;
    assert_eq!((l[0].name.as_str(), l[0].rect, l[0].totals), ("Sales", rect(0, 0, 5, 2), true));
    assert_ne!(b.sheet_info(1).lists[0].name, "Sales");
    // Growing a table that came from a file is saved too, along with a filter.
    b.task(0, Task::ListRow { index: 0 }).unwrap();
    b.set((0, 5, 0), "West").unwrap();
    b.set_filter(0, 0, ["North".to_string()].into()).unwrap();
    let c = again(&b);
    assert_eq!((c.sheet_info(0).lists[0].rect.r1, c.sheet_info(0).filter), (6, b.sheet_info(0).filter));
}

#[test]
fn several_changes_are_one_step() {
    let mut w = sales();
    w.together((0, 0, 0), |w| { w.clear(0, rect(1, 0, 1, 0))?; w.clear(0, rect(3, 0, 3, 0)) }).unwrap();
    assert_eq!((w.input((0, 1, 0)), w.input((0, 3, 0))), ("", ""));
    assert!(w.together((0, 0, 0), |w| { w.clear(0, rect(0, 0, 3, 2))?; Err::<(), _>("no".into()) }).is_err());
    assert_eq!(w.input((0, 0, 0)), "Region");
    w.undo();
    assert_eq!((w.input((0, 1, 0)), w.input((0, 3, 0))), ("North".into(), "North".into()));
}
