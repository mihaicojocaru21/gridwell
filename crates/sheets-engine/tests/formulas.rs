use gridwell_engine::*;

/// Builds a sheet from cells such as ("A1", "5") and returns what `f` displays.
fn calc(cells: &[(&str, &str)], f: &str) -> String {
    let mut wb = Workbook::default();
    for (at, input) in cells { wb.set(key(at), input).unwrap(); }
    wb.set((0, 99, 25), f).unwrap();
    wb.display((0, 99, 25))
}
fn key(a: &str) -> (usize, u32, u32) {
    let split = a.find(|c: char| c.is_ascii_digit()).unwrap();
    let col = a[..split].bytes().fold(0, |n, b| n * 26 + u32::from(b - b'A') + 1) - 1;
    (0, a[split..].parse::<u32>().unwrap() - 1, col)
}
fn check(cells: &[(&str, &str)], cases: &[(&str, &str)]) {
    for (f, want) in cases { assert_eq!(calc(cells, f), *want, "{f}"); }
}

#[test]
fn operators_follow_excel_precedence() {
    check(&[], &[
        ("=1+2*3", "7"), ("=(1+2)*3", "9"), ("=-2^2", "4"), ("=2^3^2", "64"), ("=10-4-3", "3"),
        ("=50%*200", "100"), ("=1/0", "#DIV/0!"), ("=\"a\"&1+2", "a3"), ("=0.1+0.2", "0.3"),
        ("=0.1+0.2=0.3", "TRUE"), ("=\"Abc\"=\"aBC\"", "TRUE"), ("=2<10", "TRUE"), ("=\"2\"<10", "FALSE"),
        ("=1<>1", "FALSE"), ("=\"x\"+1", "#VALUE!"), ("=\"3\"+1", "4"), ("=1e3", "1000"), ("=(-8)^0.5", "#NUM!"),
        ("=\"say \"\"hi\"\"\"", "say \"hi\""), ("=0.1+0.2&\"\"", "0.3"), ("=1/3&\"\"", "0.333333333333333"),
    ]);
}

#[test]
fn ranges_and_aggregates() {
    let c = [("A1", "1"), ("A2", "2"), ("A3", "text"), ("A4", "TRUE"), ("A6", "6"), ("B1", "10"), ("B2", "20")];
    check(&c, &[
        ("=SUM(A1:A6)", "9"), ("=SUM(A:A)", "9"), ("=SUM(1:2)", "33"), ("=SUM(A1:B2,5)", "38"), ("=SUM(B2:A1)", "33"),
        ("=AVERAGE(A1:A6)", "3"), ("=AVERAGE(C1:C5)", "#DIV/0!"), ("=MIN(A1:A6)", "1"), ("=MAX(A1:B6)", "20"),
        ("=COUNT(A1:A6)", "3"), ("=COUNTA(A1:A6)", "5"), ("=COUNTBLANK(A1:A6)", "1"), ("=MEDIAN(A1:B2)", "6"),
        ("=PRODUCT(A1:A2,B1)", "20"), ("=A5", "0"), ("=A5&\"\"", ""), ("=A1:A6", "#VALUE!"), ("=sum(a1:a2)", "3"),
        ("=SUM(1;2;3)", "6"), ("=XFE1", "#NAME?"), ("=SUM(Nope!A1)", "#REF!"),
    ]);
}

