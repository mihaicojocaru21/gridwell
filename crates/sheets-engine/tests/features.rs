//! The functions and features added with the ribbon.
use gridwell_engine::*;

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> Rect { Rect { r0, c0, r1, c1 } }
fn list() -> Workbook {
    let mut w = Workbook::default();
    let t = "Name\tCity\tAmount\tDate\nAnn\tRome\t10\t2026-01-05\nBob\tOslo\t20\t2026-02-05\nCid\tRome\t30\t2026-03-05\nDan\tBonn\t40\t2026-04-05\nEve\tRome\t50\t2026-05-05";
    w.paste_text(t, 0, 0, 0).unwrap();
    w
}
fn check(cases: &[(&str, &str)]) {
    let mut bad = Vec::new();
    for (f, want) in cases {
        let mut w = list();
        let got = match w.set((0, 0, 9), f) { Ok(()) => w.display((0, 0, 9)), Err(e) => e };
        if got != *want { bad.push(format!("{f}\n   got {got}\n  want {want}")); }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn lookup_and_conditional_sums() {
    check(&[
        ("=XLOOKUP(\"cid\",A2:A6,C2:C6)", "30"), ("=XLOOKUP(\"x\",A2:A6,C2:C6,\"none\")", "none"), ("=XLOOKUP(35,C2:C6,A2:A6,,-1)", "Cid"), ("=XLOOKUP(35,C2:C6,A2:A6,,1)", "Dan"),
        ("=XLOOKUP(\"Rome\",B2:B6,A2:A6,,0,-1)", "Eve"), ("=XLOOKUP(\"*o\",B2:B6,A2:A6,,2)", "Bob"),
        ("=VLOOKUP(\"Bob\",A1:C6,3,FALSE)", "20"), ("=VLOOKUP(\"Zed\",A1:C6,3,FALSE)", "#N/A"), ("=VLOOKUP(\"Bob\",A1:C6,9,FALSE)", "#REF!"), ("=HLOOKUP(\"City\",A1:C6,3,FALSE)", "Oslo"),
        ("=INDEX(C2:C6,MATCH(\"Dan\",A2:A6,0))", "40"), ("=SUM(INDEX(A1:C6,0,3))", "150"), ("=XMATCH(\"Cid\",A2:A6)", "3"), ("=MATCH(35,C2:C6)", "3"), ("=LOOKUP(25,C2:C6,A2:A6)", "Bob"),
        ("=SUMIFS(C2:C6,B2:B6,\"Rome\",C2:C6,\">10\")", "80"), ("=COUNTIFS(B:B,\"Rome\",C:C,\">=30\")", "2"), ("=AVERAGEIFS(C2:C6,B2:B6,\"Rome\")", "30"), ("=MAXIFS(C2:C6,B2:B6,\"Rome\")", "50"), ("=MINIFS(C2:C6,B2:B6,\"R*\")", "10"),
        ("=SUMIF(B:B,\"Rome\",C:C)", "90"), ("=COUNTIF(B2:B6,\"<>Rome\")", "2"), ("=COUNTIF(C2:C6,\">\"&25)", "3"), ("=AVERAGEIF(C2:C6,\">15\")", "35"),
        ("=SUMPRODUCT(C2:C6,C2:C6)", "5500"), ("=SUMPRODUCT((B2:B6=\"Rome\")*C2:C6)", "90"),
        ("=SUM(OFFSET(C1,1,0,3,1))", "60"), ("=INDIRECT(\"C\"&3)", "20"), ("=SUM(INDIRECT(\"C2:C4\"))", "60"), ("=CHOOSE(2,\"a\",\"b\")", "b"), ("=ADDRESS(2,3)", "$C$2"), ("=ROWS(A1:C6)*COLUMNS(A1:C6)", "18"),
        ("=SUM(A1:A3*1)", "#VALUE!"), ("=SUM(C2:C3*2)", "60"), ("=SUBTOTAL(9,C2:C6)", "150"), ("=AGGREGATE(14,6,C2:C6,1)", "#VALUE!"),
    ]);
}

#[test]
fn logic_text_dates_and_statistics() {
    check(&[
        ("=IFS(1>2,\"a\",TRUE,\"b\")", "b"), ("=SWITCH(3,1,\"one\",3,\"three\",\"other\")", "three"), ("=IFERROR(1/0,\"oops\")", "oops"), ("=IFNA(NA(),1)", "1"), ("=IFNA(1/0,1)", "#DIV/0!"),
        ("=LET(x,5,y,x*2,x+y)", "15"), ("=LET(x,1)", "#VALUE!"), ("=XOR(TRUE,TRUE)", "FALSE"),
        ("=TEXTJOIN(\", \",TRUE,A2:A4,\"\",\"z\")", "Ann, Bob, Cid, z"), ("=TEXT(1234.5,\"#,##0.00\")", "1,234.50"), ("=TEXT(D2,\"d mmm yyyy\")", "5 Jan 2026"), ("=VALUE(\"12%\")", "0.12"),
        ("=SUBSTITUTE(\"a-b-c\",\"-\",\"+\",2)", "a-b+c"), ("=FIND(\"b\",\"abab\",3)", "4"), ("=SEARCH(\"B?\",\"abcb\")", "2"), ("=PROPER(\"john o'neil\")", "John O'Neil"), ("=TEXTBEFORE(\"a@b\",\"@\")&TEXTAFTER(\"a@b\",\"@\")", "ab"), ("=REPT(\"ab\",3)", "ababab"),
        ("=EDATE(DATE(2026,1,31),1)", "2026-02-28"), ("=EOMONTH(D2,0)", "2026-01-31"), ("=NETWORKDAYS(DATE(2026,12,21),DATE(2026,12,31))", "9"), ("=WORKDAY(DATE(2026,12,24),2)", "2026-12-28"), ("=DATEDIF(DATE(2020,5,10),DATE(2026,5,9),\"Y\")", "5"), ("=WEEKDAY(DATE(2026,12,29))", "3"), ("=WEEKNUM(DATE(2026,12,29))", "53"), ("=ISOWEEKNUM(DATE(2026,12,29))", "53"), ("=TEXT(TIME(14,5,0),\"h:mm AM/PM\")", "2:05 PM"),
        ("=MEDIAN(C2:C6)", "30"), ("=MODE(1,2,2,3)", "2"), ("=ROUND(STDEV(C2:C6),4)", "15.8114"), ("=VAR.P(C2:C6)", "200"), ("=LARGE(C2:C6,2)", "40"), ("=RANK(40,C2:C6)", "2"), ("=PERCENTILE(C2:C6,0.9)", "46"), ("=QUARTILE(C2:C6,1)", "20"), ("=CORREL(C2:C6,D2:D6)>0.99", "TRUE"),
        ("=ROUND(NORM.S.DIST(1.96,TRUE),4)", "0.975"), ("=ROUND(NORM.S.INV(0.975),4)", "1.96"), ("=MROUND(7,5)", "5"), ("=CEILING(2.1,0.5)", "2.5"), ("=ROMAN(2026)", "MMXXVI"), ("=COMBIN(5,2)", "10"), ("=GCD(12,18)", "6"),
    ]);
}

#[test]
fn money() {
    check(&[
        ("=ROUND(PMT(5%/12,360,200000),2)", "-1073.64"), ("=ROUND(FV(6%/12,120,-100),2)", "16387.93"), ("=ROUND(PV(8%/12,240,-500),2)", "59777.15"), ("=ROUND(NPER(1%,-100,1000),4)", "10.5886"),
        ("=ROUND(RATE(48,-200,8000)*12,4)", "0.0924"), ("=ROUND(NPV(10%,-10000,3000,4200,6800),2)", "1188.44"), ("=ROUND(IRR({-70000,12000,15000,18000,21000,26000}),4)", "0.0866"),
        ("=ROUND(IPMT(10%/12,1,36,8000),2)", "-66.67"), ("=ROUND(PPMT(10%/12,1,24,2000),2)", "-75.62"), ("=SLN(30000,7500,10)", "2250"), ("=ROUND(EFFECT(5.25%,4),4)", "0.0535"),
    ]);
}

fn column(w: &Workbook, c: u32, n: u32) -> Vec<String> { (0..n).map(|r| w.display((0, r, c))).collect() }

#[test]
fn lists_spill_and_follow_changes() {
    let mut w = list();
    w.set((0, 0, 9), "=SORT(UNIQUE(B2:B6))").unwrap();
    assert_eq!(column(&w, 9, 4), ["Bonn", "Oslo", "Rome", ""]);
    w.set((0, 0, 11), "=COUNTA(J1:J9)").unwrap();
    w.set((0, 1, 11), "=J2&\"!\"").unwrap();
    w.set((0, 2, 11), "=COUNTA(J1#)").unwrap();
    assert_eq!(column(&w, 11, 3), ["3", "Oslo!", "3"]);
    w.set((0, 1, 1), "Kiev").unwrap();
    assert_eq!(column(&w, 9, 5), ["Bonn", "Kiev", "Oslo", "Rome", ""]);
    assert_eq!(column(&w, 11, 3), ["4", "Kiev!", "4"]);
    // Something in the way, and out of it again.
    w.set((0, 2, 9), "x").unwrap();
    assert_eq!(column(&w, 9, 4), ["#SPILL!", "", "x", ""]);
    w.undo();
    assert_eq!(column(&w, 9, 4), ["Bonn", "Kiev", "Oslo", "Rome"]);
    w.set((0, 0, 9), "").unwrap();
    assert_eq!(column(&w, 9, 4), ["", "", "", ""]);
    w.undo();
    assert_eq!(column(&w, 9, 4), ["Bonn", "Kiev", "Oslo", "Rome"]);
    w.set((0, 0, 9), "=FILTER(A2:A6,C2:C6>25,\"none\")").unwrap();
    assert_eq!(column(&w, 9, 4), ["Cid", "Dan", "Eve", ""]);
    w.set((0, 0, 9), "=SEQUENCE(2,2,10,5)").unwrap();
    assert_eq!((w.display((0, 1, 9)), w.display((0, 1, 10))), ("20".into(), "25".into()));
}

#[test]
fn recalculation_reaches_everything_that_depends_on_a_change() {
    let mut w = Workbook::default();
    w.set((0, 0, 0), "1").unwrap();
    for r in 1..600 { w.set((0, r, 0), &format!("=A{r}+1")).unwrap(); }
    w.set((0, 0, 1), "=SUM(A1:A600)").unwrap();
    w.set((0, 1, 1), "=SUM(A:A)").unwrap();
    w.set((0, 2, 1), "=SUM(OFFSET(A1,0,0,600,1))").unwrap();
    w.set((0, 0, 0), "11").unwrap();
    assert_eq!(column(&w, 1, 3), ["186300", "186300", "186300"]);
    w.set((0, 599, 0), "").unwrap();
    assert_eq!(w.display((0, 0, 1)), "185690");
    w.set((0, 0, 0), "=A599").unwrap();
    assert_eq!(w.display((0, 5, 0)), "#CIRC!");
    w.undo();
    assert_eq!(column(&w, 1, 3), ["185690", "185690", "185690"]);
}

#[test]
fn names_follow_their_cells() {
    let mut w = list();
    w.set_name(0, None, "Amounts", "C2:C6").unwrap();
    w.set_name(0, None, "Rate", "0.5").unwrap();
    for bad in ["A1", "two words", "1x", "amounts"] { assert!(w.set_name(0, None, bad, "A1").is_err(), "{bad}"); }
    w.set((0, 0, 9), "=SUM(Amounts)*rate").unwrap();
    assert_eq!(w.display((0, 0, 9)), "75");
    w.insert(0, true, 0, 2).unwrap();
    w.set((0, 3, 2), "110").unwrap();
    assert_eq!(w.display((0, 2, 9)), "125");
    assert_eq!(w.names()[0].refers, "Sheet1!C4:C8");
}

fn task(w: &mut Workbook, json: &str) -> Done { w.task(0, serde_json::from_str(json).unwrap()).unwrap() }

#[test]
fn list_tools() {
    let mut w = list();
    assert!(task(&mut w, r#"{"do":"dedupe","rect":{"r0":0,"c0":0,"r1":5,"c1":3},"cols":[1],"headings":true}"#).text.contains("Removed 2"));
    assert_eq!(column(&w, 0, 6), ["Name", "Ann", "Bob", "Dan", "", ""]);
    w.undo();
    task(&mut w, r#"{"do":"sort_by","rect":{"r0":0,"c0":0,"r1":5,"c1":3},"keys":[[1,true],[2,false]],"headings":true}"#);
    assert_eq!(column(&w, 0, 6), ["Name", "Dan", "Bob", "Eve", "Cid", "Ann"]);
    w.undo();
    task(&mut w, r#"{"do":"table","rect":{"r0":0,"c0":0,"r1":5,"c1":3},"style":"TableStyleMedium2","header":true}"#);
    task(&mut w, r#"{"do":"list_totals","index":0,"on":true}"#);
    assert_eq!((w.display((0, 6, 0)), w.display((0, 6, 2)), w.display((0, 6, 3))), ("Total".into(), "150".into(), String::new()));
    task(&mut w, r#"{"do":"filter_rule","col":2,"op":"ge","a":"30","b":""}"#);
    assert_eq!(w.display((0, 6, 2)), "120");
    w.undo();
    assert_eq!(w.display((0, 6, 2)), "150");
    w.undo();
    w.set((0, 0, 9), "=C2*3+1").unwrap();
    task(&mut w, r#"{"do":"goal","r":0,"c":9,"value":100,"by_r":1,"by_c":2}"#);
    assert_eq!(w.display((0, 1, 2)), "33");
    w.set((0, 0, 12), "a,b;c").unwrap();
    task(&mut w, r#"{"do":"split","rect":{"r0":0,"c0":12,"r1":0,"c1":12},"by":",;","merge":false}"#);
    assert_eq!(w.display((0, 0, 14)), "c");
    task(&mut w, r#"{"do":"merge","rect":{"r0":0,"c0":12,"r1":1,"c1":14},"mode":"center"}"#);
    assert_eq!((w.display((0, 0, 12)), w.display((0, 0, 13))), ("a".into(), String::new()));
}

#[test]
fn checks_refuse_what_they_should() {
    let mut w = list();
    task(&mut w, r#"{"do":"check","rect":{"r0":1,"c0":5,"r1":9,"c1":5},"check":{"kind":"list","a":"$B$2:$B$6","dropdown":true}}"#);
    assert_eq!(w.choices((0, 2, 5)).unwrap().len(), 5);
    assert!(w.refuses((0, 2, 5), "Oslo").is_none() && w.refuses((0, 2, 5), "Paris").is_some() && w.refuses((0, 0, 5), "Paris").is_none());
    task(&mut w, r#"{"do":"check","rect":{"r0":1,"c0":6,"r1":9,"c1":6},"check":{"kind":"whole","op":"between","a":"1","b":"10"}}"#);
    assert!(w.refuses((0, 1, 6), "5").is_none());
    assert!(w.refuses((0, 1, 6), "5.5").unwrap().text.contains("between 1 and 10"));
}

#[test]
fn everything_new_survives_saving() {
    let path = std::env::temp_dir().join(format!("gridwell-features-{}.xlsx", std::process::id()));
    let mut w = list();
    let all = |rule: &str| format!(r#"{{"do":"cond","index":null,"cond":{{"areas":[{{"r0":1,"c0":2,"r1":5,"c1":2}}],"rule":{rule},"look":{{"fill":"FFC7CE","color":"9C0006","bold":true}}}}}}"#);
    for r in [r#"{"kind":"cell","op":"gt","a":"25"}"#, r#"{"kind":"text","op":"begins","text":"a&b"}"#, r#"{"kind":"duplicate","unique":true}"#, r#"{"kind":"top","n":2,"percent":false,"bottom":false}"#, r#"{"kind":"average","below":true}"#, r#"{"kind":"blank","not":false}"#,
        r#"{"kind":"formula","f":"$C2>30"}"#, r#"{"kind":"bars","color":"5B9BD5"}"#, r#"{"kind":"scale","colors":["F8696B","FFEB84","63BE7B"]}"#, r#"{"kind":"icons","set":"arrows","reverse":false}"#] { task(&mut w, &all(r)); }
    task(&mut w, r#"{"do":"check","rect":{"r0":1,"c0":1,"r1":5,"c1":1},"check":{"kind":"list","a":"\"Rome,Oslo\"","dropdown":true,"blank":true,"style":"stop","hint":"Pick a city","hint_title":"City"}}"#);
    task(&mut w, r#"{"do":"merge","rect":{"r0":7,"c0":0,"r1":7,"c1":3},"mode":"center"}"#);
    task(&mut w, r#"{"do":"heights","r0":0,"r1":0,"px":40}"#);
    task(&mut w, r#"{"do":"hide_cols","c0":4,"c1":5,"hide":true}"#);
    task(&mut w, r#"{"do":"note","r":1,"c":0,"text":"Call back\non Monday"}"#);
    task(&mut w, r#"{"do":"link","r":1,"c":1,"to":"https://example.com/?a=1&b=2","text":null}"#);
    task(&mut w, r##"{"do":"link","r":2,"c":1,"to":"#Sheet1!A1","text":null}"##);
    task(&mut w, r#"{"do":"tab_color","color":"2E75B6"}"#);
    task(&mut w, r#"{"do":"gridlines","on":false}"#);
    task(&mut w, r#"{"do":"protect","on":true}"#);
    task(&mut w, r#"{"do":"page","page":{"landscape":true,"paper":8,"margins":[1,1,1,1],"fit":[1,0],"gridlines":true,"center":true,"title_rows":[0,0],"area":{"r0":0,"c0":0,"r1":5,"c1":3},"header":"&CReport","footer":"&P of &N","breaks":[3]}}"#);
    w.set_name(0, None, "Amounts", "$C$2:$C$6").unwrap();
    w.set((0, 0, 9), "=SORT(UNIQUE(B2:B6))").unwrap();
    w.set((0, 0, 10), "=LET(total,SUM(Amounts),XLOOKUP(MAX(C2:C6),C2:C6,A2:A6)&total)").unwrap();
    w.set((0, 1, 10), "=SUMPRODUCT((B2:B6=\"Rome\")*C2:C6)").unwrap();
    let f: FormatPatch = serde_json::from_str(r#"{"strike":true,"wrap":true,"valign":"top","indent":2,"font":"Georgia","size":145,"code":"[h]:mm:ss","border":"outline","line":{"style":"double","color":"FF0000"}}"#).unwrap();
    w.set_format(0, rect(9, 0, 9, 0), &f).unwrap();
    let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    png.extend([0; 40]);
    w.add_picture(0, 12, 1, "logo.png", png, 64, 32).unwrap();
    for (i, kind) in [ChartKind::Doughnut, ChartKind::Scatter, ChartKind::Column].into_iter().enumerate() {
        w.set_chart(0, None, Chart { kind, title: "Sales & more".into(), data: rect(0, 2, 5, if i == 0 { 2 } else { 3 }), r: 14, c: i as u32 * 6, w: 480, h: 300, stacked: kind == ChartKind::Column, x_title: if i == 0 { "" } else { "X" }.into(), y_title: if i == 0 { "" } else { "Y" }.into(), legend: "top".into(), labels: true, ..Chart::default() }).unwrap();
    }
    task(&mut w, r#"{"do":"duplicate"}"#);
    w.task(1, serde_json::from_str(r#"{"do":"move_sheet","to":0}"#).unwrap()).unwrap();
    w.task(1, serde_json::from_str(r#"{"do":"conceal","hide":false}"#).unwrap()).unwrap();
    let show = |w: &Workbook| (0..2).map(|s| serde_json::to_string(&(w.sheet_info(s), w.view(s, rect(0, 0, 20, 20)))).unwrap()).collect::<Vec<_>>();
    let before = show(&w);
    w.save(&path).unwrap();
    for round in 0..3 {
        let mut again = Workbook::open(&path).unwrap();
        for (a, b) in before.iter().zip(show(&again)) {
            let at = a.bytes().zip(b.bytes()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
            let cut = |s: &str| String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(200)..(at + 200).min(s.len())]).into_owned();
            assert!(*a == b, "round {round}\nbefore {}\nafter  {}", cut(a), cut(&b));
        }
        assert_eq!(again.names().len(), 1);
        again.save(&path).unwrap();
    }
    if std::env::var("KEEP").is_err() { let _ = std::fs::remove_file(&path); }
}

#[test]
fn removing_many_duplicates_and_undoing_keeps_results_right() {
    let mut w = Workbook::default();
    let n = 6000u32;
    let text: String = (1..=n).map(|r| format!("{}\t{}\t=B{r}*$H$1\t=C{r}+1\n", r % 10, r)).collect();
    w.set((0, 0, 7), "2").unwrap();
    w.paste_text(&text, 0, 0, 0).unwrap();
    w.set((0, 0, 9), "=SUM(D1:D6000)").unwrap();
    let before = w.display((0, 0, 9));
    task(&mut w, r#"{"do":"dedupe","rect":{"r0":0,"c0":0,"r1":5999,"c1":3},"cols":[0],"headings":false}"#);
    // 1 to 10, twice each, plus one each.
    assert_eq!(w.display((0, 0, 9)), "120");
    w.set((0, 0, 7), "3").unwrap();
    assert_eq!(w.display((0, 0, 9)), "175");
    w.undo(); w.undo();
    assert_eq!(w.display((0, 0, 9)), before);
}

#[test]
fn flash_fill() {
    let task = |w: &mut Workbook, r: u32, c: u32| w.task(0, serde_json::from_value(serde_json::json!({ "do": "flash", "r": r, "c": c })).unwrap());
    let mut w = Workbook::default();
    w.paste_text("Name\tFirst\nAna Pop\tAna\nIon Marin\t\nDan Stan\t\n???\t\n", 0, 0, 0).unwrap();
    let d = task(&mut w, 2, 1).unwrap();
    assert_eq!((w.display((0, 2, 1)), w.display((0, 3, 1)), w.display((0, 4, 1))), ("Ion".into(), "Dan".into(), String::new()));
    assert!(d.text.contains("2 cells") && d.text.contains("1 cell did not fit"));
    w.undo();
    assert_eq!(w.display((0, 3, 1)), "");
    // Numbers stay numbers, and text with a leading zero stays text.
    let mut w = Workbook::default();
    w.paste_text("Order 45\t45\t\nOrder 7\t\t\nOrder 12\t\t", 0, 0, 0).unwrap();
    task(&mut w, 1, 1).unwrap();
    assert!(matches!(w.value((0, 2, 1)), Value::Num(n) if *n == 12.0));
    // A heading of its own is not filled in when it is missing, and nothing is changed without a pattern.
    let mut w = Workbook::default();
    w.paste_text("Name\t\nAna Pop\tblue\nIon Marin\t", 0, 0, 0).unwrap();
    assert!(task(&mut w, 2, 1).unwrap_err().contains("No pattern"));
    assert!(task(&mut w, 2, 2).unwrap_err().contains("example"));
    w.set((0, 1, 1), "POP").unwrap();
    task(&mut w, 2, 1).unwrap();
    assert_eq!((w.display((0, 0, 1)), w.display((0, 2, 1))), (String::new(), "MARIN".into()));
    let back = Workbook::open_bytes(&w.to_bytes().unwrap()).unwrap();
    assert_eq!(back.display((0, 2, 1)), "MARIN");
}
