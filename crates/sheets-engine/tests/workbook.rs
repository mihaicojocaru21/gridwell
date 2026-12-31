use gridwell_engine::*;

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn wb(cells: &[(u32, u32, &str)]) -> Workbook {
    let mut w = Workbook::default();
    for (r, c, s) in cells { w.set((0, *r, *c), s).unwrap(); }
    w
}

#[test]
fn typing_is_understood_and_shown_back() {
    for (typed, shown, edited) in [
        ("1,234.5", "1,234.50", "1234.5"), ("50%", "50%", "0.5"), ("12.5%", "12.50%", "0.125"), ("$12", "$12.00", "12"), ("-$3", "-$3.00", "-3"),
        ("2026-12-29", "2026-12-29", "2026-12-29"), ("29.12.2026", "2026-12-29", "2026-12-29"),
        ("2026-02-31", "2026-02-31", "2026-02-31"), ("'007", "007", "'007"), ("true", "TRUE", "TRUE"),
        ("nan", "nan", "nan"), ("1,2", "1,2", "1,2"), ("=", "=", "'="), ("hello", "hello", "hello"), ("1.2.3", "1.2.3", "1.2.3"),
    ] {
        let mut w = wb(&[(0, 0, typed)]);
        assert_eq!((w.display((0, 0, 0)).as_str(), w.input((0, 0, 0))), (shown, edited), "{typed}");
        let again = w.input((0, 0, 0)).to_string();
        let before = w.value((0, 0, 0)).clone();
        w.set((0, 0, 0), &again).unwrap();
        assert_eq!(*w.value((0, 0, 0)), before, "retyping {typed}");
    }
}

#[test]
fn edits_recalculate_everything_downstream() {
    let mut w = wb(&[(0, 0, "=A2*2"), (1, 0, "=A3+1"), (2, 0, "1")]);
    assert_eq!(w.display((0, 0, 0)), "4");
    w.set((0, 2, 0), "10").unwrap();
    assert_eq!(w.display((0, 0, 0)), "22");
}

#[test]
fn loops_are_reported_and_recover() {
    let mut w = wb(&[(0, 0, "=B1"), (0, 1, "=A1+1"), (0, 2, "=A1"), (0, 3, "=1+1")]);
    assert_eq!(w.display((0, 0, 0)), "#CIRC!");
    assert_eq!(w.display((0, 0, 2)), "#CIRC!");
    assert_eq!(w.display((0, 0, 3)), "2");
    w.set((0, 0, 1), "5").unwrap();
    assert_eq!(w.display((0, 0, 2)), "5");
    w.set((0, 4, 0), "=SUM(A1:A9)").unwrap();
    assert_eq!(w.display((0, 4, 0)), "#CIRC!");
}

#[test]
fn undo_redo_and_unsaved_state() {
    let mut w = Workbook::default();
    assert!(!w.is_dirty());
    w.set((0, 0, 0), "1").unwrap();
    w.set((0, 0, 0), "2").unwrap();
    w.set((0, 0, 0), "2").unwrap(); // no change, so nothing to undo
    assert_eq!(w.undo(), Some((0, 0, 0)));
    assert_eq!(w.display((0, 0, 0)), "1");
    assert!(w.is_dirty());
    w.undo();
    assert!(!w.is_dirty() && !w.can_undo());
    w.redo();
    w.redo();
    assert_eq!(w.display((0, 0, 0)), "2");
    w.undo();
    w.set((0, 0, 0), "9").unwrap();
    assert!(!w.can_redo());
}

#[test]
fn copied_formulas_adjust_and_cut_ones_do_not() {
    let mut w = wb(&[(0, 0, "1"), (1, 0, "2"), (0, 1, "=A1*$A$1+SUM(A$1:A1)")]);
    let clip = w.copy(0, rect(0, 1, 0, 1), false).unwrap();
    w.paste(&clip, 0, rect(1, 1, 2, 1)).unwrap();
    assert_eq!(w.input((0, 1, 1)), "=A2*$A$1+SUM(A$1:A2)");
    assert_eq!(w.input((0, 2, 1)), "=A3*$A$1+SUM(A$1:A3)");
    assert_eq!(w.display((0, 1, 1)), "5");
    w.paste(&clip, 0, rect(8, 0, 8, 0)).unwrap();
    assert_eq!(w.input((0, 8, 0)), "=#REF!*$A$1+SUM(#REF!:#REF!)");
    assert_eq!(w.display((0, 8, 0)), "#REF!");
    w.undo();
    let cut = w.copy(0, rect(0, 1, 0, 1), true).unwrap();
    w.paste(&cut, 0, rect(5, 5, 5, 5)).unwrap();
    assert_eq!(w.input((0, 5, 5)), "=A1*$A$1+SUM(A$1:A1)");
    assert_eq!(w.input((0, 0, 1)), "");
    w.undo();
    assert_eq!(w.input((0, 0, 1)), "=A1*$A$1+SUM(A$1:A1)");
    assert_eq!(w.input((0, 5, 5)), "");
}

