//! Charts: a chart part with its workbook, as PowerPoint writes them.
use crate::{model::*, read::{color_in, from_str, local, num}, write::{color, put}, NS_A, NS_C, NS_R, REL};
use ooxml::{Node, Package, Rel, Xml};
use std::collections::BTreeMap;

fn e(n: &str) -> Xml { Xml::new(n) }
fn v(n: &str, val: &str) -> Xml { e(n).with("val", val) }
fn points(x: Option<&Xml>) -> Vec<Option<String>> {
    let Some(c) = x.and_then(|x| x.elements().find_map(|r| if r.name.ends_with("Ref") { r.elements().find(|c| c.name.ends_with("Cache")) } else if r.name.ends_with("Lit") { Some(r) } else { None })) else { return vec![] };
    // Categories in several levels show the innermost one.
    let c = c.get("c:lvl").unwrap_or(c);
    let n = c.get("c:ptCount").and_then(|p| num(p, "val")).map_or(0, |n| n.0.clamp(0, 5000) as usize).max(c.all("c:pt").count().min(5000));
    let mut out = vec![None; n];
    for p in c.all("c:pt") { if let Some(s) = num(p, "idx").and_then(|i| out.get_mut(i.0 as usize)) { *s = p.get("c:v").map(Xml::content); } }
    out
}
fn title(x: Option<&Xml>) -> Option<String> { let t = x?.get("c:title")?; Some(t.at("c:tx/c:rich").map(|r| r.all("a:p").map(|p| p.all("a:r").filter_map(|r| r.get("a:t")).map(Xml::content).collect::<String>()).collect::<Vec<_>>().join(" ")).or_else(|| points(t.get("c:tx")).into_iter().flatten().next()).unwrap_or_default()) }

pub fn read(pkg: &Package, part: &str) -> Option<Chart> {
    let x = pkg.xml(part)?.ok()?;
    let c = x.get("c:chart")?;
    let area = c.get("c:plotArea")?;
    let kinds: Vec<&Xml> = area.elements().filter(|k| k.name.ends_with("Chart")).collect();
    let k = kinds.first()?;
    let val = |n: &str| k.get(n).and_then(|g| g.attr("val")).unwrap_or("");
    let kind = match local(&k.name) { "barChart" | "bar3DChart" => if val("c:barDir") == "bar" { "bar" } else { "column" }, "lineChart" | "line3DChart" => "line", "areaChart" | "area3DChart" => "area", "pieChart" | "pie3DChart" | "ofPieChart" => "pie", "doughnutChart" => "doughnut", _ => "line" };
    let known = kinds.len() == 1 && matches!(local(&k.name), "barChart" | "lineChart" | "areaChart" | "pieChart" | "doughnutChart");
    let group = match val("c:grouping") { "stacked" => "stacked", "percentStacked" => "percent", _ => "clustered" };
    let mut cats = vec![];
    let series = kinds.iter().flat_map(|k| k.all("c:ser")).map(|s| {
        let c = points(s.get("c:cat").or_else(|| s.get("c:xVal")));
        if c.len() > cats.len() { cats = c.into_iter().map(Option::unwrap_or_default).collect(); }
        let sp = |x: &Xml| x.get("c:spPr").and_then(|p| p.get("a:solidFill").or_else(|| if kind == "line" { p.at("a:ln/a:solidFill") } else { None })).and_then(color_in);
        Series { name: s.get("c:tx").map(|t| points(Some(t)).into_iter().flatten().next().or_else(|| t.get("c:v").map(Xml::content)).unwrap_or_default()).unwrap_or_default(),
            vals: points(s.get("c:val").or_else(|| s.get("c:yVal"))).into_iter().map(|v| v.and_then(|v| v.parse().ok())).collect(), c: sp(s),
            pts: s.all("c:dPt").filter_map(|d| Some((num(d.get("c:idx")?, "val")?.to_string(), sp(d)?))).collect() }
    }).collect::<Vec<_>>();
    let axes: Vec<&Xml> = area.elements().filter(|a| a.name.ends_with("Ax")).collect();
    let cat = axes.iter().find(|a| matches!(local(&a.name), "catAx" | "dateAx")).copied();
    let value = axes.iter().find(|a| a.name == "c:valAx").copied();
    let labels = k.elements().chain(k.all("c:ser").flat_map(|s| s.elements())).any(|d| d.name == "c:dLbls" && ["c:showVal", "c:showPercent"].iter().any(|n| d.get(n).is_some_and(|v| v.attr("val") != Some("0"))));
    Some(Chart { kind: if known { kind } else { "other" }.into(), group: if known { group } else { kind }.into(), title: title(Some(c)), legend: c.get("c:legend").map(|l| l.get("c:legendPos").and_then(|p| p.attr("val")).unwrap_or("r").into()),
        labels, grid: value.is_some_and(|a| a.get("c:majorGridlines").is_some()), xtitle: title(cat), ytitle: title(value), fmt: value.and_then(|a| a.get("c:numFmt")).and_then(|f| f.attr("formatCode")).filter(|f| *f != "General").map(Into::into), cats, series, part: Some(part.into()) })
}