#[test]
fn logic_text_and_dates() {
    check(&[("A1", "5"), ("A2", " two  words ")], &[
        ("=IF(A1>3,\"big\",\"small\")", "big"), ("=IF(A1>9,1)", "FALSE"), ("=IF(TRUE,,2)", "0"),
        ("=IF(FALSE,1/0,7)", "7"), ("=IFERROR(1/0,\"oops\")", "oops"), ("=IFS(A1>9,1,A1>3,2)", "2"),
        ("=AND(A1>1,A1<9)", "TRUE"), ("=OR(A1>9,FALSE)", "FALSE"), ("=NOT(A1=5)", "FALSE"),
        ("=TRIM(A2)", "two words"), ("=LEN(\"héé\")", "3"), ("=LEFT(\"héllo\",2)", "hé"), ("=RIGHT(\"hello\",3)", "llo"),
        ("=MID(\"hello\",2,3)", "ell"), ("=UPPER(\"ab\")", "AB"), ("=CONCAT(A1:A1,\"x\")", "5x"),
        ("=ROUND(2.5,0)", "3"), ("=ROUND(-2.5,0)", "-3"), ("=ROUND(1.005,2)", "1.01"), ("=ROUND(1234,-2)", "1200"),
        ("=ROUNDUP(1.21,1)", "1.3"), ("=ROUNDDOWN(-1.29,1)", "-1.2"), ("=INT(-1.5)", "-2"), ("=MOD(-3,5)", "2"),
        ("=DATE(2026,12,29)", "2026-12-29"), ("=N(DATE(2026,12,29))", "46385"), ("=DATE(2026,14,1)-DATE(2027,2,1)", "0"), ("=N(DATE(2000,1,1))", "36526"),
        ("=YEAR(46385)", "2026"), ("=MONTH(46385)", "12"), ("=DAY(46385)", "29"), ("=WEEKDAY(46385,2)", "2"),
        ("=ISBLANK(C9)", "TRUE"), ("=ISERROR(1/0)", "TRUE"), ("=NOPE(1)", "#NAME?"), ("=ABS()", "#VALUE!"),
        ("=TODAY()>46000", "TRUE"),
    ]);
}

#[test]
fn lookups_and_conditions() {
    let c = [("A1", "pear"), ("A2", "apple"), ("A3", "plum"), ("B1", "3"), ("B2", "5"), ("B3", "7"),
             ("D1", "0"), ("D2", "10"), ("D3", "20"), ("E1", "low"), ("E2", "mid"), ("E3", "high")];
    check(&c, &[
        ("=VLOOKUP(\"APPLE\",A1:B3,2,FALSE)", "5"), ("=VLOOKUP(\"kiwi\",A1:B3,2,FALSE)", "#N/A"),
        ("=VLOOKUP(15,D1:E3,2)", "mid"), ("=VLOOKUP(-1,D1:E3,2)", "#N/A"), ("=VLOOKUP(\"pear\",A1:B3,3,FALSE)", "#REF!"),
        ("=MATCH(\"plum\",A1:A3,0)", "3"), ("=INDEX(B1:B3,2)", "5"), ("=INDEX(A1:B1,2)", "3"), ("=INDEX(A1:B3,9,1)", "#REF!"),
        ("=XLOOKUP(\"plum\",A1:A3,B1:B3)", "7"), ("=XLOOKUP(\"x\",A1:A3,B1:B3,\"none\")", "none"),
        ("=SUMIF(A1:A3,\"p*\",B1:B3)", "10"), ("=SUMIF(B1:B3,\">=5\")", "12"), ("=COUNTIF(A1:A3,\"<>pear\")", "2"),
        ("=COUNTIF(A1:A9,\"\")", "6"), ("=AVERAGEIF(A1:A3,\"p*\",B1:B3)", "5"), ("=COUNTIF(B1:B3,5)", "1"),
        ("=COUNTIF(A1:A3,\"?lum\")", "1"),
    ]);
}

#[test]
fn unreadable_formulas_are_refused_without_changes() {
    let mut wb = Workbook::default();
    wb.set((0, 0, 0), "keep").unwrap();
    for bad in ["=1+", "=(1", "=1)", "=SUM(1", "=\"abc", "=1 2", "=A1:", "=@", "=*2"] {
        assert!(wb.set((0, 0, 0), bad).is_err(), "{bad}");
    }
    assert_eq!(wb.input((0, 0, 0)), "keep");
}

#[test]
fn hostile_formulas_do_not_overflow_the_stack() {
    let mut wb = Workbook::default();
    assert!(wb.set((0, 0, 0), &format!("={}1{}", "(".repeat(3000), ")".repeat(3000))).is_err());
    assert!(wb.set((0, 0, 0), &format!("={}1", "-".repeat(5000))).is_err());
    assert!(wb.set((0, 0, 0), &format!("=1{}", "+1".repeat(4000))).is_err());
    wb.set((0, 0, 0), &format!("=1{}", "+1".repeat(500))).unwrap();
    assert_eq!(wb.display((0, 0, 0)), "501");
}