#[test]
fn cut_onto_an_overlapping_area() {
    let mut w = wb(&[(0, 0, "a"), (1, 0, "b")]);
    let cut = w.copy(0, rect(0, 0, 1, 0), true).unwrap();
    w.paste(&cut, 0, rect(1, 0, 1, 0)).unwrap();
    assert_eq!([w.input((0, 0, 0)), w.input((0, 1, 0)), w.input((0, 2, 0))], ["", "a", "b"]);
    w.undo();
    assert_eq!([w.input((0, 0, 0)), w.input((0, 1, 0)), w.input((0, 2, 0))], ["a", "b", ""]);
}

#[test]
fn fill_and_text_from_other_programs() {
    let mut w = wb(&[(0, 0, "3"), (0, 1, "=A1+1")]);
    w.fill(0, rect(0, 0, 3, 1), "down").unwrap();
    assert_eq!(w.input((0, 3, 1)), "=A4+1");
    w.paste_text("x\t\"two\nlines\"\r\n1\t=1+1\r\n", 0, 9, 0).unwrap();
    assert_eq!(w.display((0, 9, 1)), "two\nlines");
    assert_eq!(w.display((0, 10, 1)), "2");
    assert_eq!(w.input((0, 11, 0)), "");
    assert_eq!(w.copy(0, rect(9, 0, 10, 1), false).unwrap().text, "x\t\"two\nlines\"\r\n1\t2");
}

#[test]
fn sheets_formats_and_limits() {
    let mut w = wb(&[(0, 0, "1234.5")]);
    assert_eq!(w.add_sheet(), 1);
    w.set((1, 0, 0), "=Sheet1!A1*2").unwrap();
    w.set((1, 0, 1), "='sheet1'!A1").unwrap();
    assert_eq!((w.display((1, 0, 0)), w.display((1, 0, 1))), ("2469".into(), "1234.5".into()));
    let p: FormatPatch = serde_json::from_str(r#"{"num":"currency","bold":true,"fill":"FFEEAA"}"#).unwrap();
    w.set_format(0, rect(0, 0, 1, 0), &p).unwrap();
    assert_eq!(w.display((0, 0, 0)), "$1,234.50");
    let p: FormatPatch = serde_json::from_str(r#"{"fill":null}"#).unwrap();
    w.set_format(0, rect(0, 0, 0, 0), &p).unwrap();
    assert_eq!((w.format((0, 0, 0)).fill, w.format((0, 0, 0)).bold), (None, true));
    w.clear(0, rect(0, 0, 5, 5)).unwrap();
    assert!(w.format((0, 0, 0)).bold && w.input((0, 0, 0)).is_empty());
    w.set_format(0, rect(0, 3, MAX_ROWS - 1, 3), &serde_json::from_str(r#"{"italic":true}"#).unwrap()).unwrap();
    assert!(w.format((0, 999, 3)).italic);
    assert!(w.set_format(0, rect(0, 0, 999_999, 3), &p).is_err());
    assert!(w.set((0, MAX_ROWS, 0), "x").is_err() && w.set((7, 0, 0), "x").is_err());
    let clip = w.copy(0, rect(0, 0, 3, 3), false).unwrap();
    assert!(w.paste(&clip, 0, rect(MAX_ROWS - 1, 0, MAX_ROWS - 1, 0)).is_err());
}

#[test]
fn jumping_between_blocks_and_stats() {
    let w = wb(&[(0, 0, "1"), (1, 0, "2"), (2, 0, "x"), (6, 0, "4")]);
    assert_eq!(w.jump(0, 0, 0, 1, 0, 100, 10), (2, 0));
    assert_eq!(w.jump(0, 2, 0, 1, 0, 100, 10), (6, 0));
    assert_eq!(w.jump(0, 6, 0, 1, 0, 100, 10), (99, 0));
    assert_eq!(w.jump(0, 0, 0, -1, 0, 100, 10), (0, 0));
    assert_eq!(w.stats(0, rect(0, 0, 9, 0)), Stats { count: 4, numbers: 3, sum: "7".into(), average: "2.333333333".into(), min: w.stats(0, rect(0, 0, 9, 0)).min, max: w.stats(0, rect(0, 0, 9, 0)).max });
}

#[test]
fn a_long_chain_of_formulas_recalculates() {
    let mut w = Workbook::default();
    w.set((0, 0, 0), "1").unwrap();
    w.set((0, 1, 0), "=A1+1").unwrap();
    w.fill(0, rect(1, 0, 19_999, 0), "down").unwrap();
    assert_eq!(w.display((0, 19_999, 0)), "20000");
    let t = std::time::Instant::now();
    w.set((0, 0, 0), "2").unwrap();
    println!("20,000 chained formulas: {:?}", t.elapsed());
    assert_eq!(w.display((0, 19_999, 0)), "20001");
}