fn col(mut i: usize) -> String { let mut s = String::new(); loop { s.insert(0, (b'A' + (i % 26) as u8) as char); if i < 26 { return s; } i = i / 26 - 1; } }
fn str_ref(f: &str, vals: &[String]) -> Xml {
    let mut c = e("c:strCache").child(v("c:ptCount", &vals.len().to_string()));
    for (i, s) in vals.iter().enumerate() { c.push(e("c:pt").with("idx", &i.to_string()).child(e("c:v").text(s))); }
    e("c:strRef").child(e("c:f").text(f)).child(c)
}
fn title_xml(t: &str, size: &str) -> Xml { e("c:title").child(e("c:tx").child(e("c:rich").child(e("a:bodyPr")).child(e("a:lstStyle")).child(e("a:p").child(e("a:pPr").child(e("a:defRPr").with("sz", size).with("b", "0"))).child(e("a:r").child(e("a:rPr").with("lang", "en-GB").with("sz", size).with("b", "0")).child(e("a:t").text(t)))))).child(v("c:overlay", "0")) }
fn ink(alpha: &str, w: &str) -> Xml { e("c:spPr").child(e("a:ln").with("w", w).child(e("a:solidFill").child(e("a:schemeClr").with("val", "tx1").child(v("a:alpha", alpha))))) }

