//! The File page's templates (exported from ui/sheets/templates.js) must save and open again unchanged.
use gridwell_engine::*;

#[test]
fn every_template_saves_and_opens_again() {
    let plans: serde_json::Map<String, serde_json::Value> = serde_json::from_str(include_str!("templates.json")).unwrap();
    assert_eq!(plans.len(), 6);
    for (name, plan) in plans {
        let mut w = Workbook::from_plan(serde_json::from_value(plan).unwrap()).unwrap();
        // The copy kept in case of a crash is made another way.
        assert!(Workbook::open_bytes(&w.to_bytes().unwrap()).is_ok(), "{name}, rescue copy");
        let path = std::env::temp_dir().join(format!("gridwell-template-{name}-{}.xlsx", std::process::id()));
        for round in 0..2 {
            w.save(&path).unwrap_or_else(|e| panic!("{name}, save {round}: {e}"));
            let back = Workbook::open(&path).unwrap_or_else(|e| panic!("{name}, open {round}: {e}"));
            let all = Rect { r0: 0, c0: 0, r1: 99, c1: 25 };
            let text = |w: &Workbook| w.view(0, all).into_iter().filter(|c| !c.text.is_empty()).map(|c| (c.r, c.c, c.text)).collect::<Vec<_>>();
            assert_eq!(text(&back), text(&w), "{name}, round {round}");
            let charts = |w: &Workbook| serde_json::to_value(w.sheet_info(0).charts.into_iter().map(|mut c| { if c.chart.legend == "none" { c.chart.legend.clear(); } c.chart }).collect::<Vec<_>>()).unwrap();
            assert_eq!(charts(&back), charts(&w), "{name} charts");
            w = back;
        }
        std::fs::remove_file(&path).unwrap();
    }
}