fn plot(c: &Chart) -> Xml {
    let n = c.cats.len().max(c.series.iter().map(|s| s.vals.len()).max().unwrap_or(0));
    let cats: Vec<String> = (0..n).map(|i| c.cats.get(i).cloned().unwrap_or_default()).collect();
    let round = matches!(c.kind.as_str(), "pie" | "doughnut");
    let accent = |i: usize| Color { c: format!("accent{}", i % 6 + 1), m: vec![] };
    let solid = |c: &Color| e("a:solidFill").child(color(c));
    let (tag, grouping) = match c.kind.as_str() { "line" => ("c:lineChart", "standard"), "area" => ("c:areaChart", "standard"), "pie" => ("c:pieChart", ""), "doughnut" => ("c:doughnutChart", ""), _ => ("c:barChart", "clustered") };
    let g = match c.group.as_str() { "stacked" => "stacked", "percent" => "percentStacked", _ => grouping };
    let mut x = e(tag);
    let bar = tag == "c:barChart";
    if bar { x.push(v("c:barDir", if c.kind == "bar" { "bar" } else { "col" })); }
    if !round { x.push(v("c:grouping", g)); }
    x.push(v("c:varyColors", if round { "1" } else { "0" }));
    let labels = |on: bool| { let mut d = e("c:dLbls"); for k in ["c:showLegendKey", "c:showVal", "c:showCatName", "c:showSerName", "c:showPercent", "c:showBubbleSize"] { d.push(v(k, if on && k == if round { "c:showPercent" } else { "c:showVal" } { "1" } else { "0" })); } if round { d.push(v("c:showLeaderLines", "0")); } d };
    for (i, s) in c.series.iter().enumerate() {
        let (l, id) = (col(i + 1), i.to_string());
        let mut y = e("c:ser").child(v("c:idx", &id)).child(v("c:order", &id)).child(e("c:tx").child(str_ref(&format!("Sheet1!${l}$1"), std::slice::from_ref(&s.name))));
        let own = s.c.clone().unwrap_or_else(|| accent(i));
        y.push(match c.kind.as_str() {
            "line" => e("c:spPr").child(e("a:ln").with("w", "28575").with("cap", "rnd").child(solid(&own)).child(e("a:round"))),
            "area" if c.group == "clustered" => { let mut f = own.clone(); if !f.m.iter().any(|m| m.0 == "alpha") { f.m.push(("alpha".into(), N(35000))); } e("c:spPr").child(solid(&f)).child(e("a:ln").with("w", "25400").child(solid(&own))) }
            _ if round => e("c:spPr").child(e("a:ln").with("w", "19050").child(solid(&Color { c: "bg1".into(), m: vec![] }))),
            _ => e("c:spPr").child(solid(&own)),
        });
        if bar { y.push(v("c:invertIfNegative", "0")); }
        if c.kind == "line" { y.push(e("c:marker").child(v("c:symbol", "none"))); }
        let pts: Vec<(usize, Color)> = if round { (0..n).map(|i| (i, s.pts.get(&i.to_string()).cloned().unwrap_or_else(|| accent(i)))).collect() } else { s.pts.iter().filter_map(|(k, c)| Some((k.parse().ok()?, c.clone()))).collect() };
        let mut pts = pts; pts.sort_by_key(|p| p.0);
        for (i, p) in pts {
            let mut d = e("c:dPt").child(v("c:idx", &i.to_string()));
            if bar { d.push(v("c:invertIfNegative", "0")); }
            d.push(v("c:bubble3D", "0"));
            let mut sp = e("c:spPr").child(solid(&p));
            if round { sp.push(e("a:ln").with("w", "19050").child(solid(&Color { c: "bg1".into(), m: vec![] }))); }
            y.push(d.child(sp));
        }
        y.push(labels(c.labels));
        y.push(e("c:cat").child(str_ref(&format!("Sheet1!$A$2:$A${}", n + 1), &cats)));
        let mut q = e("c:numCache").child(e("c:formatCode").text(c.fmt.as_deref().unwrap_or("General"))).child(v("c:ptCount", &n.to_string()));
        for (i, val) in s.vals.iter().enumerate() { if let Some(val) = val { q.push(e("c:pt").with("idx", &i.to_string()).child(e("c:v").text(&val.to_string()))); } }
        y.push(e("c:val").child(e("c:numRef").child(e("c:f").text(&format!("Sheet1!${l}$2:${l}${}", n + 1))).child(q)));
        if c.kind == "line" { y.push(v("c:smooth", "0")); }
        x.push(y);
    }
    x.push(labels(c.labels));
    if bar { x.push(v("c:gapWidth", if c.series.len() > 1 { "80" } else { "60" })); x.push(v("c:overlap", if g == "clustered" { "-8" } else { "100" })); }
    if c.kind == "line" { x.push(v("c:marker", "1")); }
    if round { x.push(v("c:firstSliceAng", "0")); }
    if c.kind == "doughnut" { x.push(v("c:holeSize", "60")); }
    let area = e("c:plotArea").child(e("c:layout"));
    if round { return area.child(x); }
    for id in ["111111111", "222222222"] { x.push(v("c:axId", id)); }
    let flat = c.kind == "bar";
    let axis = |tag: &str, id: &str, other: &str, pos: &str, t: &Option<String>, cat: bool| {
        let mut a = e(tag).child(v("c:axId", id)).child(e("c:scaling").child(v("c:orientation", if flat && cat { "maxMin" } else { "minMax" }))).child(v("c:delete", "0")).child(v("c:axPos", pos));
        if !cat && c.grid { a.push(e("c:majorGridlines").child(ink("12000", "9525"))); }
        if let Some(t) = t { a.push(title_xml(t, "1200")); }
        a = a.child(e("c:numFmt").with("formatCode", if cat { "General" } else { c.fmt.as_deref().unwrap_or("General") }).with("sourceLinked", "0")).child(v("c:majorTickMark", "none")).child(v("c:minorTickMark", "none")).child(v("c:tickLblPos", if cat { "low" } else { "nextTo" }));
        a.push(if cat { ink("25000", "9525") } else { e("c:spPr").child(e("a:ln").child(e("a:noFill"))) });
        a = a.child(v("c:crossAx", other)).child(v("c:crosses", if flat && !cat { "max" } else { "autoZero" }));
        if cat { a.child(v("c:auto", "1")).child(v("c:lblAlgn", "ctr")).child(v("c:lblOffset", "100")).child(v("c:noMultiLvlLbl", "0")) } else { a.child(v("c:crossBetween", if c.kind == "area" { "midCat" } else { "between" })) }
    };
    area.child(x).child(axis("c:catAx", "111111111", "222222222", if flat { "l" } else { "b" }, &c.xtitle, true)).child(axis("c:valAx", "222222222", "111111111", if flat { "b" } else { "l" }, &c.ytitle, false))
}

/// The workbook PowerPoint opens for "Edit data".
fn workbook(c: &Chart) -> Option<Vec<u8>> {
    let d = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let (main, app) = ("http://schemas.openxmlformats.org/spreadsheetml/2006/main", "application/vnd.openxmlformats-officedocument.spreadsheetml");
    let mut p = Package::default();
    let words = |r: String, t: &str| e("c").with("r", &r).with("t", "inlineStr").child(e("is").child(e("t").with("xml:space", "preserve").text(t)));
    let mut data = e("sheetData");
    let mut top = e("row").with("r", "1").child(words("A1".into(), " "));
    for (i, s) in c.series.iter().enumerate() { top.push(words(format!("{}1", col(i + 1)), &s.name)); }
    data.push(top);
    for r in 0..c.cats.len().max(c.series.iter().map(|s| s.vals.len()).max().unwrap_or(0)) {
        let mut row = e("row").with("r", &(r + 2).to_string()).child(words(format!("A{}", r + 2), c.cats.get(r).map_or("", String::as_str)));
        for (i, s) in c.series.iter().enumerate() { if let Some(Some(n)) = s.vals.get(r) { row.push(e("c").with("r", &format!("{}{}", col(i + 1), r + 2)).child(e("v").text(&n.to_string()))); } }
        data.push(row);
    }
    p.set_xml("xl/worksheets/sheet1.xml", &e("worksheet").with("xmlns", main).child(data));
    p.parts.insert("xl/workbook.xml".into(), format!(r#"{d}<workbook xmlns="{main}" xmlns:r="{NS_R}"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#).into_bytes());
    p.set_default_type("rels", "application/vnd.openxmlformats-package.relationships+xml");
    p.set_default_type("xml", "application/xml");
    p.set_type("xl/workbook.xml", &format!("{app}.sheet.main+xml"));
    p.set_type("xl/worksheets/sheet1.xml", &format!("{app}.worksheet+xml"));
    p.add_rel("", &format!("{REL}officeDocument"), "xl/workbook.xml", false);
    p.add_rel("xl/workbook.xml", &format!("{REL}worksheet"), "xl/worksheets/sheet1.xml", false);
    p.to_bytes().ok()
}

/// Rewrites the plot, title and legend; anything else the part holds stays.
pub fn write(pkg: &mut Package, part: &str, c: &Chart) {
    if c.kind == "other" { return; }
    let old = pkg.xml(part).and_then(Result::ok);
    let was = read(pkg, part);
    let mut x = old.unwrap_or_else(|| e("c:chartSpace").with("xmlns:c", NS_C).with("xmlns:a", NS_A).with("xmlns:r", NS_R).child(v("c:date1904", "0")).child(v("c:roundedCorners", "0")).child(e("c:chart"))
        .child(from_str(r#"<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>"#).unwrap_or_default())
        .child(from_str(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1200"/></a:pPr><a:endParaRPr lang="en-GB"/></a:p></c:txPr>"#).unwrap_or_default()));
    let order = ["c:title", "c:autoTitleDeleted", "c:pivotFmts", "c:view3D", "c:floor", "c:sideWall", "c:backWall", "c:plotArea", "c:legend", "c:plotVisOnly", "c:dispBlanksAs", "c:extLst"];
    let root = ["c:date1904", "c:lang", "c:roundedCorners", "mc:AlternateContent", "c:style", "c:clrMapOvr", "c:pivotSource", "c:protection", "c:chart", "c:spPr", "c:txPr", "c:externalData", "c:printSettings", "c:userShapes", "c:extLst"];
    if let Some(y) = x.get_mut("c:chart") {
        if was.as_ref().map(|w| &w.title) != Some(&c.title) {
            put(y, &["c:title"], c.title.as_ref().map(|t| title_xml(t, "1600")), &order);
            put(y, &["c:autoTitleDeleted"], Some(v("c:autoTitleDeleted", if c.title.is_some() { "0" } else { "1" })), &order);
        }
        put(y, &["c:plotArea"], Some(plot(c)), &order);
        if was.as_ref().map(|w| &w.legend) != Some(&c.legend) { put(y, &["c:legend"], c.legend.as_ref().map(|p| e("c:legend").child(v("c:legendPos", p)).child(v("c:overlay", "0"))), &order); }
        if y.get("c:plotVisOnly").is_none() { put(y, &["c:plotVisOnly"], Some(v("c:plotVisOnly", "1")), &order); put(y, &["c:dispBlanksAs"], Some(v("c:dispBlanksAs", "gap")), &order); }
    }
    let mut rels = pkg.rels(part);
    rels.retain(|r| !r.kind.ends_with("/package"));
    if let Some(b) = workbook(c) {
        let book = pkg.free_name("ppt/embeddings/Microsoft_Excel_Worksheet", ".xlsx");
        pkg.parts.insert(book.clone(), b);
        let id = (1..).map(|i| format!("rId{i}")).find(|i| rels.iter().all(|r| r.id != *i)).unwrap_or_default();
        put(&mut x, &["c:externalData"], Some(e("c:externalData").with("r:id", &id).child(v("c:autoUpdate", "0"))), &root);
        rels.push(Rel { id, kind: format!("{REL}package"), target: book, external: false });
    }
    let _: (BTreeMap<u8, u8>, Option<Node>) = Default::default();
    pkg.set_xml(part, &x);
    pkg.set_rels(part, &rels);
}
